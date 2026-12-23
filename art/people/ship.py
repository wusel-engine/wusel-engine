# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Warships for the four tribes of The Settlers III, each with the engine its army has on wheels.

    blender -b --python ship.py -- OUT TRIBE[,TRIBE] ACT[,ACT] [draft]      acts: walk, fight, turn, build

The origin lies amidships on the water. A ship looks along x, port is y."""
import math
import os
import sys
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cart import C, WOOD, bed, sacks
from figure import Shape, V, smooth, turn, unit

G = (.11, .9, .9)
LOOKS = {**WOOD, **dict(
    tusk=C(204, 164, 98, shine=.15, vary=.3),
    # Romans: red pine; Egyptians: bundled reed; Asians: tarred hull and bleached deck; Amazons: red cedar with golden cane
    r1=C(192, 89, 30, vary=.56, grain=G, bump=.9), r2=C(165, 69, 20, vary=.56, grain=G, bump=.9), r3=C(130, 60, 24, vary=.52, grain=G), rdeck=C(205, 109, 55, vary=.56, grain=G, bump=.8), rdeck2=C(185, 87, 40, vary=.56, grain=G, bump=.8),
    e1=C(214, 138, 24, vary=.56, grain=(.3, .9, .9), bump=1), e2=C(182, 104, 14, vary=.56, grain=(.3, .9, .9), bump=1), e3=C(150, 80, 22, vary=.52, grain=G), edeck=C(226, 158, 36, vary=.46, grain=G, bump=.8), edeck2=C(202, 124, 22, vary=.46, grain=G, bump=.8), tiles=C(34, 71, 180, vary=.52, grain=(.9, .9, .9)),
    a1=C(99, 87, 69, vary=.62, grain=G, bump=.9), a2=C(67, 55, 44, vary=.62, grain=G, bump=.9), a3=C(160, 116, 80, vary=.46, grain=G), adeck=C(205, 181, 138, vary=.42, grain=G, bump=.8), adeck2=C(180, 151, 108, vary=.42, grain=G, bump=.8), straw=C(195, 133, 37, vary=.52, grain=(.9, .2, .9), bump=1), straw2=C(165, 99, 22, vary=.52, grain=(.9, .2, .9), bump=1),
    m1=C(171, 94, 37, vary=.58, grain=G, bump=.9), m2=C(133, 62, 25, vary=.58, grain=G, bump=.9), m3=C(186, 116, 40, vary=.42, grain=G), mdeck=C(143, 59, 29, vary=.52, grain=G, bump=.8), mdeck2=C(113, 40, 20, vary=.52, grain=G, bump=.8),
    sacking=C(190, 150, 98, vary=.3, grain=(.5, .5, .5), bump=.8), seam=C(84, 46, 26, vary=.4), inside=C(74, 58, 48, vary=.3), bronze=C(206, 140, 50, shine=.6, rough=.3, vary=.15), black=C(26, 22, 28, vary=.2), stone=C(142, 142, 146, vary=.3, grain=(.6, .6, .6), bump=.6), line=C(66, 48, 36), flame=C(255, 200, 60, glow=.6, vary=.2), smoke=C(206, 204, 200, vary=.2), canvas=C(222, 204, 160, vary=.25, grain=(.5, .5, .12), bump=.8, glow=.06), sail=dict(color="team", vary=.25, grain=(.5, .5, .12), bump=.8, bright=.95, glow=.06),
)}


def hull(s, x0, x1, beam, deck, rise, mats, planks, strakes=5, wall=6.5, blunt=(3.0, 2.2), full=(.55, .7), rail="r3", m=44):
    """Planked sides, a deck and a rail. rise = how much higher stern and bow are; blunt, full = how round they are.
    Gives back width and height of the deck for a place x."""
    c, half = (x0 + x1) / 2, (x1 - x0) / 2
    u = np.linspace(-1, 1, m)
    side = lambda v: (np.asarray(v) > 0).astype(int)
    P, Q, R = np.array(blunt), np.array(full), np.array(rise)
    wide = lambda v: beam * np.maximum(1 - np.abs(v) ** P[side(v)], 0) ** Q[side(v)] + .25
    high = lambda v: deck + R[side(v)] * np.abs(v) ** 2.4
    x = c + u * half
    for e in (1, -1):
        for i in range(strakes):
            rows = []
            for t, o in ((i / strakes, 1.9), ((i + 1) / strakes, 0)):  # each strake lies over the one below
                top = high(u) + wall
                z = -1.5 + (top + 1.5) * t
                k = 1 - .42 * (1 - t) ** 2.2
                rows.append(np.stack([c + u * half * (.86 + .14 * t ** .6), e * (wide(u) * k + o), z], 1))
            s.grid(np.array(rows)[::e], mats[i % len(mats)], closed=False)
        inner = np.array([np.stack([x, e * (wide(u) - .9), high(u) + h], 1) for h in (0, wall)])
        s.grid(inner[::-e], mats[-1], closed=False)
        s.tube(np.stack([x, e * (wide(u) - .2), high(u) + wall + .3], 1)[::2], [2.1] * len(x[::2]), rail, 8, 1, straight=True)
    # the deck: narrow planks along the ship with dark seams, a beam across now and then
    v = np.linspace(-.985, .985, 30)
    w, px, z = wide(v) - .6, c + v * half, high(v)
    s.grid(np.array([np.stack([px, e * w, z - .7], 1) for e in (1, -1)]), "seam", closed=False, soft=False)
    broad, n = 4.2, int(np.ceil(beam / 4.2))
    for i in range(-n, n):
        y0, y1 = np.clip(i * broad, -w, w), np.clip((i + 1) * broad - .9, -w, w)
        for j, (k0, k1) in enumerate(((0, 9), (9, 20), (20, 29)) if i % 2 else ((0, 15), (15, 29))):  # boards end at different places
            k = slice(k0, k1 + 1)
            s.grid(np.array([np.stack([px[k], y[k], z[k]], 1) for y in (y1, y0)]), planks[(i * 2 + j * 3 + i // 3) % len(planks)], closed=False, soft=False)
    for i in range(3, 29, 4):
        s.tube([V(px[i], -w[i], z[i] + .1), V(px[i], w[i], z[i] + .1)], [1.1, 1.1], planks[-1], 6, 1, straight=True)
    at = lambda px: (float(wide((px - c) / half)), float(high((px - c) / half)))
    return at


def gear(s, at, spots, wood="wood"):
    """What lies about on deck: b a barrel, c a crate, s a sack. spots = (kind, x, y)."""
    for i, (k, x, y) in enumerate(spots):
        z = at(x)[1]
        if k == "b":
            s.lathe(V(x, y, z), np.eye(3), [(4.0, 0), (5.2, 4.6), (4.2, 9.4), (.1, 9.0)], wood, 12)
            s.lathe(V(x, y, z), np.eye(3), [(4.6, 3.4), (5.5, 3.6), (5.5, 5.8), (4.6, 6.0)], "wood3", 12, soft=False)
        elif k == "c":
            s.box(V(x, y, z + 4), (11, 9, 8), wood, turn(17 * (i % 3 - 1)))
        else:
            s.blob(V(x, y, z + 3), (5.6, 4.4, 4.0), "sacking", turn(40 * i), (8, 10), rough=.1, seed=i)


def mast(s, x, z0, z1, mat, r=1.7, stays=()):
    s.rod(V(x, 0, z0), V(x, 0, z1), r * 1.35, mat, r * .95, n=10)
    for q in stays:
        s.rod(V(x, 0, z1 - 4), V(*q), .55, "line", n=5)


def square_sail(s, x, z0, z1, wide, mats, yaw=14, belly=7.0, yard="r3", n=20, stripes=7, slope=0.0):
    """Hangs from a yard, swings around the mast; mats take turns from side to side."""
    T = turn(yaw)
    y = np.linspace(-1, 1, stripes * 4 + 1)
    z = np.linspace(0, 1, n)
    p = np.array([[T @ V(belly * math.sin(math.pi * min(t * .92 + .04, 1)) * (1 - .45 * abs(a) ** 2) + 1.6, a * wide * (.92 + .10 * t), 0) + V(x, 0, z0 + (z1 - z0) * t + slope * a + 1.3 * (1 - t) * math.cos(a * 3.1)) for a in y] for t in z])
    for k, mat in enumerate(mats):
        keep = lambda i, j: (j // 4) % len(mats) == k
        s.grid(p, mat, closed=False, keep=keep)
        s.grid(p + T @ V(-.35, 0, 0), mat, closed=False, keep=keep)
    a, b = T @ V(1.6, -wide * 1.1, 0), T @ V(1.6, wide * 1.1, 0)
    s.tube([V(x, 0, z1 + .8 - slope) + a, V(x, 0, z1 + 1.8), V(x, 0, z1 + .8 + slope) + b], [1.6, 2.4, 1.6], yard, 8, 4)
    for q in (p[0][0], p[0][-1]):
        s.rod(q, V(x - 26, q[1] * .8, z0 - 6), .3, "line", n=5)


def fan_sail(s, x, z0, high, wide, mat, batten="a3", yaw=38, n=6):
    """The sail of a junk: mats between battens, the free edge curved."""
    T = turn(yaw)
    for i in range(n):
        t0, t1 = i / n, (i + 1) / n
        w = lambda t: (wide * (.78 + .5 * math.sin(math.pi * (t * .82 + .06))) * (1 - .52 * t ** 3), -wide * .26 * (1 - .5 * t))
        rise = lambda t, a: high * t + a * .20 * high * t
        rows = np.array([[V(x, 0, z0) + T @ V(1.2 + 1.0 * math.sin(math.pi * (t - t0) / (t1 - t0)), w(t)[1] + (w(t)[0] - w(t)[1]) * a, 0) + V(0, 0, rise(t, a)) for a in np.linspace(0, 1, 9)] for t in np.linspace(t0, t1, 5)])
        s.grid(rows, mat, closed=False)
        s.grid(rows - T @ V(.4, 0, 0), mat, closed=False)
        s.rod(rows[-1][0] + T @ V(.4, 0, 0), rows[-1][-1] + T @ V(.4, 0, 0), .55, batten, n=6)
    s.rod(V(x, 0, z0) + T @ V(1.6, -wide * .26, 0), V(x, 0, z0) + T @ V(1.6, wide * .85, 0), .8, batten, n=6)


def tower(s, x0, x1, wide, z, high, mats, post, crown=True):
    """A platform with planked walls and battlements."""
    bed(s, x0, x1, wide, z, high, mats=mats, n=max(2, int(high / 3)), posts=False)
    for x in (x0, x1):
        for e in (1, -1):
            s.box(V(x, e * wide, z + high / 2 + .6), (2.2, 2.2, high + 2.4), post)
    if crown:
        for e in (1, -1):
            for x in np.arange(x0 + 3, x1 - 1.5, 4.6):
                s.box(V(x, e * wide, z + high + 1.8), (2.6, 1.6, 2.8), mats[0])
        for x in (x0, x1):
            for y in np.arange(-wide + 3.4, wide - 2, 4.6):
                s.box(V(x, y, z + high + 1.8), (1.6, 2.6, 2.8), mats[0])


def roof(s, x0, x1, wide, z, high, mats, over=2.5, ridge="red"):
    """Straw on a gable whose eaves turn up."""
    n = 9
    xs = np.linspace(x0 - over, x1 + over, 9)
    for e in (1, -1):
        rows = [np.array([[x, e * (wide + over) * t, z + high * (1 - t) ** 1.35 + 1.8 * abs((x - (x0 + x1) / 2) / ((x1 - x0) / 2 + over)) ** 4 * t] for x in xs]) for t in np.linspace(0, 1, n)]
        for k, m in enumerate(mats):
            s.grid(np.array(rows)[::-e], m, closed=False, keep=lambda i, j: (j + i // 2) % len(mats) == k)
        low = np.array(rows) - (0, 0, .9)
        s.grid(low[::e], mats[-1], closed=False)
        s.tube(rows[-1], [.8] * len(xs), mats[-1], 6, 1, straight=True)
    s.tube([V(x0 - over - 1, 0, z + high + 2.2), V((x0 + x1) / 2, 0, z + high + .4), V(x1 + over + 1, 0, z + high + 2.2)], [.8, 1.1, .8], ridge, 8, 4)


def shields(s, at, xs, mats, r=3.6, rail=2.0, boss="bronze"):
    for i, x in enumerate(xs):
        w, z = at(x)
        for e in (1, -1):
            q = V(x, e * (w + 1.0), z + rail)
            R = turn(0, 0, -e * 78)
            s.lathe(q, R, [(.1, 1.6 * 1), (r * .5, 1.35), (r * .82, .7)], mats[i % len(mats)], 14)
            s.lathe(q, R, [(r * .82, .75), (r, .4), (r, -.2)], boss, 14)
            s.blob(q + R @ V(0, 0, 1.7), (.95, .95, .6), boss, R, (6, 8))


def shot(t, keys):
    """Straight lines between (time, value) pairs."""
    return float(np.interp(t, [k[0] for k in keys], [k[1] for k in keys]))


# --- the engines; t runs from 0 to 1, None rests

def catapult(s, x, z, t):
    q = 0 if t is None else t
    for e in (1, -1):
        s.box(V(x, e * 5.6, z + 1.8), (25, 2.6, 3.4), "wood")
        s.box(V(x + 5, e * 5.6, z + 8.6), (3.2, 2.6, 11), "wood")
        s.rod(V(x - 6, e * 5.6, z + 3), V(x + 4, e * 5.6, z + 12), .9, "wood2")
        s.lathe(V(x - 2, e * 7.2, z + 4), turn(0, 0, 90), [(.1, -1.2), (3.0, -1.0), (3.0, 1.0), (.1, 1.2)], "wood3", 12)
    s.rod(V(x + 5, -7.5, z + 14.4), V(x + 5, 7.5, z + 14.4), 1.5, "wood2")
    s.rod(V(x - 2, -8, z + 4), V(x - 2, 8, z + 4), 1.9, "rope", n=10)
    a = shot(q, ((0, -64), (.18, -64), (.34, 14), (.45, 4), (.6, 0), (1, -64)))
    A = turn(0, a)
    root = V(x - 2, 0, z + 4)
    s.rod(root, root + A @ V(0, 0, 21), 1.35, "wood", 1.0)
    c = root + A @ V(0, 0, 22.5)
    s.lathe(c, A @ turn(0, -90), [(.6, -1.6), (3.0, -.9), (4.0, 1.2), (3.5, 1.3), (2.4, -.2), (.1, -.6)], "iron", 14)
    if t is None or q < .3 or q > .92:
        s.blob(c + A @ V(-1.4, 0, 0), (2.9, 2.8, 2.8), "stone", n=(8, 11), rough=.14)


def ballista(s, x, z, t):
    q = 0 if t is None else t
    s.rod(V(x, 0, z), V(x, 0, z + 9), 2.2, "wood3", 1.6)
    for a in (40, 160, 280):
        s.rod(V(x, 0, z + 7), V(x, 0, z) + turn(a) @ V(8.5, 0, 0), .9, "wood2")
    k = z + 11
    s.box(V(x - 1, 0, k), (32, 3.4, 2.4), "wood")
    s.box(V(x - 1, 0, k + 1.4), (30, 1.6, .8), "gold")
    pull = shot(q, ((0, 1), (.2, 1), (.26, 0), (.55, 0), (.9, 1)))
    back = V(x + 9 - 17 * pull, 0, k + 2.2)
    for e in (1, -1):
        s.box(V(x + 11, e * 4.0, k + .8), (4.2, 3.4, 6.4), "wood2")
        s.rod(V(x + 11, e * 4.0, k - 2.6), V(x + 11, e * 4.0, k + 4.6), 1.35, "rope", n=9)
        end = V(x + 11 - 5.5 * pull, e * (17 - 2.2 * pull), k + 1.6)
        s.tube([V(x + 11, e * 4.4, k + 1.4), (V(x + 11, e * 4.4, k + 1.4) + end) / 2 + V(1.4, 0, .4), end], [1.5, 1.3, .8], "wood", 8, 3)
        s.rod(end, back, .38, "white", n=5)
    if t is None or q < .24 or q > .9:
        arrow(s, back, 27)
    s.lathe(V(x - 14, 0, k), turn(0, 0, 90), [(.1, -4), (1.2, -4), (1.2, 4), (.1, 4)], "wood3", 9)


def arrow(s, a, n, mat="wood2"):
    s.rod(a, a + V(n, 0, 0), .8, mat, n=7)
    s.lathe(a + V(n, 0, 0), turn(0, 90), [(2.4, -.4), (.1, 6.4)], "nail", 4, caps=(0,), soft=False)
    for r in (0, 90):
        s.box(a + V(2.6, 0, 0), (4.6, 4.6 if r else .4, .4 if r else 4.6), "team")


def cannon(s, x, z, t):
    q = 0 if t is None else t
    kick = shot(q, ((0, 0), (.18, 0), (.26, -5.5), (.4, -4.5), (.9, 0)))
    o = V(x + kick, 0, z)
    for e in (1, -1):
        s.box(o + V(-1, e * 3.9, 4.6), (17, 1.7, 5.4), "red")
        for a in (-6, 5):
            s.lathe(o + V(a, e * 5.6, 2.8), turn(0, 0, 90), [(.1, -.9), (2.8, -.8), (2.8, .8), (.1, .9)], "wood3", 12)
    R = turn(0, 82)
    s.lathe(o + V(-10, 0, 7.4), R, [(.1, -2.6), (1.5, -2.2), (1.2, -.6), (3.9, 0), (4.0, 7), (3.5, 7.4), (3.4, 14), (3.8, 14.4), (3.8, 16), (3.1, 16.4), (2.9, 24), (4.3, 26.5), (4.4, 28), (2.4, 28.2), (2.2, 25)], "bronze", 18)
    m = o + V(-10, 0, 7.4) + R @ V(0, 0, 28)
    for k in (.2, .55):
        s.lathe(o + V(-10, 0, 7.4), R, [(4.05, 28 * k), (4.3, 28 * k + .2), (4.3, 28 * k + 1.2), (4.05, 28 * k + 1.4)], "gold", 18)
    if t is not None and .16 < q < .8:
        f = max(0, 1 - abs(q - .24) / .10)
        if f:
            s.blob(m + V(6 * f + 1, 0, .6), (8 * f + .5, 3.6 * f + .4, 3.6 * f + .4), "flame", n=(8, 10), rough=.2)
        g = smooth(.18, .7, q)
        rnd = np.random.RandomState(3)
        for i in range(7):
            r = (2.2 + 3.4 * g) * rnd.uniform(.7, 1.1) * (1 - smooth(.55, .84, q))
            if r > .8:
                s.blob(m + V(6 + 16 * g * rnd.uniform(.5, 1.2), rnd.uniform(-1, 1) * 7 * g, rnd.uniform(0, 1) * 10 * g + 1), (r, r, r), "smoke", n=(8, 10), rough=.15, seed=i)


def gong(s, x, z, t):
    q = 0 if t is None else t
    for e in (1, -1):
        s.tube([V(x, e * 14.5, z), V(x, e * 16.5, z + 12), V(x, e * 12, z + 25), V(x, e * 4.5, z + 30.5)], [2.2, 2.0, 1.5, .5], "tusk", 10, 4)
        s.lathe(V(x, e * 14.5, z + .5), np.eye(3), [(2.9, 0), (2.9, 3), (2.2, 3.4)], "bronze", 12)
    s.rod(V(x, -10.5, z + 26.6), V(x, 10.5, z + 26.6), 1.2, "wood3")
    swing = 0 if t is None else 13 * math.sin((q - .3) * 24) * math.exp(-(q - .3) * 5) if q > .3 else 0
    R = turn(0, swing)
    top = V(x, 0, z + 26)
    c = top + R @ V(0, 0, -12.6)
    F = R @ turn(0, 90)
    s.lathe(c, F, [(.1, 1.9), (2.6, 1.8), (3.4, .9), (6.6, .9), (7.4, 1.3), (9.6, .8), (9.9, -.6), (9.4, -1.0), (.1, -.7)], "gold", 26)
    s.lathe(c, F, [(5.0, .95), (5.1, 1.15), (6.0, 1.15), (6.1, .95)], "team", 26)
    for e in (1, -1):
        s.rod(top + R @ V(0, e * 6, 0), top + R @ V(0, e * 6, -5.4), .4, "rope", n=5)
    a = shot(q, ((0, 52), (.14, 74), (.3, 3), (.42, 30), (.7, 52), (1, 52)))  # the ram that strikes it
    H = turn(0, a)
    p = V(x - 13, 0, z + 26)
    s.rod(p + V(0, -10, 0), p + V(0, 10, 0), 1.0, "wood3")
    for e in (1, -1):
        s.rod(V(x - 13, e * 10, z), V(x - 13, e * 10, z + 27.5), 1.2, "m3")
    k = p + H @ V(0, 0, -12.4)
    s.rod(p, k, .7, "rope")
    s.tube([k + V(-9, 0, 0), k + V(8, 0, 0)], [2.0, 2.3], "wood2", 10, 2)
    s.blob(k + V(9.4, 0, 0), (2.8, 3.1, 3.1), "team", n=(8, 11))


# --- the ships

def roman(s, t):
    at = hull(s, -84, 84, 21, 12, (5, 6), ("r1", "r2"), ("rdeck", "rdeck2", "r1", "rdeck", "r2"), rail="r3")
    # the bow runs out into a bronze ram, above it a curled stem
    s.tube([V(72, 0, 3), V(86, 0, 2.6), V(95, 0, 3.4)], [(4.6, 3.8), (3.6, 2.8), (1.2, 1.2)], "r3", 10, 4)
    s.tube([V(80, 0, 14), V(89, 0, 24), V(91, 0, 33), V(85, 0, 38), V(80.5, 0, 35)], [2.6, 2.2, 1.7, 1.3, .9], "r2", 10, 5)
    s.tube([V(-80, 0, 16), V(-91, 0, 26), V(-93, 0, 38), V(-86, 0, 44), V(-79, 0, 41)], [2.8, 2.5, 2.0, 1.5, .8], "r2", 10, 5)
    for e in (1, -1):  # eyes at the bow
        s.blob(V(74, e * 7.6, 12.5), (2.8, .9, 1.8), "white", turn(-e * 24), (7, 10))
        s.blob(V(74.4, e * 8.1, 12.5), (1.2, .8, 1.2), "black", turn(-e * 24), (6, 8))
    shields(s, at, range(-46, 59, 17), ("team", "canvas"), 6.0)
    w, z = at(-62)
    tower(s, -77, -50, 13, 17, 11, ("r1", "r2"), "r3")
    s.box(V(-63.5, 0, 27.6), (26, 25, 1), "rdeck")
    mast(s, -14, 12, 84, "r3", 2.0, ((-62, 12, 28), (-62, -12, 28), (62, 0, 18)))
    square_sail(s, -14, 31, 75, 32, ("sail", "canvas"), belly=9)
    s.tube([V(-14, 0, 84), V(-20, 0, 85), V(-27, 0, 82.6), V(-33, 0, 83.4)], [(.5, 2.2), (.4, 2.0), (.4, 1.4), (.3, .3)], "team", 8, 4, side=V(0, 1, 0))
    gear(s, at, (("b", -30, 9), ("b", -24, 12), ("c", -34, -9), ("s", 4, -11),))
    catapult(s, 34, at(34)[1], t)


def egyptian(s, t):
    at = hull(s, -88, 88, 20, 11, (10, 10), ("e1", "e2", "e1"), ("edeck", "edeck2", "e1", "edeck", "e2"), rail="e3", blunt=(2.6, 2.6), full=(.62, .62), strakes=5)
    for d in (1, -1):  # both ends rise as bundles that open like a flower
        s.tube([V(80 * d, 0, 20), V(94 * d, 0, 30), V(98 * d, 0, 44), V((92 if d > 0 else 88) * d, 0, 55)], [4.0, 3.2, 2.5, 2.4], "e1", 12, 5)
        c = V((92 if d > 0 else 88) * d, 0, 55)
        R = turn(0, -d * 34)
        s.lathe(c, R, [(2.4, -1), (2.8, 1), (4.0, 4), (4.8, 6), (.2, 5.6)], "tiles", 14)
        s.lathe(c, R, [(4.7, 5.8), (5.1, 6.0), (4.8, 6.8), (.2, 6.6)], "e2", 14)
        for k in (.35, .7):
            q = V((80 + 14 * k + 2) * d, 0, 20 + 16 * k)
            s.lathe(q, turn(0, d * 38), [(4.2, -1.1), (4.4, -.9), (4.4, .9), (4.2, 1.1)], "red", 14)
    for x in range(-66, 67, 12):  # ropes around the bundles
        w, z = at(x)
        for e in (1, -1):
            s.tube([V(x, e * (w + .6), z + 4.6), V(x, e * (w * .97 + .9), z * .55 + 2), V(x, e * (w * .74 + 1.0), 0)], [.8, .8, .8], "e3", 6, 3)
    shields(s, at, range(-60, 61, 17), ("team", "white", "team"), 5.0, boss="gold", rail=1.2)
    # deck house: blue tiles below, open above, a canopy in the player's colour
    z = at(-52)[1]
    bed(s, -66, -38, 12, z, 9, mats=("tiles", "tiles"), n=3, posts=False)
    for x in (-66, -38):
        for e in (1, -1):
            s.lathe(V(x, e * 12, z), np.eye(3), [(1.4, 0), (1.2, 20), (2.6, 24), (2.8, 25), (.2, 25.4)], "e3", 10)
    s.box(V(-52, 0, z + 9.6), (30, 25, 1.2), "edeck")
    s.box(V(-52, 0, z + 26), (34, 29, 1.6), "gold")
    s.box(V(-52, 0, z + 27.3), (31, 26, 1.4), "team")
    mast(s, -8, 11, 82, "e3", 2.0, ((-66, 0, 48), (70, 0, 24)))
    square_sail(s, -8, 31, 73, 33, ("sail", "sail", "gold", "sail", "sail"), belly=8, yard="e3", stripes=5)
    gear(s, at, (("b", -26, 10), ("s", -24, -10), ("c", 12, 11), ("b", 10, -11),))
    ballista(s, 42, at(42)[1], t)


def asian(s, t):
    at = hull(s, -86, 86, 22, 11, (11, 7), ("a1", "a2"), ("adeck", "adeck2", "a3", "adeck"), rail="a3", blunt=(4.4, 2.0), full=(.5, .8))
    # the dragon at the bow
    s.tube([V(78, 0, 18), V(88, 0, 25), V(92, 0, 34), V(98, 0, 38)], [3.4, 3.0, 2.9, 3.2], "gold", 12, 5)
    s.tube([V(97, 0, 38.6), V(104, 0, 37.4), V(108, 0, 36.6)], [(3.4, 3.0), (2.4, 2.2), (1.6, 1.6)], "gold", 10, 3)
    s.tube([V(98, 0, 35.8), V(105, 0, 33.2)], [(1.6, 2.2), (.8, 1.3)], "red", 8, 2)
    for e in (1, -1):
        s.tube([V(96, e * 1.8, 41), V(91, e * 3.4, 46), V(84, e * 4.2, 48)], [1.1, .9, .3], "gold", 7, 3)
        s.blob(V(100.6, e * 2.4, 40), (1.1, .8, 1.1), "black", n=(6, 8))
    for i in range(4):
        q = V(88 + 1.0 * i, 0, 27 + 4 * i)
        s.tube([q + V(-2.6, 0, 0), q + V(-6.4, 0, 3.4)], [(.5, 1.8), (.2, .3)], "red", 7, 2, side=V(0, 1, 0))
    for x in range(-34, 60, 15):  # fenders
        w, z = at(x)
        for e in (1, -1):
            s.tube([V(x, e * (w + 1.6), z + 3), V(x, e * (w + 2.2), z - 2.4)], [1.2, 2.2], "rope", 9, 2)
            s.rod(V(x, e * w, z + 4.6), V(x, e * (w + 1.6), z + 2), .4, "line", n=5)
    # castle at the stern with two roofs, walls in the player's colour
    z = at(-66)[1]
    bed(s, -84, -46, 15, z, 5, mats=("a3", "adeck2"), n=2, posts=False)
    bed(s, -80, -50, 13, z + 5, 11, mats=("team", "team"), n=2, posts=False)
    for x in (-80, -65, -50):
        for e in (1, -1):
            s.box(V(x, e * 13.4, z + 11), (1.6, 1.6, 13), "a3")
    roof(s, -80, -50, 14, z + 17, 10, ("straw", "straw2"), over=4)
    bed(s, -74, -58, 7, z + 23, 7, mats=("team", "team"), n=2, posts=False)
    roof(s, -74, -58, 8, z + 30, 7, ("straw", "straw2"), over=3)
    s.blob(V(-66, 0, z + 39.5), (1.7, 1.7, 1.9), "red", n=(8, 10))
    mast(s, -18, 11, 92, "a3", 2.0)
    fan_sail(s, -18, 26, 60, 32, "sail")
    mast(s, 26, 12, 66, "a3", 1.6)
    fan_sail(s, 26, 25, 40, 19, "sail")
    gear(s, at, (("b", -36, 11), ("b", -30, 13), ("c", 4, -10), ("s", 6, 11), ("s", 40, -10)))
    cannon(s, 56, at(56)[1], t)
    s.tube([V(-88, 0, 22), V(-93, 0, 10), V(-94, 0, -1)], [(1.4, 3.4), (1.3, 5.0), (1.1, 5.4)], "straw2", 8, 3, side=V(0, 1, 0))


def amazon(s, t):
    at = hull(s, -82, 82, 21, 11, (8, 9), ("m1", "m2"), ("mdeck", "mdeck2", "m1", "mdeck"), rail="m3", blunt=(3.0, 2.4), full=(.6, .7))
    for e in (1, -1):  # tusks along the bow, hides over the sides
        s.tube([V(70, e * 8, 18), V(81, e * 6, 22), V(88, e * 3.4, 29), V(89, e * 2.0, 38)], [3.2, 2.8, 2.0, .8], "m2", 10, 5)
        s.lathe(V(72, e * 9.2, 17.2), turn(e * 8, 84), [(3.0, -1.4), (3.4, -1.2), (3.4, 1.2), (3.0, 1.4)], "gold", 14)
    for i, x in enumerate(range(-58, 47, 21)):
        for e in (1, -1):
            xs = np.linspace(x - 8, x + 8, 9)
            q = [at(v) for v in xs]
            rows = np.array([[[v, e * (w - 1.8), z + 4.4] for v, (w, z) in zip(xs, q)], [[v, e * (w + 1.0), z + 4.8] for v, (w, z) in zip(xs, q)], [[v, e * (w + 1.4), z - 3.4 - (2.6 if k % 2 else 0)] for k, (v, (w, z)) in enumerate(zip(xs, q))]])
            mat = "team" if i % 2 == 0 else "hide"
            s.grid(rows[::e], mat, closed=False)
            s.grid(rows[::-e], mat, closed=False)
            if mat == "hide":
                rnd = np.random.RandomState(i)
                for _ in range(9):
                    v = rnd.uniform(x - 6.5, x + 6.5)
                    w, z = at(v)
                    s.blob(V(v, e * (w + 1.5), z + rnd.uniform(-3, 4)), (1.1, .3, .8), "spot", n=(5, 8))
    # a hut of poles under hides at the stern
    z = at(-56)[1]
    bed(s, -72, -42, 12, z, 6, mats=("m1", "m2"), n=2, posts=False)
    from cart import vault
    vault(s, -74, -40, 13, z + 6, 17, "hide", sag=1.0, rib="m3", power=2.0)
    vault(s, -64, -50, 13.5, z + 6, 17.6, "team", ((0, .1, "gold"), (.9, 1, "gold")), sag=0, power=2.0, both=False)
    rnd = np.random.RandomState(8)
    for i in range(60):
        x, a = rnd.uniform(-73, -41), rnd.uniform(.25, 2.9)
        if -65.5 < x < -48.5:
            continue
        p = V(x, math.cos(a) * 12.9, z + 6 + math.sin(a) * 16.9)
        n = unit(V(0, math.cos(a) / 13, math.sin(a) / 17))
        s.blob(p, (rnd.uniform(1.0, 1.7), rnd.uniform(.9, 1.4), .3), "spot", np.stack([V(1, 0, 0), np.cross(n, V(1, 0, 0)), n], 1), (5, 8))
    s.tube([V(-76, 0, 18), V(-89, 0, 28), V(-91, 0, 42), V(-83, 0, 50), V(-77, 0, 45)], [3.0, 2.6, 2.1, 1.5, .7], "m2", 10, 5)
    mast(s, -10, 11, 86, "wood3", 2.0, ((-56, 11, 32), (-56, -11, 32), (66, 0, 20)))
    square_sail(s, -10, 32, 76, 32, ("sail", "canvas", "sail"), belly=9, yard="wood3", stripes=6, slope=0)
    for i, m in enumerate(("team", "violet", "white", "team", "violet")):  # feathers on the mast
        a = math.radians(-60 + 30 * i)
        q = V(-10, 0, 85)
        s.tube([q, q + V(-2, math.sin(a) * 5, 5 + 1.5 * math.cos(a)), q + V(-5, math.sin(a) * 10, 9 * math.cos(a) + 3)], [(.6, .4), (1.7, .4), (.4, .3)], m, 8, 3, side=V(0, math.cos(a), -math.sin(a)))
    gear(s, at, (("b", -32, 10), ("s", -30, -10), ("c", 10, -11), ("s", 66, 3)))
    gong(s, 46, at(46)[1], t)


TRIBES = dict(roman=roman, egyptian=egyptian, asian=asian, amazon=amazon)
SHOTS = 6
BROAD = V(1.10, 1.45, 1.30)  # ships of III are broad and high


def shape(tribe, t=None):
    s = Shape()
    TRIBES[tribe](s, t)
    s.verts = [v * BROAD for v in s.verts]
    return s


if __name__ == "__main__":
    import time
    import paint
    a = sys.argv[sys.argv.index("--") + 1:]
    out, tribes, which, draft = a[0], a[1].split(","), a[2].split(","), a[-1] == "draft"
    more = dict(cell=(248, 200), point=(124, 130), key=1.32, sky=.16, sharp=.25, crease=.6, reach=6)
    for tribe in tribes:
        for act in which:
            t = time.time()
            head = paint.HEADINGS
            if act == "walk":
                shapes = [shape(tribe)]
            elif act == "fight":
                shapes = [shape(tribe, i / SHOTS) for i in ((0, 2) if draft else range(SHOTS))]
            elif act == "turn":
                shapes, head = [shape(tribe)], [i * 22.5 for i in range(16)]
            else:
                shapes, head = [shape(tribe)], [135]
            body, grey, fallen = paint.sheet(shapes, LOOKS, "s3", f"{out}/s3-{tribe}-warship-{act}", 2 if draft else 3, headings=head[:4] if draft else head, **more)
            np.savez_compressed(f"{out}/s3-{tribe}-warship-{act}{'-draft' if draft else ''}.npz", body=body, grey=grey, shadow=fallen, point=more["point"])
            print(f"{tribe} {act}: {time.time() - t:.1f} s", flush=True)
