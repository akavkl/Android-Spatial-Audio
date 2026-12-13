//! What LSA renders on a mixer thread: pass-through, parity with lsa-core's
//! own sink (Linux's Master, on speakers and on headphones), the headphones'
//! LFE, head tracking, rates and layouts, and a thread's life.
//!
//! The control block is the process's: the tests take turns (`serial`).

mod common;

use std::sync::{Arc, Mutex, MutexGuard};

use common::*;
use lsa_af::control::{self, HT_DISABLED, HT_RELATIVE_WORLD, LEVEL_MULTICHANNEL, LEVEL_NONE, MODE_BINAURAL, MODE_TRANSAURAL};
use lsa_af::engine::{self, Role};
use lsa_af::layout::{self, Layout, MONO, STEREO, acn_mask};
use lsa_af::thread::{F_ELIGIBLE, MAX_SOURCES, ThreadShared};
use lsa_core::config::Config;
use lsa_core::positions::N_POS;
use lsa_core::render::{Instance, Sink};
use lsa_core::worker::ConfigSource;

static TURN: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    TURN.lock().unwrap_or_else(|e| e.into_inner())
}

/// lsa-core's sink with one fixed configuration: Linux's plugin, minus PipeWire.
struct Fixed(Config);

impl ConfigSource for Fixed {
    fn stamps(&mut self, _: &str) -> [Option<std::time::SystemTime>; 3] {
        [None; 3]
    }
    fn load(&mut self) -> Config {
        self.0.clone()
    }
    fn status(&mut self, _: &str) {}
}

const MASK_5_1: u32 = 0x3F;

fn setup(level: i32, device: u32, mode: Option<i32>, ht: i32) -> &'static lsa_af::ctx::Ctx {
    let c = ctx();
    c.control.set_level(level);
    if let Some(m) = mode {
        c.control.set_device_mode(device, m);
    }
    c.control.set_head_tracking_mode(ht);
    c.control.set_pose([0.0; 6]);
    c
}

/// Channel c of a 5.1 noise source at frame t of cycle `call` (LFE silent when `lfe` is false).
fn noise51(seed: u32, call: usize, lfe: bool) -> impl FnMut(usize, usize, usize) -> f32 {
    move |_, c, t| {
        if c == 3 && !lfe {
            return 0.0;
        }
        let mut r = Rng(seed ^ ((call * 7919 + t) as u32).wrapping_mul(2_654_435_761) ^ (c as u32 * 97));
        r.next();
        r.next() * 0.05
    }
}

/// Cycles a thread and an lsa-core instance side by side from the same
/// start: both started over (the thread's engines by a standby, the instance
/// by `restart` after its own start, whose first design can fade in),
/// and compares the output's channels with the instance's outputs: the same
/// numbers (the thread adds each engine into a cleared buffer, so a -0.0
/// comes out as 0.0; nothing else may differ).
///
/// `plain`: calls in this range play with spatialization off (the source
/// crossfades to the plain path and back); the outputs are compared again
/// once the fade back (20 ms) and the longest filter have passed.
#[allow(clippy::too_many_arguments)]
fn side_by_side(c: &lsa_af::ctx::Ctx, t: &ThreadShared, src: &Src, mut inst: Instance, serial: u32, ins_of: &dyn Fn(usize) -> Option<usize>, out_pos: &[usize], calls: usize, frames: usize, lfe: bool, plain: std::ops::Range<usize>) {
    let stride = out_pos.len();
    let silent = vec![0.0f32; frames];
    inst.activate();
    {
        let ins = vec![silent.as_ptr(); 64];
        let mut o = vec![vec![0.0f32; frames]; N_POS];
        for _ in 0..20 {
            let outs: Vec<*mut f32> = o.iter_mut().map(|v| v.as_mut_ptr()).collect();
            inst.begin(serial as f32);
            unsafe { inst.render(&ins, &outs, frames) };
        }
    }
    inst.restart();
    t.standby();
    let mut ref_out = vec![vec![0.0f32; frames]; N_POS];
    let mut out = vec![0.0f32; frames * stride];
    let settle_calls = (2 * 960 + 1024usize).div_ceil(frames);
    for call in 0..calls {
        c.control.set_level(if plain.contains(&call) { LEVEL_NONE } else { LEVEL_MULTICHANNEL });
        cycle(t, std::slice::from_ref(src), &mut out, stride, frames, &mut noise51(7, call, lfe));
        c.manage_once();
        // The same input for the instance, planar.
        let x = unsafe { std::slice::from_raw_parts(src.slot, frames * src.ch) };
        let planar: Vec<Vec<f32>> = (0..src.ch).map(|ch| (0..frames).map(|f| x[f * src.ch + ch]).collect()).collect();
        let mut ins = vec![silent.as_ptr(); inst_inputs(&inst)];
        for (i, p) in ins.iter_mut().enumerate() {
            if let Some(ch) = ins_of(i) {
                *p = planar[ch].as_ptr();
            }
        }
        let outs: Vec<*mut f32> = ref_out.iter_mut().map(|v| v.as_mut_ptr()).collect();
        inst.begin(serial as f32);
        unsafe { inst.render(&ins, &outs, frames) };
        if !plain.is_empty() && call >= plain.start && call < plain.end + settle_calls {
            continue;
        }
        for (ch, &o) in out_pos.iter().enumerate() {
            for f in 0..frames {
                let (a, b) = (out[f * stride + ch], ref_out[o][f]);
                assert!(a == b && !a.is_nan(), "call {call}, channel {ch}, frame {f}: {a} vs {b}");
            }
        }
    }
    assert!(ref_out[out_pos[0]].iter().any(|&v| v != 0.0), "it played");
}

