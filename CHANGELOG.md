# Changelog

Kurashi follows [Semantic Versioning](https://semver.org) in its 0.x form (K151): until 1.0, a release with new features
bumps MINOR, one with fixes only bumps PATCH, and anything that breaks a user's config, a mod's manifest or the IPC protocol
is called out under **Breaking** with what to do. The version lives in `Cargo.toml` (`[workspace.package] version`);
`nix build`, `kurashi --version`, `kurashi doctor`, the daemon's `daemon` document and Settings read it from there. Each
release is a git tag `vX.Y.Z` on `main`, made after its PR is merged. Format: [Keep a Changelog](https://keepachangelog.com).

## [Unreleased]

## [0.10.0] — 2026-12-22

### Added
- **A mod's Settings page has cards, and shows what matters now (K189).** A `[[setting]]` names its card (`section`) and the setting it
  waits for (`requires`): AI shows the fields of the provider you picked, the terminal its edge only while it drops from one, voice its
  cloud fields only for the cloud. Eight mods' pages are sorted into cards.
- **The settings search knows places and old names**: "taskbar", "screensaver" or "advanced curves" find their rows.

### Changed
- **Settings, sorted.** What is changed often comes first on every page and card; tuning knobs are under Advanced; two places for one
  thing are one. What a setting owns appears once the setting calls for it, and the setting says what that would be, so Power is less
  than half as tall. Controls start at one line, long help folds behind "More", a card says once why its rows wait. New places and
  names: docs/ux/settings-rework.md §7.4 (Chrome is now *Block style*). No key changed.
- **Cards, widgets and mod panels from one kit (W118).** Every mod's bar widget has the core modules' form; desk cards share one title
  line; panels share one head, line tabs and fields; blocks no longer cut what they hold, and the scroll bar no longer covers a key.
- **The sidebar's picker** lists what is shown first, then the shell's parts, the mods and the groups, by name.
- **Motion refined (W119).** Surfaces start at their own size and keep their speed when they turn back; notifications and launcher rows make
  room for each other; tabs slide; the lock and the login screen fade in. The brush, splat and snake forms are drawn anew (B80).
  Under reduced motion cards, the notification centre and sidebars fade as a whole.

### Fixed
- Anki, health and screen time say that they are loading instead of "switched off"; Anki's Add starts at your largest deck and its
  countdown no longer reads a minute too long (I665).
- Voice words its timers in your language and opens Setup at its top (I679). The notification centre names who holds do not disturb
  (I662). A session known from your projects no longer shows a raw key.
- Paper forms no longer jump as they land, and the paper's grain stays put (I180). The launcher has an opening in every look. The key that
  opens a card is lit at once, so the bar no longer redraws beside it (B104).
- A mod's face on the Island no longer logs a binding loop on a side bar (B169).
- A card opened just as its bar button appears (right after the shell starts) comes out under the button, not at the far edge (B180).
- Settings' motion preview folds, rolls and crumples again as the shell does; it only faded.
- Leaving the palettes page while a palette is being deleted no longer logs an error.

## [0.9.0] — 2026-12-22

### Changed
- **The shell's memory grows half as fast in use (B156).** Qt's own shadow type kept memory for every shadow ever drawn; the
  shell draws its own now, pixel for pixel the same. Side by side under constant use: 210 → 113 MiB an hour.
- **Less work at rest and in use.** A change re-evaluates only what shows it, not every surface (I417); a window at rest draws no
  frame because something moved in another one (B57, B119); the screen's round corners are two windows an output, not four (B153).
- **A surface arrives as it will stand (I694, K184).** Under a motion form the translucency, blur and shadow come in while the form
  covers its place, not after it, and the frame's outline opens and closes with the surface.
- **The keyboard focus stays in view** in every list and page, in the shell, Settings and the mods (I689, K185); mod authors have
  `FocusFollow` in the kit. A card opened by a key or a click takes the keyboard; one opened by hovering does not.
- **Settings:** the quick settings tiles by name (I643); the island's clicks and scrolls under their own heading (I638); the page
  list as wide as its names, Japanese too (I644); the bar preview wraps a long zone (I645).

### Fixed
- A second daemon can no longer take a running one's socket away; it waits for it, and says so if it stays (B41).
- A palette saved in the same moment as a setting is no longer missed (B66). The login screen wears the saved colours, not a
  palette still being tried (B67). Settings says when it is still starting (B130).
- A new wallpaper shows on all outputs at once instead of one after another (B88).
- Dracula's light scheme is light: its official light colours, Alucard (B81).
- A mod switched on after the shell started shows up in the views that were waiting for it (B162).
- The flyout's shadow is whole and its body blurred (B82); a glowing outline casts light, not a shadow over its rim (B79); a top or
  bottom sidebar ends beside a pinned side column (I692); ink forms end in a rim instead of a straight cut (B115).
- The terminal's name on the bar is no longer cut (B139), and its text stays on screen as the drop-down leaves (B145). A quick card
  opened again gives the keyboard to its first control (B92). The timer's fill stays inside its block.
- Errors in the log while bars are rebuilt (B160, B166).

## [0.8.1] — 2026-12-13

### Fixed
- **The shell no longer crashes on a workspace switch or an update with tinted app icons on two outputs of different
  scale (B167).** A window moved to an output of another scale reloads its pictures while Qt walks its items; a tinted
  icon switched its tint layer off while loading, which deleted two items the walk was about to visit. The tint layer of
  the dock, launcher, bar, tray and notification icons (and the lock screen's avatar) now follows the tint setting only.

## [0.8.0] — 2026-11-30

### Changed
- **The weather card, redesigned.** The sky and the temperature large, today's range and how it feels beside them; an
  alert line only when rain comes within the hour or a storm is ahead; the hours as one readable row (time, sky,
  temperature, the chance of rain where it matters) that scrolls whole hours; the week's range bars on one scale with a
  dot for now; wind, humidity, UV and the sun as quiet facts. Two columns where there is room, one where there is not.
  The bar widget, the clock's weather, the desk card and the rain face speak the same icons.
- **The clock card, redesigned.** The date never wraps into the weather beside it; the agenda says "Today"; nothing is
  cut at the bottom.
- **Day marks with a legend.** The month's days carry your calendar's events by default; the other mods' marks (weather,
  Anki, health, screen time) are off until you switch them on in the card's tune menu, and a legend under the month says
  what each mark means.
- **The bar recolours when it matters**: an event's colour fills the calendar widget as it comes and while it runs; rain
  near or a storm ahead tints the weather widget.
- **Each mod's widget is its own bar entry.** "Other mods' widgets" is gone: switching a mod on puts its widget on the
  bar once (after the last mod widget, else after the volume), and from then on you move it, remove it or pin it again
  in Settings › Bars and layout like any module. A bar that had "Other mods' widgets" gets the widgets it showed, in its
  place.
- **The top and bottom sidebars open the ways the side ones do**: a shortcut of their own (Settings › Keys, none by
  default), a button in the bar (each sidebar's page: "Its button in the bar"), `layout.toggle {target: "sidebar:top"}`,
  and — when you set their Visibility to "Show on hover" — resting the pointer on the middle of their edge.
- **The top and bottom sidebars behave as the side ones**: you can pin them (the pin in their tab row) or set them always
  shown, and they keep their space so windows tile under them; on hover or on an empty desktop as the side ones; drawn
  dynamic, connected or floating; across the whole edge they join the frame's side bands or side bars as one sheet; they
  slide out of the bar (or open with your look's motion form) as the side sidebars do; their inner edge resizes them;
  one column or pages with tabs. A web page in one stays inside it.
- A bar module's card that opens away from the module (at the bar's centre, a large card) waits 1.5 s for the pointer to
  reach it after a hover opened it, instead of closing on the way.
- The scroll edge in Settings fades the rows under the sticky header, not the header.
- Screen time draws each app's time as a thick bar with the app's name inside it.
- **Mods have versions of their own**, bumped when they change (Settings › Mods shows them): AI, Anki, Automations,
  Calendar, Health, Screen time, System monitor, Timer, Wallpaper and Weather 0.2.0; Lyrics, Tasks, Terminal and Web
  dock 0.1.1.
- **The system monitor, redone.** On the bar a ring per figure (CPU, memory, temperature; sparklines or plain text if
  you prefer), coloured only when a level is passed. The panel says first whether all is calm, then gauges for CPU,
  memory, temperature and the GPU (a sleeping GPU is never woken), the apps grouped as the system groups them — each
  opens to its processes, with End and Force quit naming the signal —, the history with its levels and a bar per core,
  and what the monitor itself costs. A sustained load gets one face on the Island naming the program behind it with End
  in place, a warning mark on the frame's edge and one notification (each can be switched off). New: a desk card, a
  Quick settings tile (the trouble watch, saying what is busy), `> top` and `> kill <app>` in the launcher, and the
  right-click menu is the shell's. Nothing is read while nothing shows; the trouble watch, when you switch it on, looks
  every 10 s, and Lightweight mode slows it further.
- A mod that is on but has nothing to do reads "On — resting until there is something to do" instead of "Not running".

### Added
- **`calendar.open`**: the day's agenda from the launcher (`> agenda`), a key bind, `kurashi act` or your voice.
- A Pomodoro break counts as the break the health mod asks you to take.
- **Lightweight mode on low battery.** Settings › Power › Lightweight › Automatically has *On low battery*: the mode comes
  on when the charge falls to the level you set (20% by default) on battery, and lasts until the computer is plugged in.
- **Automations lists what your settings automate.** Lightweight's battery rules, the night light's schedule and the
  idle steps show under "Made by your settings", each saying which setting made it, whether it holds now, and with a
  button to that setting.
- **Automations on the bar**: a bolt with the number of rules on; a question waiting turns it into a warning mark.
- **Automations in Settings use the panel's editor**: Add and Edit on the Rules row open the rule editor with its
  pickers; "Edit as text" keeps the plain fields.

### Fixed
- The shell no longer crashes when a sidebar is unpinned in the same change as the look's colours (the colour fade).
- A column joined to the frame across its corner no longer shows the frame's corner fill through it (a darker quarter
  under a translucent look).
- Sidebars meet the frame and the bars seamlessly: a top or bottom sidebar on a part of the edge turns into the frame's
  band with fillets at both ends, and no stray arc or kink shows where a sidebar's rounded join meets the outline.
- A sidebar's blur moves with it as it slides, so it looks the same coming out as at rest.

## [0.7.0] — 2026-11-29

### Breaking
- `cursor.decoration` is gone: the pointer decoration is the setting `mods.pointer.decoration` of the *Pointer effects*
  mod. A config that drew one is migrated (schema 9): the mod is switched on with the same decoration. `svc.cursor` no
  longer carries `decoration` and `decoration_reason`.

### Added
- **Voice, a new mod (work in progress).** Dictate into any window with a key (filler words cleaned up, optionally
  polished by your local AI), say a command ("set a timer for five minutes"; anything risky asks first), ask the AI and
  hear its answer read out, and record voice memos — a library with waveforms, rename, trim, transcribe, share to the
  AI. Speech is recognised on this machine with whisper.cpp; a model is downloaded only after you say yes. A mic dot
  shows whenever the microphone is open. Island face, bar glance, panel (Talk · Recordings · Setup), quick tile.
  Home-Manager's `programs.kurashi.voice` ships whisper.cpp (CPU, Vulkan, CUDA or ROCm), Piper and the typing tools and
  sets the key binds.
- **`programs.kurashi.firstPartyMods.enable`** (Home-Manager): every bundled mod loaded and on, and the terminal, Anki,
  the sessions and the web dock with their packages; `firstPartyMods.except` leaves some out. A new bundled mod is on with
  the next update.
- **Automations, a new mod (work in progress).** "If this, then that" for the shell: when an app opens or closes, at a
  time of day or night, when a timer, a Bluetooth device, a network, the battery or any part of the shell changes — only
  if what you add holds — do any of the shell's actions, launch an app on a screen, and undo it when it ends. Rules read
  as sentences and are built from pickers; three presets to start from; Ask first; a log of what ran and why; loops and
  storms are stopped. Settings asks before it is switched on.
- **Time you can see.** A running timer, a focus block or the next calendar event fills the frame's outline (or a bar's
  edge, or its ground: `clock.ambient`) and flashes on the alarm; rain within the hour and a storm warning show there too.
- **Pomodoro and focus, redone.** An intent for each session, the cycle drawn, a big ring with the time inside, "Focus
  until the next event", today against a goal, the streak and the week; a focus holds Do not disturb (switchable), and
  calendar events can too. The Focus tile says who holds it, and "Let notifications through" waives it.
- **Screen time, a new mod (work in progress).** How long you used the computer today and this week, per app, with
  pickups, first and last use, the longest stretch and the uptime; idle and locked time and suspend are not counted.
  Daily and per-app limits with a gentle reminder (opt-in), names hidden for private apps, export and forget. Bar,
  peek, panel (day and week), desk card, launcher (`> screen time`, `uptime`).
- **Lightweight mode.** One switch (Settings › Power › Lightweight) that makes the shell use as little as it can: no
  texture or light, no hand-drawn lines, text effects or font mix, no colour flow, gradient or colours from what plays,
  no wallpaper grade, no blur, short fades for motion, no pointer effects. It lists what it turned off, every held
  setting says "Controlled by Lightweight mode", and everything comes back when it ends. *Automatically: On battery*
  turns it on while the computer runs on its battery.
- **Pointer effects, a mod now.** The trail, sparkles and ring round the pointer are the bundled *Pointer effects* mod
  (off by default): the shell loads nothing of them unless it is on.
- **Anki, a new mod (work in progress).** Review your due cards from the bar, the sidebar, a card or the Island by
  keyboard (Space shows the answer, 1–4 grade, U undoes), drawn as Anki draws them — readings over kanji, cloze, colours,
  pictures, sounds. Decks with their counts, your streak and a year of review days, Browse with Anki's own search and
  editing in place, Add with Anki's duplicate check (`> anki add <word>`), the clock's day marks. The mod starts Anki
  hidden when needed and syncs after a session; Home-Manager's `programs.kurashi.anki` ships Anki with AnkiConnect and
  can run it as a user service.

### Changed
- **Settings, sorted.** The pages stand in groups — Look, Shell, System, Mods — with Effects, Quick settings and Windows
  and apps as pages of their own; tuning knobs are under Advanced, and every section ends with "More settings (n)" for
  its own Advanced rows. Search finds Advanced settings too and tags them. Pages open what they set up ("Open the
  island's card"), and cards link to their settings. The Sidebars page is one line per side (its button, Open, its key);
  Bars and layout picks the edge from the screen's strips. A mod's page shows its icon; mod panels in lists read by
  name. Old page names still open the right page.
- **For mod authors: one kit.** Tabs, Pill and TextField are shared components; mods share one clock, one way to
  launch the user's app, one action registration and one behaviour-test harness, and a real-shell starter for suites
  (docs/MODS.md).

### Fixed
- A mod switched on in the config whose features use the launcher (Voice) starts with the shell, instead of only when
  switched on by hand.
- Settings opened straight onto a setting shows its section's name in the header, not its key.
- Settings docked in a sidebar takes the keyboard when a bind opens it.
- The terminal in a card or sidebar no longer flashes before the daemon says it shows; the Island's morph springs follow
  the curve of each travel.
- **A card or sidebar opened by a key bind takes the keyboard.** Notes, tasks, the AI's prompt, the timer's minutes and
  the terminal in a card are typed into at once, instead of the window behind them.

## [0.6.0] — 2026-11-28

### Breaking
- **Profiles:** a hand-written profile in `~/.config/kurashi/profiles/` now loads as a snapshot. Add
  `[_profile]` with `kind = "overlay"` to keep the old behaviour. Profiles saved before this version carry no wallpaper
  and no packs: save them again.

### Added
- **Health, a new mod (off by default).** Your watch's figures where you work: heart rate (live when you switch it on,
  or during desk hours), last night's sleep, stress and Body Battery through the day on one ribbon, HRV, VO2 max and
  your runs with their route, 28-day trends. Choose the figures for the bar and the cards in Settings or from the
  module's menu. Every figure says how old it is.
- Health's gentle side: a **morning brief** on your first return to the PC (last night, your energy, the weather, your
  first event), **break reminders** that wait for a meeting to end (opt-in), a **guided breath** on the Island,
  **walk** suggestions on dry afternoons and a **wind-down** with the warm light (both opt-in), sleep dots on the
  clock's calendar, and launcher answers (`sleep`, `hrv`, `last run`, `breathe`).
