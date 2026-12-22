# Progress

Status: ⬜ todo · 🟡 in progress · ✅ done · 🔵 blocked · 🔴 reverted.
Step ids `M{n}.{step}`. Update in the same branch as the work.

## M0 — Foundations + frontend bake-off
| Step | Description | Status | Branch / notes |
|---|---|---|---|
| M0.1 | Repo, LICENSE, CLAUDE.md, docs skeleton | ✅ | `main` initial commit |
| M0.2 | Nix flake (devShell, packages, NixOS + HM modules), justfile, Cargo workspace | ✅ | `feat/m0-foundations`; `nix build .#kurashi` ✔, `nix develop -c just check` ✔ |
| M0.3 | `kurashid` skeleton (tokio, tracing, socket, NDJSON hello/welcome) | ✅ | handshake + ping; rest answers `unavailable` |
| M0.4 | `kurashi-mock` serving the probe subset (PROTOCOL §8) | ✅ | + `kurashi` CLI (act/sub/intent/mock/raw/ping); golden fixtures |
| M0.5 | Bench harness (`tools/bench`: headless sway, PSS, idle frames, CPU, wakeups/syscalls) | ✅ | self-test ✔ (Quickshell floor 110 MiB, see BENCH.md) |
| M0.6 | Bake-off task card + 5 probes (Quickshell, iced, Slint, GPUI, GTK4/Relm4) | ✅ | all 5 merged into `feat/m0-bakeoff` (session 2); agent usage in HANDOVER |
| M0.7 | Measure, fill `BAKEOFF.md` + `BENCH.md`, decide K3 | ✅ | K3 = Quickshell/QML (8.7); K16 PSS budget revised; `feat/m0-bakeoff` |

