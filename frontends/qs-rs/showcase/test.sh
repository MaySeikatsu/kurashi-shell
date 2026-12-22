#!/usr/bin/env bash
# The showcase on nested niri: the switch, the pond's keys and presses, its live pictures, what it costs in motion and at rest.
#   nix develop -c frontends/qs-rs/showcase/test.sh [out dir]      KURASHI_HOST_BIN: the host (unset: the PATH's Quickshell)
# KURASHI_NIRI_NESTED=<dir with the niri of `nix build .#niri-nested`>: with it the windows are live on qs-rs; without it, and on
# Quickshell, the pond must fall back to the still pictures and say so. SCHEME=light|dark, REDUCED=1 (motion off).
# Exits 1 when a check fails. Pictures and frames.txt land in the out dir.
set -uo pipefail
HERE=$(cd "$(dirname "$0")" && pwd); ROOT=$(cd "$HERE/../../.." && pwd)
OUT=$(mkdir -p "${1:-/tmp/kurashi-showcase-out}" && cd "${1:-/tmp/kurashi-showcase-out}" && pwd)
export KURASHI_NIRI_SB_NAME=${KURASHI_NIRI_SB_NAME:-mizukagami} KURASHI_NIRI_SB_OUT=$OUT KURASHI_SHOWCASE=$HERE QT_LOGGING_RULES="qt.scenegraph.time.renderloop=true"
SB=$ROOT/tools/bench/niri-sandbox.sh; R=/tmp/kurashi-sb-$KURASHI_NIRI_SB_NAME; BIN=$OUT/bin
n=0 bad=0
ok() { n=$((n + 1)); echo "ok: $*"; }
no() { n=$((n + 1)); bad=$((bad + 1)); echo "FAIL: $*"; }
rm -rf "$BIN" "$OUT/shots" "$OUT/seed"; mkdir -p "$BIN" "$OUT/shots" "$OUT/seed/kurashi"
trap 'cp "$R/qs.log" "$OUT/host.log" 2> /dev/null; "$SB" stop > /dev/null 2>&1; rm -rf "$OUT/seed" "$OUT/bin"' EXIT
# One bin/ for the sandbox's PATH: the host under the switch's wrapper (qs.sh), and the niri that casts.
HOST=${KURASHI_HOST_BIN:-$(dirname "$(command -v qs)")}
for b in "$HOST"/qs-*; do [ -x "$b" ] && ln -s "$b" "$BIN/"; done
sed -e "s#@sh@#/bin/sh#g; s#@qs@#$HOST/qs#; s#@overlay@#$HERE/../tools/overlay.sh#" "$HERE/../tools/qs.sh" > "$BIN/qs"; chmod +x "$BIN/qs"
[ -z "${KURASHI_NIRI_NESTED:-}" ] || ln -s "$KURASHI_NIRI_NESTED/niri" "$BIN/niri"
export KURASHI_HOST_BIN=$BIN
cp -r "$HERE/mods" "$OUT/seed/kurashi/"; export KURASHI_NIRI_SB_SEED=$OUT/seed
sed "/^palette/a scheme = \"${SCHEME:-dark}\"" "$HERE/config/config.toml" > "$OUT/config.toml"
# (the monitor's own alerts would draw while the machine is busy)
printf '[mods.sysmon]\n' >> "$OUT/config.toml"
for k in cpu mem temp; do printf '%s_activity = 0\n%s_critical = 0\n' $k $k; done >> "$OUT/config.toml"
[ -z "${REDUCED:-}" ] || printf '[theme.motion]\nprofile = "none"\n' >> "$OUT/config.toml"
# (the palettes are read when the daemon starts: they go in as soon as the sandbox has made its config home)
rm -rf "$R"
( for _ in $(seq 1200); do [ -d "$R/xdg/config/kurashi" ] && { cp -r "$HERE/config/looks" "$HERE/config/palettes" "$R/xdg/config/kurashi/"; break; }; sleep 0.05; done ) &
"$SB" start "$OUT/config.toml" "$HERE/wall.jpg" > /dev/null || { echo "the sandbox did not start"; exit 1; }
log() { sed -E 's/\x1b\[[0-9;]*m//g' "$R/qs.log"; }
# until <seconds> <command …>
until_() { local t=$(($(date +%s) + $1)); shift; while ! "$@" > /dev/null 2>&1; do [ "$(date +%s)" -lt "$t" ] || return 1; sleep 0.25; done; }
loaded() { log | grep -q "Configuration Loaded"; }
until_ 60 loaded || { no "the shell loads"; log | grep ERROR | head; exit 1; }
win() { "$SB" niri -j windows | jq "${1:-length}"; }
# page <title> <font size> <ground> <ink> <demo.py's arguments …>
page() { local n; n=$(win); "$SB" spawn foot --title="$1" -f "monospace:size=$2" -o cursor.blink=no -o pad=0x0 -o colors-dark.background="$3" -o colors-dark.foreground="$4" python3 -I "$HERE/demo.py" "${@:5}"; until_ 15 eval '[ "$(win)" -gt '"$n"' ]'; }
page Letter 22 f3ead9 203040 letter
page Tide 7 0e1c2a e8f0f8 tide "${TIDE:-0.4}"
page Garden 7 1f3a2e e8f0d8 garden
# The pointer comes to the module: the stills are taken. (its place: the drop, right of the island)
sleep 2; "$SB" move 1311 15 > /dev/null 2>&1; sleep 4; "$SB" move 1311 300 > /dev/null 2>&1
echo "stills: $("$SB" act --json sub svc.previews --count 0 2> /dev/null | head -c 300)"
"$SB" niri action focus-workspace 2 > /dev/null; sleep 1
panel() { "$SB" act --json sub runtime.ui --count 0 2> /dev/null | jq -r '.. | .panel? // empty' | head -1; }
open() { "$SB" act act mod.panel.open '{"id":"mizukagami","panel":"pond"}' > /dev/null; until_ 10 eval '[ "$(panel)" = mod:mizukagami:pond ]'; }
key() { "$SB" spawn wtype -k "$1"; sleep 0.7; }
frames() { log | grep -c 'frame rendered in'; }
took() { log | grep 'frame rendered in' | tail -n +"$(($1 + 1))" | sed -nE 's/.*frame rendered in ([0-9]+)ms.*/\1/p' | sort -n; }

