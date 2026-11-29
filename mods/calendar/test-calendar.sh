#!/usr/bin/env bash
# The calendar mod in the REAL shell (W27-calendar), invisibly: the real kurashid and the real Quickshell frontend in the
# headless sway sandbox, `desktop.enabled = true`, the mod on, a fixture vdirsyncer-style folder (written here with
# times around the moment of the run, floating local time) and a fixture HTTP feed on 127.0.0.1 (inside the sandbox's
# network namespace). No real calendar and no network is read. Per decor (sekai, none): the document, the desk card, the
# bar widget (an event starts in ~25 min) and the clock card (agenda + day dots); then the feed goes away and a refresh
# makes it `offline` with its copy kept (desk card); then a restart without sources: the agenda's call to action.
# Checks: each step's document says what it should; no QML error or warning from the mod; no panic in kurashid's log.
# The clock card's keyboard (W37-calendar, docs/ux/calendar.md "Event details"): an all-day row's details, a timed one's,
# Escape out of them and out of the card, a multi-day event (all-day "Trip to Kyoto", timed "Night train"), an empty
# day, tomorrow (the agenda follows the selected day), then the dark scheme and Japanese once (sekai).
# I203 (W38): the month grid's next month (clock-next-{sekai,none,washi}.png, clock-ja-next.png: six rows from a Monday, five
# from a Sunday, the number centred in the keycap above the day mark), the grid easing into a sixth row and back (bursts
# clock-grow-<decor>-{40,120,250}.png and clock-collapse-<decor>-{40,120,250}.png), and the bar widget's click opening the clock
# card (widget-click-sekai.png), and with a list that leaves the clock out the row 412 fallback opens the shown face (row 454).
# Screenshots (mods/calendar/shots/): {desk,bar,clock,desk-offline,clock-nosource,clock-tomorrow,clock-empty,
# popover-allday,popover-timed,popover-trip,popover-night}-{sekai,none}.png, popover-timed-sekai-dark.png,
# popover-timed-ja.png, popover-night-ja.png, clock-ja.png.
#   KURASHI_RENDER_NODE=/dev/dri/renderD129 KURASHI_BIN_DIR=<dir with kurashid and kurashi> \
#     timeout 900 nix develop -c mods/calendar/test-calendar.sh [sandbox-name]
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
. "$ROOT/frontend/test-lib.sh"
NAME=${1:-w37-cal-live}   # unique per run: other runs stop any sandbox that shares a name
BIN=${KURASHI_BIN_DIR:-${CARGO_TARGET_DIR:-$ROOT/target}/debug}
OUT=$ROOT/mods/calendar/shots
DECORS=${DECORS:-sekai none}
PORT=${PORT:-8127}
# Machine B's iGPU when it exists; elsewhere sandbox.sh picks the display GPU (boot_vga).
[ -e /dev/dri/renderD129 ] && export KURASHI_RENDER_NODE=${KURASHI_RENDER_NODE:-/dev/dri/renderD129}
# Regions of the 2560 x 1440 output (layout px): the desk column, the bar's right end, the island's expanded card.
DESK_GEOM=${DESK_GEOM:-"2200,30 360x900"}
BAR_GEOM=${BAR_GEOM:-"1660,0 900x48"}
CLOCK_GEOM=${CLOCK_GEOM:-"960,0 640x900"}
mkdir -p "$OUT"
FAILS=0
CHECKS=0
fail() { echo "test-calendar: $*" >&2; exit 1; }
check() { # check <0|1> <label>
  CHECKS=$((CHECKS + 1))
  if [ "$1" = 1 ]; then echo "ok: $2"; else echo "FAIL: $2"; FAILS=$((FAILS + 1)); fi
}

