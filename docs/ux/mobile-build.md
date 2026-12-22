# Mobile shell — build plan

Status: built (W116, stages 1–5; section 14 says what building changed). The brief is [mobile.md](mobile.md): what it says about sizes, gestures and states is not repeated here. Everything
named below exists at 45c88fd6 unless marked **new** (this plan makes it) or **request** (the daemon lacks it).

## 1. Process and folder
- A shell of its own: `qs -p frontends/mobile`, run **instead of** `frontend/`, against the same `kurashid` through the same
  socket. Never both at once: each owns the bar zones, the lock and the polkit agent.
- `KURASHI_CLIENT` stays unset; `Store` works as it is.

```
frontends/mobile/                    (all new)
  shell.qml              ShellRoot: roles, one Scope per screen, the one-off surfaces, IpcHandler, ColorBlend {}
  launch.sh              execs ../../frontend/launch.sh's logic for this folder (section 3)
  core                -> ../../frontend/core
  components          -> ../../frontend/components
  shaders             -> ../../frontend/shaders
  shared/
    links.txt            the one list of what is taken from frontend/ (section 2)
    TextureOverlay.qml -> ../../../frontend/surfaces/TextureOverlay.qml
  state/
    qmldir               singletons Screens, Nav, Touch, Apps, Clock, Register
    Screens.qml          roles, classes, insets
    Nav.qml              what is open and where; goHome(), launch(), openShade(), closeAll()
    SheetState.qml       one panel's way between shut and open: the daemon's word, a finger, the answer awaited
    Touch.qml            measures, thresholds, whether a key was used last, the focus moved by arrows, the 44 px check
    Apps.qml             favourites, most used, names, icons
    AppMenu.qml          the entries of the menus held open
    Register.qml         the surfaces on screen by name, for the tests
    roles.js             pure functions: roleOf(screens, env), classOf(w, h)   (tested without a shell)
  surfaces/
    StatusBar.qml  GestureBar.qml  Ground.qml (Home.qml or Deck.qml)  Shade.qml  Drawer.qml  Tasks.qml  HeadsUp.qml
    LevelToast.qml  SessionSheet.qml  ModSheet.qml  LockScreen.qml  PolkitSheet.qml  Remote.qml (the IpcHandler)
  parts/
    Sheet.qml            the window every panel stands in (section 5)
    SwipeAxis.qml  PillZone.qml  Press.qml  Focus.qml      gestures, the pill, a press, the ring
    AppCell.qml  AppGrid.qml  AppPicture.qml  ResultRow.qml  TaskCard.qml  TaskRow.qml  NoticeCard.qml  NoticeList.qml
    ControlsPane.qml  MediaRow.qml  StatusRow.qml  ClockBlock.qml  FooterKeys.qml  TouchButton.qml  HoldMenu.qml
    KeyPad.qml  LockView.qml                               the shell's own keyboard ("digits", "letters"); a locked screen
  test-mobile.sh  test-mobile-pair.sh  test-mobile-keys.sh  test-roles.sh
  dev/                   config.toml, overlay.py with scenes.json, seed.sh (made-up apps), shots.sh, sway-pair.sh, keys.py,
                         niri-example.kdl, inputplumber.yaml
  shots/                 ignored by git (**/shots/)
i18n/en/mobile.toml, i18n/ja/mobile.toml        (new, keys mobile.*)
docs/media/mobile/                              (new) the screenshots kept for the user, sandbox data only
```

The three links must sit at the config root under those names: mods import `qs.core` and `qs.components`, and the shared
components import `../core`. One path per file keeps the singletons single (the greeter does the same).

## 2. What is taken from `frontend/`
The one named place is the three links plus `shared/`; `shared/links.txt` lists every link and its target, and
`test-roles.sh` fails when a link is missing from it, dangles, or when a file under `frontends/mobile/` names a path with
`frontend/` in it outside `links.txt` and `launch.sh`.

| Used | For |
|---|---|
| `core`: Store, Theme, I18n, Watch, ColorBlend, ModLoader, `mods.js`, `motion/Driver.qml` | everything |
| `components`: Block, Icon, Label, Button, Slider, ToggleSwitch, Chip, FocusRing, NotificationCard, LoadingText, ScrollEdge, Avatar, TileSheet, LightSense, TrayMenu | building blocks |
| `components/quick`: the `*Control` types, ControlTile, LevelRow, QuickMedia, PageHeader, StateLine, the `*Page` types | shade and Controls page |
| `components/expanded`: MediaView, ClockView, GenericView, Refusal, StaleNote | mod and island sheets, error texts |
| `components/bar/AppIcon.qml`, `components/island/LevelMeter.qml` | app icons, level toast |

