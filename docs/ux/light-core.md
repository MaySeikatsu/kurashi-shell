# Light core — what adds weight becomes an opt-in mod (W108)
Status: draft (W108). Built: the measurements, the pointer effects as a mod, the Lightweight mode (functional; UX
review on niri open). Planned below: the other candidates, in the order of weight saved per effort.

## Job
The user (session 37): "Since the shell was intended to be able to be used super lightweight, everything that just bloats
and adds weight (in the sense of resource usage) should be togglable as a mod, to be able to opt out/in." Two things
follow, and this brief answers both:
1. **What weighs, measured**, on and off, and what stays loaded when it is off — so the order of the moves follows the
   weight, not the size of the code (I640: the candidates of `settings-rework.md` §5).
2. **One switch** that makes the shell as light as it can be right now — the Lightweight mode (I608), automatic on
   battery — honest about what it turned off (Shōjiki).

## How it was measured
`W33_SET=w108 sh tools/bench/w33.sh` (W108 generalised the W33 runner to a scenario set: `tools/bench/testdata/w108/`,
one config per scenario, a motion script beside it when the scenario moves). Each run is one `measure.py --daemon real`
call (pass a: idle CPU, wakeups, PSS/USS at 1–3 outputs; pass b: idle commits, popup latency; pass m: CPU and frames
during the motion script), headless sway, gles2, machine A, a release `kurashid` of `feat/s37c` (`a380b2f4`).
**Loaded:** four other agents compiled and ran suites beside it (load 4–28; the load gate was set to 60 and every run
went ahead over it), so idle CPU and wakeups are noise here (the reference itself read 1–6 % idle CPU); PSS moves
±20 MiB between runs of one config. What is read from the table: differences of tens of MiB, popup latency several
times the reference's, frames at rest where the reference has none, CPU in motion several times another scenario's.
Medians of two interleaved runs are in docs/BENCH.md ("2026-11-29 — W108"); a third was stopped for time.

Reference (`ref`): the default style (washi) with the texture off — everything else at its default, which is off for
every candidate. Each scenario turns one candidate on over it (`default` is washi as shipped: its paper on).

## What each candidate costs (on, against `ref`) and what stays when it is off
The numbers are the W108 medians (BENCH.md); "off residue" is from reading the code (file: the guard).

