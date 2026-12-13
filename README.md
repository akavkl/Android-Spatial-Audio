# Android Spatial Audio

[Linux Spatial Audio](https://github.com/akavkl/Linux-Spatial-Audio)'s renderer as Android's mixer. The renderer runs inside `audioserver` and takes over AudioFlinger's channel mixing on its mixer threads, so every mixed output is rendered for the device it plays into: headphones, speakers or pass-through, at the output's own rate.

This repository holds the engine that sits between AudioFlinger and the renderer (`lsa-af`), its tests and a bench. The renderer itself (`lsa-core`) lives in the Linux repository and is used from there.

**Status: the engine is built and tested, on a Linux host and on a phone over adb. It is not in a ROM yet.** The AudioFlinger patches, the settings app and the ROM packaging are not written, so nothing here changes a phone's sound today.

What the engine does:

- **Inputs**: tracks with up to Android's 26 channel positions, Ambisonics tracks (ACN/SN3D, rendered up to order 7), and mono or stereo. Each track is mixed at its own channel layout; no downmix happens before the renderer.
- **Headphones**: binaural through an HRTF set in a SOFA file. Each bed position has its own pair of filters, as in Linux Spatial Audio's headphones mode; Ambisonics go through a 7th-order scene with one set of filters. LFE goes to both ears.
- **Speakers**: Linux Spatial Audio's speakers mode (directions the speakers can't cover become virtual speakers with crosstalk cancellation; distances, levels, bass management and per-speaker EQ).
- **Pass-through**: tracks that are not spatialized play 1:1 on the channels the device has; the rest are panned. A stereo track on a stereo device, or a mono track alone, is added to the output without running the renderer at all.
- **Head tracking**: head poses from Android's head tracker move the bed's filters and turn the Ambisonics scene, within one mixer cycle (the bed's new filters are spread over 20 ms when the cycle is shorter).
- **Settings**: Linux Spatial Audio's `settings.ini` format, with a section per device, EQ curve files and imported SOFA files.
- **Real-time safe**: the mixer thread never allocates, frees, locks, logs or does I/O, and takes no page faults. Designs are built on worker threads and swapped in by pointer.

## How it relates to Linux Spatial Audio

There is one renderer. `lsa-core` (HRTF and SOFA handling, the designs, the convolution engine, the object encoder, the scene rotation) is a crate in the Linux repository's `core/`, and both the Linux plugin and this engine build it from there. Nothing of it is copied here.

- `lsa-af/Cargo.toml` and `bench/Cargo.toml` name the crate by absolute path (`/mnt/User_data/Linux-Spatial-Audio/core`), and `pixi.toml` sets `LSA_REPO`. Change those three to where your checkout is.
- `lsa-af` uses the renderer's internal interfaces, so the two repositories move together. Each commit here names the Linux commit it was verified against; the first one is `19e1be8`.

## Requirements

- A checkout of Linux Spatial Audio (see above).
- [pixi](https://pixi.sh). `pixi.toml` provides Rust 1.98 with the `aarch64-linux-android` target, cmake, ninja and Python.
- For the host tests: libmysofa installed on the system, with its default HRTF set at `/usr/share/libmysofa/default.sofa` (or another SOFA file in `LSA_TEST_SOFA`).
- For the phone: Android NDK r29 and `adb`. The NDK's path is set in `pixi.toml` (`ANDROID_NDK_HOME` and the linker); change it to yours. An arm64 phone that allows `adb shell` to run executables from `/data/local/tmp`.

The phone build targets the Cortex-A55 (`-C target-cpu=cortex-a55` in `.cargo/config.toml`), the slowest core of the phone it was developed on; Cortex-A78 and X1 cores run the same code.

## Build and test on the host

```sh
pixi run cargo test -p lsa-af --lib --test no_alloc --test lockfile
pixi run cargo test --release -p lsa-af --test render -- --test-threads=1
pixi run cargo test --release -p lsa-af --test warm_up
```

- `no_alloc`: a counting allocator around 900 mix cycles with design swaps, device changes, poses, standby and the control calls: zero allocator calls.
- `render`: pass-through is exact; a spatialized bed renders value for value what Linux Spatial Audio's own sinks render; the headphones' LFE path; a turned head; every rate from 16 to 192 kHz with every layout.
- `warm_up`: the HRTF set and the 48 kHz headphone filters are built into the caches before the first headphones play.
- `lockfile`: this workspace locks the renderer's dependencies at the versions the renderer does.

The `render` tests share one process-wide context and take turns, hence `--test-threads=1`.

## On a phone, over adb

Build libmysofa for the phone once, then the test executables and the bench, push them with a SOFA file, and run them there:

```sh
cmake -S third_party/libmysofa-1.3.5 -B <build> -G Ninja \
  -DCMAKE_TOOLCHAIN_FILE=$ANDROID_NDK_HOME/build/cmake/android.toolchain.cmake \
  -DANDROID_ABI=arm64-v8a -DANDROID_PLATFORM=android-33 \
  -DBUILD_TESTS=OFF -DBUILD_SHARED_LIBS=OFF -DCMAKE_BUILD_TYPE=Release
cmake --build <build> --target mysofa-static

export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="-C target-cpu=cortex-a55 \
  -C link-arg=-L<build>/src -C link-arg=-lmysofa -C link-arg=-lz -C link-arg=-lm"
cargo test --release --no-run --target aarch64-linux-android -p lsa-af
cargo build --release --target aarch64-linux-android -p lsa-bench

adb push <the executables> <a SOFA file as default.sofa> /data/local/tmp/lsa/
adb shell 'cd /data/local/tmp/lsa && LSA_TEST_SOFA=$PWD/default.sofa ./render --test-threads=1'
```

Run the commands inside `pixi shell` (or prefix them with `pixi run`). The environment variable replaces the flags in `.cargo/config.toml`, so it repeats `-C target-cpu=cortex-a55`.

The engine's own tests compare it with the renderer on the same CPU. The renderer's aarch64 code paths are checked against reference arithmetic by the renderer's own tests, which have to run on the phone too: in the Linux repository's `core/`, `cargo test --release --no-run --lib --features out-rows-12 --target aarch64-linux-android` with the same flags, then push and run that executable.

## Bench

`lsa-bench` times one mixer thread's render per mix cycle and reports the median, p99, largest and mean cycle as a share of the period, the memory added and the page faults taken.

```sh
adb shell 'cd /data/local/tmp/lsa && taskset 1 ./lsa-bench --rate 192000 \
  --sofa $PWD/default.sofa --data $PWD/bench-data hp-714'
```

| Scenario | What plays |
|---|---|
| `hp-714` | headphones, a 7.1.4 bed, head tracking on |
| `hp-all` | headphones, a 26-position bed and an order-7 Ambisonics scene, head tracking on |
| `spk-714` | the phone's stereo speaker, a 7.1.4 bed, spatialized |
| `plain-51` | a 5.1 bed and a stereo track, not spatialized |
| `plain-20` | a stereo track alone, not spatialized (no engine) |
| `plain-10` | a mono track alone, not spatialized (no engine) |

Options: `--rate`, `--frames` (default: 4 ms; a mixer thread's cycle is 20 ms), `--cycles`, `--sofa`, `--data` (settings and caches), `--still` (head tracking off), `--turned` (the head turned and at rest), `--fault-trace`. `taskset` picks the core; on a Pixel 7 Pro the masks `1`, `10` and `40` are a Cortex-A55, an A78 and an X1. On the host: `pixi run cargo run --release -p lsa-bench -- hp-714`.

The bench runs at ordinary priority. Measure with the phone idle: when it is busy, p99 and the largest cycle are several times the median.

## Measurements

Pixel 7 Pro, 4 ms mix cycles, one core, median / p99 as a share of the cycle:

| Scenario | Rate | Cortex-A55 | Cortex-A78 | Cortex-X1 |
|---|---|---|---|---|
| headphones 7.1.4, head moving | 48 kHz | 8.2 / 10.0 % | 1.8 / 2.4 % | 0.9 / 1.3 % |
| | 192 kHz | 31.5 / 36.2 % | 6.9 / 8.1 % | 4.0 / 5.0 % |
| headphones, 26 positions + order 7, head moving | 48 kHz | 34.0 / 43.4 % | 8.0 / 9.7 % | 5.0 / 6.3 % |
| | 192 kHz | 126.3 / 132.2 % | 30.9 / 33.4 % | 22.5 / 25.0 % |
| speaker 7.1.4 | 48 kHz | 2.8 / 4.2 % | 0.6 / 0.8 % | 0.3 / 0.4 % |
| | 192 kHz | 10.3 / 12.1 % | 2.6 / 3.2 % | 1.3 / 1.6 % |
| plain 5.1 + stereo | 192 kHz | 1.0 / 1.5 % | | |

With a mixer thread's usual 20 ms cycle, on the Cortex-A55 (median / p99):

| Scenario | 48 kHz (960 frames) | 192 kHz (3840 frames) |
|---|---|---|
| a stereo track alone, plain | 0.02 / 0.02 % | 0.1 / 0.1 % |
| a mono track alone, plain | 0.07 / 0.07 % | 0.3 / 0.4 % |
| plain 5.1 + stereo | 0.2 / 0.4 % | 0.9 / 1.1 % |
| speaker 7.1.4 | 1.7 / 2.4 % | 9.9 / 10.7 % |
| headphones 7.1.4, head not tracked | 1.5 / 1.7 % | 9.8 / 11.9 % |
| headphones 7.1.4, head moving | 1.8 / 6.0 % (mean 3.5 %) | 11.2 / 27.1 % (mean 17.1 %) |
| headphones, 26 positions + order 7, head not tracked | 10.6 / 16.0 % | 71.4 / 73.2 % |
| headphones, 26 positions + order 7, head moving | 15.4 / 30.6 % (mean 18.0 %) | 85.6 / 118.9 % (mean 99.0 %) |

- A bed on headphones costs by its positions (a pair of filters each; with head tracking off, a pair for every two positions that mirror each other), and a cycle in which the head has turned costs more: the filters of the positions that play are made again and both sets render. A 26-position bed together with a 7th-order Ambisonics track, at 192 kHz, with the head moving, takes a whole Cortex-A55 on average and more in its worst cycles (in 4 ms cycles: more than one; it fits a Cortex-A78 three times over).
- A 10 ms cycle at 48 kHz (480 frames, a Bluetooth headset's thread), a 7.1.4 bed on headphones, on the Cortex-A55: 186 us (1.9 %) with head tracking off, 202 us (2.0 %) with the head tracked, turned and at rest, 575 us (5.7 %) with the head moving.
- The 20 ms table's headphone rows were measured on 2026-12-13 with the engine as it is now; the 4 ms table and the other rows are from before that day's changes, which do not reach them (blocks of 192 and 768 frames, the speaker, plain tracks).
- Memory the bench process adds with its engines and caches: about 29 MB for headphones at 48 kHz (40 MB at 192 kHz), 26 MB for the speaker, 16 MB for plain tracks.
- No page faults inside the timed cycles.
- The bench's steady load holds the core at its top clock (2.1 GHz for the A55); a mixer thread that wakes every 20 ms runs at lower clocks and with colder caches, so the same work takes longer there.

These numbers are the render call alone. AudioMixer's own work per track (resampling, format conversion, volume) comes on top once the engine runs inside AudioFlinger.

## How it works

Per mix cycle, AudioMixer writes each track at the track's own channel mask into a slot the engine owns. `lsa_render` then sums the slots into planar buses (spatialized and plain, positions and Ambisonics), renders each bus with an instance of the renderer, and adds the result into the output buffer, ahead of the global effect chains.

| What plays | Headphones | Speakers, pass-through |
|---|---|---|
| spatialized bed | Linux Spatial Audio's Master: a pair of HRTF filters per position, which follow a tracked head (made again from a bank of minimum-phase filters when the head has turned a quarter of a degree, the old and the new crossfaded); with head tracking off, positions that mirror each other share their filters (half as many, the same sound) | Linux Spatial Audio's Master in the device's mode |
| spatialized Ambisonics | a 7th-order scene turned with the head, one set of binaural filters | Master Ambisonics (AllRAD) |
| plain bed | pass-through; without an engine at all while nothing folds and no peak reaches the limiter (a stereo track on a stereo device, a mono track alone) | the same |
| plain Ambisonics | pass-through | pass-through |

A track switches between spatialized and plain with a 20 ms crossfade. Designs (filters, matrices, EQ) are built on worker threads and crossfaded in. Engines are created when a track attaches, before it plays, and freed by a manager thread once the mixer thread no longer reads them.

The C interface AudioFlinger would call is `lsa-af/include/lsa_af.h`: setup calls (`lsa_global_init`, `lsa_thread_create`, `lsa_source_attach`, ...), the mixer thread's calls (`lsa_source_flags`, `lsa_render`, `lsa_standby`, ...) and control calls (`lsa_set_level`, `lsa_set_head_pose`, `lsa_set_parameter`, ...).

`docs/design.md` has the full description: threads and ownership, device names and modes, head tracking, the allocation rules and how they are checked, and what was done to fit one Cortex-A55 core at 192 kHz.

## Not done yet

- The AudioFlinger, AudioMixer, audio policy and Spatializer patches that route tracks through the engine, packaged as GrapheneOS addons.
- The settings app and the adb commands.
- The object-audio path (OpenJOC encoding objects into the scene).
- Anything that needs a running system: head-tracking latency, each output route, underruns under real load.

By design the engine renders AudioFlinger's mixer threads only; direct, offload, MMAP and bit-perfect outputs stay untouched.

`docs/handoff.md` lists where the work stands, the open questions and the next steps.

## Layout

| Path | What |
|---|---|
| `lsa-af/src/` | the engine: `lib.rs` (C interface), `ctx.rs` (process-wide context, manager thread), `thread.rs` (one mixer thread), `engine.rs`, `control.rs`, `pose.rs`, `layout.rs`, `devices.rs`, `audit.rs` |
| `lsa-af/include/lsa_af.h` | the C header |
| `lsa-af/tests/` | `no_alloc`, `render`, `warm_up`, `lockfile` |
| `bench/` | `lsa-bench` |
| `tables/` | `lsa-tables`: writes an HRTF set's tables on the build host as the renderer keeps them on disk, for a ROM image (so no boot builds them) |
| `docs/` | `design.md`, `handoff.md` |
| `third_party/libmysofa-1.3.5/` | libmysofa's source for phone builds (its release tarball is not in git; its SHA-256 is in `third_party/libmysofa-1.3.5.sha256`) |
| `pixi.toml`, `.cargo/config.toml` | the toolchain and the phone build's flags |

## Licences

- This repository: Creative Commons Attribution-NonCommercial-ShareAlike 4.0 International (`LICENSE`), the same as Linux Spatial Audio.
- `lsa-core` is under that licence too, in the Linux Spatial Audio repository.
- `third_party/libmysofa-1.3.5` carries its own (`LICENSE` in that directory), and ships the MIT KEMAR HRTF set in `share/`.
