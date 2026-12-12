//! What the integration tests share: a context without the manager thread
//! (each test steps the manager itself), sources, cycles, settling.
#![allow(dead_code)]

use std::time::{Duration, Instant};

use lsa_af::ctx::{self, Ctx};
use lsa_af::engine::ROLES;
use lsa_af::thread::{F_ACTIVE, F_ELIGIBLE, ThreadShared};

/// The HRTF set: `LSA_TEST_SOFA` (on the phone, the one pushed with the
/// tests), else this machine's.
pub fn sofa() -> String {
    std::env::var("LSA_TEST_SOFA").unwrap_or_else(|_| "/usr/share/libmysofa/default.sofa".into())
}
pub const SPEAKER: u32 = 0x2;
pub const WIRED_HEADPHONE: u32 = 0x8;

/// The test binary's context: a fresh data directory, no manager thread.
pub fn ctx() -> &'static Ctx {
    let dir = std::env::temp_dir().join(format!("lsa-af-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    ctx::init_with(dir, sofa(), false)
}

pub struct Src {
    pub k: usize,
    pub slot: *mut f32,
    pub ch: usize,
    pub flags: u32,
}

pub fn attach(t: &ThreadShared, mask: u32, flags: u32) -> Src {
    let (k, slot) = t.attach(mask, flags & F_ELIGIBLE != 0).expect("attached");
    Src { k, slot, ch: lsa_af::layout::parse(mask).unwrap().channels(), flags }
}

pub struct Rng(pub u32);

impl Rng {
    /// Uniform in [-0.5, 0.5).
    pub fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / 16_777_216.0 - 0.5
    }
}

/// One mix cycle: each source's slot filled by `fill(source, channel, frame)`
/// and flagged, then rendered into `out` (cleared first).
pub fn cycle(t: &ThreadShared, srcs: &[Src], out: &mut [f32], stride: usize, frames: usize, fill: &mut dyn FnMut(usize, usize, usize) -> f32) {
    for (i, s) in srcs.iter().enumerate() {
        let x = unsafe { std::slice::from_raw_parts_mut(s.slot, frames * s.ch) };
        for f in 0..frames {
            for c in 0..s.ch {
                x[f * s.ch + c] = fill(i, c, f);
            }
        }
        t.source_flags(s.k, s.flags | F_ACTIVE);
    }
    out.fill(0.0);
    unsafe { t.render(frames, out.as_mut_ptr(), stride) };
}

/// Whether every engine the thread holds plays its final design (no
/// stand-in while HRTF tables or a GraphicEQ are built).
pub fn settled(t: &ThreadShared) -> bool {
    ROLES.iter().all(|&r| {
        if t.engine_sink(r).is_none() {
            return true;
        }
        let mut s = String::new();
        t.status(r, &mut s);
        !s.is_empty() && !s.contains("tables are built") && !s.contains("being built")
    })
}

/// Cycles of silence with the manager between them until the engines the
/// sources need exist and play their final designs.
pub fn settle(c: &Ctx, t: &ThreadShared, srcs: &[Src], stride: usize, frames: usize, roles: &[lsa_af::engine::Role]) {
    let mut out = vec![0.0f32; frames * stride];
    let t0 = Instant::now();
    loop {
        cycle(t, srcs, &mut out, stride, frames, &mut |_, _, _| 0.0);
        c.manage_once();
        if roles.iter().all(|&r| t.engine_sink(r).is_some()) && settled(t) {
            // The new designs fade in over 20 ms of renders.
            for _ in 0..20 {
                cycle(t, srcs, &mut out, stride, frames, &mut |_, _, _| 0.0);
            }
            return;
        }
        assert!(t0.elapsed() < Duration::from_secs(300), "engines did not settle");
        std::thread::sleep(Duration::from_millis(20));
    }
}
