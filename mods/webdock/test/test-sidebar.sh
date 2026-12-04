#!/usr/bin/env bash
# The web dock as a left-sidebar tab (W30, docs/ux/webdock.md "In the sidebar"), invisibly (headless sway sandbox), with
# the REAL kurashid, the real shell and the real web host (qs-webengine), two file:// pins, no network (K37):
#   1. the mod on, `sidebar.left.sections = ["mod:webdock:webdock"]` accepted (the tab is offered); `sidebar.toggle {side: left}`
#      opens the sidebar on the dock's tab (sidebar-tab …=ok); the panel reports where its page area rests and the host
#      maps its sidebar window there: the window is that area, the page fills it under the navigation row, the area spans
#      the pane's width and reaches the pane's bottom (the full height on offer), and the page's own colour is on screen;
#   2. a click on the second pin's key switches the page (the daemon's sidebar pin, the host's window, the colour);
#   3. closing the sidebar unmaps the host's window (no frame afterwards), the page is frozen and stays loaded (kept);
#   4. shots mods/webdock/shots/sidebar-washi.png and sidebar-sekai.png;
#   5. the dock as a right-sidebar section (`sidebar.right.sections`): the page is placed from the right edge, on screen;
#      (5b, K183) as a section of the top sidebar across the whole edge: the page lies inside the sheet, on screen.
#   nix develop -c mods/webdock/test/test-sidebar.sh [sandbox-name]
# Binaries: kurashid and kurashi from $KURASHI_BIN_DIR (default $CARGO_TARGET_DIR/debug or target/debug); build them with
# `cargo build --workspace --features kurashid/test-mods` first (a plain `cargo test` replaces that kurashid).
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
. "$ROOT/frontend/test-lib.sh"
NAME=${1:-w30-webdock-sb-$$}
BIN=${KURASHI_BIN_DIR:-${CARGO_TARGET_DIR:-$ROOT/target}/debug}
SHOTS=$ROOT/mods/webdock/shots
mkdir -p "$SHOTS"
PAGES=file://$ROOT/mods/webdock/test/pages
mkdir -p "$SHOTS"
fail() { echo "test-sidebar: FAIL: $*" >&2; exit 1; }
ok() { echo "test-sidebar: ok: $*"; }
command -v qs-webengine >/dev/null || fail "qs-webengine not on PATH (nix develop)"

# (session 33: the dev shell's python has dbus-python and pygobject, so the stand-in portal runs by default)
FAKE_PORTAL_PY=${FAKE_PORTAL_PY:-$(python3 -c 'import dbus, gi' 2>/dev/null && command -v python3)}
[ -n "${FAKE_PORTAL_PY:-}" ] && export KURASHI_SB_FAKE_PORTAL=1   # (session 33: the stand-in portal may own its name)
eval "$("$ROOT/tools/bench/sandbox.sh" start "$NAME")"
R=$XDG_RUNTIME_DIR
W=$R/work
mkdir -p "$W" "$R/kurashi"
cp "$BIN/kurashid" "$BIN/kurashi" "$W/"
pids=()
PTR_PID=""
cleanup() {
  if [ -n "$PTR_PID" ]; then exec 7>&- || true; wait "$PTR_PID" 2>/dev/null || true; fi
  for p in "${pids[@]}"; do kill "$p" 2>/dev/null || true; done
  for p in "${pids[@]}"; do wait "$p" 2>/dev/null || true; done
  "$ROOT/tools/bench/sandbox.sh" stop "$NAME" >/dev/null || true
}
trap cleanup EXIT

export XDG_CONFIG_HOME=$R/xdg/config XDG_STATE_HOME=$R/xdg/state \
       XDG_DATA_HOME=$R/xdg/data XDG_CACHE_HOME=$R/xdg/cache KURASHI_DATA_DIR=$ROOT LC_ALL=C.UTF-8 \
       KURASHI_WEBDOCK_DEBUG=1
