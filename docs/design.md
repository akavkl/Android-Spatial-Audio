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
    orientation, a foldable's hinge angle and fold state, the framework's mode per device type,
    the stereo toggle, and a generation that counts what designs depend on. The orientation, the
    hinge angle and the fold state are kept and shown in the status line (`orientation`, `hinge`,
    `folded`); nothing that is rendered follows them;
  - the data directory (`/data/misc/audioserver/lsa`): `settings.ini` (Linux's format, with
    `[device "<name>"]` sections), the curve files (`eq/<device>/<graphic|parametric>/<POS|all>.txt`),
    imported SOFA files (`sofa/`), the HRTF cache (`cache/`, `lsa_core::cache::set_dir`);
  - the file mailbox the LSA app writes through;
  - the **manager thread** (`lsa-manager`, nice 10): facts and parameters, engines, files, every
    free;
  - at init, the tables the image ships for the default HRTF set (`cache/` beside the SOFA
    file, written by `lsa-tables` during the ROM build) are taken into the HRTF cache
    (`seed_cache`), and a warm-up thread (nice 10) loads, or builds, the HRTF set the settings
    name into the memory and disk caches, so the first spatialized track plays its final
    design at once. The set's bank at 48 kHz (the headphones' filters under a head that turns,
    2.8 MB) is loaded when head tracking is turned on (`Ctx::warm_bank`, from
    `lsa_set_head_tracking_mode`), at boot only if it already is: without a head tracker it is
    never in memory (2026-12-14; audioserver's own memory after a start 18.9 MB before, 16.0
    MB after; `tests/warm_up.rs`).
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
     mode. A change crossfades over 20 ms (the source feeds both paths, weighted), from the
     call in which the engine of the path it goes to exists: until then the source plays on
     where it is ("The switch between spatial and plain"). A new source starts on its path.
   - **The buses** (planar): spatial bed and plain bed (35 core positions: Android's 26 map one
     to one), spatial and plain ACN (up to 64 channels). No bus is cleared: a channel is read
     only when a source reached it this call, and the first source to reach it stores its
     samples (`kernels::spread`: 32 frames of every channel at a time, four channels of four
     frames turned from frames to channels in registers on the phone).
   - **Where an engine keeps its inputs' history, that history is the bus.** An engine with
     filters or delays keeps the last 32768 samples of every input. The role's first source of
     a call asks it where the call's samples go (`Instance::input_rows`), every source of the
     role writes its channels there (`kernels::spread_scan`: the same pass also takes each
     row's granule bits and largest magnitude), and the engine renders from what it was told
     (`Instance::render_written`): its input pass reads nothing, and no bus row is written and
     read back. One call in 68 (480 frames) wraps around the ring's end and goes through the
     thread's bus as before, as do an engine of gains alone, Master Objects, and the plain bed
     while it plays without its engine ("The mixer thread's kernels").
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
   - Engine outputs (35 positions) map to the output's channels and are added into `out`
     (`kernels::weave`: rows turned into frames in registers).
   - **What every cycle touches is small.** Which sources are attached, were written this cycle
     and are eligible is three 64-bit masks on the thread (`live`, `active`, `eligible`): the
     render reads those and then only the sources that play (before: 64 source structs, 72
     cache lines, to find one track). An engine at rest gets its `begin` when the configuration
     changes and every 64th call, not every cycle. The scene's two rotation matrices (5 KB
     each) are copied when the head turned, not every cycle.
4. Global chains (OUTPUT_MIX, OUTPUT_STAGE, DEVICE: JamesDSP etc.) run on the rendered mix as
   stock, then the sink conversion and the HAL write.

## The switch between spatial and plain (2026-12-14)

A source changes path when the level goes to or from NONE, when its eligibility changes, when
the device gets or loses a mode, and, for a stereo or mono source, with the stereo toggle. No
track is rerouted and AudioMixer is not reconfigured: the source's weight on the spatial path
goes from 1 to 0 or back in a straight line over 20 ms (`thread.rs`: `FADE_S`), in whole calls,
and while it moves the source's samples go into both paths' buses at the weights w and 1 - w
(`kernels::fade`).

- **A switch waits for the engine of the path it goes to.** The manager makes a role's engine
  when a source needs it, and until 2026-12-14 the weight moved whether or not that engine was
  there. Measured then with a test that throws the switch on a source playing spatialized (the
  plain bed's engine does not exist at that moment; the manager ran between the calls, which is
  the soonest it can): at 960 frames a call the plain half of the fade was rendered by nothing,
  so a 5.1 source on headphones fell to -43 dB in the fade's second half (both renderings: -27
  and -26 dB there) and the plain rendering then came in at the next call as a step of 0.084,
  where the signal's own largest change from one sample to the next is 0.0056; at 480 frames a
  call the first call's plain half was lost and the engine came in at half weight (a stereo
  source: a step of 0.029 against its own 0.0024). Now a source whose path's engine is missing
  asks for it (`need`) and keeps its weight: it plays on where it is, value for value, and the
  fade begins with the first call that has the engine. That also covers the engine that takes
  long to make (the first spatial design on a device).
- **What the test holds** (`lsa-af/tests/switch.rs`; 5.1, stereo and first-order Ambisonics
  sources, on headphones and on the speaker, at 480, 960 and 256 frames a call, the switch
  thrown by the level, by the source's eligibility and by the stereo toggle; each run beside
  the same signal spatial from the start and plain from the start):
  - spatial, value for value, until the call after the manager made the plain path's engine
    (held back for three calls in the test);
  - no step: the largest change from one sample to the next in the whole run stays the two
    renderings' own with what a straight line between them adds per sample (measured: 0.0055
    for 0.0056 on headphones, 0.0061 for 0.0061 on the speaker with a 5.1 source; a switch
    without a fade would be a step of up to 0.086 and 0.23 there);
  - the fade is a straight line over `FADE_S`: read off a constant on the LFE of a 5.1 source
    on headphones, which both paths only scale, the output is the two gains at the weights,
    sample by sample (the largest distance 1.5e-8), for 960 samples at 480 and 960 frames a
    call and 1024 at 256 (whole calls), with the spatial path's 5 samples of delay after it;
  - once the fade and the filters' tail are over (the engine's window: at most 2048 samples)
    the output is the plain rendering from the start, value for value, for three seconds (in
    which a stereo track on a stereo device leaves the plain bed's engine and plays without
    it), and after the way back the spatial one, value for value, to the end;
  - no allocator call in any of the mixer thread's calls.
