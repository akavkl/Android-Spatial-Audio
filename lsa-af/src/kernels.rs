//! The mixer thread's own kernels (`docs/design.md`, "The mixer thread's
//! kernels"): what moves samples between AudioFlinger's interleaved frames
//! and the core's planar rows.
//!
//! The phone's Cortex-A55 runs in order and loads 8 bytes a cycle: a kernel
//! reads each frame once, turns frames into channels (or back) in registers,
//! and writes each row once. A load, an add and a store per sample, strided
//! over the frames, took 14 cycles a sample there.
//!
//! What a kernel is compiled for is what changed its speed when measured on
//! the phone (`lsa-bench kernels`; 12 channels of 480 frames into rows):
//! - one, two and three channels have their own loops (a de-interleaving
//!   load);
//! - from four channels a loop over four channels of four frames, compiled
//!   per what it does with a row (stores it, adds to it, either by a mask)
//!   and per how many of its four channels are new (the last group of a
//!   count that is no multiple of four reaches back over channels already
//!   done): 5.5 us;
//! - the same loop with those two given at run time: 9.3 us;
//! - a kernel per channel count, its groups unrolled: 6.3 us, and 320 KB of
//!   code for the 29 counts a source can have. Not kept: the count is the
//!   frames' stride, a number in a register.
//!
//! Nothing is chosen per sample: a call picks its loops once.
//!
//! The arithmetic is the plain loops' (the tests' references): moves, and
//! sums in the same order, so a kernel changes no bit of what the render
//! gave before it.

/// Frames of a source handled at a time: its interleaved frames (a 64-channel
/// source's are 8 KB) stay in the first-level cache while its channels are
/// taken out of them. Also lsa-core's granule (`fused::GRAN`).
pub const TILE: usize = 32;

/// Channels a source has at most (lsa-core's `sh::NCH`).
const MAX_CH: usize = 64;

/// Interleaved frames into planar rows at full level: channel c of the `n`
/// frames at `x` (`ch` floats a frame) goes to `rows[c]`, stored when
/// `first` has bit c (the row holds nothing of this call yet), else added.
///
/// # Safety
/// `x` is valid for `n` frames of `ch` floats, `rows` for `ch` pointers
/// (at most 64), each valid for `n` samples; no row overlaps `x` or another
/// row.
pub unsafe fn spread(x: *const f32, ch: usize, n: usize, rows: *const *mut f32, first: u64) {
    let rows = unsafe { std::slice::from_raw_parts(rows, ch) };
    if ch == 1 && first & 1 != 0 {
        unsafe { std::ptr::copy_nonoverlapping(x, rows[0], n) };
        return;
    }
    #[cfg(target_arch = "aarch64")]
    let done = unsafe { neon::spread(x, ch, n, rows, first) };
    #[cfg(not(target_arch = "aarch64"))]
    let done = 0;
    if done < n {
        unsafe { spread_rest(x, ch, done, n, rows, first) };
    }
}

/// The frames `spread`'s vectors left (fewer than four on aarch64): the
/// plain loop.
#[inline(never)]
unsafe fn spread_rest(x: *const f32, ch: usize, from: usize, n: usize, rows: &[*mut f32], first: u64) {
    for (c, &row) in rows.iter().enumerate() {
        let store = first >> c & 1 != 0;
        for f in from..n {
            unsafe {
                let v = *x.add(f * ch + c);
                *row.add(f) = if store { v } else { *row.add(f) + v };
            }
        }
    }
}

/// Granule bits of one row of a call (lsa-core's `fused::Bits`): bit g of
/// the words says a sample of [32 g, 32 g + 32) is not +-0.
pub type Bits = [u64; 4];

/// `spread` for rows that are an engine's input history (lsa-core's
/// `Instance::input_rows`): the same samples into the rows, and in the same
/// pass what the rows then hold, which the engine's input pass would
/// otherwise read them again to find: per channel c, `bits[c]` (the row's
/// granule bits, as `fused::scan_channel` gives them) and `max[c]` (its
/// largest |x| as bits: 0 for silence, above every finite number's for a
/// sample that is not finite). A tile of frames is a granule.
///
/// # Safety
/// As `spread`; `n` is at most 8192; `bits` and `max` are valid for `ch`
/// entries.
pub unsafe fn spread_scan(x: *const f32, ch: usize, n: usize, rows: *const *mut f32, first: u64, bits: *mut Bits, max: *mut u32) {
    let rows = unsafe { std::slice::from_raw_parts(rows, ch) };
    let (bits, max) = unsafe { (std::slice::from_raw_parts_mut(bits, ch), std::slice::from_raw_parts_mut(max, ch)) };
    bits.fill([0; 4]);
    max.fill(0);
    #[cfg(target_arch = "aarch64")]
    let done = unsafe { neon::spread_scan(x, ch, n, rows, first, bits, max) };
    #[cfg(not(target_arch = "aarch64"))]
    let done = 0;
    if done < n {
        unsafe { spread_rest(x, ch, done, n, rows, first) };
        for (c, &row) in rows.iter().enumerate() {
            for f in done..n {
                let m = unsafe { *row.add(f) }.to_bits() & 0x7fff_ffff;
                bits[c][f / TILE >> 6] |= u64::from(m != 0) << (f / TILE & 63);
                max[c] = max[c].max(m);
            }
        }
    }
}

