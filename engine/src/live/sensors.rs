//! Temperature, fans, power draw and brightness.

use super::ffi;
use core_foundation::array::{CFArray, CFArrayRef};
use core_foundation::base::{CFRelease, CFType, CFTypeRef, TCFType};
use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
use core_foundation::number::CFNumber;
use core_foundation::string::{CFString, CFStringRef};
use std::collections::HashSet;
use std::ffi::c_void;
use std::ptr::null;
use std::sync::OnceLock;

extern "C" {
    fn IOHIDEventSystemClientCreate(allocator: *const c_void) -> CFTypeRef;
    fn IOHIDEventSystemClientSetMatching(client: CFTypeRef, matching: CFDictionaryRef);
    fn IOHIDEventSystemClientCopyServices(client: CFTypeRef) -> CFArrayRef;
    fn IOHIDServiceClientCopyProperty(service: CFTypeRef, key: CFStringRef) -> CFTypeRef;
    fn IOHIDServiceClientCopyEvent(service: CFTypeRef, kind: i64, options: i32, timestamp: i64) -> CFTypeRef;
    fn IOHIDEventGetFloatValue(event: CFTypeRef, field: i32) -> f64;
}

const TEMPERATURE: i64 = 15;

/// Temperature sensors inside an Apple silicon chip. Empty on Intel.
pub struct Sensors {
    client: CFTypeRef,
    chip: Vec<CFType>,
    battery: Option<CFType>,
}

// SAFETY: only ever used from the one thread that owns the Meter at a time.
unsafe impl Send for Sensors {}

impl Sensors {
    pub fn new() -> Self {
        // SAFETY: follows the create/get rules; the client is released in Drop.
        unsafe {
            let client = IOHIDEventSystemClientCreate(null());
            if client.is_null() {
                return Sensors { client, chip: Vec::new(), battery: None };
            }
            let matching = CFDictionary::from_CFType_pairs(&[
                (CFString::new("PrimaryUsagePage"), CFNumber::from(0xff00)),
                (CFString::new("PrimaryUsage"), CFNumber::from(5)),
            ]);
            IOHIDEventSystemClientSetMatching(client, matching.as_concrete_TypeRef());
            let services = IOHIDEventSystemClientCopyServices(client);
            let (mut chip, mut battery) = (Vec::new(), None);
            // Every sensor is listed several times. Once is enough, and costs a third.
            let mut seen = HashSet::new();
            if !services.is_null() {
                let product = CFString::new("Product");
                for service in CFArray::<CFType>::wrap_under_create_rule(services).iter() {
                    let name = IOHIDServiceClientCopyProperty(service.as_CFTypeRef(), product.as_concrete_TypeRef());
                    if name.is_null() {
                        continue;
                    }
                    let name = CFType::wrap_under_create_rule(name).downcast::<CFString>().map(|s| s.to_string()).unwrap_or_default();
                    if !seen.insert(name.clone()) {
                        continue;
                    }
                    if name == "gas gauge battery" {
                        battery = Some((*service).clone());
                    }
                    // "tdie" is on the chip itself. The M1 family names its cores instead.
                    if name.contains("tdie") || name.contains("ACC MTR Temp") || name.starts_with("GPU MTR Temp") {
                        chip.push((*service).clone());
                    }
                }
            }
            Sensors { client, chip, battery }
        }
    }

    fn degrees(service: &CFType) -> Option<f32> {
        // SAFETY: the service is alive, and the event is released here.
        unsafe {
            let event = IOHIDServiceClientCopyEvent(service.as_CFTypeRef(), TEMPERATURE, 0, 0);
            if event.is_null() {
                return None;
            }
            let degrees = IOHIDEventGetFloatValue(event, (TEMPERATURE as i32) << 16) as f32;
            CFRelease(event);
            // Sensors that are asleep give nonsense.
            (1.0..130.0).contains(&degrees).then_some(degrees)
        }
    }

    /// The hottest part of the chip.
    pub fn hottest(&self) -> Option<f32> {
        self.chip.iter().filter_map(Self::degrees).reduce(f32::max)
    }

    pub fn battery(&self) -> Option<f32> {
        self.battery.as_ref().and_then(Self::degrees)
    }
}

impl Drop for Sensors {
    fn drop(&mut self) {
        self.chip.clear();
        self.battery = None;
        if !self.client.is_null() {
            // SAFETY: created by us, released once.
            unsafe { CFRelease(self.client) }
        }
    }
}

