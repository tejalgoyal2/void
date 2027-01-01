//! Finds installed apps, so a folder called "com.spotify.client" can be called "Spotify".

use rayon::prelude::*;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::process::Command;

#[derive(Default)]
pub struct App {
    pub name: String,
    /// Bundle id, lowercased. Example: "com.spotify.client".
    pub id: String,
    pub path: String,
    /// The app's internal name, e.g. "Code" for Visual Studio Code.
    pub short: String,
    pub version: String,
    /// Ids of extensions and login items inside it, which keep their own folders.
    pub helpers: Vec<String>,
    /// Shared folders it is signed to use.
    pub groups: Vec<String>,
}

pub fn installed(home: &str) -> Vec<App> {
    let mut apps = Vec::new();
    for root in ["/Applications".to_string(), "/System/Applications".to_string(), format!("{home}/Applications")] {
        look(Path::new(&root), 0, &mut apps);
    }
    apps
}

fn look(dir: &Path, depth: u8, apps: &mut Vec<App>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "app") {
            let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let info = plist::Value::from_file(path.join("Contents/Info.plist")).ok();
            let key = |k: &str| {
                info.as_ref().and_then(|v| v.as_dictionary()?.get(k)?.as_string()).unwrap_or_default().to_string()
            };
            apps.push(App {
                name,
                id: key("CFBundleIdentifier").to_lowercase(),
                short: key("CFBundleName"),
                version: key("CFBundleShortVersionString"),
                path: path.to_string_lossy().into_owned(),
                ..App::default()
            });
        } else if depth < 2 && path.is_dir() {
            look(&path, depth + 1, apps);
        }
    }
}

/// Look inside each app for what it's signed to use. Slower, so it's done once per scan.
pub fn look_closer(apps: &mut [App]) {
    apps.par_iter_mut().filter(|a| !a.path.starts_with("/System/")).for_each(|app| {
        let contents = Path::new(&app.path).join("Contents");
        for place in ["PlugIns", "Extensions", "Library/LoginItems"] {
            for e in fs::read_dir(contents.join(place)).into_iter().flatten().flatten() {
                let info = plist::Value::from_file(e.path().join("Contents/Info.plist")).ok();
                if let Some(id) = info.as_ref().and_then(|v| v.as_dictionary()?.get("CFBundleIdentifier")?.as_string()) {
                    app.helpers.push(id.to_lowercase());
                }
            }
        }
        let signed = Command::new("/usr/bin/codesign").args(["-d", "--entitlements", "-", "--xml", &app.path]).output();
        let rights = signed.ok().and_then(|o| plist::Value::from_reader(std::io::Cursor::new(o.stdout)).ok());
        let groups = rights.as_ref().and_then(|v| v.as_dictionary()?.get("com.apple.security.application-groups")?.as_array());
        app.groups = groups.into_iter().flatten().filter_map(|g| g.as_string().map(String::from)).collect();
    });
}

/// When each app was last opened, as far as Spotlight knows.
pub fn last_opened(apps: &[&App]) -> HashMap<String, i64> {
    let paths: Vec<&str> = apps.iter().map(|a| a.path.as_str()).collect();
    let Ok(out) = Command::new("/usr/bin/mdls").args(["-raw", "-name", "kMDItemLastUsedDate"]).args(&paths).output() else { return HashMap::new() };
    // One answer per app, in order, separated by NUL.
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    paths.iter().zip(text.split('\0')).filter_map(|(path, date)| Some((path.to_string(), seconds(date)?))).collect()
}

/// "2026-12-21 18:05:00 +0000" to seconds since 1970.
fn seconds(date: &str) -> Option<i64> {
    let n: Vec<i64> = date.split(|c: char| !c.is_ascii_digit()).filter_map(|s| s.parse().ok()).collect();
    let [year, month, day, hour, minute, second, ..] = n[..] else { return None };
    // Days since 1970, counting years from March so leap days come last.
    let (y, m) = if month > 2 { (year, month - 3) } else { (year - 1, month + 9) };
    let days = 365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + day - 1 - 719_468;
    Some(days * 86_400 + hour * 3600 + minute * 60 + second)
}

/// Ids of every app on this Mac, wherever it lives.
pub fn ids_everywhere() -> Vec<String> {
    let found = Command::new("/usr/bin/mdfind").arg("kMDItemContentType == 'com.apple.application-bundle'").output();
    let text = found.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let paths: Vec<&str> = text.lines().filter(|p| !p.contains("/.Trash/")).collect();
    paths
        .par_iter()
        .filter_map(|p| {
            let info = plist::Value::from_file(Path::new(p).join("Contents/Info.plist")).ok()?;
            Some(info.as_dictionary()?.get("CFBundleIdentifier")?.as_string()?.to_lowercase())
        })
        .collect()
}

/// Which installed app does a folder with this name belong to?
pub fn owner<'a>(folder: &str, apps: &'a [App]) -> Option<&'a App> {
    let mut n = folder.to_lowercase();
    for suffix in [".plist", ".savedstate", ".binarycookies"] {
        n = n.trim_end_matches(suffix).to_string();
    }
    // Shared folders are prefixed with a developer's team code or "group.".
    if let Some((first, rest)) = n.split_once('.') {
        if first == "group" || (first.len() == 10 && first.chars().any(|c| c.is_ascii_digit())) {
            n = rest.to_string();
        }
    }
    let by_id = apps
        .iter()
        .filter(|a| !a.id.is_empty() && (n == a.id || n.starts_with(&format!("{}.", a.id))))
        .max_by_key(|a| a.id.len());
    by_id
        .or_else(|| apps.iter().find(|a| a.name.to_lowercase() == n))
        .or_else(|| apps.iter().find(|a| a.short.to_lowercase() == n))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_spotlight_dates() {
        assert_eq!(seconds("1970-01-01 00:00:00 +0000"), Some(0));
        assert_eq!(seconds("2024-02-29 12:30:05 +0000"), Some(1_709_209_805));
        assert_eq!(seconds("(null)"), None);
    }

    #[test]
    fn matches_bundle_ids_and_names() {
        let apps = vec![App { name: "Spotify".into(), id: "com.spotify.client".into(), short: "Tunes".into(), ..App::default() }];
        for folder in ["com.spotify.client", "com.spotify.client.helper", "2FNC3A47ZF.com.spotify.client", "Spotify", "tunes"] {
            assert!(owner(folder, &apps).is_some(), "{folder}");
        }
        assert!(owner("com.spotify.clientele", &apps).is_none());
    }
}
