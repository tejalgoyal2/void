//! The numbers for the menu and the game overlay, and the overlay's small box of
//! plain text. It's drawn by hand, which costs far less than a web page would.

use engine::live::{Battery, Reading};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{define_class, msg_send, AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{NSAttributedStringNSStringDrawing, NSBezierPath, NSColor, NSFont, NSFontAttributeName, NSForegroundColorAttributeName, NSView};
use objc2_foundation::{NSAttributedString, NSDictionary, NSPoint, NSRect, NSSize, NSString};
use std::cell::RefCell;

#[derive(Clone, PartialEq)]
pub struct Line {
    pub label: String,
    pub value: String,
    /// Running hot or nearly full.
    pub high: bool,
}

/// Disk space counts in 1000s, as Finder does.
pub fn gb(bytes: u64) -> String {
    let n = bytes as f64 / 1e9;
    format!("{n:.*} GB", usize::from(n < 99.5))
}

/// Memory is counted in 1024s, like the number on the box.
fn gib(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / (1u64 << 30) as f64)
}

fn battery(b: &Battery) -> Line {
    let flow = if b.watts.abs() < 0.5 { String::new() } else { format!(" {:+.0} W", b.watts).replace('-', "−") };
    Line { label: if b.charging { "Charging" } else { "Battery" }.into(), value: format!("{}%{flow}", b.percent), high: !b.plugged && b.percent <= 10 }
}

/// One line for each id, leaving out what this Mac doesn't report. `screens` are
/// the ones to give a frame rate for, each with its name.
pub fn lines(r: &Reading, ids: &[String], screens: &[(u32, String)]) -> Vec<Line> {
    let line = |label: &str, value: String, high: bool| Line { label: label.into(), value, high };
    let one = |id: &str| match id {
        "cpu" => Some(line("CPU", format!("{:.0}%", r.cpu), r.cpu >= 90.0)),
        "gpu" => r.gpu.map(|v| line("GPU", format!("{v:.0}%"), v >= 97.0)),
        "memory" => Some(line("RAM", gib(r.memory_used), r.pressure > 1)),
        "gpu_memory" => r.gpu_memory.map(|m| line("GPU RAM", gib(m), false)),
        "battery" => r.battery.as_ref().map(battery),
        "temperature" => r.temperature.map(|t| line("Chip heat", format!("{t:.0}°C"), t >= 95.0)),
        _ => None,
    };
    let mut out = Vec::new();
    for id in ids {
        if id == "fps" {
            out.extend(screens.iter().filter_map(|(id, name)| Some(line(name, format!("{:.0} fps", r.fps.get(id)?), false))));
        } else {
            out.extend(one(id));
        }
    }
    out
}

const ROW: f64 = 18.0;
const SIDE: f64 = 14.0;
/// How wide one letter is. They're all the same in this font.
const LETTER: f64 = 7.3;

#[derive(Default)]
pub struct State {
    lines: RefCell<Vec<Line>>,
}

define_class!(
    // SAFETY: NSView has no subclassing rules we break, and there's no Drop.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "VoidGauges"]
    #[ivars = State]
    pub struct Gauges;

    impl Gauges {
        #[unsafe(method(isFlipped))]
        fn flipped(&self) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw(&self, _dirty: NSRect) {
            self.paint();
        }
    }
);

impl Gauges {
    pub fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(State::default());
        // SAFETY: NSView's ordinary init.
        unsafe { msg_send![super(this), init] }
    }

    pub fn set(&self, lines: Vec<Line>) {
        let state = self.ivars();
        if *state.lines.borrow() != lines {
            *state.lines.borrow_mut() = lines;
            self.setNeedsDisplay(true);
        }
    }

    pub fn size(&self) -> NSSize {
        let lines = self.ivars().lines.borrow();
        let longest = lines.iter().map(|l| l.label.chars().count() + l.value.chars().count() + 2).max().unwrap_or(0);
        // Wide enough from the start that it doesn't shift about as numbers change.
        NSSize::new(longest.max(21) as f64 * LETTER + 2.0 * SIDE, lines.len() as f64 * ROW + 16.0)
    }

    fn paint(&self) {
        let state = self.ivars();
        let bounds = self.bounds();
        NSColor::colorWithWhite_alpha(0.0, 0.78).setFill();
        NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(bounds, 6.0, 6.0).fill();
        let colour = |r, g, b| NSColor::colorWithSRGBRed_green_blue_alpha(r, g, b, 1.0);
        let (soft, strong, high) = (colour(0.76, 0.86, 0.79), colour(0.22, 1.0, 0.42), colour(1.0, 0.7, 0.33));
        let mut middle = 8.0 + ROW / 2.0;
        for line in state.lines.borrow().iter() {
            write(&line.label, &soft, SIDE, middle, false);
            write(&line.value, if line.high { &high } else { &strong }, bounds.size.width - SIDE, middle, true);
            middle += ROW;
        }
    }
}

/// Draws one piece of text centred on `middle`.
fn write(text: &str, colour: &NSColor, x: f64, middle: f64, from_right: bool) {
    // SAFETY: a plain number AppKit defines.
    let font = NSFont::monospacedSystemFontOfSize_weight(12.0, unsafe { objc2_app_kit::NSFontWeightMedium });
    // SAFETY: the keys are AppKit's own, each with the kind of value it expects.
    unsafe {
        let style = NSDictionary::from_slices::<NSString>(&[NSFontAttributeName, NSForegroundColorAttributeName], &[font.as_ref() as &AnyObject, colour.as_ref()]);
        let text = NSAttributedString::initWithString_attributes(NSAttributedString::alloc(), &NSString::from_str(text), Some(&style));
        let size = text.size();
        text.drawAtPoint(NSPoint::new(if from_right { x - size.width } else { x }, middle - size.height / 2.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_sensors_leave_no_line() {
        let battery = Battery { percent: 64, plugged: false, charging: false, watts: -12.4, charger: None, minutes: None, temperature: None };
        let r = Reading { fps: [(2, 74.6)].into(), cpu: 41.6, memory_used: 12 << 30, memory_total: 24 << 30, pressure: 1, battery: Some(battery), ..Reading::default() };
        let screens = [(1, "Built-in".to_string()), (2, "Desk".to_string())];
        let ids = ["fps", "cpu", "gpu", "memory", "gpu_memory", "battery"].map(String::from);
        let shown: Vec<_> = lines(&r, &ids, &screens).into_iter().map(|l| (l.label, l.value)).collect();
        assert_eq!(shown, [("Desk", "75 fps"), ("CPU", "42%"), ("RAM", "12.0 GB"), ("Battery", "64% −12 W")].map(|(a, b)| (a.to_string(), b.to_string())));
    }
}
