//! The control block: what Android's Spatializer framework (in audioserver)
//! and the LSA app set, read without locks by every mixer thread's render.
//!
//! - Writers: the Spatializer's looper and pose threads, binder threads. A
//!   write is a few atomic stores; nothing allocates or locks.
//! - Readers: `lsa_render` on the mixer threads, once per call.
//! - `generation` counts every change a design depends on (level, a device's
//!   mode, settings, whether the head is tracked). Each engine
//!   passes it to lsa-core as its serial, so a change wakes the engine's
//!   worker at once.

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering, fence};

/// `media::audio::common::Spatialization::Level`.
pub const LEVEL_NONE: i32 = 0;
pub const LEVEL_MULTICHANNEL: i32 = 1;
/// `HeadTracking::Mode`.
pub const HT_OTHER: i32 = 0;
pub const HT_DISABLED: i32 = 1;
pub const HT_RELATIVE_WORLD: i32 = 2;
pub const HT_RELATIVE_SCREEN: i32 = 3;
/// `Spatialization::Mode`, as the framework chooses it per device type.
pub const MODE_BINAURAL: i32 = 0;
pub const MODE_TRANSAURAL: i32 = 1;

/// Device types with a framework mode, at most this many at once.
const DEVICE_MODES: usize = 16;

pub struct Control {
    level: AtomicI32,
    ht_mode: AtomicI32,
    /// The head-to-stage pose: a seqlock (odd while a write is in progress)
    /// over six f32s (tx ty tz rx ry rz), one writer (the Spatializer's pose thread).
    pose_seq: AtomicU32,
    pose: [AtomicU32; 6],
    orientation: AtomicU32,
    /// A foldable's hinge angle (the float's bits; radians: 0 closed, pi flat
    /// open) and whether it is folded, as the Spatializer is told them. Kept
    /// and reported (the status): nothing that is rendered follows them.
    hinge: AtomicU32,
    folded: AtomicBool,
    stereo: AtomicBool,
    device_modes: [DeviceMode; DEVICE_MODES],
    writer: std::sync::Mutex<()>,
    generation: AtomicU32,
}

impl Default for Control {
    fn default() -> Control {
        Control {
            level: AtomicI32::new(LEVEL_NONE),
            ht_mode: AtomicI32::new(HT_DISABLED),
            pose_seq: AtomicU32::new(0),
            pose: Default::default(),
            orientation: AtomicU32::new(0),
            hinge: AtomicU32::new(0),
            folded: AtomicBool::new(false),
            stereo: AtomicBool::new(false),
            device_modes: Default::default(),
            writer: std::sync::Mutex::new(()),
            generation: AtomicU32::new(1),
        }
    }
}

/// A device type's mode, from two places. `native`: audioserver's own table
/// by device type (`lsa_set_device_mode`, for the devices media is routed
/// to). `framework`: what system_server's SpatializerHelper chose for the
/// device media plays on (`LSA_KEY_DEVICE_MODE`): it knows what kind of
/// Bluetooth device it is (a loudspeaker is transaural whatever its type
/// says), so it stands above the table's while it is set. Both are mode + 1
/// (0: none); a slot with neither is free.
#[derive(Default)]
struct DeviceMode {
    device: AtomicU32,
    native: AtomicI32,
    framework: AtomicI32,
}

impl DeviceMode {
    fn taken(&self) -> bool {
        self.native.load(Ordering::Acquire) != 0 || self.framework.load(Ordering::Acquire) != 0
    }

    /// The mode in force, plus 1 (0: none).
    fn in_force(&self) -> i32 {
        match self.framework.load(Ordering::Acquire) {
            0 => self.native.load(Ordering::Acquire),
            f => f,
        }
    }
}

/// A head-tracking mode in which poses are followed.
fn tracked(mode: i32) -> bool {
    mode == HT_RELATIVE_WORLD || mode == HT_RELATIVE_SCREEN
}

impl Control {
    pub fn generation(&self) -> u32 {
        self.generation.load(Ordering::Acquire)
    }

    /// A change a design depends on.
    pub fn bump(&self) {
        self.generation.fetch_add(1, Ordering::AcqRel);
    }

    pub fn level(&self) -> i32 {
        self.level.load(Ordering::Relaxed)
    }

    /// Read per render (which sources are spatial): no design depends on it.
    pub fn set_level(&self, level: i32) {
        self.level.store(level, Ordering::Release);
    }

    pub fn head_tracking_mode(&self) -> i32 {
        self.ht_mode.load(Ordering::Relaxed)
    }