**Not used:** `components/modules` and `components/sidebar` (they import `frontend/surfaces`), `QuickPanel`, `Island`, every
other surface of `frontend/`. `SessionMenu.qml` is five fixed 92 px keys in a row (492 px) and `PolkitDialog.qml` a 420 px card
with a text field: neither fits 360 px, so the mobile shell has its own sheets.

Small targets in shared parts: `Button` and `IconButton` draw 28–34 px, `Theme.controlH` is at most about 40 px.
`TouchButton` (new, on `Block`) replaces both in mobile code. Where a shared page contains them (WifiPage and so on) they stay
as they are in stage 2 and are listed by the target test as known, until request R7.

**To move to a repository of its own** (I696) these would have to be split out first: `frontend/core`, `frontend/components`,
`frontend/shaders`, the icon subset (`nix/icon-names.txt`), the i18n domains those components read (`frontend`, `island`,
`quick`, `launcher`, `notifications`, `lockui`, `media`, `session`), and `frontend/test-lib.sh` with `tools/bench`.
`frontend/surfaces/TextureOverlay.qml` would move into `components`. The wire format is already a contract (docs/PROTOCOL.md).

## 3. Tools and packaging that must learn the folder
| File | Change | Stage |
|---|---|---|
| `frontend/launch.sh` | take the directory to start from `KURASHI_FRONTEND_DIR`, default its own; `frontends/mobile/launch.sh` sets it and execs it. Add a case to `frontend/test-launch.sh` | 1 |
| `tools/bench/niri-sandbox.sh` | `KURASHI_NIRI_SB_SIZE` (default 1920x1080, used for the sway output), `KURASHI_NIRI_SB_SCALE` (an `output` block in the written niri.kdl), `KURASHI_NIRI_SB_FRONTEND` (default `frontend`), `KURASHI_NIRI_SB_KDL` (a file appended to niri.kdl), and a `draw` verb passing points to `wl_pointer.py draw` | 1 |
| `tools/clones.py` | add `frontends` to the qml and sh roots | 1 |
| `nix/icon-names.py` | add `frontends` to its directories; regenerate `nix/icon-names.txt` when a new icon is used (`grid_view`, `backspace`, `screen_rotation` are not in it now) | 1 |
| `tools/test-suites.sh` | add `frontends/*/test-*.sh` to `ALL` and `frontends/*` to the `--changed` filter | 1 |
| `nix/package.nix` | `../frontends` in `dataSrc`, `(fs.maybeMissing ../frontends/mobile/shots)` and `dev` in `shots`; the links must resolve in the output as the greeter's do | 5 |
| `nix/hm-module.nix` | `programs.kurashi.frontend.shell = "desktop" \| "mobile"` choosing the `launch.sh` of `ExecStart` | 5 |

These are the lead's files: W116's card must own them or the lead does them first. The defaults keep today's behaviour.

## 4. State

**Screens.qml.** From `Quickshell.screens` (`name`, `x`, `y`, `width`, `height`, `physicalPixelDensity`,
`devicePixelRatio`). Properties: `main`, `companion` (null when single), `pair`; functions `classOf(screen)`,
`roleOf(screen)` ("main", "companion", "extra"), `panelScreen()` (companion in a pair, else main).
Diagonal in inches = √(w² + h²) · devicePixelRatio / physicalPixelDensity / 25.4 (device px per mm; **check the unit and whether
width is logical in the first hour**, on one sandbox output with a known size). A density of 0, or a diagonal under 2 in, is unknown.
Until the daemon reports outputs (R2) this is the view's own reading of the compositor, as the desktop shell reads its screens.

Environment (until R1):
| Variable | Meaning |
|---|---|
| `KURASHI_MOBILE_SCREENS` | `single`, `single=<output>`, or `main=<output>,companion=<output>`; `companion=<output>` alone draws the Deck on the only output (for shots) |
| `KURASHI_MOBILE_INSETS` | `top,right,bottom,left` in px, or `<output>:t,r,b,l` several times with `;` |
| `KURASHI_MOBILE_DIM_S` | the Deck's dimming delay, default 30, 0 = never |
| `KURASHI_MOBILE_TEST` | `1` lets `mobile.state()` say which key of the lock is marked; never set it on a device |

