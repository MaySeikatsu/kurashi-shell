# W113 — the suites that are red

**Goal.** Each suite below passes alone three times in a row, because the product or the suite was fixed — never because a
check was dropped or loosened. Say for each which of the two it was.
**Rows.** B92 (`test-quick-modules`), B113 (`test-launcher`), B145 (`mods/terminal`, webdock `test-dock`), B154
(`test-toasts`), B155 + B158 (`settings/test-sheet`), B159 (`frontend/test-controls`), B165 (`mods/handwriting`; B164's
stale lock marker is fixed in `tools/bench/sandbox.sh`). Inbox: read the section of each area touched.
**Owned paths.** The suites (`**/test*.sh`, `frontend/test-lib.sh`, `tools/testkit/`), and the product file a failure is
traced to. Shadows (`RectShadow`) are the lead's; W112 holds the visual design (branch `feat/s39-design`): look at its
diff before editing a component, and keep product edits small.
**Contracts.** Frozen. A need goes to the report, not to `docs/CONTRACT-CHANGE.md` (the lead adds rows).
**No Rust build.** Use the lead's debug binaries (`KURASHI_BIN_DIR=/home/maike/Projects/kurashi-shell/target/debug`). A
Rust fix is written and reported as unbuilt.
**Acceptance.** The suites above, alone, three times; a visible change seen on niri (`tools/bench/niri-sandbox.sh`).
**Report.** Per row: cause, fix, the runs' result; what is left and why. No docs edits besides this card.
