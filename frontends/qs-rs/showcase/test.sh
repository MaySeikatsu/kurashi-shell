#!/usr/bin/env bash
# The showcase on nested niri: the switch, the pond's keys and presses, its live pictures, what it costs in motion and at rest.
#   nix develop -c frontends/qs-rs/showcase/test.sh [out dir]      (the variables: lib.sh)
# With KURASHI_NIRI_NESTED the windows are live on qs-rs; without it, and on Quickshell, the pond must fall back to the still
# pictures and say so. Exits 1 when a check fails. Pictures and frames.txt land in the out dir.
. "$(dirname "$0")/lib.sh"
# The pointer comes to the module: the stills are taken. (its place: the drop, right of the island)
sleep 2; "$SB" move 1311 15 > /dev/null 2>&1; sleep 4; "$SB" move 1311 300 > /dev/null 2>&1
echo "stills: $("$SB" act --json sub svc.previews --count 0 2> /dev/null | head -c 300)"
"$SB" niri action focus-workspace 2 > /dev/null; sleep 1
frames() { log | grep -c 'frame rendered in'; }
took() { log | grep 'frame rendered in' | tail -n +"$(($1 + 1))" | sed -nE 's/.*frame rendered in ([0-9]+)ms.*/\1/p' | sort -n; }

if open; then ok "the pond opens by the shell's own action"; else no "the pond opens by the shell's own action ($(panel))"; fi
sleep 4; "$SB" shot pond > /dev/null; "$SB" shot pond-full "0,0 1920x1080" 1 > /dev/null
# Live or honest: read where the pond says what it shows.
lives() { log | grep -c 'mizukagami: live'; }
live=$(lives)
if [ -n "${KURASHI_NIRI_NESTED:-}" ] && "$HOST/qs" --version 2> /dev/null | grep -qi 'qs-rs'; then
  until_ 20 eval '[ "$(lives)" -ge 3 ]'; live=$(lives)
  [ "$live" -ge 3 ] && ok "three windows are live" || no "three windows are live (got $live)"
else
  [ "$live" = 0 ] && ok "no live picture here, and the pond says 'as last seen'" || no "live without a way to it?"
fi
# ---- in motion: the pointer goes over the water ----
f0=$(frames)
timeout 40 "$SB" move 700 600 > /dev/null 2>&1
( for _ in 1 2 3; do sweep 560 560 1800 640 1.4; sweep 1800 640 560 520 1.4; done ) &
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
