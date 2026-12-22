//! The "files" screen: what your big files are, whatever folder they're in.

use crate::know::{self, Safety};
use crate::scan::Node;
use crate::Library;
use serde::Serialize;
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

const SHOWN: usize = 200;
const YEAR: i64 = 365 * 24 * 60 * 60;

#[derive(Serialize)]
pub struct Found {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub changed: i64,
    pub kind: &'static str,
    /// A whole library (Photos, Final Cut) shown as one thing.
    pub bundle: bool,
}

#[derive(Serialize)]
pub struct Files {
    /// Size of each kind, so you can see where to look first.
    pub totals: HashMap<&'static str, u64>,
    pub count: usize,
    pub size: u64,
    pub items: Vec<Found>,
}

pub fn kind_of(name: &str) -> &'static str {
    let ext = name.rsplit_once('.').map(|x| x.1.to_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "mp4" | "mov" | "mkv" | "avi" | "m4v" | "webm" | "wmv" | "mpg" | "mpeg" | "flv" | "3gp" | "mts" | "m2ts" => "videos",
        "jpg" | "jpeg" | "png" | "heic" | "heif" | "gif" | "tif" | "tiff" | "bmp" | "webp" | "psd" | "raw" | "cr2" | "cr3" | "nef" | "arw" | "dng" => "photos",
        "mp3" | "m4a" | "wav" | "flac" | "aac" | "aif" | "aiff" | "ogg" | "wma" => "audio",
        "zip" | "rar" | "7z" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "zst" => "zips",
        "dmg" | "iso" | "pkg" | "xip" | "ipsw" | "img" => "installers",
        "pdf" | "doc" | "docx" | "ppt" | "pptx" | "xls" | "xlsx" | "key" | "pages" | "numbers" | "epub" | "csv" => "documents",
        _ => "other",
    }
}

/// Folders that are really one thing. Touching their insides breaks them.
fn bundle_kind(name: &str) -> Option<&'static str> {
    match name.rsplit_once('.')?.1 {
        "photoslibrary" => Some("photos"),
        "fcpbundle" | "imovielibrary" | "tvlibrary" => Some("videos"),
        "musiclibrary" => Some("audio"),
        _ => None,
    }
}

impl Library {
    /// Your big files, biggest first. `everything` adds app and system files.
    pub fn files(&self, kind: &str, old: bool, everything: bool) -> Files {
        let mut found = Vec::new();
        let on_mac = self.prefix.is_empty();
        match self.root.dirs.iter().find(|d| d.name == "Users") {
            Some(users) if on_mac && !everything => self.gather(users, "/Users".into(), everything, &mut found),
            _ => self.gather(&self.root, self.prefix.clone(), everything, &mut found),
        }
        if old {
            let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
            found.retain(|f| now - f.changed > YEAR);
        }
        let mut totals: HashMap<&'static str, u64> = HashMap::new();
        for f in &found {
            *totals.entry(f.kind).or_default() += f.size;
            *totals.entry("all").or_default() += f.size;
        }
        found.retain(|f| kind == "all" || f.kind == kind);
        found.sort_by(|a, b| b.size.cmp(&a.size));
        let (count, size) = (found.len(), found.iter().map(|f| f.size).sum());
        found.truncate(SHOWN);
        Files { totals, count, size, items: found }
    }

    fn gather(&self, node: &Node, path: String, everything: bool, out: &mut Vec<Found>) {
        for f in &node.big {
            out.push(Found { name: f.name.clone(), path: format!("{path}/{}", f.name), size: f.size, changed: f.changed, kind: kind_of(&f.name), bundle: false });
        }
        for d in &node.dirs {
            let child = format!("{path}/{}", d.name);
            if let Some(kind) = bundle_kind(&d.name) {
                out.push(Found { name: d.name.clone(), path: child, size: d.size, changed: d.newest, kind, bundle: true });
                continue;
            }
            // Hidden folders, apps and ~/Library belong to software, not to you.
            let software = (d.name.starts_with('.') && d.name != ".Trash" && d.name != ".Trashes")
                || d.name.ends_with(".app")
                // Downloaded code, not something you made.
                || matches!(d.name.as_str(), "node_modules" | "site-packages" | "miniconda3" | "anaconda3")
                || child == format!("{}/go/pkg", self.home)
                || child == format!("{}/Library", self.home);
            // Build output and downloaded packages come back by themselves.
            let rebuilt = || know::direct(&child, &self.home, &self.apps).is_some_and(|(i, _)| matches!(i.safety, Safety::Clear | Safety::Redownload));
            if everything || !(software || rebuilt()) {
                self.gather(d, child, everything, out);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::BigFile;

    fn folder(name: &str, files: &[&str], dirs: Vec<Node>) -> Node {
        let big = files.iter().map(|f| BigFile { name: f.to_string(), size: 2_000_000, changed: 0 }).collect();
        Node { name: name.into(), size: 2_000_000, files: 1, newest: 0, locked: false, dirs, big }
    }

    #[test]
    fn your_files_leave_out_app_insides_and_keep_libraries_whole() {
        let home = folder("me", &["a.MP4", "b.zip"], vec![
            folder("Library", &["cache.mov"], vec![]),
            folder(".hidden", &["x.mov"], vec![]),
            folder("miniconda3", &["lib.dylib"], vec![]),
            folder("Photos Library.photoslibrary", &["inside.heic"], vec![]),
        ]);
        let root = folder("", &["system.dmg"], vec![folder("Users", &[], vec![home])]);
        let lib = Library::drive("/Users/me", "", root);

        let yours = lib.files("all", false, false);
        let names: Vec<&str> = yours.items.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(yours.count, 3, "{names:?}");
        assert_eq!(lib.files("videos", false, false).count, 1);
        assert!(names.contains(&"Photos Library.photoslibrary"));
        assert_eq!(lib.files("all", false, true).count, 7);
    }
}