- **What the fade does to the level in between.** The two renderings of one signal are summed
  at weights that add up to 1. Where they are the same signal the level stays; where they have
  nothing in common the sum is 3 dB quieter in the middle; it is never louder than the two
  renderings at those weights. Measured on noise of its own per channel, the switch thrown
  every half second for 40 s (the host; 480 frames a call), the energy in the fade's middle
  half (10 ms) against the two renderings' energies at the fade's weights, dB, to plain / to
  spatial:

  | | headphones, 5.1 | headphones, stereo | headphones, Ambisonics | the speaker, 5.1 | the speaker, stereo | the speaker, Ambisonics |
  |---|---|---|---|---|---|---|
  | the whole band | -2.56 / -2.80 | -2.53 / -2.80 | -3.02 / -3.19 | -2.27 / -3.07 | -2.23 / -3.06 | -2.06 / -3.26 |
  | 250 Hz | -0.45 / -0.41 | -0.49 / -0.52 | -0.03 / -1.10 | -2.03 / -3.00 | -2.16 / -2.95 | -0.87 / -4.78 |
  | 500 Hz | -0.81 / -0.96 | -1.02 / -1.22 | -0.62 / -1.59 | -4.83 / -6.54 | -4.96 / -6.57 | -3.05 / -7.36 |
  | 1 kHz | -2.75 / -2.74 | -3.58 / -3.64 | -2.47 / -3.40 | -1.23 / -1.87 | -1.19 / -1.79 | -0.95 / -2.40 |
  | 2 kHz | -4.24 / -4.63 | -4.66 / -5.38 | -5.48 / -5.78 | -2.19 / -2.76 | -2.02 / -2.76 | -2.01 / -2.88 |
  | 4 kHz | -2.75 / -2.99 | -1.83 / -2.21 | -2.46 / -2.34 | -2.37 / -3.03 | -2.30 / -3.05 | -2.43 / -2.91 |
  | 8 kHz | -2.62 / -2.69 | -2.54 / -2.61 | -3.94 / -3.95 | -2.16 / -3.18 | -2.21 / -3.06 | -2.01 / -3.35 |
  | 16 kHz | -2.81 / -3.18 | -2.69 / -3.13 | -3.43 / -3.33 | -2.24 / -2.99 | -2.18 / -2.99 | -1.96 / -3.26 |

  Eighth by eighth over the whole band the fade is between -0.02 and -3.81 dB (the test holds
  it below +0.1 and above -4.5). On headphones the two renderings are the same signal below
  1 kHz (within 1.6 dB) and unrelated above, and oppose each other around 2 kHz; on the speaker
  they oppose each other around 500 Hz. Octaves below 250 Hz are not in the table: an octave
  filter there answers no faster than the fade lasts.
- **Weights that keep the power were measured and not built.** With sqrt(w) and sqrt(1 - w)
  two signals with nothing in common keep their power through the fade. Put together from the
  same runs' two renderings (weighted at the outputs; the same construction with w and 1 - w
  is within 0.7 dB of the real fade in every cell above), the fade's middle half comes to:

  | | headphones, 5.1 | headphones, stereo | headphones, Ambisonics | the speaker, 5.1 | the speaker, stereo | the speaker, Ambisonics |
  |---|---|---|---|---|---|---|
  | the whole band | -0.02 / -0.02 | -0.01 / +0.01 | -0.50 / -0.49 | -0.00 / -0.01 | +0.04 / +0.01 | +0.03 / +0.00 |
  | 250 Hz | +2.18 / +2.30 | +2.06 / +2.20 | +2.28 / +1.90 | -0.40 / -0.57 | -0.53 / -0.62 | +0.28 / -1.45 |
  | 500 Hz | +1.87 / +1.95 | +1.60 / +1.69 | +1.78 / +1.52 | -3.85 / -4.62 | -4.02 / -4.81 | -2.22 / -4.09 |
  | 1 kHz | -0.24 / -0.04 | -1.20 / -1.14 | -0.22 / -0.55 | +1.10 / +1.26 | +1.20 / +1.36 | +1.15 / +1.05 |
  | 2 kHz | -2.09 / -2.14 | -2.74 / -2.95 | -3.57 / -3.63 | +0.08 / +0.24 | +0.27 / +0.29 | +0.23 / +0.23 |
  | 4 kHz | -0.26 / -0.25 | +0.75 / +0.69 | +0.22 / +0.37 | -0.07 / -0.08 | -0.04 / +0.01 | -0.05 / +0.01 |
  | 8 kHz | -0.03 / +0.06 | +0.08 / +0.14 | -1.54 / -1.41 | +0.01 / -0.03 | +0.05 / -0.01 | +0.02 / -0.05 |
  | 16 kHz | -0.33 / -0.41 | -0.26 / -0.31 | -0.88 / -0.73 | +0.05 / +0.05 | +0.08 / +0.08 | +0.08 / +0.06 |

  They hold the level over the whole band and are 1.5 to 2.3 dB louder than the two renderings
  at 250 and 500 Hz on headphones, where the renderings are the same signal; a signal both
  paths only scale (the LFE on headphones: the same gain on both) would be 3.0 dB louder in the
  fade's middle. That is level, and peak, that neither rendering has, added to the two engines'
  outputs after their limiters. The straight line never adds any (the test holds that), so it
  stays: the fade is 2.1 to 3.3 dB quiet over the whole band for its middle 10 ms.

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

- **A mix cycle runs every 20 ms with cold caches** (every 10 ms on a thread LSA mixes since
  2026-12-15; this was measured before). What a path costs there is mostly the code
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

## The mixer thread's kernels (2026-12-13 and 14, the fourth session)

