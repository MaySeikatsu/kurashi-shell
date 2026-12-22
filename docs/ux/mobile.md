# Mobile shell — UX brief

Status: implemented (functional) on the experimental branch (W115, W116, row I695; built as [mobile-build.md](mobile-build.md)
says; pictures: [docs/media/mobile](../media/mobile/index.md)). Not seen on a device yet.

## Job
Kurashi on devices held in the hands: phones, small tablets, gaming handhelds with one or two screens. Everything is
reachable with a thumb, and again with a D-pad and with a keyboard. It is the same `kurashid`, the same looks and the same
mods' data; only the frontend differs (`frontends/mobile/`). One screen is the default. A device with two small screens, one
above the other, gets the **pair** layout: the app keeps the upper screen, the shell lives on the lower one.

Words used here: **main** = the screen apps open on; **companion** = the second screen of a pair; **px** = logical px (after
the output's scale) unless "device px" is said.

## The devices (sources)

| | AYN Thor, top | AYN Thor, bottom | Reference phone |
|---|---|---|---|
| Panel | 6 in AMOLED | 3.92 in AMOLED | about 6.5 in |
| Device px, as held | 1920×1080 | 1240×1080 | 1080×2340 |
| Refresh | 120 Hz | 60 Hz | 60–120 Hz |
| Density | 367 ppi | 419 ppi | about 400 ppi |
| Scale we set | 2.25 | 2.5 | 3 |
| **Logical px** | **853×480** | **496×432** | **360×780** |
| 44 px is | 6.9 mm | 6.7 mm | 8.4 mm |
| Touch | yes | yes | yes |

- Panels, battery (6000 mAh), controls (Hall sticks and triggers, D-pad, ABXY, Start/Select, shoulder buttons, gyro, rumble):
  https://droix.net/product/ayn-thor/ ,
  https://www.notebookcheck.net/AYN-Thor-dual-screen-handheld-begins-shipping-but-only-the-Snapdragon-8-Gen-2-version.1138344.0.html ,
  https://heldgames.com/reviews/ayn-thor
- **Orientation:** both panels are natively portrait and mounted turned by 90°; there are two separate FocalTech
  touchscreens, the lid is `SW_LID`, the AYN key is `KEY_F24`. From the mainline device tree, which does not have the
  built-in gamepad and the LEDs yet: https://ratatoskr.run/linux-devicetree/2026/07/17326746/t ,
  https://lkml.iu.edu/hypermail/linux/kernel/2603.2/15631.html
- **Linux on it today:** ROCKNIX (sway), Thorch (Arch ARM, Plasma above and a "Bottom Deck" below, early), Pocknix (beta:
  controls, audio, Wi-Fi, Bluetooth, sleep and lid work; display corruption around session switches is open):
  https://github.com/thorch-os/thorch , https://github.com/shuuri-labs/pocknix-os/issues/68 ,
  https://github.com/dlzwz/THOR-ROCKNIX-KEYBOARD . Plasma's gestures misbehave with its two screens (same Pocknix issue).
- **niri 26.04 on it:** nobody we found has reported it. It reads the panel orientation, so the panels should come up the
  right way round. It maps **every** touchscreen to one output (`input { touch { map-to-output } }`; per-device configuration
  is only planned: https://niri-wm.github.io/niri/Configuration%3A-Input.html ), so the second panel's touch needs the
  workaround in mobile-build.md "On the device". That workaround is reasoned from the source, not yet seen on hardware.

## How others do it

| Shell | What is worth knowing | What we take |
|---|---|---|
| **Android** | Back is a swipe from a side edge, home a swipe up, overview a swipe up and hold; apps cannot opt out of home (https://developer.android.com/training/gestures/gesturenav). System bars: https://developer.android.com/design/ui/mobile/guides/foundations/system-bars | Home, hold for tasks, sideways to switch |
| **iOS** | 44 pt targets, content kept clear of the sensor housing and the home indicator (https://developer.apple.com/design/human-interface-guidelines/layout) | 44 px targets, insets |
| **GNOME Shell mobile** | A vertical swipe opens the overview, a horizontal one switches apps, both interruptible; one overview for launching and switching; quick settings and notifications in one menu; search in one column (https://blogs.gnome.org/shell-dev/2022/09/09/gnome-shell-on-mobile-an-update/) | One shade for tiles and notices; travel follows the finger |
| **Plasma Mobile** | Task switcher as one row of thumbnails, newest first; swipe on the navigation bar switches apps; one stroke can open the full quick settings (https://plasma-mobile.org/2022/06/28/plasma-mobile-gear-22-06/) | One row of cards; one stroke opens the whole shade |
| **Phosh** | Top panel, bottom home bar, squeekboard as its keyboard (https://phosh.mobi/ , https://gitlab.gnome.org/World/Phosh/squeekboard); switching apps by swiping its home bar is still a draft (https://gitlab.gnome.org/World/Phosh/phosh/-/merge_requests/1341) | The keyboard is a separate program |
| **Lomiri** | Launcher from the left edge; the right edge switches apps on a short drag and shows all on a long one (https://en.wikipedia.org/wiki/Lomiri) | Short and long travel of one gesture mean near and far |
| **Sailfish OS** | Running apps are covers on Home; an edge swipe can peek and go back without letting go (https://sailfishos.org/design/gestures/) | Every gesture can be reversed before release |
| **Android on dual-screen handhelds** | The top is the primary screen, the lower one holds a companion or a second app (https://retrogamecorps.com/2025/10/27/dual-screen-android-handheld-guide/). ES-DE Companion: artwork, app drawer, dock of 2–5 apps, long press for the other screen, and a dim or black lower screen while a game runs (https://github.com/RobZombie9043/es-de-companion/blob/master/USERGUIDE.md) | The pair layout, "open on the other screen", dimming the Deck |
| **Thorch's Bottom Deck** | Sliders, toggles, window switcher and a split keyboard on the lower screen (https://github.com/thorch-os/thorch) | The Deck's pages |
| **ES-DE, Daijisho** | Whole-screen lists driven by the D-pad, one obvious focus; Daijisho uses one screen (the Retro Game Corps guide above) | Large visible focus, no pointer needed |
| **Steam Deck (gamescope)** | One button opens the main menu, one opens Quick Access over the running game (https://docs.bazzite.gg/Handheld_and_HTPC_edition/Steam_Gaming_Mode/) | One hardware key opens the shade over a game |

Target sizes: Apple 44 pt, Android 48 dp, WCAG 2.5.8 at least 24 px and 2.5.5 (AAA) 44 px
(https://www.allaccessible.org/blog/wcag-258-target-size-minimum-implementation-guide).

## Design

### Size classes
The class comes from an output's logical size, never from a device name, and is worked out again when the size changes.

| Class | Rule (first match) | Example |
|---|---|---|
| `large` | shorter side ≥ 600 px | tablet |
| `deck` | longer / shorter side < 1.35 | Thor bottom, 496×432 |
| `wide` | width > height | Thor top, 853×480; a phone on its side |
| `narrow` | everything else | phone, 360×780 |

`large` uses the `wide` layouts with content held to 840 px, centred. The class picks the layout; the role (main or
companion) picks the content: a `deck`-shaped screen that is alone is a normal single screen.

### Common measures
- Targets are at least 44×44 px, tiles, rows and keys mostly 48–64 px (the shared tile is at least 56 high); 8 px between targets (`Theme.gap`, `space.sm`).
- Side margin 16 px (12 px on `deck`), plus the inset of the screen's notch or corners.
- Two exceptions, both at a screen edge: the status bar (32 px) and the gesture bar (24 px). They are swipe zones, each is
  one target over the whole width, and everything they do has a 48 px button elsewhere (the shade's footer). Letter keys of
  the in-shell keyboard are 33×48 px on `narrow`, as on every phone; a press shows the key enlarged and counts on release.

### Surfaces

| Surface | Layer | Exists | Size |
|---|---|---|---|
| Status bar | Top | always, every screen | full width × 32, keeps that zone |
| Gesture bar | Overlay | always; in a pair only on the companion | full width × 24, keeps that zone |
| Home (main, single) or Deck (companion) | Bottom | always, asleep while an app covers it | full screen |
| Shade, drawer, tasks, session sheet, mod sheet, menu | Overlay | only while open or being pulled | full screen or sheet |
| Heads-up notice, level | Overlay | only while shown | 56–120 high |
| Lock | session lock | only while locked | full screen |

At rest that is three mapped surfaces on a screen, two on the main screen of a pair. No Overlay surface rests on the
main screen of a pair, so a fullscreen game has it to itself.

**"Home" is the empty workspace.** Apps open maximised, each on a workspace of its own; Home lies on the Bottom layer and
shows where no window is. Going home focuses the screen's empty workspace. Nothing is minimised or hidden by the shell.

### Single screen, narrow: 360×780

```
Home                                     Shade (pulled down fully)
+--------------------------------------+ +--------------------------------------+
| 14:32                  (ico) 82% [#] | | 14:32  Mon 21 Dec           82% [#]  | 48
+-------------------------------- 32 --+ +--------------------------------------+
|                                      | | +----------------+ +---------------+ |
|  14:32                               | | | (o) Wi-Fi      | | (o) Bluetooth | | 56
|  Monday, 21 December            148  | | |     home-wifi >| |     Off      >| |
|                                      | | +----------------+ +---------------+ |
| +----------------------------------+ | | +----------------+ +---------------+ |
| | > Track title - Artist   |<  || >|| | | (o) Do not d.  | | (o) Night     | | 56
| +----------------------------------+ | | +----------------+ +---------------+ |
|                                  64  | | +----------------------------------+ |
|  [ico]    [ico]    [ico]    [ico]    | | | (vol) ==========o------      62% | | 56
|  Files    Web      Mail     Music    | | +----------------------------------+ |
|                                      | | | (sun) ======o----------      40% | | 56
|  [ico]    [ico]    [ico]    [ico]    | | +----------------------------------+ |
|  Notes    Maps     Term     Photos   | | | now playing                      | | 64
|                          96 per row  | | +----------------------------------+ |
|  (up to 3 rows of 4, cell 82x96)     | |  Notices                  Clear all  | 44
|                                      | | +----------------------------------+ |
| +----------------------------------+ | | | Mail   New mail               x  | |
| | (search) Search apps             | | | | swipe sideways to dismiss         | | (scrolls)
| +----------------------------- 52 -+ | | +----------------------------------+ |
|                                      | | [Home] [Tasks] [Lock] [Set] [Power]  | 56
|                =====                 | |                =====                 | 24
+--------------------------------------+ +--------------------------------------+

Drawer / search                          Tasks
+--------------------------------------+ +--------------------------------------+
| 14:32                      82% [#]   | | 14:32                      82% [#]   | 32
| +----------------------------------+ | |                                      |
| | (search) fire|                 x | | 52                                    |
| +----------------------------------+ | |    +--------------------------+  +---|
|  [ico]  Firefox                      | |    | [ico] Firefox         x  |  |   | 48
|         Web browser              56  | |    +--------------------------+  |   |
|  [ico]  Firewall                     | |    |                          |  |   |
|         Settings                 56  | |    |      last-seen still     |  |   |
|                                      | |    |        252 x 420         |  |   |
|  (empty query: grid of the most      | |    |                          |  |   |
|   used apps, 4 columns)              | |    +--------------------------+  +---|
|--------------------------------------| |                                      |
|  q w e r t y u i o p             48  | |      swipe up on a card closes it    |
|   a s d f g h j k l              48  | |                                      |
|  ^  z x c v b n m   <-           48  | |       ( Close all )   ( Home )       | 48
|  123    space           go       48  | |                =====                 | 24
+--------------------------------------+ +--------------------------------------+
```

### Single screen, wide: 853×480

```
Home
+-----------------------------------------------------------------------------------+
| 14:32                                                             (ico)  82% [#]  | 32
|                              |  [ico]     [ico]     [ico]     [ico]     [ico]     |
|  14:32                       |  Files     Web       Mail      Music     Notes     | 104
|  Monday, 21 December         |                                                    |
|                              |  [ico]     [ico]     [ico]     [ico]     [ico]     |
|  +------------------------+  |  Maps      Term      Photos    Steam     Emu       | 104
|  | > Track title          |  |                                                    |
|  |   Artist   |<  ||  >|  |  |  (up to 3 rows of 5, cell 104x104)                 |
|  +------------------------+  |  +----------------------------------------------+  |
|           280                |  | (search) Search apps                         |  | 52
|                                       =====                                       | 24
+-----------------------------------------------------------------------------------+
Shade: two columns, each 402 wide and scrolling by itself
+-----------------------------------------------------------------------------------+
| 14:32  Monday, 21 December                                           82% [#]      | 48
| +------------------+ +-----------------+ |  Notices                    Clear all  | 44
| | (o) Wi-Fi       >| | (o) Bluetooth  >| | +------------------------------------+ |
| +------------------+ +-----------------+ | | Mail   New mail                 x  | |
| | (vol) =========o------            62% | | +------------------------------------+ |
| | (sun) =====o----------            40% | |                                        |
| | now playing                           | |   [Home] [Tasks] [Lock] [Set] [Power]  | 56
|                                       =====                                       | 24
+-----------------------------------------------------------------------------------+
Drawer: results left (402), in-shell keyboard right (402, keys 38x48). Tasks: cards 340x250.
```

### Pair: main 853×480 above, companion 496×432 below

```
+-----------------------------------------------------------------------------------+
| 14:32                                                             (ico)  82% [#]  | 32
|                                                                                   |
|     the app (a fullscreen game covers the status bar too);                        |
|     with no app: Home without its search field and pill                           |
|                                                                                   |
+-----------------------------------------------------------------------------------+
                 +--------------------------------------------------+
                 | 14:33                               82% [#]      | 32
                 | [ Apps ] [Controls] [Notices 2] [ Tasks ]        | 48
                 |  [ico]    [ico]    [ico]    [ico]    [ico]       |
                 |  Files    Web      Mail     Music    Notes       | 104
                 |  [ico]    [ico]    [ico]    [ico]    [ico]       |
                 |  Maps     Term     Photos   Steam    Emu         | 104
                 | +----------------------------------------------+ |
                 | | > Track title - Artist          |<   ||   >|| | 64
                 | +----------------------------------------------+ |
                 |                      =====                       | 24
                 +--------------------------------------------------+
Controls page: tiles 2 x 232 wide, 56 high, two rows, then two level rows (scrolls)
Notices page: the shade's notice list.   Tasks page: one row of cards 200 x 200, main's first
```

Rules of the pair:
1. **The app has main.** Launching from the Deck opens the app on main. Long press on an app offers "Open here".
2. **Shell panels open on the companion**: launcher, quick settings, notices, session, levels, heads-up notices. The one
   exception is the shade pulled by hand from main's own status bar: it opens where it was pulled.
3. An app on the companion covers the Deck; the gesture bar brings the Deck back. A task card's long press offers "Move to
   the other screen".
4. The pill acts on the companion when an app is open there, else on main.
5. After 30 s without a touch while main has a window, the Deck dims to a clock and the levels on the ground colour (AMOLED,
   and glare beside a game). A touch wakes it and does nothing else.

### Which screen is which
1. The user's word, when given (`KURASHI_MOBILE_SCREENS` until the daemon has the setting).
2. Exactly two outputs, both with a known diagonal of at most 9 in, one directly above the other (their horizontal spans
   overlap by at least half): a pair; the upper one is main.
3. Anything else: single. The shell is on the first output at start and stays there; other outputs get a status bar only.
   An unknown physical size counts as "not small", so a phone on a television never becomes a pair by accident.

When an output comes or goes the roles are worked out again; open panels close first (`ui.close`).

### Gestures

| Where | Gesture | Result |
|---|---|---|
| Status bar | drag down, or tap | shade |
| Shade | drag up on empty ground or the handle, tap on the scrim, Esc | closes |
| Gesture bar | swipe up | home; on Home already: the drawer |
| Gesture bar | swipe up at least 72 px and rest for 180 ms | tasks |
| Gesture bar | sideways, at least 60 px | previous or next window on that screen |
| Gesture bar | tap | tasks (the way without a drag) |
| Home | swipe up | drawer |
| Home | long press on an app | menu: Open on the other screen (pair), Remove from Home |
| Task card | tap / swipe up / long press | focus / close / menu |
| Notice | tap / swipe sideways | its default action / dismiss |
| Deck | sideways | next page |

A drag starts after 8 px along its axis. The surface follows the finger at once and can be taken back. On release it goes the
way the finger was moving when faster than 400 px/s, else to the nearer end (40 % of the way opens). A second finger is
ignored. **There is no system "back" gesture**: Wayland has no such request, and sending a fake key to an app would be a
guess. Inside the shell, a drag down, Esc or the button closes.

### Gamepad and keyboard
The shell understands keys only. A gamepad reaches it through InputPlumber, which has a definition for the Thor and can
turn buttons into keys (https://github.com/ShadowBlip/InputPlumber , https://shadowblip.github.io/InputPlumber/usage/).

| Key | Gamepad | Does |
|---|---|---|
| Arrows | D-pad | move the focus; a slider: Left and Right change it by 5 % |
| Enter | A | press |
| Esc | B | up one level, then close |
| Tab, Shift+Tab | – | next, previous control |
| Page Up, Page Down | L1, R1 | page of the Deck or column of the shade |
| Menu, Shift+F10 | X | the long-press menu |
| Delete | Y | close the task, dismiss the notice, remove from Home |
| letters | – | typing on Home or in the drawer starts a search |
| F24 | AYN key | shade (bound in the compositor) |

Focus is always visible (`FocusRing`, at least 2 px) once a key was used, and hidden again by a touch. An open panel takes the
keyboard; Home and the Deck take it when focused. A game keeps the pad: until the daemon can switch InputPlumber's mode, only
the F24 key reaches the shell from inside a game, and the user maps the pad (stated in the build plan).

### Text input
- **Apps:** a separate on-screen keyboard. `wvkbd --auto` is recommended: it follows text fields through input-method-v2 and
  keeps a zone, so apps move up (https://github.com/jjsullivan5196/wvkbd). Squeekboard is the alternative. niri has the
  protocols but no keyboard of its own (https://github.com/niri-wm/niri/discussions/2909).
- **The shell:** its search, the lock and the password sheet draw their keys inside their own surface. On niri 26.04 an
  input-method surface cannot show on the lock screen (https://github.com/niri-wm/niri/issues/4899), so the lock must bring its
  own keys anyway. A physical keyboard works everywhere at the same time.
- The shell shows no keyboard button until the daemon can say whether a keyboard runs (Shōjiki).

### Lock

```
narrow 360x780                            wide 853x480
+--------------------------------------+  +---------------------------------------------------+
|               14:32                  |  |                          |      ( . . . . )       |
|         Monday, 21 December          |  |   14:32                  |    [ 1 ]  [ 2 ]  [ 3 ] |
|   2 notices                          |  |   Monday, 21 December    |    [ 4 ]  [ 5 ]  [ 6 ] |
|            ( . . . . )               |  |                          |    [ 7 ]  [ 8 ]  [ 9 ] |
|      message / "try again in 12 s"   |  |   2 notices              |    [abc]  [ 0 ]  [ <- ]|
|       [ 1 ]   [ 2 ]   [ 3 ]          |  |   message                |    [       OK        ] |
|       [ 4 ]   [ 5 ]   [ 6 ]          |  +---------------------------------------------------+
|       [ 7 ]   [ 8 ]   [ 9 ]          |   keys 96 x 56, 8 between
|       [abc]   [ 0 ]   [ <- ]         |
|       [          OK         ]        |  Pair: the keys are on the companion, main shows the
+--------------------------------------+  clock only; either screen's touch wakes both.
```

The digits come first, "abc" switches to letters. The secret is the account's password as PAM checks it: a digits-only one makes
the pad enough. Notices show only their number, never their text.

### Rotation, notches, corners
- The compositor turns the output (`niri msg output <name> transform`, by hand or by a daemon such as
  https://github.com/zhangmq/iio-niri-toggle). The shell sees a new size, picks the class again and keeps what was open: page,
  query and scroll position live above the layout. There is no crossfade; the compositor's own transition is enough.
- No rotation button until the daemon can read and set the transform.
- Insets (top, right, bottom, left) keep content off notches and round corners; grounds and scrims still fill the screen. A
  top inset above 32 px makes the status bar that high. Until the setting exists: `KURASHI_MOBILE_INSETS`, default none. The
  status bar's content starts 16 px in, which clears usual corner radii.

### Look and motion
- Everything comes from tokens, `Block`, `Icon`, `Label` and decor slots; no look's name appears in the code.
- Sheets run on `Driver` with `Theme.motionCurves`; a drag uses `track` and `release`. Presses use `Theme.quickMs`, page changes
  `Theme.stdMs`. Motion `none`: a drag still follows the finger, the release cuts.
- Never animated: blur, shadows, anything while an app covers it.

## States

| State | What shows |
|---|---|
| Daemon not reachable | Status bar: clock area empty, "Reconnecting…"; the last values at `Theme.staleOpacity`, controls inert. A locked screen stays locked and says so. Home keeps its icons, a launch is refused in place |
| Loading | Under 300 ms nothing; then `LoadingText` in the panel's place. No skeletons |
| Home without favourites | The most used apps fill the grid under the line "Most used"; "Add to Home" is in the long-press menu |
| Drawer, empty query | The most used apps (the daemon answers at most 30) and the line "Search finds the rest" |
| Drawer, nothing found | "No matches" |
| No notices | "Nothing new" |
| No windows | Tasks: "Nothing open" and Home |
| No picture of a window | The app's icon on the card; never an old picture passed off as live: all stills carry "last seen" to screen readers |
| No player | No media row; the space closes |
| Service missing (Bluetooth, brightness, battery) | The tile stays, dim, with the reason; a level without a device is left out; no battery: no battery sign |
| Forced value | Tile inert with "Set by …" (the shared tile does it) |
| Wi-Fi needs a password | The daemon's refusal in the row. No password field: the daemon joins saved networks only (request R11), and the row says so |
| Action refused | The daemon's message where the press was, until the next press; never a silent failure |
| Wrong password, wait, no PAM service | The daemon's message; the keys are inert during the wait and the count runs down |
| Low battery | The sign turns `Theme.error` at 10 %; the daemon's own notice comes through the island document |
| Offline (network) | The network sign struck through; nothing else changes |
| Long Japanese text, large type | Tile and row heights grow with the text; grids lose a column before text is cut |

## Accessibility
- Every control has `Accessible.role` and `Accessible.name`; tiles say their state, levels their percentage.
- Every gesture has a button or a tap that does the same, and every tap a key.
- `accessibility` settings of the daemon (large text, reduced motion, contrast) arrive as tokens and need no code here.
- Nothing depends on a long press alone: the menu key and the panel's own buttons reach it.

## Budgets (acceptance)

| | Budget |
|---|---|
| Frames at rest, 30 s, any page, app open or not | 0, except the clock's minute turn on a visible clock (one commit a surface) |
| Frames of Home while a window covers it | 0, and no timer |
| Mapped surfaces at rest | ≤ 3 a screen, ≤ 2 on main of a pair |
| PSS of the frontend, one screen, material off | ≤ 110 MiB aimed at, ≤ 150 MiB required (docs/BENCH.md) |
| Second screen | ≤ +12 MiB (its content differs from main's) |
| PSS growth, 20 openings of shade, drawer and tasks | ≤ 2 MiB |
| Finger to first moved frame | ≤ 2 frames at 60 Hz |
| CPU at rest, daemon and frontend | < 0.5 % |
| Subscriptions at rest | `theme`, `i18n`, `runtime.ui`, `runtime.lock`, `runtime.osd`, `svc.workspaces`, `svc.clock`, `svc.power`, `svc.network`, `svc.notifications`, `runtime.island.main`, `mods`, `config`; the rest only while seen |

## Definition of done
- [x] Every surface above in `narrow` and `wide`, the Deck in `deck`, the pair together: screenshots in washi and flat looks,
      light and dark, English and Japanese (list in mobile-build.md).
- [x] Every row of "States" drawn; shot, but for "Loading", a refused action and the Wi-Fi password.
- [x] Every gesture works with a pressed pointer drag in the sandbox, including one taken back half way.
- [x] Every surface operated by keys alone; the focus is visible in the shots (`test-mobile-keys.sh`).
- [x] No target under 44 px but the exceptions named here (a test measures them; the shared pages' own small keys are R7's).
- [x] Turned from 360×780 to 780×360 and back with a panel open: nothing is lost.
- [x] Budgets measured and written down (docs/BENCH.md "Mobile shell"); idle 0 frames on every page. **Missed:** the second
      screen's memory; the 110 MiB aimed at.
- [x] No device name, look name or profile name in `frontends/mobile/` (a test greps).
- [ ] On hardware (the user): both touchscreens, the F24 key, sleep and lid, an evening on battery. The sandbox shows none of these.

## Later
Editing the grid by dragging; two apps side by side on `large`; mods' own mobile layouts; lock faces for touch; haptics; phone
functions (calls, SMS, modem signal); game artwork on the Deck; a split keyboard on the companion for the app on main.
