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
    println!("\nBY APP");
    for g in lib.groups().iter().take(12) {
        println!("  {:>9}  {} ({} places)", gb(g.size), g.name, g.parts.len());
    }
    println!("\nYOUR FILES");
    let files = lib.files("all", false, false);
    let mut kinds: Vec<_> = files.totals.iter().filter(|k| *k.0 != "all").collect();
    kinds.sort_by(|a, b| b.1.cmp(a.1));
    for (kind, size) in kinds {
        println!("  {:>9}  {kind}", gb(*size));
    }
    println!("\nEASY WINS");
    for i in lib.easy_wins().iter().take(14) {
        println!("  {:>9}  {:?}  {}  {}", gb(i.size), i.safety, i.title, i.path.replace(&home, "~"));
    }
}
