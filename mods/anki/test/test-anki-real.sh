#!/usr/bin/env bash
# The Anki mod against a REAL Anki (W101b), by hand — not in the merge set (it builds Anki, starts it twice and takes a
# few minutes). The real kurashid and frontend in the headless sway sandbox (its own network namespace, loopback only,
# its own HOME and XDG dirs; lib.sh), and the Home-Manager default Anki (anki-real.nix: AnkiConnect on 18765, its
# requests logged), started by the mod itself through a stand-in `systemd-run`. Never the user's Anki, collection or
# profile: Anki's base folder is the sandbox's `$XDG_DATA_HOME/Anki2`, its single-instance key the sandbox's. Checks,
# read back from the daemon's documents, from Anki through AnkiConnect, from Anki's collection file and from the screen:
#   1. Anki closed (`start = ask`): said, nothing started;
#   2. Anki's first start (no prefs21.db): the mod starts it on a screen, says why, and Anki shows its language dialog;
#   3. a hidden start (`QT_QPA_PLATFORM=offscreen`) answers: AnkiConnect up, no window on the screen, the shell's own;
#   4. the test collection (anki_real.py fill) read back: the counts, the sub-deck by its full name;
#   5. a review by keyboard from the glance: Space, 3 (Good, in Anki's revlog), U (Anki's own undo takes it back), 1
#      (Again), the intervals without Fluent's isolates, a card's sound through mpv from the media folder;
#   6. Esc ends it and syncs: without an AnkiWeb login, Anki's words ("Log in to AnkiWeb");
#   7. Add (in Anki; a duplicate refused), Browse and edit (the field changed in Anki);
#   8. Ma: nothing reaches AnkiConnect while nothing changes;
#   9. a daemon restart: Anki outlives it and the mod takes it back; then the mod closes it (SIGTERM, Anki's own close),
#      and the reviews are in the collection file;
#  10. an Anki opened by the user is never closed;
#  11. no QML warning from the mod, no panic.
#   KURASHI_BIN_DIR=<dir with kurashid and kurashi> timeout 900 nix develop -c mods/anki/test/test-anki-real.sh
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
. "$ROOT/frontend/test-lib.sh"
TEST=test-anki-real
NAME=${1:-w101b-anki-real}
BIN=${KURASHI_BIN_DIR:-${CARGO_TARGET_DIR:-$ROOT/target}/debug}
. "$ROOT/mods/anki/test/lib.sh"
OUT=$ROOT/mods/anki/shots
PORT=18765
URL=http://127.0.0.1:$PORT
API_LOG=/tmp/kurashi-anki-real-api.log
END_GEOM="1900,8 660x24"
CARD_GEOM=${CARD_GEOM:-"1300,30 1260x900"}
TOOL=$ROOT/mods/anki/test/anki_real.py
mkdir -p "$OUT"

echo "-- building the real Anki and mpv (cached after the first run)"
EXPR="let pkgs = (builtins.getFlake (toString $ROOT)).inputs.nixpkgs.legacyPackages.x86_64-linux; in"
ANKI_PKG=${ANKI_REAL:-$(nix build --no-link --print-out-paths --impure \
  --expr "$EXPR (import $ROOT/mods/anki/test/anki-real.nix) { inherit pkgs; }")}
MPV_PKG=${MPV_REAL:-$(nix build --no-link --print-out-paths --impure --expr "$EXPR pkgs.mpv")}
[ -x "$ANKI_PKG/bin/anki" ] || die "no Anki at $ANKI_PKG"

