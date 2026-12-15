//! The object scenarios (`obj-spk`, `obj-hp`): an object source as AudioFlinger feeds one
//! (`lsa_objects_feed`: the planes where they lie in a ring of a track buffer's length, in one
//! or two pieces a cycle, with the cycle's commits), through a program of segments that walks
//! the renderer's state space: how many bed channels and objects carry signal, how many of the
//! objects move and how often they are committed, whether the LFE plays. Every cycle is one row
//! of the trace (`--trace FILE`): the segment, the time, this thread's hardware counters over
//! the LSA calls, and with the cargo feature `probe` what each stage of the render cost and what
//! it did (`lsa_core::probe`). `bench/ssm.py` fits the state-space model of the cost to it.
//!
//! The input is a function of the cycle alone, so the output is too: its hash (`FNV-1a` over
//! every output sample's bits) is the same for two builds that render the same samples.

use std::io::Write;
use std::time::{Duration, Instant};

use lsa_af::control::{HT_DISABLED, HT_RELATIVE_WORLD, LEVEL_MULTICHANNEL, MODE_BINAURAL, MODE_TRANSAURAL};
use lsa_af::engine::Role;
use lsa_af::layout::STEREO;
use lsa_af::objects::{ObjectCommit, ObjectSegment};
use lsa_af::thread::ThreadShared;

use crate::pmu;

const SPEAKER: u32 = 0x2;
const WIRED_HEADPHONE: u32 = 0x8;
/// The planes of a unit as the E-AC-3 JOC decoder gives them: 8 bed channels, 16 objects, the LFE.
const BED: usize = 8;
const CARRIERS: usize = 24;
const PLANES: usize = CARRIERS + 1;
/// A track buffer's length in frames (a power of two): the planes' ring.
const RING: usize = 8192;

/// A stretch of the program: what plays in it.
#[derive(Clone, Copy)]
pub struct Seg {
    /// Bed channels that carry signal (of 8), objects that do (of 16), how many of those move.
    pub bed: u8,
    pub obj: u8,
    pub moving: u8,
    /// Frames from one commit of a moving object to its next (its ramp too).
    pub period: u16,
    pub lfe: bool,
    pub cycles: u16,
}

const fn seg(bed: u8, obj: u8, moving: u8, period: u16, lfe: bool) -> Seg {
    Seg { bed, obj, moving, period, lfe, cycles: 120 }
}

/// The program: silence, beds alone, objects at rest and in motion in rising numbers, the
/// commit period halved and doubled, the bed and the LFE taken away and put back, and at the
/// end what a film's mix looks like (a 5.1 bed, 11 objects of which 7 move, the LFE).
pub const PROGRAM: [Seg; 26] = [
    seg(0, 0, 0, 1536, false),
    seg(5, 0, 0, 1536, false),
    seg(8, 0, 0, 1536, false),
    seg(5, 0, 0, 1536, true),
    seg(5, 1, 0, 1536, true),
    seg(5, 1, 1, 384, true),
    seg(5, 2, 2, 384, true),
    seg(5, 4, 0, 1536, true),
    seg(5, 4, 4, 384, true),
    seg(5, 4, 4, 1536, true),
    seg(5, 8, 0, 1536, true),
    seg(5, 8, 4, 384, true),
    seg(5, 8, 8, 384, true),
    seg(5, 8, 8, 96, true),
    seg(5, 16, 0, 1536, true),
    seg(5, 16, 8, 384, true),
    seg(5, 16, 16, 384, true),
    seg(5, 16, 16, 1536, true),
    seg(0, 16, 16, 384, false),
    seg(8, 16, 16, 384, true),
    seg(0, 8, 8, 384, false),
    seg(0, 1, 1, 384, false),
    seg(0, 0, 0, 1536, false),
    seg(5, 11, 7, 384, true),
    seg(5, 11, 7, 1536, true),
    seg(5, 11, 0, 1536, true),
];