eval "$("$ROOT/tools/bench/sandbox.sh" start "$NAME")"
R=$XDG_RUNTIME_DIR
W=$R/work
mkdir -p "$W" "$R/kurashi"
cp "$BIN/kurashid" "$BIN/kurashi" "$W/"
rm -f "$R/qs.log" "$R/kurashid.log"
for _ in $(seq 150); do timeout 5 swaymsg -t get_outputs >/dev/null 2>&1 && break; sleep 0.2; done
timeout 5 swaymsg -t get_outputs >/dev/null 2>&1 || fail "the headless compositor does not answer (see $R/sway.log)"
# One virtual keyboard for the whole run: a keyboard that goes away drops the window's focus (as the desk and stage tests).
rm -f "$R/keys.fifo"
mkfifo "$R/keys.fifo"
KPID=""
python3 -I "$ROOT/tools/bench/wl_keys.py" --serve < "$R/keys.fifo" >> "$R/keys.log" 2>&1 &
KPID=$!
exec 3> "$R/keys.fifo"

DPID=""
SHPID=""
HPID=""
stop_daemon() { if [ -n "$DPID" ]; then kill "$DPID" 2>/dev/null || true; wait "$DPID" 2>/dev/null || true; fi; DPID=""; }
stop_shell() { if [ -n "$SHPID" ]; then kill "$SHPID" 2>/dev/null || true; wait "$SHPID" 2>/dev/null || true; fi; SHPID=""; }
stop_feed() { if [ -n "$HPID" ]; then kill "$HPID" 2>/dev/null || true; wait "$HPID" 2>/dev/null || true; fi; HPID=""; }
stop_keys() { exec 3>&- 2>/dev/null || true; if [ -n "$KPID" ]; then kill "$KPID" 2>/dev/null || true; wait "$KPID" 2>/dev/null || true; fi; KPID=""; }
cleanup() {
  stop_shell
  stop_daemon
  stop_feed
  stop_keys
  "$ROOT/tools/bench/sandbox.sh" stop "$NAME" >/dev/null || true
}
trap cleanup EXIT

# Hermetic: no config, state or cache from an earlier run; the system bus is not reachable.
export XDG_CONFIG_HOME=$R/xdg/config XDG_STATE_HOME=$R/xdg/state XDG_DATA_HOME=$R/xdg/data XDG_CACHE_HOME=$R/xdg/cache
export KURASHI_DATA_DIR=$ROOT LC_ALL=C.UTF-8
CALS=$R/calendars
FEEDDIR=$R/feed
K() { timeout 10 "$W/kurashi" "$@"; }

