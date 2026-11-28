#!/usr/bin/env bash
# The Automations mod in the REAL shell (W105, docs/ux/automations.md "Definition of done" 4), invisibly: the real
# kurashid and the real Quickshell frontend in the headless sway sandbox (motion off). Checks, each read back from the
# daemon's documents or the screen:
#   1. the mod comes up with its rule ready, following only what the rule reads (svc.workspaces);
#   2. a rule fires on a window opening and runs its action (foot opens → do-not-disturb on), and When it ends runs
#      when the window closes (do-not-disturb off) — each run in the log with its cause;
#   3. two rules that set each other off (a ping-pong on do-not-disturb) are cut as a loop, and the flipping stops;
#   4. the panel opens (`automations.open`) on the rule list and the log; the shots are for the record (review on niri);
#   5. no QML warning from the mod, no panic in kurashid's log.
#   KURASHI_BIN_DIR=<dir with kurashid and kurashi> timeout 600 nix develop -c mods/automations/test/test-automations.sh [sandbox-name]
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
. "$ROOT/frontend/test-lib.sh"
NAME=${1:-w105-automations}
BIN=${KURASHI_BIN_DIR:-${CARGO_TARGET_DIR:-$ROOT/target}/debug}
OUT=$ROOT/mods/automations/shots
CARD_GEOM=${CARD_GEOM:-"900,120 760x900"}
FAILS=0 CHECKS=0 PIDS=()
mkdir -p "$OUT"
die() { echo "test-automations: $*" >&2; exit 1; }
# A check: its outcome (1 or 0, from `holds`) and what it says.
ok() {
  CHECKS=$((CHECKS + 1))
  [ "$1" = 1 ] && { echo "ok: $2"; return; }
  echo "FAIL: $2"
  FAILS=$((FAILS + 1))
}
holds() { if "$@"; then echo 1; else echo 0; fi; }
stop_all() {
  swaymsg '[app_id="foot"] kill' >/dev/null 2>&1 || true
  for p in "${PIDS[@]}"; do kill "$p" 2>/dev/null || true; wait "$p" 2>/dev/null || true; done
  "$ROOT/tools/bench/sandbox.sh" stop "$NAME" >/dev/null || true
}

# The sandbox, its own homes, the binaries copied in (a rebuild meanwhile does not change what runs).
eval "$("$ROOT/tools/bench/sandbox.sh" start "$NAME")"
trap stop_all EXIT
R=$XDG_RUNTIME_DIR W=$XDG_RUNTIME_DIR/work
# A fresh state: the saved truths and the log of an earlier run would set rules off at start.
rm -rf "$R/xdg/state"
export HOME=$R/home KURASHI_DATA_DIR=$ROOT XDG_CONFIG_HOME=$R/xdg/config XDG_STATE_HOME=$R/xdg/state
export XDG_DATA_HOME=$R/xdg/data XDG_CACHE_HOME=$R/xdg/cache
mkdir -p "$W" "$R/kurashi" "$HOME" "$XDG_CONFIG_HOME/kurashi" "$XDG_STATE_HOME" "$XDG_DATA_HOME" "$XDG_CACHE_HOME"
cp "$BIN/kurashid" "$BIN/kurashi" "$W/"
rm -f "$R/kurashid.log" "$R/qs.log"
wait_until 30 swaymsg -t get_outputs >/dev/null 2>&1 || die "the headless compositor does not answer (see $R/sway.log)"
K() { timeout 15 "$W/kurashi" "$@"; }
is() { tk_ipc "$1" | python3 -c "import json,sys; d = json.load(sys.stdin) or {}; sys.exit(0 if ($2) else 1)" 2>/dev/null; }
rule_is() { is mod.automations "any(r.get('id') == '$1' and ($2) for r in d.get('rules', []))"; }
logged() { is mod.automations "any(e.get('rule') == '$1' and e.get('outcome') == '$2' for e in d.get('log', []))"; }

# The config: one rule — while foot has a window, do-not-disturb is on — then the look (motion off, no idle lock).
cat > "$XDG_CONFIG_HOME/kurashi/config.toml" <<'TOML'
theme.motion.profile = "none"
idle.enabled = false
theme.colors.scheme = "dark"
theme.style = "sekai"
edges.top.end = ["clock"]

[[mods.automations.rules]]
id = "foot-quiet"
name = "Quiet while foot is open"
enabled = true
when = "app foot"
only_if = ""
then = "notify.dnd {\"on\":true}"
else = "notify.dnd {\"on\":false}"
ask = false
TOML
env LC_ALL=en_US.UTF-8 LANG=en_US.UTF-8 DBUS_SYSTEM_BUS_ADDRESS="unix:path=$R/no-system-bus" \
  PULSE_SERVER="unix:$R/no-pulse/native" "$W/kurashid" >> "$R/kurashid.log" 2>&1 &
PIDS+=($!)
wait_until 15 K ping >/dev/null 2>&1 || die "kurashid did not come up (see $R/kurashid.log)"
K act mod.enable '{"id": "automations"}' >/dev/null || die "mod.enable automations failed"
wait_until 20 is mod.automations 'd.get("available") is True' || die "mod.automations is not served"