The user's brief: "finish all pending in data oriented design so that they run efficiently
making use for specialized fused kernel for various inputs it has to handle." What that became
in the port (`lsa-af/src/kernels.rs`, `thread.rs`) and in the core, each step measured in the
bench on the phone (one Cortex-A55 at 2.1 GHz; figures: `docs/handoff.md`, "The metrics
record"):

| kernel | what it does | compiled per |
|---|---|---|
| `spread` | a source's interleaved frames into planar rows | one, two, three channels (a de-interleaving load); from four: four channels of four frames, per what a row takes (stored, added to, either by a mask) and per how many of the four are new |
| `spread_scan` | the same, and each row's granule bits and largest magnitude in the same pass | as `spread` |
| `fade` | a source that changes between spatial and plain, into both buses | a tile through `spread`, then each channel weighted |
| `direct` | a plain source's frames into the output's, each channel on its own output channel | the same frames (one run of samples); any other map |
| `pan1_stereo` | one channel onto a stereo output with a gain per side (a mono track) | - |
| `weave` | an engine's planar outputs into the output's frames | a stereo output; from four channels: four rows of four samples, the last group by how many are new |
| `peak` | the largest magnitude of a plain source's frames | - |

- **What a kernel is specialized by was measured, not assumed.** A `spread` instantiated per
  channel count (the 29 counts a source can have, its groups unrolled) took 6.3 us for 12
  channels of 480 frames, and 320 KB of code. The same loop with the count as a number in a
  register, one copy per (store, add, mixed) x (new channels in the last group): 5.5 us and a
  few KB. With those two given at run time as well: 9.3 us. So the kernels are compiled per
  what a row takes and per the last group's shape, and the channel count is the frames'
  stride. `lsa-bench kernels` prints each kernel's time per call.
- **Not kept: `dc zva` on the rows before they are written** (to spare the read for ownership
  of a cold line): 8.75 us against 8.83 for 12 cold rows; the core's own store prefetch does
  it.
- **Sources straight into the engine's history** (above): the bus rows (23 KB for a 7.1.4 bed
  of 480 frames) are no longer written and read back, and the core's scan of them and its
  copy into the ring are gone: 165.5 us a cycle became 160 (7.1.4 on headphones, 480 frames).
- **A plain track's call:** a stereo track alone 3.0 us became 2.1 (480 frames), a mono track
  3.4 became 1.8 (its samples go onto the stereo output with the pass-through's two gains,
  `pan1_stereo`, where they went through a bus), and with every cache level emptied before
  the call 10.2 and 11.5 us became 6.5: the masks, the engine at rest left alone, the matrix
  copy, the kernels.

In the core (the Linux repository; none of it is run by a PipeWire host: the plugin's output
is bit-identical to v3.0.7's):

- **A window is transformed where it lies.** The port's own forward transform reads its input
  without changing it, so a block's window is read in the input history (a copy only where it
  wraps around the ring's end), and the feeds' windows in the state's own buffer: 11 copies of
  4 KB a block gone.
- **The transform's last pass and its real-spectrum pass are one** (`fft::Plan::real2`,
  `real3`): where the complex transform ends in a pass of radix 2 or 3 (1024 and 1536 points:
  a 10 ms and a 20 ms cycle), each of that pass's points is read once and goes straight into
  the two or three pairs of bins it belongs to. Five passes over the data where there were
  six. With the windows in place: 177 us a cycle became 165.5 (headphones, 480 frames), 279
  became 258 at 960 frames, the speaker 210 became 201 and 340 became 331.
- **Tried and not kept: the products unit by unit** (the hand-off's "each input's products in
  one read of its spectrum"). Three forms, each bit-identical to the block by output, each
  measured on the phone against its 165.5 us: the whole block input by input (a unit's
  transforms into a scratch spectrum, its products at once: 167.6 us; the outputs' sums, the
  transform's buffers and tables, the scratch and the window are 60 KB live at once on a
  32 KB first-level cache); the transforms first and then each unit's products into both
  outputs from one read, with kernels of 10 and 12 streams (`cmac_1x2`, `cmac_2x2`: 167.7 to
  171.2 us); the same order with the existing kernels (167.7 us). None is outside what two
  runs of one build differ by (2 to 3 %), so the block stays as it was.
- **Tried and not kept: prefetching** the next input's window and a share of the filters'
  spectra into the second-level cache while an input is transformed: 161 us became 167 warm,
  168 became 177 with the core's own two cache levels emptied, 232 to 236 became 236 to 240
  with all three emptied.

**Memory: an engine's input history holds pages only for the inputs its sources may write**
(2026-12-14). The core keeps the last 32768 samples of every input: 4.6 MB for a Master's 35
positions, 8.4 MB for 64 channels, allocated and touched when an instance was made, whatever
its design read. Now a host's instance (`Instance::for_host`, `HostCalls`) allocates it
untouched, the thread's manager declares to each engine the inputs its attached sources may
write (`Inputs::declare`, from `ThreadShared::manage`: a track is attached when it is created,
before it plays), and those inputs' rings are made resident off the mixer thread
(`MADV_POPULATE_WRITE`), once a design reads the history at all. A ring that never carried
signal is never written (`History::new_untouched`). The clean copies of inputs that held a
sample that is not finite are sized for the thread's cycle, not for 8192 samples an input
(1.1 MB a Master). The bench process with its engines, 48 kHz, 480 frames: a 7.1.4 bed on
headphones 23.5 MB became 19.5, on the speaker 26.9 became 22.8; a stereo track alone (the
plain bed's engine of gains alone: no history) 16.9 became 11.4. No page fault in the timed
cycles, and the same times.

**Cold caches.** The bench's `--cold KB` empties the caches before every timed cycle (other
data written, other code run, then the output cleared and the slots written, as AudioFlinger
and AudioMixer do just before the call). With the core's own two levels emptied (512 KB) a
7.1.4 bed on headphones costs 168 us where it costs 161 warm; with the shared third level
emptied too (8192 KB) 230 to 236. The second figure moved little in this session (235 before,
230 after): what it pays for is the memory a cycle has to bring back (the windows, the
filters' spectra, the spectra's slots, the tables, the code: about 250 KB), which these
changes did not shrink. The measurement in audioserver (2026-12-14, the speaker twice and the
Bluetooth headset once: `docs/handoff.md`, "The metrics record") says a mix cycle there is the
all-cold one: the mixer thread executes 10 % fewer instructions for a bed than the build
before this session, in as many cycles to what two runs of one build differ by there (4 to
8 %); on the headset's thread a 7.1.4 track costs 575 thousand cycles a 10 ms cycle more than
a mono track (AudioMixer's eleven more channels included), where the bench has 336 thousand
warm and 483 thousand with every level emptied.

**A fixed call's filters end where they need to** (2026-12-14; the core's
`engine::fitted_cut`, `tail_point`, `cut_taps`, `Fir::new_for_cut`; the two designs that make
filters from an HRTF set measure them). A set's filters are as long as its worst direction
needs: 501 taps at 48 kHz for the default set, and 597 for the speaker's crosstalk filters (the
modelling delay on both sides). The positions a design uses end sooner. The design measures
each filter it built, to the tap where less than -40 dB of its energy is left (`hrtf::TAIL_DB`,
the rule the set's own length follows; for the headphones on each position's two ears, also
where the set holds their sums and differences), adds the fade-out, and hands the longest to
the filter set's builder; for a host's fixed call the builder cuts the filters to all the taps
the cheaper block holds, when there is one:

