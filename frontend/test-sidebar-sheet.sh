#!/usr/bin/env bash
# The top and bottom sidebars (K165, K182; docs/ux/edge-sidebars.md), invisibly (headless sway sandbox), with the REAL
# kurashid and frontend:
#   1. closed: no sheet;
#   2. `sidebar.top.toggle` brings the top sheet out (its tabs drawn) and the same toggle puts it away; a click outside
#      closes it; Esc after a click inside closes it;
#   3. the bar module `sidebar_top` (its button) opens it on its output and closes it again;
#   4. `layout.toggle {target: "sidebar:bottom"}` brings the bottom sheet out and puts it away;
#   5. `keys.sidebar_top` is a bind of `sidebar.toggle {side: top}` (svc.keys);
#   6. hover (`sidebar.top.visibility = "hover"`): a rest on the middle of the top edge brings it out without
#      `runtime.ui.sidebar`; a rest on the edge's end (outside the part it spans) does not; leaving puts it away;
#   7. K183, the side sidebars' options: its pin pins it (`sidebar.top.pinned`, this output's), it stays out and a window
#      tiles under it (it keeps its space); a second click unpins it and the window has the space again;
#   8. its inner edge's grip resizes it (`sidebar.top.height` grows by a drag down);
#   9. floating (`sidebar.top.draw`): it stands a gap off the bar.
#   nix develop -c frontend/test-sidebar-sheet.sh [sandbox-name]
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
BIN=${KURASHI_BIN_DIR:-${CARGO_TARGET_DIR:-$ROOT/target}/debug}
TEST=test-sidebar-sheet
. "$ROOT/frontend/test-lib.sh"
real_sandbox "${1:-${KURASHI_SB_PREFIX:-}sheet-sb}"
PTR_PID=""
trap 'close_window; stop_pointer; real_stop' EXIT

{
  tk_quiet_config
  cat <<'TOML'
[edges.top]
end = ["clock", "sidebar_top", "sidebar_right"]
[sidebar.top]
sections = ["toggles", "calendar"]
visibility = "hover"
[sidebar.bottom]
sections = ["notifications"]
[keys]
sidebar_top = "Mod+Up"
TOML
} > "$XDG_CONFIG_HOME/kurashi/config.toml"

real_daemon
export KURASHI_BAR_GEOMETRY=1 KURASHI_SIDEBAR_GEOMETRY=1
real_frontend
SW=$(swaymsg -t get_outputs -r | jq -r '.[0].rect.width')
SH=$(swaymsg -t get_outputs -r | jq -r '.[0].rect.height')

start_pointer
ptr move $(( SW / 2 )) $(( SH * 3 / 4 ))

# The sheet is the look's dark card over the sandbox's light background: a dark pixel a quarter down (top) or up (bottom).
dark_at() { local r g b; read -r r g b <<< "$(pixel "$1" "$2")"; [ $(( r + g + b )) -lt 300 ]; }
top_out() { dark_at $(( SW / 2 )) $(( SH / 4 )); }
bottom_out() { dark_at $(( SW / 2 )) $(( SH * 3 / 4 )); }
top_in() { ! top_out; }
ui_side() { tk_ipc runtime.ui | jq -r '.sidebar // ""'; }
none_open() { [ -z "$(ui_side)" ]; }
until_() { wait_until 5 "$@"; }

# 1
ok "$(holds top_in)" "closed: no top sheet"

# 2
K act sidebar.top.toggle >/dev/null
ok "$(holds until_ top_out)" "sidebar.top.toggle brings the top sheet out"
ok "$([ "$(ui_side)" = top ] && echo 1 || echo 0)" "runtime.ui.sidebar is top"
K act sidebar.top.toggle >/dev/null
ok "$(holds until_ top_in)" "the same toggle puts it away"
K act sidebar.top.toggle >/dev/null
until_ top_out || true
ptr click $(( SW / 2 )) $(( SH * 7 / 8 )) left
ok "$(holds until_ none_open)" "a click outside closes it"
K act sidebar.top.toggle >/dev/null
until_ top_out || true
ptr click $(( SW / 2 )) $(( SH * 2 / 5 )) left
key escape
ok "$(holds until_ none_open)" "Esc after a click inside closes it"

