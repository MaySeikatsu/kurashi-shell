# Shio 潮, pleamar's showcase

The bar is a body of water at the output's edge. What opens out of it is a drop: it swells, necks, lets go and stands free,
and is drawn back in when it closes. Toasts fall in on top of each other and join while they move. All of it is one outline
at a time, drawn by pleamar's melted `body` and blurred by niri in that same outline.

```sh
bash tools/preview.sh pleamar showcase                      # from the shell's checkout: the committed branch, in a window
KURASHI_SHOWCASE=<this folder> kurashi-pleamar              # the switch itself; the config, the mod and the look are files
```

## The tide

How far the deep water has come along the bar is one thing the daemon says, and the user picks which: the day, the battery
or the running timer (Settings, Mods, Shio). It moves when that value does and at no other time, by whole pixels; the
waterline leans with its speed and thinner water runs after it. Resting the pointer on the water says it in words ("68 % of
the day is over, 7 h 38 min until midnight"), and so does the bar's name for a screen reader. With nothing to say (no
battery, no timer) there is no tide, and the words say why.

The deep water is as strong as the bar's words allow: 4.5:1 with the worst that can be behind the glass.

## How it is made

| Part | Where |
| --- | --- |
| The scene: the shell's own parts with three of them changed | `scene/shio.plm` |
| Water: the tide, the neck and the drop, the toasts, what stands free | `scene/shio/water.plm` |
| The bar's ground, the sheet that falls | `scene/shio/{flat,panel}.plm` |
| What the tide says; where the toasts are | `scene/shio/tide.luau` |
| Which card is poured and from where | `scene/shio.luau`, round the shell's own logic |
| The look, the palette, the style | `config/` |
| The pick and its words | `mods/shio/` |

- **Two surfaces, one outline.** The bar and a card are on layers of their own, so a card stays over a full-screen window and
  keeps the keyboard. Each draws the same melted shape and keeps its own side of the bar's edge.
- **Springs, not clips of film.** Every shape is worked out from one spring's place. Closed half-way, a card turns round
  with the speed it had; there is nothing to finish or to cut off.
- **At rest** nothing is left to draw: 0 commits, and the necks are shapes without a size.
- **Reduced motion** (Settings, or the system's): cards and toasts fade in where they stand, the waterline stands still where
  it belongs.
- **Only the switch loads it.** `scene/shell.plm` does not name any of these files.

## Only here

One outline out of several moving shapes, with glass, light and the compositor's blur all following it. The other four from
their own notes (2026-12-22), not from a try.

| Toolkit | The drops | Why |
| --- | --- | --- |
| **pleamar** | yes | shapes in a `body` melt by a number each; the same outline goes to the compositor as the blur's region, necks and all; a spring keeps its speed over a new target. No line of Rust was written for it |
| iced | with large work | a wgpu primitive of one's own can draw a melted outline. The blur's region (rows of rectangles from rounded shapes) needs that outline a second time on the processor, and the springs are the frontend's own |
| Quickshell on qs-rs | the picture with work, the blur in part | a `ShaderEffect` can melt shapes; a blur region is made of rectangles and rounded items, so the neck and its fillets have no blur, or blur spills past them |
| GPUI | with large work | "custom shaders: none". The outline could be a path made anew on the processor for each frame; the frontend's own blur region would take the same path |
| Slint | hardly | no shaders with the software renderer, whose price is a large surface that moves as a whole: a card that swells is that |

## What it costs

Nested niri at 1920×1080 on a GTX 1060, the same config with the plain scene and with Shio's, three runs each at a load of 5
to 15 (2026-12-22): eight times quick settings, four times the launcher, three toasts.

| | Plain | Shio |
| --- | --- | --- |
| Scene | 21 600 properties, 46 366 instructions | 21 701, 46 175 |
| Memory (Pss) at the start, after use | 301–305 MB, 313–317 MB | 301–308 MB, 315–320 MB |
| GPU memory at the start, after use | 28 MB, 122–147 MB | 28–30 MB, 128 MB |
| Frames for the same steps | 1071–1087 | 1488–1559: the bar moves with what hangs from it |
| The card's time for a frame | 0.4–1.0 ms | 0.3–0.8 ms, once 1.3 |
| Between two frames: mean, usual 99th percentile | 19.5–20.3 ms, 32–40 ms | 18.8–19.1 ms, 33–37 ms |
| At rest | 0 commits | 0 commits |

**Not met:** the brief asks for a 99th percentile under one frame (16.7 ms). In the nested sandbox one frame in a hundred
comes a frame late, with either scene. The card is idle for most of each, so the wait is elsewhere (two compositors, a busy
machine); on a screen of its own it was not measured.

## Files

`wall.jpg`: drawn for this (thirteen sine swells under a low sun, from a script), CC0.
Stills and the film: `docs/media/pleamar/showcase/`.
