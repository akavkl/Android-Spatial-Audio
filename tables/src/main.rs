//! The HRTF tables of a SOFA file, written on the build host as the renderer
//! on the phone keeps them in its disk cache (lsa-core's `cache`): the
//! analysed set and, per rate, the minimum-phase bank (the headphones'
//! per-position filters under a head that turns) and the headphone SH
//! filters (Ambisonics on headphones). The ROM build runs it
//! for the default HRTF set and ships the files in the image
//! (`/system/etc/lsa/cache`), where lsa-af finds them at its first start
//! (`ctx::seed_cache`): no boot builds them (7 s of CPU on the phone's big
//! cores, 15 s and more on the little ones).
//!
//! usage: lsa-tables --sofa FILE --as PATH --out DIR [--rate R]...
//!
//! `--sofa`: the SOFA file on this machine. `--as`: its path on the phone, as
//! the renderer is given it there (`lsa_global_init`'s default SOFA): the
//! cache key holds that path's hash, the file's and the renderer's build hash
//! (lsa-core's sources: the same on the host and for the phone). `--rate`:
//! a rate to write the bank and the SH filters for (default: 48000).
//! Tables already in DIR under the same key are left as they are.

use std::path::PathBuf;
use std::process::exit;

use lsa_core::cache::{self, Key};
use lsa_core::hash::xxh64;
use lsa_core::hrtf;

fn fail(msg: &str) -> ! {
    eprintln!("lsa-tables: {msg}");
    exit(1)
}

fn main() {
    let (mut sofa, mut as_path, mut out, mut rates) = (None, None, None, Vec::new());
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = || args.next().unwrap_or_else(|| fail(&format!("{a} needs a value")));
        match a.as_str() {
            "--sofa" => sofa = Some(value()),
            "--as" => as_path = Some(value()),
            "--out" => out = Some(PathBuf::from(value())),
            "--rate" => rates.push(value().parse::<u32>().unwrap_or_else(|_| fail("--rate needs a number"))),
            _ => fail("usage: lsa-tables --sofa FILE --as PATH --out DIR [--rate R]..."),
        }
    }
    let (Some(sofa), Some(as_path), Some(out)) = (sofa, as_path, out) else {
        fail("usage: lsa-tables --sofa FILE --as PATH --out DIR [--rate R]...")
    };
    if rates.is_empty() {
        rates.push(48000);
    }
    // No disk cache of this process's own: the tables are built here and
    // written under the phone's key, nowhere else.
    cache::set_dir(None);
    let bytes = std::fs::read(&sofa).unwrap_or_else(|e| fail(&format!("{sofa}: {e}")));
    let key = Key { path: xxh64(as_path.as_bytes()), sofa: xxh64(&bytes), build: cache::build_hash() };
    std::fs::create_dir_all(&out).unwrap_or_else(|e| fail(&format!("{}: {e}", out.display())));

    let mut written = 0;
    if cache::load_set(&out, &key).is_none() {
        let (set, _) = hrtf::set_with_source(&sofa).unwrap_or_else(|e| fail(&format!("{sofa}: {e}")));
        cache::save_set(&out, &key, &set).unwrap_or_else(|e| fail(&format!("{}: {e}", out.display())));
        written += 1;
    }
    for &rate in &rates {
        if !cache::has_bank(&out, &key, rate) {
            let (bank, _) = hrtf::bank_with_source(&sofa, rate).unwrap_or_else(|e| fail(&format!("{sofa} at {rate} Hz: {e}")));
            cache::save_bank(&out, &key, &bank).unwrap_or_else(|e| fail(&format!("{}: {e}", out.display())));
            written += 1;
        }
        if !cache::has_sh(&out, &key, rate) {
            let (sh, _) = hrtf::headphone_sh_with_source(&sofa, rate).unwrap_or_else(|e| fail(&format!("{sofa} at {rate} Hz: {e}")));
            cache::save_sh(&out, &key, rate, &sh).unwrap_or_else(|e| fail(&format!("{}: {e}", out.display())));
            written += 1;
        }
    }
    println!(
        "{}: {written} written, {} already there (key {:016x}-{:016x}-{:016x} for {as_path})",
        out.display(),
        1 + 2 * rates.len() - written,
        key.path,
        key.sofa,
        key.build
    );
}