    /// Whether the head is tracked: the headphones' bed is then built to
    /// follow it (`engine::config_for`).
    pub fn head_tracked(&self) -> bool {
        tracked(self.head_tracking_mode())
    }

    /// The bed's design depends on whether the head is tracked, not on which
    /// of the tracked modes it is.
    pub fn set_head_tracking_mode(&self, mode: i32) {
        let before = self.ht_mode.swap(mode, Ordering::AcqRel);
        if tracked(before) != tracked(mode) {
            self.bump();
        }
    }

    pub fn stereo(&self) -> bool {
        self.stereo.load(Ordering::Relaxed)
    }

    pub fn set_stereo(&self, on: bool) {
        self.stereo.store(on, Ordering::Release);
    }

    pub fn display_orientation(&self) -> f32 {
        f32::from_bits(self.orientation.load(Ordering::Relaxed))
    }

    pub fn set_display_orientation(&self, radians: f32) {
        self.orientation.store(radians.to_bits(), Ordering::Release);
    }

    /// A foldable's hinge angle: 0 closed, pi flat open (radians).
    pub fn hinge_angle(&self) -> f32 {
        f32::from_bits(self.hinge.load(Ordering::Relaxed))
    }

    /// No design and no render reads it: it is kept for the status.
    pub fn set_hinge_angle(&self, radians: f32) {
        self.hinge.store(radians.to_bits(), Ordering::Release);
    }

    /// Whether a foldable is folded.
    pub fn folded(&self) -> bool {
        self.folded.load(Ordering::Relaxed)
    }

    /// As the hinge angle: kept for the status.
    pub fn set_fold_state(&self, folded: bool) {
        self.folded.store(folded, Ordering::Release);
    }

    /// One writer: the Spatializer's pose thread.
    pub fn set_pose(&self, p: [f32; 6]) {
        let s = self.pose_seq.load(Ordering::Relaxed);
        self.pose_seq.store(s.wrapping_add(1), Ordering::Relaxed);
        fence(Ordering::Release);
        for (a, v) in self.pose.iter().zip(p) {
            a.store(v.to_bits(), Ordering::Relaxed);
        }
        self.pose_seq.store(s.wrapping_add(2), Ordering::Release);
    }

    /// The latest pose and its sequence number (changes with every pose), or
    /// None while a write is in progress (the reader keeps its last one).
    pub fn pose(&self) -> Option<(u32, [f32; 6])> {
        let s1 = self.pose_seq.load(Ordering::Acquire);
        if s1 & 1 != 0 {
            return None;
        }
        let v: [f32; 6] = std::array::from_fn(|i| f32::from_bits(self.pose[i].load(Ordering::Relaxed)));
        fence(Ordering::Acquire);
        (self.pose_seq.load(Ordering::Relaxed) == s1).then_some((s1, v))
    }

    /// The mode in force for `device` (an `audio_devices_t`), if any: the
    /// framework's while it has one, else the native table's.
    pub fn device_mode(&self, device: u32) -> Option<i32> {
        self.device_modes.iter().find(|s| s.device.load(Ordering::Acquire) == device && s.taken()).map(|s| s.in_force() - 1).filter(|&m| m >= 0)
    }

    /// The native table's mode for a device type (audioserver's Spatializer,
    /// for the devices media is routed to).
    pub fn set_device_mode(&self, device: u32, mode: i32) {
        self.write_device_mode(device, |s| &s.native, mode + 1);
    }

    /// The framework's mode for a device type (the Java SpatializerHelper,
    /// through `LSA_KEY_DEVICE_MODE`), or None: it has none any more, and the
    /// native table's stands again.
    pub fn set_framework_device_mode(&self, device: u32, mode: Option<i32>) {
        self.write_device_mode(device, |s| &s.framework, mode.map_or(0, |m| m + 1));
    }

