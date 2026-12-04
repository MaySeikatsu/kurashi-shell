#!/usr/bin/env bash
# The pointer effects mod in the REAL shell (W108, docs/ux/light-core.md), invisibly: the real kurashid and the real
# Quickshell frontend in the headless sway sandbox, a virtual pointer sweeping the output. The frontend runs with
# WAYLAND_DEBUG=client, so each check reads which layer surfaces it made:
#   1. mod off: a sweep makes no `kurashi-pointer` surface (the core has no effects sheet any more);
#   2. mod on (trail): a sweep makes one, and its surface is destroyed once the pointer rests (0 frames at rest);
#   3. the Lightweight mode on: a sweep makes none; off again: one is made;
#   4. no QML warning from the mod, no panic in kurashid's log.
#   KURASHI_BIN_DIR=<dir with kurashid and kurashi> timeout 600 nix develop -c mods/pointer/test/test-pointer.sh [name]
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
. "$ROOT/frontend/test-lib.sh"
SB=${1:-w108-pointer}
BIN=${KURASHI_BIN_DIR:-${CARGO_TARGET_DIR:-$ROOT/target}/debug}
PASSED=0 FAILED=0
verdict() {
  if [ "$1" = 1 ]; then PASSED=$((PASSED + 1)); echo "ok: $2"
  else FAILED=$((FAILED + 1)); echo "FAIL: $2"; fi
}
bail() { echo "test-pointer: $*" >&2; exit 1; }
held() { if "$@"; then echo 1; else echo 0; fi; }

eval "$("$ROOT/tools/bench/sandbox.sh" start "$SB")"
RUN=$XDG_RUNTIME_DIR
WORK=$RUN/work
rm -rf "$RUN/xdg" "$RUN/home" "$RUN/qs.log" "$RUN/kurashid.log" "$RUN/wl.log"
mkdir -p "$WORK" "$RUN/kurashi" && cp "$BIN/kurashid" "$BIN/kurashi" "$WORK/"
CHILDREN=()
finish() {
  for c in "${CHILDREN[@]}"; do kill "$c" 2>/dev/null || true; wait "$c" 2>/dev/null || true; done
  "$ROOT/tools/bench/sandbox.sh" stop "$SB" >/dev/null || true
}
trap finish EXIT
wait_until 30 swaymsg -t get_outputs >/dev/null 2>&1 || bail "the headless compositor does not answer"

for v in CONFIG STATE DATA CACHE; do export "XDG_${v}_HOME=$RUN/xdg/${v,,}"; done
export HOME=$RUN/home KURASHI_DATA_DIR=$ROOT
mkdir -p "$XDG_CONFIG_HOME/kurashi" "$XDG_STATE_HOME" "$XDG_DATA_HOME" "$XDG_CACHE_HOME" "$HOME"
kc() { timeout 15 "$WORK/kurashi" "$@"; }
# The decoration needs motion (none is drawn with motion off), so the default profile stays; the texture is off.
cat > "$XDG_CONFIG_HOME/kurashi/config.toml" <<TOML
theme.texture.kind = "none"

[mods.pointer]
decoration = "trail"
TOML
env LC_ALL=en_US.UTF-8 LANG=en_US.UTF-8 DBUS_SYSTEM_BUS_ADDRESS="unix:path=$RUN/no-system-bus" \
  PULSE_SERVER="unix:$RUN/no-pulse/native" "$WORK/kurashid" >> "$RUN/kurashid.log" 2>&1 &
CHILDREN+=($!)
wait_until 15 kc ping >/dev/null 2>&1 || bail "kurashid did not come up (see $RUN/kurashid.log)"
mark=$(log_size "$RUN/qs.log")
env -u KURASHI_SOCKET LC_ALL=en_US.UTF-8 LANG=en_US.UTF-8 WAYLAND_DEBUG=client qs -p "$ROOT/frontend" \
  > "$RUN/qs.log" 2> "$RUN/wl.log" &
CHILDREN+=($!)
wait_until 30 grep -q 'kurashi-stage' "$RUN/wl.log" || bail "the frontend made no Stage (see $RUN/qs.log)"
sleep 2

# made: how many `kurashi-pointer` layer surfaces the frontend has asked for so far.
made() { grep -c '"kurashi-pointer"' "$RUN/wl.log" || true; }
sweep() { python3 -I "$ROOT/tools/bench/wl_pointer.py" sweep 200 300 1800 900 1.5 >/dev/null 2>&1 || true; }
pointer_on() { tk_ipc mods | python3 -I -c "import json,sys; d = json.load(sys.stdin); sys.exit(0 if any(m['id'] == 'pointer' and m.get('state') == 'enabled' for m in d.get('mods', [])) else 1)" 2>/dev/null; }

echo "-- 1. the mod off"
before=$(made)
sweep
sleep 1
verdict "$(held test "$(made)" = "$before")" "off: a sweep makes no pointer surface"

echo "-- 2. the mod on"
kc act mod.enable '{"id": "pointer"}' >/dev/null || bail "mod.enable pointer failed"
wait_until 10 pointer_on || bail "the pointer mod did not enable"
sleep 1
before=$(made)
sweep
verdict "$(held wait_until 5 test "$(made)" -gt "$before")" "on: a sweep makes the pointer surface"
# At rest: the sheet goes (its surface destroyed) once the marks have faded, so it draws nothing more.
sid=$(grep -a '"kurashi-pointer"' "$RUN/wl.log" | tail -1 | grep -o 'wl_surface#[0-9]*' | head -1)
gone() { grep -aq "${sid}\.destroy" "$RUN/wl.log"; }
verdict "$(held wait_until 5 gone)" "on: the sheet is gone once the pointer rests ($sid)"

echo "-- 3. the Lightweight mode"
kc set lightweight.on true >/dev/null || bail "cannot switch the Lightweight mode on"
sleep 1
before=$(made)
sweep
sleep 1
verdict "$(held test "$(made)" = "$before")" "lightweight: a sweep makes no pointer surface"
kc set lightweight.on false >/dev/null || bail "cannot switch the Lightweight mode off"
sleep 1
before=$(made)
sweep
verdict "$(held wait_until 5 test "$(made)" -gt "$before")" "lightweight off: the trail is back"

echo "-- 4. the logs"
if grep -a 'mods/pointer' "$RUN/qs.log" | grep -Eiq 'warn|error|ReferenceError|TypeError|binding loop|Cannot'; then
  echo "QML from the mod: $(grep -a 'mods/pointer' "$RUN/qs.log" | grep -Ei 'warn|error|Reference|Type|loop|Cannot' | head -8)" >&2
  FAILED=$((FAILED + 1))
fi
if grep -q panicked "$RUN/kurashid.log" 2>/dev/null; then echo "kurashid panicked (see $RUN/kurashid.log)" >&2; FAILED=$((FAILED + 1)); fi
echo "checks: $PASSED passed, $FAILED failed"
[ "$FAILED" -eq 0 ] || bail "$FAILED failure(s); logs in $RUN"
echo "ok"
