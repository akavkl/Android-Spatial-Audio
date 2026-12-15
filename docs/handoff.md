# Hand-off: LSA as Android's mixer (state at 2026-12-15, after the fifth session: hinge and fold and the switch test are done and verified; the three ROM addons for stock's allocations, every route and the stereo toggle are written, staged and compiled, their audioserver side run on the phone's speaker; OpenJOC's objects reach LSA on the phone, run from a bind mount with clips from the phone, 0 underruns; every mixer thread LSA mixes now runs a 10 ms cycle with its FastMixer (the user's decision of 2026-12-13, applied to every thread on 2026-12-15), built and run on the phone; on a Bluetooth headset against stock spatializing (stock in every row, head tracking off and on with a virtual head tracker), the clip's objects cost 0.73 and 0.71 times stock's 5.1 in audioserver and the audio HAL together and its 5.1 bed 0.31 to 0.42 times; the object render was audited by a state-space model of its cost and is 5 to 22 % cheaper per 10 ms cycle in the bench without changing an output bit, what is left of its cost is arithmetic; committed on 2026-12-15 and tagged (this repository `v0.1.0`, the Linux repository `v3.0.8`; the OpenJOC fork committed), nothing pushed, nothing flashed; "Start here" has what is left)

Phases A and B of the approved plan are done. Phase C's first addon (`ENABLE_LSA_MIXER`) is
about half written and runs on the phone from a bind-mounted audioserver; C2, C3, C4 and D are
not started; nothing has been flashed and nobody has listened to any of it. **Against stock
on a Bluetooth headset, with stock's spatial audio counted where it runs (the audio HAL's
process), a spatialized bed costs 0.38 to 0.47 times stock's cycles and a plain track 1.05 to
1.18 times** (the sixth build, stock and LSA back to back, 2026-12-14, run `HsMsHP`: "The
metrics record"). Every earlier stock figure for a spatialized track counted audioserver's
threads alone and left stock's spatializer out; the ratios this file had from them (1.14 to
1.79 times stock) are not a comparison with stock's spatial audio. On the phone's speaker
stock has no spatial audio (it folds 5.1 and 7.1.4 to stereo), so a bed there has no stock
baseline; plain tracks there cost 1.02 to 1.11 times stock (both processes counted, the
seventh build, run `1VrHbu`). The three
repositories were committed on 2026-12-15 (the user: "tag and commit"), with the fourth and
the fifth session's work: this one tagged `v0.1.0`, the Linux repository `v3.0.8`
(`e6ab695e85aa`), the OpenJOC fork `e1e016c8f080` without a tag. None is pushed.
Graphene_Custom is not a git repository. **Since 2026-12-15 the five addon switches of this work are
on in Graphene_Custom's `addons.conf`** (the user: "Now I will build and test, enable the
required flags"): `ENABLE_LSA_MIXER`, `ENABLE_MIXER_RT_NOALLOC`,
`ENABLE_SPATIALIZER_ALL_ROUTES`, `ENABLE_STEREO_SPATIALIZATION_TOGGLE` and
`ENABLE_OPENJOC_SCENE`, the combination the twelfth build was staged and compiled with
(what they need was on already: `ENABLE_OPENJOC_EAC3`, `ENABLE_OPENJOC_SPATIALIZER_51`,
`ENABLE_EAC3_JOC`); `scripts/build.sh`'s own reading of the file accepts it (`load_addons`,
`check_addon_conflicts`). The build, the signing, the flash and the listening are the
user's. Where this file says further down that a switch is 0, it describes that day.

## The sixth session (2026-12-15): the settings page

The phone runs the user's build 2026121507 with the five addons on (seen over adb, read only: the
engine answers, 82416 mix cycles of a track played as objects; a Bluetooth loudspeaker comes out
as `speakers`, its spatial audio switch off).

Written: the Linux app as Settings' Spatial Audio page (`docs/design.md`, "The settings page").
Here: `app/`, and `type` on the status's thread line (`lsa-af/src/lib.rs`). In Graphene_Custom:
`scripts/patches/rom/lsa-mixer/packages/apps/Settings/0001`, the stereo switch moved onto that
page (`stereo-spatialization-toggle/packages/apps/Settings/0001`), `scripts/overlay/lsa_settings`,
`stage_lsa`, `addons.conf`. The Linux repository is unchanged: the files the page needs had no
PipeWire in them, so the split of `control/` waits for the adb commands.

Checked on the PC: `cargo test -p lsa-settings`; the JNI library built against the tree's `jni`
crate and called from a JVM (`-Xcheck:jni`, panic=abort); the Java compiled against the last
build's classes; the resources through aapt2; both patches re-applied to the tree in build order.

The Settings side was then audited and refactored (the user: frontend only, no Rust): the calls
off the main thread, a page that outlives a rotation, an engine that goes and comes back, partial
imports deleted, the 3D view in landscape, accessibility; unit tests in Settings' robotests. It
ran on the PC with the Rust library against a simulated audioserver.

**Compiled in the tree** on 2026-12-15 (`m Settings liblsa_settings_jni audioserver`, integrated by
`build.sh`: 312 steps, no error; R8 kept the pages and the native names, the library exports
every function declared).

### On the phone (2026-12-15, the user: "test on phone")

Settings and audioserver bind-mounted over build 2026121507's, on a Bluetooth loudspeaker (A2DP,
category speaker), dark theme; the settings read back from settings.ini or from
`dumpsys media.audio_flinger`:
- The device's switch (level 1), the four modes, a mode for all devices followed by the
  loudspeaker, the device's own mode over it and its reset.
- Latency (999 refused, 20 ms: 960 samples more), LFE gain, a speaker's azimuth, distance, level (-6 dB in
  `speaker_correction`) and crossover (80 Hz in `bass`), the four resets in the menu.
- Virtual speakers: none, SL and SR chosen (crosstalk cancellation on FL/FR), reset.
- HRTF: a file that is no SOFA file refused with a message, MIT KEMAR imported and named by the
  device's section, and deleted again by the reset.
- The 3D view: a shaky tap moves nothing, a drag sets direction and distance and the warning
  about the pair, a drag elsewhere turns it, a double tap resets it, a rotation keeps it.
- The status page. "Spatialize stereo" in its new place: the engine's `stereo` follows it.

Found there and fixed in the Settings patch: the number dialog's theme, two rows that looked for
their view by an id the row's root had lost, a device's page titled "Spatial audio". Fixed in the
liquid-glass addon (`LiquidGlassControls.kt`): it took the background of buttons in a
`MaterialButtonGroup`, whose shape the group then sets, and the page crashed.

The user then asked: "The 3D view, making it pinned to top. Add feature to select from the 3D
view and jump to the same selected speaker." The view is in Settings' pinned header, above the
list; a tap on a speaker rings it and scrolls the list to its values. Tried on the phone too, upright
and in landscape (where the scene was painted outside its card: the card clips it now).

