//! Void's window and the commands it can call.
//!
//! Everything here only reads, except `remove` (moves to the Trash), `put_back`
//! (undoes that) and `empty_trash`, each of which the person asks for.

mod gauges;
mod live;
mod native;
mod settings;
mod trash;

use engine::files::Files;
use engine::uninstall::{Installed, Leftover};
use engine::{remove, scan, Details, Folder, Library, Rescan, Summary};
use serde::Serialize;
use settings::Settings;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::process::Command;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex, RwLock};
use tauri::{AppHandle, Manager, RunEvent, State, WebviewUrl, WebviewWindowBuilder, WindowEvent};

/// One scanned disk each. "" is the Mac itself; drives go by their path.
type Libraries = Arc<RwLock<HashMap<String, Library>>>;

/// Something moved to the Trash, and how to undo it.
struct Move {
    drive: String,
    from: String,
    landed: String,
    bytes: u64,
}

pub struct App {
    libraries: Libraries,
    progress: Mutex<Arc<scan::Progress>>,
    moves: Arc<Mutex<Vec<Move>>>,
    pub live: Arc<live::Live>,
    pub settings: Mutex<Settings>,
}

fn home() -> String {
    std::env::var("HOME").unwrap_or_default()
}

/// Runs slow work off the window's thread, so it never freezes.
async fn slow<T: Send + 'static>(work: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(|e| e.to_string())?
}

async fn read<T: Send + 'static>(
    app: &State<'_, App>,
    drive: String,
    work: impl FnOnce(&Library) -> T + Send + 'static,
) -> Result<T, String> {
    let libraries = app.libraries.clone();
    slow(move || libraries.read().unwrap().get(&drive).map(work).ok_or_else(|| "Scan first".to_string())).await
}

fn new_progress(app: &State<'_, App>) -> Arc<scan::Progress> {
    let progress = Arc::new(scan::Progress::default());
    *app.progress.lock().unwrap() = progress.clone();
    progress
}

/* Looking */

#[tauri::command]
fn drives() -> Vec<scan::Drive> {
    scan::drives()
}

/// Free and total space, without scanning anything.
#[tauri::command]
fn space() -> (u64, u64) {
    let (total, free) = scan::space(scan::DATA);
    (free, total)
}

#[tauri::command]
async fn start_scan(app: State<'_, App>, drive: String) -> Result<Summary, String> {
    let progress = new_progress(&app);
    let libraries = app.libraries.clone();
    let mac = drive.is_empty();
    let summary = slow(move || {
        // Only the Mac or a drive that is really plugged in.
        if !drive.is_empty() && !scan::drives().iter().any(|d| d.path == drive) {
            return Err("That drive isn't connected.".into());
        }
        let started = std::time::Instant::now();
        let root = scan::scan_at(Path::new(if drive.is_empty() { scan::DATA } else { &drive }), &progress);
        let mut found = if drive.is_empty() { Library::mac(&home(), root) } else { Library::drive(&home(), &drive, root) };
        found.locked = progress.locked.load(Relaxed);
        found.seconds = started.elapsed().as_secs_f32();
        let summary = found.summary();
        libraries.write().unwrap().insert(drive, found);
        Ok(summary)
    })
    .await?;
    let mut settings = app.settings.lock().unwrap();
    if mac && !settings.scanned {
        settings.scanned = true;
        settings::save(&settings);
    }
    Ok(summary)
}

#[tauri::command]
fn progress(app: State<'_, App>) -> (u64, u64) {
    let p = app.progress.lock().unwrap();
    (p.files.load(Relaxed), p.bytes.load(Relaxed))
}

/// Everything the first three pages show, worked out from the last scan.
#[derive(Serialize)]
struct Survey {
    home: String,
    summary: Summary,
    slices: Vec<engine::tips::Slice>,
    tips: Vec<engine::tips::Tip>,
    apps: Vec<Installed>,
    leftovers: Vec<Leftover>,
}

#[tauri::command]
async fn survey(app: State<'_, App>) -> Result<Survey, String> {
    read(&app, String::new(), |l| {
        let (apps, leftovers) = (l.installed(), l.leftovers());
        Survey { home: l.home.clone(), summary: l.summary(), slices: l.slices(&apps), tips: l.tips(&apps, &leftovers), apps, leftovers }
    })
    .await
}

#[tauri::command]
async fn folder(app: State<'_, App>, drive: String, path: String) -> Result<Option<Folder>, String> {
    read(&app, drive, move |l| l.folder(&path)).await
}

