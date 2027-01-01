//! Frame rate, from the display hardware itself.
//!
//! Apple silicon's display controller counts every new picture it puts on a
//! screen. Reading that needs no permission and never touches the game, and it
//! matched test windows drawing at 30, 60, 75 and 120 exactly. It can't count
//! frames a game draws but never shows, so it stops at the screen's refresh rate.

use super::ffi::find;
use core_foundation::array::{CFArray, CFArrayRef};
use core_foundation::base::{CFRelease, CFType, CFTypeRef, TCFType};
use core_foundation::dictionary::{CFDictionaryCreateMutableCopy, CFDictionaryGetValue, CFDictionaryRef, CFDictionarySetValue, CFMutableDictionaryRef};
use core_foundation::string::{CFString, CFStringRef};
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::{null, null_mut};

type Text = unsafe extern "C" fn(CFDictionaryRef) -> CFStringRef;
type CopyAll = unsafe extern "C" fn(u64, u64) -> CFDictionaryRef;
type Subscribe = unsafe extern "C" fn(*const c_void, CFMutableDictionaryRef, *mut CFMutableDictionaryRef, u64, CFTypeRef) -> *const c_void;
type Sample = unsafe extern "C" fn(*const c_void, CFMutableDictionaryRef, CFTypeRef) -> CFDictionaryRef;
type Delta = unsafe extern "C" fn(CFDictionaryRef, CFDictionaryRef, CFTypeRef) -> CFDictionaryRef;
type Count = unsafe extern "C" fn(CFDictionaryRef, i32) -> i64;

pub struct Frames {
    subscription: *const c_void,
    channels: CFMutableDictionaryRef,
    last: CFDictionaryRef,
    group: Text,
    sample: Sample,
    delta: Delta,
    count: Count,
}

// SAFETY: only ever used from the one thread that owns the Meter at a time.
unsafe impl Send for Frames {}

macro_rules! function {
    ($name:literal as $kind:ty) => {
        std::mem::transmute::<*mut c_void, $kind>(find(c"/usr/lib/libIOReport.dylib", $name)?)
    };
}

/// Each channel in a report.
///
/// SAFETY: `report` must be a live IOReport dictionary.
unsafe fn channels(report: CFDictionaryRef) -> Option<CFArray<CFType>> {
    let key = CFString::from_static_string("IOReportChannels");
    let list = CFDictionaryGetValue(report, key.as_CFTypeRef());
    (!list.is_null()).then(|| CFArray::wrap_under_get_rule(list as CFArrayRef))
}

impl Frames {
    pub fn new() -> Option<Self> {
        // SAFETY: these functions have had these signatures since macOS 11, and every
        // owned object is released here or in Drop.
        unsafe {
            let copy_all = function!(c"IOReportCopyAllChannels" as CopyAll);
            let subgroup = function!(c"IOReportChannelGetSubGroup" as Text);
            let subscribe = function!(c"IOReportCreateSubscription" as Subscribe);
            let sample = function!(c"IOReportCreateSamples" as Sample);
            let all = copy_all(0, 0);
            if all.is_null() {
                return None;
            }
            // Only the "a new picture went up" counters, one set per display.
            let wanted: Vec<CFType> = channels(all)?
                .iter()
                .filter(|c| {
                    let name = subgroup(c.as_CFTypeRef() as _);
                    !name.is_null() && CFString::wrap_under_get_rule(name) == "swap"
                })
                .map(|c| (*c).clone())
                .collect();
            let only = CFDictionaryCreateMutableCopy(null(), 0, all);
            CFRelease(all as _);
            if wanted.is_empty() {
                CFRelease(only as _);
                return None;
            }
            let (key, wanted) = (CFString::from_static_string("IOReportChannels"), CFArray::from_CFTypes(&wanted));
            CFDictionarySetValue(only, key.as_CFTypeRef(), wanted.as_CFTypeRef());
            let mut channels = null_mut();
            let subscription = subscribe(null(), only, &mut channels, 0, null());
            CFRelease(only as _);
            if subscription.is_null() || channels.is_null() {
                return None;
            }
            Some(Frames {
                subscription,
                channels,
                last: sample(subscription, channels, null()),
                group: function!(c"IOReportChannelGetGroup" as Text),
                sample,
                delta: function!(c"IOReportCreateSamplesDelta" as Delta),
                count: function!(c"IOReportSimpleGetIntegerValue" as Count),
            })
        }
    }

    /// Pictures shown since the last call, for each display controller.
    pub fn since_last(&mut self) -> Option<HashMap<String, i64>> {
        // SAFETY: as above.
        unsafe {
            let now = (self.sample)(self.subscription, self.channels, null());
            if now.is_null() {
                return None;
            }
            let before = std::mem::replace(&mut self.last, now);
            if before.is_null() {
                return None;
            }
            let change = (self.delta)(before, now, null());
            CFRelease(before as _);
            if change.is_null() {
                return None;
            }
            let mut displays: HashMap<String, i64> = HashMap::new();
            for channel in channels(change)?.iter() {
                let channel = channel.as_CFTypeRef() as _;
                let name = CFString::wrap_under_get_rule((self.group)(channel)).to_string();
                *displays.entry(name).or_default() += (self.count)(channel, 0).max(0);
            }
            CFRelease(change as _);
            Some(displays)
        }
    }
}

impl Drop for Frames {
    fn drop(&mut self) {
        // SAFETY: each was created by us and is released once.
        unsafe {
            for owned in [self.last as CFTypeRef, self.channels as _, self.subscription] {
                if !owned.is_null() {
                    CFRelease(owned);
                }
            }
        }
    }
}
