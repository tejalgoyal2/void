//! The window. Every command here only reads, except `trash`, which moves one
//! item to the Trash. Nothing is ever deleted for good.

use engine::{files::Files, overview::Overview, scan, Details, Folder, Group, Item, Library, Rescan, Summary};
use objc2_foundation::{NSFileManager, NSString, NSURL};
use std::collections::HashMap;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex, RwLock};
use tauri::{Manager, State};

/// One scanned disk each. "" is the Mac itself; drives go by their path.
type Libraries = Arc<RwLock<HashMap<String, Library>>>;

#[derive(Default)]
struct App {
    libraries: Libraries,
    progress: Mutex<Arc<scan::Progress>>,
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

#[tauri::command]
fn drives() -> Vec<scan::Drive> {
    scan::drives()
}

#[tauri::command]
async fn start_scan(app: State<'_, App>, drive: String) -> Result<Summary, String> {
    let progress = new_progress(&app);
    let libraries = app.libraries.clone();
    slow(move || {
        // Only the Mac or a drive that is really plugged in.
        if !drive.is_empty() && !scan::drives().iter().any(|d| d.path == drive) {
            return Err("That drive isn't connected.".into());
        }
        let started = std::time::Instant::now();
        let mut found = if drive.is_empty() {
            let root = scan::scan_at(std::path::Path::new(scan::DATA), &progress);
            Library::mac(&home(), root)
        } else {
            let root = scan::scan_at(std::path::Path::new(&drive), &progress);
            Library::drive(&home(), &drive, root)
        };
        found.locked = progress.locked.load(Relaxed);
        found.seconds = started.elapsed().as_secs_f32();
        let summary = found.summary();
        libraries.write().unwrap().insert(drive, found);
        Ok(summary)
    })
    .await
}

/// Scan one folder again and leave the rest as it was.
#[tauri::command]
async fn rescan(app: State<'_, App>, drive: String, path: String) -> Result<Rescan, String> {
    let real = read(&app, drive.clone(), {
        let path = path.clone();
        move |l| l.real(&path)
    })
    .await?;
    let progress = new_progress(&app);
    let libraries = app.libraries.clone();
    slow(move || {
        // Scanned before locking, so the screen stays usable meanwhile.
        let fresh = std::fs::symlink_metadata(&real).is_ok_and(|m| m.is_dir()).then(|| {
            let name = path.rsplit('/').next().unwrap_or_default().to_string();
            scan::Node { name, ..scan::scan_at(&real, &progress) }
        });
        let mut all = libraries.write().unwrap();
        all.get_mut(&drive).map(|l| l.replace(&path, fresh)).ok_or_else(|| "Scan first".to_string())
    })
    .await
}

#[tauri::command]
async fn summary(app: State<'_, App>, drive: String) -> Result<Summary, String> {
    read(&app, drive, |l| l.summary()).await
}

#[tauri::command]
fn progress(app: State<'_, App>) -> (u64, u64) {
    let p = app.progress.lock().unwrap();
    (p.files.load(Relaxed), p.bytes.load(Relaxed))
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
async fn overview(app: State<'_, App>) -> Result<Overview, String> {
    read(&app, String::new(), |l| l.overview()).await
}

#[tauri::command]
async fn yours(app: State<'_, App>) -> Result<Vec<Item>, String> {
    read(&app, String::new(), |l| l.yours()).await
}

#[tauri::command]
async fn others(app: State<'_, App>) -> Result<Vec<Item>, String> {
    read(&app, String::new(), |l| l.others()).await
}

#[tauri::command]
async fn groups(app: State<'_, App>) -> Result<Vec<Group>, String> {
    read(&app, String::new(), |l| l.groups()).await
}

#[tauri::command]
async fn easy_wins(app: State<'_, App>) -> Result<Vec<Item>, String> {
    read(&app, String::new(), |l| l.easy_wins()).await
}

#[tauri::command]
async fn details(app: State<'_, App>, drive: String, path: String) -> Result<Details, String> {
    read(&app, drive, move |l| l.details(&path)).await
}

#[tauri::command]
async fn in_use(path: String) -> Result<Vec<String>, String> {
    slow(move || Ok(engine::in_use(&path))).await
}

/// macOS does the moving, so the item can be put back from the Trash.
/// Returns where it landed.
fn move_to_trash(path: &str) -> Result<String, String> {
    let url = NSURL::fileURLWithPath(&NSString::from_str(path));
    let mut landed = None;
    NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&url, Some(&mut landed))
        .map_err(|e| e.localizedDescription().to_string())?;
    Ok(landed.and_then(|url| url.path()).map(|p| p.to_string()).unwrap_or_default())
}

#[tauri::command]
async fn trash(app: State<'_, App>, drive: String, path: String) -> Result<(), String> {
    let libraries = app.libraries.clone();
    slow(move || {
        // Checked here, not just on screen.
        if let Some(why) = libraries.read().unwrap().get(&drive).ok_or("Scan first")?.refusal(&path) {
            return Err(why.to_string());
        }
        // A shortcut part way along could lead somewhere the check never saw.
        let parent = Path::new(&path).parent().ok_or("Nothing to move")?;
        if std::fs::canonicalize(parent).map_err(|e| e.to_string())? != parent {
            return Err("The way to this goes through a shortcut. Use Finder for this one.".into());
        }
        let meta = std::fs::symlink_metadata(&path).map_err(|_| "It's already gone. Rescan to update.")?;
        let bytes = if meta.is_dir() { 0 } else { scan::on_disk(&meta) };
        let landed = move_to_trash(&path)?;
        if let Some(library) = libraries.write().unwrap().get_mut(&drive) {
            library.moved(&path, &landed, bytes);
        }
        Ok(())
    })
    .await
}

#[tauri::command]
fn open_trash() -> Result<(), String> {
    Command::new("/usr/bin/open").arg(format!("{}/.Trash", home())).status().map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command]
fn reveal(path: String) -> Result<(), String> {
    // "-R" shows the item in Finder. It never opens or runs it.
    Command::new("/usr/bin/open").arg("-R").arg(&path).status().map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command]
fn open_access_settings() -> Result<(), String> {
    Command::new("/usr/bin/open")
        .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles")
        .status()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Mouse tools such as Mac Mouse Fix turn the side buttons into a swipe, which
/// never reaches the page. Plain side buttons already arrive there by themselves.
fn forward_swipes(window: tauri::WebviewWindow) {
    use objc2_app_kit::{NSEvent, NSEventMask};
    let block = block2::RcBlock::new(move |event: std::ptr::NonNull<NSEvent>| {
        // SAFETY: AppKit hands the monitor a live event.
        let sideways = unsafe { event.as_ref() }.deltaX();
        if sideways != 0.0 {
            let _ = window.eval(if sideways > 0.0 { "back()" } else { "forward()" });
        }
        event.as_ptr()
    });
    // SAFETY: the block returns the event it was given, untouched.
    let monitor = unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(NSEventMask::Swipe, &block) };
    std::mem::forget(monitor); // listens for as long as the app is open
}

fn main() {
    tauri::Builder::default()
        .manage(App::default())
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                forward_swipes(window);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            drives, start_scan, rescan, summary, progress, folder, files, overview, yours, others, groups, easy_wins, details, in_use, reveal,
            open_access_settings, trash, open_trash
        ])
        .run(tauri::generate_context!())
        .expect("could not open the window");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trashed_things_can_be_put_back() {
        let path = format!("{}/void-trash-test-{}", home(), std::process::id());
        std::fs::write(&path, "made by a test").unwrap();
        let landed = move_to_trash(&path).unwrap();
        assert!(!Path::new(&path).exists());
        assert!(landed.contains("/.Trash/"), "{landed}");
        assert_eq!(std::fs::read_to_string(&landed).unwrap(), "made by a test");
        std::fs::remove_file(landed).unwrap();
    }
}
