//! The few things Void remembers, in one small file.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{window::Color, Theme};

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// "terminal", "black" or "light".
    pub theme: String,
    /// Stay in the menu bar when the window is closed.
    pub menu_bar: bool,
    /// What the game overlay shows, in order.
    pub overlay: Vec<String>,
    /// "top-left", "top-right", "bottom-left" or "bottom-right".
    pub corner: String,
    /// Where the overlay goes: a screen's name, "built-in", "all", or empty for
    /// whichever one you're using.
    pub screen: String,
    /// Has looked through the Mac before, so macOS has asked its questions.
    pub scanned: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: "terminal".into(),
            menu_bar: true,
            overlay: ["fps", "cpu", "gpu", "memory", "gpu_memory", "battery"].map(String::from).to_vec(),
            corner: "top-right".into(),
            screen: String::new(),
            scanned: false,
        }
    }
}

impl Settings {
    /// What the window should look like before the page has loaded.
    pub fn look(&self) -> (Theme, Color) {
        match self.theme.as_str() {
            "light" => (Theme::Light, Color(247, 249, 247, 255)),
            "black" => (Theme::Dark, Color(0, 0, 0, 255)),
            _ => (Theme::Dark, Color(5, 8, 5, 255)),
        }
    }
}

fn file() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Library/Application Support/me.tgoyal.void/settings.json")
}

pub fn load() -> Settings {
    std::fs::read(file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn save(settings: &Settings) {
    let file = file();
    if let (Some(folder), Ok(text)) = (file.parent(), serde_json::to_vec_pretty(settings)) {
        let _ = std::fs::create_dir_all(folder);
        let _ = std::fs::write(file, text);
    }
}
