//! "What is this folder?" in plain words.
//!
//! Rule of the house: if we don't know, we say so. A confident wrong answer is
//! how people lose files.

use crate::apps::{owner, App};
use serde::Serialize;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Safety {
    /// Comes back by itself.
    Clear,
    /// Comes back, but you have to download or install it again.
    Redownload,
    /// Might hold your own stuff or settings.
    Think,
    /// Leave it alone.
    Keep,
    Unknown,
}

#[derive(Clone, Serialize)]
pub struct Info {
    pub title: String,
    pub what: String,
    pub safety: Safety,
    pub if_delete: String,
    pub get_back: String,
    /// "known", "app", "guess", "inside" or "unknown". Shown to the user.
    pub source: &'static str,
}

struct Rule {
    /// "~/x" is inside your home folder, "/x" is anywhere on the disk.
    path: &'static str,
    title: &'static str,
    what: &'static str,
    safety: Safety,
    if_delete: &'static str,
    get_back: &'static str,
    /// Big catch-all folders. Their contents don't inherit this explanation.
    broad: bool,
}

macro_rules! rule {
    ($path:expr, $title:expr, $what:expr, $safety:ident, $del:expr, $back:expr) => {
        Rule { path: $path, title: $title, what: $what, safety: Safety::$safety, if_delete: $del, get_back: $back, broad: false }
    };
    (broad $path:expr, $title:expr, $what:expr, $safety:ident) => {
        Rule { path: $path, title: $title, what: $what, safety: Safety::$safety, if_delete: "Open it up and decide piece by piece.", get_back: "", broad: true }
    };
}

