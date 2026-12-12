# Hand-off: LSA as Android's mixer (state at 2026-12-12, after the efficiency work)

Read first:
- the approved plan: `/home/aka_vkl/.claude/plans/plan-option-1-use-zany-pumpkin-of-41e5f1c7-855e-4b30-ba60-a333009658c8.md`
  (phases A core split, B engine, C GrapheneOS addons, D OpenJOC; the user's decisions, the
  allocation-free audit, verification V-A to V-D);
- this project's `docs/design.md`: what was built, the C ABI, test and phone results;
- the user's rules: `~/.claude/CLAUDE.md`. In short:
  - do exactly what was asked;
  - ask in one line before anything extra (fetches, builds, installs, flashes, reboots);
  - never clone or copy anything under `/mnt/User_data` without asking;
  - feedback goes to `/feedback` only, in the third person.

## Where things stand

| Phase | State |
|---|---|
| A: `lsa-core` in `/mnt/User_data/Linux-Spatial-Audio` | Done and verified. Committed there on `main` (`19e1be8`, 2026-12-12, not pushed). |
| B: `lsa-af` engine in this project | Built, tested on the host and on the phone. |
| Efficiency for one Cortex-A55 core at 192 kHz (the user, 2026-12-12, before phase C) | Done: every scenario fits one A55 core at 192 kHz. In the same commit. |
| C: GrapheneOS addons in `/mnt/User_data/Graphene_Custom` | Not started: waiting on the user's answers below. |
| D: OpenJOC scene mode | Not started. |

### Repositories (the user, 2026-12-12)

- The renderer is one crate, `lsa-core`, in the Linux repository
  (`/mnt/User_data/Linux-Spatial-Audio`, `core/`): both hosts build it from there. Nothing of
  it is copied here.
