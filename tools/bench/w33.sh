#!/bin/sh
# W33 (docs/BENCH.md "2026-10-22"): the textured shell on the real stack. Nine scenarios (testdata/w33/*.toml) × three
# runs, interleaved (run 1 of every scenario, then run 2, then run 3) so drift during the set hits them alike. Each run is
# one measure.py call: pass a (idle CPU, wakeups, PSS), pass b (idle frames, popup, motion frames), pass m (motion CPU and
# wakeups); sandboxes w33-* ($W33_PREFIX before that); the load gate (--max-load: 1.5, or $W33_MAX_LOAD) runs before
# every run and its result, with the limit, is in the run's JSON.
# Results: results/w33-<scenario>-r<run>.json, then w33-summary.py writes the medians (results/w33-<scenario>.json) and
# the table. Run inside `nix develop` (as the other bench recipes do): sh tools/bench/w33.sh [scenario ...]
# W108: `W33_SET=<set>` runs another scenario set, testdata/<set>/*.toml (all of them unless scenarios are named; a
# scenario's motion script is testdata/<set>/<scenario>.script when there is one) → results/<set>-<scenario>-r<run>.json;
# `W33_RUNS` (default 3) sets how many interleaved runs.
set -u
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
cd "$ROOT" || exit 1
SET=${W33_SET:-w33}
DIR=tools/bench/testdata/$SET
if [ "$SET" = w33 ]; then
  ALL="none kami paint-shadows spotlight pen-text controls carried fixed everything"
else
  ALL=$(for f in "$DIR"/*.toml; do basename "$f" .toml; done | tr '\n' ' ')
fi
SCEN=${*:-$ALL}
status=0

# The motion script of a scenario, if it has one (the scripts live next to the configs).
script_of() {
  if [ "$SET" != w33 ]; then
    if [ -f "$DIR/$1.script" ]; then echo "$1"; fi
    return
  fi
  case $1 in
    spotlight) echo spotlight ;;
    pen-text) echo pen-text ;;
    carried | fixed) echo sidebar-cycle ;;
    *) echo "" ;;
  esac
}

for run in $(seq 1 "${W33_RUNS:-3}"); do
  for s in $SCEN; do
    script=$(script_of "$s")
    # Pass m needs a motion script; a rest-only scenario runs passes a and b.
    extra="" passes=ab
    [ -n "$script" ] && extra="--script $DIR/$script.script" passes=abm
    # shellcheck disable=SC2086  # $extra is one optional flag pair, split on purpose
    python3 tools/bench/measure.py --name "$SET-$s-r$run" --daemon real --config "$DIR/$s.toml" \
      $extra --passes "$passes" --idle 10 --cycles 0 --max-load "${W33_MAX_LOAD:-1.5}" --load-wait 600 --sandbox-prefix "${W33_PREFIX:-}" \
      -- frontend/launch.sh > /dev/null || { echo "$SET: run $s r$run failed" >&2; status=1; }
  done
done

# shellcheck disable=SC2086  # the scenario names, split on purpose
W33_SET=$SET python3 tools/bench/w33-summary.py $SCEN || status=1
exit "$status"
