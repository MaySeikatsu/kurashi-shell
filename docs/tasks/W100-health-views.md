# W100-health-views — the health mod's QML views (all three tiers)

**Model:** opus · **Brief:** `docs/ux/health.md` (read it whole: "Design", the three tiers, "Definition of done") ·
**Decision:** K168 · **Inbox:** no lines for this area.

## Goal
Every view the health mod ships, against the daemon side that is already built and frozen (crate
`kurashi-mod-health`, manifest `mods/health/mod.toml`). The data is the **demo source** (a made-up year, marked as
demo); the Garmin and Bluetooth integration comes later and changes nothing in the views.

**The user's direction (session 37):** "improve on the timer and weather mods, they are not peak yet … come up with your
own improvements and style rather than going too much in the direction of those widgets." So: use the shell's
*mechanics* (the ModLoader contract, `Store`/`Watch`, `Theme` tokens, `I18n`, `QuickTile`, `PeekLines` only if it
fits, `FocusRing`, motion gating) but design the **look and the interactions fresh**. Aim for a calm "vital signs"
language: typographic figures (tabular numbers), small multiples, data-ink-efficient charts, one signature element (the
**day ribbon**: 24 h on one line — the night's sleep band, stress as a coloured band, Body Battery as a line over it,
the calendar's busy blocks, activities, a now marker). Every figure says its age (Shōjiki). Never a medical claim.

## Owned paths (edit only these)
- `mods/health/qml/**` (new): `Widget.qml`, `Peek.qml`, `Panel.qml`, `Face.qml`, `FaceExpanded.qml`,
  `desk/health.qml`, `slots/quick.tiles.qml`, `slots/clock.expanded.daymark.qml`, a `Health.js` of helpers, and
  components of the mod's own (ribbon, sparkline, hypnogram, route, breath orb, figure chip …).
- `i18n/en/mod-health-ui.toml`, `i18n/ja/mod-health-ui.toml` (new): the views' copy, keys `mod-health.ui.*`,
  `mod-health.note.*`, `mod-health.pattern.*`, `mod-health.metric.*` (both languages, real Japanese).
- `mods/health/test-health.sh` (new): the acceptance suite. `mods/health/shots/` (new): review screenshots.

Read-only: the crate, the manifest, `i18n/*/mod-health.toml` (the daemon's strings: settings, bands
`mod-health.band.*`, `mod-health.hrv.*` — reuse those keys, do not duplicate them), fixtures, everything else.
Need a change outside your paths (a document field, an action, a manifest line)? A row in `docs/CONTRACT-CHANGE.md`,
code against a stand-in, report it.

## Frozen contracts
- Documents: `fixtures/ipc/server/snap_mod_health.json` (`mod.health`) and `snap_mod_health_live.json`
  (`mod.health.live`); their meaning is documented at the top of `crates/kurashi-mod-health/src/doc.rs`. Notes and
  patterns come as `{k: <i18n key>, a: {args}}`: translate `k`, fill `{name}` from `a` (you write those keys).
  `mod.health.live` changes up to once a second while live heart rate runs; `mod.health` only after a fetch.
- Actions (manifest `[[action]]`): `health.live {on?}`, `health.show {tab?, activity?}` (tabs: today, sleep,
  training, trends, week; the panel opens on `mod.health.live.view.tab`), `health.breath.start {pattern?, rounds?}`,
  `health.breath.stop`, `health.break.snooze {minutes?}`, `health.break.off`, `health.break.dismiss`,
  `health.brief.show`, `health.brief.dismiss`, `health.walk.dismiss`, `health.winddown.dismiss`,
  `health.privacy {on?}`, `health.refresh`, `health.forget`, `health.export {format}` (answers `{path}`),
  `health.ask {text}` (refusals are i18n keys in `err.msg`: show them).
- The settings `mods.health.glance` / `card` (ordered lists, ≤3 in the glance) choose the figures; the module menu
  already offers live HR, breathe, hide. The glance's own "Show…" menu is optional.

## What to build (each view: every state the brief lists, keyboard, a11y names, light + dark)
1. **Glance** (`Widget.qml`, `vertical` and `compact` like other widgets): the chosen figures (`glance`, ≤3) as compact
   figure chips; heart rate pulses at the real beat (from `mod.health.live.live.beats`/`hr`; motion off → still); a stale
   figure dims and its accessible name says from when; privacy (`privacy.hidden`) → "•••"; demo visibly marked (a small
   marker; the peek says it in words). A click opens the panel (`mod.panel.open {id:"health", panel:"health"}`).
2. **Peek**: a small day ribbon, the card figures, "synced N min ago", "Demo data" when demo.
3. **Panel** (Stage card and sidebar section; `fillHeight`, `placement` as other panels): tabs **Today · Sleep ·
   Training · Trends · Week**, keyboard-reachable.
   - Today: the day ribbon (full), figure tiles for `card`, the notes as sentences, live HR row with its switch.
   - Sleep: hypnogram of `sleep.stages`, totals, the week's scores, resting HR / SpO2 / breathing, HRV status with its
     usual range band and 28-day series, the notes.
   - Training: VO2 max with its trend, status, recovery until; the activity list; the selected activity in full:
     **route drawn as a line coloured by HR zone** (`zones`), splits as bars, HR along it (Tier 3 "last run in full").
   - Trends: small multiples of the 28-day series (`trends.*`), nulls as gaps, today marked.
   - Week (Tier 3): rows now vs before with the better direction, stress by weekday, the sleep strip, the notes; the
     **patterns** with their counts (`n = 41 vs 49`), the `few_days` state; **Ask about my week** (a field →
     `health.ask`; show the refusal key's text); export CSV/JSON (show the path); "Forget all data" with a confirm.
   - Header: source and its state (`source.state`: loading, ok, error with `reason`), demo badge, history days and
     backfill, privacy toggle.
4. **Island face** (`Face.qml` compact, `FaceExpanded.qml` expanded; the daemon raises it, relevance in `jobs.rs`
   `update_face`): breath (an orb or ring that grows on in, holds, shrinks on out, timed from `breath.started_ms` and
   `phases`; reduced motion → a counted text cue; the face's own implicit size may breathe), break due (signal in words,
   Breathe / Pause 5 min / Later / Not today), the **morning brief** (sleep, HRV, Body Battery, weather, first event,
   the note; Esc / dismiss → `health.brief.dismiss`), walk, wind-down, else live HR with a beat trace.
5. **Desk card** (`desk/health.qml`, K46): the card figures with micro charts and the ribbon; height 0 when hidden.
6. **Quick tile** (`slots/quick.tiles.qml`): live heart rate on/off, subtitle the bpm or the state (off, listening,
   pending: "Garmin not connected yet", lost); its page opens the panel.
7. **Day marks** (`slots/clock.expanded.daymark.qml`): a small dot per night from `daymarks[date]`, its band in words
   for a11y; nothing when absent.

Ma: watch documents only while visible (`Watch { active: visible }`), Canvas repaints only on data change, no timer
while hidden; the breath and the pulse animate only while shown and motion is on. Tokens only (no colour literals, no
pixel font sizes): read `frontend/core/Theme.qml` for what exists (`accent`, `tertiary`, `error`, `dim`, `outline`,
`fsCaption`, `fsLabel`, `fsTitle`, `staleOpacity` …). Read `frontend/components/qmldir` for shared components.

## How to see it
Binaries are built: `export KURASHI_BIN_DIR=/home/maike/Projects/kurashi-shell/target/debug` (do not build Rust
unless you must; then card rule 3). `tools/bench/niri-sandbox.sh start <config.toml>` from **your worktree** (it sets
`KURASHI_DATA_DIR` to your tree, so your QML and i18n are what runs). Config: `[mods] enabled = ["health"]`, a bar with
`mod:health:health` in a zone (see how other suites place a mod widget, e.g. `mods/timer/test-timer.sh`), `[idle]
enabled = false`, `[theme.motion] profile = "none"` for stills. Open the panel with
`niri-sandbox.sh act act health.show '{"tab":"sleep"}'`; live HR `act act health.live '{"on":true}'`; breath
`act act health.breath.start`; the brief `act act health.brief.show`; hide `act act health.privacy`.
Screenshots light and dark in two looks (e.g. sekai and kami), one in Japanese (`KURASHI_SB_LC_ALL=ja_JP.UTF-8`), into
`mods/health/shots/`. niri is the platform for review.

## Acceptance
`mods/health/test-health.sh` (sway sandbox like `mods/timer/test-timer.sh`, condition waits, motion off): the glance
shows the chosen figures; the peek shows; the panel opens on each tab via `health.show`; live HR on via the tile shows
a bpm; `health.privacy` turns figures into •••; breath start raises the face; the brief shows and Esc dismisses it;
`health.ask` with no AI mod shows its refusal; no QML warnings in `qs.log`. It must pass alone twice.

## Report
As docs/tasks/README.md rule 8, plus each definition-of-done item of the brief's views as met / not met.
