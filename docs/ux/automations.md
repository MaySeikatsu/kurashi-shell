# Automations (mod) — UX brief and plan
Status: built (session 37, card W105); `preview = true` until it has run on the user's desk for a while. "Built" at the
end says what differs from this plan.

Asked by the user (session 37): "Plan and build a mod for conditional functions — basically 'if this then that'. When a
specific app gets opened, open another app on a different screen; if app A and app B are open, open app C too; if Steam
is opened/closed → open Discord; if only one app is open on a workspace, resize it to full screen, if another comes,
back to half-half; if a timer gets set, change the background; if Pomodoro is on but the browser isn't open → start
Anki; if the month is November switch theme and wallpaper; if it is night set a different wallpaper; if a specific
Bluetooth device is connected and a specific Wi-Fi is active, do X and load profile Y. … I'd call the mod Automations — it
can come with 1 to 3 presets, not necessarily mine. I think Apple integrated this quite well."

## Job
Let the desk react on its own to what the user does and where they are: an app opens, a device connects, the night
comes, a focus block starts — and the shell does the thing the user would have done by hand, through the same actions a
key bind or the launcher's `>` reaches (rule 12). It must be **honest** (every run is in a log with its cause, a rule that
cannot run says why), **safe** (nothing destructive without asking, no rule can loop the desk into a storm) and **quiet**
(no rule, no work: nothing is followed or woken for a fact no rule names — Ma).

It lives in: the mod's panel (rule list, editor, log), Settings (the rules as a records list, one schema), the launcher
(`> automation <name>` runs one, a key bind can too), the module menu (pause all, open the log). No glance, desk card or
island face by default (see "Variants").