/// The object source's side: the ring a player's writes would fill, and each cycle's pieces.
struct Stream {
    ring: Vec<f32>,
    /// The stream's frame the next cycle starts at.
    pos: u64,
    seed: [u32; PLANES],
    commits: [Vec<ObjectCommit>; 2],
}

impl Stream {
    fn new() -> Stream {
        let mut seed = [0u32; PLANES];
        for (k, s) in seed.iter_mut().enumerate() {
            *s = 0x9e37_79b9u32.wrapping_mul(k as u32 + 1);
        }
        Stream { ring: vec![0.0; PLANES * RING], pos: 0, seed, commits: [Vec::with_capacity(512), Vec::with_capacity(512)] }
    }

    /// Where object `j` is at the stream's frame `at`: on a circle round the listener (x right,
    /// y up, z back), each at its own height and speed.
    fn place(j: usize, at: u64) -> [f32; 3] {
        let turn = (at as f64 / (48000.0 * 8.0)) * (1.0 + (j % 3) as f64);
        let a = (j as f64 / 16.0 + turn) * std::f64::consts::TAU + 0.3;
        [a.sin() as f32, 0.1 + 0.15 * (j % 5) as f32, -a.cos() as f32]
    }

    /// Writes the next `n` frames of every plane as `seg` has them and lays the cycle out as
    /// AudioFlinger does: one piece, or two where the ring wraps, each with its commits at the
    /// ring's frames. `start`: the segment's first cycle (every source is committed anew).
    fn advance(&mut self, n: usize, seg: &Seg, start: bool) -> ([ObjectSegment; 2], usize) {
        let mask = RING - 1;
        let first = (self.pos as usize) & mask;
        let frames0 = n.min(RING - first);
        for k in 0..PLANES {
            let live = if k < BED {
                k < seg.bed as usize
            } else if k < CARRIERS {
                k - BED < seg.obj as usize
            } else {
                seg.lfe
            };
            let amp = if k == CARRIERS { 0.02 } else { 0.05 };
            let plane = &mut self.ring[k * RING..(k + 1) * RING];
            let s = &mut self.seed[k];
            for i in 0..n {
                // (the generator runs on for a silent plane: what it plays later does not depend on when)
                *s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                plane[(first + i) & mask] = if live { ((*s >> 8) as f32 / 16_777_216.0 - 0.5) * amp } else { 0.0 };
            }
        }
        self.commits[0].clear();
        self.commits[1].clear();
        let put = |offset: usize, c: ObjectCommit, commits: &mut [Vec<ObjectCommit>; 2]| {
            let (piece, frame) = if offset < frames0 { (0, first + offset) } else { (1, offset - frames0) };
            commits[piece].push(ObjectCommit { frame: frame as u32, ..c });
        };
        if start {
            for k in 0..CARRIERS {
                let c = if k < BED {
                    let gain = if k < seg.bed as usize { 1.0 } else { 0.0 };
                    ObjectCommit { frame: 0, object: k as u16, speaker: k as u8 + 1, reserved: 0, x: 0.0, y: 0.0, z: 0.0, gain, ramp: 0 }
                } else {
                    let j = k - BED;
                    let [x, y, z] = Self::place(j, self.pos);
                    let gain = if j < seg.obj as usize { 1.0 } else { 0.0 };
                    ObjectCommit { frame: 0, object: k as u16, speaker: 0, reserved: 0, x, y, z, gain, ramp: 0 }
                };
                put(0, c, &mut self.commits);
            }
        }
        // A moving object is committed every `period` frames to where it is a period later,
        // over a ramp of that length (as a decoder's metadata moves an object).
        let period = seg.period.max(1) as u64;
        for i in 0..n {
            let at = self.pos + i as u64;
            if at % period != 0 {
                continue;
            }
            for j in 0..seg.moving.min(seg.obj) as usize {
                let [x, y, z] = Self::place(j, at + period);
                put(i, ObjectCommit { frame: 0, object: (BED + j) as u16, speaker: 0, reserved: 0, x, y, z, gain: 1.0, ramp: period as u32 }, &mut self.commits);
            }
        }
        let piece = |commits: &Vec<ObjectCommit>, first: usize, frames: usize| ObjectSegment {
            planes: self.ring.as_ptr(),
            commits: commits.as_ptr(),
            plane_stride: RING as u32,
            first: first as u32,
            frames: frames as u32,
            n_commits: commits.len() as u32,
            objects: CARRIERS as u16,
            lfe: CARRIERS as u16,
        };
        let pieces = [piece(&self.commits[0], first, frames0), piece(&self.commits[1], 0, n - frames0)];
        self.pos += n as u64;
        (pieces, if frames0 < n { 2 } else { 1 })
    }
}

