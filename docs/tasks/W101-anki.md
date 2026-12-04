# W101-anki — an Anki mod, planned and built from start to finish

**Model:** opus · **Owner of the result:** you (plan, build, test, polish; the lead reviews) · **Brief:** you write it,
`docs/ux/anki.md` · **Decision:** you draft it in the brief ("Proposed decision"); the lead files it as a K-entry ·
**Inbox:** no lines for this area · **Base:** branch `feat/s37` (0.6.0).

## Goal (the user's words, session 37)
"A proper Anki integration mod with correct card formatting and so on. It should be able to be used in the sidebar but
also from the bar itself or as its own module window to open … show everywhere basically. It should integrate into
components where it makes sense. … vocab overviews, streaks, adding/editing vocab and MAINLY going through vocabs and
learning them, and what else you can think of would be practical for it. I think Anki needs to be open to do it and
actually sync the status afterwards, so maybe add an option to 1. ship with Anki (flake options) and 2. activate Anki as
a system service or start it up in the background or on a screen so it can properly sync and work like intended."

So the heart is **reviewing**: due cards, shown right (front, then the answer), graded Again / Hard / Good / Easy with
the intervals Anki would give, by keyboard (Space shows the answer, 1–4 grade, U undo if you can), from the bar, the
sidebar, a card or a window of its own — and the result is in the user's real Anki collection and syncs to AnkiWeb.