mkdir -p "$XDG_CONFIG_HOME/kurashi" "$XDG_STATE_HOME" "$XDG_DATA_HOME" "$XDG_CACHE_HOME"
# Session 33: the desktop's light or dark, as the portal tells it (a stand-in portal on the sandbox's bus when a python with
# dbus-python and pygobject is given: FAKE_PORTAL_PY); the shell's own scheme reaches it through the gsettings export.
SCHEME_FILE=$R/scheme
echo light > "$SCHEME_FILE"
if [ -n "${FAKE_PORTAL_PY:-}" ]; then
  "$FAKE_PORTAL_PY" "$ROOT/tools/bench/fake_portal.py" "$SCHEME_FILE" > "$R/portal.log" 2>&1 &
  pids+=("$!")
  for _ in $(seq 20); do grep -q 'fake_portal: up' "$R/portal.log" 2>/dev/null && break; sleep 0.25; done
fi
printf 'theme.style = "washi"\n' > "$XDG_CONFIG_HOME/kurashi/config.toml"
HOSTLOG=$XDG_STATE_HOME/kurashi/webdock/host-web.log
K() { timeout 10 "$W/kurashi" "$@"; }
BG='#8fb8c8'
swaymsg output '*' bg "$BG" solid_color >/dev/null 2>&1 || true
SW=$(swaymsg -t get_outputs -r | jq -r '.[] | select(.name == "HEADLESS-1") | .rect.width')
SH=$(swaymsg -t get_outputs -r | jq -r '.[] | select(.name == "HEADLESS-1") | .rect.height')

# One field of mod.webdock: doc <python expression over d>.
doc() { K --json sub mod.webdock --count 0 | python3 -c "import json,sys; d=json.loads(sys.stdin.readline()); d=d.get('data', d); print($1)"; }
wait_doc() {  # wait_doc <expression that prints True> <seconds>
  local i
  for i in $(seq $(($2 * 4))); do [ "$(doc "$1" 2>/dev/null)" = True ] && return 0; sleep 0.25; done
  return 1
}
# The colour of one pixel of the screen as "r g b" (P6 PPM from grim).
cat > "$W/px.py" <<'PY'
import sys
import os, sys
sys.path.insert(0, os.environ["KIT"])  # tools/testkit (python3 -I ignores PYTHONPATH)
from px import read_ppm
_, _, raster = read_ppm(sys.argv[1])
p = raster[:3]
want = tuple(int(sys.argv[2].lstrip("#")[k:k + 2], 16) for k in (0, 2, 4))
print("match" if max(abs(p[k] - want[k]) for k in range(3)) <= 12 else "other #%02x%02x%02x" % tuple(p))
PY
px_is() { timeout 20 grim -g "$1,$2 1x1" -t ppm "$W/px.ppm"; python3 -I "$W/px.py" "$W/px.ppm" "$3"; }
wait_px() {  # wait_px <x> <y> <#rrggbb> <seconds>
  local i v
  for i in $(seq $(($4 * 2))); do v=$(px_is "$1" "$2" "$3"); [ "$v" = match ] && return 0; sleep 0.5; done
  fail "pixel $1,$2 is not $3 ($v)"
}
geom() { grep 'sidebar-geom' "$R/qs.log" | tail -1 | sed 's/.*sidebar-geom //'; }
last_window() { grep -oE 'sidebar-window (up|down) [a-z]+' "$R/qs.log" | tail -1; }
wait_window() {
  for _ in $(seq 40); do last_window | grep -q "sidebar-window $1" && return 0; sleep 0.25; done
  fail "the sidebar window is not $1 (last: $(last_window))"
}
panel_place() { { grep -F 'webdock-panel place ' "$R/qs.log" || true; } | tail -1 | sed 's/.*webdock-panel place //'; }
side_line() {  # the host's last sidebar geometry line for the pin $1
  { grep -F "webdock-debug side $1 win " "$HOSTLOG" 2>/dev/null || true; } | tail -1 | sed 's/.*webdock-debug side //'
}
count() { grep -c -F -- "$1" "$2" 2>/dev/null || true; }
qml_errors() {
  local f
  for f in "$R/qs.log" "$HOSTLOG"; do
    if grep -E 'TypeError|ReferenceError|is not a type|is not defined|Cannot assign|Binding loop|caused by' "$f" 2>/dev/null \
        | grep -v 'Unable to assign \[undefined\]' >/dev/null; then
      grep -E 'TypeError|ReferenceError|is not a type|is not defined|Cannot assign|Binding loop|caused by' "$f" | head -20 >&2
      fail "QML problems in $f"
    fi
  done
}
ptr() { echo "$*" >&7; sleep 0.5; }

