//! The home screen: where the space went, and what you could get back.

use crate::know::{self, Safety};
use crate::scan::Node;
use crate::uninstall::{Installed, Leftover};
use crate::Library;
use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::time::{SystemTime, UNIX_EPOCH};

const DAY: i64 = 24 * 60 * 60;
/// Folders in your home that hold things you made or saved.
const YOURS: &[&str] = &["Desktop", "Documents", "Downloads", "Pictures", "Movies", "Music", "Public", "Library/Mobile Documents"];

#[derive(Serialize)]
pub struct Slice {
    pub id: &'static str,
    pub size: u64,
}

/// One suggestion: things of a kind that could go.
#[derive(Serialize)]
pub struct Tip {
    pub id: &'static str,
    pub size: u64,
    /// The part that's picked already, because nothing is lost.
    pub picked: u64,
    pub items: Vec<Thing>,
}

#[derive(Serialize)]
pub struct Thing {
    pub name: String,
    pub note: String,
    pub path: String,
    pub size: u64,
    pub is_dir: bool,
    pub picked: bool,
    /// When you last touched it, where that matters.
    pub touched: Option<i64>,
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Later of "changed" and "opened".
fn touched(path: &str) -> Option<i64> {
    fs::symlink_metadata(path).ok().map(|m| m.mtime().max(m.atime()))
}

impl Library {
    fn size_of(&self, path: &str) -> u64 {
        self.find(path).map_or(0, |n| n.size)
    }

    /// Where the space went, in groups a person would use.
    pub fn slices(&self, apps: &[Installed]) -> Vec<Slice> {
        let s = self.summary();
        let apps: u64 = apps.iter().map(|a| a.size).sum();
        let yours: u64 = YOURS.iter().map(|y| self.size_of(&format!("{}/{y}", self.home))).sum();
        let inside = self.size_of("/System") + self.size_of("/private");
        vec![
            Slice { id: "apps", size: apps },
            Slice { id: "yours", size: yours },
            Slice { id: "rest", size: s.measured.saturating_sub(apps + yours + inside) },
            Slice { id: "macos", size: s.system + inside },
            Slice { id: "hidden", size: s.total.saturating_sub(s.free + s.measured + s.system) },
        ]
    }

    pub fn tips(&self, apps: &[Installed], leftovers: &[Leftover]) -> Vec<Tip> {
        let mut found: HashMap<&'static str, Vec<Thing>> = HashMap::new();
        self.hunt(&self.root, String::new(), &mut found);
        self.installers(&mut found);
        self.untouched(&mut found);

        for l in leftovers.iter().filter(|l| l.size >= 1_000_000) {
            found.entry("leftovers").or_default().push(Thing {
                name: l.name.clone(),
                note: format!("{} {}", l.id, if l.pieces.len() == 1 { "in 1 place".into() } else { format!("in {} places", l.pieces.len()) }),
                path: l.id.clone(),
                size: l.size,
                is_dir: true,
                picked: false,
                touched: None,
            });
        }
        let half_year = now() - 180 * DAY;
        for a in apps.iter().filter(|a| a.opened.is_some_and(|t| t < half_year)) {
            found.entry("apps").or_default().push(Thing { name: a.name.clone(), note: String::new(), path: a.path.clone(), size: a.size, is_dir: true, picked: false, touched: a.opened });
        }

        let mut tips: Vec<Tip> = found
            .into_iter()
            .map(|(id, mut items)| {
                items.sort_by(|a, b| b.size.cmp(&a.size));
                items.truncate(100);
                Tip { id, size: items.iter().map(|i| i.size).sum(), picked: items.iter().filter(|i| i.picked).map(|i| i.size).sum(), items }
            })
            .filter(|t| t.size >= 20_000_000)
            .collect();
        tips.sort_by(|a, b| (b.picked, b.size).cmp(&(a.picked, a.size)));
        tips
    }

    /// Caches, downloads that can be fetched again, and old projects' build folders.
    fn hunt(&self, node: &Node, path: String, found: &mut HashMap<&'static str, Vec<Thing>>) {
        for child in node.dirs.iter().filter(|d| d.size >= 20_000_000) {
            let child_path = format!("{path}/{}", child.name);
            match know::direct(&child_path, &self.home, &self.apps) {
                Some((i, false)) if matches!(i.safety, Safety::Clear | Safety::Redownload) => {
                    if self.refusal(&child_path).is_some() {
                        continue;
                    }
                    let project = know::is_project_folder(&child.name) && !child_path.contains("/Library/");
                    let (id, name, touched) = if project {
                        let others = node.dirs.iter().filter(|d| !know::is_project_folder(&d.name) && d.name != ".git").map(|d| d.newest);
                        (("projects"), format!("{} in {}", i.title, node.name), Some(others.fold(node.own, i64::max)))
                    } else if i.safety == Safety::Clear {
                        ("temp", i.title, None)
                    } else {
                        ("again", i.title, None)
                    };
                    found.entry(id).or_default().push(Thing {
                        name,
                        note: i.what,
                        path: child_path,
                        size: child.size,
                        is_dir: true,
                        picked: match touched {
                            Some(t) => t < now() - 60 * DAY,
                            None => i.safety == Safety::Clear,
                        },
                        touched,
                    });
                }
                // Never offer up the insides of an app.
                _ if child.name.ends_with(".app") => {}
                _ => self.hunt(child, child_path, found),
            }
        }
    }

