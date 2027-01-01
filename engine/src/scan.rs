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

/// Files at least this big are remembered by name, for the "files" screen.
pub const BIG: u64 = 1_000_000;

pub struct BigFile {
    pub name: String,
    pub size: u64,
    pub changed: i64,
}

#[derive(Default)]
pub struct Node {
    pub name: String,
    pub size: u64,
    pub files: u64,
    /// Latest change anywhere inside, and among the files right here.
    pub newest: i64,
    pub own: i64,
    pub locked: bool,
    pub dirs: Vec<Node>,
    pub big: Vec<BigFile>,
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
    let mut node = Node { name, ..Node::default() };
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
        node.own = node.own.max(m.mtime());
        node.size += bytes;
        node.files += 1;
        p.files.fetch_add(1, Relaxed);
        p.bytes.fetch_add(bytes, Relaxed);
        if bytes >= BIG {
            node.big.push(BigFile { name: entry.file_name().to_string_lossy().into_owned(), size: bytes, changed: m.mtime() });
        }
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

    /// Swap in a freshly scanned folder, or drop one that's gone, and fix every
    /// total above it. False if the folder around it isn't in the tree.
    pub fn replace(&mut self, parts: &[&str], new: Option<Node>) -> bool {
        let Some((first, rest)) = parts.split_first() else { return false };
        let at = self.dirs.iter().position(|d| d.name == *first);
        let before = at.map_or((0, 0), |i| (self.dirs[i].size, self.dirs[i].files));
        let after = match (at, rest.is_empty()) {
            (Some(i), false) => {
                if !self.dirs[i].replace(rest, new) {
                    return false;
                }
                (self.dirs[i].size, self.dirs[i].files, self.dirs[i].newest)
            }
            (None, false) => return false,
            (at, true) => {
                if let Some(i) = at {
                    self.dirs.remove(i);
                }
                new.map_or((0, 0, 0), |n| {
                    let totals = (n.size, n.files, n.newest);
                    self.dirs.push(n);
                    totals
                })
            }
        };
        self.size = self.size - before.0 + after.0;
        self.files = self.files - before.1 + after.1;
        self.newest = self.newest.max(after.2);
        self.dirs.sort_by(|a, b| b.size.cmp(&a.size));
        true
    }
}

/// Something lifted out of the tree, on its way to the Trash.
pub enum Taken {
    Folder(Node),
    File { size: u64, changed: i64 },
}

impl Taken {
    fn totals(&self) -> (u64, u64) {
        match self {
            Taken::Folder(n) => (n.size, n.files),
            Taken::File { size, .. } => (*size, 1),
        }
    }
}

impl Node {
    /// Remove a folder, or a file of `bytes`, and fix every total above it.
    pub fn take(&mut self, parts: &[&str], bytes: u64) -> Option<Taken> {
        let (first, rest) = parts.split_first()?;
        let at = self.dirs.iter().position(|d| d.name == *first);
        let taken = if rest.is_empty() {
            match at {
                Some(i) => Taken::Folder(self.dirs.remove(i)),
                None => {
                    let big = self.big.iter().position(|f| f.name == *first);
                    let changed = big.map_or(self.newest, |i| self.big.remove(i).changed);
                    Taken::File { size: bytes, changed }
                }
            }
        } else {
            self.dirs[at?].take(rest, bytes)?
        };
        let (size, files) = taken.totals();
        self.size = self.size.saturating_sub(size);
        self.files = self.files.saturating_sub(files);
        self.dirs.sort_by(|a, b| b.size.cmp(&a.size));
        Some(taken)
    }

    /// Add what was taken under a new name, making the folders on the way there.
    pub fn put(&mut self, parts: &[&str], taken: Taken) {
        let Some((first, rest)) = parts.split_first() else { return };
        let (size, files) = taken.totals();
        self.size += size;
        self.files += files;
        if rest.is_empty() {
            match taken {
                Taken::Folder(node) => self.dirs.push(Node { name: first.to_string(), ..node }),
                Taken::File { size, changed } if size >= BIG => {
                    self.big.push(BigFile { name: first.to_string(), size, changed });
                }
                Taken::File { .. } => {}
            }
        } else {
            let at = self.dirs.iter().position(|d| d.name == *first).unwrap_or_else(|| {
                self.dirs.push(Node { name: first.to_string(), ..Node::default() });
                self.dirs.len() - 1
            });
            self.dirs[at].put(rest, taken);
        }
        self.dirs.sort_by(|a, b| b.size.cmp(&a.size));
    }
}

/// (total, free) bytes of the disk that holds `path`.
pub fn space(path: &str) -> (u64, u64) {
    let Ok(path) = std::ffi::CString::new(path) else { return (0, 0) };
    // SAFETY: statvfs only writes into the zeroed struct we hand it.
    unsafe {
        let mut s: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(path.as_ptr(), &mut s) != 0 {
            return (0, 0);
        }
        (s.f_blocks as u64 * s.f_frsize, s.f_bavail as u64 * s.f_frsize)
    }
}

