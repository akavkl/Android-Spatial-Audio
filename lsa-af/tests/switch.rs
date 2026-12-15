//! A source's switch between spatial and plain, thrown mid-stream and thrown
//! back (`thread.rs`: `FADE_S`, `kernels::fade`): by the level, by the
//! source's eligibility, by the stereo toggle for a stereo source.
//!
//! What holds:
//! - the source plays on where it is until the engine of the path it goes to
//!   exists, and fades from the call that has it;
//! - the fade is a straight line over `FADE_S` (whole calls of it) and makes
//!   no step: the output's largest change from one sample to the next stays
//!   what the two renderings' own is;
//! - once the fade and the filters' tail are over, the output is the plain
//!   rendering from the start, value for value, and after the way back the
//!   spatial one;
//! - the mixer thread's calls allocate nothing on the way.
//!
//! And what the fade does to the level in between is measured and printed
//! (`cargo test --test switch -- --nocapture`; the figures: `docs/design.md`).

mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};

use common::*;
use lsa_af::control::{HT_DISABLED, LEVEL_MULTICHANNEL, LEVEL_NONE, MODE_BINAURAL, MODE_TRANSAURAL};
use lsa_af::ctx::Ctx;
use lsa_af::engine::Role;
use lsa_af::layout::{STEREO, acn_mask};
use lsa_af::thread::{F_ELIGIBLE, ThreadShared};

thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
}
static CALLS: AtomicUsize = AtomicUsize::new(0);

struct Counting;

fn note() {
    if ON.with(|c| c.get()) {
        CALLS.fetch_add(1, Ordering::Relaxed);
    }
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        note();
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        note();
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        note();
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        note();
        unsafe { System.realloc(p, l, n) }
    }
}

#[global_allocator]
static A: Counting = Counting;

/// Allocator calls `f` makes on this thread.
fn counted(f: impl FnOnce()) -> usize {
    let before = CALLS.load(Ordering::Relaxed);
    ON.with(|c| c.set(true));
    f();
    ON.with(|c| c.set(false));
    CALLS.load(Ordering::Relaxed) - before
}

/// The control block is the process's: the tests take turns.
static TURN: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    TURN.lock().unwrap_or_else(|e| e.into_inner())
}

const MASK_5_1: u32 = 0x3F;
const RATE: usize = 48000;
/// `thread.rs`'s `FADE_S`, in samples at 48 kHz.
const FADE: usize = RATE / 50;
/// After a fade's end the path the source left still sounds for its
/// filters' tail: at most its engine's window, two blocks of 1024 samples
/// (`lsa_core::engine`: the transform of a fixed call), and its latency.
const TAIL: usize = 2 * 1024 + 64;

/// What throws the switch.
#[derive(Clone, Copy, PartialEq, Debug)]
enum By {
    /// The Spatializer's level (none: nothing is spatialized).
    Level,
    /// The source's own flag (`lsa_source_flags`).
    Eligible,
    /// The stereo toggle, for a stereo source.
    Stereo,
}

struct Case {
    device: u32,
    mode: i32,
    mask: u32,
    by: By,
    frames: usize,
}

struct Played {
    /// The output, interleaved stereo, every call.
    out: Vec<f32>,
    /// Allocator calls inside the mixer thread's calls.
    allocs: usize,
    /// Whether the last call played the plain sources without the plain bed's engine.
    direct_at_end: bool,
    /// Which engines existed when the switch was first thrown: the spatial bed's (or the
    /// spatial Ambisonics'), the plain one's.
    engines_at_switch: Option<(bool, bool)>,
}

