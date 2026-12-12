//! Android channel masks and lsa-core's positions.
//!
//! An Android positional mask has up to 26 bits (`audio-hal-enums.h`: FL 0x1 …
//! FRONT_WIDE_RIGHT 0x2000000), each a speaker position; the core knows
//! PipeWire's 35 (`positions::NAMES`). Every Android position is one of
//! them. An ACN mask (representation 1 in the top two bits) carries its
//! channel count in the low 8 bits and a horizontal-only flag in bit 9.

use lsa_core::positions::{NAMES, N_POS};
use lsa_core::sh::NCH;

/// Android's positional channel bits, in bit order, as core position names.
pub const ANDROID_POSITIONS: [&str; 26] = [
    "FL", "FR", "FC", "LFE", "RL", "RR", "FLC", "FRC", "RC", "SL", "SR", "TC", "TFL", "TFC", "TFR", "TRL", "TRC", "TRR", "TSL", "TSR", "BLC", "BC", "BRC", "LFE2",
    "FLW", "FRW",
];

/// `AUDIO_CHANNEL_OUT_MONO`: the front left bit alone.
pub const MONO: u32 = 0x1;
pub const STEREO: u32 = 0x3;
const REPRESENTATION_SHIFT: u32 = 30;
const REPRESENTATION_POSITION: u32 = 0;
const REPRESENTATION_ACN: u32 = 1;
const ACN_COUNT_MASK: u32 = 0xff;
const ACN_HORIZONTAL: u32 = 1 << 9;

/// The core position of Android's bit `b` (0..26).
pub fn core_position(b: usize) -> usize {
    let name = ANDROID_POSITIONS[b];
    NAMES.iter().position(|n| *n == name).expect("every Android position is a core position")
}

/// What a channel mask carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// Speaker positions: per channel, in mask order, its core position.
    Positional { channels: usize, pos: [u8; 26] },
    /// A full-sphere Ambisonics scene of `channels` = (order + 1)^2 (ACN, SN3D).
    Acn { channels: usize },
}

impl Layout {
    pub fn channels(&self) -> usize {
        match *self {
            Layout::Positional { channels, .. } | Layout::Acn { channels } => channels,
        }
    }
}

/// The layout of an Android output channel mask: positional (mono counts as
/// the centre, as a mono source is heard), full-sphere ACN up to the core's
/// order 7, or None (index masks, horizontal-only ACN, more than 64 channels:
/// what AudioMixer converts before the slot, `docs/design.md`).
pub fn parse(mask: u32) -> Option<Layout> {
    match mask >> REPRESENTATION_SHIFT {
        REPRESENTATION_POSITION => {
            let bits = mask & ((1 << 26) - 1);
            if bits == 0 || bits != mask {
                return None;
            }
            let mut pos = [0u8; 26];
            if bits == MONO {
                pos[0] = core_position(2) as u8;
                return Some(Layout::Positional { channels: 1, pos });
            }
            let mut c = 0;
            for b in 0..26 {
                if bits >> b & 1 != 0 {
                    pos[c] = core_position(b) as u8;
                    c += 1;
                }
            }
            Some(Layout::Positional { channels: c, pos })
        }
        REPRESENTATION_ACN => {
            let n = (mask & ACN_COUNT_MASK) as usize;
            let order = (n as f64).sqrt() as usize;
            if mask & ACN_HORIZONTAL != 0 || n == 0 || order * order != n || n > NCH {
                return None;
            }
            Some(Layout::Acn { channels: n })
        }
        _ => None,
    }
}

/// The full-sphere ACN mask of `order` (`AUDIO_CHANNEL_ACN_ORDER_<order>`).
pub fn acn_mask(order: usize) -> u32 {
    (REPRESENTATION_ACN << REPRESENTATION_SHIFT) | ((order + 1) * (order + 1)) as u32
}

/// The core positions a HAL output mask plays, per output channel in mask
/// order (`n` of them), and their set as a core position mask.
pub fn device_positions(mask: u32) -> Option<([u8; 26], usize, u64)> {
    let Some(Layout::Positional { channels, pos }) = parse(mask) else { return None };
    // A mono device is one speaker: its channel is the front centre.
    let set = pos[..channels].iter().fold(0u64, |m, &p| m | 1 << p);
    Some((pos, channels, set))
}

/// A core position mask as the names the settings and the status use
/// (`FL,FR`), written without allocating.
pub struct Names(pub u64);

impl std::fmt::Display for Names {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut sep = "";
        for (i, name) in NAMES.iter().enumerate().take(N_POS) {
            if self.0 >> i & 1 != 0 {
                f.write_str(sep)?;
                f.write_str(name)?;
                sep = ",";
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lsa_core::positions::{AZ, EL, IS_LFE};

    #[test]
    fn every_android_position_is_a_distinct_core_position() {
        let mut seen = 0u64;
        for b in 0..26 {
            let p = core_position(b);
            assert_eq!(seen >> p & 1, 0, "{} twice", ANDROID_POSITIONS[b]);
            seen |= 1 << p;
        }
        // Directions as Android names them: front left 30 degrees left, the
        // back (rear) pair behind, the side pair at 90, the top front pair up.
        let at = |b: usize| (AZ[core_position(b)], EL[core_position(b)]);
        assert_eq!(at(0), (30.0, 0.0));
        assert_eq!(at(4), (110.0, 0.0), "BACK_LEFT is the rear left");
        assert_eq!(at(9), (90.0, 0.0), "SIDE_LEFT");
        assert_eq!(at(12), (30.0, 30.0), "TOP_FRONT_LEFT");
        assert!(IS_LFE[core_position(3)] && IS_LFE[core_position(23)], "the two LFE bits");
    }

    #[test]
    fn parses_positional_and_ambisonic_masks() {
        let Some(Layout::Positional { channels, pos }) = parse(0x2D63F) else { panic!("7.1.4") };
        let names: Vec<&str> = pos[..channels].iter().map(|&p| NAMES[p as usize]).collect();
        assert_eq!(names, ["FL", "FR", "FC", "LFE", "RL", "RR", "SL", "SR", "TFL", "TFR", "TRL", "TRR"]);
        let Some(Layout::Positional { channels: 1, pos }) = parse(MONO) else { panic!("mono") };
        assert_eq!(NAMES[pos[0] as usize], "FC", "mono is heard at the centre");
        assert_eq!(parse(acn_mask(7)), Some(Layout::Acn { channels: 64 }));
        assert_eq!(parse(acn_mask(1)), Some(Layout::Acn { channels: 4 }));
        assert_eq!(parse(acn_mask(8)), None, "above the core's order 7: AudioMixer truncates first");
        assert_eq!(parse(acn_mask(3) | ACN_HORIZONTAL), None);
        assert_eq!(parse(0x8000_0003), None, "an index mask");
        assert_eq!(parse(0), None);
    }
}
