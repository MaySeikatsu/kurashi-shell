# Cards, bar widgets and mods: the review sheet (W118, session 40)

Every bar module and mod glance, its panel or card, the desk cards, the control centre and the sidebar's picker, shot on
nested niri with real-looking content and in their empty, loading and error states: `sekai` dark (outlined blocks, pills,
depth) and `terminal` light (square, opaque, one hairline). Read against `docs/DESIGN-SYSTEM.md` and the kit: hierarchy,
spacing, alignment, type sizes, touch size, what is shown first, keyboard, names for a screen reader. Ordered by how often a
person sees the thing. Shots: `docs/media/s40/cards/` (before | after).

## The family's rules

| Place | One form | Part |
| --- | --- | --- |
| Bar glance | an icon at the bar's icon size, its figure in caption size, bold, tabular digits; a scale is a hairline under the figure and never moves it; a side bar stacks the same parts | `ModWidget`, `GlanceRow`, `GlanceText`, `GlanceMeter` |
| Desk card | a small capital title, a quiet word at its end (how fresh, how many), the content; one padding, one hairline; a click opens the panel | `DeskCard`, `Caption` |
| Panel | the title, one quiet line under it (what it does now, what went wrong in the error colour), its keys at the end; views as line tabs; pills only for a choice inside a view | `PanelHead`, `Tabs { form: "line" }`, `Caption` |
| Block in a card | as high as its content **and** its chrome (outline, bevel, shadow) | `Block.chromeH` |
| States | loading is said as loading, never as switched off or as an empty figure; empty says what to do; an error says the reason | `PanelColumn`, `LoadingText`, `Note` |
| Square looks | pills, chips and check marks take the look's corner | `Pill`, `Chip`, `Tabs` |
| Lists to choose from | what is in use first, in its own order; then groups, by name; each once; the order holds while the list is open | `SectionPicker`, `Desktop.arrange` |

## Findings, most seen first

Scores: 1 (does not fit) to 5 (nothing to add), before → after.

| Part | Before | What was wrong | Now |
| --- | --- | --- | --- |
| Bar glances (15 mods) | 2 → 5 | text size and weight differed from mod to mod and from the core modules; meters pushed the figure off the line; side bars cut or overflowed ("25 min") | one form; "25m" on a side bar |
| Core bar modules | 4 → 5 | the layout's name and the levels in another weight; the clock light on a side bar | the same figure text |
| Desk cards | 2 → 5 | three title forms, two borders, freshness in four places; the health card empty was a title over a bare strip | `DeskCard` with title and aside; the empty card says so |
| Control centre | 4 → 5 | a trailing dot at a wrapped line's end; two mod tiles drew a glyph where the others have an icon | fixed |
| Notification centre and the Island's list | 3 → 4 | a mod holding do not disturb read "On until you turn it off" | "Held by {who}" (I662) |
| Panels: heads and tabs | 2 → 5 | each its own head (no title, a title in regular weight, a verdict, a row of buttons); tabs as buttons, pills or text | `PanelHead`, line tabs |
| Card scroll bar | 2 → 5 | stood on the panel's keys, so six panels kept a strip free by hand | in the card's padding, never wider than it |
| Timer | 2 → 5 | Stop hung out of the hero and the countdown's words were cut in outlined looks; two fields of its own | blocks hold their content; the kit's fields; the hint stays while the field has the keys |
| Automations | 3 → 5 | preset cards cut "+ Add"; the confirm box too low; the loading line black on dark | fixed |
| Anki | 3 → 4 | a review read "switched off" while loading; "closes in 11 min" for 10; wide readings pushed words apart | fixed (I665; the default deck is open) |
| Health | 3 → 4 | no title; loading read "off" | fixed; the sharing note still takes two lines each time |
| Screen time | 3 → 5 | the total stood over the tabs it does not belong to, so the day's stepper repeated it | the total in the day, with the stepper beside it |
| Weather | 4 → 5 | an undefined flag while there is no sun time | `PanelHead`, fixed |
| System monitor | 4 → 5 | the culprit's box stopped short of the panel's edge; the headline in another weight | whole width, one weight |
| Voice | 3 → 4 | Setup opened scrolled to its last button | opens at its top, the keys on the tab (I679; the durations in ja need the crate) |
| Sessions, tasks | 3 → 5 | double padding; tabs and captions of their own; text in the toolkit's fallback font | the kit's |
| Wallpaper | 3 → 4 | title in regular weight, a text "…", round chips in square looks, a field of its own | the kit's forms |
| Handwriting | 2 → 4 | no title, own buttons and field, 1020 px wide for one field | the kit's; 520 px until a font is open |
| 32 texts in 17 files | 1 → 5 | no font family: the toolkit's fallback font | `Label` |
| Sidebar's section picker | 2 → 5 | the schema's order, used and unused mixed, no groups | shown here, shell, mods, groups |
| Desk edit mode | 3 → 4 | hidden cards between the shown ones | hidden ones at the end |

## Shots

- `bars-*.webp`: the bar, core modules and every mod glance.
- `desk-*.webp`: the desk cards.
- `panels-*.webp`: every mod's panel, the clock's card and the control centre (the system monitor's is left out: it lists
  the programs of the machine it was shot on; its suite's `shots/` have it with made-up ones).
- `states-*.webp`: empty, loading and error of the panels.
- `picker-sekai-dark.webp`: the sidebar's section picker, before a tick and after it (the row stays).

## Left

- Voice's durations are written in the crate ("5 min" in a Japanese line): send seconds, format in the view (I679).
- Anki's Add opens on the first deck by name when none is remembered (I665; the crate chooses it).
- A mod's quick tile cannot be moved or taken out in the control centre's edit mode (`quick.tiles` names core controls only).
- The Settings app's add lists are W117's.
