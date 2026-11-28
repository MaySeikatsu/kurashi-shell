# Settings, sorted — UX brief (W102; I595, I596, I598, I573)
Status: built on the recommendations below (W102, session 37); the design questions go to the owner through the lead.
Reads with `docs/ux/settings.md` (the app) and `docs/ux/settings-sections.md` (sections in the sidebar).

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
14. **Power** (電源) `power` — idle, night light, location (Adv: dim after).
15. **Accessibility** (アクセシビリティ) `accessibility`.
16. **Keys** (キー) `keys`.

**Mods** (MOD) — "Manage mods" (the Mods view), then each mod's page by name, its manifest's icon on the left and its
state as a small dot on the right (I573). Then **Changed** and **Profiles**.

Counts after: 16 core pages in 3 groups (was 13, ungrouped), 389 rows (the five new appearance rows of nothing: same
keys — 384 — plus 0), Advanced 53 → see the report's numbers; the old → new line per moved key is the appendix.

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

## 5. Mod candidates (proposal for the lead and the user; not work for this card)
| # | feature (keys, code) | why a mod | the core keeps (K154 point) | effort | risk |
|---|---|---|---|---|---|
| 1 | **Apps that follow** — `theme.export*`, browsers, icon theme, terminals' palette (`kurashi-theme` exporters, ThemeExportStatus) | one writer per app is exactly what a community extends; most users need two apps | a `theme.export` point: the palette + fonts handed to writers, the status document | M | low: files only, K49 |
| 2 | **Texture and light** — `theme.texture.*`, `theme.light.*` (`kurashi-texture`, Relief, LightSense, tiles, shaders) | the heaviest, most unusual feature; off by default; a GPU cost | tokens `texture.*`/`light.*` as a point the renderers read; a shader slot | L | medium: every surface reads the tokens |
| 3 | **Hand-drawn lines and font mix** — `theme.pen.*`, `theme.typography.mix.*`, `.fx.*` (PenInk, PenOutline, TextFx, FontMixPreview) | an aesthetic, not a function; pairs with the handwriting mod (K102) | an outline-painter and a text-painter point | M | medium: text paths everywhere |
| 4 | **Pointer** — `cursor.*` (trail, sparkles, ring; the style's pointer) | an overlay layer and a compositor call; users either love or never touch it | a pointer-overlay point; the cursor theme stays a theme output | S | low |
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
(window or sheet) puts the focus in its search field, so typing searches at once.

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
- [ ] catalogue in the schema; goldens, `config.example.toml`, CONFIG.md, i18n en + ja regenerated
- [ ] sidebar grouped from the document; mod icon + dot; Manage mods
- [ ] per-card "n more settings"; header switch; search tags Advanced hits
- [ ] page Open buttons; sidebar's per-side line; links from tiles/recorder follow the moves
- [ ] the screen card's strips pick the edge; the radio row gone
- [ ] Settings' search takes the keys on open
- [ ] settings suites green alone; suites naming moved pages updated
- [ ] niri shots old/new: sidebar, Layout, Appearance, Effects, Quick settings, Sidebars, a search with an Advanced hit, ja
