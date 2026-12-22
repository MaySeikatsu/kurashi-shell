# qs-rs and Quickshell, measured (W120.2)

Machine A (docs/BENCH.md: 12 cores, 31 GiB, GTX 1060), 2026-12-22, headless sway, gles2, the real `kurashid` (release), the same
`frontend/` on both hosts, one after the other in turns (`tools/bench.sh`). Quickshell 0.3.2, qs-rs 0.1.21 with patches 01–10.

**No quiet moment came that day: the load was 29–45 throughout** (other builds, a render), and the machine swapped. So no figure here
is a baseline in docs/BENCH.md's sense. Memory is given with what was swapped out added, which makes it hold under such a load;
times are given with their spread and mean little. To repeat: `nix develop -c frontends/qs-rs/tools/bench.sh <dir>`, which waits for a
load under 3 by itself.

## Both hosts
Median of three rounds, all three in brackets.

| | Quickshell | qs-rs |
|---|---|---|
| Memory after start, one output (Pss + swapped, MiB) | 162 (155, 178, 162) | **122** (122, 131, 122) |
| after a popup, closed again | 185 (178, 198, 185) | **145** (141, 152, 145) |
| two outputs | 208 (205, 222, 208) | **157** (154, 165, 157) |
| three outputs | 237 (234, 238, 237) | **170** (170, 180, 170) |
| GPU memory, MiB | 77 (77, 77, 61) | 66 (66, 66, 66) |
| the driver's mappings in the process, MiB (not in the rows above) | 44 | 19 |
| Commits in 30 s at rest, the clock's minute in them | 61–73 | 37 |
| Commits in 30 s at rest, without the minute | not caught | 0 |
| Wakeups per second (load!) | 183 (318, 183, 92) | 152 (152, 177, 109) |
| Popup, press to first commit, ms (load!) | 122 (122, 111, 138) | 72 (55, 116, 72) |
| From frame to frame while the island opens, ms, median (load!) | 17.1 (16.9, 17.1, 18.1) | 19.5 (18.4, 19.6, 19.5) |
| Start to first frame, ms (load!) | 7842 (8531, 5540, 7842) | 4601 (3180, 9536, 4601) |

What holds: **a shell at rest takes about 40 MiB less on qs-rs with one output and 67 MiB less with three** (in steady use
the two are level, below); the two hosts' ranges do not touch in any
of the memory rows. Another output costs it 12–13 MiB, Quickshell 23–29. Both rest at 0 commits but for the clock. In one of three
rounds qs-rs sent two commits each for three hidden windows; not explained.
What does not: every row marked "load!". An earlier look at the time to load the configuration (load 17) had them level: Quickshell
337–431 ms, qs-rs 419–460 ms.

## Memory over use
`tools/bench/soak.py`, 20 minutes each (`SOAK=20`), one after the other, load 20–50: about ten rounds a minute through panels,
workspaces, notices, wallpapers and materials without a pause. Pss + swapped, MiB.

| Minute | 0 | 2 | 4 | 5 | 10 | 14 | 15 | 19 | after the warm-up |
|---|---|---|---|---|---|---|---|---|---|
| Quickshell | 138 | 217 | 240 | 283 | 272 | 267 | 327 | 318 | 272 → 318 |
| qs-rs | 107 | 179 | 219 | 278 | 258 | 270 | 323 | 319 | 258 → 319 |

**In steady use qs-rs's lead is gone.** Its giving back waits for a teardown followed by quiet, and here there is none. Both miss the
budget (2 MiB an hour) by far, and in the same way: flat for ten minutes, then about 50 MiB at once, in the same minutes (5 and
15). So the growth comes with our QML or Qt, not with a host. An hour's soak on a quiet machine (docs/BENCH.md "Soak") must say whether the
steps go on; 20 minutes cannot.