/// The granule bits and the largest |x| (as bits) of `n` samples at `row`:
/// what `spread_scan` gives for a row, for rows written another way (a
/// source that fades between two buses).
///
/// # Safety
/// `row` is valid for `n` samples, `n` at most 8192.
pub unsafe fn scan(row: *const f32, n: usize) -> (Bits, u32) {
    let row = unsafe { std::slice::from_raw_parts(row, n) };
    let (mut bits, mut max) = ([0u64; 4], 0u32);
    for (g, tile) in row.chunks(TILE).enumerate() {
        let m = tile.iter().fold(0u32, |m, v| m.max(v.to_bits() & 0x7fff_ffff));
        bits[g >> 6] |= u64::from(m != 0) << (g & 63);
        max = max.max(m);
    }
    (bits, max)
}

/// A source that changes between spatial and plain: sample t of the call
/// weighs `w = w0 + (w1 - w0) / n * (t + 1)` in its spatial row `sp[c]` and
/// `1 - w` in its plain one `pl[c]`, both added to. A tile of frames is
/// turned into channels (`spread`), then each channel's tile weighted into
/// its two rows.
///
/// # Safety
/// As `spread`, for both sets of rows.
pub unsafe fn fade(x: *const f32, ch: usize, n: usize, sp: *const *mut f32, pl: *const *mut f32, w0: f32, w1: f32) {
    let (sp, pl) = unsafe { (std::slice::from_raw_parts(sp, ch), std::slice::from_raw_parts(pl, ch)) };
    let d = (w1 - w0) / n as f32;
    let mut tile = [[0.0f32; TILE]; MAX_CH];
    let mut tp = [std::ptr::null_mut::<f32>(); MAX_CH];
    for (p, row) in tp.iter_mut().zip(tile.iter_mut()) {
        *p = row.as_mut_ptr();
    }
    let mut t0 = 0;
    while t0 < n {
        let len = TILE.min(n - t0);
        unsafe { spread(x.add(t0 * ch), ch, len, tp.as_ptr(), u64::MAX) };
        let mut w = [0.0f32; TILE];
        for (t, w) in w[..len].iter_mut().enumerate() {
            *w = w0 + d * (t0 + t + 1) as f32;
        }
        for c in 0..ch {
            let (s, p) = unsafe { (std::slice::from_raw_parts_mut(sp[c].add(t0), len), std::slice::from_raw_parts_mut(pl[c].add(t0), len)) };
            for (((s, p), &v), &w) in s.iter_mut().zip(p.iter_mut()).zip(&tile[c][..len]).zip(&w[..len]) {
                *s += w * v;
                *p += (1.0 - w) * v;
            }
        }
        t0 += len;
    }
}

/// A source's frames added into the output's, channel j on output channel
/// `map[j]`: no gain, no bus, no engine. The same frames (a stereo track on
/// a stereo output) are one run of samples; else a frame at a time, so both
/// run through their memory once, in order.
///
/// # Safety
/// `x` is valid for `n` frames of `ch` floats, `map` for `ch` output
/// channels below `stride`, `out` for `n` frames of `stride` floats.
pub unsafe fn direct(x: *const f32, ch: usize, n: usize, map: *const u8, out: *mut f32, stride: usize) {
    let map = unsafe { std::slice::from_raw_parts(map, ch) };
    if ch == stride && map.iter().enumerate().all(|(j, &c)| c as usize == j) {
        unsafe { add_run(x, out, n * ch) };
        return;
    }
    for t in 0..n {
        let (f, o) = unsafe { (x.add(t * ch), out.add(t * stride)) };
        for (j, &c) in map.iter().enumerate() {
            unsafe { *o.add(c as usize) += *f.add(j) };
        }
    }
}

/// `out[k] += x[k]` for `len` samples.
///
/// # Safety
/// Both are valid for `len` samples and do not overlap.
pub unsafe fn add_run(x: *const f32, out: *mut f32, len: usize) {
    let (x, out) = unsafe { (std::slice::from_raw_parts(x, len), std::slice::from_raw_parts_mut(out, len)) };
    for (o, v) in out.iter_mut().zip(x) {
        *o += *v;
    }
}

