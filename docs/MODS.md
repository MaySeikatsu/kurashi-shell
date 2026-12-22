# Mods

Everything beyond the core is a **mod** — first-party ones included. Core = daemon, surface
manager, theming, bars + core widgets, Island + core faces, notifications, launcher, OSD, lock,
session menu, Settings.

## Manifest (`mods/<id>/mod.toml`)
```toml
id = "media"
name = "Media"            # i18n key fallback
description = "mods.media.description"   # optional; i18n key or plain text, shown under the name
version = "0.1.0"
tier = "native"           # native (first-party, renderer components) | portable (v0.3)
kurashi = ">=0.1"
provides = ["widget:media", "island-face:media", "panel:media", "service:mpris", "action:media.*"]
capabilities = ["dbus:session", "network"]   # declared, shown in Settings
cost = "low"                                   # resource hint shown in the Mods page
preview = true                                 # optional (K170): work in progress — a chip on the Mods page; the description says what

[[setting]]
key = "show_art"
type = "bool"
default = true
label = "mods.media.show_art"   # i18n key

[[setting]]
key = "seek_step"
type = "int"
default = 5
range = [1, 60]
unit = "s"

[[setting]]                    # options from a source (I9, K28): a core one or a mod's `choices:<source>`
key = "backend"
type = "string"
default = "awww"
choices_from = "wallpaper.backends"   # string settings only; exclusive with `choices`

[[setting]]                    # an ordered pick from fixed choices (I26): a list of members, each once
key = "show"
type = "list"
default = ["cpu", "mem"]
choices = ["cpu", "mem", "temp", "load"]   # a pick list; without `choices` it is a free list (I54)

[[setting]]                    # K189: a card of its own, and shown once the setting it waits for calls for it
key = "sustain"
type = "int"
default = 30
section = "mods.media.section.watch"         # i18n key or plain text; without one the row stands in General
requires = { key = "watch", eq = true }      # or `ne`: a `bool`, `int`, `enum` or `string` setting of this mod
```
**Order and cards (K189).** Rows stand in the manifest's order, what is changed often first; cards in the order their first row
appears. `requires` is for a setting that has *no effect* until the other one has that value: it is then inert with its reason,
and Settings folds it into the row it waits for, so give both the same `section`.

Settings are ordinary config keys `mods.<id>.<key>` (K22): they live in the user config under
`[mods.<id>]`, travel with provenance like core keys, get one settings page per enabled mod
("Mods › <name>"), and profiles snapshot them in the `mods.<id>` section. A disabled mod keeps its
values; they are reported inert with `reason: "mods.disabled"`.

**Setting types:** `bool`, `int` (`range`, `unit`), `float` (`range`), `string` (`choices_from` for a
dropdown from a source), `enum` (`choices`, one of them), `color` (`#rrggbb[aa]`), `list` (a string list
of `choices`, in the order picked; a default lists members once each, and a member outside the choices
is refused by the validator; without `choices` and `choices_from` a free list of strings the user types, added,
removed and reordered in Settings — `unit = "path"` requires absolute or `~` entries, and an old `:`-joined string is
read as the list, I54/row 385), `records` (row 89, K38: a list of tables whose fields the manifest declares, below).

