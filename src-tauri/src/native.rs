//! The parts that live outside the window: the menu bar item, the overlay that
//! sits on top of games, and the shortcut that turns it on.

use crate::gauges::{gb, lines, Gauges, Line};
use crate::live::Wanted;
use crate::App;
use block2::RcBlock;
use engine::live::Reading;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{define_class, msg_send, sel, AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSBackingStoreType, NSBezierPath, NSColor, NSControlStateValueOff, NSControlStateValueOn, NSFont, NSFontAttributeName, NSForegroundColorAttributeName, NSImage, NSMenu, NSMenuDelegate,
    NSMenuItem, NSMutableParagraphStyle, NSPanel, NSParagraphStyleAttributeName, NSTextAlignment, NSTextTab,
    NSScreen, NSStatusBar, NSStatusItem, NSVariableStatusItemLength, NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_foundation::{NSArray, NSAttributedString, NSDictionary, NSNumber, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString};
use std::cell::RefCell;
use std::sync::atomic::Ordering::Relaxed;
use tauri::{AppHandle, Manager};

struct Bar {
    item: Retained<NSStatusItem>,
    menu: Retained<NSMenu>,
    /// One line for the Mac's disk and one for each drive plugged in.
    disks: Vec<Retained<NSMenuItem>>,
    /// One line for each number, under the disks.
    numbers: Vec<Retained<NSMenuItem>>,
    overlay: Retained<NSMenuItem>,
    target: Retained<Target>,
}

struct Overlay {
    screen: u32,
    panel: Retained<NSPanel>,
    gauges: Retained<Gauges>,
}

thread_local! {
    // AppKit things may only be touched on the main thread, so they live there.
    static BAR: RefCell<Option<Bar>> = const { RefCell::new(None) };
    /// One for each screen that has it.
    static OVERLAYS: RefCell<Vec<Overlay>> = const { RefCell::new(Vec::new()) };
}

define_class!(
    // SAFETY: NSObject has no subclassing rules, and there's no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "VoidMenuTarget"]
    #[ivars = AppHandle]
    struct Target;

    unsafe impl NSObjectProtocol for Target {}

    impl Target {
        #[unsafe(method(openVoid:))]
        fn open_void(&self, _: &AnyObject) {
            crate::open_window(self.ivars());
        }

        #[unsafe(method(toggleOverlay:))]
        fn toggle_overlay(&self, _: &AnyObject) {
            let on = self.ivars().state::<App>().live.wanted().overlay;
            crate::set_overlay(self.ivars(), !on);
        }

        #[unsafe(method(quitVoid:))]
        fn quit(&self, _: &AnyObject) {
            self.ivars().exit(0);
        }
    }

    unsafe impl NSMenuDelegate for Target {
        #[unsafe(method(menuWillOpen:))]
        fn opens(&self, _: &NSMenu) {
            self.ivars().state::<App>().live.change(|w| w.menu = true);
            BAR.with_borrow_mut(|bar| {
                if let Some(bar) = bar {
                    bar.list_disks(self.mtm());
                }
            });
        }

        #[unsafe(method(menuDidClose:))]
        fn closes(&self, _: &NSMenu) {
            self.ivars().state::<App>().live.change(|w| w.menu = false);
        }
    }
);

/// Void's mark: a ring.
fn mark() -> Retained<NSImage> {
    let draw = RcBlock::new(|_: NSRect| {
        let ring = NSBezierPath::bezierPathWithOvalInRect(NSRect::new(NSPoint::new(3.5, 3.5), NSSize::new(11.0, 11.0)));
        ring.setLineWidth(2.0);
        NSColor::blackColor().setStroke();
        ring.stroke();
        true.into()
    });
    let image = NSImage::imageWithSize_flipped_drawingHandler(NSSize::new(18.0, 18.0), false, &draw);
    image.setTemplate(true);
    image
}

/// What the menu shows. The overlay has its own, shorter list.
const IN_MENU: [&str; 7] = ["fps", "cpu", "gpu", "memory", "gpu_memory", "battery", "temperature"];

fn menu_item(mtm: MainThreadMarker, target: &Target, title: &str, action: objc2::runtime::Sel) -> Retained<NSMenuItem> {
    let item = NSMenuItem::new(mtm);
    item.setTitle(&NSString::from_str(title));
    // SAFETY: Target has a method for each action, and outlives the menu.
    unsafe {
        item.setAction(Some(action));
        item.setTarget(Some(target));
    }
    item
}

/// A name on the left and a value on the right. They're ordinary menu rows, so
/// they line up with the others on every version of macOS.
fn two_columns(item: &NSMenuItem, name: &str, value: &str, high: bool) {
    let style = NSMutableParagraphStyle::new();
    // SAFETY: an empty set of options is always fine.
    let tab = unsafe { NSTextTab::initWithTextAlignment_location_options(NSTextTab::alloc(), NSTextAlignment::Right, 230.0, &NSDictionary::new()) };
    style.setTabStops(Some(&NSArray::from_retained_slice(&[tab])));
    let (font, colour) = (NSFont::menuFontOfSize(0.0), if high { NSColor::systemOrangeColor() } else { NSColor::labelColor() });
    // SAFETY: the keys are AppKit's own, each with the kind of value it expects.
    let title = unsafe {
        let look = NSDictionary::from_slices::<NSString>(&[NSParagraphStyleAttributeName, NSFontAttributeName, NSForegroundColorAttributeName], &[style.as_ref() as &AnyObject, font.as_ref(), colour.as_ref()]);
        NSAttributedString::initWithString_attributes(NSAttributedString::alloc(), &NSString::from_str(&format!("{name}\t{value}")), Some(&look))
    };
    item.setAttributedTitle(Some(&title));
}

impl Bar {
    fn list_disks(&mut self, mtm: MainThreadMarker) {
        for old in self.disks.drain(..) {
            self.menu.removeItem(&old);
        }
        let (total, free) = engine::scan::space(engine::scan::DATA);
        let mac = ("This Mac".to_string(), free, total);
        let drives = engine::scan::drives().into_iter().map(|d| (d.name, d.free, d.total));
        for (i, (name, free, total)) in std::iter::once(mac).chain(drives).enumerate() {
            let item = menu_item(mtm, &self.target, &name, sel!(openVoid:));
            two_columns(&item, &name, &format!("{} free", gb(free)), free < total / 20);
            self.menu.insertItem_atIndex(&item, i as isize);
            self.disks.push(item);
        }
    }

    fn list_numbers(&mut self, mtm: MainThreadMarker, lines: &[Line]) {
        while self.numbers.len() > lines.len() {
            self.numbers.pop().iter().for_each(|old| self.menu.removeItem(old));
        }
        for (i, line) in lines.iter().enumerate() {
            if i == self.numbers.len() {
                let item = menu_item(mtm, &self.target, &line.label, sel!(openVoid:));
                // After the disks and the rule under them.
                self.menu.insertItem_atIndex(&item, (self.disks.len() + 1 + i) as isize);
                self.numbers.push(item);
            }
            two_columns(&self.numbers[i], &line.label, &line.value, line.high);
        }
    }
}

pub fn show_bar(app: &AppHandle, shown: bool) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    BAR.with_borrow_mut(|bar| {
        if !shown {
            if let Some(old) = bar.take() {
                NSStatusBar::systemStatusBar().removeStatusItem(&old.item);
            }
            return;
        }
        if bar.is_some() {
            return;
        }
        let target = Target::alloc(mtm).set_ivars(app.clone());
        // SAFETY: NSObject's ordinary init.
        let target: Retained<Target> = unsafe { msg_send![super(target), init] };
        let menu = NSMenu::new(mtm);
        menu.setDelegate(Some(ProtocolObject::from_ref(&*target)));
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        let overlay = menu_item(mtm, &target, "Game overlay", sel!(toggleOverlay:));
        two_columns(&overlay, "Game overlay", "⌃⌥V", false);
        menu.addItem(&overlay);
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        menu.addItem(&menu_item(mtm, &target, "Open Void", sel!(openVoid:)));
        menu.addItem(&menu_item(mtm, &target, "Quit Void", sel!(quitVoid:)));

        let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
        if let Some(button) = item.button(mtm) {
            button.setImage(Some(&mark()));
        }
        item.setMenu(Some(&menu));
        *bar = Some(Bar { item, menu, disks: Vec::new(), numbers: Vec::new(), overlay, target });
    });
    reflect(app);
}

