//! An object source through a thread (`objects.rs`, `Role::Objects`): a
//! decoder's objects, taken in as they are and rendered for the device.
//!
//! What holds:
//! - the objects are heard from where their commits put them: on headphones
//!   an object on the left is louder in the left ear, one on the right in
//!   the right, and a commit that moves it is heard from the tile its frame
//!   is due at;
//! - a bed channel's commit names its speaker, and plays from where LSA has it;
//! - the source's gain is the output's, and objects that take over come in
//!   over `GAIN_S`;
//! - that gain comes ahead of the limiter: objects above full scale, turned
//!   down below it, are not limited;
//! - without spatialization for the device, or before the objects' engine
//!   is there, the feed says so and nothing of the objects plays;
//! - the mixer thread's calls allocate nothing, and the units' planes are
//!   read where they lie: no slot, no bus.

mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};

use common::*;
use lsa_af::control::{HT_DISABLED, LEVEL_MULTICHANNEL, LEVEL_NONE, MODE_BINAURAL, MODE_TRANSAURAL};
use lsa_af::ctx::Ctx;
use lsa_af::engine::Role;
use lsa_af::layout::STEREO;
use lsa_af::objects::{ObjectCommit, ObjectSegment};
use lsa_af::thread::ThreadShared;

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

const RATE: usize = 48000;
/// A decoder's unit: an E-AC-3 access unit.
const UNIT: usize = 1536;
const PLANES: usize = 3;
const LFE: usize = 2;

/// A stream of units: two objects of noise (each its own) and a silent LFE
/// plane, and each unit's commits.
struct Stream {
    units: Vec<Vec<f32>>,
    commits: Vec<Vec<ObjectCommit>>,
}

fn stream(units: usize, commits: &dyn Fn(usize) -> Vec<ObjectCommit>, level: [f32; 2]) -> Stream {
    let mut rng = [Rng(1), Rng(77)];
    let planes = (0..units)
        .map(|_| {
            let mut u = vec![0.0f32; PLANES * UNIT];
            for (k, r) in rng.iter_mut().enumerate() {
                for v in &mut u[k * UNIT..(k + 1) * UNIT] {
                    *v = level[k] * r.next();
                }
            }
            u
        })
        .collect();
    Stream { units: planes, commits: (0..units).map(commits).collect() }
}

/// The pieces of `s` that the cycle of `frames` from the stream's frame `at` plays.
fn pieces(s: &Stream, at: usize, frames: usize) -> Vec<ObjectSegment> {
    let mut v = Vec::new();
    let (mut at, mut left) = (at, frames);
    while left > 0 && at / UNIT < s.units.len() {
        let (u, first) = (at / UNIT, at % UNIT);
        let n = left.min(UNIT - first);
        v.push(ObjectSegment {
            planes: s.units[u].as_ptr(),
            commits: s.commits[u].as_ptr(),
            plane_stride: UNIT as u32,
            first: first as u32,
            frames: n as u32,
            n_commits: s.commits[u].len() as u32,
            objects: 2,
            lfe: LFE as u16,
        });
        at += n;
        left -= n;
    }
    v
}

fn at(object: u16, frame: u32, x: f32, y: f32, z: f32, gain: f32) -> ObjectCommit {
    ObjectCommit { frame, object, speaker: 0, reserved: 0, x, y, z, gain, ramp: 0 }
}

fn setup(c: &'static Ctx, id: u32, device: u32, mode: i32, frames: usize) -> std::sync::Arc<ThreadShared> {
    c.control.set_level(LEVEL_MULTICHANNEL);
    c.control.set_stereo(false);
    c.control.set_device_mode(device, mode);
    c.control.set_head_tracking_mode(HT_DISABLED);
    c.control.set_pose([0.0; 6]);
    let t = ThreadShared::create(c, id, RATE as u32, frames, STEREO, (device, ""));
    t.device_changed(&[device], &[b""]);
    assert!(t.objects_attach());
    assert!(!t.objects_attach(), "one object source a thread");
    // The manager makes the objects' engine for an attached source.
    settle(c, &t, &[], 2, frames, &[Role::Objects]);
    t.standby();
    // The engine's first calls after a standby bring its design in (a
    // crossfade from whatever it stood at): a silent unit played through
    // them, then a cycle without pieces, and every run starts alike.
    let silent = vec![0.0f32; PLANES * UNIT];
    let mut out = vec![0.0f32; frames * 2];
    for call in 0..12 {
        let seg = ObjectSegment {
            planes: silent.as_ptr(),
            commits: std::ptr::null(),
            plane_stride: UNIT as u32,
            first: 0,
            frames: frames as u32,
            n_commits: 0,
            objects: 2,
            lfe: LFE as u16,
        };
        assert!(unsafe { t.objects_feed(&[seg], 1.0, false) }, "call {call}");
        unsafe { t.render(frames, out.as_mut_ptr(), 2) };
    }
    unsafe { t.render(frames, out.as_mut_ptr(), 2) };
    t
}

