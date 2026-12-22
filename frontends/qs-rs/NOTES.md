# Notes from fitting qs-rs under the shell

What a reader of the patches or of the two hosts' numbers would otherwise find out again. API parity: `PARITY.md`;
measurements: `BENCH.md`.

## What our QML relies on without saying so
- **A window starts at 0×0, at every show.** Quickshell makes a new `QWindow` for each show, so the first size a layout sees
  is none and the second the compositor's. qs-rs keeps the window and its last size (Qt's own default is 500×500). The bar's
  fit then runs once for a size that never was: modules are parked and made a second time, and a widget made during
  playback reads a document that is being evaluated (`TypeError` in the lyrics widget). 1×1 and 500×500 both do it
  (patch 05).
- **A hidden window has no focus.** Quickshell destroys it, so Qt's focus window goes with it. A kept window stays Qt's focus
  window and no `activeFocus` ever changes (patch 10; the web dock's card lost its `engage` report).
- **Nothing wakes a window that rests.** Dropping glyph caches after a teardown needs the scene graph's thread; asked for with
  `update()` it costs one frame 3 s after a card has closed (patch 09).
- **The incubator is fed between frames.** With a controller that only runs in a frame, an asynchronous `Loader` in a window
  at rest never finishes (patch 07).

## The render loop
qs-rs runs every window on the GUI thread (Qt's `basic` loop) with one shared GL context. Qt 6.12's basic loop draws a second
frame when an item is dirtied while the first is polished: 111 commits/s for a 60 Hz animation on stock Quickshell with
`QSG_RENDER_LOOP=basic`, 78 on its threaded loop. Patch 06 leaves that frame out (77). Our Quickshell must not be switched to the
basic loop without the same.

## Live pictures of windows
Quickshell 0.3.2 captures a screen, or a *toplevel* through Hyprland's own protocol; on niri it has no way to a window's
picture (`src/wayland/screencopy/manager.cpp`). qs-rs records one through niri's ScreenCast interface and PipeWire and imports
the DMA-BUFs as textures, without a copy through the CPU (`crates/quickshell-wayland/src/windowcast.rs`). That is the one
ability found in it that Quickshell lacks, and what `showcase/` is built on. Two conditions, both outside qs-rs:
- the session has a PipeWire with a session manager and niri offers the interface (it does as the session's compositor; a nested
  one needs `debug { dbus-interfaces-in-non-session-instances; }`),
- niri runs on a TTY: nested in a window it has no GBM device and refuses every cast. `tools/niri-nested/casts.patch` lifts that
  for our sandbox and preview; `tools/pipewire.sh` gives a sandbox a PipeWire that sees no device of the machine.

## Findings for the shell itself (both hosts)
Reported to the lead for the backlog; nothing here was changed in `frontend/` or `mods/`.
- `mods/automations/qml/Rules.qml`: `keys` and `rowsMade` depend on the order two handlers run in.
- `frontend/…/PreviewSession.qml:103`: a callback uses the object after it is gone (guard `ps`).
- `frontend/components/PenOutline.qml`: salts its line with the parent's cell too, but repaints only when its own changes.
- `mods/lyrics/qml/LyricsState.qml:61`: `st.lines` is undefined while its own binding is being evaluated.
- `frontend/components/Island.qml`: binding loop on `modVertical` with a side bar.
- `settings/test-dock.sh` reads the dock's size once, before it has settled.
