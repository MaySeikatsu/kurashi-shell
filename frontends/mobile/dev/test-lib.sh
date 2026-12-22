#!/usr/bin/env bash
# What the mobile suites share (W116): the real kurashid and the mobile shell in the headless sway sandbox, with made-up
# apps. Sourced after ROOT, BIN and TEST are set; stands on frontend/test-lib.sh.
. "$ROOT/frontend/test-lib.sh"
MOB=$ROOT/frontends/mobile

# mob_sandbox <name>: the sandbox, the apps and the config in place, nothing started.
mob_sandbox() {
  real_sandbox "$1"
  bash "$MOB/dev/seed.sh" "$W/seed"
  cp -r "$W/seed/applications" "$W/seed/demo" "$XDG_DATA_HOME/"
  export XDG_DATA_DIRS=$W/seed/share QS_ICON_THEME=breeze
  cp "$MOB/dev/config.toml" "$XDG_CONFIG_HOME/kurashi/config.toml"
  rm -f "$R/wl.old" "$R/wl.log"         # (a sandbox of that name may have run before)
}
# mob_pair: a second output under the first, and the roles by name (headless outputs have no physical size).
mob_pair() {
  "$ROOT/tools/bench/sandbox.sh" output-add "$REAL_NAME"
  swaymsg output HEADLESS-1 resolution 1920x1080 scale 2.25 pos 0 0 >/dev/null
  swaymsg output HEADLESS-2 resolution 1240x1080 scale 2.5 pos 178 480 >/dev/null
  export KURASHI_MOBILE_SCREENS=main=HEADLESS-1,companion=HEADLESS-2
}
# mob_start: the shell with its Wayland traffic in wl.log (the commits are counted there) and its own log in qs.log.
# (LOUD= starts it without the traffic: for the memory).
mob_start() {
  local before; before=$(screen_hash)
  [ ! -f "$R/wl.log" ] || cat "$R/wl.log" >> "$R/wl.old"
  : > "$R/wl.log"
  env -u KURASHI_SOCKET KURASHI_MOBILE_TEST=1 LC_ALL=en_US.UTF-8 ${LOUD-WAYLAND_DEBUG=client} sh "$MOB/launch.sh" > "$R/wl.log" 2>&1 7>&- 8>&- &
  FRONTEND=$!
  wait_for "$R/wl.log" "Configuration Loaded" 60 || true   # (a loaded machine takes its time)
  wait_frontend "$R/wl.log" 0 25 1 "$before" || die "the mobile shell did not load (see $R/wl.log)"
}
# mob_overlay <scenes…>: overlay.py before the daemon, laying made-up fields over its documents (scenes.json); then
# scene <scenes…> changes them.
OVERLAY=''
mob_overlay() {
  sed "s!@COVER@!file://$W/seed/cover.png!" "$MOB/dev/scenes.json" > "$W/scenes.json"
  echo "$*" > "$W/scene"
  python3 -I "$MOB/dev/overlay.py" "$KURASHI_SOCKET" "$W/scenes.json" "$W/scene" >> "$W/overlay.log" 2>&1 &
  OVERLAY=$!
}
scene() { printf '%s\n' "$*" > "$W/scene"; sleep 1.5; }
# One virtual keyboard for the whole suite, on fd 8 (a keyboard that goes away takes the focus with it): start_keys, then
# press <wl_keys args…>.
KEYS_PID=''
start_keys() {
  rm -f "$W/keys"; mkfifo "$W/keys"
  python3 -I "$MOB/dev/keys.py" --serve < "$W/keys" >> "$R/keys.log" 2>&1 7>&- &
  KEYS_PID=$!
  exec 8> "$W/keys"
}
press() { echo "$*" >&8; sleep 0.4; }
mob_stop() {
  [ -z "$OVERLAY" ] || kill "$OVERLAY" 2>/dev/null || true
  exec 8>&- 2>/dev/null || true
  [ -z "$KEYS_PID" ] || kill "$KEYS_PID" 2>/dev/null || true
  [ -z "$PTR_PID" ] || kill "$PTR_PID" 2>/dev/null || true
  stop_pointer
  real_stop
}
mob() { timeout 10 qs -p "$MOB" ipc call mobile "$@"; }
# st <python condition on s, its state>
st() { mob state 2>/dev/null | python3 -c "import json,sys; s = json.load(sys.stdin); sys.exit(0 if ($1) else 1)" 2>/dev/null; }
soon() { wait_until "${LONG:-15}" "$@" && echo 1 || echo 0; }
# frames <seconds>: the shell's commits in that time, once it has been still for 1.5 s; never across a minute's turn
# (the clock's one frame a minute is allowed).
COMMIT='wl_surface[#@][0-9]+\.commit\('
frames() {
  local left n0 n1
  wait_log_quiet "$R/wl.log" "$COMMIT" 1.5 12
  left=$((60 - 10#$(date +%S)))
  [ "$left" -gt $(($1 + 1)) ] || { sleep $((left + 3)); wait_log_quiet "$R/wl.log" "$COMMIT" 1 6; }
  n0=$(grep -cE "$COMMIT" "$R/wl.log"); sleep "$1"; n1=$(grep -cE "$COMMIT" "$R/wl.log")
  echo $((n1 - n0))
}
still() { local n; n=$(frames 10); ok "$([ "$n" = 0 ] && echo 1 || echo 0)" "$1: $n frames in 10 s"; }
# pss: the shell's memory in MiB.
# (the GPU driver's device mappings left out, as docs/BENCH.md does, I93)
pss() { awk '/^[0-9a-f]+-[0-9a-f]+ / {n = $6} /^Pss:/ && n !~ /^\/dev\/(nvidia|dri)/ {p += $2} END {printf "%.1f\n", p / 1024}' "/proc/$1/smaps"; }
# layers: the shell's layer surfaces now, from its own traffic (made less destroyed).
layers() { awk '/-> zwlr_layer_shell_v1[#@][0-9]+\.get_layer_surface/ {n++} /-> zwlr_layer_surface_v1[#@][0-9]+\.destroy/ {n--} END {print n + 0}' "$R/wl.log"; }
layers_are() { [ "$(layers)" "$1" "$2" ]; }
windows() { swaymsg -t get_tree -r | jq '[.. | select(.app_id? != null and .pid? != null) | .app_id] | length'; }
# the targets under 44 px (Remote's small); the shared pages' own small controls are request 904's
small() { local s; s=$(mob small); ok "$([ "$s" = '{}' ] && echo 1 || echo 0)" "targets of 44 px and more: $1${s:+ $s}"; }
# (the harness' errors of any file of the folder)
mob_verdict() {
  touch "$R/wl.old"
  cat "$R/wl.old" "$R/wl.log" | sed -E 's/\x1b\[[0-9;]*m//g' | grep -aE '^ *(WARN|ERROR)|TypeError|ReferenceError|binding loop' \
    | grep -avE 'host portal|Socket|kurashi-previews|character encoding|LC_ALL|fontconfig|unexpected wl_keyboard' > "$R/qs.log" || true
  if [ -s "$R/qs.log" ]; then echo "FAIL: warnings from the shell:"; sort "$R/qs.log" | uniq -c | head -12; FAILS=$((FAILS + 1)); fi
  grep -q panicked "$R/kurashid.log" && { echo "FAIL: kurashid panicked"; FAILS=$((FAILS + 1)); }
  echo "checks: $((CHECKS - FAILS)) of $CHECKS passed"
  [ "$FAILS" = 0 ] || die "$FAILS failure(s); logs in $R"
  echo "$TEST: ok"
}