#!/usr/bin/env bash
# The mobile shell by keys alone (W116, docs/ux/mobile.md "Gamepad and keyboard"): what a pad sends through InputPlumber,
# on every surface, in the headless sway sandbox with the real kurashid. First one narrow screen: Home, the shade with a
# control's page and the notices, the drawer, the menu of a thing held, the tasks, the session sheet; then the Deck of a
# pair. No pointer is used after the start. With SHOTS=1 the focus is photographed into frontends/mobile/shots/keys-*.png.
# Not here: an unlocking (the sandbox has no PAM service: the lock is a made-up document) and a pad itself.
#   KURASHI_BIN_DIR=<dir with kurashid and kurashi> nix develop -c frontends/mobile/test-mobile-keys.sh [sandbox]
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
BIN=${KURASHI_BIN_DIR:-${CARGO_TARGET_DIR:-$ROOT/target}/debug}
TEST=test-mobile-keys
. "$ROOT/frontends/mobile/dev/test-lib.sh"
trap mob_stop EXIT
mob_sandbox "${1:-${KURASHI_SB_PREFIX:-}mobile-keys}"
swaymsg output HEADLESS-1 resolution 1080x2340 scale 3 >/dev/null
swaymsg output '*' bg "$W/seed/wall.png" fill >/dev/null
mob_overlay able        # (a session to end, which the sandbox has not: nothing here ends one)
real_daemon
mob_start
start_pointer
start_keys
mkdir -p "$MOB/shots"
pic() { [ -z "${SHOTS:-}" ] || { sleep 0.8; grim -o "$1" "$MOB/shots/keys-$2.png"; }; }
# at <python condition on f, the names of what has the focus>; true only when a ring shows it, too
at() { mob focus 2>/dev/null | python3 -c "import json,sys; d = json.load(sys.stdin); f = [x[1] for x in d]; sys.exit(0 if all(x[2] for x in d) and ($1) else 1)" 2>/dev/null; }
# keyboard <surface>: it has the keyboard (a key sent before goes to nobody)
keyboard() { st "any(n.startswith('$1') for n in s['active'])"; }
up() { st "s['sheets']['$1'] == $2"; }
pinned() { is config "$1"; }
ids() { tk_ipc config | jq -c '.values["dock.pinned"].value'; }
notes() { is svc.notifications "$1"; }

# ---- Home (the press gives it the keyboard: a session starts there with the focus) ----
ptr click 180 225 left; soon keyboard ground:HEADLESS-1 >/dev/null; sleep 0.3
press down
ok "$(soon at 'f == ["Files"]')" "an arrow marks the first app: $(mob focus)"
press right; press down
ok "$(soon at 'f == ["Maps"]')" "the arrows go across and down: $(mob focus)"
pic HEADLESS-1 home
press menu
ok "$(soon at 'f == ["Open"]')" "the menu key opens its menu, at its first row"
pic HEADLESS-1 menu
press escape
ok "$(soon at 'f == ["Maps"]')" "Esc shuts it and the focus is back"
press shift+f10
ok "$(soon at 'f == ["Open"]')" "Shift+F10 does the same"
press escape
n=$(ids | jq length)
press delete
ok "$(soon test "$(sleep 1; ids | jq length)" = $((n - 1)))" "Delete takes the app off Home"
ok "$(soon at 'len(f) == 1')" "and the focus is on what took its place: $(mob focus)"
press tab
ok "$(soon at 'len(f) == 1')" "Tab goes on: $(mob focus)"

# ---- the shade ----
notify-send -a Mail -t 20000 "First" "one" ; notify-send -a Mail -t 20000 "Second" "two"; notify-send -a Mail -t 20000 "Third" "three"
soon notes 'len(d["items"]) == 3' >/dev/null
K act quick.toggle >/dev/null; soon up shade 1 >/dev/null; sleep 0.5
press down
ok "$(soon at 'len(f) == 1')" "the first control is marked: $(mob focus)"
press right
second=$(mob focus)
ok "$(soon st 's["controlPage"] == ""')" "Right goes to the neighbour, not into a page: $second"
pic HEADLESS-1 shade
press menu
ok "$(soon st 's["controlPage"] != ""')" "the menu key opens its page"
press escape
ok "$(soon st 's["controlPage"] == "" and s["sheets"]["shade"] == 1')" "Esc goes back to the controls"
ok "$(soon at 'len(f) == 1')" "with the focus on one: $(mob focus)"
press pagedown
sleep 0.5
for _ in 1 2 3 4 5 6 7 8 9 10 11 12; do at 'f and f[0].startswith("Mail")' && break; press down; done
ok "$(soon at 'f and f[0].startswith("Mail")')" "the arrows reach the notices: $(mob focus)"
pic HEADLESS-1 notice
press delete
ok "$(soon notes 'len(d["items"]) == 2')" "Delete dismisses the notice"
ok "$(soon at 'f and f[0].startswith("Mail")')" "the next one is marked: $(mob focus)"
for _ in 1 2 3 4 5 6 7 8 9; do at 'f == ["Home"]' && break; press down; done
for _ in 1 2 3 4; do at 'f == ["Power"]' && break; press right; done
ok "$(soon at 'f == ["Power"]')" "the keys at the foot are reached: $(mob focus)"

