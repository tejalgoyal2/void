//! The engine behind Void. It reads the disk and never writes to it.

pub mod apps;
pub mod files;
pub mod know;
pub mod overview;
pub mod remove;
pub mod scan;

use apps::App;
use know::{Info, Safety};
use scan::Node;
use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

pub struct Library {
    pub home: String,
    pub root: Node,
    pub apps: Vec<App>,
    /// What the root folder is called on screen: "" for the Mac, "/Volumes/X" for a drive.
    pub prefix: String,
    /// Put in front of a screen path to reach it on disk.
    base: String,
    system: u64,
    pub locked: u64,
    pub seconds: f32,
}

#[derive(Serialize)]
pub struct Summary {
    pub total: u64,
    pub free: u64,
    /// Space we could add up file by file.
    pub measured: u64,
    /// macOS itself and swap.
    pub system: u64,
    pub files: u64,
    pub locked: u64,
    /// How long the scan took.
    pub seconds: f32,
    pub full_disk_access: bool,
}

#[derive(Serialize)]
pub struct Rescan {
    pub before: u64,
    pub after: u64,
    pub gone: bool,
}

#[derive(Serialize)]
pub struct Item {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub is_dir: bool,
    pub locked: bool,
    pub title: String,
    pub safety: Safety,
}

#[derive(Serialize)]
pub struct Folder {
    pub path: String,
    pub size: u64,
    pub info: Info,
    pub items: Vec<Item>,
    /// Small files left off the list, so nothing silently disappears.
    pub hidden_count: u64,
    pub hidden_size: u64,
}

#[derive(Serialize)]
pub struct Part {
    pub path: String,
    pub size: u64,
    pub title: String,
    pub safety: Safety,
}

#[derive(Serialize)]
pub struct Group {
    pub name: String,
    pub size: u64,
    pub parts: Vec<Part>,
}

#[derive(Serialize)]
pub struct Details {
    pub info: Info,
    pub size: u64,
    pub newest: i64,
    /// Biggest file types inside, so an unknown folder gives itself away.
    pub kinds: Vec<(String, u64)>,
    /// True when the folder was too big to read it all, so `kinds` would mislead.
    pub sampled: bool,
    /// Why Void won't move this to the Trash. `None` means it will.
    pub blocked: Option<&'static str>,
}

const SHOWN_FILES: usize = 100;

/// Tools that aren't an app in /Applications, or keep data somewhere unexpected.
const TOOLS: &[(&str, &[&str])] = &[
    ("Docker", &["~/.docker", "~/Library/Containers/com.docker.docker", "~/Library/Application Support/com.docker.install"]),
    ("Ollama", &["~/.ollama"]),
    ("Miniconda (Python)", &["~/miniconda3"]),
    ("Rust", &["~/.rustup", "~/.cargo"]),
    ("Homebrew", &["/opt/homebrew", "/usr/local/Homebrew", "/usr/local/Cellar", "/usr/local/Caskroom", "~/Library/Caches/Homebrew"]),
    ("npm", &["~/.npm"]),
    ("Claude", &["~/.claude", "~/Library/Application Support/Claude"]),
    ("Go", &["~/go", "~/Library/Caches/go-build"]),
];

impl Library {
    /// The Mac's own disk.
    pub fn mac(home: &str, root: Node) -> Self {
        Library {
            home: home.to_string(),
            root,
            apps: apps::installed(home),
            prefix: String::new(),
            base: scan::DATA.to_string(),
            system: scan::system_bytes(),
            locked: 0,
            seconds: 0.0,
        }
    }

    /// An external drive.
    pub fn drive(home: &str, path: &str, root: Node) -> Self {
        Library { home: home.to_string(), root, apps: Vec::new(), prefix: path.to_string(), base: String::new(), system: 0, locked: 0, seconds: 0.0 }
    }

    pub fn real(&self, path: &str) -> PathBuf {
        PathBuf::from(format!("{}{}", self.base, path.trim_end_matches('/')))
    }

