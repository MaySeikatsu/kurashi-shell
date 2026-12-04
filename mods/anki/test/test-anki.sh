#!/usr/bin/env bash
# The Anki mod in the REAL shell (W101, docs/ux/anki.md "Definition of done"), invisibly: the real kurashid and the real
# Quickshell frontend in the headless sway sandbox (motion off), against a stand-in of AnkiConnect
# (fake_ankiconnect.py, on a port of its own — the user's Anki on 8765 is never touched). Checks, each read back from the
# daemon's documents, the stand-in's log or the screen:
#   1. Anki not running: with nothing listening, the document says so and the glance is drawn dimmed;
#   2. the mod starts Anki itself (`start = auto`): a stand-in `anki` on the daemon's PATH, started through a stand-in
#      `systemd-run` (so nothing reaches the user's own systemd), comes up and the counts are read;
#   3. a review from the glance by keyboard alone: a click on the glance opens the reviewer; Space shows the answer, 3
#      answers Good, U undoes it, Space and 1 answer Again — each one in the stand-in's log; the answer draws its ruby;
#   4. Esc ends the session and Anki syncs;
#   5. Add: `anki.compose` opens the Add tab with the word; `anki.add` adds a note, a duplicate is refused with its words;
#   6. no QML warning from the mod, no panic in kurashid's log.
# Shots (mods/anki/shots/suite-*.png) are for the record; the review shots are taken on nested niri. With a real Anki:
# test-anki-real.sh (by hand). The harness both share is lib.sh.
#   KURASHI_BIN_DIR=<dir with kurashid and kurashi> timeout 600 nix develop -c mods/anki/test/test-anki.sh [sandbox-name]
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
. "$ROOT/frontend/test-lib.sh"
TEST=test-anki
NAME=${1:-w101-anki}
BIN=${KURASHI_BIN_DIR:-${CARGO_TARGET_DIR:-$ROOT/target}/debug}
. "$ROOT/mods/anki/test/lib.sh"
OUT=$ROOT/mods/anki/shots
PORT=${ANKI_FAKE_PORT:-18766}
END_GEOM="1900,8 660x24"
CARD_GEOM=${CARD_GEOM:-"1300,30 1260x900"}
mkdir -p "$OUT"

real_sandbox "$NAME"
rm -f "$R/anki.log"
DAEMON='' FRONTEND=''
stop_all() {
  for p in $DAEMON $FRONTEND; do kill "$p" 2>/dev/null || true; wait "$p" 2>/dev/null || true; done
  # The stand-in Anki the daemon started: found by its port in its own command line, inside this sandbox only.
  pgrep -f "fake_ankiconnect.py --port $PORT" | while read -r p; do
    grep -qz "XDG_RUNTIME_DIR=$R" "/proc/$p/environ" 2>/dev/null && kill "$p" 2>/dev/null || true
  done
  "$ROOT/tools/bench/sandbox.sh" stop "$NAME" >/dev/null || true
}
trap stop_all EXIT
logged() { grep -c "\"event\": \"$1\"" "$R/anki.log" 2>/dev/null || echo 0; }

# On the daemon's PATH beside lib.sh's `systemd-run`: `anki` runs the stand-in AnkiConnect, `mpv` plays nothing.
cat > "$FAKEBIN/anki" <<SH
#!/usr/bin/env bash
exec python3 -I "$ROOT/mods/anki/test/fake_ankiconnect.py" --port $PORT --media "$R/media" --log "$R/anki.log"
SH
printf '#!/usr/bin/env bash\nexit 0\n' > "$FAKEBIN/mpv"
chmod +x "$FAKEBIN/anki" "$FAKEBIN/mpv"
anki_config "http://127.0.0.1:$PORT"
real_daemon anki
real_frontend

echo "-- 1. Anki not running"
ok "$(holds wait_until 10 is mod.anki '(d.get("anki") or {}).get("state") == "closed"')" "closed: nothing listens, the document says so"
wait_settled 5 0.6 "$END_GEOM"
grim -g "1900,0 660x40" "$OUT/suite-glance-closed.png"
tk_ipc act anki.review '{"open": false}' >/dev/null 2>&1 || true
ok "$(holds wait_until 10 is mod.anki.review 'd.get("state") == "error" and d.get("reason") == "mod-anki.state.closed"')" "closed: start = ask, a review says Anki is closed and starts nothing"
ok "$([ ! -s "$R/anki.log" ] && echo 1 || echo 0)" "closed: the stand-in Anki was not started"

echo "-- 2. the mod starts Anki"
K set mods.anki.start '"auto"' >/dev/null
K act anki.start '{}' >/dev/null || true
ok "$(holds wait_until 30 is mod.anki '(a := d.get("anki") or {}).get("state") == "ready" and a.get("by") == "shell"')" "auto: Anki started by the shell, AnkiConnect answers"
ok "$(holds is mod.anki '(d.get("due") or {}).get("total") == 5 and (d.get("streak") or {}).get("days", 0) >= 3')" "auto: the counts and the streak are read"
wait_settled 5 0.6 "$END_GEOM"
grim -g "1900,0 660x40" "$OUT/suite-glance.png"

echo "-- 3. a review by keyboard from the glance"
anki_review_opens suite
key 3
ok "$(holds wait_until 5 test "$(logged answer)" -ge 1)" "review: 3 answers Good in Anki ($(logged answer) answer)"
key u
ok "$(holds wait_until 5 test "$(logged undo)" -ge 1)" "review: U undoes it in Anki"
anki_back_then_again
ok "$(holds grep -q '"ease": 1' "$R/anki.log")" "review: Again is in Anki's log"

echo "-- 4. Esc ends it, Anki syncs"
key escape
ok "$(holds wait_until 10 test "$(logged sync)" -ge 1)" "end: the session ends with a sync"
ok "$(holds wait_until 5 is mod.anki.review 'd.get("state") == "idle"')" "end: no session left"
ok "$(holds wait_until 5 is runtime.ui 'd.get("panel", "") == ""')" "end: Esc closes the card"

echo "-- 5. Add"
K act anki.compose '{"text": "魚"}' >/dev/null || true
ok "$(holds wait_until 5 is mod.anki '(d.get("view") or {}).get("tab") == "add" and (d.get("view") or {}).get("text") == "魚"')" "add: compose opens Add with the word"
wait_settled 6 0.6 "$CARD_GEOM"
grim -g "$CARD_GEOM" "$OUT/suite-add.png"
anki_add_fish
ok "$(holds wait_until 5 test "$(logged add)" -ge 1)" "add: the note is in Anki ($ADDED)"
anki_add_duplicate
K act ui.close '{}' >/dev/null 2>&1 || true

echo "-- 6. the logs"
real_verdict anki
