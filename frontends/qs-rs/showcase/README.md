# Mizukagami 水鏡, water mirror

The shell as glass over still water. The bar ends in a waterline that answers the pointer with a ring; a card stands in
shallow water that mirrors its last line; the dock's icons stand on their own images; the lock is a lantern at the horizon.

**The pond** is its signature: the open windows stand on still water as *live* pictures, and the water mirrors them. The
pointer draws a wake, a window that changes stirs the water at its foot. A press on a window, or on its mirror image, goes to it.
Open it with the drop in the bar, or `kurashi act mod.panel.open '{"id":"mizukagami","panel":"pond"}'`. Arrows, Home and End
choose, Return goes, Escape closes.

```sh
bash tools/preview.sh qs-rs showcase                        # a window on your desktop, nothing of yours is touched
nix develop -c frontends/qs-rs/showcase/test.sh             # its checks, on nested niri, invisibly
nix develop -c frontends/qs-rs/showcase/shots.sh            # every surface; FILM=1: the film
nix develop -c frontends/qs-rs/showcase/cost.sh             # memory and GPU memory; PLAIN=1: without it
```
Windows are live where niri can cast them: in a real niri session with PipeWire, and in `nix build .#niri-nested`'s niri (its
`bin/` first on the PATH). Otherwise the pond shows each window as last seen, and says so.

## What is whose
**The water is Qt's.** Any item of a Qt Quick scene is a texture for a shader, so the mirror, the wake and the look run on
Quickshell just the same: `test.sh` passes there too, with nothing changed. qs-rs has no part in that.

**The live window is qs-rs's.** Its Rust host asks niri for a window by id (Mutter's ScreenCast interface, `RecordWindow`), takes the
frames from PipeWire as GPU buffers and hands them to the scene (`QsWindowCapture`, `QsWindowCastItem`). Quickshell 0.3.2
captures whole screens, and single windows only on Hyprland; the same file does not load there ("Cannot assign to
non-existent property"). Its pond shows the daemon's still pictures instead, and those only of windows that stood wholly on the screen.
So of the two, qs-rs carries it better, for that one reason.

## Only here?
The other four are judged from their own NOTES (2026-12-22), not from a try.

| Toolkit | The pond | Why |
|---|---|---|
| **qs-rs** | yes | both halves are there: any item is a texture, and a window is an item |
| Quickshell | the water; windows only as last seen | no capture of a single window on niri |
| GPUI | with much work | no shaders of one's own and no foreign GPU buffer in its scene: both go into the renderer it vendors, and a PipeWire client beside it |
| pleamar | the water with some work; the windows no | it has `shader` blocks; no way for another program's window into a scene |
| iced | with much work | a wgpu pipeline of one's own is its strength, so the water is easy; it needs a PipeWire client and an import of its GPU buffers into wgpu |
| Slint | no, not with its software renderer | every pixel is the processor's: this much moving water is what that renderer is there to avoid |

## What it costs
2026-12-22, Machine A (GTX 1060), nested niri, 1920×1080, the machine at load 22–37 the whole day, so times are an upper
bound; memory is Pss, with what was swapped out as "+". `cost.sh`, `test.sh`.

| Memory / GPU memory, MiB | qs-rs | Quickshell |
|---|---|---|
| the shell without the showcase | 215 / 43 | 248 / 53 |
| with it, after start | 196 / 44 | 290 / 54 |
| the pond open, three windows (live on qs-rs, stills on Quickshell) | 218 / 119 | 305 / 124 |
| in motion | 218 / 119 | 302 / 124 |
| 20 s after closing | 125 + 65 / 95 | 303 + 2 / 87 |

So the showcase itself is within the runs' spread; the open pond takes 75 MiB of GPU memory, of which about 50 stay with the driver.

| Frames of the pond | qs-rs, live | Quickshell, stills |
|---|---|---|
| at rest, in 8 s | 0 | 0 |
| in motion, the scene's own time per frame, median / p95 / p99 | 0–1 / 4 / 6–8 ms | not written down |
| in motion, from one frame to the next, median / p95 / p99 (load 35–37) | 21 / 39 / 43 ms | 24 / 41 / 45 ms |

**The budget (p99 under one frame, 16.7 ms) is not shown to be met.** The scene's own work stays under it; from frame to frame it
was missed, on a machine that also ran builds and a render. It needs one quiet run of `test.sh`.

## How it is switched
`KURASHI_SHOWCASE=<this folder>`; unset, `qs` starts qs-rs as it is and nothing here is read (`../tools/qs.sh`). Set, the shell's
QML is copied into the runtime directory and `frontend/` here laid over it (`../tools/overlay.sh`): a frame, a line for the bar and the water they draw with, all new files, none replaced. The
look and the palette are ordinary user files (`config/`), the pond an ordinary mod (`mods/`). What would make the switch
needless is asked for in docs/CONTRACT-CHANGE.md, rows 899–901.

**The shell's own suites with the switch on** (qs-rs, 2026-12-22): bar-fit, dock, light-outputs, polkit, real and webdock's test-host pass.
`settings/test-dock` passes but for one check: it counts Settings' processes by the checkout's path, and Settings runs from the copy.

## Given up
- **The window overview itself.** niri draws its own and a shell cannot; the pond is a card of a mod instead, and takes no key.
- **A mirror behind every card.** A card mirrors its last line in its own padding (13 px). More would cost the content room.
- **Water that moves by itself.** Still water draws nothing: 0 frames at rest. Without motion it never ripples.
- **Every window at once.** A window is never drawn lower than 110 px; when they no longer fit side by side, the row scrolls.

`wall.jpg` is drawn by `wall.sh` (CC0), and so are the windows of the pictures (`demo.py`).