/// An external drive, SD card or disk image that shows up in Finder.
#[derive(serde::Serialize)]
pub struct Drive {
    pub name: String,
    pub path: String,
    /// "External SSD", "SD card" and so on.
    pub kind: &'static str,
    pub total: u64,
    pub free: u64,
}

/// What sort of drive this is. Asking takes a moment, so each is asked about once.
fn kind(path: &str) -> &'static str {
    static KNOWN: std::sync::Mutex<Vec<(String, &str)>> = std::sync::Mutex::new(Vec::new());
    if let Some((_, kind)) = KNOWN.lock().unwrap().iter().find(|(p, _)| p == path) {
        return kind;
    }
    let out = std::process::Command::new("/usr/sbin/diskutil").args(["info", "-plist", path]).output();
    let info = out.ok().and_then(|o| plist::Value::from_reader(std::io::Cursor::new(o.stdout)).ok());
    let kind = info.as_ref().and_then(|v| v.as_dictionary()).map_or("External drive", named);
    KNOWN.lock().unwrap().push((path.to_string(), kind));
    kind
}

fn named(d: &plist::Dictionary) -> &'static str {
    let yes = |key| d.get(key).and_then(|v| v.as_boolean()).unwrap_or(false);
    match d.get("BusProtocol").and_then(|v| v.as_string()).unwrap_or_default() {
        "Disk Image" => "Disk image",
        "Secure Digital" => "SD card",
        _ if yes("Internal") => "Internal drive",
        _ if yes("SolidState") => "External SSD",
        _ => "External drive",
    }
}

pub fn drives() -> Vec<Drive> {
    let mut list: *mut libc::statfs = std::ptr::null_mut();
    // SAFETY: getmntinfo points `list` at its own array and returns its length.
    let mounts = unsafe {
        let n = libc::getmntinfo(&mut list, libc::MNT_NOWAIT);
        if n <= 0 {
            return Vec::new();
        }
        std::slice::from_raw_parts(list, n as usize)
    };
    mounts
        .iter()
        .filter_map(|m| {
            // SAFETY: the mount point is a NUL-terminated string.
            let path = unsafe { std::ffi::CStr::from_ptr(m.f_mntonname.as_ptr()) }.to_string_lossy().into_owned();
            let flags = m.f_flags as i32;
            // Network shares are left out: slow, and not your storage.
            let shown = flags & libc::MNT_DONTBROWSE == 0 && flags & libc::MNT_LOCAL != 0;
            let name = path.strip_prefix("/Volumes/")?.to_string();
            shown.then(|| Drive { name, kind: kind(&path), path, total: m.f_blocks * m.f_bsize as u64, free: m.f_bavail * m.f_bsize as u64 })
        })
        .collect()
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
        let dir = std::env::temp_dir().join(format!("void-test-{}", std::process::id()));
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

    #[test]
    fn moving_to_the_trash_keeps_the_totals() {
        let dir = std::env::temp_dir().join(format!("void-move-{}", std::process::id()));
        fs::create_dir_all(dir.join("a/b")).unwrap();
        fs::create_dir_all(dir.join("trash")).unwrap();
        fs::write(dir.join("a/b/big"), vec![1u8; 2_000_000]).unwrap();
        fs::write(dir.join("a/one"), vec![1u8; 2_000_000]).unwrap();
        let mut tree = scan_at(&dir, &Progress::default());
        fs::remove_dir_all(&dir).unwrap();
        let (size, files) = (tree.size, tree.files);
        let one = tree.find("a").unwrap().big[0].size;

        let folder = tree.take(&["a", "b"], 0).unwrap();
        tree.put(&["trash", "b"], folder);
        let file = tree.take(&["a", "one"], one).unwrap();
        tree.put(&["trash", "one 2"], file);

        assert_eq!((tree.size, tree.files), (size, files), "nothing left the disk");
        assert_eq!(tree.find("a").unwrap().size, 0);
        assert_eq!(tree.find("trash").unwrap().size, size);
        assert_eq!(tree.find("trash").unwrap().big[0].name, "one 2");
        assert!(tree.find("trash/b").is_some());
    }

    #[test]
    fn rescanning_one_folder_fixes_the_totals() {
        let dir = std::env::temp_dir().join(format!("void-rescan-{}", std::process::id()));
        fs::create_dir_all(dir.join("a/b")).unwrap();
        fs::write(dir.join("a/b/big"), vec![1u8; 2_000_000]).unwrap();
        fs::write(dir.join("a/keep"), vec![1u8; 8192]).unwrap();
        let mut tree = scan_at(&dir, &Progress::default());
        assert_eq!(tree.find("a/b").unwrap().big.len(), 1);
        let before = tree.size;

        fs::remove_file(dir.join("a/b/big")).unwrap();
        let fresh = Node { name: "b".into(), ..scan_at(&dir.join("a/b"), &Progress::default()) };
        assert!(tree.replace(&["a", "b"], Some(fresh)));
        assert!(before - tree.size >= 2_000_000, "space not given back");
        assert_eq!(tree.files, 1);

        assert!(tree.replace(&["a", "b"], None));
        assert!(tree.find("a/b").is_none());
        fs::remove_dir_all(&dir).unwrap();
    }
}
