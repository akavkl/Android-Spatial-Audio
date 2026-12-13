# Hand-off: LSA as Android's mixer (state at 2026-12-13, evening: phase C begun, optimisation under way)

Phase C (the GrapheneOS addons) has begun: the build side and the first four patches of
`ENABLE_LSA_MIXER` exist, compile in the ROM tree and run on the phone from a bind-mounted
audioserver ("Phase C so far"). Measured against stock in AudioFlinger, the first version was
far too expensive (the user: "This won't do at all"). Two days of work on that followed
("Efficiency work": the record of what was changed, in order), and a third session on
2026-12-13 ("Since the tables below": three engine changes, measured in the bench on the phone,
not yet in AudioFlinger). The next session continues it: "Start here" is written for that, and
it comes before the rest of C1.

## Start here: the optimisation work (what the next session continues)

The user's brief for the next session (2026-12-13): "write hand-off for new session to continue
from here, focusing on more optimisation of the process and a more optimised path." What it
continues: LSA inside AudioFlinger was measured against the stock mixer and found far too
expensive ("efficiency is horrendous ... This won't do at all", "Spatialzed ones are just
unusable"); two days of work brought it to the figures below. They are not good enough yet.

### How the user wants it done and reported

- "The goal is data oriented design so that it works efficiently. So according to this make
  the best choice." Implementation choices that differ only in cost are made by measuring, not
  by asking. What changes behaviour, adds a program, builds the ROM or runs on the phone is
  asked.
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

### Where it stands (the phone, inside AudioFlinger, the build in the ROM tree now)

A Bluetooth headset (no head sensor: head tracking off on both sides), both sides mixing 480
frames (10 ms) a cycle, back to back; stock is its one spatializer thread, LSA its mixer thread
plus its FastMixer (which writes to the headset):

| track | what both did | stock | LSA (mixer + FastMixer) | |
|---|---|---|---|---|
| mono 48 kHz | played it | 865 | 913 (483 + 431) | 1.06x |
| stereo 48 kHz | played it | 951 | 1048 (560 + 488) | 1.10x |
| stereo 44.1 kHz | resampled, played it | 1135 | 1213 (783 + 430) | 1.07x |
| 5.1 48 kHz | spatialized | 1344 | 1682 (1253 + 430) | 1.25x |
| 5.1 44.1 kHz | resampled, spatialized | 1884 | 2344 (1908 + 436) | 1.24x |
| 7.1.4 48 kHz | spatialized | 1354 | 2429 (1976 + 453) | 1.79x |

The phone's speaker, 960 frames (20 ms) a cycle, the mixer thread on each side (the build
before the last one: the engine was the same but for the mono loop; the 5.1 and 7.1.4 rows are
the primary output, where both sides also have a FastMixer, about 1.4 ms of CPU per 20 ms on
each, not in the figures):

| track | stock: what it does | stock | LSA: what it does | LSA | |
|---|---|---|---|---|---|
| mono 48 kHz | plays it | 331 | plays it | 407 | 1.23x |
| stereo 48 kHz | plays it | 374 | plays it | 432 | 1.16x |
| stereo 44.1 kHz | resamples, plays it | 642 | resamples, plays it | 697 | 1.09x |
| 5.1 48 kHz | folds to stereo | 274 | spatializes | 681 | 2.48x |
| 5.1 44.1 kHz | resamples, folds | 559 | resamples, spatializes | 1192 | 2.13x |
| 7.1.4 48 kHz | folds to stereo | 326 | spatializes | 1073 | 3.29x |

**Since the tables above (2026-12-13, the third session): three changes in the renderer, in the
bench on the phone only.** The ROM tree's audioserver has been built with them (the fourth
build, "What is where"), but it has not run on the phone yet: the phone test is the next step
("Questions waiting for the user", 2). The bench, one Cortex-A55 held at 2.1 GHz, a 7.1.4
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

**Now** (the bench's profile, headphones, head not tracked, 480 frames, of the LSA calls):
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
  itself). The user chose it ("use 10 ms with fast mixer"): it is not to be removed without
  asking, but nobody has looked at what it spends its cycles on.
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
filters besides; 6 for the headphones' bed. Open: everything else, and first of all measuring
what was done in AudioFlinger (the ROM build and the phone test: the user's word).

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
7. **Memory**: every thread's buses (35 + 64 rows, twice, whatever plays), the HRTF set and
   the bank loaded at every start whatever the device, each engine's 35 output rows, two
   copies of the filter set per tracked design.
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
   and `--children` for callers).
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
   metrics record". `stock new` (both in one invocation, 3 min 40 s) only for an output stock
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

What would shorten the loop (not built):

- the sum above, and audioserver's other threads in cycles (`simpleperf stat --per-thread`
  over all of them), in `measure.py` itself, so the table the user wants comes out of the run;
- a bench mode that empties the caches between cycles, so a small path's cost on the phone
  shows without a ROM build (today only the phone run shows it);
- one script for the bench's build, push and tables;
- a head that turns in the phone test (a pose written through the Spatializer, or LSA's
  control block, at a fixed rate), so the tracked path is measured without a sensor.

### What is where (the two repositories committed on 2026-12-13, not pushed)

