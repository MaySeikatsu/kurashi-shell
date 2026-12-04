# Sidebars on the top and bottom edges — UX brief (I607, K165)
Status: v1 built in session 36 (a surface of its own, `SidebarSheet.qml`); session 38 (K182) added the key, the bar button,
`layout.toggle` and hover; session 38 (K183) made it the side sidebar turned (`frontend/surfaces/Sidebar.qml`, `side` top
or bottom): every option, mode, join and motion of the side ones. The definition of done below says what is met.
Source, K183: the user — "top/bottom sidebar should behave the same as side ones and offer the same options, option to pin
it, to reserve space and so on … same goes for its behavior and animations".
Source: the user, session 36 — "I also want to add sidebars on the top and bottom of the screen, they could maybe
have different size options, but the shown one from the terminal could be one option, so that it has a full width
option and an option that shows it just over 2/3 of the screen or however large that surface is."

## Job
The side sidebars hold "the rest of the shell" as a tall column. Some things want to be **wide and low** instead: a
terminal, a web page, the wallpaper pictures, a notes page next to a task list. A sidebar on the top or the bottom edge
is that: a sheet that comes out of the edge, as wide as the user says, and holds the same sections and mod panels the
side ones do. It is the terminal's drop-down made general — the same place, the same join, the same sizes — so that
whatever the user likes to have "down there" opens the way the terminal does.

## Others
Looked up on 2026-11-16 (every fact with its source in `docs/ux/edge-sidebars.research.md`; what could not be confirmed
is listed there as such — GNOME, macOS and Windows document no width, height or closing rule for their panels).
- **Caelestia** (Quickshell): a dashboard anchored to the **top** edge and a launcher to the **bottom** edge, both
  centred; they open on hover into the edge zone (a gate per drawer) or by a drag past a threshold, and close when
  the pointer leaves unless a key opened them. One instance per screen.
  https://github.com/caelestia-dots/shell/blob/main/modules/drawers/Panels.qml
- **Noctalia**: every panel is *attached* (against the bar's inward edge, borderless on that side, a layer surface of
  its own) or *floating* (8 px off the edge by default); with two bars on one edge the attachment is ambiguous and
  needs a named anchor bar. Width is a setting (the control centre: 700 px, 600–1200); no panel has a height key.
  https://docs.noctalia.dev/noctalia/v5.4.1/configuration/shell/
- **DankMaterialShell**: popouts "are anchored to the bar and slide out accordingly", on whichever edge the bar is.
  https://duxlabs.dev/docs/dms/layers
- **COSMIC**: panels on any edge; with "Extend panel to screen edges" off a panel "shrinks in width and hugs the
  content, which will be centered"; gap and extend are separate switches; corners at the screen boundary are square.
  https://github.com/pop-os/cosmic-epoch/issues/102
- **KDE Plasma 6**: panels on any edge; 6.0 replaced "Windows Can Cover" with "Dodge Windows", and users miss having
  the clock and tray stay visible. https://community.kde.org/Plasma/Plasma_6
