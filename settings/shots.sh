#!/usr/bin/env bash
# Whole-page pictures of Settings on nested niri (W117): every page the schema and the mods give, at one width, in one
# language and scheme — for a review of the order and the spacing, and the before/after of docs/media.
#
#   settings/shots.sh <out dir> [--width 1040] [--lang en|ja] [--scheme dark|light] [--config extra.toml] [page …]
#
# No page named: all of them. Run inside `nix develop`; binaries as tools/bench/niri-sandbox.sh takes them.
set -uo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
out=$1; shift
width=1040 lang=en scheme=dark extra="" pages=()
while [ $# -gt 0 ]; do case "$1" in
  --width) width=$2; shift 2 ;;
  --lang) lang=$2; shift 2 ;;
  --scheme) scheme=$2; shift 2 ;;
  --config) extra=$2; shift 2 ;;
  *) pages+=("$1"); shift ;;
esac; done
mkdir -p "$out"
export KURASHI_NIRI_SB_NAME=${KURASHI_NIRI_SB_NAME:-niri-settings-shots}
export KURASHI_NIRI_SB_OUT=${KURASHI_NIRI_SB_OUT:-/tmp/kurashi-niri-sb-out-$KURASHI_NIRI_SB_NAME}
[ "$lang" = ja ] && export KURASHI_SB_LC_ALL=ja_JP.UTF-8
SB=$ROOT/tools/bench/niri-sandbox.sh
cfg=$(mktemp)
trap '"$SB" stop >/dev/null 2>&1; rm -f "$cfg"' EXIT
{ printf 'schema_version = 9\n[idle]\nenabled = false\n[theme.colors]\nscheme = "%s"\n' "$scheme"; [ -z "$extra" ] || cat "$extra"; } > "$cfg"
"$SB" start "$cfg" || exit 1
in_sway() ( . "$KURASHI_NIRI_SB_OUT/sway-env.sh"; case "$XDG_RUNTIME_DIR" in /tmp/kurashi-sb-*) "$@" ;; *) exit 3 ;; esac )
in_niri() ( . "$KURASHI_NIRI_SB_OUT/niri-env.sh"; case "$XDG_RUNTIME_DIR" in /tmp/kurashi-sb-*) "$@" ;; *) exit 3 ;; esac )
# (the client in C.UTF-8: under a locale the sandbox lacks, qs prints a warning before the answer)
ipc() { in_niri env LC_ALL=C.UTF-8 timeout 10 qs -p "$ROOT/settings" ipc call settings "$@"; }
in_sway swaymsg output HEADLESS-1 resolution "${width}x1000" > /dev/null
"$SB" spawn sh -c "exec qs -p '$ROOT/settings' > '$KURASHI_NIRI_SB_OUT/settings.log' 2>&1"
for _ in $(seq 100); do [ "$(ipc navOrder 2>/dev/null | tr ',' '\n' | wc -l)" -gt 4 ] && break; sleep 0.2; done
for _ in $(seq 50); do "$SB" niri windows | grep -q 'App ID' && break; sleep 0.2; done
if ! ipc navOrder 2>/dev/null | grep -q ,; then echo "Settings did not start:"; grep -v INFO "$KURASHI_NIRI_SB_OUT/settings.log" | tail -20; exit 1; fi
"$SB" niri action fullscreen-window > /dev/null
[ ${#pages[@]} -gt 0 ] || mapfile -t pages < <(ipc navOrder | tr ',' '\n')
tall=0
for p in "${pages[@]}"; do
  ipc goto "$p"
  sleep 0.7
  h=$(ipc pageHeight); h=$((h < 700 ? 700 : h > 7000 ? 7000 : h))
  [ "$h" = "$tall" ] || in_sway swaymsg output HEADLESS-1 resolution "${width}x$h" > /dev/null
  tall=$h
  sleep 1
  in_sway timeout 20 grim -s 1 "$KURASHI_NIRI_SB_OUT/shots/page.png" \
    && magick "$KURASHI_NIRI_SB_OUT/shots/page.png" -quality 80 "$out/$(printf %s "$p" | tr '@.' '--' | sed 's/^-//').webp"
done
grep -E "WARN|ERROR" "$KURASHI_NIRI_SB_OUT/settings.log" | grep -v "host portal" | sort | uniq -c | sort -rn | head -12 || true