**Nav.qml.** The daemon owns what it knows: `runtime.ui` says which panel is open; Nav maps it and opens nothing by itself.

| `runtime.ui` | Surface |
|---|---|
| `launcher: true` | Drawer (`launcher_query` as the first text) |
| `panel: "quick"` or `sidebar: "right"` | Shade at the tiles; in a pair the Deck's Controls page when no app covers it |
| `panel: "notifications"` or `sidebar: "left"` | Shade at the notices; in a pair the Notices page likewise |
| `panel: "session"` | SessionSheet |
| `panel: "island"`, `"mod:<id>:<panel>"`, `"tray"` | ModSheet |
| `panel: "appearance:<pane>"` | not drawn: `settings.open {page: "appearance"}`, then `ui.close` (check the page id in `schema.settings`) |
| `peek` | ignored (no hover) |

Tasks and the Deck's page have no place in `runtime.ui` (R4): local properties of Nav, and
`IpcHandler { target: "mobile" }` with `tasks()`, `home()`, `page(name)`, `state()` (JSON for the tests).

- `goHome(screen)`: the entry of `svc.workspaces.outputs[name]` with `occupied: false` (the last one) → `workspace.focus {id}`.
  None (sway has no empty one): `workspace.focus {idx: highest idx over all outputs + 1}`.
- `launch(id, screen)`: `goHome(screen)`; in its callback `launcher.launch {id}`; then `ui.close` when the drawer is open. The new
  window opens on the focused output, which is why main is focused first. A refusal of either is shown at the app.
- `sideways(screen, ±1)`: the windows of that output in `svc.workspaces.windows` order → `window.focus {id}`; no wrap-around.
- `moveToOther(id)`: `window.move {id, workspace: <empty workspace id of the other output>}`.
- Home is awake when `svc.workspaces.tasks[name]` is empty. Asleep: no `Watch` but `svc.workspaces`, no timer, no animation.

**Apps.qml.** `Store.query("launcher", q, cb)`. Rows of `kind` `app` with `id`, `name`, `generic`, `icon_path`. An empty query gives
the apps by use, **30 at most**. Icons: `icon_path`, else `AppIcon`. Home's grid = `config.values["dock.pinned"].value`; when that
is empty the most used under "Most used". Add and remove = `Store.apply([{set: "dock.pinned", value: […]}], cb)`.
`dock.pinned` requires `dock.enabled`, so the mobile config sets it to true (the dock itself is not drawn here); when the
document marks the value inert, adding is refused with its `reason`. The `:`, `;`, `>`, `?` modes work in the
drawer as plain rows; those that need arguments are left to the desktop.

## 5. Surfaces: what each reads and sends
Window rules: `WlrLayershell.namespace` is `kurashi-mobile-<name>`. Bars set `exclusiveZone`; everything else uses
`ExclusionMode.Ignore`. Panels take `WlrKeyboardFocus.Exclusive` while open, Home `OnDemand`, bars `None`.

