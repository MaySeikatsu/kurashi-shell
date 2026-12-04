# What the Anki mod's sandbox checks share (test-anki.sh with the stand-in, test-anki-real.sh with a real Anki; K153):
# the config and the review's and Add's steps. The real shell around them — the sandbox with its own HOME and XDG dirs,
# the stand-in `systemd-run`, kurashid, the frontend, the checks' bookkeeping and the closing look at the logs — is
# frontend/test-lib.sh's (`real_*`, I646). Sourced after it, with ROOT, NAME, BIN and TEST (the script's name) set.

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