#[rustfmt::skip]
const RULES: &[Rule] = &[
    rule!(broad "/Users", "People", "One folder for each person who uses this Mac.", Keep),
    rule!("/Users/Shared", "Shared folder", "Files every account on this Mac can reach.", Think, "Other accounts or some games may miss files.", "Only from a backup."),
    rule!(broad "~", "Your home folder", "Everything that's yours: files, settings, and lots of hidden app stuff.", Think),
    rule!(broad "~/Library", "Your app data", "Where apps keep their settings, caches and saved stuff. Normally hidden by macOS.", Think),
    rule!(broad "~/Library/Caches", "Caches", "Temporary copies apps keep so they open faster.", Clear),
    rule!(broad "~/Library/Application Support", "App data", "Each app's own storage. Some of it is just junk, some is your work.", Think),
    rule!(broad "~/Library/Containers", "Sandboxed app data", "Private boxes macOS gives some apps to keep their things in.", Think),
    rule!(broad "~/Library/Group Containers", "Shared app data", "Data shared between apps from the same company.", Think),
    rule!(broad "/Library", "Mac-wide app data", "Like your Library, but for everyone on this Mac. Drivers and helpers live here.", Keep),
    rule!(broad "/private", "macOS internals", "System logs, temp files and settings.", Keep),
    rule!(broad "/System", "macOS downloads", "Things macOS added after it was installed.", Keep),
    rule!("/System/Library/AssetsV2", "Apple's extra downloads", "Apple Intelligence models, voices, dictionaries and the like. macOS manages these.", Keep, "macOS blocks it, and features would break.", "Turning a feature off in System Settings can free some."),
    rule!(broad "/opt", "Add-on tools", "Where tools like Homebrew get installed.", Think),
    rule!("/usr", "Unix tools", "Command-line programs and their bits.", Keep, "Commands stop working.", "Reinstall whatever put them there."),
    rule!(broad "~/Applications", "Your own apps", "Apps installed just for you.", Think),
    rule!("~/Music", "Music", "Your music and the Music app's library.", Think, "Songs you added yourself could be gone.", "Re-download bought songs, or a backup."),
    rule!("~/Movies", "Movies", "Your videos.", Think, "They're your files. Gone is gone.", "Only from a backup."),
    rule!("~/.local", "Command-line tool data", "Programs and data installed just for you by terminal tools.", Think, "Some terminal tools stop working.", "Install those tools again."),
    rule!("~/.pyenv", "Python versions", "Different Python versions managed by pyenv.", Redownload, "Projects using them stop until reinstalled.", "pyenv install <version>"),
    rule!("~/.m2", "Java package cache", "Libraries Maven downloaded.", Redownload, "Next Java build downloads them again.", "Automatic."),
    rule!("~/.vscode", "VS Code extensions", "Your editor's add-ons.", Think, "Extensions disappear.", "Install them again."),
    rule!("~/.gemini", "Gemini tool data", "History and settings for Google's Gemini command-line tools.", Think, "You lose history and settings.", "Only from a backup."),
    rule!("~/nltk_data", "Language data for Python", "Word lists and models the NLTK library downloaded.", Redownload, "Scripts that need it will ask again.", "nltk.download()"),
    rule!("~/Calibre Library", "Your ebooks", "The books you keep in Calibre.", Think, "Your books are gone.", "Only from a backup."),
    rule!("~/Library/Logs", "Logs", "Diaries apps write about what they did.", Clear, "You lose old error reports.", "New ones appear by themselves."),
    rule!("/Applications", "Your apps", "The apps installed on this Mac.", Think, "Removing an app can leave its data behind.", "Install it again."),
    rule!("/private/var/folders", "macOS temp files", "Scratch space for running apps. The random names are on purpose.", Keep, "Apps can misbehave. macOS cleans it itself.", "A restart clears much of it."),
    rule!("/private/var/vm", "Swap", "Memory macOS parked on disk because RAM was full.", Keep, "Don't. macOS manages it.", "A restart shrinks it."),
    rule!("/opt/homebrew", "Homebrew tools", "Command-line tools you installed with brew.", Think, "Those tools stop working.", "brew install them again."),
    rule!("~/Desktop", "Desktop", "Your files.", Think, "They're your files. Gone is gone.", "Only from a backup."),
    rule!("~/Documents", "Documents", "Your files.", Think, "They're your files. Gone is gone.", "Only from a backup."),
    rule!("~/Downloads", "Downloads", "Stuff you downloaded. Often full of old installers.", Think, "You lose whatever you didn't move elsewhere.", "Download again, if it's still online."),
    rule!("~/Pictures", "Pictures", "Your photos, including the Photos library.", Think, "Photos could be gone for good.", "iCloud or a backup."),
    rule!("~/.Trash", "Trash", "Things you already threw out.", Clear, "That space comes back for real.", "You can't, once emptied."),
    rule!("~/.ollama", "Ollama AI models", "AI models downloaded to run on your Mac. Each is several GB.", Redownload, "Models stop working until downloaded again. Ones you built yourself are lost.", "ollama pull <name>"),
    rule!("~/.cache", "Tool caches", "Caches from command-line tools.", Redownload, "Tools fetch things again.", "Automatic on next use."),
    rule!("~/.npm", "npm cache", "Copies of JavaScript packages npm downloaded.", Redownload, "Next install is slower.", "Automatic."),
    rule!("~/.cargo", "Rust tools and packages", "Cargo, its installed tools and downloaded crates.", Think, "Installed Rust tools disappear.", "Reinstall Rust."),
    rule!("~/.rustup", "Rust compiler", "The Rust toolchain itself.", Redownload, "Rust stops working.", "rustup toolchain install stable"),
    rule!("~/.docker", "Docker settings", "Docker's settings and logins.", Think, "Docker forgets its setup.", "Set it up again."),
    rule!("~/.claude", "Claude Code data", "Chat history, settings and memory for Claude Code.", Think, "You lose history and settings.", "Only from a backup."),
    rule!("~/.ssh", "SSH keys", "The keys that log you into servers and GitHub.", Keep, "You get locked out.", "Make new keys and add them everywhere."),
    rule!("~/miniconda3", "Miniconda (Python)", "A separate Python with its own packages.", Think, "Python projects using it break.", "Reinstall Miniconda and the packages."),
    rule!("~/go", "Go workspace", "Go's folder. Can hold your own code under src/, as well as downloads.", Think, "Any code of yours in here is gone.", "Only from git or a backup."),
    rule!("~/go/pkg/mod", "Go downloaded packages", "Libraries Go fetched for your projects.", Redownload, "Next build downloads them again.", "go mod download"),
    rule!("~/Library/Caches/Homebrew", "Homebrew downloads", "Installers brew already used.", Clear, "Nothing breaks.", "brew downloads again if needed."),
    rule!("~/Library/Caches/go-build", "Go build cache", "Leftovers that make Go builds faster.", Clear, "Next build is slower.", "Automatic."),
    rule!("~/Library/Caches/pip", "Python package cache", "Copies of packages pip downloaded.", Clear, "Next install is slower.", "Automatic."),
    rule!("~/Library/Caches/grype", "Grype's vulnerability list", "A database the Grype security scanner downloads.", Redownload, "Next scan downloads it first.", "Automatic."),
    rule!("~/Library/Caches/ms-playwright", "Playwright browsers", "Spare browsers used for automated testing.", Redownload, "Browser tests fail until reinstalled.", "npx playwright install"),
    rule!("~/Library/Caches/com.spotify.client", "Spotify cache", "Streamed music, and possibly songs saved for offline.", Redownload, "Offline songs may need downloading again.", "Spotify fetches them."),
    rule!("~/Library/Containers/com.docker.docker", "Docker's virtual disk", "One big file holding all your images, containers and databases.", Think, "Every container and database inside is gone.", "Only rebuild. Data is lost."),
    rule!("~/Library/Application Support/com.apple.wallpaper", "Video wallpapers", "The moving wallpapers and screensavers macOS downloads.", Redownload, "Wallpaper goes still until downloaded again.", "Pick it again in System Settings."),
    rule!("~/Library/Application Support/Claude", "Claude app data", "The Claude desktop app's files, including a virtual machine for some features.", Think, "You may need to sign in again.", "Most of it re-downloads."),
    rule!("~/Library/Application Support/CrossOver", "CrossOver bottles", "Windows apps and games, each in its own 'bottle'. Saves live here too.", Think, "Installed games and their saves are gone.", "Reinstall. Saves only from backup or cloud."),
    rule!("~/Library/Messages", "Messages", "Your iMessage history and attachments.", Think, "Chats and photos in them can be lost.", "iCloud, if it was on."),
    rule!("~/Library/Mail", "Mail", "Email saved on this Mac.", Think, "Mail has to download again, local-only mail is lost.", "From your mail server."),
    rule!("~/Library/Application Support/com.docker.install", "Docker update download", "A Docker update that was downloaded or half installed.", Redownload, "Docker downloads the update again. Quit Docker first.", "Automatic."),
    rule!("~/Library/Application Support/Google", "Chrome and Google app data", "Chrome profiles: bookmarks, history, extensions and saved logins.", Think, "You lose anything not synced to your account.", "Sign in again if sync was on."),
    rule!("~/Library/Application Support/Arc", "Arc browser data", "Profiles, tabs and saved logins for the Arc browser.", Think, "Tabs and settings can be lost.", "Sign in again if sync was on."),
    rule!("~/Library/Application Support/Notion", "Notion app data", "Local copy and settings for Notion.", Think, "You sign in again. Unsynced changes are lost.", "Sign in; synced pages return."),
    rule!("/Library/Application Support/GarageBand", "GarageBand sounds", "Instruments and loops GarageBand downloaded.", Redownload, "Sounds go missing until downloaded again.", "GarageBand's sound library."),
    rule!("/Library/Application Support/Logic", "Logic sounds", "Instruments and loops shared by Logic and GarageBand.", Redownload, "Sounds go missing until downloaded again.", "The app's sound library."),
    rule!("/Library/Application Support/Adobe", "Adobe shared files", "Files Adobe apps share between each other.", Think, "Adobe apps may stop opening.", "Reinstall the Adobe apps."),
    rule!("~/Library/Mobile Documents", "iCloud Drive", "Local copies of your iCloud files.", Think, "Deleting here deletes from iCloud too.", "iCloud's recently deleted."),
    rule!("~/Library/Keychains", "Passwords", "Your saved passwords and certificates.", Keep, "You lose saved logins.", "iCloud Keychain, maybe."),
    rule!("~/Library/Developer", "Apple developer files", "Xcode builds, archives, simulators and device files. Archives of released apps live here.", Think, "Archives and simulator data can't be recreated.", "Only build output comes back by itself."),
    // Common on other people's Macs.
    rule!("~/Library/Application Support/MobileSync", "iPhone and iPad backups", "Full backups of your devices, made by Finder.", Think, "If it's the only backup of an old phone, it's gone for good.", "Only by backing up the device again."),
    rule!("~/Pictures/Photos Library.photoslibrary", "Your Photos library", "Every photo and video in the Photos app.", Think, "Photos can be gone for good.", "iCloud Photos, if it was on, or a backup."),
    rule!("~/Library/Application Support/Steam", "Steam games", "Games installed through Steam, and some of their saves.", Think, "Games and any local-only saves are gone.", "Reinstall. Saves from Steam Cloud, if the game uses it."),
    rule!("~/Library/Application Support/Firefox", "Firefox data", "Profiles: bookmarks, history, extensions and saved logins.", Think, "You lose anything not synced to your account.", "Sign in again if sync was on."),
    rule!("~/Library/Application Support/Slack", "Slack app data", "Local copy and settings for Slack.", Think, "You sign in again. Drafts may be lost.", "Sign in; messages return."),
    rule!("~/Library/Application Support/discord", "Discord app data", "Cache and settings for Discord.", Think, "You sign in again.", "Sign in."),
    rule!("~/Library/Application Support/Spotify", "Spotify app data", "Settings and offline data for Spotify.", Think, "You sign in again. Offline songs download again.", "Sign in."),
    rule!("~/Library/Group Containers/group.net.whatsapp.WhatsApp.shared", "WhatsApp chats and media", "Messages, photos and videos saved by WhatsApp on this Mac.", Think, "Chats and media on this Mac can be lost.", "From your phone, not always everything."),
    rule!("~/Library/Group Containers/6N38VWS5BX.ru.keepcoder.Telegram", "Telegram data", "Downloaded media and local chat data for Telegram.", Think, "Secret chats are lost. Media downloads again.", "Sign in; cloud chats return."),
    rule!("~/Library/Group Containers/UBF8T346G9.Office", "Microsoft Office data", "Shared Office files, including Outlook mail saved on this Mac.", Think, "Local-only mail and settings can be lost.", "From your account, if it was synced."),
    rule!("~/Library/Containers/com.utmapp.UTM", "UTM virtual machines", "Whole computers inside a file, each with its own data.", Think, "Everything inside those machines is gone.", "Only from a backup."),
    rule!("~/Parallels", "Parallels virtual machines", "Whole computers inside a file, each with its own data.", Think, "Everything inside those machines is gone.", "Only from a backup."),
    rule!("~/Virtual Machines.localized", "Virtual machines", "Whole computers inside a file, each with its own data.", Think, "Everything inside those machines is gone.", "Only from a backup."),
    rule!("~/anaconda3", "Anaconda (Python)", "A separate Python with its own packages.", Think, "Python projects using it break.", "Reinstall Anaconda and the packages."),
    rule!("~/.nvm", "Node versions", "Different Node.js versions managed by nvm.", Redownload, "Projects and global tools stop until reinstalled.", "nvm install <version>"),
    rule!("~/.gradle", "Gradle data", "Downloads and settings for Java and Android builds. Settings can hold signing keys.", Think, "Saved settings and keys are lost.", "Downloads return. Keys only from backup."),
    rule!("~/.gradle/caches", "Gradle downloads", "Libraries and build leftovers Gradle saved.", Redownload, "Next build is slow.", "Automatic."),
    rule!("~/.gem", "Ruby packages", "Gems installed just for you.", Redownload, "Ruby tools stop until reinstalled.", "gem install <name>"),
    rule!("~/Library/Android/sdk", "Android SDK", "Tools and system images for building Android apps.", Redownload, "Android builds stop working.", "Android Studio downloads it again."),
    rule!("~/Library/Developer/CoreSimulator", "iOS simulators", "Simulated iPhones and iPads, with the apps and data inside them.", Think, "Test data inside the simulators is lost.", "Xcode downloads fresh simulators."),
    rule!("/Library/Developer", "Apple developer tools", "Compilers, git and simulator files used by developers.", Think, "git and compilers stop working.", "xcode-select --install"),
    rule!("/Library/Application Support/com.apple.idleassetsd", "Aerial wallpaper videos", "The 4K moving wallpapers and screen savers macOS downloaded.", Redownload, "Those wallpapers download again if you pick them. Removing needs your admin password.", "System Settings > Wallpaper."),
    rule!("/Library/Updates", "macOS update downloads", "Updates macOS fetched. It clears them itself.", Keep, "An update could break. Leave it to macOS.", "Software Update."),
    rule!("/usr/local", "Add-on tools", "Tools installed by you or by apps. Homebrew lives here on Intel Macs.", Think, "Those tools stop working.", "Install them again."),
    rule!("~/Library/Developer/Xcode/DerivedData", "Xcode build leftovers", "Temporary build output.", Clear, "Next build is slower.", "Automatic."),
];