/// Plays `s` from its first frame in cycles of `frames`; returns the
/// interleaved stereo output and the allocator calls inside the mixer
/// thread's calls.
fn play(t: &ThreadShared, s: &Stream, frames: usize, gain: f32, fade: bool) -> (Vec<f32>, usize) {
    let calls = s.units.len() * UNIT / frames;
    let mut all = Vec::with_capacity(calls * frames * 2);
    let mut out = vec![0.0f32; frames * 2];
    let mut allocs = 0;
    for call in 0..calls {
        let segs = pieces(s, call * frames, frames);
        out.fill(0.0);
        allocs += counted(|| {
            assert!(unsafe { t.objects_feed(&segs, gain, fade) }, "call {call}: the objects are not played");
            unsafe { t.render(frames, out.as_mut_ptr(), 2) };
        });
        all.extend_from_slice(&out);
    }
    (all, allocs)
}

/// The energy of the left and of the right channel over the frames `range`.
fn ears(out: &[f32], range: std::ops::Range<usize>) -> (f64, f64) {
    out[range.start * 2..range.end * 2].as_chunks::<2>().0.iter().fold((0.0, 0.0), |(l, r), f| (l + (f[0] as f64).powi(2), r + (f[1] as f64).powi(2)))
}

fn db(ratio: f64) -> f64 {
    10.0 * ratio.log10()
}

/// On headphones an object is heard from where its commits put it, in
/// cycles of 480 and of 960 over units of 1536: on the left first, then,
/// from a commit in the stream's ninth unit, on the right.
#[test]
fn an_object_is_heard_from_where_its_commits_put_it() {
    let _turn = serial();
    let c = ctx();
    for (id, frames) in [(41u32, 480usize), (42, 960)] {
        let t = setup(c, id, WIRED_HEADPHONE, MODE_BINAURAL, frames);
        // Object 0 hard left, object 1 silent (its gain is 0); in unit 8, at
        // frame 300, object 0 goes hard right.
        let s = stream(
            16,
            &|u| match u {
                0 => vec![at(0, 0, -1.0, 0.0, 0.0, 1.0), at(1, 0, 0.0, 0.0, -1.0, 0.0)],
                8 => vec![at(0, 300, 1.0, 0.0, 0.0, 1.0)],
                _ => vec![],
            },
            [0.5, 0.5],
        );
        let (out, allocs) = play(&t, &s, frames, 1.0, false);
        assert_eq!(allocs, 0, "{frames} frames: allocator calls in the mixer thread's calls");
        assert!(out.iter().all(|v| v.is_finite()));
        let moved = 8 * UNIT + 300;
        // (the engine's latency and filters, and the commit's tile: well clear of the move)
        let (l, r) = ears(&out, 4 * UNIT..moved - 512);
        assert!(l > 0.0 && db(l / r) > 6.0, "{frames} frames: on the left, the left ear is {:.1} dB above the right", db(l / r));
        let (l, r) = ears(&out, moved + 4096..15 * UNIT);
        assert!(r > 0.0 && db(r / l) > 6.0, "{frames} frames: on the right, the right ear is {:.1} dB above the left", db(r / l));
        println!("{frames} frames a cycle: left {:.1} dB, then right {:.1} dB", db(ears(&out, 4 * UNIT..moved - 512).0 / ears(&out, 4 * UNIT..moved - 512).1), db(r / l));
        t.objects_detach();
        t.release_all();
    }
}

