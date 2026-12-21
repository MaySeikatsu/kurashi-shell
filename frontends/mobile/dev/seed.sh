#!/usr/bin/env bash
# seed.sh <dir>: made-up apps for the sandbox (desktop entries, and one small window each) and a wallpaper, as a data home
# for KURASHI_NIRI_SB_SEED. Nothing here is a real program's or a person's.
set -euo pipefail
D=$1
mkdir -p "$D/applications" "$D/demo"
here=$(cd "$(dirname "$0")" && pwd)
app() { # id, name, generic name, icon, ground, body lines
  local id=$1 name=$2 generic=$3 icon=$4 ground=$5 lines=$6
  mkdir -p "$D/demo/$id"
  sed -e "s!@ID@!$id!g; s!@NAME@!$name!g; s!@GROUND@!$ground!g; s!@LINES@!$lines!g" "$here/DemoApp.qml.in" > "$D/demo/$id/shell.qml"
  printf '[Desktop Entry]\nType=Application\nName=%s\nGenericName=%s\nIcon=%s\nExec=sh -c "exec qs -p \\\\$XDG_DATA_HOME/demo/%s"\nStartupWMClass=%s\n' \
    "$name" "$generic" "$icon" "$id" "$id" > "$D/applications/$id.desktop"
}
app demo.files "Files" "File manager" system-file-manager "#f4f6f8" "Documents|Pictures|Music|Downloads|Projects"
app demo.web "Web" "Web browser" internet-web-browser "#ffffff" "Paper lanterns of Gifu|How washi is made|Indigo dyeing at home|The tea road"
app demo.mail "Mail" "Mail client" internet-mail "#fbfaf7" "Train tickets|Garden club, Saturday|Your parcel is on its way|Notes from the workshop"
app demo.music "Music" "Music player" elisa "#20232b" "Evening Rain|Kites over the Bay|Slow Lantern|First Frost"
app demo.photos "Photos" "Image viewer" gwenview "#17181c" "Autumn hills|Harbour|The old bridge"
app demo.maps "Maps" "Map viewer" puremaps "#e8efe2" "Station square|River path|Tea house"
app demo.notes "Notes" "Note taking" knotes "#fff6d8" "Buy rice paper|Water the maple|Call the framer|Ideas for the shelf"
app demo.calendar "Calendar" "Calendar" office-calendar "#ffffff" "09:30 Workshop|12:00 Lunch by the river|17:15 Pick up the frame"
app demo.terminal "Terminal" "Terminal emulator" utilities-terminal "#1c1f24" "~ ls|Documents  Music  Pictures|~ uptime|up 3 days"
app demo.games "Games" "Game library" kblocks "#141a2b" "Paper Boats|Lantern Run|Stone Garden"
app demo.books "Books" "E-book reader" okular "#f6efe0" "The Pillow Book|Essays in Idleness|Kokoro"
app demo.clock "Clock" "Alarm clock" kalarm "#101318" "Alarm 06:45|Timer|Stopwatch"
app demo.calculator "Calculator" "Calculator" accessories-calculator "#f2f2f4" "1 024 x 3|= 3 072"
app demo.weather "Firefly" "Night sky" kstars "#0d1024" "Vega|Altair|Deneb"
app demo.fire "Firewall" "Network settings" firewall-config "#f4f4f4" "Home network|Public network"
# The data directories the sandbox's programs see (XDG_DATA_DIRS=<dir>/share): icon themes, and none of this machine's apps.
mkdir -p "$D/share/icons"
for t in breeze breeze-dark Adwaita; do
  [ ! -d "/run/current-system/sw/share/icons/$t" ] || ln -sfn "/run/current-system/sw/share/icons/$t" "$D/share/icons/$t"
done
[ ! -d /run/current-system/sw/share/fonts ] || ln -sfn /run/current-system/sw/share/fonts "$D/share/fonts"
# A wallpaper with something to see: hills in mist, in washi's indigo and paper.
[ -s "$D/wall.png" ] || magick -size 1600x1600 gradient:'#e9dfcb-#9fb4bf' \
  -fill '#d9785a' -draw 'circle 1130,430 1130,320' \
  -fill '#8aa3ae' -draw "path 'M 0,980 C 300,780 520,900 800,820 S 1350,700 1600,860 L 1600,1600 L 0,1600 Z'" \
  -fill '#5f7f90' -draw "path 'M 0,1160 C 260,1040 480,1180 760,1080 S 1300,980 1600,1120 L 1600,1600 L 0,1600 Z'" \
  -fill '#3d5a6e' -draw "path 'M 0,1330 C 340,1220 620,1370 900,1270 S 1400,1230 1600,1330 L 1600,1600 L 0,1600 Z'" "$D/wall.png"
