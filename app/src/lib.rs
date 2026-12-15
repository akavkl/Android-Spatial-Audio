//! The Linux Spatial Audio app behind Android Settings' Spatial Audio page
//! (Settings > Sound & vibration > Spatial Audio): the settings model, the
//! messages to the engine in audioserver and what its status says. Settings
//! draws the rows with its own widgets and calls this through JNI (`jni/lib.rs`).
//!
//! The settings' parser, the editing of settings.ini, the GUI's model and the
//! 3D view's maths are the Linux project's own files, compiled in from where
//! they live (as its `control/` compiles in the core's): the page means by
//! settings.ini exactly what the engine and the Linux app mean. `linux_core`,
//! `linux_control` and `engine` in this directory are links to the sources
//! of the Linux repository's `core/` and `control/` and of `lsa-af`: links,
//! not paths with `..`, because the ROM's Soong compiles this crate through a
//! link of its own and checks the names of the files rustc read.
//! Graphene_Custom's `stage_lsa` checks them against its `LSA_REPO`.
//!
//! Nothing here may panic on what a user, a file or the engine can hand it:
//! the ROM builds Rust for the device with panic=abort, which would end
//! Settings.
//!
//! Left out (the user, 2026-12-15): the per-speaker EQ and the Objects tab
//! with the object distances. Their keys in settings.ini stay as they are.

#[path = "linux_core/config.rs"]
pub mod config;
#[path = "linux_core/eq.rs"]
pub mod eq;
#[path = "linux_core/positions.rs"]
pub mod positions;

#[path = "linux_control/fmt.rs"]
pub mod fmt;
#[path = "linux_control/ini.rs"]
pub mod ini;
#[path = "linux_control/layouts.rs"]
pub mod layouts;
#[path = "linux_control/lists.rs"]
pub mod lists;
#[path = "linux_control/gui/model.rs"]
pub mod model;
#[path = "linux_control/gui/view3d.rs"]
pub mod view3d;

/// Android's device types and the names `[device "..."]` sections use: the engine's own table.
#[path = "engine/devices.rs"]
pub mod devices;

pub mod facts;
pub mod scene;
pub mod session;
pub mod sofa;
pub mod wire;

/// What `model.rs` takes from the Linux command (`cli.rs`, which is built on
/// PipeWire): there a SOFA file's path is made absolute against the shell's
/// home and working directory. Here every path is one `sofa::path` made, in
/// audioserver's directory.
pub mod cli {
    pub fn abspath(p: &str) -> std::path::PathBuf {
        std::path::PathBuf::from(p)
    }
}
