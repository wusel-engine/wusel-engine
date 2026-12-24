# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The machines of the catapults of The Settlers II for the four tribes of The Settlers IV. They stand on the decks of
`../buildings/cata4.py`, turn there and throw.

    blender -b --python engines.py -- OUT TRIBE[,TRIBE] ACT[,ACT] [draft]      acts: walk (loaded, at rest), fight

A machine throws along x; the origin is the point on the deck round which it turns."""
import math
import os
import sys
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cart import C, WOOD
from figure import Shape, V, turn, unit

G = (.13, .9, .9)
LOOKS = {**WOOD, **dict(
    # Romans: red brown timber with iron; Vikings: pale beams, tarred logs, steel; Mayans: dark wood, gold, jade; Trojans: white and blue paint, bronze
    r1=C(176, 106, 52, vary=.5, grain=G, bump=.9), r2=C(140, 78, 38, vary=.5, grain=G, bump=.9), r3=C(96, 52, 28, vary=.45, grain=G),
    v1=C(186, 146, 100, vary=.45, grain=G, bump=.9), v2=C(112, 70, 42, vary=.5, grain=G, bump=.9), v3=C(74, 50, 36, vary=.45, grain=G),
    m1=C(150, 72, 40, vary=.5, grain=G, bump=.9), m2=C(108, 46, 28, vary=.5, grain=G, bump=.9), cane=C(206, 158, 62, vary=.4, grain=(.6, .6, .6), bump=.7), knot=C(128, 84, 30, vary=.3),
    t1=C(218, 210, 190, vary=.22, grain=G, bump=.5), t2=C(150, 92, 52, vary=.45, grain=G, bump=.9), t3=C(66, 92, 160, vary=.3, grain=(.5, .5, .5)),
    steel=C(150, 164, 190, shine=.7, rough=.3, vary=.25), bronze=C(214, 150, 54, shine=.7, rough=.3, vary=.18), jade=C(48, 170, 104, shine=.4, rough=.3, vary=.25),
    line=C(222, 196, 140, vary=.25), leather2=C(120, 62, 32, vary=.3, bump=.5), stone=C(150, 150, 152, vary=.34, grain=(.6, .6, .6), bump=.7), stone2=C(186, 172, 150, vary=.3, grain=(.6, .6, .6), bump=.7), paint=C(170, 40, 30, vary=.3, shine=.1), black=C(26, 22, 26, vary=.2),
)}


def shot(t, keys):
    return float(np.interp(t, [k[0] for k in keys], [k[1] for k in keys]))


def stone(s, p, q=4.4, mat="stone"):
    s.blob(p, (q, q * .97, q * .95), mat, n=(9, 12), rough=.1)


def wheel(s, x, y, q, wood, tire, spokes=6):
    e = 1 if y > 0 else -1
    R = turn(0, 0, 90)
    s.lathe(V(x, y, q), R, [(q - 2.0, -1.2), (q, -1.2), (q, 1.2), (q - 2.0, 1.2), (q - 2.0, -1.2)], tire, 18, soft=False)
    for i in range(spokes):
        w = i * math.pi / spokes * 2
        s.rod(V(x, y, q), V(x + math.cos(w) * (q - 1.4), y, q + math.sin(w) * (q - 1.4)), .85, wood, n=6)
    s.lathe(V(x, y, q), R, [(.1, -1.9), (1.9, -1.8), (1.9, 1.8), (.1, 1.9)], tire, 10)


def roman(s, t):
    """An onager: a heavy frame on wheels with straps of iron, the arm in a bundle of twisted ropes; it strikes a cushion."""
    q = 0 if t is None else t
    kick = shot(q, ((0, 0), (.12, 2.6), (.3, 0), (1, 0)))         # the frame jumps
    F = turn(0, kick)
    p = lambda x, y, z: F @ V(x + 18, y, z) - V(18, 0, 0)
    for e in (1, -1):
        s.box(p(0, e * 9, 9), (46, 3.6, 5), "r1", F)
        s.box(p(0, e * 9, 6.2), (47, 4.4, .9), "iron", F)
        for x in (-20, -2, 18):
            s.box(p(x, e * 9, 9), (2.4, 4.4, 5.8), "iron", F)
        s.box(p(9, e * 9, 20), (4, 3.4, 19), "r1", F)
        s.rod(p(-8, e * 9, 11), p(7.6, e * 9, 26), 1.5, "r2")
        s.rod(p(21, e * 9, 11), p(10, e * 9, 25), 1.4, "r2")
        s.lathe(p(-4, e * 11.4, 10), F @ turn(0, 0, 90), [(.1, -1.6), (4.0, -1.4), (4.0, 1.4), (.1, 1.6)], "iron", 14)
        for x in (-14, 15):
            wheel(s, x, e * 13.6, 6.6, "r2", "r3")
        # a shield in the player's colour on each side
        s.lathe(p(9, e * 11.6, 21), F @ turn(0, 0, 90), [(.1, -1.0), (5.2, -.9), (5.8, 0), (5.2, .9), (.1, 1.0)], "team", 16)
        s.lathe(p(9, e * 12.8, 21), F @ turn(0, 0, 90), [(.1, -.8), (1.8, -.6), (1.8, .6), (.1, .8)], "bronze", 10)
    for x in (-21, 21):
        s.box(p(x, 0, 9), (3.4, 20, 4.4), "r2", F)
    s.rod(p(-4, -9, 10), p(-4, 9, 10), 3.0, "line", n=12)
    s.box(p(9, 0, 29.6), (4.4, 22, 3.6), "r1", F)
    s.tube([p(6.6, -7, 27.6), p(5.6, 0, 27.6), p(6.6, 7, 27.6)], [2.2, 3.4, 2.2], "leather2", 10, 3)     # the cushion
    back = shot(q, ((0, -70), (.09, 12), (.16, 6), (.24, 10), (.4, 8), (.92, -70), (1, -70)))
    A = F @ turn(0, back)
    root = p(-4, 0, 10)
    s.rod(root, root + A @ V(0, 0, 27), 1.9, "r1", 1.3, 9)
    for h in (6, 13, 20):
        s.rod(root + A @ V(0, 0, h), root + A @ V(0, 0, h + 1.6), 2.2, "line", n=9)
    c = root + A @ V(0, 0, 28.6)
    s.lathe(c, A @ turn(0, -90), [(.8, -1.8), (3.6, -1.2), (4.8, 1.0), (4.2, 1.2), (3.0, -.4), (.1, -.8)], "r3", 16)          # a cup of dark wood
    s.lathe(c, A @ turn(0, -90), [(4.4, .6), (5.1, .7), (5.1, 1.5), (4.4, 1.5)], "iron", 16)
    if q < .01 or q > .93:
        stone(s, c + A @ V(-2.4, 0, 0))
    # the winch
    w = p(-19, 0, 13.6)
    s.rod(w + V(0, -13, 0), w + V(0, 13, 0), 1.8, "r3")
    for e in (1, -1):
        for a in (0, 90):
            H = turn(0, a + 20 + 540 * max(0, q - .4))
            s.rod(w + V(0, e * 12, 0) - H @ V(0, 0, 6), w + V(0, e * 12, 0) + H @ V(0, 0, 6), .8, "r2", n=6)
    if q > .38 or t is None or q < .01:
        s.rod(w, root + A @ V(0, 0, 21), .5, "line", n=5)


def viking(s, t):
    """A beam on a high trestle, at its short end a crate of boulders under a dragon's head; the stone lies in a sling."""
    q = 0 if t is None else t
    for e in (1, -1):
        s.tube([V(-24, e * 10, 5), V(-20, e * 10, 2.2), V(18, e * 10, 2.2), V(25, e * 10, 6), V(28, e * 10, 11)], [1.6, 2.3, 2.4, 2.0, 1.0], "v1", 10, 5)
        for x in (-12, 14):
            s.rod(V(x, e * 10, 3), V(1.6, e * 7.4, 33), 1.9, "v1", 1.6)
        s.rod(V(-7, e * 9.4, 13), V(9, e * 9.4, 13), 1.4, "v2")
        s.lathe(V(1, e * 8.6, 33), turn(0, 0, 90), [(.1, -2), (3, -1.8), (3, 1.8), (.1, 2)], "steel", 12)
        s.lathe(V(1, e * 10.4, 19), turn(0, e * 0, 90), [(.1, -1.0), (5.0, -.9), (5.6, 0), (5.0, .9), (.1, 1.0)], "team", 16)
        s.lathe(V(1, e * 11.6, 19), turn(0, 0, 90), [(.1, -.8), (1.7, -.6), (1.7, .6), (.1, .8)], "steel", 10)
    for x in (-18, 0, 18):
        s.rod(V(x, -12, 3.4), V(x, 12, 3.4), 1.8, "v2")
    top = V(1, 0, 33)
    s.rod(top + V(0, -10, 0), top + V(0, 10, 0), 1.5, "steel")
    # the angle of the beam: its long end lies low behind, then flies up
    a = shot(q, ((0, 0), (.1, 62), (.2, 128), (.3, 112), (.4, 122), (.5, 118), (.95, 0), (1, 0)))
    A = turn(0, -118 + a)                                          # its z axis is the way of the long end
    tip, head = top + A @ V(0, 0, 32), top - A @ V(0, 0, 13)
    s.rod(head, tip, 2.4, "v1", 1.3, 9)
    for h in (-6, 6, 14, 22):
        s.rod(top + A @ V(0, 0, h), top + A @ V(0, 0, h + 1.8), 2.6 - h * .022, "steel" if h < 10 else "line", n=9)
    # dragon's head at the short end
    d = -(A @ V(0, 0, 1))
    side = V(0, 1, 0)
    up = unit(np.cross(side, d)) * (1 if a < 60 else 1)
    s.tube([head, head + d * 4 + up * 2.6, head + d * 9 + up * 3.4, head + d * 13 + up * 1.4], [2.6, 3.0, 2.4, 1.2], "v1", 10, 4)
    for e in (1, -1):
        s.tube([head + d * 5 + up * 4.4 + side * e * 1.6, head + d * 1.6 + up * 8 + side * e * 2.6, head - d * 3 + up * 10 + side * e * 2.8], [1.0, .8, .25], "tusk", 7, 3)
        s.blob(head + d * 7.4 + up * 5 + side * e * 1.9, (.9, .8, .9), "black", n=(5, 7))
    # the crate with boulders hangs down from it
    k = head - d * 1 + V(0, 0, -1)
    low = k + V(0, 0, -9)
    for e in (1, -1):
        s.rod(k + V(0, e * 3.4, 0), low + V(0, e * 5.2, 3), .8, "steel", n=6)
    s.box(low, (12, 12, 8), "v2")
    for z in (-2.4, 2.4):
        s.box(low + V(0, 0, z), (12.7, 12.7, 1.2), "steel")
    for i, (x, y) in enumerate(((-3, -3), (3, -2.6), (-2.6, 3), (3, 3), (0, 0))):
        s.blob(low + V(x, y, 4.6 + (2 if i == 4 else 0)), (3.4, 3.2, 3), "stone", n=(7, 9), rough=.15, seed=i)
    # the sling
    if t is None or q < .01 or q > .94:
        b = V(tip[0] + 12, 0, 6.6)
        for e in (1, -1):
            s.rod(tip, b + V(-3, e * 2.6, .6), .45, "line", n=5)
        s.lathe(b, np.eye(3), [(.1, -3.4), (3.4, -2.4), (4.8, .2), (4.2, .4), (.1, -1.8)], "leather2", 12)
        stone(s, b + V(0, 0, 1.4))
    elif q < .5:
        w = A @ V(0, 0, 1)
        b = tip + unit(w + V(.5 if q < .2 else -.2, 0, -.6 if q > .2 else 0)) * 11
        for e in (1, -1):
            s.rod(tip, b + V(0, e * 1.6, 0), .45, "line", n=5)
        s.blob(b, (1.1, 1.9, .9), "line", n=(6, 9))
    else:
        b = tip + V(0, 0, -min(10, max(2, tip[2] - 4)))
        s.rod(tip, b, .5, "line", n=5)
        s.blob(b, (1.0, 1.8, 1.2), "line", n=(6, 9))
    if q > .5:                                                     # the rope with which it is pulled down
        s.rod(V(-20, 0, 5), top + A @ V(0, 0, 25), .5, "line", n=5)
    s.rod(V(-20, -11, 6), V(-20, 11, 6), 1.7, "v3")


