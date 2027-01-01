//! Which apps are keeping the Mac busy.

use serde::Serialize;
use std::collections::HashMap;
use std::time::Instant;

#[derive(Clone, Serialize)]
pub struct Busy {
    pub name: String,
    /// Share of the whole processor, 0 to 100.
    pub cpu: f32,
    pub memory: u64,
}

pub struct Procs {
    at: Instant,
    /// Nanoseconds of work so far, by process.
    worked: HashMap<i32, u64>,
    names: HashMap<i32, String>,
    nanos_per_tick: f64,
    cores: f32,
}

impl Default for Procs {
    fn default() -> Self {
        extern "C" {
            fn mach_timebase_info(out: *mut [u32; 2]) -> i32;
        }
        let mut base = [1u32; 2];
        // SAFETY: fills in two numbers.
        unsafe { mach_timebase_info(&mut base) };
        Procs {
            at: Instant::now(),
            worked: HashMap::new(),
            names: HashMap::new(),
            nanos_per_tick: f64::from(base[0]) / f64::from(base[1]),
            cores: std::thread::available_parallelism().map_or(1, |n| n.get()) as f32,
        }
    }
}

/// "/Applications/X.app/Contents/Frameworks/Y.app/..." is part of X.
fn app_name(path: &str) -> String {
    let app = path.split('/').find_map(|part| part.strip_suffix(".app"));
    app.or_else(|| path.rsplit('/').next()).unwrap_or_default().to_string()
}

impl Procs {
    pub fn busiest(&mut self) -> Vec<Busy> {
        let mut pids = vec![0i32; 4096];
        // SAFETY: the kernel writes at most the size we pass.
        let n = unsafe { libc::proc_listallpids(pids.as_mut_ptr() as _, (pids.len() * 4) as i32) };
        pids.truncate(n.max(0) as usize);

        let nanos = self.at.elapsed().as_nanos() as f32;
        self.at = Instant::now();
        let first = self.worked.is_empty();
        let mut worked = HashMap::with_capacity(pids.len());
        let mut apps: HashMap<String, Busy> = HashMap::new();
        for pid in pids {
            // SAFETY: fills in one struct. Fails for other people's processes.
            let usage = unsafe {
                let mut usage: libc::rusage_info_v4 = std::mem::zeroed();
                if libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V4, &mut usage as *mut _ as _) != 0 {
                    continue;
                }
                usage
            };
            let total = ((usage.ri_user_time + usage.ri_system_time) as f64 * self.nanos_per_tick) as u64;
            let before = self.worked.get(&pid).copied();
            worked.insert(pid, total);
            let name = self.names.entry(pid).or_insert_with(|| {
                let mut path = [0u8; 4096];
                // SAFETY: writes at most the buffer's length.
                let n = unsafe { libc::proc_pidpath(pid, path.as_mut_ptr() as _, path.len() as u32) };
                app_name(&String::from_utf8_lossy(&path[..n.max(0) as usize]))
            });
            let app = apps.entry(name.clone()).or_insert_with(|| Busy { name: name.clone(), cpu: 0.0, memory: 0 });
            let did = if first { 0 } else { total.saturating_sub(before.unwrap_or(total)) };
            app.cpu += 100.0 * did as f32 / nanos / self.cores;
            app.memory += usage.ri_phys_footprint;
        }
        self.names.retain(|pid, _| worked.contains_key(pid));
        self.worked = worked;
        let mut apps: Vec<Busy> = apps.into_values().filter(|a| !a.name.is_empty()).collect();
        // Busy first; when nothing is, whoever holds the most memory.
        apps.sort_by(|a, b| (b.cpu.round(), b.memory).partial_cmp(&(a.cpu.round(), a.memory)).unwrap_or(std::cmp::Ordering::Equal));
        apps.truncate(6);
        apps
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn helpers_count_towards_their_app() {
        let name = super::app_name("/Applications/Brave Browser.app/Contents/Frameworks/X.framework/Helpers/Brave Helper.app/Contents/MacOS/Brave Helper");
        assert_eq!(name, "Brave Browser");
        assert_eq!(super::app_name("/usr/bin/ssh"), "ssh");
    }
}
