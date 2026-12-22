# W119 — Animations (Opus) — starts when an agent slot is free, after W118's first parts are merged
Branch `feat/s40-motion` · worktree `~/.cache/kurashi-wt/w119`

**Goal.** Every movement of the shell is smooth, short, interruptible and of one hand (`docs/ux/motion-engine.md`, `docs/ux/motion.md`, K184).
Film each surface's open, close and reversal on nested niri frame by frame, in each motion form and look family; list hitches (first
frame, dropped frames, a jump at landing, a reversal that restarts), then fix them at the shared place. The surfaces W112 did not
review come first: greeter, lock, the dock, peeks, Settings' motion preview; then lists (add, remove, reorder), tiles, tabs,
toasts, workspace switches. Reduced motion stays complete. I180, B80, B96, B104 belong here.
**Budget.** 0 idle frames; open p99 ≤ 16.6 ms on this machine; no window grows its memory by an animation (docs/BENCH.md).
**Owned.** `frontend/core/motion`, `crates/kurashi-motion`, `frontend/shaders`, the hosts' form code in `frontend/surfaces`.
**Acceptance.** `test-motion`, `test-recipes`, `test-ws-motion`, `test-niri-motion` green; a table of frame times before and after in BENCH.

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
