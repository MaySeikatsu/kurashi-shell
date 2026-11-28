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
# Shots (mods/anki/shots/suite-*.png) are for the record; the review shots are taken on nested niri.
#   KURASHI_BIN_DIR=<dir with kurashid and kurashi> timeout 600 nix develop -c mods/anki/test/test-anki.sh [sandbox-name]
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
. "$ROOT/frontend/test-lib.sh"
NAME=${1:-w101-anki}
BIN=${KURASHI_BIN_DIR:-${CARGO_TARGET_DIR:-$ROOT/target}/debug}
OUT=$ROOT/mods/anki/shots
PORT=${ANKI_FAKE_PORT:-18766}
END_GEOM="1900,8 660x24"
CARD_GEOM=${CARD_GEOM:-"1300,30 1260x900"}
mkdir -p "$OUT"
FAILS=0 CHECKS=0
die() { echo "test-anki: $*" >&2; exit 1; }
ok() { CHECKS=$((CHECKS + 1)); if [ "$1" = 1 ]; then echo "ok: $2"; else echo "FAIL: $2"; FAILS=$((FAILS + 1)); fi; }
holds() { if "$@"; then echo 1; else echo 0; fi; }

eval "$("$ROOT/tools/bench/sandbox.sh" start "$NAME")"
R=$XDG_RUNTIME_DIR
W=$R/work
FAKEBIN=$W/bin
mkdir -p "$W" "$FAKEBIN" "$R/kurashi"
cp "$BIN/kurashid" "$BIN/kurashi" "$W/"
rm -f "$R/qs.log" "$R/kurashid.log" "$R/anki.log"
wait_until 30 swaymsg -t get_outputs >/dev/null 2>&1 || die "the headless compositor does not answer (see $R/sway.log)"

PIDS=()
stop_all() {
  for p in "${PIDS[@]}"; do kill "$p" 2>/dev/null || true; wait "$p" 2>/dev/null || true; done
  # The stand-in Anki the daemon started: found by its port in its own command line, inside this sandbox only.
  pgrep -f "fake_ankiconnect.py --port $PORT" | while read -r p; do
    grep -qz "XDG_RUNTIME_DIR=$R" "/proc/$p/environ" 2>/dev/null && kill "$p" 2>/dev/null || true
  done
  "$ROOT/tools/bench/sandbox.sh" stop "$NAME" >/dev/null || true
}
trap stop_all EXIT

export XDG_CONFIG_HOME=$R/xdg/config XDG_STATE_HOME=$R/xdg/state XDG_DATA_HOME=$R/xdg/data XDG_CACHE_HOME=$R/xdg/cache
export HOME=$R/home KURASHI_DATA_DIR=$ROOT
mkdir -p "$XDG_CONFIG_HOME/kurashi" "$XDG_STATE_HOME" "$XDG_DATA_HOME" "$XDG_CACHE_HOME" "$HOME"
K() { timeout 15 "$W/kurashi" "$@"; }
is() { tk_ipc "$1" | python3 -c "import json,sys; d = json.load(sys.stdin) or {}; sys.exit(0 if ($2) else 1)" 2>/dev/null; }
logged() { grep -c "\"event\": \"$1\"" "$R/anki.log" 2>/dev/null || echo 0; }

