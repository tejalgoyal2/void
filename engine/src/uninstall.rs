//! Everything an app keeps around the Mac, and what apps you deleted left behind.
//!
//! Matching goes by bundle id, by the shared folders an app is signed to use,
//! and by its exact name. Anything weaker is shown but never picked for you.

use crate::apps::{self, App};
use crate::know::{self, Safety};
use crate::scan::on_disk;
use crate::{remove, Library};
use rayon::prelude::*;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    App,
    /// Settings, logins, saved work.
    Data,
    /// Caches and logs. The app makes them again.
    Temp,
    /// Runs in the background, or helps the app do admin things.
    Helper,
}

#[derive(Clone, Serialize)]
pub struct Piece {
    pub path: String,
    pub size: u64,
    pub is_dir: bool,
    pub kind: Kind,
    /// Certain enough to pick by default.
    pub sure: bool,
    /// Why it isn't picked.
    pub note: String,
    /// What would be lost, for the few places where that really matters.
    pub warning: String,
    /// macOS will ask for a password.
    pub admin: bool,
}

#[derive(Clone, Serialize)]
pub struct Installed {
    pub id: String,
    pub name: String,
    pub path: String,
    pub version: String,
    /// The app and everything that is surely its own.
    pub size: u64,
    pub app_size: u64,
    /// When it was last opened, if macOS remembers.
    pub opened: Option<i64>,
    pub pieces: Vec<Piece>,
}

/// What an app that's no longer here left behind.
#[derive(Clone, Serialize)]
pub struct Leftover {
    pub id: String,
    pub name: String,
    pub size: u64,
    pub pieces: Vec<Piece>,
}

/// Where apps keep things, inside your Library and the Mac's.
const PLACES: &[(&str, Kind)] = &[
    ("Application Support", Kind::Data),
    ("Containers", Kind::Data),
    ("Group Containers", Kind::Data),
    ("Preferences", Kind::Data),
    ("Preferences/ByHost", Kind::Data),
    ("WebKit", Kind::Data),
    ("HTTPStorages", Kind::Data),
    ("Cookies", Kind::Data),
    ("Application Scripts", Kind::Data),
    ("Caches", Kind::Temp),
    ("Logs", Kind::Temp),
    ("Saved Application State", Kind::Temp),
    ("LaunchAgents", Kind::Helper),
    ("LaunchDaemons", Kind::Helper),
    ("PrivilegedHelperTools", Kind::Helper),
];

/// Apps that keep a folder in your home under a name of its own.
const ELSEWHERE: &[(&str, &[&str])] = &[
    ("com.docker.docker", &[".docker"]),
    ("com.microsoft.vscode", &[".vscode"]),
    ("com.electron.ollama", &[".ollama"]),
    ("com.todesktop.230313mzl4w4u92", &[".cursor"]),
    ("org.virtualbox.app.virtualbox", &["VirtualBox VMs", ".VirtualBox"]),
    ("com.google.android.studio", &[".android", "Library/Android"]),
];

/// Makers whose apps share so much that "same maker" says nothing.
const TOO_COMMON: &[&str] = &["com.apple", "com.google", "com.microsoft", "com.adobe", "com.github", "com.electron", "com.todesktop", "io.github"];

/// Parts that many apps are built with. Their files don't belong to one app.
const NOT_APPS: &[&str] = &["org.swift", "org.webkit", "org.sparkle-project", "io.branch", "com.launchdarkly", "com.crashlytics", "com.datadoghq", "io.sentry", "com.segment", "com.plausiblelabs", "is.workflow"];