# Floating local times (no TZID: the session's zone), around now — or around today's noon in a run whose timed events
# would cross midnight (after 22:30 the "+25 min" event was tomorrow's and the checks of today failed; W107).
BASE_S=$(date +%s)
[ "$(date -d '+90 min' +%F)" = "$(date +%F)" ] || BASE_S=$(date -d "$(date +%F) 12:00" +%s)
ts() { date -d "@$(( BASE_S + $(date -d "now $1" +%s) - $(date +%s) ))" +%Y%m%dT%H%M00; }
d8() { date -d "$1" +%Y%m%d; }
write_fixtures() {
  rm -rf "$CALS" "$FEEDDIR"
  mkdir -p "$CALS/work" "$CALS/home" "$FEEDDIR"
  printf 'Work\n' > "$CALS/work/displayname"
  printf '#3d7dd8\n' > "$CALS/work/color"
  printf 'Home\n' > "$CALS/home/displayname"
  printf '#d8843d\n' > "$CALS/home/color"
  ev() { # ev <file> <uid> <summary> <dtstart line> <dtend line> [extra lines...]
    local f=$1 uid=$2 sum=$3 s=$4 e=$5; shift 5
    { printf 'BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//kurashi//test-calendar//EN\r\nBEGIN:VEVENT\r\n'
      printf 'UID:%s\r\nSUMMARY:%s\r\n%s\r\n%s\r\n' "$uid" "$sum" "$s" "$e"
      for x in "$@"; do printf '%s\r\n' "$x"; done
      printf 'END:VEVENT\r\nEND:VCALENDAR\r\n'; } > "$f"
  }
  ev "$CALS/work/past.ics" past "Inbox zero" "DTSTART:$(ts '-2 hours')" "DTEND:$(ts '-90 min')"
  ev "$CALS/work/next.ics" next "Design review" "DTSTART:$(ts '+25 min')" "DTEND:$(ts '+85 min')" "LOCATION:Room 4" \
    'DESCRIPTION:Bring the Q4 deck.\nLink: https://example.test/q4\, see the agenda'
  ev "$CALS/work/standup.ics" standup "Standup" "DTSTART:$(d8 '-14 days')T091500" "DTEND:$(d8 '-14 days')T093000" \
    "RRULE:FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR" "EXDATE:$(d8 '+1 day')T091500"
  ev "$CALS/work/late.ics" late "1:1 with Aiko" "DTSTART:$(ts '+3 hours')" "DTEND:$(ts '+210 min')"
  ev "$CALS/home/holiday.ics" holiday "Bunka no hi" "DTSTART;VALUE=DATE:$(d8 today)" "DTEND;VALUE=DATE:$(d8 '+1 day')"
  ev "$CALS/home/trip.ics" trip "Trip to Kyoto" "DTSTART;VALUE=DATE:$(d8 '+2 days')" "DTEND;VALUE=DATE:$(d8 '+5 days')"
  ev "$CALS/home/night.ics" night "Night train" "DTSTART:$(d8 '+3 days')T223000" "DTEND:$(d8 '+4 days')T063000" "LOCATION:Platform 9"
  ev "$CALS/home/dinner.ics" dinner "Dinner at Ume" "DTSTART:$(d8 '+1 day')T190000" "DTEND:$(d8 '+1 day')T210000"
  { printf 'BEGIN:VCALENDAR\r\nVERSION:2.0\r\nX-WR-CALNAME:Team\r\nBEGIN:VEVENT\r\nUID:feed-1\r\nSUMMARY:Team lunch\r\n'
    printf 'DTSTART:%s\r\nDTEND:%s\r\nEND:VEVENT\r\n' "$(ts '+40 min')" "$(ts '+70 min')"   # still today in an evening run
    printf 'BEGIN:VEVENT\r\nUID:feed-2\r\nSUMMARY:Sprint planning\r\nDTSTART:%sT100000\r\nDTEND:%sT113000\r\nEND:VEVENT\r\n' \
      "$(d8 '+7 days')" "$(d8 '+7 days')"
    printf 'END:VCALENDAR\r\n'; } > "$FEEDDIR/team.ics"
}
start_feed() {
  stop_feed
  python3 -I -m http.server "$PORT" --bind 127.0.0.1 --directory "$FEEDDIR" >> "$R/feed.log" 2>&1 &
  HPID=$!
  for _ in $(seq 50); do python3 -I -c "import socket; socket.create_connection(('127.0.0.1', $PORT), 0.2)" 2>/dev/null && break; sleep 0.1; done
}

# `ipc.py <doc>` prints the first snapshot's data of a document (stdlib only, as in mods/tasks/test-tasks.sh).
ipc() { tk_ipc "$@"; }
# doc_is <python condition on d, t (today's titles)>: 0 when it holds for mod.calendar now.
doc_is() {
  ipc mod.calendar | python3 -c "
import json, sys
d = json.load(sys.stdin) or {}
t = [e['title'] for e in (d.get('days') or {}).get(d.get('today', ''), [])]
src = d.get('sources') or []
sys.exit(0 if ($1) else 1)" 2>/dev/null
}
wait_doc() { local i; for i in $(seq "$2"); do doc_is "$1" && return 0; sleep 0.5; done; return 0; }
shot() { # shot <name> <geometry>
  sleep "${WAIT:-2}"
  grim -g "$2" "$OUT/$1.png"
  [ -s "$OUT/$1.png" ] || fail "empty screenshot $1"
  echo "shot $1"
}