/// One run on a new thread, from a standby: call by call, `spatial(call)`
/// says where the switch stands, `manage(call)` whether the manager runs
/// after that call (it makes the engines), `sig(sample, channel)` is the
/// source's signal.
fn play(c: &'static Ctx, id: u32, case: &Case, calls: usize, spatial: &dyn Fn(usize) -> bool, manage: &dyn Fn(usize) -> bool, sig: &dyn Fn(usize, usize) -> f32) -> Played {
    let frames = case.frames;
    let acn = case.mask == acn_mask(1);
    let set = |src: &mut Src, on: bool| match case.by {
        By::Level => c.control.set_level(if on { LEVEL_MULTICHANNEL } else { LEVEL_NONE }),
        By::Eligible => src.flags = if on { F_ELIGIBLE } else { 0 },
        By::Stereo => c.control.set_stereo(on),
    };
    c.control.set_level(LEVEL_MULTICHANNEL);
    c.control.set_stereo(false);
    c.control.set_device_mode(case.device, case.mode);
    c.control.set_head_tracking_mode(HT_DISABLED);
    c.control.set_pose([0.0; 6]);
    let t = ThreadShared::create(c, id, RATE as u32, frames, STEREO, (case.device, ""));
    t.device_changed(&[case.device], &[b""]);
    let mut src = attach(&t, case.mask, F_ELIGIBLE);
    set(&mut src, spatial(0));
    let roles = |on: bool| match (acn, on) {
        (false, true) => Role::SpatialBed,
        (false, false) => Role::PlainBed,
        (true, true) => Role::SpatialAcn,
        (true, false) => Role::PlainAcn,
    };
    settle(c, &t, std::slice::from_ref(&src), 2, frames, &[roles(spatial(0))]);
    t.standby();
    let mut p = Played { out: Vec::with_capacity(calls * frames * 2), allocs: 0, direct_at_end: false, engines_at_switch: None };
    let mut out = vec![0.0f32; frames * 2];
    for call in 0..calls {
        let on = spatial(call);
        if on != spatial(0) && p.engines_at_switch.is_none() {
            p.engines_at_switch = Some((t.engine_sink(roles(true)).is_some(), t.engine_sink(roles(false)).is_some()));
        }
        set(&mut src, on);
        // The slot is AudioMixer's to write; the flags and the render are the mixer thread's calls.
        let x = unsafe { std::slice::from_raw_parts_mut(src.slot, frames * src.ch) };
        for f in 0..frames {
            for ch in 0..src.ch {
                x[f * src.ch + ch] = sig(call * frames + f, ch);
            }
        }
        out.fill(0.0);
        p.allocs += counted(|| {
            t.source_flags(src.k, src.flags | lsa_af::thread::F_ACTIVE);
            unsafe { t.render(frames, out.as_mut_ptr(), 2) };
        });
        if manage(call) {
            c.manage_once();
        }
        p.out.extend_from_slice(&out);
    }
    p.direct_at_end = t.plain_direct();
    t.dead.store(true, Ordering::Release);
    c.manage_once();
    // The switches as the next run expects them.
    c.control.set_level(LEVEL_MULTICHANNEL);
    c.control.set_stereo(false);
    p
}

/// The first frame in `from..to` at which the two differ, and the last.
fn differ(a: &[f32], b: &[f32], from: usize, to: usize) -> Option<(usize, usize)> {
    let ne = |f: &usize| a[2 * f] != b[2 * f] || a[2 * f + 1] != b[2 * f + 1];
    Some(((from..to).find(ne)?, (from..to).rev().find(ne)?))
}

/// The largest change from one sample to the next, of either channel, in frames `from..to`.
fn largest_step(x: &[f32], from: usize, to: usize) -> f32 {
    (from.max(1)..to).flat_map(|f| [0, 1].map(|ch| (x[2 * f + ch] - x[2 * (f - 1) + ch]).abs())).fold(0.0, f32::max)
}

fn peak(x: &[f32]) -> f32 {
    x.iter().fold(0.0f32, |m, v| m.max(v.abs()))
}

fn cases(frames: &[usize]) -> Vec<(Case, &'static str)> {
    let mut v = Vec::new();
    for &(device, mode, name) in &[(WIRED_HEADPHONE, MODE_BINAURAL, "headphones"), (SPEAKER, MODE_TRANSAURAL, "the speaker")] {
        for &(mask, by) in &[(MASK_5_1, By::Level), (MASK_5_1, By::Eligible), (STEREO, By::Stereo), (acn_mask(1), By::Level)] {
            for &frames in frames {
                v.push((Case { device, mode, mask, by, frames }, name));
            }
        }
    }
    v
}

