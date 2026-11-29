#!/usr/bin/env bash
# The health mod's views in the REAL shell (W100, docs/ux/health.md "Definition of done"), invisibly: the real kurashid
# and the real Quickshell frontend in the headless sway sandbox (motion off), the mod on with its demo source, the glance
# in the bar's end zone, the desk on. Checks, each read back from the daemon's documents or the screen's pixels:
#   1. the glance draws the chosen figures (heart rate and Body Battery in their data colours), and follows the choice
#      (`mods.health.glance = ["stress"]`: the warm colour, no heart);
#   2. the peek shows (the card's figures under the glance);
#   3. `health.show {tab}` opens the panel on each of the five tabs (runtime.ui names the panel, the live document the
#      tab, and each tab draws differently);
#   4. live heart rate switched on from the quick tile shows a beat (`state = on`, a bpm in the document);
#   5. `health.privacy` hides the figures (the document says so; the glance's meters are gone);
#   6. `health.breath.start` raises the health face on the Island;
#   7. the morning brief shows on the Island, and Esc in its card dismisses it for the day;
#   8. `health.ask` with no AI mod is refused with its own words (`mod-health.ask.no_ai`, which the en catalogue has);
#   9. Garmin as the source with no key in the keyring (K170): the panel's connect card, Garmin's own words for it, the
#      document's `source.garmin` (unverified), and the Mods document's work-in-progress mark; then back to the demo;
#  10. no QML warning or error in qs.log; no panic in kurashid's log.
# Shots (mods/health/shots/suite-*.png) are for the record; the review shots are taken on nested niri.
#   KURASHI_BIN_DIR=<dir with kurashid and kurashi> timeout 600 nix develop -c mods/health/test-health.sh [sandbox-name]
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
. "$ROOT/frontend/test-lib.sh"
TEST=test-health
NAME=${1:-w100-health}
BIN=${KURASHI_BIN_DIR:-${CARGO_TARGET_DIR:-$ROOT/target}/debug}
OUT=$ROOT/mods/health/shots
# Layout px of the 2560 x 1440 headless output: the bar is the top strip, the Stage card under it.
BAR_GEOM="0,0 2560x40"
# The end zone of the bar (the glance and the clock): the pixel counts look only there, inside the bar's pill.
END_X=1900
END_GEOM="$END_X,8 660x24"
CARD_GEOM=${CARD_GEOM:-"1500,30 1060x900"}
ISLAND_GEOM="1080,0 400x44"
# The live heart rate tile: the quick card hangs from the Island, the mod's tile is the last of its grid (sekai: the
# left column under Record; override per look).
TILE_X=${TILE_X:-1184}
TILE_Y=${TILE_Y:-434}
QUICK_GEOM="1000,30 560x700"
mkdir -p "$OUT"

# The real shell (frontend/test-lib.sh, I646): config, state, data, cache and HOME of the sandbox's own (an export lands
# in $HOME, never the user's).
real_sandbox "$NAME"
trap real_stop EXIT

cat > "$XDG_CONFIG_HOME/kurashi/config.toml" <<TOML
[idle]
enabled = false
[theme]
style = "sekai"
[theme.colors]
scheme = "dark"
[theme.motion]
profile = "none"
[desktop]
enabled = true
[edges.top]
start = ["workspaces"]
center = ["island"]
end = ["mod:health:health", "clock"]
TOML
# Enabled once the daemon's services are up (the mod uses svc.idle), and before the shell starts, so its first
# subscription finds the documents.
real_daemon health
real_frontend
# The demo's first fetch happens with the first viewer (the glance).
wait_until 20 is mod.health '(d.get("source") or {}).get("state") == "ok" and "hr" in (d.get("metrics") or {})' \
  || die "the demo source did not fetch"

# The tokens of the data colours, for the pixel checks.
TOK=$(tk_ipc tokens color.data.1 color.data.2 color.data.3 color.data.4)
echo "data colours: $TOK"
# count <region> <data index>: pixels within 24 of that data colour in the region now (grim -t ppm).
cat > "$W/count.py" <<'PY'
import json, os, sys
sys.path.insert(0, os.environ["KIT"])
from px import read_ppm, pixel, near
w, h, px = read_ppm(sys.argv[1])
tok = json.loads(sys.argv[2])
ref = tok[int(sys.argv[3]) - 1].lstrip("#")
ref = tuple(int(ref[i:i + 2], 16) for i in (0, 2, 4))
n = sum(1 for y in range(h) for x in range(w) if near(pixel(w, px, x, y), ref, 24))
xs = [x for y in range(h) for x in range(w) if near(pixel(w, px, x, y), ref, 24)]
print(n, min(xs) if xs else -1)
PY
count() { grim -t ppm -g "$1" "$W/c.ppm" && KIT=$KIT python3 -I "$W/count.py" "$W/c.ppm" "$TOK" "$2"; }
shot() { grim -g "$2" "$OUT/suite-$1.png"; echo "shot suite-$1"; }