- This project is its own git repository: the AudioFlinger engine (`lsa-af`), the bench, the
  documents and libmysofa's source for phone builds. It reaches the core by path
  (`lsa-af/Cargo.toml`, `bench/Cargo.toml`, `pixi.toml`'s `LSA_REPO`).
- `lsa-af` uses the core's internal interfaces: a change on both sides is two commits. Each
  commit here names the core commit it was verified against, in its message. The first one:
  `19e1be879fc92a95161c805dd942bfcc145a4bec7134d93ec235f78b81adaf96`.
- Not in git: `third_party/libmysofa-1.3.5.tar.gz` (199 MB; `.gitignore`), `target/`, `.pixi/`.
- Conventions as the Linux repository's (the user, 2026-12-12): SHA-256 object format, branch
  `main`, the same author (this repository's local `user.name` / `user.email`), no co-author
  trailer. Commits and pushes only when the user asks.

### Phase A (Linux repo: committed on `main`, `19e1be8`)

- `core/` (package `lsa-core` 3.0.7) holds everything but the PipeWire, WirePlumber and LADSPA
  glue. The plugin (`matrix-plugin/`) keeps `lib.rs`, `ffi.rs` and `wp_state.rs` (the state file,
  settings.ini paths, status file). `control/` still compiles `core/src/{positions,config,eq}.rs`
  and `virt.rs` through `#[path]` / `include_str!`.
- The Android additions (none used by the plugin):
  - `cache::set_dir`, `State::reset`, `Objects::with_count`;
  - `Instance::{with_objects, restart, set_scene_add}`;
  - `config::DeviceFacts` and `Config::from_facts`;
  - `rotation.rs`;
  - the `out-rows-12` feature (approved variant cap);
  - aarch64: FMA cfg, FPCR.FZ in `DenormalGuard`, `map_code` with the runtime page size, no
    libmysofa link attribute on Android.
- Verified (final run, after every change):
  - both kernels bit-identical to the pre-split v3.0.7 build, exports and NEEDED unchanged;
  - core's tests with `out-rows-12` pass (180);
  - every step of the repo's CLAUDE.md gate exits 0.
- Docs updated:
  - repo `CLAUDE.md` (the "Core crate" status bullet);
  - `docs/superpowers/specs/2026-12-12-core-crate-design.md`;
  - `docs/superpowers/plans/2026-12-12-core-crate.md` (its checklist shows what is done and open).
- Open (spec A2/A4, not built):
  - the features `mysofa`, `objects` and `scene` (phase D's OpenJOC build needs `objects`);
  - the History ring length chosen by the host;
  - the bed source mask.

### Phase B (this project)

- Layout:
  - `lsa-af/src/`: `lib.rs` (C ABI), `ctx.rs` (context, manager thread, mailbox, boot warm-up),
    `thread.rs` (per mixer thread), `engine.rs`, `control.rs`, `pose.rs`, `layout.rs`,
    `devices.rs`, `audit.rs` (`rt-audit` feature);
  - `lsa-af/include/lsa_af.h`;
  - `lsa-af/tests/`: `no_alloc`, `render`, `warm_up`, `lockfile` (host only);
  - `bench/` (`lsa-bench`);
  - `third_party/libmysofa-1.3.5/` (the release tarball, SHA-256 in
    `third_party/libmysofa-1.3.5.sha256`, test data left out).
- Toolchain: `pixi.toml` here (rust 1.98.1, rust-std aarch64-linux-android, cmake, ninja, NDK r29
  where it lives). The Linux repo's checks were also run with
  `pixi run --manifest-path /mnt/User_data/Android_spatial_audio/pixi.toml ...`.
- Host:
  - `pixi run cargo test --offline -p lsa-af --lib --test no_alloc --test lockfile`;
  - `pixi run cargo test --offline --release -p lsa-af --test render -- --test-threads=1`;
  - `--test warm_up`.
- Phone (Pixel 7 Pro, serial 31041FDH3002NM): commands in `docs/design.md`, "On the phone".
  - Pushed to `/data/local/tmp/lsa`: the test executables and `lsa-bench` (the builds after the
    efficiency work), `core-tests` (lsa-core's own tests, cross-built), `default.sofa` (MIT
    KEMAR), `bench-data/`.
  - All 18 tests pass there (7 unit, `no_alloc`, 9 `render`, `warm_up`). The allocation test
    counts zero allocator calls.
  - Zero page faults inside render.
  - Timing per CPU type and rate in `docs/design.md`.
- Bugs found and fixed in this phase:
  - the spatial/plain crossfade weight bounced between 1.0 and 0.5;
  - `set_device_mode` never stored a new device's mode;
  - lsa-af did not pre-map its code before audio (now `map_code` on the warm-up thread).
- Departures from the plan (recorded in `docs/design.md`):
  - the bed's objects stay at the speakers' directions and the scene is turned in the core
    (the user's decision, 2026-12-12; the plan's B4 re-committed the objects per pose);
  - one lsa-core worker per instance, as on Linux, instead of one per audioserver;
  - the ACN addend plays 23 samples (48 kHz) ahead of the bed objects;
  - the C ABI grew: the initial device at create, an output stride, device addresses,
    `lsa_set_stereo`, `lsa_get_parameter`, file messages.
- Timing: `docs/design.md`, "On the phone" (after the efficiency work below; the phase B build
  missed the plan's acceptance on headphones at 96 and 192 kHz).

### Efficiency (the user: "make the core function efficient enough so that it even runs on single core of A55 at 192 kHz. Ensure data oriented designing")

- What was found and built: `docs/design.md`, "Efficiency". In short: the A55 loads 8 bytes a
  cycle and stalls on every missed line, so the work went into one block per mixer cycle,
  samples kept in registers, gains loaded four at a time, and fewer passes over the data.
- The user's decisions during it (2026-12-12, asked with the measurements):
  - "Rotate the scene": the bed's objects are placed once and lsa-core turns the summed scene
    per pose (`Instance::scene_turn_mut`), in place of the plan's B4 (objects re-committed at
    R·d with a 10 ms glide);
  - "Hand-written, aarch64 only": the engine's forward transform is `lsa-core`'s `fft.rs`
    there; rustfft and realfft stay for the inverse, the filters' spectra and every other
    target (the Linux repo's rule named those crates for FFTs).
- Changed:
  - `lsa-core` (Linux repo, commit `19e1be8`): `config.rs` (`fixed_quantum`), `engine.rs`
    (`Fir::new_for`, `call_block`, `whole_calls`, the aarch64 `cmac`, the own transform),
    `fft.rs` (new), `design.rs`, `objects.rs` (`settled`, `eval_scaled`, the `neon` tile
    kernel, `encode_plus`, `encode_turned`, `busy`), `render.rs` (`scene_turn_mut`),
    `rotation.rs` (`Turn`, `rotate_scene_at`, the factor table), `lib.rs`;
  - `lsa-af`: `pose.rs` (the rotation moved to the core), `thread.rs` (`spread`, no bus
    clearing, `fixed_quantum`, objects placed once and the scene's turn set per pose),
    `.cargo/config.toml` (`-C target-cpu=cortex-a55`), `tests/render.rs` (sources sharing a
    bus), `bench` (`--still`, `--turned`, the mean).
- One A55 core, 4 ms cycles, p50 / p99 of the cycle (before in brackets, p50):
  - 192 kHz: headphones 7.1.4 62.8 / 66.8 % (121 %), 26 positions + order 7 73.7 / 78.2 % (230 %);
  - 96 kHz: 32.7 / 41.8 % and 38.8 / 48.9 %; 48 kHz: 17.2 / 22.2 % and 19.7 / 24.8 % (48 kHz p99
    before: 33.7 % and 66.1 %);
  - the A78 at 192 kHz: p99 18.0 % and 20.5 % (30.2 % and 60.2 %): the plan's acceptance holds
    everywhere now.
- Verified: lsa-af's host tests; all 18 on the phone (7 unit, `no_alloc`, 9 `render`, `warm_up`);
  lsa-core's `fft::`, `engine::`, `objects::`, `rotation::`, `kernel::`, `fused::`, `render::`
  tests cross-built and run on the phone (83 pass); on the final tree the Linux plugin
  bit-identical to the v3.0.7 baseline (both kernels, 9 runs x 108 calls), the exports the
  same, and every step of the Linux gate exit 0 (core's tests 192 passed), run again after
  the turn at rest was folded in.
- The two gains left after that (the user, 2026-12-12: "Build the two remaining gains too"):
  - a turn at rest folded into the bed's gains (`Objects::encode_turned`, `Turn::still` /
    `apply`): built. With the head turned and at rest, 7.1.4 costs what it costs facing the
    stage (53 % of the cycle on an A55 at 192 kHz; the rotation was 6 %). With Ambisonics
    playing the scene is still rotated;
  - coefficient loads in a fixed order by hand in the tile kernel and the rotation: built in
    scratch (`kbench/src/steps.rs`, inline assembly), measured on the phone, not kept: it
    gains nothing over the compiler's order (`docs/design.md`, "Efficiency", "Tried and not
    kept").

## Questions waiting for the user (asked, not answered)

1. (Answered, 2026-12-12: committed on `main` as `19e1be8`, the repo's author, no trailer; not
   pushed. That clone has no repo-local `user.name` / `user.email`: the author was given on
   the command line.)
2. Phase C patch authoring. The ROM build tracks each patched project's commits
   (`reset_rom_projects` / `apply_rom_patches` in `scripts/build.sh`) and refuses commits on top
   of them. The two options:
   - commit on a temporary branch in the tree's own repos, `git format-patch --zero-commit`, then
     restore each repo's original HEAD;
   - a worktree copy, which needs the user's OK under their rules.
3. The app and the adb `content call` commands: reuse Linux's `spatial-audio` command logic, or
   reimplement it in the app? Reuse means splitting `control/`'s settings editing and command
   parsing away from its PipeWire and inotify dependencies.
4. Make lsa-core's input history (32768 samples per input channel: 4.6 MB per Master, 8.4 MB per
   scene instance) shorter on Android? It also lowers the longest latency and distance delays
   allowed there.
5. (Answered by the efficiency work above: profiled on the phone and fixed in part.)

## Next steps (after the answers)

- Phase C, house style (patches in `scripts/patches/rom/<feature>/<repo>/`, an `addons.conf`
  block, the `ADDONS` entry, tests in `scripts/tests/<addon>/`):
  - C1 `ENABLE_LSA_MIXER`: `stage_lsa` modelled on `stage_openjoc` (`cargo rustc --locked`
    staticlib into the tree's `out/`); libmysofa via `link_codec_project`; AudioFlinger,
    AudioMixer, resampler, policy, Spatializer and sepolicy patches; the LSA app.
  - C2 all routes, C3 stereo toggle, C4 mixer RT hardening.
  - Then the plan's V-C in audioserver: bind-mounted audioserver, `dumpsys`, the uprobe audit.
- ROM compile checks run only when the user asks; the user signs and flashes.
- Phase D after C1.

## Scratch material (may be gone: the scratchpad is session-specific and can be cleared)

`/mnt/User_data/.claude-tmp/claude-1000/s/746941012929/scratchpad/` (the efficiency session):
- `pbuild.sh <name> <rustflags>` (builds `lsa-bench` for the phone into `t-<name>` and pushes it
  as `lsa-bench-<name>`), `prun.sh <name> <cpu mask> <rate> <cycles> <scenario...>` (masks: 1 an
  A55, 10 an A78, 40 an X1; it first runs unpinned so tables a source change invalidated exist);
- `kbench/`: scratch kernels and calibrations for the A55 (`calib2`, `calib3`: what each
  instruction and the mixing step cost; `k2`, `k3`, `k4`, `k5`: the mixing, partition-sum and
  transform prototypes; `steps.rs` with `k6`: the hand-ordered mixing steps that were not kept);
- `verify.sh`: both plugin kernels built, bit-identity against the baseline below, then the
  Linux gate (logs: `verify.log`, `gate/`, `bitid/`).
- Profiling on the phone: `taskset 1 simpleperf record -e cpu-clock -f 4000 ./lsa-bench-<name> ...`,
  `simpleperf report --sort symbol` (and `symbol,vaddr_in_file` for addresses);
  `simpleperf stat -e cpu-cycles,instructions,L1-dcache-load-misses,raw-stall-backend`.

`/mnt/User_data/.claude-tmp/claude-1000/s/000298733220/scratchpad/`:
- `split/`: the bit-identity driver (`bitid.py`, `run_bitid.sh`, `compare.py`), `gate.sh` (the
  Linux gate; `S=<build dir>` picks the `.so` files), the Task 2 edit scripts,
  `final_verify.sh`;
- `lsa-baseline/{native,intr}/release/libmaster_ambisonics.so`: the pre-split v3.0.7 baseline
  (sha256 71b4ff09…, 3cdfc21e…). If it is gone, rebuilding it means building git HEAD of the
  Linux repo outside its working tree: ask the user first (a checkout counts as a copy);
- `bitid/base-*` (baseline hashes), `gate1`–`gate3` logs, `mysofa-android/src/libmysofa.a` (the
  phone build of libmysofa: rebuild with the cmake lines in `docs/design.md`), `bench-data/`.

## Gotchas met

- zsh: `path` is tied to `PATH`. A shell loop variable named `path` empties the command search.
- Edition 2024: `gen` is a reserved keyword.
- Don't edit `core/` while a Linux gate runs: the plugin and core steps compile it, and
  `control/` compiles four core files directly.
- The lsa-af tests share one process-wide context per test binary. `render.rs` serializes its
  tests; the other tests have their own binaries.
- `vec![0.0; n]` comes from calloc's untouched zero pages. Prefault (write non-zero) anything a
  real-time loop or a fault count touches.
- A fresh lsa-core instance may crossfade into its first design during its first 20 ms. Parity
  references are run on silence, then `restart()`, before comparing.
- Phone test builds need
  `CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="-C target-cpu=cortex-a55 -C link-arg=-L<libmysofa build>/src -C link-arg=-lmysofa -C link-arg=-lz -C link-arg=-lm"`
  (the variable replaces `.cargo/config.toml`'s flags). The staticlib for the ROM needs only
  `-C target-cpu=cortex-a55` (Soong links libmysofa).
- The A55's clock follows the load: a benchmark shorter than about 0.3 s runs at a low clock.
  Warm up first and read `scaling_cur_freq`.
- The parity tests in `tests/render.rs` compare lsa-af with lsa-core on the same CPU: they do
  not check an aarch64 kernel against the portable code. lsa-core's own tests do, run on the
  phone (`cargo test --release --no-run --lib --features out-rows-12 --target aarch64-linux-android`
  in the Linux repo's `core/`, with the flags above, then push and run the executable).
- The bench is an ordinary-priority process: when the phone is busy (its screen on, memory
  short: `uptime`'s load above 2, swap full in `top`), p99 and the maximum are several times
  the median on the A55 and A78. Measure with the phone idle, and read the median and the mean.
- zsh does not split `$var` into words (`set -- $cfg` gives one argument): loops over pairs
  go through `bash -c`.
