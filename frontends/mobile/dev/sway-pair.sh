#!/usr/bin/env bash
# The pair of screens, which nested niri cannot show (it has one output): the headless sway sandbox with two outputs, one
# above the other, the real kurashid behind overlay.py and made-up apps. Takes the pictures of the pair, both screens
# joined as they stand, into frontends/mobile/shots/pair-*.png.
#   KURASHI_BIN_DIR=<dir with kurashid and kurashi> nix develop -c frontends/mobile/dev/sway-pair.sh
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
BIN=${KURASHI_BIN_DIR:-${CARGO_TARGET_DIR:-$ROOT/target}/debug}
TEST=sway-pair
. "$ROOT/frontends/mobile/dev/test-lib.sh"
OUT=$MOB/shots
trap mob_stop EXIT
mkdir -p "$OUT"
mob_sandbox "${1:-mobile-pair-shots}" >/dev/null 2>&1
mob_pair
swaymsg output '*' bg "$W/seed/wall.png" fill >/dev/null
mob_overlay base media notices
real_daemon
export KURASHI_MOBILE_DIM_S=20
mob_start
snap() { sleep 1.5; grim -s 2.25 "$W/$1.png"; magick "$W/$1.png" -background black -alpha remove -alpha off "$OUT/$1.png"; echo "  $1"; }
start_pointer
ptr move 850 470
snap pair-home
# (each app gets the focus for a while: its picture for the tasks is taken when it loses it)
n=0; for a in demo.web demo.notes; do n=$((n + 1)); K act launcher.launch "{\"id\": \"$a\"}" >/dev/null; LONG=20 soon is svc.workspaces "len(d[\"windows\"]) == $n" >/dev/null; sleep 2; done
K act launcher.launch '{"id": "demo.game"}' >/dev/null; LONG=20 soon is svc.workspaces 'len(d["windows"]) == 3' >/dev/null
sleep 2; swaymsg '[app_id="demo.game"] fullscreen enable' >/dev/null; sleep 1
# (the first touch wakes the Deck, the second one opens the page)
tab() { local i; for i in 1 2 3 4; do st "s['deckPage'] == '$2'" && return; ptr click "$1" 523 left; sleep 0.8; done; }
tab 355 controls; snap pair-game
tab 586 tasks; snap pair-tasks
mob page apps; sleep 22; snap pair-dimmed
scene base notices lock; snap pair-lock
echo "$TEST: ok"