# ---- the session sheet, from there ----
press return
ok "$(soon up session 1)" "Enter on Power opens the session sheet"
sleep 0.5; press down
ok "$(soon at 'len(f) == 1')" "its rows take the arrows: $(mob focus)"
pic HEADLESS-1 session
press down; press return
ok "$(soon at 'f and "again" in f[0].lower() or f and "?" in f[0]')" "Enter asks once more: $(mob focus)"
press escape; soon up session 0 >/dev/null

# ---- the drawer ----
K act launcher.toggle >/dev/null; soon up drawer 1 >/dev/null; sleep 0.5
press down; press right
ok "$(soon at 'len(f) == 1')" "the drawer's apps take the arrows: $(mob focus)"
pic HEADLESS-1 drawer
press n o t e s
ok "$(soon st 's["query"] == 5')" "typing goes to the search from there"
press menu
ok "$(soon at 'f == ["Open"]')" "the menu key works on an answer"
press escape
ok "$(soon st 's["query"] == 5 and s["sheets"]["drawer"] == 1')" "Esc shuts only the menu"
press return
ok "$(LONG=20 soon is svc.workspaces '[w["app_id"] for w in d["windows"]] == ["demo.notes"]')" "Enter starts the app"
K act launcher.launch '{"id": "demo.web"}' >/dev/null; LONG=20 soon is svc.workspaces 'len(d["windows"]) == 2' >/dev/null
mob home; sleep 1
K act launcher.launch '{"id": "demo.music"}' >/dev/null; LONG=20 soon is svc.workspaces 'len(d["windows"]) == 3' >/dev/null

# ---- the tasks ----
mob tasks; soon up tasks 1 >/dev/null; sleep 0.8
press left; press right
ok "$(soon at 'len(f) == 1')" "a card is marked: $(mob focus)"
pic HEADLESS-1 tasks
press menu
ok "$(soon at 'f == ["Open"]')" "the menu key opens its menu"
press escape
press delete
ok "$(soon is svc.workspaces 'len(d["windows"]) == 2')" "Delete closes its window"
ok "$(soon at 'len(f) == 1')" "the next card is marked: $(mob focus)"
press return
ok "$(soon up tasks 0)" "Enter brings a window up"
mob tasks; soon up tasks 1 >/dev/null; sleep 0.5
for _ in 1 2; do press down; done
ok "$(soon at 'f and f[0] in ("Close all", "Home")')" "Down reaches the keys at the foot: $(mob focus)"
press escape; soon up tasks 0 >/dev/null

# ---- the Deck ----
mob home
kill "$FRONTEND"; wait "$FRONTEND" 2>/dev/null || true
for id in $(tk_ipc svc.workspaces | jq '.windows[].id'); do K act window.close "{\"id\": $id}" >/dev/null || true; done
stop_pointer                            # (it measured one screen)
mob_pair
export KURASHI_MOBILE_DIM_S=0
mob_start
start_pointer
ptr click 240 523 left; soon keyboard ground:HEADLESS-2 >/dev/null; sleep 0.3       # (a press on the Deck gives it the keyboard)
press down
ok "$(soon at 'len(f) >= 1')" "the Deck takes the arrows: $(mob focus)"
press pagedown
ok "$(soon st 's["deckPage"] == "controls"')" "Page Down turns to the controls"
press down; press down
ok "$(soon at 'len(f) == 1')" "whose tiles take the arrows: $(mob focus)"
pic HEADLESS-2 deck
press pagedown; press pagedown
ok "$(soon st 's["deckPage"] == "tasks"')" "and on to the tasks"
press pageup
ok "$(soon st 's["deckPage"] == "notices"')" "Page Up turns back"

# ---- the lock: digits by the arrows, on the lower screen ----
scene able lock; soon keyboard lock: >/dev/null; sleep 0.3
press down
ok "$(soon st 's["lockKey"] == "1"')" "the lock's keys take the arrows"
press return; press down; press right; press return
ok "$(soon st 's["lockKey"] == "5"')" "from key to key, whichever screen has the keyboard"
pic HEADLESS-2 lock
press a
ok "$(soon st 's["lockKey"] == ""')" "a letter typed takes the mark away"
scene able
mob_verdict