| the default set, 48 kHz | built | needs | 20 ms cycle (960) | 10 ms (480) | 4 ms (192) |
|---|---|---|---|---|---|
| the speaker's crosstalk filters | 597 | 482 | 577 taps, 1536 points (2048) | 545, one partition of 1024 (two) | 576, three partitions (four) |
| the headphones' filters, head not tracked | 501 | 349 | whole (1536 either way) | whole (768 points hold 289) | 384, two partitions (three) |

A tracked head's filters are replaced as it turns and are never cut; the plugin on Linux is
not called with a fixed length and renders every filter whole (its kernels stay bit for bit).

- What it saves (the bench on the phone, one A55 at 2.1 GHz, a 7.1.4 bed, median us of the
  LSA calls): the speaker 323 to 241 at 960 frames, 197 to 153 at 480, 105 to 93 at 192; the
  headphones 92 to 79 at 192. With every cache level emptied: 436 to 335, 279 to 226, 167 to
  152, 146 to 137. In AudioFlinger on the speaker the 7.1.4 bed's mixer thread went from 1082
  and 1152 thousand cycles per 20 ms (two runs) to 886.
- What it does to the output, measured for every path from a position to an output (the
  core's test `a_fixed_calls_cut_filters_stay_within_the_tail_limit`: an impulse on each
  position through the cut design and the whole one): the largest difference is -51.5 dB of
  a path's energy (the speaker, 20 ms), -43.7 dB (10 ms), -51.0 dB (4 ms), -41.0 dB (the
  headphones, 4 ms); the largest change of an octave's level 0.06, 0.21, 0.06 and 0.03 dB.
  The test holds -40 dB and a quarter of a decibel.
- **A cut has to keep the filter's sum.** Cutting alone left -53.3 dB over all of the worst
  path and lowered that path's 63 Hz octave by 1.0 dB and its 125 Hz octave by 0.3 dB: a
  tail is the slow end of a response, and what it holds of the filter's sum is the gain at
  0 Hz. The figure over the whole band did not show it; the octaves did. `cut_taps` puts
  what the cut took from the sum back as a smooth bump over the fade's taps.
- **Tried and not kept: a transform between 768 and 1024 points** for the headphones' 10 ms
  cycle (864 points, which hold the 349 taps; the port's own transform with three passes of
  radix 3): 158 and 160 us against 162 and 160 on 1024 points, 167 and 166 against 167 and
  169 with the core's two cache levels emptied. The passes of radix 3 cost what the fewer
  points save.
- **Asked for and refused by the measurement: the headphones' filters at 289 taps** (768
  points for a 10 ms cycle): 13 of the 62 filters need more than a 289-tap filter keeps
  whole; the worst holds -38.3 dB beyond tap 289.

## Object-based audio, taken in as it is (`objects.rs`, 2026-12-14)

The user, 2026-12-14: "The only object based audio codec is eac3-joc on this phone, rest are
fixed channel based, hence eac3-joc addon has to be updated with audioflinger to take provide
and take-in object based audio with zero-copy, little to no overhead. Ensure design is data
oriented so that it runs efficiently." and "Make use for specialized fused kernels."

A decoder of object-based audio hands over, per access unit, its objects as mono planes (each
object's samples one after the other) and the commits that say where each object is, how loud,
from which frame and over how many frames it gets there (`lsa_object_commit`: the layout of
OpenJOC's `openjoc_object_commit`). Nothing of it is rendered or encoded on the way, and the
port neither copies it nor passes over it a second time:

- **The take-in** (`lsa_objects_feed`, the mixer thread, before `lsa_render`): the pieces of the
  units this cycle plays (`lsa_object_segment`: where the planes lie in the decoder's memory,
  the first frame and how many; a cycle of 480 or 960 frames against units of 1536 is one or two
  pieces), the source's gain, and whether the objects take over from something that played in
  their place. It answers whether the cycle's render plays them (spatialization is on for the
  device and the engine is there): else the caller plays what it has in their place.
- **The engine** (`Role::Objects`, `engine.rs`): the core's Master Objects (`Sink::Objects`) in
  the device's mode, with 32 objects (`OBJECT_MAX`), made by the manager when an object source
  is attached (`lsa_objects_attach`). Its encoder takes the pieces as they are
  (`lsa_core::objects::Objects::set_pieces`, added to the core for this): the tile kernel
  (`objects::neon`) reads each object's tile where it lies, once, into the object's delay
  line, and writes the scene the engine renders in the same call. A tile that reaches from one
  piece into the next is gathered (64 samples); no other sample is copied. Under a head pose
  the turn goes into the objects' gains while they stand still (the core's `encode_turned`),
  else the scene is turned, as the Ambisonics path's.
- **Commits** are scheduled for their frame (`Objects::schedule`): taken at the first tile that
  starts there or later, so every whole tile stays one for the kernel (a move is at most 63
  frames late, never early). The encoder delays an object's audio by its interpolator (23
  frames at 48 kHz), so a commit is due that many frames after the frame it names. A piece
  that starts in a unit's middle (or after a gap) takes the unit's earlier commits at once. A
  bed channel's commit names its speaker, and it is where LSA has that speaker
  (`objects::speaker_place`).
- **The LFE** is one of the unit's planes, written by the decoder at the level it has in the
  scene's omnidirectional channel (-6 dB), and added there by the encoder as the tile is
  written. No turn changes that channel.
- **The source's gain** (its track's volume; the fade over `GAIN_S`, 20 ms, when the objects take
  over) is the engine's output gain (`Instance::set_output_gain`), applied in its output pass
  ahead of the limiter, where the beds have their headroom; `kernels::weave` then adds the
  rows into the output. Until 2026-12-15 it was taken behind the limiter, as the rows were
  written: the decoder's objects peak above full scale (its presentation gain, +17.5 dB), so
  they were limited at every volume. The beds never were: AudioMixer applies a track's volume
  before its slot. The objects take no headroom, so near full volume the limiter still acts.

One object source a thread. Passes over an object's samples from the decoder's unit to the
output: the encoder's (into the delay line), and the engine's own. No slot, no bus, no
AudioMixer.

