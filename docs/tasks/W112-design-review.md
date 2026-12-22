# W112 — design decisions reviewed, and the open visual bugs

**Model:** opus · **Base:** `feat/s39` · **Branch:** `feat/s39-design` (a worktree of its own)
**Goal (the user, session 39):** "critically review design decisions and improve on them, make sure those apply to all
surfaces and tools that are dependent on that decision and make sure to not introduce bugs along the way. Also fix
potential visual bugs that were still open."

## A. Visual bugs (rows in docs/BACKLOG.md; read each row whole, check it still stands before fixing)
I694 (choose and build: the rule cut and the rest look should come with the form's progress, not on landing; no new
blur of windows is possible) · B112, B115 (sheet forms) · I692, I693 (beside and under a pinned top sheet) · B82 · B139 ·
B79 (Glow: check what the later sessions left) · B104 · I161 · I179/I180 · I638, I643, I644, I645 (Settings) · I686 ·
I689 (ensure the focused item is in view, once, in the card) · I663 (NaN alpha).
Others you find in the screenshots: fix when small, else report.

## B. The review
Read VISION, DESIGN-SYSTEM and the K-decisions on surfaces, joins, motion, tokens and Settings. Pick the few decisions
(at most five) that are applied unevenly or do not hold up, improve them, and carry each through **every** dependent:
shell surfaces, Settings, greeter, lock, mods' panels and glances, the mock, docs. Prefer making an existing rule hold
everywhere over new looks. The user's taste is on record in DECISIONS and INBOX: do not reverse a decision they made;
list such a proposal in the report instead. No new Settings option unless unavoidable (then `advanced`).

## Owned paths
`frontend/**`, `settings/**`, `greeter/**`, `mods/*/qml/**`, `crates/kurashi-theme/**`, `crates/kurashi-layout/**`, `i18n/**`
(your keys), `docs/DESIGN-SYSTEM.md`, `docs/ux/**`, `docs/tasks/W112-*`.
**Not yours (the lead edits them now):** `frontend/core/{Store,Link,Watch,ModLoader}.qml`, `frontend/shell.qml`,
`frontend/components/bar/ZoneRow.qml`, `frontend/components/sidebar/LeftColumn.qml`, `frontend/test-lib.sh`, `settings/core/**`,
`palettes/**`, `tools/**`, `crates/kurashid/**`, and in `frontend/surfaces/Stage.qml` the window's `visible` and its unmapping.

## Rules of this card
- **No full builds**: the lead compiles once at the end. QML runs on the binaries in
  `/home/maike/Projects/kurashi-shell/target/debug` (`KURASHI_BIN_DIR`, read only). Rust: `cargo check -p` and the tests of the
  crate you touched only, in `CARGO_TARGET_DIR=$HOME/.cache/kurashi-agents-target/w112`. What needs a new daemon to be
  seen: say so in the report.
- Disk: about 20 GB free on `/` and other projects build there. Under 12 GB free: stop starting sandboxes, tell the lead.
  Remove each sandbox after use.
- Visual checks on nested niri only (`tools/bench/niri-sandbox.sh`, headless), never on the user's display. **Known (B161):
  it does not isolate `HOME`** — export `HOME` to a folder in your sandbox before starting it, and never press an export.
- No idle frames, timers or polling added (Ma); renderers bind tokens, never theme names; strings through i18n en + ja.
- New K-decisions: write the text in your report (K184 onward); the lead files DECISIONS, BACKLOG, CHANGELOG and versions.

**Acceptance:** before/after shots on nested niri for each visual fix; `frontend/test-*.sh` suites that name a file you
changed run once at the end, at most 2 at a time (`tools/test-suites.sh -j 2 <names>` builds: run the scripts directly).
Report as in docs/tasks/README.md rule 8, plus per bug: fixed / already gone / left, with why.
