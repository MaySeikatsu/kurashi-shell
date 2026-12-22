#!/usr/bin/env bash
# Settings app test and screenshots (cards M5-settings, S-settings-polish, W9-config-profiles, W10-settings, W13-settings-ux).
# Runs ONLY in a headless sway sandbox with an isolated kurashid (own XDG dirs); never touches the real session or ~/.config.
#   settings/test.sh                        → exit 0 and settings/shots/*.png (English, then Japanese copy)
#   KURASHI_BIN_DIR=<dir> settings/test.sh  → take kurashid + kurashi from <dir>; no cargo build
#   SETTINGS_HOST=sheet settings/test.sh    → the same suite with Settings as a sheet (K63): the sandbox's config sets
#                                             `settings.window = "sheet"`, so the app picks its host the real way; its
#                                             shots go to the sandbox (the sheet's own shots: settings/test-sheet.sh).
#                                             Both hosts also check a live re-host (step 0c).
# Needs: nix develop (qs, grim, sway, python3); kurashid + kurashi from KURASHI_BIN_DIR, or built with
# `cargo build -p kurashid -p kurashi`. KURASHI_RENDER_NODE picks the GPU (tools/bench/sandbox.sh).
#
# W36-core (I54, I40): a free string list (the terminal command) empty, with three entries, moved by Alt+Down/Up, added to
# and removed from by keyboard; the wallpaper's folders as a path list with an entry that is not a path refused; page links
# by `settings.open {page}` on the running window and by KURASHI_SETTINGS_PAGE at start.
# W44 (K71, K72; docs/ux/layout.md): Settings › Layout's screen: a strip toggles an edge's bar (Space), the radio group picks
# the section (arrows), "Move bar to …" moves the bar with its zones, a module no edge shows is offered back to a zone (Add
# to …), a problem entry (an id the file names that no module answers to) is removed by Delete, an inert keep-space row names
# the document's reason, the preset's line, the sidebar width's drag hint and Reset; I241: no "*" in the output picker and
# settings.open {page: "bar"} opens layout. Shots: settings/shots/layout/ (sekai and washi, light and dark; the moved, unplaced,
# problem, inert, preset, sidebar and empty-bar states; ja-layout-top). A strip toggles an edge's bar; a zone takes a module
# from its Add… list, moves it with Alt+Up and removes it with Delete.
# Coverage (UX brief docs/ux/settings.md, States and Definition of done). Shots: default, user, profile (after a profile
# load), Nix-forced and its chip's stack (managed.toml), inert (requires, overridden, mods off, restart pending, choice
# unavailable), invalid input (the refusal under the row), preview (palette, scheme, radius, font), undo after a CLI change,
# empty search, search landing on a row (flashed), mod states (available, loaded-off, on, refused, invalid, removed while
# on), the Changed view and its reset plan, profiles with their differ count, the profile overlay (B13: your change
# replaced, the changes kept, Nix holds back), a profile line whose value stays (I64: "Now from this profile"), a user value
# that a forced layer holds back (I64: "Not in effect"), export and import with their review and refusal (keyboard), the
# Japanese copy of the main pages, and the records list of the test mod `records` (K38, W17, I81): empty, two entries, the
# add form, a refusal at its field (an empty id, sent by keyboard), the add form filled in by keyboard (an address with `:`
# and `/`) and saved, a reorder by Alt+Down and Alt+Up and one with the row's buttons, Down and Up between the entries, Enter
# to edit and Escape back to the entry, Delete, a removal with the row's buttons, the edit form opened and closed by keyboard,
# a list pinned by Nix (read-only), and its Japanese page. W24 (K48 (5), K49): the pages' sections as cards in order
# (power, desktop, a search), and the theme export status under its row: foot's file, its missing include line, Copy by
# keyboard (the clipboard holds the line, or the row says it could not copy without wl-copy).
# W35-keys (K64): the Keys page — under sway it says writing is niri's so far; under niri (the daemon started again with
# KURASHI_COMPOSITOR=niri) the binds file written and checked by `niri validate`, a combo recorded by keyboard (Return,
# Esc cancels, a key that types text needs a modifier, Backspace removes; the compositor's shortcuts inhibited while it
# records), a taken combo that asks (Esc keeps both, Replace is one change), a conflict made by the CLI named on its row,
# the include line copied and then seen once added, a later bind of the user's named, Home-Manager's link left alone
# (shots in settings/shots/keys/), and the Japanese page.
# W29 (K53): the Appearance page's Style, Look and Palette blocks, their categories (each opened once, shots in
# settings/shots/appearance/), the "differs from the style" line and its Reset (undo, redo), style cards that reset the
# user's appearance values and keep the rest, a look over the style (the palette stays), dark kept by a style, None.
# Keyboard only (K1-K15): the sidebar and every page, a switch, a dropdown (type-ahead, Return, Up), the scheme, radius and
# font previews, search typed and landed on, the pick list's move buttons (focus follows the moved row) and Alt+Down/Alt+Up,
# the Changed view's reset plan with Cancel and confirm, a mod switch that keeps its focus, invalid input refused.
# K4 puts a preview back through the IPC hook `putBack`; P3 presses Escape on the import review. Not shown: a mod's "running"
# line (no native mod with a service is built in), greyed dropdown offers (no offer is unavailable in this sandbox), the
# loading line of a profile read (too quick for a shot).
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$PWD
# W77 (K146): Settings docked in a sidebar section runs on nested niri with the shell, not in this sway sandbox:
# `SETTINGS_PART=dock settings/test.sh` is settings/test-dock.sh.
if [ "${SETTINGS_PART:-}" = dock ]; then exec "$ROOT/settings/test-dock.sh" "$@"; fi
# W80: the groups on nested niri (the bar draws a group, the module menu's Group with…): settings/test-groups.sh.
if [ "${SETTINGS_PART:-}" = groups-niri ]; then exec "$ROOT/settings/test-groups.sh" "$@"; fi
if ! command -v qs >/dev/null || ! command -v sway >/dev/null; then
  exec nix develop -c "$0" "$@"
fi
BIN=$(mktemp -d)
if [ -n "${KURASHI_BIN_DIR:-}" ]; then
  cp "$KURASHI_BIN_DIR/kurashid" "$KURASHI_BIN_DIR/kurashi" "$BIN/"
else
  export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$HOME/.cache/kurashi-agents-target}
  # The target dir is shared with other agents' worktrees, so always rebuild (a no-op when current)
  # and snapshot the binaries right away; a bare `debug/kurashi` may belong to another branch.
  cargo build -q -p kurashid -p kurashi
  cp "$CARGO_TARGET_DIR/debug/kurashid" "$CARGO_TARGET_DIR/debug/kurashi" "$BIN/"
fi

NAME=${KURASHI_SB_NAME:-settings-$$}   # unique: concurrent runs must not stop each other's sway
envfile=$(mktemp)
tools/bench/sandbox.sh start "$NAME" > "$envfile"
# shellcheck disable=SC1090
. "$envfile"; rm -f "$envfile"
R=$XDG_RUNTIME_DIR                      # /tmp/kurashi-sb-<name>, the sandbox's own runtime dir
pids=()
kbd_pid=""
cleanup() {
  rm -rf "$BIN"   # before the sandbox stops: its netjoin preload refuses every later external command (exit 111)
  for p in "${pids[@]}"; do kill "$p" 2>/dev/null || true; done   # only PIDs started here
  tools/bench/sandbox.sh stop "$NAME" >/dev/null || true
}
trap cleanup EXIT
fail() { echo "FAIL: $*"; exit 1; }

# --- isolated daemon state -------------------------------------------------------------------------
rm -rf "$R/cfg" "$R/state" "$R/data" "$R/cache"   # a reused sandbox name keeps its dir: start from empty XDG dirs
mkdir -p "$R/cfg/kurashi/profiles" "$R/state" "$R/data" "$R/cache" "$R/root/i18n/en" "$R/root/i18n/ja"
export XDG_CONFIG_HOME=$R/cfg XDG_STATE_HOME=$R/state XDG_DATA_HOME=$R/data XDG_CACHE_HOME=$R/cache
# M8b's profile that does not move (since S21 no bundled pack but none/reduced holds still: win95 outlines).
mkdir -p "$R/cfg/kurashi/motion"
printf 'name = "still"\nbase = "none"\n' > "$R/cfg/kurashi/motion/still.toml"
cat > "$R/cfg/kurashi/config.toml" <<'T'
schema_version = 1
[bar]
height = 40
[outputs."HEADLESS-1".bar]
height = 48
# No idle lock or dim in a sandbox run: a long run would blank the shots (idle.enabled, W44).
[idle]
enabled = false
# W44: an id no module answers to, in the left edge's centre list (a problem entry from the file; the daemon keeps it).
[edges.left]
center = ["island", "clok"]
T
# The host (K63): a window (the default), or the sheet, chosen by the config as a user would.
HOST=${SETTINGS_HOST:-window}
case $HOST in
  window) SHOTS=settings/shots ;;
  sheet) SHOTS=$R/shots; printf '[settings]\nwindow = "sheet"\n' >> "$R/cfg/kurashi/config.toml" ;;
  *) fail "SETTINGS_HOST is window or sheet, not $HOST" ;;
esac
# Enforced nix layer (managed.toml, _managed.enforce): density is forced by Nix with no coupling, so its chip reads
# "Nix: programs.kurashi.settings.theme.density"; blur is also forced, by the compositor capability.
cat > "$R/cfg/kurashi/managed.toml" <<'T'
[_managed]
enforce = true
[theme]
density = "airy"
[theme.material]
blur = false
# A records list pinned by Nix (K38, W17): forced, read-only, its chip names this layer; the test mod `records` shows it.
[mods.records]
locked = [{ id = "nix", title = "Set by Nix", target = "https://nix.example" }]
T
# A profile that sets density too: loading it shows "not applied: set by Nix" for density. It says it is an overlay
# (K36): a hand-written file in the user's folder is a snapshot otherwise (K167).
cat > "$R/cfg/kurashi/profiles/roomy.toml" <<'T'
[_profile]
kind = "overlay"
[theme]
density = "compact"
[theme.shape]
radius = 27
[a11y]
large_text = true
T
# Mods (docs/MODS.md): user mods live in $XDG_DATA_HOME/kurashi/mods/<id>/. A minimal mod, and a folder without
# mod.toml (shown as invalid).
mkdir -p "$R/data/kurashi/mods/demo-blur" "$R/data/kurashi/mods/broken-demo"
cat > "$R/data/kurashi/mods/demo-blur/mod.toml" <<'T'
id = "demo-blur"
name = "Demo blur"
version = "0.1.0"
tier = "native"
kurashi = ">=0.0.1"
provides = ["widget:demo-blur"]
capabilities = []
cost = "low"
T
# A mod with settings (the mod page steps): `media`, frontend-only test data — media itself is core, not a mod (I281).
mkdir -p "$R/data/kurashi/mods/media"
cat > "$R/data/kurashi/mods/media/mod.toml" <<'T'
id = "media"
name = "Media"
description = "A test mod with settings: a widget and two values."
version = "0.1.0"
tier = "native"
kurashi = ">=0.0.1"
provides = ["widget:media"]
capabilities = ["dbus:session", "network"]
cost = "low"

[[setting]]
key = "show_art"
type = "bool"
default = true
label = "Show album art"

[[setting]]
key = "seek_step"
type = "int"
default = 5
range = [1, 60]
unit = "s"
label = "Seek step"
help = "How many seconds the seek buttons skip."
T
# The records test mod (K38, W17): the repo's test data, copied in so the daemon discovers it like a user mod.
mkdir -p "$R/data/kurashi/mods/records"
cp "$ROOT/crates/kurashid/tests/data/mods/records/mod.toml" "$R/data/kurashi/mods/records/mod.toml"
# I592, I593: a mod of views alone that requires a document nobody serves, and the repo's test mod with a program of its own.
mkdir -p "$R/data/kurashi/mods/viewer"
cat > "$R/data/kurashi/mods/viewer/mod.toml" <<'T'
id = "viewer"
name = "Viewer"
version = "0.1.0"
tier = "native"
kurashi = ">=0.0.1"
provides = ["widget:viewer"]
uses = ["doc:mod.giver"]
T
cp -r "$ROOT/crates/kurashid/tests/data/host-programs/mods/tea" "$R/data/kurashi/mods/tea"
# Data dir = the repo itself: i18n/ (incl. the generated schema catalog) and palettes/, exactly what the package installs.
export KURASHI_DATA_DIR=$ROOT

# The daemon's locale comes from LANG (kurashid i18n.rs); the Japanese pass starts it with ja_JP.UTF-8.
start_daemon() {
  LANG=${1:-C} "$BIN/kurashid" > "$R/kurashid.log" 2>&1 & daemon_pid=$!; pids+=("$daemon_pid")
  for _ in $(seq 50); do [ -S "$KURASHI_SOCKET" ] && break; sleep 0.1; done
  [ -S "$KURASHI_SOCKET" ] || { echo "kurashid did not start"; cat "$R/kurashid.log"; exit 1; }
}
start_daemon C
K() { "$BIN/kurashi" raw "$1"; }
# The value and the layer of a key, as the daemon says them (cfg.get).
val() { K "{\"t\":\"cfg.get\",\"id\":\"v\",\"key\":\"$1\"}" | python3 -c 'import json,sys; m=json.loads(sys.stdin.readline()); print(json.dumps(m["v"]["value"], ensure_ascii=False, separators=(",", ":")))'; }
# Waits up to 5 s for a key to read a value (W55: conditions, not fixed sleeps); 0 when it does. The caller fails with the
# value it last read.
val_is() { for _ in $(seq 50); do [ "$(val "$1")" = "$2" ] && return 0; sleep 0.1; done; return 1; }
src() { K "{\"t\":\"cfg.get\",\"id\":\"s\",\"key\":\"$1\"}" | python3 -c 'import json,sys; m=json.loads(sys.stdin.readline()); print(m["v"]["source"]["kind"])'; }

# History (K27): one change before Settings starts, so the daemon already has something to undo. The seed is an
# advanced, harmless key that no shot shows.
"$BIN/kurashi" set notifications.history_max 210 | grep '^applied' >/dev/null || fail "seed: kurashi set was not applied"

# Without KURASHI_SOCKET, as in a live session: the protocol default must be found. The deep link (UX brief, settings 4):
# KURASHI_SETTINGS_KEY opens that row at start.
start_qs() {   # [<key> [<page>]]: the deep links at start (KURASHI_SETTINGS_KEY, KURASHI_SETTINGS_PAGE; I40)
  env -u KURASHI_SOCKET KURASHI_SETTINGS_KEY="${1:-}" KURASHI_SETTINGS_PAGE="${2:-}" qs -p settings > "$R/settings.log" 2>&1 & qs_pid=$!; pids+=("$qs_pid")
}
Q() { qs -p settings ipc call settings "$@"; }
start_qs theme.colors.palette
for _ in $(seq 100); do Q current >/dev/null 2>&1 && break; sleep 0.2; done
Q current >/dev/null 2>&1 || { echo "settings app did not start"; cat "$R/settings.log"; exit 1; }
sleep 1.5

mkdir -p $SHOTS
shot() { sleep 1; grim -o HEADLESS-1 "$SHOTS/$1.png"; [ -s "$SHOTS/$1.png" ]; }
# No settle delay: a search flash or a tooltip is only on screen for a moment.
shot_now() { grim -o HEADLESS-1 "$SHOTS/$1.png"; [ -s "$SHOTS/$1.png" ]; }

