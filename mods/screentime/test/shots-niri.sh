#!/usr/bin/env bash
# Screen time on nested niri (W104; the lead platform: tools/bench/niri-sandbox.sh), for review against
# docs/ux/screen-time.md: the real kurashid and frontend, two weeks of history seeded into the sandbox's data home, two
# foot windows counted live. For each scheme (dark, light): the glance, the peek (pointer on the glance), the panel's
# Day and Week, a past day opened from the week, the desk card. Evidence to look at; it fails only when the mod is not
# served or the frontend logs a QML problem from the mod. Shots in mods/screentime/shots/niri/.
#   nix develop -c mods/screentime/test/shots-niri.sh
set -uo pipefail
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
export KURASHI_NIRI_SB_NAME=${KURASHI_NIRI_SB_NAME:-${KURASHI_SB_PREFIX:-}w104-screentime-niri}
export KURASHI_NIRI_SB_OUT=${KURASHI_NIRI_SB_OUT:-/tmp/kurashi-w104-niri}
SB="$ROOT/tools/bench/niri-sandbox.sh"
SHOTS=$ROOT/mods/screentime/shots/niri
SEED=$KURASHI_NIRI_SB_OUT/seed
mkdir -p "$SHOTS" "$SEED/kurashi/screentime/history"
trap '"$SB" stop > /dev/null 2>&1' EXIT
die() { echo "shots-niri: FAIL: $*" >&2; exit 1; }

# Two weeks before today, a working rhythm: a browser, a terminal, files, a chat; quieter at the weekend.
python3 -I - "$SEED/kurashi/screentime/history" <<'PY'
import datetime, json, os, random, sys
out = sys.argv[1]
random.seed(7)
today = datetime.date.today()
months = {}
for back in range(1, 15):
    d = today - datetime.timedelta(days=back)
    weekend = d.weekday() >= 5
    apps = {
        "firefox": random.randint(40, 150) * 60_000,
        "foot": (random.randint(5, 30) if weekend else random.randint(60, 180)) * 60_000,
        "org.gnome.Nautilus": random.randint(3, 25) * 60_000,
        "org.telegram.desktop": random.randint(5, 40) * 60_000,
        "mpv": random.randint(0, 60) * 60_000,
    }
    total = sum(apps.values()) + 4 * 60_000
    hours = [0] * 24
    spread = [8, 9, 10, 11, 13, 14, 15, 16, 17, 20, 21] if not weekend else [10, 11, 14, 15, 20, 21, 22]
    for i, h in enumerate(spread):
        hours[h] = total // len(spread) + (total % len(spread) if i == 0 else 0)
    first = int(datetime.datetime.combine(d, datetime.time(spread[0], random.randint(0, 40))).timestamp() * 1000)
    last = int(datetime.datetime.combine(d, datetime.time(spread[-1], random.randint(10, 55))).timestamp() * 1000)
    day = {"date": d.isoformat(), "total_ms": total, "bare_ms": 4 * 60_000, "awake_ms": apps["mpv"], "apps": apps,
           "hours": hours, "pickups": random.randint(5, 14), "unlocks": random.randint(2, 6), "first_ms": first,
           "last_ms": last, "longest_ms": random.randint(40, 110) * 60_000}
    months.setdefault(d.strftime("%Y-%m"), []).append(day)
for m, days in months.items():
    with open(os.path.join(out, m + ".json"), "w") as f:
        json.dump(sorted(days, key=lambda x: x["date"]), f)
PY
export KURASHI_NIRI_SB_SEED=$SEED
magick -size 1920x1080 gradient:'#8aa6b8-#d6c6a6' "$KURASHI_NIRI_SB_OUT/wall.png" || die "magick"

conf() { # conf <scheme>
  cat > "$KURASHI_NIRI_SB_OUT/config.toml" <<TOML
idle.enabled = true
idle.dim_after = 7200
idle.lock_after = 7200
idle.screen_off_after = 7200
theme.style = "sekai"
theme.colors.scheme = "$1"
theme.motion.profile = "none"
desktop.enabled = true
mods.loaded = ["screentime"]
mods.enabled = ["screentime"]
mods.screentime.daily_limit = 240
mods.screentime.limits = [{ app = "firefox", minutes = 90 }]
edges.top.start = ["workspaces"]
edges.top.center = ["island"]
edges.top.end = ["mod:screentime:screentime", "clock"]
TOML
}

conf dark
"$SB" start "$KURASHI_NIRI_SB_OUT/config.toml" "$KURASHI_NIRI_SB_OUT/wall.png" || die "the sandbox did not start"
for _ in $(seq 40); do "$SB" act ping > /dev/null 2>&1 && break; sleep 0.25; done
for _ in $(seq 40); do "$SB" act act screentime.week '{}' > /dev/null 2>&1 && break; sleep 0.25; done
"$SB" act act screentime.week '{}' > /dev/null 2>&1 || die "mod.screentime is not served"
"$SB" spawn foot --app-id=foot
sleep 2
"$SB" spawn foot --app-id=firefox
sleep 6

take() { # take <scheme>
  local s=$1
  "$SB" shot "$s-bar" "1300,0 620x40" 1
  "$SB" move 1795 14; sleep 2
  "$SB" shot "$s-peek" "1300,0 620x420" 1
  "$SB" move 960 700; sleep 0.5
  "$SB" act act screentime.show '{"tab": "day"}' > /dev/null; sleep 1.5
  "$SB" shot "$s-day" "1000,30 920x1040" 1
  "$SB" act act screentime.show '{"tab": "week"}' > /dev/null; sleep 1.5
  "$SB" shot "$s-week" "1000,30 920x1040" 1
  local past
  past=$(date -d "-3 days" +%F)
  "$SB" act act screentime.show "{\"tab\": \"day\", \"date\": \"$past\"}" > /dev/null; sleep 1.5
  "$SB" shot "$s-past-day" "1000,30 920x1040" 1
  "$SB" act act ui.close '{}' > /dev/null 2>&1; sleep 1
  "$SB" niri action focus-workspace 3 > /dev/null 2>&1; sleep 1
  "$SB" shot "$s-desk" "" 0.5
  "$SB" niri action focus-workspace 1 > /dev/null 2>&1; sleep 0.5
}
take dark
conf light
"$SB" config "$KURASHI_NIRI_SB_OUT/config.toml"
sleep 2
take light
cp "$KURASHI_NIRI_SB_OUT"/shots/*.png "$SHOTS/" 2>/dev/null || true
if "$SB" log 400 2>/dev/null | grep -a 'mods/screentime' | grep -Eiq 'warn|error|Reference|TypeError|loop|Cannot'; then
  "$SB" log 400 | grep -a 'mods/screentime' | head -10 >&2
  die "the frontend logged a QML problem from the mod"
fi
echo "shots-niri: shots in $SHOTS"
