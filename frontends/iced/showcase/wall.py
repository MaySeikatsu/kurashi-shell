#!/usr/bin/env python3
"""Draws wall.jpg, a dried sheet of floating ink (CC0): python3 wall.py | magick ppm:- -quality 90 wall.jpg"""

import math
import multiprocessing
import sys

W, H = 1920, 1080
PAPER, INK, INDIGO = (221, 213, 196), (38, 39, 46), (44, 72, 130)
# Where a drop fell, how far it spread, its rings.
DROPS = [(1500, 760, 760, 21), (250, 180, 430, 13), (1830, 60, 330, 9)]


def cell(x, y):
    h = (x * 0x27D4EB2D ^ y * 0x165667B1) & 0xFFFFFFFF
    h = (h ^ h >> 15) * 0x85EBCA6B & 0xFFFFFFFF
    h = (h ^ h >> 13) * 0xC2B2AE35 & 0xFFFFFFFF
    return ((h ^ h >> 16) & 0xFFFFFF) / 0xFFFFFF


def noise(x, y):
    i, j = math.floor(x), math.floor(y)
    u, v = x - i, y - j
    u, v = u * u * u * (u * (u * 6 - 15) + 10), v * v * v * (v * (v * 6 - 15) + 10)
    a = cell(i, j) + (cell(i + 1, j) - cell(i, j)) * u
    b = cell(i, j + 1) + (cell(i + 1, j + 1) - cell(i, j + 1)) * u
    return a + (b - a) * v


def step(a, b, v):
    t = min(max((v - a) / (b - a), 0), 1)
    return t * t * (3 - 2 * t)


def drift(x, y):
    """The water carries a place along eddies of three sizes."""
    for size, far in ((520, 300), (210, 120), (90, 34)):
        e = 0.03
        n = lambda a, b: noise(a / size + 7.7 + size, b / size)
        dx = (n(x, y + e * size) - n(x, y - e * size)) / (2 * e)
        dy = (n(x - e * size, y) - n(x + e * size, y)) / (2 * e)
        x, y = x + dx * far * 0.55, y + dy * far * 0.55
    return x, y


def row(y):
    out = bytearray()
    for x in range(W):
        px, py = drift(x, y)
        color, much = INK, 0.0
        for i, (cx, cy, reach, rings) in enumerate(DROPS):
            far = math.hypot(px - cx, py - cy) / reach
            if far < 1:
                ring = i * 31 + rings * (1 - far)
                n, f = int(ring), ring % 1
                duty = 0.12 + 0.5 * cell(n, 3)
                soft = 2.2 * rings / reach
                line = step(0, soft, f) * (1 - step(duty - soft / 2, duty + soft / 2, f))
                edge = abs(2 * min(f / duty, 1) - 1) ** 4
                much = 0.62 * line * (0.55 + 0.45 * edge) * (0.45 + 0.5 * cell(n, 5)) * (1 - step(0.97, 1, far))
                color = INDIGO if cell(n, 11) > 0.72 else INK
        paper = 1 + 0.02 * (noise(x * 0.05 + y * 0.02, y * 0.9 - x * 0.3) + noise(x * 0.7, y * 0.7) - 1)
        out += bytes(min(255, int((p + (c * 1.0 - p) * much) * paper)) for p, c in zip(PAPER, color))
    return bytes(out)


if __name__ == "__main__":
    sys.stdout.buffer.write(b"P6 %d %d 255\n" % (W, H))
    with multiprocessing.Pool(6) as pool:
        for line in pool.imap(row, range(H), 8):
            sys.stdout.buffer.write(line)
