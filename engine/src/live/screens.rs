//! The screens that are on, and which display controller feeds each one.

use super::ffi::find;
use core_foundation::base::{CFType, TCFType};
use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
use core_foundation::string::CFString;
use serde::Serialize;
use std::ffi::c_void;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Screen {
    pub id: u32,
    pub name: String,
    pub built_in: bool,
    /// In real pixels.
    pub width: usize,
    pub height: usize,
    /// The most pictures it can show each second.
    pub refresh: u32,
    /// What the frame counters call it.
    #[serde(skip)]
    pub controller: String,
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGGetActiveDisplayList(max: u32, displays: *mut u32, count: *mut u32) -> i32;
    fn CGDisplayIsBuiltin(display: u32) -> u32;
    fn CGDisplayCopyDisplayMode(display: u32) -> *const c_void;
    fn CGDisplayModeGetRefreshRate(mode: *const c_void) -> f64;
    fn CGDisplayModeGetPixelWidth(mode: *const c_void) -> usize;
    fn CGDisplayModeGetPixelHeight(mode: *const c_void) -> usize;
    fn CGDisplayModeRelease(mode: *const c_void);
}

pub fn ids() -> Vec<u32> {
    let (mut ids, mut count) = ([0u32; 8], 0);
    // SAFETY: fills at most the eight entries it's given.
    unsafe { CGGetActiveDisplayList(8, ids.as_mut_ptr(), &mut count) };
    ids[..count.min(8) as usize].to_vec()
}

pub fn screens() -> Vec<Screen> {
    ids().into_iter().map(look).collect()
}

fn look(id: u32) -> Screen {
    // SAFETY: plain questions about a display; the mode is released after use.
    let (built_in, width, height, refresh) = unsafe {
        let built_in = CGDisplayIsBuiltin(id) != 0;
        let mode = CGDisplayCopyDisplayMode(id);
        if mode.is_null() {
            (built_in, 0, 0, 0)
        } else {
            let found = (built_in, CGDisplayModeGetPixelWidth(mode), CGDisplayModeGetPixelHeight(mode), CGDisplayModeGetRefreshRate(mode).round() as u32);
            CGDisplayModeRelease(mode);
            found
        }
    };
    let (model, location) = describe(id).unwrap_or_default();
    let name = match (built_in, model.is_empty()) {
        (true, _) => "Built-in display".to_string(),
        (false, true) => format!("Display {id}"),
        (false, false) => model,
    };
    Screen { id, name, built_in, width, height, refresh, controller: controller(&location) }
}

/// Its model name, and where it hangs in the hardware tree.
fn describe(id: u32) -> Option<(String, String)> {
    type Describe = unsafe extern "C" fn(u32) -> CFDictionaryRef;
    // SAFETY: the function has had this shape since macOS 10.13, and returns an owned dictionary.
    let info: CFDictionary<CFString, CFType> = unsafe {
        let ask: Describe = std::mem::transmute(find(c"/System/Library/Frameworks/CoreDisplay.framework/CoreDisplay", c"CoreDisplay_DisplayCreateInfoDictionary")?);
        let found = ask(id);
        if found.is_null() {
            return None;
        }
        CFDictionary::wrap_under_create_rule(found)
    };
    let text = |v: &CFType| v.downcast::<CFString>().map(|s| s.to_string());
    let location = info.find(CFString::from_static_string("IODisplayLocation")).and_then(|v| text(&v)).unwrap_or_default();
    // The name comes once per language.
    let name = info.find(CFString::from_static_string("DisplayProductName")).and_then(|v| {
        let names = v.downcast::<CFDictionary>()?;
        let (_, values) = names.get_keys_and_values();
        // SAFETY: the dictionary is alive, and so are its values.
        values.first().and_then(|v| text(unsafe { &CFType::wrap_under_get_rule(*v) }))
    });
    Some((name.unwrap_or_default(), location))
}

/// ".../dispext0@A0000000/..." is the controller the counters call "DCPEXT0".
fn controller(location: &str) -> String {
    let part = location.split('/').find_map(|p| p.strip_prefix("disp"));
    match part.and_then(|p| p.split('@').next()) {
        Some(rest) if rest.starts_with("ext") => format!("DCP{}", rest.to_uppercase()),
        Some(_) => "DCP".to_string(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_screen_finds_its_counter() {
        assert_eq!(controller("IOService:/AppleARMPE/arm-io@10F00000/IO/disp0@0/Shim"), "DCP");
        assert_eq!(controller("IOService:/AppleARMPE/arm-io@10F00000/IO/dispext1@A0000000/Shim"), "DCPEXT1");
        assert_eq!(controller("IOService:/AppleACPIPlatformExpert/PCI0@0/IGPU@2"), "");
    }
}