echo "-- 1. the glance: heart rate and Body Battery, then stress alone"
wait_settled 5 0.6 "$BAR_GEOM"
read -r HEART HX <<< "$(count "$END_GEOM" 4)"
read -r BATT _ <<< "$(count "$END_GEOM" 2)"
ok "$([ "$HEART" -gt 20 ] && [ "$BATT" -gt 20 ] && echo 1 || echo 0)" "glance: the heart ($HEART px) and Body Battery ($BATT px) are drawn"
shot glance "1900,0 660x40"
K set mods.health.glance '["stress"]' >/dev/null
wait_until 10 is mod.health 'd.get("glance") == ["stress"]' || true
wait_settled 5 0.6 "$BAR_GEOM"
read -r HEART2 _ <<< "$(count "$END_GEOM" 4)"
read -r WARM _ <<< "$(count "$END_GEOM" 3)"
ok "$([ "$WARM" -gt 15 ] && [ "$HEART2" -lt 5 ] && echo 1 || echo 0)" "glance: the choice is followed (stress $WARM px, heart $HEART2 px)"
K set mods.health.glance '["hr", "body_battery"]' >/dev/null
wait_until 10 is mod.health 'd.get("glance") == ["hr", "body_battery"]' || true
wait_settled 5 0.6 "$BAR_GEOM"
read -r _ HX <<< "$(count "$END_GEOM" 4)"
HX=$((END_X + HX))
echo "the glance's heart at x=$HX"

echo "-- 2. the peek"
K act ui.peek "{\"source\": \"mod:health:health\", \"output\": \"HEADLESS-1\", \"x\": $((HX - 40)), \"w\": 200}" >/dev/null || true
wait_until 5 is runtime.ui '(d.get("peek") or {}).get("source") == "mod:health:health"' || true
wait_settled 5 0.6
read -r PEEK1 _ <<< "$(count "1600,40 960x500" 1)"
ok "$([ "$PEEK1" -gt 30 ] && echo 1 || echo 0)" "peek: the card's figures show under the glance ($PEEK1 px of the cool data colour)"
shot peek "1600,40 960x500"
K act ui.peek '{}' >/dev/null || true

echo "-- 3. the panel on each tab"
HASHES=""
for tab in today sleep training trends week; do
  K act ui.close '{}' >/dev/null 2>&1 || true
  wait_until 5 is runtime.ui 'd.get("panel", "") == ""' || true
  K act health.show "{\"tab\": \"$tab\"}" >/dev/null || true
  ok=$(holds wait_until 5 is runtime.ui 'd.get("panel") == "mod:health:health"')
  okt=$(holds is mod.health.live "(d.get('view') or {}).get('tab') == '$tab'")
  wait_settled 6 0.6 "$CARD_GEOM"
  HASHES="$HASHES $(_tl_screen "$CARD_GEOM" | cut -d' ' -f1)"
  ok "$([ "$ok$okt" = 11 ] && echo 1 || echo 0)" "panel: health.show opens the $tab tab"
  shot "panel-$tab" "$CARD_GEOM"
done
DISTINCT=$(echo "$HASHES" | tr ' ' '\n' | grep -v '^$' | sort -u | wc -l)
ok "$([ "$DISTINCT" -eq 5 ] && echo 1 || echo 0)" "panel: the five tabs draw five different cards ($DISTINCT)"
K act ui.close '{}' >/dev/null 2>&1 || true

echo "-- 4. live heart rate from the quick tile"
K act quick.toggle '{}' >/dev/null || true
wait_until 5 is runtime.ui 'd.get("panel") == "quick"' || true
wait_settled 5 0.6
shot quick "$QUICK_GEOM"
timeout 30 python3 -I "$ROOT/tools/bench/wl_pointer.py" click "$TILE_X" "$TILE_Y" left >> "$R/keys.log" 2>&1 || true
ok "$(holds wait_until 10 is mod.health.live '(d.get("live") or {}).get("state") == "on" and (d.get("live") or {}).get("hr", 0) > 30')" "live: the tile switches it on, a beat in bpm"
wait_settled 4 0.6
shot quick-live "$QUICK_GEOM"
K act ui.close '{}' >/dev/null 2>&1 || true

