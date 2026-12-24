# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The machines of the catapults of The Settlers II for the four peoples of The Settlers III. They stand on the decks of
`../buildings/cata3.py`, turn there and throw. These peoples have machines of war of their own, one shoots bolts, one balls,
one makes noise; all of ours throw stones over a long way.

    blender -b --python engines3.py -- OUT PEOPLE[,PEOPLE] ACT[,ACT] [draft]      acts: walk (loaded, at rest), fight

As in `engines.py` a machine throws along x, and the origin is the point on the deck round which it turns."""
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import engines
from engines import C, G, LOOKS, V, shot, stone, turn, unit, wheel
import numpy as np

LOOKS3 = {**LOOKS, **dict(
    # Romans: orange timber with iron; Egyptians: pale poles, painted bands, golden blocks; Asians: dark red lacquer and gold; Amazons: bent wood, leaves
    r1=C(232, 132, 42, vary=.42, grain=G, bump=.9), r2=C(186, 94, 30, vary=.45, grain=G, bump=.9), r3=C(112, 54, 24, vary=.4, grain=G),
    e1=C(240, 178, 78, vary=.4, grain=G, bump=.9), e2=C(172, 98, 34, vary=.45, grain=G, bump=.9), sand=C(238, 176, 74, vary=.35, grain=(.5, .5, .5), bump=.8), sand2=C(178, 116, 40, vary=.35, grain=(.5, .5, .5), bump=.8), teal=C(28, 132, 150, vary=.25), blue3=C(40, 60, 190, vary=.2), red3=C(206, 34, 20, vary=.25),
    a1=C(142, 44, 40, vary=.4, grain=G, bump=.8), a2=C(96, 28, 30, vary=.45, grain=G, bump=.8), bamboo=C(232, 178, 74, vary=.3, grain=(.6, .6, .6), bump=.5), tile=C(48, 116, 92, vary=.45, grain=(.6, .6, .6), bump=.8),
    w1=C(206, 122, 44, vary=.45, grain=G, bump=.9), w2=C(116, 46, 34, vary=.45, grain=G, bump=.9), leaf=C(62, 146, 46, vary=.35), leaf2=C(36, 102, 36, vary=.35), chalk=C(214, 216, 220, vary=.25, grain=(.5, .5, .5), bump=.5), bone=C(232, 222, 190, vary=.15),
    iron=C(168, 178, 194, shine=.7, rough=.28, vary=.22), bronze=C(246, 184, 48, shine=.6, rough=.3, vary=.16), gold=C(250, 192, 44, shine=.6, rough=.28, vary=.12), line=C(236, 208, 146, vary=.25), stone=C(172, 172, 162, vary=.34, grain=(.6, .6, .6), bump=.7), stone2=C(202, 178, 138, vary=.3, grain=(.6, .6, .6), bump=.7))}


def sling(s, tip, way, t, loaded, mat, low=None, long=11.0):
    """Two cords and a pouch at the end of the long arm: on the ground at first, then it follows the arm and swings out."""
    if loaded:
        b = low
        for e in (1, -1):
            s.rod(tip, b + V(-3, e * 2.6, .6), .5, "line", n=5)
        s.lathe(b, np.eye(3), [(.1, -3.4), (3.4, -2.4), (4.8, .2), (4.2, .4), (.1, -1.8)], "leather2", 12)
        stone(s, b + V(0, 0, 1.4), 4.4, mat)
        return
    if t < .5:
        b = tip + unit(way + V(.5 if t < .2 else -.2, 0, -.6 if t > .2 else 0)) * long
    else:
        b = tip + V(0, 0, -min(long, max(2, tip[2] - 4)))
    for e in (1, -1):
        s.rod(tip, b + V(0, e * 1.4, 0), .5, "line", n=5)
    s.blob(b, (1.2, 2.0, 1.1), "leather2", n=(6, 9))


def egyptian(s, t):
    """The lever with which they lift water, grown large: a long pole between two painted columns, a block of stone at its short end."""
    q = 0 if t is None else t
    for e in (1, -1):
        s.box(V(0, e * 9.5, 2), (44, 5, 4), "e2")
        s.box(V(0, e * 9.5, 4.4), (45, 5.4, 1.2), "teal")
        for x in (-22.5, 22.5):
            s.lathe(V(x, e * 9.5, 2.4), turn(0, 90 if x > 0 else -90), [(3.0, 0), (2.8, 1.2), (.1, 1.6)], "gold", 12)
        # a column like a bundle of reeds, painted bands, an open flower on top
        s.lathe(V(1, e * 9.5, 4), np.eye(3), [(4.4, 0), (4.4, 2), (3.0, 3), (3.4, 10), (2.8, 20), (2.4, 23)], "sand", 16)
        for z, m in ((8, "red3"), (10.4, "gold"), (12.8, "blue3"), (22.6, "red3"), (24.4, "gold")):
            s.lathe(V(1, e * 9.5, z), np.eye(3), [(3.1, -.9), (3.8, -.8), (3.8, .8), (3.1, .9)], m, 16)
        s.lathe(V(1, e * 9.5, 26), np.eye(3), [(2.4, 0), (3.2, 2.4), (5.2, 5.6), (4.4, 6.2), (.1, 6.2)], "teal", 16)
        for i in range(8):
            a = i * math.pi / 4
            s.tube([V(1 + math.cos(a) * 2.6, e * 9.5 + math.sin(a) * 2.6, 27), V(1 + math.cos(a) * 5.4, e * 9.5 + math.sin(a) * 5.4, 32.4)], (.8, .5), "gold", 6, 2)
        # a struted foot before and behind
        for x in (-14, 15):
            s.rod(V(x, e * 9.5, 4), V(1, e * 9.5, 21), 1.4, "e1")
        # the player's colour: round shields with a golden disc
        s.lathe(V(1, e * 13.6, 16.6), turn(0, 0, -90 * e), [(.1, 1.0), (4.8, .8), (5.6, 0), (.1, -.3)], "team", 16)
        s.lathe(V(1, e * 14.4, 16.6), turn(0, 0, -90 * e), [(.1, .9), (1.8, .7), (1.8, 0)], "gold", 12)
    for x in (-17, 0, 17):
        s.box(V(x, 0, 2.6), (4.6, 20, 3.4), "e2")
    top = V(1, 0, 31)
    s.rod(top + V(0, -13, 0), top + V(0, 13, 0), 1.6, "e2", n=10)
    a = shot(q, ((0, 0), (.1, 60), (.2, 126), (.3, 111), (.4, 121), (.5, 117), (.95, 0), (1, 0)))
    A = turn(0, -118 + a)
    tip, head = top + A @ V(0, 0, 33), top - A @ V(0, 0, 11)
    s.rod(head, tip, 2.3, "e1", 1.1, 10)
    for i, h in enumerate((-8, 4, 8, 12, 20, 27)):          # painted and lashed
        s.rod(top + A @ V(0, 0, h), top + A @ V(0, 0, h + 1.8), 2.7 - h * .03, ("red3", "blue3", "gold", "red3", "line", "line")[i], n=10)
    s.lathe(top, turn(0, 0, 90), [(.1, -3), (3.2, -2.8), (3.2, 2.8), (.1, 3)], "line", 12)
    # the block hangs down from the short end: cut like a small house of the gods, a golden sun on each side
    k = head + V(0, 0, -1.0)
    low = k + V(0, 0, -9.6)
    for e in (1, -1):
        s.rod(k, low + V(0, e * 4.6, 4.6), .8, "line", n=6)
    s.grid(np.array([[low + V(x * w, y * w, z) for x, y in ((-1, -1), (1, -1), (1, 1), (-1, 1))] for w, z in ((6.4, -5.0), (5.4, 3.0))]), "sand", soft=False, caps=(0, 1))
    s.box(low + V(0, 0, 4.0), (12.8, 12.8, 1.8), "teal")
    s.box(low + V(0, 0, 5.4), (13.6, 13.6, 1.4), "sand2")
    for d, r in ((V(1, 0, 0), (0, 90)), (V(-1, 0, 0), (0, -90))):
        s.lathe(low + d * 5.9 + V(0, 0, -.8), turn(*r), [(2.4, 0), (2.2, .6), (.1, .8)], "gold", 14)
    for y in (1, -1):
        s.lathe(low + V(0, y * 5.9, -.8), turn(0, 0, -90 * y), [(2.4, 0), (2.2, .6), (.1, .8)], "gold", 14)
    sling(s, tip, A @ V(0, 0, 1), q, t is None or q < .01 or q > .94, "stone2", V(tip[0] + 11, 0, 5.6))
    if q > .5:
        s.rod(V(-20, 0, 6), top + A @ V(0, 0, 25), .5, "line", n=5)
    s.rod(V(-20, -11.5, 6.6), V(-20, 11.5, 6.6), 1.6, "e1")


def asian(s, t):
    """A tower of red posts with a small green roof over the axle; the beam of bamboo ends in a dragon's head, whose crew pulls it down with many ropes."""
    q = 0 if t is None else t
    for e in (1, -1):
        s.box(V(0, e * 10, 2.2), (42, 4.4, 4.4), "a2")
        for x in (-21, 21):
            s.box(V(x, e * 10, 2.4), (2.0, 5.2, 5.2), "gold")
        for x in (-9, 9):
            s.rod(V(x, e * 10, 4), V(x * .62, e * 8.4, 33), 1.9, "a1", 1.7, 10)
        s.rod(V(-9.6, e * 9.6, 13), V(9.6, e * 9.6, 13), 1.4, "a2")
        s.rod(V(-7.6, e * 9.0, 24), V(7.6, e * 9.0, 24), 1.4, "a2")
        for x in (-8.4, 8.4):
            s.blob(V(x * (.98), e * 9.7, 13), (2.3, 2.3, 1.6), "gold", n=(7, 10))
        s.lathe(V(0, e * 11.4, 18.4), turn(0, 0, -90 * e), [(.1, .9), (4.4, .7), (5.0, 0), (.1, -.3)], "team", 16)
        s.lathe(V(0, e * 12.1, 18.4), turn(0, 0, -90 * e), [(.1, .7), (1.5, .6), (1.5, 0)], "gold", 10)
    for x in (-16, 0, 16):
        s.box(V(x, 0, 2.6), (4.2, 21, 3.4), "a1")
    top = V(0, 0, 29)
    s.rod(top + V(0, -11, 0), top + V(0, 11, 0), 1.6, "iron", n=10)
    # the roof: two slopes that swing up at the eaves, with ends of gold
    u = np.linspace(-1, 1, 7)
    for m in (1, -1):
        rows = [[V(m * (1 + 10.4 * k), y * (12.5 + 2.2 * k), 41.5 - 7.4 * k ** .75 + 1.5 * k * abs(y) ** 3) for y in u] for k in (0, .33, .66, 1)]
        r = np.array(rows)
        s.grid(r[::m], "tile", closed=False)
        s.grid(r[::-m] - (0, 0, .9), "a2", closed=False)
        s.tube(list(r[-1]), [.75] * 7, "gold", 7, 1, straight=True)
        for i in (1, 3, 5):                           # rolls between the tiles
            s.tube([r[k][i] + V(0, 0, .4) for k in range(4)], [.8] * 4, "tile", 6, 1, straight=True)
        for y in (-1, 1):
            s.tube([V(m * 10.6, y * 14.2, 35.6), V(m * 13.4, y * 16.0, 38.6)], (.9, .3), "gold", 7, 3)
    s.tube([V(0, -14.6, 44.4), V(0, -11, 42.4), V(0, 0, 42), V(0, 11, 42.4), V(0, 14.6, 44.4)], (.7, 1.2, 1.3, 1.2, .7), "a1", 8, 3)
    a = shot(q, ((0, 0), (.1, 62), (.2, 124), (.3, 111), (.4, 120), (.5, 116), (.95, 0), (1, 0)))
    A = turn(0, -116 + a)
    tip, head = top + A @ V(0, 0, 35), top - A @ V(0, 0, 14)
    side = V(0, 1, 0)
    for e in (1, -1):                                 # two canes of bamboo, bound
        s.tube([head + side * e * 1.5, top + side * e * 1.7, tip + side * e * .5], (1.6, 1.6, .9), "bamboo", 9, 5)
    for h in (-9, 6, 13, 20, 27):
        s.rod(top + A @ V(0, 0, h), top + A @ V(0, 0, h + 1.6), 3.3 - abs(h) * .045, "a1" if h < 10 else "line", n=10)
    # the dragon at the short end
    d = -(A @ V(0, 0, 1))
    up = unit(np.cross(side, d))
    s.tube([head, head + d * 3.4 + up * 1.6, head + d * 7 + up * 1.2], [3.0, 3.4, 2.4], "gold", 11, 4)
    s.tube([head + d * 4.6 - up * .6, head + d * 7.6 - up * 2.4], [1.8, 1.2], "gold", 9, 2)
    for e in (1, -1):
        s.tube([head + d * 1.4 + up * 3.6 + side * e * 1.6, head - d * 2 + up * 6.4 + side * e * 2.6, head - d * 5.6 + up * 6.8 + side * e * 2.8], [.9, .7, .25], "tusk", 7, 3)
        s.blob(head + d * 4.4 + up * 3.4 + side * e * 2.0, (.9, .8, .9), "black", n=(5, 7))
        s.tube([head + d * 1 + side * e * 2.6, head - d * 2.6 + side * e * 5.0 + up * .6], [(1.6, .5), (.3, .2)], "red3", 7, 2)
    # the ropes of the crew, with knots in the player's colour
    w = .5 * math.sin(6.28 * q)
    for i in range(6):
        y, x = (-3.4, 0, 3.4, -2, 2, 0)[i], (1.6, 2.8, 1.6, -1.4, -1.4, .4)[i]
        o = head + d * 1.5 + V(0, y * .35, -1)
        low = V(o[0] + x * 1.2 + w * (i % 3 - 1), y * 1.5, max(3.0, o[2] - 17))
        s.tube([o, (o + low) / 2 + V(x * .5, 0, 0), low], (.45, .45, .45), "line", 5, 3)
        s.blob(low, (1.1, 1.1, 1.5), "team", n=(6, 8))
    sling(s, tip, A @ V(0, 0, 1), q, t is None or q < .01 or q > .94, "stone", V(tip[0] + 11, 0, 5.6))
    if q > .5:
        s.rod(V(-19, 0, 5), top + A @ V(0, 0, 25), .5, "line", n=5)
    s.rod(V(-19, -11.5, 6.4), V(-19, 11.5, 6.4), 1.6, "a1")