# --- W59.6 (K83; docs/ux/motion-engine.md §3, §4, §8, §11): Settings › Motion. -------------------------------------------
# M1 the page opens with its preview stage, the reduce-motion line, the profile gallery, the curve
# editors and the forms table; M2 a profile picked → the theme document's motion.profile changes and the row reads "you";
# M3 `cubic-bezier(0.2, 2.5, 0.3, 1)` typed into a curve's paste field → refused with its reason, nothing applied; M4 a
# Hyprland curve typed → written canonical; M5 a handle moved by keyboard (arrows, Shift) → Return applies it, Escape puts a
# nudge back; M6 the tabs by keyboard (Presets, a pick), a spring and steps; M7 the island's own forms once it stops following;
# M8 reduce motion on → the profile is forced and the page says so; P1–P8 the preview stage (W59.6b, below).
# Shots: settings/shots/motion/ (local, I345).
# `SETTINGS_PART=motion settings/test.sh` runs only this part (both languages) after the app starts.
mshot() { sleep 1; mkdir -p "$SHOTS/motion"; grim -o HEADLESS-1 "$SHOTS/motion/$1.png"; [ -s "$SHOTS/motion/$1.png" ]; }
# A keyboard of the part's own when the run has none open yet (a keyboard that goes away drops the focus: one for the part).
mkeys() {
  [ -n "$kbd_pid" ] && return 0
  rm -f "$R/keys.fifo"; mkfifo "$R/keys.fifo"
  python3 -I tools/bench/wl_keys.py --serve < "$R/keys.fifo" & kbd_pid=$!; pids+=("$kbd_pid")
  exec 3> "$R/keys.fifo"
}
mkp() { for k in "$@"; do echo "$k" >&3; sleep 0.15; done; sleep 0.2; }
mtab_to() {   # <objectName or accessible name> [max]
  for _ in $(seq "${2:-200}"); do [ "$(Q focused)" = "$1" ] && return 0; echo tab >&3; sleep 0.12; done
  fail "motion: Tab never reached $1 ($(Q focused))"
}
# A token of the theme document as JSON (the first snapshot of a subscription).
mtoken() { timeout 5 "$BIN/kurashi" --json sub theme --count 0 | python3 -I -c 'import json,sys; d=json.loads(sys.stdin.readline()); t=d.get("tokens") or d.get("v",{}).get("tokens") or d.get("data",{}).get("tokens") or {}; print(json.dumps(t.get(sys.argv[1])))' "$1"; }
# The daemon's reason on a key (K21), or "-" when it gives none.
why() { K "{\"t\":\"cfg.get\",\"id\":\"w\",\"key\":\"$1\"}" | python3 -c 'import json,sys; m=json.loads(sys.stdin.readline()); print(m["v"].get("reason") or "-")'; }
# Waits up to 5 s for the page to show an item named so.
mwait_present() { for _ in $(seq 50); do [ "$(Q present "$1")" = yes ] && return 0; sleep 0.1; done; fail "motion: $2 ($1 is not on the page)"; }
mwait_val() { for _ in $(seq 50); do [ "$(val "$1")" = "$2" ] && return 0; sleep 0.1; done; fail "motion: $1 is $(val "$1"), expected $2"; }
motion_en() {
  mkeys
  Q goto motion
  for _ in $(seq 50); do [ "$(Q current)" = motion ] && break; sleep 0.2; done
  [ "$(Q current)" = motion ] || fail "motion: the page did not open ($(Q current))"
  Q scroll 0
  # W117: the four curves are Advanced (a card's "More settings"); the parts below read them, so the header's switch is on.
  [ "$(Q present curve:theme.motion.timing.open)" = no ] || fail "motion M1: a curve shows without Advanced"
  Q advanced true
  for _ in $(seq 50); do [ "$(Q present curve:theme.motion.timing.effects)" = yes ] && break; sleep 0.1; done
  for n in motion-preview motion-a11y:off profiles:theme.motion.profile curve:theme.motion.timing.open \
           curve:theme.motion.timing.effects forms-table forms-line:island form:theme.motion.form.open; do
    [ "$(Q present "$n")" = yes ] || fail "motion M1: $n is not on the page"
  done
  # K91: compositor windows have their line in the table, or nothing on the page reaches their keys.
  [ "$(Q present forms-line:window)" = yes ] || fail "motion M1: no line for compositor windows in the table"
  [[ "$(Q sections)" == *motion.profiles*motion.animation_style*motion.timing*motion.choreography*motion.windows* ]] \
    || fail "motion M1: the sections are $(Q sections)"
  mshot page
  echo "motion M1: the page opens with the preview stage, the gallery, the curve editors and the forms table"
  # Ma: the page at rest draws nothing (no timer, no animation runs by itself; the ball plays only on Play).
  sleep 1; f1=$(Q frames); sleep 3; f2=$(Q frames)
  [ "$f1" = "$f2" ] || fail "motion M1: the page drew $((f2 - f1)) frames in 3 s at rest"
  echo "motion M1: idle, 0 frames in 3 s"

  # M2. a profile: the gallery's pick is one change; the theme document follows and the row reads "you".
  Q pick theme.motion.profile '"calm"'
  mwait_val theme.motion.profile '"calm"'
  [ "$(src theme.motion.profile)" = user ] || fail "motion M2: the profile's layer is $(src theme.motion.profile)"
  for _ in $(seq 50); do [ "$(mtoken motion.profile)" = '"calm"' ] && break; sleep 0.1; done
  [ "$(mtoken motion.profile)" = '"calm"' ] || fail "motion M2: the theme's motion.profile is $(mtoken motion.profile)"
  mshot profile-calm
  echo "motion M2: profile calm picked; the theme document says calm and the row says you"
  K '{"t":"apply","id":"m2","ops":[{"reset":"theme.motion.profile"}]}' | grep -q applied || fail "motion M2: reset refused"

  # M3. a refused curve, typed: the reason under the row, the text kept, nothing applied.
  Q scroll 0; Q focusList >/dev/null
  mtab_to "Closing as text"
  Q scrollTo curve:theme.motion.timing.close
  mkp c u b i c - b e z i e r "(" 0 . 2 , space 2 . 5 , space 0 . 3 , space 1 ")" return
  for _ in $(seq 30); do [ -n "$(Q rowError theme.motion.timing.close)" ] && break; sleep 0.1; done
  [[ "$(Q rowError theme.motion.timing.close)" == *"between -1 and 2"* ]] \
    || fail "motion M3: the refusal reads '$(Q rowError theme.motion.timing.close)'"
  [ "$(val theme.motion.timing.close)" = '""' ] || fail "motion M3: a refused curve was applied ($(val theme.motion.timing.close))"
  mshot curve-refused
  echo "motion M3: cubic-bezier(0.2, 2.5, 0.3, 1) refused: $(Q rowError theme.motion.timing.close)"

  # M4. Hyprland's x0, y0, x1, y1 typed over it: written in the canonical form.
  mkp ctrl+a backspace 0 . 3 , space 0 , space 0 . 8 , space 0 . 1 5 return
  mwait_val theme.motion.timing.close '"cubic-bezier(0.3, 0, 0.8, 0.15)"'
  [ -z "$(Q rowError theme.motion.timing.close)" ] || fail "motion M4: the refusal stayed"
  echo "motion M4: 0.3, 0, 0.8, 0.15 written as cubic-bezier(0.3, 0, 0.8, 0.15)"

  # M5. a handle by keyboard: Escape puts a nudge back; Up Up Shift+Right then Return writes the moved curve.
  Q scroll 0; Q focusList >/dev/null
  mtab_to "curve-handle:theme.motion.timing.open:1"
  mkp up escape
  sleep 0.3
  [ "$(val theme.motion.timing.open)" = '""' ] || fail "motion M5: Escape did not put the nudge back ($(val theme.motion.timing.open))"
  mkp up up shift+right
  Q scrollTo curve:theme.motion.timing.open
  mshot curve-handle-draft
  mkp return
  for _ in $(seq 50); do [[ "$(val theme.motion.timing.open)" == '"cubic-bezier('* ]] && break; sleep 0.1; done
  [[ "$(val theme.motion.timing.open)" == '"cubic-bezier('* ]] || fail "motion M5: the handle edit was not written ($(val theme.motion.timing.open))"
  [ "$(src theme.motion.timing.open)" = user ] || fail "motion M5: the curve's layer is $(src theme.motion.timing.open)"
  mshot curve-cubic
  # The profile's own curve (K83 profile_curve) is drawn under the user's, named.
  [ "$(Q present curve-reference:theme.motion.timing.open)" = yes ] || fail "motion M5: the profile's curve is not drawn for reference"
  echo "motion M5: handle 1 moved by keyboard: $(val theme.motion.timing.open); the profile's curve drawn under it"

  # M6. the tabs by keyboard: Quick moves' Presets, the first tile, Right, Return picks Emphasized. A spring and steps drawn.
  Q scroll 0; Q focusList >/dev/null
  mtab_to "curve-tab:theme.motion.timing.fast:cubic"
  mkp right right right
  [ "$(Q focused)" = "curve-tab:theme.motion.timing.fast:presets" ] || fail "motion M6: the arrows did not open Presets ($(Q focused))"
  mkp tab
  [[ "$(Q focused)" == curve-preset:theme.motion.timing.fast:* ]] || fail "motion M6: Tab did not enter the presets ($(Q focused))"
  mkp right return
  mwait_val theme.motion.timing.fast '"emphasized"'
  Q scrollTo curve:theme.motion.timing.fast
  mshot curve-presets
  K '{"t":"apply","id":"m6","ops":[{"set":"theme.motion.timing.open","value":"spring(550ms, 0.45)"},{"set":"theme.motion.timing.close","value":"steps(6)"}]}' \
    | grep -q applied || fail "motion M6: a spring and steps were refused"
  sleep 0.5
  [ "$(Q present spring-stats:theme.motion.timing.open)" = yes ] || fail "motion M6: the spring's plot is not shown"
  # What the profile alone runs on keeps the profile's curve, not the user's spring (the "would use" line reads it).
  [[ "$(mtoken motion.profile_curve.open)" != *response* ]] || fail "motion M6: profile_curve.open carries the user's spring"
  Q scrollTo curve:theme.motion.timing.open
  mshot curve-spring
  Q scrollTo curve:theme.motion.timing.close
  mshot curve-steps
  echo "motion M6: Presets by keyboard (emphasized), a spring with its overshoot and settle time, steps"

  # M7. the island: following the default its own pickers are inert; off, they are its own.
  Q scrollTo forms-table
  mshot forms-follow
  K '{"t":"apply","id":"m7","ops":[{"set":"theme.motion.form.island.follow","value":false},{"set":"theme.motion.form.toast.open","value":"fade"},{"set":"theme.motion.form.panel.open","value":"iris"},{"set":"theme.motion.form.launcher.open","value":"zoom"},{"set":"theme.motion.form.centre.open","value":"slide"},{"set":"theme.motion.form.peek.open","value":"fold"},{"set":"theme.motion.form.dock.close","value":"grow"}]}' \
    | grep -q applied || fail "motion M7: refused"
  sleep 0.5
  Q scrollTo forms-table
  mshot forms-own
  echo "motion M7: the forms table, following and on its own"

  # M9. a value whose -1 means "the profile's" (jelly) reads "From the profile (…)", never -1; an own value, then back.
  [ "$(Q present inherit-on:theme.motion.jelly)" = yes ] || fail "motion M9: jelly does not say it follows the profile"
  [ "$(Q present slider:theme.motion.jelly)" = yes ] || fail "motion M9: jelly has no slider"
  Q scrollTo slider:theme.motion.jelly
  mshot accent-follow
  K '{"t":"apply","id":"m9a","ops":[{"set":"theme.motion.jelly","value":0.4}]}' | grep -q applied || fail "motion M9: refused"
  for _ in $(seq 50); do [ "$(Q present inherit-on:theme.motion.jelly)" = no ] && break; sleep 0.1; done
  [ "$(Q present inherit-on:theme.motion.jelly)" = no ] || fail "motion M9: an own jelly still says it follows the profile"
  mshot accent-own
  K '{"t":"apply","id":"m9b","ops":[{"reset":"theme.motion.jelly"}]}' | grep -q applied || fail "motion M9: the reset was refused"
  mwait_present inherit-on:theme.motion.jelly "M9: the reset did not go back to the profile's"
  echo "motion M9: jelly from the profile, own, and back"

  # M10. the gallery: packs whose animations are not built are folded into one group at the end.
  # (which packs are unbuilt changes as forms land: the first the daemon offers disabled — origami was, until W59.4)
  local later; later=$(timeout 5 "$BIN/kurashi" --json sub schema.settings --count 0 | python3 -I -c '
import json,sys
d=json.loads(sys.stdin.readline())["data"]
for pg in d.get("pages",[]):
    for se in pg["sections"]:
        for r in se["rows"]:
            if r["key"]=="theme.motion.profile":
                print(next((c["value"] for c in r.get("choices",[]) if c.get("enabled") is False),"")); sys.exit()')
  # (since W59.9a every pack is built: then the folded group must not show at all)
  if [ -n "$later" ]; then
    [ "$(Q present profiles-later)" = yes ] || fail "motion M10: no folded group for the packs that are not built"
    [ "$(Q present "profile:$later")" = no ] || fail "motion M10: the unbuilt pack $later shows outside its group"
  else
    [ "$(Q present profiles-later)" = no ] || fail "motion M10: every pack is built, yet the folded group shows"
  fi
  Q scroll 0
  mshot gallery
  echo "motion M10: unbuilt packs folded into one group"

  # M8. reduce motion: the profile is forced (its row says by what), the page's line says so.
  K '{"t":"apply","id":"m8","ops":[{"set":"a11y.reduce_motion","value":true}]}' | grep -q applied || fail "motion M8: refused"
  for _ in $(seq 50); do [ "$(Q present motion-a11y:on)" = yes ] && break; sleep 0.1; done
  [ "$(Q present motion-a11y:on)" = yes ] || fail "motion M8: the page does not say reduce motion is on"
  [ "$(src theme.motion.profile)" = forced ] || fail "motion M8: the profile is not forced ($(src theme.motion.profile))"
  # The axes say why they do nothing now, in the daemon's words (K83 inert pass): a curve row and a plain slider alike.
  [ "$(why theme.motion.timing.open)" = settings.inert.motion.reduced ] \
    || fail "motion M8: timing.open's reason is $(why theme.motion.timing.open)"
  # (every row of the card waits for the same thing: the card says it once, W117)
  mwait_present reason-card:motion.timing "M8: the timing card does not say reduce motion is on"
  [ "$(Q present reason:theme.motion.timing.open:daemon)" = no ] || fail "motion M8: the opening curve says the card's reason again"
  mwait_present reason:theme.motion.speed:daemon "M8: the speed does not say reduce motion is on"
  Q scroll 0
  mshot reduced
  echo "motion M8: reduce motion forces the profile; the page and every axis say so"
  K '{"t":"apply","id":"m8b","ops":[{"reset":"a11y.reduce_motion"}]}' | grep -q applied || fail "motion M8: the reset was refused"
  for _ in $(seq 50); do [ "$(Q present reason:theme.motion.speed:daemon)" = no ] && break; sleep 0.1; done
  [ "$(Q present reason:theme.motion.speed:daemon)" = no ] || fail "motion M8: speed still says it is inert"

  # M8b. a profile that does not move (the user pack `still`, base none): the axes say so.
  K '{"t":"apply","id":"m8c","ops":[{"set":"theme.motion.profile","value":"still"}]}' | grep -q applied \
    || fail "motion M8b: the still profile was refused"
  for _ in $(seq 50); do [ "$(why theme.motion.speed)" = settings.inert.motion.still ] && break; sleep 0.1; done
  [ "$(why theme.motion.speed)" = settings.inert.motion.still ] || fail "motion M8b: speed's reason is $(why theme.motion.speed)"
  mwait_present reason:theme.motion.speed:daemon "M8b: the speed does not say the profile does not move"
  Q scrollTo curve:theme.motion.timing.open
  mshot still
  echo "motion M8b: a profile that does not move: the axes say so"
  K '{"t":"apply","id":"m8d","ops":[{"reset":"theme.motion.profile"}]}' | grep -q applied || fail "motion M8b: the reset was refused"

  # M8c. a form the surface cannot use (liquid on the bar: it needs a morphing surface): the line says the default plays; the cell stays editable.
  K '{"t":"apply","id":"m8e","ops":[{"set":"theme.motion.form.bar.open","value":"liquid"}]}' | grep -q applied \
    || fail "motion M8c: liquid on the bar was refused"
  # The daemon says either: the bar's offers leave liquid out (I9, checked first) or the forms meta does not let it serve.
  for _ in $(seq 50); do [[ "$(why theme.motion.form.bar.open)" == settings.@(inert.motion.surface|choice.unavailable) ]] && break; sleep 0.1; done
  [[ "$(why theme.motion.form.bar.open)" == settings.@(inert.motion.surface|choice.unavailable) ]] \
    || fail "motion M8c: bar.open's reason is $(why theme.motion.form.bar.open)"
  mwait_present forms-reason:bar:unavailable "M8c: the bar's line does not say its form cannot be used"
  Q scrollTo forms-line:bar
  mshot surface
  [ "$(Q present form-inert:theme.motion.form.bar.open)" = no ] || fail "motion M8c: the bar's cell cannot be changed back"
  [ "$(Q present form-inert:theme.motion.form.bar.close)" = no ] || fail "motion M8c: the bar's closing cell is inert"
  echo "motion M8c: a form the surface cannot use: said on its line, and the cell can be changed back"
  K '{"t":"apply","id":"m8f","ops":[{"reset":"theme.motion.form.bar.open"}]}' | grep -q applied || fail "motion M8c: the reset was refused"
  # Dark, then back to the baseline the later steps expect.
  K '{"t":"apply","id":"m9","ops":[{"set":"theme.colors.scheme","value":"dark"}]}' | grep -q applied || fail "motion: dark refused"
  sleep 1
  Q scroll 0
  mshot page-dark
  Q scrollTo curve:theme.motion.timing.open
  mshot curve-spring-dark
  K '{"t":"apply","id":"m10","ops":[{"reset":"theme.colors.scheme"},{"reset":"theme.motion"}]}' | grep -q applied || fail "motion: the reset was refused"
  motion_preview
  Q goto layout
}
motion_ja() {
  Q goto motion
  for _ in $(seq 50); do [ "$(Q current)" = motion ] && break; sleep 0.2; done
  Q scroll 0
  mshot ja-page
  K '{"t":"apply","id":"mj","ops":[{"set":"theme.motion.timing.open","value":"spring(550ms, 0.45)"}]}' | grep -q applied || fail "motion ja: refused"
  sleep 0.5
  Q scrollTo curve:theme.motion.timing.open
  mshot ja-curve-spring
  Q scrollTo forms-table
  mshot ja-forms
  K '{"t":"apply","id":"mj2","ops":[{"reset":"theme.motion"}]}' | grep -q applied || fail "motion ja: reset refused"
  Q scroll 0
  sleep 1
  Q stage play "panel open" >/dev/null
  pv_until "s['surface']=='panel' and s['open'] and s['value']==1 and not s['running']" "ja: the panel's card did not open"
  mshot ja-preview
  echo "motion ja: the page, a spring, the forms table and the preview stage in Japanese"
}
# --- W59.6b (brief docs/ux/motion-engine.md §8 item 1, §10, §11): the Motion page's preview stage. ------------------------
# P1 every class's sample card opens and closes (through the shell's FormHost and forms) and rests with no layer; 0 frames
# in 3 s after; P2 the bar by keyboard (Tab enters at the class shown, Left moves, Space opens and closes); P3 ¼× stretches
# the stage's own curve (4× the opening's ms), the speed setting untouched; P4 a sheet form (fold) and a transform (slide)
# held at p by the scrubber equal the shell's frame of the same form at the same p and size: the sheet harness
# (frontend/core/motion/tests/sheet/shell.qml, copied with its card at the preview card's size) held there too — the same
# form latched, its layer up in both, the drawn region of the card (diff against the closed frame) within 0.05; let go it
# lands and the layer goes; P5 Compare (hold) plays the form before the last change, let go the one now; P6 the window off
# screen (another workspace) mid-play: 0 frames for 3 s, and it rests with no layer; P7 reduce motion: the stage runs
# fades; P8 the gallery's thumbnail of the profile in effect. Shots: settings/shots/motion/preview-* (local, I345).
pvs() { Q stage state x; }
pv_until() {   # <python condition on s> <what failed>
  for _ in $(seq 80); do
    pvs | python3 -I -c "import json,sys; s=json.load(sys.stdin); sys.exit(0 if ($1) else 1)" && return 0
    sleep 0.1
  done
  fail "motion preview: $2 ($(pvs))"
}
# The settings window's content origin on the screen (sway's tree).
pv_origin() {
  swaymsg -t get_tree -r | python3 -I -c '
import json,sys
def walk(n):
    if n.get("app_id")=="org.quickshell" and n.get("pid"):
        print(n["rect"]["x"]+n["window_rect"]["x"], n["rect"]["y"]+n["window_rect"]["y"]); sys.exit()
    for c in n.get("nodes",[])+n.get("floating_nodes",[]): walk(c)
walk(json.load(sys.stdin))'
}
# The drawn region of a frame against the closed one, as fractions of the region: "x0 y0 x1 y1".
pv_bbox() {
  magick "$1" "$2" -compose difference -composite -colorspace Gray -threshold 6% -bordercolor black -border 1 \
    -format '%@ %w %h' info: | python3 -I -c '
import sys,re
s=sys.stdin.read().split()
w,h=int(s[1])-2,int(s[2])-2
m=re.match(r"(\d+)x(\d+)\+(\d+)\+(\d+)",s[0]); bw,bh,bx,by=map(int,m.groups()); bx-=1; by-=1
print("%.3f %.3f %.3f %.3f" % (bx/w, by/h, (bx+bw)/w, (by+bh)/h))'
}
# <form> <class> <harness scene> <p>: the preview's frame at p against the shell's (the harness's) at p.
pv_frame() {
  local form=$1 cls=$2 scene=$3 p=$4 O=$R/pv-frame wx wy cx cy cw ch hx hy hw hh hp
  mkdir -p "$O"
  K "{\"t\":\"apply\",\"id\":\"pf\",\"ops\":[{\"set\":\"theme.motion.form.$cls.open\",\"value\":\"$form\"}]}" | grep -q applied \
    || fail "motion P4: $form on $cls refused"
  for _ in $(seq 50); do [ "$(mtoken "motion.form.$cls.open")" = "\"$form\"" ] && break; sleep 0.1; done
  # (the change plays once: let it land, then close the card)
  sleep 1
  Q stage at "$cls 0" >/dev/null; Q stage release x >/dev/null
  pv_until "s['surface']=='$cls' and s['value']==0 and not s['running'] and not s['layer']" "$cls did not close"
  read -r wx wy < <(pv_origin)
  IFS=, read -r cx cy cw ch <<< "$(Q stage card x | tr -d '[]')"
  local G="$((wx + cx)),$((wy + cy)) ${cw}x${ch}"
  grim -g "$G" "$O/p0.png"
  Q stage at "$cls $p" >/dev/null
  pv_until "s['form']=='$form' and s['busy'] and s['tracking'] and abs(s['value']-$p)<1e-3" "$form not held at $p"
  sleep 0.4
  grim -g "$G" "$O/pp.png"
  local ps; ps=$(pvs)
  Q stage at "$cls 0" >/dev/null; Q stage release x >/dev/null
  pv_until "s['value']==0 and not s['layer']" "$cls did not close after the hold"
  # The shell's frame: the sheet harness, its scene's card at the preview card's size, held at p of an opening.
  local H=$R/pv-harness
  rm -rf "$H"; mkdir -p "$H"
  cp frontend/core/motion/tests/sheet/shell.qml "$H/"
  ln -sfn "$ROOT/frontend" "$H/frontend"
  read -r hx hy hw hh < <(python3 -I -c '
import re,sys
p,sc,w,h=sys.argv[1:]
s=open(p).read()
m=re.search(sc+r": \{ x: (\d+), y: (\d+), w: \d+, h: \d+", s)
s=s[:m.start()]+"%s: { x: %s, y: %s, w: %s, h: %s" % (sc, m.group(1), m.group(2), w, h)+s[m.end():]
# (its sample rows are laid out for a big card: at this size they are clipped to the card, as in the preview)
s=s.replace("id: card\n", "id: card\n                clip: true\n", 1)
open(p,"w").write(s)
print(m.group(1), m.group(2), w, h)' "$H/shell.qml" "$scene" "$cw" "$ch")
  local HG="$hx,$hy ${hw}x${hh}"
  grim -g "$HG" "$O/h0.png"
  SHEET_SCENE=$scene qs -p "$H" > "$R/pv-harness.log" 2>&1 & hp=$!
  for _ in $(seq 50); do timeout 5 qs ipc -p "$H" call sheet info 2>/dev/null | grep -q "form=" && break; sleep 0.2; done
  timeout 5 qs ipc -p "$H" call sheet at 0 >/dev/null
  local hs; hs=$(timeout 5 qs ipc -p "$H" call sheet at "$p")
  sleep 0.6
  grim -g "$HG" "$O/hp.png"
  kill "$hp" 2>/dev/null; wait "$hp" 2>/dev/null || true
  # The same form, family and direction on both; for a sheet form, its layer up on both.
  [[ "$hs" == *"form=$form "*"dir=open busy=true"* ]] || fail "motion P4: the shell's frame is not $form opening ($hs)"
  local fam; fam=$(python3 -I -c 'import json,sys; print(json.loads(sys.argv[1])["family"])' "$ps")
  [[ "$hs" == *"family=$fam "* ]] || fail "motion P4: the families differ (preview $fam; shell $hs)"
  if [ "$fam" = sheet ]; then
    [[ "$ps" == *'"layer":true'* ]] || fail "motion P4: the preview's $form has no layer at $p ($ps)"
    grep -aq "motion: sheet layer up [a-z]* $form" "$R/pv-harness.log" \
      || fail "motion P4: the shell's $form raised no layer"
  fi
  local pb hb; pb=$(pv_bbox "$O/p0.png" "$O/pp.png"); hb=$(pv_bbox "$O/h0.png" "$O/hp.png")
  python3 -I -c '
import sys
a=list(map(float,sys.argv[1].split())); b=list(map(float,sys.argv[2].split()))
sys.exit(0 if max(abs(x-y) for x,y in zip(a,b)) <= 0.05 else 1)' "$pb" "$hb" \
    || fail "motion P4: $form at $p on $cls draws $pb in the preview, $hb on the shell"
  cp "$O/pp.png" "$SHOTS/motion/preview-$form-$cls-$p.png"
  cp "$O/hp.png" "$SHOTS/motion/preview-$form-$cls-$p-shell.png"
  echo "motion P4: $form on $cls at $p — the preview's frame ($pb) is the shell's ($hb)"
}
motion_preview() {
  local classes="island panel peek launcher centre toast sidebar dock bar osd menu dialog" c
  Q scroll 0
  [ "$(Q stage state x)" != none ] || fail "motion P1: no preview stage on the page"
  # P1. every class opens and closes; at rest no layer.
  for c in $classes; do
    Q stage toggle "$c" >/dev/null
    pv_until "s['surface']=='$c' and s['open'] and s['value']==1 and not s['running'] and not s['layer']" "$c did not open"
    [ "$c" = island ] && mshot preview-island
    [ "$c" = toast ] && mshot preview-toast
    Q stage toggle "$c" >/dev/null
    pv_until "s['surface']=='$c' and not s['open'] and s['value']==0 and not s['running'] and not s['layer']" "$c did not close"
  done
  sleep 1; f1=$(Q frames); sleep 3; f2=$(Q frames)
  [ "$f1" = "$f2" ] || fail "motion P1: the stage drew $((f2 - f1)) frames in 3 s at rest after playing"
  echo "motion P1: every class's sample card opened and closed; at rest no layer, 0 frames in 3 s"

  # P2. the bar by keyboard: Tab enters at the class shown (dialog, the last one), Left moves to the bar, Space opens it.
  Q focusList >/dev/null
  mtab_to "preview-class:dialog"
  mkp left
  [ "$(Q focused)" = "preview-class:bar" ] || fail "motion P2: Left did not move along the bar ($(Q focused))"
  mkp space
  pv_until "s['surface']=='bar' and s['open'] and s['value']==1 and not s['running']" "Space did not open the bar's card"
  mkp space
  pv_until "s['surface']=='bar' and not s['open'] and s['value']==0 and not s['running']" "Space did not close the bar's card"
  echo "motion P2: the bar by keyboard — Tab, Left, Space opens and closes"

  # P3 (S21). The speed row stands in the stage; speed 0.25 (the shell's setting) makes the stage's curve four times as long.
  mwait_present preview-speed "P3: no speed row in the preview"
  local ms1; ms1=$(pvs | python3 -I -c 'import json,sys; print(json.load(sys.stdin)["ms"])')
  K '{"t":"apply","id":"p3","ops":[{"set":"theme.motion.speed","value":0.25}]}' | grep -q applied || fail "motion P3: refused"
  pv_until "abs(s['ms']-4*$ms1)<2" "speed 0.25 did not stretch the stage's curve ($ms1 ms)"
  Q stage toggle panel >/dev/null
  sleep 0.3
  pv_until "s['running'] and 0<s['value']<1" "speed 0.25 is not under way after 0.3 s"
  pv_until "s['value']==1 and not s['running']" "speed 0.25 did not land"
  K '{"t":"apply","id":"p3b","ops":[{"reset":"theme.motion.speed"}]}' | grep -q applied || fail "motion P3: reset refused"
  echo "motion P3: the preview's speed row runs the opening in $((4 * ms1)) ms at 0.25 instead of $ms1"

  # P4. scrubbed frames equal the shell's (a sheet form, then a transform form, then a sheet on a side).
  pv_frame fold panel panel 0.5
  pv_frame slide panel panel 0.5
  pv_frame roll sidebar sidebar 0.5
  # The hold lets go to the nearer rest; the layer goes with it.
  Q stage at "panel 0.6" >/dev/null
  mshot preview-scrub
  Q stage release x >/dev/null
  pv_until "s['value']==1 and not s['running'] and not s['tracking'] and not s['layer']" "the scrubber's let-go did not land open"
  echo "motion P4: let go at 0.6, it lands open and the layer goes"

  # P5. Compare: the panel's form was fold before slide; held, fold plays, let go, slide.
  K '{"t":"apply","id":"p5a","ops":[{"set":"theme.motion.form.panel.open","value":"fold"}]}' | grep -q applied || fail "motion P5: refused"
  sleep 1
  K '{"t":"apply","id":"p5b","ops":[{"set":"theme.motion.form.panel.open","value":"slide"}]}' | grep -q applied || fail "motion P5: refused"
  pv_until "s['canCompare'] and s['surface']=='panel'" "Compare is not offered after a change"
  sleep 1
  Q stage speed 0.25 >/dev/null
  Q stage compare 1 >/dev/null
  pv_until "s['comparing'] and s['busy'] and s['form']=='fold'" "Compare did not play the form before (fold)"
  mshot preview-compare
  Q stage compare 0 >/dev/null
  pv_until "not s['comparing'] and s['busy'] and s['form']=='slide'" "letting go of Compare did not play the form now (slide)"
  pv_until "not s['running']" "the comparison did not land"
  echo "motion P5: Compare held plays fold (before), let go plays slide (now)"

  # P6. the window off screen mid-play: no frames, and it rests with no layer.
  K '{"t":"apply","id":"p6","ops":[{"set":"theme.motion.form.panel.open","value":"fold"}]}' | grep -q applied || fail "motion P6: refused"
  sleep 2
  local ws; ws=$(swaymsg -t get_workspaces -r | python3 -I -c 'import json,sys; print([w["name"] for w in json.load(sys.stdin) if w["focused"]][0])')
  Q stage play "panel open" >/dev/null
  swaymsg '[app_id="org.quickshell"] move container to workspace 9' >/dev/null
  sleep 0.5; f1=$(Q frames); sleep 3; f2=$(Q frames)
  [ "$f1" = "$f2" ] || fail "motion P6: $((f2 - f1)) frames in 3 s with the window off screen"
  pv_until "not s['running'] and not s['layer'] and not s['busy']" "off screen, the stage did not come to rest"
  swaymsg '[app_id="org.quickshell"] move container to workspace '"$ws" >/dev/null
  swaymsg "workspace $ws" >/dev/null
  Q stage speed 1 >/dev/null
  sleep 0.5
  echo "motion P6: off screen mid-play, 0 frames in 3 s; it rests with no layer"

  # P7. reduce motion: what runs is a fade.
  K '{"t":"apply","id":"p7","ops":[{"set":"a11y.reduce_motion","value":true}]}' | grep -q applied || fail "motion P7: refused"
  for _ in $(seq 50); do [ "$(mtoken motion.form.panel.open)" = '"fade"' ] && break; sleep 0.1; done
  sleep 1
  Q stage at "panel 0.5" >/dev/null
  pv_until "s['form']=='fade' and s['busy'] and not s['layer']" "under reduce motion the panel does not fade"
  mshot preview-reduced
  Q stage release x >/dev/null
  pv_until "not s['running'] and not s['tracking']" "the fade did not land"
  K '{"t":"apply","id":"p7b","ops":[{"reset":"a11y.reduce_motion"},{"reset":"theme.motion"}]}' | grep -q applied || fail "motion P7: reset refused"
  echo "motion P7: under reduce motion the stage runs a fade"

  # P8. the gallery: the profile in effect has its thumbnail (a still of its opening).
  sleep 1
  local prof; prof=$(val theme.motion.profile | tr -d '"')
  mwait_present "profile-thumb:$prof" "P8: the profile in effect ($prof) has no thumbnail"
  Q scrollTo profiles:theme.motion.profile
  mshot preview-gallery
  echo "motion P8: the profile in effect shows its thumbnail"
  Q scroll 0
}
qml_errors() {
  if grep -aE 'ReferenceError|TypeError|is not a function|Cannot assign|Unable to assign|SyntaxError|Expected token|anchors' \
      "$R/settings.log" | sed 's/\x1b\[[0-9;]*m//g' | grep -q .; then
    grep -aE 'ReferenceError|TypeError|is not a function|Cannot assign|Unable to assign|SyntaxError|Expected token|anchors' \
      "$R/settings.log" | sed 's/\x1b\[[0-9;]*m//g' | head -20
    fail "QML errors in the settings log"
  fi
}
# --- W68 (I453; docs/ux/palettes.md "Custom palettes"): the user's own palettes and their editor. -----------------------
# C1 the "Your own" category with no palette (the empty line and the New tile); C2 a hand-written file that does not load
# (greyed, its reason) removed by its Delete, which asks once (keyboard); C3 New palette by keyboard: a name typed, the
# accent's picker opened from its swatch, a hex typed → the sample card and the daemon's theme document wear the draft
# (its note too), nothing on disk; C4 a low-contrast accent shows "you picked X, shown as Y"; C5 keyboard only: a swatch,
# its picker, the square and the hue by arrows, Return confirms → the colour changed; C6 Save → the file, the tile under
# Your own, `theme.colors.palette` names it; Undo goes back, the CLI picks it again; C7 Settings killed with the editor
# open → the draft ends (the saved colours are back); reopened, the palette is still there; C8 Delete → gone, the default
# is in effect; C9 a read-only folder says so. Shots: settings/shots/palettes/. `SETTINGS_PART=palettes` runs only this.
pshot() { sleep 1; mkdir -p "$SHOTS/palettes"; grim -o HEADLESS-1 "$SHOTS/palettes/$1.png"; [ -s "$SHOTS/palettes/$1.png" ]; }
# Types text as the virtual keyboard's tokens (letters, digits, space, `-`, `#`).
ptype() {
  local s=$1 i c
  for ((i = 0; i < ${#s}; i++)); do
    c=${s:i:1}
    case $c in " ") echo space >&3 ;; "-") echo minus >&3 ;; "#") echo numbersign >&3 ;; *) echo "$c" >&3 ;; esac
    sleep 0.08
  done
  sleep 0.3
}
pwait() { for _ in $(seq 60); do [ "$(Q present "$1")" = "${3:-yes}" ] && return 0; sleep 0.1; done; fail "palettes: $2 ($1 present: $(Q present "$1"))"; }
pnotes() { timeout 5 "$BIN/kurashi" --json sub theme --count 0 | python3 -I -c 'import json,sys; d=json.loads(sys.stdin.readline()); d=d.get("v") or d.get("data") or d; print(" ".join(n["text"] for n in d.get("notes", [])))'; }
ptoken_is() { for _ in $(seq 60); do [ "$(mtoken "$1")" = "\"$2\"" ] && return 0; sleep 0.1; done; fail "palettes: $3 ($1 is $(mtoken "$1"), expected $2)"; }
palettes_part() {
  mkeys
  local dir=$XDG_CONFIG_HOME/kurashi/palettes
  rm -rf "$dir"
  K '{"t":"apply","id":"pa0","ops":[{"set":"theme.colors.scheme","value":"dark"},{"reset":"theme.colors.palette"}]}' | grep -q applied \
    || fail "palettes: the scheme was not pinned"
  local pal0; pal0=$(val theme.colors.palette)
  local acc0; acc0=$(mtoken color.accent)
  Q goto appearance
  for _ in $(seq 50); do [ "$(Q current)" = appearance ] && break; sleep 0.2; done
  Q category theme.colors.palette custom
  [[ "$(Q categories theme.colors.palette)" == *inspired,custom* ]] || fail "palettes C1: Your own is not after Inspired ($(Q categories theme.colors.palette))"
  pwait palettes-empty "C1: no empty line"
  pwait palette-new "C1: no New tile"
  Q scrollTo block:theme.colors.palette
  pshot empty
  echo "palettes C1: Your own is listed with no palette: the empty line and the New tile"

  # C2: a broken file, hand-written; the folder's watch lists it.
  mkdir -p "$dir"
  printf 'name = "broken"\n[dark\nsurface = 1\n' > "$dir/broken.toml"
  pwait palette-broken:broken "C2: the broken file is not listed"
  pwait palettes-empty "C2: the empty line stays with a broken file" no
  pshot broken
  Q focusList >/dev/null
  mtab_to palette-delete:broken 300
  mkp return
  for _ in $(seq 25); do [ "$(Q focused)" = palette-delete-confirm:broken ] && break; sleep 0.2; done
  [ "$(Q focused)" = palette-delete-confirm:broken ] || fail "palettes C2: Delete did not ask ($(Q focused))"
  pshot delete-ask
  mkp return
  for _ in $(seq 50); do [ ! -e "$dir/broken.toml" ] && break; sleep 0.1; done
  [ ! -e "$dir/broken.toml" ] || fail "palettes C2: the broken file was not deleted"
  pwait palette-broken:broken "C2: the broken tile stays" no
  echo "palettes C2: a broken file is listed greyed with its reason, and Delete (asked once) removes it"

  # C3: New palette, by keyboard; the name, then the accent by hex.
  Q focusList >/dev/null
  mtab_to palette-new 300
  mkp return
  pwait palette-editor "C3: the editor did not open"
  pwait palette-role:accent "C3: the editor has no accent row"
  for _ in $(seq 25); do [ "$(Q focused)" = Name ] && break; sleep 0.2; done
  [ "$(Q focused)" = Name ] || fail "palettes C3: the name field has no focus ($(Q focused))"
  mkp ctrl+a
  ptype "w68 test"
  pwait "palette-file:w68-test" "C3: the file name does not follow the name"
  mtab_to palette-role:accent 60
  mkp return
  pwait color-picker "C3: the picker did not open"
  for _ in $(seq 25); do [ "$(Q focused)" = picker-square ] && break; sleep 0.2; done
  [ "$(Q focused)" = picker-square ] || fail "palettes C3: the picker's square has no focus ($(Q focused))"
  mtab_to Hex 10
  mkp ctrl+a
  ptype "ff8800"
  mkp return
  pwait "palette-sample-accent:#ff8800" "C3: the sample card does not wear the accent"
  ptoken_is color.accent "#ff8800" "C3: the theme document does not wear the draft"
  [[ "$(pnotes)" == *theme.note.palette_draft* ]] || fail "palettes C3: the theme's notes do not say it is a draft"
  [ ! -e "$dir/w68-test.toml" ] || fail "palettes C3: a draft was written to disk"
  [ "$(val theme.colors.palette)" = "$pal0" ] || fail "palettes C3: the draft changed the config"
  pshot picker
  mtab_to picker-ok 20
  mkp return
  pwait color-picker "C3: OK did not close the picker" no
  [ "$(Q focused)" = palette-role:accent ] || fail "palettes C3: the focus is not back on the swatch ($(Q focused))"
  Q scrollTo palette-editor
  pshot editor
  echo "palettes C3: New palette by keyboard; a typed hex → the sample and the theme document wear the draft, nothing saved"

  # C4: a low-contrast accent: shown as another colour, and why.
  mkp return
  pwait color-picker "C4: the picker did not open again"
  mtab_to Hex 10
  mkp ctrl+a
  ptype "262626"
  mkp return
  pwait palette-moved:accent "C4: no 'shown as' line for a low-contrast accent"
  pshot shown-as
  mtab_to Hex 10
  mkp ctrl+a
  ptype "ff8800"
  mkp return
  pwait palette-moved:accent "C4: the 'shown as' line stays" no
  mtab_to picker-ok 20
  mkp return
  echo "palettes C4: a low-contrast accent says it is shown as another colour, and why"

  # C5: keyboard only — the secondary's swatch, its picker, the square and the hue by arrows, Return.
  local sec0; sec0=$(mtoken color.secondary)
  mtab_to palette-role:secondary 30
  mkp return
  pwait color-picker "C5: the picker did not open"
  for _ in $(seq 25); do [ "$(Q focused)" = picker-square ] && break; sleep 0.2; done
  mkp shift+right shift+right shift+right down
  mkp tab
  [ "$(Q focused)" = picker-hue ] || fail "palettes C5: Tab from the square did not reach the hue ($(Q focused))"
  mkp shift+right shift+right shift+right shift+right right
  mkp return
  pwait color-picker "C5: Return did not confirm" no
  for _ in $(seq 50); do [ "$(mtoken color.secondary)" != "$sec0" ] && break; sleep 0.1; done
  [ "$(mtoken color.secondary)" != "$sec0" ] || fail "palettes C5: the hue moved but the secondary did not change ($sec0)"
  echo "palettes C5: keyboard only: swatch → picker → square and hue by arrows → Return ($sec0 → $(mtoken color.secondary))"

  # C5b: the sides — Light shown, its colours removed (the notice says what light mode uses), added back; a role derived.
  Q focusList >/dev/null
  mtab_to palette-side 300
  mkp right
  pwait palette-remove-side "C5b: Light has no Remove"
  mtab_to palette-remove-side 20
  mkp return
  pwait palette-side-missing "C5b: no notice for a palette without light colours"
  Q scrollTo palette-editor
  pshot side-missing
  Q focusList >/dev/null
  mtab_to palette-add-side 300
  mkp return
  pwait palette-side-missing "C5b: Add light colours did not add them" no
  pwait palette-derive:outline "C5b: the light outline cannot be derived"
  mtab_to palette-derive:outline 60
  mkp return
  pwait palette-provenance:outline:derived "C5b: Derive did not make the outline derived"
  Q focusList >/dev/null
  mtab_to palette-side 300
  mkp left
  pwait palette-provenance:outline:yours "C5b: the dark side lost its outline"
  echo "palettes C5b: Light removed (the notice), added back, its outline derived; Dark unchanged"

  # C6: Save → the file, the tile, the row names it; Undo, and the CLI again.
  mtab_to palette-save 60
  mkp return
  val_is theme.colors.palette '"w68-test"' || fail "palettes C6: Save did not pick the palette ($(val theme.colors.palette))"
  [ -s "$dir/w68-test.toml" ] || fail "palettes C6: no file was written"
  grep -q 'category = "custom"' "$dir/w68-test.toml" || fail "palettes C6: the file is not a custom palette"
  pwait palette-tile:w68-test "C6: no tile under Your own"
  ptoken_is color.accent "#ff8800" "C6: the saved palette is not in effect"
  [[ "$(pnotes)" != *palette_draft* ]] || fail "palettes C6: the draft outlived Save"
  Q scrollTo block:theme.colors.palette
  pshot saved
  Q undo
  val_is theme.colors.palette "$pal0" || fail "palettes C6: Undo did not go back ($(val theme.colors.palette))"
  "$BIN/kurashi" set theme.colors.palette w68-test | grep -q '^applied' || fail "palettes C6: the CLI could not pick it"
  echo "palettes C6: Save wrote $dir/w68-test.toml, picked it, Undo went back"

  # C6b: a name another palette has: the editor names the file it would write instead (w68-test-2.toml), and why.
  Q focusList >/dev/null
  mtab_to palette-new 300
  mkp return
  pwait palette-role:accent "C6b: the editor did not open"
  for _ in $(seq 25); do [ "$(Q focused)" = Name ] && break; sleep 0.2; done
  mkp ctrl+a
  ptype "w68 test"
  pwait palette-file:w68-test-2 "C6b: a taken name does not move to w68-test-2"
  pwait palette-name-note "C6b: the editor does not say why"
  Q scrollTo palette-editor
  pshot name-clash
  mkp escape
  pwait palette-editor "C6b: Escape did not leave the editor" no
  echo "palettes C6b: a taken name is saved as w68-test-2.toml, and the editor says so"

  # C7: Settings killed with the editor open: the draft ends with it; reopened, the palette is there.
  Q focusList >/dev/null
  mtab_to palette-edit:w68-test 300
  mkp return
  pwait palette-role:accent "C7: Edit did not open the editor"
  mtab_to palette-role:accent 60
  mkp return
  pwait color-picker "C7: the picker did not open"
  mtab_to Hex 10
  mkp ctrl+a
  ptype "00ff00"
  mkp return
  ptoken_is color.accent "#00ff00" "C7: the draft is not worn"
  kill -9 "$qs_pid"
  ptoken_is color.accent "#ff8800" "C7: the draft outlived Settings"
  [[ "$(pnotes)" != *palette_draft* ]] || fail "palettes C7: the theme still says draft"
  start_qs theme.colors.palette
  for _ in $(seq 100); do Q current >/dev/null 2>&1 && break; sleep 0.2; done
  for _ in $(seq 50); do [ "$(Q current)" = appearance ] && break; sleep 0.2; done
  sleep 1
  Q category theme.colors.palette custom
  pwait palette-tile:w68-test "C7: reopened, the palette is not listed"
  echo "palettes C7: Settings killed mid-edit → the draft ended; reopened, w68-test is still there"

  # C8: Delete (asked once) → gone; the default is back.
  Q focusList >/dev/null
  mtab_to palette-delete:w68-test 300
  mkp return
  for _ in $(seq 25); do [ "$(Q focused)" = palette-delete-confirm:w68-test ] && break; sleep 0.2; done
  mkp return
  val_is theme.colors.palette "$pal0" || fail "palettes C8: the default is not back ($(val theme.colors.palette))"
  for _ in $(seq 50); do [ ! -e "$dir/w68-test.toml" ] && break; sleep 0.1; done
  [ ! -e "$dir/w68-test.toml" ] || fail "palettes C8: the file is still there"
  pwait palette-tile:w68-test "C8: the tile stays" no
  [ "$(mtoken color.accent)" = "$acc0" ] || fail "palettes C8: the accent is $(mtoken color.accent), not the default's $acc0"
  echo "palettes C8: Delete removed the palette in effect; $pal0 is back"

  # C9: a folder that cannot be written — linked from elsewhere, as Home-Manager links it into the store. (A chmod does not
  # do: the sandbox's user namespace may map the daemon to root, which writes anyway.)
  rm -rf "$dir"
  mkdir -p "$R/managed-palettes"
  ln -s "$R/managed-palettes" "$dir"
  Q category theme.colors.palette kurashi
  Q category theme.colors.palette custom
  pwait palettes-read-only "C9: a read-only folder is not named"
  pshot read-only
  Q focusList >/dev/null
  mtab_to palette-new 300
  mkp return
  pwait palette-editor-read-only "C9: the editor does not say it cannot save"
  Q scrollTo palette-editor
  pshot read-only-editor
  mkp escape
  pwait palette-editor "C9: Escape did not leave the editor" no
  rm -f "$dir"
  echo "palettes C9: a folder linked from elsewhere is read-only, and says so"
  K '{"t":"apply","id":"pa9","ops":[{"reset":"theme.colors.scheme"}]}' | grep -q applied || fail "palettes: the scheme was not reset"
  # The palette's own category open again, as the steps after this one expect it.
  Q category theme.colors.palette kurashi
}
palettes_ja() {
  mkeys
  Q goto appearance
  for _ in $(seq 50); do [ "$(Q current)" = appearance ] && break; sleep 0.2; done
  Q category theme.colors.palette custom
  pwait palette-new "ja: no New tile"
  Q scrollTo block:theme.colors.palette
  pshot ja-empty
  Q focusList >/dev/null
  mtab_to palette-new 300
  mkp return
  pwait palette-role:accent "ja: the editor did not open"
  mtab_to palette-role:accent 60
  mkp return
  pwait color-picker "ja: the picker did not open"
  Q scrollTo palette-editor
  pshot ja-editor
  mkp escape
  mkp escape
  pwait palette-editor "ja: Escape did not leave the editor" no
  Q category theme.colors.palette kurashi
}
# --- W80 (I502, I508; docs/ux/groups.md "Round two"): editing named groups in a zone's list. -----------------------------
# G1 Ctrl+Down on a module groups it with the next (one apply: the record and the zone list); G2 Ctrl+Up on the module after
# the group joins it; G3 Ctrl+Left on a member leaves (it stands after the group); G4 undo puts it back (one step); G5 the
# group's name typed and Accordion switched (the record holds both); G6 a group dropped onto a group asks, Escape keeps
# both, Return merges; G7 Delete on a group row ungroups; G8 a drag with the pointer (wl_pointer draw) of a module onto
# another makes a group, when the window answers `rect` (the lead's hook, CONTRACT-CHANGE); G9 Japanese row names.
# Shots: settings/shots/groups/ (light and dark). SETTINGS_PART=groups runs only this.
gshot() { sleep 1; mkdir -p "$SHOTS/groups"; grim -o HEADLESS-1 "$SHOTS/groups/$1.png"; [ -s "$SHOTS/groups/$1.png" ]; }
gwait() { val_is "$1" "$2" || fail "groups: $3 ($1 is $(val "$1"))"; }
groups_part() {
  mkeys
  K '{"t":"apply","id":"g0","ops":[{"set":"layout.groups","value":[]},{"set":"edges.top.end","value":["volume","keyboard","clock","tray"]},{"set":"edges.top.start","value":["workspaces","recorder"]}]}' \
    | grep -q applied || fail "groups: the seed was refused"
  Q goto layout
  sleep 1
  Q scrollTo "pick:edges.top.end"
  Q focusList >/dev/null
  mtab_to "pickrow:volume"
  gshot list-before
  # G1
  mkp ctrl+down
  gwait layout.groups '[{"accordion":false,"id":"g1","members":"volume,keyboard","name":""}]' "Ctrl+Down did not make a group"
  gwait edges.top.end '["group:g1","clock","tray"]' "Ctrl+Down did not put the group in the zone"
  for _ in $(seq 25); do [ "$(Q focused)" = "groupmember:volume" ] && break; sleep 0.2; done
  [ "$(Q focused)" = "groupmember:volume" ] || fail "groups: the focus did not follow the grouped module ($(Q focused))"
  echo "groups G1: Ctrl+Down grouped volume with keyboard"
  # G2
  Q focusList >/dev/null
  mtab_to "pickrow:clock"
  mkp ctrl+up
  gwait layout.groups '[{"accordion":false,"id":"g1","members":"volume,keyboard,clock","name":""}]' "Ctrl+Up did not join the group"
  gwait edges.top.end '["group:g1","tray"]' "the joined module stayed in the zone"
  echo "groups G2: Ctrl+Up joined clock to the group"
  gshot list-group
  # G3, G4
  Q focusList >/dev/null
  mtab_to "groupmember:keyboard"
  mkp ctrl+left
  gwait layout.groups '[{"accordion":false,"id":"g1","members":"volume,clock","name":""}]' "Ctrl+Left did not leave"
  gwait edges.top.end '["group:g1","keyboard","tray"]' "the member that left does not stand after the group"
  Q undo
  gwait layout.groups '[{"accordion":false,"id":"g1","members":"volume,keyboard,clock","name":""}]' "undo did not restore the member"
  gwait edges.top.end '["group:g1","tray"]' "undo did not restore the zone (one step for both)"
  echo "groups G3/G4: Ctrl+Left left the group; one undo put it back"
  # G5
  Q focusList >/dev/null
  mtab_to "Name of g1"
  mkp t i m e return
  gwait layout.groups '[{"accordion":false,"id":"g1","members":"volume,keyboard,clock","name":"time"}]' "the typed name was not kept"
  mtab_to "groupaccordion:g1"
  mkp space
  gwait layout.groups '[{"accordion":true,"id":"g1","members":"volume,keyboard,clock","name":"time"}]' "Accordion did not switch"
  echo "groups G5: name and Accordion"
  # G6: a second group (tray with nothing next: Ctrl+Up onto the group would join; make one in the start zone instead).
  K '{"t":"apply","id":"g6","ops":[{"set":"layout.groups","value":[{"id":"g1","name":"time","members":"volume,keyboard,clock","accordion":true},{"id":"g2","name":"","members":"tray,recorder","accordion":false}]},{"set":"edges.top.end","value":["group:g1","group:g2"]},{"set":"edges.top.start","value":["workspaces"]}]}' \
    | grep -q applied || fail "groups: the second group was refused"
  Q focusList >/dev/null
  mtab_to "pickrow:group:g2"
  mkp ctrl+up
  for _ in $(seq 25); do [ "$(Q present groupmerge:g1)" = yes ] && break; sleep 0.2; done
  [ "$(Q present groupmerge:g1)" = yes ] || fail "groups: a group onto a group did not ask"
  gshot list-merge-ask
  mkp escape
  for _ in $(seq 25); do [ "$(Q present groupmerge:g1)" = no ] && break; sleep 0.2; done
  [ "$(val edges.top.end)" = '["group:g1","group:g2"]' ] || fail "groups: Escape merged"
  mkp ctrl+up return
  gwait layout.groups '[{"accordion":true,"id":"g1","members":"volume,keyboard,clock,tray,recorder","name":"time"}]' "Return did not merge"
  gwait edges.top.end '["group:g1"]' "the merged group stayed in the zone"
  echo "groups G6: a group onto a group asks; Escape keeps both, Return merges"
  # G7
  Q focusList >/dev/null
  mtab_to "pickrow:group:g1"
  mkp delete
  gwait layout.groups '[]' "Delete did not ungroup"
  gwait edges.top.end '["volume","keyboard","clock","tray","recorder"]' "Ungroup did not put the members back in order"
  echo "groups G7: Delete ungrouped"
  # G8: the pointer (needs the window's `rect` hook).
  r=$(Q rect "pickrow:volume" 2>/dev/null || true)
  if [ "${r#\{}" != "$r" ]; then
    t=$(Q rect "pickrow:clock")
    pts=$(python3 -I -c 'import json,sys; a=json.loads(sys.argv[1]); b=json.loads(sys.argv[2]); print("%d,%d %d,%d %d,%d" % (a["x"]+40, a["y"]+a["h"]/2, a["x"]+60, (a["y"]+b["y"])/2+a["h"]/2, b["x"]+40, b["y"]+b["h"]/2))' "$r" "$t")
    echo "draw $pts" | python3 -I tools/bench/wl_pointer.py --serve
    gwait layout.groups '[{"accordion":false,"id":"g1","members":"volume,clock","name":""}]' "a drag of volume onto clock did not group"
    echo "groups G8: a pointer drag grouped volume with clock"
    Q undo
  else
    # Until the hook (CONTRACT-CHANGE 764): this sandbox's fixed geometry (2560x1440 at scale 1, the zone list scrolled to
    # the top: row 2 Keyboard layout at y 199, row 3 Clock at y 245; the names at x 650).
    Q scrollTo "pick:edges.top.end"
    sleep 1
    echo "draw 650,199 652,205 655,215 655,225 652,235 650,245" | python3 -I tools/bench/wl_pointer.py --serve
    gwait layout.groups '[{"accordion":false,"id":"g1","members":"keyboard,clock","name":""}]' "a pointer drag of Keyboard layout onto Clock did not group"
    gwait edges.top.end '["volume","group:g1","tray","recorder"]' "the drag's group is not where Clock stood"
    echo "groups G8: a pointer drag (fixed coordinates) grouped keyboard with clock"
    Q undo
    gwait edges.top.end '["volume","keyboard","clock","tray","recorder"]' "undo after the drag"
  fi
  # P1/P2: the bar preview (the top edge, every output): Ctrl+Right on a chip groups it with the next; Ctrl+Down on a member
  # takes it out (a group of one stays, the bar draws it plain).
  gwait edges.top.end '["volume","keyboard","clock","tray","recorder"]' "the preview's start state"
  Q focusList >/dev/null
  mtab_to "previewchip:clock" 300
  mkp ctrl+right
  gwait layout.groups '[{"accordion":false,"id":"g1","members":"clock,tray","name":""}]' "preview: Ctrl+Right did not group"
  gwait edges.top.end '["volume","keyboard","group:g1","recorder"]' "preview: the zone does not hold the group"
  Q scrollTo barpreview
  gshot preview-group
  Q focusList >/dev/null
  mtab_to "previewmember:tray" 300
  mkp ctrl+down
  gwait layout.groups '[{"accordion":false,"id":"g1","members":"clock","name":""}]' "preview: Ctrl+Down did not take the member out"
  gwait edges.top.end '["volume","keyboard","group:g1","tray","recorder"]' "preview: the member does not stand after its group"
  echo "groups P1/P2: the preview grouped clock with tray and took tray out again"
  # Shots: a group with an accordion, light and dark.
  K '{"t":"apply","id":"gs","ops":[{"set":"layout.groups","value":[{"id":"g1","name":"time","members":"volume,keyboard,clock","accordion":true}]},{"set":"edges.top.end","value":["group:g1","tray"]}]}' | grep -q applied || fail "groups: shot seed refused"
  Q scrollTo "pickrow:group:g1"
  gshot list-light
  K '{"t":"apply","id":"gd","ops":[{"set":"theme.colors.scheme","value":"dark"}]}' | grep -q applied || fail "groups: dark refused"
  gshot list-dark
  K '{"t":"apply","id":"gl","ops":[{"reset":"theme.colors.scheme"}]}' >/dev/null
}
groups_ja() {
  Q goto layout
  sleep 1
  Q scrollTo "pickrow:group:g1"
  gshot ja-list
}
if [ "${SETTINGS_PART:-}" = groups ]; then
  groups_part
  qml_errors
  exec 3>&-; kbd_pid=""
  kill "$qs_pid" "$daemon_pid" 2>/dev/null || true
  sleep 0.5
  start_daemon ja_JP.UTF-8
  start_qs "" layout
  for _ in $(seq 100); do Q current >/dev/null 2>&1 && break; sleep 0.2; done
  sleep 1.5
  groups_ja
  qml_errors
  echo "ok (groups part, $HOST host): $SHOTS/groups/"; ls "$SHOTS/groups"
  exit 0
fi
if [ "${SETTINGS_PART:-}" = palettes ]; then
  palettes_part
  qml_errors
  exec 3>&-; kbd_pid=""
  kill "$qs_pid" "$daemon_pid" 2>/dev/null || true
  sleep 0.5
  start_daemon ja_JP.UTF-8
  start_qs theme.colors.palette
  for _ in $(seq 100); do Q current >/dev/null 2>&1 && break; sleep 0.2; done
  sleep 1.5
  palettes_ja
  exec 3>&-; kbd_pid=""
  qml_errors
  echo "ok (palettes part, $HOST host): $SHOTS/palettes/"; ls "$SHOTS/palettes"
  exit 0
fi
if [ "${SETTINGS_PART:-}" = motion ]; then
  motion_en
  exec 3>&-; kbd_pid=""
  qml_errors
  kill "$qs_pid" "$daemon_pid" 2>/dev/null || true
  sleep 0.5
  start_daemon ja_JP.UTF-8
  start_qs "" motion
  for _ in $(seq 100); do Q current >/dev/null 2>&1 && break; sleep 0.2; done
  sleep 1.5
  motion_ja
  qml_errors
  echo "ok (motion part, $HOST host): $SHOTS/motion/"; ls "$SHOTS/motion"
  exit 0
fi

# 0. the deep link: the palette row's page opens by itself once the schema is in (the check is the page, the shot shows
#    the row in place; its flash is over after a second).
for _ in $(seq 50); do [ "$(Q current)" = appearance ] && break; sleep 0.2; done
[ "$(Q current)" = appearance ] || fail "deep link: KURASHI_SETTINGS_KEY did not open the palette's page ($(Q current); $(Q dbg))"
echo "deep link: KURASHI_SETTINGS_KEY=theme.colors.palette opened page appearance"
Q goto layout

# 0b. history (K27): the daemon's history is pushed with the config, so Undo is on as soon as Settings opens (the seed
#     above is the only change this daemon has seen). Redo is off: nothing was undone.
for _ in $(seq 50); do [ "$(Q undoState)" = "undo=on,redo=off" ] && break; sleep 0.2; done
[ "$(Q undoState)" = "undo=on,redo=off" ] || fail "history: Undo not on after opening ($(Q undoState))"
shot 0-undo-on-open

# 0c. the host (K63): the one the config names, and a live re-host — the key switched while Settings is open moves it to
#     the other host at once, on the same page and scroll position; switched back, the same again.
[[ "$(Q host)" == "$HOST"* ]] || fail "host: the config names $HOST, the app shows $(Q host)"
other=sheet; [ "$HOST" = sheet ] && other=window
Q goto appearance
sleep 0.5
Q scroll 1200
sleep 0.3
y0=$(Q scrollY)
[ "$y0" -gt 0 ] || fail "re-host: the appearance page did not scroll ($y0)"
rehost() {   # <host to switch to> <apply op>
  K "{\"t\":\"apply\",\"id\":\"rh\",\"ops\":[$2]}" | grep -q applied || fail "re-host: settings.window $1 was refused"
  for _ in $(seq 50); do [[ "$(Q host)" == "$1"* ]] && break; sleep 0.2; done
  [[ "$(Q host)" == "$1"* ]] || fail "re-host: still $(Q host) after settings.window = $1"
  sleep 0.5
  [ "$(Q current)" = appearance ] || fail "re-host to $1: the page changed to $(Q current)"
  [ "$(Q scrollY)" = "$y0" ] || fail "re-host to $1: the scroll position moved from $y0 to $(Q scrollY)"
}
rehost "$other" "{\"set\":\"settings.window\",\"value\":\"$other\"}"
if [ "$HOST" = sheet ]; then rehost sheet '{"set":"settings.window","value":"sheet"}'
else rehost window '{"reset":"settings.window"}'; fi
echo "host: $HOST; re-hosted to $other and back on the appearance page at scroll $y0"
# B42: a wheel notch glides (Qt 6.12 reports a pixelDelta with a notch, which must not read as a touchpad's 1:1), and a
# touchpad's fingers still move the page 1:1.
Q scroll 0; sleep 0.3
timeout 30 python3 -I tools/bench/wl_pointer.py wheel 960 500 -1 0.1; sleep 0.7
[ "$(Q scrollY)" -ge 90 ] || fail "a wheel notch moved the page only $(Q scrollY) px"
echo "wheel: one notch moved the page $(Q scrollY) px"
Q scroll 0; sleep 0.3
timeout 30 python3 -I tools/bench/wl_pointer.py finger 960 500 -60 3; sleep 0.3
[ "$(Q scrollY)" = 60 ] || fail "60 px of touchpad moved the page $(Q scrollY) px"
Q scroll 0
Q goto layout

# 1. a user value: chip "you", with Reset on the same line (bar.height = 40 from config.toml)
shot 1-user-value

# A. Appearance as Style · Look · Palette (W29, K53; docs/ux/looks.md "Settings"). A fresh config: the style is washi.
mkdir -p $SHOTS/appearance
ashot() { sleep 1; grim -o HEADLESS-1 "$SHOTS/appearance/$1.png"; [ -s "$SHOTS/appearance/$1.png" ]; }
ap() { Q appearance | python3 -c 'import json,sys; a=json.loads(sys.stdin.read()); print(a[sys.argv[1]] if isinstance(a[sys.argv[1]], str) else ",".join(a[sys.argv[1]]))' "$1"; }
wait_ap() { for _ in $(seq 50); do [ "$(ap "$1")" = "$2" ] && return 0; sleep 0.2; done; fail "appearance: $1 is $(ap "$1"), expected $2 (theme.style = $(val theme.style) from $(src theme.style))"; }
wait_differs() {   # "" = hidden, else a substring of the line
  for _ in $(seq 50); do
    if [ -z "$1" ]; then [ -z "$(Q differs)" ] && return 0; else [[ "$(Q differs)" == *"$1"* ]] && return 0; fi
    sleep 0.2
  done
  fail "appearance: the differs line is '$(Q differs)', expected '${1:-hidden}'"
}
Q goto appearance
wait_ap style washi
[ "$(ap look)" = washi ] && [ "$(ap palette)" = wa-iro ] || fail "appearance: washi's look and palette are not in effect ($(Q appearance))"
# A1. three blocks in order — Style, Look, Palette — before the detail sections; the light/dark switch sits with the palette.
for _ in $(seq 25); do [[ "$(Q sections)" == block:theme.style,block:theme.look,block:theme.colors.palette,appearance.* ]] && break; sleep 0.2; done
[[ "$(Q sections)" == block:theme.style,block:theme.look,block:theme.colors.palette,appearance.* ]] || fail "appearance: the page does not open with the three blocks ($(Q sections))"
wait_differs ""
[ "$(src theme.colors.palette)" = theme ] || fail "appearance: the palette is not the style's ($(src theme.colors.palette))"
Q scrollTo block:theme.style
ashot washi-page
# A2. categories: only those with packs, the current pack's open; each opened once (style and look).
[ "$(Q categories theme.style)" = "modern,inspired,retro,fiction" ] || fail "appearance: style categories $(Q categories theme.style)"
[ "$(Q openCategory theme.style)" = inspired ] || fail "appearance: washi's category is not open ($(Q openCategory theme.style))"
for row in theme.style theme.look; do
  IFS=, read -ra cats <<< "$(Q categories $row)"
  for c in "${cats[@]}"; do
    Q category "$row" "$c"
    [ "$(Q openCategory $row)" = "$c" ] || fail "appearance: $row did not open $c"
    Q scrollTo "block:$row"
    ashot "${row#theme.}-$c"
  done
done
echo "appearance A1-A2: Style, Look, Palette blocks; categories $(Q categories theme.style) each opened"
# A3. changed from the style: two appearance values of yours (and a contrast, which is not the style's) → the line names
#     them; Reset to Washi takes them away (one undo step: Undo brings them back, Redo removes them again).
K '{"t":"apply","id":"ap1","ops":[{"set":"theme.chrome","value":"keycap"},{"set":"theme.shape.corners","value":"none"},{"set":"theme.colors.contrast","value":"medium"}]}' | grep -q applied || fail "appearance: the user's values were refused"
wait_differs "2 settings differ from Washi: Block style, Corners"
Q scrollTo block:theme.style
ashot differs
Q resetToStyle
wait_differs ""
[ "$(src theme.chrome)" = theme ] || fail "appearance: Reset to Washi kept the user's chrome ($(src theme.chrome))"
[ "$(val theme.colors.contrast)" = '"medium"' ] || fail "appearance: Reset to Washi took the contrast too"
Q undo
wait_differs "Block style"
K '{"t":"redo","id":"rd"}' | grep -q applied || fail "appearance: redo of the reset was refused"
wait_differs ""
echo "appearance A3: the differs line came with chrome and corners, Reset to Washi took it away (undo, redo)"
# A4. a style card: earlier appearance values of yours are gone, the contrast stays; its category opens.
K '{"t":"apply","id":"ap2","ops":[{"set":"theme.chrome","value":"soft"}]}' | grep -q applied || fail "appearance: chrome refused"
wait_differs "Block style"
Q pick theme.style '"sekai"'
wait_ap style sekai
[ "$(src theme.chrome)" != user ] || fail "appearance: applying sekai kept the user's chrome"
[ "$(val theme.colors.contrast)" = '"medium"' ] || fail "appearance: applying sekai reset the contrast"
wait_differs ""
Q scrollTo block:theme.style
ashot sekai-page
Q pick theme.style '"win95"'
wait_ap style win95
[ "$(Q openCategory theme.style)" = retro ] || fail "appearance: win95's category is not open ($(Q openCategory theme.style))"
Q scrollTo block:theme.style
ashot win95-page
# A5. a look over the style: theme.look is yours, the style's palette stays; the line names the look.
Q pick theme.look '"sekai"'
wait_ap look sekai
[ "$(src theme.look)" = user ] || fail "appearance: the look picked is not the user's ($(src theme.look))"
[ "$(ap palette)" = win95 ] && [ "$(src theme.colors.palette)" = theme ] || fail "appearance: the style's palette did not stay ($(ap palette), $(src theme.colors.palette))"
wait_differs "1 setting differs from Win95: Look"
Q scrollTo block:theme.style
ashot look-over-style
# A6. light or dark follows a style (K55): dark set by you, applying the style again sets the style's light.
K '{"t":"apply","id":"ap3","ops":[{"set":"theme.colors.scheme","value":"dark"}]}' | grep -q applied || fail "appearance: dark refused"
Q resetToStyle
wait_differs ""
[ "$(val theme.colors.scheme)" = '"light"' ] && [ "$(src theme.colors.scheme)" = theme ] || fail "appearance: the style did not take light or dark over ($(val theme.colors.scheme), $(src theme.colors.scheme))"
Q scrollTo block:theme.colors.palette
ashot palette-dark
echo "appearance A4-A6: sekai and win95 applied by card (chrome reset, contrast kept), a look over the style, the style's light"
# A7. None (your own): only the style changes. Back to the baseline the steps below expect (no style, defaults).
Q pick theme.style '"none"'
wait_ap style none
K '{"t":"apply","id":"ap4","ops":[{"reset":"theme.colors.scheme"},{"reset":"theme.colors.contrast"}]}' | grep -q applied || fail "appearance: baseline reset refused"
wait_ap look kanso
Q goto layout

# 2. inert rows with reasons and their links: a11y override + the enforced (forced) blur value (Advanced on)
K '{"t":"apply","id":"a1","ops":[{"set":"a11y.reduce_transparency","value":true}]}' | grep -q applied || fail "a11y override not applied"
Q goto appearance
Q advanced true
shot 2-inert-reasons

# 2b. Nix-forced rows (managed.toml): search names the Nix option path in the chip, and the row says it is set by Nix
Q find density
shot 2b-nix-forced
[ "$(src theme.density)" = forced ] || [ "$(src theme.density)" = nix ] || fail "theme.density is not forced by Nix: $(src theme.density)"

# 2c. the search with nothing found names what it searched
Q find zzzz
shot 2c-empty-search
Q find ""
Q goto layout

# 3. a rejected value, shown inline under its row (goes through the same path as the controls)
Q set bar.height 500
shot 3-rejected

# 4. profiles: the header of the selected profile counts the differences (Show / Save / Revert), and the diff lists what
#    Nix holds (density): "not applied: set by Nix"
Q preview roomy
shot 4-profiles-preview

# 5. search: "blur" matches keys, labels and help on every page; each hit shows page › section › label
Q find blur
shot 5-search
Q find ""

# 6. Mods page: available (detected only, Load), then loaded and off, then on; the folder without mod.toml is refused
Q goto @mods
shot 6-mods-available
Q modLoad demo-blur
for _ in $(seq 20); do [ "$(Q navOrder | tr ',' '\n' | grep -c demo-blur)" -ge 1 ] && break; sleep 0.2; done
shot 6a-mods-loaded-off
Q mod demo-blur true
# The enable is answered once the mod runs; any change that goes through clears the refusal lines (B8), so the refused
# enable is sent after that answer, not raced against it.
for _ in $(seq 25); do [[ "$(K '{"t":"cfg.get","id":"m0","key":"mods.enabled"}')" == *demo-blur* ]] && break; sleep 0.2; done
for _ in $(seq 50); do [ "$(Q unanswered)" = 0 ] && break; sleep 0.2; done
[ "$(Q unanswered)" = 0 ] || fail "mods: the enable of demo-blur was not answered"
Q mod broken-demo true
for _ in $(seq 25); do [ -n "$(Q modRefusal broken-demo)" ] && break; sleep 0.2; done
shot 6-mods
[ -n "$(Q modRefusal broken-demo)" ] || fail "mods: the refusal under broken-demo is not shown"

# 7. a mod's page (K25, UX brief settings 5): on/off first, running line, capabilities and cost, "Adds" with its link
Q mod media true
Q goto mods.media
shot 7-mod-page
# 7b. B8: a change that went through elsewhere (the Media enable above) takes broken-demo's refusal line away
Q goto @mods
for _ in $(seq 15); do [ -z "$(Q modRefusal broken-demo)" ] && break; sleep 0.2; done
[ -z "$(Q modRefusal broken-demo)" ] || fail "mods: refusal survived a change elsewhere: $(Q modRefusal broken-demo)"
shot 7b-mods-after-change
# 7c. I592: a mod that is switched on and waits for a use it requires says for what, with the use's name.
enabled_has() { [[ "$(K '{"t":"cfg.get","id":"m1","key":"mods.enabled"}')" == *"\"$1\""* ]]; }
Q modLoad viewer
for _ in $(seq 20); do [ "$(Q navOrder | tr ',' '\n' | grep -c viewer)" -ge 1 ] && break; sleep 0.2; done
Q mod viewer true
for _ in $(seq 25); do [[ "$(Q modWaits viewer)" == *doc:mod.giver* ]] && break; sleep 0.2; done
[[ "$(Q modWaits viewer)" == *doc:mod.giver* ]] || fail "mods: the row of a waiting mod does not name the use it waits for (\"$(Q modWaits viewer)\")"
# 7d. I593: the switch of a mod with a program of its own asks first; Keep off leaves it off, Switch on enables it.
Q modLoad tea
for _ in $(seq 20); do [ "$(Q navOrder | tr ',' '\n' | grep -c tea)" -ge 1 ] && break; sleep 0.2; done
Q modWish tea true
[ "$(Q modAsking)" = tea ] || fail "mods: the switch of a mod with a program did not ask (asking \"$(Q modAsking)\")"
shot 7d-mods-program-ask
Q modAnswer false
sleep 0.6
[ -z "$(Q modAsking)" ] || fail "mods: Keep off left the question open"
enabled_has tea && fail "mods: Keep off enabled the mod"
Q modWish tea true
Q modAnswer true
for _ in $(seq 25); do enabled_has tea && break; sleep 0.2; done
enabled_has tea || fail "mods: Switch on did not enable the mod with a program"
shot 7d-mods-waits-and-program
# Both leave again, so the rest of the run sees the mods it always saw.
Q mod tea false
Q mod viewer false
for _ in $(seq 25); do enabled_has tea || enabled_has viewer || break; sleep 0.2; done
Q modUnload tea
Q modUnload viewer
for _ in $(seq 50); do [ "$(Q unanswered)" = 0 ] && break; sleep 0.2; done
echo "ok: mods: a waiting mod names its use; a mod with a program asks before it goes on"

# --- keyboard only from here: one virtual keyboard for the whole run (a keyboard that goes away drops focus) ----
rm -f "$R/keys.fifo"   # a run stopped early leaves its fifo in the sandbox dir
mkfifo "$R/keys.fifo"
python3 -I tools/bench/wl_keys.py --serve < "$R/keys.fifo" & kbd_pid=$!; pids+=("$kbd_pid")
exec 3> "$R/keys.fifo"
. "$ROOT/tools/testkit/pace.sh"
kp() { for k in "$@"; do echo "$k" >&3; tl_sleep 0.3; done; }
# Tab until the focused control is the name given (objectName, else accessible name), at most $2 presses (default 80).
tab_to() {
  local want=$1 max=${2:-80}
  for _ in $(seq "$max"); do
    [ "$(Q focused)" = "$want" ] && return 0
    echo tab >&3; tl_sleep 0.25
  done
  [ "$(Q focused)" = "$want" ] && return 0   # reached on the last press
  fail "keyboard: Tab never reached $want ($(Q focused))"
}
# Waits (up to 5 s) for the focus to land on the name given: a move or a save changes the rows first, and the focus follows
# that change a moment later.
focus_on() {
  local want=$1
  for _ in $(seq 25); do [ "$(Q focused)" = "$want" ] && return 0; sleep 0.2; done
  return 1
}

# K1. Tab walks the window's focus order to the layout's "screen frame" switch; Space flips it. The daemon confirms the
#     flip, and the shot shows the focus ring on that switch (outside the track, not on the ON fill).
Q goto layout
Q focusList >/dev/null
# The screen's strips, radio group and selectors, and the top edge's rows come first now (W44): a longer walk.
tab_to "toggle:layout.frame.enabled" 200
[ "$(val layout.frame.enabled)" = false ] || fail "keyboard: layout.frame.enabled not off before the test"
kp space
[ "$(val layout.frame.enabled)" = true ] || fail "keyboard: Space did not flip layout.frame.enabled"
shot 8-keyboard-focus
echo "keyboard K1: Tab to toggle:layout.frame.enabled, Space flipped it (the frame's rows are no longer inert)"

# K2. the sidebar, keyboard only: Tab to the Layout entry, then Return opens each page in turn from there (every page,
#     mods included; W102: the Look group stands above it; the mods follow in their group)
Q goto layout
Q focusList >/dev/null
tab_to "Bars and layout"
IFS=, read -ra all <<< "$(Q navOrder)"
nav=()
for id in "${all[@]}"; do [ "$id" = layout ] || [ ${#nav[@]} -gt 0 ] && nav+=("$id"); done
for id in "${nav[@]}"; do
  kp return
  [ "$(Q current)" = "$id" ] || fail "keyboard K2: Return on the sidebar did not open $id ($(Q current))"
  kp tab
  # The open page's sections are tab stops under its entry (I464): walk past them to the next page's entry.
  for _ in $(seq 40); do [[ "$(Q focused)" == sub:* ]] || break; echo tab >&3; sleep 0.25; done
done
echo "keyboard K2: every sidebar page opened with Tab and Return (${#nav[@]} entries)"

# S1–S3 (I479, docs/ux/settings-sections.md). S1: a page's sections are not listed until its arrow says so (Right on
# the open page; Left folds them away); nothing is remembered: another page starts closed.
Q goto appearance; sleep 0.5
[ "$(Q navOpen)" = false ] || fail "sections S1: the sections are listed on a page that was only just opened"
Q focusList >/dev/null
tab_to "Appearance"
kp right
[ "$(Q navOpen)" = true ] || fail "sections S1: Right on the open page did not list its sections"
kp tab
[[ "$(Q focused)" == sub:* ]] || fail "sections S1: Tab from the open page did not go to its first section ($(Q focused))"
first_sub=$(Q focused)
kp return
[ "$(Q soloSection)" = "${first_sub#sub:}" ] || fail "sections S1: Return on a section did not show it alone ($(Q soloSection))"
echo "sections S1: Right lists the open page's sections, Tab reaches them, Return shows one alone (${first_sub#sub:})"
# S2: scroll resistance: one notch against the section's end shows the hint and keeps the section; going on opens the
# whole page.
# (a section longer than the view scrolls to its end first: single notches until one pushes)
for _ in $(seq 40); do
  timeout 30 python3 -I tools/bench/wl_pointer.py wheel 960 500 -1 0.1
  [ "$(Q sectionPush)" -gt 0 ] && break
done
[ -n "$(Q soloSection)" ] || fail "sections S2: a notch against the section's end did not push (push $(Q sectionPush), section '$(Q soloSection)', scroll $(Q scrollY))"
shot sections-push
timeout 30 python3 -I tools/bench/wl_pointer.py wheel 960 500 -4 0.08; sleep 0.6
[ -z "$(Q soloSection)" ] || fail "sections S2: scrolling on did not open the whole page (still '$(Q soloSection)', push $(Q sectionPush))"
[ "$(Q navOpen)" = true ] || fail "sections S2: the sections' list closed when the page opened"
echo "sections S2: a notch pushes against a lone section's end, scrolling on opens the whole page"
# S3: Left on the page folds the list away; another page starts closed; the sidebar's list reports its scroll.
Q focusList >/dev/null
tab_to "Appearance"
kp left
[ "$(Q navOpen)" = false ] || fail "sections S3: Left on the open page did not fold its sections away"
Q goto motion; sleep 0.4
[ "$(Q navOpen)" = false ] || fail "sections S3: another page starts with its sections listed"
[[ "$(Q navScroll)" == */* ]] || fail "sections S3: the sidebar's list is not a scrolling one ($(Q navScroll))"
echo "sections S3: Left folds the list away, another page starts closed, the sidebar scrolls ($(Q navScroll))"
Q goto layout

# K3. the palette as preview cards (K45, I104; it was a dropdown): one Tab stop, the chosen card; Down previews the next
#     palette, Return keeps it (one change)
Q goto appearance
Q focusList >/dev/null
tab_to "cards:theme.colors.palette"
kp down
[ "$(Q previewState)" = 'theme.colors.palette="kanso"' ] || fail "palette cards: Down did not preview kanso ($(Q previewState))"
kp return
[ "$(val theme.colors.palette)" = '"kanso"' ] || fail "palette cards: Return did not keep kanso ($(val theme.colors.palette))"
# (Return keeps a busy preview: the session closes when the daemon answers the apply — wait for that, W55.)
for _ in $(seq 30); do [ "$(Q previewState)" = none ] && break; sleep 0.1; done
[ "$(Q previewState)" = none ] || fail "palette cards: the preview is still open after Return"
shot 14-palette-keyboard
echo "keyboard K3: palette cards Down (preview), Return (kept): kanso"

# K3b. the category chips (W29): one Tab stop (the open chip), Right moves to the next, Return opens it, Tab goes on into
#      its cards; an arrow in the style cards moves the focus only (applying a style resets settings: it is never a preview).
Q goto appearance
Q focusList >/dev/null
tab_to "category:modern"
kp right return
[ "$(Q openCategory theme.style)" = inspired ] || fail "chips: Right and Return did not open inspired ($(Q openCategory theme.style))"
kp tab
[ "$(Q focused)" = "cards:theme.style" ] || fail "chips: Tab did not go into the cards ($(Q focused))"
kp right
[ "$(val theme.style)" = '"none"' ] || fail "chips: an arrow in the style cards applied a style ($(val theme.style))"
[ "$(Q previewState)" = none ] || fail "chips: an arrow in the style cards opened a preview"
echo "keyboard K3b: chips Right+Return opened inspired, Tab into its cards, an arrow there changed nothing"

# K4. the scheme's pills (K55: auto, wallpaper, dark, light): Right previews wallpaper (shot: Keep and Put back shown),
#     then Esc (the same path as the IPC hook putBack) puts auto back, and Redo stays off: the cancelled preview is not a
#     redo step.
tab_to "Follow the system"   # the first pill (auto), named by its label
kp right
[ "$(Q previewState)" = 'theme.colors.scheme="wallpaper"' ] || fail "preview: Right did not preview wallpaper ($(Q previewState))"
[ "$(val theme.colors.scheme)" = '"wallpaper"' ] || fail "preview: the shell does not show the previewed scheme"
shot 20-preview-scheme
Q putBack
[ "$(Q previewState)" = none ] || fail "preview: Put back did not end the preview"
[ "$(val theme.colors.scheme)" = '"auto"' ] || fail "preview: Put back did not restore auto ($(val theme.colors.scheme))"
[ "$(Q undoState)" = "undo=on,redo=off" ] || fail "preview: after Put back, Redo must be off ($(Q undoState))"
echo "keyboard K4: Right previewed wallpaper; Put back restored auto; Redo stayed off"

# K5. a preview moved several times and kept is ONE undo step: Undo takes back the scheme only, and the step before
#     (the frame switched on in K1) stays.
kp right left right return
# The kept step may still be on its way to the daemon (each move is a round trip; a loaded machine takes a moment).
for _ in $(seq 25); do [ "$(val theme.colors.scheme)" = '"dark"' ] && [ "$(Q previewState)" = none ] && break; sleep 0.2; done
[ "$(val theme.colors.scheme)" = '"dark"' ] || fail "preview: the kept scheme is not dark ($(val theme.colors.scheme))"
Q undo
[ "$(val theme.colors.scheme)" = '"auto"' ] || fail "preview: one Undo did not take back the whole preview ($(val theme.colors.scheme))"
[ "$(val layout.frame.enabled)" = true ] || fail "preview: Undo took back more than the preview (layout.frame.enabled)"
echo "keyboard K5: a moved-and-kept preview is one undo step"

# K6. the dropdown without preview: a letter opens it on the matching offer (type-ahead), nothing changes until Return
Q goto island
Q focusList >/dev/null
tab_to "select:island.main.default"
kp m
[ "$(val island.main.default)" = '"clock"' ] || fail "dropdown: type-ahead changed the value before Return"
kp return
[ "$(val island.main.default)" = '"media"' ] || fail "dropdown: Return did not pick the type-ahead offer ($(val island.main.default))"
kp return up return
[ "$(val island.main.default)" = '"clock"' ] || fail "dropdown: Up and Return did not restore clock ($(val island.main.default))"
echo "keyboard K6: type-ahead highlights, Return picks"

# K7. the pick list (vertical, UX brief settings 6): Tab into the first row, Tab to its move-down button, Return moves
#     it; focus follows the moved row, so Tab and Return move it back up.
Q goto island
Q focusList >/dev/null
tab_to "pickrow:clock"
kp tab return
val_is island.main.faces '["media","clock","notifications"]' || fail "pick list: move down did not reorder ($(val island.main.faces))"
kp tab return
val_is island.main.faces '["clock","media","notifications"]' || fail "pick list: moving back up did not reorder ($(val island.main.faces))"
echo "keyboard K7: pick list moved a row down and back up with its buttons"
shot 16-island-pick-list

# K7b. the same pick list by the keyboard's move keys (W18, I81): Alt+Down moves the focused row below the next one, and
#      Alt+Up moves it back. The focus stays on the row.
Q goto island
Q focusList >/dev/null
tab_to "pickrow:clock"
kp alt+down
for _ in $(seq 20); do [ "$(val island.main.faces)" = '["media","clock","notifications"]' ] && break; sleep 0.2; done
[ "$(val island.main.faces)" = '["media","clock","notifications"]' ] || fail "pick list: Alt+Down did not move the row ($(val island.main.faces))"
focus_on "pickrow:clock" || fail "pick list: the focus did not follow the moved row ($(Q focused))"
kp alt+up
for _ in $(seq 20); do [ "$(val island.main.faces)" = '["clock","media","notifications"]' ] && break; sleep 0.2; done
[ "$(val island.main.faces)" = '["clock","media","notifications"]' ] || fail "pick list: Alt+Up did not move the row back ($(val island.main.faces))"
echo "keyboard K7b: Alt+Down and Alt+Up moved the first pick-list row down and back up"

# K8. Reset with its diff (UX brief settings 2): on the palette row (kanso, set by K3), Reset plans the change and lists
#     it; focus lands on Confirm reset; Return makes it one change.
Q goto appearance
Q focusList >/dev/null
tab_to "reset:theme.colors.palette"
kp return
shot 17b-reset-confirm
kp return
[ "$(src theme.colors.palette)" = default ] || fail "reset: confirming did not reset the palette ($(src theme.colors.palette))"
echo "keyboard K8: Reset showed the diff, Confirm reset went back to default"

# K9. invalid input (UX brief settings, States): an action binding typed as "foo" is refused; the text stays as typed
#     and the refusal shows under the row.
Q advanced true
Q goto island
Q focusList >/dev/null
tab_to "Left click"
# The field holds the binding it had: clear it with Backspace, then type text the daemon refuses. An action id is lowercase
# segments joined by dots (docs/ux/settings.md; registry.rs), so a space is refused; "foo" alone is a valid id.
for _ in $(seq 30); do echo backspace >&3; sleep 0.1; done
kp f o o space b a r
# Leaving the field commits what is typed (Enter does too; the harness lost an Enter that followed a space, so Tab is used).
kp tab
sleep 0.5
[ "$(val island.main.input.left)" = '"island.expand"' ] || fail "invalid input: the daemon kept a refused binding ($(val island.main.input.left))"
[ -n "$(Q rowError island.main.input.left)" ] || fail "invalid input: the row shows no refusal"
shot 22-invalid-input
echo "keyboard K9: 'foo bar' typed into Left click was refused and stays as typed"
Q advanced false

# K10. a slider previews too (UX brief, settings 3): Right moves the radius one step, shown but not kept; Put back
#      returns the value the preview started from.
Q goto appearance
Q advanced true
Q focusList >/dev/null
# (200: session 26 put the colour rows — extraction, controls, app icons, chrome fill, the gradient — before it)
tab_to "slider:theme.shape.radius" 200
radius0=$(val theme.shape.radius)
kp right
[[ "$(Q previewState)" == theme.shape.radius=* ]] || fail "radius: Right did not preview ($(Q previewState))"
shot_now 20b-preview-radius
Q putBack
val_is theme.shape.radius "$radius0" || fail "radius: Put back did not restore $radius0 ($(val theme.shape.radius))"
echo "keyboard K10: Right previewed the radius; Put back restored $radius0"

# K11. the font chain previews too: Delete on a family is a preview (Keep or Put back); Put back restores the chain.
fonts0=$(val theme.typography.family)
first=$(printf '%s' "$fonts0" | python3 -c 'import json,sys; print(json.load(sys.stdin)[0])')
Q goto fonts
Q focusList >/dev/null
tab_to "Remove $first" 200   # past "Apps that follow" (25 apps) and its switches
kp delete
[[ "$(Q previewState)" == theme.typography.family=* ]] || fail "font: Delete did not preview ($(Q previewState))"
shot_now 20c-preview-font
Q putBack
val_is theme.typography.family "$fonts0" || fail "font: Put back did not restore the chain ($(val theme.typography.family))"
echo "keyboard K11: Delete on a font family previewed the chain; Put back restored it"

# K12. Settings › Fonts (K93): the mix's comparison on top; it draws nothing at rest.
Q goto fonts
for _ in $(seq 50); do [ "$(Q present font-mix-preview)" = yes ] && break; sleep 0.1; done
[ "$(Q present font-mix-preview)" = yes ] || fail "fonts: no comparison on the page"
sleep 1; f1=$(Q frames); sleep 3; f2=$(Q frames)
[ "$f1" = "$f2" ] || fail "fonts: the page drew $((f2 - f1)) frames in 3 s at rest"
echo "keyboard K12: Fonts has its comparison, 0 frames at rest"

# K12. search by keyboard (UX brief, settings 4): typing starts the search, Return lands on the first hit, and the row
#      flashes; the shot is taken at once, inside the flash.
Q goto layout
Q focusList >/dev/null
kp p a l e t t e return
[ "$(Q current)" = appearance ] || fail "search: Return on 'palette' did not land on its page ($(Q current))"
[ "$(Q focused)" = "cards:theme.colors.palette" ] || fail "search: the keyboard focus did not land on the row's control ($(Q focused))"
shot_now 5b-search-lands
echo "keyboard K12: typed 'palette' (the Style and Look name palettes in their help: the row named so wins), Return landed on the row (appearance)"

# K13. a provenance chip with focus shows every layer that sets its key (cfg.why); the Nix layer names its option path
#      (UX brief, settings 1). theme.density is forced by Nix (managed.toml).
Q goto appearance
Q focusList >/dev/null
tab_to "chip:theme.density" 400   # past "Apps that follow" and its switches, and the materials and chrome rows of session 27
shot 23-chip-stack
echo "keyboard K13: the Nix chip of theme.density shows its layers on focus"

# K14. Reset with its diff in the Changed view (UX brief, settings 2): the plan lists what would change; Cancel drops it
#      and changes nothing; a second plan and its confirm make the one change.
Q goto @changed
Q focusList >/dev/null
tab_to "reset:a11y.reduce_transparency" 120
kp return
tab_to "confirm:a11y.reduce_transparency" 4
shot 17d-changed-reset-plan
tab_to "cancel:a11y.reduce_transparency" 4
kp return
[ "$(val a11y.reduce_transparency)" = true ] || fail "changed: Cancel changed the value ($(val a11y.reduce_transparency))"
tab_to "reset:a11y.reduce_transparency" 4
kp return
tab_to "confirm:a11y.reduce_transparency" 4
kp return
[ "$(src a11y.reduce_transparency)" = default ] || fail "changed: confirm did not reset ($(src a11y.reduce_transparency))"
echo "keyboard K14: Changed view: Reset showed the diff, Cancel changed nothing, the confirm reset the key"

# K15. a switch that the daemon answers keeps the keyboard focus: the mods document changes, the row is updated in place.
Q goto @mods
Q focusList >/dev/null
tab_to "mod:demo-blur" 120
before=$(K '{"t":"cfg.get","id":"m2","key":"mods.enabled"}')
kp space
sleep 1
[ "$(Q focused)" = "mod:demo-blur" ] || fail "mods: focus left the switch after Space ($(Q focused))"
[[ "$(K '{"t":"cfg.get","id":"m2","key":"mods.enabled"}')" != "$before" ]] || fail "mods: Space did not change mods.enabled"
kp space
echo "keyboard K15: Space on the demo-blur switch changed it and the focus stayed on the switch"

# --- states by IPC (the same paths as the controls) ------------------------------------------------------------------
# 10. undo from the header (the same click as the button): the step is undone and Redo turns on
Q undo
for _ in $(seq 50); do [ "$(Q undoState)" = "undo=on,redo=on" ] && break; sleep 0.2; done
[ "$(Q undoState)" = "undo=on,redo=on" ] || fail "history: after Undo, expected undo=on,redo=on ($(Q undoState))"
shot 10-undo-redo

# 10b. undo after a change made from the CLI: the header's Undo follows config.history at once
"$BIN/kurashi" set bar.height 44 | grep -q '^applied' || fail "cli: set bar.height was not applied"
for _ in $(seq 50); do [ "$(Q undoState)" = "undo=on,redo=off" ] && break; sleep 0.2; done
[ "$(Q undoState)" = "undo=on,redo=off" ] || fail "history: CLI change not followed ($(Q undoState))"
Q goto layout
shot 10b-cli-change

# 11. mod pages (K25): media is loaded and off (nothing is on by default — K33 —, demo-blur on from step 6). The sidebar
#     places each mod page among the core pages by name; navOrder lists the entries the window built.
Q mod media false
for _ in $(seq 50); do [[ "$(K '{"t":"cfg.get","id":"m1","key":"mods.enabled"}')" != *media* ]] && break; sleep 0.2; done
[[ "$(K '{"t":"cfg.get","id":"m1","key":"mods.enabled"}')" != *media* ]] || fail "mods: media is still on after mod.disable"
# W59.0 added the motion page (K83); media sorts before it by name.
# W102: the core pages in their groups (the schema's catalogue), then Manage mods and the mods' pages by name.
want="appearance,effects,fonts,motion,layout,island,quick,sidebar,dock,desktop,launcher,notifications,windows,power,accessibility,keys,@mods,mods.demo-blur,mods.media,@changed,@profiles"
for _ in $(seq 50); do [ "$(Q navOrder)" = "$want" ] && break; sleep 0.2; done
[ "$(Q navOrder)" = "$want" ] || fail "sidebar: order is $(Q navOrder), expected $want"
Q goto layout
shot 11-sidebar-mods

# 12. a mod's page (K25): its switch (off), the running line, and its settings, each with the reason they are not in effect
Q goto mods.media
shot 12-media-page

# 13. the Mods page: Load on the available rows, Remove from Settings and the switch on the loaded ones, the refusal and the
#     errors of the invalid one.
Q goto @mods
shot 13-mods-page

# 13b. the Changed view (UX brief settings 2): what differs from the defaults, by page, with the layer named
Q goto @changed
shot 17-changed-view

# 13c. a profile load: the profile names its settings (chip "roomy profile"), and Nix holds density. Before the load the user
#      sets density too: Nix enforces it, so the value is inert, and the load keeps it (K36); the Changed view lists it as held
#      back, with "Not in effect" and the value in effect (I64 (3)).
K '{"t":"apply","id":"hb1","ops":[{"set":"theme.density","value":"compact"}]}' | grep -q applied || fail "held: the user's density was refused"
K '{"t":"act","id":"pl","action":"profile.load","args":{"name":"roomy"}}' | grep -q '"done"' || fail "profile.load failed"
for _ in $(seq 50); do [ "$(src a11y.large_text)" = "forced" ] || [ "$(src a11y.large_text)" = "profile" ] && break; sleep 0.2; done
# The overlay (B13, UX brief settings 6): roomy does not name the history size, so the user's 210 survives the load.
[ "$(val notifications.history_max)" = 210 ] || fail "overlay: the user's history size did not survive a profile that does not set it ($(val notifications.history_max))"
[ "$(src theme.density)" = forced ] || [ "$(src theme.density)" = nix ] || fail "held: Nix does not hold density ($(src theme.density))"
for _ in $(seq 50); do [ "$(Q held theme.density)" = '"compact"' ] && break; sleep 0.2; done
[ "$(Q held theme.density)" = '"compact"' ] || fail "held: the Changed view does not hold the user's compact back ($(Q held theme.density))"
Q goto @changed
shot 17c-profile-source

# 13d. the review of a load after the user changed a key the profile sets: the user's value is replaced ("your change
#      replaced"), the changes the profile does not name stay (kept), and Nix holds density back (not applied).
Q set theme.shape.radius 14
Q preview roomy
pv=$(K '{"t":"act","id":"pv","action":"profile.preview","args":{"name":"roomy"}}')
echo "$pv" | python3 -c 'import json,sys
m = json.loads(sys.stdin.readline()); d = m["data"]
r = [e for e in d["diff"] if e["key"] == "theme.shape.radius"]
assert r and r[0]["before"]["source"]["kind"] == "user", r
assert d["kept_user"] >= 2, d
assert any(h["key"] == "theme.density" for h in d["not_applied"]), d' || fail "overlay: the review does not replace the user value or keep the others: $pv"
shot 4b-profile-overlay
echo "overlay B13: the review replaces radius (your change), keeps the other changes, and holds density back"

# 13d2. I64 (2): a value of yours that the profile sets to the same value (large_text: roomy turns it on). The review marks it
#       as the same value, listed under "Same value, now set by this profile" with the neutral "Now from this profile" chip,
#       and not as a change that replaces yours.
K '{"t":"apply","id":"sv1","ops":[{"set":"a11y.large_text","value":true}]}' | grep -q applied || fail "same value: large_text was not set by the user"
Q preview roomy
pv2=$(K '{"t":"act","id":"pv2","action":"profile.preview","args":{"name":"roomy"}}')
echo "$pv2" | python3 -c 'import json,sys
m = json.loads(sys.stdin.readline()); d = m["data"]
r = [e for e in d["diff"] if e["key"] == "a11y.large_text"]
assert r and r[0].get("same_value") is True and r[0]["before"]["source"]["kind"] == "user", r' || fail "same value: the review does not mark large_text as the same value: $pv2"
shot 4c-profile-same-value
K '{"t":"apply","id":"sv2","ops":[{"reset":"a11y.large_text"}]}' | grep -q applied || fail "same value: the user's large_text was not removed"
echo "I64 (2): the review marks the user's large_text as the same value, shown with Now from this profile"

# 14b. a value the daemon keeps but no offer names (I9, K21): the dropdown shows the value as it is, the row says it has
#      no effect, and the row stays editable. Set through the same path as the controls.
Q goto appearance
Q set theme.colors.palette '"from-a-mod"'
for _ in $(seq 50); do
  case "$(K '{"t":"cfg.get","id":"k3","key":"theme.colors.palette"}')" in *from-a-mod*) break ;; esac
  sleep 0.2
done
case "$(K '{"t":"cfg.get","id":"k3","key":"theme.colors.palette"}')" in *from-a-mod*) ;; *) fail "dropdown: from-a-mod was not kept";; esac
shot 18-palette-unavailable
Q set theme.colors.palette '"wa-iro"'

# 15. the palette's offers (preview cards now, K45/I104; the dropdown they replaced has no open state): every offer, the
#     chosen one ticked and framed. The dropdown's open state is 15c's.
Q jump theme.colors.palette
shot 15-palette-dropdown

# 15c. an offer that is not available now: the island's default face offers the Media face while its mod is off, greyed
#      with its reason (the daemon says which). Return picks the highlighted offer, the value in effect: nothing changes.
Q goto island
Q openChoice island.main.default
shot 15c-dropdown-greyed-offer
kp return
[ "$(val island.main.default)" = '"clock"' ] || fail "dropdown: Return on the highlighted offer changed the default face ($(val island.main.default))"

# 15b. the restart line (UX brief, States: "restart pending"): a restart-flagged key saved, not in effect until the shell
#      restarts; the value goes back afterwards.
Q goto notifications
Q set notifications.server false
shot 21-restart-pending
Q set notifications.server true

# 15c. the empty and the searched-by-value states are above; the search that lands on the row and flashes it (step 5)
#      is the blur shot. Done with search.

# 19. a mod without settings (demo-blur, loaded and on): its page has the switch and the running line, and says there is
#     nothing to configure instead of "No settings match".
Q goto mods.demo-blur
shot 19-mod-no-settings

# 19b. a mod removed from disk while it is on (UX brief, States: "removed while on"): the page shows what the daemon
#      now reports, and nothing stays on screen that the daemon no longer has.
Q goto mods.demo-blur
rm -rf "$R/data/kurashi/mods/demo-blur"
sleep 2
shot 19b-mod-removed-while-on

# P0. a profile of this machine to export: "mine" saves the current settings, this output's bar height included, which
#     the export carries too (K167). Saved through the same action as the Save button.
K '{"t":"act","id":"sv","action":"profile.save","args":{"name":"mine"}}' | grep -q '"done"' || fail "profile.save mine failed"
for _ in $(seq 50); do [[ "$(Q profileNames)" == *mine* ]] && break; sleep 0.2; done
[[ "$(Q profileNames)" == *mine* ]] || fail "profiles: mine is not listed ($(Q profileNames))"
# K167: a saved profile is a snapshot: its review says so, and the page's hint says what a load restores.
pvm=$(K '{"t":"act","id":"pvm","action":"profile.preview","args":{"name":"mine"}}')
[[ "$pvm" == *'"kind":"snapshot"'* ]] || fail "profiles: the saved profile is no snapshot ($pvm)"
grep -q 'kind = "snapshot"' "$R/cfg/kurashi/profiles/mine.toml" || fail "profiles: mine.toml does not say it is a snapshot"

# P1. export, by keyboard: Tab to Export and Return writes mine.toml to the export folder, and the result lists what
#     stayed on this machine and why.
Q goto @profiles
Q preview mine
Q focusList >/dev/null
tab_to "profile-export" 120
kp return
for _ in $(seq 50); do [ -s "$R/data/kurashi/exports/mine.toml" ] && break; sleep 0.2; done
[ -s "$R/data/kurashi/exports/mine.toml" ] || fail "export: no mine.toml in the export folder"
grep -q 'height' "$R/data/kurashi/exports/mine.toml" || fail "export: the file holds no settings"
shot 24-export-result
echo "keyboard P1: Tab to Export and Return wrote the export folder's mine.toml"

# P2. import error (UX brief, settings: error states), by keyboard: from Export, Tab reaches the import field. A name the
#     export folder does not hold is refused in place with its code; no review opens and the field keeps its text.
kp tab
kp n o p e
kp return
sleep 1
[ "$(Q focused)" = "Import file" ] || fail "import: focus left the field after a refused name ($(Q focused))"
shot 25-import-error
echo "keyboard P2: a file name the export folder does not hold is refused in place"

# P3. import review, by keyboard: a file name the folder holds opens the review with Apply focused; Esc cancels it, nothing
#     changes, and the field takes the focus back. The export is imported under another name: a file named like a saved
#     profile is refused (row 101, `profile_name_taken`) — B31 was this test importing mine.toml back as "mine".
cp "$R/data/kurashi/exports/mine.toml" "$R/data/kurashi/exports/theirs.toml"
for _ in $(seq 8); do echo backspace >&3; sleep 0.1; done
kp t h e i r s
kp return
sleep 1
[ "$(Q focused)" = "profile-apply" ] || fail "import review: Apply does not hold the focus ($(Q focused))"
shot 26-import-review
kp escape
sleep 0.5
[ "$(Q focused)" = "Import file" ] || fail "import review: Esc did not cancel back to the field ($(Q focused))"
echo "keyboard P3: Return reviewed theirs.toml with Apply focused; Esc cancelled the review"

# P4. Apply, by keyboard: Return on the field reviews again, Return on Apply loads the file as one undoable change. Its
#     profile names history size, so the user's 210 is replaced by its value (source: profile).
kp return
sleep 1
[ "$(Q focused)" = "profile-apply" ] || fail "import review: the second review does not hold Apply ($(Q focused))"
kp return
for _ in $(seq 30); do [ "$(Q focused)" = "Import file" ] && break; sleep 0.2; done
[ "$(Q focused)" = "Import file" ] || fail "import: focus did not return to the field after Apply ($(Q focused))"
[ "$(src notifications.history_max)" = profile ] || fail "import: Apply did not load theirs ($(src notifications.history_max))"
shot 27-import-applied
echo "keyboard P4: Apply loaded theirs.toml as one change; the focus is back on the field"

# 9. profiles (K27): a profile file that appears while the Profiles page is open is listed by the same Settings process,
#    with no reconnect (the daemon pushes the list when the file appears).
Q goto @profiles
t0=$(date +%s%N)
printf '[bar]\nheight = 44\n' > "$R/cfg/kurashi/profiles/late.toml"
while [[ "$(Q profileNames)" != *late* ]]; do
  elapsed=$(( ($(date +%s%N) - t0) / 1000000 ))
  [ "$elapsed" -lt 5000 ] || fail "profiles: late.toml not listed within 5 s ($(Q profileNames))"
  sleep 0.1
done
echo "profiles: late.toml listed after $(( ($(date +%s%N) - t0) / 1000000 )) ms (IPC round trips included)"
shot 9-profiles-live

# 10. records (K38, W17): a list of records, one row each, named by its title. The test mod `records` has `pins` (the user's
#     list: the rows are set here, the add form is typed into by keyboard) and `locked` (pinned by Nix, forced). It is turned
#     on as any mod is (Mods page, K15).
Q modLoad records
for _ in $(seq 20); do [ "$(Q navOrder | tr ',' '\n' | grep -c records)" -ge 1 ] && break; sleep 0.2; done
Q mod records true
Q goto mods.records
shot records-empty
"$BIN/kurashi" set mods.records.pins '[{"id":"home","title":"Home","target":"https://example.org"},{"id":"docs","title":"Docs","target":"mod:webdock:docs","view":"mobile"}]' | grep '^applied' >/dev/null || fail "records: the two entries were not applied"
for _ in $(seq 20); do [[ "$(val mods.records.pins)" == *Docs* ]] && break; sleep 0.2; done
[[ "$(val mods.records.pins)" == *'"keep":false'* ]] || fail "records: the absent fields were not filled in ($(val mods.records.pins))"
shot records-two
echo "records: two entries in effect, every declared field present (absent ones took their defaults)"
# R1. the add form by keyboard: Tab to "Add entry" (the pins list's), Return opens it with the focus in its first field.
#     Return with the id empty is refused at that field (the first problem of the new entry); the form stays open.
Q goto mods.records
Q focusList >/dev/null
tab_to "recordadd" 150
kp return
sleep 1
shot records-add
kp return
sleep 1
shot records-field-error
[ "$(python3 -I -c 'import json,sys; print(len(json.loads(sys.argv[1])))' "$(val mods.records.pins)")" = 2 ] || fail "records: a refused entry was stored"
echo "keyboard R1: Tab to Add entry, Return opened the form, the empty id was refused at its field"
kp escape
sleep 0.5
# R5. the add form, end to end by keyboard (I81): an id, a title and an address typed key by key (":" and "/" are keys of
#     their own in wl_keys.py). Enter saves the form; the new entry is the last one, and the focus goes to it.
Q goto mods.records
Q focusList >/dev/null
tab_to "recordadd" 150
kp return
for _ in $(seq 20); do [ "$(Q focused)" = "Id" ] && break; sleep 0.2; done
[ "$(Q focused)" = "Id" ] || fail "records: Add entry did not open the form in its first field ($(Q focused))"
kp e x a m p l e tab e x a m p l e tab h t t p s : / / e x a m p l e . o r g /
kp return
for _ in $(seq 30); do [[ "$(val mods.records.pins)" == *'"id":"example"'* ]] && break; sleep 0.2; done
[ "$(python3 -I -c 'import json,sys; p=json.loads(sys.argv[1]); print(len(p), p[-1]["id"], p[-1]["target"])' "$(val mods.records.pins)")" = "3 example https://example.org/" ] || fail "records: the add form did not store the typed entry ($(val mods.records.pins))"
for _ in $(seq 20); do [ "$(Q focused)" = "recordrow:2" ] && break; sleep 0.2; done
[ "$(Q focused)" = "recordrow:2" ] || fail "records: the focus did not go to the saved entry ($(Q focused))"
shot records-added
echo "keyboard R5: Add entry, the id, title and address typed by keyboard, Enter stored it as the last entry and focused it"
# R6. reorder by the move keys (I81): Alt+Down moves the focused entry below the next one and the focus follows it; Alt+Up
#     moves it back. Each move is one change of the list.
Q goto mods.records
Q focusList >/dev/null
tab_to "recordrow:0" 150
kp alt+down
for _ in $(seq 20); do [[ "$(val mods.records.pins)" == '[{"id":"docs"'* ]] && break; sleep 0.2; done
[[ "$(val mods.records.pins)" == '[{"id":"docs"'* ]] || fail "records: Alt+Down did not move the focused entry down ($(val mods.records.pins))"
focus_on "recordrow:1" || fail "records: the focus did not follow the entry moved down ($(Q focused))"
shot records-reordered
kp alt+up
for _ in $(seq 20); do [[ "$(val mods.records.pins)" == '[{"id":"home"'* ]] && break; sleep 0.2; done
[[ "$(val mods.records.pins)" == '[{"id":"home"'* ]] || fail "records: Alt+Up did not move the entry back up ($(val mods.records.pins))"
focus_on "recordrow:0" || fail "records: the focus did not follow the entry moved up ($(Q focused))"
echo "keyboard R6: Alt+Down moved the first entry below the second and Alt+Up moved it back; the focus followed each"
# R7. Down and Up move between the entries; Enter opens the focused entry's form, and Escape closes it: the focus goes back to
#     that entry.
kp down
focus_on "recordrow:1" || fail "records: Down did not move to the next entry ($(Q focused))"
kp up
focus_on "recordrow:0" || fail "records: Up did not move back to the entry above ($(Q focused))"
kp down return
for _ in $(seq 20); do [ "$(Q focused)" = "Id" ] && break; sleep 0.2; done
[ "$(Q focused)" = "Id" ] || fail "records: Enter on an entry did not open its form ($(Q focused))"
kp escape
sleep 0.5
focus_on "recordrow:1" || fail "records: Escape did not give the focus back to the entry it closed ($(Q focused))"
[[ "$(val mods.records.pins)" == '[{"id":"home"'* ]] || fail "records: Escape changed the list ($(val mods.records.pins))"
echo "keyboard R7: Down and Up moved between the entries, Enter opened the second entry's form, Escape closed it and the focus went back"
# R8. Delete removes the focused entry; the focus moves to the entry above it (the last one is removed here).
kp down
focus_on "recordrow:2" || fail "records: Down did not reach the last entry ($(Q focused))"
kp delete
for _ in $(seq 20); do [ "$(python3 -I -c 'import json,sys; print(len(json.loads(sys.argv[1])))' "$(val mods.records.pins)")" = 2 ] && break; sleep 0.2; done
[ "$(python3 -I -c 'import json,sys; print(len(json.loads(sys.argv[1])))' "$(val mods.records.pins)")" = 2 ] || fail "records: Delete did not remove the focused entry ($(val mods.records.pins))"
focus_on "recordrow:1" || fail "records: the focus did not move to the entry above the removed one ($(Q focused))"
echo "keyboard R8: Delete removed the last entry, and the focus moved to the one above it"
# R3. reorder by the row's buttons: Tab to the down button of the first entry and Return moves it below the second; the focus
#     follows the moved entry, Tab reaches its up button, and Return moves it back. Each move is one change of the list.
Q goto mods.records
Q focusList >/dev/null
tab_to "recorddown:0" 150
kp return
for _ in $(seq 20); do [[ "$(val mods.records.pins)" == '[{"id":"docs"'* ]] && break; sleep 0.2; done
[[ "$(val mods.records.pins)" == '[{"id":"docs"'* ]] || fail "records: the down button did not move the first entry ($(val mods.records.pins))"
tab_to "recordup:1" 20
kp return
for _ in $(seq 20); do [[ "$(val mods.records.pins)" == '[{"id":"home"'* ]] && break; sleep 0.2; done
[[ "$(val mods.records.pins)" == '[{"id":"home"'* ]] || fail "records: the up button did not move the entry back ($(val mods.records.pins))"
echo "keyboard R3: the down button moved the first entry, the focus followed it to its up button, and Return moved it back"
# R2. the Nix list: forced and read-only; its chip names the managed layer, and its value is the pinned one.
Q goto mods.records
shot records-forced
[[ "$(val mods.records.locked)" == *'"nix"'* ]] || fail "records: the Nix list is not in effect ($(val mods.records.locked))"
echo "records: the Nix-pinned list is in effect"
# R4. remove and edit by keyboard: Tab to the remove button of the second entry and Return removes it (one change of the list);
#     the list is then set back as it was, for the Japanese page. Tab to the edit button of the first entry and Return opens
#     its form with the entry's id in the first field; Escape closes it and changes nothing.
Q goto mods.records
Q focusList >/dev/null
tab_to "recordremove:1" 150
kp return
for _ in $(seq 20); do [ "$(python3 -I -c 'import json,sys; print(len(json.loads(sys.argv[1])))' "$(val mods.records.pins)")" = 1 ] && break; sleep 0.2; done
[ "$(python3 -I -c 'import json,sys; print(len(json.loads(sys.argv[1])))' "$(val mods.records.pins)")" = 1 ] || fail "records: the remove button did not remove the second entry ($(val mods.records.pins))"
"$BIN/kurashi" set mods.records.pins '[{"id":"home","title":"Home","target":"https://example.org"},{"id":"docs","title":"Docs","target":"mod:webdock:docs","view":"mobile"}]' | grep '^applied' >/dev/null || fail "records: the two entries were not set back"
for _ in $(seq 20); do [[ "$(val mods.records.pins)" == *Docs* ]] && break; sleep 0.2; done
tab_to "recordedit:0" 150
kp return
for _ in $(seq 20); do [ "$(Q focused)" = "Id" ] && break; sleep 0.2; done
[ "$(Q focused)" = "Id" ] || fail "records: the edit button did not open the form with the focus in its first field ($(Q focused))"
kp escape
sleep 0.5
[[ "$(val mods.records.pins)" == '[{"id":"home"'* ]] || fail "records: the edit form changed the list on Escape ($(val mods.records.pins))"
echo "keyboard R4: the remove button removed the second entry and was set back; the edit button opened the form, Escape closed it"

# L1. a free string list (I54; UX brief settings, "Design": ordered lists are vertical): the launcher's terminal command.
#     Empty, the row says so; three entries are three rows in order, each with move up, move down and remove.
K '{"t":"apply","id":"fl0","ops":[{"set":"launcher.terminal","value":[]}]}' | grep -q applied || fail "free list: the empty list was not applied"
Q goto launcher
for _ in $(seq 20); do [ "$(val launcher.terminal)" = '[]' ] && break; sleep 0.2; done
shot freelist-empty
K '{"t":"apply","id":"fl3","ops":[{"set":"launcher.terminal","value":["foot","-e","sh"]}]}' | grep -q applied || fail "free list: the three entries were not applied"
for _ in $(seq 20); do [ "$(val launcher.terminal)" = '["foot","-e","sh"]' ] && break; sleep 0.2; done
shot freelist-three
echo "free list L1: the terminal command empty (the row says so) and with three entries, one row each"

# L2. by keyboard: Alt+Down moves the focused entry below the next one and the focus follows it; Alt+Up moves it back.
Q focusList >/dev/null
tab_to "pickrow:foot" 150
kp alt+down
for _ in $(seq 20); do [ "$(val launcher.terminal)" = '["-e","foot","sh"]' ] && break; sleep 0.2; done
[ "$(val launcher.terminal)" = '["-e","foot","sh"]' ] || fail "free list: Alt+Down did not move the entry ($(val launcher.terminal))"
focus_on "pickrow:foot" || fail "free list: the focus did not follow the moved entry ($(Q focused))"
kp alt+up
for _ in $(seq 20); do [ "$(val launcher.terminal)" = '["foot","-e","sh"]' ] && break; sleep 0.2; done
[ "$(val launcher.terminal)" = '["foot","-e","sh"]' ] || fail "free list: Alt+Up did not move the entry back ($(val launcher.terminal))"
echo "keyboard L2: Alt+Down and Alt+Up moved the first entry down and back up, the focus with it"

# L3. add and remove by keyboard: Tab to the add field, type an entry and Return adds it as the last one (the field clears
#     once the daemon lists it); an entry already listed is not added twice; Delete on a row removes it.
tab_to "Add to Terminal command" 40
kp b a s h return
for _ in $(seq 20); do [ "$(val launcher.terminal)" = '["foot","-e","sh","bash"]' ] && break; sleep 0.2; done
[ "$(val launcher.terminal)" = '["foot","-e","sh","bash"]' ] || fail "free list: Return did not add the typed entry ($(val launcher.terminal))"
kp s h return
sleep 0.5
[ "$(val launcher.terminal)" = '["foot","-e","sh","bash"]' ] || fail "free list: an entry already listed was added again ($(val launcher.terminal))"
shot freelist-added
Q focusList >/dev/null
tab_to "pickrow:bash" 150
kp delete
for _ in $(seq 20); do [ "$(val launcher.terminal)" = '["foot","-e","sh"]' ] && break; sleep 0.2; done
[ "$(val launcher.terminal)" = '["foot","-e","sh"]' ] || fail "free list: Delete did not remove the entry ($(val launcher.terminal))"
K '{"t":"apply","id":"flr","ops":[{"reset":"launcher.terminal"}]}' | grep -q applied || fail "free list: the terminal command was not reset"
echo "keyboard L3: typed 'bash' + Return added it, 'sh' again was not added twice, Delete removed 'bash'"

# L3b. a path list (I54): the wallpaper mod's folders (loaded, so its page is shown; not on). The field hints at the form;
#      an entry that is neither absolute nor under ~ is refused: the row says why, the field keeps the typed text, its edge
#      marked, and the list stays as it was.
Q modLoad wallpaper
for _ in $(seq 20); do [ "$(Q navOrder | tr ',' '\n' | grep -c mods.wallpaper)" -ge 1 ] && break; sleep 0.2; done
Q goto mods.wallpaper
Q focusList >/dev/null
tab_to "Add to Folders" 150
kp p i c s / w a l l s return
sleep 1
[ "$(val mods.wallpaper.folders)" = '["~/Pictures/Wallpapers"]' ] || fail "path list: a relative path was stored ($(val mods.wallpaper.folders))"
[ -n "$(Q rowError mods.wallpaper.folders)" ] || fail "path list: the row shows no refusal for a relative path"
shot freelist-invalid-path
Q modUnload wallpaper
echo "path list L3b: 'pics/walls' typed into the wallpaper folders was refused and stays in the field"

# L4. a page link (I40, K65): the daemon's `settings.open {page}` jumps the running window to the page (`keys`, a mod's
#     page as `mod:<id>`); a page Settings does not have is refused, and the window stays where it is.
Q goto layout
K '{"t":"act","id":"pg1","action":"settings.open","args":{"page":"keys"}}' | grep -q '"jumped"' || fail "page link: settings.open {page: keys} did not jump the running window"
for _ in $(seq 20); do [ "$(Q current)" = keys ] && break; sleep 0.2; done
[ "$(Q current)" = keys ] || fail "page link: the window did not open the keys page ($(Q current))"
shot page-link-keys
K '{"t":"act","id":"pg2","action":"settings.open","args":{"page":"mod:records"}}' | grep -q '"jumped"' || fail "page link: settings.open {page: mod:records} did not jump"
for _ in $(seq 20); do [ "$(Q current)" = mods.records ] && break; sleep 0.2; done
[ "$(Q current)" = mods.records ] || fail "page link: mod:records did not open the mod's page ($(Q current))"
# A refusal makes `kurashi raw` exit 1 after printing it (pipefail would fail the pipe): read its output instead.
refusal=$(K '{"t":"act","id":"pg3","action":"settings.open","args":{"page":"nope"}}' || true)
[[ "$refusal" == *error.settings.unknown_page* ]] || fail "page link: an unknown page was not refused ($refusal)"
[ "$(Q current)" = mods.records ] || fail "page link: a refused page moved the window ($(Q current))"
echo "page link L4: settings.open {page} jumped to keys and to mod:records; 'nope' was refused"

# S1. section cards (K48 (5), I104): each section of a page is a card with its icon and title, in the schema's order.
Q goto power
# (W102: the recorder moved to Quick settings; W117: what people come for first, the Lightweight mode last)
for _ in $(seq 20); do [ "$(Q sections)" = "power.idle,power.night_light,power.location,power.lightweight" ] && break; sleep 0.2; done
[ "$(Q sections)" = "power.idle,power.night_light,power.location,power.lightweight" ] || fail "cards: the power page's sections are not cards in order ($(Q sections))"
shot 28-cards-power
Q advanced true
Q goto desktop
[ "$(Q sections)" = "desktop.widgets" ] || fail "cards: the desktop page shows $(Q sections)"
shot 29-cards-desktop
# A search keeps its breadcrumbs, one card per section found (no card title: the crumb names it).
Q find blur
[ -n "$(Q sections)" ] || fail "cards: the search shows no cards"
Q find ""
Q advanced false
echo "cards S1: the power page shows its sections as cards in order; desktop one; a search keeps its crumbs"

# S1b. W117 (docs/ux/settings-rework.md §7): a row that waits for a setting of its own card is folded away and that setting
#      says what it brings; the switch shows the rows and takes them away again; a link shows a folded row whatever its setting
#      says; a reason every row of a card has is said once; a card of Advanced rows alone is its title and the link.
s1b_wait() { for _ in $(seq 50); do [ "$(Q present "$1")" = "$2" ] && return 0; sleep 0.1; done; fail "fold: $3 ($1 present: $(Q present "$1"))"; }
Q goto power
s1b_wait "unfolds:idle.enabled" yes "the idle switch does not say what it brings"
s1b_wait "slider:idle.lock_after" no "Lock after shows while idle actions are off"
K '{"t":"apply","id":"f1","ops":[{"set":"idle.enabled","value":true},{"set":"idle.lock_after","value":0}]}' | grep -q applied || fail "fold: idle.enabled was refused"
s1b_wait "slider:idle.lock_after" yes "Lock after did not come with the idle switch"
s1b_wait "unfolds:idle.enabled" no "the idle switch still says what it would bring"
shot 28b-cards-unfolded
K '{"t":"apply","id":"f2","ops":[{"reset":"idle.lock_after"},{"set":"idle.enabled","value":false}]}' | grep -q applied || fail "fold: idle.enabled could not be put back"
s1b_wait "slider:idle.lock_after" no "Lock after stayed when idle actions went off"
Q goto layout
Q jump idle.lock_after
s1b_wait "slider:idle.lock_after" yes "a link to a folded row does not show it"
[ "$(Q current)" = power ] || fail "fold: the link did not open the power page ($(Q current))"
Q goto layout; Q goto power
s1b_wait "slider:idle.lock_after" no "the row shown by a link stayed after the page was left"
Q goto island
s1b_wait "more:island.clicks" yes "the card of Advanced rows alone has no way to them"
s1b_wait "text:island.main.input.left" no "an Advanced row shows"
[[ "$(Q moreSettings island.clicks)" != none ]] || fail "fold: the card's link does nothing"
s1b_wait "text:island.main.input.left" yes "the card's link did not show its rows"
[[ "$(Q moreSettings island.clicks)" != none ]] || fail "fold: no way back to fewer settings"
s1b_wait "text:island.main.input.left" no "the card's rows did not go"
echo "cards S1b: what a setting owns shows when it calls for it, or when a link asks; a card of Advanced rows alone is one line"
# S1c. the search knows places and old names: words of the section, of another shell, of where a row stood before; two words
#      in any order; the best hit is the one named so.
for q in taskbar "advanced curves" screensaver "chrome" "lock idle"; do
  Q find "$q"
  for _ in $(seq 30); do [ "$(Q searchCount)" != 0/0 ] && break; sleep 0.1; done
  [ "$(Q searchCount)" != 0/0 ] || fail "search: '$q' finds nothing"
done
Q find ""
echo "search S1c: places, old names and two words find their rows"
# S2. theme export (K49): foot chosen; its file is written under this sandbox's config, foot.ini does not include it yet, so
#     the status under the row names the file, the line to add, and Copy. Copy by keyboard puts the line on the clipboard
#     (wl-copy), or says it could not.
K '{"t":"apply","id":"te1","ops":[{"set":"theme.export","value":["foot"]}]}' | grep -q applied || fail "export: theme.export was refused"
Q jump theme.export
for _ in $(seq 50); do [ "$(Q exportState)" = "foot:missing" ] && break; sleep 0.2; done
[ "$(Q exportState)" = "foot:missing" ] || fail "export: the status does not list foot's missing include ($(Q exportState))"
ls "$R/cfg/foot/"* >/dev/null 2>&1 || fail "export: no foot colours file under the sandbox's config"
shot 30-theme-export
Q focusList >/dev/null
tab_to "copy:foot" 150
kp return
for _ in $(seq 25); do [ "$(Q exportCopied foot)" != none ] && break; sleep 0.2; done
if command -v wl-copy >/dev/null; then
  [ "$(Q exportCopied foot)" = copied ] || fail "export: Copy did not copy ($(Q exportCopied foot))"
  case "$(timeout 5 wl-paste -n 2>/dev/null)" in include=*) ;; *) fail "export: the clipboard does not hold the include line";; esac
  echo "export S2: foot's include line listed with its file; Copy put it on the clipboard"
else
  [[ "$(Q exportCopied foot)" == error* ]] || fail "export: without wl-copy, Copy must say it could not ($(Q exportCopied foot))"
  echo "export S2: foot's include line listed with its file; without wl-copy, Copy says it could not"
fi
shot 31-theme-export-copied
K '{"t":"apply","id":"te2","ops":[{"reset":"theme.export"}]}' | grep -q applied || fail "export: theme.export reset was refused"

# S3. keyboard shortcuts (K64, W35-keys; Sway W38-keys). The sandbox runs sway: with keys.write on, Sway's own binds file is
#     written (sway/kurashi-binds.conf) and the page says its include is missing; no niri file is made. The include line
#     added by hand to sway/config shows at once (the sway directory is watched while the page shows), and sway's own
#     checker takes the file as a config of its own.
mkdir -p "$SHOTS/keys"
K '{"t":"apply","id":"k0","ops":[{"set":"keys.write","value":true}]}' | grep -q applied || fail "keys: keys.write was refused"
Q goto keys
for _ in $(seq 50); do [ "$(Q keysState)" = written:missing ] && break; sleep 0.2; done
[ "$(Q keysState)" = written:missing ] || fail "keys: under sway the binds file is not reported written with its include missing ($(Q keysState))"
SKF=$R/cfg/sway/kurashi-binds.conf
[ -s "$SKF" ] || fail "keys: no sway binds file was written"
[ ! -e "$R/cfg/niri/kurashi-binds.kdl" ] || fail "keys: a niri binds file was written under sway"
grep -qF "bindsym --no-repeat Mod4+Space exec $BIN/kurashi act launcher.toggle" "$SKF" \
  || fail "keys: the launcher's bindsym (the kurashi binary's absolute path) is not in $SKF"
grep -qF "bindsym --locked --no-repeat XF86AudioMute exec $BIN/kurashi act audio.mute.toggle" "$SKF" \
  || fail "keys: the mute bindsym is not in $SKF"
if command -v sway >/dev/null; then
  sway -C -c "$SKF" > "$R/sway-check.log" 2>&1 && ! grep -q 'Error(s) loading config' "$R/sway-check.log" \
    || { cat "$R/sway-check.log"; fail "keys: sway -C refused $SKF"; }
  echo "keys: sway -C accepts the written file"
else
  echo "keys: SKIPPED sway -C: no sway on PATH"
fi
Q scroll 0
shot keys/sway-written
printf 'include kurashi-binds.conf\n' >> "$R/cfg/sway/config"
for _ in $(seq 25); do [ "$(Q keysState)" = written:included ] && break; sleep 0.2; done
[ "$(Q keysState)" = written:included ] || fail "keys: the include line added to sway's config is not seen ($(Q keysState))"
echo "keys S3: under sway the file is written with its bindsym lines; the include line added by hand shows at once"
# The niri pass: the daemon starts again as under niri (its adapter finds no niri socket; the keys need none), and
# Settings with it, opened on the row by its deep link. The Japanese pass below starts both again as before.
kill "$qs_pid" "$daemon_pid" 2>/dev/null || true
sleep 0.5
KURASHI_COMPOSITOR=niri NIRI_SOCKET=$R/niri-absent.sock start_daemon C
start_qs keys.write
for _ in $(seq 100); do [ "$(Q current 2>/dev/null)" = keys ] && break; sleep 0.2; done
[ "$(Q current)" = keys ] || fail "keys: the deep link did not open the keys page ($(Q current))"
KF=$R/cfg/niri/kurashi-binds.kdl
for _ in $(seq 50); do [ "$(Q keysState)" = written:missing ] && break; sleep 0.2; done
[ "$(Q keysState)" = written:missing ] || fail "keys: the binds file is not reported written with its include missing ($(Q keysState))"
grep -qF "Mod+Space hotkey-overlay-title=\"kurashi: Launcher\" repeat=false { spawn \"$BIN/kurashi\" \"act\" \"launcher.toggle\"; }" "$KF" \
  || fail "keys: the launcher's bind (its overlay title, the kurashi binary's absolute path) is not in $KF"
# niri itself reads the file, as a config that includes it (skipped loudly without niri).
niri_check() {
  if command -v niri >/dev/null; then
    printf 'include "%s"\n' "$KF" > "$R/niri-check.kdl"
    niri validate -c "$R/niri-check.kdl" > "$R/niri-check.log" 2>&1 || { cat "$R/niri-check.log"; fail "keys: niri validate refused $KF ($1)"; }
    echo "keys: niri validate accepts the written file ($1)"
  else
    echo "keys: SKIPPED niri validate ($1): no niri on PATH"
  fi
}
niri_check defaults
shot keys/written
echo "keys S3: under niri the file is written with the kurashi binary's path; the page shows the include line to add"

# One shortcut row as the page has it: a field of `Q keysRow` (recording, pending, notice, inhibiting, lines).
krow() { Q keysRow "$1" | python3 -I -c 'import json,sys; v=json.loads(sys.stdin.read())[sys.argv[1]]; print(json.dumps(v) if isinstance(v, (list, bool)) else v)' "$2"; }
wait_val() {   # <key> <json value>
  for _ in $(seq 25); do [ "$(val "$1")" = "$2" ] && return 0; sleep 0.2; done
  fail "keys: $1 is $(val "$1"), not $2"
}
# K16. by keyboard: Tab to the launcher's field and Return records ("Press a key combination…"); while it records the
#      compositor's shortcuts go to the field (keyboard-shortcuts-inhibit). Esc cancels: nothing changes, the focus stays.
Q focusList >/dev/null
tab_to "shortcut:keys.launcher" 150
kp return
[ "$(krow keys.launcher recording)" = true ] || fail "keys: Return did not start recording ($(Q keysRow keys.launcher))"
[ "$(krow keys.launcher inhibiting)" = true ] || fail "keys: the compositor's shortcuts are not inhibited while recording"
shot keys/recording
kp escape
[ "$(krow keys.launcher recording)" = false ] || fail "keys: Esc did not stop recording"
[ "$(val keys.launcher)" = '"Mod+Space"' ] || fail "keys: Esc changed the launcher's shortcut ($(val keys.launcher))"
[ "$(Q focused)" = "shortcut:keys.launcher" ] || fail "keys: the focus left the field on Esc ($(Q focused))"
echo "keyboard K16: Return records with the compositor's shortcuts inhibited, Esc cancels and keeps the focus"
# K17. a key that types text needs a modifier: K alone is not taken (the line says why), Super+Alt+K is; the file follows.
#      Super is the recorder's Mod (W38-keys): the combo is Mod+Alt+K, and Super reaches the field while it records.
kp return
kp k
[ "$(krow keys.launcher recording)" = true ] || fail "keys: K alone ended the recording"
[ -n "$(krow keys.launcher notice)" ] || fail "keys: K alone did not say it needs a modifier"
shot keys/needs-modifier
kp super+alt+k
wait_val keys.launcher '"Mod+Alt+K"'
for _ in $(seq 25); do grep -qF 'Mod+Alt+K hotkey-overlay-title="kurashi: Launcher" repeat=false' "$KF" && break; sleep 0.2; done
grep -qF 'Mod+Alt+K hotkey-overlay-title="kurashi: Launcher" repeat=false' "$KF" || fail "keys: the recorded combo is not in $KF"
echo "keyboard K17: K alone asks for a modifier; Super+Alt+K recorded (Mod+Alt+K) and written with its overlay title"
# K18. a combo another action has asks first: on the quick settings' field Ctrl+Alt+K names the launcher, with Replace
#      focused; Esc keeps both. Again, and Replace: quick settings take it, the launcher has none — one change, so one Undo
#      brings both back.
tab_to "shortcut:keys.quick" 60
kp return
kp super+alt+k
for _ in $(seq 15); do [ "$(krow keys.quick pending)" = "Mod+Alt+K>keys.launcher" ] && break; sleep 0.2; done
[ "$(krow keys.quick pending)" = "Mod+Alt+K>keys.launcher" ] || fail "keys: the taken combo did not ask ($(Q keysRow keys.quick))"
focus_on "keys-replace" || fail "keys: Replace does not have the focus ($(Q focused))"
shot keys/conflict-ask
kp escape
[ -z "$(krow keys.quick pending)" ] || fail "keys: Esc did not drop the question"
[ "$(val keys.quick)" = '""' ] && [ "$(val keys.launcher)" = '"Mod+Alt+K"' ] || fail "keys: Esc on the question changed a shortcut"
focus_on "shortcut:keys.quick" || fail "keys: the focus did not go back to the field ($(Q focused))"
kp return
kp super+alt+k
focus_on "keys-replace" || fail "keys: Replace does not have the focus the second time ($(Q focused))"
kp return
wait_val keys.quick '"Mod+Alt+K"'
wait_val keys.launcher '""'
Q undo
wait_val keys.launcher '"Mod+Alt+K"'
wait_val keys.quick '""'
echo "keyboard K18: a taken combo asks (Replace focused); Esc keeps both; Replace moves it in one change (one Undo)"
# K19. Backspace while recording removes the shortcut.
tab_to "shortcut:keys.launcher" 60
kp return
kp backspace
wait_val keys.launcher '""'
grep -qF 'launcher.toggle' "$KF" && fail "keys: the removed shortcut is still in $KF"
K '{"t":"apply","id":"k1","ops":[{"reset":"keys.launcher"}]}' | grep -q applied || fail "keys: the launcher reset was refused"
echo "keyboard K19: Backspace removed the launcher's shortcut (and its bind)"
# S3b. a conflict made elsewhere (the CLI): Settings on Mod+N, the notification centre's. The first in the list is written,
#      the other row says which action has it, with a link to that row; the file binds Mod+N once.
"$BIN/kurashi" set keys.settings Mod+N | grep '^applied' >/dev/null || fail "keys: kurashi set keys.settings was not applied"
for _ in $(seq 25); do [ "$(Q keyBind keys.settings)" = conflict ] && break; sleep 0.2; done
[ "$(Q keyBind keys.settings)" = conflict ] || fail "keys: Mod+N twice is not a conflict ($(Q keyBind keys.settings))"
[[ "$(krow keys.settings lines)" == *"Notification centre"* ]] || fail "keys: the row does not name the action that has Mod+N ($(krow keys.settings lines))"
[ "$(grep -c 'Mod+N ' "$KF")" = 1 ] || fail "keys: Mod+N is bound $(grep -c 'Mod+N ' "$KF") times in $KF"
niri_check "a conflict left out"
Q jump keys.settings
shot keys/conflict-row
"$BIN/kurashi" reset keys.settings >/dev/null 2>&1 || K '{"t":"apply","id":"k2","ops":[{"reset":"keys.settings"}]}' >/dev/null
echo "keys S3b: Mod+N twice: the first is written, the other row names it; niri reads the file"
# S3c. the include line: Copy by keyboard (the clipboard holds it, or the page says it could not copy); added to niri's
#      config, the page says it is included at once (niri's config directory is watched while the page shows). A bind of
#      the user's own after the include wins: the row says the shortcut is not in effect.
Q goto keys
Q focusList >/dev/null
tab_to "copy:keys-include" 150
kp return
for _ in $(seq 25); do [ "$(Q keysCopied)" != none ] && break; sleep 0.2; done
if command -v wl-copy >/dev/null; then
  [ "$(Q keysCopied)" = copied ] || fail "keys: Copy did not copy ($(Q keysCopied))"
  [ "$(timeout 5 wl-paste -n 2>/dev/null)" = 'include "kurashi-binds.kdl"' ] || fail "keys: the clipboard does not hold the include line"
else
  [[ "$(Q keysCopied)" == error* ]] || fail "keys: without wl-copy, Copy must say it could not ($(Q keysCopied))"
fi
printf '\ninclude "kurashi-binds.kdl"\nbinds {\n    Mod+N { spawn "mako"; }\n}\n' >> "$R/cfg/niri/config.kdl"
for _ in $(seq 25); do [ "$(Q keysState)" = written:included ] && break; sleep 0.2; done
[ "$(Q keysState)" = written:included ] || fail "keys: the include line added to niri's config is not seen ($(Q keysState))"
[ "$(Q keyBind keys.notifications)" = ok:overridden ] || fail "keys: a later bind of the user's on Mod+N is not reported ($(Q keyBind keys.notifications))"
Q scroll 0
shot keys/included
echo "keys S3c: Copy ($(Q keysCopied)); the include line added by hand shows at once; a later bind of the user's is named"
# S3d. Home-Manager's file: a link into the store at that path is never written; the page says whose keys are in effect.
mkdir -p "$R/store"
cp "$KF" "$R/store/hm-binds.kdl"
ln -sf "$R/store/hm-binds.kdl" "$KF"
before=$(sha256sum "$R/store/hm-binds.kdl")
"$BIN/kurashi" set keys.quick Mod+Q | grep '^applied' >/dev/null || fail "keys: kurashi set keys.quick was not applied"
for _ in $(seq 25); do [ "$(Q keysState)" = managed ] && break; sleep 0.2; done
[ "$(Q keysState)" = managed ] || fail "keys: Home-Manager's link is not reported ($(Q keysState))"
[ -L "$KF" ] && [ "$(sha256sum "$R/store/hm-binds.kdl")" = "$before" ] || fail "keys: Home-Manager's file was touched"
[[ "$(krow keys.lock lines)" == *"Not in effect"* ]] || fail "keys: under Home-Manager's file the rows do not say their combos are not in effect ($(krow keys.lock lines))"
Q scroll 0
shot keys/managed
echo "keys S3d: a store link at the path is left alone and named"
rm -f "$KF"
K '{"t":"apply","id":"k3","ops":[{"reset":"keys.quick"},{"reset":"keys.write"}]}' | grep -q applied || fail "keys: the reset was refused"

# --- W44 (K71, K72; docs/ux/layout.md "Design" and "Keyboard + a11y", docs/ux/edge-modules.md "Placement"): Settings › Layout.
# The screen above the page: four strips that are toggles (Space), a radio group that picks the edge whose section shows under
# it (arrows), "Move bar to …" (layout.bar.move carries the zones with the bar), a module no edge shows offered back to a
# zone, a problem entry removed from its list, an inert keep-space row that names the document's reason, the preset's line,
# and the sidebar width's drag hint and reset. I241: the output picker has no "*" alias, and settings.open {page: "bar"}
# opens layout. Shots in settings/shots/layout/: washi and sekai, light and dark (the top edge); the moved, unplaced, problem,
# inert, preset and sidebar states in washi dark; ja-layout-top in the Japanese pass.
lshot() { sleep 1; mkdir -p "$SHOTS/layout"; grim -o HEADLESS-1 "$SHOTS/layout/$1.png"; [ -s "$SHOTS/layout/$1.png" ]; }
# Tabs from the start of the window's focus order (the list first) to the named item.
lfocus() { Q focusList >/dev/null; tab_to "$1" 200; }
# W102 (I598): the screen's strips are the radio group that picks the edge: Tab reaches the picked strip, Right walks on.
pick_edge() {
  lfocus "edge:$(Q layoutEdge)"
  for _ in 1 2 3 4; do [ "$(Q layoutEdge)" = "$1" ] && return 0; kp right; sleep 0.4; done
  [ "$(Q layoutEdge)" = "$1" ] || fail "strips: the arrows did not pick the $1 edge ($(Q layoutEdge))"
}
# Waits (up to 5 s) for a key to hold the value given, as the daemon's `val` prints it (JSON), else fails.
wait_val() {
  local key=$1 want=$2
  for _ in $(seq 25); do [ "$(val "$key")" = "$want" ] && return 0; sleep 0.2; done
  fail "layout: $key is $(val "$key"), expected $want"
}

# W1. I241: settings.open {page: "bar"} jumps to the layout page (the window is elsewhere first), and the output picker names
#     HEADLESS-1 only: the "*" alias that svc.workspaces and runtime.layout carry is not an output.
Q goto appearance
K '{"t":"act","id":"pg3","action":"settings.open","args":{"page":"bar"}}' | grep -q '"opened":"jumped"' || fail "I241: settings.open {page: bar} did not jump to the layout page"
for _ in $(seq 25); do [ "$(Q current)" = layout ] && break; sleep 0.2; done
[ "$(Q current)" = layout ] || fail "I241: page bar did not open layout ($(Q current))"
# The picker names the outputs the config overrides and the compositor reports. An earlier step may have reset the override,
# and the sandbox's daemon can start without its sway socket (the env lines are read before sway listens; kurashid then falls
# back to niri and reports no outputs), so the override is set here: HEADLESS-1 is then the only name the picker can show.
K '{"t":"apply","id":"o1","ops":[{"set":"bar.height","value":48,"output":"HEADLESS-1"}]}' | grep -q applied || fail "I241: the HEADLESS-1 override was refused"
for _ in $(seq 25); do [ "$(Q outputs)" = HEADLESS-1 ] && break; sleep 0.2; done
[ "$(Q outputs)" = HEADLESS-1 ] || fail "I241: the output picker lists $(Q outputs), not HEADLESS-1 alone"
[ "$(Q layoutEdge)" = top ] || fail "layout: the page does not open on the top edge ($(Q layoutEdge))"
echo "layout W1: settings.open {page: bar} jumped to layout; the picker lists HEADLESS-1 only"

# W2. the top edge's screen and section in sekai and washi, light and dark (the style applied, then the scheme set by you).
for style in sekai washi; do
  # A pick works on the page on screen (SettingsPages.pick searches its rows): the style is picked on Appearance.
  Q goto appearance
  Q pick theme.style "\"$style\""
  wait_ap style "$style"
  for scheme in light dark; do
    K "{\"t\":\"apply\",\"id\":\"sc-$style-$scheme\",\"ops\":[{\"set\":\"theme.colors.scheme\",\"value\":\"$scheme\"}]}" | grep -q applied || fail "layout: the $scheme scheme was refused"
    wait_val theme.colors.scheme "\"$scheme\""
    Q goto layout
    Q scroll 0
    lshot "$style-$scheme-top"
  done
done
echo "layout W2: the screen and the top edge shot in sekai and washi, light and dark"

# W3. "Move bar to …": the top bar goes to the bottom edge with its zones, and the page follows the bar there.
lfocus "move-bar"
kp space
sleep 0.8
kp return
wait_val edges.top.bar false
wait_val edges.bottom.bar true
wait_val edges.bottom.start '["sidebar_left","workspaces","windows"]'
# (the page follows on the action's reply, which may come after the config: a condition, not a moment)
for _ in $(seq 25); do [ "$(Q layoutEdge)" = bottom ] && break; sleep 0.2; done
[ "$(Q layoutEdge)" = bottom ] || fail "move: the page did not follow the bar to the bottom edge ($(Q layoutEdge))"
lshot washi-dark-moved
echo "layout W3: Move bar to … took the bar and its zones to the bottom edge; the page followed it"

# W4. a module no edge shows is named with its reason and offered back: Clock leaves the bottom's end list, then goes to the
#     top's (the zone the bar left is empty, so the list is Clock alone).
lfocus "pickrow:clock"
kp delete
# (the test's mods with a widget — demo-blur, media, viewer — each have their own entry where "mods" stood, K179)
wait_val edges.bottom.end '["volume","mod:demo-blur:demo-blur","mod:media:media","mod:viewer:viewer","recorder","keyboard","quick","tray","sidebar_right"]'
# (the page lists the unplaced row once the config document reaches it — wait for that, W55)
for _ in $(seq 30); do [ "$(Q present unplaced:clock)" = yes ] && break; sleep 0.1; done
[ "$(Q present unplaced:clock)" = yes ] || fail "unplaced: Clock is not offered back once no zone holds it"
lshot washi-dark-unplaced
lfocus "unplaced:clock"
kp space
sleep 0.8
kp down
kp down
kp return
wait_val edges.top.end '["clock"]'
[ "$(Q present unplaced:clock)" = no ] || fail "unplaced: Clock is still offered after it went to the top's end list"
echo "layout W4: an unplaced module is offered back to a zone (Add to …)"

# W5. a problem entry: the left edge's centre list names an id no module answers to; the row says why, and Delete removes it.
pick_edge left
lfocus "pickrow:clok"
lshot washi-dark-problem
kp delete
wait_val edges.left.center '["island"]'
echo "layout W5: a problem entry shows its reason and Delete removes it from its list"

# W5b. the right edge's own Bar switch (W102: the strips pick, the section switches) turns its bar on and off; on the left
#      edge (empty start list), a module is added from the zone's Add… list, a second one goes above it with Alt+Up, and
#      Delete removes one.
pick_edge right
lfocus "toggle:edges.right.bar"
kp space
wait_val edges.right.bar true
sleep 1   # (the switch shows the daemon's answer before it is turned back)
kp space
wait_val edges.right.bar false
pick_edge left
lfocus "Add…"
kp space
kp return
wait_val edges.left.start '["workspaces"]'
lfocus "Add…"
kp space
kp return
wait_val edges.left.start '["workspaces","windows"]'
lfocus "pickrow:windows"
kp alt+up
wait_val edges.left.start '["windows","workspaces"]'
lfocus "pickrow:windows"
kp delete
wait_val edges.left.start '["workspaces"]'
echo "layout W5b: the edge's Bar switch turns its bar on and off; a module is added from Add…, moved up with Alt+Up and removed with Delete"

# W5c. a bar with no modules in any zone is an empty strip, and the note under its edge's header says so (UX brief, States).
#      The right edge has no zones: its bar, switched on, is empty; switched off, the note goes. The left edge is picked again.
pick_edge right
lfocus "toggle:edges.right.bar"
kp space
wait_val edges.right.bar true
for _ in $(seq 25); do [ "$(Q present empty-bar:right)" = yes ] && break; sleep 0.2; done
[ "$(Q present empty-bar:right)" = yes ] || fail "empty bar: the right edge's bar has no modules, and Settings does not say so"
lshot washi-dark-empty-bar
lfocus "toggle:edges.right.bar"
kp space
wait_val edges.right.bar false
for _ in $(seq 25); do [ "$(Q present empty-bar:right)" = no ] && break; sleep 0.2; done
[ "$(Q present empty-bar:right)" = no ] || fail "empty bar: the note stayed after the bar was switched off"
pick_edge left
echo "layout W5c: a bar with no modules says so under its edge's header; switched off, the note goes"

# W6. an inert keep-space row names the document's reason (a hidden part never keeps space) and the setting that hides it.
lfocus "Hidden (opens by key)"
kp space
wait_val edges.left.visibility '"hidden"'
[[ "$(K '{"t":"cfg.get","id":"ir","key":"edges.left.reserve"}')" == *'"inert_by":"edges.left.visibility"'* ]] || fail "inert: edges.left.reserve is not inert under a hidden edge"
lshot washi-dark-inert
K '{"t":"apply","id":"ir2","ops":[{"reset":"edges.left.visibility"}]}' | grep -q applied || fail "inert: the reset of edges.left.visibility was refused"
wait_val edges.left.visibility '"always"'
echo "layout W6: keep space under a hidden edge is inert, with the document's reason and a link"

# W7. the preset's three modes in one line under its pills, and the frame section after the edge sections.
Q goto layout
Q scrollTo "section:layout.layout"
lshot washi-dark-preset
echo "layout W7: the preset's modes in one line"

# W8. the sidebar's width: its help names the inner edge to drag, and its Reset takes a value of yours back to the default.
#     (W102: the width is Advanced: the header's switch shows it)
Q advanced true
Q goto sidebar
K '{"t":"apply","id":"sw1","ops":[{"set":"sidebar.right.width","value":400}]}' | grep -q applied || fail "sidebar: the width was refused"
for _ in $(seq 25); do [ "$(Q present reset:sidebar.right.width)" = yes ] && break; sleep 0.2; done
[ "$(Q present reset:sidebar.right.width)" = yes ] || fail "sidebar: the width row has no Reset once the width is yours"
Q scrollTo "slider:sidebar.right.width"
lshot washi-dark-sidebar-width
lfocus "reset:sidebar.right.width"
kp return
kp return
[ "$(src sidebar.right.width)" = default ] || fail "sidebar: Reset did not take the width back to its default ($(src sidebar.right.width))"
Q advanced false
echo "layout W8: the width row names the drag, and its Reset takes the value back"

# W9. back to the baseline the steps after this one expect: the edges at their defaults, the appearance as A7 left it.
Q goto layout
ops=""
for e in top bottom left right; do for k in bar visibility reserve draw start center end; do ops+="${ops:+,}{\"reset\":\"edges.$e.$k\"}"; done; done
K "{\"t\":\"apply\",\"id\":\"cl1\",\"ops\":[$ops]}" | grep -q applied || fail "layout: resetting the edges was refused"
Q goto appearance
Q pick theme.style '"none"'
wait_ap style none
K '{"t":"apply","id":"cl2","ops":[{"reset":"theme.colors.scheme"},{"reset":"theme.colors.contrast"}]}' | grep -q applied || fail "layout: the appearance reset was refused"
wait_ap look kanso
Q goto layout

# W59.6: Settings › Motion (the part defined after the start; SETTINGS_PART=motion runs it alone).
motion_en
# W68: the user's own palettes (SETTINGS_PART=palettes runs it alone).
palettes_part

# Japanese copy (UX brief: "ja copy lengths"): the same shell with the daemon's locale set to ja_JP.UTF-8.
kill "$qs_pid" "$daemon_pid" 2>/dev/null || true
sleep 0.5
start_daemon ja_JP.UTF-8
# The page link at start (I40): KURASHI_SETTINGS_PAGE=mod:records opens the mod's page once the schema is in.
start_qs "" mod:records
for _ in $(seq 100); do Q current >/dev/null 2>&1 && break; sleep 0.2; done
for _ in $(seq 50); do [ "$(Q current)" = mods.records ] && break; sleep 0.2; done
[ "$(Q current)" = mods.records ] || fail "page link: KURASHI_SETTINGS_PAGE did not open the mod's page ($(Q current); $(Q dbg))"
echo "page link: KURASHI_SETTINGS_PAGE=mod:records opened page mods.records at start"
sleep 1.5
shot ja-page-link-records
Q goto layout
lshot ja-layout-top
motion_ja
palettes_ja
Q goto appearance
shot ja-appearance
Q goto power
shot ja-cards-power
Q goto keys
shot ja-keys
Q goto @changed
shot ja-changed
Q goto @profiles
Q preview roomy
shot ja-profiles
# The same-value line in Japanese (I64 (2)): the user's large_text is on, as roomy sets it.
K '{"t":"apply","id":"sv3","ops":[{"set":"a11y.large_text","value":true}]}' | grep -q applied || fail "ja: same value was not set by the user"
Q preview roomy
shot ja-profiles-same
K '{"t":"apply","id":"sv4","ops":[{"reset":"a11y.large_text"}]}' | grep -q applied || fail "ja: the user's large_text was not removed"
Q preview roomy
# The export and the refused import, in Japanese (the virtual keyboard stayed open through the restart).
Q focusList >/dev/null
Q preview mine
tab_to "profile-export" 120
kp return
sleep 1
shot ja-profile-export
kp tab
kp n o p e
kp return
sleep 1
shot ja-import-error
exec 3>&-
kbd_pid=""
Q goto mods.media
shot ja-mod-page
Q goto @mods
shot ja-mods
Q find zzzz
shot ja-empty-search
Q find ""
# The records page in Japanese: the two entries and the Nix-pinned list (K38, W17).
Q goto mods.records
shot ja-records

# The QML log: no errors and no warnings from the settings process (the compositor's own notes are not ours).
if grep -aE 'ReferenceError|TypeError|is not a function|Cannot assign|Unable to assign|SyntaxError|Expected token|anchors' \
    "$R/settings.log" | sed 's/\x1b\[[0-9;]*m//g' | grep -q .; then
  grep -aE 'ReferenceError|TypeError|is not a function|Cannot assign|Unable to assign|SyntaxError|Expected token|anchors' \
    "$R/settings.log" | sed 's/\x1b\[[0-9;]*m//g' | head -20
  fail "QML errors in the settings log"
fi

echo "ok ($HOST host): $SHOTS/"; ls "$SHOTS"
