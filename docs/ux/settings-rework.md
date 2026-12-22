# Settings, sorted — UX brief (W102; I595, I596, I598, I573)
Status: built on the recommendations below (W102, session 37); the design questions go to the owner through the lead.
Reads with `docs/ux/settings.md` (the app) and `docs/ux/settings-sections.md` (sections in the sidebar).
**W117 (session 40) sorts it again inside the pages and calms the rows: §7, which is right where it differs from what is above
it.** Every page, card and row as shipped: `docs/ux/settings-inventory.md` (made by `settings/inventory.py`).

## Job
The user, session 37: "a freshly sorted and optimized menu … work out what would be advanced settings and which ones
should be exposed in the default menu or even their own menu category … clean and easily understandable … menus and cards
should also offer options to open the card or open the menu (depending on where you are) of the specific item." Three inbox
lines say the same from the inside: the Sidebar section is a mess (I595), the menu needs sorting and Advanced (I596), the
Layout page is duplicated and unclear (I598). A person who opens Settings should see a short list of places in plain
words, find what they came for in one or two steps, never meet a tuning knob they did not ask for, and get from a setting
to the thing it changes (and back) in one click.

## 1. Inventory (schema v8, before this card)
13 core pages, 384 rows, 53 of them Advanced (14 %). Counts per page (rows / Advanced):

| page | rows | adv | what is there | problems |
|---|---|---|---|---|
| Layout | 72 | 4 | draw mode, reveal delay, bar height, bar cards (where, size, large, keep loaded), hover (what, 3 module lists), frame, groups, 4 edges × 7 (bar, visibility, keep space, draw, 3 zones), **workspaces module**, **window list module**, **quick settings (16)** | I598: four topics on one page; the screen card's strips *toggle* a bar while the radio row under it *picks* an edge (two controls, two meanings, same four edges); each edge's "Bar" switch repeats the strip; the bar preview repeats the zone lists; the module lists (hover, other way, large) are set from a module's own menu and need not be in front |
| Appearance | 132 | 2 | style/look/palette, 48 colour rows (incl. gradient, Dynamic Media Color, wallpaper grade, **app export, browsers, window frames, see-through windows, window animations, titlebars, icon theme**), colour flow, shape (16), material (11), controls, density, texture (20), light, pen (9), sounds, **Settings' own window**, lock face, title bars, **cursor** | the longest page by far; apps/windows and the Settings app have nothing to do with the shell's look; two rows are called "Material" (the surfaces' solid/translucent and the texture's relief) |
| Motion | 48 | 29 | profiles, forms per surface (table), timing, curves, choreography, window motion | fine (W59 sorted it); the compositor's "Window animations" switch sits on Appearance instead of beside "window motion" |
| Fonts | 11 | 1 | font mix, text effects, typography | the families come last |
| Accessibility | 4 | 0 | four modes | fine |
| Island | 16 | 9 | faces, clicks (8, adv), **calendar** (clock), cover fetch | the 8 bindings share the faces' card |
| Notifications | 10 | 1 | server, OSD | fine |
| Launcher | 11 | 1 | place (+x, y), appearance menu, terminal, scopes, web search, the bar button's logo | one card for three topics |
| Desktop | 10 | 1 | widgets | fine |
| Power | 18 | 1 | idle, night light, location, **recorder** | the recorder is not power |
| Dock | 8 | 0 | dock | its draw mode is a knob |
| Sidebar | 24 | 4 | right, left (7 each), top, bottom, general: **"Quick settings opens the right sidebar"**, keep loaded; under the first: per-side "button in the bar" switches, "Open now", a keys line with hard-coded combos | I595: the general section mixes a quick-settings choice, two bar-zone switches, two open buttons and a key hint; "Pinned" repeats "Always shown"; the key hint names defaults, not the keys in effect (Shōjiki) |
| Keys | 20 | 0 | shortcuts | fine |

Mods add one page each (9 bundled with settings; each mod's `advanced = true` settings are honoured already). The
sidebar's icons, the sections' icons and the "Related" links were hand-kept maps in QML (`shell.qml`, `SettingsPages`).
Search already covers Advanced rows (it jumps and turns Advanced on) but does not say a hit is Advanced.

## 2. How others sort it (from memory, 2026; not re-checked for this brief)
- **GNOME Settings**: one flat list (~20 panels), hardware first, then personalisation, then system; a few panels have
  sub-pages (drill-in with a back arrow); no Advanced — the "advanced" lives in GNOME Tweaks, a separate app. Search
  matches panels, not rows.
- **KDE System Settings 6**: categories as headed groups in the sidebar (Input & Output, Connected Devices, Networking,
  Appearance & Style, Apps & Windows, Workspace, Security & Privacy, Language & Time, System), modules under them, some
  with sub-modules; "Highlight changed settings"; Advanced as per-module "Advanced…" buttons or collapsible parts, no
  global switch. The model for groups here.
- **macOS System Settings**: one sidebar list in visual clusters (separators, no headings): account; network; attention
  (notifications, sound, focus); system look (appearance, accessibility, control centre); desktop (desktop & dock,
  displays, wallpaper); security; … Panes end in "Advanced…" buttons that open a sheet. Each pane's controls are short.
- **Windows 11**: ten categories (System, Bluetooth & devices, Network, Personalisation, Apps, Accounts, Time & language,
  Gaming, Accessibility, Privacy & security, Update), each a page of cards that drill in; "Related settings" at the
  foot of a page; advanced options as their own drill-in ("Advanced display").
- **COSMIC Settings**: categories with sub-pages in the sidebar (Desktop › Wallpaper, Appearance, Panel, Dock, Window
  management, Workspaces); "Related settings" links; one search across everything.
- **Quickshell shells**: DankMaterialShell's settings modal has tabs per topic (Personalisation, Time & weather, Dank Bar,
  Widgets, Dock, Launcher, Theme & colours, Power, Plugins, About); Noctalia's panel has a long flat tab list (General,
  Bar, Dock, Launcher, Audio, Display, Network, Colour scheme, Wallpaper, Screen recorder, Notifications, Hooks, About);
  end-4 (illogical-impulse) has a small settings app (Quick, General, Bar, Background, Interface, Services, Advanced);
  Caelestia keeps most in `shell.json`. None separates tuning knobs from choices inside a page; end-4 has an "Advanced"
  page, the rest put everything in front.