What holds (`tests/objects.rs`, on the host and on the phone, 2026-12-14): on headphones an
object on the left is 12.0 dB louder in the left ear, and after a commit to the right 11.8 dB in
the right, in cycles of 480 and of 960 frames; a bed channel plays from its speaker; half the
gain is half the output, sample for sample; objects that take over come in from nothing; a
speaker's thread renders them; without spatialization or before the engine is there the feed
says so and nothing of the objects plays; the mixer thread's calls allocate nothing.

A commit comes from another process (the player's, through the track's sidecar): one with a
value that is no number is not taken, and gain, place and ramp are held inside what an object
can be (`objects.rs`, `controls`).

**Where the units come from** is the OpenJOC addon's (Graphene_Custom, `ENABLE_OPENJOC_SCENE`,
`scripts/patches/rom/openjoc-scene`; its `addons.conf` block describes it): the decoder
component writes the units behind the 5.1 PCM a player gets, the MediaCodec client makes that
PCM's address known to the audio client, `AudioTrack::write` puts the objects for the frames it
writes into the track's sidecar (shared memory indexed by the track's own frames), and
`LsaMixer::feedObjects` hands this port the planes where they lie there, with the commits of
the cycle's frames. The track's PCM is not mixed while its objects play.

**On the phone** (2026-12-14, the speaker, the tree's tenth build; `scripts/tests/openjoc-scene`
in Graphene_Custom): two Dolby Atmos clips play as objects from 1.2 s after an audioserver start
on (the engine is made then; the 5.1 PCM plays through the bed meanwhile), through a pause and a
seek, with no underrun. The mixer thread: 3093 thousand cycles and 1844 thousand instructions
per 20 ms, against 787 and 213 for the same clip as a 5.1 bed ("The metrics record" in
`docs/handoff.md`). (That thread mixed 20 ms at a time then. Since 2026-12-15 it mixes 10 ms
with its FastMixer, as every thread LSA mixes: "At the 10 ms cycle" in the next section has
the clip's cost there.) Its profile on the speaker (26 virtual speakers by crosstalk cancellation):
23 % in the forward transforms of the virtual speakers' feeds, 22 % in the scene's decode into
those feeds (`kernel::tile_portable`: 64 channels into 28 rows), 12 % in the object encoder
(`objects::neon`), 19 % in the engine's render and output, 4 % in copies.

Not built: a render of the objects straight into the device's feeds (an object's gains into
the virtual speakers' feeds instead of into 64 Ambisonics channels that are then decoded into
them; on headphones a filter pair an object), which that profile puts at about a third of the
mixer thread's cycles on the speaker. It is the core's (`render.rs`, `objects.rs`): a design
change has to find the new design's feeds with their history, and on headphones it is another
render than the scene's (its sound has to be measured against it).

## The object render's cost, measured as a state-space model (2026-12-14)

The user, 2026-12-14: "Audit, the object version's cost is higher than LSA's bed. Make use of
specialized fused kernels, SIMD/SIMT, alternate maths that produces bit-identical output, data
oriented designing, make use of async operations where possible, avoid standard locking and
dynamic memory allocations. Measure via dynamic state space modelling to for better analysis,
debugging and optimisation." and, the same day, a list of optimization areas for ARM64 with NEON
and x86-64 with AVX2 (below, "The areas of the user's list").

**The cycle.** The audit, the changes and the two tables that follow were taken at 960 frames a
cycle: the 20 ms the speaker's mixer thread had then. That is not LSA's cycle: the user had
decided "use 10 ms with fast mixer" on 2026-12-13, it had been applied to the Bluetooth
output's thread alone, and the user said so on 2026-12-15 ("why the fuck is it 20 ms cycle
again!!?"). Every mixer thread LSA mixes has a 10 ms cycle since (the ROM's lsa-mixer patch
0004); "At the 10 ms cycle" below has what that changes in this render and its figures. The
960-frame figures stay as the record of how the cost divides and of what each change did.

**The measurement** (the reading of "dynamic state space modelling" taken here: the renderer as a
dynamic system whose cost is a function of its state, identified from a trace):

- inputs u[k]: what mix cycle k is fed. `lsa-bench obj-spk` / `obj-hp` (`bench/src/objs.rs`) feed an
  object source as AudioFlinger does (the planes in a ring of a track buffer's length, one or two
  pieces a cycle, the cycle's commits) through a program of 26 segments over the state space: 0, 5
  or 8 bed channels, 0 to 16 objects, of which none, half or all move, committed every 96, 384 or
  1536 frames, with and without the LFE, silence between;
- state x[k]: what the stages work on in the cycle, counted by the core (`lsa_core::probe`, the
  cargo feature `probe`: without it the calls are empty and nothing of it is in a build): tiles,
  object-tiles looked at / written to a delay line / encoded / given new gains, scene channels that
  carry signal, gain terms, forward transforms, filter pairs, window samples moved, sets rendered;
- outputs y[k]: per stage (the port's hand-over, the encoder, the scene's turn, the input pass,
  the gain matrix, the filters' input side and output side, the output pass) the rendering
  thread's cycles and instructions and two more PMU events (`--events`: cache refills, TLB
  refills), read at the stage's end (`perf_event_open`, a counter an event: a group does not
  count on this phone, whose kernel holds counters of its own; a cycle in which a counter lost time
  is marked and not used);
- the model: y_s[k] = c_s[k] . phi_s(x[k]) + v[k] with the coefficients a random walk, per stage
  and counter: least squares for the start, then a Kalman filter over the cycles
  (`bench/ssm.py`). It prints the state's trajectory per segment and how long it takes to settle,
  what a unit of state costs with its uncertainty and its drift, each segment's cost by stage
  (model and measured), and the cycles whose cost the state does not explain;
- the output's hash (FNV-1a over every output sample's bits) is printed by every run: two
  builds that render the same samples print the same hash.

**The audit** (Cortex-A55 at 2.1 GHz, 960 frames a cycle, the speaker's design: 26 virtual
speakers by crosstalk cancellation; before any change). Instructions are explained by the state to
93 to 100 % per stage. Thousands of cycles a 20 ms cycle:

| state | encoder | input pass | gain matrix | filters in | filters out | all |
|---|---|---|---|---|---|---|
| silence | 198 | 118 | 15 | 3 | 6 | 359 |
| 5 bed channels | 777 | 183 | 957 | 876 | 435 | 3291 |
| 5 bed channels, 1 object | 767 | 216 | 1786 | 819 | 405 | 4042 |
| 5 bed channels, 11 objects of which 7 move, LFE | 1761 | 217 | 1781 | 831 | 410 | 5055 |
| 5 bed channels, 16 objects that all move, LFE | 2496 | 235 | 1800 | 893 | 439 | 5946 |

