//! Object-based audio taken in as it is (`lsa_af.h`: `lsa_objects_*`).
//!
//! A decoder of object-based audio (on Android: E-AC-3 JOC) hands over, per
//! access unit, its objects as mono planes (each object's samples one after
//! the other) and the commits that say where each object is, how loud, from
//! which frame and over how many frames it gets there. Nothing of it was
//! rendered or encoded on the way, and nothing is copied or passed over a
//! second time here:
//! - the mixer thread passes, per mix cycle, the pieces of those units the
//!   cycle plays (`ObjectSegment`: where they lie in the decoder's memory);
//! - they go, as pieces, to the core's Master Objects (`Role::Objects`'
//!   engine, `lsa_core::objects::Objects::set_pieces`): its encoder's tile
//!   kernel reads each object's tile where it lies, once, into the object's
//!   delay line, and writes the scene the engine renders for the device in
//!   the same call (under a head pose with the turn in the objects' gains
//!   while they stand still);
//! - a commit is scheduled for its frame (`Objects::schedule`): it is taken
//!   at the first tile that starts there or later, so every whole tile
//!   stays a whole tile for the kernel. The encoder delays an object's audio
//!   by its interpolator, so a commit is due that many frames after the
//!   frame it names: the move meets the audio it came with;
//! - the source's gain (its track's volume, and the fade when the objects
//!   take over from what played in their place) is the engine's output gain
//!   (`Instance::set_output_gain`), ahead of its limiter: the limiter sees
//!   the objects as loud as they are played.
//!
//! The mixer thread's calls allocate nothing: this is a few hundred bytes
//! of the thread's own state.

use std::ptr;

use lsa_core::objects::{Objects, PIECES, Piece};
use lsa_core::positions;

/// The objects an object source may have (planes with a place; the LFE's
/// plane is beside them): the object engine's count.
pub const OBJECT_MAX: usize = 32;
/// The pieces of units one cycle may be made of.
pub const SEGMENTS: usize = PIECES;
/// The source's gain moves from nothing to one in this long (a change of
/// its volume, and the fade when it takes over).
pub const GAIN_S: f32 = 0.02;

/// Where an object is and how loud, from a frame of its unit on
/// (`lsa_af.h`: `lsa_object_commit`; the layout of OpenJOC's
/// `openjoc_object_commit`, so a decoder's commits are handed on as they are).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ObjectCommit {
    /// The unit's frame from which this holds.
    pub frame: u32,
    /// The object's plane.
    pub object: u16,
    /// A bed channel: the speaker it is (1 FL, 2 FR, 3 FC, 4 side left, 5
    /// side right, 6 back left, 7 back right, 8 wide left, 9 wide right, 10
    /// top front left, 11 top front right, 12 top side left, 13 top side
    /// right, 14 top back left, 15 top back right): it is where LSA has that
    /// speaker. 0: an object, at `x`, `y`, `z`.
    pub speaker: u8,
    pub reserved: u8,
    /// The place as the listener has it: x right, y up, z back. Its
    /// direction is what counts (the distance effects are off).
    pub x: f32,
    pub y: f32,
    pub z: f32,
    /// Linear.
    pub gain: f32,
    /// The frames over which the object gets there, in a straight line.
    pub ramp: u32,
}

/// One piece of a unit, for the cycle being mixed (`lsa_af.h`:
/// `lsa_object_segment`).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ObjectSegment {
    /// The unit's planes: plane k starts `k * plane_stride` floats in.
    pub planes: *const f32,
    /// The unit's commits, in the order of their frames.
    pub commits: *const ObjectCommit,
    /// Floats from one plane's start to the next's (the unit's frames).
    pub plane_stride: u32,
    /// The first of the unit's frames this piece plays, and how many.
    pub first: u32,
    pub frames: u32,
    pub n_commits: u32,
    /// The planes that are objects (the first ones; commits name them).
    pub objects: u16,
    /// The LFE's plane, at the level it has in the scene's omnidirectional
    /// channel (the decoder writes it at -6 dB), or 0xffff.
    pub lfe: u16,
}

const NO_SEGMENT: ObjectSegment =
    ObjectSegment { planes: ptr::null(), commits: ptr::null(), plane_stride: 0, first: 0, frames: 0, n_commits: 0, objects: 0, lfe: u16::MAX };

