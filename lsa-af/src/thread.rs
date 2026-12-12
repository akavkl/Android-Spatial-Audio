//! One AudioFlinger mixer thread: its sources, buses and engines, and the
//! render that runs once per mix cycle (`docs/design.md`).
//!
//! Who calls what:
//! - setup (binder threads, or the mixer thread between renders, under
//!   AudioFlinger's thread lock): `create`, `reconfig`, `attach`. They may allocate.
//! - the mixer thread: `render`, `source_flags`, `standby`, `device_changed`,
//!   `detach` (a track can be destroyed there). No allocation, no free, no
//!   lock, no I/O; a futex wake of the manager when it needs something (as
//!   lsa-core's `begin` wakes its worker).
//! - the manager (`ctx`): the facts and parameters, engines, frees. What the
//!   mixer thread may still be reading is freed only once its render
//!   sequence has moved on (`retire`, `reclaim`).

use std::cell::UnsafeCell;
use std::ptr;
use std::sync::atomic::Ordering::{AcqRel, Acquire, Relaxed, Release, SeqCst};
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicU64, AtomicUsize};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use lsa_core::config::{DeviceFacts, Mode};
use lsa_core::engine::prefault;
use lsa_core::geometry::unit;
use lsa_core::hrtf::ONSET_MARGIN_SAMPLES;
use lsa_core::objects::Interp;
use lsa_core::positions::{IS_LFE, N_POS};
use lsa_core::render::{DenormalGuard, Sink};
use lsa_core::rotation::{self, COEFFS};
use lsa_core::sh::NCH;

use crate::control;
use crate::ctx::Ctx;
use crate::devices;
use crate::engine::{self, Engine, IDLE_S, ROLES, Role};
use crate::layout::{self, Layout};
use crate::pose;

/// Sources (tracks and session chains) one thread takes at most.
pub const MAX_SOURCES: usize = 64;
/// `lsa_source_flags`: the track was mixed into its slot this cycle.
pub const F_ACTIVE: u32 = 1;
/// The track may be spatialized (AudioFlinger's policy for its attributes).
pub const F_ELIGIBLE: u32 = 2;

const FREE: u32 = 0;
const CLAIMED: u32 = 1;
const LIVE: u32 = 2;
const DETACHED: u32 = 3;
const RETIRING: u32 = 4;

/// A source's switch between spatial and plain is crossfaded over this long.
const FADE_S: f32 = 0.02;
/// Frames of a source mixed into the buses at a time (a 64-channel source's
/// are 8 KB).
const MIX_FRAMES: usize = 32;
/// The bed objects glide to new directions (the device's `angles` changed)
/// over this long (ms).
const PLACE_RAMP_MS: f64 = 10.0;
/// An engine whose role had no source for this long is freed.
pub const GRACE: Duration = Duration::from_secs(30);
/// Devices one output plays at once (a ring tone on the speaker and a headset).
pub const MAX_DEVICES: usize = 4;
const ADDR_WORDS: usize = 8;
const IDENTITY: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
/// `want_at` before a role was ever wanted.
const NEVER: u64 = u64::MAX;

/// What the manager computes for the mixer thread (published by pointer
/// swap; read once per render).
pub struct Params {
    /// The engines' configuration serial (`begin`): changes with the facts
    /// and with everything else a design depends on.
    pub serial: u32,
    pub rate: u32,
    /// The spatial roles' mode: the settings' `mode` for the device, `auto`
    /// resolved by the framework's mode for it, else its type.
    pub mode: Mode,
    /// The device the thread plays into (`audio_devices_t`).
    pub device_type: u32,
    /// The output's channels: channel c plays core position `out_pos[c]`.
    pub out_n: usize,
    pub out_pos: [u8; 26],
    /// Android position bit k is core position `obj_pos[k]`.
    pub obj_pos: [u8; 26],
    /// Where each Android position is heard (unit vectors, the core's frame;
    /// the device's `angles` setting).
    pub dirs: [[f64; 3]; 26],
    /// Samples the headphones' LFE path waits, to stay with the bed objects
    /// (the filters' onset margin and the objects' interpolator).
    pub lfe_delay: usize,
}

struct Source {
    state: AtomicU32,
    /// Counts attaches: a new source starts at its target (no crossfade).
    epoch: AtomicU32,
    active: AtomicBool,
    eligible: AtomicBool,
    /// Written while CLAIMED by the attaching thread, read after LIVE.
    layout: UnsafeCell<Layout>,
    buf: AtomicPtr<f32>,
    len: AtomicUsize,
}

impl Default for Source {
    fn default() -> Source {
        Source {
            state: AtomicU32::new(FREE),
            epoch: AtomicU32::new(0),
            active: AtomicBool::new(false),
            eligible: AtomicBool::new(false),
            layout: UnsafeCell::new(Layout::Acn { channels: 0 }),
            buf: AtomicPtr::new(ptr::null_mut()),
            len: AtomicUsize::new(0),
        }
    }
}

/// The mixer thread's buses, planar, `cap` samples per channel: index 0
/// spatial, 1 plain.
struct Buses {
    bed: [Vec<f32>; 2],
    acn: [Vec<f32>; 2],
    silent: Vec<f32>,
    /// The headphones' LFE path: two rings of `lfe_len` (a power of two).
    lfe: Vec<f32>,
    lfe_len: usize,
}