/// What a cycle cost and did.
#[derive(Clone, Copy, Default)]
struct Row {
    seg: u16,
    us: f32,
    /// The counters counted throughout the cycle.
    counted: bool,
    total: [u64; pmu::EVENTS],
    #[cfg(feature = "probe")]
    probe: lsa_core::probe::Record,
}

fn reader() -> [u64; pmu::EVENTS] {
    pmu::now()
}

pub struct Options {
    pub scenario: String,
    pub rate: u32,
    pub frames: usize,
    pub sofa: String,
    pub data: std::path::PathBuf,
    pub still: bool,
    pub turned: bool,
    pub cold_kb: usize,
    pub trace: Option<String>,
    pub repeat: usize,
    pub events: Option<String>,
}

pub fn run(o: Options, chill: &mut dyn FnMut()) {
    let _ = std::fs::create_dir_all(&o.data);
    lsa_core::engine::map_code();
    let c = lsa_af::ctx::init_with(o.data.clone(), o.sofa.clone(), false);
    let (device, mode, ht) = match o.scenario.as_str() {
        "obj-spk" => (SPEAKER, MODE_TRANSAURAL, HT_DISABLED),
        "obj-hp" => (WIRED_HEADPHONE, MODE_BINAURAL, if o.still { HT_DISABLED } else { HT_RELATIVE_WORLD }),
        other => {
            eprintln!("unknown object scenario {other:?}: obj-spk or obj-hp");
            std::process::exit(2);
        }
    };
    c.control.set_level(LEVEL_MULTICHANNEL);
    c.control.set_device_mode(device, mode);
    c.control.set_head_tracking_mode(ht);
    let (rate, frames) = (o.rate, o.frames);
    let t = ThreadShared::create(c, 1, rate, frames, STEREO, (device, ""));
    t.device_changed(&[device], &[b""]);
    assert!(t.objects_attach(), "an object source");
    let stride = 2;
    let mut out = vec![0.0f32; frames * stride];
    let mut stream = Stream::new();
    let silent = PROGRAM[0];

    // The objects' engine at its final design (the manager between cycles, as on the phone).
    let t0 = Instant::now();
    loop {
        let (pieces, np) = stream.advance(frames, &silent, false);
        unsafe { t.objects_feed(&pieces[..np], 1.0, false) };
        unsafe { t.render(frames, out.as_mut_ptr(), stride) };
        c.manage_once();
        let mut st = String::new();
        t.status(Role::Objects, &mut st);
        if t.engine_sink(Role::Objects).is_some() && !st.is_empty() && !st.contains("tables are built") && !st.contains("being built") {
            break;
        }
        assert!(t0.elapsed() < Duration::from_secs(600), "the design did not settle");
        std::thread::sleep(Duration::from_millis(10));
    }
    let settle_s = t0.elapsed().as_secs_f64();
    // From here the input is the cycle's alone: silence until every fade of the start is over,
    // then the program from the stream's frame 0.
    for _ in 0..100 {
        let (pieces, np) = stream.advance(frames, &silent, false);
        unsafe { t.objects_feed(&pieces[..np], 1.0, false) };
        unsafe { t.render(frames, out.as_mut_ptr(), stride) };
    }
    stream = Stream::new();
    if o.turned && ht == HT_RELATIVE_WORLD {
        c.control.set_pose([0.0, 0.0, 0.0, 0.15, 0.1, 0.6]);
    }

    if let Some(spec) = &o.events {
        pmu::set_extra(spec);
    }
    let pmu_name = pmu::open();
    #[cfg(feature = "probe")]
    lsa_core::probe::set_reader(reader);
    let total_cycles: usize = PROGRAM.iter().map(|s| s.cycles as usize).sum::<usize>() * o.repeat;
    let mut rows = vec![Row { seg: u16::MAX, ..Row::default() }; total_cycles];
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let mut i = 0;
    let mut not_played = 0usize;
    for _ in 0..o.repeat {
        for (si, seg) in PROGRAM.iter().enumerate() {
            for cycle in 0..seg.cycles as usize {
                if o.cold_kb > 0 {
                    chill();
                    out.fill(0.0);
                }
                let (pieces, np) = stream.advance(frames, seg, cycle == 0);
                if ht == HT_RELATIVE_WORLD && !o.turned && i % 2 == 0 {
                    let ph = i as f32 * 0.01;
                    c.control.set_pose([0.0, 0.0, 0.0, 0.2 * ph.sin(), 0.1 * ph.cos(), 1.2 * ph.sin()]);
                }
                let lost0 = pmu::lost();
                #[cfg(feature = "probe")]
                lsa_core::probe::begin();
                let p0 = reader();
                let a = Instant::now();
                let played = unsafe { t.objects_feed(&pieces[..np], 1.0, false) };
                unsafe { t.render(frames, out.as_mut_ptr(), stride) };
                let us = a.elapsed().as_nanos() as f32 / 1000.0;
                let p1 = reader();
                let row = &mut rows[i];
                row.seg = si as u16;
                row.us = us;
                #[cfg(feature = "probe")]
                {
                    lsa_core::probe::mark(lsa_core::probe::stage::HOST_OUT);
                    row.probe = lsa_core::probe::take();
                }
                row.total = std::array::from_fn(|e| p1[e] - p0[e]);
                row.counted = pmu::lost() == lost0;
                not_played += usize::from(!played);
                for v in &out {
                    hash = (hash ^ u64::from(v.to_bits())).wrapping_mul(0x0000_0100_0000_01b3);
                }
                i += 1;
            }
        }
    }
    assert!(out.iter().all(|v| v.is_finite()));

    let period_us = frames as f64 * 1e6 / rate as f64;
    let cold = if o.cold_kb > 0 { format!(", cold caches ({} KB)", o.cold_kb) } else { String::new() };
    println!("scenario {}: {rate} Hz, {frames} frames ({period_us:.0} us), {total_cycles} cycles{cold}, the design ready after {settle_s:.1} s", o.scenario);
    if let Some(sink) = t.engine_sink(Role::Objects) {
        println!("  objects: {}", sink.label());
    }
    match &pmu_name {
        Ok(name) => println!("  counters: {name}"),
        Err(e) => println!("  no hardware counters: {e}"),
    }
    println!("  output hash {hash:016x}; {not_played} cycles not played as objects; the counters counted {} of {} cycles whole", rows.iter().filter(|r| r.counted).count(), rows.len());
    println!("  per segment, over its cycles from the 20th on: bed, objects, moving, commit period, LFE: median us; thousands of cycles and of instructions a cycle");
    for (si, seg) in PROGRAM.iter().enumerate() {
        let mut us: Vec<f32> = Vec::new();
        let (mut cyc, mut ins, mut n) = (0u64, 0u64, 0u64);
        let mut seen = 0usize;
        let mut last_seg = u16::MAX;
        for r in &rows {
            if r.seg != last_seg {
                seen = 0;
                last_seg = r.seg;
            }
            if r.seg as usize == si {
                if seen >= 20 {
                    us.push(r.us);
                    if r.counted {
                        cyc += r.total[0];
                        ins += r.total[1];
                        n += 1;
                    }
                }
                seen += 1;
            }
        }
        us.sort_by(f32::total_cmp);
        let n = n.max(1) as f64;
        println!(
            "    {si:2}: {:1} {:2} {:2} {:4} {}: {:7.1} us; {:7.0} {:7.0}",
            seg.bed,
            seg.obj,
            seg.moving,
            seg.period,
            if seg.lfe { "lfe" } else { "   " },
            us.get(us.len() / 2).copied().unwrap_or(0.0),
            cyc as f64 / n / 1e3,
            ins as f64 / n / 1e3
        );
    }
    if let Some(path) = &o.trace {
        let mut f = std::io::BufWriter::new(std::fs::File::create(path).expect("the trace file"));
        let mut head = String::from("cycle,seg,bed,obj,moving,period,lfe,frames,us,counted");
        let names = pmu::names();
        for name in &names {
            head += &format!(",total_{name}");
        }
        #[cfg(feature = "probe")]
        {
            for s in lsa_core::probe::STAGE_NAMES {
                for name in &names {
                    head += &format!(",{s}_{name}");
                }
            }
            for n in lsa_core::probe::COUNT_NAMES {
                head += &format!(",n_{n}");
            }
        }
        writeln!(f, "{head}").unwrap();
        for (i, r) in rows.iter().enumerate() {
            let seg = &PROGRAM[r.seg as usize];
            let mut line = format!("{i},{},{},{},{},{},{},{frames},{:.2},{}", r.seg, seg.bed, seg.obj, seg.moving, seg.period, u8::from(seg.lfe), r.us, u8::from(r.counted));
            for v in r.total {
                line += &format!(",{v}");
            }
            #[cfg(feature = "probe")]
            {
                for s in r.probe.cost {
                    for v in s {
                        line += &format!(",{v}");
                    }
                }
                for v in r.probe.count {
                    line += &format!(",{v}");
                }
            }
            writeln!(f, "{line}").unwrap();
        }
        println!("  trace: {path} ({} rows)", rows.len());
    }
}