# ---- 1. the daemon, the mod, the pins, the tab; then the shell ----
env DBUS_SYSTEM_BUS_ADDRESS="unix:path=$R/no-system-bus" PULSE_SERVER="unix:$R/no-pulse/native" \
    PULSE_RUNTIME_PATH="$R/no-pulse" "$W/kurashid" >> "$R/server.log" 2>&1 &
pids+=("$!")
for _ in $(seq 100); do [ -S "$KURASHI_SOCKET" ] && K ping >/dev/null 2>&1 && break; sleep 0.1; done
K ping >/dev/null 2>&1 || fail "kurashid did not come up ($R/server.log)"
K act mod.enable '{"id":"webdock"}' >/dev/null || fail "mod.enable webdock"
K set mods.webdock.pins "[{\"id\":\"site\",\"title\":\"Site\",\"target\":\"$PAGES/site.html#sidebar\"},{\"id\":\"other\",\"title\":\"Other\",\"target\":\"$PAGES/other.html\"}]" >/dev/null \
  || fail "the pins were refused"
K set sidebar.left.sections '["mod:webdock:webdock"]' >/dev/null || fail "sidebar.left.sections = [mod:webdock:webdock] was refused (the tab is not offered)"
ok "the dock's panel is offered as a left tab (sidebar.left.sections accepted)"

: > "$R/qs.log"
env -u KURASHI_SOCKET KURASHI_SIDEBAR_GEOMETRY=1 qs -p "$ROOT/frontend" >> "$R/qs.log" 2>&1 &
pids+=("$!")
for _ in $(seq 100); do grep -q 'hello.*frontend' "$R/server.log" && break; sleep 0.1; done
grep -q 'hello.*frontend' "$R/server.log" || fail "the frontend never said hello ($R/qs.log)"
sleep 3
rm -f "$W/ptr"; mkfifo "$W/ptr"
python3 -I "$ROOT/tools/bench/wl_pointer.py" --serve < "$W/ptr" >> "$W/ptr.log" 2>&1 &
PTR_PID=$!
exec 7> "$W/ptr"

K act sidebar.toggle '{"side":"left","output":"HEADLESS-1"}' >/dev/null
wait_window up
for _ in $(seq 40); do grep 'sidebar-tab ' "$R/qs.log" | tail -1 | grep -q 'mod:webdock:webdock true mod:webdock:webdock=ok' && break; sleep 0.25; done
grep 'sidebar-tab ' "$R/qs.log" | tail -1 | grep -q 'mod:webdock:webdock true mod:webdock:webdock=ok' \
  || fail "the left sidebar does not show the dock's tab ($(grep 'sidebar-tab ' "$R/qs.log" | tail -1))"
ok "the left sidebar shows the web dock tab"

wait_doc "d.get('sidebar', {}).get('pin') == 'site' and 'place' in d.get('sidebar', {})" 10 \
  || fail "the panel never reported its place ($(doc "d.get('sidebar')"))"
wait_doc "d['host']['state'] == 'ready'" 60 || fail "the host never got ready: $(doc "d['host']") ($HOSTLOG)"
wait_doc "[p for p in d['pins'] if p['id'] == 'site'][0].get('loaded') == True" 60 || fail "the page never loaded"
for _ in $(seq 40); do [ -n "$(side_line site)" ] && grep -q 'webdock-debug side shown' "$HOSTLOG" && break; sleep 0.25; done
[ -n "$(side_line site)" ] || fail "the host did not show the page in its sidebar window ($HOSTLOG)"
sleep 1

