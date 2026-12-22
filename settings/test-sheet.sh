#!/usr/bin/env bash
# Settings as a sheet (K63, docs/ux/settings.md "Settings as a sheet"), in a headless sway sandbox with an isolated kurashid
# and the shell's bar running; never touches the real session.
#   settings/test-sheet.sh                        → exit 0, settings/shots/sheet/*.png and settings/shots/appearance/w32-*.png
#   KURASHI_BIN_DIR=<dir> settings/test-sheet.sh  → kurashid + kurashi from <dir>; no cargo build
# Checks: the sheet is a layer surface (layer-shell requests in the app's Wayland log: namespace kurashi-settings, the
# Overlay layer, all four anchors, exclusive keyboard, no exclusive zone) on the focused output, centred on it at 1040 × 740
# (the app's own geometry and the screenshot: the desktop around it dimmed by the scrim); 0 frames while open and still;
# a deep link through the daemon (`kurashi settings <key>`) jumps the open sheet; a live switch to the window and back
# keeps the page; Ctrl+F reaches the search before and after a re-host; a search landing on a row with its own picker
# (material cards, ink swatches) focuses the picker; Esc on an open dropdown closes the dropdown only, Esc on a slider's
# preview puts it back only, the next Esc closes the sheet (the process ends); a click on the backdrop closes it; the close
# button closes it. The material (K63 phase 2): the sheet's ground (its header's empty stretch) varies under kami and is flat under a style without a
# texture; the spotlight's beam follows the pointer over the sheet (a patch reads stronger with the pointer on it).
# Shots: the sheet over the desktop with the bar under the styles kami (line chrome; light and dark), oil paint under the
# spotlight, leather, sekai (keycap) and aqua (soft); the window host's own sheet (kami); and the wave 32 rows (K61, K62)
# in the sheet: the spotlight on the Light dial, the light colours, the brush card, the wallpaper's own material cards,
# the pen section.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$PWD
if ! command -v qs >/dev/null || ! command -v sway >/dev/null; then
  exec nix develop -c "$0" "$@"
fi
BIN=$(mktemp -d)
if [ -n "${KURASHI_BIN_DIR:-}" ]; then
  cp "$KURASHI_BIN_DIR/kurashid" "$KURASHI_BIN_DIR/kurashi" "$BIN/"
else
  export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$HOME/.cache/kurashi-agents-target}
  cargo build -q -p kurashid -p kurashi
  cp "$CARGO_TARGET_DIR/debug/kurashid" "$CARGO_TARGET_DIR/debug/kurashi" "$BIN/"
fi
NAME=${KURASHI_SB_NAME:-${KURASHI_SB_PREFIX:-}setsheet-$$}
envfile=$(mktemp)
tools/bench/sandbox.sh start "$NAME" > "$envfile"
# shellcheck disable=SC1090
. "$envfile"; rm -f "$envfile"
. "$ROOT/frontend/test-lib.sh"
R=$XDG_RUNTIME_DIR
pids=()
qs_pid=""
cleanup() {
  rm -rf "$BIN"
  for p in "${pids[@]}"; do kill "$p" 2>/dev/null || true; done
  tools/bench/sandbox.sh stop "$NAME" >/dev/null || true
}
trap cleanup EXIT
fail() { echo "FAIL: $*"; exit 1; }

OUT=settings/shots/sheet
W32=settings/shots/appearance
rm -rf "$R/cfg" "$R/state" "$R/data" "$R/cache"   # a reused sandbox name keeps its dir: start from empty XDG dirs
mkdir -p "$R/cfg/kurashi" "$R/state" "$R/data" "$R/cache" "$OUT" "$W32"
export XDG_CONFIG_HOME=$R/cfg XDG_STATE_HOME=$R/state XDG_DATA_HOME=$R/data XDG_CACHE_HOME=$R/cache
export KURASHI_DATA_DIR=$ROOT
# qs and kurashi from the daemon's PATH: `settings.open` probes and starts the app with them.
export PATH=$BIN:$PATH
cat > "$R/cfg/kurashi/config.toml" <<'T'
schema_version = 2
[theme]
style = "kami"
[theme.colors]
scheme = "light"
[settings]
window = "sheet"
T
"$BIN/kurashid" > "$R/kurashid.log" 2>&1 & pids+=("$!")
for _ in $(seq 50); do [ -S "$KURASHI_SOCKET" ] && break; sleep 0.1; done
[ -S "$KURASHI_SOCKET" ] || { cat "$R/kurashid.log"; fail "kurashid did not start"; }
K() { "$BIN/kurashi" "$@"; }
apply() { K raw "{\"t\":\"apply\",\"id\":\"a\",\"ops\":$1}" | grep -q applied || fail "apply refused: $1"; }
Q() { qs -p settings ipc call settings "$@"; }
# A desktop to dim: a plain colour, the bar on top of it.
swaymsg output '*' bg '#7f9fae' solid_color >/dev/null
env -u KURASHI_SOCKET qs -p "$ROOT/frontend" > "$R/frontend.log" 2>&1 & pids+=("$!")
sleep 3