## Its optimisations, one by one
**The host's own** (nothing asked of our QML): one shared GL context with every window on the GUI thread; no wait for the screen in a
swap; the driver's extra threads off (`GALLIUM_THREAD=0`, Mesa only, so not measurable here); animations driven by the display's
refresh; jemalloc's settings (ours in the launcher, `MALLOC_CONF=narenas:2`, take part of them back); fewer image formats loaded; a
`LazyLoader` compiles at first want; memory given back after a card's teardown; layer updates gathered into one; glyph caches
dropped at rest.
**What asks something of our QML:** nothing. What it takes for granted that our QML does not (a window that keeps its size and focus
while hidden, an incubator that runs only in a frame) is mended by patches 05, 07 and 10, not by QML.

Tried apart: each on Quickshell where it can be had, each switched off on qs-rs.

| One run each, load 30–37 (the plain rows: the medians above) | one output | after a popup | two | three | GPU |
|---|---|---|---|---|---|
| Quickshell | 162 | 185 | 208 | 237 | 77 |
| … with qs-rs's jemalloc settings (`MALLOC_CONF`) | 156 | 175 | 215 | 247 | 77 |
| … with `QSG_RENDER_LOOP=basic` (one GL context, one thread) | 139 | 158 | 181 | 205 | 66 |
| qs-rs | 122 | 145 | 157 | 170 | 66 |
| … with a GL context per window (`QSRS_PER_WINDOW_GL=1`) | 155 | 178 | 213 | 242 | 77 |
| … giving nothing back after a teardown (`QSRS_NO_RECLAIM=1`) | 167 | 190 | 200 | 212 | 66 |

MiB, Pss + swapped. **Two things carry most of the difference, by one run each:** the shared GL context (it is what an output costs: 12 MiB instead of 25,
and 25 MiB of the driver's mappings beside the rows) and the memory given back after a teardown (about 40 MiB). Without the
first qs-rs is where Quickshell is at any number of outputs, without the second with one output. The allocator's settings show nothing beyond the runs' spread.

The render loop by itself, one window with a running animation (the load was not written down):

| | commits/s | CPU |
|---|---|---|
| Quickshell, threaded loop (its default) | 78 | 24 % |
| Quickshell, `QSG_RENDER_LOOP=basic` | 111 | 16 % |
| qs-rs with patch 06 | 77 | 15 % |
| qs-rs, a GL context per window (`QSRS_PER_WINDOW_GL=1`) | 79 | 23 % |

## What our Quickshell should take over
1. **The shared GL context: yes, but not by `QSG_RENDER_LOOP=basic` alone.** That is one variable in our `launch.sh` and saves 23–32 MiB and
   25 MiB of mappings, but it paces nothing (111 commits a second in the table above, where every paced loop makes 77–79) and opened the island in the
   slowest frames of all six runs (32 ms in the median). It needs what patch 06 does here, a frame only when the compositor asks for the
   next, and that is a change in Qt's loop or in Quickshell.
2. **Giving memory back after a teardown: worth a try from our own QML.** The first of its steps is a JS garbage collection, and
   `gc()` is there in Quickshell too: once, some seconds after a card, a sidebar or Settings' page has gone, never on a timer that
   repeats. How much of the 40 MiB that step alone gives was not measured. The rest (`trimComponentCache`, an arena purge, the font
   pages) needs C++.
3. **The jemalloc settings: no.** Nothing to see in the measurement.
4. The driver's extra threads (`GALLIUM_THREAD=0`, `AMD_DEBUG=nooptvariant`): only on Mesa; to be tried on Machine B, one line in `launch.sh`.

## Found on the way
- `tools/bench/sandbox.sh stop` leaves processes behind at random: under `pipefail`, `tr … environ | grep -qx` fails when `grep` ends
  before `tr` does. Of 200 tries it found the process 197–198 times with an environment of 2–12 KB, never with 120 KB; without
  `pipefail` 200 of 200. `grep -x … > /dev/null` mends it.
- The machine swaps under several cards at once, and Pss alone then falls by up to 60 MiB in a run: compare Pss + swapped.
- A single jump of 30–37 MiB comes late in the 90 reveal cycles of webdock's `test-dock` on both hosts; the check of growth
  passes or fails with where it falls.

## Mizukagami
What the showcase costs, and its frames: `showcase/README.md`.