start_all() { # start_all <decor> <with sources: 1|0>
  stop_shell
  stop_daemon
  rm -rf "$R/xdg"
  mkdir -p "$XDG_CONFIG_HOME/kurashi" "$XDG_STATE_HOME" "$XDG_DATA_HOME" "$XDG_CACHE_HOME"
  {
    printf 'theme.style = "%s"\ndesktop.enabled = true\n%s\n[mods.calendar]\n' "$1" "${EXTRA_CFG:-}"
    if [ "$2" = 1 ]; then
      printf 'sources = [\n  { name = "", location = "%s", color = "", enabled = true },\n' "$CALS"
      printf '  { name = "Team", location = "http://127.0.0.1:%s/team.ics", color = "#4caf7d", enabled = true },\n]\n' "$PORT"
    fi
  } > "$XDG_CONFIG_HOME/kurashi/config.toml"
  rm -f "$KURASHI_SOCKET"
  env LC_ALL="${KLOCALE:-C.UTF-8}" DBUS_SYSTEM_BUS_ADDRESS="unix:path=$R/no-system-bus" PULSE_SERVER="unix:$R/no-pulse/native" \
    PULSE_RUNTIME_PATH="$R/no-pulse" "$W/kurashid" >> "$R/kurashid.log" 2>&1 &
  DPID=$!
  for _ in $(seq 100); do [ -S "$KURASHI_SOCKET" ] && K ping >/dev/null 2>&1 && break; sleep 0.1; done
  K ping >/dev/null 2>&1 || fail "kurashid did not come up (see $R/kurashid.log)"
  K act mod.enable '{"id": "calendar"}' >/dev/null || fail "mod.enable calendar failed"
  swaymsg output '*' bg '#8fb8c8' solid_color >/dev/null 2>&1 || true
  env -u KURASHI_SOCKET qs -p "$ROOT/frontend" >> "$R/qs.log" 2>&1 &
  SHPID=$!
  sleep "${SHELL_WAIT:-5}"
}