| Surface | Documents | Actions, intents |
|---|---|---|
| StatusBar | `svc.clock`, `svc.power`, `svc.network`, `svc.notifications` (unread, dnd), `runtime.island.main` (a transient face for its time in the clock's place) | drag: Shade; tap: `quick.toggle` |
| GestureBar | `svc.workspaces` | `workspace.focus`, `window.focus`, `launcher.toggle` |
| Home | `svc.workspaces`, `config`, and awake: `svc.clock`, `svc.media` | `launcher.launch`, `launcher.toggle`, `media.*` |
| Deck (Home as companion) | the same, plus those of the page shown | as the page |
| Shade, ControlsPane | `config` (`quick.tiles`), `svc.audio`, `svc.brightness`, `svc.network`, `svc.bluetooth`, `svc.media`, `svc.session` and what each `*Control` watches; `svc.network.scan` only with the Wi-Fi page open | the controls' own; intents `audio.volume`, `brightness.set`; `settings.open`, `session.lock`, `session.menu`, `ui.close` |
| NoticeList | `svc.notifications` (`items`) | `notify.dismiss`, `notify.invoke`, `notify.mark_read`, `notify.dnd` |
| Drawer | query `launcher` | `launcher.launch`, `launcher.toggle`, `ui.close` |
| Tasks | `svc.workspaces`, `svc.previews` (while a window is open: section 14) | `window.focus`, `window.close`, `window.move`, `window.title`, `preview.refresh` |
| HeadsUp | `svc.notifications` (`toasts`) | `notify.dismiss`, `notify.invoke` |
| LevelToast | `runtime.osd` (`seq`, `kind`, `value`, `muted`, `icon`, `timeout_ms`; `place` is ignored) | none; empty input region |
| SessionSheet | `svc.session` | `session.lock`; `session.suspend`, `.logout`, `.reboot`, `.poweroff` with `{confirm: true}` on a second press within 3 s |
| ModSheet | `mods` through ModLoader (`panel:<x>`), `runtime.ui.face`, `runtime.island.main`, `svc.tray` | `ui.close`, `tray.menu_event` |
| LockScreen | `runtime.lock`, `svc.clock`, `svc.notifications` (count) | intents `lock.submit`, `lock.cancel`, `lock.caps` |
| PolkitSheet | Quickshell's `PolkitAgent` flow | `ui.polkit {active}` |

Notes for the hard ones:
- **Sheet.** Window made when a finger rests where a pull may start (or when `runtime.ui` opens it), destroyed when closed and at rest. Content at
  `y = (value - 1) * height` from a `Driver { curves: Theme.motionCurves }`. A pull calls `track(p)`, the release `release(v)`. If it
  ends open, send the action; if the action is refused, travel back. While the action is on its way the sheet stays where the
  finger left it: `runtime.ui` confirms. An already open sheet pulled shut sends `ui.close`.
- **The pull crosses windows.** The finger stays grabbed by the bar's surface, so the bar's `SwipeAxis` drives the sheet's
  Driver through Nav; the sheet needs no input before the release.
- **SwipeAxis** uses `DragHandler` with its default devices, so mouse drags of the sandbox work as touches do.
- **Shade vs lists.** A list scrolls first; a drag up at its end closes the shade only when it started at the end.
- **Shared pages** open inside ControlsPane with PageHeader and slide sideways; Esc or Back returns to the tiles.
- **KeyPad.qml** emits `typed(text)`, `erased()`, `done()`. The drawer's and the lock's field is a `Label` over a string, **not a
  TextInput**: a focused text input would raise the external keyboard on top of ours. Physical keys arrive by `Keys.onPressed`.
- **LockScreen** follows `frontend/surfaces/Lock.qml` (`WlSessionLock`, one `WlSessionLockSurface` a screen): read it first. The secret
  is a string property cleared **before** `Store.send({t: "intent", key: "lock.submit", value: s, coalesce: false})`, never logged,
  never in `state()`. The keys show on `panelScreen()`; other screens show the clock. When only one surface exists it always has
  the keys. An unlock shows only what `runtime.lock` says. Styles' lock faces are for keyboards and are not used.
- **PolkitSheet** follows `PolkitDialog.qml` in agent registration, `KURASHI_POLKIT_AGENT`, `fakeFlow`, and clearing the secret;
  the view is a sheet with Keys "letters".
- **Mods' own surfaces** (`surface:*`: the pointer, web dock, terminal drop-down, voice) are not loaded: they are placed for a
  desktop. Mods' tiles are shown through `SlotHost` (`quick.tiles`), their panels in ModSheet, scaled to nothing: a panel wider
  than the screen scrolls sideways.
- **Tasks' pictures** may be missing (`available: false`) or old: draw `AppIcon` until `svc.previews.windows[id].path` exists.
- **Reconnect.** `Store.connected === false` → the status bar's note, `Theme.staleOpacity`, controls inert.

## 6. Tokens
`Theme`: `fg`, `dim`, `accent`, `fgOnAccent`, `error`, `focusRing`, `panel`, `container`, `containerHigh`, `selected`, `fgOnSelected`,
`scrim`, `pad` (`space.md`), `gap` (`space.sm`), `xs`, `rSm`, `rLg`, `rFull`, `fs`, `fsCaption`, `fsLabel`, `fsTitle`, `wBold`,
`quickMs`, `stdMs`, `emphMs`, `motionCurves`, `staleOpacity`, `shadowDy`, `fam()`, `families`.
Block heights include the shadow: target height + `Theme.shadowDy`. The clock's size is `4 * Theme.fsTitle` on narrow and
`3 *` elsewhere, with `fontSizeMode: Text.HorizontalFit`. Fixed layout sizes (bars 32 and 24, cells, cards) are constants in `Touch.qml`,
one place, so that request R7 can replace them by tokens.

Config the shell needs today (`dev/config.toml`, and what the user is told to set): `theme.density = "airy"`,
`dock.enabled = true`, `dock.pinned`, `quick.tiles`, and for the sandbox `idle.enabled = false`. No new key is made in W116.

## 7. Stages
Each ends with a commit, its tests green and its shots taken; the shell is usable after each.

1. **A phone.** Folder, links, tools (section 3, rows marked 1), Screens (single only), StatusBar, GestureBar (home, sideways,
   tap), Home, Drawer with Keys, Shade with tiles, levels, media and notices, LockScreen, reconnect. Classes `narrow` and `wide`.
   *Usable: unlock, see the state, start apps, switch, change Wi-Fi and volume, read notices, lock.* Until stage 2, a tap or a
   hold on the pill goes home.
2. **Every panel.** Tasks, HeadsUp, LevelToast, SessionSheet, ModSheet, HoldMenu, the controls' pages, adding to and removing from Home.
3. **Keys and states.** Whole keyboard path, FocusRing rules, PolkitSheet, every row of the brief's state table, Japanese, large
   text, insets, rotation with things open, `large`.
4. **The pair.** Roles, Deck with its four pages, panels on the companion, moving windows, dimming, outputs coming and going.
5. **Ready for a device.** Packaging and the Home-Manager option, `dev/niri-example.kdl`, `dev/inputplumber.yaml`, budgets measured
   into docs/BENCH.md, the shots copied to `docs/media/mobile/`, requests filed as rows of docs/CONTRACT-CHANGE.md.

## 8. Test setups (nothing on the user's display)
The real `kurashid` always; for states a sandbox has no hardware for, `dev/overlay.py` stands between it and the shell and lays
the fields of `dev/scenes.json` over its documents (the mock has no launcher rows and no windows, so it could not show the
whole shell). `KURASHI_BIN_DIR` names the binaries; nothing here builds.

| Setup | How |
|---|---|
| Phone, niri | `KURASHI_NIRI_SB_SIZE=1080x2340 KURASHI_NIRI_SB_SCALE=3 KURASHI_NIRI_SB_FRONTEND=frontends/mobile tools/bench/niri-sandbox.sh start frontends/mobile/dev/config.toml <wallpaper>` |
| Phone on its side | the same with 2340x1080 |
| Thor top, niri | 1920x1080, scale 2.25 |
| Thor bottom, niri | 1240x1080, scale 2.5, `KURASHI_MOBILE_SCREENS=companion=<output>` |
| Tablet | 1920x1200, scale 1.5 (1280×800) |
| **Pair** | nested niri has one output, so on the sway sandbox: `dev/sway-pair.sh` runs `tools/bench/sandbox.sh start` and `output-add`, then `swaymsg output HEADLESS-1 resolution 1920x1080 scale 2.25 pos 0 0` and `HEADLESS-2 resolution 1240x1080 scale 2.5 pos 178 480`; roles by `KURASHI_MOBILE_SCREENS`, as headless outputs have no physical size |
| Rotation | nested niri: `niri msg output <name> transform 90` if its window backend takes it, else on sway `swaymsg output … transform 90` |

- Swipes: `wl_pointer.py --serve` with `draw x0,y0 x1,y1 …` (press, move through the points, release); coordinates are the
  sandbox sway's layout px (on niri: the nested output's device px). `draw` waits 30 ms at each point, so ten equal points at the
  end are a hold of 300 ms, and a flick needs few, far points.
