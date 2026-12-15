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
use lsa_core::design;
use lsa_core::engine::prefault;
use lsa_core::limiter;
use lsa_core::positions::N_POS;
use lsa_core::render::{DenormalGuard, HOLD_S, Sink};
use lsa_core::rotation::{self, COEFFS};
use lsa_core::sh::NCH;

use crate::control;
use crate::ctx::Ctx;
use crate::devices;
use crate::engine::{self, Engine, IDLE_S, N_ROLES, ROLES, Role};
use crate::objects::{ObjectFeed, ObjectSegment};
use crate::kernels;
use crate::layout::{self, Layout};
use crate::pose;

/// Sources (tracks and session chains) one thread takes at most: a bit each
/// in the thread's source masks.
pub const MAX_SOURCES: usize = 64;
const _: () = assert!(MAX_SOURCES == u64::BITS as usize);
/// `lsa_source_flags`: the track was mixed into its slot this cycle.
pub const F_ACTIVE: u32 = 1;
/// The track may be spatialized (AudioFlinger's policy for its attributes).
pub const F_ELIGIBLE: u32 = 2;

const FREE: u32 = 0;
const CLAIMED: u32 = 1;
const LIVE: u32 = 2;
const DETACHED: u32 = 3;
const RETIRING: u32 = 4;
/// Between LIVE and DETACHED, while its bit leaves the thread's `live` mask.
const DETACHING: u32 = 5;

/// A source's switch between spatial and plain is crossfaded over this long.
const FADE_S: f32 = 0.02;
/// An engine at rest gets its `begin` every this many calls (a power of two),
/// and at once when the configuration changed.
const REST_CALLS: u32 = 64;
/// An engine whose role had no source for this long is freed.
pub const GRACE: Duration = Duration::from_secs(30);
/// Devices one output plays at once (a ring tone on the speaker and a headset).
pub const MAX_DEVICES: usize = 4;
const ADDR_WORDS: usize = 8;
const IDENTITY: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
/// `want_at` before a role was ever wanted.
const NEVER: u64 = u64::MAX;
/// After the plain bed's engine last had something to do to its input
/// (positions that fold onto one channel, among those it still remembers; a
/// peak at the limiters' threshold), plain sources stay on it this long: its
/// headroom glides back to 1 over GLIDE_S (lsa-core's `render`: 0.5 s), and
/// its limiter's attenuation decays with an 80 ms time constant (below what
/// a gain of 1 can show within 1.4 s). After that it gives back what the
/// direct path makes, to the bit.
const PLAIN_SETTLE_S: f32 = 2.0;

/// Output channels at most (the HAL's).
const MAX_OUT: usize = 26;

/// The headphones' bed filters are made again when the head has turned this
/// far from the rotation they were made for: 0.25 degrees, as 4 sin^2 of
/// half the angle (`turn_between`). Hearing tells directions about a degree
/// apart at best; a still head's poses move by hundredths of one, and each
/// new rotation costs every playing position two filters and one call
/// rendered twice.
const LISTENER_STEP: f64 = 1.904e-5;

/// How far apart two rotations are: 4 sin^2 of half the angle between them
/// (3 less the trace of one's transpose times the other).
fn turn_between(a: &[[f64; 3]; 3], b: &[[f64; 3]; 3]) -> f64 {
    let mut trace = 0.0;
    for i in 0..3 {
        for j in 0..3 {
            trace += a[i][j] * b[i][j];
        }
    }
    3.0 - trace
}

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
    /// The plain bed's pass-through as numbers, when it is nothing but gains
    /// (`pan_ok`: no filters, no delays, no bass management, no per-speaker
    /// EQ): `pan[i][c]` is the gain of core position i on output channel c,
    /// `pan_e[i][c]` the energy the renderer's headroom counts for it. A
    /// plain source then needs no engine while the headroom has nothing to
    /// take and the limiters nothing to limit (`render_in`).
    pub pan_ok: bool,
    pub pan: [[f32; MAX_OUT]; N_POS],
    pub pan_e: [[f32; MAX_OUT]; N_POS],
    /// The pass-through takes no headroom whatever folds (a hidden test setting).
    pub pan_no_headroom: bool,
    /// The core positions that play 1:1 on the output: a gain of exactly 1 on
    /// their own channel, nothing on the others (the device's own positions,
    /// unless its LFE has a level). A source of such channels alone is added
    /// from its frames as they are.
    pub direct: u64,
    /// The output channel of each core position the device has (255: none).
    pub out_of: [u8; N_POS],
    /// The core positions the device has: the only engine outputs read back.
    pub out_set: u64,
    /// The limiters' threshold: below it their gain is exactly 1.
    pub limit: f32,
}

/// What a source is: worked out when it is attached.
#[derive(Clone, Copy)]
struct Info {
    layout: Layout,
    /// Its channels.
    ch: usize,
    /// A bed's core positions as a mask (0: Ambisonics).
    set: u64,
}