    /// Installers sitting where downloads land. Once the app is in, they do nothing.
    fn installers(&self, found: &mut HashMap<&'static str, Vec<Thing>>) {
        for place in ["Downloads", "Desktop"] {
            let base = format!("{}/{place}", self.home);
            let Some(node) = self.find(&base) else { continue };
            let wanted = |name: &str| [".dmg", ".pkg", ".xip", ".ipsw"].iter().any(|e| name.to_lowercase().ends_with(e));
            for f in node.big.iter().filter(|f| wanted(&f.name)) {
                let path = format!("{base}/{}", f.name);
                found.entry("installers").or_default().push(Thing {
                    name: f.name.clone(),
                    note: format!("In {place}"),
                    size: f.size,
                    is_dir: false,
                    picked: false,
                    touched: touched(&path),
                    path,
                });
            }
        }
    }

    /// Big files of yours that nobody opened in a year.
    fn untouched(&self, found: &mut HashMap<&'static str, Vec<Thing>>) {
        let year = now() - 365 * DAY;
        for f in self.files("all", true, false).items.into_iter().filter(|f| f.size >= 100_000_000 && f.kind != "installers") {
            let seen = touched(&f.path).unwrap_or(f.changed);
            if seen < year && self.refusal(&f.path).is_none() {
                let folder = f.path.rsplit_once('/').map_or("", |p| p.0).replacen(&self.home, "~", 1);
                found.entry("old").or_default().push(Thing { name: f.name, note: format!("In {folder}"), path: f.path, size: f.size, is_dir: f.bundle, picked: false, touched: Some(seen) });
            }
        }
        let backups = format!("{}/Library/Application Support/MobileSync/Backup", self.home);
        for b in self.find(&backups).map(|n| &n.dirs[..]).unwrap_or_default() {
            let path = format!("{backups}/{}", b.name);
            found.entry("phones").or_default().push(Thing {
                name: "iPhone or iPad backup".into(),
                note: "If that device is gone, this may be the only copy.".into(),
                touched: touched(&path),
                path,
                size: b.size,
                is_dir: true,
                picked: false,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::BigFile;

    fn dir(name: &str, size: u64, newest: i64, dirs: Vec<Node>) -> Node {
        Node { name: name.into(), size, newest, own: newest, dirs, ..Node::default() }
    }

    fn library(home: Vec<Node>) -> Library {
        let size = home.iter().map(|n| n.size).sum();
        Library::drive("/Users/me", "", dir("", size, 0, vec![dir("Users", size, 0, vec![dir("me", size, 0, home)])]))
    }

    #[test]
    fn only_things_that_come_back_are_picked() {
        let mut downloads = dir("Downloads", 900_000_000, 0, vec![]);
        downloads.big.push(BigFile { name: "App.dmg".into(), size: 900_000_000, changed: 0 });
        let caches = dir("Library", 400_000_000, 0, vec![dir("Caches", 400_000_000, 0, vec![dir("pip", 400_000_000, 0, vec![])])]);
        let lib = library(vec![downloads, caches, dir(".ollama", 800_000_000, 0, vec![])]);
        let tips = lib.tips(&[], &[]);
        let picked: Vec<_> = tips.iter().flat_map(|t| &t.items).filter(|i| i.picked).map(|i| i.path.as_str()).collect();
        assert_eq!(picked, ["/Users/me/Library/Caches/pip"]);
        assert!(tips.iter().any(|t| t.id == "installers") && tips.iter().any(|t| t.id == "again"));
    }

    #[test]
    fn a_project_in_use_is_left_alone() {
        let project = |name: &str, age: i64| dir(name, 300_000_000, now() - age * DAY, vec![dir(".venv", 300_000_000, now(), vec![])]);
        let lib = library(vec![dir("code", 600_000_000, 0, vec![project("old", 200), project("new", 2)])]);
        let tips = lib.tips(&[], &[]);
        let picked: Vec<_> = tips[0].items.iter().filter(|i| i.picked).map(|i| i.path.as_str()).collect();
        assert_eq!(picked, ["/Users/me/code/old/.venv"]);
    }
}