/// Make the menu and overlay match what's switched on.
pub fn reflect(app: &AppHandle) {
    let on = app.state::<App>().live.wanted().overlay;
    BAR.with_borrow(|bar| {
        if let Some(bar) = bar {
            bar.overlay.setState(if on { NSControlStateValueOn } else { NSControlStateValueOff });
        }
    });
    if !on {
        OVERLAYS.take().iter().for_each(|o| o.panel.close());
    }
}

/// Every screen: its number, and the screen itself.
fn screens(mtm: MainThreadMarker) -> Vec<(u32, Retained<NSScreen>)> {
    let number = |s: &NSScreen| s.deviceDescription().objectForKey(&NSString::from_str("NSScreenNumber"))?.downcast::<NSNumber>().ok().map(|n| n.unsignedIntValue());
    NSScreen::screens(mtm).iter().filter_map(|s| Some((number(&s)?, s))).collect()
}

/// The screens the overlay should be on.
fn chosen(mtm: MainThreadMarker, choice: &str) -> Vec<(u32, Retained<NSScreen>)> {
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGDisplayIsBuiltin(display: u32) -> u32;
    }
    let mut all = screens(mtm);
    let picked = |id: u32, s: &NSScreen| match choice {
        "all" => true,
        // SAFETY: a plain question about a display.
        "built-in" => unsafe { CGDisplayIsBuiltin(id) != 0 },
        name => !name.is_empty() && s.localizedName().to_string() == name,
    };
    if all.iter().any(|(id, s)| picked(*id, s)) {
        all.retain(|(id, s)| picked(*id, s));
    } else if let Some(main) = NSScreen::mainScreen(mtm) {
        // The one you're using. Also when the chosen screen has been unplugged.
        all.retain(|(_, s)| **s == *main);
    }
    all
}

