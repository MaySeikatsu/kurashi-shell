# Handover

Updated at the **end of every session** (K14). Newest entry on top; keep the last 5 entries.

## Pickup prompt (paste into a fresh Claude Code session started in `~/Projects/kurashi-shell`)
> Read `CLAUDE.md`, then the latest entry of `docs/HANDOVER.md`, `docs/INBOX.md` and `docs/BACKLOG.md`, and continue
> with the handover's "Next steps" in order. You have no memory of earlier sessions — everything you
> need is in this repo. Use subagents as described there (parallel, isolated git worktrees, disjoint
> ownership, task cards in `docs/tasks/`; push `main` before spawning them) and keep the lead role
> yourself (review, measure, merge, decide). Ask me the open design decisions the handover lists
> before building them, and ask whenever you are unsure (batched, in the selection view). Follow the feature-branch workflow, keep `docs/PROGRESS.md` current, file
> every new bug or idea in `docs/BACKLOG.md`, and write a new handover entry before ending the session.
>
> Machines: both have a quiet baseline in `docs/BENCH.md` (A = desktop with a GTX 1060; B = hybrid
> laptop, measure on its iGPU with `KURASHI_RENDER_NODE=/dev/dri/renderD129`). Benchmarks only on a
> quiet machine; K3 = Quickshell stays fixed; never modify `archive/bakeoff-probes/`.

---

## 2026-12-22 — session 39 (machine A): fixes, memory and idle, the design rules — 0.9.0
**State.** `feat/s39` → `main` as 0.9.0; the merge commit carries the gate line. `exp/mobile` (worktree
`~/.cache/kurashi-wt/mobile`) holds the mobile shell and is **not** merged: the user wants it apart for now.
**Done.** CHANGELOG 0.9.0 and K184–K188. In short: our own soft shadow (half of the frontend's growth in use), one cell per
document in the Store, windows at rest draw nothing, a surface arrives in its rest look, the focus stays in view, the daemon's
B41/B66/B67/B88/B130, B167 (the crash on workspace switches), and the red suites (W113).
**Next steps (in order).**
1. The user's live check of 0.9.0: spawning sidebars under `splat` (I694), the flyout's shadow, the terminal's drop-down leaving.
2. The mobile shell on the real device: touch, gamepad, battery; the plan's five questions (`docs/ux/mobile.md` on `exp/mobile`).
3. `test-controls` in full, and `test-launcher`'s cold open, on a quiet machine (B159, B113).
4. B156's other half (the Stage around its views, or memory jemalloc keeps), B153, B168–B170.
5. The parked structure session: W92 rows 4–6, W95, W96.
**Open decisions for the user.** B153 (budgets, or unmapping the Stage and launcher), B119 (render loop), I693 (a card beside a
pinned top sheet?), I640, I568, I611; I696 (which other toolkits); old local branches.
**Risks.** The disk: another project's builds fill `/`; check free space before `just gate`.

---

## 2026-12-04 — session 38, part 4 (machine A): seamless joins, 0.6.0–0.8.0 merged to `main`
**State.** `main` = 5c262883 (PRs #65, #66, #67 merged by the user; tags `v0.6.0` c69aebc9, `v0.7.0` afd3bb02, `v0.8.0`
5c262883). `gate: passed on 09d58501 at 2026-12-02T14:22Z: check, suites (merge set; 1 known failing as on main: B92),
hm-eval, nix build`; the head dbd10ff9 (QML and docs only) ran the 12 suites it touches, all 0 — no full gate on it.
Clones rs 745 / qml 1086 / sh 1536. No sandboxes or worktrees left; 131G free on `/`. Old local branches (`feat/s37*`,
`feat/s38`, older `feat/*`, `perf/*`, `proto/*`) are still there — ask the user before deleting.
**Done.**
- The joins as smooth as the frame's own curves: a centred part of the top/bottom edge turns into the frame's band with
  fillets; each opening carries its fillets (`SidebarGeom.set(…, {cFrom, cTo, rFrom, rTo})`); the frame (FramePieces)
  and the bar draw a joined fillet's tail on its own circle (`framegeom.js` `tail()`), clipped to the rule's side
  (`components/bar/TailArc.qml`), and their rule stops where the fillet starts. Checked at 16× on nested niri with the
  user's profile (bar bottom, top edge frame only, outline on, frame 10, join radius 23).
- A sliding sidebar's blur follows its slide (`blurSX0/1` in Sidebar.qml).
- The git identity: sops-nix had failed at boot on a full disk, so git had none; the identity comes only from the user's
  sops include (`~/.config/sops-nix/secrets/rendered/git-personal.inc`). Never set one in a commit — on "unable to
  auto-detect email", check `systemctl --user status sops-nix` and tell the user.
**Next steps (in order).**
1. The user's live check of 0.8.0 (K183, the joins, the hover reach); findings into INBOX/BACKLOG.
2. **I694, the user's choice first**: under a motion form (the user's profile: `splat`) a surface is drawn solid and
   unblurred until it lands, then blends over 220 ms; the rule is cut on landing. Options: blur a backdrop inside the
   shell during the form (matches over the desktop, not over windows), or fade the rule cut with the form's progress.
