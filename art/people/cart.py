# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Trade carts for the four tribes of The Settlers III, each with its donkey: loaded and empty, on the way and turning.
The origin lies on the ground between the axle and the donkey."""
import math
import os
import sys
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from figure import Shape, UP, V, bones, smooth, turn, unit

C = lambda *c, **k: dict(color=c, **k)
WOOD = dict(wood=C(236, 130, 34, vary=.38, grain=(.16, 1.1, 1.1), bump=.7, shine=.05), wood2=C(196, 96, 22, vary=.38, grain=(.16, 1.1, 1.1), bump=.7, shine=.05), wood3=C(124, 58, 18, vary=.3, shine=.05), iron=C(126, 128, 140, shine=.7, rough=.28, vary=.25), rim=C(176, 86, 26, vary=.3, shine=.12), dark=C(20, 14, 12, vary=0),
            coat=C(100, 92, 90, vary=.03), coat2=C(44, 38, 40), muzzle=C(232, 226, 220), hoof=C(24, 20, 22), eye=C(12, 10, 10, vary=0), leather=C(150, 78, 28), team=dict(color="team", vary=.2, grain=(.35, .35, .35), bump=.6, bright=.66), rope=C(226, 196, 130), nail=C(226, 226, 236, shine=.5, rough=.3), band=C(150, 152, 166, shine=.6, rough=.3, vary=.2),
            sack=C(212, 176, 112, vary=.14, bump=.3), jar=C(206, 98, 44), jar2=C(236, 170, 90), cream=C(196, 168, 116, vary=.25, grain=(.35, .35, .35), bump=.6), gold=C(240, 186, 44, shine=.5, rough=.3), blue=C(40, 58, 168), white=C(204, 182, 134, vary=.25, grain=(.4, .4, .4), bump=.6),
            mat=C(206, 148, 56, vary=.3, grain=(.2, 1.1, 1.1), bump=.7), mat2=C(170, 112, 30), hide=C(196, 116, 44, vary=.2, grain=(.4, .4, .4), bump=.5), spot=C(120, 62, 22), tusk=C(226, 226, 214, shine=.2, vary=.06), violet=C(104, 52, 132), red=C(164, 44, 30, vary=.2, shine=.1))

AXLE, HITCH = -14.0, 17.0
# phase, forward, height of a hoof, over one cycle
TROT = ((0, 1.0, .6), (.12, .8, 0), (.32, 0, 0), (.5, -.85, 0), (.62, -1.15, 2.4), (.76, -.25, 4.2), (.9, .85, 2.8))


DOWN = .9  # how far the body stands above that of a very small donkey


def donkey(s, t, at=HITCH, collar="leather"):
    """t: part of the cycle; None stands."""
    from moves import track
    bob = 0 if t is None else .5 * math.cos(4 * math.pi * t)
    o = V(at, 0, bob)
    p = lambda x, y, z: o + V(x * 1.06, y, z + DOWN)
    # trunk: rump, belly, chest
    s.tube([p(-9.8, 0, 16.0), p(-6.6, 0, 16.2), p(0, 0, 15.2), p(6, 0, 15.8), p(9.4, 0, 16.6)], [(4.6, 4.3), (6.3, 5.9), (5.7, 5.5), (6.0, 5.5), (4.6, 4.2)], "coat", 14, 4, side=V(0, 0, 1))
    nod = 0 if t is None else 1.0 * math.sin(4 * math.pi * t)
    s.tube([p(6.6, 0, 17.2), p(10.6, 0, 20.6), p(13.4, 0, 23.4 + nod * .5)], [(5.8, 4.2), (4.7, 3.4), (3.9, 2.9)], "coat", 12, 4, side=V(1, 0, .8))
    head = p(14.0, 0, 24.0 + nod)
    s.tube([head, head + V(3.6, 0, -2.8), head + V(6.2, 0, -5.4)], [(3.8, 3.2), (3.3, 2.8), (2.7, 2.4)], "coat", 12, 3, side=V(.5, 0, 1))
    s.blob(head + V(6.6, 0, -6.2), (2.7, 2.5, 2.3), "muzzle")
    for m in (1, -1):
        s.blob(head + V(2.6, m * 2.6, -.4), (.8, .6, .8), "eye", n=(6, 8))
        s.blob(head + V(8.6, m * 1.0, -5.8), (.5, .5, .5), "eye", n=(5, 6))
        s.tube([head + V(-.8, m * 1.6, 2.2), head + V(-1.8, m * 2.7, 5.4), head + V(-2.8, m * 3.1, 9.2)], [(1.3, .9), (1.8, 1.0), (.6, .5)], "coat", 8, 3)
    # mane and tail
    s.tube([head + V(-1.6, 0, 3.2), p(9.4, 0, 23.6), p(4.6, 0, 20.8)], [(1.3, .8), (1.7, .9), (.8, .7)], "coat2", 8, 4, side=V(-.7, 0, 1))
    w = 0 if t is None else 1.6 * math.sin(2 * math.pi * t)
    s.tube([p(-10.2, 0, 19.4), p(-13.4, w * .4, 17.0), p(-14.2, w, 10.6), p(-14.4, w * 1.3, 5.8)], [1.3, 1.5, 2.2, .7], "coat2", 8, 4)
    for x, m, ph in ((7.0, 1, 0), (7.0, -1, .5), (-7.0, 1, .5), (-7.0, -1, 0)):
        front = x > 0
        fx, fz = (m * .5 * (1 if front else -1), 0) if t is None else track(TROT, (t + ph) % 1)
        hoof = V(at + x + fx * 7.8 + (0 if front else -.8), m * 2.8, max(fz, 0) + 1.3)
        top = p(x / 1.06, m * 3.1, 14.4)
        knee, ank = bones(top, hoof + V(-.2, 0, 1.2), 7.4, 7.1, V(1, 0, .1) if front else V(-1, 0, .1))
        s.tube([top, top + (knee - top) * .5, knee], [(4.4, 3.1) if not front else (3.5, 2.7), (3.2, 2.8), 2.2], "coat", 10, 3)
        s.tube([knee, (knee + ank) / 2, ank], [2.2, 1.9, 1.9], "coat2", 9, 2)
        s.blob(ank + V(.4, 0, -1.0), (2.5, 2.1, 1.8), "hoof", n=(7, 9))
    # harness
    w = np.arange(20) * 2 * math.pi / 20
    for x, z, ry, rz, mat, q in ((7.6, 16.4, 5.6, 6.4, collar, 1.0), (-1.6, 15.4, 5.7, 6.1, collar, 3.0), (2.2, 15.4, 5.7, 6.1, "leather", .45)):
        s.grid(np.array([np.stack([np.full(20, x + d) + (.25 * np.sin(w) if q == 1 else 0), np.cos(w) * (ry + e), z + np.sin(w) * (rz + e)], 1) + o + (0, 0, DOWN) for d, e in ((-q, -.4), (-q, .35), (q, .35), (q, -.4))]), mat, soft=False)
    return o


def wheel(s, at, r, spokes, angle, width=3.0, thick=2.6, tyre="iron", mat="rim", spoke="wood", hub="wood2", solid=False, cap="iron"):
    R = np.stack([V(math.cos(angle), 0, -math.sin(angle)), V(math.sin(angle), 0, math.cos(angle)), V(0, -1, 0)], 1)
    h = width / 2
    s.lathe(at, R, [(r - .5, -h), (r, -h), (r, h), (r - .5, h)], tyre, 30, soft=False)
    s.lathe(at, R, [(r - .5, -h), (r - .5, h), (r - thick - .5, h * .9), (r - thick - .5, -h * .9), (r - .5, -h)], mat, 30, soft=False)
    if solid:
        s.lathe(at, R, [(r - thick, -h * .6), (.2, -h * .7)], spoke, 24, soft=False)
        s.lathe(at, R, [(.2, h * .7), (r - thick, h * .6)], spoke, 24, soft=False)
    for i in range(spokes):
        a = 2 * math.pi * i / spokes
        d = R @ V(math.cos(a), math.sin(a), 0)
        s.rod(at + d * 1.2, at + d * (r - thick * .8), 1.15 if not solid else .6, spoke if not solid else tyre, n=6)
    if solid:
        for i in range(8):  # nails of the tyre
            a = 2 * math.pi * (i + .5) / 8
            for e in (-1, 1):
                s.blob(at + R @ V(math.cos(a), math.sin(a), 0) * (r - thick * .75) + V(0, e * h, 0), (.75,) * 3, "nail", n=(5, 6))
    s.lathe(at, R, [(1.9, -h - .9), (2.6, -h * .5), (2.6, h * .5), (1.9, h + .9), (.1, h + 1.1)], hub, 12)
    s.lathe(at, R, [(.1, -h - 1.1), (1.9, -h - .9)], hub, 12)
    for e in (-1, 1):
        s.blob(at + V(0, -e * (h + 1.0), 0), (1.05, .7, 1.05), cap, n=(6, 8))


def bed(s, x0, x1, wide, z, high, mats=("wood", "wood2"), n=3, posts=True, slope=0.0, iron=True, front=True):
    """The box of a cart: floor, planked sides, posts."""
    L, m = x1 - x0, (x0 + x1) / 2
    for i in range(6):
        s.box(V(m, (i - 2.5) * wide / 3, z), (L, wide / 3 - .1, .9), mats[i % 2])
    for e in (1, -1):
        for i in range(n):
            h = high / n
            s.box(V(m, e * (wide + slope * (i + .5) / n), z + .6 + h * (i + .5)), (L, 1.0, h - .15), mats[(i + (e > 0)) % 2], turn(0, 0, -e * math.degrees(math.atan2(slope, high))))
        if posts:
            for x in (x0 + .8, m, x1 - .8):
                s.box(V(x, e * (wide + .7 + slope * .5), z + high / 2 + .2), (1.3, .8, high + 1.6), "wood3" if not iron else "wood2")
                if iron:
                    for q in (.25, .8):
                        s.blob(V(x, e * (wide + 1.3 + slope * q), z + high * q), (.42,) * 3, "iron", n=(5, 6))
    if iron:
        for x in (x0 + L * .27, x1 - L * .27):
            for e in (1, -1):
                s.box(V(x, e * (wide + .75 + slope * .5), z + high / 2 + .3), (1.5, .5, high + .6), "band")
                for q in (.12, .9):
                    s.blob(V(x, e * (wide + 1.2 + slope * q), z + high * q + .3), (.6,) * 3, "nail", n=(5, 6))
    for x in ((x0, x1) if front else (x0,)):
        for i in range(n):
            h = high / n
            s.box(V(x, 0, z + .6 + h * (i + .5)), (1.0, wide * 2, h - .15), mats[i % 2])


def shafts(s, z0, wide, z1=13.4, end=HITCH + 9.5, mat="wood", x0=-26.0, bob=0.0):
    for e in (1, -1):
        s.tube([V(x0, e * wide * .55, z0), V(AXLE + 14, e * wide * .6, z0), V(HITCH - 6, e * 5.6, z1 + bob - .5), V(end, e * 5.4, z1 + bob)], [.85, .9, .8, .65], mat, 8, 3)
    s.rod(V(HITCH - 10.5, -6, (z0 + z1) / 2), V(HITCH - 10.5, 6, (z0 + z1) / 2), .7, mat)


def axle(s, r, wide, spokes, angle, **more):
    s.rod(V(AXLE, -wide, r), V(AXLE, wide, r), .9, "wood3")
    for e in (1, -1):
        wheel(s, V(AXLE, e * wide, r), r, spokes, angle, **more)


def vault(s, x0, x1, wide, z, high, mat, stripes=(), sag=.4, n=22, rib=None, both=True, power=2.0):
    """A cloth or mat bent over hoops from x0 to x1. stripes = (from, to, material) along the length, 0..1."""
    m = 20
    a = np.linspace(0, math.pi, n)
    def arch(x, k, o=0.0):
        c, q = np.cos(a), np.sin(a)
        return np.stack([np.full(n, x), np.sign(c) * np.abs(c) ** (2 / power) * (wide + o) * k, z + q ** (2 / power) * (high + o) * k], 1)
    xs = np.linspace(x0, x1, m)
    rows = [arch(x, 1 - sag * .13 * abs(math.sin(2.5 * math.pi * i / (m - 1)))) for i, x in enumerate(xs)]
    if sag:
        rows = [r + np.stack([0 * a, np.cos(a), np.sin(a)], 1) * (.35 * sag * np.sin(7 * a + 1.3 * i + .8 * math.sin(i)))[:, None] for i, r in enumerate(rows)]
    p = np.array(rows)
    of = lambda i: next((q[2] for q in stripes if q[0] <= (i + .5) / (m - 1) <= q[1]), mat)
    for k in {of(i) for i in range(m - 1)}:
        s.grid(p, k, closed=False, keep=lambda i, j: of(i) == k)
    c = V(0, 0, z)
    inner = (p - c) * (1, .95, .95) + c
    s.grid(inner[::-1], "inside" if both else mat, closed=False)
    if rib:
        for x in (x0, x1):
            s.tube(arch(x, 1.0, .15), [.6] * n, rib, 6, 1, straight=True)


def hoops(s, xs, wide, z, high, mat="wood2", power=2.0):
    a = np.linspace(0, math.pi, 15)
    for x in xs:
        s.tube([V(x, math.copysign(abs(math.cos(t)) ** (2 / power), math.cos(t)) * wide, z + math.sin(t) ** (2 / power) * high) for t in a], [.55] * 15, mat, 6, 1, straight=True)


def sacks(s, places, mat="sack", size=1.0):
    for i, (x, y, z) in enumerate(places):
        s.blob(V(x, y, z), (3.6 * size, 3.0 * size, 2.9 * size), mat, turn(37 * i), rough=.12, seed=i)
        s.blob(V(x, y, z + 2.9 * size), (.9, .9, .9), mat)
        s.lathe(V(x, y, z + 2.4 * size), np.eye(3), [(.6, 0), (1.05, .1), (1.05, .5), (.6, .6)], "rope", 8)


def amphora(s, at, size=1.0, mat="jar", band="jar2", lean=(0, 0)):
    R = turn(lean[0], lean[1])
    k = size
    s.lathe(at, R, [(.2, 0), (1.2 * k, .8 * k), (2.5 * k, 3.6 * k), (2.9 * k, 6.0 * k), (2.2 * k, 7.8 * k), (1.0 * k, 9.0 * k), (.95 * k, 10.4 * k), (1.5 * k, 10.9 * k), (1.2 * k, 11.2 * k), (.6 * k, 10.6 * k)], mat, 14)
    s.lathe(at, R, [(2.7 * k, 5.0 * k), (3.02 * k, 5.2 * k), (3.05 * k, 6.2 * k), (2.7 * k, 6.5 * k)], band, 14)
    for e in (1, -1):
        s.tube([at + R @ V(0, e * 1.0 * k, 10.0 * k), at + R @ V(0, e * 2.6 * k, 9.6 * k), at + R @ V(0, e * 2.2 * k, 7.8 * k)], [.42 * k] * 3, mat, 6, 3)


def crate(s, at, size, turned=0.0, mats=("wood", "wood2")):
    R = turn(turned)
    s.box(np.asarray(at, float), size, mats[0], R)
    x, y, z = size
    for e in (1, -1):
        for h in (-1, 1):
            s.box(np.asarray(at, float) + R @ V(0, e * y / 2, h * (z / 2 - .5)), (x + .3, .5, .9), mats[1], R)
            s.box(np.asarray(at, float) + R @ V(e * x / 2, 0, h * (z / 2 - .5)), (.5, y + .3, .9), mats[1], R)


def roman(s, t, full, angle):
    """Planked box on spoked wheels under a vault of canvas in the player's colour."""
    r = 11.0
    axle(s, r, 11.4, 6, angle, solid=True, spoke="wood", mat="wood2", tyre="iron", hub="iron", width=3.2)
    shafts(s, 14.0, 9, bob=0)
    bed(s, -30, 1, 8.8, 14.2, 11.0, n=3)
    if full:
        vault(s, -29.5, .5, 9.1, 24.6, 11.2, "team", ((0, .12, "cream"), (.88, 1, "cream")), rib="wood", power=2.3, sag=1.0)
        amphora(s, V(-32.6, -4.6, 15.2), .95, lean=(0, -8))
        amphora(s, V(-32.8, 1.6, 15.2), .95, lean=(0, -8))
        sacks(s, [(-1.2, -3.8, 19), (-1.6, 3.4, 19.4)], size=.9)
        s.box(V(-32.5, 0, 14.6), (7, 15, 1.0), "wood2")
    else:
        hoops(s, (-14.5, .5), 8.9, 24.6, 10.8, "wood", power=2.3)
        vault(s, -29.5, -23.5, 9.0, 24.6, 11.0, "team", ((0, .3, "cream"),), sag=2, rib="wood", power=2.3)
        s.rod(V(-29, 0, 35.5), V(.5, 0, 35.5), .5, "wood")