| # | candidate | on: measured | off residue (what is loaded while it is off) |
|---|---|---|---|
| 2 | **Texture and light** (`theme.texture.*`, `theme.light.*`) | **the default style carries it**: washi's paper +34 MiB PSS at one output (run 1: +60), popup latency ×2.3 (33 against 14 ms); paint under the spotlight: popup 65 ms, the pointer sweep ~10 % CPU, ~1 000 wakeups/s | Relief/TileSheet made only while `Theme.texOn` (Relief.qml header, `own` Loader); TextureOverlay a LazyLoader on `texOverlay` (shell.qml); LightSense an inactive Loader per window (11); Light singleton (a few properties); daemon: no tile while kind = none (texture.rs). **≈ 0** |
| 3 | **Hand-drawn lines and font mix** (`theme.pen.*`, `theme.typography.mix.*`) | pen (sketch, all modifiers 0.5): **+35 MiB PSS (run 1: +80), popup ×4.5 (64 ms)**, 3.8 frames/s at rest, ~10 % CPU while a card opens (the Canvas paints on the GUI thread); font mix: within the noise, no frames | PenOutline only inside Loaders keyed on the pen (Block, MenuCard, NotificationCard); font mix: the daemon builds no font while `off` (font_mix.rs). **≈ 0** |
| — | **Text effects** (`theme.typography.fx.*`; not in §5, found here) | shimmer + typed spawn: **4.8 commits/s at rest** (shimmer runs while something is open — the measurement's bar counts), popup 38 ms, +25 MiB once a popup was open | **not zero**: every `TextFx` (32 sites, one per titled Text: tiles, cards, notifications) is an Item with ~15 bindings even with no effect (TextFx.qml header: "this object and its bindings always are", I485) |
| 5 | **Living colour** (`theme.colors.flow.*`, `.gradient.*`, `.media.*`, `.wallpaper_grade.*`) | flow `always`: **29 commits/s at rest** (every coloured window steps); gradient: nothing measurable; media colour, grade: not measured here (no player, no wallpaper in the sandbox) | ColorFlow singleton and ColorBlend (shell.qml) always made, timers gated on `running`; `svc.media` watched only while the flow wants it. **≈ 0** |
| 4 | **Pointer effects** (`cursor.decoration`) | trail while the pointer sweeps the screen: **76 % CPU of a core, ~1 850 wakeups/s** (svc.pointer's cursor sessions over the whole output, a Canvas repaint per frame); 0 at rest (the window goes) | Effects.qml: a Scope watching `svc.cursor`, a Timer, a LazyLoader — every start. Small, but code the core loads for a mod's feature → **moved (built)** |
| 6 | Screen recorder (`recorder.*`) | nothing until a recording runs (a process then) | a document, three actions, the tile's QML. ≈ 0 |
| 7 | Desktop widgets (`desktop.*`) | within the noise; one more mapped surface per output | no window at all while off (LazyLoader, B35). 0 |
| 8 | Seasonal tint, sound cues (`theme.colors.season`, `theme.sounds`) | nothing measurable (a palette shift once a day; a `pw-play` per cue) | sounds: nothing loaded or watched while off (sound.rs header). 0 |
| 9 | Lock faces (`lock.face`) | only while locked | the face is loaded by the lock surface on lock. 0 |
| 1 | Apps that follow (`theme.export*`) | files written once per theme change (nine targets in the sandbox: one burst at start, none at rest) | the exporter runs after each theme change and finds the list empty. ≈ 0 |
| — | Blur (`theme.material.blur`) | the compositor's, not the shell's: not measurable on sway (no blur); on niri a cost per blurred surface per frame | off by default (v7) |

**What this says.** Ma holds: almost nothing a candidate brings is loaded while it is off — moving one into a mod saves
code loaded at start and a handful of objects, not tens of MiB. The weight is in the *on* state: the default style's
texture, the pen, the text effects, the flow, the pointer trail. So the lever that saves the measured weight is the
**Lightweight mode** (one switch over all of them, built), and each move is worth what it buys besides: a user who
never wants the feature can take it out entirely, a look declares what it needs, and the core stops naming a feature
that is not the shell's skeleton (K154). The one off-state residue worth a card is TextFx's (I485).

## The candidates, in the order of weight saved per effort
| order | candidate | weight it saves | effort | state |
|---|---|---|---|---|
| 1 | Lightweight mode (all the on-costs at once) | everything in the table that is on | M | **built** (below) |
| 2 | Pointer effects → `mods/pointer` | the CPU of the trail for whoever does not enable it; the effects sheet's code at start | S | **built** |
| 3 | TextFx made lazily (a core fix, not a mod) | ~15 bindings × every titled Text, always | S–M | planned (I485) |
| 4 | Texture and light → `mods/texture` (crate) | the default style's +34 MiB and its popup latency for whoever picks a look without it; `kurashi-texture` out of the daemon | L | planned |
| 5 | Hand-drawn lines and font mix → `mods/pen` | +35 MiB and the popup latency for whoever enables it by mistake through a look | M | planned |
| 6 | Living colour → `mods/colour` (grade → the wallpaper mod) | the flow's frames | M | planned |
| 7 | Apps that follow → `mods/apps` (crate) | ~2 000 lines of exporters out of the daemon | M | planned |
| 8 | Screen recorder → `mods/recorder` (crate) | ≈ 0 (structure) | S | planned |
| 9 | Seasonal tint and sounds → `mods/season` | ≈ 0 (structure) | S | planned |
| 10 | Desktop widgets: the core cards → their mods | 0 (already a window only while on) | M | planned |
| 11 | Lock faces → packs a mod ships | 0 | S | planned |

### Per candidate: the point the core keeps, what moves, the migration
- **Pointer effects (built).** Point: the core's `svc.pointer` (K79) — where the pointer is, for any reader (the light uses
  it too) — and the mods' `surface:` variant (one window per output). Moves: `frontend/surfaces/Effects.qml` →
  `mods/pointer/qml/surfaces/pointer.qml`; `cursor.decoration` → `mods.pointer.decoration` (`style` · `trail` ·
  `sparkles` · `ring`; the mod off is "off"); `svc.cursor` loses `decoration`/`decoration_reason` (CONTRACT-CHANGE row;
  the cursor *theme* stays core: a theme output). Migration v8 → v9: a decoration other than `off` switches the mod on
  with it (`mods.loaded`/`mods.enabled` gain `pointer`), the key goes. `style` reads the look's `decor.cursor_decoration`
  token in the mod (kawaii's sparkles). Lightweight: the mod draws nothing while `lightweight.on` is in effect (it reads
  the config document; a mod setting cannot yet declare `overridden_by`, so its page does not say so — backlog row).
- **TextFx.** Not a mod: the effect stays a core token (it is how text is drawn). The object becomes a Loader child made
  only while an effect or a spawn is in scope; TextSpawnAll creates one when a spawn starts. Measure the object count
  first (I485).
- **Texture and light.** Point: the `texture.*`/`light.*` tokens the renderers read (Relief, TileSheet, LightSense stay
  core components: they draw what the tokens say and nothing when the tokens say none) and a new feed point
  `theme-tokens:<name>` through which a mod's crate adds tokens to the theme document. Moves: `kurashi-texture` and
  kurashid's `texture.rs` (tiles, the daytime sun, the wallpaper bake) into `crates/kurashi-mod-texture`; the settings
  `theme.texture.*`/`theme.light.*` → `mods.texture.*` (a v→v+1 migration: a file with a kind other than `none` switches
  the mod on). **How looks declare it:** a look's recipe that sets texture keys gains `wants = ["texture"]`; picking it
  offers to switch the mod on (one click; Shōjiki: the look's card says "needs Texture") and, while the mod is off, the
  look applies without its material and says so — never a silent difference. The default style (washi) wants it, so a
  fresh install switches the bundled mod on with the default look, and the user who picks kanso drops its 34 MiB.
- **Pen and font mix.** Point: an outline painter (the Block/MenuCard/NotificationCard Loaders already take a component:
  they would take the mod's `painter:outline`) and the `font.mix.*` tokens. Moves: PenOutline, PenInk, pen.js,
  `font_mix.rs` (the font generator) → `mods/pen`; settings `theme.pen.*`, `theme.typography.mix.*` → `mods.pen.*`;
  kami and sekai `wants = ["pen"]`. Pairs with the handwriting mod (K102).
- **Living colour.** Point: a palette source (the season and the media tint are palette inputs already, `kurashi-theme`
  `season.rs`, `media_tint.rs`) and the chrome-fill point ColorFlow drives. The wallpaper's grade moves to the wallpaper
  mod (it bakes the wallpaper). Settings `theme.colors.flow.*`, `.gradient.*`, `.media.*` → `mods.colour.*`.
- **Apps that follow.** Point: `theme.export` as a feed — the palette, fonts and the material handed to writers — and
  `svc.theme_export` as the status document a writer fills. Moves: `theme_export.rs`, `browsers.rs` and the TARGETS of
  `kurashi-theme::export` into `crates/kurashi-mod-apps`; one writer per app is what a community extends.
- **Recorder, season and sounds, desktop cards, lock faces.** Structure, no weight: the quick-tile slot, the palette hook
  and the cue player, the desk column (`desk:`), the lock surface (`lock.aside`). After the heavier ones.

## Lightweight mode (I608) — UX brief
### References (from memory, 2026; not re-checked for this brief)
- **GNOME**: Power Saver (power-profiles-daemon) — one choice in the quick settings' power menu; GNOME Shell turns its
  own animations down only through "Reduce animation"; Settings › Power shows the profile and "automatic power saver"
  at low battery. No list of what it changed.
- **KDE Plasma**: power profiles in the battery applet; "Desktop effects" and animation speed are separate. Activities
  can switch on battery.
- **macOS**: Low Power Mode — one switch (Battery settings: never / always / only on battery / only on adapter), a
  menu bar indication; it reduces background work and display brightness, says little about what.
- **Windows 11**: Energy Saver (was Battery saver) — a quick setting, "turn on automatically at x %", it turns off
  transparency effects and some background activity; the Settings page lists what it affects.
- **Android**: Battery Saver lists what it limits (dark theme on, background activity, location, "Hey Google") —
  the clearest honest list.
- **Quickshell shells** (Caelestia, end-4, DankMaterialShell, Noctalia): performance or "gaming" modes that turn
  animations, blur and visualisers off; DMS and Noctalia follow the power profile. Few say what they turned off.
- **gamescope / GameMode**: a game asks for performance; a shell can follow GameMode's D-Bus signal (later).

### Design
- **Settings › Power › Lightweight** (the first section of the page): *Lightweight mode* (switch) and *Automatically*
  (Never · On battery). Under the switch, what it turns off, by name — the list is the schema's (every key that
  declares `overridden_by = "lightweight.on => …"`): off, "Turns off 4: Material, Hand-drawn line, Colour flow,
  Motion profile."; on, "Turned off 4: …. They come back when the mode ends." (only the ones whose value beneath differed;
  cfg.why); nothing heavy on: "None of the heavy effects is on now; the mode would keep them off."
- **Each held control** says so where it is: inert, "Controlled by Lightweight mode." (the a11y modes' coupling and
  copy, no new UI), its provenance chip names the layer `lightweight`.
- **On battery**: the switch itself is held on, "On while the computer runs on its battery (Automatically)."; plugged in,
  the hold goes and the user's own switch decides again. The daemon follows `svc.power` only while Automatically is
  On battery (Ma: UPower is not watched for this otherwise).
- **What it holds** (W108): texture (→ none, so the light has nothing to light), the pen and its text modifiers (→
  solid, 0), the text effect and the spawn (→ none), the font mix (→ off), the colour flow, the chrome gradient, colours
  from what plays, the wallpaper grade (→ off), blur (→ off), the pointer-following shadow (→ off), the motion profile
  (→ reduced: short fades, as Reduce motion), the pointer effects mod (draws nothing). Not held: the frame, the bars,
  sidebars, the dock, the desktop's widgets, the night light, sounds — function, not weight; the wallpaper.
- Keyboard and a11y: the generated rows (focusable, labelled); the status line is a Label read with the row.
- Motion: none of its own; turning it on fades the effects out as any value change does (reduced profile from then).
### States
off (nothing held; the would-turn-off list) · on by the user · on by the battery (the switch inert with the reason) ·
on while nothing heavy is on · UPower missing (`svc.power.available` false: no hold, never a guess) · a forced value
beneath (Nix): the mode still wins while on, the Nix value returns after · several outputs (global keys; nothing per
output) · ja copy (軽量モード).
### Fit and constraints
Rule 3: no list of its own — the schema's couplings are the list, the daemon's `apply_couplings` the mechanism, Settings
reads both. Rule 2: every held value names the mode. Rule 5: the battery rule watches `svc.power` only while chosen.
Budgets: the mode's own cost is nothing at rest (a forced layer); what it saves is the table above.
### Definition of done
- [x] `lightweight.on`, `lightweight.auto` in the schema; the couplings on every heavy key; the battery hold
  (`forced:power`); unit test (hold → forced with reason → released) and the honesty suite (every mode, every coupled key).
- [x] Settings lists what it turns off and what it turned off.
- [x] The pointer effects mod rests while it is on.
- [x] `mods/pointer/test/test-pointer.sh`: off, on, gone at rest, held by the mode (5 checks).
- [ ] A quick tile "Lightweight" (QuickPanel, the sidebar's toggles; the `module = "lightweight"` the keys name) — not
  built: next card.
- [ ] Screenshots on niri: the Power page off and on, a held control, the battery hold (mock `svc.power`).
- [ ] Measured: `ref` + every candidate on, with and without the mode (the saving), in BENCH.md.
### Later
GameMode / a fullscreen game (I237) and gamescope as triggers; pausing heavy mods (a manifest `lightweight = "pause"`:
inert with a reason while the mode is on); a mod setting declaring `overridden_by` (so a mod's page says it is held);
slower polling of the services that poll (none today besides the sysmon mod's own); low battery % as a trigger.

## Decision (draft, for the lead's K-entry)
**K-W108. The core stays light by Ma, and lighter on demand by one mode; features that are not the skeleton become
bundled mods in the order of the weight they carry.** Measured (BENCH 2026-11-29 W108): with each candidate off, what
stays loaded is near nothing (Ma holds, except TextFx's per-Text object, I485); the weight is in the on state — the
default style's texture (+34 MiB, popup ×2.3), the pen (+35 MiB, popup ×4.5), text effects (frames at rest), the colour
flow (29 commits/s), the pointer trail (76 % CPU while moving). (1) The **Lightweight mode** is a core mode like the a11y
modes: `lightweight.on` + `lightweight.auto` (never · on battery), held keys declared in the schema by `overridden_by`
(rule 3), forced in `forced:lightweight` naming the mode; the battery hold is `forced:power` on the switch (follows
`svc.power` only while chosen). (2) The **pointer effects** are the first moved candidate (`mods/pointer`, schema v9
migrates `cursor.decoration`). (3) The next moves, in order: TextFx lazy (core), texture and light (a crate mod with a
`theme-tokens` feed and looks that declare `wants`), pen and font mix, living colour, apps that follow; recorder, season
and sounds, desktop cards and lock faces for structure. (4) A look that needs a mod says so (`wants`), and a look applied
without it says what is missing.
