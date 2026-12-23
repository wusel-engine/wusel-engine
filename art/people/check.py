# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Looks for weapons that go through the shield of their owner, or point to his side while he strikes ahead.

    python3 check.py [part of a figure's name]          (needs only numpy; ends with 1 if something is wrong)"""
import math
import os
import sys
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import fighters
from figure import Body, UP, V, unit
from outfits import F


class Nothing:
    """Takes every shape and keeps none."""

    def __getattr__(self, _):
        return lambda *a, **k: None


weapons, shields = [], []


def sword(s, hand, d, length=11.0, *a, **k):
    weapons.append((hand - d * 2, hand + d * (1.2 + length)))


def spear(s, hand, d, ahead, back, *a, **k):
    weapons.append((hand - d * back, hand + d * (ahead + 5)))


def shield(s, b, kind="round", size=1.0, *a, hand="L", **k):
    n = fighters.outward(b)
    shields.append((b.arms[hand][2] + n * 1.3, n, kind, size))


def through(a, e, at, n, kind, size):
    up = unit(UP - n * n[2])
    side = np.cross(up, n)
    w, l = (5.6 * size,) * 2 if kind == "round" else (4.2 * size, 6.8 * size)
    for t in np.linspace(0, 1, 80):
        p = a + (e - a) * t - at
        u, v = p.dot(side) / (w + .8), p.dot(up) / (l + .8)
        if (u * u + v * v if kind == "round" else max(abs(u), abs(v))) < 1 and -1.2 < p.dot(n) < 2.4:
            return True
    return False


def look(name, move):
    """(frames with a weapon through the shield, how far each frame's weapon points to the left of straight ahead, in degrees)"""
    f, bad, turned = F[name], [], []
    for i, (pose, extra) in enumerate(f["moves"][move](f["build"])):
        weapons.clear(), shields.clear()
        extra["plank"] = "plank" in move
        f["dress"](Nothing(), Body(f["build"], pose), extra)
        for a, e in weapons:
            d = unit(e - a)
            turned.append(None if abs(d[2]) > .8 or d[0] < 0 else round(math.degrees(math.atan2(d[1], d[0]))))
            if any(through(a, e, *q) for q in shields):
                bad.append(i)
    return bad, turned


if __name__ == "__main__":
    fighters.sword, fighters.spear, fighters.shield = sword, spear, shield
    wrong = 0
    for name in F:
        for move in F[name]["moves"] if len(sys.argv) < 2 or sys.argv[1] in name else ():
            bad, turned = look(name, move)
            aside = [t for t in turned if t is not None and abs(t) > 50]
            if bad or aside:
                wrong += 1
                print(f"{name} {move}: through the shield in frames {bad}; points to the left by {turned}")
    print(f"{wrong} moves are wrong")
    sys.exit(wrong > 0)