/// One channel onto a stereo output with a gain per side: frame t gets
/// `g0 x[t]` and `g1 x[t]` added (a mono track, the centre, on a device
/// without one). A side the gain of which is 0 gets a zero added, as the
/// loop over the bus this replaces did.
///
/// # Safety
/// `x` is valid for `n` samples, `out` for `n` frames of two floats.
pub unsafe fn pan1_stereo(x: *const f32, n: usize, g0: f32, g1: f32, out: *mut f32) {
    #[cfg(target_arch = "aarch64")]
    let done = unsafe { neon::pan1_stereo(x, n, g0, g1, out) };
    #[cfg(not(target_arch = "aarch64"))]
    let done = 0;
    for t in done..n {
        unsafe {
            let v = *x.add(t);
            *out.add(2 * t) += g0 * v;
            *out.add(2 * t + 1) += g1 * v;
        }
    }
}

/// An engine's planar outputs added into the interleaved output: sample t
/// of `rows[c]` onto channel c of frame t (`stride` floats a frame). On
/// aarch64 a stereo output by a de-interleaving load and an interleaving
/// store, four channels and more by four rows of four samples turned into
/// frames in registers; what is left a frame at a time.
///
/// # Safety
/// `rows` is valid for `ch` pointers, each for `n` samples; `out` for `n`
/// frames of `stride` floats, `stride >= ch`; no row overlaps `out`.
pub unsafe fn weave(rows: *const *const f32, ch: usize, n: usize, out: *mut f32, stride: usize) {
    let rows = unsafe { std::slice::from_raw_parts(rows, ch) };
    if ch == 1 && stride == 1 {
        unsafe { add_run(rows[0], out, n) };
        return;
    }
    #[cfg(target_arch = "aarch64")]
    let (frames, chans) = unsafe { neon::weave(rows, n, out, stride) };
    #[cfg(not(target_arch = "aarch64"))]
    let (frames, chans) = (0, 0);
    // The channels the vectors did not take, then the frames they did not.
    for t in 0..frames {
        let o = unsafe { out.add(t * stride) };
        for (c, &row) in rows.iter().enumerate().skip(chans) {
            unsafe { *o.add(c) += *row.add(t) };
        }
    }
    for t in frames..n {
        let o = unsafe { out.add(t * stride) };
        for (c, &row) in rows.iter().enumerate() {
            unsafe { *o.add(c) += *row.add(t) };
        }
    }
}

/// `weave` with a gain that moves in a straight line from `g0` (the first
/// frame's) towards `g1` (which the frame after the last would have): a
/// source whose volume the output takes, in the pass that writes the output
/// (an object source's engine: its rows are that source's alone). A gain of
/// exactly one throughout is `weave`. On aarch64 a stereo output in vectors
/// of four frames, their gains stepped in a register; what is left, and any
/// other shape, a frame at a time.
///
/// # Safety
/// As `weave`.
pub unsafe fn weave_gain(rows: *const *const f32, ch: usize, n: usize, out: *mut f32, stride: usize, g0: f32, g1: f32) {
    if g0 == 1.0 && g1 == 1.0 {
        return unsafe { weave(rows, ch, n, out, stride) };
    }
    let rows = unsafe { std::slice::from_raw_parts(rows, ch) };
    let step = if n == 0 { 0.0 } else { (g1 - g0) / n as f32 };
    #[cfg(target_arch = "aarch64")]
    let frames = if ch == 2 && stride == 2 { unsafe { neon::weave_gain2(rows[0], rows[1], n, out, g0, step) } } else { 0 };
    #[cfg(not(target_arch = "aarch64"))]
    let frames = 0;
    for t in frames..n {
        let g = g0 + step * t as f32;
        let o = unsafe { out.add(t * stride) };
        for (c, &row) in rows.iter().enumerate() {
            unsafe { *o.add(c) += g * *row.add(t) };
        }
    }
}

/// The largest magnitude among `len` samples. One that is not finite gives
/// infinity or NaN (their bits lie above every finite magnitude's).
///
/// # Safety
/// `x` is valid for `len` samples.
pub unsafe fn peak(x: *const f32, len: usize) -> f32 {
    let x = unsafe { std::slice::from_raw_parts(x, len) };
    f32::from_bits(x.iter().fold(0u32, |m, v| m.max(v.to_bits() & 0x7fff_ffff)))
}

#[cfg(target_arch = "aarch64")]
mod neon {
    use super::{MAX_CH, TILE};
    use std::arch::aarch64::*;

    /// What a group's loop does with a row.
    const STORE: usize = 0;
    const ADD: usize = 1;
    /// By the mask, per row.
    const MIXED: usize = 2;

