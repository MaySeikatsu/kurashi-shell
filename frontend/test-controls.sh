#!/usr/bin/env bash
# The material over controls (K61, docs/ux/texture.md "Controls"; card W32-controls), headless, against the real kurashid:
#   1. a gallery of the controls in their states on the material (a layer window at the output's corner, with its own
#      shell.qml written here, in a scratch copy of the frontend): main's frontend (the merge base of this branch) and this
#      branch with theme.texture.controls off (must match main but for the renderer's rounding), then on: the relief lies
#      over every filled face and its icon or glyph; on a transparent face the relief is masked by the glyph's own alpha
#      (Relief.mask, row 285), so the ground around a glyph or a picture does not change; labels, pictures and the focus
#      ring stay as they were. Leather and kami;
#   2. the bar (its glyphs at rest) and the quick card (the real shell): off matches main, on shades the glyphs and the
#      card's controls, and nothing on the desk changes;
#   3. the launcher (its app icons at rest, and a calculation row with an accent fallback tile) and the dock (its app icons
#      at rest): off matches main, on shades the icons and nothing around them.
# Every session also checks that the tile sheets are not multiplied and that the frontend logs no error. Shots:
# frontend/shots/texture/controls/ (evidence to read, not just the exit code). Sandbox names are w32-ctl-…; sessions run
# one at a time.
#   nix develop -c frontend/test-controls.sh
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
. "$ROOT/frontend/test-lib.sh"
BIN=${KURASHI_BIN_DIR:-${CARGO_TARGET_DIR:-$ROOT/target}/debug}
OUT=$ROOT/frontend/shots/texture/controls
TMP=${KEEP_TMP:-$(mktemp -d)}; mkdir -p "$TMP"
PIDS=()
SB=""
cleanup() {  # a failed run leaves nothing up: this run's frontend and daemon, then its sandbox, then the scratch files
  for p in "${PIDS[@]}"; do kill "$p" 2>/dev/null || true; done
  if [ -n "$SB" ]; then "$ROOT/tools/bench/sandbox.sh" stop "$SB" >/dev/null 2>&1 || true; fi
  [ -n "${KEEP_TMP:-}" ] || rm -rf "$TMP"
}
trap cleanup EXIT
mkdir -p "$OUT"
FAILS=0
fail() { echo "test-controls: FAIL $*" >&2; FAILS=$((FAILS + 1)); }
say() { echo "test-controls: $*"; }

# ---- the checker (stdlib only): PNG in and out, box and outside-box differences, ink and ground in a box ----
cat > "$TMP/ctl.py" <<'PY'
import struct
import sys
import zlib

BAR = (0, 0, 2559, 31)
BAR_GLYPHS = (2456, 0, 2540, 31)
# (the quick card hangs from the bar's right end, the launcher under the island, both with their shadow's reach; a box that
# is out of date shows as "changed 0": look at the shots in KEEP_TMP first)
CARD = (2130, 32, 2559, 660)
LAUNCH = (950, 32, 1610, 490)
LAUNCH_ROWS = LAUNCH
LAUNCH_SEARCH = (990, 46, 1570, 96)  # the search field: its caret blinks, so the comparison with main leaves it out
LAUNCH_ICON = (1000, 107, 1036, 143)
CALC_TILE = (1003, 110, 1032, 139)
CALC_LABEL = (1040, 108, 1070, 146)
DOCK = (900, 1290, 1380, 1439)
DOCK_ICONS = [(1237, 1386, 1273, 1422), (1289, 1386, 1321, 1420)]
CLOCKS = [(1100, 36, 1190, 75), (1190, 0, 1370, 31), (2270, 0, 2530, 31)]
# The slider and the switch: their faces are the look's (`[slots]`, Theme.slot) where it has its own — kami's brush stroke and
# stamp, drawn ink that carries no relief: flat there (OWN_FACES) — and the built-in ones while the material lies on the
# controls, another size than the plain ones (off): so the relief is read from the "on" shot alone.
OWN_FACES = ("toggle-on", "toggle-off", "slider-track", "slider-knob")
FACES = [(21, 99, 69, 129), (107, 99, 155, 129), (196, 94, 424, 118)]  # (whole switches and slider, both sizes)
# name, box, kind: grain (a face of one colour: even when off, the relief's grain when on), grain-on (the same, on a face that
# is drawn otherwise when off), flat (at most 8 pixels change: a label, the focus ring), relief (at least 60 change: the face and its
# glyph), glyph (ink changes and the ground next to it does not: a glyph or picture on a transparent face, row 285)
GALLERY = [
    ("button-label", (24, 24, 84, 53), "flat"),
    ("button-primary", (171, 24, 249, 53), "flat"),
    ("iconbtn-lit", (340, 24, 368, 52), "glyph"),
    ("iconbtn-rest", (380, 24, 408, 52), "glyph"),
    ("quickbtn-open", (433, 25, 459, 51), "relief"),
    ("quickbtn-rest", (560, 22, 592, 54), "glyph"),
    ("sidebarbtn-open", (473, 25, 499, 51), "relief"),
    ("sidebarbtn-rest", (600, 22, 632, 54), "glyph"),
    ("chip", (520, 28, 556, 47), "relief"),
    ("toggle-on", (30, 107, 42, 119), "grain"),
    ("toggle-off", (130, 107, 140, 119), "grain"),
    ("slider-track", (204, 104, 316, 107), "grain"),
    ("slider-knob", (327, 102, 334, 109), "grain-on"),
    ("slider-unavail", (540, 96, 560, 116), "flat"),
    ("tray-disc", (30, 166, 50, 186), "relief"),
    ("tray-picture", (604, 164, 628, 188), "glyph"),
    ("key-label", (80, 160, 128, 200), "flat"),
    ("key-glyph", (180, 160, 220, 200), "relief"),
    ("quicktile-off", (250, 160, 410, 216), "glyph"),
    ("quicktile-on", (420, 160, 580, 216), "glyph"),
    ("focus-button", (24, 230, 86, 260), "flat"),
]


