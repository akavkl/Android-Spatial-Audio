//! Android output device types (`audio_devices_t`, `audio-hal-enums.h`): the
//! name a device's `[device "..."]` settings section uses, and what
//! `mode = auto` resolves to when the framework gave the device no mode.

/// (type, name, headphones, its address names the device).
const TYPES: &[(u32, &str, bool, bool)] = &[
    (0x1, "earpiece", false, false),
    (0x2, "speaker", false, false),
    (0x4, "wired_headset", true, false),
    (0x8, "wired_headphone", true, false),
    (0x10, "bt_sco", true, true),
    (0x20, "bt_sco_headset", true, true),
    (0x40, "bt_sco_carkit", false, true),
    (0x80, "bt_a2dp", true, true),
    (0x100, "bt_a2dp_headphones", true, true),
    (0x200, "bt_a2dp_speaker", false, true),
    (0x400, "hdmi", false, false),
    (0x800, "analog_dock", false, false),
    (0x1000, "digital_dock", false, false),
    (0x2000, "usb_accessory", false, false),
    (0x4000, "usb_device", false, false),
    (0x8000, "remote_submix", false, false),
    (0x20000, "line", false, false),
    (0x40000, "hdmi_arc", false, false),
    (0x40001, "hdmi_earc", false, false),
    (0x80000, "spdif", false, false),
    (0x200000, "aux_line", false, false),
    (0x400000, "speaker_safe", false, false),
    (0x800000, "ip", false, false),
    (0x1000000, "bus", false, true),
    (0x2000000, "proxy", false, false),
    (0x4000000, "usb_headset", true, false),
    (0x8000000, "hearing_aid", true, true),
    (0x20000000, "ble_headset", true, true),
    (0x20000001, "ble_speaker", false, true),
    (0x20000002, "ble_broadcast", true, false),
    (0x20000004, "ble_hearing_aid", true, true),
];

/// `AUDIO_DEVICE_NONE`.
pub const NONE: u32 = 0;

fn entry(t: u32) -> Option<&'static (u32, &'static str, bool, bool)> {
    TYPES.iter().find(|e| e.0 == t)
}

/// The device's settings name: its type, and for a Bluetooth or hearing-aid
/// device (one type, many devices) its address: `bt_a2dp:AA:BB:CC:DD:EE:FF`.
pub fn name(t: u32, address: &str) -> String {
    match entry(t) {
        Some(&(_, n, _, true)) if !address.is_empty() => format!("{n}:{address}"),
        Some(&(_, n, ..)) => n.to_string(),
        None => format!("0x{t:x}"),
    }
}

/// Worn on or in the ears: `mode = auto` renders for headphones.
pub fn is_headphones(t: u32) -> bool {
    entry(t).is_some_and(|e| e.2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_kinds() {
        assert_eq!(name(0x2, "x"), "speaker", "one speaker: no address");
        assert_eq!(name(0x80, "00:11:22:33:44:55"), "bt_a2dp:00:11:22:33:44:55");
        assert_eq!(name(0x80, ""), "bt_a2dp");
        assert_eq!(name(0x4000000, "card=1;device=0"), "usb_headset");
        assert_eq!(name(0x12345, ""), "0x12345");
        assert!(is_headphones(0x8) && is_headphones(0x20000000) && is_headphones(0x4000000));
        assert!(!is_headphones(0x2) && !is_headphones(0x1) && !is_headphones(0x4000));
    }
}
