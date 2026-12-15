//! Render timing and memory of lsa-af (the approved plan's V-C): one mixer
//! thread, its sources, its engines at their final designs; the time of each
//! mix cycle's LSA calls (`lsa_source_flags` for every source, then
//! `lsa_render`) over many cycles, as a share of the period, and the memory
//! the process holds before and after. Run under `taskset` per CPU type.
//!
//! usage: lsa-bench [--rate R] [--frames N] [--cycles N] [--sofa PATH] [--data DIR] [--still | --turned] [--cold KB] SCENARIO
//!
//! `--cold KB`: every timed cycle starts with cold caches, as a mix cycle does in audioserver
//! (the thread slept, and its core ran something else): before each one, outside the timing,
//! `KB` kilobytes of other data are written and 100 KB of other code run, then the output is
//! cleared and the sources' slots written (AudioFlinger and AudioMixer do both just before
//! LSA's call). 512 empties a Cortex-A55's own two cache levels; 8192 the shared third as well.
//!
//! `--still`: head tracking off in the headphone scenarios (the head at rest, facing the
//! stage: the filters are the design's own). `--turned`: head tracking on, the head turned and
//! at rest (one pose before the timed cycles, none during them).
//!
//! - `hp-714`: headphones, a 7.1.4 bed, spatialized, head tracking on (a pose every other
//!   cycle: the bed's filters are written again and both sets render, crossfaded);
//! - `hp-all`: headphones, a 26-position bed and an order-7 scene (which turns with the
//!   head), spatialized, head tracking on;
//! - `spk-714`: the speaker (stereo, transaural), a 7.1.4 bed, spatialized;
//! - `plain-51`: a 5.1 bed and a stereo track, not spatialized;
//! - `plain-20`: a stereo track alone, not spatialized (the device's own layout: no engine);
//! - `plain-10`: a mono track alone, not spatialized (the centre on both channels: no engine);
//! - `obj-spk`, `obj-hp`: an object source (a decoder's objects, fed as AudioFlinger feeds
//!   them) on the speaker and on headphones, through a program of segments over the renderer's
//!   state space (`objs.rs`); `--trace FILE` writes a row a cycle for `bench/ssm.py`, with the
//!   cargo feature `probe` each stage's cost and state; `--repeat N` runs the program N times;
//!   `--events A,B` counts two other events of the core's PMU beside cycles and instructions
//!   (`pmu.rs`);
//! - `matrix`: no thread: the core's gain kernels alone, 64 inputs into 28 outputs, by how the
//!   inputs and the outputs lie in memory (`objs::matrix`);
//! - `kernels`: no thread: the mixer thread's own kernels alone (`lsa_af::kernels`), nanoseconds
//!   per call of `--frames` frames (the fastest of many), per channel count.

use std::time::{Duration, Instant};

mod objs;
mod pmu;

use lsa_af::control::{HT_DISABLED, HT_RELATIVE_WORLD, LEVEL_MULTICHANNEL, LEVEL_NONE, MODE_BINAURAL, MODE_TRANSAURAL};
use lsa_af::engine::{ROLES, Role};
use lsa_af::layout::{self, STEREO, acn_mask};
use lsa_af::thread::{F_ACTIVE, F_ELIGIBLE, ThreadShared};

const SPEAKER: u32 = 0x2;
const WIRED_HEADPHONE: u32 = 0x8;
const MASK_7_1_4: u32 = 0x2D63F;
const MASK_5_1: u32 = 0x3F;
const MASK_ALL: u32 = (1 << 26) - 1;

/// This thread's (minor, major) page faults so far.
fn faults() -> (i64, i64) {
    unsafe extern "C" {
        fn getrusage(who: i32, usage: *mut [i64; 18]) -> i32;
    }
    // RUSAGE_THREAD; struct rusage: two timevals, then ru_maxrss .. (ru_minflt, ru_majflt at 8, 9).
    let mut u = [0i64; 18];
    unsafe { getrusage(1, &mut u) };
    (u[8], u[9])
}

fn rss_kb() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| s.lines().find_map(|l| l.strip_prefix("VmRSS:").and_then(|v| v.trim().trim_end_matches("kB").trim().parse().ok())))
        .unwrap_or(0)
}