def amazon(s, t):
    """Two tall ribs of bent wood, as those that carry their roofs: a pouch between them is drawn back, the ribs bow with it and spring out."""
    q = 0 if t is None else t
    # the foot: a round of white stones under a ring of wood
    s.lathe(V(0, 0, 0), np.eye(3), [(15.6, 0), (15.6, 2.0), (13.6, 2.6), (.1, 2.6)], "w2", 28)
    for i in range(18):
        a = i * math.pi / 9
        s.blob(V(math.cos(a) * 15.6, math.sin(a) * 15.6, 1.6), (2.4, 2.0, 1.8), "chalk", turn(math.degrees(a)), (6, 8), rough=.12, seed=i)
    for e in (1, -1):
        s.box(V(-3, e * 5, 4.6), (42, 3.4, 4), "w1")
        s.lathe(V(18.4, e * 5, 4.6), turn(0, 90), [(2.4, 0), (2.2, 1.2), (.1, 1.6)], "gold", 12)
    for x in (-22, -9):
        s.box(V(x, 0, 4.6), (3.2, 14, 3.4), "w2")
    pull = shot(q, ((0, 1), (.07, 0), (.11, -.34), (.17, .16), (.23, -.12), (.3, .05), (.38, 0), (.48, 0), (.94, 1), (1, 1)))
    tops = []
    for e in (1, -1):
        foot = V(8, e * 7.4, 3)
        tip = V(14 - 13.5 * pull, e * (14.6 - 4.4 * max(pull, 0)), 39 - 3.4 * max(pull, 0))
        mid = V(12.6 - 2.6 * pull, e * (14.2 - 1.2 * pull), 21)
        pts = [foot, V(10.4, e * 11.6, 11), mid, tip]
        s.tube(pts, [(3.2, 2.6), (2.9, 2.2), (2.3, 1.7), (1.2, 1.0)], "w1", 11, 6)
        s.lathe(foot, np.eye(3), [(4.4, 0), (4.6, 2.4), (3.4, 3.4)], "red3", 14)
        for a, b, m in ((0, 1, "line"), (1, 2, "red3"), (2, 3, "line"), (2, 3, "gold")):
            k = .5 if m != "gold" else .86
            p, d = pts[a] + (pts[b] - pts[a]) * k, unit(pts[b] - pts[a])
            o = V(0, e * 1.0, 0) if a == 1 else V(0, e * .4, 0)
            s.rod(p + o - d * 1.0, p + o + d * 1.0, 3.2 - .62 * (a + k), m, n=11)
        s.blob(tip + unit(tip - mid) * 1.6, (1.7, 1.7, 2.0), "gold", n=(8, 10))
        tops.append(tip)
        # leaves grow from the ribs, a ribbon in the player's colour flies from each tip
        for i, (k, z) in enumerate(((.25, 1), (.55, -1), (.8, 1))):
            p = pts[1] + (pts[2] - pts[1]) * k + V(0, e * 1.6, 0)
            s.tube([p, p + V(-1.6 * z, e * 2.4, 1.6), p + V(-3.0 * z, e * 4.2, 1.0)], [(.5, .3), (1.6, .4), (.3, .2)], "leaf" if i % 2 else "leaf2", 7, 3, side=V(1, 0, 0))
        w = 1.2 * math.sin(6.28 * (q * 2 + .2 * e)) - 6 * (pull < 0)
        s.tube([tip, tip + V(-3.0 + w * .3, e * .6, -2.4), tip + V(-5.4 + w * .6, e * 1.2, -6.4), tip + V(-6.8 + w, e * 1.0, -11)], [(.6, .3), (1.6, .35), (1.7, .35), (.9, .3)], "team", 7, 3, side=V(0, 0, 1))
    # a cross piece holds the ribs apart below, a shield hangs before it
    s.tube([V(11.0, -11.4, 13), V(13.6, 0, 14.6), V(11.0, 11.4, 13)], (1.5, 1.8, 1.5), "w2", 9, 4)
    s.lathe(V(16.0, 0, 13.6), turn(0, 86), [(.1, 1.6), (4.8, 1.0), (5.8, 0), (.1, -.4)], "team", 18)
    s.lathe(V(16.1, 0, 13.6), turn(0, 86), [(5.5, -.2), (6.4, 0), (6.4, .7), (5.5, .9)], "gold", 18)
    s.lathe(V(17.4, 0, 13.6), turn(0, 86), [(.1, 1.0), (1.9, .7), (1.9, 0)], "gold", 12)
    # the pouch and its bands
    rest = (tops[0] + tops[1]) / 2 + V(-1.0, 0, -5)
    back = V(-24, 0, 14)
    k = max(pull, 0)
    pouch = rest + (back - rest) * k + V(-9 * min(pull, 0), 0, -4 * min(pull, 0))
    for e, tip in zip((1, -1), tops):
        for z in (.7, -.7):
            s.rod(tip + V(0, 0, z * .6), pouch + V(1.2, e * 2.6, z), .55, "line", n=5)
    s.lathe(pouch, turn(0, 70 if k > .3 else 90), [(.1, -2.0), (3.0, -1.4), (4.4, .6), (3.8, .8), (.1, -.6)], "leather2", 12)
    if t is None or q < .01 or q > .95:
        stone(s, pouch + V(1.6, 0, .8), 4.4, "stone2")
    # the winch with a claw that holds the pouch
    s.rod(V(-22, -8.4, 10), V(-22, 8.4, 10), 1.8, "w2")
    for e in (1, -1):
        s.rod(V(-22, e * 5, 5), V(-22, e * 5, 10.4), 1.3, "w1")
        for a in (0, 90):
            H = turn(0, a + 25 + 540 * max(0, q - .48))
            s.rod(V(-22, e * 8.4, 10) - H @ V(0, 0, 5), V(-22, e * 8.4, 10) + H @ V(0, 0, 5), .75, "bone", n=6)
    if t is None or q < .01 or q > .46:
        s.rod(V(-22, 0, 11), pouch - V(1.6, 0, 0), .5, "line", n=5)


PEOPLES = dict(roman=engines.roman, egyptian=egyptian, asian=asian, amazon=amazon)
MORE = dict(cell=(116, 126), point=(58, 88), sharp=.45, crease=.4, reach=2.6)

if __name__ == "__main__":
    engines.main(PEOPLES, LOOKS3, "s3", MORE)