/// Folders that projects can rebuild: (folder name, file that must sit next to it, rule).
#[rustfmt::skip]
const PROJECT: &[(&str, &str, Rule)] = &[
    ("node_modules", "package.json", rule!("", "JavaScript packages", "Libraries this project downloaded.", Redownload, "The project won't run until you reinstall.", "npm install")),
    (".venv", "", rule!("", "Python environment", "This project's own copy of Python packages.", Redownload, "The project won't run until you rebuild it.", "python3 -m venv .venv, then pip install")),
    ("target", "Cargo.toml", rule!("", "Rust build output", "Compiled files. Often huge.", Clear, "Next build is slow.", "cargo build")),
    (".terraform", "", rule!("", "Terraform downloads", "Cloud provider plugins for this project.", Redownload, "Terraform needs setting up again.", "terraform init")),
    (".next", "package.json", rule!("", "Next.js build output", "Built website files.", Clear, "Next build is slower.", "npm run build")),
    ("__pycache__", "", rule!("", "Python cache", "Pre-compiled Python files.", Clear, "Nothing breaks.", "Automatic.")),
];

/// Downloads or build output that a project can make again.
pub fn is_project_folder(name: &str) -> bool {
    PROJECT.iter().any(|(folder, _, _)| *folder == name)
}