real_sandbox "$NAME"
rm -f "$R/mpv.log" "$API_LOG"
# Anki's single-instance socket is a file named after the user in the temp dir: with the same name a test Anki would
# hand over to the user's own and raise its window. A name of the sandbox's own keeps them apart.
export ANKI_SINGLE_INSTANCE_KEY=kurashi-test-$NAME TMPDIR=$R/tmp
mkdir -p "$TMPDIR"
BASE=$XDG_DATA_HOME/Anki2
# One AnkiConnect call from inside the sandbox; `ac_is ACTION PARAMS EXPR` tests its result `r`.
ac() { timeout 30 python3 -I "$TOOL" call "$URL" "$@"; }
ac_is() { ac "$1" "$2" | python3 -c "import json,sys; r = json.load(sys.stdin).get('result'); sys.exit(0 if ($3) else 1)" 2>/dev/null; }
# Anki's processes in this sandbox only: the real Anki is a python running `.anki-wrapped`.
anki_pids() {
  pgrep -f '\.anki-wrapped' 2>/dev/null | while read -r p; do
    grep -qz "XDG_RUNTIME_DIR=$R" "/proc/$p/environ" 2>/dev/null && echo "$p"
  done
}
anki_gone() { [ -z "$(anki_pids)" ]; }
requests() { grep -c '^\[request\]' "$API_LOG" 2>/dev/null || echo 0; }

DAEMON='' FRONTEND=''
stop_all() {
  for p in $DAEMON $FRONTEND; do kill "$p" 2>/dev/null || true; wait "$p" 2>/dev/null || true; done
  for p in $(anki_pids); do kill "$p" 2>/dev/null || true; done
  sleep 1
  for p in $(anki_pids); do kill -9 "$p" 2>/dev/null || true; done
  "$ROOT/tools/bench/sandbox.sh" stop "$NAME" >/dev/null || true
}
trap stop_all EXIT

# On the daemon's PATH beside lib.sh's `systemd-run`: the real Anki, and mpv that logs what it is asked to play and
# plays it to no device.
cat > "$FAKEBIN/anki" <<SH
#!/usr/bin/env bash
exec "$ANKI_PKG/bin/anki" "\$@"
SH
cat > "$FAKEBIN/mpv" <<SH
#!/usr/bin/env bash
echo "\$*" >> "$R/mpv.log"
"$MPV_PKG/bin/mpv" --ao=null "\$@" && echo "played" >> "$R/mpv.log"
SH
chmod +x "$FAKEBIN/anki" "$FAKEBIN/mpv"
anki_config "$URL"
real_daemon anki
real_frontend

echo "-- 1. Anki closed"
ok "$(holds wait_until 10 is mod.anki '(d.get("anki") or {}).get("state") == "closed"')" "closed: nothing listens, the document says so"
tk_ipc act anki.review '{"open": false}' >/dev/null 2>&1 || true
ok "$(holds wait_until 10 is mod.anki.review 'd.get("reason") == "mod-anki.state.closed"')" "closed: start = ask, a review starts nothing"
ok "$(holds anki_gone)" "closed: no Anki runs"

echo "-- 2. Anki's first start is shown"
K set mods.anki.start '"auto"' >/dev/null
K act anki.start '{}' >/dev/null 2>&1 &
START=$!
ok "$(holds wait_until 10 is mod.anki '(a := d.get("anki") or {}).get("state") == "starting" and a.get("window") == "shown" and a.get("reason") == "mod-anki.state.first_run"')" "first start: on a screen, and the document says why"
ok "$(holds wait_until 30 sh -c 'swaymsg -t get_tree | grep -qi anki')" "first start: Anki's window (its language dialog) is on the screen"
wait_settled 8 0.6 "0,0 2560x1440" || true
grim "$OUT/real-first-start.png"
ok "$(holds wait_until 5 test -n "$(anki_pids)")" "first start: Anki runs, waiting for the language"
# Answered here by writing what that dialog writes (anki_real.py seed), after closing that Anki.
for p in $(anki_pids); do kill "$p"; done
wait_until 20 anki_gone || for p in $(anki_pids); do kill -9 "$p"; done
wait "$START" 2>/dev/null || true
ok "$(holds wait_until 10 is mod.anki '(d.get("anki") or {}).get("state") == "closed"')" "first start: closed before choosing, the mod says Anki is closed"

