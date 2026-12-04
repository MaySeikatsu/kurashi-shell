# System monitor (mod) — UX brief
Status: built (session 38, card W111 — a rework of W12/W15). The earlier brief (session 5) is folded in; "Built" at the end
says what differs from this plan. The time family's language (`docs/ux/time-and-weather.md`, W110) is the visual model.

## The user's words (session 38)
"Same goes for system monitor, this needs also a major rework." For the whole redesign: "be creative, think out of the box
and don't accept any half-hearted implementations, it should be fun to work with and well integrated … implement them
properly into all other shell functions where it makes sense."

## Job
**Is my machine OK, and if not, what is eating it?** Calm when fine — a glance that reads in a blink and then gets out of
the way —, articulate when not: one place says what is wrong, names the culprit and offers to end it, and the rest of the
shell hears it once (the Island, the frame's edge, one notification), never as a storm.

## What was there (audit on nested niri, 2026-11-29, before W111)
- The glance was a sentence ("CPU 49 % · RAM 51 %"), level glyphs ▲ ■ in text; no visual.
- The panel: 2-column boxed tiles with 1-px sparklines that read as flat lines; the content ran under the card's scroll bar
  (the Pause pill and the Force quit buttons cut at the right edge); "Show cores" a toggle; the processes 8 rows of the
  same name ("Isolated Web Co" × 3) each with End + Force quit pills — noise, and a browser's 40 processes never added up.
- Its own action menu inside the panel (right click), against W82 (the shell draws module menus).
- No desk card, no quick tile (I228), no ambient, no notification, no launcher command but `btop`, no Lightweight mode;
  the face a line of text; the old `theme`/`i18n` props instead of the kit (no Label, Icon, FocusRing).

## How others do it (research 2026-11-29, from the products as they ship)
| Product | What it does | Taken | Not taken |
|---|---|---|---|
| **macOS Activity Monitor** | tabs CPU/Memory/Energy/Disk/Network; memory **pressure** graph (green/yellow/red); per-process; Quit / Force Quit dialog | memory pressure as a first-class figure; Quit vs Force Quit named | the table UI |
| **Stats / iStat Menus** (macOS) | menu-bar items as tiny **charts, rings or bars**; a dropdown with history graphs, top apps, sensors; iStat's rules alert on *sustained* load | **rings in the bar**, the dropdown's order (figures → history → top apps), alerts on sustained load only | per-sensor menus, fan control |
| **Windows 11 Task Manager** | Processes grouped as **Apps / Background**, an app expands to its processes; End task; Performance graphs; efficiency mode | **apps grouped**, a row opens to its processes; End for the app | efficiency mode (a later idea) |
| **Windows 11 widgets / Game Bar Performance** | a small card: CPU/GPU/RAM % with sparklines | the **desk card** | — |
| **GNOME System Monitor / Resources** | Resources groups by **app** (cgroup scope), CPU/memory/GPU per app; End (TERM) vs Kill (KILL) confirmed | **systemd scope** as the app's identity; the signal named | — |
| **KDE Plasma System Monitor** | pages of sensor faces (pie, line, text); applications vs processes; kill dialog names SIGTERM/SIGKILL | the gauge faces; the applications view | page editor |
| **Mission Center** | Apps (by scope) and Processes; per-core graphs; GPU via NVTOP/amdgpu without waking | **per-core bars**; GPU only when awake | — |
| **btop** | everything in a terminal, 2 s default, `k` kills | the **escape hatch** (Open in btop) | — |
| **Caelestia / end-4 / DMS / Noctalia** | bar resource widgets with circular progress, a dashboard card; Noctalia: thresholds that colour only above them, a missing source "unavailable" | **rings**, colour only above a level, never 0 for a missing source | end-4's ungated timer (polls while hidden) |

Nobody tells a **sustained** trouble once across the whole shell. That is the chance: the daemon already knows when a level
*stays* critical (hysteresis), so the Island, the frame's edge and one notification can say it at the same moment, with the
same culprit and the same End.

## The visual language (one with the time family, W110)
- **Icons** are Material Symbols, filled: CPU `memory`, memory `memory_alt`, temperature `device_thermostat`, GPU
  `developer_board`, load `speed`; a level at critical swaps the stat's icon for `priority_high` (never colour alone).
- **Figures** with tabular digits: `42%`, `72°` (the weather's degree), `14 GiB / 31 GiB`, a missing value `—`, never 0.
- **Colour roles**: calm is the family's quiet ink (`secondary`); a level at activity `warning`; critical `error`; the
  verdict's fine mark `tertiary`. Tokens only.
- **Rings** (the kit's `Ring`, shared with the timer, K153) are the glance's and the gauges' form; **hairline meters** and
  the quiet `Fact` (shared with the weather card) carry the secondary figures; no boxes except where something asks to be
  acted on (the culprit, the launcher's question: a faint error tint).

## Design
### The glance (`widget:sysmon`)
- **Rings** (default, `glance = "rings"`): per stat Settings chose, a ring filled to its share with the stat's icon inside,
  its figure beside. **Sparks**: the icon, the last 30 samples, the figure. **Text**: the figures alone, as before.
- Calm while fine; a stat above its activity level takes the warning colour and bold figure, at critical the error colour
  and the `!` icon. A **sustained trouble** tints the widget's ground in the error colour (as the weather widget takes the
  rain colour), so the bar says "look here" once, without motion.
- **Compact** (a crowded bar, B48): the rings alone. **Vertical** (a side bar): per stat its icon, its short figure and
  a 3 px meter of its share (a ring does not read in a 36 px column cell).
- Click: the panel. Middle click: one stat after another, then all. Right click: the shell's module menu (W82) — Pause or
  resume, Trouble watch, Apps by memory, Open in btop; the mod's settings from it.
### The peek (`peek:sysmon`)
The verdict first ("All calm" · "Busy: CPU 92%" · "CPU critical for 2 min · stress-loop (Ghostty)"), the three figures,
the cores (highest and average), memory pressure, the app that uses the most CPU, the interval.
### The panel (`panel:sysmon`, Stage card 460 px and the sidebar section)
Top to bottom, the order of the question:
1. **The verdict** (Hero): a tinted badge and the headline; in trouble the **culprit** box — the app's icon, the program
   ("stress-loop"), its app, how many processes and what they use, **End** and **Force quit** right there (asked first).
   Pause and Settings as icon buttons beside it.
2. **The gauges**: CPU, memory, temperature and the GPU as 60 px rings with the figure inside, the name and a word (the
   cores, the GiB, the sensor, "asleep").
3. **The apps** (what is eating it — in the card's first view at half the screen): grouped by app, the busiest eight by CPU
   or memory (pills), each a row with its icon, name, "46 processes · zen-twilight", a hairline share meter and its
   figures; Return opens it: its processes with an End each, and End / Force quit for the app. The launcher's `> kill`
   question stands on top.
4. **The history**: tabs CPU · Memory · Temperature, 60 samples as an area with the activity (dashed, warning) and
   critical (error) levels drawn across it, "Last 2 min · highest 88%"; under the CPU, every core as a bar (≤ 64).
5. **The quiet facts**: load (of N cores), memory pressure (CPU and IO beside it), swap (zram), disk read/write, network
   down/up, battery (draw, time left) — each only where the machine reports it; "on battery, X draws the most".
6. **The footer**: "Every 2 s · this monitor uses 0.3% of a core · watching for trouble" (the Lightweight mode says so).
### The desk card (`desk:sysmon`, I228)
The verdict line and the three (four, with an awake GPU) gauges with their figures; in trouble the culprit's line. A click
opens the panel. It samples at the monitor's interval only while the desk shows (its loader is gated on that).
### The quick tile (`slot:quick.tiles`, I228)
**Trouble watch**: on while the watch runs; its subtitle what is busy now ("CPU 21% · RAM 40%", or "CPU 95% · stress-loop"),
read from `mod.sysmon.trouble` (10 s cadence) only while quick settings shows it. The arrow opens the monitor. Paused in
Settings: inert with the reason. (A power-profile tile is the core's Power control; not duplicated.)
### The Island (`island-face:sysmon`)
Raised after the level stayed critical for `sustain` (default 30 s); cleared after 10 s under the level less the band (no
flapping). Compact: the kind's ring at error, "CPU 95%", the culprit, "2 min". Vertical: ring over the figure. Expanded:
the Hero (culprit, End, Force quit), the reading's last minutes with the levels, "Open the system monitor". It reads
`mod.sysmon.trouble`, so the face starts no 2 s sampling.
### The frame's edge (`ambient:trouble`, W103)
While a trouble lasts: a **sky** claim (a background condition), role **error**, a mark (no span), label "CPU critical ·
stress-loop (Ghostty)". The rule for which wins is the daemon's (alert > session > schedule > sky, then the newest): a
focus session or another mod's alert comes first, the trouble beats nothing the user started; the Island says it anyway.
Setting `ambient` (on).
### The notification (one, not a storm)
On the raise only, with **End {name}** (SIGTERM to the culprit's processes, the same checks as the list) and **Show**.
Not again for the same kind within 10 minutes. Setting `notify` (on). The job `alerts` listens for the buttons while it is
on (it polls nothing).
### The launcher, binds and `kurashi act` (K154)
| Action | Args | `>` command | What |
|---|---|---|---|
| `sysmon.show` | `sort?` cpu\|mem | `top` | opens the panel (not a toggle: opened only when it is not open) |
| `sysmon.app.ask` | `app` (rest) | `kill` | `> kill fire` — the panel opens on the question for the app whose name or id starts with it; nothing is signalled from the launcher's line |
| `sysmon.app.end` | `app`, `signal?` term\|kill, `program?` | — | ends an app (or its processes that run `program`) as one; refused whole when any is the shell's or another user's |
| `sysmon.process.term` / `.kill` | `pid`, `start` | — | one process, identity re-checked |
| `sysmon.pause` | `paused?` | — | the panel's pause (Settings' `paused` wins) |
| `sysmon.watch` | `on?` | — | the trouble watch (the setting) |
| `sysmon.sort` | `by` | — | the list's sort |
| `sysmon.open_btop` | — | `btop` | btop in the terminal Settings names |
`sysmon.app.end` and `.process.*` should be **ask** class for a mod with `automate` (K175): CONTRACT-CHANGE row (a manifest
cannot declare a class yet; the core list must not name a mod).
### The automations mod's facts
`mod.sysmon.trouble` is a cheap document a rule can hold: `doc mod.sysmon.trouble:trouble.kind = cpu`, `doc
mod.sysmon.trouble:cpu > 90`, `doc mod.sysmon.trouble:temp > 80` (10 s cadence while a rule follows it). Sugar rows
(`trouble`, `cpu > 90`) in the automations catalogue: CONTRACT-CHANGE row (its crate is not this card's).
### The Lightweight mode (W108)
While `lightweight.on` is in effect: the interval is at least 5 s, the watch and `mod.sysmon.trouble` every 30 s; the
footer says "(Lightweight mode)". The glance keeps its form (rings cost nothing between samples).
### Settings
Interval, Paused, Show (stats, ordered), In the bar (rings · sparks · text), sensor, terminal, watch, critical for, the six
levels, Mark the frame's edge, Notify once. The panel's Settings button and the module menu open the page; the page's Open
button opens the panel (K102).

## States
| Part | States |
|---|---|
| Glance | loading `…` · fine · activity (warning, bold) · critical (error, `!`) · sustained trouble (error ground) · paused (dim) · no sensor (`—`, the a11y name says "no sensor") · no figures (`—`) · compact · vertical |
| Panel | loading · fine · busy (who uses most) · trouble (culprit, End, refusal) · paused (by the panel / by Settings, values from before) · unavailable (no /proc) · VM / container (host line) · no sensor (what was searched) · control value (Tctl) · GPU asleep (never sampled) / awake without utilisation · many cores (≤ 64 bars, else the average) · no battery / swap / PSI / net (facts omitted) · the launcher's question (an app; none of that name; one that may not be ended) · ja |
| Apps | loading · empty · a row open · End / Force quit asked · refused (EPERM, the shell's, another user's, gone, changed) |
| Trouble | none · raised (face, edge, one notification) · cleared (face and edge go; the notification stays in the centre) · paused (cleared, nothing measured) · a culprit that may not be ended (its reason instead of End) |

## Keyboard and a11y
The glance is a button ("Open the system monitor: CPU 42%, busy, …"). The panel: Pause, Settings, the sort pills, each app
row (Return opens it; its name says "Firefox: 46 processes, CPU 3%, memory 3.1 GiB"), inside it each process's End (named
"End firefox", or the reason it cannot be), End app / Force quit; a question takes the keyboard on its answer (Return), Tab
reaches Cancel; the history tabs (Left/Right); every gauge, core bar and the chart have a text twin. The face's accessible
name says the kind, the reading, the time and the culprit. Colour is never the only cue (icons swap, figures go bold).

## Motion
None of its own beyond the shell's: rings and charts repaint at the sample interval only while shown (Ma); no blinking,
no animation of the trouble (the tint is steady; the edge is a steady mark).

## Budgets (docs/BENCH.md)
Nothing shown, watch off: no sampling at all (0 wakeups of the mod). Watch on: one sample every 10 s (30 s in Lightweight).
Bar shown: one sample per interval (2 s): ~0.5 ms in release (the footer shows the measured share). Panel open: the process
scan as well (grouping reads each process's cgroup once in its life). The GPU is never woken (`runtime_status` first).

**Measured** (2026-11-29, W111; the debug kurashid alone in a headless sandbox under `strace -f -e openat`, 60 s windows, the
reads of `/proc/stat` counted — one per sample; CPU from the daemon's ticks):
| State | `/proc/stat` reads / 60 s | daemon CPU |
|---|---|---|
| sysmon off | 0 | 0.00 % |
| on, nothing shown, watch off | **0** | 0.00 % |
| watch on | 6 (every 10 s) | 0.07 % |
| a subscriber to `mod.sysmon` (the bar) | 30 (every 2 s) | 0.28 % |
| + a subscriber to `mod.sysmon.trouble` (the face, a tile, a rule) | +6 (every 10 s) | +0.09 % |
The context-switch count of a multi-threaded tokio daemon summed per thread was not reliable across windows (threads come
and go); the reads are the measure of "nothing polls". The panel's footer showed 1.7–3.1 % of a core for the debug build on
a real machine with ~350 processes while the app list was open (the process scan and the grouping).

## Contract notes
`mod.sysmon` gains `glance`, `light`, `cost {sample_ms, scan_ms?, share}`, `trouble.value`, and the culprit `{pid, start,
name, cpu, mem, app, app_name, app_id, app_n, program, n, can_end, end_reason?}`; loses `menu` and `bar_spark`.
`mod.sysmon.procs` gains `apps [{id, name, icon, n, cpu?, mem, mem_bytes, can_end, end_reason?, members [row]}]` and
`ask` (`{query, id?, name?, n?, can_end?, end_reason?}` or null). New `mod.sysmon.trouble {available, loading, paused,
watching, trouble|null, cpu, mem, temp}`. All are the mod's own documents (no core contract changes). Group keys:
`app:<id>` (systemd scope `app[-<launcher>]-<id>[-<n>].scope`/`@.service`), `svc:<name>` (a user service),
`prog:<program>` (no scope).

## Definition of done
- [x] Glance: rings / sparks / text; horizontal, compact, vertical; levels with icon swap; trouble ground; paused.
- [x] Peek: verdict first, figures, cores, pressure, top app, interval.
- [x] Panel (Stage card and sidebar section): verdict + culprit End, gauges, apps grouped with End / Force quit, history
      with levels and cores, facts, footer with the monitor's own cost; every state above.
- [x] Desk card; quick tile (trouble watch); Island face + expanded with End.
- [x] Frame's edge (`ambient:trouble`), one notification with End and Show (cooldown), each behind its setting.
- [x] Actions declared with typed args; `> top`, `> kill <app>` (asked in the panel), `> btop`; module menu rows (W82).
- [x] Lightweight mode stretches the intervals; `mod.sysmon.trouble` for rules.
- [x] Unit tests: grouping by scope, ask matching, app End (incl. the shell refused), culprit by program, edge and one
      notification, settings off = face only; the states suite updated.
- [x] Nested niri review: sekai and material, light and dark, en and ja; a real sustained load (busy loops) ended by End.

## Built
- The panel's card is 460 px; the apps come before the history so they stand in the first view at the default card
  height (half the screen).
- Sustained trouble on the edge is a `sky` mark, not an `alert` pulse (calm: the Island is the loud one).
- **The culprit is a program, not a process**: the app that weighs most, then the program in it that does, then its busiest
  process for the pid (six busy loops are "stress-loop, 6 processes", ended as one through `sysmon.app.end {app,
  program}`). Seen on nested niri: six loops spawned in the sandbox, the face, the edge and the panel named them, End in
  the Island's expanded face ended all six (SIGTERM), the trouble then named the next culprit (another shell's
  Quickshell, its End refused with the reason).
- **The vertical glance** is icon, figure and a 3 px meter per stat (a ring did not draw in the bar's column cell).
- **The Alert box** (`qml/Alert.qml`) is the one box the monitor draws: the culprit, the launcher's question.
- An app's open process list updates in place (a refresh every 2 s must not rebuild the End that holds the keys).
- **A widget missing from the bar, explained:** twice the bar showed no sysmon widget — both times after a test replaced
  `config.toml` while the session state kept K179's placement record (`$XDG_STATE_HOME/kurashi/mod-widgets.json`): the
  daemon had placed the widget once, the new file dropped it, and the record said it was placed. Not the monitor's nor the
  bar's fault; the states suite starts each state with a fresh state dir (and the lead's `write_config` clears the record),
  and its trouble state also runs the watch, so the trouble is measured whatever the bar draws.
- **Not built (BACKLOG):** sugar facts in the automations catalogue; an `ask` class a manifest can declare; per-app GPU;
  disk usage per mount; network per interface; history export; an "efficiency" (renice) action.
