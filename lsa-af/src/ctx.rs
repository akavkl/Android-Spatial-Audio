//! The process-wide context (one per audioserver): the control block, the
//! data directory and settings, the file mailbox the LSA app writes
//! through, and the manager thread that does what the mixer threads must
//! not (engines, files, frees).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::thread::Thread;
use std::time::Duration;

use crate::control::Control;
use crate::thread::ThreadShared;

/// The largest chunk of a file the app sends at once (`put`): the mailbox
/// is allocated once, at init, so binder threads only copy into it.
pub const CHUNK_MAX: usize = 256 * 1024;
/// Files the app writes, kept in memory too (`get`): settings.ini and the
/// curve files, never SOFA files.
const KEPT_MAX: usize = 1 << 20;

/// `lsa_set_parameter` results.
pub const OK: i32 = 0;
pub const E_BUSY: i32 = -11; // -EAGAIN: the mailbox holds a chunk not yet written
pub const E_INVALID: i32 = -22; // -EINVAL

pub struct Ctx {
    pub control: Control,
    /// `/data/misc/audioserver/lsa`: settings.ini, the curve files (Linux's
    /// layout: `eq/<device>/<graphic|parametric>/<POS|all>.txt`), imported
    /// SOFA files (`sofa/`), the HRTF cache (`cache/`).
    pub data_dir: PathBuf,
    /// The SOFA file the settings' `hrtf` defaults to.
    pub default_sofa: String,
    settings: Mutex<Arc<String>>,
    /// The files kept in memory (relative path -> bytes), for `get`.
    kept: Mutex<BTreeMap<String, Arc<Vec<u8>>>>,
    mailbox: Mutex<Mailbox>,
    /// Every mixer thread, held here so its last reference drops on the manager.
    pub threads: Mutex<Vec<Arc<ThreadShared>>>,
    manager: OnceLock<Thread>,
    /// The manager has something to do (set before its wake: no lost wake).
    work: AtomicBool,
}

/// One message from the app, copied in by a binder thread and taken by the manager.
struct Mailbox {
    buf: Vec<u8>,
    len: usize,
    full: bool,
    /// The manager's copy (swapped with `buf`, so the binder side never waits on file I/O).
    spare: Vec<u8>,
}

/// What the app sends (`lsa_set_parameter` keys; `docs/design.md`).
pub const KEY_PUT: u32 = 0x4C53_4101;
pub const KEY_DELETE: u32 = 0x4C53_4102;
pub const KEY_COMMIT: u32 = 0x4C53_4103;
/// The framework's own (system_server's SpatializerHelper, not the app):
/// a device type's mode as it knows the device (u32 `audio_devices_t`, i32
/// mode or -1 for none), and the stereo toggle (one byte, 0 or 1). They set
/// the control block at once: no mailbox, no file.
pub const KEY_DEVICE_MODE: u32 = 0x4C53_4110;
pub const KEY_STEREO: u32 = 0x4C53_4111;
/// `lsa_get_parameter`: the status text, and a kept file's bytes (value: its path).
pub const KEY_STATUS: u32 = 0x4C53_4180;
pub const KEY_GET: u32 = 0x4C53_4181;

static CTX: OnceLock<Ctx> = OnceLock::new();

pub fn get() -> Option<&'static Ctx> {
    CTX.get()
}

/// The context (the first call makes it and starts the manager): reads the
/// persisted settings and curve files, points the HRTF cache at `cache/`.
pub fn init(data_dir: PathBuf, default_sofa: String) -> &'static Ctx {
    init_with(data_dir, default_sofa, true)
}

/// `init`, with or without the manager thread (tests run `manage_once`
/// themselves, so every step is theirs).
pub fn init_with(data_dir: PathBuf, default_sofa: String, start_manager: bool) -> &'static Ctx {
    let mut fresh = false;
    let ctx = CTX.get_or_init(|| {
        fresh = true;
        let _ = std::fs::create_dir_all(data_dir.join("cache"));
        seed_cache(&default_sofa, &data_dir.join("cache"));
        lsa_core::cache::set_dir(Some(data_dir.join("cache")));
        let mut kept = BTreeMap::new();
        load_kept(&data_dir, Path::new(""), &mut kept);
        let text = kept.get("settings.ini").map(|b: &Arc<Vec<u8>>| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
        Ctx {
            control: Control::default(),
            default_sofa,
            settings: Mutex::new(Arc::new(text)),
            kept: Mutex::new(kept),
            mailbox: Mutex::new(Mailbox { buf: vec![0; CHUNK_MAX + 4096], len: 0, full: false, spare: vec![0; CHUNK_MAX + 4096] }),
            threads: Mutex::new(Vec::new()),
            manager: OnceLock::new(),
            work: AtomicBool::new(false),
            data_dir,
        }
    });
    if fresh && start_manager {
        if let Ok(h) = std::thread::Builder::new().name("lsa-manager".into()).spawn(move || manager(ctx)) {
            ctx.set_manager(h.thread().clone());
        }
        let _ = std::thread::Builder::new().name("lsa-warmup".into()).spawn(move || warm_up(ctx));
    }
    ctx
}

