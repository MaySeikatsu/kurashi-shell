#!/usr/bin/env bash
# The Anki mod on nested niri against a REAL Anki, for review shots (W101b): tools/bench/niri-sandbox.sh with the
# Home-Manager default Anki (anki-real.nix) on the daemon's PATH, started by the mod hidden, the test collection filled
# (anki_real.py). Never the user's Anki: the sandbox's own HOME, data home, temp dir and single-instance key.
#   niri-real.sh start [look] [scheme]   sandbox + niri + shell, Anki started and filled (KURASHI_SB_LC_ALL=ja_JP.UTF-8: ja)
#   niri-real.sh anki                    the mod on, Anki started by it and filled (after start)
#   niri-real.sh look <look> <scheme>    another look (the config replaced, Anki stays)
#   niri-real.sh <niri-sandbox command…> anything niri-sandbox.sh does (act, shot, click, burst, log, stop …)
# Shots go to $KURASHI_NIRI_SB_OUT/shots (/tmp/kurashi-w101b-niri/shots). Run inside `nix develop`.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
export KURASHI_NIRI_SB_NAME=${KURASHI_NIRI_SB_NAME:-w101b-niri}
export KURASHI_NIRI_SB_OUT=${KURASHI_NIRI_SB_OUT:-/tmp/kurashi-w101b-niri}
export ANKI_SINGLE_INSTANCE_KEY=kurashi-test-$KURASHI_NIRI_SB_NAME
SB=$ROOT/tools/bench/niri-sandbox.sh
W=$KURASHI_NIRI_SB_OUT/anki
URL=http://127.0.0.1:18765
mkdir -p "$W/bin" "$W/seed/Anki2" "$W/tmp"

config() {
  cat > "$W/config.toml" <<TOML
idle.enabled = false
theme.style = "${1:-sekai}"
theme.colors.scheme = "${2:-dark}"
edges.top.start = ["workspaces"]
edges.top.center = ["island"]
edges.top.end = ["mod:anki:anki", "clock"]
mods.loaded = ["anki"]
mods.anki.url = "$URL"
mods.anki.start = "auto"
mods.anki.island_due = true
TOML
}

case "${1:-}" in
start)
  EXPR="let pkgs = (builtins.getFlake (toString $ROOT)).inputs.nixpkgs.legacyPackages.x86_64-linux; in"
  ANKI_PKG=${ANKI_REAL:-$(nix build --no-link --print-out-paths --impure \
    --expr "$EXPR (import $ROOT/mods/anki/test/anki-real.nix) { inherit pkgs; }")}
  printf '#!/usr/bin/env bash\nexport TMPDIR=%s\nexec %s/bin/anki "$@"\n' "$W/tmp" "$ANKI_PKG" > "$W/bin/anki"
  printf '#!/usr/bin/env bash\nwhile [ $# -gt 0 ] && [ "$1" != "--" ]; do shift; done\nshift\nexec "$@"\n' > "$W/bin/systemd-run"
  printf '#!/usr/bin/env bash\nexit 0\n' > "$W/bin/mpv"
  chmod +x "$W/bin/anki" "$W/bin/systemd-run" "$W/bin/mpv"
  python3 -I "$ROOT/mods/anki/test/anki_real.py" seed "$W/seed/Anki2"
  config "${2:-sekai}" "${3:-dark}"
  # A patterned wallpaper, so niri's blur shows under the cards.
  WALL=${WALLPAPER:-$W/wall.png}
  [ -f "$WALL" ] || magick -size 1920x1080 gradient:'#3b6e8f'-'#d9a066' \( -size 1920x1080 pattern:checkerboard \
    -scale 400% -fill '#ffffff' -colorize 70% \) -compose multiply -composite "$WALL"
  PATH="$W/bin:$PATH" KURASHI_NIRI_SB_SEED=$W/seed "$SB" start "$W/config.toml" "$WALL"
  exec "$0" anki ;;
anki)
  "$SB" act act mod.enable '{"id": "anki"}' >/dev/null 2>&1 || true
  "$SB" act act anki.start '{}' >/dev/null 2>&1 || true
  up=0
  for _ in $(seq 60); do
    if "$SB" act sub mod.anki --count 0 2>/dev/null | grep -Eq '"state": ?"ready"'; then up=1; break; fi
    "$SB" act act anki.refresh '{}' >/dev/null 2>&1 || true
    sleep 1
  done
  [ "$up" = 1 ] || { echo "niri-real: Anki did not come up" >&2; exit 1; }
  "$SB" spawn python3 -I "$ROOT/mods/anki/test/anki_real.py" fill "$URL"
  sleep 4
  "$SB" act act anki.refresh '{}' >/dev/null
  echo "anki: started and filled" ;;
look) config "$2" "$3"; "$SB" config "$W/config.toml" ;;
*) exec "$SB" "$@" ;;
esac