/// The chip that runs fans and power. Read only: nothing here can set a value.
pub struct Smc(u32);

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct KeyInfo {
    size: u32,
    kind: u32,
    attributes: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Message {
    key: u32,
    version: [u8; 6],
    limits: [u32; 4],
    info: KeyInfo,
    result: u8,
    status: u8,
    command: u8,
    data: u32,
    bytes: [u8; 32],
}

const READ_VALUE: u8 = 5;
const READ_INFO: u8 = 9;

impl Smc {
    pub fn open() -> Option<Self> {
        extern "C" {
            static mach_task_self_: u32;
        }
        let mut connection = 0;
        // SAFETY: plain IOKit calls; the connection is closed in Drop.
        unsafe {
            let service = ffi::IOServiceGetMatchingService(0, ffi::IOServiceMatching(c"AppleSMC".as_ptr()));
            if service == 0 {
                return None;
            }
            let result = ffi::IOServiceOpen(service, mach_task_self_, 0, &mut connection);
            ffi::IOObjectRelease(service);
            (result == 0).then_some(Smc(connection))
        }
    }

    fn send(&self, message: Message) -> Option<Message> {
        let mut reply = Message::default();
        let mut size = std::mem::size_of::<Message>();
        // SAFETY: both structs are the size the driver expects.
        let result = unsafe {
            ffi::IOConnectCallStructMethod(self.0, 2, &message as *const _ as _, size, &mut reply as *mut _ as _, &mut size)
        };
        (result == 0 && reply.result == 0).then_some(reply)
    }

    fn read(&self, key: &[u8; 4]) -> Option<f32> {
        let key = u32::from_be_bytes(*key);
        let info = self.send(Message { key, command: READ_INFO, ..Default::default() })?.info;
        let b = self.send(Message { key, info, command: READ_VALUE, ..Default::default() })?.bytes;
        match &info.kind.to_be_bytes() {
            b"flt " => Some(f32::from_le_bytes([b[0], b[1], b[2], b[3]])),
            b"sp78" => Some(f32::from(i16::from_be_bytes([b[0], b[1]])) / 256.0),
            b"fpe2" => Some(f32::from(u16::from_be_bytes([b[0], b[1]])) / 4.0),
            b"ui8 " => Some(f32::from(b[0])),
            _ => None,
        }
    }

    pub fn fans(&self) -> Vec<u32> {
        let count = self.read(b"FNum").unwrap_or(0.0) as u8;
        (0..count.min(8)).filter_map(|i| self.read(&[b'F', b'0' + i, b'A', b'c'])).map(|speed| speed.max(0.0) as u32).collect()
    }

    pub fn system_watts(&self) -> Option<f32> {
        self.read(b"PSTR").filter(|w| (0.1..1000.0).contains(w))
    }

    pub fn intel_temperature(&self) -> Option<f32> {
        [b"TC0P", b"TC0E", b"TC0D", b"TCXC"].iter().find_map(|key| self.read(key)).filter(|t| (1.0..130.0).contains(t))
    }
}

impl Drop for Smc {
    fn drop(&mut self) {
        // SAFETY: opened by us, closed once.
        unsafe { ffi::IOServiceClose(self.0) };
    }
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGGetOnlineDisplayList(max: u32, displays: *mut u32, count: *mut u32) -> i32;
    fn CGDisplayIsBuiltin(display: u32) -> u32;
}

/// The built-in display's brightness, 0 to 100.
pub fn brightness() -> Option<f32> {
    type Get = unsafe extern "C" fn(u32, *mut f32) -> i32;
    static GET: OnceLock<Option<Get>> = OnceLock::new();
    let get = (*GET.get_or_init(|| {
        let found = ffi::find(c"/System/Library/PrivateFrameworks/DisplayServices.framework/DisplayServices", c"DisplayServicesGetBrightness")?;
        // SAFETY: the symbol has had this signature since macOS 10.15.
        Some(unsafe { std::mem::transmute::<*mut c_void, Get>(found) })
    }))?;
    let (mut displays, mut count) = ([0u32; 8], 0);
    // SAFETY: fills at most eight entries.
    unsafe {
        CGGetOnlineDisplayList(8, displays.as_mut_ptr(), &mut count);
        let display = *displays[..count.min(8) as usize].iter().find(|d| CGDisplayIsBuiltin(**d) != 0)?;
        let mut level = 0.0;
        (get(display, &mut level) == 0).then_some(level * 100.0)
    }
}
