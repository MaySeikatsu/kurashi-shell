# Shinbun 新聞, the Slint showcase

The shell as the front page of a newspaper, printed on electronic paper: four greys, a serif, rules, halftone, no colour and
nothing that moves. `bash tools/preview.sh slint showcase` opens it (from the root of the repository).

## What it shows

Slint's software renderer draws into memory of ours. No graphics driver is loaded, and between the last pixel drawn and the
frame the compositor gets, there is a place for a pass of our own. `src/paper.rs` is that pass:

- **Four inks.** They are the palette's paper, a faint ground, and two inks to write with, whatever palette is in effect. A
  tone between two inks is printed as dots of both (ordered dithering, 8×8, in linear light). The matrix is fixed to the
  window's device pixels, so a part drawn again joins the rest without a seam.
- **Type survives.** A pixel at an edge takes the nearest ink and no dots, and the faint ground is never used to write
  with. Text stands at 5.1:1 or more to its ground, in light and dark.
- **Pictures in halftone.** Covers, photographs and wallpapers in cards are printed in dots that grow, on a screen at 45
  degrees (`src/pictures.rs`). The dots belong to the picture, so they do not crawl when it moves.
- **Only what changed is refreshed.** The sheet remembers what it shows. When a pixel gets another ink, the rectangle round
  the changed ones is refreshed, with one inversion of 70 ms; at most one in 450 ms over all windows, and none with reduced
  motion (`a11y.reduce_motion`). A change smaller than 64×64 pixels, such as a key under the pointer, is printed without one.
- **The colophon** at the foot of the desktop says, when the pointer comes to it, what the last change cost: pixels printed,
  milliseconds, the memory of the process, and its graphics driver. The process measures all four: `/proc/self/smaps_rollup`
  for the memory, `/proc/self/maps` for the driver. The line's own frames are not counted.

## A switch, not a fork

`KURASHI_SHOWCASE=<this folder>` turns the paper on. Without it none of this runs and the frontend draws what it drew before.
The look (`config/looks/shinbun.toml`) and the palette (`config/palettes/shinbun.toml`) are plain files the daemon reads, and
can be chosen without the switch: the page then has the serif and the rules, and no print. The masthead and the colophon are
the two surfaces of a small mod (`mods/shinbun/`), so they are switched off like any other. A lasting form in the config is asked
for in `docs/CONTRACT-CHANGE.md`, row 920.

`wall.png` and `wall-night.png` are made by `tools/wall.py`; they are ours and free for any use (CC0).

## What it costs

Release build, nested niri, 1920×1080 at 60 Hz. The numbers are of one quiet moment (load 5 to 16 on 12 threads); off: the default config, on: the one in `config/`, which has desk cards and a masthead too.

| | Showcase off | Showcase on |
| --- | --- | --- |
| Memory (PSS), one output / three | 24.8 / 28.3 MiB | 33.6 / 47.7 MiB |
| the same with a card open, one output | 36.6 MiB | 60.9 MiB |
| of it anonymous, one output | 5.8 MiB | 12.4 MiB |
| GPU memory | 0 | 0 |
| Commits at rest | 0 | 0 (three when the minute changes) |
| CPU at rest, over 30 s | 0.0 % | 0.5 %, a change of the minute among them |
| A card's first frame after the action, median | 4.2 ms | 2.2 ms (it comes in a cut) |
| Frame time of the island opening, median / 99th | 16.6 / 33.0 ms (one frame of 32 late) | nothing moves |

They were taken before the pass was rewritten for speed; the machine had no quiet moment after that.

**A whole page is over the budget of one frame.** When the lock comes, all 2 073 600 pixels are drawn and printed at once: 108 to
164 ms by the colophon, on a machine at load 31 (176 to 237 ms at load 30 before the rewrite). The pass by itself takes 26 to
32 ms of that, the renderer the rest. It is one frame and nothing moves in it. A card is a small part of a page: 79 210 pixels
in 22 ms at load 22.

## Only here

Whether the others could do it, from the notes of each frontend:

| Toolkit | Electronic paper |
| --- | --- |
| **Slint** | yes: software renderer into our memory, own platform, about 500 lines |
| GPUI | the look with work: an offscreen target and one more pass in the renderer it already carries a copy of. Not the claim: a Vulkan driver is loaded, a frame is always drawn whole, and what changed is not known without a comparison on the card |
| iced | the closest: its software renderer hands over finished pixels too, and the patched `softbuffer` it needs for alpha is the place for the pass. With work of the same size as here, plus the sheet that remembers; with its GPU renderer (which its own showcase needs) as GPUI |
| qs-rs, and Quickshell | the dots easily: a `ShaderEffect` over each window's content. Not the refresh: Qt Quick draws a whole frame on the graphics card. Its software backend draws parts, but knows no shader effects and gives no place for a pass |
| pleamar | no: a `shader` belongs to one shape of the scene; there is no pass over the finished frame, and the renderer is not ours |
