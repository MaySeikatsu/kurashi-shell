# Katsuji

活字, movable type. The shell as a printed page: paper and ink, one family, and a hierarchy of size, weight and the grid alone.
No corner is round, nothing has a shadow, and no glyph stands where a word says the same.

```sh
bash tools/preview.sh gpui showcase          # in a window of its own, from the committed branch
KURASHI_SHOWCASE=<this folder> kurashi-gpui  # the switch; without it the frontend is what it was
```

The type is [Inter](https://rsms.me/inter/) (all its weights from 300 to 800); without it fontconfig's sans takes its place.

## What to look at

- **The type wall** is the launcher. Everything the daemon can offer stands on it as running type. A key makes what matches
  larger and heavier and brings it to the front; the rest shrinks behind it, and every letter travels there. Arrows walk the
  wall (up and down by the line), Enter takes, Esc leaves, the pointer chooses and a press takes. `>`, `:`, `;` and `?` are
  the modes they always were.
- **The poster**: the time across the foot of the desktop, a third of the output's width high. A figure that changes rolls up
  into its place, the others stand still.
- **The bar is a line of type**: workspaces are numbers and the one in front is the heaviest, the switches are words with what
  they say.
- **The cards** are paper with a rule. What is on is set in full ink, the power menu is five large words, the volume is a number
  you can read across the room.

## How the wall works

A glyph drawn at another size in every frame would be rasterised in every frame and fill the atlas, so the wall works as a
type case does (`src/wall.rs`):

- **Shaped once.** A word is shaped once for each of five weights and keeps its letters' places in ems. Between two weights the
  places are interpolated and the nearer cut is drawn.
- **Twelve sizes.** A letter is rasterised only at the case's sizes, at twice the pixels, from its outline. In a frame it takes
  the nearest size and a matrix scales it on the GPU: `Window::paint_svg` has a matrix for each sprite. At rest every word
  stands at a size of the case, so its letters are drawn one to one, and sharp.
- **Nothing waits.** Letters that are not cast yet are made for at most 3.5 ms of a frame; until then the nearest size or weight stands
  in. The field is drawn first and knows nothing of the wall.
- **A spring for each word**, for place, size, weight and ink. It keeps its speed when the next key gives it another goal.
- **Reduced motion**: nothing travels, what has a new place fades in there. Without motion the wall is set anew at once.
- **At rest** there is no frame. The wall and its letters go with the launcher's window; the shapes of the words stay.

## Numbers

The packaged build at 1920×1080 and 60 Hz on a GTX 1060, nested niri, the real `kurashid`. The wall holds 306 entries (4 000 glyphs) when
it opens; each key brings more, and what leaves still travels.

| | Glyphs in one frame | The wall's own work in a frame, median / 99th |
| --- | --- | --- |
| It opens | 4 063 | 1.6 / 6–13 ms (its letters are cast) |
| "ter" is written | 8 451 | 2.8 / 6–9 ms |
| Deleted again, "not" written | up to 10 347 | 2.1 / 5–6 ms |
| An arrow | 4 521 | 1.8 / 2–4 ms |

- **Aim, 5 000 glyphs: passed, with 10 000 in motion.** The work is what the wall costs the processor: placing, casting, painting.
- **Not shown: that no frame is over budget.** The machine was full while this was measured (load 20–30 on 12 threads, other
  builds). The frames came 17 ms apart in the median and 22–27 ms at the 99th in the better runs, 3 to 12 of about 410 later than
  25 ms; in the worse ones many more. A quiet machine has to say the rest: `RUST_LOG=kurashi_gpui=debug` writes one line for each run
  ("wall: …"), with the wait for a processor on its own.
- **At rest 0 commits**: the poster, the wall open, with words written, closed, with reduced motion and with none.

| Memory | Without the switch | With it |
| --- | --- | --- |
| Private, the launcher closed again / open | 41 / 42 MiB | 44 / 48 MiB |
| On the GPU, closed / open | 37 / 67 MiB | 55 / 85 MiB (the poster is a window of its own) |

Unset, the bar, quick settings, the Island's card, the power menu and the launcher are the same to the pixel as in the build before the
showcase. Text on its ground is at 6:1 or more, in both schemes.

## Only here

What the wall needs is a matrix for each glyph, on tiles that are already on the GPU, drawn as one batch. For the other four
this is read from their notes and what the toolkits document, not tried.

| Toolkit | The type wall | Why |
| --- | --- | --- |
| **GPUI** | yes | a sprite has a matrix and a colour of its own, and the batch is one draw call per atlas page. Missing was a way to a glyph's outline: 30 lines in `vendor/gpui_renderer_wgpu` |
| iced | with large work | its text is rasterised for the size it is drawn at, so a word that grows is new in every frame. A wgpu primitive of one's own fits (its own showcase's ink is one), and would need what gpui has: an atlas, a pipeline and a shader for sprites with a matrix each |
| Quickshell on qs-rs | in part, with work | Qt scales distance-field glyphs on the GPU, so words can move and grow. A step in weight is a new layout for each `Text`, and 450 of them with seven moving values each are bindings on the one thread; smooth, it would be a native item, and a mod or a look cannot bring one |
| Slint | no | the frontend uses the software renderer, whose price, say its notes, is a large surface that moves as a whole: the wall is nothing else, the whole output on the processor in every frame. A glyph has no matrix of its own |
| pleamar | no | a text is an element of the scene and the scene keeps as many as there could ever be; its notes count half a millisecond for a frame in which little changed, and a new reading of the scene (1.2 s) when a list outgrows its rows |

## Files

`config/` goes to `~/.config/kurashi/`: the look, the palette (light and dark) and the bar's line. `wall.png` is ours (the two
characters in Noto Sans CJK), CC0. What a look cannot say yet hangs on the switch in the code; docs/CONTRACT-CHANGE.md 902–904
ask for its lasting form.