def egyptian(s, t, full, angle):
    """A light cart with a linen canopy on four papyrus columns; jars, cloth and chests below."""
    r = 11.0
    axle(s, r, 11.0, 6, angle, mat="wood", tyre="iron", spoke="wood2", hub="gold", cap="blue")
    shafts(s, 13.4, 8.4, mat="wood")
    bed(s, -28, 0, 8.4, 14.0, 6.6, n=2)
    for e in (1, -1):  # painted sides, hung with the player's cloth
        s.box(V(-14, e * 9.5, 21.2), (29, .9, 1.0), "gold")
    z1 = 34.0
    if not full:
        z1 = 34.0
    for x in (-26.6, -1.4):
        for e in (1, -1):
            q = V(x, e * 7.6, 15)
            s.lathe(q, np.eye(3), [(1.1, 0), (1.0, 13), (1.2, 13.6), (2.1, 16.4), (2.3, 17.6), (.4, 17.8)], "white", 10)
            s.lathe(q, np.eye(3), [(1.15, 12.2), (1.35, 12.3), (1.35, 13.4), (1.15, 13.5)], "blue", 10)
            s.lathe(q, np.eye(3), [(1.05, 1.0), (1.3, 1.1), (1.3, 2.2), (1.05, 2.3)], "red", 10)
    if full:
        vault(s, -30, 2, 10.2, z1 - 5.0, 9.6, "team", ((0, .11, "white"), (.11, .17, "blue"), (.83, .89, "blue"), (.89, 1, "white")), sag=1.1, power=2.5)
        for e in (1, -1):
            s.rod(V(-30, e * 9.4, z1 - 3.4), V(2, e * 9.4, z1 - 3.4), .8, "wood")
        amphora(s, V(-24, -4, 15), 1.15, "jar", "blue")
        amphora(s, V(-23.4, 3.2, 15), 1.15, "jar", "blue")
        crate(s, V(-14, -2.4, 18.6), (8, 7, 7), 8, ("wood", "gold"))
        amphora(s, V(-16, 5, 15), 1.0, "white", "blue")
        sacks(s, [(-5, -4, 18), (-5.6, 3.4, 18.2), (-5, -.4, 21.6)], "cream", 1.0)
    else:  # the canopy is rolled up at the back
        s.tube([V(-26.6, -9.6, z1 - .6), V(-26.6, 0, z1 - 1.0), V(-26.6, 9.6, z1 - .6)], [1.9, 2.1, 1.9], "white", 12, 3)
        for y in (-6, -2, 2, 6):
            s.rod(V(-26.6, y - .6, z1 - .9), V(-26.6, y + .6, z1 - .9), 2.35, "team", n=12)
        for e in (1, -1):
            s.rod(V(-27, e * 7.6, z1 - 1.0), V(-1, e * 7.6, z1 - 1.0), .55, "wood")


