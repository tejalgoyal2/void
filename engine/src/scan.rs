//! Walks the disk and adds up the space really used. Only ever reads.

use rayon::prelude::*;
use std::collections::HashSet;
use std::fs;
use std::os::macos::fs::MetadataExt as _;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;

/// The volume that holds everything that isn't macOS itself.
pub const DATA: &str = "/System/Volumes/Data";
/// "This file lives in the cloud". Opening such a folder would download it.
const SF_DATALESS: u32 = 0x4000_0000;

pub struct Node {
    pub name: String,
    pub size: u64,
    pub files: u64,
    pub newest: i64,
    pub locked: bool,
    pub dirs: Vec<Node>,
}

#[derive(Default)]
pub struct Progress {
    pub files: AtomicU64,
    pub bytes: AtomicU64,
    pub locked: AtomicU64,
}

/// "/Users/me" -> "/System/Volumes/Data/Users/me"
pub fn real(path: &str) -> PathBuf {
    PathBuf::from(format!("{DATA}{}", path.trim_end_matches('/')))
}

/// Space a file takes on disk, which is not the same as the size it claims.
pub fn on_disk(m: &fs::Metadata) -> u64 {
    m.blocks() * 512
}

pub fn scan(progress: &Progress) -> Node {
    scan_at(Path::new(DATA), progress)
}

pub fn scan_at(root: &Path, progress: &Progress) -> Node {
    let dev = fs::metadata(root).map(|m| m.dev()).unwrap_or(0);
    let seen = Mutex::new(HashSet::new());
    let pool = rayon::ThreadPoolBuilder::new()
        .stack_size(16 * 1024 * 1024)
        .build()
        .expect("could not start scan threads");
    pool.install(|| walk(root, String::new(), dev, &seen, progress))
}

fn walk(path: &Path, name: String, dev: u64, seen: &Mutex<HashSet<u64>>, p: &Progress) -> Node {
    let mut node = Node { name, size: 0, files: 0, newest: 0, locked: false, dirs: Vec::new() };
    let Ok(entries) = fs::read_dir(path) else {
        node.locked = true;
        p.locked.fetch_add(1, Relaxed);
        return node;
    };
    let mut subdirs = Vec::new();
    for entry in entries.flatten() {
        // Does not follow symlinks, so nothing gets counted through a shortcut.
        let Ok(m) = entry.metadata() else { continue };
        node.newest = node.newest.max(m.mtime());
        if m.is_dir() {
            if m.dev() == dev && m.st_flags() & SF_DATALESS == 0 {
                subdirs.push((entry.path(), entry.file_name().to_string_lossy().into_owned()));
            }
            continue;
        }
        // A file with two names still only takes space once.
        if m.nlink() > 1 && !seen.lock().unwrap().insert(m.ino()) {
            continue;
        }
        let bytes = on_disk(&m);
        node.size += bytes;
        node.files += 1;
        p.files.fetch_add(1, Relaxed);
        p.bytes.fetch_add(bytes, Relaxed);
    }
    node.dirs = subdirs
        .into_par_iter()
        .map(|(path, name)| walk(&path, name, dev, seen, p))
        .collect();
    for d in &node.dirs {
        node.size += d.size;
        node.files += d.files;
        node.newest = node.newest.max(d.newest);
    }
    node.dirs.sort_by(|a, b| b.size.cmp(&a.size));
    node
}

impl Node {
    /// Look up a folder by a path like "/Users/me/Library".
    pub fn find(&self, path: &str) -> Option<&Node> {
        path.split('/')
            .filter(|s| !s.is_empty())
            .try_fold(self, |node, part| node.dirs.iter().find(|d| d.name == part))
    }
}

/// (total, free) bytes of the disk.
pub fn disk() -> (u64, u64) {
    let path = std::ffi::CString::new(DATA).expect("static path");
    // SAFETY: statvfs only writes into the zeroed struct we hand it.
    unsafe {
        let mut s: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(path.as_ptr(), &mut s) != 0 {
            return (0, 0);
        }
        (s.f_blocks as u64 * s.f_frsize, s.f_bavail as u64 * s.f_frsize)
    }
}

/// Space used by the other volumes on the same disk: macOS itself, its boot
/// and recovery copies, and swap. None of it is yours to clean.
pub fn system_bytes() -> u64 {
    let Ok(out) = std::process::Command::new("/usr/sbin/diskutil").args(["apfs", "list", "-plist"]).output() else {
        return 0;
    };
    plist::Value::from_reader(std::io::Cursor::new(out.stdout)).ok().and_then(|v| other_volumes(&v)).unwrap_or(0)
}

fn other_volumes(list: &plist::Value) -> Option<u64> {
    let has_role = |v: &plist::Value, role: &str| {
        v.as_dictionary()
            .and_then(|d| d.get("Roles")?.as_array())
            .is_some_and(|r| r.iter().any(|x| x.as_string() == Some(role)))
    };
    // The disk you're using is the biggest one that has a "Data" volume.
    let container = list
        .as_dictionary()?
        .get("Containers")?
        .as_array()?
        .iter()
        .filter_map(|c| c.as_dictionary())
        .filter(|c| c.get("Volumes").and_then(|v| v.as_array()).is_some_and(|v| v.iter().any(|v| has_role(v, "Data"))))
        .max_by_key(|c| c.get("CapacityCeiling").and_then(|v| v.as_unsigned_integer()))?;
    Some(
        container
            .get("Volumes")?
            .as_array()?
            .iter()
            .filter(|v| !has_role(v, "Data"))
            .filter_map(|v| v.as_dictionary()?.get("CapacityInUse")?.as_unsigned_integer())
            .sum(),
    )
}

/// Without Full Disk Access, macOS hides some folders from every app.
pub fn has_full_disk_access(home: &str) -> bool {
    !matches!(
        fs::read_dir(format!("{home}/Library/Safari")),
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn counts_disk_usage_not_claimed_size() {
        let dir = std::env::temp_dir().join(format!("whatsthis-test-{}", std::process::id()));
        fs::create_dir_all(dir.join("sub")).unwrap();
        // Claims 1 GB, uses nothing.
        fs::File::create(dir.join("sparse")).unwrap().set_len(1 << 30).unwrap();
        let mut f = fs::File::create(dir.join("sub/real")).unwrap();
        f.write_all(&[1u8; 8192]).unwrap();
        f.sync_all().unwrap();
        fs::hard_link(dir.join("sub/real"), dir.join("sub/twin")).unwrap();

        let node = scan_at(&dir, &Progress::default());
        fs::remove_dir_all(&dir).unwrap();

        assert!(node.size >= 8192 && node.size < 1 << 20, "got {}", node.size);
        assert_eq!(node.find("sub").unwrap().files, 1, "hard link counted twice");
    }
}
