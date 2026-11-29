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
TEST=test-automations
NAME=${1:-w105-automations}
BIN=${KURASHI_BIN_DIR:-${CARGO_TARGET_DIR:-$ROOT/target}/debug}
OUT=$ROOT/mods/automations/shots
CARD_GEOM=${CARD_GEOM:-"900,120 760x900"}
mkdir -p "$OUT"

# The sandbox from nothing (the saved truths and the log of an earlier run would set rules off at start), its own homes,
# the binaries copied in: frontend/test-lib.sh's real shell (I646).
real_sandbox "$NAME"
stop_all() {
  swaymsg '[app_id="foot"] kill' >/dev/null 2>&1 || true
  real_stop
}
trap stop_all EXIT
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
real_daemon automations

echo "-- 1. the rule is ready"
ok "$(holds wait_until 10 rule_is foot-quiet 'r.get("state") == "ready" and r.get("truth") is False')" "ready: foot has no window, When is false"
ok "$(holds is mod.automations 'd.get("following") == ["svc.workspaces"]')" "Ma: it follows exactly what its rule reads"
ok "$(holds is svc.notifications 'd.get("dnd") is False')" "do-not-disturb is off before"

# The frontend, for the panel and its warnings: started once the screen has its colour, judged by the log going quiet.
real_frontend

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
key space
ok "$(holds wait_until 5 rule_is a 'r.get("enabled") is False')" "keys: Space on the first rule switches it off"
key return
sleep 1
wait_settled 6 0.6 "$CARD_GEOM"
grim "$OUT/suite-editor.png"
key escape
K act ui.close '{}' >/dev/null || true

echo "-- 5. quiet logs"
[ "$FAILS" = 0 ] || dump
real_verdict automations