const BUCKETS: &[&str] = &[
    "Caches", "Containers", "Group Containers", "Application Support", "Logs", "Preferences",
    "Saved Application State", "HTTPStorages", "WebKit", "Application Scripts",
];

fn info(r: &Rule, source: &'static str) -> Info {
    Info {
        title: r.title.into(),
        what: r.what.into(),
        safety: r.safety,
        if_delete: r.if_delete.into(),
        get_back: r.get_back.into(),
        source,
    }
}

/// The "Caches" in ".../Library/Caches/x", if that's where x sits.
pub fn bucket(path: &str) -> Option<&'static str> {
    let parent = Path::new(path).parent()?.to_str()?;
    BUCKETS.iter().copied().find(|b| parent.ends_with(&format!("/Library/{b}")))
}

/// Project folders only count inside your own projects. A node_modules buried in
/// an app or an editor extension is part of that app, and deleting it breaks it.
fn in_your_projects(path: &str, home: &str) -> bool {
    let Some(rest) = path.strip_prefix(&format!("{home}/")) else { return false };
    let parts: Vec<&str> = rest.split('/').collect();
    let above = &parts[..parts.len().saturating_sub(1)];
    !matches!(parts[0], "Library" | "Applications")
        && !above.iter().any(|p| p.starts_with('.') || p.ends_with(".app") || *p == "node_modules" || p.starts_with("miniconda"))
}

