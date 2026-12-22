#!/usr/bin/env bash
# Every surface of the showcase on nested niri, one picture each: nix develop -c frontends/qs-rs/showcase/shots.sh [out dir]
# FILM=1: instead a film of the pond (film.mp4, under ten seconds). The variables: lib.sh.
. "$(dirname "$0")/lib.sh"
act() { "$SB" act act "$@" > /dev/null; }
shot() { "$SB" shot "$1" "0,0 1920x1080" 1 > /dev/null; }
off() { act ui.close; sleep 1; }
if [ -n "${FILM:-}" ]; then
  "$SB" move 1000 900 > /dev/null 2>&1; "$SB" niri action focus-workspace 2 > /dev/null; sleep 2
  ( . "$OUT/sway-env.sh"; case $XDG_RUNTIME_DIR in /tmp/kurashi-sb-*) exec timeout -s INT 9 wf-recorder -y -r 60 -c libx264 -p crf=16 -p preset=ultrafast -f "$OUT/film-raw.mp4" ;; esac ) > "$OUT/recorder.log" 2>&1 &
  rec=$!; sleep 0.4; open; sleep 0.9
  sweep 560 620 1750 560 1.7; sweep 1750 560 900 640 1.2
  # A press on a mirror image goes to its window.
  "$SB" click 1500 560 > /dev/null 2>&1
  wait $rec
  ffmpeg -v error -y -i "$OUT/film-raw.mp4" -an -vf "fps=30,scale=1280:-2" -c:v libx264 -crf 23 -preset slow -pix_fmt yuv420p -movflags +faststart "$OUT/film.mp4"; rm -f "$OUT/film-raw.mp4"
  exit
fi
"$SB" move 1311 15 > /dev/null 2>&1; sleep 3; shot windows
"$SB" niri action focus-workspace 2 > /dev/null; sleep 1; shot desk
open; sleep 4; shot pond; off
act launcher.toggle; sleep 3; shot launcher; off
act quick.toggle; sleep 3; shot quick; off
act island.expand; sleep 3; shot clock; off
act notifications.center; sleep 2; shot centre; off
act sidebar.toggle '{"side":"right"}'; sleep 3; shot sidebar; off
"$SB" act act tray.menu.open '{"id":"desktop"}' > /dev/null; sleep 2; shot menu; off
"$SB" spawn sh -c '[ "$DBUS_SESSION_BUS_ADDRESS" = "$(cat "$0/dbus.addr")" ] && exec gdbus call --session --dest org.freedesktop.Notifications --object-path /org/freedesktop/Notifications --method org.freedesktop.Notifications.Notify Example 0 "" "The heron is back" "It stands at the far end of the pond." "[]" "{}" 6000' "$R"; sleep 3; shot toast; sleep 5
act session.menu; sleep 3; shot session; off
act settings.open '{"page":"appearance"}'; sleep 12; shot settings; "$SB" niri action close-window > /dev/null 2>&1; sleep 1
act session.lock; sleep 4; shot lock
log | grep -vE 'INFO|renderloop' | sort | uniq -c | sort -rn | head
