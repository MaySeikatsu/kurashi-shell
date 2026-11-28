# W102-settings-rework — Settings, sorted: a clean menu, Advanced for the knobs, links between cards and pages

**Model:** opus · **Brief:** you write it, `docs/ux/settings-rework.md` (read `docs/ux/settings.md` and
`docs/ux/settings-sections.md` first) · **Decision:** you draft it in the brief; the lead files the K-entry ·
**Inbox (docs/INBOX.md › Settings app):** the Sidebar section is a mess (→ I595), resort the menu and use Advanced so it
does not overwhelm (→ I596), the Layout page is a mess, duplicated and unclear (→ I598); the ask about a mod row's icon
(→ I573) if it fits · **Base:** branch `feat/s37` (0.6.0).

## Goal (the user's words, session 37)
"Work on the freshly sorted and optimized menu and settings rework, work out what would be advanced settings and which
ones should be exposed in the default menu or even their own menu category. It should always keep clean and easily
understandable UX/UI in mind and also make notes of shell functions that could/should rather be a mod that plugs into
the shell than a native feature (for example pointer integration, texture/material stuff, shaders, light-source stuff,
custom font and font mixing and so on). Let it think and plan before starting to work; it should end up with a clean,
well organised menu. Menus and cards should also offer options to open the card or open the menu (depending on where you
are) of the specific item. It should work effectively with the workflow in mind: prototype the UI first in QML since
it's quicker than directly building; if finalised, build the final version."

## Plan first (write it before code)
`docs/ux/settings-rework.md`:
1. **Inventory**: every page, section and setting as it is today (from the schema — `crates/kurashi-config` and its
   `#[kurashi(...)]` attributes generate defaults, validation and the pages; rule 3: one schema — and from the mods'
   manifests), with what it does, who needs it, duplicates (I598 names Layout's), dead or confusing ones (I595's sidebar
   toggles: "the quick settings opens the right sidebar" and the others; "keep a closed sidebar ready" is fine).
2. **How others sort it**: GNOME Settings, KDE System Settings (its simple/advanced split), macOS System Settings,
   Windows 11, COSMIC, and the Quickshell shells (Caelestia, end-4, DankMaterialShell, Noctalia) — what goes top level,
   how "Advanced" is done, search.
3. **The new tree**: categories in the sidebar (fewer, clearer; a category of its own where a topic earns it), each
   page's sections, what is on the plain page and what goes under Advanced (rule: a tuning knob is Advanced; the memory
   of the user: new tuning options go to Advanced), naming in plain words, en and ja.
4. **Links both ways**: from a card or panel (quick settings tiles, Stage cards, a mod's panel, the bar's module menu) to
   its Settings page ("Settings for this"), and from a Settings page to the card or panel it configures ("Open"), using
   `settings.open {page}` and the existing open actions; K102 already gives mods with a panel "Open in Settings" — extend
   the pattern to the core's items.
5. **Mod candidates**: a list of the shell's built-in features that would be better as a first-party mod plugging into
   the shell (pointer integration, texture/material, shaders, light source, custom fonts and font mixing, … — look for
   more), each with why, what the core would keep (the point it opens, K154), the effort and the risk. This is a
   proposal for the lead and the user, not work for this card.
6. **Design questions** the owner should decide (I598 asks for them): each with your recommended answer. Do not stop to
   wait — build on your recommendation; the lead relays the questions.
7. Definition of done.

## Build (after the brief)
- **QML first**: prototype the new sidebar and pages against `just mock` (and the real schema documents), take niri
  screenshots (`tools/bench/niri-sandbox.sh`, the Settings app's own window), compare old and new, then make it real.
- The schema stays the one source: page, section, order and `advanced` live in the `#[kurashi(...)]` attributes (and the
  manifests' `advanced = true` for mods); no hand-kept parallel list in QML. If the attributes lack something (a
  category, an order), extend the derive and its golden fixtures (that is a contract: update the fixture, PROTOCOL if
  the schema document's shape changes, and draft the decision).
- Search keeps working over Advanced options (shows them, says they are Advanced).
- `config.toml.example` regenerated (`UPDATE_GOLDEN=1` for the golden test); the docs the schema generates too.
- Settings suites green alone: `settings/test.sh`, `settings/test-groups.sh`, `settings/test-mod-editor.sh`,
  `settings/test-dock.sh` and any suite naming a page you moved (grep for the page names in `*/test*.sh`; update their
  expectations where the move is the point, and say so).

**Focus (the user, session 37):** a view opened by a bind or an action takes the keyboard at once. The lead adds the host
side in `frontend/surfaces/Stage.qml` and `Sidebar.qml` now (K171: a view's root may declare `property Item focusTarget`);
leave those two files to the lead. Settings' search field should take the keys when Settings opens from a bind.

## Owned paths (edit only these)
`settings/**`, `crates/kurashi-config/**` (the schema's attributes and the derive; not the config's meaning), the
generated docs and `config.toml.example`, `i18n/{en,ja}/settings*.toml` and the schema's label files, `docs/ux/settings-rework.md`,
golden fixtures of the schema, `frontend/components/**` and the core's card views for the "Settings for this" links (not
`frontend/surfaces/Stage.qml`, not `frontend/surfaces/Sidebar.qml`), the suites' expectations as above. A parallel
agent (W101) builds an Anki mod: do not touch `crates/kurashi-mod-anki`, `mods/anki`, `nix/**`. Anything else: a row in
`docs/CONTRACT-CHANGE.md`, code against a stand-in, report it.

## Rules
`nix develop` for every command; `git add` new files before any nix command; `CARGO_TARGET_DIR=$HOME/.cache/kurashi-agents-target/W102`;
build only what you need (`cargo check -p`, `cargo nextest run -p`), `just check` once at the end (the clone ratchet
must not rise). Conventional commits on your worktree branch, **no AI attribution or Co-Authored-By lines**. Sandboxes
only, never the user's display; kill only your sandbox's PIDs. Do not edit a tree whose suites are running. Check free
disk before suites (`df -h ~`; stop and report under 15 G).

## Report (terse)
The new tree (old → new, one line per moved item is fine in the brief; the report gives counts); the design questions
with the answers you built on; the mod candidates (top 5 with one line each); what is left; suites and check results
with numbers; screenshot paths; backlog rows you propose; contract changes.