echo "-- 5. privacy"
wait_settled 5 0.6 "$BAR_GEOM"
read -r BATT_OPEN _ <<< "$(count "$END_GEOM" 2)"
K act health.privacy '{"on": true}' >/dev/null
ok "$(holds wait_until 5 is mod.health.live '(d.get("privacy") or {}).get("hidden") is True')" "privacy: the document says hidden"
wait_settled 5 0.6 "$BAR_GEOM"
read -r BATT_HID _ <<< "$(count "$END_GEOM" 2)"
ok "$([ "$BATT_HID" -lt "$BATT_OPEN" ] && echo 1 || echo 0)" "privacy: the glance's figures turn into ••• (Body Battery ink $BATT_OPEN → $BATT_HID px)"
shot glance-hidden "1900,0 660x40"
K act health.privacy '{"on": false}' >/dev/null

echo "-- 6. the breath raises the face"
K act health.breath.start '{"rounds": 2}' >/dev/null
ok "$(holds wait_until 5 is runtime.island.main 'd.get("face") == "health"')" "breath: the Island shows the health face"
wait_settled 4 0.6 "$ISLAND_GEOM"
shot island-breath "$ISLAND_GEOM"
K act health.breath.stop '{}' >/dev/null

echo "-- 7. the morning brief, and Esc"
K act health.brief.show '{}' >/dev/null
ok "$(holds wait_until 5 is mod.health.live '(d.get("brief") or {}).get("due") is True')" "brief: due after health.brief.show"
ok "$(holds wait_until 5 is runtime.island.main 'd.get("face") == "health"')" "brief: the Island shows it"
K act island.expand '{"face": "health"}' >/dev/null || true
wait_until 5 is runtime.ui 'd.get("face") == "health"' || true
wait_settled 5 0.6
shot brief "1000,0 560x600"
# The card takes the keyboard on a click (OnDemand): a click on its title, then Esc.
timeout 30 python3 -I "$ROOT/tools/bench/wl_pointer.py" click "${BRIEF_X:-1170}" "${BRIEF_Y:-62}" left >> "$R/keys.log" 2>&1 || true
sleep 0.5
timeout 30 python3 -I "$ROOT/tools/bench/wl_keys.py" escape >> "$R/keys.log" 2>&1 || true
ok "$(holds wait_until 5 is mod.health.live '(d.get("brief") or {}).get("due") is not True')" "brief: Esc in its card dismisses it"
ok "$(holds wait_until 5 is runtime.ui 'd.get("panel", "") == ""')" "brief: Esc closes the card"

echo "-- 8. ask about my week, with no AI mod"
REPLY=$(tk_ipc act health.ask '{"text": "Why was Tuesday stressful?"}' 2>&1 || true)
echo "reply: $REPLY"
ok "$(case "$REPLY" in *mod-health.ask.no_ai*) echo 1 ;; *) echo 0 ;; esac)" "ask: refused with mod-health.ask.no_ai"
ok "$(holds grep -q '^"mod-health.ask.no_ai"' "$ROOT/i18n/en/mod-health.toml")" "ask: the refusal has its words"

echo "-- 9. Garmin with no key (K170): the connect card, and the work-in-progress mark"
K act ui.close '{}' >/dev/null 2>&1 || true
K set mods.health.source '"garmin"' >/dev/null
K act health.show '{"tab": "today"}' >/dev/null || true
ok "$(holds wait_until 15 is mod.health '(s := d.get("source") or {}).get("id") == "garmin" and str(s.get("reason", "")).startswith("mod-health.garmin.")')" "garmin: no key is said in Garmin's own words"
ok "$(holds is mod.health '(g := (d.get("source") or {}).get("garmin") or {}).get("unverified") is True and g.get("key") != "set"')" "garmin: the document says the key is not there and the reading unverified"
wait_settled 6 0.6 "$CARD_GEOM"
shot panel-garmin "$CARD_GEOM"
ok "$(holds is mods 'any(m.get("id") == "health" and m.get("preview") is True for m in d.get("mods", []))')" "mods: health is marked work in progress"
K set mods.health.source '"demo"' >/dev/null
wait_until 10 is mod.health 'd.get("demo") is True' || true

echo "-- 10. the logs"
QML_ALL=1 real_verdict health
