# LSA in AudioFlinger: design

Status: approved plan of 2026-12-12 (`~/.claude/plans/plan-option-1-use-zany-pumpkin-of-41e5f1c7-855e-4b30-ba60-a333009658c8.md`),
phases B (this project: the `lsa-af` crate, built and tested on the host, cross-built for the
phone) and C (the GrapheneOS addons in `/mnt/User_data/Graphene_Custom`: begun, see
`docs/handoff.md`). The headphones' path, the plain bed without an engine and the fixed call's
block changed on 2026-12-12 and 13 ("Efficiency after the first measurement in AudioFlinger"
below; the sections here describe the engine as it is now).

## What runs where

- **audioserver** (AudioFlinger + AudioPolicyService, one process) links `liblsa_af`, this
  project's `lsa-af` crate as a cargo staticlib built with the pixi toolchain by the addon's
  `stage_lsa`.
  - It links `lsa-core` (`/mnt/User_data/Linux-Spatial-Audio/core`, used where it lives, with
    `out-rows-12` on Android) and a static libmysofa (Soong `cc_library_static`) and libz.
    lsa-core links libmysofa itself everywhere but Android.
  - No other Rust std in libaudioflinger.
- **One process-wide context** (`ctx.rs`):
  - the control block (`control.rs`): level, head-tracking mode, the head-pose seqlock, display
    orientation, the framework's mode per device type, the stereo toggle, and a generation that
    counts what designs depend on;
  - the data directory (`/data/misc/audioserver/lsa`): `settings.ini` (Linux's format, with
    `[device "<name>"]` sections), the curve files (`eq/<device>/<graphic|parametric>/<POS|all>.txt`),
    imported SOFA files (`sofa/`), the HRTF cache (`cache/`, `lsa_core::cache::set_dir`);
  - the file mailbox the LSA app writes through;
  - the **manager thread** (`lsa-manager`, nice 10): facts and parameters, engines, files, every
    free;
  - at init, the tables the image ships for the default HRTF set (`cache/` beside the SOFA
    file, written by `lsa-tables` during the ROM build) are taken into the HRTF cache
    (`seed_cache`), and a warm-up thread (nice 10) loads, or builds, the HRTF set the settings
    name and its bank at 48 kHz into the memory and disk caches, so the first headphones play
    their final design at once (`tests/warm_up.rs`).
- **One `ThreadShared` per AudioFlinger mixer thread** (`thread.rs`):
  - MIXER, and SPATIALIZER outputs created as mixer threads;
  - not DIRECT, OFFLOAD, MMAP, BIT_PERFECT or DUPLICATING (whose tracks reach the downstream
    threads as plain), and not the telephony or haptic threads.

## Device names and modes (`devices.rs`)

- A device's settings name is its type's name (`speaker`, `wired_headphone`, `usb_headset`, ...),
  with the address for Bluetooth and hearing aids, where one type is many devices
  (`bt_a2dp:00:11:22:33:44:55`).
- `mode = auto` resolves by the framework's mode for the device type (`lsa_set_device_mode`:
  binaural is headphones, transaural is speakers), else by the type (worn types are headphones).
- A device section's `mode` overrides it, as on Linux (`pass-through` explicit only).

## Per mixer-thread cycle