- Health's week: this week against the last, stress by weekday, and **patterns** counted from your own history (always
  with how many days, never as a cause); **Ask about my week** goes to the AI mod only with a model on this computer.
- Health keeps a private history (yours only, exportable as CSV or JSON, "Forget all data" removes it) and hides its
  figures while the screen is shared (niri) or when you hide them.
- Until a Garmin watch is connected, Health shows a **demo** year, marked as demo everywhere.
- **Health reads Garmin Connect (work in progress).** Make a Personal API key on Garmin Connect's website, paste it in
  the health panel ("Use my Garmin…"): the key goes to your keyring, the source switches to Garmin, and the day's
  figures, sleep, HRV, VO2 max and runs come from your account. Until it has been checked with a real account, a figure
  it cannot find is left out; `health.garmin.sample` keeps a day of Garmin's raw answers to check against.
- A mod can say it is **work in progress** (`preview = true` in its manifest): the Mods page and its page say so.
- `svc.workspaces` says whether the screen is being shared (niri).

### Changed
- **Profiles restore the whole shell.** A profile you save is a snapshot: loading it — here or on another machine —
  sets every setting it covers, and a setting it does not name goes back to the look's value or the default instead of
  keeping what that machine had. It also carries your own palettes, styles, looks and motion packs (written back on
  load; a different file of the same name is kept beside as `.bak-<date>`), and the wallpaper's pictures (each output's,
  the one the theme follows, the rotation's pause). Settings › Profiles says what a load restores, and what it could not
  bring back (a picture that is not on this machine). Bundled profiles still change only what they set.