The user then: "the bluetooth settings page for per-device also have toggle for enable/disable
spatial audio, hence that has to work as passthrough." It is the framework's one switch, the same
as on our pages, and the engine already passed everything through with it off; the pages said
"Auto · Speakers" all the same. They say Pass-through now (`docs/design.md`, "Off is
pass-through"). Seen on the phone's speaker with a 5.1 track: off, the plain bed plays with
`mode=passthrough`; on, the spatial bed again. Then with the toggle on the loudspeaker's Bluetooth
page (shown for a connected device only), same track: on, level 1 and the spatial bed in
`speakers`; off, level 0 and the plain bed in `passthrough`, and our list and page say
Pass-through. With the new Settings on an audioserver from before `type` was on the status's
thread line, Auto is named by the device's type alone ("Auto · Headphones" for this loudspeaker):
the two are flashed together.

The phone was put back: the audioserver it ran before (the `KEEP=1` one), its own Settings, the
loudspeaker's switch off, no settings.ini.

To run a new Settings without a flash: the package manager keeps the resource ids it read at
boot, so the id of `xml/network_security_config` has to be the flashed build's in the APK that is
mounted (swapped in `resources.arsc`), or Settings crashes as it starts.

Left:
- A flash. Not tried on the phone: the pinch, Elevation typed in, light theme, wired headphones, a
  device with more than two speakers, Settings' robotests through atest.
- The EQ's page (the user left it out for now) and the adb commands (decided 2026-12-12).

## Start here (after the fifth session, 2026-12-14): what is left of the five items

The fifth session worked from the brief below ("The five items as briefed"). "The fifth
session" further down has what it did, item by item, with the figures. What is left:

1. **Stock's allocations (`ENABLE_MIXER_RT_NOALLOC`)**: written, staged, compiled with LSA
   on, run on the phone's speaker from a bind mount (the run `QumNzE` and the profile, "The
   metrics record"): no sample under an allocator function on LSA's mixer threads, its
   FastMixer or the HAL's writer. Left: the same profile on the Bluetooth headset's thread,
   where the recorded profile of before is (the user chose the speaker for this run; stock's
   profile of the day landed on the headset, which connected between the two sides); the
   patch without LSA (stage with `ENABLE_LSA_MIXER=0 ENABLE_MIXER_RT_NOALLOC=1`: it is written
   on the tree without LSA, not compiled that way); a count where the profile samples (the
   phone's kernel has uprobe events built in, but tracefs is empty under its lockdown,
   confidentiality: the plan's uprobe audit through tracefs is not available without a
   kernel or boot change; the perf `uprobe` event source exists and was not tried).
   **The patch changes `AudioMixerBase`'s layout**: a bind-mount test has to mount
   `libaudioflinger_fastpath.so` with `libaudioprocessing.so` (the test does now; "Gotchas
   met" has what happened when it did not).
2. **All routes (`ENABLE_SPATIALIZER_ALL_ROUTES`)**: written, staged, compiled; audioserver's
   side ran from the bind mount with nothing wrong, its new rows not shown (no earpiece, USB
   or hearing-aid output was open). The Java side needs a flash (the plan's V-D routes). One
   reading to confirm with the user: a Bluetooth device's category gives its mode only for
   "speaker" (transaural), as the plan names it; every other category (car kit, receiver,
   watch, hearing aid, glasses, other) keeps its type's mode and is no longer refused, so a
   car kit is spatialized as headphones until its switch is off.
3. **The stereo toggle (`ENABLE_STEREO_SPATIALIZATION_TOGGLE`)**: written, staged, compiled;
   from the bind mount the Spatializer lists stereo and reports the switch as off (the
   property is not set). The switch needs a flash to try (system_server and Settings). When
   it works, say to the user in one line that a spatialized stereo track leaving the fast
   path is the mixer addon's own remaining work (C1), not done.
4. **OpenJOC as object-based audio: built end to end and run on the phone; what is left is the
   render's cost and what needs a flash.** The user, 2026-12-14, in order: "why the fuck did
   you fucking make it render as 7.1.4"; "MAKE OPENJOC WORK AS OBJECT BASED ... THE CORE OF
   LINUX SPATIAL AUDIO DOES TAKE OBJECT BASED AUDIO. FUCKING CHECK CORRECTLY."; "make it work
   on the phone, do all \"not done\""; **"The only object based audio codec is eac3-joc on
   this phone, rest are fixed channel based, hence eac3-joc addon has to be updated with
   audioflinger to take provide and take-in object based audio with zero-copy, little to no
   overhead. Ensure design is data oriented so that it runs efficiently."**; **"Make use for
   specialized fused kernels."**; "I told you to finish all ... The phone has sample clips for
   testing". So: no speaker render (7.1.4, 9.1.6), no Ambisonics track through AudioMixer, no
   encoding in the decoder. The objects go from the decoder to LSA as they are.
   - **Provide (the fork; its `FORK.md`):** the speaker layout `objects` (C ABI 1.11, in every
     build): 25 planar channels (8 bed channels, 16 JOC objects, the LFE) and each frame's
     commits. Its bed planes are the decoder's own 5.1 render of the core bed (7.2e-8 apart at
     most in the ROM's build of the library: `tests/objects.rs`).
   - **Take in (this repository; `docs/design.md`, "Object-based audio, taken in as it is"):**
     `lsa_objects_attach` / `lsa_objects_feed`, `Role::Objects` (the core's Master Objects),
     the source's gain ahead of the engine's limiter (`Instance::set_output_gain`; behind it
     until 2026-12-15); the core's encoder reads the planes where they lie
     (`Objects::set_pieces`, `schedule`). A commit with a value that is no number is not taken.
   - **Between the two (Graphene_Custom, `ENABLE_OPENJOC_SCENE`: three patches in
     `scripts/patches/rom/openjoc-scene/frameworks/av`, applied after LSA's; `addons.conf`'s
     block describes them):** the component writes the units behind its 5.1 PCM; CCodec gives
     the player the PCM alone and makes its address known to the audio client;
     `AudioTrack::write` puts the objects for the frames it writes into the track's sidecar
     (shared memory indexed by the track's frames, given to AudioFlinger once by
     `IAudioTrack::setObjects`); `prepareTracks_l` hands LSA the planes where they lie
     (`LsaMixer::feedObjects`) and does not mix the track's PCM. Anything else plays the PCM.
   - **Run on the phone** (`scripts/tests/openjoc-scene/run.sh`; "The metrics record", the
     runs `vpIwyt`, `1yX12m`, `DMoK0a`, `JxL6bn` and the last one): `atmos.mp4` and "Atmos
     Quick Check by Nick Matzke.mp4" from the phone's Download folder play as objects on the
     speaker, as float and as 16-bit PCM, through a pause and a flush with a seek; a player
     that copies the PCM gets the PCM; 0 underruns, no crash, no denial. The first 57 to 60 mix
     cycles after an audioserver start play the PCM (the object engine is made then).
   - **Left:**
     - **The render's cost: audited and cut where the output's bits allow; the rest is the
       work.** The user, 2026-12-14: "Audit, the object version's cost is higher than LSA's
       bed. Make use of specialized fused kernels, SIMD/SIMT, alternate maths that produces
       bit-identical output, data oriented designing, make use of async operations where
       possible, avoid standard locking and dynamic memory allocations. Measure via dynamic
       state space modelling to for better analysis, debugging and optimisation.", and a list
       of optimization areas for NEON and AVX2. Done: the measurement (`lsa-bench obj-spk` /
       `obj-hp`, the core's `probe`, `bench/ssm.py`), the audit and five changes in the core
       that leave every output bit as it was (`docs/design.md`, "The object render's cost,
       measured as a state-space model", with each area of the list as it stands here; "The
       metrics record", "The object render by state"). All of that was measured and tuned
       at 960-frame calls, the 20 ms the speaker's thread still had, against the user's
       "use 10 ms with fast mixer" of 2026-12-13; the user, 2026-12-15: "why the fuck is it
       20 ms cycle again!!? ... i have fucking told you before". Since then every mixer
       thread LSA mixes has a 10 ms cycle (lsa-mixer's patch 0004), the half tile a 480-frame
       call ends in has kernels of its own, and the figures are per 10 ms cycle ("The
       twelfth build" in the metrics record): the LSA calls take 0.78 to 0.95 of the time
       before on the A55 (0.81 to 0.90 with cold caches) and 0.79 to 0.95 on the A78. On the
       phone the objects play on the 10 ms thread with its FastMixer, 0 underruns. What is
       left is arithmetic: the encoder's kernel, 64 scene channels into 28 rows, 26 forward
       transforms, 52 filter pairs. The one larger step known, an object's gains straight
       into the feeds, changes sums (rounding) and is not done: the user asked for
       bit-identical output.
     - **What needs a flash:** a real app (a bind mount does not reach an app's process: it
       keeps the audio client the zygote loaded). ExoPlayer writes the codec's buffer into
       its AudioTrack as it is when no audio processor is active; whether a given player
       does is seen on the thread's dump (`LSA objects: N cycles played as objects`).
     - **Not tested:** wired headphones (a Bluetooth headset ran on 2026-12-15, against the
       phone's own spatializer, head tracking off and on: "The twelfth build";
       `LSA_MODE=headphones run.sh new` renders the speaker as headphones), a route
       change while playing (the track is made again and starts a new sidecar), two object
       tracks at once (the second plays its PCM), MediaPlayer (mediaserver's memory is not
       one the policy lets audioserver map: the PCM plays; a rule
       `allow audioserver mediaserver:memfd_file { getattr map read write }` would be the
       addon's first SELinux change).
     - `HDR10Plus_PB_EAC3JOC.mkv` gives no output from the test's player on the phone's own
       component either (the Matroska track's samples are not units this player can feed).
5. **Hinge and fold, the switch test**: done; patch 0003 has the two lines, compiles, and
   ran from the bind mount (the status line has `hinge` and `folded`; the framework's
   `setFoldState with 0` arrived; the Pixel 7 Pro has no hinge to send more).

For every phone run and every staging the user's word is needed again; signing, flashing
and listening are the user's. The three repositories are committed (2026-12-15, two of them
tagged: "Repositories and git"); nothing is pushed.

## The five items as briefed (the user's brief of 2026-12-14; the fifth session worked from it)

The brief, word for word: "write hand-off for new session to do the following from all the
remaining work:

- Removing stock AudioFlinger's own per-cycle allocations on mixer threads.
- Spatializer on all routes.
- The stereo spatialization toggle.
- The OpenJOC scene phase.
- Hinge and fold in the control block, and a test of its own for the switch between spatial
  and plain."

Those five, and nothing else of what is left ("What the brief leaves out" below has the
rest: it is not this session's). They are the approved plan's C4, C2, C3, phase D and two
of what its phases A and B left. The plan:
`/home/aka_vkl/.claude/plans/plan-option-1-use-zany-pumpkin-of-41e5f1c7-855e-4b30-ba60-a333009658c8.md`
(its line references are to the tree's sources as they were on 2026-12-12: find the code
again before trusting a line number).

### What the session starts from

- **Nothing of the fourth session is committed**, in either repository. This one: `README.md`,
  `bench/src/main.rs`, `docs/design.md`, `docs/handoff.md`, `lsa-af/src/{ctx,engine,lib,thread}.rs`,
  `lsa-af/tests/warm_up.rs` changed, `lsa-af/src/kernels.rs` new. The Linux repository
  (`/mnt/User_data/Linux-Spatial-Audio`): `CLAUDE.md`, `core/src/{design,engine,fft,fused,hrtf,render,worker}.rs`,
  `docs/notes.md`, `docs/superpowers/plans/2026-12-13-android-efficiency.md`. All of it is
  work to keep: do not restore, stash or check anything out over it. Commits and pushes
  only when the user asks ("Repositories and git"); the earlier commits of both are not
  pushed.
- In `/mnt/User_data/Graphene_Custom` (not a git repository) the fourth session changed
  `scripts/tests/lsa-mixer/{run.sh,suite.sh,measure.py}`. `addons.conf` said
  `ENABLE_LSA_MIXER=0` until 2026-12-15 (now 1, with the four other switches of this work:
  the top of this file). The ROM tree (`grapheneos/`) holds the eighth build (audioserver
  `2452e5f8c93c…`): frameworks/av at `23e0a004e3`, the three lsa-mixer commits on top of the
  tree's own; the user's next ordinary build takes them out.
- The phone (Pixel 7 Pro, adb `31041FDH3002NM`) runs its own audioserver (`c4fee7eaec0c`).
  Nothing has been flashed; nobody has listened to any of it.
- What passes, as of 2026-12-14: the host's tests (the core's 207 in release, the port's 15
  + 11 + 1 + 1 + 1), the phone's (the core's 95, the port's 15 + 1 + 1 + 11), the Linux gate
  and the bit-identity check against v3.0.7 on the core as it is. "How to run things" has
  the commands; on the phone the port's tests need `LSA_TEST_SOFA=$PWD/default.sofa` and
  tables for the sources they were built from ("Gotchas met").

### The rules that bind every item

Read "How the user wants it done and reported" and "What is the user's alone" in full. In
short:

- Do exactly what was asked, and nothing beside it; ask in one line before anything extra.
- **A choice a measurement can make is made by measuring**, the change to the sound
  included; it is not put to the user as an open question. A choice the user made is not
  put up for removal.
- **The user's word each time** for staging or building in the ROM tree and for anything
  that restarts the phone's audioserver; signing, flashing and listening are the user's.
  The permission check wants the command spelled out ("The working loop", step 3).
- Comparisons: one unit (thousands of CPU cycles per 20 ms), stock in every row, the same
  output, buffer and job on both sides, every process that does the work counted
  (`MEASURE=1 run.sh` counts audioserver and the audio HAL's process since 2026-12-14).
  A build is measured once and its figures go into "The metrics record" in the same step.
- Never clone, copy or mirror anything under `/mnt/User_data` (the OpenJOC fork and the ROM
  tree are used where they lie); no scratch copies of source files.
- Any change to the Linux repository's `core/`: its gate and the bit-identity check
  afterwards (its `CLAUDE.md`, "Applying a change"; do not edit `core/` while they run).
- Each addon in the house style (the plan, "Phase C"): an `addons.conf` block (mechanism,
  patches, measurements, verification state, SELinux statement, needs and conflicts), an
  `ADDONS` entry with its dependency checks and preflight line in `scripts/build.sh`,
  patches under `scripts/patches/rom/<feature>/<repo>/` (`git format-patch --zero-commit`,
  the house author and trailer), tests under `scripts/tests/<addon>/`. `lsa-mixer`,
  `openjoc-spatializer-51` and `spatializer-global-fx` are the examples to follow.

### 1. Stock AudioFlinger's own per-cycle allocations on mixer threads (the plan's C4, `ENABLE_MIXER_RT_NOALLOC`)

The plan: "hardens stock code on mixer threads; useful on its own": the chain list as a
fixed-capacity array, not a per-cycle `Vector<sp<>>` copy (`Threads.cpp`, the thread
loop); `DeferredOperations`, `activeTracks` and `tracksToRemove` reused and reserved
(`prepareTracks_l` and the track loop); `process__validate` without rebuilding its
`unordered_map` and vectors, its temporaries allocated at configure
(`AudioMixerBase.cpp`); resamplers made at track setup, never mid-cycle.

- **Measured on 2026-12-14** ("The metrics record", the profile inside AudioFlinger):
  AudioFlinger allocates and frees in every cycle on both sides. On the headset's thread,
  a stereo track: stock's mixer thread spends 56 thousand cycles per 20 ms in the
  allocator (of 824), LSA's 39 (of 575). The callers the profile shows:
  `getAudioDeviceTypes` (a `std::set` built per call), a `std::set<audio_usage_t>`
  destroyed, a `std::vector<TeePatch>` destroyed, the effect chain list's
  `vector<sp<IAfEffectChain>>::__assign`, and now and then a mediametrics item. The
  allocator is GrapheneOS's hardened one (`h_malloc_usable_size`, `allocate`,
  `deallocate_small`). The plan's four are from reading the code; the profile's callers
  are what ran: start from the profile, and take the plan's where the code confirms them.
- LSA's own code adds no allocation in the cycle (`LsaMixer`'s calls; the Rust counting
  allocator test `no_alloc`).
- It is an addon of its own. It has to apply with `ENABLE_LSA_MIXER` on and off (both
  patch `Threads.cpp`): the house way is a patch subset per combination (the plan names
  `with-spatializer-global-fx` for another such pair).
- Patches are authored on the tree's frameworks/av: a scratch branch on the tree's commit,
  the change, `git format-patch --zero-commit` into `scripts/patches/rom/<feature>/frameworks/av/`
  (an earlier session's helper was `afpatch/make_patch.sh` in the `481465274126`
  scratchpad; it may be gone, and `scripts/patches/rom/lsa-mixer/frameworks/av/000*.patch`
  show the result's form). Editing the tree is staging: the user's word.
- How it is shown: the profile again (`prof/prof.sh` in the `115003603732` scratchpad, on
  the phone in `/data/local/tmp/lsa-prof`: `simpleperf record` of the mixer threads during
  a stereo and a 7.1.4 track; the allocator's share before and after, on stock's thread
  and on LSA's); `MEASURE=1 run.sh` for the cycles beside the recorded runs; and the plan's
  uprobe audit on `malloc`, `free`, `realloc`, `calloc`, `memalign` filtered to
  `AudioOut_*` threads, if the phone's kernel has uprobe events (check; ask before any
  kernel change). One run tells changes of 4 to 8 % apart and no finer: the allocator's
  share is 5 to 7 % of a mixer thread.

### 2. Spatializer on all routes (the plan's C2, `ENABLE_SPATIALIZER_ALL_ROUTES`; needs `ENABLE_LSA_MIXER`)

The plan: in `SpatializerHelper.java` (frameworks/base, `com.android.server.audio`) add
USB_DEVICE, HEARING_AID and BLE_HEARING_AID as BINAURAL and the earpiece as TRANSAURAL;
the Bluetooth category gives the mode (SPEAKER: TRANSAURAL) instead of the force-disable;
the ASHA canonical type; the device's mode pushed to LSA in `onRoutingUpdated` /
`onOutputChanged`. The native `SpatializerHelper.cpp` gets the same map.

- **What exists (the lsa-mixer addon's patch 0003):** the native helper's
  `isLsaMixer`, `getModeForDevice`, `haveSpatializationMode`,
  `isChannelMaskSpatializedByLsa`; `Spatializer::onRoutedDevices`, which gives LSA each
  routed device's mode (`lsa_set_device_mode`); the policy spatializes on every mixer
  output that has a mode for its devices. Nothing in frameworks/base is patched yet.
- So C2 is the two maps (Java and native) and the Java side's push. With LSA the mode
  already reaches the engine from the native side: check what the Java push still adds
  before writing it.
- The Java side lives in system_server: it cannot be tried from a bind mount as
  audioserver is. A compile check (the user's word), then the user flashes; the plan's V-D
  lists the routes to try (speaker, USB headset or DAC at its native rate, the Bluetooth
  codecs, LE, hearing aid, earpiece, and what an app sees from `isAvailable`, `isEnabled`,
  `getImmersiveAudioLevel`, `canBeSpatialized`). The native map can be tried from a bind
  mount as before (`dumpsys media.audio_policy`, the phone test).
- The plan's risks that belong here: the policy's unit tests in `AP/tests` will diverge;
  BLE broadcast and the hearing-aid routes are untested; a headset that offers only
  `DYNAMIC_SPATIAL_AUDIO_HARDWARE` latency modes would need DIRECT_TO_SENSOR.

### 3. The stereo spatialization toggle (the plan's C3, `ENABLE_STEREO_SPATIALIZATION_TOGGLE`)

The plan: `Settings.Global.STEREO_SPATIALIZATION_ENABLED` (Settings.java, the validators,
ExtSettings); AudioService's observer mirrors it to
`persist.audio.stereo_spatialization_enabled` (`audio_prop`; no sepolicy change);
the native `SpatializerHelper.cpp` also reads that property; the switch on the Sound page
beside Spatial audio (`sound_settings.xml`).

- **What exists:** the engine's side. `lsa_set_stereo`, the control block's `stereo`
  (`dumpsys`: `lsa: level … stereo 0`), and the mixer thread reads it every cycle
  (`thread.rs`, `ctl.stereo()`): a stereo track's eligibility follows the switch with a
  crossfade, no reroute. The native `SpatializerHelper::isStereoSpatializationFeatureEnabled`
  today wants the flag `com_android_media_audio_stereo_spatialization` and reads
  `ro.audio.stereo_spatialization_enabled`; patch 0003 already asks it where LSA mixes.
- To do: the setting, its mirror into the property, the native read of the property, the
  call that carries it to `lsa_set_stereo` (find where patch 0003 calls it, or that it
  does not yet), the switch in Settings.
- Outside the brief but touching it: the plan's C1 says a spatialized stereo track leaves
  the fast path once this toggle exists. That is the mixer addon's own remaining work; say
  so to the user in one line when the toggle works, do not do it unasked.
- Trying it: the engine's side from the host and the bench now (`lsa_set_stereo`, a
  stereo source, the switch flipped mid-stream: item 5's test covers the crossfade); the
  setting and the Settings page after the user flashes.

### 4. The OpenJOC scene phase (the plan's phase D, `ENABLE_OPENJOC_SCENE`; needs `ENABLE_OPENJOC_SPATIALIZER_51` and `ENABLE_LSA_MIXER`)

The plan: the OpenJOC fork's C ABI 1.10 gets a scene mode. JOC objects go through
per-object synthesis banks and are encoded to ACN order 7 by `lsa-core` (a path dependency
with `default-features = false, features = ["objects"]`, inside the fork's one cargo
staticlib, so there is one Rust std); the gain lag, latency, clip gain and
`OBJECT_SCENE_GAIN` kept; room cube to direction by normalising the vector from the
centre (an interpretation, to be checked against OpenJOC's own 9.1.6 render); the LFE
added to W at -6 dB; no allocation per access unit. The component (`C2SoftOpenJocDec.cpp`)
offers 7.1.4 when `KEY_MAX_OUTPUT_CHANNEL_COUNT` is 12 or more; 9.1.6, 22.2 and ACN order 7
only with the opt-in input key `vendor.lsa.channel-layout`; 5.1 and 2.0 as today. Gains
measured again against LSA's loudness; `media_codecs_sw.xml`'s channel range and the PCM
buffer size updated.

- **What exists:** the fork at `/mnt/User_data/OpenJOC` (the user's; its last commit
  `bf4283f`, "FORK.md: the release 0.21.0 port"; a change there gets a dated `FORK.md`
  entry and is committed only when the user asks); the addons `ENABLE_OPENJOC_EAC3=1` and
  `ENABLE_OPENJOC_SPATIALIZER_51=1` with their patches
  (`scripts/patches/rom/openjoc-eac3`, `openjoc-spatializer-51`), `scripts/build.sh`'s
  OpenJOC build (`OPENJOC_DIR`), `scripts/tests/openjoc/`. In `lsa-core`: `objects.rs`,
  whose encoder is already a tile kernel (`objects::neon`), and the Master Objects sink.
- **To make in `lsa-core`:** the cargo features the plan names (`mysofa`, `objects`,
  `scene`). The crate has only `intrinsics`, `test-api` and `out-rows-12` today, and it
  links libmysofa unconditionally: the OpenJOC build must be able to take `objects` alone.
  A change to `core/`: the gate after it, and the plugin's kernels stay bit for bit.
- **A dependency the brief does not name.** A 7.1.4 tier (12 channels) plays through LSA as
  it is. 9.1.6 (16 channels), 22.2 (24) and ACN order 7 (64) do not: a track above 12
  channels stays on the stock path and an Ambisonics track fails in the mixer's `create()`
  until the mixer's limits are raised (`FCC_LIMIT` to 26, AudioMixer's cap of 64, the
  Ambisonics path: "The pending work", 2, which is not in this brief). Build the scene mode
  and the 7.1.4 tier; for the three tiers behind the limits tell the user in one line what
  they wait for, and do the limits only if the user then says so.
- The plan's two open points are the user's as written there: the LFE at -6 dB on W ("say
  if you want otherwise") and the room cube's direction (an interpretation). The second can
  be measured against OpenJOC's 9.1.6 render, as the plan says: measure it.
- Verification: the fork's own no-allocation check and tests, `scripts/tests/openjoc/run.sh`
  on the phone (a bind mount, the user's word), the gains by measurement; the tiers on real
  players after the user flashes.

### 5. Hinge and fold in the control block, and a test of its own for the switch between spatial and plain

Both are in this repository's `lsa-af`; the first also needs one line each in patch 0003.

- **Hinge and fold.** The plan's control block holds "display orientation, hinge, fold",
  read without a lock. Today only the orientation is there: `control.rs` (`orientation`,
  an `AtomicU32` of the float's bits), `lsa_set_display_orientation` in `lib.rs` and
  `include/lsa_af.h`, and the status line. Add the hinge angle and the fold state the same
  way (the C ABI, the control block, `dumpsys`'s line, a test in `lsa-af`'s own tests),
  and have the patched `Spatializer.cpp` pass them on where it passes the orientation
  (`Spatializer::setHingeAngle`, `setFoldState`; a change to patch 0003: the ROM tree, the
  user's word). **The plan gives them no effect on the rendering**, and the Pixel 7 Pro has
  no hinge: store and report them, change nothing that is heard. If something should
  follow them (the speaker's geometry on a folded device), that is a question for the user
  with what it would do, not something to decide here.
- **The switch between spatial and plain.** The plan (B6): a "spatial↔plain crossfade"
  test, and "a change between spatial and plain is crossfaded and never reconfigures
  AudioMixer". The crossfade is built (`thread.rs`: `FADE_S`, 20 ms; a source reaches the
  spatial bus at weight 1, the plain one at 0, both while it fades; `kernels::fade`), and
  `lsa-af/tests/render.rs` has no test of its own for it among its eleven. The test: a
  source that plays spatialized, the switch thrown mid-stream (the level to none, the
  source's eligibility, the stereo toggle for a stereo source), and back. To hold: no step
  (the largest change from one sample to the next stays what the signal's own is), the
  fade takes `FADE_S`, and once it and the filters' tail are over the output is the plain
  rendering from the start, value for value, and the spatial one again after the way back;
  nothing allocated on the way (`tests/no_alloc.rs` is the pattern). Measure what the
  fade does to the level in between (two renderings of one signal summed at complementary
  weights) and report it; whether that is right is then a figure, not an opinion.
- Host tests, then the phone's (`ptest.sh` in the scratchpad, or `README.md`, "On a
  phone"); no ROM build is needed for the test, one is for the patch's two lines.

### What the brief leaves out (not this session's)

The speaker's mirrored filters folded; a tracked head's cost; the speaker's design kept
across starts; what is left of the memory; the bed's three passes; the history's length
chosen by the host; the mixer's limits; session effect chains; the `lsa.*` keys, the
priority boost, the Bluetooth latency mode and fast tracks in AudioFlinger; the pose
controller's arrays; the app and its commands; the mixer addon's own tests, text and
switch; the verification that needs a flash; the HAL thread that runs flat out in measuring
runs; commits and pushes. "The pending work" and "The fourth session" have each of them.

## The fifth session (2026-12-14): what it did with the five items

Item 5 first (it needs nothing from the ROM tree), then the others. Each item's state:

### Item 5: done; verified on the host and on the phone; the patch's two lines are in patch 0003 and compile

- **Hinge and fold** (`lsa-af/src/control.rs`: `hinge`, `folded`; `lib.rs` and
  `include/lsa_af.h`: `lsa_set_hinge_angle(float radians)`, `lsa_set_fold_state(int32_t
  folded)`; 22 exported functions now). Kept and reported, nothing that is rendered follows
  them and no design is made again for them. The status line now reads `lsa: level … head
  tracking … stereo … orientation 0.000 hinge 0.000 folded 0 generation …`: the display's
  orientation was stored before and shown nowhere (this file said it was in the status line;
  it was not), so it is printed with the two. Tests: `control::tests::orientation_hinge_and_fold_are_kept_and_rebuild_nothing`,
  and `tests/no_alloc.rs` sets the three through the C ABI inside its counted block and reads
  them back from the status text. Nothing parses the status line's first line
  (`scripts/tests/lsa-mixer/` was checked).
- **Patch 0003's two lines: done** ("The tree: the ninth build"). In `Spatializer::setHingeAngle`
  after `mHingeAngle = angle;` and in `Spatializer::setFoldState` after `mFoldedState =
  folded;`: `if (mLsa) { lsa_set_hinge_angle(angle); }` and `if (mLsa) {
  lsa_set_fold_state(folded ? 1 : 0); }`, as `setDisplayOrientation` has its
  `lsa_set_display_orientation`. Run on the phone from a bind mount: the status line has
  `hinge 0.000 folded 0`, and the framework's `setFoldState with 0` is in the Spatializer's
  command log (the Pixel 7 Pro has no hinge to send another value).
- **The switch between spatial and plain: the test found a defect, which is repaired.**
  `lsa-af/tests/switch.rs` (new; `docs/design.md`, "The switch between spatial and plain",
  has every figure). A source's weight moved to the other path whether or not that path's
  engine existed: thrown on a source playing spatialized (no plain bed engine exists then),
  the plain half of the fade was rendered by nothing. Measured before the repair, the manager
  running between the calls: a 5.1 source on headphones at 960 frames a call fell to -43 dB
  in the fade (the two renderings: -27 and -26 dB) and the plain rendering came in at the
  next call as a step of 0.084 (the signal's own largest change from one sample to the next:
  0.0056); at 480 frames a stereo source made a step of 0.029 against its own 0.0024. The
  repair (`thread.rs`, where a source's target weight is set): a source whose path's engine is
  missing asks for it (`need`) and keeps its weight; the fade begins with the first call that
  has the engine. It also covers switching spatial audio on while something plays and the
  spatial design takes long to make.
- **What the test holds** (5.1, stereo and first-order Ambisonics sources; headphones and the
  speaker; 480, 960 and 256 frames a call; thrown by the level, the eligibility flag and the
  stereo toggle; 24 cases, each beside the same signal spatial from the start and plain from
  the start): spatial value for value until the call after the manager made the engine (held
  back three calls); no step (the run's largest change from one sample to the next is the two
  renderings' own: 0.0055 for 0.0056, 0.0061 for 0.0061; a switch without a fade would be
  0.086 and 0.23); the fade is a straight line over `FADE_S` in whole calls (read off a
  constant on the LFE: 960 samples at 480 and 960 frames, 1024 at 256, the largest distance
  from the line 1.5e-8); plain from the start, value for value, once the fade and the engine's
  window are over, for three seconds, and spatial from the start, value for value, after the
  way back; no allocator call in any mixer-thread call.
- **The level in between, measured** (noise, the switch thrown every half second for 40 s):
  the fade's middle 10 ms is 2.1 to 3.3 dB below the two renderings' power over the whole
  band and never above it in any eighth (between -0.02 and -3.81 dB; the test holds +0.1 and
  -4.5). Per octave: within 1.6 dB below 1 kHz on headphones (the renderings are the same
  signal there), about 3 dB from 1 kHz up (nothing in common), 4.2 to 5.8 dB at 2 kHz on
  headphones and 4.8 to 7.4 dB at 500 Hz on the speaker (they oppose each other). **Weights
  that keep the power (sqrt) were measured from the same runs and not built**: the whole
  band comes to 0.0 dB, 250 and 500 Hz on headphones to +1.5 to +2.3 dB, and a signal both
  paths only scale (the LFE) to +3.0 dB: level and peak that neither rendering has, after the
  engines' limiters. The straight line never adds any, so it stays. The per-octave table is
  the ignored test `the_level_through_the_fade_per_octave` (`-- --ignored --nocapture`).
- **Verified:** the host (the port's lib 16, `no_alloc` 1, `lockfile` 1, `render` 11,
  `switch` 3 and 1 ignored, `warm_up` 1); the phone (`lsa_af-s5` 16, `no_alloc-s5` 1,
  `render-s5` 11, `switch-s5` 3, `warm_up-s5` 1, with `LSA_TEST_SOFA`; the phone's level
  figures are the host's to the hundredth of a decibel). The core was not touched for this
  item (the tables on the phone still match).

### Engine changes the ROM items needed (this repository; verified on the host and the phone)

- **The framework's two messages** (`lsa-af/src/ctx.rs`, `control.rs`, `include/lsa_af.h`):
  `lsa_set_parameter` also takes `LSA_KEY_DEVICE_MODE` (0x4C534110: u32 device type, i32
  mode or -1) and `LSA_KEY_STEREO` (0x4C534111: one byte), which system_server's
  SpatializerHelper sends through `ISpatializer.setParameter` (the native Spatializer already
  hands every key to `lsa_set_parameter`, so no native change carries them). They set the
  control block at once, without the app's mailbox.
- **A device type has two modes now** (`control.rs`: `DeviceMode`): audioserver's own by
  device type (`lsa_set_device_mode`, at every routing update) and the framework's
  (`LSA_KEY_DEVICE_MODE`), which stands above it while it is set: only system_server knows
  that a Bluetooth A2DP device is a loudspeaker. The generation counts a change of the mode
  in force and nothing else, so the two writers do not make designs again in turn. Tests:
  `control::tests::the_frameworks_device_mode_stands_above_the_native_tables`, and
  `tests/no_alloc.rs` posts both keys inside its counted block.
- `lsa_set_stereo` still has no native caller (the toggle arrives as `LSA_KEY_STEREO`), so it
  and `lsa_thread_reconfig` are dropped at link: audioserver has 20 of the 22 `lsa_*`
  functions.
- Verified with the final sources: the host (lib 17, `no_alloc` 1, `lockfile` 1, `render` 11,
  `switch` 3 and 1 ignored, `warm_up` 1); the phone (`lsa_af-s6` 17, `no_alloc-s6` 1,
  `render-s6` 11, `switch-s6` 3, `warm_up-s6` 1; the tables written again for the core's new
  build hash, key `…-042931e848c5077f`).

### The Linux repository's core: cargo features (for the OpenJOC fork), gated

`core/Cargo.toml` has `mysofa`, `objects` and `scene`, all in `default` (the plugin and the
port build what they built). `objects` alone is Master Objects' encoder with what it rests
on, no libmysofa and no FFT crate (`realfft` is optional); `core/src/block.rs` (new) holds
what the encoder shared with the engine and the fused passes (`MAX_N`, `prefault`, `scan`,
`sanitize`), which name it as their own. Without `scene` the 64-input rows are not compiled
and scene designs and instances are refused. The Linux repository's plan
(`docs/superpowers/plans/2026-12-12-core-crate.md`), spec and `CLAUDE.md` have it. **Gate and
bit-identity on it (2026-12-14, this session's scratch `verify.sh`, `verify.log`, `gate/`,
`bitid/`): both plugin kernels identical to v3.0.7, the exports the same, every step passed**
(core's tests 208 in debug, 210 in release, 207 with `out-rows-12`; the plugin's 12; the
command's 183; `check_plugin.py` and the PipeWire session test with each kernel);
`--no-default-features --features objects` 48 tests; on the phone 98 (`core-tests-s6`, with
`block::`).

### Item 1 (C4, `ENABLE_MIXER_RT_NOALLOC`): written, staged, compiled, run on the phone's speaker

`scripts/patches/rom/mixer-rt-noalloc/frameworks/av/0001-…` (109 lines added, 23 removed;
its message and its `addons.conf` block have each change). Written on the tree without LSA
(`5b4e75a639`) and listed before `lsa-mixer` in `ROM_PATCH_FEATURES`: LSA's three patches
apply on top of it unchanged (no hunk touches a line they change; the staging showed it).
From the profile's reports and the code (a read-only study; the reports are flat, so the
caller chains are from the code):

- every cycle: the thread loop's copies of the effect chains and of the active tracks
  (vectors local to the cycle: now outside the loop, storage kept, filled and emptied at
  the same points and under the same locks); `isTimestampCorrectionEnabled_l`, which built a
  `std::set` of the device types to look one up (`AUDIO_DEVICE_NONE`, the default, passes
  the test in front of it): it scans the device list. This is the profile's
  `getAudioDeviceTypes` and its set destructor (the "set of usages" in this file's earlier
  text was that destructor under a folded name);
- every cycle the thread throttles: a mediametrics item (the largest allocator caller in
  stock's profile, 10 % of its thread's cycles there): the time is added up and sent with the
  interval group's metrics, so `throttleMs` is then the group's sum; the throttle-end log
  line built the device set twice;
- on a cycle with a track that is not ready: `DeferredOperations`' list (now the thread's);
- in the mix after any change of a track's state or volume: `process__validate`'s groups (a
  container that keeps its storage for an `unordered_map` of vectors) and its two resampling
  buffers (made with the mixer); a resampler's filter (made when the rate is set, not in the
  first mix at that rate; still on the mixer thread, in `prepareTracks_l`).
- Not changed: `Track::interceptBuffer`'s copy of the tee patches (the profile's
  `vector<TeePatch>` destructor frees nothing: the vector is empty unless playback is
  captured), what allocates only on a change, the duplicating thread's copies, the
  spatializer thread's effect callbacks.
- **Shown on the phone (the speaker; "The metrics record", the run `QumNzE` and the profile
  of 15:57):** in 8 s of a stereo track and 8 s of a 7.1.4 track, no sample of LSA's mixer
  threads, its FastMixer or the HAL's writer lies under an allocator function (2229 and 5448
  samples). The counted cycles of the mixer thread did not move beyond what two runs differ
  by. A profile samples: an allocation rarer than the windows would not be in it.
- **The patch changes the members of `AudioMixerBase`** (`mGroups`, the two buffers).
  audioserver, `libaudioprocessing.so` and `libaudioflinger_fastpath.so` are compiled against
  it; no other file of the image is (looked for on the phone: `/system`, `/system_ext`,
  `/vendor`, the APEXes).

### Items 2 and 3 (C2 and C3): written, staged, compiled; audioserver's side run from a bind mount, the rest needs a flash

- `scripts/patches/rom/spatializer-all-routes/`: `frameworks/base` (SpatializerHelper.java:
  the table gains USB audio devices, ASHA and LE hearing aids as binaural and the earpiece as
  transaural; an ASHA hearing aid has a state of its own; a Bluetooth device's category gives
  its mode where it refused the device; the device's mode is sent to LSA at every routing
  update) and `frameworks/av` (the native table: earpiece, USB device, ASHA; written on
  lsa-mixer's patch 0003). **What the Java push adds over the native one** (the brief's
  check): the category, which audioserver does not know; everything else the native table
  has by device type.
- `scripts/patches/rom/stereo-spatialization-toggle/`: `frameworks/base`
  (`Settings.Global.STEREO_SPATIALIZATION_ENABLED`, its validator,
  `android.ext.settings.StereoSpatialization`, AudioService's observer, which mirrors it to
  `persist.audio.stereo_spatialization_enabled` and hands it to SpatializerHelper, which
  sends `LSA_KEY_STEREO` now and whenever a native spatializer is made),
  `packages/apps/Settings` (the switch on the Sound page, order -106, below Spatial audio; a
  strings file), `frameworks/av` (audio policy also reads the property, at every query; with
  LSA the Spatializer lists stereo whatever the switch says when it is made). Patch 0001
  already takes a mono or stereo media track as one that may be spatialized
  (`LsaMixer::isEligible`), so the engine decides each cycle from the switch and no track is
  opened again. A stereo track opened while the switch was off does not start head tracking
  by itself until it is opened again (audio policy counted it as not spatialized).
- Both need `ENABLE_LSA_MIXER` (`build.sh` checks it) and are listed after `lsa-mixer`.

### The tree: the ninth build (2026-12-14, 14:53 to 15:06)

The user: "Author, stage and compile". Seven commits were written into the object stores of
the tree's `frameworks/av`, `frameworks/base` and `packages/apps/Settings` (on no branch; no
file, index or HEAD changed) and exported as patches: lsa-mixer's 0003 again (the hinge and
fold lines; nothing else in it differs), and the six of the three new addons. Staging
(`pixi run build --only integrate_rom ENABLE_LSA_MIXER=1 ENABLE_MIXER_RT_NOALLOC=1
ENABLE_SPATIALIZER_ALL_ROUTES=1 ENABLE_STEREO_SPATIALIZATION_TOGGLE=1 SYNC=0`, 2 min 52 s)
applied every set; the modules (`m libmysofa libaudioflinger libaudiopolicyservice
libaudiopolicymanagerdefault audioserver lsa_default.sofa lsa_default_tables selinux_policy
framework-minus-apex services.core SettingsProvider Settings`, 9 min 39 s) built with no
error and no warning in the changed code. audioserver: sha256 `39fcceb95722…`, 12,946,896
bytes. `services.jar` itself was not built (`services.core` compiled). `addons.conf` has
the four new switches at 0 (`ENABLE_MIXER_RT_NOALLOC`, `ENABLE_SPATIALIZER_ALL_ROUTES`,
`ENABLE_STEREO_SPATIALIZATION_TOGGLE`, `ENABLE_OPENJOC_SCENE`) and `ENABLE_LSA_MIXER=0`: the
user's next ordinary build takes all of it out of the tree. How a patch is authored now:
this session's scratch `rompatch/author.py` (exact replacements held in a module per patch,
applied in memory to the text read from the object store: no copy of a file anywhere;
`--check` reads only).

**The second staging (15:25 to 15:38; the user: "Author and compile")**: the OpenJOC
component's patch authored the same way (one commit in `frameworks/av`'s object store, on
`fbb4393f01`) and the tree staged with it too (`… ENABLE_OPENJOC_SCENE=1 SYNC=0`, 2 min 59
s: `stage_openjoc` built the fork with its uncommitted scene changes, without the `scene`
feature, and `openjoc-scene` applied); `m libcodec2_soft_openjocdec libaudioflinger
libaudiopolicyservice libaudiopolicymanagerdefault audioserver lsa_default.sofa
lsa_default_tables` built in 1 min 30 s with no error. audioserver is the same file
(`39fcceb95722…`). **The tree holds this now**: LSA and the four new addons.

**On the phone (the user: "Yes, on the speaker"; 15:39 to 15:58)**:

- **The first run crashed audioserver in a loop for ten minutes (15:39 to 15:49; 83
  aborts).** The test mounted the tree's `libaudioprocessing.so` over the phone's and left
  the phone's `libaudioflinger_fastpath.so`; the allocation patch changes `AudioMixerBase`'s
  members, so the phone's FastMixer, compiled against the old layout, aborted in
  `AudioMixerBase::create` ("name 0 already exists") at every start. The suite went on
  through its tracks without an audioserver. Ended with `run.sh restore` and by stopping the
  run's own processes; the phone's own audioserver (`c4fee7eaec0c`) came back and stayed, no
  mount and no test directory left. Nothing of it is a defect of the build as an image has
  it (all three from one build).
- **The test, repaired** (`scripts/tests/lsa-mixer/run.sh`, `suite.sh`): it mounts
  `libaudioflinger_fastpath.so` too; before a `new` run it compares every library the
  phone's audioserver has loaded (155) with the tree's build of it and refuses to start when
  one differs that it does not mount (after the repair: none); when the audioserver under
  test is gone no further track is played and the phone's own is put back, `KEEP=1` or not.
- **The run `QumNzE`** (15:52 to 15:54; `STOCK=<1VrHbu's stock.txt> MEASURE=1 run.sh new`):
  six tracks, 0 underruns, audioserver kept its pid, 0 crash or panic lines, 0 denials, the
  phone's own put back. Status line: `lsa: level 1 head tracking 1 stereo 0 orientation
  0.000 hinge 0.000 folded 0 generation 2`. Figures: "The metrics record".
- **The profile** (15:56 to 15:58; `KEEP=1 run.sh new -- stereo:48000`, then this session's
  scratch `prof9/prof9.sh lsa stereo:48000:24 7.1.4:48000:24`: `prof.sh` with a directory of
  its own on the phone, `/data/local/tmp/lsa-prof-s9`, and every sample written out with
  its call chain; `run.sh restore`; then the same for the phone's own). 0 underruns in the
  four tracks. **The Bluetooth headset became the active device at 15:57:32**, in the last
  seconds of LSA's second track (after its 8 s of recording): LSA's profile is the
  speaker's, stock's is the headset's. Figures: "The metrics record".
- From the dumps of the build while it ran (`prof9/policy-new.txt`, `af-new.txt`): the
  Spatializer `create with LSA`, levels NONE and MULTICHANNEL, binaural and transaural, its
  layouts with `AUDIO_CHANNEL_OUT_STEREO` once, `Stereo Spatialization: false`; `setFoldState
  with 0` in its command log.

### Item 4 (the OpenJOC scene): on OpenJOC's side; built and tested in the fork on the PC

Its record is the fork's `FORK.md` (2026-12-14) and `addons.conf`'s `ENABLE_OPENJOC_SCENE`
block, as the user said. In short: the fork has the speaker layout `ambisonics-7` (C ABI
1.10, cargo feature `scene`): every source of the stream goes to `lsa-core`'s object
encoder as a mono signal at its own position (the metadata's place in the room, seen from
the middle of the room; the plan's "normalise the vector from the centre"), with its own
gain and the metadata's ramp; a bed channel at its speaker's direction; the LFE in W at -6
dB. Measured through the C ABI: the object's direction in the scene is its own place to
0.000 degrees; OpenJOC's 9.1.6 render of the same samples, over LSA's speaker directions,
is 10 to 27 degrees from those places (the plan's check of its interpretation: the two are
not the same thing, and the scene is the object's place). No allocation, nothing lost at a
splice, the objects 0.20 dB from the 9.1.6 render's level.

**The session's first form of it was wrong and is gone**: it took each object's direction
from the 9.1.6 preset's gains, and the only tier wired for the phone was a 7.1.4 speaker
render (authored and compiled: "The tree", the second staging). The user rejected both
("Start here", 4).

## The fourth session (2026-12-13 night to 2026-12-14): what it did with the brief

The brief was this file as it then began ("The brief of 2026-12-13 and its pending list" below). Done, in the bench on the phone (one Cortex-A55 at
2.1 GHz, 48 kHz, a 7.1.4 bed where one plays; the LSA calls of one cycle, median us; the
conditions and every row: "The metrics record"):

| what plays, the cycle | engine of 2026-12-13, evening | engine of 2026-12-14 | |
|---|---|---|---|
| headphones, head not tracked, 480 frames | 186 | 159 | 0.86x |
| headphones, head turned, at rest, 480 | 202 | 173 | 0.86x |
| headphones, head moving, 480 | 575 | 550 | 0.96x |
| headphones, head not tracked, 960 | 290 | 248 | 0.86x |
| the speaker, 480 | 219 | 195 | 0.89x |
| the speaker, 960 | 350 | 320 | 0.91x |

A plain track's LSA call (no engine; the evening's engine measured in this session with the
same bench, the first run of those rows): a stereo track alone 3.0 us became 2.1 at 480
frames, a mono track 3.4 became 1.8.

- **Kept** (`docs/design.md`, "The mixer thread's kernels", has each with its figures):
  - the port's kernels (`lsa-af/src/kernels.rs`: `spread`, `spread_scan`, `fade`, `direct`,
    `pan1_stereo`, `weave`, `peak`) in place of `spread`, `add_direct`, `add_weighted` and the
    strided output loop (items 1a and 1c);
  - a source's channels written straight into its engine's input history, scanned as they
    are written (item 1b: `Instance::input_rows`, `render_written`, `fused::accept_written`
    in the core);
  - the cycle's fixed cost (item 1f, candidate 3, as far as the bench shows it): the sources'
    three masks, an engine at rest left alone, the scene's matrices not copied every cycle;
  - in the core, beyond the list: a block's windows transformed where they lie, and the
    forward transform's last pass made together with its real-spectrum pass (`fft::Plan::real2`,
    `real3`).
- **Tried, measured, not kept:** item 1d (each input's products in one read of its spectrum)
  in three forms, all within what two runs of one build differ by; prefetching; `dc zva`; a
  kernel per channel count (slower and 320 KB larger than one per row mode).
- **What the session found that changes the list:**
  - The forward transform is half the render (49 % of the LSA calls for a 7.1.4 bed on
    headphones before this session's core changes; the products 17 %, the two inverse
    transforms 11 %, copies 6 %). The transform length is set by the filters ("Questions
    waiting for the user", 3 and 4).
  - With every cache level emptied before each cycle (the bench's new `--cold 8192`) the
    same bed costs 230 us where it costs 159 warm, and that figure did not move in this
    session (235 before). With only the core's own two levels emptied (`--cold 512`) it costs
    168. What a cycle pays for when everything is cold is the 250 KB it brings back. Which
    regime AudioFlinger's cycles are in is not known. The last measurement there (the
    evening's run on the headset: the mixer thread's cycles for the 7.1.4 track less those
    for the mono track, 555 thousand a 10 ms cycle, AudioMixer's eleven more channels
    included, against 390 thousand for that build's LSA calls in the warm bench and 493
    thousand all cold) says nearer the cold one.
  - Two runs of one build differ by 2 to 3 % in the bench. A change worth less than that
    cannot be decided by one run each.
- **Verified:** the host's tests (core 206 in release; the port's 15 + 11 + 1 + 1 + 1), the
  phone's (core 94 with the aarch64 code, the port's 15 + 11 + 1 + 1), the Linux gate and the
  bit-identity check against v3.0.7 ("What is where" has the result).
- **In AudioFlinger, the speaker, twice** (the user: "yes, build and measure now" and "build
  and test remaining"; 2026-12-14, 02:32 and 03:52; "The metrics record"): plain tracks cost
  0.99 to 1.17 times stock's cycles (1.09 to 1.23 before); a spatialized bed 627 and 680
  thousand cycles per 20 ms for 5.1 (681 before) and 1082 and 1152 for 7.1.4 (1073 before),
  with 9 % fewer instructions. The two runs are of the same render code and differ by 4 to
  8 %: one run cannot show a change of this session's size, in either direction. Memory
  while spatializing: 49.0 to 50.7 MB with the second run's build (the engines' input
  history per declared input) against 53.3 to 54.2 MB with the first.
- **In AudioFlinger, the Bluetooth headset** (the user: "headset connected, measure now";
  2026-12-14, 07:13, the sixth build, run `Vjn5ji`; 480 frames on both sides, stock's
  recorded run `Fdjd0t` beside it; "The metrics record"): LSA's mixer thread + FastMixer
  against stock's one thread, thousands of cycles per 20 ms: mono 991 against 865 (1.15x),
  stereo 1116 against 951 (1.17x), stereo at 44.1 kHz 1312 against 1135 (1.16x), 5.1 1609
  against 1344 (1.20x), 5.1 at 44.1 kHz 2237 against 1884 (1.19x), 7.1.4 2152 against 1354
  (1.59x). The evening's engine had 1532, 2297 and 2098 for the three beds: the mixer thread
  executes 10 % fewer instructions for a bed now and takes as many cycles (7.1.4: 1698
  against 1651). 0 underruns, no crash, no denial. Memory: 47.5 to 49.0 MB spatializing
  (stock 27.9 to 28.6; the evening's run 53 to 64 playing).
- **The correction (the user, 2026-12-14, on those tables: "In your measurement for stock,
  above stereo the measurement has to be done with stock spatial audio").** Stock's
  spatializer on this phone ("Multichannel Spatializer (0.3.1)", `libspatialaudio.so`, a 5.1
  input of 480 frames) is loaded in the audio HAL's process (`android.hardware.audio.service`,
  HIDL effects: libaudiohal's `EffectHalHidl` hands each buffer over and waits), and the
  test counted audioserver's threads only. So the stock column of every headset table before
  this one holds stock's mixer thread without its spatializer. The test now counts both
  processes on both sides (`suite.sh`, `measure.py`), and stock and LSA ran back to back on
  the headset (run `HsMsHP`, 07:24; thousands of cycles per 20 ms, every thread of both
  processes): mono 2131 against 2021 (1.05x), stereo 2797 against 2511 (1.11x), stereo at
  44.1 kHz 2690 against 2280 (1.18x), 5.1 2710 against 7055 (0.38x), 5.1 at 44.1 kHz 3399
  against 7605 (0.45x), 7.1.4 3322 against 7031 (0.47x). Stock's effect thread alone is
  4442 to 4467. On the speaker stock's spatializer reports no transaural mode (`supports
  binaural:true / transaural:false`): the speaker tables' 5.1 and 7.1.4 rows set LSA's
  spatializing beside stock's fold to stereo, which is not the same job.
- **What the three runs say together:** what this session removed shows in the bench with
  warm caches (0.86x) and in AudioFlinger's instruction counts (0.90x), not in AudioFlinger's
  cycles. A bed's cycle there (the 7.1.4 track's mixer-thread cycles less the mono track's,
  575 thousand a 10 ms cycle) costs more than the bench's cycle with every cache level
  emptied (483 thousand), and that all-cold figure is the one the session did not move (493
  before). The next gain in AudioFlinger is in the memory a cycle brings back and in what
  AudioFlinger does around the LSA calls, and neither is known without a profile taken there.
- **The open questions answered by measurement, and the speaker's filters cut** (the user,
  2026-12-14: "why the fuck the open questions that can answered via measurement is not
  fucking answered via measurement!!?" and "even that change can be measured and check if it
  is coming out wrong"; then "build and measure the speaker cut in AudioFlinger"). In the
  core (`engine::fitted_cut`, `tail_point`, `cut_taps`, `Fir::new_for_cut`; `design.rs`
  measures the filters): a fixed call's filters end where less than -40 dB of each one's
  energy is left, when the call's block gets cheaper for it, and keep their sum. The
  speaker: a 20 ms cycle's LSA calls 323 us to 241 in the bench (0.74x), a 10 ms cycle's 197
  to 153; in AudioFlinger the 7.1.4 bed's mixer thread 1082 and 1152 thousand cycles per 20
  ms to 886 (the seventh build, run `1VrHbu`); the output within -43.7 dB over all and 0.21
  dB in any octave of any path (a test holds -40 dB and 0.25 dB). The headphones' 10 ms and
  20 ms cycles are not cut: their filters need 349 taps and the transform that would hold
  them gains nothing. "Questions waiting for the user" has all four answers.
- **A flaw in this session's own test, found on the phone and repaired**
  (`render::…a_hosts_instance_touches_its_history_only_for_a_design_that_reads_it`): run
  alone on the phone it failed in most runs, with this morning's build too. Its filtered
  configuration had serial 2 while the test's calls asked for serial 1 (`begin(1.0)`), so
  the worker loaded and made the set again and again, and every new set, of the same
  design, took the last one's place with a crossfade: a last bit's difference in some call.
  The configuration now has the serial the calls ask for; 20 of 20 runs alone pass, and the
  whole set three times (95 tests). Nothing in the engine was wrong.
- **What of stock still runs beside the renderer, and what the renderer itself ran for
  nothing** (the user, 2026-12-14: "continue with the remaining pending work" and "check for
  remaining stock path that did not get replaced with this position based renderer, ensure
  no redundent things are running"; "The metrics record", "The audit of what runs"):
  nothing of stock's spatializer runs under LSA (no effect made, no spatializer thread, no
  work on its looper thread; its library lies idle in the HAL's process, 172 kB). The
  renderer's own waste was at its start: the HRTF set's bank for a tracked head (2.8 MB)
  was read at every boot, head tracker or not. It is now read when head tracking is turned
  on (`ctx::warm_bank`): audioserver's own memory after a start went from 18.9 MB to 16.0
  MB (the eighth build). The executable is the other part of the distance to stock (12.5 MB
  resident against 2.7): measured, it is resident whole whatever the start-up does, so it
  costs its size, and 7.3 MB of its 11 MB of code are the output pass's 246 precompiled
  variants (rows for 0 to 12 outputs and 35: the user's decision of 2026-12-12).
- **Not done:** everything else in "The pending work" is as it was: the list below marks
  what is done.

**Decided, not to be asked again: the headset's thread keeps its FastMixer.** The profile
inside AudioFlinger (2026-12-14, "The metrics record") says the FastMixer is the whole
distance to stock for plain tracks (1.05 to 1.18 times stock's cycles). The user was asked
on 2026-12-14 whether to build that thread without it, and answered: "why the fuck will I
downgrade my system!!?". The FastMixer is something this system has and stock's spatializer
path does not (a real-time thread of its own doing the write); it is not a cost to remove.
A cost comparison with stock is no reason to propose taking out something the user chose.
What is left for plain tracks is cost inside the chosen design, and none of it is above
what one run can show ("The metrics record": the pipe and the FastMixer's second mixing
pass, about 190 thousand cycles per 20 ms together with its loop).

**The open questions were answered by measurement on 2026-12-14** ("Questions waiting for
the user" has each with its figures): the speaker's filters are cut (a 20 ms cycle's LSA
calls 323 us to 241 in the bench, the 7.1.4 mixer thread in AudioFlinger 1082 thousand
cycles per 20 ms to 886, no octave of any path moved by more than 0.21 dB); the headphones'
are not (289 taps fail the project's -40 dB limit, and the transform between that would hold
them costs what 1024 points cost); plain tracks stay in LSA (its own code is 1.5 % of such a
track); no low-order scene. Nothing waits for the user but where the app's command code
runs, which comes up when the app is built. The ROM tree holds the seventh build.

## The brief of 2026-12-13 and its pending list (the fourth session worked from it; kept for what the five items point to)

The brief, word for word: "Write hand-off for new session to finish all pending in data
oriented design so that they run efficiently making use for specialized fused kernel for
various inputs it has to handle."

Two things follow from it:

- **What:** everything in "The pending work" below: the rest of the approved plan (C1's
  remainder, C2, C3, C4, D, what A and B left open, the verification that can run without a
  flash) and the cost against stock, which is what stands between C1 and its switch.
- **How:** data oriented, and with fused kernels specialized for the inputs. That is this
  project's standing way of building (next part), now asked for by name: every new real-time
  path is a precompiled kernel for the input it handles, not a generic loop over a runtime
  channel count, and every one is measured before it is kept.

### What "data oriented, with specialized fused kernels" means here

The Linux repository's decisions (its `CLAUDE.md`, "Decisions": "Fused kernels (2026-12-06)",
"Data-oriented design for every change (2026-12-10)"; `docs/notes.md`, "Fused kernels" and
"Cortex-A55 efficiency") and what `core/src/fused.rs` does:

- **Fused:** one pass over the samples does every step that reads them. The input pass scans
  each input per 32-sample granule (signal or silence, finite or not) and writes the history
  ring in the same pass; the output pass does sum/difference, bass stage, crossfade, headroom
  and limiter per 64-sample tile while the tile is in the first-level cache. A step that reads
  the same samples again in a pass of its own is the thing to remove.
- **Specialized and precompiled:** each kernel is generic over const parameters (channel
  counts, stage flags), every combination is instantiated into a table at compile time, and the
  render call picks one by table lookup, "as a game precompiles its shader permutations".
  Nothing is chosen per sample and nothing is compiled while audio plays.
- **Data oriented:** planar (SoA) state; work only on live data (silent inputs cost neither
  transforms nor products; dead outputs are not cleared); coefficients made on the worker,
  never in the render; zero allocations, locks, logs or syscalls in the render; buffers
  prefaulted.
- **Measured:** a kernel is kept when the phone says so (the bench by cycles, then
  AudioFlinger), and its price is counted too: audioserver is 12.9 MB against stock's 3.1, and
  every table of variants adds to it and to the build's time.
- **The Cortex-A55 decides** (the mixer threads run on it): it runs in order, loads 8 bytes a
  cycle at any vector width, and a missed first-level line costs about 23 cycles; a strided
  load-add-store per sample took 14 cycles a sample where a tile turned from frames to
  channels in registers took a fraction of that (`thread.rs`, `spread`); a multiply-add issued
  right behind its load stalls 4 cycles (`engine::cmac`'s order). What an instruction pattern
  costs alone does not predict a kernel: measure the kernel.

What exists as such kernels today (the last seven rows: the fourth session):

| kernel | specialized by | where |
|---|---|---|
| the input pass | input count (35 or 64), history write | core `fused::input_pass::<N_IN, HIST>` |
| a set's render | input count, delay kind (none, uniform, grouped), filters (none, on inputs, on feeds) | core `render::render_set::<N_IN, DELAY, FILT>` (`RENDER_SET`) |
| the gain kernel | per 64-sample tile, a plan of non-zero terms | core `kernel::tile_portable`, the intrinsics build's |
| the output pass | live outputs (0 to 35; 0 to 12 with `out-rows-12`), sum/difference of the current and the old set, crossfade, headroom mode | core `fused::out_pass::<N_OUT, SD, FADE, SDO, HR>` |
| filter products | one spectrum, or two added or subtracted; 16 bins a step on aarch64 | core `engine::cmac`, `cmac2` |
| the forward transform | length (powers of four times 1, 2, 3, 6), aarch64 | core `fft::Plan` |
| ParametricEQ | section count 1 to 32, 8 lanes | core `eqk` (`PEQ_TILE`) |
| the objects' encoder | per tile, aarch64 | core `objects::neon` |
| the forward transform's end | a last pass of radix 2 or 3 made with the real spectrum's (1024 and 1536 points) | core `fft::Plan::real2`, `real3` |
| a source into rows | one, two, three channels; from four: per what a row takes (stored, added to, by a mask) and per the new channels of the last group of four; the channel count is the stride | port `kernels::spread` |
| a source into an engine's history, scanned | as `spread`; granule bits and the largest magnitude from the same pass | port `kernels::spread_scan`, core `Instance::input_rows`, `render_written` |
| a fading source into both buses | a tile through `spread`, then weighted | port `kernels::fade` |
| a plain source into the output | the same frames; any other channel map | port `kernels::direct` |
| a mono track onto a stereo output | - | port `kernels::pan1_stereo` |
| an engine's rows into the output | a stereo output; from four channels: per the new channels of the last group | port `kernels::weave` |

### The inputs it has to handle, and what is still generic

| stage | the inputs | today |
|---|---|---|
| a source's slot: interleaved float frames at the track's own mask, written by AudioMixer | mono (the front centre), stereo, 5.1, 7.1, 5.1.4, 7.1.4, any positional mask of up to 26 positions (12 until the limits patch), Ambisonics of 1, 4, 9, 16, 25, 36, 49 or 64 channels | the port's kernels (done, the fourth session). Still a pass of its own: the peak of a plain source (it decides, before any sample is written, whether the source needs the engine's limiter; its slot is in the first-level cache then: 0.3 us for 480 stereo frames) |
| a bus into its engine | 35 positions or 64 channels, the live ones | done where the engine keeps a history: the source is written into it, scanned in the same pass. Through the thread's bus still: an engine of gains alone (the plain bed's), Master Objects (Ambisonics on headphones), one call in 68 at the ring's end |
| the filters | the headphones' bed (a tracked head: a pair per position, replaced as the head turns; not tracked: folded couples), the speaker's bed (crosstalk filters on feeds), the scene (64 channels, turned), EQ | one transform per live input (its window read in place; its last two passes one), one product per pair and output, one inverse per output. Each output's pass reads an input's spectrum again: three other orders were measured and none was faster (item 1d) |
| an engine's output into the mixer's buffer | 2 channels (headphones, the phone's speaker), up to 12 on a multichannel output | done: `kernels::weave` (0.96 ns a sample for a stereo output, 1.5 to 2.2 for 6 to 12 channels) |
| AudioMixer in front of the slot (resampling, volume, format) | the same layouts and 16 to 192 kHz | stock's hooks up to 12 channels; above: nothing yet (the limits patch) |
| the cycle | since 2026-12-15 (lsa-mixer's patch 0004) 10 ms on every thread LSA mixes: 480 frames (the speaker's primary thread, a Bluetooth headset's thread), 384 (the FAST and RAW thread, whose HAL buffer is 128), and 960 only on the deep-buffer output, whose HAL buffer that is (before: 480 on the headset's thread, 896 and 960 on the speaker's); 192 or 768 where a thread has 4 ms; 48 kHz on the phone, any rate to 192 kHz elsewhere | the engine's block is the cycle (or its fewest whole parts of at most 1024) |

### The pending work

In the order proposed. A kernel named here is a proposal: it is built in the bench first and
kept when the phone's cycles say so. Every figure goes into "The metrics record" in the step
that measures it; the ROM build and the phone test are the user's word each time ("The working
loop").

**1. The cost against stock** (the gap is in "The metrics record"; the open candidates' detail
in "Candidates"):

- 1a. **(Done, 2026-12-14, as measured: per row mode, not per layout.)** **A source's pass as one fused kernel per layout** (`lsa-af/src/thread.rs`): per 32-frame
  tile, the interleaved frames go once through registers into the bus rows, with the peak and
  the granule bits taken in the same pass; variants by channel count (1, 2, 6, 8, 10, 12, the
  counts up to 26, the Ambisonics counts) and by what the tile does (store, add, the faded
  pair, straight into the output for a plain source in the device's layout). It replaces
  `spread`, `peak`, `add_direct` and `add_weighted`.
- 1b. **(Done, 2026-12-14: any number of sources; a later one adds into the rows and scans the sums.)** **A bus that one source feeds goes straight into its engine's history** (the usual case:
  one track per bus): the source kernel writes the engine's history ring and hands it the
  granule bits, so the core's input pass has nothing to read (an interface in lsa-core beside
  `set_live_inputs`; a change in the Linux repository, with its gate).
- 1c. **(Done, 2026-12-14: in the port, `kernels::weave`.)** **An engine's output added into the mixer's interleaved buffer by the output pass**
  (an output-pass sink with a stride, or a fused interleave-add kernel per output count in the
  port), in place of the strided loop.
- 1d. **(Tried in three forms, 2026-12-14, not kept: `docs/design.md`, "The mixer thread's kernels". The turned head's part, candidate 5, was not tried.)** **Each input's products in one read of its spectrum** (`engine::block_output`): both
  ears from one pass over a position's spectrum; for a folded couple the sum's and the
  difference's product from one read of the two spectra; for a turned head both filter sets'
  products from one read (candidate 5). Today each output's pass loads the spectra again, and
  loads are what the A55 pays for.
- 1e. **The speaker:** its crosstalk filters fold like the headphones' (candidate 6: the gain
  rows of FL and FR folded too): open. **(Done, 2026-12-14, by measurement: the filters are
  cut to what they need, 1536 points for a 20 ms cycle and one partition for a 10 ms one:
  "Questions waiting for the user", 3.)**
- 1f. **(The port's part done, 2026-12-14: the masks, an engine at rest, the matrix copy. AudioFlinger's side profiled on 2026-12-14, "The metrics record": LSA's own code is 7 % of the mixer thread for a plain track, the FastMixer is the distance to stock and is the user's to decide, candidate 10 is worth 0.7 %.)** **The cycle's fixed cost** (candidate 3: the walk over 64 source slots, `begin` on idle
  engines, buffers cleared that nothing reads), **the FastMixer of the headset's thread**
  (candidate 4: profile it, report it), **the inverse transform** (candidate 10), **a tracked
  head** (candidates 5 and 11), **memory** (candidate 7; audioserver's Pss was 53 to 64 MB in
  the evening's run against 43 to 55 MB in the morning's: not looked into), **the speaker's
  design at every start** (candidate 8).
- 1g. **(Answered by measurement, 2026-12-14: not done. LSA's own code is 41 of the 2797 thousand cycles a plain stereo track costs on the headset, and its mixer thread is below stock's: "Questions waiting for the user", 1.)** **Plain tracks in the device's own layout on the stock path** (the plan's B3: "Identity
  tracks ... keep the stock path"; patch 0001, `LsaMixer::attach` and `prepareTracks_l`). They
  then cost what stock costs. The user has not answered whether stock's clipping in place of
  LSA's limiter is accepted for them (question 1): ask once more, with that sentence.
- **(Done, 2026-12-14: the speaker twice, the headset once; "The metrics record".)** First of
  all, **the engine on the phone's speaker and on the headset**: the evening's has
  only run on the headset, the fourth session's nowhere in AudioFlinger (`MEASURE=1 run.sh
  new` after a ROM build, with the headset connected and then disconnected; LSA alone, beside
  stock's record). Measuring the evening's engine on the speaker first would cost a run that
  the next build's makes redundant: this hand-off's suggestion is to build and measure the
  fourth session's.

**2. C1 `ENABLE_LSA_MIXER`, what is left** (the plan's C1 has the line references; "Phase C so
far" has what exists and the facts about the tree's AudioFlinger):

- **The mixer's limits:** `FCC_LIMIT` to 26 in system/media with the policy's mixer cap pinned
  at 12; AudioMixer's own cap of 64 channels; `create()` with the final mixer mask and an
  Ambisonics path (today an Ambisonics track fails there and a track above 12 channels stays
  on the stock path); the resampler's cases. The plan says "runtime-count volume/resample
  paths for 27-64 channels". Under this brief the counts that occur (the positional counts up
  to 26; 16, 25, 36, 49, 64 for Ambisonics) get AudioMixer's hooks instantiated for them, as
  its hooks up to 12 are, and a runtime-count path remains only for what is left; that reading
  of the brief is this hand-off's, and the measurement decides.
- **Session chains:** an eligible session's chain at the session's layout, its output a
  session slot (`Effects.cpp`'s masks on LSA threads). Until then such a track plays as stock.
- **AudioFlinger:** the `lsa.*` keys in `getParameters`; the RT priority boost for threads LSA
  is active on; the Bluetooth latency-mode handling from `SpatializerThread::setHalLatencyMode_l`
  into `MixerThread`; fast tracks (a spatialized stereo track leaves the fast path once C3's
  toggle exists).
- **The pose controller's sensor events** as fixed arrays (`SpatializerPoseController.cpp:334,365`).
- **The LSA app and the adb commands:** first the Linux repository's `control/` split (the
  settings editing and command parsing apart from PipeWire and inotify: "The user's
  decisions"), then `app/` here and `vendor/custom/LsaSpatialAudio`, the Settings entry,
  product properties. Where the reused command code runs on the phone (the app through JNI,
  or audioserver) is not decided: ask.
- **The addon's own:** `scripts/tests/lsa-mixer/` complete, the `addons.conf` block's final
  text and measurements, the switch to 1; clang-tidy (`WITH_TIDY=1`); whether the release
  packaging's licence steps take the engine's licence.

**3. C4 `ENABLE_MIXER_RT_NOALLOC`** (stock's own per-cycle allocations on mixer threads; the
plan's C4 names them): the chain list as a fixed-capacity array, `DeferredOperations`,
`activeTracks` and `tracksToRemove` reused, `process__validate` without rebuilding its
containers, resamplers made at track setup. It is the same rule as the engine's (nothing
allocated in the cycle), and the plan's uprobe audit checks both.

**4. C2 `ENABLE_SPATIALIZER_ALL_ROUTES`** and **C3 `ENABLE_STEREO_SPATIALIZATION_TOGGLE`** (the
plan's C2 and C3; both need C1).

**5. Phase D, the OpenJOC scene** (after C1): lsa-core's cargo features `mysofa`, `objects`
and `scene` (the OpenJOC build takes `objects` alone), the fork's scene mode, the component's
tiers. The objects' encoder is already a tile kernel (`objects::neon`).

**6. What A and B left:** the history ring's length chosen by the host (32768 samples per
input now; the user: to be looked at again once audioserver's memory is measured, which it
has been); hinge and fold in the control block (only the display's orientation is there); a
test of its own for the switch between spatial and plain (the crossfade is built); `app/`.

**7. Verification:**

- Without a flash (the plan's V-C): the uprobe allocation audit on `AudioOut_*` and the pose
  thread during playback (if the phone's kernel has uprobe events: check, and ask before any
  kernel change), the rt-audit count in dumpsys, `dumpsys media.audio_policy`'s spatialized
  flags, a head that turns in the phone test without a sensor (a pose written at a fixed
  rate: "The working loop").
- After the user flashes (V-D): every route, 26-channel and Ambisonics tracks, the stereo
  toggle, the app and `content call`, JamesDSP after LSA, ringtone haptics, VoIP and calls
  unchanged, the OpenJOC tiers, head tracking with a real head tracker and its latency.

### What is the user's alone

- **Decisions waiting:** none that a measurement can make ("Questions waiting for the
  user": the four were answered on 2026-12-14). Where the app's command code runs on the
  phone is asked when the app is built.
- **Their word each time:** staging and building in the ROM tree, anything that runs on the
  phone's audioserver (the permission check wants the exact command), installs, a kernel
  change; commits and pushes (they push: their key has a passphrase).
- **Theirs to do:** signing and flashing, listening.
- **Whatever changes behaviour is asked; whatever differs only in cost is measured** (next
  part).

### How the user wants it done and reported

- "The goal is data oriented design so that it works efficiently. So according to this make
  the best choice." Implementation choices are made by measuring, not by asking. What adds a
  program, builds the ROM or runs on the phone is asked.
- **A choice that changes the sound is measured too, not parked as a question.** The user,
  2026-12-14, on a list of "open questions waiting on your decision" (the filters' lengths,
  plain tracks on the stock path, a low-order scene): "I have fucking already told you the
  fucking design has to be data oriented so that it runs efficiently. So why the fuck the open
  questions that can answered via measurement is not fucking answered via measurement!!?",
  and on the reason the earlier sessions gave (the cut changes what is heard): "Obviously it
  is changes the sound, even that change can be measured and check if it is coming out
  wrong." So: measure what it saves on the phone and how far the output moves (every path,
  over all of it against the project's own limit, `hrtf::TAIL_DB`, and octave by octave: a
  figure over the whole band hides the low end); keep it when the output stays inside the
  limit, repair the cause when it does not, drop it when it gains nothing; report the
  figures. "Questions waiting for the user" has how the four were answered.
- **LSA's mix cycle is 10 ms with a FastMixer, on every thread LSA mixes.** The user,
  2026-12-13: "approved, use 10 ms with fast mixer"; and on 2026-12-15, on a report of the
  object render "per 20 ms cycle": "why the fuck is it 20 ms cycle again!!? ... i have fucking
  told you before". The first was applied to the Bluetooth output's thread only; the object
  work was then built, tuned and measured on the speaker's thread at 960 frames. Since
  2026-12-15 (lsa-mixer's patch 0004, "The twelfth build" in the metrics record) every mixer
  thread LSA mixes has a 10 ms playback period. Nothing of LSA is tuned, measured or reported
  at a 20 ms cycle: the bench with `--frames 480`, tables per 10 ms cycle, and the cycle
  checked before measuring (`I thread ...` in the phone tests' output, or "Normal frame
  count" in `dumpsys media.audio_flinger`). The records before that date are per 20 ms.
- **What the user chose is not put up for removal to win a comparison** (2026-12-14, asked
  whether to build the headset's thread without its FastMixer: "why the fuck will I downgrade
  my system!!?").
- Two reports were thrown back ("Your comparision chart is shit"; "use same buffer measuring 10
  ms vs 20 ms, how the fuck does that makes sense!!?"). A comparison has to be: one unit; stock
  beside LSA in every row; the same output, the same mix buffer and the same job on both sides
  (or the row says the jobs differ); measured figures only, an estimate never in the same
  table; nothing from the bench beside something from the phone; no column for a path that no
  longer exists. CPU time per cycle is not delay: say which is meant.
- The unit that worked: thousands of CPU cycles per 20 ms of audio, for the threads that
  produce the output (cycles do not depend on the clock the governor picked; CPU time does).
- **A build is measured once, and its figures are kept** (the user, 2026-12-13, when the old
  engine's bench rows were being run again beside the new one's: "measuring old engine's!!?
  Why is it measured again!!? Why did you not maintain metrics!!?"). The figures of every
  build, with what they were measured under, are in "The metrics record" below. A new build is
  measured under the record's conditions and set beside the record; an old build is not run
  again. A row is added to the record in the same step that measures it.
- **Stock's figures are in the record too, and are not measured again.** A new LSA build is
  measured alone (`MEASURE=1 run.sh new`) on the same output and set beside stock's recorded
  figures, stock in every row. Stock is run again only when what it was measured on changes
  (another output, another buffer, other tracks, another build of the phone) or the user asks.
  The user, 2026-12-13: when a run of LSA "only" was announced without saying that it would
  stand beside the recorded stock, "What is the fucking point if I just fucking measure my own
  system and not compare against stock"; and when stock was then to be run again with it, "why
  the fuck do you need to fucking measure again and again!!? ... why the fuck did you not
  record the previous measurements!!!?"
- **Every table of measurements shown to the user has stock in every row**: a stock column
  beside LSA's column and the ratio, also when the table's point is LSA before and after, and
  stock as one row among LSA's rows does not count. The first table of a report is the one
  against stock; a figure that can have no stock beside it (the bench: stock's spatializer
  does not run there) is a sentence, not the report's table; the report says in its first
  line that stock's figures are the recorded ones (run, date) and were not measured again.
  The user, 2026-12-15, on a report of the object render whose tables were LSA before against
  LSA now and LSA's 10 ms build against its 20 ms build, and on a reply that then gave stock
  as a row: "I FUCKING TOLD TO ALWAYS FUCKING SHOW COMPARISION WITH STOCK. WHERE IS THE FUCKING
  STOCK!!?", "Where the fuck are the older recordings of stock!!? Why the fuck do you have to
  fucking waste time re-measuring" (nothing was measured again: the commands read the recorded
  file, which the reply had not said). The object test's report prints that table itself:
  `STOCK=<the recorded stock.txt> MEASURE=1 scripts/tests/openjoc-scene/run.sh new`; the
  recorded stock run of `atmos.mp4` on the speaker is the `574949569769` scratchpad's
  `phone/openjoc-scene-test.1yX12m/stock.txt` (if it is gone: the table under "The twelfth
  build").
- **On a headset, with head tracking off and with it on, both.** The user, 2026-12-13: "are
  those metrics with or without head tracking?"; 2026-12-15: "where is with and without
  headtracking!!?". The user's headset (Sennheiser Momentum 4, "SM4") has no head tracker:
  "no sensor, so head tracking is off" is not an answer, the test's virtual head tracker is
  (`HEAD=turn`). The recorded stock runs of `atmos.mp4` on the headset: the `574949569769`
  scratchpad's `phone/openjoc-scene-test.3GP4EE/stock.txt` (head tracking off) and
  `phone/openjoc-scene-test.vPMydP/stock.txt` (on, the head turning).
- **Above stereo, stock is measured with stock's spatial audio, and counted where it runs.**
  The user, 2026-12-14: "In your measurement for stock, above stereo the measurement has to
  be done with stock spatial audio". Stock's effects run in the audio HAL's process, not in
  audioserver: a figure for stock (or for LSA) is every thread of both processes
  (`measure.py`'s last table). Where stock cannot do the job (the speaker: no transaural
  mode) there is no stock baseline, and the table says so instead of showing a ratio.

### Where it stands (the phone, inside AudioFlinger)

**The comparison with stock's spatial audio counted** (2026-12-14, run `HsMsHP`: stock and the
sixth build back to back). A Bluetooth headset (no head sensor: head tracking off on both
sides), the same output thread and 480 frames (10 ms) a cycle on both sides, the same tracks,
the spatializer on in both. Thousands of CPU cycles per 20 ms of audio, every thread of
audioserver and of the audio HAL's process (but the HAL's binder threads: "The metrics
record"):

| track | what stock did | stock | of it stock's spatializer | what LSA did | LSA | |
|---|---|---|---|---|---|---|
| mono 48 kHz | played it | 2021 | 0 | played it | 2131 | 1.05x |
| stereo 48 kHz | played it | 2511 | 0 | played it | 2797 | 1.11x |
| stereo 44.1 kHz | resampled, played it | 2280 | 0 | resampled, played it | 2690 | 1.18x |
| 5.1 48 kHz | spatialized it | 7055 | 4467 | spatialized it | 2710 | 0.38x |
| 5.1 44.1 kHz | resampled, spatialized it | 7605 | 4446 | resampled, spatialized it | 3399 | 0.45x |
| 7.1.4 48 kHz | folded it to 5.1, spatialized that | 7031 | 4442 | spatialized its 12 channels | 3322 | 0.47x |

**The tables below this one count audioserver's threads only**, as every run before `HsMsHP`
did. For mono and stereo that leaves out the same HAL writer thread on both sides (826 to
1086). For 5.1 and 7.1.4 it leaves out stock's spatializer (4.4 million cycles per 20 ms, in
the HAL's effect thread): their stock column is stock's mixer thread without its spatial
audio, and their ratios are not a comparison with it. They stay as the record of LSA's own
figures from build to build.

A Bluetooth headset (no head sensor: head tracking off on both sides), both sides mixing 480
frames (10 ms) a cycle; stock is its one spatializer thread, LSA its mixer thread plus its
FastMixer (which writes to the headset). Thousands of CPU cycles per 20 ms of audio. Stock and
the morning's LSA: one run, back to back. The evening's LSA: a run of its own that night, on
a busier phone (its three plain rows executed the morning's instructions in more cycles;
stereo at 44.1 kHz is that run's outlier: "The metrics record"). The engine of 2026-12-14
(the fourth session; the sixth build, in the ROM tree now): a run of its own on 2026-12-14,
07:13 (run `Vjn5ji`):

| track | what both did | stock | LSA, 2026-12-13 morning | | LSA, 2026-12-13 evening | | LSA, 2026-12-14 | |
|---|---|---|---|---|---|---|---|---|
| mono 48 kHz | played it | 865 | 913 (483 + 431) | 1.06x | 981 (541 + 440) | 1.13x | 991 (549 + 443) | 1.15x |
| stereo 48 kHz | played it | 951 | 1048 (560 + 488) | 1.10x | 1115 (616 + 499) | 1.17x | 1116 (617 + 499) | 1.17x |
| stereo 44.1 kHz | resampled, played it | 1135 | 1213 (783 + 430) | 1.07x | 1815 (1238 + 577) | 1.60x | 1312 (869 + 444) | 1.16x |
| 5.1 48 kHz | spatialized | 1344 | 1682 (1253 + 430) | 1.25x | 1532 (1112 + 420) | 1.14x | 1609 (1165 + 444) | 1.20x |
| 5.1 44.1 kHz | resampled, spatialized | 1884 | 2344 (1908 + 436) | 1.24x | 2297 (1854 + 444) | 1.22x | 2237 (1800 + 437) | 1.19x |
| 7.1.4 48 kHz | spatialized | 1354 | 2429 (1976 + 453) | 1.79x | 2098 (1651 + 447) | 1.55x | 2152 (1698 + 454) | 1.59x |

The last two columns are one run each and lie within what two runs of one build differ by
(4 to 8 %): the fourth session's engine executes 10 % fewer instructions for a bed and its
cycles did not move ("The metrics record").

The phone's speaker, 960 frames (20 ms) a cycle, the mixer thread on each side (not measured
with the evening's engine; the build before the morning's: the engine was the same but for the mono loop; the 5.1 and 7.1.4 rows are
the primary output, where both sides also have a FastMixer, about 1.4 ms of CPU per 20 ms on
each, not in the figures). The last columns: the engine of 2026-12-14, the sixth build (run
`9EgWpM`; the fifth build's run of the same render code is in "The metrics record"). **The
5.1 and 7.1.4 rows are not a comparison of the same job** (the user, 2026-12-14: "above
stereo the measurement has to be done with stock spatial audio"): stock has no spatial audio
on the speaker (its spatializer reports `transaural:false`) and folds those tracks to stereo,
so there is no stock figure to set LSA's spatializing beside. Their last columns are LSA's
figure and how many times stock's fold it is, nothing more:

| track | stock: what it does | stock | LSA: what it does | LSA, the build before the morning's | | LSA, 2026-12-14 | |
|---|---|---|---|---|---|---|---|
| mono 48 kHz | plays it | 331 | plays it | 407 | 1.23x | 389 | 1.17x |
| stereo 48 kHz | plays it | 374 | plays it | 432 | 1.16x | 425 | 1.14x |
| stereo 44.1 kHz | resamples, plays it | 642 | resamples, plays it | 697 | 1.09x | 635 | 0.99x |
| 5.1 48 kHz | folds to stereo | 274 | spatializes | 681 | 2.48x | 627 | 2.28x |
| 5.1 44.1 kHz | resamples, folds | 559 | resamples, spatializes | 1192 | 2.13x | 1210 | 2.17x |
| 7.1.4 48 kHz | folds to stereo | 326 | spatializes | 1073 | 3.29x | 1082 | 3.32x |

**What the evening's engine is (2026-12-13, the third session): three changes in the
renderer**, measured in the bench on the phone, then in AudioFlinger on the headset (the
evening column above; the ROM tree's fourth build, "What is where"). The bench, one Cortex-A55 held at 2.1 GHz, a 7.1.4
bed at 48 kHz, the LSA calls of one cycle (median, us; every row measured before and after back
to back, the phone idle):

| what plays, the cycle | before | one partition, the transform fitted | and mirrored positions folded |
|---|---|---|---|
| headphones, head not tracked, 480 frames | 252 | 196 | 186 |
| headphones, head not tracked, 960 frames | 400 | 310 | 291 |
| headphones, head tracked and moving, 480 frames | 792 | 562 | 575 (the same design: nothing folds under a tracked head) |
| headphones, head tracked, turned and at rest, 480 frames | 253 | not measured | 202 |
| the speaker, 480 frames | 215 | 218 | 219 |
| the speaker, 960 frames | 342 | 345 | 350 |

- **One partition** (candidate 1 below, done): the filters' window is their transform's n
  samples, and a filter's last partition holds up to n - b + 1 taps. The 501-tap headphone
  filters are one partition in blocks of 480 on 1024 points (545 fit); `compute_pre`, the lanes
  and the second set of products are gone, and a turned filter is one transform, not two.
- **The transform fitted to the filters** (libspatialaudio's sizing rule): a fixed call's block
  runs on the smallest fast length of at least b + taps - 1 points when that is shorter than
  twice the block: 1536 points instead of 2048 for 501 taps in blocks of 960.
- **Mirrored positions folded** (candidate 6 below, done for the headphones' bed;
  libspatialaudio's symmetric head): two positions at opposite azimuths are two filters on
  their sum and their difference instead of four; a position in the median plane is one filter.
  Only while head tracking is off (a change of the head-tracking mode is a new design, with
  the usual 20 ms crossfade); the sound is the positions' own filters' to about -110 dB.
- **The speaker did not move**: its crosstalk filters are 597 taps at 48 kHz (the 501 of the
  HRTF set plus 1 ms on both sides). 545 fit one partition at 480 frames and 577 fit the
  1536-point transform at 960: 20 taps too many. See "Questions waiting for the user".
- The speaker's two right-hand columns rise by 1 to 2 %: within what a run moves by, and the
  three were always measured in this order. Not looked into.
- The other rows of the README's tables: "Efficiency work", "2026-12-13, the third session".

Stock's own figure moves by 3 to 6 % between runs. Not measured anywhere: a tracked head in
AudioFlinger (it needs a headset with a sensor), and what audioserver's other threads cost in
cycles (only their CPU time: stock 350 to 400 us per 20 ms while it spatializes, LSA 74 to 86
us). Memory (Pss): LSA 43 to 55 MB against stock's 25 to 29 MB. Nobody has listened to any of
it.

### Where the cycles go

**After the port's kernels, before the fourth session's core changes** (the bench's profile on
2026-12-13, night: `simpleperf record -e cpu-cycles -c 200000`, headphones, head not tracked,
480 frames; shares of the LSA calls, the bench's own noise generator and the start left
out): the 11 forward transforms 49 % (`fft::Plan::forward`), the products 17 %
(`State::block_output`), the two inverse transforms 11 % (realfft's and rustfft's four
functions together), copies 6 % (`memmove`: the windows into the transform's buffer, the
history), the port's `spread` 3 %, the input scan 2.7 %, the output pass 1.1 %, everything
else of the port and the core's render under 3 %. Since then the windows are not copied, the
transform is a pass shorter and the scan and the history copy are part of `spread_scan`: not
profiled again.

**The evening's engine** (the bench's profile, headphones, head not tracked, 480 frames, of the LSA calls):
the 11 input transforms 44 % (`fft::Plan::forward`: 18 to 19.5 thousand cycles per thousand
points with the profiler running, at 1024, 1536 and 2048 points alike), the filter products
20 % before the folding (`block_output`), the two inverse transforms 10 % (realfft and
rustfft: about a fifth more per point than the port's own forward transform), lsa-af's own
mixing 8 %, `memmove` 5 %, the input scan 2 %. With the head tracked and moving: the transforms
30 %, making the turned filters 26 % (`worker::Follow::make`), the products 15 %. The
transforms are the floor: a shorter transform needs shorter filters ("Questions waiting for the
user"), and nothing else in the list is above a tenth.

**Before the third session** (kept: the AudioFlinger tables above were measured in this state):

- **On the headset's thread a 10 ms cycle costs a quarter more than a 20 ms one, and a third
  of that is avoidable.** The bench on the phone (one Cortex-A55 at 2.1 GHz, 7.1.4, per 20 ms
  of audio): headphones 504 us in cycles of 480 frames against 402 us in cycles of 960; the
  speaker 429 us against 346 us. The profile at 480 frames (headphones, head still, of the
  whole bench process): the input transforms 29 % (`fft::Plan::forward`), `compute_pre` 14 %,
  `block_output` 14 %, `memmove` 7 %, lsa-af's own mixing 5 %. At 960 frames: transforms 37 %,
  `block_output` 17 %, `memmove` 4 %, lsa-af 6 %, and no `compute_pre` at all. The reason: the
  filters are 501 taps (MIT KEMAR at 48 kHz), a block of 480 holds 480, so every filter is two
  partitions, the second with 21 taps, and the engine keeps lanes of past spectra and sums them
  per block for it.
- **The transforms are the floor of a spatialized bed**: one per input per block, 28 thousand
  cycles for 2048 points on the A55 (13.7 cycles a point; it loads 8 bytes a cycle). A 7.1.4
  bed is 11 of them a block.
- **The FastMixer of the headset's thread is 430 to 490 of every LSA figure there** (it reads
  the mixer thread's pipe and writes to the Bluetooth HAL; stock's spatializer thread writes
  itself). The user chose it ("use 10 ms with fast mixer") and on 2026-12-14, asked whether
  to build without it, refused ("why the fuck will I downgrade my system!!?"): it stays, and
  is not to be put to the user again. What it spends its cycles on: "The metrics record",
  the profile of 2026-12-14.
- **Plain tracks**: the engine no longer runs for them. On the speaker a stereo track still
  costs 35 to 58 thousand cycles over stock and a mono track 76: LSA's place in the cycle
  (AudioMixer writes the track into LSA's slot; AudioFlinger clears the effect, mixer and sink
  buffers; LSA scans the slot for its peak and adds it into the effect buffer; the effect
  buffer is converted into the sink buffer) and LSA's bookkeeping, all with cold caches
  (`render_in` walks 64 source slots, four roles, calls `Instance::begin` on idle engines).
- **A mix cycle runs with cold caches.** What a small path costs on the phone is mostly the
  code and data it brings back, not its arithmetic (a mono track through the plain engine: 11
  thousand cycles in the bench, 108 thousand over stock on the phone). The bench understates
  small paths; for the filters it is close (7.1.4 on headphones at 960 frames: 843 thousand in
  the bench; on the phone the track cost 1178 thousand where a stereo track cost 471).
- **A cycle in which the head has turned** (bench only): 67 thousand cycles per filter at 48
  kHz, 28 making its taps (`hrtf::Bank::filter`: three rows of the bank read cold, a 16-tap
  kernel in 16 passes) and 39 transforming them into place (`Fir::set_pair`), then the first
  chunk rendered with both filter sets; about four times that per filter at 192 kHz.

### Candidates, most promising first

Done on 2026-12-13 (the third session): 1, in full and with the transform fitted to the
filters besides; 6 for the headphones' bed. On 2026-12-14 (the fourth): the port's part of 3.
Open: everything else, and first of all measuring what was done in AudioFlinger (the ROM
build and the phone test: the user's word).

What the fourth session's measurements say about the open ones:

- **The forward transform is where a gain is worth most** (half the render): a pass less
  gave 4 to 7 % of the cycle. Its passes now: the first (radix 4, from the samples), three
  of radix 4 for 1024 points, and the last with the real spectrum's. A radix-4 last pass
  (2048 points, powers of four) is not fused yet (`fft::Plan::real`); two radix-4 passes as
  one of radix 16 need more registers than there are.
- **Candidate 10 (the inverse) is larger than it was thought**: the two inverse transforms
  are 11 % of the render, a forward transform of the same length 4.5 % each before its pass
  was fused. An inverse built as the forward is (planes, the first pass made with the
  real-spectrum step) would save about 3 % of the cycle.
- **Wider product kernels are not the way** (item 1d): 10 and 12 streams at once were no
  faster than 6 and 8 on this core. What the products cost is their loads (8 bytes a cycle).
- **For the cold regime only less memory helps**: the cycle's 250 KB (the windows 45 KB, the
  filters' spectra 45 KB, the spectra's slots 45 KB, the transforms' tables and buffers, the
  code). Shorter filters shrink the first three ("Questions waiting for the user", 3 and 4).

1. **(Done.) One partition per block where the padded transform allows it** (`engine`): overlap-save
   on n points with blocks of b is exact for a partition of up to n - b + 1 taps if the window
   holds the last n samples, not 2b plus zeros. For b = 480, n = 1024 that is 545 taps: the
   501-tap filters fit one partition, and `compute_pre`, the lanes and the second set of
   products go (about a fifth of the headphone path on a 10 ms thread, by the profile). It
   means windows of n samples (`State::win`, `shift_window`, `History::copy_window` for the
   whole-call path) and partitions of n - b taps in `Fir::build` when a level is padded. Check
   with `a_fixed_call_is_one_block_and_exact` (480 with 501 taps and with 545 and 546).
2. **Plain tracks in the output's own layout on the stock path** (patch 0001: `LsaMixer::attach`
   and `prepareTracks_l`). They would cost what stock costs. The user was asked on 2026-12-13
   and has not answered: such a track is then clipped by AudioFlinger's conversion like any
   stock track, where LSA's limiter would have held it back; mono still goes through LSA. Ask
   again before doing it.
3. **LSA's fixed cost per cycle** (`thread.rs`, `LsaMixer.cpp`, `Threads.cpp`): find it first
   (`simpleperf record -g` on audioserver's mixer thread during a stereo track, from the test's
   `KEEP=1` run), then cut what shows: the walk over 64 source slots, `begin` on idle engines,
   the clears of buffers nothing reads, the separate peak scan.
4. **What the FastMixer spends on the headset's thread** (profile it the same way): the pipe,
   the format conversion, the write. Report it; changing the user's choice is theirs.
5. **A turned head** (`hrtf::Bank::filter`, `Fir::set_pair`, `State::render_zl`'s second
   filter): the delay's kernel in one pass over the taps instead of sixteen; the first pass of
   the transform over a filter's zeros skipped; both filter sets' products from one read of
   the input spectra, and only for the pairs that changed. Listed in the Linux repository's
   `docs/superpowers/plans/2026-12-13-android-efficiency.md`.
6. **(Done for the headphones' bed; open for the speaker.) Mirror-symmetric sets with the head
   facing the stage**: for a mirrored pair of positions the two ears' filters are each
   other's (KEMAR is symmetric), so the pair's four products can be two on the sum and the
   difference (the scene's decoder already does this, `sum_diff`). Half the products of the
   paired positions, only while no head turns. The speaker's crosstalk filters mirror each
   other too (to -120 dB, measured), but that design filters feeds and its gain path writes FL
   and FR: A and B need the gain rows folded as well (`design::speakers_mode`). Worth about
   what it gave the headphones (5 to 6 % of the cycle).
10. **The inverse transforms** (two per block, realfft's: about a fifth more per point than
   the port's own forward transform): an inverse of the port's own. About 2 % of the cycle.
11. **A tracked head at 10 ms cycles** costs three times a head that is not tracked (575 us
   against 186): candidate 5, and making the filters is now the larger half of it.
7. **Memory** (the engines' input history and clean copies: done on 2026-12-14, below; the
   rest open): every thread's buses (35 + 64 rows, twice, whatever plays), the HRTF set and
   the bank loaded at every start whatever the device, each engine's 35 output rows, two
   copies of the filter set per tracked design. Read off the sources in the fourth session
   (not measured): the largest single item is each engine's input history, 32768 samples for
   every input, allocated and touched page by page when the instance is made, whatever its
   design reads (`render::Instance::new`: `History::new(n_in)`): 4.6 MB for a Master (35
   inputs), 8.4 MB for Master Ambisonics or Master Objects (64). A thread with a spatial and
   a plain bed holds 9.2 MB of it, and the plain bed's design of gains never reads its
   history. A fixed call of 960 frames with 501-tap filters reads 1536 samples back. This is
   the plan's open "History ring length chosen by the host" ("The pending work", 6): the ring
   is a const parameter of `engine::History` now. The thread's buses matter less since the
   fourth session (a source goes into the engine's history where there is one), but are still
   allocated whole (199 floats a frame of the cycle: 0.76 MB a thread at 960 frames).
   **Done for the history and the clean copies (2026-12-14, after the speaker run):** a
   host's instance allocates its history untouched, the thread's manager declares the inputs
   the attached sources may write, and only those inputs' rings are made resident, off the
   mixer thread, once a design reads the history (`Instance::for_host`, `HostCalls`,
   `Inputs::declare`, `worker::touch_history`, `History::new_untouched`: a ring that never
   carried signal is never written); the clean copies are sized for the thread's cycle. The
   bench process with its engines (48 kHz, 480 frames): headphones 7.1.4 +23.5 MB became
   +19.5, the speaker +26.9 became +22.8, a stereo track alone +16.9 became +11.4; 0 page
   faults in the timed cycles; the same times (159.8, 197.3 and 2.1 us). What is left of the
   gap to stock, read off the first speaker run (37.4 MB after a start against stock's 21
   before anything plays): audioserver's code and read-only data made resident at start
   (`map_code`: the binary is 12.9 MB against stock's 3.1) and the default set's tables
   (5.8 MB), loaded whatever plays.
8. **The speaker's design is built at every start** (1.3 s of a little core even with the
   tables): keep it in the disk cache.
9. **Known to be worse than the scene**: 26 positions together with a 7th-order Ambisonics
   track on headphones, head moving, at 192 kHz: 126 % of an A55 (4 ms cycles) where the scene
   with the bed in it took 74 %. The bed's filters come on top of the scene's.

### The working loop, and what would make it faster

The order that wastes least (times on this PC):

1. Edit, then the host tests: `pixi run cargo test --offline --release -p lsa-af --test render
   -- --test-threads=1` (2 s), `--lib --test no_alloc --test lockfile` (35 s); in the Linux
   repository's `core/`, `pixi run --manifest-path /mnt/User_data/Android_spatial_audio/pixi.toml
   cargo test --offline --release` (10 s to run).
2. The bench on the phone, no audioserver restart, no permission needed: build (3 min 20 s),
   push, and write the tables again whenever `core/src` changed ("How to run things"). Compare
   by cycles: `taskset 1 simpleperf stat -e cpu-cycles ./lsa-bench-final --rate 48000 --frames
   480 ...` (480 for the headset's thread, 960 for the speaker's), and profile with
   `simpleperf record -e cpu-cycles -c 200000` then `simpleperf report --sort symbol` (`-g`
   and `--children` for callers). Since the fourth session: `--cold 8192` (or 512) for a
   cycle with cold caches, `lsa-bench kernels` for the port's kernels alone, and the
   scratchpad's `rows.sh` on the phone for the record's rows, warm and cold, in one go
   ("Scratch material"). A kernel that is to be compared in two forms goes into one
   executable with a switch (an environment variable read once), both run back to back, twice:
   two builds measured minutes apart differ by 2 to 3 % on their own.
3. Only when the bench says so: the ROM tree. Staging and building need the user's word, and
   the session's permission check refused the command until the user granted it as one exact
   string. Ask for both at once, with the command spelled out:
   `cd /mnt/User_data/Graphene_Custom && pixi run build --only integrate_rom ENABLE_LSA_MIXER=1 SYNC=0`
   (2 min 50 s), then
   `systemd-run --user --scope --quiet --collect --unit=graphene-build-$$ -- pixi run bash <m.sh> libmysofa libaudioflinger libaudiopolicyservice libaudiopolicymanagerdefault audioserver lsa_default.sofa lsa_default_tables selinux_policy`
   (2 to 4 min 30 s; `m.sh` is below).
4. The phone test (the user's go-ahead each time; audioserver restarts):
   `MEASURE=1 bash scripts/tests/lsa-mixer/run.sh new` from Graphene_Custom (about 2 minutes),
   with the output of the record connected: LSA alone, set beside stock's figures in "The
   metrics record". With `STOCK=<the recorded run's stock.txt>` before it, the run's last
   table has stock's recorded figures beside LSA's in every row, with the FastMixer added
   ("What is where" names the two recorded files). `stock new` (both in one invocation, 3 min 40 s) only for an output stock
   has no record for. `LSA_MODE=headphones` renders the speaker as headphones.
5. The Linux gate and the bit-identity check last, once, when `core/` is final (30 minutes; do
   not touch `core/` while it runs).

`m.sh` (the scratch copy may be gone):

```sh
#!/usr/bin/env bash
cd /mnt/User_data/Graphene_Custom/grapheneos || exit 1
unset CC CXX CFLAGS CXXFLAGS LDFLAGS
BUILD_NUMBER=$(cat .custom-last-build) || exit 1
export BUILD_NUMBER
export GOMEMLIMIT=${GOMEMLIMIT:-28GiB}   # Soong's analysis is OOM-killed without it
set +eu
source build/envsetup.sh >/dev/null
lunch cheetah-cur-user >/dev/null || { echo "lunch failed"; exit 1; }
m -j10 "$@"
```

`measure.py` reports the busiest `AudioOut_*` thread only. Where only one side has a FastMixer
doing the writing (the headset's thread: stock's spatializer thread has none) its cycles have
to be added, from the raw `X`
lines (`X <track> <thread name>,<pid>,<tid>,<count>,<event>,...` over 5 s: thousands per 20
ms are count / 250000):

```python
import collections, sys
def load(path):
    x = collections.defaultdict(lambda: collections.defaultdict(int))
    for line in open(path, errors="replace"):
        if line.startswith("X "):
            _, label, csv = line.rstrip("\n").split(" ", 2)
            c = csv.split(",")
            if len(c) >= 6 and c[4] == "cpu-cycles" and c[3].isdigit():
                x[label][c[0]] += int(c[3])
    return x
for path in sys.argv[1:]:                      # <run dir>/stock.txt <run dir>/new.txt
    for label, d in load(path).items():
        main = max((k for k in d if k.startswith("AudioOut_")), key=d.get)
        print(path.rsplit("/", 1)[-1], label, main, round(d[main] / 250e3), "+ FastMixer", round(d.get("FastMixer", 0) / 250e3))
```

What would shorten the loop (the fourth session built the first three, as said with each):

- the sum above in `measure.py` itself, so the table the user wants comes out of the run
  (built in the fourth session: its last table); audioserver's other threads in cycles
  (`simpleperf stat --per-thread` over all of them: not built, `suite.sh` counts the mixer
  threads and the FastMixers only, and changing what it counts needs a phone run to check);
- a bench mode that empties the caches between cycles, so a small path's cost on the phone
  shows without a ROM build (built: `--cold`);
- one script for the bench's build, push and tables (the scratchpad's four);
- (built, 2026-12-15: `scripts/tests/lsa-mixer/HeadTracker.java`, a virtual HID head tracker
  that stock and LSA both follow; `HEAD=turn|still` to the object test) a head that turns in
  the phone test, so the tracked path is measured without a sensor.

### What is where (the three repositories committed on 2026-12-15, two of them tagged, not pushed)

- **The fourth session's changes** (committed on 2026-12-15 with the fifth session's; the
  user commits when they ask for it):
  - this repository: `lsa-af/src/kernels.rs` (new), `lsa-af/src/thread.rs`, `engine.rs`,
    `lib.rs`, `bench/src/main.rs` (`--cold`, the `kernels` scenario), `README.md`,
    `docs/design.md`, this file;
  - the Linux repository: `core/src/fft.rs` (`real2`, `real3`, `bins1`, `bins4`),
    `engine.rs` (`Windows::window`, `Fft::forward_of`, the windows in place;
    `History::next_run`, `base_mut`, `pushed`), `fused.rs` (`Written`, `accept_written`),
    `render.rs` (`Instance::input_rows`, `render_written`, `reads_history`; the test
    `inputs_the_host_writes_into_the_history_render_the_same`), and its documents
    (`CLAUDE.md`, `docs/notes.md`, the efficiency plan). For the memory change, after the
    first speaker run: `engine.rs` (`History::new_untouched`, `channel_memory`, `dirty`,
    `populate_write`), `worker.rs` (`Shared::hist*`, `touch_history`, `declare_inputs`,
    `publish`), `render.rs` (`HostCalls`, `Inputs`, `Instance::for_host`, `inputs`,
    `max_sub`; the test `a_hosts_instance_touches_its_history_only_for_a_design_that_reads_it`),
    `fused.rs` (the clean copies' stride from their length); in this repository
    `lsa-af/src/engine.rs` (`Engine::inputs`) and `thread.rs` (`manage` declares the inputs).
  - The Linux gate and the bit-identity check (scratch `verify.sh`, 2026-12-14), before the
    memory change: both plugin kernels identical to v3.0.7, the exports the same, every gate
    step passed (core's tests: 203 in debug, 205 in release, 202 with `out-rows-12`; the
    plugin's 12 in debug and in release; the command's 183; `check_plugin.py` and the
    PipeWire session test with each kernel). Again on the final `core/`, with the memory
    change: the same result (core's
    tests: 204 in debug, 206 in release, 203 with `out-rows-12`; 94 on the phone).
    A third time on 2026-12-14, 10:10 to 10:52, with the filters' cut (`core/` final):
    both kernels identical to v3.0.7, the exports the same, every gate step passed (core's
    tests: 205 in debug, 207 in release, 204 with `out-rows-12`; the plugin's 12; the
    command's 183; `check_plugin.py` and the PipeWire session test with each kernel). On
    the phone: the core's 95 with the aarch64 code (three runs, and the repaired test 20
    times alone), the port's 15 + 1 + 1 + 11 (with `LSA_TEST_SOFA=$PWD/default.sofa`: without
    it the headphone tests render a stand-in and fail, and `warm_up` builds tables for
    minutes). The host's: the core's 207 in release, the port's 15 + 11 + 1 + 1 + 1.
- The ROM tree held a fifth build, of 2026-12-14, 02:30 (the user: "yes, build and measure
  now"; staging 2 min 51 s, the modules 2 min 36 s): frameworks/av at `23e0a004e3` (the three
  lsa-mixer commits, unchanged), audioserver sha256 `ddcf9569e906…` (12,926,248 bytes), the
  engine as the sources are now (both repositories' working trees), its tables beside the
  earlier builds' in `system/etc/lsa/cache`. It ran on the phone's speaker (run `rpT4UR`).
  **And an eighth, of 2026-12-14, 11:35, the one the tree holds now** (the user: "continue
  with the remaining pending work"; staging 2 min 52 s, the modules 2 min 45 s): audioserver
  sha256 `2452e5f8c93c…` (12,942,592 bytes): the seventh build's engine with the status
  line for a cut design, and the port with the tracked head's bank read when head tracking
  is turned on. It ran for the memory figures only (`KEEP=1`, a mono and a 7.1.4 track, 0
  underruns, no crash, no denial); the phone is on its own audioserver again.
  Before it a seventh, of 2026-12-14, 09:01 (the user: "build and
  measure the speaker cut in AudioFlinger"; staging 3 min 9 s, the modules 2 min 34 s):
  audioserver sha256 `cb0c7f700791…` (12,938,688 bytes), the sixth build's engine with the
  speaker's filters cut for a fixed call; it ran on the speaker (run `1VrHbu`).
  Before it a sixth, of 2026-12-14, 03:50 (the user: "build and test remaining"; staging 2 min
  54 s, the modules 2 min 36 s): audioserver sha256 `02b569c8e60b…` (12,934,464 bytes), the
  fifth build's engine with the memory change (the engines' input history per declared
  input, candidate 7). It ran on the speaker too (run `9EgWpM`) and on the Bluetooth headset
  (the user: "headset connected, measure now"; run `Vjn5ji`, 07:13); the phone is on its own
  audioserver again. `addons.conf` says `ENABLE_LSA_MIXER=0`: the
  user's next ordinary build takes it out. In Graphene_Custom two files changed: `scripts/tests/lsa-mixer/measure.py`
  (a last table in the record's unit: thousands of cycles per 20 ms for the mixer thread that
  did the most, the FastMixers and both, stock beside new with the two ratios; checked
  against the recorded raw files of the runs `Fdjd0t` and `HV2Bo9`: the record's figures to
  the unit) and `run.sh` (`STOCK=<a recorded run's stock.txt> MEASURE=1 run.sh new`: LSA
  alone, its tables beside that recorded run of stock). And on 2026-12-14, 07:20, a third,
  `suite.sh`, with `measure.py` again: both now count the audio HAL's process beside
  audioserver (stock's effects run there; "The metrics record", the run `HsMsHP`), and the
  last table is every part and the sum. `measure.py` still reads the earlier raw files (it
  shows "-" for what they did not count). The recorded stock runs: the
  `481465274126` scratchpad's `phone/lsa-mixer-test.Fdjd0t/stock.txt` (the headset, 480
  frames) and `phone/lsa-mixer-test.vbXBwy/stock.txt` (the speaker): audioserver's threads
  only. **The headset's stock record with its spatial audio counted** is the `115003603732`
  scratchpad's `phone/lsa-mixer-test.HsMsHP/stock.txt` (with that run's `new.txt` beside
  it): the one to give as `STOCK=` for a later headset run of a new build. They are scratch
  files: if they are gone, stock's figures are the ones in "The metrics record".
- The phone, `/data/local/tmp/lsa`, since the filters' cut (2026-12-14): `lsa-bench-fit2`
  (the cut as measured; `-fit1` the 864-point trial, `-fit0` a traced build), `core-tests-fit5`
  and `lsa_af-fit5`, `render-fit5`, `no_alloc-fit5`, `warm_up-fit5` (the final sources), the
  tables for them in `cache/` (key `…-3beefa7a1c17e00b`), `fitrows.sh`, `fitrows2.sh`; and
  `/data/local/tmp/lsa-prof` (33 MB: the profile's recordings, the sixth build's symbol
  files, `prof.sh`, `halwatch.sh`). The scratchpad's `fit/` has the rows and traces, `prof/`
  the reports, `phone/lsa-mixer-test.{Vjn5ji,HsMsHP,1VrHbu}` the runs' raw files,
  `gate/` and `verify3.log` the third gate.
- The phone, `/data/local/tmp/lsa`, from the fourth session: `lsa-bench-m1`, `core-tests-m1`,
  `lsa_af-m1`, `render-m1`, `no_alloc-m1`, `warm_up-m1` (the sources as they are now),
  `lsa-bench-s4` and its tests (before the memory change), their
  tables in `cache/` (48 kHz), `rows.sh`, and the session's intermediate executables
  (`lsa-bench-s4base`: the evening's engine with the bench's `--cold`; `-k1` to `-k7`, `-c2`
  to `-c5`, `-b1`, `-p1`: steps and experiments, their tables in `cache/` too, 6 MB each).

- Committed and tagged on 2026-12-15 (the user: "tag and commit"; asked which repositories
  get a tag and under what name, the user chose this repository's `v0.1.0`, its crates'
  version, and the Linux repository's next increment): the Linux repository (`e6ab695e85aa`,
  tag `v3.0.8`: the versions in `core/`, `matrix-plugin/` and `control/`, the gate and the
  bit-identity check run again on those sources, scratch `verify5.log`), the OpenJOC fork
  (`e1e016c8f080`, no tag: its tags are upstream's releases) and this repository (tag
  `v0.1.0`). This repository's and the fork's `Cargo.lock` name `lsa-core` 3.0.8: the ROM
  build runs cargo with `--locked`. The ROM tree's binaries were built before the version
  line changed (nothing in the code reads it). Tags are annotated, `vX.Y.Z`, the crates'
  version, tagged by the commit's author. Not pushed.
- Committed on 2026-12-13 (the user: "commit latest"): the Linux repository (`0ba014d`: its
  `core/`, `docs/superpowers/`, `docs/clean-room-libspatialaudio.md` and `CLAUDE.md`) and this
  repository (`b03293d`). Neither is pushed ("Repositories and git"). This file was changed
  after that commit (the brief of 2026-12-13 and its section, the fourth ROM build, the evening's run on
  the headset): those changes are in the working tree until a later commit carries them.
  `/mnt/User_data/Graphene_Custom` is not a git repository: its files (`scripts/build.sh`,
  `scripts/overlay/lsa/Android.bp`, `scripts/patches/rom/lsa-mixer/`,
  `scripts/tests/lsa-mixer/`, `addons.conf`) are as the sessions left them. "Efficiency work"
  below lists every change.
  The third session changed nothing in Graphene_Custom. The Linux gate and the bit-identity
  check: "Efficiency work", "2026-12-13, the third session".
- The ROM tree holds a fourth build, of 2026-12-13, 22:13 (the user granted the staging
  command; staging 2 min 50 s, the modules 2 min 31 s): frameworks/av at `23e0a004e3` (the
  three lsa-mixer commits, unchanged), audioserver sha256 `f07d00cfbc62…` (12.88 MB), **the
  engine as the sources are now**, its tables under build hash `93f6b0d5245a4935` in
  `system/etc/lsa/cache` (beside two earlier builds' tables: "Gotchas met"). It ran on the
  phone that night on the Bluetooth headset (run `HV2Bo9`), not on the speaker. `addons.conf` says
  `ENABLE_LSA_MIXER=0`: the user's next ordinary build takes it out.
- The phone is on its own audioserver. In `/data/local/tmp/lsa`: `lsa-bench-final` (the engine
  before the third session, with its tables) and `lsa-bench-s3`, `core-tests-s3`, `lsa_af-s3`,
  `render-s3`, `no_alloc-s3`, `warm_up-s3` (the sources as they are now), with the tables of
  both in `cache/` (48 and 192 kHz; the earlier test executables `*-new` are there too).

## Read first

- The approved plan: `/home/aka_vkl/.claude/plans/plan-option-1-use-zany-pumpkin-of-41e5f1c7-855e-4b30-ba60-a333009658c8.md`
  (phases A core split, B engine, C GrapheneOS addons, D OpenJOC; the user's decisions, the
  allocation-free audit, verification V-A to V-D). Two of its points were replaced since: see
  "The user's decisions".
- For the kernels the brief asks for: the header of the Linux repository's
  `core/src/fused.rs`, its `docs/notes.md` ("Fused kernels (2026-12-06)", "Cortex-A55
  efficiency": every measurement and what was tried and not kept), `engine::cmac` and `cmac2`
  with their comments, and `spread` in this project's `lsa-af/src/thread.rs`.
- This project's `README.md` (what it is, how to build and test; "Measurements": the bench's
  figures for the engine as it is now) and `docs/design.md` (what was built, the C ABI, test
  and phone results; "Efficiency after the first measurement in AudioFlinger" and "Head
  tracking" for what changed on 2026-12-12 and 13).
- For work in the renderer: the Linux repository's
  `docs/superpowers/specs/2026-12-12-fixed-call-padded-transform-design.md`,
  `specs/2026-12-13-head-tracked-position-filters-design.md` and
  `plans/2026-12-13-android-efficiency.md` (what was built there for this, and what is open).
- The Linux repository's `CLAUDE.md` (`/mnt/User_data/Linux-Spatial-Audio`): its gate, its git
  rules, its decisions. Any change to `core/` is a change to that repository.
- The user's rules: `~/.claude/CLAUDE.md`. In short:
  - do exactly what was asked;
  - ask in one line before anything extra (fetches, builds, installs, flashes, reboots);
  - never clone or copy anything under `/mnt/User_data` without asking;
  - feedback goes to `/feedback` only, in the third person.

## Where things stand

| Phase | State |
|---|---|
| A: `lsa-core` in `/mnt/User_data/Linux-Spatial-Audio` | Done, verified, committed and pushed (`19e1be8`). What the efficiency work added since: committed on 2026-12-13 (`0ba014d`) and on 2026-12-15 (`e6ab695e85aa`, tag `v3.0.8`), not pushed. |
| B: `lsa-af` engine in this project | Built; tested on the host and on the phone. Committed, with the efficiency work (2026-12-13) and the fourth and fifth sessions' (2026-12-15, tag `v0.1.0`); not pushed. |
| Efficiency: one Cortex-A55 core at 192 kHz (the user, 2026-12-12) | Was done for the committed engine. With the headphones on per-position filters (2026-12-13) every scenario fits but one: 26 positions with a 7th-order Ambisonics track, head moving, at 192 kHz (126 % of an A55). |
| Efficiency against stock in AudioFlinger (the user, 2026-12-12: "This won't do at all") | Under way ("Efficiency work", "The metrics record"): built, tested on the host and on the phone; the engine of 2026-12-13, evening, measured in AudioFlinger on the Bluetooth headset, not on the speaker. Committed on 2026-12-13. The engine of 2026-12-14 (the fourth session: the kernels): measured in the bench and in AudioFlinger (the speaker twice, the headset once, 2026-12-14), then back to back with stock on the headset with stock's spatial audio counted in the audio HAL's process (run `HsMsHP`): a bed 0.38 to 0.47 times stock's cycles, a plain track 1.05 to 1.18 times. Not committed. |
| C: GrapheneOS addons in `/mnt/User_data/Graphene_Custom` | C1 begun ("Phase C so far"): build side done, 4 patches written, compiled in the tree and run on the phone without flashing (2026-12-12): plays, spatializes 5.1 and 7.1.4 on the speaker; measured against stock; not listened to. C2-C4 not started. |
| D: OpenJOC scene mode | Not started (after C1). |

Nothing here changes a phone's sound yet: the engine runs only as test executables and a bench
pushed over adb.

## Repositories and git

| | Linux Spatial Audio | This project |
|---|---|---|
| Path | `/mnt/User_data/Linux-Spatial-Audio` | `/mnt/User_data/Android_spatial_audio` |
| GitHub | `akavkl/Linux-Spatial-Audio` | `akavkl/Android-Spatial-Audio` (public) |
| Local `main` | `e6ab695e85aa` (2026-12-15, tag `v3.0.8`) on `0ba014d` (2026-12-13: the efficiency work for the port) on `19e1be8` | the commit tagged `v0.1.0` (2026-12-15) on `b03293d` (2026-12-13) |
| On GitHub | `19e1be8` (pushed by the user): `0ba014d`, `e6ab695e85aa` and the tag `v3.0.8` are not pushed | `8744d10` (the README): the licence commit, the later ones and the tag `v0.1.0` are not pushed |

- **One renderer.** `lsa-core` is a crate in the Linux repository's `core/`; the Linux plugin
  and this engine build it from there. Nothing of it is copied here. This project reaches it
  by path (`lsa-af/Cargo.toml`, `bench/Cargo.toml`, `pixi.toml`'s `LSA_REPO`).
- **Two commits for a change on both sides.** `lsa-af` uses the core's internal interfaces.
  Each commit here names, in its message, the core commit it was verified against
  (`19e1be879fc92a95161c805dd942bfcc145a4bec7134d93ec235f78b81adaf96` up to the licence
  commit; `0ba014d68623c361d17cd2e54680c0261c020c301c2cff693882650490112868` for the commit
  of 2026-12-13, `e6ab695e85aa6e88394757aa4b810e6f62008498d13ad6225e72b38c31a8688a`
  (`v3.0.8`) for the one tagged `v0.1.0`).
- **Conventions, both repositories** (the user, 2026-12-12): SHA-256 object format, branch
  `main`, author Swarnim Sushobhit Lakra with the address the existing commits carry, no
  co-author trailer. Commit and push only when the user asks.
  - Here the author is this repository's local `user.name` / `user.email`.
  - The Linux clone has no repo-local identity (git would use the global GitHub one): pass
    the author with `git -c user.name=... -c user.email=...`, as its `CLAUDE.md` names it.
- **Pushing is the user's.** Their GitHub key has a passphrase and the session's shell has no
  SSH agent: a push from the session fails ("Permission denied (publickey)"). Do not look
  into their key files. Give them the command:
  `git -C <repo> push git@github.com:akavkl/<Repo>.git main`.
  - This repository has no `origin` configured (pushes go by address). The Linux clone's
    `origin` is the HTTPS address, so its local `origin/main` still reads one behind.
  - Both GitHub repositories can be read without a login
    (`git ls-remote https://github.com/akavkl/<Repo>.git`).
- This project's `main` holds GitHub's own "Initial commit" merged in
  (`451c66a`, as the Linux repository did with its GitHub commit): no force push was used.
- Not in git here: `third_party/libmysofa-1.3.5.tar.gz` (199 MB; `.gitignore`), `target/`,
  `.pixi/`.
- Licence: CC BY-NC-SA 4.0 in both (`LICENSE`).

## What exists

### The core (`lsa-core` 3.0.8 since 2026-12-15, tag `v3.0.8`, `e6ab695e85aa`; split out in `19e1be8` as 3.0.7; the efficiency work since, `0ba014d`: "Efficiency work")

- `core/` holds everything but the PipeWire, WirePlumber and LADSPA glue. The plugin
  (`matrix-plugin/`) keeps `lib.rs`, `ffi.rs` and `wp_state.rs`. `control/` still compiles
  `core/src/{positions,config,eq}.rs` and `virt.rs` through `#[path]` / `include_str!`.
- Additions for this port, none used by the plugin:
  - `cache::set_dir`, `State::reset`, `Objects::with_count`, `Instance::{with_objects,
    restart, set_scene_add, scene_turn_mut}`, `config::DeviceFacts` / `Config::from_facts`,
    the `out-rows-12` feature;
  - aarch64: the FMA cfg, FPCR.FZ in `DenormalGuard`, `map_code` with the runtime page size,
    no libmysofa link attribute on Android;
  - the efficiency work: `Config::fixed_quantum` (`Fir::new_for`, `call_block`,
    `whole_calls`), `fft.rs` (the forward transform on aarch64), the aarch64 `cmac`,
    `objects.rs` (`settled`, `eval_scaled`, the `neon` tile kernel, `encode_plus`,
    `encode_turned`), `rotation.rs` (`matrix` with its factor table, `Turn`,
    `rotate_scene_at`).
- The plugin's output is bit-identical to v3.0.7 (both kernels, 9 runs x 108 calls), the
  exports are the same, and every gate step passes (core's tests: 192 pass, 194 in release,
  191 with `out-rows-12`). That was checked on the committed tree.
- Its documents: the repo's `CLAUDE.md` ("Core crate" bullet, the transform decision),
  `docs/notes.md` ("Cortex-A55 efficiency": every measurement and what was tried),
  `docs/superpowers/specs/2026-12-12-core-crate-design.md`,
  `docs/superpowers/plans/2026-12-12-core-crate.md` (its checklist: done and open).
- Open there (spec A2/A4, not built): the features `mysofa`, `objects` and `scene` (phase D's
  OpenJOC build needs `objects`); the History ring length chosen by the host; the bed
  source mask.

### The engine (this project)

- Layout:
  - `lsa-af/src/`: `lib.rs` (C ABI), `ctx.rs` (context, manager thread, mailbox, boot warm-up),
    `thread.rs` (per mixer thread), `engine.rs`, `control.rs`, `pose.rs`, `layout.rs`,
    `devices.rs`, `audit.rs` (`rt-audit` feature);
  - `lsa-af/include/lsa_af.h`;
  - `lsa-af/tests/`: `no_alloc`, `render`, `warm_up`, `lockfile` (host only);
  - `bench/` (`lsa-bench`: scenarios `hp-714`, `hp-all`, `spk-714`, `plain-51`, `plain-20`,
    `plain-10`; `--still`, `--turned`; prints median, p99, largest and mean cycle);
  - `tables/` (`lsa-tables`: an HRTF set's tables written on the build host for the image);
  - `third_party/libmysofa-1.3.5/` (the release's source; SHA-256 of its tarball beside it).
- Toolchain: `pixi.toml` (rust 1.98.1, rust-std aarch64-linux-android, cmake, ninja, NDK r29
  where it lives). The Linux repository's checks run with
  `pixi run --manifest-path /mnt/User_data/Android_spatial_audio/pixi.toml ...`.
  `.cargo/config.toml` builds the phone target with `-C target-cpu=cortex-a55`.
- Departures from the plan (recorded in `docs/design.md`):
  - on headphones the bed is Linux's Master with per-position filters that follow the head,
    and only Ambisonics go through the scene, which is turned in the core (the user's
    decisions of 2026-12-12; the plan's B4 had the bed as objects re-committed per pose);
  - plain sources are mixed without an engine where the engine would change nothing;
  - one lsa-core worker per instance, as on Linux, instead of one per audioserver;
  - the C ABI grew: the initial device at create, an output stride, device addresses,
    `lsa_set_stereo`, `lsa_get_parameter`, file messages.

### Results (details and tables: `docs/design.md`, "Efficiency" and "On the phone")

The figures below are the committed engine's (the bed as objects in the scene). The engine as
it is now: `README.md`, "Measurements".

- One Cortex-A55 core, 4 ms cycles, p50 / p99 of the cycle (p50 before the efficiency work):
  - 192 kHz: headphones 7.1.4 62.8 / 66.8 % (121 %); 26 positions + order 7 73.7 / 78.2 %
    (230 %);
  - 96 kHz: 32.7 / 41.8 % and 38.8 / 48.9 %; 48 kHz: 17.2 / 22.2 % and 19.7 / 24.8 %;
  - head turned and at rest, 7.1.4 at 192 kHz: 53.4 %, as facing the stage.
- Cortex-A78 at 192 kHz: p99 18.0 % and 20.5 %: the plan's acceptance (p99 at most 25 % on an
  A78) holds everywhere.
- Zero allocator calls and zero page faults on the mixer thread's paths, host and phone.
- These are the render call alone, in a bench at ordinary priority. AudioMixer's own work and
  the behaviour inside audioserver are not measured yet (the plan's V-C).
- Where the rest of the time is (26 positions + order 7 at 192 kHz, of the cycle): transforms
  21 %, partition sums 14 %, the bed's tile kernel 12 %, the scene's rotation 8 %, copies 5 %,
  bus mixing 4 %. Tried and not kept: hand-ordered coefficient loads, prefetching, a compact
  per-tile layout (`docs/design.md`, "Tried and not kept").

## The user's decisions (2026-12-12; the plan's own are in the plan)

- The render must fit one Cortex-A55 core at 192 kHz, data oriented, before phase C.
- "Rotate the scene": the bed is encoded once and lsa-core turns the summed scene per head
  pose. Replaces the plan's B4.
- "Hand-written, aarch64 only": the engine's forward transform there is lsa-core's own
  `fft.rs`; rustfft and realfft stay for everything else.
- "Build the two remaining gains too": the turn at rest folded into the bed's gains (built);
  hand-ordered loads (built in scratch, measured, not kept).
- This project is its own repository with the Linux repository's conventions; the tarball
  stays out of git; the licence is the Linux repository's.
- Phase C's three questions, answered 2026-12-12:
  - **Patch authoring:** commits in the ROM tree's own repositories, exported with
    `git format-patch --zero-commit`, each repository left on its original HEAD. No worktree
    copy. (How it is done without touching the tree's files: "Phase C so far".)
  - **The app and the adb commands:** reuse Linux's `spatial-audio` command logic. That means
    a change in the Linux repository: `control/`'s settings editing and command parsing
    (`ini.rs` 609 lines, `lists.rs` 204, `fmt.rs` 115, `cli.rs` 777) separated from `pw.rs` and
    `watch.rs` (PipeWire, inotify; `cli.rs` uses `pw::Session` and `watch::Watcher`, and the
    crate depends on `pipewire` and `inotify` unconditionally), then its gate and a commit.
    Not started. Where the reused code runs on the phone (in the app through JNI, or in
    audioserver) is not decided. What is already there: `cli::run(args, paths, live, io)` takes
    everything live through `trait Live` (`cli.rs:102`; `RealLive` is the PipeWire and
    inotify one, the tests have their own), and `ini::update` / `write_beside` / `write_edits`
    work on files under `state::Paths`. So the split is `pipewire`, `inotify`, `pw.rs`,
    `watch.rs`, `RealLive` and the GUI behind cargo features, and the phone side gives `run`
    its own `Live` and a private copy of the settings files to edit (fetched with
    `LSA_KEY_GET`, sent back with `LSA_KEY_PUT` and `LSA_KEY_COMMIT`).
  - **Mono** (2026-12-12): "Mono is to be treated as front centre." A mono track is LSA's
    like any other, attached with its mono mask (`layout::parse` makes it the front centre),
    spatialized or not. Its consequence, as put to the user with the question: where the
    device has no centre, the plain path pans it between FL and FR, 3 dB lower on each than
    stock Android's mono on both speakers (and than a mono fast track, which the FastMixer
    still plays).
  - **The input history:** stays 32768 samples per input channel for now (no core change;
    latency plus distance delay up to `RING - MAX_N` = 24576 samples). To be looked at again
    once audioserver's memory is measured on the phone.

## Questions waiting for the user

**One, put to the user on 2026-12-15 and not answered yet: the deep-buffer output.** Its HAL
buffer is 960 frames, so its thread mixes 20 ms and has no FastMixer, with LSA as on stock;
no patch in AudioFlinger can give it 10 ms. Mono and stereo media play there (audio policy
picks it for music). Plain, they pass through LSA without an engine. With stereo
spatialization on (`ENABLE_STEREO_SPATIALIZATION_TOGGLE`), LSA spatializes a stereo track
where it plays, which is that thread: a 20 ms cycle, against "use 10 ms with fast mixer". The
way to 10 ms there is audio policy not choosing the deep-buffer output for media while LSA
runs: stereo then plays on the primary output's thread (10 ms, its FastMixer). What it would
cost, from the records: a plain stereo track on the deep-buffer thread is 100 thousand cycles
per 10 ms of audio (the ninth build); a 5.1 bed on the 10 ms thread is 346 to 400 with 152 to
172 more in the FastMixer (the twelfth). Not built, not measured for stereo.

Otherwise none that a measurement can answer. Five were listed here until 2026-12-14; the user then
said that what can be measured is to be measured, the change to the sound included ("How the
user wants it done and reported"). What each came to:

1. **Plain tracks in the output's own layout on the stock path** (stock's clipping in place
   of LSA's limiter): **no.** The profile in AudioFlinger ("The metrics record") has LSA's
   own code at 41 thousand cycles per 20 ms of a plain stereo track's 2797 (1.5 %), and
   LSA's mixer thread below stock's in every plain row (511 against 848, 712 against 1088,
   961 against 1141 on the headset). The stock path would save those 41 and lose the
   limiter.
2. **The engine in AudioFlinger again.** The evening's engine (2026-12-13) ran on the
   Bluetooth headset (the user: "test now"; run `HV2Bo9`, "The metrics record"), not on the
   speaker. The engine of 2026-12-14 (the fourth session) was built into the ROM tree and
   ran on the speaker twice and on the headset once on 2026-12-14 (the user: "yes, build and
   measure now", "build and test remaining", "headset connected, measure now"): answered
   and done, and so is the profile (the user, 2026-12-14: "yes, do the profiling run, audit
   and fix any issue you find"; on the headset, "The metrics record").
   **Asked from it and answered: the headset's thread keeps its FastMixer.** It costs 423
   to 564 thousand cycles per 20 ms and is the whole distance to stock for plain tracks. The
   user, asked on 2026-12-14 whether to build without it: "why the fuck will I downgrade my
   system!!?". Not to be asked again.
3. **The speaker's crosstalk filters shorter: yes, measured, done** (2026-12-14; the core's
   `engine::fitted_cut`, `Fir::new_for_cut`, `cut_taps`). The filters are built with 597 taps
   at 48 kHz (the set's length, its worst direction's, and the modelling delay on both
   sides); measured one by one, each to the tap where less than -40 dB of its energy is left
   (`hrtf::TAIL_DB`, the rule the set's own length follows), the longest needs 458, 482 with
   the fade-out. A fixed call's filters are cut to all the taps its cheaper block holds: 577
   for a 20 ms cycle (1536 points where 597 took 2048), 545 for a 10 ms cycle (one partition
   of 1024 points where 597 took two), 576 for a 4 ms cycle (three partitions where 597 took
   four). The plugin on Linux, which is not called with a fixed length, renders them whole.
   - What it saves, the bench on the phone (one A55 at 2.1 GHz, a 7.1.4 bed, median us of
     the LSA calls, without / with, two runs each): 20 ms 325.1 and 321.5 / 240.2 and 241.0
     (0.74x); 10 ms 200.0 and 194.4 / 153.0 and 153.0 (0.78x); 4 ms 104.7 and 105.1 / 93.3
     and 93.3 (0.89x). With every cache level emptied: 435.8 and 435.6 / 334.5 and 336.1,
     279.6 and 278.3 / 226.2 and 225.5, 168.4 and 166.3 / 152.2 and 150.8.
   - What it does to the sound (`render`'s test
     `a_fixed_calls_cut_filters_stay_within_the_tail_limit`: every position's impulse
     through the cut design and the whole one, 68 paths from a position to a speaker): the
     largest difference is -51.5 dB of a path's energy at 20 ms, -43.7 dB at 10 ms, -51.0 dB
     at 4 ms; the largest change of an octave's level +0.06 dB, +0.21 dB (the 63 Hz octave
     of one path) and +0.06 dB. The test holds -40 dB and a quarter of a decibel per octave.
   - **A plain cut was coming out wrong at the low end**, and only the octaves showed it:
     -53.3 dB over all of the worst path, and that path's 63 Hz octave 1.0 dB lower, its
     125 Hz octave 0.3 dB lower (a tail is the slow end of a response; cutting it takes from
     the filter's sum, its gain at 0 Hz). The cut now puts what it took from each filter's
     sum back as a smooth bump over the fade's taps.
   - In AudioFlinger: "The metrics record", the run `1VrHbu`.
4. **The headphones' filters at 289 taps for 10 ms cycles: no, measured.** By the same rule
   on each position's two ears (62 filters of the default set at 48 kHz) the tail points
   run from 97 to 325 taps: the bed needs 349 with the fade-out, and 13 of the 62 need more
   than the 265 a 289-tap filter keeps whole. A transform between 768 and 1024 points that
   holds them was built and measured (864 points: the port's transform with three passes of
   radix 3; 385 taps; the output within -42.1 dB over all and 0.09 dB per octave): 158.2
   and 160.2 us against 161.6 and 160.1 on 1024 points, 167.1 and 165.9 against 167.4 and
   168.7 with the core's two cache levels emptied. No gain, so it is not in the code. For a
   4 ms cycle (192 frames) the same measurement does cut the headphones' filters, to 384
   taps (two partitions where 501 took three): 91.9 us to 79.0 (0.86x), within -41.0 dB and
   0.03 dB per octave. A tracked head's filters are replaced as it turns and are not cut.
5. **The bed in a 3rd-order scene that turns with the head: no.** At rest it takes 16
   transforms a block where the positions' own filters take 11, and it gives up what the
   user chose on 2026-12-12 (a position's own HRIR). What a moving head costs is to be
   reduced inside that choice (candidates 5 and 11).

Still a question, and not one a measurement makes: where the app's reused command code runs
on the phone (the app through JNI, or audioserver). It is asked when the app is built.

(The user's go-ahead is needed each time something runs on the phone: the test
restarts audioserver. Given for 2026-12-12's runs: "Test on the phone now", that night for the
intermediate engine, and on 2026-12-13 for the final one: "Build and measure now".)

Settled by the compile check: Soong accepts the engine's licence as declared
(`SPDX-license-identifier-CC-BY-NC-SA-4.0` in `scripts/overlay/lsa/Android.bp`) in a module
build. Whether the release packaging's licence steps do is not known yet.

## Phase C so far (2026-12-12; compiled in the tree, run on the phone from a bind mount)

**On the phone** (the user: "Test on the phone now"; Pixel 7 Pro on the tree's build
2026121102, its speaker, nothing flashed): `scripts/tests/lsa-mixer/run.sh new`
(`run.sh`, `suite.sh`, `LsaPlay.java` there; its header describes the output).
- What it does: pushes the tree's `audioserver`, `libaudiopolicymanagerdefault.so`,
  `libaudiopolicycomponents.so`, `libaudioprocessing.so` (the four files that differ from the
  phone's) and the default SOFA file; as root copies them to a tmpfs in init's mount
  namespace, gives each the label of the phone's own file and bind-mounts it over that;
  adds the two `audioserver_data_file` rules to the live policy (`ksud sepolicy patch`, until
  a reboot); makes `/data/misc/audioserver/lsa` with a `settings.ini` naming a copy of the
  SOFA file (the ROM's `/system/etc/lsa/default.sofa` cannot be mounted where the phone has
  no file); restarts audioserver; plays a track per layout and rate (`LsaPlay`: noise at
  -90 dBFS, media usage, float, streaming) and reads `dumpsys media.audio_flinger` during
  it; counts crash, panic and denial lines in logcat; then unmounts, removes the directory
  it made and restarts audioserver. `KEEP=1` leaves the tree's audioserver running
  (`run.sh restore` or a reboot ends it).
- The result (the last run, 31 s):
  - audioserver kept its pid; 0 crash or panic lines; 0 audioserver SELinux denials;
  - LSA mixes 3 of the 7 mixer threads: io 13 (PRIMARY|FAST, with the FastMixer), io 21
    (DEEP_BUFFER), io 45 (FAST|RAW). Not io 37 (haptic channel), io 53 (INCALL_MUSIC), io 69
    (VOIP_RX), and no track of io 61 (no flags, device TELEPHONY_TX: `LsaMixer::mTelephony`);
  - mono and stereo at 48 and 44.1 kHz: on io 21, LSA's plain bed (pass-through), 0
    underruns; 5.1 at 48 and 44.1 kHz and 7.1.4 at 48 kHz: on io 13, LSA's spatial bed in
    speakers mode, latency 48 frames (in the thread's latency), 0 underruns;
  - the Java side (the phone's own, unchanged): levels 0 and 1 found, speaker and headphone
    added as compatible devices, "can spatialize media 5.1:true on device: speaker", level
    set to 1; the Spatializer's dump: "create with LSA", active tracks 0 to 1 to 0 around a
    5.1 track.
- **Not covered**: nobody listened (the tracks are inaudible by design); no level or
  allocation measurement; no headphones, Bluetooth or USB route; no head tracking; no session
  effect; nothing above 12 channels.

**Stock against LSA, the same tracks** (the user: "run the stock-versus-new measurement now",
2026-12-12): `MEASURE=1 scripts/tests/lsa-mixer/run.sh stock new` (`measure.py` makes the
tables from `suite.sh`'s raw lines). One run each, 9 s a track, noise at -90 dBFS on every
channel (every channel live: LSA's dearest input), the phone's speaker, cores and clocks as
the governor chose them (mostly A55s at 0.5-0.8 GHz on average), 0 underruns and 0 delayed
writes in both.

Per 20 ms mix cycle, the mixer thread that plays the track (deep buffer for mono and stereo,
primary for the others); cycles and instructions from simpleperf over 5 s of the track, CPU
time from the thread's schedstat over the whole track:

| Track | Stock: kcycles / kinstr / CPU ms | LSA: kcycles / kinstr / CPU ms | LSA / stock, cycles | LSA does |
|---|---|---|---|---|
| mono 48 kHz | 346 / 81 / 0.48 | 448 / 154 / 0.63 | 1.30 | pass-through |
| stereo 48 kHz | 399 / 68 / 0.33 | 516 / 144 / 0.45 | 1.29 | pass-through |
| stereo 44.1 kHz | 634 / 260 / 0.92 | 778 / 347 / 1.24 | 1.23 | pass-through |
| 5.1 48 kHz | 283 / 53 / 0.51 | 814 / 404 / 1.46 | 2.87 | spatialized (speaker) |
| 5.1 44.1 kHz | 536 / 252 / 0.94 | 1341 / 976 / 2.56 | 2.50 | spatialized, 6 channels resampled |
| 7.1.4 48 kHz | 316 / 69 / 0.53 | 1372 / 838 / 2.53 | 4.34 | spatialized (speaker) |

- Stock's mixer thread spends about 300 thousand cycles a cycle whatever it mixes, at 0.2
  instructions a cycle (waking on a cold core, the HAL write, the bookkeeping): its downmix
  of 5.1 or 7.1.4 is not visible in it. What LSA adds: about 110 thousand cycles for a
  pass-through track, 530 for 5.1 and 1060 for 7.1.4 spatialized for the speaker.
- The 7.1.4 figure is the bench's (speaker 7.1.4, 2.9 % of 4 ms on an A55 at 2.1 GHz: 1.2
  million cycles per 960 frames): the engine costs in audioserver what it costs in the bench.
  It is 12.7 % of the 20 ms cycle in CPU time because the thread ran at 0.56 GHz on average.
- AudioFlinger's own processing time per cycle on the primary mixer thread, over the whole
  run: stock 0.34 ms on average, 3.5 ms at most; LSA 2.06 ms on average, 9.3 ms at most.
- The FastMixer costs the same in both (1.4-1.6 ms of CPU per 20 ms). All of audioserver's
  threads together: 1.3 times stock's CPU time for mono and stereo, 1.7-2.0 times for the
  multichannel tracks; the first spatialized track adds 0.56 s once on a worker (the speaker
  design).
- Memory, audioserver's Pss: stock 20.3 MB idle, 22-25 MB playing. LSA 67-69 MB just after
  the start (the HRTF tables being built), 46-48 MB playing pass-through (+24 MB), 54-60 MB
  with the speaker's spatial engine (+29 to +35 MB). No swap. The binary is 12.8 MB against
  3.1 MB.
- After a start audioserver with LSA used 14.6 s of CPU in 14 s (the warm-up thread, nice
  10, no disk cache in this test: the test's directory is new each time); stock 1 ms.
- Latency LSA adds: none in pass-through, 48 frames (1 ms) spatialized for the speaker.
- Not in it: headphones (the bench's dearest case), tracks at rest or silent channels, a
  second run, pinned cores, power.
- What the phone found, fixed in the patches:
  - the device mode never reached LSA (5.1 played on the plain bed, `generation 1`):
    `attributes_initializer()` leaves `source` at `AUDIO_SOURCE_DEFAULT`, and
    `getDevicesForAttributes` answers attributes with a source by input devices. The hook
    sets `AUDIO_SOURCE_INVALID`;
  - the telephony uplink thread (io 61) has no flag that tells it apart: `LsaMixer` attaches
    no track while the thread's only devices are `AUDIO_DEVICE_OUT_TELEPHONY_TX`.
- What the test itself got wrong first (for the next test of an executable): a file
  bind-mounted from `/data` cannot be started by init (`/data` is nosuid:
  `avc: denied { nosuid_transition }`), so audioserver did not come back for about five
  minutes until `suite.sh restore`; an app_process tool must end with `System.exit`; a
  mounted file that is running needs `umount -l`. `suite.sh` now gives a start 20 s and puts
  the phone's own audioserver back by itself.
- Small things seen: LSA's status prints `mode Some(Speakers)` (the `Option`'s debug form,
  `lsa-af/src/lib.rs`'s status); the idle telephony thread is still listed there.

**The compile check** (the user: "Run it now", 2026-12-12):
- `pixi run build --only integrate_rom ENABLE_LSA_MIXER=1 SYNC=0` (2 minutes): the build's own
  `git am` applied the three frameworks/av patches and the sepolicy patch, `stage_lsa` staged
  the engine.
- Then, in a systemd scope through pixi (scratch `m.sh`: `source build/envsetup.sh`, `lunch
  cheetah-cur-user`, `BUILD_NUMBER` of `.custom-last-build`, `m -j10`): `libmysofa
  libaudioflinger libaudiopolicyservice libaudiopolicymanagerdefault audioserver
  lsa_default.sofa selinux_policy`. 387 steps, 4 min 13 s, no error, no warning in the
  changed code, at the first compile.
  - `audioserver` (12.8 MB) defines 18 of the 20 `lsa_*` functions (`lsa_thread_reconfig` and
    `lsa_set_stereo` have no caller yet and were dropped at link) and `mysofa_load`;
  - `/system/etc/lsa/default.sofa` is a regular file; `plat_sepolicy.cil` of the user build
    has the two `audioserver_data_file` rules; the neverallow checks pass.
- **The tree is left with the lsa-mixer patches applied** (frameworks/av `3400dd9f1a`,
  system/sepolicy `6b518c6f9d`, in `.custom-rom-patches`) and the built modules in `out/`.
  frameworks/av also has three files changed and not committed (`LsaMixer.{h,cpp}`,
  `AudioPolicyService.cpp`): the two fixes the phone test led to, so that the tree's files
  equal what the patch files now give (checked: no difference from the regenerated series'
  last commit). `addons.conf` still says 0: the user's next ordinary build takes all of it off
  again (`reset_rom_projects keep` resets both projects with `git reset --hard` and applies
  the other addons' patches anew, so they recompile).
- **Soong's analysis and memory**: the first `m` was killed by systemd-oomd after 3 minutes
  (25.8 GB RAM, 23.8 GB zram swap, both past 90 %). The journal shows the same on 9 December
  (three kills, two passes). With `GOMEMLIMIT=28GiB` in the environment, which this tree's
  `soong_ui` passes to `soong_build` (build/soong `9c59a5a13f`), it passed with 26.5 GB RAM
  and 8.2 GB swap. `scripts/build.sh` does not set it (not changed: the user's script).
- clang-tidy did not run in this build (libaudioflinger has `tidy: true` with errors; it
  runs with `WITH_TIDY=1` or in checkbuild).

In `/mnt/User_data/Graphene_Custom` (not a git repository: plain files):

- **Build side** (done; run against a stand-in tree in scratch):
  - `scripts/build.sh`: `stage_lsa` (after `stage_openjoc`, called from `phase_integrate_rom`),
    `ENABLE_LSA_MIXER` in `ADDONS`, `lsa-mixer:ENABLE_LSA_MIXER` last in `ROM_PATCH_FEATURES`
    (so its patches are written on top of every other addon's), `external/lsa` and
    `external/libmysofa` on both `rm -rf` lists, the preflight line.
  - `scripts/build.conf`: `LSA_ANDROID_DIR`, `LSA_REPO`.
  - `scripts/overlay/lsa/Android.bp` (`liblsa_af` as `cc_prebuilt_library_static`,
    `liblsa_af_headers` for code linked where liblsa_af already is, `lsa_default.sofa` as
    `prebuilt_etc` into `/system/etc/lsa/`),
    `scripts/overlay/libmysofa/` (`Android.bp` with upstream's source list, and `gen/config.h`,
    `gen/mysofa_export.h`: the two headers its CMake build generates).
  - `addons.conf`: the `ENABLE_LSA_MIXER` block, **0**. With 0 a ROM build is as before.
  - `stage_lsa` runs `cargo rustc --locked -p lsa-af --target aarch64-linux-android --release
    --crate-type staticlib` in this project with `-C target-cpu=cortex-a55` (given in
    `CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS`), target directory `out/lsa` in the tree:
    2 minutes the first time, 0.2 s after; `liblsa_af.a` is 20 MB and exports the header's 20
    functions. The default SOFA file is hard-linked (an install rule copies a symlink as a
    symlink), libmysofa's `src/hrtf`, `src/hdf`, `src/resampler` are symlinked.
  - libaudioflinger takes `liblsa_af` and `libmysofa` as `whole_static_libs` in its static
    variant (the one audioserver links), as it does `libpshutils`, and `libz` through
    `libaudioflinger_dependencies` (patch 0001's `Android.bp` part).
- **Patches** in `scripts/patches/rom/lsa-mixer/` (author `Custom build <build@localhost>`,
  no trailer, as the other house patches):
  - `frameworks/av/0001-audioflinger-LSA-mixes-the-tracks-of-the-mixer-threa.patch`
    (about 515 lines added: `services/audioflinger/LsaMixer.{h,cpp}` new; `Threads.{h,cpp}`,
    `AudioFlinger.cpp`, `Android.bp`). Written on frameworks/av `52ea5c517c` (every enabled
    addon's patches applied). Its commit message describes it; in short:
    - `createTrack_l` attaches a track that is not fast (`lsa_source_attach`);
      `prepareTracks_l` sets its `MIXER_CHANNEL_MASK` to the track's own mask and its
      `MAIN_BUFFER` to the slot, flags it active, and sets `mEffectBufferValid`;
      `threadLoop` calls `lsa_render` into `mEffectBuffer` before the first global chain (or
      after the loop); deleted track ids detach after `mAudioMixer->destroy`;
    - `MixerThread::lsaCreate` (constructor, and `checkForNewParameter_l`'s reconfiguration,
      which attaches the tracks again): `mType == MIXER` only, no haptic channels, not
      `VOIP_RX`, `INCALL_MUSIC`, `ULTRASOUND` outputs;
    - devices from `MixerThread::createAudioPatch_l`, `lsa_standby` from
      `MixerThread::threadLoop_standby`, latency in `MixerThread::correctLatency_l`, dumps;
    - the effect buffer stays in use 2 s after the last mixed cycle (`LsaMixer::hasTail`:
      the engine renders a role that long after its last source);
    - `LsaMixer::attach` leaves a track of more channels than
      `AudioMixerBase::MAX_NUM_CHANNELS` (`FCC_LIMIT`, 12) to the stock path: at its own mask
      it would hit `getTrackHook`'s `LOG_ALWAYS_FATAL_IF(channelCount > MAX_NUM_CHANNELS)`
      (AudioMixer itself accepts any valid mask, because it used to downmix first).
  - `frameworks/av/0002-libaudioprocessing-clear-a-mono-track-s-whole-resamp.patch`:
    `track__Resample` cleared `mMixerChannelCount` channels of the temporary buffer, but a
    mono track's resampler writes stereo frames (`AudioResamplerDyn.cpp:638`, "Mono -> Mono is
    not supported") and adds into it; with a mono track mixed to one channel (every
    resampled mono track on an LSA thread) half of it stayed from earlier cycles. It
    clears two channels for `MIXTYPE_STEREOEXPAND`.
  - `frameworks/av/0003-audiopolicy-the-Spatializer-framework-drives-LSA.patch` (322 lines
    added, 11 files; its commit message describes it):
    - `SpatializerHelper::isLsaMixer()` (`common/managerdefinitions`, returns true: the patch
      is the switch) with `getModeForDevice`, `haveSpatializationMode`,
      `isChannelMaskSpatializedByLsa` (more than two positions; full-sphere ACN of 4 to 64
      channels);
    - `AudioPolicyManager`: `canBeSpatializedInt` without the SPATIALIZER profile (a mode for
      every device instead; no devices: true, which is what creates the Spatializer at
      start), `getOutputForDevices` sets `isSpatialized` and goes on to the ordinary output
      (not for direct, offload or preferred mixer attributes),
      `checkSpatializedClientsReroute` returns at once. `mSpatializerOutput` stays null, so
      `shouldBeSpatialized`, `getSpatializerOutput` and `checkVirtualizerClientRoutes` are
      never reached;
    - `AudioPolicyService::doOnCheckSpatializer` (level changes and every routing update):
      media's devices to `Spatializer::onRoutedDevices` (`lsa_set_device_mode` per device type
      with a mode), then `doOnUpdateActiveSpatializerTracks`; `getActiveTracksMasks_l` counts
      spatialized clients on every output;
    - `Spatializer`: `create` makes it with `mLsa` and `loadLsaConfiguration` (levels NONE and
      MULTICHANNEL, modes BINAURAL and TRANSAURAL, head tracking DISABLED and RELATIVE_WORLD,
      the named layouts up to `FCC_LIMIT` channels, stereo with the stereo feature);
      `checkEngineState_l` is `lsa_set_level`; `onActualModeChangeMsg`, `checkSensorsState_l`
      and `resetEngineHeadPose_l` are `lsa_set_head_tracking_mode`; `setDisplayOrientation`
      adds `lsa_set_display_orientation`; `setParameter` is `lsa_set_parameter` (its result
      is the status: 0, -EAGAIN, -EINVAL); `getParameter` is `lsa_get_parameter` (the path is
      what the caller's array holds up to its first NUL; the reply fills the array as far as
      it fits, zeroes after it); `shouldUseHeadTracking_l` is "an active spatialized client";
    - poses: `onHeadToStagePose` (the pose controller's thread) calls `lsa_set_head_pose` with
      six floats and returns: no `AMessage`, so `onHeadToSoundStagePoseUpdated` is no longer
      called (Java always registers that callback; the plan's choice). Only that thread
      writes the pose (the engine's seqlock has one writer): disabling head tracking sets
      the mode, not a zero pose;
    - `SpatializerPoseController`: made with a 10 ms `maxUpdatePeriod` when `mLsa`. A timeout
      used to wait again without calculating; now it sets `mShouldCalculate`, while a head
      sensor runs (`setHeadSensor` notifies the thread);
    - `AudioFlinger.cpp`: `AUDIO_OUTPUT_FLAG_SPATIALIZER` makes a spatializer thread only when
      `!LsaMixer::isRunning()`;
    - `service/Android.bp`: `liblsa_af_headers`; the shared variant (tests) links `liblsa_af`
      and `libmysofa` itself; `libz`.
    Not in it: the Bluetooth low-latency mode for head tracking (the Spatializer learns
    latency modes only for its output, which is none now: `MixerThread::setHalLatencyMode_l`
    has to take it over), the sensor events' vectors (`SpatializerPoseController.cpp:334,365`,
    into `VectorRecorder::record(const std::vector<float>&)`).
  - `system/sepolicy/0001-sepolicy-audioserver-keeps-LSA-s-files-in-data-misc-.patch`
    (audioserver may create files in `/data/misc/audioserver` on every variant).
- **How a patch is written without touching the tree** (the user chose commits in the tree's
  own repositories; this does it with no checkout): the changed files are staged in scratch,
  put into a temporary index (`GIT_INDEX_FILE`, `git read-tree HEAD`, `git hash-object -w`,
  `git update-index --cacheinfo`), committed with `git commit-tree` on top of HEAD, held by a
  temporary branch only for `git format-patch --zero-commit`, and the branch deleted. A
  later patch of the same project is committed on the earlier one's commit (frameworks/av:
  0001 `395e12c950`, 0002 `d7d991fa62`, 0003 `35fc7c793a`, a chain on `52ea5c517c`;
  unreferenced objects in the tree's repository, which git may prune: the patch files are
  what counts). The
  tree's files, index and HEAD never change (so the next ROM build recompiles nothing for
  it). A written patch is checked the same way (`git apply --cached --check` on a temporary
  index). Scratch tools: `afpatch/make_patch.sh`, `afpatch/apply_af.py` and
  `afpatch/apply_policy.py` (patch 0001's and 0003's edits as exact replacements, `--check` /
  `--out DIR`) in this session's scratchpad.
- **Facts about the tree's AudioFlinger the patches rest on** (GrapheneOS Android 17,
  frameworks/av at `52ea5c517c`):
  - AudioMixer groups tracks by main buffer and writes a whole buffer per group every cycle
    a track is enabled, muted or not (`process__nop` zeroes it): a slot is never stale.
  - A track mixed at its own mask needs no AudioMixer change up to 12 channels: more than
    two channels go through `MIXTYPE_MULTI_MONOVOL` (the left volume on every channel),
    stereo keeps its stereo volume, mono writes one channel with the left volume.
  - A resampled multichannel track at constant volume has its volume applied by the
    resampler (`mResampler->setVolume(mVolume[0], mVolume[1])`), per channel pair, not per
    side: the same as before only while the left and right volumes are equal (stock
    downmixed to stereo before the resampler). For the limits patch.
  - `mAudioMixer->create()` still starts every track with a stereo mixer mask: a multichannel
    track gets a downmixer for its first cycle, and an Ambisonics track fails there (the
    plan's audit, point 5). The limits patch has to give `create()` the final mask.
  - `stereoVolumeHelper` mixes nothing for channel counts without a canonical mask (9, 11,
    13, 15, 17-23, 25, 26); `NEEDS_CHANNEL_COUNT__MASK` is 3 bits; `mOutputTemp`,
    `mResampleTemp` and `process__genericNoResampling`'s stack buffer are sized by
    `MAX_NUM_CHANNELS = FCC_LIMIT` (12).
  - On a mixer thread a session chain's input buffer has the output's channels, and its
    output is `mEffectBuffer`; `checkForNewParameter_l` reconfigures with tracks open (rate,
    format, channels; only a frame count change is refused).
  - `spatializer-global-fx` changes only SPATIALIZER threads and the policy's choice of a
    spatializer output: with LSA those outputs become mixer threads (the policy patch), so
    no `with-spatializer-global-fx` subset has been needed so far.
  - `audioserver` links `libaudioflinger` statically with `libaudioflinger_dependencies`'s
    shared libraries only.

## Efficiency work (2026-12-12 and 13: after the first stock-versus-LSA measurement)

The user's verdict on the first measurement: "efficiency is horrendous, see the cycles and CPU
time. This won't do at all.", "Also that is when it is in pass-through!! Spatialzed ones are
just unusable", and on the 14.6 s of CPU after a start: "This is just broken". Their decisions
since (2026-12-12, asked with the numbers):

- Headphones: "Use per-position filters as you said that linux spatial audio does for
  headphones, but also refactor head-tracking so that it works with per-position filters."
- The 960-frame cycle: "The goal is data oriented design so that it works efficiently. So
  according to this make the best choice." (Chosen: the padded transform; and, from the
  measurements that followed, blocks of at most 1024 for longer cycles.)
- The start-up cost: ship the default HRTF set's tables in the image (a host program in this
  repository, run by the ROM build).
- Rebuild audioserver and measure again on the phone: done once (below, an intermediate
  state); every further ROM build and phone run needs the user's word again.

What was found, and what was built for it, is in `docs/design.md`, "Efficiency after the first
measurement in AudioFlinger" and "Head tracking"; the figures are in `README.md`,
"Measurements". In short (in three places; the two repositories' parts were committed on
2026-12-13):

- **This repository:**
  - `lsa-af/src/thread.rs`: the plain bed without its engine (`Params::pan`, `pan_e`,
    `direct`, `pan_unity`, `PLAIN_SETTLE_S`; `plain_direct()` and the status's "plain sources
    without an engine"); the engines told their live inputs and the outputs read; the
    headphones' bed on the Master with the listener's rotation (`LISTENER_STEP`,
    `turn_between`), the scene's turn only for an Ambisonics engine, no LFE path, no object
    placement;
  - `lsa-af/src/engine.rs`: `Role::sink` (the spatial bed is the Master on every device;
    spatial Ambisonics on headphones is Master Objects with `SCENE_OBJECTS` = 1 object, never
    fed), `config_for` (`listener_turns` for the headphones' bed);
  - `lsa-af/src/ctx.rs`: `seed_cache`, and the warm-up loading the bank instead of the SH
    filters;
  - `tables/` (`lsa-tables`, a new workspace member; `Cargo.toml`, `Cargo.lock`);
  - the bench's `plain-20` and `plain-10`; tests: `render.rs` (11: the engine-free path to
    the bit, headphones as Linux's Master to the bit, the LFE's delay, a head that barely
    moves), `no_alloc.rs`, `warm_up.rs`, `ctx`'s seeding test;
  - `README.md`, `docs/design.md`, this file.
- **The Linux repository** (`core/src`: `cache`, `config`, `design`, `engine`, `fused`,
  `hrtf`, `kernel`, `render`, `worker`; 201 tests): the host hints (`set_live_inputs`,
  `set_outputs_read`), the padded transform and the fixed call's block (`transform_len`,
  `call_block`, `CALL_MAX_B`, chunks of whole blocks), replaceable filter sets
  (`Fir::new_for_replaceable`, `copy`, `set_pair`, `copy_pair`), the bank (`hrtf::Bank`,
  `.bank` cache files), the listener (`Config::listener_turns`, `design::Track`,
  `worker::Follow`, `Instance::set_listener`), `HOLD_S` public. Specs
  `docs/superpowers/specs/2026-12-12-fixed-call-padded-transform-design.md` and
  `2026-12-13-head-tracked-position-filters-design.md`, plan
  `docs/superpowers/plans/2026-12-13-android-efficiency.md` (new). Nothing a
  PipeWire host runs changes: the gate and the bit-identity check ran on the final sources
  (2026-12-13, scratch `verify.log`, `gate/`, `bitid/`): both kernels identical to v3.0.7,
  the exports the same, every step passed but the debug run of core's tests, where
  `hrtf::a_poisoned_cache_lock_still_serves_cached_sets` failed once (it reads the set cache
  with a try-lock while other tests' threads use it; it did not fail in three more debug
  runs). That test and the new listener test now retry such a look-up (test code only), and
  core's three test runs were repeated after it: 199 passed in debug, 201 in release, 198
  with `out-rows-12` (scratch `gate-retest/`). On the phone: 89 of core's tests
  (`core-tests-new`, the aarch64 code against reference arithmetic) and the engine's 21.
- **`/mnt/User_data/Graphene_Custom`:** `scripts/build.sh` (`stage_lsa` builds and runs
  `lsa-tables` on the host, needs this PC's `/usr/lib/libmysofa.so`, keeps the tables in
  `out/lsa/tables` and hard-links them into `external/lsa/cache`; `PRODUCT_PACKAGES` gets
  `lsa_default_tables`), `scripts/overlay/lsa/Android.bp` (`prebuilt_etc`
  `lsa_default_tables`: `cache/*.set`, `*.bank`, `*.sh` into `/system/etc/lsa/cache`),
  `scripts/tests/lsa-mixer/run.sh` and `suite.sh` (the test gives LSA the tables for its own
  copy of the set, written with the tree's `out/lsa/release/lsa-tables`). The four ROM patches
  did not change.

**The tree and the phone.** The ROM tree was staged and audioserver built twice in this work
(`pixi run build --only integrate_rom ENABLE_LSA_MIXER=1 SYNC=0`, then the modules with
`GOMEMLIMIT`: 4 min 23 s and 2 min 37 s), the second time (2026-12-13 morning, the user:
"Build and measure now") with the engine as it is now: the tree's audioserver (sha256
`743be3eb8b9b…`, 12.85 MB) was the engine of this work but for one later change in
`thread.rs` (a panned plain bus written into a stereo output in one pass over the frames
instead of a strided loop per channel: the same arithmetic, tested); the third build, for the
headset comparison below, has it. `addons.conf` still says
`ENABLE_LSA_MIXER=0`: the user's next ordinary build takes all of it out of the tree again.
The phone is on its own audioserver (the test put it back; nothing of LSA is left in
`/data/misc/audioserver`; the two live SELinux rules last until a reboot).

Measured on the phone inside AudioFlinger (`MEASURE=1 scripts/tests/lsa-mixer/run.sh stock
new`, one run each, 9 s a track, noise at -90 dBFS on every channel, the speaker, 20 ms mix
cycles; the mixer thread's cycles in thousands per mix cycle, stock / new):

| track | first version (12-12) | 1:1 path, hints, tables (12-12 night) | final (12-13) |
|---|---|---|---|
| mono 48 kHz | 346 / 448 (1.30x) | 311 / 419 (1.35x) | 331 / 407 (1.23x) |
| stereo 48 kHz | 399 / 516 (1.29x) | 397 / 432 (1.09x) | 374 / 432 (1.16x) |
| stereo 44.1 kHz | 634 / 778 (1.23x) | 690 / 725 (1.05x) | 642 / 697 (1.09x) |
| 5.1 48 kHz, spatialized for the speaker | 283 / 814 (2.87x) | 252 / 786 (3.11x) | 274 / 681 (2.48x) |
| 5.1 44.1 kHz | 536 / 1341 (2.50x) | 526 / 1227 (2.33x) | 559 / 1192 (2.13x) |
| 7.1.4 48 kHz | 316 / 1372 (4.34x) | 297 / 1445 (4.87x) | 326 / 1073 (3.29x) |

With LSA rendering the speaker's output as headphones (`LSA_MODE=headphones`, head tracking
off; the same day, another run of both): 5.1 at 48 kHz 301 / 777 (2.58x), at 44.1 kHz 546 /
1294 (2.37x), 7.1.4 at 48 kHz 326 / 1178 (3.61x); mono 360 / 425, stereo 413 / 471 and 633 /
661 (the plain path, as on the speaker). The scene this replaced
took 3010 us a cycle in the bench: about 6.3 million cycles, twenty times stock.

Stock alone on a Bluetooth headset (the user, 2026-12-13: "headphone connected, measure for
stock headphone still"; `MEASURE=1 run.sh stock`, the A2DP output's thread, 480 frames a cycle,
no head sensor on the headset so head tracking stayed off; thousands of cycles per 20 ms of
audio): mono 836, stereo 953 and 1150 at 44.1 kHz (not spatialized), 5.1 1300 and 1903 at 44.1
kHz, 7.1.4 1335 (all three spatialized by stock's own spatializer: `isSpatialized=true`, also
for 7.1.4, though the effect lists 5.1 only), with 340 to 370 us of CPU per 20 ms in
audioserver's other threads while it spatializes (75 for plain tracks). 0 underruns. Stock's
plain tracks cost 2.5 times on that thread what they cost on the speaker's, so LSA's figures
from the speaker rendered as headphones do not compare with these (raw file: scratch
`phone/lsa-mixer-test.lHQDxM`).

LSA on the same headset right after (the user: "yes"; `MEASURE=1 run.sh new`, raw file
`phone/lsa-mixer-test.a8uWVg`; the table from both files:
`measure.py <stock.txt> <new.txt>`). In the LSA build that output is an ordinary mixer thread
with 960-frame cycles and a FastMixer that does the writing to the headset (stock's spatializer
thread has 480-frame cycles and writes itself), so the two threads are summed. Thousands of
cycles per 20 ms of audio, stock / LSA (LSA's mixer thread + its FastMixer):

| track | stock | LSA | |
|---|---|---|---|
| mono 48 kHz | 836 | 799 (361 + 439) | 0.96x |
| stereo 48 kHz | 953 | 857 (367 + 490) | 0.90x |
| stereo 44.1 kHz | 1150 | 1160 (711 + 449) | 1.01x |
| 5.1 48 kHz, spatialized | 1300 | 1443 (1002 + 442) | 1.11x |
| 5.1 44.1 kHz, spatialized | 1903 | 2021 (1579 + 443) | 1.06x |
| 7.1.4 48 kHz, spatialized | 1335 | 1992 (1540 + 451) | 1.49x |

audioserver's other threads, CPU per 20 ms: stock 74 to 77 us for plain tracks and 337 to 373 us
while it spatializes; LSA 94 to 119 us for plain tracks, 67 and 89 us spatializing, and 467 us in
the first spatialized track (the headset's design built once). Memory (Pss) 43 to 56 MB against
25 to 28 MB. 0 underruns, no crash, no denial; LSA's status: `bt_a2dp:<address>`, mode
headphones, the plain tracks without an engine, the beds on the Master with 5 frames of
latency. Stock's 7.1.4 costs what its 5.1 costs (its effect lists 5.1 only: it presumably folds
to 5.1 first); LSA filters every position. Head tracking was off in both (no sensor). What
differs besides the cost: LSA's thread mixes 20 ms at a time where stock's spatializer thread
mixes 10 ms.

**That comparison is not like for like, and the user said so** (2026-12-13: "use same buffer
measuring 10 ms vs 20 ms, how the fuck does that makes sense!!?"): stock ran twice as many mix
cycles for the same audio. The user then: "approved, use 10 ms with fast mixer". Patch 0003 was
made again for it (`0003-audiopolicy-the-Spatializer-framework-drives-LSA.patch`; authored
with `afpatch/make_patch.sh` from `afpatch/staged-policy2` on the tree's 0002 commit, scratch
commit `7d8e1c17a5`): in `Threads.cpp` a mixer thread on an output flagged SPATIALIZER (which
exists only while LSA runs) mixes the HAL's buffer at a time, as the spatializer thread does
(`PlaybackThread::readOutputParameters_l`: 480 frames on the Bluetooth output), and has its
FastMixer all the same (`MixerThread`'s constructor: `initFastMixer` also for that flag). A
first version of the change, the HAL's buffer without a FastMixer, was never built.

The tree was staged and built a third time with it (the user's permission for that one
command; 1 min 54 s): frameworks/av at `23e0a004e3` (the three lsa-mixer commits), audioserver
sha256 `5c1795862e87…`, with the engine as it is now, the one-pass stereo pan included.

**Stock and LSA on the headset with the same buffer** (`MEASURE=1 run.sh stock new`, back to
back, both threads 480 frames a cycle: 7049 and 7103 writes; raw files
`phone/lsa-mixer-test.Fdjd0t`). Thousands of cycles per 20 ms of audio; stock is its one
spatializer thread, LSA its mixer thread plus its FastMixer:

| track | stock | LSA | |
|---|---|---|---|
| mono 48 kHz | 865 | 913 (483 + 431) | 1.06x |
| stereo 48 kHz | 951 | 1048 (560 + 488) | 1.10x |
| stereo 44.1 kHz | 1135 | 1213 (783 + 430) | 1.07x |
| 5.1 48 kHz, spatialized | 1344 | 1682 (1253 + 430) | 1.25x |
| 5.1 44.1 kHz, spatialized | 1884 | 2344 (1908 + 436) | 1.24x |
| 7.1.4 48 kHz, spatialized | 1354 | 2429 (1976 + 453) | 1.79x |

audioserver's other threads, CPU per 20 ms: stock 64 to 83 us for plain tracks, 353 to 396 us
spatializing; LSA 97 to 117 us for plain tracks, 74 and 86 us spatializing, 479 us in the first
spatialized track (the headset's design built once). All of audioserver's CPU time, LSA over
stock (it depends on the clocks the threads ran at): 1.01, 1.10, 1.09, 1.70, 1.53, 1.90.
AudioFlinger's processing time per cycle on that thread: stock 3.2 ms on average (the largest
7.2 ms), LSA 1.1 ms (5.8 ms; the write to the headset is the FastMixer's there). Memory (Pss)
43 to 55 MB against 25 to 29 MB. 0 underruns, no crash, no denial; the phone is on its own
audioserver again. Head tracking off in both (no sensor on the headset). Stock's figures are
within 3 % of its earlier run on the headset.

- Stock's own figure moves by 6 % from run to run (stereo at 48 kHz: 399, 397, 374, 413
  thousand), so ratios near 1.1 are no finer than that.
- Mono plays without the engine now (the status says so) and still costs 76 thousand cycles
  over stock, stereo 35 to 58 thousand: what is left is not the engine. It is LSA's place in
  the cycle (AudioMixer writes the track into LSA's slot, LSA adds it into the effect buffer,
  which AudioFlinger cleared and then converts, with the mixer and sink buffers cleared too;
  LSA's bookkeeping per cycle, cold) and, for mono, a strided loop per output channel in
  `render_in`. The stock path for such tracks would cost what stock costs: see "Next steps".
- A bed spatialized for the speaker costs its transforms: 7.1.4 is 747 thousand cycles over
  stock a cycle (the bench: 731 thousand), of which 12 input transforms are 340 thousand and
  the 22 filter products 170 thousand. Stock only folds to stereo.
- CPU in the 14 s after a start: stock 0 ms, new 6 ms (the first version: 14.6 s).
- AudioFlinger's own processing time per cycle on the primary thread over the whole run:
  stock 0.34 ms on average (the largest 2.6 ms), new 1.55 ms (4.3 ms); the first version
  2.06 ms (9.3 ms).
- Memory (Pss): 38.5 MB after a start against stock's 21 MB, 41 to 46 MB playing pass-through
  against 22 to 24 MB, 55 MB spatialized against 25 MB: not worked on.
- 0 underruns, no crash, no denial in any run. Raw files: scratch `phone/`:
  `lsa-mixer-test.77RiQr` (first), `.xBZs3G` (second), `.vbXBwy` (final, the speaker),
  `.61Qs2l` (final, as headphones).

### 2026-12-13, the third session: one partition, the fitted transform, folded pairs

The user's brief: this file (its section for the brief of 2026-12-13), then, during the work: "Check this project
[videolan/libspatialaudio] how it is solving the costier things of what android/linux spatial
audio is costing on the phone and if it is better then refactor those parts into our project as
clean room implementation."

**libspatialaudio** (read by a separate reader that wrote a description without code; the
Linux repository's `docs/clean-room-libspatialaudio.md` is that description). As built it is
not cheaper: for a 7.1.4 bed it runs 16 + 24 forward transforms, as many products and as many
inverse transforms per block at order 3 (the 24 are a decorrelator it always runs), scalar,
where this engine runs 11, 22 and 2. Three of its methods lower the work, and two were taken:
the transform sized by block + taps - 1 (not twice the block), and one ear's filters serving
both for a mirror-symmetric head. The third, a bed inside a low-order scene that turns with the
head, is the user's to decide ("Questions waiting for the user", 5).

**What was built** (committed on 2026-12-13 with the rest):

- **The Linux repository's `core/src`:**
  - `engine.rs`: the window is the transform's n samples (`Level::old`, `blocks`,
    `shift_window`, `activate`, `backfill`, `render_zl`, the small lane's windows, the
    fixed-latency job); a filter's last partition up to n - b + 1 taps where n is not 2b
    (`last_taps`, `last_part`, `Level::tail`, `Fir::build`, `set_pair`); a fixed call's
    transform fitted to its filters (`fitted_len`, `fast_len`; `same_layout` and the donor
    checks compare the transform length); a pair's input as two channels' sum or difference
    (`coupled`, `uncouple`, `pair_in2`, `pair_neg`, `cmac2` portable and aarch64, `pair_mac`,
    `State::zero`); `Fir::window` is the longest transform.
  - `config.rs`: `Config::mirror_pairs`. `design.rs`: `mirrored`, and `headphones` using it for
    `master` with a symmetric set and no `listener_turns`. `render.rs`: its test.
  - Tests (204 pass in release, 4 ignored): `engine::a_padded_transform_holds_a_longer_last_partition`,
    `engine::coupled_inputs_run_on_the_sum_and_the_difference`,
    `render::mirrored_positions_are_folded_into_sums_and_differences`, new cases in
    `a_fixed_call_is_one_block_and_exact` and `filters_replaced_while_they_play`.
  - Documents: `docs/clean-room-libspatialaudio.md` (new), the fixed-call spec's "Since
    2026-12-13", the efficiency plan's parts 4 and 5, `CLAUDE.md` (the core crate's part and
    the decisions).
- **This repository:** `lsa-af/src/control.rs` (`head_tracked`; `set_head_tracking_mode`
  counts a change between tracked and not as one a design depends on), `lsa-af/src/engine.rs`
  (`config_for`: the headphones' bed follows a tracked head, and folds mirrored positions
  when the head is not tracked), `lsa-af/tests/render.rs` (the headphones' parity test runs
  both: a tracked head facing the stage is Linux's Master bit for bit; head tracking off is
  the folded Master bit for bit), `README.md`, `docs/design.md`, this file.
- **Graphene_Custom:** nothing.

**Tested:** the host (core 204; the port's 8 + 1 + 1 + 11 + 1), and on the phone the core's
92 (`core-tests-s3` with `fft:: engine:: objects:: rotation:: kernel:: fused:: render::`: the
aarch64 `cmac2` is only checked there) and the port's 21 (`lsa_af-s3`, `render-s3`,
`no_alloc-s3`, `warm_up-s3`). The Linux gate and the bit-identity check ran on the final
`core/` (scratch `verify.sh`; 45 minutes): both plugin kernels identical to v3.0.7, the
exports the same, every gate step passed (core's tests: 202 in debug, 204 in release, 201
with `out-rows-12`).

**Measured:** "The metrics record", below (the column of 2026-12-13, evening).

**Measured on the host** (scratch `probe/`, MIT KEMAR at 48 kHz, the 7.1.4 positions): the
set's two sides agree to -111 dB of a filter's peak or better (the SOFA analysis flags it
symmetric), the speaker's crosstalk filters to -120 dB; a headphone filter's energy beyond tap
128 / 192 / 257 / 289 / 385 / 449 is -29.4 / -31.0 / -35.7 / -38.3 / -44.0 / -50.8 dB of all
of it at worst; a crosstalk filter's beyond tap 513 / 545 / 561 / 577 is -43.2 / -48.2 /
-52.4 / -57.1 dB.

What is known to be worse than before: a 26-position bed together with a 7th-order Ambisonics
track on headphones with the head moving (the bench's `hp-all`): 34 % of an A55 at 48 kHz with
4 ms cycles where the scene took 20 %, and 126 % at 192 kHz where it took 74 % (README,
"Measurements"). The bed is no longer part of the scene, so the two add up, and a turn costs
by the bed's filters.

A correction to what the user was told on 2026-12-12: the bench's times are on a Cortex-A55 at
2.1 GHz (its clock under the bench's load), not at 738 MHz (what `scaling_cur_freq` shows
after a run).

## The metrics record (a build is measured once)

Every figure of a build goes here in the step that measures it, with its conditions.

**In AudioFlinger on the phone**: Pixel 7 Pro on the tree's build 2026121102, `MEASURE=1
scripts/tests/lsa-mixer/run.sh`, 9 s a track, noise at -90 dBFS on every channel, cycles
counted over 5 s of the track; thousands of CPU cycles per 20 ms of audio. Raw files: the
`481465274126` scratchpad's `phone/lsa-mixer-test.<run>/{stock,new}.txt`.

The Bluetooth headset (A2DP, no head sensor: head tracking off), 480 frames a cycle on both
sides. Stock: its one spatializer thread. LSA: its mixer thread + its FastMixer.

| track | stock (run `Fdjd0t`) | stock again (run `lHQDxM`) | LSA, engine of 2026-12-13, morning (run `Fdjd0t`) | LSA, engine of 2026-12-13, evening (run `HV2Bo9`, the `089332335587` scratchpad) |
|---|---|---|---|---|
| mono 48 kHz | 865 | 836 | 913 (483 + 431) | 981 (541 + 440) |
| stereo 48 kHz | 951 | 953 | 1048 (560 + 488) | 1115 (616 + 499) |
| stereo 44.1 kHz | 1135 | 1150 | 1213 (783 + 430) | 1815 (1238 + 577) |
| 5.1 48 kHz | 1344 | 1300 | 1682 (1253 + 430) | 1532 (1112 + 420) |
| 5.1 44.1 kHz | 1884 | 1903 | 2344 (1908 + 436) | 2297 (1854 + 444) |
| 7.1.4 48 kHz | 1354 | 1335 | 2429 (1976 + 453) | 2098 (1651 + 447) |

- The evening's run (2026-12-13, 22:16; audioserver `f07d00cfbc62`, LSA alone, head tracking
  off; 0 underruns, no crash, no denial; the phone's load average was 3.0 before it, 1.1 to
  1.4 before the morning's): the mixer thread's instructions, thousands per 20 ms, morning /
  evening: mono 94 / 94, stereo 72 / 71, stereo at 44.1 kHz 272 / 285, 5.1 471 / 412, 5.1 at
  44.1 kHz 1039 / 983, 7.1.4 818 / 712 (the FastMixer 122 to 126 in both).
- The three plain rows cost more cycles in the evening's run with the same instructions (their
  path did not change that day: no engine runs for them): the phone's state in that run, not
  the engine. Stereo at 44.1 kHz (4.3 cycles an instruction where the morning had 2.9) is that
  run's outlier. The rows are recorded as measured.
- audioserver's memory in the evening's run (Pss): 51.5 MB after the start, 53 to 64 MB
  playing (the morning: 43 to 55 MB playing). Not looked into.

The headset with the engine of 2026-12-14 (the fourth session; the user: "headset connected,
measure now"; the ROM tree's sixth build, audioserver `02b569c8e60b`, 12,934,464 bytes; run
`Vjn5ji` in the `115003603732` scratchpad, 2026-12-14, 07:13, `STOCK=<Fdjd0t's stock.txt>
MEASURE=1 run.sh new`: LSA alone). The same headset (A2DP, no head sensor: head tracking off),
output thread, mix buffer (480 frames) and tracks as the run `Fdjd0t`. Stock: its one
spatializer thread. LSA: its mixer thread + its FastMixer. Thousands of cycles per 20 ms, and
for LSA, after the stroke, the mixer thread's instructions in thousands per 20 ms:

| track | stock (run `Fdjd0t`) | LSA, engine of 2026-12-13, evening (run `HV2Bo9`) | | LSA, engine of 2026-12-14, sixth build (run `Vjn5ji`) | |
|---|---|---|---|---|---|
| mono 48 kHz | 865 | 981 (541 + 440) / 94 | 1.13x | 991 (549 + 443) / 90 | 1.15x |
| stereo 48 kHz | 951 | 1115 (616 + 499) / 71 | 1.17x | 1116 (617 + 499) / 71 | 1.17x |
| stereo 44.1 kHz | 1135 | 1815 (1238 + 577) / 285 | 1.60x | 1312 (869 + 444) / 273 | 1.16x |
| 5.1 48 kHz | 1344 | 1532 (1112 + 420) / 412 | 1.14x | 1609 (1165 + 444) / 371 | 1.20x |
| 5.1 44.1 kHz | 1884 | 2297 (1854 + 444) / 983 | 1.22x | 2237 (1800 + 437) / 938 | 1.19x |
| 7.1.4 48 kHz | 1354 | 2098 (1651 + 447) / 712 | 1.55x | 2152 (1698 + 454) / 637 | 1.59x |

- 0 underruns, audioserver kept its pid, 0 crash or panic lines, 0 denials; the plain tracks
  played "without an engine", the beds in headphones mode with a latency of 5 frames; the
  phone is on its own audioserver again (`c4fee7eaec0c`). The run printed one line of its own
  (`cat: /proc/23580/task/24814/comm: No such file or directory`: a thread that ended while
  the script listed the threads).
- **The headset says what the speaker said: fewer instructions, the same cycles.** The mixer
  thread executes 10 % fewer instructions for a bed at 48 kHz (7.1.4: 637 against 712; 5.1:
  371 against 412) and 5 % fewer behind the resampler (938 against 983). Its cycles are
  1698 against 1651, 1165 against 1112 and 1800 against 1854: 3 % more, 5 % more and 3 %
  fewer, inside the 4 to 8 % that two runs of one render code differ by on the speaker.
- Cycles an instruction on LSA's mixer thread: 2.7 for 7.1.4 (2.3 in the evening's run), 3.1
  for 5.1 (2.7), 6.1 for a mono track (5.8). On stock's thread: 4.3, 4.5 and 4.5.
- **The bench's warm gain is not in AudioFlinger's cycles.** The 7.1.4 track's mixer-thread
  cycles less the mono track's: 575 thousand a 10 ms cycle (the evening's run: 555),
  AudioMixer's eleven more channels included. This engine's LSA calls in the bench: 336
  thousand warm (159.8 us at 2.1 GHz; the evening's engine 390), 353 thousand with the
  core's own two cache levels emptied before each cycle, 483 thousand with every level
  emptied (the evening's engine 493). AudioFlinger's figure is above the all-cold one in
  both runs, and the all-cold one is what this session did not move.
- The mixer thread alone against stock's one thread: 0.63x, 0.65x, 0.77x for the plain
  tracks, 0.87x, 0.96x and 1.25x for the beds. The FastMixer adds 437 to 499 thousand cycles
  (119 to 124 thousand instructions, 3.6 to 4.2 cycles an instruction) to every row: it is
  what puts each row but 7.1.4 above stock.
- The evening's outlier (stereo at 44.1 kHz, 1238 for the mixer thread) did not repeat: 869.
- audioserver's other threads, CPU per 20 ms: 174 to 199 us for the plain tracks (stock 64
  to 83), 162 and 216 us spatializing, 476 us in the first spatialized track (stock 353 to
  396). All of audioserver's CPU time, LSA over stock (it depends on the clocks the threads
  ran at): 1.15, 1.23, 1.22, 1.59, 1.45, 1.74. AudioFlinger's processing time per cycle on
  the thread: 0.91 ms on average, 3.0 ms at most (stock 3.23 and 7.19; the write to the
  headset is in stock's thread and in LSA's FastMixer). CPU in the 14 s after a start: 7 ms.
- Memory (Pss): 39.9 MB after the start (stock 24.9), 42.1 to 43.8 MB playing plain tracks
  (stock 25.4 to 27.4), 47.5 to 49.0 MB spatializing (stock 27.9 to 28.6). The evening's
  run: 51.5 MB after the start, 53 to 64 MB playing; the morning's: 43 to 55 MB playing.

**The headset with stock's spatial audio counted** (the user, 2026-12-14, on the tables
above: "In your measurement for stock, above stereo the measurement has to be done with stock
spatial audio"; run `HsMsHP` in the `115003603732` scratchpad, 2026-12-14, 07:24 to 07:29,
`MEASURE=1 run.sh stock new`: the phone's own audioserver `c4fee7eaec0c`, then the sixth
build `02b569c8e60b`, back to back).

What was wrong with every table above: stock's spatializer does not run in audioserver. The
effect ("Multichannel Spatializer (0.3.1)", Google, uuid `cc4677de-ff72-11eb-9a03-0242ac130003`,
`/vendor/lib64/soundfx/libspatialaudio.so`; input 5.1, 480 frames, 48 kHz, float; output
stereo) is loaded in the audio HAL's process (`android.hardware.audio.service`, which serves
`android.hardware.audio.effect@7.0::IEffectsFactory`); audioserver has only the interface
(`EffectHalHidl::process` asks the HAL's `effect` thread and waits). `suite.sh` listed and
counted the threads of audioserver alone. It now lists both processes' threads (the HAL's
with `hal:` in front) and counts cycles and instructions of both (`simpleperf stat
--per-thread -p <audioserver>,<HAL>`); `measure.py`'s last table has every part and the sum.
LSA was measured again with stock (its third run of this build) because the count changed
on both sides.

The same headset (A2DP, no head sensor: head tracking off), output thread (480 frames a
cycle) and tracks on both sides; the spatializer on in both (`isSpatializerEnabled:true`;
stock: binaural, its effect on the thread; LSA: beds in headphones mode, latency 5 frames).
Thousands of CPU cycles per 20 ms of audio, counted over 5 s of each track:

| track | run | audioserver: mixer thread | its FastMixer | its other threads | HAL: effect thread | HAL: writer thread | all | LSA / stock | thousands of instructions, all |
|---|---|---|---|---|---|---|---|---|---|
| mono 48 kHz | stock | 848 | 0 | 333 | 0 | 839 | 2021 | | 527 |
| | LSA | 511 | 423 | 361 | 0 | 835 | 2131 | 1.05x | 545 |
| stereo 48 kHz | stock | 1088 | 0 | 392 | 0 | 1031 | 2511 | | 510 |
| | LSA | 712 | 564 | 434 | 0 | 1086 | 2797 | 1.11x | 529 |
| stereo 44.1 kHz | stock | 1141 | 0 | 313 | 0 | 826 | 2280 | | 721 |
| | LSA | 961 | 469 | 361 | 0 | 899 | 2690 | 1.18x | 747 |
| 5.1 48 kHz | stock | 1296 | 0 | 453 | 4467 | 838 | 7055 | | 6456 |
| | LSA | 1119 | 427 | 342 | 0 | 823 | 2710 | 0.38x | 831 |
| 5.1 44.1 kHz | stock | 1872 | 0 | 463 | 4446 | 824 | 7605 | | 6999 |
| | LSA | 1774 | 445 | 325 | 0 | 855 | 3399 | 0.45x | 1398 |
| 7.1.4 48 kHz | stock | 1314 | 0 | 445 | 4442 | 829 | 7031 | | 6468 |
| | LSA | 1623 | 451 | 374 | 0 | 874 | 3322 | 0.47x | 1096 |

- 0 underruns on both sides, both audioservers kept their pid, 0 crash or panic lines, 0
  denials; LSA's plain tracks "without an engine"; the phone is on its own audioserver again.
- **Stock's spatializer costs 4442 to 4467 thousand cycles and 5782 to 5799 thousand
  instructions per 20 ms** (the HAL's `effect` thread; it is 0 for the plain tracks and does
  not exist in LSA's run), the same for 5.1, 5.1 at 44.1 kHz and 7.1.4: its input is 5.1
  whatever the track (AudioMixer folds 7.1.4 to 5.1 first). LSA spatializes the 12 channels
  of 7.1.4 in 1623 (mixer thread, 633 thousand instructions) and 5.1 in 1119 (368).
- **What is left above stock is the plain tracks**: 1.05x, 1.11x, 1.18x. LSA's mixer thread
  is below stock's in each (511 against 848, 712 against 1088, 961 against 1141); the
  FastMixer (423 to 564), which stock's spatializer thread does not have, is more than the
  difference. Item 1g (plain tracks on the stock path) and candidate 4 (what the FastMixer
  spends) are the two ways at it.
- **Left out of "all" on both sides: the HAL's binder threads.** One `HwBinder` thread of the
  HAL runs flat out through the first two tracks after every restart (the test restarts
  audioserver, and the HAL restarts with it): 48037 and 47963 thousand cycles per 20 ms in
  stock's mono and stereo tracks, 48106 and 48058 in LSA's (144 to 155 million
  instructions: a whole big core), and under 20 in the four tracks after. It is the stock
  HAL's own, the same on both sides, and has nothing to do with the track; with it both
  rows would read 1.00x and 1.01x. What it does was not looked into. The HAL's remaining
  threads count 0 on this scale.
- The run's other figures. The mixer thread's instructions, thousands per 20 ms, stock /
  LSA: 192 / 89, 173 / 74, 378 / 276, 301 / 368, 859 / 933, 319 / 633. The HAL's process,
  CPU time per 20 ms over the whole track (us; the first row has the binder thread): stock
  23746, 1582, 2105, 6274, 6226, 6290; LSA 24902, 1424, 1673, 1885, 1773, 1810. All of both
  processes' CPU time, LSA over stock (it depends on the clocks): 1.05, 0.98, 0.89, 0.61,
  0.61, 0.64. AudioFlinger's processing time per cycle on the thread: stock 3.50 ms on
  average, 7.17 ms at most (it waits for the effect and writes to the headset); LSA 1.12
  and 4.42. Memory (Pss, audioserver alone; the HAL's was not taken): after the start stock
  23.4 MB, LSA 39.5; plain tracks 24.2 to 25.3 against 41.8 to 42.8; spatializing 26.1 to
  26.9 against 46.5 to 48.2.
- Against the runs above (audioserver's threads, the same tracks): stock's mixer thread 848,
  1088, 1141, 1296, 1872, 1314 here and 865, 951, 1135, 1344, 1884, 1354 in the run
  `Fdjd0t`; LSA's mixer thread 511, 712, 961, 1119, 1774, 1623 here and 549, 617, 869, 1165,
  1800, 1698 in the run `Vjn5ji` an hour before. The stereo rows moved by a seventh on both
  sides; the rest by 1 to 7 %.
- **The stock columns of every headset table above** (the runs `Fdjd0t`, `lHQDxM`) are
  stock's mixer thread: right for what they name, and for 5.1 and 7.1.4 without stock's
  spatializer. The ratios made from them (1.14x to 1.79x for a bed) do not compare LSA with
  stock's spatial audio; this table does.
- **The speaker has no such table**: stock's spatializer reports `supports binaural:true /
  transaural:false` and `isSpatializerEnabled:false` on the speaker, and folds 5.1 and
  7.1.4 to stereo there. LSA spatializing them has no stock figure for the same job. The
  speaker tables below keep both sides' figures with what each did.

**The profile inside AudioFlinger on the headset** (candidates 3 and 4; the user, 2026-12-14:
"yes, do the profiling run, audit and fix any issue you find"; 07:35 to 07:42: `KEEP=1 run.sh
new`, then a stereo track and a 7.1.4 track of 24 s at 48 kHz, each with `simpleperf record
-e cpu-cycles -f 5000 --call-graph fp` for 8 s on the mixer threads, the FastMixer and the
HAL's writer and effect threads, and two `simpleperf stat` passes of 4 s; then `run.sh
restore` and the same two tracks on stock. 0 underruns in every track. Reports and raw
counts: the `115003603732` scratchpad's `prof/rep` (LSA) and `prof/stock`; the recordings
are on the phone in `/data/local/tmp/lsa-prof` with the build's symbol files; `prof/prof.sh`
is the phone-side script.) Thousands of cycles per 20 ms inside the sampled 8 s; a thread's
total here is not the counted runs' figure (the sampling costs, and the thread moves between
the A55s and the larger cores, whose cycles do more).

A stereo track at 48 kHz (plain on both sides):

| | stock: its one mixer thread | LSA: mixer thread | LSA: FastMixer |
|---|---|---|---|
| all | 824 | 575 | 445 |
| write to the HAL (a round trip to the HAL's writer thread) | 137 | 0 | 125 |
| the HAL's position for the timestamp (another round trip, every cycle) | 91 | 0 | 99 |
| float to 32-bit for the HAL | 40 | 0 | 49 |
| the pipe between the two threads | 0 | 55 (write, wake) | 29 (read) |
| AudioMixer | 58 | 64 | 50 (its second pass, the pipe's read in it) |
| `prepareTracks_l` | 77 | 108 | 0 |
| `collectTimestamps_l` without the HAL's part | 62 (a metrics item of 83 fell in the window) | 71 | 0 |
| the effect chain (stock's spatializer chain passing a plain track) | 43 | 0 | 0 |
| allocations and frees (AudioFlinger's own, every cycle) | 56 | 39 | 0 |
| LSA: `lsa_render` and `lsa_source_flags` | 0 | 41 | 0 |

- **LSA's own code is 7 % of its mixer thread for a plain track** (41 of 575: 18 thousand
  cycles a call of `lsa_render`; the bench has 4.4 thousand warm and 13.6 thousand with every
  cache level emptied). The rest is AudioFlinger's loop, which stock runs too.
- **The whole distance to stock for plain tracks is the FastMixer** (candidate 4). Of its
  445, 224 are the two round trips to the HAL that stock's thread makes itself (228 there)
  and 49 the conversion stock also does (40); what only LSA's side has is the pipe (55 + 29),
  the FastMixer's second AudioMixer pass and its own loop: about 190. Adding up the rows
  (not a measurement): LSA's mixer thread writing to the HAL itself, as stock's spatializer
  thread does, would be 575 - 55 + 125 + 99 + 49 = 793 against stock's 824. The FastMixer on
  this output is the user's choice (2026-12-13: "approved, use 10 ms with fast mixer"); put
  to the user with these figures on 2026-12-14, it stays ("why the fuck will I downgrade my
  system!!?"). The sum above is how the cost divides, not a plan.
- **Why a plain cycle costs 4 to 6 cycles an instruction, on both sides: the code and the data
  are not in the caches when the thread wakes.** LSA's mixer thread: 82 % of its cycles are
  stalls, half waiting for instructions and half for data (`raw-stall-frontend` 120,
  `raw-stall-backend` 118 of 289 in that window; 37 thousand instructions in user mode take
  242 thousand cycles, 6.5 each). Stock's: 75 % (147 and 148 of 392; 4.4 cycles an
  instruction in user mode). The kernel's share (futex wakes): LSA's mixer thread 30 %, its
  FastMixer 64 %, stock's thread 41 %.
- AudioFlinger allocates and frees in every cycle on both sides (`getAudioDeviceTypes`' set,
  a set of usages, a vector of tee patches): stock's code, not the patch's. The patch adds
  no allocation (`LsaMixer`'s calls are a scan of the sources, three `setParameter`s a track
  and the render).

A 7.1.4 track at 48 kHz (LSA: its mixer thread 1469, FastMixer 355, the HAL's writer 687;
stock: its mixer thread 1148, the HAL's writer 702, **the HAL's effect thread 4404**):

| LSA's mixer thread, 1469 | | |
|---|---|---|
| the engine (`lsa_render` and below) | 915 | 62 % |
| of it: the forward transforms (`fft::Plan::forward`, 22 per 20 ms) | 478 | 32.5 % |
| of it: the products (`State::block_output`) | 172 | 11.7 % |
| of it: the inverse transforms (realfft 39, rustfft under it 71; 4 per 20 ms) | 110 | 7.5 % |
| of it: the 12 channels into the history, scanned (`kernels::neon::group`) | 62 | 4.2 % |
| AudioMixer's volume pass for 12 channels into LSA's slot (`volumeMulti<4, 12>`) | 99 | 6.8 % |
| AudioMixer's float clamp copy of the track's buffer | 35 | 2.4 % |
| `prepareTracks_l`, `threadLoop` (their own code) | 66 | 4.5 % |

- **The engine costs 457 thousand cycles a 10 ms cycle in AudioFlinger**; the bench has 336
  warm, 353 with the core's two cache levels emptied and 483 with every level emptied. 32 %
  of the thread's cycles are stalls for data and 12 % for instructions; 2.35 cycles an
  instruction in user mode.
- **Candidate 10 (an inverse transform of our own) is worth at most 23 of the row's 3322**
  (0.7 %): an inverse costs 27.5 thousand cycles here and a forward transform 21.7, and there
  are four inverses per 20 ms. Not worth the code.
- **The track's 12 channels are passed over three times before the engine reads them**:
  AudioMixer's clamp copy (35), its volume pass into the slot (99: a scalar loop, 8.6 cycles
  a sample), LSA's spread into the history (62). One pass from the track's buffer with the
  volume in it would save about 90 (the slot's write and its read back): 2.7 % of the row.
  It needs AudioMixer to hand LSA the track's frames and volume in place of writing a slot
  (the patch's `MAIN_BUFFER` scheme), and it is under what one run can show (4 to 8 %). Not
  done.
- Stock's effect thread (`libspatialaudio.so`, the `dB::` classes): biquad banks 52 %
  (`ActiveBiquadFilterMultiChannel` 19, `BatchedBiquadFilter` 17, `ActiveBiquadFilterMono`
  10, `StaticBiquadFilter` 6), pole-zero filters 18 %, a feedback delay network 4 %, sinc
  delays 2 %: a time-domain design with a reverberator.
- **The audit found no defect in LSA's per-cycle code**: nothing allocates, nothing locks,
  no portable loop where a NEON one exists (`kernel::tile_portable` is the aarch64 kernel:
  it compiles to fused multiply-adds), no underrun. What it found wrong was the measurement
  (the HAL's process not counted), which is corrected above.
- Not explained: the HAL's `HwBinder` thread that ran flat out for about 25 s in both sides
  of the run `HsMsHP` did not do so in either restart of this run (LSA's: no HAL thread
  above 0.1 s in 2 s but the writer; stock's: one burst of 1.3 s as the first track ended).

**The speaker with its filters cut, in AudioFlinger** (the user, 2026-12-14: "build and
measure the speaker cut in AudioFlinger"; the ROM tree's seventh build, staging 3 min 9 s, the
modules 2 min 34 s, audioserver `cb0c7f700791`, 12,938,688 bytes; run `1VrHbu` in the
`115003603732` scratchpad, 09:02 to 09:06, `MEASURE=1 run.sh stock new`, the headset not
connected: the phone's own audioserver, then the build, back to back, both audio processes
counted. Stock was run because the speaker had no record with the HAL's process in it.)
960 frames a cycle; 0 underruns on both sides, both kept their pid, 0 crash or panic lines, 0
denials; the beds in speakers mode, latency 48 frames; the phone is on its own audioserver
again.

What the cut did to LSA's mixer thread (thousands of cycles per 20 ms, and after the stroke
thousands of instructions; the two earlier runs are of one render code, without the cut):

| track | LSA without the cut, fifth build (run `rpT4UR`) | LSA without the cut, sixth build (run `9EgWpM`) | LSA with the cut, seventh build (run `1VrHbu`) | against the sixth / the fifth |
|---|---|---|---|---|
| mono 48 kHz (plain) | 366 / 89 | 389 / 90 | 409 / 90 | 1.05x / 1.12x |
| stereo 48 kHz (plain) | 409 / 74 | 425 / 75 | 468 / 75 | 1.10x / 1.14x |
| stereo 44.1 kHz (plain) | 688 / 278 | 635 / 272 | 628 / 271 | 0.99x / 0.91x |
| 5.1 48 kHz (spatialized) | 680 / 264 | 627 / 257 | 646 / 224 | 1.03x / 0.95x |
| 5.1 44.1 kHz (spatialized) | 1156 / 825 | 1210 / 828 | 1091 / 790 | 0.90x / 0.94x |
| 7.1.4 48 kHz (spatialized) | 1152 / 552 | 1082 / 557 | 886 / 449 | 0.82x / 0.77x |

- **A 7.1.4 bed's mixer thread: 886 where it was 1082 and 1152** (0.82x and 0.77x), with
  0.81x the instructions (449 of 557). 5.1 at 44.1 kHz: 1091 where it was 1210 and 1156. 5.1
  at 48 kHz executes 0.87x the instructions (224 of 257) and its cycles, 646, lie between
  the two earlier runs (627 and 680): inside what two runs differ by. The plain rows execute
  the same instructions as before (no engine runs for them); their cycles are this run's.
- Both processes, every thread (the measure since the run `HsMsHP`), stock beside LSA:

| track | what stock did | stock | what LSA did | LSA | |
|---|---|---|---|---|---|
| mono 48 kHz | played it | 811 | played it | 896 | 1.11x |
| stereo 48 kHz | played it | 1029 | played it | 1045 | 1.02x |
| stereo 44.1 kHz | resampled, played it | 1039 | resampled, played it | 1096 | 1.06x |
| 5.1 48 kHz | folded it to stereo | 1286 | spatialized it | 1664 | not the same job |
| 5.1 44.1 kHz | resampled, folded it | 1519 | resampled, spatialized it | 2098 | not the same job |
| 7.1.4 48 kHz | folded it to stereo | 1294 | spatialized it | 1894 | not the same job |

  The parts (mixer thread, its FastMixer, audioserver's other threads, the HAL's writer;
  the HAL's effect thread is 0 on both sides: stock has no spatial audio on the speaker):
  stock 358 + 0 + 202 + 251, 453 + 0 + 253 + 323, 588 + 0 + 195 + 256, 283 + 364 + 192 +
  446, 521 + 366 + 193 + 440, 297 + 361 + 197 + 439; LSA 409 + 0 + 231 + 256, 468 + 0 + 266
  + 311, 628 + 0 + 218 + 251, 646 + 355 + 211 + 452, 1091 + 362 + 206 + 439, 886 + 363 +
  204 + 442.
- **Plain tracks on the speaker, both processes counted: 1.11x, 1.02x, 1.06x of stock** (the
  first such figures for the speaker).
- Memory (Pss, audioserver): after the start stock 19.3 MB, LSA 36.6; plain tracks 20.5 to
  21.7 against 38.8 to 40.1; LSA spatializing 47.4 to 49.1 (stock folding: 22.5 to 23.5).
  audioserver's other threads in the first spatialized track: 1378 us of CPU per 20 ms (the
  speaker's design built once). AudioFlinger's processing time per cycle on the primary
  thread: stock 0.35 ms on average, 5.1 ms at most; LSA 1.43 and 4.3 (the sixth build 1.51
  and 4.1).
- The HAL's `HwBinder` thread ran flat out again through the mono and the stereo track on
  both sides (43849 and 48109 thousand cycles per 20 ms in stock's, 48080 and 48053 in
  LSA's), as in the run `HsMsHP` and not in the profiling run's two restarts: it comes with
  `MEASURE=1` (whose difference at a track's start is `simpleperf stat -p` on both processes
  and the 14 s before the first track). Not looked into further; it is out of the sums.
- The tree's build is the cut as measured; the status line that says a design's filters are
  cut (`Fir::cut`, the designs' `rendering`) was added after it.

**The ninth build on the speaker: stock's allocations removed** (the fifth session; the
user: "Yes, on the speaker"; audioserver `39fcceb95722`, 12,946,896 bytes: the eighth
build's engine with the fifth session's changes, and the patches `mixer-rt-noalloc`,
`spatializer-all-routes`, `stereo-spatialization-toggle`; run `QumNzE` in the `574949569769`
scratchpad, 15:52 to 15:54, `STOCK=<1VrHbu's stock.txt> MEASURE=1 run.sh new`: stock is the
recorded run, not run again; the headset not connected.) 960 frames a cycle, 0 underruns,
audioserver kept its pid, 0 crash or panic lines, 0 denials.

LSA's mixer thread, thousands of cycles per 20 ms and after the stroke thousands of
instructions (the eighth build was not measured on the speaker; the seventh is the last
record):

| track | stock (run `1VrHbu`) | LSA, seventh build (run `1VrHbu`) | LSA, ninth build (run `QumNzE`) | against the seventh |
|---|---|---|---|---|
| mono 48 kHz (plain) | 358 / 84 | 409 / 90 | 376 / 88 | 0.92x |
| stereo 48 kHz (plain) | 453 / 66 | 468 / 75 | 430 / 75 | 0.92x |
| stereo 44.1 kHz (plain) | 588 / 264 | 628 / 271 | 604 / 277 | 0.96x |
| 5.1 48 kHz (stock folds it, LSA spatializes it) | 283 / 55 | 646 / 224 | 594 / 215 | 0.92x |
| 5.1 44.1 kHz (the same) | 521 / 246 | 1091 / 790 | 1052 / 779 | 0.96x |
| 7.1.4 48 kHz (the same) | 297 / 65 | 886 / 449 | 899 / 447 | 1.01x |

- The cycles are inside what two runs differ by (4 to 8 %); the instructions are 2 to 11
  thousand fewer in five rows and 6 more in one. The counts do not show the patch; the
  profile below does.
- Both processes, every thread, stock beside LSA: mono 811 and 861 (1.06x), stereo 1029 and
  1008 (0.98x), stereo at 44.1 kHz 1039 and 1055 (1.02x); 5.1 1286 and 1627, 5.1 at 44.1 kHz
  1519 and 2092, 7.1.4 1294 and 1945 (not the same job: stock folds them). LSA's parts
  (mixer thread, FastMixer, audioserver's other threads, the HAL's writer): 376 + 0 + 227 +
  259, 430 + 0 + 259 + 319, 604 + 0 + 207 + 243, 594 + 373 + 207 + 452, 1052 + 375 + 201 +
  464, 899 + 374 + 205 + 467.
- The HAL's thread that runs flat out after a restart did so through the mono and the stereo
  track again (48084 and 48096), this time under the process's own name (`audio.service`),
  not `HwBinder`: `measure.py` knows it by "inder" in the name, so its table has that
  thread in "other" and in "all" for those two rows (60.38x and 47.73x). It is out of the
  sums above, as in the earlier records. `measure.py` is not changed.
- Memory (Pss, audioserver): after the start 38.4 MB (stock 19.3); plain tracks 39.2 to
  40.4; spatializing 45.2 to 50.9. AudioFlinger's processing time per cycle on the primary
  thread: 1.44 ms on average, 9.4 at most (the seventh build 1.43 and 4.3).

The allocator in a profile (15:56 to 15:58; `simpleperf record -e cpu-cycles -f 5000
--call-graph fp` for 8 s in a 24 s track, every sample written out with its call chain; a
sample counts when a `malloc`, `free`, `operator new` or `operator delete` entry or one of
the allocator's own functions is anywhere in its chain; thousands of cycles per 20 ms
inside the 8 s; this session's scratch `prof9/alloc.py`, `prof9/samples-*.txt`):

| | thread | all | under the allocator |
|---|---|---|---|
| LSA, ninth build, the speaker, stereo (plain) | the deep-buffer mixer thread | 201 | 0 |
| | the HAL's writer | 162 | 0 |
| LSA, ninth build, the speaker, 7.1.4 (spatialized) | the primary mixer thread | 1216 | 0 |
| | its FastMixer | 363 | 0 |
| | the HAL's writer | 405 | 0 |
| stock, the headset, stereo (plain) | its mixer thread | 560 | 33.9 (6.1 %) |
| | the HAL's writer | 630 | 17.5 (the Bluetooth HAL's own parcels) |
| stock, the headset, 7.1.4 (spatialized in the HAL) | its mixer thread | 1084 | 54.1 (5.0 %) |
| | the spatializer's callback thread | 200 | 33.1 |
| | the HAL's writer | 816 | 30.3 |
| | the HAL's effect thread | 4527 | 0 |
| recorded, 07:35: stock, the headset, stereo | its mixer thread | 824 | 56 |
| recorded, 07:35: LSA, sixth build, the headset, stereo | its mixer thread | 575 | 39 |

- **Not one of the 2229 and 5448 samples of the ninth build names an allocator function**,
  on any of the recorded threads.
- **Stock's rows of this day are the headset's, not the speaker's**: the Bluetooth headset
  became the active device at 15:57:32, between the two sides. The speaker has no profile of
  the code before the patch. The sites are in the thread loop whatever the output is; a
  headset's cycle is 10 ms, the speaker's 20.
- Whose calls stock's 33.9 are (stereo, its mixer thread): `getAudioDeviceTypes` under
  `collectTimestamps_l` 7.7; a mediametrics item 9 or more (`submitBuffer` 3.1, its parcel
  2.3 + 1.8 + 1.7); the effect chains' vector 3.0; frees in `threadLoop` itself 3.6 + 2.3.
  They are the patch's sites.
- What the profile does not show: an allocation rarer than 8 s; the patch without LSA; the
  headset's thread with the patch.

**The audit of what runs, and audioserver's memory by mapping** (2026-12-14; the user: "check
for remaining stock path that did not get replaced with this position based renderer, ensure
no redundent things are running").

Threads that do work during a track, both processes, from the runs `HsMsHP` (the headset) and
`1VrHbu` (the speaker), CPU ms over a 9 s track (7.1.4 / stereo):

| thread | stock, headset | LSA, headset | stock, speaker | LSA, speaker |
|---|---|---|---|---|
| the HAL's effect thread (stock's spatializer) | 2021 / 0 | none | none | none |
| `Spatializer-looper` (audioserver) | 170 / 0 | under 4 | under 4 | under 4 |
| the output's mixer thread | 898 / 597 | 1029 / 254 | 239 / 14 (the deep-buffer thread 202 for stereo) | 728 / 13 (220) |
| its FastMixer | none | 477 / 394 | 631 / 0 | 620 / 0 |
| the HAL's writer | 801 / 707 | 806 / 635 | 879 / 170 | 835 / 179 |
| `lsa-manager` | none | 6 / 8 | none | 5 / 7 |
| the mixer threads that play nothing (each) | 23 to 27 / 16 to 17 | 28 to 32 / 15 to 17 | 36 to 37 / 12 to 21 | 33 to 34 / 14 to 21 |

- **Nothing of stock's spatializer runs under LSA.** The patches make no effect
  (`Spatializer::create`: "there is no effect to load"), no spatializer thread
  (`AudioFlinger::openOutput_l`: an output flagged SPATIALIZER is a mixer thread) and no
  spatializer output in the policy. What is left of it is its library in the HAL's process,
  loaded by the vendor's `audio_effects.xml` and idle: 172 kB resident, 8 kB of it written.
- **What still takes a stock path under LSA, by the patches:** a track above 12 channels or
  in Ambisonics (the mixer's limits: pending), a track with a session effect chain
  (pending), fast tracks, direct, offloaded and bit-perfect tracks and those with preferred
  mixer attributes, the duplicating thread itself (its downstream threads are LSA's), the
  VoIP, in-call and ultrasound outputs, an output with haptic channels, and a track in the
  output's own layout that may never be spatialized.
- LSA's own threads: `lsa-manager` 5 to 8 ms of CPU per 9 s of playing; the warm-up thread
  ends after the start.

audioserver's memory by mapping (`/proc/<pid>/smaps` summed by name, kB, 12 s after a start
and a 2 s mono track; the scratchpad's `mem/smaps.sh` and `mem/*.txt`; the test binds the
build's files from a tmpfs, where a file's resident pages count as private dirty: in a
flashed image they are clean pages of the system partition):

| | stock | LSA, seventh build | LSA, eighth build |
|---|---|---|---|
| all (Pss) | 23528 | 42047 | 39508 |
| `[anon]` (its own allocations) | 10244 | 18932 | 15960 |
| `/system/bin/audioserver`, resident | 2720 | 12516 | 12520 |
| after a 7.1.4 track on the headset: all | not taken | 46647 | 44161 |
| after it: `[anon]` | not taken | 23360 | 20424 |

- **The bank for a tracked head was read at every boot** (`ctx::warm_up`:
  `bank_with_source`, 2.8 MB), head tracker or not. Now when head tracking is turned on
  (`lsa_set_head_tracking_mode`, `Ctx::warm_bank`, a thread of its own), at boot only if it
  already is; where the tables lie beside the SOFA file, as an image ships them, the first
  design that follows the head reads it in any case. Measured: 2.97 MB less of its own
  memory after a start, 2.94 MB less after a spatialized track.
- **The executable is resident whole, whatever the start-up does.** It is 12.9 MB (stock's:
  3.1), 11.07 MB of code: the engine 7.97 MB in 571 functions, of which the output pass's
  precompiled variants 7.3 MB in 246 (`fused::out_pass`: rows for 0 to 12 live outputs and
  35, `out-rows-12`, the user's decision of 2026-12-12; a variant is 30 to 70 KB),
  AudioFlinger's own C++ 1.6 MB, rustfft and realfft 0.65 MB, Rust's library 0.5 MB. Tried
  on the phone with the bench's executable (10.0 MB), its unmapped pages first put out of
  the page cache (143 of 2566 left): reading it into the page cache without mapping it
  (`MADV_WILLNEED`) and running each new engine once on the manager thread; neither; and
  the start-up as it is (`engine::map_code`: every read-only page mapped). In all three
  2427 of its 2566 pages were in memory at the end and all of the file's mapping was
  resident (9776 kB), with 0 to 2 minor page faults in the first render: the kernel reads
  around every page a run touches and maps what is there. So the start-up's mapping costs
  nothing that would not be held anyway, and the variants cost their size. Not changed
  (the trial is not in the code). What would shrink it is fewer precompiled rows, which is
  the user's decision to change.
- What is left of the distance to stock after a start, 16.0 MB against 10.2 of own memory:
  the HRTF set (2.9 MB: every spatial design is made from it) and about 3 MB not broken
  down (five threads' state, the context, allocator overhead).

**The cut in the bench** (2026-12-14; the phone, one A55 at 2.1 GHz, 48 kHz, a 7.1.4 bed,
median us of the LSA calls; `lsa-bench-m1`, the sources before the cut, and `lsa-bench-fit2`,
with it, run in turn, twice; the scratchpad's `fit/fitrows2.sh` and `fit/rows-fit2.txt`):

| what plays, the cycle | without the cut | with the cut | | every cache level emptied: without | with | |
|---|---|---|---|---|---|---|
| the speaker, 960 frames | 325.1, 321.5 | 240.2, 241.0 | 0.74x | 435.8, 435.6 | 334.5, 336.1 | 0.77x |
| the speaker, 480 | 200.0, 194.4 | 153.0, 153.0 | 0.78x | 279.6, 278.3 | 226.2, 225.5 | 0.81x |
| the speaker, 192 | 104.7, 105.1 | 93.3, 93.3 | 0.89x | 168.4, 166.3 | 152.2, 150.8 | 0.91x |
| headphones, head not tracked, 192 | 91.9, 91.9 | 78.8, 79.1 | 0.86x | 146.3, 145.5 | 137.9, 135.8 | 0.94x |
| headphones, head not tracked, 480 (not cut) | 160.5, 160.3 | 159.5, 160.0 | 1.00x | 234.4, 231.5 | 237.0, 233.4 | 1.01x |

With the core's own two cache levels emptied (`--cold 512`): the speaker 338.3 and 319.9 /
247.6 and 244.8 at 960 frames, 202.8 and 202.1 / 160.6 and 157.3 at 480, 110.6 and 110.6 /
97.0 and 98.4 at 192; headphones 97.8 and 98.9 / 86.3 and 84.4 at 192. The 864-point
transform for the headphones' 480-frame cycle (tried, not kept; `lsa-bench-fit1`,
`fit/rows-fit1.txt`): 161.6 and 160.1 on 1024 points, 158.2 and 160.2 on 864; 167.4 and
168.7 against 167.1 and 165.9 with two levels emptied; 231.1 and 231.9 against 227.5 and
290.3 with all three.

The phone's speaker, 960 frames a cycle, the mixer thread on each side (mono and stereo: the
deep-buffer thread; 5.1 and 7.1.4: the primary one, whose FastMixer costs the same on both
sides and is not in the figures). Stock folds 5.1 and 7.1.4 to stereo; LSA spatializes them.

| track | stock (run `vbXBwy`) | LSA, the build before the morning's (run `vbXBwy`) | stock (run `61Qs2l`) | LSA rendering the speaker as headphones (run `61Qs2l`) |
|---|---|---|---|---|
| mono 48 kHz | 331 | 407 | 360 | 425 |
| stereo 48 kHz | 374 | 432 | 413 | 471 |
| stereo 44.1 kHz | 642 | 697 | 633 | 661 |
| 5.1 48 kHz | 274 | 681 | 301 | 777 |
| 5.1 44.1 kHz | 559 | 1192 | 546 | 1294 |
| 7.1.4 48 kHz | 326 | 1073 | 326 | 1178 |

The speaker with the engine of 2026-12-14 (the fourth session; the user: "yes, build and
measure now"; the ROM tree's fifth build, audioserver `ddcf9569e906`, 12,926,248 bytes; run
`rpT4UR` in the `115003603732` scratchpad, 2026-12-14, 02:32, `STOCK=<vbXBwy's stock.txt>
MEASURE=1 run.sh new`: LSA alone, the headset not connected). The same output, threads, mix
buffer (960 frames) and tracks as the run `vbXBwy`; the mixer thread on each side, thousands
of cycles per 20 ms, and for LSA thousands of instructions after the stroke:

| track | stock (run `vbXBwy`) | LSA, the build before the morning's (run `vbXBwy`) | | LSA, engine of 2026-12-14 (run `rpT4UR`) | |
|---|---|---|---|---|---|
| mono 48 kHz | 331 | 407 / 110 | 1.23x | 366 / 89 | 1.10x |
| stereo 48 kHz | 374 | 432 / 76 | 1.16x | 409 / 74 | 1.10x |
| stereo 44.1 kHz | 642 | 697 / 274 | 1.09x | 688 / 278 | 1.07x |
| 5.1 48 kHz | 274 | 681 / 289 | 2.48x | 680 / 264 | 2.48x |
| 5.1 44.1 kHz | 559 | 1192 / 853 | 2.13x | 1156 / 825 | 2.07x |
| 7.1.4 48 kHz | 326 | 1073 / 605 | 3.29x | 1152 / 552 | 3.53x |

- Stock folds 5.1 and 7.1.4 to stereo there; LSA spatializes them (speakers mode, latency 48
  frames). The FastMixer of the primary thread, both sides, 360 to 372 thousand cycles per 20
  ms, is not in the figures. 0 underruns, audioserver kept its pid, 0 crash or panic lines, 0
  denials; the plain tracks played without an engine.
- **The spatialized rows did not get measurably cheaper in AudioFlinger in this run.** The
  mixer thread executes 9 % fewer instructions for 5.1 and 7.1.4 than the earlier build (the
  bench's 350 us against 320) and took as many cycles or more: 2.1 cycles an instruction for
  7.1.4 where it was 1.8. The bench's cold figure says the same (435.5 us before the session,
  428.5 after, with every cache level emptied; warm 350 and 320): what was removed (copies,
  a scan) was cheap work that also brought memory in. But the next table's run, of the same
  render code, gives 1082 for 7.1.4 and 627 for 5.1: one run's cycles are good to 4 to 8 %
  and no finer. The plain rows are 366 and 389 for mono (407 before), 409 and 425 for stereo
  (432 before).
- audioserver's other threads, CPU per 20 ms: 83 to 90 us for the plain tracks, 65 and 80 us
  spatializing, 1359 us in the first spatialized track (the speaker's design built once).
  Memory (Pss): 37.4 MB after the start, 39 to 46 MB playing plain tracks, 53 to 54 MB
  spatializing (the earlier build: 40.5 to 46 and 54.5 to 55.4). CPU in the 14 s after a
  start: 6 ms. AudioFlinger's processing time per cycle on the primary thread over the run:
  1.58 ms on average, 4.9 ms at most (the earlier build: 1.55 and 4.3).

The speaker once more, with the build that has the memory change (the user: "build and test
remaining"; the ROM tree's sixth build, audioserver `02b569c8e60b`, 12,934,464 bytes; run
`9EgWpM`, 2026-12-14, 03:52; the same command, output, buffer and tracks). Its render code is
the fifth build's (the same instructions to 2 %), so the two runs also show how far two runs
of one render code lie apart in AudioFlinger. The mixer thread, thousands of cycles per 20
ms, and for LSA thousands of instructions after the stroke:

| track | stock (run `vbXBwy`) | LSA, fifth build (run `rpT4UR`) | | LSA, sixth build (run `9EgWpM`) | |
|---|---|---|---|---|---|
| mono 48 kHz | 331 | 366 / 89 | 1.10x | 389 / 90 | 1.17x |
| stereo 48 kHz | 374 | 409 / 74 | 1.10x | 425 / 75 | 1.14x |
| stereo 44.1 kHz | 642 | 688 / 278 | 1.07x | 635 / 272 | 0.99x |
| 5.1 48 kHz | 274 | 680 / 264 | 2.48x | 627 / 257 | 2.28x |
| 5.1 44.1 kHz | 559 | 1156 / 825 | 2.07x | 1210 / 828 | 2.17x |
| 7.1.4 48 kHz | 326 | 1152 / 552 | 3.53x | 1082 / 557 | 3.32x |

- **Two runs of the same render code differ by 4 to 8 % in cycles** (7.1.4: 1152 and 1082;
  5.1: 680 and 627; stereo at 44.1 kHz: 688 and 635), with the same instructions. One run of
  9 s a track cannot show a change of the size this session made to a spatialized bed (9 %
  fewer instructions): the earlier build's 1073 for 7.1.4 lies inside the spread. What one
  run does show is the instructions.
- Memory (Pss) with the memory change: 37.5 MB after the start (as before: no engine exists
  then), 39.7 to 40.9 MB playing plain tracks (the fifth build: 39.3 to 45.5), 49.0 to 50.7
  MB spatializing (the fifth build: 53.3 to 54.2; stock: 24.5 to 25.4). 0 underruns, no
  crash, no denial; audioserver's other threads 64 to 81 us of CPU per 20 ms, 1297 us in the
  first spatialized track; AudioFlinger's processing time per cycle on the primary thread
  1.51 ms on average, 4.1 ms at most.

Earlier runs of both sides (the first version, the night of 2026-12-12): "Efficiency work".

**The bench on the phone**: Pixel 7 Pro, `taskset 1` (one Cortex-A55, 2.1 GHz under the bench),
`lsa-bench` with its default 20000 cycles, the MIT KEMAR set, a 7.1.4 bed unless said; the LSA
calls of one cycle, median / p99 as a share of the cycle (the mean where the head moves), or
the median in us. "Not tracked" is `--still`, "moving" the default, "turned" `--turned`.

| scenario | rate, cycle | engine of 2026-12-13, morning (`lsa-bench-final`; the second session's record) | engine of 2026-12-13, evening (`lsa-bench-s3`) |
|---|---|---|---|
| headphones, head not tracked | 48 kHz, 480 frames | 252 us | 186 us |
| headphones, head turned, at rest | 48 kHz, 480 | 253 us | 202 us |
| headphones, head moving | 48 kHz, 480 | 792 us | 575 us |
| headphones, head not tracked | 48 kHz, 960 | 2.0 / 2.4 % (400 us) | 1.5 / 1.7 % (290 us) |
| headphones, head moving | 48 kHz, 960 | 2.3 / 7.4 % (mean 4.4 %) | 1.8 / 6.0 % (mean 3.5 %) |
| headphones, 26 positions + order 7, head not tracked | 48 kHz, 960 | 13.9 / 15.7 % | 10.6 / 16.0 % |
| headphones, 26 positions + order 7, head moving | 48 kHz, 960 | 16.2 / 27.6 % (mean 21.0 %) | 15.4 / 30.6 % (mean 18.0 %) |
| headphones, head not tracked | 192 kHz, 3840 | 12.2 / 13.0 % | 9.8 / 11.9 % |
| headphones, head moving | 192 kHz, 3840 | 13.4 / 31.6 % (mean 20.6 %) | 11.2 / 27.1 % (mean 17.1 %) |
| headphones, 26 positions + order 7, head not tracked | 192 kHz, 3840 | 86.8 / 88.1 % | 71.4 / 73.2 % |
| headphones, 26 positions + order 7, head moving | 192 kHz, 3840 | 98.5 / 138.3 % (mean 115.2 %) | 85.6 / 118.9 % (mean 99.0 %) |
| headphones, head moving | 48 kHz, 192 (4 ms) | 8.2 / 10.0 % | 8.3 / 11.1 % |
| headphones, head moving | 192 kHz, 768 (4 ms) | 31.5 / 36.2 % | 34.1 / 40.0 % |
| the speaker | 48 kHz, 480 | 215 us | 219 us |
| the speaker | 48 kHz, 960 | 1.7 / 2.4 % (342 us) | 1.7 / 2.0 % (350 us) |

- Between the two (the third session's intermediate builds, 48 kHz, medians in us): one
  partition and the fitted transform, without the folding: headphones not tracked 196 at 480
  frames and 310 at 960, head moving 562 at 480; the speaker 218 and 345.
- The morning column was run again on 2026-12-13, evening, for a few rows before the user
  stopped it, and came out the same: headphones at 960 frames, not tracked 2.0 / 2.4 %, moving
  2.3 / 7.3 % (mean 4.3 %); 26 positions + order 7, not tracked 14.1 / 19.2 %, moving 16.1 /
  27.6 % (mean 20.8 %); 4 ms at 192 kHz 32.5 / 44.7 %.
- The other rows of the README's tables (plain tracks, the A78 and X1 columns, the speaker at
  192 kHz and in 4 ms cycles) are of the morning's engine; the evening's changes do not reach
  them and they were not run with it.
- With fewer cycles than the default a moving head's rows come out differently ("Gotchas
  met"): such runs are not in this record.

**The bench on the phone, the fourth session** (2026-12-13, 22:40, to 2026-12-14, 01:25; the
same phone, core, set and conditions as above; the phone's load average 0.9 to 1.2 before each
run; 48 kHz only: no tables for 192 kHz were written for these builds). Median / p99 as a
share of the cycle, or the median in us:

| scenario | cycle | engine of 2026-12-13, evening (the record above; plain rows: `lsa-bench-s4base`, that engine with this session's bench) | engine of 2026-12-14 (`lsa-bench-s4`) |
|---|---|---|---|
| headphones, head not tracked | 480 frames | 186 us | 159 us (160 in a second run: p99 218) |
| headphones, head turned, at rest | 480 | 202 us | 173 us (172; p99 226) |
| headphones, head moving | 480 | 575 us | 550 us (536; p99 643) |
| headphones, head not tracked | 960 | 1.5 / 1.7 % (290 us) | 1.2 / 1.6 % (248 us) |
| headphones, head moving | 960 | 1.8 / 6.0 % (mean 3.5 %) | 1.6 / 5.8 % (mean 3.3 %) |
| headphones, 26 positions + order 7, head not tracked | 960 | 10.6 / 16.0 % | 10.9 / 15.0 % |
| headphones, 26 positions + order 7, head moving | 960 | 15.4 / 30.6 % (mean 18.0 %) | 13.1 / 22.9 % (mean 16.9 %) |
| headphones, head moving | 192 (4 ms) | 8.3 / 11.1 % | 7.9 / 9.5 % |
| headphones, head not tracked | 192 (4 ms) | not measured | 2.3 / 3.6 % (92 us) |
| the speaker | 480 | 219 us | 195 us (200; p99 254) |
| the speaker | 960 | 1.7 / 2.0 % (350 us) | 1.6 / 1.9 % (320 us) |
| the speaker | 192 (4 ms) | not measured | 2.6 / 3.8 % (106 us) |
| a stereo track alone, plain | 480 | 3.0 us | 2.1 us |
| a mono track alone, plain | 480 | 3.4 us | 1.8 us |
| plain 5.1 + stereo (the plain bed's engine) | 480 | not measured | 17.2 us |
| a stereo track alone, plain | 960 | not measured | 3.7 us (p99 3.8) |
| a mono track alone, plain | 960 | not measured | 3.1 us (p99 3.2) |
| plain 5.1 + stereo | 960 | not measured | 31.4 us (p99 34.3) |

With cold caches (`--cold 8192`: before every timed cycle 8 MB of other data written and 100
KB of other code run, then the output cleared and the slots written; 4000 cycles; median us):

| scenario | cycle | engine of 2026-12-13, evening (`lsa-bench-s4base`) | engine of 2026-12-14 (`lsa-bench-s4`) |
|---|---|---|---|
| a mono track alone, plain | 480 | 11.5 | 6.5 |
| a stereo track alone, plain | 480 | 10.2 | 6.5 |
| plain 5.1 + stereo | 480 | 44.9 | 37.5 |
| headphones, head not tracked | 480 | 234.7 | 229.9 |
| headphones, head turned, at rest | 480 | 254.5 | 254.5 |
| headphones, head moving | 480 | 687.9 | 689.5 |
| the speaker | 480 | 292.2 | 273.7 |
| a mono track alone, plain | 960 | 14.0 | 7.8 |
| a stereo track alone, plain | 960 | 12.7 | 8.7 |
| plain 5.1 + stereo | 960 | 66.0 | 49.4 |
| headphones, head not tracked | 960 | 353.2 | 332.7 |
| the speaker | 960 | 435.5 | 428.5 |

- With only the core's own two cache levels emptied (`--cold 512`, 20000 cycles), the
  evening's engine: a mono track 5.0 us at 480 frames and 7.0 at 960, a stereo track 4.3 and
  6.3, headphones with the head not tracked 188.5 and 298.0, the speaker 221.6 and 352.8. The
  engine of 2026-12-14: headphones, 480 frames, 167.4 and 168.5 (two runs of 4000 cycles, the
  executable `lsa-bench-p1` with its prefetch switch off: the same code as `-s4`).
- The session's steps, warm, median us (headphones with the head not tracked at 480 / the
  speaker at 480 / headphones at 960 / the speaker at 960):
  - the evening's engine: 186 / 219 / 290 / 350;
  - `-k7`, the port's kernels and the fixed cost: 177.0 / 209.8 / 279.2 / 339.5 (a stereo
    track 2.1, a mono track 1.8);
  - `-c2`, the windows in place and the transform's fused last pass: 165.5 / 200.9 / 258.1 /
    330.5;
  - `-b1`, sources into the engines' history: 160.2 / 195.4 / 248.0 / 316.4;
  - `-s4`, the same sources as `-b1` built again as the final ones: 159.4 / 195.4 / 248.1 /
    320.0.
- Not kept, the same four rows: `-c3`, the block input by input: 167.6 / 200.0 / 257.2 /
  338.1; `-c4`, the products unit by unit with the wide kernels: 171.2 / 202.2 / 255.4 /
  344.2; `-c5`, one executable with a switch, back to back: the wide kernels 167.7 / 201.4 /
  255.2 / 335.1, the existing kernels in unit order 167.7 / 197.4 / 260.3 / 332.9; `-p1`,
  prefetching off and on, twice (headphones, 480): 161.5 and 161.3 off, 166.1 and 168.0 on;
  with `--cold 512` 167.4 and 168.5 off, 177.5 and 177.3 on; with `--cold 8192` 231.9 and
  235.9 off, 236.4 and 239.7 on.
- The port's kernels alone (`lsa-bench-s4 --frames 480 kernels`; ns a call, the fastest of
  many): `spread`, rows stored: 220 for one channel, 763 for two, 2973 for six, 3482 for
  eight, 5734 for twelve, 34751 for 64; twelve rows added to: 10061; `weave`: 925 for a
  stereo output, 6364 for six channels, 5822 for eight, 9766 for twelve; `pan1_stereo` 966;
  stereo frames into stereo frames (`direct`) 929; their peak 640. Forms of `spread` that
  were not kept, twelve channels stored: a kernel per channel count 6277, the row mode and
  the last group's shape given at run time 9339 (kept: 5503 in that run).
- audioserver's size was not measured (no ROM build): the bench executable grew from
  10,426,896 to 10,486,200 bytes over the session, its own two additions included.

**The tenth build on the speaker: OpenJOC's objects** (the fifth session; the user: "make it
work on the phone, do all \"not done\"", "The phone has sample clips for testing"; the tree
staged with LSA, its three addons and `openjoc-scene`'s three patches; audioserver
`c20e8c3b8da9`, `libaudioclient.so` `925985ed0e13`, `audioflinger-aidl-cpp.so` `80125ab46a0a`,
`libsfplugin_ccodec.so` `986e9be1603d`, the component (the codec APEX's variant)
`24d000fafb0f`; staged and compiled a second time from the patch files as they are: the same
five hashes. Runs of `scripts/tests/openjoc-scene/run.sh` in the `574949569769` scratchpad's
`phone/openjoc-scene-test.<run>`, 19:37 to 20:10: `vpIwyt` (the first), `1yX12m` (`MEASURE=1
run.sh stock`: the phone's own audioserver `c4fee7eaec0c` and component `639b673b2dc0`),
`DMoK0a` (`MEASURE=1 run.sh new`), `vkdGvG` (`KEEP=1` for the profile), `JxL6bn`, `QzV0io`
(stock, the Matroska clip), `fX3Qpc`. The player: the test's `ObjPlay.java` (MediaExtractor,
`c2.android.eac3joc.decoder` with KEY_MAX_OUTPUT_CHANNEL_COUNT 99, an AudioTrack written each
output buffer of the codec as it is), the track's volume 0.05, the phone's speaker, 960 frames
a cycle, the headset not connected. Every run: 0 underruns, audioserver and media.swcodec kept
their pids, 0 crash or panic lines, 0 denials (the test gives the live policy
`allow audioserver ksu:memfd_file`: its player is a root process, not an app), the phone on
its own files again afterwards.)

What played (`LSA objects: N cycles played as objects, M not` on the thread's dump):

| play | as objects | not |
|---|---|---|
| `atmos.mp4`, float, 20 s, the first play after the audioserver start | 830 cycles by its 18th second | 60 (the first 1.2 s: the object engine is made; the PCM plays through the bed) |
| the same as 16-bit PCM, next | 754 more by its 18th second | 0 more |
| the same through a player that copies the PCM | 0 more | 0 more (the track has no sidecar: the PCM plays as a 5.1 bed) |
| the same with `debug.c2.eac3joc.objects=0` | 0 more | 0 more |
| `atmos.mp4`, 24 s with a pause of 1 s and a flush with a seek 40 s on | 977 by its 22nd second | 59 (the start) |
| "Atmos Quick Check by Nick Matzke.mp4", float, 20 s | 830 by its 18th second | 57 (the start) |
| the same with the pause and the seek | 704 more | 0 more |
| `HDR10Plus_PB_EAC3JOC.mkv` | the codec gives no buffer, on the phone's own component too (`QzV0io`) | |

Thousands of CPU cycles per 20 ms of audio (`atmos.mp4`, 20 s a play, counted over 6 s from
its third second on; after the stroke the mixer thread's instructions in thousands):

| run | play | the decoder's process (media.swcodec) | the player | the mixer thread | its FastMixer | all of audioserver | the audio HAL's process | the four processes |
|---|---|---|---|---|---|---|---|---|
| the phone's own (`1yX12m`) | float (5.1 core bed, not spatialized: stock's spatializer is off on the speaker) | 2802 | 1903 | 395 / 57 | 451 | 1019 | 522 | 6245 |
| the phone's own | 16-bit | 3549 | 2225 | 492 / 53 | 569 | 1387 | 48581 | 55741 |
| the tenth build (`DMoK0a`) | float, objects | 2799 | 2198 | 3093 / 1844 | 484 | 3776 | 559 | 9332 |
| the tenth build | 16-bit, objects | 3747 | 2472 | 4314 / 1831 | 587 | 5244 | 48593 | 60057 |
| the tenth build | float through a copying player (the PCM as a 5.1 bed) | 2579 | 2070 | 754 / 216 | 464 | 1407 | 546 | 6602 |
| the tenth build | float, the decoder's own 5.1 render (the PCM as a 5.1 bed) | 2348 | 1804 | 787 / 213 | 468 | 1463 | 533 | 6147 |

- The second play of both runs has 48.6 million cycles per 20 ms in the audio HAL's process
  (one of its binder threads, as in earlier records) and more cycles for the same
  instructions everywhere else (the mixer thread 4314 for 1831 against 3093 for 1844): the
  phone's state in those 6 s. The rows are recorded as measured; the float rows are the ones
  to read.
- **The transport.** The decoder's process: 2799 giving the objects, 2348 and 2802 rendering
  the core bed's 5.1 (this build and the phone's own: two runs of one job, 19 % apart). The
  player: 2198 against 1804 to 2070 (the sidecar's copy of 25 planes, 153,600 bytes per
  access unit, and the look-up).
- **The render.** The mixer thread: 3093 against 787 as a 5.1 bed (3.9 times; 1844 thousand
  instructions against 213). The four processes together: 9332 against 6147 (1.52 times)
  and 6245 on the phone's own, which does not spatialize on the speaker.
- **The mixer threads' profile while the objects play** (`vkdGvG`, 10 s, 5330 samples,
  `simpleperf record -e cpu-cycles -f 4000` on audioserver's `AudioOut_*` threads; the
  scratchpad's `prof-obj/prof.sh`): `fft::Plan::forward` 23.5 %, `kernel::tile_portable`
  21.6 %, `objects::neon::k` 11.9 %, `render::Instance::render` 11.4 %,
  `engine::State::block_output` 8.0 %, `memmove` 3.8 %, `fused::scan_channel` 2.6 %,
  `prepareTracks_l` 1.3 %, `threadLoop` 1.0 %, everything else under 1 % each
  (`lsa_objects_feed` 0.3 %). The speaker's design: 26 virtual speakers by crosstalk
  cancellation on FL/FR, 597 taps.
- CPU time over a whole play (`vpIwyt`, 12 s, the start included): media.swcodec 21.7 ms per
  second of audio, the mixer threads 137.1, the FastMixer 25.2, the audio HAL's process 35.6.
- Not measured: headphones (a headset or `LSA_MODE=headphones`), memory, a second clip's
  cost.

**The object render by state** (the fifth session, 2026-12-14; the user: "Audit ... Measure via
dynamic state space modelling"). `lsa-bench obj-spk` on the phone (`taskset`, `--frames 960`,
warm caches, the core's governor at `performance` for the runs and put back: 2.098 GHz on the
A55, cpu0, and the A78, cpu4, at its highest), the program of 26 segments (`bench/src/objs.rs`),
120 cycles a segment, the median time of the LSA calls (`lsa_objects_feed` + `lsa_render`) over
a segment's cycles from the 20th on, three runs a build in turn (`final.sh`, `final.log` in the
`574949569769` scratchpad). The baseline is the core before the session's changes
(`lsa-bench-o0`), the new one `lsa-bench-o6`. The output's hash is the same in both for all
eight cases (960 and 480 frames: the speaker `a8b32a4f9923c417` / `a1d8aab941d7921c`, headphones
with the head moving `5f2433901bb7fc14` / `a0bd653137b576f0`, still `c2ab1ef2492996ae` /
`b95c0630d1debf95`, turned `8a6217507f516f23` / `15bf738fe3f33a83`; on the host
`dd9bbe953f80b19f` and `35efd1c27f4b0d56` for the first two at 960).

Microseconds per 20 ms cycle, median of three runs (lowest to highest in brackets):

| bed, objects, moving, commit period | A55 before | A55 after | | A78 before | A78 after | |
|---|---|---|---|---|---|---|
| silence | 170 (168-171) | 137 (130-138) | 0.81 | 51 (50-51) | 44 (44-44) | 0.87 |
| 5, 0 | 1509 (1485-1526) | 1356 (1348-1459) | 0.90 | 337 (335-347) | 290 (288-291) | 0.86 |
| 8, 0 | 1509 (1493-1601) | 1384 (1358-1543) | 0.92 | 339 (337-350) | 294 (292-294) | 0.86 |
| 5, 1 at rest, LFE | 2024 (2017-2050) | 1710 (1682-1726) | 0.84 | 443 (436-444) | 343 (341-345) | 0.77 |
| 5, 4 at rest, LFE | 2085 (2063-2089) | 1734 (1640-1757) | 0.83 | 460 (453-466) | 360 (359-363) | 0.78 |
| 5, 8 at rest, LFE | 2158 (2134-2166) | 1826 (1731-1948) | 0.85 | 480 (473-484) | 381 (379-381) | 0.79 |
| 5, 16 at rest, LFE | 2234 (2222-2334) | 1992 (1937-2160) | 0.89 | 513 (511-522) | 418 (418-420) | 0.81 |
| 5, 16 moving, 384, LFE | 2736 (2734-3122) | 2582 (2534-2871) | 0.94 | 641 (639-649) | 548 (547-551) | 0.86 |
| 8, 16 moving, 384, LFE | 2908 (2899-3167) | 2618 (2525-2929) | 0.90 | 645 (643-652) | 557 (554-558) | 0.86 |
| 0, 1 moving, 384 | 1997 (1890-2008) | 1636 (1510-1882) | 0.82 | 442 (441-442) | 346 (343-346) | 0.78 |
| 5, 11 of which 7 move, 384, LFE | 2501 (2470-2523) | 2295 (2004-2478) | 0.92 | 561 (559-567) | 467 (467-468) | 0.83 |
| 5, 11 of which 7 move, 1536, LFE | 2512 (2504-2521) | 2097 (2008-2420) | 0.83 | 561 (559-565) | 467 (465-468) | 0.83 |
| 5, 11 at rest, LFE | 2189 (2106-2202) | 1734 (1653-1828) | 0.79 | 483 (482-490) | 388 (386-391) | 0.80 |

- The phone's load average was 5 to 7 through most of the A55 runs (other processes; 2.1 at
  the end): the A55's ranges are wide, the A78's are not.
- The new build's counters for the same segments on the A55 (thousands of cycles and of
  instructions per 20 ms, cycles in which a counter lost time left out): 5 bed 2844 / 1833; 5
  bed and 1 object 3542 / 2165; 5 bed, 11 objects of which 7 move 4836 / 2860; 16 moving 5354 /
  3439. The baseline bench's counters are not comparable (its cycles were not yet screened for
  lost counter time); its times are.
- By stage (the measuring build, `--features probe`, the same binary with `LSA_PROBE_ROWS=1`
  for the scene as rows and without; means over the program, three rounds, A55, thousands of
  cycles): the gain matrix 1552 to 1599 against 1068 to 1098; the input pass 208 to 215 against
  13; the encoder 1300 to 1319 against 1491 to 1528 (it scans and stores the scene into the
  history); the filters' input side 800 to 862 against 778 to 881, output side 403 to 420
  against 396 to 410; all 4333 to 4465 against 3827 to 4008. Both sides have the objects at
  rest and asleep; against the baseline binary's trace the encoder's constant (32 objects
  looked at in every tile) was 410 thousand cycles a cycle.
- Events per 20 ms cycle, 5 bed and 11 objects of which 7 move, before and after: first-level
  TLB refills 96,175 and 7,056 (the gain matrix 77,426 and 2,962); second-level TLB refills
  7,289 and 1,985; first-level cache refills 49,904 and 50,611; third-level cache refills 8,279
  and 9,380 (one counter beside cycles and instructions is free on this core; a run an event).
- The history's rings a page further apart (the last change, `p5` against `p6`): all stages
  0.95 and 0.99 in two rounds, the same instructions.
- The gain kernel alone (`lsa-bench matrix`, 64 inputs into 28 outputs, cycles per term of 64
  products, the fastest of 400 passes): A55 plain over rows 65.3, plain tile-major 57.2,
  blocked over rows 48.1, blocked tile-major 39.0 (outputs side by side 37.6); A78 16.4 and 8.7
  for the first and the last. With every product subnormal: the same on both cores (the render
  runs with FPCR.FZ anyway). On the host (x86-64, the compiler's SSE2 code): 23.2 over rows,
  16.8 tile-major; 1888 with every product subnormal, 138 with one sample in 64 (the plugin
  and the port set FTZ and DAZ for every call).
- On the host, by stage (the measuring build, rows against tile-major, two rounds): the gain
  matrix 514 and 516 against 392, the input pass 55 against 3, the encoder 459 against 516,
  all 1300 and 1304 against 1182 and 1181 thousand cycles a cycle; the same output hash.
- What a unit of state costs in the new build (the model, A55, cycles / instructions): a term
  of the gain plans over a tile 48 / 30.5; a forward transform 36 thousand / 20.7 thousand; a
  filter pair 8.4 thousand / 3.4 thousand; an object that plays in a tile 3.0 thousand / 2.0
  thousand, one that moves 5.3 thousand / 3.7 thousand more.
- With every cycle started on cold caches (`--cold 8192`, as a mix cycle starts in audioserver;
  the A55, two runs a build in turn, `cold.sh`, `cold.log`), microseconds per cycle, baseline
  and new: silence 276 and 239 against 184 and 194 (0.73); 5 bed 1915 and 1927 against 1654
  and 1721 (0.88); 5 bed and 1 object 2407 and 2416 against 1976 and 2040 (0.83); 5 bed and 16
  objects at rest 2679 and 2690 against 2282 and 2344 (0.86); 5 bed and 11 objects of which 7
  move 2832 and 2923 against 2525 and 2566 (0.88); 16 moving 3203 and 3260 against 2892 and
  2925 (0.90).
- Not measured: headphones by stage, memory.

**The eleventh build in AudioFlinger: the same clip as objects** (2026-12-15, 00:24 to 00:30;
the tree staged again with the changed core and the `openjoc-scene` patches as they are now:
the audio client's registry without a lock or a heap container, the component's and the
track's views without an allocation; audioserver `221f7e8076db`, `libaudioclient.so`
`f9c6e2567316`, `libsfplugin_ccodec.so` `f2759b5df46f`, the component `1bdebf3db1f7`,
`audioflinger-aidl-cpp.so` as before; run `S0ysbs`, `MEASURE=1
scripts/tests/openjoc-scene/run.sh new`, the speaker, `atmos.mp4`, 20 s a play, the track's
volume 0.05). Every play: 0 underruns, audioserver and media.swcodec kept their pids, 0 crash
or panic lines, 0 denials; the objects played from the 72nd mix cycle after the audioserver
start on (817 by the first play's 18th second), through the pause and the seek (702 more) and
as 16-bit PCM (758 more); the copying player and the decoder's own 5.1 render played the PCM;
the phone is on its own files again.

Thousands of CPU cycles per 20 ms of audio (6 s of each play; after the stroke the mixer
thread's instructions), beside the tenth build's record (run `DMoK0a`, not run again):

| build | play | the decoder's process | the player | the mixer thread | its FastMixer | all of audioserver | the audio HAL's process | the four processes |
|---|---|---|---|---|---|---|---|---|
| tenth (`DMoK0a`) | float, objects | 2799 | 2198 | 3093 / 1844 | 484 | 3776 | 559 | 9332 |
| eleventh (`S0ysbs`) | float, objects | 2009 | 2374 | 3000 / 1827 | 356 | 3380 | 441 | 8204 |
| eleventh | float, objects, with a pause and a seek | 5655 | 2835 | 3397 / 1510 | 426 | 3910 | 48689 | 61088 |
| eleventh | 16-bit, objects | 1996 | 2182 | 2948 / 1810 | 354 | 3317 | 443 | 7938 |
| tenth | float through a copying player (the PCM as a 5.1 bed) | 2579 | 2070 | 754 / 216 | 464 | 1407 | 546 | 6602 |
| eleventh | float through a copying player | 1911 | 1977 | 531 / 225 | 343 | 883 | 410 | 5180 |
| tenth | float, the decoder's own 5.1 render | 2348 | 1804 | 787 / 213 | 468 | 1463 | 533 | 6147 |
| eleventh | float, the decoder's own 5.1 render | 2772 | 1771 | 484 / 213 | 312 | 812 | 389 | 5745 |

- **In AudioFlinger the mixer thread's cycles for the objects are 3000 against 3093 and its
  instructions 1827 against 1844: inside what two runs of one build differ by.** The bed rows,
  whose render did not change, are 531 and 484 against 754 and 787 in this run: the phone's
  state differed more between the two runs than the object path did. The bench, where the
  input, the core and its clock are held, is what says by how much the path got cheaper (0.79
  to 0.94 warm, 0.73 to 0.90 cold, on the A55); in AudioFlinger one run a build does not
  resolve it.
- The clip's state, by the instructions: about 1.6 million of the mixer thread's 1.83 are
  LSA's, between the bench's silence (0.2) and its 5 bed channels (1.83): the clip's 6 s
  measured hold fewer sources than the bench's lightest playing segment, or pauses.
- The play with the pause has the audio HAL's 48.7 million cycles again (one of its binder
  threads) and the decoder's 5.7.

**The sixth round of checks on the changed core** (2026-12-14 night to 2026-12-15): the Linux
gate and the bit-identity check (`verify3.log`: both plugin kernels identical to v3.0.7, the
exports the same, core's tests with `out-rows-12`, in debug and in release, the plugin's tests
in debug and in release, the control tests, `check_plugin` for both kernels and the PipeWire
session tests for both: every step exit 0); core's tests on the host 213 passed in release, on
the phone 98 passed (`core-tests-s9`: `fft:: engine:: objects:: rotation:: kernel:: fused::
render::`, with `blocked_is_the_plan_term_by_term`); the port's tests on the host and on the
phone (`-s9`): lib 24, lockfile 1 (host), no_alloc 1, objects 3 (left 12.0 dB, then right 11.8
dB at 480 and 960 frames), render 11, switch 3 and 1 ignored, warm_up 1; the fork's C ABI tests
against this core: 22 without default features and with `scene`, 19 with default features and
`scene`.

**The twelfth build: every thread LSA mixes on a 10 ms cycle** (2026-12-15, 00:35 to 02:10;
the user, on the report of the eleventh: "why the fuck is it 20 ms cycle again!!? ... i have
fucking told you before", after "approved, use 10 ms with fast mixer" on 2026-12-13).

What was wrong: patch 0003 gave only the output flagged SPATIALIZER (the Bluetooth headset's
thread) the HAL's 10 ms buffer as its mix. The speaker's primary thread, where 5.1, 7.1.4 and
the decoder's objects are spatialized, mixed 960 frames over a HAL buffer of 480, as stock's
does; the object path was built there, the bench run with `--frames 960`, the core tuned for
calls of 15 whole tiles, and every table said "per 20 ms".

What changed:
- **The tree** (lsa-mixer's `0004-audioflinger-a-mixer-thread-LSA-mixes-mixes-10-ms-at.patch`,
  `Threads.cpp` only; written with `rompatch/author.py` from `rompatch/lsa-mixer/ten_ms.py` on
  the tree's 0003 commit; the later addons' patches apply after it unchanged): a mixer thread
  LSA mixes (`lsaMixes()`: type MIXER, no haptic channels, not VOIP_RX, INCALL_MUSIC or
  ULTRASOUND) has a playback period of 10 ms where the others have 20, by the same arithmetic
  (whole HAL buffers, at least one), and keeps the FastMixer the 20 ms period gave it. Its
  loop then asks for the lowest real-time priority, as `PlaybackThread::threadLoop` does for
  every mixer thread whose period is under 20 ms (stock's spatializer thread too). Not
  changed: a deep-buffer output (its mix is its HAL buffer), the threads LSA does not mix,
  everything while LSA does not run.
- **The core** (the Linux repository; aarch64 only, x86-64 compiles what it compiled): a
  480-frame call is 7 tiles and 32 samples, and those 32 went through the portable loops: in
  the encoder a scalar sum per channel, object and sample; in the feed matrix `kernel::part`;
  in the tile-major copy a scan over slices. Now `objects::neon::part` (the portable sum's
  own operations in its order, a product and a sum each and none fused, four samples of up to
  16 objects in registers, two channels side by side), `kernel::part_compact` (the blocked
  kernel's walk for the samples in fours) and a fixed 32-sample scan. Tests:
  `a_tile_that_is_not_whole_is_the_portable_sum` (10 cases of objects, added channels and
  lengths 7 to 61, every sample's bits) and `a_partial_tile_of_inputs_together_is_parts` (24
  plans, 8 lengths, against `kernel::part`), both passing on the host (215 tests in release)
  and on the phone (`core-tests-s10`: 103 passed, where the NEON paths are what is compared).
- **The bench's hashes** with the changed core (`lsa-bench-o7`), all eight as the baseline's:
  960 frames `a8b32a4f9923c417`, `5f2433901bb7fc14`, `c2ab1ef2492996ae`, `8a6217507f516f23`;
  480 frames `a1d8aab941d7921c`, `a0bd653137b576f0`, `b95c0630d1debf95`, `15bf738fe3f33a83`.

The tree staged and compiled (`integrate-6.log`: lsa-mixer 4 patches, openjoc-scene 3;
`m-8.log`: alone, `SOONG_INCREMENTAL_ANALYSIS=false`, 3 min 37 s): audioserver `21ebcefc9121`,
`libaudioflinger.so` `3005d42efad6`; `libaudioclient.so` `f9c6e2567316`, `libsfplugin_ccodec.so`
`f2759b5df46f` and the component `1bdebf3db1f7` as in the eleventh.

On the phone (runs `NMEwpC` and `kTAbtR`, `MEASURE=1 scripts/tests/openjoc-scene/run.sh new`
and the same with `-- /sdcard/Download/atmos.mp4:20:seek:1`; the speaker, `atmos.mp4`, 20 s a
play, volume 0.05), the output threads as AudioFlinger made them:

| thread | the HAL's buffer | its mix | FastMixer | LSA |
|---|---|---|---|---|
| `AudioOut_D` (io 13, the primary output: 5.1, 7.1.4, the objects) | 480 frames | 480 frames, 10 ms (was 960) | yes | mixes it |
| `AudioOut_15` (io 21, deep buffer: mono and stereo media) | 960 frames | 960 frames, 20 ms | no | mixes it |
| `AudioOut_2D` (io 45, FAST and RAW) | 128 frames | 384 frames, 8 ms (was 896) | yes | mixes it |
| `AudioOut_3D` (io 61, the telephony uplink) | 480 frames | 480 frames, 10 ms (was 960) | yes | has an engine object, takes no track |
| `AudioOut_25`, `AudioOut_35`, `AudioOut_45` (haptic, in-call music, VoIP) | 480 frames | 960 frames, 20 ms | yes | does not mix them |

Every play: 0 underruns, audioserver and media.swcodec kept their pids, 0 crash or panic
lines, 0 denials. The objects played from the 142nd mix cycle after the audioserver start on
(the same 1.4 s as before: 1628 cycles by the first play's 18th second), as 16-bit PCM (1511
more by its 18th second), and through the pause, the flush and the seek (1526 by the 18th
second of that run); the copying player and the decoder's own 5.1 render played the PCM (the
counter stood). The phone is on its own files again (audioserver `c4fee7eaec0c`, nothing
mounted).

**Against stock, stock in every row** (`measure.py`'s last table on the recorded stock run
`1yX12m` of 2026-12-14, the phone's own build, and this build's runs `NMEwpC` and `kTAbtR`;
stock was not measured again). Thousands of CPU cycles per 10 ms of audio in the four
processes (the decoder's, the player, audioserver, the audio HAL's); in brackets, of them
audioserver. The speaker, `atmos.mp4`. Stock's thread there mixes 960 frames (20 ms), LSA's
480 (10 ms); stock has no spatial audio on the speaker and no object render, so no row is the
same job on both sides (the third is the same decoder output through the same player):

| play | what stock did | stock | what LSA did | LSA | |
|---|---|---|---|---|---|
| float | the decoder's 5.1 render, folded to stereo | 3123 (509) | the objects, spatialized | 4573 (2164) | 1.46x |
| 16-bit (each run's second play: the HAL's binder thread flat out, 24.3 million on both sides) | the decoder's 5.1 render, folded to stereo | 27870 (693) | the objects, spatialized | 31840 (2540) | 1.14x |
| float, the decoder's own 5.1 render | the 5.1, folded to stereo | 3123 (509) | the same 5.1, spatialized | 3145 (508) | 1.01x |
| float through a copying player (not run on stock: beside stock's float play) | the 5.1, folded to stereo | 3123 (509) | the same 5.1, spatialized | 2862 (578) | 0.92x |
| float with a pause and a seek (not run on stock: beside stock's float play) | the 5.1, folded to stereo | 3123 (509) | the objects, spatialized | 3913 (1900) | 1.25x |

**On the Bluetooth headset, against stock spatializing, head tracking off and on** (the
user, 2026-12-15: "SM4 is connected and also where is with and without headtracking!!?"; the
Sennheiser Momentum 4 over A2DP; `MEASURE=1 scripts/tests/openjoc-scene/run.sh stock new`,
run `3GP4EE`, 09:27 to 09:33, and `HEAD=turn MEASURE=1 ... stock new`, run `vPMydP`, 09:47 to 09:54; stock and
this build back to back in each run, the same thread (`AudioOut_5D`, the output flagged
SPATIALIZER: 480 frames, 10 ms, on both sides; stock has no FastMixer on it, LSA has), the
spatializer on on both sides (`isSpatializerEnabled:true`); `atmos.mp4`, 20 s a play, volume
0.05). The headset has no head tracker ("HT: false"), so the head is the test's own: a HID
head tracker made through `/dev/uhid` (`scripts/tests/lsa-mixer/HeadTracker.java`, below),
which the phone's sensor service lists as `android.sensor.head_tracker` and the framework
gives to the spatializer, stock's or LSA's; it turns 30 degrees left and right every 4 s (at
most 47 degrees a second), 100 reports a second. With it the spatializer's actual mode is
RELATIVE_WORLD in every play on both sides (LSA's status line: `head tracking 2`); without
it DISABLED (`head tracking 1`). Thousands of CPU cycles per 10 ms of audio in the four
processes; in brackets, of them audioserver and the audio HAL's process together (the mixing
and the spatializing: stock's spatializer runs in the HAL's):

| head tracking | play | what stock did | stock | what LSA did | LSA | |
|---|---|---|---|---|---|---|
| off | float | spatialized the decoder's 5.1 render | 6155 (3207) | spatialized the objects | 5479 (2355) | 0.89x (0.73x) |
| off | 16-bit (each side's second play: the HAL's binder thread flat out) | spatialized the 5.1 | 29788 (26319) | spatialized the objects | 27540 (22997) | 0.92x (0.87x) |
| off | float through a copying player | spatialized the 5.1 | 5989 (3146) | spatialized the same 5.1 | 3119 (1039) | 0.52x (0.33x) |
| off | float, the decoder's own 5.1 render | spatialized the 5.1 | 5869 (3155) | spatialized the same 5.1 | 3599 (966) | 0.61x (0.31x) |
| on, the head turning | float | spatialized the 5.1 | 7794 (4845) | spatialized the objects | 5959 (3459) | 0.76x (0.71x) |
| on, the head turning | 16-bit (the second play again) | spatialized the 5.1 | 20534 (17304) | spatialized the objects | 17373 (13892) | 0.85x (0.80x) |
| on, the head turning | float through a copying player | spatialized the 5.1 | 7275 (4478) | spatialized the same 5.1 | 4107 (1887) | 0.56x (0.42x) |
| on, the head turning | float, the decoder's own 5.1 render | spatialized the 5.1 | 7492 (4553) | spatialized the same 5.1 | 4516 (1811) | 0.60x (0.40x) |

By process (after the stroke the mixer thread's instructions; stock's mixer thread is its
spatializer thread, which writes to the headset itself):

| head tracking | side | play | the decoder's process | the player | the mixer thread | its FastMixer | all of audioserver | the audio HAL's process | the four processes |
|---|---|---|---|---|---|---|---|---|---|
| off | stock | float | 1819 | 1129 | 447 / 118 | none | 663 | 2544 | 6155 |
| off | stock | 16-bit | 2057 | 1411 | 651 / 114 | none | 857 | 25462 | 29788 |
| off | stock | float, copying player | 1739 | 1105 | 422 / 114 | none | 594 | 2552 | 5989 |
| off | stock | float, the decoder's 5.1 | 1630 | 1085 | 437 / 116 | none | 608 | 2547 | 5869 |
| off | LSA | float, objects | 1821 | 1302 | 1650 / 758 | 231 | 1915 | 440 | 5479 |
| off | LSA | 16-bit, objects | 2999 | 1544 | 1732 / 751 | 254 | 2011 | 20986 | 27540 |
| off | LSA | float, copying player (a 5.1 bed) | 989 | 1091 | 456 / 183 | 197 | 669 | 370 | 3119 |
| off | LSA | float, the decoder's 5.1 (a 5.1 bed) | 1653 | 979 | 417 / 182 | 183 | 613 | 354 | 3599 |
| on, turning | stock | float | 1783 | 1166 | 568 / 124 | none | 1558 | 3287 | 7794 |
| on, turning | stock | 16-bit | 1977 | 1253 | 579 / 118 | none | 1592 | 15712 | 20534 |
| on, turning | stock | float, copying player | 1612 | 1185 | 471 / 128 | none | 1317 | 3161 | 7275 |
| on, turning | stock | float, the decoder's 5.1 | 1771 | 1167 | 505 / 125 | none | 1373 | 3180 | 7492 |
| on, turning | LSA | float, objects | 1167 | 1334 | 2577 / 1480 | 208 | 3052 | 407 | 5959 |
| on, turning | LSA | 16-bit, objects | 2066 | 1415 | 2935 / 1504 | 235 | 3475 | 10417 | 17373 |
| on, turning | LSA | float, copying player (a 5.1 bed) | 1029 | 1191 | 1041 / 537 | 204 | 1496 | 391 | 4107 |
| on, turning | LSA | float, the decoder's 5.1 (a 5.1 bed) | 1614 | 1092 | 1002 / 540 | 188 | 1428 | 383 | 4516 |

- Every play: 0 underruns, but stock's first play with head tracking off (1); audioserver
  and media.swcodec kept their pids, 0 crash or panic lines, 0 denials; the phone on its own
  files afterwards (audioserver `c4fee7eaec0c`, nothing mounted, no virtual tracker left,
  the desired head tracking mode as it was).
- LSA played the objects on the headset from its second mix cycle on (1722 and 1723 cycles
  as objects by the 18th second, 1 not; on the speaker the first 1.4 s are not), the copying
  player's and the decoder's own render as a 5.1 bed.
- **What head tracking costs, the head turning**, audioserver and the HAL's process
  together: stock 3207 to 4845 for the same play (1.51x: its HAL process 2544 to 3287, the
  rest of audioserver, where the poses are computed and sent to the effect, 216 to 990); LSA
  the objects 2355 to 3459 (1.47x: the mixer thread 1650 to 2577, 758 to 1480 thousand
  instructions; the rest of audioserver 34 to 267), a 5.1 bed 966 to 1811 and 1039 to 1887
  (1.87x and 1.82x: the mixer thread 417 to 1002).
- The decoder's process and the player are the same work on both sides in the 5.1 rows and
  move between plays by more than the difference between the sides (the decoder 989 to
  1821 for float plays): the brackets are the figures to compare.
- Not run: a tracked head at rest (`HEAD=still`); the lsa-mixer suite's tracks (mono,
  stereo, 7.1.4) on this build on the headset; a real head tracker.

**The test's head** (`scripts/tests/lsa-mixer/HeadTracker.java`, Graphene_Custom; in the
object test's dex; `HEAD=still|turn` to `openjoc-scene/run.sh`). Android's head tracker HID
protocol 1.0 over `/dev/uhid`: one application collection of a custom sensor, the
description `#AndroidHeadTracker#1.0`, the persistent unique ID all zeros (a tracker that
belongs to no audio device: `SpatializerHelper.getHeadSensorHandleUpdateTracker` takes it
for whatever device plays), the control report (reporting state, power state, report
interval 10 to 100 ms) answered as the host reads and writes it, the input report (rotation
vector, angular velocity, reset counter) sent at the host's interval while the host has the
sensor on. It asks AudioService for head tracking relative to the world (the phone had it
desired already) and puts the desired mode back at the end. The sensors HAL's log:
`detectAndroidHeadTrackerSensor: #AndroidHeadTracker#1.0`, `Dynamic sensor handle ...
connected, type 37`. Two faults found by its first run (`run-14-headset-turn.log`, stopped
after 11 minutes, nothing measured): the RandomAccessFile on `/dev/uhid` was a local, so the
runtime collected and closed it and the device went away (now a static); and `suite.sh`'s
`wait` waited for the tracker as well as for the player (now `wait $player $perf`). The
thread table of `suite.sh` also read a thread of another HAL module (a `- ` before its
lines in the dump: the headset's plain A2DP thread, `AudioOut_55`) into the thread before
it, so the duplicating thread `AudioOut_65` was printed as mixed by LSA; corrected, and
with this build on the headset it reads: `AudioOut_5D` (flagged SPATIALIZER) and
`AudioOut_55` 480 frames, 10 ms, a FastMixer, LSA mixes them; `AudioOut_65` (duplicating)
480 frames, no FastMixer, not LSA's.

**The same plays by process, this build beside the eleventh.** Thousands of CPU cycles per
10 ms of audio (6 s of each play; after the stroke the mixer thread's instructions). The
eleventh build's rows are its record (run `S0ysbs`, taken per 20 ms at a 20 ms cycle, not run
again), halved, and so is the first row, stock's (run `1yX12m`):

| build, mix cycle | play | the decoder's process | the player | the mixer thread | its FastMixer | all of audioserver | the audio HAL's process | the four processes |
|---|---|---|---|---|---|---|---|---|
| the phone's own (stock AudioFlinger), 20 ms | float: the decoder's 5.1 render, folded to stereo | 1401 | 952 | 197 / 29 | 226 | 509 | 261 | 3123 |
| the phone's own, 20 ms | 16-bit: the same (the run's second play) | 1774 | 1112 | 246 / 26 | 285 | 693 | 24290 | 27870 |
| eleventh, 20 ms | float, objects | 1005 | 1187 | 1500 / 914 | 178 | 1690 | 221 | 4102 |
| twelfth, 10 ms | float, objects | 1050 | 1145 | 1970 / 1080 | 172 | 2164 | 215 | 4573 |
| eleventh, 20 ms | 16-bit, objects | 998 | 1091 | 1474 / 905 | 177 | 1659 | 222 | 3969 |
| twelfth, 10 ms | 16-bit, objects (the run's second play) | 3292 | 1704 | 2300 / 1061 | 222 | 2540 | 24304 | 31840 |
| eleventh, 20 ms | float, objects, a pause and a seek (the run's second play) | 2828 | 1418 | 1699 / 755 | 213 | 1955 | 24345 | 30544 |
| twelfth, 10 ms | float, objects, a pause and a seek (run `kTAbtR`, its only play) | 883 | 911 | 1679 / 905 | 167 | 1900 | 219 | 3913 |
| eleventh, 20 ms | float through a copying player (the PCM as a 5.1 bed) | 956 | 989 | 266 / 113 | 172 | 442 | 205 | 2590 |
| twelfth, 10 ms | float through a copying player | 1072 | 1007 | 400 / 148 | 169 | 578 | 206 | 2862 |
| eleventh, 20 ms | float, the decoder's own 5.1 render | 1386 | 886 | 242 / 107 | 156 | 406 | 195 | 2873 |
| twelfth, 10 ms | float, the decoder's own 5.1 render | 1537 | 907 | 346 / 147 | 152 | 508 | 193 | 3145 |

- **The 10 ms cycle costs the mixer thread more for the same audio**: the objects 1970 against
  1500 thousand cycles per 10 ms of audio (1080 against 914 thousand instructions), the bed
  400 and 346 against 266 and 242. The same engine does the same sums; a 10 ms block has a
  1024-point transform per 480 frames per feed where a 20 ms block has a 1536-point one per
  960, the encoder evaluates the objects' gains for 8 tiles in 7.5 tiles' samples, and what a
  cycle costs once (waking, the track loop, cold caches) comes twice. What it buys: what LSA
  renders into a mix is heard a mix later, 10 ms and not 20. The FastMixer costs what it cost.
- **Not run on this build**: the lsa-mixer addon's own suite (mono, stereo, 5.1 and 7.1.4
  noise tracks; `scripts/tests/lsa-mixer/run.sh` refuses, rightly: the tree is staged with
  openjoc-scene, whose libraries it does not mount), so the beds that ran on the 10 ms thread
  are the clip's 5.1 PCM in two plays (on the speaker, and on the headset with head tracking
  off and on: above); those tracks on the headset; a tracked head at rest; a real head
  tracker; stereo spatialization (see "Questions waiting for the user": the deep-buffer
  output).
- **The audio HAL's 24 million cycles per 10 ms are in the second play of a run on both
  builds** (the seek play in the eleventh's run, the 16-bit play here), with the decoder's
  process at three times its other plays, and not in the seek play run alone: it goes with
  the play's place in the run, not with its mode. It is the HAL's binder thread that runs
  flat out for about half a minute after every restart, on stock and on new alike (the
  lsa-mixer test's `measure.py` leaves it out of its sums for that reason).

The bench at 480 frames a cycle (10 ms; `ten.sh o0 o6 o7`, `ten2.log`: the baseline, the build
tuned at 960 frames, and the build with the half tile's kernels, in turn; cores at their
highest clock; the hash of every run `a1d8aab941d7921c`, with cold caches `366b38b0ec888314`).
Microseconds of the LSA calls per 10 ms cycle, median over a segment's cycles, then the median
of the runs:

| state | A55 warm (3 runs): baseline | tuned at 960 | now | now / baseline | A55, every cycle on cold caches (2 runs): baseline | tuned at 960 | now | now / baseline | A78 warm (2 runs): baseline | tuned at 960 | now | now / baseline |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| silence | 94 | 73 | 74 | 0.79 | 142 | 115 | 121 | 0.85 | 23.6 | 18.9 | 19.3 | 0.82 |
| 5 bed | 929 | 904 | 882 | 0.95 | 1191 | 1090 | 1068 | 0.90 | 203 | 191 | 192 | 0.95 |
| 5 bed and LFE, 1 object at rest | 1236 | 1100 | 970 | 0.78 | 1461 | 1268 | 1205 | 0.82 | 255 | 221 | 207 | 0.81 |
| 5 bed and LFE, 8 objects that move | 1401 | 1247 | 1146 | 0.82 | 1646 | 1488 | 1406 | 0.85 | 312 | 269 | 259 | 0.83 |
| 5 bed and LFE, 16 objects at rest | 1353 | 1193 | 1079 | 0.80 | 1570 | 1414 | 1318 | 0.84 | 298 | 255 | 243 | 0.82 |
| 5 bed and LFE, 16 objects that move | 1626 | 1471 | 1352 | 0.83 | 1962 | 1760 | 1615 | 0.82 | 363 | 318 | 308 | 0.85 |
| 16 objects that move, no bed | 1479 | 1325 | 1215 | 0.82 | 1723 | 1565 | 1474 | 0.86 | 327 | 284 | 275 | 0.84 |
| 5 bed and LFE, 11 objects of which 7 move, commits every 384 frames | 1418 | 1265 | 1280 | 0.90 | 1670 | 1500 | 1418 | 0.85 | 319 | 275 | 264 | 0.83 |
| the same, commits every 1536 frames | 1422 | 1291 | 1158 | 0.81 | 1665 | 1497 | 1416 | 0.85 | 318 | 273 | 264 | 0.83 |
| 5 bed and LFE, 11 objects at rest | 1263 | 1089 | 995 | 0.79 | 1522 | 1334 | 1228 | 0.81 | 280 | 236 | 225 | 0.80 |

- Over all 26 segments: now against the baseline 0.78 to 0.95 warm on the A55, 0.81 to 0.90
  with cold caches, 0.79 to 0.95 on the A78. The warm runs of one build on the A55 differ by
  up to 10 % from run to run (the whole run shifts), the cold ones by under 2 %.
- By stage, the measuring build (`lsa-bench-p7`, `ab480.sh`, `ssm/t480b-*.csv`), 5 bed and LFE
  with 11 objects of which 7 move, thousands of cycles per 10 ms cycle on the A55: encode
  1041, the feed matrix 690, the forward transforms 612, the filter pairs 275, everything
  else 40: 2658. The same binary with the scene as rows and tile-major, means over the run,
  twice: all stages 2501 and 2458 against 2332 and 2216 (0.93 and 0.90); the matrix 858 and
  848 against 625 and 590, the input pass 148 and 164 against 12 and 10, the encoder 699 and
  679 against 829 and 814. With the build before the half tile's kernels (`lsa-bench-p6`,
  `ssm/t480-*.csv`) the same segment was 2680 and 2955, the encoder 1160 and 1207.
- What a unit of state costs at 480 frames (the model's, the A55): a gain term for a tile 53
  cycles and 30 instructions (12,992 of them a cycle with an object playing: 8 tiles, the
  eighth half full); a forward transform of 1024 points 24 thousand cycles and 14.1 thousand
  instructions (26 a cycle); a filter pair 5 thousand cycles (52 a cycle); a live object for
  a tile 2.8 thousand cycles, one that moves 5.0 thousand more.
- What is left at 10 ms is arithmetic and the block's shape: 8 tiles of gains and state for
  7.5 tiles of samples, and 1024 points transformed per 480 frames. A transform of another
  size, or the tile phase carried from call to call, gives other bits.

**The seventh round of checks, on the core with the half tile's kernels** (2026-12-15, 01:34
to 02:10): the Linux gate and the bit-identity check (`verify4.log`: both plugin kernels
identical to v3.0.7, the exports the same, core's tests with `out-rows-12`, in debug and in
release, the plugin's tests in debug and in release, the control tests, `check_plugin` for
both kernels and the PipeWire session tests for both: every step exit 0, "GATE DONE", "VERIFY
DONE"); core's tests on the host 215 passed in release, on the phone 103 passed
(`core-tests-s10`: `fft:: engine:: objects:: rotation:: kernel:: fused:: render:: block::`);
the port's tests on the host and on the phone (`-s10`): lib 24, lockfile 1 (host), no_alloc 1,
objects 3 (left 12.0 dB, then right 11.8 dB at 480 and 960 frames), render 11, switch 3 and 1
ignored, warm_up 1; the bench's hash at 384 frames a cycle (the FAST and RAW thread's mix
since patch 0004) `b018949eeaa6a68d` for the baseline and for the build as it is, every cycle
played as objects. Not run again: the fork's C ABI tests (the fork's code and the core's x86-64
paths are as they were in the sixth round).

**The beds at 10 ms** (2026-12-15, `readme10.sh`, `readme10.log`; `lsa-bench-o7`, the A55, the
governor as it is, 20000 cycles; median and p99 of the LSA calls in microseconds per 10 ms
cycle; the README has them as shares of the cycle):

| scenario | 48 kHz, 480 frames | 192 kHz, 1920 frames |
|---|---|---|
| a stereo track alone, plain | 2.2 / 2.2 | 7.4 / 8.0 |
| a mono track alone, plain | 1.9 / 2.0 | 5.9 / 6.0 |
| plain 5.1 and stereo | 17.4 / 18.8 | 61.6 / 94.4 |
| the speaker, 7.1.4 | 153 / 201 | 816 / 946 |
| headphones 7.1.4, head not tracked | 160 / 208 | 495 / 576 |
| headphones 7.1.4, head turned and at rest | 176 / 232 | 978 / 1175 |
| headphones 7.1.4, head moving | 544 / 629 (mean 530) | 2515 / 2811 (mean 2441) |
| headphones, 26 positions and order 7, head not tracked | 1710 / 2148 | 6531 / 6683 |
| headphones, 26 positions and order 7, head moving | 3152 / 3684 (mean 2994) | 12674 / 13374 (mean 12533) |

The speaker's 7.1.4 at 384 frames a cycle: 150 / 199.

## Next steps

"Start here" has the next session's five items; "The pending work" (in the section for the
brief of 2026-12-13) is the whole list. What follows is the earlier sessions' wording of
the same C1 items, kept for its detail.

- Optimisation first: "The fourth session" and the section for the brief of 2026-12-13 have the figures, where the
  cycles go, the candidates in order and the working loop. Besides those: nobody has listened
  to any of it yet (the headphones' renderer is new), and a tracked head has not run in
  AudioFlinger.
- C1 `ENABLE_LSA_MIXER`, what is left (the plan's C1 has the details and line references):
  - the compile check of what exists, when the user asks, and what it shows fixed;
  - **the mixer's limits**: `FCC_LIMIT` to 26 in system/media, the policy's mixer cap pinned
    at 12, AudioMixer's 64-channel cap with volume and resample paths by runtime count,
    `create()` with the final mixer mask and an Ambisonics path, the resampler's cases;
  - **session chains**: an eligible session's chain at the session's layout, its output a
    session slot (`Effects.cpp`'s masks on LSA threads); until then a track with a session
    effect is mixed and played as stock;
  - **fast tracks**: a spatialized stereo track must leave the fast path once the stereo
    toggle exists (C3); today a fast track is never LSA's;
  - **AudioFlinger**: `lsa.*` keys in `getParameters`; the RT priority boost for threads LSA
    is active on (outputs flagged SPATIALIZER keep theirs); the Bluetooth latency mode
    handling from `SpatializerThread::setHalLatencyMode_l` into `MixerThread`;
  - **the pose controller's sensor events** without vectors;
  - the Settings entry, the LSA app (after the Linux `control/` split), product properties,
    `scripts/tests/lsa-mixer/`, the `addons.conf` block's final text and the switch to 1.
- C2 all routes, C3 stereo toggle, C4 mixer RT hardening.
  - Then the plan's V-C in audioserver: bind-mounted audioserver, `dumpsys`, the uprobe audit,
    timing with AudioMixer's work included.
- What the patches must hand the engine (it was built for it): the same frame count every mix
  cycle (`lsa_thread_create`'s `frames`: the filters' block is the cycle), each track at its
  own channel mask in its slot, head poses through `lsa_set_head_pose`.
- ROM compile checks run only when the user asks; the user signs and flashes.
- Phase D after C1.

## How to run things

- Host tests (here):
  - `pixi run cargo test --offline -p lsa-af --lib --test no_alloc --test lockfile`;
  - `pixi run cargo test --offline --release -p lsa-af --test render -- --test-threads=1`;
  - `pixi run cargo test --offline --release -p lsa-af --test warm_up`.
- Phone (a Pixel 7 Pro on adb; `/data/local/tmp/lsa`): the commands are in `README.md`, "On a
  phone, over adb". On the phone now: the test executables (`lsa_af`, `no_alloc`, `render`,
  `warm_up`), `lsa-bench`, `core-tests`, `default.sofa` (MIT KEMAR), `bench-data/`: the builds
  of the committed tree (18 engine tests and 83 core tests passed there); and of the engine
  as it was on 2026-12-13, morning: `lsa_af-new`, `render-new`, `no_alloc-new`,
  `warm_up-new` (21 engine tests pass), `core-tests-new` (89 core tests pass with
  `fft:: engine:: objects:: rotation:: kernel:: fused:: render::`), `lsa-bench-final`, and
  `cache/` beside `default.sofa`: the set's tables for 48 and 192 kHz as an image would ship
  them, keyed for `/data/local/tmp/lsa/default.sofa`
  (`pixi run cargo run --release -p lsa-tables -- --sofa third_party/libmysofa-1.3.5/share/MIT_KEMAR_normal_pinna.sofa --as /data/local/tmp/lsa/default.sofa --rate 48000 --rate 192000 --out <dir>`,
  then push `<dir>/*` to `/data/local/tmp/lsa/cache/`; again after any edit of `core/src`).
- The core's own tests on the phone (the only check of its aarch64 code against reference
  arithmetic): in the Linux repository's `core/`,
  `cargo test --release --no-run --lib --features out-rows-12 --target aarch64-linux-android`
  with the phone flags below, push the executable, run it with
  `fft:: engine:: objects:: rotation:: kernel:: fused:: render::`.
- Phone flags:
  `CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS="-C target-cpu=cortex-a55 -C link-arg=-L<libmysofa build>/src -C link-arg=-lmysofa -C link-arg=-lz -C link-arg=-lm"`
  (the variable replaces `.cargo/config.toml`'s flags). The staticlib for the ROM needs only
  `-C target-cpu=cortex-a55` (Soong links libmysofa).
- Bench on the phone: `taskset <mask> ./lsa-bench --rate 192000 --sofa $PWD/default.sofa
  --data $PWD/bench-data <scenario>`; masks 1 an A55, 10 an A78, 40 an X1. After a change to
  the core's sources the first run rebuilds the HRTF tables (the cache key hashes them): run
  once unpinned first.
- Profiling on the phone: `taskset 1 simpleperf record -e cpu-clock -f 4000 ./lsa-bench ...`,
  then `simpleperf report --sort symbol` (`symbol,vaddr_in_file` for addresses);
  `simpleperf stat -e cpu-cycles,instructions,L1-dcache-load-misses,raw-stall-backend`.
- After any change to `core/`: the Linux gate (`CLAUDE.md`, "Applying a change", step 2) and
  the bit-identity check against v3.0.7 (scratch `verify.sh` below; about 30 minutes; do not
  edit `core/` while it runs).
- **OpenJOC's objects on the phone, without a flash** (Graphene_Custom): stage with
  `pixi run build --only integrate_rom ENABLE_LSA_MIXER=1 ENABLE_MIXER_RT_NOALLOC=1
  ENABLE_SPATIALIZER_ALL_ROUTES=1 ENABLE_STEREO_SPATIALIZATION_TOGGLE=1 ENABLE_OPENJOC_SCENE=1
  SYNC=0`, compile `m libcodec2_soft_openjocdec libsfplugin_ccodec audioflinger-aidl-cpp
  libaudioclient libaudioflinger libaudioprocessing libaudioflinger_fastpath
  libaudiopolicyservice libaudiopolicymanagerdefault audioserver lsa_default.sofa
  lsa_default_tables com.android.media.swcodec` (the last builds the component's APEX variant:
  `m libcodec2_soft_openjocdec` alone builds the platform's), then
  `scripts/tests/openjoc-scene/run.sh new` (its header has the plays, `MEASURE=1`, `stock`,
  `KEEP=1`, `restore`). It mounts audioserver, the audio libraries, `libaudioclient.so`,
  `audioflinger-aidl-cpp.so`, `libsfplugin_ccodec.so` and the component, plays clips with its
  own player and puts the phone's own back. The sample clips are in the phone's
  `/sdcard/Download` (`atmos.mp4`, "Atmos Quick Check by Nick Matzke.mp4": a path with spaces
  goes through a link in `/data/local/tmp/openjoc-scene`).
- **The object render by state** (`docs/design.md` has the method): `lsa-bench --frames 960
  obj-spk` (or `obj-hp`, with `--still` / `--turned`) prints the output's hash and each
  segment's time and counters; built with `--features probe` and run with `--trace FILE` it
  writes a row a cycle (each stage's cycles and instructions, the state's counts; `--events
  A,B` for two other PMU events, of which this phone has room for one), and
  `python3 bench/ssm.py FILE [--against OTHER]` fits and prints the model. `LSA_PROBE_ROWS=1`
  in a measuring build renders the scene as rows (the path before). `lsa-bench matrix` times
  the gain kernels alone. On the phone run them as root under `taskset 1` (an A55) or
  `taskset 10` (an A78): the counters are per core type. The scratchpad's `pbuild.sh <name>
  [--features probe]` builds and pushes `lsa-bench-<name>`; `ab.sh`, `ab2.sh`, `final.sh`,
  `hashes.sh` are the phone-side runs of this session (they set the little cores' governor to
  `performance` and put it back). **`ab.sh`, `ab2.sh`, `final.sh` and `cold.sh` run 960-frame
  cycles (20 ms): the records before 2026-12-15. For LSA's cycle use `ten.sh <bench>...`
  (480 frames: warm on an A55 and an A78, and with cold caches) and `ab480.sh <probe bench>`
  (the trace by stage, scene as rows and tile-major).**
- The fork's checks (in `/mnt/User_data/OpenJOC`): `bash tools/joc-bench/fulltest.sh <name>`,
  `bash tools/joc-bench/pc-hashes.sh <name> port-0.21.0`, and the C ABI's tests in its four
  builds, through this repository's toolchain:
  `pixi run bash -c 'cd /mnt/User_data/OpenJOC && cargo test --offline --release -p openjoc-capi [--no-default-features] [--features scene]'`
  (the ROM's build is the one without default features).

## Scratch material (may be gone: the scratchpad is session-specific and can be cleared)

`/mnt/User_data/.claude-tmp/claude-1000/s/574949569769/scratchpad/` (the fifth session,
2026-12-14):
- `rompatch/author.py` (a ROM patch without touching the tree: `author.py <repo> <base>
  <edits.py> --check` reads only; `--commit <message file> --out <patch directory> [--start
  N] [--parent <rev>]` writes blobs, a tree and a commit on no branch and exports it), with a
  module of exact replacements per patch: `rompatch/mixer-rt-noalloc/av.py`,
  `spatializer-all-routes/{av,base}.py`, `stereo-spatialization-toggle/{av,base,settings}.py`,
  `lsa-mixer/hinge_fold.py`, each with its message; `rompatch/openjoc-objects/` (the three
  patches of `openjoc-scene` as they are: `comp.py` the component, `cc.py` CCodec, `fw.py`
  the audio client and AudioFlinger with `ObjectAudio.h` and `ObjectAudio.cpp` beside it, and
  their messages; `openjoc-scene/av.py` is the 7.1.4 patch that was replaced);
- `ptest.sh <name>` (the port's test executables for the phone, with `switch-<name>`),
  `m.sh <modules>` (`m` in the tree with `GOMEMLIMIT`), `verify.sh`, `verify.log`, `gate/`,
  `bitid/` (the Linux gate and the bit-identity check on the core's cargo features);
- `integrate-5.log`, `m-6.log` (the compile the out-of-memory killer ended, then the one that
  failed on Soong's recovered databases), `m-7.log` (the eleventh build, with a full analysis),
  `cold.sh`, `cold.log`;
- the 10 ms cycle (2026-12-15): `ten.sh`, `ten.log` (baseline and the build tuned at 960),
  `ten2.log` (those and the build with the half tile's kernels), `ab480.sh`,
  `ssm/t480-*.csv` and `ssm/t480b-*.csv`, `readme10.sh`, `readme10.log` (the README's
  scenarios at 480 and 1920 frames), `rompatch/lsa-mixer/ten_ms.py` and `0004.msg`,
  `integrate-6.log`, `m-8.log`, `phone/run-12.log`, `phone/run-12b.log`,
  `phone/openjoc-scene-test.NMEwpC` and `.kTAbtR`, `verify4.log`; on the phone
  `lsa-bench-o0` (the baseline of the audit), `lsa-bench-o8` (as it is now; `o7` in the logs
  is the same core with the report still per 20 ms, `o6` the build tuned at 960 frames),
  `lsa-bench-p7` (the measuring build), `core-tests-s10` and the port's tests `*-s10`;
- `integrate-1.log`, `m-1.log` (the ninth build), `integrate-2.log`, `m-2.log` (the second
  staging, with the 7.1.4 patch); `integrate-3.log`, `m-3.log`, `m-4.log` (the tenth build:
  the object patches, then the codec APEX), `integrate-4.log`, `m-5.log` (the same staged and
  compiled again from the patch files); `joc-fulltest.log` (the fork's suite);
- `pbuild.sh`, `ab.sh`, `ab2.sh`, `final.sh`, `hashes.sh` (the bench on the phone), `final.log`,
  `ab2.log`, `ab2b.log`, `ssm/*.csv` (the traces: `obj-spk-a55-base.csv` the baseline's,
  `ab3-{rows,new}-*.csv`, `ab-p{5,6}-*.csv`, `e-0x*.csv` / `e5-0x*.csv` one PMU event each,
  before and after; `x86-*.csv` the host's), `verify3.log` (the Linux gate on the changed core);
- `phone/openjoc-scene-test.<run>/{new,stock}.txt` (the object path's runs: "The metrics
  record"), `prof-obj/prof.sh` (the phone side of the mixer threads' profile while a clip
  plays as objects; its report is on the phone, `/data/local/tmp/openjoc-scene/prof`);
- `phone/run-speaker-10.log` (the run that crashed), `phone/run-speaker-11.log` and
  `phone/lsa-mixer-test.QumNzE/new.txt` (the run `QumNzE`: the raw file);
- `prof9/prof9.sh` (the phone side of the profile), `prof9/alloc.py` (the allocator's part
  of each thread from a sample dump), `prof9/samples-{lsa,stock}-*.txt`, `stat1-*`,
  `stat2-*`, `policy-new.txt`, `af-new.txt` (the build's dumps while it ran).
- The phone: `/data/local/tmp/lsa-prof-s9` (the four recordings and their sample dumps, 58
  MB), `/data/local/tmp/lsa/*-s5`, `*-s6` and `*-s8` (the port's and the core's test
  executables of this session, `-s8` the last; the tables for them in `cache/`),
  `/data/local/tmp/openjoc-scene` (the object test's pushed files and its last dumps).

`/mnt/User_data/.claude-tmp/claude-1000/s/115003603732/scratchpad/` (the fourth session,
2026-12-13 night to 2026-12-14):
- `pbuild.sh <name>` (builds `lsa-bench` for the phone into `t-phone`, pushes it as
  `lsa-bench-<name>`), `ptest.sh <name>` (the port's test executables: `lsa_af-<name>`,
  `render-<name>`, `no_alloc-<name>`, `warm_up-<name>`), `pcore.sh <name>` (the core's own
  tests with `out-rows-12`: `core-tests-<name>`), `ptables.sh` (the default set's tables at
  48 kHz for the core as it is, pushed to the phone's `cache/`: after any edit of
  `core/src`); all link the libmysofa of the `000298733220` scratchpad;
- `rows.sh <bench executable>` (pushed to the phone as `/data/local/tmp/lsa/rows.sh`: the
  record's 48 kHz rows, warm with the default cycles and cold with `--cold 8192 --cycles
  4000`, median and mean);
- `verify.sh` (the bit-identity check, the exports, core's tests with `out-rows-12` and the
  Linux gate, with the `000298733220` scratchpad's driver and baseline; logs `verify.log`,
  `lsa-verify/`, `bitid/`, `gate/`).

`/mnt/User_data/.claude-tmp/claude-1000/s/089332335587/scratchpad/` (the third efficiency
session, 2026-12-13):
- `pbuild.sh <name>` (builds `lsa-bench` for the phone into `t-phone` and pushes it as
  `lsa-bench-<name>`; it links the libmysofa of the `000298733220` scratchpad);
- `tables-out/` (the tables of the sources as they are now, 48 and 192 kHz, as pushed to the
  phone's `cache/`);
- `verify.sh` (the bit-identity check, the exports, core's tests with `out-rows-12` and the
  Linux gate, with the `000298733220` scratchpad's driver and baseline; logs `lsa-verify/`,
  `bitid/`, `gate/`);
- `probe/` (a scratch program on lsa-core: the filters' mirror symmetry and tail energies);
- `libspatialaudio-src/` (a shallow clone of videolan/libspatialaudio at `d149ed97`: read by
  the clean-room reader only; whoever writes code for this project does not open it).

`/mnt/User_data/.claude-tmp/claude-1000/s/481465274126/scratchpad/` (the session that began
phase C):
- `m.sh <module>...` (the module build of the compile check: run it as
  `systemd-run --user --scope --quiet --collect --unit=graphene-build-$$ -- pixi run bash m.sh ...`
  from Graphene_Custom), `m-2.txt` (its log);
- `afpatch/`: `LsaMixer.{h,cpp}` as patch 0001 carries them, `apply_af.py` (patch 0001's edits
  to `Threads.{h,cpp}`, `AudioFlinger.cpp`, `Android.bp` as exact replacements: `--check`,
  `--out DIR`), `apply_policy.py <frameworks/av> <base commit>` (patch 0003's, against the
  files of patch 0002's commit), `make_patch.sh` (staged files to a commit and a patch, the
  tree untouched; an optional parent commit for a series), the commit messages;
- `stage_test.sh` (runs `build.sh`'s own `stage_lsa` against the stand-in tree `fakerom/`),
  `addons_test.sh` (runs its addon loading and patch-set listing);
- `lsa-stage/`: a cargo target directory with `liblsa_af.a` for the phone;
- from the efficiency work: `verify.sh` (the efficiency session's, with this scratchpad's
  paths: logs `verify.log`, `gate/`, `bitid/`; `verify-1/` is the run for the host hints),
  `t-direct/` (the cargo target directory of the bench's phone builds: build with the line in
  "How to run things", push as `lsa-bench-final`), `phone/` (the phone test's outputs:
  `lsa-mixer-test.77RiQr` the first measurement, `lsa-mixer-test.xBZs3G` the second), the
  one-off edit scripts (`core_hints.py`, `padded_fft.py`, `replaceable.py`, `listener.py`,
  `pan_edit.py`, `hp_master.py`: exact replacements, each already applied).

`/mnt/User_data/.claude-tmp/claude-1000/s/746941012929/scratchpad/` (the efficiency session):
- `verify.sh`: both plugin kernels built, bit-identity against the baseline below, core's
  tests with `out-rows-12`, then the Linux gate (logs: `verify.log`, `gate/`, `bitid/`);
- `pbuild.sh <name> <rustflags>` (builds `lsa-bench` for the phone into `t-<name>` and pushes
  it as `lsa-bench-<name>`), `prun.sh`;
- `kbench/`: scratch kernels and calibrations for the A55 (`calib2`, `calib3`: what each
  instruction and the mixing step cost; `k2`-`k5`: the mixing, partition-sum and transform
  prototypes; `steps.rs` with `k6`: the hand-ordered mixing steps that were not kept).

`/mnt/User_data/.claude-tmp/claude-1000/s/000298733220/scratchpad/` (the session before):
- `split/`: the bit-identity driver (`bitid.py`, `run_bitid.sh`, `compare.py`), `gate.sh` (the
  Linux gate; `S=<build dir>` picks the `.so` files);
- `lsa-baseline/{native,intr}/release/libmaster_ambisonics.so`: the pre-split v3.0.7 baseline
  (sha256 71b4ff09…, 3cdfc21e…), and `bitid/base-*` (its hashes). If they are gone, a new
  baseline means building the Linux repository's v3.0.7 outside its working tree: ask the
  user first (a checkout counts as a copy);
- `mysofa-android/src/libmysofa.a` (the phone build of libmysofa: rebuild with the cmake lines
  in `README.md`).

## Gotchas met

- **`m` in the ROM tree runs alone** (2026-12-15, 00:06): started while cargo test builds of
  the port and the fork ran, Soong's analysis (19 GB resident) was killed by the kernel's
  out-of-memory killer, which the user's desktop had invoked; the user: "killed by oom". The
  killed analysis left Soong's incremental databases (`out/soong/*.db`, 36 GB) half written:
  the next `m` recovered them ("successfully recovered database") and then failed in ninja
  with "missing and no known rule to make it" for the default set's tables under their new
  key. `SOONG_INCREMENTAL_ANALYSIS=false` for that `m` (a full analysis, 3 min 32 s, 20 GB
  free throughout) built everything. The databases are as the recovery left them: the next
  incremental analysis may trip on them again; a build with the variable set, or without
  those five directories, does not use them.
- **The default set's tables' file names change with the core** (their key hashes it): after
  any change of the core the tree's `m` needs `lsa_default_tables` analysed again.
- **One counter beside cycles and instructions is free on the phone's cores** (its kernel
  holds the others): a group of four events does not count there, and four single events take
  turns. The bench opens an event a descriptor, checks over 50 ms that none loses time, drops
  the last until that holds, and marks every cycle in which one did; per-stage cache and TLB
  figures are a run an event.
- **A kernel that reads four samples of every input in turn needs the inputs in one stretch of
  memory**: over rows a page or more apart it touches every row's page for every four
  samples. The blocked gain kernel was no faster than the plain one in the engine until the
  scene lay tile-major (alone, on warm pages, it was 1.4 times faster even over rows).
- **A turn that is the identity is still a turn**: the port gives its object engine a
  `rotation::Turn` on every device; "no turn" has to be asked as `Turn::is_identity`, not as
  `Option::is_none` (the first tile-major build took the old path whenever an object moved).

- **`m libcodec2_soft_openjocdec` does not build the component media.swcodec loads**: it
  builds the platform's variant; the codec APEX's (`..._apex31`, the file under
  `out/target/product/cheetah/apex/com.android.media.swcodec/lib64`) is built by
  `m com.android.media.swcodec` (27 s after the rest). The object test refuses a component
  older than its source.
- **libaudioclient, libsfplugin_ccodec and audioserver are built with integer-overflow
  traps**, and the first two with control-flow checks across libraries: arithmetic on a
  track's frame counters that is meant to wrap needs `__attribute__((no_sanitize("integer")))`
  (`ObjectAudio.cpp`, `LsaMixer::feedObjects`), and a function called through a pointer from
  another library has to have exactly the pointer's type (`android_objectaudio_register`
  takes its footer as `const void*` for that).
- **The fork's default features include a final linked gain** on the speaker renders (32
  samples held back, a limiter's gain); the ROM builds the library without default features.
  A test that compares a layout with a speaker render has to say which build it is for (the
  scene layout's tests are built only without that gain; the object layout's comparison has
  both cases).
- **A clip's Matroska track is not always what the JOC decoder takes from a test player**:
  `HDR10Plus_PB_EAC3JOC.mkv` gives no output buffer through MediaExtractor and
  `c2.android.eac3joc.decoder` on the phone's own component either.

- **A bind-mount test has to mount every library that was compiled against a header a patch
  changed** (2026-12-14: `mixer-rt-noalloc` changes `AudioMixerBase`'s members; with the
  tree's `libaudioprocessing.so` and the phone's `libaudioflinger_fastpath.so` audioserver
  aborted at every start, in the FastMixer, for ten minutes until `run.sh restore`).
  `run.sh` now compares every library the phone's audioserver has loaded with the tree's
  and refuses to start on a difference it does not mount; `suite.sh` stops at the first
  crash and puts the phone's own back. A patch that changes a class's members in a header:
  look for every binary with the class's name in it (`grep -l` over the phone's library
  directories) and add what is found to `FILES` in both scripts.
- **A Bluetooth headset that connects during a run moves the tracks to its thread**: look at
  the thread names in the result (`AudioOut_15` and `AudioOut_D` are the speaker's,
  `AudioOut_5D` the headset's) before reading a figure as the speaker's.

- **A figure over the whole band hides the low end.** The speaker's cut measured -53 dB of a
  path's energy and had lowered that path's 63 Hz octave by 1.0 dB. Measure a change to a
  filter octave by octave, and keep the filter's sum when a tail is cut.
- **The port's tests on the phone need `LSA_TEST_SOFA=$PWD/default.sofa`** (and the tables in
  `cache/` for the sources they were built from: `ptables.sh` after any edit of the core).
  Without the variable the headphone tests render a stand-in and four of them fail; `warm_up`
  builds tables for minutes.
- **A test that compares two instances bit for bit must ask for the serial its configuration
  has** (`begin(1.0)` with `serial=1`): asked for another, the worker makes the set again and
  again, and each new set of the same design crossfades in, a last bit's difference at a
  moment that depends on the machine. It showed only on the phone, and only when the test
  ran alone.
- **`MEASURE=1` counts the audio HAL's process since 2026-12-14**, and with it one `HwBinder`
  thread of the HAL runs flat out through the first two tracks after a restart (stock and
  LSA alike; it is left out of the sums). It did not in runs without `MEASURE=1`.
- **Passes of radix 3 cost what their fewer points save** on the A55: 864 points were no
  faster than 1024.

- The Cortex-A55's first-level data cache is 32 KB. A step that needs more than that live at
  once pays for it: a block that kept the outputs' sums (16 KB), the transform's buffers and
  tables (14 KB), two scratch spectra and a window live together was no faster than one that
  reads every spectrum twice from the second level. Count the bytes a step touches before
  fusing two steps.
- Kernels with more streams were not faster there: 10 and 12 streams at 8 bins a step
  against 6 and 8 at 16 bins. What a pass costs is its loads; the stores' lines for ownership
  and sequential streams are handled by the core itself (`dc zva` and software prefetch both
  measured as nothing or worse).
- A loop whose trip count or mode is a run-time value inside it costs: `for j in new..4`
  with `new` in a register made `spread` 1.6 times slower than the same loop compiled per
  `new`. What is constant for a call goes into a compile-time parameter of the loop, and the
  call picks the loop.
- Two runs of one bench executable differ by 2 to 3 % (the same build: 195.4 and 199.7 us,
  550 and 536). Compare two forms of a kernel in one executable with a switch, back to back.
- The session's permission check refuses `git checkout -- <file>` in the user's repositories
  (it discards uncommitted work). An experiment is taken out by editing it out.
- A kernel's NEON path is only run on the phone: its unit test has to be in the test
  executable pushed there (`lsa_af-<name>`), not only pass on the host (where the plain loop
  runs).

- zsh: `path` is tied to `PATH` (a loop variable named `path` empties the command search), and
  `$var` is not split into words (`set -- $cfg` gives one argument): loops over pairs go
  through `bash -c`.
- Edition 2024: `gen` is a reserved keyword.
- Don't edit `core/` while a Linux gate runs: the plugin and core steps compile it, and
  `control/` compiles four core files directly. Measure everything on the phone first and run
  the gate last: on 2026-12-13 three runs were stopped half-way because a measurement led to
  one more change in `core/`.
- A bench run pinned with `taskset` holds its core at the top clock (2.1 GHz on the A55);
  `scaling_cur_freq` read after the run shows what the governor fell back to. Read it while
  the bench runs, or count cycles (`simpleperf stat -e cpu-cycles`).
- The bench's cycles run back to back with warm caches; in AudioFlinger a cycle runs every 20
  ms with cold ones. Small paths cost several times more there (a mono track through the plain
  engine: 11 thousand cycles in the bench, 108 thousand over stock on the phone).
- A module build (`m ... lsa_default_tables`) installs the new tables beside an earlier build's
  in `out/target/product/cheetah/system/etc/lsa/cache` (their names hold the renderer's build
  hash); a full build removes what no module installs any more (`cleanOldInstalledFiles`).
  The engine takes every table it finds beside the default SOFA file, so stale ones would cost
  6 MB each on the image and in `/data`.
- lsa-core's build hash covers every file of `core/src`: any edit there, a test included,
  makes the tables on the phone (the bench's `cache/` beside `default.sofa`, the test's) a
  miss. Write them again with `lsa-tables` and push them, or the first run builds them.
- The lsa-af tests share one process-wide context per test binary. `render.rs` serializes its
  tests; the other tests have their own binaries.
- `vec![0.0; n]` comes from calloc's untouched zero pages. Prefault (write non-zero) anything a
  real-time loop or a fault count touches.
- A fresh lsa-core instance may crossfade into its first design during its first 20 ms. Parity
  references are run on silence, then `restart()`, before comparing.
- The parity tests in `tests/render.rs` compare lsa-af with lsa-core on the same CPU: they do
  not check an aarch64 kernel against the portable code. The core's own tests on the phone do.
- The A55: it runs in order, loads 8 bytes a cycle at any vector width, and a missed
  first-level line costs about 23 cycles. Its clock follows the load: a benchmark shorter than
  about 0.3 s runs at a low clock (warm up first, read `scaling_cur_freq`). What an
  instruction pattern costs in isolation does not predict a kernel: measure the kernel.
- The bench is an ordinary-priority process: when the phone is busy (`uptime`'s load above 2,
  swap full in `top`), p99 and the largest cycle are several times the median on the A55 and
  A78. Measure with the phone idle, and read the median and the mean.
- An inline-assembly step called through a function pointer sends its vector inputs through
  the stack on every call: inline it into its loop.
- The bench's moving-head scenarios depend on how many cycles it runs (the head's path is a
  function of the cycle's number): `hp-all` at 48 kHz in 960-frame cycles has a median of
  16.1 % over the default 20000 cycles and 25.6 % over 6000, the same executable. Rows that
  go beside the README's are measured with the default count.
- A comment-only edit in `core/src` changes lsa-core's build hash like any other: a bench
  built before it and tables written after it do not match (the bench then builds its own at
  every start: "designs ready after 19 s"). Build the bench and write the tables from the same
  sources.
- A scratch copy of a source file is a copy (the user's rule; the session's permission check
  refused one of `engine.rs`): edit in place, and undo by editing back.
- A text splice anchored on a line's indentation can match an earlier, more indented line:
  anchor on whole lines (`"\n        x;\n"`).
