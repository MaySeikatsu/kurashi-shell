#!/usr/bin/env bash
# The mobile shell's review pictures: nested niri in the invisible sandbox, the real kurashid, made-up apps (seed.sh) and
# made-up hardware (overlay.py with scenes.json). Nothing of this machine's is on them.
#
#   nix develop -c frontends/mobile/dev/shots.sh [group ...]
#
# Groups: phone states wide deck japanese tablet looks (all of them by default). Pictures go to frontends/mobile/shots/<group>-<name>.png
# at full size; docs/media/mobile keeps the chosen ones (publish.sh). The pair of screens: sway-pair.sh.
set -uo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../../.." && pwd)
OUT=$ROOT/frontends/mobile/shots
export KURASHI_NIRI_SB_NAME=${KURASHI_NIRI_SB_NAME:-mob-shots}
R=/tmp/kurashi-sb-$KURASHI_NIRI_SB_NAME
WORK=${KURASHI_MOBILE_WORK:-${TMPDIR:-/tmp}/kurashi-mobile-shots}
export KURASHI_NIRI_SB_OUT=$WORK/out KURASHI_NIRI_SB_SEED=$WORK/seed KURASHI_NIRI_SB_FRONTEND=frontends/mobile
export KURASHI_NIRI_SB_KDL=$HERE/niri-sandbox.kdl
SB=$ROOT/tools/bench/niri-sandbox.sh
mkdir -p "$OUT" "$WORK/out"
[ "$(df -Pk "$OUT" | awk 'NR == 2 {print $4}')" -ge 12582912 ] || { echo "shots: under 12 GB free, not started" >&2; exit 3; }
bash "$HERE/seed.sh" "$WORK/seed"
export XDG_DATA_DIRS=$WORK/seed/share QS_ICON_THEME=breeze
sed "s!@COVER@!file://$WORK/seed/cover.png!" "$HERE/scenes.json" > "$WORK/scenes.json"
OVERLAY=''
down() { [ -z "$OVERLAY" ] || kill "$OVERLAY" 2>/dev/null || true; OVERLAY=''; "$SB" stop >/dev/null 2>&1 || true; }
trap down EXIT
CFG=$HERE/config.toml
look() { sed -e "s/^style = .*/style = \"$1\"/" -e "s/^scheme = .*/scheme = \"$2\"/" "$CFG" > "$WORK/config.toml"
  [ "${3:-}" != large ] || printf '\n[a11y]\nlarge_text = true\n' >> "$WORK/config.toml"; }
# look <look> <light|dark> [large]: the sandbox's config; `up` starts with it.
# up <size> <scale> <scenes>: a screen of that size with the shell on it (LANGUAGE and SCREENS from the caller).
up() {
  down
  SIZE=$1 G=$1
  printf '%s\n' "$3" > "$WORK/scene"
  rm -rf "$R"
  sleep 0.5
  python3 -I "$HERE/overlay.py" "$R/kurashi.sock" "$WORK/scenes.json" "$WORK/scene" >> "$WORK/overlay.log" 2>&1 &
  OVERLAY=$!
  KURASHI_NIRI_SB_SIZE=$1 KURASHI_NIRI_SB_SCALE=$2 "$SB" start "$WORK/config.toml" "$WORK/seed/wall.png" 2>&1 | grep -v netcheck
  sleep "${WARM:-3}"
  "$SB" act ping >/dev/null 2>&1 || { echo "shots: the sandbox did not start (logs in $R)" >&2; exit 1; }
}
# Runs in the sandbox's environment or not at all: an empty env file would mean the user's own display.
inside() (. "$WORK/out/niri-env.sh"; [ "$XDG_RUNTIME_DIR" = "$R" ] && [ -S "$R/$WAYLAND_DISPLAY" ] || { echo "shots: not in the sandbox, refused" >&2; exit 3; }; cd "$ROOT" && exec "$@")
scene() { printf '%s\n' "$*" > "$WORK/scene"; sleep 1.2; }
act() { "$SB" act act "$@" >/dev/null 2>&1 || echo "  refused: $*"; sleep "${WAIT:-1.8}"; }
shell() { inside timeout 10 qs -p frontends/mobile ipc call mobile "$@" >/dev/null || echo "  no answer: $*"; sleep "${WAIT:-1.8}"; }
click() { "$SB" click "$@" >/dev/null 2>&1; sleep "${WAIT:-1.8}"; }
away() { "$SB" move "$((${SIZE%x*} - 1))" "$((${SIZE#*x} - 1))" >/dev/null 2>&1; }
snap() { away; sleep 0.4; "$SB" shot "$1" "0,0 $G" 1 >/dev/null; mv "$WORK/out/shots/$1.png" "$OUT/$1.png"; echo "  $1"; }
app() { act launcher.launch "{\"id\": \"$1\"}"; "$SB" niri action focus-workspace-down >/dev/null 2>&1; sleep 1.5; }
checked() { "$SB" log 20 | grep -v 'host portal' && echo "  (warnings above: $1)"; true; }