/// `matrix`: the gain kernels alone (`lsa_core::kernel`), 64 inputs into 28 outputs as Master
/// Objects' feed matrix on the phone's speaker has them, over 15 tiles a pass: the plain kernel
/// and the blocked one, with the inputs as rows (8 pages apart, as the scene's) or tile-major
/// (a tile's inputs in one stretch), the outputs a page apart (as the feeds) or side by side.
/// Cycles and instructions per term of a tile (64 products).
pub fn matrix() {
    use lsa_core::kernel::{self, Plan, TILE};
    const N_IN: usize = 64;
    const N_OUT: usize = 28;
    const TILES: usize = 15;
    let name = pmu::open();
    let mut seed = 3u32;
    let mut rnd = move || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / 16_777_216.0 - 0.5
    };
    let gains: Vec<f32> = (0..N_IN * N_OUT).map(|_| rnd()).collect();
    let mut plan = Plan::with_capacity(N_IN, N_OUT);
    plan.rebuild(&gains, N_IN, u64::MAX, (1 << N_OUT) - 1);
    let terms = plan.term_in.len();
    // The inputs both ways, the same samples.
    let row_stride = 8192 + 16;
    let mut rows = vec![0.0f32; N_IN * row_stride];
    let mut tm = vec![0.0f32; TILES * N_IN * TILE];
    for i in 0..N_IN {
        for t in 0..TILES * TILE {
            let v = rnd() * 0.1;
            rows[i * row_stride + t] = v;
            tm[(t / TILE * N_IN + i) * TILE + t % TILE] = v;
        }
    }
    let mut out_far = vec![0.0f32; N_OUT * 1024];
    let mut out_near = vec![0.0f32; N_OUT * (TILES * TILE + 16)];
    println!("matrix: {N_IN} inputs into {N_OUT} outputs, {terms} terms a tile, {TILES} tiles a pass; counters: {}", name.unwrap_or_else(|e| e));
    let kernels: Vec<(&str, kernel::TileFn)> = vec![("plain", kernel::select()), ("blocked", kernel::select_compact())];
    for (kname, k) in &kernels {
        for (iname, compact) in [("rows", false), ("tile-major", true)] {
            for (oname, near) in [("a page apart", false), ("side by side", true)] {
                let ins: Vec<*const f32> = (0..N_IN).map(|i| if compact { unsafe { tm.as_ptr().add(i * TILE) } } else { unsafe { rows.as_ptr().add(i * row_stride) } }).collect();
                let outs: Vec<*mut f32> = (0..N_OUT).map(|o| if near { unsafe { out_near.as_mut_ptr().add(o * (TILES * TILE + 16)) } } else { unsafe { out_far.as_mut_ptr().add(o * 1024) } }).collect();
                let pass = || {
                    for t in 0..TILES {
                        let io = if compact { t * N_IN * TILE } else { t * TILE };
                        unsafe { k(&ins, io, &outs, t * TILE, &plan) };
                    }
                };
                for _ in 0..50 {
                    pass();
                }
                let (mut best, mut best_i) = (u64::MAX, 0);
                let mut sum = 0u64;
                const PASSES: u64 = 400;
                for _ in 0..PASSES {
                    let a = pmu::now();
                    pass();
                    let b = pmu::now();
                    sum += b[0] - a[0];
                    if b[0] - a[0] < best {
                        (best, best_i) = (b[0] - a[0], b[1] - a[1]);
                    }
                }
                let per = (terms * TILES) as f64;
                println!("  {kname:<8} inputs {iname:<11} outputs {oname:<13}: {:6.1} cycles a term (fastest pass), {:6.1} (mean), {:5.1} instructions", best as f64 / per, sum as f64 / PASSES as f64 / per, best_i as f64 / per);
                let h = outs.iter().fold(0u64, |h, &p| unsafe { (0..TILES * TILE).fold(h, |h, t| (h ^ u64::from((*p.add(t)).to_bits())).wrapping_mul(0x0000_0100_0000_01b3)) });
                println!("           output hash {h:016x}");
            }
        }
    }
    // What subnormal numbers cost this core: the same kernels over inputs so small that every
    // product is subnormal (a tail that has all but died away), and over inputs of which one
    // sample in 64 is (a tail under a signal).
    for (what, every) in [("every sample subnormal", 1usize), ("one sample in 64 subnormal, the rest zero", 64)] {
        let mut small = vec![0.0f32; TILES * N_IN * TILE];
        for (i, v) in small.iter_mut().enumerate() {
            if i % every == 0 {
                *v = f32::from_bits(0x0000_4000 + (i as u32 & 0xfff));
            }
        }
        let ins: Vec<*const f32> = (0..N_IN).map(|i| unsafe { small.as_ptr().add(i * TILE) }).collect();
        let outs: Vec<*mut f32> = (0..N_OUT).map(|o| unsafe { out_near.as_mut_ptr().add(o * (TILES * TILE + 16)) }).collect();
        for (kname, k) in &kernels {
            let pass = || {
                for t in 0..TILES {
                    unsafe { k(&ins, t * N_IN * TILE, &outs, t * TILE, &plan) };
                }
            };
            for _ in 0..20 {
                pass();
            }
            let mut best = u64::MAX;
            for _ in 0..100 {
                let a = pmu::now();
                pass();
                best = best.min(pmu::now()[0] - a[0]);
            }
            println!("  {kname:<8} inputs tile-major, {what}: {:6.1} cycles a term", best as f64 / (terms * TILES) as f64);
        }
    }
}
