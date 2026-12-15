//! Linux Spatial Audio as AudioFlinger's mixer (`docs/design.md`): the C ABI
//! audioserver links (`include/lsa_af.h`), around lsa-core.
//!
//! Every entry point catches panics (a caught panic returns the default
//! and renders nothing that call). The mixer-thread entry points (`render`,
//! `source_flags`, `standby`, `device_changed`, `detach`) never allocate,
//! free, lock or do I/O; `rt-audit` counts allocator calls inside them.

pub mod control;
pub mod ctx;
pub mod devices;
pub mod engine;
pub mod kernels;
pub mod layout;
pub mod objects;
pub mod pose;
pub mod thread;
#[cfg(feature = "rt-audit")]
pub mod audit;

use std::ffi::{CStr, c_char};
use std::fmt::Write as _;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Arc;

use crate::engine::ROLES;
use crate::thread::ThreadShared;

/// The opaque handle C holds: one reference to the thread.
pub type LsaThread = ThreadShared;

fn guard<R>(default: R, f: impl FnOnce() -> R) -> R {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(default)
}

#[cfg(feature = "rt-audit")]
fn rt_scope() -> audit::Scope {
    audit::Scope::new()
}

#[cfg(not(feature = "rt-audit"))]
fn rt_scope() {}

unsafe fn c_str(p: *const c_char) -> Option<&'static str> {
    if p.is_null() { None } else { unsafe { CStr::from_ptr(p) }.to_str().ok() }
}

// ----- setup -----

/// Sets up LSA for the process (once; later calls return 0 and change
/// nothing). `data_dir`: where settings, curves, SOFA imports and the HRTF
/// cache live; `default_sofa`: the HRTF set the settings default to.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lsa_global_init(data_dir: *const c_char, default_sofa: *const c_char) -> i32 {
    guard(-1, || {
        let (Some(d), Some(s)) = (unsafe { c_str(data_dir) }, unsafe { c_str(default_sofa) }) else { return -1 };
        ctx::init(PathBuf::from(d), s.to_string());
        0
    })
}

/// A mixer thread: its id (for the status), rate, frames per mix cycle
/// (the most `lsa_render` takes), output channel mask, and the device it
/// plays into now (type, and address: may be null). Null before
/// `lsa_global_init` or for an output mask LSA does not render.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lsa_thread_create(id: u32, rate: u32, frames: u32, out_mask: u32, device_type: u32, address: *const c_char) -> *mut LsaThread {
    guard(std::ptr::null_mut(), || {
        let Some(ctx) = ctx::get() else { return std::ptr::null_mut() };
        if layout::device_positions(out_mask).is_none() || rate == 0 || frames == 0 {
            return std::ptr::null_mut();
        }
        let addr = unsafe { c_str(address) }.unwrap_or("");
        Arc::into_raw(ThreadShared::create(ctx, id, rate, frames as usize, out_mask, (device_type, addr))) as *mut LsaThread
    })
}

/// A new rate or output mask for the thread (between renders). Returns -1
/// when `frames` is more than the thread was made for (make a new one).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lsa_thread_reconfig(t: *mut LsaThread, rate: u32, frames: u32, out_mask: u32) -> i32 {
    guard(-1, || match unsafe { t.as_ref() } {
        Some(t) if t.reconfig(rate, frames as usize, out_mask) => 0,
        _ => -1,
    })
}

/// The thread is gone (no call on it follows). Its engines and slots are
/// freed on LSA's manager thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lsa_thread_destroy(t: *mut LsaThread) {
    guard((), || {
        if t.is_null() {
            return;
        }
        let a = unsafe { Arc::from_raw(t as *const ThreadShared) };
        a.dead.store(true, std::sync::atomic::Ordering::Release);
        a.ctx.wake();
        drop(a);
    })
}