/// What we can say about this exact folder, without looking at its parents.
pub fn direct(path: &str, home: &str, apps: &[App]) -> Option<(Info, bool)> {
    let short = path.strip_prefix(home).map(|r| format!("~{r}"));
    if let Some(r) = RULES.iter().find(|r| r.path == path || Some(r.path) == short.as_deref()) {
        return Some((info(r, "known"), r.broad));
    }
    let name = Path::new(path).file_name()?.to_str()?;

    if in_your_projects(path, home) {
        for (folder, neighbour, rule) in PROJECT {
            let next_door = Path::new(path).with_file_name(neighbour);
            if *folder == name && (neighbour.is_empty() || crate::scan::real(&next_door.to_string_lossy()).exists()) {
                return Some((info(rule, "known"), false));
            }
        }
    }
    if let Some(app) = name.strip_suffix(".app") {
        return Some((Info {
            title: app.into(),
            what: "An app.".into(),
            safety: Safety::Think,
            if_delete: "The app is gone. Its data may stay behind.".into(),
            get_back: "Install it again.".into(),
            source: "known",
        }, false));
    }

    let bucket = bucket(path)?;
    let temporary = matches!(bucket, "Caches" | "Logs");
    let made = |title: String, what: String, source: &'static str| {
        let (safety, del, back) = if temporary {
            (Safety::Clear, "The app makes it again. It may open slowly once.", "Automatic.")
        } else {
            (Safety::Think, "The app may forget settings, logins or saved work.", "Only from a backup.")
        };
        (Info { title, what, safety, if_delete: del.into(), get_back: back.into(), source }, false)
    };

    if name.to_lowercase().starts_with("com.apple.") {
        let (mut i, b) = made("Part of macOS".into(), format!("Belongs to Apple ({name})."), "app");
        if !temporary {
            i.safety = Safety::Keep;
        }
        return Some((i, b));
    }
    if let Some(app) = owner(name, apps) {
        let thing = if temporary { "temporary files" } else { "data" };
        return Some(made(format!("{} {thing}", app.name), format!("Belongs to {}, which is installed.", app.name), "app"));
    }
    if temporary {
        return Some(made(format!("{name} {}", if bucket == "Logs" { "logs" } else { "cache" }), format!("Temporary files in {bucket}. No installed app matches them."), "guess"));
    }
    Some((Info {
        title: name.into(),
        what: "No installed app matches this. It may be a leftover, or belong to a command-line tool.".into(),
        safety: Safety::Unknown,
        if_delete: "Unknown. Check the contents first.".into(),
        get_back: "Only from a backup.".into(),
        source: "unknown",
    }, false))
}

