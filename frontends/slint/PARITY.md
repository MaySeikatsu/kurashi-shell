# How far this frontend is

Against the main shell (Quickshell) at 0.9.0. **done**: the same job in every state it has. **partly**: it works, and the
note says what is not there. **missing**: not there. **impossible**: Slint 1.19 cannot here, and why. Everything the daemon does
(config, actions, services, search, relevance) is the same by nature: nothing here has logic of its own.

The frontend is **not full** yet: the rows that say *missing* are the list to work through.

## Surfaces

| Surface | State | Note |
| --- | --- | --- |
| Bar, all four edges, docked, floating, hidden | done | one bar per edge and output, from `runtime.layout` |
| Bar without room | done | the middle keeps its place, then the crowded side's inner end goes into the "…" card |
| Bar without room: text gives way before a module does | partly | the window list, the island and lines first, then the others' words from the crowded side's inner end; the elastic ones go to one short form, they do not share what is left |
| Modules without a bar | done | each zone on its own ground |
| Module groups | partly | drawn in order; no pill of their own round a group |
| Workspaces | partly | names, numbers, dots, wheel, press; the mark does not travel between them |
| Windows of a workspace, tray, keyboard, clock, recorder, session, levels, quick settings' switches | done | |
| Hover on a module | partly | a preview in words; `bar.hover` = card or menu is answered with the preview; no window pictures |
| Island | partly | every core face and every mod's, expanded card, wheel, second glyph; level bars of the sound are not drawn |
| Popups and cards (clock, media, volume, brightness, notifications, power) | done | |
| Quick settings | partly | tiles, sliders, pages, edit mode, footer; tiles are moved with buttons, not dragged; styles other than the grid (phone, flyout, compact, rows) are drawn as the grid |
| Notifications, toasts, do not disturb | done | actions, groups by app |
| On-screen display | done | |
| Session menu | done | the second press of what ends a session |
| Launcher | partly | every mode, keys, preview, calculator; no pinned and recommended rows, no start-menu form, not in the island |
| Clipboard, emoji | partly | lists and grid are there; not checked against a filled history |
| Sidebars | partly | every section, tabs, pinned with its reserve; width is not dragged, sections are chosen in Settings; `group:` sections and Settings inside a sidebar are missing |
| Dock | partly | pins, windows, badges, hiding, magnifying, menu; no reorder by hand, no reflections, no window previews |
| Desk cards | partly | columns, all core cards and the mods'; no edit mode on the desk, no notes posted there |
| Frame, screen corners | done | |
| Joined cards and sidebars | partly | joined to an edge with fillets; not to a bar without a frame; no squircle corners |
| Context menus | partly | bar, module, island, tray, dock and desktop rows from the schema; the menus of pages in Settings are missing |
| Desktop's own right click | done | a surface over the wallpaper; the menu's corner is at the pointer |
| Tray item's menu | partly | tree, checks, submenus; not checked against a large real tree |
| Session lock | partly | plain and big clock; the looks' other sixteen faces fall back to plain, no mod part beside it |
| Polkit | done | through `../shared/kurashi-polkit` until the daemon has the agent (CONTRACT-CHANGE 899) |
| Texture over the whole output | impossible | no blend mode over other windows, and the software renderer has no shader |
| Ambient time (`svc.ambient`, `clock.ambient`) | done | round the frame, along a bar, or as its fill; the clock's preview says it in words |
| Phone form | missing | the bar and its cards work at any width, no phone frame |

## Looks

| Part | State | Note |
| --- | --- | --- |
| Tokens, fonts, both grounds, contrast, inks | done | a change of theme redraws, nothing starts again |
| Blur | done | niri's, in the shape's own outline |
| Decor packs: grounds, bevels, gradients, borders, patterns | partly | from the recipe, never from a look's name; drawn frames (paper, hollow, yorha …), title bars, scroll bars and menu marks of a pack are missing |
| Animated textures, sheens | impossible | they are fragment shaders; the software renderer has none |
| Motion: curves, springs, reduced, off | done | the daemon's tokens |
| Motion forms | partly | every surface grows or slides out of its edge; the other forms (ink, shape layers, travelling pill, text effects) come as grow |

## Settings

| Part | State | Note |
| --- | --- | --- |
| Pages, sections, folds, advanced, search, undo and redo | done | rows from the schema document |
| Every control kind, provenance, why a control is inert | done | |
| Per output | partly | scope and writing are there, not checked with two outputs |
| Shortcuts: recording, taken keys | done | the compositor's own shortcuts are held back while one is recorded |
| Profiles | done | what a switch would change, before it |
| Mods | partly | switch, reach, settings, permissions; no editor for a new mod |
| Lists of records | done | |
| Pictures: layout screen, motion stage, decor and texture previews, palette and curve editor | missing | their values are plain rows |
| A running window goes to a page it is asked for | missing | needs CONTRACT-CHANGE 898 |

## Mods

Each with its widget, tile, island face, desk card and slots where its manifest provides them.

| Mod | State | Note |
| --- | --- | --- |
| ai | partly | chats, history, models, reasoning, code; one line to write in |
| anki | partly | review by keys, decks, add, heat map; no live check or preview of a new card |
| automations | partly | rules, log, test, questions; the editor is text with a live reading of it, no builder |
| calendar | done | |
| easter-eggs | done | actions only |
| handwriting | done | |
| health | partly | every tab, breath, breaks; no read-out under the pointer, no baseline bands |
| lyrics | done | |
| pointer | done | trail, sparkles, ring, and the look's own; a window only while the pointer moves |
| screentime | done | |
| sessions | done | with the chooser window |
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
| en, ja | done | the shell's own files; the month's name is written here for the two |
| First day of the week, week numbers | done | |
| Accessible names and roles | done | an AccessKit bridge of our own (Slint's is a private part of its winit backend); a control does not say where on the screen it is; not listened to with a screen reader |
| Figures of one width | missing | Slint has no font features: a clock in Inter moves by a pixel when a 1 comes |
| Input methods | done | `text-input-v3`; not tried with a real one |
| More than one style in a paragraph | done | Slint's `StyledText`; it can be selected |