3. I692 (a pinned top sheet beside a pinned side column), I693 (cards over a pinned top sheet), B166 (ZoneRow `owner`
   of null), B165 (handwriting suite flake).
4. Part 2's backlog: I683, I685–I688, the rest of I680, B145, I634, I689, B164, I690, I691.
5. Then the parked structure session (B156, W92 rows 4–6, W95, W96) unless the user asks for features.
**Open decisions for the user.** I694 (above); I640, I568, I611 (unchanged).
**Risks.** The disk: another project's builds (`~/Projects/gamedev/siedler4-decomp/remake`) fill `/` fast; check free
space before `just gate` or `just suites`.

---

## 2026-12-02 — session 38, part 3 (machine A): the top and bottom sidebars are the side sidebar turned (K183)
**State.** `feat/s38` (0.8.0, PR #67 stacked on `feat/s37c`): `gate: passed on 73e649ea at 2026-12-02T12:40Z: check, no
suites, hm-eval, nix build` plus the suites this change touches, all 0 (sidebar-sheet, sidebars, sidebar-panel, frame,
bars, dock, card-edges, bar-hover, colour-blend, motion, stage, webdock test-sidebar). **The merge set was not run on this
head**: twice the disk ran full mid-run (another project's release builds, `~/Projects/gamedev/siedler4-decomp/remake`,
97 GB and growing, ate it with ours; the user's niri session logged ENOSPC) — run `just gate` before the merge, with free
space checked first. Clones rs 745 / qml 1086 / sh 1536. 18G free on `/` at the end (target 54G).
**Done.**
- K183: `Sidebar.qml` serves top and bottom (`SidebarSheet.qml` gone): every visibility, the pin, kept space (its own
  window holds the zone, after the side holders; remapped if one turns up later), draw modes, joins across the whole edge,
  slide and motion forms, the grip (% per output). Layout `sidebars.top|bottom` (+ `joins.outer`, `height`, `length`,
  `zone`), fixture and PROTOCOL updated; schema `sidebar.<edge>.mode|pinned|reserve|draw`, `visibility` the shared enum.
- Hover-opened cards away from their module wait 1.5 s for the pointer (`Peeks.hoverReachMs`, docs/ux/bar-hover.md).
- Fixed: ColorFade crashed the shell on a window hidden mid-fade (main too: unpin + style change); the frame's corner fill
  under a joined column (FramePieces `shownFillets`).
- `window_rect`/`close_window` moved into test-lib (test-frame, test-bars, test-sidebar-sheet).
**Next steps.** 1. `just gate` (merge set) on `feat/s38` once the disk has room; update PR #67's gate line. 2. The user's
live check of K183 and the hover reach. 3. I692 (pinned sheet beside a pinned side column), I693 (cards over a pinned top
sheet), then part 2's list.

## 2026-11-30 — session 38, part 2 (machine A): the user's live findings on 0.7.0 — time family redone, per-mod widgets, automations everywhere
**State.** `main` = 0.5.0; PR #65 (`feat/s37`, 0.6.0) and PR #66 (`feat/s37c`, 0.7.0) open. **`feat/s38`** (0.8.0) is
stacked on `feat/s37c`: `gate: passed on 51ce073f at 2026-11-30T18:14Z: check, suites (merge set, the 17:51Z run: 1 known failing as on main; test-handwriting flaked, passed alone on rerun — B165), hm-eval, nix build`. Clones rs 745 / qml 1086 / sh 1538. 141G free on `/`. The user switches with
`sudo nixos-rebuild switch --flake ~/.config/nixos --override-input kurashi-shell github:MaySeikatsu/kurashi-shell/feat/s38`.
**Done on `feat/s38`.**
- W110 (time family): weather card and clock card redesigned; day marks with a legend (calendar's on, the rest opt-in via
  `mods.<id>.daymarks`); widgets recolour; `calendar.open`; a Pomodoro break counts as health's break (I654).
- K179: each mod widget is its own bar entry, placed once (record `$XDG_STATE_HOME/kurashi/mod-widgets.json`); the `mods`
  catch-all is retired and converted in place. Suites that rewrite config per step must drop that record (sysmon did).
- K180 `runtime.automatic`: rules made by settings (Lightweight, night light, idle) shown in Automations with their source
  setting. Lightweight `auto = "low"` + `low_at` (hold until plugged in). Automations bar glance; Settings' Rules row opens
  the panel's editor (records `editor` option).
- K181: each bundled mod's version moves with its changes (`tools/mod-versions.py --check` in `just check`).
- Kit `ModWidget` base (I680, partly: automations, screen time, tasks); screen time's thick bars; Settings' scroll edge
  below the sticky header; the suite runner reaps its sandboxes per suite (B163, after a disk-full).
- W111 merged: the system monitor redone (rings on the bar, apps by scope with End / Force quit, sustained-trouble face,
  desk card, tile, frame edge, `> top`, `> kill`); `Ring` and `Fact` moved into the kit. Its worktree, branch and build dir
  are gone. Version 0.8.0; Anki, Automations, Health, Screen time and System monitor 0.2.0.
- K182 (the user: "top/bottom sidebar … I was unable to call them"): the top and bottom sidebars open the ways the side
  ones do — `keys.sidebar_top`/`_bottom`, bar buttons `sidebar_top`/`_bottom` (optional modules), `layout.toggle
  sidebar:top|bottom`, `sidebar.<edge>.visibility = "hover"` over the part of the edge they span. Pinning stays out.
  Suite `frontend/test-sidebar-sheet.sh` (merge set); `pixel` and the suite pointer moved into test-lib (sh 1538).
**Running / half-done.** Nothing. Only the main checkout remains.
**Next steps (in order).**
1. The user's test of the `feat/s38` switch; findings into INBOX/BACKLOG.
2. PRs: `feat/s38` (0.8.0) has its own PR stacked on `feat/s37c`; after #65 and #66 merge, retarget it to `main`; tag after each merge.
3. Backlog from this session: I683, I685–I688 (I687: panels whose first-row key target is read before their Repeater
   is filled), the rest of I680, B145 (terminal, the dock), I634; new: I689 (Stage card scroll to focus), B164 (lock
   marker in reused sandboxes), B165 (handwriting suite flake), I690 (sysmon later), I691 (CONTRACT-CHANGE 892/893).
4. Then the parked structure session (B156, W92 rows 4–6, W95, W96) unless the user asks for features.
**Open decisions for the user.** I640, I568, I611 (unchanged).

---


## 2026-11-29 — session 38 (machine A): session 37's agents finished and merged — gate fixes, kit, red suites, light core, voice
**State.** `main` = 0.5.0. **PR #65** (`feat/s37`, 0.6.0) still open. **`feat/s37c`** (0.7.0) carries everything since,
PR **#66** against `feat/s37` (retarget to `main` once #65 merges): gate passed on `8928d015` (check, suites — merge set, 1 known failing as on main —, hm-eval, nix build). `just check` 1808 tests, the clone
ratchet at its baseline (rs 745 / qml 1110 / sh 1566). The agents' worktrees, branches and build dirs are gone; only the
main checkout is left; 89G free. The user's live shell: their `kurashi.nix` got `firstPartyMods.enable = true;` (every
bundled mod loaded and on, whisper on CPU); they switch with the `--override-input … feat/s37c` rebuild themselves.
Tea wait (a sandbox mod from an earlier test, in their `~/.local/share/kurashi/mods`) is switched off on their machine,
its folder kept.
**Merged into `feat/s37c`** (all five agents were cut off by the usage limit; the lead finished and checked each).
- Gate fixes from `feat/s37b-gate` (Settings window shown, context menus, motion, launcher).
- W106 kit consolidation; the lead added kit `Note` and `PanelColumn` and voice's `ModeRow` to keep the clone ratchet.
- W107 red suites (B145): calendar and sysmon fixed and in the merge set. **Terminal and the web dock's `test-dock` went
  back out**: terminal fails at a different check each run, the dock's growth check reads 8–56 MiB per 20 cycles (B156).
- W108 light core (K177, schema 9): the Lightweight mode and its first moves; I673–I675 hold the rest.
- W109 voice mod (K178): whisper.cpp + piper, dictate / command / ask / record, HM `programs.kurashi.voice`
  (`acceleration` cpu/vulkan/cuda/rocm, keybinds Mod+Alt+Space/C/A/R), eval test `nix/tests/voice-eval.nix`. Fixed on
  the way: native mods now start after every core action is registered (a mod enabled from config whose `uses` named
  `launcher.open` was refused at start); Settings' sticky header showed a raw section key until the strings loaded.
**Next steps (in order).**
1. The user's test of the live switch (voice, Anki, the light core): their findings into `docs/INBOX.md` / BACKLOG.
2. After #65 merges: retarget #66 to `main`; after the user merges it, tag `v0.7.0` on `main` and push the tag.
3. Small links: Anki's due count in health's morning brief (I634), a Pomodoro break counting as health's break (I654);
   voice's follow-ups I676–I679, the `ModWidget` base (I680).
4. B145's two suites (terminal: wait on conditions; the dock's growth judged as a trend or fixed with B156).
5. Then the parked structure session (B156, W92 rows 4–6, W95, W96) unless the user asks for features.
**Open decisions for the user.** I640 (which built-in features become mods); the backlog triage (I568); I611 (the
program question). I655 (the voice mod) is answered: built as W109.

---