/// One source's slot. What the mixer thread asks of every source each cycle
/// (attached, written this cycle, eligible) is not here but in the thread's
/// three masks, a bit per source: it reads those and then only the sources
/// that play.
struct Source {
    state: AtomicU32,
    /// Counts attaches: a new source starts at its target (no crossfade).
    epoch: AtomicU32,
    /// Written while CLAIMED by the attaching thread, read after LIVE.
    info: UnsafeCell<Info>,
    buf: AtomicPtr<f32>,
    len: AtomicUsize,
}

impl Default for Source {
    fn default() -> Source {
        Source {
            state: AtomicU32::new(FREE),
            epoch: AtomicU32::new(0),
            info: UnsafeCell::new(Info { layout: Layout::Acn { channels: 0 }, ch: 0, set: 0 }),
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
}

impl Buses {
    fn new(cap: usize) -> Box<Buses> {
        let v = |n: usize| {
            let mut v = vec![0.0f32; n];
            prefault(&mut v);
            v
        };
        Box::new(Buses { bed: [v(N_POS * cap), v(N_POS * cap)], acn: [v(NCH * cap), v(NCH * cap)], silent: v(cap) })
    }
}

/// What the buses hold this call: bed positions, and Ambisonics channels.
#[derive(Clone, Copy, Default)]
struct Used {
    bed: u64,
    acn: usize,
}

/// A role's inputs written straight into its engine's input history this
/// call (lsa-core's `Instance::input_rows`): where each input's samples go,
/// and what the kernel that wrote them found in them (`kernels::spread_scan`).
struct Fed {
    rows: [*mut f32; NCH],
    bits: [kernels::Bits; NCH],
    max: [u32; NCH],
}

/// The mixer thread's own state (no other thread touches it).
struct Rt {
    fed: [Fed; 4],
    w: [f32; MAX_SOURCES],
    epoch: [u32; MAX_SOURCES],
    pose_seq: u32,
    /// The head pose's rotation: stage directions into the head's frame.
    rot: [[f64; 3]; 3],
    /// The rotation the bed's filters were last asked for (`LISTENER_STEP`).
    bed_rot: [[f64; 3]; 3],
    /// The Ambisonics scene's rotation on headphones: the last call's end
    /// and this call's, and the rotation `m_to` was made for.
    m_from: [f64; COEFFS],
    m_to: [f64; COEFFS],
    m_rot: [[f64; 3]; 3],
    /// The scene's engine (address) and the parameters (serial) its turn was
    /// set for: the Ambisonics', and the objects'.
    scene_for: (usize, u32),
    obj_scene_for: (usize, u32),
    /// The object source (`objects.rs`): its pieces of this cycle, its gain.
    obj: ObjectFeed,
    /// `frames` until which plain sources go through the plain bed's engine
    /// (`PLAIN_SETTLE_S` after it last had something to do).
    plain_engine_until: u64,
    /// The positions plain sources fed within the last HOLD_S (as long as
    /// the renderer's headroom counts an input after it carried signal),
    /// when each was fed last (`frames`), and whether the headroom would be
    /// exactly 1 for them with every output made of one term (`pan_key`: for
    /// which positions and parameters that was worked out).
    plain_recent: u64,
    plain_seen: [u64; N_POS],
    pan_key: (u64, u32),
    pan_unity: bool,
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
    /// Bit k: source k is attached (LIVE), AudioMixer wrote its slot this
    /// cycle (`source_flags`; the render takes the bits), it may be
    /// spatialized.
    live: AtomicU64,
    active: AtomicU64,
    eligible: AtomicU64,
    sources: [Source; MAX_SOURCES],
    engines: [AtomicPtr<Engine>; N_ROLES],
    params: AtomicPtr<Params>,
    buses: AtomicPtr<Buses>,
    rt: UnsafeCell<Rt>,
    /// Per role, `frames` when a source last fed it.
    want_at: [AtomicU64; N_ROLES],
    /// Roles the mixer thread has sources for and no engine.
    need: AtomicU32,
    dev: DeviceRequest,
    config_seq: AtomicU32,
    facts: Mutex<Arc<DeviceFacts>>,
    statuses: [Mutex<String>; N_ROLES],
    /// An object source is attached (`objects_attach`): the manager keeps
    /// its engine.
    objects_on: AtomicBool,
    retired: Mutex<Vec<(u64, Retired)>>,
    /// `lsa_thread_destroy` ran: the manager frees it.
    pub dead: AtomicBool,
    standby: AtomicBool,
    latency: AtomicU32,
    /// The last call added the plain bed's sources straight into the output
    /// (status, tests).
    direct: AtomicBool,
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
            live: AtomicU64::new(0),
            active: AtomicU64::new(0),
            eligible: AtomicU64::new(0),
            sources: std::array::from_fn(|_| Source::default()),
            engines: Default::default(),
            params: AtomicPtr::new(ptr::null_mut()),
            buses: AtomicPtr::new(ptr::null_mut()),
            rt: UnsafeCell::new(Rt {
                fed: std::array::from_fn(|_| Fed { rows: [ptr::null_mut(); NCH], bits: [[0; 4]; NCH], max: [0; NCH] }),
                w: [0.0; MAX_SOURCES],
                epoch: [0; MAX_SOURCES],
                pose_seq: u32::MAX,
                rot: IDENTITY,
                m_from: [0.0; COEFFS],
                m_to: [0.0; COEFFS],
                bed_rot: IDENTITY,
                m_rot: IDENTITY,
                scene_for: (0, 0),
                obj_scene_for: (0, 0),
                obj: ObjectFeed::default(),
                plain_engine_until: 0,
                plain_recent: 0,
                plain_seen: [0; N_POS],
                pan_key: (u64::MAX, u32::MAX),
                pan_unity: false,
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
            objects_on: AtomicBool::new(false),
            retired: Mutex::new(Vec::new()),
            dead: AtomicBool::new(false),
            standby: AtomicBool::new(true),
            latency: AtomicU32::new(0),
            direct: AtomicBool::new(false),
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
        let set = match &lay {
            Layout::Positional { channels, pos } => pos[..*channels].iter().fold(0u64, |m, &o| m | 1 << o),
            Layout::Acn { .. } => 0,
        };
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
        for (i, s) in self.sources.iter().enumerate() {
            if s.state.compare_exchange(FREE, CLAIMED, AcqRel, Relaxed).is_ok() {
                unsafe { *s.info.get() = Info { layout: lay, ch: lay.channels(), set } };
                s.buf.store(p, Relaxed);
                s.len.store(len, Relaxed);
                let bit = 1u64 << i;
                if eligible {
                    self.eligible.fetch_or(bit, Relaxed);
                } else {
                    self.eligible.fetch_and(!bit, Relaxed);
                }
                self.active.fetch_and(!bit, Relaxed);
                s.epoch.fetch_add(1, Relaxed);
                s.state.store(LIVE, Release);
                self.live.fetch_or(bit, Release);
                // The manager makes the engine it needs before AudioFlinger starts the track.
                self.ctx.wake();
                return Some((i, p));
            }
        }
        drop(unsafe { Box::from_raw(ptr::slice_from_raw_parts_mut(p, len)) });
        None
    }

    /// An object source (`objects.rs`): one a thread. Setup only (it may
    /// allocate the thread's buses). False when the thread has one.
    pub fn objects_attach(&self) -> bool {
        if self.objects_on.swap(true, AcqRel) {
            return false;
        }
        if self.buses.load(Acquire).is_null() {
            let b = Box::into_raw(Buses::new(self.cap));
            if self.buses.compare_exchange(ptr::null_mut(), b, AcqRel, Acquire).is_err() {
                drop(unsafe { Box::from_raw(b) });
            }
        }
        // The manager makes its engine before the source plays.
        self.ctx.wake();
        true
    }

    /// The object source is gone: no `objects_feed` follows.
    pub fn objects_detach(&self) {
        if self.objects_on.swap(false, AcqRel) {
            self.ctx.wake();
        }
    }

    /// The mixer thread, per cycle, before `render`: the object source's
    /// pieces of the cycle (in the order they play; their frames are the
    /// cycle's), its gain, and whether the objects take over from something
    /// that played in their place (`fade`: they come in over
    /// `objects::GAIN_S`). True when the cycle's render plays them:
    /// spatialization is on for the device and the objects' engine is
    /// there. Else the caller plays what it has in their place (the manager
    /// is asked for the engine).
    ///
    /// # Safety
    /// Every piece's planes and commits stay valid until the cycle's
    /// `render` has returned; no other thread renders or feeds.
    pub unsafe fn objects_feed(&self, segs: &[ObjectSegment], gain: f32, fade: bool) -> bool {
        self.enter();
        let rt = unsafe { &mut *self.rt.get() };
        let p = self.params.load(SeqCst);
        let mut ready = false;
        if !p.is_null() && self.objects_on.load(Relaxed) && !segs.is_empty() {
            let p = unsafe { &*p };
            let ctl = &self.ctx.control;
            let n: usize = segs.iter().map(|s| s.frames as usize).sum();
            // (pieces of no frames carry commits alone: nothing to play)
            if ctl.level() != control::LEVEL_NONE && ctl.device_mode(p.device_type).is_some() && n > 0 && n <= self.cap {
                let e = self.engines[Role::Objects.index()].load(SeqCst);
                if !e.is_null() && unsafe { (*e).fits(Role::Objects, p, n) } {
                    ready = true;
                } else {
                    let bit = 1u32 << Role::Objects.index();
                    if self.need.fetch_or(bit, AcqRel) & bit == 0 {
                        self.ctx.wake();
                    }
                }
            }
        }
        // (every object's last commit is kept whether the pieces play or not)
        let rate = if p.is_null() { 48000.0 } else { unsafe { (*p).rate as f32 } };
        unsafe { rt.obj.note(segs, rate) };
        if ready {
            rt.obj.feed(segs, gain, fade);
        } else {
            rt.obj.rest();
        }
        self.leave();
        ready
    }

    /// The source is gone (AudioMixer no longer writes its slot): the
    /// manager frees the slot once the mixer thread no longer reads it.
    pub fn detach(&self, k: usize) {
        if let Some(s) = self.sources.get(k)
            && s.state.compare_exchange(LIVE, DETACHING, AcqRel, Relaxed).is_ok()
        {
            // Out of the mask before the manager may retire it: a render
            // that starts after the manager's mark must not find it.
            self.live.fetch_and(!(1u64 << k), AcqRel);
            s.state.store(DETACHED, Release);
            self.ctx.wake();
        }
    }

    /// The mixer thread, per cycle: `F_ACTIVE` when AudioMixer wrote the
    /// slot this cycle, `F_ELIGIBLE` when the track may be spatialized.
    pub fn source_flags(&self, k: usize, flags: u32) {
        if k >= MAX_SOURCES {
            return;
        }
        let bit = 1u64 << k;
        for (mask, on) in [(&self.eligible, flags & F_ELIGIBLE != 0), (&self.active, flags & F_ACTIVE != 0)] {
            if on {
                mask.fetch_or(bit, Relaxed);
            } else {
                mask.fetch_and(!bit, Relaxed);
            }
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
        let total = self.frames.load(Relaxed);
        let mut used = [Used::default(); 2];
        // The engines of this call (the manager may put another in a role's
        // place meanwhile: this call stays with the one it began with).
        let engines: [*mut Engine; N_ROLES] = std::array::from_fn(|i| self.engines[i].load(SeqCst));
        // Per role: where its sources' channels go this call (0: not opened;
        // 1: the thread's bus; 2: its engine's input history, `rt.fed`), and
        // whether its engine's `begin` has run.
        let mut open = [0u8; N_ROLES];
        let mut began = [false; N_ROLES];

        // The roles sources are waiting for an engine of (the manager makes it).
        let mut need = 0u32;

        // The sources that play this call (their flag is taken), and each
        // one's weight at the call's start and end.
        let mut playing = [(0u8, 0.0f32, 0.0f32); MAX_SOURCES];
        let mut n_playing = 0;
        let may = self.eligible.load(Relaxed);
        let mut m = self.live.load(SeqCst) & self.active.swap(0, Relaxed);
        while m != 0 {
            let k = m.trailing_zeros() as usize;
            m &= m - 1;
            let s = &self.sources[k];
            let info = unsafe { &*s.info.get() };
            let ch = info.ch;
            if s.buf.load(Relaxed).is_null() || s.len.load(Relaxed) < n * ch {
                continue;
            }
            let is_acn = info.set == 0;
            let eligible = may >> k & 1 != 0 && (ch > 2 || is_acn || stereo);
            let mut target = if spatial_ok && eligible { 1.0 } else { 0.0 };
            let g = s.epoch.load(Relaxed);
            let w0 = if rt.epoch[k] != g {
                rt.epoch[k] = g;
                target
            } else {
                rt.w[k]
            };
            if target != w0 {
                // A switch waits for the engine of the path it goes to: the
                // source stays where it plays until that engine is there
                // (asked for here, made by the manager), and fades from the
                // call that has it. Without it the half of the crossfade
                // that goes to the new path would be rendered by nothing: a
                // gap for as long as the engine takes, and a step when it
                // comes in (measured: `tests/switch.rs`).
                let role = match (is_acn, target == 1.0) {
                    (false, true) => Role::SpatialBed,
                    (true, true) => Role::SpatialAcn,
                    (false, false) => Role::PlainBed,
                    (true, false) => Role::PlainAcn,
                };
                let e = engines[role.index()];
                if e.is_null() || !unsafe { (*e).fits(role, p, n) } {
                    need |= 1 << role.index();
                    target = w0;
                }
            }
            let w1 = if target > w0 {
                (w0 + step * n as f32).min(target)
            } else if target < w0 {
                (w0 - step * n as f32).max(target)
            } else {
                w0
            };
            rt.w[k] = w1;
            playing[n_playing] = (k as u8, w0, w1);
            n_playing += 1;
        }

        // The plain bed without its engine. Where the pass-through is
        // nothing but gains (`pan_ok`), the engine gives back each bus times
        // its gain while its headroom is exactly 1 and its limiters are at
        // rest: after a pass over its inputs, one over its outputs, and all
        // of its code and state brought back into the caches every cycle
        // (measured on the phone: that, not the arithmetic, is what a mono
        // track cost over stock). So while every output channel is made of
        // one position (nothing folds, the headroom is 1: a stereo track on
        // a stereo device, a mono track alone), the sources' peaks times
        // their gains stay below the limiters' threshold, and the engine has
        // had nothing to do for `PLAIN_SETTLE_S`, the plain sources are
        // added into the output here, with the same arithmetic: one whose
        // channels all play 1:1 from its frames as they are, any other from
        // the buses times the gains. One source that folds or one peak, and
        // they all go through the engine again from that call on, as before.
        // `clean`: nothing for the engine to do this call; `direct`: nor lately.
        let mut clean = true;
        // How many sources reach the plain bed's bus this call.
        let mut plain_beds = 0;
        let mut peaks = 0.0f32;
        let mut fed = 0u64;
        for &(k, w0, w1) in &playing[..n_playing] {
            let s = &self.sources[k as usize];
            let info = unsafe { &*s.info.get() };
            let Layout::Positional { channels, pos } = &info.layout else { continue };
            let (channels, set) = (*channels, info.set);
            let plain = w0 == 0.0 && w1 == 0.0;
            if w0 == 1.0 && w1 == 1.0 {
                continue;
            }
            plain_beds += 1;
            fed |= set;
            if !plain || !p.pan_ok {
                clean = false;
            }
            if clean {
                // The most its samples can add to one output channel.
                let reach = if set & !p.direct == 0 {
                    1.0
                } else {
                    (0..p.out_n).map(|c| pos[..channels].iter().map(|&o| p.pan[o as usize][c].abs()).sum::<f32>()).fold(0.0, f32::max)
                };
                peaks += reach * unsafe { kernels::peak(s.buf.load(Relaxed), n * channels) };
                // (a sample that is not finite is no number below the threshold)
                if !(peaks <= p.limit) {
                    clean = false;
                }
            }
        }
        // The headroom: what the renderer would take for the positions it
        // counts (an input fed within HOLD_S: its own rule, a silent call
        // counted as signal).
        let hold = (HOLD_S * p.rate as f32) as u64;
        let mut m = rt.plain_recent & !fed;
        while m != 0 {
            let o = m.trailing_zeros() as usize;
            m &= m - 1;
            if total.saturating_sub(rt.plain_seen[o]) >= hold {
                rt.plain_recent &= !(1 << o);
            }
        }
        let mut m = fed;
        while m != 0 {
            let o = m.trailing_zeros() as usize;
            m &= m - 1;
            rt.plain_seen[o] = total;
        }
        rt.plain_recent |= fed;
        if rt.pan_key != (rt.plain_recent, p.serial) {
            rt.pan_key = (rt.plain_recent, p.serial);
            rt.pan_unity = p.pan_ok && pan_unity(p, rt.plain_recent);
        }
        let plain_bed = plain_beds > 0;
        if plain_bed && !rt.pan_unity {
            clean = false;
        }
        if plain_bed && !clean {
            rt.plain_engine_until = total + n as u64 + (PLAIN_SETTLE_S * p.rate as f32) as u64;
        }
        let direct = clean && total >= rt.plain_engine_until;
        self.direct.store(direct && plain_bed, Relaxed);

        for &(k, w0, w1) in &playing[..n_playing] {
            let k = k as usize;
            let s = &self.sources[k];
            let info = unsafe { &*s.info.get() };
            let x = s.buf.load(Relaxed) as *const f32;
            let is_acn = info.set == 0;
            let (cs, off): (usize, &[u8]) = match &info.layout {
                Layout::Positional { channels, pos } => (*channels, &pos[..*channels]),
                Layout::Acn { channels } => ((*channels).min(NCH), &[]),
            };
            if direct && !is_acn && w0 == 0.0 && w1 == 0.0 {
                if info.set & !p.direct == 0 {
                    // Every channel plays 1:1: its frames into the output's.
                    let mut map = [0u8; 26];
                    for (c, &o) in map.iter_mut().zip(off) {
                        *c = p.out_of[o as usize];
                    }
                    unsafe { kernels::direct(x, cs, n, map.as_ptr(), out, stride) };
                    continue;
                }
                if cs == 1 && plain_beds == 1 && stride == 2 && p.out_n == 2 {
                    // One channel alone on the plain bed (a mono track), a
                    // stereo output: its samples times the pass-through's
                    // two gains into the frames, what the bus would hold
                    // (its samples) times the same gains.
                    let o = off[0] as usize;
                    unsafe { kernels::pan1_stereo(x, n, p.pan[o][0], p.pan[o][1], out) };
                    continue;
                }
            }
            // Which buses it reaches: spatial at weight 1, plain at 0, both while it fades.
            let reach = [w0 != 0.0 || w1 != 0.0, w0 != 1.0 || w1 != 1.0];
            // Per reached bus: its rows for the source's channels, and which hold nothing of this call yet.
            let mut rows = [[ptr::null_mut::<f32>(); NCH]; 2];
            let mut first = [0u64; 2];
            let role_of = |path: usize| [[Role::SpatialBed, Role::SpatialAcn], [Role::PlainBed, Role::PlainAcn]][path][usize::from(is_acn)];
            for path in 0..2 {
                if !reach[path] {
                    continue;
                }
                let role = role_of(path);
                let ri = role.index();
                if open[ri] == 0 {
                    // The role's first source this call. Where an engine
                    // renders the role from its inputs and keeps their
                    // history (filters, delays), the channels go straight
                    // into that history, scanned as they are written: the
                    // engine's input pass then has nothing to read, and no
                    // bus is written and read back. (Not the plain bed's
                    // while it plays without its engine, and not Master
                    // Objects, whose inputs are objects.)
                    open[ri] = 1;
                    let ep = engines[ri];
                    if !ep.is_null() && unsafe { (*ep).fits(role, p, n) } && !(direct && role == Role::PlainBed) && unsafe { (*ep).sink } != Sink::Objects {
                        let e = unsafe { &mut *ep };
                        e.inst.begin(p.serial as f32);
                        e.begun = p.serial;
                        began[ri] = true;
                        if e.inst.input_rows(n, &mut rt.fed[ri].rows[..e.n_in]) {
                            open[ri] = 2;
                        }
                    }
                }
                for c in 0..cs {
                    let o = if is_acn { c } else { off[c] as usize };
                    rows[path][c] = if open[ri] == 2 {
                        rt.fed[ri].rows[o]
                    } else {
                        let bus = if is_acn { &mut b.acn[path] } else { &mut b.bed[path] };
                        bus[o * cap..o * cap + n].as_mut_ptr()
                    };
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
                // One bus, as it is: stored where the source is the first
                // into its rows this call (the usual case: one track a bus).
                let path = usize::from(reach[1]);
                let ri = role_of(path).index();
                if open[ri] == 2 {
                    let (mut bits, mut max) = ([[0u64; 4]; NCH], [0u32; NCH]);
                    unsafe { kernels::spread_scan(x, cs, n, rows[path].as_ptr(), first[path], bits.as_mut_ptr(), max.as_mut_ptr()) };
                    for c in 0..cs {
                        let o = if is_acn { c } else { off[c] as usize };
                        (rt.fed[ri].bits[o], rt.fed[ri].max[o]) = (bits[c], max[c]);
                    }
                } else {
                    unsafe { kernels::spread(x, cs, n, rows[path].as_ptr(), first[path]) };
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
                unsafe { kernels::fade(x, cs, n, rows[0].as_ptr(), rows[1].as_ptr(), w0, w1) };
                for path in 0..2 {
                    let ri = role_of(path).index();
                    for c in (0..cs).filter(|_| open[ri] == 2) {
                        let o = if is_acn { c } else { off[c] as usize };
                        (rt.fed[ri].bits[o], rt.fed[ri].max[o]) = unsafe { kernels::scan(rows[path][c], n) };
                    }
                }
            }
        }

        // Without its engine: the plain bed's buses times the pass-through's
        // gains (each output channel has one term: `pan_unity`), as the
        // engine would hand them back.
        if direct && used[1].bed != 0 {
            let mut m = used[1].bed;
            while m != 0 {
                let o = m.trailing_zeros() as usize;
                m &= m - 1;
                let bus = &b.bed[1][o * cap..o * cap + n];
                if stride == 2 && p.out_n == 2 {
                    // A stereo output: both channels of a frame in one pass
                    // (the same products and sums; a channel the position
                    // does not reach gets a zero added).
                    let (g0, g1) = (p.pan[o][0], p.pan[o][1]);
                    let frames = unsafe { std::slice::from_raw_parts_mut(out, 2 * n) };
                    for (f, &v) in frames.chunks_exact_mut(2).zip(bus) {
                        f[0] += g0 * v;
                        f[1] += g1 * v;
                    }
                    continue;
                }
                for c in 0..p.out_n {
                    let g = p.pan[o][c];
                    if g != 0.0 {
                        for (t, v) in bus.iter().enumerate() {
                            unsafe { *out.add(t * stride + c) += g * *v };
                        }
                    }
                }
            }
            used[1].bed = 0;
        }

        // Head tracking (headphones): the pose's rotation takes stage
        // directions into the head's frame. The bed's per-position filters
        // follow it in the core (`Instance::set_listener`, below); the
        // Ambisonics scene, if one plays, is turned by it from the last
        // call's rotation to this one's.
        if headphones {
            let ht = ctl.head_tracking_mode();
            if ht == control::HT_RELATIVE_WORLD || ht == control::HT_RELATIVE_SCREEN {
                if let Some((seq, pose)) = ctl.pose()
                    && seq != rt.pose_seq
                {
                    rt.pose_seq = seq;
                    if let Some(r) = pose::head_rotation(&pose) {
                        rt.rot = r;
                    }
                }
            } else if rt.rot != IDENTITY {
                rt.rot = IDENTITY;
                rt.pose_seq = u32::MAX;
            }
            // The engines whose scene turns: the Ambisonics' and the objects'.
            let scenes = [Role::SpatialAcn, Role::Objects].map(|role| {
                let e = engines[role.index()];
                (!e.is_null() && unsafe { (*e).fits(role, p, n) } && unsafe { (*e).sink } == Sink::Objects).then_some(e)
            });
            if scenes.iter().any(Option::is_some) {
                let turned = rt.m_rot != rt.rot;
                if turned {
                    rt.m_rot = rt.rot;
                    rotation::matrix(&rt.rot, &mut rt.m_to);
                }
                for (i, ep) in scenes.into_iter().enumerate() {
                    let Some(ep) = ep else { continue };
                    let e = unsafe { &mut *ep };
                    let key = (ep as usize, p.serial);
                    let last = if i == 0 { &mut rt.scene_for } else { &mut rt.obj_scene_for };
                    let new = *last != key;
                    *last = key;
                    // The scene's turn: a new target, a new engine, or the last call's turn has arrived.
                    if let Some(t) = e.inst.scene_turn_mut()
                        && (new || turned || t.moving())
                    {
                        t.set(&rt.m_from, &rt.m_to);
                    }
                }
                // The next call turns on from here (the two differ only after
                // a turn: 5 KB of coefficients each, not copied every cycle).
                if turned {
                    rt.m_from = rt.m_to;
                }
            }
        }

        // The object source's pieces of this cycle (`objects_feed` took them
        // only when they play).
        let obj_fed = rt.obj.fed();
        // The engines.
        let idle_max = (IDLE_S * p.rate as f32) as usize;
        let mut latency = 0u32;
        for role in ROLES {
            let (path, fed) = match role {
                Role::SpatialBed => (0, used[0].bed != 0),
                Role::SpatialAcn => (0, used[0].acn > 0),
                Role::PlainBed => (1, used[1].bed != 0),
                Role::PlainAcn => (1, used[1].acn > 0),
                Role::Objects => (0, obj_fed),
            };
            if fed {
                self.want_at[role.index()].store(total, Relaxed);
            }
            let ri = role.index();
            let ep = engines[ri];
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
                    // At rest: a new configuration reaches it at once (its
                    // worker makes the design while nothing plays). What
                    // else `begin` does (a design taken over, sets and EQs
                    // handed back to the worker) can wait for every
                    // REST_CALLS-th call: it brings a dozen of the
                    // instance's cache lines back, every cycle, for an
                    // engine that renders nothing.
                    e.rest = e.rest.wrapping_add(1);
                    if e.begun != p.serial || e.rest % REST_CALLS == 0 {
                        e.inst.begin(p.serial as f32);
                        e.begun = p.serial;
                    }
                    continue;
                }
            }
            if role == Role::SpatialBed && headphones && e.sink == Sink::Master {
                // The bed's filters follow the head, a step at a time: a
                // head tracker's poses never stand still, and every new
                // rotation is a new set of filters.
                if rt.rot == IDENTITY || turn_between(&rt.rot, &rt.bed_rot) > LISTENER_STEP {
                    rt.bed_rot = rt.rot;
                }
                e.inst.set_listener(&rt.bed_rot);
            }
            let mut outs = [ptr::null_mut::<f32>(); N_POS];
            for (o, q) in outs.iter_mut().enumerate() {
                *q = unsafe { e.out.as_mut_ptr().add(o * e.frames) };
            }
            // Only the device's positions are read back, below.
            e.inst.set_outputs_read(p.out_set);
            if !began[ri] {
                e.inst.begin(p.serial as f32);
                e.begun = p.serial;
            }
            if role == Role::Objects {
                // The objects as they are: the cycle's pieces and commits go
                // to the engine's encoder, which reads the planes where they
                // lie (none: the engine plays out what it holds). The
                // source's gain goes to the engine, ahead of its limiter: as
                // a slot's volume (AudioMixer's) comes ahead of the beds'.
                if fed && let Some(o) = e.inst.objects_mut() {
                    unsafe { rt.obj.hand(o, ep as usize, n, p.rate as f32) };
                }
                unsafe { e.inst.set_scene_add(&[]) };
                let (g0, g1) = rt.obj.gain_ramp(n, p.rate as f32);
                e.inst.set_output_gain(g0, g1, n);
                let ins = [b.silent.as_ptr(); 64];
                lsa_core::probe::mark(lsa_core::probe::stage::HOST);
                let (_, lat) = unsafe { e.inst.render(&ins[..e.n_in], &outs, n) };
                e.latency = lat;
                latency = latency.max(lat);
                let mut rows = [ptr::null::<f32>(); MAX_OUT];
                for (r, &o) in rows.iter_mut().zip(&p.out_pos[..p.out_n]) {
                    *r = outs[o as usize];
                }
                unsafe { kernels::weave(rows.as_ptr(), p.out_n, n, out, stride) };
                continue;
            }
            // The inputs written this call (the engine reads no other).
            let written = match e.sink {
                Sink::Master => used[path].bed,
                _ => (1u64 << used[path].acn.min(63)) - 1 | ((used[path].acn >= 64) as u64) << 63,
            };
            lsa_core::probe::mark(lsa_core::probe::stage::HOST);
            let (_, lat) = if open[ri] == 2 {
                // They are in its history already, scanned.
                unsafe { e.inst.render_written(written, &rt.fed[ri].bits, &rt.fed[ri].max, &outs, n) }
            } else {
                let silent = b.silent.as_ptr();
                let mut ins = [silent; 64];
                match e.sink {
                    Sink::Master => {
                        let mut m = written;
                        e.inst.set_live_inputs(m);
                        while m != 0 {
                            let o = m.trailing_zeros() as usize;
                            m &= m - 1;
                            ins[o] = b.bed[path][o * cap..].as_ptr();
                        }
                    }
                    Sink::Decoder => {
                        e.inst.set_live_inputs(written);
                        for (c, i) in ins.iter_mut().enumerate().take(used[path].acn) {
                            *i = b.acn[path][c * cap..].as_ptr();
                        }
                    }
                    Sink::Objects => {
                        // No object is fed: the Ambisonics go into the scene beside them.
                        let mut add = [ptr::null::<f32>(); NCH];
                        for (c, a) in add.iter_mut().enumerate().take(used[0].acn) {
                            *a = b.acn[0][c * cap..].as_ptr();
                        }
                        unsafe { e.inst.set_scene_add(&add[..used[0].acn]) };
                    }
                }
                unsafe { e.inst.render(&ins[..e.n_in], &outs, n) }
            };
            e.latency = lat;
            latency = latency.max(lat);
            // The device's positions, added into the output's frames.
            let mut rows = [ptr::null::<f32>(); MAX_OUT];
            for (r, &o) in rows.iter_mut().zip(&p.out_pos[..p.out_n]) {
                *r = outs[o as usize];
            }
            unsafe { kernels::weave(rows.as_ptr(), p.out_n, n, out, stride) };
        }
        if !obj_fed {
            // (no pieces this cycle: the source's next ones start anew)
            rt.obj.rest();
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
        // The inputs the attached sources may write, declared to their
        // engines before the sources play (AudioFlinger attaches a track
        // when it is created): an engine's input history holds memory for
        // those inputs alone (`HostCalls::lazy_history`). A bed's positions
        // go to both bed engines (a source changes between spatial and
        // plain), Ambisonics channels to both of theirs.
        let (mut bed, mut acn) = (0u64, 0usize);
        for s in &self.sources {
            if s.state.load(SeqCst) == LIVE {
                let info = unsafe { &*s.info.get() };
                bed |= info.set;
                if info.set == 0 {
                    acn = acn.max(info.ch);
                }
            }
        }
        for e in &self.engines {
            let e = e.load(SeqCst);
            if !e.is_null() {
                let e = unsafe { &*e };
                let channels = if acn == 0 { 0 } else { u64::MAX >> (64 - acn.min(64)) };
                e.inputs.declare(if e.sink == Sink::Master { bed } else { channels });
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
        let stereo = ctl.stereo();
        let mut held = 0u32;
        let may = self.eligible.load(Relaxed);
        for (k, s) in self.sources.iter().enumerate() {
            if s.state.load(SeqCst) != LIVE {
                continue;
            }
            // Written before the source went LIVE, unchanged until it is freed.
            let lay = unsafe { (*s.info.get()).layout };
            let acn = matches!(lay, Layout::Acn { .. });
            let spatial = spatial_now && may >> k & 1 != 0 && (lay.channels() > 2 || acn || stereo);
            let role = match (acn, spatial) {
                (false, true) => Role::SpatialBed,
                (false, false) => Role::PlainBed,
                (true, true) => Role::SpatialAcn,
                (true, false) => Role::PlainAcn,
            };
            held |= 1 << role.index();
        }
        if spatial_now && self.objects_on.load(Relaxed) {
            held |= 1 << Role::Objects.index();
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
        let facts_plain = facts.clone();
        *lock(&self.facts) = Arc::new(facts);
        // The plain bed's pass-through as numbers (`Params::pan`), when it is nothing but gains.
        let plain = engine::config_for(ctx, &facts_plain, &ctx.settings(), Role::PlainBed);
        let gains_only = plain.eq.is_none() && plain.crossover.iter().all(Option::is_none) && plain.test_fir.is_empty();
        let pass = design::get(design::Kind::Master, &plain, rate, false).ok().filter(|d| {
            gains_only
                && d.fir.is_none()
                && d.feeds.is_none()
                && d.bass.is_none()
                && !d.sum_diff
                && !d.pending
                && d.gain_delay == 0
                && d.comp.delay.iter().all(|&x| x == 0)
        });
        let mut out_of = [255u8; N_POS];
        for (c, &o) in out_pos[..out_n].iter().enumerate() {
            out_of[o as usize] = c as u8;
        }
        let (mut pan, mut pan_e) = ([[0.0f32; MAX_OUT]; N_POS], [[0.0f32; MAX_OUT]; N_POS]);
        let mut direct = 0u64;
        if let Some(d) = &pass {
            let n_in = design::Kind::Master.n_in();
            for i in 0..N_POS {
                for (c, &o) in out_pos[..out_n].iter().enumerate() {
                    pan[i][c] = d.gains[o as usize * n_in + i];
                    pan_e[i][c] = d.energy[o as usize * n_in + i];
                }
                let own = out_of[i] as usize;
                if (0..out_n).all(|c| pan[i][c] == if c == own { 1.0 } else { 0.0 }) && own < out_n {
                    direct |= 1 << i;
                }
            }
        }
        let p = Box::new(Params {
            serial,
            rate,
            mode: cfg.mode,
            device_type: ty,
            out_n,
            out_pos,
            pan_ok: pass.is_some(),
            pan,
            pan_e,
            pan_no_headroom: pass.as_ref().is_some_and(|d| d.no_headroom),
            direct,
            out_of,
            out_set: out_pos[..out_n].iter().fold(0, |m, &o| m | 1 << o),
            limit: 10f32.powf(limiter::THRESHOLD_DB / 20.0),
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

    /// Whether the last call played the plain bed's sources without its engine.
    pub fn plain_direct(&self) -> bool {
        self.direct.load(Relaxed)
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

/// Whether the plain bed's engine would leave the positions `recent`
/// exactly as its gains make them: every output channel made of one of them
/// at most (the engine's sum then has one term), and no headroom taken (the
/// renderer's rule: the energies of the inputs that carried signal lately,
/// summed per output, above 1).
fn pan_unity(p: &Params, recent: u64) -> bool {
    for c in 0..p.out_n {
        let (mut terms, mut energy) = (0, 0.0f32);
        let mut m = recent;
        while m != 0 {
            let i = m.trailing_zeros() as usize;
            m &= m - 1;
            terms += usize::from(p.pan[i][c] != 0.0);
            energy += p.pan_e[i][c];
        }
        if terms > 1 || (energy > 1.0 && !p.pan_no_headroom) {
            return false;
        }
    }
    true
}