def read_png(path):
    data = open(path, "rb").read()
    assert data[:8] == b"\x89PNG\r\n\x1a\n", "not a PNG"
    pos, idat, ihdr = 8, b"", None
    while pos < len(data):
        n, = struct.unpack(">I", data[pos:pos + 4])
        kind = data[pos + 4:pos + 8]
        body = data[pos + 8:pos + 8 + n]
        pos += 12 + n
        if kind == b"IHDR":
            ihdr = struct.unpack(">IIBBBBB", body)
        elif kind == b"IDAT":
            idat += body
        elif kind == b"IEND":
            break
    w, h, depth, ctype, _, _, il = ihdr
    assert depth == 8 and il == 0, "8-bit non-interlaced PNG only"
    ch = {0: 1, 2: 3, 4: 2, 6: 4}[ctype]
    raw = zlib.decompress(idat)
    stride = w * ch
    out = bytearray(h * stride)
    prev = bytearray(stride)
    p = 0
    for y in range(h):
        f = raw[p]
        line = bytearray(raw[p + 1:p + 1 + stride])
        p += 1 + stride
        for i in range(stride):
            a = line[i - ch] if i >= ch else 0
            b = prev[i]
            c = prev[i - ch] if i >= ch else 0
            if f == 1:
                line[i] = (line[i] + a) & 255
            elif f == 2:
                line[i] = (line[i] + b) & 255
            elif f == 3:
                line[i] = (line[i] + ((a + b) >> 1)) & 255
            elif f == 4:
                pa, pb, pc = abs(b - c), abs(a - c), abs(a + b - 2 * c)
                pred = a if (pa <= pb and pa <= pc) else (b if pb <= pc else c)
                line[i] = (line[i] + pred) & 255
        out[y * stride:(y + 1) * stride] = line
        prev = line
    return w, h, ch, bytes(out)


def write_png(path, w, h, rows):
    raw = bytearray()
    for row in rows:
        raw.append(0)
        raw += row

    def chunk(kind, body):
        c = kind + body
        return struct.pack(">I", len(body)) + c + struct.pack(">I", zlib.crc32(c) & 0xffffffff)
    png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
    png += chunk(b"IDAT", zlib.compress(bytes(raw), 6)) + chunk(b"IEND", b"")
    open(path, "wb").write(png)


def rgb(img, x, y):
    w, h, ch, buf = img
    i = (y * w + x) * ch
    return buf[i], buf[i + 1], buf[i + 2]


def lum(img, x, y):
    r, g, b = rgb(img, x, y)
    return 0.299 * r + 0.587 * g + 0.114 * b


def inside(box, x, y):
    return box[0] <= x <= box[2] and box[1] <= y <= box[3]


def box_diff(a, b, box):
    n = mx = 0
    for y in range(box[1], box[3] + 1):
        for x in range(box[0], box[2] + 1):
            pa, pb = rgb(a, x, y), rgb(b, x, y)
            d = max(abs(pa[k] - pb[k]) for k in range(3))
            if d:
                n += 1
                mx = max(mx, d)
    return n, mx


