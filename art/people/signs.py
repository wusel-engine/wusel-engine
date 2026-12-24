# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Pictures for the buttons of miracles and spells that no tribe of the other game has.

    blender -b --python signs.py -- OUT [SIGN[,SIGN]] [TIMES]

A sign is built flat before the eye: x to the right, z up, y away from us, the middle of the picture at 0; one unit is one
pixel of the middle size, 48 x 32."""
import json
import math
import os
import sys
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from dress import *
from figure import MAN, MAN4, Body, Shape, V, turn, unit
from goods import arrow, axes, bow, ham
from moves import stand
from outfits import F
import fighters
import wares

C = wares.C
LOOKS = {**wares.LOOKS, **dict(
    soil=C(104, 62, 28, vary=.3), bog=C(70, 92, 40, vary=.35), sand=C(246, 204, 104, vary=.1), dune=C(206, 146, 54, vary=.12), ice=C(136, 176, 222, vary=.1, shine=.4),
    meat=C(196, 52, 34, vary=.2, shine=.25), meatcut=C(240, 128, 108), bone=C(246, 240, 224),
    team=C(200, 34, 26, vary=.05),
    hand=C(250, 176, 62, shine=.35, glow=.14, vary=0), hand2=C(186, 100, 12, vary=0), star=C(150, 236, 255, glow=.85, vary=0), red2=C(255, 66, 84, glow=.8, vary=0), lilac=C(196, 128, 255, glow=.75, vary=0), sun=C(255, 176, 30, glow=.62, vary=0), green2=C(150, 255, 120, glow=.7, vary=0),
    steel=C(150, 164, 178, shine=.7, rough=.3), edge=C(214, 226, 236, shine=.7, rough=.25), dark2=C(58, 66, 78, shine=.4), wood2=C(186, 104, 40, vary=.25, grain=(1.6, .5, .3), bump=.4), wood3=C(120, 62, 22, vary=.2), bone2=C(236, 226, 200, vary=.05), bone3=C(176, 158, 128), pit=C(24, 14, 22, vary=0),
    blood=C(210, 14, 20, shine=.5, vary=0), bolt=C(34, 116, 236, glow=.62, vary=0), bolt2=C(206, 240, 255, glow=.85, vary=0), gold2=C(240, 140, 16, glow=.35, vary=0), core=C(255, 246, 170, glow=.85, vary=0), ghost=C(168, 206, 240, glow=.34, vary=.04), cloud=C(170, 184, 204, vary=.08), cloud2=C(112, 126, 152, vary=.08), rock=C(140, 134, 130, vary=.25, grain=(.4, .4, .4), bump=.6), rock2=C(96, 92, 92, vary=.25, grain=(.4, .4, .4), bump=.6),
    grass=C(74, 150, 46, vary=.25), snow=C(244, 250, 255, vary=.03), ore=C(255, 200, 44, shine=.6, rough=.25, glow=.2, vary=0), dove=C(248, 248, 252, vary=.03), dove2=C(196, 204, 222), beak=C(255, 160, 40), twig=C(96, 200, 60), leaf=C(66, 160, 40, vary=.3), leaf2=C(34, 104, 30, vary=.3), leaf3=C(120, 196, 60, vary=.3), trunk2=C(140, 78, 32, vary=.2),
    loaf=C(240, 158, 60, vary=.15), loaf2=C(255, 214, 130), fish=C(150, 190, 224, shine=.6), glass2=C(130, 190, 255, glow=.35, vary=0), horn=C(238, 206, 150, vary=.08), ban=C(236, 26, 16, vary=0, glow=.15), hammer=C(130, 146, 164, shine=.7, rough=.3), grip2=C(150, 84, 34))}
# the eye looks down on the land by 42 degrees; a sign stands square to it
e = math.radians(42)
A = np.stack([V(1, 0, 0), V(0, math.cos(e), -math.sin(e)), V(0, math.sin(e), math.cos(e))], 1)
Z = np.eye(3)


def put(s, q, R=Z, k=1.0, at=(0, 0, 0), only=None):
    """Another shape, turned, scaled and moved; `only`: all of one material."""
    n = s.count
    for v in q.verts:
        s.verts.append(v * k @ np.asarray(R).T + V(*at))
    for m in q.names:
        m = only or m
        if m not in s.names:
            s.names.append(m)
    s.faces += [tuple(i + n for i in f) for f in q.faces]
    s.mats += [s.names.index(only or q.names[m]) for m in q.mats]
    s.soft += q.soft
    s.count += q.count


def spot(s, what, *more):
    """Sparks and arrows are too small for a rendering: `pack_small.py` sets them pixel by pixel."""
    s.spots = getattr(s, "spots", []) + [(what, *more)]


def stars(s, places, mat="star"):
    for x, z, r in places:
        spot(s, mat, x, z, r)


def to(s, x, z, k=1.0):
    """The golden hand of a guide post: what becomes what."""
    spot(s, "arrow", x, z, 4.6 * k)


def person(name, move, i, heading=62, k=.72, at=(0, 0, 0), only=None):
    """One of our own figures as he stands on the land."""
    def add(s):
        f = F[name]
        pose, extra = f["moves"][move](f["build"])[i]
        q, b = Shape(), Body(f["build"], pose)
        extra["plank"] = False
        f["dress"](q, b, extra)
        # upright before the eye: its lines seen from the height of the land
        put(s, q, A.T @ turn(-heading), k, at, only)
        return f["looks"]
    return add


def bolt(s, pts, w, mat="bolt", y=-6, core="bolt2"):
    """A flash: a bent band that grows thin."""
    p = np.array(pts, float)
    for m, f, d in ((mat, 1.0, 0), (core, .42, -1.2)):
        left, right = [], []
        for i, q in enumerate(p):
            t = p[min(i + 1, len(p) - 1)] - p[max(i - 1, 0)]
            n = V(-t[1], t[0]) / max(np.hypot(*t), .1)
            r = w * f * (1 - i / (len(p) - 1)) ** .6 + .12
            left.append(tuple(q + n * r))
            right.insert(0, tuple(q - n * r))
        s.plate(left + right, .6, m, V(0, y + d, 0))


def sword(s, at, R, k=1.0):
    p = lambda *v: V(*at) + R @ (V(*v) * k)
    s.plate([(-1.7 * k, 0), (-1.7 * k, 13 * k), (0, 17 * k), (1.7 * k, 13 * k), (1.7 * k, 0)], 1.2 * k, "edge", V(*at), R)
    s.plate([(-.5 * k, .5 * k), (-.5 * k, 12.5 * k), (.5 * k, 12.5 * k), (.5 * k, .5 * k)], 1.6 * k, "steel", V(*at), R)
    s.rod(p(-4.6, 0, 0), p(4.6, 0, 0), 1.2 * k, "ore", n=8)
    s.rod(p(0, 0, 0), p(0, 0, -5.4), 1.0 * k, "grip2", n=8)
    s.blob(p(0, 0, -6.2), (1.6 * k,) * 3, "ore", n=(7, 9))


def axe(s, at, R, k=1.0, blood=False):
    """A bearded axe of the north, upright."""
    p = lambda *v: V(*at) + R @ (V(*v) * k)
    s.rod(p(0, 0, -13), p(0, 0, 11), 1.15 * k, "wood2", n=8)
    o = [(.6, 9.6), (4.0, 10.2), (8.2, 12.2), (9.6, 7.4), (9.2, 2.4), (6.8, -1.8), (4.8, 2.6), (.6, 5.0)]
    s.plate([(a * k, b * k) for a, b in o], 1.6 * k, "steel", V(*at), R)
    o = [(8.2, 12.2), (9.6, 7.4), (9.2, 2.4), (6.8, -1.8), (6.6, 1.6), (7.4, 4.0), (7.6, 7.4), (6.8, 11.5)]
    s.plate([(a * k, b * k) for a, b in o], 2.0 * k, "blood" if blood else "edge", V(*at), R)
    s.rod(p(-1.6, 0, 7.3), p(1.8, 0, 7.3), 2.6 * k, "dark2", n=8)


def drop(s, x, z, r, mat="blood", y=-8):
    s.lathe(V(x, y, z), Z, [(.05, -r), (r * .8, -r * .55), (r, 0), (r * .55, r * .9), (.05, r * 2.1)], mat, 10)


def cloud(s, x, z, k=1.0, y=0):
    for i, (a, b, r) in enumerate(((-9, 0, 4.6), (-4, 2.6, 5.6), (2.4, 3.4, 6.2), (8.2, 1.0, 5.0), (3.4, -1.2, 4.6), (-3.8, -1.0, 4.6))):
        s.blob(V(x + a * k, y + i % 2, z + b * k), (r * k, r * k * .8, r * k * .82), "cloud" if i < 4 else "cloud2", n=(9, 13), rough=.06, seed=i)


def skull(s, at, k=1.0):
    p = lambda *v: V(*at) + V(*v) * k
    s.blob(p(0, 0, 2.0), (7.0 * k, 6.4 * k, 6.6 * k), "bone2", n=(13, 18), rough=.03)
    s.blob(p(0, -1.4, -4.4), (4.4 * k, 4.4 * k, 3.6 * k), "bone2", n=(9, 13))
    for m in (1, -1):
        s.blob(p(m * 2.9, -5.4, .6), (2.1 * k, 1.6 * k, 2.3 * k), "pit", turn(0, m * 12), (8, 11))
        s.blob(p(m * 2.9, -7.0, .5), (.75 * k,) * 3, "lilac", n=(6, 8))
        s.blob(p(m * 5.0, -2.4, -2.2), (1.9 * k, 2.4 * k, 1.3 * k), "bone3", n=(7, 9))
    s.plate([(-1.0 * k, -2.6 * k), (0, -.4 * k), (1.0 * k, -2.6 * k)], 1.0, "pit", p(0, -6.4, 0))
    # it cries out
    s.blob(p(0, -5.6, -5.6), (2.3 * k, 1.2 * k, 1.9 * k), "pit", n=(8, 11))
    for i in range(4):
        s.box(p(-1.6 + 1.05 * i, -6.4, -3.9), (.8 * k, .7 * k, 1.3 * k), "bone2")


def tree(s, x, z, k=1.0, burns=0.0, y=0, seed=0):
    r = np.random.RandomState(seed)
    p = lambda *v: V(x, y, z) + V(*v) * k
    s.tube([p(0, 0, 0), p(.4, 0, 4), p(-.2, 0, 8)], (1.7 * k, 1.25 * k, 1.1 * k), "trunk2", 9, 3)
    for m in (1, -1):
        s.tube([p(.2, 0, 4.4), p(m * 2.4, 0, 7.6)], (.9 * k, .5 * k), "trunk2", 7, 1, straight=True)
        s.tube([p(0, -.4, .6), p(m * 2.2, -.8, -.5)], (1.0 * k, .4 * k), "trunk2", 7, 1, straight=True)
    for i, (a, b, q) in enumerate(((-4.4, 9.4, 3.9), (4.2, 9.2, 3.9), (0, 8.6, 4.2), (-2.6, 13.4, 4.0), (2.8, 13.2, 4.0), (0, 16.2, 3.5))):
        hot = burns and a > -3
        mat = ("fire3", "fire2")[i % 2] if hot and i % 3 else ("leaf", "leaf2", "leaf3")[(i + seed) % 3]
        s.blob(p(a, (-1.6 if i == 2 else 0), b), (q * k, q * k * .9, q * k * .86), mat, n=(9, 12), rough=.22, seed=i + seed)
        for j in range(5):  # single leaves catch the light
            w = r.rand() * 6.28
            s.blob(p(a + math.cos(w) * q * .62, -q * .72, b + math.sin(w) * q * .56), (1.1 * k, .8 * k, .9 * k), "fire" if hot else ("leaf3", "leaf")[j % 2], n=(5, 7))


def flame(s, x, z, k=1.0, lean=0.0, y=-5):
    for m, f, d in (("fire3", 1.0, 0), ("fire2", .72, -1.4), ("fire", .42, -2.8)):
        o = [(0, 0), (-2.6, 1.6), (-2.9, 4.4), (-1.4, 6.6), (-1.0 + lean, 10.6), (.7 + lean * .4, 7.4), (1.6 + lean * .8, 8.6), (2.8, 5.2), (2.5, 1.6)]
        s.plate([(x + a * k * f, z + b * k * f) for a, b in o], 1.0, m, V(0, y + d, 0))


# --- the signs: miracles of the tribes of IV for the panels of III

def bloodlust(s):
    """An axe that drips."""
    axe(s, (-3.4, 0, -.6), turn(0, 40), 1.16, True)
    for x, z, k in ((9.0, -5.8, 2.0), (13.2, -10.4, 1.5), (4.0, -9.8, 1.4)):
        drop(s, x, z, k)
    stars(s, ((-13.6, 7.4, 3.0), (17.4, 7.6, 3.2), (-16.4, -3.0, 2.4), (18.6, -4.0, 2.4)), "red2")


def fear(s):
    skull(s, (0, 0, 1.6), 1.28)
    for m in (1, -1):  # lines of its cry
        for i, a in enumerate((-24, 4, 32)):
            q = math.radians(a)
            s.rod(V(m * 11.4 * math.cos(q), -2, 1 + 11.4 * math.sin(q)), V(m * (16.4 - i % 2) * math.cos(q), -2, 1 + 16.4 * math.sin(q)), .95, "lilac", .3, n=6)


def wrath(s):
    """The hammer in a flash."""
    bolt(s, ((-15, 12), (-8.4, 5.4), (-11.4, 3.0), (-3.2, -3.6), (-7.2, -6.2), (1.0, -13.0)), 1.9, y=3, core="bolt2")
    bolt(s, ((16.6, 11.6), (12.2, 5.4), (15.2, 3.4), (10.4, -4.2)), 1.5, y=3)
    R = turn(0, 28)
    p = lambda *v: V(1.0, -2, .4) + R @ V(*v)
    s.box(p(0, 0, 4.6), (17.4, 7.6, 8.4), "hammer", R, edge=.2)
    for m in (1, -1):
        s.box(p(m * 7.4, 0, 4.6), (2.2, 8.6, 9.6), "dark2", R, edge=.2)
    s.box(p(0, -3.6, 4.6), (6.4, 1.2, 4.0), "ore", R, edge=.2)
    s.rod(p(0, 0, 0), p(0, 0, -10.4), 1.55, "grip2", n=9)
    for z in (-3, -6):
        s.rod(p(0, 0, z - .5), p(0, 0, z + .5), 1.9, "ore", n=9)
    s.lathe(p(0, 0, -11.6), R @ turn(0, 0, 90), [(1.2, -.5), (2.2, -.5), (2.2, .5), (1.2, .5), (1.2, -.5)], "ore", 12)


def part(q, keep):
    """The faces of a shape whose middle `keep` wants."""
    o, v, new = Shape(), np.concatenate(q.verts), {}
    o.names = list(q.names)
    for f, m, w in zip(q.faces, q.mats, q.soft):
        if keep(v[list(f)].mean(0)):
            o.faces.append(tuple(new.setdefault(i, len(new)) for i in f))
            o.mats.append(m)
            o.soft.append(w)
    o.verts, o.count = [v[list(new)]], len(new)
    return o


def punish(s):
    """A bow struck in two by a flash."""
    q = Shape()
    bow(q, V(0, 0, 0), V(0, 0, 1), V(-1, 0, 0), 14.0, 0, "wood2", "bone2", 2.1)
    for m, a, at in ((1, 38, (.4, 0, 2.0)), (-1, 66, (-3.4, 0, -2.4))):
        put(s, part(q, lambda c: c[2] * m > .1), turn(0, a), 1.0, at)
        R = turn(0, a)
        for i in range(3):  # splinters
            s.rod(V(*at) + R @ V(-3.2 + 1.1 * i, -.8, m * .4), V(*at) + R @ V(-3.8 + 1.5 * i, -1.2, -m * (2.2 + .9 * (i % 2))), .5, "loaf2", .1, n=5)
    bolt(s, ((-10.6, 14.0), (-4.2, 6.4), (-7.6, 4.4), (.8, -2.6), (-2.6, -4.6), (4.6, -13.6)), 2.2, "bolt", -9, "bolt2")
    stars(s, ((9.8, -8.4, 3.0), (-14.6, 3.6, 2.6), (3.4, 12.6, 2.4)), "red2")


def ranks(s):
    """Out of one star three, over a sword."""
    sword(s, (-14.4, 0, -4.8), turn(0, 0), .82)
    star5(s, -14.4, -11.2, 3.0)
    to(s, -3.2, 0, 1.0)
    sword(s, (12.2, 2, -4.4), turn(0, 0), 1.02)
    for x, z in ((4.6, -8.8), (12.2, -11.0), (19.8, -8.8)):
        star5(s, x, z, 3.9)
    stars(s, ((5.6, 9.6, 2.4), (19.4, 7.4, 2.8)))


def star5(s, x, z, r, mat="ore", y=-7):
    o = [(math.sin(i * math.pi / 5) * (r if i % 2 == 0 else r * .45), math.cos(i * math.pi / 5) * (r if i % 2 == 0 else r * .45)) for i in range(10)]
    s.plate([(x + a + .55, z + b - .75) for a, b in o], 1.2, "gold2", V(0, y + 1.4, 0))
    s.plate([(x + a, z + b) for a, b in o], 1.2, mat, V(0, y, 0))


def rockface(s, x, z, k=1.0, ore=False):
    """A hill of stone."""
    for i, (a, b, u, w, m) in enumerate(((0, 0, 9.0, 8.4, "rock"), (-6.8, -3.4, 6.0, 5.4, "rock2"), (6.6, -3.0, 6.2, 5.8, "rock"), (1.4, 5.4, 5.2, 5.0, "rock"))):
        s.blob(V(x + a * k, 2 + i % 2, z + b * k), (u * k, 5 * k, w * k), m, turn(0, 20 * i), (8, 9), rough=.24, seed=i + 2)


def mines(s):
    """Bread and fish on their way into a mine."""
    rockface(s, 11.0, 0, 1.12)
    s.plate([(5.4, -9.6), (5.4, -1.6), (7.6, 1.8), (13.0, 1.8), (15.2, -1.6), (15.2, -9.6)], 1.0, "pit", V(0, -7.6, 0))
    for x in (4.9, 15.7):
        s.rod(V(x, -8.4, -10.2), V(x, -8.4, 1.4), 1.35, "wood2", n=8)
    s.rod(V(3.2, -9.0, 2.2), V(17.4, -9.0, 2.2), 1.5, "wood2", n=8)
    s.blob(V(-14.6, 0, 6.0), (6.2, 3.4, 3.4), "loaf", turn(0, -16), (11, 15), rough=.03)
    for i in range(3):
        s.rod(V(-17.6 + 2.9 * i, -3.2, 7.6 - .9 * i + 1.4), V(-16.2 + 2.9 * i, -3.4, 4.4 - .9 * i + 1.2), .6, "loaf2", n=6)
    R = turn(0, 14)
    p = lambda *v: V(-13.6, 0, -6.6) + R @ V(*v)
    s.lathe(p(-6.6, 0, 0), R @ turn(0, 90), [(.1, 0), (1.9, 1.6), (2.8, 4.8), (2.4, 8.4), (1.0, 11.4), (.5, 12.2)], "fish", 13)
    s.plate([(4.8, 0), (8.6, 3.2), (7.6, 0), (8.6, -3.2)], .8, "fish", p(0, 0, 0), R)
    s.blob(p(-4.9, -2.0, .7), (.6,) * 3, "pit", n=(6, 7))
    to(s, -1.6, 0.4, 1.0)


def gates(s):
    """A gate of oak and iron with a gleam."""
    o = lambda k, z=0: [(-9.4 * k, -11), (-9.4 * k, 2.6), (-6.6 * k, 7.6 + z), (0, 10.6 + z), (6.6 * k, 7.6 + z), (9.4 * k, 2.6), (9.4 * k, -11)]
    s.plate(o(1.32, 2.2), 4.0, "rock", V(0, 2, 0))
    s.plate(o(1.0), 2.0, "wood3", V(0, -1.4, 0))
    for i in range(6):
        x = -7.8 + 3.12 * i
        h = 7.0 + 3.2 * math.cos((x) / 9.4 * 1.3)
        s.box(V(x, -3.0, (h - 11) / 2), (2.7, 1.6, h + 11), "wood2", edge=.16)
    for z in (-7.4, 2.4):
        s.box(V(0, -4.3, z), (18.4, 1.2, 2.5), "dark2")
        for i in range(5):
            s.blob(V(-7.4 + 3.7 * i, -5.2, z), (.9,) * 3, "edge", n=(6, 8))
    s.lathe(V(2.4, -5.0, -2.4), turn(0, 0, 90), [(1.3, -.5), (2.3, -.5), (2.3, .5), (1.3, .5), (1.3, -.5)], "ore", 12)
    stars(s, ((-15.6, 8.6, 3.2), (15.8, 9.8, 2.8), (16.4, -5.4, 2.4), (-16.8, -4.0, 2.4), (0, 14.4, 2.2)))


def unseen(s):
    """A soldier, and what is left of him to be seen."""
    for x, only in ((-11.6, None), (12.4, "ghost")):
        person("s3-roman-leader", "walk", 0, 52, .98, (x, 0, -13.0), only)(s)
    to(s, .6, 0)
    stars(s, ((5.8, 9.4, 2.6), (19.4, 5.6, 3.0), (18.6, -9.4, 2.4), (6.2, -8.0, 2.2)))


def peace(s):
    """A white bird with a green twig."""
    p = lambda *v: V(*v)
    s.tube([p(9.6, 0, -4.4), p(4.6, 0, -2.4), p(-1.0, -1, -.2), p(-6.0, -1, 3.0), p(-8.6, -1, 5.4)], ((1.0, 1.0), (3.2, 2.8), (4.3, 3.6), (3.0, 2.6), (2.1, 2.0)), "dove", 13, 4)
    s.blob(p(-9.4, -1.2, 6.4), (2.9, 2.5, 2.6), "dove", n=(9, 12))
    s.rod(p(-11.6, -1.4, 6.2), p(-14.6, -1.4, 5.0), 1.0, "beak", .15, n=7)
    s.blob(p(-10.4, -3.6, 7.0), (.6,) * 3, "pit", n=(6, 7))
    for m, y in ((1, -3), (-1, 3)):  # wings
        for i in range(6):
            t = i / 5
            a = math.radians((66 if m > 0 else 104) - 46 * t)
            long = 15.4 - 4.2 * t
            r = p(-1.4 + 3.4 * t, y, 1.6 - .6 * t)
            s.tube([r, r + V(math.cos(a) * long * .55, m * -.4, math.sin(a) * long * .55 + 1.0), r + V(math.cos(a) * long, m * -.6, math.sin(a) * long)], ((1.8, .7), (1.9, .6), (.6, .3)), "dove" if (i + (m < 0)) % 2 == 0 else "dove2", 8, 3, side=V(0, 0, 1))
    for i in range(5):
        a = math.radians(-34 + 17 * i - 14)
        r = p(8.6, 0, -3.8)
        s.tube([r, r + V(math.cos(a) * 5, 0, math.sin(a) * 5), r + V(math.cos(a) * 8.4, 0, math.sin(a) * 8.4)], ((1.0, .5), (1.6, .5), (.6, .3)), ("dove", "dove2")[i % 2], 7, 3, side=V(0, 0, 1))
    s.tube([p(-14.4, -2, 5.0), p(-16.4, -2, 1.2), p(-16.0, -2, -4.0)], (.55, .55, .4), "trunk2", 6, 3)
    for i, (a, b, w) in enumerate(((-18.4, 1.6, 150), (-14.0, .2, 20), (-18.4, -2.0, 160), (-13.8, -3.2, 15), (-16.4, -6.0, 95))):
        s.blob(p(a, -2.5, b), (2.3, .7, 1.1), "twig", turn(0, -w), (7, 10))
    stars(s, ((13.4, 8.4, 2.6), (-3.4, -10.0, 2.4), (-14.0, 13.0, 2.2)))


def lightning(s):
    cloud(s, 0, 7.4, 1.22)
    bolt(s, ((2.4, 4.0), (-2.6, -1.6), (3.0, -3.0), (-3.6, -8.6), (.4, -9.2), (-5.4, -15.0)), 2.7, "sun", -7, "core")
    bolt(s, ((9.8, 2.4), (6.8, -2.0), (10.8, -3.6), (6.4, -10.0)), 1.6, "sun", -6, "core")
    bolt(s, ((-9.2, 2.4), (-12.4, -2.4), (-8.8, -3.8), (-12.8, -9.2)), 1.6, "sun", -6, "core")


def riches(s):
    """A bare hill becomes one full of ore."""
    rockface(s, -14.8, -2.4, .74)
    to(s, -2.2, -.6, 1.0)
    rockface(s, 12.4, -.6, 1.06)
    r = np.random.RandomState(8)
    for i, (a, b) in enumerate(((7.4, -5.6), (12.0, -1.6), (16.4, -6.0), (13.4, 5.0), (8.4, 1.2), (17.4, .2), (12.2, -8.4))):
        wares.crystal(s, V(a, -8, b), 1.9, ("ore", "ore", "ruby", "ore", "emerald", "ore", "sapphire")[i], i)
    stars(s, ((20.4, 8.4, 2.8), (4.8, 8.2, 2.4)))


# --- the spells of the peoples of III for the panels of IV

def ban(s, r=12.6, w=1.7, y=-9):
    n = 40
    a = np.arange(n) * 2 * math.pi / n
    rows = [np.stack([np.cos(a) * q, np.full(n, y + h), np.sin(a) * q], 1) for q, h in ((r - w, 0), (r - w, -1.2), (r + w, -1.2), (r + w, 0))]
    s.grid(np.array(rows), "ban", soft=False)
    s.rod(V(-r * .7, y - .4, r * .7), V(r * .7, y - .4, -r * .7), w * .95, "ban", n=8)


def pioneers(s):
    """Bowmen reach for the spade."""
    R = turn(0, 24)
    bow(s, V(-13.4, 0, .4), R @ V(0, 0, 1), V(-1, 0, .4), 11.5, 0, "wood2", "bone2", 1.35)
    arrow(s, V(-6.6, -2, -3.4), V(-1, 0, .42), 15.0, "loaf2", "ban", "edge")
    to(s, 1.6, 0, 1.0)
    T = turn(0, 24)
    p = lambda *v: V(13.2, 0, -1.2) + T @ V(*v)
    s.rod(p(0, 0, -2), p(0, 0, 13.4), 1.15, "wood2", n=8)
    s.rod(p(-3.0, 0, 13.4), p(3.0, 0, 13.4), 1.15, "wood2", n=8)
    s.plate([(-4.2, 0), (-4.4, -6.4), (-2.6, -10.4), (0, -12.4), (2.6, -10.4), (4.4, -6.4), (4.2, 0), (1.2, .8), (-1.2, .8)], 1.3, "steel", p(0, 0, 0), T)
    s.plate([(-.6, .6), (-.6, -8.4), (.6, -8.4), (.6, .6)], 1.9, "edge", p(0, 0, 0), T)


def forestfire(s):
    tree(s, -10.6, -11.0, .98, 1, 3, 1)
    tree(s, 9.6, -11.6, 1.12, 1, 0, 4)
    for x, z, k, l in ((-7.4, 1.4, .95, 2.0), (-13.2, -.6, .8, 1.4), (13.2, 2.8, 1.05, 2.4), (7.4, 1.6, 1.0, 1.6), (0.4, -11.6, .95, .8), (3.4, 5.4, .7, 2.0), (-1.8, -10.4, .7, -.6)):
        flame(s, x, z, k, l)
    for x, z in ((-3.4, 11.4), (18.4, 13.2), (1.4, 13.0), (-16.6, 9.6)):
        s.blob(V(x, -6, z), (.9,) * 3, "fire2", n=(5, 7))


def forest(s):
    for i, (x, z, k, y) in enumerate(((-13.8, -7.4, .86, 5), (13.2, -7.6, .88, 5), (-5.6, -9.6, .98, 2), (6.4, -10.6, 1.04, 0))):
        tree(s, x, z, k, 0, y, i)
    stars(s, ((-18.6, 8.6, 2.6), (18.8, 8.8, 2.6), (0.2, 13.4, 3.0), (-.2, -12.4, 2.2)), "green2")


def noarrows(s):
    """Arrows that break in the air."""
    for x, z, a in ((-5.6, 4.8, 28), (4.6, -4.6, 28)):
        R = turn(0, -a)
        p = lambda *v: V(x, 0, z) + R @ V(*v)
        # the half with the feathers hangs, the one with the point flies off
        s.rod(p(-13.4, 0, 0), p(-1.4, 0, 0), .95, "loaf2", n=7)
        for m in (1, -1):
            s.plate([(-13.8, 0), (-15.4, m * 3.2), (-11.2, m * 3.2), (-8.6, 0)], .9, "ban", p(0, -.4, 0), R)
        T = turn(0, -a + 34)
        q = p(1.6, 0, .6)
        s.rod(q, q + T @ V(8.0, 0, 0), .95, "loaf2", n=7)
        s.plate([(7.2, 2.8), (13.0, 0), (7.2, -2.8), (8.4, 0)], 1.4, "edge", q, T)
        stars(s, ((x + .2, z + .2, 5.0),), "sun")


def callhelp(s):
    """A great horn, and who comes."""
    pts = [(-17.0, 0, 5.6), (-14.4, 0, -1.4), (-8.0, 0, -5.8), (-1.2, 0, -4.4), (3.0, 0, 1.8)]
    s.tube([V(*q) for q in pts], (.9, 1.6, 2.5, 3.5, 4.8), "horn", 15, 5)
    s.blob(V(3.7, -1.2, 2.8), (4.5, 2.4, 2.0), "pit", turn(0, -34), (8, 13))
    for q, r in (((-14.6, 0, -1.0), 2.1), ((-6.6, 0, -6.0), 3.2), ((1.8, 0, -.2), 4.9)):
        i = {2.1: 1, 3.2: 2, 4.9: 4}[r]
        d = unit(V(*pts[i]) - V(*pts[i - 1]))
        s.rod(V(*q) - d * .8, V(*q) + d * .8, r, "ore", n=14)
    s.tube([V(-14.0, -2, -2.4), V(-9.0, -3, -12.2), V(-1.0, -3, -11.4), V(1.6, -3, -4.4)], [.7] * 4, "ban", 7, 4)
    for i, a in enumerate((16, 48, 80)):  # its sound
        q = math.radians(a)
        o = V(4.6, -3, 3.6)
        d = V(math.cos(q), 0, math.sin(q))
        s.rod(o + d * 7, o + d * (14.6 - 1.6 * (i != 1)), 1.25, "sun", .5, n=7)
    stars(s, ((-6.8, 6.4, 3.0), (-1.0, 11.0, 2.4), (13.6, -7.4, 2.8)))


def ingots(s, x, z, front, top, k=1.0):
    """Three bars, one on top of two."""
    for dx, dz, y in ((-3.4, -4.6, 0), (4.4, -5.4, -1), (.4, .6, -3)):
        p = V(x + dx * k, y, z + dz * k)
        s.plate([(-5.4 * k, -2.5 * k), (5.4 * k, -2.5 * k), (4.4 * k, 1.9 * k), (-4.4 * k, 1.9 * k)], 2.4, front, p)
        s.plate([(-4.4 * k, 1.9 * k), (4.4 * k, 1.9 * k), (6.0 * k, 4.7 * k), (-2.6 * k, 4.7 * k)], 1.6, top, p + V(0, .2, 0))


def lumps(s, x, z, k=1.0):
    """Broken stone, as it comes from the quarry."""
    for i, (a, b, u, w, m) in enumerate(((-3.6, -4.2, 5.2, 4.4, "rock"), (4.2, -4.8, 4.8, 3.9, "rock2"), (.4, 1.6, 5.4, 4.6, "rock"))):
        s.blob(V(x + a * k, -i, z + b * k), (u * k, 4 * k, w * k), m, turn(0, 25 * i), (5, 7), rough=.26, seed=i + 5)


def one_fish(s, x, z, a, k=1.0, y=0):
    R = turn(0, a)
    p = lambda *v: V(x, y, z) + R @ (V(*v) * k)
    s.lathe(p(-7.4, 0, 0), R @ turn(0, 90), [(.1, 0), (2.1 * k, 1.6 * k), (3.3 * k, 5.2 * k), (2.8 * k, 9 * k), (1.2 * k, 12.4 * k), (.6 * k, 13.4 * k)], "fish", 13)
    s.plate([(5.2 * k, 0), (9.6 * k, 3.8 * k), (8.4 * k, 0), (9.6 * k, -3.8 * k)], .8, "fish", p(0, 0, 0), R)
    s.plate([(-3 * k, 2.4 * k), (-.6 * k, 5 * k), (2.4 * k, 2.2 * k)], .8, "fish", p(0, 0, 0), R)
    s.blob(p(-5.4, -2.6, .8), (.8 * k,) * 3, "pit", n=(6, 7))


def fishmeat(s):
    """Fish become meat."""
    one_fish(s, -13.4, 4.6, 14)
    one_fish(s, -13.0, -5.6, 14, 1.0, -2)
    to(s, 0, -.4, 1.0)
    ham(s, V(10.4, 0, 3.4), V(1, 0, -.75), 1.9)


def stoneiron(s):
    lumps(s, -13.6, 0, 1.0)
    to(s, 0, -.4, 1.0)
    ingots(s, 13.4, 0, "steel", "edge", .98)


def goldstone(s):
    ingots(s, -13.4, 0, "gold2", "ore", .98)
    to(s, 0, -.4, 1.0)
    lumps(s, 13.6, 0, 1.0)


def irongold(s):
    ingots(s, -13.6, 0, "steel", "edge", .98)
    to(s, 0, -.4, 1.0)
    ingots(s, 13.2, 0, "gold2", "ore", .98)
    stars(s, ((21.6, 8.6, 2.8),), "sun")


def clod(s, x, z, top, side="soil", k=1.0):
    """A piece of land, cut out."""
    r = 9.6 * k
    s.plate([(-r, 0), (0, -r * .62), (r, 0), (r, -4.4 * k), (0, -r * .62 - 5 * k), (-r, -4.4 * k)], 1.6, side, V(x, 1.4, z))
    s.plate([(-r, .4), (-r * .5, r * .34), (0, r * .64), (r * .5, r * .34), (r, .4), (r * .5, -r * .3), (0, -r * .6), (-r * .5, -r * .3)], 1.6, top, V(x, 0, z))


def flowers(s, x, z):
    for i, (a, b) in enumerate(((-4.6, .6), (-.8, -2.6), (3.8, .2), (.4, 2.8))):
        s.rod(V(x + a, -3, z + b), V(x + a, -3, z + b + 3.4), .45, "twig", n=5)
        s.blob(V(x + a, -4, z + b + 4.2), (1.5, 1, 1.4), ("red2", "sun", "snow", "lilac")[i], n=(6, 7))


def reeds(s, x, z):
    s.plate([(-5.4, 0), (-1.4, 2.4), (4.4, 1.2), (5.0, -1.2), (.4, -3.0)], .8, "glass2", V(x, -2, z - .4))
    for a, b, h in ((-6.0, .2, 9.4), (-3.6, 1.8, 11.4), (3.2, 1.8, 10.0), (5.4, 0, 8.0)):
        s.rod(V(x + a, -3, z + b), V(x + a * 1.1, -3, z + b + h), .6, "twig", n=5)
        s.rod(V(x + a * 1.05, -3.4, z + b + h * .62), V(x + a * 1.1, -3.4, z + b + h), 1.2, "wood3", n=7)


def dunes(s, x, z):
    for dz, w in ((2.6, 4.0), (.2, 6.4), (-2.4, 4.0)):
        s.tube([V(x - w, -2, z + dz), V(x - w * .3, -2.6, z + dz + 1.1), V(x + w * .4, -2, z + dz - .1), V(x + w, -2, z + dz + .7)], (.3, .8, .8, .3), "dune", 7, 5)
    s.rod(V(x + 1.6, -4, z + .4), V(x + 1.6, -4, z + 10.4), 1.5, "leaf", n=9)
    s.blob(V(x + 1.6, -4, z + 10.4), (1.5,) * 3, "leaf", n=(6, 9))
    for m, h in ((-1, 4.6), (1, 6.2)):
        s.tube([V(x + 1.6, -4, z + h - 1), V(x + 1.6 + m * 3.4, -4, z + h - .4), V(x + 1.6 + m * 3.8, -4, z + h + 3)], (1, 1.05, 1), "leaf", 7, 5)


def drain(s):
    """Swamp becomes meadow."""
    clod(s, -13.0, -2.0, "bog")
    reeds(s, -13.0, -2.0)
    to(s, 0, -.4, .9)
    clod(s, 13.0, -2.0, "grass")
    flowers(s, 13.0, -2.0)


def thaw(s):
    """Snow melts from the rock."""
    clod(s, -13.0, -4.0, "snow", "ice")
    for x, z, k in ((-17.0, -2.6, .5), (-11.2, -1.4, .72)):
        s.plate([(-7 * k, 0), (-2.4 * k, 9 * k), (0, 13 * k), (3 * k, 8.4 * k), (7 * k, 0)], 1.4, "ice", V(x, -2, z))
        s.plate([(-4.6 * k, 5 * k), (-2.4 * k, 9 * k), (0, 13 * k), (3 * k, 8.4 * k), (4.6 * k, 5.4 * k), (2 * k, 3.6 * k), (0, 5.4 * k), (-2 * k, 3.4 * k)], 1.8, "snow", V(x, -2.6, z))
    to(s, 0, -.4, .9)
    clod(s, 13.0, -4.0, "rock", "rock2")
    for i, (x, z, k) in enumerate(((9.4, -1.6, .6), (15.0, .2, .84), (12.0, -4.4, .4))):
        s.blob(V(x, -3 - i, z + 2.4), (6.6 * k, 4 * k, 7.4 * k), ("rock2", "rock", "rock")[i], turn(0, 20 * i), (5, 7), rough=.26, seed=i + 3)
    stars(s, ((20.6, 10.4, 3.0),), "sun")


def todesert(s):
    clod(s, -13.0, -2.0, "grass")
    flowers(s, -13.0, -2.0)
    to(s, 0, -.4, .9)
    clod(s, 13.0, -2.0, "sand", "dune")
    dunes(s, 13.0, -2.0)


def tomeadow(s):
    clod(s, -13.0, -2.0, "sand", "dune")
    dunes(s, -13.0, -2.0)
    to(s, 0, -.4, .9)
    clod(s, 13.0, -2.0, "grass")
    flowers(s, 13.0, -2.0)


THREE = dict(bloodlust=bloodlust, fear=fear, wrath=wrath, punish=punish, ranks=ranks, mines=mines, gates=gates, unseen=unseen, peace=peace, lightning=lightning, riches=riches)
FOUR = dict(pioneers=pioneers, forestfire=forestfire, forest=forest, noarrows=noarrows, callhelp=callhelp, fishmeat=fishmeat, stoneiron=stoneiron, goldstone=goldstone, irongold=irongold,
            drain=drain, thaw=thaw, todesert=todesert, tomeadow=tomeadow)


def main(out, which, times):
    import paint
    for name in which:
        game = "s3" if name in THREE else "s4"
        q, s = Shape(), Shape()
        q.spots = []
        (THREE if game == "s3" else FOUR)[name](q)
        # as large as the frame of the button leaves room
        v = np.concatenate(q.verts + [V([x - k, 0, z - k], [x + k, 0, z + k]) for _, x, z, k in q.spots])
        (x0, _, z0), (x1, _, z1) = v.min(0), v.max(0)
        wide, high = (41.0, 26.0) if game == "s3" else (46.0, 32.0)
        fit = min(1.12, wide / (x1 - x0), high / (z1 - z0))
        put(s, q, A, fit, A @ (V(-(x0 + x1) / 2, 0, -(z0 + z1) / 2) * fit))
        looks = {**F["s3-roman-leader"]["looks"], **LOOKS}
        sizes = ((36, 24, .74), (48, 32, .98), (60, 40, 1.22)) if game == "s3" else ((48, 34, 1.0),)
        for w, h, k in sizes:
            at = (w // 2, h // 2)
            body, _, fallen = paint.sheet([s], looks, game, f"{out}/{name}", times, headings=(0,), cell=(w, h), point=at, scale=k)
            spots = [(what, at[0] + (x - (x0 + x1) / 2) * fit * k, at[1] - (z - (z0 + z1) / 2) * fit * k, r * fit * k) for what, x, z, r in q.spots]
            np.savez_compressed(f"{out}/sign-{name}-{h}.npz", body=body, shadow=fallen, point=at, spots=json.dumps(spots))
        print(name, flush=True)


if __name__ == "__main__":
    a = sys.argv[sys.argv.index("--") + 1:]
    main(a[0], a[1].split(",") if len(a) > 1 and a[1] != "*" else [*THREE, *FOUR], int(a[2]) if len(a) > 2 else 4)
