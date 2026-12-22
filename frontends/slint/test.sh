#!/usr/bin/env bash
# This frontend's suite, on a nested niri nobody sees: every surface comes, rests at 0 commits, goes, and leaves the bar
# at 0 commits. Two rounds: kurashi-mock for the shell's own surfaces, the real kurashid for the bundled mods' cards.
#
#   test.sh [mock|mods|still]  one round, else all (`still`: reduced motion on paper, with the showcase). Run in the shell's `nix develop`; the binaries are built before:
#   KURASHI_SLINT_BIN (this frontend, default $CARGO_TARGET_DIR/debug/kurashi-slint), KURASHI_BIN_DIR (the daemon's).
#   SLINT_SHOTS=<dir>         keeps a picture of every surface there
#   KURASHI_SLINT_SHOWCASE=1  the same with the showcase on
set -uo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
export KURASHI_NIRI_SB_NAME=${KURASHI_NIRI_SB_NAME:-slint-test-$$}
R=/tmp/kurashi-sb-$KURASHI_NIRI_SB_NAME
OUT=${KURASHI_NIRI_SB_OUT:-/tmp/kurashi-niri-sb-out-$KURASHI_NIRI_SB_NAME}
export KURASHI_NIRI_SB_OUT=$OUT KURASHI_SLINT_DEBUG=1
CFG=$(mktemp -d)
good=0 bad=0

sb() { "$HERE/tools/sandbox.sh" "$@" 2>&1; }
# (the shared stop can miss a process with a large environment: `grep -q` ends its pipe early, which pipefail takes for a no)
halt() {
  sb stop >/dev/null
  local p
  for p in /proc/[0-9]*; do
    if grep -qzx "XDG_RUNTIME_DIR=$R" "$p/environ" 2>/dev/null; then kill "${p#/proc/}" 2>/dev/null; fi
  done
  sleep 1
}
trap 'halt; rm -rf "$CFG" "$R" "$OUT"' EXIT
ok() { good=$((good + 1)); echo "ok   $1"; }
fail() { bad=$((bad + 1)); echo "FAIL $1"; }
theme() {
  echo '[theme]'
  [ -z "${KURASHI_SLINT_SHOWCASE:-}" ] || printf 'look = "shinbun"\n[theme.colors]\npalette = "shinbun"\nscheme = "light"\n'
}
act() { sb act act "$@" >/dev/null; }
doc() { act mock.doc "{\"doc\":\"$1\",\"patch\":$2}"; }

