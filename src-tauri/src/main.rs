//! The window. Every command here only reads; the app has no way to delete anything.

use engine::{scan, Details, Folder, Group, Item, Library, Summary};
use std::process::Command;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex, RwLock};
use tauri::State;

#[derive(Default)]
struct App {
    library: Arc<RwLock<Option<Library>>>,
    progress: Mutex<Arc<scan::Progress>>,
}

fn home() -> String {
    std::env::var("HOME").unwrap_or_default()
}

/// Runs slow work off the window's thread, so it never freezes.
async fn read<T: Send + 'static>(
    app: &State<'_, App>,
    work: impl FnOnce(&Library) -> T + Send + 'static,
) -> Result<T, String> {
    let library = app.library.clone();
    tauri::async_runtime::spawn_blocking(move || {
        library.read().unwrap().as_ref().map(work).ok_or_else(|| "Scan first".to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn start_scan(app: State<'_, App>) -> Result<Summary, String> {
    let progress = Arc::new(scan::Progress::default());
    *app.progress.lock().unwrap() = progress.clone();
    let library = app.library.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let started = std::time::Instant::now();
        let root = scan::scan(&progress);
        let found = Library::new(&home(), root);
        let mut summary = found.summary(progress.locked.load(Relaxed));
        summary.seconds = started.elapsed().as_secs_f32();
        *library.write().unwrap() = Some(found);
        summary
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn progress(app: State<'_, App>) -> (u64, u64) {
    let p = app.progress.lock().unwrap();
    (p.files.load(Relaxed), p.bytes.load(Relaxed))
}

#[tauri::command]
async fn folder(app: State<'_, App>, path: String) -> Result<Option<Folder>, String> {
    read(&app, move |l| l.folder(&path)).await
}

#[tauri::command]
async fn groups(app: State<'_, App>) -> Result<Vec<Group>, String> {
    read(&app, |l| l.groups()).await
}

#[tauri::command]
async fn easy_wins(app: State<'_, App>) -> Result<Vec<Item>, String> {
    read(&app, |l| l.easy_wins()).await
}

#[tauri::command]
async fn details(app: State<'_, App>, path: String) -> Result<Details, String> {
    read(&app, move |l| l.details(&path)).await
}

#[tauri::command]
async fn in_use(path: String) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || engine::in_use(&path))
        .await
        .map_err(|e| e.to_string())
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

fn main() {
    tauri::Builder::default()
        .manage(App::default())
        .invoke_handler(tauri::generate_handler![
            start_scan, progress, folder, groups, easy_wins, details, in_use, reveal, open_access_settings
        ])
        .run(tauri::generate_context!())
        .expect("could not open the window");
}
