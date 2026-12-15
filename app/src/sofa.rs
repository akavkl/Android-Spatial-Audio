//! Imported HRTF sets: a SOFA file is sent to the engine's `sofa/` under a
//! name made of its own and a hash of its bytes (the engine keeps a set by its
//! path: another file under the same name would not be read before a
//! restart), and `hrtf` in settings.ini names it by its path there.

use std::collections::BTreeSet;

use crate::ini::Settings;

/// Where the engine keeps its files (`LsaMixer.cpp`: `lsa_global_init`).
pub const DATA_DIR: &str = "/data/misc/audioserver/lsa/";
/// `hrtf`'s value for the phone's own set: Linux's default (`config.rs`),
/// which the engine takes as `/system/etc/lsa/default.sofa`. A device's page
/// writes it where all devices have an imported set.
pub const BUILT_IN: &str = "/usr/share/libmysofa/default.sofa";

/// Larger than any HRTF set: not sent.
pub const SIZE_MAX: u64 = 256 << 20;

/// FNV-1a, 64 bits; `h`: `HASH_START`, then what the call before returned.
pub const HASH_START: u64 = 0xcbf2_9ce4_8422_2325;
pub fn hash(h: u64, data: &[u8]) -> u64 {
    data.iter().fold(h, |h, &b| (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3))
}

/// Whether a file that starts with `head` can be a SOFA file: they are HDF5
/// files. (Whether it is an HRTF set the engine can use, the engine says.)
pub fn looks_like_sofa(head: &[u8]) -> bool {
    head.starts_with(b"\x89HDF\r\n\x1a\n")
}

/// The file's path relative to the engine's data directory, from the name it
/// was picked under and its hash.
pub fn path(name: &str, hash: u64) -> String {
    let base = name.rsplit('/').next().unwrap_or(name);
    let cut = base.len().saturating_sub(5);
    let stem = match base.get(cut..) {
        Some(ext) if ext.eq_ignore_ascii_case(".sofa") => &base[..cut],
        _ => base,
    };
    let clean: String = stem.chars().take(64).map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') { c } else { '_' }).collect();
    let clean = if clean.is_empty() { "hrtf" } else { clean.as_str() };
    format!("sofa/{clean}-{hash:016x}.sofa")
}

/// `hrtf`'s value for a file at `path` (relative, from `path`).
pub fn value(path: &str) -> String {
    format!("{DATA_DIR}{path}")
}

/// What to call the set `hrtf` names: "" for the phone's own, the imported
/// file's name without its hash, or the value as it is.
pub fn label(value: &str) -> &str {
    if value.is_empty() || value == BUILT_IN {
        return "";
    }
    let Some(file) = value.strip_prefix(DATA_DIR).and_then(|p| p.strip_prefix("sofa/")).and_then(|p| p.strip_suffix(".sofa")) else { return value };
    match file.rsplit_once('-') {
        Some((stem, h)) if h.len() == 16 && h.bytes().all(|b| b.is_ascii_hexdigit()) => stem,
        _ => file,
    }
}

/// The imports (relative paths) a settings.ini names.
fn named(settings: &str) -> BTreeSet<String> {
    let s = Settings::parse(settings);
    let mut sections = vec![crate::ini::section_name(None)];
    sections.extend(s.device_names().into_iter().map(|d| crate::ini::section_name(Some(d))));
    sections
        .iter()
        .filter_map(|x| s.get(x, "hrtf"))
        .filter_map(|v| v.strip_prefix(DATA_DIR))
        .filter(|p| p.starts_with("sofa/"))
        .map(str::to_string)
        .collect()
}

/// The imports `before` named and `after` does not: to be deleted once
/// `after` is the engine's settings.ini.
pub fn unused(before: &str, after: &str) -> Vec<String> {
    let keep = named(after);
    named(before).into_iter().filter(|p| !keep.contains(p)).collect()
}