def asian(s, t, full, angle):
    """High wheels with many spokes, a tunnel of bamboo mats with curved eaves, a pennant."""
    r = 14.0
    axle(s, r, 11.2, 8, angle, thick=2.2, mat="wood2", spoke="wood", tyre="iron", hub="wood2", cap="nail")
    shafts(s, 15.6, 8.4, mat="wood")
    bed(s, -29, 0, 8.2, 16.4, 4.6, n=2, mats=("wood", "wood2"), posts=False)
    for e in (1, -1):
        for i in range(8):
            s.rod(V(-28 + i * 3.8, e * 8.9, 16), V(-28 + i * 3.8, e * 8.9, 22.4), .5, "wood", n=6)
        s.rod(V(-30, e * 9.0, 22.4), V(1.5, e * 9.0, 22.4), .75, "wood", n=6)
    if full:
        vault(s, -29, 0, 8.6, 22.4, 12.6, "mat", ((.0, .06, "mat2"), (.32, .68, "team"), (.94, 1, "mat2")), sag=0, rib="wood2", power=2.1)
        # curved ends of the roof and the ridge
        for x, d in ((-29, -1), (0, 1)):
            s.tube([V(x - d * 6, 0, 35.2), V(x, 0, 35.8), V(x + d * 3.5, 0, 38.8)], [.9, 1.1, .5], "red", 8, 4)
        n = 12
        for e in (1, -1):  # valance in the player's colour
            y = np.linspace(-29, 0, n)
            s.grid(np.array([np.stack([y, np.full(n, e * 9.0), np.full(n, 28.0)], 1), np.stack([y, np.full(n, e * 9.9), 22.9 - .9 * np.cos(np.arange(n) * math.pi)], 1)])[::e], "team", closed=False)
            s.grid(np.array([np.stack([y, np.full(n, e * 9.0), np.full(n, 28.0)], 1), np.stack([y, np.full(n, e * 9.9), 22.9 - .9 * np.cos(np.arange(n) * math.pi)], 1)])[::-e], "team", closed=False)
            s.rod(V(-29.4, e * 9.1, 28.2), V(.4, e * 9.1, 28.2), .55, "wood", n=6)
        s.lathe(V(-31.5, 0, 20.4), turn(0, 90), [(2.6, -2.6), (3.2, -1.6), (3.4, 0), (3.2, 1.6), (2.6, 2.6), (.1, 2.6)], "wood", 14)
        sacks(s, [(-.6, -3.4, 20.6), (-1.0, 3.2, 20.8)], size=.95)
    else:
        hoops(s, (-29, -19.5, -9.8, 0), 8.6, 22.4, 12.6, "mat2", power=2.1)
        s.rod(V(-29, 0, 35), V(0, 0, 35), .5, "mat2")
        s.lathe(V(-15, 0, 19.6), turn(0, 90), [(.1, -10), (2.2, -10), (2.3, 10), (.1, 10)], "mat", 12)  # the rolled mat
        for x in (-22, -8):
            s.lathe(V(x, 0, 19.6), turn(0, 90), [(2.2, -.6), (2.6, -.5), (2.6, .5), (2.2, .6)], "team", 12)