/// A bed channel's commit names its speaker; the source's gain is the
/// output's; objects that take over come in from nothing; and a thread that
/// plays into a speaker renders them too.
#[test]
fn a_bed_channel_a_gain_and_a_speaker() {
    let _turn = serial();
    let c = ctx();
    const FRAMES: usize = 960;
    let bed = |u: usize| match u {
        // Object 0 is the side-right speaker (code 5), object 1 silent.
        0 => vec![ObjectCommit { frame: 0, object: 0, speaker: 5, reserved: 0, x: 0.0, y: 0.0, z: 0.0, gain: 1.0, ramp: 0 }, at(1, 0, 0.0, 0.0, -1.0, 0.0)],
        _ => vec![],
    };
    // (a level the limiter leaves alone at full gain: it comes behind the gain)
    let s = stream(10, &bed, [0.25, 0.25]);
    let t = setup(c, 43, WIRED_HEADPHONE, MODE_BINAURAL, FRAMES);
    let (full, _) = play(&t, &s, FRAMES, 1.0, false);
    let (l, r) = ears(&full, 3 * UNIT..9 * UNIT);
    assert!(db(r / l) > 6.0, "the side-right speaker: the right ear is {:.1} dB above the left", db(r / l));
    assert!(full.iter().all(|v| v.abs() < 0.9), "the full gain stays below the limiter's threshold");
    t.objects_detach();
    t.release_all();
    // The same stream at half the gain: half the output, sample for sample.
    let t = setup(c, 44, WIRED_HEADPHONE, MODE_BINAURAL, FRAMES);
    let (half, _) = play(&t, &s, FRAMES, 0.5, false);
    let worst = full.iter().zip(&half).map(|(a, b)| (a * 0.5 - b).abs()).fold(0.0f32, f32::max);
    assert!(worst < 1e-6, "half the gain is half the output: {worst} apart");
    t.objects_detach();
    t.release_all();
    // Taking over: nothing at the first frame, the full output after GAIN_S.
    let t = setup(c, 45, WIRED_HEADPHONE, MODE_BINAURAL, FRAMES);
    let (faded, _) = play(&t, &s, FRAMES, 1.0, true);
    let fade = (lsa_af::objects::GAIN_S * RATE as f32) as usize;
    let (a, b) = (ears(&faded, 0..fade / 4), ears(&full, 0..fade / 4));
    assert!(a.0 + a.1 < 0.2 * (b.0 + b.1), "the first quarter of the fade is quiet");
    let worst = full[fade * 2..].iter().zip(&faded[fade * 2..]).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
    assert!(worst < 1e-6, "after the fade it is the same output: {worst} apart");
    t.objects_detach();
    t.release_all();
    // A speaker: the objects play, and nothing is allocated.
    let t = setup(c, 46, SPEAKER, MODE_TRANSAURAL, FRAMES);
    let (out, allocs) = play(&t, &s, FRAMES, 1.0, false);
    let (l, r) = ears(&out, 3 * UNIT..9 * UNIT);
    assert!(l + r > 0.0 && out.iter().all(|v| v.is_finite()), "the speaker plays the objects");
    assert_eq!(allocs, 0);
    t.objects_detach();
    t.release_all();
}

/// The source's gain comes ahead of the engine's limiter: objects that peak
/// far above full scale (a decoder's, at its presentation level) and are
/// turned down below it are the quiet ones scaled, sample for sample. With
/// the gain behind the limiter they were limited at any volume (heard on the
/// phone, 2026-12-15).
#[test]
fn a_loud_source_turned_down_is_not_limited() {
    let _turn = serial();
    let c = ctx();
    const FRAMES: usize = 480;
    const GAIN: f32 = 0.005;
    let commits = |u: usize| match u {
        0 => vec![at(0, 0, -1.0, 0.0, 0.0, 1.0), at(1, 0, 1.0, 0.0, 0.0, 1.0)],
        _ => vec![],
    };
    let run = |id: u32, level: f32| {
        let t = setup(c, id, WIRED_HEADPHONE, MODE_BINAURAL, FRAMES);
        let (out, _) = play(&t, &stream(10, &commits, [level, level]), FRAMES, GAIN, false);
        t.objects_detach();
        t.release_all();
        out
    };
    let (quiet, loud) = (run(48, 0.0625), run(49, 8.0));
    let peak = loud.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    assert!(peak / GAIN > 2.0 && peak < 0.9, "above full scale before the gain ({}), below it after ({peak})", peak / GAIN);
    let worst = quiet.iter().zip(&loud).map(|(a, b)| (a * 128.0 - b).abs()).fold(0.0f32, f32::max);
    assert!(worst < 1e-4 * peak, "the loud source is the quiet one scaled: {worst} apart, peak {peak}");
}

/// Without spatialization for the device the feed says that the objects are
/// not played, and nothing of them is; nor before their engine is there.
#[test]
fn the_feed_says_when_the_objects_are_not_played() {
    let _turn = serial();
    let c = ctx();
    const FRAMES: usize = 480;
    let s = stream(4, &|u| if u == 0 { vec![at(0, 0, -1.0, 0.0, 0.0, 1.0), at(1, 0, 1.0, 0.0, 0.0, 1.0)] } else { vec![] }, [0.5, 0.5]);
    let t = setup(c, 47, WIRED_HEADPHONE, MODE_BINAURAL, FRAMES);
    c.control.set_level(LEVEL_NONE);
    let mut out = vec![0.0f32; FRAMES * 2];
    for call in 0..8 {
        let segs = pieces(&s, call * FRAMES, FRAMES);
        assert!(!unsafe { t.objects_feed(&segs, 1.0, false) }, "spatialization is off");
        unsafe { t.render(FRAMES, out.as_mut_ptr(), 2) };
    }
    assert!(out.iter().all(|v| *v == 0.0), "nothing of the objects plays");
    c.control.set_level(LEVEL_MULTICHANNEL);
    t.objects_detach();
    t.release_all();
    // A thread whose object source was attached a moment ago: no engine yet.
    let t = ThreadShared::create(c, 48, RATE as u32, FRAMES, STEREO, (WIRED_HEADPHONE, ""));
    t.device_changed(&[WIRED_HEADPHONE], &[b""]);
    assert!(t.objects_attach());
    let segs = pieces(&s, 0, FRAMES);
    assert!(!unsafe { t.objects_feed(&segs, 1.0, false) }, "the engine is not there yet");
    assert!(!unsafe { t.objects_feed(&[], 1.0, false) }, "no pieces");
    t.objects_detach();
    t.release_all();
}
