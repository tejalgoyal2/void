//! Finds installed apps, so a folder called "com.spotify.client" can be called "Spotify".

use std::fs;
use std::path::Path;

pub struct App {
    pub name: String,
    /// Bundle id, lowercased. Example: "com.spotify.client".
    pub id: String,
    pub path: String,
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
            let id = plist::Value::from_file(path.join("Contents/Info.plist"))
                .ok()
                .and_then(|v| {
                    v.as_dictionary()?.get("CFBundleIdentifier")?.as_string().map(str::to_lowercase)
                })
                .unwrap_or_default();
            apps.push(App { name, id, path: path.to_string_lossy().into_owned() });
        } else if depth < 2 && path.is_dir() {
            look(&path, depth + 1, apps);
        }
    }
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
    by_id.or_else(|| apps.iter().find(|a| a.name.to_lowercase() == n))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_bundle_ids_and_names() {
        let apps = vec![App { name: "Spotify".into(), id: "com.spotify.client".into(), path: String::new() }];
        for folder in ["com.spotify.client", "com.spotify.client.helper", "2FNC3A47ZF.com.spotify.client", "Spotify"] {
            assert!(owner(folder, &apps).is_some(), "{folder}");
        }
        assert!(owner("com.spotify.clientele", &apps).is_none());
    }
}