# The panel's report: <output> <side> <inset> <top> <w> <h> panel <pw> <ph> at <pinset> <ptop> pitch <pitch>
read -r OUT SIDE IN TOP WW WH _ PW PH _ PIN PTOP _ PITCH <<< "$(panel_place)"
# The sidebar: <out> <side> <style> win <w> <h> frame <x,y,w,h> bar <edge> <h> gap <g> …
read -r _ _ _ _ SBW SBH _ FR _ BEDGE BARH _ <<< "$(geom)"
IFS=, read -r FX FY FW FH <<< "$FR"
[ "$OUT" = HEADLESS-1 ] && [ "$SIDE" = left ] || fail "the panel placed itself on '$OUT $SIDE'"
[ "$WW" = "$PW" ] || fail "the page area is $WW px wide, the panel $PW: it does not span the pane"
PAD=$(( PIN - FX ))
[ "$PAD" -ge 0 ] && [ "$PAD" -le 32 ] || fail "the panel sits $PAD px into the column (inset $PIN, column x $FX)"
[ "$(( PIN + PW + PAD ))" = "$(( FX + FW ))" ] || fail "the pane is not the column less its padding ($PIN+$PW+$PAD vs $FX+$FW)"
# The page area's `top` counts from the output's top (session 32: zones ignored, the bar's height in it); the panel's own
# logged place (`at`, Placement's origin) from the usable area's top, under a top bar of BARH px (UY).
OY=0
UY=0
[ "$BEDGE" = top ] && UY=$BARH
[ "$(( OY + TOP + WH ))" = "$(( FY + FH - PAD ))" ] \
  || fail "the page area ends at $(( OY + TOP + WH )), the pane at $(( FY + FH - PAD )): it does not take the full height"
# The host: site win <w> <h> page <x> <y> <w> <h> place …
read -r _ _ HW HH _ PX PY PGW PGH _ <<< "$(side_line site)"
[ "$HW" = "$WW" ] && [ "$HH" = "$WH" ] || fail "the host's window is ${HW}x$HH, the page area ${WW}x$WH"
[ "$PX" = 0 ] && [ "$PGW" = "$HW" ] && [ "$(( PY + PGH ))" = "$HH" ] \
  || fail "the page does not fill the window under its navigation row (page $PX $PY ${PGW}x$PGH in ${HW}x$HH)"
[ "$PY" -le 64 ] || fail "the navigation row over the page is $PY px tall"
ok "the page fills the pane: area ${WW}x$WH at $IN,$TOP in a ${SBW}x$SBH sidebar (column $FR, padding $PAD); host window ${HW}x$HH, page ${PGW}x$PGH under a $PY px row"
# The page's own colour, on screen, in the middle of the area (the sidebar sits under a top bar of BARH px).
OY=0   # (session 32: the place is on the output, zones ignored — the bar's height is in `top`)
CX=$(( IN + WW / 2 )); CY=$(( OY + TOP + WH * 3 / 4 ))
wait_px "$CX" "$CY" '#2b3a55' 10
ok "the page is on screen inside the sidebar ($CX,$CY is the page's colour)"
grep -q 'webdock-debug page site active' "$HOSTLOG" || fail "the page was not made active"
sleep 1
timeout 20 grim -g "0,0 $(( SBW + 140 ))x$SH" "$SHOTS/sidebar-washi.png" && ok "shot mods/webdock/shots/sidebar-washi.png"
qml_errors

# ---- 2. a click on the second pin's key switches the page ----
ptr click $(( PIN + PITCH + 20 )) $(( UY + PTOP + 20 )) left
wait_doc "d['sidebar'].get('pin') == 'other'" 10 || fail "the click on the second pin did not switch ($(doc "d.get('sidebar')"))"
for _ in $(seq 60); do [ -n "$(side_line other)" ] && break; sleep 0.25; done
[ -n "$(side_line other)" ] || fail "the host did not move to the other pin"
wait_doc "[p for p in d['pins'] if p['id'] == 'other'][0].get('loaded') == True" 30 || fail "the other page never loaded"
wait_px "$CX" "$CY" '#3a2b45' 10
grep -q 'webdock-debug page site frozen' "$HOSTLOG" || fail "the first page was not frozen when it left"
[ "$(doc "sorted(d['keep'])")" = "['other', 'site']" ] || fail "both pages should stay loaded: keep = $(doc "d['keep']")"
ok "a click on the second pin shows its page in the sidebar; the first stays loaded, frozen"