layers() { sb niri --json layers | python3 -I -c 'import json, sys
print(" ".join(sorted(l["namespace"] for l in json.load(sys.stdin) if l["namespace"].startswith("kurashi"))))'; }
has() { case " $(layers) " in *" $1 "*) return 0 ;; esac; return 1; }
hasnt() { ! has "$1"; }
# until <seconds> <command…>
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
# Whether the last window of a name has shown more than the few clear pixels of a blank one.
drawn() {
  awk -v ns="\"$1\"" '
    index($0, "get_layer_surface") && index($0, ns) { match($0, /wl_surface#[0-9]+/); id = substr($0, RSTART, RLENGTH); most = 0; next }
    id != "" && index($0, "-> " id ".damage_buffer(") { split($0, p, /[(,)]/); a = p[4] * p[5]; if (a > most) most = a }
    END { exit !(most > 600) }' "$R/qs.log"
}
alive() { [ -z "$(grep -a "panicked at" "$R/qs.log" "$R/settings.log" 2>/dev/null)" ]; }

# surface <name> <namespace> <open command> -- <close command>
surface() {
  local name=$1 ns=$2 open=() close=()
  shift 2
  while [ "$1" != -- ]; do open+=("$1"); shift; done
  shift
  close=("$@")
  "${open[@]}"
  if ! until_ 5 has "$ns"; then fail "$name: no $ns"; "${close[@]}"; return; fi
  if rest; then ok "$name comes and rests"; else fail "$name: it keeps drawing"; fi
  if drawn "$ns"; then ok "$name is drawn"; else fail "$name: its window stays blank"; fi
  [ -z "${SLINT_SHOTS:-}" ] || { mkdir -p "$SLINT_SHOTS"; sb shot "$name" "0,0 1920x1080" 1 >/dev/null; cp "$OUT/shots/$name.png" "$SLINT_SHOTS/"; }
  "${close[@]}"
  if until_ 5 hasnt "$ns" && rest; then ok "$name goes"; else fail "$name: $ns stays, or the bar draws on"; fi
  alive || { fail "$name: a panic"; grep -a -A3 "panicked at" "$R/qs.log" | head -5; }
}
panel() { surface "$1" kurashi-stage act "$2" "${3:-{\}}" -- act ui.close; }

mock() {
  theme > "$CFG/mock.toml"
  KURASHI_SLINT_MOCK=1 KURASHI_MOCK_ARGS='--outputs winit --fixed-time 09:41' sb start "$CFG/mock.toml" >/dev/null
  sb move 600 700 >/dev/null
  # (long: in a new home fontconfig reads every font first)
  if until_ 60 has kurashi-bar && rest; then ok "the bar comes and rests"; else fail "no bar at rest"; return; fi
  # A card opened by a press on the bar: the pointer never enters the card's window.
  sb move 1860 16 >/dev/null
  if has kurashi-desk-catch; then ok "the desktop takes its right click"; else fail "no kurashi-desk-catch"; fi
  panel quick quick.toggle
  panel island island.expand
  panel session session.menu
  surface launcher kurashi-launcher act launcher.toggle -- act launcher.toggle
  surface sidebar kurashi-sidebar act sidebar.open '{"side":"right"}' -- act sidebar.close '{"side":"right"}'
  surface toast kurashi-toasts act mock.notify '{"summary":"Tea","body":"It is ready","timeout_ms":60000}' -- dismiss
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
  [ -z "${SLINT_SHOTS:-}" ] || { sb shot lock "0,0 1920x1080" 1 >/dev/null; cp "$OUT/shots/lock.png" "$SLINT_SHOTS/"; }
  doc runtime.lock '{"locked":false}'
  if until_ 5 grep -aq 'ext_session_lock_v1.*unlock_and_destroy()' "$R/qs.log" && rest; then ok "the lock ends"; else fail "the lock stays"; fi
}

MODS="ai anki automations handwriting health screentime sessions tasks terminal timer voice wallpaper weather webdock"
mods() {
  # (sysmon and lyrics tick while they are seen: at rest nothing may)
  {
    echo '[mods]'
    echo "enabled = [$(printf '"%s",' $MODS calendar pointer ${KURASHI_SLINT_SHOWCASE:+shinbun})]" | sed 's/,]/]/'
    echo '[idle]'; echo 'enabled = false'
    echo '[dock]'; echo 'enabled = true'; echo 'visibility = "always"'
    echo '[desktop]'; echo 'enabled = true'
    echo 'left = ["calendar", "mod:timer:timer", "mod:tasks:tasks"]'
    echo 'right = ["clock", "mod:calendar:agenda", "mod:screentime:screentime"]'
    theme
  } > "$CFG/mods.toml"
  KURASHI_SLINT_RELAY=1 sb start "$CFG/mods.toml" >/dev/null
  sb move 600 700 >/dev/null
  if until_ 60 has kurashi-bar && until_ 5 has kurashi-dock && until_ 5 has kurashi-desktop && rest; then
    ok "bar, dock and desk with every mod come and rest"
  else fail "no bar, dock and desk at rest"; return; fi
  local id
  for id in $MODS; do panel "$id" mod.panel.open "{\"id\":\"$id\",\"panel\":\"$id\"}"; done
  pointer
  relayed svc.ambient '{"available":true,"current":{"by":"timer:t","mod":"timer","role":"accent","label":"Tea","value":0.4},"others":[]}'
  if rest; then ok "an ambient claim rests"; else fail "an ambient claim keeps drawing"; fi
  # (it shows itself for 3 s: long enough to be seen at rest)
  surface osd kurashi-osd osd -- true
  if act settings.open && until_ 15 settings; then
    if rest; then ok "Settings comes and rests"; else fail "Settings keeps drawing"; fi
    [ -z "${SLINT_SHOTS:-}" ] || { sb shot settings "0,0 1920x1080" 1 >/dev/null; cp "$OUT/shots/settings.png" "$SLINT_SHOTS/"; }
  else fail "no Settings"; fi
}
# Reduced motion on paper: a card is there at once, and nothing turns over. (A fade would be eight frames and more.)
# The setting is heard of after the look it belongs to, as can happen at a start.
still() {
  { cat "$HERE/showcase/config/config.toml"; printf '\n[a11y]\nreduce_motion = true\n'; } > "$CFG/still.toml"
  KURASHI_SLINT_RELAY=1 sb start "$CFG/still.toml" >/dev/null
  sb move 600 700 >/dev/null
  if ! until_ 60 has kurashi-bar || ! rest; then fail "no bar at rest on paper"; return; fi
  relayed config "$(document config False)"
  sleep 1
  relayed theme "$(document theme False)"
  rest
  relayed config "$(document config True)"
  rest
  local a n least=99
  for _ in 1 2 3; do  # (the least: a minute that turns over draws too)
    a=$(commits); act quick.toggle; until_ 5 has kurashi-stage; rest; n=$(($(commits) - a))
    [ "$n" -ge "$least" ] || least=$n
    act ui.close; until_ 5 hasnt kurashi-stage; rest
  done
  if [ "$least" -le 5 ]; then ok "a card comes in a cut with reduced motion ($least frames)"
  else fail "with reduced motion a card takes $least frames"; fi
}
# document <name> <True|False>: what the daemon says, with reduced motion as asked
document() {
  sb act sub "$1" --count 0 | python3 -I -c 'import json, sys
data = json.loads(next(l for l in sys.stdin if l.startswith("{")))["data"]
row = data.get("values", {}).get("a11y.reduce_motion")
if row: row["value"] = sys.argv[1] == "True"
print(json.dumps(data))' "$2"
}
relayed() { echo "$2" > "$R/relay/.new"; mv "$R/relay/.new" "$R/relay/$1.json"; }
# The decoration's window is there while the pointer moves, and goes by itself.
pointer() {
  local i
  for i in $(seq 40); do relayed svc.pointer "{\"available\":true,\"output\":\"winit\",\"x\":$((400 + i * 9)),\"y\":600}"; sleep 0.08; done &
  if [ -n "${KURASHI_SLINT_SHOWCASE:-}" ]; then  # (a look without motion has no trail)
    if until_ 3 has kurashi-pointer; then fail "a trail in a look without motion"; else ok "no trail in a look without motion"; fi
  elif until_ 3 has kurashi-pointer; then ok "the pointer's trail comes"; else fail "no kurashi-pointer"; fi
  wait $!
  if until_ 5 hasnt kurashi-pointer && rest; then ok "the pointer's trail goes"; else fail "kurashi-pointer stays"; fi
}
osd() { echo '{"seq":7,"kind":"volume","value":0.4,"icon":"volume_up","timeout_ms":3000}' > "$R/relay/runtime.osd.json"; }
settings() { sb niri --json windows | grep -q kurashi; }

case "${1:-all}" in
mock) mock ;;
mods) mods ;;
still) still ;;
all)
  mock
  halt
  mods
  [ -z "${KURASHI_SLINT_SHOWCASE:-}" ] || { halt; still; }
  ;;
*) sed -n '2,8p' "$0"; exit 2 ;;
esac
echo "slint: $good ok, $bad failed"
[ "$bad" = 0 ]
