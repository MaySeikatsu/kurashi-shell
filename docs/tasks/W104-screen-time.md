# W104-screen-time — a mod for display time, app usage and uptime

**Model:** opus · **Owner of the result:** you · **Brief:** `docs/ux/screen-time.md` (yours) · **Decision:** drafted in
the brief · **Base:** branch `feat/s37b` (0.7.0).

## The user's words (session 37)
"Implement a mod to track display time, app usage and uptime — similar to Screen Time in iOS or Android. Noctalia shell
also has a mature integration I like."

## Plan first
The brief: iOS Screen Time, Android Digital Wellbeing, macOS Screen Time, GNOME's Wellbeing panel (GNOME 48 screen time
and limits), KDE, ActivityWatch, and **Noctalia's** integration (read its source/docs: what it shows, how it counts) —
then what this shell counts and how honestly: screen-on time (the session active and not idle/locked: `svc.idle`,
`runtime.lock`), per-app time by the focused window (`svc.workspaces` windows / focus; app id → name and icon), per-day
and per-week, pickups/unlocks, first and last use, uptime (the machine's, the session's), multi-output (focus is one
window), what is not counted (idle, locked, a fullscreen video with no input? decide and say). Views on every surface
that earns it (bar glance, peek, panel with day/week charts and the app list, desk card, launcher `> screen time`,
the clock's day marks if useful), optional limits/reminders per app (opt-in, gentle, Ma), a private local history
(0700/0600, retention, export, forget — the health mod's `history.rs` is the model; share, do not copy: K153),
privacy while sharing (K169). States, keyboard, a11y, light/dark, ja, budgets (a daemon job that counts without waking
more than it must: event-driven from focus/idle changes, not polling). Design questions with your answers: build on them.

## Build
A native mod: crate `crates/kurashi-mod-screentime` (documents, actions with typed args, a job, launcher, tests with a
paused clock, fixtures first), `mods/screentime/` (manifest with `provides`/`uses`, `preview = true` until the user has
used it, QML views), `i18n/{en,ja}/mod-screentime*.toml`, a suite `mods/screentime/test/test-screentime.sh` (sway
sandbox: open windows, switch focus, read the counts back), review on nested niri. The health and Anki mods are the
model; `kurashi-mod-kit` and `kurashi-mod-api` helpers, never copies (the clone ratchet must not rise). Views name a
`focusTarget` where they take keys (K171). Link it in kurashid: `crates/kurashid/Cargo.toml` (dependency) and
`crates/kurashid/src/native.rs` (one entry) only.

## Owned paths
`crates/kurashi-mod-screentime/**`, `mods/screentime/**`, `i18n/{en,ja}/mod-screentime*.toml`,
`docs/ux/screen-time.md`, `fixtures/ipc/server/snap_mod_screentime*.json`, the two kurashid lines, `Cargo.lock`; a
shared history helper may move into `kurashi-mod-kit` (then the health mod uses it — that file only in health). Parallel
agents: W103 (timer/weather/calendar/clock), W105 (automations), the Anki finish — stay out of their paths. Anything
else: `docs/CONTRACT-CHANGE.md` row.

## Rules
`nix develop`; `git add` before nix; `CARGO_TARGET_DIR=$HOME/.cache/kurashi-agents-target/W104`; `just check` once at the
end; branch `feat/w104-screentime`, conventional commits, **no AI attribution / Co-Authored-By lines**; sandboxes only;
`df -h ~` before suites (stop and report under 25 G).

## Report (terse)
Built per surface; definition of done item by item; proposed decision; contract changes; backlog rows (table rows);
suites/check numbers; shot paths; branch and last commit.
