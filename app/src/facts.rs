//! What the engine's status text says (`lsa-af`, `status`): per mixer thread
//! the device it plays into, that device's channels, what `auto` means there
//! and the mode it renders in, and per renderer the Linux plugin's status.

use crate::devices;
use crate::model::active_text;

/// One renderer of a thread: its status as `key=value` lines.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Renderer {
    pub label: String,
    pub values: Vec<(String, String)>,
}

impl Renderer {
    pub fn all<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.values.iter().filter(move |(k, _)| k == key).map(|(_, v)| v.as_str())
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Thread {
    pub device: String,
    /// The output's channels, the core's names (`FL,FR`).
    pub positions: String,
    /// What `mode = auto` resolves to: `headphones` or `speakers`.
    pub auto: String,
    /// The mode in force: `headphones`, `speakers`, `passthrough`.
    pub mode: String,
    pub standby: bool,
    pub renderers: Vec<Renderer>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    /// Counts the changes the engine has taken (a commit is one).
    pub generation: u32,
    pub threads: Vec<Thread>,
}

/// The text after `key` in a comma list's fields.
fn field<'a>(fields: &[&'a str], key: &str) -> Option<&'a str> {
    fields.iter().find_map(|f| f.trim().strip_prefix(key))
}

/// `thread 13: 48000 Hz, 480 frames, device speaker (FL,FR), type speakers, mode speakers, latency 0, standby`
fn thread(line: &str) -> Option<Thread> {
    let rest = line.strip_prefix("thread ")?;
    let at = rest.find(", device ")? + ", device ".len();
    let rest = &rest[at..];
    let open = rest.find(" (")?;
    let close = open + rest[open..].find(')')?;
    let fields: Vec<&str> = rest[close + 1..].split(',').collect();
    let word = |v: &str| if v == "pass-through" { "passthrough".to_string() } else { v.to_string() };
    Some(Thread {
        device: rest[..open].to_string(),
        positions: rest[open + 2..close].to_string(),
        auto: word(field(&fields, "type ")?),
        mode: word(field(&fields, "mode ")?),
        standby: field(&fields, "standby").is_some(),
        renderers: Vec::new(),
    })
}

impl Status {
    pub fn parse(text: &str) -> Status {
        let mut out = Status::default();
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("lsa: ") {
                let words: Vec<&str> = rest.split(' ').collect();
                let at = words.iter().position(|w| *w == "generation");
                out.generation = at.and_then(|i| words.get(i + 1)).and_then(|g| g.parse().ok()).unwrap_or(0);
            } else if line.starts_with("thread ") {
                out.threads.extend(thread(line));
            } else if let Some(t) = out.threads.last_mut() {
                // "  spatial bed (master): plugin=master", then the rest of its lines.
                let pair = match line.strip_prefix("  ").and_then(|l| l.split_once("): ")) {
                    Some((label, first)) => {
                        t.renderers.push(Renderer { label: format!("{label})"), values: Vec::new() });
                        first
                    }
                    None => line,
                };
                if let (Some(r), Some((k, v))) = (t.renderers.last_mut(), pair.split_once('=')) {
                    r.values.push((k.to_string(), v.to_string()));
                }
            }
        }
        out
    }

    /// The thread that plays into the device now, else one that would.
    pub fn thread(&self, device: &str) -> Option<&Thread> {
        let mut of = self.threads.iter().filter(|t| t.device == device);
        of.clone().find(|t| !t.standby).or_else(|| of.next())
    }

    /// The device's facts as the Linux model reads them. A connected device
    /// no thread plays into is taken as stereo, with its type's meaning of
    /// `auto`; one that is not connected has none.
    pub fn active_text(&self, device: &str, connected: bool) -> Option<String> {
        if let Some(t) = self.thread(device) {
            return Some(active_text(device, &t.positions, &t.auto));
        }
        let worn = split_name(device).is_some_and(|(t, _)| devices::is_headphones(t));
        connected.then(|| active_text(device, "FL,FR", if worn { "headphones" } else { "speakers" }))
    }

    /// What the renderers of the threads that play into `device` (None: any
    /// device) could not do: their errors, then what they warn of, each once.
    pub fn problems(&self, device: Option<&str>) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for key in ["error", "warning"] {
            for t in self.threads.iter().filter(|t| device.is_none_or(|d| t.device == d)) {
                for v in t.renderers.iter().flat_map(|r| r.all(key)) {
                    if !out.iter().any(|o| o == v) {
                        out.push(v.to_string());
                    }
                }
            }
        }
        out
    }
}

/// `bt_a2dp:00:11:22:33:44:55` -> its type and address (`devices::name` read back).
pub fn split_name(name: &str) -> Option<(u32, &str)> {
    let (kind, address) = name.split_once(':').unwrap_or((name, ""));
    let bits = (0..31).map(|b| 1u32 << b).chain([0x4_0001, 0x2000_0001, 0x2000_0002, 0x2000_0004]);
    bits.into_iter().find(|&t| devices::name(t, "") == kind).map(|t| (t, address))
}

/// Outputs no media is played into (calls, loopbacks): no row of their own.
fn listed(t: u32) -> bool {
    const EARPIECE: u32 = 0x1;
    const SCO: u32 = 0x10 | 0x20 | 0x40;
    const REMOTE_SUBMIX: u32 = 0x8000;
    const TELEPHONY_TX: u32 = 0x1_0000;
    const FM: u32 = 0x10_0000;
    const SPEAKER_SAFE: u32 = 0x40_0000;
    const BUS: u32 = 0x100_0000;
    const PROXY: u32 = 0x200_0000;
    const ECHO_CANCELLER: u32 = 0x1000_0000;
    const NOT: u32 = EARPIECE | SCO | REMOTE_SUBMIX | TELEPHONY_TX | FM | SPEAKER_SAFE | BUS | PROXY | ECHO_CANCELLER;
    t != devices::NONE && !(t.is_power_of_two() && t & NOT != 0)
}

/// The devices with a page, by name: the connected outputs in their order,
/// then those settings.ini has a section for.
pub fn device_names(connected: &[(u32, String)], settings: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (t, address) in connected.iter().filter(|(t, _)| listed(*t)) {
        let n = devices::name(*t, address);
        if !out.contains(&n) {
            out.push(n);
        }
    }
    for d in crate::ini::Settings::parse(settings).device_names() {
        if !out.iter().any(|o| o == d) {
            out.push(d.to_string());
        }
    }
    out
}