/// The best answer for any folder, borrowing from the folder around it if needed.
pub fn explain(path: &str, home: &str, apps: &[App]) -> Info {
    // Folder rules are about macOS. On another drive we only say where it is.
    if let Some(rest) = path.strip_prefix("/Volumes/") {
        return Info {
            title: rest.rsplit('/').next().unwrap_or(rest).into(),
            what: "On an external drive.".into(),
            safety: Safety::Think,
            if_delete: "It's gone from the drive.".into(),
            get_back: "Only from a backup.".into(),
            source: "external",
        };
    }
    if let Some((i, _)) = direct(path, home, apps) {
        return i;
    }
    for parent in Path::new(path).ancestors().skip(1).filter_map(Path::to_str) {
        match direct(parent, home, apps) {
            Some((i, false)) => {
                return Info {
                    title: format!("Part of: {}", i.title),
                    what: format!("A piece of {}. {}", i.title, i.what),
                    source: "inside",
                    ..i
                };
            }
            Some((_, true)) => break,
            None => {}
        }
    }
    Info {
        title: "Unrecognised".into(),
        what: "Not recognised. Check the contents before touching it.".into(),
        safety: Safety::Unknown,
        if_delete: "Unknown.".into(),
        get_back: "Only from a backup.".into(),
        source: "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: &str = "/Users/me";

    #[test]
    fn known_folders_and_their_insides() {
        assert_eq!(explain("/Users/me/.ollama", HOME, &[]).safety, Safety::Redownload);
        let inside = explain("/Users/me/.ollama/models/blobs", HOME, &[]);
        assert_eq!((inside.source, inside.safety), ("inside", Safety::Redownload));
    }

    #[test]
    fn places_that_can_hold_your_work_are_never_safe() {
        for path in ["/Users/me/go", "/Users/me/go/src/mine", "/Users/me/Library/Developer/Xcode/Archives", "/Users/me/Documents/x"] {
            assert_eq!(explain(path, HOME, &[]).safety, Safety::Think, "{path}");
        }
        assert_eq!(explain("/Users/me/go/pkg/mod", HOME, &[]).safety, Safety::Redownload);
    }

    #[test]
    fn backups_and_libraries_are_never_safe() {
        for path in [
            "/Users/me/Library/Application Support/MobileSync/Backup",
            "/Users/me/Pictures/Photos Library.photoslibrary/originals",
            "/Users/me/.gradle",
            "/Users/me/Library/Developer/CoreSimulator",
        ] {
            assert_eq!(explain(path, HOME, &[]).safety, Safety::Think, "{path}");
        }
    }

    #[test]
    fn never_guesses_safe_for_strangers() {
        assert_eq!(explain("/Users/me/GHZXY", HOME, &[]).safety, Safety::Unknown);
        assert_eq!(explain("/System/Library/AssetsV2/x", HOME, &[]).safety, Safety::Keep);
        assert_eq!(explain("/Users/me/Library/Application Support/GHZXY", HOME, &[]).safety, Safety::Unknown);
    }

    #[test]
    fn app_insides_are_not_project_folders() {
        for path in ["/Users/me/.vscode/extensions/x/node_modules", "/Users/me/Library/Application Support/x/node_modules"] {
            assert!(!in_your_projects(path, HOME), "{path}");
        }
        assert!(in_your_projects("/Users/me/code/site/node_modules", HOME));
    }
}
