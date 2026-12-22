# What pleamar gives a shell

Found while building this frontend. Pinned: **pleamar 0.8.16** (language 0.15), commit `1214261` of
[k4ditano/pleamar](https://github.com/k4ditano/pleamar), built by nix with the patches in `nix/patches/`.

## How it is put together

| Part | What it does |
| --- | --- |
| `bridge/` | `kurashi-pleamar` prepares a home for pleamar and becomes it. The scene's logic starts `kurashi-pleamar bridge`, and the two speak JSON lines: the logic says which documents it reads, the bridge sends each whole once and then only the merge patch of what changed. One process, one thread that waits; nothing is polled |
| `scene/shell.plm`, `scene/parts/` | what can be drawn: a cell (a ground, an icon or a picture, two lines of words, a word at its end, a track or a ring), a row of cells, a ground, a sheet that grows and scrolls, and the surfaces they stand on |
| `scene/ui/` | the logic: `daemon` (documents, views), `look` (tokens), `kit` (cells and sheets), then one file for each surface |
| `scene/mods/` | one file for each bundled mod |
| `scene/settings.*` | Settings, a window in a process of its own |

A view is a function that reads documents and hands the scene a record. It is drawn again when a document it read changes,
and a document that no view reads is let go, so the daemon stops the service behind it (rule 5).

## What it offers, and what was made here

| Need | pleamar 0.8.16 | Here |
| --- | --- | --- |
| Layer shell | `surface` with an anchor, a level, a margin; `screens: each` makes a copy on every output, four at most | every surface ignores what others reserve and counts from the screen's corner, as the daemon's layout does; four surfaces of a pixel keep the room (`parts/bars.plm`) |
| Room kept | `reserve:` is a written number | `reserve.patch`: `reserve: by <expression>` |
| Namespaces | every layer is `pleamar` | `namespace.patch`: `kurashi-<surface>`, so a compositor's rule and the suite can tell them apart |
| Rest | the renderer sleeps; the scene's files were looked at 4 and 8 times a second for as long as it ran | `rest.patch`: after ten quiet seconds the two watchers wait for inotify. 0 commits at rest |
| Blur | `glass` in a `body` asks for `ext-background-effect` in the shape's own outline | used as it is |
| Words | before the first one is laid out, `fc-match` is asked how letters are hinted; in a new home without a font cache it reads every font for that, and the bar stood 5 to 11 s without a word | the launcher says `PLEAMAR_FONT_HINTING=slight` (fontconfig's default) at a first start and has the cache made 20 s later; from the second start on the system's own setting holds |
| How much shows through `glass` | without a lens the fill covers `1 - 0.64 · glass` of what `opacity` says, and under 0.3 nothing is blurred | the plain scene asks for `glass: 1`, so what the look calls 72 % covers 26 %; the showcase works the sum out (`shio/water.plm`) |
| Shapes that melt | a `body` is one outline of its shapes, each with a `blend`; blur, light and gradient follow it. A shape's own `show:` is not heeded inside one: it needs a size of 0 | the showcase (`showcase/README.md`) |
| Springs | `~spring`, with the velocity kept over a new target; the springs are fixed when the scene is read | the bridge writes `lib/kurashi/conf.plm` from the motion tokens and the scene is read again when they change. The file stays in the state folder, so the next start reads the scene once. A timed curve comes as the spring that settles in the same time |
| Session lock | `kind: lock` (`ext-session-lock-v1`) | `parts/lock.plm`; `locked` ends only on the daemon's `locked: false`. If pleamar dies the session stays locked |
| Polkit | a `service polkit`; a scene that names it is the agent while it runs, and only the first user can answer | `../shared/kurashi-polkit` in the bridge: it can be left out (the test sandbox must be) and offers every user |
| Window of its own | `kind: window` | Settings |
| Lists | `for r in list` makes elements for the most rows the scene says; with a list inside a record four at first, and the **whole scene is read again** when there are more (1.2 s here) | `rows.patch` keeps how long each list became, so that happens once in the life of a user's shell and not once a session; `scene/rows-*` has what a usual one needs. Settings' pages give only the rows near what is scrolled to |
| A value for each row | facts and texts of a record; sizes, families and colours may be expressions | a colour is one whole number: the scene knows no colour's name |
| A picture made while it runs | `sys.call("image.data", …)` with an SVG | `K.svg`: charts, strokes, symbolic icons in the theme's ink |
| Clipped rows | what is scrolled out of a `clip` is not painted, but the pointer still presses it | two zones over and under each sheet take those presses (`parts/panel.plm`) |
| The last frame of what fades | none: a shape whose `show:` turns false while it is still faintly there leaves that trace on the screen | a sheet's opacity reaches 0 while it is still shown (`parts/panel.plm`); the suite compares pixels |
| An output that changes its mode | the surfaces follow, `screen.width` did not: a bar kept the width it was born with | `resize.patch` |
| The text cursor | blinks for as long as a field has the keyboard: two frames a second behind an open launcher or on a locked screen | `caret.patch`: it stands still five seconds after the last key |
| Its command socket | `pleamar --say` sets any fact of a running scene, the lock's too | `no-socket.patch`: closed, but in the suite (`KURASHI_PLEAMAR_SAY=1`) |
| Icons by name | one theme, no `index.theme`, no profile folders of nix | `bridge/src/icons.rs` looks them up as the main shell does; a symbolic one comes as its drawing |
| Another program's window inside a card | none, as in every toolkit | `ui/well.luau`: an empty place in the card that tells the mod its rectangle once it rests |
| Custom shaders | `shader` blocks exist | none is used: a decor pack's textures are not drawn |

## What the bridge costs

One process with two threads that wait: 5–6 MB (Pss), 1.5 MB on disk. At the start it hands over 0.5 MB of documents
(0.7 MB with every mod on); at rest one line of 37 bytes a minute, the clock's. A document that ticks costs what changed in
it: the load meters on the desk are 30 lines and 22 KB a minute, and 10 ms of CPU.

## Choices

- **The logic is the layout engine.** The language has rows, columns and measured words, but a row's kind has to be written
  in the scene, and each kind costs elements for as many rows as the list may have. One general cell and rows of cells keep
  the scene small and let a mod be one file of Luau.
- **One process for the shell, one for Settings**, as in the main shell.
- **pleamar's own services are not used** (sound, network, media, …): the daemon owns state (rule 1).
- **Errors in the logic end a view, not the shell**: a view that fails is said in the log and keeps what it showed.

## What stands in the way of using it every day

- Memory: a scene keeps everything that *could* be drawn: 288 MB against 168 (`BENCH.md`).
- Half a millisecond of CPU for a frame that changed little, and a scene read again when a list outgrows its rows.
- One author, releases several times a week, and a program that writes into other programs' folders and listens on a socket
  by itself. Every move of the pin is a review.