- **Export carries everything.** Values for one output and places are no longer left out; a place in your home folder is
  written as `~/…`.
- Mods: a new point `profile:<name>` (`ModCtx::profile`) for state of a mod's own that a saved profile carries.

## [0.5.0] — 2026-11-17

### Added
- `> note <text>` in the launcher adds a line to your note (the Tasks mod), as `> task <text>` adds a task.
- `launcher.open {query}`: an action that opens the launcher in a mode, for a key of your own (for example `;` for the
  clipboard history, `:` for emoji).
- **Sidebars on the top and bottom edges.** Settings › Sidebar › Top sidebar / Bottom sidebar: give one its sections
  (the same ones the side sidebars offer, and the mods' panels) and it opens as a sheet out of that edge, joined to the
  bar there — a centred part of the edge (66 %) or the whole edge, 45 % of the screen tall (both under Advanced). Open it
  with `> Top sidebar` / `> Bottom sidebar` or a key of your own (`sidebar.toggle {side: "top"}`).
- **Web dock: sites on the bar.** A site's menu has "Show on the bar": the site then stands on the bar as an icon of
  its own, next to the web dock's, and a click opens the dock's card on it. How many stand there at most is under
  Advanced (4).
- **Web dock: a site's right-click menu in the bar card and the sidebar** (it opened Settings there): move, remove,
  reload, **unload** (new: let the page go now), update the pin to the page it shows, unpin but keep open.
- **For mod authors:** `advanced = true` on a `[[setting]]` puts it behind Settings' Advanced switch.
- **Covers from the web** can be switched off (Settings › Island › Media, Advanced): a player's cover at a web
  address is then not fetched.
- **Large cards.** The wallpaper picker opens as a large card at the bar's centre (60 % × 45 % of the screen, the size
  of the terminal's sheet), and the launcher's appearance menu takes the same size. Any module's card can open large:
  Settings › Layout, Advanced, "Modules that open large"; the size is set beside it.
- The quick card's greeting and the sidebar's header show your account's picture and full name when the account has
  them (set in your desktop's user settings, or a `~/.face` picture); before, only the login's first letter.
- **Wallpaper pickers.** The picker in the appearance menu (the launcher's Wallpaper pane) can now do what the
  wallpaper card can: folders with their path, sort and the ★ Looks filter, the preview with the theme it would give,
  a choice per screen, "Wallpaper only", keep or apply a look, and the card's keys. Both use the room they are given:
  the columns follow the width, the rows the height.
- **Mods page:** a mod that runs a program of its own says which in its row, and its switch asks before it goes on
  ("Switch on" / "Keep off"). A mod that is on but waiting for something it needs names what it waits for. A mod's
  folder is shown with "Open the folder".
- **Dynamic Media Color:** the Now Playing card can keep the cover's colours (as before), blend with the shell, or
  take the theme (Settings › Island › Media, Advanced).
- **Location** (Settings › Power) says which place is in effect and takes typed degrees and a name.

### Changed
- **Side bars work like the top bar.** A card opens out of the bar at its module, the notification centre stands at a
  left bar, and the volume and brightness sliders stand upright in the look's own upright form (they were the
  horizontal slider turned on its side).
- Without a session service (no logind) the power menu's keys and the quick card's Lock and Suspend stay, dimmed, and
  say why; before, they were hidden or failed after the press.
- Dynamic Media Color's colour-wheel blends are drawn on the GPU.

### Fixed
- **Launcher:** `!` (or any mod's prefix) typed while its mod is switched off now says so and opens Mods, instead of
  searching the apps. A `>` command that needs words (`> task`, `> note`) is listed before you type them and fills the
  field when chosen. Sessions, folders and other mod rows show their icon.
- **Wallpaper:** "theme follows the picture" now takes effect when a picture is applied (it was sent in a way the
  shell ignored, so the picker said "Theme not applied yet").
- **Tray:** an icon with empty space round its drawing is trimmed, so it fills its place on the bar.
- **Settings:** search answers as you type on a large schema; a mod's face, panel, widget and desk offers carry its
  translated name; text in the palette editor, pick lists and previews follows the look's type (pixel looks).
- The island's glyphs are the bar's icon size.

## [0.4.0] — 2026-11-16

### Added
- **New mod…** (Settings › Mods, or `> new mod` in the launcher): a page that writes a new mod from the templates —
  what it is, what it starts as, where it shows, what it uses — with the files and the check shown live before
  anything is written. It makes the same files as `kurashi mod new`.
- **For mod authors and the coming catalogue:** `kurashi mod hash <folder>` prints a mod's tree hash (the value
  `nix hash path` prints), `kurashi mod check --summary` what the mod adds, reads, may reach and runs; `tools/mod-index/`
  is the index repository's layout and CI script with an example entry. Installing from an index is not built yet.
- **Location** (Settings › Power): set this computer's place by hand (latitude, longitude) for the night light's sunset
  schedule and the light's daytime. Left off, the place a mod knows is used — the Weather mod's, as before.
- **For mod authors:** a mod can offer the shell its place with `provides = ["location:<name>"]` and `ModCtx::location`;
  the document `svc.location` says which place is in effect and where it comes from.
- **Mods read services and call each other from their own code** (for mod authors): `ModCtx::follow` gives a crate a
  document its manifest names in `uses`, `ModCtx::calls` an action. A mod whose required use is not there stays switched
  on and says what it waits for, and comes alive when it appears.
- **A mod can bring a program of its own, in any language.** Its manifest names the program (`[[host]]`); the shell
  starts it while a view of the mod is up, stops it with the mod, and lets it publish the mod's documents and answer
  its actions — and nothing its manifest does not say. `kurashi mod new --host python` writes a working one, and a
  mod's Settings page says so when it runs a program (docs/MODDING.md "A program of its own").
- `just soak`: an hour of ordinary use in the sandbox, each process's memory once a minute, with growth budgets.

### Changed
- The desk's weather card is the Weather mod's own card now: it stands with the other mods' cards (after the core
  ones, in mod order) and a click opens the weather panel. Your columns and a card you had switched off are kept.
- With the Weather mod switched off, its saved place is no longer used for the night light's sunset schedule: set a
  place under Location, or switch the mod on. The schedule says so when it has no place.

### Fixed
- **Memory.** The daemon no longer keeps the peak of every large job (641 MiB after 42 hours on one machine; it stays
  near 60–70 now), the closed notification centre no longer holds a card for every notification in the history (up to
  270 MiB in the frontend), and the texture cache on disk has a bound (it had reached 8.6 GB). The first start after the
  update removes the old swatches.
- Lyrics follow the player even when their view came up after the song started.
- `just bench-gate` measured binaries of 9 October; it builds and measures the tree's own now.
- The sessions mod's Settings row without noren opens the mod's page (it named a page that does not exist).
- The frontend still grows under continuous use of the island's card and quick settings (about 200 MiB an hour on the
  soak): known, not fixed in this release (docs/BACKLOG.md B156).

