//! The mixer-thread entry points never call the allocator (render with
//! design swaps, device changes, head poses, standby, source flags, detach),
//! nor do the control calls, the app's message path or the status.

mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};

use common::*;
use lsa_af::control::{HT_RELATIVE_WORLD, LEVEL_MULTICHANNEL, MODE_BINAURAL, MODE_TRANSAURAL};
use lsa_af::ctx::{KEY_COMMIT, KEY_DEVICE_MODE, KEY_PUT, KEY_STEREO};
use lsa_af::engine::Role;
use lsa_af::layout::{MONO, STEREO, acn_mask};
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

#[test]
fn the_mixer_thread_and_control_paths_never_allocate() {
    let c = ctx();
    c.control.set_level(LEVEL_MULTICHANNEL);
    c.control.set_device_mode(SPEAKER, MODE_TRANSAURAL);
    c.control.set_device_mode(WIRED_HEADPHONE, MODE_BINAURAL);
    c.control.set_head_tracking_mode(HT_RELATIVE_WORLD);
    let (frames, stride) = (480, 2);
    let t = ThreadShared::create(c, 1, 48000, frames, STEREO, (SPEAKER, ""));
    t.device_changed(&[SPEAKER], &[b""]);
    let srcs = vec![
        attach(&t, 0x3F, F_ELIGIBLE), // 5.1
        attach(&t, STEREO, 0),
        attach(&t, acn_mask(1), F_ELIGIBLE),
        attach(&t, MONO, F_ELIGIBLE),
    ];
    c.manage_once();
    settle(c, &t, &srcs, stride, frames, &[Role::SpatialBed, Role::SpatialAcn, Role::PlainBed]);

    // The count sees an allocation (a Vec's alloc and free).
    assert_eq!(counted(|| drop(std::hint::black_box(vec![1u8; 3]))), 2);

    let mut rng = Rng(1);
    let mut out = vec![0.0f32; frames * stride];
    let mut calls = 0;
    let mut heard = [0.0f64; 3];
    for i in 0..900 {
        let ph = i as f32 * 0.05;
        calls += counted(|| {
            if i % 3 == 0 {
                c.control.set_pose([0.0, 0.0, 0.0, 0.2 * ph.sin(), 0.1, 0.8 * ph.cos()]);
            }
            cycle(&t, &srcs, &mut out, stride, frames, &mut |_, _, _| rng.next() * 0.1);
            match i {
                // Speakers to headphones: the bed's filters follow the head, the Ambisonics' scene turns with it.
                300 => t.device_changed(&[WIRED_HEADPHONE], &[b""]),
                500 => t.standby(),
                // Headphones to the speaker again.
                700 => t.device_changed(&[SPEAKER], &[b"x"]),
                _ => {}
            }
        });
        // The manager (allocates: engines, parameters) between cycles, as on the phone.
        c.manage_once();
        assert!(out.iter().all(|v| v.is_finite()), "cycle {i}");
        heard[i / 300] += out.iter().map(|&v| (v as f64) * (v as f64)).sum::<f64>();
        if i == 450 {
            assert_eq!(t.engine_sink(Role::SpatialBed), Some(lsa_core::render::Sink::Master), "headphones: the bed on the Master");
            assert_eq!(t.engine_sink(Role::SpatialAcn), Some(lsa_core::render::Sink::Objects), "headphones: the Ambisonics in the scene");
        }
    }
    assert_eq!(calls, 0, "allocator calls on the mixer thread's paths");
    assert!(heard.iter().all(|&e| e > 1.0), "every phase played: {heard:?}");
    assert_eq!(t.engine_sink(Role::SpatialBed), Some(lsa_core::render::Sink::Master), "back on the speaker");

    // A source going away, from the mixer thread.
    assert_eq!(counted(|| t.detach(srcs[1].k)), 0);

    // Control calls and the app's paths (binder threads).
    let mut msg = Vec::new();
    let body = b"[global]\nlfe_gain_db = 0\n";
    msg.extend((body.len() as u64).to_le_bytes());
    msg.extend(0u64.to_le_bytes());
    msg.extend((b"settings.ini".len() as u16).to_le_bytes());
    msg.extend(b"settings.ini");
    msg.extend(body);
    let mut status = vec![0u8; 1 << 16];
    let n = counted(|| {
        c.control.set_level(LEVEL_MULTICHANNEL);
        c.control.set_device_mode(SPEAKER, MODE_TRANSAURAL);
        c.control.set_pose([0.0; 6]);
        lsa_af::lsa_set_display_orientation(1.5);
        lsa_af::lsa_set_hinge_angle(2.25);
        lsa_af::lsa_set_fold_state(1);
        // The framework's own messages: the stereo toggle, and a device's mode as it knows it.
        assert_eq!(c.post(KEY_STEREO, &[1]), 0);
        assert!(c.control.stereo());
        assert_eq!(c.post(KEY_STEREO, &[0]), 0);
        assert_eq!(c.post(KEY_STEREO, &[2]), -22);
        let mut mode = [0u8; 8];
        mode[..4].copy_from_slice(&0x80u32.to_le_bytes());
        mode[4..].copy_from_slice(&MODE_TRANSAURAL.to_le_bytes());
        assert_eq!(c.post(KEY_DEVICE_MODE, &mode), 0);
        assert_eq!(c.control.device_mode(0x80), Some(MODE_TRANSAURAL));
        mode[4..].copy_from_slice(&(-1i32).to_le_bytes());
        assert_eq!(c.post(KEY_DEVICE_MODE, &mode), 0);
        assert_eq!(c.control.device_mode(0x80), None);
        assert_eq!(c.post(KEY_DEVICE_MODE, &mode[..7]), -22);
        assert_eq!(c.post(KEY_PUT, &msg), 0);
        assert_eq!(unsafe { lsa_af::lsa_get_status(status.as_mut_ptr() as *mut std::ffi::c_char, status.len()) } > 0, true);
    });
    assert_eq!(n, 0, "allocator calls on the control and app paths");
    c.manage_once();
    assert_eq!(counted(|| assert_eq!(c.post(KEY_COMMIT, &[]), 0)), 0);
    c.manage_once();
    let text = String::from_utf8_lossy(&status);
    assert!(text.contains("thread 1: 48000 Hz"), "{text}");
    // The display's orientation, the hinge angle and the fold state, as the C ABI set them.
    assert!(text.contains(" orientation 1.500 hinge 2.250 folded 1 "), "{text}");
}