# ---- 2b. last opened wins (W73, I488 (4)): the edge opened on the sidebar's pin takes the page; Show here brings it back ----
L0=$(count 'sent webdock.host.loaded {"pin":"other"}' "$HOSTLOG")
hid0=$(count 'webdock-debug side hidden' "$HOSTLOG")
shown0=$(count 'webdock-debug side shown' "$HOSTLOG")
K act webdock.pin '{"on":true}' >/dev/null || fail "webdock.pin refused"   # (the edge card stays while the pointer is away)
K act webdock.open '{"pin":"other"}' >/dev/null || fail "webdock.open other refused"
wait_doc "d['sidebar'].get('elsewhere') == 'edge' and 'elsewhere' not in d" 5 \
  || fail "the daemon does not give the page to the edge opened last ($(doc "(d.get('elsewhere'), d['sidebar'].get('elsewhere'))"))"
for _ in $(seq 40); do [ "$(count 'webdock-debug side hidden' "$HOSTLOG")" -gt "$hid0" ] && break; sleep 0.25; done
[ "$(count 'webdock-debug side hidden' "$HOSTLOG")" -gt "$hid0" ] || fail "the sidebar's window kept the page"
for _ in $(seq 40); do grep -qF "webdock-panel notice This page is shown at the screen's edge" "$R/qs.log" && break; sleep 0.25; done
grep -qF "webdock-panel notice This page is shown at the screen's edge" "$R/qs.log" || fail "the sidebar does not say the page is at the edge"
wait_px $(( SW - 56 - 206 )) $(( SH * 2 / 3 + 40 )) '#3a2b45' 15
ok "the edge opened on the sidebar's pin shows its page; the sidebar says where it is"
for _ in $(seq 40); do grep -qF 'webdock-panel here-side ' "$R/qs.log" && break; sleep 0.25; done
read -r HX HY <<< "$({ grep -F 'webdock-panel here-side ' "$R/qs.log" || true; } | tail -1 | sed 's/.*webdock-panel here-side //')"
[ -n "$HX" ] || fail "the sidebar's notice has no Show here key"
ptr move "$HX" $(( UY + HY ))
ptr click "$HX" $(( UY + HY )) left
wait_doc "d.get('elsewhere') == 'sidebar' and 'elsewhere' not in d['sidebar']" 5 \
  || fail "Show here did not bring the page to the sidebar ($(doc "(d.get('elsewhere'), d['sidebar'].get('elsewhere'))"))"
for _ in $(seq 40); do [ "$(count 'webdock-debug side shown' "$HOSTLOG")" -gt "$shown0" ] && break; sleep 0.25; done
[ "$(count 'webdock-debug side shown' "$HOSTLOG")" -gt "$shown0" ] || fail "the sidebar's window did not take the page back"
wait_px "$CX" "$CY" '#3a2b45' 10
[ "$(count 'sent webdock.host.loaded {"pin":"other"}' "$HOSTLOG")" = "$L0" ] || fail "moving the page between the sidebar and the edge reloaded it"
K act webdock.hide >/dev/null
K act webdock.pin '{"on":false}' >/dev/null
ok "Show here in the sidebar brings the page back from the edge, with no reload"
qml_errors

# ---- 2c. W76 (docs/ux/webdock.md "Round three"): "+" in the sidebar's row opens a temporary page with its address field;
# Esc in the empty field drops it (the sidebar shows a pin again) ----
for _ in $(seq 40); do grep -qF 'webdock-panel addkey-side ' "$R/qs.log" && break; sleep 0.25; done
read -r AX AY <<< "$({ grep -F 'webdock-panel addkey-side ' "$R/qs.log" || true; } | tail -1 | sed 's/.*webdock-panel addkey-side //')"
[ -n "${AX:-}" ] || fail "the sidebar's row logged no + key"
ptr move "$AX" $(( UY + AY ))
ptr click "$AX" $(( UY + AY )) left
wait_doc "d['sidebar'].get('pin', '').startswith('browse-') and [p for p in d['pins'] if p['id'] == d['sidebar']['pin']][0].get('temporary') == True" 5 \
  || fail "+ did not open a temporary page in the sidebar ($(doc "d.get('sidebar')"))"
