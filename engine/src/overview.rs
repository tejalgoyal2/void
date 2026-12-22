//! The first screen: where the space went, in groups a person would use.

use crate::know::Safety;
use crate::{Item, Library};
use serde::Serialize;
use std::collections::HashMap;

/// Folders in your home that hold things you made or saved.
const YOURS: &[&str] = &["Desktop", "Documents", "Downloads", "Pictures", "Movies", "Music", "Public", "Library/Mobile Documents"];
/// Too broad to be one "thing", so their contents are listed instead.
const OPENED: &[&str] = &["", "/Users", "~", "~/Library", "~/Library/Application Support", "~/Library/Caches", "~/Library/Containers", "~/Library/Group Containers", "/Library", "/Library/Application Support"];
const SMALL: u64 = 50_000_000;

#[derive(Serialize)]
pub struct Slice {
    pub id: &'static str,
    pub size: u64,
}

#[derive(Serialize)]
pub struct Overview {
    pub slices: Vec<Slice>,
    /// How much comes back by itself: nothing to reinstall, nothing of yours lost.
    pub can_free: u64,
}

impl Library {
    fn size_of(&self, path: &str) -> u64 {
        self.find(path).map_or(0, |n| n.size)
    }

    /// Every folder already counted under an app, with its size.
    fn claimed(&self) -> HashMap<String, u64> {
        self.groups().into_iter().flat_map(|g| g.parts).map(|p| (p.path, p.size)).collect()
    }

    pub fn overview(&self) -> Overview {
        let summary = self.summary();
        let apps: u64 = self.claimed().values().sum();
        let yours: u64 = self.yours().iter().map(|i| i.size).sum();
        let inside = self.size_of("/System") + self.size_of("/private");
        let data = summary.measured.saturating_sub(apps + yours + inside);
        let hidden = summary.total.saturating_sub(summary.free + summary.measured + summary.system);
        let mut slices = vec![
            Slice { id: "apps", size: apps },
            Slice { id: "data", size: data },
            Slice { id: "yours", size: yours },
            Slice { id: "macos", size: summary.system + inside },
            Slice { id: "hidden", size: hidden },
        ];
        slices.sort_by(|a, b| b.size.cmp(&a.size));
        let can_free = self.easy_wins().iter().filter(|i| i.safety == Safety::Clear).map(|i| i.size).sum();
        Overview { slices, can_free }
    }

    /// Your own folders.
    pub fn yours(&self) -> Vec<Item> {
        let mut items: Vec<Item> = YOURS
            .iter()
            .filter_map(|name| {
                let path = format!("{}/{name}", self.home);
                let node = self.find(&path)?;
                let shown = if *name == "Library/Mobile Documents" { "iCloud Drive" } else { name };
                (node.size > 0).then(|| self.item(shown.to_string(), path.clone(), node.size, true, node.locked))
            })
            .collect();
        items.sort_by(|a, b| b.size.cmp(&a.size));
        items
    }

    /// What isn't an app, your own files or macOS: caches, leftovers, the odd names.
    pub fn others(&self) -> Vec<Item> {
        let claimed = self.claimed();
        let full = |p: &str| p.replacen('~', &self.home, 1);
        let opened: Vec<String> = OPENED.iter().map(|p| full(p)).collect();
        let mut skip: Vec<String> = YOURS.iter().map(|n| format!("{}/{n}", self.home)).collect();
        skip.extend(["/System", "/private", "/Applications"].map(String::from));

        let mut items = Vec::new();
        for parent in &opened {
            let Some(node) = self.find(parent) else { continue };
            for child in &node.dirs {
                let path = format!("{parent}/{}", child.name);
                if opened.contains(&path) || skip.contains(&path) || claimed.contains_key(&path) {
                    continue;
                }
                let inside = format!("{path}/");
                let counted: u64 = claimed.iter().filter(|(p, _)| p.starts_with(&inside)).map(|(_, s)| s).sum();
                let size = child.size.saturating_sub(counted);
                if size >= SMALL {
                    items.push(self.item(child.name.clone(), path, size, true, child.locked));
                }
            }
        }
        items.sort_by(|a, b| b.size.cmp(&a.size));
        items.truncate(80);
        items
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::Node;

    fn dir(name: &str, size: u64, dirs: Vec<Node>) -> Node {
        Node { name: name.into(), size, files: 0, newest: 0, locked: false, dirs, big: Vec::new() }
    }

    #[test]
    fn nothing_is_listed_twice() {
        let home = dir("me", 900_000_000, vec![
            dir("Documents", 200_000_000, vec![]),
            dir(".docker", 300_000_000, vec![]),
            dir("GHZXY", 400_000_000, vec![]),
        ]);
        let lib = Library::drive("/Users/me", "", dir("", 900_000_000, vec![dir("Users", 900_000_000, vec![home])]));

        let others: Vec<String> = lib.others().into_iter().map(|i| i.name).collect();
        assert_eq!(others, ["GHZXY"], "your files and app data belong to their own groups");
        assert_eq!(lib.yours().len(), 1);
    }
}
