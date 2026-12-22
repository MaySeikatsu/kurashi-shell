# What runs on qs-rs

The QML is the same, so parity is the host's: does it have every Quickshell type our QML uses, and does a surface behave on
it as it does on Quickshell 0.3.2. Host: qs-rs 0.1.21 (473a412) with the patches in `patches/`.

**done** the same as on Quickshell, seen on nested niri (`docs/media/qs-rs/`) or held by a suite · **partly** works with a
difference that is named · **missing** not there yet · **impossible** cannot be there, and why.

## Surfaces
| Surface | State | Seen by |
|---|---|---|
| Bar (all edges, zones, modules, volume/spectrum, tray) | @bar@ | shots, bars, bar-fit, bar-hover, volume, tray-bt |
| Frame, screen corners, rounded joins | @frame@ | shots, frame, corners, edges, window-frame, outline |
| Stage: clock, media, events, the island's morphs | @stage@ | shot stage-clock, stage, island-join, media, dynamic-media, ws-motion, motion |
| Quick settings (sheet, card, tiles, pages) | @quick@ | shot quick-settings, quick-sections, quick-modules |
| Notification centre, toasts | @toasts@ | shot notification-centre, toasts |
| OSD | @osd@ | shot osd, osd |
| Launcher | @launcher@ | shot launcher, launcher |
| Session menu | @done@ | shot session-menu |
| Appearance menu | @appearance@ | shot appearance, appearance-menu |
| Sidebars (four sides, held, floating) | @sidebars@ | shot sidebar, sidebars, sidebar-panel, sidebar-sheet |
| Dock, edge modules | @dock@ | shots, dock, edge-modules |
| Desktop cards, their edit mode | @desk@ | shot desktop, desk |
| Module and context menus | @menus@ | module-menu, context-menus |
| Hover cards and window previews | @peek@ | peek, previews |
| Polkit dialog | @polkit@ | polkit |
| Lock | @lock@ | shot lock, real |
| Materials, shadows, glow, blur region (K-looks) | @looks@ | recipes, shadows, sheet-shadow, popover-joins, card-edges, colour-blend, glow, font-mix |
| Several outputs, hotplug | @outputs@ | light-outputs, bars, terminal-outputs, BENCH.md |
| Settings (window, pages, mod editor, dock page) | @settings@ | shot settings, settings, settings-groups, settings-dock, mod-editor |
| Greeter | @greeter@ | greeter |

## Mods
Services, jobs, actions and the launcher's sources are the daemon's: the host has no part in them. What a mod draws:

| Mod | Parts drawn by the host | State | Seen by |
|---|---|---|---|
@mods@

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
@suites@
