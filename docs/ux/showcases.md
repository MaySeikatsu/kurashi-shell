# Showcases — one look per frontend that only its toolkit can give (W121, I702)

Status: brief (lead, session 40). Asked by the user on 2026-12-22: "For each frontend implement one feature or visual
theme/element that really highlight what the specific frontend excels at, and what only they can provide. Like a high quality
showcase theme, with unique features to the frontend framework." Not everything has to exist everywhere: what a toolkit cannot
draw (the main shell's moving shadows, say) may be missing in it, and PARITY.md says so.

## What a showcase is
A whole look (bar, Island, cards, quick settings, launcher, notifications, menus) and **one signature** built on the
toolkit's own strength. The signature is useful or says something true; it is not a demo that plays by itself.

| Frontend | Showcase | The toolkit's strength | Signature |
|---|---|---|---|
| GPUI | **Katsuji** 活字, movable type | thousands of shaped glyphs a frame, the first frame of a card after 11 ms | the type wall: everything the launcher knows, on screen at once, set anew with each key |
| qs-rs | **Mizukagami** 水鏡, water mirror | Qt's scene graph: any live item, a window's picture too, is a texture for a shader | your open windows as live panes over water that mirrors them |
| pleamar | **Shio** 潮, the tide | shapes that melt into each other, glass and blur in the shape's own outline, springs that keep their velocity | the shell is one body of water: cards are drops that leave the bar and flow back |
| iced | **Suminagashi** 墨流し, ink marbling | a wgpu pipeline of one's own, compute shaders included | a real fluid simulation: cards bleed in as ink, the pointer stirs it, then it dries |
| Slint | **Shinbun** 新聞, the newspaper | no graphics driver at all: every pixel is ours, only what changed is drawn | electronic paper: the shell as a dithered front page that shows what it costs |

### Katsuji (GPUI)
Paper-white or ink-black, no panels' ornaments, no icons where a word does: hierarchy by size, weight and the grid alone. The bar is
a line of type; the clock is set in a size no other look dares; figures roll like a type case.
**Signature, the type wall.** The launcher opens over the whole output and sets *every* entry it can offer (apps, actions, settings,
whatever the daemon's providers give) as running type. With each key the matches grow and move to the front, the rest shrinks and thins
out, all in motion, at the output's rate. Arrows walk the wall, Enter takes, Esc leaves. Aim: 5 000 glyphs moving with no frame over budget;
the number reached is measured and written down. What the launcher document does not carry is asked for (CONTRACT-CHANGE), not
collected in the frontend (rule 1).

### Mizukagami (qs-rs)
Glass over still water: a waterline along the bar's edge, cards that stand on their own mirror image.
**Signature, the pond.** The window overview (or the closest surface the shell has; no new action) shows the open windows as live pictures over
water. The mirror is the *live* window, refracted; the pointer and a window that changes send ripples; a click goes to the window.
**Honest line, to be written in its README:** this is Qt Quick's strength, so Quickshell can run the same QML. What qs-rs itself adds (or does
not) is measured, not claimed: name one thing its Rust host does that Quickshell cannot, if the source and a test show it; else say that there is none.

### Shio (pleamar; the word is Spanish for high tide)
The bar is a body of water at the output's edge. A card is a drop that swells out of it, necks, lets go, and is drawn back in when it closes;
two that come near touch and join. Notifications fall in as drops. Blur follows the outline while it changes.
**Signature, the tide.** The level tells one true thing the user picks among what the daemon already says (the day's progress, the battery, a
running timer). It moves only when the value does, and its words are one hover away.

### Suminagashi (iced)
Ink on wet paper: near-monochrome with one pigment from the palette's accent.
**Signature, the ink.** A stable-fluids simulation in compute shaders (WGSL) on a coarse grid under the cards and the lock screen. Opening a card drops ink where
the press was; the card's edge is the ink's front; a notification is a drop in its urgency's colour; the pointer stirs. After a few seconds the sheet dries: the
simulation ends, the last picture stays, 0 frames. With the software renderer the look stays and the sheet is a still picture.

### Shinbun (Slint)
A front page: a masthead with the date, columns, rules, a serif, pictures in halftone. One bit or four greys, ordered dithering at the device's pixel.
**Signature, electronic paper.** The dither is a pass over the finished pixels, which only a renderer in our own memory allows. What changes is refreshed as on such a display:
only its rectangle, with one short inversion (none under reduced motion). A colophon at the page's foot, one hover away, says what the last change cost: pixels
drawn, milliseconds, the process's memory, and "graphics driver: none". The numbers are measured by the process itself (rule 2).

## Rules for all five
- **A switch, not a fork.** `KURASHI_SHOWCASE=<dir>` turns the signature on; unset, the frontend is what it was, to the pixel and the byte of
  memory. The look itself is a look and a palette file in the usual format, so the daemon stays the owner; no renderer asks for a look's name (rule 4).
  The lasting form (a config key) is asked for in CONTRACT-CHANGE.
- **Files:** `frontends/<x>/showcase/config/` (goes to `~/.config/kurashi/`: `config.toml`, looks, palettes), `showcase/mods/` if it needs one,
  `showcase/wall.*` (made by us, CC0), `showcase/README.md`. Code lives in the frontend beside what it extends.
- **Ma:** 0 commits at rest, nothing simulated while hidden, nothing that plays by itself. Reduced motion has a still form of everything.
- **Readable first:** text at 4.5:1 on whatever moves under it; every key and screen-reader name works as in the plain frontend; the signature never
  delays an action or takes a press meant for something else.
- **Budgets:** the output's frame rate while it moves (99th percentile under one frame at 1920×1080 on the GTX 1060), memory and GPU memory with and without, both written down.
- **"Only here" is a claim, so it is checked.** The README has one table: this toolkit, and for each of the other four *yes / with work of what size / no, because …*, from
  the NOTES of each frontend.

## Definition of done
Seen on nested niri in light and dark: bar, each card, launcher, a notification, a menu, the lock, the signature at rest, in motion and under reduced motion; stills and one film of at most
ten seconds in `docs/media/<x>/showcase/`; the frontend's suite passes with the switch off, and once with it on; `bash tools/preview.sh <x> showcase` opens it.
