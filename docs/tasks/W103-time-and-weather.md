# W103-time-and-weather — the timer, Pomodoro, clock, calendar, Do not disturb and weather, redesigned as one family

**Model:** opus · **Owner of the result:** you (plan, build, test, polish) · **Brief:** `docs/ux/time-and-weather.md`
(yours) · **Decision:** drafted in the brief; the lead files it · **Base:** branch `feat/s37b` (0.7.0).

## The user's words (session 37)
"Timer and Weather redesign … plan it carefully with integration into other components, modularity and clean UI/UX in
mind. Timer, Pomodoro, Clock, Calendar, DND are all somehow related imo. Pomodoro is currently very barebones and not very
pretty. It would be nice if DND could react to calendar events, or pomodoro or similar stuff like that. Voice integration
would also be cool (for now more an idea … rather its own mod). Plan and implement it from start to end … be creative,
think out of the box and don't accept any half-hearted implementations, it should be fun to work with and well
integrated. (For example timer or (day)time, pomodoro could fill the outline of the frame, or the bar's background colour
as if it was ticking around, or fill the bar slowly till the tick is and flash on alarm? Or for specific calendar events
the bar/frame or the bar's module recolours. Same for weather.) Just ideas, be creative."
Earlier: "the timer and weather mods are not peak yet and should get a major update."

## Plan first
The brief: how others do it (macOS Focus and Clock, iOS Focus filters and Live Activities, Android Digital Wellbeing's
Focus mode and Clock, GNOME Clocks/Weather and DND, KDE, Windows Focus sessions, Raycast/Session/Flow/Be Focused
Pomodoro apps, Noctalia/Caelestia/end-4/DMS clocks, weather and pomodoro widgets); then **the family**: what the timer,
Pomodoro, clock, calendar, Do not disturb and weather share and how they talk to each other through actions and
documents (K154: declared `uses`, never names in the core), e.g. a focus session that turns DND on, a calendar event
that does, the Pomodoro's break that the health mod's break respects; **ambient time**: a progress or a tint the shell
draws (the frame's outline filling, the bar's background ticking, a module recolouring, a flash on the alarm) — design
it as a **core point any mod can drive** (e.g. `point:ambient` / a document the frame and bar read: progress 0..1, a
colour role, a pulse), honest (it says what it shows), gated (Ma, motion off, reduced motion), never more than one at a
time or a clear rule for which wins; weather that tints or marks when it matters (rain soon, a storm) without noise.
Voice is a note for a later mod (a BACKLOG proposal), not this card. Every state, keyboard and a11y, light and dark,
multi-output, budgets (docs/BENCH.md), definition of done. Design questions with your recommended answers: build on them.

## Build
Rework the existing mods (`crates/kurashi-mod-timer`, `mods/timer`; `crates/kurashi-mod-weather`, `mods/weather`;
`crates/kurashi-mod-calendar`, `mods/calendar` as far as the family needs) and the core where the brief says (the
ambient point in the frame and bar; DND reacting through an action or a document a mod may drive). Pomodoro gets a real
design (sessions, the cycle drawn, stats, its own place in the family). QML first against fixtures, then wire; review on
nested niri (several looks, light/dark, ja). The health mod (`mods/health`, `crates/kurashi-mod-health`) and the Anki mod
show the current bar for a mod; `kurashi-mod-kit` (texts, notify, http, secret, rng) and `kurashi-mod-api` helpers are to
be used, never copied (K153; the clone ratchet must not rise). A view opened by a bind names its `focusTarget` (K171).
Existing suites of these mods keep passing or are updated where the change is the point (say so); add checks for what
is new.

## Owned paths
`crates/kurashi-mod-timer/**`, `mods/timer/**`, `crates/kurashi-mod-weather/**`, `mods/weather/**`,
`crates/kurashi-mod-calendar/**`, `mods/calendar/**`, their `i18n/{en,ja}/mod-*.toml`, `docs/ux/time-and-weather.md`
(and the old briefs `docs/ux/timer.md`, `weather.md`, `calendar.md` where they change), their fixtures; for the
ambient point and DND: the core files the brief names (frame/bar QML, the notifications service's DND, `kurashi-mod-api`
for a new point) — **contracts**: update fixture + PROTOCOL + draft the decision. Parallel agents: W104 (a screen-time
mod), W105 (an automations mod) and the Anki finish (W101) — do not touch `crates/kurashi-mod-anki`, `mods/anki`,
their new crates or `settings/**` beyond your mods' manifests. Need something else: `docs/CONTRACT-CHANGE.md` row.

## Rules
`nix develop` for every command; `git add` before nix; `CARGO_TARGET_DIR=$HOME/.cache/kurashi-agents-target/W103`;
build only what you need while writing; `just check` once at the end; conventional commits on your branch
`feat/w103-time`, **no AI attribution / Co-Authored-By lines**; sandboxes only; never edit a tree whose suites run;
`df -h ~` before suites (four agents run: stop and report under 25 G).

## Report (terse)
What was built per part; the brief's definition of done item by item; the proposed decision; contract changes; backlog
rows (as table rows); suites/check results with numbers; shot paths; branch and last commit.
