//! The engine's message channel (`lsa-af/include/lsa_af.h`, `ctx.rs`), which
//! Settings reaches through `Spatializer.setEffectParameter` and
//! `getEffectParameter`: a file goes over in pieces (`put`), a path goes as
//! its bytes (delete, get), and the settings apply at a commit.

/// `lsa_set_parameter` keys.
pub const KEY_PUT: u32 = 0x4C53_4101;
pub const KEY_DELETE: u32 = 0x4C53_4102;
pub const KEY_COMMIT: u32 = 0x4C53_4103;
/// `lsa_get_parameter` keys.
pub const KEY_STATUS: u32 = 0x4C53_4180;
pub const KEY_GET: u32 = 0x4C53_4181;

/// The engine's answer while it still writes the message before
/// (`E_BUSY`, -EAGAIN): send this one again.
pub const BUSY: i32 = -11;

/// The settings file, relative to the engine's data directory.
pub const SETTINGS: &str = "settings.ini";

/// The bytes of a file sent at once: a quarter of what the engine takes
/// (`CHUNK_MAX`), and small beside a binder transaction's limit, which the
/// message passes twice (system_server, audioserver).
pub const CHUNK: usize = 64 * 1024;

/// One piece of a file (`KEY_PUT`): u64 total, u64 offset, u16 path length,
/// the path, the data; little endian. The engine renames the file into place
/// when the last piece is there.
pub fn put(path: &str, total: u64, offset: u64, data: &[u8]) -> Vec<u8> {
    let mut m = Vec::with_capacity(18 + path.len() + data.len());
    m.extend_from_slice(&total.to_le_bytes());
    m.extend_from_slice(&offset.to_le_bytes());
    m.extend_from_slice(&(path.len() as u16).to_le_bytes());
    m.extend_from_slice(path.as_bytes());
    m.extend_from_slice(data);
    m
}
