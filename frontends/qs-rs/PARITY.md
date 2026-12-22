# What runs on qs-rs

The QML is the same, so parity is the host's: does it have every Quickshell type our QML uses, and does a surface behave on
it as it does on Quickshell 0.3.2. Host: qs-rs 0.1.21 (473a412) with the patches in `patches/`.

**done** the same as on Quickshell, seen on nested niri (`docs/media/qs-rs/`) or held by a suite · **partly** works with a
difference that is named · **missing** not there yet · **impossible** cannot be there, and why.

## Surfaces
| Surface | State | Seen by |
|---|---|---|
| Bar (all edges, zones, modules, volume/spectrum, tray) | done | shots, bars, bar-fit, bar-hover, volume, tray-bt |
| Frame, screen corners, rounded joins | done | shots, frame, corners, edges, window-frame, outline |
| Stage: clock, media, events, the island's morphs | done; one difference in the pen's drawing (note 1) | shot stage-clock, stage, island-join, media, dynamic-media, ws-motion, motion |
| Quick settings (sheet, card, tiles, pages) | done | shot quick-settings, quick-sections, quick-modules |
| Notification centre, toasts | done | shot notification-centre, toasts |
| OSD | done | shot osd, osd |
| Launcher | done | shot launcher, launcher |
| Session menu | done | shot session-menu |
| Appearance menu | done | shot appearance, appearance-menu |
| Sidebars (four sides, held, floating) | done | shot sidebar, sidebars, sidebar-panel, sidebar-sheet |
| Dock, edge modules | done | shots, dock, edge-modules |
| Desktop cards, their edit mode | done | shot desktop, desk |
| Module and context menus | done | module-menu, context-menus |
| Hover cards and window previews | done | peek, previews |
| Polkit dialog | done (the suite's agent; the sandbox has no polkitd) | polkit |
| Lock | done (unlocking with a real password is not tested in a sandbox) | shot lock, real |
| Materials, shadows, glow, blur region (K-looks) | done | recipes, shadows, sheet-shadow, popover-joins, card-edges, colour-blend, glow, font-mix |
| Several outputs, hotplug | done | light-outputs, bars, terminal-outputs, BENCH.md |
| Settings (window, pages, mod editor, dock page) | done | shot settings, settings, settings-groups, settings-dock, mod-editor |
| Greeter | done (a fake greetd, as on Quickshell) | greeter |

## Mods
Services, jobs, actions and the launcher's sources are the daemon's: the host has no part in them. What a mod draws:

| Mod | Parts drawn by the host | State | Seen by |
|---|---|---|---|
| ai | panel | done | shot mod-ai |
| anki | module, peek, panel, desk card, island face, day mark, launcher rows | done | shot mod-anki, anki |
| automations | module, panel | done | shot mod-automations, automations |
| calendar | module, island face, the clock's day view and marks, desk card | done | shots stage-clock, desktop, calendar |
| easter-eggs | no QML of its own (it acts through the daemon) | done (nothing for the host) | — |
| handwriting | module, panel (drawing with the pointer) | done | shot mod-handwriting, handwriting |
| health | module, peek, panel, desk card, island face, quick tile, day mark | done | shot mod-health, health |
| lyrics | module, desk card, the media card's slot | done | lyrics |
| pointer | its surface over every output | done | pointer |
| screentime | module, peek, panel, desk card, day mark | done | shot mod-screentime, screentime |
| sessions | module, panel, chooser surface | done | shot mod-sessions, sessions |
| sysmon | module, peek, panel, desk card, quick tile, island face | done | shot mod-sysmon, sysmon states |
| tasks | module, panel, desk cards tasks and notes | done | shots mod-tasks, sidebar |
| terminal | its host (`qs-terminal`), dropdown surface, module, panel | done | shot mod-terminal, terminals, terminal-outputs |
| timer | module, peek, panel, desk card, quick tile, island face | done | shot mod-timer |
| voice | module, peek, panel, quick tile, island face, microphone surface | done | shot mod-voice, voice |
| wallpaper | panel (picker), quick tile | done | shot mod-wallpaper |
| weather | module, peek, panel, desk card, island face, the clock's aside and marks | done | shot mod-weather |
| webdock | its host (`qs-webengine`), dock surface, strip, cards, module, panel | done | shot mod-webdock, webdock's suites |

## Quickshell's API
Made by `tools/parity.py` (it exits 1 while something used is missing):
```sh
frontends/qs-rs/tools/parity.py --quickshell <quickshell 0.3.2> --qs-rs <patched source> --write frontends/qs-rs/PARITY.md
```
<!-- parity:begin (tools/parity.py --write) -->
| Type | Module | Used by | Members used | Missing in qs-rs |
|---|---|---|---|---|
| `DesktopEntries` | Quickshell | 3 | `applicationsChanged`, `byId`, `heuristicLookup` | none |
| `Edges` | Quickshell | 3 | `Bottom`, `Left`, `Right`, `Top` | none |
| `ExclusionMode` | Quickshell | 35 | `Ignore`, `Normal` | none |
| `FloatingWindow` | Quickshell | 2 | `color`, `implicitHeight`, `implicitWidth`, `minimumSize`, `title`, `visible`, `visibleChanged` | none |
| `Intersection` | Quickshell | 2 | `Combine`, `Intersect`, `Subtract` | none |
| `LazyLoader` | Quickshell | 15 | `active`, `item` | none |
| `PanelWindow` | Quickshell | 41 | `anchors`, `color`, `contentItem`, `exclusionMode`, `exclusiveZone`, `height`, `heightChanged`, `implicitHeight`, `implicitWidth`, `margins`, `mask`, `screen`, `updatesEnabled`, `visible`, `visibleChanged`, `width`, `widthChanged` | none |
| `PopupWindow` | Quickshell | 3 | `anchor`, `color`, `implicitHeight`, `implicitWidth`, `mask`, `visible` | none |
| `ProxyWindowBase` | Quickshell | 3 | `margins`, `screen` | none |
| `QsWindow` | Quickshell | 28 | `window` | none |
| `Quickshell` | Quickshell | 90 | `env`, `hasThemeIcon`, `iconPath`, `screens` | none |
| `Region` | Quickshell | 25 | `bottomLeftRadius`, `bottomRightRadius`, `height`, `intersection`, `item`, `radius`, `shape`, `topLeftRadius`, `topRightRadius`, `width`, `x`, `y` | none |
| `RegionShape` | Quickshell | 1 | `Ellipse` | none |
| `Scope` | Quickshell | 32 | — | none |
| `ShellRoot` | Quickshell | 7 | `settings` | none |
| `ShellScreen` | Quickshell | 33 | `devicePixelRatio`, `height`, `name`, `width`, `x`, `y` | none |
| `Singleton` | Quickshell | 14 | — | none |
| `Variants` | Quickshell | 4 | `delegate`, `model` | none |
| `FileView` | Quickshell.Io | 5 | `atomicWrites`, `blockAllReads`, `blockLoading`, `blockWrites`, `fileChanged`, `loadFailed`, `loaded`, `path`, `printErrors`, `reload`, `setText`, `text`, `waitForJob`, `watchChanges` | none |
| `IpcHandler` | Quickshell.Io | 1 | `target` | none |
| `Process` | Quickshell.Io | 2 | `command`, `exited`, `running` | none |
| `Socket` | Quickshell.Io | 1 | `connected`, `parser`, `path` | none |
| `SplitParser` | Quickshell.Io | 1 | `read`, `splitMarker` | none |
| `Greetd` | Quickshell.Services.Greetd | 1 | `authFailure`, `authMessage`, `available`, `cancelSession`, `createSession`, `error`, `launch`, `readyToLaunch`, `respond`, `state` | none |
| `GreetdState` | Quickshell.Services.Greetd | 1 | `Inactive` | none |
| `AuthFlow` | Quickshell.Services.Polkit | 1 | `actionId`, `cancelAuthenticationRequest`, `identities`, `inputPrompt`, `isCompleted`, `isResponseRequired`, `message`, `responseVisible`, `selectedIdentity`, `submit`, `supplementaryIsError`, `supplementaryMessage` | none |
| `PolkitAgent` | Quickshell.Services.Polkit | 1 | `flow`, `isActive`, `isRegistered` | none |
| `BackgroundEffect` | Quickshell.Wayland | 12 | `blurRegion` | none |
| `ShortcutInhibitor` | Quickshell.Wayland | 1 | `active`, `enabled`, `window` | none |
| `WlSessionLock` | Quickshell.Wayland | 1 | `locked` | none |
| `WlSessionLockSurface` | Quickshell.Wayland | 1 | `color`, `screen` | none |
| `WlrKeyboardFocus` | Quickshell.Wayland | 35 | `Exclusive`, `None`, `OnDemand` | none |
| `WlrLayer` | Quickshell.Wayland | 35 | `Background`, `Bottom`, `Overlay`, `Top` | none |
| `WlrLayershell` | Quickshell.Wayland | 35 | `keyboardFocus`, `layer`, `namespace` | none |
| `ClippingRectangle` | Quickshell.Widgets | 2 | `color`, `radius` | none |
<!-- parity:end -->
What each patch adds or mends is said at the top of its file in `patches/`; no shim was needed.

## Suites
`KURASHI_HOST_BIN` runs any suite on qs-rs (README). 80 of 89 pass there. Of the 9 red ones, 7 are red on Quickshell too; `motion` is
qs-rs's own (note 1), and webdock's `test-dock` is open.
Machine A, 2026-12-22, two at a time beside other work (load 2–58). Quickshell's column: the lead's merge-set run of the same
day (4 at a time, a failure again alone), or this card's own runs; — not run there.
¹ on the host of patches 01–09 before patch 05's last change, after which the suites that touch windows ran again; ² on the
host of patches 01–05; ³ on the host of patches 01–09. On the last one (01–10) these five came out red at load 24–49, and so
did Quickshell when it ran them right after at the same load.

| Suite | Quickshell | qs-rs | |
|---|---|---|---|
| `frontend/test-mod-contract.sh` | 0 | 0 ¹ |  |
| `frontend/test-wallpaper-grade.sh` | 0 | 0 ¹ |  |
| `frontend/test-colour-blend.sh` | 0 | 0 ¹ |  |
| `frontend/test-corners.sh` | 0 | 0 ¹ |  |
| `frontend/test-mod-host.sh` | 0 | 0 ¹ |  |
| `frontend/test-outline.sh` | 0 | 0 ¹ |  |
| `frontend/test-bar-fit.sh` | 0 | 0 |  |
| `frontend/test-follow.sh` | 0 | 0 ¹ |  |
| `mods/webdock/test/test-real.sh` | 0 | 0 ¹ |  |
| `frontend/test-font-mix.sh` | 0 | 0 ¹ |  |
| `mods/automations/test/test-automations.sh` | 0 | 0 ¹ |  |
| `mods/handwriting/test-outlines.sh` | 0 | 0 ¹ |  |
| `mods/pointer/test/test-pointer.sh` | 0 | 0 ¹ |  |
| `frontend/test-window-frame.sh` | 0 | 0 |  |
| `frontend/test-terminals.sh` | 0 | 0 ¹ |  |
| `mods/terminal/test/test-terminal-outputs.sh` | 0 | 0 ¹ |  |
| `frontend/test-light-outputs.sh` | 0 | 0 |  |
| `mods/screentime/test/test-screentime.sh` | 0 | 0 ¹ |  |
| `frontend/test-bar-hover.sh` | 0 | 0 ¹ |  |
| `settings/test-groups.sh` | 0 | 0 ¹ |  |
| `frontend/test-sheet-shadow.sh` | 0 | 0 ¹ |  |
| `frontend/test-ws-motion.sh` | 0 | 0 ¹ |  |
| `frontend/test-browsers.sh` | 0 | 0 ¹ |  |
| `frontend/test-glow.sh` | 0 | 0 ¹ |  |
| `frontend/test-module-menu.sh` | 0 | 0 ¹ |  |
| `frontend/test-dynamic-media.sh` | 0 | 0 ¹ |  |
| `mods/lyrics/test-lyrics.sh` | 0; 1 at load 30 | 0 ³ | red on both at that load, the same check: one song is asked for more than once |
| `mods/voice/test/test-voice.sh` | 0 | 0 ¹ |  |
| `mods/anki/test/test-anki.sh` | 0 | 0 ¹ |  |
| `frontend/test-media-idle.sh` | 0 | 0 |  |
| `mods/webdock/test/test-card.sh` | 0; 1 at load 40 and 49 | 0 ³ | red on both at that load |
| `frontend/test-recipes.sh` | 0 | 0 ¹ |  |
| `frontend/test-osd.sh` | 0 | 0 |  |
| `frontend/test-edges.sh` | 0 | 0 |  |
| `mods/webdock/test/test-background.sh` | 0 | 0 ¹ |  |
| `frontend/test-context-menus.sh` | 0 | 0 ¹ |  |
| `frontend/test-sidebar-sheet.sh` | 0 | 0 ¹ |  |
| `mods/health/test-health.sh` | 0 | 0 ¹ |  |
| `mods/webdock/test/test-page-menu.sh` | 0 | 0 ¹ |  |
| `mods/handwriting/test-handwriting.sh` | 0 | 0 ¹ |  |
| `frontend/test-previews.sh` | 0 | 0 |  |
| `frontend/test-popover-joins.sh` | 0 | 0 ¹ |  |
| `settings/test-dock.sh` | 0 | 0 |  |
| `frontend/test-card-edges.sh` | 0 | 0 ¹ |  |
| `frontend/test-quick-modules.sh` | 0 | 0 ¹ |  |
| `frontend/test-polkit.sh` | 0 | 0 |  |
| `mods/sessions/test/test-sessions.sh` | 0 | 0 ¹ |  |
| `frontend/test-media.sh` | 0 | 0 ¹ |  |
| `frontend/test-niri-motion.sh` | 0 | 0 ¹ |  |
| `settings/test-mod-editor.sh` | 0 | 0 ¹ |  |
| `frontend/test-stage.sh` | 0; 1 at load 34 and 47 | 0 ³ | red on both at that load: the suite gives the frontend 10 s to answer |
| `frontend/test-dock.sh` | 0 | 0 |  |
| `mods/calendar/test-calendar.sh` | 0 | 0 ¹ |  |
| `frontend/test-appearance-menu.sh` | 0 | 0 ¹ |  |
| `frontend/test-sidebar-panel.sh` | 0; 1 at load 39 and 47 | 0 ³ | red on both at that load, at different places. On qs-rs a window shown a second time is 500×500 (Qt's own size) until the compositor's comes, on Quickshell 0×0: a wait that takes any size reads too early |
| `frontend/test-launcher.sh` | 0; 1 at load 35 | 0 ³ | red on both at that load, the same check (82 of 83): the longest gap in the first cold opening, 118 ms on Quickshell, 170 and 226 on qs-rs, of 100 |
| `frontend/test-island-join.sh` | 0 | 0 |  |
| `frontend/test-quick-sections.sh` | 0 | 0 ¹ |  |
| `mods/sysmon/test-states.sh` | 0 | 0 ¹ |  |
| `frontend/test-bars.sh` | 1 | 0 | red in the lead's run of an older commit, mended since (3e784d0d) |
| `frontend/test-sidebars.sh` | 0 | 0 ¹ |  |
| `frontend/test-edge-modules.sh` | 0 | 0 |  |
| `frontend/test-frame.sh` | 0 | 0 ¹ |  |
| `frontend/test-motion.sh` | 0 | 1 ¹ | on qs-rs every profile, form and sheet passes; the landing check of `fold` on the clock's card finds 620–770 px where it allows 600 (Quickshell: 290–320). No seam: the pen draws some of the calendar's days with another seed (note 1) |
| `settings/test.sh` | 0 | 0 ¹ |  |
| `frontend/test-toasts.sh` | — | 0 |  |
| `frontend/test-peek.sh` | 1 (load 30) | 1 | red on both under load, the same checks (a binding loop of `Island.qml`, memory over 20 cycles while the machine swaps); it passed on qs-rs at load 10 |
| `frontend/test-desk.sh` | 1 (load 22) | 1 | red on both under load (> 20), the same check: keys sent before the edit mode has the focus; it passed on qs-rs at load 9 |
| `settings/test-sheet.sh` | — | 0 |  |
| `greeter/test.sh` | — | 0 |  |
| `frontend/test-real.sh` | — | 0 |  |
| `mods/ai/test-ai.sh` | — | 0 |  |
| `mods/tasks/test-tasks.sh` | — | 0 |  |
| `mods/terminal/test/test-terminal.sh` | — | 0 |  |
| `mods/timer/test-timer.sh` | — | 0 |  |
| `mods/wallpaper/test/real-shell.sh` | — | 0 |  |
| `mods/weather/test-states.sh` | — | 0 |  |
| `mods/webdock/test/test-dock.sh` | 0 | 1 | every check of what the dock does passes; the check of its cost does not: 11 and 22 MiB per output in two runs, where 10 are allowed. The same subtraction gave −9 on Quickshell, so at this load it says nothing about either host. Open until a quiet run |
| `mods/webdock/test/test-host.sh` | — | 0 |  |
| `mods/webdock/test/test-sidebar.sh` | — | 0 |  |
| `mods/webdock/test/test-styles.sh` | — | 0 |  |
| `frontend/test-motion-hosts.sh` | 1 | 1 | red on both, the same: `kurashid` did not come up in time |
| `frontend/test-tasks.sh` | 1 | 1 | red on both, the same check: the title of a window under the resting pointer |
| `frontend/test-sway-adapter.sh` | — | 0 |  |
| `frontend/test-power.sh` | — | 0 |  |
| `frontend/test-quick.sh` | 1 | 1 | red on both, the same: the frontend did not answer in 10 s |
| `frontend/test-bindings.sh` | — | 0 |  |
| `frontend/test-tray-bt.sh` | 1 | 1 ² | red on both, the same check: the click on the mock's tray item |
| `frontend/test-volume.sh` | 1 | 1 ² | red on both, the same check: the slider with the mock's audio |

**Note 1.** `PenOutline` salts a line with its block's cell in the parent *and* the parent's in the grandparent, but paints again
only when the first changes. A block painted before its row has its place keeps the old line; which block that is depends on
the order of layout and paint, which differs between the hosts (and between two runs). The fix is right for both hosts
(watch the parent's cell too) and so not made here; it is proposed to the lead's backlog.
