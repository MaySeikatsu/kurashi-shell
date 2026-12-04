# Time and weather — the timer, Pomodoro, clock, calendar, Do not disturb and weather as one family
Status: built (session 37, card W103). Supersedes the "Later" lists of `timer.md`, `weather.md` and `calendar.md` where
they meet; those briefs stay the reference for each mod's own views. "Built" at the end says what differs from this plan.

The user (session 37): "Timer, Pomodoro, Clock, Calendar, DND are all somehow related … Pomodoro is currently very
barebones and not very pretty. It would be nice if DND could react to calendar events, or pomodoro … timer or (day)time,
pomodoro could fill the outline of the frame, or the bar's background colour as if it was ticking around, or fill the bar
slowly till the tick is and flash on alarm? Or for specific calendar events the bar/frame or the bar's module recolours.
Same for weather."

## Job
Time is something the desk *shows*, not something the user goes to look at. A focus session, a tea timer, the next
meeting and the rain that is coming all have a **moment** and a **mood**: the shell carries both quietly in its own
material — the frame's edge fills as the session runs, notifications hold their breath while it does, the edge flashes
once when it ends — and every one of those effects says, where the user looks, what it is and who asked for it.

## How others do it (research 2026-11-28)
| Product | What it does | Taken | Not taken |
|---|---|---|---|
| **macOS Focus** (Ventura+) | Named focuses (Work, Sleep); scheduled by time, place or app; *Focus filters* change apps per focus; the menu bar shows the moon, Control Centre says which focus and until when; "Share Focus status" tells others | DND as a state with a **named reason and an end**; one place that says which focus holds it | per-app filters, sharing |
| **iOS Live Activities / Dynamic Island** | a running timer lives in the island: compact ring + time, expanded controls; ends with a haptic + banner | (already ours, K24 faces) the ring-and-time compact form; a single end signal | — |
| **Windows 11 Focus sessions** (Clock app) | a focus session is a timer + DND + taskbar badges off; breaks optional; daily goal and streak; "Focus until" from the taskbar flyout | **daily goal and streak**, DND tied to the session, "start a session in one click from the clock" | Spotify / To Do coupling |
| **Android Digital Wellbeing / Focus mode** | a schedule or a one-tap mode that pauses chosen apps; "take a break" for 5/15/30 min | the *let through* (waive) of a hold for a moment | pausing apps |
| **GNOME** Clocks, Weather, DND | Clocks: timers, alarms, stopwatch, world clocks; Weather: hourly + days; DND a plain switch in the date menu | named timers, the "+1 min", the end as a notification | — |
| **KDE Plasma** | Timer plasmoid with presets; Notifications "Do not disturb until…" incl. "while a screen is shared"; Weather Report plasmoid with warnings | DND until a time (ours already), DND *for a reason* (screen sharing is K168's) | — |
| **Raycast Focus**, **Session**, **Flow**, **Be Focused** | an **intent** typed before the session ("Write the report"); the cycle drawn as segments; stats by day/week and by intent; menu-bar ring + time; "+5 min"; blocks distracting apps; Session: a categorised log | the **intent**, the **cycle drawn**, **stats by day, week and intent**, a menu-bar progress that changes colour by phase | app blocking (a later mod), cloud sync |
| **Noctalia / Caelestia / end-4 / DMS** | Pomodoro widgets in the bar (a ring + mm:ss, colour by phase); end-4's sidebar Pomodoro; DMS/Noctalia clocks with calendar dots and weather in the clock popup | phase colours on the glance; weather in the clock's card (ours, weather.md) | — |
| **Ambient progress in the chrome** | macOS Stage-light experiments, browser tab loading bars, Windows taskbar progress (an app's icon fills green, red on error) | progress drawn **in the chrome itself**, at a glance, without text | — |

Nobody draws a *running session in the screen's frame*; Windows' taskbar progress is the nearest — the chrome itself
fills. That is the shell's chance: kurashi's frame and bars are one material (K71), so a session can tick round them.

## The family and how it talks (K154: every link a declared `uses` or a core point; the core names no mod)
```
                 ┌──────────── svc.ambient (core point `ambient:`) ────────────┐
 timer ──session/alert──▶│ one wins: alert > session > schedule > sky; ties: newest │──▶ frame edge, bar edge/fill,
 calendar ─schedule─────▶│ (the others listed, so the peek can say what waits)      │    clock peek ("the edge shows …")
 weather ──sky──────────▶└───────────────────────────────────────────────────────────┘
 timer ──focus hold────▶ svc.notifications (core point `quiet:`): DND in effect = the user's switch ∨ a hold not waived
 calendar ─event hold──▶   holds listed by name and end; the Focus tile and page say who holds it; "Let through" waives
 health ◀── reads svc.notifications `dnd` (its nudges already wait while DND is on: a focus session silences them too)
 timer ◀── doc:mod.calendar? (optional): "Focus until Standup · 14:00" in the panel
```
- **Timer** (countdowns, Pomodoro, focus blocks): starts sessions; holds quiet while a focus runs (setting, on);
  drives the ambient (session while running, alert on the end, the workday's arc as sky when set).
- **Calendar**: holds quiet during busy events (setting, off — a meeting on a calendar is not always one at the desk);
  drives the ambient: an event soon fills towards its start, an event now runs through it (schedule).
- **Weather**: drives the ambient only when it matters: rain within the hour (sky, filling to the onset) or a
  thunderstorm in the next hours (sky, a warning mark). Nothing for fair weather (Ma: no noise).
- **Clock** (core): its peek says what the edge shows; the clock card keeps the calendar's agenda and the weather aside.
- **DND** (core, notifications): a user switch plus named holds; one truth, shown in the Focus tile, the Focus page and
  the notification centre's header.
- **Health** (not changed here): reads DND already — a focus silences its nudges. Proposed: a Pomodoro break counts as
  the break it asks for (BACKLOG row, `uses = ["doc:mod.timer?"]`).
- **Voice** (later, its own mod): "start a 25-minute focus", "how long is left" — the actions above are its vocabulary
  (BACKLOG proposal).

## Ambient time — the core point
**What:** a mod hands the core one *ambient claim* through `ModCtx::ambient(name)` (manifest `ambient:<name>`, a feed
point). The daemon arbitrates and publishes `svc.ambient`; the frame and the bars draw the winner in the shell's own
material; the clock peek names it.

**Claim** (`kurashi_mod_api::Ambient`): `level` (`alert` | `session` | `schedule` | `sky`), `role` (`accent` |
`secondary` | `tertiary` | `warning` | `error` — theme tokens, never a colour), `label` (the user's language: what it
shows, "Focus · Write the report"), `icon` (Material Symbols), and one of: a running span `start_ms`/`end_ms` (the edge
fills with the elapsed share; views interpolate), a fixed `value` 0..1, or neither (a mark: the whole edge, faint).
`pulse` flashes it (an alert); `until_ms` ends it by itself.

**Rules (the daemon's, never a mod's):**
1. **One at a time.** The winner is the highest level, then the newest. The others are listed (`others`) so the peek
   can say "then: Rain in 20 min".
2. **Alerts are short.** An `alert` must carry `until_ms` and is cut to 60 s from its raise; a mod cannot keep the edge
   flashing.
3. **Honest.** `label` is required; `svc.ambient` names the mod (`by`); the clock's peek reads "The edge shows: Focus ·
   12 min left (Timer)". A claim of a mod that is switched off goes with it.
4. **Ma.** No claim: nothing is drawn, no timer runs. A running span repaints at most once a second and only as often as
   one device pixel of the edge changes (a 4-hour meeting on a 7000 px outline: every 2 s). The pulse runs only during
   the alert; with motion off (or reduced) it is a steady highlight, never a flash.
5. **The user decides the surface:** `clock.ambient` = `edge` (default: the frame's inner edge while the frame is on —
   round the whole window cut, from 12 o'clock clockwise; else a line along each bar's inner edge), `fill` (the bar's
   background fills behind its modules — the user's "fill the bar till the tick is"), `off`. `clock.ambient_width`
   (advanced, 1–6 px, default 3). Each mod has its own switch for whether it drives the ambient at all.

**Multi-output:** every output draws the winner (one document); a bar or strip that is hidden draws nothing.
**Light/dark, looks:** the role's token in the current palette; the stroke sits on the band (outside the cut), over the
frame's own rule, so line chrome, pens and glows keep their outline underneath.

## Do not disturb — holds (core point `quiet:`)
`ModCtx::quiet(name)` → `QuietHandle::hold(label, until_ms?)` / `release()`. The notification server keeps the
user's switch (`dnd_own`) and the holds; **`dnd` is the value in effect** (the switch or any hold that is not waived),
which is what every reader means (the toasts, the health mod's nudges). `held_by: [{by, label, until?, waived?}]` lists
them. `notify.dnd {on: false}` turns the switch off **and waives the holds there are now** ("Let notifications
through"); a hold that comes back with a new label or end (the next focus round) counts again. A mod switched off
releases its holds. Forced `notifications.dnd` (K66) still wins over everything.

## Pomodoro, designed (timer mod)
- **Intent.** "What are you focusing on?" before the start (optional, Enter starts); it is the session's label, its
  notification title, the ambient label and a row in the stats.
- **The cycle drawn.** A segmented track: focus · break · focus · … · long break, the segment widths in proportion to
  their minutes, done segments filled, the current one filling, the long break wider and tinted. Round "2 of 4".
- **The ring.** Large (the panel 132 px, the desk card 112 px), phase-coloured (focus accent, break tertiary), the time
  in the middle, the phase and intent under it; paused dims it and says "Paused".
- **Controls.** Pause/resume, +5 min (focus) / skip break, next phase, stop; Space pauses; the notice's buttons as before.
- **Focus blocks.** One focus without breaks: "Focus 50 min", and — with the calendar on — "Focus until Standup ·
  14:00" when the next timed event is 15 min to 4 h away. Holds quiet and drives the ambient like a Pomodoro's focus.
- **Stats** (`stats` in `mod.timer`, from a log of completed focus phases kept 60 days): today (sessions, minutes) against
  the **daily goal** (dots, default 8), the **streak** (days in a row with a completed focus), the **week** (seven bars,
  today highlighted), **by intent** this week (top three). Completed = ran to its end; a skipped focus is not counted.
- **Quiet.** `focus_quiet` (on): DND is held "Focus · Write the report" until the focus ends; the break lets
  notifications through again (what came during the focus is in the centre). The panel says "Notifications held".
- **Workday arc** (`workday`, e.g. `09:00-17:30`, empty = off): the day's span as a faint sky claim — the frame fills as
  the workday passes; nothing outside it.

## Calendar (as far as the family needs)
- `ambient` (on): from `ambient_minutes` (10) before a timed event its start fills the edge (schedule, tertiary,
  "Standup in 10 min"); at the start a short alert ("Standup now", 15 s); during the event it runs through it
  (schedule, secondary, "Standup · until 11:00"). All-day events never claim.
- `quiet` (`off` | `busy` | `all`, default `off`): hold DND during timed events — `busy` skips events marked free
  (`TRANSP:TRANSPARENT`). Label "In Standup", until its end.
- One job (`job:moments`) wakes at the next boundary only; it says it is idle when both are off or no calendar is set.

## Weather (as far as the family needs)
- `ambient` (on; works with `rain_alerts`, which runs the watch): rain within the hour → sky claim, secondary,
  filling from the moment it is seen to the onset, "Rain in 15 min · light"; it goes when the rain starts. A
  thunderstorm (WMO 95–99) in the next 3 h → sky, warning mark, "Thunderstorm from 16:00". Nothing else.

## States
| Part | States |
|---|---|
| Ambient | none (nothing drawn) · running span · fixed value · mark · alert pulsing · alert under reduced motion (steady) · `clock.ambient = off` (nothing, the peek still names the claim with "(not shown)") · frame off (bar lines) · bar hidden (nothing on that edge) · several outputs · a claim whose mod goes off (gone at once) |
| DND | off · on (own) · on until a time · held (one or more, with names and ends) · held and waived ("Let through") · forced (inert, K66) · server not running |
| Pomodoro | idle (intent field, cycle preview, stats) · focus running / paused · break · long break · ended waiting (auto-advance off) · several timers (a countdown beside a Pomodoro) · after a restart (state file) · ja |
| Stats | no history ("Your first focus starts the count") · today only · goal met (dots full, a quiet "Goal met") · streak 0/1/n |
| Calendar moments | no calendar · no event soon · event soon · event now · back-to-back events · all-day only |
| Weather | no place · rain alerts off (ambient inert, help says why) · dry · rain soon · raining · storm ahead · stale data (no claim from data older than two refreshes) |

## Keyboard and a11y
The panel: Tab through the intent field (it is the `focusTarget`, K171), Start, the focus-block chips, the presets, the
custom length, each timer's buttons; Space pauses the focused timer; every control has its accessible name with the
values ("Focus, round 2 of 4, 12 minutes left"). The ambient is decoration with a text twin: the clock's peek line and
the source mod's own glance say the same; colour is never the only cue (the label names the phase).

## Budgets (docs/BENCH.md)
Idle (no claim, no timer): 0 frames, 0 daemon wakeups beyond today's. A running session: ≤ 1 repaint/s of the frame's
edge pieces and the bar's line (each a few hundred px²), the daemon wakes at the session's ends only. Calendar moments:
one wake per event boundary. Weather: no request of its own (the rain watch's).

## Design questions (recommended answers, built on)
1. *Elapsed or remaining?* — **Elapsed** fills the edge ("fill till the tick is"); the ring in the panel drains
   (remaining) as before, because a ring is read as "what is left" (iOS, Windows).
2. *Which wins?* — the level rule above; the user can switch a mod's claim off on its page.
3. *DND default for a focus?* — **on** (the mod is off by default; turning it on and starting a focus is the consent,
   and the hold is named everywhere). For calendar events **off**.
4. *A paused session on the edge?* — **nothing**: a paused timer holds no edge and no DND (honest: nothing runs).
5. *Where is the ambient explained?* — the clock's peek (the time family's place) and the source's glance.
6. *Should a mod pick a colour?* — no: five roles from the theme; a calendar's own colour stays in its agenda.
7. *Voice?* — a later mod over these actions (BACKLOG).

## Definition of done
- [x] `ambient:` and `quiet:` points: API, registry, daemon arbitration, `svc.ambient`, holds in `svc.notifications`;
      fixtures, PROTOCOL, MODS table; unit tests for the rules (level order, newest wins, alert cut, expiry, disable).
- [x] Frame edge (ring round the cut), bar line, bar fill, pulse, reduced motion; shots on nested niri (washi light and
      dark, another look, ja), frame on and off.
- [x] Focus tile and page say who holds DND and until when; "Let through" waives.
- [x] Pomodoro: intent, cycle track, big ring, focus blocks (incl. "until the next event"), stats with goal and streak;
      the glance tints by phase; desk card; face; peek.
- [x] Timer holds quiet during focus and drives the ambient; calendar's moments job (ambient + quiet); weather's rain and
      storm claims; each behind its own setting.
- [x] `cargo nextest` of the three mods and the touched core crates green; the timer suite updated (new checks for
      the ambient and the hold); `just check`.

## Proposed decision (the lead files it with a K-id)
**Ambient time and do-not-disturb holds are core points a mod feeds, never mods the core names (W103).** Two feed points:
`ambient:<name>` (`ModCtx::ambient` → `svc.ambient`: one claim shown, chosen by the daemon — level `alert` > `session` >
`schedule` > `sky`, then the newest; roles are theme tokens; alerts are cut to 60 s; claims and holds leave with their
mod) and `quiet:<name>` (`ModCtx::quiet` → `svc.notifications` `held_by`, `dnd` = the value in effect, `dnd_own` = the
user's switch; "Let through" waives the holds there are now until they change; a forced `notifications.dnd` holds alone).
The frame's strips and the carrying bars draw the claim as a ring round the window cut (from 12 o'clock, on the band),
bars without a frame as a line along their inner edge, or the bar's ground fills (`clock.ambient` = `edge` | `fill` |
`off`, `clock.ambient_width`); the clock's peek is its text twin. Why: the user asked for time that "fills the outline of
the frame … and flashes on alarm" and for DND that reacts to a Pomodoro or an event; the arbitration must be the
daemon's (Shōjiki, one truth), the drawing the shell's (rule 4), and a mod's own switch decides whether it takes part
(K154). Rejected: mods calling `notify.dnd` (it would turn the user's own DND off at the end), a mod-chosen priority
number (every mod would shout), a full-screen overlay surface (a 4K buffer for a 2 px line; the strips and bars already
cover the band).

## Built
As planned, with these differences and notes (session 37, W103):
- **The clock's peek is not served yet** (CONTRACT-CHANGE row 550: `clock:main`), so the edge's text twin stands in the
  clock's card (the island's clock face expanded, under the date: "On the edge: Focus · Report (Timer) · Then: Standup at
  10:30"); the peek's lines are written too and show once row 550 is taken.
- **Line width 3 px by default** (2 read as a hairline at 1080p on nested niri); an alert draws half as thick again.
- **`fill` on a bar whose strip is clear** (its groups float: sekai and other lifted looks) has no ground to fill: the
  line along the inner edge stands in for it.
- **The calendar's job** wakes at the next boundary, at a refresh, at midnight and — while it has work — at least every
  15 minutes (a calendar file edited while no view watches it); a file change seen by the service wakes it at once.
- **Workday arc** is in the timer (`workday`, advanced), not a separate clock mod.
- **Not built (BACKLOG):** the health mod treating a Pomodoro break as its break; voice; per-output choice of where the
  ambient shows; a calendar's own colour on the edge; the stopwatch and alarms at a clock time.

Shots (nested niri, 1920×1080): `target/w103-review/out/shots/` — `full-*`, `panel-*` (washi light, washi dark, sekai
fill, no frame, ja), `fill40`, `top`, `corner`, `end-*` (the alert), `quick-*` (the Focus tile naming its hold),
`clockcard*`, `line-noframe`, `fill-sekai`, `calendar-soon`; the sway suite's in `mods/timer/shots/`.

## W110: the family audited and finished (session 38)
The user: "What did you do to the weather and calendar? It looks even worse than before" — W103 built the backend and
left the cards; and "further ideas for timer/pomodoro, calendar events and so on haven't been integrated as planned …
please finish this up too". Every idea of W103's request, looked at on nested niri (tools/bench/niri-sandbox.sh; washi,
sekai, material; light and dark; en and ja; shots in the W110 report):

| The user's idea | State after W110 | Seen |
|---|---|---|
| A timer / Pomodoro / focus fills the outline of the frame as it ticks | `clock.ambient = edge`, frame on: the ring round the window cut fills from 12 o'clock | yes (washi, frame on, a 2-min focus at half) |
| … or the bar's background as if ticking | `clock.ambient = fill`: the bar's ground fills | yes (washi, a third of a focus) |
| … a line where there is no frame | the bar's inner edge (sekai's floating groups, washi without frame) | yes |
| Flash on the alarm | the end's alert claim (accent, pulse; steady under reduced motion), cut to 60 s | yes (a 3-s tea timer) |
| For specific calendar events the bar/frame recolours | the event's span on the edge (schedule claim); "On the edge: Team sync · until 18:09 (Calendar)" in the clock card | yes |
| … or the bar's module recolours | **new (W110)**: the calendar widget's ground takes the event's colour within the soon window, filling to the start, and while it runs | yes |
| Same for weather | the sky claim (rain within the hour fills to its onset; a storm marks); **new**: the weather widget's ground tints rain/warning and its icon becomes the umbrella/storm; the peek names the storm | yes |
| DND reacts to calendar events | `mods.calendar.quiet = busy|all` holds DND "In Team sync" until the event's end; the Focus tile says so | yes |
| … and to the Pomodoro / focus | `focus_quiet` (on) holds DND during a focus; the panel says "Notifications held" | yes |
| A Pomodoro break counts as the health mod's break (I654) | **new**: the health mod follows `mod.timer` (`uses doc:mod.timer?`) while breaks are on; a running short/long break counts as the break taken | unit test (no niri view: a nudge is a notification an hour away) |
| Timer, Pomodoro, focus from the launcher, binds, `kurashi act`, voice | `> timer`, `> pomodoro`, `> focus`, `> stop timers` (K154); every action bindable; the voice mod's grammar starts timers, Pomodoros and focus blocks | launcher rows by manifest; voice by its own suite |
| Calendar events reachable | **new**: `calendar.open` ("Show the agenda", `> agenda`, bindable, voice through the catalogue) opens the clock card on its agenda | yes (`kurashi act calendar.open`) |
| Quick tiles | the timer's tile; the Focus tile names its holds; a calendar has nothing to switch (its skip) | yes (Focus "In Team sync") |
| Weather on the lock screen | **not built**: no lock face hosts `lock.aside` (CONTRACT-CHANGE row 886) | — |
| Voice as its own mod | the voice mod exists (W109); `calendar.add` waits on CONTRACT-CHANGE row 884 (the calendar stays read-only in v1) | — |

**Day marks (the user's decision, session 38):** the calendar's events always; every other mod's marks off by default,
switched by its own `daymarks` setting (in the clock card's tune pills and on its Settings page); a legend under the
month names each mark that is on, from the label its contribution declares. Contract: MODS.md "Day marks".