    /// "/Users/me" -> ["Users", "me"], counted from this disk's root.
    fn parts<'a>(&self, path: &'a str) -> Option<Vec<&'a str>> {
        let rest = path.strip_prefix(&self.prefix)?;
        (rest.is_empty() || rest.starts_with('/')).then(|| rest.split('/').filter(|s| !s.is_empty()).collect())
    }

    fn find(&self, path: &str) -> Option<&Node> {
        self.root.find(&self.parts(path)?.join("/"))
    }

    pub fn summary(&self) -> Summary {
        let on_mac = self.prefix.is_empty();
        let (total, free) = scan::space(if on_mac { scan::DATA } else { &self.prefix });
        Summary {
            total,
            free,
            measured: self.root.size,
            system: self.system,
            files: self.root.files,
            locked: self.locked,
            seconds: self.seconds,
            full_disk_access: !on_mac || scan::has_full_disk_access(&self.home),
        }
    }

    /// Put a freshly scanned folder in place of the old one. `None` means it's gone.
    pub fn replace(&mut self, path: &str, fresh: Option<Node>) -> Rescan {
        let before = self.find(path).map_or(0, |n| n.size);
        let after = fresh.as_ref().map_or(0, |n| n.size);
        let gone = fresh.is_none();
        let parts = self.parts(path).unwrap_or_default();
        self.root.replace(&parts, fresh);
        if self.prefix.is_empty() {
            self.apps = apps::installed(&self.home);
        }
        Rescan { before, after, gone }
    }

    pub fn refusal(&self, path: &str) -> Option<&'static str> {
        remove::refusal(path, &self.home, &self.apps, &self.prefix)
    }

    /// Keep the totals right after `path` was moved to `landed`, in the Trash.
    /// `bytes` is its size if it was a file; folders are already counted.
    pub fn moved(&mut self, path: &str, landed: &str, bytes: u64) {
        let Some(from) = self.parts(path) else { return };
        let Some(taken) = self.root.take(&from, bytes) else { return };
        if let Some(to) = self.parts(landed) {
            self.root.put(&to, taken);
        }
        if self.prefix.is_empty() {
            self.apps = apps::installed(&self.home);
        }
    }

    fn item(&self, name: String, path: String, size: u64, is_dir: bool, locked: bool) -> Item {
        let (title, safety) = if is_dir {
            let i = know::explain(&path, &self.home, &self.apps);
            (i.title, i.safety)
        } else {
            (String::new(), Safety::Unknown)
        };
        Item { name, path, size, is_dir, locked, title, safety }
    }

    /// One folder's contents, biggest first. Hidden files included.
    pub fn folder(&self, path: &str) -> Option<Folder> {
        let path = path.trim_end_matches('/');
        let node = self.find(path)?;
        let mut items: Vec<Item> = node
            .dirs
            .iter()
            .map(|d| self.item(d.name.clone(), format!("{path}/{}", d.name), d.size, true, d.locked))
            .collect();

        let mut files: Vec<(String, u64)> = fs::read_dir(self.real(path))
            .map(|entries| {
                entries
                    .flatten()
                    .filter_map(|e| {
                        let m = e.metadata().ok()?;
                        (!m.is_dir()).then(|| (e.file_name().to_string_lossy().into_owned(), scan::on_disk(&m)))
                    })
                    .collect()
            })
            .unwrap_or_default();
        files.sort_by(|a, b| b.1.cmp(&a.1));
        let rest = files.split_off(files.len().min(SHOWN_FILES));
        items.extend(files.into_iter().map(|(name, size)| {
            let full = format!("{path}/{name}");
            self.item(name, full, size, false, false)
        }));
        items.sort_by(|a, b| b.size.cmp(&a.size));

        Some(Folder {
            path: path.to_string(),
            size: node.size,
            info: know::explain(if path.is_empty() { "/" } else { path }, &self.home, &self.apps),
            items,
            hidden_count: rest.len() as u64,
            hidden_size: rest.iter().map(|f| f.1).sum(),
        })
    }

    /// Everything that belongs to each app, added together.
    pub fn groups(&self) -> Vec<Group> {
        let mut groups: HashMap<String, Vec<Part>> = HashMap::new();
        let mut taken = std::collections::HashSet::new();
        let mut add = |name: &str, path: String, size: u64, groups: &mut HashMap<String, Vec<Part>>| {
            if size > 0 && taken.insert(path.clone()) {
                groups.entry(name.to_string()).or_default().push(Part { path, size, title: String::new(), safety: Safety::Unknown });
            }
        };

        for (name, paths) in TOOLS {
            for p in *paths {
                let path = p.replacen('~', &self.home, 1);
                if let Some(n) = self.root.find(&path) {
                    add(name, path, n.size, &mut groups);
                }
            }
        }
        for app in &self.apps {
            if app.path.starts_with("/System/") {
                continue;
            }
            if let Some(n) = self.root.find(&app.path) {
                add(&app.name, app.path.clone(), n.size, &mut groups);
            }
        }
        for library in [format!("{}/Library", self.home), "/Library".to_string()] {
            for bucket in ["Application Support", "Caches", "Containers", "Group Containers", "Logs", "WebKit", "HTTPStorages"] {
                let base = format!("{library}/{bucket}");
                let Some(node) = self.root.find(&base) else { continue };
                for child in &node.dirs {
                    if child.name.to_lowercase().starts_with("com.apple.") {
                        continue;
                    }
                    if let Some(app) = apps::owner(&child.name, &self.apps) {
                        add(&app.name, format!("{base}/{}", child.name), child.size, &mut groups);
                    }
                }
            }
        }

        let mut out: Vec<Group> = groups
            .into_iter()
            .map(|(name, mut parts)| {
                parts.sort_by(|a, b| b.size.cmp(&a.size));
                for p in &mut parts {
                    let info = know::explain(&p.path, &self.home, &self.apps);
                    (p.title, p.safety) = (info.title, info.safety);
                }
                Group { name, size: parts.iter().map(|p| p.size).sum(), parts }
            })
            .collect();
        out.sort_by(|a, b| b.size.cmp(&a.size));
        out
    }

    /// Big folders that come back by themselves or can be downloaded again.
    pub fn easy_wins(&self) -> Vec<Item> {
        let mut found = Vec::new();
        self.hunt(&self.root, String::new(), &mut found);
        found.sort_by(|a, b| b.size.cmp(&a.size));
        found.truncate(40);
        found
    }

    fn hunt(&self, node: &Node, path: String, found: &mut Vec<Item>) {
        for child in node.dirs.iter().filter(|d| d.size >= 100_000_000) {
            let child_path = format!("{path}/{}", child.name);
            match know::direct(&child_path, &self.home, &self.apps) {
                Some((i, false)) if matches!(i.safety, Safety::Clear | Safety::Redownload) => {
                    found.push(Item {
                        name: child.name.clone(),
                        path: child_path,
                        size: child.size,
                        is_dir: true,
                        locked: false,
                        title: i.title,
                        safety: i.safety,
                    });
                }
                // Never offer up the insides of an app.
                _ if child.name.ends_with(".app") => {}
                _ => self.hunt(child, child_path, found),
            }
        }
    }

    pub fn details(&self, path: &str) -> Details {
        let real = self.real(path);
        let mut kinds: HashMap<String, u64> = HashMap::new();
        let mut stack = vec![real.clone()];
        let mut budget = 60_000;
        while let (true, Some(dir)) = (budget > 0, stack.pop()) {
            let Ok(entries) = fs::read_dir(&dir) else { continue };
            for e in entries.flatten() {
                if budget == 0 {
                    break;
                }
                budget -= 1;
                let Ok(m) = e.metadata() else { continue };
                if m.is_dir() {
                    stack.push(e.path());
                } else {
                    let ext = e.path().extension().map(|x| format!(".{}", x.to_string_lossy().to_lowercase()));
                    *kinds.entry(ext.unwrap_or_else(|| "no extension".into())).or_default() += scan::on_disk(&m);
                }
            }
        }
        let mut kinds: Vec<_> = kinds.into_iter().filter(|k| k.1 > 0).collect();
        kinds.sort_by(|a, b| b.1.cmp(&a.1));
        kinds.truncate(4);

        let (size, newest) = match self.find(path) {
            Some(n) => (n.size, n.newest),
            None => fs::symlink_metadata(&real)
                .map(|m| (scan::on_disk(&m), std::os::unix::fs::MetadataExt::mtime(&m)))
                .unwrap_or_default(),
        };
        let blocked = self.refusal(path);
        Details { info: know::explain(path, &self.home, &self.apps), size, newest, kinds, sampled: budget == 0, blocked }
    }
}

/// Names of running programs that have something open inside this folder.
pub fn in_use(path: &str) -> Vec<String> {
    let Ok(out) = std::process::Command::new("/usr/sbin/lsof").args(["+c", "0", "-n", "-P", "-F", "pcn"]).output() else {
        return Vec::new();
    };
    let me = std::process::id().to_string();
    let inside = format!("{}/", path.trim_end_matches('/'));
    let (mut pid, mut command) = (String::new(), String::new());
    let mut names = std::collections::BTreeSet::new();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        if line.is_empty() {
            continue;
        }
        let (tag, value) = line.split_at(1);
        match tag {
            "p" => pid = value.to_string(),
            "c" => command = value.to_string(),
            "n" if pid != me && (value == path || value.starts_with(&inside)) => {
                names.insert(command.clone());
            }
            _ => {}
        }
    }
    names.into_iter().collect()
}