## Plan first (write it before code)
`docs/ux/anki.md`, following `docs/ux/README.md` and the UX bar in CLAUDE.md: how others do it (Anki desktop, AnkiDroid,
AnkiMobile, AnkiWeb, Migaku/Yomitan's add flow, Raycast/Alfred Anki extensions, Noctalia/end-4/Caelestia/DMS widgets if
any), the data route (research and decide; cite URLs):
- **AnkiConnect** (add-on 2055492159, HTTP JSON on `127.0.0.1:8765`; nixpkgs has `ankiAddons.anki-connect` and
  `anki.withAddons`): which actions give due cards, card HTML (question/answer with the note type's CSS), answering
  (`answerCards`), intervals for each ease, adding/updating notes, deck and note-type lists, review counts by day
  (streaks), media, `sync`. Its version and permission prompt; what happens when Anki is closed (the mod says so and
  offers to start it).
- **Running Anki**: Anki must run for AnkiConnect. Options to weigh: the mod's own host program (K155, MODS.md "Host
  programs": `[[host]]`, started while subscribed or enabled), a Home-Manager option for a systemd user service, Anki
  with `QT_QPA_PLATFORM=offscreen` or on a hidden/scratch workspace, and when to sync (after a review session, on a
  timer, on lock/idle). Pick a default that just works and is honest about what runs.
- **Nix**: options in `nix/hm-module.nix` (and the NixOS module if it fits): ship Anki with AnkiConnect (e.g.
  `programs.kurashi.anki.enable`, `package`, `service.enable`), and a `nix/tests` eval case if that is how the others are
  tested (`just nix-eval-test`).
- **Card formatting**: Anki cards are HTML + CSS (cloze, type-in, images, `[sound:…]`, `{{furigana:…}}` / `<ruby>` —
  the user reads Japanese, so ruby must look right; Qt's RichText has no `<ruby>`: draw it yourself or render a
  faithful subset). Sanitise (no scripts, no remote loads), map the note type's colours to the shell's tokens or keep
  them where they carry meaning, night mode, images from Anki's media, audio playable.
- **Every surface** (the health mod is the reference for a mod that is everywhere): bar glance (due count, streak; click
  starts or opens), peek, panel (Stage card and sidebar section; review, decks overview, browse/edit vocab, add), desk
  card, Island face (a review in progress, a gentle "N due" if opted in), quick tile if it earns it, launcher provider
  (`> anki <word>` finds notes, adds one), the clock's day marks for the streak, a window of its own if the shell offers
  one for panels (MODS.md "A panel's place", K102) — and where else it integrates naturally (e.g. a word from the
  clipboard or the launcher straight into "Add", the morning brief of the health mod is not yours to change: propose
  it instead).
- States: Anki not installed, not running, AnkiConnect missing or refusing, empty collection, nothing due, reviewing,
  syncing, sync failed, offline. Keyboard and a11y for all of it. Motion gated. Ma (idle = silent: no polling while
  nothing watches; a review session polls nothing it does not need).
- Definition of done, and the states you could not test.

## Build (after the brief)
The health mod is the model for everything below: read `crates/kurashi-mod-health` (`lib.rs`, `shared.rs`, `doc.rs`,
`actions.rs`, `jobs.rs`, `tests/`), `mods/health/` (manifest, `qml/`, `test-health.sh`) and reuse, never copy (K153):
`kurashi-mod-kit` has `texts`, `notify`, `http` (ureq behind a trait), `secret`, `rng`; `kurashi-mod-api` has
`Registration::action/service` for tests and `Settings::flag/int/text`.
1. Crate `crates/kurashi-mod-anki` (native mod: documents, actions with typed args, jobs, launcher), unit tests and
   behaviour tests against a fake AnkiConnect (`kurashi_mod_kit::http::Http`), fixtures for the documents
   (`fixtures/ipc/server/snap_mod_anki*.json`) written first and frozen before the views.
2. `mods/anki/` (manifest with `provides`/`uses`/settings/actions/menus, `preview = true` until it was used with a real
   collection, QML views), `i18n/{en,ja}/mod-anki*.toml` (real Japanese).
3. Link it: `crates/kurashid/Cargo.toml` (the dependency) and `crates/kurashid/src/native.rs` (one entry beside the
   others) — these two lines only in kurashid.
4. Nix options as decided; `config.toml.example` regenerated if the schema changes (`UPDATE_GOLDEN=1`).
5. `mods/anki/test-anki.sh` (sway sandbox like `mods/health/test-health.sh`, condition waits, motion off) against a
   fake AnkiConnect (a tiny local HTTP server in the test) — review a card start to end by keyboard, add a note, the
   "Anki not running" state, no QML warnings.
6. Review on nested niri (`tools/bench/niri-sandbox.sh`, see W100's card "How to see it"): every surface, light and
   dark, two looks, Japanese; shots in `mods/anki/shots/` (gitignored).

**Focus (the user, session 37):** a view opened by a key bind or an action must take the keyboard at once (typing went to
the window behind). The lead adds the host side now (K171): a view's root may declare
`property Item focusTarget` — the Stage card and the sidebar give it active focus when the view opens. Set it to the
field or the review area that should take the keys.

## Owned paths (edit only these)
`crates/kurashi-mod-anki/**`, `mods/anki/**`, `i18n/{en,ja}/mod-anki*.toml`, `docs/ux/anki.md`,
`fixtures/ipc/server/snap_mod_anki*.json`, `nix/hm-module.nix` and `nix/nixos-module.nix` (the Anki options only),
`nix/tests/**` (an Anki case), the two kurashid lines above, `Cargo.lock`. Anything else (a core document, a frontend
component, the Settings app, another mod): a row in `docs/CONTRACT-CHANGE.md`, code against a stand-in, report it. A
parallel agent (W102) reworks the Settings app and its menu: do not touch `settings/**` or `crates/kurashi-config/**`.

## Rules
`nix develop` for every command; `git add` new files before any nix command; `CARGO_TARGET_DIR=$HOME/.cache/kurashi-agents-target/W101`;
`cargo check -p` / `cargo nextest run -p` while writing, `just suites` for your suite, `just check` once at the end
(clippy -D warnings, the clone ratchet must not rise: `tools/clones.py --check`). QML first against your fixtures
(prototype, screenshot, then wire). Conventional commits on your worktree branch, **no AI attribution or
Co-Authored-By lines**. Never start anything on the user's display; sandboxes only; kill only your sandbox's PIDs. Do
not edit a tree whose suites are running. Check free disk before suites (`df -h ~`; stop and report under 15 G).

## Report (terse)
What was built per surface; the brief's definition of done item by item (met / not met / untested and why); the
decision you propose; contract changes requested; backlog rows you propose (bugs, ideas, follow-ups); the test and
check results with numbers; where the shots are.
