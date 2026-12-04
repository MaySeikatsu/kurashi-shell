# W111-sysmon-rework — the system monitor, redone at the bar of a finished feature

**Model:** opus · **Owner of the result:** you (plan, build, test, polish) · **Brief:** `docs/ux/sysmon.md` (rewrite it;
yours) · **Base:** branch `feat/s38` (after W110's merge) · **Inbox:** `docs/INBOX.md` "sysmon" · **Backlog:** I682,
I85, I228, B142.

## The user's words (session 38, live on 0.7.0)
After the weather and calendar cards: "Same goes for system monitor, this needs also a major rework." And for the whole
redesign: "Make sure to treat the redesign as communicated previously … Also make sure to implement them properly into
all other shell functions where it makes sense." The earlier time-family request is the bar: "be creative, think out of
the box and don't accept any half-hearted implementations, it should be fun to work with and well integrated."

## Plan first
Look at what the mod is today on nested niri (the bar glance — "CPU 49 % · RAM 51 %" text —, the peek, the panel, the
process list, End), with every look and light/dark, and list what is below the bar. Then the brief: how others do it now
(macOS Activity Monitor and Stats/iStat Menus, Windows 11 Task Manager and its widgets, GNOME System Monitor and
Resources, KDE Plasma System Monitor, Mission Center, btop, Caelestia / end-4 / DankMaterialShell / Noctalia system
widgets); the job ("is my machine OK, and if not, what is eating it?" — calm when fine, articulate when not); the
glance (a visual, not a sentence: sparks, rings or bars that read at a glance; compact and vertical forms; thresholds
that colour only when it matters); the panel (CPU, memory with pressure, GPU where it is cheap to read — never waking a
sleeping dGPU —, temperatures, disks, network, battery drain; history; the processes that matter, grouped by app, End
and Force quit with the signal named, the culprit of a sustained load); every state (fine, busy, sustained trouble,
a source unavailable — never 0 —, paused); keyboard and a11y; motion gated (Ma: nothing polls while nothing shows,
except the sustained-trouble watch at its own low cadence); budgets (docs/BENCH.md; the mod's own cost shown honestly).

## Every surface where it makes sense
The bar glance, the peek, the panel (Stage card and the sidebar section), a desk card (I228), a Quick settings tile
(I228; e.g. a power profile or "what is busy"), the Island (a sustained-trouble face with the culprit and End), the
launcher (`> top`, `> kill <app>` through declared actions with the ask class), key binds and `kurashi act` (K154),
the frame's ambient edge where it fits (a sustained load as a warning tint, through the `ambient:` point W103 made —
never more than one claim, the brief's rule for which wins), notifications for a sustained trouble (one, not a storm),
the automations mod's facts (CPU/memory/temperature as conditions) where its catalogue reads documents, the
Lightweight mode (what sysmon stops while it is on), Settings (links both ways). One visual language with the time
family W110 made (glyphs, number formatting, colour roles).

## Build
QML first against fixtures (`just mock`, `fixtures/ipc/server/`), then wire. Owned paths: `mods/sysmon/**`,
`crates/kurashi-mod-sysmon/**`, `i18n/{en,ja}/mod-sysmon*.toml`, `docs/ux/sysmon.md`, its fixtures and suites
(`mods/sysmon/test-states.sh` must stay green; add checks for what is new). Use and extend the kit (`frontend/components`,
`qs.kit`) instead of local copies (K153; `tools/clones.py --check` must not rise). Anything outside: a
`docs/CONTRACT-CHANGE.md` row and say so. B142 (`systemd-run` not declared in the manifest) is yours.

## Acceptance
- Nested niri review (`tools/bench/niri-sandbox.sh`): glance (horizontal, compact, vertical), peek, panel, desk card,
  tile, the Island's trouble face; sekai + material, light + dark, en + ja; a source unavailable; a load made with
  `stress`-like busy loops in the sandbox for the sustained-trouble path and End. Shots listed in the report.
- Idle cost measured (docs/BENCH.md method): nothing shown = no polling beyond the trouble watch's cadence.
- `cargo nextest run -p kurashi-mod-sysmon`, the sysmon suites green alone; `just check` once at the end.

## Rules
`nix develop` for every command; `git add` before nix; `CARGO_TARGET_DIR=$HOME/.cache/kurashi-agents-target/W111`; build
only what you need; conventional commits on `feat/w111-sysmon`, **no AI attribution / Co-Authored-By lines**; sandboxes
only, never the user's display, never `pkill`; never edit a tree whose suites run; `df -h ~` before suites (stop under
25 G). Commit per finished part so an interruption leaves a clean point.

## Report (terse)
Per surface what is done and seen, what is not (why); the brief's definition of done item by item; contract changes;
backlog rows (table rows); suite/check/bench numbers; shot paths; branch and last commit.