# 3
for _ in $(seq 40); do grep -q "SIDEBARBTN top " "$R/qs.log" && break; sleep 0.25; done
read -r X0 Y0 X1 Y1 <<< "$(grep "SIDEBARBTN top " "$R/qs.log" | tail -1 | sed "s/.*SIDEBARBTN top //")" || true
if [ -n "${Y1:-}" ]; then
  ok 1 "the bar shows the top sidebar's button"
  ptr click $(( (X0 + X1) / 2 )) $(( (Y0 + Y1) / 2 )) left
  ok "$(holds until_ top_out)" "its button opens the top sheet"
  ok "$(tk_ipc runtime.ui | jq -e '.sidebar == "top" and .sidebar_output == "HEADLESS-1"' >/dev/null && echo 1 || echo 0)" "on the bar's output"
  ptr click $(( (X0 + X1) / 2 )) $(( (Y0 + Y1) / 2 )) left
  ok "$(holds until_ none_open)" "its button closes it again"
else
  ok 0 "the bar shows the top sidebar's button (no SIDEBARBTN top in qs.log)"
fi

# 4
K act layout.toggle '{"target":"sidebar:bottom"}' >/dev/null
ok "$(holds until_ bottom_out)" "layout.toggle sidebar:bottom brings the bottom sheet out"
K act layout.toggle '{"target":"sidebar:bottom"}' >/dev/null
ok "$(holds until_ none_open)" "and puts it away"

# 5
ok "$(tk_ipc svc.keys | jq -e '[.binds[]? | select(.field == "sidebar_top" or .id == "sidebar_top" or (.action == "sidebar.toggle" and ((.args // "") | tostring | test("top"))))] | length > 0' >/dev/null && echo 1 || echo 0)" \
  "svc.keys has the top sidebar's bind"

# 6
ptr move $(( SW / 2 )) $(( SH * 3 / 4 ))
ptr move 4 0
sleep 1.5
ok "$(holds top_in)" "hover: a rest on the edge's end leaves it in"
ptr move $(( SW / 2 )) $(( SH * 3 / 4 ))
ptr move $(( SW / 2 )) 0
ok "$(holds until_ top_out)" "hover: a rest on the middle of the top edge brings it out"
ok "$([ -z "$(ui_side)" ] && echo 1 || echo 0)" "hover: runtime.ui.sidebar stays unset"
sleep 1
ok "$(holds top_out)" "hover: a resting pointer keeps it out"
mkdir -p "$ROOT/frontend/shots/sidebar-sheet"
grim "$ROOT/frontend/shots/sidebar-sheet/hover-top.png" || true
ptr move $(( SW / 2 )) $(( SH / 5 ))
sleep 1
ok "$(holds top_out)" "hover: the pointer on the sheet keeps it out"
ptr move $(( SW / 2 )) $(( SH * 7 / 8 ))
ok "$(holds until_ top_in)" "hover: leaving puts it away"

