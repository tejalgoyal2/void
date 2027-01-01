//! How the Mac is doing right now. Nothing here runs by itself: every number is
//! read when `Meter::read` is called, and not otherwise.

mod frames;
mod power;
mod procs;
mod screens;
mod sensors;
mod system;

pub use power::{health, Battery, Health};
pub use procs::Busy;
pub use screens::{screens, Screen};

use serde::Serialize;
use std::collections::BTreeMap;
use std::time::Instant;

/// One look at the Mac. `None` means this Mac doesn't report it.
#[derive(Clone, Default, Serialize)]
pub struct Reading {
    /// Frames that really reached each screen in the last second, by screen id.
    pub fps: BTreeMap<u32, f32>,
    /// How busy the processor is, 0 to 100 across all cores.
    pub cpu: f32,
    pub gpu: Option<f32>,
    pub gpu_memory: Option<u64>,
    pub memory_used: u64,
    pub memory_total: u64,
    pub swap: u64,
    /// 1 fine, 2 tight, 4 out of room.
    pub pressure: u32,
    /// Hottest part of the chip, in °C.
    pub temperature: Option<f32>,
    /// Turns per minute, one per fan.
    pub fans: Vec<u32>,
    /// What the whole Mac is drawing, in watts.
    pub watts: Option<f32>,
    pub battery: Option<Battery>,
    /// Built-in display, 0 to 100.
    pub brightness: Option<f32>,
    /// Bytes per second.
    pub down: u64,
    pub up: u64,
}

/// Keeps the previous counters, so each reading covers the time since the last.
pub struct Meter {
    at: Instant,
    frames: Option<frames::Frames>,
    screens: Vec<Screen>,
    sensors: sensors::Sensors,
    smc: Option<sensors::Smc>,
    cpu: system::CpuTicks,
    network: (u64, u64),
    procs: procs::Procs,
}

impl Meter {
    pub fn new() -> Self {
        Meter {
            at: Instant::now(),
            frames: frames::Frames::new(),
            screens: screens(),
            sensors: sensors::Sensors::new(),
            smc: sensors::Smc::open(),
            cpu: system::cpu_ticks(),
            network: system::network(),
            procs: procs::Procs::default(),
        }
    }

    pub fn read(&mut self) -> Reading {
        let seconds = self.at.elapsed().as_secs_f32().max(0.05);
        self.at = Instant::now();

        let ticks = system::cpu_ticks();
        let cpu = ticks.busy_since(&self.cpu);
        self.cpu = ticks;

        let network = system::network();
        let rate = |now: u64, before: u64| (now.saturating_sub(before) as f32 / seconds) as u64;
        let (down, up) = (rate(network.0, self.network.0), rate(network.1, self.network.1));
        self.network = network;

        if !self.screens.iter().map(|s| s.id).eq(screens::ids()) {
            self.screens = screens();
        }
        let shown = self.frames.as_mut().and_then(|f| f.since_last()).unwrap_or_default();
        let fps = self.screens.iter().filter_map(|s| Some((s.id, *shown.get(&s.controller)? as f32 / seconds))).collect();

        let (gpu, gpu_memory) = system::gpu();
        let memory = system::memory();
        let (mut battery, telemetry) = power::battery();
        if let Some(b) = &mut battery {
            b.temperature = b.temperature.or_else(|| self.sensors.battery());
        }
        let smc = self.smc.as_ref();
        Reading {
            fps,
            cpu,
            gpu,
            gpu_memory,
            memory_used: memory.used,
            memory_total: memory.total,
            swap: memory.swap,
            pressure: memory.pressure,
            temperature: self.sensors.hottest().or_else(|| smc.and_then(|s| s.intel_temperature())),
            fans: smc.map(|s| s.fans()).unwrap_or_default(),
            watts: smc.and_then(|s| s.system_watts()).or(telemetry),
            battery,
            brightness: sensors::brightness(),
            down,
            up,
        }
    }

    /// The screens that are on.
    pub fn screens(&self) -> &[Screen] {
        &self.screens
    }