- Lock shots and tests lay a made-up `runtime.lock` over the daemon's (scene `lock`): in a sandbox `kurashid` refuses
  `session.lock` without its PAM service. That proves the drawing and the keys, never the unlocking.
- The virtual keyboard does not reach layer surfaces on nested niri; test keys on the sway sandbox with `dev/keys.py` (`wl_keys.py` and the two keys of request 912).
- Real touch, two touchscreens, on-screen keyboards beside the shell and the panel's refresh rate **cannot** be tested here.
  Say so in the report instead of claiming them.

Suites, on `frontend/test-lib.sh` (`real_sandbox`, `real_daemon`, `tk_ipc`, `tk_quiet_config`, `wait_until`, `wait_settled`):
- `test-roles.sh`: `roles.js` cases (one output; two small stacked; two small side by side; phone and television; unknown size;
  each override), the links list, no look, profile or device name in the folder, both languages have the same keys.
- `test-mobile.sh` (acceptance of stages 1–3), 1080×2340 at 3 on sway: Home at rest gives 0 commits in 10 s; a pull of the bar
  opens the shade and `runtime.ui.panel` is `quick`; a pull taken back leaves it `""`; a swipe up from an app focuses an empty
  workspace; typing in the drawer and Enter launches; hold opens tasks, a swipe closes a window; the same by keys; hit areas ≥ 44 px
  from `state()`; a stopped daemon shows the note and a restarted one clears it.