echo "-- 3. a hidden start"
python3 -I "$TOOL" seed "$BASE"
t0=$(now_ms)
tk_ipc act anki.start '{}' >/dev/null 2>&1 || true
ok "$(holds wait_until 60 is mod.anki '(a := d.get("anki") or {}).get("state") == "ready" and a.get("by") == "shell" and a.get("window") == "hidden"')" "hidden: AnkiConnect answers, the shell's own Anki, hidden ($(( ($(now_ms) - t0) / 100 ))e-1 s)"
ok "$(holds sh -c '! swaymsg -t get_tree | grep -qi "anki"')" "hidden: no Anki window on the screen"
ok "$(holds ac_is version '{}' 'r == 6')" "hidden: AnkiConnect API 6"

echo "-- 4. the test collection"
python3 -I "$TOOL" fill "$URL" >/dev/null
K act anki.refresh '{}' >/dev/null
ok "$(holds wait_until 10 is mod.anki '(d.get("due") or {}).get("total") == 7')" "decks: 7 new cards due, as Anki counts them"
ok "$(holds is mod.anki 'any(x.get("name") == "日本語::文法" for x in d.get("decks", []))')" "decks: the sub-deck by its full name"
wait_settled 5 0.6 "$END_GEOM" || true
grim -g "1900,0 660x40" "$OUT/real-glance.png"

echo "-- 5. a review by keyboard from the glance"
anki_review_opens real
ok "$(holds is mod.anki.review 'all("⁨" not in i and "⁩" not in i for i in (d.get("card") or {}).get("intervals", ["x⁨"])) and (d.get("card") or {}).get("intervals", [""])[0] == "<1m"')" "review: Anki's intervals, without Fluent's isolates"
FIRST=$(tk_ipc mod.anki.review | python3 -c 'import json,sys; print(json.load(sys.stdin)["card"]["id"])')
key 3
ok "$(holds wait_until 5 ac_is getNumCardsReviewedToday '{}' 'r == 1')" "review: 3 answers Good in Anki (its revlog)"
key u
ok "$(holds wait_until 5 ac_is getNumCardsReviewedToday '{}' 'r == 0')" "review: U takes it back with Anki's own undo"
ok "$(holds ac_is cardsInfo "{\"cards\": [$FIRST]}" 'r[0]["reps"] == 0 and r[0]["queue"] == 0')" "review: the card is new again in Anki"
anki_back_then_again
ok "$(holds ac_is cardsInfo "{\"cards\": [$FIRST]}" 'r[0]["queue"] == 1')" "review: Again put the card in learning in Anki"
# On to the card with a sound (鳥): Good on each card until it shows, then its answer plays.
for _ in 1 2 3 4; do
  is mod.anki.review '"鳥" in json.dumps((d.get("card") or {}).get("q", []), ensure_ascii=False)' && break
  key space; wait_until 5 is mod.anki.review 'd.get("state") == "answer"' || true
  key 3; wait_until 5 is mod.anki.review 'd.get("state") == "question"' || true
done
key space
ok "$(holds wait_until 10 grep -q 'tori.wav' "$R/mpv.log")" "sound: the answer's sound goes to mpv from the media folder"
ok "$(holds wait_until 10 grep -q '^played' "$R/mpv.log")" "sound: mpv played it"
ok "$(holds grep -q "$BASE/User 1/collection.media/tori.wav" "$R/mpv.log")" "sound: the file is the collection's"
wait_settled 6 0.6 "$CARD_GEOM" || true
grim -g "$CARD_GEOM" "$OUT/real-answer-media.png"
REVIEWED=$(ac getNumCardsReviewedToday | python3 -c 'import json,sys; print(json.load(sys.stdin)["result"])')

echo "-- 6. Esc ends it; the sync without a login"
key escape
ok "$(holds wait_until 20 is mod.anki '(s := d.get("sync") or {}).get("state") == "failed" and s.get("reason") == "mod-anki.sync.login"')" "end: the sync says to log in to AnkiWeb (Anki: auth not configured)"
ok "$(holds wait_until 5 is mod.anki.review 'd.get("state") == "idle"')" "end: no session left"