# The keys of the clock card: `key <names…>` presses them a quarter second apart (the frontend takes each before the next).
key() { local k; for k in "$@"; do echo "$k" >&3; sleep 0.25; done; }
repeat_key() { local n=$1 k=$2 i; for ((i = 0; i < n; i++)); do key "$k"; done; }
day_key() { date -d "+$1 days" +%Y-%m-%d; }
# The days from today to the first of next month (I203: November 2026 has six weeks from a Monday and five from a Sunday, so
# the grid's sixth row comes and goes with the month).
days_to_next_month() { echo $(( ( $(date -d "$(date +%Y-%m-01) +1 month" +%s) - $(date -d today +%s) + 3600 ) / 86400 )); }
# burst <file prefix> <ms list> <crop> <command ...>: the command, and one grim per offset, each on its own clock (as test-toasts).
burst() {
  local pre=$1 at=$2 crop=$3 gp=() t t0 cp
  shift 3
  t0=$(date +%s%N)
  "$@" >/dev/null &
  cp=$!
  for t in $at; do
    ( now=$(date +%s%N); w=$(( t - (now - t0) / 1000000 )); [ "$w" -gt 0 ] && sleep "$(printf '%d.%03d' $((w / 1000)) $((w % 1000)))"
      grim -g "$crop" "$pre-$t.png" ) &
    gp+=("$!")
  done
  for p in "${gp[@]}"; do wait "$p" || fail "grim failed ($pre)"; done
  wait "$cp" || fail "command failed ($pre: $*)"
}
panel() { ipc runtime.ui | jq -r .panel; }
# row_index <yyyy-mm-dd> <title>: the event's place in that day's agenda (the document's order), -1 when it is not there.
row_index() {
  ipc mod.calendar | python3 -c "
import json, sys
d = json.load(sys.stdin) or {}
t = [e['title'] for e in (d.get('days') or {}).get(sys.argv[1], [])]
print(t.index(sys.argv[2]) if sys.argv[2] in t else -1)" "$1" "$2"
}
# A point of the clock card in layout px: x from the crop's origin (CLOCK_GEOM), y as the crop shows it.
card_xy() { echo "$(( ${CLOCK_GEOM%%,*} + $1 )) $2"; }
# The centre of today's cell in the month grid: 36 px cells, the first column centred at x 212 and the first row at y 183 (W110: the two-line header) of
# the crop; FIRST_DOW is the first column (1 Monday, 0 Sunday). The grid must show today's month first (agenda_open).
today_cell() {
  local w1 i
  w1=$(date -d "$(date +%Y-%m-01)" +%w)
  i=$(( (w1 - ${FIRST_DOW:-1} + 7) % 7 + $(date +%-d) - 1 ))
  card_xy $(( 212 + 36 * (i % 7) )) $(( 183 + 36 * (i / 7) ))
}
# The card opens through the bar widget's own argument (`face: clock`) unless it is open already. The view outlives the card,
# so the grid may show an earlier month: the Today button comes first, then a click on today's cell selects today and gives
# the month grid the focus (the day cells do both). The keys that follow act on the grid: the arrows move the selected day,
# and Tab goes on to the agenda's rows.
agenda_open() {
  if [ "$(panel)" != island ]; then
    K act island.expand '{"face": "clock"}' >/dev/null || fail "island.expand {face: clock} failed"
  fi
  sleep 1.5
  timeout 20 python3 -I "$ROOT/tools/bench/wl_pointer.py" click $(card_xy 437 124) left >/dev/null 2>&1 || true
  sleep 0.3
  timeout 20 python3 -I "$ROOT/tools/bench/wl_pointer.py" click $(today_cell) left >/dev/null 2>&1 || true
  sleep 0.5
}
agenda_close() { K act ui.close '{}' >/dev/null 2>&1 || true; sleep 0.5; }
agenda_steps() { # agenda_steps <decor>
  local dec=$1 today ix n x
  today=$(ipc mod.calendar | jq -r .today)
  agenda_open
  check "$([ "$(panel)" = island ] && echo 1 || echo 0)" "$dec: island.expand {face: clock} opens the island card"
  key tab return               # row 0: today's all-day event
  shot "popover-allday-$dec" "$CLOCK_GEOM"
  key escape                   # out of the details, the card stays
  check "$([ "$(panel)" = island ] && echo 1 || echo 0)" "$dec: Escape in the details leaves the card open"
  ix=$(row_index "$today" "Design review")
  [ "$ix" -ge 0 ] || fail "Design review is not on today"
  repeat_key "$ix" tab         # on to the timed row (it has a location and a description)
  key return
  shot "popover-timed-$dec" "$CLOCK_GEOM"
  key escape escape            # out of the details, then the list's Escape closes the card
  check "$([ "$(panel)" = "" ] && echo 1 || echo 0)" "$dec: Escape from the list closes the card"
  agenda_open
  repeat_key 2 right           # two days on: the all-day "Trip to Kyoto" (a multi-day event)
  ix=$(row_index "$(day_key 2)" "Trip to Kyoto")
  [ "$ix" -ge 0 ] || fail "Trip to Kyoto is not on $(day_key 2)"
  repeat_key "$((ix + 1))" tab
  key return
  shot "popover-trip-$dec" "$CLOCK_GEOM"
  key escape escape
  agenda_open
  repeat_key 3 right           # three days on: the timed "Night train", which runs over a night
  ix=$(row_index "$(day_key 3)" "Night train")
  [ "$ix" -ge 0 ] || fail "Night train is not on $(day_key 3)"
  repeat_key "$((ix + 1))" tab
  key return
  shot "popover-night-$dec" "$CLOCK_GEOM"
  key escape escape
  n=13                         # an empty day: the first weekend day from eight days on (sprint planning is on +7)
  for x in 8 9 10 11 12 13; do n=$x; [ "$(date -d "+$x days" +%u)" -ge 6 ] && break; done
  agenda_open
  repeat_key "$n" right
  shot "clock-empty-$dec" "$CLOCK_GEOM"
  agenda_close
  agenda_open
  key right                    # tomorrow: the agenda follows the selected day (dinner at 19:00)
  shot "clock-tomorrow-$dec" "$CLOCK_GEOM"
  # I203: the sixth row comes and goes with the month. A week's press (down) from tomorrow crosses into next month, and a day's
  # press (up) from its first week crosses back; the bursts show the grid's box and the agenda easing together.
  c=$(( ( $(days_to_next_month) + 5 ) / 7 ))
  repeat_key $(( c - 1 )) down
  burst "$OUT/clock-grow-$dec" "40 120 250" "$CLOCK_GEOM" key down
  sleep 1.5
  shot "clock-next-$dec" "$CLOCK_GEOM"
  burst "$OUT/clock-collapse-$dec" "40 120 250" "$CLOCK_GEOM" key up
  sleep 1.5
  shot "clock-back-$dec" "$CLOCK_GEOM"
  key escape                   # from the month grid, Escape goes on to the card, which closes
  check "$([ "$(panel)" = "" ] && echo 1 || echo 0)" "$dec: Escape from the month grid closes the card"
  agenda_close
}

