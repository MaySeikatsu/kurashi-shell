"""The Shinbun showcase's wallpaper, made here and given away (CC0): Fuji, the sea and a low sun in a newspaper's halftone.

    python3 -I tools/wall.py showcase/wall.png [night]
"""
import math, struct, sys, zlib, random
W, H = 3840, 2160
PAPER, INK = (241, 237, 226), (23, 22, 19)
if len(sys.argv) > 2: PAPER, INK = (21, 20, 17), (235, 230, 216)
random.seed(4)
# value noise for ridges and clouds
def noise(seed):
    r = random.Random(seed); t = [r.random() for _ in range(4096)]
    def f(x):
        i = math.floor(x); a = x - i; a = a * a * (3 - 2 * a)
        return t[i & 4095] * (1 - a) + t[(i + 1) & 4095] * a
    return f
n1, n2, n3, n4 = noise(1), noise(2), noise(3), noise(4)
def fbm(n, x, o=5):
    s, a, t = 0, 1, 0
    for k in range(o): s += a * n(x * 2 ** k + 17 * k); t += a; a *= .5
    return s / t
hor = H * 0.80
mid = W * 0.60
ridge = []
for x in range(W):
    d = abs(x - mid) / (W * 0.42)
    peak = max(0, 1 - d) ** 1.75
    top = hor - H * 0.36 * peak - 26 * fbm(n1, x / 90) * (0.3 + peak)
    if d < 0.05: top = max(top, hor - H * 0.36 * (0.95 ** 1.75) - 30 * fbm(n1, x / 40))
    ridge.append(top)
hills = [hor + 40 - 190 * fbm(n2, x / 520) for x in range(W)]
near = [H * 0.965 - 250 * fbm(n3, x / 700) * (0.35 + abs(x - W * .42) / W) for x in range(W)]
sun = (W * 0.335, H * 0.555, H * 0.105)
def tone(x, y):
    "0 paper .. 1 ink"
    sky = max(0, (y - H * 0.42) / (hor - H * 0.42)) if y < hor else 1
    t = 0.30 * sky ** 1.6
    c = fbm(n4, x / 620 + y / 210) * fbm(n1, y / 46 + x / 1400)
    if H * .5 < y < hor and c > .30: t *= max(0, 1 - (c - .30) * 9)
    dx, dy = x - sun[0], y - sun[1]
    if dx * dx + dy * dy < sun[2] ** 2: t = 0.62 + 0.25 * dy / sun[2]
    if y > ridge[x]:
        up = (y - ridge[x]) / (H * 0.36)
        snow = 0.33 + 0.22 * (fbm(n2, x / 34) - .5) * 2
        alt = (hor - y) / (H * 0.36)
        edge = mid - 30 + (y - (hor - H * 0.36)) * 0.22 + 150 * (fbm(n4, y / 70) - .5)
        side = 0.16 if x > edge else 0
        t = 0.06 + side * 1.2 if alt > snow + .22 else 0.55 + side + 0.1 * (fbm(n3, x / 26 + y / 90) - .5)
        if y > hor - 160: t = t * (hor - y) / 160 + 0.16 * (1 - (hor - y) / 160) if y < hor else t
    if y >= hor:
        w = fbm(n4, y / 7 + fbm(n1, x / 210) * 3)
        t = 0.34 + 0.35 * (w - .5) + 0.25 * (y - hor) / (H - hor)
        if abs(x - sun[0]) < 160 * (0.5 + n2(y / 9)): t = max(0, t - .38)
    if y > hills[x] and y < hor + 34: t = 0.80
    if y > near[x]: t = 0.97
    return min(1, max(0, t))
# clustered dots at 45 degrees, 12 px apart at 3840: a coarse screen as a newspaper has it
P = 6 * math.sqrt(2)
cx = [math.cos(2 * math.pi * k / 12) for k in range(12)]
rows = []
ink, pap = bytes(INK), bytes(PAPER)
def draw(x, y):
    a, b = (x + y) % 12, (x - y) % 12
    return 0.5 - 0.25 * (cx[a] + cx[b])
cum = sorted(draw(x, y) for x in range(12) for y in range(12))
import bisect
rank = [[(bisect.bisect_left(cum, draw(x, y)) + bisect.bisect_right(cum, draw(x, y))) / 288 for x in range(12)] for y in range(12)]
for y in range(H):
    if y < H * 0.42: rows.append(b'\0' + pap * W); continue
    r = bytearray(b'\0'); rk = rank[y % 12]
    yy = y - y % 3 + 1
    t = 0
    for x in range(W):
        if x % 3 == 0: t = tone(x, y)
        r += ink if t > rk[x % 12] else pap
    rows.append(bytes(r))
def chunk(k, d): return struct.pack('>I', len(d)) + k + d + struct.pack('>I', zlib.crc32(k + d))
open(sys.argv[1], 'wb').write(b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', W, H, 8, 2, 0, 0, 0)) + chunk(b'IDAT', zlib.compress(b''.join(rows), 9)) + chunk(b'IEND', b''))