- Committed on 2026-12-13 (the user: "commit latest"): the Linux repository (`0ba014d`: its
  `core/`, `docs/superpowers/`, `docs/clean-room-libspatialaudio.md` and `CLAUDE.md`) and this
  repository (the commit that carries this file). Neither is pushed ("Repositories and git").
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
  `system/etc/lsa/cache` (beside two earlier builds' tables: "Gotchas met"). It has not run on
  the phone: the phone was no longer attached when the build finished. `addons.conf` says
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
| A: `lsa-core` in `/mnt/User_data/Linux-Spatial-Audio` | Done, verified, committed and pushed (`19e1be8`). What the efficiency work added since: committed on 2026-12-13 (`0ba014d`), not pushed. |
| B: `lsa-af` engine in this project | Built; tested on the host and on the phone. Committed, with the efficiency work (2026-12-13); not pushed. |
| Efficiency: one Cortex-A55 core at 192 kHz (the user, 2026-12-12) | Was done for the committed engine. With the headphones on per-position filters (2026-12-13) every scenario fits but one: 26 positions with a 7th-order Ambisonics track, head moving, at 192 kHz (126 % of an A55). |
| Efficiency against stock in AudioFlinger (the user, 2026-12-12: "This won't do at all") | Under way ("Efficiency work", "The metrics record"): built, tested on the host and on the phone; the engine of 2026-12-13, evening, measured in AudioFlinger on the Bluetooth headset, not on the speaker. Committed on 2026-12-13. |
| C: GrapheneOS addons in `/mnt/User_data/Graphene_Custom` | C1 begun ("Phase C so far"): build side done, 4 patches written, compiled in the tree and run on the phone without flashing (2026-12-12): plays, spatializes 5.1 and 7.1.4 on the speaker; measured against stock; not listened to. C2-C4 not started. |
| D: OpenJOC scene mode | Not started (after C1). |

Nothing here changes a phone's sound yet: the engine runs only as test executables and a bench
pushed over adb.

## Repositories and git

| | Linux Spatial Audio | This project |
|---|---|---|
| Path | `/mnt/User_data/Linux-Spatial-Audio` | `/mnt/User_data/Android_spatial_audio` |
| GitHub | `akavkl/Linux-Spatial-Audio` | `akavkl/Android-Spatial-Audio` (public) |
| Local `main` | `0ba014d` (2026-12-13: the efficiency work for the port) on `19e1be8` | `69283f5` (the licence), plus any commit that carries this file |
| On GitHub | `19e1be8` (pushed by the user): `0ba014d` is not pushed | `8744d10` (the README): the licence commit and later ones are not pushed |

- **One renderer.** `lsa-core` is a crate in the Linux repository's `core/`; the Linux plugin
  and this engine build it from there. Nothing of it is copied here. This project reaches it
  by path (`lsa-af/Cargo.toml`, `bench/Cargo.toml`, `pixi.toml`'s `LSA_REPO`).
- **Two commits for a change on both sides.** `lsa-af` uses the core's internal interfaces.
  Each commit here names, in its message, the core commit it was verified against
  (`19e1be879fc92a95161c805dd942bfcc145a4bec7134d93ec235f78b81adaf96` up to the licence
  commit; `0ba014d68623c361d17cd2e54680c0261c020c301c2cff693882650490112868` for the commit
  of 2026-12-13).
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

### The core (`lsa-core` 3.0.7, Linux repository, commit `19e1be8`; the efficiency work since, `0ba014d`: "Efficiency work")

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

Five. The first is from the second session, the others were put to the user at the end of the
third (2026-12-13), with the figures:

1. Whether plain tracks in the output's own layout should take the stock path, with stock's
   clipping instead of LSA's limiter for them ("Next steps"; asked on 2026-12-13 with the final
   measurement, not answered).
2. **The phone test of the third session's changes.** The ROM build is done ("What is
   where"); what is left is `MEASURE=1 bash scripts/tests/lsa-mixer/run.sh new` from
   Graphene_Custom with the phone attached and the Bluetooth headset connected (LSA alone,
   beside stock's record in "The metrics record"), then the same on the speaker. The phone was
   not attached when the build finished.
3. **The speaker's crosstalk filters 20 taps shorter** (577 instead of 597 at 48 kHz: the 1 ms
   after the HRTF's length cut to 0.58 ms, `ctc::taps`). The 20 taps hold -57 dB of the worst
   filter's energy (measured over the 18 filters of a 7.1.4 bed; the HRTF's own length is set
   where a tail is -40 dB). With 577 taps a 20 ms cycle runs on 1536 points instead of 2048:
   for the headphones that step took 400 us to 310. Not built, so the speaker's own figure is
   not known.
4. **The headphones' filters at 289 taps for 10 ms cycles** (they are 501: every direction's
   tail below -40 dB, `hrtf::TAIL_DB`). Beyond tap 289 the worst of a 7.1.4 bed's 22 filters
   holds -38.3 dB of its energy (-44.0 dB beyond 385, -35.7 dB beyond 257). With 289 taps a
   480-frame cycle runs on 768 points instead of 1024: a quarter of the transforms and
   products, which are three quarters of the cycle. Not built.
5. **The bed in a 3rd-order scene that turns with the head** (libspatialaudio's way:
   `docs/clean-room-libspatialaudio.md` in the Linux repository): 16 transforms and 16
   products per block whatever the head does, where the positions' own filters take 11 and 22
   at rest (11 folded) and three times the cycle while the head moves. It gives up what the
   user chose on 2026-12-12: a position's own HRIR (a 3rd-order scene keeps directions up to
   about 1.9 kHz). Not recommended, not built.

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

The user's brief: this file ("Start here"), then, during the work: "Check this project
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

## Next steps

- Optimisation first: "Start here" has the figures, where the cycles go, the candidates in
  order and the working loop. Besides those: nobody has listened to any of it yet (the
  headphones' renderer is new), and a tracked head has not run in AudioFlinger.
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

## Scratch material (may be gone: the scratchpad is session-specific and can be cleared)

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
