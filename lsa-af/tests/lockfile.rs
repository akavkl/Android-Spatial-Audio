//! lsa-core has its own Cargo.lock (a package of its own, used where it
//! lives): this workspace's lock must pin every crate core depends on at the
//! version, source and checksum core's lock does, so the renderer built here
//! is the one core's tests (and Linux's bit-identity checks) ran.

use std::collections::BTreeMap;

/// `[[package]]` entries: name -> (version, source, checksum).
fn packages(text: &str) -> BTreeMap<String, (String, String, String)> {
    let mut out = BTreeMap::new();
    for block in text.split("[[package]]").skip(1) {
        let field = |key: &str| {
            block
                .lines()
                .find_map(|l| l.strip_prefix(key).and_then(|r| r.trim_start().strip_prefix('=')).map(|v| v.trim().trim_matches('"').to_string()))
                .unwrap_or_default()
        };
        out.insert(field("name"), (field("version"), field("source"), field("checksum")));
    }
    out
}

#[test]
fn this_workspace_locks_cores_dependencies_as_core_does() {
    let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let core = packages(&std::fs::read_to_string("/mnt/User_data/Linux-Spatial-Audio/core/Cargo.lock").unwrap());
    let ours = packages(&std::fs::read_to_string(here.join("../Cargo.lock")).unwrap());
    assert!(core.contains_key("rustfft") && core.contains_key("realfft"), "core's lock lists its FFTs");
    for (name, want) in &core {
        if name == "lsa-core" {
            continue;
        }
        assert_eq!(ours.get(name), Some(want), "{name}: this lock differs from core's");
    }
    assert_eq!(ours["lsa-core"].0, core["lsa-core"].0, "lsa-core's version");
}