/// A tone of its own per channel, slow enough that a step would stand out:
/// 110 Hz and up, 37 Hz apart.
fn tones(t: usize, ch: usize) -> f32 {
    (t as f32 * std::f32::consts::TAU * (110.0 + 37.0 * ch as f32) / RATE as f32).sin() * 0.1
}

/// The switch thrown to plain two seconds in and back three seconds later,
/// beside the same signal played spatial from the start and plain from the
/// start.
#[test]
fn a_switch_crossfades_without_a_step_and_ends_in_the_other_rendering() {
    let _turn = serial();
    let c = ctx();
    let mut id = 1000;
    for (case, device) in cases(&[480, 960, 256]) {
        let frames = case.frames;
        let what = format!("{device}, source mask {:#x}, switched by {:?}, {frames} frames a call", case.mask, case.by);
        let calls = 8 * RATE / frames;
        let (a, b) = (2 * RATE / frames, 5 * RATE / frames);
        // The manager is held back for three calls after the switch to plain: the plain path's
        // engine does not exist then, and the source has to play on where it is.
        let late = 3;
        id += 3;
        let always = |_: usize| true;
        let s = play(c, id, &case, calls, &|_| true, &always, &tones);
        let p = play(c, id + 1, &case, calls, &|_| false, &always, &tones);
        let x = play(c, id + 2, &case, calls, &|call| call < a || call >= b, &|call| !(a..a + late).contains(&call), &tones);
        let n = calls * frames;
        assert!(peak(&s.out) > 0.05 && peak(&p.out) > 0.05, "{what}: both renderings play");
        assert!(differ(&s.out, &p.out, RATE, n).is_some(), "{what}: the two renderings differ");
        assert_eq!((s.allocs, p.allocs, x.allocs), (0, 0, 0), "{what}: allocator calls on the mixer thread");

        // To plain. The plain path's engine did not exist: the source stays spatial, value for
        // value, until the call after the manager made it.
        assert_eq!(x.engines_at_switch, Some((true, false)), "{what}: the spatial engine alone when the switch is thrown");
        let start = (a + late + 1) * frames;
        assert_eq!(differ(&x.out, &s.out, 0, start), None, "{what}: spatial until the plain path's engine is there");
        // The fade: FADE_S in whole calls. It has begun in its first call, and the plain
        // rendering is not reached before its last.
        let fade = FADE.div_ceil(frames) * frames;
        let (first, last) = differ(&x.out, &p.out, start, b * frames).expect("a fade");
        assert_eq!(first, start, "{what}: not plain yet when the fade begins");
        assert!(differ(&x.out, &s.out, start, start + frames).is_some(), "{what}: the fade begins in the call that has the engine");
        assert!(last >= start + fade - frames, "{what}: plain {} samples after the fade began, before its last call ({fade} samples)", last - start);
        // Plain from the start, value for value, once the fade and the spatial filters' tail are
        // over, to the end of the plain phase (three seconds: a stereo track on a stereo device
        // leaves the plain bed's engine in it, and plays the same values without it).
        assert!(last < start + fade + TAIL, "{what}: plain from the start, value for value, {} samples after the fade began", last - start);
        if case.mask == STEREO {
            assert!(p.direct_at_end && !s.direct_at_end, "{what}: a plain stereo track ends without the engine");
        }

        // And back. Both engines exist: the fade begins with the call that has the switch.
        let back = b * frames;
        let (first, last) = differ(&x.out, &s.out, back, n).expect("a fade back");
        assert_eq!(first, back, "{what}: not spatial yet when the fade back begins");
        assert!(differ(&x.out, &p.out, back, back + frames).is_some(), "{what}: the fade back begins in the call that has the switch");
        assert!(last >= back + fade - frames && last < back + fade + TAIL, "{what}: spatial from the start, value for value, {} samples after the fade back began", last - back);

        // No step. The largest change from one sample to the next, anywhere in the run, stays
        // what the two renderings' own is, with what a straight line between them over FADE_S
        // adds per sample. A switch without a fade would be a step of the difference between the
        // two renderings at that sample: many times that.
        let own = largest_step(&s.out, 1, n).max(largest_step(&p.out, 1, n));
        let ramp = (peak(&s.out) + peak(&p.out)) / FADE as f32;
        let got = largest_step(&x.out, 1, n);
        let hard = (start..start + fade).chain(back..back + fade).flat_map(|f| [0, 1].map(|ch| (s.out[2 * f + ch] - p.out[2 * f + ch]).abs())).fold(0.0, f32::max);
        println!("{what}: largest step {got:.6} (the renderings' own {own:.6}, the fade's line {ramp:.6}; a switch without a fade up to {hard:.6})");
        assert!(got <= own + ramp, "{what}: a step of {got}: the renderings' own is {own}, the fade's line adds {ramp}");
        assert!(hard > 4.0 * (own + ramp), "{what}: a switch without a fade would show ({hard} against {})", own + ramp);
    }
}