def mayan(s, t):
    """A springy trunk that is bent back with ropes and flies up, a golden bowl at its end; before it a face of gold."""
    q = 0 if t is None else t
    for e in (1, -1):
        s.box(V(-1, e * 9, 4), (46, 5, 6), "m2")
        s.box(V(-1, e * 9, 7.6), (47, 5.6, 1.4), "bronze")
        for x in (-22.6, 21.4):
            s.lathe(V(x, e * 9, 4.4), turn(0, 90 if x > 0 else -90), [(3.6, 0), (3.4, 1.6), (1.6, 3), (.1, 3.2)], "jade", 12)
        s.tube([V(12, e * 9, 6), V(11, e * 9.4, 18), V(9, e * 8.6, 26)], [3.2, 2.8, 2.6], "m1", 10, 4)
        for z in (11, 17):
            s.lathe(V(11.8 - (z - 11) * .1, e * 9.2, z), np.eye(3), [(3.0, -1.1), (3.6, -.9), (3.6, .9), (3.0, 1.1)], "bronze", 12)
        s.tube([V(9, e * 8.6, 26), V(8, e * 11, 31), V(6, e * 11.6, 36)], [2.6, 1.8, .4], "tusk", 9, 4)
    for x in (-18, 2, 16):
        s.box(V(x, 0, 3.6), (6, 19, 4.6), "m1")
    s.rod(V(10, -9, 22), V(10, 9, 22), 2.4, "m1")
    # the face of the sun before it
    c, R = V(23.5, 0, 9.5), turn(0, 82)
    s.lathe(c, R, [(.1, 2.6), (3, 2.4), (5.2, 1.2), (5.6, 0), (.1, -.4)], "bronze", 18)
    for i in range(12):
        w = i * math.pi / 6
        d = R @ V(math.cos(w), math.sin(w), 0)
        s.rod(c + d * 5, c + d * 9.4, 1.5, "bronze" if i % 2 else "paint", .3, 6)
    for e in (1, -1):
        s.blob(c + R @ V(-1.6, e * 2, 2.4), (.9, .9, .7), "black", n=(5, 7))
    # cloth in the player's colour over the sides
    for e in (1, -1):
        s.box(V(-7, e * 12.0, 5.4), (15, 1, 8.4), "team")
        s.box(V(-7, e * 12.2, 1.8), (15.4, 1.1, 1.3), "bronze")
    # the trunk
    bend = shot(q, ((0, 112), (.08, 20), (.14, -26), (.24, 16), (.34, -9), (.44, 5), (.5, 0), (.95, 112), (1, 112)))
    n, long = 14, 37
    x, z, pts = 8.0, 5.0, [V(8, 0, 5)]
    for i in range(n):
        w = math.radians(-bend * ((i + .5) / n) ** .8 * 1.0 - 4)
        x, z = x + math.sin(w) * long / n, z + math.cos(w) * long / n
        pts.append(V(x, 0, z))
    s.tube(pts, [3.0 - 1.5 * i / n for i in range(n + 1)], "cane", 10, 1, straight=True)
    for i in range(1, n, 2):
        d = unit(pts[i + 1] - pts[i])
        s.rod(pts[i], pts[i] + d * 1.1, 3.4 - 1.5 * i / n, "knot", n=10)
    tip, d = pts[-1], unit(pts[-1] - pts[-2])
    up = V(-d[2], 0, d[0])                                         # the open side: up when it is bent back
    up = up if bend > 60 or up[0] < 0 else -up
    if bend > 60 and up[2] < 0:
        up = -up
    y = V(0, 1, 0)
    B = np.stack([np.cross(y, up), y, up], 1)
    c = tip + d * 3.6
    s.lathe(c, B, [(.1, -1.3), (3.4, -.9), (5.6, .5), (5.8, 1.4), (5.0, 1.4), (3.2, 0), (.1, -.4)], "gold", 16)
    if q < .01 or q > .94:
        stone(s, c + up * 2.8, 4.4, "stone2")
    for e in (1, -1):                                              # feathers
        for k, m in ((0, "paint"), (1, "jade"), (2, "blue")):
            a = pts[-3 - k] + y * e * 1.4
            s.tube([a, a - d * 3 + y * e * 4 - up * 1, a - d * 8 + y * e * 5.6 - up * 2.4], [(.4, .8), (.4, 1.7), (.2, .3)], m, 7, 3, side=up)
    # the ropes and the winch
    s.rod(V(-20, -11, 9), V(-20, 11, 9), 2.0, "m1")
    for e in (1, -1):
        for a in (0, 90):
            H = turn(0, a + 30 + 540 * max(0, q - .5))
            s.rod(V(-20, e * 12.6, 9) - H @ V(0, 0, 5.4), V(-20, e * 12.6, 9) + H @ V(0, 0, 5.4), .8, "tusk", n=6)
        if t is None or q < .01 or q > .48:
            s.rod(V(-20, e * 2.4, 10), pts[-4] + y * e * 1.6, .5, "line", n=5)


