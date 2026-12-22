# How far this frontend is

Against the main shell (Quickshell) at 0.10.0. **done**: the same job in every state it has. **partly**: it works, and the
note says what is not there. **missing**: not there. **impossible**: pleamar 0.8.16 cannot, and why. Everything the daemon
does (config, actions, services, search, relevance) is the same by nature: nothing here has logic of its own.

The frontend is **not full** yet: the rows that say *missing* are the list to work through.

## Surfaces

| Surface | State | Note |
| --- | --- | --- |
| Bar, all four edges, docked, floating, hidden | done | from `runtime.layout`; four outputs at most (`screens: each`) |
| Several outputs | partly | bars, frame and corners on each, a card or a sidebar on the one with the focus, an output that comes or changes its mode (seen with two in headless sway); the desk, a pinned sidebar and the dock show the first output's content on all |
| Bar without room | partly | the crowded side's inner end gives way and a last cell counts what did; no card of those, no text that shortens before a module goes |
| Modules without a bar | done | each zone on its own ground |
| Module groups | partly | drawn in order; no ground of their own |
| Workspaces | partly | names, dots, press, wheel; the mark does not travel between them |
| Tray, keyboard, clock, recorder, session, levels, media, quick settings' switches | done | |
| Hover on a module | partly | a preview in words; no window pictures |
| Island | partly | every core face and every mod's, expanded card, wheel; no level bars of the sound, no second glyph |
| Cards (clock, media, volume, brightness, notifications, power, bluetooth) | done | they keep to the settings' share of the screen |
| Quick settings | partly | tiles, sliders, pages, edit mode, footer; tiles are moved with buttons, not dragged; the styles other than the grid (phone, flyout, compact, rows) are drawn as the grid |
| Notifications, toasts, do not disturb | done | actions, groups by app |
| On-screen display | partly | at a side edge the level is a ring, not a bar on end |
| Session menu | done | the second press of what ends a session |
| Launcher | partly | every mode, keys, calculator; no pinned and recommended rows, no start-menu form, not in the island |
| Clipboard, emoji | partly | the grid of emoji is checked, the list of the clipboard not against a filled history |
| Sidebars | partly | all four edges, every section, tabs, pinned with its reserve; sizes are not dragged; `group:` sections and Settings inside a sidebar are missing; a pinned one lies over windows' popups (its level is written in the scene) |
| Dock | partly | pins, windows, hiding, menu; not on side edges of several outputs, no reorder by hand, no magnifying, no window previews |
| Desk cards | partly | columns, all core cards and the mods'; no edit mode on the desk, no notes posted there |
| Frame, screen corners | done | |
| Joined cards and sidebars | partly | a sidebar joins its edge and the bars at its ends; no fillets: a shape has one radius for all its corners and no concave ones |
| Context menus | partly | bar, module, island, tray, dock and desk rows from the schema |
| Desktop's own right click | missing | |
| Session lock | partly | plain and big clock; the looks' other sixteen faces fall back to plain; every monitor shows the same, the field too |
| Polkit | done | through `../shared/kurashi-polkit` until the daemon has the agent (CONTRACT-CHANGE 899) |
| Texture over the whole output | impossible | no blend mode over other windows |
| Ambient edge light and fill (`svc.ambient`) | missing | |
| Phone form | missing | |

## Looks

| Part | State | Note |
| --- | --- | --- |
| Tokens, fonts, both grounds, contrast, inks | done | a change of colours redraws; a change of fonts or motion reads the scene again (0.4 s Settings, 1.2 s shell) |
| Blur | done | niri's, in the shape's own outline |
| Decor packs: grounds, bevels, gloss, gradients, borders | partly | from the recipe, never from a look's name; patterns, drawn frames, title bars and scroll bars of a pack are missing |
| Drawn frames cut in nine | impossible | no nine-patch picture; it would be nine images for every ground |
| Animated textures, sheens | missing | pleamar has `shader` blocks; none is written |
| Motion: springs, reduced, off | done | the daemon's tokens |
| Motion: timed curves | partly | a follow knows springs only: a curve comes as the spring that settles in the same time |
| Motion forms | partly | a card grows out of what was pressed or stands and fades; the other forms come as one of these |
| Variable fonts | partly | weights only; no other axis, no letter spacing |

## Settings

| Part | State | Note |
| --- | --- | --- |
| Pages, sections, folds, advanced, search, undo and redo | done | rows from the schema document |
| Every control kind, provenance, why a control is inert | done | |
| The keyboard: Tab from the head over the pages into the page, Enter, arrows, letters start a search | done | |
| Per output | partly | scope and writing are there, not checked with two outputs |
| Shortcuts: recording, taken keys | partly | the compositor's own shortcuts still act while one is recorded |
| Profiles, what was changed | done | what a switch would change, before it |
| Mods | partly | switch, reach, settings, permissions; no editor for a new mod |
| Lists of records | done | |
| Pictures: layout screen, motion stage, decor and texture previews, palette and curve editor | missing | their values are plain rows |
| As a sheet of the shell (`settings.window`) | missing | always a window |
| A running window goes to a page it is asked for | missing | needs CONTRACT-CHANGE 898; a second one opens |

## Mods

Each with its widget, tile, island face, desk card and slots where its manifest provides them.

| Mod | State | Note |
| --- | --- | --- |
| ai | partly | chats, history, models; one line to write in; the answer is plain paragraphs, no code blocks |
| anki | partly | review by keys, decks, add, heat map; seen without a running Anki only |
| automations | partly | rules, log, test, questions; no builder |
| calendar | done | seen without events only |
| easter-eggs | done | actions only |
| handwriting | done | |
| health | partly | every tab, breath, breaks; no read-out under the pointer |
| lyrics | done | |
| pointer | missing | trails and rings over the whole output |
| screentime | done | |
| sessions | done | with the chooser |
| sysmon | done | |
| tasks | partly | the note is added to, not edited freely |
| terminal | partly | card, sidebar, drop-down over the host's window; no field in the bar, no grip for the height |
| timer | done | |
| voice | partly | talk, memos, setup, microphone mark; the key is pressed, not held; a memo is not trimmed |
| wallpaper | partly | library, Wallhaven, theme from a picture; no walk through the grid by keys |
| weather | done | |
| webdock | partly | card and sidebar; the strip at the screen's edge, the address field and the grip are missing |

## Words

| Part | State | Note |
| --- | --- | --- |
| en, ja | done | the shell's own files |
| First day of the week, week numbers | done | |
| Accessible names | partly | every cell has a name for AccessKit; not listened to with a screen reader |