/// The fade itself, read off a signal both paths only scale: a constant on
/// the LFE of a 5.1 source on headphones (the spatial bed plays the LFE
/// through its gain path, the plain bed pans it). The output is then the
/// spatial gain times the weight plus the plain gain times the rest, sample
/// by sample: a straight line from one rendering to the other over FADE_S,
/// in whole calls (a call that the fade's end falls into is a straight line
/// to the end over that call).
#[test]
fn the_fade_is_a_straight_line_over_fade_s() {
    let _turn = serial();
    let c = ctx();
    let mut id = 2000;
    let amp = 0.25f32;
    let lfe = move |_: usize, ch: usize| if ch == 3 { amp } else { 0.0 };
    for frames in [480usize, 960, 256, 192] {
        let case = Case { device: WIRED_HEADPHONE, mode: MODE_BINAURAL, mask: MASK_5_1, by: By::Level, frames };
        let calls = RATE / frames;
        let (a, b) = (calls / 4, calls / 2);
        id += 3;
        let always = |_: usize| true;
        let s = play(c, id, &case, calls, &|_| true, &always, &lfe);
        let p = play(c, id + 1, &case, calls, &|_| false, &always, &lfe);
        let x = play(c, id + 2, &case, calls, &|call| call < a || call >= b, &always, &lfe);
        let n = calls * frames;
        assert_eq!(x.allocs, 0, "{frames} frames a call: allocator calls on the mixer thread");
        // What each path makes of the constant, once it is there.
        let (gs, gp) = (s.out[2 * (n - 1)] / amp, p.out[2 * (n - 1)] / amp);
        // The spatial path's delay: its first sample that is not silence.
        let d = (0..n).find(|&f| s.out[2 * f] != 0.0).expect("the LFE plays");
        println!("{frames} frames a call: the spatial path {gs} after {d} samples, the plain path {gp}");
        assert!(gs != gp || d != 0, "the two paths differ");
        // The weight of the spatial path, sample by sample: 1, down the fade from the call
        // after the switch (the plain bed's engine is made after the switch's call), 0, and up
        // the fade back from the switch's call.
        let step = frames as f32 / FADE as f32;
        let mut w = vec![1.0f32; n];
        let (mut at, mut to) = (1.0f32, 1.0f32);
        for call in 0..calls {
            if call == a + 1 {
                to = 0.0;
            }
            if call == b {
                to = 1.0;
            }
            let end = if to > at { (at + step).min(to) } else { (at - step).max(to) };
            for f in 0..frames {
                w[call * frames + f] = at + (end - at) / frames as f32 * (f + 1) as f32;
            }
            at = end;
        }
        let mut worst = 0.0f32;
        for f in d..n {
            let want = amp * (gs * w[f - d] + gp * (1.0 - w[f]));
            for ch in 0..2 {
                worst = worst.max((x.out[2 * f + ch] - want).abs());
            }
        }
        // The fade's length as the output shows it: from the first sample that is no longer
        // the spatial rendering to the last that is not yet the plain one.
        let (first, _) = differ(&x.out, &s.out, 0, b * frames).expect("a fade");
        let (_, last) = differ(&x.out, &p.out, a * frames, b * frames).expect("a fade");
        println!("   the fade: {} samples (from {first} to {last}); the largest distance from the straight line {worst:e}", last + 1 - first);
        assert!(worst < 2e-7, "{frames} frames a call: {worst} from the straight line");
        let fade = FADE.div_ceil(frames) * frames;
        assert_eq!(first, (a + 1) * frames, "{frames} frames a call: the fade begins with the call after the switch");
        // (the last sample of the line is the plain rendering itself; the spatial path's delay comes after it)
        assert_eq!(last + 1 - first, fade - 1 + d, "{frames} frames a call: the fade takes FADE_S in whole calls");
    }
}

