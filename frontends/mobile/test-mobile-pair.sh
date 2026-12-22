#!/usr/bin/env bash
# The mobile shell on two screens (W116, docs/ux/mobile.md "Which screen is which"): the main one above, the companion
# below it, in the headless sway sandbox with the real kurashid. Apps open above, panels below, the Deck's pages by tab,
# swipe and the daemon's own actions, a window sent across, the dimming, and the lower screen unplugged and back.
# Not here: the physical sizes that make a pair by themselves (headless outputs have none; test-roles.sh has the rule).
#   KURASHI_BIN_DIR=<dir with kurashid and kurashi> nix develop -c frontends/mobile/test-mobile-pair.sh [sandbox]
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
BIN=${KURASHI_BIN_DIR:-${CARGO_TARGET_DIR:-$ROOT/target}/debug}
TEST=test-mobile-pair
. "$ROOT/frontends/mobile/dev/test-lib.sh"
trap mob_stop EXIT
mob_sandbox "${1:-${KURASHI_SB_PREFIX:-}mobile-pair}"
mob_pair
real_daemon
export KURASHI_MOBILE_DIM_S=4
mob_start
start_pointer
A=HEADLESS-1 B=HEADLESS-2
ui() { is runtime.ui "$1"; }
on() { is svc.workspaces "[w['app_id'] for w in d['windows'] if w['output'] == '$1'] == $2"; }

ok "$(soon st 's["roles"] == {"main": "HEADLESS-1", "companion": "HEADLESS-2"}')" "two screens, two roles"
ok "$(holds st 's["screens"][0][5] == "wide" and s["screens"][1][5] == "deck"')" "wide above, the Deck below"
ok "$(holds layers_are -le 5)" "surfaces mapped at rest: $(layers) (at most 2 above and 3 below)"
still "both at rest"
small "both"

# ---- panels below ----
K act quick.toggle >/dev/null
ok "$(soon st 's["deckPage"] == "controls" and s["sheets"]["shade"] == 0')" "quick.toggle shows the Deck's controls, no sheet"
K act quick.toggle >/dev/null
K act notifications.center >/dev/null
ok "$(soon st 's["deckPage"] == "notices"')" "notifications.center shows its notices"
mob page apps; K act ui.close >/dev/null
ptr draw 300,10 300,80 300,200 300,360 300,470
ok "$(soon st 's["sheets"]["shade"] == 1')" "the shade pulled from the upper status bar comes down there"
K act ui.close >/dev/null; soon st 's["sheets"]["shade"] == 0' >/dev/null
for p in controls notices tasks apps; do mob page $p; still "the Deck at $p"; small "the Deck at $p"; done
ptr draw 560,800 480,800 380,800 260,800
ok "$(soon st 's["deckPage"] == "controls"')" "a swipe sideways turns the page"
mob page apps

# ---- apps above ----
ptr click 330 620 left      # an app of the Deck's first row
ok "$(LONG=20 soon is svc.workspaces 'len(d["windows"]) == 1')" "a tap on the Deck starts an app"
ok "$(soon is svc.workspaces 'd["windows"][0]["output"] == "HEADLESS-1"')" "its window is on the upper screen"
sleep 6
still "an app above, the Deck dimmed"
ptr click 330 620 left
sleep 1.5
ok "$(holds is svc.workspaces 'len(d["windows"]) == 1')" "the touch that wakes the Deck does nothing else"
id=$(tk_ipc svc.workspaces | jq '.windows[0].id')
ws=$(tk_ipc svc.workspaces | jq "[.outputs[\"$B\"][] | select(.occupied | not)][0].id")
K act window.move "{\"id\": $id, \"workspace\": $ws}" >/dev/null || true
ok "$(soon is svc.workspaces 'd["windows"][0]["output"] == "HEADLESS-2"')" "a window sent to the lower screen covers the Deck"
K act quick.toggle >/dev/null
ok "$(soon st 's["sheets"]["shade"] == 1')" "with an app there the controls come as a sheet"
K act ui.close >/dev/null; sleep 1

# ---- the lower screen goes and comes back ----
swaymsg output $B disable >/dev/null
ok "$(soon st 's["roles"] == {"main": "HEADLESS-1", "companion": ""}')" "without the lower screen: a single shell"
K act launcher.toggle >/dev/null
ok "$(soon st 's["sheets"]["drawer"] == 1')" "that opens its panels above"
K act ui.close >/dev/null; soon st 's["sheets"]["drawer"] == 0' >/dev/null
swaymsg output $B enable >/dev/null
ok "$(LONG=12 soon st 's["roles"] == {"main": "HEADLESS-1", "companion": "HEADLESS-2"}')" "with it back: the pair again"
sleep 2
echo "note: memory with two screens: $(pss "$FRONTEND") MiB"
mob_verdict