What a unit of state cost: a forward transform (1536 points) 30.5 thousand cycles, 26 of them a
cycle whatever plays; a filter pair 8.1 thousand, 52 of them; a gain term over a tile (64
products) 74 cycles, 24,360 of them a cycle once an object is off the horizontal plane (64 scene
channels into 26 feeds and 2 outputs; 13,680 with a bed alone, whose 28 harmonics that are odd
in height stay silent); an object that plays 3.4 thousand a tile, one that moves 4.1 thousand
more; and 410 thousand cycles (293 thousand instructions) a cycle for looking at all 32 objects
in every tile, playing or not.

So the bed is cheaper because it is less work, not because the object path wastes most of what
it spends: a 5.1 bed on this design transforms 2 feeds and mixes 5 inputs; one object anywhere
fills all 64 scene channels, all 26 feeds and both outputs. What was waste, by the counters:
- the gain matrix took 77 thousand first-level TLB refills a cycle (of 96 thousand in all) and
  6.9 thousand second-level ones: the scene's 64 rows lie 8 pages apart, the history's 32;
- the input pass copied and scanned the scene a second time (the encoder had just written it);
- every object was looked at and its state recomputed in every tile, silent or not fed at all.

**What was changed** (the core, `/mnt/User_data/Linux-Spatial-Audio/core`; all of it leaves every
output sample's bits as they were: the hashes of 960- and 480-frame cycles on the speaker and on
headphones with the head moving, still and turned are the baseline's on the phone and on the
host, and the Linux plugin's output is bit for bit v3.0.7's, both kernels):

- **A tile-major scene** (`render.rs`, `scene_tm`; for a host that says how long its calls are):
  the encoder writes each tile's 64 channels side by side (16 KB, four pages) and the feed matrix
  reads them there.
- **A register-blocked gain kernel for aarch64** (`kernel::tile_blocked`): four samples of an
  input are loaded once for a group of up to eight outputs whose sums are the registers, the
  input's gains for the group multiply by element. The plan's outputs are grouped by the inputs
  they take, so every sum is the plan's own, term by term in its order. Alone on the A55: 39.0
  cycles a term against 65.3 (the plain kernel over rows); on the A78 8.7 against 16.4. Over rows
  it is no faster in the engine (four samples of every row is every page again), so the plain
  kernel stays for those.
- **The scene straight into the history** (`Objects::set_scan`, `fused::accept_written`): each
  tile goes from the tile-major copy into the history's rings and is scanned on the way; the
  input pass neither copies nor reads the scene. A tile of silence costs a test a channel.
- **Objects at rest and asleep** (`objects.rs`): an object whose ramp and glide are over is not
  recomputed tile after tile; one that is silent past everything of it that plays is only looked
  at (not even that when the host's pieces do not hold it), until it carries signal or is
  committed again.
- **The history's rings a page further apart on aarch64**, so each has a TLB set of its own.

**After** (the same phone, the same program; the time of the LSA calls per 20 ms cycle, median
of three runs each, the little core at 2.1 GHz and a middle one at 2.5 GHz):

| state | A55 before | A55 after | | A78 before | A78 after | |
|---|---|---|---|---|---|---|
| silence | 170 us | 137 us | 0.81 | 51 us | 44 us | 0.87 |
| 5 bed channels | 1509 | 1356 | 0.90 | 337 | 290 | 0.86 |
| 5 bed channels, 1 object, LFE | 2024 | 1710 | 0.84 | 443 | 343 | 0.77 |
| 5 bed, 11 objects at rest, LFE | 2189 | 1734 | 0.79 | 483 | 388 | 0.80 |
| 5 bed, 11 objects of which 7 move, LFE | 2501 | 2295 | 0.92 | 561 | 467 | 0.83 |
| 5 bed, 16 objects that all move, LFE | 2736 | 2582 | 0.94 | 641 | 548 | 0.86 |

With every cycle started on cold caches (the bench's `--cold 8192`, as a mix cycle starts in
audioserver) the A55's ratios are 0.73 (silence) to 0.90 (16 objects that move), 0.88 for a bed
alone and for 11 objects of which 7 move. In AudioFlinger itself, one run a build with a clip
from the phone, the mixer thread's 3000 thousand cycles against 3093 are inside what two runs
differ by (the bed's rows of the same two runs differ by more): the bench is what resolves it.

By stage, the same measuring binary with the scene as rows and tile-major, means over the
program on the A55 (thousands of cycles): the gain matrix 1570 to 1090, the input pass 210 to
13, the encoder 1305 to 1500 (it now scans and stores the scene into the history), all 4380 to
3930. First-level TLB refills a cycle 96 thousand to 7 thousand, second-level 7.3 thousand to
2.0 thousand. On the host (x86-64, the compiler's SSE2 code, the same instructions) the gain
matrix 514 to 392 thousand cycles and all 1300 to 1182: the layout alone.

**At the 10 ms cycle** (2026-12-15; 480 frames at 48 kHz, what every thread LSA mixes runs).
A 480-frame call is not half a 960-frame one:

- It is 7 tiles and 32 samples. The encoder computes an object's state and gains per tile, so
  it does 8 tiles' work for 7.5 tiles of samples, and the last 32 samples took the portable
  loops everywhere: in the encoder a scalar sum per channel, object and sample (the whole
  tiles have the NEON kernel), in the feed matrix `kernel::part` (the whole tiles the blocked
  kernel), in the tile-major copy a scan over slices of unknown length.
- Its block is 480 frames: a feed's forward transform is 1024 points per 480 frames where the
  20 ms block has 1536 per 960 (24 thousand cycles each on the A55 against 36: a third more
  per frame), and its filter is two partitions either way.
- What a cycle costs once is paid twice for the same audio.

The half tile now has kernels of its own, on aarch64 (x86-64 compiles what it compiled):
`objects::neon::part` sums it with the portable loop's own operations in its order (per
sample `0`, then `x (g0 + dg ramp)` of every object in turn, a product and a sum each, none
fused; then the channel added in), four samples of up to 16 objects in registers and two
channels side by side, since each sum waits for the one before it and the core runs in order;
`kernel::part_compact` walks the plan's groups as the blocked kernel does for the samples in
fours; a tile of one granule is scanned as a fixed 32 samples. The bits are the portable
paths': tested per sample on the phone (`a_tile_that_is_not_whole_is_the_portable_sum`,
`a_partial_tile_of_inputs_together_is_parts`), and the bench's eight hashes are the baseline's.

The time of the LSA calls per 10 ms cycle (the phone, the same program at 480 frames; the
baseline, the build tuned at 960 frames, and the build with the half tile's kernels in turn;
median of three runs on the little core at 2.1 GHz and of two on a middle one at 2.5 GHz, and
of two with every cycle started on cold caches, `--cold 8192`):

| state | A55: before | tuned at 960 | now | | A55, cold caches: before | tuned at 960 | now | | A78: before | tuned at 960 | now | |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| silence | 94 us | 73 | 74 | 0.79 | 142 us | 115 | 121 | 0.85 | 23.6 us | 18.9 | 19.3 | 0.82 |
| 5 bed channels | 929 | 904 | 882 | 0.95 | 1191 | 1090 | 1068 | 0.90 | 203 | 191 | 192 | 0.95 |
| 5 bed channels, 1 object, LFE | 1236 | 1100 | 970 | 0.78 | 1461 | 1268 | 1205 | 0.82 | 255 | 221 | 207 | 0.81 |
| 5 bed, 11 objects at rest, LFE | 1263 | 1089 | 995 | 0.79 | 1522 | 1334 | 1228 | 0.81 | 280 | 236 | 225 | 0.80 |
| 5 bed, 11 objects of which 7 move, LFE | 1422 | 1291 | 1158 | 0.81 | 1665 | 1497 | 1416 | 0.85 | 318 | 273 | 264 | 0.83 |
| 5 bed, 16 objects that all move, LFE | 1626 | 1471 | 1352 | 0.83 | 1962 | 1760 | 1615 | 0.82 | 363 | 318 | 308 | 0.85 |

Over the program's 26 states: 0.78 to 0.95 on the A55, 0.81 to 0.90 with cold caches, 0.79 to
0.95 on the A78 (a warm run on the A55 shifts by up to 10 % from run to run, a cold one by
under 2 %). By stage on the A55, 11 objects of which 7 move, thousands of cycles per 10 ms
cycle: the encoder 1041, the gain matrix 690, the 26 forward transforms 612, the 52 filter
pairs 275, everything else 40: 2.66 million (2.68 and 2.96 million in two runs of the build
tuned at 960, its encoder 1160 and 1207).

In AudioFlinger, the phone's clip as objects on the speaker (the ROM's twelfth build, one run):
the mixer thread spends 1970 thousand cycles and 1080 thousand instructions per 10 ms cycle,
its FastMixer 172; the same clip as a 5.1 bed 400 and 148. The build before, on the 20 ms
cycle, spent 1500 and 914 on the same 10 ms of audio (266 and 113 for the bed): the 10 ms
cycle costs the thread about a third more cycles for the objects and half as much again for
the bed, for the reasons above, and what LSA renders is heard 10 ms later instead of 20.