TMP=$(doc "d['sidebar']['pin']")
for _ in $(seq 40); do grep -qF "webdock-debug field $TMP open" "$HOSTLOG" && break; sleep 0.25; done
grep -qF "webdock-debug field $TMP open" "$HOSTLOG" || fail "the temporary page's address field did not open ($HOSTLOG)"
[ "$(doc "'$TMP' in [p['id'] for p in d['pins']]")" = True ] || fail "the temporary page is not served"
timeout 10 python3 -I "$ROOT/tools/bench/wl_keys.py" escape >/dev/null 2>&1 || fail "the keyboard did not press Esc"
wait_doc "'$TMP' not in [p['id'] for p in d['pins']] and not d['sidebar'].get('pin', '').startswith('browse-')" 5 \
  || fail "Esc in the empty field did not drop the temporary page ($(doc "d.get('sidebar')"))"
K act webdock.sidebar_select '{"pin":"other"}' >/dev/null
wait_doc "d['sidebar'].get('pin') == 'other'" 5 || fail "the sidebar did not take its pin back"
wait_px "$CX" "$CY" '#3a2b45' 10
ok "+ in the sidebar opens a temporary page with its address field (focused); Esc in the empty field drops it"
qml_errors

# ---- 3. closing the sidebar hides the page: unmapped, no frames, frozen, kept ----
hid0=$(count 'webdock-debug side hidden' "$HOSTLOG")
K act sidebar.toggle '{"side":"left"}' >/dev/null
wait_window down
for _ in $(seq 40); do [ "$(count 'webdock-debug side hidden' "$HOSTLOG")" -gt "$hid0" ] && break; sleep 0.25; done
[ "$(count 'webdock-debug side hidden' "$HOSTLOG")" -gt "$hid0" ] || fail "the host's sidebar window did not unmap"
wait_doc "'place' not in d.get('sidebar', {}) and d['sidebar'].get('pin') == 'other'" 5 \
  || fail "the daemon still places the sidebar ($(doc "d.get('sidebar')"))"
grep -q 'webdock-debug page other frozen' "$HOSTLOG" || fail "the page was not frozen when the sidebar closed"
sleep 1
f0=$(count 'webdock-debug side frame' "$HOSTLOG")
sleep 3
f1=$(count 'webdock-debug side frame' "$HOSTLOG")
[ "$f1" = "$f0" ] || fail "the host's sidebar window drew $(( f1 - f0 )) frames in 3 s after the sidebar closed"
[ "$(doc "sorted(d['keep'])")" = "['other', 'site']" ] || fail "closing destroyed a page: keep = $(doc "d['keep']")"
[ "$(doc "d['host']['state']")" = ready ] || fail "closing stopped the host"
wait_px "$CX" "$CY" "$BG" 5
ok "closing the sidebar unmaps the page's window (0 frames in 3 s), freezes the page and keeps it loaded"
qml_errors

# ---- 4. the sekai look ----
K set theme.style '"sekai"' >/dev/null || fail "theme.style sekai"
sleep 2
K act sidebar.toggle '{"side":"left","output":"HEADLESS-1"}' >/dev/null
wait_window up
wait_px "$CX" "$CY" '#3a2b45' 15
sleep 1.5
read -r _ _ _ _ SBW _ <<< "$(geom)"
timeout 20 grim -g "0,0 $(( SBW + 140 ))x$SH" "$SHOTS/sidebar-sekai.png" && ok "shot mods/webdock/shots/sidebar-sekai.png"
qml_errors

# ---- 5. a right-sidebar section: the same page, placed from the right edge ----
K act sidebar.close >/dev/null
wait_window down
K set sidebar.right.sections '["header", "mod:webdock:webdock"]' >/dev/null || fail "sidebar.right.sections with the dock's section was refused"
p0=$(count 'webdock-panel place HEADLESS-1 right ' "$R/qs.log")
K act sidebar.toggle '{"side":"right","output":"HEADLESS-1"}' >/dev/null
wait_window up
for _ in $(seq 40); do [ "$(count 'webdock-panel place HEADLESS-1 right ' "$R/qs.log")" -gt "$p0" ] && break; sleep 0.25; done
[ "$(count 'webdock-panel place HEADLESS-1 right ' "$R/qs.log")" -gt "$p0" ] || fail "the right section never placed its page"
read -r _ _ IN TOP WW WH _ <<< "$(panel_place)"
read -r _ _ _ _ _ _ _ _ _ BEDGE BARH _ <<< "$(geom)"
OY=0   # (session 32: the place is on the output, zones ignored — the bar's height is in `top`)
wait_doc "d['sidebar'].get('place', {}).get('side') == 'right'" 5 || fail "the daemon did not take the right placement"
wait_px $(( SW - IN - WW / 2 )) $(( OY + TOP + WH / 2 )) '#3a2b45' 15
ok "a right-sidebar section shows the page in its area (${WW}x$WH, $IN px from the right edge)"
K act sidebar.close >/dev/null
wait_window down
qml_errors