/// White noise of its own per channel.
fn noise(t: usize, ch: usize) -> f32 {
    let mut h = (t as u32).wrapping_mul(2_654_435_761) ^ (ch as u32 + 1).wrapping_mul(0x9E37_79B9);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    ((h >> 8) as f32 / 16_777_216.0 - 0.5) * 0.2
}

/// The energy of frames `from..from + len`, both channels.
fn energy(v: &[f32], from: usize, len: usize) -> f64 {
    v[2 * from..2 * (from + len)].iter().map(|&q| (q as f64).powi(2)).sum()
}

fn db(ratio: f64) -> f64 {
    10.0 * ratio.log10()
}

/// The parts of the fade the level is taken in.
const PARTS: usize = 8;
/// The switch is thrown every this long in the level measurements.
const EVERY_S: f64 = 0.5;

/// The fades of a run `x` in which the switch was thrown every `EVERY_S`
/// (to plain first), beside the same signal spatial (`s`) and plain (`p`)
/// throughout: per direction (to plain, to spatial) and eighth of the fade,
/// the energies of x, of s and of p, summed over the switches. The first two
/// switches make the engines and are left out.
fn fade_energies(x: &[f32], s: &[f32], p: &[f32]) -> [[[f64; 3]; PARTS]; 2] {
    let every = (EVERY_S * RATE as f64) as usize;
    let part = FADE / PARTS;
    let mut e = [[[0.0f64; 3]; PARTS]; 2];
    for k in 3..x.len() / 2 / every {
        for (i, sums) in e[1 - k % 2].iter_mut().enumerate() {
            for (sum, v) in sums.iter_mut().zip([x, s, p]) {
                *sum += energy(v, k * every + i * part, part);
            }
        }
    }
    e
}

/// The level through the fade, eighth by eighth and per direction: x's
/// energy against the two renderings' energies at the fade's weights in
/// that eighth (what a fade that kept the power would give), in dB.
fn through_the_fade(x: &[f32], s: &[f32], p: &[f32]) -> [[f64; PARTS]; 2] {
    let e = fade_energies(x, s, p);
    let mut rel = [[0.0; PARTS]; 2];
    for dir in 0..2 {
        for (i, [ex, es, ep]) in e[dir].iter().enumerate() {
            // The spatial path's weight in the middle of the part.
            let mid = (i as f64 + 0.5) / PARTS as f64;
            let w = if dir == 0 { 1.0 - mid } else { mid };
            rel[dir][i] = db(ex / (w * es + (1.0 - w) * ep));
        }
    }
    rel
}