def amazon(s, t, full, angle):
    """Solid wheels, dark timber, spotted hides over bent branches, two tusks in front."""
    r = 11.0
    axle(s, r, 11.4, 4, angle, solid=True, spoke="wood", mat="wood2", tyre="iron", width=3.0, cap="nail", hub="wood3")
    shafts(s, 13.4, 8.6, mat="wood2")
    bed(s, -29, 0, 8.4, 14.0, 8.4, n=2)
    for e in (1, -1):
        s.tube([V(-1, e * 8.2, 19), V(4.6, e * 10.4, 22.5), V(7.4, e * 10.8, 29), V(5.6, e * 9.4, 35.5)], [1.9, 1.7, 1.2, .35], "wood", 10, 4)
        s.lathe(V(.4, e * 8.7, 19.8), turn(e * 20, 60), [(1.9, -.8), (2.3, -.7), (2.3, .7), (1.9, .8)], "gold", 12)
        # the player's blanket over the side
        x = np.linspace(-23, -7, 9)
        rows = np.array([np.stack([x, np.full(9, e * 8.4), np.full(9, 21.6)], 1), np.stack([x, np.full(9, e * 10.0), np.full(9, 20.8)], 1), np.stack([x, np.full(9, e * 10.3), 14.8 + .5 * np.cos(x * 1.6)], 1)])
        s.grid(rows[::e], "team", closed=False)
        s.grid(rows[::-e], "team", closed=False)
        rows = rows[2:] + np.array([[[0, .1 * e, 0]], [[0, .1 * e, -1.3]]])
        s.grid(rows[::e], "gold", closed=False)
        s.grid(rows[::-e], "gold", closed=False)
    if full:
        vault(s, -29, -.5, 8.8, 20.4, 13.4, "hide", sag=1.0, rib="wood2", power=1.9)
        vault(s, -20.2, -10.4, 9.2, 20.4, 13.9, "team", ((0, .1, "gold"), (.9, 1, "gold")), sag=0, power=1.9, both=False)
        rnd = np.random.RandomState(4)
        for i in range(80):  # spots
            x, a = rnd.uniform(-28, -2), rnd.uniform(.22, 2.92)
            if -21.5 < x < -9.1:
                continue
            c, q = math.cos(a), math.sin(a)
            k = 1 - .13 * abs(math.sin(2.5 * math.pi * (x + 29) / 28.5))
            p = V(x, math.copysign(abs(c) ** (2 / 1.9), c) * 8.8 * k, 20.4 + q ** (2 / 1.9) * 13.4 * k)
            z = unit(V(0, c / 8.8, q / 13.4))
            X = V(1, 0, 0)
            s.blob(p, (rnd.uniform(.9, 1.5), rnd.uniform(.8, 1.3), .3), "spot", np.stack([X, np.cross(z, X), z], 1), (5, 8))
        sacks(s, [(-.4, -3.6, 19.4), (-1.0, 3.4, 19.6)], size=.95)
        amphora(s, V(-32, -3.8, 14.8), .85, "violet", "gold", (0, -10))
        s.blob(V(-32, 3.4, 17.6), (2.9, 2.9, 2.7), "jar")
        s.box(V(-32, 0, 14.2), (6.4, 14, 1.0), "wood3")
    else:
        hoops(s, (-29, -14.8, -.5), 8.8, 20.4, 13.4, "wood2", power=1.9)
        vault(s, -29, -21.5, 9.0, 20.4, 13.6, "hide", ((.35, .68, "team"),), sag=2, rib="wood2", power=1.9)
    for e in (1, -1):  # feathers on the front hoop
        for i in range(3):
            q = V(-.5, e * 1.0 * i, 33.6 - .3 * i)
            s.tube([q, q + V(-1.2, e * (i * .9 + .3), 3.0), q + V(-2.4, e * (i * 1.6 + .5), 5.4)], [(.4, .3), (1.0, .3), (.3, .2)], ("team", "white", "violet")[i], 7, 3)