## M1+ — wave 1 (parallel, session 2; cards in `docs/tasks/`)
| Step | Description | Status | Branch / notes |
|---|---|---|---|
| M1.1 | Protocol v1 completion (typed apply/why/preview, diff patches, pushed snaps, instance) | ✅ | lead, `feat/m1-protocol`; K17; fixtures 31 |
| M1.2 | Daemon core: hub (revs, refcounted providers), action registry, intent coalescing, server | ✅ | lead; 7 socket tests |
| M1.3 | `kurashi-schema` + derive (registry, validation, generators, v1 tree) | ✅ | merged; goldens + trybuild |
| M1.4 | `kurashi-config` (layers, provenance, sparse TOML, migrations, profiles, undo) | ✅ | merged; 23 tests incl. proptests; K18 |
| M1.5 | Wire config/schema into kurashid (`config`, `schema.settings`, cfg.*), CLI get/set/why/undo/profile | ✅ | daemon + CLI; smoke-tested end to end with isolated XDG dirs |
| M2.2 | Theme wiring: config → `kurashi-theme` → `theme` doc; v1 schema `theme.colors.*`; a11y `overridden_by` → `forced:accessibility` | ✅ | lead; test: reduce_motion zeroes motion tokens with provenance |
| M5.6 | Daemon wiring: launcher query + launch, notification server (non-stealing claim), mods registry + `mods` doc, `runtime.ui` + `island.expand`; schema `notifications.*`, `launcher.*`; island input defaults aligned | ✅ | lead |
| M1.6 | Frontend skeleton (Store, Theme, I18n, Bar, Stage, Island, ProvenanceChip, veil) | ✅ | merged; idle 0 commits, popup 2.1 ms; PSS popup/2-out 221 MiB ✘ K16 → M3.1 |
| M2.1 | `kurashi-theme` pipeline → token map | ✅ | merged; 14 tests, AA on all palettes × modes |
| M3.1 | Stage sized to content, popup only on focused output (K16) | ✅ | popup 112 MiB (was 221); per-output OK under corrected method (K19) |
| M1.10 | Frontend core: generic on-demand docs + query API, real daemon (i18n, config, lock, notifications) | ✅ | `frontend/test-real.sh`; reconnect bug fixed |
| M5.7 | UI: island faces | ✅ | clock/media/volume/notifications faces; notifications face via unread relevance |
| M5.8 | UI: notification toasts + center | ✅ | toasts top-right (max 3 + N), center via `notifications.center`; windows unmapped when idle |
| M5.9 | UI: launcher | ✅ | `launcher.toggle`; fuzzy results per keystroke; launch verified with fake entries |
| M5.10 | UI: lock screen | ✅ | WlSessionLock per output, wrong-password + rate limit verified in sandbox; K20 lock survives restart |
| M6.1 | `kurashi-mods` manifest, discovery, lifecycle registry | ✅ | merged; not wired yet |
| M4.4 | `kurashi-audio` (svc.audio, PipeWire/Pulse) | ✅ | merged + wired (refcounted, origin echo, audio.mute.toggle) |
| M7.1 | HM/NixOS modules: user services, managed layer, eval test | ✅ | merged; `just nix-eval-test` (impure, CONTRACT #3) |
| M5.2 | `kurashi-notify` notification server + history | ✅ | merged; 14 tests on private bus; not wired yet |
| M5.3 | `kurashi-launcher` index, fuzzy+frecency, launch | ✅ | merged; 35 tests, p99 0.82 ms/500 apps (release); not wired yet |
| M1.8 | CLI get/set/why/reset/undo/redo/profile | ✅ | merged; exit codes 0/1/2/3 |
| M1.9 | **M1 exit: protocol v1 frozen** | ✅ | PROTOCOL.md status, K17 |
| M5.4 | Settings app (schema-generated pages, provenance, profiles) | ✅ | merged; `settings/test.sh` + 4 shots; schema i18n en+ja |
| M5.5 | `kurashi-auth` PAM + lock state machine | ✅ | merged + wired (`runtime.lock`, lock.submit/cancel, session.lock; PAM feature on) |
| M7.3 | `kurashi doctor` | ✅ | merged + registered with startup facts (bus probes n/a for now) |
| M7.2 | Budget gate: measure.py --daemon real + budget.py | ✅ | `just bench-gate` green: daemon 8.5 MiB, frontend ≤120 MiB, +0.8/output, 0 idle frames |
| M5.1 | `kurashi-island` arbiter (K9) | ✅ | merged; wired in kurashid (`runtime.island.main`, island.next/prev/pin, one deadline timer) |
| M1.7 | `i18n` document (daemon + mock), nix package ships data | ✅ | contract row 1 |
| M4.3 | `svc.workspaces` provider from compositor (refcounted, `*` alias, workspace.focus) | ✅ | kurashid |
| M4.1 | `kurashi-compositor` trait + niri adapter + fake | ✅ | merged; niri 26.04 fixtures (read-only) |
| M4.2 | `kurashi-services` (MPRIS, UPower, logind, NM, brightness) | ✅ | merged + wired as refcounted providers; media → island signal |
| M3.2 | Memory headroom Kaizen + leak-cycle gate | ✅ | quiet gate 0470378: 104.3 MiB, +6.0/output (at limit), +0.63 MiB/20 cycles, 0 violations |
| M2.3 | Blur capability probe → `forced:capability` | ✅ | `compositor.caps` doc; probed at startup |
| M5.11 | Island from config, `bindings` doc, `input.dispatch` | ✅ | merged + wired; launcher watcher drop hang fixed (5e08eb5) |
| M5.12 | Launcher watcher refcount, async doctor facts, session actions | ✅ | confirm-required session actions; doctor bus/name facts live |
## Wave 7 (Haiku agents; cards in `docs/tasks/README.md`)
| Step | Description | Status | Branch / notes |
|---|---|---|---|
| M5.13 | Brightness/volume key actions + island OSD; lock refuses without PAM service | ✅ | merged; island timer spawn fixed (handle + poison-tolerant locks); volume keys need a standing svc.audio subscriber |
| M5.14 | UI: session menu + brightness face | ✅ | merged; island maps brightness face; menu opens on focused output (d9bdaf5) |
| M5.15 | UI: input via `bindings` / `input.dispatch` | ✅ | merged; `frontend/test-bindings.sh` (left click driven via virtual pointer; other slots unexercised) |
| M7.4 | `nix run` apps + README "Running" | ✅ | merged; `nix run .#sandbox` green; default/settings verified by eval only (never run on the display) |
| M4.5 | SNI tray crate | ✅ | merged, not wired; add `icon_theme_path` before frontend work |
| M4.6 | BlueZ service | ✅ | merged, not wired (system bus, refcounted start) |
| M5.16 | Settings search + Mods page | ✅ | merged; + forced-reason placeholder and bundled-mod version fixes; mod description = CONTRACT row 5 (open) |
| M0.8 | Mock parity (runtime.ui panels, bindings, brightness, session) | ✅ | merged; mock lacks svc.notifications/notify.* (later) |
| M5.17 | Honesty test over all keys | ✅ | merged; found requires-inert gap → K21 (case ignored until M1.11) |
| M1.11 | Daemon reports inert/pending-restart reasons (K21) | ✅ | merged; honesty test 7/7, none ignored; settings words daemon reasons |
| R.1 | Daemon concurrency / Ma review | ✅ | 14 findings (1 high: island timer spawn off-runtime → fixed in M5.13 branch); fixes F-* below; 3/10/13/14 later |
| F.1 | Hub lifecycle races, accept busy-loop, lag recovery, atomic update, bounded replies | ✅ | merged; each with a regression test that failed first |
| F.2 | Notify sanitiser linear + outside lock, body cap | ✅ | merged; 1 MiB hostile body 184 s → 0.1 s (debug); 2 more quadratic paths fixed |
| F.3 | Watcher spawn leak + debounce max-wait; services emit unavailable on stream end | ✅ | merged; media no longer stops when Commands drop |
| M6.2 | Mod descriptions; no nulls in `mods` doc (CONTRACT row 5 accepted) | ✅ | merged |
| M0.9 | Mock: notifications, launcher query, instance, fixed clock | ✅ | merged; `kurashi act mock.notify '{"summary":…}'` adds one |
| M3.3 | Golden screenshots (`just golden`) | ✅ | merged; 5 states incl. session menu, 0 px drift across runs; refs are per machine (fonts) |
| M4.7 | Wire tray + Bluetooth; shutdown timeout; PAM lockout doctor check | ✅ | merged; no frontend for tray/BT yet |
| M6.3 | Mod settings as config keys + pages (K22) | ✅ | merged + wired (a3a0443); profiles treat all mod keys as one `mods` section (per-mod sections = later) |
| F.4 | `available` on svc.session/svc.media; power no-UPower vs no-battery | ✅ | merged; placeholders unavailable; explicit logind session → M4.9 |
| R.2 | UX/visual review | ✅ | 25 findings → `docs/reviews/2026-10-09-ux-review.md` |
| U.1 | Components: AA contrast, focus/keys, hit targets, motion tokens, provenance chip | ✅ | merged ed847b0; island hit target 26 px still open |
| U.2 | Surfaces: bar.enabled/edge honoured, Stage scaffolding removed, launcher errors | ✅ | merged 0470378; golden refs re-recorded |
| B.1 | Quiet re-measure: archived probes + frontend + bench gate (machine A) | ✅ | BAKEOFF "Quiet re-measure", BENCH 13:25 row; K3 unchanged |
| B.2 | Quiet baseline machine B | ✅ | e72690f; iGPU gate 0 violations (123.5–126.9 MiB, +4.5–5.6/output); dGPU idle CPU fails only on NVIDIA runtime-PM resume; probes recorded, K3 unchanged |
## Wave 8 (session 4, machine B; Haiku agents; cards in `docs/tasks/README.md`)
| Step | Description | Status | Branch / notes |
|---|---|---|---|
| M4.8 | Tray menu as a Stage panel (K23): `tray.menu.open`, `runtime.ui.tray` (daemon + mock) | ✅ | lead; frontend in card B-tray-bluetooth |
| M6.4 | Per-mod profile sections (`mods.<id>`, K22 addendum) | ✅ | C-mod-sections 27374af; 5 new tests (3 fail on the old `section()`), gate 315/0 |
| M4.9 | svc.session resolves the graphical session explicitly (XDG_SESSION_ID → user Display → Sessions → auto) | ✅ | L-logind cbdb73f; 6 new tests on a fake logind; `user/self` alias checked read-only on machine B; brightness.rs still uses session/auto (follow-up) |
| M3.4 | Hybrid-aware EGL vendor pin in `launch.sh` (dmabuf main device → driver → vendor) | ✅ | K-hybrid-egl a04df65; 17-case `test-launch.sh` in `just check`; real niri session here → Mesa (renderD129); HM + `nix run` pass `KURASHI_WAYLAND_INFO`; bench after wave |
| M4.10 | One refcounted `ServiceProvider` (RefcountedService folded in) + restart with backoff after a bus loss | ✅ | C-services 76b7d1f; `tests/services_reconnect.rs` (bus killed → unavailable → back within 5 s); follow-up: tray start failure retries every 30 s while a bar is visible |
| M5.18 | UI: tray widget, tray menu in the Stage (K23), Bluetooth in the island panel, island hit area = bar thickness; mock serves svc.tray/svc.bluetooth | ✅ | B-tray-bluetooth dbe7ae3; `frontend/test-tray-bt.sh` (clicks via virtual pointer), golden unchanged (0 px), test-real isolates the system bus; bench after wave |
| M5.19 | Settings polish (review R.2 #3,4,5,7,8,9,11,13,17,18,23): keyboard + focus ring, a11y names, AA colours, 32 px hit areas, translated errors, page headers, undo/redo state | ✅ | S-settings-polish 5da9b4a; `settings/test.sh` incl. keyboard step (8 shots read); undo/redo reply-derived until CONTRACT row 21 |
| M7.5 | Live-start fix: QML clients use the protocol's default socket (`nix run .#` / HM showed "disconnected") | ✅ | found in the user's first live run; tests now run without KURASHI_SOCKET and assert the frontend's hello |
| D.1 | `docs/BACKLOG.md` (bugs/improvements/ideas, user feedback from the first live run) + CLAUDE.md rule | ✅ | island model, mods in Settings, wallpaper notes; handover "session 4 close" |
## Wave 9 (session 5, machine B; Haiku 5.5 agents at max effort; cards in `docs/tasks/README.md`)
| Step | Description | Status | Branch / notes |
|---|---|---|---|
| D.2 | Decisions with the user: K24 island model, K25 mods in Settings, K26 wallpaper (Wallhaven later); K27 contract rows 20–22 (fixtures, mock, PROTOCOL) | ✅ | lead, feat/m7-wave9-contracts |
| B.3 | Per-output PSS (B7): attribution on machine B iGPU, lazy island faces, gate = mean of two hotplugged outputs, sandbox on the boot_vga GPU (B10) | 🔄 | lead, feat/m7-per-output-pss |
| W9.1 | Bar volume slider honest when audio is unavailable/muted (B2) | ✅ functional · UX ⏳ (`docs/ux/quick-settings.md`) | W9-bar-volume c80c399; `frontend/test-volume.sh` (pixel checks: no level without audio, dim when muted); golden refs machine B re-recorded (697 px: ⊘ instead of a 0 % knob) — machine A refs need `just golden --update` there |
| W9.2 | Brightness writes on the resolved logind session (B3) | ✅ | W9-brightness-session fa478bc; resolver shared with svc.session, cached per bus GUID, one re-resolve when the session is gone; 3 fake-logind tests |
| W9.3 | `item_is_menu` (row 20); B4 not reproducible | ✅ | W9-tray 5ad6f95; a foreign watcher is *hosted* since 361276b (no retry exists) — the agent's first "waiting" version would have dropped that, rejected by the lead |
| W9.4 | `config.history` + `config.profiles` (rows 21–22), profile error keys (B5), Settings follows (B6, B8) | ✅ | W9-config-profiles 89702da; `tests/config_doc.rs`; settings/test.sh shows Undo on open and a profile file listed ~170 ms after it appears |
| W9.5 | Shared virtual keyboard/pointer in `tools/bench/` (I6) | ✅ | W9-test-helpers 75ff0dc + lead 4248bc4 (settings/test.sh switched, `settings/keys.py` removed); helpers refuse any socket outside `/tmp/kurashi-sb-*` |
| W9.6 | niri keybinding snippet + HM option (I8) | ✅ | W9-niri-binds a82f957; `docs/niri-binds.kdl`, `programs.kurashi.niri.binds.{enable,keys}`, eval test runs `niri validate`; lead: session menu on Mod+Shift+E (niri's Mod+Escape inhibit escape hatch kept) |
| D.3 | Wave 10 contracts: K24 `runtime.ui.face` + `quick.toggle` (daemon + mock + fixture), K25/K26/I9 in MODS.md/PROTOCOL + `snap_mods.json`, schema `choices_from`; wave 10 cards | ✅ | lead 27f60d2 |
## Wave 10 (session 5, machine B; Haiku 5.5 agents at max effort)
| Step | Description | Status | Branch / notes |
|---|---|---|---|
| W10.1 | Island click → expanded view of the shown face (clock calendar, media transport, notifications, volume, brightness; generic for others); quick settings card holds Bluetooth (K24, B1, I2) | ✅ functional · UX ⏳ (`docs/ux/island.md`, `quick-settings.md`) | W10-stage-panels 2d82bc0; `frontend/test-stage.sh`; golden machine B re-recorded; multi-output re-pick for quick → BACKLOG B14 |
| W10.2 | Quick-settings button in the bar (◐, bar-thick target) | ✅ functional · UX ⏳ (`docs/ux/quick-settings.md`) | W10-bar-quick; lead: Theme roles instead of hex fallbacks; `frontend/test-quick.sh` |
| W10.3 | Mods as config lists `mods.loaded`/`mods.enabled` (persisted, B11), page per loaded mod, `running` hook, `choices_from` resolved (palettes, island faces), `color.status.on/off` (K25, I9) | ✅ | W10-mods-daemon; `tests/mods_state.rs`; CONTRACT 23 deferred to K26, 24 decided (one transaction) |
| W10.4 | Settings: mod pages in the sidebar with state marks, Load/Unload, Select + PickList | ✅ functional · UX ⏳ (`docs/ux/settings.md`, W13-settings-ux) | W10-settings 187de92; pick list horizontal (fixed in the UX pass) |

Status key (from session 5, CLAUDE.md "UX bar"): user-facing steps are *functional* when they work and pass their
tests, *UX ✅* only after their brief in `docs/ux/` is met (lead review against screenshots).

## Wave 11–13 (session 5; native mods, K28, UX passes)
| Step | Description | Status | Branch / notes |
|---|---|---|---|
| W11.1 | Native mod mechanism: `kurashi-mod-api` (NativeMod, ModCtx), ledger, runtime unregister of docs/actions, `running`, hello test mod (K26) | ✅ | W11-native-mods 9bda795; CONTRACT 27–29 |
| W12.1 | Quick settings daemon: `audio.sink.default`, `network.wifi`, mock parity | ✅ | W12-quick-daemon 9a19dec |
| W12.2 | Quick settings sections: Wi-Fi, power, audio output, Bluetooth; ToggleSwitch focus ring; Slider clamp (B12) | ✅ functional · UX ⏳ (W13-quick-ux) | W12-quick-ui |
| B.3 | Per-output PSS (B7): lazy island faces, gate = mean of two hotplugs, sandbox boot_vga (B10) | 🔄 merged 673dca1; the +29.8 MiB cycle spike of one gate run still needs a quiet-machine repro | lead |
| D.4 | UX bar: `docs/ux/` composition map + 6 researched briefs (quick settings, island, settings, wallpaper, sysmon, weather); CLAUDE.md rule; card rule 10 | ✅ | lead 5b1dd41, e120863 |
| K28 | Contribution slots, mod Island faces, mod choice sources, `mod.panel.open` — contract + daemon | ✅ | lead 1068f6b; W12-mod-hooks 84bd67a (rows 30–33) |
| W11.2 | Frontend mod loading: ModLoader, SlotHost, mod panels/widgets/faces; Store.unwatch deferred (binding-loop root cause) | ✅ | W11-mod-qml 86e35e5; mods import `qs.core` (B16/B17 fix 63893ad) |
| W12.3–5 | Mods: weather, sysmon, wallpaper (brief-governed) | ✅ functional · UX ⏳ (W14-*-ux) | merged; live check through the real shell found B16–B19 |
| W13.1–5 | UX passes: settings, quick daemon pages, island daemon (secondary/overflow/stale, core transient signals); quick UI + island views queued | 🔄 | W13-* |
| F.5 | Nix build green again (config_doc test read the install prefix) | ✅ | 6754af0 |
| W13.2 | Quick settings daemon pages (scan doc, connect/airplane, sources/streams, power profiles, DND until) | ✅ | 3699371 (K29) |
| W13.3 | Island daemon: secondary/overflow/detail/stale_at, core transient signals | ✅ | K30 |
| W13.4 | svc.media position/rate/can/players, seek/select | ✅ | K31 |
| W13.5 | UX passes: settings (849c0ea), quick settings (1e63bfd), island views (4f49b0b) | ✅ functional · UX review 1 done, polish open (I44–I47, I50–I52) | lead reviews in docs/ux/*.md |
| W14 | Mod runtime (jobs, list settings, capabilities, unlinked refusal), live all-mods test, mod UX passes | 🔄 | W14-* (sysmon/weather UX after mod-runtime) |


## Wave 14 close + session 6
| Step | Description | Status | Branch / notes |
|---|---|---|---|
| W14.1 | Wallpaper to its brief (picker, looks, theme diff, pairs, breadcrumb) | ✅ functional · UX ⏳ (lead review) | W14-wallpaper-ux 9c6f1b2; open in I32 |
| W14.2 | Stage: a mod panel asks for its card width (`cardWidth`, 360..720 px) | ✅ | lead c511ac5 (row 66, I53) |
| W14.3 | K34: palette `wallpaper` follows `mod.wallpaper.theme.image`; daemon holds the mod's document while chosen; waiting note | ✅ | lead feat/k34-wallpaper-theme; kurashid test with a generated picture |
| W14.4 | Weather to its brief (400 px panel, places move/remove, loading, copy pass, fixture-backed live shots) | ✅ functional · UX ⏳ (lead review; I57) | W14-weather-ux 6e913ae |
| W14.5 | Sysmon to its brief (440 px panel, Tdie/Tctl honesty, paths searched, host values, battery, menu, btop, pause) | ✅ functional · UX ⏳ (peek I55, states I56, I48) | W14-sysmon-ux eeeb85e; PopupWindow peek removed at merge (K19, row 75) |
| W15.1 | K36 profile overlay + Profiles page review/export/import (B13, I41) | ✅ functional · UX ⏳ (I64) | W15-profiles dddef95; settings/test.sh P1–P4 |
| W15.2 | Honest "Running now": `JobCtx::set_active`, Settings shows reasons (I48) | ✅ | W15-job-active 4cfff62 |
| W15.3 | Quick/island polish: tonal tiles, tile contract, OSD device, power/bluetooth views, quick output re-pick (I51, I52, I45, I44, B14) | ✅ functional · UX ⏳ (two-output check: row 80) | W15-quick-island-polish 269c5da + lead fixes 38ac21f |
| W15.4 | Sysmon fixes: shell processes protected (B24), names (I61), GPU tile (I62), fixture states (I56) | ✅ functional · UX ⏳ (peek W16, I65) | W15-sysmon-fixes 188fc60 |
| K35 | Stage-hosted peeks: daemon, contract, mock (frontend = W16) | 🔄 daemon ✅ | lead cf27536 |
| W16.1 | K37 no-network sandboxes (I58), mock focus model + B14 two-output step (row 80), no nulls in mod.wallpaper (B25) | ✅ | W16-test-infra 31e7c74 |
| W16.2 | K35 frontend: Stage-hosted peeks (tray tooltips, island line, sysmon, weather), two outputs, measured | ✅ functional · UX ⏳ (I67) | W16-peek-frontend e16d52e + lead edge gap, mods-live clause |

## v0.2 — Web dock (session 7; K38, K39, `docs/ux/webdock.md`)
| Step | Description | Status | Branch / notes |
|---|---|---|---|
| W17.0 | Phase 0: QtWebEngine in a Quickshell PanelWindow, typed input (headless sway) | ✅ with the Quickshell patch (K39); niri run open | `archive/spikes/webengine-phase0/` |
| W17.1 | UX brief, K38/K39, contract rows 88–94, backlog I68–I76, B26–B27; scoped hello, `host:` provide, `qs-webengine`, netjoin (B26) | ✅ (hover/size details: user review open) | e077403 |
| W17.2 | Records setting type + Settings editor + Nix pins (rows 89, 96, 97) | ✅ functional · UX ⏳ (keyboard reorder/delete unverified, add by form untested: wl_keys has no `:`) | W17-records 1fcc775 |
| W17.3 | Host processes + scoped connections + mod `webdock` (document, actions, lifecycle, unload; rows 90–93) | ✅ functional (pins wait for W17.2; scope table → Daemon: I77) | W17-webdock-daemon 2ce2e14 (hover state machine: with W17.4) |
| W17.4 | Shell side: `surface:` provide, indicator, strip, card, view pins (row 88); hover machine, pin edits, new tabs in the dock (K40, rows 109–111) | ✅ functional (daemon + shell; cost per K41) · UX ⏳ (niri I80, I90, I91) · host: new tabs in the dock, home/forward, retarget, I78 polish (W20-webdock-host; I97–I100 open) | W20-webdock-daemon, W20-webdock-shell |
| W17.5 | Web host on patched Quickshell: profiles, mobile/desktop, privacy + net-log test, freeze, sheets, chips (B27) | ✅ functional · UX ⏳ (I78–I80; niri) | W17-webdock-host efd2e7d + lead fix B28 |
| W17.E2E | Pins in the config → `webdock.open` → the daemon starts the host → scoped hello → page loaded; view toggle via the settings writer (undo); forged scope refused; disable stops the host | ✅ | lead `mods/webdock/test/test-real.sh`, `just webdock` |
| W17.6 | Nix: `kurashi-webdock` package apart from the base closure, HM/NixOS options, `Mod+B` | ✅ (closure check, module eval; per-key enforce I95) | W20-webdock-nix |

## Wave 18 (session 7; contract rows 98–99)
| Step | Description | Status | Branch / notes |
|---|---|---|---|
| W18.0 | Contract: peek `edge`/`y`/`h` (row 98), diff `same_value` (row 99) | ✅ | lead |
| W18.1 | Quick tiles: 160×56 contributions, wallpaper/hello as QuickTile, mock parity (I52, I50) | ✅ functional · UX ⏳ (I86: forced_by from the daemon, tile tokens) | W18-quick-tiles 069e29e |
| W18.2 | Peeks on every bar edge, fade-out, state shots, `just peek`, mods-live kinds from manifests (I67) | ✅ functional · UX ⏳ (side-bar widget layout I85; keyboard path) | W18-peeks 1559737 + lead pill-peek crop |
| W18.3 | Sysmon: main GPU, localized/version-like names, undrawn states (I65) | ✅ functional · UX ⏳ (screen reader, cgroup limits: I84) | W18-sysmon e0879c5 |
| W18.4 | Profiles page follow-ups, records editor keyboard paths, wl_keys URL characters (I64, I81) | ✅ | W18-settings 584265b + lead row 101, two editor fixes |

## Wave 19 (session 7; rows 71–72, clock schema keys)
| Step | Description | Status | Branch / notes |
|---|---|---|---|
| W19.0 | Contract: `clock.expanded.daymark` slot (row 71), `runtime.slots` `reason` + `ModCtx::slot` (row 72), schema `clock.week_start`/`week_numbers` | ✅ | lead |
| W19.1 | Bar widgets on side bars (I85) | ✅ functional · UX ⏳ (hide priority, transient-face shots) | W19-side-bars 3292585 |
| W19.2 | Weather polish without colour: hourly rain, seven days, places preview forecast, no-place reason (I82, I57) | ✅ functional · UX ⏳ (preview unverified in the sandbox, hourly overflow: I88; colours) | W19-weather 59f84b5 |
| W19.3 | Wallpaper picker polish without colour: width, output chips, overflow menu, keys (I83, I32) | ✅ functional · UX ⏳ (colours, Stage Close: design pass, row 106) | W19-wallpaper 86c0518 |
| W19.4 | Calendar: day marks, week start/numbers, slot setup states (I46, rows 71–72) | ✅ functional · UX ⏳ (I89) | W19-calendar b6bda1d; lead deadlock fix B29 |


## Session 9 — the sekai look, morphing island, phone, desk (K42–K44; `INSPIRATION.md`)
| Step | Description | Status | Branch / notes |
|---|---|---|---|
| S9.0 | Chrome axis (flat/keycap), decor recipes (`theme.decor`), palettes sekai/sekai-night, spring/icon/tonal tokens, `Block`/`Icon`, fonts in HM + dev shell, `frontend/test-look.sh` (K42) | ✅ functional · UX ✅ (lead screenshots) | lead, merged 034e70a |
| S9.1 | Primitives (Button, IconButton, Chip, Slider, ToggleSwitch, NotificationCard) and surfaces (bar groups + numbered workspaces, launcher, notification centre, session keys, lock keycap clock) in keycap chrome | ✅ functional · UX ✅ first pass | feat/m8-sekai-surfaces |
| S9.2 | Desktop widgets: keycap clock, month, now playing, weather (K43, `docs/ux/desktop.md`) | ✅ functional · UX first pass (I101) | feat/m8-sekai-surfaces |
| S9.3 | Launcher calculator, `:` emoji, `;` clipboard (cliphist); bar window list + `window.focus` (K44) | ✅ functional · UX first pass (I102, I105) | feat/m8-sekai-surfaces |
| S9.4 | Settings app: tonal selection, keycap controls, sidebar pills with icons (I51 leftovers, I104) | ✅ functional · UX first pass | feat/m8-sekai-surfaces |
| W21.1 | Island morph: one shape pill → card (Capsule springs), liquid neck (flat chrome), keycap pill, flip clock, media level bars, OSD level meter, KeyButton views, ownChrome for the phone (card `W21-island-morph`) | ✅ functional · UX ✅ first pass (morph frames `frontend/shots/island/morph-*`; I111–I115, B32) | merged 6b749d6 |
| W21.2 | Phone: `PhoneFrame`, web dock phone card + keycap strip, quick settings as a SekaiPop phone (card `W21-phone`); row 118 `svc.clock` in host scopes (lead) | ✅ functional · UX ✅ first pass (I106–I110) | merged 22967bd |
| S9.5 | Glass decor (Vitreus/pleamar), `Theme.panel` | ✅ functional · UX first pass (I114) | main |

## Session 10 — distinct looks, tasks and notes (K45, K46; user answers to session 9's open decisions)
| Step | Description | Status | Branch / notes |
|---|---|---|---|
| S10.0 | Contracts: chrome `soft`/`line` + tokens, decors `terminal`/`washi`, recipes look-only (no layout keys, test), `desk:` provide (row 120), fonts in HM + dev shell | ✅ | lead, feat/s10-contracts |
| W22.1 | Styles: Block draws four chromes, every surface per decor, keycap island card joins its bar group (I115), glass island (I114), I109, I110 (card `W22-styles`) | ✅ functional · UX ✅ first pass (`frontend/shots/look/<decor>/`; I122–I125) | merged 5b9f66b |
| W22.2 | Tasks + notes mod over Markdown (Obsidian Tasks syntax), desk cards, panel, bar widget, mock parity (card `W22-tasks`) | ✅ functional · UX ✅ first pass (`mods/tasks/shots/`; I118–I121) | merged 27afd21 |
| S10.1 | Settings: decor cards drawn from `theme.decors` (I104); launcher unit conversions (I105); bundled look+layout profiles (`profiles/`); B31 fixed (stale test) | ✅ functional · UX ✅ first pass (`settings/shots/14-palette-keyboard.png`) | merged 7efd324 |
| S10.2 | Launcher `>` commands + web search (I126), app theme export (K49: matugen-syntax templates for GTK, Qt, foot, kitty, alacritty, ghostty, niri), decor packs as files (K50), dock schema (K51), B31 + B33 test fixes | ✅ functional · UX first pass | lead, merged |
| W23.1 | Idle (ext-idle-notify: dim → lock → screens off → suspend), keep-awake, night light (wlsunset), keyboard layouts, screen recorder, screenshots; quick tiles + night page + bar chips (card `W23-system`, K47) | ✅ functional · UX ✅ first pass (`frontend/shots/power/`) | merged 0e309d2 |
| W23.2 | Polkit dialog (Quickshell PolkitAgent), rounded screen corners, lyrics mod (LRCLIB; card slot, bar widget, desk card) (card `W23-auth-media`, K47) | ✅ functional · UX ✅ first pass (`frontend/shots/polkit-*`, `mods/lyrics/shots/`) | merged |
| W24.1 | Live audio levels (cava, `svc.audio.spectrum`), cover colours (`art_colors`), Wallhaven in the wallpaper picker (card `W24-media`, K48) | ✅ functional · UX ✅ first pass (`frontend/shots/media/`) | merged 82d9c6c |
| W25.1 | 14 identity packs from shellseikatsu (palettes, decors, frames, lock backdrops; no Cyberpunk — I117) (card `W25-identity`, K50) | ✅ functional · UX ✅ first pass (`frontend/shots/look/identity-sheet.png`) | merged 71b38be |
| W24.2 | Desk edit mode (`desktop.order`), Settings section cards, theme-export status (card `W24-desk-settings`) | ✅ functional · UX ✅ first pass (`frontend/shots/desk/`, `settings/shots/28–31`) | merged |
| W25.2 | App dock: pinned + running, cycle, menu, autohide edge (card `W25-dock`, K51; +6.9 MiB USS hidden, BENCH) | ✅ functional · UX ✅ first pass (`frontend/shots/dock/`) | merged |
| W26.1 | Hyprland and Sway adapters, `AnyCompositor`, doctor names the adapter (card `W26-adapters`, K52) | ✅ functional · tests: fake sockets + real sway sandbox (`frontend/shots/sway-adapter/`) | merged |
| W26.2 | Launcher: clipboard with image thumbnails and pins, emoji grid with recents, `?` keybind cheat sheet from niri's config (card `W26-launcher`) | ✅ functional · UX ✅ first pass (`frontend/shots/launcher/w26/`) | merged |
| W27.1 | Calendar events mod: ICS files, vdirsyncer/khal folders, feeds (cached offline), `khal list`; RRULE/EXDATE/time zones (jiff); agenda in the clock card, day dots, desk card, bar widget, island face (card `W27-calendar`) | ✅ functional · UX ✅ first pass (`mods/calendar/shots/`) | merged |
| W28.1 | AI chat mod: Ollama (default), OpenAI-compatible, Anthropic; streaming, code blocks, reasoning, history; keys from secret-tool/env only (card `W28-ai`) | ✅ functional · UX ✅ first pass (`mods/ai/shots/`) | merged |
| W28.2 | greetd greeter: the lock's view, users/sessions, memory, power keys, the last user's cached look; NixOS `services.kurashi.greeter` (niri or sway) (card `W28-greeter`) | ✅ functional (fake greetd) · UX ✅ first pass (`greeter/shots/`) | merged |
| S11.0 | K53: styles ⊃ looks + palettes as files (17 looks, 19 styles, categories), reset-on-apply actions, `theme.previews`, schema v2 migration (`theme.decor` → `theme.style`), **washi by default**; every palette light + dark, light/dark the user's mode, Dark mode tile; AI: empty Ollama model = last used | ✅ functional · UX via W29-appearance | lead, feat/k53-appearance |
| W29.1 | Sidebars (K54): edge-to-edge left/right (ii style), panel/floating, sections + mod tabs, `runtime.ui.sidebar`, from-bar option (card `W29-sidebar`) | ✅ functional · UX ✅ first pass (`frontend/shots/sidebar/`) | merged |
| W29.2 | Settings › Appearance: Style · Look · Palette blocks, category chips, "differs from the style · Reset", light/dark switch; washi paper frame (card `W29-appearance`) | ✅ functional · UX ✅ first pass (`settings/shots/appearance/`) | merged |
| S12.0 | K55: light/dark modes auto (portal `color-scheme`, watched only while chosen) · wallpaper (picture's mean L*) · dark · light; a style takes the scheme over, "Back to …" (`theme.scheme.restore`); Settings line with the reason; Dark tiles show the scheme in effect. Sidebar keys `Mod+Shift+N` / `Mod+A` in the HM defaults (I154) | ✅ functional · UX first pass (Settings row + tiles) | lead, feat/k55-scheme-modes |
| W30.1 | The open island meets the bar's rule under line chrome — one continuous outline, `test-island-join.sh` pixel check (card `W30-island-line`, I155) | ✅ functional · UX ✅ (`frontend/shots/island/morph-washi-*`) | merged |
| W30.2 | The web dock as a sidebar tab/section filling the sidebar, one page per pin moved between host windows (K56, card `W30-webdock-sidebar`, I116) | ✅ functional · UX ✅ first pass (`mods/webdock/shots/sidebar-*.png`) | merged |
| S12.1 | Sidebars open without a key (K58, I154): bar end buttons (`sidebar.bar_buttons`), launcher `>` commands, Settings "Open now" + keys; `test-sidebar-panel.sh` phase 7 clicks them on top and left bars | ✅ functional · UX first pass (`frontend/shots/look/washi/bar.png`) | lead, feat/i154-sidebar-open |
| S12.2 | K59/K60 contracts and daemon: schema `theme.texture.*`, `theme.light.*`, `theme.colors.ink(_custom)`, `theme.typography.family_jp`; tokens `texture.*`/`light.*` (legibility cap, daytime sun, tile cache), `theme.texture.restore`; ink stage; wallpaper bake via the mod API's picture filter; kami palette/look/style, Kalam + Klee One; Settings material cards, light dial, ink swatches (`settings/test-texture.sh`) | ✅ functional · UX first pass (`settings/shots/appearance/texture-*`) | lead, feat/k59-texture-light |
| W31.1 | Real material tiles: eleven kinds, wrinkles, tint/plain (card `W31-texture-gen`); second pass on fabric, wool, wood, metal, paper (card `W31-texture-polish`) | ✅ functional · UX ✅ (`frontend/shots/texture/sheet.png`, `detail-*.png`) | merged |
| W31.2 | Relief shader on the shell, continuous sheet, overlay scope, pointer light, kami's sketch frame (card `W31-relief`); the tile as relief + ink maps (rows 280–281), the island card's relief (lead) | ✅ functional · UX first pass (`frontend/shots/texture/shell/`, `look/kami*`) | merged |
| W31.3 | Material `paint`: impasto oil paint with deep brush strokes over canvas (card `W31-paint`) | ✅ functional · UX ✅ (`frontend/shots/texture/detail-paint.png`) | merged |
| S12.3 | Light mode `wallpaper`: a lamp at the wallpaper's brightest region in its colour (`light.lamp`), shared by the shell's shader and the wallpaper bake; Settings words for its state | ✅ functional · UX first pass (unit-tested; no live wallpaper shot yet) | lead, feat/k59-texture-light |
| S13.0 | K61–K63 contract: schema (depth, shadows, cracks, brush, controls, sheet, wallpaper material, spotlight, beam, light colour, pen, `settings.window`), the CPU reference `shade_at`, height maps, daemon tokens, `appearance.light_colors` (row 340), wallpaper rows require the scope (341b) | ✅ functional | merged (lead) |
| S13.1 | I166: the material in the greeter (texture maps copied into the NixOS slots; greeter test with kami; nixos-eval) | ✅ functional · UX ✅ (`greeter/shots/greeter-open-kami.png`) | merged (lead) |
| W32.1 | Brush strokes, stone and glass cracks, robust heights, five-point normals (I170), parallel tiles (I171), ruled papers' fibres (I169) (card `W32-texture-gen`) | ✅ functional · UX ✅ (`frontend/shots/texture/sheet*.png`, `ui-brush.png`) | merged |
| W32.2 | Relief shader K61 (depth, shadows, lit, spotlight, light colour), the island fix (I168, the disc bug), phone ground (I172), pictures opt out (I167), carried/fixed/separate sheet, lock ground under a texture (card `W32-relief`) | ✅ functional · UX ✅ (`frontend/shots/texture/w32/`); Stage-card carried shot and light-colour shot open (I182) | merged |
| W32.3 | The pen: outline styles and fountain-pen modifiers for blocks, text and surfaces (island, bar rule, cards, sidebar, toasts) (card `W32-pen`, phases 1, 1b, 2) | ✅ functional · UX ✅ (`frontend/shots/pen/`, `pen/surfaces/`) | merged |
| W32.4 | Settings as a sheet over the desktop (K63), the wave 32 rows, pickers replace dropdowns, daemon light colours, the material and light in Settings (card `W32-settings`, phases 1, 1b, 2) | ✅ functional · UX ✅ (`settings/shots/sheet/`, `appearance/w32-*`); controls in Settings not textured | merged |
| W32.5 | The material over controls, masked on icons and glyphs; pictures registered; dock tile sheet (card `W32-controls` + follow-up, row 284) | ✅ functional · UX 🟡 (`frontend/shots/texture/controls/`; hover/press not shot — sandbox pointer cannot hover) | merged |
| W33.1 | Benches for a textured shell: `measure.py --config/--script/--max-load`, nine scenarios, `just bench-texture`, BENCH section 2026-10-22 (card `W33-bench`, I181) | ✅ functional | merged; found B36 (config reload loop, fixed), B37, B34, B35 |
| S13.2 | Lead: config watcher loop (B36), I156 scheme auto follows the day, I39 bindings offer real actions, I14, I130, I63, I124, I16, I59, I49, I187, row 340/341b/362/363, B38 origins + exclusive zones, KDE colour scheme + gsettings safety (unfilled renders held) | ✅ functional | merged (lead) |
| W34.1 | Every Stage panel grows out of its bar widget (quick, session, tray, mod panels, peeks), retargets, MorphSprings with squash & stretch (card `W34-morph-stage`; B32, I160, I161, I122, I113) | ✅ functional · UX ✅ (`frontend/shots/morph/`) | merged |
| W34.2 | The sidebars grow out of the bar and merge into it, click outside closes (card `W34-morph-sidebar`; I152) | ✅ functional · UX ✅ (`frontend/shots/sidebar/morph/`) | merged |
| W34.3 | Launcher, notification centre and toasts grow out of the island pill; toasts drip off the bar (card `W34-morph-surfaces`; I148) | ✅ functional · UX ✅ (`frontend/shots/morph/{launcher,notifications,toast}-*`) | merged; placement change: toasts/centre under the island |
| W34.4 | Apps follow the shell: gsettings (light/dark, font, icons), Qt/KDE lines, KDE colour scheme, niri shape and motion (card `W34-app-follow`; I175, I183, I184) | ✅ functional · UX 🟡 (no sandbox shots) | merged |
| W35.1 | Backlog audit (card `W35-audit`): 16 done, 1 obsolete, 29 partly; statuses fixed | ✅ | merged |
| W35.2 | Keyboard shortcuts editable in Settings, written for niri (card `W35-keys`, K64, I72) | ✅ functional · UX ✅ (`settings/shots/keys/`) | merged |
| W35.3 | Web dock polish (card `W35-webdock-polish`; I90, I98, I99, I100, I91 partly) | ✅ functional · UX 🟡 (niri not verified) | merged |
| W35.4 | Performance: popup latency, idle frames, memory (card `W35-perf`; B37, B34, B35, I93) | ✅ popup 13.7 ms, per output +0.4 MiB · 🟡 PSS 154 MiB (I194), minute flip (I193) | merged |
| W36.1 | Every extended surface on MorphSprings; async Stage views; polkit steps aside (card `W36-motion`; I190, I192, I128) | ✅ functional · UX ✅ (`frontend/shots/morph/`; I199 open) | merged |
| W36.2 | Window list, urgent, side-bar chips, dock reorder (card `W36-bar`; I102, I131, I137) | ✅ functional · UX ✅ (`frontend/shots/tasks/`, dock shots; I197 open) | merged |
| W36.3 | Supervisor waits for bus names, island system events, Settings by page, free lists (card `W36-core`; K65; I17, I18, I40, I54) | ✅ functional · UX ✅ (`settings/shots/freelist-*`) | merged |
| W36.4 | Desk cards: hide, titles, order (card `W36-desk`; I136, I119) | ✅ functional · UX ✅ (`frontend/shots/desk/`; I196 open) | merged |
| W37.1 | The material in ghostty: a generated custom shader (card `W37-ghostty`; I174) | ✅ functional · UX ✅ (`tools/shots/ghostty/`; GPU cost unmeasured, I202) | merged |
| W37.2 | Daemon follow-ups: island face, forced services, polkit refusal, launcher icons, Settings links, no-bus wait (card `W37-daemon`; K66; I198, I200) | ✅ functional · UX ✅ (`shots/launcher/w26/icons-*`) | merged |
| W37.3 | Calendar: widget opens the agenda, event details, the agenda's day (card `W37-calendar`; K66; I140) | ✅ functional · UX 🟡 (media-current click unshot, I203) | merged |
| W37.4 | Quick settings: tile tokens, right-click → page, focus, lighter panel (card `W37-quick`; K66; I86) | ✅ functional · UX ✅ (`frontend/shots/quick-sections/`; I204 open) | merged |
| W38.1 | Drop shadows you can set; shadows that follow the light (card `W38-shadows`; K67; I173b) | ✅ functional · UX ✅ (`frontend/shots/shadows/`; I206 open) | merged |
| W38.2 | Keys follow-ups: shortcut control, mock svc.keys, overlay titles, Sway/Hyprland binds (card `W38-keys`; I189) | ✅ functional · UX 🟡 (some states unshot, I208) | merged |
| W38.3 | Web dock follow-ups: forced_by from the store, inert reason, nested-niri checks (card `W38-webdock`; I191) | ✅ functional · UX 🟡 (niri unverified, I207) | merged |
| W38.4 | Polish: clock grid, calendar fallback, desk Return, side-bar toasts, DND live (card `W38-polish`; I203, I196, I201, I205) | ✅ functional · UX ✅ (`mods/calendar/shots/clock-*`, side-bar toast shots) | merged |
| W39.1 | Every surface follows the shadow vector (card `W39-shadows2`; I206) | ✅ functional · UX ✅ (`frontend/shots/shadows/surf2-*`; I210 open) | merged |
| W39.2 | A lighter Block, idle windows, icon font subset, badge contrast (card `W39-block`; I199, I204, I194) | ✅ Block −20–40 µs, pixel-identical; font subset built, not yet installed (W41) · PSS unchanged | merged |
| W39.3 | Minute flip capped at 300 ms; split memory budgets (lead; K68; I193, I194) | ✅ | merged |
| W40.1 | `island.main.faces` restricts (card `W40-faces`; K68; I209) | ✅ functional · UX 🟡 (faces control unshot, I212) | merged |
| W41.1 | Icon subset installed, full-family fallback, washi grain memo (card `W41-icons`; K69; I194, I199) | ✅ identity 0 strong px · quick card 22 ms · PSS @1 152.4 MiB (budget 150 ✗, I194) | merged |
| W42.1 | Island faces follow-ups: dropped card closes, fallback face, profiles keep user values (card `W42-faces2`; K68; I212) | ✅ functional · UX 🟡 (Settings states partly shot, I215) | merged |
| W42.2 | The last straight-down shadows: phone frame, web host key and card, Settings button; inert reason per chrome (card `W42-shadows3` + lead; K67; I206, I210) | ✅ functional · UX ✅ (shots in `frontend/shots/shadows/w42-*`) | merged |
| W42.3 | The bare shell under 150 MiB: two jemalloc arenas, image plugins filtered (card `W42-memory`; K70; I194) | ✅ PSS @1 110.4/107.1 (pairs −16) · popup/launcher unchanged · idle 0 | merged |
| W42.4 | A lighter QuickTile (one hit area, lazy chevron/rings), lazy snes frame, tile bench (card `W42-tiles`; I211) | ✅ identity 0 strong px · snes −35 %/Block · washi card 21 ms (≤ 18 ✗, I218) | merged |
| W43.0 | Layout contract: K71–K73, briefs frame/layout/edge-modules/timer, `runtime.layout` (PROTOCOL §3.1, fixture, mock), `ShellLayout.qml` (lead) | ✅ | `feat/w43-layout-contract` |
| W43.1 | Schema v3 + migration, layout step (`kurashi-layout`), `runtime.layout`, `modules`, `layout.toggle`/`layout.bar.move`, `act --list` (card `W43-layout`; K71) | ✅ functional (migration goldens, fixture byte-equal) · UX n/a (shell unchanged; Settings › Layout page generated) | merged |
| W43.2 | Screen frame, the bar as its band, floating bar geometry (card `W43-frame`; K71; `docs/ux/frame.md`) | ✅ functional (sway + nested niri) · UX ✅ (`frontend/shots/frame/`; fullscreen I237, budget I238) | merged |
| W43.3 | Timer and pomodoro mod, every K72 variant (card `W43-timer`; K73; row 500 ungated jobs) | ✅ functional · UX ✅ (`mods/timer/shots/`; edge-module glance waits for W44; I231–I236) | merged |
| W44.0 | Shared hover strip per edge: EdgeStrips, EdgeReveal, EdgeStripHost (lead; K71) | ✅ | merged |
| W44.1 | Bars on every edge from zones; floating pill; hover/empty-desktop/hidden; the docked bar carries its frame strip (card `W44-bar`; K71, K72; rows 490, 492) | ✅ functional · UX ✅ (`frontend/shots/bars/`; Stage under a floating bar: W45.1; I245–I248, I250, I254) | merged |
| W44.2 | Dock and sidebars in every draw mode; sidebars slide, resize, open on hover, pin; desk on both sides (card `W44-surfaces`; K71; row 486) | ✅ functional · UX 🟡 (`frontend/shots/{dock,sidebar,desk}/`; joined dock's paper, openings: W45.1; row 522 = I253; I249) | merged |
| W44.3 | Settings › Layout: edges diagram, zone lists, move bar, honest auto/inert, empty-bar warning (card `W44-settings`; K71, K72) | ✅ functional · UX ✅ (`settings/shots/layout/`; I242–I244, I251, I252) | merged |
| W44.4 | Daemon follow-ups: `layout.bar.move` keeps the destination's modules; docked-bar holder, side-bar span, mock `layout.toggle`, bar/dock keys, the `"*"` alias (lead; rows 510, 511, 513, 520, 523, 530, 531) | ✅ | merged |
| W45.1 | W44 review items: Stage under any bar, one reveal model, holders, openings, the joined dock's paper (card `W44-follow`; rows 512, 521, 524, 525) | ✅ functional · UX ✅ (`frontend/shots/{bars,dock/layout/washi-paper,sidebar}/`; I265–I267) | merged |
| W45.2 | Edge modules, the standalone island, the clock on the full variant table (card `W45-edge`; K71, K72; row 514; I223) | ✅ functional · UX 🟡 (`frontend/shots/edge-modules/`; cards from edge modules and the standalone island do not morph, clock peek not served: I256–I261) | merged |
| S15.1 | Frame under a hover bar: the band stays, the fillets/arcs/rules follow a sliding bar on every edge, columns follow it; screen corners on the overlay layer; cards keep clear of the bands (lead, no subagents; user report) | ✅ functional (test-frame `hover` scene) · UX 🟡 (sandbox shots; live niri check pending, I219) | merged |
| S15.2 | One corner radius, concentric (schema v4, `theme.shape.radius`, `layout.frame.radius` derived) and the expressive motion profile (Caelestia's curves; Glide, MorphSprings, sidebar) — K74 | ✅ functional (`just check`, migration test) · UX 🟡 (nested controls I269, island/fades I273) | merged |
| S16.1 | Screen corners follow the radius by default, with a toggle (schema v5, `theme.shape.screen_corners_follow`, `runtime.layout.screen_radius`, migration `v4_to_v5`) — K74 | ✅ functional (`just check`; frame, polkit, dock, bars, edge, stage, sidebars, settings green; modqml's mod-panel step fails on main too, I274) · UX ✅ | merged |
| S16.2 | The user's live check (I276–I281): blur follows the material and the shapes, popups are their origin's sheet, moving columns/dock read as at rest, click-away closes, unbuilt mods are not offered, the seasons have colours — K75 | ✅ functional (`just check`; stage, quick-sections, dock, sidebars, bars, edge, frame, polkit, island-join, settings green; tray-bt's Bluetooth step fails on main too, I287) · UX 🟡 (squircle open; blur pixels and the sidebar band need the user's niri) | merged |
| S16.3 | Squircle corners, nested (concentric) corners, the top dock, sidebar layouts per side, palette-only styles become palettes (schema v6), I242/I244/I259 — K75 | ✅ functional (`just check`; stage, dock, sidebars, sidebar-panel, bars, edge, frame, polkit, island-join, settings, quick-sections green) · UX 🟡 (user review on niri) | merged |
| S17.1 | Faster builds: crane deps cache, Rust from Rust sources, data copied next to wrappers that set `KURASHI_DATA_DIR` at run time, tests as `checks.tests`; README "Iterating" — K76 (I290–I293) | ✅ functional (`just check` 1244 tests; `checks.tests` 1244; hm/webdock/greeter evals, webdock-closure, `nix run .#sandbox` green; wrapped kurashid without the variable finds its data) · QML/string rebuild ~5 s (was ~45 min), Rust ~5 min | merged |
| S17.2 | The user's niri review (I295–I303): blur follows the drawn shape (morphs, peeks, dock and sidebar slides, popups), the dock's overshoot stays joined, the frame's rule meets bars' outlines and joined fillets, schema v7 (Solid/Translucent + blur, squircle curve, frame outline, hover sidebars keep space while out; card W54), idle fixes (zones as ints, pen repaints on content) — K77 | ✅ functional (`just suites` merge set green, frame alone green incl. idle; settings on niri; I298 not reproduced) · UX 🟡 (verified on nested niri; the user's niri session pending) | merged |
| S17.3 | Test workflow: niri is the lead platform (`tools/bench/niri-sandbox.sh`), parallel suites (`just suites`, `--changed`, a failure re-run alone); card W55 for the suites themselves (I307) | ✅ (merge set 28 min wall vs ~81 serial) | merged |
| S17.4 | Outlines in general: `theme.outline_ink` (outline/text/accent) and `pen.line = sketch` (kami: text ink, sketched — frame, island, cards, sidebars); Settings on the shell's Theme (Caelestia-like opening, kinetic scrolling + scrollbar, framed navigation); sketch fix (no one-sided drift across a join, open ends stop, one-path light pass) | ✅ functional (`just check` 1254; suites merge set green but sidebars' kami first-open timing (I315, residual) and settings/test-sheet's spotlight (I314, main too)) · UX 🟡 (niri: kami fillet join clean; the user's review pending) | merged |
| S18.1 | Bugs: I305 (the strip's rule breaks under shadowed groups and the island pill), I306 (the mock's theme carries the real token set); I309 not reproduced on niri; the sketch's join/cost fix (S17.4) | ✅ functional (suites alone green; `just check` 1256) · UX 🟡 (niri shots; the user's review pending) | merged |
| S18.2 | W56 corners: `RoundBox` (squircle on the Stage cards, phone, dock tooltip, notification/desk cards, Settings' controls), relief.frag's superellipse box, SquircleRect's centred border stroke; I269 concentric notification cards, desk/media art | ✅ functional · UX 🟡 (niri shots at curve 1; Stage card views' nested radii left) | merged |
| S18.3 | W58 pointer light: `svc.pointer` (ext-image-copy-capture cursor sessions, refcounted), Light prefers it, the surfaces' fallback with Settings' reason; niri main via `programs.kurashi.pointerLight.enable` — K79 | ✅ functional (niri main end to end; 26.04 fallback; module evaluates on/off) · UX 🟡 (effects sheet I312 later) | merged |
| S18.4 | W57 elevation slices 1–2: schema (mode auto/off/static/follow, strength, follow the pointer), tokens (`elevation.dir` away from the light), `Elevation.qml` on the sidebar column, Stage card, notification centre, floating dock, launcher card, polkit; Settings preview — K78 | ✅ functional (suites green bar I315 under load; `just check` 1256) · UX 🟡 (niri shots; bars/frame band, launcher morph, toasts, idle bench left) | merged |
| S18.5 | W53 styles: brief `docs/ux/styles.md`, user decisions K80 (+ the system grows per style, layout presets, start button, cursor personality off by default), K81 (additive decor keys, hosts, washi's paper) | ✅ functional (every family merged, `test-styles.sh` on niri) · UX 🟡 (the user's look per family; BACKLOG I324–I333) | merged |
| S18.5a | W53.0a/0b system: slots + `[decor]` + roles, `bevel` chrome, hosts (Title, Start, Tray, Menu, Scroll, Tooltip), FocusRing styles, pixel type, `stepped` motion, lock faces + greeter, sound cues (`svc.sound`), cursor personality (`svc.cursor`, trail/sparkles/ring, off by default), `test-styles.sh` | ✅ functional · UX ✅ (lead review on niri) | merged 875eeecf, 0f0795d5/61b99e6d |
| S18.5b | W53.1 win95 (bevel, caption, start button + Classic start menu, tray well, 98 lock) and the W53 integration (hosts in every caller, CONTRACT-CHANGE 559–599) | ✅ functional · UX ✅ (lead review) | merged d7ee9177, 418a7691 |
| S18.5c | W53.2 luna/aero (XP blue taskbar and Start, 7 glass, balloons, gloss buttons) · W53.3 fluent (Windows 11: centred taskbar, flyouts, Fluent tiles, corner toasts) | ✅ functional · UX ✅ (handed back once each) | merged 2d82aaeb, 421a28d8 |
| S18.5d | W53.4 aqua/vibrancy (Aqua pinstripes, gel buttons, Apple menu, dock with reflection; Big Sur vibrancy) — Elevation knocks out under translucent fills | ✅ functional · UX ✅ (handed back once) | merged b0978f4f |
| S18.5e | W53.5 snes/ps2 (pixel scale, banded fills, SNES menus with a hand, PS2 glow towers) · W53.6 kawaii/yorha/souls/hallownest (pastel OS, YoRHa UI, bonfire and hollow lock faces, Veil start skin) | ✅ functional · UX ✅ (handed back once each) | merged 25d896ee, bca78169 |
| S18.5f | W53.7 washi/kami/sekai (ruled ink menus, paper grain, brush focus, bleed motion; notebook lock; keycap lock) · W53.8 kanso/material/glass/terminal (kanso identical; Material 3 + Android QS; terminal TUI, tty lock, phosphor palettes) | ✅ functional · UX ✅ (lead review on niri) | merged 65153590 |
| S18.8 | K82 depth across the sheet (band and docked bars cast into the hole, floating bars, desk cards, blocks, icons), one light (held lamps are point lights), per-style elevation; strip-chrome island join (I337); concentric floating sidebar (I341); washi paper on the wallpaper (I339); niri non-xray blur rule + desk blur (I322); fluent caption part (I325) | ✅ functional (just check; niri live on the user's DP-2 + nested niri) · UX 🟡 (the user's verdict, I336) | branch feat/s18-depth-and-joins |
| S18.9 | I340 cards open under the pressed module or at the bar's centre (`bar.popups`, `bar.popups_other`) | ✅ functional (nested niri: module, centre, exception) · UX 🟡 | branch feat/s18-depth-and-joins |
| S18.10 | Family gaps: scroll bars + frames on every list and card, ProgressLine (M3), menu label marks, desk side, fluent flyout blur; wtype guard (I331); test-styles settle points (I333) | ✅ functional · UX 🟡 (I336) | branch feat/s18-depth-and-joins |
| S18.7 | I309 (the card's blur stops at the bar's foot), I296 (the sidebar's blur cut as the column is drawn); I298 not reproduced (driver?) | ✅ functional (niri repro + fix) · UX 🟡 (the user's niri) | merged |
| S18.6 | W55 faster suites (agent): `frontend/test-lib.sh` condition waits (log line, command, still screen, frontend drawn, commits quiet; each capped at the old sleep), motion off where not under test, frame idle without the minute wait, `KURASHI_SB_PREFIX` + a per-run prefix in the runner (I319) | ✅ (all 42 first pass 10138 → 8770 s under load; merge set green; no assert removed — the lead diffed `fail`/`check` lines) · fewer restarts not done (I321) | merged |
| S19.1 | W59 motion engine — plan: brief `docs/ux/motion-engine.md`, K83 (the user's D1–D4), cards `docs/tasks/W59*.md` (W59.0 contract … W59.9 profiles/niri/bench), BACKLOG I346–I350 | 📝 planned (no code) · UX brief ✅ | branch feat/s19-motion-engine |
| S19.2 | W59.0 motion contract (lead): `kurashi-motion` crate with the curve grammar (presets incl. snap/drop/paper/fluid/pudding, CSS/Hyprland/easings.net input), `theme.motion` page (profile id, timing curves + durations, forms per surface, island follow, choreography, accents, windows), value type `curve`, reduce motion → `reduced`, choice sources `motion.profiles`/`motion.forms`, en/ja i18n, `.vert` shader builds, PROTOCOL tokens | ✅ functional (`just check`) · UX — (no UI yet) | branch feat/w59-motion-engine |
| S19.3 | W59.1 daemon (packs, springs, forms meta, resolution; 15 look packs bit-exact), lead inert pass + profile_curve, W59.6 Settings Motion page (gallery, curve editor, glyphs, forms table, provenance, sentinel pickers) | ✅ functional (cargo tests, `settings/test.sh` on niri) · UX 🟡 (lead-reviewed twice; preview waits for W59.2; the user's look) | branch feat/w59-motion-engine |
| S19.4 | W59.2 frontend motion runtime: curves.js (cubic, closed-form spring, steps, K42 spring_q bit-exact), Driver, FormHost (+ today's forms as TransformForms), Accents, Stagger, KURASHI_MOTION_SCRUB; Glide/MorphSprings/Entrance on it; test-motion.sh | ✅ functional (test-motion on niri, both token paths; scrub at p=1 = rest; idle 0) · UX = today's (unchanged) | branch feat/w59-motion-engine |
| S19.5 | W59.4 sheet forms: SheetForm (one layer only while moving, hinge frame, perspective, K82-light shading, solid translucent fill), origami fold (1/2 axes), roll + scroll, book, crumple; sheet harness + suite; lead: FormHost relays the sheet handover (row 656) | ✅ functional (harness on niri; test-motion green) · UX 🟡 (lead-reviewed: strong; crumple mid-frames read as cloth — tune in W59.9; real surfaces after W59.3) | branch feat/w59-motion-engine |
| S19.6 | W59.7 recipes: `[recipes.<id>]` tracks (15 props, rest rule, 23 diagnostics, auto vestibular), `motion.recipe.<id>`, offered as forms, Recipe.qml (one matrix, clips/blur only away from rest), Settings "Your animations" with preview; brief §5 reference + 3 examples; test-recipes in the merge set | ✅ functional (crate tests, test-recipes, settings test, nix build) · UX 🟡 (lead-reviewed) | branch feat/w59-motion-engine |
| S19.7 | W59.5 genie (macOS two phases into the pressed module), crt (dot → line → tube picture, flash-safe by test), drop (ink bead falls, refracting ripple reveals the card) — sheet forms; liquid drafted (waits for W59.3) | ✅ functional (sheet suite incl. 1.5×, crate tests) · UX 🟡 (lead-reviewed: convincing; timings for W59.9) | branch feat/w59-motion-engine |
| S19.8 | W59.8a fan (sensu: ribs open about the pivot, pleated light) and noren (staggered curtain strips, damped sway) | ✅ functional (sheet suite, niri washi/sekai light/dark, 1.5× on sway) · UX 🟡 (lead-reviewed) | branch feat/w59-motion-engine |
| S19.9 | W59.8b pixelate (32→1 device-px blocks), glitch (slices + RGB split, flash-safe, ~2 Hz re-roll), dissolve (burn away with ember edge); lead: glitch rate to the brief, dissolve specks clamped | ✅ functional (sheet suite; glitch flash 0.003) · UX 🟡 (lead-reviewed) | branch feat/w59-motion-engine |
| S19.10 | W59.3 surfaces: SurfaceForm/FormHost per card surface, expand/iris/stamp/outline (ShapeForm, FormMask), sheet handover on the surfaces, Drivers for every non-morph reveal; lead: merged with W59.5/W59.8 | ✅ functional (just check; test-motion matrix; sheet suite) · UX 🟡 (gaps → W59.9a: liquid, toast/dock/sidebar, press point, landing seams) | branch feat/w59-motion-engine |
| S19.11 | W59.6b Settings live preview (sticky stage, a sample card per surface class in the shell's FormHost, speed, scrub, compare, plays once per change) + gallery thumbnail; lead: D4 defaults, niri windows follow, motion.pack.open, pack reload | ✅ functional (settings/test.sh green; crate tests) · UX 🟡 | branch feat/w59-motion-engine |
| S19.12 | W59.9a liquid, shape forms on toast/dock/sidebar, iris press point, seamless sheet landings (SheetRest); sidebar USS leak and false warnings fixed | ✅ functional (just check; test-motion matrix; suites except two test fixes, done) · UX 🟡 | branch feat/w59-motion-engine |
| S19.13 | W59.9 finish: `just check` + `just suites` green (13/13; icon list regenerated, the sidebar slide part pins `slide` since kami opens with origami), README motion previews (18 forms on the session menu, every frame reviewed for personal data; sidebar/toast previews deferred: I364, I365), PR to `main` | ✅ functional · UX 🟡 (user verdicts on origami, phosphor, genie still open) | branch feat/w59-motion-engine → PR |
| S20.1 | App templates (K49 amendment 2): zellij, fzf (noren), Neovim, Helix, Zed, Firefox, Zen, Vesktop, Spicetify, Obsidian, Hyprland, MangoWM, sway; switches window frame, see-through unfocused windows (+ opacity), window animations, titlebars | ✅ functional (render + niri/Hyprland/mango/nvim checkers) · UX 🟡 (no brief; I354 hints) | `feat/s19-app-templates` |
| S20.3 | W62: texture kind `display` (a screen's pixel grid, after the YoRHa wallpaper): 4 px pitch, 1 px ink gaps capped for 4.5:1, ghostty recipe | ✅ functional · UX ✅ (lead reviewed niri shots vs the reference) | `feat/s20-display-texture` (Haiku) |
| S20.2 | K84: both sidebars offer every section, sidebar pin, "Quick settings opens the right sidebar" + bar-button switches, desk columns pickable in Settings (`desktop.cards`) | ✅ functional (just check, suites) · UX 🟡 (niri shots) | `feat/s20-quick-wins` |
| S20.4 | K85: launcher button logo (look mark · OS logo tinted by the look · own image), PS2 look's Towers mark, `os.logo` token | ✅ functional (tests) · UX 🟡 (niri shots) | `feat/s20-quick-wins` |
| S21.1 | K86 motion polish (the user's eight points): every form but liquid on every surface, a form's pace (drop 1.9×, genie 1.5× …), the stutter after a form lands (MorphSprings' stale travel) and the launcher's first-frame flash fixed, sheet closes keep their content, three tiers on the Motion page (profiles · animation style + timing preset · advanced curves) with a nav icon, each style's own animation (YoRHa pixelate, aqua genie, souls dissolve …), the speed in the preview, genie's shadow follows the pour, the raindrop's new story (gather, bulge, accelerating fall, ripple), maximize on the profile's curve | ✅ functional (just check, just suites) · UX 🟡 (niri shots by the lead; user verdict on the raindrop open; I385–I389) | `feat/s21-motion-polish` |
| S21.2 | W64: every form on the dock (sheet forms via FormHost + SheetRest; genie pours from its edge), the bar's hover / empty-desktop reveal through SurfaceForm `bar` (role fast), the web dock's overlay card and panels through FormHost `panel` from their strip tile (host links to `components/motion`, `shaders`); new `frontend/test-motion-hosts.sh` (landings, reversal, USS over 20 cycles, idle) | ✅ functional (test-motion-hosts, dock, bars, webdock) · UX 🟡 (niri frame sheets washi/aqua/kami × 5 forms reviewed by the lead; I390–I395) | `w64-motion-hosts` (Opus) → `feat/s21-motion-polish` |
| S22.1 | Kinetic wheel: `ev.phase` tells a wheel from a touchpad under Qt 6.12 (B42), shared and on every vertical scroller (I396) | ✅ functional · UX: launcher seen on niri, the rest by suites; real mouse and touchpad open | feat/s22-kinetic-wheel |
| S22.2 | Dynamic Media Color (K87): the track's colours as the theme's last stage, for the shell and apps; fade, colour wheel (short, long), at once; `frontend/test-dynamic-media.sh` | ✅ functional · UX: prototype accepted by the user on their live shell, the real one seen on nested niri; apps not yet judged (I399) | feat/s22-media-theme |
| S22.3 | Sandbox cleanup (I375): a green `just suites` clears its own, `sandbox.sh start` clears those a day old | ✅ | feat/s22-media-theme |
| S22.4 | Wallpaper Color Grade (K88): a baked 3D LUT on any theme change, modes auto, match, balance, gradient, palette; Spotify covers get colours (B44); `frontend/test-wallpaper-grade.sh` | ✅ functional · UX: prototype accepted by the user on their live shell, the real one to be judged after install | feat/s22-wallpaper-grade |
| S23.1 | Bumped lock: dev shell on Qt 6.12 / Quickshell 0.3.2 (I397); Hyprland 0.57 counts as no checker, mango 0.18's keywords, new clippy lints (B43; Lua output deferred by the user) | ✅ | feat/s23-quick-wins |
| S23.2 | The dock's material survives a reveal: `StillCopy`, TileSheet fills on a map (I298, K89), fixed on the user's live session | ✅ functional · ✅ UX (live) | feat/s23-quick-wins |
| S23.3 | `theme.colors.media.apps`: Dynamic Media Color for the shell alone (I399) | ✅ functional · 🟡 UX (user to judge) | feat/s23-quick-wins |
| S23.4 | Reduced motion fades the dock and bar (I390); maximize keeps the card (I386); a hidden bar stays hidden at start (I393); form latch (I392); Qt 6.12 binding loops | ✅ functional · 🟡 UX (user to judge) | feat/s23-quick-wins |
| S23.5 | Suites outside the merge set (I395): peek, pen, morph green; texture and webdock test-dock still have open checks (I403–I405) | 🟡 | feat/s23-quick-wins |
| S23.6 | `launcher.place`: by key in the middle, by click at the button, or the island, or a fixed place (I407); every bar and frame module's right-click menu with its own options; options for the workspaces and the window list (I408, K90) | ✅ functional · 🟡 UX (user to judge on their session; the island's menu open) |
| S23.7 | The shell's forms on niri's windows: `theme.motion.windows = forms`, every form as a generated custom shader (I410, K91). Functional: done, on nested niri. UX: reviewed on contact sheets of every form. | done |
| S23.8 | The island's right-click menu lists and takes back the pin, its options and faces; the pin moved to the middle click (I408). Hover previews: last-seen stills in the Stage's peek (I284, I285, K92). Functional: done, on nested niri. UX: reviewed on niri; a round not measured on a GPU (I414). | done |
| S23.9 | The font mix (I176, K93): one generated font mixing any fonts per letter; preset, count, list; a Fonts page with the comparison. Functional: done, on nested niri. UX: reviewed on niri on kami. | done |
| S23.10 | The handwriting mod (I415, K94): draw a font letter by letter in versions, make fonts, use them in Font Mix. Functional: prototype, on nested niri. UX: reviewed on niri on kami. | prototype |
| S24.1 | A user's recipes on niri's windows, shaders generated from their tracks (I418, K95). Functional: done, on nested niri. UX: reviewed on a contact sheet of five recipes | ✅ functional · 🟡 UX (user to judge) | feat/s24-recipe-shaders |
| S24.2 | Window frame colour (I423): Accent, Shell outline or a palette role on niri, Hyprland, MangoWM, sway | ✅ functional · 🟡 UX (user to judge) | feat/s24-frame-colour |
| S24.3 | Corners that match, a surface's own (I426, K96): the hole's radius is the radius; concentric outward | ✅ functional · 🟡 UX (user to judge) | feat/s24-surface-radii |
| S24.4 | The sheet's shadow: Automatic, Follow, Static, Inward, Off; the band and joined dock cast (I427, K97) | ✅ functional · 🟡 UX (user to judge) | feat/s24-sheet-shadows |
| S24.5 | What opens at a bar in dynamic stands on it and merges near a corner (I428, K98) | ✅ functional · 🟡 UX (user to judge) | feat/s24-popover-joins |
| S24.6 | Terminals: a switch; Ghostty's shader, Kitty's and WezTerm's tile, colours for Rio, Alacritty, Foot, Ratty; Settings says which (I420, K99) | ✅ functional · 🟡 UX (user to judge) | feat/s24-terminals |
| S24.7 | Zen and Firefox: profiles from their ini, Link, Zen's layers, translucency toggles; no live colours (I422, K100) | ✅ functional · 🟡 UX (user's profile untested) | feat/s24-zen |
| S24.8 | Web dock host starts again: broken by RoundBox in the shared PhoneFrame since 2026-10-29; `test-real` joins the merge set | ✅ functional · 🟡 UX (user to judge on their pins) | fix/s25-webdock-host |
| S24.8b | A handwritten font can't crash the shell: simple outlines, old fonts made again (I439, K103) | ✅ functional · 🟡 UX (user to judge the letters' look) | fix/s25-hand-outlines |
| S24.9 | High strength and translucent cards: no column, no step, no cut-off, no line on the connecting edge (I435) | ✅ functional · 🟡 UX (user to judge) | fix/s25-sheet-artifacts |
| S24.10 | The light across monitors: one lamp, on the pointer's monitor or on all of them (I436, K101) | ✅ functional · 🟡 UX (user to judge) | feat/s25-light-outputs |
| S24.11 | Zen: another stylesheet in a linked profile is named and can be turned off; Zen's grey no longer dims the colour (I437) | ✅ functional · 🟡 UX (user's profile takes the click) | fix/s25-zen-other-imports |
| S24.12 | Handwriting: options, Open in Settings and the launcher, a widget, where the panel opens (I438, K102) | ✅ functional · 🟡 UX (user to judge) | feat/s25-handwriting |
| S24.13 | The shell's monospaced font for terminals and the desktop, opt-in (I441, K104) | ✅ functional · 🟡 UX (user to judge Monaspace Radon) | feat/s25-terminal-fonts |
| S24.14 | Zen's tile strength and the switches' reason under translucency (I445) | ✅ functional · 🟡 UX (user to judge after a restart of Zen) | main |
| S24.15 | Fonts in apps: the shell's font and monospaced font everywhere they can go; Websites too (I447, K105) | ✅ functional · 🟡 UX (user to judge) | main |
| S26.1 | Common palettes with their variants and the authors' terminal colours; palettes by category (I451, I452, K106) | ✅ functional · 🟡 UX (user to judge the list) | feat/s26-extraction |
| S26.2 | Wallpaper extraction modes: Tone-matched, Vibrant, Prominent, Mixed; colours spread over the controls (I455, K107) | ✅ functional · ✅ UX (live, iterated with the user) | feat/s26-extraction |
| S26.3 | Chrome fill: neutral or strong colour; apps follow (I456, I459, K108) | ✅ functional · ✅ UX (live) | feat/s26-extraction |
| S26.4 | The chrome's gradient as one sheet: linear, radial, watercolour, the wallpaper under it; auto angle (I460, K109) | ✅ functional · 🟡 UX (floating pill / translucent dock not washed) | feat/s26-extraction |
| S26.5 | App icons and the launcher logo in the theme's colours (K110) | ✅ functional · 🟡 UX (user to judge) | feat/s26-extraction |
| S26.6 | Settings: the pen, the wash, a sticky page header (K111) | ✅ functional · 🟡 UX (user to judge) | feat/s26-extraction |
| S26.7 | Sidebar keeps its page; a pin per output (B46, B47, W65) | ✅ functional · ✅ UX | main |
| S26.8 | Bar fit: no overlap, overflow, icon polish (B48, W66, K112) | ✅ functional · 🟡 UX (user to judge; side bars partly, B51) | fix/s26-bar-fit |
| S26.9 | OpenDyslexic among the shipped fonts | ✅ | feat/s26-extraction |
| S27.1 | Icon tint keeps an icon's drawing; launcher rows and notifications tinted (K110 rework) | ✅ functional · ✅ UX (user, live) · B62 not seen | feat/s27-icon-tint |
| S27.2 | Open on hover, a module's own choice; every bar peek joins the bar (I457, I458, K113) | ✅ functional · 🟡 UX (timings and join seen live; the menu row and the launcher on hover to judge) | feat/s27-bar-hover |
| S27.3 | Paint forms: splat, brush, snake (I467, K114) | ✅ functional · 🟡 UX (stills judged; the user has not seen them move) | feat/s27-paint-forms |
| S27.5 | Glow chrome (I471a, K116) | ✅ functional · 🟡 UX (seen on nested niri; the user judges) | feat/s27-chrome-glow |
| S27.6 | Tray icons inside their outline on a thin bar (B61, partly) | ✅ · ✅ UX (seen live) | fix/s27-tray-size |
| S27.7 | Every colour change fades (I472 step 1, K117) | ✅ functional · 🟡 UX (a burst on nested niri; no suite) | feat/s27-colour-blend |
| S27.8 | Settings: a page's sections in the sidebar (I464 step 1) | ✅ functional · 🟡 UX (seen on nested niri; no suite step; `settings/test.sh` K2 and K13 are red on this branch and on #36, fixed in `feat/s27-control-modules`) | feat/s27-settings-sections |
| S27.9 | Posted desktop cards: pin or tape (I471c, K118) | ✅ functional · 🟡 UX (seen on nested niri; the user judges) | feat/s27-desktop-posted |
| S27.10 | Your own palettes: files, editor, colour picker, live draft (I453, K119, W68) | ✅ functional · 🟡 UX (the agent's niri shots reviewed; the user judges; rows 696–701 open) | feat/s27-custom-palettes (#29) |
| S27.12 | Control centre as modules: controls as types, eleven bar modules, `quick.tiles` + edit mode, card or phone (I469, K121, W70) | ✅ functional (stages a to d; mods' tiles open, row 711) · 🟡 UX (the agent's niri shots reviewed; drag and keyboard on the bar not in a suite, B74; the user judges) | feat/s27-control-modules |
| S27.11 | Web dock page styles: notebook, phone to tablet, plain (I468, K120, W69) | ✅ functional · 🟡 UX (the agent's niri shots reviewed; nine choices for the user) | feat/s27-webdock-styles (#37) |
| S27.13 | Terminals keep their own palette: a published theme verbatim for terminals and their tools (I454, K123) | ✅ functional · 🟡 UX (a real Foot on nested niri, dark; the user has not seen it; no Settings suite step) | feat/s27-real-palettes |
| S27.15 | Painted and Ripped paper chromes, `theme.edge` (I471b/d, I477, K124) | ✅ functional · 🟡 UX (judged live by the user, painted light, ripped light and dark; toasts, menus, lock screen, budget open) | feat/s27-paint-ripped |
| S27.16 | Settings: the sidebar scrolls, sections by the page's arrow, scroll resistance out of a lone section (I479) | ✅ functional · 🟡 UX (the arrow and the list seen on nested niri; the resistance by suite and a traced notch; the user has not tried it) | feat/s27-settings-sections-2 |
| S27.14 | Control centre round two: every control opens a card, glances with values, one sound module, levels and session as tiles, the phone advanced, the recorder, the sidebar follows the tiles (I475, W71) | ✅ functional (but row 718) · 🟡 UX (the agent's niri shots reviewed; two of the user's review points not reproduced, B82; the user judges) | feat/s27-control-round-two |
| S28.1 | PR #50 completed: the idle redraw (a pen settle timer started for unchanged lines), B93, the four red suites | ✅ functional | feat/s27-motion-webdock |
| S28.2 | Surfaces without a line under flat chrome and frame outline off (K127) | ✅ functional (`test-outline`) · 🟡 UX (niri, dark and light; the user has not seen it) | feat/s28-expressive |
| S28.3 | Control faces for the shell and Settings, `theme.slider` / `theme.toggle`, picture pickers incl. Chrome (K128) | ✅ functional · 🟡 UX (every face seen in Settings on niri; states by hand; I484) | feat/s28-expressive |
| S28.4 | Connections: `theme.join`, `theme.join_corner` (K129, I270) | ✅ functional · 🟡 UX (corners and the floating card seen on niri; I483) | feat/s28-expressive |
| S28.5 | Cards follow the pointer across screens, `bar.popups_follow` (K130) | ✅ functional (`test-follow`, sway, two outputs) · 🟡 UX (not seen on two real monitors; B97) | feat/s28-expressive |
| S28.6 | Colour flow: gradient, frame outline, glow on one clock (K131) | ✅ functional · 🟡 UX (seen running on niri; no suite, I487) | feat/s28-expressive |
| S28.7 | Text effects and fresh text, `TextFx` (K132, I473) | ✅ functional · 🟡 UX (each spawn and effect seen on niri; headings and some labels only, I485) | feat/s28-expressive |
| S28.8 | Layout moves: a bar travels to its new edge (K133, I478) | ✅ functional · 🟡 UX (follow, part, drip seen on niri as bursts; I486) | feat/s28-expressive |
| S29.1 | Motion gets the frame budget: the colour clock steps and rests, sheet forms warm up, the rule is cut once (K135; B99, B90, B109) | ✅ functional (frame times on nested niri, CPU read from the live session) · 🟡 UX (the user has not seen it; B98) | feat/s29-polish |
| S29.2 | The month grid is made with its view (B108) | ✅ functional · 🟡 UX (seen in bursts on niri) | feat/s29-polish |
| S29.3 | One line: cards take the frame's line colour, joins meet the rule, corner shapes as insets (K136; B105, B106) | ✅ functional · 🟡 UX (pixels read on niri at five shapes and three radii) | feat/s29-polish |
| S29.4 | Bridge, `theme.join = bridge` (K137) | ✅ functional · 🟡 UX (line, flat, keycap, soft seen on niri; I491) | feat/s29-polish |
| S29.5 | Sheets of their own take the corner shape (K136 (4), I489 (3)) | ✅ functional · 🟡 UX (floating card and sidebar section seen at four shapes; I492) | feat/s29-polish |
| S29.6 | Web dock: pages that keep playing, the card's size, last opened wins (card W73, K138; I488, B110) | ✅ functional (`test-background`, `test-card`, `test-sidebar`) · 🟡 UX (three sizes shot on niri; B107) | feat/s29-webdock-w73 |
| S29.7 | The sliding launcher's sheet form through the card-level host: warm start, the same face through the form (B111) | ✅ functional · 🟡 UX (centre placement sampled on niri; the user's report, not yet their eyes) | feat/s29-polish |
| S29.8 | A closed sidebar is kept for a minute, `sidebar.keep_loaded` (K139, B102) | ✅ functional · 🟡 UX (timed on nested niri; not on the user's session) | feat/s29-keep-loaded |
| S29.9 | Outlines as strokes, blocks and toasts take the corner shape, the rule fades at a join (K140; B116, I492, B109) | ✅ functional · 🟡 UX (pixels and bursts on nested niri; the user's report, not yet their eyes) | feat/s29-outline-blocks |
| S29.10 | Web dock: `hover_takes_page`, the edge card's size as the bar card's default, a key to switch (card W74, K141) | ✅ functional (`test-card` 1b and 4c, unit tests) · 🟡 UX (shot on niri; B117) | feat/s29-webdock-w74 |
| S30.1 | Scroll edges: cut content blurs and fades toward a view's edge, `theme.material.scroll_edges` (K142, I494) | ✅ functional · 🟡 UX (launcher, quick card, sidebar tabs seen on nested niri with the user's profile; the user has not seen it) | feat/s30-refine |
| S30.2 | Sidebars: width per output, tabs in one row with the pin (I500 a, b) | ✅ functional · 🟡 UX (tab row and its wheel seen on niri; two real monitors not) | feat/s30-refine |
| S30.3 | Cards: at most ½ × ⅓ of the screen and scrolling, kept a minute, one even gap when floating (K143; I493, I504) | ✅ functional (gaps read in pixels: 8 px to bar and frame) · 🟡 UX (quick card on niri; PSS of a kept card not measured) | feat/s30-refine |
| S30.4 | The launcher at the edge has its corner and fillets: the joined sheet's mask keeps its mirror (I505, item 9) | ✅ functional · 🟡 UX (bottom bar on niri; top and side bars not shot) | feat/s30-refine |
| S30.5 | An opening sheet form blends into the surface at its landing (K144, I503 item 6) | ✅ functional (no error, splat seen in bursts) · 🟡 UX (a blend of 220 ms is below what grim's bursts resolve; the user judges) | feat/s30-refine |
| S30.6 | Fresh text on all text, Settings hides a Reset that changes nothing (I503 item 5, I505 item 11) | ✅ functional · 🟡 UX (quick card's labels in kana on niri; Settings not shot) | feat/s30-refine |
| S30.7 | Web dock: the sites' own images, the open site and what plays in the bar, a user agent without QtWebEngine (I495, I498) | 🟡 functional (unit tests; not seen on screen; WhatsApp needs the user's network) · 🟡 UX | feat/s30-webdock |
| S30.8 | Named groups: `layout.groups` (a core records key), a bar group a block of its own that can fold, a group as one sidebar tab or one stack (K145, I502) | ✅ functional (layout unit test, offers test) · 🟡 UX (bar and sidebar seen on nested niri; no drag and drop in Settings yet: the records editor) | feat/s30-groups |
| S30.9 | A sidebar's "+" chooses what it shows; the launcher's search and mods' desk cards (notes, lyrics) as sections (I500 c, I501) | ✅ functional · 🟡 UX (seen on niri; Settings docked in a sidebar is W77, the web dock's Local mode W78) | feat/s30-groups |
| S32.1 | A kept card stays on its screen; one not kept follows the focus (B128, the user's bar card) | ✅ functional (`test-follow`, two sway outputs) · 🟡 UX (nested niri has one output; the user checks live) |
| S32.2 | The focused workspace's mark travels: liquid, stretch, slide, off (K148, I507) | ✅ functional (`test-ws-motion` on nested niri, in the merge set) · ✅ UX (bursts on niri: washi keys, dots, Material's indicator; the user's own eyes pending) |
| S32.3 | Settings dock: one process per start, a crash clears the dock, doctor and mock (W79, B127 mechanical) | ✅ functional (unit tests; `settings-dock` in the merge set) · — UX (no visible change) |


## Session 34 — the loop and the mod contract (K153, K154; the review's rows I540–I569)
| Step | Description | Status | Branch / notes |
|---|---|---|---|
| S34.1 | The loop: `just gate`, `just sweep`, nextest, mold and line tables, the clone ratchet, the runner's per-mod selection, CLAUDE.md rules 10–12; B142, B143, B144 | ✅ functional (measured: docs/BENCH.md "Build loop") · — UX | `feat/s34-loop-and-mods` |
| S34.2 | The mod contract, roll-out steps 1–3: the points registry, `uses`/`points`/`[[action]]`/`[[menu]]`/`[skips]`/`icon`, the twelve manifests declared, `kurashi mod check` | ✅ functional (`kurashi-mods/tests/bundled.rs`) · — UX | same |
| S34.3 | Step 4: declared actions checked and listed, `>` commands and menus from manifests (launcher, desktop menu, module menu) | ✅ functional (unit tests) · 🟡 UX (not yet seen on niri: the module menu's own rows, the launcher's command rows) | same |
| S34.4 | Step 6: `qs.kit`, `Label`, `kurashi mod new`, a mod's own strings, a mod's icon on its Settings page | ✅ functional (every template combination passes the check; the kit loads in Quickshell) · 🟡 UX (a scaffolded mod not yet seen in the shell on niri) | same |
| S34.5 | W88 one D-Bus test bus (`kurashi-testkit`) · W89 the suites' kit | ✅ W88 merged (rs clones 1077 → 810) · 🟡 W89 done on its branch, not merged: `tools/testkit/{ipc.py,px.py}`, 23 suites on it (sh clones 1999 → 1573); `test-peek` kept its own client (I580); the lead has not re-run the merge set on it | `worktree-agent-add20fbd7bf4e0b6d` (0ab8a3ab) |
| S34.6 | Staged for the next sessions, in the user's order (cards in `docs/tasks/`): W90 memory after a day (B147) → W91 mods read and call from Rust → W92 the core names no mod → W93 host programs (K155) → W94 the Mod Editor (full brief) → W98 the catalogue; beside them W95 `Label` and the kit by folder, W96 the six red suites, W97 the Nix dependency cache (K156) | ⬜ | HANDOVER "Next steps" |


## Session 35 — the integration branch: memory, mods' reads, host programs (K157, K158; cards W89–W98) — 0.4.0
| Step | Description | Status | Branch / notes |
|---|---|---|---|
| S35.0 | The bench gate on a quiet machine, 0.2.0 and 0.3.0 back to back; `v0.3.0` tagged | ✅ tagged · 🔴 the gate is red on `main` and was at 0.2.0 (B153); `strip_nulls` measures clean | `main` |
| S35.1 | W89 the suites' kit | ✅ merged (sh clones 1999 → 1573) | integration |
| S35.2 | W95.1 / .3 / .6 / .7: `Label` in quick, expanded, Settings' components and pages | ✅ merged · open: W95.2, .4, .5, the per-mod cards, I589 | integration |
| S35.3 | W90 what grows in a day: `just soak`, jemalloc (K157), bounded caches, the notification centre | ✅ functional: daemon within its budget · 🔴 frontend over its budget (B156); the day-after re-read open | integration |
| S35.4 | W91 mods read and call from Rust (K158) | ✅ functional (crates' tests, three suites on niri) · — UX (a waiting mod not seen on niri: I592) | integration |
| S35.5 | W93 a mod's own program (K155) | ✅ functional (`host_programs.rs`, `test-mod-host.sh` on niri) · 🟡 UX: the sentence at the switch seen light and dark; the ask-once not built (I593) | integration |
| S35.6 | W97 the Nix dependency derivation without the version (K156) | ✅ (657 s → 280 s, no dependency compiled) | integration |
| S35.7 | W96 the red suites | 🟡 launcher, media, lyrics in the merge set; modqml green once; mods-live to phase 2 (I603); the rest open (I594) | integration |
| S35.8 | W94 the Mod Editor | 🟡 functional: contract, daemon, mock, the page, `> new mod`, its suite in the merge set · 🟡 UX: fresh / id taken / passed / created seen on niri in two looks, light and dark; the icon picker, the folder action and the other states on niri open | integration |
| S35.9 | W98 the catalogue | 🟡 its UX brief (not read by the user) and step 1: tree hash, index entries, summary, `.source`, `tools/mod-index/` (K161) | integration |
| S35.10 | W92 the core names no mod | 🟡 rows 1–3 of 6: `svc.location` (K159), the desk's weather card (K160, schema 8), the clock's peek (I602) | integration |

## Session 36 — quick polish and the edge sidebars (K162–K166; card W99) — 0.5.0
| Step | Description | Status | Branch / notes |
|---|---|---|---|
| S36.1 | Launcher: a prefix whose mod is off, a command waiting for its words, `> note`, `launcher.open {query}` (K162) | ✅ functional · ✅ UX (niri, light and dark) | integration |
| S36.2 | Frontend polish: the user's picture and name (K163), the large card (K164), Now Playing's colour option, glyph sizes | ✅ functional · ✅ UX (niri) | integration |
| S36.3 | Sidebars on the top and bottom edges (K165, brief `docs/ux/edge-sidebars.md`) | ✅ functional · 🟡 UX (niri light and dark; no suite of its own) | integration |
| S36.4 | Settings fixes: search, reconnect, reset on inert rows, Location, the components' text on `Label` (I589) | ✅ functional (`settings/test.sh`) · 🟡 UX (`Label` seen in one pixel look; the sheet host not seen, B158) | integration |
| S36.5 | Web dock: a site's menu, sites on the bar (K166), the suite's bar-widget row | ✅ functional · ✅ UX (niri) · open: the suite's growth check (B123) | integration |
| S36.6 | Side bars like the top bar: cards out of the bar (I609), upright sliders (I484 in part) | ✅ functional · 🟡 UX (the sliders on the parts sheet in eight looks; not on a live side bar: a sandbox has no audio) | integration |
| S36.7 | The colour wheel on the GPU (B89), tray pictures trimmed (B61), the power menu without a session service (I204) | ✅ functional · ✅ UX (niri; B61 on the live session) | integration |
| S36.8 | Mods page: the folder, what a mod waits for (I592), which program it runs and the question before it goes on (I593 in part), covers from the web (I133) | ✅ functional (`settings/test.sh` 7c, 7d) · ✅ UX (niri light and dark) · open: `uses` on the mod's page | integration |
| S36.9 | W99 the wallpaper pickers: one core, the large card, parity, the theme follows the picture (I135) | ✅ functional (10 suites) · 🟡 UX (niri light, dark, sekai; under two rows at the default height, I611) · open: B88, I83's Clear thumbnails | integration |
| S37.1 | Profiles as snapshots (K167): a saved profile restores every setting of its sections, the user's own packs it names and the mods' state (the wallpaper, `profile:<name>`); export carries everything with home paths as `~/`; `not_restored` shown | ✅ functional (kurashi-config, kurashid, wallpaper tests; `settings/test.sh`) · ✅ UX (niri: save, change, preview, Revert, a missing picture) · open: I613–I617 | feat/s37-profiles |
| S37.2 | Health mod, daemon side (K168): demo source, private JSON history with backfill, export and forget, insights (bands, notes, trends, week with verdicts, honest patterns), nudges (brief, breaks that wait for meetings, walk, wind-down), live heart rate, breath, launcher, local-only Ask, two documents with fixtures; kit crate (K153) | ✅ functional (29 tests: unit, fixtures, behaviour on a paused clock) · UX in S37.3 · open: I618 Garmin, I619 sensor | feat/s37-health |
| S37.3 | Health mod views (W100): glance, peek, panel (Today, Sleep, Training, Trends, Week), island face and card, desk card, quick tile, day marks; en/ja | ✅ functional (`mods/health/test-health.sh` 19/19 twice) · ✅ UX (niri, sekai and kami, light and dark, ja; reviewed by the lead) · open: I624, I625 | feat/s37-health |
| S37.4 | Screen sharing in `svc.workspaces` from niri's casts (K169); health hides its figures while sharing | ✅ functional (compositor and health tests) · 🟡 UX (not seen with a real cast) · open: I620 sway/Hyprland | feat/s37-health |
| S37.5 | Health: Garmin's Personal API source (K170): key in the keyring, token exchange, nine parts a day, rate-limit pause, mapping in one file, raw sample; the panel's connect card; `preview` for work in progress (Mods page, mod page); key store and HTTP in mod-kit | ✅ functional against a fake Garmin (unit and behaviour tests) · 🟡 UX (connect card and chip seen on niri) · open: I618 the real answers' shapes, I619 | feat/s37-health |
| S37.6 | Anki mod (W101, W101b, K172): review everywhere, decks, browse, add, sync; checked against a real Anki 26.09; `programs.kurashi.anki` | ✅ functional (`mods/anki/test/test-anki.sh`, 41 checks against a real Anki) · ✅ UX (niri) | feat/s37c |
| S37.7 | Settings sorted (W102, K173): groups, the page catalogue in the schema, "More settings (n)", Open/Settings links | ✅ functional (`settings/test*.sh`, the gate fixes) · ✅ UX (niri) | feat/s37c |
| S37.8 | A view opened by a bind takes the keyboard (K171), Settings docked too | ✅ functional (suites) · ✅ UX | feat/s37c |
| S37.9 | Screen time mod (W104, K174) | ✅ functional (`mods/screentime/test/test-screentime.sh`) · ✅ UX (niri) | feat/s37c |
| S37.10 | Time and weather (W103, K176): ambient and quiet points, Pomodoro and focus redone, calendar moments, the sky | ✅ functional · ✅ UX (niri) | feat/s37c |
| S37.11 | Automations mod (W105, K175): the `automate` capability, the reach policy, the sentence editor | ✅ functional (`mods/automations/test/test-automations.sh`) · ✅ UX (niri) · open: I668–I670 | feat/s37c |
| S37.12 | The kit consolidated (W106): one clock, one launch, one action registration, one behaviour-test harness, Tabs/Pill/TextField, the real-shell starter | ✅ functional (`just check` 1760 tests, clones rs 745 / sh 1566) | feat/s37c |
| S37.13 | The suites red on main (W107, B145): calendar and sysmon fixed and in the merge set; terminal and the web dock's `test-dock` still flaky (B145), outside it | 🟡 functional (two of four) | feat/s37c |
| S37.14 | Lightweight mode and the pointer effects as a mod (W108, K177); the heavy features measured | ✅ functional (`mods/pointer/test/test-pointer.sh`, the honesty suite) · 🟡 UX (niri shots: S38) · open: I673–I675 | feat/s37c |
| S37.15 | Voice mod (W109, K178): dictation, commands with ask-first, a voice turn, the recorder; `programs.kurashi.voice` | ✅ functional (`mods/voice/test/test-voice.sh` 29 checks over fake programs, 44 crate tests, `voice-eval.nix`) · 🟡 UX (niri shots: S38) · open: I676–I678 | feat/s37c |
| S38.1 | Each mod's widget its own bar entry, added once; the catch-all retired (K179) | ✅ functional (unit tests, nested niri: a list with the catch-all became its widgets) · 🟡 UX (the user's live check) | feat/s38 |
| S38.2 | Screen time: thick bars with the name inside | ✅ functional · ✅ UX (nested niri, dark and light) | feat/s38 |
| S38.3 | Automations: Settings' Add/Edit open the panel's editor (records `editor`), a bar glance, "resting" for idle mods | ✅ functional (nested niri: Add opened the editor; the glance on the bar) · 🟡 UX | feat/s38 |
| S38.4 | Lightweight on low battery (`lightweight.low_at`, held until plugged in) | ✅ functional (unit tests; the Settings rows on niri) · 🟡 UX (a real battery) | feat/s38 |
| S38.5 | `runtime.automatic` and "Made by your settings" in the automations panel (K180) | ✅ functional (fixture, niri) · 🟡 UX (I684) | feat/s38 |
| S38.6 | System monitor redone (W111): rings glance, grouped apps with End/Force quit, trouble face, desk card, tile, frame edge, one notification, `> top` / `> kill`, Ring and Fact in the kit | ✅ functional (108 unit tests, test-states 0 findings, real busy loops in a sandbox) · ✅ UX (nested niri: sekai/material, light/dark, en/ja) | feat/s38 |
| S38.7 | Top and bottom sidebars wired like the side ones (K182): `keys.sidebar_top/bottom`, bar modules `sidebar_top/bottom`, `layout.toggle sidebar:top/bottom`, `visibility = hover` over the part of the edge they span | (see the suite) | feat/s38 |
| S38.8 | Top and bottom sidebars are the side sidebar turned (K183): pin, always / empty desktop, kept space, draw modes, joins across the whole edge, the slide and motion forms, the grip; `SidebarSheet.qml` gone | ✅ functional (layout tests, test-sidebar-sheet 26/26, webdock test-sidebar 5b) · ✅ UX (nested niri: washi, kanso line, terminal crt; pinned, full edge, bottom) · 🟡 the user's live check | feat/s38 |
| S38.9 | Hover-opened cards away from their module wait 1.5 s for the pointer; the colour fade's crash on a window hidden mid-fade; the frame's corner fill under a joined column | ✅ functional · 🟡 UX (the user's live check) | feat/s38 |
| S38.10 | Seamless joins: a part of the top/bottom edge turns into the frame's band with fillets; a joined fillet's tail drawn only on the rule's side (`TailArc`, shared by the frame and the bar; SidebarGeom `fillets`); a sliding sidebar's blur follows the slide | ✅ functional (12 touched suites on dbd10ff9; gate on 09d58501) · ✅ UX (nested niri, 16× zoom, the user's profile) · 🟡 the user's live check; I694 open | main (0.8.0) |
| S39.1 | W112: a surface arrives in its rest look (K184), the focus stays in view (K185), room for shadows (K186), and the visual bugs with them | ✅ functional · ✅ UX for the shots on nested niri · 🟡 greeter, lock and dock motion not reviewed against the rules | feat/s39 |
| S39.2 | Memory and idle: `RectShadow` (K187), a cell per document and `StillWindow` (K188), two corner strips; the soak counts swap | ✅ functional (docs/BENCH.md "Soak": 210 → 113 MiB/h) · open: B156's other half, B153 | feat/s39 |
| S39.3 | Daemon: B41, B66, B67, B88, B130, B81, B162; Settings I643, I638, I644, I645 | ✅ functional | feat/s39 |
| S39.4 | W113: the red suites (B92, B113, B145, B154, B155, B158, B159, B165) | the merge's gate line; test-controls and test-launcher are outside the merge set or need a quiet machine | feat/s39 |
| S39.5 | Mobile shell (W115 plan, W116 build) | on `exp/mobile`, not merged (the user: a separate experimental branch) | exp/mobile |
| S40.1 | W117 + K189: Settings sorted, folded, searchable by place; mods' pages with cards and dependents | ✅ functional · ✅ UX (docs/ux/settings-rework.md §7.9) · 🟡 not heard with a screen reader | feat/s40 |
| S40.2 | W118: cards, widgets and mod panels from one kit, the sidebar's picker sorted | ✅ functional · ✅ UX for the shots (docs/ux/cards-review.md) · 🟡 peeks and Island faces not reviewed as a set | feat/s40 |
| S40.3 | W119: openings, reversals, lists and paper forms refined; `tools/bench/motion_film.py` | ✅ functional · 🟡 UX (one to three slow frames in an opening, B173) | feat/s40 |
