#!/usr/bin/env bash
# The mobile shell on one screen (W116, docs/ux/mobile.md), 1080x2340 at 3 = 360x780, with the real kurashid in the
# headless sway sandbox: every gesture with a pressed pointer drag (one of them taken back), every surface by keys, no
# frame at rest on any page, no target under 44 px, the daemon away and back, the screen turned with a panel open.
# Not here: a finger, a real lock (the sandbox has no PAM service: the pictures show it), on-screen keyboards of others.
#   KURASHI_BIN_DIR=<dir with kurashid and kurashi> nix develop -c frontends/mobile/test-mobile.sh [sandbox]
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
BIN=${KURASHI_BIN_DIR:-${CARGO_TARGET_DIR:-$ROOT/target}/debug}
TEST=test-mobile
. "$ROOT/frontends/mobile/dev/test-lib.sh"
trap mob_stop EXIT
mob_sandbox "${1:-${KURASHI_SB_PREFIX:-}mobile}"
swaymsg output HEADLESS-1 resolution 1080x2340 scale 3 >/dev/null
real_daemon
mob_start
start_pointer
start_keys
out=HEADLESS-1
ui() { is runtime.ui "$1"; }

ok "$(soon st 's["roles"]["main"] == "HEADLESS-1" and s["roles"]["companion"] == "" and s["screens"][0][5] == "narrow"')" "one narrow screen, a single shell"
ok "$(holds test "$(layers)" -le 3)" "surfaces mapped at rest: $(layers) (at most 3)"
still "Home at rest"
small "Home"

# ---- the shade, by hand ----
ptr draw 180,10 180,80 180,200 180,360 180,520 180,640
ok "$(soon ui 'd["panel"] == "quick"')" "a pull of the status bar opens the shade, and the daemon says so"
ok "$(soon st 's["sheets"]["shade"] == 1')" "it is all the way down"
small "the shade"
still "the shade open"
ptr draw 180,772 180,700 180,560 180,380 180,200
ok "$(soon ui 'd["panel"] == ""')" "the gesture bar shuts it"
ok "$(soon st 's["sheets"]["shade"] == 0')" "it is gone"
ptr draw 180,10 180,60 180,140 180,200 180,220 180,220 180,220 180,160 180,100 180,40 180,14 180,12 180,12
ok "$(soon st 's["sheets"]["shade"] == 0')" "a pull taken back leaves nothing open"
ok "$(holds ui 'd["panel"] == ""')" "and the daemon was never asked"
ptr click 180 10 left
ok "$(soon st 's["sheets"]["shade"] == 1')" "a tap on the status bar opens it"
K act ui.close >/dev/null
ok "$(soon st 's["sheets"]["shade"] == 0')" "the daemon's ui.close shuts it"
K act notifications.center >/dev/null
ok "$(soon st 's["sheets"]["shade"] == 1 and s["shadePage"] == "notices"')" "notifications.center opens it at the notices"
K act ui.close >/dev/null; soon st 's["sheets"]["shade"] == 0' >/dev/null

# ---- the drawer and an app ----
ptr draw 180,772 180,700 180,560 180,380 180,200
ok "$(soon ui 'd["launcher"] is True')" "a swipe up on Home opens the drawer"
ok "$(soon st 's["sheets"]["drawer"] == 1')" "it is all the way up"
still "the drawer open"
small "the drawer"
press f i r e f l y
ok "$(soon st 's["query"] == 7')" "typing searches"
press return
ok "$(LONG=20 soon is svc.workspaces '[w["app_id"] for w in d["windows"]] == ["demo.weather"]')" "Enter starts the first match"
ok "$(soon st 'max(s["sheets"].values()) == 0')" "the drawer went"
still "an app over Home"
ptr draw 180,772 180,740 180,650 180,500 180,350
ok "$(soon is svc.workspaces 'any(w["focused"] and not w["occupied"] for w in d["outputs"]["HEADLESS-1"])')" "a swipe up from the app goes home"
K act launcher.launch '{"id": "demo.notes"}' >/dev/null
LONG=20 soon is svc.workspaces 'len(d["windows"]) == 2' >/dev/null
sleep 1
foc() { is svc.workspaces "[w['app_id'] for w in d['windows'] if w['focused']] == ['$1']"; }
ok "$(soon foc demo.notes)" "the second app has the focus"
ptr draw 180,770 150,770 110,770 60,770
sleep 0.3
ptr draw 100,770 140,770 200,770 260,770
ok "$(soon foc demo.weather)" "a swipe along the gesture bar goes to the previous window"

# ---- tasks ----
rest=$(printf '180,650 %.0s' $(seq 40))
ptr draw 180,772 180,740 180,700 $rest
ok "$(soon st 's["sheets"]["tasks"] == 1')" "a swipe up that rests opens the tasks"
sleep 0.8
still "the tasks open"
small "the tasks"
ptr draw 120,420 120,380 120,320 120,250 120,180 120,120
ok "$(soon is svc.workspaces 'len(d["windows"]) == 1')" "a swipe up on a card closes its window"
mob tasks; soon st 's["sheets"]["tasks"] == 0' >/dev/null
mob home; sleep 1