for DECOR in $DECORS; do
  echo "== $DECOR: folder + feed"
  write_fixtures
  start_feed
  start_all "$DECOR" 1
  wait_doc 'd.get("state") == "ready" and len(src) == 2 and src[1].get("state") == "ready"' 30
  check "$(doc_is 'd.get("state") == "ready" and src[0].get("kind") == "folder" and src[1].get("kind") == "feed" and src[1].get("name") == "Team"' && echo 1 || echo 0)" "$DECOR: both sources ready"
  check "$(doc_is '"Bunka no hi" in t and "Design review" in t and "Team lunch" in t and t[0] == "Bunka no hi"' && echo 1 || echo 0)" "$DECOR: today lists the folder's and the feed's events, all-day first"
  check "$(doc_is 'not any("127.0.0.1" in json.dumps(s) for s in src)' && echo 1 || echo 0)" "$DECOR: the feed address is not in the document"
  check "$(doc_is '[e for e in d["days"][d["today"]] if e["title"] == "Design review"][0].get("description", "").startswith("Bring the Q4 deck.\nLink:")' && echo 1 || echo 0)" "$DECOR: the event's description is in the document (row 410)"
  check "$(doc_is '"description" not in [e for e in d["days"][d["today"]] if e["title"] == "Bunka no hi"][0]' && echo 1 || echo 0)" "$DECOR: an event without a description has none in the document"
  shot "desk-$DECOR" "$DESK_GEOM"
  shot "bar-$DECOR" "$BAR_GEOM"
  K act island.expand >/dev/null || fail "island.expand failed"
  shot "clock-$DECOR" "$CLOCK_GEOM"
  K act ui.close '{}' >/dev/null 2>&1 || true
  agenda_steps "$DECOR"

  echo "== $DECOR: the feed goes away"
  stop_feed
  K act calendar.refresh '{}' >/dev/null || fail "calendar.refresh failed"
  wait_doc 'src[1].get("state") == "offline"' 30
  check "$(doc_is 'src[1].get("state") == "offline" and src[1].get("fetched_at") and "Team lunch" in t' && echo 1 || echo 0)" "$DECOR offline: the copy stays, with its age"
  shot "desk-offline-$DECOR" "$DESK_GEOM"

  echo "== $DECOR: no calendar set"
  start_all "$DECOR" 0
  wait_doc 'd.get("state") == "none"' 20
  check "$(doc_is 'd.get("state") == "none" and d.get("reason") == "mod-calendar.no_source"' && echo 1 || echo 0)" "$DECOR none: the document says no calendar is set"
  K act island.expand >/dev/null || fail "island.expand failed"
  shot "clock-nosource-$DECOR" "$CLOCK_GEOM"
  K act ui.close '{}' >/dev/null 2>&1 || true