- `test-mobile-pair.sh` (stage 4): launching from the Deck puts the window on HEADLESS-1; panels open on HEADLESS-2; removing
  HEADLESS-2 leaves a working single shell.

- `test-mobile-keys.sh`: every surface by keys alone, and at each step that a ring shows what has the focus. With `SHOTS=1` it
  takes `keys-*`.

## 9. Screenshots
`dev/shots.sh` takes them on niri at full size into `frontends/mobile/shots/`; the ones marked * and a few of the states are in
`docs/media/mobile/` for the user, as WebP at two thirds, shown by its `index.md`. A deck's `tasks` alone has no windows: the
pair shows it. Look: washi unless said; test data only.

- Phone: `home`*, `home-dark`*, `home-empty` (no favourites), `home-media`*, `shade`*, `shade-half` (pull at 50 %), `shade-wifi`,
  `shade-forced`, `drawer`*, `drawer-search`*, `drawer-none`, `tasks`*, `tasks-empty`, `headsup`*, `level`, `session`, `session-armed`,
  `mod-sheet`, `hold-menu`, `lock`*, `lock-letters`, `lock-wrong`, `polkit`, `offline-daemon`, `insets`, `home-ja`*, `shade-ja`,
  `shade-large-text`, `focus-keys`.
- Wide (Thor top): `home`*, `shade`*, `drawer`*, `tasks`*, `lock`*.
- Deck (Thor bottom): `apps`*, `controls`*, `notices`*, `tasks`*, `dimmed`, `lock`.
- Pair, both screens joined in their real arrangement: `pair-home`*, `pair-game`* (a fullscreen window above), `pair-lock`.
- Tablet: `home`, `shade`. Looks: `home` and `shade` in kanso*, material* and one outlined look.

## 10. On the device
`dev/niri-example.kdl`, marked **untested on hardware** until someone has. Output names must be read from `niri msg outputs`
(reports name DSI-1 as the lower panel, DSI-2 as the upper), and the AYN key's name from `wev`: the kernel sends `KEY_F24`, the
keymap decides what niri sees.

```kdl
output "DSI-2" { scale 2.25; position x=0 y=0; focus-at-startup; }
output "DSI-1" { scale 2.5; position x=178 y=480; }
input { touch { map-to-output "DSI-2"; } }
layout { gaps 0; focus-ring { off; } }
window-rule { open-maximized true; }
prefer-no-csd
binds {
  F24 { spawn "kurashi" "act" "quick.toggle"; }
  Mod+Tab { spawn "qs" "-p" "/path/to/frontends/mobile" "ipc" "call" "mobile" "tasks"; }
}
spawn-at-startup "wvkbd-mobintl" "--auto" "--hidden"
```

