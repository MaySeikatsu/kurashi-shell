# Settings app, mods and pickers — UX brief
Status: agreed (lead, session 5) — functional base merged (W9-config-profiles, W10-settings); UX pass: card W13-settings-ux

## Job
Change anything the shell does, understand *why* a value is what it is, and undo freely. Kurashi's edge over every
other shell is provenance (K21): each row knows its source, what overrides it, and why a control is inert. The UI
must make that visible without becoming noisy, and treat mods as first-class citizens (K25).

## References (research 2026-10-09, cited)
- **VS Code settings**: modified-bar on changed rows, `@modified` filter, per-setting gear (Reset, Copy setting link),
  `@haspolicy` and a policy diagnostics view (current vs enforced), profiles with preview and review-on-import,
  theme picker previews on Up/Down and commits on Enter.
- **KDE System Settings**: opt-in "Highlight changed settings"; kiosk-locked controls hidden or pinned (pitfall:
  inconsistent); Get New Stuff; defaults without preview (bug 145741).
- **GNOME**: panel-level search only (per-setting search requested, gitlab #2150); dconf-locked extension dimmed but
  still toggleable via CLI (issue 6045 — "dimmed is not enforced"); HIG: drop-downs for long lists, never < 3 items.
- **Firefox policies**: locked prefs; "managed by your organization" banner (also for NixOS-declared prefs) — generic
  banners hide the source (pitfall); add-on updates that add permissions are held for approval.
- **COSMIC design**: one scrollable search list across panels, "Related settings" cross-links.
- **DMS / Noctalia**: plugin scan + toggle + restart; plugins run with full session permissions.
- **WAI-ARIA APG**: switch pattern, select-only combobox, grid; WCAG 2.5.7 (no drag-only), 1.4.1 (no colour only).

## Beyond the basic job — what Settings can become
1. **Provenance you can read**: each row's chip names the layer ("Kanso profile", "you", "Nix: programs.kurashi.
   settings.theme.palette", "accessibility"); hovering shows the full `cfg.why` stack; inert rows say why in one
   line with a link to the controlling key ("Controlled by High contrast → open").
2. **"Changed" view**: a sidebar filter "Changed from default" listing every user/profile-set key across pages,
   with per-key and per-page reset that *previews the diff* first (dry-run apply exists).
3. **Live preview for visual keys**: palette, scheme, fonts, radius, bar edge preview on focus (Up/Down) and
   commit on Enter as one undo step; Esc reverts (VS Code pattern, plus Esc).
4. **Search that lands on the row**: results show breadcrumb "Appearance › Colours › Palette", Enter scrolls and
   flashes the row; deep links `kurashi settings <key>` (CLI) open it; "Copy setting link".
5. **Mods as citizens**: a mod page shows on/off first, then "Running now: …", capabilities and cost, its settings,
   its contributions (slots, faces, widgets — "Adds: weather in the clock view, a bar widget") with jump links to
   where they appear; "Changed on disk: Reload" when a manifest changes; enable refused → the error in the page.
6. **Profiles as stories**: header "Kanso · 3 settings differ — Show / Save / Revert"; profile cards with origin
   (bundled, yours, imported); load = preview diff → apply; a profile saved here is a snapshot (K167): a load restores every setting of its
   sections, the user's own packs it names and what the mods keep (the wallpaper), and lists what was not restored;
   export carries everything (home paths as `~/`); import reviews first; Nix-forced keys listed as "not applied: set
   by Nix".
7. **Related settings**: footer links between pages that interact (Island ↔ Notifications ↔ Quick settings).

## Design
- Window: sidebar (search on top, core + mod pages alphabetical with state marks, then "Changed", Mods, Profiles) +
  page. Rows: label/help left, control right, provenance chip + reset under the control.
- Controls: 2 options → switch; 3–5 visible → segmented; long or dynamic → dropdown (select-only combobox: type-ahead,
  greyed options with reason as a second line, Esc cancels); ordered subsets → **vertical** pick list (rows with
  move up/down buttons, Alt+Up/Down, remove, "Add…" dropdown; one provenance for the list; never horizontal).
- Mod page header: name, on/off switch (inert + "Set by Nix" when forced), status line, description, "Adds:" list.
- Focus ring visible on every control state (the ON-switch issue fixed in the shell's ToggleSwitch applies here).

## States
default · profile · user · nix-forced (read-only, no reset, names the option) · inert (requires / mods.disabled /
restart pending / choice unavailable) · invalid input (inline, keeps the typed text) · preview (uncommitted) ·
undo/redo after external change (CLI) · empty search (names its scope) · mod: available / loaded-off / on / running
/ enable failed / invalid / removed while on · ja copy lengths.

## Fit and constraints
Settings is a thin view over `schema.settings`, `config`, `mods` (rule 1); all diffs and previews come from the
daemon (dry-run apply, `cfg.why`). New contract needs: `cfg.why` in Settings already exists; "changed" listing can be
derived from the `config` doc's provenance (no new contract); deep link = an argument to the settings app.

## Definition of done
- [ ] provenance chip names the layer incl. Nix option path; hover shows the stack
- [ ] "Changed" view with per-key / per-page reset and diff preview
- [ ] live preview for palette/scheme/font/radius (focus → preview, Enter → commit, Esc → revert)
- [ ] search lands on the row; `kurashi settings <key>` opens it
- [ ] mod page: switch, running, capabilities, "Adds:" with links, enable errors
- [ ] vertical pick list with keyboard reorder; dropdown with greyed reasons
- [ ] profiles: differ count, preview, export/import review
- [ ] screenshots of all states; keyboard-only run through every page

## Later
Related-settings links · per-slot ordering UI (K28) · settings sync across machines · a11y audit with Orca.

## Appearance blocks (W29, K53; brief: docs/ux/looks.md "Settings")
- A row whose offers are appearance packs (`choices_from` = `styles`, `looks`, `palettes`: the keys of `theme.previews`)
  leaves its section on its page and opens the page as a block of its own (`SettingRow { stacked }`): the card's title
  is the setting's name, its first line says what the kind is (`settings.appearance.<source>.what`), the cards take the
  full width, the provenance chip and Reset sit under them. A block can take companion rows with it (display map
  `packCompanions` in `SettingsPages`: the scheme switch sits with the palette). In a search they are plain rows.
- Cards by category (`PackCards`): chips with counts for the offers' `group`s, one open (the current pack's until a chip
  is opened; a new pack in effect opens its own), offers without a group (None) as plain cards in front. Styles and
  looks are applied by their actions (`Store.pickPack`; "None" only sets the style); their arrows move the focus only.
- "Differs from the style" (`StyleDiffers`) under the Style block, from `theme.appearance.overrides`; Reset applies
  the style again. Provenance words: `style:<n>` → "From the style Washi", `look:<n>` → "From the look …", a value a
  style only recommends (the scheme) → "Recommended by the style …".
- Search: Return lands on the first row whose name has the query, else the first hit ("palette" lands on Palette,
  not on the Style whose help names a palette).
- A watched document is dropped a moment after its last viewer goes, unless a view watches it again in the same turn
  (a page rebuilt from a search keeps its previews, and the keyboard focus its card).
- Shots: `settings/shots/appearance/` (washi, sekai, win95 pages; each category of styles and looks; the "differs" line;
  a look over the style; the palette block in dark).

## Section cards (K48 (5), I104; W24-desk-settings)
References: **DMS** `Modules/Settings/Widgets/SettingsCard.qml` + `SettingsGroup.qml` (a section label in the primary
colour above a group of rows on tonal slots), **Noctalia** `SettingsPanel/Tabs` (headed sections between dividers),
**Caelestia** dashboard cards (rounded container blocks), **GNOME** libadwaita preference groups (boxed lists under a title).
- Each section of a page is a card (`SectionCard`): the container fill, the chrome's ink outline (keycap, line) or a
  hairline, keycap's hard shadow; the section's Material Symbols icon (accent, a mark not text) and title on top; rows
  inside, hairlines between them, none after the last. Icons come from a map in `SettingsPages` by section id (or
  `page.section`), a mod's section gets the puzzle piece, anything else the sliders — display only, no key named.
- Search results keep their breadcrumbs, one card per section found, with no card title (the crumb names it). The
  Changed view is unchanged (its own list).
- **A row's document** (the one place Settings shows one): a per-key map `extras` in `SettingsPages` (key → component),
  drawn under the row's control column; `SettingRow` knows nothing of it. First use: under `theme.export`, each chosen
  app from `svc.theme_export` — where its file went ("Written to" / "Up to date"), "Read by <file>" when the include is
  there, else the line to add with the config file it goes in and Copy (wl-copy through `launcher.launch {id: "calc:…"}`;
  "Copied" on the key until the line changes, a refusal line if it could not), an error by its i18n key, unknown colour
  names. The document is watched only while the status shows (Ma). DMS writes the include itself
  (`IncludeSetupBanner`); kurashid never edits an app's own config (K49), so we show the one step and copy it.
- Shots: `settings/shots/{28-cards-power,29-cards-desktop,30-theme-export,31-theme-export-copied,ja-cards-power}.png`.

## Settings as a sheet (K63, wave 32)
User (session 13): the menu "is currently not affected by the light source at all … toggle the menu between states of a
'normal compositor window' (as it currently is) and a quickshell hosted settings window (that overlays in the center of
the screen, kinda like other extended surfaces of the shell do)"; chosen: a modal sheet.

**How others do it.** GNOME Settings, KDE System Settings, COSMIC Settings, macOS System Settings and Windows 11 Settings
are ordinary app windows. macOS *sheets* (a dialog attached to its window, dimming it) and GNOME's modal dialogs are the
model for "modal over what is behind". Quickshell shells draw their settings inside the shell: Noctalia's settings panel
and DankMaterialShell's settings modal are centred shell surfaces over the desktop — themed exactly like the bar,
movable they are not. Launchers (Spotlight, KRunner, our own launcher) set the interaction: centred, dim behind, Esc and
a click outside close.

**Design.** `settings.window = sheet`: the same on-demand process (K2) maps a layer-shell surface (layer Overlay,
namespace `kurashi-settings`, exclusive keyboard) on the focused output: a backdrop dimmed with the scrim token (fades
in with `motion.standard`), the sheet centred, about 1040 × 740 logical px or 90 % of the output when smaller, with the
shell's chrome, corner radius, shadow, material and the texture/light/carried sheet like every shell surface (the window
mode keeps a plain ground; its own sheet, unregistered). Esc closes (an open preview is put back first, as now), a click
on the backdrop closes, Ctrl+F searches. Switching the key while Settings is open re-hosts it at once on the same page and
scroll position. The window mode is unchanged.

