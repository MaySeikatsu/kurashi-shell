#!/usr/bin/env bash
# Every surface once on nested niri (tools/bench/niri-sandbox.sh), on whichever host KURASHI_HOST_BIN names (unset: the
# PATH's Quickshell), so two hosts' pictures stand side by side. Blur has a pattern to work on; motion is off, so each
# picture is a surface at rest.
#   nix develop -c frontends/qs-rs/tools/shots.sh <out dir>
# The host's warnings end up in <out dir>/warnings.txt. Exits 1 when the shell did not load or a picture is missing.
set -uo pipefail
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
DEST=$(mkdir -p "${1:?usage: shots.sh <out dir>}" && cd "$1" && pwd)
export KURASHI_NIRI_SB_NAME=${KURASHI_NIRI_SB_NAME:-qs-rs-shots}
export KURASHI_NIRI_SB_OUT=${KURASHI_NIRI_SB_OUT:-/tmp/kurashi-niri-sb-out-$KURASHI_NIRI_SB_NAME}
SB=$ROOT/tools/bench/niri-sandbox.sh
mkdir -p "$KURASHI_NIRI_SB_OUT/shots"
rm -f "$KURASHI_NIRI_SB_OUT"/shots/*.png
trap '"$SB" stop > /dev/null 2>&1' EXIT
# PACE=<factor>: longer waits before each picture, for a busy machine
sleep() { command sleep "$(awk "BEGIN { print $1 * ${PACE:-1} }")"; }
die() { echo "shots: $*" >&2; exit 1; }
magick -size 1920x1080 gradient:'#8aa6b8-#d6c6a6' -fill none -stroke '#3f5f78' -strokewidth 3 \
  -draw 'path "M 0,300 L 1920,700 M 0,600 L 1920,200 M 0,900 L 1920,1000 M 400,0 L 700,1080 M 1300,0 L 1100,1080"' \
  "$KURASHI_NIRI_SB_OUT/wall.png" || die "magick"
cat > "$KURASHI_NIRI_SB_OUT/page.html" <<'HTML'
<!doctype html><title>Local page</title><body style="font:20px sans-serif;margin:2em;background:#f4efe6">
<h1>Local page</h1><p>Drawn by QtWebEngine in the web dock's host.</p></body>
HTML
printf '#!/bin/sh\ncd /; exec env PS1="$ " /bin/sh --norc\n' > "$KURASHI_NIRI_SB_OUT/plain-sh"
chmod +x "$KURASHI_NIRI_SB_OUT/plain-sh"
MODS='["ai","anki","automations","calendar","handwriting","health","lyrics","pointer","screentime","sessions","sysmon","tasks","terminal","timer","voice","wallpaper","weather","webdock"]'
cat > "$KURASHI_NIRI_SB_OUT/config.toml" <<TOML
idle.enabled = false
theme.motion.profile = "none"
desktop.enabled = true
dock.enabled = true
frame.enabled = true
mods.loaded = $MODS
mods.enabled = $MODS
sidebar.left.sections = ["mod:tasks:tasks", "mod:timer:timer"]
mods.terminal.shell = "$KURASHI_NIRI_SB_OUT/plain-sh"
mods.terminal.start_dir = "/"
mods.sysmon.cpu_activity = 0
mods.sysmon.cpu_critical = 0
mods.sysmon.mem_activity = 0
mods.sysmon.mem_critical = 0
mods.sysmon.temp_activity = 0
mods.sysmon.temp_critical = 0
[[mods.webdock.pins]]
id = "local"
title = "Local page"
target = "file://$KURASHI_NIRI_SB_OUT/page.html"
TOML
"$SB" start "$KURASHI_NIRI_SB_OUT/config.toml" "$KURASHI_NIRI_SB_OUT/wall.png" || die "the sandbox did not start"
R=/tmp/kurashi-sb-$KURASHI_NIRI_SB_NAME
for _ in $(seq 120); do grep -q "Configuration Loaded" "$R/qs.log" 2> /dev/null && break; sleep 0.5; done
grep -q "Configuration Loaded" "$R/qs.log" || die "the shell did not load ($(grep -aE 'ERROR|error' "$R/qs.log" | head -3))"
# (the one in this sandbox: another run's host may show the same folder)
for p in $(pgrep -u "$(id -u)" -f -- "-p $ROOT/frontend\$"); do
  tr '\0' '\n' < "/proc/$p/environ" 2> /dev/null | grep -x "XDG_RUNTIME_DIR=$R" > /dev/null && echo "host: $(readlink "/proc/$p/exe")" && break
done
act() { "$SB" act act "$@" > /dev/null || echo "shots: act $1 refused" >&2; }
shot() { "$SB" shot "$@" > /dev/null; }
panel() { act mod.panel.open "{\"id\":\"$1\",\"panel\":\"$1\"}"; sleep "${2:-2}"; shot "mod-$1"; act ui.close; sleep 0.6; }
# (a plain shell in every terminal: no prompt that names the user or the machine)
"$SB" spawn foot --app-id=foot "$KURASHI_NIRI_SB_OUT/plain-sh"; sleep 2
shot windows
"$SB" niri action focus-workspace 2 > /dev/null 2>&1; sleep 1.2; shot desktop
act island.expand; sleep 1.5; shot stage-clock; act ui.close; sleep 0.6
act quick.toggle; sleep 1.5; shot quick-settings; act ui.close; sleep 0.6
act notifications.center; sleep 2.5; shot notification-centre; act ui.close; sleep 0.6
act launcher.toggle; sleep 1.5; shot launcher; act ui.close; sleep 0.6
act session.menu; sleep 1.5; shot session-menu; act ui.close; sleep 0.6
act appearance.open; sleep 2; shot appearance; act ui.close; sleep 0.6
act sidebar.toggle '{"side":"left"}'; sleep 1.5; shot sidebar; act sidebar.close; sleep 0.6
# (only ever on the sandbox's own bus: refused when the address is not the one the sandbox wrote down)
"$SB" spawn sh -c '[ "$DBUS_SESSION_BUS_ADDRESS" = "$(cat "$0/dbus.addr")" ] && exec gdbus call --session --dest org.freedesktop.Notifications \
  --object-path /org/freedesktop/Notifications --method org.freedesktop.Notifications.Notify Example 0 "" "A toast" "Sent inside the sandbox" "[]" "{}" 6000' "$R"
sleep 1.5; shot toast; sleep 6
act osd.show '{"label":"Volume","icon":"volume_up","value":0.6}'; sleep 0.4; shot osd; sleep 2
for m in ai anki automations handwriting health screentime sessions sysmon tasks terminal timer voice wallpaper weather; do panel "$m"; done
panel webdock 8   # (its host starts with the first page)
act settings.open '{"page":"keys"}'; sleep 5; shot settings
"$SB" niri action close-window > /dev/null 2>&1; sleep 1
act session.lock; sleep 2; shot lock
cp "$KURASHI_NIRI_SB_OUT"/shots/*.png "$DEST/"
# (the monitor's list names the programs of the machine the shots are made on: pixels instead)
if [ -f "$DEST/mod-sysmon.png" ]; then
  magick "$DEST/mod-sysmon.png" \( +clone -crop 236x166+526+124 +repage -scale 8% -scale 236x166! \) -geometry +526+124 -composite "$DEST/mod-sysmon.png"
fi
grep -aE 'WARN|ERROR|TypeError|ReferenceError|Unable' "$R/qs.log" | sed -E 's/\x1b\[[0-9;]*m//g' | sort | uniq -c | sort -rn > "$DEST/warnings.txt"
echo "shots: $(ls "$DEST"/*.png | wc -l) in $DEST; $(wc -l < "$DEST/warnings.txt") kinds of warning"
