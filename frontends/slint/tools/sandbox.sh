#!/usr/bin/env bash
# The shell's niri sandbox (tools/bench/niri-sandbox.sh) with this frontend in the main one's place: same commands, same
# isolation (nested niri in a headless sway, own home, own bus, own socket). Run in the shell's `nix develop`.
#
#   sandbox.sh start <config.toml> [wallpaper.png]    …then shot, act, click, niri, spawn, stop as there
#
# KURASHI_SLINT_BIN: the binary (default: the debug build in $CARGO_TARGET_DIR); KURASHI_SLINT_ARGS: its arguments.
# KURASHI_SLINT_MOCK=1: kurashi-mock instead of kurashid (KURASHI_MOCK_ARGS: its arguments).
# KURASHI_SLINT_RELAY=1: tools/relay.py between the two; $XDG_RUNTIME_DIR/relay/<document>.json replaces a document.
# KURASHI_SLINT_ENV: `NAME=value …` for the frontend alone.
# KURASHI_SLINT_LANG: the daemon's language (ja_JP.UTF-8).
# KURASHI_SLINT_SHOWCASE=1: the showcase's look, palette and mod in the sandbox, and its switch for the frontend.
# KURASHI_SLINT_DEBUG=1: libwayland's log of what the frontend sends, in $XDG_RUNTIME_DIR/qs.log (Settings: settings.log).
set -euo pipefail
HERE=$(cd "$(dirname "$0")/.." && pwd)
SHELL_ROOT=$(cd "$HERE/../.." && pwd)
export KURASHI_NIRI_SB_NAME=${KURASHI_NIRI_SB_NAME:-niri-slint}
export KURASHI_NIRI_SB_OUT=${KURASHI_NIRI_SB_OUT:-/tmp/kurashi-niri-sb-out-$KURASHI_NIRI_SB_NAME}
if [ "${1:-}" = start ]; then
  bin=${KURASHI_SLINT_BIN:-${CARGO_TARGET_DIR:-$HERE/target}/debug/kurashi-slint}
  daemon=${KURASHI_BIN_DIR:-$SHELL_ROOT/target/debug}
  [ -x "$bin" ] || { echo "sandbox: no $bin" >&2; exit 1; }
  libs=${KURASHI_SLINT_LIBS:-$(nix develop "$HERE" -c printenv LD_LIBRARY_PATH)}
  shim=$KURASHI_NIRI_SB_OUT/shim
  mkdir -p "$shim/bin" "$shim/qs"
  {
    echo '#!/bin/sh'
    echo "export LD_LIBRARY_PATH='$libs'"
    [ -z "${KURASHI_SLINT_ENV:-}" ] || echo "export $KURASHI_SLINT_ENV"
    [ -z "${KURASHI_SLINT_SHOWCASE:-}" ] || echo "export KURASHI_SHOWCASE='$HERE/showcase'"
    [ -z "${KURASHI_SLINT_DEBUG:-}" ] || echo 'export WAYLAND_DEBUG=client'
    # (the daemon starts Settings as `qs -p …/settings`, and asks a running one with `qs … ipc call settings …`)
    echo "case "\$*" in *' ipc '*) exit 1 ;; */settings*) exec '$bin' settings >"\$XDG_RUNTIME_DIR/settings.log" 2>&1 ;; esac"
    echo "exec '$bin' ${KURASHI_SLINT_ARGS:-}"
  } > "$shim/qs/qs"
  {
    echo '#!/bin/sh'
    [ -z "${KURASHI_SLINT_LANG:-}" ] || echo "export LC_ALL='$KURASHI_SLINT_LANG'"
    if [ -n "${KURASHI_SLINT_SHOWCASE:-}" ]; then
      echo "cp -r '$HERE/showcase/config/looks' '$HERE/showcase/config/palettes' \"\$XDG_CONFIG_HOME/kurashi/\""
      echo "mkdir -p \"\$XDG_DATA_HOME/kurashi\"; cp -r '$HERE/showcase/mods' \"\$XDG_DATA_HOME/kurashi/\""
    fi
    if [ -n "${KURASHI_SLINT_RELAY:-}" ]; then
      echo 'here=$KURASHI_SOCKET dir=$XDG_RUNTIME_DIR/relay'
      echo 'mkdir -p "$dir"'
      echo "python3 -I '$HERE/tools/relay.py' "\$here" "\$here.daemon" "\$dir" &"
      echo 'export KURASHI_SOCKET=$here.daemon'
    fi
    if [ -n "${KURASHI_SLINT_MOCK:-}" ]; then
      echo "exec '$daemon/kurashi-mock' --socket \"\$KURASHI_SOCKET\" ${KURASHI_MOCK_ARGS:-}"
    else
      echo "exec '$daemon/kurashid' \"\$@\""
    fi
  } > "$shim/bin/kurashid"
  ln -sf "$daemon/kurashi" "$shim/bin/kurashi"
  chmod +x "$shim/qs/qs" "$shim/bin/kurashid"
  export PATH="$shim/qs:$PATH"
fi
# Two more than the shell's: `keys <key>…` (tools/bench/wl_keys.py) and `press <x> <y> <left|middle|right>`.
case "${1:-}" in
keys | press)
  what=$1
  shift
  export XDG_RUNTIME_DIR=/tmp/kurashi-sb-$KURASHI_NIRI_SB_NAME WAYLAND_DISPLAY=wayland-1
  if [ "$what" = keys ]; then
    exec python3 -I "$SHELL_ROOT/tools/bench/wl_keys.py" "$@"
  fi
  exec python3 -I "$SHELL_ROOT/tools/bench/wl_pointer.py" click "$@"
  ;;
esac
export KURASHI_BIN_DIR=$KURASHI_NIRI_SB_OUT/shim/bin
exec "$SHELL_ROOT/tools/bench/niri-sandbox.sh" "$@"
