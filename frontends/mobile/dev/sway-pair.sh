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
OVERLAY=''
trap '[ -z "$OVERLAY" ] || kill "$OVERLAY" 2>/dev/null || true; mob_stop' EXIT
mkdir -p "$OUT"
mob_sandbox "${1:-mobile-pair-shots}" >/dev/null 2>&1
mob_pair
swaymsg output '*' bg "$W/seed/wall.png" fill >/dev/null
sed "s!@COVER@!file://$W/seed/cover.png!" "$MOB/dev/scenes.json" > "$W/scenes.json"
scene() { printf '%s\n' "$*" > "$W/scene"; sleep 1.5; }
echo "base media notices" > "$W/scene"
python3 -I "$MOB/dev/overlay.py" "$KURASHI_SOCKET" "$W/scenes.json" "$W/scene" >> "$W/overlay.log" 2>&1 &
OVERLAY=$!
real_daemon
export KURASHI_MOBILE_DIM_S=12
mob_start
snap() { sleep 1.5; grim -s 2.25 "$W/$1.png"; magick "$W/$1.png" -background black -alpha remove -alpha off "$OUT/$1.png"; echo "  $1"; }
start_pointer
ptr move 850 470
snap pair-home
K act launcher.launch '{"id": "demo.game"}' >/dev/null; LONG=20 soon is svc.workspaces 'len(d["windows"]) == 1' >/dev/null
sleep 2; swaymsg '[app_id="demo.game"] fullscreen enable' >/dev/null; sleep 1
mob page controls; snap pair-game
mob page tasks; snap pair-tasks
mob page apps; sleep 14; snap pair-dimmed
scene base notices lock; snap pair-lock
echo "$TEST: ok"
