# Kurashi-shell (暮らし) — instructions for Claude Code

You are the owner and long-term maintainer of this codebase, and its design is up to you.

Wayland desktop shell for **niri** (first), designed for Hyprland / MangoWM / Sway adapters.
Rust daemon `kurashid` owns all state; the frontend is a thin view. Nix-first.
Read `docs/VISION.md` once, then the doc for the area you touch (map below).

## Hard rules

1. **Daemon owns state.** Config, profiles, theming, services, actions, mods, relevance
   (Island) live in Rust. Frontends subscribe, render, send intents. No business logic,
   polling or Processes in the frontend.
2. **Shōjiki (honesty).** Never show a value that is not in effect. Every config value travels as
   `{value, source, forced_by?, reason?}`; UI shows provenance and why a control is inert.
3. **One schema.** Config types in Rust + `#[kurashi(...)]` attributes generate defaults,
   validation, settings pages, `config.example.toml`, docs. Never hand-maintain a parallel list.
4. **No renderer branches on theme/profile names.** Identity lives in decor packs (slots +
   recipe) and tokens. Renderers bind to component tokens only.
5. **Ma (idle = silent).** Hidden UI renders 0 frames and polls nothing; services are refcounted
   (start on first subscriber, stop on last). Every animation/timer has a visibility gate.
6. **Contracts are code.** Protocol types live in `crates/kurashi-ipc` with golden fixtures in
   `fixtures/ipc/`. Changing a shape = update fixture + `docs/PROTOCOL.md` + DECISIONS entry.
   Subagents never change contracts: they add an entry to `docs/CONTRACT-CHANGE.md`.
7. **Nix-first.** Every tool comes from `nix develop`; every artifact builds with `nix build`;
   NixOS + Home-Manager modules stay working. Flakes only see git-tracked files — `git add` new
   files before `nix build`.
8. **i18n from day one.** User-facing strings via keys in `i18n/{en,ja}/<domain>.toml` (one file per domain so parallel work never conflicts). Code identifiers
   English; Japanese lives in copy, docs and profile names.
9. **Budgets (docs/BENCH.md) are acceptance criteria**, not aspirations.
10. **One pattern, one place (K153).** Before writing a helper, a component or a harness step, look for the one that
    exists and extend it; a block a second file needs moves to the shared place first (`frontend/components`,
    `frontend/test-lib.sh`, `tools/testkit/`, a workspace crate). `tools/clones.py --lang <rs|qml|sh>` lists what is
    copied today; `just check` runs its ratchet against `tools/clones-baseline.json` — the count may fall, never rise
    (`just clones --update` after it fell).
11. **Leave the workspace clean (K153).** `just sweep` at session start and end. An agent's worktree, branch and build dir
    (`~/.cache/kurashi-agents-target/<card>`) go after its merge; a run's sandboxes and scratch files go with the run. The
    handover's State names what is left, where, and the disk's free space.
12. **Everything is an action; every mod is a guest (K154).** Each user-facing feature, core or mod, has a declared action
    with typed arguments, so `kurashi act`, the launcher's `>` mode and a key bind all reach it. A mod states what it
    `provides`, what it `uses` and the `points` it opens (docs/MODS.md "Integration contract"); the core never names a
    mod, and a mod reaches nothing it did not declare. `kurashi mod check` holds a mod to it.

## Workflow

- `main` is always green. Work on `feat/<milestone>-<topic>` (e.g. `feat/m1-protocol`).
- Merge with `git merge --no-ff` only after `just gate` passed on the branch's head (check, the suites' merge set,
  hm-eval, `nix build`; the bench gate too where budgets are touched). The line it prints goes into the PR or the merge
  message. Update `docs/PROGRESS.md` in the same branch.
- **The loop (K153; measured in docs/BENCH.md "Build loop").** QML needs no build. Rust while writing: `cargo check -p
<crate>` (0.5–2.5 s) and `cargo nextest run -p <crate>`; build only the binary the step needs. UI ready to look at:
  `just suites --changed`, then niri. Checks and full builds run once, when the work is finished (`just gate`), not
  between steps. Never edit a tree whose suites are running (QML hot-reloads): use another worktree.
