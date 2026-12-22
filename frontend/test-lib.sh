#!/usr/bin/env bash
# Shared waits for the frontend suites (card W55): conditions instead of fixed sleeps. Source it after the sandbox's
# env lines are in effect (grim talks to $WAYLAND_DISPLAY):  . "$ROOT/frontend/test-lib.sh"
# (tools/test-suites.sh --all globs frontend/test-*.sh: run on its own, this file passes at once.)
if [ "${BASH_SOURCE[0]}" = "$0" ]; then echo "test-lib: a library the suites source, not a suite"; exit 0; fi
# KURASHI_HOST_BIN=<dir> runs a suite on another QML host (W120.2, tools/bench/sandbox.sh); here for a suite that sets
# its own PATH after the sandbox's env lines.
if [ -n "${KURASHI_HOST_BIN:-}" ]; then
  [ -x "$KURASHI_HOST_BIN/qs" ] || { echo "test-lib: no qs in KURASHI_HOST_BIN=$KURASHI_HOST_BIN" >&2; exit 3; }
  export PATH="$KURASHI_HOST_BIN:$PATH"
fi
# Every wait returns as soon as its condition holds; its timeout is the old fixed sleep or longer, so a suite is never
# slower than before, only faster. A fixed sleep stays where a suite measures time itself (an idle window, a dwell, a
# reveal's duration).

# _tl_ms <seconds>: whole milliseconds (decimals allowed).
_tl_ms() { awk -v s="$1" 'BEGIN { printf "%d", s * 1000 }'; }
_tl_now() { echo $(( $(date +%s%N) / 1000000 )); }

# now_ms: the clock in milliseconds. sleep_rest <t0 ms> <seconds>: sleeps until `seconds` after t0 — for a measurement
# (PSS) that was taken a fixed time after a start, while the start's own wait got shorter.
now_ms() { _tl_now; }
sleep_rest() {
  local left; left=$(( $1 + $(_tl_ms "$2") - $(_tl_now) ))
  [ "$left" -gt 0 ] && sleep "$(awk -v l="$left" 'BEGIN { printf "%.3f", l / 1000 }')"
  return 0
}

# log_size <file>: its size in bytes now (an offset for wait_for's "since").
log_size() { stat -c %s "$1" 2>/dev/null || echo 0; }

# wait_for <file> <ERE> [timeout s=10] [since byte=0]: 0 once a line of the file (after byte `since`) matches,
# 1 after the timeout.
wait_for() {
  local f=$1 pat=$2 end since=${4:-0}
  end=$(( $(_tl_now) + $(_tl_ms "${3:-10}") ))
  while :; do
    # (Not a pipe: grep -q leaves early and a big log's tail would die of SIGPIPE under pipefail.)
    grep -qE -- "$pat" < <(tail -c +"$(( since + 1 ))" "$f" 2>/dev/null) && return 0
    [ "$(_tl_now)" -ge "$end" ] && return 1
    sleep 0.05
  done
}

# wait_until <timeout s> <command …>: 0 once the command succeeds, 1 after the timeout.
wait_until() {
  local end; end=$(( $(_tl_now) + $(_tl_ms "$1") )); shift
  while :; do
    "$@" >/dev/null 2>&1 && return 0
    [ "$(_tl_now)" -ge "$end" ] && return 1
    sleep 0.05
  done
}

# _tl_trace <what> <max s> <ms>: each wait's length, for tuning, in the sandbox's test-lib.log.
_tl_trace() { echo "$1 max=${2:-} ${3}ms" >> "${XDG_RUNTIME_DIR:-/tmp}/test-lib.log" 2>/dev/null || true; }

# _tl_screen [geometry]: a hash of the screen (all outputs, or the region "x,y wxh"). Full size: grim's scaling costs
# ~0.7 s a frame on the CPU, a full PPM ~60 ms (measured).
# A failed capture (a timeout under load, the display going away) never ends a suite under `set -euo pipefail`: it
# hashes like any other, so two failures in a row read as a still screen.
_tl_screen() {
  if [ -n "${1:-}" ]; then timeout 10 grim -t ppm -g "$1" - 2>/dev/null | md5sum || true
  else timeout 10 grim -t ppm - 2>/dev/null | md5sum || true; fi
}