impl Buses {
    fn new(cap: usize) -> Box<Buses> {
        let v = |n: usize| {
            let mut v = vec![0.0f32; n];
            prefault(&mut v);
            v
        };
        // The longest LFE delay is the onset margin plus the interpolator at 192 kHz (well below 4096).
        let lfe_len = (cap + 4096).next_power_of_two();
        Box::new(Buses {
            bed: [v(N_POS * cap), v(N_POS * cap)],
            acn: [v(NCH * cap), v(NCH * cap)],
            silent: v(cap),
            lfe: v(2 * lfe_len),
            lfe_len,
        })
    }
}

/// What the buses hold this call: bed positions, and Ambisonics channels.
#[derive(Clone, Copy, Default)]
struct Used {
    bed: u64,
    acn: usize,
}

/// The mixer thread's own state (no other thread touches it).
struct Rt {
    w: [f32; MAX_SOURCES],
    epoch: [u32; MAX_SOURCES],
    pose_seq: u32,
    rot: [[f64; 3]; 3],
    /// The scene's rotation for the head pose: the last call's end and this call's.
    m_from: [f64; COEFFS],
    m_to: [f64; COEFFS],
    commit: f32,
    /// The bed engine (address) and the parameters (serial) its objects were placed for.
    placed: (usize, u32),
    lfe_at: usize,
    lfe_quiet: usize,
    lfe_delay: usize,
}