fn shielding_level() -> isize {
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGShieldingWindowLevel() -> i32;
    }
    // SAFETY: returns a constant.
    unsafe { CGShieldingWindowLevel() as isize }
}

fn make_overlay(mtm: MainThreadMarker, screen: u32) -> Overlay {
    let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
    let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
        NSPanel::alloc(mtm),
        NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(10.0, 10.0)),
        style,
        NSBackingStoreType::Buffered,
        false,
    );
    let gauges = Gauges::new(mtm);
    panel.setContentView(Some(&gauges));
    panel.setOpaque(false);
    panel.setBackgroundColor(Some(&NSColor::clearColor()));
    panel.setHasShadow(false);
    // Clicks go straight through to the game.
    panel.setIgnoresMouseEvents(true);
    panel.setHidesOnDeactivate(false);
    // SAFETY: we keep the panel ourselves, so closing mustn't also free it.
    unsafe { panel.setReleasedWhenClosed(false) };
    // Some games cover the screen at the "shielding" level, above even screen
    // savers, so go one higher than that.
    panel.setLevel(shielding_level() + 1);
    panel.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::FullScreenAuxiliary | NSWindowCollectionBehavior::Stationary | NSWindowCollectionBehavior::IgnoresCycle,
    );
    Overlay { screen, panel, gauges }
}

