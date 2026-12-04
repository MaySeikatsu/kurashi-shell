# W106-kit — one place for what the new mods repeat (K153)

**Model:** opus · **Base:** `feat/s37c` · **Rows:** I629, I631 (Tabs and a text field in `qs.kit`), I630 (`launch` in
`kurashi-mod-kit`), I626 and I646 (one harness for the mods' behaviour tests and one real-shell suite starter in
`frontend/test-lib.sh`), I668 (an action-registration helper and the fixture-shape helper), I653 (one `Clock` in the kit),
I672 (`niri-sandbox.sh` named per caller).

## Goal
The mods built in session 37 (health, anki, screentime, automations, the timer's redesign) each carry their own copy of
the same blocks, kept apart only to hold the clone ratchet. Move each block to its one place and put every mod on it,
behaviour unchanged: `qs.kit` `Tabs { model; current; label(id) }` (keyboard: Tab reaches it, Left/Right move,
Return/Space open, `Accessible.PageTab`) and `TextField` (placeholder, `secret`, Return → `accepted`, the look's field
form incl. `FieldLine`); `kurashi_mod_kit::launch::{on_path, spawn_app}` (sysmon and anki); a behaviour-test harness
(a fake `Hooks` with documents fed by the test, calls recorded, faces kept, the `Enabled` helper) in `kurashi-testkit` or
the kit's test module, used by health, anki, screentime, automations, timer, calendar, tasks, lyrics, weather; the suites'
real-shell starter (sandbox, own XDG dirs, kurashid, qs, waits) in `frontend/test-lib.sh`, used by the mod suites;
one `Clock`; `tools/bench/niri-sandbox.sh` named per caller by default. Document each in MODS.md "Feeling native" /
`docs/tasks/README.md` as fits. The clone count must fall (`tools/clones.py --update` after), the suites of every mod you
touch pass alone, `just check` green.

## Rules
Owned: the kit crates, `frontend/kit`, `frontend/components` (only the new components), `frontend/test-lib.sh`,
`tools/bench/niri-sandbox.sh`, the mods' QML/tests/crates as far as the moves need — no behaviour change. A parallel agent
(W107) works on the red suites (calendar, sysmon, terminal, webdock): coordinate by staying out of those suites' checks.
`nix develop`; `git add` before nix; `CARGO_TARGET_DIR=$HOME/.cache/kurashi-agents-target/W106`; branch `feat/w106-kit`;
conventional commits, **no AI attribution / Co-Authored-By lines**; sandboxes only; `df -h ~` before suites (stop
under 25 G). Report (terse): each move, the clone counts before/after, suites and check numbers, branch and last commit.
