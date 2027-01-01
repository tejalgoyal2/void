//! Terminal version, handy for checking the numbers. `cargo run --release -p engine --bin scan`

use engine::{scan, Library};

fn gb(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / 1e9)
}

fn main() {
    let home = std::env::var("HOME").expect("no HOME");
    let progress = scan::Progress::default();
    let start = std::time::Instant::now();
    let root = scan::scan_at(std::path::Path::new(scan::DATA), &progress);
    let mut lib = Library::mac(&home, root);
    lib.locked = progress.locked.load(std::sync::atomic::Ordering::Relaxed);
    let s = lib.summary();
    println!("{} files in {:.1}s, {} folders locked, full disk access: {}", s.files, start.elapsed().as_secs_f32(), s.locked, s.full_disk_access);
    let unseen = (s.total - s.free).saturating_sub(s.measured + s.system);
    println!("disk {}  free {}  measured {}  macOS {}  couldn't see {}", gb(s.total), gb(s.free), gb(s.measured), gb(s.system), gb(unseen));
    // `--unknown` lists big folders we still can't explain: the to-do list for know.rs.
    if std::env::args().any(|a| a == "--unknown") {
        for at in ["", home.as_str(), &format!("{home}/Library"), &format!("{home}/Library/Application Support"), &format!("{home}/Library/Caches"), &format!("{home}/Library/Containers"), "/Library/Application Support"] {
            for i in lib.folder(at).map(|f| f.items).unwrap_or_default() {
                if i.is_dir && i.size > 30_000_000 && i.safety == engine::know::Safety::Unknown {
                    println!("  {:>9}  {}", gb(i.size), i.path.replace(&home, "~"));
                }
            }
        }
        return;
    }
    let t = std::time::Instant::now();
    let apps = lib.installed();
    println!("\nAPPS ({:?})", t.elapsed());
    let show_app = std::env::args().skip_while(|a| a != "--app").nth(1);
    for a in apps.iter().filter(|a| show_app.as_ref().is_none_or(|n| a.name.contains(n.as_str()))).take(25) {
        println!("  {:>9}  {} ({} places, opened {:?})", gb(a.size), a.name, a.pieces.len(), a.opened);
        for p in a.pieces.iter().filter(|_| show_app.is_some()) {
            println!("      {:>9} {:?} {}{} {}", gb(p.size), p.kind, p.path.replace(&home, "~"), if p.admin { " [password]" } else { "" }, p.note);
        }
    }
    let t = std::time::Instant::now();
    let left = lib.leftovers();
    println!("\nLEFT BEHIND ({:?})", t.elapsed());
    for l in left.iter().take(30) {
        println!("  {:>9}  {} ({}, {} places)", gb(l.size), l.name, l.id, l.pieces.len());
    }
    println!("\nSPACE");
    for s in lib.slices(&apps) {
        println!("  {:>9}  {}", gb(s.size), s.id);
    }
    println!("\nYOU COULD GET BACK");
    for t in lib.tips(&apps, &left) {
        println!("  {:>9}  {} ({} picked)", gb(t.size), t.id, gb(t.picked));
        for i in t.items.iter().take(6) {
            println!("      {} {:>9}  {} | {}", if i.picked { "x" } else { " " }, gb(i.size), i.name, i.path.replace(&home, "~"));
        }
    }
}