Taken: **KDE's headed groups** (few, named for what a person thinks of), **a page per surface the user can point at**
(Windows/COSMIC: the dock, the panel, the launcher each have one), **Advanced inside the page where the topic is**
(macOS/KDE "Advanced…", here per section card, plus the existing global switch), **related links at the foot**, and the
**link from a surface to its page** (GNOME's and Windows' quick settings "Settings" buttons; our tiles already do it).

## 3. The new tree
Rules: (a) one sidebar entry per thing the user can point at on screen, or per topic a person names ("fonts",
"power"); (b) groups with headings, three plus mods; (c) a tuning knob — a size, a delay, a per-component override of a
shell-wide choice, a strength past the first, a memory-vs-speed trade-off, a list a module's own menu writes — is
Advanced; a choice that changes what you see or what happens is plain; (d) the "on" switch of a feature is plain, its
knobs Advanced; (e) one name for a thing (Quick settings, not "Control centre"; "Surfaces" for solid/translucent,
"Texture" for the relief).

Where the groups, the pages' order, icons, links and sections' order, names and icons live: the schema's page catalogue
(`kurashi_schema::v1::PAGES`, `SECTIONS`; §Build). Old ids stay: every core page keeps its id, so `settings.open {page}`
links keep working; three pages are new (`effects`, `quick`, `windows`).

**Look** (見た目)
1. **Appearance** (外観) `appearance` — Style, Look, Palette (+ light/dark) blocks; *Colours* (wallpaper colours,
   contrast, colour-blind, pure black, text colour, controls' colours, app icons, chrome fill; Adv: seasonal tint);
   *Shape* (corners, radius, chrome, edge, frame outline, cards join their bar; Adv: screen corners ×2, frame/joins/widget/
   dock radius, squircle, corner shape, outline ink); *Surfaces and shadows* (surfaces, opacity, blur, shadows,
   elevation; Adv: scroll edges, shadow direction, shadows follow the light, frame/panel shadows, elevation strength,
   elevation follows the pointer); *Controls and density*; *Title bars* (Adv: the three buttons); *Lock screen*;
   *Sounds*. Open: the appearance menu.
2. **Effects** (効果) `effects` — new: everything that is off by default and makes the shell unusual: *Texture* (kind,
   where, strength, terminals; Adv: the 16 relief and wallpaper-material knobs), *Light* (Adv: beam, monitors),
   *Hand-drawn lines* (pen; Adv: the four text variants), *Gradient* (on, colours, pattern, angle; Adv: 5), *Colour flow*
   (Adv: 3), *Colours from what plays* (Dynamic Media Color; Adv: 3), *Wallpaper colour grade* (Adv: 1), *Pointer
   effects*. These are also the mod candidates (§5).
3. **Fonts** (フォント) `fonts` — *Typography* first (Adv: Japanese family), *Font mix* (Adv: how many), *Text effects*
   (Adv: scope, speed).
4. **Motion** (動き) `motion` — as it is; the compositor's "Window animations" joins *Windows*.

**Shell** (シェル)
5. **Bars and layout** (バーとレイアウト) `layout` — the screen card and the bar preview, the chosen edge's section
   (bar, visibility, keep space, zones; Adv: draw mode), *Layout* (draw mode, bar height; Adv: reveal delay), *Frame*
   (Adv: keep clear), *Cards from the bar* (where, height, width; Adv: follow the pointer, the other-way list, large
   size ×2, the large list, keep loaded), *On hover* (Adv: the three module lists), *Groups*. Workspaces, the window list
   and quick settings leave.
6. **Island** (アイランド) `island` — *Faces* (Adv: draw mode), *Clicks and scrolls* (all Adv), *Calendar*, *Media*
   (Adv). Open: the island's card.
7. **Quick settings** (クイック設定) `quick` — new: *Tiles* (tiles, the bar's values, the quick settings button opens
   the sidebar; Adv: card look), *Clicks on the tiles* (all Adv), *Screen recorder* (from Power; Adv: program).
   Open: the quick settings card.
8. **Sidebars** (サイドバー) `sidebar` — per side: sections, layout, visibility, and under it the side's own line:
   its button in the bar, Open, its key (the one in effect); Adv: width, pinned, keep space, draw mode. Top and bottom:
   sections, width (Adv: share, height). *Both sides*: Adv: keep a closed sidebar ready.
9. **Dock** (ドック) `dock` — (Adv: draw mode). Open: the dock.
10. **Desktop** (デスクトップ) `desktop` — (Adv: moving level bars, hidden cards).
11. **Launcher** (ランチャー) `launcher` — *Apps* (where it opens, terminal, web search; Adv: across, down, scopes,
    appearance menu ×2), *The bar's button* (logo, your image, colour). Open: the launcher.
12. **Notifications** (通知) `notifications` — *Notifications* (Adv: history size), *On-screen display* (Adv: edge,
    how long). Open: the notification centre.

**System** (システム)
13. **Windows and apps** (ウィンドウとアプリ) `windows` — new: *Workspaces* and *Window list* (the bar's modules, from
    Layout), *Windows* (frames, frame colour, window corners, see-through unfocused windows, titlebars), *Apps that
    follow* (the export, fonts in apps, icon theme, terminals' own palette, translucent browser; Adv: pages, browser
    material ×2), *Pointer* (the style's pointer, size), *Settings app* (window or sheet).
14. **Power** (電源) `power` — idle, night light, location.
15. **Accessibility** (アクセシビリティ) `accessibility`.
16. **Keys** (キー) `keys` — (Adv: the bars', the dock's, volume and brightness keys).

**Mods** (モッド) — "Manage mods" (the Mods view), then each mod's page by name, its manifest's icon on the left and its
state as a small dot on the right (I573). Then **Changed** and **Profiles**.

Counts after: 16 core pages in 3 groups (was 13 in one list), the same 384 rows; Advanced 53 → 161 (14 % → 42 %), so
the plain pages show 223 rows (was 331). Per page (rows / Advanced): Appearance 49/19, Effects 64/34, Fonts 11/4, Motion
49/29, Bars and layout 48/15 (one edge at a time: 15 plain rows in view), Island 16/10, Quick settings 20/13, Sidebars
23/13, Dock 8/1, Desktop 10/2, Launcher 11/5, Notifications 10/3, Windows and apps 26/3, Power 15/0, Accessibility 4/0,
Keys 20/10. 183 keys changed place or flag: the appendix has one line each.

## 4. Links both ways
- **Page → its surface** ("Open"): a page whose subject is a surface names the action that opens it in the catalogue
  (`open = {action, args, label}`): Appearance → `appearance.open`, Island → `island.expand`, Quick settings →
  `quick.toggle`, Launcher → `launcher.toggle`, Notifications → `notifications.center`, Dock → `layout.toggle {target:
  dock}`. The page's title row gets the button; a refusal shows under it (the daemon's text). As a sheet, Settings
  closes first (the sheet is modal over the surface it would open). Sidebars: each side's line has its own Open (as
  today, moved from the general section).