## References (what others do, cited)
- **Apple Shortcuts, personal automations** ([Shortcuts User Guide: personal automation](https://support.apple.com/guide/shortcuts/intro-to-personal-automation-apd690170742/ios)):
  a *trigger* picked from a list — time of day (also sunrise/sunset), alarm, arrive/leave, Wi-Fi joined, Bluetooth
  device connected, app opened/closed, Focus on/off, battery level, charger, NFC — then the actions of a shortcut. The
  one decision the user takes besides what: **"Run Immediately" or "Run After Confirmation"** (a notification to tap),
  and "Notify When Run". There are no conditions on the trigger screen; conditions are `If` actions inside the
  shortcut. What makes it good: the trigger list is *what exists on the phone* (the Wi-Fi networks it knows, the devices
  it paired, the apps installed) — nothing is typed. What is weak: no "undo when it ends" (the user writes a second
  automation), no log beyond a notification, and loops are the user's problem. Since macOS Tahoe 26 the Mac has the
  same automations ([Apple newsroom, June 2025](https://www.apple.com/newsroom/2025/06/macos-tahoe-26-makes-the-mac-more-capable-productive-and-intelligent-than-ever/)).
- **Home Assistant automations** ([basics](https://www.home-assistant.io/docs/automation/basics/),
  [triggers](https://www.home-assistant.io/docs/automation/trigger/), [conditions](https://www.home-assistant.io/docs/automation/condition/),
  [modes](https://www.home-assistant.io/docs/automation/modes/)): the model this brief takes — **trigger · condition ·
  action**. A trigger is an *event* or a *state change* ("from"/"to", "for: 5 min"), conditions are checked at that
  moment (and/or/not, state, numeric, time, sun), actions run in order (delay, wait, choose). **Modes** settle what
  happens when a run is going and the trigger comes again: `single` (ignore, the default, with a warning), `restart`,
  `queued`, `parallel`, `max` — the storm guard. Every run has a **trace**: what triggered it, which condition held,
  which step did what. The editor builds all of it from pickers; YAML is the escape hatch.
- **Tasker** ([profiles](https://tasker.joaoapps.com/userguide/en/profiles.html)): a *profile* is a set of
  **contexts** (app, state, time, day, event, location) that are all true; it has an **enter task** and an optional
  **exit task** — "while Wi-Fi Home is connected: volume up; when it ends: volume back". The exit task is the clean
  answer to "revert when the trigger ends". **MacroDroid** ([macrodroid.com](https://www.macrodroid.com/)): triggers ·
  actions · constraints in three tabs, a *system log* and a *macro log*, and a "loop guard" setting.
- **Samsung Modes and Routines / Android routines** ([Samsung support](https://www.samsung.com/us/support/answer/ANS00086480/)):
  "If" (one or more conditions, *all* or *any*) → "Then"; **"undo the actions when the routine ends"** is a switch per
  routine, and the running ones are listed with a stop button.
- **IFTTT** ([explore](https://ifttt.com/explore), [filter code](https://help.ifttt.com/hc/en-us/articles/360052451954)):
  one trigger, one or more actions, a filter to skip; "Applets" shared as templates. Shows the value of **presets**:
  most users start from someone else's applet.
- **Window rules:** KDE's [KWin rules](https://userbase.kde.org/KWin_Rules) (match by window class/title, then force or
  apply once: desktop, screen, size, …), Hyprland's [window rules](https://wiki.hypr.land/Configuring/Window-Rules/)
  and niri's [window rules](https://github.com/YaLTeR/niri/wiki/Configuration:-Window-Rules) (`open-on-output`,
  `open-on-workspace`, `open-maximized`, `default-column-width`), GNOME's
  [Auto Move Windows](https://extensions.gnome.org/extension/16/auto-move-windows/). They own *where a new window
  goes*; an automation that does the same races the compositor. So: "open app C on screen 2" is a **launch step that
  places what it launched** (it waits for that app's window and moves it), not a rule over every window of the app —
  the compositor's rule stays the place for "always".
- **Quickshell shells** (Caelestia, end-4, DankMaterialShell, Noctalia) and HyprPanel: none ships rules over the shell's
  state (searched their repositories, 2026-11-28); end-4 and DMS have per-app settings, Noctalia a "night" wallpaper
  pair. This would be the first.

## The model (decided)
A **rule** is: **When** (a state of the desk that becomes true) · **Only if** (facts checked at that moment) · **Do**
(steps, in order) · **When it ends** (optional steps, Tasker's exit task) · **Ask first** (Apple's "Run After
Confirmation"). One vocabulary — **facts** — serves When and Only if, so a condition can become a trigger by moving it.

Why "a state that becomes true" and not events: the shell's truth is its documents (rule 1); every fact the user named is
a state of one (an app's window is in `svc.workspaces`, a device in `svc.bluetooth`, a timer in `mod.timer`, the clock
is a state too). A state gives both edges for free: *becomes true* fires Do, *stops being true* fires When it ends. "When
Steam closes" is `not app steam`. "If app A and app B are open" is `app a and app b` — the rule fires when the second one
comes.

### Facts
| Fact | Text form | True when | Reads |
|---|---|---|---|
| An app is open | `app firefox` | a window with that app id is open (any workspace) | `svc.workspaces` |
| An app has the focus | `focused firefox` | the focused window is that app's | `svc.workspaces` |
| Windows on the workspace | `windows = 1` (`<`, `>`, `<=`, `>=`, `!=`) | the focused workspace holds that many windows | `svc.workspaces` |
| A screen is connected | `output HDMI-A-1` | the output is there | `svc.workspaces` |
| Time of day | `time 22:00-07:00` · `time 09:00` | now is in the range (it may wrap midnight) · it is that minute | the clock |
| Night | `night` | the sun is down at the shell's place (`svc.location`) | `svc.location` + the clock |
| Weekday | `weekday mon-fri` · `weekday sat,sun` | today is one of them | the clock |
| Month | `month nov` · `month dec-feb` | this month is one of them | the clock |
| Wi-Fi | `wifi Home` | the primary connection is the Wi-Fi network of that name | `svc.network` |
| Bluetooth | `bluetooth "WH-1000XM4"` | that device is connected | `svc.bluetooth` |
| Battery | `battery < 20` · `charging` | the level · on the charger | `svc.power` |
| A timer runs | `timer` · `pomodoro focus` | a timer is running · a Pomodoro is in that phase and running | `mod.timer` |
| Idle, locked | `idle` · `locked` | the idle stage is past dim · the screen is locked | `svc.idle`, `runtime.lock` |
| Any document value | `doc svc.media:state = playing` | a value of any document (path, `[field=value]`, `[*]`) compares true | the document named |

A fact is negated with `not`; facts join with `and` and `or` (`and` binds first). The sugar rows are written in Rust as
expansions to `doc` facts, so one evaluator answers them all and the editor's catalogue lists them by name. A fact whose
document is not there (the timer mod is off) is **unknown**, not false: the rule is inert with the reason ("needs the
Timer mod") instead of firing its When-it-ends steps.

### Steps
| Step | Text form | Does |
|---|---|---|
| An action | `wallpaper.set {"path": "~/Pictures/night.jpg"}` | any action of the catalogue (below), its arguments checked as the action declares |
| Open an app | `launch org.gnome.Nautilus.desktop on HDMI-A-1` | `launcher.launch`; with `on <output>` (or `workspace <n>`) it waits up to 10 s for that app's new window and moves it there |
| Wait | `wait 5` | seconds (1–600) before the next step |

Steps join with `;`. Arguments may name what the When matched: `{window}` (the window id), `{app}`, `{workspace}`,
`{output}` — "resize *it*". Profiles, themes, wallpapers, do-not-disturb, the night light, focus and close are actions
(`profile.load`, `theme.look.apply`, `wallpaper.set`, `notify.dnd`, `nightlight.toggle`, `window.focus`, …), so the
mod has no special case for any of them.

### Runs, guards, undo
- **Edges only.** A rule fires when When *becomes* true (false or unknown → true) and its Only if holds then. While it
  stays true nothing more happens. When it ends runs on true → false, only after a run that happened (a skipped or
  refused one has nothing to end).
- **At start** (daemon start, mod enabled, rule saved) the last truth of each rule is read from the mod's state file
  (`$XDG_STATE_HOME/kurashi/automations.json`, keyed by the rule's id and its When text): a fact that became true while
  the machine was off fires (November began overnight), one that was already true does not fire again on every
  restart. A new rule starts from its present truth without firing — "Test it" runs it now.
- **One run at a time per rule** (Home Assistant's `single`): a When that comes again while a run is going is dropped and
  logged.
- **Storm guard:** a rule that ran 5 times in 60 s is **held** (`held: storm`) — it runs no more until the user resumes
  it (panel button, `automations.resume`), and the log says so. 5/60 s is the setting `storm` (advanced).
- **Loop guard:** a judgement whose documents moved while a run was going (or within 2 s after it) is that run's
  doing, and carries its chain of rules. A rule that would fire from a chain it is already in — it set itself off,
  directly or through other rules — is refused (`loop`) and logged, and so is a chain deeper than 3. The cost, said
  plainly: a change the user makes in those 2 s is blamed on the run too.
- **Ask first:** a notification "Automation · <name>: <what it will do>" with **Run** and **Not now** (the shell's own
  notification server, so do-not-disturb and the centre apply). No answer in 2 minutes is Not now. The rule's steps run
  on Run; When it ends then runs only if Do ran.
- **What runs without asking** (the action's *class*, from the daemon's policy, never the mod's): `free` (most actions);
  `ask` — power off, reboot, log out, suspend, close a window, clear the clipboard, import a profile: such a rule is always
  asked, its Ask first switch is drawn on and inert with the reason; `never` — switching mods on and off, writing mods,
  rescanning, the test hooks, and the mod's own rule store: refused, shown inert in the editor with the reason, and a rule
  naming one does not run.
- **Pause all:** the setting `paused` (and `automations.pause {on?}`): every rule is inert with `mod-automations.reason.paused`,
  facts are not followed (Ma).

### The log (Shōjiki)
The last 100 runs, newest first, in `mod.automations` (and kept across restarts in the state file): when, which rule,
what started it (`app steam became true`, `asked: Run`, `test`), the outcome (`ran`, `ended`, `skipped: only if`,
`asked`, `declined`, `busy`, `held: storm`, `refused: loop`, `refused: never`, `failed`), and each step with its answer or
its error key. A rule's row in the list shows its last outcome and "ran 3 times today".

## The contract question (decided: K175, drafted below)
K154 says a mod reaches only what its manifest names; an automations mod must reach what the *user's* rules name, which
no manifest can list. Rejected: (a) a wildcard `uses = ["doc:*", "action:*"]` — it makes "declared" mean nothing for any
mod that copies it, and says nothing to the user; (b) the rules' targets written into the manifest — the user's config
would have to edit the mod. Chosen: **a capability the user grants, and a reach the daemon checks per call**:
- **`automate`** — a new capability (`capabilities = ["automate"]`). It is what Settings asks about before the first
  enable ("Automations can run any of the shell's actions that your rules name, and read the state they watch. Switch
  it on?"), as it asks for a host program (MODS.md "Host programs"), and it is listed on the Mods page.
- **`ModCtx::reach()`** hands such a mod a **`Reach`** (refused with `mods.error.not_declared` without the capability):
  `reach.follow(doc)` — any document, read-only, counted as a subscriber while held (exactly `Follow::watch`);
  `reach.call(action, args)` — any registered action **except** the `never` class, arguments checked against the
  action's declaration as always; `reach.catalogue()` — every action with its label, arguments (the declared schema where
  there is one), its mod, and its **class** (`free` · `ask` · `never`), so the editor offers only what exists and draws
  what cannot run with its reason.
- **The policy is the daemon's** (`kurashi_mods::contract::reach_class`): `never` and `ask` are lists of patterns in one
  place, tested; the daemon refuses a `never` call whatever the mod says (`mods.reach.never`). The `ask` class is the
  mod's to honour (the daemon cannot see the user's answer) — the first-party mod does, and `kurashi mod check` names
  every mod with `automate` so a reviewer looks.
- **What does not change:** every other mod's reach; `uses` stays the way to declare a *fixed* dependency (the mod's
  own views read only `mod.automations*`); a host program (K155) cannot hold `automate` in this version (its scope stays
  its `uses`; a later row).

### K175 — the draft for docs/DECISIONS.md (the id the lead gave: K174 went to screen time)
> ## K175 — A mod that reaches what the user's rules name: the capability `automate` and the daemon's reach policy (session 37, W105)
> **A mod's reach can be the user's rules** (W105, docs/ux/automations.md "The contract question"). A mod that declares
> the capability `automate` is handed a `Reach` (`ModCtx::reach`): it follows any document, read-only and counted as a
> subscriber while held (Ma), and calls any registered action with its declared arguments checked — except the
> daemon's `never` class (the mods' own switches and authoring, `profile.import`, the test hooks, the frontend's
> reports), which the daemon refuses (`mods.reach.never`) whatever the mod says. The `ask` class (power off, log out,
> reboot, suspend, close a window, clear the clipboard, record the screen, export a profile) is the mod's to confirm
> with the user before every call; the catalogue (`Reach::catalogue`) carries each action's class, so an editor offers
> only what exists and draws what cannot run with its reason. The policy is one list in `kurashi_mods::contract`
> (`reach_class`), tested. Settings asks before the first enable of a mod with `automate` (as for a host program, K155).
> A host program cannot hold `automate` in this version (`automate_host`). Rejected: a wildcard `uses = ["action:*"]`
> (it would make "declared" mean nothing and tell the user nothing) and rules' targets in the manifest (the user's config
> would edit the mod). Evidence: Apple Shortcuts' personal automations ask per automation ("Run After Confirmation") and
> list a fixed set of triggers; Home Assistant's automation modes and its `max_exceeded` guard; Android routines'
> per-routine undo.
> **Contract.** `kurashi-mod-api`: `ModCtx::reach`, `Reach`, `Reachable`, `ReachClass`, `AUTOMATE`, `REACH_NEVER`, the
> `Hooks` methods `reach_follow`, `reach_call`, `reach_catalogue` (defaults reach nothing). `kurashi-mods`: the
> capability `automate`, `contract::{AUTOMATE, ReachClass, REACH_NEVER, REACH_ASK, reach_class}`, the manifest error
> `automate_host`. kurashid `native.rs`: `Link` implements the reach for a manifest with `automate`. No wire message
> changes (PROTOCOL §6 names the new documents and the refusal; MODS.md "Reach", "Automations").

## Where the rules live (one schema, rule 3)
The mod's records setting `rules` (K38 records): one row per rule, fields `id` (slug, unique), `name`, `enabled` (bool),
`when` (string, required), `only_if` (string), `then` (string, required), `else` (string: When it ends), `ask` (bool).
The facts and steps are the text forms above: a Nix user writes them in `programs.kurashi.settings.mods.automations.rules`,
the generic records editor in Settings shows and edits them as text, and the mod's own editor builds them from pickers
and writes the same text. The mod parses every row into typed rules (`model.rs`) and reports a row it cannot read with
the field and the reason (`problems: [{field, key, at}]`), inert — never guessed. Other settings: `paused` (bool),
`storm` (int, advanced), `ask_timeout` (s, advanced), `log_size` (advanced).

## The editor (the mod's panel)
Three views behind pills: **Rules** · **Log** · **Editor** (opened from a rule or "New rule").
- **Rules** (as Shortcuts lists automations): each rule a row that reads as its sentence — "When **Steam is open**,
  only if **Discord is not open**, do: **open Discord on HDMI-A-1**" — with its name, its state (ready · running · held ·
  inert: <reason> · asks first) and its last run under it, ▶ (run now) and its on/off switch at the end. The row is one
  control: a click or Enter opens it, Space switches it, `t` runs it. Actions are named by their labels (the
  document's `labels`). Empty state: the three presets as cards to tap, each with its sentence and what it is for.
- **Editor** (the large card, K164, while it is open — the list stays a small card): on top the whole rule as one
  sentence with its parts in bold, the name, Ask first and Save · Test it · Delete · Cancel on one line; under it the
  four parts as cards, When and Only if on the left, Do and When it ends on the right (one column when narrow). Each
  card is headed by its word and what it says now ("**When** Steam is open"), its rows, ＋ to add, and its text form
  small at the bottom. A normal rule reads top to bottom without scrolling; a long one scrolls inside the card.
  Pickers open as popups over the card (as Settings' Select): Return, Space or Down opens, the filter line takes the
  keys, Down walks the list, Return picks, Esc closes; a picker of apps, screens, devices or networks also takes what is
  typed ("Use “foot”"). The rows in detail: **When** — a list of fact rows, each a kind picked from the catalogue (the table above, in
  words) and its value picked from what exists *now*: the apps with a window (and the apps the rules already name), the
  outputs, the paired Bluetooth devices, the known Wi-Fi networks, the months and days, the time as two fields; `not`
  per row; and/or for the list. **Only if** — the same. **Do** and **When it ends** — step rows: an action picked from
  the catalogue (grouped by its mod, searchable, `never` drawn inert with the reason), its arguments as the declaration
  types them (a switch, a number, a choice, an output) or one text field per named argument for an undeclared core
  action; "Open an app" with an app and a screen; "Wait" with seconds. **Ask first.** The text form of each part is
  shown under it in small type (what Settings and Nix see). Save, Test it, Delete (asks), Cancel (Esc).
- **Log:** the runs, newest first, each with its cause and steps; a held rule's row has Resume.
- Every control is focusable with the FocusRing and has an accessible name; Tab and Shift+Tab walk the form, Up/Down move
  in a list, Esc goes back a view and then closes. The panel takes the keyboard when opened (`focusTarget`, K171).

## Presets (1–3)
1. **Quiet hours** — When `time 22:00-07:00` → `notify.dnd {"on": true}`; When it ends → `notify.dnd {"on": false}`.
2. **Focus block** — When `pomodoro focus` → `notify.dnd {"on": true}`; When it ends → `notify.dnd {"on": false}`.
3. **Steam brings Discord** — When `app steam` and only if `not app discord` → `launch discord.desktop`.
Presets are added switched off with Ask first on, so nothing happens until the user looked at it.

## States
- **Mod off:** nothing runs; the panel is not there. **Paused:** the list says "Paused" with Resume; every rule inert.
- **No rules:** the presets as the call to action. **A rule inert:** its reason in words — a part it cannot read
  (`problems`), a fact whose document is not there ("needs the Timer mod", "no place set for night"), an action that is
  not there ("needs the Wallpaper mod"), a `never` action.
- **Running:** the row shows the step it is on. **Asking:** "Waiting for your answer". **Held:** Resume.
- **Error of a step:** the run is `failed` at that step with the action's error key; the steps after it do not run.
- **Loading:** the catalogue and the pickers' values come with `mod.automations.editor`, which exists only while the
  editor is open; until its first snapshot the pickers say "Loading".
- Light and dark, every look: kit components and tokens only. **ja**: every string in `i18n/{en,ja}/mod-automations.toml`;
  the text forms stay ASCII (they are config).

## Variants (K72)
`panel:automations` (the editor and log), a `>` command (`automations.run {rule}`), the module menu (pause, log). Skipped:
a glance (nothing to show at a glance that earns bar space; the panel opens from the launcher, the menu and Settings), a
peek, a desk card, an island face (a run is announced by its own action's effect; an ask is a notification), a quick
tile (one could be "Pause automations" — a BACKLOG row).

## Budget (Ma, rule 5)
No rule, or paused: the mod's service follows nothing and has no timer. With rules: it follows exactly the documents
their facts name (the union), and sleeps to the next minute boundary a time fact needs (`time`, `night`, `weekday`,
`month` — never a ticker; the next sunset is computed). The editor's document (catalogue, pickers) exists only while the
editor is open. CPU on a change: one evaluation of the rules that read that document.

## Design questions — and the answers built on (the user did not answer during the card; recommendations taken)
1. *Rules in the config (records, text forms) or in a file of the mod's own?* — **Config**: one schema, provenance,
   profiles and Nix carry them; a file would be a second store. Cost: the text forms are a small grammar.
2. *Fire on the state at start?* — **Only for a fact that became true while off** (the saved truth), so restarts are
   silent and November's theme still applies after a night off.
3. *Undo by snapshot (put back what was) or by exit steps?* — **Exit steps** (Tasker): explicit, shown, and each is an
   action like any other; a snapshot would need every action to describe its own inverse.
4. *Destructive actions?* — **Asked always** (`ask` class), never silently; mod switches **never**.
5. *Window placement (half-half, full width)?* — the compositor adapter has no width or maximize action yet
   (`window.focus`, `window.move`, `window.close` only): asked for as a contract row; the fact `windows = 1` and
   `{window}` are built so the rule is one step once the action exists.
6. *A glance?* — **No** (Kanso); a quick tile "Pause automations" later.

## Definition of done
1. The brief (this file), the decision K175 drafted, the contract change built with tests, fixture, PROTOCOL and MODS.md.
2. `crates/kurashi-mod-automations`: the text forms parsed (and printed back) with errors per field; the facts evaluated
   over fake documents; edges, only-if, exit steps, ask (Run / Not now / timeout), one run at a time, storm and loop
   guards, start-up truth, `{window}` arguments, launch-and-place, the log — each with a test on a paused clock.
3. `mods/automations/`: manifest (`preview = true`, the capability, actions declared, menus, skips), the panel (rules,
   editor, log) with every state, keyboard and a11y, `focusTarget`; `i18n/{en,ja}/mod-automations.toml`.
4. A suite `mods/automations/test/test-automations.sh` (sway sandbox): a rule fires on a window opening and runs an
   action; a rule that triggers itself is held by the storm guard. Shots on nested niri.
5. `just check` green; the clone ratchet does not rise.

## Built (session 37)
As planned, with these differences, each found while building:
- **A debounce of 300 ms** on an edge a document change shows (the clock and the first look count at once). In the sway
  sandbox foot's window was mapped, gone and mapped again while it opened, and the rule ran twice; Home Assistant's
  `for:` is the same idea, kept short and fixed. A flicker shorter than that is no edge (a behaviour test).
- **The loop guard blames by chain**, not "a rule's own changes only move its truth": every judgement whose documents
  moved while a run was going or settling (2 s) carries that run's chain; a rule found in it, or a chain of 3, is
  refused. A rule's own When it ends after its own Do is not a loop (its Do closed the window it matched: that is its
  end). The cause is decided by comparing the documents with the last judgement, so a run's change read before the
  run's own end message is still blamed on it.
- **Polish pass (lead review):** the editor in the large card with the rule as a sentence on top and the parts as
  cards in two columns; the pickers as popups over the card with a filter that also takes a typed value (the separate
  text field under a picker is gone); the rule list as sentences with a switch, the presets as cards to tap; negated
  facts in their own words ("Discord is not open"). `mod.automations` gained `labels` (the label of every action a rule
  or a preset names) and a preset's `parts` and `icon`, so the list reads in words without the editor's catalogue.
  Reviewed on nested niri in dark, light and Japanese (`r2-*` shots).
- **Variants:** the panel opens as a card of its own (`panel_place = centre` by default), from `> automations`, a bind,
  the module menu (its header) and Settings. No glance, peek, desk card, island face or quick tile (`[skips]`).
- **Settings' ask before the first enable** (K175) is a CONTRACT-CHANGE row (870): `settings/` is not the card's.
- Not built, rows asked for: window width/maximize (872), the shown workspace in `svc.workspaces` (873), `config.set`
  (874). Shots: `mods/automations/shots/` (sway suite: `suite-rules`, `suite-editor`; nested niri: `r2-rules-{dark,light,ja}`,
  `r2-editor-{dark,light,ja}`, `r2-editor-dnd-dark`, `r2-editor-ja-dnd`, `r2-picker-dark`, `r2-empty-dark`, `w105-log`).