### Breaking
- **Config schema 8:** `desktop.weather` is gone (hide the card with `desktop.hidden = ["mod:weather:weather"]`), and
  the card's id in `desktop.left` / `desktop.right` is `mod:weather:weather`. Files are migrated on first start (a backup
  `.bak-v7` is kept); Nix-managed configs that set `desktop.weather` need the new form.
- **IPC / mods:** the actions `lyrics.track`, `sessions.handed` and `sessions.undelivered` are gone, and `mod.sessions`
  no longer carries `handoff`: the mods do this themselves. A bind or script that called them drops the call.
- **Host processes:** a mod's host connection reads `svc.clock` only when the manifest names `doc:svc.clock` in `uses`
  (the web dock does); in return it may read the base set every mod has and what `uses` names.

## [0.3.0] — 2026-11-15

### Added
- **Commands from mods in the launcher's `>` mode**: a mod's manifest declares its actions, and the ones marked as
  commands are listed with the shell's own — `> timer 5`, `> task buy milk`, `> wallpaper next`, `> terminal`,
  `> btop`, `> weather`, `> ask …`; the words after a command are its argument.
- **Mods bring their own menu rows**: a right click on a mod's module shows its rows first (the timer: start, 5 minutes,
  pomodoro, stop all), and the desktop's menu shows what the enabled mods put there (the wallpaper's next, random,
  choose).