/// The same over the fade's middle half as one window (10 ms), per
/// direction: the weights go from three quarters to one quarter in it.
fn in_the_fades_middle(x: &[f32], s: &[f32], p: &[f32]) -> [f64; 2] {
    let e = fade_energies(x, s, p);
    [0, 1].map(|dir| {
        let (mut got, mut kept) = (0.0, 0.0);
        for (i, &[ex, es, ep]) in e[dir].iter().enumerate().take(3 * PARTS / 4).skip(PARTS / 4) {
            let mid = (i as f64 + 0.5) / PARTS as f64;
            let w = if dir == 0 { 1.0 - mid } else { mid };
            got += ex;
            kept += w * es + (1.0 - w) * ep;
        }
        db(got / kept)
    })
}

/// The three runs of a level measurement: spatial throughout, plain
/// throughout, and the switch thrown every `EVERY_S`.
fn switched_runs(c: &'static Ctx, id: u32, case: &Case, seconds: usize) -> [Played; 3] {
    let calls = seconds * RATE / case.frames;
    let every = (EVERY_S * RATE as f64) as usize / case.frames;
    let always = |_: usize| true;
    [
        play(c, id, case, calls, &|call| (call / every).is_multiple_of(2), &always, &noise),
        play(c, id + 1, case, calls, &|_| true, &always, &noise),
        play(c, id + 2, case, calls, &|_| false, &always, &noise),
    ]
}

const LEVEL_CASES: [(u32, i32, &str, u32, By, &str); 6] = [
    (WIRED_HEADPHONE, MODE_BINAURAL, "headphones", MASK_5_1, By::Level, "5.1"),
    (WIRED_HEADPHONE, MODE_BINAURAL, "headphones", STEREO, By::Stereo, "stereo"),
    (WIRED_HEADPHONE, MODE_BINAURAL, "headphones", 0x4000_0004, By::Level, "first-order Ambisonics"),
    (SPEAKER, MODE_TRANSAURAL, "the speaker", MASK_5_1, By::Level, "5.1"),
    (SPEAKER, MODE_TRANSAURAL, "the speaker", STEREO, By::Stereo, "stereo"),
    (SPEAKER, MODE_TRANSAURAL, "the speaker", 0x4000_0004, By::Level, "first-order Ambisonics"),
];

/// What the fade does to the level in between. The two renderings of one
/// signal are summed at weights that add up to 1: where they are the same
/// signal the level stays, where they are not the sum is quieter than
/// either (two signals that have nothing in common: 3 dB in the middle),
/// and it is never louder than the two renderings at those weights, so a
/// fade cannot reach the limiters with a signal that neither rendering
/// reaches them with. Measured on noise of its own per channel, the switch
/// thrown every half second for 40 s.
#[test]
fn the_level_through_the_fade() {
    let _turn = serial();
    let c = ctx();
    assert_eq!(acn_mask(1), 0x4000_0004);
    for (i, &(device, mode, name, mask, by, source)) in LEVEL_CASES.iter().enumerate() {
        let case = Case { device, mode, mask, by, frames: 480 };
        let [x, s, p] = switched_runs(c, 3000 + 3 * i as u32, &case, 40);
        assert_eq!((s.allocs, p.allocs, x.allocs), (0, 0, 0), "{name}, {source}: allocator calls on the mixer thread");
        let n = x.out.len() / 2;
        println!("{name}, {source}: the spatial rendering {:+.2} dB against the plain one", db(energy(&s.out, RATE, n - RATE) / energy(&p.out, RATE, n - RATE)));
        let rel = through_the_fade(&x.out, &s.out, &p.out);
        for (dir, label) in ["to plain", "to spatial"].iter().enumerate() {
            let line: String = rel[dir].iter().map(|r| format!(" {r:+.2}")).collect();
            let (least, most) = rel[dir].iter().fold((f64::MAX, f64::MIN), |(a, b), &r| (a.min(r), b.max(r)));
            println!("   {label}, the fade's eighths against the two renderings' power at those weights (dB):{line}");
            assert!(most < 0.1, "{name}, {source}, {label}: the fade is louder than the two renderings ({most:+.2} dB)");
            assert!(least > -4.5, "{name}, {source}, {label}: a hole in the fade ({least:+.2} dB)");
        }
    }
}