fn capital(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

/// "com.openai.chat" -> "Openai Chat", "net.shinyfrog.bear" -> "Bear"
fn readable(id: &str) -> String {
    let parts: Vec<&str> = id.split('.').collect();
    let last = parts.last().copied().unwrap_or(id);
    let vague = ["app", "chat", "client", "desktop", "mac", "macos", "launcher", "helper", "data", "agent", "network"].contains(&last);
    let name = if vague && parts.len() > 2 { format!("{} {last}", parts[parts.len() - 2]) } else { last.to_string() };
    let words = name.split(['-', '_', ' ']).filter(|w| !w.is_empty());
    words.map(capital).collect::<Vec<_>>().join(" ")
}

fn plain(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// "UBF8T346G9.com.x.y.plist" -> "com.x.y"
fn bare(name: &str) -> String {
    let mut n = name.to_lowercase();
    for end in [".plist", ".savedstate", ".binarycookies"] {
        n = n.strip_suffix(end).unwrap_or(&n).to_string();
    }
    if let Some((team, rest)) = n.split_once('.') {
        if team.len() == 10 && team.chars().any(|c| c.is_ascii_digit()) {
            n = rest.to_string();
        }
    }
    n.strip_prefix("group.").unwrap_or(&n).to_string()
}

/// "com.maker.app" -> "com.maker"
fn maker(id: &str) -> Option<&str> {
    let second = id.match_indices('.').nth(1)?.0;
    Some(&id[..second])
}

#[derive(PartialEq, PartialOrd, Clone, Copy, Debug)]
enum Claim {
    Maker,
    Name,
    /// By bundle id. Longer ids win, so "com.x.pro" isn't taken by "com.x".
    Id(usize),
}

fn claim(app: &App, name: &str) -> Option<Claim> {
    let n = bare(name);
    let by_id = std::iter::once(&app.id)
        .chain(&app.helpers)
        .filter(|id| !id.is_empty() && (n == **id || n.strip_prefix(id.as_str()).is_some_and(|rest| rest.starts_with('.'))))
        .map(|id| id.len())
        .max();
    if let Some(length) = by_id {
        return Some(Claim::Id(length));
    }
    if app.groups.iter().any(|g| g.eq_ignore_ascii_case(name)) {
        return Some(Claim::Id(name.len()));
    }
    let n_plain = plain(&n);
    if n_plain.len() >= 3 && [&app.name, &app.short].iter().any(|own| plain(own) == n_plain) {
        return Some(Claim::Name);
    }
    let same_maker = maker(&app.id).is_some_and(|m| !TOO_COMMON.contains(&m) && n.starts_with(&format!("{m}.")));
    same_maker.then_some(Claim::Maker)
}

/// "BraveSoftware/Brave-Browser" and "Google/Chrome": a maker's folder with the app inside.
fn claims_inner(app: &App, outer: &str, inner: &str) -> bool {
    let (inner, both) = (plain(inner), plain(&format!("{outer}{inner}")));
    [&app.name, &app.short].iter().map(|n| plain(n)).filter(|n| n.len() >= 6).any(|own| {
        let yearly = inner.strip_prefix(&own).is_some_and(|rest| rest.chars().all(|c| c.is_ascii_digit()));
        both == own || yearly
    })
}

struct Entry {
    name: String,
    path: String,
    kind: Kind,
    is_dir: bool,
    admin: bool,
    /// Folders directly inside, for makers' folders.
    inner: Vec<String>,
}

impl Library {
    /// Everything in the places apps keep things, listed once.
    fn kept(&self) -> Vec<Entry> {
        // SAFETY: always succeeds.
        let me = unsafe { libc::getuid() };
        let mut entries = Vec::new();
        for root in [format!("{}/Library", self.home), "/Library".into()] {
            for (place, kind) in PLACES {
                let base = format!("{root}/{place}");
                for e in fs::read_dir(&base).into_iter().flatten().flatten() {
                    let Ok(meta) = e.metadata() else { continue };
                    let name = e.file_name().to_string_lossy().into_owned();
                    let path = format!("{base}/{name}");
                    let nested = meta.is_dir() && matches!(*place, "Application Support" | "Caches" | "Logs");
                    let inner = if nested {
                        self.find(&path).map(|n| n.dirs.iter().map(|d| d.name.clone()).collect()).unwrap_or_default()
                    } else {
                        Vec::new()
                    };
                    entries.push(Entry { name, path, kind: *kind, is_dir: meta.is_dir(), admin: root == "/Library" || meta.uid() != me, inner });
                }
            }
        }
        entries
    }

    fn size_on_disk(&self, path: &str) -> u64 {
        self.find(path).map(|n| n.size).unwrap_or_else(|| fs::symlink_metadata(path).map_or(0, |m| on_disk(&m)))
    }

    fn pieces(&self, app: &App, kept: &[Entry]) -> Vec<Piece> {
        // SAFETY: always succeeds.
        let me = unsafe { libc::getuid() };
        let owner = fs::symlink_metadata(&app.path).map_or(me, |m| m.uid());
        let mut out = vec![Piece {
            path: app.path.clone(),
            size: self.size_on_disk(&app.path),
            is_dir: true,
            kind: Kind::App,
            sure: true,
            note: String::new(),
            warning: String::new(),
            admin: owner != me,
        }];
        let others = || self.apps.iter().filter(|a| a.path != app.path);
        let mut add = |path: String, kind: Kind, is_dir: bool, admin: bool, note: String| {
            if remove::leftover_refusal(&path, &self.home).is_none() {
                let known = know::direct(&path, &self.home, &self.apps).filter(|(i, _)| i.source == "known" && i.safety == Safety::Think);
                let warning = known.map(|(i, _)| i.if_delete).unwrap_or_default();
                out.push(Piece { size: self.size_on_disk(&path), path, is_dir, kind, sure: note.is_empty(), note, warning, admin });
            }
        };
        for e in kept {
            if let Some(mine) = claim(app, &e.name) {
                let best = others().filter_map(|a| Some((claim(a, &e.name)?, a))).max_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
                let note = match (&best, mine) {
                    // Someone else's claim is stronger, so it isn't this app's at all.
                    (Some((theirs, _)), _) if *theirs > mine => continue,
                    // Same maker as another app here: no telling whose it is.
                    (Some((theirs, _)), Claim::Maker) if *theirs == mine => continue,
                    (Some((_, other)), _) if matches!(best, Some((Claim::Id(_) | Claim::Name, _))) => format!("{} uses this too.", other.name),
                    _ => String::new(),
                };
                add(e.path.clone(), e.kind, e.is_dir, e.admin, note);
            } else {
                for inner in e.inner.iter().filter(|inner| claims_inner(app, &e.name, inner)) {
                    add(format!("{}/{inner}", e.path), e.kind, true, e.admin, String::new());
                }
            }
        }
        let own = ELSEWHERE.iter().find(|(id, _)| *id == app.id).map_or(&[][..], |(_, names)| names);
        for name in own {
            let path = format!("{}/{name}", self.home);
            if Path::new(&path).exists() {
                add(path, Kind::Data, true, false, String::new());
            }
        }
        out.sort_by(|a, b| b.size.cmp(&a.size));
        out
    }

    /// Every app you could remove, with all its pieces. Biggest first.
    pub fn installed(&self) -> Vec<Installed> {
        let kept = self.kept();
        let mine: Vec<&App> = self.apps.iter().filter(|a| !a.path.starts_with("/System/") && a.id != "me.tgoyal.void").collect();
        let opened = apps::last_opened(&mine);
        let mut list: Vec<Installed> = mine
            .par_iter()
            .map(|app| {
                let pieces = self.pieces(app, &kept);
                Installed {
                    id: app.id.clone(),
                    name: app.name.clone(),
                    path: app.path.clone(),
                    version: app.version.clone(),
                    size: pieces.iter().filter(|p| p.sure).map(|p| p.size).sum(),
                    app_size: pieces.iter().find(|p| p.kind == Kind::App).map_or(0, |p| p.size),
                    opened: opened.get(&app.path).copied(),
                    pieces,
                }
            })
            .collect();
        list.sort_by(|a, b| b.size.cmp(&a.size));
        list
    }

    /// Things named after an app that isn't on this Mac any more.
    pub fn leftovers(&self) -> Vec<Leftover> {
        // Apps can live anywhere, so ask Spotlight for all of them, not just /Applications.
        let known: HashSet<String> = apps::ids_everywhere().into_iter().chain(self.apps.iter().flat_map(|a| a.helpers.iter().cloned().chain([a.id.clone()]))).collect();
        let makers: HashSet<&str> = known.iter().filter_map(|id| maker(id)).collect();
        let mut found: HashMap<String, Vec<Piece>> = HashMap::new();
        for e in self.kept() {
            let id = bare(&e.name);
            let Some(maker_id) = maker(&id) else { continue };
            let usual = ["com", "org", "net", "io", "app", "co", "dev", "me", "us", "de", "ai", "eu", "tv", "fr", "uk", "ca"];
            let looks_like_an_id = id.split('.').next().is_some_and(|first| usual.contains(&first)) && !id.contains(' ');
            // Apple names its own shared folders with other people's-looking ids.
            let apples = id.contains("com.apple.") || e.name.starts_with("systemgroup.");
            if !looks_like_an_id || apples || NOT_APPS.contains(&maker_id) || makers.contains(maker_id) || self.apps.iter().any(|a| claim(a, &e.name).is_some()) {
                continue;
            }
            if remove::leftover_refusal(&e.path, &self.home).is_some() {
                continue;
            }
            let whole: String = id.split('.').take(3).collect::<Vec<_>>().join(".");
            found.entry(whole).or_default().push(Piece { size: self.size_on_disk(&e.path), path: e.path, is_dir: e.is_dir, kind: e.kind, sure: true, note: String::new(), warning: String::new(), admin: e.admin });
        }
        let mut list: Vec<Leftover> = found
            .into_iter()
            .map(|(id, pieces)| {
                Leftover { size: pieces.iter().map(|p| p.size).sum(), name: readable(&id), id, pieces }
            })
            .filter(|l| l.size >= 100_000)
            .collect();
        list.sort_by(|a, b| b.size.cmp(&a.size));
        list
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str, id: &str, groups: &[&str]) -> App {
        App { name: name.into(), id: id.into(), path: format!("/Applications/{name}.app"), short: name.into(), groups: groups.iter().map(|g| g.to_string()).collect(), ..App::default() }
    }

    #[test]
    fn finds_an_apps_own_things() {
        let zoom = app("zoom.us", "us.zoom.xos", &["BJ4HAAB9B3.ZoomClient3rd"]);
        for name in ["us.zoom.xos", "us.zoom.xos.plist", "us.zoom.xos.savedState", "BJ4HAAB9B3.ZoomClient3rd", "zoom.us"] {
            assert!(claim(&zoom, name) > Some(Claim::Maker), "{name}");
        }
        // Its updater is by the same maker, so it's offered but not picked.
        assert_eq!(claim(&zoom, "us.zoom.updater.plist"), Some(Claim::Maker));
        for name in ["us.zoomer.x", "com.apple.zoom", "Zoom Player"] {
            assert_eq!(claim(&zoom, name), None, "{name}");
        }
    }

    #[test]
    fn a_longer_id_beats_a_shorter_one() {
        let (lite, pro) = (app("Thing", "com.x.thing", &[]), app("Thing Pro", "com.x.thing.pro", &[]));
        assert!(claim(&pro, "com.x.thing.pro.plist") > claim(&lite, "com.x.thing.pro.plist"));
    }

    #[test]
    fn big_makers_are_not_a_reason() {
        let word = app("Microsoft Word", "com.microsoft.word", &[]);
        assert_eq!(claim(&word, "com.microsoft.teams2"), None);
    }

    #[test]
    fn leftovers_get_names_people_know() {
        for (id, name) in [("net.shinyfrog.bear", "Bear"), ("com.openai.chat", "Openai Chat"), ("dev.warp.warp-stable", "Warp Stable")] {
            assert_eq!(readable(id), name);
        }
    }

    #[test]
    fn looks_inside_makers_folders() {
        assert!(claims_inner(&app("Brave Browser", "com.brave.browser", &[]), "BraveSoftware", "Brave-Browser"));
        assert!(claims_inner(&app("Google Chrome", "com.google.chrome", &[]), "Google", "Chrome"));
        assert!(claims_inner(&app("IntelliJ IDEA", "com.jetbrains.intellij", &[]), "JetBrains", "IntelliJIdea2026.1"));
        assert!(!claims_inner(&app("Google Chrome", "com.google.chrome", &[]), "Google", "DriveFS"));
    }
}
