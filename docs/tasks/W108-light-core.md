# W108-light-core — what adds weight becomes an opt-in mod

**Model:** opus · **Base:** `feat/s37c` · **Rows:** I640 (the candidates, `docs/ux/settings-rework.md` §5), I608 (a
lightweight / performance mode), I555/W92 (the core names no mod) · **Decision:** drafted in your brief.

## The user's words (session 37)
"Since the shell was intended to be able to be used super lightweight, everything that just bloats and adds weight (in the
sense of resource usage) should be togglable as a mod, to be able to opt out/in … I'd start with those [the candidates]."

## Plan first
`docs/ux/light-core.md`: measure first (docs/BENCH.md methods: PSS, idle frames, CPU, wakeups, cold start) what each
candidate costs today when on and when off, and what stays loaded when it is off (QML components instantiated, shaders
compiled, documents served, daemon work). The list (§5): texture and light, hand-drawn lines and font mix, living colour
(gradient, flow, media colour, the wallpaper's grade → the wallpaper mod), pointer effects, screen recorder, desktop
widgets, seasonal tint and sounds, lock faces, apps that follow (the theme exporters) — plus anything else your
measurements show is weight (e.g. blur, morph motion forms, text effects). For each: the point the core keeps (K154: the
core never names a mod), what moves into a first-party mod (bundled, so a user who wants it loses nothing; on by default
only where the look needs it — say how looks that use texture/pen/light declare the mods they want), the settings
migration (old keys keep working or migrate with a note), and the cost saved. Order them by weight saved per effort.
Also the switch the user asked for in I608: one "Lightweight" mode (and automatic on battery, optional) that turns the
heavy mods and effects off at once, honestly (Shōjiki: what it turned off is listed).

## Build
Do it in order, one candidate per commit, each leaving the shell working and its suites green: the point in the core,
the mod (`mods/<id>`, a crate only if it needs the daemon), the settings moved (one schema, rule 3; `#[kurashi]`
attributes; the Settings catalogue K173), measurements before/after recorded in docs/BENCH.md. Go as far as you get with
quality; what is left is listed in the brief. Then the Lightweight mode.

## Rules
Owned: the features you move (theme pipeline, frontend components, `kurashi-texture`, `kurashi-theme` exporters,
recorder, desktop, lock faces, cursor), new `mods/*`, schema attributes, `docs/ux/light-core.md`, BENCH.md rows. Parallel
agents: W106 (kit consolidation: `frontend/kit`, `kurashi-mod-kit`, `frontend/test-lib.sh`), W107 (red suites: calendar,
sysmon, terminal, webdock), W109 (a voice mod) — stay out of their paths. `nix develop`; `git add` before nix;
`CARGO_TARGET_DIR=$HOME/.cache/kurashi-agents-target/W108`; branch `feat/w108-light`; conventional commits, **no AI
attribution / Co-Authored-By lines**; sandboxes only; `df -h ~` before suites (several agents run: stop under 25 G).
Report (terse): per candidate — moved or not, the point, the measured saving; the Lightweight mode; suites/check numbers;
proposed decision; backlog rows; branch and last commit.