# The stand-ins on the daemon's PATH: `anki` runs the fake AnkiConnect, `systemd-run --scope … -- cmd` runs cmd here.
cat > "$FAKEBIN/anki" <<SH
#!/usr/bin/env bash
exec python3 -I "$ROOT/mods/anki/test/fake_ankiconnect.py" --port $PORT --media "$R/media" --log "$R/anki.log"
SH
cat > "$FAKEBIN/systemd-run" <<'SH'
#!/usr/bin/env bash
while [ $# -gt 0 ] && [ "$1" != "--" ]; do shift; done
shift
exec "$@"
SH
cat > "$FAKEBIN/mpv" <<'SH'
#!/usr/bin/env bash
exit 0
SH
chmod +x "$FAKEBIN/anki" "$FAKEBIN/systemd-run" "$FAKEBIN/mpv"

# The config in dotted keys: no idle lock, sekai dark with motion off, the glance in the top bar's end zone, the mod
# pointed at the stand-in and told not to start Anki (step 1; step 2 switches it to `auto`).
cat > "$XDG_CONFIG_HOME/kurashi/config.toml" <<TOML
idle.enabled = false
theme.style = "sekai"
theme.colors.scheme = "dark"
theme.motion.profile = "none"
edges.top.start = ["workspaces"]
edges.top.center = ["island"]
edges.top.end = ["mod:anki:anki", "clock"]
mods.anki.url = "http://127.0.0.1:$PORT"
mods.anki.start = "ask"
TOML
env PATH="$FAKEBIN:$PATH" LC_ALL=en_US.UTF-8 LANG=en_US.UTF-8 DBUS_SYSTEM_BUS_ADDRESS="unix:path=$R/no-system-bus" \
  PULSE_SERVER="unix:$R/no-pulse/native" "$W/kurashid" >> "$R/kurashid.log" 2>&1 &
PIDS+=($!)
wait_until 15 K ping >/dev/null 2>&1 || die "kurashid did not come up (see $R/kurashid.log)"
K act mod.enable '{"id": "anki"}' >/dev/null || die "mod.enable anki failed"
wait_until 20 is mod.anki 'd.get("available") is True' || die "mod.anki is not served"
swaymsg output '*' bg '#8fb8c8' solid_color >/dev/null 2>&1 || true
before=$(screen_hash)
since=$(log_size "$R/qs.log")
env -u KURASHI_SOCKET LC_ALL=en_US.UTF-8 LANG=en_US.UTF-8 qs -p "$ROOT/frontend" >> "$R/qs.log" 2>&1 &
PIDS+=($!)
wait_frontend "$R/qs.log" "$since" 20 0.6 "$before" || die "the frontend did not load (see $R/qs.log)"

echo "-- 1. Anki not running"
ok "$(holds wait_until 10 is mod.anki '(d.get("anki") or {}).get("state") == "closed"')" "closed: nothing listens, the document says so"
wait_settled 5 0.6 "$END_GEOM"
grim -g "1900,0 660x40" "$OUT/suite-glance-closed.png"
REPLY=$(tk_ipc act anki.review '{"open": false}' 2>&1 || true)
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
timeout 30 python3 -I "$ROOT/tools/bench/wl_pointer.py" click "${GLANCE_X:-2440}" 20 left >> "$R/keys.log" 2>&1 || true
ok "$(holds wait_until 10 is runtime.ui 'd.get("panel") == "mod:anki:anki"')" "review: a click on the glance opens the panel"
ok "$(holds wait_until 15 is mod.anki.review 'd.get("state") == "question"')" "review: the first card's question"
wait_settled 6 0.6 "$CARD_GEOM"
grim -g "$CARD_GEOM" "$OUT/suite-question.png"
# The card takes the keyboard on a click (OnDemand) until K171 hands it over: a click on the card's header, then keys.
timeout 30 python3 -I "$ROOT/tools/bench/wl_pointer.py" click "${CARD_X:-2100}" "${CARD_Y:-52}" left >> "$R/keys.log" 2>&1 || true
key() { timeout 20 python3 -I "$ROOT/tools/bench/wl_keys.py" "$@" >> "$R/keys.log" 2>&1 || true; }
key space
ok "$(holds wait_until 5 is mod.anki.review 'd.get("state") == "answer"')" "review: Space shows the answer"
wait_settled 6 0.6 "$CARD_GEOM"
grim -g "$CARD_GEOM" "$OUT/suite-answer.png"
ok "$(holds is mod.anki.review 'any(b.get("ruby") for b in (d.get("card") or {}).get("a", []))')" "review: the answer carries its ruby"
key 3
ok "$(holds wait_until 5 test "$(logged answer)" -ge 1)" "review: 3 answers Good in Anki ($(logged answer) answer)"
key u
ok "$(holds wait_until 5 test "$(logged undo)" -ge 1)" "review: U undoes it in Anki"
ok "$(holds wait_until 5 is mod.anki.review 'd.get("done") == 0 and d.get("state") == "question"')" "review: the card is back"
key space
wait_until 5 is mod.anki.review 'd.get("state") == "answer"' || true
key 1
ok "$(holds wait_until 5 is mod.anki.review 'd.get("again") == 1')" "review: 1 answers Again"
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
ADDED=$(tk_ipc act anki.add '{"deck": "日本語", "model": "Japanese", "fields": {"Expression": "魚", "Reading": "魚[さかな]", "Meaning": "fish"}}' 2>&1 || true)
ok "$(holds wait_until 5 test "$(logged add)" -ge 1)" "add: the note is in Anki ($ADDED)"
DUP=$(tk_ipc act anki.add '{"deck": "日本語", "model": "Japanese", "fields": {"Expression": "猫"}}' 2>&1 || true)
ok "$(case "$DUP" in *mod-anki.add.duplicate*) echo 1 ;; *) echo 0 ;; esac)" "add: a duplicate is refused in words"
K act ui.close '{}' >/dev/null 2>&1 || true

echo "-- 6. the logs"
QML_RE='ReferenceError|TypeError|binding loop|is not a function|is not defined|is not a type|Cannot assign|Unable to assign|Cannot read'
if grep -aE "$QML_RE" "$R/qs.log" | grep -a "mods/anki" >/dev/null 2>&1; then
  echo "QML errors from the mod: $(grep -aE "$QML_RE" "$R/qs.log" | grep -a mods/anki | head -5)" >&2
  FAILS=$((FAILS + 1))
fi
if grep -ai 'mods/anki' "$R/qs.log" 2>/dev/null | grep -Eiq 'warn|error'; then
  echo "QML warnings from the mod: $(grep -ai 'mods/anki' "$R/qs.log" | grep -Ei 'warn|error' | head -8)" >&2
  FAILS=$((FAILS + 1))
fi
grep -q panicked "$R/kurashid.log" 2>/dev/null && { echo "kurashid panicked (see $R/kurashid.log)" >&2; FAILS=$((FAILS + 1)); }
echo "checks: $((CHECKS - FAILS)) of $CHECKS passed"
[ "$FAILS" -eq 0 ] || die "$FAILS failure(s); logs in $R, shots in $OUT"
echo "ok"