TRIBES = dict(roman=(roman, 6, 2), egyptian=(egyptian, 6, 2), asian=(asian, 8, 3), amazon=(amazon, 4, 1))
LOOKS = {**WOOD, "inside": C(74, 58, 48)}


def shape(tribe, t, full, beast=True):
    s = Shape()
    f, spokes, steps = TRIBES[tribe]
    f(s, t, full, 0 if t is None else 2 * math.pi / spokes * steps * t)
    if beast:
        donkey(s, t, collar="team")
    return s


def moves(tribe):
    n = 12
    return dict(full=[shape(tribe, i / n, True) for i in range(n)], empty=[shape(tribe, i / n, False) for i in range(n)])


if __name__ == "__main__":
    import time
    import paint
    a = sys.argv[sys.argv.index("--") + 1:]
    out, tribes, which, draft = a[0], a[1].split(","), a[2].split(","), a[-1] == "draft"
    more = dict(cell=(120, 104), point=(56, 66), key=1.13, sky=.14, sharp=.5, crease=.5, reach=5)
    for tribe in tribes:
        for act in which:
            t = time.time()
            head = paint.HEADINGS
            if act in ("full", "empty"):
                shapes = [shape(tribe, i / 12, act == "full") for i in ((0, 4) if draft else range(12))]
            elif act == "turn":  # all sixteen sides: frame 0 empty, frame 1 loaded
                shapes, head = [shape(tribe, 0, False), shape(tribe, 0, True)], [i * 22.5 for i in range(16)]
            else:  # as it stands in the workshop
                shapes, head = [shape(tribe, None, False, False)], [135]
            body, grey, fallen = paint.sheet(shapes, LOOKS, "s3", f"{out}/s3-{tribe}-cart-{act}", 3, headings=head, **more)
            np.savez_compressed(f"{out}/s3-{tribe}-cart-{act}{'-draft' if draft else ''}.npz", body=body, grey=grey, shadow=fallen, point=more["point"])
            print(f"{tribe} {act}: {time.time() - t:.1f} s", flush=True)