**The second touchscreen.** niri 26.04 maps all touchscreens to the `map-to-output` output. Its source neither clamps the point nor
does libinput, so a calibration matrix on the lower touchscreen alone can move its points onto the lower output. For the layout
above, x' = 0.58125 x + 0.20859 and y' = 0.9 y + 1 in the upper screen's logical 0–1 range. Written for touch data in the
panels' native portrait axes, as a udev property on the lower touchscreen:
`LIBINPUT_CALIBRATION_MATRIX="0.9 0 1 0 0.58125 0.21016"` when niri lists the panels as turned by 90, or
`"0.9 0 -0.9 0 0.58125 0.20859"` for 270
(https://wayland.freedesktop.org/libinput/doc/latest/device-configuration-via-udev.html). Derived on paper: check it first by touching the four corners. If it fails, run the device
on sway, which maps each touch device by itself (`input <id> map_to_output`) and which `kurashid` supports; the shell is the same.

**Gamepad.** `dev/inputplumber.yaml` maps the D-pad to arrows, A to Enter, B to Esc, L1 and R1 to Page Up and Down, X to Menu, Y to Delete.
Loaded by hand with InputPlumber's `LoadProfilePath`. With it on, games get keys instead of the pad, so it is for the shell and
desktop apps; switching by itself is R6. The built-in pad needs the distribution's kernel (not in the mainline device tree yet).

## 11. Requests to the daemon
W116 files these as rows of docs/CONTRACT-CHANGE.md and builds none of them.

| | Request | Until then |
|---|---|---|
| R1 | Config section `mobile`: `screens` (auto, single, pair), `main`, `companion`, `insets`, `dim_s`, `favourites`, with a Settings page | Environment variables; `dock.pinned` |
| R2 | A document of the outputs: name, geometry, scale, physical size, transform, internal or not, role. `kurashi-compositor`'s `Output` already has the name, geometry and scale | Quickshell's screen list; unknown sizes mean single |
| R3 | Action `output.transform {output, transform}`, rotation lock, the orientation sensor | No rotation control; the compositor turns the output |
| R4 | `runtime.ui.panel = "tasks"` with an action to toggle it, and an `output` for panels | Local state and `qs ipc` (the one exception to rule 12) |
| R5 | `svc.osk` with `osk.show`, `osk.hide`, `osk.toggle` over the running keyboard program | No button; the keyboard follows text fields itself |
| R6 | `svc.gamepad` and InputPlumber's `InterceptMode` while a shell panel has the keyboard | A profile loaded by hand; F24 opens the shade |
| R7 | A `touch` density: `control.height` ≥ 48, and shared components that follow it | `airy` and the shell's own `TouchButton`; shared pages keep some small buttons |
| R8 | The `launcher` query with a limit or paging, so an empty query lists every app | 30 most used, search for the rest, and the view says so |
| R9 | `launcher.launch {id, output?}` that opens on a given output's empty workspace in one step | `workspace.focus`, then `launcher.launch`; a slow app can still open where the focus went meanwhile |
| R10 | `svc.brightness` with a device per output (the Thor has two backlights) | One slider for the device the daemon picked, named by it |
| R11 | `network.connect` with a secret for a new network | The daemon's refusal in the row; a new network has to be saved once with another tool (Settings cannot either) |
| R12 | `fullscreen` on windows; mods saying which forms their surfaces suit | The Deck dims for any window; mods' surfaces are not loaded |

Not for the daemon: niri needs touch mapping per device, and an input-method surface on the lock screen (on its main branch since
November, after 26.04).

## 12. Left for later
The brief's "Later" list; loading mods' surfaces; a first-start guide to the gestures; styles' lock faces; installing on a device.

## 13. Risks, in the order to check them
1. A link seen under two paths makes two Stores: in the first hour, load one mod panel and one shared page and check that both follow a theme change.
2. `Driver` handed from the bar's window to the sheet's: prototype the shade pull first, before any content.
3. Home on the Bottom layer moves with niri's workspaces; look at a swipe home on niri early. If it shows twice in the
   switch, keep it: that is the compositor's own motion.
4. Memory: Home and Deck on two screens with a material on. Measure at the end of stage 1, not in stage 5.

## 14. What building changed
- **The daemon is always the real one**, with an overlay for what a sandbox lacks (section 8).
- **The window of a panel is made at the press**, not at the first moved pixel: made then, the first frame came 53–65 ms after
  the finger had passed the slop; made at the press it comes after 20–33 ms. Until the finger moves the window is empty and
  takes no input; a tap that opens nothing takes it down again.
- **`svc.previews` is subscribed while a window is open**, not only while the tasks show: the daemon takes a picture when the
  focus changes, so a card opened later would have none.
- **Tab goes from control to control**, as everywhere in Qt; the arrows are the quick way across. The brief said groups.
- **The lock's keys are marked, not focused**: on a pair the compositor chooses which locked screen gets the keyboard, and it
  may be the one without keys. The arrows walk a mark over them from either.
- **Home on a pair has no search of its own**: the Deck below it has the apps.
- **Risks of section 13**: one path per file holds (one Store, theme changes reach shared pages); the pull across windows
  works; Home moves with niri's workspace once; the memory is over the aim (docs/BENCH.md "Mobile shell").
- **Found on the way**: nested niri reports a density of 3.937 for its output, which is made up, so a role by physical size is
  tested only as a function; sway gives no pictures of windows; without the daemon the shade does not open, as the daemon owns
  the panels; the search offers a web search for any words unless `launcher.web_search` is empty.
