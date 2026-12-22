#!/usr/bin/env bash
# seed.sh <dir>: made-up apps for the sandbox (desktop entries, and one small window each) and a wallpaper, as a data home
# for KURASHI_NIRI_SB_SEED. Nothing here is a real program's or a person's.
set -euo pipefail
D=$1
mkdir -p "$D/applications" "$D/demo"
here=$(cd "$(dirname "$0")" && pwd)
app() { # id, name, the name in Japanese, generic name, icon, ground, body lines
  local id=$1 name=$2 ja=$3 generic=$4 icon=$5 ground=$6 lines=$7
  mkdir -p "$D/demo/$id"
  sed -e "s!@ID@!$id!g; s!@NAME@!$name!g; s!@GROUND@!$ground!g; s!@LINES@!$lines!g" "$here/DemoApp.qml.in" > "$D/demo/$id/shell.qml"
  printf '[Desktop Entry]\nType=Application\nName=%s\nName[ja]=%s\nGenericName=%s\nIcon=%s\nExec=sh -c "exec qs -p \\\\$XDG_DATA_HOME/demo/%s"\nStartupWMClass=%s\n' \
    "$name" "$ja" "$generic" "$icon" "$id" "$id" > "$D/applications/$id.desktop"
}
app demo.files "Files" "ファイル" "File manager" system-file-manager "#f4f6f8" "Documents|Pictures|Music|Downloads|Projects"
app demo.web "Web" "ウェブ" "Web browser" internet-web-browser "#ffffff" "Paper lanterns of Gifu|How washi is made|Indigo dyeing at home|The tea road"
app demo.mail "Mail" "メール" "Mail client" internet-mail "#fbfaf7" "Train tickets|Garden club, Saturday|Your parcel is on its way|Notes from the workshop"
app demo.music "Music" "音楽" "Music player" elisa "#20232b" "Evening Rain|Kites over the Bay|Slow Lantern|First Frost"
app demo.photos "Photos" "写真" "Image viewer" gwenview "#17181c" "Autumn hills|Harbour|The old bridge"
app demo.maps "Maps" "地図" "Map viewer" puremaps "#e8efe2" "Station square|River path|Tea house"
app demo.notes "Notes" "メモ" "Note taking" knotes "#fff6d8" "Buy rice paper|Water the maple|Call the framer|Ideas for the shelf"
app demo.calendar "Calendar" "カレンダー" "Calendar" office-calendar "#ffffff" "09:30 Workshop|12:00 Lunch by the river|17:15 Pick up the frame"
app demo.terminal "Terminal" "端末" "Terminal emulator" utilities-terminal "#1c1f24" "~ ls|Documents  Music  Pictures|~ uptime|up 3 days"
app demo.games "Games" "ゲーム" "Game library" kblocks "#141a2b" "Paper Boats|Lantern Run|Stone Garden"
app demo.books "Books" "本" "E-book reader" okular "#f6efe0" "The Pillow Book|Essays in Idleness|Kokoro"
app demo.clock "Clock" "時計" "Alarm clock" kalarm "#101318" "Alarm 06:45|Timer|Stopwatch"
app demo.calculator "Calculator" "電卓" "Calculator" accessories-calculator "#f2f2f4" "1 024 x 3|= 3 072"
app demo.weather "Firefly" "星空" "Night sky" kstars "#0d1024" "Vega|Altair|Deneb"
app demo.fire "Firewall" "ファイアウォール" "Network settings" firewall-config "#f4f4f4" "Home network|Public network"
# A game with a picture of its own, for the pair.
app demo.game "Paper Boats" "紙の舟" "Game" kdiamond "#0f1a33" "-"
cp "$here/DemoGame.qml.in" "$D/demo/demo.game/shell.qml"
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
# A record's cover for the player.
[ -s "$D/cover.png" ] || magick -size 300x300 gradient:'#24324a-#c8704f' -fill '#f1e3c6' -draw 'circle 150,130 150,80' \
  -fill '#1b2536' -draw "path 'M 0,215 C 80,185 170,230 300,195 L 300,300 L 0,300 Z'" "$D/cover.png"