/// Show a new reading wherever it's wanted.
pub fn show(app: &AppHandle, r: &Reading, wanted: Wanted) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    if wanted.menu {
        let named: Vec<_> = screens(mtm).into_iter().map(|(id, s)| (id, s.localizedName().to_string().replace(" Retina", ""))).collect();
        let lines = lines(r, &IN_MENU.map(String::from), &named);
        BAR.with_borrow_mut(|bar| {
            if let Some(bar) = bar {
                bar.list_numbers(mtm, &lines);
            }
        });
    }
    if wanted.overlay {
        let state = app.state::<App>();
        let settings = state.settings.lock().unwrap().clone();
        let on = chosen(mtm, &settings.screen);
        if let Some((id, _)) = on.first() {
            state.live.screen.store(*id, Relaxed);
        }
        OVERLAYS.with_borrow_mut(|all| {
            all.retain(|o| {
                let stays = on.iter().any(|(id, _)| *id == o.screen);
                if !stays {
                    o.panel.close();
                }
                stays
            });
            for (id, screen) in on {
                let at = all.iter().position(|o| o.screen == id).unwrap_or_else(|| {
                    all.push(make_overlay(mtm, id));
                    all.len() - 1
                });
                all[at].gauges.set(lines(r, &settings.overlay, &[(id, "Screen".into())]));
                all[at].place(&screen, &settings.corner);
            }
        });
    }
}

impl Overlay {
    fn place(&self, screen: &NSScreen, corner: &str) {
        let (area, size) = (screen.visibleFrame(), self.gauges.size());
        let x = if corner.ends_with("left") { area.origin.x + 12.0 } else { area.origin.x + area.size.width - size.width - 12.0 };
        let y = if corner.starts_with("bottom") { area.origin.y + 12.0 } else { area.origin.y + area.size.height - size.height - 12.0 };
        let frame = NSRect::new(NSPoint::new(x, y), size);
        if self.panel.frame() != frame {
            self.panel.setFrame_display(frame, true);
        }
        if !self.panel.isVisible() {
            self.panel.orderFrontRegardless();
        }
    }
}

/// ⌃⌥V, from anywhere, without asking for any permission.
pub fn listen_for_shortcut(app: AppHandle) {
    use std::ffi::c_void;
    #[repr(C)]
    struct Kind(u32, u32);
    #[repr(C)]
    struct Id(u32, u32);
    type Handler = extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;
    #[link(name = "Carbon", kind = "framework")]
    extern "C" {
        fn GetApplicationEventTarget() -> *mut c_void;
        fn InstallEventHandler(target: *mut c_void, handler: Handler, count: usize, kinds: *const Kind, data: *mut c_void, out: *mut *mut c_void) -> i32;
        fn RegisterEventHotKey(key: u32, modifiers: u32, id: Id, target: *mut c_void, options: u32, out: *mut *mut c_void) -> i32;
    }
    extern "C" fn pressed(_: *mut c_void, _: *mut c_void, data: *mut c_void) -> i32 {
        // SAFETY: `data` is the AppHandle leaked below, which lives forever.
        let app = unsafe { &*(data as *const AppHandle) };
        let on = app.state::<App>().live.wanted().overlay;
        crate::set_overlay(app, !on);
        0
    }
    let keyboard = u32::from_be_bytes(*b"keyb");
    let (control, option, v) = (1 << 12, 1 << 11, 9);
    let data = Box::into_raw(Box::new(app)) as *mut c_void;
    let mut out = std::ptr::null_mut();
    // SAFETY: runs once, on the main thread, with data that is never freed.
    unsafe {
        let target = GetApplicationEventTarget();
        InstallEventHandler(target, pressed, 1, &Kind(keyboard, 5), data, &mut out);
        RegisterEventHotKey(v, control | option, Id(u32::from_be_bytes(*b"Void"), 1), target, 0, &mut out);
    }
}

/// Ask an app to quit, the way ⌘Q would. True once it's gone.
pub fn quit(path: &str) -> bool {
    for app in running(path) {
        app.terminate();
    }
    // Long enough to answer a "Save changes?".
    for _ in 0..150 {
        if running(path).is_empty() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    running(path).is_empty()
}

pub fn running(path: &str) -> Vec<Retained<objc2_app_kit::NSRunningApplication>> {
    let all = objc2_app_kit::NSWorkspace::sharedWorkspace().runningApplications();
    all.iter().filter(|a| a.bundleURL().and_then(|u| u.path()).is_some_and(|p| p.to_string() == path)).collect()
}