# wait_settled [max s=10] [quiet s=0.6] [geometry]: returns once the screen (or the region) has not changed for `quiet`
# seconds — the surfaces stand and their motion ended — or after `max` (then it says so on stderr). Always 0: it is the
# wait that replaced a fixed sleep of `max`, and the checks after it judge what is on screen.
# A change that starts later than `quiet` after the call (a hover dwell, a timer) is not waited for: use wait_for there.
wait_settled() {
  local max quiet g=${3:-} t0 now last="" h since
  max=$(_tl_ms "${1:-10}"); quiet=$(_tl_ms "${2:-0.6}")
  t0=$(_tl_now); since=$t0
  while :; do
    h=$(_tl_screen "$g")
    now=$(_tl_now)
    if [ "$h" != "$last" ]; then last=$h; since=$now
    elif [ $(( now - since )) -ge "$quiet" ]; then _tl_trace settled "$1" $(( now - t0 )); return 0; fi
    if [ $(( now - t0 )) -ge "$max" ]; then
      echo "test-lib: the screen did not settle in ${1:-10} s${g:+ ($g)}" >&2
      _tl_trace "not-settled" "$1" $(( now - t0 ))
      return 0
    fi
    sleep 0.1
  done
}

# screen_hash [geometry]: the screen now, for wait_frontend's "changed from" (take it before starting the frontend).
screen_hash() { _tl_screen "${1:-}"; }

# wait_frontend <qs log> [since byte=0] [max s=15] [quiet s=0.6] [hash before]: the frontend loaded its configuration
# (Quickshell's "Configuration Loaded" after byte `since`), drew (the screen is no longer `hash before`, when given:
# an unchanged empty screen is not a settled one) and the screen settled after it. 1 when it never loaded.
wait_frontend() {
  local log=$1 since=${2:-0} max=${3:-15} quiet=${4:-0.6} bare=${5:-} end t0
  t0=$(_tl_now)
  # (a sandbox compiles every QML file afresh: 3 s on a quiet machine, over 15 s at a load of 35;
  # TL_LOAD_S for a frontend that is slow on purpose)
  wait_for "$log" 'Configuration Loaded' "${TL_LOAD_S:-60}" "$since" || return 1
  _tl_trace loaded "$max" $(( $(_tl_now) - t0 ))
  if [ -n "$bare" ]; then
    end=$(( $(_tl_now) + $(_tl_ms "$max") ))
    while [ "$(_tl_screen)" = "$bare" ] && [ "$(_tl_now)" -lt "$end" ]; do sleep 0.05; done
  fi
  wait_settled "$max" "$quiet"
}

# wait_log_quiet <file> <ERE> <quiet s> [max s=10]: returns once no new line matching the ERE (say a WAYLAND_DEBUG
# commit) was written for `quiet` seconds, or after `max`. Always 0 (a start-up wait before an idle window).
wait_log_quiet() {
  local f=$1 pat=$2 quiet max t0 off size n since now
  quiet=$(_tl_ms "$3"); max=$(_tl_ms "${4:-10}")
  t0=$(_tl_now); since=$t0; off=$(log_size "$f")
  while :; do
    size=$(log_size "$f")
    n=0
    # Only the bytes written since the last look (a WAYLAND_DEBUG log grows by megabytes).
    [ "$size" -gt "$off" ] && n=$(tail -c +"$(( off + 1 ))" "$f" | head -c "$(( size - off ))" | grep -cE -- "$pat" || true)
    off=$size
    now=$(_tl_now)
    if [ "${n:-0}" -gt 0 ]; then since=$now
    elif [ $(( now - since )) -ge "$quiet" ]; then return 0; fi
    [ $(( now - t0 )) -ge "$max" ] && return 0
    sleep 0.1
  done
}

