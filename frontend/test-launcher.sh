#!/usr/bin/env bash
# The launcher's clipboard, emoji grid and keybind cheat sheet in the REAL shell (W26, docs/ux/launcher.md), invisibly:
# the real kurashid and the real Quickshell frontend in the headless sway sandbox. A FAKE cliphist and a FAKE wl-copy
# come first on the daemon's PATH, so no clipboard history and no clipboard (not even the sandbox's) is ever touched:
# the fake history is a folder of files, the fake wl-copy writes what it was given to a log. niri's binds come from a
# fixture config with includes (docs/niri-binds.kdl among them). Per decor (sekai, none):
#   1. `;`: text rows show two lines, the visible image rows get a thumbnail (decoded once into the cache), an image far
#      down the list is NOT decoded (Ma); Ctrl+P pins the newest entry (listed first), Shift+Delete removes one (cliphist
#      delete reads its line), Enter on an image copies it as image/png; the clear row asks first, Enter again wipes;
#   2. `:`: the grid, arrows move in two dimensions, Enter copies; the copied emoji comes first next time (recent);
#   3. `?` via action launcher.keys: the cheat sheet, grouped, kurashi's own binds labelled; launcher.keys again closes.
#   4. W34 (docs/ux/motion.md): the launcher grows out of the island pill and folds back into it. Per look x profile x bar
#      edge (MORPH_CASES), three grims at MORPH_AT ms (40 120 250) after `launcher.toggle`, the card at rest, and two
#      grims after the close; the motion profile in effect is checked first (the theme document's `motion.profile`).
#   5. W37 (row 380, row 387): app rows carry `icon_path`, the file kurashid resolved from the icon theme (a fixture theme
#      of its own: scalable and 64 px icons, one app whose icon no theme has → null); the first open of a fresh shell
#      holds no frame longer than COLD_GAP_MS (the frame log of KURASHI_MORPH_DEBUG=1); the `>` mode lists the Settings
#      links ("Shortcut settings", "Settings: <page>") and a link to a page Settings lacks is refused.
# Checks print ok / FAIL; any FAIL, QML error or kurashid panic makes the run exit 1.
# Shots: frontend/shots/launcher/w26/{clip,clip-confirm,emoji,keys}-{sekai,none}.png (the launcher card);
#   frontend/shots/morph/launcher-<look>-<profile>-<edge>-{open-40,open-120,open-250,rest,close-40,close-120}.png.
#   6. W67 (I424, docs/ux/launcher.md "Results while typing"): typing re-sorts a keyed model. Fixture apps only (the
#      host's are hidden from the daemon); motion off: `fi`, Down Down, then `fir` — every row in both lists keeps its delegate
#      (the KURASHI_LAUNCHER_LOG=1 creation counter) and ends where the daemon ranks it, the chosen row stays selected (unchosen: the best hit);
#      with motion on, a burst of 8 keystrokes (2 of them Backspace) ends with the daemon's list and no stale delegate.
# LAUNCHER_PHASES=modes|morph|icons|resort (any of them, space-separated) picks the phases (all four by default).
#   KURASHI_RENDER_NODE=/dev/dri/renderD129 KURASHI_BIN_DIR=<dir with kurashid and kurashi> \
#     timeout 900 nix develop -c frontend/test-launcher.sh [sandbox-name]
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
NAME=${1:-${KURASHI_SB_PREFIX:-}w26-lch-1}   # unique per run: other runs stop any sandbox that shares a name
BIN=${KURASHI_BIN_DIR:-${CARGO_TARGET_DIR:-$ROOT/target}/debug}
OUT=$ROOT/frontend/shots/launcher/w26
DECORS=${DECORS:-sekai none}
# Machine B's iGPU when it exists; elsewhere sandbox.sh picks the display GPU (boot_vga).
[ -e /dev/dri/renderD129 ] && export KURASHI_RENDER_NODE=${KURASHI_RENDER_NODE:-/dev/dri/renderD129}
# The launcher card, hanging from the top bar under the island (W34) on the 2560 x 1440 output.
CARD_GEOM=${CARD_GEOM:-"930,0 700x720"}
PHASES=${LAUNCHER_PHASES:-modes morph icons resort}
COLD_GAP_MS=${COLD_GAP_MS:-100}
MOUT=$ROOT/frontend/shots/morph
AT=${MORPH_AT:-40 120 250}
# <look>:<profile>:<edge>; each look in its own profile on both edges and in the other one on top; `none` cuts.
MORPH_CASES=${MORPH_CASES:-washi:calm:top washi:calm:bottom washi:lively:top sekai:lively:top sekai:lively:bottom sekai:calm:top kami:calm:top kami:calm:bottom kami:lively:top sekai:none:top}
mkdir -p "$OUT" "$MOUT"
FAILS=0
CHECKS=0
fail() { echo "test-launcher: $*" >&2; exit 1; }
check() { # check <0|1> <label>
  CHECKS=$((CHECKS + 1))
  if [ "$1" = 1 ]; then echo "ok: $2"; else echo "FAIL: $2"; FAILS=$((FAILS + 1)); fi
}