/// LSA's position names for the speaker codes of a commit.
const SPEAKERS: [&str; 16] = ["", "FL", "FR", "FC", "SL", "SR", "RL", "RR", "FLW", "FRW", "TFL", "TFR", "TSL", "TSR", "TRL", "TRR"];

/// Where LSA has the speaker of a code: a unit vector, x right, y up, z back.
pub fn speaker_place(code: u8) -> Option<[f64; 3]> {
    let name = *SPEAKERS.get(code as usize).filter(|n| !n.is_empty())?;
    let i = positions::NAMES.iter().position(|n| *n == name)?;
    let (az, el) = (positions::AZ[i].to_radians(), positions::EL[i].to_radians());
    Some([-az.sin() * el.cos(), el.sin(), -az.cos() * el.cos()])
}

/// The loudest a commit makes an object, and the longest it lets it take
/// to get there (frames): a commit comes from another process.
const COMMIT_GAIN_MAX: f32 = 16.0;
const COMMIT_RAMP_MAX: u32 = 1 << 20;

/// A commit as the encoder's controls: X, Y, Z, Gain, Ramp (ms), Distance
/// (off). None for a commit with a value that is no number: it is not taken.
fn controls(c: &ObjectCommit, ramp: u32, rate: f32) -> Option<[f64; 6]> {
    if !(c.x.is_finite() && c.y.is_finite() && c.z.is_finite() && c.gain.is_finite()) {
        return None;
    }
    let far = |v: f32| v.clamp(-1024.0, 1024.0) as f64;
    let at = speaker_place(c.speaker).unwrap_or([far(c.x), far(c.y), far(c.z)]);
    let gain = c.gain.clamp(0.0, COMMIT_GAIN_MAX) as f64;
    Some([at[0], at[1], at[2], gain, (ramp.min(COMMIT_RAMP_MAX) as f64 + 0.5) * 1000.0 / rate as f64, 0.0])
}

/// The mixer thread's state of its object source.
pub struct ObjectFeed {
    /// The cycle's pieces (`feed`), taken by the render.
    seg: [ObjectSegment; SEGMENTS],
    n_seg: usize,
    /// The source's gain as asked for with the cycle's pieces, and the one
    /// the last cycle ended at.
    gain: f32,
    gain_now: f32,
    /// (unit's planes, the frame after the last one played, the unit's
    /// frames): what the next piece continues.
    cont: (usize, u32, u32),
    /// The engine (its address) whose objects were silenced for this source.
    engine: usize,
    /// No pieces in the last cycle: the next ones start (or take over).
    resting: bool,
    /// What every object was last committed to (`note`), and which have been
    /// (a bit an object): a source that starts, or starts again, finds each
    /// where the commits so far leave it, whether they were played or not.
    state: [[f64; 6]; OBJECT_MAX],
    known: u32,
}

// The pieces point into the decoder's memory; the mixer thread alone reads them.
unsafe impl Send for ObjectFeed {}

impl Default for ObjectFeed {
    fn default() -> ObjectFeed {
        ObjectFeed {
            seg: [NO_SEGMENT; SEGMENTS],
            n_seg: 0,
            gain: 1.0,
            gain_now: 0.0,
            cont: (0, 0, 0),
            engine: 0,
            resting: true,
            state: [[0.0; 6]; OBJECT_MAX],
            known: 0,
        }
    }
}

impl ObjectFeed {
    /// The cycle's pieces, in the order they play, and the source's gain.
    /// `fade`: the objects take over from something that played in their
    /// place (they come in over `GAIN_S`); else a source that was at rest
    /// starts at its gain. More than `SEGMENTS` pieces are not taken.
    pub fn feed(&mut self, segs: &[ObjectSegment], gain: f32, fade: bool) {
        let n = segs.len().min(SEGMENTS);
        self.seg[..n].copy_from_slice(&segs[..n]);
        self.n_seg = n;
        self.gain = if gain.is_finite() { gain.clamp(0.0, 64.0) } else { 0.0 };
        if self.resting {
            self.gain_now = if fade { 0.0 } else { self.gain };
            self.resting = false;
        }
    }