phone() {
  look washi light; up 1080x2340 3 "base media notices"; P=phone
  snap $P-home
  act quick.toggle; snap $P-shade
  act ui.close; scene base notices toast; snap $P-headsup; scene base media notices
  act launcher.toggle; snap $P-drawer
  WAIT=0.6; click 540 190; click 434 1866; click 804 1706; WAIT=1.8; snap $P-drawer-search   # its own keys: "fi"
  act ui.close
  app demo.web; app demo.music; app demo.notes; shell tasks; snap $P-tasks; shell home
  scene base media notices lock; snap $P-lock
  scene base media notices
  look washi dark; "$SB" config "$WORK/config.toml"; sleep 2; snap $P-home-dark; act quick.toggle; snap $P-shade-dark; act ui.close
  checked phone
}
wide() {
  look washi light; up 1920x1080 2.25 "base media notices"; P=wide
  snap $P-home; act quick.toggle; snap $P-shade; act ui.close; act launcher.toggle; click 700 130; snap $P-drawer; act ui.close
  app demo.web; app demo.music; app demo.notes; shell tasks; snap $P-tasks; shell home
  scene base media notices lock; snap $P-lock
  checked wide
}
deck() {
  look washi light
  KURASHI_MOBILE_SCREENS='companion=winit' KURASHI_MOBILE_DIM_S=0 up 1240x1080 2.5 "base media notices"; P=deck
  snap $P-apps
  for p in controls notices tasks; do shell page $p; snap $P-$p; done
  scene base media notices lock; snap $P-lock
  checked deck
}
# What is missing, refused or in between (docs/ux/mobile.md "States").
states() {
  look washi light; P=state
  sed -i -e '/^pinned/s/=.*/= []/' -e '/^systemd_scope/a web_search = ""\n\n[osd]\ntimeout_ms = 6000' "$WORK/config.toml"
  up 1080x2340 3 "base"
  app demo.web; app demo.notes; shell home; snap $P-home-most-used
  act quick.toggle; snap $P-no-notices; click 990 240; snap $P-page-bluetooth; act ui.close
  act quick.toggle; click 480 240; snap $P-page-wifi; act ui.close
  (sleep 1.6; snap $P-shade-half) & "$SB" draw 540,20 540,200 540,500 540,800 540,1000 $(printf '540,1100 %.0s' $(seq 80)) 540,900 540,600 540,100 >/dev/null 2>&1; wait $!; sleep 1
  scene base forced; act quick.toggle; snap $P-forced; scene base missing; snap $P-missing; act ui.close
  scene base low net-off; snap $P-low-battery; scene base transient; snap $P-passing; scene base
  act osd.show '{"kind":"volume","label":"Speakers","icon":"volume_up","value":0.62}'; WAIT=0.3 act osd.show '{"kind":"volume","label":"Speakers","icon":"volume_up","value":0.7}'; snap $P-level
  act session.menu; snap $P-session; WAIT=0.6 click 540 1950; snap $P-session-armed; act ui.close
  act launcher.toggle; WAIT=0.6; click 540 190; for k in 260,1982 260,1982 260,1982; do click ${k/,/ }; done; WAIT=1.8; snap $P-drawer-none; act ui.close
  act island.expand; snap $P-card; act ui.close
  "$SB" draw $(printf '200,1240 %.0s' $(seq 30)) >/dev/null 2>&1; sleep 1.5; snap $P-hold-menu; click 540 120
  shell home; shell tasks; click 340 2170; sleep 2; shell tasks; snap $P-tasks-empty; shell home
  scene base lock-wrong; snap $P-lock-wrong; scene base lock-wait; snap $P-lock-wait; scene base lock; click 220 2010; snap $P-lock-letters
  scene base; polkit; snap $P-polkit; kill $HARNESS 2>/dev/null; sleep 1
  kill "$OVERLAY"; OVERLAY=''; sleep 3; snap $P-offline; click 340 20; click 540 40; snap $P-offline-shade
  checked states
  look washi light large; up 1080x2340 3 "base media notices"; snap $P-large-home; act quick.toggle; snap $P-large-shade; checked large
  look washi light; KURASHI_MOBILE_INSETS=44,0,0,0 up 1080x2340 3 "base media notices"; snap $P-insets; act quick.toggle; snap $P-insets-shade; checked insets
}
# The password sheet over the running shell, on a made-up request: a copy of the folder with its own root file.
polkit() {
  rm -rf "$WORK/polkit"; cp -rL "$ROOT/frontends/mobile" "$WORK/polkit"; rm -rf "$WORK/polkit/shots"
  cp "$HERE/polkit.qml.in" "$WORK/polkit/polkit.qml"
  inside sh -c 'echo $$ > "$1/polkit.pid"; exec qs -p "$1/polkit/polkit.qml"' sh "$WORK" >> "$WORK/polkit.log" 2>&1 &
  sleep 5; HARNESS=$(cat "$WORK/polkit.pid")
}
japanese() {
  look washi light; P=ja
  KURASHI_SB_LC_ALL=ja_JP.UTF-8 up 1080x2340 3 "base media notices-ja"
  snap $P-home; act quick.toggle; snap $P-shade; act ui.close; act launcher.toggle; snap $P-drawer; act ui.close
  act session.menu; snap $P-session; act ui.close; shell tasks; snap $P-tasks; shell home; scene base notices-ja lock; snap $P-lock
  checked japanese
}
tablet() {
  look washi light; up 1920x1200 1.5 "base media notices"; P=tablet
  snap $P-home; act quick.toggle; snap $P-shade; act ui.close; act launcher.toggle; snap $P-drawer
  checked tablet
}
looks() {
  look kanso light; up 1080x2340 3 "base media notices"; P=look
  for l in kanso:light kanso:dark material:light win95:light glass:dark; do
    look "${l%:*}" "${l#*:}"; "$SB" config "$WORK/config.toml"; sleep 2.5
    snap $P-${l/:/-}-home; act quick.toggle; snap $P-${l/:/-}-shade; act ui.close
  done
  checked looks
}
[ $# -gt 0 ] || set -- phone states wide deck japanese tablet looks
for g in "$@"; do echo "$g"; "$g"; done