# IPC Protocol v1

Status: **v1 frozen** (end of M1, K17, 2026-10-09). Changes now require a DECISIONS entry + fixture update
(`fixtures/ipc/`) + this file. Additive optional fields are allowed without a version bump.
The M0 bake-off uses the **probe subset** (§8), served by `kurashi-mock`.

## 1. Transport
- Unix stream socket `$XDG_RUNTIME_DIR/kurashi/ipc.sock` (mode 0600).
  Override with env `KURASHI_SOCKET`.
- **Framing: NDJSON** — one JSON object per line, UTF-8, `\n` terminated. Max line 4 MiB (K4).
  JSON escapes newlines inside strings, so framing is unambiguous; every frontend toolkit
  (QML `SplitParser`, GLib, tokio `LinesCodec`) handles it natively.
- Every message has `"t"` (type). Requests carry `"id"` (client-chosen string); responses echo it.

## 2. Handshake
```json
→ {"t":"hello","v":1,"client":"frontend","caps":["intents","resync"]}
← {"t":"welcome","v":1,"server":"kurashid 0.1.0","caps":["undo","profiles","island"],"instance":"3f0c9a2e"}
```
`instance` changes on every daemon start. A client reconnecting to a different instance discards
cached revisions and re-subscribes everything.
Version mismatch → `{"t":"goodbye","reason":"version","supported":[1]}`.

**Scoped connections (K38, MODS.md "Host processes").** A mod's host process says who it is with the token the daemon
handed it when it started the process (`KURASHI_SCOPE_MOD`, `KURASHI_SCOPE_TOKEN`):
```json
→ {"t":"hello","v":1,"client":"webdock-host","caps":["intents"],"scope":{"mod":"webdock","token":"6f1c2a9e4b7d0835"}}
```
A token the daemon did not issue for that mod's running host (or one already used by another live connection) →
`{"t":"goodbye","reason":"scope","supported":[1]}`. A scoped connection may `sub`/`unsub`/`resync` what its mod's contract
reaches (W91, K158; MODS.md "Integration contract"): the mod's own documents (`mod.<id>` and `mod.<id>.*`), the base set
every mod has (`theme`, `i18n`, `mods`, `config`, `runtime.slots`, `runtime.ui`, `runtime.layout`) and the documents its
manifest names in `uses` (`doc:svc.clock` for the web dock: the fixed entry of row 118 is gone); and `act` the mod's own
actions (`<id>.*`), the base set's (`mod.panel.open`, `settings.open`, `ui.close`, `ui.keep`) and the `action:` entries of
`uses`; `ping` as usual. Everything else (other documents and actions, `cfg.*`, `apply`, `undo`, `intent`, `query`) answers
`{"t":"err","id"?, "kind":"forbidden","msg":"…"}` and the connection stays open. The daemon counts the host as
running from this hello until the connection closes. Pinned by `fixtures/ipc/client/hello_scope.json`.

**Host programs (K155, W93; MODS.md "Host programs").** A mod's own program — in any language — serves the mod's
documents and actions over its scoped connection. Three messages are added to v1, on a scoped connection only (any other
connection gets `forbidden`):
```json
→ {"t":"pub","doc":"mod.tea","data":{"available":true,"steeping":false}}
→ {"t":"serve","id":"1","actions":["tea.start","tea.stop"]}
← {"t":"done","id":"1"}
← {"t":"call","id":"c7","action":"tea.start","args":{"minutes":3}}
→ {"t":"done","id":"c7","data":{"ends_at":1794800000}}
```
- **`pub {doc, data, id?}`** replaces a document of the mod (`mod.<id>` or `mod.<id>.*`) that its manifest provides as
  `service:<name>`. The hub treats it as any writer's: `null` is stripped (§3), the change is diffed and sent to the
  subscribers as a patch. `data` is an object of at most 256 KiB as JSON. Without `id` nothing is answered (a host may
  publish often); with one, `done` or `err`. Refused: a document that is not the mod's or not provided → `forbidden`;
  too large → `invalid` `mods.host.too_large`; not an object → `invalid`.
- **`serve {id, actions}`** takes the mod's actions: every id must be one the manifest provides (`action:<id>`) and
  declares (`[[action]]`). All or nothing: one that is not → `err` `forbidden` naming it, and none is taken. From then on
  the daemon sends the host a **`call {id, action, args}`** for each invocation — `args` already checked against the
  declaration and its defaults filled in (§6), `id` the daemon's own (`c<n>`, unique on the connection) — and waits for
  the host's **`done {id, data?}`** or **`err {id, kind, msg}`** (`kind`: `invalid`, `unavailable` or `internal`; `msg`
  an i18n key). No answer within 10 s → the caller gets `unavailable` `mods.host.timeout` and a late answer is dropped.
  A second `serve` replaces the first.