    /// Four vectors of four (frames of four channels, or rows of four
    /// samples) turned the other way.
    #[inline(always)]
    unsafe fn turn(v: [float32x4_t; 4]) -> [float32x4_t; 4] {
        unsafe {
            let (a, b) = (vtrn1q_f32(v[0], v[1]), vtrn2q_f32(v[0], v[1]));
            let (c, d) = (vtrn1q_f32(v[2], v[3]), vtrn2q_f32(v[2], v[3]));
            [
                vcombine_f32(vget_low_f32(a), vget_low_f32(c)),
                vcombine_f32(vget_low_f32(b), vget_low_f32(d)),
                vcombine_f32(vget_high_f32(a), vget_high_f32(c)),
                vcombine_f32(vget_high_f32(b), vget_high_f32(d)),
            ]
        }
    }

    /// Four channels of `len` frames (a multiple of four) from frame `t0`:
    /// `x` at the first of the four in the source's first frame, `ch` floats
    /// a frame; `rows` their four rows; bit j of `first`: row j is stored
    /// (MIXED only). The first NEW rows are not written (a last group that
    /// reaches back over channels already done). With SCAN, `max` gets the
    /// largest |x| (as bits) of what each of the four rows now holds there
    /// (0 for a row not written).
    type Group = unsafe fn(x: *const f32, ch: usize, t0: usize, len: usize, rows: *const *mut f32, first: u64, max: *mut u32);

    #[inline(never)]
    unsafe fn group<const MODE: usize, const NEW: usize, const SCAN: bool>(x: *const f32, ch: usize, t0: usize, len: usize, rows: *const *mut f32, first: u64, max: *mut u32) {
        let rows = unsafe { *(rows as *const [*mut f32; 4]) };
        let mut m = unsafe { [vdupq_n_u32(0); 4] };
        for f in (t0..t0 + len).step_by(4) {
            unsafe {
                let r = turn(std::array::from_fn(|k| vld1q_f32(x.add((f + k) * ch))));
                for j in NEW..4 {
                    let o = rows[j].add(f);
                    let store = match MODE {
                        STORE => true,
                        ADD => false,
                        _ => first >> j & 1 != 0,
                    };
                    let y = if store { r[j] } else { vaddq_f32(r[j], vld1q_f32(o)) };
                    vst1q_f32(o, y);
                    if SCAN {
                        m[j] = vmaxq_u32(m[j], vreinterpretq_u32_f32(vabsq_f32(y)));
                    }
                }
            }
        }
        if SCAN {
            for (j, mj) in m.iter().enumerate() {
                unsafe { *max.add(j) = vmaxvq_u32(*mj) };
            }
        }
    }

    macro_rules! groups {
        ($scan:literal) => {
            [
                [group::<STORE, 0, $scan>, group::<STORE, 1, $scan>, group::<STORE, 2, $scan>, group::<STORE, 3, $scan>],
                [group::<ADD, 0, $scan>, group::<ADD, 1, $scan>, group::<ADD, 2, $scan>, group::<ADD, 3, $scan>],
                [group::<MIXED, 0, $scan>, group::<MIXED, 1, $scan>, group::<MIXED, 2, $scan>, group::<MIXED, 3, $scan>],
            ]
        };
    }

    /// `[SCAN][MODE][NEW]`.
    static GROUP: [[[Group; 4]; 3]; 2] = [groups!(false), groups!(true)];

    /// Each group's loop for a call, by what its four rows take: the loop,
    /// the group's first channel, its four `first` bits, how many of its
    /// channels are not new.
    #[inline(always)]
    fn plan(ch: usize, first: u64, scan: bool) -> [(Group, usize, u64, usize); MAX_CH / 4] {
        let mut plan = [(GROUP[0][0][0], 0usize, 0u64, 0usize); MAX_CH / 4];
        for (gi, p) in plan[..ch.div_ceil(4)].iter_mut().enumerate() {
            // The last group reaches back over channels already done: only its new ones count.
            let g = (4 * gi).min(ch - 4);
            let new = 4 * gi - g;
            let bits = first >> g & 0xf;
            let live = 0xf & (0xf << new);
            let mode = if bits & live == live {
                STORE
            } else if bits & live == 0 {
                ADD
            } else {
                MIXED
            };
            *p = (GROUP[scan as usize][mode][new], g, bits, new);
        }
        plan
    }