# The app with its Wayland requests logged (the layer-shell check reads them).
start_qs() {   # [deep link key]
  env -u KURASHI_SOCKET WAYLAND_DEBUG=client KURASHI_SETTINGS_KEY="${1:-}" qs -p settings >> "$R/settings.log" 2>&1 &
  qs_pid=$!; pids+=("$qs_pid")
  for _ in $(seq 100); do Q current >/dev/null 2>&1 && break; sleep 0.2; done
  Q current >/dev/null 2>&1 || { tail -20 "$R/settings.log"; fail "settings did not start"; }
  for _ in $(seq 50); do [[ "$(Q host)" == sheet* ]] && break; sleep 0.2; done
  sleep 1
}
# The process ends within 3 s, or the test fails with $1.
gone() { for _ in $(seq 30); do kill -0 "$qs_pid" 2>/dev/null || return 0; sleep 0.1; done; fail "$1"; }
alive() { sleep 0.8; kill -0 "$qs_pid" 2>/dev/null || fail "$1"; }
# The sheet's rectangle: "sheet x,y WxH on OUTPUT SWxSH".
geom() { Q host | sed -E 's/^sheet ([0-9]+),([0-9]+) ([0-9]+)x([0-9]+) on ([^ ]+) ([0-9]+)x([0-9]+)$/\1 \2 \3 \4 \5 \6 \7/'; }
# The material cards' swatches are made on a thread of the daemon's after a change of style, scheme or light: a shot waits
# until no new swatch has appeared for a moment (at most a minute).
settle() {
  local n=-1 m
  for _ in $(seq 40); do
    m=$(ls "$R/cache/kurashi/texture/swatch" 2>/dev/null | grep -c '\.png$' || true)
    [ "$m" = "$n" ] && [ "$m" -gt 0 ] && break
    n=$m; sleep 1.5
  done
  sleep 1
}
shot() { settle; grim -o HEADLESS-1 "$OUT/$1.png"; [ -s "$OUT/$1.png" ]; }
crop() { settle; read -r x y w h _ _ _ <<< "$(geom)"; grim -g "$x,$y ${w}x$h" "$W32/$1.png"; [ -s "$W32/$1.png" ]; }

# --- 1. a layer surface on the focused output, centred, over a dimmed desktop ---------------------------------------
start_qs theme.texture.kind
[[ "$(Q host)" == sheet* ]] || fail "the config names the sheet, the app shows $(Q host)"
log=$(sed 's/\x1b\[[0-9;]*m//g' "$R/settings.log")
grep -qE 'get_layer_surface\(.*"kurashi-settings"' <<< "$log" || fail "no layer surface named kurashi-settings"
grep -qE 'get_layer_surface\(.*, 3, "kurashi-settings"' <<< "$log" || fail "the sheet is not on the Overlay layer"
grep -qE 'zwlr_layer_surface_v1[@#][0-9]+\.set_anchor\(15\)' <<< "$log" || fail "the sheet is not anchored to all four edges"
grep -qE 'zwlr_layer_surface_v1[@#][0-9]+\.set_keyboard_interactivity\(1\)' <<< "$log" || fail "the sheet does not take the keyboard exclusively"
grep -qE 'zwlr_layer_surface_v1[@#][0-9]+\.set_exclusive_zone\(-1\)' <<< "$log" || fail "the sheet reserves room (exclusive zone)"
read -r x y w h out sw shh <<< "$(geom)"
[ "$out" = HEADLESS-1 ] || fail "the sheet is on $out, not the focused output"
[ "$w" -eq "$(( sw * 9 / 10 < 1040 ? sw * 9 / 10 : 1040 ))" ] && [ "$h" -eq "$(( shh * 9 / 10 < 740 ? shh * 9 / 10 : 740 ))" ] \
  || fail "the sheet is ${w}x$h on ${sw}x$shh"
