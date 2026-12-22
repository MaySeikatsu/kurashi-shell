#!/usr/bin/env bash
# The shell's niri sandbox (tools/bench/niri-sandbox.sh) with this frontend in the main one's place: same commands, same
# isolation (nested niri in a headless sway, own home, own bus, own socket). Run in the shell's `nix develop`.
#
#   sandbox.sh start <config.toml> [wallpaper.png]    …then shot, act, click, niri, spawn, stop as there
#   sandbox.sh keys <key>…  |  press <x> <y> <left|middle|right>  |  say <pleamar's --say words>
#
# KURASHI_PLEAMAR: the bridge program (default: the debug build in $CARGO_TARGET_DIR); KURASHI_PLEAMAR_BIN: pleamar.
# KURASHI_PLEAMAR_MOCK=1: kurashi-mock instead of kurashid (KURASHI_MOCK_ARGS: its arguments).
# KURASHI_PLEAMAR_ENV: `NAME=value …` for the frontend alone.
set -euo pipefail
HERE=$(cd "$(dirname "$0")/.." && pwd)
SHELL_ROOT=$(cd "$HERE/../.." && pwd)
export KURASHI_NIRI_SB_NAME=${KURASHI_NIRI_SB_NAME:-niri-pleamar}
export KURASHI_NIRI_SB_OUT=${KURASHI_NIRI_SB_OUT:-/tmp/kurashi-niri-sb-out-$KURASHI_NIRI_SB_NAME}
RUNTIME=/tmp/kurashi-sb-$KURASHI_NIRI_SB_NAME
if [ "${1:-}" = start ]; then
  bin=${KURASHI_PLEAMAR:-${CARGO_TARGET_DIR:-$HERE/bridge/target}/debug/kurashi-pleamar}
  daemon=${KURASHI_BIN_DIR:-$SHELL_ROOT/target/debug}
  [ -x "$bin" ] || { echo "sandbox: no $bin" >&2; exit 1; }
  shim=$KURASHI_NIRI_SB_OUT/shim
  mkdir -p "$shim/bin" "$shim/qs"
  {
    echo '#!/bin/sh'
    echo "export PATH='$(dirname "$bin")':\"\$PATH\""
    echo "export KURASHI_PLEAMAR_BIN='${KURASHI_PLEAMAR_BIN:-pleamar}' KURASHI_PLEAMAR_SCENES='${KURASHI_PLEAMAR_SCENES:-$HERE/scene}'"
    [ -z "${KURASHI_PLEAMAR_ENV:-}" ] || echo "export $KURASHI_PLEAMAR_ENV"
    # (the daemon starts Settings as `qs -p …/settings`, and asks a running one with `qs … ipc call settings …`)
    echo "case \"\$*\" in *' ipc '*) exit 1 ;; */settings*) exec '$bin' settings >\"\$XDG_RUNTIME_DIR/settings.log\" 2>&1 ;; esac"
    echo "exec '$bin'"
  } > "$shim/qs/qs"
  {
    echo '#!/bin/sh'
    if [ -n "${KURASHI_PLEAMAR_MOCK:-}" ]; then
      echo "exec '$daemon/kurashi-mock' --socket \"\$KURASHI_SOCKET\" ${KURASHI_MOCK_ARGS:-}"
    else
      echo "exec '$daemon/kurashid' \"\$@\""
    fi
  } > "$shim/bin/kurashid"
  ln -sf "$daemon/kurashi" "$shim/bin/kurashi"
  chmod +x "$shim/qs/qs" "$shim/bin/kurashid"
  export PATH="$shim/qs:$PATH"
fi
case "${1:-}" in
keys | press)
  what=$1
  shift
  export XDG_RUNTIME_DIR=$RUNTIME WAYLAND_DISPLAY=wayland-1
  if [ "$what" = keys ]; then
    exec python3 -I "$SHELL_ROOT/tools/bench/wl_keys.py" "$@"
  fi
  exec python3 -I "$SHELL_ROOT/tools/bench/wl_pointer.py" click "$@"
  ;;
say)
  shift
  exec env XDG_RUNTIME_DIR="$RUNTIME" PLEAMAR_SOCKETS="$RUNTIME/kurashi-pleamar/sockets" HOME="$RUNTIME/home" \
    PLEAMAR_NO_SKILL_REFRESH=1 "${KURASHI_PLEAMAR_BIN:-pleamar}" --say "$@"
  ;;
esac
export KURASHI_BIN_DIR=$KURASHI_NIRI_SB_OUT/shim/bin
exec "$SHELL_ROOT/tools/bench/niri-sandbox.sh" "$@"