- **Drop-down terminals**: Yakuake defaults to 90 % of the width and 50 % of the height, on the screen that holds the
  pointer, and stays open when the focus leaves (https://lxr.kde.org/source/utilities/yakuake/app/config/yakuake.kcfg);
  Guake: 100 % × 50 %, hiding on focus loss only when asked; ddterm could not give a real width for years — "one of
  the window's dimensions still takes full screen size" (https://github.com/ddterm/gnome-shell-extension-ddterm/issues/129).
- **GNOME, macOS, Windows 11**: no general top or bottom drawer. Their top-edge panels (quick settings, Control
  Centre) hang from the bar's corner at a fixed size; Windows' Widgets board comes from the side.

**Taken.** One sheet type with an edge and a width mode (Caelestia, COSMIC: full, or a centred part); attached to the
bar on its edge, the look's card where there is none (Noctalia's two kinds, chosen by what stands on the edge, not by
a setting); width and height as shares of the screen (the drop-down terminals), with the terminal sheet's own numbers;
click outside and Esc close it, said in the brief (most shells do not document theirs); the screen is the one that
asked, else the focused one (Yakuake's pointer screen is our focused output). **Not taken.** Hover at the edge as the
way in (Caelestia's default for the dashboard): the edge already reveals a hidden bar and the edge modules, and a
sheet half the screen tall that opens by accident is worse than a key. A height the content decides (Noctalia): a
sheet that changes height with its page moves under the pointer.

## Design
- **Where.** `sidebar.top` and `sidebar.bottom`. Each exists only while it has sections (`sidebar.<edge>.sections`,
  empty by default): a shell that does not use them has no window, no key and no command for them.
- **What it holds.** The sections the side sidebars offer and the mods' panels, **one page each with tabs** by default (the
  left sidebar's layout; `sidebar.<edge>.mode = stack` stacks them in one column, as the right sidebar's). A wide sheet
  with every section stacked in one column is a narrow column in a wide box; pages use the width. Side-by-side columns are
  "Later".
- **Size.** *Width* (`sidebar.<edge>.span`): **a part of the edge, centred** (default) or **the whole edge**. A part is
  66 % of the screen's width (`sidebar.<edge>.length`, 30–100, Advanced). The whole edge stops at what stands on the
  left and right edges (a side bar, the frame's band). *Height* (`sidebar.<edge>.height`, 20–95 % of the screen, default
  45, Advanced; per output): the terminal sheet's default, so the two look alike. Its inner edge's grip resizes it (a
  whole percent; double-click resets it; Ctrl+Up/Down while it has the keyboard), as the side ones' width. A panel that
  can fill a height is handed it (`fillHeight`, as in the left sidebar).
- **How it meets the bar.** As a side column meets its neighbours (`sidebar.<edge>.draw`, K71): dynamic — one sheet with
  the bar or the frame's band it hangs from, fillets into it, and across the whole edge its ends joined to the side bars
  or the band (no corners there); connected — the same with straight joins; floating — a gap off every edge, every corner
  rounded, the look's shadow. Under a floating bar it stands a gap off it. It never covers its bar: it starts where the
  bar ends. The neighbours leave their rule out where it joins them, so it comes out of the frame as one sheet.
- **Opening.** `sidebar.toggle {side: "top" | "bottom", output?}`, `sidebar.open`, the commands `> Top sidebar` /
  `> Bottom sidebar` (`sidebar.top.toggle`, `sidebar.bottom.toggle`), `layout.toggle {target: "sidebar:top"}`, the keys
  `keys.sidebar_top` / `keys.sidebar_bottom` (no default combo: the user picks one in Settings › Keys), the bar modules
  `sidebar_top` / `sidebar_bottom` (the page's "Its button in the bar") and, with `sidebar.<edge>.visibility = hover`,
  resting the pointer on the part of the edge the sheet spans (K182: the side sidebars' dwell; it goes 400 ms after the
  pointer left it, never while it holds the keyboard; no click-away layer, as it was not toggled). K183: `visibility`
  takes the side sidebars' four values — `always` and `empty_desktop` too — and the pin in its tab row pins it on that
  output (`sidebar.<edge>.pinned`). Pinned (or always shown), it keeps its space (`sidebar.<edge>.reserve`: automatic
  keeps it while pinned, on also while it is out on hover): windows tile under (over) it. Without sections the action is refused with the reason the left sidebar gives
  ("no sections"). One at a time with the Stage's cards, the launcher and the other sidebars; it opens on the output
  that asked, else the focused one, and stays there while open.
- **Closing.** Esc, the same toggle, a click outside it, `sidebar.close`, `ui.close`, anything else that opens.
- **Defaults** (and why): hidden — hover is opt-in: the edge also reveals a hidden bar and the edge modules there (K165's
  reason, kept for the default). Pinning a sheet of 45 % keeps that much space: the user's choice, with the height to
  make it a strip.

## States
closed (no window) · opening / closing (the slide out of the edge; cut when motion is off) · open · no sections (no
sidebar: the action is refused and says why) · a section whose mod is off or not loaded (its tab is skipped; with none
left the column says which and why, with the way to the setting — the left sidebar's own empty state) · daemon away
(the Store's veil) · a narrow output (the part is never under 30 % of the width; the sheet never exceeds the output) ·
two outputs (one sheet, on the asking output) · a top sheet on an output whose bar is at the bottom (it hangs from the
bare top edge as the look's card; the bottom one joins the bar).

## Keyboard and a11y
The sheet takes the keyboard on demand when it opens. Tab walks the tabs and the page; Ctrl+PageUp / Ctrl+PageDown
switch pages (the left sidebar's keys); Esc closes. Every tab is a Tab stop with its name; the page's controls bring
their own names. State is never colour alone (the chosen tab carries the tab bar's mark).

## Motion
The side sidebar's (K183): it slides out of its edge on the theme's spring (or the expressive curves), its fillets and
content with it, interruptible; the motion forms the look gives a sidebar (`theme.motion.form.sidebar`: roll, fold, crt,
expand, iris …) open and close it. Motion off: a cut. Idle open: 0 frames.

## Multi-output
One window, on the asking output. A per-output bar edge is honoured (the sheet reads `runtime.layout` for its output).

## Fit and budget
Island / Stage: exclusive with the Stage's cards and the launcher (the daemon's `runtime.ui.sidebar`). Sidebars: one
surface (`Sidebar.qml`), the same sections, tab column (`LeftColumn`), open-on-output rule (`OpenOn`), pin, grip and
kept window (B102). Its space: its own window holds the zone, placed after its edge's and the side edges' holders, so they
keep their length (K183). Settings: page Sidebar, sections "Top sidebar" and "Bottom sidebar"; the share, the height,
the pin, the space and the draw mode are Advanced.
Budget: closed = no window and no subscription (a kept window for a minute, unmapped, as the side ones); open = one
layer window; its sections watch their documents only while it is open.

## Definition of done
- [x] a top sheet under a top bar joins it; on a bare edge (the bottom, with the bar on top) it is the look's card. Not seen: a bottom sheet under a bottom bar
- [x] part (66 %) and full widths, at the default height (other heights not looked at)
- [x] a mod panel (Tasks) and core sections (Calendar, Notifications) show as pages; a panel that fills the height is not checked
- [x] Esc, the toggle and a click outside close it; closed = no window (`frontend/test-sidebar-sheet.sh`)
- [x] refused without sections, with the reason
- [x] seen on nested niri in light and dark (the default look)
- [x] a suite: opens, the page is drawn, closes, no window after; the key, the bar button, `layout.toggle` and hover
  (`frontend/test-sidebar-sheet.sh`, K182)
- [x] K183: pinned, a window tiles under it and has the space again when unpinned; the grip deepens it; floating stands a
  gap off the bar (the suite); seen on nested niri: across the whole edge joined to the frame's side bands with no corners
  and no rule between them (washi, and kanso with the line chrome's outline), pinned with the side bands whole beside it,
  its slide out of the bar, a look's motion form (terminal: crt), the bottom one
- [x] the web dock's page inside a top sheet across the whole edge (`mods/webdock/test/test-sidebar.sh` step 5b)

## Later
Side-by-side columns in a wide sheet · "as wide as what it holds"
(a panel's own width) · a swipe from the edge · the terminal's sheet as a section of it.