    /// One of a device's two modes (binder threads): an entry of another
    /// device gives way when the table is full. Writers take turns; a reader
    /// never sees one device's mode under another device. The generation
    /// counts the change only when the mode in force changed.
    fn write_device_mode(&self, device: u32, which: impl Fn(&DeviceMode) -> &AtomicI32, value: i32) {
        let _w = self.writer.lock().unwrap_or_else(|e| e.into_inner());
        let slot = self
            .device_modes
            .iter()
            .position(|s| s.device.load(Ordering::Acquire) == device && s.taken())
            .or_else(|| self.device_modes.iter().position(|s| !s.taken()))
            .unwrap_or((device as usize) % DEVICE_MODES);
        let s = &self.device_modes[slot];
        let before = if s.device.load(Ordering::Acquire) == device { s.in_force() } else { 0 };
        if s.device.load(Ordering::Acquire) != device {
            s.native.store(0, Ordering::Release);
            s.framework.store(0, Ordering::Release);
            s.device.store(device, Ordering::Release);
        }
        which(s).store(value, Ordering::Release);
        if s.in_force() != before {
            self.bump();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pose_reads_whole() {
        let c = Control::default();
        assert_eq!(c.pose(), Some((0, [0.0; 6])));
        c.set_pose([0.0, 0.0, 0.0, 0.1, -0.2, 1.5]);
        assert_eq!(c.pose(), Some((2, [0.0, 0.0, 0.0, 0.1, -0.2, 1.5])));
    }

    /// The display's orientation, the hinge angle and the fold state are
    /// kept as they were set, and no design is made again for them.
    #[test]
    fn orientation_hinge_and_fold_are_kept_and_rebuild_nothing() {
        let c = Control::default();
        assert_eq!((c.display_orientation(), c.hinge_angle(), c.folded()), (0.0, 0.0, false), "as the Spatializer starts: closed, not folded");
        let g = c.generation();
        c.set_display_orientation(std::f32::consts::FRAC_PI_2);
        c.set_hinge_angle(2.5);
        c.set_fold_state(true);
        assert_eq!((c.display_orientation(), c.hinge_angle(), c.folded()), (std::f32::consts::FRAC_PI_2, 2.5, true));
        c.set_hinge_angle(std::f32::consts::PI);
        c.set_fold_state(false);
        assert_eq!((c.hinge_angle(), c.folded()), (std::f32::consts::PI, false));
        assert_eq!(c.generation(), g, "nothing that is rendered follows them: no rebuild");
    }

    #[test]
    fn device_modes_and_the_generation() {
        let c = Control::default();
        let g = c.generation();
        assert_eq!(c.device_mode(0x2), None);
        c.set_device_mode(0x2, MODE_TRANSAURAL);
        assert_eq!(c.device_mode(0x2), Some(MODE_TRANSAURAL));
        assert!(c.generation() > g, "a design depends on it");
        let g = c.generation();
        c.set_device_mode(0x2, MODE_TRANSAURAL);
        assert_eq!(c.generation(), g, "unchanged: no rebuild");
        c.set_level(LEVEL_MULTICHANNEL);
        assert_eq!(c.generation(), g, "the level is read per render: no rebuild");
        assert_eq!(c.level(), LEVEL_MULTICHANNEL);
    }

    /// The framework's mode for a device type stands above the native
    /// table's while it has one; the generation counts a change of the mode
    /// in force and nothing else.
    #[test]
    fn the_frameworks_device_mode_stands_above_the_native_tables() {
        let c = Control::default();
        const A2DP: u32 = 0x80;
        c.set_device_mode(A2DP, MODE_BINAURAL);
        assert_eq!(c.device_mode(A2DP), Some(MODE_BINAURAL));
        let g = c.generation();
        // A Bluetooth loudspeaker: transaural, whatever the table says for its type.
        c.set_framework_device_mode(A2DP, Some(MODE_TRANSAURAL));
        assert_eq!(c.device_mode(A2DP), Some(MODE_TRANSAURAL));
        assert_eq!(c.generation(), g + 1, "the mode in force changed");
        // The table's again at every routing update: nothing changes.
        c.set_device_mode(A2DP, MODE_BINAURAL);
        c.set_framework_device_mode(A2DP, Some(MODE_TRANSAURAL));
        assert_eq!((c.device_mode(A2DP), c.generation()), (Some(MODE_TRANSAURAL), g + 1));
        // The framework has none any more: the table's stands again.
        c.set_framework_device_mode(A2DP, None);
        assert_eq!((c.device_mode(A2DP), c.generation()), (Some(MODE_BINAURAL), g + 2));
        // A device type the table does not have: the framework's alone, and none after it.
        const EARPIECE: u32 = 0x1;
        assert_eq!(c.device_mode(EARPIECE), None);
        c.set_framework_device_mode(EARPIECE, Some(MODE_TRANSAURAL));
        assert_eq!(c.device_mode(EARPIECE), Some(MODE_TRANSAURAL));
        c.set_framework_device_mode(EARPIECE, None);
        assert_eq!(c.device_mode(EARPIECE), None);
        // Its slot is free again: sixteen other device types fit, and A2DP keeps its mode.
        for d in 0..15u32 {
            c.set_device_mode(0x1000 + d, MODE_BINAURAL);
        }
        assert_eq!(c.device_mode(A2DP), Some(MODE_BINAURAL));
        assert!((0..15u32).all(|d| c.device_mode(0x1000 + d) == Some(MODE_BINAURAL)));
    }
}
