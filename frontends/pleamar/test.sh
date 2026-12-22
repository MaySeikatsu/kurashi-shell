#!/usr/bin/env bash
# This frontend's suite, on a nested niri nobody sees: every surface comes, rests at 0 commits, goes, and leaves the bar
# at 0 commits. Two rounds: kurashi-mock for the shell's own surfaces, the real kurashid for the bundled mods' cards.
#
#   test.sh [mock|mods]      one round, else both. Run in the shell's `nix develop`; built before:
#   KURASHI_PLEAMAR (the bridge, default $CARGO_TARGET_DIR/debug/kurashi-pleamar), KURASHI_PLEAMAR_BIN (pleamar, default
#   the flake's: `nix build .#pleamar`), KURASHI_BIN_DIR (the daemon's binaries).
#   PLEAMAR_SHOTS=<dir>      keeps a picture of every surface there
#   KURASHI_SHOWCASE=<dir>   the same with the showcase's scene
set -uo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
export KURASHI_NIRI_SB_NAME=${KURASHI_NIRI_SB_NAME:-pleamar-test-$$}
R=/tmp/kurashi-sb-$KURASHI_NIRI_SB_NAME
export KURASHI_NIRI_SB_OUT=${KURASHI_NIRI_SB_OUT:-/tmp/kurashi-niri-sb-out-$KURASHI_NIRI_SB_NAME}
OUT=$KURASHI_NIRI_SB_OUT
CFG=$(mktemp -d)
good=0 bad=0
if [ -z "${KURASHI_PLEAMAR_BIN:-}" ]; then
  KURASHI_PLEAMAR_BIN=$(nix build --no-link --print-out-paths "$HERE#pleamar")/bin/pleamar || exit 1
  export KURASHI_PLEAMAR_BIN
fi

sb() { "$HERE/tools/sandbox.sh" "$@" 2>&1; }
trap 'sb stop >/dev/null; rm -rf "$CFG" "$R" "$OUT"' EXIT
ok() { good=$((good + 1)); echo "ok   $1"; }
fail() { bad=$((bad + 1)); echo "FAIL $1"; }
act() { sb act act "$@" >/dev/null; }
doc() { act mock.doc "{\"doc\":\"$1\",\"patch\":$2}"; }

# A layer as `<surface>:<keyboard>`. pleamar keeps an empty layer once its surface was open, so what has the keyboard is
# told by that, and what never has it by the picture.
layers() { sb niri --json layers | python3 -I -c 'import json, sys
print(" ".join("%s:%s" % (l["namespace"], l["keyboard_interactivity"]) for l in json.load(sys.stdin)))'; }
there() { case " $(layers) " in *" $1"*) return 0 ;; esac; return 1; }
gone() { ! there "$1"; }
picture() { sb shot "${1:-now}" "${REGION:-0,0 1920x1080}" 1 >/dev/null; sha256sum < "$OUT/shots/${1:-now}.png"; }
same() { [ "$(picture)" = "$1" ]; }
# until_ <seconds> <command…>
until_() { local end=$(($(date +%s) + $1)); shift
  until "$@"; do [ "$(date +%s)" -lt "$end" ] || return 1; sleep 0.1; done; }

commits() { grep -c 'wl_surface.*commit()' "$R/qs.log" "$R/settings.log" 2>/dev/null | awk -F: '{n += $2} END {print n + 0}'; }
# Rest: a window of 2 s without a commit, within 12 s (what still moves may finish).
rest() {
  local end=$(($(date +%s) + 12)) a b
  while [ "$(date +%s)" -lt "$end" ]; do
    a=$(commits); sleep 2; b=$(commits)
    [ "$a" = "$b" ] && return 0
  done
  return 1
}
# The logic's errors, which it goes on after.
wrong() { grep -a "^luau   ·" "$R/qs.log" "$R/settings.log" 2>/dev/null | grep -v "bridge kurashi-pleamar:"; }
seen=0
clean() {
  local n
  n=$(wrong | wc -l)
  [ "$n" = "$seen" ] && return
  fail "$1: errors in the logic"
  wrong | tail -n $((n - seen)) | head -4
  seen=$n
}
keep() { [ -z "${PLEAMAR_SHOTS:-}" ] || { mkdir -p "$PLEAMAR_SHOTS"; REGION= picture "$1" >/dev/null; cp "$OUT/shots/$1.png" "$PLEAMAR_SHOTS/"; }; }