    /// The whole fours of `n` frames, scanned (`super::spread_scan`); returns how many frames that was.
    #[inline(always)]
    pub unsafe fn spread_scan(x: *const f32, ch: usize, n: usize, rows: &[*mut f32], first: u64, bits: &mut [super::Bits], max: &mut [u32]) -> usize {
        let whole = n / 4 * 4;
        let mut note = |c: usize, g: usize, m: u32| {
            bits[c][g >> 6] |= u64::from(m != 0) << (g & 63);
            max[c] = max[c].max(m);
        };
        let groups = if ch >= 4 { plan(ch, first, true) } else { plan(4, 0, true) };
        let mut t0 = 0;
        while t0 < whole {
            let len = TILE.min(whole - t0);
            let g = t0 / TILE;
            if ch >= 4 {
                for &(run, c0, fb, new) in &groups[..ch.div_ceil(4)] {
                    let mut m = [0u32; 4];
                    unsafe { run(x.add(c0), ch, t0, len, rows.as_ptr().add(c0), fb, m.as_mut_ptr()) };
                    for j in new..4 {
                        note(c0 + j, g, m[j]);
                    }
                }
            } else {
                // One, two or three channels: a de-interleaving load, a tile at a time.
                let mut m = unsafe { [vdupq_n_u32(0); 3] };
                for f in (t0..t0 + len).step_by(4) {
                    let v: [float32x4_t; 3] = unsafe {
                        match ch {
                            1 => [vld1q_f32(x.add(f)); 3],
                            2 => {
                                let v = vld2q_f32(x.add(2 * f));
                                [v.0, v.1, v.1]
                            }
                            _ => {
                                let v = vld3q_f32(x.add(3 * f));
                                [v.0, v.1, v.2]
                            }
                        }
                    };
                    for c in 0..ch {
                        unsafe {
                            let o = rows.get_unchecked(c).add(f);
                            let y = if first >> c & 1 != 0 { v[c] } else { vaddq_f32(v[c], vld1q_f32(o)) };
                            vst1q_f32(o, y);
                            m[c] = vmaxq_u32(m[c], vreinterpretq_u32_f32(vabsq_f32(y)));
                        }
                    }
                }
                for c in 0..ch {
                    note(c, g, unsafe { vmaxvq_u32(m[c]) });
                }
            }
            t0 += len;
        }
        whole
    }

    /// The whole fours of `n` frames; returns how many frames that was.
    #[inline(always)]
    pub unsafe fn spread(x: *const f32, ch: usize, n: usize, rows: &[*mut f32], first: u64) -> usize {
        let whole = n / 4 * 4;
        let put = |c: usize, f: usize, v: float32x4_t| unsafe {
            let o = rows.get_unchecked(c).add(f);
            vst1q_f32(o, if first >> c & 1 != 0 { v } else { vaddq_f32(v, vld1q_f32(o)) });
        };
        match ch {
            1 => {
                for f in (0..whole).step_by(4) {
                    put(0, f, unsafe { vld1q_f32(x.add(f)) });
                }
            }
            2 => {
                for f in (0..whole).step_by(4) {
                    let v = unsafe { vld2q_f32(x.add(2 * f)) };
                    put(0, f, v.0);
                    put(1, f, v.1);
                }
            }
            3 => {
                for f in (0..whole).step_by(4) {
                    let v = unsafe { vld3q_f32(x.add(3 * f)) };
                    put(0, f, v.0);
                    put(1, f, v.1);
                    put(2, f, v.2);
                }
            }
            _ => {
                // Each group's loop, once a call: by what its four rows take.
                let groups = plan(ch, first, false);
                let mut t0 = 0;
                while t0 < whole {
                    let len = TILE.min(whole - t0);
                    for &(run, g, bits, _) in &groups[..ch.div_ceil(4)] {
                        unsafe { run(x.add(g), ch, t0, len, rows.as_ptr().add(g), bits, std::ptr::null_mut()) };
                    }
                    t0 += len;
                }
            }
        }
        whole
    }

    #[inline(always)]
    pub unsafe fn pan1_stereo(x: *const f32, n: usize, g0: f32, g1: f32, out: *mut f32) -> usize {
        let whole = n / 4 * 4;
        unsafe {
            let (g0, g1) = (vdupq_n_f32(g0), vdupq_n_f32(g1));
            for t in (0..whole).step_by(4) {
                let v = vld1q_f32(x.add(t));
                let mut o = vld2q_f32(out.add(2 * t));
                // (a product and a sum, not one fused step: the arithmetic of the plain loop)
                o.0 = vaddq_f32(o.0, vmulq_f32(g0, v));
                o.1 = vaddq_f32(o.1, vmulq_f32(g1, v));
                vst2q_f32(out.add(2 * t), o);
            }
        }
        whole
    }

    /// The whole fours of `n` stereo frames, each row times the gain of its
    /// frame (`g0 + step * t`: a product and a sum, the arithmetic of the
    /// plain loop); returns how many frames that was.
    #[inline(always)]
    pub unsafe fn weave_gain2(l: *const f32, r: *const f32, n: usize, out: *mut f32, g0: f32, step: f32) -> usize {
        let whole = n / 4 * 4;
        unsafe {
            let lane = [0.0f32, 1.0, 2.0, 3.0];
            let (vg0, vstep, lanes) = (vdupq_n_f32(g0), vdupq_n_f32(step), vld1q_f32(lane.as_ptr()));
            for t in (0..whole).step_by(4) {
                // g0 + step * (t + lane), as the plain loop computes it
                let g = vaddq_f32(vg0, vmulq_f32(vstep, vaddq_f32(vdupq_n_f32(t as f32), lanes)));
                let mut o = vld2q_f32(out.add(2 * t));
                o.0 = vaddq_f32(o.0, vmulq_f32(g, vld1q_f32(l.add(t))));
                o.1 = vaddq_f32(o.1, vmulq_f32(g, vld1q_f32(r.add(t))));
                vst2q_f32(out.add(2 * t), o);
            }
        }
        whole
    }

