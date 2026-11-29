#!/usr/bin/env bash
# The Voice mod in the REAL shell (W109, docs/ux/voice.md "Definition of done" 5), invisibly: the real kurashid and the
# real Quickshell frontend in the headless sway sandbox (motion off). The microphone is a WAV played by a fake
# `pw-record` (mods/voice/test/bin; never the real microphone), the recognizer a fake `whisper-cli` (a WAV in, the text
# the suite chose out), typing a fake `wtype`, the speakers a fake `pw-cat`: they log what they got. Checks, each read
# back from the daemon's documents, the fakes' log or the screen:
#   1. the mod is ready and nothing listens: no pw-record ran, the mic is closed, the mic dot has no window;
#   2. dictation: the microphone opens, the silence after the words ends the turn, the cleaned words are typed, the
#      microphone closes, the turn's WAV is gone;
#   3. a command: "set a timer for five minutes" starts a 5-minute timer (the timer mod);
#   4. a risky command ("log out", the daemon's ask class) waits for a yes; No leaves the session;
#   5. the recorder: a memo lands in the library, its folder 0700 and its files 0600; the mic dot shows while it records;
#   6. a typed command (`voice.say`) and speech (`voice.speak` → piper → pw-cat);
#   7. the face, the panel's three tabs (shots for the record; review on niri); no QML warning, no panic;
#   8. (optional, VOICE_REAL_MODEL=<a ggml model file> and Piper on PATH with VOICE_REAL_VOICE=<a voice .onnx>) the real
#      whisper.cpp hears Piper say "Set a timer for five minutes" from the fake microphone, and a timer starts.
#   KURASHI_BIN_DIR=<dir with kurashid and kurashi> timeout 600 nix develop -c mods/voice/test/test-voice.sh [sandbox-name]
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
. "$ROOT/frontend/test-lib.sh"
NAME=${1:-w109-voice}
BIN=${KURASHI_BIN_DIR:-${CARGO_TARGET_DIR:-$ROOT/target}/debug}
OUT=$ROOT/mods/voice/shots
ISLAND_GEOM=${ISLAND_GEOM:-"980,0 600x60"}
CARD_GEOM=${CARD_GEOM:-"900,30 760x900"}
DOT_GEOM=${DOT_GEOM:-"2360,28 200x56"}
FAILS=0 CHECKS=0 PIDS=()
mkdir -p "$OUT"
die() { echo "test-voice: $*" >&2; exit 1; }
ok() {
  CHECKS=$((CHECKS + 1))
  [ "$1" = 1 ] && { echo "ok: $2"; return; }
  echo "FAIL: $2"
  FAILS=$((FAILS + 1))
}
holds() { if "$@"; then echo 1; else echo 0; fi; }
stop_all() {
  for p in "${PIDS[@]}"; do kill "$p" 2>/dev/null || true; wait "$p" 2>/dev/null || true; done
  "$ROOT/tools/bench/sandbox.sh" stop "$NAME" >/dev/null || true
}

eval "$("$ROOT/tools/bench/sandbox.sh" start "$NAME")"
trap stop_all EXIT
R=$XDG_RUNTIME_DIR W=$XDG_RUNTIME_DIR/work
rm -rf "$R/xdg"
export HOME=$R/home KURASHI_DATA_DIR=$ROOT XDG_CONFIG_HOME=$R/xdg/config XDG_STATE_HOME=$R/xdg/state
export XDG_DATA_HOME=$R/xdg/data XDG_CACHE_HOME=$R/xdg/cache
mkdir -p "$W" "$R/kurashi" "$HOME" "$XDG_CONFIG_HOME/kurashi" "$XDG_STATE_HOME" "$XDG_CACHE_HOME"
cp "$BIN/kurashid" "$BIN/kurashi" "$W/"
rm -f "$R/kurashid.log" "$R/qs.log"
wait_until 30 swaymsg -t get_outputs >/dev/null 2>&1 || die "the headless compositor does not answer (see $R/sway.log)"
K() { timeout 15 "$W/kurashi" "$@"; }
is() { tk_ipc "$1" | python3 -c "import json,sys; d = json.load(sys.stdin) or {}; sys.exit(0 if ($2) else 1)" 2>/dev/null; }
logged() { grep -q -- "$1" "$VOICE_TEST_LOG" 2>/dev/null; }

