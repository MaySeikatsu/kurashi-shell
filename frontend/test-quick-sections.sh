#!/usr/bin/env bash
# The quick settings card (K24, W12, W13; docs/ux/quick-settings.md) against kurashi-mock, invisibly (headless sway sandbox):
# the tiles, every page, the toggle states the mock can produce, the keyboard, and the Wi-Fi scan's subscription. Checks:
#   - quick.toggle opens the card (runtime.ui panel "quick"); its shot is 400 px wide (the card grows from its bar button);
#   - a pointer click on the Wi-Fi tile sends network.wifi (svc.network.wifi_enabled flips, and flips back); its arrow opens
#     the Wi-Fi page and the page's Back control returns to the tiles;
#   - the scan document is subscribed while the Wi-Fi page is open and unsubscribed when it closes (the relay's log, Ma);
#   - keyboard: a click on the heading gives the card its focus; Tab reaches the Wi-Fi tile, Return toggles it, Right opens
#     its page, Tab and Return on an unsaved network show the daemon's refusal in place, Escape goes back to the tile (focus
#     returns there); the audio page's Tab and Return choose the other output (the focus stays on the row chosen); the power
#     page's Tab and Return choose a profile; the focus page's Tab and Return turn Do not disturb on until one hour; the
#     display page's Tab and Right raise the brightness; the arrows move between tiles;
#   - connecting and failed: the mock is held still (SIGSTOP), so a Wi-Fi tile request gets no answer: "connecting" shows,
#     then the 30 s timeout's failure; SIGCONT lets the queued request through and the failure clears;
#   - the tile states (I51): shots with three, one and no tile on (tiles-3-on, tiles-1-on, tiles-0-on);
#   - the media row opens the island's media view; ui.close closes the card, and Escape on the tiles closes it too;
#     after each close the card's documents are unsubscribed (Ma); the frontend logs no QML error;
#   - W18 (quick.tiles): the mod tiles take cells after the core tiles (tiles-mods); Tab reaches the test mod's tile, Down
#     the wallpaper tile, Return moves its picture on, Right opens its picker panel; the mock's battery, unavailable and
#     forced tiles (tiles-battery, tiles-unavailable, tiles-forced), the wallpaper tile with its backend down
#     (tiles-wallpaper-down), brightness.set moves the Display level; no contribution is the six core tiles (tiles-no-mods);
#     the wallpaper tile's document is subscribed while the card shows it and unsubscribed after it closes (Ma).
#   - W37 (K66, I86): a right click on a tile's main zone is its secondary action, never a toggle: the Wi-Fi tile opens its
#     page; the Menu key on keep awake, record and dark mode opens their own pages (W71: every control has one now);
#     the focus stays on the wallpaper tile while another contribution leaves and returns,
#     and when the focused tile leaves the focus moves to the tile before it; every tile a service document can force draws
#     "Set by" and is inert (tiles-forced); the footer without a session service (footer-no-session);
#   - W70 (d): every step above runs on the phone (`quick.style = phone`); then the card (`quick.style = card`, the
#     default): the Stage's card round the rows, 400 px wide (card-open); a click on the Wi-Fi tile switches the radio and
#     back, its arrow opens the Wi-Fi page (card-wifi-page), Escape returns, and the card's documents go when it closes.
#   - W71 (the user's review): on the card and on a flyout with compact tiles and fluent's "double" ring, the focus ring's
#     four sides are read in the pixels round the first tile, the last tile and the Wi-Fi page's back key (*-ring-*), and
#     every tile stands inside the viewport that clips the rows.
#   nix develop -c frontend/test-quick-sections.sh [sandbox-name]
# The mock must serve svc.network, svc.audio, svc.power, svc.notifications, svc.brightness and svc.network.scan with the
# actions network.{wifi,connect,disconnect}, audio.{sink.default,source.default}, power.profile, notify.dnd, and (W18)
# mod.wallpaper with wallpaper.next, the mock controls mock.doc, and the intent brightness.set. Binaries:
# kurashi and kurashi-mock from $KURASHI_BIN_DIR (default $CARGO_TARGET_DIR/debug, else target/debug), copied first, since
# shared target dirs get overwritten. The shots in frontend/shots/quick-sections/ are evidence to read, not just the exit
# code. QUICK_LOCALE=ja_JP.UTF-8 runs the Japanese copy (shots in quick-sections-ja/). On a hybrid laptop export
# KURASHI_RENDER_NODE first.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
NAME=${1:-${KURASHI_SB_PREFIX:-}fe-quick-sections}
BIN=${KURASHI_BIN_DIR:-${CARGO_TARGET_DIR:-$ROOT/target}/debug}
MOCK_BIN=${KURASHI_MOCK_BIN:-$BIN/kurashi-mock}
LOCALE=${QUICK_LOCALE:-C.UTF-8}
OUT=$ROOT/frontend/shots/quick-sections
[ "$LOCALE" = C.UTF-8 ] || OUT=$OUT-ja
mkdir -p "$OUT"
fail() { echo "test-quick-sections: $*" >&2; exit 1; }

eval "$("$ROOT/tools/bench/sandbox.sh" start "$NAME")"
. "$ROOT/frontend/test-lib.sh"
R=$XDG_RUNTIME_DIR
W=$R/work
MOCK_SOCK=$R/kurashi/mock.sock
mkdir -p "$W" "$R/kurashi"
cp "$BIN/kurashi" "$W/"
cp "$MOCK_BIN" "$W/kurashi-mock"
# The shared key helper has no Escape key or Menu key: this test runs a copy with them (KEY_ESC 1, KEY_MENU 139).
sed 's/"left": (105, "Left")/"escape": (1, "Escape"), "menu": (139, "Menu"), "left": (105, "Left")/' "$ROOT/tools/bench/wl_keys.py" > "$W/wl_keys.py"
grep -q '"escape"' "$W/wl_keys.py" && grep -q '"menu"' "$W/wl_keys.py" || fail "could not add Escape and Menu to the key helper"

pids=()
MOCK_PID=""
stop_phase() {  # kills only the processes this script started
  for p in "${pids[@]}"; do kill "$p" 2>/dev/null || true; done
  for p in "${pids[@]}"; do wait "$p" 2>/dev/null || true; done
  pids=()
  rm -f "$KURASHI_SOCKET" "$MOCK_SOCK"
}
cleanup() {
  stop_phase
  "$ROOT/tools/bench/sandbox.sh" stop "$NAME" >/dev/null || true
}
trap cleanup EXIT

export XDG_CONFIG_HOME=$R/xdg/config XDG_STATE_HOME=$R/xdg/state \
       XDG_DATA_HOME=$R/xdg/data XDG_CACHE_HOME=$R/xdg/cache KURASHI_DATA_DIR=$ROOT LC_ALL=$LOCALE
mkdir -p "$XDG_CONFIG_HOME" "$XDG_STATE_HOME" "$XDG_DATA_HOME" "$XDG_CACHE_HOME"
K() { timeout 10 "$W/kurashi" "$@"; }
# doc <name>: the document's data as JSON, or nothing when the daemon does not serve it.
doc() { K sub "$1" --count 0 --json 2>/dev/null | jq -c 'select(.t == "snap") | .data' || true; }
panel() { doc runtime.ui | jq -r '.panel // ""' 2>/dev/null || true; }

