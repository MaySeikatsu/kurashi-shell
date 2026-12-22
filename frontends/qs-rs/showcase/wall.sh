#!/usr/bin/env bash
# Makes wall.jpg: ridges in mist over a lake, drawn by this script alone (CC0, no picture of anybody else's in it).
#   nix develop -c frontends/qs-rs/showcase/wall.sh
set -euo pipefail
cd "$(dirname "$0")"
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
python3 -I - > "$T/top.svg" <<'PY'
import math
W, H = 2560, 860
def ridge(base, amp, seed, col):
    pts = []
    for x in range(0, W + 9, 8):
        y = base + sum(amp / (k ** 1.15) * math.sin(x * 0.0011 * k ** 1.32 + seed * (k * 1.7 + 1)) for k in range(1, 15))
        pts.append(f"{x},{y:.1f}")
    return f'<polygon fill="{col}" points="0,{H} {" ".join(pts)} {W},{H}"/>'
print(f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}"><defs>'
      '<linearGradient id="s" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#1d3a4c"/><stop offset=".55" stop-color="#5b8593"/><stop offset="1" stop-color="#d9c9ad"/></linearGradient>'
      '<radialGradient id="l"><stop offset="0" stop-color="#ffe9bd"/><stop offset=".12" stop-color="#ffdfa6" stop-opacity=".75"/><stop offset="1" stop-color="#ffdfa6" stop-opacity="0"/></radialGradient>'
      f'</defs><rect width="{W}" height="{H}" fill="url(#s)"/><circle cx="1790" cy="560" r="420" fill="url(#l)"/>')
for base, amp, seed, col in ((560, 120, 1.3, "#86a4a8"), (640, 105, 4.1, "#5f858e"), (715, 80, 2.2, "#3c6570"), (780, 52, 5.7, "#234853"), (832, 22, 3.4, "#12303a")):
    print(ridge(base, amp, seed, col))
print('</svg>')
PY
magick "$T/top.svg" -blur 0x1.2 "$T/top.png"
# The lake: the same picture upside down, darker with depth, drawn out sideways by a few long waves.
magick "$T/top.png" -flip -resize 2560x580! -rotate 90 -background '#12303a' -wave 3x61 -wave 2x23 -gravity center -extent 580x2560 -rotate -90 \
  \( -size 2560x580 gradient:'#ffffff-#5f7f88' \) -compose multiply -composite -blur 2x1 "$T/low.png"
magick "$T/top.png" "$T/low.png" -append -gravity center -crop 2500x1406+0+0 +repage -strip -interlace Plane -quality 86 wall.jpg