/// A source (a track or a session chain's output) of this channel mask:
/// `*slot` receives its buffer (frames x channels interleaved float,
/// LSA's), where AudioMixer writes it each cycle. `flags`: `F_ELIGIBLE`.
/// Returns its index, or -1 (a mask LSA does not take: keep the stock path).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lsa_source_attach(t: *mut LsaThread, channel_mask: u32, flags: u32, slot: *mut *mut f32) -> i32 {
    guard(-1, || {
        let (Some(t), false) = (unsafe { t.as_ref() }, slot.is_null()) else { return -1 };
        match t.attach(channel_mask, flags & thread::F_ELIGIBLE != 0) {
            Some((k, p)) => {
                unsafe { *slot = p };
                k as i32
            }
            None => -1,
        }
    })
}

// ----- the mixer thread -----

/// The source is gone: AudioMixer must no longer write its slot (remove the
/// track from AudioMixer first).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lsa_source_detach(t: *mut LsaThread, source: i32) {
    let _rt = rt_scope();
    guard((), || {
        if let (Some(t), Ok(k)) = (unsafe { t.as_ref() }, usize::try_from(source)) {
            t.detach(k);
        }
    })
}

/// Per cycle, for each source AudioMixer wrote: `F_ACTIVE`, and
/// `F_ELIGIBLE` if it may be spatialized.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lsa_source_flags(t: *mut LsaThread, source: i32, flags: u32) {
    let _rt = rt_scope();
    guard((), || {
        if let (Some(t), Ok(k)) = (unsafe { t.as_ref() }, usize::try_from(source)) {
            t.source_flags(k, flags);
        }
    })
}

/// An object source for the thread (`objects.rs`): a decoder's objects, taken
/// in as they are. One a thread. 0, or -1 (the thread has one). Setup.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lsa_objects_attach(t: *mut LsaThread) -> i32 {
    guard(-1, || match unsafe { t.as_ref() } {
        Some(t) if t.objects_attach() => 0,
        _ => -1,
    })
}

/// The thread's object source is gone: no `lsa_objects_feed` follows.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lsa_objects_detach(t: *mut LsaThread) {
    guard((), || {
        if let Some(t) = unsafe { t.as_ref() } {
            t.objects_detach();
        }
    })
}

/// The mixer thread, per cycle, before `lsa_render`: the `n` pieces of the
/// object source's units this cycle plays, in order (their frames add up to
/// the cycle's), the source's gain, and `fade` (not 0: the objects take over
/// from something that played in their place, and come in over 20 ms).
/// Their planes and commits are read where they lie, during the cycle's
/// `lsa_render`. Returns 1 when that render plays them, 0 when it does not
/// (spatialization is off for the device, or the objects' engine is not
/// there yet): the caller then plays what it has in their place.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lsa_objects_feed(t: *mut LsaThread, segments: *const objects::ObjectSegment, n: u32, gain: f32, fade: i32) -> i32 {
    let _rt = rt_scope();
    guard(0, || {
        let Some(t) = (unsafe { t.as_ref() }) else { return 0 };
        let segs = if segments.is_null() { &[][..] } else { unsafe { std::slice::from_raw_parts(segments, n as usize) } };
        i32::from(unsafe { t.objects_feed(segs, gain, fade != 0) })
    })
}

/// Renders the cycle's sources, added into `out` (`frames` frames,
/// `stride` floats each, the output's channels first).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lsa_render(t: *mut LsaThread, frames: u32, out: *mut f32, stride: u32) {
    let _rt = rt_scope();
    guard((), || {
        if let Some(t) = unsafe { t.as_ref() } {
            unsafe { t.render(frames as usize, out, stride as usize) };
        }
    })
}

/// The thread's devices (types, and their addresses: may be null).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lsa_device_changed(t: *mut LsaThread, types: *const u32, addresses: *const *const c_char, n: u32) {
    let _rt = rt_scope();
    guard((), || {
        let Some(t) = (unsafe { t.as_ref() }) else { return };
        let n = (n as usize).min(thread::MAX_DEVICES);
        let mut ty = [0u32; thread::MAX_DEVICES];
        let mut ad: [&[u8]; thread::MAX_DEVICES] = [&[]; thread::MAX_DEVICES];
        for i in 0..n {
            if !types.is_null() {
                ty[i] = unsafe { *types.add(i) };
            }
            if !addresses.is_null() {
                let a = unsafe { *addresses.add(i) };
                if !a.is_null() {
                    ad[i] = unsafe { CStr::from_ptr(a) }.to_bytes();
                }
            }
        }
        t.device_changed(&ty[..n], &ad[..n]);
    })
}

