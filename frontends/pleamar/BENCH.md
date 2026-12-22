# Against the main frontend

22 December 2026, a GTX 1060 with NVIDIA's driver. `tools/bench/measure.py --daemon real` (passes a, b, c, 30 s at rest, 20
cycles) for both, one after the other, the same debug `kurashid` with an empty config, headless sway at 2560×1440. The
machine was shared with other builds: the load average at the start of a run was under 3 (the script's gate) and 2.3–3.5 at
its end. That is not the 1.5 the main shell's gate asks for, so times are good to a few milliseconds, no better.

| | pleamar (two runs) | Quickshell (one run) |
| --- | --- | --- |
| Memory, one output (Pss) | 288 · 288 MB | 168 MB |
| Memory, three outputs | 292 · 306 MB | 247 MB |
| After 20 rounds of opening and closing a card | 307 · 313 MB | 263 MB |
| Memory on the card | 26 MB | 77 MB |
| Start until the bar's first frame | 1.09 · 1.22 s | 1.43 s |
| A command until the card's first frame | 24 · 25 ms | 24 ms |
| Commits at rest | 0 /s | 0.7 /s |
| Wakes at rest | 116 · 117 /s | 10 /s |
| CPU at rest | 0.10 · 0.13 % | 0.07 % |
| Program | 41.5 MB, and 2 MB for the bridge | Quickshell with Qt |

An earlier pair under a load of 6 to 11 gave the same picture (177 MB against 392 MB; that run of pleamar probably read its
scene twice, which leaves about 80 MB behind).

- **The wakes are the driver's, not the scene's.** Three threads (one that Vulkan
  starts under the name `pleamar card`, `[vkrt]`, `[vkps]`) wake 117 times a second between them as soon as a Vulkan device
  exists; the GPUI frontend's process has the same three at the same rates. Of pleamar's own, one waits in a library that
  looks round twice a second (`blocking-1`); the scene and its logic made
  no wake in ten seconds, and the bridge two in a minute. A card with
  Mesa's driver was not measured.
- **Memory is what could be drawn.** The scene holds 20 957 properties, most of them for cards that are closed; an output more costs only
  its bar. That is why it starts at 288 MB and grows by 18 where Quickshell starts at 168 and grows by 80.
- **With every mod on** (nested niri, 1920×1080, busy machine): 352 MB, and 436 on a very first start, where the scene is
  read again as its lists grow. Settings is a process of 248 MB while it is open.

## What brought it down

From 636 MB with every mod on, before stage 6:

| Step | What it does |
| --- | --- |
| Smaller lists (`parts/state.plm`) | a record costs half a kilobyte a field for the most rows the scene names, drawn or not |
| Only the rows near what is seen | a long sheet, Settings' pages above all, hands over what is within reach of its scroll |
| The springs' file kept in the state folder | the scene is read once at the start, not again when the daemon has answered |
| `rows.patch` and the shipped `rows-*` | lists start as long as they were the last time, so none outgrows its rows and has the scene read again |
| mimalloc: no delay before pages go back, no huge pages | about a fifth |

What is left is pleamar's: every element of every closed sheet is compiled and kept. Less would need its language to make a
surface's elements when it opens.