- **`kurashi mod new`**: writes a new mod from templates — its bar module, peek, panel, desk card, quick tile, menu and a
  setting, whichever you tick — with its icon, its copy in English and Japanese and a checklist. **`kurashi mod check`**
  holds any mod to the rules that make it feel native; `kurashi mod points` lists every place a mod can stand in.
- A mod ships its own strings (`i18n/<locale>.toml` in its folder) and its own icon (shown on its Settings page).
- `kurashi act --list` shows a declared action's typed arguments; a wrong or missing argument is refused before
  the action runs.

### Breaking
- **IPC:** a document no longer carries `null` anywhere: `svc.pointer` has no `output` while the pointer is on none, and
  a workspace in `svc.previews` has no `still` until one exists. A client that tested for `null` tests for absence.
- **IPC:** the actions whose manifests type their arguments (`timer.start`, `tasks.add`, `wallpaper.next`, …) refuse an
  argument of the wrong type or out of range with `error.args.invalid` before the action runs.
- **Launcher:** the `>` list's "web" row is gone (it needed a pin it was never given); the web dock's command is
  `> web dock`.

### Changed
- **Mod manifests** (`mod.toml`) gain `icon`, `uses`, `points`, `[[action]]`, `[[menu]]` and `[skips]`
  (docs/MODS.md "Integration contract", K154). Existing manifests keep working; `kurashi mod check` says what a mod
  still owes.