- **QML first.** A feature or a bug hunt starts in QML against `just mock`: UX brief → prototype on a fixture (a new
  document's fixture is written first, `fixtures/ipc/server/`) → niri screenshots → the shape is frozen → the backend is
  built against that fixture → the mock gives way to the real daemon.
- **Versioning (K151):** every PR to `main` bumps `[workspace.package] version` in `Cargo.toml` (SemVer 0.x: features →
  MINOR, fixes only → PATCH) and moves `CHANGELOG.md`'s Unreleased into that version (Breaking called out). After the user
  merges, tag `vX.Y.Z` on `main` and push the tag. **Mods are versioned on their own (K181, user rule session 38):** the
  same PR bumps `version` in `mods/<id>/mod.toml` of every bundled mod whose shipped files changed (its `mods/<id>/`, its
  `crates/kurashi-mod-<id>/`, its `i18n/*/mod-<id>*.toml`; tests and shots do not count) — features → MINOR, fixes →
  PATCH. `just check` holds it (`tools/mod-versions.py --check`; `--bump minor|patch <id…>` does it). An agent's card
  names the mods it touches; the lead bumps them at the merge.
- Commit messages: conventional (`feat:`, `fix:`, `perf:`, `docs:`, `refactor:`, `test:`).
  **No AI attribution / Co-Authored-By lines.**
- New architectural choices → `docs/DECISIONS.md` (K-ids, cite the lesson/evidence + URLs).
- **UX bar (user rule):** a user-facing feature is not done when it merely works. Before or with its cards, write
  a UX brief `docs/ux/<feature>.md` (how other shells do it — GNOME, KDE, COSMIC, macOS, Windows, Quickshell
  shells like Caelestia/end-4/DankMaterialShell/Noctalia, HyprPanel —, states incl. empty/loading/error/offline,
  keyboard + a11y, motion, multi-output, fit with Island/Stage/quick settings/Settings, budget, definition of
  done). Cards cite it; the lead reviews screenshots against it; PROGRESS tracks _functional_ and _UX_ separately.
- Bugs, ideas and improvements that are not scheduled now → a row in `docs/BACKLOG.md` (date, source,
  status) — never only in a chat, an agent report or a handover. Agents report them; the lead adds the rows.
- **Inbox (user rule, session 34).** `docs/INBOX.md` is where the user writes bugs and ideas, by area. Before work on an
  area starts — a card is written, an agent is briefed, the lead picks up a step — read that area's section. What fits
  the work at hand (the same files, small) is done with it and ticked with where it landed; what does not fit stays, and
  the report says why. A card names the inbox lines it takes. A line that needs design or a card of its own gets a
  BACKLOG row and keeps its pointer in the inbox. At session start: file _Unsorted_ under its areas, remove done lines.
- **Session start:** `git fetch` (parallel sessions merge through PRs: take new K-, B-, I- and W-ids from `origin/main`),
  `just sweep`, read `docs/HANDOVER.md` (latest entry) and `docs/INBOX.md`, and continue the handover's "Next steps".
- **Session end (K14):** add a new top entry to `docs/HANDOVER.md` — state, what was merged,
  next steps (concrete, ordered), open decisions/risks, anything half-done and where it lives —
  and commit it. The pickup prompt at the top of that file must keep working.

## Commands (inside `nix develop`)

```sh
just              # list recipes
just check        # fmt-check + clippy -D warnings + nextest + doctests + launch-script tests + icon subset + clone ratchet
just gate         # the merge gate: check, suites (merge set), hm-eval, nix build → tools/bench/results/gate.txt
just sweep        # build artifacts older than 7 days out of target/
just timings      # what the Rust loop costs on this machine
just dev          # run kurashid + frontend against the real session
just mock         # run kurashi-mock (fake daemon for frontend work)
just sandbox      # headless sway sandbox (invisible) for frontend smoke tests
just bench <cmd>  # idle frames, PSS, CPU, wakeups → tools/bench/results/
nix build .#kurashi    # packaged daemon + frontend + icon font
```

## Docs map

| Doc                               | Covers                                                                                     |
| --------------------------------- | ------------------------------------------------------------------------------------------ |
| `docs/VISION.md`                  | philosophy (Ma, Kanso, Shōjiki, Kaizen, Omotenashi, Shun), goals, non-goals                |
| `docs/ARCHITECTURE.md`            | process model, crates, state ownership, surfaces, data flow                                |
| `docs/PROTOCOL.md`                | IPC v1: framing, handshake, revisions, transactions, intents                               |
| `docs/DESIGN-SYSTEM.md`           | tokens, theming pipeline, decor packs, motion, components, Island                          |
| `docs/MODS.md`                    | mod manifest, the integration contract (K154), tiers, lifecycle, settings integration      |
| `docs/MODDING.md`                 | the community's guide to making a mod: routes, the template, the rules that make it native |
| `docs/DECISIONS.md`               | K-decisions log                                                                            |
| `docs/ROADMAP.md` / `PROGRESS.md` | milestones / step tracker (`M{n}.{step}`)                                                  |
| `docs/BENCH.md` / `BAKEOFF.md`    | measured numbers / frontend framework comparison                                           |
| `docs/CONTRACT-CHANGE.md`         | requested contract changes from subagents                                                  |
| `docs/HANDOVER.md`                | session handovers + pickup prompt (read first, write last)                                 |
| `docs/BACKLOG.md`                 | unscheduled bugs, improvements, ideas (append; never lose one)                             |
| `docs/INBOX.md`                   | the user's bugs and ideas by area: read an area's section before working on it             |

## Subagent task cards

Every delegated task gets a card: goal · the area's inbox lines it takes (`docs/INBOX.md`) · owned paths (edit only
these) · frozen contracts to code against · one executable acceptance test · token thrift (read only listed files, terse report) ·
out-of-scope needs → `docs/CONTRACT-CHANGE.md`. Work happens in an isolated git worktree.

