//! What Void is willing to move to the Trash.
//!
//! The rule of the house again: when in doubt, leave it. Anything refused here
//! can still be removed by hand in Finder.

use crate::apps::App;
use crate::know::{self, Safety};

pub const IN_TRASH: &str = "Already in the Trash. Empty the Trash to get the space back.";
const NOT_YOURS: &str = "This belongs to macOS or to the whole Mac, so Void leaves it alone.";
const MAIN_FOLDER: &str = "One of your Mac's main folders. Open it and pick what's inside.";
const CLOUD: &str = "This syncs with the cloud, so deleting it here deletes it everywhere. Use Finder.";
const SECRETS: &str = "Your keys and passwords live here.";
const PIECE: &str = "A piece of a bigger item. Removing pieces breaks it.";
const NEEDED: &str = "Your Mac or your apps need this.";

/// Folders in your home that stay. What's inside them can go.
const STAYS: &[&str] = &[
    "Applications", "Desktop", "Documents", "Downloads", "Movies", "Music", "Pictures", "Public", "Library",
    "Library/Application Scripts", "Library/Application Support", "Library/Caches", "Library/Containers",
    "Library/Group Containers", "Library/HTTPStorages", "Library/Logs", "Library/Preferences",
    "Library/Saved Application State", "Library/WebKit",
];

/// Things that look like folders but are one item to the person who owns them.
const WHOLE: &[&str] = &[".app", ".photoslibrary", ".fcpbundle", ".imovielibrary", ".tvlibrary", ".musiclibrary", ".utm", ".pvm"];

fn inside<'a>(path: &'a str, folder: &str) -> Option<&'a str> {
    path.strip_prefix(folder)?.strip_prefix('/')
}

fn is_or_inside(path: &str, folder: &str) -> bool {
    path == folder || inside(path, folder).is_some()
}

/// Why this can't be moved to the Trash, or `None` if it can.
/// `drive` is "" for the Mac, or the external drive the path is on.
pub fn refusal(path: &str, home: &str, apps: &[App], drive: &str) -> Option<&'static str> {
    // Only plain full paths: no "..", no "//", no trailing "/".
    if !path.starts_with('/') || path.split('/').skip(1).any(|p| matches!(p, "" | "." | "..")) {
        return Some(NOT_YOURS);
    }
    let names: Vec<&str> = path.split('/').collect();
    let piece = names[..names.len() - 1].iter().any(|n| WHOLE.iter().any(|w| n.to_lowercase().ends_with(w)));

    if !drive.is_empty() {
        let Some(rest) = inside(path, drive) else { return Some(NOT_YOURS) };
        return match rest.split('/').next().unwrap_or_default() {
            ".Trashes" => Some(IN_TRASH),
            ".Spotlight-V100" | ".fseventsd" | ".DocumentRevisions-V100" | ".TemporaryItems" => Some(NEEDED),
            _ => piece.then_some(PIECE),
        };
    }

    if is_or_inside(path, &format!("{home}/.Trash")) {
        return Some(IN_TRASH);
    }
    let mine = inside(path, home);
    if mine.is_none() && inside(path, "/Applications").is_none() && inside(path, "/Users/Shared").is_none() {
        return Some(if path == home { MAIN_FOLDER } else { NOT_YOURS });
    }
    if mine.is_some_and(|m| STAYS.contains(&m)) || path == "/Applications/Utilities" {
        return Some(MAIN_FOLDER);
    }
    if let Some(mine) = mine {
        if is_or_inside(mine, "Library/Mobile Documents") || is_or_inside(mine, "Library/CloudStorage") {
            return Some(CLOUD);
        }
        if is_or_inside(mine, ".ssh") || is_or_inside(mine, "Library/Keychains") {
            return Some(SECRETS);
        }
    }
    if piece {
        return Some(PIECE);
    }
    (know::explain(path, home, apps).safety == Safety::Keep).then_some(NEEDED)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: &str = "/Users/me";

    fn no(path: &str) -> Option<&'static str> {
        refusal(path, HOME, &[], "")
    }

    #[test]
    fn your_own_things_can_go() {
        for path in [
            "/Users/me/Downloads/old.dmg",
            "/Users/me/Library/Caches/pip",
            "/Users/me/.ollama",
            "/Users/me/code/site/node_modules",
            "/Users/me/Pictures/Photos Library.photoslibrary",
            "/Applications/Thing.app",
            "/Users/Shared/game",
        ] {
            assert_eq!(no(path), None, "{path}");
        }
    }

    #[test]
    fn macos_and_main_folders_stay() {
        for path in [
            "/", "/Users", "/Users/me", "/Users/other/x", "/Applications", "/Applications/Utilities",
            "/System/Library/x", "/Library/Caches/x", "/private/var/vm", "/usr/local/bin",
            "/Users/me/Documents", "/Users/me/Library", "/Users/me/Library/Caches",
            "/Users/me/Downloads/../.ssh", "/Users/me//Documents", "/Users/me/x/", "Downloads/x",
        ] {
            assert!(no(path).is_some(), "{path}");
        }
    }

    #[test]
    fn keys_cloud_trash_and_pieces_stay() {
        for path in [
            "/Users/me/.ssh/id_ed25519",
            "/Users/me/Library/Keychains/login.keychain-db",
            "/Users/me/Library/Mobile Documents/com~apple~CloudDocs/x",
            "/Users/me/Library/CloudStorage/Dropbox/x",
            "/Users/me/.Trash/old",
            "/Applications/Thing.app/Contents",
            "/Users/me/Pictures/Photos Library.photoslibrary/originals",
            "/Users/me/Library/Containers/com.apple.Notes",
        ] {
            assert!(no(path).is_some(), "{path}");
        }
    }

    #[test]
    fn drives_keep_their_bookkeeping() {
        let on = |path| refusal(path, HOME, &[], "/Volumes/Card");
        assert_eq!(on("/Volumes/Card/videos/a.mov"), None);
        for path in ["/Volumes/Card", "/Volumes/Other/a", "/Users/me/x", "/Volumes/Card/.Trashes/501/a", "/Volumes/Card/.fseventsd"] {
            assert!(on(path).is_some(), "{path}");
        }
    }
}