- **Surface → its page** ("Settings for this"): the bar module menus (I408, by key), the bar's and the desktop's menus
  (by page), the quick tiles (by page, secondary click and their page's button), a mod's head (K102) exist. Added: the
  recorder's links go to its row (`recorder.directory`) instead of Power; the tiles whose settings moved name their new
  page. The island card, the launcher and the notification centre get a "Settings for this" in what the lead owns
  (Stage) — a CONTRACT-CHANGE row asks for it, the page ids are fixed here.
- **Related** at a page's foot: from the catalogue (`related`), no longer a QML map.

## 5. Mod candidates (proposal for the lead and the user; not work for this card — measured and ordered in docs/ux/light-core.md, W108)
| # | feature (keys, code) | why a mod | the core keeps (K154 point) | effort | risk |
|---|---|---|---|---|---|
| 1 | **Apps that follow** — `theme.export*`, browsers, icon theme, terminals' palette (`kurashi-theme` exporters, ThemeExportStatus) | one writer per app is exactly what a community extends; most users need two apps | a `theme.export` point: the palette + fonts handed to writers, the status document | M | low: files only, K49 |
| 2 | **Texture and light** — `theme.texture.*`, `theme.light.*` (`kurashi-texture`, Relief, LightSense, tiles, shaders) | the heaviest, most unusual feature; off by default; a GPU cost | tokens `texture.*`/`light.*` as a point the renderers read; a shader slot | L | medium: every surface reads the tokens |
| 3 | **Hand-drawn lines and font mix** — `theme.pen.*`, `theme.typography.mix.*`, `.fx.*` (PenInk, PenOutline, TextFx, FontMixPreview) | an aesthetic, not a function; pairs with the handwriting mod (K102) | an outline-painter and a text-painter point | M | medium: text paths everywhere |
| 4 | **Pointer** — `cursor.*` (trail, sparkles, ring; the style's pointer) — **moved (W108): `mods/pointer`, docs/ux/light-core.md** | an overlay layer and a compositor call; users either love or never touch it | a pointer-overlay point; the cursor theme stays a theme output | S | low |
| 5 | **Living colour** — `theme.colors.gradient.*`, `.flow.*`, `.media.*`, `.wallpaper_grade.*` (grade → the wallpaper mod) | colour sources and animations over the palette pipeline | a palette-source and a chrome-fill point | M | medium: the theme pipeline |
| 6 | Screen recorder — `recorder.*` (svc.recorder) | a tool, not the shell; backends vary | the quick tile slot | S | low |
| 7 | Desktop widgets — `desktop.*` | already card-based; mods add cards | the desktop layer | M | low |
| 8 | Seasonal tint, sound cues — `theme.colors.season`, `theme.sounds` | tiny delights | palette hook, cue player | S | low |
| 9 | Lock faces — `lock.face` and the `lockface-*` packs | already packs; a mod would ship more | the lock surface | S | low |
Kept native on purpose: layout, bars, island, quick settings, sidebars, dock, launcher, notifications, idle/power, keys,
motion engine, accessibility — the shell's skeleton, which mods plug into.

## 6. Design questions (with the answers built)
1. **Groups**: Look · Shell · System · Mods, with headings (KDE) — or a flat list (GNOME)? *Built: groups.*
2. **Effects as its own page** (texture, light, pen, gradient, flow, media colours, grade, pointer effects) — or kept
   in Appearance? *Built: its own page; Appearance keeps what most people change.*
3. **Advanced**: the header's switch for everything, and per card a line "n more settings" that opens that card's
   Advanced alone — or only one of them? *Built: both (macOS/KDE per pane; the switch for those who want all).*
4. **"Quick settings opens the right sidebar"** (I595): keep it as a switch on Quick settings, worded for what it does
   ("The quick settings button opens the sidebar") — or turn it into a choice of what the button opens (card, right
   sidebar, left sidebar; changes the config's meaning)? *Built: kept, moved, renamed; the choice is a backlog row.*
5. **Pinned vs Always shown** (sidebars): the pin is a state the sidebar's corner sets; *Built: Pinned is Advanced;
   merging the two is a backlog row (config meaning).*
6. **Per-component draw mode** (each edge, dock, sidebar, island): *Built: Advanced everywhere; the layout's draw mode is
   the plain choice.*
7. **The screen card** (I598): strips that toggle a bar and a radio row that picks the edge — one of them must go.
   *Built: the strips pick the edge (a radio group: arrows, Space), the edge's own "Bar" switch turns it on or off; the
   radio row is gone.*
8. **Keep-loaded switches** (bar cards, sidebars): memory against speed. *Built: Advanced, both.* (The user found the
   sidebar's "fine" — it stays, one click further.)
9. **Recorder**: Quick settings (where its tile is) or Power? *Built: Quick settings.*
10. **Windows and apps** as a page in System — or the app rows stay in Appearance? *Built: its own page.*
11. **Mods in their own group** — or each mod's page among the core pages by name (as before), or a manifest `group`
    so a mod chooses? *Built: their own group; a manifest `group` is a CONTRACT-CHANGE row.*
12. **A mod's icon in the sidebar** (I573): *Built: the manifest's icon left, the state as a 7 px dot right (filled = on,
    ring = off; the accessible name says it).*

## States
Sidebar: groups with headings (not focusable; Tab walks entries), the open page's sections under it (I479), a mod's
icon + dot. A card with hidden Advanced rows: its last line "n more settings" (a button; Enter/Space; pressed again "Fewer
settings"), the header switch on: every card full, no line. Search: a hit that is Advanced wears an "Advanced" tag
beside its crumb and stays shown whatever the switch; Return lands on it and opens its card's Advanced. Open button:
idle, refused (the reason under it), Settings as a sheet (closes first), daemon gone (disabled, the veil). ja: the
group headings and new pages translated; long names elide in the sidebar.

## Keyboard and a11y
Group headings are `Accessible.Heading`, skipped by Tab. "n more settings" is a button named with its count and card.
The Advanced tag is text, not colour. A view opened by a bind or an action takes the keyboard (K171): Settings opening
(window, sheet, or brought up again by `settings.open`) puts the focus on its list, where the first key typed goes into
the search field — not the field itself, whose blinking caret would draw frames while Settings stands still (Ma: the
sheet and dock suites count 0 frames). The compositor-side focus of the window is the host's (the lead's K171 work).

## Build (how it stays one schema)
- `kurashi_schema::v1::PAGES` (id, group, icon, sections in order, related, open) and `SECTIONS` (id, English name,
  icon) are the catalogue; `GROUPS` names the groups. `settings_meta` emits `groups` and per page `group`, `icon`,
  `related`, `open?`, sections in the catalogue's order with `icon`. A schema test fails when a key names a page or a
  section the catalogue lacks, or the catalogue names one nothing uses (no drift). The derive is unchanged: page,
  section and `advanced` stay `#[kurashi(...)]` attributes on the keys.
- i18n: `settings.group.<id>` and the new pages/sections in `i18n/en/schema.toml` (generated) and `i18n/ja/schema.toml`.
- Settings drops `navItems`' order logic, the page icon map, `sectionIcons` and `relatedPages` for the document's.

## Definition of done
- [x] brief with inventory, references, tree, links, mod candidates, questions
- [x] catalogue in the schema; goldens, `config.toml.example`, CONFIG.md, i18n en + ja regenerated
- [x] sidebar grouped from the document; mod icon + dot; Manage mods
- [x] per-card "More settings (n)"; header switch; search tags Advanced hits
- [x] page Open buttons; sidebar's per-side line; links from tiles/recorder follow the moves; the island's clock and
  notifications cards link to their settings (`SettingsLink`); the other surfaces: CONTRACT-CHANGE 830
- [x] the screen card's strips pick the edge; the radio row gone
- [x] Settings takes the keys on open (the list; typing searches at once)
- [x] settings suites green alone: `settings/test.sh` (1288 s alone), `test-groups`, `test-mod-editor`, `test-texture`,
  `test-dock` (after the focus fix), `frontend/test-stage` (the island card's link adds a tab stop), `test-sheet` (follows
  the pen to Effects, waits for the sheet's first drawing, reads the material on the header now that the sidebar is full)
- [x] review (lead): no internal ids (K…, I…) in labels and help; a list entry of a mod that is off reads as the mod's name
  (`Store.entryName`); the bar preview's zones stand one row each when they would overlap (older, W80; fixed here)
- [x] niri shots old/new: sidebar, Layout, Appearance, Effects, Quick settings, Sidebars, Windows, Island (+ its More
  settings), a search with Advanced hits, the island's card with its Settings link, a page's Open; ja from the suite
- [ ] ja: long page names elide in a narrow sidebar (バーとレイア…, ウィンドウと…); a wider nav or shorter names is open

## 7. W117 (session 40): in order, calm
The job, from the card: a person finds any option by looking where they expect it, a page reads from what is changed often
to what is rarely changed, and nothing appears twice.

### 7.1 What was wrong (every page on nested niri: en dark and ja light at 1040 px, en at 660 px)
1. **Rows that can do nothing filled the pages.** Power with everything off stood 2638 px tall, most of it greyed rows, each
   with the same "Only applies while …". Dock, Desktop, Keys and Colour flow the same. A mod that is off said so on each row.
2. **Three to eight lines of help per row**, all of it always; the longest pushed the next control a screen away.
3. **Three chips under every control** ("default", "per output", "needs restart"), a pill each: the loudest thing on the page.
4. **Rows in the order they were written**, not of use: Shape opened on corner sizes, Power on Lightweight mode, a mod's
   page on whatever its author added first.
5. **Two places for one thing**: "Window animations" twice under one name, *Cards from the bar* and *On hover* for one
   behaviour, *Timing* and *Advanced curves*, a card named Media with one row in it. "Edge" was a bar's edge and a
   surface's edge; "Chrome" said nothing to anyone who has not read the design system.
6. **Columns that did not line up**: the label column was 36 % in one place and fixed in another, Reset under some controls
   and beside others, swatches and pills cut at 660 px, names of looks cut with "…", a raw value ("wallpaper") in a reason.
7. The output picker stood over every page, above the sidebar too, and applied to a fifth of the rows.
8. The search knew names and help, not places: "taskbar" or "screensaver" found nothing, "advanced curves" is gone.

### 7.2 What others do (checked 2026-12-22, except where said)
- **Windows** ([app settings guidelines](https://learn.microsoft.com/en-us/windows/apps/design/app-settings/guidelines-for-app-settings)):
  related settings under one header; an expander "when a setting has sub-options that should be revealed on demand"; the less
  used ones combined in one; "Add a descriptive message if one of the controls is disabled"; keep the number small.
- **KDE** ([simple by default](https://develop.kde.org/hig/simple_by_default/),
  [displaying content](https://develop.kde.org/hig/displaying_content/)): no "UI controls that aren't interactive or relevant in
  their current context"; short text inline under the control it is about, longer text behind "Show More"; "Make sure every page has
  unique controls and content".
- **GNOME** ([boxed lists](https://developer.gnome.org/hig/patterns/containers/boxed-lists.html)): one control to a row, two at
  most; title and subtitle told apart by size, weight and colour; a list has a least and a greatest width.
- **macOS** (from memory; its guide says nothing on order): a pane goes from the choice to its details; what a switch owns shows
  once the switch is on.
- **Quickshell shells** (their repositories): DankMaterialShell has some 66 settings tabs, with the dock split in General, Appearance,
  Widgets and Advanced; end-4 has eight, one of them Advanced. A page of its own for the rare options takes them away from what
  they belong to; ours stay in their card.

### 7.3 The rules
1. **A page**: the choice that decides the most first, then what people come back for, then what is set once. A card the same;
   Advanced rows are last in their card. The order is `#[kurashi(order = n)]` on the key (100 where nothing is said; the
   declaration breaks ties), the cards' and pages' order is the catalogue's; a mod's rows stand in its manifest's order.
2. **Advanced** is a tuning knob: how much, how long, how strong, a size, a per-part exception to a choice made elsewhere, a list a
   menu writes for you. A choice between things you can see is plain, and so is a value its choice cannot do without (*Across* and
   *Down* came back from Advanced: "A fixed place" is nothing without them).
3. **What a setting owns shows when the setting calls for it.** A row that only applies at another value of a setting *in the
   same card* is folded away, and that setting says what it would bring: "+ When on: Dim after, Lock after …". A row that waits for a
   setting on *another* card or page stays, greyed, with its reason and the link: there is nothing beside it that would tell.
   Folded is not hidden: the search finds the row, a link opens it, and *Changed* lists it.
4. **A reason is said once.** When every row of a card waits for the same thing the card says it under its title.
5. **Help is three lines**, then "More". The first sentence says what the setting does.
6. **One quiet provenance.** "default" stands small at the end of the label's line; where a value comes from a look or a style is a line
   under the help. Only a value of yours, or one that is forced, wears the pill.
7. **One thing, one name, one place.** The search knows the other names (`settings.words.<section>`), the old places among them.
8. **A gallery takes the card's width** (materials, motion profiles, looks); every other control starts at one x
   (`settings/components/rowlayout.js`), and under 520 px goes under its label.

### 7.4 What moved, and why
| what | from | to | why |
|---|---|---|---|
| Sounds | Appearance | Notifications **and sounds** | heard with a notification, looked for beside it; not a look |
| Colour-blind adjustment | Appearance › Colours | Accessibility | where the three systems have it; Accessibility links to Fonts now too |
| Advanced curves | a card of its own | Timing, Advanced | the same thing twice |
| On hover | a card of its own | Cards **and hover** | what a module opens, by click or by rest |
| Covers from the web | a card named Media | Island › Faces | one row is not a card |
| Power | | Power **and screen**: idle, night light, location, then Lightweight mode | the first three are why people come |
| Windows and apps | bar modules first | windows, apps that follow, pointer, then the bar's lists, the Settings app | the page's name comes first |
| Keep space (bars, dock), a card's greatest size, transient duration, the side for other cards, the four curves | plain | Advanced | rule 2 |
| Launcher: Across, Down | Advanced | plain, folded | rule 2 |
| 14 mods' rows | as written | by use; sizes, delays and models Advanced | the same rules for a guest |

New names: Chrome → **Block style**; Chrome fill → **Fill of bars and cards**; Edge → **Surface edge**; Titlebars → **Window title
bars**; Window animations (twice) → **Windows follow the shell's motion** and **Shell animations on windows (niri)**. "Dynamic
Media Color" and "Wallpaper Color Grade" are the owner's names (K87, K88) and stay.

### 7.5 Kept from K173
The groups, the sixteen pages, the catalogue in the schema, "More settings (n)" per card beside the header's switch, the Open
buttons, the Related links, one page per mod in its own group.

### 7.6 States
- A card with plain rows: rows, the hairline, "More settings (n)". With Advanced rows alone: its title and the link beside it, one line.
- A folded row's setting turned on: the rows appear under it, nothing above moves, the focus stays. Off again: they go; what was set is kept.
- Reached by a search or a link: the row and what it hangs on stay shown until the page changes, whatever their values.
- A search: the cards with the best hits first (a name that begins with the words, a name with them, the place, the help), nothing folded.
- Changed: "you" as a pill, Reset beside the control when there is room, else under it. The page's own Reset is at its foot.
- The output picker: over the pages that have such rows only; "per output" on a row when there is more than one monitor, or one is picked.
- Offline: as before (the veil; controls disabled, values readable).

### 7.7 Keyboard and a11y
Tab goes through a row as: control, Reset, provenance, More. "More" is a button named with its row and described by the whole help.
A card's link is a button named with its count and card. What a setting brings is text a reader hears after the help. A folded row is out of the
Tab order. No state is colour alone.

### 7.8 Budget
Folding changes `visible` on rows that exist: no rebuild, no timer, no frame at rest. Rows of a page are fewer to lay out and draw.

### 7.9 Definition of done (W117)
- [x] Every page and row listed with its key by a command (`settings/inventory.py` → `settings-inventory.md`), each page looked at on
      nested niri: en dark and ja light at 1040 px, ten pages at 660 px. Before beside after: `docs/media/s40/settings/`.
- [x] The order comes from `#[kurashi(order)]`, the catalogue and the manifests; no list in QML. No key changed.
- [x] What a setting owns is folded with it; a reason is said once per card; a row held from elsewhere names what holds it.
- [x] One x for the controls, one place for Reset and for the provenance; nothing cut at 660 px; a text field shows its edge when empty.
- [x] The search finds a row by its place, the place's other words and its old names (`settings/test.sh` S1c).
- [x] Keyboard: folding, More and the card links by Tab and Return (`settings/test.sh` S1b); 0 frames at rest.
- [x] en and ja for every new string, name and word list.
- [ ] A mod's row folded under its own setting, and cards within a mod's page: the manifest cannot say either yet
      (`docs/CONTRACT-CHANGE.md`, W117). The rows stand in order, all in the one card.
- [ ] Heard with a screen reader: the names and descriptions are set, no reader was run.

### 7.10 Decision (draft, for the lead's K-entry)
**Settings: order by attribute, dependents folded into their setting** (W117). A key's place in its card is `#[kurashi(order = n)]` (100
where nothing is said); a section carries the words people know it by, which the search reads (`settings.words.<id>`). A row whose
`requires` names a setting of its own card is folded away while that does not hold, and the setting names what it would bring; a row
that waits for another card's setting stays, greyed, with its reason (Shōjiki: the page never hides why). Help is cut at three lines
with "More". Evidence: the Windows and KDE guidelines (§7.2) and the counts in §7.1. Refused: hiding every inert row (a person who
looks for *Shadows* must find out that the block style draws none), a page for all Advanced options (end-4, DankMaterialShell: away from what
they tune), a QML list of the order (rule 3).

## Decision (W102, K173)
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

## Appendix: every key that moved or changed its flag (old → new)
| key | label | change |
|---|---|---|
| `layout.reveal_delay` | Reveal delay | → Advanced |
| `bar.popups` | Cards open | section layout → bar_cards |
| `bar.popups_other` | Modules that open the other way | section layout → bar_cards; → Advanced |
| `bar.popups_follow` | Cards follow the pointer | section layout → bar_cards; → Advanced |
| `bar.card_max_height` | Card height at most | section layout → bar_cards |
| `bar.card_max_width` | Card width at most | section layout → bar_cards |
| `bar.card_large_width` | Large card width | section layout → bar_cards |
| `bar.card_large_height` | Large card height | section layout → bar_cards |
| `bar.popups_large` | Modules that open large | section layout → bar_cards |
| `bar.card_keep_loaded` | Keep a closed card ready | section layout → bar_cards; → Advanced |
| `bar.hover` | On hover | section layout → hover |
| `bar.hover_preview` | Modules that show their preview on hover | section layout → hover; → Advanced |
| `bar.hover_card` | Modules that open their card on hover | section layout → hover; → Advanced |
| `bar.hover_menu` | Modules that open their menu on hover | section layout → hover; → Advanced |
| `layout.frame.reserve` | Windows keep clear of the frame | → Advanced |
| `edges.top.draw` | Draw mode | → Advanced |
| `edges.bottom.draw` | Draw mode | → Advanced |
| `edges.left.draw` | Draw mode | → Advanced |
| `edges.right.draw` | Draw mode | → Advanced |
| `modules.workspaces.empty` | Show empty workspaces | page layout → **windows** |
| `modules.workspaces.marks` | Marks | page layout → **windows** |
| `modules.workspaces.motion` | Switching animation | page layout → **windows** |
| `modules.workspaces.scroll` | Scroll to switch | page layout → **windows** |
| `modules.workspaces.previews` | Hover previews | page layout → **windows** |
| `modules.windows.max` | Most windows shown | page layout → **windows**; section windows → window_list |
| `modules.windows.middle_close` | Middle click closes | page layout → **windows**; section windows → window_list |
| `modules.windows.previews` | Hover previews | page layout → **windows**; section windows → window_list |
| `quick.style` | Card look | page layout → **quick**; section control_centre → tiles |
| `quick.tiles` | Tiles | page layout → **quick**; section control_centre → tiles |
| `quick.click.wifi` | A click on Wi-Fi | page layout → **quick**; section control_centre → tile_clicks; → Advanced |
| `quick.click.bluetooth` | A click on Bluetooth | page layout → **quick**; section control_centre → tile_clicks; → Advanced |
| `quick.click.focus` | A click on Focus | page layout → **quick**; section control_centre → tile_clicks; → Advanced |
| `quick.click.volume` | A click on sound | page layout → **quick**; section control_centre → tile_clicks; → Advanced |
| `quick.click.mic` | A click on the microphone | page layout → **quick**; section control_centre → tile_clicks; → Advanced |
| `quick.click.power` | A click on power | page layout → **quick**; section control_centre → tile_clicks; → Advanced |
| `quick.click.caffeine` | A click on keep awake | page layout → **quick**; section control_centre → tile_clicks; → Advanced |
| `quick.click.nightlight` | A click on night light | page layout → **quick**; section control_centre → tile_clicks; → Advanced |
| `quick.click.darkmode` | A click on dark mode | page layout → **quick**; section control_centre → tile_clicks; → Advanced |
| `quick.click.airplane` | A click on airplane mode | page layout → **quick**; section control_centre → tile_clicks; → Advanced |
| `quick.click.recorder` | A click on the recorder | page layout → **quick**; section control_centre → tile_clicks; → Advanced |
| `quick.value.wifi` | Wi-Fi shows the network | page layout → **quick**; section control_centre → tiles |
| `quick.value.volume` | Sound shows the level | page layout → **quick**; section control_centre → tiles |
| `quick.value.power` | Power shows the charge | page layout → **quick**; section control_centre → tiles |
| `theme.colors.real_palettes` | Terminals keep their own palette | page appearance → **windows**; section colors → apps_follow |
| `theme.colors.gradient.on` | Gradient | page appearance → **effects**; section colors → gradient |
| `theme.colors.gradient.colours` | Gradient colours | page appearance → **effects**; section colors → gradient |
| `theme.colors.gradient.pattern` | Pattern | page appearance → **effects**; section colors → gradient |
| `theme.colors.gradient.auto_angle` | Angle from the wallpaper | page appearance → **effects**; section colors → gradient; → Advanced |
| `theme.colors.gradient.angle` | Angle | page appearance → **effects**; section colors → gradient |
| `theme.colors.gradient.spread` | Range of tones | page appearance → **effects**; section colors → gradient; → Advanced |
| `theme.colors.gradient.softness` | Softness | page appearance → **effects**; section colors → gradient; → Advanced |
| `theme.colors.gradient.size` | Pool size | page appearance → **effects**; section colors → gradient; → Advanced |
| `theme.colors.gradient.span_outputs` | Across all screens | page appearance → **effects**; section colors → gradient; → Advanced |
| `theme.colors.media.follow` | Dynamic Media Color | page appearance → **effects**; section colors → media_colours |
| `theme.colors.media.apps` | Apps follow too | page appearance → **effects**; section colors → media_colours |
| `theme.colors.media.tone` | Light or dark | page appearance → **effects**; section colors → media_colours |
| `theme.colors.media.blend` | Change of colour | page appearance → **effects**; section colors → media_colours; → Advanced |
| `theme.colors.media.blend_ms` | Length of the change | page appearance → **effects**; section colors → media_colours; → Advanced |
| `theme.colors.media.card` | Now Playing card | page appearance → **effects**; section colors → media_colours |
| `theme.colors.wallpaper_grade.enabled` | Wallpaper Color Grade | page appearance → **effects**; section colors → wallpaper_grade |
| `theme.colors.wallpaper_grade.mode` | How it recolours | page appearance → **effects**; section colors → wallpaper_grade |
| `theme.colors.wallpaper_grade.strength` | Strength | page appearance → **effects**; section colors → wallpaper_grade |
| `theme.colors.wallpaper_grade.lightness` | Follow the theme's brightness | page appearance → **effects**; section colors → wallpaper_grade; → Advanced |
| `theme.export` | Apps that follow | page appearance → **windows**; section colors → apps_follow |
| `theme.export_fonts` | Fonts in apps | page appearance → **windows**; section colors → apps_follow |
| `theme.export_fonts_pages` | Websites too | page appearance → **windows**; section colors → apps_follow |
| `theme.window_frame` | Window frames | page appearance → **windows**; section colors → window_look |
| `theme.window_frame_color` | Window frame colour | page appearance → **windows**; section colors → window_look |
| `theme.browser_material` | Material in browsers | page appearance → **windows**; section colors → apps_follow; → Advanced |
| `theme.browser_material_strength` | Material strength in browsers | page appearance → **windows**; section colors → apps_follow; → Advanced |
| `theme.browser_translucent` | Translucent browser | page appearance → **windows**; section colors → apps_follow |
| `theme.browser_translucent_pages` | Translucent pages | page appearance → **windows**; section colors → apps_follow; → Advanced |
| `theme.inactive_transparent` | See-through unfocused windows | page appearance → **windows**; section colors → window_look |
| `theme.inactive_opacity` | Unfocused opacity | page appearance → **windows**; section colors → window_look |
| `theme.window_animations` | Window animations | page appearance → **motion**; section colors → windows |
| `theme.window_titlebars` | Titlebars | page appearance → **windows**; section colors → window_look |
| `theme.icon_theme` | Icons for apps | page appearance → **windows**; section colors → apps_follow |
| `theme.colors.flow.on` | Colour flow | page appearance → **effects** |
| `theme.colors.flow.when` | Runs | page appearance → **effects** |
| `theme.colors.flow.pattern` | Pattern | page appearance → **effects** |
| `theme.colors.flow.colours` | Colours | page appearance → **effects** |
| `theme.colors.flow.gradient` | Gradient | page appearance → **effects**; → Advanced |
| `theme.colors.flow.outline` | Frame outline | page appearance → **effects**; → Advanced |
| `theme.colors.flow.glow` | Glow | page appearance → **effects**; → Advanced |
| `theme.colors.flow.speed` | Speed | page appearance → **effects** |
| `theme.shape.screen_corners_follow` | Screen corners follow the radius | → Advanced |
| `theme.shape.screen_corners` | Screen corners | → Advanced |
| `theme.shape.radius_frame` | Frame corners | → Advanced |
| `theme.shape.radius_joins` | Merging corners | → Advanced |
| `theme.shape.radius_windows` | Window corners | page appearance → **windows**; section shape → window_look |
| `theme.shape.radius_widgets` | Desktop widget corners | → Advanced |
| `theme.shape.radius_dock` | Dock corners | → Advanced |
| `theme.shape.squircle` | Squircle curve | → Advanced |
| `theme.join_corner` | Corner shape | → Advanced |
| `theme.outline_ink` | Outline ink | → Advanced |
| `theme.material.shadow_angle` | Shadow direction | → Advanced |
| `theme.material.shadow_follow` | Shadows follow the light | → Advanced |
| `theme.material.sheet_shadow` | Frame and panel shadows | → Advanced |
| `theme.material.elevation_strength` | Elevation strength | → Advanced |
| `theme.material.elevation_pointer` | Elevation follows the pointer | → Advanced |
| `theme.material.scroll_edges` | Scroll edges | → Advanced |
| `theme.density` | Density | section layout → controls |
| `theme.texture.kind` | Material | page appearance → **effects** |
| `theme.texture.scope` | Where | page appearance → **effects** |
| `theme.texture.terminals` | Terminals too | page appearance → **effects** |
| `theme.texture.strength` | Strength | page appearance → **effects** |
| `theme.texture.depth` | Depth | page appearance → **effects**; → Advanced |
| `theme.texture.shadows` | Relief shadows | page appearance → **effects**; → Advanced |
| `theme.texture.scale` | Scale | page appearance → **effects**; → Advanced |
| `theme.texture.wrinkles` | Wrinkles | page appearance → **effects**; → Advanced |
| `theme.texture.cracks` | Cracks | page appearance → **effects**; → Advanced |
| `theme.texture.crack_style` | Crack pattern | page appearance → **effects**; → Advanced |
| `theme.texture.tint` | Ink and colour | page appearance → **effects**; → Advanced |
| `theme.texture.text` | Texture over text | page appearance → **effects**; → Advanced |
| `theme.texture.controls` | Texture over controls | page appearance → **effects**; → Advanced |
| `theme.texture.sheet` | Sheet | page appearance → **effects**; → Advanced |
| `theme.texture.wallpaper.own` | Own material for the wallpaper | page appearance → **effects**; → Advanced |
| `theme.texture.wallpaper.kind` | Wallpaper material | page appearance → **effects**; → Advanced |
| `theme.texture.wallpaper.strength` | Wallpaper strength | page appearance → **effects**; → Advanced |
| `theme.texture.wallpaper.scale` | Wallpaper scale | page appearance → **effects**; → Advanced |
| `theme.texture.wallpaper.wrinkles` | Wallpaper wrinkles | page appearance → **effects**; → Advanced |
| `theme.texture.wallpaper.cracks` | Wallpaper cracks | page appearance → **effects**; → Advanced |
| `theme.light.mode` | Light | page appearance → **effects** |
| `theme.light.angle` | Direction | page appearance → **effects** |
| `theme.light.elevation` | Height | page appearance → **effects** |
| `theme.light.beam` | Beam width | page appearance → **effects**; → Advanced |
| `theme.light.outputs` | Monitors it reaches | page appearance → **effects**; → Advanced |
| `theme.light.color` | Light colour | page appearance → **effects** |
| `theme.light.color_custom` | Your light colour | page appearance → **effects** |
| `theme.pen.line` | Outline | page appearance → **effects** |
| `theme.pen.pressure` | Pen pressure | page appearance → **effects** |
| `theme.pen.breaks` | Skips | page appearance → **effects** |
| `theme.pen.fade` | Ink flow | page appearance → **effects** |
| `theme.pen.wobble` | Hand | page appearance → **effects** |
| `theme.pen.text_pressure` | Text: pen pressure | page appearance → **effects**; → Advanced |
| `theme.pen.text_breaks` | Text: skips | page appearance → **effects**; → Advanced |
| `theme.pen.text_fade` | Text: ink flow | page appearance → **effects**; → Advanced |
| `theme.pen.text_wobble` | Text: hand | page appearance → **effects**; → Advanced |
| `settings.window` | Settings opens as | page appearance → **windows** |
| `title_bar.close` | Close button | → Advanced |
| `title_bar.maximize` | Maximize button | → Advanced |
| `title_bar.minimize` | Minimize button | → Advanced |
| `cursor.theme` | The style's pointer | page appearance → **windows** |
| `cursor.size` | Pointer size | page appearance → **windows** |
| `cursor.decoration` | Pointer decoration | page appearance → **effects**; section cursor → pointer_fx |
| `theme.typography.mix.count` | How many fonts | → Advanced |
| `theme.typography.fx.scope` | Applies to | → Advanced |
| `theme.typography.fx.spawn_speed` | Speed of fresh text | → Advanced |
| `island.main.draw` | Draw mode | → Advanced |
| `osd.edge` | Edge | → Advanced |
| `osd.timeout_ms` | How long it stays (ms) | → Advanced |
| `launcher.place_x` | Across | → Advanced |
| `launcher.place_y` | Down | → Advanced |
| `launcher.appearance_opens` | Appearance menu opens | → Advanced |
| `launcher.appearance_preview` | Appearance menu preview | → Advanced |
| `launcher.button_logo` | Launcher button logo | section apps → launcher_button |
| `launcher.button_icon` | Your image | section apps → launcher_button |
| `launcher.logo_tint` | Logo colour | section apps → launcher_button |
| `desktop.media_bars` | Moving level bars | → Advanced |
| `recorder.directory` | Folder | page power → **quick** |
| `recorder.audio` | Record sound | page power → **quick** |
| `recorder.backend` | Recorder | page power → **quick** |
| `dock.draw` | Draw mode | → Advanced |
| `sidebar.right.width` | Width | → Advanced |
| `sidebar.right.pinned` | Pinned | → Advanced |
| `sidebar.right.reserve` | Keep space | → Advanced |
| `sidebar.right.draw` | Draw mode | → Advanced |
| `sidebar.left.width` | Width | → Advanced |
| `sidebar.left.pinned` | Pinned | → Advanced |
| `sidebar.left.reserve` | Keep space | → Advanced |
| `sidebar.left.draw` | Draw mode | → Advanced |
| `sidebar.from_bar` | Quick settings button opens the sidebar | page sidebar → **quick**; section sidebar → tiles |
| `sidebar.keep_loaded` | Keep a closed sidebar ready | → Advanced |
| `keys.bar_top` | Top bar | → Advanced |
| `keys.bar_bottom` | Bottom bar | → Advanced |
| `keys.bar_left` | Left bar | → Advanced |
| `keys.bar_right` | Right bar | → Advanced |
| `keys.dock` | Dock | → Advanced |
| `keys.volume_up` | Volume up | → Advanced |
| `keys.volume_down` | Volume down | → Advanced |
| `keys.mute` | Mute | → Advanced |
| `keys.brightness_up` | Brightness up | → Advanced |
| `keys.brightness_down` | Brightness down | → Advanced |
