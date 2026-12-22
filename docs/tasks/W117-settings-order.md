# W117 — Settings: sorted, calm, best quality (Opus)
Branch `feat/s40-settings` · worktree `~/.cache/kurashi-wt/w117`

**Goal.** The user: "rework and sort the settings menu and cards/widgets to reach best quality". This card is the Settings app: a
person finds any option by looking where they expect it, a page reads top to bottom from what is changed often to what is
rarely changed, and nothing appears twice.

**Do.**
1. Take stock: every page, section and row with its key, as the schema and the mods give them (a table in the brief, made by a
   command, not by hand). Look at each page on nested niri, light and dark, en and ja, at two widths. List what is wrong:
   misplaced, doubled, unclear name, a knob on a plain page, a section of one, a page too long, uneven spacing.
2. Update `docs/ux/settings-rework.md` (K173 is the last sorting: keep what works, say what changes and why) against GNOME, KDE,
   macOS, Windows and the Quickshell shells: the page order and groups, section order, names, what is Advanced (rule: tuning
   knobs are), where each mod's options live.
3. Build it, by attribute in the schema (`#[kurashi(...)]`) and the mods' manifests, never by a list in QML. Keys do not change
   (configs in use stay valid). Then the rows and cards themselves: one spacing rhythm, aligned controls, help text that says
   what happens, the state of a control that has no effect with its reason, previews where a look is chosen.
4. The search finds an option by its old place's words too.

**Owned.** `settings/`, section/order/advanced attributes and labels in `crates/kurashi-schema`, the `[settings]` parts of
`mods/*/mod.toml`, `i18n/{en,ja}/` files of Settings and the schema, `docs/ux/settings*.md`. Not `mods/*/qml` or `frontend/surfaces`
(W118).
**Read.** `docs/ux/settings*.md`, `docs/INBOX.md` "Settings app", open BACKLOG rows that name Settings, K173 in DECISIONS.
**Acceptance.** `settings/test.sh`, `settings/test-groups.sh`, `settings/test-sheet.sh`, `cargo nextest run -p kurashi-schema` green; before and
after shots of every page in `docs/media/s40/settings/` (webp, small).

## Rules for this session (user, 2026-12-22)
- `docs/tasks/README.md` "Common rules" and `CLAUDE.md` hold. No AI attribution lines in commits. Own worktree, own branch.
- **Stack the compiles.** The machine is a shared 6-core. Write everything of a stage first, then build once. Every cargo or
  nix build goes through `~/.cache/kurashi-agents-target/heavy.sh <command>` (one at a time over all agents, low priority;
  it may wait for its turn). QML needs no build: for QML-only work use the main checkout's binaries,
  `KURASHI_BIN_DIR=/home/maike/Projects/kurashi-shell/target/debug`, read only.
- Never the user's display or session bus (`notify-send` in a plain shell reaches it: only inside a sandbox). Visual checks on
  nested niri (`tools/bench/niri-sandbox.sh`, your own `KURASHI_NIRI_SB_NAME`). Run only the suites your change touches, one or
  two at a time; the lead runs the merge set. Kill only what you started.
- Decide open design questions yourself, best option first; list the choice and its reason in the report.
- Free disk stays above 40 GB: check before a build. Remove your sandboxes and your target dir when done.
- Commit after each finished part, so a stopped session loses nothing. Do not push, do not merge.