**States.** Opening (backdrop and sheet fade/scale in, 220 ms; reduce motion: instant), open, closing, a preview in
progress when Esc comes (put back, then close), a second `kurashi settings <key>` while open (jumps, as now), no daemon
(the existing veil), multi-output (the focused output; the sheet does not follow focus once open).

**Keyboard, a11y.** Exclusive keyboard while the sheet is up: Tab order as the window; Esc closes; the backdrop is not
focusable; screen readers see one dialog named "Settings".

**Definition of done.** Both modes from the key, live switch; sheet textured and lit (shots kami light/dark, paint with
spotlight); Esc/backdrop/close button; `settings/test.sh` green in both modes; idle 0 frames while open and still.

## Free lists and page links (W36-core; I54, I40, K65)
References: **GNOME** Settings › Search › Search Locations (a list of folders, add and remove); **KDE** System Settings ›
File Search (folders to index or skip, one per row, Add…); **macOS** Spotlight › Privacy (a folder list with + and −). Each shows one entry per row.
- **Free string lists** (a mod's `type = "list"` without choices, and core lists such as the launcher's terminal command or
  the dock's pins) use the pick list's vertical rows: number, entry, move up / move down / remove, Alt+Up/Down and
  Delete on a focused row, the focus following a moved row. Under the rows a text field adds an entry: Return adds the
  trimmed text as the last entry; an entry already listed is not added twice; blank adds nothing. The list is one value
  with one provenance (the row's chip). The font chain keeps its chips (its edits are previews).
- **Path lists** (`unit = "path"`, e.g. the wallpaper's `folders`): the field's placeholder says "Add a path: /… or ~/…",
  the empty line says what a path looks like, the field is monospace and the entries elide in the middle (start and last folder
  stay visible). kurashid refuses an entry that is neither absolute nor under `~` (`error.config.not_a_path`); whether
  the folder exists is the mod's to say (the wallpaper picker names a missing folder). A refused entry stays in the field
  with its edge marked and the reason under the row, so it can be corrected. No file picker yet: the shell has no portal
  client, and a picker that is a Process in the frontend would break rule 1 (later: an `xdg-desktop-portal` FileChooser
  through the daemon).
- **Old values**: a free list saved as one `:`-joined string (the wallpaper's folders before lists) reads as its parts; the
  first edit writes the list.
- **States**: empty ("Nothing listed yet." / "No paths yet …"), entries, refused entry (invalid path), Nix-forced (rows and
  field disabled, the chip names the layer), inert (requires) like any row.
- **Page links**: `settings.open {page}` opens Settings on a page — a schema page id (`keys`) or `mod:<id>` for a loaded mod's
  page — at start (`KURASHI_SETTINGS_PAGE`) or on a running window (`ipc call settings page <page>`); the page opens at its
  top and out of a search. A key link wins when both are given. kurashid refuses a page Settings does not have
  (`error.settings.unknown_page`), so a link never opens an empty window. First link: the wallpaper picker's overflow menu,
  "Wallpaper settings" (`mod:wallpaper`).
- Shots: `settings/shots/{freelist-empty,freelist-three,freelist-added,freelist-invalid-path,page-link-keys,ja-page-link-records}.png`.
- Definition of done: free list add / remove / reorder by keyboard and pointer ✓; path hint and refusal ✓; old colon
  string read ✓; page link at start and while running ✓; en + ja copy ✓; a native file picker ✗ (later, needs a portal client).

## Opening, scrolling and the navigation's frame (session 17, user)
**Ask.** "The menu should have the same fluid spawn animation as Caelestia's; other animation styles an adapted version
that matches them — as a sheet, and in a window too if possible. Scrolling is very slow: more fluid, accelerating and
easing out, with a scrollbar to grab. The sidebar should be framed like the content's section cards when the chrome
draws outlines."

**References.** Caelestia (Quickshell): its drawers grow out of their edge — height from 0 on Material 3 expressive
spatial curves (`[0.38, 1.21, 0.22, 1]`, ~500 ms, a slight overshoot), content fading in on the effects curve once the
shape is mostly out, folding back on the emphasized-accelerate curve (~400 ms). The shell already moves on these curves
under the expressive profile (K74, `Glide`). Scrolling: GNOME/libadwaita and macOS scroll kinetically (wheel notches
add velocity that decays; a touchpad moves 1:1 and flings on release), with an overlay scrollbar that widens on hover and
can be dragged; KDE adds click-to-page on the track.

**Design.**
- *Sheet.* The sheet grows from the top edge (where the bar and the island are) to its place: its height on `Glide`
  (expressive: Caelestia's open curve with its overshoot; calm and lively: the profile's spring; motion off: at once),
  the content fading in on the effects curve after the shape is ~40 % out and sliding the last 12 px; the backdrop fades
  with it. Closing folds it back up on the close curve.
- *Window.* The compositor maps and animates the toplevel itself (niri's own open animation); inside it the content
  arrives the same way — fading in and sliding 12 px on the profile's motion — so both modes feel alike.
- *Scrolling* (every page, Changed, Mods, Profiles). Wheel notches add velocity to a kinetic scroll that decelerates
  smoothly (consecutive notches accelerate, a stop eases out); a touchpad's pixel deltas move 1:1 and fling on release;
  keyboard Page Up/Down and Home/End stay. A scrollbar on the content's right edge: thin at rest, wider under the
  pointer, draggable (grab it to jump), a click on the track pages; shown only while the content is taller than the view.
  Reduced motion: no kinetic tail.
- *Navigation frame.* The sidebar is a block like the section cards: inset by the gap, rounded with the card radius,
  outlined in the chrome's ink when the chrome draws outlines (line, keycap), its fill and relief as before; flat and soft
  keep their look. The selected entry's plate is concentric with it (K74 `Theme.nested`).

**States.** Opening, open, closing (sheet); window first frame; scrolling at rest / flinging / dragging the bar / at the
ends (no overscroll bounce: StopAtBounds as now); content shorter than the view (no bar); reduced motion (no grow, no
kinetic tail, the bar still works).

**Keyboard, a11y.** Unchanged paths; the scrollbar is pointer-only (keyboard scrolls the page), its role ScrollBar with
the page's name.

**Definition of done.** Sheet open/close captured frame by frame on niri for expressive, calm, lively and none; window
mode's content reveal; wheel and drag scrolling of a long page (Appearance) with the bar visible; the sidebar framed
under line and keycap, unchanged under flat and soft (shots); `just suites settings` green; no frames at rest (idle).

## In a sidebar (W77, I501, K146)
**Ask.** I501, the user's answer "Full Settings docked": a sidebar section `settings` that is the real Settings — the
same pages, search, keys and previews — inside the sidebar's frame, as the web dock's page shows in its panel.

**How others do it.** GNOME Settings and KDE System Settings are one app with one window; neither embeds it elsewhere:
GNOME's quick settings and KDE's system tray offer *links* into it ("Settings" opens the panel's page), and KDE's Plasma
widgets' configs are KCMs (the same modules) hosted in a dialog — the same pages in another host, which is the model here.
macOS's Control Centre and Windows 11's quick settings likewise link out. Quickshell shells draw settings in the shell:
Noctalia's settings panel and DankMaterialShell's modal are shell surfaces, end-4's sidebar has quick toggles only.
Browsers' side panels (Edge, Vivaldi, Zen) host full pages in a narrow column and show a page meant for a window at a
phone's width — the content reflows, nothing is cut. None docks the full settings app in a column: the closest are
KDE's KCMs-in-another-host and the side panels' reflow, and both are what this does.

**Design.** One Settings process (K2), a third host besides window and sheet: `dock`.
- The section is a card that takes the column's free height (as notifications do; with both, they share it). It reports
  where its well rests (`Placement` says when it rests, as for the web dock's panel) with `settings.dock {output, x, y,
  width, height, radius}` — the well on its output, from the output's corner — while at rest, and `settings.dock {}` when
  it goes (closed, sliding, scrolled, under the "+" picker or a tile's page). The daemon keeps that rect in
  `runtime.settings.dock` (absent while undocked) and starts Settings for it if it does not run (never twice).
- Settings maps a layer surface exactly over the well (Top layer as the sidebar, zones ignored, top-left at x, y), no backdrop, the
  well's radius, keyboard on demand (a click in it gives it the keyboard). Its content is the same item the window and the
  sheet hold.
- Narrow: under 720 px the chrome goes compact — the header is the search field across the width with a pages key
  (☰) before it and "Open in a window" after it, Undo, Redo and Advanced on a second row; the navigation is a drawer over
  the page (☰ or the pages key opens it, a page picked or Esc closes it). The pages reflow at the width, as in a narrow
  window.
- One content, two places: if Settings' own window (or sheet) is open, it keeps its content and the dock says "Settings is
  open in its window" with **Show here**; shown here, the window says "Settings is in the sidebar" with **Show here**.
  The dock's "Open in a window" moves it to the window. When the dock goes the content goes back to the window; a process
  started only for the dock stays a minute without a surface (0 frames, the sidebars' "kept a minute", K139) and then
  ends — so a slide or a scroll never restarts it.
- Two outputs: one dock at a time, the last section to rest wins (as the web dock's "last opened wins"); the other
  section's well says "Settings is shown on <output>" with **Show here**.
- Esc in the dock: what a control takes first (a field, a preview, the drawer), then it closes the sidebar, as the
  sidebar's own Esc. Tab cannot cross from the sidebar's surface into the dock's (two surfaces); a click in it moves the
  keyboard there. Still to do: a key from the sidebar into the dock (as the web dock's card asks for the keyboard once).

**States.** Starting (the well: "Opening Settings…"), docked, not at rest (the well's own plate, empty: the surface is
unmapped), unavailable (the well names the reason: Settings not installed, no `qs`), open in its window / shown here,
shown on another output, disconnected (Settings' veil), kept after the dock went (no surface).

**Known gaps.** A sidebar opened by hover holds open on the pointer over its own window; the pointer on the dock's surface
is not over that window (as with the web dock's page), so a hover-opened sidebar closes when the pointer rests on
Settings (to be measured by `settings/test-dock.sh`, which reports it). Toggled and pinned sidebars are not affected. A fix needs
a signal from Settings that the pointer is in the dock (a contract change: the shell's hover hold, as `Peeks.hoverOverlay`).

**Definition of done.** The section opens Settings in place on nested niri; a key typed lands in its search; the
sidebar's close takes it away (0 frames); the window/dock hand-over both ways; the other output's well; light and dark
shots at the default 420 px and at 320 px; `settings/test.sh` part `dock`.
