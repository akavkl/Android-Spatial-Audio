//! At init (with the manager, as in audioserver) the HRTF set the settings
//! name and its bank at 48 kHz (what the headphones' filters are made of as
//! the head turns) are built into the caches, so the first headphone engine
//! plays its final design at once.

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
    while lsa_core::hrtf::set_if_cached(&sofa).is_none() || lsa_core::hrtf::bank_if_cached(&sofa, 48000).is_none() {
        assert!(t0.elapsed() < Duration::from_secs(600), "the set and the bank were not built");
        std::thread::sleep(Duration::from_millis(50));
    }
}