### Fixed
- A document could carry `null` (`svc.pointer`'s output, a workspace's missing still), which a later patch removed while
  a snapshot kept it; the daemon now takes it out everywhere (B143).
- The system monitor's mod did not declare that it starts its monitor through `systemd-run` (B142).

### Development
- `just gate` (the one check before a merge), `just sweep`, `just timings`, `just clones`; tests run with nextest
  (9 min → 3 min); the dev shell links with mold (a rebuild after an edit: 16 s → 4 s); a clone ratchet in `just check`;
  `just suites --changed` runs one mod's suites for a change inside that mod (K153).

## [0.2.0] — 2026-11-13

### Fixed
- The terminal had no way out but its key: a **Put away** key in its tab row (names the key), the drop-down goes when its
  last shell exits (`exit`), and it hides when you click elsewhere by default (`hide_on_blur` now on; Pin keeps it out).
- After a rebuild that changed the daemon (e.g. enabling the terminal) the shell did not come back: the frontend's unit
  `Requires` the daemon, so Home-Manager's stop of kurashid stopped it too. It now `Wants` the daemon and reconnects (B140).

### Added
- **Attached OSD** (`osd.place = edge`, `osd.edge`): joined to a screen edge and sliding out of it, upright on the left or
  right, as Caelestia has.