/// One step of `other_code`: a few instructions that differ from every other step's.
macro_rules! step {
    ($x:ident, $k:expr) => {
        $x = $x.wrapping_mul(6_364_136_223_846_793_005u64.wrapping_add(2 * ($k))).rotate_left((($k) % 61) as u32 + 1) ^ (0x9e37_79b9_7f4a_7c15u64.wrapping_mul(($k) + 1));
    };
}
macro_rules! x4 {
    ($m:ident, $x:ident, $k:expr) => {
        $m!($x, 4 * ($k));
        $m!($x, 4 * ($k) + 1);
        $m!($x, 4 * ($k) + 2);
        $m!($x, 4 * ($k) + 3);
    };
}
macro_rules! s4 {
    ($x:ident, $k:expr) => {
        x4!(step, $x, $k)
    };
}
macro_rules! s16 {
    ($x:ident, $k:expr) => {
        x4!(s4, $x, $k)
    };
}
macro_rules! s64 {
    ($x:ident, $k:expr) => {
        x4!(s16, $x, $k)
    };
}
macro_rules! s256 {
    ($x:ident, $k:expr) => {
        x4!(s64, $x, $k)
    };
}
macro_rules! s1024 {
    ($x:ident, $k:expr) => {
        x4!(s256, $x, $k)
    };
}

/// About 100 KB of straight-line code that is not the renderer's (`--cold`): running it
/// replaces what the instruction cache held.
#[inline(never)]
fn other_code(mut x: u64) -> u64 {
    x4!(s1024, x, 0u64);
    x
}

/// `--cold`: other data and other code through the caches.
fn chill(junk: &mut [u8], salt: &mut u64) {
    for line in junk.chunks_mut(64) {
        line[0] = line[0].wrapping_add(*salt as u8);
    }
    *salt = std::hint::black_box(other_code(std::hint::black_box(*salt)));
}

struct Src {
    k: usize,
    slot: *mut f32,
    ch: usize,
    flags: u32,
}

/// The fastest of many runs of `f`, in nanoseconds.
fn fastest(mut f: impl FnMut()) -> f64 {
    for _ in 0..2000 {
        f();
    }
    let mut best = f64::MAX;
    for _ in 0..200 {
        let a = Instant::now();
        for _ in 0..50 {
            f();
        }
        best = best.min(a.elapsed().as_nanos() as f64 / 50.0);
    }
    best
}

/// `lsa-bench kernels`: each of the mixer thread's kernels alone, warm, `frames` frames a call.
fn kernels(frames: usize) {
    use lsa_af::kernels as k;
    let n = frames;
    let per = |ns: f64, ch: usize| format!("{ns:.0} ({:.2})", ns / (n * ch) as f64);
    println!("kernels, {n} frames a call: ns a call (ns a sample)");
    for ch in [1usize, 2, 3, 4, 6, 8, 10, 12, 16, 26, 64] {
        let x: Vec<f32> = (0..n * ch).map(|i| (i % 97) as f32 * 1e-3).collect();
        let mut y = vec![0.5f32; n * ch];
        let rows: Vec<*mut f32> = (0..ch).map(|c| y[c * n..].as_mut_ptr()).collect();
        let a = fastest(|| unsafe { k::spread(x.as_ptr(), ch, n, rows.as_ptr(), u64::MAX) });
        let b = fastest(|| unsafe { k::spread(x.as_ptr(), ch, n, rows.as_ptr(), 0) });
        let c = fastest(|| unsafe { k::spread(x.as_ptr(), ch, n, rows.as_ptr(), 0x5555_5555_5555_5555) });
        println!("  spread {ch:2} channels: stored {}, added {}, every other one stored {}", per(a, ch), per(b, ch), per(c, ch));
        std::hint::black_box(&y);
    }
    for ch in [1usize, 2, 6, 8, 12] {
        let y: Vec<f32> = (0..n * ch).map(|i| (i % 89) as f32 * 1e-3).collect();
        let rows: Vec<*const f32> = (0..ch).map(|c| y[c * n..].as_ptr()).collect();
        let mut out = vec![0.0f32; n * ch];
        let a = fastest(|| unsafe { k::weave(rows.as_ptr(), ch, n, out.as_mut_ptr(), ch) });
        println!("  weave {ch:2} channels: {}", per(a, ch));
        std::hint::black_box(&out);
    }
    let x: Vec<f32> = (0..2 * n).map(|i| (i % 97) as f32 * 1e-3).collect();
    let mut out = vec![0.0f32; 2 * n];
    let a = fastest(|| unsafe { k::pan1_stereo(x.as_ptr(), n, 0.70710677, 0.70710677, out.as_mut_ptr()) });
    let map = [0u8, 1];
    let b = fastest(|| unsafe { k::direct(x.as_ptr(), 2, n, map.as_ptr(), out.as_mut_ptr(), 2) });
    let c = fastest(|| {
        std::hint::black_box(unsafe { k::peak(x.as_ptr(), 2 * n) });
    });
    println!("  one channel onto a stereo output {}; stereo frames added into stereo frames {}; the peak of stereo frames {}", per(a, 2), per(b, 2), per(c, 2));
    std::hint::black_box(&out);
}

