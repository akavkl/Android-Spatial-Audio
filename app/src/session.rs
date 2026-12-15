//! One page's settings: `[global]` ("All devices") or a device's section, as
//! the Linux GUI's model has them. A change is held by the model and leaves
//! it at `commit` as the new text of settings.ini; the page commits after
//! every change (there is no Apply on Android).

use crate::config::{CROSSOVER_RANGE, ELEVATION_RANGE, LFE_GAIN_DB_RANGE, MIN_DISTANCE_M, MIN_LEVEL_DB, Mode};
use crate::fmt::g;
use crate::ini::{Settings, apply_edits};
use crate::layouts::mirrored;
use crate::model::{HRTF, KEYS, LATENCY, LFE_GAIN, MODE, Model, Scope, VIRTUAL};
use crate::positions::{AZ, EL, IS_LFE, N_POS, NAMES};
use crate::scene::Scene;

/// The settings of a page, in its order: indices into the model's `KEYS`.
/// The object distances (`OBJ_MAX`, `OBJ_MIN`) are not among them.
pub const PAGE_KEYS: [usize; 5] = [MODE, VIRTUAL, LATENCY, HRTF, LFE_GAIN];

/// The index of a page's key by its name in settings.ini.
pub fn key_index(name: &str) -> Option<usize> {
    PAGE_KEYS.into_iter().find(|&k| KEYS[k] == name)
}

/// The renderer's value where settings.ini has none (`config.rs`).
fn default(k: usize) -> &'static str {
    match k {
        MODE | VIRTUAL => "auto",
        LATENCY | LFE_GAIN => "0",
        _ => "",
    }
}

/// Where a value comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Default = 0,
    /// A device's page: the value of all devices.
    Global = 1,
    Own = 2,
}

/// A speaker's values, as the page's rows and dialogs take them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Azimuth = 0,
    Elevation = 1,
    Distance = 2,
    Level = 3,
    Crossover = 4,
}

pub const FIELDS: [Field; 5] = [Field::Azimuth, Field::Elevation, Field::Distance, Field::Level, Field::Crossover];

/// (lowest, highest, step) of a dialog's slider. A distance has no highest
/// value in settings.ini: typed, any is taken.
pub fn field_range(f: Field) -> (f64, f64, f64) {
    match f {
        Field::Azimuth => (-180.0, 180.0, 0.5),
        Field::Elevation => (ELEVATION_RANGE.0, ELEVATION_RANGE.1, 0.5),
        Field::Distance => (MIN_DISTANCE_M, 10.0, 0.05),
        Field::Level => (MIN_LEVEL_DB, 0.0, 0.1),
        Field::Crossover => (CROSSOVER_RANGE.0, CROSSOVER_RANGE.1, 1.0),
    }
}

/// The same for the page's numbers (`latency_ms`, `lfe_gain_db`).
pub fn key_range(k: usize) -> Option<(f64, f64, f64)> {
    match k {
        LATENCY => Some((0.0, 400.0, 0.5)),
        LFE_GAIN => Some((LFE_GAIN_DB_RANGE.0, LFE_GAIN_DB_RANGE.1, 0.1)),
        _ => None,
    }
}

/// One speaker of the device.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Speaker {
    pub position: usize,
    /// By `Field`. A distance that is not set: as far as the farthest one
    /// set. A crossover that is not set: the range's lowest.
    pub values: [f64; 5],
    /// Bit f: field f is set in the device's section (azimuth and elevation together).
    pub set: u32,
    pub lfe: bool,
}

pub struct Session {
    pub(crate) model: Model,
    pub(crate) scene: Scene,
}

impl Session {
    /// `device`: its settings name, or None for all devices. `active`: its
    /// facts (`Status::active_text`); None: no speaker layout.
    pub fn open(device: Option<&str>, settings: &str, active: Option<&str>) -> Session {
        let scope = device.map_or(Scope::Global, |d| Scope::Device(d.to_string()));
        Session { model: Model::load(scope, settings, active), scene: Scene::default() }
    }

    /// The engine's settings.ini, or the device's facts, may have changed.
    pub fn refresh(&mut self, settings: &str, active: Option<&str>) {
        self.model.reload(settings);
        if self.model.active() != active {
            self.model.set_active(active);
        }
    }

    pub fn scope(&self) -> &Scope {
        &self.model.scope
    }

    pub fn value(&self, k: usize) -> String {
        self.model.own(k).or_else(|| self.model.inherited(k)).unwrap_or_else(|| default(k).to_string())
    }

    pub fn source(&self, k: usize) -> Source {
        match (self.model.own(k), self.model.inherited(k)) {
            (Some(_), _) => Source::Own,
            (None, Some(_)) => Source::Global,
            (None, None) => Source::Default,
        }
    }