#[tauri::command]
async fn files(app: State<'_, App>, drive: String, kind: String, old: bool, everything: bool) -> Result<Files, String> {
    read(&app, drive, move |l| l.files(&kind, old, everything)).await
}

#[tauri::command]
async fn details(app: State<'_, App>, drive: String, path: String) -> Result<Details, String> {
    read(&app, drive, move |l| l.details(&path)).await
}

/// Scan one folder again and leave the rest as it was.
#[tauri::command]
async fn rescan(app: State<'_, App>, drive: String, path: String) -> Result<Rescan, String> {
    let wanted = path.clone();
    let real = read(&app, drive.clone(), move |l| l.real(&wanted)).await?;
    let progress = new_progress(&app);
    let libraries = app.libraries.clone();
    slow(move || {
        // Scanned before locking, so the screen stays usable meanwhile.
        let fresh = std::fs::symlink_metadata(&real).is_ok_and(|m| m.is_dir()).then(|| {
            let name = path.rsplit('/').next().unwrap_or_default().to_string();
            scan::Node { name, ..scan::scan_at(&real, &progress) }
        });
        let mut all = libraries.write().unwrap();
        let library = all.get_mut(&drive).ok_or("Scan first")?;
        let result = library.replace(&path, fresh);
        if drive.is_empty() {
            library.find_new_apps();
        }
        Ok(result)
    })
    .await
}

#[tauri::command]
fn reveal(path: String) -> Result<(), String> {
    // "-R" shows the item in Finder. It never opens or runs it.
    open(&["-R", &path])
}

#[tauri::command]
fn open_access_settings() -> Result<(), String> {
    open(&["x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles"])
}

fn open(arguments: &[&str]) -> Result<(), String> {
    Command::new("/usr/bin/open").args(arguments).status().map(|_| ()).map_err(|e| e.to_string())
}

/* Removing */

#[derive(Serialize)]
struct Failure {
    path: String,
    why: String,
}

#[derive(Serialize)]
struct Outcome {
    moved: Vec<String>,
    failed: Vec<Failure>,
}

/// Why this path can't go, or `None`. Checked here, not just on screen.
fn blocked(library: &Library, path: &str, pieces: &HashSet<String>) -> Option<String> {
    if let Some(why) = library.refusal(path) {
        // Pieces of an app may sit in the Mac-wide Library, which is otherwise off limits.
        if !pieces.contains(path) || remove::leftover_refusal(path, &library.home).is_some() {
            return Some(why.to_string());
        }
    }
    // A shortcut part way along could lead somewhere the check never saw.
    let parent = Path::new(path).parent()?;
    match std::fs::canonicalize(parent) {
        Ok(real) if real == parent => None,
        Ok(_) => Some("The way to this goes through a shortcut. Use Finder for this one.".into()),
        Err(e) => Some(e.to_string()),
    }
}