# The suites' IPC client and pixel reader (W89) live in tools/testkit. tk_ipc runs the client: `tk_ipc <doc>`,
# `tk_ipc sub <doc>` (a daemon error prints null), `tk_ipc <doc> count <s>`, `tk_ipc act <action> [json]`,
# `tk_ipc tokens <key>...`. KIT is the kit's directory: an analysis script puts it on sys.path (python3 -I ignores
# PYTHONPATH, so exporting that would not reach the suites' scripts).
export KIT=$ROOT/tools/testkit
tk_ipc() { timeout 10 python3 -I "$KIT/ipc.py" "$@"; }

# The head of a suite's config.toml (W55, rule 10): motion off, no idle lock, and a fixed look, so a suite's shots and
# pixel reads do not depend on the machine's defaults. `tk_quiet_config [style] [scheme]` (sekai, dark by default); the
# suite appends its own keys after it.
tk_quiet_config() {
  printf 'theme.motion.profile = "none"\nidle.enabled = false\ntheme.colors.scheme = "%s"\ntheme.style = "%s"\n' \
    "${2:-dark}" "${1:-sekai}"
}

# Nested-niri suites (tools/bench/niri-sandbox.sh as $SB; rule 10, W93): the CLI against the sandbox's daemon, one raw
# message's first answer, a document's first snapshot, a substring test. A suite that defines its own after sourcing
# this file keeps its own.
K() { "$SB" act "$@"; }
raw() { K raw "$1" 2>&1 | head -1; }
doc() { raw "{\"t\":\"sub\",\"id\":\"s\",\"doc\":\"$1\"}"; }
has() { case "$1" in *"$2"*) return 0 ;; *) return 1 ;; esac; }
# One screen pixel as "r g b" (0–255): `pixel <x> <y>` in layout coordinates (test-bars, test-frame, test-sidebar-sheet).
pixel() { grim -t ppm -g "$1,$2 1x1" - | tail -c 3 | od -An -tu1 | xargs; }
# One virtual pointer for a whole suite (tools/bench/wl_pointer.py --serve on a fifo, fd 7; needs W and ROOT): `start_pointer`,
# `ptr move x y` / `ptr click x y left` (then 0.5 s to settle), `stop_pointer` (before the sandbox stops; idempotent).
PTR_PID=${PTR_PID:-}
start_pointer() {
  rm -f "$W/ptr"; mkfifo "$W/ptr"
  python3 -I "$ROOT/tools/bench/wl_pointer.py" --serve < "$W/ptr" >> "$W/ptr.log" 2>&1 &
  PTR_PID=$!
  exec 7> "$W/ptr"
}
stop_pointer() {
  [ -n "$PTR_PID" ] || return 0
  exec 7>&-
  wait "$PTR_PID" 2>/dev/null || true
  PTR_PID=""
}
ptr() { echo "$*" >&7; sleep 0.5; }
# The test window (an xdg toplevel the compositor tiles; needs W and R): `window_rect` starts it and leaves its rect in
# `rect` ("x y w h", from sway's tree) once the screen stands still; `close_window` ends it (test-frame, test-bars,
# test-sidebar-sheet). It has no title bar or border, so its rect is where its content starts.
WIN=${WIN:-}
window_rect() {
  [ -f "$W/win.qml" ] || cat > "$W/win.qml" <<'QML'
import QtQuick
import Quickshell
ShellRoot { FloatingWindow { color: "#c03030"; implicitWidth: 400; implicitHeight: 300 } }
QML
  env -u KURASHI_SOCKET qs -p "$W/win.qml" >> "$R/win.log" 2>&1 &
  WIN=$!
  rect=""
  for _ in $(seq 50); do
    rect=$(swaymsg -t get_tree -r | jq -r --argjson p "$WIN" '.. | select(.pid? == $p) | .rect | "\(.x) \(.y) \(.width) \(.height)"' | head -1)
    [ -n "$rect" ] && break; sleep 0.1
  done
  wait_settled 1.5 0.5
  rect=$(swaymsg -t get_tree -r | jq -r --argjson p "$WIN" '.. | select(.pid? == $p) | .rect | "\(.x) \(.y) \(.width) \(.height)"' | head -1)
  return 0
}
close_window() { [ -n "$WIN" ] && { kill "$WIN" 2>/dev/null || true; wait "$WIN" 2>/dev/null || true; }; WIN=""; wait_settled 1 0.5; }

