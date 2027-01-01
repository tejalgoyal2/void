//! Processor, graphics, memory and network.

use super::registry;
use std::ffi::c_void;

extern "C" {
    fn mach_host_self() -> u32;
    fn host_statistics64(host: u32, flavor: i32, out: *mut i32, count: *mut u32) -> i32;
}

const HOST_CPU_LOAD_INFO: i32 = 3;
const HOST_VM_INFO64: i32 = 4;

pub struct CpuTicks {
    busy: u64,
    all: u64,
}

pub fn cpu_ticks() -> CpuTicks {
    // user, system, idle, nice
    let mut t = [0u32; 4];
    let mut count = 4;
    // SAFETY: the kernel fills at most `count` values.
    unsafe { host_statistics64(mach_host_self(), HOST_CPU_LOAD_INFO, t.as_mut_ptr() as _, &mut count) };
    let t = t.map(u64::from);
    CpuTicks { busy: t[0] + t[1] + t[3], all: t.iter().sum() }
}

impl CpuTicks {
    pub fn busy_since(&self, before: &CpuTicks) -> f32 {
        let all = self.all.saturating_sub(before.all);
        if all == 0 {
            return 0.0;
        }
        (100.0 * self.busy.saturating_sub(before.busy) as f32 / all as f32).clamp(0.0, 100.0)
    }
}

/// How busy the graphics are, and how much memory they're using right now.
/// On Apple silicon that memory is part of the Mac's ordinary memory.
pub fn gpu() -> (Option<f32>, Option<u64>) {
    let stats = registry("IOAccelerator", Some("PerformanceStatistics"));
    let Some(d) = stats.as_ref().and_then(|s| s.as_dictionary()) else { return (None, None) };
    let number = |key| d.get(key).and_then(|v: &plist::Value| v.as_unsigned_integer());
    let busy = number("Device Utilization %").or_else(|| number("GPU Activity(%)"));
    let memory = number("In use system memory").or_else(|| number("vramUsedBytes")).or_else(|| number("inUseVidMemoryBytes"));
    (busy.map(|v| (v as f32).min(100.0)), memory)
}

pub struct Memory {
    pub used: u64,
    pub total: u64,
    pub swap: u64,
    pub pressure: u32,
}

fn sysctl<T: Copy + Default>(name: &std::ffi::CStr) -> T {
    let mut value = T::default();
    let mut size = std::mem::size_of::<T>();
    // SAFETY: the kernel writes at most `size` bytes into `value`.
    unsafe { libc::sysctlbyname(name.as_ptr(), &mut value as *mut T as *mut c_void, &mut size, std::ptr::null_mut(), 0) };
    value
}

/// What Activity Monitor calls "Memory Used": apps, macOS itself and compressed.
pub fn memory() -> Memory {
    // SAFETY: plain numbers, filled in by the kernel up to `count`.
    let vm = unsafe {
        let mut vm: libc::vm_statistics64 = std::mem::zeroed();
        let mut count = (std::mem::size_of::<libc::vm_statistics64>() / 4) as u32;
        host_statistics64(mach_host_self(), HOST_VM_INFO64, &mut vm as *mut _ as _, &mut count);
        vm
    };
    let apps = u64::from(vm.internal_page_count).saturating_sub(u64::from(vm.purgeable_count));
    let pages = apps + u64::from(vm.wire_count) + u64::from(vm.compressor_page_count);
    // total, available, used, page size and a flag.
    let swap: [u64; 4] = sysctl(c"vm.swapusage");
    Memory {
        used: pages * sysctl::<u64>(c"hw.pagesize").max(4096),
        total: sysctl(c"hw.memsize"),
        swap: swap[2],
        pressure: sysctl(c"kern.memorystatus_vm_pressure_level"),
    }
}

/// Bytes received and sent over Wi-Fi and cable since the Mac started.
pub fn network() -> (u64, u64) {
    let mut mib = [libc::CTL_NET, libc::PF_ROUTE, 0, 0, libc::NET_RT_IFLIST2, 0];
    let mut size = 0;
    // SAFETY: first asks for the size, then reads that much into our buffer.
    let buffer = unsafe {
        if libc::sysctl(mib.as_mut_ptr(), 6, std::ptr::null_mut(), &mut size, std::ptr::null_mut(), 0) != 0 {
            return (0, 0);
        }
        let mut buffer = vec![0u8; size];
        if libc::sysctl(mib.as_mut_ptr(), 6, buffer.as_mut_ptr() as _, &mut size, std::ptr::null_mut(), 0) != 0 {
            return (0, 0);
        }
        buffer.truncate(size);
        buffer
    };
    let (mut at, mut down, mut up) = (0, 0, 0);
    while at + 4 <= buffer.len() {
        let length = u16::from_ne_bytes([buffer[at], buffer[at + 1]]) as usize;
        if length == 0 {
            break;
        }
        if i32::from(buffer[at + 3]) == libc::RTM_IFINFO2 && at + std::mem::size_of::<libc::if_msghdr2>() <= buffer.len() {
            // SAFETY: the kernel put a whole if_msghdr2 here, and we checked it fits.
            let m: libc::if_msghdr2 = unsafe { std::ptr::read_unaligned(buffer[at..].as_ptr() as _) };
            let data = m.ifm_data;
            // 6 is Ethernet, which Wi-Fi counts as too. Leaves out loopback and VPN doubles.
            if data.ifi_type == 6 {
                down += data.ifi_ibytes;
                up += data.ifi_obytes;
            }
        }
        at += length;
    }
    (down, up)
}