/// Move things to the Trash. Void tries first; what needs a password goes to
/// Finder in one go, so macOS asks once.
#[tauri::command]
async fn remove(app: State<'_, App>, drive: String, paths: Vec<String>) -> Result<Outcome, String> {
    let (libraries, moves) = (app.libraries.clone(), app.moves.clone());
    slow(move || {
        let mut failed = Vec::new();
        let (mut ours, mut finders) = (Vec::new(), Vec::new());
        {
            let all = libraries.read().unwrap();
            let library = all.get(&drive).ok_or("Scan first")?;
            let pieces: HashSet<String> = if paths.iter().any(|p| library.refusal(p).is_some()) {
                let apps = library.installed().into_iter().flat_map(|a| a.pieces);
                apps.chain(library.leftovers().into_iter().flat_map(|l| l.pieces)).map(|p| p.path).collect()
            } else {
                HashSet::new()
            };
            // SAFETY: always succeeds.
            let me = unsafe { libc::getuid() };
            for path in paths {
                let Ok(meta) = std::fs::symlink_metadata(&path) else { continue };
                if let Some(why) = blocked(library, &path, &pieces) {
                    failed.push(Failure { path, why });
                    continue;
                }
                let bytes = if meta.is_dir() { 0 } else { scan::on_disk(&meta) };
                let admin = path.starts_with("/Library/") || std::os::unix::fs::MetadataExt::uid(&meta) != me;
                if admin { &mut finders } else { &mut ours }.push((path, bytes));
            }
        }
        let mut done = Vec::new();
        // The password comes first: if it's cancelled, nothing else has been touched.
        let mut cancelled = false;
        let ask_finder = |items: Vec<(String, u64)>, done: &mut Vec<Move>, failed: &mut Vec<Failure>| {
            let names: Vec<String> = items.iter().map(|i| i.0.clone()).collect();
            let why = if names.is_empty() { None } else { trash::finder_to_trash(&names).err() };
            for (from, bytes) in items {
                if std::fs::symlink_metadata(&from).is_err() {
                    done.push(Move { drive: drive.clone(), from, landed: String::new(), bytes });
                } else {
                    failed.push(Failure { path: from, why: why.clone().unwrap_or_else(|| "macOS wouldn't let it go.".into()) });
                }
            }
            why.as_deref() == Some("Cancelled.")
        };
        if !finders.is_empty() {
            cancelled = ask_finder(finders, &mut done, &mut failed);
        }
        if !cancelled {
            let mut stubborn = Vec::new();
            for (from, bytes) in ours {
                if from.contains("/Library/LaunchAgents/") {
                    // Stop it now, or it keeps running until you log out.
                    // SAFETY: always succeeds.
                    let domain = format!("gui/{}", unsafe { libc::getuid() });
                    let _ = Command::new("/bin/launchctl").args(["bootout", &domain, &from]).output();
                }
                match trash::to_trash(&from) {
                    Ok(landed) => done.push(Move { drive: drive.clone(), from, landed, bytes }),
                    Err(_) => stubborn.push((from, bytes)),
                }
            }
            if !stubborn.is_empty() {
                ask_finder(stubborn, &mut done, &mut failed);
            }
        }
        if let Some(library) = libraries.write().unwrap().get_mut(&drive) {
            for m in &done {
                library.moved(&m.from, &m.landed, m.bytes);
            }
        }
        let moved = done.iter().map(|m| m.from.clone()).collect();
        if !done.is_empty() {
            *moves.lock().unwrap() = done;
        }
        Ok(Outcome { moved, failed })
    })
    .await
}

/// Undo the last `remove`. Returns how many things couldn't go back.
#[tauri::command]
async fn put_back(app: State<'_, App>) -> Result<usize, String> {
    let (libraries, moves) = (app.libraries.clone(), app.moves.clone());
    slow(move || {
        let last = std::mem::take(&mut *moves.lock().unwrap());
        let mut stuck = 0;
        for m in last {
            if m.landed.is_empty() || trash::put_back(&m.landed, &m.from).is_err() {
                stuck += 1;
                continue;
            }
            if let Some(library) = libraries.write().unwrap().get_mut(&m.drive) {
                library.moved(&m.landed, &m.from, m.bytes);
            }
        }
        if let Some(library) = libraries.write().unwrap().get_mut("") {
            library.find_new_apps();
        }
        Ok(stuck)
    })
    .await
}

/// Everything in the Trash goes for good. The page asks first.
#[tauri::command]
async fn empty_trash(app: State<'_, App>) -> Result<(), String> {
    let (libraries, moves) = (app.libraries.clone(), app.moves.clone());
    slow(move || {
        trash::empty_trash()?;
        moves.lock().unwrap().clear();
        if let Some(library) = libraries.write().unwrap().get_mut("") {
            let bin = format!("{}/.Trash", library.home);
            library.replace(&bin, Some(scan::Node { name: ".Trash".into(), ..scan::Node::default() }));
        }
        Ok(())
    })
    .await
}

/// Programs that have something open in there.
#[tauri::command]
async fn in_use(path: String) -> Result<Vec<String>, String> {
    slow(move || Ok(engine::in_use(&path))).await
}

#[tauri::command]
fn running(path: String) -> bool {
    !native::running(&path).is_empty()
}

#[tauri::command]
async fn quit_app(path: String) -> Result<bool, String> {
    slow(move || Ok(native::quit(&path))).await
}

/* Stats */

#[derive(Serialize)]
struct LiveNow {
    overlay: bool,
    game: Option<live::Game>,
}

#[tauri::command]
fn live_now(app: State<'_, App>) -> LiveNow {
    LiveNow { overlay: app.live.wanted().overlay, game: app.live.game.lock().unwrap().clone() }
}

#[tauri::command]
fn screens() -> Vec<engine::live::Screen> {
    engine::live::screens()
}

/// Things that don't change from second to second.
#[derive(Serialize)]
struct Facts {
    chip: String,
    cores: usize,
    memory: u64,
    health: Option<engine::live::Health>,
}