    /// The whole fours of `n` frames for the channels it takes in vectors;
    /// returns how many frames and how many channels that was.
    #[inline(always)]
    pub unsafe fn weave(rows: &[*const f32], n: usize, out: *mut f32, stride: usize) -> (usize, usize) {
        let whole = n / 4 * 4;
        if rows.len() == 2 && stride == 2 {
            let (l, r) = (rows[0], rows[1]);
            for t in (0..whole).step_by(4) {
                unsafe {
                    let mut o = vld2q_f32(out.add(2 * t));
                    o.0 = vaddq_f32(o.0, vld1q_f32(l.add(t)));
                    o.1 = vaddq_f32(o.1, vld1q_f32(r.add(t)));
                    vst2q_f32(out.add(2 * t), o);
                }
            }
            return (whole, 2);
        }
        let ch = rows.len();
        if ch < 4 {
            return (0, 0);
        }
        // The last group of a count that is no multiple of four reaches back
        // over channels already done: only its new ones are added to.
        let last: Option<WeaveGroup> = [None, Some(weave_group::<3> as WeaveGroup), Some(weave_group::<2>), Some(weave_group::<1>)][ch % 4];
        let mut t0 = 0;
        while t0 < whole {
            let len = TILE.min(whole - t0);
            for g in (0..ch / 4 * 4).step_by(4) {
                unsafe { weave_group::<0>(rows.as_ptr().add(g), t0, len, out.add(g), stride) };
            }
            if let Some(last) = last {
                unsafe { last(rows.as_ptr().add(ch - 4), t0, len, out.add(ch - 4), stride) };
            }
            t0 += len;
        }
        (whole, ch)
    }

    type WeaveGroup = unsafe fn(rows: *const *const f32, t0: usize, len: usize, out: *mut f32, stride: usize);

