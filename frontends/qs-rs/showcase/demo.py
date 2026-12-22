#!/usr/bin/env python3
"""A window's content for the pond's test and film, drawn in half blocks: demo.py letter|garden (still) or tide <seconds between two pictures>."""
import math
import os
import random
import sys
import time

ESC = chr(27)
LETTER = """

   Dear friend,

   the rain has stopped.
   The pond is so still
   that I cannot tell
   the heron from
   its picture.

   Come before
   the wind does."""


def paint(width, height, at):
    out = [ESC + "[H"]
    for y in range(0, height - 1, 2):
        for x in range(width):
            a, b = at(x / width, y / height), at(x / width, (y + 1) / height)
            out.append(ESC + "[38;2;%d;%d;%dm" % a + ESC + "[48;2;%d;%d;%dm▀" % b)
        out.append(ESC + "[0m" + ("\r\n" if y < height - 2 else ""))
    sys.stdout.write("".join(out))
    sys.stdout.flush()


def mix(a, b, t):
    t = max(0.0, min(1.0, t))
    return tuple(int(p + (q - p) * t) for p, q in zip(a, b))


def tide(t):
    def at(x, y):
        for i in range(6, 0, -1):
            line = 0.36 + i * 0.09 + 0.026 * math.sin(x * (5 + i) + t * (0.5 + i * 0.16) + i * 2)
            if y > line:
                shade = mix((38, 104, 128), (8, 30, 52), i / 6)
                return mix((232, 244, 240), shade, (y - line) * 60)
        d = math.hypot((x - 0.68) * 0.9, y - 0.2)
        sky = mix((22, 36, 72), (232, 150, 112), y * 2.4)
        return (255, 236, 196) if d < 0.085 else mix((255, 214, 160), sky, (d - 0.085) * 7)
    return at


def garden():
    random.seed(7)
    stones = [(0.28, 0.62, 0.13), (0.7, 0.5, 0.09), (0.78, 0.8, 0.07)]

    def at(x, y):
        for sx, sy, r in stones:
            d = math.hypot(x - sx, (y - sy) * 1.5)
            if d < r:
                return mix((128, 138, 134), (52, 60, 62), (y - sy) / r / 1.4 + 0.5)
            if d < r + 0.03:
                return mix((58, 104, 58), (84, 134, 66), random.random())
        rings = min(abs(math.hypot(x - sx, (y - sy) * 1.5) - r) for sx, sy, r in stones)
        return mix((222, 212, 188), (188, 176, 150), 0.5 + 0.5 * math.sin(rings * 150))
    return at


def main():
    what = sys.argv[1]
    print(ESC + "[?25l" + ESC + "[2J" + (LETTER if what == "letter" else ""), flush=True)
    size, start = None, time.time()
    while True:
        now = os.get_terminal_size()
        if what == "tide":
            paint(now.columns, now.lines * 2, tide(time.time() - start))
            time.sleep(float(sys.argv[2]))
            continue
        if what == "garden" and now != size:
            paint(now.columns, now.lines * 2, garden())
        size = now
        time.sleep(0.5)


main()