    /// The mode the device's renderer takes from these settings: `headphones`,
    /// `speakers`, `passthrough`, or "" (all devices, a device without facts).
    pub fn renders(&self) -> &'static str {
        self.model.effective_mode().map_or("", Mode::name)
    }

    /// Holds a value; an unreadable one is refused with what it must be.
    /// (Whether a SOFA file is there only the engine can see: its status
    /// says so when it is not.)
    pub fn set(&mut self, k: usize, value: &str) -> Result<(), String> {
        self.model.set_key(k, value.trim().to_string());
        match self.model.field_errors().into_iter().find(|(i, _)| *i == k && k != HRTF) {
            Some((_, e)) => {
                self.model.discard();
                Err(e)
            }
            None => Ok(()),
        }
    }

    /// A device's value falls back to the one of all devices, that one to the default.
    pub fn reset(&mut self, k: usize) {
        self.model.reset_key(k);
    }

    /// The held changes written into `current`, the engine's settings.ini as
    /// it is now; None when nothing is held. The page then shows the result.
    pub fn commit(&mut self, current: &str) -> Option<String> {
        if !self.model.has_edits() {
            return None;
        }
        let (edits, _unreadable) = self.model.edits(&Settings::parse(current));
        let text = apply_edits(current, &edits);
        self.model.discard();
        self.model.reload(&text);
        Some(text)
    }

    // ----- speakers -----

    pub fn speakers(&self) -> Vec<Speaker> {
        let h = self.model.held();
        let dist = self.model.display_dist();
        let bit = |m: u64, i: usize| (m >> i & 1) as u32;
        (0..N_POS)
            .filter(|&i| h.present >> i & 1 != 0)
            .map(|i| Speaker {
                position: i,
                values: [h.az[i], h.el[i], dist[i], h.level[i], if h.xover_set >> i & 1 != 0 { h.xover[i] } else { CROSSOVER_RANGE.0 }],
                set: (bit(h.angle_item, i) * 0b11) | (bit(h.dist_set, i) << 2) | (bit(h.level_set, i) << 3) | (bit(h.xover_set, i) << 4),
                lfe: IS_LFE[i],
            })
            .collect()
    }

    fn present(&self, i: usize) -> bool {
        i < N_POS && self.model.held().present >> i & 1 != 0
    }

    /// Holds a speaker's value (clamped into its range, as the model does).
    pub fn set_speaker(&mut self, i: usize, f: Field, v: f64) -> Result<(), String> {
        if !self.present(i) || !v.is_finite() {
            return Err("a number".into());
        }
        let (az, el) = (self.model.held().az[i], self.model.held().el[i]);
        match f {
            Field::Azimuth => self.model.set_angle(i, v, el),
            Field::Elevation => self.model.set_angle(i, az, v),
            Field::Distance => self.model.set_distance(i, v),
            Field::Level => self.model.set_level(i, v),
            Field::Crossover => self.model.set_crossover(i, v),
        }
        Ok(())
    }

    /// A direction goes back as a whole, as in the Linux GUI.
    pub fn reset_speaker(&mut self, i: usize, f: Field) {
        if !self.present(i) {
            return;
        }
        match f {
            Field::Azimuth | Field::Elevation => self.model.reset_angle(i),
            Field::Distance => self.model.reset_distance(i),
            Field::Level => self.model.reset_level(i),
            Field::Crossover => self.model.reset_crossover(i),
        }
    }

    pub fn reset_all(&mut self, f: Field) {
        match f {
            Field::Azimuth | Field::Elevation => self.model.reset_all_angles(),
            Field::Distance => self.model.reset_all_distances(),
            Field::Level => self.model.reset_all_levels(),
            Field::Crossover => self.model.reset_all_crossovers(),
        }
    }

    /// Left/right pairs that mirror each other where the speakers stand by
    /// default and do not as they are set, in speakers mode only: virtual
    /// speakers are rendered on pairs that mirror each other. (The Linux GUI
    /// warns while a change is held, against the applied layout; here a
    /// change applies at once, and the warning stays with the layout.)
    pub fn broken_pairs(&self) -> Vec<(&'static str, &'static str)> {
        if self.model.effective_mode() != Some(Mode::Speakers) {
            return Vec::new();
        }
        let h = self.model.held();
        let real = || (0..N_POS).filter(|&i| h.present >> i & 1 != 0 && !IS_LFE[i]);
        let mut out = Vec::new();
        for l in real() {
            for r in real() {
                if mirrored((AZ[l], EL[l]), (AZ[r], EL[r])) && !mirrored((h.az[l], h.el[l]), (h.az[r], h.el[r])) {
                    out.push((NAMES[l], NAMES[r]));
                }
            }
        }
        out
    }
}

/// A number as settings.ini has it (`%g`).
pub fn number_text(v: f64) -> String {
    g(v)
}
