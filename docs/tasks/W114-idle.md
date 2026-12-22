# W114 — idle is silent, and the frontend's weight

**Goal.** At rest the shell draws nothing and wakes for nothing (rule 5), and it holds less memory at one output.
**Rows.** B57 (idle commits), B58 (idle wakeups, gradients), I344 (styles that wake 12×/s or commit once a second), B149 (the
minute's burst: 207 × `openat("/")`), B153 (PSS per output, 8 mapped layer surfaces at idle against 4). For B153: what can
go without changing what the user sees; the budgets themselves are the user's.
**Not this card.** The growth while cards open and close (B156) is the lead's; `RectShadow` too. W112 holds the visual design
(branch `feat/s39-design`): look at its diff before editing a component. W113 holds the suites.
**Owned paths.** `frontend/surfaces/`, `frontend/core/` and the component a wakeup is traced to; `tools/bench/` for a missing
measurement. Keep edits small. No visible change.
**Contracts.** Frozen; a need goes to the report.
**No Rust build.** `KURASHI_BIN_DIR=/home/maike/Projects/kurashi-shell/target/debug`. A Rust fix is written and reported as
unbuilt. The machine is busy: judge by counts (commits by layer, timerfd, syscalls), not by CPU time.
**Acceptance.** Per style named in I344 and for the default look: commits and wakeups at rest before and after, in the
report; `just suites --changed` passes.
**Report.** Per row: source, fix, numbers; what is left and why. No docs edits besides this card.
