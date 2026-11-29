# W110-weather-and-clock-cards — the weather card and the clock/calendar card, redesigned; day marks with a legend

**Model:** opus · **Scope:** the time family in full (see below) · **Owner of the result:** you (plan, build, test, polish) · **Briefs:** `docs/ux/weather.md`,
`docs/ux/calendar.md`, `docs/ux/time-and-weather.md` (update them; yours) · **Base:** branch `feat/s38` (0.7.0, on PR #66).

## The user's words (session 38, live on 0.7.0, with `firstPartyMods` on)
"What did you do to the weather and calendar? It looks even worse than before, didn't the subagent work on it?" W103 was
asked for a major redesign ("the timer and weather mods are not peak yet and should get a major update … don't accept
any half-hearted implementations, it should be fun to work with") and only built the backend (ambient edge, Pomodoro,
calendar moments, sky). The cards themselves were never redesigned. This card is that redesign.

The user's screenshots: `/tmp/claude-1000/-home-maike-Projects-kurashi-shell/992a1688-4261-4923-ae51-0278087dc57c/images/3.png`
(weather card from the bar) and `…/images/4.png` (the clock card). What the lead sees in them:
- Weather: four outlined pills (rain next 3 h, wind + gusts, humidity, UV) crowd under the hero; the hourly strip has
  tiny glyphs, a flat temperature line, a percent row, then a "Rain" label with empty outline boxes under it — three rows
  that say one thing; it clips at the right edge; in the 7-day list the glyph collides with "Today"; glyphs are small
  and the hierarchy is flat (everything is the same weight); footer lines ("Auto-refresh every 30 min") are noise.
- Clock card: the date header wraps to two lines beside a too-narrow weather aside whose "Updated 18 min ago" wraps;
  the month grid's days carry dots from five mods (calendar, weather, Anki, screen time, health — `clock.expanded.daymark`
  contributions, three at most per cell) with no legend: nearly every day has dots and "Nothing scheduled" says the
  dots are not events; the card's bottom row ("16:58 Sun …") is clipped.

## The scope: the whole family, as first asked (the user, session 38)
"Make sure to treat the redesign as communicated previously, that also goes for all mentioned things there. Also make
sure to implement them properly into all other shell functions where it makes sense." So this card finishes **W103's
original request in full** (`docs/tasks/W103-time-and-weather.md`, "The user's words"): the timer, the Pomodoro, the
clock, the calendar, Do not disturb and the weather redesigned as **one family**, at the quality bar of a finished
feature, not only the two cards in the screenshots. Start with an audit: `docs/ux/time-and-weather.md`'s definition of
done item by item against what is on `feat/s38` today (W103 built the ambient edge, the Pomodoro/focus rework, calendar
moments and the sky; look at each on nested niri, do not trust the changelog), and list what is missing or below the
bar. Then build all of it. **Every surface where it makes sense:** the bar widgets and their cards, the Island faces
and expanded views, peeks, desk cards, the sidebar sections, Quick settings tiles, the launcher (`>` actions and
results), key binds and `kurashi act` (K154: every feature an action), the voice mod's commands where an action exists,
notifications/alarms, the frame's ambient edge, Settings pages (links both ways), the lock screen where time/weather
shows. One visual language across them (the same glyphs, the same temperature/time formatting, the same colour roles).
Keep the work in commits per part so an interruption leaves a clean point; report what is done and what is not.

## The user's decisions (session 38)
1. Both cards now, together.
2. **Day marks: calendar events always; every other mod's marks off by default, switchable per mod** (in the calendar
   card's settings / the mod's own page), **and a small legend under the grid** that names what each mark means. The
   core never names a mod (K28, K154): a mod's mark is gated by its own setting (e.g. `mods.<id>.day_marks`, the
   calendar's on by default) or by a host-level rule the slot contract states; the legend reads labels the contributions
   declare (manifest or the slot file), not a list in the core. Decide which, write it into the briefs and MODS.md.