/// The tables the image ships for the default HRTF set (`cache/` beside the
/// SOFA file: written by `lsa-tables` during the ROM build), into the HRTF
/// cache when they are not there: the first start after an install or an
/// update reads them (3 MB) instead of building them (7 s of CPU on the big
/// cores, more on the little ones). Their names are the renderer's own
/// (`<path>-<sofa>-<build>...`, 16 hex digits each); the tables of the same
/// SOFA path under another key (an earlier build's) go, as they do when the
/// renderer writes one. Before the renderer is told its cache directory.
fn seed_cache(default_sofa: &str, cache: &Path) {
    let table = |n: &str| n.ends_with(".set") || n.ends_with(".sh") || n.ends_with(".bank");
    let Some(image) = Path::new(default_sofa).parent().map(|d| d.join("cache")) else { return };
    let Ok(rd) = std::fs::read_dir(&image) else { return };
    let names: Vec<String> = rd
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| table(n))
        .collect();
    for name in &names {
        let (src, dst) = (image.join(name), cache.join(name));
        let len = |p: &Path| std::fs::metadata(p).ok().map(|m| m.len());
        if len(&src).is_some() && len(&src) == len(&dst) {
            continue;
        }
        // Whole or not at all: a file cut short would be a miss and a rebuild.
        let tmp = cache.join(format!("{name}.seed"));
        if std::fs::copy(&src, &tmp).is_err() || std::fs::rename(&tmp, &dst).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    }
    let same_path = |a: &str, b: &str| a.len() > 17 && b.len() > 17 && a.as_bytes()[..17] == b.as_bytes()[..17];
    let Ok(rd) = std::fs::read_dir(cache) else { return };
    for e in rd.flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if table(&n) && !names.contains(&n) && names.iter().any(|s| same_path(s, &n)) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// At boot (its own thread, below the audio and binder threads): the
/// renderer's code and read-only data mapped (`engine::map_code`: the first
/// render to run a precompiled variant would otherwise fault its pages in on
/// a mixer thread. Measured on the phone, 2026-12-14: the executable ends up
/// resident whole whether or not this maps it, by the kernel's read-ahead
/// around each page a run touches, so what this costs is the read's time at
/// boot, and what it holds is the code's size), then the HRTF set the
/// settings name, into the memory and disk caches, so the first spatialized
/// track plays its final design at once rather than the stand-in. Its bank
/// at 48 kHz (the headphones' per-position filters under a head that turns:
/// 2.8 MB) is read when head tracking is turned on (`warm_bank`), here only
/// if it already is. (The SH filters, for Ambisonics on headphones, are read
/// when a track needs them.)
fn warm_up(ctx: &'static Ctx) {
    nice(10);
    lsa_core::engine::map_code();
    let _ = lsa_core::hrtf::set_with_source(&ctx.hrtf());
    if ctx.control.head_tracked() {
        ctx.warm_bank();
    }
}

impl Ctx {
    /// The HRTF set the settings name.
    fn hrtf(&self) -> String {
        let hrtf = lsa_core::config::Config::from_text("", &self.settings()).hrtf;
        if hrtf == crate::engine::LINUX_DEFAULT_SOFA { self.default_sofa.clone() } else { hrtf }
    }