done

# The dark scheme, then Japanese (the locale of kurashid's environment, as test-stage does it): the timed event's
# details in each, and the night train's in Japanese, plus the agenda.
echo "== dark, then ja (sekai)"
write_fixtures
start_feed
EXTRA_CFG='theme.colors.scheme = "dark"' start_all sekai 1
wait_doc 'd.get("state") == "ready"' 30
ix=$(row_index "$(ipc mod.calendar | jq -r .today)" "Design review")
agenda_open
repeat_key "$((ix + 1))" tab
key return
shot "popover-timed-sekai-dark" "$CLOCK_GEOM"
key escape escape
unset EXTRA_CFG
KLOCALE=ja_JP.UTF-8 start_all sekai 1
wait_doc 'd.get("state") == "ready"' 30
check "$([ "$(ipc i18n | jq -r .locale)" = ja ] && echo 1 || echo 0)" "ja: the frontend's locale is ja"
FIRST_DOW=0   # Japanese weeks start on Sunday (clock.week_start auto)
ix=$(row_index "$(ipc mod.calendar | jq -r .today)" "Design review")
agenda_open
shot "clock-ja" "$CLOCK_GEOM"
repeat_key "$((ix + 1))" tab
key return
shot "popover-timed-ja" "$CLOCK_GEOM"
key escape escape
agenda_open
repeat_key 3 right
ix=$(row_index "$(day_key 3)" "Night train")
repeat_key "$((ix + 1))" tab
key return
shot "popover-night-ja" "$CLOCK_GEOM"
key escape escape
# I203: the next month in Japanese weeks (they start on Sunday, so November 2026 has five rows; the card's agenda is below).
agenda_open
repeat_key "$(( ( $(days_to_next_month) + 6 ) / 7 ))" down
shot "clock-ja-next" "$CLOCK_GEOM"
key escape
stop_shell
stop_daemon

# The bar widget's click opens the clock card (CONTRACT-CHANGE row 203). Row 412's fallback (a refused {face: clock} falls back to
# island.expand {}) is reached when the list leaves the clock out (K68; the step after this one, row 454).
echo "== the bar widget's click opens the clock card"
start_all sekai 1
sleep 1.5
timeout 20 python3 -I "$ROOT/tools/bench/wl_pointer.py" click 2300 15 left >/dev/null 2>&1 || true
sleep 1.5
check "$([ "$(panel)" = island ] && echo 1 || echo 0)" "the bar widget's click opens the island card (panel $(panel))"
face=$(ipc runtime.ui | jq -r .face)
check "$([ "$face" = clock ] && echo 1 || echo 0)" "the bar widget's click shows the clock face (got $face)"
shot "widget-click-sekai" "880,0 800x720"
stop_shell
stop_daemon

# Row 454 (K68): a list that leaves the clock out refuses `island.expand {face: clock}` (`invalid`), so the widget's click
# opens the island's own face instead, and the card shows the face the island shows.
echo "== a list without the clock: the widget's click opens the island's own face"
EXTRA_CFG=$'[island.main]\nfaces = ["media"]' start_all sekai 1
sleep 1.5
timeout 20 python3 -I "$ROOT/tools/bench/wl_pointer.py" click 2300 15 left >/dev/null 2>&1 || true
sleep 1.5
shown=$(ipc runtime.island.main | jq -r .face)
card=$(ipc runtime.ui | jq -r .face)
check "$([ "$(panel)" = island ] && echo 1 || echo 0)" "the widget's click opens the island card without the clock (panel $(panel))"
check "$([ "$shown" != clock ] && [ "$card" = "$shown" ] && echo 1 || echo 0)" "the card opens on the shown face (shown $shown, card $card)"