    /// Four rows of `len` samples (a multiple of four) from sample `t0`
    /// added onto four channels of the frames at `out` (at the first of the
    /// four in the first frame); the first NEW of the four keep what they
    /// hold.
    #[inline(never)]
    unsafe fn weave_group<const NEW: usize>(rows: *const *const f32, t0: usize, len: usize, out: *mut f32, stride: usize) {
        let rows = unsafe { *(rows as *const [*const f32; 4]) };
        let keep: [u32; 4] = std::array::from_fn(|j| if j < NEW { 0 } else { u32::MAX });
        for t in (t0..t0 + len).step_by(4) {
            unsafe {
                let f = turn(std::array::from_fn(|k| vld1q_f32(rows[k].add(t))));
                let new = vld1q_u32(keep.as_ptr());
                for (k, &v) in f.iter().enumerate() {
                    let o = out.add((t + k) * stride);
                    let was = vld1q_f32(o);
                    let sum = vaddq_f32(was, v);
                    vst1q_f32(o, if NEW == 0 { sum } else { vbslq_f32(new, sum, was) });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise(seed: &mut u32, n: usize) -> Vec<f32> {
        (0..n)
            .map(|_| {
                *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (*seed >> 8) as f32 / 16_777_216.0 - 0.5
            })
            .collect()
    }

    fn bits(v: &[f32]) -> Vec<u32> {
        v.iter().map(|x| x.to_bits()).collect()
    }

    /// Whole tiles, a tile and a part, fewer than four frames, the phone's cycles.
    const FRAMES: [usize; 8] = [1, 3, 4, 31, 37, 64, 441, 480];

    #[test]
    fn spread_is_the_plain_loop_to_the_bit() {
        let mut seed = 7;
        for ch in 1..=MAX_CH {
            for n in FRAMES {
                let x = noise(&mut seed, n * ch);
                let before = noise(&mut seed, n * ch);
                // all stored, all added to, and three mixtures (among them whole groups of either kind)
                for first in [u64::MAX, 0, 0x5555_5555_5555_5555 ^ 0x4924_9249_2492_4924, 0x0f0f_00ff_f0f0_ff0f, 0xffff_fff0_0000_000f] {
                    let mut want = before.clone();
                    for c in 0..ch {
                        for f in 0..n {
                            let v = x[f * ch + c];
                            want[c * n + f] = if first >> c & 1 != 0 { v } else { want[c * n + f] + v };
                        }
                    }
                    let mut got = before.clone();
                    let rows: Vec<*mut f32> = (0..ch).map(|c| got[c * n..].as_mut_ptr()).collect();
                    unsafe { spread(x.as_ptr(), ch, n, rows.as_ptr(), first) };
                    assert_eq!(bits(&got), bits(&want), "{ch} channels, {n} frames, first {first:#x}");
                }
            }
        }
    }

    #[test]
    fn spread_scan_spreads_as_spread_and_tells_what_the_rows_hold() {
        let mut seed = 23;
        for ch in 1..=MAX_CH {
            for n in FRAMES {
                let mut x = noise(&mut seed, n * ch);
                // A channel of zeros, one of negative zeros, a granule of silence in every channel.
                for f in 0..n {
                    if ch > 2 {
                        x[f * ch + 1] = 0.0;
                        x[f * ch + 2] = -0.0;
                    }
                    if (32..64).contains(&f) {
                        x[f * ch..(f + 1) * ch].fill(0.0);
                    }
                }
                if n > 40 && ch > 4 {
                    x[40 * ch + 4] = f32::NAN;
                }
                let mut before = noise(&mut seed, n * ch);
                // (a row that is added to and stays silent)
                before[n..(2 * n).min(n * ch)].fill(0.0);
                for first in [u64::MAX, 0, 0x5555_5555_5555_5555 ^ 0x4924_9249_2492_4924, 0x0f0f_00ff_f0f0_ff0f] {
                    let mut want = before.clone();
                    let rows: Vec<*mut f32> = (0..ch).map(|c| want[c * n..].as_mut_ptr()).collect();
                    unsafe { spread(x.as_ptr(), ch, n, rows.as_ptr(), first) };
                    let mut got = before.clone();
                    let rows: Vec<*mut f32> = (0..ch).map(|c| got[c * n..].as_mut_ptr()).collect();
                    let (mut gb, mut gm) = (vec![[9u64; 4]; ch], vec![9u32; ch]);
                    unsafe { spread_scan(x.as_ptr(), ch, n, rows.as_ptr(), first, gb.as_mut_ptr(), gm.as_mut_ptr()) };
                    assert_eq!(bits(&got), bits(&want), "{ch} channels, {n} frames, first {first:#x}: the samples");
                    for c in 0..ch {
                        let row = &want[c * n..(c + 1) * n];
                        let mut wb = [0u64; 4];
                        for (g, t) in row.chunks(TILE).enumerate() {
                            wb[g >> 6] |= u64::from(t.iter().any(|v| v.to_bits() & 0x7fff_ffff != 0)) << (g & 63);
                        }
                        let wm = row.iter().fold(0u32, |m, v| m.max(v.to_bits() & 0x7fff_ffff));
                        assert_eq!((gb[c], gm[c]), (wb, wm), "{ch} channels, {n} frames, first {first:#x}: channel {c}'s scan");
                        assert_eq!(unsafe { scan(row.as_ptr(), n) }, (wb, wm), "scan");
                    }
                }
            }
        }
    }

    #[test]
    fn fade_is_the_plain_loop_to_the_bit() {
        let mut seed = 11;
        for ch in [1usize, 2, 3, 4, 6, 7, 12, 26, 64] {
            for n in FRAMES {
                for (w0, w1) in [(0.0f32, 0.3f32), (0.7, 1.0), (0.9, 0.25)] {
                    let x = noise(&mut seed, n * ch);
                    let (sp0, pl0) = (noise(&mut seed, n * ch), noise(&mut seed, n * ch));
                    let (mut sp, mut pl) = (sp0.clone(), pl0.clone());
                    let d = (w1 - w0) / n as f32;
                    for c in 0..ch {
                        for t in 0..n {
                            let w = w0 + d * (t + 1) as f32;
                            let v = x[t * ch + c];
                            sp[c * n + t] += w * v;
                            pl[c * n + t] += (1.0 - w) * v;
                        }
                    }
                    let (mut gs, mut gp) = (sp0.clone(), pl0.clone());
                    let rs: Vec<*mut f32> = (0..ch).map(|c| gs[c * n..].as_mut_ptr()).collect();
                    let rp: Vec<*mut f32> = (0..ch).map(|c| gp[c * n..].as_mut_ptr()).collect();
                    unsafe { fade(x.as_ptr(), ch, n, rs.as_ptr(), rp.as_ptr(), w0, w1) };
                    assert_eq!((bits(&gs), bits(&gp)), (bits(&sp), bits(&pl)), "{ch} channels, {n} frames, {w0} to {w1}");
                }
            }
        }
    }

    #[test]
    fn direct_adds_each_channel_on_its_output_channel() {
        let mut seed = 13;
        for ch in 1..=26usize {
            for n in FRAMES {
                // as they are; then on a wider output, in another order
                let same: Vec<u8> = (0..ch as u8).collect();
                let turned: Vec<u8> = (0..ch as u8).map(|j| (ch as u8 - 1 - j) + 1).collect();
                for (map, stride) in [(same, ch), (turned, ch + 2)] {
                    let x = noise(&mut seed, n * ch);
                    let before = noise(&mut seed, n * stride);
                    let mut want = before.clone();
                    for t in 0..n {
                        for j in 0..ch {
                            want[t * stride + map[j] as usize] += x[t * ch + j];
                        }
                    }
                    let mut got = before.clone();
                    unsafe { direct(x.as_ptr(), ch, n, map.as_ptr(), got.as_mut_ptr(), stride) };
                    assert_eq!(bits(&got), bits(&want), "{ch} channels, {n} frames, stride {stride}");
                }
            }
        }
    }

    #[test]
    fn pan1_stereo_is_the_plain_loop_to_the_bit() {
        let mut seed = 17;
        for n in FRAMES {
            for (g0, g1) in [(0.70710677f32, 0.70710677f32), (1.0, 0.0), (0.0, -0.3)] {
                let x = noise(&mut seed, n);
                let before = noise(&mut seed, 2 * n);
                let mut want = before.clone();
                for t in 0..n {
                    want[2 * t] += g0 * x[t];
                    want[2 * t + 1] += g1 * x[t];
                }
                let mut got = before.clone();
                unsafe { pan1_stereo(x.as_ptr(), n, g0, g1, got.as_mut_ptr()) };
                assert_eq!(bits(&got), bits(&want), "{n} frames, gains {g0} {g1}");
            }
        }
    }

    #[test]
    fn weave_adds_rows_into_frames() {
        let mut seed = 19;
        for ch in 1..=26usize {
            for n in FRAMES {
                for stride in [ch, ch + 3] {
                    let rows_v = noise(&mut seed, n * ch);
                    let before = noise(&mut seed, n * stride);
                    let mut want = before.clone();
                    for t in 0..n {
                        for c in 0..ch {
                            want[t * stride + c] += rows_v[c * n + t];
                        }
                    }
                    let mut got = before.clone();
                    let rows: Vec<*const f32> = (0..ch).map(|c| rows_v[c * n..].as_ptr()).collect();
                    unsafe { weave(rows.as_ptr(), ch, n, got.as_mut_ptr(), stride) };
                    assert_eq!(bits(&got), bits(&want), "{ch} channels, {n} frames, stride {stride}");
                }
            }
        }
    }

    #[test]
    fn peak_is_the_largest_magnitude_and_tells_what_is_not_finite() {
        let x = [0.25f32, -0.75, 0.5, -0.0];
        assert_eq!(unsafe { peak(x.as_ptr(), 4) }, 0.75);
        let y = [0.25f32, f32::NEG_INFINITY, 0.5];
        assert!(!(unsafe { peak(y.as_ptr(), 3) } <= 1.0));
        let z = [0.25f32, f32::NAN, 0.5];
        assert!(!(unsafe { peak(z.as_ptr(), 3) } <= 1.0));
    }
    /// `weave_gain` is the plain loop, frame for frame, in every shape; and
    /// a gain of one throughout is `weave`.
    #[test]
    fn weave_gain_is_the_plain_loop() {
        let mut x = 0x9e37_79b9u32;
        let mut noise = || {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            (x >> 8) as f32 / 8_388_608.0 - 1.0
        };
        for (ch, stride) in [(1usize, 1usize), (2, 2), (2, 3), (4, 4), (6, 8)] {
            for n in [1usize, 3, 4, 63, 64, 480, 961] {
                let rows: Vec<Vec<f32>> = (0..ch).map(|_| (0..n).map(|_| noise()).collect()).collect();
                let ptrs: Vec<*const f32> = rows.iter().map(|r| r.as_ptr()).collect();
                let base: Vec<f32> = (0..n * stride).map(|_| noise()).collect();
                for (g0, g1) in [(0.0f32, 1.0f32), (0.75, 0.25), (0.5, 0.5), (1.0, 1.0)] {
                    let mut got = base.clone();
                    unsafe { weave_gain(ptrs.as_ptr(), ch, n, got.as_mut_ptr(), stride, g0, g1) };
                    let mut want = base.clone();
                    let step = (g1 - g0) / n as f32;
                    for t in 0..n {
                        for c in 0..ch {
                            let g = if g0 == 1.0 && g1 == 1.0 { 1.0 } else { g0 + step * t as f32 };
                            want[t * stride + c] += g * rows[c][t];
                        }
                    }
                    assert_eq!(got, want, "{ch} channels, stride {stride}, {n} frames, gain {g0} to {g1}");
                }
            }
        }
    }
}