if open; then ok "the pond opens by the shell's own action"; else no "the pond opens by the shell's own action ($(panel))"; fi
sleep 4; "$SB" shot pond > /dev/null; "$SB" shot pond-full "0,0 1920x1080" 1 > /dev/null
# Live or honest: read where the pond says what it shows.
live=$(log | grep -c 'mizukagami: live')
if [ -n "${KURASHI_NIRI_NESTED:-}" ] && "$HOST/qs" --version 2> /dev/null | grep -qi 'qs-rs'; then
  [ "$live" -ge 3 ] && ok "three windows are live" || no "three windows are live (got $live)"
else
  [ "$live" = 0 ] && ok "no live picture here, and the pond says 'as last seen'" || no "live without a way to it?"
fi
# ---- in motion: the pointer goes over the water ----
f0=$(frames)
timeout 40 "$SB" move 700 600 > /dev/null 2>&1
( . "$OUT/sway-env.sh"
  for x in 1 2 3; do timeout 20 python3 -I "$ROOT/tools/bench/wl_pointer.py" sweep 560 560 1800 640 1.4; timeout 20 python3 -I "$ROOT/tools/bench/wl_pointer.py" sweep 1800 640 560 520 1.4; done ) > /dev/null 2>&1 &
sleep 5; "$SB" shot ripples "0,0 1920x1080" 1 > /dev/null; wait $!
m=$(took "$f0"); c=$(grep -c . <<< "$m")
# The pond's own window is the one that drew most of it.
own=$(log | grep 'frame rendered in' | tail -n +"$((f0 + 1))" | grep -oE 'window 0x[0-9a-f]+' | sort | uniq -c | sort -rn | awk 'NR == 1 {print $3}')
rested() { log | grep 'frame rendered in' | grep -c "window $own"; }
p() { sed -n "$((c * $1 / 100 > 0 ? c * $1 / 100 : 1))p" <<< "$m"; }
echo "motion: $c frames, ms p50 $(p 50) p95 $(p 95) p99 $(p 99) max $(tail -1 <<< "$m"), load $(cut -d' ' -f1 /proc/loadavg)" | tee "$OUT/frames.txt"
# (a threaded loop's own time holds the wait for the screen, so the hosts compare by the time from frame to frame; gaps over 100 ms are pauses of the pointer)
log | grep "window $own" | sed -nE 's/.*(perWindowFrameDelta=|elapsed since last call: )([0-9]+).*/\2/p' | tail -n "$c" | awk '$1 < 100' | sort -n > "$OUT/gaps"
g=$(wc -l < "$OUT/gaps"); echo "from frame to frame: ms p50 $(sed -n "$((g / 2 + 1))p" "$OUT/gaps") p95 $(sed -n "$((g * 95 / 100 + 1))p" "$OUT/gaps") p99 $(sed -n "$((g * 99 / 100 + 1))p" "$OUT/gaps") ($g)" | tee -a "$OUT/frames.txt"
[ "$c" -gt 0 ] && [ -n "$own" ] && ok "frames are counted" || no "no frame was logged: the numbers above say nothing"
if [ -n "${REDUCED:-}" ]; then [ "$c" -lt 90 ] && ok "motion off: the water lies still ($c frames)" || no "motion off: $c frames"; fi
# ---- at rest: only the window that changes draws ----
"$SB" niri action focus-workspace 1 > /dev/null 2>&1
id=$(win '.[] | select(.title == "Tide") | .id'); "$SB" niri action close-window --id "$id" > /dev/null; sleep 7
f0=$(rested); l0=$(log | wc -l); sleep 8; log | tail -n +"$((l0 + 1))" > "$OUT/rest.log"; d=$(($(rested) - f0))
echo "rest: $d frames of the pond's window in 8 s, the windows still" | tee -a "$OUT/frames.txt"
[ "$d" -le 2 ] && ok "at rest nothing is drawn" || no "at rest $d frames in 8 s"
# ---- keys and presses ----
[ "$(panel)" = mod:mizukagami:pond ] || open
key Right; key Home; key Return
[ "$(win '.[] | select(.is_focused) | .title')" = '"Letter"' ] && [ "$(panel)" != mod:mizukagami:pond ] && ok "Home, Return goes to the first window and closes the pond" || no "Return: focused $(win '.[] | select(.is_focused) | .title'), panel $(panel)"
open; sleep 1.5; key Escape
[ "$(panel)" != mod:mizukagami:pond ] && ok "Escape closes it" || no "Escape leaves $(panel)"
errs=$(log | grep -E 'TypeError|ReferenceError|ERROR|Binding loop|Unable to assign|is not a type' | sort | uniq -c)
[ -z "$errs" ] && ok "no QML error" || no "QML errors: $errs"
echo "checks: $((n - bad)) of $n"
[ "$bad" = 0 ]