echo "-- 1. the rule is ready"
ok "$(holds wait_until 10 rule_is foot-quiet 'r.get("state") == "ready" and r.get("truth") is False')" "ready: foot has no window, When is false"
ok "$(holds is mod.automations 'd.get("following") == ["svc.workspaces"]')" "Ma: it follows exactly what its rule reads"
ok "$(holds is svc.notifications 'd.get("dnd") is False')" "do-not-disturb is off before"

# The frontend, for the panel and its warnings: started once the screen has its colour, judged by the log going quiet.
swaymsg output '*' bg '#8fb8c8' solid_color >/dev/null 2>&1 || true
since=$(log_size "$R/qs.log")
shown=$(screen_hash)
env -u KURASHI_SOCKET LC_ALL=en_US.UTF-8 LANG=en_US.UTF-8 qs -p "$ROOT/frontend" >> "$R/qs.log" 2>&1 &
PIDS+=($!)
wait_frontend "$R/qs.log" "$since" 20 0.6 "$shown" || die "the frontend did not load (see $R/qs.log)"

echo "-- 2. a window opens: the rule runs; it closes: When it ends runs"
swaymsg exec 'foot --app-id foot sh -c "sleep 600"' >/dev/null
ok "$(holds wait_until 20 is svc.workspaces 'any(w.get("app_id") == "foot" for w in d.get("windows", []))')" "foot's window is in svc.workspaces"
ok "$(holds wait_until 10 is svc.notifications 'd.get("dnd") is True')" "the rule turned do-not-disturb on"
ok "$(holds wait_until 10 logged foot-quiet ran)" "the log has the run"
ok "$(holds is mod.automations '(d.get("log") or [{}])[0].get("cause", {}).get("doc") == "svc.workspaces"')" "its cause is the window list"
swaymsg '[app_id="foot"] kill' >/dev/null
ok "$(holds wait_until 10 is svc.notifications 'd.get("dnd") is False')" "foot closed: When it ends turned it off"
ok "$(holds wait_until 10 logged foot-quiet ended)" "the log has the end"

dump() { tk_ipc mod.automations | python3 -c "import json,sys; d=json.load(sys.stdin); [print(\"  log:\", e.get(\"at_ms\"), e.get(\"rule\"), e.get(\"kind\"), e.get(\"outcome\"), e.get(\"cause\"), e.get(\"detail\", \"\"), e.get(\"steps\", \"\")) for e in d.get(\"log\", [])]; [print(\"  rule:\", r.get(\"id\"), r.get(\"state\"), r.get(\"truth\"), r.get(\"reason\", \"\")) for r in d.get(\"rules\", [])]"; }
[ "$FAILS" = 0 ] || dump
echo "-- 3. two rules that set each other off are cut as a loop"
K set mods.automations.rules '[
 {"id": "a", "name": "A", "enabled": true, "when": "doc svc.notifications:dnd = true", "only_if": "", "then": "notify.dnd {\"on\":false}", "else": "", "ask": false},
 {"id": "b", "name": "B", "enabled": true, "when": "doc svc.notifications:dnd = false", "only_if": "", "then": "notify.dnd {\"on\":true}", "else": "", "ask": false}
]' >/dev/null || die "the rules were refused"
ok "$(holds wait_until 10 rule_is a 'r.get("state") == "ready"')" "the ping-pong rules are ready"
K act notify.dnd '{"on": true}' >/dev/null
ok "$(holds wait_until 15 logged a loop)" "A's second run is refused as a loop"
ok "$(holds wait_until 5 logged b ran)" "B ran once, set off by A"
[ "$FAILS" = 0 ] || dump
sleep 3
runs=$(tk_ipc mod.automations | python3 -c "import json,sys; d=json.load(sys.stdin); print(sum(1 for e in d.get('log', []) if e.get('rule') in ('a','b') and e.get('outcome') == 'ran'))")
ok "$([ "$runs" -le 3 ] && echo 1 || echo 0)" "the flipping stopped ($runs runs)"

echo "-- 4. the panel"
K act automations.open '{}' >/dev/null || true
ok "$(holds wait_until 10 is runtime.ui 'd.get("panel") == "mod:automations:automations"')" "automations.open opens the panel"
wait_settled 6 0.6 "$CARD_GEOM"
grim "$OUT/suite-rules.png"
# By keyboard alone (K171: the first rule row holds the keys when the panel opens): Space switches the rule off, Return
# opens it in the editor (the large card, the name field holding the keys); the shot shows what the keys reached.
key() { timeout 20 python3 -I "$ROOT/tools/bench/wl_keys.py" "$@" >> "$R/keys.log" 2>&1 || true; }
key space
ok "$(holds wait_until 5 rule_is a 'r.get("enabled") is False')" "keys: Space on the first rule switches it off"
key return
sleep 1
wait_settled 6 0.6 "$CARD_GEOM"
grim "$OUT/suite-editor.png"
key escape
K act ui.close '{}' >/dev/null || true

echo "-- 5. quiet logs"
qml_warn=$(grep -c 'mods/automations' "$R/qs.log" 2>/dev/null || true)
ok "$([ "${qml_warn:-0}" = 0 ] && echo 1 || echo 0)" "no QML warning from the mod (${qml_warn:-0}; see $R/qs.log)"
ok "$(holds sh -c "! grep -q 'panicked' '$R/kurashid.log'")" "no panic in kurashid's log"

[ "$FAILS" = 0 ] || dump
echo "test-automations: $CHECKS checks, $FAILS failed"
[ "$FAILS" = 0 ]