# W110 (docs/MODS.md "Day marks"): with the other mods that mark days on — screen time, health (its demo data), Anki and
# weather — a fresh config marks only the calendar's events and the legend names only them; switching a mod's marks on
# (its own setting) draws them and the legend names them. ClockView logs what it marks (KURASHI_CLOCK_DEBUG, test only).
echo "== day marks: only the calendar's by default, the others when switched on"
marks_line() { grep -a 'clock-marks on=' "$R/qs.log" | tail -1 | sed 's/.*clock-marks //'; }
wait_marks() { local i; for i in $(seq 40); do marks_line | grep -q "$1" && return 0; sleep 0.25; done; return 0; }
export KURASHI_CLOCK_DEBUG=1
start_all sekai 1
unset KURASHI_CLOCK_DEBUG
for m in screentime health anki weather; do K act mod.enable "{\"id\": \"$m\"}" >/dev/null 2>&1 || true; done
wait_doc 'd.get("state") == "ready"' 30
sleep 2
K act island.expand '{"face": "clock"}' >/dev/null || fail "island.expand {face: clock} failed"
wait_marks 'on=calendar '
check "$(marks_line | grep -q '^on=calendar labels=Events$' && echo 1 || echo 0)" "day marks: a fresh config marks only the calendar's events, the legend says Events (got: $(marks_line))"
shot "clock-marks-default" "$CLOCK_GEOM"
K set mods.screentime.daymarks true >/dev/null || fail "setting screen time's marks failed"
K set mods.health.daymarks true >/dev/null || fail "setting health's marks failed"
wait_marks 'health,screentime'
check "$(marks_line | grep -q '^on=calendar,health,screentime ' && echo 1 || echo 0)" "day marks: switched on, health's and screen time's marks are drawn (got: $(marks_line))"
check "$(marks_line | grep -q 'Sleep score' && marks_line | grep -q 'Screen time' && echo 1 || echo 0)" "day marks: the legend names the marks switched on"
shot "clock-marks-on" "$CLOCK_GEOM"
K set mods.health.daymarks false >/dev/null || true
wait_marks 'on=calendar,screentime '
check "$(marks_line | grep -q '^on=calendar,screentime ' && echo 1 || echo 0)" "day marks: switched off again, health's marks go (got: $(marks_line))"
K act ui.close '{}' >/dev/null 2>&1 || true
stop_shell
stop_daemon

if grep -Eq 'ReferenceError|TypeError|binding loop|is not a function|is not defined|is not a type' "$R/qs.log" 2>/dev/null; then
  echo "QML errors in qs.log: $(grep -E 'ReferenceError|TypeError|binding loop|is not a function|is not defined|is not a type' "$R/qs.log" | head -5)" >&2
  FAILS=$((FAILS + 1))
fi
if grep -Ei 'mods/calendar' "$R/qs.log" 2>/dev/null | grep -Eiq 'warn|error'; then
  echo "QML warnings from the calendar mod: $(grep -Ei 'mods/calendar' "$R/qs.log" | grep -Ei 'warn|error' | head -5)" >&2
  FAILS=$((FAILS + 1))
fi
if grep -q panicked "$R/kurashid.log" 2>/dev/null; then
  echo "kurashid panicked (see $R/kurashid.log)" >&2
  FAILS=$((FAILS + 1))
fi
echo "checks: $((CHECKS - FAILS < 0 ? 0 : CHECKS - FAILS)) of $CHECKS"
[ "$FAILS" -eq 0 ] || fail "$FAILS failure(s); logs in $R, screenshots in $OUT"
echo "ok: screenshots in $OUT"