eval "$("$ROOT/tools/bench/sandbox.sh" start "$NAME")"
R=$XDG_RUNTIME_DIR
W=$R/work
. "$ROOT/frontend/test-lib.sh"   # (the rows; its own helpers below stay its own)
mkdir -p "$W" "$R/kurashi"
cp "$BIN/kurashid" "$BIN/kurashi" "$W/"
rm -f "$R/qs.log" "$R/kurashid.log" "$R/keys.log"
for _ in $(seq 150); do timeout 5 swaymsg -t get_outputs >/dev/null 2>&1 && break; sleep 0.2; done
timeout 5 swaymsg -t get_outputs >/dev/null 2>&1 || fail "the headless compositor does not answer (see $R/sway.log)"

DPID=""
SHPID=""
KPID=""
stop_daemon() { if [ -n "$DPID" ]; then kill "$DPID" 2>/dev/null || true; wait "$DPID" 2>/dev/null || true; fi; DPID=""; }
stop_shell() { if [ -n "$SHPID" ]; then kill "$SHPID" 2>/dev/null || true; wait "$SHPID" 2>/dev/null || true; fi; SHPID=""; }
stop_keys() { if [ -n "$KPID" ]; then exec 3>&- 2>/dev/null || true; kill "$KPID" 2>/dev/null || true; wait "$KPID" 2>/dev/null || true; fi; KPID=""; }
cleanup() {
  stop_keys
  stop_shell
  stop_daemon
  # MORPH_LOG=<file> keeps the frontend's log (KURASHI_MORPH_DEBUG=1 adds the morph's lines).
  if [ -n "${MORPH_LOG:-}" ]; then cp "$R/qs.log" "$MORPH_LOG" 2>/dev/null || true; fi
  "$ROOT/tools/bench/sandbox.sh" stop "$NAME" >/dev/null || true
}
trap cleanup EXIT

# Hermetic: no config, state or cache from an earlier run; the system bus is not reachable.
export XDG_CONFIG_HOME=$R/xdg/config XDG_STATE_HOME=$R/xdg/state XDG_DATA_HOME=$R/xdg/data XDG_CACHE_HOME=$R/xdg/cache
export KURASHI_DATA_DIR=$ROOT LC_ALL=C.UTF-8
unset NIRI_CONFIG
FAKE=$R/fakebin
DB=$R/cliphist-db
CLIP_CACHE=$XDG_CACHE_HOME/kurashi/clip
PINS=$XDG_STATE_HOME/kurashi/clip-pins/pins.json
K() { timeout 10 "$W/kurashi" "$@"; }
# The launcher's rows for a query, as JSON lines (one request on the socket).
rows() { python3 -I "$KIT/ipc.py" rows "$1"; }
shot() { # shot <name>
  sleep "${WAIT:-1.5}"
  grim -g "$CARD_GEOM" "$OUT/$1.png"
  [ -s "$OUT/$1.png" ] || fail "empty screenshot $1"
  echo "shot $1"
}
kp() { for k in "$@"; do echo "$k" >&3; sleep 0.3; done; }

