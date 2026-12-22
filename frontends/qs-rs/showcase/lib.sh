# Sourced by test.sh and shots.sh: the showcase on nested niri with three windows open. $1: the out dir.
# KURASHI_HOST_BIN: the host (unset: the PATH's Quickshell). KURASHI_NIRI_NESTED=<the bin/ of `nix build .#niri-nested`>: a nested
# niri that casts windows. SCHEME=light|dark, REDUCED=1 (motion off), TIDE=<s between two pictures of the window that changes>,
# EXTRA=<file>: more lines for the config. PLAIN=1: the same shell and windows without the showcase, to compare with.
set -uo pipefail
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd); ROOT=$(cd "$HERE/../../.." && pwd)
OUT=$(mkdir -p "${1:-/tmp/kurashi-showcase-out}" && cd "${1:-/tmp/kurashi-showcase-out}" && pwd)
export KURASHI_NIRI_SB_NAME=${KURASHI_NIRI_SB_NAME:-mizukagami} KURASHI_NIRI_SB_OUT=$OUT QT_LOGGING_RULES="qt.scenegraph.time.renderloop=true"
SB=$ROOT/tools/bench/niri-sandbox.sh; R=/tmp/kurashi-sb-$KURASHI_NIRI_SB_NAME; BIN=$OUT/bin
[ -n "${PLAIN:-}" ] && unset KURASHI_SHOWCASE || export KURASHI_SHOWCASE=$HERE
n=0 bad=0
ok() { n=$((n + 1)); echo "ok: $*"; }
no() { n=$((n + 1)); bad=$((bad + 1)); echo "FAIL: $*"; }
rm -rf "$BIN" "$OUT/shots" "$OUT/seed"; mkdir -p "$BIN" "$OUT/shots" "$OUT/seed/kurashi"
# (stop misses a process now and then: BENCH.md, "Found on the way")
trap 'cp "$R/qs.log" "$OUT/host.log" 2> /dev/null; for _ in 1 2 3; do "$SB" stop > /dev/null 2>&1; done; rm -rf "$OUT/seed" "$OUT/bin"' EXIT
# One bin/ for the sandbox's PATH: the host under the switch's wrapper (qs.sh), and the niri that casts.
HOST=${KURASHI_HOST_BIN:-$(dirname "$(command -v qs)")}
for b in "$HOST"/qs-*; do [ -x "$b" ] && ln -s "$b" "$BIN/"; done
sed -e "s#@sh@#/bin/sh#g; s#@qs@#$HOST/qs#; s#@overlay@#$HERE/../tools/overlay.sh#" "$HERE/../tools/qs.sh" > "$BIN/qs"; chmod +x "$BIN/qs"
[ -z "${KURASHI_NIRI_NESTED:-}" ] || ln -s "$KURASHI_NIRI_NESTED/niri" "$BIN/niri"
export KURASHI_HOST_BIN=$BIN
cp -r "$HERE/mods" "$OUT/seed/kurashi/"; export KURASHI_NIRI_SB_SEED=$OUT/seed
sed "/^palette/a scheme = \"${SCHEME:-dark}\"" "$HERE/config/config.toml" > "$OUT/config.toml"
[ -z "${PLAIN:-}" ] || sed -i -E '/^(look|palette) = /d; s/"mizukagami", //' "$OUT/config.toml"
# (the monitor's own alerts would draw while the machine is busy)
printf '[mods.sysmon]\n' >> "$OUT/config.toml"
for k in cpu mem temp; do printf '%s_activity = 0\n%s_critical = 0\n' $k $k; done >> "$OUT/config.toml"
[ -z "${EXTRA:-}" ] || { ! grep -q "^\[dock\]" "$EXTRA" || sed -i '/^\[dock\]/,/^\[/{/^\[dock\]/d;/^\[/!d}' "$OUT/config.toml"; cat "$EXTRA" >> "$OUT/config.toml"; }
[ -z "${REDUCED:-}" ] || printf '[theme.motion]\nprofile = "none"\n' >> "$OUT/config.toml"
rm -rf "$R"
"$SB" start "$OUT/config.toml" "$HERE/wall.jpg" > /dev/null || { echo "the sandbox did not start"; exit 1; }
log() { sed -E 's/\x1b\[[0-9;]*m//g' "$R/qs.log"; }
# until <seconds> <command …>
until_() { local t=$(($(date +%s) + $1)); shift; while ! "$@" > /dev/null 2>&1; do [ "$(date +%s)" -lt "$t" ] || return 1; sleep 0.25; done; }
loaded() { log | grep -q "Configuration Loaded"; }
until_ 60 loaded || { no "the shell loads"; log | grep ERROR | head; exit 1; }
# The look and the palette go in as a user adds them: the daemon watches its config home (the folders first, so it sees the
# files; a palette makes it read the looks too, so they come before it).
mkdir -p "$R/xdg/config/kurashi/looks" "$R/xdg/config/kurashi/palettes"; sleep 1
for d in looks palettes; do cp "$HERE/config/$d/"*.toml "$R/xdg/config/kurashi/$d/"; done; sleep 1.5
win() { "$SB" niri -j windows | jq "${1:-length}"; }
# page <title> <font size> <ground> <ink> <demo.py's arguments …>
page() { local n; n=$(win); "$SB" spawn foot --title="$1" -f "monospace:size=$2" -o cursor.blink=no -o pad=0x0 -o colors-dark.background="$3" -o colors-dark.foreground="$4" python3 -I "$HERE/demo.py" "${@:5}"; until_ 15 eval '[ "$(win)" -gt '"$n"' ]'; }
page Letter 22 f3ead9 203040 letter
page Tide 7 0e1c2a e8f0f8 tide "${TIDE:-0.4}"
page Garden 7 1f3a2e e8f0d8 garden
panel() { "$SB" act --json sub runtime.ui --count 0 2> /dev/null | jq -r '.. | .panel? // empty' | head -1; }
open() { "$SB" act act mod.panel.open '{"id":"mizukagami","panel":"pond"}' > /dev/null; until_ 10 eval '[ "$(panel)" = mod:mizukagami:pond ]'; }
key() { "$SB" spawn wtype -k "$1"; sleep 0.7; }
# sweep <x0 y0 x1 y1 s>: a pointer that travels
sweep() { ( . "$OUT/sway-env.sh"; case $XDG_RUNTIME_DIR in /tmp/kurashi-sb-*) timeout 20 python3 -I "$ROOT/tools/bench/wl_pointer.py" sweep "$@" ;; esac ) > /dev/null 2>&1; }
# mem <when>: the host's memory (Pss without the driver's mappings, as tools/bench/measure.py counts it) and its GPU memory
host_pids() { local p; for p in /proc/[0-9]*; do grep -qx "XDG_RUNTIME_DIR=$R" <(tr '\0' '\n' < "$p/environ" 2> /dev/null) 2> /dev/null || continue; case $(basename "$(readlink "$p/exe")") in qs*|.qs*|*quickshell*) echo "${p#/proc/}" ;; esac; done 2> /dev/null; }
mem() { python3 - "$ROOT/tools/bench" "$1" $(host_pids) <<'E' | tee -a "$OUT/memory.txt"
import sys
sys.path.insert(0, sys.argv[1])
import measure
pids = [int(p) for p in sys.argv[3:]]
m = measure.mem_kib(pids)
print(f"{sys.argv[2]}: Pss {m['pss'] / 1024:.0f} MiB (and {m['swap'] / 1024:.0f} swapped out), GPU {measure.gpu_mib(pids)} MiB ({len(pids)} process)")
E
}
