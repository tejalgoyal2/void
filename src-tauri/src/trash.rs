//! Moving things to the Trash, putting them back, and emptying it.

use objc2_foundation::{NSFileManager, NSString, NSURL};
use std::path::Path;
use std::process::Command;

fn url(path: &str) -> objc2::rc::Retained<NSURL> {
    NSURL::fileURLWithPath(&NSString::from_str(path))
}

/// macOS does the moving, so the item can be put back. Returns where it landed.
pub fn to_trash(path: &str) -> Result<String, String> {
    let mut landed = None;
    NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&url(path), Some(&mut landed))
        .map_err(|e| e.localizedDescription().to_string())?;
    Ok(landed.and_then(|url| url.path()).map(|p| p.to_string()).unwrap_or_default())
}

pub fn put_back(landed: &str, original: &str) -> Result<(), String> {
    if std::fs::symlink_metadata(original).is_ok() {
        return Err("Something else has taken its place.".into());
    }
    if let Some(parent) = Path::new(original).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    NSFileManager::defaultManager().moveItemAtURL_toURL_error(&url(landed), &url(original)).map_err(|e| e.localizedDescription().to_string())
}

/// Finder can move things that need an admin password, and asks for it itself.
/// The paths are passed as arguments, so nothing in a name can act as script.
pub fn finder_to_trash(paths: &[String]) -> Result<(), String> {
    finder(
        "on run argv
           set things to {}
           repeat with one in argv
             set end of things to (POSIX file (contents of one)) as alias
           end repeat
           with timeout of 600 seconds
             tell application \"Finder\" to delete things
           end timeout
         end run",
        paths,
    )
}

pub fn empty_trash() -> Result<(), String> {
    finder("with timeout of 600 seconds\ntell application \"Finder\" to empty trash\nend timeout", &[])
}

fn finder(script: &str, arguments: &[String]) -> Result<(), String> {
    let out = Command::new("/usr/bin/osascript").arg("-e").arg(script).args(arguments).output().map_err(|e| e.to_string())?;
    if out.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&out.stderr).into_owned();
    Err(if said.contains("-1743") {
        "macOS didn't let Void ask Finder. Allow it in System Settings > Privacy & Security > Automation.".into()
    } else if said.contains("-128") {
        "Cancelled.".into()
    } else {
        said.trim().to_string()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trashed_things_can_be_put_back() {
        let home = std::env::var("HOME").unwrap();
        let path = format!("{home}/void-trash-test-{}", std::process::id());
        std::fs::write(&path, "made by a test").unwrap();
        let landed = to_trash(&path).unwrap();
        assert!(!Path::new(&path).exists() && landed.contains("/.Trash/"), "{landed}");
        put_back(&landed, &path).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "made by a test");
        assert!(put_back(&landed, &path).is_err(), "never overwrites");
        std::fs::remove_file(path).unwrap();
    }
}