# ---- 5b. K183 (session 38, the user: the YouTube page "does reach over the edge with its own bottom bar"): a section of
# the top sidebar across the whole edge — the page lies inside the sheet and shows ----
K set sidebar.top.sections '["mod:webdock:webdock"]' >/dev/null || fail "sidebar.top.sections with the dock's section was refused"
K set sidebar.top.span '"full"' >/dev/null
p0=$(count 'webdock-panel place HEADLESS-1 ' "$R/qs.log")
K act sidebar.toggle '{"side":"top","output":"HEADLESS-1"}' >/dev/null
wait_window up
for _ in $(seq 40); do [ "$(count 'webdock-panel place HEADLESS-1 ' "$R/qs.log")" -gt "$p0" ] && break; sleep 0.25; done
[ "$(count 'webdock-panel place HEADLESS-1 ' "$R/qs.log")" -gt "$p0" ] || fail "the top section never placed its page"
read -r _ _ IN TOP WW WH _ <<< "$(panel_place)"
IFS=, read -r FX FY FW FH <<< "$(grep 'sidebar-geom HEADLESS-1 top ' "$R/qs.log" | tail -1 | grep -oE 'frame [0-9,-]+' | cut -d' ' -f2)"
[ "$IN" -ge "$FX" ] && [ "$TOP" -ge "$FY" ] && [ $(( IN + WW )) -le $(( FX + FW )) ] && [ $(( TOP + WH )) -le $(( FY + FH )) ] \
  || fail "the top section's page ${WW}x$WH at $IN,$TOP is not inside the sheet ${FW}x$FH at $FX,$FY"
# (a top or bottom sidebar's page is placed as a left one's: from the left edge and the top — the host's anchoring)
wait_doc "d['sidebar'].get('place', {}).get('top') == $TOP" 5 || fail "the daemon did not take the top sheet's placement"
wait_px $(( IN + WW / 2 )) $(( TOP + WH / 2 )) '#3a2b45' 15
ok "a top-sidebar section shows the page inside the sheet (${WW}x$WH at $IN,$TOP; the sheet ${FW}x$FH at $FX,$FY)"
K act sidebar.close >/dev/null
wait_window down
K set sidebar.top.sections '[]' >/dev/null

# ---- 6. pinned (session 32, the user: "pinned in web dock mode it loads forever"): the page shows in a pinned column ----
p0=$(count 'webdock-panel place HEADLESS-1 right ' "$R/qs.log")
K set sidebar.right.visibility '"always"' >/dev/null || fail "sidebar.right.visibility always was refused"
wait_window up
for _ in $(seq 60); do [ "$(count 'webdock-panel place HEADLESS-1 right ' "$R/qs.log")" -gt "$p0" ] && break; sleep 0.25; done
[ "$(count 'webdock-panel place HEADLESS-1 right ' "$R/qs.log")" -gt "$p0" ] || fail "the pinned section never placed its page"
read -r _ _ IN TOP WW WH _ <<< "$(panel_place)"
read -r _ _ _ _ _ _ _ _ _ BEDGE BARH _ <<< "$(geom)"
OY=0   # (session 32: the place is on the output, zones ignored — the bar's height is in `top`)
wait_doc "d['sidebar'].get('place', {}).get('side') == 'right'" 5 || fail "pinned: the daemon did not take the placement"
wait_px $(( SW - IN - WW / 2 )) $(( OY + TOP + WH / 2 )) '#3a2b45' 15 || fail "pinned: the page is not on screen (still loading?)"
timeout 20 grim -g "$(( SW - IN - WW - 40 )),0 $(( IN + WW + 40 ))x$SH" "$SHOTS/sidebar-pinned.png" && ok "shot mods/webdock/shots/sidebar-pinned.png"
ok "a pinned sidebar shows the page in its area (${WW}x$WH, $IN px from the right edge)"
K set sidebar.right.visibility '"hidden"' >/dev/null
wait_window down