**What is left** is the work itself. At the 10 ms cycle, on the A55 with 11 objects of which 7
move (2.66 million cycles a cycle): the encoder 39 %, the gain matrix 26 %, the forward
transforms 23 %, the filter pairs 10 %; a transform of another size or a tile phase carried
from call to call would give other bits. At 960 frames, on the A55, with 11 objects of which
7 move (4.5 million cycles a 20 ms cycle): the encoder 42 % (3.0 thousand cycles for an object that plays in a tile,
5.3 thousand more when one moves: its 64 harmonics again, and a second sum for every object of
the tile), the gain matrix 26 % (48 cycles a term in the engine), the 26 forward transforms
19 %, the 52 filter pairs 10 %. With a bed alone (2.8 million): 29, 25, 29 and 15 %. Less of it
needs other sums: an object's gains taken straight into the feeds (no 64-channel scene between)
would leave the matrix out and shorten the encoder, and differs from today's output by
rounding; it is not done (the user: "alternate maths that produces bit-identical output").

**The areas of the user's list**, each as it stands in this renderer:

- Approximations (Remez, minimax, Padé, Chebyshev, Horner), reciprocal and inverse square root
  estimates, fixed point, `-ffast-math`: each changes output bits. The render call evaluates no
  transcendental function per sample; per moved object and tile it evaluates 64 harmonics from
  the direction's sines and cosines, which on aarch64 come from the place by divisions and a
  root, not from angles (`ShFast::eval_scaled`). Not changed.
- FMA: the aarch64 kernels and the x86 `intrinsics` kernel use it; the new kernel's products are
  the same fused multiply-adds in the same order.
- Filter and oscillator topologies: the object path on the phone runs no recursive filter (no
  distance effects, no bass stage in this design) and no oscillator.
- Non-uniform partitioned convolution, FFT: the engine is one, with one partition for a host's
  fixed call; the forward transform on aarch64 is the hand-written radix-4 one of 2026-12-12.
- Kernel and loop fusion, cache residency, register blocking, planar buffers: the changes above.
  Cache-line alignment and false sharing: the audio client's registry (below) has a slot to its
  own cache lines.
- Subnormal numbers: flush-to-zero is set for every render call since the port began
  (`render::DenormalGuard`: FPCR.FZ, on x86 FTZ and DAZ). What it guards against, measured with
  the gain kernel alone (`lsa-bench matrix`): on the host 1888 cycles a term with every product
  subnormal against 16.8, 138 with one sample in 64; on the A55 and the A78 no difference.
- Lock-free structures, no allocation: the mixer thread's object path takes no lock and
  allocates nothing (the port's test counts allocator calls); the audio client's registry in the
  player's process no longer takes a mutex or uses heap containers (Graphene_Custom's
  `openjoc-scene` patches: two fixed tables, slots claimed by compare-and-swap, a buffer pinned
  while a write reads it); the commit ring between the player and the mixer is single-writer,
  single-reader with atomics.
- Ahead-of-time against just-in-time: the kernels are precompiled per count and flag and picked
  by table; nothing is compiled while audio plays.