# The fakes and what they play: a model and a voice that are files (the fake programs do not read them), the WAV of
# "someone saying a few words" (1.2 s of a voice-loud tone, then quiet), the log the fakes write.
export VOICE_TEST_LOG=$W/fakes.log VOICE_TEST_WAV=$W/turn.wav VOICE_TEST_TEXT=$W/turn.txt VOICE_TEST_REAL=$W/real
REAL_WHISPER=$(command -v whisper-cli || true)
export VOICE_TEST_REAL_WHISPER=$REAL_WHISPER
: > "$VOICE_TEST_LOG"
mkdir -p "$XDG_DATA_HOME/kurashi/voice/models" "$XDG_DATA_HOME/kurashi/voice/voices"
echo model > "$XDG_DATA_HOME/kurashi/voice/models/ggml-base.bin"
echo voice > "$XDG_DATA_HOME/kurashi/voice/voices/en_US-lessac-medium.onnx"
echo '{"audio": {"sample_rate": 16000}}' > "$XDG_DATA_HOME/kurashi/voice/voices/en_US-lessac-medium.onnx.json"
python3 -I - "$VOICE_TEST_WAV" <<'PY'
import math, struct, sys, wave
w = wave.open(sys.argv[1], "wb")
w.setnchannels(1); w.setsampwidth(2); w.setframerate(16000)
frames = b"".join(struct.pack("<h", int(9000 * math.sin(i / 16000 * 220 * 2 * math.pi))) for i in range(int(16000 * 1.2)))
w.writeframes(frames + b"\0\0" * 4000)
w.close()
PY
says() { printf '%s' "$1" > "$VOICE_TEST_TEXT"; }
# The mic dot is read from the screen: pixels of the error colour under the bar's right end.
cat > "$W/dot.py" <<'PY'
import json, os, sys
sys.path.insert(0, os.environ["KIT"])
from px import read_ppm, pixel, near
w, h, px = read_ppm(sys.argv[1])
ref = json.loads(sys.argv[2])[0].lstrip("#")[:6]
ref = tuple(int(ref[i:i + 2], 16) for i in (0, 2, 4))
print(sum(1 for y in range(h) for x in range(w) if near(pixel(w, px, x, y), ref, 30)))
PY
dot_px() { grim -t ppm -g "$DOT_GEOM" "$W/dot.ppm" && KIT=$KIT python3 -I "$W/dot.py" "$W/dot.ppm" "$ERROR_INK"; }
dot_shows() { [ "$(dot_px)" -gt 20 ]; }
dot_gone() { [ "$(dot_px)" -le 20 ]; }

cat > "$XDG_CONFIG_HOME/kurashi/config.toml" <<'TOML'
theme.motion.profile = "none"
idle.enabled = false
theme.colors.scheme = "dark"
theme.style = "sekai"
edges.top.start = ["workspaces"]
edges.top.center = ["island"]
edges.top.end = ["mod:voice:voice", "clock"]

# Enabled from the config, as Home-Manager does (session 38: a mod whose `uses` names a launcher action never started
# that way, while `mod.enable` at run time worked).
[mods]
loaded = ["timer", "voice"]
enabled = ["timer", "voice"]

[mods.voice]
cues = false
auto_stop = 1
TOML
env PATH="$ROOT/mods/voice/test/bin:$PATH" LC_ALL=en_US.UTF-8 LANG=en_US.UTF-8 \
  DBUS_SYSTEM_BUS_ADDRESS="unix:path=$R/no-system-bus" PULSE_SERVER="unix:$R/no-pulse/native" \
  "$W/kurashid" >> "$R/kurashid.log" 2>&1 &
PIDS+=($!)
wait_until 40 K ping >/dev/null 2>&1 || die "kurashid did not come up (see $R/kurashid.log)"
wait_until 20 is mod.voice 'd.get("available") is True and "setup" in d' || die "mod.voice is not served (enabled from the config; see $R/kurashid.log)"

dump() { tk_ipc mod.voice | python3 -c "import json,sys; d=json.load(sys.stdin); print('  voice:', d.get('phase'), d.get('mic'), d.get('heard'), d.get('outcome'), d.get('reason'))"; sed 's/^/  fakes: /' "$VOICE_TEST_LOG" | tail -8; }

echo "-- 1. ready, and nothing listens"
ok "$(holds is mod.voice 'd.get("ready") is True')" "ready: the recognizer, its model and the microphone's program are there"
ok "$(holds is mod.voice 'd.get("mic") == {"live": False}')" "the microphone is closed"
ok "$(holds sh -c "! grep -q pw-record '$VOICE_TEST_LOG'")" "Ma: no pw-record ran before a turn"

