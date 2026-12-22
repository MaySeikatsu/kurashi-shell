#!/usr/bin/env bash
# Kurashi's own QML on qs-rs: frontend/launch.sh and its siblings with another host under them (README.md).
#   launch.sh [shell]            the shell (frontend/launch.sh: GL vendor pin, plugin farm, then the host)
#   launch.sh settings [args…]   Settings
#   launch.sh greeter [args…]    the greeter's config
#   launch.sh webdock|terminal   a mod's host alone (kurashid starts these itself, by name on its PATH)
#   launch.sh daemon [args…]     kurashid with the host on its PATH: Settings and the mods' hosts it starts are qs-rs too
#   launch.sh env                the variables, to eval (then `just suites` or niri-sandbox.sh run on it)
# The lock is part of the shell (frontend/surfaces/Lock.qml); the greeter's NixOS option takes the package
# (`services.kurashi.greeter.quickshellPackage`), the shell's Home-Manager one likewise (`programs.kurashi.frontend.package`).
# KURASHI_HOST_BIN names a built host's bin/; unset, `nix build` makes it from the pinned commit.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
what=${1:-shell}
[ $# -eq 0 ] || shift
if [ -z "${KURASHI_HOST_BIN:-}" ]; then
  KURASHI_HOST_BIN=$(cd "$here" && nix build .#host --no-link --print-out-paths)/bin
fi
[ -x "$KURASHI_HOST_BIN/qs" ] || { echo "qs-rs launch: no qs in $KURASHI_HOST_BIN" >&2; exit 1; }
export KURASHI_HOST_BIN PATH="$KURASHI_HOST_BIN:$PATH" KURASHI_QS="$KURASHI_HOST_BIN/qs"
case $what in
  # (KURASHI_IMAGE_FORMATS: qs-rs keeps a plugin farm of its own, one per set of plugin dirs, not one per start)
  shell) KURASHI_IMAGE_FORMATS=${KURASHI_IMAGE_FORMATS:-all} exec "$root/frontend/launch.sh" "$@" ;;
  settings) exec qs -p "$root/settings" "$@" ;;
  greeter) exec qs -p "$root/greeter" "$@" ;;
  webdock) exec qs-webengine -p "$root/mods/webdock/host/shell.qml" "$@" ;;
  terminal) exec qs-terminal -p "$root/mods/terminal/host/shell.qml" "$@" ;;
  daemon) exec "${KURASHI_BIN_DIR:+$KURASHI_BIN_DIR/}kurashid" "$@" ;;
  env) echo "export KURASHI_HOST_BIN=$KURASHI_HOST_BIN KURASHI_QS=$KURASHI_QS" ;;
  *) sed -n '2,10p' "$0" >&2; exit 2 ;;
esac