# surface <name> <surface[:keyboard]> <open command> -- <close command>
surface() {
  local name=$1 layer=$2 open=() close=() before=
  shift 2
  while [ "$1" != -- ]; do open+=("$1"); shift; done
  shift
  close=("$@")
  case $layer in *:*) ;; *) before=$(picture) ;; esac
  "${open[@]}"
  if ! until_ 5 there "$layer"; then fail "$name: no $layer"; "${close[@]}"; clean "$name"; return; fi
  if rest; then ok "$name comes and rests"; else fail "$name: it keeps drawing"; fi
  keep "$name"
  "${close[@]}"
  if if [ -n "$before" ]; then until_ 8 same "$before"; else until_ 5 gone "$layer"; fi && rest; then ok "$name goes"
  else fail "$name: it stays, or the bar draws on"; fi
  clean "$name"
}
panel() { surface "$1" kurashi-stage:Exclusive act "$2" "${3:-{\}}" -- act ui.close; }

export KURASHI_PLEAMAR_ENV="WAYLAND_DEBUG=1${KURASHI_SHOWCASE:+ KURASHI_SHOWCASE=$KURASHI_SHOWCASE}"
mock() {
  printf '[theme]\n' > "$CFG/mock.toml"
  KURASHI_PLEAMAR_MOCK=1 KURASHI_MOCK_ARGS='--outputs winit --fixed-time 09:41' sb start "$CFG/mock.toml" >/dev/null
  sb move 600 700 >/dev/null
  if until_ 20 there kurashi: && rest; then ok "the bar comes and rests"; else fail "no bar at rest"; return; fi
  panel quick quick.toggle
  panel island island.expand
  panel session session.menu
  surface launcher kurashi-seek:Exclusive act launcher.toggle -- act launcher.toggle
  REGION="1400,200 500x800" surface sidebar kurashi-side_right act sidebar.open '{"side":"right"}' -- act sidebar.close '{"side":"right"}'
  REGION="700,40 520x200" surface toast kurashi-toasts act mock.notify '{"summary":"Tea","body":"It is ready","timeout_ms":60000}' -- dismiss
  locked
}
dismiss() { local id; id=$(sb act sub svc.notifications --count 0 | python3 -I -c 'import json, sys
d = json.loads(sys.stdin.readline())["data"]
print(d["toasts"][0])')
  act notify.dismiss "{\"id\":$id}"; }

# The session lock is no layer: the protocol's own answers in the log.
locked() {
  doc runtime.lock '{"locked":true}'
  if until_ 5 grep -aq 'ext_session_lock_v1.*locked()' "$R/qs.log" && rest; then ok "the lock holds and rests"; else fail "no session lock at rest"; fi
  keep lock
  doc runtime.lock '{"locked":false}'
  if until_ 5 grep -aq 'ext_session_lock_v1.*unlock_and_destroy()' "$R/qs.log" && rest; then ok "the lock ends"; else fail "the lock stays"; fi
  clean lock
}

MODS="ai anki automations handwriting health screentime sessions tasks terminal timer voice wallpaper weather webdock"
mods() {
  # (sysmon and lyrics tick while they are seen: at rest nothing may)
  {
    echo '[mods]'
    echo "enabled = [$(printf '"%s",' $MODS calendar)]" | sed 's/,]/]/'
    echo '[idle]'; echo 'enabled = false'
    echo '[dock]'; echo 'enabled = true'; echo 'visibility = "always"'
    echo '[desktop]'; echo 'enabled = true'
    echo 'left = ["calendar", "mod:timer:timer", "mod:tasks:tasks"]'
    echo 'right = ["clock", "mod:calendar:agenda", "mod:screentime:screentime"]'
  } > "$CFG/mods.toml"
  sb start "$CFG/mods.toml" >/dev/null
  seen=0
  sb move 600 700 >/dev/null
  if until_ 20 there kurashi: && until_ 20 there kurashi-shelf && until_ 20 there kurashi-desk && { rest || rest; }; then
    ok "bar, dock and desk with every mod come and rest"
  else fail "no bar, dock and desk at rest"; return; fi
  clean "the desk"
  local id
  for id in $MODS; do panel "$id" mod.panel.open "{\"id\":\"$id\",\"panel\":\"$id\"}"; done
  # (the minute may turn meanwhile: only where it stands is looked at)
  REGION="600,780 720x220" surface osd kurashi-show_osd act osd.show '{"label":"Volume","kind":"volume","value":0.4,"icon":"volume_up"}' -- true
  if act settings.open && until_ 15 settings; then
    if rest; then ok "Settings comes and rests"; else fail "Settings keeps drawing"; fi
    keep settings
  else fail "no Settings"; fi
  clean Settings
}
settings() { sb niri --json windows | grep -q kurashi-settings; }

case "${1:-all}" in
mock) mock ;;
mods) mods ;;
all) mock; sb stop >/dev/null; mods ;;
*) sed -n '2,9p' "$0"; exit 2 ;;
esac
echo "pleamar: $good ok, $bad failed"
[ "$bad" = 0 ]