# ---- The real shell for a mod's suite (I646): the real kurashid and the real Quickshell frontend in the headless sway
# sandbox, with the checks' bookkeeping. Sourced as the rest; set ROOT, BIN (kurashid and kurashi) and TEST (the
# script's name, for its words) first. A suite that defines its own helper after sourcing keeps its own.
#   real_sandbox <name>    the sandbox `name` from nothing (a collection or state file left from an earlier run would be
#                          read as this one's), the binaries copied in (a rebuild meanwhile does not change what runs),
#                          config, state, data, cache and HOME of its own; sets R (its runtime dir), W (the binaries) and
#                          FAKEBIN (first on the daemon's PATH: a stand-in `systemd-run --scope … -- cmd` that executes
#                          cmd here, so nothing reaches the user's systemd and the PID stays the command's)
#   real_daemon [mod]      kurashid with FAKEBIN first on its PATH, no system bus and no sound; with `mod`, the mod
#                          switched on and its document served (`mod.<mod>` available); its PID in DAEMON
#   real_frontend          the frontend on the sandbox's screen (a plain background first), loaded; its PID in FRONTEND
#   real_stop              kills both and only this sandbox's processes (a suite's own EXIT trap calls it last)
#   real_verdict <mod>     no QML error or warning from the mod (with QML_ALL=1, no QML error anywhere), no panic in
#                          kurashid's log; the count of the checks, and the verdict (exit 1 on a failure)
#   real_sandbox also defines the checks' helpers (other suites keep theirs: they never call it; a suite's own helper of
#   the same name goes after the call): ok <0|1> <words>, holds <command …> (1 when it succeeds), is <doc> <python
#   condition on d>, K <kurashi args…>, key <wl_keys args…>, die <words>; FAILS and CHECKS count.
real_sandbox() {
  REAL_NAME=$1
  FAILS=0 CHECKS=0 DAEMON='' FRONTEND=''
  die() { echo "${TEST:-test}: $*" >&2; exit 1; }
  ok() { CHECKS=$((CHECKS + 1)); if [ "$1" = 1 ]; then echo "ok: $2"; else echo "FAIL: $2"; FAILS=$((FAILS + 1)); fi; }
  holds() { if "$@"; then echo 1; else echo 0; fi; }
  is() { tk_ipc "$1" | python3 -c "import json,sys; d = json.load(sys.stdin) or {}; sys.exit(0 if ($2) else 1)" 2>/dev/null; }
  key() { timeout 20 python3 -I "$ROOT/tools/bench/wl_keys.py" "$@" >> "$R/keys.log" 2>&1 || true; }
  eval "$("$ROOT/tools/bench/sandbox.sh" start "$REAL_NAME")"
  R=$XDG_RUNTIME_DIR
  W=$R/work
  FAKEBIN=$W/bin
  rm -rf "$R/xdg" "$R/home" "$R/tmp" "$R/kurashi"
  mkdir -p "$W" "$FAKEBIN" "$R/kurashi"
  cp "$BIN/kurashid" "$BIN/kurashi" "$W/"
  rm -f "$R/qs.log" "$R/kurashid.log"
  K() { timeout 15 "$W/kurashi" "$@"; }
  wait_until 30 swaymsg -t get_outputs >/dev/null 2>&1 || die "the headless compositor does not answer (see $R/sway.log)"
  export XDG_CONFIG_HOME=$R/xdg/config XDG_STATE_HOME=$R/xdg/state XDG_DATA_HOME=$R/xdg/data XDG_CACHE_HOME=$R/xdg/cache
  export HOME=$R/home KURASHI_DATA_DIR=$ROOT
  mkdir -p "$XDG_CONFIG_HOME/kurashi" "$XDG_STATE_HOME" "$XDG_DATA_HOME" "$XDG_CACHE_HOME" "$HOME"
  printf '%s\n' '#!/usr/bin/env bash' 'while [ $# -gt 0 ] && [ "$1" != "--" ]; do shift; done' 'shift' 'exec "$@"' \
    > "$FAKEBIN/systemd-run"
  chmod +x "$FAKEBIN/systemd-run"
}
real_daemon() {
  env PATH="$FAKEBIN:$PATH" LC_ALL=en_US.UTF-8 LANG=en_US.UTF-8 DBUS_SYSTEM_BUS_ADDRESS="unix:path=$R/no-system-bus" \
    PULSE_SERVER="unix:$R/no-pulse/native" PULSE_RUNTIME_PATH="$R/no-pulse" "$W/kurashid" >> "$R/kurashid.log" 2>&1 &
  DAEMON=$!
  wait_until 40 K ping >/dev/null 2>&1 || die "kurashid did not come up (see $R/kurashid.log)"
  [ -n "${1:-}" ] || return 0
  K act mod.enable "{\"id\": \"$1\"}" >/dev/null 2>&1 || true
  wait_until 20 is "mod.$1" 'd.get("available") is True' || die "mod.$1 is not served (mod.enable: see $R/kurashid.log)"
}
real_frontend() {
  swaymsg output '*' bg '#8fb8c8' solid_color >/dev/null 2>&1 || true
  local before since
  before=$(screen_hash)
  since=$(log_size "$R/qs.log")
  env -u KURASHI_SOCKET LC_ALL=en_US.UTF-8 LANG=en_US.UTF-8 qs -p "$ROOT/frontend" >> "$R/qs.log" 2>&1 &
  FRONTEND=$!
  wait_frontend "$R/qs.log" "$since" 20 0.6 "$before" || die "the frontend did not load (see $R/qs.log)"
}
real_stop() {
  for p in $FRONTEND $DAEMON; do kill "$p" 2>/dev/null || true; wait "$p" 2>/dev/null || true; done
  "$ROOT/tools/bench/sandbox.sh" stop "$REAL_NAME" >/dev/null || true
}
real_verdict() {
  local re='ReferenceError|TypeError|binding loop|is not a function|is not defined|is not a type|Cannot assign|Unable to assign|Cannot read'
  if [ "${QML_ALL:-0}" = 1 ] && grep -aE "$re" "$R/qs.log" >/dev/null 2>&1; then
    echo "QML errors in qs.log: $(grep -aE "$re" "$R/qs.log" | head -5)" >&2
    FAILS=$((FAILS + 1))
  elif grep -aE "$re" "$R/qs.log" | grep -a "mods/$1" >/dev/null 2>&1; then
    echo "QML errors from the mod: $(grep -aE "$re" "$R/qs.log" | grep -a "mods/$1" | head -5)" >&2
    FAILS=$((FAILS + 1))
  fi
  if grep -ai "mods/$1" "$R/qs.log" 2>/dev/null | grep -Eiq 'warn|error'; then
    echo "QML warnings from the mod: $(grep -ai "mods/$1" "$R/qs.log" | grep -Ei 'warn|error' | head -8)" >&2
    FAILS=$((FAILS + 1))
  fi
  grep -q panicked "$R/kurashid.log" 2>/dev/null && { echo "kurashid panicked (see $R/kurashid.log)" >&2; FAILS=$((FAILS + 1)); }
  echo "checks: $((CHECKS - FAILS)) of $CHECKS passed"
  [ "$FAILS" -eq 0 ] || die "$FAILS failure(s); logs in $R"
  echo "ok"
}

# (session 38: test-toasts' and the calendar's, one place) — the caller's `fail` reports.
# burst <file prefix> <ms list> <crop> <command ...>: the command, and one grim per offset, each on its own clock.
burst() {
  local pre=$1 at=$2 crop=$3 gp=() t t0 cp
  shift 3
  t0=$(date +%s%N)
  "$@" >/dev/null &
  cp=$!
  for t in $at; do
    ( now=$(date +%s%N); w=$(( t - (now - t0) / 1000000 )); [ "$w" -gt 0 ] && sleep "$(printf '%d.%03d' $((w / 1000)) $((w % 1000)))"
      grim -g "$crop" "$pre-$t.png" ) &
    gp+=("$!")
  done
  for p in "${gp[@]}"; do wait "$p" || fail "grim failed ($pre)"; done
  wait "$cp" || fail "command failed ($pre: $*)"
}
