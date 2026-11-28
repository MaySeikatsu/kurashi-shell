# W107-red-suites — the suites red on main (B145): a real cause for each

**Model:** opus · **Base:** `feat/s37c` · **Rows:** B145 (read it whole: what is known and what was tried), B123/B156
(the web dock's growth), I578.

## Goal
Each of these fails alone on `main` and on `feat/s37c`; find the cause, decide product or suite, fix it, and put the
suite in the merge set when it is green alone twice:
- `mods/calendar/test-calendar.sh` (`DECORS=sekai`): after `key tab return` in the clock card the card is already gone
  (the details shot is empty), so "Escape in the details leaves the card open" fails; in `none` it works. Not the card's
  keyboard mode (tried: an exclusive keyboard for every non-hover card changed nothing). Also its events at now+25 min
  fail after 23:35 (build them from today's noon).
- `mods/sysmon/test-states.sh`: "End on the culprit recorded no TERM" and "the refused End was not shown as refused"
  — the keyboard walk (`press tab … return`) closes the panel (the shots show no card).
- `mods/terminal/test/test-terminal.sh`: "material light: the card came to rest before its text" (a different look each
  run: a race).
- `mods/webdock/test/test-dock.sh`: "growth: 20 reveal/hide cycles add at most 1 MiB of USS" — B123/B156; find what
  grows (the windows that unmap) or show it is measurement noise and make the check honest.
Read each suite and its shots; reproduce on nested niri (`tools/bench/niri-sandbox.sh`, with your own sandbox name) when
the product is suspect. Hand-made key sequences that depend on focus order should become condition waits or
`kurashi act` where the check is not about the keys.

## Rules
Owned: those suites, the products they find broken (minimal fixes; a design change → a BACKLOG proposal), the merge set
line in `tools/test-suites.sh`. A parallel agent (W106) moves shared blocks into the kit and `frontend/test-lib.sh`: keep
your suite edits small so the merge is easy. `nix develop`; `git add` before nix;
`CARGO_TARGET_DIR=$HOME/.cache/kurashi-agents-target/W107`; branch `feat/w107-red`; conventional commits, **no AI
attribution / Co-Authored-By lines**; sandboxes only; `df -h ~` before suites (stop under 25 G). Report (terse): per suite
— cause, fix, result alone twice; `just check`; branch and last commit.
