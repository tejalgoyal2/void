//! The battery: how full, how fast, how worn.

use super::registry;
use serde::Serialize;

#[derive(Clone, Serialize)]
pub struct Battery {
    pub percent: u8,
    pub plugged: bool,
    pub charging: bool,
    /// Into the battery when positive, out of it when negative.
    pub watts: f32,
    /// What the charger can give, if one is plugged in.
    pub charger: Option<u32>,
    /// Until full, or until empty.
    pub minutes: Option<u32>,
    pub temperature: Option<f32>,
}

/// Things that change over months, so they're read once.
#[derive(Serialize)]
pub struct Health {
    /// How much of its original capacity is left, as System Settings says it.
    pub percent: Option<u8>,
    pub cycles: Option<u32>,
    /// What it holds now and held when new, in mAh.
    pub holds: Option<u32>,
    pub held: Option<u32>,
}

type Fields = plist::Dictionary;

fn number(d: &Fields, key: &str) -> Option<i64> {
    let v = d.get(key)?;
    // Negative numbers can arrive as huge positive ones.
    v.as_signed_integer().or_else(|| v.as_unsigned_integer().map(|n| n as i64))
}

/// The battery, and the whole Mac's power draw if it's reported here.
pub fn battery() -> (Option<Battery>, Option<f32>) {
    let Some(all) = registry("AppleSmartBattery", None) else { return (None, None) };
    let Some(d) = all.as_dictionary() else { return (None, None) };
    let yes = |key| d.get(key).and_then(|v| v.as_boolean()).unwrap_or(false);
    let load = d.get("PowerTelemetryData").and_then(|v| number(v.as_dictionary()?, "SystemLoad")).filter(|w| *w > 0);
    let plugged = yes("ExternalConnected");
    let charging = yes("IsCharging");
    let current = number(d, "InstantAmperage").or_else(|| number(d, "Amperage")).unwrap_or(0) as f32;
    let volts = number(d, "Voltage").unwrap_or(0) as f32 / 1000.0;
    let (now, full) = (number(d, "CurrentCapacity").unwrap_or(0), number(d, "MaxCapacity").unwrap_or(100).max(1));
    let battery = Battery {
        percent: (100 * now / full).clamp(0, 100) as u8,
        plugged,
        charging,
        watts: current / 1000.0 * volts,
        charger: d
            .get("AdapterDetails")
            .filter(|_| plugged)
            .and_then(|v| number(v.as_dictionary()?, "Watts"))
            .map(|w| w as u32),
        minutes: number(d, if charging { "AvgTimeToFull" } else { "AvgTimeToEmpty" })
            .filter(|m| (1..65535).contains(m) && (charging || !plugged))
            .map(|m| m as u32),
        temperature: number(d, "Temperature").filter(|t| *t > 0).map(|t| t as f32 / 100.0),
    };
    (Some(battery), load.map(|w| w as f32 / 1000.0))
}

pub fn health() -> Option<Health> {
    let all = registry("AppleSmartBattery", None)?;
    let d = all.as_dictionary()?;
    // macOS works this out its own way, so ask it instead of guessing.
    let report = std::process::Command::new("/usr/sbin/system_profiler").args(["SPPowerDataType", "-xml"]).output().ok();
    let percent = report.and_then(|o| {
        let text = String::from_utf8_lossy(&o.stdout).into_owned();
        let after = text.split("sppower_battery_health_maximum_capacity</key>").nth(1)?;
        after.split("<string>").nth(1)?.split('%').next()?.trim().parse().ok()
    });
    let inner = |key| d.get("BatteryData").and_then(|v| number(v.as_dictionary()?, key)).or_else(|| number(d, key)).map(|n| n as u32);
    Some(Health {
        percent,
        cycles: number(d, "CycleCount").map(|n| n as u32),
        holds: inner("FullChargeCapacity").or_else(|| inner("AppleRawMaxCapacity")),
        held: inner("DesignCapacity"),
    })
}