**Records** (`type = "records"`): `default` is an array of tables (usually `[]`); optional `unique = "<field>"` (no two
rows share that field's value) and `item_label = "<field>"` (what a row shows in Settings; the first string field
otherwise). Each `[[setting.field]]` has `key`, `type` (`string` · `url` · `enum` · `bool` · `int`), optional `label`
(i18n key), `required` (default false), `default` (required unless `required = true`), and per type: `pattern = "slug"`
(string: `[a-z0-9-]`, 1..32), `schemes = [...]` (url: absolute, one of these schemes), `choices` (enum), `range` (int).
The value is a TOML array of tables in the config and a JSON array of objects in documents and `cfg.*`, every field
present (absent optional fields take their defaults; unknown fields are refused). Errors name the row and field:
`mods.<id>.<key>[<n>].<field>`. Settings shows a records editor (rows with `item_label`; add, edit in a form of the
fields' controls, move up/down, remove), and every change is one `apply set` of the whole list. A mod with an editor of
its own (pickers, a sentence) names it with `editor = "<id>.<verb>"` (an action of the mod; the list needs `unique`):
Settings' Add calls it with `{new: true}`, a row's Edit with `{rule: <the unique field's value>}`, and the field form
stays as "Edit as text" (session 38; the automations mod's `automations.open`). Nix sets the list like
any key (the `nix` layer, K15). Example (the web dock's pins):
```toml
[[setting]]
key = "pins"
type = "records"
default = []
unique = "id"
item_label = "title"
  [[setting.field]]
  key = "id"
  type = "string"
  required = true
  pattern = "slug"
  [[setting.field]]
  key = "target"
  type = "url"
  required = true
  schemes = ["https", "http", "file", "mod"]
  [[setting.field]]
  key = "view"
  type = "enum"
  choices = ["default", "mobile", "desktop"]
  default = "default"
```

**Capabilities** (declared, shown in Settings, checked by the validator): `dbus:session`, `dbus:system`,
`network`, `audio`, `notifications`, `fs:scoped` (the mod's own state folders), `fs:read` (system files,
e.g. `/proc` and `/sys` for the figures), `proc:signal` (signals a process of the user), `exec:<binary>`
(runs one program, named by its file name: `exec:awww`), `secrets`, `automate` (K175: reaches the documents and
actions the user's own rules name, below "Reach"). The bare `exec` predates the named form and stays valid until the
manifests move to `exec:<binary>`. Anything else is `capability_unknown`.

## Integration contract (K154)
A mod is a guest. Its manifest says three things, and nothing about it works outside them.

| Relation | Manifest | Means | Held by |
|---|---|---|---|
| **provides** | `provides = ["widget:timer", "slot:quick.tiles", …]` | what it contributes to extension points | the validator: an unknown point is refused; a registration the manifest lacks is refused at enable |
| **uses** | `uses = ["doc:svc.media", "action:island.expand", "action:terminal.run?", "intent:theme.colors.scheme"]` | the documents it reads, the actions it calls and the intents it sends (a core setting it writes) beyond its own — a core service's or another mod's; `?` = it works without | `kurashi mod check` (the mod's QML and crate name nothing else); `ModCtx::follow` / `ModCtx::call`; a host's scope |
| **points** | `points = ["sessions.open_in"]` | extension points it opens; another mod fills one with `slot:sessions.open_in` | the validator, across manifests |

A mod's own strings: `provides = ["i18n"]` and `i18n/<locale>.toml` in its folder (the locale's over `en`), keys under
`mod-<id>.` or `mods.<id>.` only — a mod names its own copy, never the shell's. The bundled mods' copy lives in the
shell's `i18n/{en,ja}/mod-<id>.toml`.

Every mod may use the **base set** without naming it: the documents `theme`, `i18n`, `mods`, `config`, `runtime.slots`,
`runtime.ui`, `runtime.layout` and the actions `mod.panel.open`, `settings.open`, `ui.close`, `ui.keep`. Its own
documents (`mod.<id>`, `mod.<id>.*`) and actions (`<id>.*`) need no entry. A required use that is not there (the other mod
is off, the service unavailable) makes the mod **inert with its reason** (`mods.uses.missing`, naming it); an optional one
is the mod's to handle. The core never names a mod (K28): what the core needs from one is a point the mod fills.

**Extension points** are one registry (`kurashi_mods::points::POINTS`: id, kind, what the host hands the contribution,
where it shows). The validator, `runtime.slots`, the table below and the Mod Editor's checklist are generated from it; a
test holds the shell's `SlotHost { slot: … }` names to it.

<!-- points:begin (generated by `kurashi mod points --markdown`; `cargo test -p kurashi-mods` checks it) -->
| Point | Kind | A manifest fills it with | Where, and what it is handed |
|---|---|---|---|
| `glance` · | variant | `widget:<name>` | A module in a bar or an edge zone (`qml/Widget.qml`): its short form; `vertical`, `compact`, `room` are set by the bar |
| `peek` · | variant | `peek:<name>` | The card under the module on hover or focus (`qml/Peek.qml`, K35) |
| `panel` · | variant | `panel:<name>` | The expanded view: a Stage card, a sidebar section, a web dock view (`qml/Panel.qml`); `fillHeight`, `placement`, `cardPlacement`, `cardLarge`, `focusTarget` (K171) |
| `desk` · | variant | `desk:<name>` | A card on the desktop's widget column (`qml/desk/<name>.qml`, K46); it takes the column's width |
| `island-face` · | variant | `island-face:<name>` | A face of the Island with its expanded view (`qml/Face.qml`, `qml/FaceExpanded.qml`); raised through `ModCtx::face` |
| `quick-tile` · | variant | `slot:quick.tiles` | A tile in quick settings (`qml/slots/quick.tiles.qml`) |
| `command` · | reach | `[[action]] command = "<word>"` | A `>` command in the launcher, listed by `kurashi act --list`, offered to key binds |
| `menu` · | reach | `[[menu]] at = "module"` | Rows in the module's own menu (right-click on its glance, its desk card, its panel's header) |
| `settings` | reach | `[[setting]]` | A page of its own in Settings, generated from its settings: labels, controls, defaults, provenance |
| `launcher` | reach | `launcher:<name>` | A launcher provider with an optional prefix (K150): rows that run the mod's own actions |
| `location` | feed | `location:<name>` | A place the mod knows (`ModCtx::location`): the shell's `svc.location` carries it while no place is set by hand — the night light's sun schedule and the light's daytime read it |
| `profile` | feed | `profile:<name>` | State of the mod's own that a saved profile carries beside its settings (`ModCtx::profile`, K167): captured at `profile.save`, handed back at the load — the wallpaper's pictures |
| `ambient` | feed | `ambient:<name>` | What the shell's frame and bars show of the mod (`ModCtx::ambient`, W103): a span that fills the frame's edge or the bar, a value, a mark or a short alert; `svc.ambient` shows one claim at a time — alert, then session, then schedule, then sky, then the newest — and the clock card names it |
| `quiet` | feed | `quiet:<name>` | A do-not-disturb hold (`ModCtx::quiet`, W103): notifications wait while it lasts; `svc.notifications` names it in `held_by`, and the Focus tile and page say who holds it |
| `surface` | variant | `surface:<name>` | A layer-shell surface of the mod's own, one per output (`qml/surfaces/<name>.qml`) |
| `clock.expanded.aside` | slot | `slot:clock.expanded.aside` | Beside the clock view's month, 140 px wide |
| `clock.expanded.day` | slot | `slot:clock.expanded.day` | Under the month: the chosen day (`extra.date`) |
| `clock.expanded.daymark` | slot | `slot:clock.expanded.daymark` | One mark per date in the month grid, instantiated per visible day cell (row 71) |
| `clock.expanded.footer` | slot | `slot:clock.expanded.footer` | Under the clock view, its full width |
| `media.expanded.below` | slot | `slot:media.expanded.below` | Under the media view's transport, its full width |
| `media.expanded.backdrop` | slot | `slot:media.expanded.backdrop` | Behind the media view, filling it |
| `notifications.expanded.header` | slot | `slot:notifications.expanded.header` | Above the notification list |
| `quick.tiles` | slot | `slot:quick.tiles` | The quick settings' tile grid (the `quick-tile` variant) |
| `lock.aside` | slot | `slot:lock.aside` | Beside the lock screen's clock |
| `module` | menu | `[[menu]] at = "module"` | The mod's own module menu (the `menu` reach) |
| `desktop` | menu | `[[menu]] at = "desktop"` | The desktop's right-click menu; `output` is handed to the action |
| `bar` | menu | `[[menu]] at = "bar"` | A bar's background menu; `output` is handed to the action |

`·` = a mod that provides a placeable module ships it or names it in `[skips]`.
<!-- points:end -->

A `widget:` is an entry of its own in the edge lists (`mod:<id>:<name>`): the daemon places it on a bar once when the mod is
switched on, and from then on the lists are the user's (K179).

### Actions (`[[action]]`)
Every action the mod registers is declared, with its arguments typed. The declaration is what makes a feature reachable
from everywhere: `kurashi act --list`, the launcher's `>` mode, a key bind, a menu row, another mod's `uses`.
```toml
[[action]]
id = "timer.start"
label = "mod-timer.action.start"      # i18n key
icon = "timer"                        # Material Symbols name
command = "timer"                     # optional: a `>` command; the word(s) it answers to besides its label
  [[action.arg]]
  name = "minutes"
  type = "int"                        # bool · int · float · string · enum · output
  range = [1, 600]
  default = 25                        # an argument without a default is required
  rest = true                         # at most one: `> timer 5` hands the rest of the line to it
```
An action without `command` is still listed by `kurashi act --list` and offered in the bind picker. A `>` command's
arguments all have defaults, or it has one `rest` argument. The `actions` query answers `{id, args, help, schema?, icon?,
command?, mod?}`; `args` stays the display string (`{minutes?}`), derived from the schema where one is declared.
The daemon checks an invocation against the schema before the handler runs (`error.args.invalid`; its log names the argument).
The glob `action:<id>.*` in `provides` stays valid; `kurashi mod check` reports each action the crate registers that the
manifest does not declare.

### Menus (`[[menu]]`)
```toml
[[menu]]
at = "module"                # the mod's own menu: right-click on its widget, its desk card, its panel's header
action = "timer.start"
args = { minutes = 5 }
label = "mod-timer.menu.five"   # optional: the action's label otherwise

[[menu]]
at = "desktop"               # a menu point of the shell (registry kind `menu`): desktop · bar · launcher.row
action = "wallpaper.next"
```
The shell draws every row with its one menu (W82); a mod never draws a menu of its own. Rows follow the action: one whose
action is unavailable is drawn inert with the reason.

### Variants (`[skips]`)
A mod that provides a placeable module (`widget:`) answers for every variant the shell's places ask for (K72): the glance
(`widget:`), the peek (`peek:`), the expanded view (`panel:`), the desk card (`desk:`), the island face
(`island-face:`), the quick tile (`slot:quick.tiles`), a `>` command and a menu. One it does not ship is named with the
reason — for the next reader, not for the user:
```toml
[skips]
island-face = "a wallpaper has no live activity to show"
```

### Day marks (`slot:clock.expanded.daymark`, W110)
The clock card's month marks its days with what the mods contribute; a month where five mods mark every day says
nothing (the user, session 38). So **a mod's marks are off by default and its own setting decides** — the core names no
mod and keeps no list (K28, K154); only marks the user asked for are drawn, and the legend under the grid names each.
The user's rule: a calendar's events are always marked; every other mod's marks are off until switched on.
A contribution (`qml/slots/clock.expanded.daymark.qml`) declares, besides `date` (set by the host per cell, row 108):
- `marksOn: bool` — whether its marks are on now; read from the mod's own bool setting (by convention `daymarks`,
  default `false`, from the `config` document the host keeps watched). A contribution without the property counts as on.
- `setting: string` — that setting's config key (`"mods.<id>.daymarks"`), or `""` for marks that are always on (the
  calendar's events). The card's tune key lists a switch (an on/off pill) for every contribution that names one; the
  mod's own Settings page has the same switch (the generated row). A forced setting (K66) is inert there and says so.
- `label: string` — what its mark means, in the user's language ("Events", "Anki reviews"): the legend's words.
- `legend: bool` (set by the host) — the legend's instance: draw one sample mark, whatever the date, and subscribe to
  nothing.
The host makes one legend instance per contribution (it reads `marksOn`, `label`, `setting` from it) and day-cell
instances only for the contributions that are on, three at most per cell in contribution order. A mark is at most
14 × 14 px and draws nothing for a date it has no mark for. While its marks are off a contribution subscribes to nothing.

### Feeling native (the ruleset `kurashi mod check` holds)
1. **Manifest:** `icon` (Material Symbols; its Settings page, its Mods row, its launcher and menu rows), `name` and
   `description` as i18n keys, every `[[setting]]` with `label` and, where it is not self-evident, `help`.
2. **Components:** QML imports `qs.core` and `qs.kit` only — the kit is the supported set (`frontend/kit/qmldir`: Label,
   Button, IconButton, Chip, Icon, Block, FocusRing, ScrollEdge, FocusFollow, LoadingText, PeekLines, QuickTile, AppIcon, TextField,
   Tabs, Pill, Note, PanelColumn, Ring, Fact); they are the shell's own components, drawn by every look, so a mod never restyles. The bundled mods still
   import `qs.components` (the check notes it, BACKLOG I557). W106 (I629, I631): **TextField** is the one-line field (the
   look's `field.form` — box, filled or FieldLine's underline — and caret; `label`, `placeholder`, `secret`, `bad`;
   Return `accepted`, Ctrl+Return `acceptedHard`, `downKey` for a list under it); **Tabs** `{model; current; label(id);
   count(id); form: pill | line}` is a view's tab row (Tab reaches it, Left/Right move and open, Return/Space open,
   `Accessible.PageTab`; the owner sets `current` on `picked(id)`); **Pill** picks one of a few; **Note** is the caption line under a view (`error: true` for what went wrong); **PanelColumn** `{ready; loadingWords}` is a panel's body with the loading line until the document is served. W111 (K153): **Ring** `{share; stroke; track; lineWidth; cap}` is a share of a circle from 12 o'clock (the timer's ring, the system monitor's gauges); **Fact** `{icon; name; value; word; share; ink}` is a quiet figure with a hairline meter (the weather card's, the monitor's).
   W118: one form for the four places a mod shows itself. **ModWidget** is a bar glance's base (`glance` the row it is as large as; `takesMiddle`, `takesWheel`), filled with **GlanceRow** (a row, a column on a side bar), **GlanceText** (its figure) and **GlanceMeter** (a hairline scale under a figure). **DeskCard** `{title; aside; asideInk; opens}` is a desk card, its title a **Caption** — also a panel's section heading. **PanelHead** `{title; sub; subInk; keys as children}` is a panel's top; its views are `Tabs { form: "line" }` under it.
3. **Tokens:** no colour literal, no pixel font size, no duration or easing of its own: `Theme.*` and the motion profile.
4. **Copy:** every string through `I18n.tr`, in `i18n/{en,ja}/mod-<id>.toml`.
5. **States:** empty, loading, error, offline and unavailable are drawn; the document says which (`available`, `state`,
   `reason`).
6. **Keyboard and a11y:** every control is focusable, shows the FocusRing and has an `Accessible.name`. A scroller with
   controls in it holds a `FocusFollow { view: … }`, so Tab never leaves the focus out of sight.
7. **Ma:** no `Process`, no polling; a timer or animation is gated on visibility; a service starts on its first
   subscriber.
8. **Reach:** each feature is an action; the mod's settings open from its menu.

A native mod's crate takes the shared blocks from `kurashi-mod-kit` (K153, W106) instead of its own copy: `launch`
(`on_path`, `spawn_app`: a user's app in a scope of its own, I630), `clock::Clock` (the wall and monotonic clocks; the
tests' fixed or tokio-run clock, I653), `serve` (`Actions::new(ctx, &shared, &uses, Cfg::read).on(id, body)`: each body
gets the state, the settings in effect, the uses and the arguments; `publish_new` publishes a document only when it
changed, I671), beside `texts`, `notify`, `secret`, `http`, `history`, `rng`. Its behaviour tests use
`kurashi_testkit::mods` (feature `mods`, I626): `Enable::new().values(..).shell(&shell).start_jobs().run(&module)` enables
it the way the daemon does (the shipped manifest's provides, uses and capabilities, read by `kurashi-mods`), a `Shell`
stands in for the daemon (documents fed by the test, calls and settings writes recorded, faces, slot reasons, ambient
claims and quiet holds kept), `Enabled` reaches its actions, documents (`doc`, `subscribe` → `until`), jobs and
launcher rows, and `fixture_shape` holds a document to its golden fixture. Its real-shell suite starts from
`frontend/test-lib.sh` (`real_sandbox`, `real_daemon <mod>`, `real_frontend`, `real_verdict <mod>`, I646).

`kurashi mod new <id> --name … --icon … --with widget,peek,panel,desk,tile,menu,settings` writes a mod that passes all of it (templates
in `crates/kurashi-mods/templates/`); the Mod Editor in Settings (docs/ux/mod-editor.md) drives the same generator. A new mod without
daemon code is frontend-only (it draws core documents it `uses`) or runs a host process; Luau comes with the portable tier.

### Roll-out
| Step | State |
|---|---|
| 1. `uses`, `points`, `[[action]]`, `[[menu]]`, `[skips]`, `icon` parse and validate; the points registry | built in 0.3.0 |
| 2. The bundled manifests declare them | built in 0.3.0 (the test `kurashi-mods/tests/bundled.rs` holds them; `easter-eggs` waits for its code, I286) |
| 3. `kurashi mod check` | built in 0.3.0: errors fail it (manifest, undeclared uses, variants, icon, labels, a view that starts a process); the native-feel lints are notes until the bundled mods are clean (I557) |
| 4. `>` commands and menus from declarations | built in 0.3.0 (the launcher, the desktop's and a module's menu); open: key binds from declarations, the core's other reads of mods by name (I555) |
| 5. `ModCtx::follow` / `calls`; a host's scope from `uses` (I127, I552) | built in 0.4.0 (W91, K158): a crate reads a document with `ctx.follow("svc.media")?` → `Follow::watch()` inside its service or job (the daemon counts a subscriber for as long as the receiver lives, Ma) and calls an action with `ctx.calls("terminal.run")?` → `Call::call(args)`; a use the manifest does not name refuses the enable; a required use that is not there keeps the mod switched on and inert with `mods.uses.missing` until it appears; an optional one (`?`) reads `{available: false}` and answers `unavailable`. A host's connection reaches what `Contract::may_read` / `may_call` allow. `kurashi mod check` counts the crate's `follow("…")` and `calls("…")` literals |
| 6. `qs.kit`, `Label`, `kurashi mod new`, a mod's own strings | built in 0.3.0; open: the Mod Editor page (docs/ux/mod-editor.md) with `mod.new`, `mod.check` and a rescan without a restart; the bundled mods on the kit |

## States, persistence and Settings (K25)
A mod is in one of four states (`mods` document, `state`):
| state | meaning | Settings |
|---|---|---|
| `available` | detected on disk, not loaded | only its Mods-page row (Load) |
| `disabled` | **loaded, off**: manifest + settings registered, contributions inactive, costs nothing | sidebar page with an off switch (hollow ring) |
| `enabled` | **on**: contributions live | sidebar page with an on switch (filled dot) |
| `invalid` | manifest broken | Mods-page row with its errors |
Which mods are loaded and on are **ordinary config keys** — `mods.loaded` and `mods.enabled` (lists of
ids, `enabled ⊆ loaded`; default both empty — no bundled mod is on by default) — so they persist, travel with provenance,
can be set by Nix (`programs.kurashi.settings.mods.enabled`) and forced (`forced:nix` makes the
switch inert with its reason), take part in undo/redo and live in the profile section `mods`. The
actions `mod.load`, `mod.unload`, `mod.enable`, `mod.disable` `{id}` are config writes on these
lists (an action on a forced list answers `config.error.forced`); the daemon reconciles the registry
to the effective lists after every change (startup, apply, undo, profile load, file edit). `unload`
of an enabled mod disables it first; `enable` of an available mod loads it too.
Each entry also carries `running_reasons: [<i18n key>]` — why the mod runs now: `mods.running.subscribed`
while one of its documents has a subscriber, and the reason of each background job that is started
(I23; e.g. `mods.running.rain_alerts`). `running` is true while the list is not empty. Settings shows the
reasons as the text line "Running now: …" on the mod's page and Mods-page row, **not** in the sidebar
indicator (user decision, K25).
`schema.settings` has one page per **loaded** mod (also without settings: the page then holds the
on/off switch, description and running line), id `mods.<id>`, label = manifest name, plus
`"mod": "<id>"` so the sidebar can find its state. The sidebar sorts mod pages alphabetically among
the core pages (K25); the indicator uses `color.status.*` tokens and shape (ring/dot) + accessible text.

## Native mods (K26 mechanism)
A native mod is first-party code shipped with kurashi: Rust linked into `kurashid` (crate
`crates/kurashi-mod-<id>`) + QML components in `mods/<id>/qml/`. Nothing of it runs while it is not
`enabled`.
- **Daemon:** the crate implements `kurashi_mod_api::NativeMod { fn id(); fn enable(&self, ctx:
  &mut ModCtx); }` (crate `kurashi-mod-api`: `NativeMod`, `ModCtx`, `Settings`, `ModError`). `ModCtx` registers what the manifest `provides` (and nothing else — a
  registration the manifest does not declare is refused): documents behind a refcounted
  `ServiceProvider` (start on first subscriber, stop on last, rule 5), actions `<id>.*`, island
  faces, launcher providers, choice sources (`choices_from`, I9), a palette source. `ModCtx`
  remembers every registration; disable drops them all (documents answer `unknown_doc` again,
  their subscribers get a final `snap` with `{available:false}` first). Config is read through the
  same store (`mods.<id>.<key>`, K22).
- **Launcher providers (K150, session 33):** `ctx.launcher(name, LauncherSpec { prefix, query })` for manifest
  `launcher:<name>`. `prefix()` returns the characters the user set (a mod setting) or `None`; a query that starts
  with a prefix in effect is the provider's alone (`query(rest)`), a provider without one adds rows after the apps.
  A row (`LauncherRow {key, name, sub, icon, action, args}`) runs one of the mod's own actions with `args` when
  launched (a row naming another mod's action is dropped); `sub` may be an i18n key. The launcher's own prefixes
  K166: `advanced = true` on any `[[setting]]` shows its row only in Settings' Advanced view.
  K162: the setting that holds a provider's prefix says so in the manifest (`[[setting]] launcher = "<name>"`, a
  string setting, a provider the mod has, once per provider), so that while the mod is switched off the launcher
  answers that prefix with a row "<mod> is switched off" that opens Mods, instead of searching the apps.
  The launcher's own prefixes
  (`kurashi_launcher::BUILTIN_PREFIXES`: `:` `;` `?` `>`), an empty prefix and one an earlier provider holds are
  refused: `runtime.launcher {builtin, providers: [{id, prefix} | {id, refused: {reason, prefix?, by?}}]}` says which
  and why. The web dock's is `/` (`mods.webdock.launcher_prefix`): its pins, the address the text names, or a search,
  opened in the edge card (`webdock.launch {pin} | {url}, output?`).
- **Terminal (W83, session 33; CONTRACT-CHANGE 784; docs/ux/terminal.md):** the mod `terminal` — a Yakuake-like terminal
  in its own host process (`qs-terminal`: Quickshell with the Qt 6 QMLTermWidget, packaged in `nix/qmltermwidget.nix` with
  a palette patch), one pty per tab owned by the host, the tabs and places owned by the daemon (`mod.terminal`,
  `terminal.*`). Places: the drop-down (`place` = bar | edge | center | position; the toggle `terminal.toggle`, Mod+Grave
  from the Home-Manager module), the panel `panel:terminal` (sidebar section, bar card, web dock Local pin), the bar
  widget (`icon` / `status` / `input`). Launcher providers `launcher:terminal` (entries, favourite folders) and
  `launcher:run` (`!`, `run_prefix`), on K150. Settings: 23 keys in `mods/terminal/mod.toml`. W85 (row 800): the document
  also carries `host.shows`, `stills`, `still_gen` (the text's last frame per well size, drawn through a slide) and `held`
  (the shell's chrome holds the keyboard); actions `terminal.host.shown`, `terminal.hold`, `terminal.dismiss`. Colours:
  the theme's `term.*` (the palette's terminal table, else 16 derived by hue, K-theme row 803).
- **Sessions (W86, session 33; CONTRACT-CHANGE 810–819; docs/ux/sessions.md):** the first-party mod `sessions`, work
  sessions over the user's noren (off by default; inert, with the reason and the Home-Manager option, without noren).
  noren's sessions and folders in the launcher (`launcher:sessions`, K150; an optional prefix), an "Open in…" step (the
  in-shell terminal's new tab, the terminal window `window_command`, each installed terminal; `open_in` = ask by default,
  remembered per project in the `projects` records), the desk — workspace, columns, widths, floating places, relaunch of
  what is missing, never closing — saved and restored per project, a bar module and a sidebar section. Document
  `mod.sessions` and the `sessions.*` actions: row 818. Home-Manager: `programs.kurashi.sessions.enable` (default false)
  ships noren with zellij, zoxide, fzf, git and eza.
- **Background jobs (I23):** `ctx.background(name, reason, wanted_by, run)` declares `job:<name>`. The
  body is `Fn(JobCtx)` (the daemon starts it again when the setting turns it on), `JobCtx::settings()`
  is the mod's settings feed, and `wanted_by` names a bool setting of the same mod. The enable hands the
  job to the daemon with `ctx.take_jobs()` before `finish()`, which refuses a job left behind. The daemon
  runs a job while the mod is enabled and the setting is true, cancels it when either stops, and shows
  `reason` (an i18n key) in `running_reasons` while it runs. A job with nothing to do says so with `JobCtx::set_active(false)` (I48): it keeps running, but its reason leaves `running_reasons` until it calls `set_active(true)` (sysmon's paused watch, weather's rain watch without a saved place). A job whose body returns or panics stops
  running; a `wanted_by` that is not a bool setting of the mod refuses the enable. An empty `wanted_by` has no gate: the job runs while the mod is on (row 500, done: the timer's deadline). Weather's rain alerts and sysmon's trouble watch are jobs; a poll the user can see is never a
  bare task.
- **Ambient time and quiet (W103, docs/ux/time-and-weather.md):** `ctx.ambient(name)` for manifest `ambient:<name>` gives
  an `AmbientHandle`: `show(Ambient::new(level, role, label).span(start_ms, end_ms) | .value(share) | (a mark), .icon(),
  .pulse(), .until(ms))` and `clear()`. The daemon shows one claim of all mods in `svc.ambient` — `Alert` > `Session` >
  `Schedule` > `Sky`, then the newest; an alert is cut to a minute — and the frame's edge and the bars draw it where
  `clock.ambient` says; the clock's peek names it. `ctx.quiet(name)` for `quiet:<name>` gives a `QuietHandle`:
  `hold(label, until_ms?)` keeps do-not-disturb on (named in `svc.notifications` `held_by`, the Focus tile and page) and
  `release()` lets it go; the user's "Let through" waives it until it changes. Both go with the mod when it is switched
  off. The timer (focus, sessions, the workday's arc), the calendar (events soon and now, meetings' quiet) and the weather
  (rain soon, storms ahead) use them.
- **Not offered without code (B15, I281):** a native mod whose manifest declares daemon code (`service:`,
  `action:`, `island-face:`, `choices:`, `job:`, `host:`) is not offered when this build links no `NativeMod` for it:
  the daemon drops it from the registry at start (no `mods` entry, no settings page, no switch that cannot work;
  enabling it fails as an unknown mod), and the config keeps its list entries for a build that has it. Frontend-only
  provides (`widget:`, `panel:`, `peek:`, `slot:`, `palette:`, `decor:`, `i18n`) need no code and switch on as before.
  In the shipped build the bundled `easter-eggs` (it declares `action:easter.*`) is not offered until its code is
  linked (BACKLOG I286). `media` is core (svc.media, the island's face, the desktop card) and no longer a mod
  (session 16: its page showed a switch that could never turn on).
- **Frontend:** the `mods` document gives each enabled native mod `qml: {"<provide>": "<file url>"}`
  for the components its manifest lists (`widget:x` → `qml/Widget.qml`, `panel:x` → `qml/Panel.qml`,
  `island-face:x` → `qml/Face.qml` with compact + expanded parts, K24). The frontend instantiates
  them with `Loader { source }` only where they are placed or opened (bar widget slot, Stage panel
  or expanded view). Components import the shell by module URI —
  `import qs.core` (Store, Theme, I18n, Watch) and `import qs.components` (Button, Chip, …) — never by relative path
  (a mod file loads from `file://`, the shell from `qs:@/qs/`, so a relative import would make a second, disconnected
  Store/Theme/I18n; found in the session-5 live check). The loader also hands `store`, `theme`, `i18n` as required
  properties. Mods talk to the daemon only through their own documents/actions. A panel may declare
  `property Item focusTarget` (K171): the item that takes the keyboard when the panel opens from a key bind, an action
  or a click (a field, an editor, a list). The Stage card then takes the keyboard outright (not only on a click) and gives
  that item focus on every open; a sidebar toggled out does the same for its first section that names one. A panel
  opened by hover never takes the keys. Without it the card takes them for Esc and the arrows only. A panel may declare
  `property bool cardLarge: true` (K164): the Stage gives the panel a large card — `bar.card_large_width` ×
  `bar.card_large_height` of the screen, at the bar's centre — and hands its height as `fillHeight`.
  `property real fillHeight: 0`: a host that offers a fixed height (the left sidebar, K54/row 238) sets it, and the
  panel can fill it (the AI chat puts its composer at the bottom); the Stage card sets nothing. A panel may also declare
  `property var cardPlacement` (row 721, W72): in a Stage card the panel is handed `{output, rest: true, x, y, width,
  height}` — where it rests on the output, logical px from the output's top-left corner — and `{output, rest: false}`
  while the card opens, moves, resizes or closes; a window of the mod's own process laid over the panel (the web dock's
  page) reports the pointer with `Peeks.hoverOverlay(key, on)` so a card a hover opened stays. A panel may also declare
  `property var placement: null` (row 251): a sidebar sets it to `{output, side, inset, top, width, height}` — the
  panel's rect at rest in the sidebar's layer window, from the anchored side edge and the window's top — and to null
  while the panel moves (slide, scroll, a tile page), is clipped or hidden (`frontend/components/sidebar/Placement.qml`).
  A panel showing another process's surface (the web dock's page) maps it exactly there; the Stage card sets nothing.
- **Slots, faces, choices (K28):** `slot:<name>` → `qml/slots/<name>.qml`, listed in `runtime.slots` while the mod
  is enabled; `island-face:<name>` → `ModCtx::face(name, spec)` registers it with the core arbiter (transient or
  relevance signals via `ModCtx` handle), components `qml/Face.qml` + `qml/FaceExpanded.qml`;
  `choices:<source>` → `ModCtx::choices(source, fn)`; `location:<name>` → `ModCtx::location(name, fn)` (W92, K159: the
  mod's place for the shell's `svc.location`; `LocationHandle::changed()` when it moved); `ModCtx::slot(name)` → a `SlotHandle` whose `set_reason(Some(key))`
  marks the contribution as needing setup (row 72; `runtime.slots` `reason`). See `docs/ux/COMPOSITION.md` for the slot list.
- **i18n:** `i18n/{en,ja}/mod-<id>.toml` (one domain file per mod, so parallel work never conflicts).
- A bar widget may take part in the bar's fit (K112, `docs/ux/bar-fit.md`; CONTRACT-CHANGE row 695 (a)): optional inputs
  `compact` (bool: draw the short form) and `room` (px it may take), optional outputs `fullWidth`, `compactWidth`,
  `elastic` (bool) and `minWidth`, and `snapW(px)` for a widget that draws in steps. ModWidget hands them over as it
  does `vertical`; a widget without them is fixed at its width.

### Host processes (K38)
A native mod can run a process of its own — the web dock's web engine — that the daemon starts, stops and supervises,
and that talks to the daemon over a **scoped connection** (PROTOCOL §2): only the mod's documents and actions, plus
`theme` and `i18n`. Nothing runs until the mod starts it.
- **Manifest:** `provides = ["host:<name>"]` and the program as a capability, `exec:<binary>` (a file name, looked up in
  the daemon's `PATH`). `host:` is daemon code (B15): an unlinked mod that declares one is refused.
- **API** (`kurashi-mod-api`): `ctx.host(name, HostSpec { binary, args, env }) -> HostHandle` (refused unless the
  manifest provides `host:<name>` and declares `exec:<binary>`). `args` and env values may name `{mod_dir}` (the mod's
  folder), `{data_dir}` (`$XDG_DATA_HOME/kurashi/<id>`), `{cache_dir}` (`$XDG_CACHE_HOME/kurashi/<id>`) and `{state_dir}`
  (`$XDG_STATE_HOME/kurashi/<id>`); the daemon expands them and creates the three directories. `HostHandle` is `Clone`:
  `start()` (idempotent), `stop()`, `state() -> watch::Receiver<HostState>`; `HostState` = `Off` · `Starting` · `Ready`
  · `Failed { reason, detail }` · `Missing` (reasons are i18n keys: `mods.host.missing`, `mods.host.failed`).
- **Start:** a binary not on `PATH` → `Missing`. Otherwise the daemon spawns it as a program (no shell) in its own process
  group, outside the daemon's, stdin closed, stdout and stderr appended to `{state_dir}/host-<name>.log` (cut to its last
  1 MiB at each start), with `KURASHI_SOCKET`, `KURASHI_SCOPE_MOD=<id>` and a fresh `KURASHI_SCOPE_TOKEN` (128 bits, hex)
  added to the spec's env. `Starting` until a scoped hello with that token arrives, then `Ready`; the connection closing
  while the process lives returns to `Starting` (the host reconnects with the same token).
- **Exit:** an exit the mod did not ask for restarts the host once; a second one within 10 minutes is `Failed` (`detail`:
  the exit status and the log path). `stop()` sends SIGTERM to the group and SIGKILL after 3 s, revokes the token and is
  `Off`. Disabling the mod and shutting the daemon down stop every host.
- **Settings writes:** `ctx.settings_writer() -> SettingsWriter` (`Clone`); `writer.set(key, value).await` writes
  `mods.<id>.<key>` to the user layer as one undoable transaction (the same path as `apply set`), refused with the
  config's error key when the key is forced or the value invalid. For a mod action that changes its own setting (the
  web dock's mobile/desktop toggle).

### Host programs (K155, W93): a mod's own code without a crate
A mod someone downloads cannot link a crate into the daemon. Its code is a **host program** the manifest declares; the
daemon starts and supervises it exactly as a native mod's host (above: its own process group, the scope token, one
restart, `Failed` with the log's path, stopped with the mod) and the program serves the mod's documents and actions over
its scoped connection (PROTOCOL §2 "Host programs": `pub`, `serve`, `call`). Any language that can write a line of JSON
to a Unix socket will do; MODDING.md shows the whole exchange.
```toml
provides = ["service:tea", "action:tea.start", "action:tea.stop", "bar:tea"]
capabilities = []                     # `exec:<name>` when the program is a name on PATH instead of a file of the mod
uses = ["doc:svc.clock"]              # what the program (and the views) may read and call beyond the mod's own

[[host]]
name = "main"
exec = "tea-host"                     # a file in the mod's `bin/`, else a name on PATH (then `exec:tea-host` above)
args = ["--state", "{state_dir}"]     # `{mod_dir}`, `{data_dir}`, `{cache_dir}`, `{state_dir}` as for a native host
env = { TEA_LOG = "info" }
start = "subscribed"                  # when the daemon starts it: "enabled" | "subscribed" (default) | "action"

[[action]]
id = "tea.start"
label = "mod-tea.action.start"
```
- **`start`.** `subscribed` (the default, Ma): the program runs while one of the mod's documents has a subscriber — a
  view is up — and stops 10 s after the last one left. `enabled`: while the mod is on (a program that must watch
  something with no view up; the Mods page shows it as running, with its reason). `action`: started by the first
  invocation of one of its actions, stopped as `subscribed`.
- **What it may do.** Publish the documents the manifest provides; answer the actions it provides and declares; read
  and call what `uses` names. Anything else is refused and logged with the mod's id — a host cannot register what its
  manifest does not say.
- **A mod is one or the other.** A manifest with `[[host]]` and a linked `NativeMod` of the same id is refused
  (`mods.error.host_and_native`): the crate would register what the program serves.
- **Trust, said plainly.** A host program is the user's code running as the user: no sandbox is promised that is not
  there. Before the first enable of a mod that has one, the Mods page says "This mod runs a program: `tea-host`", names
  its `uses` and capabilities, and asks once; the catalogue (W98) carries the source's hash. bubblewrap for hosts is a
  later row. The `mods` document's entry carries `hosts: [{name, exec, start}]` for such a mod (absent for every other),
  and `kurashi mod check` holds the program to being a file in `bin/` or an `exec:` capability (`host_exec`).
- **Templates.** `kurashi mod new --host python|rust|go` writes a host that says hello, publishes one document and
  answers one action, and passes `kurashi mod check`. No client library is shipped: the protocol is ten lines of NDJSON.

### Reach (K175): what the user's rules name
`uses` declares what a mod reaches; a mod that runs the user's own rules (Automations, docs/ux/automations.md) reaches
what those rules name, which no manifest can list. Such a mod declares the capability **`automate`**; Settings asks
before its first enable, as for a host program ("<name> can run any of the shell's actions your rules name, and read
the state they watch"), and the Mods page lists it.
- **API** (`kurashi-mod-api`): `ctx.reach() -> Reach` (refused with `mods.error.not_declared` without `automate`).
  `reach.follow(doc)` — any document, read-only; while held it counts as a subscriber, exactly as `Follow::watch` (Ma).
  `reach.call(action, args)` — any registered action, its declared arguments checked as always, except the `never`
  class. `reach.catalogue()` — every action registered now as `Reachable {id, label, args, schema?, module?, class}`.
- **The policy is the daemon's** (`kurashi_mods::contract::reach_class`, one list, tested): `never` — `mod.enable`,
  `mod.disable`, `mod.load`, `mod.unload`, `mod.new`, `mod.check`, `mod.rescan`, `profile.import`, `test.*`, and the
  frontend's reports `ui.polkit`, `ui.title`, `ui.peek`: the daemon refuses them through a reach whatever the mod says
  (`invalid`, `mods.reach.never`). `ask` — `session.logout`, `session.poweroff`, `session.reboot`, `session.suspend`,
  `session.hibernate`, `window.close`, `launcher.clip.clear`, `launcher.clip.delete`, `recorder.toggle`,
  `profile.export`: the mod asks the user before every such call (the daemon cannot see the answer; the first-party mod
  does, and a reviewer reads any other mod with `automate`). `free` — everything else.
- **Not for a host program** in this version (`automate_host`): a program's scope stays its `uses`.
- `uses` still declares a mod's fixed needs; a mod with `automate` reads its own documents from its views and nothing
  else (`kurashi mod check` holds the QML to that as for any mod).

### First native mod: wallpaper (K26)
Rendering by an external daemon — **awww** (or **swww**), chosen by `mods.wallpaper.backend`
(`choices_from = "wallpaper.backends"`: each installed backend enabled, a missing one disabled with its
reason, I9). The mod's service (document `mod.wallpaper`: per output `{path, fit}`, `library` count,
`backend {id, available, reason?}`) starts the backend daemon if needed, sets images per output
(`<backend> img <path> --outputs <name> --resize <fit> --transition-type …`), and owns
`wallpaper.set {path, output?}`, `wallpaper.next/prev {output?}`. Settings: `folders` (list), `fit`,
`transition`, `rotate` (minutes, 0 = off; the timer exists only while > 0 and the mod is on).
Capabilities `exec:awww`, `exec:swww`, `fs:scoped` (K33).

Shapes (contract row 67): `mod.wallpaper` also carries `theme: {image?}` (the picture last applied *with*
its theme; `image` absent while there is none — documents carry no `null`, B25) and `favourites: [{image, scheme?, variant?}]` (a saved look). `wallpaper.set` takes
`{path, output?, origin?: {x, y}, theme?}` (`theme: true` makes the picture the theme's: the mod records
it in `theme.image`); `wallpaper.favourite {image, scheme?, variant?}`; `wallpaper.thumbs` rows carry
`pair: {role, partner}` (light/dark pairs) and a response names its `folder`, `root` and `children`; the first page (offset 0) also carries `cache: {bytes}` (the thumbnail cache's size; absent when unreadable, row 105);
`wallpaper.preview {path, scheme?}` is a dry run of the theme source (palette roles, mono, seed, axes).

**Theme source `wallpaper` (K34).** `theme.colors.palette = "wallpaper"` takes the colours of
`mod.wallpaper.theme.image` (kurashi-theme `Source::WallpaperFile`, extracted on a blocking thread and
cached by path + mtime + size). The choice is offered in `palettes` while the mod serves its document. While
the palette is chosen the daemon holds a subscription to `mod.wallpaper` (its service fills the hub only for
subscribers); without a picture — the mod off, or nothing applied with its theme yet — the default palette
is in effect and the theme document says so (note `theme.note.wallpaper_waiting`; the key's reason is
`settings.choice.unavailable` while the mod is off). Picker: a Stage panel (`cardWidth` up to 720 px,
contract row 66). Wallhaven: later (BACKLOG D3).

**Picture filter (K59).** `ModCtx::picture_filter()` hands every native mod the host's `PictureFilter`: `filter(picture,
size, scale) -> file` (blocking) and `changes()` (a watch that ticks when the result would differ). The wallpaper mod
shows the backend each output's filtered file — the material texture baked in when `theme.texture.scope` includes the
wallpaper (`kurashid/src/texture.rs`, cached under `$XDG_CACHE_HOME/kurashi/texture/wallpaper/`) — and keeps the
picture's own path in its state, its document and `theme.image`; on a tick it shows every picture again with a fade.

**Profiles (K167).** `provides = ["profile:wallpaper"]`: a saved profile carries the pictures shown (`all`, each
output's own, `theme_image`) and the rotation's pause, read from the state file; a load hands them back
(`Cmd::Adopt`), shown at once with the mod's transition. A picture that is not on the machine is left out and the load
says so (`mod-wallpaper.profile.missing` in `not_restored`); the others are shown.

### Web dock (K38, `docs/ux/webdock.md`)
Mod `webdock` (native, off by default): pins at a screen edge, sites shown by the **web host** (`host:web`: the patched
Quickshell `qs-webengine` running `{mod_dir}/host/shell.qml`, K39), kurashi views drawn by the shell (later wave).
Capabilities `network`, `exec:qs-webengine`, `exec:xdg-open`, `fs:scoped`.

**Document `mod.webdock`** (fixture `fixtures/ipc/server/snap_mod_webdock.json`; absent keys, no `null`):
`{available, mode: hidden|compact|extended, shown?, size: phone|large, pinned, engaged, hover, reserve, indicator,
new_tabs: dock|browser, edge: right|left|top|bottom, output?, geometry {strip, width, large, grace}, keep: [pin id],
pins: [pin], host {state: off|starting|ready|failed|missing, reason?, detail?}, dirs {profiles, icons}}`. `pinned`,
`hover`, `reserve`, `indicator`, `new_tabs` and `geometry.strip` are the settings in effect (row 110); `engaged` is
true while the strip or the card has keyboard focus; `geometry.grace` (24 px) is the hysteresis every part's input
region adds around what it draws. W73: `card_size?` (`phone` | `tablet` | `wide`; absent while `dock`, the default since W74: the bar card's size) and
`elsewhere?` (`sidebar` | `card`: the edge card's pin is shown in that place, which was opened later; absent while the
edge card shows it). A **pin** is `{id, kind: web|view, title, target, view?, profile?, loaded?, icon?,
audible?, background?, awake?, blocked?: [permission], error?}`: `background` (true, else absent) is the pin's "keep
running in the background"; `awake` (true, else absent) says its page stays `Active` though hidden and silent — in its
grace of 10 minutes after its last sound, or a loaded background pin (W73); `kind` follows `target` (`mod:<id>:<panel>` → view, `https`, `http`,
`file` → web); for web pins `view` is the effective view (the pin's, or `default_view` when it says `default`) and
`profile` the effective profile (the pin's, or its id); `loaded`, `icon`, `audible`, `blocked`, `error` come from the
host's reports. QtWebEngine sets the user agent per profile, so **pins that share a profile share its view**: the first
of them in the list decides, and `webdock.view` writes the view to all of them. `geometry.strip` is the strip's width (56
until the shell's strip exists), `width` the phone width in px, `large` a percentage of the output.

**Actions:** `webdock.open {pin, output?}` (extended, `shown` = pin; starts the host for a web pin) ·
`webdock.collapse {}` (compact, `shown` cleared) · `webdock.hide {}` (hidden, `shown` kept) · `webdock.toggle
{output?}` (hidden → extended(`shown`) or compact; else hidden) · `webdock.size {size?}` (phone|large; no argument
toggles) · `webdock.view {pin, view: mobile|desktop}` (settings write, undoable) · `webdock.open_external {url}`
(`xdg-open`; http, https only) · `webdock.sidebar {on, output?, side?, inset?, top?, width?, height?}` (the sidebar
panel's placement report, row 250; `on: false` withdraws it; bad fields → `webdock.error.argument`; session 32: `inset`
and `top` count from the output's side edge and top with the zones ignored — a pinned column's own zone included — and
the host maps the page there ignoring zones) · `webdock.side_page {hover}` (session 32, the host: the pointer on the
sidebar's page; the document's `sidebar.hover: true` while it is and the page is placed, so a sidebar opened by hover
holds) ·
`webdock.sidebar_select {pin}` (the pin the sidebar shows) · `webdock.card_size {size?}` (W74: the bar card's size key;
a settings write of `card_size`, undoable; no argument steps dock → phone → tablet → wide → dock; a bad size is
`webdock.error.card_size`, a forced `card_size` is refused with `webdock.error.forced`). An unknown pin is `invalid` with `webdock.error.unknown_pin`.
In the sidebar (K56): the document's optional `sidebar {pin?, place?, elsewhere?}` — absent until the sidebar panel is
used — names the pin the sidebar shows and, while it rests open, where its page area is; the host maps its second window
there and moves that pin's page into it. The bar card (W72) likewise: `card {pin?, place?, hover?, engaged?, close?,
focus?, elsewhere?}` and `webdock.card {on, output?, x?, y?, width?, height?, fresh?}`, `webdock.card_select {pin}`.
**Last opened wins (W73):** of the open places showing a pin (the edge card, the sidebar, the bar card) the one opened
or picked last shows its page; `elsewhere` (`edge` | `sidebar` | `card`) on the others names it. A place is stamped by
`webdock.open`, `webdock.select`, `webdock.toggle` and a reveal at the edge (W74: a hover reveal only while
`hover_takes_page` is on; off, a hover-revealed edge ranks below every open place and shows the page only when no other
place does), by `webdock.sidebar_select` and
`webdock.card_select`, and by the first rest of a sidebar panel or a bar card (`fresh: true` on its first
`webdock.sidebar` / `webdock.card` report; a rest after a move does not stamp). **Host reports**
(the host's scoped connection): `webdock.host.loaded {pin, icon?}` (icon: a file under `dirs.icons`) ·
`webdock.host.unloaded {pin}` · `webdock.host.audible {pin, on, title?}` (the page title rides along, I495) · `webdock.host.blocked {pin, permission}`
(`camera|microphone|location|notifications|screen|clipboard|download|other`; cleared by the next `loaded`) ·
`webdock.host.new_window {pin, url}` (→ `open_external`) · `webdock.host.crashed {pin}` (`error` =
`webdock.error.crashed` until the next `loaded`) · `webdock.host.url {pin, url}` (W76: published as the pin's `at` while
the page is away from its own address).
**Round three (W76, session 30; CONTRACT-CHANGE 740, 742):** the document's top-level `sizes {<output>: {width,
height}}` (the card's box the user dragged; absent while none) and, on a pin, `temporary: true` (a page the settings do not
hold: "+", or "Unpin but keep open"; not listed in the strip), `was` (a pin made from a temporary page: the host renames
it, no reload), `at` (the page's address while it is not the pin's own), `reload` (a counter the host answers),
`page_title` (with `audible`, I495). Actions: `webdock.browse {place: edge|card|sidebar, output?}` → `{pin}` ·
`webdock.go {pin, text}` → `{url}` (an address, or a search with `search`; `javascript:` and `data:` are words) ·
`webdock.drop {pin}` · `webdock.unpin {pin}` (the page is kept) · `webdock.reload {pin}` · `webdock.resize {output,
width?, height?}` (writes `sizes`; none removes the row) · `webdock.retarget {pin, url?}` (no url: the page's `at`) ·
`webdock.add {url, title?, from?}` (from a temporary page: it is adopted). Settings `sizes` (records) and `search`
(`https://duckduckgo.com/?q={q}` by default), `bar_site`, `bar_playing` (I495).

**Light or dark (session 33):** the pages see the desktop's scheme (`prefers-color-scheme`): the host runs on Qt's
portal platform theme (`QT_QPA_PLATFORMTHEME=xdgdesktopportal`, set by the daemon) and follows
`org.freedesktop.appearance color-scheme`, which the shell sets through its `gsettings` export (`theme.export`); an open
page follows a change at once (PrivateView re-applies its settings). Without that export the pages see the portal's own
scheme, whatever set it.

**Local mode (W78, session 32; CONTRACT-CHANGE 760):** setting `content` (`online` | `local`, default `online`); while
it is `local` the document carries `content: "local"`; `strip: [<pin id>…]` names the ids the strip lists whenever
that is fewer than every pin (Online lists the sites, Local the shell's own views — the user, session 32), absent when it
is every pin (sites only, no view pinned). Action `webdock.content {content?}` (no
argument flips; one undo step; `webdock.error.forced` while the configuration forces it). `webdock.add {url}` takes a
view target `mod:<id>:<name>` too. A card of the other kind is put away when the mode changes.

**Shell side (K40, rows 88, 109–111):** the shell draws the indicator, the strip and the card of a view pin
(`surface:dock` → `qml/surfaces/dock.qml`, one per output, required property `screen`); the bar widget
`widget:webdock` toggles the dock. Their actions, and the host's for its card:
`webdock.hover {part: edge|strip|card, inside, output, shared?}` (the pointer entered or left a part, its grace
included; `shared` on an edge that borders another output) · `webdock.engage {on}` (a part took or lost keyboard
focus) · `webdock.select {pin, output?}` (a click on a pin: extended(pin), or compact with `shown` cleared when that
pin is shown) · `webdock.back {}` (Escape on the chrome: extended → compact; compact → hidden unless pinned) ·
`webdock.pin {on?}` (the `pinned` setting; no argument flips it) · `webdock.add {url, title?}` → `{pin}` (an `https`, `http` or `file` address; `id` = the host without `www.`, slugged, `-2`, `-3`… when taken; `title` = the argument, else the host; row 112) ·
`webdock.remove {pin}` · `webdock.move {pin, to}` (index, clamped) · `webdock.retarget {pin, url}` (a web pin's
`target` becomes `url`: "replace the pin with this page"). `pin`, `add`, `remove`, `move` and `retarget` are
settings writes (undoable; a refused value answers with the validator's field path, row 96). **Hover state machine
(daemon):** it tracks which parts the pointer is inside on the dock's output. Hidden: an edge `inside` (with `hover`
on) arms a reveal of 250 ms (500 ms when `shared`) and takes that edge's output; leaving the edge first disarms it. The
reveal opens the strip, plus the card of `shown` when `reopen_last` is on (a web pin starts the host). Shown: when no
part is inside and the dock is neither pinned nor engaged, a hide of 400 ms is armed; entering any part disarms it;
it hides the dock and keeps `shown`. `engage {on: false}` counts as a leave. While the dock is shown, events from
another output are ignored. `toggle` reveals with `engaged` = true (the front part takes keyboard focus: the card when
extended, else the strip) and hides with `engaged` = false. A timer exists only while armed (rule 5). New tabs
(`new_tabs`): `dock` loads the link in the pin's own view (Back returns), `browser` sends
`webdock.host.new_window`; a popup with an opener is a sheet either way.

**Lifecycle (daemon):** the host starts when a web pin becomes `shown`. `keep` lists the web pins the host keeps
loaded, most recently shown first: the shown pin, then up to `max_loaded` in all; an audible pin is never dropped, nor
one in its grace (10 minutes after its last sound, W73), nor a background pin once it was opened. The idle clock runs
while no web pin is shown and none is audible, in its grace or a background pin that was opened; after `unload_after`
minutes (0 = never while the mod is on) the daemon stops the host, empties `keep` and every `loaded`. The daemon wakes
once at a grace's end (no ticker). A view pin never starts the host.

**Host (QML, `mods/webdock/host/`; row 95):** it imports the shell's core through a link in its own folder,
`host/core` → `../../../frontend/core` (Quickshell refuses imports that leave a config root; the link keeps one copy of
Store/Theme/I18n), and draws its own small controls (`frontend/components` would load a second set of singletons). One layer-shell card on `output` (else the first screen) at `edge`, margin
`geometry.strip`, while `mode` is `extended` and `shown` is a web pin: phone = `width` × min(2 × `width`, output height
− 2 gaps), large = `large` % of the output's width × the full height − 2 gaps. One `WebEngineView` per pin in `keep`,
created when first shown, destroyed when it leaves `keep` (→ `unloaded`); views not shown are hidden and `Frozen` unless
`recentlyAudible` or the pin is `audible`, `awake` or `background` (W73: QtWebEngine recommends `Frozen` for a page hidden
in a silence, and a frozen player never starts its next track). One profile per effective profile name (storage `dirs.profiles/<profile>`); mobile view = the
engine's user agent with an Android platform and `Mobile`, client hints `mobile` on; privacy settings per
`docs/ux/webdock.md` "Privacy" (Chromium switches via `//@ pragma DefaultEnv QTWEBENGINE_CHROMIUM_FLAGS = …`).

**Settings:** `pins` (records, W17-records: `id` slug unique, `title`, `target` url with schemes https, http, file, mod,
`view` default|mobile|desktop, `profile`, `icon`, `background` bool false: W73), `default_view` (mobile|desktop, mobile),
`card_size` (dock|phone|tablet|wide, dock: the bar card's well `width` × 2 × `width` as the edge card's box (W74), else
the page 412 × 760, 768 × 900 or 1024 × 720, W73), `width` (360..720 px, 412),
`large` (50..95 %, 90), `edge` (right|left|top|bottom, right), `unload_after` (0..1440 min, 60), `max_loaded` (1..12, 4),
`hover` (true), `hover_takes_page` (true: a hover reveal takes a page another place shows, W74), `reopen_last` (true), `pinned` (false), `reserve` (false: a pinned strip claims its width as an
exclusive zone; the card always overlays), `indicator` (true), `strip` (40..64 px, 56), `new_tabs` (dock|browser, dock).

### Anki (K172, `docs/ux/anki.md`)
A native mod over AnkiConnect (API 6, `127.0.0.1:8765`). Documents: `mod.anki` (Anki's state and how it runs, sync,
due counts, decks, today, the streak and the days, browse, add, the view the panel opens on) and `mod.anki.review` (the
session: the card as blocks — paragraphs of styled runs with readings, images, rules, sounds, the type-in box — the
answer, the four buttons with Anki's intervals, what is left); their meaning is at the top of
`crates/kurashi-mod-anki/src/doc.rs`, pinned by `fixtures/ipc/server/snap_mod_anki*.json`. Anki runs as the user's app
(`start = auto | ask | service`), never as a K38 host.

### Screen time (K174, `docs/ux/screen-time.md`)
A native mod that counts use from the shell's own documents (`svc.idle`, `runtime.lock`, `svc.workspaces`, `config`):
use is active and unlocked, credited to the focused window's app; idle is back-dated by the idle policy's timeout,
suspend is left out by the monotonic clock, time held awake is counted and said apart. Document `mod.screentime`
(`crates/kurashi-mod-screentime/src/doc.rs`, `fixtures/ipc/server/snap_mod_screentime.json`); the history is
`kurashi_mod_kit::history::Months`, shared with the health mod.
### Automations (K175, `docs/ux/automations.md`)
A native mod with the capability `automate` (above, "Reach"): rules over the shell's documents and actions. A rule is
When (a state that becomes true) · Only if · Do · When it ends · Ask first; the rules are the records setting
`mods.automations.rules` (`id`, `name`, `enabled`, `when`, `only_if`, `then`, `else`, `ask`), whose parts are the text
forms the brief defines (`app steam`, `time 22:00-07:00`, `doc svc.media:state = playing`; `launch discord.desktop on
HDMI-A-1; notify.dnd {"on":true}`), parsed and printed by `crates/kurashi-mod-automations/src/model.rs`. Its job
`engine` runs while the mod is on and follows exactly the documents its rules read. Documents `mod.automations` (the
rules as the engine knows them, the questions waiting, the log, the presets) and `mod.automations.editor` (the
catalogue and the picks, only while the editor is open); their meaning is at the top of `src/doc.rs`, pinned by
`fixtures/ipc/server/snap_mod_automations*.json`. Actions `automations.*` (run, toggle, save, preview, delete, preset,
pause, resume, answer, clear_log, open).

### Voice (K178, `docs/ux/voice.md`)
A native mod: dictation, spoken commands, a voice turn with the AI and a recorder. Its programs run one turn at a time
(`pw-record`, `whisper-cli`, `piper` → `pw-cat`, `wtype`/`wl-copy`), found on the daemon's PATH
(`programs.kurashi.voice`). Commands are matched by its grammar (en, ja) to the action catalogue and run with the
daemon's ask class; the AI mod's `ai.complete` cleans up and catches what the grammar does not. Document `mod.voice`
(the phase, the mic, the turns, the library, setup and downloads; meaning at the top of `src/doc.rs`); actions `voice.*`
(dictate, command, ask, listen, stop, cancel, confirm, say, speak, record, play, rename, trim, transcribe, share, fetch,
model, forget, open). Recordings live in `$XDG_DATA_HOME/kurashi/voice` (0700, files 0600).

### Pointer effects (K177)
The trail, sparkles and ring round the pointer, moved out of the core: `mods/pointer` draws from `svc.pointer` while it
is on and the Lightweight mode does not hold it; `mods.pointer.decoration` (schema 9 migrates `cursor.decoration`).

## Lifecycle
- **Enable/disable is live.** Enabling: daemon validates manifest → registers services
  (refcounted, start on first subscriber), actions, island faces, background jobs (started when their
  setting wants them), settings page; frontend loads the mod's components on demand. Disabling reverses
  it and cancels the jobs; config is kept.
- **Settings values are live too.** A change of a setting reaches the mod's services and jobs at once;
  a job whose `wanted_by` setting turns off stops, and turns on again starts.
- Bundled mods default **off** (Ma); `easter-eggs` joins the defaults once it has code (B15).
- The Settings **Mods page**: catalog, toggle, description, capabilities, cost, "Configure" →
  generated page using the same control kit as core pages.

## Tiers
- **native** (v0.2, first-party): renderer components + daemon logic in Rust. Used for anything
  animated/shader-heavy (visualizer, desktop FX, decor packs).
- **portable** (v0.3): declarative UI vocabulary (row/column/stack/text/icon/button/toggle/
  slider/list/image + bindings + actions) + **Luau** logic (one sandboxed VM per mod, per-call
  time budget, capability-gated host API: timers, http, scoped fs, D-Bus, secrets via libsecret).
  WASM only if demand appears.

## Contributions a mod can make
surfaces (`surface:<name>` → `qml/surfaces/<name>.qml`: a layer-shell window of the mod's own, created once per
output while the mod is enabled, required property `screen`, 0 frames while it shows nothing; row 88) · desk cards
(`desk:<name>` → `qml/desk/<name>.qml`: a card on the desktop widget column after the core cards while
`desktop.enabled`; it takes the column's width as `width` and sets its own `implicitHeight`, draws itself with
`Block`, and shows nothing (height 0) when it has nothing to say; K46, row 120) · widgets (bar placeable; a widget or island face may declare `property bool vertical`, which the bar sets on a left
or right edge — the component then draws its vertical form within its own `implicitHeight`, never rotated text; one
that does not declare it is clipped to its slot, row 107) · peeks (`peek:<name>` → `qml/Peek.qml`, shown by the Stage under the widget on
hover/focus via `ui.peek {source: "mod:<id>:<name>", output, x, w}`, K35) · island faces · panels (stage) · settings · actions · launcher
providers · services · decor packs (slots + recipe) · lock scenes · palettes · app-theme
templates · i18n strings.

**Modules and their variants (K72).** Every placeable module — a core one or a mod's `widget:` — has one id and the
variants the shell's places need, each optional and loaded only where it is shown (docs/ux/edge-modules.md "Module
variants"); a variant a module lacks is not offered there. The rows say what each variant is for a module that ships the
full table; the other modules' gaps are BACKLOG rows, one per module.

| module | glance | peek | expanded | desk card | sidebar | island face | quick tile |
|---|---|---|---|---|---|---|---|
| `clock` (core; I223, W45) | `components/modules/Clock.qml`: hh:mm (two lines on a side edge); a click or Enter opens the expanded view | `components/modules/ClockPeek.qml`: the day, the ISO week, the next timed agenda item (calendar mod) and the nearest timer's end (timer mod); a second time zone once `svc.clock` carries it (row 551); asked as the core source `clock:main` (row 550) | the island's clock card (`island.expand {face: "clock"}`; ClockView, with the calendar's agenda slots) | the desk's clock card (core desk card) | the calendar section (`sidebar.<side>.sections`, the clock view's month and agenda) | the island's `clock` face | none — a clock has no state to switch, and quick settings holds toggles and levels (COMPOSITION §5) |
| `mod:timer:timer` (K73) | `widget:timer` | `peek:timer` | `panel:timer` | `desk:timer` | `panel:timer` | `island-face:timer` (+ `:expanded`) | `slot:quick.tiles` |
| `mod:sysmon:sysmon` (W111, I228) | `widget:sysmon`: rings (sparks, text), compact, vertical | `peek:sysmon` | `panel:sysmon` | `desk:sysmon` | `panel:sysmon` | `island-face:sysmon` (the sustained trouble; + `:expanded` with End) | `slot:quick.tiles` (the trouble watch) |

**Icon names.** A mod names icons by Material Symbols ligature. The shell draws them from its subset
(`nix/icon-names.txt`, the names the bundled code uses; `tools/check-icon-names.sh` in `just check` keeps it current);
a name the subset lacks is drawn from the full Material Symbols family when installed (`font.icons_fallback`), and a
name neither family has draws the component's glyph, or a bullet (K69). There is no manifest list of icons.

## A panel's place (K102)
A mod's panel opens under the bar or at its widget. A mod that declares the enum setting `panel_place` with any of `opened`, `centre`, `top`, `bottom`, `left`, `right`, `top_left`, `top_right`, `bottom_left`, `bottom_right` has the Stage stand it there instead: a card apart, with no morph. Every enabled mod's panel also has a `>` row in the launcher, matched on the mod's name, and an Open button on its Settings page.
