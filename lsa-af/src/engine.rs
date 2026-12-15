//! The lsa-core instances a mixer thread renders with (engines), and where
//! their configuration comes from (`LsaSource`).

use std::sync::{Arc, Weak};
use std::time::SystemTime;

use lsa_core::config::{Config, DeviceFacts, Mode};
use lsa_core::engine::prefault;
use lsa_core::objects;
use lsa_core::positions::N_POS;
use lsa_core::render::{HostCalls, Inputs, Instance, Sink};
use lsa_core::worker::ConfigSource;

use crate::ctx::Ctx;
use crate::thread::{Params, ThreadShared};

/// The core's default SOFA path (`Config::from_facts`): the phone's
/// (`Ctx::default_sofa`) when the settings name none.
pub const LINUX_DEFAULT_SOFA: &str = "/usr/share/libmysofa/default.sofa";

/// Master Objects' objects when it renders the Ambisonics scene on
/// headphones: none is ever fed (the scene comes in beside them,
/// `set_scene_add`), so the fewest there can be.
pub const SCENE_OBJECTS: usize = 1;

/// What an engine renders.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    /// Spatialized beds, in the device's mode: the Master. On headphones its
    /// per-position filters follow the head (`Config::listener_turns`,
    /// `Instance::set_listener`).
    SpatialBed = 0,
    /// Spatialized Ambisonics: Master Ambisonics on speakers and in
    /// pass-through; on headphones Master Objects with no object fed, whose
    /// scene the Ambisonics are added into and which turns with the head.
    SpatialAcn = 1,
    /// Beds that are not spatialized: the Master in pass-through.
    PlainBed = 2,
    /// Ambisonics that is not spatialized: Master Ambisonics in pass-through.
    PlainAcn = 3,
    /// Objects (`objects.rs`: an object source's mono planes and commits):
    /// Master Objects in the device's mode, its objects the source's.
    Objects = 4,
}

/// How many roles there are.
pub const N_ROLES: usize = 5;
pub const ROLES: [Role; N_ROLES] = [Role::SpatialBed, Role::SpatialAcn, Role::PlainBed, Role::PlainAcn, Role::Objects];

impl Role {
    pub fn index(self) -> usize {
        self as usize
    }

    pub fn label(self) -> &'static str {
        ["spatial bed", "spatial ambisonics", "plain bed", "plain ambisonics", "objects"][self as usize]
    }

    /// The sink this role renders with when the spatial roles' mode is `mode`.
    pub fn sink(self, mode: Mode) -> Sink {
        match self {
            Role::SpatialBed | Role::PlainBed => Sink::Master,
            Role::SpatialAcn if mode == Mode::Headphones => Sink::Objects,
            Role::SpatialAcn | Role::PlainAcn => Sink::Decoder,
            Role::Objects => Sink::Objects,
        }
    }
}

/// The configuration of `role` for a device with these facts: Linux's
/// (the settings' `[global]`, the device's own section, its curve files),
/// then what the role forces.
pub fn config_for(ctx: &Ctx, facts: &DeviceFacts, settings: &str, role: Role) -> Config {
    let mut c = Config::from_facts(facts, settings);
    if c.hrtf == LINUX_DEFAULT_SOFA {
        c.hrtf = ctx.default_sofa.clone();
    }
    c.read_eq(&ctx.settings_path());
    match role {
        Role::PlainBed | Role::PlainAcn => c.mode = Mode::Passthrough,
        // Headphones: the bed's filters follow a tracked head. Without head
        // tracking nothing turns, and positions that mirror each other are
        // folded (half the filters; a design of its own, so the engine
        // changes over when head tracking is switched).
        Role::SpatialBed if c.mode == Mode::Headphones => {
            if ctx.control.head_tracked() {
                c.listener_turns = true;
            } else {
                c.mirror_pairs = true;
            }
        }
        // No object is fed: no distance effects, the shortest delay rings.
        Role::SpatialAcn if c.mode == Mode::Headphones => c.object_max_distance = 0.0,
        // An object's place is a direction (the room a decoder's metadata
        // describes has no size in metres): no distance effects either.
        Role::Objects => c.object_max_distance = 0.0,
        _ => {}
    }
    c
}

