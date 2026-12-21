# W116 — the mobile shell: the build

**Model:** opus · **Branch:** `exp/mobile` (experimental; the lead merges it later) · **Row:** I695 · **Plan:** W115
**Goal.** Build `docs/ux/mobile.md` as `docs/ux/mobile-build.md` lays it out: stages 1 to 5, in order, each usable, tested,
shot and committed before the next begins. Where the plan proves wrong against the code or on screen, decide, build the
better thing and correct the plan in the same commit.
**The open questions** take the plan's defaults (niri first; panels on the lower screen; the digits-first pad; the Deck dims
after 30 s; favourites shared with `dock.pinned`).
**Owned paths.** `frontends/mobile/**`, `i18n/*/mobile.toml`, `docs/media/mobile/`, `docs/ux/mobile*.md` and the README row there,
the mobile rows of `docs/CONTRACT-CHANGE.md` (from 898), `docs/BENCH.md` (its own section), and the files of the plan's
section 3 with the changes it names and defaults that keep today's behaviour. Nothing else in `frontend/`, `settings/`,
`mods/` or `crates/`: a need there goes to the report.
**No Rust build.** `KURASHI_BIN_DIR=/home/maike/Projects/kurashi-shell/target/debug`. The machine is busy and the disk nearly
full: one or two sandboxes at a time, removed after use; under 12 GB free, stop starting them and say so.
**For the user.** "Please store some screenshots of the Mobile Version / UI": `docs/media/mobile/`, named by what they show,
taken on nested niri (the pair on the sway sandbox), sandbox data only, with an `index.md` that shows them. Look at every shot
yourself and fix what is not good enough before it goes in: the bar is a shell someone would choose, not a demo.
**Acceptance.** The brief's definition of done but the hardware line; `frontends/mobile/test-*.sh` green alone;
`frontend/test-launch.sh`, `tools/check-qml.sh` and `tools/clones.py --check` green.
**Report.** Stages done, what differs from the plan and why, budgets measured, the shots' paths, what only the device can show.