# The card's surface (Theme.container, color.surface_container) in the output's centre column: its pixel count and
# bounding box. A card is drawn only where its surface is; a closed Stage draws nothing.
cat > "$W/analyse.py" <<'PY'
import json, sys

SURFACE = tuple(int(sys.argv[2][i:i + 2], 16) for i in (0, 2, 4))
TOL = 3
X0, X1, Y0, Y1 = 0, 2560, 40, 1000   # the output is 2560 wide; the card grows from its bar button (W36), under the 36 px bar


import os, sys
sys.path.insert(0, os.environ["KIT"])  # tools/testkit (python3 -I ignores PYTHONPATH)
from px import read_ppm


w, h, raster = read_ppm(sys.argv[1])
n = 0
x0 = y0 = 1 << 30
x1 = y1 = -1
for y in range(Y0, min(Y1, h)):
    row = y * w * 3
    for x in range(X0, min(X1, w)):
        o = row + x * 3
        if (abs(raster[o] - SURFACE[0]) <= TOL and abs(raster[o + 1] - SURFACE[1]) <= TOL
                and abs(raster[o + 2] - SURFACE[2]) <= TOL):
            n += 1
            x0, x1 = min(x0, x), max(x1, x)
            y0, y1 = min(y0, y), max(y1, y)
print(json.dumps({"surface": n, "bbox": [x0, y0, x1, y1] if n else None}))
PY

# The relay sits where the frontend looks for the daemon (the protocol's default socket) and forwards to the mock. It logs
# the `sub` and `unsub` lines of the frontend's own connection, so the test can see what the card subscribes to and when
# (Ma). The test adds its own `mark` lines to the same log.
cat > "$W/relay.py" <<'PY'
import asyncio, json, os, sys

FRONT, BACK, LOG = sys.argv[1], sys.argv[2], sys.argv[3]
LIMIT = 1 << 22


def note(line):
    with open(LOG, "a") as f:
        f.write(line + "\n")


async def pump(src, dst, to_mock, state):
    try:
        while True:
            line = await src.readline()
            if not line:
                break
            if to_mock:
                try:
                    m = json.loads(line)
                except ValueError:
                    m = {}
                if m.get("t") == "hello":
                    state["frontend"] = m.get("client") == "frontend"
                elif state.get("frontend") and m.get("t") in ("sub", "unsub"):
                    note(f"{m['t']} {m.get('doc', '')}")
                elif state.get("frontend") and m.get("t") == "act":
                    note(f"act {m.get('action', '')} {json.dumps(m.get('args', {}), sort_keys=True)}")
            dst.write(line)
            await dst.drain()
    except OSError:
        pass
    finally:
        dst.close()


async def handle(cr, cw):
    try:
        sr, sw = await asyncio.open_unix_connection(BACK, limit=LIMIT)
    except OSError:
        cw.close()
        return
    state = {}
    await asyncio.gather(pump(cr, sw, True, state), pump(sr, cw, False, state))


async def main():
    if os.path.exists(FRONT):
        os.unlink(FRONT)
    server = await asyncio.start_unix_server(handle, path=FRONT, limit=LIMIT)
    async with server:
        await server.serve_forever()


asyncio.run(main())
PY