- Async: what an object source needs off the mixer thread is already there (the engine is made
  by the manager thread, the planes are copied by the player's thread). The mixer thread's own
  work in a 10 ms cycle is 14 % of a little core at its highest clock in the heaviest state
  measured (1352 us, 16 objects that all move; 3 % of a middle one): no stage was moved to
  another thread.
- AVX2: the x86 object path keeps its sums (the Linux plugin's output is checked bit for bit);
  what the layout gives it is measured above. An AVX2 encoder kernel shaped like the NEON one
  sums in another order and was not written.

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
int32_t     lsa_objects_attach(lsa_thread *);   /* an object source: one a thread */
void        lsa_objects_detach(lsa_thread *);
```

**Mixer thread** (never allocates, frees, locks, logs or does I/O; a futex wake of the manager):
```c
void     lsa_source_detach(lsa_thread *, int32_t source);  /* AudioMixer no longer writes it */
void     lsa_source_flags(lsa_thread *, int32_t source, uint32_t flags);
int32_t  lsa_objects_feed(lsa_thread *, const lsa_object_segment *segments, uint32_t n,
                          float gain, int32_t fade);  /* before lsa_render; 1: the render plays them */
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
void    lsa_set_hinge_angle(float radians);    /* 0 closed, pi flat open: kept and reported */
void    lsa_set_fold_state(int32_t folded);    /* kept and reported */
void    lsa_set_device_mode(uint32_t device_type, int32_t mode);  /* audioserver's table, by type */
void    lsa_set_stereo(int32_t on);
int32_t lsa_set_parameter(uint32_t key, const uint8_t *value, size_t len);
int64_t lsa_get_parameter(uint32_t key, const uint8_t *value, size_t len, uint8_t *out, size_t cap);
int64_t lsa_get_status(char *out, size_t cap);
```

**The framework's own messages** (system_server's SpatializerHelper, through
`ISpatializer.setParameter`, which the native Spatializer hands to `lsa_set_parameter` like every
key; they set the control block at once, with no mailbox and no file):
- `LSA_KEY_DEVICE_MODE` (0x4C534110): u32 device type (`audio_devices_t`), i32 mode
  (`LSA_MODE_*`, or -1 for none): the mode of the device media plays on as the framework knows
  it. A device type has two modes: audioserver's own by device type (`lsa_set_device_mode`, at
  every routing update) and this one, which stands above it while it is set (the framework
  knows what kind of device a Bluetooth device is: a loudspeaker is transaural whatever its
  type says). The generation counts a change of the mode in force only, so the two writers do
  not have designs made again in turn (`control.rs`: `DeviceMode`).
- `LSA_KEY_STEREO` (0x4C534111): one byte, 0 or 1: the stereo toggle (as `lsa_set_stereo`,
  which has no native caller).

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
- `tests/objects.rs` (2026-12-14; "Object-based audio, taken in as it is"): an object source
  through a thread on headphones and a speaker; where an object is heard, a bed channel's
  speaker, the gain and the fade, the feed's answer, zero allocator calls.
- `tests/switch.rs` (2026-12-14; "The switch between spatial and plain"): a switch waits for
  its engine, crossfades in a straight line over `FADE_S` without a step, ends in the other
  rendering value for value, and allocates nothing; the level through the fade (asserted over
  the whole band; `--ignored` prints it per octave).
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

## The settings page (2026-12-15)

The Linux app as Settings > Sound & vibration > Audio > Spatial Audio (the user: "port the linux
spatial audio app as rust based with android's native Material You theme ... full fleged as linux
with option for headphone, speaker and passthrough. For now, only leave out EQ"; asked and
answered: Rust logic with Settings' own widgets, through JNI; the objects and their distances
left out, because nothing on the phone plays into Master Objects but a decoder, whose positions
have no size in metres and whose distances the engine does not use).

- **The logic is `app/` (`lsa-settings`), without dependencies.** It compiles in the Linux
  project's own `control/` files (`ini`, `lists`, `fmt`, `layouts`, the GUI's `model` and
  `view3d`) and the core's `config`, `eq` and `positions`, through the links `src/linux_control`
  and `src/linux_core`, and `lsa-af`'s `devices` through `src/engine`. Links and not paths with
  `..`: Soong reaches `src` through a link of its own, its check compares the cleaned names of
  the files rustc read with the module's list, and ninja would never find a cleaned `..` path.
- **`jni/lib.rs`** is compiled by the ROM only (the tree's `jni` crate, 0.22). The ROM builds
  Rust for the device with panic=abort: a misuse is an error that becomes a Java exception, and
  `tests/page.rs` puts garbled input through everything the page calls.
- **A page is a `Session`**: all devices (`[global]`) or a device's section, the Linux GUI's
  model. The Linux window holds edits until Apply; here the page commits after every change, the
  changed lines merged into the text as it is (`ini::apply_edits`). The warning about pairs that
  no longer mirror is therefore against the standard directions, not the applied layout.
- **The device's facts** come from the status text (`LSA_KEY_STATUS`), whose thread line has
  `type` for it: what `mode = auto` means there, whatever mode is in force. A connected device no
  thread plays into is taken as stereo.
- **Traffic:** `LSA_KEY_GET` settings.ini, `LSA_KEY_PUT` in pieces of 64 KB (again on -EAGAIN),
  `LSA_KEY_COMMIT`, through `Spatializer.setEffectParameter` and `getEffectParameter`.
- **In Settings** (`com.android.settings.notification.spatialaudio`): `LsaEngine` makes every call
  on a thread of its own, because the spatializer's queries share one lock in system_server with
  the calls that write the settings; a page never shows what was read before its last change, and
  an engine that does not answer is asked again every 2 s while a page is up. `LsaScopeViewModel`
  keeps a page's session, its 3D view and an import over a rotation. `LsaChannel` is the protocol.
- **The 3D view is pinned** above the list of the speakers' values (the user, 2026-12-15), in the
  header `SettingsPreferenceFragment` has for that, at most 0.4 of the window high; its card clips
  it, because a scene zoomed in is larger. A tap on a speaker selects it: the nearest to the eye
  within 28 dp, as `scene.rs` takes it for a drag, and the list scrolls to its values.
- **An imported SOFA file** goes to `sofa/<name>-<hash>.sofa` (the engine keeps a set by its
  path), and is deleted when no section names it any more; so is the `.part` of an import that
  failed or was left.
- **A mode has no effect while spatial audio is off for the device** (the level is NONE: the
  plain path), so a device's page has the framework's switch. The framework has one switch for
  each Bluetooth device and hearing aid, one for all other headphones and one for all other
  loudspeakers (`getCanonicalDeviceType`); the page says when a switch is shared.
- **Off is pass-through** (the user, 2026-12-15: "the bluetooth settings page for per-device also
  have toggle for enable/disable spatial audio, hence that has to work as passthrough"). That
  toggle and the page's are the framework's one switch. With it off the level is NONE, every
  source plays on the plain roles, and those are the device's configuration with
  `mode = passthrough` (`engine::config_for`). The pages say so: the device's summary and
  "Renders" are Pass-through, whatever mode is set, and the set mode stays for when it is on.