# The fake cliphist: entries are files `<id>` (content) and `<id>.preview` (the list line) in $DB; every call is logged.
mkdir -p "$FAKE"
cat > "$FAKE/cliphist" <<SH
#!/bin/sh
d=$DB
echo "\$*" >> $R/cliphist.log
case "\$1" in
  list) for f in \$(ls "\$d" | grep -v preview | sort -rn); do printf '%s\t%s\n' "\$f" "\$(cat "\$d/\$f.preview")"; done ;;
  decode) cat "\$d/\$2" ;;
  delete) read -r line; id=\${line%%	*}; echo "deleted \$id" >> $R/cliphist.log; rm -f "\$d/\$id" "\$d/\$id.preview" ;;
  wipe) rm -f "\$d"/* ;;
esac
SH
cat > "$FAKE/wl-copy" <<SH
#!/bin/sh
bytes=\$(cat | wc -c)
echo "\$* \$bytes" >> $R/copied.log
SH
chmod +x "$FAKE/cliphist" "$FAKE/wl-copy"
put() { # put <id> <file|text> <preview>
  if [ -f "$2" ]; then cp "$2" "$DB/$1"; else printf '%s' "$2" > "$DB/$1"; fi
  printf '%s' "$3" > "$DB/$1.preview"
}
# The history's images, made here (the shots under frontend/shots/ are untracked: a fresh worktree has none).
clip_png() { # clip_png <name> <from colour> <to colour>
  # (8-bit RGB as a screenshot is: a 16-bit gradient takes the debug daemon too long to decode)
  # (made once per run: a sandbox of the same name keeps its files from an earlier one)
  [ -s "$R/clip-$1-$$.png" ] || magick -size 2560x1440 "gradient:$2-$3" -depth 8 "PNG24:$R/clip-$1-$$.png"
  echo "$R/clip-$1-$$.png"
}
fill_history() {
  rm -rf "$DB"; mkdir -p "$DB"
  # Oldest first; the list is newest first. Id 1 is an image far down the list: never on screen, never decoded.
  put 1 "$(clip_png old '#2a6f97' '#f4a261')" "[[ binary data 61 KiB png 2560x1440 ]]"
  for i in $(seq 2 11); do put "$i" "note $i" "note $i"; done
  put 12 "$(clip_png launcher '#264653' '#e9c46a')" "[[ binary data 87 KiB png 2560x1440 ]]"
  put 13 "a long entry that wraps: the quick brown fox jumps over the lazy dog, again and again, until the row runs out of room and has to end" \
    "a long entry that wraps: the quick brown fox jumps over the lazy dog, again and again, until the row runs out of room and has to end"
  put 14 "$(clip_png quick '#8ab17d' '#e76f51')" "[[ binary data 84 KiB png 2560x1440 ]]"
  put 15 "https://kurashi.example/暮らし" "https://kurashi.example/暮らし"
}
# niri's config: binds of its own, the kurashi snippet, a nested include.
niri_fixture() {
  mkdir -p "$XDG_CONFIG_HOME/niri/more"
  cp "$ROOT/docs/niri-binds.kdl" "$XDG_CONFIG_HOME/niri/kurashi-binds.kdl"
  cat > "$XDG_CONFIG_HOME/niri/config.kdl" <<'KDL'
input { mod-key "Super"; }
binds {
    Mod+T hotkey-overlay-title="Open a Terminal: foot" { spawn "foot"; }
    Mod+Q repeat=false { close-window; }
    Mod+Left  { focus-column-left; }
    Mod+Right { focus-column-right; }
    Mod+F { maximize-column; }
    Mod+O repeat=false { toggle-overview; }
    Mod+Shift+Slash { show-hotkey-overlay; }
    Print { screenshot; }
    /-Mod+X { quit; }
}
include "more/workspaces.kdl"
include "kurashi-binds.kdl"
KDL
  cat > "$XDG_CONFIG_HOME/niri/more/workspaces.kdl" <<'KDL'
binds {
    Mod+1 { focus-workspace 1; }
    Mod+2 { focus-workspace 2; }
    Mod+Ctrl+1 { move-column-to-workspace 1; }
    Mod+Page_Down { focus-workspace-down; }
    Mod+Shift+Left { move-column-to-monitor-left; }
}
KDL
}

# K71: config lines for a bar on edge $1 with today's modules and none on top (what `layout.bar.move` writes).
bar_lines() {
  [ "$1" = top ] && return
  printf '%s\n' "edges.top.bar = false" "edges.top.start = []" "edges.top.center = []" "edges.top.end = []" \
    "edges.$1.bar = true" "edges.$1.start = [\"sidebar_left\", \"workspaces\", \"windows\"]" \
    "edges.$1.center = [\"island\"]" \
    "edges.$1.end = [\"volume\", \"mods\", \"recorder\", \"keyboard\", \"clock\", \"quick\", \"tray\", \"sidebar_right\"]"
}
start_all() { # start_all <decor> [config line ...]
  stop_keys
  stop_shell
  stop_daemon
  rm -rf "$R/xdg" "$R/cliphist.log" "$R/copied.log"
  mkdir -p "$XDG_CONFIG_HOME/kurashi" "$XDG_STATE_HOME" "$XDG_DATA_HOME" "$XDG_CACHE_HOME"
  fill_history
  niri_fixture
  if [ -n "${PRE_START:-}" ]; then "$PRE_START"; fi
  # (it hangs from the island here: W34's morph; where else it opens is test-module-menu's)
  { printf 'theme.style = "%s"\nlauncher.place = "island"\n' "$1"; shift; printf '%s\n' "$@"; } > "$XDG_CONFIG_HOME/kurashi/config.toml"
  rm -f "$KURASHI_SOCKET"
  env PATH="$FAKE:$PATH" ${DAEMON_DATA_DIRS:+XDG_DATA_DIRS=$DAEMON_DATA_DIRS} DBUS_SYSTEM_BUS_ADDRESS="unix:path=$R/no-system-bus" PULSE_SERVER="unix:$R/no-pulse/native" \
    PULSE_RUNTIME_PATH="$R/no-pulse" "$W/kurashid" >> "$R/kurashid.log" 2>&1 &
  DPID=$!
  for _ in $(seq 100); do [ -S "$KURASHI_SOCKET" ] && K ping >/dev/null 2>&1 && break; sleep 0.1; done
  K ping >/dev/null 2>&1 || fail "kurashid did not come up (see $R/kurashid.log)"
  swaymsg output '*' bg '#8fb8c8' solid_color >/dev/null 2>&1 || true
  local before since
  before=$(screen_hash); since=$(log_size "$R/qs.log")
  env -u KURASHI_SOCKET qs -p "$ROOT/frontend" >> "$R/qs.log" 2>&1 &
  SHPID=$!
  # (5 s were not enough on a loaded machine: the first keys went to nothing and every check after them failed)
  wait_frontend "$R/qs.log" "$since" 15 0.6 "$before" || fail "the frontend did not load (see $R/qs.log)"
  sleep "${SHELL_WAIT:-1}"
  rm -f "$R/keys.fifo"
  mkfifo "$R/keys.fifo"
  python3 -I "$ROOT/tools/bench/wl_keys.py" --serve < "$R/keys.fifo" >> "$R/keys.log" 2>&1 &
  KPID=$!
  exec 3> "$R/keys.fifo"
}
has() { grep -q -- "$2" "$1" 2>/dev/null && echo 1 || echo 0; }

for DECOR in $DECORS; do
  [[ " $PHASES " == *" modes "* ]] || break
  echo "== $DECOR: clipboard"
  start_all "$DECOR"
  K act launcher.toggle >/dev/null
  sleep 1
  kp semicolon
  wait_until 15 test -s "$CLIP_CACHE/14.l.png" -a -s "$CLIP_CACHE/12.l.png" || true
  sleep 1
  check "$([ -s "$CLIP_CACHE/14.l.png" ] && [ -s "$CLIP_CACHE/12.l.png" ] && echo 1 || echo 0)" "$DECOR the visible images got thumbnails"
  check "$([ ! -e "$CLIP_CACHE/1.l.png" ] && echo 1 || echo 0)" "$DECOR the image far down was not decoded"
  # Ctrl+P pins the newest entry (the URL); it is listed first and its history row is not listed twice.
  kp ctrl+p
  sleep 1
  check "$(python3 -c 'import json,sys; p=json.load(open(sys.argv[1]))["pins"]; sys.exit(0 if len(p)==1 and p[0]["src"]=="15" else 1)' "$PINS" && echo 1 || echo 0)" "$DECOR Ctrl+P pinned entry 15"
  first=$(rows ';' | head -1)
  check "$(echo "$first" | grep -q '"pinned": true' && echo 1 || echo 0)" "$DECOR the pin is listed first"
  # Down to the image (14), shot: thumbnails, two-line text, the pin.
  kp down
  shot "clip-$DECOR"
  kp return
  sleep 1
  check "$(has "$R/copied.log" '--type image/png')" "$DECOR Enter on an image copied it as image/png ($(tail -1 "$R/copied.log" 2>/dev/null))"
  check "$(K raw '{"t":"sub","id":"s","doc":"runtime.ui"}' | head -1 | grep -q '"launcher":false' && echo 1 || echo 0)" "$DECOR the launcher closed after copying"
  # Shift+Delete removes the selected entry (the long text, 13).
  K act launcher.toggle >/dev/null
  sleep 1
  kp semicolon
  sleep 1
  kp down down
  kp shift+delete
  sleep 1
  check "$(has "$R/cliphist.log" 'deleted 13')" "$DECOR Shift+Delete deleted entry 13 through cliphist"
  # The clear row is last: down to it, Enter asks, Enter again wipes (the pin stays).
  for _ in $(seq 16); do echo down >&3; sleep 0.12; done
  kp return
  shot "clip-confirm-$DECOR"
  wait_until 15 test -s "$CLIP_CACHE/1.l.png" || true
  check "$([ -s "$CLIP_CACHE/1.l.png" ] && echo 1 || echo 0)" "$DECOR the old image was decoded once its row came into view"
  check "$([ "$(has "$R/cliphist.log" '^wipe')" = 0 ] && echo 1 || echo 0)" "$DECOR the first Enter only asked"
  kp return
  sleep 1
  check "$(has "$R/cliphist.log" '^wipe')" "$DECOR the second Enter wiped the history"
  check "$(rows ';' | grep -c '"pinned": true' | grep -qx 1 && echo 1 || echo 0)" "$DECOR the pin survived the wipe"
  check "$(ls "$CLIP_CACHE" 2>/dev/null | wc -l | grep -qx 0 && echo 1 || echo 0)" "$DECOR the wipe removed the thumbnails"
  kp escape
  sleep 0.8

  echo "== $DECOR: emoji"
  K act launcher.toggle >/dev/null
  sleep 1
  kp colon
  sleep 1.5
  kp right right down
  shot "emoji-$DECOR"
  copies=$(grep -c '' "$R/copied.log" || true)
  want=$(rows ':' | sed -n 11p | python3 -c 'import json,sys; print(json.loads(sys.stdin.readline())["glyph"])')
  kp return
  sleep 1
  check "$([ "$(grep -c '' "$R/copied.log")" -gt "$copies" ] && echo 1 || echo 0)" "$DECOR Enter copied the emoji"
  got=$(rows ':' | head -1 | python3 -c 'import json,sys; r=json.loads(sys.stdin.readline()); print(r["glyph"], r.get("recent", False))')
  check "$([ "$got" = "$want True" ] && echo 1 || echo 0)" "$DECOR the copied emoji ($want) comes first and is recent ($got)"

  echo "== $DECOR: keys"
  K act launcher.keys >/dev/null
  sleep 2
  shot "keys-$DECOR"
  keys=$(rows '?')
  check "$(echo "$keys" | grep -q '"kind": "keygroup", "name": "Shell"\|"name": "Shell"' && echo 1 || echo 0)" "$DECOR the cheat sheet has a Shell group"
  check "$(echo "$keys" | grep '"name": "Launcher"' | grep -q '"Super", "Space"' && echo 1 || echo 0)" "$DECOR Mod+Space reads Launcher, Super Space"
  check "$(echo "$keys" | grep -q 'Open a Terminal: foot' && echo 1 || echo 0)" "$DECOR hotkey-overlay-title labels a bind"
  check "$(echo "$keys" | grep -q '"generic": "quit"' && echo 0 || echo 1)" "$DECOR a slashdashed bind is not listed"
  check "$(echo "$keys" | grep -q 'Workspace 2' && echo 1 || echo 0)" "$DECOR the nested include's binds are listed"
  check "$(rows '?workspace' | grep -c '"kind": "key"' | grep -qx 4 && echo 1 || echo 0)" "$DECOR ?workspace filters to the four workspace binds"
  K act launcher.keys >/dev/null
  sleep 0.8
  check "$(K raw '{"t":"sub","id":"s","doc":"runtime.ui"}' | head -1 | grep -q '"launcher":false' && echo 1 || echo 0)" "$DECOR launcher.keys again closed the cheat sheet"
  K act launcher.toggle >/dev/null
  sleep 1
  check "$(K raw '{"t":"sub","id":"s","doc":"runtime.ui"}' | head -1 | grep -q 'launcher_query' && echo 0 || echo 1)" "$DECOR a plain open carries no launcher_query"
  K act ui.close >/dev/null
  sleep 0.5
done
# burst <file prefix> <action> <crop>: the action, and one grim per MORPH_AT offset, each started on its own clock.
burst() {
  local gp=() t t0 ap
  t0=$(date +%s%N)
  K act "$2" >/dev/null &
  ap=$!
  for t in $AT; do
    ( now=$(date +%s%N); w=$(( t - (now - t0) / 1000000 )); [ "$w" -gt 0 ] && sleep "$(printf '%d.%03d' $((w / 1000)) $((w % 1000)))"
      grim -g "$3" "$1-$t.png" ) &
    gp+=("$!")
  done
  for p in "${gp[@]}"; do wait "$p" || fail "grim failed ($1)"; done
  wait "$ap" || fail "act $2 failed"
}
if [[ " $PHASES " == *" morph "* ]]; then
  for CASE in $MORPH_CASES; do
    IFS=: read -r LOOK PROFILE EDGE <<< "$CASE"
    echo "== morph: $LOOK $PROFILE $EDGE"
    start_all "$LOOK" "theme.motion.profile = \"$PROFILE\"" "$(bar_lines "$EDGE")"
    got=$(K sub theme --count 0 --json | jq -r '.data.tokens["motion.profile"]')
    check "$([ "$got" = "$PROFILE" ] && echo 1 || echo 0)" "$LOOK the motion profile in effect is $PROFILE ($got)"
    # The card under the bar's centre: 800 x 720 from the bar's edge of the 2560 x 1440 output.
    crop="880,0 800x720"
    [ "$EDGE" = bottom ] && crop="880,720 800x720"
    base=$MOUT/launcher-$LOOK-$PROFILE-$EDGE
    # One open and close first: the first open of a fresh shell also loads the app icons.
    K act launcher.toggle >/dev/null; sleep 1.5; K act ui.close >/dev/null; sleep 1.2
    burst "$base-open" launcher.toggle "$crop"
    sleep 1.5
    grim -g "$crop" "$base-rest.png"
    AT="40 120" burst "$base-close" ui.close "$crop"
    sleep 1
    check "$(K raw '{"t":"sub","id":"s","doc":"runtime.ui"}' | head -1 | grep -q '"launcher":false' && echo 1 || echo 0)" "$LOOK $PROFILE $EDGE: the launcher closed"
    echo "shots $base-*.png"
  done
fi
# W37 (row 380): a theme of its own with eight apps' icons (odd ones scalable svg, even ones 64 px png) and a ninth app whose
# icon no theme has; the theme inherits hicolor (the system's).
icon_fixture() {
  local th=$XDG_DATA_HOME/icons/kurashi-test-icons apps=$XDG_DATA_HOME/applications
  mkdir -p "$th/scalable/apps" "$th/64x64/apps" "$apps"
  printf '[Icon Theme]\nName=Kurashi test\nInherits=hicolor\nDirectories=64x64/apps,scalable/apps\n\n[64x64/apps]\nSize=64\nContext=Applications\nType=Fixed\n\n[scalable/apps]\nSize=64\nContext=Applications\nType=Scalable\n' > "$th/index.theme"
  python3 -I - "$th/64x64/apps" <<'PY'
import struct, sys, zlib
def png(path, rgb):
    raw = b"".join(b"\0" + bytes(rgb) * 64 for _ in range(64))
    chunk = lambda t, d: struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xffffffff)
    open(path, "wb").write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 64, 64, 8, 2, 0, 0, 0))
                           + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))
for i in (2, 4, 6, 8):
    png(f"{sys.argv[1]}/kurashi-test-{i}.png", (30 * i, 40, 255 - 25 * i))
PY
  for i in 1 3 5 7; do
    printf '<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"><circle cx="32" cy="32" r="28" fill="#%02x7050"/></svg>\n' $((30 * i)) \
      > "$th/scalable/apps/kurashi-test-$i.svg"
  done
  for i in 1 2 3 4 5 6 7 8 missing; do
    printf '[Desktop Entry]\nType=Application\nName=Kurashi Test %s\nExec=true\nIcon=kurashi-test-%s\n' "$i" "$i" > "$apps/kurashi-test-$i.desktop"
  done
}
if [[ " $PHASES " == *" icons "* ]]; then
  echo "== icons: icon_path from the daemon, the cold first open"
  export KURASHI_MORPH_DEBUG=1
  PRE_START=icon_fixture start_all sekai 'theme.icon_theme = "kurashi-test-icons"'
  unset KURASHI_MORPH_DEBUG
  TH=$XDG_DATA_HOME/icons/kurashi-test-icons
  # The first open of this shell: the frames the morph presented in its first 900 ms, and the longest gap between two.
  from=$(wc -l < "$R/qs.log")
  K act launcher.toggle >/dev/null
  sleep 2
  gaps=$(tail -n +"$((from + 1))" "$R/qs.log" | grep -o 'bar-morph frame +[0-9]* ms' | grep -o '[0-9]*' | awk 'NR>1{g=$1-p; if(g>m)m=g} {p=$1; n++} END{printf "%d %d", n, m}')
  read -r frames maxgap <<< "${gaps:-0 0}"
  gate=$(tail -n +"$((from + 1))" "$R/qs.log" | grep -o 'bar-morph gate [^ ]* +[0-9]* ms' | head -1)
  # (the budget is a quiet machine's: a busy one gets its load's share, and the line says which was asked)
  COLD_GAP_MS=$(( COLD_GAP_MS * $(tl_pace) / 100 ))
  check "$([ "$frames" -ge 5 ] && [ "$maxgap" -le "$COLD_GAP_MS" ] && echo 1 || echo 0)" "cold first open: $frames frames, the longest gap ${maxgap} ms (≤ $COLD_GAP_MS), ${gate:-no gate line}"
  grim -g "$CARD_GEOM" "$OUT/icons-cold.png"
  rows 'kurashi test' > "$R/icon-rows.json"
  check "$(python3 -I - "$R/icon-rows.json" "$TH" <<'PY'
import json, os, sys
rows = [json.loads(l) for l in open(sys.argv[1]) if l.strip()]
apps = {r["name"]: r for r in rows if r.get("kind") == "app"}
ok = len(apps) == 9
for i in range(1, 9):
    r = apps.get(f"Kurashi Test {i}", {})
    want = f"{sys.argv[2]}/" + (f"scalable/apps/kurashi-test-{i}.svg" if i % 2 else f"64x64/apps/kurashi-test-{i}.png")
    ok = ok and r.get("icon_path") == want and os.path.isfile(want)
m = apps.get("Kurashi Test missing", {})
ok = ok and "icon_path" in m and m["icon_path"] is None
print(1 if ok else 0)
PY
)" "app rows carry icon_path: svg from the scalable directory, png from 64 px, null for an icon no theme has"
  check "$(rows '' | python3 -I -c 'import json,sys; r=[json.loads(l) for l in sys.stdin if l.strip()]; a=[x for x in r if x.get("kind")=="app"]; print(1 if a and all("icon_path" in x for x in a) else 0)')" "every app row of the empty query carries icon_path"
  K act ui.close >/dev/null; sleep 1
  K act launcher.toggle >/dev/null; sleep 1
  for k in k u r a s h i space t e s t; do echo "$k" >&3; sleep 0.08; done
  WAIT=1.5 shot "icons-sekai"
  check "$(python3 -I - "$OUT/icons-sekai.png" <<'PY'
import struct, sys, zlib
# The fixture's icons are saturated colours the card never is: count such pixels in the shot.
data = open(sys.argv[1], "rb").read()
pos, idat, w, h, ct = 8, b"", 0, 0, 0
while pos < len(data):
    n, t = struct.unpack(">I4s", data[pos:pos + 8]); body = data[pos + 8:pos + 8 + n]; pos += 12 + n
    if t == b"IHDR": w, h, _, ct = struct.unpack(">IIBB", body[:10])
    elif t == b"IDAT": idat += body
bpp = 4 if ct == 6 else 3
raw, rows, prev = zlib.decompress(idat), [], bytearray(w * bpp)
for y in range(h):
    f, line = raw[y * (w * bpp + 1)], bytearray(raw[y * (w * bpp + 1) + 1:(y + 1) * (w * bpp + 1)])
    for x in range(len(line)):
        a = line[x - bpp] if x >= bpp else 0; b = prev[x]; c = prev[x - bpp] if x >= bpp else 0
        if f == 1: line[x] = (line[x] + a) & 255
        elif f == 2: line[x] = (line[x] + b) & 255
        elif f == 3: line[x] = (line[x] + (a + b) // 2) & 255
        elif f == 4:
            p = a + b - c; pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
            line[x] = (line[x] + (a if pa <= pb and pa <= pc else b if pb <= pc else c)) & 255
    rows.append(line); prev = line
vivid = sum(1 for line in rows for x in range(0, len(line), bpp) if max(line[x:x + 3]) - min(line[x:x + 3]) > 110)
print(1 if vivid > 2000 else 0)
PY
)" "the fixture icons are drawn in the launcher (screenshot icons-sekai)"
  K act ui.close >/dev/null; sleep 0.5
  # Row 387, I40: the Settings links in the `>` mode.
  check "$(rows '>' | grep -q '"id": "settings:keys"' && echo 1 || echo 0)" "> lists Shortcut settings (settings:keys)"
  # (the schema's page for the bars is `layout` since K71; the suite still asked for `bar`, B145; W102 named it "Bars and
  # layout")
  check "$(rows '>settings layout' | python3 -I -c 'import json,sys; print(1 if any(r.get("id") == "settings:layout" and r.get("name") == "Settings: Bars and layout" for r in map(json.loads, filter(str.strip, sys.stdin))) else 0)')" ">settings layout lists Settings: Bars and layout"
  check "$(rows '>' | grep -q '"id": "settings:layout"' && echo 0 || echo 1)" "an empty > lists no page rows"
  out=$(K act launcher.launch '{"id":"settings:nope"}' 2>&1) && st=0 || st=$?
  check "$([ "$st" != 0 ] && grep -qi 'page' <<<"$out" && echo 1 || echo 0)" "a link to a page Settings lacks is refused ($out)"
fi
# W67 (I424): the apps the daemon sees are these only (its XDG_DATA_DIRS is an empty folder), so `fi`, `fir` and `file`
# rank the same on every machine; the daemon's own reply (`rows`) is the oracle for every order.
resort_fixture() {
  local apps=$XDG_DATA_HOME/applications n
  mkdir -p "$apps" "$R/no-data-dirs"
  for n in "Files" "Firefox" "Fish Tank" "Fire Alarm" "Wifi Setup" "Finder" "Fiddle" "File Roller" "Profile Editor"; do
    printf '[Desktop Entry]\nType=Application\nName=%s\nExec=true\n' "$n" > "$apps/kurashi-resort-$(echo "$n" | tr 'A-Z ' 'a-z-').desktop"
  done
}
if [[ " $PHASES " == *" resort "* ]]; then
  echo "== resort: rows that stay keep their delegate, the selection its row"
  # The frontend's log from line $2: its replies (`launcher-rows {q, sel, keys}`) and its delegates (made / gone, serials).
  RS=$R/resort.py
  cat > "$RS" <<'PY'
import json, re, sys
log, start, cmd = sys.argv[1], int(sys.argv[2]), sys.argv[3]
rows, alive = [], {}
for l in open(log, errors="replace").read().splitlines()[start:]:
    m = re.search(r"launcher-rows (\{.*\})\s*$", l)
    if m:
        rows.append(json.loads(m.group(1)))
        continue
    m = re.search(r"launcher-row (made|gone) (\d+) (.*?)\s*$", l)
    if m:
        if m.group(1) == "made": alive[int(m.group(2))] = m.group(3)
        else: alive.pop(int(m.group(2)), None)
if cmd == "last":
    sys.exit(0 if rows and rows[-1]["q"] == sys.argv[4] else 1)
by = {}
for s, k in alive.items(): by.setdefault(k, []).append(s)
print(json.dumps({"last": rows[-1] if rows else None, "alive": by, "replies": len(rows)}))
PY
  # The daemon's rows for a query, keyed as Launcher.qml keys them (`keyOf`, repeats counted).
  dkeys() {
    rows "$1" | python3 -I -c '
import json, sys
seen, out = {}, []
for l in sys.stdin:
    if not l.strip(): continue
    r = json.loads(l); kind = r.get("kind") or ""
    k = kind if kind in ("calc", "web") else (kind + ":" + r["id"] if r.get("id") else kind + ":" + (r.get("name") or "") + "\x1f" + (r.get("generic") or "") + "\x1f" + (r.get("group") or ""))
    n = seen.get(k, 0); seen[k] = n + 1
    out.append(k + ("#%d" % n if n else ""))
print(json.dumps(out))'
  }
  wait_rows() { # wait_rows <from line> <query>: until the frontend has shown the reply to <query>
    for _ in $(seq 80); do python3 -I "$RS" "$R/qs.log" "$1" last "$2" && return 0; sleep 0.1; done; return 1
  }
  export KURASHI_LAUNCHER_LOG=1
  DAEMON_DATA_DIRS=$R/no-data-dirs PRE_START=resort_fixture start_all sekai 'theme.motion.profile = "none"'
  unset KURASHI_LAUNCHER_LOG
  from=$(wc -l < "$R/qs.log")
  K act launcher.toggle >/dev/null
  wait_rows "$from" "" || true
  kp f i
  check "$(wait_rows "$from" fi && echo 1 || echo 0)" "resort: the reply to fi is shown"
  kp down down
  sleep 0.5
  python3 -I "$RS" "$R/qs.log" "$from" state > "$R/resort-fi.json"
  kp r
  check "$(wait_rows "$from" fir && echo 1 || echo 0)" "resort: the reply to fir is shown"
  sleep 0.5
  python3 -I "$RS" "$R/qs.log" "$from" state > "$R/resort-fir.json"
  dkeys fi > "$R/resort-fi-daemon.json"
  dkeys fir > "$R/resort-fir-daemon.json"
  python3 -I - "$R" > "$R/resort-checks.txt" <<'PY'
import json, sys
R = sys.argv[1]
a, b = (json.load(open(f"{R}/resort-{q}.json")) for q in ("fi", "fir"))
da, db = (json.load(open(f"{R}/resort-{q}-daemon.json")) for q in ("fi", "fir"))
ka, kb = a["last"]["keys"], b["last"]["keys"]
# (only the rows on screen have delegates, cacheBuffer 0: the list's first 7)
shared = [k for k in ka if k in kb]
seen = [k for k in shared if ka.index(k) < 7 and kb.index(k) < 7]
moved = [k for k in shared if ka.index(k) != kb.index(k)]
picked = ka[ka.index(a["last"]["sel"]) + 2] if a["last"]["sel"] in ka and ka.index(a["last"]["sel"]) + 2 < len(ka) else ""
def out(ok, label): print(("1 " if ok else "0 ") + label)
out(ka == da and kb == db, f"fi and fir show the daemon's order (fi {len(ka)} rows, fir {len(kb)})")
out(len(moved) > 0 and picked in moved, f"the fixture re-sorts: {len(moved)} of {len(shared)} shared rows move, the picked one ({picked}) among them")
out(len(seen) > 0 and all(len(a["alive"].get(k, [])) == 1 and a["alive"].get(k) == b["alive"].get(k) for k in seen),
    "every row shown in both lists kept its delegate: " + ", ".join(f"{k.split(':')[-1]} #{(a['alive'].get(k) or ['?'])[0]} {ka.index(k)}→{kb.index(k)}" for k in seen))
out(sorted(k for k, s in b["alive"].items() for _ in s) == sorted(kb[:7]), "no other delegate is alive after fir")
out(a["last"]["sel"] == ka[0], f"before a choice the best hit is selected ({a['last']['sel']})")
out(b["last"]["sel"] == (picked if picked in kb else kb[0]), f"the selection followed its row ({b['last']['sel']}, picked {picked})")
PY
  while read -r ok label; do check "$ok" "resort: $label"; done < "$R/resort-checks.txt"
  # Motion on (the style's own profile): a burst of 8 keystrokes, 30 ms apart, two of them Backspace.
  printf 'theme.style = "sekai"\nlauncher.place = "island"\n' > "$XDG_CONFIG_HOME/kurashi/config.toml"
  for _ in $(seq 50); do [ "$(K sub theme --count 0 --json | jq -r '.data.tokens["motion.spring.on"]')" = true ] && break; sleep 0.1; done
  check "$([ "$(K sub theme --count 0 --json | jq -r '.data.tokens["motion.spring.on"]')" = true ] && echo 1 || echo 0)" "resort: motion is on for the burst"
  K act ui.close >/dev/null; sleep 1
  from=$(wc -l < "$R/qs.log")
  K act launcher.toggle >/dev/null
  wait_rows "$from" "" || true
  sleep 0.6
  for k in f i r e backspace backspace l e; do echo "$k" >&3; sleep 0.03; done
  check "$(wait_rows "$from" file && echo 1 || echo 0)" "resort: the burst ends on the reply to file"
  sleep 1.2
  python3 -I "$RS" "$R/qs.log" "$from" state > "$R/resort-burst.json"
  dkeys file > "$R/resort-burst-daemon.json"
  check "$(python3 -I - "$R" <<'PY'
import json, sys
R = sys.argv[1]
s, d = json.load(open(f"{R}/resort-burst.json")), json.load(open(f"{R}/resort-burst-daemon.json"))
keys = s["last"]["keys"]
alive = sorted(k for k, v in s["alive"].items() for _ in v)
print(1 if keys == d and alive == sorted(d[:7]) and len(d) > 0 and s["last"]["sel"] == d[0] else 0)
PY
)" "resort: after the burst the list is the daemon's for file ($(jq -c '.last.keys | map(split(":")[-1])' "$R/resort-burst.json")), no stale or doubled delegate, the best hit selected"
  K act ui.close >/dev/null; sleep 0.5
fi
stop_keys
stop_shell
stop_daemon

if grep -Eq 'ReferenceError|TypeError|binding loop|is not a function|is not defined|is not a type' "$R/qs.log" 2>/dev/null; then
  echo "QML errors in qs.log: $(grep -E 'ReferenceError|TypeError|binding loop|is not a function|is not defined|is not a type' "$R/qs.log" | head -5)" >&2
  FAILS=$((FAILS + 1))
fi
if grep -Ei 'Launcher.qml|ClipRow.qml|KeyRow.qml' "$R/qs.log" 2>/dev/null | grep -Eiq 'warn|error'; then
  echo "QML warnings from the launcher: $(grep -Ei 'Launcher.qml|ClipRow.qml|KeyRow.qml' "$R/qs.log" | head -5)" >&2
  FAILS=$((FAILS + 1))
fi
if grep -q panicked "$R/kurashid.log" 2>/dev/null; then
  echo "kurashid panicked (see $R/kurashid.log)" >&2
  FAILS=$((FAILS + 1))
fi
echo "checks: $((CHECKS - FAILS < 0 ? 0 : CHECKS - FAILS)) of $CHECKS"
[ "$FAILS" -eq 0 ] || fail "$FAILS failure(s); logs in $R, screenshots in $OUT"
echo "ok: screenshots in $OUT"