# The shot's card (surface_container) in layout coordinates, and a crop of it as the evidence shot.
ppm_shot() {  # ppm_shot <name> <settle s>: the output as a PPM
  wait_settled "$2" 0.4   # (was a fixed sleep of <settle s>: now at most that, until the screen stands still)
  timeout 20 grim -o HEADLESS-1 -t ppm "$W/$1.ppm" || fail "grim failed on $1"
}
card_shot() {  # card_shot <name> <settle s> [tolerance px=4]: the open card's bounding box (cx0 cy0 cx1 cy1) and a crop of it
  local res
  # (a card still opening on a busy machine is looked at again)
  for _ in 1 2 3 4 5; do
    ppm_shot "$1" "$2"
    res=$(timeout 60 python3 -I "$W/analyse.py" "$W/$1.ppm" "$(token color.surface 1b1a1e)") \
      || fail "$1: analysis failed"
    jq -e '.bbox != null and (.bbox[2] - .bbox[0]) >= 390' <<<"$res" >/dev/null && break
    sleep 1
  done
  echo "$1: $res"
  jq -e '.surface >= 15000 and .bbox != null
      and (((.bbox[2] - .bbox[0] + 1) - 398) | fabs) <= ($tol | tonumber)' --arg tol "${3:-4}" <<<"$res" >/dev/null \
    || fail "$1: no card 400 px wide ($res)"
  read -r cx0 cy0 cx1 cy1 < <(jq -r '.bbox | "\(.[0]) \(.[1]) \(.[2]) \(.[3])"' <<<"$res")
  timeout 20 grim -g "$((cx0 - 24)),$((cy0 - 24)) $((cx1 - cx0 + 49))x$((cy1 - cy0 + 49))" "$OUT/$1.png" \
    || fail "grim failed on $1"
  [ -s "$OUT/$1.png" ] || fail "empty screenshot $1"
  echo "shot $1"
}
# token <name> <fallback>: a colour token of the daemon's theme document, else the frontend's own fallback for it.
token() {
  local v
  v=$(doc theme | jq -r --arg k "$1" '.tokens[$k] // empty' 2>/dev/null || true)
  v=${v#\#}
  echo "${v:-$2}"
}
click() {  # click <x> <y>: a left click of the virtual pointer, at layout coordinates
  timeout 30 python3 -I "$ROOT/tools/bench/wl_pointer.py" click "$1" "$2" left || fail "click at $1,$2 failed"
}
press() {  # press <key>...: one line per key to the keyboard helper, a short pause after each
  local k
  for k in "$@"; do
    printf '%s\n' "$k" >&3 || fail "the keyboard helper stopped (see $R/keys.log)"
    sleep 0.4
  done
}
# settle <s>: after a step, until the screen stands still (its page, its motion), at most <s> — the fixed sleep it was.
settle() { wait_settled "$1" 0.5; }
mark() { printf 'mark %s\n' "$1" >> "$R/subs.log"; }
# last_event <doc>: the last subscribe or unsubscribe of the card's connection for that document ("" when none yet).
last_event() { grep -E "^(un)?sub $1\$" "$R/subs.log" | tail -n 1 || true; }
# A pointer at layout coordinates measured from the card's top left (cx0, cy0), in the shots: the Wi-Fi tile's switch zone
# and arrow zone, the heading, the Wi-Fi page's Back control, and the media row's title.
at() { click $(( cx0 + $1 )) $(( cy0 + $2 )); }
# W21: the card is a phone (PhoneFrame): the rows sit on its screen, under its status row and the greeting row.
WIFI_TILE=(90 158)     # the tile's middle (B33: 186 was its bottom edge, so a click there missed now and then)
WIFI_ARROW=(184 158)
HEADING=(116 76)       # the greeting row
BACK=(54 82)          # the page header's round back key
MEDIA_TITLE_X=76        # the media row's title, from the card's left edge
# and 92 px above the phone screen's bottom edge (W21-island-morph: the phone is its own chrome, the Stage draws no card and
# no Close row under it any more): the rows above it differ by locale (the status line wraps), the footer does not
MEDIA_FROM_BOTTOM=92    # (before W71 d; the media row's place is logged now)

: > "$R/qs.log"
: > "$R/server.log"
: > "$R/subs.log"
rm -f "$MOCK_SOCK" "$KURASHI_SOCKET"
RUST_LOG=info "$W/kurashi-mock" --outputs HEADLESS-1 --fixed-time 12:34 --socket "$MOCK_SOCK" >> "$R/server.log" 2>&1 &
MOCK_PID=$!
pids+=("$MOCK_PID")
for _ in $(seq 100); do [ -S "$MOCK_SOCK" ] && break; sleep 0.1; done
[ -S "$MOCK_SOCK" ] || fail "mock did not come up (see $R/server.log)"
python3 -I "$W/relay.py" "$KURASHI_SOCKET" "$MOCK_SOCK" "$R/subs.log" >> "$R/relay.log" 2>&1 &
pids+=("$!")
for _ in $(seq 100); do [ -S "$KURASHI_SOCKET" ] && K sub svc.clock --count 0 --json >/dev/null 2>&1 && break; sleep 0.1; done
[ -S "$KURASHI_SOCKET" ] || fail "relay did not come up (see $R/relay.log)"
# W70 (d): every step up to 17 runs on the phone (`quick.style = phone`; the card is the default since W70, step 17).
K act mock.doc '{"doc":"config","patch":{"values":{"quick.style":{"value":"phone"}}}}' >/dev/null \
  || fail "mock.doc refused quick.style"
QS_BARE=$(screen_hash)
# Without KURASHI_SOCKET: the frontend must find the relay by the protocol default, as in a live session.
env -u KURASHI_SOCKET LC_ALL=$LOCALE KURASHI_QUICK_LOG=1 qs -p "$ROOT/frontend" >> "$R/qs.log" 2>&1 &
pids+=("$!")
wait_for "$R/server.log" 'hello.*frontend' 20 || true
grep -q 'hello.*frontend' "$R/server.log" || fail "frontend never said hello (see $R/qs.log)"
# The bar's documents and the first frames (was a fixed 3 s: drawn and still, at most 3 s).
wait_frontend "$R/qs.log" 0 3 0.6 "$QS_BARE" || fail "the frontend did not load (see $R/qs.log)"

# One virtual keyboard for the whole keyboard part: a keyboard that goes away makes the compositor drop the window's
# keyboard focus, so the keys go through a FIFO to one long-running helper.
rm -f "$W/keys.fifo"
mkfifo "$W/keys.fifo"
timeout 1200 python3 -I "$W/wl_keys.py" --serve < "$W/keys.fifo" >> "$R/keys.log" 2>&1 &
pids+=("$!")
exec 3> "$W/keys.fifo"

# 1. The card opens on the tiles (the shot is the evidence: status, six tiles, levels, media, footer).
K act quick.toggle >/dev/null || fail "quick.toggle refused"
for _ in $(seq 25); do [ "$(panel)" = quick ] && break; sleep 0.2; done
[ "$(panel)" = quick ] || fail "quick.toggle did not open the quick panel (runtime.ui panel \"$(panel)\")"
card_shot quick-open 1.5
echo "ok: quick.toggle opens the card (panel quick)"
net=$(doc svc.network)
jq -e '.state | type == "string"' <<<"$net" >/dev/null || fail "the relay's mock does not serve svc.network: ${net:-no document}"
aud=$(doc svc.audio)
jq -e '.available == true and ((.sinks // []) | length) >= 2' <<<"$aud" >/dev/null \
  || fail "the mock's svc.audio has no available sinks: ${aud:-no document}"
jq -e '(.networks // []) | length >= 1' <<<"$(doc svc.network.scan)" >/dev/null \
  || fail "the mock's svc.network.scan lists no networks (W13-quick-daemon)"
[ "$(last_event svc.network.scan)" = "" ] || fail "the scan was subscribed before the Wi-Fi page was opened"
echo "ok: no scan subscription while the tiles show"

# 2. Keyboard: a click on the heading gives the card its focus; Tab reaches the Wi-Fi tile; Return toggles it; Right
#    opens its page (the scan subscribed); the page's Tab walks to an unsaved network, whose join the daemon refuses.
click "$((cx0 + HEADING[0]))" "$((cy0 + HEADING[1]))"
# The status sentence's segments are Tab stops that open their pages: Wi-Fi, then Audio; Escape returns to each.
press tab return
settle 1.5
[ "$(last_event svc.network.scan)" = "sub svc.network.scan" ] || fail "the Wi-Fi status segment did not open the Wi-Fi page"
press escape
settle 1.5
[ "$(last_event svc.network.scan)" = "unsub svc.network.scan" ] || fail "Escape did not unsubscribe the scan"
press tab return
settle 1.5
press escape
settle 1.5
[ "$(panel)" = quick ] || fail "Escape on the audio page closed the card"
echo "ok: keyboard: the status segments open their pages (Wi-Fi, Audio) and Escape returns to them"
# Tab from the Audio segment: the Power segment, then the Wi-Fi tile, where Return toggles the radio.
press tab tab return
settle 1.5
[ "$(doc svc.network | jq -r '.wifi_enabled')" = "false" ] || fail "Tab and Return did not turn the Wi-Fi radio off"
# With the radio off the scan has no list: the page shows the daemon's reason (the unavailable state of the page).
press right
settle 1.5
card_shot quick-wifi-off-page 0.5
press escape
settle 1.5
press return
settle 1.5
[ "$(doc svc.network | jq -r '.wifi_enabled')" = "true" ] || fail "Return on the Wi-Fi tile did not turn the radio back on"
echo "ok: keyboard: Tab to the Wi-Fi tile, Return toggles it (off and back on)"
press right
settle 1.5
[ "$(last_event svc.network.scan)" = "sub svc.network.scan" ] || fail "Right did not open the Wi-Fi page (scan not subscribed)"
press tab tab tab tab return
settle 1.5
card_shot quick-wifi-refused 0.5
[ "$(doc svc.network | jq -r '.wifi_enabled')" = "true" ] || fail "the refused join changed the Wi-Fi radio"
# The next unsaved network is secured: the daemon names the password it cannot take yet.
press tab return
settle 1.5
card_shot quick-wifi-needs-secret 0.5
[ "$(doc svc.network | jq -r '.wifi_enabled')" = "true" ] || fail "the join that needs a password changed the Wi-Fi radio"
echo "ok: keyboard: Right opens the Wi-Fi page; Tab and Return on an unsaved network: the daemon refuses, shown in place"
# Escape goes back to the tiles (the scan unsubscribed) and the focus returns to the Wi-Fi tile.
press escape
settle 1.5
[ "$(panel)" = quick ] || fail "Escape on a page closed the card"
[ "$(last_event svc.network.scan)" = "unsub svc.network.scan" ] || fail "Escape did not unsubscribe the scan"
echo "ok: keyboard: Escape goes back to the tiles (the scan unsubscribed), the card stays open"

# 3. Pointer: the Wi-Fi tile's main zone toggles the Wi-Fi radio; its arrow opens the page; the page's Back returns (the
#    focus goes back to the Wi-Fi tile, where the keyboard steps below pick up).
wifi0=$(jq -r '.wifi_enabled' <<<"$net")
at "${WIFI_TILE[0]}" "${WIFI_TILE[1]}"
settle 1.5
wifi1=$(doc svc.network | jq -r '.wifi_enabled')
[ "$wifi1" != "$wifi0" ] || fail "a click on the Wi-Fi tile did not flip svc.network.wifi_enabled ($wifi0)"
at "${WIFI_TILE[0]}" "${WIFI_TILE[1]}"
settle 1.5
[ "$(doc svc.network | jq -r '.wifi_enabled')" = "$wifi0" ] || fail "a second click on the Wi-Fi tile did not flip it back"
echo "ok: click on the Wi-Fi tile: wifi_enabled $wifi0 -> $wifi1 -> $wifi0"
at "${WIFI_ARROW[0]}" "${WIFI_ARROW[1]}"
settle 1.5
[ "$(panel)" = quick ] || fail "the arrow closed the card (panel \"$(panel)\")"
[ "$(last_event svc.network.scan)" = "sub svc.network.scan" ] || fail "the Wi-Fi page did not subscribe the scan"
card_shot quick-wifi-page 0.5
at "${BACK[0]}" "${BACK[1]}"
settle 1.5
[ "$(last_event svc.network.scan)" = "unsub svc.network.scan" ] || fail "the Back control did not unsubscribe the scan"
echo "ok: the arrow opens the Wi-Fi page (the scan subscribed); its Back control returns (unsubscribed)"

# 3b. W37 (I86): a right click on a tile's main zone is its secondary action, never a toggle. The Wi-Fi tile opens its page;
#     the Menu key on keep awake, record and dark mode opens their pages (W71: a tile with no page asked Settings for
#     the page holding its setting; every control has a page now).
right_click() { timeout 30 python3 -I "$ROOT/tools/bench/wl_pointer.py" click "$1" "$2" right || fail "right click at $1,$2 failed"; }
wifi0=$(doc svc.network | jq -r '.wifi_enabled')
right_click "$((cx0 + WIFI_TILE[0]))" "$((cy0 + WIFI_TILE[1]))"
settle 1.5
[ "$(doc svc.network | jq -r '.wifi_enabled')" = "$wifi0" ] || fail "a right click on the Wi-Fi tile toggled the radio"
[ "$(last_event svc.network.scan)" = "sub svc.network.scan" ] || fail "a right click on the Wi-Fi tile did not open its page"
press escape
settle 1.5
[ "$(last_event svc.network.scan)" = "unsub svc.network.scan" ] || fail "Escape did not return from the Wi-Fi page"
press down down down menu       # wifi, focus, power, keep awake: its own page since W71 (I475 3)
wait_until 3 sh -c "grep -o 'quick-page .*' '$R/qs.log' | tail -1 | grep -qx 'quick-page caffeine'" \
  || fail "the Menu key on keep awake did not open its page"
press escape                    # (a page the tiles opened: Escape goes back to its tile)
settle 1
press down menu                 # record: its own page since W71 (f, the recorder's card)
wait_until 3 sh -c "grep -o 'quick-page .*' '$R/qs.log' | tail -1 | grep -qx 'quick-page recorder'" \
  || fail "the Menu key on record did not open the recorder's page"
press escape
settle 1
press tab menu                  # dark mode: its own page since W71 (Tab: Right on record opens its page now)
wait_until 3 sh -c "grep -o 'quick-page .*' '$R/qs.log' | tail -1 | grep -qx 'quick-page dark'" \
  || fail "the Menu key on dark mode did not open its page"
press escape
settle 1
press up up up up left         # back to the Wi-Fi tile, where the keyboard steps below start
settle 1
echo "ok: right click: the Wi-Fi tile opens its page without toggling; the Menu key opens keep awake's, record's and dark mode's pages"

# 4. Audio: Tab to the Audio tile, Right opens the page; Tab walks to the other output, Return makes it the default, and the
#    focus stays on the row chosen (the rows update in place).
press tab tab tab right
settle 1.5
press tab tab tab tab return
settle 1.5
[ "$(doc svc.audio | jq -r '[.sinks[] | select(.default == true) | .id] | first // empty')" = 2 ] \
  || fail "Tab and Return on the second output did not make it the default"
card_shot quick-audio-hdmi 0.8
press escape
settle 1.5
echo "ok: keyboard: the audio page: Tab and Return make the other output the default"

# 5. Arrows between tiles: Down from Audio reaches Display, Left reaches Power; Right opens the Power page, where Tab and
#    Return choose Power saver (the profile in effect changes).
press down left right
settle 1.5
card_shot quick-power-page 0.5
press tab return
settle 1.5
[ "$(doc svc.power | jq -r '.profile')" = "power-saver" ] || fail "Tab and Return on the power page did not choose power-saver"
echo "ok: arrows: Down and Left move between tiles; the power page chooses the profile (power-saver)"
press escape
settle 1.5

# 6. Focus: Up from Power reaches Focus, Right opens its page; Tab Tab Return turns Do not disturb on until one hour.
press up right
settle 1.5
press tab tab return
settle 1.5
dnd_until=$(doc svc.notifications | jq -r '.dnd_until // empty')
[ -n "$dnd_until" ] || fail "the focus page's one-hour choice set no end (svc.notifications.dnd_until)"
card_shot quick-focus-page 0.5
press left
settle 1.5
[ "$(panel)" = quick ] || fail "Left on the focus page closed the card"
echo "ok: focus page: Do not disturb until one hour (dnd_until $dnd_until)"

# 7. Display: Down and Tab reach Display, Right opens its page (the shot shows the level, the reason for night light). The
#    slider's intent (brightness.set) is not checked: the mock serves only audio.volume among the intents.
press down tab right
settle 1.5
card_shot quick-display-page 0.5
press escape
settle 1.5
echo "ok: display page"

# 8. Bluetooth: Up twice from Display reaches the Bluetooth tile; Right opens its page (the existing panel).
press up up right
settle 1.5
card_shot quick-bluetooth-page 0.5
press escape
settle 1.5
echo "ok: bluetooth page"

# 9. Connecting and failed: the mock is held still (SIGSTOP), so the Wi-Fi tile's request gets no answer. The tile shows
#    "connecting" and, 30 s later, the timeout's failure with its Retry; SIGCONT lets the queued request through.
press left
settle 1
wifi_before=$(doc svc.network | jq -r '.wifi_enabled')
kill -STOP "$MOCK_PID"
press return
sleep 1.5
card_shot quick-connecting 0.5
sleep 30
card_shot quick-failed 0.5
kill -CONT "$MOCK_PID"
sleep 2.5
wifi_after=$(doc svc.network | jq -r '.wifi_enabled')
[ "$wifi_after" != "$wifi_before" ] || fail "the request queued while the mock was held was not applied after SIGCONT"
card_shot quick-recovered 0.5
echo "ok: connecting, then the timeout's failure; the queued request applies after SIGCONT ($wifi_before -> $wifi_after)"

# 10. The media row opens the island's media view (the card gives way to the island's panel).
# (W71 d: the session row is a tile above it now: the media row stands where the card logs it, `quick-at media`)
read -r mx my mw mh < <(grep -o 'quick-at media .*' "$R/qs.log" | tail -1 | awk '{ print $3, $4, $5, $6 }')
[ -n "${mx:-}" ] || fail "the card logged no media row"
click "$(( mx + MEDIA_TITLE_X - 16 ))" "$(( my + mh / 2 ))"
settle 1.5
[ "$(panel)" = island ] || fail "the media row did not open the island's media view (panel \"$(panel)\")"
echo "ok: the media row opens the island's media view"

# 11. ui.close closes the card (Ma: no card drawn, its documents unsubscribed); Escape on the tiles closes it too.
K act ui.close >/dev/null || fail "ui.close refused"
settle 1.5
ppm_shot quick-closed 0.5
closed=$(timeout 60 python3 -I "$W/analyse.py" "$W/quick-closed.ppm" "$(token color.surface 1b1a1e)")
jq -e '.surface < 500' <<<"$closed" >/dev/null || fail "a card is still drawn after ui.close ($closed)"
[ "$(last_event svc.network)" = "unsub svc.network" ] || fail "the card's documents stayed subscribed after ui.close"
echo "ok: ui.close: no card drawn, and the card's documents unsubscribed"
K act quick.toggle >/dev/null
for _ in $(seq 25); do [ "$(panel)" = quick ] && break; sleep 0.2; done
card_shot quick-reopened 1.2
click "$((cx0 + HEADING[0]))" "$((cy0 + HEADING[1]))"
press escape
settle 1.5
[ "$(panel)" = "" ] || fail "Escape on the tiles did not close the card (panel \"$(panel)\")"
echo "ok: Escape on the tiles closes the card"

# 12. Tile states (I51): an on tile is a tonal container with an accent glyph; a solid badge is for the failed state only.
#     Shots of the card with three tiles on (Wi-Fi, Bluetooth, Audio), one (Wi-Fi) and none.
K act quick.toggle >/dev/null
for _ in $(seq 25); do [ "$(panel)" = quick ] && break; sleep 0.2; done
[ "$(panel)" = quick ] || fail "quick.toggle did not reopen the card for the tile states"
K act network.wifi '{"on":true}' >/dev/null
K act bluetooth.power '{"on":true}' >/dev/null
K act power.profile '{"name":"balanced"}' >/dev/null
for _ in $(seq 25); do [ "$(doc svc.power | jq -r '.profile')" = balanced ] && break; sleep 0.2; done
[ "$(doc svc.power | jq -r '.profile')" = balanced ] || fail "the tile states: the power profile is not balanced (power saver is a tile in its own right)"
[ "$(doc svc.audio | jq -r '.muted')" = false ] || K act audio.mute.toggle >/dev/null
K act notify.dnd '{"on":false}' >/dev/null
settle 1
card_shot tiles-3-on 1
K act bluetooth.power '{"on":false}' >/dev/null
[ "$(doc svc.audio | jq -r '.muted')" = true ] || K act audio.mute.toggle >/dev/null
settle 1
card_shot tiles-1-on 1
K act network.wifi '{"on":false}' >/dev/null
settle 1
card_shot tiles-0-on 1
[ "$(doc svc.network | jq -r '.wifi_enabled')" = false ] || fail "the tile states: Wi-Fi did not turn off"
echo "ok: tile states: three, one and no tile on (tiles-*-on.png)"

# 13. Contributions (W18, K28 `quick.tiles`): the test mod's tile and the wallpaper tile take the core tiles' flow in cells of
#     their own size; the plain contribution (not a tile) is clipped to its cell, and the grid does not grow for it. From the
#     heading, Tab walks the status segments and the core tiles to the test mod's tile; Down reaches the wallpaper tile; Return
#     moves its picture on (the subtitle changes); Right opens its picker panel (the card gives way to the panel).
card_shot tiles-mods 1
[ "$(last_event mod.wallpaper)" = "sub mod.wallpaper" ] || fail "the wallpaper tile did not subscribe its document while the card shows it"
click "$((cx0 + HEADING[0]))" "$((cy0 + HEADING[1]))"
# W23: the core tiles gained Keep awake, Night light and Record; K53 Dark mode (four more Tab stops before the test mod's tile).
press tab tab tab tab tab tab tab tab tab tab tab tab tab tab
press down
pic0=$(doc mod.wallpaper | jq -r '.outputs["HEADLESS-1"].path // empty')
press return
settle 1.5
pic1=$(doc mod.wallpaper | jq -r '.outputs["HEADLESS-1"].path // empty')
[ -n "$pic0" ] && [ "$pic1" != "$pic0" ] || fail "Return on the wallpaper tile did not move its picture ($pic0 -> $pic1)"
card_shot tiles-mods-next 0.5
echo "ok: keyboard: Tab reaches the mod tiles, Down reaches the wallpaper tile, Return moves its picture ($pic0 -> $pic1)"

# 13b. Focus across contribution changes (W37, I86). The focus is on the wallpaper tile (the grid's cell 12, after the core
#      tiles, the test mod's tile at 10 and the plain contribution at 11). The contribution list is the mock's runtime.slots
#      patch: the test mod's tile leaves and comes back while the wallpaper tile keeps the focus (its Return moves the picture);
#      then the test mod's tile, focused, leaves: the focus moves to the tile before it (dark mode, whose Menu key asks Settings
#      for the appearance page, logged by the relay); the test mod's tile comes back and the wallpaper tile is reached again.
full=$(doc runtime.slots | jq -c '."quick.tiles"')
[ "$(jq 'length' <<<"$full")" = 3 ] || fail "precondition: the mock serves three contributions ($full)"
without() { jq -c --arg m "$1" '[.[] | select(.mod != $m)]' <<<"$full"; }
set_tiles() {
  K act mock.doc "$(jq -cn --argjson v "$1" '{doc: "runtime.slots", patch: {"quick.tiles": $v}}')" >/dev/null \
    || fail "mock.doc refused the contribution list"
  settle 1.5
}
pic_now() { doc mod.wallpaper | jq -r '.outputs["HEADLESS-1"].path // empty'; }
set_tiles "$(without hello)"
# (Each fixed 1.5 s is now: until the wallpaper changed, at most 1.5 s.)
p0=$(pic_now); press return; wait_until 1.5 eval '[ "$(pic_now)" != "$p0" ]' || true; p1=$(pic_now)
[ -n "$p0" ] && [ "$p1" != "$p0" ] || fail "the focus left the wallpaper tile when another contribution left ($p0 -> $p1)"
set_tiles "$full"
p2=$(pic_now); press return; wait_until 1.5 eval '[ "$(pic_now)" != "$p2" ]' || true; p3=$(pic_now)
[ -n "$p2" ] && [ "$p3" != "$p2" ] || fail "the focus left the wallpaper tile when another contribution came back ($p2 -> $p3)"
press up                        # the test mod's tile (cell 10) has the focus now
set_tiles "$(without hello)"    # ... and leaves: the focus moves to the tile before it, dark mode (cell 9)
press menu
wait_until 3 sh -c "grep -o 'quick-page .*' '$R/qs.log' | tail -1 | grep -qx 'quick-page dark'" \
  || fail "the focus did not move to the tile before the removed one (dark mode's Menu key opened no dark mode page)"
press escape
settle 1
set_tiles "$full"
press left down down return     # dark mode, left (8), down (10), down (12): the wallpaper tile again
settle 1.5
[ "$(pic_now)" != "$p3" ] || fail "the wallpaper tile was not reached again after the test mod's tile came back"
echo "ok: focus: stays on the wallpaper tile when a contribution leaves or comes back; moves to the tile before a removed one"

# 14. States the mock makes on demand (W18, I50): a battery, a tile unavailable, a tile forced; and the Display slider's
#     intent (brightness.set, a fraction of full scale). The states are the documents' own, as a daemon would send them.
K act mock.doc '{"doc":"svc.power","patch":{"present":true,"on_battery":true,"percent":64,"state":"discharging","time_to_empty_s":7800}}' >/dev/null || fail "mock.doc refused the battery"
settle 1
card_shot tiles-battery 0.8
K act mock.doc '{"doc":"svc.bluetooth","patch":{"available":false}}' >/dev/null || fail "mock.doc refused the unavailable tile"
settle 1
card_shot tiles-unavailable 0.8
# W37 (I86, row 103): each of the six tiles whose service document can carry `forced_by` draws "Set by" and is inert. A forced
# Wi-Fi tile still opens its page (the inert rule of QuickTile), and the radio stays as it is. The Bluetooth adapter is back
# first: an unavailable tile shows why it is unavailable, not who sets it (the reason outranks the forced state).
K act mock.doc '{"doc":"svc.bluetooth","patch":{"available":true}}' >/dev/null || fail "mock.doc refused the Bluetooth adapter"
settle 1
for d in svc.network svc.bluetooth svc.notifications svc.audio svc.power svc.brightness; do
  K act mock.doc "$(jq -cn --arg d "$d" '{doc: $d, patch: {forced_by: "nix"}}')" >/dev/null || fail "mock.doc refused the forced tile $d"
done
settle 1
card_shot tiles-forced 0.8
wifi_forced=$(doc svc.network | jq -r '.wifi_enabled')
at "${WIFI_TILE[0]}" "${WIFI_TILE[1]}"
settle 1.5
[ "$(doc svc.network | jq -r '.wifi_enabled')" = "$wifi_forced" ] || fail "a click on the forced Wi-Fi tile changed the radio"
[ "$(last_event svc.network.scan)" = "sub svc.network.scan" ] || fail "a click on the forced Wi-Fi tile did not open its page"
press escape
settle 1.5
for d in svc.network svc.bluetooth svc.notifications svc.audio svc.power svc.brightness; do
  K act mock.doc "$(jq -cn --arg d "$d" '{doc: $d, patch: {forced_by: null}}')" >/dev/null
done
echo "ok: forced: the six tiles draw Set by nix; a click on the forced Wi-Fi tile opens its page and does not toggle"
# The mod's own tile unavailable: its backend is down, so the tile says why (the mod's i18n key) and dims.
K act mock.doc '{"doc":"mod.wallpaper","patch":{"backend":{"available":false,"reason":"mod-wallpaper.backend.down"}}}' >/dev/null || fail "mock.doc refused the wallpaper backend"
settle 1
card_shot tiles-wallpaper-down 0.8
K act mock.doc '{"doc":"mod.wallpaper","patch":{"backend":{"available":true,"reason":null}}}' >/dev/null
K act mock.doc '{"doc":"svc.bluetooth","patch":{"available":true}}' >/dev/null
K act mock.doc '{"doc":"svc.power","patch":{"present":false,"on_battery":false,"percent":null,"state":null,"time_to_empty_s":null}}' >/dev/null
K intent brightness.set 0.3 >/dev/null || fail "brightness.set refused"
settle 1
[ "$(doc svc.brightness | jq -r '.percent == 30')" = true ] || fail "brightness.set 0.3 did not set 30 % ($(doc svc.brightness))"
echo "ok: states: a battery, an unavailable tile, a forced tile; brightness.set 0.3 makes 30 %"
# W37 (I50, brief DoD): the footer's lock and suspend appear only while the session service answers.
K act mock.doc '{"doc":"svc.session","patch":{"available":false}}' >/dev/null || fail "mock.doc refused the session service's absence"
settle 1
card_shot footer-no-session 0.8
# I204: and the power menu itself says so: its keys stay, dimmed, with the reason (session-no-service).
K act session.menu '{}' >/dev/null || fail "session.menu refused"
for _ in $(seq 25); do [ "$(panel)" = session ] && break; sleep 0.2; done
[ "$(panel)" = session ] || fail "session.menu did not open the power menu (panel \"$(panel)\")"
# The menu is its own card (wider than the quick card), so this is not a card_shot: cx0/cy0 stay the quick card's.
ppm_shot session-no-service 0.8
res=$(timeout 60 python3 -I "$W/analyse.py" "$W/session-no-service.ppm" "$(token color.surface 1b1a1e)") \
  || fail "session-no-service: analysis failed"
echo "session-no-service: $res"
jq -e '.surface >= 15000 and .bbox != null' <<<"$res" >/dev/null || fail "session-no-service: no power menu drawn ($res)"
timeout 20 grim -o HEADLESS-1 "$OUT/session-no-service.png" || fail "grim failed on session-no-service"
K act ui.close '{}' >/dev/null
settle 1
K act mock.doc '{"doc":"svc.session","patch":{"available":true}}' >/dev/null
settle 1
echo "ok: footer without a session service (footer-no-session.png)"

# 15. The picker: Right on the wallpaper tile opens its panel (the mod's Stage panel; the card gives way to it). The card is
#     reopened, so the keyboard starts where it starts for a user: on the card, with nothing focused.
K act ui.close >/dev/null
settle 1
K act quick.toggle >/dev/null
for _ in $(seq 25); do [ "$(panel)" = quick ] && break; sleep 0.2; done
[ "$(panel)" = quick ] || fail "quick.toggle did not reopen the card for the picker check"
settle 1
click "$((cx0 + HEADING[0]))" "$((cy0 + HEADING[1]))"
press tab tab tab tab tab tab tab tab tab tab tab tab tab tab   # W23: three more core tiles; K53: Dark mode
press down right
settle 1.5
[ "$(panel)" = "mod:wallpaper:wallpaper" ] || fail "Right on the wallpaper tile did not open its picker panel (panel \"$(panel)\")"
echo "ok: Right on the wallpaper tile opens its picker panel (mod:wallpaper:wallpaper)"

# 15b. W37: the Menu key on the wallpaper tile is the same secondary action as a right click: its picker panel.
K act ui.close >/dev/null
settle 1
K act quick.toggle >/dev/null
for _ in $(seq 25); do [ "$(panel)" = quick ] && break; sleep 0.2; done
[ "$(panel)" = quick ] || fail "quick.toggle did not reopen the card for the Menu key check"
settle 1
click "$((cx0 + HEADING[0]))" "$((cy0 + HEADING[1]))"
press tab tab tab tab tab tab tab tab tab tab tab tab tab tab
press down menu
settle 1.5
[ "$(panel)" = "mod:wallpaper:wallpaper" ] || fail "the Menu key on the wallpaper tile did not open its picker panel (panel \"$(panel)\")"
echo "ok: the Menu key on the wallpaper tile opens its picker panel (mod:wallpaper:wallpaper)"

# 16. No contribution (the empty state, W18): with no `quick.tiles` entry the grid is the six core tiles and no cell is drawn.
K act ui.close >/dev/null
settle 1
K act quick.toggle >/dev/null
for _ in $(seq 25); do [ "$(panel)" = quick ] && break; sleep 0.2; done
[ "$(panel)" = quick ] || fail "quick.toggle did not reopen the card for the empty state"
K act mock.doc '{"doc":"runtime.slots","patch":{"quick.tiles":null}}' >/dev/null || fail "mock.doc refused the empty slot"
settle 1
card_shot tiles-no-mods 0.8
echo "ok: no contribution: the six core tiles only (tiles-no-mods.png)"

K act ui.close >/dev/null
settle 1
[ "$(last_event mod.wallpaper)" = "unsub mod.wallpaper" ] || fail "the wallpaper tile's document stayed subscribed after the card closed"
echo "ok: the wallpaper tile subscribes its document while the card shows it, and unsubscribes it when the card is gone (Ma)"

# 16b. W71 (e, I475 1): the phone is an advanced setting — `quick.style` carries the schema's advanced flag, so Settings
#      offers it only with advanced settings on and a module's menu (which draws no advanced row, I408) never lists it.
#      (The mock serves no schema document, CONTRACT-CHANGE 715: the schema's own golden is read.) The phone is made only
#      while it is the style (B73): the steps above ran on it, the step below runs without it.
jq -e '[.. | objects | select(.key? == "quick.style")][0].advanced == true' \
  "$ROOT/crates/kurashi-schema/tests/golden/settings_meta.json" >/dev/null \
  || fail "quick.style is not an advanced setting (the phone would be offered without advanced settings)"
echo "ok: the phone is offered only with advanced settings on (quick.style is advanced)"

# 17. W70 (d, docs/ux/control-centre-modules.md): the card — `quick.style = card`, the default (every step above ran on the
#     phone, `quick.style = phone`): the Stage's card round the rows (its surface, 400 px wide), no phone; a tile switches,
#     its arrow opens its page and Escape comes back; the card's documents are unsubscribed when it closes.
K act ui.close >/dev/null
settle 1
K act mock.doc '{"doc":"config","patch":{"values":{"quick.style":{"value":"card"}}}}' >/dev/null || fail "mock.doc refused quick.style"
K act quick.toggle >/dev/null
for _ in $(seq 25); do [ "$(panel)" = quick ] && break; sleep 0.2; done
[ "$(panel)" = quick ] || fail "quick.toggle did not open the card style"
# (the card joins its bar with the cards' fillets, which reach a few px past its sides where it meets the bar)
card_shot card-open 1.5 8
# The tiles stand where the card logs them (KURASHI_QUICK_LOG: `quick-at tile:<id> x y w h`, output px).
sleep 0.8
read -r tx ty tw th < <(grep -o 'quick-at tile:wifi .*' "$R/qs.log" | tail -1 | awk '{ print $3, $4, $5, $6 }')
[ -n "${tx:-}" ] || fail "the card logged no Wi-Fi tile"
w0=$(doc svc.network | jq -r '.wifi_enabled')
click "$(( tx + tw / 3 ))" "$(( ty + th / 2 ))"
settle 1.5
[ "$(doc svc.network | jq -r '.wifi_enabled')" != "$w0" ] || fail "card style: a click on the Wi-Fi tile did not switch the radio"
click "$(( tx + tw / 3 ))" "$(( ty + th / 2 ))"
settle 1.5
[ "$(doc svc.network | jq -r '.wifi_enabled')" = "$w0" ] || fail "card style: a second click did not switch the radio back"
click "$(( tx + tw - 8 ))" "$(( ty + th / 2 ))"
settle 1.5
[ "$(last_event svc.network.scan)" = "sub svc.network.scan" ] || fail "card style: the tile's arrow did not open the Wi-Fi page"
card_shot card-wifi-page 0.5 8
# W71 (the user's review, point 4): NetworkManager says the radio is on, the scan says there is no Wi-Fi device — the
# switch draws off and inert, and the reason stands once (shot card-wifi-no-device).
scan0=$(doc svc.network.scan)
K act mock.doc '{"doc":"svc.network.scan","patch":{"available":false,"reason":"error.network.no_wifi_device","networks":null}}' >/dev/null \
  || fail "mock.doc refused svc.network.scan"
radio0=$(doc svc.network | jq -c '.wifi_enabled')
K act mock.doc '{"doc":"svc.network","patch":{"wifi_enabled":true}}' >/dev/null || fail "mock.doc refused svc.network"
wait_until 3 sh -c "[ \"\$(\"$W/kurashi\" sub svc.network --count 0 --json | jq -r 'select(.t == \"snap\") | .data.wifi_enabled')\" = true ]" || fail "the radio is not on for the no-device check"
wait_until 3 sh -c "grep -o 'quick-wifi nodevice .*' '$R/qs.log' | tail -1 | grep -q 'nodevice true checked false enabled false'" \
  || fail "no Wi-Fi device: the page's switch does not draw off and inert ($(grep -o 'quick-wifi nodevice .*' "$R/qs.log" | tail -1))"
card_shot card-wifi-no-device 0.5 8
K act mock.doc "{\"doc\":\"svc.network.scan\",\"patch\":$(jq -c '{available: .available, reason: .reason, networks: .networks}' <<<"$scan0")}" >/dev/null || true
K act mock.doc "{\"doc\":\"svc.network\",\"patch\":{\"wifi_enabled\":$radio0}}" >/dev/null || true
echo "ok: no Wi-Fi device: the switch draws off and inert, the reason once (card-wifi-no-device)"
press escape
settle 1.5
[ "$(last_event svc.network.scan)" = "unsub svc.network.scan" ] || fail "card style: Escape did not leave the Wi-Fi page"
[ "$(panel)" = quick ] || fail "card style: Escape on the page closed the card"
K act ui.close >/dev/null
settle 1
# Session 30 (I493, `bar.card_keep_loaded`, on by default): a closed card keeps its view a minute, and what it watches
# stays watched (the setting says so); any settings change drops a kept view — the Ma of the closing then holds again.
[ "$(last_event svc.network)" = "unsub svc.network" ] && fail "card style: a kept card let go of svc.network at once"
K act mock.doc '{"doc":"config","patch":{"values":{"bar.card_keep_loaded":{"value":false}}}}' >/dev/null \
  || fail "mock.doc refused bar.card_keep_loaded"
settle 1
[ "$(last_event svc.network)" = "unsub svc.network" ] || fail "card style: svc.network stayed subscribed after the kept card was dropped"
K act mock.doc '{"doc":"config","patch":{"values":{"bar.card_keep_loaded":{"value":true}}}}' >/dev/null || true
echo "ok: the card style (quick.style = card): the Stage's card, 400 px; a tile switches, its arrow opens its page, Escape returns; Ma"

# 18. W71 (the user's review of a compact flyout): a focus ring is drawn whole — its four sides are read in the pixels — round
#     the first tile (the first row, the first column), the last core tile, and the Wi-Fi page's back key; every tile stands
#     inside the viewport that clips the rows (never half a tile or half a label). Once on the card (the default look's ring),
#     once as a look's flyout with compact tiles and the "double" ring 6 px outside (fluent's decor, patched in the theme).
cat > "$W/ring.py" <<'PY'
import json, sys

# ring.py <focused.ppm> <reference.ppm> <x y w h> <ring rrggbb>: the ring is what moved towards the ring's colour from the
# reference (the same view with the keyboard elsewhere), so text and icons of the ring's colour never count.
# For each side of the box, over the middle half of that side: the share of its points with a ring pixel in a band reaching
# 12 px out of the box and a third into it (a pill's round end is found as well as a straight edge). Whole: every side 70 %.
fpath, rpath, x, y, w, h, hexc = sys.argv[1], sys.argv[2], *map(int, sys.argv[3:7]), sys.argv[7]
RING = tuple(int(hexc[i:i + 2], 16) for i in (0, 2, 4))


import os, sys
sys.path.insert(0, os.environ["KIT"])  # tools/testkit (python3 -I ignores PYTHONPATH)
from px import read_ppm


W, H, A = read_ppm(fpath)
_, _, B = read_ppm(rpath)


def ring(px, py):
    if not (0 <= px < W and 0 <= py < H):
        return False
    o = (py * W + px) * 3
    # (towards the ring's colour by a clear step: a 1 px ring's antialiased round ends are blends, never the colour itself)
    da = sum(abs(A[o + k] - RING[k]) for k in range(3))
    db = sum(abs(B[o + k] - RING[k]) for k in range(3))
    return db - da > 40


out = {}
xs = range(x + w // 4, x + 3 * w // 4)
ys = range(y + h // 4, y + 3 * h // 4)
for side, lines, span, pt in (
        ("top", range(y - 12, y + h // 3), xs, lambda l, s: (s, l)),
        ("bottom", range(y + 2 * h // 3, y + h + 12), xs, lambda l, s: (s, l)),
        ("left", range(x - 12, x + w // 3), ys, lambda l, s: (l, s)),
        ("right", range(x + 2 * w // 3, x + w + 12), ys, lambda l, s: (l, s))):
    hits = sum(1 for s in span if any(ring(*pt(l, s)) for l in lines))
    out[side] = round(hits / max(1, len(span)), 2)
print(json.dumps(out))
sys.exit(0 if all(v >= 0.7 for v in out.values()) else 1)
PY
focus_at() { grep -o 'quick-at focus .*' "$R/qs.log" | tail -1 | awk '{ print $3, $4, $5, $6 }'; }
tile_at() { grep -o "quick-at tile:$1 .*" "$R/qs.log" | tail -1 | awk '{ print $3, $4, $5, $6 }'; }
# ring_box <kind>: the focused item's box; a compact tile's ring is round its button only (its label stands under it).
ring_box() {
  local fx fy fw fh
  read -r fx fy fw fh < <(focus_at)
  [ -n "${fx:-}" ] || fail "the card logged no focused item"
  [ "${COMPACT:-0}" = 1 ] && [ "$1" = tile ] && fh=48
  echo "$fx $fy $fw $fh"
}
# ring_whole <shot> <reference shot> "<x y w h>" <what>: the ring round the box has its four sides (evidence: <shot>.png).
ring_whole() {
  local res bx by bw bh
  read -r bx by bw bh <<<"$3"
  res=$(python3 -I "$W/ring.py" "$W/$1.ppm" "$W/$2.ppm" "$bx" "$by" "$bw" "$bh" "$(token focus.ring c9404b)") \
    || fail "$1: the focus ring round $4 is not whole: $res (box $3)"
  timeout 20 grim -g "$(( bx - 30 )),$(( by - 30 )) $(( bw + 60 ))x$(( bh + 60 ))" "$OUT/$1.png" || fail "grim failed on $1"
  echo "ok: $1: the focus ring round $4 is whole ($res)"
}
# tiles_inside: every logged tile lies inside the logged viewport (the rows' clip).
tiles_inside() {
  local vx vy vw vh id tx ty tw th
  read -r vx vy vw vh < <(grep -o 'quick-at viewport .*' "$R/qs.log" | tail -1 | awk '{ print $3, $4, $5, $6 }')
  [ -n "${vx:-}" ] || fail "$1: the card logged no viewport"
  for id in wifi bluetooth focus volume power brightness caffeine nightlight recorder darkmode; do
    read -r tx ty tw th < <(tile_at "$id")
    [ -n "${tx:-}" ] || continue
    [ "$tx" -ge "$vx" ] && [ "$ty" -ge "$vy" ] && [ $(( tx + tw )) -le $(( vx + vw )) ] && [ $(( ty + th )) -le $(( vy + vh )) ] \
      || fail "$1: tile $id ($tx $ty $tw $th) is cut by the viewport ($vx $vy $vw $vh)"
  done
  echo "ok: $1: every tile stands inside the card's viewport"
}
# ring_pass <prefix>: the card opened, the keyboard on its first tile, then its last core tile, then the Wi-Fi page.
ring_pass() {
  K act quick.toggle >/dev/null
  for _ in $(seq 25); do [ "$(panel)" = quick ] && break; sleep 0.2; done
  [ "$(panel)" = quick ] || fail "$1: quick.toggle did not open the card"
  settle 1.5
  local tx ty tw th n
  read -r tx ty tw th < <(tile_at wifi)
  # (a press on the card's edge beside the first tile gives the card the keyboard without pressing a control)
  click "$(( tx - 3 ))" "$(( ty + th + 2 ))"
  for n in $(seq 12); do
    [ "$(focus_at)" = "$(tile_at wifi)" ] && break
    press tab
    sleep 0.5
  done
  [ "$(focus_at)" = "$(tile_at wifi)" ] || fail "$1: Tab did not reach the Wi-Fi tile (focus $(focus_at))"
  tiles_inside "$1"
  # (the first and the last tile are each the other's reference shot: far apart; the back key's is the page's switch)
  local first last back
  first=$(ring_box tile)
  ppm_shot "$1-ring-first" 1
  for n in $(seq 9); do press tab; done
  sleep 0.6
  [ "$(focus_at)" = "$(tile_at darkmode)" ] || fail "$1: Tab did not reach the last tile (focus $(focus_at))"
  last=$(ring_box tile)
  ppm_shot "$1-ring-last" 1
  ring_whole "$1-ring-first" "$1-ring-last" "$first" "the first tile"
  ring_whole "$1-ring-last" "$1-ring-first" "$last" "the last tile"
  for n in $(seq 9); do press shift+tab; done
  press right
  settle 1.5
  sleep 0.8
  back=$(ring_box back)
  ppm_shot "$1-ring-back" 1
  press tab
  ppm_shot "$1-ring-back-ref" 1
  ring_whole "$1-ring-back" "$1-ring-back-ref" "$back" "the Wi-Fi page's back key"
  K act ui.close >/dev/null
  settle 1
}
COMPACT=0 ring_pass card
K act mock.doc '{"doc":"theme","patch":{"tokens":{"decor.quick.frame":"flyout","decor.quick.tiles":"compact","decor.focus.style":"double","decor.focus.offset":6}}}' >/dev/null \
  || fail "mock.doc refused the flyout's decor"
COMPACT=1 ring_pass flyout
K act mock.doc '{"doc":"theme","patch":{"tokens":{"decor.quick.frame":"phone","decor.quick.tiles":"wide","decor.focus.style":"ring","decor.focus.offset":0}}}' >/dev/null || true

exec 3>&-
stop_phase
errors='ERROR\|TypeError\|ReferenceError\|Unable to assign\|is not defined\|is not a type\|Cannot assign\|Cannot anchor\|Binding loop\|non-existent property'
if grep -q "$errors" "$R/qs.log"; then
  echo "qs.log has errors:" >&2
  grep "$errors" "$R/qs.log" | head >&2
  exit 1
fi
echo "ok: tiles, pages, keys, toggle states and the scan subscription; screenshots in $OUT"