#[tauri::command]
async fn facts() -> Result<Facts, String> {
    slow(|| {
        let ask = |name: &str| {
            let out = Command::new("/usr/sbin/sysctl").args(["-n", name]).output();
            out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
        };
        Ok(Facts {
            chip: ask("machdep.cpu.brand_string"),
            cores: std::thread::available_parallelism().map_or(1, |n| n.get()),
            memory: ask("hw.memsize").parse().unwrap_or(0),
            health: engine::live::health(),
        })
    })
    .await
}

/// The Stats page is switched on and in view, or no longer.
#[tauri::command]
fn watch(app: State<'_, App>, page: bool) {
    app.live.change(|w| w.page = page);
}

pub fn set_overlay(app: &AppHandle, on: bool) {
    app.state::<App>().live.change(|w| w.overlay = on);
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || native::reflect(&handle));
    let _ = tauri::Emitter::emit(app, "overlay", on);
}

#[tauri::command]
fn switch_overlay(app: AppHandle, on: bool) {
    set_overlay(&app, on);
}

/* Settings and the window */

#[tauri::command]
fn get_settings(app: State<'_, App>) -> Settings {
    app.settings.lock().unwrap().clone()
}

#[tauri::command]
fn set_settings(app: AppHandle, settings: Settings) {
    let state = app.state::<App>();
    let bar = settings.menu_bar;
    settings::save(&settings);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_theme(Some(settings.look().0));
    }
    *state.settings.lock().unwrap() = settings;
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || native::show_bar(&handle, bar));
}

pub fn open_window(app: &AppHandle) {
    let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    let (theme, background) = app.state::<App>().settings.lock().unwrap().look();
    let built = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
        .title("Void")
        .theme(Some(theme))
        .background_color(background)
        .inner_size(1100.0, 740.0)
        .min_inner_size(860.0, 520.0)
        .build();
    if let Ok(window) = built {
        let _ = window.set_focus();
        let app = app.clone();
        window.on_window_event(move |event| {
            if matches!(event, WindowEvent::Destroyed) {
                closed(&app);
            }
        });
    }
}

/// With the window gone, let go of everything it needed.
fn closed(app: &AppHandle) {
    let state = app.state::<App>();
    state.live.change(|w| w.page = false);
    state.libraries.write().unwrap().clear();
    if state.settings.lock().unwrap().menu_bar {
        let _ = app.set_activation_policy(tauri::ActivationPolicy::Accessory);
    }
}

/// Mouse tools such as Mac Mouse Fix turn the side buttons into a swipe, which
/// never reaches the page. Plain side buttons already arrive there by themselves.
fn forward_swipes(app: AppHandle) {
    use objc2_app_kit::{NSEvent, NSEventMask};
    let block = block2::RcBlock::new(move |event: std::ptr::NonNull<NSEvent>| {
        // SAFETY: AppKit hands the monitor a live event.
        let sideways = unsafe { event.as_ref() }.deltaX();
        if let (true, Some(window)) = (sideways != 0.0, app.get_webview_window("main")) {
            let _ = window.eval(if sideways > 0.0 { "back()" } else { "forward()" });
        }
        event.as_ptr()
    });
    // SAFETY: the block returns the event it was given, untouched.
    let monitor = unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::Swipe, &block) };
    std::mem::forget(monitor); // listens for as long as the app is open
}

fn main() {
    let app = tauri::Builder::default()
        .manage(App {
            libraries: Libraries::default(),
            progress: Mutex::default(),
            moves: Arc::default(),
            live: Arc::default(),
            settings: Mutex::new(settings::load()),
        })
        .setup(|app| {
            let handle = app.handle().clone();
            let state = app.state::<App>();
            native::show_bar(&handle, state.settings.lock().unwrap().menu_bar);
            native::listen_for_shortcut(handle.clone());
            forward_swipes(handle.clone());
            state.live.start(handle.clone(), |app, reading, wanted| {
                let (handle, reading) = (app.clone(), reading.clone());
                let _ = app.run_on_main_thread(move || native::show(&handle, &reading, wanted));
            });
            open_window(&handle);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            drives, space, start_scan, progress, survey, folder, details, files, rescan, reveal, open_access_settings, remove, put_back, empty_trash, running, quit_app, in_use,
            live_now, screens, facts, watch, switch_overlay, get_settings, set_settings
        ])
        .build(tauri::generate_context!())
        .expect("could not open the window");
    app.run(|app, event| match event {
        // Closing the window leaves the menu bar item, unless that's turned off.
        RunEvent::ExitRequested { api, code: None, .. } if app.state::<App>().settings.lock().unwrap().menu_bar => api.prevent_exit(),
        RunEvent::Reopen { .. } => open_window(app),
        _ => {}
    });
}
