# Decisions (K-ids)

Format: **K#** status — decision. *Why* (lesson / evidence). Status: 🟢 decided · 🟡 provisional
· 🔴 revoked. Cite K-ids in code comments where a decision explains non-obvious code.

**K1** 🟢 Mods are renderer-independent: `mod.toml` + daemon logic; native tier (v0.2) for
first-party, portable tier (declarative UI + Luau) in v0.3; WASM only on demand.
*Why:* noctalia v5 proved manifest + Luau + typed settings ([plugin docs](https://docs.noctalia.dev/noctalia/plugins/development/));
decoupling mods from the renderer keeps the framework choice reversible. shellseikatsu plugins
shared the main engine with no isolation.

**K2** 🟢 Daemon-first: `kurashid` (Rust) owns all state, config, theming, services, actions,
mods; frontends are thin views; Settings is a separate on-demand process.
*Why:* shellseikatsu had 109 Processes and logic spread over 60 QML singletons; WormShell D1/D2;
DMS's Go backend; services survive any renderer swap.

**K3** 🟢 Renderer = **Quickshell (Qt 6 / QML)** as the thin view over `kurashid` (decided by the M0
bake-off, 2026-10-09). Only candidate passing all hard gates (xdg_popup on layer surfaces, session
lock, ext-background-effect binding, IME); idle-silent (0 wakeups, ~0 commits); only one with hot
reload; ~4× cheaper per agent task (103k tokens / 7 min vs ~180k / 30 min). Score 8.7 vs gtk4 6.2,
slint 6.1, iced 5.2, gpui 2.5 (matrix in `BAKEOFF.md`).
*Why not the others:* gpui — `gpui_linux` re-arms `wl_surface.frame` and commits forever (61
commits/s idle), no session lock, KDE blur only ([zed gpui_linux](https://github.com/zed-industries/zed/tree/main/crates/gpui));
iced — no blur yet, 118 wakeups/s + 233 futex/s idle, no screencopy ([iced_layershell](https://github.com/waycrate/exwlshelleventloop));
slint — custom platform has no IME, no shader API, CPU-only (its 25 MiB is the software renderer);
gtk4 — no session-lock API, popups only as 2nd layer surface (+77 MiB), GskGLShader dead in 4.22.
*Re-evaluation clause (user, 2026-10-09):* reopen with a fresh bake-off if Quickshell restricts a
feature, the feel goal (quick, smooth, polished, snappy) or quick iteration, or a native stack
passes IME + blur + lock with hot reload. Mods stay renderer-independent (K1) and the probes stay in
`archive/bakeoff-probes/` as the re-run baseline. Known cost: memory over budget → K16.

**K4** 🟢 IPC framing is NDJSON (not length-prefixed).
*Why:* trivially parsed by every candidate frontend (QML `SplitParser`, GLib, tokio
`LinesCodec`); JSON escapes newlines so framing is unambiguous. Supersedes WormShell D42.

**K5** 🟢 Provenance everywhere: every resolved value is `{value, source, forced_by?, reason?}`;
resolution `default → theme → profile → user → forced`, per output.
*Why:* shellseikatsu sliders were silently overridden by presets; shaders ran with toggles off.

**K6** 🟢 One schema source: Rust types + `#[kurashi(...)]` derive generate defaults, validation,
settings pages, example config, docs.
*Why:* shellseikatsu kept ConfigService (330 props), SettingsSchema and docs in sync by hand.

**K7** 🟢 Profiles are full snapshots with section-level partial load as one transaction, diff
preview and undo. *Why:* user decision 2026-10-08.

**K8** 🟢 Decor pack = typed slots + recipe at layer `theme:<pack>`; no renderer branches on
theme names. *Why:* 14 preset-name branches in 6 shellseikatsu files.

**K9** 🟢 Island (島) arbitration is daemon-side and deterministic: pinned > transient(TTL) >
relevance > default. *Why:* testable, consistent across outputs and renderers.

**K10** 🟢 Universal input slots (left/right/middle/hover/scroll ±shift) bound to Actions with
schema defaults, user-overridable per type/instance. *Why:* user requirement; one model (Kanso).

**K11** 🟢 Nix-first: flake (devShell, packages, NixOS + HM modules, systemd user units) from
M0. *Why:* user requirement; reproducible agents and benches.

**K12** 🟢 License GPL-3.0-or-later. *Why:* compatible with Quickshell (LGPL), iced (MIT),
reference shells; keeps forks open.

**K13** 🟢 i18n (en, ja) from day one via string keys. *Why:* Japanese copy is part of the
identity; retrofitting i18n is expensive (WormShell D30 deferral rejected).

**K14** 🟢 Session handover: every session ends by updating `docs/HANDOVER.md` (state, next
steps, open decisions, pickup prompt). *Why:* user requirement; multi-session project.

**K15** 🟢 Nix-declared settings form their own provenance layer `nix`
(`default → nix → theme → profile → user → forced`), read from `~/.config/kurashi/managed.toml`
(Home-Manager `programs.kurashi.settings`); `enforce = true` turns them into `forced:nix`. The
daemon keeps writing the live `config.toml`. *Why:* HM files are read-only store symlinks, which
conflicts with a daemon-written config; users still see "set by Home-Manager" in Settings.

**K16** 🟡 PSS budget revised: v0.1 frontend PSS ≤ **150 MiB @ 1 output, +≤ 6 MiB per extra output**
(was "≤ 50 % of shellseikatsu" = 108 MiB). *Why:* every GPU-rendered candidate measured 144–156 MiB
at 1 output on NVIDIA (bake-off quiet run); the trivial Quickshell floor is already 110 MiB
(libnvidia 27 · Qt 21 · ICU/fonts/other libs 49 · heap 46). 108 MiB is unreachable without software
rendering, which costs shaders and smooth animation. The shellseikatsu comparison stays as a
reported ratio (probe = 67 % of 216 MiB). Kaizen targets: ICU data, unused Qt modules, lazy popups.


**K17** 🟢 Protocol v1 completed for the M1 freeze: typed `apply` ops (`set`/`reset`, optional
`output`, `dry_run` → `preview`), `cfg.why` layers with one `active`, typed `rejected` errors
(`code` = i18n key), `done.data`, server-pushed `snap` without `id`, `welcome.instance`, the
`config` / `schema.settings` / `i18n` documents, and **daemon patches = merge-patch diff of
old → new** (`kurashi_ipc::diff_patch`, documents contain no `null`). All additive for the probe
subset. *Why:* RFC 7396 can't delete a member without an explicit `null`; a hand-written patch
would leave stale `forced_by`/`reason` on screen — a Shōjiki violation. Diffing makes every
patch exact by construction (property-tested). Instance ids avoid trusting cached revisions
across daemon restarts.

**K18** 🟢 Loading a profile clears the user overrides in the loaded sections (all sections when
none are given), in the same undoable transaction. *Why:* a profile that loads "successfully" but
changes nothing visible because older user pins win would be dishonest (Shōjiki); the diff
preview shows the cleared pins and undo restores them. Forced values are never saved into or
cleared by profiles. (`kurashi-config`, M1.4.)

**K19** 🟢 The Stage is one content-sized overlay layer surface, permanently mapped but transparent,
input-less and rendering 0 frames while hidden, retargeted to the focused output. *Why:* unmapping
per open leaked ~5 MiB/cycle; per-output stages, PopupWindow and destroy/recreate all measured worse.
Popup-open PSS 221 → 112 MiB. **Budget:** an interim raise of the per-output budget to +10 MiB was
reverted the same day — the bench gate (M7.2) now measures the second output against the
popup-closed reading (popup memory stays resident after closing) and finds **+0.8 MiB**, so +6 stands.

**K20** 🟢 A locked session survives daemon restarts and crashes: `kurashid` writes a `locked`
marker next to its socket in `$XDG_RUNTIME_DIR/kurashi/` while locked and starts locked when it
finds one; the frontend stays locked while disconnected (and the compositor keeps the
ext-session-lock if the frontend dies). *Why:* the lock-UI work showed a restarted daemon reported
`locked:false` and the surface unlocked — killing a process must never unlock the screen. The
runtime dir is cleared on logout, so a stale marker can't outlive the session.

**K21** 🟢 The daemon reports *why a value has no effect*, not just who set it. `Provenanced` gains
an optional `inert_by` (config key). (1) `requires` couplings are evaluated in the daemon over
effective values: an inert dependent keeps its `value`/`source` and carries `reason` (the
coupling's key, e.g. `settings.inert.requires`) + `inert_by` (the required key); clients format
"{key} is {value}" from the schema coupling. (2) A `restart`-flagged key whose configured value
differs from the one its service started with carries `reason: "settings.pending.restart"`.
`forced_by` keeps meaning "the value was replaced"; `reason` without `forced_by` means "configured
but not in effect". Additive and optional, so protocol v1 stays compatible (K17).
*Why:* the M5 honesty test (wave 7) found 9 inert-by-requires cases where `cfg.get` reported no
reason; only the settings app evaluated `requires` client-side (business logic in a view, rule 1),
and restart keys showed new values as in effect before they were (rule 2).

**K22** 🟢 Mod settings are ordinary config keys under `mods.<id>.<key>`, declared by the mod's
`[[setting]]` entries and validated against that declaration. They get the same layers and
provenance as schema keys (default from the manifest → profile → user → forced), appear in
`schema.settings` as one page per enabled mod ("Mods › <name>"), and stay stored while the mod is
disabled (the Mods page promises "a mod that is off keeps its settings"). A disabled mod's keys are
reported inert with `reason: "mods.disabled"` (K21 semantics), never deleted.
*Why:* rule 3 (one schema) — mods must not grow a parallel settings system; M6 exit criterion
"settings pages appear".
*Addendum (session 4, C-mod-sections):* each mod is its own profile section `mods.<id>`; section filters
match whole segments (`mods` = every mod, `mods.med` = nothing). Two-segment keys (`mods.enabled`) stay
in `mods`. Relies on mod ids and setting keys containing no `.` (enforced by the kurashi-mods manifest).

**K23** 🟢 A tray item's menu is a Stage panel, not a window of its own. Action `tray.menu.open
{id}` sets `runtime.ui` to `{panel:"tray", tray:"<item id>"}` (the same item again closes it,
another item switches; every other panel and `ui.close` reset `tray` to `""`). The frontend fetches
the tree with `tray.menu` (action data, once per open) and renders it in the one Stage card, aligned
to where the tray sits; entries send `tray.menu_event`. Additive field + action (K17).
*Why:* K16/K19 — map/unmap cycles of a popup window leave ~5 MiB of heap behind per cycle, and the
per-output PSS budget is already at its limit; rule 1 — which menu is open is daemon-owned UI state
like every other panel, so keyboard bindings and mods can open it too.

**K24** 🟢 Island model (user + lead, session 5; BACKLOG I1, B1, I2). The **arbiter stays daemon core**
(which face wins, relevance, TTL/OSD interrupts — rule 1; the OSD depends on it). Everything the user
sees becomes configurable: island *instances* (`island.<id>`), their *placement* (bar module today;
standalone surface later), their faces (core + mod faces, user-ordered) and whether an island exists at
all; with no island, a transient OSD falls back to a small Stage toast. **Each face = compact view (pill)
+ expanded view.** `island.expand` opens the expanded view of the face shown at that moment, latched for
as long as it is open (`runtime.ui` carries the face), as Stage content (K19, one surface); first expanded
views: media, notifications, clock, volume/brightness. Bluetooth (later network, audio devices, power)
moves to a **quick-settings card** (bar widget → Stage panel). **Order (user):** expanded views first; the
standalone placement only after the per-output PSS work (B7) has freed budget, focused output first.
*Why:* DESIGN-SYSTEM §8 already promised "left click → expanded view"; the first live run showed a generic
card instead (B1). Relevance across core and mods is business logic and must not live in a view or a mod.

**K25** 🟢 Mods in Settings (user, session 5; BACKLOG I3). Each *loaded* mod gets its page in the normal
Settings sidebar, **sorted alphabetically among the core pages**, with a small state indicator:
hollow ring = loaded, off; filled dot = on (token colour `color.status.*`, never colour alone: shape +
accessible text). A mod that is only *detected* has no page, only its Mods-page row; the Mods page stays a
core page (catalogue, install/load). **No "in use" state in the sidebar** (user: its benefit did not
justify the noise of a dot that changes as panels open); instead the mod's own page and its Mods-page row
show a text line "Running now: …" (which of its services has a subscriber). Contract: `mods` document
gains the loaded/on split and a per-mod `running` flag; per-mod on/off is a config key under K22.
*Why:* mods are first-class settings citizens (rule 3: same generated pages); cost transparency (Ma) where
the user looks for it, without sidebar noise.
*Addendum (lead, session 5):* loaded/on are config lists `mods.loaded` / `mods.enabled` (enabled ⊆ loaded)
and the four `mod.*` actions are config writes; the daemon reconciles the registry to them. Found while
designing: enablement was not persisted at all (only startup policy), so a mod switched on was off again
after a restart (BACKLOG B11). As config it persists, has provenance, works with Nix/forced, undo and
profiles. `state` keeps its values (protocol v1 frozen, K17): `disabled` = loaded, off. Details: MODS.md
"States, persistence and Settings"; shapes: PROTOCOL §5, `fixtures/ipc/server/snap_mods.json`.

**K26** 🟢 Wallpaper = the first native mod; drives the native-mod mechanism (MODS.md "Lifecycle").
Rendering by an **external daemon, awww / swww** (user, session 4), selected from a dropdown (BACKLOG I9:
daemon-resolved choices; a backend that is not installed is shown disabled with its reason). v1 = local
library folders, per-output state, `wallpaper.set/next/prev`, optional rotation timer (only while on),
theme source `wallpaper` (DESIGN-SYSTEM §2), Stage picker panel. **Wallhaven later** (user, session 5).
Mechanism (lead, session 5; MODS.md "Native mods"): a native mod is a crate linked into kurashid
implementing `NativeMod`; on enable it registers through a `ModCtx` exactly what its manifest `provides`
(refcounted documents, `<id>.*` actions, faces, choice sources), and disable drops every registration;
its QML ships in `mods/<id>/qml/`, announced as file URLs in the `mods` document and loaded by the
frontend only where placed or opened. *Why:* zero frontend cost — a full-output texture would be
~14 MiB per 2560×1440 output, far over the per-output budget.

**K27** 🟢 Small additive contract changes (session 5; CONTRACT rows 20–22, all optional/additive, K17):
`svc.tray` items carry `item_is_menu: true` for SNI `ItemIsMenu` items (omitted otherwise); the `config`
document carries `history {can_undo, can_redo}` and `profiles [{name, bundled}]`, kept current by the
daemon (watcher for profile files); profile actions answer errors with i18n keys (`config.error.*`).
Pinned by `fixtures/ipc/server/snap_{tray,config}.json`. *Why:* Settings derived undo state from replies
and fetched profiles once per connection — client-side state the daemon already owns (rule 1, B6, row 21).

**K28** 🟢 Modules combine through **contribution slots**, mod **Island faces** and mod **choice sources** (lead,
session 5; user: "think what this can become", `docs/ux/COMPOSITION.md`). (1) Core views declare named slots
(`clock.expanded.aside`, `clock.expanded.day`, `clock.expanded.footer`, `media.expanded.below`,
`media.expanded.backdrop`, `notifications.expanded.header`, `quick.tiles`, `lock.aside`); a mod fills one by
declaring `slot:<name>` in `provides` and shipping `qml/slots/<name>.qml`. The daemon publishes `runtime.slots`
`{"<slot>": [{"mod", "qml", "ready"}]}` — enabled mods only, `ready` = the mod's primary document is `available`
— and the frontend instantiates contributions only while the hosting view is shown; a not-ready or absent
contribution takes no space. (2) A mod's `island-face:<name>` registers with the core arbiter through `ModCtx`
(transient or relevance-driven, with TTL); its components are `qml/Face.qml` (compact) and `qml/FaceExpanded.qml`
(the expanded view, K24). (3) `ModCtx::choices(source, fn)` offers a `choices_from` source (CONTRACT row 28).
(4) `mod.panel.open {id, panel}` opens a mod panel as Stage panel `mod:<id>:<panel>`. The core never names a mod
(rule 4); relevance stays in the core arbiter (K24). Per-slot user order/hide: later (BACKLOG).
*Why:* related modules must meet in one view (clock + calendar + weather, media + lyrics) without the core knowing
them, and mod features must reach the Island and dropdowns the same way core features do.

**K29** 🟢 Quick settings' daemon pages (lead, session 5; CONTRACT row 34, W13-quick-daemon). The Wi-Fi list is its own
refcounted document `svc.network.scan` (a scan every 15 s only while subscribed — GNOME scans only while its menu is
open), not a field of `svc.network`; `network.connect` joins saved networks only and refuses others honestly
(`error.network.needs_secret` secured, `error.network.not_saved` open) until password entry exists; `svc.audio` gains
sources/streams with their actions, `svc.power` the power-profiles-daemon profile (absent + `profile_reason` without
it), `svc.notifications` `dnd_until` (a daemon timer only while set). *Why:* `docs/ux/quick-settings.md`; Ma (no scan
while closed), Shōjiki (no claimed password need for open networks).

**K30** 🟢 Island outputs and core transient signals (lead, session 5; CONTRACT row 35, W13-island-daemon,
`docs/ux/island.md`). `runtime.island.main` adds `secondary?` (next live activity of another face), `overflow` (always
present), `detail?` (per-face peek line) and `stale_at?`, decided deterministically by the arbiter. Core transients:
charger in/out, battery low ≤ 10 % / critical ≤ 5 % (once per crossing), Bluetooth device connected, default output
moved (OSD names a non-usual device) — each once per state change, TTL from `island.main.ttl`. **Ma exception:** the
island keeps `svc.power` and `svc.bluetooth` subscribed for the daemon's lifetime (event-driven, no timers) — without
it the shell could not announce a plugged charger; follow-ups: absent bus names wait for NameOwnerChanged instead of
the ≤ 30 s retry, and a key to turn system transients off (BACKLOG I17, I18); measure laptop idle wakeups (bench).

**K31** 🟢 `svc.media` carries honest progress (lead, session 5; W13-media-position, BACKLOG I19). `position_us` +
`position_at_ms` (wall time of the read) + `rate`; Position is never polled — read on first subscriber, player change,
track change, play/pause, rate change and Seeked; the view interpolates `position_us + (now − position_at_ms) × rate`
while playing; no `length_us` (live streams) means no progress bar. `can {seek, next, prev, play, pause}` gates the
controls (replaces `can_next/can_prev/can_seek`), `players[].active` + `media.player.select {id}` drive the switcher,
`media.seek {offset_us}` / `media.set_position {us}` are refused with `error.media.cannot_seek` when not allowed.
*Why:* `docs/ux/island.md` media view; Ma (no polling) and Shōjiki (a frozen or guessed position would lie).

**K32** 🟢 Settings reachable from anywhere, profiles portable (lead, session 5; W14-settings-daemon, CONTRACT row 54).
`settings.open {key?}` (registered with the config store: it validates the key) jumps a running Settings window or launches
one detached with `KURASHI_SETTINGS_KEY` (no shell); `kurashi settings [<key>]` goes through it. `profile.export {name, path}`
writes a profile without machine-local values (per-output, paths — value-based until the schema has a path type, BACKLOG),
`profile.import {path, apply?}` reviews (dry run) or loads as one transaction; `profile.preview`/`load` answer `not_applied`
for keys a forced layer holds (Nix, capability, accessibility). Face offers carry labels (`config.face.<id>` or the mod's name).
*Why:* `docs/ux/settings.md` DoD 4 and 7; weather's "Set place", inert rows' "Controlled by …" links.

**K33** 🟢 Mod runtime completed (lead, session 5; W14-mod-runtime, CONTRACT rows 55–60). Background jobs:
`ModCtx::background(name, reason, wanted_by, run)` declares `job:<name>` (manifest provide) and runs while the mod is on and
its bool setting is true; the `mods` doc reports `running_reasons` (`mods.running.subscribed` + job reasons), `running` =
non-empty. Manifest `type = "list"` settings (string lists over fixed choices → `pick_list`). Capabilities `fs:read`,
`proc:signal`, `exec:<binary>`. B15: a native mod whose manifest declares daemon kinds (service/action/island-face/choices/
job) but whose code is not linked is refused (`mods.error.not_built`); frontend-only mods enable as before. Consequence: no
bundled mod is on by default (easter-eggs has no code yet). *Why:* honest "Running now" (weather rain alerts, sysmon watch),
no "on" that does nothing (rule 2).

**K34** 🟢 Theme source `wallpaper` in the shell (lead, session 6; CONTRACT rows 65, 67; W14-wallpaper-ux). Palette
`wallpaper` takes the colours of `mod.wallpaper.theme.image` — the picture the mod last applied *with* its theme (the
picker's theme switch), not merely the current wallpaper, so "wallpaper only" keeps the theme. Offered in `palettes`
while the mod serves its document. The daemon holds a subscription to `mod.wallpaper` while the palette is chosen,
because a native mod's service fills the hub only for subscribers: an unwatched snapshot may be stale, so it counts as
no picture (Shōjiki). No picture → the default palette with the theme note `theme.note.wallpaper_waiting`, never a
half-applied theme; extraction runs on a blocking thread and is cached by path + mtime + size. Event-driven (hub
stream filtered to `mod.wallpaper`, `mods`, `config`): nothing runs while neither the picture nor the palette changes
(Ma). *Why:* DESIGN-SYSTEM §2 (wallpaper as a source), `docs/ux/wallpaper.md` (Apply with theme, theme diff);
matugen/DankMaterialShell/Caelestia derive the scheme from the wallpaper the same way, but on every wallpaper change —
here the user decides per picture.

**K35** 🟢 Accepted by the user (session 6; I55, B9, B22, I47): **the Stage hosts peeks.** A bar widget's or the island's peek
(hover / keyboard focus) is drawn by the one Stage surface, never by a popup surface per widget (K19 measured
PopupWindow worse; per-widget popups would multiply per output). Contract (PROTOCOL §8): `runtime.ui.peek` =
`{source, output, x, w}` or absent (no `null` in documents); action `ui.peek {source, output, x, w}` / `ui.peek {}` from the frontend
(hover enter / leave with a 250 ms grace; latest wins); `source` = `mod:<id>:<name>` (manifest provides
`peek:<name>`, a QML component) or a core source (`tray:<item>` tooltip, `island:<instance>`). A peek never shows while
a card is open, and opening a card clears it. The Stage anchors left with a margin of `x` for a peek (centred for
cards), sizes to the peek, and keeps 0 frames / no subscriptions while none shows (Ma). Open in the frontend step:
measure the retarget cost of a hover on another output (B7 budget, quiet machine), and whether the daemon round trip
(~ms) feels instant. **Measured (W16, machine B iGPU, two outputs, shared machine — re-measure quiet):** idle 0
Wayland commits / 10 s; first peek +1.8 MiB PSS (fade 20 commits, then 0 while held); first use of the second output
+2.7 MiB more; 20 warmed hover cycles −2.2 MiB, 20 retarget cycles −0.3 MiB (no growth). *Why:* one surface for every transient (K19); honest, daemon-owned UI state (rule 1); four
consumers waiting (sysmon, weather, tray tooltips, island peek).

**K36** 🟢 Profile load is an overlay (user decision, session 6; B13, CONTRACT row 81; W15-profiles). Loading a profile
replaces only the keys it sets (within its sections): the user's values for those keys on every output, and earlier
profiles' entries for them. Every other user change stays; "Reset to defaults" is a separate, explicit action. A key a
forced layer holds back keeps the user value (inert, shown as not applied). Previews list what changes ("your change
replaced") and `kept_user`. *Why:* loading "roomy" wiped an unrelated History size (B13); KDE global themes and
macOS focus profiles change only what they contain; a profile is a story about some settings, not a reset.

**K37** 🟢 Test sandboxes have no network (lead, session 6; I58, B23, CONTRACT row 84; W16-test-infra). `tools/bench/sandbox.sh`
holds a user + network namespace with loopback only (`netns-hold.py` execs sway inside it); every process started with
the sandbox's env lines joins it before `main()` through `LD_PRELOAD=netjoin.so`, and **fails closed** (exit 111) when
the holder is gone or the namespace is not the recorded one. `sandbox.sh start` runs `netcheck.py` (interfaces,
connect, HTTPS must fail) and refuses a sandbox that reaches a network; `KURASHI_SANDBOX_NET=1` opts out (no test does).
Known gaps: name lookups still go to the host nscd over its unix socket (no route exists); a shell that keeps the
eval'd env after `sandbox.sh stop` cannot start processes — unset `LD_PRELOAD KURASHI_SANDBOX_NETNS_PID
KURASHI_SANDBOX_NETNS_ID`. **Amended (session 7, row 94, B26):** a process already in a network namespace with loopback
only runs as it is — Chromium's sandboxed zygote and renderers start in an empty namespace of their own and cannot open
the holder's; the host namespace still fails closed. *Why:* a stale sandbox daemon fetched the real Open-Meteo forecast (B23); tests must be
hermetic by construction, not by every test remembering a fixture hook. Evidence: the `netcheck` lines in
`frontend/test-stage.sh` and `test-real.sh` logs.


**K38** 🟢 Web dock (user decisions, session 7; BACKLOG I68; `docs/ux/webdock.md`). A native mod `webdock` ("Web dock", off
by default): a dock at one screen edge (right by default; left/right/top/bottom) with hidden / compact / extended modes,
pinned open or hover-driven, whose pins are sites or kurashi views (mod panels). **Web content runs in its own
on-demand process** — the web host, a Quickshell config with QtWebEngine — that the daemon starts on the first web open
and stops after `unload_after` minutes (default 60) without a shown site; the indicator and the icon strip are drawn
by the shell (a mod surface), so a hover reveals at once while the engine is cold. The daemon owns the mode state
machine, the pins (config) and the host's lifecycle. **Engine = Chromium (QtWebEngine 6.11):** Gecko has no embedding
API on desktop Linux (Mozilla dropped embedding in 2011, GeckoView is Android-only:
[LWN](https://lwn.net/Articles/436456/)) and Zen removed its own web panels (April 2025), and ungoogled-chromium is a patch set for the
full browser, not for QtWebEngine. The engine is **ungoogled by configuration**: Qt strips Google's services (Safe
Browsing, sync, translation, Google geolocation: [wiki.qt.io](https://wiki.qt.io/QtWebEngine)), the host turns off
the rest (push service — it would use FCM —, DNS prefetch, `<a ping>`, WebRTC on public interfaces only, background
networking), and a test proves it: with local pages open for 45 s Chromium's net log recorded **zero requests** of the
engine's own (the same log records a page's request, so the method sees traffic). A QtWebEngine build with
ungoogled-chromium's patches would cost a multi-hour source build per Qt update and a rebase per release; only if the
test finds traffic (BACKLOG I76). **Browser bridge** = the user's default browser (`xdg-open`; Zen on the user's
machine, never hard-coded): "open in browser", new-tab links, clipboard, drag and drop; browser bookmarks and hybrid
pins (a pin in the browser's own window) later (I70, I75). Logins cannot cross engines: one profile per pin, or a named
profile shared by pins. **Mobile view** =
mobile user agent + phone width, a per-pin view the user flips — never a per-site workaround for sign-in checks;
Google may refuse sign-in in an embedded engine (documented, no spoofing). *Why:* Phase 0 (headless sway, machine B,
2026-10-19): one WebEngineView in a Quickshell PanelWindow costs **255–262 MiB PSS in the hosting process** plus two
zygotes (~79 MB RSS each) and the page and GPU processes — more than the whole frontend budget (K16, 150 MiB) — and
Chromium's browser process must not share a process with the lock screen (K20); in-process WebEngine cannot be
unloaded, a process can. Settings is such a process already (K2). Floorp's panel sidebar (container per panel, mobile
user agent option, open on hover, click to keep) is the closest model; Edge is removing its sidebar apps (Edge 149).

**K39** 🟢 The web host runs on a **patched Quickshell**; the shell keeps stock Quickshell (K3; user decision, session 7).
Stock 0.3.1 and upstream master create the application with `argc = 0`, and QtWebEngine aborts ("Argument list is
empty, the program name is not passed to QCoreApplication"). `nix/patches/quickshell-webengine.patch` passes `argv[0]`
and adds `//@ pragma ShareOpenGLContexts` (sets `Qt::AA_ShareOpenGLContexts` before the application exists, Qt's
documented requirement for QtWebEngine in QML). Phase 0 with the patch, with and without the pragma: the view renders in
a layer-shell PanelWindow (`keyboardFocus: OnDemand`), takes typed text (wtype), keeps a disk profile, and Chromium's
sandbox stays on (zygote in its own namespaces). The patch goes upstream; the override goes when a release carries it.
Open (host card): a nested-niri run, the first keystroke was lost, and the test sandbox's `netjoin.so` refuses
Chromium's sandboxed zygote (it runs in its own empty network namespace) — the spike cleared `LD_PRELOAD` for the host's
children (they inherit the namespace); the host card amends K37 instead (row 94). Spike files:
`archive/spikes/webengine-phase0/`. *Why:* the host reuses kurashi's QML kit, Store/Theme/I18n and IPC client; the
alternative (a C++ host) duplicates them for a two-line patch.

**K40** 🟢 Web dock hover, sizes and web rules (user review, session 8, 2026-10-20; `docs/ux/webdock.md` "User
decisions (session 8)", CONTRACT rows 88, 109–111). A rest on the edge reveals the strip **and the last page**
(`reopen_last`, on); a click on the shown pin's icon puts the page away; a click into the dock keeps it until keyboard
focus leaves. Reveal 250 ms (500 ms on an edge shared with another output), hide 400 ms with 24 px grace — **driven by a
daemon state machine** fed `webdock.hover`/`webdock.engage` by the shell and the host, never by raw enter/leave in a
view (Firefox bug 2054033: a hover sidebar stuck open after rapid enter/leave). Strip 56 px, phone 412 × ≤ 2× width,
large 90 %; pinned overlays, *reserve space* optional and strip-only; `Mod+B` via Home-Manager; kurashi views = mod
panels. **New tabs stay in the dock** (`new_tabs = dock`, the link loads in the pin's own view and Back returns), a
setting sends them to the default browser instead — the user's call over the brief's "new tabs to the browser"; the
header gains forward, a home button once the page left the pin's address, and "replace pin with this page"
(`webdock.retarget`, a settings write). The shell's parts come from a new provide kind `surface:<name>` (row 88). The
accent-colour design pass (I51/I63) stays separate.

**K41** 🟢 Opt-in mods carry their own measured cost, outside the base shell's budget (user decision, session 8,
2026-10-20; W20-webdock-shell). The K16/K19 budgets (≤ 150 MiB @ 1 output, ≤ +6 MiB per extra output, ≤ 4 mapped
surfaces per output) are for the **core profile with no mod on**; a mod that is off costs nothing (Ma). An enabled mod's
cost is measured (mod on vs off, same profile) and recorded in BENCH "Mods" and its manifest's `cost`, and Settings
shows it before the user turns the mod on (Shōjiki). First case: the web dock's per-output edge window costs about
**6.2 MiB USS per output** (gles2, machine B, median of three; runs swing by ~40 MiB) plus **3.8 MiB once** for the shared
dock window after the first reveal, 0 commits idle, no growth over 20 reveals. *Why:* the per-output edge window is
its own Qt layer window, so no QML change gets it near 1 MiB; the alternatives were hover only on the bar's edge
(reusing the bar window) or one edge window following focus (no hover on unfocused outputs) — both cut the feature the
user asked for (K40). The base budget's per-output headroom (+6.0 of +6) stays reserved for core surfaces.

**K42** 🟢 Chrome axis, decor recipes and a pop "sekai" look (user request, session 9: `INSPIRATION.md` — SekaiPop,
Capsule, Vitreus, pleamar). (1) A new theme axis `theme.chrome` = `flat | keycap`. Keycap is SekaiPop's "one block,
everywhere": an outline in palette role `line`, a ring in role `ring` between outline and fill, and a hard shadow
straight down that the block sinks into while pressed, springing back with overshoot
(<https://github.com/Blapples/SekaiPop> `modules/common/widgets/Pill.qml`). Renderers read only tokens
(`chrome.style/outline/ring/shadow/line/ring_color`) through `Block.qml`; no renderer branches on a theme name (rule 4).
`a11y.high_contrast` forces flat. (2) Palette roles `line` and `ring` join the role set, derived when a palette leaves
them out. (3) Decor packs get their recipe half (DESIGN-SYSTEM §4): `theme.decor` (`none | sekai`) puts the pack's
recommended axis values at the `theme:<pack>` layer, under the user's own values, so a pinned value still wins and
every recommended value's provenance says `theme:sekai` (Shōjiki). Recipes are code (`kurashi_theme::decor_recipe`)
until mods can ship them. (4) Springs as tokens: `motion.spring.{on,overshoot,spring,damping}` (calm settles, lively
bounces, keycap bounces most; `none` = off); morphs that retarget use them (Capsule's island morph, pleamar's "every
property is a spring"). (5) Icons: Material Symbols Rounded by ligature when installed (`font.icons`), else the
component's text glyph; HM installs it with Nunito (`programs.kurashi.fonts`). (6) Tonal `color.selected` and
`color.data.1..4` (I51, I63). *Why:* identity without forks of every component; one switch for the whole look, but
still the user's settings on top.

**K43** 🟢 Desktop widgets as a core surface, opt-in per output (session 9, SekaiPop's desk). `desktop.*` keys; one
content-sized bottom-layer window per output while on, none while off (Ma, K16); the `sekai` decor recommends it.
Cards read existing documents only (svc.clock, svc.media, mod.weather) — no new service. *Why:* the user asked for
SekaiPop's concepts and "almost feature complete"; a desk is the visible half of that look. Its per-output cost is
outside the base budget while off by default (as K41 for opt-in mods). UX brief `docs/ux/desktop.md`.

**K44** 🟢 Launcher modes and the bar's window list (session 9; Capsule's launcher, SekaiPop's dock). The launcher query
answers arithmetic with a first `calc` row (`kurashi_launcher::calc`), `:` with emoji (data from Vitreus, MIT,
`crates/kurashi-launcher/data/`), `;` with the cliphist history (HM `programs.kurashi.clipboardHistory`); launching
such a row copies it (`wl-copy`). A `note` row explains an empty or missing source instead of a blank list (Shōjiki).
`svc.workspaces` gains `tasks` (per output, the active workspace's windows, no titles) and `window.focus {id}`; the
top/bottom bar draws them as icons after the workspaces. *Why:* the user asked for "almost feature complete" and to
copy what works elsewhere; all of it is daemon data, the views stay thin (rule 1).

**K45** 🟢 A decor is a whole look, never a layout (user, session 10: "other styles should have/keep their distinct
look, just as sekai has its own"; "everything layout related should stay the same and looks/style wise should be able
to change with the themes"; WormShell `docs/05-surface-style.md`: a SurfaceStyle is not a palette and not a layout).
(1) Recipes name `theme.*` keys only (a test holds it): the K42 recipes lose `bar.height` and `desktop.enabled`. Layout
— bar edge and height, desk cards, island placement — is the user's and travels in profiles, which already store a
look and a layout together. (2) Chrome gains `soft` (Vitreus/pleamar: a faint light rim, a soft drop shadow, pressed
blocks shrink to `chrome.press_scale`) and `line` (ink outlines in the outline role, no shadow). New tokens
`chrome.soft/soft_dy/soft_color/soft_alpha/outline_color/outline_alpha/press_scale/groups`, `icon.fill/weight`, and
`font.icons` = Material Symbols Sharp under line chrome when installed. (3) Decors: `sekai` (keycap pop), `glass`
(soft, frosted, squircle, Inter), `terminal` (line, square, mono, quick calm motion), `washi` (line on wa-iro light,
small corners, Noto Serif). `none` keeps the user's own axes (the kurashi default: wa-iro, flat). HM installs the
families. *Why:* four distinct identities from one set of renderers, each a recipe (rule 4); the user's settings
still win (K42).

**K46** 🟢 Tasks and notes as a native mod over plain Markdown files, and desk cards from mods (v0.2 "notes, tasks";
I101). Mod `tasks`: a Markdown checklist (`- [ ] …`, Obsidian Tasks' `📅 YYYY-MM-DD` due dates and `⏫🔼🔽` priority
marks read and kept) and a Markdown note, both files the user may point into an Obsidian vault; default under
`$XDG_DATA_HOME/kurashi/`. The daemon reads and writes them (rule 1), watches them only while `mod.tasks` has a
subscriber (Ma), keeps every line it does not own untouched, and writes atomically. A new provide kind
`desk:<name>` → `qml/desk/<name>.qml` (row 120) puts a mod's card on the desk column after the core cards.
Todoist/TickTick are later backends of the same document. *Why:* a file is the most honest store — the user can read
it, sync it and edit it with any tool, and the vault already holds their notes.

**K47** 🟢 Daily-driver services, copied where others solved them (user, session 10: "get the desktop shell as complete
and usable as possible … don't reinvent it if they did it better already"). (1) **Idle** in the daemon over
`ext-idle-notify-v1` (one long-lived Wayland connection; the compositor applies apps' idle-inhibit itself): stages dim →
lock → screens off (`niri msg action power-off-monitors` through the adapter) → suspend (logind), each 0 = never;
inhibitors of our own: caffeine (DMS/ii idle inhibitor), media playing (DMS), logind `idle` locks. Replaces
swayidle/hypridle; HM stops recommending them. (2) **Night light** = a supervised `wlsunset` process (Noctalia
`NightLightService.qml`: the same flags), schedule always/manual/sun (sun takes the weather mod's place). (3)
**Keyboard layouts** from niri's event stream. (4) **Screen recorder** = a supervised `gpu-screen-recorder` (Noctalia
`ScreenRecorderService.qml`) or `wf-recorder`; screenshots are niri's own actions. (5) **Polkit**: the authentication
agent is Quickshell's `Quickshell.Services.Polkit` (as ii's `PolkitService.qml` and DMS) in a dedicated frontend
surface — an exception to rule 1 like the toolkit's own Wayland work: the agent must live in the process that draws
the dialog, the flow (libpolkit-agent, the setuid helper) is Quickshell's C++, no logic of ours. The daemon learns only
that a dialog is up (`ui.polkit {active}`) so the island stays out of its way. (6) **Rounded screen corners**
(`theme.shape.screen_corners`, Caelestia/shellseikatsu `ScreenCorners.qml`): one click-through overlay per output while
> 0. *Why:* these are what people miss first when they switch from Caelestia, Noctalia, DMS or ii.

**K48** 🟢 Media and desk polish (session 10, wave 24; Caelestia, DMS, Noctalia, shellseikatsu). (1) Live audio levels:
`svc.audio.spectrum` from a supervised `cava` process (Caelestia `Cava.qml`, DMS `CavaService.qml`), refcounted, ≤ 30
patches/s while watched, nothing otherwise — the island's media bars and the media card draw it (I111); without cava
the bars are a still "playing" mark, not a fake animation (Shōjiki). (2) Cover colours: `svc.media.art_colors` via the
theme crate's material-colors extraction (shellseikatsu `MediaColorService`, DMS `MediaAccentService`). (3) Wallhaven
in the wallpaper mod (shellseikatsu `WallhavenService`): search, preview, set; network capability, API key optional.
(4) Desk layout: `desktop.order` (layout, so the user's and profiles', never a decor's) and an edit mode on the desk
(SekaiPop "Edit Desktop"): reorder by drag or keys, then save. (5) Settings rows grouped as section cards (DMS/Noctalia
settings) with icons per section (I104 rest).

**K49** 🟢 App theme export (VISION "app theme export", roadmap M2 "exporter"; user, session 10: "theme integrations"
from shellseikatsu). The daemon renders the final palette through templates in **matugen's syntax**
(`{{colors.<role>.<mode>.<format>}}`) into files under `$XDG_CONFIG_HOME` for the targets in `theme.export`
(gtk3, gtk4, qt/qt5 via qt6ct/qt5ct, foot, kitty, alacritty, ghostty, niri), only when the content changes.
Templates: DankMaterialShell's GTK, qtct and niri ones (MIT), shellseikatsu's terminal ones; matugen role names map
onto ours (`primary` = `accent`, `background` = `surface`, containers derived), so users' matugen templates work too
(`~/.config/kurashi/templates/<name>` overrides). kurashid never edits an app's own config: `svc.theme_export`
reports the include line each app needs and whether it is there. *Why:* one theme for the whole desktop is what
matugen setups (DMS, Caelestia, ii, Noctalia) give; writing our own files and leaving the user's config alone keeps
it honest and reversible.

**K50** 🟢 Decor packs are files (WormShell `05-surface-style.md` "a SurfaceStyle is a folder pack"; shellseikatsu's
`Services/Modes/*.qml` preset manifests). `decors/<name>.toml` = `name`, `label` (i18n key or plain text), `[recipe]`
of `theme.*` values (anything else is dropped and reported). Bundled packs are compiled in (as palettes); a pack in
`$XDG_CONFIG_HOME/kurashi/decors/` replaces a bundled one of the same name or adds one; mods' `decor:` provides read
`<mod>/decors/<name>.toml` next (I103). `theme.decor` becomes a string with offers from source `decors` (`none` =
your own). *Why:* identity packs (v0.3) and the user's own looks without a Rust change; the K45 rule (looks, never
layout) is enforced by the loader, not by review.

**K51** 🟢 An app dock (roadmap v0.2 "dock/sidebar"; DMS `Modules/Dock`, Noctalia `Modules/Dock`, ii `modules/dock`).
`dock.*` is layout (the user's and profiles', never a decor's): per-output on/off and edge, autohide (a thin edge
window reveals it, as the web dock's strip, K40), pinned desktop-entry ids, icon size, running apps. Running windows
come from `svc.workspaces.windows` (every window: `{id, app_id, workspace, output, focused}`), grouped by app id;
click = focus (cycle on repeat) or launch, middle = new window, right = a menu (pin/unpin, close). Off by default:
its per-output cost is opt-in (K41).

**K52** 🟢 Compositor adapters (roadmap v0.3; WormShell `10-compositor-adapter.md`). One `AnyCompositor` (an enum, no
dyn: the trait is not object-safe), chosen at startup from `KURASHI_COMPOSITOR` (`niri|hyprland|sway|none|auto`), else
`NIRI_SOCKET` → niri, `HYPRLAND_INSTANCE_SIGNATURE` → Hyprland, `SWAYSOCK` → Sway, else none (documents say
unavailable). Sway: hand-framed i3-IPC (no new dependency); Hyprland: its request and event sockets. Events re-read
only the domain they touched; no polling. Hyprland's global workspaces are listed under the monitor that shows them.
Screens off on Sway/Hyprland need a wake guard (they stay off until told): kurashid turns them on at the next input
seen by `ext-idle-notify`; screenshots there use grim/slurp. `kurashi doctor` names the adapter and its gaps. *Why:*
CLAUDE.md's "designed for Hyprland / MangoWM / Sway adapters"; and the headless test sandbox (sway) now runs the real
adapter path instead of a fake.


**K53** 🟢 Style ⊃ Look + Palette (user, session 11: "a clear differentiation between what a Look, a Style, a Palette or
Chrome is"; "fixed Style presets that reset previous style related settings"; "If a Look just changes the color of an
already existing other look it should be a color Palette instead"). Three kinds of appearance pack, each a file
(`kurashi-theme::appearance`, bundled + `~/.config/kurashi/{looks,styles}/`):
- **Palette** (`palettes/*.toml`, `theme.colors.palette`): colours only, as before.
- **Look** (`looks/*.toml`, `theme.look`, default `kanso`): the form and feel without colour — `LOOK_KEYS` (chrome,
  corners, radius scale, material kind/opacity/blur, motion profile/speed, type family) and the `[slots] frame` art.
  A look naming a colour key is refused. The 18 decors split into 17 looks: the shared forms `kanso` (plain) and `soft`
  (rim + shadow) replace catppuccin/rose-pine/tokyo-night, whose difference was colour.
- **Style** (`styles/*.toml`, `theme.style`, **default `washi`** — user: "the paper like (Washi) look as a default on a
  fresh install"): `look` + `palette` + a recipe of the recommended scheme, density and tweaks of its own look's keys (`STYLE_KEYS` + scheme).
  Each pack has a `category` (`modern`, `inspired`, `retro`, `fiction`; user files without one: `custom`) for
  Settings' grouping; offers carry it as `group`.
- **Layering:** one `theme:` layer whose entries each name their pack (`Source::Theme("look:washi")`,
  `"style:washi"`): the look's recipe, then the style's look/palette/recipe — a style's look tweaks apply only while its
  own look is in effect (a look the user picks over the style is that look, not the style's version of it). The look in
  effect is the one set outside the theme layer, else the style's, else the schema default.
- **Reset semantics:** `theme.style.apply {name}` resets every user value of `STYLE_KEYS` and sets the style — one
  undoable transaction, so the style is recreated exactly; `theme.look.apply {name}` does the same for `LOOK_KEYS`.
  Light/dark (`theme.colors.scheme`) is the user's mode: a style recommends one until the user picks, and applying a
  style keeps it (user: "every theme should have a light / dark mode" — all 19 palettes now have both, a test holds
  it). Accessibility preferences (contrast, colour-blind shift, text scale, OLED), the seasonal tint, screen corners
  and app export are never reset either. The theme document's `appearance {style, look, palette, overrides}` lists the keys that differ
  from the style ("changed from the style · Reset").
- **Previews** move out of `theme` into their own document `theme.previews {styles, looks, palettes}` (looks drawn in
  the palette in effect, palettes in the look in effect), watched by Settings only — the shell's surfaces never receive
  them (Ma).
- **Migration:** schema v2; `theme.decor = X` → `theme.style = X` (every old decor is a style of that name; `none`
  stays `none`), in config.toml, profiles and managed.toml. Token `decor.frame` keeps its name (the look's art slot).
*Why:* a decor mixed form and colour, and its recipe sat under the user's values, so returning to a look meant resetting
settings by hand. Shellseikatsu's presets and WormShell's packs are both "whole aesthetic" presets; Noctalia/DMS/
Caelestia keep colour schemes apart from the shell's form — this keeps both, named.

**K54** 🟢 Sidebars, a core surface apart from the web dock (user, session 11: "a simple styled sidebar that goes from
one edge to another (if there is a bar it should go to the bar rather than the edge) just like … illogical-impulse";
"maybe the sidebar should be something separate from the webbar"). Left and right sidebars (`frontend/surfaces/Sidebar.qml`,
card W29-sidebar, docs/ux/sidebar.md): one layer window per open side, none while closed (Ma), anchored top+bottom+side
with exclusive zone 0 so the compositor stops it at the bar. `sidebar.style` `panel` (flush, ii) | `floating` (inset,
the look's chrome), `sidebar.width`, `sidebar.right` (sections from source `sidebar.sections`: header, toggles,
sliders, notifications, calendar, media, then mod panels), `sidebar.left` (tabs from `sidebar.tabs`: mod panels — the
AI chat by default), `sidebar.from_bar` (the bar's quick button opens the right sidebar). State in `runtime.ui`
(`sidebar`, `sidebar_output`), one at a time with the Stage and the launcher. The web dock stays its own mod; whether it
becomes a sidebar tab is open with the user (I116). Keys: Mod+Shift+N (right; Mod+N stays the notification centre),
Mod+A (left). *Why:* ii's sidebarLeft/Right (copied: the anchoring, sections, tabbed left pane) without
shellseikatsu's sizing and focus races.

**K55** 🟢 Light or dark has modes, and a style takes it over (user, session 12: "Light/Dark should have multiple Modes:
Follow OS/Auto (detects OS setting), Follow Wallpaper (Depending on the wallpapers color adjust the shells color to
dark/light), Dark, Light. When a Styles is toggled it should overwrite that settings and follow the Style by default.
Users can press reset to go back to their previous default then."). Supersedes the K53 amendment (light/dark as the
user's mode a style never touches). `theme.colors.scheme` = `auto` (default) | `wallpaper` | `dark` | `light`.
`auto` reads xdg-desktop-portal Settings `org.freedesktop.appearance color-scheme` (`ReadOne`, `Read` before portal
1.17) and follows `SettingChanged` — the value GTK 4, Qt 6.5+, Firefox and Chromium read too — watched only while the
mode is `auto` (`kurashid/src/os_scheme.rs`, Ma); no portal or "no preference" → dark, and the theme document says so.
`wallpaper` takes the mean CIE L* of the wallpaper mod's applied picture (`stages::mean_lightness`, light from 55) —
the same picture palette `wallpaper` reads (K34), held while either needs it; no picture yet → dark, said so. The
scheme joins `STYLE_KEYS`: applying a style resets it, so it follows the style (theme layer `style:<name>`); the
user's own mode from before is kept in `$XDG_STATE_HOME/kurashi/scheme-before` (a second style keeps the first
remembered mode) and `theme.scheme.restore {}` sets it back (one undo step). The theme document's `appearance` gains
`scheme_effective`, `scheme_detail` (`os`, `os_unknown`, `wallpaper`, `wallpaper_waiting`, `""`) and `scheme_before`.
The quick and sidebar Dark tiles show the scheme in effect and set dark or light outright. *Why:* GNOME/KDE/macOS
"Auto" follows the system; matugen/Caelestia/DMS derive the scheme from the wallpaper; a style is a whole aesthetic
(K53), so it owns light/dark until the user picks again, and "Back to Auto" undoes only that.

**K56** 🟢 The web dock in the sidebar fills it (user, session 12: "It should be able to be used in the sidebar but
inside of it it fills the whole sidebar instead of being phone shaped"; resolves I116; card W30-webdock-sidebar, rows
250–252). The web dock offers panel `panel:webdock` (tab value `mod:webdock:webdock`) for `sidebar.left` and
`sidebar.right`: a row of pin keys over the page, which fills the pane — no phone frame. One engine, one page per pin
(K38 kept): the web host maps a second layer window (`kurashi-webdock-side`, Overlay, anchored like the sidebar, exclusive
zone 0) only while the sidebar rests open on a site, at the place the panel reports (`webdock.sidebar`, panel property
`placement`), and moves that pin's page between its windows (QQuickItem reparent, no reload — spiked headless). The same
pin at the edge and in the sidebar: the sidebar shows it live, the edge card says "shown in the sidebar". Closing the
sidebar unmaps the window (0 frames) and freezes the page; it stays loaded under the dock's own unload rules, a page in
an open sidebar counting as shown. *Why:* Vivaldi/Edge/Opera web panels are a page beside the content at the panel's
full size — a phone bezel inside a sidebar wastes its width. Host memory with the window mapped: to measure (BENCH).

**K57** 🟢 The config document publishes its own revision (`history.rev`, the `rev` an `applied` answer carries).
Settings' preview takes back its own previous step before the next only while nobody committed after it (K27); it
compared the *document's* revision, but one apply patches the document several times (values, overrides, offers), so
a preview moved across several choices stacked undo steps instead of staying one (found when light/dark grew to four
choices, K55). *Why:* the transaction counter is the only honest "did anyone else commit" signal; fixture
`snap_config.json` and PROTOCOL updated.

**K58** 🟢 The sidebars open without a key (user, session 12: "The new sidebar doesn't toggle at the moment, or I don't
know how to open it at all"; I154). `sidebar.bar_buttons` (default on): a button at each end of the bar — the left
sidebar's at the start, the right one's at the end (none while `sidebar.from_bar` already makes the quick button open
it); the launcher's `>` commands `sidebar.right.toggle` / `sidebar.left.toggle` (argument-free actions on the focused
output); Settings › Sidebar "Open now" and the default keys. The HM default binds carry `Mod+Shift+N` / `Mod+A` (bind
entries may carry JSON arguments). *Why:* a surface reachable only by a key the user must first wire into niri is not
discoverable; ii puts its sidebars on the bar's ends, Windows 11 on the taskbar's corners.

**K59** 🟢 Material textures and their light (user, session 12; I163; `docs/ux/texture.md`). A texture is a colourless
relief — a seamless tile of normals, cavity and ink generated by the daemon (`crates/kurashi-texture`, deterministic,
cached by its parameters) — shaded by one formula (DESIGN-SYSTEM "Texture and light") on the GPU (`Relief`) and on the
CPU (wallpaper bake, Settings swatches). Config `theme.texture.{kind, scope, strength, scale, wrinkles, tint, text}` and
`theme.light.{mode, angle, elevation}`; tokens `texture.*`, `light.*`. Scope `shell` (default) | `wallpaper` (baked into
the picture the wallpaper mod hands its backend, through a host-provided picture filter) | `shell_wallpaper` |
`everything` (a click-through overlay layer per output). The sheet is continuous in output coordinates. Shade is black
at α (an exact multiply under a normal "over" blend), light is a screen blend, so even the overlay modulates apps.
Light: `static` (compass angle, elevation), `pointer` (a lamp at the pointer — only over the shell's own surfaces, a
Wayland client sees the pointer nowhere else; it glides back to the static light; the frontend tracks it, a view
concern like hover, never sent to the daemon), `daytime` (solar azimuth/elevation of the weather mod's place, NOAA
equations as the night light; a 5-minute daemon tick only in that mode). The kind, strength, scale, wrinkles and tint
are look keys (a look or style recreates its material; the user's own comes back with `theme.texture.restore`, as K55);
scope, text and light are the user's. High contrast and reduce transparency force the texture off. *Why:* a material
with baked light and colour (iOS 6 skeuomorphism) goes stale and clashes with palettes; one light for every surface and
no colour of its own keep it a quality of the shell, not a skin. Fluent's Acrylic noise and Reveal highlight are the
precedents for grain and a pointer light. Rejected: a shell-drawn wallpaper (a full-output buffer per output, BACKLOG
I7), true blend modes over apps (a layer surface cannot read what is under it; Hyprland's `screen_shader` can, I164),
screen filters in the same feature (I165).

**K60** 🟢 紙 kami, the text colour and a Japanese font chain (user, session 12). Style and look `kami` (category
`inspired`): palette `kami` (warm white paper / blue-black paper, a red correction pen as accent), `paper_dots` texture,
frame `sketch` (hand-drawn outlines: two seeded pen passes, never animated), Kalam + Klee One (both SIL OFL, installed by
the HM/NixOS modules via `google-fonts`), `theme.colors.ink = blue`. `theme.colors.ink` = `palette` (default) | a named
ink with a light- and dark-scheme shade (`blue`, `black`, `sepia`, `red`, `green`, `violet`) | `custom`
(`theme.colors.ink_custom`): a palette stage before `wcag` sets `on_surface` and thins `on_surface_variant` from it, so
legibility still wins. `theme.typography.family_jp` (a look key) makes the Japanese family a chain of its own — until
now it was fixed to Noto Sans CJK, so washi's serif never reached Japanese text. *Why:* the user asked for a
presentable paper style with a handwritten blue font and a general text colour option; an ink with two shades follows
light/dark the way a pen colour would.

**K59 amendment** (user, session 12) — light mode `wallpaper`: a lamp at the wallpaper picture's brightest region
(`kurashi_texture::light_spot`: smoothed-luminance peak, light-weighted centre of the bright pixels within a quarter of
the picture around it; none when the 97th percentile stands less than 0.12 above the median), its colour halfway to
white; token `light.lamp` `[x, y]` (fractions of the output), the shader's and the bake's lamp. The picture is the
theme's, else an output's (the wallpaper mod's document, held while this light is chosen); decoded once per picture on a
blocking thread. Material `paint`: oil paint on canvas with deep brush strokes (card W31-paint). The tile is two files
(rows 280–281): an opaque RGB relief and a white ink map with coverage in alpha, because Qt premultiplies textures.

**K61** 🟢 Deeper texture, relief shadows, the spotlight, controls, a carried sheet, cracks, brush strokes and a material
of the wallpaper's own (user, session 13). `theme.texture.depth` (0.5–3) steepens the normals; `strength` reaches 2 (the
legibility cap still holds — depth and shadows never pass `texture.amp`). `theme.texture.shadows` (auto | off | on):
self-shadowing from a height map (a third tile file, `<tile>-height.png` + its relief in px), 8 samples toward the light
over at most 24 px — longer for a flatter light, as the user asked ("angling the light flatter or higher to have
longer/shorter shadows"); auto = the material's own (`Material::shadow`: paint and brush on), the kami look sets on (user
choice "On for kami/paint"; a recipe value, never a renderer branch — rule 4). `theme.light.color` (natural | white |
warm | cool | custom). Light mode `spotlight` (user choice over a steered direction): a lamp pinned where a ray from the
output's middle in `theme.light.angle`'s direction meets the edge (`kurashi_texture::pin`, the square of fractions so
every aspect ratio agrees), at `elevation`'s height, its beam (`theme.light.beam`) aimed at the pointer — rests aimed at
the middle when the pointer is off the shell; outside the beam the relief keeps 30 %. `theme.texture.controls`: the relief
over buttons, sliders, switches, chips and icons; pictures (covers, thumbnails, avatars) opt out. `theme.texture.sheet`
(user choice: carried by default): a surface in motion takes its sheet along and lands exactly on the continuous sheet
at rest; `fixed` is K59's still sheet, `separate` a sheet per surface. `theme.texture.cracks` + `crack_style` (stone |
glass) and kind `brush` (long, continuous hairy strokes) are tile parameters (`Params`, the cache name). I169: token
`texture.lit` weighs the light half down to 0.6 on dark grounds. `theme.texture.wallpaper.{own,kind,strength,scale,
wrinkles,cracks}`: the bake's own material (no legibility cap on the wallpaper). The formula stays one function,
`kurashi_texture::shade_at` (CPU reference) mirrored by `relief.frag`. *Why:* the user asked for more depth, coloured
light, pinned vs follow lights, texture over every element, surfaces that own their texture, cracks, a second brush and
separate wallpaper/shell materials (session 13).

**K62** 🟢 The pen (user, session 13): `theme.pen` — `line` (solid | dotted | dashed | broken | rough) and four modifiers
for outlines (`pressure` = fountain-pen swell and thinning, `breaks` = skips, `fade` = ink flow, `wobble` = a hand that
wanders, straight lines and curves alike) and the same four for text and icons (`text_*`, through a layer effect over a
block's content — off by default, it costs one layer per block while on). Each modifier is separate and combinable, as
the user asked. Seeded per size, never animated (Ma); high contrast forces all of them off. Tokens `pen.*`; look keys, so
a look can carry a pen (kami: pressure 0.35). *Why:* "dotted lines or disconnected lines as an outline … or very uneven
lines" and "slightly thinning/thickening and slightly disconnected and slightly less in opacity, just like … a fountain
pen … Each of those should be a visual 'modifier'" (user, session 13).

**K63** 🟢 Settings as a sheet (user, session 13): `settings.window` = `window` (default: today's xdg toplevel the
compositor places and tiles) | `sheet` — the same on-demand process (K2: no cost while closed) maps a layer-shell surface
centred on the focused output over a softly dimmed backdrop, exclusive keyboard, Esc or a click on the backdrop closes
(user choice: a modal sheet). As a sheet it is a shell surface: material, light and (carried) sheet like the rest. *Why:*
the Settings window was the one surface the texture and light never reached, because it is a compositor window; the
user asked to toggle between "a normal compositor window" and "a quickshell hosted settings window that overlays in the
center of the screen".

**K49 amendment** (W34, session 13): `gsettings` is the one export target that writes settings instead of a file:
`org.gnome.desktop.interface` colour-scheme, font-name and icon-theme from `templates/gsettings.ini`, only where the value
differs; the values last applied are kept (an unchanged config patch runs nothing); a `gsettings` that does not answer
within 3 s is stopped; opt-in like every target. Qt (qt6ct/qt5ct) and KDE (kdeglobals) get the lines their own configs
need from `templates/lines/*.conf`, shown and never written; KDE apps get a colour scheme file (`Kurashi.colors` in
`$XDG_DATA_HOME/color-schemes`). niri writes `niri/kurashi.kdl` (focus ring, border, shadow, corner radius, animations
from the motion profile); the old `kurashi-colors.kdl` stays a stub while an include names it. A render that leaves a
placeholder unfilled is never written — the last good file stays (an unfilled value in niri's KDL would break its
whole config). Placeholders beyond colours: `templates/README.md`. *Why:* the user wants every app to follow the shell
"by default", icons and fonts included, and the compositor to match the shell's shape and motion (I175, I183, I184).

**K49 amendment 2** (session 20, user): more targets — zellij, fzf (noren's picker), Neovim, Helix, Zed, Firefox, Zen, Vesktop (Discord), Spicetify
(Spotify), Obsidian, and the compositors Hyprland, MangoWM and sway beside niri. Four switches under "Apps that follow"
reach every compositor that supports them, and each one off leaves the compositor's own setting (the line is empty):
`theme.window_frame` (border at the shell's outline width, accent/outline; niri: border in place of the focus ring),
`theme.inactive_transparent` + `theme.inactive_opacity` (niri, Hyprland, MangoWM; sway has none),
`theme.window_animations` (default on: niri's springs as before; Hyprland/MangoWM on the continuous curve and standard
duration, not a 1:1 copy; sway has none) and `theme.window_titlebars` (sway's own; Hyprland only through hyprbars;
niri/MangoWM draw none). An include line may name values (`{{paths.config}}`: Firefox's `@import` needs a file URL)
and a `~/` include file sits under `$HOME` (Zen's profile). Apps whose reader lives in a per-profile or per-vault
folder (Firefox, Zen, Obsidian) get our file under `$XDG_CONFIG_HOME/kurashi/apps/`; Vesktop and Obsidian are switched
on in the app. No reader without editing the app's config or installing something: VSCode, Anki, Steam, Signal,
Chromium-based browsers (BACKLOG). *Why:* the user wants their daily apps and every compositor kurashi targets to
follow the shell.

**K64** 🟢 Keyboard shortcuts are config (I72, user session 7 / 13): `keys.*` — one combo per shell action
(launcher, notification centre, sidebars, quick settings, session menu, lock, Settings, web dock, volume, mute,
brightness; `""` = none) and `keys.write` (default off). With `write` on, kurashid writes the compositor's binds file
from them (niri: `$XDG_CONFIG_HOME/niri/kurashi-binds.kdl`, `spawn kurashi act …`), only when the content changes, and
reports the include line (K49's pattern: our own file, never the user's config). A file Home-Manager manages (a store
symlink) is not overwritten: the row says so. Settings shows the page "Keys" with a shortcut recorder and flags two
actions on one combo. *Why:* the user wants to change shortcuts in Settings; until now only the HM module wrote them.

**K64 amendment** (W35-keys): a file at the path without kurashid's header (`foreign`, e.g. a pasted copy of the
snippet) is never written, nor a Home-Manager symlink (`managed`); with writing off kurashid's own file becomes an empty
`binds {}` stub, because niri refuses a config whose include is missing; a changed file is checked with `niri validate`
before it is written (a key niri refuses is left out with its reason, any other refusal writes nothing); `svc.keys`
reports per shortcut whether the user's own niri config binds the same combo before (`replaces`) or after
(`overridden`) the include. Settings records shortcuts with Quickshell's shortcut inhibitor active, so the compositor's
own binds reach the field.


## K65 — wave 36 contracts: island system events, hidden desk cards, Settings by page (2026-10-25, session 13)
Three small contract additions ahead of wave 36. (1) `island.main.system_events` (default on, refines K30): off, kurashid
drops the island's permanent `svc.power`/`svc.bluetooth`/volume/brightness subscriptions and their transients — Ma for
users who never want them (I18). (2) `desktop.hidden` (list, refines K48): the desk's edit mode hides a card instead of
the user disabling a whole mod; a hidden card keeps its place in `desktop.order` (I136, I119). (3) `settings.open {page}`
(refines I25): opens Settings on a page (`keys`, `mod:<id>`) for links that are not one key, e.g. "Set up shortcuts" or a
mod's tile menu (I40). *Why:* each was a frontend stand-in or a missing deep link reported by an earlier card; none
changes an existing shape.

## K66 — wave 37 contracts: island face, forced services, quick tile tokens, the agenda's day (2026-10-25, session 13)
Four rows deferred by earlier cards, accepted now. (1) `island.expand {face?}` (row 203, refines K24): the calendar's
bar widget opens the clock card on its agenda even while media is current. (2) Additive `forced_by` on the six service
documents the quick card shows (row 103, refines I50): a forced key that holds a service switch is now visible on its
tile (Shōjiki), not only in Settings. (3) `quick.tile.on.{bg,badge,fg}` component tokens (row 104, rule 4): a palette
tunes the on state without a frontend change. (4) The `clock.expanded.day` slot gets `extra: {date}` (row 200): the
agenda no longer walks up its parents to find the selected day. *Why:* each replaces a frontend stand-in; all four are
additive.

## K67 — drop shadows you can set, and shadows that follow the light (2026-10-25, session 13; I173b)
`theme.material.shadow` (strength 0–2, default 1 = the look's own), `shadow_angle` (degrees, default 180 = straight down,
today's look) and `shadow_follow` (default off; needs a material, since the light lives there). kurashi-theme resolves
one shadow vector for every block and surface — tokens `shadow.dx`, `shadow.dy` (unit direction × the look's length ×
strength; with `shadow_follow` the direction is away from `light.dir` and the length grows as `light.elevation` falls)
and `shadow.alpha_scale` — and the keycap's hard shadow, the soft shadow and the press sink all use it. A light that
moves with the pointer (pointer, spotlight) casts from its rest direction: shadows never repaint on pointer motion (Ma,
rule 5). *Why:* the user (session 13, item d): "static shadow by default but option to adjust it to the light source
dynamically"; the lead's review in I173: drop shadows from the light are cheap and coherent, true cast shadows across
windows need the compositor (out of scope).

*K67 amendment (wave 42, row 423):* `shadow`, `shadow_angle` and `shadow_follow` require `theme.chrome` not flat and not
line, so Settings shows them inert, with the reason, under the looks that draw no shadow.

**K64 amendment 2** (W38-keys, I189): Sway and Hyprland get binds files of their own (`sway/kurashi-binds.conf`,
`hypr/kurashi-binds.conf`) under the same header/foreign/managed/stub rules. Each is judged by the compositor's checker
before it is written (`sway -C` — which exits 0 for an error inside an included file, so its error text decides;
`hyprland --verify-config`; `niri validate`). Sandbox probes with real key presses showed single-quoted JSON is the only
`exec` argument form that reaches `kurashi act` intact under Sway. niri binds carry `hotkey-overlay-title` so niri's own
cheat sheet names kurashi's shortcuts.

## K68 — split memory budgets; the minute flip is the one idle commit; island faces restrict (2026-10-25, session 13)
User decisions after W35-perf. (1) **Memory:** the core budget stays ≤ 150 MiB PSS at one output (+6 per extra output)
for the bare shell (no material, no web dock); the material and the web dock get allowances of their own (BENCH
budgets: material + ≤ 55 / + ≤ 12 per output, overlay + ≤ 35; web dock + ≤ 10 USS / + ≤ 4 per output), sized just above
the W33/W35/W38 measurements (+18…53, +4…11, +30; +4.9…8). (2) **Idle:** the bar clock's minute flip is capped at 300 ms
and is the only idle commit the budget allows (B34, I193). (3) **Island faces:** `island.main.faces` restricts which faces
the island may show, as its label says; an unlisted face never shows and `island.expand {face}` for it is refused
(`island.error.unknown_face`; I209 — today the list only orders). Two limits: system transients (volume, brightness, power, Bluetooth) stay governed by
`island.main.system_events`, not by the list; and a user on the default list must not lose a face they see today — a
newly enabled mod's face joins the default list (the card decides how, without writing the user's config behind their back). *Why:* the user chose "raise and split", "shorter
flip" and "restricts" (session 13); placement stays as built (toasts/centre under the island, panels under their widget).

*K68 follow-ups (wave 42, rows 451, 452, 473):* a list that names no registered face falls back to the default face (else
the first registered one) alone; a card open on a face the island stops offering closes; `save_profile` keeps a value the
user or a profile set even when it equals the schema default (forced, Nix and the look's values keep the non-default
rule), so a saved list restricts again on load (K7).

## K69 — the shell ships its own icon subset; a missing name falls back to the full family (2026-10-25, session 13; I194)
The kurashi package installs "Kurashi Symbols Rounded" and "Kurashi Symbols Sharp" (`nix/icon-font.nix`: Material
Symbols cut to the ligatures in `nix/icon-names.txt`, every axis kept) under `share/fonts/truetype`; the Home-Manager and
NixOS `fonts` defaults and the devShell list the same derivation first, Material Symbols after it. `font.icons` prefers
the subset (line chrome: the sharp cut, then the full sharp family, before the rounded subset), else Material Symbols,
else ""; the new token `font.icons_fallback` names the full family of the same cut when `font.icons` is the subset.
`Icon.qml` moves a name that renders wider than 1.5 × size to the fallback family, and a name neither family draws to
its glyph or a bullet, so an icon never shows as a word. `nix/icon-names.txt` is the one list of names;
`tools/check-icon-names.sh` regenerates it from the sources in `just check`. Mods declare no icon list (MODS.md): their
names fall back at run time. *Evidence:* BENCH "2026-10-25 — W41 icons" — pixel identity 0 strong pixels (30 pairs);
icon font resident 22.5 → 13.9 MiB RSS (W39); with the washi grain memo, PSS @1 output 157.5/158.2 → 152.3/152.4 MiB and
the quick card 48–50 → 22 ms warm. The core budget (150, K68) is still 2.4 MiB away.

## K70 — the frontend loads the image formats it draws, and two allocator arenas (2026-10-25, session 13; I194)
`frontend/launch.sh` replaces every Qt plugin dir that has `imageformats/` — those on `QT_PLUGIN_PATH` and those
nixpkgs' Qt patch derives from each PATH entry (`<entry>/../lib/qt-6/plugins`) — by a symlink copy under
`$XDG_RUNTIME_DIR/kurashi/qt-plugins-<pid>` that keeps SVG, JPEG, WebP and GIF (the icon themes, the wallpaper library's
png/jpg/webp/gif/bmp, clipboard PNGs); PATH entries point at links to the same dirs, so commands resolve as before.
`KURASHI_IMAGE_FORMATS` names the kept formats, `all` disables the filter. It also sets `MALLOC_CONF=narenas:2` for
quickshell's jemalloc (48 arenas on 12 cores by default; an idle window's arena keeps its freed pages) unless the user
sets one. The launcher window stays persistent (K16): made on first open it cost +6…+17 ms on that open, and a window
re-made per open scattered the 20-cycle growth 3–4× wider. *Evidence:* BENCH "2026-10-25 — W42 memory": PSS @1 output
126.3/123.8 → 110.4/107.1 MiB in same-run pairs (−16, the arenas); the plugin filter −9.9 MiB RSS of libraries in every
run (PSS only where no other process shares them); idle frames 0; popup and launcher first open unchanged; start-up
+50 ms in launch.sh. The tests start `qs -p` directly and do not exercise this yet (row 462, I217).


## K71 — layout: one bar per edge, a screen frame, three draw modes, one reveal model (2026-10-26, session 14)
The user's draft (session 14, points 1–8, 11, 12, 14) asks for a screen frame, draw modes that apply to every
surface, floating bars, bars on several edges, modules pinned to edges, and bars/sidebars/dock that are always
shown, shown on hover or hidden. They are one concern — where the shell's surfaces stand and how they meet — so they
get one owner: the daemon's **layout step** (ARCHITECTURE §4 already gave it corner ownership) and one document,
`runtime.layout` (PROTOCOL §3.1, fixture `fixtures/ipc/server/snap_runtime_layout.json`). Layout is the user's, never
a look's (K53, COMPOSITION §6): no style or look sets these keys; looks give only the tokens the frame and the joins
draw with (rule 4). User decisions (session 14): preset **dynamic**; the frame **reserves space** by default and may
be set not to; sidebars **slide in from their screen edge** in every mode (replaces W34's grow-from-the-button
motion; the fillet to a bar stays); **one bar per edge**.

**Schema v3** (one bump, one migration `v2_to_v3`, run on `config.toml`, its `[outputs.<name>]` tables, user and
bundled profiles; `managed.toml` is written by Nix and is migrated in memory the same way):
- `layout.draw` = `floating | dynamic | connected` (default `dynamic`) — the preset every component follows.
- `layout.reveal_delay` (ms, 250, 0–1000) — the dwell for every hover reveal; an edge another output touches waits
  twice as long (the dock's I137 rule, now everyone's).
- `layout.frame.enabled` (per output, false) · `.thickness` (8 px, 2–32) · `.radius` (inner corners, 16 px, 0–48) ·
  `.reserve` (true).
- `edges.<top|bottom|left|right>` (all per output): `.bar` (top true, the others false) · `.visibility` ·
  `.reserve` · `.draw` · `.start` · `.center` · `.end` (module ids, `choices_from = "modules"`). An edge with a bar
  shows its zones in the bar; an edge without one shows each non-empty zone as an **edge module** (K72) pinned to the
  frame or the screen edge. Replaces `bar.enabled` and `bar.edge`; `bar.height` stays (one thickness for every bar;
  per-edge thickness is BACKLOG).
- `visibility` (bar, edge modules, dock, each sidebar) = `always | hover | empty_desktop | hidden`: always shown;
  shown after the pointer dwells on its edge (hidden again 400 ms after it leaves); shown while the output's active
  workspace has no window, else on hover (the dock's `emptyDesk` rule, I137); shown only when asked (key, CLI,
  `layout.toggle`). `reserve` = `auto | on | off`: auto keeps space only for `always`; `on` keeps it while hidden too;
  `hidden` never keeps space (`reserve` is inert there with the reason `layout.reserve.hidden`, Shōjiki).
- `draw` (bar, each edge, dock, each sidebar, the island) = `auto | floating | dynamic | connected`; `auto` follows
  `layout.draw`. The document carries the resolved value and `"source": "auto" | "set"` so Settings says
  "Auto (dynamic)".
- `dock.autohide` → `dock.visibility` (true → `empty_desktop`, the default, which is what autohide did; false →
  `always`) + `dock.reserve` + `dock.draw`.
- `sidebar.style` / `sidebar.width` / `sidebar.right` / `sidebar.left` → `sidebar.<right|left>.sections`,
  `.width` (resizable by dragging the inner edge, written on release), `.visibility` (default `hidden`: opened by
  key, button or `sidebar.toggle`; `hover` = point 14's edge dwell; `always` = pinned open), `.reserve`, `.draw`
  (`panel` → `auto`, `floating` → `floating`). `sidebar.bar_buttons` folds into the zones (the modules
  `sidebar_left` / `sidebar_right`); false removes them from the migrated zones.
- `desktop.order` → `desktop.right` and `desktop.left` (cards per side, top to bottom); `desktop.side` stays as the
  side for cards neither list names; `desktop.hidden` stays.

**Geometry rules** (computed in the pure crate `crates/kurashi-layout` — kurashid and kurashi-mock both use it, row
482 — from config, theme tokens and the outputs, unit-tested; PROTOCOL §3.1 lists the settled rules; rebuilt on config, theme and output changes, nothing polls). Every offset is measured from a screen
edge, so the daemon needs no output size. `band(e)` = the frame's thickness on `e` when the frame is on and no bar
sits flush there, else 0. A **dynamic** or **connected** component stands flush on what is under it (band, docked bar,
or screen edge) and joins it: dynamic with concave fillets of `join_radius` (token `radius.lg`), connected with straight
corners (radius 0); its free corners stay rounded. A **floating** component stands `gap` (token `space.sm`) away from
everything, every corner rounded, with the look's shadow. A docked bar *is* the frame's band on its edge (one sheet).
**Exactly one surface per edge holds that edge's exclusive zone** (`holder`): the frame's strip when the frame is on
and reserves, else the edge's bar, else the dock, else a sidebar, else an edge module; all others use
`ExclusionMode.Ignore` and the doc's insets. Caelestia's four 1×1 exclusion windows were not taken: a layer window
costs ~3.5 MiB (I11, B7), so the zone rides on a surface that exists anyway.

**Draw modes in brief:** bar — floating: inset by band + gap, rounded ends; dynamic/connected: flush, the frame's band
on that edge. Dock, edge modules, island — join the band or the bar on their edge. Sidebars — span from the bar (or
band) at one end to the band at the other, flush to their side, sliding in from it.

*Evidence:* user draft (session 14, images 1–13); Caelestia `modules/drawers/` (ContentWindow, Exclusions,
Interactions; research notes in `docs/ux/frame.md`); KDE Plasma 6 panels (floating, visibility "Always visible / Auto
hide / Dodge windows / Windows go below", panels on any edge); Waybar and HyprPanel (`modules-left/center/right` per
bar, one config per bar); the dock's own reveal rules (I137, B7).

*Amendments (W44 reviews, rows 510–531):* a docked bar carries its edge's frame strip and holds that edge's zone
(`holder: bar`; row 492 b measured cheaper than a strip window); a `hidden` bar is not the band (the frame bands the edge,
the bar comes out over it); a side bar's `span` comes from the daemon (the horizontal bars own the corners);
`layout.bar.move` keeps the destination edge's own modules after the bar's; a sidebar target of `layout.toggle` is
`sidebar.toggle` (one truth, no `shown` entry); `keys.bar_<edge>` and `keys.dock` bind `layout.toggle` (empty by
default); `"*"` in output maps is an alias views skip. A sidebar under a floating bar starts `gap` below it in every draw
mode (free rounded end, `joins: none`; user decision 2026-10-26, I253 (a)) — never over the bar's end.

## K72 — modules: one id, every variant (2026-10-26, session 14; user points 8–10)
A **module** is a placeable unit with one id: core ones (`workspaces`, `windows`, `island`, `volume`, `recorder`,
`keyboard`, `clock`, `quick`, `tray`, `sidebar_left`, `sidebar_right`) and mods' `widget:<name>` as
`mod:<id>:<name>`; the pseudo id `mods` stands for every enabled mod widget no zone names (where mod widgets went
before K71). The daemon's `modules` choice list offers them; `runtime.layout` carries zones resolved to entries
(`{id, kind, mod?, provide?}`), enabled modules no zone shows in `unplaced` and entries it cannot draw (unknown id,
mod off, no glance) in `problems`
— the faces pattern of W40 (offered back in Settings, row 450). A module may ship these variants, each optional and
each a provide the frontend already knows how to load: **glance** (`widget:` — the bar and the edge module),
**peek** (`peek:`), **expanded** (`panel:` or the face's `:expanded`), **desk card** (`desk:`), **sidebar** (a
`panel:` offered in `sidebar.*.sections`), **island face** (`island-face:`, whose expanded view is the face's
`:expanded`), **quick tile** (`slot:quick.tiles`). A variant a module lacks is not offered in that place (Settings
says why), never drawn empty. The timer mod (K73) is the first module to ship every variant; the existing ones' gaps
are BACKLOG rows (one per module). The rearranging edit mode ("redesign", SekaiPop) is deferred (BACKLOG).

## K73 — timer and pomodoro as a mod (2026-10-26, session 14; user point 16)
Mod `timer` (native tier, `crates/kurashi-mod-timer`, `mods/timer`): countdown timers and a pomodoro cycle (25 / 5 /
15 min, a long break after 4 rounds; all settings). The daemon owns the state (`mod.timer`: each timer's `{id, kind,
label, phase, round, duration_ms, ends_at_ms | remaining_ms, running}`) and fires the end (a notification and an
island transient, sound by the notification server's hint); the frontend interpolates the remaining time from
`ends_at_ms` like the media position and ticks at 1 Hz only while a countdown is visible (rule 5). No polling, no
timer in the daemon while nothing runs (one deadline). The deadline lives while a timer runs, not only while `mod.timer` has a subscriber: a timer ends with every view closed. A stopwatch is BACKLOG.

## K74 — one corner radius, concentric; the expressive motion (2026-10-28, session 15; user)
**Radius.** The user (session 15): "There should be a dedicated setting for the radius — this radius should influence the
radius of the frame, the joins, and also buttons, toggles etc. … if radius is set to 20, the screen edges might have the 20,
the outer frame 20 too, the inner frame 20 − x where x is the number of pixels between the outer and the inner frame side
… they should match visually if a radius is the inner side of another one." And: a square look squares the frame too.
- Schema v4: `theme.shape.radius` (px, 0–48, default 18) replaces `theme.shape.radius_scale` (migration `v3_to_v4`:
  `round(18 × scale)`, at the root and per output). Tokens: `radius.lg = R`, `radius.md = round(2R/3)`,
  `radius.sm = round(R/3)` — the old steps at 18 px, so the default is pixel-identical (theme goldens unchanged but for
  motion). `corners = none` still collapses every step to 0 (the control is inert with that reason).
- `layout.frame.radius` went. The window cut into the sheet has **one** corner radius: `R − thickness` on a framed output
  (the inner curve of a band `thickness` wide round an outer corner of `R`: concentric), `R` without a frame. The layout
  publishes it as `frame.radius`, the dock's and both sidebars' `radius` (PROTOCOL §3.1, fixture); the joined dock and
  columns take it for their free corners too, so every corner of the hole, concave or convex, is that one radius
  (Caelestia's border and panels share one rounding). Washi (R 9) and an 8 px band give 1 px: nearly square, as the
  look's own corners are small; a look or the user raises R for rounder holes.
- Not in this step (BACKLOG I269): the concentric rule for nested controls (`inner = outer − inset`: a button inside a card,
  the Settings nav), pixel and straight-line joins (I270).
- **Screen corners (session 16, user: "should follow the radius by default, but there should be a toggle for it").**
  Schema v5: `theme.shape.screen_corners_follow` (default on): the screen's outer corners are `radius.lg` — screen R,
  band round it, hole `R − thickness`: the whole chain concentric (0 under `corners = none`: a square look squares the
  screen too). Off, `theme.shape.screen_corners` (px, inert while following — `requires`) sizes them as before. The
  layout resolves it once and publishes the top-level `screen_radius` (PROTOCOL §3.1, fixture); `ScreenCorners` and the
  frame's and a docked bar's corner fillets all draw that number. Migration `v4_to_v5`: a file that set
  `screen_corners` (0 included) chose a size and gets `screen_corners_follow = false`; every other file follows.
**Motion.** The user: "in dynamic they should look and feel like they do in caelestia shell"; keep the springs as a
separate setting, adapt them where they conflict.
- `theme.motion.profile` gains `expressive`, the new default; looks that said `calm` say `expressive` (lively and none
  stay). Tokens `motion.kind` (`timed | spring | none`) and `motion.timed.{open,close,fast,effects}_ms` + `_curve`:
  Caelestia's M3 expressive values (caelestia-dots/shell `plugin/src/Caelestia/Config/tokens.hpp`, read 2026-10-28):
  open = expressive default spatial `[0.38, 1.21, 0.22, 1]` over 500 ms (overshoots ~1.4 %), close = emphasized
  (two segments) over 400 ms, effects `[0.34, 0.8, 0.34, 1]` over 200 ms; ×1/speed.
- Frontend: `core/Glide.qml` (one value on the curves, or the spring it had) moves the bar, the dock and edge modules;
  `MorphSprings` (Stage, launcher, notification centre, toasts) and the sidebar run the curves while timed. A docked
  bar's and a column's overshoot widens them inward (the body stays on its edge), as Caelestia's bar widens past its
  content.
- Grow out of the border: a docked hover bar keeps the frame's band on its edge while it is away; out, it is the band
  grown thick — the frame's fillets, arcs and rules follow its moving edge on any of the four edges (`IslandGeom.lifts`,
  FramePieces `lift*`), and a column joined to it follows it down to the band. The island keeps its own springs (its
  identity, K42).

## K75 — one sheet, honest switches: blur, popups, unbuilt mods, click-away, the seasons (2026-10-28, session 16; user)
The user's live check after session 15 (BACKLOG I276–I281).
- **Blur follows the material (I276).** The daemon overwrote the material-gated `blur` token with the raw switch and the
  frontend never read it: every bar, frame strip and sidebar asked for compositor blur whatever the material, as plain
  rectangles, so the blurred backdrop showed square past rounded corners (niri 26.04 implements
  `ext_background_effect_v1`). Now the token is the material's (`glass` and the switch on and the compositor able),
  `Theme.blur` gates every `BackgroundEffect.blurRegion`, and the regions take the corners as drawn (Quickshell 0.3.1's
  `Region` per-corner radii; `ColumnShape.sTL…sBR`, its canonical corners mirrored back to the screen). The fillets'
  wedges stay unblurred (a small gap in glass; noted, not a hard edge).
- **Popups are the sheet they grow out of (I277).** The Stage's, launcher's and notification centre's cards took the
  container colour and the hover peek and the dock's tooltip and menu the container colour without relief. They take the
  surface colour at the bar's opacity (the same token, `color.surface_alpha`), and the peek and the tooltip carry the
  relief. The container colour stays for tiles and controls inside a sheet.
- **A moving column or dock reads as at rest (I278).** Their rule openings are published on every frame they show, not
  only at rest; the dock's motion starts on its window's first presented frame (as the sidebar's and the Stage's).
- **A click elsewhere closes (I279).** No Close buttons on click popups. Layer surfaces see no click outside themselves
  and niri gives them no focus grab, so `ClickAway` maps one transparent top-layer window per output over the usable area
  while a card, the launcher, the notification centre or a tray menu is open; a press runs `ui.close`. Under the overlay
  popups, over apps, clear of the exclusive zones (a bar widget still takes its click).
- **A switch that cannot work is not shown (I281, amends B15).** A native mod whose daemon code this build does not link
  is dropped from the registry: no list entry, no page; its config entries stay. `media` stopped being a mod (core:
  `svc.media`, the island's face, the desktop card); its manifest went. `easter-eggs` waits for code (I286).
- **The seasons have colours (I281).** The tint swung only warm↔cool, ≤ 5 %, ≈ 0 in spring and autumn. Each solar
  term now leans toward its season's hue (anchors: 大寒 winter blue 215°, 清明 sakura 340°, 夏至 fresh green 120°, 霜降
  maple 18°, interpolated along the year through plum, rape-flower yellow, gold and crimson): hues 20 % toward it, then
  a 10 % blend toward it at the colour's own lightness (contrast stays; the wcag stage runs after). The theme document's
  `appearance.season` says today's term and lean; Settings shows it under the switch.
- **Squircles (I281, session 16, user: implement them).** `corners = squircle` draws every quarter corner as a squircle:
  one cubic between the circle's ends, its handles 0.88 of the way to the corner point (`core/corner.js`; the middle of
  the curve about where a superellipse of exponent ~3.5 has it). Same ends and tangents, so lines, fillets and ruled joins
  meet it as they met the arc. The path shapes (ColumnShape, MorphShape, Toasts) pass their SVG through
  `Corner.squircled` (quarter `A` → `C`; two quarter arcs of one radius with almost no straight piece between them are a
  pill's end and stay round); the frame's rule arcs and fillets, the screen corners and the pen's outlines follow; Block
  draws its shadow, rim and ring fill with `SquircleRect` (Loaders, nothing made in a round look). The theme scales the
  radius steps ×1.3 under squircle (`SQUIRCLE_SCALE`): a squircle with the circle's ends sits closer to the corner, so a
  longer one reads as round as the radius set — and K74's concentric chain (screen, band, hole) scales with it.
  Leftovers (Rectangle-drawn corners, the relief's box): I288.
- **Nested corners (I269, session 16).** `Theme.nested(outer, inset)` = `outer − inset` (≥ 0) is the radius of a corner
  that lies `inset` inside another: the Settings navigation's plates (inside the sheet's `radius.lg`, across the column's
  gap) and the sidebar's section plates (inside the column's corner — the look's radius floating, the hole's joined —
  across its padding; the sidebar window publishes it as `sectionR`). A joined column whose hole radius is no more than
  its padding gets square plates: the rule, not a bug; a rounder look raises R.
- **The dock on the top edge (I282, session 16).** `dock.edge` takes `top` (the schema's enum; the layout was edge-generic
  already): under the top bar it joins `bar:top` and grows out of it, the bottom's mirror (its joined frame unflipped, the
  tooltip and menu below, the hop downward). A dock joined to a bar that slides (hover, empty desktop) rides that bar's
  edge: it moves by the bar's published lift (`IslandGeom.liftOf`, K74) inside its own window — content and clip line,
  no resize per frame — so bar and dock never part while either moves, on the top and the bottom edge alike.
- **A layout per sidebar (I283, session 16).** `sidebar.<side>.mode`: `stack` (one column, every section stacked — the
  right's default) or `pages` (one section at a time under wrapping tabs — the left's). Either side takes either: in pages
  a core section (header, tiles, levels, notifications, calendar, media) is a page of its own, drawn as the one column
  draws it; in a stack a mod's panel is a section. A stack without a section that fills keeps its spare room below.
- **A style is more than a palette (session 16, user).** catppuccin, rose-pine and tokyo-night were styles that only
  named a palette, a stock look and a few values: they are palette choices now (their palettes were there already), and
  the styles list keeps what has a design of its own. Schema v6: `v5_to_v6` turns a file's `theme.style` of one of them
  into `none` (your own) and writes the style's look, palette and recipe where the file had none — nothing changes on
  screen. The deeper style rework (Windows, macOS and console looks; a lock screen per style) is
  `docs/tasks/W53-styles.md`.


## K76 — the package is split: cached deps (crane), a data copy, the data dir at run time, tests as a check (2026-10-29, session 17; user, I290–I293)
`nix/package.nix` was one `buildRustPackage` whose source held the workspace *and* every runtime file, with the data dir
baked into the binary (`env.KURASHI_DATA_DIR = $out/share/kurashi`) and the whole `cargo test` in its check phase: a QML
line or a Japanese string recompiled ~400 crates and ran the suite.
- **Deps cached (I292).** crane (`github:ipetkov/crane`, a flake input): `buildDepsOnly` builds the dependencies from
  a dummy of the Cargo manifests (crane launders them at eval time), so only Cargo.lock / Cargo.toml changes invalidate
  it. It also compiles the dev-dependencies, which the tests check reuses; its `cargo check` pass is skipped.
- **Rust from Rust sources only (I290).** `bin` (crane `buildPackage`) sees Cargo.toml/lock, `crates/`, `fixtures/` and
  what our crates embed with `include_str!`: `looks/`, `styles/`, `palettes/`, `i18n/{en,ja}/doctor.toml`. Edits to
  those four still rebuild our crates (not the deps); loading them at run time is I294. The whole workspace is built
  (no `-p`): a package subset changes feature unification and would miss the deps cache.
- **Data at run time (I291).** `data_dir()` (kurashid) and `i18n_root()` (mod-timer) read `$KURASHI_DATA_DIR`, else the
  source tree; the `option_env!` arm is gone. The package derivation copies the data into `$out/share/kurashi` and wraps
  the binaries (`makeBinaryWrapper`, `--set-default`, so the sandboxes' and the greeter's explicit value wins). The data
  is copied, not symlinked from a third derivation: frontend, mods' QML and the greeter import each other by relative
  paths, and one file reached through two store paths would be two QML types. The wrappers exec the real binaries, so
  process names stay `kurashid`/`kurashi`. The launcher already strips `KURASHI_*` from apps it starts.
- **Tests out of `nix build` (I293).** `passthru.cargoTests` (crane `cargoTest`, the old source set and pre-check
  hook) is `checks.<system>.tests`; `nix flake check` and `just check` run them. A binary cache stays the user's call.
- **Measured (machine A, 2026-10-29):** cold build 657 s (deps + dev-deps + our crates); a QML or i18n edit 4–6 s
  (`bin` untouched); a leaf `.rs` edit 305 s (deps reused; our 31 crates in release, plus bindgen/pam-sys). Fast Rust
  iteration stays `cargo` in `nix develop` (incremental); `nix build` is for the installed result.
- The devShell no longer takes `inputsFrom` the package (now a plain derivation); it lists the Rust build inputs from
  `passthru.rust{Native,}BuildInputs`.
- **Fix (same day):** the unwrapped binaries are `passthru.unwrapped`, never `bin` — `lib.getBin` (writeShellApplication's
  runtimeInputs) takes an attribute named `bin` for the bin output, so `nix run .` started the unwrapped daemon without
  its data (raw strings, no mods, the default look, no Settings). Flake check `apps-wrapped` guards it.

## K77 — schema v7: Solid/Translucent with blur, squircle curve, frame outline, sidebars keep space while out; blur and joins follow what is drawn (2026-10-29, session 17; user's niri review, I295–I303)
- **Material (I297).** `MaterialKind` is `solid | translucent`; `theme.material.blur` belongs to translucent (default
  now off: kanso, soft, ps2 and hallownest are translucent and must not start blurring). Migration `v6_to_v7`: glass →
  translucent with `blur = true` unless the file says otherwise; an inert `translucent` + `blur = true` becomes false.
  Looks glass, aqua and aero say translucent + blur (same pixels). "Glass" is free for a future liquid-glass / Aero
  material. A user look file saying glass still reads (appearance shim).
- **Squircle curve (I300).** `theme.shape.squircle` 0..1 (step 0.01, default 0.77) → token `shape.squircle_k`
  (0.5523 + v × 0.4277; 0.88 at the default). `Theme.squircle` carries the ratio itself (0 for round), so every path
  built with it redraws when the slider moves; corner.js, pen.js and framegeom draw with it.
- **Frame outline (I303).** `theme.frame_outline` auto|on|off → token `frame.outline` (auto: keycap and line on, flat and
  soft off — chrome data, not a renderer branch). It draws the frame's rule, a bar's inner edge and the joined shapes'
  ruled fillets in the chrome's ink, or a hairline where the chrome has none.
- **Sidebar space while out (I301).** `reserve = on` with `hover`/`empty_desktop`: `reserve` 0 at rest and
  `runtime.layout.sidebars.<side>.reserve_open` (absolute zone, CONTRACT-CHANGE 558). The frontend tracks which sidebars
  are out (SidebarGeom); the edge's zone holder keeps `max(zone, reserve_open)` meanwhile, the sidebar itself where
  nothing holds the edge.
- **Blur follows the drawn shape (I295, I296).** Regions are built from numbers, not `Region { item }`: Quickshell
  recomputed an item region only on a resize, so a slid dock kept its region where it had hidden (unblurred at rest), and
  morphing cards used their final box (blur ahead of the growing shape). BarMorph and the Stage expose the body as drawn;
  the dock, the sidebar, the dock's tooltip and menu and the task list's popups have regions.
- **Joins (I299, I302).** A joined dock's foot stays on the band while its reveal overshoots (the body stretches). The
  frame draws the part of a joined neighbour's fillet that lies on its rule's row at each opening (layer stacking on one
  layer follows map order, so the neighbour's own window may lie under the band); a docked bar carries the frame's rule
  over its body.
- **niri is the lead platform** for visual checks (`tools/bench/niri-sandbox.sh`, CLAUDE.md): sway has no
  ext-background-effect and stacks layers differently; these bugs were invisible there.

## K78 — elevation shadows: the shell draws them, one light for everything (2026-10-29, session 18; user, W57/I310)
- **The shell draws every elevation shadow** in its own windows: two layers (ambient all round + key along the light),
  the surfaces' true shapes (fillets, squircles, the frame's hole as one inset shadow in screen coordinates) and joined
  shapes as one silhouette. niri's `layer-rule { shadow {} }` was weighed and not taken: one rectangle with one radius
  per surface, one layer, static, niri-only (<https://github.com/YaLTeR/niri/blob/main/docs/wiki/Configuration:-Layer-Rules.md>).
- **The light is shell-wide:** `theme.light` stops depending on the material (amends K67's inertness of `follow` under
  flat and line for elevation and block shadows alike).
- **Following the pointer lamp / spotlight is an option** (off by default; amends K67's "shadows never move with the
  pointer" for that option only): eased, only while the pointer light repaints anyway (W58), off under reduced motion.
- The band and docked bars cast onto windows with the key layer only (short reach). Soft and keycap looks ship Static,
  flat and line Off. Separate strengths for block shadows and elevation; levels per surface role from decor packs.
- UX brief: `docs/ux/shadows.md` "Elevation". Idle stays 0 frames; the shadow margin stays outside input, blur region
  and exclusive zone.

## K79 — the pointer position: cursor sessions from niri main, the fallback stays (2026-10-29, session 18; user, W58/I311)
- Upstream niri implements ext-image-copy-capture-v1 for outputs and cursors (niri#4554, merged 2026-09-12, commit
  849c576; <https://github.com/niri-wm/niri/pull/4554>), on `main` only (no release after 26.04). smithay has the
  protocol (Smithay#1902). So **no niri patch**: the flake pins niri `main` (≥ 849c576) as an input, and the modules
  use it only while the pointer light is on (replaces the session-17 plan of a patch in `nix/patches/`).
- **The fallback stays first-class** (user): without the protocol (another niri, another compositor, the input not
  enabled) the light follows the pointer over the shell's own surfaces as before, and Settings says why.
- **Back to a release as soon as one has it** (user: the pin must not cost long compile times for good): check niri
  releases now and then (a HANDOVER "Risks" line and a BACKLOG row) and drop the pin for nixpkgs' niri once it ships.
- Client side: `wayland-protocols` (feature `staging`, already enabled) has the bindings; a refcounted `pointer.rs` in
  `kurashi-compositor` in the shape of `idle.rs`; cursor sessions report `enter/leave/position/hotspot` only (no frames);
  a resting pointer sends nothing. Each session shows in niri's event stream as a cast (filter our own pid).

Measured (session 18, nested sandboxes): niri 849c576 (main) — `svc.pointer` reports the pointer over windows and the bare
desktop (`winit` 300,400 → 700,650 → 1000,200, one patch per move, none at rest); niri 26.04 — `available: false,
reason: pointer.no_protocol` and the frontend keeps its sensors; sway (nixpkgs, wlroots 0.19) — both globals offered,
sessions not exercised (the headless seat has no pointer: `pointer.no_pointer`, the watcher waits for one); Hyprland,
KWin — not measured.

## K80 — styles that look like their inspiration: lock faces, dress-only, title bars, fonts, sounds (2026-10-29, session 18; user, W53)
- Brief: `docs/ux/styles.md` ("Decided" at its end). Lock faces follow the style (`lock.face`, default `follow`).
- Styles dress, they never move things: an OS-like layout is an optional companion profile (K45 stands).
- Stage cards may carry a title bar with the full button set behind a switch (`off | close only | full`); every
  button's action is configurable (close = close, maximize = full screen, minimize = the app's own bar menu where it
  fits, else hide). Shōjiki: no button that does nothing.
- Free font stand-ins installed by Home-Manager by default; the user's own originals win when present.
- Every style supports an original sound-cue set (off by default); styles with a direct reference ship their own files
  (original sounds, never the trademarked ones).
- **Amends K42:** under high contrast a style's bevel stays (in high-contrast colours) instead of being forced flat.
- macOS styles: `aqua` (Jaguar–Tiger) and a new `vibrancy` (Big Sur–Sonoma).
- (later the same session) **The design system is extended wherever it keeps a style from a 1:1 look**: per-style
  animation styles and motion curves, fonts, icon sets and sizes, textures, sounds, window and frame decorations, OS
  colours, material effects (blur, bloom, glow), buttons/sliders/menus — as decor-pack slots and tokens (rule 4).
  **Every style ships a Layout Preset** (opt-in); the Windows styles a **start button** opening the launcher in a
  start-menu skin. **Cursor personality** (a stylised cursor theme, a cursor trail/decoration on W58's effects sheet)
  per style, **off by default**.

## K81 — W53's decor keys are additive tokens; hosts own the parts; washi gains its paper (2026-11-01, session 18; lead, W53.0–W53.8)
- Every key the style families needed went into `[decor]` (`DECOR_KEYS`, DESIGN-SYSTEM §4) or a new `[slots]` entry;
  the `theme` document publishes them all (PROTOCOL §8, K81 note). They are additions only — each family's merge kept
  every older golden's existing values (CONTRACT-CHANGE rows 590–623, accepted).
- A slot only shows where a caller hosts it: TitleHost, WindowEdge, MenuStyle/MenuRowFace, ScrollHost (launcher list
  only, BACKLOG), TooltipStyle, TrayWell, StartHost, BarGround, DockGround, the button and toggle slots, Caret.
  A look without the slot is pixel-identical (kanso, checked by `test-styles.sh` against main's shots).
- `Elevation.qml` knocks the shape out of its shadows under translucent fills (row 608): a glass card no longer shows
  its own shadow through itself. Fluent, aero, glass and vibrancy shots changed with it; solid looks are unchanged.
- **washi gains K59's `paper` grain (0.35, tinted), ruled menus, paper slips, a brush focus mark and an ink-bleed
  motion.** washi is the default style (K53, the user's choice), so this changes the default look on every surface. Plan §9 asked only
  for ruled menu rows; the lead accepted the grain after review on niri (subtle, reads as paper). One key undoes it:
  `theme.texture.kind = "none"`. The user may overrule this.
- terminal sets `surface.join = false` (its cards stand apart, as a TUI's boxes do); `test-island-join` pins a square
  line look for its terminal cases.
- (later the same day, user) **A style or look applied over a loaded profile releases the keys of its kind that the
  profile holds** (`Op::Release`, engine-internal, in the same undoable change; the profile file is untouched, its
  other keys stay). Before, a profile saved with a `[theme]` (the user's `default-v1`) pinned the look, palette, chrome
  and font above every style, so switching styles changed only the ink. Test:
  `theme::tests::a_style_applied_over_a_profile_recreates_the_pack`.

## K82 — Depth reaches the whole sheet under one light; cards come out where they were opened (2026-11-01, session 18; user, lead)
Evidence: the user on their niri ("the elevation … applies almost nowhere … independent from the shell's light system";
the washi island card standing in the bar as a box; a floating sidebar not concentric with the frame; "spawn at the same
position … not sometimes in the middle"; Noctalia's panel position option). Measured live on the user's DP-2: the dock's
level-2 shadow differed in 1 % of its pixels; the band under the bar cast nothing at all (BACKLOG I337–I341).
- **The sheet casts too** (K78 decision 4, built now): the frame band and docked bars cast the key layer into the hole —
  `SheetShadow` (frontend/shaders/sheet_shadow.frag: the Gaussian-blurred rounded rect in Wallace's erf form, CC0,
  inverted inside the hole, ±½ LSB dither). Each strip and each docked bar grows by `Theme.sheetReach` on its inner side
  (outside input, blur region and zone, which stay explicit); `FG.shadowOwn` gives every hole pixel one owner (top and
  bottom windows to their depth plus the room, the sides the rest split down the middle) — no seam, no double darkness.
  Floating bars and desk cards cast at level 2 (their windows grow by the reach); a card grown out of a strip casts from
  the bar's edge down, never onto the bar.
- **One light.** Under `elevation.mode = follow` a lamp held on the output (the spotlight's pin, the wallpaper's lamp) is
  a point light for the shadows as for the relief: each surface's shadow falls away from it at the surface's own place,
  longer the lower it stands (`Light.heldLamp`, `Light.awayFrom`: tan 40° / tan elevation, 0.5…2). Static lights keep
  the daemon's `elevation.dir`. The pointer lamp follows the pointer screen-wide only where the compositor reports it
  (`svc.pointer`, niri main — I316); on niri 26.04 only over shell surfaces.
- **Per style.** `theme.material.elevation` is a look key (in `LOOK_KEYS` and `STYLE_KEYS`, so a style resets it): washi
  and kami follow the light, material is static (M3's levels), the rest keep auto (soft/keycap static, flat/line off).
  New decor keys: `elevation.blocks` (0–1, default 1: a block casts a small key shadow where the chrome has none of its
  own — flat, line, bevel — never under a see-through fill) and `elevation.icons` (0–1, default 0: a glyph's crisp
  print shadow; washi and kami 0.5). `STYLE_KEYS` now holds every look key (texture depth/shadows/cracks, the pen,
  scope) — before, a style left the user's pen and relief settings standing — plus `title_bar.buttons`, the one
  non-`theme.` key a pack may set (fluent ships with none).
- **washi's paper reaches the wallpaper** (`theme.texture.scope = shell_wallpaper` in the look): a style used to keep
  whatever scope was chosen before it.
- **Strip chromes hang cards from the bar.** On a strip (no block to join: line, flat, bevel) an open island card's head
  melts into the strip (its fill fades to nothing as it grows) and the card hangs from the bar's edge by its fillets;
  before, the head stayed a box with its own corners in the bar.
- **A floating sidebar on a framed output is concentric with the hole**: its radius is the hole's less its gap (K74,
  `Theme.nested`), so the gap is one width round the corner.
- **Cards come out where they were opened** (`bar.popups = module | centre`, default module; `bar.popups_other`: modules
  that open the other way — Noctalia's panel position, per module). Every bar module registers as an origin
  (`module:<id>`) and notes a press (a passive PointHandler, or Enter); an island view opened from a module hangs from it
  instead of growing out of the pill; under centre a panel comes out under the island. Keys and the CLI keep today's
  places.
- **niri blurs what is behind.** niri's layer surfaces blur in xray mode (the wallpaper alone) unless a rule says
  otherwise; the niri include kurashi already ships (`kurashi-binds.kdl`, Home-Manager or kurashid) now carries a
  `layer-rule` turning xray off for `^kurashi-` on the top and overlay layers (validated with `niri validate`, 26.04).
  Desk cards gained their blur region (they had none).

## K83 — The motion engine: timing × form × choreography × accents, per surface, bundled as motion packs (2026-11-02, session 19; user, lead)
Evidence: the user (session 19) asked to split motion into separately settable parts — curves, animation styles, profiles
per style — with a dedicated motion menu and custom curves and styles, keeping today's motion. Today the axes are fused:
`theme.motion.profile` picks kind + curves + springs together, and a look's `[decor] motion.*` (K80, W53.0a) overrides
form and curves out of the user's reach and without provenance. Prior art read for the brief (`docs/ux/motion-engine.md`
§2): Hyprland's named beziers + per-event style lines, Compiz's Animation plugin catalogue (Magic Lamp, Fold, Roll Up,
Burn), KWin's effect plugins and global speed, niri's springs/easings and custom window shaders
(https://github.com/YaLTeR/niri/wiki/Configuration:-Animations), SwiftUI's `duration + bounce` springs, Material 3
Expressive's spatial/effects spring split (https://m3.material.io/styles/motion/overview), cubic-bezier.com/easings.net.
- **Five axes.** *Timing* = a curve per role (open · close · fast · effects): cubic (segments) · spring(response, bounce)
  · steps(n) · linear; the kind is derived from the curve, never a separate control. *Form* = what progress does to the
  whole surface, per surface class and direction. *Choreography* = content timing (late · with · cascade), stagger,
  origin, retarget. *Accents* = squash, jelly, overshoot cap, shadow during motion. *Speed* stays.
- **Motion packs** (`motion/<id>.toml`, built-in and `$XDG_CONFIG_HOME/kurashi/motion/`) bundle all axes as a profile.
  `theme.motion.profile` becomes a pack id (today's four values stay valid ids — no rename, no schema bump); a style's
  recipe recommends one at its provenance layer (K53); per-axis user keys override (`theme.motion.timing.*`,
  `theme.motion.form[.<surface>].{open,close}`, `theme.motion.{content,stagger_ms,squash,jelly,shadow}`; `""`/`-1` =
  the profile's). Precedence: default < style's profile < user profile < user axis < a11y force.
- **Looks stop carrying motion.** fluent, aqua, material, snes, ps2 and kawaii's `[decor] motion.*` move into packs of
  the same names, referenced by their styles; the decor keys go (pack-side data, no user migration). Resolved tokens for
  every style stay identical — the legacy `motion.timed.*`, `motion.spring.*`, `motion.kind`, `motion.style` remain,
  derived from the new ones, until every surface reads the new tokens.
- **Two form families.** Shape forms keep the live vector shape (join, neck, shadow, carried material, blur follow every
  frame; retarget morphs). Sheet forms capture the card into one layer only while 0 < p < 1 and warp it (GridMesh vertex
  shaders, fragment passes); the hinge stays on the bar, the static shadow fades out and the warp shades itself, a
  translucent fill draws solid while warped and blur returns at rest; retarget finishes the form, then morphs.
- **Today's springs bit-exact:** calm and lively become the internal curve kind `spring_q` (K42's SpringAnimation-unit
  integrator), not re-fitted. User springs use the analytic `spring(response, bounce)` (mass 1, SwiftUI's mapping),
  which maps 1:1 onto niri's `damping-ratio`/`stiffness`.
- **Custom styles**: declarative recipes (tracks over progress, validated by the daemon, one generic evaluator) in user
  packs; code forms only through QML-tier mods with precompiled `.qsb`; no raw GLSL in config.
- **Ma and budget** as acceptance (brief §11): idle 0 frames/layers/timers; motion frame CPU p95 ≤ 8 ms; mesh GPU ≤ 4 ms;
  sheet-form PSS ≤ +12 MiB, back to baseline within 2 s.
- **The user's answers (session 19):** D1 reduce motion forces a `reduced` profile of short fades (≤ 150 ms, no movement,
  no flash) instead of cuts. D2 sheet forms keep the hinge joined to the bar. D3 the island takes **every** form and
  follows the default unless `theme.motion.form.island.follow` is off, then its own `form.island.*` (the form animates the
  pill → card opening; faces and peeks keep K42's springs). D4 kami → origami, terminal → phosphor (CRT), aqua and
  vibrancy → genie on the dock and toasts; washi unchanged; the other new packs ship as offers.
- **Not a mod** (user, session 19: "if possible make the advanced motion system a kurashi mod … if the result would be
  better with direct integration do it like this"): direct integration. Every surface, Settings, reduce motion and the
  daemon's tokens depend on the engine; as a mod it would be a core dependency that could be switched off, and mods may
  not change contracts or draw inside core surfaces. Mods can add forms later (I347).
- **W59.0 as built:** `theme.motion` is its own Settings page (`motion`); the island's switch is
  `theme.motion.form.island.follow`; value type `curve` (`MotionCurve` leaf, control `curve`) validated by
  `kurashi_motion::curve::parse` (errors `error.config.curve.*`); choice sources `motion.profiles` and `motion.forms`
  (W59.0 offers today's ids; W59.1 the packs and the forms meta); `reduced` cuts until W59.1 resolves it.
- **W59.1 as built (rows 640–646):** every look that carried `[decor] motion.*` (fifteen, washi included) is a pack of
  its name, bit-exact (the sweep golden: every style × expressive/calm/lively/none unchanged). Packs carry a `base` and
  their blocks layer over the style's pack, so picking calm on washi still bleeds, as before. Settings stays honest
  through a daemon inert pass: under `reduced` or a pack that does not move (win95) every other motion row reads inert,
  and a surface's form that cannot serve it reads inert.

## K84 — Sidebars alike, a pin, bar buttons as switches; the desk's two columns in Settings (session 20, user)

🟢 Both
sidebars offer every section (core and the mods' panels; `sidebar.left.sections` now names `sidebar.sections`,
`sidebar.tabs` stays as the same list for old configs): the only differences are the layout (`mode`) and each side's
defaults — the frontend was already side-agnostic. `sidebar.<side>.pinned` (default off): the daemon lays a pinned
sidebar out as "always shown" and leaves `visibility` as chosen, so unpinning returns to it (survives restarts, no
runtime state); a pin button sits in the column's outer top corner over a row of its own. `sidebar.from_bar` keeps its
key but is "Quick settings opens the right sidebar" and no longer hides the right sidebar's button (it read as "buttons
in the bar" and took one away); under it, a switch per side is the layout's own state (on = a zone of the bar's edge
lists `sidebar_<side>`, K71): on adds the module at that end, off removes it. The desk: `desktop.left`/`right` are no
longer advanced and pick from `desktop.cards` (core cards, then the mods' `desk:` cards); `desktop.side` is "Side for
other cards". Free placement stays I222. *Why:* the user found the left sidebar poorer than the right, the "Open from
the bar" switch misleading, wanted a pin and both desk columns from Settings.

## K85 — The launcher button's logo: the look's mark, the OS logo, or your own image (session 20, user)

🟢 `launcher.button_logo` (look · os · own; default look) in every look, `launcher.button_icon` the image for "own"
(a path on this machine, never in the repo). "os" draws the OS's logo (theme token `os.logo` from os-release, read once
by the daemon, rule 1), tinted as the look's `[decor] start.logo_tint` says: none (its own colours), ink, or console (a
conic sweep of four hard quarters, red · yellow · teal · blue — the PS2 look). The PS2 look gets its own start mark,
`start/Towers.qml`: four light towers rising on a floor line in those colours (after its boot screen), never Sony's logo,
letters or controller symbols. *Why:* the user wanted the retro PlayStation logo on the launcher button; it is a
trademark we cannot ship (BACKLOG I374), so the look ships an original mark and the user can show the OS logo in the
look's colours or any image of their own.

## K86 — Motion polish: every form everywhere, a form's pace, three tiers on the Motion page, a style's own animation (session 21, user)

🟢 The user's eight points after W59 (`docs/ux/motion-engine.md` §8, §12; card W64):
- **Every form but liquid serves every surface class** (`kurashi-motion/src/forms.rs`): the dock, the bar's reveal and
  the web dock host them (W64). liquid stays on the morphing surfaces (it needs the origin's live shape).
- **Pace:** the forms meta gains `pace` (a duration factor); `SurfaceForm`'s Driver and Settings' preview stretch the
  profile's curves by it (`curves.js` `stretch`). *Why:* drop and fold at a 240 ms curve cross their story in a few
  frames; a per-form factor keeps the profile's character and the speed setting honest (the preview says the stretched
  ms).
- **Three tiers:** Profiles = packs that name forms (offers grouped `full` / `timing` in `motion.profiles`); a new key
  `theme.motion.timing.preset` (offers `motion.timings`: the timing-only packs) swaps the profile's `[timing]` and base
  (spring family) under its forms, not under a still profile; the per-role curves are their own section "Advanced
  curves". Sections renamed `profiles`, `animation_style`, `timing`, `advanced_curves`. The speed row moved into the
  preview stage; the preview-only ½× · ¼× are gone.
- **A style's own animation:** the table in brief §12 (the user accepted the proposal); a `kanso` pack (expand).
- **Fixes:** a sheet close keeps its content on the pages until it lands (Stage, BarMorph); `MorphSprings.snap()` ends
  every axis's timed travel (a card jumped back to its origin's width once a form landed and another axis moved — the
  sysmon stutter); a sheet form draws nothing at p = 0 (the first-frame flash); BarMorph's non-morph reveal is the
  sheet form's alone, on the profile's paced curves (the launcher flash); drop gathers the module's shape into a bulge,
  falls from rest under gravity, squashes and ripples; genie's shadow and fillets follow the pour; maximize/restore of a
  captioned card moves on the profile's curve.

## K87 — Dynamic Media Color: the track's colours as a stage over the resolved theme (session 22, user)
**Decision.** `theme.colors.media.*`: a switch, a tone (`cover`, `keep`) and a change of colour (`fade`, `wheel_closest`,
`wheel_furthest`, `direct`; `blend_ms`). While on and a track has colours, `kurashi_theme::media_tint` rewrites the resolved
tokens: the cover's colours become the roles, and every other colour token follows the role it was nearest to in the user's
theme, lists included. `kurashid` holds `svc.media` only while the switch is on. `ColorBlend.qml` draws the way between two
sets of tokens through `Theme.liveColors`, only when the token `media.tint` changes; the daemon owns the colours.
**Why a stage over the tokens, not a palette.** The wallpaper's route (K34) makes muted Material surfaces; the user chose the
Now Playing card's saturated look on their live shell. Nearest-role keeps rule 4: a custom look's `decor.bar.fill` or inverted
tooltip comes along with no name in the code (the prototype's first miss was YoRHa's bar, a list read through `Theme.decor`).
It never touches the config, so off is exact and undo and profiles need no special case.
**Why the blend in the frontend.** It is drawing, not state (rule 1), and apps cannot blend anyway: they take the landing
colours once.
**Evidence.** Prototype, branch `feat/s22-media-theme-proto`; brief `docs/ux/dynamic-media-color.md`.

## K88 — Wallpaper Color Grade: a baked 3D LUT from the picture's and the theme's palettes (session 22, user)
**Decision.** `theme.colors.wallpaper_grade.*`: a switch, a mode (`auto`, `match`, `balance`, `gradient`, `palette`), strength and
lightness. `kurashi_theme::wallpaper_grade` reads the picture's six main colours (median cut in Oklab), pairs them with six
theme roles by chroma, and builds a 33-point 3D table; `auto` takes a gradient map under a mean chroma of 0.035. The K59 picture
filter applies it before the relief, at the output's size, cached by everything that changes the bytes. `update_bake` sees every
published theme, so palette, style and Dynamic Media Color changes all grade the wallpaper, through the backend's fade.
**Why a bake.** Measured on the prototype's live shader: +93 MiB PSS on one nested output, against the frontend's 150 MiB budget;
a bake costs nothing between changes. Why picture-aware: a palette-only LUT gives one result for every picture and flattens it;
pairing keeps the picture's structure (Chang et al. 2015). Palette-only stays as a choice, `palette`.
**Trade-off.** The wheel blend does not reach the wallpaper: I401 keeps a live shader as an idea.
**Evidence.** Brief `docs/ux/wallpaper-color-grade.md`. The prototype was never committed and its worktree is gone (session 23).

## K89 — A copy that is not live is drawn again when its window maps (session 23, I298)
**Decision.** Every `ShaderEffectSource` drawn once and left alone is a `StillCopy` (`frontend/components/StillCopy.qml`), which
redraws when its window maps; `TileSheet` fills its tiles again on a map. New still copies use it.
**Why.** A window's scene graph starts anew on each map, and a copy that is not live is not drawn again by itself, so it comes back
empty: the dock lost its material from the next reveal on. A window that never unmaps does not show it, which is why it looked
driver-specific for a while (I298) when the checks only changed `Sheet`.
**Trade-off.** One redraw per reveal, and the tiles run live for 250 ms: only while the window is mapped and animating anyway (rule 5).
**Evidence.** Reproduced on the user's session (GTX 1060, kami and washi; floating, connected and auto dock) and in the sandbox:
`frontend/test-dock.sh` reveals a papered dock three times and fails on the first reveal without the fix.

## K90 — A module's options live in its right-click menu, named by the schema; the launcher places itself (session 23, I407, I408)
**Decision.** (1) A bar key says which module offers it: `#[kurashi(module = "<id>")]`, in `schema.settings` as the row's
optional `modules` (additive). A module's right click opens `module:<id>` in the Stage's `tray` panel, through
`tray.menu.open` as it stands, so the daemon has no new state and the one-panel rule holds; `TrayMenu` draws a tree built
from the schema and the config. (2) `launcher.place` = opened (default), centre, island, fixed. A key and a click both send a bare
`launcher.toggle`; the click notes its place in the frontend first (`IslandGeom.noteOpener`), view geometry as K82's press
note is, so the action's shape stays. (3) `modules.workspaces.*`, `modules.windows.*`: the first options of their own.
**Why.** User, session 23: a menu "similar to" a tray item's that "should also expose configuration options for that specific
module", on every module on a bar or frame; a start menu "centered in middle" when opened by key, adjustable to the click
point, the island or a fixed place. Prototyped in QML against a hand table first, then the table became the attribute.
**Trade-off.** A launcher opened by key no longer grows out of the island by default on looks that did (W34): that morph is now
`launcher.place = island`. Amended (user, session 23): the island's right click opens its menu, which lists and takes back the pin; the pin moved to the middle click (`island.main.input.middle`), and `island.pin {face}` pins a named face.
**Evidence.** `frontend/test-module-menu.sh`; reviewed on nested niri on kami and aqua, on top, bottom and left bars.

## K91 — The shell's forms on niri's windows, as generated custom shaders (session 23, I410)
**Decision.** `theme.motion.windows` gains `forms`: kurashid writes the window's form into `kurashi.kdl` as `custom-shader` blocks on `window-open` and
`window-close`. `window` is a thirteenth surface class (`motion.form.window.*`, `theme.motion.form.window.*`, a pack's `[form.window]`), so it resolves
as the others do. Every form has a GLSL ES 1.00 port in `crates/kurashi-theme/src/niri_forms/`, with the theme and the form's parameters as constants. Mesh
forms are run backwards per pixel, since niri has a fragment stage only. Opt-in. `docs/ux/niri-motion.md`.
**Why.** User, session 23: "the animations should represent the same style selected by the shell". The repos they pointed at
([nirimation](https://github.com/Xansidev/nirimation), [niri-animation-collection](https://github.com/jgarza9788/niri-animation-collection),
[liixini/shaders](https://github.com/liixini/shaders); all MIT) proved the hook carries such effects; they are fixed pastes, so nothing is copied: the forms are the shell's.
**Trade-off.** niri states custom shaders have no compatibility guarantee, and a refused one only logs a warning the daemon cannot see. So it is opt-in, the help says it,
and the suite compiles every form in niri. A window hangs from its own top edge (I412). A user's recipe had no shader until K95.
**Evidence.** `frontend/test-niri-motion.sh`; `niri_forms` tests through glslang; contact sheets of every form at four progress values on nested niri on the GTX 1060 (NVIDIA's compiler).

## K92 — Hover previews are last-seen stills, cropped by reading the layout from the picture (session 23, I284, I285)
**Decision.** `svc.previews`, refcounted: while a module with previews on subscribes, kurashid takes a `wlr-screencopy` still of an output once it settled after a change, and when the pointer reaches the bar. The workspace keeps it; each window it shows wholly keeps its crop. The Stage's peek shows them (`window:<id>`, `workspace:<id>`). `docs/ux/hover-previews.md`.
**Why.** User, session 23: a last-seen capture is fine. niri's `screenshot-window` always overwrites the clipboard (measured), and 26.04 has no window capture protocol. A per-window PipeWire cast was the live alternative, not tried: heavier, and it would light screen-share indicators.
**Trade-off.** niri does not say where a tiled window stands: `tile_pos_in_workspace_view` is `None` for them (`src/layout/tile.rs`, set only in `floating.rs`). So `locate` infers scroll and gap from the still's edges, and gives no crop rather than a doubtful one. It can be fooled only by edges that repeat the whole pattern exactly, and a window behind a floating one shows what covered it. When niri tells the position, the inference can go.
**Evidence.** `frontend/test-previews.sh`: known colours in each crop's corners and middle on nested niri, the clipboard untouched, nothing left when off. `kurashi_compositor::locate` unit tests.

## K93 — The font mix is one generated font, not per-label spans (session 23, I176)
**Decision.** `theme.typography.mix.*` makes kurashid build one font holding several fonts' letters, with a `calt` feature that moves on a font per letter and starts over per word (`kurashi_theme::font_mix`, on `write-fonts`, `skrifa`, `kurbo`). Tokens `font.mix.{file,family,state,missing}`; `Theme.families` takes it through a `FontLoader`. `docs/ux/fonts.md`.
**Why.** User, session 23: mix any fonts, pick how many, presets that imitate handwriting, a future plugin for one's own handwriting. A prototype drew both routes side by side: rich-text spans and the generated font look the same (`docs/media/fonts/comparison.png`), but spans cost about ten times the layout per label, have no elide, and would touch the 180 files that set a family. The font needs none of it.
**Trade-off.** Kerning, ligatures and mark positioning of the sources are not carried, and a variable font gives its default instance. A word starts at phase 0, so repeats across words are possible; the gain is that a label never re-mixes. New dependencies, all fontations' and pure Rust; `harfrust` for tests only. Python and fontTools were the quick route and were not added to a Rust daemon's closure.
**Evidence.** `font_mix` tests through `harfrust`; `frontend/test-font-mix.sh`; shots on nested niri on kami.

## K94 — Your own font, drawn in the shell: a native mod that makes fonts for Font Mix (session 23, I415)
**Decision.** Mod `handwriting`: a Stage panel asks for letters one at a time in a box with the letter's shadow and lines for capitals, small letters, the baseline and tails; Cancel, Retry, Save and next; beside it the whole set, drawn letters as drawn and the rest as their shadow. Strokes are kept in `$XDG_DATA_HOME/kurashi/handwriting`, and each version with drawings becomes a plain font in the user's font folder, which Font Mix (K93) mixes. A letter nobody drew is not in the font, so the toolkit falls back for it. `docs/ux/handwriting.md`.
**Why.** User, session 23, in those words. Others either scan a printed sheet (Calligraphr, no imports wanted here) or ask for ink per letter in a frame with guides (Microsoft Font Maker, iFontMaker: the model). Calligraphr asks for three or four variants of a letter for a convincing hand, and Quentin Blake's font rotates four: so several versions, each a font, and Font Mix already rotates them.
**Trade-off.** The pen has one width per font: no pressure yet. Strokes are stroked by `kurbo` and marked as overlapping, not merged. The Stage's mod card may now be 1100 px wide, up from 720, for this board. `font.rs` repeats some table assembly from `kurashi_theme::font_mix` (I419).
**Evidence.** `mods/handwriting/test-handwriting.sh` draws with a real pointer on nested niri; the crate's tests read the fonts through `skrifa` and `harfrust`.

## K95 — A user's recipes on niri's windows, generated from their tracks (session 24, I418)
**Decision.** A recipe that resolves as `motion.form.window.*` gets a `custom-shader` written from its `motion.recipe.<id>` token: `niri_recipe.rs` generates one GLSL function per
prop over p and each track's curve as a polyline; `niri_forms/recipe.glsl` is the frame's math of `recipe.js`, inverted per pixel by the adjugate of its projective matrix. A base is its form's
file, renamed `ks_base`, run at the transformed coordinate.
**Why.** User, session 23: the forms on windows should be the shell's. A recipe is declarative, so no port by hand is needed and a test need not refuse one. The same frame math keeps it the same motion.
**Trade-off.** No origin in a shader (the top edge's middle); blur is a 16-sample disc per base call; the clip keeps the shadow only while that clip is at rest; a large turn or translate is cut at niri's 500 px.
**Evidence.** `niri_forms` tests compile every prop and every kind of curve on every base through glslang; `frontend/test-niri-motion.sh` compiles the brief's recipes in niri and reads pixels of a slow wipe and shrink; a contact sheet on nested niri.
## K96 — The radius you set is the radius you see; a surface can take its own (session 24, I426)
**Decision.** Amends K74. `frame.radius` is the frame's radius, no longer it less the thickness; the screen's outer corner is it plus the band (`frame.screen_radius`, per output), so they stay concentric the other way round. `rLg + 4` and `rLg / 2` go: `radius.frame`, `radius.join`, `radius.window`, `radius.widget`, `radius.dock` are `radius.lg` unless `theme.shape.radius_<surface>` gives one its own (−1: Auto).
**Why.** User, session 24: "THEY SHOULD MATCH". Under washi (radius 9, band 10) K74 gave the frame's corner 0, the windows 9, widgets 13, a card's fillet 4.5. Caelestia's `border.rounding` is the hole's own radius.
**Trade-off.** A framed screen's outer corner grows with the band, past what a panel's physical corner may be. Screen corners keep their own setting for that.
**Evidence.** `frontend/test-corners.sh`; `docs/ux/corners.md`.

## K97 — The sheet casts as the rest of the shell does; Inward as Caelestia's (session 24, I427)
**Decision.** Amends K78 decision 4. `theme.material.sheet_shadow` (auto, follow, static, inward, off; tokens `elevation.sheet`, `elevation.sheet_dir`) rules the frame, bars, sidebars and dock. The band keeps a key layer and adds a faint one all round; a joined dock casts, cut along the edge it stands on. Inward: one even layer with no direction.
**Why.** User, session 24, with Caelestia's screenshot beside ours. Caelestia's sheet shadow has offset 0 (`modules/drawers/ContentWindow.qml`), so it falls inward evenly: I read the user's "inwards" as that, not an inset drawn on the sheet itself. To confirm with the user.
**Trade-off.** The strips' room grows from 25 to 29 px at strength 1; the shadow darkens a window's edge a little more than K78's short reach.
**Evidence.** `frontend/test-sheet-shadow.sh`; `docs/ux/shadows.md`.

## K98 — What opens at a bar in dynamic stands on it, and merges near a corner (session 24, I428)
**Decision.** In `draw = dynamic`, a Stage card under a widget and a launcher at its button merge with a neighbour along their side when there is no room for a fillet: flush, no fillet to the bar there, a concave fillet from the foot into the neighbour. MorphShape gets `edgeL` and `edgeR`; `JoinedCard` wraps ColumnShape for the launcher, its material with it. Amends session 15's "a card keeps clear of the bands" for dynamic alone.
**Why.** User, session 24, with Caelestia's popout: "it should connect to its neighbour bar/frame fluently". Caelestia unions blobs in one window (`modules/drawers/Panels.qml`, K71's "not taken"); separate windows with paths give the same picture at 0 frames idle.
**Trade-off.** Under a translucent material the fill overlaps a band by the outline's width. The launcher's slide lets its fillets move with it for the entrance.
**Evidence.** `frontend/test-popover-joins.sh`; `docs/ux/layout.md`.

## K99 — Terminals: shader, faint tile, or colours, and Settings says which (session 24, I420)
**Decision.** `theme.texture.terminals` switches the material in terminals. Ghostty keeps its shader; Kitty and WezTerm take a tile baked at 45 % of the relief; Rio, Alacritty, Foot and Ratty colours. `svc.theme_export` reports `targets[].material` (closes CONTRACT-CHANGE row 401's request). New targets `wezterm`, `rio`, `ratty`. Ratty's `ratty.toml` is written whole while it is absent or the shell's, as it has no include: the one exception to K49's "never edits an app's config", and only for a file that is not the user's.
**Why.** User, session 24, I420. A picture cannot keep off text, so strength is what keeps it legible.
**Evidence.** Each tried through Nix on nested niri (`docs/ux/terminal-texture.md`). Rio 0.5.28's `background-image` draws over the text, so it is not used. Foot 1.28 rejects `[colors]`, so the theme's sections changed.

## K100 — Browsers: profiles from their ini, a Link button, Zen by its layers (session 24, I422)
**Decision.** Zen and Firefox's profiles come from `profiles.ini`, listed per machine in `svc.theme_export`. `theme.export.link` writes the import and a marked block of prefs into one profile on the user's click, and takes back exactly that: a narrow, explicit exception to K49's "never edits an app's config". Zen's background and tile go on `.zen-browser-generic-background`'s pseudo-elements. `theme.browser_material`, `theme.browser_translucent`, `theme.browser_translucent_pages`.
**Why.** User, session 24. Zen sets its background variable inline on those elements, so `:root` can never win: read in its source, seen in the sandbox.
**Not taken: live colours by an extension.** Tested in Zen Twilight: an unsigned `browser.theme.update` extension runs with `xpinstall.signatures.required = false`, and its colours do not reach Zen's sidebar or toolbar. So a restart it is, and Settings says so.
**Evidence.** `docs/ux/browsers.md`; `frontend/test-browsers.sh`.

## K103 — A handwritten font's outlines are simple polygons (session 24)
**Decision.** `kurashi-mod-handwriting` unites what was drawn into non-overlapping polygons (`i_overlay`, integer grid, non-zero) before it writes `glyf`, rather than writing the stroker's self-crossing outline. Letters are polygons at 0.5 font units, not curves. Fonts on disk with older outlines are made again at start (`Font.outlines`).
**Why.** User, session 24: a font they drew crash-looped the shell, and "that shouldn't happen even with very bad handwriting". Seen: a `3` whose pen doubled back segfaulted Qt in `PathSimplifier::fillIndices` while making its distance field, in the font and in every mix with it. A renderer's bug on valid-enough input, so the input has to be one no renderer can trip on. The rule is enforced by a test on every outline.
**Left.** Any other installed font with such outlines can still crash Qt, and the frontend restarts into it: I440.
## K101 — The light across monitors (session 24)
**Decision.** `theme.light.outputs`: The one with the pointer (default, as it was), or All monitors. With All there is still one lamp, where the pointer stands in the layout's logical coordinates: every other output takes it in its own (`Light.xOn`, `Light.yOn`). A lamp off an output lights it from that side and turns its shadows that way; the spotlight's pool leans to the edge nearest it and stays on the output. Under `elevation_pointer` the sheet's shadow follows the lamp too. Only Pointer and Spotlight use it; Settings shows it inert otherwise.
**Why.** User, session 24: "the dynamic shadowing by the light is not just per monitor … i'd like it to effect both". One lamp, not a copy per output, so two monitors side by side read as one desk.
**Cost.** All repaints every output's reliefs and shadows as the pointer moves, so it is opt-in and its help says so.

## K102 — Handwriting as a feature: a place, options, ways in (session 24)
**Decision.** The mod gets settings (`panel_place`, `letters`, `default_pen`, `spacing`, `guides`, `shadow`, `next_letter`) and is 1.0. A mod's panel may name a place on the screen by the setting `panel_place`, read by the Stage (from config, before the panel is made, so the card knows at once whether it morphs). Any mod with a panel gets Open in Settings and a launcher row; handwriting gets a widget and a line on Settings › Fonts.
**Why.** User, session 24: "I can activate it but couldn't create a font", then "build a real feature out of it … a button to open the font creation … it should be able to spawn also centered (or on other positions just as the launcher menu)". Named places, not the launcher's sliders: manifest settings have no `requires`, and a slider that does nothing under another place would break rule 2.
**Left.** Pen pressure, kerning from sample phrases, shared table assembly (I419).

## K104 — The shell's monospaced font, and the apps that take it (session 24)
**Decision.** `theme.typography.mono`, a chain like `family` (first installed wins; default `monospace`; kami: Monaspace Radon), resolves to `font.family_mono` (CONTRACT-CHANGE rows 221, 343). `theme.export_mono`, off by default, gives it to the terminals that follow (Ghostty through its theme file, so it comes first and a user's own font stays as the fallback; Kitty, WezTerm, Alacritty by family alone, keeping their size; Foot at its own `[main]` size, since its one line holds both) and to the desktop's monospaced font (gsettings `monospace-font-name`, qt5ct/qt6ct and kdeglobals `fixed`, at the shell's body size). Rio reads only colours from a theme file and Ratty's config has none of ours: Settings says so. The font mix never goes to an app.
**Why.** User, session 24: "add the fonts for terminals with opt-in setting … general system/terminal fonts etc should follow the shells if it's opted in", and the mix for GTK/Qt apps as an idea only (I442). A terminal needs one fixed width: a proportional hand or a mix would break its columns, so the shell names a monospaced font of its own.

## K105 — One switch for the shell's fonts in every app that can take them (session 24)
**Decision.** `theme.export_fonts` (Fonts in apps; replaces K104's `export_mono` the same night) sends the shell's font to GTK, Qt and KDE (`font-name`, `general`, `font`), Vesktop and Obsidian (their CSS variables) and the interface of Zen and Firefox (`font-family` on the chrome), with the pages' fall-back fonts (`font.name.*` in a linked profile); and the monospaced font as K104. Off, those lines are empty and every app keeps its own, GTK's font included (it was written always before). `theme.export_fonts_pages` (Websites too) also sets `browser.display.use_document_fonts = 0`, opt-in on its own, because icon fonts on sites then show as words or boxes. Spotify (spicetify's `user.css`) and Zed (its settings) keep theirs: their font lives in a file of the user's own, which the shell never writes (K49); Settings says so.
**Why.** User, session 24: "font should get inherited in general with the setting, also to vesktop, spotify etc etc", and "what about fonts on websites? … I think they use their own".

## K106 — Palettes carry their authors' terminal colours, and sit in categories (session 26, I451, I452)
**Decision.** A palette file may name `category` (`kurashi` | `common` | `inspired`; `custom` for the user's), `family` and `variant`, and per scheme a `[dark.terminal]` / `[light.terminal]` table: background, foreground, cursor, selection and the 16 ANSI colours, as the palette's authors publish them. The common palettes (Gruvbox ×3, Gruvbox Material, Catppuccin Macchiato/Frappé, Rosé Pine Moon, Tokyo Night Storm/Moon, Nord, Dracula/Alucard, Everforest, Kanagawa Wave/Dragon, Solarized, One, Monokai, Ayu Dark/Mirage, the five Nightfox) are generated by `tools/palettes/from_kitty.py` from `kovidgoyal/kitty-themes` (each file names its upstream and licence); Catppuccin Mocha, Rosé Pine and Tokyo Night keep their hand roles and gain the tables. Nord and Monokai publish no light scheme: one is written from their own colours (K53), without a terminal table. Settings groups palettes by `category` through the offers' `group` (PackCards, as styles and looks).
**Why.** User, session 26: "they should use the real palettes like the real official gruvbox, rose-pine, tokyo-night, catppuccin palettes … so that it keeps everything readable"; categories Kurashi, Common, Inspired, Custom. Terminal colours derived from roles (green = tertiary) are what made a "Gruvbox" terminal not Gruvbox.
**Left.** Apps following the real palettes (I454) uses the tables; Custom palettes and the editor (I453).

## K107 — Wallpaper extraction modes, and the palette spread over the controls (session 26, I455)
**Decision.** `theme.colors.extraction`: Tone-matched (default, Material's tonal spot from one seed: as before), Vibrant (Material's vibrant variant), Prominent (the picture's own colours: its most populous dark/light as ground and text, its strongest distinct hues as accents, each moved in lightness only, and only as far as contrast needs) and Mixed (the picture's prominent colours spread over the shell: the most prominent as accent, the next as secondary, tertiary and lines, cards leaning toward a second colour). Clusters keep their most populous member's colour (a mean greys a vivid red). `theme.colors.controls` (Automatic | One accent | Spread): Spread binds sliders to the secondary, switches and quick tiles to the tertiary, selections to the secondary, buttons to the accent, through their component tokens (rule 4; the controls read `slider.fill`, `toggle.track.on`, `button.primary.bg`, `quick.tile.on.*` now); Automatic spreads under Mixed. A colour that has to move for contrast moves the shorter way, lighter or darker (`extract::lift`).
**Why.** User, session 26: "if you have a picture with Blue, Yellow and Red as prominent colors I'd like them to be actually visible in the same tone and hue"; then for Mixed "one background color, but the picture's other prominent colors are clearly visible accents, as button colors, secondary colors, slider, widgets colors". Prototyped as swatch sheets over the user's wallpapers (`examples/extract_modes.rs`), then live.
**Left.** Controls coloured by the wallpaper under them (the user's "C").

## K108 — Chrome fill: neutral or the strong colour (session 26, I456, I459)
**Decision.** `theme.colors.chrome_fill` (Neutral | Strong colour). Strong is a pipeline stage before wcag (`stages::strong_chrome`): the grounds take the accent's hue at its own chroma; the text prefers the palette's light (its own white), the ground deepening for it as far as 6:1 when that is a small move (≤ 0.2 OKLab L), else the palette's dark (a soft sage keeps its lightness), else plain white or black; containers step away from the text only as far as 5.5:1; lines keep the palette's outline colour; the accent becomes the palette colour whose hue stands furthest from the ground; every colour moves the text's way to its contrast. The apps that follow take it too (their files are written from the theme's tokens).
**Why.** User, session 26: "the strong contrast color as the frame color instead of the blackish or whitish tone", then corrections seen live: a sage turned olive (chroma forced up, always darkened), text flipped to black (containers too light), and the texture capped to nothing (text at exactly 4.5:1 left no room for shading) — hence 6:1 / 5.5:1.

## K109 — The chrome's gradient is one continuous sheet (session 26, I460)
**Decision.** `theme.colors.gradient.*` (`on`, colours: tones | colours, pattern: linear | radial | watercolour | the wallpaper under it, auto angle, angle, range of tones, softness, pool size, across all screens), over either fill. The daemon publishes `chrome.wash.*` tokens (stops chosen so the text keeps 5.5:1 on each; darkest first with the auto angle, which runs from the picture's light to its dark, `stages::light_axis`). The frontend draws it as Relief draws the material: `Wash.qml` + `wash.frag`, registered in output coordinates (Light.originOf), so every ground — bar strip, frame pieces and fillets, sidebars, the joined dock, Blocks on a ground, the Stage's morph and card, the launcher's card, Settings' boxes and window — shows its part of one sheet; across outputs from their places in the layout. The wallpaper pattern samples the output's own picture (as the backend crops it, loaded small: softness is the blur) and moves each colour's lightness in linear light only as far as the text needs. No FBO, no timer: idle draws nothing (rule 5).
**Not taken.** A per-window recolour pass keyed on the ground colour: an output-sized layer per window (8–33 MiB per output against the ≤ +6 MiB budget), and the relief and translucency make ground pixels not flat.
**Why.** User, session 26: "shift the color tint from one prominent value to another across the whole screen or multiple screen", watercolour bleeds, "replicates the on-screen color … where pink is, is pink", and "draw one background color sheet that then will be used by all surfaces".
**Left.** Moving colour (I461), pictures as a pattern (I462); the floating bar pill and a translucent floating dock are not washed yet.

## K110 — App icons and the launcher logo in the theme's colours (session 26)
**Decision.** `theme.colors.app_icons` (Original | Text colour | Palette tones | Palette colours) for the dock, the bar's window list and the tray, and `launcher.logo_tint` (As the look draws it | Original | Text colour | Palette colours | Palette tones) for the OS logo or the user's image. One shader (`IconTint.qml`, `icon_tint.frag`) as the Image's `layer.effect`, only while a tint is on: tones map the icon's own lightness onto the palette's accent, secondary, tertiary and text colour (dark to light), so its drawing stays; colours are the PS2 look's sectors made from the palette.
**Why.** User, session 26: "options for tinting the OS logo of the launcher and the other app icons … plain white/dark, or matched to the color palette … the nixos logo already has a playstation recoloring and it would be nice to have that for the most prominent/used colors".
**Session 27, after seeing it on niri and on the live session.** Text colour made an opaque icon a block and hid the launcher's logo (a masked fill that drew nothing); Palette colours made every app icon the same four sectors. Now one shader does every tint, the logo's included: ink is solid on a flat glyph and lighter or denser over a picture's own range of lightness; tones stretch to that range; Palette colours on an app icon gives each part the stop its hue falls on, shaded by its lightness, and stays four quarters on a logo (the PS2 look's console colours go through the same path). The launcher's rows and grid and a notification's app icon take the tint too (user, session 27).

## K111 — Settings draws as the shell does (session 26)
**Decision.** In Settings (`Theme.hosted`) a RoundBox takes the look's pen for its outline (PenOutline) and the wash on a ground's fill; the window's ground and the header strip are washed. A page's header stays on top once scrolled away, showing the page and the section in view, as an outlined strip on the ground.
**Why.** User, session 26: the menu "doesn't get the proper outlines the shell and widgets have", "ignores" the gradient, and rows "scroll into nothing".

## K112 — One allocation per bar row (session 26, B48)
**Decision.** `frontend/components/bar/barfit.js`: fixed modules take their width, elastic ones (window list, the island's media title, lyrics) share the rest and elide; the centre keeps the middle, then moves the least; then text → icon → a per-zone "…" overflow whose card holds the hidden modules (keyboard reachable). Modules nearest the centre give way first; launcher, workspaces, sidebar buttons, quick settings and clock last; the island never. Brief: `docs/ux/bar-fit.md` (W66).
**Why.** User, session 26: crowded zones overlapped ("Zelda Ocarina of Time …" under the battery and sysmon).

## K113 — A bar module opens on hover; every peek joins the bar (session 27, I457, I458)
**Decision.** `bar.hover` (Preview | Card | Menu, default Preview) says what resting on a bar module opens, and `bar.hover_preview`, `bar.hover_card`, `bar.hover_menu` name the modules that take their own; each module's menu sets its own (On hover). The frontend decides (`core/Peeks.qml`, `modules/ModuleHost.qml`): intent 220 ms, a grace of 380 ms after the pointer has left the module and what it opened, then `ui.close`; a click-opened card is never touched, a press makes a hover's card the user's. No daemon state: the daemon already holds what is open. On a top or bottom bar every peek grows out of the bar with the cards' fillet (`Theme.rJoin`), also in a look with a tooltip part; the balloon stays for side bars and with springs off. Brief: `docs/ux/bar-hover.md`.
**Why.** User, sessions 26 and 27: previews "should also smoothly connect … like the extended widgets do", "an option for the other bar modules to open their extended surface, or options (right click) already on hover … just like caelestia", then live: "one shared option for the whole bar by default but with optional overwrite setting per module", "the island should also get the hover animation", the merge radius "should all be the same". Three lists rather than a map: the schema's generators have lists of modules (`bar.popups_other`) and no map type; a map would have needed a new control in Settings.

## K114 — Three paint forms: splat, brush, snake (session 27, I467)
**Decision.** `splat` (drops of ink land one after another and spread; the card shows where ink landed a moment before), `brush` (strokes laid forth and back, slightly diagonal, away from the bar, with bristle streaks and a head that runs dry) and `snake` (the card as a grid of cells drawn row by row, forth and back, by a snake with a head and a body) are sheet forms as `dissolve` is: one fragment pass over the captured card, a function of p that is the card itself at 1, in the surface's own frame (they start at the bar's edge and at the module the card came from). Each has its niri window shader (K91) and a glyph in Settings. Pace 1.6 (splat) and 1.9 (brush, snake): they tell a small story. Params: `drops`, `strokes`, `slope`, `cell`, `length`, and `ink` (accent, secondary, tertiary, text).
**Why.** User, session 27: "a splat animation like ink drops get splatted onto the surface, painting and revealing the new surface … (similar to how the splatting in splatoon looks)", "a brush stroke brushing forth and back slightly diagonally and slowly painting/revealing the surface", "a snake-like spawn animation, that draws windows like in the snake game". No flag: none of them flashes (the ink is one colour over a few px of travel per frame) or turns the surface.

## K116 — Glow, a sixth chrome (session 27, I471a)
**Decision.** `theme.chrome = glow`: every block gets a 1.5 px outline in the accent and a glow of the accent straight out of it (the soft shadow with no offset, `chrome.soft_color` the accent, alpha 0.75 on a dark ground and 0.5 on a light one); blocks stand as groups and the frame takes its outline, as under Lines; icons take the hairline cut. A token recipe only: no renderer learned a new style (rule 4), so bars, cards, buttons, the frame and desktop widgets all glow through what they already bind to. The surfaces' elevation becomes static, as under Soft, and is the same glow.
**Why.** User, session 27: "Glow: introduces glowing edges and chrome that applies glow". The other three chrome options asked for with it (water paint, sticker, ripped sheet) change a surface's outline, which input masks, blur regions, joins and the pen assume is a rounded box: they are not token recipes and are prototyped first (I471 b to d).

## K117 — Every change of colour fades (session 27, I472 step 1)
**Decision.** `theme.motion.blend_colors` (on by default; off with reduced motion and the profile None): when the theme's colour tokens change for any reason — a palette, light or dark, a look, the wallpaper's colours — the frontend fades from the colours on screen to the new ones over 320 ms in Oklab, through the blend K87 built for Dynamic Media Color (`core/ColorBlend.qml`, `Theme.liveColors`). The daemon still sends the new tokens at once and owns them; the frontend only draws the way there. One timer for the whole shell, running only during a fade. A change of nothing but numbers cuts.
**Why.** User, session 27: "no surface or color should need to pop in, stutter or flash into existence if it can transition smoothly, blend in, animate". The rest of that request (a bar travelling to another edge, modules growing in) is designed in `docs/ux/transitions.md` and not built.

## K118 — Posted desktop cards: a pin or tape (session 27, I471c)
**Decision.** `desktop.post` (Flat | Pinned | Taped, default Flat): a desktop card is held by a pin through its top middle (the accent, with a highlight and its shadow on the card) or by two strips of tape across its top corners, and hangs up to 1.8° crooked, each card its own way (from its id, so it does not change between starts). Straight and unmarked while the desk is edited. A setting of the desktop, not a chrome: it is about how a card is held, any chrome can be under it; static drawing, nothing repaints at rest.
**Why.** User, session 27: "Sticker/Posted like chrome that pin or gluetape surfaces together or to the desktop for desktop widgets, more like pin needle vibe". Desktop widgets first: they are the surfaces that are "posted". Cards and bars pinned to each other is in `docs/ux/chrome-edges.md`.

## K119 — The user's own palettes (session 27, I453, W68; PR #29)
**Decision.** A custom palette is a file in the bundled palettes' TOML format in `$XDG_CONFIG_HOME/kurashi/palettes/<slug>.toml`, loaded beside the bundled ones (a bundled name wins; a file that does not parse is listed with its reason) and watched. Settings lists them in a fourth category with New, Edit, Duplicate and Delete; the editor has a row per role (yours or derived), a Dark | Light switch, a colour picker (saturation × lightness, hue, hex, quick swatches) and a sample card. While the editor is open the shell wears the draft; nothing is written until Save, the theme export never writes a draft, and the draft ends with its editor (also when Settings is killed). Where the contrast stage moves a picked colour the row says "shown as", with the stage and the ground. Actions `palette.*`; Home-Manager `programs.kurashi.palettes`.
**Answered (user, 2026-11-10):** the category is "Your own"; saving a taken name under a free one is fine. **Still open (CONTRACT-CHANGE rows 696 to 701).** The category's name ("Your own", the styles' key, or "Custom" as the user said); a taken name is saved under a free one rather than refused; the draft's lifetime rides on the `theme.previews` subscription until it has a document of its own; PROTOCOL.md does not list the actions yet; the greeter's cache wears a draft.
**Why.** User, sessions 26 and 27: "options to let the user create their own color palette and save them … a section for Custom palettes that the user saved, with an editor and color picker". Files rather than a config key, so a palette can be shared, versioned and written by Nix.

## K121 — The control centre is a container of controls; each control is also a module (session 27, I469, W70)
**Decision.** Every control of the control centre is one type (`frontend/components/quick/*Control.qml`: state, reason, forced-by, request, refusal, labels) that both a tile and a bar module read. Eleven core modules (`wifi`, `bluetooth`, `audio`, `mic`, `power`, `brightness`, `focus`, `caffeine`, `nightlight`, `darkmode`, `airplane`) can be placed in any bar zone or edge group; a click switches the control or, for Wi-Fi, Bluetooth, power and brightness, opens the control's page as a card under the module. The centre's tiles are the list `quick.tiles`, edited in place (add, remove, re-sort by drag or Alt+arrows; one apply on Done). `quick.style = card | phone`: the centre is a card as every other surface by default, the phone an option.
**Open, for the user.** The default (card) against the ten looks whose decor asks for the phone; what a click does per module; whether a control pinned to the bar leaves the centre; `audio` beside `volume`; the sidebar's tiles. CONTRACT-CHANGE rows 710 (the opened page in `runtime.ui`), 711 (a `quick.tiles` offers source, mods' tiles), 712 (the dead decor key `quick.frame`).
**Why.** User, session 27: "each of its sub-modules and options should be its own module … restyle, the phone look stays as an option … custom module shortcuts can be pinned to the control centre and re-sorted". One type per control keeps the tile and the module from drifting apart (hard rule 2: the same state and the same reason in both places).
## K120 — The web dock's page in a style: phone, notebook, plain (session 27, I468, W69; PR #37)
**Decision.** `mods.webdock.page_style` (Phone, the default | Notebook | Plain). Notebook is half of an opened spiral notebook: the coil on the dock's side, drawn once as static paths, a cover's edge and sheets under the page; it opens with the cover sliding in and the page turning over the coil (the `book` sheet form with its spine on the binding). The phone's large size morphs it into a landscape tablet instead of swapping. Plain has no device and comes out of the dock through the shell's surface forms. The page well is never re-made: a style or size change keeps the site loaded. Reduced motion fades every style. The daemon publishes `page_style` only when it is not the default, so the frozen fixture holds.
**Open, for the user.** Nine design choices listed in the PR (the binding's side at a right edge, a kraft tone for the cover, the opening in one act or two, the tablet's controls, plain's form, a transition between styles, the shell's own cards, fillets for plain). Its CONTRACT-CHANGE rows collide by number with #29's: renumber at merge.
**Why.** User, session 27: "different style options for the web dock (like a half of an opened notebook, with the proper animation), still the phone style (when extended morphs into a tablet shape sideways), simple one that just morphs out of the surface showing the webpage without phone decoration".
**Answered (user, 2026-11-10; K121).** Never the phone by default; the phone is an advanced setting of the control centre. Controls are independent modules, pinned in the centre and on the bar at once. `audio` and `volume` merge. Esc on a module-opened page closes the card. The rest is BACKLOG I475.

## K123 — Terminals and their tools wear a published palette as its authors made it (session 27, I454)
**Decision.** `theme.colors.real_palettes` (off by default). On, the terminal targets and zellij, fzf, nvim and helix render with one picked palette: the shell's when it carries a terminal table for the scheme, else the closest published one (`kurashi_theme::apps_palette::pick`; Oklab on five roles, sticky within 20 %, same scheme only, a table whose ground is of the other scheme is not offered). The terminal templates name `{{term.*}}`; without a pick those are the roles the templates took before, so nothing changes with the switch off. The pick is made on the colours the apps see (`theme::for_apps`: no media tint, no palette draft). High contrast and colour-blind aids switch it off. The terminals' material is off under a picked palette. Each target's entry in `svc.theme_export` gains an optional `palette: {name, label, why}` (additive; Settings prints it).
**Why.** User, sessions 26 and 27: "they should use the real palettes like the real official gruvbox, rose-pine, tokyo-night, catppuccin palettes … so that it keeps everything readable"; "a toggle"; the lead's defaults (off; closest when a scheme has no table; material off; accessibility wins) confirmed by the user 2026-11-10, who wants the other apps added later (I480).
## K122 — Glow is light: a ring, a lit outline, a lit frame (session 27, B79; amends K116)
**Decision.** Under a chrome whose soft shadow is light (`chrome.soft_glow`, set by the Glow chrome) nothing casts a drop shadow. `SoftShadow` draws a ring instead (`shaders/glow_ring.frag`, one static pass on the box's signed distance: a hot core on the outline and a fall of light outside and a little way in, also under a see-through fill); a joined shape (the island with its card, a card with a neck) glows along its whole contour in `MorphShape` (four strokes, wider and fainter); the frame's edge glows over the desktop through `SheetShadow`'s pass (even all round, in the light's colour, whatever the elevation is set to). The outline is the tube: the accent heated towards white on a dark ground, the accent on paper. A bar's group keeps its light within the room it has (`glowRoom`). The bar's rule is no longer cut under floating groups, for any chrome (I305 withdrawn).
**Why.** User, session 27, on the first Glow (K116: an accent outline and a soft accent shadow): "it doesn't glow at all … just seems to draw an unfinished outline"; then, live, in four rounds: half the strength, the frame lit "as an outline" with a bloom that falls onto the desktop, and no interrupted line. The amounts in the code are the ones the user approved on their own screen. Lesson: a chrome is judged live, on the user's layout (frame on, a 26 px bar), not from a default sandbox.

## K124 — Painted and Ripped paper: the edge as an axis of its own (session 27, I471b/d, I477)
**Decision.** Two chromes, `painted` and `ripped`, and `theme.edge` (auto | clean | painted | ripped; Automatic follows the chrome) resolved by the theme into `edge.style`, with `edge.depth`, `edge.uneven` and `paint.blend`. Renderers read the token only. Painted replaces boxes by strokes of a brush that overshoot (never clipped straight: a stroke fits the room it has), in the accent thinned into the surface at the surface's own opacity, running into a second colour; the shell's material lies on the paint. Ripped tears faces through a layer effect that only bites inward, with the paper's core on the fill alone. The frame and the docked bars take either edge through one pass in output coordinates. No drop shadows or elevation under paint; the Ripped chrome has a short soft shadow. The frame outline is off under both by default and, when on, follows the paint's or the tear's edge.
**Why.** User, session 27, with pictures and two mock-ups; built in about twenty live rounds on their session ("I'm very happy how it turned out now. You can fully implement that as is right now"). Lessons: judge live on the user's layout from the first round; a random seed must not follow a size that animates (stutter); check dark (a default of 0 where "far away" was meant whitened every sheet, invisible on white paper).
**Round two (W71, I475; amends K121).** A click on any control's module opens its card (`quick.click.<id>` = card | switch per module); Esc closes a card a module opened; `volume` is the one sound module (`audio` maps to it); the levels and the session row are tiles; the phone is an advanced setting; the recorder is always on the bar with a card of its own; the sidebar's toggles follow `quick.tiles`.

## K125 — A change of colour is a cross-fade of each window, not colours stepped one by one (session 27; amends K117, K87)
**Decision.** When the theme's colours change and a fade is due (`motion.blend_colors`, or Dynamic Media Color's `fade`), the theme holds the new tokens back for two frames (`Theme.fadeGate`), every window takes a picture of itself (`components/ColorFade.qml`), the tokens come in once, and each window is drawn through a layer that mixes the picture with the window as it now is (`shaders/color_mix.frag`) until only the window is left. Settings does the same in its own window. Dynamic Media Color's wheel blends still step colours in JS (they turn hues, which a mix cannot).
**Why.** Measured on the user's session: one step of the old fade (every colour token re-evaluated through `Theme.liveColors`) took 63 to 110 ms, so a 320 ms fade had three steps ("it looks very stuttery"). Two earlier cross-fades failed live: a picture drawn over the window doubled every translucent part (shadows nearly black) and let new shadows flash in; an item at opacity 0 is left out of the scene, so its picture was never taken (the bar cut to the new colours). A mix through a layer has neither. Lesson: a suite that samples colours on the way says nothing about smoothness; measure the step on a real session.

## K126 — What moves is moved, not rebuilt: the sidebar's slide, the pen's rules, the form's time on large surfaces (session 27)
**Decision.** (1) A sliding column is one translation of an item that holds everything it draws; its geometry (shape, content, input and blur regions, what its neighbours are told) is its place at rest for as long as its window is there. (2) A rule drawn by the pen that follows a neighbour's moving edge waits until it stands still (`PenOutline.settleMs`). (3) Where the slide opens the column, its content is made between frames before the slide starts; under a motion form it is made at once, because the form takes a picture of the column as it starts. (4) A motion form runs longer on a large surface (`SurfaceForm.extent`: up to 1.5 times from 400 to 1200 px of its longer side).
**Why.** Measured on the user's session with the renderer's timing per window (two outputs, 144 and 240 Hz): the window drew at the display's rate, but the slide's value changed 8 times in an opening, about every 45 ms, because every tick went through all of the column's geometry; and each window with a pen rule repainted it on a Canvas (12 ms) on every frame of the opening. After (1) and (2): 47 to 52 changes, 6 to 7 ms apart. The user: "maybe the animation is not running at enough fps?" — it was not. Lessons: count how often the animated value changes, not only how often the window draws; and measure under the user's own motion settings (their sidebar opens with a form, not the slide: the first fix helped only the slide, and making content off the frame broke the form's picture).

## K127 — The line round a surface follows the frame's outline where the chrome draws none (session 28)
**Decision.** One predicate, `Theme.surfaceLineW` / `surfaceLineColor` / `surfaceHair`: a surface that stands by itself (card, peek, toast, desktop widget, floating dock or sidebar, launcher) draws the chrome's outline where the chrome has one, and under a chrome without one a hairline only while `theme.frame_outline` is on. What is joined to the frame or a bar (`ColumnShape`: dock, sidebar, joined card, edge modules) has the frame's outline or none. Menus, tooltips and the polkit dialog keep their hairline.
**Why.** The user, with screenshots (flat chrome, frame outline Automatic and Off): "widgets/cards/dock/sidebars all still get that outline, that should be fixed to be following the set property correctly". The 1 px `Theme.outline` fallback was written into each surface (`Theme.outlineW > 0 ? Theme.outlineW : 1`, a dozen places), so no setting reached it. Evidence: `frontend/test-outline.sh` (Automatic and Off are the same picture under flat; On differs).

## K128 — One face per control, for the shell and Settings; the user may pick it (session 28)
**Decision.** Sliders and switches are drawn by a part (`decor/slider/*`, `decor/toggle/*`) in both the shell's controls and Settings' (which drew its own before). The part is the user's pick (`theme.slider`, `theme.toggle`; tokens `control.slider`, `control.toggle`), else the look's `[slots]`, else the refined plain face (Line, Switch); keycap chrome and material-on-controls keep the built-in drawing. New faces: Line, Capsule, Wave, Blocks, Ink; Switch, Capsule, Lamp, Stamp, Flip. washi takes the Ink slider, kami Ink and Stamp. `Theme.slot()` maps the pick to a part name: data, not a branch on a look (rule 4).
**Why.** The user: "build more stylized sliders and toggles for the themes and unify them across the whole UI (so settings etc follow the same)", with Material's expressive slider as the one they like and the plain 4 px rail as "boring". References: material-web `md.comp.slider` / `md.comp.switch` (https://github.com/material-components/material-web), Android 13's media wave, iOS's capsule.

## K129 — The connection is an axis of its own: kind and corner (session 28, I270)
**Decision.** `theme.join` (auto, float) says whether a card joins its bar, apart from the look's `[decor] surface.join`; a floating card opens under its module, a gap off the bar. (A `fused` choice was dropped before the merge: under the one look that keeps cards apart it drew the same card.) `theme.join_corner` (round, chamfer, steps, bulge, square) shapes every joined fillet through one post-processor: `corner.js` `squircled(path, sq, join)` tells a fillet from a corner by the subpath's direction (a corner turns the way the path runs, a fillet the other way), so no shape passes a flag and mirrored shapes need none.
**Why.** The user: "extended cards or the island … are bound by the chrome mostly. Those should be a separate setting". The topologies themselves (strip, head-and-neck, hanging from a rule) stay the chrome's: the head-and-neck shape under flat chrome drew a detached card and was left out rather than shipped broken (BACKLOG I483).

## K130 — A card opened on purpose follows the focused output (session 28)
**Decision.** `bar.popups_follow` (default on). The one Stage stays latched to its output while open, except: when the compositor's focused output changes (the daemon's `svc.workspaces`) the Stage is held (`Stage.hold`), folds, is handed the other screen and opens there; the module it came from stays latched. Not for hover-opened cards, tray menus, or sidebars. View logic only: the frontend decides nothing but which screen shows the daemon's open panel.
**Why.** The user: "If a widget is open on one monitor and the mouse focuses the other, the widgets/cards follow (not true for sidebars)". Evidence: `frontend/test-follow.sh`.

## K131 — Colour in motion has one clock and is off at rest (session 28)
**Decision.** `core/ColorFlow.qml` is the only clock for colours that move: the gradient takes its phase as a shader uniform (`wash.frag`), the frame's line and glow take `ColorFlow.tint()` through `Theme.frameOutlineColor` / `frameGlowColor` / `softColor`. It runs only while `theme.colors.flow.on` and its moment (`when`: always, something open, music playing); stopped, the phase stays. A pen-drawn line is painted once in its still ink and tinted by a layer.
**Why.** The user: "Color animations for gradients, glow, frame outlines … build a proper system around it". Rule 5: K117's first colour fade stepped every colour in JS and stuttered (K125), so nothing here recolours the shell per frame beyond three colours and one uniform, and nothing runs at rest.

## K132 — Text effects are a part put inside a Text, not a new Text (session 28, I473)
**Decision.** `components/TextFx.qml` lives inside a `Text`: for a spawn it hides the glyphs through a `Binding` on the colour (which hands the colour's binding back) and draws a copy with the final layout as StyledText (unwritten letters present and transparent), or through `text_fx.frag` (brushed, ink), or as a row of letters (rise); effects are a blurred copy behind (glow, CRT, candle), per-letter colours (rainbow) or a band of light (shimmer). Scope by `title`.
**Why.** The shell has hundreds of `Text` items with their own bindings; a replacement type would mean rewriting each. A child changes nothing of its host. I473 lists the user's ideas; stroke-order writing and sparkle are not built.

## K133 — A bar that changes its edge is carried by a traveller that draws its body (session 28, I472/I478)
**Decision.** `core/Travel.qml` sees an output's layout lose a bar on one edge and gain one on another in the same change; `surfaces/Traveller.qml` (one click-through overlay, made for the move) draws the bar's fill sliding along the screen's rim (follow), in two halves (part) or in falling slices (drip), while the new bar waits at opacity 0 and then comes up. `theme.motion.layout_move`; off with motion off.
**Why.** I478: the user accepted a traveller and one default style. The brief asked for a captured still of the bar; the body alone was built because it needs no capture before the old surface goes (the layout document is not gated) and freezes no live content. Amends `docs/ux/transitions.md` (2).

## K134 — The corner shape is the sheet's, and cards have a draw mode as every other surface (session 28, I489; amends K129)
**Decision.** (1) `theme.join_corner` shapes every corner of the sheet that is drawn as a path, not only the fillets: `corner.js` `squircled(path, sq, join)` restyles each quarter turn (a pill's end stays round), the frame's inner corner is that function over its quarter (`FramePieces.Quarter`; the screen's black outer corner is not shaped), and the frame's rule takes the same shape as points (`framegeom.js` `arc(…, join)`). (2) `theme.join` is the cards' draw mode in the layout's own words: `auto` (the look's `surface.join` and the chrome's form: a strip's fillets, or a neck from the module's block under keycap and soft), `float`, `dynamic` (one shape with the bar, fillets), `connected` (one shape, straight: `Theme.cardNeck` 0). Dynamic and Connected switch the Stage's `joined` off under every chrome. Both rows sit in Appearance › Shape after the corner and radius rows.
**Why.** The user, live, minutes after #51: the corner shapes "look stupid alone … they should also be used to draw the frame corners and shapes/corners of the widget cards on the other side", and "we still didn't address the connection form … it shouldn't be baked into the chrome, but at least expose the options that are already there". K129 had shipped a fillet-only shape and a two-way switch and named the rest a backlog row; the user had asked for exactly the rest. Lesson: when a request names existing behaviour to be made a choice, the first cut is the choice over what exists (here: the draw modes' vocabulary), not a new axis beside it.

## K135 — Motion gets the frame budget: the colour clock steps and rests, a sheet form warms up before it travels (session 29; amends K131, K83)
**Decision.** (1) `ColorFlow`'s clock is a stepped Timer, not an animation: 15 steps a second at the slow speeds, 30 at speed 1, the display's rate from speed 2, and it rests while any `SurfaceForm` is in motion (`ColorFlow.rest`, with a watch that clears a rest never given back). (2) A sheet form has a warm start (`SurfaceForm.warm`, `FormHost.run`): asked to open or close, the surface's FormHost makes the form and takes its first picture while the progress still stands at its rest (unseen when opening: drawn at an opacity just above the one the scene graph skips; the card itself when closing), and the travel starts on the second frame swapped with the form in it, or after 300 ms. `busy` counts the wait, so the surface keeps its content and its other motion holds. Wired: sidebar, the Stage's card, launcher, dock. (3) What a surface joins is told it is there only once the form has brought it there (`SurfaceForm.covers`: past 90 % of an opening, not at all while closing) and at the fillets' rest size, so a bar cuts its rule once, not on every frame of a neighbour's form, and never before anything stands there. (4) The month grid is made with its view (B37's off-frame making is withdrawn).
**Why.** The user: "spawn animations of surfaces feel and look stuttery … there is barely load", "the frame outline disappears before the surface is already spawning there", "the calendar builds each day card step by step". Measured (B99): with music playing the shell stood at 125 % of a core because the colour flow redrew eight windows at the display's rate. On nested niri a sidebar's opening began with frames of 92, 29 and 34 ms and ran eight more at 33 ms while the bar redrew its rule under the growing fillets; with the warm start every moving frame is 16 ms but the one where the rule is cut. Qt parks a lone QML Timer on a single shot (it does not run the animation driver), so stepping costs no wakeups between steps. Cost: an opening starts two frames later (the picture it would have taken on its first moving frame), a close about 75 ms later on a sidebar; B100 to B102 name what is left.

## K136 — One line round the screen: its colour, where it meets a rule, and corner shapes as insets of one contour (session 29; amends K127, K134)
**Decision.** (1) `Theme.surfaceLineColor` is the frame's line (its glow, its colour flow) wherever the frame draws one; the chrome's own ink only where it does not. (2) A fillet's outline meets its neighbour's rule tangentially, so its last pixels lie in the rule's own row; the neighbour leaves its rule out only up to that tail (`ColumnShape.ruleReach`: sqrt(2 (f + w) w) px for a round corner, the first run of a stair, the whole fillet of a square corner). (3) A shape that writes its contour at several insets (outline, ring, fill) puts the contour's own radius into each arc (the arc's rotation, which a circle's arc does not use), and `corner.js` draws a stepped corner on a lattice anchored at the bare corner with that radius's step count, a cut and an outward quarter as the contour's own moved in. (4) A sheet of its own takes the corner shape too (`RoundBox.sheet`: the floating card, a sidebar's section, the notification centre; toasts through their path), its wash and material cut by a mask of that shape, its blur region the round corner that lies within the shape (`Theme.blurCorner`). Blocks inside a card keep their rounding until the user decides (I492).
**Why.** The user, with ten screenshots: "cards don't follow outline color", curves "disconnected … like there is a pixel missing", stepped corners that "disconnect the outline, depending on the monitor". Read on pixels (nested niri, 16×): a fillet's line thinned to nothing over 7 px before the rule began, because a window that ends on the bar's edge cannot draw in the bar's row; two stairs of radii 31 and 30 took 6 and 6 steps of different sizes, of 26 and 25 took 5 and 5 but of 22.6 and 21.6 took 5 and 4. An outward quarter's line was 0 to 0.4 px wide (its inset was drawn round another centre), a cut's 0.7.

## K137 — Bridge: the neck is a choice of the cards' draw mode, under any chrome (session 29; amends K129, K134)
**Decision.** `theme.join = bridge`: a card of its own, held to its module by a short neck, the keycap and the soft chrome's own connection. Where the bar's groups float as blocks the neck hangs from the module's block (as Automatic there); on a strip it hangs from the strip's edge, the card `max(8, gap)` px off it, and the island's pill stays the bar's (the card is headless). Peeks, the launcher and toasts keep the chrome's form (I491).
**Why.** The user, twice: the bridges "shouldn't be baked into the chrome but exposed in an external setting, in this case the Cards join their bar one". K129 had left the neck out because under flat chrome it drew a detached card: the neck hung from where a block's foot would be, 4 px inside the strip.

## K138 — A page that played stays awake; the place opened last shows the page (session 29, card W73, I488)
**Decision.** The daemon owns a grace of 10 minutes after a pin's last sound (`AUDIBLE_GRACE`): the pin is kept loaded past the cap, holds the host, and its page stays Active (`awake` in `mod.webdock`). A pin may say `background` ("Keep running in the background"): never frozen while loaded, never unloaded by the dock's rules. `mods.webdock.card_size` (phone, tablet, wide) sizes the bar card's page. Each place stamps itself when it opens (edge, sidebar, bar card; a panel's first rest says `fresh`), the place stamped last shows the pin's one page, the others say "shown elsewhere" with a key that brings it here. All of it is the mod's own document and actions (CONTRACT-CHANGE 724 to 728).
**Why.** The user: "Web Engine stops process like spotify after a song … maybe it needs keep alive toggle", and their answers to I482 (3) and (4). Proven with a stand-in page (`mods/webdock/test/test-background.sh`): QtWebEngine recommends Frozen for a page hidden in a silence and the frozen player never starts its next track; past `max_loaded` the gap's silence dropped the player from `keep`. Chrome and Edge exempt audible and recently audible tabs from freezing in the same way. Not proven on Spotify itself (B107).

## K139 — A closed sidebar is kept for a minute, unmapped; the user may turn it off (session 29, B102; amends the sidebar's "no window while closed")
**Decision.** `sidebar.keep_loaded` (default on). A sidebar that has closed keeps its window object and its content for 60 s with the window not visible: no surface, no frame, no input. Opening it within that minute makes nothing. A mod's panel is unloaded the moment the sidebar closes (the window's `live`; a panel may show another process's window and holds its mod's subscriptions), a tile's page is dropped and the column scrolls back to its top, so it opens as a fresh one. After the minute, with the setting off, and for a pinned column, everything is as before. `sidebar-window up` / `down` in the geometry log now mean mapped and unmapped.
**Why.** The user, asked whether a closed sidebar should stay loaded for speed against memory: "Yes please, but with toggle in settings to disable it". Measured on nested niri (B102): the window and its content take 241 ms to make and 28 ms to show again; the key-to-motion time fell from 462 to 246 ms. Ma is bent for one minute and said so: the built-in sections' documents stay watched while the column is kept (bounded; B114 names a pause), nothing draws and nothing polls in the frontend. GNOME Shell, KDE Plasma and the Quickshell shells keep such panels loaded for the whole session; a minute keeps the idle shell at its measured PSS.

## K140 — Outlines are strokes; blocks take the corner shape; a rule fades where a surface joins (session 29; amends K135, K136)
**Decision.** (1) A path-drawn surface's outline (MorphShape, ColumnShape) is a stroke along its centre line — the contour at half the line's inset, the lines the pen already drew — with flat caps and mitred joins; the ring stays a band. (2) `Theme.blockJoin`: blocks (tiles, keys, fields, day cells, desktop widgets), the notification card and washi's toast slip take `theme.join_corner`; a pill stays a pill; a shaped block's wash is cut by a mask of its shape. (3) `SurfaceForm.covers` is true from a sheet form's first moving frame (K135 had 90 %), and the bar fades the piece of its rule that goes out over 260 ms, and one that comes back in (`Bar` `fadeOut` / `fadeIn`; on a change of the segments only). A join's fillets come in over 50 to 90 % of a sheet form (K83 had the last 15 %).
**Why.** The user after #54, with crops: a card's corner outline is not "as smooth as on the frame edges", and "the outline stays until the full surface has been built … it looks like it's not belonging". The frame's rule is a stroke and was smooth; a band between two contours 1 px apart is antialiased twice and unevenly (SquircleRect, W56, found the same). After a comparison of every look (`~/.cache/kurashi-refs/s29/`) the user chose "make them all follow" for the blocks. Cost: the bar's window draws for 260 ms when a neighbour joins or leaves (an opacity, no path and no pen work).

## K141 — The web dock's hover reveal takes the page unless told not to; the bar card is the edge card's size (session 29, card W74; amends K138)
**Decision.** `mods.webdock.hover_takes_page` (default on): a hover reveal of the edge dock counts as opening it, so it takes a pin's page from a sidebar or a bar card that shows it; off, only a deliberate open does (a click or key on a pin, the dock's own key, "Show here") and a dock that came out on hover says "shown elsewhere". `mods.webdock.card_size` gains `dock`, its default: the edge card's phone box (`width` × twice `width`); phone, tablet and wide stay, and a key in the bar card steps through them (`webdock.card_size`, one undo step, inert with its reason when a layer above the user's sets it).
**Why.** The user, asked: "A as default, B as setting", and "I prefer the previous webdock card default size that it had in the edge, so make this the default, other a setting/button to switch". B117: over an open bar card the rule cannot be met on screen today (the click-away layer covers the edge).
**Amended the same day (B117; the user: the edge "should" reveal on hover while a bar card is open).** The click-away layer keeps the outer 2 px of an edge out of its input where a surface asks for it (`EdgeStrips.setClear`: a registry, no mod named in the shell); the web dock asks while a hover reveal takes the page. When the dock comes out while a card, the launcher or a tray menu is open, that closes, as at a click elsewhere: the dock lies under the click-away layer and could not be used beside it. With `hover_takes_page` off the dock does not ask, so an open card keeps the edge from revealing on hover: a brush of the edge neither moves the page nor closes the card.


## K142 — Scroll edges blend out instead of cutting (session 30, I494)
**Decision.** `theme.material.scroll_edges` (Blur, the default; Fade; Cut). A scrolling view is drawn through one layer while
it can scroll at all; a short zone along each edge (at most 28 px, 14 % of the view) blurs with a radius that grows to
6 px at the edge and fades to 6 % opacity there, eased in by how much is cut beyond that edge (`components/ScrollEdge.qml`,
`shaders/scroll_edge.frag`, one pass, taps written out for GLSL 1.20).
**Why.** The user (session 30, with a screenshot of the sidebar's month cut at the column's edge and Instagram's comment
sheet on iOS 26 as the reference): "a smooth blur easing out effect … the closer they are to the edge". iOS 26's scroll edge
effect and GNOME's undershoot shade are the references; a layer that is on whether or not something is cut keeps the
text's rendering from switching as the view reaches an end.

## K143 — Cards have a maximum size, are kept a minute, and float one gap off what they stand next to (session 30)
**Decision.** `bar.card_max_height` (50 %) and `bar.card_max_width` (33 %, never below 400 px) of the card's output; beyond
that the view scrolls (`Stage.viewFlick`). Not limited: a card made full screen, a view with its own chrome, a panel that
maps another process's surface (the web dock's page). `bar.card_keep_loaded` (on): the view stays made a minute after the
card closed (as K139 for sidebars); any settings change drops a kept view. A floating card (`theme.join = float`) keeps
`Theme.gap` to the bar's edge, the frame's inner edge or the screen's edge (`FG.holeSide`).
**Why.** The user's points 1, 7 and 10 of session 30 and their answer (½ height, ⅓ width). Measured before: 17 px to the bar,
5 px to the frame.

## K144 — An opening sheet form hands over by a blend (session 30, I503)
**Decision.** FormHost copies the sheet form's picture over the last fifth of an opening; at the landing that copy stays
over the surface and fades out in at most 220 ms (`landing`, `landP`), the surface drawn at rest under it (SheetRest and
the form's solid fill end at the landing). Closings and motion off have none.
**Why.** The user: the opening's face "pops towards the actual background … this shouldn't be a stiff pop but rather
ease/blend over". B111 removed one cause (the launcher); the blend covers every remaining difference between a form's
picture and the surface at rest, whatever its cause, at the cost of one extra pass for a few frames.

## K145 — Named groups, one model for bars and sidebars; core keys can be records (session 30, I502)
**Decision.** `[[layout.groups]]` rows `{id, name, members, accordion}` (members comma-separated ids), the schema's
records type now open to core keys (`KurashiLeaf::record`, `ModuleGroups`). A bar zone or a sidebar lists a group as
`group:<id>`; the daemon offers every group to both lists, expands a zone's group into its members tagged `group` in
`runtime.layout` (and lists `groups: {id: {name, accordion}}` per output; both absent while unused, so the existing
fixtures stand), and the shell draws a tagged run as one block (a folding one shows its first member until the pointer
or the keyboard is in it). In a sidebar the shell expands a group itself: one tab whose page stacks the members, or the
members under the group's name in one column. A `bar.grouping` choice was built and dropped the same day: today's
automatic blocks already frame each zone's stretch as one (the user: "like it works today"), so it would add nothing.
**Why.** The user's points 12 and 4e, their answer "named groups", Noctalia v5's capsule groups as the model
(https://docs.noctalia.dev/noctalia/v5.4.0/bar/). Comma-separated members keep the records editor usable at once; the
drag and drop of the brief (docs/ux/groups.md) is the next step.

## K146 — Settings docks in a sidebar section as a third host (session 31, card W77, I501)
**Decision.** A sidebar section `settings` shows the full Settings: the section reports its well's rect at rest with
`settings.dock {output, x, y, width, height, radius?}` (`{}` when it goes); the daemon keeps it in the new document
`runtime.settings.dock` and starts Settings for it (`KURASHI_SETTINGS_DOCK=1`) when none runs, tracking the process it
started so a rest while it starts never starts a second. Settings adds a host `dock` beside window and sheet: a layer
surface on the Top layer (as the sidebar, mapped after it), zones ignored, anchored top-left at `x, y` of the output. The shell measures the well there
(the sidebar window's origin, Light.originOf, plus the well's place in it). Measured in session 31: the web dock's frame
(top + side, `inset`/`top` from the usable area, exclusive zone 0) lands one sidebar width off under a pinned sidebar,
whose own zone pushes a Normal-mode surface. A dock
that moves to another output is made anew there (a mapped layer surface did not follow its screen). One content item: a window
the user opened keeps it and the dock offers "Show here" (and the other way round). A process started only for the dock
ends a minute after the dock goes, so a slide or a scroll (each withdraws the rect) never restarts it. Under 720 px the
chrome goes compact (search across, a pages drawer). `settings.open` with no target asks a running Settings `open`
instead of `current`, so a dock-only process shows its window.
**Why.** The user's answer to I501, "Full Settings docked"; KDE's KCMs hosted in another shell (the same modules in a
dialog) and browsers' side panels (a page reflowed to a column) are the models (docs/ux/settings.md "In a sidebar").
## K147 — Session 31's live fixes: a card can be kept open; a card opens where its bar was pressed; the desktop's bars stand still
**Decision.** (1) `ui.keep {on}` and runtime.ui `kept` (PROTOCOL §5): the web dock's bar card has a keep-open key in its
row of pins; kept, a click elsewhere passes through and the card stays (no space reserved); Esc, its module and
`ui.close` still close it. The W76 reading ("Keep open at the edge") is replaced for the bar card. (2) The Stage's
screen is picked from the bar that was pressed (IslandGeom's last press, 1.5 s) before the focused output, mod cards
count as cards, and a card asked for on another screen while one is open moves there (B126). (3)
`desktop.media_bars` (off): the desktop's now-playing card shows the still "playing" mark (B125).
**Why.** The user, live on two monitors (session 31): "the bar card stays open" (their choice), "cards only open on one
monitor … even when clicked there"; measured read-only on their session with music playing: the frontend at ~115 % of a
core, ~6 % with the desktop's media card hidden — its bars redrew the full-screen desktop on both outputs at 15 frames a
second (the colour flow, off, changed it by a few percent only).

## K148 — The focused workspace is one travelling mark (session 32, I507)
**Decision.** The workspaces module draws the focused workspace as one shape over the row's keys
(`components/bar/WorkspaceMark.qml`) instead of each key lighting itself. It moves by `modules.workspaces.motion`: `goo`
(default: the leading end runs ahead, the trailing one follows, and the middle thins to a neck while it is drawn out,
never into two pieces), `stretch` (the same without a neck), `slide` (both ends together) or `off` (as before). The
numbers are drawn over the mark and take its ink by how much of their key it covers. The wobble is the motion profile's:
springs use `motion.spring.*` (a low damping overshoots), timed motion `stdMs` with `motion.spring.overshoot`, motion
off or reduced snaps. No renderer branches on a look (rule 4): the mark takes the accent (keys, dots) or `selected`
(the M3 indicator) as the row would. Rows only; a side bar's column keeps its dots.
**Why.** The user (session 32), with close-ups of the bar: the mark should "fluently morph over to the other workspace
… with a little wobble if the default motion profile has that", at least three animations; they chose liquid as the
default. A shape path (Qt Quick Shapes, curve renderer) needs no shader build and repaints only while the ends move (Ma).
Other shells: end-4 and Caelestia slide an indicator, Android's page indicators stretch ("worm") or pinch ("liquid");
docs/ux/workspace-motion.md.

## K149 — The docked Settings holds a hover-opened sidebar (session 32, B127)
**Decision.** Settings' dock reports the pointer on it, on change (`settings.dock_hover {inside}`); the daemon keeps
`runtime.settings.hover` (true only while a dock is there, removed with the dock); a sidebar in `hover` visibility on
the dock's output counts it as the pointer in its column (`holdIn`), so it stays while the pointer rests on Settings and
goes after its grace when the pointer leaves both. Mock parity; fixture `snap_runtime_settings_hover.json`.
**Why.** W77's gap: the dock is another process's window over the sidebar's well, so the column saw the pointer leave
and closed under the user's pointer. The web dock's page solved the same for cards through `Peeks.hoverOverlay` inside
one process tree; across processes the daemon carries it (rule 1). Not solved here: a key into the dock (B129).

## K150 — Mods offer launcher results through providers with an optional prefix (session 33)
**Decision.** A native mod registers a launcher provider (manifest `launcher:<name>`, `ModCtx::launcher`): a prefix it
reads from its own settings, and a function from the text to rows; each row runs one of the mod's own actions with its
arguments. The daemon keeps the providers in one table (on the hub, filled by the mod host, read by the launcher's
query), routes a query that starts with a provider's prefix to it alone, adds prefix-less providers' rows after the
apps, refuses prefixes the launcher's own modes hold (`kurashi_launcher::BUILTIN_PREFIXES`, the one list) or another
provider holds, and says so in `runtime.launcher` (Shōjiki). The web dock is the first: `/` opens an address or a
search in its edge card (and lists the pins it matches); the terminal (W83) follows with `!`.
**Why.** The user (session 33): "open/search something directly in the web panel from the launcher", and the terminal's
launcher entries. MODS.md promised launcher providers since K26 and the manifest accepted `launcher:`, but no code path
existed; one mechanism serves both and any later mod, with no second hand-kept list of prefixes (rule 3).

## K151 — Versioning: SemVer 0.x, one source, a changelog, a tag per release (session 33)
**Decision.** The version is `[workspace.package] version` in `Cargo.toml` (every crate inherits it; `nix/package.nix`
reads it). Until 1.0: a release with features bumps MINOR, fixes only bump PATCH; a break of a user's config, a mod
manifest (`kurashi = ">=…"`) or the IPC protocol goes under **Breaking** in `CHANGELOG.md` with the way through. Each PR
to `main` bumps the version and adds its changelog section (Unreleased → the version); after the user merges it, the lead
tags `vX.Y.Z` on `main` and pushes the tag. Shown by `kurashi --version`, the first line of `kurashi doctor` (the CLI's),
the daemon's `daemon` document, and at the end of Settings' page list. Starts at 0.1.0 (sessions 1–33).
**Why.** The user (session 33): "please also start using the versioning of the shell". They chose SemVer 0.x over
numbering by session or CalVer.

## K152 — One OSD surface, decided by the daemon (session 33, I527)
**Decision.** `crates/kurashid/src/osd.rs` turns edges of `svc.audio` (volume, mute, mic mute), a brightness key and a
keyboard layout change (`svc.keyboard`) into `runtime.osd`; `frontend/surfaces/Osd.qml` draws it as one pill in the look on
the focused output for `osd.timeout_ms`, unmapped when hidden, never taking input. `osd.place` (bottom, top, centre, the
island — where the island keeps volume and brightness as before), one switch per kind. `osd.show` lets scripts show their own.
**Why.** The user: "a proper OSD, we don't really have it yet" — the island's faces showed only volume and brightness and
nothing at all without the island. GNOME, KDE, Windows 11 and SwayOSD show one transient pill near the bottom; the
daemon decides (rule 1), the frontend draws.

## K153 — The loop: one gate, a fast linker, a clone ratchet, a swept workspace (session 34)
**Decision.** (1) `just gate` is the one check before a merge (check, the suites' merge set, hm-eval, `nix build`) and
writes the commit it passed on; `just check` runs the tests with nextest (doctests apart) and the clone ratchet. (2) The dev
shell links with mold and the dev profile carries line tables only; `kurashi-texture` is optimised in dev. (3)
`tools/clones.py` counts cross-file clones per language against `tools/clones-baseline.json`: the count may fall, never
rise (CLAUDE.md rule 10). (4) `just sweep` at session start and end, and every agent's worktree and build dir goes after
its merge (rule 11). (5) `just suites --changed` runs one mod's suites for a change inside that mod, and a suite may claim
paths with a `# covers:` line; anything it cannot place runs the merge set.
**Why.** Measured on machine A (docs/BENCH.md "Build loop"): `target/` had grown to 301 GB; `kurashid`'s link was 13 s of
every build and 2.4 s with mold; `cargo test --workspace` took 9 min, nextest 4; 0.2.0 reached `main` without the merge
set and `hm-eval` had been red there (B138); every Rust edit ran 38 min of suites. The user (session 34): "ensure proper
quality and keep the iteration loop quick", "a rule to guarantee deduplication safety and proper workspace cleanups" —
they chose rules plus tooling over rules alone, since a rule alone is what let `target/` grow.

## K154 — Mods are guests: provides, uses, points; every feature an action; one ruleset and tools to hold it (session 34)
**Decision** (the user's four answers, session 34; the contract is docs/MODS.md "Integration contract").
(1) **Three relations in the manifest.** `provides` — what the mod contributes to extension points; `uses` — the
documents it reads and the actions it calls beyond its own, a core service's or another mod's (`?` = optional); `points` —
the extension points it opens for others. The core's points are one registry in Rust (`kurashi-mods`), from which the
validator, `runtime.slots`, the docs and the editor's checklist come (rule 3). The core never names a mod: what it reads
from one today (I555) moves to a point or a core service. First-party mods get no private door.
(2) **Every feature is an action** with declared, typed arguments (`[[action]]`): `kurashi act`, the launcher's `>` mode
and a key bind reach it without a list kept by hand. A mod ships each module variant the shell's places ask for (K72) or
says why not (`[skips]`); it brings its own menu rows and may add rows to the shell's menus (`[[menu]]`).
(3) **Languages.** Rust for linked first-party mods; Luau for portable mods (MODS.md "Tiers", as planned); any language
as a host process on the scoped socket (K38), whose scope is the manifest's `uses`. No other runtime inside the daemon.
(4) **Tools.** `kurashi mod check` holds a mod to the ruleset (manifest, undeclared uses, variants, native feel: kit
components, tokens, i18n, a11y names, an icon); `kurashi mod new` writes a mod from templates that pass it; a Mod Editor
page in Settings drives the same generator (docs/ux/mod-editor.md). The visual designer waits for the portable tier's
UI vocabulary.
(5) **Roll-out without a break.** The manifests declare first; the check reports; then it fails `just check`. The
`actions` query keeps `args` and gains `schema` (additive, K17).
**Why.** The review (session 34, BACKLOG I552–I558, I560): K28's "the core never names a mod" and MODS.md's "mods talk to
the daemon only through their own documents and actions" had both drifted — eleven of twelve mods read core documents
unscoped, six core files read mods by name, and a mod had no way to consume anything, so lyrics had its views forward the
track and sessions had a QML surface relay its calls. The user: "it should be clear how a plugin integrates into other
modules, plugins and native shell utils"; "everything should be exposed/reachable from the console … and be compatible
with each surface/module style"; "mods should also provide options for their own context menu"; "rulesets/templates should
guarantee it to feel native". Others: VS Code's `contributes` + `activationEvents` + `extensionDependencies`
(https://code.visualstudio.com/api/references/contribution-points), GNOME Shell extensions (no declared surface: every
release breaks them), KDE Plasma's applet metadata and `kpackagetool` templates, Raycast's typed command arguments
(https://developers.raycast.com/information/manifest), Noctalia's and DankMaterialShell's plugin manifests.

## K155 — Mods with code ship as host programs; the catalogue is an index repository, with Nix beside it (session 34)
**Decision** (the user's answers, session 34). (1) A mod that needs code of its own and is not in the shell's tree is a
**host program**: the manifest declares it (`[[host]]`: name, program, arguments), the daemon starts, supervises and
scopes it as K38's hosts, and its scoped connection may publish the mod's own documents and answer the mod's declared
actions (a protocol addition; today a scoped connection only reads and calls). Any language; a Rust mod outside the tree
is a prebuilt binary or built by Nix from its source. Rust linked into the daemon stays the first-party route. Luau stays
planned for portable mods and comes after. (2) The **catalogue** is a git repository of entries (id, version, source,
hash, the manifest's summary: what it provides, uses and may do), changed by pull request, which is its review. Settings
› Mods browses it and `kurashi mod add <id>` installs into the user's mods folder; the Home-Manager module pins the same
entries declaratively. (3) Order of building (the user): after the memory work — the consuming side (`ModCtx::follow` /
`call`), then the core's reads of mods by name, then host programs, then the Mod Editor (the full brief), then the
catalogue.
**Why.** The user: "how would plugins behave if they are rust? Would they force recompilation or could they just load
directly?" — a Rust mod is linked into `kurashid` today, so nothing is compiled or loaded on a user's machine and nothing
can be added without rebuilding the shell; Rust has no stable ABI to load a library safely, and a process boundary is
also the security boundary the manifest's `uses` can be held at. "We also should clarify how we could organize the
mod/plugin catalogue properly." Others: VS Code's Marketplace and Open VSX (a registry of manifests; extensions in their
own host process), Raycast's store (a monorepo, review by pull request), Home Assistant's HACS (an index of
repositories), nixpkgs' plugin sets (declarative, pinned by hash), Zed's extensions (an index repository plus WASM).

## K156 — A version bump does not rebuild the dependencies under Nix (session 34)
**Decision.** The dependency derivation (`craneLib.buildDepsOnly`, nix/package.nix) is keyed on a copy of the workspace's
`Cargo.toml` and `Cargo.lock` with the workspace's own version normalised, and on a fixed `version`; the version stays in
`Cargo.toml` (K151, one source). Accepted when a bump alone leaves that derivation's hash unchanged and `nix build` after
a bump compiles the shell's crates only (card W97).
**Why.** The user: "does the app need to compile fully after a version bump … I'd like to avoid long compile times in
general". Measured in session 34: with `cargo` a bump recompiles the workspace's crates once and edits stay incremental
(BENCH "Build loop"); under `nix build` every PR's bump (K151) rebuilt all dependencies in release, because the version is
an input of the dependency derivation and stands in both files it reads. The user chose normalising over moving the
version out of `Cargo.toml` and over leaving it.

## K157 — The daemon's allocator is jemalloc, configured at build time; caches have a bound (session 35, W90, B147)
**What.** `kurashid` runs on jemalloc (`tikv-jemallocator`) with two arenas, freed pages back to the system after one
second and jemalloc's own purging thread (`.cargo/config.toml`: `JEMALLOC_SYS_WITH_MALLOC_CONF =
"narenas:2,dirty_decay_ms:1000,muzzy_decay_ms:0,background_thread:true"`). `kurashid::alloc::check` warns at start when a
build did not carry it, and a test holds `just check` to it. Every cache the daemon keeps has a size and an eviction
(`kurashid::cache::keep_newest`; the tiles held in memory: four).
**Why.** The user's 0.2.0 session after 42 h (read through `/proc`, session 35): `kurashid` 648 MiB PSS, of it 571 MiB in
eleven glibc arena heaps of 50–60 MiB each, 57 MiB in the main heap; its documents were small (the largest 288 KB). glibc
gives a thread an arena of its own, the blocking pool's threads come and go, and each arena kept the peak of the largest
job that ever ran on it — a 4K wallpaper's decode is 33 MiB. `tools/bench/soak.py` reproduces it in two minutes (66 →
260 MiB). Measured on the same three-minute soak, the daemon's PSS:

| allocator | start → end |
|---|---|
| glibc (0.3.0) | 66 → 260, climbing |
| glibc, `MALLOC_ARENA_MAX=2` | 56 → 92–134 |
| glibc, `MALLOC_ARENA_MAX=2` and `MALLOC_MMAP_THRESHOLD_=1048576` | 50 → 55–60 |
| mimalloc 0.1.52 | 101 → 120–135 |
| jemalloc, its defaults (four arenas per CPU, ten seconds) | 159 → 140–180 |
| jemalloc, two arenas, one second, background purging | 60 → 59–66 |

**Not chosen.** glibc's tunables did as well, but they are environment variables: the daemon would have to start itself
again with them, and the 51 places that start a child process (the launcher's apps among them) would hand them on —
`std::env::remove_var` is `unsafe` in this edition and the workspace forbids `unsafe` (the same reason there is no
`malloc_conf` symbol). mimalloc doubles the daemon at rest. A wrapper script or the unit's `Environment=` would leave
`just dev`, the suites and any binary started by hand without it.
**Cost.** One C library in the dependency build (cached by Nix with the other dependencies); about 8 MiB more at rest
than tuned glibc. Quickshell already links jemalloc and `frontend/launch.sh` holds it to two arenas the same way (W42).

## K158 — A mod's crate reads and calls what its manifest's `uses` name; a missing use waits (session 35, W91, K154 step 5)
**What.** `kurashi-mod-api`: `ModCtx::follow(doc) -> Follow` and `ModCtx::calls(action) -> Call`, both refused at
enable (`ModError::NotUsed`) unless the manifest names the document or action in `uses` or it is in the base set.
`Follow::watch()` subscribes when it is called — inside the mod's service or job — and the daemon counts a subscriber
of that document until the receiver is dropped, so a core service runs for a mod exactly as it does for a view and
stops with it (Ma). `Call::call(args)` goes through the action registry, declared arguments checked as for any caller.
A use the manifest requires (no `?`) and that is not there at enable — the other mod is off — does not switch the mod
off: it stays enabled and inert with `mods.uses.missing` and the use's name in the `mods` document, and every sync
tries again (in passes, so it comes alive in the same reconcile that enables the other mod). An optional use reads
`{available: false}` and a call to it answers `unavailable`. A host process's connection reaches what
`Contract::may_read` / `may_call` allow, not a fixed list.
**Why.** Two mods worked around the missing reads in QML, against rule 1: lyrics' views sent the playing track with an
action on every change (so lyrics followed the player only while a view was up), and the sessions mod put the calls it
wanted into its document for a QML surface to relay — which sent them without any declaration (the manifest never named
`webdock.open`). CONTRACT-CHANGE 126 and 810 asked for exactly this.
**Removed (Breaking).** `lyrics.track`; `sessions.handed`, `sessions.undelivered`, and `handoff` in `mod.sessions`.
**Chosen without asking.** `follow` returns a handle, not the receiver the card sketched: a receiver made at enable
would hold the subscription for as long as the mod is on. `calls` is per action and checked at enable, like `follow`,
so an undeclared call is a refused enable, not a run-time error. The feed for a missing optional document takes it up
when it is registered (`Hub::registrations`, a channel of its own: the document events must not reach a connection that
still holds a subscription to a removed document). A mod that already runs is not made inert again when a required use
goes away later; its feed says unavailable. The timer keeps its own notification call: no core action makes a
notification (CONTRACT-CHANGE row for `notify.send`).

## K159 — The core's place is `svc.location`: set by hand, or offered by whichever mod knows one (session 35, W92 row 1, K28)
**Was.** The night light's sun schedule and the light's daytime read the weather mod's saved places from its state file
and its setting (`kurashi_mod_weather::places`, `mods.weather.place`), and the night light followed `mod.weather` for
changes: the core named a mod three times, and read its file even while the mod was off.
**Now.** A core document `svc.location` `{available, lat, lon, name, source}` (PROTOCOL; fixture `server/snap_location.json`).
The place in effect is, in this order: the one set by hand (`location.manual` with `location.latitude` and
`location.longitude`, on Settings › Power beside the night light), else the first one an enabled mod offers. A mod offers
one with `provides = ["location:<name>"]` and `ModCtx::location(name, read)`: the daemon calls `read` at enable, after
each change of the mod's settings, and when the mod's `LocationHandle::changed()` says so; the offer leaves with the mod.
The readers take the place from the config store (`ConfigStore::location`, a watch for followers) — it already holds what
mods offer to settings (choice sources), and every reader has it. The weather mod offers the place its setting names,
else its first saved one. `location` is a point of kind `feed` in `kurashi_mods::points::POINTS`.
**Changed for users.** With the weather mod off, its saved place no longer reaches the night light: the sun schedule
then says it needs a place (`power.nightlight.reason.no_place`) until one is set by hand or the mod is on — a mod that is
off does nothing (Shōjiki). **Not built:** a name for a place set by hand, geolocation (GeoClue) as a third source.

## K160 — The desk's weather card is the weather mod's `desk:weather`; schema v8 (session 35, W92 row 2, K28, K46)
**Was.** `frontend/surfaces/Desktop.qml` drew a core weather card over `mod.weather`, with a core switch
(`desktop.weather`) and the id `weather` in `desktop.left` / `desktop.right`: the frontend and the schema named a mod.
**Now.** The card is `mods/weather/qml/desk/weather.qml`, declared as `desk:weather` like every other mod's card (K46):
it stands after the core cards in mod order, is hidden through `desktop.hidden`, and opens the mod's panel on a click.
Its name and its "when it shows" note in the desk's edit mode come from the mod's own strings
(`mod-<id>.desk.<name>`, `mod-<id>.desk.<name>.note` — any mod card may bring the note). The desk card's shape,
copied in two mods and inlined in two, is one component: `frontend/components/DeskCard.qml`.
**Schema v8, `v7_to_v8`.** `desktop.weather` is gone; the default of `desktop.right` is `clock, calendar, media`. A file
keeps what it showed: `"weather"` in the three lists becomes `mod:weather:weather`; `desktop.weather = false` becomes an
entry in `desktop.hidden` (root and `[outputs.*]`). The bundled profiles that had the card off hide it the same way.
**Changed for users.** With several mods' cards on the desk the weather stands among them in mod order (after the
timer), not above them; `desktop.left` / `desktop.right` place it as before.

## K161 — The catalogue's index: one hash for the app and for Nix, a summary nobody types (session 35, W98 step 1, K155)
**Decided (from the brief `docs/ux/mod-catalogue.md`; the user has not read the brief yet — each point can change).**
- **The hash of a version is the SRI hash of its unpacked tree as Nix computes it** (SHA-256 over the NAR):
  `kurashi_mods::nar::hash`, `kurashi mod hash <folder>`; a test holds it to `nix hash path`'s value. One value serves
  the in-app install's check and `programs.kurashi.mods.<id>.hash`; an archive's own checksum would have needed a second
  one, and would change with the compression.
- **An entry** (`mods/<id>.toml`, the same shape in `index.json`; `kurashi_mods::index`): id, names by language, and
  versions with the shell range, the source (git over https with a full revision, or an archive) and the hash. The Rust
  validator and the index's CI script (`tools/mod-index/build.py`) hold the same rules; a broken entry in a fetched
  index is left out and named, the rest stay usable.
- **`[version.summary]` is written by CI** from the mod's own manifest (`kurashi mod check --summary`): what it adds,
  reads, may reach and runs. `Summary::gained` is what an update's sheet lists; nothing gained, no sheet.
- **`.source`** in an installed mod's folder says where it came from; a folder without it is never updated or removed
  by the catalogue.
**Not built yet:** fetching the index, `mod.add` / `update` / `remove` in the daemon, Browse, the Home-Manager option
(W98 steps 2–7).

## K162 — The launcher knows a prefix whose mod is off, and a command that waits for its words (session 36, I539, I572, K150, K154)
**Problem.** With the terminal mod off, `!` in the launcher searched the apps as if the prefix meant nothing (the
user: "the ! command doesn't work"), and `> task` alone listed no row, so a command that needs words could not be found
by its name. Both hide something that exists (Shōjiki).
**Decision.** (1) A mod's manifest marks the setting that holds a launcher provider's prefix: `[[setting]] launcher =
"<provider name>"` (a string setting; the provider must be one the mod provides; once per provider; errors
`setting_launcher_type`, `…_unknown`, `…_duplicate`). The daemon keeps, for every mod that is installed and not
enabled, that setting's value (its default while the mod's keys are not loaded). A query that starts with such a prefix
— when no provider in effect holds it and it is not one of the launcher's own — gets one row, "<mod> is switched off",
which opens Settings' Mods view (`settings.open {page: "mods"}`, a new page id). The core names no mod: the prefix, the
name and the icon come from the manifest. (2) A declared `>` command whose `rest` argument is required and missing is
a row of kind `fill`: the launcher puts `> <command> ` into its field and stays open. (3) Rows of kind `mod` and `fill`
draw the icon they carry (the sessions' state icons were sent and never drawn).
**Rejected.** A list of prefixes in the core (names mods); asking every off mod's crate for its prefix (an off mod
runs no code); launching the hint row as the command with an empty argument (an error instead of a hint).
**Contract.** Manifest: `launcher` on a setting. IPC: row kind `fill` with `fill`; `settings.open` takes `mods`
(PROTOCOL §5, §6). New actions: `tasks.notes.add {text}` (`> note <text>`): one line at the note's end;
`launcher.open {query?}`: the launcher with `query` in its field (a key can open a mode: `;` the clipboard, `:` emoji,
`>` commands), closing it when called again with the same query, as `launcher.keys` does for `?`.

## K163 — The daemon says who the session belongs to (session 36, I108, rule 1)
**Problem.** The quick card's greeting row and the sidebar's header each read `$USER` in QML and drew its first letter:
state read in the frontend, twice, and no full name or picture.
**Decision.** The `daemon` document carries `user: {name, full_name, icon}`: the login, the full name from the
account's GECOS field, and the account's picture (AccountsService's file, else `~/.face`, `~/.face.icon`), read once
at start. One component, `frontend/components/Avatar.qml`, draws it (picture, else the name's first letter, else a
person) for both places.
**Rejected.** A D-Bus call to AccountsService (the file it writes is what every greeter reads; no service to wait for);
a document of its own (three fields that never change belong with the daemon's other facts).
**Contract.** `daemon.user` (PROTOCOL §5, `fixtures/ipc/server/snap_daemon.json`).

## K164 — A large card at the bar's centre (session 36, I606, I538, I504)
**Problem.** A card is at most a third of the screen wide and half of it tall (I504, the user's rule for ordinary
cards). The wallpaper picker asked for 720 px and got 633 on a 1920 screen: two or three small columns. The user
likes the size and place of the terminal's sheet (60 % × 45 % of the screen, joined to the bar's centre) and wants it
as a place any module's card can open at.
**Decision.** The Stage knows one more size: **large**. A large card is `bar.card_large_width` × `bar.card_large_height`
of its screen (60 and 45 by default, the terminal sheet's numbers) and comes out at the bar's centre whatever opened
it. A mod's panel asks for it with `property bool cardLarge: true` and is handed the height as `fillHeight` (the
property sidebars already hand a panel); the user makes any module's card large by naming it in `bar.popups_large`.
The three keys are Advanced. The launcher's appearance menu takes the same size. The wallpaper picker is the first
panel that asks.
**Rejected.** Raising the ordinary limits (every card would grow); a per-mod size in the core's defaults (the core
would name a mod); a placement the manifest declares (a second place for what the panel's own property says).
**Contract.** MODS.md "Panels": `cardLarge`. No IPC shape changes.

## K165 — Sidebars on the top and bottom edges are the terminal's sheet made general (session 36, I607)
**Problem.** The user wants sidebars on the top and bottom edges, in sizes: the full width, or a part of it such as
the terminal's sheet. The side sidebars' surface (`Sidebar.qml`) is a column: its shape, its slide and its geometry
(`runtime.layout.sidebars`) are for a left or right edge.
**Decision.** `sidebar.top` and `sidebar.bottom` are a surface of their own, `SidebarSheet.qml`, built from what the
terminal's drop-down already was: its geometry and its frame move into two shared components (`SheetGeom`: where a
sheet stands on an output; `SheetFrame`: the joined card or the look's card, and the slide), which the terminal's
surface now uses too. The sheet holds the sidebars' sections as pages with tabs (`LeftColumn`) and follows the same
open-on-output rule (`OpenOn`, taken out of `Sidebar.qml`). Size: `span` (a centred part, or the whole edge), `length`
(the part's share, 66 %) and `height` (45 %, the terminal's); the two numbers are Advanced. A sidebar exists only while
its `sections` list is not empty. Opened by `sidebar.toggle {side: top | bottom}` and the `>` commands; no default key.
**Rejected.** Teaching `Sidebar.qml` four sides (1100 lines of column geometry would fork per side); a mod (it hosts
the core's sections and the other mods' panels: it is a host, which the core is); pinning with reserved space in v1
(half the screen reserved; needs a strip size first).
**Contract.** `sidebar.toggle` / `sidebar.open` take `side: "top" | "bottom"`; `runtime.ui.sidebar` may be `top` or
`bottom`; actions `sidebar.top.toggle`, `sidebar.bottom.toggle` (PROTOCOL §6). Brief: `docs/ux/edge-sidebars.md`.

## K166 — A mod's setting can be Advanced; sites on the bar are the web dock's own (session 36, I600, the user's rules)
**Problem.** The user: new tuning options go under Advanced, and a feature that is not part of an existing one is a
first-party mod's, not the core's. A mod's manifest could not mark a setting as Advanced, so every mod option stood on
its page. And the wish "sites pinned directly to the bar as icons" (I600) needed a place.
**Decision.** (1) `[[setting]] advanced = true` in a manifest: the setting's row is shown only in Settings' Advanced
view (the schema's own flag; `kurashi_mods::manifest::Setting::advanced`). (2) Sites on the bar belong to the web dock
mod: a pin's row carries `bar` (the pin's menu: "Show on the bar" / "Take off the bar", action `webdock.bar {pin,
on}`; the records editor shows the field), and the dock's bar module draws those sites as keys of their own after its
icon — at most `bar_sites_max` (4; Advanced) — each opening the bar's card on its site. The user's choice of the three
offered: icons per site up to a number, the rest behind the dock's icon. The core learns nothing: the module is the
mod's `widget:webdock`.
**Rejected.** A core module per site (the core would know sites); a count of "the first N pins" with no per-site
choice (the user pins a site to the bar, not a position).
**Contract.** Manifest: `advanced` on a setting. `mod.webdock`: a pin's `bar: true` (absent otherwise),
`bar_sites_max` while a site is on the bar. Action `webdock.bar`.


## K167 — A saved profile is a snapshot of the whole shell (session 37, the user's report; K7, K32, K36)
**Problem.** The user saved a profile on one machine and loaded it on another: "the restore was very inconsistent".
Causes found: (1) a load was an overlay (K36) — a key the profile left at its default kept the other machine's value,
and earlier profiles' entries stayed; (2) export left out every per-output value and every place (K32), so the bars of
an output and the wallpaper folders reset; (3) the wallpaper shown is the mod's state (`wallpaper.json`), not a
setting, so no profile held it; (4) a palette, style, look or motion pack of the user's own is a file
(`~/.config/kurashi/<folder>/`), so a profile naming it found nothing on the other machine. The user's wish: a profile
saves every set option — theme, layout, texture, mod settings, the wallpaper — and recovers them.
**Decision.** (1) Two kinds, in a reserved `_profile` table: `snapshot` and `overlay`. `profile.save` writes a
snapshot with the sections it covers; a load of a snapshot treats every key of those sections as set by it (user
overrides and earlier profile entries go; a key it does not name shows what lies beneath: the look, Nix, the default).
Bundled profiles stay overlays (K36's story: "roomy" must not wipe a History size). A file without the table is a
snapshot in the user's profiles folder (only `profile.save` writes there) and an overlay elsewhere. Forced keys keep
the user's value under them, as before. (2) Export carries every entry and the table; a place under the home folder is
written `~/…` (every consumer of a path reads `~`). (3) A new feed point `profile:<name>` (`ModCtx::profile(name,
capture, restore)`): the daemon asks each enabled mod's capture at save and keeps the answer under
`_profile.state."<mod>:<name>"`; at the load it hands it back — at once while the mod is on, else at the enable the
load brings (the store keeps it pending). The core names no mod (rule 12). The wallpaper fills it with its pictures and
pause. (4) `_profile.files` carries the user's own packs the saved theme names (style, look, palette, motion profile)
and the packs they name; a load writes them before the settings take effect, keeps a different file beside as
`<file>.bak-<date>`, and refuses a path outside the four pack folders. What did not come back is answered
(`not_restored`) and shown by Settings and the CLI.
**Rejected.** Saving every key with its default value (a profile would pin today's defaults forever and hide schema
changes). Making the wallpaper a setting (every rotation would be an undo step and a config write). Keeping export's
omissions (the other machine would reset those keys under a snapshot — the inconsistency the user saw). Overwriting a
user's pack without a backup.
**Contract.** Profile files: `_profile {kind, sections?, files?, state?}`. `profile.preview`, `profile.load`,
`profile.import` answer `kind`; the load and the import's apply `not_restored: [{file | state, reason}]`.
`profile.export`'s `left_out` is always `[]`. Mods: `profile:<name>` (`Provide::Profile`, the points registry).
`mods/wallpaper/mod.toml` provides `profile:wallpaper`. PROTOCOL §6, MODS.md "Integration contract" and the wallpaper
section.
## K168 — Health: a first-party mod with a demo source, a private local history, and nudges that wait (session 37)
**Context.** The user (2026-11-26): show a Garmin watch's data in the shell (live heart rate, sleep, VO2 max, runs,
stress, break reminders), the figures chosen per widget; then "build and finish all three tiers" of
`docs/ux/health.md` with mock data while the watch is away, the integration later; "improve on the timer and weather
mods … come up with your own improvements and style". Feasibility (the brief, cited): Garmin's Personal API (official,
Oct 2026, pull only, a key per user) for the day's figures; Bluetooth "Broadcast Heart Rate" (standard GATT 0x180D) or
ANT+ for live heart rate; stress is not live anywhere.
**Decision.**
1. **A first-party native mod, off by default** (`mods/health`, crate `kurashi-mod-health`), the user's rule for new
   features. Named Health, not Garmin: sources sit behind one trait (`Source::fetch(day)`), so a strap or another
   vendor's API is a source, not a fork.
2. **A demo source until the watch is connected**: a made-up year, deterministic per date, with true patterns built in
   (late evenings cost sleep, long meeting days raise stress). Shōjiki: `demo: true` in both documents, every view and
   the launcher say so; its history lives apart (`history-demo/`), so made-up data never mixes with real.
   `source = "garmin"` answers `mod-health.source.pending` until it is built.
3. **The history is one JSON file per month, not SQLite** (the brief said SQLite): a year is ~1 MB of daily records
   with quarter-hour series, the patterns need daily aggregates only, and no native dependency enters the build. The
   folder is 0700 and the files 0600; written only after a fetch changed something (Ma). Export (CSV/JSON) to the
   user's Downloads; "Forget all data" removes both folders.
4. **Two documents**: `mod.health` (the figures, `notes`/`patterns` as i18n keys with arguments — the daemon computes,
   the views translate) changes after a fetch; `mod.health.live` (live heart rate, the nudges, the breath, privacy,
   the view's tab) up to once a second while live heart rate runs, so a beat never resends the year.
5. **Nudges are pure decisions** (`nudges.rs`, tested on a clock of their own): the break (synced stress younger than
   20 min, or live heart rate over resting + margin, for the whole window), the walk, the wind-down, the morning brief.
   Each is opt-in except the brief, rare (once a day or per cooldown), silent under do not disturb, the lock, away, a
   video; a break owed during a meeting waits and comes when the meeting ends. Buttons act through other mods' actions
   (`timer.start`, `nightlight.toggle`), each optional in `uses`.
6. **Patterns count honestly**: two groups of days over 90 days, said only with n ≥ 5 on each side and a minimum
   difference, always with the counts, never as a cause. What the shell observes (calendar minutes, use after 23:30)
   is recorded by the mod into the history only for real data.
7. **Ask about my week** hands the week's figures (no raw series) to the AI mod only when its provider is local
   (`mod.ai.provider.local`); otherwise it refuses and says why.
8. **K153**: the timer's notification client and daemon-side string catalogue moved to `kurashi-mod-kit` (health is
   their second user); `DbusNotifier::new(icon)`, `Texts::load(root, locale, file)`.
**Rejected.** The unofficial Connect login (breaks with Garmin's SSO; garth dead since 2026-03); pairing the watch to
the PC over GFDI (experimental, takes the watch from the phone); SQLite (above); a core "health service" (rule 12: the
core never names a mod); automatic theme or DND changes from stress (surprising, acts on old data).
**Contract.** Documents `mod.health`, `mod.health.live` (fixtures `snap_mod_health.json`, `snap_mod_health_live.json`,
held by `crates/kurashi-mod-health/tests/documents.rs`); actions `health.*` (manifest); points `profile`-free (health
data never travels in profiles).

## K169 — `svc.workspaces` says whether the screen is shared (session 37, K168 Tier 1)
**Context.** The health mod hides its figures while the screen is shared (a call, a recording). The shell had no
signal for it.
**Decision.** niri's IPC reports screencasts (`CastsChanged`, `CastStartedOrChanged`, `CastStopped`; niri-ipc 26.4):
the niri adapter keeps the casts by stream id and projects `sharing = any cast is active` (a paused OBS scene is not
sharing). `CompositorState.sharing: Option<bool>`, `Event::Sharing`; `svc.workspaces` carries `sharing` when the
compositor reports it and **omits it** where it cannot (sway, Hyprland) — a reader says it cannot tell instead of
claiming nothing is shared (Shōjiki). The health mod follows `svc.workspaces` and wakes only when `sharing` changes.
**Rejected.** A document of its own with a second compositor connection (one stream suffices); watching PipeWire for
video nodes (needs a PipeWire client in the daemon; niri says it directly).
**Contract.** `svc.workspaces.sharing` (PROTOCOL §"Documents").

## K170 — Garmin's Personal API as health's source, built before an account could check it; a mod can say it is work in progress (session 37, I618, the user's ask)
**Context.** The user asked for the Garmin integration to be built as far as possible while the watch is away, so that
only the real data is left, and for the mod to be listed as unfinished. Garmin's Personal API (Oct 2026) publishes its
paths and its token exchange ([FAQ](https://developer.garmin.com/gc-developer-program/personal/personal-faq/), the
official [Python client](https://github.com/garmin/connect-personal-api-python): `client.py`, `auth.py`), not the
shapes of its answers; the paths are Garmin Connect's own web app's.
**Decision.**
- **One source behind the existing trait** (`crates/kurashi-mod-health/src/garmin/`): the key from the keyring
  (`secret-tool`, attributes `service kurashi-health account garmin-personal-api`; given once by `health.garmin.key`,
  on standard input, never on a command line or in the config, never back to a view), exchanged for the access token
  (a JWT; its `exp` read without verification, reused while over an hour is left, kept in memory only); nine parts a
  day (summary, sleep, HRV, heart rate, Body Battery, stress, SpO2, VO2 max, activities); a 401 on a held token asks
  for a new one once; 404 is "nothing that day"; 429 pauses the source (its `Retry-After`, else 1 min doubling to an
  hour) so neither a refresh nor the backfill (one day every 20 s) hammers it; every refusal is an i18n key.
- **The mapping is one file** (`garmin/map.rs`) that reads the field names Garmin Connect's answers are known by, with
  likely alternatives, and leaves out what it does not find (Shōjiki: no figure is guessed). `health.garmin.sample`
  keeps a day's raw answers (0600, the mod's folder) to check it against. Training status and recovery have no
  published path and stay empty.
- **Shared pieces moved to `kurashi-mod-kit` first (K153):** the AI mod's key store (`secret`, with `store`/`clear`)
  and HTTP transport (`http`, with an empty POST and `Retry-After`); the AI mod re-exports them.
- **Work in progress is a manifest field**, `preview = true`: the `mods` document carries `preview: true` (absent
  otherwise), the Mods page shows a chip and the mod's page a line; the description says what is unfinished. Health
  declares it.
**Rejected.** Waiting for the watch (the user asked otherwise); reading the unofficial Connect login (`garth`, K168);
a `stage` enum (`alpha`, `beta`, …): one honest flag is what the Mods page needs now.
**Contract.** `mods` entries' `preview` (PROTOCOL, `fixtures/ipc/server/snap_mods.json`); the manifest's `preview`
(MODS.md); `mod.health.source.garmin` (`key`, `key_page`, `unverified`, `test`), documented in docs/ux/health.md.

## K171 — A view opened by a bind takes the keyboard (session 37, the user)
**Context.** The user: text fields of notes, AI, the terminal, tasks … opened by a key bind were not focused — "I was
typing on my normal window still although I opened a shell window and typed wrong stuff there". Cause: the Stage card
and the sidebars asked niri for the keyboard *on demand* (`WlrKeyboardFocus.OnDemand`), which niri gives a layer surface
only when it is clicked; the panels' own `forceActiveFocus()` ran in a window without the keyboard, and only on the first
open of a kept view. The launcher and the terminal's drop-down, which grab it (`Exclusive`), never had the problem.
**Decision.** A view's root may declare `property Item focusTarget` (MODS.md). The Stage card takes the keyboard
outright while it shows such a view — unless a hover opened it (I458) — and focuses the target on every open and when an
asynchronous view arrives; its click-away closes it and gives the keys back. A sidebar toggled out by a bind or an
action (not pinned, not hover) takes the keyboard and focuses the first section that names a target. The terminal's
host takes the keys in a card opened fresh, as in the drop-down. Tasks (the note or the add field), AI (the prompt) and
the timer (its minutes) name theirs; new views (W101, W102) do.
**Rejected.** A short exclusive "pulse" that turns back to on demand (niri drops a layer's keyboard on that change: the
terminal host's note); focusing through niri IPC (layer surfaces are not windows).

## K172 — Anki: AnkiConnect, a queue the daemon orders, cards drawn as blocks, Anki as the user's app (session 37, W101)
**Context.** The user asked for an Anki mod that is everywhere (bar, sidebar, a card, its own place), mainly for
reviewing vocab with correct card formatting (Japanese ruby), with streaks, browsing, adding and editing, and Anki
started and synced so the reviews land in the real collection; with flake options to ship Anki and to run it as a
service. Brief and research: `docs/ux/anki.md`.
**Decision.** (1) The data route is AnkiConnect's API 6 over
`127.0.0.1` (no `Origin` header, so no permission dialog; an `apiKey` goes to the keyring). AnkiConnect has no "next
card" outside Anki's own reviewer window, so the daemon builds the queue as Anki's v3 scheduler orders it (learning due
now, reviews with the new cards spread among them within `getDeckStats`' limits, learning cards back when due or up to
the learn-ahead limit early) and answers through `answerCards`; the intervals are Anki's `nextReviews`; Undo is Anki's
own (`guiUndo`), checked against the card's `reps`. Rejected: driving Anki's reviewer window (takes over a window the
user may use, errors are dialogs on a screen they may not see), reading `collection.anki2` (writes behind Anki's back),
a second scheduler (anki-connect-server). (2) Anki is the user's app: with `start = auto` (default) the mod starts it
like the launcher starts an app (`systemd-run --user --scope`, own process group), hidden (`QT_QPA_PLATFORM=offscreen`)
by default, and closes only the Anki it started — synced, through Anki's own close — `close_after` minutes after its last
use (the `keeper` job); `ask` never starts it; `service` leaves it to Home-Manager's user service. Not a K38 host: a
host is restarted when it exits unasked, and the user closing their Anki must not bring it back. (3) Cards are HTML +
CSS that Qt's RichText cannot draw (no `<ruby>`): the daemon turns them into blocks (paragraphs of styled runs with
readings, images from the media folder, rules, sounds, the type-in box), sanitised (no script, no frame, no remote
load); the note type's own colours give way to the theme, a field's colour is kept as a data colour by hue. (4) Two
documents, `mod.anki` (state, decks, streak, browse, add, view) and `mod.anki.review` (the session), so an answer never
resends the decks.
Home-Manager: `programs.kurashi.anki.enable` (Anki with AnkiConnect, mpv), `package`, `service.enable` (a `kurashi-anki`
user unit, hidden unless `service.hidden = false`); evaluated by `nix/tests/anki-eval.nix`. `preview = true` until a
real collection has been used (open points in the brief's "Built").

## K173 — Settings sorted: a page catalogue in the schema, groups, Advanced per card (session 37, W102, I595 I596 I598 I573)
**Settings has a page catalogue in the schema** (W102). Groups, the pages' order, names, icons, related pages and the
action a page opens, and the sections' order, names and icons live in `kurashi_schema::v1::CATALOGUE`, checked against
the keys at build (a key may only name a listed page and section; a listed one must be used). Keys keep their place in
their own `#[kurashi(page, section, advanced)]`. `schema.settings` publishes `groups`, a page's `group`, `icon`,
`related`, `open`, a section's `icon`. Settings draws its sidebar, icons and related links from it and keeps no map of its
own. The tree: Look (Appearance, Effects, Fonts, Motion), Shell (Bars and layout, Island, Quick settings, Sidebars,
Dock, Desktop, Launcher, Notifications), System (Windows and apps, Power, Accessibility, Keys), Mods. A tuning knob is
Advanced; a card opens its own Advanced rows ("More settings (n)"); search shows Advanced hits and tags them.
Evidence: KDE System Settings' headed categories, macOS's per-pane "Advanced…", Windows/COSMIC "related settings"
(§2); the inbox lines I595, I596, I598.
**Contract.** `schema.settings` gains `groups`, pages' `group`/`icon`/`related`/`open`, sections' `icon` (PROTOCOL, golden fixture). Every old page id still opens.

## K174 — Screen time: counted from the shell's own documents, idle back-dated, suspend left out (session 37, W104)
**Context.** The user: a mod to track display time, app usage and uptime, like Screen Time on iOS/Android; Noctalia's integration as a reference. Brief: `docs/ux/screen-time.md`.
**Decision.** Screen time is a first-party native mod `screentime` (off by default, `preview`), counting use event-driven from the
shell's own documents (`svc.idle`, `runtime.lock`, `svc.workspaces`, `config`), never by polling or a compositor
protocol of its own. Use = active and unlocked; idle is back-dated by the idle policy's own timeout; suspend is excluded
by the monotonic clock; time held awake is counted and said apart. A private monthly JSON history shared with the health
mod through `kurashi_mod_kit::history`. Evidence: Noctalia's service (no idle handling, 14 days), ActivityWatch's AFK
back-dating, GNOME 48's "active and not idle".

## K176 — Time and weather as one family: ambient time and do-not-disturb holds are core points a mod feeds (session 37, W103)
**Context.** The user asked for the timer, Pomodoro, clock, calendar, DND and weather to be redesigned together — time that fills the frame's outline and flashes on the alarm, DND that reacts to a Pomodoro or an event. Brief: `docs/ux/time-and-weather.md`.
**Decision.** Two feed points:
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

## K175 — A mod that reaches what the user's rules name: the capability `automate` and the daemon's reach policy (session 37, W105)
**A mod's reach can be the user's rules** (W105, docs/ux/automations.md "The contract question"). A mod that declares
the capability `automate` is handed a `Reach` (`ModCtx::reach`): it follows any document, read-only and counted as a
subscriber while held (Ma), and calls any registered action with its declared arguments checked — except the
daemon's `never` class (the mods' own switches and authoring, `profile.import`, the test hooks, the frontend's
reports), which the daemon refuses (`mods.reach.never`) whatever the mod says. The `ask` class (power off, log out,
reboot, suspend, close a window, clear the clipboard, record the screen, export a profile) is the mod's to confirm
with the user before every call; the catalogue (`Reach::catalogue`) carries each action's class, so an editor offers
only what exists and draws what cannot run with its reason. The policy is one list in `kurashi_mods::contract`
(`reach_class`), tested. Settings asks before the first enable of a mod with `automate` (as for a host program, K155).
A host program cannot hold `automate` in this version (`automate_host`). Rejected: a wildcard `uses = ["action:*"]`
(it would make "declared" mean nothing and tell the user nothing) and rules' targets in the manifest (the user's config
would edit the mod). Evidence: Apple Shortcuts' personal automations ask per automation ("Run After Confirmation") and
list a fixed set of triggers; Home Assistant's automation modes and its `max_exceeded` guard; Android routines'
per-routine undo.
**Contract.** `kurashi-mod-api`: `ModCtx::reach`, `Reach`, `Reachable`, `ReachClass`, `AUTOMATE`, `REACH_NEVER`, the
`Hooks` methods `reach_follow`, `reach_call`, `reach_catalogue` (defaults reach nothing). `kurashi-mods`: the
capability `automate`, `contract::{AUTOMATE, ReachClass, REACH_NEVER, REACH_ASK, reach_class}`, the manifest error
`automate_host`. kurashid `native.rs`: `Link` implements the reach for a manifest with `automate`. No wire message
changes (PROTOCOL §6 names the new documents and the refusal; MODS.md "Reach", "Automations").

## K177 — The core stays light by Ma, lighter on demand by one mode; heavy features move into bundled mods by weight (session 37, W108, I608 I640)
**Context.** The user: "everything that just bloats and adds weight … should be togglable as a mod, to be able to opt
out/in." Measured first (docs/BENCH.md "W108", docs/ux/light-core.md): with each candidate off, what stays loaded is near
nothing — Ma holds, except TextFx's object per titled Text (I485); the weight is in the *on* state: the default style's
texture (+34 MiB PSS, popup latency ×2.3), the pen (+35 MiB, ×4.5), text effects (frames at rest), the colour flow
(29 commits/s), the pointer trail (76 % of a core while it moves).
**Decision.** (1) A **Lightweight mode**, a core mode like the a11y modes: `lightweight.on` and `lightweight.auto`
(never · on battery); the keys it holds declare it in the schema (`overridden_by = "lightweight.on => …"`, rule 3) and
are forced in `forced:lightweight` naming the mode; the battery hold is `forced:power` on the switch, following
`svc.power` only while chosen; Settings lists what it turned off (Shōjiki). (2) The **pointer effects** are the first
moved feature: `mods/pointer`, schema 9 migrates `cursor.decoration` into `mods.pointer.decoration` and switches the mod on.
(3) Next, in the order of weight saved per effort: TextFx made lazy (core), texture and light (a crate mod with a
`theme-tokens` feed; looks declare the mods they `want`), pen and font mix, living colour, apps that follow; then the
recorder, season and sounds, the desktop cards and lock faces, for structure (I673). Rejected: moving everything first
— the measurements show the off state already costs almost nothing, so the mode is what saves the weight now.

## K178 — Voice: the audio runs as child programs, one turn at a time (session 37, W109, I655)
**Context.** The user asked for a voice mod "similar to how Wispr Flow works": dictation everywhere, talking to the AI,
commands, a recorder. Brief: `docs/ux/voice.md`.
**Decision.** Capture is `pw-record` (raw PCM on its stdout), the recognizer `whisper-cli` on the turn's WAV, speech
`piper` into `pw-cat`, typing `wtype` (or `wl-copy`), each started for one turn and ended with it. Why: (1) Ma — nothing
is resident, the microphone's life is the child's, and ending it closes the mic for certain; (2) whisper.cpp linked
into the daemon would bring a C++/CUDA/Vulkan build into every kurashid build for one mod, and a model held in the daemon
is hundreds of MB while idle; (3) a K155 host program would speak the protocol for no gain — each program has one input
and one output; (4) the user's Nix chooses the GPU build (`programs.kurashi.voice.acceleration`) without the shell
knowing. Commands go through the action catalogue with the daemon's ask class (anything risky waits for a yes); the AI
mod gained a one-shot `ai.complete` (kept nowhere) for cleanup and the command fallback. Models and voices are
downloaded only after a yes, into private folders. Cost: a model loads per turn (~0.2 s for `base`, ~1 s for
`large-v3-turbo` from the page cache); a resident `whisper-server` for the big models is a later row. Rejected: the mic
through `svc.audio` (it carries devices, not streams).

## K179 — Each mod's bar widget is an entry of its own; the `mods` catch-all is retired (session 38)
**Context.** The user, live on 0.7.0 with every bundled mod on: "there shouldn't be an 'Other mods' widget, but instead each
mod should get their own pinnable widget." K71's pseudo module `mods` drew every enabled mod widget no list named, as one
entry the user could only move as a whole.
**Decision.** Each widget is an entry `mod:<id>:<widget>` like a core module (the layout already resolved those). The
daemon (`kurashid::mod_widgets`) places an enabled mod's widgets **once** — after the last mod widget on a bar, else after
the volume, else before the clock, else at the end of the first bar — and records each placed widget in
`$XDG_STATE_HOME/kurashi/mod-widgets.json`; from then on the lists are the user's (a widget taken out stays out, and
Settings lists it as not placed, to pin again). Where a list still holds `mods`, it is replaced at its place by the
widgets it showed. On the first start with the rule, a user whose top end list is their own and holds no `mods` (they
had taken the catch-all out) keeps their bar as it is. `mods` stays resolvable (a Nix-managed list that names it) and is
offered as unavailable with its reason; today's default no longer lists it, v3's migration keeps its frozen default. The
user chose "added once, then yours" over "pinned only" (session 38). Why a state record, not a setting: which widgets
were offered a place is history, not a preference; Settings shows the lists themselves (Shōjiki).

## K180 — `runtime.automatic`: the rules the settings make, listed where the automations are (session 38)
**Context.** The user: "such automations as the battery saving settings on low charge should work via the automations
tab and if the setting is active it should show in the automations tab but with an indicator where it comes from and
that it's autogenerated by that setting." Several settings are rules in all but name: Lightweight's battery and low
battery (`lightweight.auto`, `lightweight.low_at`), the night light's schedule, the idle steps.
**Decision.** The daemon runs them itself (they keep working with no mod on: the core never depends on a mod, K154) and
publishes them as `runtime.automatic`: per rule its `id`, the `setting` that makes it, `icon`, `on`, `holding` (where the
daemon knows it: Lightweight's hold), and its words as i18n keys with values — `when`, `then` or `steps`, `until`,
`unless` (`i18n/<locale>/automatic.toml`). The automations mod (`uses = ["doc:runtime.automatic"]`, its `automate`
capability) lists the rules whose setting is on under "Made by your settings", each with "Made by your setting …",
"Holding now", and a button to its row in Settings; they have no switch there, the setting is where they change.
Rejected: the automations engine running them (Lightweight on low battery would stop when the mod is off); copying them
into the user's rules (two places to change one thing). Fixture: `fixtures/ipc/server/snap_automatic.json`.

## K181 — Each bundled mod carries its own version, bumped when it changes (session 38)
**Context.** The user, on Settings › Mods where every mod read v0.1.0 after weeks of changes: "currently I think the kurashi
version changes instead of the mod version if a mod gets edited, please make sure to adjust the workflow in that regard in
the future to actually bump the version of what's been touched." K151 versioned the shell only.
**Decision.** A PR to `main` bumps the `version` of every bundled mod whose shipped files changed since `main` (its
folder, its crate, its i18n files; tests, suites and review shots excluded), SemVer 0.x like the shell (features → MINOR,
fixes → PATCH); a mod `main` does not have yet keeps the version it was made with. `tools/mod-versions.py --check` is part
of `just check` (so of the gate) and fails on a touched mod whose version did not move; `--bump` does the edit, `--list`
shows the table. Shared crates (`kurashi-mod-api`, `-kit`, `-hello`) are not mods: a change there moves the shell's
version, not every mod's. Applied first on `feat/s38`: ai, calendar, timer, wallpaper, weather 0.2.0; lyrics, sysmon,
tasks, terminal, webdock 0.1.1 (the changes of #65 and #66 included, which reached `main` without their bumps).


## K182 — The top and bottom sidebars open the ways the side ones do: a key, a bar button, `layout.toggle`, hover (session 38)
**Context.** The user, after setting a top sidebar up on 0.8.0: "top/bottom sidebar doesn't seem to work yet … I was unable
to call them. Are they already wired the same as the left/right sidebars?" — then "please integrate it". K165 had left
them reachable only by `sidebar.toggle` and the `>` commands: no key field, no bar module, `layout.toggle` refused
`sidebar:top`, and no hover (the brief's v1 rejected it: the edge already reveals a hidden bar).
**Decision.** Everything the side sidebars open by, except pinning: `keys.sidebar_top` / `keys.sidebar_bottom` (no
default combo, as the user binds them), the bar modules `sidebar_top` / `sidebar_bottom` (one `SidebarToggle`, present
while the sidebar has sections; Settings' "Its button in the bar" switch on each page puts it in the bar's end zone,
before the right sidebar's button), `layout.toggle {target: "sidebar:top" | "sidebar:bottom"}`, and
`sidebar.<edge>.visibility = hidden | hover` (default hidden). Hover uses the one reveal model (EdgeReveal on the shared
strip, the dwell, 400 ms after leaving, held while the sheet has the keyboard) over the **part of the edge the sheet
spans**, so a part-width sheet leaves the bar's ends (its workspaces, its tray) to the pointer; it opens on the output
whose edge was touched and takes no click elsewhere (only a toggled sheet has the click-away layer). The K165 reason
against hover stays true as a default, which is why it is opt-in.
**Rejected.** `always` / `empty_desktop` and pinning (a pinned sheet would reserve half the screen; K165's "strip size
first" stands); a default key (every free Mod+arrow is a compositor's).
**Contract.** New config keys (schema v9, no migration: defaults); `layout.toggle`'s targets grow (PROTOCOL §6); new
core module ids in the layout's zones.

## K183 — The top and bottom sidebars are the side sidebar turned: every option, mode, join and motion (session 38)
**Context.** The user, after K182 on their own session: "top/bottom sidebar should behave the same as side ones and offer
the same options, option to pin it, to reserve space and so on … same goes for its behavior and animations", with four
screenshots: the sheet did not come out of the frame as a side column does (the band's rule ran on between band and
sheet), it had none of the side sidebars' motion forms, across the whole edge its ends stood as rounded corners instead of
joining the side bands, and the web dock's page reached past its bottom edge. K165 had built them as a surface of their
own (`SidebarSheet.qml`, the terminal sheet's geometry and frame): a second sidebar beside `Sidebar.qml` that had each of
those things to grow again.
**Decision.** One sidebar, four edges: `Sidebar.qml` serves `top` and `bottom` too, and `SidebarSheet.qml` goes (rule 10).
Its column is drawn in the one canonical frame (outer side on the screen's edge, start at the edge's start) turned to the
window by one matrix (`canon`: mirrored for left, turned for top, turned and mirrored for bottom), so the shape, its
fillets and joins, the wash, the relief (registered by the window: it samples by fragment position), the slide, the
spring, the motion forms, the openings in the neighbours' rules, the pin, the grip and the hover reveal are the side
sidebar's own. The layout lays them out as the side ones with the axes turned (`sidebars.top|bottom`: their ends meet the
side bars or the band across the whole edge, free on a centred part; `joins.outer` frees the side along the edge under a
floating bar). Schema: `sidebar.<edge>` gains `mode`, `pinned`, `reserve`, `draw`, and `visibility` takes the side
sidebars' four values (the K182 two-value enum goes, unreleased); `height` stays a share of the output (per output, a
whole percent), as the grip writes it. Space kept: its own window holds the zone (`inset + reach` less what its edge's
holders keep), placed after its edge's and the side edges' holders — they keep their whole length (the frame's side
strips, side bars, a pinned side column) and it stands between them, as the layout joins it. A side holder that turns up
later has it unmapped a moment and mapped anew (a new layer surface: placed after it). Its zone is not told to `Light`:
the windows of its edge were placed before it and their origins must not count it.
**Found on the way (fixed).** The colour cross-fade (`ColorFade`) switched a layer on or off in a window hidden mid-fade
— a sidebar unpinned in the same change as the colours — and took the shell down (both on the left sidebar of `main` and
here): a hidden window takes no fade and lets its layer go as it hides. The frame's corner fill lay under a column that
covers its corner (a darker quarter under a translucent look): it goes where the column's opening reaches the corner, as
the corner's arc already did.
**Joins (amended, same session; the user with four screenshots: "that merge is still wrong on part of the edge, centered
… the contact angles also look really bad, even on the vertical sidebars … weird bits sticking over").** A centred part
meeting the frame's band (no bar on its edge) had no fillets at its ends: its outline ran straight up into the band's rule.
Its outer side's ends now turn into the band as into a bar (`outerNeck`). And every joined fillet's tail — the part of its
line that lies in the neighbour's rule row, which only the neighbour can draw — was drawn by the frame on a circle of the
frame's radius centred at the rule's cut, which is the fillet's tail (≈ 10 px) away from the fillet's own centre: a second
arc beside the real one. The column now says where each fillet's circle is (SidebarGeom `fillets`: the centre along the edge
and the radius at each end of its opening), and the frame's band and the bar (which drew no tail at all: a kink where its
rule stopped) draw that tail on the fillet's own circle (`framegeom.js` `tail`, one routine for both). Openings without it
(the dock, edge groups, cards) keep the old tail. Second look (the user: "the overlap on the edges … is still there a little.
the curves should look as smooth as the normal frame curves"): the tail is drawn only on the rule's side of the line the
column's own drawing starts at (`TailArc`, clipped), and the cut starts where the fillet starts — the rule no longer runs
on under the tail (`ruleReach` for these openings): two strokes of the same curve had laid twice there.
**Rejected.** Growing the edge holder's zone by the sheet's (as I301's `reserve_open`): every side holder mapped after it
is placed below it — the frame's side bands vanished beside a pinned sheet across the whole edge (seen on nested niri).
A reach in px: `height` is a share of the output since K165 (released); the frontend turns it into px.
**Contract.** `runtime.layout` gains `sidebars.top|bottom` (+ `joins.outer`, `height`, `length`, `zone` there; PROTOCOL
§3.1, fixture `snap_runtime_layout.json`); new config keys (schema v9, defaults, no migration).

## K184 — A surface arrives in its rest look (session 39, I694, B112, B115)
**Decision.** A sheet form moves opaque; translucency, blur and shadow ease in from the progress at which the form covers its box
(`coverP`, each form's own), on every host. The rule under a joined card opens and closes by one component, `bar/RuleFade`, in the bar
and in the frame. A form's picture is taken from a layer that lies on the window, so wash and material do not jump on landing.
**Why.** The user: surfaces "spawn with a different pattern than the actual form would be … even the framing outline changes a bit".
The compositor cannot blur behind a warped picture, so the look has to change once; it does where nobody can see it.
**Rejected.** A backdrop blurred inside the shell during the form: right over the desktop, wrong over windows.

## K185 — The keyboard focus stays in view, and a card asked for by hand has the keyboard (session 39, I689)
Every scroller with controls holds a `FocusFollow` (also in `qs.kit`), in place of five copies of the same reveal. K171 holds for every
card: a key, a click or an action opens it with the keyboard (Exclusive: niri gives an OnDemand layer none before a click); a
hover never does.

## K186 — A surface that stands apart keeps room for its shadow (session 39, B82, B79)
It keeps `Theme.elevReach(level)` in its window and never clips it; a view that draws its own body names it (`chromeBody`) and is
blurred there. Automatic elevation is off under a glowing outline, which gives light instead of a shadow.

## K187 — Our own soft shadow; QtQuick.Effects' RectangularShadow is not used (session 39, B156)
**Decision.** `components/RectShadow.qml` with `rect_shadow.frag`, the same properties and pixels. `tools/check-qml.sh` (in `just check`)
refuses the Qt type, and a component missing from its folder's qmldir.
**Why.** Each RectangularShadow made keeps about 6 KiB for good (docs/BENCH.md "Soak"); a card makes dozens. Seen on Qt 6.12.

## K188 — A document is a cell; a window at rest draws nothing (session 39, I417, B57, B119)
**Decision.** `Store.docs` is a map of one cell per document: a binding re-runs for the documents it reads and no other. It cannot be
listed or copied; code that waits without a binding uses `Store.docChanged(doc)`. The quiet documents are gone. A mapped window that
shows nothing moving holds a `StillWindow` and binds `updatesEnabled` to it: Qt's render loop otherwise draws every window of the
process whenever an animation starts in one.
**Rejected.** Another render loop (B119): the user's decision, and it moves the cost to the main thread.

## K189 — Settings: order by attribute, dependents folded into their setting; a mod's page the same (session 40, W117, row 898)
**Decision.** A key's place in its card is `#[kurashi(order = n)]` (100 where nothing is said); a section carries the words people know it
by, which the search reads (`settings.words.<id>`). A row whose `requires` names a setting of its own card is folded away while that does
not hold, and the setting names what it would bring; a row that waits for another card's setting stays, greyed, with its reason. Help
is cut at three lines with "More". A mod's `[[setting]]` says the same with `section` and `requires = { key, eq | ne }`: published as
the row's section and coupling, so Settings and the provenance treat a guest's key as a core one.
**Why.** docs/ux/settings-rework.md §7: Power stood 2638 px tall, most of it rows that could do nothing; Windows' and KDE's guidelines
ask for both. AI showed three providers' addresses and keys at once.
**Rejected.** Hiding every inert row (who looks for *Shadows* must find out that the block style draws none); a page for all Advanced
options (away from what they tune); an order kept in QML (rule 3).
