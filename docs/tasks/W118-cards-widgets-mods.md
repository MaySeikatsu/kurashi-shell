# W118 — Cards, bar widgets and mods refined (Opus)
Branch `feat/s40-cards` · worktree `~/.cache/kurashi-wt/w118`

**Goal.** The user: "refine already existing features and plugins/mods", "sort … cards/widgets to reach best quality". Every card, bar
widget, desk card, tile and island face looks and behaves like one family, core and mods alike.

**Do.**
1. A review sheet: every bar module, its card, every mod's widget, panel, desk card, tile, peek and face, shot on nested niri in
   two looks (sekai and one square, opaque one), light and dark, with real-looking content (each mod's fixture or fake
   programs) and its empty, loading and error state. Score each against `docs/DESIGN-SYSTEM.md` and the kit: hierarchy, spacing,
   alignment, type sizes, touch size, what is shown first, keyboard, names for a screen reader.
2. Order the findings by how often a person sees the thing; fix from the top. Prefer the shared part (`frontend/components`,
   the kit, `ModWidget`, `Ring`, `Fact`) over a fix in one mod. I680's rest (the `ModWidget` base) belongs here.
3. Sorting: the order of widgets and cards wherever they are listed or added (the add-widget list, quick settings tiles, desk
   card picker, sidebar sections): grouped, the used first, each once.
4. Per mod, the one or two gaps that keep it from feeling finished (its brief's definition of done, open BACKLOG rows). Small
   and complete beats large and half-done.

**Owned.** `frontend/components`, `frontend/surfaces` (not `core/motion`), `mods/*/qml`, `mods/*/i18n`, `i18n/*/mod-*.toml`, the mods' crates where a
card needs a value it does not get. Not `settings/` or the schema (W117).
**Read.** `docs/DESIGN-SYSTEM.md`, `docs/MODS.md`, INBOX "Shell" and "Mods", open BACKLOG rows of the parts you touch, K184–K188.
**Acceptance.** Each touched part's suite green; the review sheet as `docs/ux/cards-review.md` with before/after shots in
`docs/media/s40/cards/` (webp, small); list the mods to bump.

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