swaymsg output '*' bg '#8fb8c8' solid_color >/dev/null 2>&1 || true
since=$(log_size "$R/qs.log")
shown=$(screen_hash)
env -u KURASHI_SOCKET LC_ALL=en_US.UTF-8 LANG=en_US.UTF-8 qs -p "$ROOT/frontend" >> "$R/qs.log" 2>&1 &
PIDS+=($!)
wait_frontend "$R/qs.log" "$since" 20 0.6 "$shown" || die "the frontend did not load (see $R/qs.log)"
ERROR_INK=$(tk_ipc tokens color.error)
ok "$(holds dot_gone)" "no mic dot while the microphone is closed"

echo "-- 2. dictation"
says "um so hello from the sandbox"
K act voice.listen '{"mode": "dictate"}' >/dev/null || die "voice.listen failed"
ok "$(holds wait_until 5 is mod.voice '(d.get("mic") or {}).get("live") is True and d.get("phase") == "listening"')" "listening: the microphone is open"
ok "$(holds wait_until 5 logged 'pw-record: opened')" "pw-record holds the microphone"
sleep 0.6
grim -g "$ISLAND_GEOM" "$OUT/suite-face-listening.png" || true
grim -g "$DOT_GEOM" "$OUT/suite-mic-dot.png" || true
ok "$(holds wait_until 10 is mod.voice 'd.get("phase") == "done"')" "the pause after the words ended the turn"
ok "$(holds logged 'wtype: So hello from the sandbox.')" "the cleaned words were typed"
ok "$(holds is mod.voice 'd.get("mic") == {"live": False}')" "the microphone is closed again"
# (the bracket keeps pgrep from finding its own command line)
ok "$(holds wait_until 3 sh -c "! pgrep -f 'voice/test/bin/pw-recor[d]' >/dev/null")" "pw-record ended with the turn"
ok "$(holds sh -c "! ls '$XDG_CACHE_HOME/kurashi/voice/'turn-*.wav >/dev/null 2>&1")" "the turn's WAV is gone"
grim -g "$ISLAND_GEOM" "$OUT/suite-face-done.png" || true
[ "$FAILS" = 0 ] || dump

echo "-- 3. a command"
sleep 4.5
says "Set a timer for five minutes."
K act voice.command '{}' >/dev/null || die "voice.command failed"
ok "$(holds wait_until 12 is mod.timer 'any(t.get("duration_ms") == 300000 for t in d.get("timers", []))')" "a 5-minute timer runs"
ok "$(holds wait_until 5 is mod.voice '(d.get("outcome") or {}).get("kind") == "ran"')" "the turn says it ran"
[ "$FAILS" = 0 ] || dump

echo "-- 4. a risky command (the daemon's ask class) waits for a yes"
sleep 4.5
says "log out"
K act voice.command '{}' >/dev/null || die "voice.command failed"
ok "$(holds wait_until 12 is mod.voice 'd.get("phase") == "asking" and d["asking"]["action"] == "session.logout" and d["asking"]["why"] == "risky"')" "it asks before logging out"
sleep 0.5
grim -g "$ISLAND_GEOM" "$OUT/suite-face-asking.png" || true
K act voice.confirm '{"yes": false}' >/dev/null || true
ok "$(holds wait_until 5 is mod.voice '(d.get("outcome") or {}).get("kind") == "cancelled"')" "No: not done"
ok "$(K ping >/dev/null 2>&1 && echo 1 || echo 0)" "the session is still there"
[ "$FAILS" = 0 ] || dump

