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
<!-- parity:end -->
What each patch adds or mends is said at the top of its file in `patches/`; no shim was needed.

## Suites
@suites@