# ---- 7. hover (session 32, the user: "the sidebar closes as soon as the pointer is on the web content"): a sidebar opened by
# its edge stays while the pointer rests on the page (another process's window), and goes once the pointer leaves both ----
K set sidebar.left.visibility '"hover"' >/dev/null || fail "sidebar.left.visibility hover was refused"
sleep 1
p0=$(count 'webdock-panel place HEADLESS-1 left ' "$R/qs.log")
ptr move 1 $(( SH / 2 ))
sleep 0.3
ptr move 0 $(( SH / 2 ))
wait_window up
for _ in $(seq 60); do [ "$(count 'webdock-panel place HEADLESS-1 left ' "$R/qs.log")" -gt "$p0" ] && break; sleep 0.25; done
read -r _ _ IN TOP WW WH _ <<< "$(panel_place)"
ptr move $(( IN + WW / 2 )) $(( TOP + WH / 2 ))
wait_doc "d['sidebar'].get('hover') == True" 5 || fail "hover: the host did not report the pointer on the page ($(doc "d.get('sidebar')"))"
sleep 2
last_window | grep -q 'sidebar-window up' || fail "hover: the sidebar closed with the pointer on its page"
ok "hover: the sidebar stays while the pointer rests on the web page"
ptr move $(( SW / 2 )) $(( SH / 2 ))
wait_window down
ok "hover: off the page and the column, the sidebar goes"
K set sidebar.left.visibility '"hidden"' >/dev/null
wait_window down

if [ -z "${FAKE_PORTAL_PY:-}" ]; then
  echo "test-sidebar: note: step 8 (light or dark) needs FAKE_PORTAL_PY (a python with dbus-python and pygobject); skipped"
  qml_errors
  echo "test-sidebar: PASS"
  exit 0
fi
# ---- 8. light or dark (session 33, the user: the scheme "is not shared with the embedded browser"): a page's
# `prefers-color-scheme` follows the desktop's scheme — the portal's, which the shell's gsettings export sets (here a
# stand-in portal: the scheme file) — live, with no reload ----
K set mods.webdock.pins "[{\"id\":\"site\",\"title\":\"Site\",\"target\":\"$PAGES/site.html#sidebar\"},{\"id\":\"other\",\"title\":\"Other\",\"target\":\"$PAGES/other.html\"},{\"id\":\"scheme\",\"title\":\"Scheme\",\"target\":\"$PAGES/scheme.html\"}]" >/dev/null \
  || fail "the scheme pin was refused"
K set theme.colors.scheme '"light"' >/dev/null || fail "theme.colors.scheme light"
sleep 1.5
K act sidebar.toggle '{"side":"left","output":"HEADLESS-1"}' >/dev/null
wait_window up
K act webdock.sidebar_select '{"pin":"scheme"}' >/dev/null || fail "webdock.sidebar_select scheme"
wait_doc "[p for p in d['pins'] if p['id'] == 'scheme'][0].get('loaded') == True" 30 || fail "the scheme page never loaded"
for _ in $(seq 40); do [ -n "$(panel_place)" ] && break; sleep 0.25; done
read -r _ _ IN TOP WW WH _ <<< "$(panel_place)"
SX=$(( IN + WW / 2 )); SY=$(( TOP + WH / 2 ))
wait_px "$SX" "$SY" '#f2f0e6' 15
ok "light: the page is light (prefers-color-scheme: light)"
K set theme.colors.scheme '"dark"' >/dev/null || fail "theme.colors.scheme dark"
echo dark > "$SCHEME_FILE"
wait_px "$SX" "$SY" '#14161a' 15
ok "dark: the same page turns dark, live, with no reload"
K set theme.colors.scheme '"light"' >/dev/null
echo light > "$SCHEME_FILE"
wait_px "$SX" "$SY" '#f2f0e6' 15
ok "and light again"
K act sidebar.close >/dev/null
wait_window down
qml_errors
echo "test-sidebar: PASS"