fn inst_inputs(_: &Instance) -> usize {
    64
}

#[test]
fn plain_stereo_on_a_stereo_device_passes_through_exactly() {
    let _turn = serial();
    let c = setup(LEVEL_NONE, SPEAKER, Some(MODE_TRANSAURAL), HT_DISABLED);
    let (frames, stride) = (256, 2);
    let t = ThreadShared::create(c, 10, 48000, frames, STEREO, (SPEAKER, ""));
    t.device_changed(&[SPEAKER], &[b""]);
    let srcs = [attach(&t, STEREO, F_ELIGIBLE)];
    settle(c, &t, &srcs, stride, frames, &[Role::PlainBed]);
    let mut out = vec![0.0f32; frames * stride];
    for call in 0..50 {
        let mut fill = |_: usize, ch: usize, f: usize| ((call * frames + f) as f32 * 0.013 + ch as f32).sin() * 0.3;
        cycle(&t, &srcs, &mut out, stride, frames, &mut fill);
        let x = unsafe { std::slice::from_raw_parts(srcs[0].slot, frames * 2) };
        assert!(out.iter().zip(x).all(|(a, b)| a == b), "call {call}: stereo plays 1:1");
    }
    t.dead.store(true, std::sync::atomic::Ordering::Release);
}

/// A plain source in the device's own layout needs no engine: its frames are
/// added straight into the output. Nor does one the pass-through only pans
/// (a mono track alone): its bus times the gains. The plain bed's engine
/// takes over for the call in which a peak reaches the limiters' threshold or
/// sources arrive that fold onto one channel (the headroom), and keeps them
/// until it has nothing left to do to them; by then what it gives back is
/// what the direct path makes, to the bit.
#[test]
fn a_plain_source_in_the_devices_layout_plays_without_the_engine() {
    let _turn = serial();
    let c = setup(LEVEL_NONE, SPEAKER, Some(MODE_TRANSAURAL), HT_DISABLED);
    let (frames, stride, rate) = (256, 2, 48000);
    let t = ThreadShared::create(c, 23, rate, frames, STEREO, (SPEAKER, ""));
    t.device_changed(&[SPEAKER], &[b""]);
    let srcs = [attach(&t, STEREO, F_ELIGIBLE), attach(&t, MONO, 0)];
    settle(c, &t, &srcs, stride, frames, &[Role::PlainBed]);
    let stereo = [Src { k: srcs[0].k, slot: srcs[0].slot, ch: srcs[0].ch, flags: srcs[0].flags }];
    let both = [
        Src { k: srcs[0].k, slot: srcs[0].slot, ch: srcs[0].ch, flags: srcs[0].flags },
        Src { k: srcs[1].k, slot: srcs[1].slot, ch: srcs[1].ch, flags: srcs[1].flags },
    ];
    let mut out = vec![0.0f32; frames * stride];
    let exact = |out: &[f32], s: &Src| out.iter().zip(unsafe { std::slice::from_raw_parts(s.slot, frames * 2) }).all(|(a, b)| a == b);
    let tone = |call: usize, amp: f32| move |_: usize, ch: usize, f: usize| ((call * frames + f) as f32 * 0.013 + ch as f32).sin() * amp;
    // The engine keeps the plain bed for 2 s after its last work (`PLAIN_SETTLE_S`), and has
    // work for as long as its headroom remembers sources that fold (2 s: lsa-core's HOLD_S).
    let two_s = 2 * rate as usize / frames + 2;
    let four_s = 2 * two_s;

    // (`settle` played the mono source too, which folds onto the pair)
    for call in 0..four_s {
        cycle(&t, &stereo, &mut out, stride, frames, &mut tone(call, 0.3));
    }
    // Alone and quiet: direct, 1:1.
    for call in 0..20 {
        cycle(&t, &stereo, &mut out, stride, frames, &mut tone(call, 0.3));
        assert!(t.plain_direct() && exact(&out, &stereo[0]), "call {call}: direct and 1:1");
    }
    // A peak above the limiters' threshold: the engine, which limits it.
    cycle(&t, &stereo, &mut out, stride, frames, &mut tone(20, 1.5));
    assert!(!t.plain_direct(), "the loud call goes through the engine");
    let peak = out.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    assert!(peak < 1.0 && !exact(&out, &stereo[0]), "limited: peak {peak}");
    // Quiet again: the engine keeps the source while its limiter recovers, and
    // is exact again well before the source goes back to the direct path.
    let mut back = None;
    for call in 21..21 + two_s + 20 {
        cycle(&t, &stereo, &mut out, stride, frames, &mut tone(call, 0.3));
        if t.plain_direct() && back.is_none() {
            back = Some(call - 21);
        }
        // (the limiter's attenuation decays with an 80 ms time constant: below what an f32
        // gain of 1 can show within 1.4 s, whatever the peak was)
        if call - 21 > 3 * rate as usize / frames / 2 {
            assert!(exact(&out, &stereo[0]), "call {call}: 1:1 from 1.5 s after the peak (direct: {})", t.plain_direct());
        }
    }
    let back = back.expect("the direct path comes back");
    assert!(back >= two_s - 3 && back <= two_s + 1, "direct again after {back} calls (2 s are {two_s})");
    // A mono source beside it has to be panned: the engine has both from that call on.
    cycle(&t, &both, &mut out, stride, frames, &mut tone(0, 0.2));
    assert!(!t.plain_direct(), "a source the device has no channel for takes the engine");
    assert!(!exact(&out, &both[0]), "the mono source is in the output too");

    // The mono source alone needs only its panning gains, and nothing folds onto the pair: the
    // engine while it still remembers the pair (its headroom), then no engine, and the same
    // frames come out to the bit. The same block every call, so the two can be compared.
    let mono = [Src { k: srcs[1].k, slot: srcs[1].slot, ch: srcs[1].ch, flags: srcs[1].flags }];
    let mut by_engine = Vec::new();
    for call in 0..four_s + 40 {
        cycle(&t, &mono, &mut out, stride, frames, &mut tone(7, 0.25));
        if call == four_s - 20 {
            assert!(!t.plain_direct(), "the engine has the mono source until it has forgotten the pair");
            by_engine = out.clone();
        }
        if call > four_s + 2 {
            assert!(t.plain_direct(), "call {call}: the mono source alone plays without the engine");
            assert!(out.iter().zip(&by_engine).all(|(a, b)| a.to_bits() == b.to_bits()), "call {call}: as the engine made it");
        }
    }
    let x = unsafe { std::slice::from_raw_parts(mono[0].slot, frames) };
    let g = out[2 * 100] / x[100];
    assert!((g - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-3 && out[2 * 100] == out[2 * 100 + 1], "the centre on both channels, gain {g}");
    // Two mono sources share the centre's bus: still no engine, their sum times the gain.
    let second = attach(&t, MONO, 0);
    let two = [
        Src { k: srcs[1].k, slot: srcs[1].slot, ch: srcs[1].ch, flags: srcs[1].flags },
        Src { k: second.k, slot: second.slot, ch: second.ch, flags: second.flags },
    ];
    cycle(&t, &two, &mut out, stride, frames, &mut |i: usize, _: usize, f: usize| (f as f32 * (0.02 + 0.01 * i as f32)).sin() * 0.2);
    assert!(t.plain_direct(), "two mono sources: no engine");
    let (a, b) = unsafe { (std::slice::from_raw_parts(two[0].slot, frames), std::slice::from_raw_parts(two[1].slot, frames)) };
    for f in 0..frames {
        let want = g * (a[f] + b[f]);
        assert!(out[2 * f] == want && out[2 * f + 1] == want, "frame {f}: {} against {want}", out[2 * f]);
    }
    t.dead.store(true, std::sync::atomic::Ordering::Release);
}

/// The buses are never cleared: the first source to reach a channel stores
/// its samples, the next ones add theirs, and a source that stops leaves
/// nothing behind (a call length that is no multiple of the mixing's blocks).
#[test]
fn sources_that_share_a_bus_add_up_and_leave_nothing_behind() {
    let _turn = serial();
    let c = setup(LEVEL_NONE, SPEAKER, Some(MODE_TRANSAURAL), HT_DISABLED);
    let (frames, stride) = (250, 2);
    let t = ThreadShared::create(c, 19, 48000, frames, STEREO, (SPEAKER, ""));
    t.device_changed(&[SPEAKER], &[b""]);
    let srcs = [attach(&t, STEREO, F_ELIGIBLE), attach(&t, STEREO, 0)];
    settle(c, &t, &srcs, stride, frames, &[Role::PlainBed]);
    let mut out = vec![0.0f32; frames * stride];
    for call in 0..60 {
        // Both, the first alone, the second alone, both again.
        let on: &[usize] = match call / 15 {
            0 | 3 => &[0, 1],
            1 => &[0],
            _ => &[1],
        };
        let playing: Vec<Src> = on.iter().map(|&i| Src { k: srcs[i].k, slot: srcs[i].slot, ch: srcs[i].ch, flags: srcs[i].flags }).collect();
        let mut fill = |i: usize, ch: usize, f: usize| ((call * frames + f) as f32 * (0.013 + 0.004 * on[i] as f32) + ch as f32).sin() * 0.2;
        cycle(&t, &playing, &mut out, stride, frames, &mut fill);
        for (k, got) in out.iter().enumerate() {
            let want: f32 = playing.iter().map(|s| unsafe { *s.slot.add(k) }).sum();
            assert!(*got == want, "call {call}, sample {k}: {got} for {want}");
        }
    }
    t.dead.store(true, std::sync::atomic::Ordering::Release);
}

#[test]
fn a_spatial_bed_on_speakers_renders_as_linuxs_master() {
    let _turn = serial();
    let c = setup(LEVEL_MULTICHANNEL, SPEAKER, Some(MODE_TRANSAURAL), HT_DISABLED);
    let (frames, rate) = (480, 48000);
    let t = ThreadShared::create(c, 11, rate, frames, STEREO, (SPEAKER, ""));
    t.device_changed(&[SPEAKER], &[b""]);
    let src = attach(&t, MASK_5_1, F_ELIGIBLE);
    settle(c, &t, std::slice::from_ref(&src), 2, frames, &[Role::SpatialBed]);
    assert_eq!(t.engine_sink(Role::SpatialBed), Some(Sink::Master));
    let cfg = engine::config_for(c, &t.facts(), &c.settings(), Role::SpatialBed);
    assert_eq!(cfg.mode, lsa_core::config::Mode::Speakers);
    let serial = cfg.serial;
    let inst = Instance::new(Sink::Master, rate, Box::new(Fixed(cfg))).unwrap();
    let Some(Layout::Positional { pos, .. }) = layout::parse(MASK_5_1) else { panic!() };
    let of = move |i: usize| pos[..6].iter().position(|&p| p as usize == i);
    side_by_side(c, &t, &src, inst, serial, &of, &[0, 1], 60, frames, true, 0..0);
    t.dead.store(true, std::sync::atomic::Ordering::Release);
}

/// Headphones. A tracked head facing the stage: Linux's headphones, bit for
/// bit: the Master's per-position filters, the LFE on both ears through its
/// gain path. Head tracking off: the Master with its mirrored positions
/// folded (`Config::mirror_pairs`, which lsa-core's own tests hold to Linux's
/// headphones within -100 dB), bit for bit.
#[test]
fn a_spatial_bed_on_headphones_renders_as_linuxs_master() {
    let _turn = serial();
    for (id, ht) in [(12, HT_RELATIVE_WORLD), (112, HT_DISABLED)] {
        let c = setup(LEVEL_MULTICHANNEL, WIRED_HEADPHONE, Some(MODE_BINAURAL), ht);
        let (frames, rate) = (480, 48000);
        let t = ThreadShared::create(c, id, rate, frames, STEREO, (WIRED_HEADPHONE, ""));
        t.device_changed(&[WIRED_HEADPHONE], &[b""]);
        let src = attach(&t, MASK_5_1, F_ELIGIBLE);
        settle(c, &t, std::slice::from_ref(&src), 2, frames, &[Role::SpatialBed]);
        assert_eq!(t.engine_sink(Role::SpatialBed), Some(Sink::Master));
        assert_eq!(t.engine_sink(Role::PlainBed), None, "the LFE needs no engine of its own");
        let mut cfg = engine::config_for(c, &t.facts(), &c.settings(), Role::SpatialBed);
        let tracked = ht == HT_RELATIVE_WORLD;
        assert!(cfg.mode == lsa_core::config::Mode::Headphones && cfg.listener_turns == tracked && cfg.mirror_pairs != tracked);
        let serial = cfg.serial;
        // Linux's Master as Linux runs it: its filters stay where they are.
        cfg.listener_turns = false;
        let inst = Instance::new(Sink::Master, rate, Box::new(Fixed(cfg))).unwrap();
        let Some(Layout::Positional { pos, .. }) = layout::parse(MASK_5_1) else { panic!() };
        let of = move |i: usize| pos[..6].iter().position(|&p| p as usize == i);
        side_by_side(c, &t, &src, inst, serial, &of, &[0, 1], 90, frames, true, 30..36);
        t.dead.store(true, std::sync::atomic::Ordering::Release);
    }
}

#[test]
fn headphones_play_lfe_on_both_ears_at_minus_6_db_with_the_filters_margin() {
    let _turn = serial();
    let c = setup(LEVEL_MULTICHANNEL, WIRED_HEADPHONE, Some(MODE_BINAURAL), HT_DISABLED);
    let (frames, rate) = (480, 48000);
    let t = ThreadShared::create(c, 13, rate, frames, STEREO, (WIRED_HEADPHONE, ""));
    t.device_changed(&[WIRED_HEADPHONE], &[b""]);
    let srcs = [attach(&t, MASK_5_1, F_ELIGIBLE)];
    settle(c, &t, &srcs, 2, frames, &[Role::SpatialBed]);
    t.standby();
    // The Master's gain path waits the filters' onset margin, so the LFE stays with them.
    let delay = lsa_core::hrtf::ONSET_MARGIN_SAMPLES as usize;
    let lfe_at = |call: usize, f: usize| -> f32 {
        let n = (call * frames + f) as isize - delay as isize;
        if n < 0 { 0.0 } else { (n as f32 * 0.0031).sin() * 0.4 }
    };
    let mut out = vec![0.0f32; frames * 2];
    for call in 0..30 {
        let mut fill = |_: usize, ch: usize, f: usize| if ch == 3 { ((call * frames + f) as f32 * 0.0031).sin() * 0.4 } else { 0.0 };
        cycle(&t, &srcs, &mut out, 2, frames, &mut fill);
        c.manage_once();
        for f in 0..frames {
            let want = 0.5 * lfe_at(call, f);
            assert!(out[2 * f] == want && out[2 * f + 1] == want, "call {call} frame {f}: {} {} vs {want}", out[2 * f], out[2 * f + 1]);
        }
    }
    t.dead.store(true, std::sync::atomic::Ordering::Release);
}

#[test]
fn a_head_turned_left_hears_the_centre_on_the_right() {
    let _turn = serial();
    let c = setup(LEVEL_MULTICHANNEL, WIRED_HEADPHONE, Some(MODE_BINAURAL), HT_RELATIVE_WORLD);
    let (frames, rate) = (480, 48000);
    let t = ThreadShared::create(c, 14, rate, frames, STEREO, (WIRED_HEADPHONE, ""));
    t.device_changed(&[WIRED_HEADPHONE], &[b""]);
    let srcs = [attach(&t, MASK_5_1, F_ELIGIBLE)];
    settle(c, &t, &srcs, 2, frames, &[Role::SpatialBed]);
    let mut out = vec![0.0f32; frames * 2];
    let mut energy = |c: &lsa_af::ctx::Ctx, yaw: f32| -> (f64, f64) {
        // Head-to-stage: a head turned left by `yaw` maps the stage by Rz(-yaw).
        c.control.set_pose([0.0, 0.0, 0.0, 0.0, 0.0, -yaw]);
        let (mut l, mut r) = (0.0, 0.0);
        for call in 0..40 {
            let mut fill = |_: usize, ch: usize, f: usize| if ch == 2 { (((call * frames + f) as u32).wrapping_mul(2_654_435_761) >> 8) as f32 / 16_777_216.0 - 0.5 } else { 0.0 };
            cycle(&t, &srcs, &mut out, 2, frames, &mut fill);
            if call >= 10 {
                for f in 0..frames {
                    l += (out[2 * f] as f64).powi(2);
                    r += (out[2 * f + 1] as f64).powi(2);
                }
            }
        }
        (l, r)
    };
    let (l0, r0) = energy(c, 0.0);
    let rest_db = 10.0 * (r0 / l0).log10();
    assert!(rest_db.abs() < 1.0, "at rest the centre is in the middle: R/L {rest_db:.2} dB");
    let (l1, r1) = energy(c, std::f32::consts::FRAC_PI_3);
    let left_db = 10.0 * (r1 / l1).log10();
    assert!(left_db > 3.0, "turned left 60 degrees: R/L {left_db:.2} dB");
    let (l2, r2) = energy(c, -std::f32::consts::FRAC_PI_3);
    let right_db = 10.0 * (r2 / l2).log10();
    assert!(right_db < -3.0, "turned right 60 degrees: R/L {right_db:.2} dB");
    t.dead.store(true, std::sync::atomic::Ordering::Release);
}

/// A head tracker's poses never stand still: the bed's filters are made
/// again only when the head has turned a quarter of a degree from the
/// rotation they were made for.
#[test]
fn a_head_that_barely_moves_keeps_its_filters() {
    let _turn = serial();
    let c = setup(LEVEL_MULTICHANNEL, WIRED_HEADPHONE, Some(MODE_BINAURAL), HT_RELATIVE_WORLD);
    let (frames, rate) = (480, 48000);
    let t = ThreadShared::create(c, 15, rate, frames, STEREO, (WIRED_HEADPHONE, ""));
    t.device_changed(&[WIRED_HEADPHONE], &[b""]);
    let srcs = [attach(&t, MASK_5_1, F_ELIGIBLE)];
    settle(c, &t, &srcs, 2, frames, &[Role::SpatialBed]);
    let mut out = vec![0.0f32; frames * 2];
    // The same block every call (a whole number of periods): once the filters have run in,
    // every call's output is the same while the filters are.
    let mut play = |c: &lsa_af::ctx::Ctx, yaw: f32| -> Vec<f32> {
        c.control.set_pose([0.0, 0.0, 0.0, 0.0, 0.0, -yaw]);
        for _ in 0..12 {
            let mut fill = |_: usize, ch: usize, f: usize| if ch == 2 { (f as f32 * std::f32::consts::TAU * 7.0 / frames as f32).sin() * 0.2 } else { 0.0 };
            cycle(&t, &srcs, &mut out, 2, frames, &mut fill);
        }
        out.clone()
    };
    let at = play(c, 0.3);
    assert!(at.iter().any(|&v| v != 0.0));
    let jitter = play(c, 0.3 + 0.001); // 0.06 degrees
    assert!(jitter.iter().zip(&at).all(|(a, b)| a.to_bits() == b.to_bits()), "0.06 degrees: the same filters");
    let moved = play(c, 0.3 + 0.02); // 1.1 degrees
    assert!(moved.iter().zip(&at).any(|(a, b)| a != b), "1.1 degrees: new filters");
    // Steps that add up are followed: 0.06 degrees a time from where the filters were made.
    let mut last = moved.clone();
    let mut changes = 0;
    for k in 1..=10 {
        let now = play(c, 0.32 + 0.001 * k as f32);
        changes += usize::from(now.iter().zip(&last).any(|(a, b)| a != b));
        last = now;
    }
    assert!((1..=3).contains(&changes), "0.6 degrees in ten steps: the filters follow in steps of a quarter degree ({changes} changes)");
    t.dead.store(true, std::sync::atomic::Ordering::Release);
}

#[test]
fn every_rate_and_layout_plays() {
    let _turn = serial();
    let c = setup(LEVEL_NONE, SPEAKER, Some(MODE_TRANSAURAL), HT_DISABLED);
    let masks = [MONO, STEREO, MASK_5_1, 0x2D63F, (1 << 26) - 1, acn_mask(0), acn_mask(1), acn_mask(3), acn_mask(7)];
    for (i, &rate) in [16000u32, 44100, 48000, 96000, 192000].iter().enumerate() {
        let frames = (rate / 100) as usize;
        // A 7.1.4 output as well as stereo.
        for &(out_mask, stride) in &[(STEREO, 2usize), (0x2D63F, 12)] {
            let t = ThreadShared::create(c, 20 + i as u32, rate, frames, out_mask, (SPEAKER, ""));
            t.device_changed(&[SPEAKER], &[b""]);
            let srcs: Vec<Src> = masks.iter().map(|&m| attach(&t, m, 0)).collect();
            settle(c, &t, &srcs, stride, frames, &[Role::PlainBed, Role::PlainAcn]);
            let mut out = vec![0.0f32; frames * stride];
            let mut rng = Rng(rate);
            let mut e = 0.0f64;
            for _ in 0..20 {
                cycle(&t, &srcs, &mut out, stride, frames, &mut |_, _, _| rng.next() * 0.05);
                assert!(out.iter().all(|v| v.is_finite()), "{rate} Hz");
                e += out.iter().map(|&v| (v as f64).powi(2)).sum::<f64>();
            }
            assert!(e > 0.0, "{rate} Hz, output mask {out_mask:#x}: silent");
            t.dead.store(true, std::sync::atomic::Ordering::Release);
            c.manage_once();
        }
    }
}

#[test]
fn a_threads_life() {
    let _turn = serial();
    let c = setup(LEVEL_NONE, SPEAKER, Some(MODE_TRANSAURAL), HT_DISABLED);
    let t = ThreadShared::create(c, 30, 48000, 240, STEREO, (SPEAKER, ""));
    assert!(t.attach(0x8000_0003, false).is_none(), "an index mask: the stock path");
    let all: Vec<(usize, *mut f32)> = (0..MAX_SOURCES).map(|_| t.attach(MASK_5_1, true).expect("a slot")).collect();
    assert!(t.attach(STEREO, false).is_none(), "every slot taken");
    let mut out = vec![0.0f32; 480];
    unsafe { t.render(240, out.as_mut_ptr(), 2) };
    for &(k, _) in &all {
        t.detach(k);
    }
    c.manage_once();
    assert!(t.settled(), "the slots are freed once the mixer thread is out");
    assert!(t.attach(STEREO, false).is_some(), "slots come back");
    // Destroyed: its engines and slots are freed on the manager, and it leaves the list.
    let weak = Arc::downgrade(&t);
    t.dead.store(true, std::sync::atomic::Ordering::Release);
    drop(t);
    c.manage_once();
    assert!(weak.upgrade().is_none(), "the thread is gone");
    let _ = control::LEVEL_NONE;
}

#[test]
fn engines_are_made_when_sources_attach_before_they_play() {
    let _turn = serial();
    let c = setup(LEVEL_MULTICHANNEL, WIRED_HEADPHONE, Some(MODE_BINAURAL), HT_DISABLED);
    let t = ThreadShared::create(c, 40, 48000, 480, STEREO, (WIRED_HEADPHONE, ""));
    let _bed = attach(&t, MASK_5_1, F_ELIGIBLE);
    let _plain = attach(&t, STEREO, 0);
    c.manage_once();
    // No render yet: the spatial bed (the Master, on headphones too), and the plain bed (the
    // stereo track).
    assert_eq!(t.engine_sink(Role::SpatialBed), Some(Sink::Master));
    assert_eq!(t.engine_sink(Role::PlainBed), Some(Sink::Master));
    assert_eq!(t.engine_sink(Role::SpatialAcn), None);
    t.dead.store(true, std::sync::atomic::Ordering::Release);
}
