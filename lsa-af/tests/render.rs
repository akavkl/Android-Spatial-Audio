//! What LSA renders on a mixer thread: pass-through, parity with lsa-core's
//! own sinks (Linux's Master and Master Objects), the headphones' LFE path,
//! head tracking, rates and layouts, and a thread's life.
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
use lsa_core::geometry::unit;
use lsa_core::positions::{IS_LFE, N_POS};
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

#[test]
fn a_spatial_bed_on_headphones_renders_as_master_objects() {
    let _turn = serial();
    let c = setup(LEVEL_MULTICHANNEL, WIRED_HEADPHONE, Some(MODE_BINAURAL), HT_DISABLED);
    let (frames, rate) = (480, 48000);
    let t = ThreadShared::create(c, 12, rate, frames, STEREO, (WIRED_HEADPHONE, ""));
    t.device_changed(&[WIRED_HEADPHONE], &[b""]);
    let src = attach(&t, MASK_5_1, F_ELIGIBLE);
    settle(c, &t, std::slice::from_ref(&src), 2, frames, &[Role::SpatialBed]);
    assert_eq!(t.engine_sink(Role::SpatialBed), Some(Sink::Objects));
    let cfg = engine::config_for(c, &t.facts(), &c.settings(), Role::SpatialBed);
    assert_eq!((cfg.mode, cfg.object_max_distance), (lsa_core::config::Mode::Headphones, 0.0));
    let serial = cfg.serial;
    // Linux's Master Objects with the bed's objects where the speakers are.
    let mut inst = Instance::with_objects(Sink::Objects, rate, Box::new(Fixed(cfg.clone())), engine::BED_OBJECTS).unwrap();
    let obj: Vec<usize> = (0..engine::BED_OBJECTS).map(layout::core_position).collect();
    {
        let o = inst.objects_mut().unwrap();
        for (k, &p) in obj.iter().enumerate() {
            if IS_LFE[p] {
                continue;
            }
            let (az, el) = cfg.angles[p];
            let d = unit(az, el);
            o.commit_values(k, 1.0, [-d[1], d[2], -d[0], 1.0, 10.0, 0.0]);
        }
        o.commits_done();
    }
    let Some(Layout::Positional { pos, .. }) = layout::parse(MASK_5_1) else { panic!() };
    // Object k reads the bed's channel at Android bit k's position (LFE silent here: its own path).
    let of = move |k: usize| (k < engine::BED_OBJECTS && !IS_LFE[obj[k]]).then(|| pos[..6].iter().position(|&p| p as usize == obj[k])).flatten();
    side_by_side(c, &t, &src, inst, serial, &of, &[0, 1], 90, frames, false, 30..36);
    t.dead.store(true, std::sync::atomic::Ordering::Release);
}

#[test]
fn headphones_play_lfe_on_both_ears_at_minus_6_db_with_the_objects_delay() {
    let _turn = serial();
    let c = setup(LEVEL_MULTICHANNEL, WIRED_HEADPHONE, Some(MODE_BINAURAL), HT_DISABLED);
    let (frames, rate) = (480, 48000);
    let t = ThreadShared::create(c, 13, rate, frames, STEREO, (WIRED_HEADPHONE, ""));
    t.device_changed(&[WIRED_HEADPHONE], &[b""]);
    let srcs = [attach(&t, MASK_5_1, F_ELIGIBLE)];
    settle(c, &t, &srcs, 2, frames, &[Role::SpatialBed, Role::PlainBed]);
    t.standby();
    let delay = lsa_core::hrtf::ONSET_MARGIN_SAMPLES as usize + lsa_core::objects::Interp::shared(rate as f64).half;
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
    // No render yet: the spatial bed (objects, headphones), and the plain bed (the stereo
    // track, and the 5.1's LFE on headphones).
    assert_eq!(t.engine_sink(Role::SpatialBed), Some(Sink::Objects));
    assert_eq!(t.engine_sink(Role::PlainBed), Some(Sink::Master));
    assert_eq!(t.engine_sink(Role::SpatialAcn), None);
    t.dead.store(true, std::sync::atomic::Ordering::Release);
}