## Plan first
Look at how others do it: GNOME Weather and the GNOME clock/calendar popover, KDE's weather and digital clock popups,
macOS Notification Center weather and calendar widgets, Windows 11 widgets, iOS Weather (hourly strip, 10-day range
bars), Apple Calendar month with event dots, Caelestia / end-4 / DankMaterialShell / Noctalia weather and calendar
cards. Then a short design section in the briefs: hierarchy (one hero, secondary facts quiet), the hourly strip as one
readable row (temperature + precipitation together, scrollable or fitted, never clipped), the week rows, what the card
says when offline / stale / loading / no place, light and dark, every look (sekai, material, soft, …), ja (longer
strings), the narrow bar card and the wider desk/sidebar card, keyboard and a11y, motion gated (Ma), budgets.
The clock card: header that never wraps the date into the aside (stack or resize), the weather aside readable,
nothing clipped at any card height, the agenda and the grid tell the same story.

## Build
QML first against fixtures (`just mock`, `fixtures/ipc/server/`), then wire what the daemon must carry. Owned paths:
`mods/weather/**`, `mods/calendar/**`, `mods/timer/**`, `crates/kurashi-mod-weather/**`, `crates/kurashi-mod-calendar/**`, `crates/kurashi-mod-timer/**`,
the core time family W103 touched (`frontend/components/quick/Focus*`, `frontend/core/Ambient.qml`, `AmbientEdge`/`AmbientFill`, the clock's peek/face, the notifications service's DND), `i18n/{en,ja}/mod-timer.toml`,
`frontend/components/expanded/ClockView.qml` (the clock card), the daymark slot files of `mods/anki`, `mods/screentime`,
`mods/health` (only those files and their manifests' slot/setting lines for the opt-in), `i18n/{en,ja}/mod-weather.toml`,
`mod-calendar.toml`, `edge-modules.toml` (clock strings), the briefs above, `docs/MODS.md` (the daymark contract
paragraph), their suites and fixtures. Use the kit (`frontend/components`, `qs.kit`: Pill, Chip, Note, PanelColumn,
Tabs …) and extend it rather than writing a second one (K153; the clone ratchet must not rise: `tools/clones.py --check`).
**Not yours:** `crates/kurashid/src/config.rs` layout offers, `crates/kurashi-layout`, `settings/**` layout pages,
`i18n/*/layout.toml` (the lead is changing the bar's mod widgets in parallel). A need outside the owned paths →
`docs/CONTRACT-CHANGE.md` row.

## Acceptance
- Nested niri review (`tools/bench/niri-sandbox.sh`): both cards in sekai + material, light + dark, en + ja, the bar card
  and the desk/sidebar size, offline/stale/no-place states; shots listed in the report. Nothing clipped, no wrap of the
  date into the aside, the hourly strip readable without a legend row.
- Day marks: with Anki, screen time, health and weather on, a fresh config shows only calendar marks; switching a mod's
  marks on shows them and the legend names them; the suites check both.
- `mods/weather` and `mods/calendar` suites green alone (update them where the change is the point, say so);
  `cargo nextest run -p kurashi-mod-weather -p kurashi-mod-calendar`; `just check` once at the end.

## Rules
`nix develop` for every command; `git add` before nix; `CARGO_TARGET_DIR=$HOME/.cache/kurashi-agents-target/W110`; build
only what you need; conventional commits on your branch, **no AI attribution / Co-Authored-By lines**; sandboxes only,
never the user's display, never `pkill` (kill only PIDs whose environ carries your sandbox's runtime dir); never edit a
tree whose suites run; `df -h ~` before suites (stop under 25 G). Commit as you go so an interruption leaves a clean point.

## Report (terse)
What changed per card; the briefs' definition of done item by item; the day-mark contract chosen and why; contract
changes; backlog rows (as table rows); suite/check numbers; shot paths; branch and last commit.