    /// The commits of the pieces a cycle plays, kept as each object's last
    /// (the mixer thread, every cycle that has pieces, played or not): what
    /// a later start begins from.
    ///
    /// # Safety
    /// Every piece's commits are valid.
    pub unsafe fn note(&mut self, segs: &[ObjectSegment], rate: f32) {
        for s in segs.iter().take(SEGMENTS) {
            if s.commits.is_null() {
                continue;
            }
            for c in unsafe { std::slice::from_raw_parts(s.commits, s.n_commits as usize) } {
                let k = c.object as usize;
                // (a piece of no frames carries commits alone: every one of them)
                if k < OBJECT_MAX && (s.frames == 0 || c.frame < s.first.saturating_add(s.frames)) {
                    if let Some(v) = controls(c, 0, rate) {
                        self.state[k] = v;
                        self.known |= 1 << k;
                    }
                }
            }
        }
    }

    /// Whether the cycle has pieces to play.
    pub fn fed(&self) -> bool {
        self.n_seg > 0
    }

    /// The source does not play this cycle: its next pieces start anew.
    /// What its engine still plays out keeps the gain it had.
    pub fn rest(&mut self) {
        self.n_seg = 0;
        self.cont = (0, 0, 0);
        self.resting = true;
    }

    /// Hands the cycle's pieces and their commits to `objects` (the object
    /// engine's, between its `begin` and `render` of `n` frames at `rate`),
    /// and takes them: the next cycle needs its own.
    ///
    /// # Safety
    /// Every piece's planes and commits are valid, as `feed` was given
    /// them, until the engine's render of this cycle has returned.
    pub unsafe fn hand(&mut self, objects: &mut Objects, engine: usize, n: usize, rate: f32) {
        if self.engine != engine {
            // Another engine: its objects start at a gain of one, straight
            // ahead. None plays before a commit gives it a place.
            for k in 0..OBJECT_MAX {
                objects.commit_values(k, 0.0, [0.0, 0.0, -1.0, 0.0, 0.0, 0.0]);
            }
            objects.commits_done();
            objects.drop_scheduled();
            self.engine = engine;
            self.cont = (0, 0, 0);
        }
        let delay = objects.latency();
        let mut pieces = [Piece::default(); PIECES];
        let (mut np, mut at) = (0usize, 0usize);
        let (mut n_objects, mut lfe) = (0usize, usize::MAX);
        for si in 0..self.n_seg {
            let s = self.seg[si];
            let frames = (s.frames as usize).min(n - at);
            if frames == 0 || s.planes.is_null() || s.plane_stride == 0 {
                continue;
            }
            let commits: &[ObjectCommit] = if s.commits.is_null() { &[] } else { unsafe { std::slice::from_raw_parts(s.commits, s.n_commits as usize) } };
            let continues = self.cont.0 != 0
                && ((self.cont.0 == s.planes as usize && self.cont.1 == s.first) || (s.first == 0 && self.cont.1 == self.cont.2));
            if !continues {
                // A start in a unit's middle, or after a gap: what waited
                // belongs to audio that is not played, and every object is
                // where the commits so far leave it (`note`), then where
                // this unit's earlier ones do, at once.
                if np == 0 {
                    objects.drop_scheduled();
                    let mut known = self.known;
                    while known != 0 {
                        let k = known.trailing_zeros() as usize;
                        known &= known - 1;
                        objects.schedule(at, k, self.state[k]);
                    }
                }
                for c in commits.iter().filter(|c| c.frame < s.first) {
                    if let Some(v) = controls(c, 0, rate) {
                        objects.schedule(at, c.object as usize, v);
                    }
                }
            }
            for c in commits.iter().filter(|c| c.frame >= s.first && ((c.frame - s.first) as usize) < frames) {
                if let Some(v) = controls(c, c.ramp, rate) {
                    objects.schedule(at + (c.frame - s.first) as usize + delay, c.object as usize, v);
                }
            }
            if np == 0 {
                n_objects = (s.objects as usize).min(OBJECT_MAX);
                lfe = if s.lfe == u16::MAX { usize::MAX } else { s.lfe as usize };
            }
            pieces[np] = Piece { base: s.planes as usize, stride: s.plane_stride as usize, first: s.first as usize, frames };
            np += 1;
            at += frames;
            self.cont = (s.planes as usize, s.first + frames as u32, s.plane_stride);
        }
        if at < n {
            // (the cycle is not filled: what follows does not continue it)
            self.cont = (0, 0, 0);
        }
        unsafe { objects.set_pieces(&pieces[..np], n_objects, lfe) };
        self.n_seg = 0;
    }

