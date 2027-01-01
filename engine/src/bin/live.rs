//! Prints what the Live page would show: cargo run --release -p engine --bin live
fn main() {
    let started = std::time::Instant::now();
    let mut meter = engine::live::Meter::new();
    meter.busiest();
    println!("ready in {:?}\n{:?}", started.elapsed(), meter.screens());
    for _ in 0..4 {
        std::thread::sleep(std::time::Duration::from_secs(1));
        let t = std::time::Instant::now();
        let reading = meter.read();
        let (a, busy) = (t.elapsed(), meter.busiest());
        println!("{}", serde_json::to_string(&reading).unwrap());
        println!("  {} | read {a:?}, apps {:?}", serde_json::to_string(&busy).unwrap(), t.elapsed() - a);
    }
    println!("{:?}", meter.cost());
    println!("{}", serde_json::to_string(&engine::live::health()).unwrap());
}
