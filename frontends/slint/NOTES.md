# What Slint gives a shell

Found while building this frontend, with where to read it. Pinned: **slint 1.19.1** from crates.io, published 2026-11-24
from [slint-ui/slint](https://github.com/slint-ui/slint), and `i-slint-core` of the same version (a platform of one's own
needs it for keys with an input method, touch and the cursor). Rust 1.99, from `flake.nix`.

## Licence

[Slint](https://github.com/slint-ui/slint/blob/master/LICENSE.md) is `GPL-3.0-only OR Royalty-free-2.0 OR Software-3.0`.
Kurashi is GPL-3.0-or-later, so its GPL option fits: the binary is GPL-3.0-only, the sources here stay "or later". The
royalty-free licence asks for a badge or an about page and forbids nothing we do, but adds a condition the GPL does not
have; it is not used.

## The view tree

The first question of the bake-off, "can Slint show a view that is only known at run time", has a costly answer. Kurashi's
views follow documents: cards of mods, settings pages from a schema, looks from a recipe. In Slint a component is compiled,
**cannot contain itself**, and there is no element made at run time outside the interpreter. So:

- Views are Rust functions that return trees of elements (`src/el.rs`), with the names GPUI uses. Most of GPUI's view code
  came over by a script; the two differ where the toolkits do.
- `tree/build.rs` writes the levels of one generic node, `Node0` to `Node12`, from `tree/ui/level.slint.in`. Each level shows
  models of the next. `src/tree.rs` lowers the elements to nodes, compares them with what is shown, and tells Slint's models only
  what is different. Layout, text, hit testing, animation of colours, focus and drawing are Slint's.
- So this is Slint as an engine, not Slint's language as the place where views are written. Written in `.slint` file by
  file, a card would read well, and its data would still have to be flattened into models by hand. What that gains is
  Slint's live preview and its designer tools; what it loses is one code for all looks, and a mod's part from its document.

Two things about the compiler decide whether that works at all:

- **An element's looks on a component's root get the component copied into every use** (`opacity`, `clip`, a shadow, an
  `animate`): [`passes/inlining.rs`](https://github.com/slint-ui/slint/blob/v1.19.1/internal/compiler/passes/inlining.rs). With seven
  uses of the next level in each, that was 7^12 copies: the build took 20 GB. Looks live on an inner rectangle now.
- **Its passes walk every use of a component anew**, without a memory of those they saw: the time is uses^depth, also with
  nothing copied. So a level uses the next one exactly **twice**: one `GridLayout` whose children take their row or column
  at run time is both the row and the column, and one list, sorted by `z`, holds what lies under and over them. 12 levels
  compile in about a minute.

## What it offers, and what was made here

| Need | Slint 1.19.1 | Here |
| --- | --- | --- |
| Layer shell | none; [layer-shika](https://codeberg.org/waydeer/layer-shika) (AGPL, last release in January), [spell-framework](https://github.com/VimYoung/Spell) (GPL, layer windows and a lock; its documentation names no blur, no shortcut inhibitor and no input method) | `src/platform.rs`: a platform of our own over [smithay-client-toolkit](https://github.com/Smithay/client-toolkit) 0.21. Place, layer, margins and keyboard mode change on an open window |
| Session lock | none | the same platform: a lock surface for each output, `unlock` only on the daemon's `locked: false` |
| Outputs, hotplug, fractional scale | the platform's | names from `xdg-output`, so no guessing; `wp-fractional-scale` and a viewport |
| Rest at 0 frames | a window asks for a redraw when a property it shows changes | a frame callback is asked for only then. The process sleeps: no thread runs at rest |
| Blur | none | `ext-background-effect-v1` with a region of the drawn shapes (`src/blur.rs`) |
| Renderer | software, FemtoVG, Skia | the **software renderer** into shared memory: no graphics driver in the process (most of what the GPUI build's memory is), damage by rectangle, and rounded clips and shadows since 1.17. Its price is a large surface that moves as a whole |
| Paths, arcs, charts, drawn frames | `Path` in the language only | `src/paint.rs`: a painter over [tiny-skia](https://github.com/linebender/tiny-skia), kept as a list, drawn again when the list or the size changes |
| Pictures | an `Image` is scaled without smoothing by the software renderer | `src/pictures.rs` reads and scales on a thread, once, to the pixels shown |
| Icon font | no variable axes, no font features | `src/icons.rs`: `swash` shapes the ligature and draws it at FILL/wght/opsz; Slint colours the shape |
| Springs, the motion tokens | `animate` with a duration and a curve; a `spring()` without a velocity kept over a new target | `src/motion.rs` over the client's `Travel`; hover colours are Slint's `animate` |
| Text field | `TextInput`: selection, clipboard, undo, words, IME | used; `text-input-v3` is ours. The caret does not blink: a blink is a wake twice a second |
| Wrapping rows | `FlexboxLayout` | a binding loop around children whose height follows from their width; lines are made in `src/tree.rs` from the lengths Slint gave the children |
| Rich text | `StyledText` (since 1.18): markdown only, no list of runs | an answer of the AI mod is written as markdown again, with what is not a mark escaped; it can be selected |
| Figures of one width | no font features | not there: a clock with proportional figures moves by a pixel (PARITY.md) |
| More than one font family for a text | one family | the first of the look's list that is installed |
| Accessible names, roles | in the language; the AccessKit bridge is a private part of the winit backend | `src/a11y.rs`: the lowered tree goes to [accesskit_unix](https://github.com/AccessKit/accesskit), and is made only while a screen reader listens |
| Shortcut inhibitor, clipboard, cursor shapes, touch | the platform's | in `src/platform.rs` |
| Custom shaders | none with this renderer | as with GPUI |

## Choices

- **Frames are given up at rest.** The compositor keeps its own copy, so 2 s after the last frame the shared memory goes back
  and the next frame is drawn whole. A window in which nothing can be seen (the desktop's right click) sends 24×24 clear
  pixels, stretched by its viewport.
- **A platform of our own instead of a crate.** It is 1500 lines; neither crate names all a shell needs (blur in the
  shape of what is drawn, a lock, windows that follow the outputs, input methods, the shortcut inhibitor), and layer-shika's
  licence would become ours.
- **Rows that are not seen are not made** in long lists (`ScrollHandle::seen`): Slint's own `ListView` wants its rows as a
  model of one component.
- **A bar is laid out by `src/fit.rs`** from the lengths its modules have, in their full and their short form, and drawn once
  that is settled.
- **Settings is a process of its own**, `kurashi-slint settings`, as in the main shell.
- **A mod is a row in a registry** (`src/mods.rs`), as in the GPUI frontend.
- **Tests of a locked session** go through `tools/relay.py`, which replaces one document between this frontend and the daemon.