    /// Head tracking was turned on: the set's bank at 48 kHz into the memory
    /// and disk caches, on a thread of its own, so the headphones' design
    /// that follows the head is not the stand-in while its tables are read.
    /// Without a head tracker nothing ever asks for it.
    pub fn warm_bank(&'static self) {
        let _ = std::thread::Builder::new().name("lsa-warmup".into()).spawn(move || {
            nice(10);
            let _ = lsa_core::hrtf::bank_with_source(&self.hrtf(), 48000);
        });
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// settings.ini and `eq/` under `dir` (recursively), into `kept`.
fn load_kept(root: &Path, rel: &Path, kept: &mut BTreeMap<String, Arc<Vec<u8>>>) {
    let Ok(rd) = std::fs::read_dir(root.join(rel)) else { return };
    for e in rd.flatten() {
        let r = rel.join(e.file_name());
        let name = r.to_string_lossy().into_owned();
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_dir() && (name == "eq" || name.starts_with("eq/")) {
            load_kept(root, &r, kept);
        } else if ft.is_file()
            && (name == "settings.ini" || name.starts_with("eq/"))
            && let Ok(b) = std::fs::read(root.join(&r))
            && b.len() <= KEPT_MAX
        {
            kept.insert(name, Arc::new(b));
        }
    }
}

/// A path the app may write: relative, under settings.ini, `eq/` or `sofa/`,
/// no `.` or `..` component.
fn valid_path(p: &str) -> bool {
    !p.is_empty()
        && !p.starts_with('/')
        && !p.contains('\0')
        && p.split('/').all(|c| !c.is_empty() && c != "." && c != "..")
        && (p == "settings.ini" || p.starts_with("eq/") || p.starts_with("sofa/"))
}

impl Ctx {
    pub fn settings(&self) -> Arc<String> {
        lock(&self.settings).clone()
    }

    pub fn settings_path(&self) -> PathBuf {
        self.data_dir.join("settings.ini")
    }

    pub fn set_manager(&self, t: Thread) {
        let _ = self.manager.set(t);
    }

    /// Wakes the manager (a futex wake when it sleeps: never blocks).
    pub fn wake(&self) {
        self.work.store(true, Ordering::Release);
        if let Some(t) = self.manager.get() {
            t.unpark();
        }
    }

    pub fn register(&self, t: &Arc<ThreadShared>) {
        lock(&self.threads).push(t.clone());
        self.wake();
    }

    /// A message from the framework (`KEY_DEVICE_MODE`, `KEY_STEREO`): into
    /// the control block at once. No allocation.
    fn framework(&self, key: u32, value: &[u8]) -> i32 {
        match (key, value) {
            (KEY_DEVICE_MODE, &[d0, d1, d2, d3, m0, m1, m2, m3]) => {
                let device = u32::from_le_bytes([d0, d1, d2, d3]);
                let mode = match i32::from_le_bytes([m0, m1, m2, m3]) {
                    -1 => None,
                    m @ (crate::control::MODE_BINAURAL | crate::control::MODE_TRANSAURAL) => Some(m),
                    _ => return E_INVALID,
                };
                self.control.set_framework_device_mode(device, mode);
                self.wake();
                OK
            }
            (KEY_STEREO, &[on @ (0 | 1)]) => {
                self.control.set_stereo(on != 0);
                OK
            }
            _ => E_INVALID,
        }
    }

    /// A message from the app (a binder thread): copied into the mailbox,
    /// written by the manager. No allocation. The framework's own keys set
    /// the control block instead.
    pub fn post(&self, key: u32, value: &[u8]) -> i32 {
        if matches!(key, KEY_DEVICE_MODE | KEY_STEREO) {
            return self.framework(key, value);
        }
        if !matches!(key, KEY_PUT | KEY_DELETE | KEY_COMMIT) {
            return E_INVALID;
        }
        let mut m = lock(&self.mailbox);
        if m.full {
            return E_BUSY;
        }
        if value.len() + 4 > m.buf.len() {
            return E_INVALID;
        }
        m.buf[..4].copy_from_slice(&key.to_le_bytes());
        m.buf[4..4 + value.len()].copy_from_slice(value);
        m.len = 4 + value.len();
        m.full = true;
        drop(m);
        self.wake();
        OK
    }

    /// The manager: the mailbox's message, if any, carried out.
    fn take_mail(&self) {
        let mut msg = {
            let mut m = lock(&self.mailbox);
            if !m.full {
                return;
            }
            let mut spare = std::mem::take(&mut m.spare);
            std::mem::swap(&mut spare, &mut m.buf);
            let len = m.len;
            m.full = false;
            (spare, len)
        };
        self.carry_out(&msg.0[..msg.1]);
        // The spare goes back (the manager allocated nothing; a binder thread may refill `buf` meanwhile).
        let mut m = lock(&self.mailbox);
        m.spare = std::mem::take(&mut msg.0);
    }

    /// One message: `put` (u64 total, u64 offset, u16 path length, path,
    /// data: written to `<path>.part` at offset, renamed to the path when
    /// complete), `delete` (the path), `commit` (the settings are read again
    /// and every engine rebuilds from them).
    fn carry_out(&self, msg: &[u8]) {
        if msg.len() < 4 {
            return;
        }
        let key = u32::from_le_bytes([msg[0], msg[1], msg[2], msg[3]]);
        let v = &msg[4..];
        match key {
            KEY_PUT => {
                if v.len() < 18 {
                    return;
                }
                let total = u64::from_le_bytes(v[0..8].try_into().unwrap_or_default());
                let offset = u64::from_le_bytes(v[8..16].try_into().unwrap_or_default());
                let pl = u16::from_le_bytes([v[16], v[17]]) as usize;
                let Some(path) = v.get(18..18 + pl).and_then(|b| std::str::from_utf8(b).ok()) else { return };
                let data = &v[18 + pl..];
                if !valid_path(path) || offset + data.len() as u64 > total {
                    return;
                }
                let _ = self.write_part(path, total, offset, data);
            }
            KEY_DELETE => {
                if let Ok(path) = std::str::from_utf8(v)
                    && valid_path(path)
                {
                    let _ = std::fs::remove_file(self.data_dir.join(path));
                    lock(&self.kept).remove(path);
                }
            }
            KEY_COMMIT => {
                let text = std::fs::read_to_string(self.settings_path()).unwrap_or_default();
                *lock(&self.settings) = Arc::new(text);
                self.control.bump();
            }
            _ => {}
        }
    }

    fn write_part(&self, path: &str, total: u64, offset: u64, data: &[u8]) -> std::io::Result<()> {
        use std::io::{Seek, SeekFrom, Write};
        let dst = self.data_dir.join(path);
        if let Some(dir) = dst.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let part = PathBuf::from(format!("{}.part", dst.display()));
        let mut f = std::fs::OpenOptions::new().create(true).write(true).truncate(offset == 0).open(&part)?;
        f.seek(SeekFrom::Start(offset))?;
        f.write_all(data)?;
        if offset + data.len() as u64 == total {
            f.sync_all()?;
            drop(f);
            std::fs::rename(&part, &dst)?;
            if path == "settings.ini" || path.starts_with("eq/") {
                if let Ok(b) = std::fs::read(&dst)
                    && b.len() <= KEPT_MAX
                {
                    lock(&self.kept).insert(path.to_string(), Arc::new(b));
                }
            }
        }
        Ok(())
    }

    /// A kept file's bytes into `out` (a binder thread: no allocation).
    /// Returns its length (more than `out.len()`: cut), or None.
    pub fn get_file(&self, path: &str, out: &mut [u8]) -> Option<usize> {
        let k = lock(&self.kept);
        let b = k.get(path)?;
        let n = b.len().min(out.len());
        out[..n].copy_from_slice(&b[..n]);
        Some(b.len())
    }

    /// One pass of the manager's work (also run by tests, which then have
    /// no wait).
    pub fn manage_once(&self) {
        self.take_mail();
        let epoch = self.control.generation();
        let threads: Vec<Arc<ThreadShared>> = lock(&self.threads).clone();
        for t in &threads {
            if t.dead.load(Ordering::Acquire) {
                t.release_all();
            } else {
                t.manage(epoch);
            }
        }
        drop(threads);
        // A dead thread leaves the list once everything it held is freed:
        // its last reference drops here, on the manager.
        let gone: Vec<Arc<ThreadShared>> = {
            let mut v = lock(&self.threads);
            let (dead, live): (Vec<_>, Vec<_>) = v.drain(..).partition(|t| t.dead.load(Ordering::Acquire) && t.settled());
            *v = live;
            dead
        };
        drop(gone);
    }
}

fn manager(ctx: &'static Ctx) {
    // Below the audio threads and the binder threads: designs and files can wait.
    nice(10);
    loop {
        if !ctx.work.swap(false, Ordering::AcqRel) {
            std::thread::park_timeout(Duration::from_millis(500));
            ctx.work.store(false, Ordering::Release);
        }
        ctx.manage_once();
    }
}

#[cfg(any(target_os = "android", target_os = "linux"))]
fn nice(n: i32) {
    unsafe extern "C" {
        fn setpriority(which: i32, who: u32, prio: i32) -> i32;
    }
    // PRIO_PROCESS with who 0: the calling thread (a Linux task).
    unsafe { setpriority(0, 0, n) };
}

#[cfg(not(any(target_os = "android", target_os = "linux")))]
fn nice(_: i32) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_images_tables_are_taken_once_and_replace_an_earlier_builds() {
        let root = std::env::temp_dir().join(format!("lsa-seed-{}", std::process::id()));
        let (image, cache) = (root.join("etc/cache"), root.join("data/cache"));
        std::fs::create_dir_all(&image).unwrap();
        std::fs::create_dir_all(&cache).unwrap();
        let sofa = root.join("etc/default.sofa");
        let sofa = sofa.to_str().unwrap();
        let path = "aaaaaaaaaaaaaaaa"; // the hash of the SOFA file's path
        let new_set = format!("{path}-bbbbbbbbbbbbbbbb-cccccccccccccccc.set");
        let new_sh = format!("{path}-bbbbbbbbbbbbbbbb-cccccccccccccccc-48000.sh");
        let new_bank = format!("{path}-bbbbbbbbbbbbbbbb-cccccccccccccccc-48000.bank");
        std::fs::write(image.join(&new_set), b"set of this build").unwrap();
        std::fs::write(image.join(&new_sh), b"sh of this build").unwrap();
        std::fs::write(image.join(&new_bank), b"bank of this build").unwrap();
        std::fs::write(image.join("README"), b"not a table").unwrap();
        // In the cache: an earlier build's tables of the same path, another path's, a GraphicEQ's.
        let old_set = format!("{path}-bbbbbbbbbbbbbbbb-dddddddddddddddd.set");
        let old_sh = format!("{path}-bbbbbbbbbbbbbbbb-dddddddddddddddd-44100.sh");
        let old_bank = format!("{path}-bbbbbbbbbbbbbbbb-dddddddddddddddd-48000.bank");
        let other = "eeeeeeeeeeeeeeee-bbbbbbbbbbbbbbbb-dddddddddddddddd.set";
        let geq = format!("{path}-0000000000000000-dddddddddddddddd-48000.geq");
        for n in [old_set.as_str(), &old_sh, &old_bank, other, &geq] {
            std::fs::write(cache.join(n), b"there before").unwrap();
        }
        let have = |n: &str| cache.join(n).exists();
        let read = |n: &str| std::fs::read(cache.join(n)).unwrap();

        seed_cache(sofa, &cache);
        assert!(have(&new_set) && have(&new_sh) && have(&new_bank) && !have("README"));
        assert_eq!(read(&new_set), b"set of this build");
        assert_eq!(read(&new_sh), b"sh of this build");
        assert_eq!(read(&new_bank), b"bank of this build");
        assert!(!have(&old_set) && !have(&old_sh) && !have(&old_bank), "an earlier build's tables of this path go");
        assert!(have(other) && have(&geq), "another path's tables and other files stay");

        // Taken once: a table of the same length in the cache is left alone.
        std::fs::write(cache.join(&new_set), b"SET OF THIS BUILD").unwrap();
        seed_cache(sofa, &cache);
        assert_eq!(read(&new_set), b"SET OF THIS BUILD");
        // One cut short is replaced.
        std::fs::write(cache.join(&new_sh), b"sh").unwrap();
        seed_cache(sofa, &cache);
        assert_eq!(read(&new_sh), b"sh of this build");
        assert_eq!(std::fs::read_dir(&cache).unwrap().count(), 5, "no temporary file is left");

        // An image without tables: the cache stays as it is.
        seed_cache(root.join("nowhere/default.sofa").to_str().unwrap(), &cache);
        assert!(have(&new_set) && have(&new_sh) && have(other) && have(&geq));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn paths_the_app_may_write() {
        for ok in ["settings.ini", "eq/speaker/graphic/FL.txt", "sofa/kemar.sofa", "eq/bt_a2dp:00:11/parametric/all.txt"] {
            assert!(valid_path(ok), "{ok}");
        }
        for bad in ["", "/etc/x", "../x", "eq/../../x", "eq//x", "cache/x", "settings.ini/x", "sofa/./x", "eq/a\0b"] {
            assert!(!valid_path(bad), "{bad:?}");
        }
    }
}
