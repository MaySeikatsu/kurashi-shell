#!/usr/bin/env bash
# The screen time mod in the REAL shell (W104, docs/ux/screen-time.md "Definition of done"), invisibly: the real kurashid
# and the real Quickshell frontend in the headless sway sandbox (motion off), two foot windows with app ids of their own
# (st.alpha, st.beta). Each check is read back from the daemon's document, the export's file or the frontend's log:
#   1. the mod counts the focused window: alpha, then beta, then alpha again — the seconds land on each app;
#   2. the glance is drawn in the bar (its pixels change from the empty end zone) and names the time in its label;
#   3. pause stops the count (state "paused", the totals stand), resume starts it again;
#   4. privacy hides the app names in the document; showing them brings them back;
#   5. `screentime.show` opens the panel on Day and on Week (runtime.ui names it), shots for the record;
#   6. the export lands in the sandbox's Downloads, readable by the user only;
#   7. no QML warning from the mod, no panic in kurashid's log.
# The review shots are taken on nested niri (mods/screentime/test/shots-niri.sh).
#   KURASHI_BIN_DIR=<dir with kurashid and kurashi> timeout 600 nix develop -c mods/screentime/test/test-screentime.sh [name]
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
. "$ROOT/frontend/test-lib.sh"
TEST=test-screentime
SB=${1:-w104-screentime}
BIN=${KURASHI_BIN_DIR:-${CARGO_TARGET_DIR:-$ROOT/target}/debug}
SHOTS=$ROOT/mods/screentime/shots
mkdir -p "$SHOTS"

# A run starts from nothing (no history, no logs of an earlier run): frontend/test-lib.sh's real shell (I646), with a
# home that has a Downloads folder.
real_sandbox "$SB"
trap real_stop EXIT
mkdir -p "$HOME/Downloads"
# st <python expression on d, the document>: 0 while it holds.
st() { is mod.screentime "$1"; }
ms_of() { tk_ipc mod.screentime | python3 -I -c "import json,sys; d = json.load(sys.stdin); print(next((a['ms'] for a in d['today']['apps'] if a['app'] == '$1'), 0))"; }

# The idle watch on with its timeouts far away (nothing dims during the run); the glance at the bar's end.
cat > "$XDG_CONFIG_HOME/kurashi/config.toml" <<TOML
idle.enabled = true
idle.dim_after = 7200
idle.lock_after = 7200
idle.screen_off_after = 7200
edges.top.end = ["mod:screentime:screentime", "clock"]
edges.top.start = ["workspaces"]
edges.top.center = ["island"]
theme.motion.profile = "none"
theme.style = "sekai"
theme.colors.scheme = "dark"
TOML
real_daemon
swaymsg output '*' bg '#8fb8c8' solid_color >/dev/null 2>&1 || true
blank=$(screen_hash "1900,8 660x24")
K act mod.enable '{"id": "screentime"}' >/dev/null || die "mod.enable screentime failed"
wait_until 20 st 'd.get("available") is True' || die "mod.screentime is not served"
real_frontend

echo "-- 1. the focused window is counted"
swaymsg exec "foot --app-id=st.alpha" >/dev/null
swaymsg exec "foot --app-id=st.beta" >/dev/null
wait_until 15 bash -c "swaymsg -t get_tree | grep -q '\"app_id\": \"st.beta\"'" || die "the foot windows did not open"
# focus <app id>: sway focuses its window; the daemon's document follows (the count's own reading of svc.workspaces).
focus() {
  swaymsg "[app_id=\"$1\"] focus" >/dev/null
  wait_until 5 st "d.get('app') == '$1'" || echo "focus: the document did not follow to $1"
  echo "focused $1: alpha $(ms_of st.alpha) ms, beta $(ms_of st.beta) ms"
}
focus st.alpha
command sleep 4   # (measured: not at the machine's pace)
focus st.beta
command sleep 3
focus st.alpha
command sleep 2
# (a running stretch reaches the document on the minute; the change of focus credits it at once)
focus st.beta
A=$(ms_of st.alpha) B=$(ms_of st.beta)
ok "$(holds test "$A" -ge 5000 -a "$A" -le 9000)" "count: alpha has its 6 s ($A ms)"
ok "$(holds test "$B" -ge 2500 -a "$B" -le 5000)" "count: beta has its 3 s ($B ms)"
ok "$(holds st 'd["state"] == "counting" and d["today"]["pickups"] >= 1 and d["today"]["total_ms"] >= 8000')" "count: counting, a pickup, the total"

echo "-- 2. the glance"
wait_settled 5 0.6 "1900,8 660x24"
ok "$(holds test "$(screen_hash "1900,8 660x24")" != "$blank")" "glance: drawn in the bar's end zone"
grim -g "1900,0 660x40" "$SHOTS/suite-glance.png"

echo "-- 3. pause and resume"
K act screentime.pause '{"on": true}' >/dev/null
wait_until 5 st 'd["state"] == "paused"' || true
P1=$(ms_of st.alpha)
sleep 2
P2=$(ms_of st.alpha)
ok "$(holds st 'd["state"] == "paused"')" "pause: the state says paused"
ok "$(holds test "$P1" = "$P2")" "pause: nothing counted while paused ($P1 = $P2 ms)"
K act screentime.pause '{"on": false}' >/dev/null
focus st.alpha
sleep 2
# (the document follows a running stretch on the minute; a change of focus credits it at once)
focus st.beta
ok "$(holds test "$(ms_of st.alpha)" -ge "$((P2 + 1500))")" "resume: alpha counts again"

echo "-- 4. privacy"
K act screentime.privacy '{"on": true}' >/dev/null
ok "$(holds wait_until 5 st 'd.get("hidden") == "manual" and d["today"]["apps"] == [] and "app" not in d')" "privacy: no app names in the document"
K act screentime.privacy '{"on": false}' >/dev/null
ok "$(holds wait_until 5 st '"hidden" not in d and len(d["today"]["apps"]) == 2')" "privacy: the names come back"

echo "-- 5. the panel"
CARD="1300,30 1260x900"
K act screentime.show '{"tab": "day"}' >/dev/null
panel_open() { tk_ipc runtime.ui | grep -q '"mod:screentime:screentime"'; }
ok "$(holds wait_until 10 panel_open)" "panel: screentime.show opens it"
ok "$(holds st 'd["view"]["tab"] == "day" and d["view"]["seq"] >= 1')" "panel: on the Day tab"
wait_settled 6 0.6 "$CARD"
grim -g "$CARD" "$SHOTS/suite-day.png"
K act screentime.show '{"tab": "week"}' >/dev/null
ok "$(holds wait_until 5 st 'd["view"]["tab"] == "week"')" "panel: on the Week tab"
wait_settled 6 0.6 "$CARD"
grim -g "$CARD" "$SHOTS/suite-week.png"
K act ui.close '{}' >/dev/null 2>&1 || true

echo "-- 6. export"
OUTFILE=$(tk_ipc act screentime.export '{"format": "csv"}' | python3 -I -c "import json,sys; m = json.load(sys.stdin); print((m.get('data') or m).get('path', ''))" 2>/dev/null || true)
ok "$(holds test -f "$OUTFILE")" "export: written ($OUTFILE)"
ok "$(holds test "$(stat -c %a "$OUTFILE" 2>/dev/null)" = 600)" "export: readable by the user only"
ok "$(holds grep -q ',app:st.alpha,' "$OUTFILE")" "export: alpha's row is there"

echo "-- 7. the logs"
real_verdict screentime