# 7
K set sidebar.top.visibility '"hidden"' >/dev/null
clean_log() { sed 's/\x1b\[[0-9;]*m//g' "$R/qs.log"; }
pin_line() { clean_log | grep "sidebar-pin HEADLESS-1 top " | tail -1 | sed 's/.*sidebar-pin //'; }
frame() { clean_log | grep "sidebar-geom HEADLESS-1 top " | tail -1 | sed 's/.* frame //' | cut -d' ' -f1 | tr , ' '; }
value() { K --json get "$1" | python3 -c 'import json, sys; print(json.load(sys.stdin)["value"])' 2>/dev/null || echo "?"; }
K act sidebar.top.toggle >/dev/null
until_ top_out || true
for _ in $(seq 40); do [ -n "$(pin_line)" ] && break; sleep 0.25; done
sleep 0.5
# (the pin logs its place as it moves: its x holds through the slide down, its y is taken from the sheet's rest frame — the
# pad above it as beside it)
read -r _ _ PX _ PW PH _ <<< "$(pin_line)"
read -r FX FY FW FH <<< "$(frame)"
PAD=$(( FX + FW - PX - PW ))
ptr click $(( PX + PW / 2 )) $(( FY + PAD + PH / 2 )) left
# (the pin writes this output's own slot: B47)
pinned_here() { pin_line | grep -q 'pinned true'; }
for _ in $(seq 40); do pinned_here && break; sleep 0.25; done
ok "$(pinned_here && echo 1 || echo 0)" "its pin pins the top sidebar"
K act sidebar.close >/dev/null
sleep 1
ok "$(holds top_out)" "pinned, it stays out"
read -r FX FY FW FH <<< "$(frame)"
window_rect
read -r _ WY _ _ <<< "$rect"
ok "$([ "${WY:-0}" -ge $(( FY + FH )) ] && echo 1 || echo 0)" "pinned, a window tiles under it (window at y $WY, the sheet ends at $(( FY + FH )))"
close_window
ptr click $(( PX + PW / 2 )) $(( FY + PAD + PH / 2 )) left
for _ in $(seq 40); do pinned_here || break; sleep 0.25; done
ok "$(pinned_here && echo 0 || echo 1)" "a second click on its pin unpins it"
until_ top_in || true
window_rect
read -r _ WY _ _ <<< "$rect"
ok "$([ "${WY:-9999}" -lt $(( FY + FH )) ] && echo 1 || echo 0)" "unpinned, the window has the space again (at y $WY)"
close_window

# 8
# (the grip writes this output's own value, I500: its line in the log says what)
H0=$(value sidebar.top.height)
K act sidebar.top.toggle >/dev/null
until_ top_out || true
sleep 0.5
read -r FX FY FW FH <<< "$(frame)"
GY=$(( FY + FH ))
ptr draw $(( SW / 2 )),$GY $(( SW / 2 )),$(( GY + 40 )) $(( SW / 2 )),$(( GY + 80 )) $(( SW / 2 )),$(( GY + 120 ))
written() { clean_log | grep 'sidebar-width top ' | tail -1 | awk '{ print $NF }'; }
for _ in $(seq 40); do [ -n "$(written)" ] && break; sleep 0.25; done
H1=$(written); H1=${H1:-?}
ok "$([ "$H1" != "?" ] && [ "$H1" -gt "$H0" ] && echo 1 || echo 0)" "its grip deepens it ($H0 -> $H1 %)"
K act sidebar.close >/dev/null
until_ none_open || true

# 9
K set sidebar.top.draw '"floating"' >/dev/null
sleep 0.5
K act sidebar.top.toggle >/dev/null
until_ top_out || true
for _ in $(seq 40); do clean_log | grep "sidebar-geom HEADLESS-1 top " | tail -1 | grep -q ' floating ' && break; sleep 0.25; done
read -r FX FY FW FH <<< "$(frame)"
BH=$(clean_log | grep "sidebar-geom HEADLESS-1 top " | tail -1 | sed 's/.* bar [a-z:]* //' | awk '{ print $1 }')
ok "$(clean_log | grep "sidebar-geom HEADLESS-1 top " | tail -1 | grep -q ' floating ' && [ "$FY" -gt "${BH:-32}" ] && echo 1 || echo 0)" "floating, it stands a gap off the bar (at y $FY, the bar ${BH:-?} px)"
mkdir -p "$ROOT/frontend/shots/sidebar-sheet"
grim "$ROOT/frontend/shots/sidebar-sheet/floating-top.png" || true
K act sidebar.close >/dev/null
until_ none_open || true

stop_pointer
QML_ALL=1 real_verdict sidebar-sheet