    /// How long each part takes to read, for keeping this light.
    pub fn cost(&mut self) -> Vec<(&'static str, std::time::Duration)> {
        fn time<T>(name: &'static str, work: impl FnOnce() -> T) -> (&'static str, std::time::Duration) {
            let t = Instant::now();
            std::hint::black_box(work());
            (name, t.elapsed())
        }
        vec![
            time("frames", || self.frames.as_mut().map(|f| f.since_last())),
            time("cpu", system::cpu_ticks),
            time("screens", screens::ids),
            time("gpu", system::gpu),
            time("memory", system::memory),
            time("network", system::network),
            time("temperature", || self.sensors.hottest()),
            time("battery", power::battery),
            time("fans", || self.smc.as_ref().map(|s| s.fans())),
            time("watts", || self.smc.as_ref().map(|s| s.system_watts())),
            time("brightness", sensors::brightness),
        ]
    }

    /// The apps using the most processor since the last call.
    pub fn busiest(&mut self) -> Vec<Busy> {
        self.procs.busiest()
    }
}

impl Default for Meter {
    fn default() -> Self {
        Self::new()
    }
}

/// A property of the first hardware service of this class, as plain data.
fn registry(class: &str, key: Option<&str>) -> Option<plist::Value> {
    use core_foundation::base::{kCFAllocatorDefault, CFType, TCFType};
    use core_foundation::propertylist::{create_data, kCFPropertyListBinaryFormat_v1_0};
    use core_foundation::string::CFString;
    let class = std::ffi::CString::new(class).ok()?;
    // SAFETY: IOKit returns owned objects (or null), each released exactly once.
    unsafe {
        let service = ffi::IOServiceGetMatchingService(0, ffi::IOServiceMatching(class.as_ptr()));
        if service == 0 {
            return None;
        }
        let found = match key {
            Some(key) => ffi::IORegistryEntryCreateCFProperty(service, CFString::new(key).as_concrete_TypeRef(), kCFAllocatorDefault, 0),
            None => {
                let mut all = std::ptr::null_mut();
                ffi::IORegistryEntryCreateCFProperties(service, &mut all, kCFAllocatorDefault, 0);
                all as _
            }
        };
        ffi::IOObjectRelease(service);
        if found.is_null() {
            return None;
        }
        let found = CFType::wrap_under_create_rule(found);
        let bytes = create_data(found.as_CFTypeRef(), kCFPropertyListBinaryFormat_v1_0).ok()?;
        plist::Value::from_reader(std::io::Cursor::new(bytes.bytes())).ok()
    }
}

mod ffi {
    use core_foundation::base::{CFAllocatorRef, CFTypeRef};
    use core_foundation::dictionary::CFMutableDictionaryRef;
    use core_foundation::string::CFStringRef;
    use std::ffi::{c_char, c_void};

    #[link(name = "IOKit", kind = "framework")]
    extern "C" {
        pub fn IOServiceMatching(name: *const c_char) -> CFMutableDictionaryRef;
        pub fn IOServiceGetMatchingService(port: u32, matching: CFMutableDictionaryRef) -> u32;
        pub fn IOObjectRelease(object: u32) -> i32;
        pub fn IORegistryEntryCreateCFProperty(entry: u32, key: CFStringRef, allocator: CFAllocatorRef, options: u32) -> CFTypeRef;
        pub fn IORegistryEntryCreateCFProperties(entry: u32, out: *mut CFMutableDictionaryRef, allocator: CFAllocatorRef, options: u32) -> i32;
        pub fn IOServiceOpen(service: u32, task: u32, kind: u32, connection: *mut u32) -> i32;
        pub fn IOServiceClose(connection: u32) -> i32;
        pub fn IOConnectCallStructMethod(connection: u32, selector: u32, input: *const c_void, input_size: usize, output: *mut c_void, output_size: *mut usize) -> i32;
    }

    /// A function from a system library that may not exist on every Mac.
    pub fn find(library: &std::ffi::CStr, name: &std::ffi::CStr) -> Option<*mut c_void> {
        // SAFETY: both names are NUL-terminated; a missing one gives null.
        unsafe {
            let handle = libc::dlopen(library.as_ptr(), libc::RTLD_LAZY);
            let found = if handle.is_null() { handle } else { libc::dlsym(handle, name.as_ptr()) };
            (!found.is_null()).then_some(found)
        }
    }
}