1. AudioMixer writes each LSA-routed track at the track's own channel mask into the track's
   **slot** (`frames` frames, interleaved float, LSA's buffer):
   - MIXER_CHANNEL_MASK = the track's mask;
   - resampling, format conversion and volume stay AudioMixer's, at the track's width.

   Tracks whose mask equals the thread's and that are never spatialized keep the stock path into
   `mMixerBuffer`.
2. Session effect chains run as stock; a spatialization-eligible session's chain writes a session
   slot.
3. `lsa_source_flags` per source AudioMixer wrote (`LSA_F_ACTIVE`, `LSA_F_ELIGIBLE`), then
   **`lsa_render(thread, frames, out, stride)`** where the effect loop meets the first global
   chain, adding into `mEffectBuffer`:
   - **Which path:** a source is spatial when it is eligible, has more than two channels or is
     ACN (or the stereo toggle is on), the level is not NONE, and the framework gave the device a
     mode. A change crossfades over 20 ms (the source feeds both paths, weighted); a new source
     starts on its path.
   - **The buses** (planar): spatial bed and plain bed (35 core positions: Android's 26 map one
     to one), spatial and plain ACN (up to 64 channels). No bus is cleared: a channel is read
     only when a source reached it this call, and the first source to reach it stores its
     samples (`spread`: 32 frames of every channel at a time, four channels of four frames turned
     from frames to channels in registers on the phone).
   - **Engines** (`engine.rs`): lsa-core instances, each with its own limiter and headroom, as
     Linux's sinks:

     | Role | Headphones | Speakers, pass-through |
     |---|---|---|
     | spatial bed | the Master with `Config::listener_turns`: a pair of HRTF filters per position, which follow the head (`Instance::set_listener`) | the Master in the device's mode |
     | spatial ACN | Master Objects with no object fed: the spatial ACN bus added into its scene (`Instance::set_scene_add`), the scene turned with the head in the core (`Instance::scene_turn_mut`) | Master Ambisonics (AllRAD) |
     | plain bed | the Master in pass-through | the Master in pass-through |
     | plain ACN | Master Ambisonics in pass-through | Master Ambisonics in pass-through |
   - **The plain bed without its engine:** where the plain bed's pass-through design is nothing
     but gains, lsa-af adds the plain sources into the output itself, with the engine's
     arithmetic (a source whose channels all play 1:1 from its frames; any other from the buses
     times the gains), while every output channel is made of one position among those fed within
     the renderer's `HOLD_S` (its headroom is then exactly 1), the sources' peaks times their
     gains stay under the limiters' threshold, and the engine has had nothing to do for 2 s
     (`PLAIN_SETTLE_S`). A stereo track on a stereo device and a mono track alone need no
     engine; mono beside stereo folds onto the pair, so the engine takes them. What comes out is
     the engine's output to the bit (`a_plain_source_in_the_devices_layout_plays_without_the_engine`).
   - **LFE on headphones:** the Master's headphones design puts the LFE channels on both ears at
     -6 dB × `lfe_gain_db` through its gain path, late by the filters' onset margin
     (`hrtf::ONSET_MARGIN_SAMPLES`), as on Linux. lsa-af has no LFE path of its own.
   - Each engine is told which of its inputs were fed this call and which outputs are read
     (`Instance::set_live_inputs`, `set_outputs_read`): the others are neither scanned nor cleared.
   - Engine outputs (35 positions) map to the output's channels and are added into `out`.
4. Global chains (OUTPUT_MIX, OUTPUT_STAGE, DEVICE: JamesDSP etc.) run on the rendered mix as
   stock, then the sink conversion and the HAL write.

## Head tracking

- `lsa_set_head_pose` stores the head-to-stage pose (Android's frame: X right, Y front, Z up) in
  the seqlock; each render reads it once (headphones, tracking mode world or screen).
- The rotation goes into the core's frame (x front, y left, z up): r' = (r_y, -r_x, r_z), then
  Rodrigues in f64 (`pose.rs`). Translation is ignored; a pose that is not finite keeps the last.
  It takes stage directions into the head's frame.
- **The bed** (the user, 2026-12-12: "Use per-position filters as you said that linux spatial
  audio does for headphones, but also refactor head-tracking so that it works with per-position
  filters"): the rotation goes to the bed's engine (`Instance::set_listener`) when it is a
  quarter of a degree from the one the playing filters were made for (`LISTENER_STEP`: a head
  tracker's poses never stand still, and every new rotation is new filters); the identity
  (tracking off) always goes at once. In the core (`worker::Follow`, the Linux repository's
  `docs/superpowers/specs/2026-12-13-head-tracked-position-filters-design.md`): the design's
  filter set exists twice; for a new rotation the pairs of the inputs that carry signal are made
  for their positions' turned directions from a bank of minimum-phase filters (`hrtf::Bank`:
  the three mesh points around the direction, summed, delayed by their onset) into the copy that
  does not play, both copies render that call's first chunk from one set of input transforms,
  crossfaded, and the new copy plays on. A call shorter than 20 ms makes its share of the
  filters (`FOLLOW_SPREAD_S`), the rest play on as they are until their turn. The identity
  copies the design's own filters back: a tracked head facing the stage is Linux's headphones,
  bit for bit (`a_spatial_bed_on_headphones_renders_as_linuxs_master`).
- **The bed while head tracking is off** (2026-12-13): nothing turns, so the bed's design is
  made with its mirrored positions folded (`Config::mirror_pairs`, "Efficiency after the first
  measurement", below): half the filters, the same sound to about -110 dB. Whether the head is
  tracked is part of the design (`config_for`, `Control::head_tracked`): switching head
  tracking on or off is a new design, changed over with the core's usual 20 ms crossfade
  (`Control::set_head_tracking_mode` counts it in the generation).
- **The Ambisonics scene** (only while an Ambisonics track plays on headphones): a new pose
  builds M(R) (`lsa_core::rotation::matrix`, Ivanic–Ruedenberg) and the core turns the scene
  from the last call's M to it over the call (`rotation::Turn`, `Instance::scene_turn_mut`).
- Until 2026-12-12 the bed was objects in that scene (the user then: "Rotate the scene", in
  place of the plan's B4): 64 channels transformed per cycle whatever the bed had. That is
  what the first measurement in AudioFlinger found unusable; see below.

## Efficiency (2026-12-12; the user: "runs on single core of A55 at 192 kHz", data oriented)

Measured on the phone's Cortex-A55 (2.1 GHz, in order; `simpleperf`, scratch kernels):
- a 128-bit load takes 2 cycles and a 64-bit one 1: 8 bytes a cycle, whatever the width. A
  128-bit multiply-add or add takes 1 cycle, with a latency of 4. A load and the arithmetic that
  reads it do not overlap, and a multiply-add issued right behind its load, or behind the one it
  accumulates onto, waits;
- a missed first-level cache line (32 KB cache) stalls about 23 cycles.

So what costs there is every byte loaded and every line touched, not the arithmetic. What follows
from it (all in `lsa-core` unless marked; none of it changes the Linux plugin's output):
- **One block per call** (`DeviceFacts::fixed_quantum`, `engine::Fir::new_for`,
  `engine::call_block`): a mixer thread mixes the same frames every cycle, so the filters' block
  is the cycle (or the cycle halved down to 2048) when that is a power of two or three times
  one, not a power of two below it. At 192 kHz a 768-frame cycle of 512-sample blocks
  transformed every input twice per cycle; now once, and the partition sums run once. Other
  cycle lengths keep power-of-two blocks (a transform with a factor of 5, 7 or 9 costs as much
  as the two it saves: measured). A cycle of whole blocks reads each block's window from the
  input history in one copy (`Fir::whole_calls`): no window fill, no shift.
- **The forward transform** (`fft`, aarch64; the user, 2026-12-12: hand-written there in place
  of rustfft and realfft, which stay for the inverse, for the filters' spectra and on every
  other target): the samples as complex points where they lie, Stockham's radix 4 into re/im
  planes, a last pass of radix 2 or 3, then the real spectrum in one pass. 12.3 us for 1536
  points on the A55 against 16.9 (5.7 against 7.5 at 768, 2.65 against 3.54 at 384).
- **Partition sums** (`engine::cmac`, aarch64): 16 bins a step, every load first, then four
  independent chains of fused multiply-adds, then the stores; the four streams prefetched.
- **The bed** (`objects`, `rotation`, `render`):
  - its objects are placed once and the scene is turned (see "Head tracking"): an object that
    has not moved since its gains were computed costs no direction gains and its gains hold
    (`settled`; every target, bit-identical);
  - aarch64: a tile of the scene from all objects four samples at a time: every active
    object's four samples stay in registers for the channels, a channel loads its gains four at
    a time and multiplies by element; moving gains take a second sum, `sum g0 x + ramp sum dg x`;
    16 channels at a time so the tile's data stays in the first-level cache; the Ambisonics bus
    is added as each channel is stored (`Objects::encode_plus`), not in a second pass;
  - aarch64: direction gains of an object that does move, from the position's sines and
    cosines without atan2, sin or cos, each order rolled up its degrees in registers
    (`ShFast::eval_scaled`);
  - the scene's rotation (`rotation::rotate_scene_at`): the same shape as the tile kernel, a
    band's channels in registers, coefficient rows four at a time; `rotation::matrix` keeps
    its recurrence's constant factors (680 x 3) in a static table (121 us a pose before).
- **Bus mixing** (lsa-af, `thread::spread`): see the buses above.
- **Build**: `-C target-cpu=cortex-a55` (`.cargo/config.toml`): the A55's in-order scheduling
  model; the A78 and X1 run the same instructions. The ROM's `stage_lsa` must build with it.

Each kernel has a reference test that runs on the phone (lsa-core's own tests, cross-built:
`fft::`, `engine::`, `objects::`, `rotation::`, 83 with `kernel::`, `fused::` and `render::`):
the transform against realfft at every size, the partition sums against direct convolution,
a whole tile against the double-precision sum of the encoder's rows and gains, the fixed-call
block against the windows kept up, a moving turn against the two matrices, a turn at rest
folded into the gains against the unturned scene rotated.

What one A55 core spends now at 192 kHz (26 positions + order 7, head moving: 74 % of the 4 ms
cycle; `simpleperf`): transforms 21 % (64 of 1536 points), partition sums 14 %, the bed's tile
kernel 12 % (with the bus added), the scene's rotation 8 %, copies 5 %, bus mixing 4 %. With the
head at rest the cycle is 64 % facing the stage and 71 % turned (the Ambisonics bus keeps the
rotation); 7.1.4 alone is 53 % either way.

Tried and not kept (2026-12-12, the user: "Build the two remaining gains too"; the other one is
the turn at rest above): the tile kernel's and the rotation's coefficient loads in a fixed
order by hand (inline assembly: two outputs at a time in four chains, each output's last
additions and store issued inside the next one's work). In isolation the step runs at its
arithmetic (1.54 cycles a multiply-add with its loads), but in the kernels it gains nothing
over the compiler's order: 24 objects to 64 channels, 768 samples, 348 us against 356 (11
objects 199 against 228); the rotation at rest 261 us against 242, moving 358 against 368.
Prefetching the next block's output lines measured slower (361 against 348); the tile's data
kept on a few pages gained 8 % of the kernel and lost it to the copies. The kernels stay as
the compiler orders them; the scratch code is `kbench/src/steps.rs` (hand-off, "Scratch").

## Efficiency after the first measurement in AudioFlinger (2026-12-12 and 13)

The first measurement of the engine inside AudioFlinger against the stock mixer on the same
tracks (`docs/handoff.md`, "Efficiency work") showed 1.2 to 1.3 times stock's cycles for tracks
that only pass through, 2.5 to 4.3 times for a bed spatialized for the speaker, and 14.6 s of
CPU after a start. The user: "efficiency is horrendous ... This won't do at all." What it
showed about the design, and what changed:

- **A mix cycle runs every 20 ms with cold caches.** What a path costs there is mostly the code
  and data it brings back into the caches, not its arithmetic: a mono track through the plain
  bed's engine cost 108 thousand cycles a cycle over stock on the phone where the bench, which
  runs cycles back to back, shows 11 thousand. So the cheapest engine is the one that does not
  run: the plain bed without its engine ("Per mixer-thread cycle"), and an engine that touches
  only what is live (`set_live_inputs`, `set_outputs_read`: before, 35 inputs were scanned and
  33 silent outputs cleared every cycle, 134 KB).
- **The block has to be the cycle, whatever its length.** A 960-frame cycle fell back to
  power-of-two blocks (512: every input transformed twice a cycle); now any fixed call is whole
  blocks on a transform padded to the next fast length (960 samples of block, 2048 points:
  `engine::transform_len`), 350 us where 550 us were spent (7.1.4, the speaker, one A55).
- **And the block has to stay in the first-level cache.** Past 2048 points a sample costs half
  as much again and more on the A55 (192 kHz, us a sample: 0.51 in blocks of 1024, 0.88 at
  1536, 1.03 at 1920), so a long cycle is cut into the fewest whole blocks of at most 1024
  (`engine::call_block`: 3840 frames at 192 kHz are four blocks of 960), and the renderer's
  chunks follow the blocks (a call of several blocks cut at 1024 samples rendered every block
  in two parts: 18 % of the cycle where 12 % are spent now).
- **A bed on headphones does not need a 64-channel scene.** Per-position filters ("Head
  tracking"): 7.1.4 at 48 kHz with 20 ms cycles takes 2.0 % of an A55 with the head at rest
  (the scene: 14 %), 4.4 % on average with the head moving (the scene: 15 %). The price: a
  bed costs by its positions and a turn by its filters, so 26 positions together with a
  7th-order Ambisonics track at 192 kHz, head moving, no longer fit one A55 (README,
  "Measurements"). A cycle in which the head has turned costs 67 thousand cycles a filter at
  48 kHz (28 making its taps, 39 transforming them into place) and the first chunk rendered
  twice; candidates not tried are in the Linux repository's
  `docs/superpowers/plans/2026-12-13-android-efficiency.md`.
- **A filter that fits one transform is one partition** (2026-12-13). The headphones' filters
  are 501 taps at 48 kHz; in blocks of 480 (a 10 ms cycle) on 1024 points they were two
  partitions, the second with 21 taps, with a lane of past spectra kept and summed per block
  for it. The window is now the transform's n samples and a filter's last partition holds up to
  n - b + 1 taps (`engine::last_taps`: 545 in blocks of 480): one partition, no lane, and a
  turned filter is one transform. 252 us a cycle became 196 (7.1.4, head not tracked, one
  A55), 792 became 562 with the head tracked and moving.
- **The transform is as short as the filters allow** (2026-12-13; libspatialaudio's sizing
  rule, taken clean-room: the Linux repository's `docs/clean-room-libspatialaudio.md`). Twice
  the block is only needed for partitions of a block's length; a block of 960 with 501-tap
  filters needs 1460 points, so it runs on 1536, not 2048 (`engine::fitted_len`): 400 us a
  cycle became 310. The speaker's crosstalk filters are 597 taps: 20 too many for it
  (`docs/handoff.md`, "Questions waiting for the user").
- **Positions that mirror each other share their filters** (2026-12-13; libspatialaudio's
  symmetric head, for filters per position). With a mirror-symmetric HRTF set, a position at
  +az and one at -az (x and y; n the filter to a position's own side's ear, r the one to the
  far ear) give L = x n + y r and R = x r + y n, so half the ears' sum is (x + y)(n + r)/2
  and half their difference (x - y)(n - r)/2: two filters where four were, and a position in
  the median plane is one. The engine adds or subtracts the two positions' spectra where the
  filter multiplies them (`engine::coupled`, `cmac2`): each position is still transformed
  once, a silent one not at all, and no window or lane changes. 196 us a cycle became 186 at
  480 frames, 310 became 291 at 960. Only while head tracking is off ("Head tracking").
- **No boot builds tables.** `lsa-tables` writes the default HRTF set's tables (the analysed
  set, the bank and the SH filters at 48 kHz: 6 MB) on the build host under the key the phone
  computes, the image ships them and `seed_cache` takes them: 5 ms of CPU in the 14 s after a
  start where there were 14.6 s.

The Cortex-A55's clock under the bench's steady load is 2.1 GHz (`scaling_cur_freq` read while
it runs; 738 MHz is what the governor falls back to after it): bench times are at that clock.

## Engines' life

- Made on the manager for the roles the attached sources take (AudioFlinger attaches a track
  when it creates it, before it starts: the engine is there when it plays), and when the mixer
  thread finds a role without an engine that fits (sink, rate, frames: it asks with a futex
  wake; that role is silent until the next manager pass).
- Adopted by the mixer thread through an atomic pointer; replaced and freed by the manager. A
  replaced pointer is freed once the mixer thread's render sequence has moved on (odd while it
  renders): it never frees, and never waits.
- An engine whose role has had no source for 2 s is not rendered (it would render silence). One
  is freed when no attached source takes its role and its role has had no source for 30 s (or
  its thread has not rendered for 30 s).
- `lsa_standby` starts every engine over (`Instance::restart`: Linux's `activate` after a pause,
  without allocating).
- Each engine's serial (its design's) is the thread's facts serial: a change of the device, the
  framework's modes or the settings makes new facts and parameters, and the engines rebuild
  (lsa-core's worker, one per instance as on Linux).

## C ABI (`lsa-af/include/lsa_af.h`)

**Setup** (binder threads, or the mixer thread between renders; may allocate):
```c
int32_t     lsa_global_init(const char *data_dir, const char *default_sofa);
lsa_thread *lsa_thread_create(uint32_t id, uint32_t rate, uint32_t frames, uint32_t out_mask,
                              uint32_t device_type, const char *address);
int32_t     lsa_thread_reconfig(lsa_thread *, uint32_t rate, uint32_t frames, uint32_t out_mask);
void        lsa_thread_destroy(lsa_thread *);
int32_t     lsa_source_attach(lsa_thread *, uint32_t channel_mask, uint32_t flags, float **slot);
```

**Mixer thread** (never allocates, frees, locks, logs or does I/O; a futex wake of the manager):
```c
void     lsa_source_detach(lsa_thread *, int32_t source);  /* AudioMixer no longer writes it */
void     lsa_source_flags(lsa_thread *, int32_t source, uint32_t flags);
void     lsa_render(lsa_thread *, uint32_t frames, float *out, uint32_t stride);  /* adds */
void     lsa_device_changed(lsa_thread *, const uint32_t *types, const char *const *addresses, uint32_t n);
void     lsa_standby(lsa_thread *);
uint32_t lsa_thread_latency(const lsa_thread *);
```

**Control** (Spatializer.cpp's engine, the app; any thread):
```c
void    lsa_set_level(int32_t level);
void    lsa_set_head_tracking_mode(int32_t mode);
void    lsa_set_head_pose(const float pose[6]);
void    lsa_set_display_orientation(float radians);
void    lsa_set_device_mode(uint32_t device_type, int32_t mode);
void    lsa_set_stereo(int32_t on);
int32_t lsa_set_parameter(uint32_t key, const uint8_t *value, size_t len);
int64_t lsa_get_parameter(uint32_t key, const uint8_t *value, size_t len, uint8_t *out, size_t cap);
int64_t lsa_get_status(char *out, size_t cap);
```

**The app's messages** (`Spatializer.setEffectParameter` / `getEffectParameter`):
- `LSA_KEY_PUT`: u64 total, u64 offset, u16 path length, path, data. Written to `<path>.part` at
  the offset, renamed to the path when complete. Paths: `settings.ini`, `eq/...`, `sofa/...` (no
  `.` or `..`). Chunks of up to 256 KB: any file size, one fixed mailbox.
- `LSA_KEY_DELETE`: a path. `LSA_KEY_COMMIT`: settings.ini is read again, every engine rebuilds.
- `-EAGAIN`: the mailbox still holds the previous message (send again).
- `LSA_KEY_STATUS`: the status text. `LSA_KEY_GET` (value: a path): settings.ini or a curve file,
  from memory.

## Allocation rules and checks

- Allocation happens only on setup calls, the manager and lsa-core's workers.
- The mixer thread adopts state by pointer and never frees; the manager frees after the mixer
  thread's render sequence moved on.
- Poses are a fixed-size seqlock; no vectors, no `AMessage`.
- The app's messages are copied into a mailbox allocated at init; the status is written into the
  caller's buffer.
- **Checked by:**
  - `lsa-af/tests/no_alloc.rs`: a counting allocator around 900 mix cycles with design swaps,
    speaker → headphones → speaker device changes, poses, standby, detach, the control calls, the
    app's message and the status: zero allocator calls (2026-12-12, debug and release);
  - the `rt-audit` feature: counts allocator calls inside mixer-thread entry points, in the status;
  - on the phone: the same tests, and a uprobe audit of bionic's allocator on the `AudioOut_*`
    threads if the kernel has uprobe events.

## Tests and measurements (host, 2026-12-12)

- `tests/render.rs`:
  - plain stereo passes through exactly;
  - sources that share a bus channel add up, and one that stops leaves nothing behind (no bus
    is cleared);
  - a spatial bed on speakers is Linux's Master and on headphones Linux's Master Objects, value for
    value (both started over), including after a switch to plain and back;
  - the headphones LFE path is exact;
  - a head turned 60° left hears the centre on the right (and right, left);
  - every rate from 16 to 192 kHz with every layout (mono to 26 positions, ACN orders 0-7) on
    stereo and 7.1.4 outputs;
  - a thread's life;
  - engines made when sources attach, before they play.
- `bench` (x86 build without CPU-specific code, alongside other work; 192 frames at 48 kHz;
  measured before the efficiency work below, not again since):

  | Scenario | p50 / p99 of the period | Memory added |
  |---|---|---|
  | plain 5.1 + stereo | 0.1 % / 0.1 % | +8.2 MB |
  | speaker 7.1.4 | 0.4 % / 0.5 % | +22.9 MB |
  | headphones 7.1.4, head tracking | 2.5 % / 3.1 % | +33.3 MB |
  | headphones 26 positions + ACN order 7 | 6.0 % / 7.4 % | +38.2 MB |

  lsa-core's input history (32768 samples per input channel) is 4.6 MB of a Master and 8.4 MB of
  Master Objects or Ambisonics.

## On the phone (Pixel 7 Pro, GrapheneOS Android 17, 2026-12-12)

- Built with NDK r29 (pixi) against `third_party/libmysofa-1.3.5` (the release's tarball,
  SHA-256 in `third_party/libmysofa-1.3.5.sha256`, without its test data; the same version as
  this machine's), pushed to `/data/local/tmp/lsa` with MIT KEMAR as `default.sofa`:
  ```sh
  cmake -S third_party/libmysofa-1.3.5 -B <build> -G Ninja \
    -DCMAKE_TOOLCHAIN_FILE=$ANDROID_NDK_HOME/build/cmake/android.toolchain.cmake \
    -DANDROID_ABI=arm64-v8a -DANDROID_PLATFORM=android-33 \
    -DBUILD_TESTS=OFF -DBUILD_SHARED_LIBS=OFF -DCMAKE_BUILD_TYPE=Release
  cmake --build <build> --target mysofa-static
  CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="-C target-cpu=cortex-a55 -C link-arg=-L<build>/src \
    -C link-arg=-lmysofa -C link-arg=-lz -C link-arg=-lm" \
    cargo test --release --no-run --target aarch64-linux-android -p lsa-af   # and: cargo build -p lsa-bench
  adb shell 'cd /data/local/tmp/lsa && LSA_TEST_SOFA=$PWD/default.sofa ./render --test-threads=1'
  ```
- Tests: the unit tests (7), `no_alloc` (zero allocator calls on the phone's CPU), `render` (9:
  parity with Linux's Master and Master Objects, value for value, on the phone too) and
  `warm_up` (14 s at boot on the phone for the SOFA analysis and the 48 kHz MagLS filters): all
  pass. (`lockfile` reads host files: host only.)
- `lsa-bench`, 4 ms cycles (192 frames at 48 kHz, 384 at 96 kHz, 768 at 192 kHz), `taskset` per
  CPU type, p50 / p99 as a share of the cycle, after the efficiency work (2026-12-12; built with
  `-C target-cpu=cortex-a55`; head tracking on with a pose every other cycle):

  | Scenario | Rate | A55 | A78 | X1 |
  |---|---|---|---|---|
  | plain 5.1 + stereo | 48 kHz | 0.4 / 0.5 % | 0.1 / 0.1 % | 0.1 / 0.1 % |
  | | 192 kHz | 1.4 / 1.9 % | 0.2 / 0.2 % | 0.2 / 0.2 % |
  | speaker 7.1.4, transaural | 48 kHz | 2.9 / 3.9 % | 0.6 / 0.8 % | 0.4 / 0.4 % |
  | | 96 kHz | 5.4 / 7.1 % | 1.4 / 2.0 % | 0.7 / 0.8 % |
  | | 192 kHz | 11.2 / 15.0 % | 2.8 / 3.6 % | 1.4 / 1.9 % |
  | headphones 7.1.4, head tracking | 48 kHz | 17.2 / 22.2 % | 4.4 / 5.4 % | 2.4 / 3.4 % |
  | | 96 kHz | 32.7 / 41.8 % | 8.3 / 9.7 % | 5.5 / 6.6 % |
  | | 192 kHz | 62.8 / 66.8 % | 15.9 / 18.0 % | 11.3 / 13.4 % |
  | headphones, 26 positions + ACN order 7 | 48 kHz | 19.7 / 24.8 % | 5.0 / 6.1 % | 2.9 / 3.9 % |
  | | 96 kHz | 38.8 / 48.9 % | 9.5 / 10.7 % | 6.2 / 7.5 % |
  | | 192 kHz | 73.7 / 78.2 % | 18.4 / 20.5 % | 12.9 / 14.8 % |

  The head's three states on the A55 at 192 kHz, after the turn at rest was folded into the
  bed's gains (p50 / p99, then the mean, of 2000 cycles):

  | Head | 7.1.4 | 26 positions + ACN order 7 |
  |---|---|---|
  | moving (a pose every other cycle) | 63.0 / 68.4 %, mean 60.3 % | 73.4 / 77.9 %, mean 72.9 % |
  | turned and at rest (`lsa-bench --turned`) | 53.4 / 56.5 %, mean 53.4 % | 70.6 / 74.0 %, mean 70.5 % |
  | facing the stage (`--still`: head tracking off) | 53.4 / 56.8 %, mean 53.4 % | 64.2 / 67.6 %, mean 64.0 % |

  The table above was measured before that fold; it changes only cycles in which the turn is
  at rest and no Ambisonics plays (the first row's mean: its median and p99 are cycles in
  which the turn moves). The largest cycles there: 80 % and 83 % of 2000 (over 10,000 cycles
  before the fold: 106 % once for 7.1.4, 93 % for 26 positions + order 7). The bench runs at
  ordinary priority on a shared core: with the phone busy its p99 and largest cycles are
  several times the median (seen while measuring; a rerun on the idle phone is clean).

  Before it (the build of phase B): on the A55 at 192 kHz p50 121.1 % and 229.8 %, p99 153.7 %
  and 291.3 %; at 48 kHz p99 33.7 % and 66.1 %; on the A78 at 192 kHz p99 30.2 % and 60.2 %; on
  the X1 20.0 % and 38.2 %.

  One A55 core now renders every scenario at 192 kHz. The plan's acceptance (p99 at most 25 %
  of the period on an A78) holds everywhere. Memory added: +41 MB (headphones), +30 MB
  (speaker), +18 MB (plain): the bench's whole process, as before this work.
- Page faults inside the timed cycles (`getrusage(RUSAGE_THREAD)`, after `engine::map_code`, as
  the warm-up thread runs it at boot): none, minor or major, in every scenario above (A55, A78,
  X1; 48, 96 and 192 kHz).