**At most two agents run at once**, and only for work that needs one: a card whose scope is clear and that is not a
handful of edits. The lead does the easy cards itself.

**Model choice.** Haiku 5.5 at max effort for quick research, concept brainstorming (several parallel
Haiku agents each draft a concept for the lead to compare), and implementation whose scope is clear: it is
cheaper and fast enough. Opus for complex or cross-cutting work where judgement decides quality. The Opus lead
reviews every draft and improves on it before it counts.

**Review and pushback.** Accept a subagent draft only when it meets the quality bar. If it does not, hand it back
with the specifics: what is below the bar, and what the extra mile still needs before the feature is complete
(UX brief definition of done, states, keyboard and a11y, other shells' approaches, fit with the rest of the shell).
Build each card in its own target dir (`CARGO_TARGET_DIR=$HOME/.cache/kurashi-agents-target/<card>`, B23) and
delete it after the merge; `docs/tasks/README.md` has the card rules.

## Testing without disturbing the user's session

Never start the shell on the user's display unless asked. Use `just sandbox` (headless sway,
own `XDG_RUNTIME_DIR` under `/tmp/kurashi-sb-*`, own `HOME`), screenshots via `grim`, and kill
only PIDs whose environ carries that runtime dir (never `pkill`). For screencopy tests use the gles2 renderer.

**niri is the lead platform (user rule, session 17).** Every visual check, review screenshot and acceptance of a
user-facing change runs on niri: `tools/bench/niri-sandbox.sh` nests niri inside that invisible sway sandbox, so
niri's blur, layer stacking and animations are what you see — sway lacks blur and stacks layers differently, and bugs
were missed there. The sway-based `frontend/test-*.sh` suites stay as regression tests; a fix is not done until it is
seen on niri. For blur, start it with a patterned wallpaper; for joins, read pixels (grim + `magick … txt:`).

**Suites run in parallel (user rule, session 17).** `just suites` (tools/test-suites.sh) builds once, runs the frontend
suites 4 at a time (each owns its sandbox) and re-runs a failure alone — only a failure alone counts. While iterating,
`just suites --changed` runs only the suites a change touches; before a merge, `just suites` (the merge set) and
`just check`. Never run suites one by one in a loop. Suites wait for conditions, not fixed sleeps, and keep motion off
unless motion is under test (card W55).

# Finishing work

Please avoid stopping while you still owe work the user asked for. Be persistent and do not stop unless needed.

While status notes are welcome, as is clarifying with the user on open decisions, carry on with work that does not depend on the user's answer without unnecessary stops.

If you notice yourself inviting the user to redirect you or offering to wait, instead proceed on the next part of the task. You may meet ordinary obstacles like errors, timeouts, locked files, empty results or failing tools. Diagnose them first, and when they are not real blockers, work through them with the access you have (wait and retry, fix the request, use another tool or source) rather than stopping unnecessarily.

If someone clearly decided something is a hard blocker, such as a file marked not to be touched, access that was intentionally withheld, or a safety guardrail, leave it alone, say plainly what you found, and look for another safe way to finish the task. Stopping before the task is complete is very rarely merited, as in when the task can't move forward without user input, or where the blocker is deliberate and should not be worked past. This does not override the need for confirmation on risky or destructive actions.
