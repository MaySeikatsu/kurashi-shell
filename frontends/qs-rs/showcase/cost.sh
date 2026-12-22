#!/usr/bin/env bash
# What the showcase costs: nix develop -c frontends/qs-rs/showcase/cost.sh [out dir]; PLAIN=1 for the shell without it (lib.sh).
rm -f "${1:-/tmp/kurashi-showcase-out}/memory.txt"
. "$(dirname "$0")/lib.sh"
"$SB" niri action focus-workspace 2 > /dev/null; sleep 20; mem "after the start"
if [ -z "${PLAIN:-}" ]; then
  open; sleep 5; mem "the pond open, three windows"
  sweep 560 560 1800 640 2; mem "the water in motion"
  "$SB" act act ui.close > /dev/null; sleep 20; mem "20 s after it closed"
fi
