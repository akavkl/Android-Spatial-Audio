//! The control block: what Android's Spatializer framework (in audioserver)
//! and the LSA app set, read without locks by every mixer thread's render.
//!
//! - Writers: the Spatializer's looper and pose threads, binder threads. A
//!   write is a few atomic stores; nothing allocates or locks.
//! - Readers: `lsa_render` on the mixer threads, once per call.
//! - `generation` counts every change a design depends on (level, a device's
//!   framework mode, settings, whether the head is tracked). Each engine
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
    stereo: AtomicBool,
    /// (`audio_devices_t`, mode + 1; 0: empty) as the framework chose.
    device_modes: [(AtomicU32, AtomicI32); DEVICE_MODES],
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
            stereo: AtomicBool::new(false),
            device_modes: Default::default(),
            writer: std::sync::Mutex::new(()),
            generation: AtomicU32::new(1),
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

    /// The mode the framework chose for `device` (an `audio_devices_t`), if any.
    pub fn device_mode(&self, device: u32) -> Option<i32> {
        self.device_modes.iter().find(|(d, m)| d.load(Ordering::Acquire) == device && m.load(Ordering::Acquire) != 0).map(|(_, m)| m.load(Ordering::Acquire) - 1)
    }

    /// From the Java SpatializerHelper (binder thread): an entry of another
    /// device gives way when the table is full. Writers take turns; a reader
    /// never sees one device's mode under another device.
    pub fn set_device_mode(&self, device: u32, mode: i32) {
        let _w = self.writer.lock().unwrap_or_else(|e| e.into_inner());
        let slot = self
            .device_modes
            .iter()
            .position(|(d, m)| d.load(Ordering::Acquire) == device && m.load(Ordering::Acquire) != 0)
            .or_else(|| self.device_modes.iter().position(|(_, m)| m.load(Ordering::Acquire) == 0))
            .unwrap_or((device as usize) % DEVICE_MODES);
        let (d, m) = &self.device_modes[slot];
        let same = d.load(Ordering::Acquire) == device && m.load(Ordering::Acquire) == mode + 1;
        if !same {
            m.store(0, Ordering::Release);
            d.store(device, Ordering::Release);
            m.store(mode + 1, Ordering::Release);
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
}