fn main() {
    let mut args = std::env::args().skip(1);
    let (mut rate, mut frames, mut cycles) = (48000u32, 0usize, 20000usize);
    let mut sofa = "/usr/share/libmysofa/default.sofa".to_string();
    let mut data = std::env::temp_dir().join(format!("lsa-bench-{}", std::process::id()));
    let mut scenario = String::new();
    let (mut fault_trace, mut still, mut turned) = (false, false, false);
    let mut cold_kb = 0usize;
    let mut trace = None;
    let mut repeat = 1usize;
    let mut events = None;
    while let Some(a) = args.next() {
        let mut val = || args.next().expect("a value");
        match a.as_str() {
            "--rate" => rate = val().parse().expect("rate"),
            "--frames" => frames = val().parse().expect("frames"),
            "--cycles" => cycles = val().parse().expect("cycles"),
            "--sofa" => sofa = val(),
            "--data" => data = val().into(),
            "--fault-trace" => fault_trace = true,
            "--still" => still = true,
            "--turned" => turned = true,
            "--cold" => cold_kb = val().parse().expect("kilobytes"),
            "--trace" => trace = Some(val()),
            "--repeat" => repeat = val().parse().expect("a count"),
            "--events" => events = Some(val()),
            s => scenario = s.to_string(),
        }
    }
    if frames == 0 {
        // AudioFlinger's primary output: 4 ms per cycle at 48 kHz on this phone family.
        frames = (rate as usize * 4).div_ceil(1000);
    }
    if scenario == "kernels" {
        return kernels(frames);
    }
    if scenario == "matrix" {
        return objs::matrix();
    }
    if scenario.starts_with("obj-") {
        let mut junk = vec![1u8; cold_kb * 1024];
        let mut salt = 1u64;
        return objs::run(objs::Options { scenario, rate, frames, sofa, data, still, turned, cold_kb, trace, repeat, events }, &mut || chill(&mut junk, &mut salt));
    }
    let _ = std::fs::create_dir_all(&data);
    let rss0 = rss_kb();
    // As lsa_global_init's warm-up does: the code mapped before any render.
    lsa_core::engine::map_code();
    let c = lsa_af::ctx::init_with(data, sofa, false);
    let (device, mode, level, ht) = match scenario.as_str() {
        "hp-714" | "hp-all" => (WIRED_HEADPHONE, MODE_BINAURAL, LEVEL_MULTICHANNEL, HT_RELATIVE_WORLD),
        "spk-714" => (SPEAKER, MODE_TRANSAURAL, LEVEL_MULTICHANNEL, HT_DISABLED),
        "plain-51" | "plain-20" | "plain-10" => (SPEAKER, MODE_TRANSAURAL, LEVEL_NONE, HT_DISABLED),
        other => {
            eprintln!("unknown scenario {other:?}: hp-714, hp-all, spk-714, plain-51, plain-20 or plain-10");
            std::process::exit(2);
        }
    };
    c.control.set_level(level);
    c.control.set_device_mode(device, mode);
    let ht = if still { HT_DISABLED } else { ht };
    c.control.set_head_tracking_mode(ht);
    let t = ThreadShared::create(c, 1, rate, frames, STEREO, (device, ""));
    t.device_changed(&[device], &[b""]);
    let masks: Vec<(u32, u32)> = match scenario.as_str() {
        "hp-714" | "spk-714" => vec![(MASK_7_1_4, F_ELIGIBLE)],
        "hp-all" => vec![(MASK_ALL, F_ELIGIBLE), (acn_mask(7), F_ELIGIBLE)],
        "plain-20" => vec![(STEREO, F_ELIGIBLE)],
        "plain-10" => vec![(layout::MONO, F_ELIGIBLE)],
        _ => vec![(MASK_5_1, F_ELIGIBLE), (STEREO, 0)],
    };
    let srcs: Vec<Src> = masks
        .iter()
        .map(|&(m, f)| {
            let (k, slot) = t.attach(m, f & F_ELIGIBLE != 0).expect("attached");
            Src { k, slot, ch: layout::parse(m).unwrap().channels(), flags: f }
        })
        .collect();
    let stride = 2;
    let mut out = vec![0.0f32; frames * stride];
    let mut seed = 1u32;
    let mut fill = |s: &Src, scale: f32| {
        let x = unsafe { std::slice::from_raw_parts_mut(s.slot, frames * s.ch) };
        for v in x.iter_mut() {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            *v = ((seed >> 8) as f32 / 16_777_216.0 - 0.5) * scale;
        }
    };

    // The engines at their final designs (the manager between cycles, as on the phone).
    let t0 = Instant::now();
    loop {
        for s in &srcs {
            fill(s, 0.0);
            t.source_flags(s.k, s.flags | F_ACTIVE);
        }
        unsafe { t.render(frames, out.as_mut_ptr(), stride) };
        c.manage_once();
        let ready = ROLES.iter().all(|&r| {
            let mut st = String::new();
            t.status(r, &mut st);
            t.engine_sink(r).is_none() || (!st.is_empty() && !st.contains("tables are built") && !st.contains("being built"))
        });
        let wanted = match scenario.as_str() {
            "plain-51" | "plain-20" | "plain-10" => [Role::PlainBed].as_slice(),
            _ => [Role::SpatialBed].as_slice(),
        };
        if ready && wanted.iter().all(|&r| t.engine_sink(r).is_some()) {
            break;
        }
        assert!(t0.elapsed() < Duration::from_secs(600), "the designs did not settle");
        std::thread::sleep(Duration::from_millis(10));
    }
    let settle_s = t0.elapsed().as_secs_f64();
    if turned && ht == HT_RELATIVE_WORLD {
        c.control.set_pose([0.0, 0.0, 0.0, 0.15, 0.1, 0.6]);
    }
    // The first cycle of all: what the engines' code and memory still take from this thread
    // (the manager ran each engine once when it made it: `Engine::new`).
    let (fw, tw) = (faults(), Instant::now());
    let mut first = (0, 0, 0.0);
    for i in 0..200 {
        for s in &srcs {
            fill(s, 0.05);
            t.source_flags(s.k, s.flags | F_ACTIVE);
        }
        unsafe { t.render(frames, out.as_mut_ptr(), stride) };
        if i == 0 {
            let f = faults();
            first = (f.0 - fw.0, f.1 - fw.1, tw.elapsed().as_secs_f64() * 1e6);
        }
    }
    let rss1 = rss_kb();

    // Written before the timed cycles (not zeros: a zeroed allocation's pages are the kernel's
    // zero page until written), so its pages are not faulted in inside them.
    let mut times = vec![-1.0f64; cycles];
    let mut junk = vec![1u8; cold_kb * 1024];
    let mut salt = 1u64;
    let f0 = faults();
    let mut f_last = f0;
    for i in 0..cycles {
        if cold_kb > 0 {
            chill(&mut junk, &mut salt);
            out.fill(0.0);
        }
        for s in &srcs {
            fill(s, 0.05);
        }
        if ht == HT_RELATIVE_WORLD && !turned && i % 2 == 0 {
            let ph = i as f32 * 0.01;
            c.control.set_pose([0.0, 0.0, 0.0, 0.2 * ph.sin(), 0.1 * ph.cos(), 1.2 * ph.sin()]);
        }
        let a = Instant::now();
        for s in &srcs {
            t.source_flags(s.k, s.flags | F_ACTIVE);
        }
        unsafe { t.render(frames, out.as_mut_ptr(), stride) };
        times[i] = a.elapsed().as_nanos() as f64 / 1000.0;
        if fault_trace {
            let f = faults();
            if f != f_last {
                println!("  cycle {i}: {:+} minor, {:+} major", f.0 - f_last.0, f.1 - f_last.1);
                f_last = f;
            }
        }
    }
    let f1 = faults();
    let mean = times.iter().sum::<f64>() / times.len() as f64;
    times.sort_by(f64::total_cmp);
    let period_us = frames as f64 * 1e6 / rate as f64;
    let at = |q: f64| times[((times.len() - 1) as f64 * q) as usize];
    let pct = |us: f64| 100.0 * us / period_us;
    let cold = if cold_kb > 0 { format!(", cold caches ({cold_kb} KB)") } else { String::new() };
    println!("scenario {scenario}: {rate} Hz, {frames} frames ({period_us:.0} us), {cycles} cycles{cold}, designs ready after {settle_s:.1} s");
    for r in ROLES {
        if let Some(sink) = t.engine_sink(r) {
            println!("  {}: {}", r.label(), sink.label());
        }
    }
    println!(
        "  p50 {:.1} us ({:.1} %), p99 {:.1} us ({:.1} %), max {:.1} us ({:.1} %), mean {:.1} us ({:.1} %)",
        at(0.5),
        pct(at(0.5)),
        at(0.99),
        pct(at(0.99)),
        at(1.0),
        pct(at(1.0)),
        mean,
        pct(mean)
    );
    println!("  memory: {} kB before, {} kB with the engines ({:+} kB)", rss0, rss1, rss1 as i64 - rss0 as i64);
    println!("  page faults in the timed cycles: {} minor, {} major", f1.0 - f0.0, f1.1 - f0.1);
    println!("  the first cycle after the engines were made: {:.0} us, {} minor and {} major page faults", first.2, first.0, first.1);
    assert!(out.iter().all(|v| v.is_finite()));
}