# ---- keys alone ----
ptr click 180 220 left
press f
ok "$(soon st 's["sheets"]["drawer"] == 1 and s["query"] == 1')" "a letter on Home starts a search with it"
press escape
ok "$(soon st 's["query"] == 0 and s["sheets"]["drawer"] == 1')" "Esc clears the words"
press escape
ok "$(soon st 's["sheets"]["drawer"] == 0')" "and once more shuts the drawer"
K act quick.toggle >/dev/null; soon st 's["sheets"]["shade"] == 1' >/dev/null
press down
ok "$(soon st 's["keys"] is True')" "a key shows the focus"
ok "$(holds test "$(mob focus)" != '[]')" "something has it: $(mob focus)"
press right; press down; press down; press up
ok "$(holds test "$(mob focus)" != '[]')" "the arrows keep it: $(mob focus)"
press escape
ok "$(soon st 's["sheets"]["shade"] == 0')" "Esc shuts the shade"
K act session.menu >/dev/null
ok "$(soon st 's["sheets"]["session"] == 1')" "session.menu opens its sheet"
small "the session sheet"
press escape
ok "$(soon st 's["sheets"]["session"] == 0')" "Esc shuts it"
mob tasks; soon st 's["sheets"]["tasks"] == 1' >/dev/null; sleep 0.5
press right; press delete
ok "$(soon is svc.workspaces 'len(d["windows"]) == 0')" "Delete closes the marked window"
press escape
ok "$(soon st 's["sheets"]["tasks"] == 0')" "Esc shuts the tasks"
K act island.expand >/dev/null
ok "$(soon st 's["sheets"]["card"] == 1')" "the clock's card stands on a sheet"
press escape
ok "$(soon st 's["sheets"]["card"] == 0')" "Esc shuts it"

# ---- a level, a notice ----
K act osd.show '{"kind": "volume", "label": "Speakers", "icon": "volume_up", "value": 0.4}' >/dev/null
ok "$(soon test "$(sleep 0.4; layers $out)" -gt 3)" "a level shows"
ok "$(soon sh -c "[ \"\$(swaymsg -t get_outputs -r | jq '.[0].layer_shell_surfaces | length')\" -le 3 ]")" "and goes"

# ---- turned with a panel open ----
K act launcher.toggle >/dev/null; soon st 's["sheets"]["drawer"] == 1' >/dev/null
press f i; soon st 's["query"] == 2' >/dev/null
swaymsg output $out transform 90 >/dev/null
ok "$(soon st 's["screens"][0][5] == "wide" and s["sheets"]["drawer"] == 1 and s["query"] == 2')" "turned: wide, the drawer and its words are kept"
small "the drawer, wide"
swaymsg output $out transform normal >/dev/null
ok "$(soon st 's["screens"][0][5] == "narrow" and s["sheets"]["drawer"] == 1 and s["query"] == 2')" "turned back: nothing is lost"
press escape; press escape; soon st 's["sheets"]["drawer"] == 0' >/dev/null

# ---- the daemon away and back ----
kill "$DAEMON"; wait "$DAEMON" 2>/dev/null || true
ok "$(soon st 's["connected"] is False')" "without the daemon the shell says so"
echo "note: without the daemon: $(frames 10) frames in 10 s (the shared link's retry timer)"
real_daemon 7>&- 8>&-
ok "$(LONG=20 soon st 's["connected"] is True')" "with it back the note goes"
ok "$(soon layers_are -le 3)" "and the surfaces are what they were"
# ---- memory, in a look without a material and without the traffic log: fresh, and what twenty more openings add ----
kill "$FRONTEND"; wait "$FRONTEND" 2>/dev/null || true
sed -i 's/^style = .*/style = "kanso"/' "$XDG_CONFIG_HOME/kurashi/config.toml"; sleep 1.5
LOUD= mob_start
open_all() { for a in quick.toggle launcher.toggle; do K act $a >/dev/null; sleep 0.6; K act ui.close >/dev/null; sleep 0.5; done; mob tasks; sleep 0.6; mob tasks; sleep 0.5; }
sleep 8; fresh=$(pss "$FRONTEND")
for _ in 1 2 3 4 5 6 7; do open_all; done; sleep 10; m0=$(pss "$FRONTEND")
for _ in 1 2 3 4 5 6 7; do open_all; done; sleep 10; m1=$(pss "$FRONTEND")
# (150 is the budget, docs/BENCH.md has the runs; one reading moves by 15 with the allocator and the machine's load)
ok "$(awk -v a="$fresh" 'BEGIN {print (a <= 165) ? 1 : 0}')" "memory: $fresh MiB fresh, $m0 after 21 openings, $m1 after 42"
mob_verdict