/// An engine's configuration source: its thread's facts and the settings.
/// It holds its thread weakly: an engine never keeps its thread alive.
pub struct LsaSource {
    pub role: Role,
    pub thread: Weak<ThreadShared>,
    pub ctx: &'static Ctx,
}

impl ConfigSource for LsaSource {
    fn stamps(&mut self, _device: &str) -> [Option<SystemTime>; 3] {
        // Every change reaches the engine as a new serial (`Params::serial`):
        // nothing to poll.
        [None; 3]
    }

    fn load(&mut self) -> Config {
        match self.thread.upgrade() {
            Some(t) => config_for(self.ctx, &t.facts(), &self.ctx.settings(), self.role),
            // The thread is gone (its engines are being freed): anything that renders.
            None => Config::from_text("", ""),
        }
    }

    fn status(&mut self, text: &str) {
        if let Some(t) = self.thread.upgrade() {
            t.set_status(self.role, text);
        }
    }
}

/// One engine: the instance and its 35 planar outputs.
pub struct Engine {
    pub role: Role,
    pub sink: Sink,
    pub rate: u32,
    /// Samples per output channel (the thread's frames when it was made).
    pub frames: usize,
    pub n_in: usize,
    pub inst: Instance,
    /// Its inputs' handle: the manager declares the inputs the attached
    /// sources may write (`ThreadShared::manage`), whose history then holds
    /// memory.
    pub inputs: Inputs,
    /// N_POS x `frames`.
    pub out: Vec<f32>,
    /// Samples since one of its inputs last carried a source: after
    /// `IDLE_S` the engine is not rendered (it would render silence).
    pub idle: usize,
    /// The latency it reported last (samples).
    pub latency: u32,
    /// The configuration serial its last `begin` was given, and the calls
    /// it has been at rest for (`thread::REST_CALLS`).
    pub begun: u32,
    pub rest: u32,
}

// The instance is used by one thread at a time: made on the manager,
// rendered on its mixer thread, freed on the manager after the mixer thread
// stopped reading it (`ThreadShared::retire`).
unsafe impl Send for Engine {}

/// An engine sleeps after this long without a source: longer than any tail
/// it can have (filters, a GraphicEQ, the limiters' release).
pub const IDLE_S: f32 = 2.0;

impl Engine {
    /// A new engine (the manager thread: allocates).
    pub fn new(ctx: &'static Ctx, thread: &Arc<ThreadShared>, role: Role, mode: Mode, rate: u32, frames: usize) -> Option<Box<Engine>> {
        let sink = role.sink(mode);
        let source = Box::new(LsaSource { role, thread: Arc::downgrade(thread), ctx });
        let n_obj = match (role, sink) {
            (Role::Objects, _) => crate::objects::OBJECT_MAX,
            (_, Sink::Objects) => SCENE_OBJECTS,
            _ => objects::MAX_OBJECTS,
        };
        // A mixer thread's calls are `frames` samples at most; and the input
        // history holds memory only for the inputs the thread's sources may
        // write, once a design reads it (a plain bed's engine of gains alone
        // holds none of its 4.6 MB, a 7.1.4 bed's 1.6 MB).
        let mut inst = Instance::for_host(sink, rate, source, n_obj, HostCalls { max_call: frames, lazy_history: true })?;
        let inputs = inst.inputs();
        let latency = inst.activate();
        let mut out = vec![0.0f32; N_POS * frames];
        prefault(&mut out);
        Some(Box::new(Engine { role, sink, rate, frames, n_in: sink.n_in(), inst, inputs, out, idle: 0, latency, begun: u32::MAX, rest: 0 }))
    }

    /// Whether it renders `role` for a thread with these parameters and
    /// calls of up to `frames` samples.
    pub fn fits(&self, role: Role, p: &Params, frames: usize) -> bool {
        self.role == role && self.sink == role.sink(p.mode) && self.rate == p.rate && self.frames >= frames
    }
}