def split_box(off, on, box):
    # Changed pixels inside a box, split into ink (far from the box's median luma: a glyph, a picture) and ground.
    vals = sorted(lum(off, x, y) for y in range(box[1], box[3] + 1) for x in range(box[0], box[2] + 1))
    m = vals[len(vals) // 2]
    ink = ground = 0
    for y in range(box[1], box[3] + 1):
        for x in range(box[0], box[2] + 1):
            pa, pb = rgb(off, x, y), rgb(on, x, y)
            if max(abs(pa[k] - pb[k]) for k in range(3)):
                if abs(lum(off, x, y) - m) >= 60:
                    ink += 1
                else:
                    ground += 1
    return ink, ground


def halo(off, on, box, r=3):
    # Changed pixels in the four corners of a box. A glyph's or a picture's corners lie outside its shape, so a relief that
    # halos its ground changes them, and a relief masked by the shape does not.
    x0, y0, x1, y1 = box
    n = 0
    for px, py in [(x0, y0), (x1 - r + 1, y0), (x0, y1 - r + 1), (x1 - r + 1, y1 - r + 1)]:
        for y in range(py, py + r):
            for x in range(px, px + r):
                pa, pb = rgb(off, x, y), rgb(on, x, y)
                if max(abs(pa[k] - pb[k]) for k in range(3)):
                    n += 1
    return n


def glyph(off, on, box):
    # A glyph or a picture on a transparent face: the pixels inside its box that change, and the halo at the box's corners.
    n, _ = box_diff(off, on, box)
    return n, halo(off, on, box)


def changed_outside(a, b, boxes):
    # Changed pixels outside every box. Rows that are equal are skipped: the screens are mostly flat.
    w, h = a[0], a[1]
    n = mx = 0
    for y in range(h):
        ia, ib = y * w * a[2], y * w * b[2]
        if a[2] == b[2] and a[3][ia:ia + w * a[2]] == b[3][ib:ib + w * b[2]]:
            continue
        for x in range(w):
            if any(inside(bx, x, y) for bx in boxes):
                continue
            pa, pb = rgb(a, x, y), rgb(b, x, y)
            d = max(abs(pa[k] - pb[k]) for k in range(3))
            if d:
                n += 1
                mx = max(mx, d)
    return n, mx


def crop(img, x0, y0, cw, ch_, out):
    w, h, ch, buf = img
    rows = []
    for y in range(y0, y0 + ch_):
        row = bytearray()
        for x in range(x0, x0 + cw):
            i = (y * w + x) * ch
            row += buf[i:i + 3]
        rows.append(bytes(row))
    write_png(out, cw, ch_, rows)


def spread(img, box):
    # Pixels of a box whose luma is off the box's median by 2 or more: none on an even fill.
    vals = sorted(lum(img, x, y) for y in range(box[1], box[3] + 1) for x in range(box[0], box[2] + 1))
    m = vals[len(vals) // 2]
    return sum(1 for v in vals if abs(v - m) >= 2)


def gallery(off, on, own_faces):
    bad = 0
    for name, box, kind in GALLERY:
        if kind.startswith("grain") and own_faces and name in OWN_FACES:
            kind = "flat"
        if kind.startswith("grain"):
            a, b = spread(off, box), spread(on, box)
            ok = b >= 12 and (a <= 4 or kind == "grain-on")
            print("gallery %-16s grain   off %4d on %4d %s" % (name, a, b, "ok" if ok else "FAIL"))
        elif kind == "glyph":
            n, h = glyph(off, on, box)
            ok = n >= 12 and h <= 4
            print("gallery %-16s glyph   changed %4d corners %d %s" % (name, n, h, "ok" if ok else "FAIL"))
        else:
            n, mx = box_diff(off, on, box)
            ok = n <= 8 if kind == "flat" else n >= 60
            print("gallery %-16s %-6s changed %4d max %3d %s" % (name, kind, n, mx, "ok" if ok else "FAIL"))
        bad += 0 if ok else 1
    n, mx = changed_outside(off, on, [b for _, b, _ in GALLERY] + FACES)
    print("gallery outside every control: changed %d max %d" % (n, mx))
    return bad + (0 if n <= 16 else 1)


def same(a, b, skip):
    # The same picture but for the renderer's rounding: two runs of one shell differ by one level in some pixels along the
    # letters' edges, 1 to 173 of them over the screen, now here, now there — so a total says little, and two runs of main
    # say little about the third. A control that changed fills its place instead: no 16 x 16 square may hold more than 16
    # changed pixels (what the whole gallery was allowed), and none may change by more than 2 levels.
    w, h = a[0], a[1]
    cells, n, mx = {}, 0, 0
    for y in range(h):
        ia, ib = y * w * a[2], y * w * b[2]
        if a[2] == b[2] and a[3][ia:ia + w * a[2]] == b[3][ib:ib + w * b[2]]:
            continue
        for x in range(w):
            if any(inside(bx, x, y) for bx in skip):
                continue
            pa, pb = rgb(a, x, y), rgb(b, x, y)
            d = max(abs(pa[k] - pb[k]) for k in range(3))
            if d:
                n += 1
                mx = max(mx, d)
                cells[(x // 16, y // 16)] = cells.get((x // 16, y // 16), 0) + 1
    most = max(cells.values(), default=0)
    print("same: changed %d max %d, at most %d in a square (limit 16)" % (n, mx, most))
    return 0 if most <= 16 and mx <= 2 else 1


def quick(off, on):
    n, mx = box_diff(off, on, CARD)
    desk, dmx = changed_outside(off, on, [BAR, CARD])
    print("quick card: changed %d max %d; the desk (outside bar and card) changed %d max %d" % (n, mx, desk, dmx))
    return (0 if n >= 100 else 1) + (0 if desk <= 16 else 1)


def bar(off, on):
    n, h = glyph(off, on, BAR_GLYPHS)
    desk, dmx = changed_outside(off, on, [BAR])
    print("bar glyphs: changed %d; the corners of the glyph area changed %d; below the bar changed %d max %d"
          % (n, h, desk, dmx))
    return (0 if n >= 10 else 1) + (0 if h <= 4 else 1) + (0 if desk <= 16 else 1)


def launcher(off, on):
    n, h = glyph(off, on, LAUNCH_ICON)
    rest, rmx = changed_outside(off, on, [BAR, LAUNCH_ROWS])
    print("launcher app icon: changed %d; the corners of its box changed %d; outside the launcher and bar changed %d max %d"
          % (n, h, rest, rmx))
    return (0 if n >= 15 else 1) + (0 if h <= 4 else 1) + (0 if rest <= 16 else 1)


def calc(off, on):
    tile, tmx = box_diff(off, on, CALC_TILE)
    label, lmx = box_diff(off, on, CALC_LABEL)
    rest, rmx = changed_outside(off, on, [BAR, LAUNCH])
    print("calc row: tile changed %d max %d; label changed %d max %d; outside launcher and bar changed %d max %d"
          % (tile, tmx, label, lmx, rest, rmx))
    return (0 if tile >= 100 else 1) + (0 if label <= 8 else 1) + (0 if rest <= 16 else 1)


def dock(off, on):
    icons = sum(glyph(off, on, b)[0] for b in DOCK_ICONS)
    corners = sum(glyph(off, on, b)[1] for b in DOCK_ICONS)
    # The bar is outside this check: its own glyphs carry the relief too (checked in bar()).
    rest, rmx = changed_outside(off, on, [DOCK, BAR] + CLOCKS)
    print("dock: icon pixels changed %d; the corners of the icon boxes changed %d; outside the dock changed %d max %d"
          % (icons, corners, rest, rmx))
    return (0 if icons >= 20 else 1) + (0 if corners <= 8 else 1) + (0 if rest <= 16 else 1)


def main():
    cmd = sys.argv[1]
    if cmd == "gallery":
        return gallery(read_png(sys.argv[2]), read_png(sys.argv[3]), sys.argv[4] == "own")
    if cmd == "same":
        return same(read_png(sys.argv[2]), read_png(sys.argv[3]), {"none": [], "clock": CLOCKS, "search": CLOCKS + [LAUNCH_SEARCH]}[sys.argv[4]])
    if cmd == "quick":
        return quick(read_png(sys.argv[2]), read_png(sys.argv[3]))
    if cmd == "bar":
        return bar(read_png(sys.argv[2]), read_png(sys.argv[3]))
    if cmd == "launcher":
        return launcher(read_png(sys.argv[2]), read_png(sys.argv[3]))
    if cmd == "calc":
        return calc(read_png(sys.argv[2]), read_png(sys.argv[3]))
    if cmd == "dock":
        return dock(read_png(sys.argv[2]), read_png(sys.argv[3]))
    if cmd == "crop":
        x0, y0, cw, ch_ = map(int, sys.argv[4:8])
        crop(read_png(sys.argv[2]), x0, y0, cw, ch_, sys.argv[3])
        return 0
    raise SystemExit("usage: ctl.py gallery|same|quick|bar|launcher|calc|dock|crop ...")


if __name__ == "__main__":
    sys.exit(main())
PY

# ---- the tray test icon: a blue disc on a transparent ground, the picture the gallery's tray item shows ----
cat > "$TMP/mkicon.py" <<'PY'
import math
import struct
import sys
import zlib

size = 40
rows = []
for y in range(size):
    row = bytearray([0])
    for x in range(size):
        if math.hypot(x + 0.5 - size / 2, y + 0.5 - size / 2) <= size / 2 - 3:
            row += bytes((30, 90, 200, 255))
        else:
            row += bytes((0, 0, 0, 0))
    rows.append(bytes(row))


def chunk(kind, body):
    c = kind + body
    return struct.pack(">I", len(body)) + c + struct.pack(">I", zlib.crc32(c) & 0xffffffff)


png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0))
png += chunk(b"IDAT", zlib.compress(b"".join(rows), 9)) + chunk(b"IEND", b"")
open(sys.argv[1], "wb").write(png)
PY

# ---- the controls gallery: every control in its states on the material (@TRAY_ICONS@ is set per run) ----
cat > "$TMP/gal-shell.qml" <<'QML'
import QtQuick
import Quickshell
import Quickshell.Wayland
import "core"
import "components"
import "components/island"
import "components/quick"

// The controls gallery (frontend/test-controls.sh, a scratch shell): one layer window at the output's top-left corner, so
// its origin is the output's own and the sheet registers as in the shell.
ShellRoot {
    Watch { doc: "theme" }
    Watch { doc: "i18n" }

    PanelWindow {
        id: gal
        anchors { top: true; left: true }
        implicitWidth: 720
        implicitHeight: 300
        exclusionMode: ExclusionMode.Ignore
        WlrLayershell.namespace: "kurashi-gallery"
        WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
        color: "transparent"
        property var tileSheet: tilesLoader.item
        Loader {
            id: tilesLoader
            active: Theme.texOn && Theme.texTilePx > 0
            sourceComponent: TileSheet {}
        }
        Rectangle { anchors.fill: parent; color: Theme.surface }
        Relief { anchors.fill: parent }

        Button { x: 24; y: 24; label: "Label" }
        Button { x: 170; y: 24; label: "Primary"; primary: true }
        IconButton { x: 340; y: 24; glyph: "◐"; lit: true; a11y: "lit" }
        IconButton { x: 380; y: 24; glyph: "◐"; a11y: "rest" }
        QuickButton { x: 430; y: 22; open: true }
        SidebarButton { x: 470; y: 22; side: "right"; open: true }
        Chip { x: 520; y: 28; text: "Chip" }
        QuickButton { x: 560; y: 22 }
        SidebarButton { x: 600; y: 22; side: "left" }

        ToggleSwitch { x: 24; y: 96; checked: true; label: "On" }
        ToggleSwitch { x: 110; y: 96; checked: false; label: "Off" }
        Slider { x: 200; y: 96; width: 220; value: 0.6; a11y: "Level" }
        Slider { x: 450; y: 96; width: 200; unavailable: true; a11y: "Level" }

        TrayIcon { x: 24; y: 160; title: "N" }
        KeyButton { x: 80; y: 160; label: "Key"; a11y: "Key" }
        KeyButton { x: 180; y: 160; glyph: "◐"; a11y: "glyph"; primary: true }
        QuickTile { x: 250; y: 160; label: "Wi-Fi"; subtitle: "Off"; glyph: "◐"; hasPage: false }
        QuickTile { x: 420; y: 160; label: "Focus"; subtitle: "On"; glyph: "◐"; on: true; hasPage: false }
        TrayIcon { x: 600; y: 160; title: "T"; iconTheme: "@TRAY_ICONS@"; iconName: "tray-test" }

        Button { id: focusBtn; x: 24; y: 230; label: "Focus" }
        Timer { interval: 400; running: true; onTriggered: focusBtn.forceActiveFocus() }
    }
}
QML

# ---- the frontends under test: main's (the merge base of this branch), this branch, and the gallery's scratch copies ----
BASE_REF=${BASE_REF:-$(git -C "$ROOT" merge-base HEAD main)}
mkdir -p "$TMP/base"
git -C "$ROOT" archive --format=tar "$BASE_REF" frontend | tar -x -C "$TMP/base"
BASE_FE=$TMP/base/frontend
CUR_FE=$ROOT/frontend
mkdir -p "$TMP/icons"
python3 "$TMP/mkicon.py" "$TMP/icons/tray-test.png"
mkgal() {  # mkgal SRC DST: the components, core and shaders of SRC, with the controls gallery as the shell
  mkdir -p "$2"
  cp -r "$1/components" "$1/core" "$1/shaders" "$2/"
  sed "s|@TRAY_ICONS@|$TMP/icons|" "$TMP/gal-shell.qml" > "$2/shell.qml"
}
mkgal "$BASE_FE" "$TMP/gal-base"
mkgal "$CUR_FE" "$TMP/gal-cur"
CTL=(python3 "$TMP/ctl.py")

# ---- a session: a fresh headless sandbox, the real kurashid with CONFIG, the frontend FE (the QML tree to run) ----
QS_LOG=""
W_DIR=""
session() {  # session NAME FRONTEND TEXTURE(yes|no) CONFIG...: leaves the session up (stop_session ends it)
  local name=$1 fe=$2 texture=$3
  shift 3
  SB=${KURASHI_SB_PREFIX:-}w32-ctl-$name
  unset LD_PRELOAD KURASHI_SANDBOX_NETNS_PID KURASHI_SANDBOX_NETNS_ID
  eval "$("$ROOT/tools/bench/sandbox.sh" start "$SB" 2>/dev/null)"
  local R=$XDG_RUNTIME_DIR
  W_DIR=$R/work
  mkdir -p "$W_DIR" "$R/kurashi"
  cp "$BIN/kurashid" "$BIN/kurashi" "$W_DIR/"
  export XDG_CONFIG_HOME=$R/xdg/config XDG_STATE_HOME=$R/xdg/state XDG_DATA_HOME=$R/xdg/data \
    XDG_CACHE_HOME=$R/xdg/cache KURASHI_DATA_DIR=$ROOT LC_ALL=C.UTF-8
  mkdir -p "$XDG_CONFIG_HOME/kurashi" "$XDG_STATE_HOME" "$XDG_DATA_HOME" "$XDG_CACHE_HOME"
  # (the launcher's crops stand under the island, I407)
  # (motion off: the shots compare surfaces at rest)
  { printf 'launcher.place = "island"\ntheme.motion.profile = "none"\nidle.enabled = false\ntheme.texture.controls = false\n'; printf '%s\n' "$@"; } > "$XDG_CONFIG_HOME/kurashi/config.toml"
  QS_LOG=$R/qs.log
  : > "$R/server.log"
  : > "$QS_LOG"
  env DBUS_SYSTEM_BUS_ADDRESS="unix:path=$R/no-system-bus" PULSE_SERVER="unix:$R/no-pulse/native" \
    PULSE_RUNTIME_PATH="$R/no-pulse" "$W_DIR/kurashid" >> "$R/server.log" 2>&1 &
  PIDS+=("$!")
  for _ in $(seq 100); do
    [ -S "$KURASHI_SOCKET" ] && timeout 5 "$W_DIR/kurashi" ping >/dev/null 2>&1 && break
    sleep 0.1
  done
  timeout 5 "$W_DIR/kurashi" ping >/dev/null 2>&1 || { echo "test-controls: kurashid did not come up ($name)" >&2; exit 1; }
  swaymsg output '*' bg '#8fb8c8' solid_color >/dev/null 2>&1 || true
  if [ "$texture" = yes ]; then
    local tile=""
    for _ in $(seq 150); do
      tile=$(ls "$XDG_CACHE_HOME"/kurashi/texture/*.png 2>/dev/null | grep -v -- '-ink\.png$' | head -1 || true)
      [ -n "$tile" ] && break
      sleep 0.2
    done
    [ -n "$tile" ] || { echo "test-controls: no tile was generated ($name)" >&2; exit 1; }
    sleep 0.5
  fi
  local before; before=$(screen_hash)
  env -u KURASHI_SOCKET qs -p "$fe" >> "$QS_LOG" 2>&1 &
  PIDS+=("$!")
  wait_frontend "$QS_LOG" 0 20 1 "$before" || { echo "test-controls: the frontend did not load ($name)" >&2; exit 1; }
  sleep 1
}
stop_session() {  # stop_session NAME: its tile sheets and QML errors are read first
  SHEETS[$1]=$(sheets); ERRORS[$1]=$(grep -c "ERROR" "$QS_LOG" || true)
  for p in "${PIDS[@]}"; do kill "$p" 2>/dev/null || true; done
  for p in "${PIDS[@]}"; do wait "$p" 2>/dev/null || true; done
  PIDS=()
  "$ROOT/tools/bench/sandbox.sh" stop "$SB" >/dev/null 2>&1 || true
  unset LD_PRELOAD KURASHI_SANDBOX_NETNS_PID KURASHI_SANDBOX_NETNS_ID
}
# (each shot is of a screen that stands still; 0.4 s is less than half a caret's blink)
snap() { wait_settled 15 0.4; timeout 20 grim "$TMP/$1.png"; }
ctl() { timeout 15 "$W_DIR/kurashi" "$@"; }
sheets() { grep -c "texture: tile sheet made" "$QS_LOG" || true; }
# opened FIELD ACTION: the action, and the surface it opens on screen (runtime.ui says it is open, then the screen changed).
ui_is() { ctl sub runtime.ui --count 0 --json 2>/dev/null | head -1 | jq -e ".data | $1" >/dev/null; }
drawn_since() { [ "$(screen_hash "0,40 2560x1400")" != "$1" ]; }
opened() {
  local h cond='.launcher == true'
  [ "$1" = quick ] && cond='.panel == "quick"'
  h=$(screen_hash "0,40 2560x1400")
  # (a daemon's first launcher query reads the applications, seconds on a loaded machine: asked before the card is)
  [ "$1" = launcher ] && python3 -I "$KIT/ipc.py" rows "" >/dev/null
  ctl act "$2" >/dev/null 2>&1 || true
  wait_until 15 ui_is "$cond" || { echo "test-controls: $2 did not open the $1" >&2; exit 1; }
  wait_until 20 drawn_since "$h" || { echo "test-controls: the $1 did not draw" >&2; exit 1; }
  sleep 1
}
closed() { ctl act "$1" >/dev/null 2>&1 || true; wait_until 15 ui_is '(.panel == null or .panel == "") and .launcher != true' || true; sleep 1; }
# controls true|false: theme.texture.controls switched in the running shell. A control's relief shares its window's tile
# sheet, so switching it makes none (counted here).
controls() {
  local n; n=$(sheets)
  ctl set "theme.texture.controls=$1" >/dev/null || { echo "test-controls: theme.texture.controls=$1 refused" >&2; exit 1; }
  wait_until 10 token_is "$1" || { echo "test-controls: the theme did not take theme.texture.controls=$1" >&2; exit 1; }
  sleep 1
  [ "$(sheets)" = "$n" ] || fail "tile sheets: theme.texture.controls=$1 made $(( $(sheets) - n )) more in $SB (a control's relief must share its window's sheet)"
}
token_is() { ctl sub theme --count 0 --json 2>/dev/null | head -1 | jq -e ".data.tokens[\"texture.controls\"] == $1" >/dev/null; }
keys() { timeout 20 python3 -I "$ROOT/tools/bench/wl_keys.py" "$@" >/dev/null 2>&1 || true; }
declare -A SHEETS=() ERRORS=()
run_check() {  # run_check MESSAGE COMMAND...: a failed command is a failed check, and its output stays visible
  local msg=$1; shift
  if ! "$@"; then fail "$msg"; fi
}

LEATHER=('theme.texture.kind = "leather"' 'theme.texture.strength = 1')
KAMI=('theme.style = "kami"')
DOCKCFG=('[dock]' 'enabled = true' 'visibility = "always"' 'pinned = ["firefox", "org.gnome.Nautilus"]')

# ---- 1. the gallery: main, then this branch off and on, leather and kami ----
say "the gallery: main, then this branch with the controls off and on (leather, then kami)"
# (leather in a look without faces of its own, so the built-in slider and switch are on it)
session gal-base "$TMP/gal-base" yes "${LEATHER[@]}" 'theme.look = "kanso"'
snap gal-base; stop_session gal-base
session gal "$TMP/gal-cur" yes "${LEATHER[@]}" 'theme.look = "kanso"'
snap gal-off; controls true; snap gal-on; stop_session gal
session kgal-base "$TMP/gal-base" yes "${KAMI[@]}"
snap kgal-base; stop_session kgal-base
session kgal "$TMP/gal-cur" yes "${KAMI[@]}"
snap kgal-off; controls true; snap kgal-on; stop_session kgal

# ---- 2. the bar and the quick card (the real shell): main, then this branch off and on, leather and kami ----
say "the bar and the quick card: main, then this branch with the controls off and on (leather, then kami)"
session quick-base "$BASE_FE" yes "${LEATHER[@]}"
opened quick quick.toggle; snap quick-base; stop_session quick-base
for k in "" k; do
  [ -n "$k" ] && look=("${KAMI[@]}") || look=("${LEATHER[@]}")
  session ${k}quick "$CUR_FE" yes "${look[@]}"
  snap ${k}bar-off
  opened quick quick.toggle; snap ${k}quick-off
  controls true; snap ${k}quick-on
  closed ui.close; snap ${k}bar-on
  stop_session ${k}quick
done

# ---- 3. the launcher (its app icons; a calculation row) and the dock (its app icons): main, off and on ----
say "the launcher: main, then this branch off and on (app icons), and off and on with a calculation row"
session launch-base "$BASE_FE" yes "${LEATHER[@]}"
opened launcher launcher.toggle; snap launch-base; stop_session launch-base
session launch "$CUR_FE" yes "${LEATHER[@]}"
snap launch-bare
opened launcher launcher.toggle; snap launch-off; SHEETS[launch-off]=$(sheets)
controls true; snap launch-on
keys 2 + 2; snap calc-on
controls false; snap calc-off
stop_session launch
say "the dock (kami, a pinned pair): off and on"
session dock "$CUR_FE" yes "${KAMI[@]}" "${DOCKCFG[@]}"
snap dock-off; controls true; snap dock-on; stop_session dock

# ---- the checks ----
say "checks"
run_check "the gallery (leather): the controls change as the relief says; labels, pictures and the focus ring do not" \
  "${CTL[@]}" gallery "$TMP/gal-off.png" "$TMP/gal-on.png" built-in
run_check "the gallery (kami): the controls change as the relief says; labels, pictures and the focus ring do not" \
  "${CTL[@]}" gallery "$TMP/kgal-off.png" "$TMP/kgal-on.png" own
run_check "controls off, leather: the gallery matches main" \
  "${CTL[@]}" same "$TMP/gal-base.png" "$TMP/gal-off.png" none
run_check "controls off, kami: the gallery matches main" \
  "${CTL[@]}" same "$TMP/kgal-base.png" "$TMP/kgal-off.png" none
run_check "controls off, leather: the bar and the quick card match main" \
  "${CTL[@]}" same "$TMP/quick-base.png" "$TMP/quick-off.png" clock
run_check "controls on, leather: the quick card changes, the desk does not" \
  "${CTL[@]}" quick "$TMP/quick-off.png" "$TMP/quick-on.png"
run_check "controls on, kami: the quick card changes, the desk does not" \
  "${CTL[@]}" quick "$TMP/kquick-off.png" "$TMP/kquick-on.png"
run_check "controls on, leather: the bar's glyphs at rest carry the relief; the ground around them does not" \
  "${CTL[@]}" bar "$TMP/bar-off.png" "$TMP/bar-on.png"
run_check "controls on, kami: the bar's glyphs at rest carry the relief; the ground around them does not" \
  "${CTL[@]}" bar "$TMP/kbar-off.png" "$TMP/kbar-on.png"
run_check "the launcher, controls off: matches main" \
  "${CTL[@]}" same "$TMP/launch-base.png" "$TMP/launch-off.png" search
run_check "the launcher, controls on: the app icon carries the relief; the row around it does not" \
  "${CTL[@]}" launcher "$TMP/launch-off.png" "$TMP/launch-on.png"
run_check "the launcher, controls on: the calculation tile carries the relief; its label stays flat" \
  "${CTL[@]}" calc "$TMP/calc-off.png" "$TMP/calc-on.png"
run_check "the dock, controls on: the app icons carry the relief; the tile ground around them does not" \
  "${CTL[@]}" dock "$TMP/dock-off.png" "$TMP/dock-on.png"
if [ "${SHEETS[launch-base]}" != "${SHEETS[launch-off]}" ]; then
  fail "tile sheets: the launcher made ${SHEETS[launch-off]} against main's ${SHEETS[launch-base]}"
fi
for name in "${!ERRORS[@]}"; do
  if [ "${ERRORS[$name]}" != 0 ]; then fail "$name logged ${ERRORS[$name]} ERROR line(s) (see its qs.log)"; fi
done

# ---- the shots: the evidence the review reads ----
cp "$TMP/quick-off.png" "$OUT/quick-leather-off.png"
cp "$TMP/quick-on.png" "$OUT/quick-leather-on.png"
cp "$TMP/kquick-off.png" "$OUT/quick-kami-off.png"
cp "$TMP/kquick-on.png" "$OUT/quick-kami-on.png"
"${CTL[@]}" crop "$TMP/gal-off.png" "$OUT/gallery-leather-off.png" 0 0 720 300
"${CTL[@]}" crop "$TMP/gal-on.png" "$OUT/gallery-leather-on.png" 0 0 720 300
"${CTL[@]}" crop "$TMP/kgal-off.png" "$OUT/gallery-kami-off.png" 0 0 720 300
"${CTL[@]}" crop "$TMP/kgal-on.png" "$OUT/gallery-kami-on.png" 0 0 720 300
"${CTL[@]}" crop "$TMP/bar-off.png" "$OUT/bar-leather-off.png" 2180 0 380 40
"${CTL[@]}" crop "$TMP/bar-on.png" "$OUT/bar-leather-on.png" 2180 0 380 40
"${CTL[@]}" crop "$TMP/kbar-off.png" "$OUT/bar-kami-off.png" 2180 0 380 40
"${CTL[@]}" crop "$TMP/kbar-on.png" "$OUT/bar-kami-on.png" 2180 0 380 40
"${CTL[@]}" crop "$TMP/launch-off.png" "$OUT/launcher-leather-off.png" 960 0 640 490
"${CTL[@]}" crop "$TMP/launch-on.png" "$OUT/launcher-leather-on.png" 960 0 640 490
"${CTL[@]}" crop "$TMP/calc-off.png" "$OUT/launcher-leather-calc-off.png" 960 0 640 260
"${CTL[@]}" crop "$TMP/calc-on.png" "$OUT/launcher-leather-calc-on.png" 960 0 640 260
"${CTL[@]}" crop "$TMP/dock-off.png" "$OUT/dock-kami-off.png" 900 1290 480 150
"${CTL[@]}" crop "$TMP/dock-on.png" "$OUT/dock-kami-on.png" 900 1290 480 150

if [ "$FAILS" -gt 0 ]; then
  echo "test-controls: $FAILS check(s) failed (shots in $OUT)" >&2
  exit 1
fi
echo "test-controls: ok ($OUT)"