## [0.1.0] — 2026-11-13

The first versioned release: everything built in sessions 1–33 (see `docs/PROGRESS.md` and `docs/HANDOVER.md` for the
history). New since the last merged PR (#60):

### Added
- **Embedded terminal** (mod `terminal`, docs/ux/terminal.md): a Yakuake-like drop-down from the main bar, an edge or
  floating; tabs; a bar module with icon, status and input modes; a sidebar section and bar card on the same sessions; a
  default and favourite folders; `!` in the launcher runs a command. Its own host process (`qs-terminal`, QMLTermWidget).
- **Right-click menus** on the desktop, the bar's background and web pages, on one menu system with the module menus
  (docs/ux/context-menus.md).
- **Launcher providers for mods** (K150): `/` opens an address or a search in the web dock; the terminal's `!` and entries.
- **Launcher clipboard in two columns**: one-line rows with the selected entry's picture or whole text beside them.
- **Web pages follow light and dark** (`prefers-color-scheme`), live.
- **A proper OSD** (K152): volume, mute, mic mute, brightness and keyboard layout as one pill in the look — bottom, top,
  centre or the island (`osd.*`); `kurashi act osd.show '{"label": "…", "value": 0.4}'` for your own scripts.
- **`config.toml.example`**: every option of the shell and its bundled mods, annotated, at its default — generated and
  checked by a test; installed under `share/doc/kurashi/`.
- **Versioning** (K151): `kurashi --version`, the version in `kurashi doctor` and Settings.

- **Work sessions** (mod `sessions`, off by default): noren's sessions and folders in the launcher, "Open in…" (the
  shell's terminal, a terminal window or another installed terminal), the desk saved and restored per project;
  `programs.kurashi.sessions.enable` ships noren and its tools.
- **Wallpaper & Theming menu**: an icon rail (Wallpaper, Colours, Style, Material, Motion, Effects, Fonts) with a live
  preview you can switch off, in the launcher or as a card (`launcher.appearance_opens`).
- **Terminal polish**: the shell's tab row, menus and notices; the look's own terminal colours (`term.*`).

### Fixed
- Two mods that both have strings (the terminal and sessions) could not be enabled together (B137).
- A hover-opened sidebar closed while the pointer rested on the docked Settings' page drawer or menus (B136).

### Changed
- The web dock's Online mode lists sites only; Local lists the shell's views (session 32, merged in #60).