def trojan(s, t):
    """A thrower of stones with two arms in bundles of ropes, white and blue with bronze, over its slide the head of a horse."""
    q = 0 if t is None else t
    # the stand
    s.lathe(V(0, 0, 0), np.eye(3), [(13, 0), (13, 2.4), (10.6, 3.4), (.1, 3.4)], "t3", 24)
    s.lathe(V(0, 0, 0), np.eye(3), [(13.3, .7), (13.7, 1), (13.7, 1.7), (13.3, 2)], "bronze", 24)
    s.lathe(V(0, 0, 3), np.eye(3), [(4.4, 0), (3.4, 3), (3.0, 10), (4.2, 13), (.1, 13.6)], "t1", 14)
    for h in (4.4, 11.6):
        s.lathe(V(0, 0, h), np.eye(3), [(3.6, 0), (4.6, .5), (4.6, 1.3), (3.6, 1.8)], "bronze", 14)
    for a in (60, 180, 300):
        s.rod(turn(a) @ V(11, 0, 3), turn(a) @ V(2, 0, 13), 1.3, "t2")
    T = turn(0, -16 + shot(q, ((0, 0), (.08, -5), (.25, 0), (1, 0))))   # the slide rises to the front
    o = V(0, 0, 18)
    p = lambda x, y, z: o + T @ V(x, y, z)
    s.box(p(-3, 0, 0), (50, 6.4, 3.4), "t2", T)
    for e in (1, -1):
        s.box(p(-3, e * 3.2, 1.6), (50, 1.2, 2.2), "t1", T)
    for x in (-26, -12, 6):
        s.box(p(x, 0, 0), (2, 7.8, 4.4), "bronze", T)
    pull = shot(q, ((0, 1), (.07, 0), (.12, .12), (.18, 0), (.45, 0), (.94, 1), (1, 1)))
    back = p(12 - 27 * pull, 0, 4)
    for z in (-6.4, 9.4):                                          # the frame with the ropes
        s.box(p(13, 0, z), (6.4, 30, 2.4), "t1", T)
        s.box(p(16.3, 0, z), (.7, 29, 1.2), "t3", T)
    for e in (1, -1):
        s.box(p(13, e * 5, 1.6), (4.6, 2, 15), "t1", T)
        s.box(p(13, e * 14.6, 1.6), (4.6, 2, 15), "t1", T)
        s.rod(p(13, e * 9.8, -7), p(13, e * 9.8, 10), 2.7, "line", n=11)
        for z in (-8.4, 10.4):
            s.lathe(p(13, e * 9.8, z), T, [(.1, -.6), (3.8, -.5), (3.8, 1.0), (2.2, 1.6), (.1, 1.7)], "bronze", 14)
        end = p(13 + 5 - 15 * pull, e * (28 - 3.4 * pull), 2)
        a = p(13, e * 10.6, 2)
        s.tube([a, (a + end) / 2 + T @ V(1.8, 0, .4), end], [2.2, 1.8, 1.1], "t2", 9, 3)
        s.rod(end - T @ V(.8, 0, 0), end + T @ V(.8, 0, 0), 1.6, "bronze", n=8)
        s.rod(end, back + T @ V(0, e * 2, 0), .5, "line", n=5)
        # the player's colour on the shields before the ropes
        s.lathe(p(17, e * 9.8, 1.6), T @ turn(0, 90), [(.1, 1.4), (4.2, 1.1), (5.0, 0), (.1, -.4)], "team", 16)
        s.lathe(p(17, e * 9.8, 1.6), T @ turn(0, 90), [(4.9, -.2), (5.7, 0), (5.7, .6), (4.9, .8)], "bronze", 16)
    s.box(back + T @ V(-1.4, 0, 0), (3, 5.4, 4.4), "bronze", T)
    if q < .01 or q > .95:
        stone(s, back + T @ V(4, 0, 1.4), 4.2, "stone2")
    # the horse
    s.tube([p(16, 0, 9), p(18, 0, 15), p(21, 0, 20.4), p(24, 0, 22.6)], [3.6, 3.0, 2.6, 2.6], "bronze", 11, 4)
    s.tube([p(23, 0, 23.4), p(26.6, 0, 21.4), p(30, 0, 17.4), p(30.8, 0, 16.4)], [2.4, 2.6, 1.9, 1.5], "bronze", 11, 4)
    for e in (1, -1):
        s.tube([p(22.4, e * 1.4, 24.6), p(22, e * 1.8, 28.6)], [1.1, .3], "bronze", 6, 2)
        s.blob(p(26, e * 2.2, 22.6), (.8, .6, .8), "black", n=(5, 7))
    for i in range(6):
        k = i / 5
        c = p(21.6 - 7.4 * k, 0, 25.4 - 13 * k)
        s.box(c, (3.4, 1.8, 3.2), "t3", T @ turn(0, 40))
    # the winch
    s.rod(p(-25, -7, 0), p(-25, 7, 0), 1.6, "t2")
    for e in (1, -1):
        for a in (0, 90):
            H = turn(0, a + 15 + 540 * max(0, q - .45))
            s.rod(p(-25, e * 7.6, 0) - H @ V(0, 0, 5), p(-25, e * 7.6, 0) + H @ V(0, 0, 5), .75, "t1", n=6)
    if t is None or q < .01 or q > .44:
        s.rod(p(-25, 0, 2), back, .5, "line", n=5)


