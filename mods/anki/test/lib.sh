# What the Anki mod's sandbox checks share (test-anki.sh with the stand-in, test-anki-real.sh with a real Anki; K153):
# the checks' bookkeeping, the sandbox with its own HOME and XDG dirs, the stand-in `systemd-run`, the config, kurashid
# and the frontend, and the closing look at the logs. Sourced after frontend/test-lib.sh, with ROOT, NAME, BIN and
# TEST (the script's name) set; `anki_sandbox` sets R, W and FAKEBIN.

FAILS=0 CHECKS=0
die() { echo "$TEST: $*" >&2; exit 1; }
ok() { CHECKS=$((CHECKS + 1)); if [ "$1" = 1 ]; then echo "ok: $2"; else echo "FAIL: $2"; FAILS=$((FAILS + 1)); fi; }
holds() { if "$@"; then echo 1; else echo 0; fi; }
K() { timeout 15 "$W/kurashi" "$@"; }
is() { tk_ipc "$1" | python3 -c "import json,sys; d = json.load(sys.stdin) or {}; sys.exit(0 if ($2) else 1)" 2>/dev/null; }
key() { timeout 20 python3 -I "$ROOT/tools/bench/wl_keys.py" "$@" >> "$R/keys.log" 2>&1 || true; }

# The headless sway sandbox, started from nothing (a sandbox of this name keeps its dirs: a collection or state file
# left from an earlier run would be read as this one's), the binaries copied in, the XDG dirs and HOME its own, and on
# FAKEBIN a `systemd-run --scope … -- cmd` that executes cmd here (nothing reaches the user's systemd; the PID stays the
# command's, as with the real one).
anki_sandbox() {
  eval "$("$ROOT/tools/bench/sandbox.sh" start "$NAME")"
  R=$XDG_RUNTIME_DIR
  W=$R/work
  FAKEBIN=$W/bin
  rm -rf "$R/xdg" "$R/home" "$R/tmp" "$R/kurashi"
  mkdir -p "$W" "$FAKEBIN" "$R/kurashi"
  cp "$BIN/kurashid" "$BIN/kurashi" "$W/"
  rm -f "$R/qs.log" "$R/kurashid.log"
  wait_until 30 swaymsg -t get_outputs >/dev/null 2>&1 || die "the headless compositor does not answer (see $R/sway.log)"
  export XDG_CONFIG_HOME=$R/xdg/config XDG_STATE_HOME=$R/xdg/state XDG_DATA_HOME=$R/xdg/data XDG_CACHE_HOME=$R/xdg/cache
  export HOME=$R/home KURASHI_DATA_DIR=$ROOT
  mkdir -p "$XDG_CONFIG_HOME/kurashi" "$XDG_STATE_HOME" "$XDG_DATA_HOME" "$XDG_CACHE_HOME" "$HOME"
  cat > "$FAKEBIN/systemd-run" <<'SH'
#!/usr/bin/env bash
while [ $# -gt 0 ] && [ "$1" != "--" ]; do shift; done
shift
exec "$@"
SH
  chmod +x "$FAKEBIN/systemd-run"
}

# The config in dotted keys: no idle lock, sekai dark with motion off, the glance in the top bar's end zone, the mod
# pointed at AnkiConnect at $1 and told not to start Anki (a check switches it to `auto`).
anki_config() {
  cat > "$XDG_CONFIG_HOME/kurashi/config.toml" <<TOML
idle.enabled = false
theme.style = "sekai"
theme.colors.scheme = "dark"
theme.motion.profile = "none"
edges.top.start = ["workspaces"]
edges.top.center = ["island"]
edges.top.end = ["mod:anki:anki", "clock"]
mods.anki.url = "$1"
mods.anki.start = "ask"
TOML
}

# kurashid with FAKEBIN first on its PATH and no system bus or sound; its PID in DAEMON.
anki_daemon() {
  env PATH="$FAKEBIN:$PATH" LC_ALL=en_US.UTF-8 LANG=en_US.UTF-8 DBUS_SYSTEM_BUS_ADDRESS="unix:path=$R/no-system-bus" \
    PULSE_SERVER="unix:$R/no-pulse/native" "$W/kurashid" >> "$R/kurashid.log" 2>&1 &
  DAEMON=$!
  wait_until 40 K ping >/dev/null 2>&1 || die "kurashid did not come up (see $R/kurashid.log)"
  K act mod.enable '{"id": "anki"}' >/dev/null 2>&1 || true
  wait_until 20 is mod.anki 'd.get("available") is True' || die "mod.anki is not served"
}

# The frontend on the sandbox's screen, loaded; its PID in FRONTEND.
anki_frontend() {
  swaymsg output '*' bg '#8fb8c8' solid_color >/dev/null 2>&1 || true
  local before since
  before=$(screen_hash)
  since=$(log_size "$R/qs.log")
  env -u KURASHI_SOCKET LC_ALL=en_US.UTF-8 LANG=en_US.UTF-8 qs -p "$ROOT/frontend" >> "$R/qs.log" 2>&1 &
  FRONTEND=$!
  wait_frontend "$R/qs.log" "$since" 20 0.6 "$before" || die "the frontend did not load (see $R/qs.log)"
}

# A review opened from the glance and its first answer shown, by pointer and keys: the panel, the question (shot
# $OUT/$1-question.png), the keys to the card (a click on its header), Space, the answer with its ruby ($1-answer.png).
anki_review_opens() {
  timeout 30 python3 -I "$ROOT/tools/bench/wl_pointer.py" click "${GLANCE_X:-2440}" 20 left >> "$R/keys.log" 2>&1 || true
  ok "$(holds wait_until 10 is runtime.ui 'd.get("panel") == "mod:anki:anki"')" "review: a click on the glance opens the panel"
  ok "$(holds wait_until 15 is mod.anki.review 'd.get("state") == "question"')" "review: the first card's question"
  wait_settled 6 0.6 "$CARD_GEOM" || true
  grim -g "$CARD_GEOM" "$OUT/$1-question.png"
  # The card takes the keyboard on a click (OnDemand): a click on the card's header, then keys.
  timeout 30 python3 -I "$ROOT/tools/bench/wl_pointer.py" click "${CARD_X:-2100}" "${CARD_Y:-52}" left >> "$R/keys.log" 2>&1 || true
  key space
  ok "$(holds wait_until 5 is mod.anki.review 'd.get("state") == "answer"')" "review: Space shows the answer"
  wait_settled 6 0.6 "$CARD_GEOM" || true
  grim -g "$CARD_GEOM" "$OUT/$1-answer.png"
  ok "$(holds is mod.anki.review 'any(b.get("ruby") for b in (d.get("card") or {}).get("a", []))')" "review: the answer carries its ruby"
}

# After an undo: the card back on its question; then Space and 1 answer it Again.
anki_back_then_again() {
  ok "$(holds wait_until 5 is mod.anki.review 'd.get("done") == 0 and d.get("state") == "question"')" "review: the card is back"
  key space
  wait_until 5 is mod.anki.review 'd.get("state") == "answer"' || true
  key 1
  ok "$(holds wait_until 5 is mod.anki.review 'd.get("again") == 1')" "review: 1 answers Again"
}

# Add: 魚 into 日本語 (the daemon's answer in ADDED; the caller checks Anki has it), then 猫 again, refused in words.
anki_add_fish() {
  ADDED=$(tk_ipc act anki.add '{"deck": "日本語", "model": "Japanese", "fields": {"Expression": "魚", "Reading": "魚[さかな]", "Meaning": "fish"}}' 2>&1 || true)
}
anki_add_duplicate() {
  local dup
  dup=$(tk_ipc act anki.add '{"deck": "日本語", "model": "Japanese", "fields": {"Expression": "猫"}}' 2>&1 || true)
  ok "$(case "$dup" in *mod-anki.add.duplicate*) echo 1 ;; *) echo 0 ;; esac)" "add: a duplicate is refused in words"
}

# No QML warning from the mod, no panic in kurashid's log; the count of the checks, and the verdict.
anki_verdict() {
  local re='ReferenceError|TypeError|binding loop|is not a function|is not defined|is not a type|Cannot assign|Unable to assign|Cannot read'
  if grep -aE "$re" "$R/qs.log" | grep -a "mods/anki" >/dev/null 2>&1; then
    echo "QML errors from the mod: $(grep -aE "$re" "$R/qs.log" | grep -a mods/anki | head -5)" >&2
    FAILS=$((FAILS + 1))
  fi
  if grep -ai 'mods/anki' "$R/qs.log" 2>/dev/null | grep -Eiq 'warn|error'; then
    echo "QML warnings from the mod: $(grep -ai 'mods/anki' "$R/qs.log" | grep -Ei 'warn|error' | head -8)" >&2
    FAILS=$((FAILS + 1))
  fi
  grep -q panicked "$R/kurashid.log" 2>/dev/null && { echo "kurashid panicked (see $R/kurashid.log)" >&2; FAILS=$((FAILS + 1)); }
  echo "checks: $((CHECKS - FAILS)) of $CHECKS passed"
  [ "$FAILS" -eq 0 ] || die "$FAILS failure(s); logs in $R"
  echo "ok"
}
