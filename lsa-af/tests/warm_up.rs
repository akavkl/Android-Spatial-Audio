//! At init (with the manager, as in audioserver) the HRTF set the settings
//! name is built into the caches, so the first spatialized track plays its
//! final design at once. Its bank at 48 kHz (what the headphones' filters are
//! made of as the head turns) is built when head tracking is turned on, and
//! not before: without a head tracker it is never in memory.

use std::time::{Duration, Instant};

#[test]
fn init_warms_the_hrtf_caches() {
    // As tests/common: `LSA_TEST_SOFA` on the phone.
    let sofa = std::env::var("LSA_TEST_SOFA").unwrap_or_else(|_| "/usr/share/libmysofa/default.sofa".into());
    let dir = std::env::temp_dir().join(format!("lsa-af-warm-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    lsa_af::ctx::init(dir, sofa.clone());
    let t0 = Instant::now();
    // (Neither waits for the warm-up thread: while it holds a cache, that one is "not there".
    // With tables beside the SOFA file, as an image ships them, both are read, not built.)
    while lsa_core::hrtf::set_if_cached(&sofa).is_none() {
        assert!(t0.elapsed() < Duration::from_secs(600), "the set was not built");
        std::thread::sleep(Duration::from_millis(50));
    }
    // Nothing builds the bank while head tracking is off. (Asking for it reads it where its
    // tables lie beside the SOFA file, as an image ships them and as the phone's test folder
    // has them: there the question itself would put it in memory.)
    let shipped = std::path::Path::new(&sofa).parent().is_some_and(|d| d.join("cache").is_dir());
    if !shipped {
        std::thread::sleep(Duration::from_millis(300));
        assert!(lsa_core::hrtf::bank_if_cached(&sofa, 48000).is_none(), "the bank was built with head tracking off");
    }
    lsa_af::lsa_set_head_tracking_mode(lsa_af::control::HT_RELATIVE_WORLD);
    while lsa_core::hrtf::bank_if_cached(&sofa, 48000).is_none() {
        assert!(t0.elapsed() < Duration::from_secs(600), "the bank was not built once head tracking was on");
        std::thread::sleep(Duration::from_millis(50));
    }
}
