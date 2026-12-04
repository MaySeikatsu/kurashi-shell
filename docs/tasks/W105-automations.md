# W105-automations — "if this then that" for the shell

**Model:** opus · **Owner of the result:** you · **Brief:** `docs/ux/automations.md` (yours) · **Decision:** drafted in
the brief (it touches the mod contract: K154) · **Base:** branch `feat/s37b` (0.7.0).

## The user's words (session 37)
"Plan and build a mod for conditional functions — basically 'if this then that'. When a specific app gets opened, open
another app on a different screen; if app A and app B are open, open app C too; if Steam is opened/closed → open
Discord; if only one app is open on a workspace, resize it to full screen, if another comes, back to half-half; if a
timer gets set, change the background; if Pomodoro is on but the browser isn't open → start Anki; if the month is
November switch theme and wallpaper; if it is night set a different wallpaper; if a specific Bluetooth device is
connected and a specific Wi-Fi is active, do X and load profile Y. It doesn't need to have those already — I'd call the
mod Automations — it can come with 1 to 3 presets, not necessarily mine. I think Apple integrated this quite well."

## Plan first
The brief: Apple Shortcuts' Automations (personal automations: time, arrive/leave, Wi-Fi, Bluetooth, app open/close,
Focus, battery; "run immediately" vs "ask"), Android's Tasker/Macrodroid/Modes and routines, Home Assistant automations
(trigger · condition · action), IFTTT, KDE's activities rules, Hyprland/niri window rules — and then the model:
**triggers** (an app/window opens or closes, a workspace's window count, time and calendar (time of day, night/day from
the night light or location, weekday, month/season), a document's value changes — any `svc.*`/`mod.*` document: a timer
starts, Pomodoro phase, Bluetooth device, network, battery, power, idle/lock, output plugged), **conditions** (and/or,
values of documents now), **actions** (any shell action with typed args — K154: `kurashi act` reaches every feature —
plus the compositor's window actions, launching an app on an output/workspace, loading a profile, a delay, "ask
first"); undo/"revert when the trigger ends" (e.g. night wallpaper back in the morning); loop and storm guards (an
automation that triggers itself, rate limits); honesty (a log of what ran and why, Shōjiki); safety (what an automation
may do without asking; nothing destructive by default). **The contract question:** a mod reaches only what it declares
(K154); an automations mod must reach whatever the user's rules name — design that properly (e.g. a capability
`automate` the user grants, rules checked against the declared action catalogue, the Settings switch asks first) and
draft the decision. Where rules live: the config (one schema, rule 3: `#[kurashi]` types, or the mod's records
settings `[[setting]] type = "records"` K38) — an editor in Settings and in the mod's panel (build a rule by picking a
trigger, conditions and actions from what exists; no typing of ids), 1–3 presets, enable/disable per rule, a "test it"
run. States, keyboard, a11y, light/dark, ja, budgets (event-driven, nothing polls without a rule that needs it).

## Build
A native mod: crate `crates/kurashi-mod-automations` (rules engine, triggers from followed documents and compositor
events, actions through declared calls, guards, a log; tests with a paused clock and fake documents — the mods'
behaviour tests are the model, `kurashi-mod-api` helpers `Registration::action/service`, `kurashi_mod_kit::notify::Recorder`),
`mods/automations/` (manifest, `preview = true`, views: panel with the rule list and editor, a log, the glance only if it
earns it), `i18n/{en,ja}/mod-automations*.toml`, a suite `mods/automations/test/test-automations.sh` (sway sandbox: a
rule fires on a window opening and runs an action; a loop is stopped), review on nested niri. The contract change
(wildcard uses / capability) in `kurashi-mod-api` and `kurashi-mods` as the decision says, with tests, fixture, PROTOCOL
and MODS.md. Link it in kurashid: `Cargo.toml` and `native.rs` only (plus what the contract change needs, named in the
decision). `focusTarget` on views that take keys (K171). Never copy: the clone ratchet must not rise.

## Owned paths
`crates/kurashi-mod-automations/**`, `mods/automations/**`, `i18n/{en,ja}/mod-automations*.toml`,
`docs/ux/automations.md`, `fixtures/ipc/server/snap_mod_automations*.json`, the contract change in
`crates/kurashi-mod-api/**` and `crates/kurashi-mods/**` (and the kurashid lines that apply it), `docs/MODS.md`,
`docs/PROTOCOL.md` for it, `Cargo.lock`. Parallel agents: W103 (timer/weather/calendar/clock and an ambient point —
coordinate nothing, just stay out of their paths), W104 (screen time), the Anki finish. Anything else:
`docs/CONTRACT-CHANGE.md` row.

## Rules
`nix develop`; `git add` before nix; `CARGO_TARGET_DIR=$HOME/.cache/kurashi-agents-target/W105`; `just check` once at
the end; branch `feat/w105-automations`, conventional commits, **no AI attribution / Co-Authored-By lines**; sandboxes
only; `df -h ~` before suites (stop and report under 25 G).

## Report (terse)
Built; definition of done item by item; proposed decision (the contract part in full); contract changes; backlog rows
(table rows); suites/check numbers; shot paths; branch and last commit.