TRIBES = dict(roman=roman, viking=viking, mayan=mayan, trojan=trojan)
# the shot is quick, winding up is slow
TIMES = 0, .07, .13, .2, .3, .42, .52, .62, .72, .82, .9, 1
MORE = dict(cell=(140, 162), point=(70, 112), sharp=.4, crease=.4, reach=3)


def main(tribes_, looks, manner, more):
    """Paints the machines whose tribes are in the arguments."""
    import paint
    a = sys.argv[sys.argv.index("--") + 1:]
    out, names, which, draft = a[0], a[1].split(","), a[2].split(","), a[-1] == "draft"
    os.makedirs(out, exist_ok=True)
    for tribe in names:
        for act in which:
            shapes = []
            for t in [None] if act == "walk" else TIMES[1::2] if draft else TIMES:
                shapes.append(Shape())
                tribes_[tribe](shapes[-1], t)
            body, grey, fallen = paint.sheet(shapes, looks, manner, f"{out}/{manner}-{tribe}-catapult-{act}", 2 if draft else 4, headings=paint.HEADINGS[1:3] if draft and act == "fight" else paint.HEADINGS, **more)
            np.savez_compressed(f"{out}/{manner}-{tribe}-catapult-{act}.npz", body=body, grey=grey, shadow=fallen, point=more["point"])
            print("done", tribe, act, flush=True)


if __name__ == "__main__":
    main(TRIBES, LOOKS, "s4", MORE)