/// The thread goes to standby: its engines start over.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lsa_standby(t: *mut LsaThread) {
    let _rt = rt_scope();
    guard((), || {
        if let Some(t) = unsafe { t.as_ref() } {
            t.standby();
        }
    })
}

/// The latency LSA adds on the thread (frames).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lsa_thread_latency(t: *const LsaThread) -> u32 {
    guard(0, || unsafe { t.as_ref() }.map_or(0, |t| t.latency()))
}

// ----- control (Spatializer.cpp's engine, the app; any thread) -----

fn with_ctx(f: impl FnOnce(&'static ctx::Ctx)) {
    guard((), || {
        if let Some(c) = ctx::get() {
            f(c)
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn lsa_set_level(level: i32) {
    with_ctx(|c| c.control.set_level(level));
}

#[unsafe(no_mangle)]
pub extern "C" fn lsa_set_head_tracking_mode(mode: i32) {
    with_ctx(|c| {
        let before = c.control.head_tracked();
        c.control.set_head_tracking_mode(mode);
        if !before && c.control.head_tracked() {
            c.warm_bank();
        }
    });
}

/// The head-to-stage pose: tx ty tz (m), rx ry rz (rotation vector, rad).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lsa_set_head_pose(pose: *const f32) {
    with_ctx(|c| {
        if !pose.is_null() {
            let p: [f32; 6] = std::array::from_fn(|i| unsafe { *pose.add(i) });
            c.control.set_pose(p);
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn lsa_set_display_orientation(radians: f32) {
    with_ctx(|c| c.control.set_display_orientation(radians));
}

/// A foldable's hinge angle (radians: 0 closed, pi flat open), as the
/// Spatializer is told it. Kept and reported in the status; nothing that is
/// rendered follows it.
#[unsafe(no_mangle)]
pub extern "C" fn lsa_set_hinge_angle(radians: f32) {
    with_ctx(|c| c.control.set_hinge_angle(radians));
}

/// Whether a foldable is folded (0: not). Kept and reported, as the hinge angle.
#[unsafe(no_mangle)]
pub extern "C" fn lsa_set_fold_state(folded: i32) {
    with_ctx(|c| c.control.set_fold_state(folded != 0));
}

/// The framework's spatialization mode for a device type (`LSA_MODE_*`).
#[unsafe(no_mangle)]
pub extern "C" fn lsa_set_device_mode(device_type: u32, mode: i32) {
    with_ctx(|c| {
        c.control.set_device_mode(device_type, mode);
        c.wake();
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn lsa_set_stereo(on: i32) {
    with_ctx(|c| c.control.set_stereo(on != 0));
}

/// A message from the LSA app (`LSA_KEY_PUT` / `DELETE` / `COMMIT`): 0,
/// -EAGAIN (the previous one is still being written: send it again), or
/// -EINVAL. Or one of the framework's own (`LSA_KEY_DEVICE_MODE`,
/// `LSA_KEY_STEREO`), which set the control block at once: 0 or -EINVAL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lsa_set_parameter(key: u32, value: *const u8, len: usize) -> i32 {
    guard(ctx::E_INVALID, || {
        let Some(c) = ctx::get() else { return ctx::E_INVALID };
        let v = if value.is_null() || len == 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(value, len) } };
        c.post(key, v)
    })
}

/// `LSA_KEY_STATUS` (the status text) or `LSA_KEY_GET` (`value`: a kept
/// file's path) into `out`. Returns the full length (more than `cap`: cut),
/// or -EINVAL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lsa_get_parameter(key: u32, value: *const u8, len: usize, out: *mut u8, cap: usize) -> i64 {
    guard(ctx::E_INVALID as i64, || {
        let Some(c) = ctx::get() else { return ctx::E_INVALID as i64 };
        let out = if out.is_null() || cap == 0 { &mut [][..] } else { unsafe { std::slice::from_raw_parts_mut(out, cap) } };
        match key {
            ctx::KEY_STATUS => status(c, out) as i64,
            ctx::KEY_GET => {
                let v = if value.is_null() { &[][..] } else { unsafe { std::slice::from_raw_parts(value, len) } };
                match std::str::from_utf8(v).ok().and_then(|p| c.get_file(p, out)) {
                    Some(n) => n as i64,
                    None => ctx::E_INVALID as i64,
                }
            }
            _ => ctx::E_INVALID as i64,
        }
    })
}

/// The status text (NUL-terminated, cut at `cap`), for `dumpsys`. Returns
/// its full length.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lsa_get_status(out: *mut c_char, cap: usize) -> i64 {
    guard(-1, || {
        let Some(c) = ctx::get() else { return -1 };
        if out.is_null() || cap == 0 {
            return status(c, &mut []) as i64;
        }
        let buf = unsafe { std::slice::from_raw_parts_mut(out as *mut u8, cap) };
        let (body, nul) = buf.split_at_mut(cap - 1);
        let n = status(c, body);
        let end = n.min(body.len());
        if end < body.len() {
            body[end] = 0;
        }
        nul[0] = 0;
        n as i64
    })
}

/// Writes into a byte slice without allocating; counts what did not fit.
struct SliceWriter<'a> {
    buf: &'a mut [u8],
    len: usize,
}

impl std::fmt::Write for SliceWriter<'_> {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        let b = s.as_bytes();
        let at = self.len.min(self.buf.len());
        let n = b.len().min(self.buf.len() - at);
        self.buf[at..at + n].copy_from_slice(&b[..n]);
        self.len += b.len();
        Ok(())
    }
}

/// The status text into `out`; returns its full length.
fn status(c: &ctx::Ctx, out: &mut [u8]) -> usize {
    let mut w = SliceWriter { buf: out, len: 0 };
    let ctl = &c.control;
    let _ = writeln!(
        w,
        "lsa: level {} head tracking {} stereo {} orientation {:.3} hinge {:.3} folded {} generation {}",
        ctl.level(),
        ctl.head_tracking_mode(),
        ctl.stereo() as u8,
        ctl.display_orientation(),
        ctl.hinge_angle(),
        ctl.folded() as u8,
        ctl.generation()
    );
    #[cfg(feature = "rt-audit")]
    let _ = writeln!(w, "rt-audit: {} allocator calls in mixer-thread entry points", audit::count());
    let threads = c.threads.lock().unwrap_or_else(|e| e.into_inner());
    for t in threads.iter() {
        let f = t.facts();
        let _ = writeln!(
            w,
            "thread {}: {} Hz, {} frames, device {} ({}), type {}, mode {}, latency {}{}{}",
            t.id,
            t.rate(),
            t.cap,
            f.device,
            layout::Names(f.positions),
            // What `mode = auto` resolves to here, whatever the mode in force is.
            if f.headphones { "headphones" } else { "speakers" },
            match t.params_mode() {
                Some(lsa_core::config::Mode::Headphones) => "headphones",
                Some(lsa_core::config::Mode::Speakers) => "speakers",
                Some(lsa_core::config::Mode::Passthrough) => "pass-through",
                None => "none",
            },
            t.latency(),
            if t.plain_direct() { ", plain sources without an engine" } else { "" },
            if t.in_standby() { ", standby" } else { "" }
        );
        for role in ROLES {
            if let Some(sink) = t.engine_sink(role) {
                let _ = write!(w, "  {} ({}): ", role.label(), sink.label());
                t.status(role, &mut w);
                let _ = writeln!(w);
            }
        }
    }
    w.len
}