- **While the host is not connected** its documents read `{"available":false,"reason":"mods.host.starting"}` (or
  `mods.host.missing` / `mods.host.failed`, as the host's state says), and an action answers `unavailable`
  `mods.host.not_running` — unless the manifest's host has `start = "action"`: then the invocation starts the program
  and waits up to 5 s for its `serve`. A connection that closes fails its pending calls with `mods.host.not_running`
  and the documents go back to unavailable; what the host published is not kept.
- **Reads and calls outward** are the manifest's `uses` (above): `sub` a named document, `act` a named action.
Pinned by `fixtures/ipc/client/{pub,serve,call_done,call_err}.json` and `fixtures/ipc/server/call.json`.

## 3. State documents (subscribe / snapshot / patch)
State is exposed as named **documents** (`config`, `theme`, `runtime.island.main`,
`svc.audio`, `svc.workspaces`, …).
```json
→ {"t":"sub","id":"1","doc":"svc.audio"}
← {"t":"snap","id":"1","doc":"svc.audio","rev":41,"data":{...}}
← {"t":"patch","doc":"svc.audio","rev":42,"ops":{"volume":0.62}}      // JSON merge-patch (RFC 7396)
→ {"t":"unsub","doc":"svc.audio"}
```
- `rev` is monotonic per document. A client that sees `rev != last+1` sends
  `{"t":"resync","doc":"svc.audio"}` and receives a fresh `snap`.
- Subscriptions are refcounted daemon-side: the first subscriber starts the backing service,
  the last unsubscribe (or disconnect) stops it (Ma).
- A `snap` **without `id`** is pushed by the server when a document is rebuilt from scratch
  (backing service restarted, compositor `Resync`): replace local state, adopt its `rev`.
- Documents never contain `null` values (absence is the only "empty"; the hub takes a `null` member out of whatever a
  writer hands it, B143); the daemon computes
  patches as the merge-patch diff of old → new, so removed fields arrive as `null` and stale
  optional members (e.g. `forced_by`) never survive.
- Several changes to one document within a tick may be coalesced into one `patch` (clients must
  not assume one patch per change).

### 3.0 `runtime.automatic` (K180)
The rules the settings make, recomputed on every config change. `rules`: `[{id, setting, icon, on, holding?, when,
then? | steps?, until?, unless?}]` — `setting` is the key that makes it (Settings opens its row), `holding` is present
where the daemon knows whether the rule holds now, and each of `when`, `then`, `until`, `unless` and every `steps` entry
is `{key, args}` (an i18n key of `i18n/<locale>/automatic.toml` and its values). Absent keys, never null (B25). Fixture:
`fixtures/ipc/server/snap_automatic.json`.

### 3.1 `runtime.layout` (K71, K72)
Where every edge surface stands, per output, computed by the daemon's layout step from config, theme tokens and the
outputs (rebuilt on any of them; nothing polls). Renderers draw it and never re-derive it: no `barH + 4` deciding where a
fillet goes. Fixture: `fixtures/ipc/server/snap_runtime_layout.json`.
- Top level: `draw` (the preset `layout.draw` in effect), `reveal_delay_ms`, `gap` (token `space.sm`), `join_radius`
  (token `radius.join`, K96), `screen_radius` (the screen's outer corners without a frame: token `radius.frame` while
  `theme.shape.screen_corners_follow`, else `theme.shape.screen_corners`; 0 = square; an output's own is `frame.screen_radius`), `bar_size`
  (`bar.height`), `outputs`.
- `outputs` maps an output name to its layout; `"*"` is the layout for an output the daemon does not know yet (a fresh
  hotplug renders from it until its own entry arrives). `"*"` is an alias, not an output: a view that lists outputs
  (Settings' output picker) skips it, here and in `svc.workspaces` (row 531).
- Every offset is in logical px **from a screen edge**; the daemon never needs the output's size.
- `frame`: `on`, `thickness`, `radius` (the inner corners, K96: token `radius.frame` while the frame is on; `join_radius` while it
  is off), `screen_radius` (the screen's outer corners on this output, K96: `radius` plus `thickness` on a framed output, `radius` otherwise, 0 under a
  square hole; `theme.shape.screen_corners` while they do not follow), `reserve`, and `band.<edge>` — the frame's visible thickness on
  each edge (0 where a docked bar is the band, and everywhere while the frame is off).
  A docked bar carries its edge's frame strip (row 492 b).
- `edges.<top|bottom|left|right>`: `bar` (a bar stands there), `size` (only with a bar), `draw` + `draw_source`
  (`auto` = followed the preset, `set` = the user's own), `visibility`, `inset` (screen edge → the surface's outer edge),
  `reserve` (this edge's whole exclusive zone, px) + `reserve_source` (+ `reserve_reason`, an i18n key, when the
  reserve is inert), `holder` (`frame | bar | dock | sidebar | module | none`: the one surface that sets the exclusive
  zone; every other surface on the edge uses `ExclusionMode.Ignore`), `zones.<start|center|end>` (ordered module
  entries `{id, kind: core|mod, mod?, provide?, group?}`; the pseudo id `mods` is already expanded, and so is a named group
  `group:<id>` — its members, each with `group: <id>`, K145), `span.start` / `span.end`
  (only on a left or right bar: its free length along its edge, px from the top and bottom — row 511).
- `groups` (K145, absent while `layout.groups` is empty): `{<id>: {name, accordion?}}` — every named group, its name (the
  id where it has none) and `accordion: true` where it folds to its first member.
- `dock`: `on`, `edge`, `draw` + `draw_source`, `visibility`, `inset`, `reserve` + `reserve_source`, `joins`
  (`frame | bar:<edge> | edge`; absent while floating), `radius` (the join's fillet and the joined dock's corners: for
  dynamic `join_radius` (K96), 0 for connected).
- `sidebars.<right|left>`: `draw` + `draw_source`, `visibility`, `width`, `inset`, `reserve` + `reserve_source`
  (+ `reserve_reason`), `reserve_open` (schema v7, row 558, I301: px from the screen edge, like `reserve` — the zone the
  edge keeps while the sidebar is out: `inset + width` for `reserve = on` with `visibility` `hover` or `empty_desktop`,
  whose `reserve` is 0 at rest and which take no part in `edges.<side>.reserve` and `holder`; 0 otherwise. Hover is
  frontend-local, so the frontend applies it: while the sidebar is out the edge's `holder` keeps
  `max(edges.<side>.reserve, reserve_open)`, and with `holder: none` the sidebar holds that zone itself), `span.start` / `span.end` (the column's free length along its side: px from the top and bottom
  edges), `joins.start` / `joins.end` (what each end meets: `frame | bar:<edge> | edge | none` — `none` is a free end with
  rounded corners, under a floating bar; absent while floating), `radius` (as the dock's: the joined column's fillets
  and free corners).
- `sidebars.<top|bottom>` (schema v9, K183): the same fields, the axes turned — `inset` from its own edge (past a docked
  bar or the band; a gap off a floating bar), `span.start` / `span.end` px from the left and right edges, `joins.start` /
  `joins.end` what its left and right ends meet (`none` both on a part of the edge), and `joins.outer` (only here) what
  its side along its own edge meets (`frame | bar:<edge> | edge | none`; `none` under a floating bar). `width` is 0:
  `height` is how far it reaches, in % of the output's height, and `length` (absent for the whole edge) the share of the
  edge it spans, centred, in % — the frontend knows the output's size. `reserve` and `reserve_open` are 0 and it takes no
  part in `edges.<edge>.reserve` or `holder`: `zone` says the space it keeps (`always`: pinned or always shown and
  keeping space; `open`: only while it is out; absent: none); its own window holds it, placed after its edge's and the
  side edges' holders.
- `island`: `edge`, `zone`, `host` (`bar` when its edge has a bar, else `module`), `draw` + `draw_source`; absent when no
  zone names `island`.
- `unplaced`: enabled modules with a glance that no zone shows (no zone names them and none holds `mods`), as module
  entries with a `reason` (`layout.unplaced.not_listed`), so Settings can offer them back (W40 pattern); `problems`: zone
  entries that cannot be drawn (`id`, `zone`, `reason`: `layout.module.unknown`, `layout.module.mod_off`,
  `layout.module.no_glance`).
- Rules the layout step settles (`crates/kurashi-layout`, unit-tested; rows 481, 510, 511): `band(e)` is 0 under a
  docked (dynamic/connected) bar of any visibility but `hidden` (a hidden bar comes out over the band); a surface that keeps space reserves `inset + size` (bar and edge-module
  group: `bar_size`; dock: `dock.icon_size + 16`; sidebar: `width`); `edges.<e>.reserve` is the largest of the frame's
  band (frame on and reserving; the frame's `thickness` under a docked bar), the edge's bar or module group, the dock
  and the sidebar there; while the frame is on and reserves, `holder` is `bar` on an edge a docked bar carries and
  `frame` on every other edge (even where its zone is 0), else the first of bar > dock > sidebar >
  module that keeps space, else `none`; every component whose visibility is `hidden` carries `reserve_reason:
  layout.reserve.hidden`; the dock `joins` `bar:<edge>` whenever its edge has a bar; floating components carry
  `radius: 0`; `unplaced` lists core modules before mod glances (K72 order); a floating bar's inset is `band + gap` and
  a sidebar under a floating top or bottom bar that is not `hidden` ends `gap` before it in every draw mode and its
  `joins` end there is `none` (I253, user decision); a side bar's `span` runs past a top or bottom bar that is not `hidden`
  (`inset + bar_size`), else from the band, + `gap` when the side bar floats (the horizontal bars own the corners). Mapping order matters on wlroots and niri alike (W43-frame probe): a zone
  holder is placed inside the zones of holders mapped before it, and its margin adds to its zone — holders keep margin 0
  on their own edge.
- `runtime.ui.shown` (K71): the `hidden` components a `layout.toggle` brought out, as `"<target>@<output>"` (`bar:<edge>`,
  `dock`, `module:<edge>:<zone>`); absent when none. A sidebar never appears here: `layout.toggle {target:
  "sidebar:<side>"}` runs `sidebar.toggle` (one truth: `runtime.ui.sidebar`, row 486/520).

## 4. Intents (high-frequency interaction)
```json
→ {"t":"intent","key":"audio.volume","value":0.6,"origin":"fe-1:slider-7","coalesce":true}
```
- `coalesce:true` → daemon keeps only the latest value per key per tick (≤ 1/frame).
- Patches caused by an intent carry `"origin"`; the originating control ignores its own echo
  while dragging and settles on the final value (optimistic UI, no round-trip lag).

## 5. Config (provenance)
```json
→ {"t":"cfg.get","id":"2","key":"bar.main.edge"}
← {"t":"cfg.val","id":"2","key":"bar.main.edge",
   "v":{"value":"top","source":{"kind":"profile","name":"kanso"}}}
// source kinds: default | theme(name) | profile(name) | nix | user | forced(name); optional
// "forced_by" / "reason" / "inert_by" appear only when set (crates/kurashi-core `Provenanced`).
// forced_by = value replaced; reason without forced_by = configured but not in effect
// (inert_by names the required key, or reason "settings.pending.restart") — K21.
→ {"t":"cfg.explain","id":"3","key":"theme.material.blur"}
← {"t":"cfg.why","id":"3","layers":[{"source":"default","value":true},
   {"source":"forced:capability","value":false,"reason":"compositor lacks ext-background-effect"}]}
→ {"t":"apply","id":"4","ops":[{"set":"bar.main.edge","value":"left"},
   {"set":"bar.main.height","value":40,"output":"DP-1"},{"reset":"theme.motion"}]}
← {"t":"applied","id":"4","rev":88,"undo":"tx-88"}
← {"t":"rejected","id":"4","errors":[{"key":"bar.main.height","code":"error.range","msg":"…"}]}
→ {"t":"apply","id":"10","ops":[…],"dry_run":true}
← {"t":"preview","id":"10","diff":[{"key":"theme.palette","before":{Provenanced},"after":{Provenanced}}]}
→ {"t":"undo","id":"5"}   /  {"t":"redo","id":"6"}     // → applied (new rev, tx id) or rejected
```
- `cfg.get` / `cfg.explain` accept `"output"` for per-output keys. `cfg.why` lists every layer
  that has the key (lowest first); exactly one entry is `"active":true`.
- `apply` is atomic: any invalid op rejects the whole batch (`code` is an i18n key). `reset` of a
  section prefix removes every user key below it. Profile loads are one transaction.
- **`config` document** (subscribe like any other):
  `{"values":{"<key>":Provenanced,…},"outputs":{"<name>":{"<per-output key>":Provenanced}},
  "history":{"can_undo":bool,"can_redo":bool,"rev":u64},"profiles":[{"name":"kanso","bundled":true},…]}`.
  `history.rev` is the config's own revision — the `rev` an `applied` answer carries — so a client can tell whether
  anyone committed after its own change (Settings' preview steps take back their own step only then; session 12).
  Patches carry only keys whose *effective* value or provenance changed. `history` follows every
  applied change, undo, redo and profile load (whoever sent it: settings, CLI, another client);
  `profiles` is what `profile.list` answers, kept current when profile files appear or go (file
  watcher). Both added in session 5 (K27, CONTRACT rows 21–22); pinned by
  `fixtures/ipc/server/snap_config.json`.
- Profile actions (`profile.list/preview/load/save`) answer errors with `msg` = an i18n key
  (`config.error.*`, like the mods actions), never English text (K27). `preview` and `load` also answer
  `not_applied` (§6, I35); the file actions and `settings.open` are in §6.
- **`schema.settings` document**: settings metadata generated from the schema (pages → sections →
  rows, control kinds, couplings). Shape owned by `kurashi-schema`, frozen with it.
  Mod settings (K22) add one page per enabled mod with settings: id `mods.<id>`, `label` = the
  manifest name (i18n key or plain text); a disabled mod's keys carry `reason: "mods.disabled"`.
  W102 (the schema's page catalogue, `kurashi_schema::v1::CATALOGUE`; docs/ux/settings-rework.md): the document gains
  `groups: [{id, label}]` (the sidebar's headings in order: `look`, `shell`, `system`; `label` = `settings.group.<id>`);
  each core page `group`, `icon` (a Material Symbols name), `related: [page ids]` and, where the page configures a
  surface, `open: {action, args}` (the action that shows it: `appearance.open`, `island.expand`, `quick.toggle`,
  `layout.toggle {target: "dock"}`, `launcher.toggle`, `notifications.center`); each core section `icon`. Pages and
  sections come in the catalogue's order. A mod's page has none of these (Settings puts it in its Mods group). New page
  ids `effects`, `quick`, `windows`; every earlier page id stays. Pinned by
  `crates/kurashi-schema/tests/golden/settings_meta.json`.
- **`mods` document** (K25, session 5 — implemented in wave 10): entries gain `running: bool` and, for
  enabled native mods, `qml: {"<provide>": "<file url>"}` (K26); `state` `disabled` means *loaded, off*.
  Loaded/on are config lists `mods.loaded` / `mods.enabled` (MODS.md "States"); actions `mod.load`,
  `mod.unload`, `mod.enable`, `mod.disable` `{id}`. A refused native enable leaves the mod `disabled` with
  `errors: [{key, path: "enable", detail}]` (`mods.error.not_declared|duplicate|enable_failed`). Disabling a native mod
  sends each of its documents a last `snap` `{available:false}`, then the document is gone (`unknown_doc`): a client
  must `unsub` it before subscribing again. `schema.settings` mod pages carry `"mod": "<id>"`
  and exist for every loaded mod. Pinned by `fixtures/ipc/server/snap_mods.json`.
- **`runtime.slots` document** (K28): `{"<slot>": [{"mod": "weather", "qml": "file:///…/qml/slots/clock.expanded.aside.qml",
  "ready": true}]}` — enabled mods' contributions per slot, ordered by mod id; `ready` = the mod's primary document (its first registered service, `mod.<id>`) is
  `available === true`; an entry is listed only while its `qml/slots/<slot>.qml` file exists; `reason?` (i18n key, row 72) while the mod says
  the contribution needs setup (`ModCtx::slot(name).set_reason`). Slots: `clock.expanded.aside|day|daymark|footer` (`daymark`: one
  instance per day cell with `date`, row 71), `media.expanded.below|backdrop`,
  `notifications.expanded.header`, `quick.tiles`, `lock.aside`. A mod face (`island-face:<name>`) appears in
  `runtime.island.main.faces` like a core face; the `mods` doc `qml` map names `island-face:<name>` →
  `qml/Face.qml` and `island-face:<name>:expanded` → `qml/FaceExpanded.qml`.
  Order (row 396): `mods[].provides` keeps the manifest's order; the `qml` map's keys are sorted and carry none, so a
  consumer that lists a mod's contributions (the desk's cards) orders them by `provides`.
- **Choices from the daemon (I9)**: a `schema.settings` row whose key declares
  `#[kurashi(choices_from = "<source>")]` carries `choices_from` and the resolved
  `choices: [{value, label, enabled?, reason?, group?}]` (`group`: a style's or look's category, K53) (`enabled:false` + `reason` (i18n key) for an option that
  cannot work now, e.g. a backend that is not installed). `control` is `select` for a string, `pick_list`
  (ordered subset) for a string list. The daemon re-publishes `schema.settings` when a source changes.
  A configured value outside the current set keeps its value and is reported inert (`reason`
  `settings.choice.unavailable`, K21) instead of being rejected.
- **Records (K38, MODS.md "Records", rows 96–97)**: a `schema.settings` row with `type`/`control` `records` carries
  `record: {fields: [{key, type, required, default?, label, pattern?, schemes?, choices?: [{value, label}],
  range?}], unique?, item_label}`; its `default` and every value (`cfg.get`, `cfg.explain`, the `config` document)
  are arrays of objects with every declared field present (absent optional fields take their defaults on read and
  write). A refused records value keeps the `rejected` shape; its `key` names the row and field,
  `mods.<id>.<key>[<n>].<field>` (`[<n>]` alone for a row that is not a table; a repeated `unique` value names the
  later row), and `code` is `error.config.record_<problem>`. One error per op (the first problem).
- **`i18n` document**: `{"locale":"ja","fallback":"en","strings":{"<key>":"<text>"}}` — the
  frontend never reads `i18n/*.toml` itself.

## 6. Actions & queries
```json
→ {"t":"act","id":"7","action":"island.next","args":{"island":"main"}}
← {"t":"done","id":"7"}                      // or {"t":"err","id":"7","kind":"...","msg":"..."}
← {"t":"done","id":"11","data":{…}}          // actions may return data (e.g. profile.preview)
→ {"t":"query","id":"8","kind":"launcher","q":"fire"}
← {"t":"results","id":"8","items":[...]}    // stale ids are dropped by the client
```

Launcher rows (W37, rows 405, 407): app rows carry `icon_path` (an absolute file path resolved by kurashid from
`theme.icon_theme` or the desktop's theme, its inherited themes, hicolor and pixmaps; `null` when none has the icon —
the frontend draws its letter tile). The `>` command mode lists "Shortcut settings" (id `settings:keys`) and, when the
query names one, "Settings: <page>" rows (id `settings:<page>`, a schema page or `mod:<id>`); `launcher.launch` of a
`settings:<page>` id sends `settings.open {page}`. K162: a declared `>` command that needs words and has none yet
(`> task`) is a row of kind `fill` (id `fill:<action>`), whose `fill` is the query the launcher puts into its field
(`"> task "`); the launcher does not launch it. A query that starts with the prefix of a mod that is installed and
switched off gets one row (id `settings:mods`, `mod: <id>`) that says so and opens Settings' Mods view. Rows of kind
`mod` and `fill` carry a Material Symbols name in `icon`.

Layout actions (K71): `layout.toggle {target, output?}` brings a `hidden` component out or puts it away (targets as in
`runtime.ui.shown`, plus `sidebar:<side>` — `left`, `right`, and since K182 `top` and `bottom` — which runs `sidebar.toggle {side, output?}`; the focused output when `output` is absent; refused with `layout.error.target` for a target that is
not on that output); `layout.bar.move {from, to, output?}` moves a bar and its zones from one edge to another in one
undoable change; modules `to` already showed on their own stay, after the bar's, so a move loses none (refused with
`layout.error.edge_taken` when `to` has a bar). The action registry is a query:
`{"t":"query","id":"9","kind":"actions"}` → `{"t":"results","id":"9","items":[{"id":"island.next","args":"{island?}","help":"…"}]}`
(`help` an i18n'd line); `kurashi act --list` prints it. K154 (additive): an action a mod declares (`[[action]]`,
MODS.md "Actions") also carries `schema` (its arguments: `[{name, type: bool|int|float|string|enum|output, default?,
optional?, range?, choices?, rest?}]`; absent while they are not described), `icon`, `command` (the word(s) of its `>`
command) and `mod`; `args` is then derived from the schema. The daemon checks a declared action's arguments before its
handler runs and fills the defaults in: a missing required one, a wrong type or a value out of range is `invalid` with
`error.args.invalid` (the daemon's log names the argument). The launcher's `>` mode lists the declared commands after the shell's own; a row's
id is `cmd:<action>` or, with arguments from the rest of the line (`> timer 5`), `cmd:<action>\t<json>`, and
`launcher.launch` runs the action with them.

The `mods` document: I605 (additive) an entry carries `dir`, the mod's folder; `mod.open_folder {id}` opens it in the file manager (only a folder the registry holds). K170 (additive): an entry of a mod that declares `preview = true` carries `preview: true` (work in progress; absent otherwise). The Anki mod's documents `mod.anki` and `mod.anki.review` (K172) are described in MODS.md "Anki". The Automations mod's documents `mod.automations` and `mod.automations.editor` (K175) are described in MODS.md "Automations"; a mod with the capability `automate` reaches any document and any action outside the daemon's `never` class (MODS.md "Reach"), and the daemon answers its call of a `never` action with `invalid` `mods.reach.never` (in the daemon, not on the wire: no message changes shape, K17). The `mods` document (K25; K154, additive): an entry also carries `icon` (the manifest's Material Symbols name) and
`menus: [{at, action, label?, icon?, args?}]` — its `[[menu]]` rows with the label and icon each shows (the row's own,
else its action's); a menu draws the rows of the enabled mods whose `at` is its point (`module`, `desktop`, `bar`).
Pinned by `fixtures/ipc/server/snap_mods.json`. The `i18n` document also holds each discovered mod's own strings
(`<mod>/i18n/<locale>.toml`, keys under `mod-<id>.` or `mods.<id>.` only).

Appearance actions (K53): `theme.style.apply {name}` and `theme.look.apply {name}` reset the user's values of the
kind's keys (`STYLE_KEYS` / `LOOK_KEYS`, `kurashi-theme::appearance`) and set `theme.style` / `theme.look`, as one
undoable change; they answer `{rev, undo}`. Applying the current style again is "reset to the style". Refusals:
`config.error.appearance_name` (no name), else the config's own op error codes. K55: a style's apply also resets
`theme.colors.scheme` (it follows the style); `theme.scheme.restore {}` sets the mode the user had before back
(`{rev, undo}`; refused with `config.error.no_scheme_before` while the user's own mode holds). K59: a look or style
takes the material over the same way (`theme.texture.{kind,strength,scale,wrinkles,tint}`); `theme.texture.restore {}`
sets the user's own material keys back (`{rev, undo}`; refused with `config.error.no_texture_before`).

Profile and Settings actions (session 5, W14; I25, I35, I36):
- `profile.preview {name, sections?}` and `profile.load {name, sections?}` answer, besides the diff or
  `{rev, undo}`, `not_applied: [{key, output?, reason, forced_by?}]`: the entries the profile sets that a
  forced layer holds back (`_managed.enforce` Nix values, capability and accessibility pins). `reason` is
  an i18n key (`config.forced.nix_enforced`, `settings.inert.overridden_by`, else `config.error.forced`);
  `forced_by` names the pin when one is set. The value in effect stays the forced one. K36 (B13): a load is an
  **overlay** — it replaces only the keys the profile sets (within `sections`): their user values on every output
  and earlier profiles' entries for them; every other user change and profile entry stays. A key a forced layer
  holds back keeps its user value. K167: a **snapshot** (every profile `profile.save` writes; a file in the user's
  profiles folder without a `_profile` table) does the same for every key of the sections it was saved with, so a
  key it does not name goes back to what lies beneath (the look, Nix, the default): the shell is as it was saved. A
  bundled profile, or a file that says `[_profile] kind = "overlay"`, stays an overlay. The preview, the load and both
  `profile.import` replies also carry `kept_user` (how many user changes the load keeps) and `kind` (`snapshot` |
  `overlay`); the load and the import's apply carry `not_restored: [{file | state, reason}]` — a pack file of the
  user's own the profile carries that could not be written (`config.profile.file_refused`, `…file_unwritable`), a
  mod's state its mod refused (`mod-wallpaper.profile.missing`); `[]` when everything came back. A diff entry whose value stays and only its source changes carries
  `same_value: true` (I64; absent otherwise — pinned by `fixtures/ipc/server/preview_same_value.json`).
- `profile.export {name, path}`: writes profile `name` (user or bundled) to the absolute `path` as a profile
  file with everything it holds (K167): per-output values, places (a path under the home folder written as `~/…`),
  its `_profile` table. Answers `{path, left_out: []}` (`left_out` stays for v1 clients; nothing is left out since
  K167).
- **Profile files (K167).** A reserved table `_profile` holds `kind` (`snapshot` | `overlay`), `sections` (the
  sections a snapshot covers; absent = all) and what the daemon restores beside the settings: `files`
  (`{"<styles|looks|palettes|motion>/<name>.toml": text}`, the user's own packs the saved state names, with the packs
  they name; written back before the settings take effect, an existing file with other text kept as
  `<file>.bak-<date>`; a path outside those four folders is refused) and `state` (`{"<mod>:<name>": value}`, a mod's
  `profile:<name>`, MODS.md "Integration contract"; a mod that is off gets it at the enable the load brings).
- `profile.import {path, apply?}`: reads the profile file at the absolute `path` (its name is the file stem,
  checked like a profile name; a stem that names a saved or bundled profile is refused, `invalid`
  `config.error.profile_name_taken`, row 101). Without `apply` it changes nothing and answers the review
  `{name, diff, not_applied, diagnostics}` (`diagnostics`: the file's skipped entries, `file`, `key`, `reason`).
  `apply: true` loads it as one undoable transaction (`{name, rev, undo, not_applied, diagnostics}`); a file
  that is not there or not a file is `config.error.profile_unreadable`, a relative path `config.error.profile_path`.
- `tray.menu.open {id}` also takes `module:<id>` (K90): the `tray` panel then shows that bar module's own options, the rows of
  `schema.settings` whose `modules` lists it (a mod's widget: its page). `runtime.ui.tray` carries the same id.
- `settings.open {key?, page?}`: opens Settings (the Quickshell window in `settings/`) on the setting `key`, or on
  the page `page` (a schema page id such as `keys`, `mod:<id>`, `mods` for the Mods view (K162) or `mods.new`; I40)
  when no `key` is given. A window
  that runs jumps to the row (`qs -p <dir> ipc call settings jump <key>`, or `… settings page <page>`); otherwise one
  starts with `KURASHI_SETTINGS_KEY=<key>` (or `KURASHI_SETTINGS_PAGE=<page>`) (detached, no shell). An unknown page is
  `invalid` with `error.settings.unknown_page` (`{page}`). Answers `{opened: "launched"|"jumped"|"open"}`; `open`
  is a running window and no key. An unknown key is `invalid` with `error.config.unknown_key` (the schema's
  message, `{key}` filled in). `unavailable` with `error.settings.not_installed` (no `shell.qml` in the
  package's `settings/`) or `error.settings.no_runtime` (no `qs` on the daemon's PATH). With both, `key` wins. A page
  is checked against the page ids of the published `schema.settings`; `mod:<id>` needs the page `mods.<id>` (the mod
  is loaded); `@`-pages and a bare `mods.<id>` are unknown; a page that is not a string is `error.args.invalid` (row 386).
  W77: a running Settings is asked `… settings open` (not `current`) when no key or page is given, so a process that runs
  only for a sidebar's dock shows its window.
- `settings.dock_hover {inside}` (K149, session 32): Settings' dock reports the pointer on it (on change); sets
  `runtime.settings.hover` while a dock is there, removes it otherwise; `inside` missing or not a bool is
  `error.args.invalid`. Answers nothing.
- `settings.dock {output, x, y, width, height, radius?}` (W77, K146): a sidebar section `settings` rests and Settings is
  to show over its well — the well's rect on `output`, logical px from the output's top-left corner, zones ignored (the
  shell measures it: the sidebar window's origin on the output plus the well's place in it); integers, `x`/`y` ≥ 0,
  `width`/`height` ≥ 1, `radius` the well's corner — or `settings.dock {}`: the well is not at rest (closed, sliding,
  scrolled, covered). The rect is kept in `runtime.settings.dock` (the last rest wins; `{}` removes it). A rest starts
  Settings when none runs (`qs -p <dir>` with `KURASHI_SETTINGS_DOCK=1`, detached); the process the daemon started is
  tracked until it exits, so rests while it starts never start a second. Answers `{docked: true, opened: "launched" |
  "running"}` or `{docked: false}`; a rect that is not one is `error.args.invalid`; `unavailable` as `settings.open`
  (`error.settings.not_installed`, `error.settings.no_runtime`), and then nothing is written. Settings maps its dock host
  while `dock` is there; a process started for the dock ends itself a minute after the dock goes (K139's minute).
- Island face offers (`schema.settings`, `island.main.faces` and the like): each face carries a label, the
  catalogue key `config.face.<id>` for a core face and the providing mod's name for a mod's face (I37).

**The Mod Editor's four (K154, W94; docs/ux/mod-editor.md).** The page, `kurashi mod new|check` and these share one
generator (`kurashi_mods::scaffold`) and one ruleset (`kurashi_mods::check`); none holds a list of its own.
- `{"t":"query","id":"20","kind":"points"}` → `items`: the registry of extension points in the order the docs list
  them: `{id, kind: "variant"|"slot"|"menu"|"reach"|"feed", fill, about, expected, part?}` — `fill` is how a manifest fills it,
  `expected` whether a placeable module must ship it or say why not (`[skips]`), `part` the scaffold's part that makes
  it (absent where the scaffold has none).
- `mod.check {id}` checks an installed mod's folder; `mod.check {spec}` checks a draft **without writing it** (the
  files are generated into a temporary folder, checked, removed). `spec` is the scaffold's: `{id, name, icon,
  description, with: [part…], uses: [entry…], host?: "python", skips?: {variant: reason}}` — `skips` are the author's
  own lines for the variants the mod does not ship (`[skips]`), in place of the template's. Answer `data`: `{id, passed,
  errors, notes, rules: [rule…], findings: [{rule, level: "error"|"warn", at, detail}], files?: [{path, text}]}` —
  `rules` is every rule the check holds a mod to, in list order (`kurashi_mods::check::RULES`; one with no finding is
  met; `mods.check.<rule>` names each); `files`, a draft's tree, is for the page's preview. A spec the scaffold refuses
  is `invalid` with its key (`mods.new.error.id_invalid`, `…name_empty`, `…icon_invalid`, `…part_unknown`,
  `…nothing_chosen`, `…id_taken`, `…skip_empty: <variant>` for a reason given empty).
- `mod.new {spec}` writes the mod into the user's mods folder (`$XDG_DATA_HOME/kurashi/mods/<id>/`: a temporary folder
  beside it, then a rename — nothing half-written), rescans, and answers `{path, check}`. Refused as `mod.check`'s
  draft is, and with `mods.new.error.write` (`unavailable`) when the folder cannot be written. The mod is `available`;
  nothing is enabled.
- `mod.rescan {}` reads the mod roots again without a restart: a new folder appears as `available`, a removed one
  goes (an enabled mod whose folder went is disabled first), a changed manifest is read again, and a mod's own strings
  join `i18n`.
Pinned by `fixtures/ipc/client/{query_points,act_mod_check,act_mod_new,act_mod_rescan}.json` and
`fixtures/ipc/server/{results_points,done_mod_check,done_mod_new}.json`.

## 7. Errors & lifecycle
`{"t":"err","id"?, "kind":"invalid|unknown_doc|unknown_action|unavailable|forbidden|internal","msg":"…"}`
(`forbidden`: outside a scoped connection's scope, §2).
Keepalive: `ping`/`pong`. Shutdown: `{"t":"bye","reason":"shutdown"}`; clients reconnect with
backoff (250 ms → 4 s) and show a veil after 2 s disconnected.
A client that stops reading lets its reply queue fill (1024 messages): the daemon sends
`{"t":"bye","reason":"overflow"}` and closes; treat any `bye` as end of session and reconnect.
If a connection falls behind the broadcast ring, the daemon re-sends a full `snap` (no `id`) for
every document that connection subscribes; clients already resync by revision.

`svc.network` `{state, wifi_enabled, primary?:{kind, name, strength?}}` with action `network.wifi {on}` (sets NM `WirelessEnabled`; refusal → `unavailable` + i18n key; the document follows NM, never optimistically). `svc.power` `{available, present, on_battery, percent?, state?, time_to_empty_s?, time_to_full_s?}`. K66/row 103: `svc.network`, `svc.bluetooth`, `svc.audio`, `svc.power`, `svc.brightness` and `svc.notifications` carry an additive `forced_by` (string, absent when not forced) — the config layer (`nix`, `managed`, a mode such as `accessibility`) that holds the service's switch through a forced key; the quick tile is then inert with "Set by {by}". Also on `svc.idle`, `svc.nightlight`, `svc.recorder` (row 417). The switch keys today (row 408, `kurashid::wiring::SERVICE_SWITCH_KEYS`): `svc.notifications` ← `notifications.dnd` (a forced value is put in effect; `notify.dnd` is refused with `error.notify.dnd_forced` while forced) and `svc.nightlight` ← `night_light.enabled`; the other services have no config switch, so their `forced_by` stays absent.

Further kurashid documents (wave 7): `svc.tray` `{available, items:[{id, title, icon_name, status,
has_menu, item_is_menu?, icon_pixmap?, tooltip?, icon_theme_path?}]}` (`item_is_menu`: SNI `ItemIsMenu`,
present only when true — the item only offers its menu, so a left click opens it; row 20) with actions `tray.{activate,secondary,scroll,
menu,menu_event}`; `svc.bluetooth` `{available, powered?, discovering?, devices?:[…]}` with actions
`bluetooth.{power,connect,disconnect,scan}`. Both start on first subscriber; their actions never
start them (`error.service.not_running`). Shapes pinned by `fixtures/ipc/server/snap_{tray,bluetooth}.json`.

## 8. Probe subset (M0 bake-off, served by `kurashi-mock`)
| Document | Shape |
|---|---|
| `theme` | `{"tokens":{"color.surface":"#1c1b22","color.on_surface":"#e8e3d8","color.accent":"#c1323b","color.surface_alpha":0.82,"radius.md":12,"space.md":8,"font.family":"Inter","font.size.md":13,"motion.standard_ms":220,…},"notes":[{stage,text}],"appearance":{"style":"washi","look":"washi","palette":"wa-iro","scheme":"auto","scheme_effective":"dark","scheme_detail":"os","scheme_before":null,"overrides":["theme.chrome"]}}` — K53: `appearance.overrides` = the `STYLE_KEYS` set by the user or a profile (differences from the style). K55: `scheme` is the mode (`auto`, `wallpaper`, `dark`, `light`), `scheme_effective` what it resolved to, `scheme_detail` why (`os`, `os_unknown` (mock), `os_unknown_sun` / `os_unknown_day` (I156: no preference — light by day, dark at night), `wallpaper`, `wallpaper_waiting`, `""` for a picked one), `scheme_before` the user's mode a style took over (`null` while the user's own holds). K50/row 140: token `decor.frame` names the look in effect's frame component (`""` = none); the frontend loads `components/frames/<Name>.qml` by it. K59: `appearance.texture_before` = the user's material keys a look or style took over (`{"theme.texture.kind": "leather", …}`, `null` while the user's own holds); tokens `texture.*` and `light.*` as DESIGN-SYSTEM "Texture and light" (always present; `texture.map` `""` and `texture.amp` 0 without a texture, also while a tile is generated); notes of stage `texture`. K60: stage `ink` notes the text colour. K61: `appearance.light_colors` `{natural, white, warm, cool, custom}` (hex, row 340); tokens `texture.{depth,shadow,height_map,relief_px,lit,controls,sheet}`, `light.{pin,beam}`; light mode `spotlight`. K62: tokens `pen.line`, `pen.{pressure,breaks,fade,wobble}`, `pen.text_{pressure,breaks,fade,wobble}` K67 (row 420): `shadow.dx`, `shadow.dy`, `shadow.alpha_scale` (DESIGN-SYSTEM §7). K81 (W53, rows 590–623): `decor.<key>` for every `[decor]` key of DESIGN-SYSTEM §4 (published always, `""`/default when the look names none) and `decor.<slot>` for every slot; choices may grow (`motion.style` `stepped`/`bleed`, `focus.style` `brush`, `field.form` `filled`); goldens `crates/kurashi-theme/tests/golden/styles/*.json`; bundled palettes `phosphor`, `phosphor-amber`. K82: decor keys `elevation.blocks`, `elevation.icons` (0–1) and `progress.form` (`pill` \| `m3`); `appearance.overrides` may now name every look key and `title_bar.buttons` (STYLE_KEYS grew). K83 (W59, `docs/tasks/W59-motion-engine.md` "Tokens"): `motion.profile` is a motion pack id (today's four plus `reduced` and the packs'); new token families beside today's (which stay, derived): `motion.curve.<open\|close\|fast\|effects>` = `{kind: cubic\|spring\|spring_q\|steps\|none, ms, points?\|response?+bounce?\|spring?+damping?\|n?}`, `motion.profile_curve.<role>` (the same shape, the profile alone: no user curve or duration), `motion.form.<surface>.<open\|close>` (form id; surfaces `island panel peek launcher centre toast sidebar dock bar osd menu dialog`), `motion.form_params.<form>` (object), `motion.accent.{squash,jelly,overshoot_cap,stagger_ms,content,shadow}`, `motion.forms` (meta per form: `{family, surfaces, retarget, overshoot, flags, tier, available}`), `motion.recipe.<id>`. Config value type `curve` (Settings control `curve`): the grammar of `kurashi_motion::curve`. K86: `motion.forms` meta gains `pace` (a duration factor the form's Driver stretches the curves by); every form but `liquid` lists all twelve surfaces; config key `theme.motion.timing.preset` (choice source `motion.timings`: `""` + the timing-only packs); `motion.profiles` offers carry `group` `full` \| `timing`. |
| `theme` tokens (K87) | `media.tint` (the cover colours in effect as one string, `""` otherwise; a change is what `ColorBlend.qml` blends), `media.blend` (`fade`, `wheel_closest`, `wheel_furthest`, `direct`; `direct` under reduce motion), `media.blend_ms`. `appearance.scheme_detail` adds `media`. |
| `theme.previews` | `{"styles":[{"name":"washi","category":"inspired","look":"washi","palette":"wa-iro","frame":"","tokens":{"color.surface":…,"chrome.style":"line","radius.lg":…,"font.family":"Noto Serif",…}},…],"looks":[{"name","category","frame","tokens"}],"palettes":[{"name","tokens"}]}` — K53 (was `theme.decors`, K45/I104): preview cards resolved from each pack alone — a style whole, a look in the palette and scheme in effect, a palette in the look and scheme in effect. Its own document so only Settings receives it |
| `svc.clock` | `{"hh":"14","mm":"07","date":"2026-10-09","weekday":"Fri"}` (patch once per minute; kurashid sends `weekday` in its locale from i18n domain `clock`) |
| `svc.workspaces` | `{"outputs":{"<name>":[{"id":1,"idx":1,"focused":true,"occupied":true},…]},"tasks":{"<name>":[{"id":40,"app_id":"firefox","focused":true},…]}}`. `tasks` (session 9, K44) lists the windows of each output's active workspace in id order (`"*"` = the focused output's); no titles (they churn). K51: `windows` = every window `[{id, app_id, workspace, output, focused}]` (id order) for the dock; action `window.close {id}`. Actions `workspace.focus {id|idx}`, `window.focus {id}`. W36 (rows 390–392): every entry of `windows` and `tasks` carries `urgent` (bool; niri `is_urgent`, sway/Hyprland urgency); action `window.move {id, workspace}` (`workspace` = a workspace id; the focus follows the window); action `window.title {id}` → `{title}` (`null` for an untitled window; refused `invalid` for an unknown id) — the bar's peek fetches one title on a pointer rest, so titles never enter the document. K169: `sharing` (bool) — the screen (an output or a window) is being shared (niri's casts: a portal's PipeWire stream or a recorder's screencopy; a paused cast is not sharing); **absent** where the compositor does not report casts (sway, Hyprland), so a reader can say it cannot tell |
| `theme` tokens (K93) | `font.mix.file` (the generated font, "" while off or building), `font.mix.family`, `font.mix.state` (`off` `building` `on` `too_few` `failed`), `font.mix.missing` (families not installed). `font.mix.preview {fonts}` builds a mix for Settings: `{file, family, missing}`. |
| `svc.previews` (K92) | `{"available":true,"windows":{"<id>":{"path":"…/kurashi-previews/w-4-5.png","w":219,"h":300,"at":1793961545457}},"workspaces":{"<id>":{"still"?:{path,w,h,at},"windows":[ids in column order]}}}`. Refcounted: a subscriber is what makes it capture. `preview.refresh {output?}`: the pointer reached the bar. `ui.peek` sources `window:<id>`, `workspace:<id>` show them. |
| `svc.audio` | `{"volume":0.5,"muted":false}`; accepts intent `audio.volume`. kurashid adds `available`, `sinks:[{id, name, description, default}]` and action `audio.sink.default {id}` (quick settings, K24). W13 adds `sources:[{id, name, description, default}]` (inputs, monitors left out), `source` (the default input, with `volume` and `muted`) and `streams:[{id, app, icon?, volume, muted}]` (playing applications, PulseAudio sink inputs); all three absent while audio is unavailable. Actions `audio.source.default {id}` (`error.audio.no_such_source`), `audio.stream.volume {id, value}` (`0..1.5`; `error.audio.no_such_stream`), `audio.stream.mute {id, on?}` (flips without `on`), `audio.mic.mute.toggle`. Unknown ids are refused by kurashid before the server is asked |
| `svc.network` | `{state, wifi_enabled, primary?:{kind, name, strength?}, airplane?}` (`svc.network` in §7). W13 adds `airplane` (true only while wifi and mobile broadband are both off; absent when mobile broadband's switch cannot be read). Actions `network.wifi {on}`, `network.airplane {on}`, `network.disconnect` (deactivates the primary; nothing connected is not an error), `network.connect {ssid}`: a saved network joins; any other is `unavailable` with `error.network.needs_secret` (secured, not saved), `error.network.not_saved` (open, not saved) or `error.network.not_found` (not in range). Refusals `error.network.refused`, failures `error.network.unavailable`. The document follows NetworkManager, never the call |
| `svc.network.scan` | `{available, networks?, reason?}`. `networks`: each SSID once (its strongest access point), `[{ssid, strength, secure, known, active}]`, the active one first, then by strength; `known` = a saved profile for it. Refcounted (K-card W13): the first subscriber starts a rescan at once and one every 15 s, the last unsubscribe stops them (Ma). Until the first answer the document is `{}`. `available:false` with `reason` (i18n key: `error.network.wifi_off`, `error.network.no_wifi_device`, `error.network.unavailable`) when nothing can be listed; `networks` is then absent |
| `svc.power` | `{available, present, on_battery, percent?, state?, time_to_empty_s?, time_to_full_s?, profile?, profiles?, profile_reason?}` (the UPower part as in §7). W13 adds the power-profiles-daemon part (`net.hadess.PowerProfiles`): `profile` (active) and `profiles` (offered, daemon order, e.g. `["power-saver","balanced","performance"]`). While the daemon is absent they are left out and `profile_reason` (`error.power.profiles_unavailable`) says why. Action `power.profile {name}`: a name the daemon does not offer is `invalid` (`error.power.no_such_profile`); `error.power.refused` and `error.power.unavailable` otherwise |
| `svc.idle` | K47 (W23-system): `{"enabled":true,"stage":"active"\|"dimmed"\|"locked"\|"screen_off","caffeine":false,"inhibited":false,"inhibitors":[{"who":"firefox","why":"video"},…],"next":{"stage":"locked","in_s":42}?}` — the daemon's idle policy over `ext-idle-notify-v1` (the compositor already honours apps' idle-inhibit), plus its own inhibitors: caffeine, media playing (`idle.inhibit_while_media`), logind idle inhibitors. `next` only while a timer runs. Actions `idle.caffeine {on?}` (toggle without `on`), `idle.lock_now` |
| `svc.nightlight` | K47: `{"available":true,"reason"?:key,"enabled":false,"active":false,"temperature":4000,"schedule":"manual","start"?:"20:00","end"?:"07:00","next_change"?:"20:00"}` (I130: `start`/`end` = the night in effect — the times by hand or sunset/sunrise) — `active` = the night colours are on right now. The daemon runs `wlsunset` while enabled (refcount: none — an effect that is on runs; off = no process). `available` false + `reason` when wlsunset is missing or the schedule `sun` has no place. Action `nightlight.toggle {on?}` (sets `night_light.enabled`) |
| `svc.location` | W92, K159: `{"available":true,"lat":35.01,"lon":135.77,"name":"Kyoto","source":"mod:weather"}` — the place in effect for the core's own readers (the night light's sun schedule, the light's daytime). `source` = `config` (set by hand: `location.manual` with `location.latitude` / `location.longitude`; `name` is then empty) or `mod:<id>` (the first enabled mod that offers one with `location:<name>`, `ModCtx::location`). No place: `{"available":false,"reason":"power.location.none"}`. Event-driven: a change of the setting, of a mod's offer or of the mods that are on; never polled. Fixture `server/snap_location.json`. |
| `svc.ambient` | W103 (docs/ux/time-and-weather.md "Ambient time"; draft decision in the brief): `{"available":true,"current"?:{"by":"timer:session","mod":"timer","level":"session","role":"accent","label":"Focus · Write the report · 2 of 4","icon"?:"self_improvement","start_ms"?:…,"end_ms"?:…,"value"?:0.4,"pulse"?:true,"until_ms"?:…},"others":[Claim…]}` — the mods' ambient claims (`ambient:<name>`, `ModCtx::ambient`), one shown at a time: the highest `level` (`alert` > `session` > `schedule` > `sky`), then the newest raise; the rest in `others` in that order. `role` is a theme colour role (`accent`, `secondary`, `tertiary`, `warning`, `error`), never a colour. A running span (`start_ms`, `end_ms`) fills with its elapsed share (the views interpolate), `value` holds a share, neither is a mark. An `alert` always carries `until_ms` (cut to 60 s from its raise); a claim ends by itself at `until_ms` (one daemon timer, the earliest end); a mod switched off takes its claims with it. Drawn where `clock.ambient` says (`edge` — round the window cut while the frame is on, else along each bar's inner edge —, `fill`, `off`, line width `clock.ambient_width`); the clock's card names it. Event-driven, never polled. Fixture `server/snap_ambient.json`. |
| `svc.keyboard` | K47: `{"layouts":[{"name":"English (US)","short":"us"},…],"current":0}` from the compositor (niri `KeyboardLayoutsChanged`/`Switched`). Actions `keyboard.next`, `keyboard.set {index}` |
| `svc.recorder` | K47: `{"available":true,"backend":"gpu-screen-recorder","recording":false,"since_ms"?:…,"file"?:"/…/kurashi-2026-10-21_10-00-00.mp4","reason"?:key}`. Actions `recorder.start {output?}`, `recorder.stop`, `recorder.toggle`; screenshots through the compositor: `screenshot.screen`, `screenshot.window`, `screenshot.region` (niri's own UI and clipboard) |
| `daemon` | `{"version":"0.4.0","user":{"name":"aki","full_name":"Aki Tanaka","icon":"/var/lib/AccountsService/icons/aki"}}`: the daemon's version, and who the session belongs to (K163): the login (`""` when the environment names none), the full name from the account's GECOS field (`""` when it has none) and the account's picture (AccountsService's, else `~/.face`, `~/.face.icon`; `null` when there is none). Read once at start. Pinned by `fixtures/ipc/server/snap_daemon.json`. |
| `runtime.island.main` | `{"face":"clock","faces":["clock","media"],"reason":"default","pinned":false,"overflow":0}`; W13 adds `secondary?` (the next live activity of another face, minimal beside the pill), `until?`, `detail?` (`{face: peek line}`, composed by the daemon) and `stale_at?` (`{face: wall-clock ms}`: the face's content is only "as of" that time). `detail` and `stale_at` list the live faces and the shown face, and are absent when empty; `overflow` counts live activities beyond `face` and `secondary`. Core transient faces: `volume` (kind `volume`; `detail` names a moved or non-usual output), `brightness`, `power` (kinds `power`: charger in or out, with charge and time left or to full; `battery`: low at 10 %, critical at 5 %, once per crossing), `bluetooth` (a device connected, with its battery). Actions `island.next`, `island.prev`, `island.pin`. Pinned by `fixtures/ipc/server/snap_island.json` K68 (rows 450–453): with a list of the user's (any source but the schema default) `faces` holds only the listed faces (system transients — volume, brightness, power, Bluetooth — stay governed by `island.main.system_events`) and `unlisted` (absent when empty) names the registered faces it leaves out, which Settings offers back; at the schema default every face shows and the list only orders. Wave 42 (rows 451, 452): a list that names no registered face (only mods that are off) shows its fallback face alone — `island.main.default` when registered, else the first registered face by id — as a list of that face would; a card open on a face the island stops offering closes (`runtime.ui` `panel`/`face` `""`, `popup` false), as a collapse does. |
| `svc.media` | `{available, title, artist, playing, player, rate, can:{seek,next,prev,play,pause}, players:[{id,name,playing,active}], position_us?, position_at_ms?, album?, length_us?, art_url?}`. W13: `position_us` is the shown player's `Position` (µs) and `position_at_ms` the wall clock (ms since the epoch) of its read. MPRIS does not signal `Position`, so kurashid reads it only when the shown player changes, its track, play state or rate changes, it sends `Seeked`, and at the first subscription: never on a timer. The view interpolates from (`position_us`, `rate`, `position_at_ms`) while `playing`; no `length_us` (a live stream) means no progress. `rate` is 1.0 when the player does not report one. `can` follows the player's `CanSeek`, `CanGoNext`, `CanGoPrevious`, `CanPlay`, `CanPause`. Actions `media.play_pause`, `media.next`, `media.prev`; `media.seek {offset_us}` (relative) and `media.set_position {us}` (absolute, on the shown track, which needs its `mpris:trackid`): both refused with `unavailable` and `error.media.cannot_seek` while `can.seek` is false, and `unavailable` `error.media.no_player` while no player is shown; bad values are `invalid` `error.args.invalid`. `media.player.select {id}` shows a listed player (`invalid` `error.media.no_such_player` otherwise). Pinned by `fixtures/ipc/server/snap_media.json` K48: `art_colors?` = `{bg, fg, accent}`, colours from the shown player's cover (material-colors on the decoded art, as the wallpaper palette K34), present once extracted; views may tint the media card with them |
| `svc.audio.spectrum` | K48 (W24-media): `{"available":true,"reason"?:key,"bars":[0.0,…]}` — `bars` (16, 0..1) from a supervised `cava` (Caelestia `services/Cava.qml`: raw ascii output on stdout), published at most 30 times a second, and only while subscribed (refcounted: cava runs only then; 0 bars while silent, no patches). `available` false + `reason` without cava |
| `svc.pointer` | W58, K79: `{"available":true,"output"?:name,"x":0.0,"y":0.0}` (no `output` while the pointer is on none, B143) — where the pointer's hotspot is on `output` (its connector name), logical px from the output's top left, across the whole screen (over windows too), from `ext-image-copy-capture-v1` cursor sessions (one per output; no frames captured). `output` null while the pointer is on no output (hidden by the compositor). At most one change per 16 ms; nothing while the pointer rests; only while subscribed (refcounted: the sessions exist only then). `available` false + `reason` (`pointer.no_protocol`, `pointer.no_pointer`, `pointer.disconnected`) where the compositor lacks them: the light follows the pointer over the shell's own surfaces |
| `svc.theme_export` | K49: `{"targets":[{"name":"foot","path":"/home/u/.config/foot/kurashi-colors.ini","written":true,"include"?:{"file":"…/foot/foot.ini","line":"include=~/.config/foot/kurashi-colors.ini","present":false},"unknown"?:["image"],"error"?:key}]}` — one entry per name in `theme.export`, rewritten after each theme change; `written` false = the file already held this content. Never edits the app's own config: `include.present` false means the app does not read the file yet. W34 (row 344): `lines` `[{file, section, line, present}]` — the lines an app's own config needs (qt6ct, qt5ct, kdeglobals; shown, never written); `include.stale` — an include naming a superseded file (niri's old `kurashi-colors.kdl`); the `gsettings` target has `set`/`same` (keys set / already in effect) and no `path`/`written`; `error: "theme.export.unfilled"` — a render with a placeholder the shell cannot fill is not written (the last good file stays) A terminal target also has `material`: `{"how":"shader"|"image"|"colours"|"off","why"?:"switch"|"kind"|"scope"|"pending"|"write","path"?}` (K99), and ratty `own_config` `{file}` when its config is the user's. A browser has `profiles` `{root, line, list:[{name, default, dir, linked, others, silenced}]}` (K100; `others` and `silenced`: the other stylesheets its `userChrome.css` imports, and those turned off here). Actions `theme.export.link {target, profile, on}`, `theme.export.others {target, profile, on}`. |
| `svc.keys` | K64 (row 370): `{"write":bool,"compositor":"niri"|"sway"|"hyprland"|null,"state":"off"|"written"|"managed"|"foreign"|"unsupported"|"error","changed"?:bool,"file"?:path,"target"?:path,"include"?:{"file","line","present"},"checked"?:bool,"error"?:key,"detail"?:text,"binds":[{"key":"keys.launcher","action":"launcher.toggle","args"?:{…},"combo":"Mod+Space","canon"?:"mod+space","state":"ok"|"none"|"invalid"|"conflict","reason"?:key,"with"?:[keys…],"config"?:"replaces"|"overridden"}]}` — the shortcuts as kurashid checks and writes them (`keys.rs`); `managed` = a Home-Manager symlink at the path (never written), `foreign` = a file without kurashid's header (never written); with writing off our file becomes an empty `binds {}` stub (niri refuses a missing include); a changed file is checked with `niri validate` first. Watches niri's config directory only while subscribed W38 (row 426): writing covers Sway (`sway/kurashi-binds.conf`, `bindsym [--locked] [--inhibited] [--no-repeat] MOD+KEY exec <kurashi> act <action> '<json>'`, include `include kurashi-binds.conf`, applied on `swaymsg reload`) and Hyprland (`hypr/kurashi-binds.conf`, `bind[e][l] = MODS, KEY, exec, …`, include `source = <absolute path>`); `state` is `unsupported` only without a compositor; `binds[].reason` gains `keys.invalid.sway`, `keys.invalid.hyprland`, `keys.invalid.modifier_here`; `error` is `keys.error.refused` (was `keys.error.niri_refused`); the watched directory is the compositor's; `binds[].config` (`replaces`/`overridden`) is niri only; niri binds carry `hotkey-overlay-title` in the user's language. |
| `mod.lyrics` | W23 (K47, row 128): `{available, state: "none"\|"searching"\|"ready"\|"offline"\|"error", track?: {title, artist, album?, length_us?}, synced, instrumental, lines: [{t_ms, text}], plain?, reason?}` from LRCLIB, cached per track; the current line is computed by the views from `svc.media`'s position. Actions (the track is `svc.media`'s: the mod's service follows that document while it runs, W91 — the action `lyrics.track` of 0.3.0 is gone), `lyrics.retry {}` |
| `mod.calendar` | W27 (row 201): `{available, state: "none"\|"loading"\|"ready"\|"error", reason?, today, from, to, sources:[{name, kind, state, reason?, events, color?, fetched_at?}], days:{"YYYY-MM-DD":[{id, title, start, end, all_day, location?, description?, calendar, color?}]}}` (`description`: the ics DESCRIPTION as plain text, absent when empty; row 410) — times in unix seconds, window today −7 … +42 days, recomputed at midnight and on a source change (no per-minute churn); a feed's address never appears. Action `calendar.refresh {}` |
| `mod.ai` | W28 (row 222): conversations, the streaming answer (≤ 10 patches/s, appended text split into text/code/think blocks), provider state and model list as implemented in `crates/kurashi-mod-ai` (shape in CONTRACT-CHANGE row 222). Actions `ai.ask`, `ai.stop`, `ai.regenerate`, `ai.new`, `ai.open`, `ai.delete`, `ai.models`, `ai.model`, `ai.copy`. Keys never appear in the document |
| `runtime.ui` | `{"popup":false}`; action `probe.popup.toggle` (daemon-owned "panel open" state). kurashid adds `panel` (`""`/`"island"`/`"notifications"`/`"session"`/`"tray"`/`"quick"`), `launcher` (bool), `tray` (item id whose menu the `tray` panel shows, `""` otherwise, K23) and `face` (the island face whose expanded view the `island` panel shows, latched when `island.expand {island?, face?}` opened it (K66/row 203: `face` opens the card on that face — one of the island's `faces` — even while another face is current; while the card is open on another face it switches and stays open, on the same face it closes (rows 411, 412); an unknown face or no island document is `invalid` with `island.error.unknown_face`) — default instance `main`; `""` otherwise or when the island has no document, K24); actions `island.expand`, `notifications.center`, `session.menu`, `quick.toggle` (quick settings, K24), `tray.menu.open {id}` (session 33, K-menus: `id` is a tray item, `module:<id>`, `desktop[:<output>]` or `bar:<output>/<edge>` — docs/ux/context-menus.md), `mod.panel.open {id, panel}` (a native mod's Stage panel: `panel` = `"mod:<id>:<panel>"`, toggles like the others; refused unless mod `<id>` is enabled and its manifest provides `panel:<panel>`, K26), `launcher.toggle`, `ui.close`; K35: `peek` (absent, or `{source, output, x, w}` — the hover/focus peek the Stage shows under a bar widget while no panel is open; `source` = `mod:<id>:<name>` (manifest `peek:<name>`), `tray:<item>` or `island:<instance>`; `x`, `w` in the output's logical px), K47: `polkit` (bool, a polkit dialog is up; action `ui.polkit {active}` from the frontend's agent surface — the island and the Stage stay out of its way; W37/row 406: while it is true `island.expand`, `quick.toggle`, `notifications.center`, `session.menu`, `tray.menu.open`, `mod.panel.open` and `ui.peek` with a source are refused `unavailable` with `ui.error.polkit` (`ui.peek {}` still clears), and `ui.polkit {active:true}` closes the open panel and peek — the launcher and sidebars stay); set by action `ui.peek {source, output, x, w, edge?, y?, h?}` and removed by `ui.peek {}` (I67: `edge` = the bar's edge, `top` when absent; a `left`/`right` bar also gives the widget's `y` and `h`, and the peek carries them) (refused with `ui.error.peek_under_card` while a panel is open, `mods.error.peek_unavailable` for a mod that is off or lacks it); opening any panel removes it, and so does disabling its mod. W29/K54: `sidebar` (`"left"`\|`"right"`\|`"top"`\|`"bottom"`) and `sidebar_output` (absent while closed); actions `sidebar.toggle {side, output?}`, `sidebar.open {side, output?}`, `sidebar.close {}`, and (K58) `sidebar.right.toggle {}` / `sidebar.left.toggle {}` (no arguments: the focused output); K165: `side` is also `"top"` or `"bottom"` (a sidebar on that edge, `sidebar.<edge>.sections`; refused while it has none), with `sidebar.top.toggle {}` / `sidebar.bottom.toggle {}` — one at a time with the Stage's panels and the launcher (opening either closes the other); `left` is refused with `sidebar.error.no_tabs` while `sidebar.left` is empty. Pinned by `fixtures/ipc/server/snap_runtime_ui.json` and `snap_runtime_ui_peek.json`. W53.0b (K80): `title` (absent, or `{buttons: [{id, action, menu?}], full}`) — the open card's title bar, laid over the document by the daemon while a card is open, the style draws a title bar (theme token `decor.title` not `""`) and `title_bar.buttons` is not `off`; `id` `minimize` \| `maximize` \| `close` in that order (`close` alone for `close`), `action` what it does (`close`, `hide`, `full_screen`, `app_menu` with `menu` = the tray item whose menu it opens — the media card's player when the tray lists it with a menu; `app_menu` without one is `hide`; a button set to `none` is left out), `full` whether this card is full screen. `full` (absent, or `"<panel>:<face>"`): the card made full screen, dropped by `ui.close`. Action `ui.title {button}` presses one (`invalid` `ui.error.no_title_button` for a button the open card does not draw). Pinned by `snap_runtime_ui_title.json`. K147: `kept` (absent, or the panel that was open when `ui.keep {on: true}` kept it) — a kept card stays open through a click elsewhere (the click-away layer stands aside while `kept` names the open panel); `ui.keep {on: false}` and `ui.close` drop it; a panel that changes is no longer the kept one (renderers compare `kept` with `panel`) |
| `svc.sound` | W53.0b (K80): `{enabled, set?, cues: [names], player?, reason?}` — the style's sound cues: `enabled` = `theme.sounds` (off by default); `set` the set in effect (the theme token `decor.sounds`, else the style's name, when `sounds/<set>/` ships; absent without one); `cues` the cues the set has (`unlock`, `error`, `notify`, `open`, `close`); `player` the program that plays them (`pw-play`, else `paplay`). While enabled, `reason` says why nothing can play (`sound.no_set`, `sound.no_player`). The daemon plays a cue as one short process (≤ 5 s) when the session unlocks, an attempt is rejected, a notification arrives (not under do-not-disturb, not while locked) and the launcher opens or closes; nothing watches or plays while off. Action `sound.cue {name}` (`unavailable` with `sound.off`, `sound.no_set`, `sound.no_cue` or `sound.no_player`). Pinned by `snap_sound.json` |
| `svc.cursor` | W53.0b (K80, I317): `{theme, compositor, state, set?, name?, file?, include?: {file, line, present}, changed?, reason?, detail?}` — the style's pointer, as `svc.keys` reports the keys: `theme` = `cursor.theme` (off by default); `set` the style's Xcursor theme (the theme token `decor.cursor`, else the style's name, when `cursors/<set>/` ships one) and `name` what it is installed as (`kurashi-<set>`, a link in `$XDG_DATA_HOME/icons`); `state` `off` \| `written` (niri: `niri/kurashi-cursor.kdl` with `cursor { xcursor-theme; xcursor-size }`, written only when its text changes and `niri validate` takes it) \| `managed` (a link at the path, never written) \| `foreign` (a file without our header, never written) \| `unsupported` (not niri yet) \| `error` (`reason` `cursor.error.write_failed` \| `cursor.error.refused` + `detail`); `reason` `cursor.no_set` while on and the style brings none (our file is then a stub that sets nothing, as with the switch off). W108: `decoration` and `decoration_reason` are gone — the pointer decoration is the pointer effects mod's (`mods/pointer`, its setting `mods.pointer.decoration`; `style` reads the theme token `decor.cursor_decoration` itself) and draws from `svc.pointer`. Pinned by `snap_cursor.json` |
| `mods.probe` | `{"widgets":[{"id":"hello","ui":{"type":"row","children":[{"type":"icon","name":"leaf"},{"type":"text","bind":"text"}]},"state":{"text":"こんにちは"}}]}` |
| `bindings` | `{"island.main":{"left":{"action":"island.expand","source":"default"},…}}` (unbound slots absent); action `input.dispatch {component, slot, args?}` |
| `svc.brightness` | `{"present":true,"device":"…","value":500,"max":1000,"percent":50}`; actions `brightness.up`/`brightness.down` `{step?}` (fraction of full scale, default 0.05) |
| `svc.brightness` (kurashid) | same shape; intent `brightness.set` (0..1); actions `brightness.up`/`brightness.down` and `audio.volume.up`/`audio.volume.down` take optional `{step}` (0..1, default 0.05; volume keys stop at 100 %); each change shows the transient island face `brightness`/`volume` (TTL `island.main.ttl`) |
| `runtime.lock` | `{"locked":false,…}` (static in the mock; lock-surface results from the mock are not evidence). kurashid: `{locked, busy, failures, retry_in_ms?, message_key?, pam_message?: {kind, text}, prompt?, prompt_echo?, prompt_key?}` from the lock's state machine (`kurashi-auth`), intents `lock.submit` (the secret) and `lock.cancel`. W53.0b (K80), laid over it by the daemon: `face` (the lock face in effect: `lock.face` — `follow` takes the style's `decor.lock` token — resolved against the faces the package ships, `components/lock/<Name>Face.qml`; `plain` otherwise) and `face_reason?` (`lockui.face.missing`: the face asked for is not shipped, the plain one stands in); `caps_lock?` (bool, the keyboards' Caps Lock LED, `/sys/class/leds/*::capslock`; read when the screen locks, after each attempt and on intent `lock.caps` — the face saw the Caps Lock key —, never on a timer; absent = unknown); `fingerprint {available, state}` (`available`: the lock's PAM service asks `pam_fprintd` and fprintd has a reader with the user's enrolled fingers, probed once per lock; `state` `idle` \| `scanning` — PAM shows its message while `pam_fprintd` waits on the reader). Pinned by `fixtures/ipc/server/snap_runtime_lock.json` |
| `runtime.osd` | I527 (session 33): `{}` until the first event, then `{seq, kind: "volume"\|"mic"\|"brightness"\|"layout"\|"custom", label?, sub?, short?, value?: 0..1, muted?, icon, place: "bottom"\|"top"\|"center"\|"edge", edge?: "right"\|"left"\|"top"\|"bottom", timeout_ms}` — the OSD the frontend draws for an edge of `svc.audio`, a brightness key, a layout change (`svc.keyboard`), or action `osd.show {label, icon?, value?, muted?, sub?, short?, kind?}` (a script's own OSD); `seq` rises with each. Nothing for volume and brightness while `osd.place = island` (the island's faces, K65). |
| `runtime.launcher` | K150 (session 33): `{builtin: [":", ";", "?", ">"], providers: [{id: "<mod>:<name>", prefix?} \| {id, refused: {reason, prefix?, by?}}]}` — the launcher's own prefix modes and the mods' launcher providers with the prefix in effect or why it is refused (`launcher.error.prefix_empty` / `_builtin` / `_taken`). A provider's row in the `launcher` query has `kind: "mod"`, `mod`, `key`, and the id `modact:{"action","args"}`; `launcher.launch` with it invokes that action of the mod. |
| `runtime.settings` | W77 (K146): `{dock?: {output, x, y, width, height, radius?}, hover?: true}` — where a sidebar's `settings` section wants Settings shown (action `settings.dock`, §6); absent while no section rests. `{}` at start. K149: `hover` (true while the pointer rests on the docked Settings and a dock is there, absent otherwise; action `settings.dock_hover {inside}` from Settings; a `{}` dock takes it away) — a sidebar opened by hover holds while it is true on its output. Pinned with it by `snap_runtime_settings_hover.json`. Read by Settings (its dock host) and the section (which output shows it). Pinned by `fixtures/ipc/server/snap_runtime_settings.json` (kurashid `tests/settings_daemon.rs`) |

Probe actions: `island.next`, `island.prev`, `island.pin` (toggles the face shown; `{face}`, I408, pins that face, or unpins it when it is the one pinned; one the island does not offer is refused with `island.error.unknown_face`), `probe.popup.toggle`, `audio.mute.toggle`.
Mock parity (M0.8): also `island.expand`, `notifications.center`, `session.menu`, `launcher.toggle`,
`ui.close`, `session.lock`, `session.{suspend,logout,reboot,poweroff}` (error msg
`session.confirm_required` unless `{confirm:true}`). Unknown docs/actions log `unknown_doc`/`unknown_action`.
M0.9: `svc.notifications` (seeded, kurashid shape) + `notify.{dismiss,invoke,mark_read,dnd}` (W13: `notify.dnd {on?, until?}`, `until` = ms since the epoch: do-not-disturb ends by itself then, and `svc.notifications` carries `dnd_until` only while such an end is set; W103: `dnd` is the value in effect — the switch or a hold of a mod that is not waived —, and while a mod holds it (`quiet:<name>`, `ModCtx::quiet`) the document adds `held_by: [{by: "<mod>:<name>", label, until?, waived?}]` and `dnd_own` (the user's switch); `notify.dnd {on: false}` turns the switch off and waives the holds there are now, a hold that comes back changed counts again; a forced `notifications.dnd` holds alone, the holds wait; fixture `server/snap_notifications_held.json`), `query launcher`
over a fake index + `launcher.launch` (logged, not spawned), random `welcome.instance`, and
`kurashi-mock --fixed-time HH:MM` (clock pinned to 2026-10-09 at that time, never ticks).
Action `mock.notify {summary, body?, app_name?, urgency?, actions?}` adds a notification. W13: action `mock.island {…}` merges fields into `runtime.island.main` (`secondary`, `overflow`, `detail`, `stale_at`; `null` removes one), so a frontend can show the island's secondary and overflow states. W16 (row 83): `svc.workspaces` marks `focused` only on the focused output's workspace, and action `mock.focus {output}` moves focus (`invalid` for an unknown output), so a frontend's per-output choice (B14: the Stage follows focus) can be tested with two outputs. W18 (row 102): action `mock.doc {doc, patch}` merges `patch` (RFC 7386) into a served document (`invalid` for an unknown one), so tests draw battery, unavailable, forced and backend states on demand; W17: `mock.webdock {…}` merges fields into `mod.webdock`.
Mock control (bench/test only): `{"t":"mock.tick"}` advances the clock; `{"t":"mock.face","face":"media"}`
forces an island switch; `{"t":"mock.workspace","idx":2}` moves focus.