[ $(( 2 * x + w - sw )) -ge -2 ] && [ $(( 2 * x + w - sw )) -le 2 ] && [ $(( 2 * y + h - shh )) -ge -2 ] && [ $(( 2 * y + h - shh )) -le 2 ] \
  || fail "the sheet is not centred: $x,$y ${w}x$h on ${sw}x$shh"
# (W102: waits for the condition — a sheet opened on a page that makes its cards first, Effects, draws a moment later)
sheet_drawn() {
grim -t ppm -o HEADLESS-1 "$R/open.ppm"
python3 -I - "$R/open.ppm" "$x" "$y" "$w" "$h" <<'PY'
import sys
p, x, y, w, h = sys.argv[1], *map(int, sys.argv[2:])
d = open(p, "rb").read()
parts, pos = [], 0
while len(parts) < 4:
    while d[pos:pos + 1].isspace(): pos += 1
    e = pos
    while not d[e:e + 1].isspace(): e += 1
    parts.append(d[pos:e]); pos = e
pos += 1
W = int(parts[1])
px = lambda X, Y: tuple(d[pos + 3 * (Y * W + X): pos + 3 * (Y * W + X) + 3])
bg = (0x7f, 0x9f, 0xae)
corner = px(20, int(parts[2]) - 20)          # the desktop, below the sheet
inside = px(x + w // 2, y + h - 12)          # the sheet's own ground
dimmed = all(c < b * 0.8 for c, b in zip(corner, bg))
print(f"desktop {bg} -> {corner} under the scrim; sheet ground {inside}")
sys.exit(0 if dimmed and inside != corner else 1)
PY
}
for _ in $(seq 100); do sheet_drawn >/dev/null && break; sleep 0.2; done
sheet_drawn || fail "the desktop round the sheet is not dimmed, or the sheet not drawn"
# The material is on the sheet (K63): a patch of the sidebar's empty lower part varies (the style kami's dotted paper);
# step 8 checks the same patch is flat under a style without a texture.
grain() {   # <ppm> <x> <y>: the standard deviation of a 32×32 patch's luminance
  python3 -I - "$@" <<'PY'
import sys
p, x0, y0 = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
d = open(p, "rb").read()
parts, pos = [], 0
while len(parts) < 4:
    while d[pos:pos + 1].isspace(): pos += 1
    e = pos
    while not d[e:e + 1].isspace(): e += 1
    parts.append(d[pos:e]); pos = e
pos += 1
W = int(parts[1])
v = []
for yy in range(y0, y0 + 32):
    for xx in range(x0, x0 + 32):
        i = pos + 3 * (yy * W + xx)
        v.append(0.299 * d[i] + 0.587 * d[i + 1] + 0.114 * d[i + 2])
m = sum(v) / len(v)
print(f"{(sum((a - m) ** 2 for a in v) / len(v)) ** 0.5:.2f}")
PY
}
# (W102: the grouped sidebar fills its column, so the patch is the header's empty stretch left of the close button)
g=$(grain "$R/open.ppm" $((x + w - 200)) $((y + 8)))
python3 -I -c "import sys; sys.exit(0 if float('$g') > 0.5 else 1)" || fail "the sheet's sidebar shows no material (luminance deviation $g)"
echo "material: the header's ground varies by $g (kami's dotted paper)"
echo "layer surface: kurashi-settings, Overlay, anchored on all edges, exclusive keyboard; ${w}x$h at $x,$y on $out ${sw}x$shh"
shot kami-light

# --- 2. idle: no frame while open and still (Ma) ----------------------------------------------------------------------
Q goto layout; sleep 2
f0=$(Q frames); command sleep 3; f1=$(Q frames)
[ "$f0" = "$f1" ] || fail "the open sheet drew $((f1 - f0)) frames in 3 s while still"
echo "idle: 0 frames in 3 s with the sheet open"

# --- 3. a deep link through the daemon jumps the open sheet ------------------------------------------------------------
Q goto layout
K settings theme.pen.line | grep -q "moved to" || fail "kurashi settings did not reach the open sheet"
for _ in $(seq 25); do [ "$(Q current)" = effects ] && break; sleep 0.2; done
[ "$(Q current)" = effects ] || fail "the deep link did not open the pen's page ($(Q current))"
[ "$(Q scrollY)" -gt 0 ] || fail "the deep link did not scroll to the pen's row"
crop w32-pen
echo "deep link: kurashi settings theme.pen.line jumped the open sheet (scroll $(Q scrollY))"

# --- 4. a live re-host keeps the page and the scroll -------------------------------------------------------------------
Q scroll 1000; sleep 0.3   # well above the end, so neither host clamps it (W117: the page folds what is off)
y0=$(Q scrollY)
K set settings.window '"window"' | grep -q '^applied' || fail "settings.window window refused"
for _ in $(seq 50); do [ "$(Q host)" = window ] && break; sleep 0.2; done
[ "$(Q host)" = window ] || fail "no re-host to the window ($(Q host))"
sleep 0.5
[ "$(Q current)" = effects ] && [ "$(Q scrollY)" = "$y0" ] || fail "the window is on $(Q current) at $(Q scrollY), not effects at $y0"
K set settings.window '"sheet"' | grep -q '^applied' || fail "settings.window sheet refused"
for _ in $(seq 50); do [[ "$(Q host)" == sheet* ]] && break; sleep 0.2; done
[[ "$(Q host)" == sheet* ]] || fail "no re-host back to the sheet ($(Q host))"
sleep 0.5
[ "$(Q current)" = effects ] && [ "$(Q scrollY)" = "$y0" ] || fail "the sheet came back on $(Q current) at $(Q scrollY)"
kill -0 "$qs_pid" 2>/dev/null || fail "the app ended on a re-host"
echo "re-host: sheet → window → sheet, the same process on effects (W102: the pen's page) at scroll $y0"

# --- 5. the wave 32 rows in the sheet ---------------------------------------------------------------------------------
apply '[{"set":"theme.texture.kind","value":"brush"},{"set":"theme.light.mode","value":"spotlight"},{"set":"theme.light.angle","value":20},{"set":"theme.light.beam","value":30},{"set":"theme.light.color","value":"warm"}]'
Q jump theme.texture.kind
crop w32-brush-card
Q jump theme.light.mode
crop w32-light-spotlight
Q jump theme.light.color
crop w32-light-colours
apply '[{"set":"theme.texture.scope","value":"shell_wallpaper"},{"set":"theme.texture.wallpaper.own","value":true},{"set":"theme.texture.wallpaper.kind","value":"stone"}]'
Q jump theme.texture.wallpaper.own
crop w32-wallpaper-cards
# Its own material without the wallpaper in the scope: the switch is inert and says why; the cards are not shown.
apply '[{"set":"theme.texture.scope","value":"shell"}]'
Q jump theme.texture.wallpaper.own
crop w32-wallpaper-inert
echo "wave 32 rows: shots in $W32/w32-*.png"

# --- 6. Esc: a dropdown and a preview take theirs first; then the sheet closes ---------------------------------------
rm -f "$R/keys.fifo"; mkfifo "$R/keys.fifo"
python3 -I tools/bench/wl_keys.py --serve < "$R/keys.fifo" & pids+=("$!")
exec 3> "$R/keys.fifo"
kp() { for k in "$@"; do echo "$k" >&3; sleep 0.3; done; }
# Ctrl+F reaches the search in the sheet, and still after a re-host to the window and back (the shortcut moves with the
# content). The focus goes back to the list afterwards: Esc in an empty search would close the sheet.
ctrl_f() {
  Q focusList >/dev/null
  kp ctrl+f
  for _ in $(seq 15); do [ "$(Q focused)" = "Search settings" ] && break; sleep 0.2; done
  [ "$(Q focused)" = "Search settings" ] || fail "Ctrl+F did not focus the search ($1; focus on $(Q focused))"
  Q focusList >/dev/null
}
ctrl_f "sheet"
K set settings.window '"window"' | grep -q '^applied' || fail "settings.window window refused"
for _ in $(seq 50); do [ "$(Q host)" = window ] && break; sleep 0.2; done
ctrl_f "window after a re-host"
K set settings.window '"sheet"' | grep -q '^applied' || fail "settings.window sheet refused"
for _ in $(seq 50); do [[ "$(Q host)" == sheet* ]] && break; sleep 0.2; done
sleep 0.5
ctrl_f "sheet after a re-host"
echo "Ctrl+F: the search took the focus in the sheet, in the window after a re-host, and in the sheet again"
# A row whose own picker stands in for its dropdown (material cards, ink swatches): a search landed on by Return puts the
# keyboard focus on the picker's chosen card or swatch.
search_lands() {   # <expected focus prefix> <keys…>
  local want=$1; shift
  Q focusList >/dev/null
  kp ctrl+f "$@" return
  for _ in $(seq 25); do [[ "$(Q focused)" == "$want"* ]] && break; sleep 0.2; done
  [[ "$(Q focused)" == "$want"* ]] || fail "the search did not land on the picker $want (focus on $(Q focused))"
  echo "search: Return landed on $(Q focused)"
  Q focusList >/dev/null
}
search_lands texture: t e x t u r e period k i n d   # by its key: "Material" also names the blur's section row
search_lands ink: t e x t space c o l o u r
Q goto effects   # W102: the pen is on Effects
Q openChoice theme.pen.line
sleep 0.5
kp escape
alive "Esc on an open dropdown closed the sheet"
radius0=$(K raw '{"t":"cfg.get","id":"r","key":"theme.shape.radius"}' | python3 -I -c 'import json,sys; print(json.loads(sys.stdin.readline())["v"]["value"])')
Q jump theme.shape.radius
sleep 0.5
Q focusList >/dev/null
# (each Tab waits until the focus has moved, so a loaded machine does not lose count; the page grows with the schema: 150
# stops were not enough any more)
tabs=0
while at=$(Q focused); [ "$at" != "slider:theme.shape.radius" ] && [ "$tabs" -lt 400 ]; do
  echo tab >&3; tabs=$((tabs + 1))
  for _ in $(seq 20); do [ "$(Q focused)" != "$at" ] && break; sleep 0.1; done
done
[ "$(Q focused)" = "slider:theme.shape.radius" ] || fail "Tab did not reach the radius slider in $tabs stops ($(Q focused))"
echo "Tab: the radius slider is $tabs stops from the page list"
kp right
for _ in $(seq 25); do [ "$(Q previewState)" != none ] && break; sleep 0.2; done
[ "$(Q previewState)" != none ] || fail "Right on the radius slider opened no preview"
kp escape
alive "Esc on a preview closed the sheet instead of putting the preview back"
for _ in $(seq 25); do [ "$(Q previewState)" = none ] && break; sleep 0.2; done
[ "$(Q previewState)" = none ] || fail "Esc did not put the preview back ($(Q previewState))"
kp escape
gone "Esc did not close the sheet"
sleep 0.5
radius1=$(K raw '{"t":"cfg.get","id":"r","key":"theme.shape.radius"}' | python3 -I -c 'import json,sys; print(json.loads(sys.stdin.readline())["v"]["value"])')
[ "$radius1" = "$radius0" ] || fail "the radius is $radius1 after the put back and close, was $radius0"
exec 3>&-
echo "Esc: the dropdown closed first, the preview was put back next, then the sheet closed (radius $radius1)"

# --- 7. a click on the backdrop closes; the close button closes ---------------------------------------------------------
start_qs
read -r x y w h out sw shh <<< "$(geom)"
timeout 30 python3 -I tools/bench/wl_pointer.py click 40 $((shh - 40)) left
gone "a click on the backdrop did not close the sheet"
start_qs
read -r x y w h out sw shh <<< "$(geom)"
timeout 30 python3 -I tools/bench/wl_pointer.py click $((x + w - 12 - 16)) $((y + 26)) left
gone "the close button did not close the sheet"
echo "backdrop click and close button: each closed the sheet"

# --- 8. the material in the sheet (K63 phase 2): paint under the spotlight, leather, the window's own sheet; dark; other
#        chrome. The spotlight's beam follows a pointer held over the sheet (one virtual pointer for the shot: a pointer
#        that goes away is a leave, and the beam glides back to the middle).
apply '[{"reset":"theme.texture.kind"},{"reset":"theme.light.mode"},{"reset":"theme.light.angle"},{"reset":"theme.light.beam"},{"reset":"theme.light.color"},{"reset":"theme.texture.scope"},{"reset":"theme.texture.wallpaper.own"},{"reset":"theme.texture.wallpaper.kind"}]'
start_qs theme.texture.kind
read -r x y w h out sw shh <<< "$(geom)"
apply '[{"set":"theme.texture.kind","value":"paint"},{"set":"theme.light.mode","value":"spotlight"},{"set":"theme.light.angle","value":315},{"set":"theme.light.beam","value":30}]'
rm -f "$R/pointer.fifo"; mkfifo "$R/pointer.fifo"
timeout 120 python3 -I tools/bench/wl_pointer.py --serve < "$R/pointer.fifo" > "$R/pointer.log" 2>&1 & pids+=("$!")
exec 4> "$R/pointer.fifo"
# The beam follows the pointer: a patch of the header's ground reads stronger with the pointer on it than with the pointer
# on the other side of the sheet (outside the beam the relief keeps 30 %).
px=$((x + w - 184)); py=$((y + 24))   # the header's empty stretch (W102: the sidebar is full): relief and nothing else
# (the beam glides: each reading is taken once the patch stands still, and the second waits for the beam to have left)
patch="$((px - 16)),$((py - 16)) 32x32"
echo "move $px $py" >&4
sleep 1.5
wait_settled 5 0.5 "$patch"
grim -t ppm -o HEADLESS-1 "$R/beam-on.ppm"
on=$(grain "$R/beam-on.ppm" $((px - 16)) $((py - 16)))
echo "move $((x + 40)) $((y + h - 40))" >&4   # the opposite corner
beam_left() {
  grim -t ppm -o HEADLESS-1 "$R/beam-off.ppm"
  off=$(grain "$R/beam-off.ppm" $((px - 16)) $((py - 16)))
  python3 -I -c "import sys; sys.exit(0 if float('$on') > 1.3 * float('$off') else 1)"
}
for _ in $(seq 30); do beam_left && break; sleep 0.3; done
beam_left \
  || fail "the spotlight does not follow the pointer over the sheet (relief $on under the pointer, $off away from it)"
echo "spotlight: the header's relief reads $on under the pointer, $off with the pointer away"
echo "move $((x + w * 2 / 3)) $((y + h / 2))" >&4
sleep 1.5
shot paint-spotlight
exec 4>&-
apply '[{"set":"theme.texture.kind","value":"leather"},{"reset":"theme.light.mode"},{"reset":"theme.light.angle"},{"reset":"theme.light.beam"}]'
shot leather
apply '[{"reset":"theme.texture.kind"}]'
# The window host: a sheet of its own from the window's corner (it has no place on the shell's sheet).
K set settings.window '"window"' | grep -q '^applied' || fail "settings.window window refused"
for _ in $(seq 50); do [ "$(Q host)" = window ] && break; sleep 0.2; done
[ "$(Q host)" = window ] || fail "no re-host to the window for its shot ($(Q host))"
shot window-kami
K set settings.window '"sheet"' | grep -q '^applied' || fail "settings.window sheet refused"
for _ in $(seq 50); do [[ "$(Q host)" == sheet* ]] && break; sleep 0.2; done
apply '[{"set":"theme.colors.scheme","value":"dark"}]'
shot kami-dark
for style in sekai aqua; do
  K raw "{\"t\":\"act\",\"id\":\"s\",\"action\":\"theme.style.apply\",\"args\":{\"name\":\"$style\"}}" | grep -q done || fail "style $style"
  sleep 1.5
  shot "$style"
  if [ "$style" = sekai ]; then   # no texture in sekai: the same patch is flat
    grim -t ppm -o HEADLESS-1 "$R/flat.ppm"
    g=$(grain "$R/flat.ppm" $((x + w - 200)) $((y + 8)))
    python3 -I -c "import sys; sys.exit(0 if float('$g') < 0.3 else 1)" || fail "the header varies by $g under sekai, which has no texture"
    echo "material: none under sekai (deviation $g)"
  fi
done
apply '[{"set":"theme.colors.scheme","value":"light"}]'
shot aqua-light

# --- the QML log: no errors from the settings process ------------------------------------------------------------------
if sed 's/\x1b\[[0-9;]*m//g' "$R/settings.log" | grep -aE 'ReferenceError|TypeError|is not a function|Cannot assign|Unable to assign|SyntaxError|Expected token|anchors' | grep -q .; then
  sed 's/\x1b\[[0-9;]*m//g' "$R/settings.log" | grep -aE 'ReferenceError|TypeError|is not a function|Cannot assign|Unable to assign|SyntaxError|Expected token|anchors' | head -20
  fail "QML errors in the settings log"
fi
echo "ok: settings as a sheet; shots in $OUT and $W32/w32-*.png"