/// What the manager frees once the mixer thread no longer reads it.
pub enum Retired {
    Engine(#[allow(dead_code)] Box<Engine>),
    Params(#[allow(dead_code)] Box<Params>),
    Source(usize),
}

/// AudioFlinger's latest device list for the thread (`device_changed`): a
/// seqlock, one writer at a time (AudioFlinger's thread lock).
struct DeviceRequest {
    seq: AtomicU32,
    n: AtomicU32,
    types: [AtomicU32; MAX_DEVICES],
    addrs: [[AtomicU64; ADDR_WORDS]; MAX_DEVICES],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Devices {
    pub types: Vec<u32>,
    pub addrs: Vec<String>,
}

/// The manager's bookkeeping for the thread.
pub struct Mgr {
    dev_seq: u32,
    config_seq: u32,
    epoch: u32,
    pub devices: Devices,
    last_frames: u64,
    progress: Instant,
}

pub struct ThreadShared {
    pub ctx: &'static Ctx,
    pub id: u32,
    /// Frames per call at most (AudioFlinger's mix period): slots and buses.
    pub cap: usize,
    rate: AtomicU32,
    out_mask: AtomicU32,
    /// Odd while a mixer-thread entry runs (`enter`/`leave`).
    seq: AtomicU64,
    /// Frames rendered.
    frames: AtomicU64,
    sources: [Source; MAX_SOURCES],
    engines: [AtomicPtr<Engine>; 4],
    params: AtomicPtr<Params>,
    buses: AtomicPtr<Buses>,
    rt: UnsafeCell<Rt>,
    /// Per role, `frames` when a source last fed it.
    want_at: [AtomicU64; 4],
    /// Roles the mixer thread has sources for and no engine.
    need: AtomicU32,
    dev: DeviceRequest,
    config_seq: AtomicU32,
    facts: Mutex<Arc<DeviceFacts>>,
    statuses: [Mutex<String>; 4],
    retired: Mutex<Vec<(u64, Retired)>>,
    /// `lsa_thread_destroy` ran: the manager frees it.
    pub dead: AtomicBool,
    standby: AtomicBool,
    latency: AtomicU32,
    pub mgr: Mutex<Mgr>,
}

// The UnsafeCells are the mixer thread's (`rt`) or written before the
// source is published (`Source::layout`); everything else is atomic or locked.
unsafe impl Sync for ThreadShared {}
unsafe impl Send for ThreadShared {}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl ThreadShared {
    /// A new thread (setup: allocates). `out_mask`: the output's channel
    /// mask; `device`: the device it plays into now (type and address), so its
    /// first parameters are already the device's.
    pub fn create(ctx: &'static Ctx, id: u32, rate: u32, frames: usize, out_mask: u32, device: (u32, &str)) -> Arc<ThreadShared> {
        let t = Arc::new(ThreadShared {
            ctx,
            id,
            cap: frames.max(1),
            rate: AtomicU32::new(rate),
            out_mask: AtomicU32::new(out_mask),
            seq: AtomicU64::new(0),
            frames: AtomicU64::new(0),
            sources: std::array::from_fn(|_| Source::default()),
            engines: Default::default(),
            params: AtomicPtr::new(ptr::null_mut()),
            buses: AtomicPtr::new(ptr::null_mut()),
            rt: UnsafeCell::new(Rt {
                w: [0.0; MAX_SOURCES],
                epoch: [0; MAX_SOURCES],
                pose_seq: u32::MAX,
                rot: IDENTITY,
                m_from: [0.0; COEFFS],
                m_to: [0.0; COEFFS],
                commit: 0.0,
                placed: (0, 0),
                lfe_at: 0,
                lfe_quiet: usize::MAX / 2,
                lfe_delay: 0,
            }),
            want_at: std::array::from_fn(|_| AtomicU64::new(NEVER)),
            need: AtomicU32::new(0),
            dev: DeviceRequest {
                seq: AtomicU32::new(0),
                n: AtomicU32::new(0),
                types: Default::default(),
                addrs: Default::default(),
            },
            config_seq: AtomicU32::new(0),
            facts: Mutex::new(Arc::new(DeviceFacts::from_text(""))),
            statuses: Default::default(),
            retired: Mutex::new(Vec::new()),
            dead: AtomicBool::new(false),
            standby: AtomicBool::new(true),
            latency: AtomicU32::new(0),
            mgr: Mutex::new(Mgr { dev_seq: 0, config_seq: 0, epoch: 0, devices: Devices::default(), last_frames: 0, progress: Instant::now() }),
        });
        {
            let rt = unsafe { &mut *t.rt.get() };
            rotation::matrix(&IDENTITY, &mut rt.m_to);
            rt.m_from = rt.m_to;
        }
        // Parameters at once (the mixer thread renders nothing without them),
        // and the manager to keep them current.
        let d = if device.0 == devices::NONE {
            Devices::default()
        } else {
            Devices { types: vec![device.0], addrs: vec![device.1.to_string()] }
        };
        t.refresh(&d);
        lock(&t.mgr).devices = d;
        ctx.register(&t);
        t
    }

    /// A new rate or output mask (setup, between renders). Calls of more than
    /// `cap` frames need a new thread.
    pub fn reconfig(&self, rate: u32, frames: usize, out_mask: u32) -> bool {
        self.rate.store(rate, Release);
        self.out_mask.store(out_mask, Release);
        self.config_seq.fetch_add(1, AcqRel);
        self.ctx.wake();
        frames <= self.cap
    }

    pub fn facts(&self) -> Arc<DeviceFacts> {
        lock(&self.facts).clone()
    }

    pub fn set_status(&self, role: Role, text: &str) {
        let mut s = lock(&self.statuses[role.index()]);
        s.clear();
        s.push_str(text);
    }

    pub fn status(&self, role: Role, out: &mut dyn std::fmt::Write) {
        let _ = out.write_str(&lock(&self.statuses[role.index()]));
    }

    /// The latency the thread's engines report (samples, the largest).
    pub fn latency(&self) -> u32 {
        self.latency.load(Relaxed)
    }

    // ----- sources (setup / any thread) -----

    /// A source of this channel mask: its slot (`cap` frames, interleaved
    /// float, owned here), and its index. None for a mask LSA does not take
    /// or with every slot taken. Setup only (allocates).
    pub fn attach(&self, mask: u32, eligible: bool) -> Option<(usize, *mut f32)> {
        let lay = layout::parse(mask)?;
        if self.buses.load(Acquire).is_null() {
            let b = Box::into_raw(Buses::new(self.cap));
            if self.buses.compare_exchange(ptr::null_mut(), b, AcqRel, Acquire).is_err() {
                drop(unsafe { Box::from_raw(b) });
            }
        }
        let len = self.cap * lay.channels();
        let mut buf = vec![0.0f32; len].into_boxed_slice();
        prefault(&mut buf);
        let p = Box::into_raw(buf) as *mut f32;
        for (k, s) in self.sources.iter().enumerate() {
            if s.state.compare_exchange(FREE, CLAIMED, AcqRel, Relaxed).is_ok() {
                unsafe { *s.layout.get() = lay };
                s.buf.store(p, Relaxed);
                s.len.store(len, Relaxed);
                s.eligible.store(eligible, Relaxed);
                s.active.store(false, Relaxed);
                s.epoch.fetch_add(1, Relaxed);
                s.state.store(LIVE, Release);
                // The manager makes the engine it needs before AudioFlinger starts the track.
                self.ctx.wake();
                return Some((k, p));
            }
        }
        drop(unsafe { Box::from_raw(ptr::slice_from_raw_parts_mut(p, len)) });
        None
    }

    /// The source is gone (AudioMixer no longer writes its slot): the
    /// manager frees the slot once the mixer thread no longer reads it.
    pub fn detach(&self, k: usize) {
        if let Some(s) = self.sources.get(k)
            && s.state.compare_exchange(LIVE, DETACHED, AcqRel, Relaxed).is_ok()
        {
            self.ctx.wake();
        }
    }

    /// The mixer thread, per cycle: `F_ACTIVE` when AudioMixer wrote the
    /// slot this cycle, `F_ELIGIBLE` when the track may be spatialized.
    pub fn source_flags(&self, k: usize, flags: u32) {
        if let Some(s) = self.sources.get(k) {
            s.eligible.store(flags & F_ELIGIBLE != 0, Relaxed);
            s.active.store(flags & F_ACTIVE != 0, Relaxed);
        }
    }

    // ----- the mixer thread -----

    fn enter(&self) {
        self.seq.fetch_add(1, SeqCst);
    }

    fn leave(&self) {
        self.seq.fetch_add(1, SeqCst);
    }

    /// AudioFlinger's devices for the thread changed (a request: the manager
    /// works out what follows). Lock-free; at most MAX_DEVICES are kept.
    pub fn device_changed(&self, types: &[u32], addrs: &[&[u8]]) {
        let d = &self.dev;
        let s = d.seq.load(Relaxed);
        d.seq.store(s.wrapping_add(1), Relaxed);
        std::sync::atomic::fence(Release);
        let n = types.len().min(MAX_DEVICES);
        d.n.store(n as u32, Relaxed);
        for i in 0..n {
            d.types[i].store(types[i], Relaxed);
            let a = addrs.get(i).copied().unwrap_or(&[]);
            for w in 0..ADDR_WORDS {
                let mut b = [0u8; 8];
                for (j, x) in b.iter_mut().enumerate() {
                    *x = a.get(w * 8 + j).copied().unwrap_or(0);
                }
                d.addrs[i][w].store(u64::from_le_bytes(b), Relaxed);
            }
        }
        d.seq.store(s.wrapping_add(2), Release);
        self.ctx.wake();
    }

    /// The thread goes to standby: every engine starts over, as a new one
    /// would (nothing played before comes out after), keeping its designs.
    pub fn standby(&self) {
        self.enter();
        for e in &self.engines {
            let e = e.load(SeqCst);
            if !e.is_null() {
                let e = unsafe { &mut *e };
                e.latency = e.inst.restart();
                e.idle = usize::MAX / 2;
            }
        }
        self.standby.store(true, Relaxed);
        self.leave();
    }

    /// Renders `frames` frames of every source into `out` (added to it:
    /// interleaved float, `stride` floats per frame, the output's channels
    /// first). The mixer thread only: no allocation, free, lock or I/O.
    ///
    /// # Safety
    /// `out` is valid for `frames * stride` floats; no other thread renders.
    pub unsafe fn render(&self, frames: usize, out: *mut f32, stride: usize) {
        self.enter();
        unsafe { self.render_in(frames, out, stride) };
        self.leave();
    }

    unsafe fn render_in(&self, frames: usize, out: *mut f32, stride: usize) {
        let p = self.params.load(SeqCst);
        let b = self.buses.load(SeqCst);
        let n = frames.min(self.cap);
        if p.is_null() || b.is_null() || out.is_null() || n == 0 {
            return;
        }
        let (p, b) = unsafe { (&*p, &mut *b) };
        if stride < p.out_n {
            return;
        }
        let rt = unsafe { &mut *self.rt.get() };
        let _dz = DenormalGuard::new();
        let ctl = &self.ctx.control;
        let cap = self.cap;
        self.standby.store(false, Relaxed);
        let headphones = p.mode == Mode::Headphones;

        // The buses: every active source in, by its weight (1 spatial, 0
        // plain; crossfaded on a switch). A bus channel is read only when a
        // source reached it this call (`used`), and the first source to
        // reach it stores its samples: no bus is cleared.
        let spatial_ok = ctl.level() != control::LEVEL_NONE && ctl.device_mode(p.device_type).is_some();
        let stereo = ctl.stereo();
        let step = 1.0 / (FADE_S * p.rate.max(1) as f32);
        let mut used = [Used::default(); 2];
        for (k, s) in self.sources.iter().enumerate() {
            if s.state.load(SeqCst) != LIVE || !s.active.swap(false, Relaxed) {
                continue;
            }
            let lay = unsafe { *s.layout.get() };
            let x = s.buf.load(Relaxed) as *const f32;
            let ch = lay.channels();
            if x.is_null() || s.len.load(Relaxed) < n * ch {
                continue;
            }
            let is_acn = matches!(lay, Layout::Acn { .. });
            let eligible = s.eligible.load(Relaxed) && (ch > 2 || is_acn || stereo);
            let target = if spatial_ok && eligible { 1.0 } else { 0.0 };
            let g = s.epoch.load(Relaxed);
            let w0 = if rt.epoch[k] != g {
                rt.epoch[k] = g;
                target
            } else {
                rt.w[k]
            };
            let w1 = if target > w0 {
                (w0 + step * n as f32).min(target)
            } else if target < w0 {
                (w0 - step * n as f32).max(target)
            } else {
                w0
            };
            rt.w[k] = w1;
            let (cs, off): (usize, &[u8]) = match &lay {
                Layout::Positional { channels, pos } => (*channels, &pos[..*channels]),
                Layout::Acn { channels } => ((*channels).min(NCH), &[]),
            };
            // Which buses it reaches: spatial at weight 1, plain at 0, both while it fades.
            let reach = [w0 != 0.0 || w1 != 0.0, w0 != 1.0 || w1 != 1.0];
            // Per reached bus: its rows for the source's channels, and which hold nothing of this call yet.
            let mut rows = [[ptr::null_mut::<f32>(); NCH]; 2];
            let mut first = [0u64; 2];
            for path in 0..2 {
                if !reach[path] {
                    continue;
                }
                for c in 0..cs {
                    let o = if is_acn { c } else { off[c] as usize };
                    let bus = if is_acn { &mut b.acn[path] } else { &mut b.bed[path] };
                    rows[path][c] = bus[o * cap..o * cap + n].as_mut_ptr();
                    let held = if is_acn { c < used[path].acn } else { used[path].bed >> o & 1 != 0 };
                    first[path] |= u64::from(!held) << c;
                }
                if is_acn {
                    used[path].acn = used[path].acn.max(cs);
                } else {
                    for &o in &off[..cs] {
                        used[path].bed |= 1 << o;
                    }
                }
            }
            if reach[0] != reach[1] {
                // One bus, as it is: a few frames of every channel at a
                // time, so the interleaved frames read stay in the
                // first-level cache while the channels are taken out of them.
                let path = usize::from(reach[1]);
                let mut t0 = 0;
                while t0 < n {
                    let len = MIX_FRAMES.min(n - t0);
                    unsafe { spread(x.add(t0 * ch), ch, len, &rows[path][..cs], t0, first[path]) };
                    t0 += len;
                }
            } else {
                // Fading between the two: rows that hold nothing yet start from silence.
                for path in 0..2 {
                    for c in 0..cs {
                        if first[path] >> c & 1 != 0 {
                            unsafe { ptr::write_bytes(rows[path][c], 0, n) };
                        }
                    }
                }
                let mut t0 = 0;
                while t0 < n {
                    let len = MIX_FRAMES.min(n - t0);
                    for c in 0..cs {
                        let (sp, pl) = unsafe { (std::slice::from_raw_parts_mut(rows[0][c].add(t0), len), std::slice::from_raw_parts_mut(rows[1][c].add(t0), len)) };
                        unsafe { add_weighted(x.add(t0 * ch + c), ch, t0, n, w0, w1, sp, pl) };
                    }
                    t0 += len;
                }
            }
        }

        // Headphones: the spatial bed's LFE channels go to both ears through
        // the plain bed (its pass-through puts them on the front pair at -6
        // dB each, as Linux's headphones do), late by the bed objects' delay.
        let lfe = [p.obj_pos[3] as usize, p.obj_pos[23] as usize];
        let lfe_mask = (1u64 << lfe[0]) | (1u64 << lfe[1]);
        if headphones {
            let delay = p.lfe_delay.min(b.lfe_len - cap);
            if delay != rt.lfe_delay {
                b.lfe.fill(0.0);
                rt.lfe_delay = delay;
            }
            let has = used[0].bed & lfe_mask != 0;
            if has || rt.lfe_quiet < delay {
                let len = b.lfe_len;
                let (sp_bed, pl_bed) = b.bed.split_at_mut(1);
                for (j, &o) in lfe.iter().enumerate() {
                    let src = (used[0].bed >> o & 1 != 0).then(|| &sp_bed[0][o * cap..o * cap + n]);
                    let ring = &mut b.lfe[j * len..(j + 1) * len];
                    let dst = &mut pl_bed[0][o * cap..o * cap + n];
                    if used[1].bed >> o & 1 == 0 {
                        dst.fill(0.0);
                    }
                    for t in 0..n {
                        let wi = (rt.lfe_at + t) & (len - 1);
                        ring[wi] = src.map_or(0.0, |s| s[t]);
                        dst[t] += ring[(rt.lfe_at + t + len - delay) & (len - 1)];
                    }
                    used[1].bed |= 1 << o;
                }
                rt.lfe_at = (rt.lfe_at + n) & (len - 1);
                rt.lfe_quiet = if has { 0 } else { rt.lfe_quiet.saturating_add(n) };
            }
        }

        // Head tracking (headphones): the bed's objects stay at the
        // speakers' directions (placed once: they cost no direction gains
        // after), and the core turns the whole scene, bed and Ambisonics
        // bus together, from the last pose's rotation to this one's.
        let sb = self.engines[Role::SpatialBed.index()].load(SeqCst);
        let sb_ok = !sb.is_null() && unsafe { (*sb).fits(Role::SpatialBed, p, n) } && unsafe { (*sb).sink } == Sink::Objects;
        if headphones && sb_ok {
            let e = unsafe { &mut *sb };
            let ht = ctl.head_tracking_mode();
            let mut turned = false;
            if ht == control::HT_RELATIVE_WORLD || ht == control::HT_RELATIVE_SCREEN {
                if let Some((seq, pose)) = ctl.pose()
                    && seq != rt.pose_seq
                {
                    rt.pose_seq = seq;
                    if let Some(r) = pose::head_rotation(&pose) {
                        turned = r != rt.rot;
                        rt.rot = r;
                    }
                }
            } else if rt.rot != IDENTITY {
                rt.rot = IDENTITY;
                rt.pose_seq = u32::MAX;
                turned = true;
            }
            let key = (sb as usize, p.serial);
            let place = rt.placed != key;
            if place {
                rt.placed = key;
                rt.commit += 1.0;
                if let Some(o) = e.inst.objects_mut() {
                    for k in 0..engine::BED_OBJECTS {
                        if IS_LFE[p.obj_pos[k] as usize] {
                            continue;
                        }
                        let d = p.dirs[k];
                        o.commit_values(k, rt.commit, [-d[1], d[2], -d[0], 1.0, PLACE_RAMP_MS, 0.0]);
                    }
                    o.commits_done();
                }
            }
            if turned {
                rotation::matrix(&rt.rot, &mut rt.m_to);
            }
            // The scene's turn: a new target, a new engine, or the last call's turn has arrived.
            if let Some(t) = e.inst.scene_turn_mut()
                && (place || turned || t.moving())
            {
                t.set(&rt.m_from, &rt.m_to);
            }
        }
        rt.m_from = rt.m_to;

        // The engines.
        let total = self.frames.load(Relaxed);
        let idle_max = (IDLE_S * p.rate as f32) as usize;
        let mut need = 0u32;
        let mut latency = 0u32;
        for role in ROLES {
            let (path, fed) = match role {
                Role::SpatialBed if headphones => (0, used[0].bed & !lfe_mask != 0 || used[0].acn > 0),
                Role::SpatialBed => (0, used[0].bed != 0),
                Role::SpatialAcn => (0, !headphones && used[0].acn > 0),
                Role::PlainBed => (1, used[1].bed != 0),
                Role::PlainAcn => (1, used[1].acn > 0),
            };
            if fed {
                self.want_at[role.index()].store(total, Relaxed);
            }
            let ep = self.engines[role.index()].load(SeqCst);
            if ep.is_null() || !unsafe { (*ep).fits(role, p, n) } {
                if fed {
                    need |= 1 << role.index();
                }
                continue;
            }
            let e = unsafe { &mut *ep };
            if fed {
                e.idle = 0;
            } else {
                e.idle = e.idle.saturating_add(n);
                if e.idle > idle_max {
                    e.inst.begin(p.serial as f32);
                    continue;
                }
            }
            let silent = b.silent.as_ptr();
            let mut ins = [silent; 64];
            match e.sink {
                Sink::Master => {
                    let mut m = used[path].bed;
                    while m != 0 {
                        let o = m.trailing_zeros() as usize;
                        m &= m - 1;
                        ins[o] = b.bed[path][o * cap..].as_ptr();
                    }
                }
                Sink::Decoder => {
                    for (c, i) in ins.iter_mut().enumerate().take(used[path].acn) {
                        *i = b.acn[path][c * cap..].as_ptr();
                    }
                }
                Sink::Objects => {
                    for (k, i) in ins.iter_mut().enumerate().take(engine::BED_OBJECTS) {
                        let o = p.obj_pos[k] as usize;
                        if !IS_LFE[o] && used[0].bed >> o & 1 != 0 {
                            *i = b.bed[0][o * cap..].as_ptr();
                        }
                    }
                    let mut add = [ptr::null::<f32>(); NCH];
                    for (c, a) in add.iter_mut().enumerate().take(used[0].acn) {
                        *a = b.acn[0][c * cap..].as_ptr();
                    }
                    unsafe { e.inst.set_scene_add(&add[..used[0].acn]) };
                }
            }
            let mut outs = [ptr::null_mut::<f32>(); N_POS];
            for (o, q) in outs.iter_mut().enumerate() {
                *q = unsafe { e.out.as_mut_ptr().add(o * e.frames) };
            }
            e.inst.begin(p.serial as f32);
            let (_, lat) = unsafe { e.inst.render(&ins[..e.n_in], &outs, n) };
            e.latency = lat;
            latency = latency.max(lat);
            for c in 0..p.out_n {
                let o = p.out_pos[c] as usize;
                let src = &e.out[o * e.frames..o * e.frames + n];
                for (t, v) in src.iter().enumerate() {
                    unsafe { *out.add(t * stride + c) += *v };
                }
            }
        }
        self.latency.store(latency, Relaxed);
        self.frames.store(total + n as u64, Relaxed);
        if need != 0 && self.need.fetch_or(need, AcqRel) & need != need {
            self.ctx.wake();
        }
    }

    // ----- the manager -----

    /// Keeps the thread's facts, parameters and engines current; frees what
    /// the mixer thread no longer reads. `epoch`: the control block's generation.
    pub fn manage(self: &Arc<Self>, epoch: u32) {
        let mut m = lock(&self.mgr);
        let cseq = self.config_seq.load(Acquire);
        let mut refresh = epoch != m.epoch || cseq != m.config_seq;
        let dseq = self.dev.seq.load(Acquire);
        if dseq != m.dev_seq
            && let Some(d) = self.read_devices()
        {
            m.dev_seq = dseq;
            if d != m.devices {
                m.devices = d;
                refresh = true;
            }
        }
        if refresh {
            (m.epoch, m.config_seq) = (epoch, cseq);
            self.refresh(&m.devices);
        }
        let frames = self.frames.load(Relaxed);
        if frames != m.last_frames {
            m.last_frames = frames;
            m.progress = Instant::now();
        }
        let resting = m.progress.elapsed() > GRACE;
        drop(m);

        let p = unsafe { &*self.params.load(SeqCst) };
        let need = self.need.swap(0, AcqRel);
        let held = self.held_roles(p);
        let grace = GRACE.as_secs() * p.rate as u64;
        for role in ROLES {
            let i = role.index();
            let at = self.want_at[i].load(Relaxed);
            let recent = at != NEVER && frames.saturating_sub(at) < grace && !resting;
            let wanted = need >> i & 1 != 0 || held >> i & 1 != 0 || recent;
            let cur = self.engines[i].load(SeqCst);
            let fits = !cur.is_null() && unsafe { (*cur).fits(role, p, self.cap) };
            if wanted && !fits {
                if let Some(e) = Engine::new(self.ctx, self, role, p.mode, p.rate, self.cap) {
                    let old = self.engines[i].swap(Box::into_raw(e), SeqCst);
                    if !old.is_null() {
                        self.retire(Retired::Engine(unsafe { Box::from_raw(old) }));
                    }
                }
            } else if !wanted && !cur.is_null() {
                let old = self.engines[i].swap(ptr::null_mut(), SeqCst);
                if !old.is_null() {
                    self.retire(Retired::Engine(unsafe { Box::from_raw(old) }));
                }
            }
        }
        for (k, s) in self.sources.iter().enumerate() {
            if s.state.compare_exchange(DETACHED, RETIRING, AcqRel, Relaxed).is_ok() {
                self.retire(Retired::Source(k));
            }
        }
        self.reclaim();
    }

    /// The roles the attached sources take now (the manager): their engines
    /// are kept, and made before the sources play (AudioFlinger attaches a
    /// track when it is created, before it starts).
    fn held_roles(&self, p: &Params) -> u32 {
        let ctl = &self.ctx.control;
        let spatial_now = ctl.level() != control::LEVEL_NONE && ctl.device_mode(p.device_type).is_some();
        let headphones = p.mode == Mode::Headphones;
        let stereo = ctl.stereo();
        let lfe = [p.obj_pos[3], p.obj_pos[23]];
        let mut held = 0u32;
        for s in &self.sources {
            if s.state.load(SeqCst) != LIVE {
                continue;
            }
            // Written before the source went LIVE, unchanged until it is freed.
            let lay = unsafe { *s.layout.get() };
            let acn = matches!(lay, Layout::Acn { .. });
            let spatial = spatial_now && s.eligible.load(Relaxed) && (lay.channels() > 2 || acn || stereo);
            let role = match (acn, spatial) {
                (false, true) => Role::SpatialBed,
                (false, false) => Role::PlainBed,
                (true, true) if headphones => Role::SpatialBed,
                (true, true) => Role::SpatialAcn,
                (true, false) => Role::PlainAcn,
            };
            held |= 1 << role.index();
            // Headphones: a spatial bed's LFE plays through the plain bed.
            if let Layout::Positional { channels, pos } = lay
                && spatial
                && headphones
                && pos[..channels].iter().any(|o| lfe.contains(o))
            {
                held |= 1 << Role::PlainBed.index();
            }
        }
        held
    }

    /// The facts and parameters for the thread's devices now (the manager;
    /// also `create`, before the thread renders).
    fn refresh(&self, d: &Devices) {
        let ctx = self.ctx;
        let rate = self.rate.load(Acquire).max(1);
        let ty = d.types.first().copied().unwrap_or(devices::NONE);
        let addr = d.addrs.first().map(String::as_str).unwrap_or("");
        let (out_pos, out_n, set) = layout::device_positions(self.out_mask.load(Acquire)).unwrap_or_else(|| {
            let mut pos = [0u8; 26];
            pos[1] = 1;
            (pos, 2, 0b11)
        });
        let headphones = match ctx.control.device_mode(ty) {
            Some(control::MODE_BINAURAL) => true,
            Some(_) => false,
            None => devices::is_headphones(ty),
        };
        let serial = self.facts().serial.wrapping_add(1) & 0xff_ffff; // exact as f32
        let facts = DeviceFacts {
            serial,
            device: devices::name(ty, addr),
            positions: set,
            headphones,
            allowed_rates: vec![rate],
            min_quantum: self.cap as u32,
            clock_rate: rate,
            // A mixer thread mixes `cap` frames every cycle: the filters' block is the cycle.
            fixed_quantum: true,
        };
        let cfg = engine::config_for(ctx, &facts, &ctx.settings(), Role::SpatialBed);
        *lock(&self.facts) = Arc::new(facts);
        let obj_pos: [u8; 26] = std::array::from_fn(|k| layout::core_position(k) as u8);
        let dirs = std::array::from_fn(|k| {
            let (az, el) = cfg.angles[obj_pos[k] as usize];
            unit(az, el)
        });
        let p = Box::new(Params {
            serial,
            rate,
            mode: cfg.mode,
            device_type: ty,
            out_n,
            out_pos,
            obj_pos,
            dirs,
            lfe_delay: ONSET_MARGIN_SAMPLES as usize + Interp::shared(rate as f64).half,
        });
        let old = self.params.swap(Box::into_raw(p), SeqCst);
        if !old.is_null() {
            self.retire(Retired::Params(unsafe { Box::from_raw(old) }));
        }
    }

    fn read_devices(&self) -> Option<Devices> {
        let d = &self.dev;
        let s1 = d.seq.load(Acquire);
        if s1 & 1 != 0 {
            return None;
        }
        let n = (d.n.load(Relaxed) as usize).min(MAX_DEVICES);
        let mut out = Devices::default();
        for i in 0..n {
            out.types.push(d.types[i].load(Relaxed));
            let bytes: Vec<u8> = d.addrs[i].iter().flat_map(|w| w.load(Relaxed).to_le_bytes()).collect();
            let end = bytes.iter().position(|&c| c == 0).unwrap_or(bytes.len());
            out.addrs.push(String::from_utf8_lossy(&bytes[..end]).into_owned());
        }
        std::sync::atomic::fence(Acquire);
        (d.seq.load(Relaxed) == s1).then_some(out)
    }

    /// Frees `r` once the mixer thread no longer reads it: after the render
    /// running now (if one is) has finished.
    fn retire(&self, r: Retired) {
        let mark = self.seq.load(SeqCst);
        lock(&self.retired).push((mark, r));
    }

    fn reclaim(&self) {
        let now = self.seq.load(SeqCst);
        let mut v = lock(&self.retired);
        let mut i = 0;
        while i < v.len() {
            let mark = v[i].0;
            if mark & 1 == 0 || now != mark {
                let (_, r) = v.swap_remove(i);
                if let Retired::Source(k) = r {
                    self.free_source(k);
                }
            } else {
                i += 1;
            }
        }
    }

    fn free_source(&self, k: usize) {
        let s = &self.sources[k];
        let p = s.buf.swap(ptr::null_mut(), AcqRel);
        if !p.is_null() {
            drop(unsafe { Box::from_raw(ptr::slice_from_raw_parts_mut(p, s.len.load(Relaxed))) });
        }
        s.state.store(FREE, Release);
    }

    /// After `lsa_thread_destroy` (the manager): every engine retired, then
    /// freed once the mixer thread is out.
    pub fn release_all(&self) {
        for e in &self.engines {
            let p = e.swap(ptr::null_mut(), SeqCst);
            if !p.is_null() {
                self.retire(Retired::Engine(unsafe { Box::from_raw(p) }));
            }
        }
        self.reclaim();
    }

    /// Whether everything retired has been freed.
    pub fn settled(&self) -> bool {
        lock(&self.retired).is_empty()
    }

    /// The engine rendering `role` (status, tests).
    pub fn engine_sink(&self, role: Role) -> Option<Sink> {
        let e = self.engines[role.index()].load(SeqCst);
        (!e.is_null()).then(|| unsafe { (*e).sink })
    }

    pub fn params_mode(&self) -> Option<Mode> {
        let p = self.params.load(SeqCst);
        (!p.is_null()).then(|| unsafe { (*p).mode })
    }

    pub fn rate(&self) -> u32 {
        self.rate.load(Relaxed)
    }

    pub fn in_standby(&self) -> bool {
        self.standby.load(Relaxed)
    }
}

impl Drop for ThreadShared {
    /// The last reference (on the manager): every engine, slot and bus.
    fn drop(&mut self) {
        for e in &self.engines {
            let p = e.swap(ptr::null_mut(), SeqCst);
            if !p.is_null() {
                drop(unsafe { Box::from_raw(p) });
            }
        }
        for k in 0..MAX_SOURCES {
            self.free_source(k);
        }
        let p = self.params.swap(ptr::null_mut(), SeqCst);
        if !p.is_null() {
            drop(unsafe { Box::from_raw(p) });
        }
        let b = self.buses.swap(ptr::null_mut(), SeqCst);
        if !b.is_null() {
            drop(unsafe { Box::from_raw(b) });
        }
    }
}

/// Frames of an interleaved source into planar rows at full level: channel c
/// of the `len` frames at `x` (`ch` floats a frame) goes to `rows[c]` from
/// sample `t0`, stored when `first` has bit c (the row holds nothing of this
/// call yet), else added.
///
/// On aarch64 (the phone) four channels of four frames at a time, turned
/// from frames to channels in registers: the Cortex-A55 runs in order, and a
/// load, an add and a store per sample, each waiting for the one before,
/// took 14 cycles a sample.
///
/// # Safety
/// `x` is valid for `len` frames, every row for `t0 + len` samples.
unsafe fn spread(x: *const f32, ch: usize, len: usize, rows: &[*mut f32], t0: usize, first: u64) {
    #[cfg(target_arch = "aarch64")]
    let done = if rows.len() >= 4 {
        let cs = rows.len();
        use std::arch::aarch64::*;
        let whole = len / 4 * 4;
        for gi in 0..cs.div_ceil(4) {
            // The last group reaches back over channels already done: only its new ones count.
            let g = (4 * gi).min(cs - 4);
            let new = 4 * gi - g;
            for f in (0..whole).step_by(4) {
                unsafe {
                    let v: [float32x4_t; 4] = std::array::from_fn(|k| vld1q_f32(x.add((f + k) * ch + g)));
                    let (a, b) = (vtrn1q_f32(v[0], v[1]), vtrn2q_f32(v[0], v[1]));
                    let (c, d) = (vtrn1q_f32(v[2], v[3]), vtrn2q_f32(v[2], v[3]));
                    let r = [
                        vcombine_f32(vget_low_f32(a), vget_low_f32(c)),
                        vcombine_f32(vget_low_f32(b), vget_low_f32(d)),
                        vcombine_f32(vget_high_f32(a), vget_high_f32(c)),
                        vcombine_f32(vget_high_f32(b), vget_high_f32(d)),
                    ];
                    for j in new..4 {
                        let o = rows[g + j].add(t0 + f);
                        let y = if first >> (g + j) & 1 != 0 { r[j] } else { vaddq_f32(r[j], vld1q_f32(o)) };
                        vst1q_f32(o, y);
                    }
                }
            }
        }
        whole
    } else {
        0
    };
    #[cfg(not(target_arch = "aarch64"))]
    let done = 0;
    for (c, &row) in rows.iter().enumerate() {
        for f in done..len {
            unsafe {
                let v = *x.add(f * ch + c);
                *row.add(t0 + f) = if first >> c & 1 != 0 { v } else { *row.add(t0 + f) + v };
            }
        }
    }
}

/// Adds channel `x[t * stride]` of a source into its spatial and plain bus
/// samples (`sp`, `pl`: the frames from `t0` of a call of `n`), weighted from
/// `w0` to `w1` over the call (spatial w, plain 1 - w).
///
/// # Safety
/// `x` is valid for `sp.len()` frames of `stride` floats.
unsafe fn add_weighted(x: *const f32, stride: usize, t0: usize, n: usize, w0: f32, w1: f32, sp: &mut [f32], pl: &mut [f32]) {
    let at = |t: usize| unsafe { *x.add(t * stride) };
    if w0 == 1.0 && w1 == 1.0 {
        for (t, v) in sp.iter_mut().enumerate() {
            *v += at(t);
        }
        return;
    }
    if w0 == 0.0 && w1 == 0.0 {
        for (t, v) in pl.iter_mut().enumerate() {
            *v += at(t);
        }
        return;
    }
    let d = (w1 - w0) / n as f32;
    for (t, (s, p)) in sp.iter_mut().zip(pl.iter_mut()).enumerate() {
        let w = w0 + d * (t0 + t + 1) as f32;
        let v = at(t);
        *s += w * v;
        *p += (1.0 - w) * v;
    }
}