/// One octave around `centre` out of interleaved stereo: two band-pass
/// sections in a row (the same for everything compared).
fn octave(x: &[f32], centre: f64) -> Vec<f32> {
    let w0 = std::f64::consts::TAU * centre / RATE as f64;
    let alpha = w0.sin() / (2.0 * std::f64::consts::FRAC_1_SQRT_2 * 2.0);
    let (b0, a1, a2) = (alpha / (1.0 + alpha), -2.0 * w0.cos() / (1.0 + alpha), (1.0 - alpha) / (1.0 + alpha));
    let mut y = vec![0.0f32; x.len()];
    for ch in 0..2 {
        let mut z = [[0.0f64; 2]; 2];
        for f in 0..x.len() / 2 {
            let mut v = x[2 * f + ch] as f64;
            for z in &mut z {
                // (transposed direct form II; the numerator is b0, 0, -b0)
                let out = b0 * v + z[0];
                z[0] = z[1] - a1 * out;
                z[1] = -b0 * v - a2 * out;
                v = out;
            }
            y[2 * f + ch] = v as f32;
        }
    }
    y
}

/// A measurement, run by hand (`-- --ignored --nocapture`): the level in
/// the fade's middle half octave by octave, for the fade as it is (weights
/// w and 1 - w) and for one that would keep the power of two signals with
/// nothing in common (weights sqrt(w) and sqrt(1 - w)). The second is not
/// built: it is put together from the two renderings' outputs, and so is
/// the first beside the real one, which shows how far that stands in for
/// the real fade (the engines weigh their inputs, not their outputs). From
/// 250 Hz up: an octave filter below that answers no faster than the fade
/// lasts. The figures: `docs/design.md`, "The switch between spatial and
/// plain".
#[test]
#[ignore = "a measurement: prints the level in the fade's middle per octave"]
fn the_level_through_the_fade_per_octave() {
    let _turn = serial();
    let c = ctx();
    let centres = [250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];
    for (i, &(device, mode, name, mask, by, source)) in LEVEL_CASES.iter().enumerate() {
        let case = Case { device, mode, mask, by, frames: 480 };
        let [x, s, p] = switched_runs(c, 4000 + 3 * i as u32, &case, 40);
        // The fades put together from the two outputs: the weight of the spatial rendering
        // at each sample (down a fade from every even half second, up from every odd one).
        let every = (EVERY_S * RATE as f64) as usize;
        let n = x.out.len() / 2;
        let weight = |f: usize| -> f32 {
            let (k, at) = (f / every, f % every);
            let down = ((at + 1) as f32 / FADE as f32).min(1.0);
            if k % 2 == 1 { 1.0 - down } else if k == 0 { 1.0 } else { down }
        };
        let mixed = |law: &dyn Fn(f32) -> f32| -> Vec<f32> { (0..2 * n).map(|j| law(weight(j / 2)) * s.out[j] + law(1.0 - weight(j / 2)) * p.out[j]).collect() };
        let line = mixed(&|w| w);
        let power = mixed(&|w| w.sqrt());
        println!("{name}, {source}: the fade's middle half against the two renderings' power at those weights, dB (to plain, to spatial)");
        println!("   octave | the fade as it is | weights w, 1 - w on the outputs | weights sqrt(w), sqrt(1 - w) on the outputs");
        let row = |label: &str, v: [&[f32]; 5]| {
            let [xo, so, po, lo, wo] = v;
            let cells: String = [xo, lo, wo].iter().map(|v| in_the_fades_middle(v, so, po)).map(|[a, b]| format!(" {a:+.2}, {b:+.2} |")).collect();
            println!("   {label} |{cells}");
        };
        row("the whole band", [&x.out, &s.out, &p.out, &line, &power]);
        for &centre in &centres {
            let o = [&x.out, &s.out, &p.out, &line, &power].map(|v| octave(v, centre));
            row(&format!("{centre:>11} Hz"), [&o[0], &o[1], &o[2], &o[3], &o[4]]);
        }
    }
}