echo "-- 7. Add, Browse and edit"
anki_add_fish
ok "$(holds wait_until 5 ac_is findNotes '{"query": "Expression:魚"}' 'len(r) == 1')" "add: the note is in Anki ($ADDED)"
anki_add_duplicate
tk_ipc act anki.search '{"query": "犬"}' >/dev/null 2>&1 || true
ok "$(holds wait_until 10 is mod.anki '(b := d.get("browse") or {}).get("state") == "ok" and len(b.get("notes", [])) == 1')" "browse: Anki's search finds the note"
NID=$(ac findNotes '{"query": "Expression:犬"}' | python3 -c 'import json,sys; print(json.load(sys.stdin)["result"][0])')
tk_ipc act anki.note.save "{\"id\": $NID, \"fields\": {\"Meaning\": \"dog (edited)\"}}" >/dev/null 2>&1 || true
ok "$(holds wait_until 5 ac_is notesInfo "{\"notes\": [$NID]}" 'r[0]["fields"]["Meaning"]["value"] == "dog (edited)"')" "edit: the field changed in Anki"
K act ui.close '{}' >/dev/null 2>&1 || true

echo "-- 8. Ma: nothing while nothing changes"
wait_settled 6 0.6 "$END_GEOM" || true
n0=$(requests)
sleep 20
n1=$(requests)
ok "$([ "$n1" -eq "$n0" ] && echo 1 || echo 0)" "Ma: no request to AnkiConnect in 20 s with the glance up ($((n1 - n0)))"

echo "-- 9. a daemon restart, then the mod closes the Anki it started"
kill "$DAEMON"; wait "$DAEMON" 2>/dev/null || true
ok "$(holds test -n "$(anki_pids)")" "restart: Anki outlives the daemon"
real_daemon anki
K act anki.refresh '{}' >/dev/null
ok "$(holds wait_until 10 is mod.anki '(a := d.get("anki") or {}).get("state") == "ready" and a.get("by") == "shell"')" "restart: the mod takes its Anki back (its PID in the state file)"
K act anki.close '{}' >/dev/null 2>&1 || true
ok "$(holds wait_until 60 anki_gone)" "close: the Anki the mod started is gone (SIGTERM, Anki's own close)"
ok "$(holds wait_until 5 is mod.anki '(d.get("anki") or {}).get("state") == "closed"')" "close: the document says Anki is closed"
COL="$BASE/User 1/collection.anki2"
IN_FILE=$(python3 -I -c "import sqlite3,sys; print(sqlite3.connect('file:' + sys.argv[1] + '?mode=ro', uri=True).execute('select count() from revlog').fetchone()[0])" "$COL")
ok "$([ "$IN_FILE" = "$REVIEWED" ] && [ "$IN_FILE" -ge 2 ] && echo 1 || echo 0)" "close: the reviews are in the collection file ($IN_FILE, Anki said $REVIEWED)"

echo "-- 10. an Anki the user opened"
env QT_QPA_PLATFORM=offscreen "$ANKI_PKG/bin/anki" >> "$R/anki-user.log" 2>&1 &
USER_ANKI=$!
python3 -I "$TOOL" wait "$URL" 60 >/dev/null || true
K act anki.refresh '{}' >/dev/null
ok "$(holds wait_until 10 is mod.anki '(a := d.get("anki") or {}).get("state") == "ready" and a.get("by") == "user"')" "user's: read as the user's Anki"
CLOSE=$(tk_ipc act anki.close '{}' 2>&1 || true)
ok "$(case "$CLOSE" in *mod-anki.error.not_ours*) echo 1 ;; *) echo 0 ;; esac)" "user's: anki.close refuses it"
sleep 3
ok "$(holds kill -0 "$USER_ANKI")" "user's: it still runs"
kill "$USER_ANKI" 2>/dev/null || true
wait_until 30 anki_gone || true

echo "-- 11. the logs"
real_verdict anki
