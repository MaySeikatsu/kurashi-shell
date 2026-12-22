# W120 — The shell in five other toolkits (I696), in this order
The user (2026-12-22): "start working on a full frontend reimplementation of the shell (including its plugins) in GPUI, qs-rs …,
pleamar …, ICED, Slint then benchmark them against each other. … do them in the order I gave you."

| Step | Frontend | Branch | Folder |
|---|---|---|---|
| W120.1 | GPUI | `exp/frontend-gpui` | `frontends/gpui/` |
| W120.2 | qs-rs (Quickshell in Rust; github.com/snowarch/qs-rs): the source is reviewed before anything of it runs | `exp/frontend-qs-rs` | `frontends/qs-rs/` |
| W120.3 | pleamar (github.com/k4ditano/pleamar): reviewed first too; built by nix from a pinned commit, never by its `install.sh` | `exp/frontend-pleamar` | `frontends/pleamar/` |
| W120.4 | iced | `exp/frontend-iced` | `frontends/iced/` |
| W120.5 | Slint | `exp/frontend-slint` | `frontends/slint/` |
| W120.6 | The benchmark of all against Quickshell, `tools/bench`, on a quiet machine | — | `docs/BAKEOFF.md` part two |

**What every frontend keeps.**
- A folder that can become a repository of its own: its own cargo workspace and lock file, its own flake or package expression, a
  README; it reads nothing from `frontend/`. Shared with the shell: the protocol (`docs/PROTOCOL.md`), its fixtures, `kurashi-mock`,
  `i18n/`, the icon font and the mods' manifests.
- Rule 1: no logic in a frontend. The daemon's documents say everything; a gap is a CONTRACT-CHANGE row, not a workaround.
- `frontends/shared/kurashi-client` (made by W120.1, its own first commit so that the next branches start from it): the socket,
  handshake, subscriptions counted by use, one cell per document with patches applied (K188), intents and their replies, queries, theme
  tokens typed, i18n, the outputs' layout. No toolkit in it. It is tested against the fixtures and `kurashi-mock`.
- Rules 2 (honesty), 4 (no branch on a look's name), 5 (0 frames and no wakeup at rest) and 8 (i18n) hold as in the main frontend.
- `PARITY.md` in its folder: every surface, card, mod part and state of the main shell, with done / partly / missing / impossible and why.
  It is the truth of how far the frontend is; "full" means that no row says missing.

## W120.1 — GPUI (Opus)
Worktree `~/.cache/kurashi-wt/gpui`, build dir `~/.cache/kurashi-agents-target/gpui`.
BAKEOFF's probe (`archive/bakeoff-probes/gpui`, never modify it) lost on: frames without end (61/s at rest), 178 wakeups/s, a first popup
frame after 23 ms, no session lock, KDE blur only, no custom shader, hotplug by a second connection. Look first (upstream
sources and documentation, not memory) at what today's gpui offers for each, and at the forks and crates that add layer shell, session
lock and `ext-background-effect-v1`. Pin one revision. Solve or bound these before the surfaces are built on them: rest = 0 frames
is the gate; write in `frontends/gpui/NOTES.md` what was found, with links.
Stages, each ending in one build, shots on nested niri and a commit:
1. `kurashi-client`; the app frame: windows per output with hotplug, layer shell, blur, idle at 0 frames, tokens to styles, the icon font,
   text, the spring from the motion tokens; the kit (button, slider, switch, field, list, card, scroll).
2. Bar with all core modules and the island; popups and cards; quick settings; notifications and toasts; OSD.
3. Launcher; sidebars; dock; desk cards; menus; the frame and corners; looks and decor packs.
4. Lock and polkit (or why not); Settings from the schema document.
5. The mods: each bundled mod's widget, card, tile, face and desk card, native here, over the mod's own document and actions.
6. Optimise: memory, first frame, binary size; numbers with `tools/bench` against the main frontend, one at a time.
Order inside a stage: what a person sees most first. Work through the stages for as long as the session holds; report at the end
of each stage in two or three lines, and go on.
**Owned.** `frontends/gpui/`, `frontends/shared/`. Nothing else but a CONTRACT-CHANGE row.
**Acceptance.** `cargo nextest run` in both; a suite `frontends/gpui/test.sh` (mock, headless niri: every surface opens, closes, rests at 0
frames); `PARITY.md`; shots in `docs/media/gpui/` with `index.md`.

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
