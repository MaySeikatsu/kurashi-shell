# Suminagashi 墨流し, ink that floats

The shell as sheets of wet paper. In [suminagashi](https://en.wikipedia.org/wiki/Paper_marbling#Suminagashi) ink is dropped on still
water, a breath or a hair moves it, and a sheet of paper takes the picture off. Here a press is the drop, the pointer the hair, the
card the sheet.

```sh
bash tools/preview.sh iced showcase        # in a window on the desktop, from the committed branch
```

## What is where

- `config/`: a look, a palette (light: soot on kozo paper with indigo; dark: chalk on soot) and a `config.toml` that chooses
  them. Files in the usual format: any frontend shows them, as plain paper.
- `wall.jpg`: a dried sheet, drawn by `wall.py` (both CC0).
- `../el/src/ink.rs`, `../el/src/ink/*.wgsl`: the sheet, its simulation and how it is drawn. They know nothing of Kurashi.
- `../src/ink.rs`: what falls where, and in which of the theme's colours.

`KURASHI_SHOWCASE=<this folder>` turns the ink on. Without it no sheet is made, and the frontend draws what it drew before. The ink
takes its colours from the theme in effect, so every look and palette gets its own.

## What the ink does

| | |
| --- | --- |
| A card, a menu, the launcher, a sidebar | ink falls where it was pressed and runs over the sheet; its front is the card's edge until it has reached the corners |
| The bar | a sheet that dried long ago; a press that opens a card is a drop on it |
| A notification | one drop at its picture: the accent, plain ink for a low one, red for a critical one |
| The lock | the whole output is one sheet with three drops; a wrong answer is a red one. Keys leave no trace: the picture tells nobody how long a password is |
| The pointer | stirs what is wet. It takes no press and delays none |
| After 4 seconds (14 at most, while it is stirred) | dry: the water's textures are given back, the picture stays, 0 frames |
| Reduced motion | the same simulation, all of it in the first frame: the sheet comes dry |
| The software renderer (`ICED_BACKEND=tiny-skia`) | a still picture of the same rings, computed once |

Words stay readable on it by construction: the sheet is told where every word and icon of the frame stands and how it is
coloured and faded. Under a word at most a tenth of the ink's strength is left, and less where 4.5:1 asks for it (`legible`, with
tests). What cannot be used now stands on bare paper, its whole tile with it, and is faded less than without the showcase, so
its quietest text keeps 3.7:1. Between the words the ink is as dark as it likes.

## How it is made

A [stable-fluids](https://www.dgp.toronto.edu/public_user/stam/reality/Research/pdf/ns.pdf) solver on one cell for every 4×4 pixels (6×6 on the lock): five
compute passes a frame, one of them 18 times. A drop's own push is not simulated: it moves every
circle round it by the same area, which is known exactly, so its rings stay whole at any frame rate. The grid carries no colours but a smooth number, *which ring this place belongs to*; the lines are
drawn from it at the output's own pixels, so they are as sharp as text however coarse the water is.

iced makes this short: a primitive of one's own gets the device and the queue before each frame, and draws in the window's own pass.

## What it costs

The release build on nested niri, 1920×1080, GTX 1060. The machine was never quiet: load 7 to 14 on 12 threads, and other programs kept the
graphics card at up to 99 %. Both columns were taken one after the other.

| | without the switch | with it |
| --- | --- | --- |
| Commits at rest: nothing open / a card open and dry | 0 / 0 | 0 / 0 |
| Memory (PSS) at rest | 117 MiB | 131 MiB |
| GPU memory at rest / quick settings open / closed again | 15 / 67 / 23 MiB | 17 / 69 / 25 MiB |
| Frames while quick settings open, median / 95th / 99th | 17.2 / 24.1 / 59 ms | 21.8 / 24.9 / 46 ms |
| The same for the launcher | 19.0 / 26.9 / 63 ms | 16.8 / 23.6 / 44 ms |
| Software renderer, memory at rest / card open | 28 / 31 MiB | 30 / 40 MiB |

An opening asks for frames for about five seconds with the ink, until the sheet is dry; without it for less than one. In a second
pair of runs the medians changed places: what the ink adds to a frame is smaller than what the other programs do to it.

**Not reached here: the 99th percentile under one frame**, with the ink or without it. Whether a quiet machine reaches it has to be
measured there (`tools/bench/motion_film.py times`).

## Only here

A picture that remembers: every frame is worked out from the one before it, on the graphics card, inside the window that also
holds the words. Read from the other four frontends' notes and their toolkits' sources, not measured.

| Toolkit | The ink | Why |
| --- | --- | --- |
| **iced** | yes | a primitive of one's own gets the device and the queue before a frame, so it can run compute passes, and draws in the window's pass. No patch to iced was needed for it |
| Quickshell on qs-rs | in part, with work | a QML `ShaderEffect` has a fragment shader and no compute pass. Two `ShaderEffectSource` that feed each other could carry a flow, but eighteen rounds for the pressure in every frame would be eighteen textures in the scene; a native item could do it, and a look or a mod cannot bring one |
| pleamar | with work in its renderer | its `shader` blocks are fragment shaders that see this frame only: there is no texture that stays from one frame to the next. The renderer itself is wgpu, so a new kind of node could do what the primitive does here |
| GPUI | with large work | its notes say it: no custom shaders. Its renderer is a fixed set of quads, paths, shadows and sprites; the ink would be a second kind of primitive in a copy of that renderer, with passes before the frame |
| Slint | no | the frontend uses the software renderer. The same flow on the processor costs whole cores for as long as a sheet is wet; a still sheet, as `ICED_BACKEND=tiny-skia` shows here, is what it could have |

## Files

`config/` goes to `~/.config/kurashi/` (`tools/preview.sh` does it in a home of its own). The switch is an environment variable for now;
`docs/CONTRACT-CHANGE.md` 910 asks for its lasting form.
