#!/usr/bin/env bash
# Both hosts through tools/bench, one after the other and again (so a load that drifts meets both), on the real kurashid:
#   nix develop -c frontends/qs-rs/tools/bench.sh <out dir> [rounds, default 3]        startup, idle, popup, outputs
#   SOAK=<minutes> nix develop -c frontends/qs-rs/tools/bench.sh <out dir>             memory over ordinary use, each host once
# Release binaries from $KURASHI_BIN_DIR, qs-rs from $KURASHI_HOST_BIN (else built). BENCH_LOAD (default 3):
# each run waits up to 10 minutes for a 1-minute load below it; the load it got is in its JSON (quiet).
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
OUT=$(mkdir -p "${1:?usage: bench.sh <out dir> [rounds]}" && cd "$1" && pwd)
RESULTS=$ROOT/tools/bench/results
QSRS=${KURASHI_HOST_BIN:-$(cd "$ROOT/frontends/qs-rs" && nix build .#host --no-link --print-out-paths)/bin}
unset KURASHI_HOST_BIN   # (it would put qs-rs under the Quickshell runs too)
qsrs() { KURASHI_HOST_BIN=$QSRS one "$@" "$ROOT/frontends/qs-rs/launch.sh" shell; }
one() { # one <name> <what> <command …>: the tool writes into its own results folder; the file moves here
  local name=$1 what=$2; shift 2
  case $what in
    soak) python3 "$ROOT/tools/bench/soak.py" --name "$name" --minutes "$SOAK" -- "$@" > "$OUT/$name.log" 2>&1; mv "$RESULTS/soak-$name.json" "$OUT/" ;;
    *) python3 "$ROOT/tools/bench/measure.py" --name "$name" --daemon real --passes ab --sandbox-prefix qsrs- \
         --max-load "${BENCH_LOAD:-3}" -- "$@" > "$OUT/$name.log" 2>&1; mv "$RESULTS/$name.json" "$OUT/" ;;
  esac
  echo "$name done, load $(cut -d' ' -f1 /proc/loadavg)"
}
if [ -n "${SOAK:-}" ]; then
  one quickshell soak "$ROOT/frontend/launch.sh"
  qsrs qs-rs soak
  exit
fi
for i in $(seq "${2:-3}"); do
  one "quickshell-$i" measure "$ROOT/frontend/launch.sh"
  qsrs "qs-rs-$i" measure
done