echo "-- 5. the recorder"
sleep 4.5
K act voice.record '{}' >/dev/null || die "voice.record failed"
ok "$(holds wait_until 5 is mod.voice '(d.get("mic") or {}).get("use") == "record"')" "recording: the microphone is open for a memo"
ok "$(holds wait_until 5 dot_shows)" "the mic dot is on the screen ($(dot_px) px of the error colour)"
sleep 2
grim -g "$DOT_GEOM" "$OUT/suite-mic-dot-recording.png" || true
grim -g "$ISLAND_GEOM" "$OUT/suite-face-recording.png" || true
K act voice.record.stop '{}' >/dev/null || die "voice.record.stop failed"
ok "$(holds wait_until 5 is mod.voice.recordings 'd.get("count") == 1 and d["list"][0]["duration_ms"] > 1500')" "the memo is in the library"
REC=$XDG_DATA_HOME/kurashi/voice/recordings
ok "$([ "$(stat -c %a "$REC")" = 700 ] && echo 1 || echo 0)" "its folder is 0700"
ok "$([ "$(stat -c %a "$REC"/*.wav)" = 600 ] && [ "$(stat -c %a "$REC"/*.json)" = 600 ] && echo 1 || echo 0)" "its files are 0600"
ok "$(holds wait_until 5 dot_gone)" "the mic dot left with the microphone"
says "buy milk and eggs"
ID=$(tk_ipc mod.voice.recordings | python3 -c "import json,sys; print(json.load(sys.stdin)['list'][0]['id'])")
K act voice.transcribe "{\"id\": \"$ID\"}" >/dev/null || true
ok "$(holds wait_until 10 is mod.voice.recordings 'd["list"][0].get("transcript") == "buy milk and eggs"')" "its words are written out"

echo "-- 6. typed commands and speech"
K act voice.say '{"text": "next wallpaper"}' >/dev/null 2>&1 || true
ok "$(holds wait_until 5 is mod.voice '(d.get("outcome") or {}).get("kind") == "unavailable" and d["outcome"].get("action") == "wallpaper.next"')" "a command whose mod is off says so"
K act voice.speak '{"text": "Hello from Kurashi."}' >/dev/null || true
ok "$(holds wait_until 8 logged 'piper: Hello from Kurashi.')" "piper got the words"
ok "$(holds wait_until 8 logged 'pw-cat: 32000 bytes at 16000')" "the speakers played the whole second"

echo "-- 7. the views"
K act voice.open '{"tab": "recordings"}' >/dev/null || true
ok "$(holds wait_until 10 is runtime.ui 'd.get("panel") == "mod:voice:voice"')" "voice.open opens the panel"
wait_settled 6 0.6 "$CARD_GEOM"
grim "$OUT/suite-recordings.png"
K act voice.open '{"tab": "setup"}' >/dev/null || true
sleep 1
grim "$OUT/suite-setup.png"
K act voice.open '{"tab": "talk"}' >/dev/null || true
sleep 1
grim "$OUT/suite-talk.png"
K act ui.close '{}' >/dev/null || true
qml_warn=$(grep -c 'mods/voice' "$R/qs.log" 2>/dev/null || true)
ok "$([ "${qml_warn:-0}" = 0 ] && echo 1 || echo 0)" "no QML warning from the mod (${qml_warn:-0}; see $R/qs.log)"
ok "$(holds sh -c "! grep -q 'panicked' '$R/kurashid.log'")" "no panic in kurashid's log"

if [ -n "${VOICE_REAL_MODEL:-}" ] && [ -n "${VOICE_REAL_VOICE:-}" ] && [ -n "$REAL_WHISPER" ] && command -v piper >/dev/null; then
  echo "-- 8. the real recognizer"
  cp "$VOICE_REAL_MODEL" "$XDG_DATA_HOME/kurashi/voice/models/ggml-tiny.bin"
  K set mods.voice.model '"tiny"' >/dev/null
  echo "Set a timer for five minutes." | piper -m "$VOICE_REAL_VOICE" --output-raw 2>/dev/null > "$W/speech.raw"
  rate=$(python3 -c "import json,sys; print(json.load(open(sys.argv[1]))['audio']['sample_rate'])" "$VOICE_REAL_VOICE.json")
  ffmpeg -loglevel error -y -f s16le -ar "$rate" -ac 1 -i "$W/speech.raw" -ar 16000 -ac 1 "$VOICE_TEST_WAV"
  K act timer.stop_all '{}' >/dev/null || true
  touch "$VOICE_TEST_REAL"
  sleep 4.5
  K act voice.command '{}' >/dev/null || die "voice.command failed"
  ok "$(holds wait_until 30 is mod.voice 'd.get("phase") in ("done", "failed")')" "the real turn ended"
  echo "  heard: $(tk_ipc mod.voice | python3 -c "import json,sys; print(json.load(sys.stdin).get('heard'))")"
  ok "$(holds wait_until 5 is mod.timer 'any(t.get("duration_ms") == 300000 for t in d.get("timers", []))')" "whisper.cpp heard it, and a 5-minute timer runs"
  rm -f "$VOICE_TEST_REAL"
fi

[ "$FAILS" = 0 ] || { dump; grep 'mods/voice' "$R/qs.log" | head -20 || true; }
echo "test-voice: $CHECKS checks, $FAILS failed"
[ "$FAILS" = 0 ]