    /// The gain at this cycle's first frame and the one its last frame
    /// leads to (`Instance::set_output_gain`), for a cycle of `n` frames: towards
    /// the gain asked for, a full step of one in `GAIN_S`.
    pub fn gain_ramp(&mut self, n: usize, rate: f32) -> (f32, f32) {
        let g0 = self.gain_now;
        if self.resting {
            return (g0, g0);
        }
        let step = n as f32 / (GAIN_S * rate.max(1.0));
        let g1 = if self.gain > g0 { (g0 + step).min(self.gain) } else { (g0 - step).max(self.gain) };
        self.gain_now = g1;
        (g0, g1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lsa_core::sh::NCH;

    #[test]
    fn a_bed_channels_speaker_is_where_lsa_has_it() {
        let dir = |p: [f64; 3]| ((-p[0]).atan2(-p[2]).to_degrees(), p[1].atan2(p[0].hypot(p[2])).to_degrees());
        let want = [
            (1, 30.0, 0.0), (2, -30.0, 0.0), (3, 0.0, 0.0), (4, 90.0, 0.0), (5, -90.0, 0.0), (6, 110.0, 0.0), (7, -110.0, 0.0), (8, 60.0, 0.0),
            (9, -60.0, 0.0), (10, 30.0, 30.0), (11, -30.0, 30.0), (12, 90.0, 30.0), (13, -90.0, 30.0), (14, 110.0, 30.0), (15, -110.0, 30.0),
        ];
        for (code, az, el) in want {
            let (a, e) = dir(speaker_place(code).unwrap());
            assert!((a - az).abs() < 1e-9 && (e - el).abs() < 1e-9, "speaker {code}: {a} {e}");
        }
        assert!(speaker_place(0).is_none() && speaker_place(16).is_none());
    }

    #[test]
    fn the_commits_layout_is_the_decoders() {
        assert_eq!(std::mem::size_of::<ObjectCommit>(), 28);
        assert_eq!(std::mem::align_of::<ObjectCommit>(), 4);
        assert_eq!(std::mem::size_of::<ObjectSegment>(), 40);
    }

    /// The pieces and commits reach the encoder as they are: an object of a
    /// constant 0.5 and an LFE plane, in cycles of 480 over a unit of 1536
    /// and into the next. W carries the object and the LFE, the first order
    /// the object's direction; a commit is taken at the tile after its
    /// frame, the encoder's delay later.
    #[test]
    fn the_pieces_and_commits_reach_the_encoder() {
        const N: usize = 480;
        const UNIT: usize = 1536;
        let mut enc = Objects::with_count(OBJECT_MAX, 48000.0, 0.0, 1.0);
        let mut feed = ObjectFeed::default();
        let delay = enc.latency();
        // Two units of two planes: the object, and the LFE at 0.125.
        let unit: Vec<f32> = std::iter::repeat_n(0.5f32, UNIT).chain(std::iter::repeat_n(0.125f32, UNIT)).collect();
        let (a, b) = (unit.clone(), unit.clone());
        // Half way to the left wall, to the front and up (45 degrees left,
        // 35.26 up); in the second unit, at frame 100, straight to the right.
        let first = [ObjectCommit { frame: 0, object: 0, speaker: 0, reserved: 0, x: -0.5, y: 0.5, z: -0.5, gain: 1.0, ramp: 0 }];
        let second = [ObjectCommit { frame: 100, object: 0, speaker: 0, reserved: 0, x: 1.0, y: 0.0, z: 0.0, gain: 1.0, ramp: 0 }];
        let piece = |u: &Vec<f32>, c: &[ObjectCommit], first: usize, frames: usize| ObjectSegment {
            planes: u.as_ptr(),
            commits: c.as_ptr(),
            plane_stride: UNIT as u32,
            first: first as u32,
            frames: frames as u32,
            n_commits: c.len() as u32,
            objects: 1,
            lfe: 1,
        };
        let silent = vec![0.0f32; N];
        let total = 5 * N;
        let mut scene = vec![0.0f32; NCH * total];
        for call in 0..5 {
            let from = call * N;
            let segs = if from + N <= UNIT {
                vec![piece(&a, &first, from, N)]
            } else if from < UNIT {
                vec![piece(&a, &first, from, UNIT - from), piece(&b, &second, 0, from + N - UNIT)]
            } else {
                vec![piece(&b, &second, from - UNIT, N)]
            };
            feed.feed(&segs, 1.0, false);
            assert!(feed.fed());
            unsafe { feed.hand(&mut enc, 1, N, 48000.0) };
            assert!(!feed.fed(), "the pieces are taken");
            let rows: Vec<*mut f32> = (0..NCH).map(|c| unsafe { scene.as_mut_ptr().add(c * total + from) }).collect();
            unsafe { enc.encode(&[silent.as_ptr(); OBJECT_MAX], &rows, N) };
            assert_eq!(feed.gain_ramp(N, 48000.0), (1.0, 1.0), "a source that starts is at its gain");
        }
        let ch = |c: usize, t: usize| scene[c * total + t] as f64;
        // ACN 0 W, 1 Y (left), 2 Z (up), 3 X (front). In the first unit: the first place.
        let (az, el) = (45f64.to_radians(), (0.5f64 / 0.5f64.hypot(0.5)).atan());
        for t in [400, 1000, 1500] {
            for (c, want) in [(0, 0.5 + 0.125), (1, 0.5 * az.sin() * el.cos()), (2, 0.5 * el.sin()), (3, 0.5 * az.cos() * el.cos())] {
                assert!((ch(c, t) - want).abs() < 2e-5, "ACN{c} at {t}: {} for {want}", ch(c, t));
            }
        }
        // The move: due at the second unit's frame 100 and the delay, taken
        // at the first tile from there (the tiles are counted from each
        // call's first frame), there a tile later.
        let due = UNIT + 100 + delay;
        let call = due / N * N;
        let tile = call + (due - call).div_ceil(64) * 64;
        assert!((ch(1, tile - 1) - 0.5 * az.sin() * el.cos()).abs() < 2e-5, "moved before its tile");
        assert!((ch(1, tile + 64) - -0.5).abs() < 2e-5, "Y at the new place: {}", ch(1, tile + 64));
        assert!(ch(2, tile + 64).abs() < 2e-5 && ch(3, tile + 64).abs() < 2e-5);
        // Nothing of the object before the delay has passed; the LFE from the first frame.
        assert!((0..delay).all(|t| (1..NCH).all(|c| ch(c, t) == 0.0)) && (ch(0, 0) - 0.125).abs() < 1e-7);
    }

    /// A piece that starts in a unit's middle finds every object where the
    /// unit's earlier commits leave it; objects that take over fade in, and
    /// a change of the gain moves a full step in `GAIN_S`.
    #[test]
    fn a_start_in_the_middle_and_the_gain() {
        const N: usize = 960;
        const UNIT: usize = 4096;
        let mut enc = Objects::with_count(OBJECT_MAX, 48000.0, 0.0, 1.0);
        let mut feed = ObjectFeed::default();
        let planes = vec![0.5f32; UNIT];
        let commits = [ObjectCommit { frame: 0, object: 0, speaker: 4, reserved: 0, x: 0.0, y: 0.0, z: 0.0, gain: 1.0, ramp: 0 }];
        let silent = vec![0.0f32; N];
        let mut scene = vec![0.0f32; NCH * N];
        let rows: Vec<*mut f32> = (0..NCH).map(|c| unsafe { scene.as_mut_ptr().add(c * N) }).collect();
        let piece = |first: u32| ObjectSegment {
            planes: planes.as_ptr(),
            commits: commits.as_ptr(),
            plane_stride: UNIT as u32,
            first,
            frames: N as u32,
            n_commits: 1,
            objects: 1,
            lfe: u16::MAX,
        };
        feed.feed(&[piece(300)], 0.5, true);
        unsafe { feed.hand(&mut enc, 1, N, 48000.0) };
        unsafe { enc.encode(&[silent.as_ptr(); OBJECT_MAX], &rows, N) };
        // The side-left speaker (code 4): 90 degrees to the left: Y = W.
        let t = enc.latency() + 200;
        assert!((scene[t] - 0.5).abs() < 2e-5 && (scene[N + t] - 0.5).abs() < 2e-5, "W {} Y {}", scene[t], scene[N + t]);
        // Taking over: from nothing to its gain of 0.5 in half of GAIN_S's
        // step (a cycle is GAIN_S long here), then on to 1 in another half.
        assert_eq!(feed.gain_ramp(N, 48000.0), (0.0, 0.5));
        feed.feed(&[piece(300 + N as u32)], 1.0, true);
        assert_eq!(feed.gain_ramp(N, 48000.0), (0.5, 1.0));
        // At rest, then a start that takes over from nothing: at its gain at once.
        feed.rest();
        feed.feed(&[piece(0)], 0.25, false);
        assert_eq!(feed.gain_ramp(N, 48000.0), (0.25, 0.25));
    }
    /// Commits that came while the source was not played are not lost: a
    /// later start, in pieces that carry none, finds the object where they
    /// left it.
    #[test]
    fn a_commit_that_is_no_number_is_not_taken() {
        let c = |x: f32, gain: f32, ramp: u32| ObjectCommit { frame: 0, object: 0, speaker: 0, reserved: 0, x, y: 0.0, z: -1.0, gain, ramp };
        assert!(controls(&c(f32::NAN, 1.0, 0), 0, 48000.0).is_none());
        assert!(controls(&c(0.0, f32::INFINITY, 0), 0, 48000.0).is_none());
        // What is a number is kept inside what an object can be.
        let v = controls(&c(1e30, 1e30, u32::MAX), u32::MAX, 48000.0).unwrap();
        assert_eq!((v[0], v[3]), (1024.0, COMMIT_GAIN_MAX as f64));
        assert!(v[4] < 22000.0, "ramp {} ms", v[4]);
        // A commit of another process does not reach the feed's state either.
        let mut feed = ObjectFeed::default();
        let bad = [c(f32::NAN, 1.0, 0)];
        let planes = [0.0f32; 64];
        let piece = ObjectSegment { planes: planes.as_ptr(), commits: bad.as_ptr(), plane_stride: 64, first: 0, frames: 64, n_commits: 1, objects: 1, lfe: u16::MAX };
        unsafe { feed.note(&[piece], 48000.0) };
        assert_eq!(feed.known, 0);
    }

    #[test]
    fn a_start_finds_the_objects_where_earlier_commits_left_them() {
        const N: usize = 960;
        const UNIT: usize = 4096;
        let mut enc = Objects::with_count(OBJECT_MAX, 48000.0, 0.0, 1.0);
        let mut feed = ObjectFeed::default();
        let planes = vec![0.5f32; UNIT];
        let commits = [ObjectCommit { frame: 10, object: 0, speaker: 5, reserved: 0, x: 0.0, y: 0.0, z: 0.0, gain: 1.0, ramp: 0 }];
        let seg = |first: u32, with: bool| ObjectSegment {
            planes: planes.as_ptr(),
            commits: if with { commits.as_ptr() } else { std::ptr::null() },
            plane_stride: UNIT as u32,
            first,
            frames: N as u32,
            n_commits: u32::from(with),
            objects: 1,
            lfe: u16::MAX,
        };
        // A cycle that is not played, with the commit; then, after a gap, one that is, without.
        unsafe { feed.note(&[seg(0, true)], 48000.0) };
        feed.rest();
        let s = [seg(2000, false)];
        unsafe { feed.note(&s, 48000.0) };
        feed.feed(&s, 1.0, false);
        unsafe { feed.hand(&mut enc, 1, N, 48000.0) };
        let silent = vec![0.0f32; N];
        let mut scene = vec![0.0f32; NCH * N];
        let rows: Vec<*mut f32> = (0..NCH).map(|c| unsafe { scene.as_mut_ptr().add(c * N) }).collect();
        unsafe { enc.encode(&[silent.as_ptr(); OBJECT_MAX], &rows, N) };
        // The side-right speaker (code 5): Y = -W.
        let t = enc.latency() + 200;
        assert!((scene[t] - 0.5).abs() < 2e-5 && (scene[N + t] + 0.5).abs() < 2e-5, "W {} Y {}", scene[t], scene[N + t]);
    }
}
