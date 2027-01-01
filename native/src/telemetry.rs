//! Local, system-wide snapshots. No device IDs, prompts, or sampling history.
use serde_json::{json, Value};

fn readings(gpu: i32, thermal: i32, watts: f64) -> Value {
    let status = match thermal {
        0 => Some("Nominal"),
        1 => Some("Fair"),
        2 => Some("Serious"),
        3 => Some("Critical"),
        _ => None,
    };
    json!({
        "gpuPercent": (0..=100).contains(&gpu).then_some(gpu),
        "thermal":status,
        "batteryWatts": (watts>0.0 && watts<=500.0).then_some(watts),
        "physicalBytes":crate::capacity::physical_bytes(),
        "availableBytes":crate::capacity::available_bytes(),
    })
}

#[cfg(target_os = "macos")]
pub fn sample() -> Value {
    unsafe extern "C" {
        fn oin_read_sensors(gpu: *mut i32, thermal: *mut i32, watts: *mut f64);
    }
    let (mut gpu, mut thermal, mut watts) = (-1, -1, -1.);
    // The bridge writes only to these three caller-owned values during this call.
    unsafe { oin_read_sensors(&mut gpu, &mut thermal, &mut watts) }
    readings(gpu, thermal, watts)
}
#[cfg(not(target_os = "macos"))]
pub fn sample() -> Value {
    readings(-1, -1, -1.)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unknown_sensors_are_not_idle() {
        let s = readings(101, 4, f64::NAN);
        for key in ["gpuPercent", "thermal", "batteryWatts"] {
            assert!(s[key].is_null());
        }
        assert_eq!(readings(0, 0, 7.)["gpuPercent"], 0);
        assert_eq!(readings(55, 2, -1.)["thermal"], "Serious");
    }
    #[test]
    #[cfg(target_os = "macos")]
    fn real_snapshot() {
        let s = sample();
        println!("{}", s);
        assert!(s["physicalBytes"].as_u64().unwrap() > 0);
        assert!(s["thermal"].is_string());
    }
}
