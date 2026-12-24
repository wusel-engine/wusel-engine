# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Whoever plays together at the long table of the inn, seen from behind, one of each colour and an empty stool:
blender -b --python guests.py -- OUT.png [percent] [samples] [only]
The picture is two rows of the lower part of the room (2400 x 270 each, from line 810)."""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from shell import *
from camp import FOLK, COLORS
from moves import stand

a = sys.argv[sys.argv.index("--") + 1:]
part, times = int(a[1]) if len(a) > 1 else 100, int(a[2]) if len(a) > 2 else 8
STEP, FIRST, DEEP, HIGH = 180.0, 200.0, -11.0, 21.0        # wider apart than at the table (124.3), so that no elbow is in the next picture


def stool():
    lathe("board", [(.1, HIGH), (10.6, HIGH), (11.4, HIGH - 1), (11.4, HIGH - 3), (.1, HIGH - 3)], 26, tint=(.86, .68, .52))
    for i in range(4):
        p = polar(i * 90 + 45, 7)
        q = polar(i * 90 + 45, 11)
        tube("beam", (p + UP * (HIGH - 3), q), 1.7, 8, tint=(.8, .7, .6))
    tube("beam", (polar(45, 9, 8), polar(225, 9, 8)), 1.0, 7, tint=(.8, .7, .6))


def sit(i):
    """Leaning on the table, each a little differently."""
    q = random.Random(i)
    lean, look = q.uniform(5, 11), q.choice((-28, -12, 0, 14, 30))
    return lambda b: stand(b, root=(0, 0, -4.4), footL=(8.4, 4.6, 0, 0, 14), footR=(8.0, -4.6, 0, 0, -14), lean=lean, look=look,
                           handL=(8.8, 5.6, 1.0 + q.uniform(-.6, .6)), handR=(8.8, -5.6, 1.0 + q.uniform(-.6, .6)), elbowL=(-.2, 1, -.3), elbowR=(-.2, -1, -.3))


def picture_(row, path):
    fresh()
    tribe(four.roman)
    materials()
    for i in range(12):
        n = row * 10 + i
        x = (FIRST + i * STEP - VX) / (S * C / (C + DEEP))
        if i < 10 or row == 0 and i == 10:
            put(thing("stool", stool), V((x, DEEP, Z0)))
        if i < 10:
            kind = FOLK[n]
            posed(kind, f"sit{n}", sit(n), V((x, DEEP, Z0 + 1)), 270 - 45, (205, 92, 10) if n == 5 else COLORS[n], 2.0 if kind.startswith("s4") else 1.94 if "amazon" in kind else 2.15)
    daylight()
    camera()
    render(path, W, H, times, part, True, (0, 810, W, H))


base = a[0].rsplit(".", 1)[0]
for row in (0, 1):
    if len(a) < 4 or int(a[3]) == row:
        picture_(row, f"{base}-{row}.png")
