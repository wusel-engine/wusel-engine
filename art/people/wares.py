# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Goods that a tribe of The Settlers III or IV does not have at home: as piles of one to eight, on the back of a carrier, as
pictures for the panels; and the geologist's sign for gems.

    blender -b --python wares.py -- OUT [WARE[,WARE]] [TIMES] [pile|back|icon]

A ware is one function that builds it standing on the ground at a point; its entry in W says how a pile of it is laid, how a
carrier holds it and how it lies in its picture. The carrier's trunk and head hide what is behind them: the game draws its
own carrier, and the picture of the ware goes on top of him."""
import math
import os
import sys
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from dress import *
from figure import MAN, MAN4, SLIGHT4, WOMAN, Body, Shape, V, turn, unit
from fighters import ARMS, STEEL3
from goods import axes, heap
from moves import stand
from outfits import BASE, C
from workers import GEAR

LOOKS = {**BASE, **GEAR, **ARMS, **STEEL3, **dict(
    rope=C(240, 206, 128, vary=.2), pouch=C(150, 66, 26), pouch2=C(92, 38, 16), pebble=C(214, 214, 210, vary=.12), pebble2=C(150, 150, 148, vary=.12),
    pole=C(214, 132, 44, vary=.2), tube=C(236, 200, 92, vary=.12), band=C(196, 30, 18), brass=C(246, 188, 44, shine=.5, rough=.3), muzzle=C(26, 22, 24, vary=0),
    flag=C(214, 24, 16, vary=.08), flag2=C(140, 8, 8, vary=.08), fringe=C(255, 206, 64, shine=.3),
    net=C(250, 226, 160, vary=.1), netdark=C(96, 64, 32, vary=.3), lead=C(120, 130, 142, shine=.4),
    pot=C(216, 104, 46, shine=.14), potband=C(120, 58, 156), wax=C(246, 200, 96), wick=C(255, 244, 206),
    cane=C(196, 112, 34, vary=.3, grain=(.7, .7, 2.6), bump=.5), cane2=C(120, 62, 18, vary=.2), cane4=C(150, 112, 56, vary=.35, grain=(.8, .8, 2.6), bump=.5), cane5=C(84, 58, 26, vary=.2),
    berry=C(126, 48, 176, shine=.4, rough=.35), berry2=C(84, 24, 128, shine=.4, rough=.35), berry3=C(176, 96, 216, shine=.4, rough=.35), vine=C(70, 176, 46, vary=.2), stalk=C(120, 84, 40),
    ruby=C(236, 24, 52, shine=.9, rough=.2, vary=0, glow=.10), emerald=C(20, 200, 84, shine=.9, rough=.2, vary=0, glow=.08), sapphire=C(44, 92, 250, shine=.9, rough=.2, vary=0, glow=.10), amethyst=C(190, 70, 236, shine=.9, rough=.2, vary=0, glow=.10),
    # (in a basket, many together: darker, or they look like flowers)
    garnet=C(178, 14, 34, shine=.9, rough=.25, vary=0, glow=.03), beryl=C(16, 138, 62, shine=.9, rough=.25, vary=0, glow=.02), azure=C(34, 66, 190, shine=.9, rough=.25, vary=0, glow=.03), violet=C(134, 48, 170, shine=.9, rough=.25, vary=0, glow=.03),
    round1=C(172, 168, 158, vary=.3, bump=.5), round2=C(128, 124, 116, vary=.3, bump=.5),
    satchel=C(158, 82, 30, vary=.16), satchel2=C(96, 46, 16), linen=C(250, 246, 232, vary=.06), linen2=C(206, 198, 178, vary=.06), cross=C(206, 26, 24, vary=0), phial=C(60, 190, 120, shine=.5),
    shaft4=C(232, 158, 66), tip=C(196, 210, 228, shine=.7, rough=.25), fletch=C(226, 40, 28), fletch2=C(250, 224, 180), cord=C(238, 214, 150),
    charge=C(178, 128, 74, vary=.18), charge2=C(110, 70, 36), jade=C(30, 170, 130, shine=.3), red=C(200, 40, 26), fuse=C(250, 236, 200),
    board=C(186, 92, 28, vary=.22, grain=(.25, .8, .8), bump=.4), board2=C(116, 50, 12, vary=.2))}
Z = np.eye(3)


# --- the wares; `at` is their place on the ground, R turns them

def sling(s, at, R, k=1.0):
    """A pouch with a stone in it between two cords."""
    p = lambda *v: at + R @ (V(*v) * k)
    a, b = [(3.2, -3.6, .9), (7.4, -.6, .6), (6.6, 4.6, .6), (1.4, 6.0, .7), (-2.6, 3.6, .8)], [(-3.2, -3.6, .9), (-7.2, -1.0, .6), (-7.6, 3.6, .6), (-3.4, 6.6, .7), (2.6, 7.6, .8)]
    c, f = V(0, -4.0, 1.5), 1.5
    for q in (a, b):
        s.tube([p(*v) for v in q], [.75 * k] * len(q), "rope", 6, 3)
    s.blob(p(*c), (4.6 * k, 3.0 * k, f * k), "pouch", R, (8, 12))
    s.blob(p(*(c + V(0, 0, -.5))), (4.9 * k, 3.3 * k, (f - .4) * k), "pouch2", R, (8, 12))
    s.blob(p(*(c + V(0, 0, f * .75))), (2.5 * k, 2.4 * k, 2.2 * k), "pebble", R, (8, 10), rough=.08)


def hank(s, at, R, k=1.0):
    """Three slings hung over the shoulder, their pouches below."""
    upright = np.stack([V(0, 1, 0), V(0, 0, 1), V(1, 0, 0)], 1)
    for i, (y, z) in enumerate(((-3.4, .4), (3.4, .8), (0, -.6))):
        sling(s, at + R @ (V(1.7 * (i == 2), y, 5.2 + z) * k), R @ upright, k * .92)


def pole(s, at, d, long, r, mat):
    s.rod(at, at + d * long, r, mat, n=8)
    return at + d * long


def lance(s, at, R, k=1.0, long=27.0):
    """A bamboo tube on a pole, bound with red cord, brass at both ends; it glows inside."""
    d = R @ V(0, 0, 1)
    e = pole(s, at, d, long * k, 1.15 * k, "pole")
    s.rod(e - d * 2 * k, e + d * 11 * k, 2.5 * k, "tube", n=12)
    for q in (3.4, 6.2):
        s.rod(e + d * (q - .35) * k, e + d * (q + .35) * k, 2.65 * k, "bamboo", n=12)
    for q, m in ((-1.4, "brass"), (.6, "band"), (10.2, "brass")):
        s.rod(e + d * (q - .85) * k, e + d * (q + .85) * k, 2.95 * k, m, n=12)
    s.rod(e + d * 11.0 * k, e + d * 11.15 * k, 2.0 * k, "muzzle", n=10)
    s.blob(e + d * 11.4 * k, (1.5 * k,) * 3, "fire2", n=(7, 9))
    side = R @ V(1, -.3, 0)
    s.tube([e - d * 1.6 * k, e - d * 3.4 * k + side * 2.4 * k, e - d * 6.8 * k + side * 2.2 * k], [(1.0 * k, .8 * k), (1.7 * k, 1.0 * k), (.5 * k, .4 * k)], "band", 8, 3)


def standard(s, at, R, k=1.0, long=38.0, cloth=1.0):
    """A red cloth with a golden wreath below a crossbar, an eagle of gold on top."""
    d, across, f = R @ V(0, 0, 1), R @ V(1, 0, 0), R @ V(0, -1, 0)
    top = pole(s, at, d, long * k, 1.15 * k, "pole")
    y = top - d * 2.4 * k + f * 1.3 * k
    w = 6.4 * k * cloth
    s.rod(y - across * (w + 1.0 * k), y + across * (w + 1.0 * k), 1.0 * k, "brass", n=7)
    u = np.linspace(-w, w, 9)
    rows = np.array([[y + across * q - d * z * k + f * (.7 * math.sin(q / k * .8) * z / 10) * k for q in u] for z in (0, 5.6, 11.4, 13.8)])
    for a, m in ((rows[:3], "flag"), (rows[2:], "fringe")):
        s.grid(a, m, closed=False)
        s.grid(a[::-1] - f * .3 * k, m if m == "fringe" else "flag2", closed=False)
    c = y - d * 5.8 * k + f * .9 * k
    n = 12
    s.grid(np.array([[c + across * math.cos(i * 2 * math.pi / n) * r * k + d * math.sin(i * 2 * math.pi / n) * r * k + f * h * k for i in range(n)] for r, h in ((3.6, 0), (3.0, .7), (1.9, .7), (1.5, 0))]), "brass")
    s.blob(top + d * 1.6 * k, (1.6 * k, 1.5 * k, 2.2 * k), "brass", R, (8, 10))
    s.blob(top + d * 4.0 * k + across * .6 * k, (1.2 * k,) * 3, "brass", n=(6, 8))
    for m in (1, -1):
        s.tube([top + d * 1.6 * k, top + d * 4.8 * k + across * m * 3.4 * k, top + d * 3.0 * k + across * m * 6.4 * k], [(1.4 * k, .7 * k), (2.3 * k, .7 * k), (.6 * k, .4 * k)], "brass", 8, 4, side=d)


def netting(s, at, R, k=1.0):
    """A net gathered to a bundle, its weights around the foot, a cord around its neck."""
    p = lambda *v: at + R @ (V(*v) * k)
    ring = [(6.9, .6), (7.3, 2.2), (6.4, 4.6), (4.4, 6.8), (2.0, 8.2), (1.7, 9.0), (2.8, 10.6)]
    s.lathe(at, R, [(a * k * .93, h * k) for a, h in ring], "netdark", 18, caps=(1,))
    n = 11
    for e in (1, -1):
        for i in range(n):
            line = []
            for j, (a, h) in enumerate(ring):
                w = 2 * math.pi * (i + e * j * .55) / n
                line.append(p(math.cos(w) * a, math.sin(w) * a, h))
            s.tube(line, [.5 * k] * len(line), "net", 5, 2)
    s.lathe(at, R, [(1.6 * k, 8.0 * k), (2.5 * k, 8.1 * k), (2.5 * k, 9.1 * k), (1.6 * k, 9.2 * k)], "band", 12)
    for i in range(n):
        w = 2 * math.pi * (i + .5) / n
        s.blob(p(math.cos(w) * 7.5, math.sin(w) * 7.5, 1.0), (1.15 * k,) * 3, "lead", n=(6, 8))


def firepot(s, at, R, k=1.0, burns=False):
    """A round pot of clay with a violet band, closed with wax, a wick in it."""
    s.lathe(at, R, [(.1, 0), (2.4 * k, .1 * k), (4.4 * k, 2.6 * k), (4.6 * k, 4.4 * k), (3.6 * k, 6.4 * k), (2.0 * k, 7.4 * k), (1.9 * k, 8.4 * k), (2.6 * k, 8.8 * k), (2.5 * k, 9.3 * k), (.3, 9.3 * k)], "pot", 18)
    s.lathe(at, R, [(4.0 * k, 3.0 * k), (4.75 * k, 3.2 * k), (4.75 * k, 4.9 * k), (4.0 * k, 5.1 * k)], "potband", 18)
    s.blob(at + R @ V(0, 0, 9.3 * k), (2.1 * k, 2.1 * k, .9 * k), "wax", R, (6, 10))
    q = lambda *v: at + R @ (V(*v) * k)
    s.tube([q(0, 0, 9.6), q(.6, -.3, 11.4), q(2.0, -.8, 12.4)], [.7 * k, .65 * k, .6 * k], "wick", 6, 3)
    if burns:
        s.blob(q(2.2, -.9, 13.6), (1.3 * k, 1.3 * k, 2.0 * k), "fire2", n=(7, 9))
        s.blob(q(2.2, -.9, 13.2), (.8 * k, .8 * k, 1.3 * k), "fire", n=(6, 8))


def hamper(s, at, R, k=1.0, cane="cane", rim="cane2", straps=True):
    """A tall basket with the straps for the back; returns the middle of its mouth."""
    s.lathe(at, R, [(.1, 0), (3.6 * k, 0), (4.3 * k, 3.4 * k), (5.2 * k, 8.4 * k), (4.4 * k, 8.4 * k), (3.9 * k, 6.6 * k), (.1, 6.4 * k)], cane, 20)
    for h, r in ((.8, 3.95), (4.4, 4.7), (8.4, 5.3)):
        s.lathe(at, R, [((r - .5) * k, (h - .5) * k), ((r + .15) * k, (h - .45) * k), ((r + .15) * k, (h + .45) * k), ((r - .5) * k, (h + .5) * k)], rim, 20)
    if straps:
        for m in (1, -1):
            s.tube([at + R @ (V(*v) * k) for v in ((-4.6, m * 2.0, 7.6), (-7.4, m * 2.3, 6.0), (-7.0, m * 2.2, 2.4), (-4.0, m * 1.8, 1.0))], [(.5 * k, .8 * k)] * 4, rim, 6, 3)
    return at + R @ V(0, 0, 7.4 * k)


def grapes(s, at, R, k=1.0):
    """A basket with blue grapes, two leaves over its rim."""
    c = hamper(s, at, R, k)
    r = np.random.RandomState(5)
    for i in range(34):
        q = 4.7 * math.sqrt((i + .4) / 34)
        w = i * 2.4
        s.blob(c + R @ (V(q * math.cos(w), q * math.sin(w), .4 + 3.6 * math.sqrt(max(0, 1 - (q / 5.4) ** 2)) + r.rand() * .6) * k), (1.35 * k,) * 3, ("berry", "berry2", "berry", "berry3")[i % 4], n=(6, 8))
    for w, z in ((-60, 1.6), (150, 2.2)):
        T = R @ turn(w, 24)
        s.plate([(0, -.6), (2.0, -2.6), (3.4, -1.6), (5.4, -1.4), (4.6, .2), (5.2, 2.0), (3.0, 1.6), (1.6, 2.6), (0, .8)], .6 * k, "vine", c + R @ V(0, 0, z * k + 1.0 * k) + T @ V(2.0 * k, 0, 0), T @ turn(0, 0, 90) * k)


def shots(s, at, R, k=1.0):
    """Three round stones in a basket."""
    c = hamper(s, at, R, k)
    for i, (x, y) in enumerate(((1.9, 1.3), (-1.8, 1.7), (.2, -2.0))):
        s.blob(c + R @ (V(x, y, 1.7) * k), (2.9 * k,) * 3, ("pebble2", "shot", "pebble2")[i], n=(9, 12), rough=.07, seed=i)
    s.blob(c + R @ V(0, .3 * k, 4.6 * k), (2.8 * k,) * 3, "shot", n=(9, 12), rough=.07, seed=8)


def arrows(s, at, R, k=1.0, n=7, long=25.0, r=2.6, thick=.62, tip="tip", feather="fletch", shaft="shaft4", cord="cord"):
    """A bundle, bound twice; `at` is its middle, x of R its length."""
    d = R @ V(1, 0, 0)
    for i in range(n):
        w = i * 2 * math.pi / max(n - 1, 1)
        q = V(0, 0, 0) if i == n - 1 else V(0, math.cos(w) * r, math.sin(w) * r)
        spread = 1.35
        a, b = at + R @ (V(-long / 2, 0, 0) + q * spread) * 1, at + R @ (V(long / 2 + (i * 7 % 3 - 1) * .9, 0, 0) + q * spread)
        a, b = at + (a - at) * k, at + (b - at) * k
        m = at + R @ q * k * .8
        s.tube([a, m, b], [thick * k] * 3, shaft, 6, 3)
        e = unit(b - m)
        s.rod(b, b + e * 3.6 * k, 1.35 * k, tip, .05, n=6)
        g = unit(m - a)
        K = axes(g)
        for v in (0, 120, 240):
            o = K @ turn(0, 0, v + 20 * i) @ V(0, 0, 1)
            s.tube([a + g * .2 * k + o * .6 * k, a + g * 2.4 * k + o * 1.3 * k, a + g * 5.4 * k + o * .4 * k], [(.35 * k, 1.0 * k), (.35 * k, 1.2 * k), (.25 * k, .4 * k)], feather if i % 3 else "fletch2", 6, 2, side=np.cross(g, o))
    for x in (-3.6, 4.6):
        c = at + d * x * k
        s.lathe(c, axes(d) @ turn(0, 90), [((r + .2) * k, -1.0 * k), ((r + 1.0) * k, -.8 * k), ((r + 1.0) * k, .8 * k), ((r + .2) * k, 1.0 * k)], cord, 14)


def crystal(s, at, size, mat, seed):
    """An eight-sided stone with a flat top."""
    r = np.random.RandomState(seed)
    R = turn(r.rand() * 360, r.rand() * 40 - 20, r.rand() * 40 - 20)
    s.lathe(at, R, [(.05, -1.0 * size), (1.0 * size, .15 * size), (.62 * size, .75 * size), (.05, .78 * size)], mat, 7, soft=False)


GEMS = ("garnet", "azure", "beryl", "garnet", "violet", "azure")


def gems(s, at, R, k=1.0):
    """A dark basket of cut stones."""
    c = hamper(s, at, R, k, "cane4", "cane5")
    for i in range(9):
        q = 4.0 * math.sqrt((i + .3) / 9)
        w = i * 2.4 + .5
        crystal(s, c + R @ (V(q * math.cos(w), q * math.sin(w), 1.2 + 2.8 * math.sqrt(max(0, 1 - (q / 5) ** 2))) * k), 2.7 * k, GEMS[i % 6], i)


def medic(s, at, R, k=1.0, strap=15.4, wide=1.3):
    """A satchel with a roll of linen under its flap and a phial at its side."""
    p = lambda *v: at + R @ (V(*v) * k)
    s.box(p(0, 0, 4.4), (5.4 * k, 11.0 * k, 8.6 * k), "satchel", R, edge=.2)
    s.box(p(2.7, 0, 5.8), (1.2 * k, 11.4 * k, 5.6 * k), "linen", R, edge=.1)
    s.box(p(0, 0, 8.9), (6.2 * k, 11.4 * k, 1.0 * k), "linen", R, edge=.1)
    for y, z, a, b in ((0, 5.8, wide, 4.6), (0, 5.8, 4.4, wide)):
        s.box(p(3.4, y, z), (.5 * k, b * k, a * k), "cross", R, edge=.02)
    s.box(p(3.3, 0, 2.6), (.8 * k, 1.6 * k, 1.6 * k), "brass", R)
    K = R @ turn(90)
    s.lathe(p(-.2, -4.6, 10.9), K @ turn(0, 90), [(.1, 0), (2.0 * k, 0), (2.0 * k, 9.2 * k), (.1, 9.2 * k)], "linen2", 14)
    s.lathe(p(-.2, -4.65, 10.9), K @ turn(0, 90), [(.6 * k, -.05), (1.2 * k, -.05)], "satchel2", 12)
    s.tube([p(-.6, 5.6, 8.0), p(-1.6, 6.4, strap - 3.4), p(-2.4, 0, strap), p(-1.6, -6.4, strap - 3.4), p(-.6, -5.6, 8.0)], [(.6 * k, .9 * k)] * 5, "satchel2", 6, 4)
    s.lathe(p(1.4, -6.7, 2.0), R, [(.1, 0), (1.5 * k, .2 * k), (1.5 * k, 3.6 * k), (.7 * k, 4.6 * k), (.7 * k, 5.8 * k), (.1, 5.9 * k)], "phial", 10)


def charge(s, at, R, k=1.0):
    """A leather ball full of powder, sewn with red and green, tied, with its fuse."""
    s.lathe(at, R, [(.1, 0), (3.0 * k, .3 * k), (5.0 * k, 2.8 * k), (5.2 * k, 4.8 * k), (4.0 * k, 7.4 * k), (1.9 * k, 8.8 * k), (1.7 * k, 9.6 * k), (3.0 * k, 11.4 * k), (2.2 * k, 11.2 * k), (.3, 10.0 * k)], "charge", 18, form=None)
    s.lathe(at, R, [(4.6 * k, 3.0 * k), (5.45 * k, 3.2 * k), (5.45 * k, 4.4 * k), (4.6 * k, 4.6 * k)], "red", 18)
    for i in range(8):
        w = i * math.pi / 4
        s.blob(at + R @ (V(5.3 * math.cos(w), 5.3 * math.sin(w), 3.8) * k), (.95 * k,) * 3, "jade", n=(6, 8))
    s.lathe(at, R, [(1.6 * k, 8.4 * k), (2.6 * k, 8.6 * k), (2.6 * k, 9.7 * k), (1.6 * k, 9.9 * k)], "charge2", 12)
    q = lambda *v: at + R @ (V(*v) * k)
    s.tube([q(0, 0, 10.4), q(.6, -.6, 13.0), q(2.6, -1.4, 14.4), q(4.4, -1.6, 13.4)], [.75 * k] * 4, "fuse", 6, 3)


def bundle(s, at, R, k=1.0):
    arrows(s, at + V(0, 0, 3.4 * k), R @ turn(0, 0, 0), k)


def bolts(s, at, R, k=1.0):
    """Four heavy bolts bound together."""
    arrows(s, at, R, k, n=5, long=24.0, r=1.9, thick=1.0, tip="blade", feather="flag", shaft="pole", cord="rope")


# --- how they lie

ROUND = [(0, 0, 0), (1, .1, 0), (.45, -.95, 0), (-.6, -.85, 0), (1.5, -.9, 0), (.35, -.15, 1), (-.15, -1.0, 1), (1.0, -.65, 1)]
# (for squat things: on top of five they would hide in the outline)
WIDE = ROUND[:5] + [(-1.05, .05, 0), (0, -.45, 1.4), (1, -.4, 1.4)]
YARD = [(0, 0), (.95, .45), (-.95, .35), (-.5, -.75), (.55, -.70), (1.5, -.45), (.05, 1.0), (-1.45, -.45)]


def pyramid(f, step, high, k=1.0, turned=0, places=ROUND):
    def lay(s, n):
        for i, (x, y, z) in enumerate(places[:n]):
            f(s, V((x - .45) * step, (y + .4) * step, z * high), turn(turned + 47 * i), k)
    return lay


def yard(f, step, k=1.0, turned=-60, each=9):
    """Baskets, bags: all on the ground."""
    def lay(s, n):
        for i, (x, y) in enumerate(YARD[:n]):
            f(s, V(x * step, y * step, 0), turn(turned + each * (i % 3 - 1)), k)
    return lay


def upright(f, k=1.0, step=4.6, lean=5, **more):
    """Poles, stuck into the ground."""
    def lay(s, n):
        for i, (x, y) in enumerate(((0, 0), (1.0, .3), (-1.0, .1), (.35, -1.0), (1.5, -.7), (-.75, -.9), (.6, 1.1), (-1.6, -.5))[:n]):
            a = 40 * i
            f(s, V(x * step, y * step, 0), turn(-8 + 5 * (i % 3), lean * math.cos(a), lean * math.sin(a) - 1), k * (1 - .03 * (i * 5 % 4)), **more)
    return lay


def loose(f, k=1.0, dx=4.0, dy=-3.6):
    """Flat things, one half upon the other."""
    def lay(s, n):
        for i in range(n):
            f(s, V((i % 4 - 1.2) * dx + (i // 4) * 2.4, (1.4 - i % 4) * -dy + (i // 4) * 1.0, .9 * (i % 4) + 2.2 * (i // 4)), turn((0, 14, -10, 22)[i % 4] + 170 * (i // 4)), k)
    return lay


def crossed(f, k=1.0, step=6.4, high=5.4):
    """Bundles in rows, the second layer across."""
    def lay(s, n):
        for i in range(n):
            j, up = (i, 0) if i < 4 else (i - 4, 1)
            if up:
                f(s, V((j - 1.0) * step * .9, 0, high), turn(-52), k)
            else:
                f(s, V(0, (1.2 - j) * step, 0), turn(38), k)
    return lay


# --- how they are carried: s, body

def on_back(f, k=1.0, x=-7.6, z=-8.6, yaw=180):
    def hold(s, b):
        f(s, b.middle + b.C @ V(x, 0, z), b.C @ turn(yaw), k)
    return hold


def over_shoulder(f, k=1.0, back=9.0, tilt=-58, y=-4.6, lift=2.6, **more):
    """Slanting over the right shoulder, its head behind."""
    def hold(s, b):
        R = b.C @ turn(0, tilt)
        f(s, b.middle + b.C @ V(0, y, lift) - R @ V(0, 0, 1) * back * k, R, k, **more)
    return hold


def lengthwise(f, k=1.0, y=-4.4, lift=4.2, tilt=16):
    def hold(s, b):
        f(s, b.middle + b.C @ V(-1.5, y, lift), b.C @ turn(180, tilt), k)
    return hold


# --- how they lie in their picture for a panel: s

def shown(f, R, k=1.0, at=(0, 0, 0), **more):
    return lambda s: f(s, V(*at), R, k, **more)


def tilted(f, length, k=1.0, lean=48, **more):
    """A pole across the picture, from the lower left to the upper right."""
    d = turn(0, lean)
    return lambda s: f(s, d @ V(0, 0, -length * k / 2), d @ turn(-14), k, **more)


def balls(s):
    """A heap of round stones."""
    for i, (x, y, z) in enumerate(((-4.4, 2.2, 0), (0, 3.4, 0), (4.4, 2.0, 0), (-2.4, -1.8, 0), (2.2, -2.0, 0), (0, .6, 3.9))):
        s.blob(V(x, y, z - 2.6), (2.75,) * 3, "round1" if i % 2 else "round2", n=(10, 13), rough=.13, seed=i)


W = dict(
    # ware: (game, pile, on a carrier, his body, picture for a panel, its scale)
    sling=("s3", loose(sling), on_back(hank, 1.0, -6.0, -8.0), MAN, shown(sling, turn(18), at=(0, -1, 0)), 1.75),
    lance=("s3", upright(lance), over_shoulder(lance, .86, 13, long=22.0), MAN, tilted(lance, 26, long=15.0), 1.25),
    net=("s3", pyramid(netting, 12.0, 7.0, .92, places=WIDE), on_back(netting, .9, -7.8, -8.0), WOMAN, shown(netting, turn(10), at=(0, 0, -5)), 1.75),
    standard=("s3", upright(standard, step=6.4, lean=4), over_shoulder(standard, .82, 14, long=24.0), MAN, tilted(standard, 26, lean=30, long=23.0), 1.15),
    pot=("s3", pyramid(firepot, 8.8, 7.4, .92, places=WIDE), on_back(firepot, 1.05, -7.4, -7.6), WOMAN, shown(firepot, turn(10), at=(0, 0, -6), burns=True), 1.9),
    grapes=("s3", yard(grapes, 9.6), on_back(grapes), MAN, shown(grapes, turn(-60), at=(0, 0, -6)), 1.8),
    shots=("s3", None, on_back(shots), MAN, balls, 1.8),
    bolts=("s3", None, lengthwise(bolts, .95), MAN, lambda s: crossed(bolts, .82, 5.0, 4.4)(s, 3), 1.3),
    gems=("s4", yard(gems, 9.0, .84), on_back(gems, .84, -6.8, -8.2), MAN4, shown(gems, turn(-60), at=(0, 0, -6)), 1.5),
    medic=("s4", yard(medic, 10.6, .80, -62, 12), on_back(medic, .82, -6.6, -8.4), MAN4, shown(medic, turn(-80), at=(0, 0, -6), strap=13.0, wide=1.9), 1.5),
    bundle=("s4", crossed(bundle, .92), lengthwise(lambda s, at, R, k: arrows(s, at, R, k), .86), MAN4, shown(lambda s, at, R, k: arrows(s, at, R, k), turn(0, -36), .95), 1.0),
    charge=("s4", pyramid(charge, 9.4, 7.6, .82), on_back(charge, .82, -6.8, -7.6), SLIGHT4, shown(charge, turn(-30), at=(0, 0, -7)), 1.75),
)

HEAPS = dict(bundle=crossed(bundle, .92), charge=pyramid(charge, 10.8, 9.1, 1.08))


def sign(s, n):
    """The geologist's board with n stones on it."""
    R = turn(-68)
    s.rod(V(0, .8, 0), V(0, .8, 15.5), 1.1, "board2", n=8)
    p = lambda x, z: V(0, 0, 10.0) + R @ V(1.2, x, z)
    for i, z in enumerate((-3.1, 0, 3.1)):
        s.box(V(0, 0, 10.0) + R @ V(0, .3 * (i - 1), z), (1.6, 14.6 - .8 * (i % 2), 2.95), "board", R @ turn(0, 0, -5))
    for i, (x, z, m) in enumerate(((((0, 0, "ruby"),)), ((-2.8, .5, "ruby"), (2.8, -.5, "emerald")), ((-3.8, -.9, "ruby"), (0, 1.3, "emerald"), (3.8, -1.1, "sapphire")))[n - 1]):
        # cut stones lying flat on the wood
        o = [(0, 2.7), (1.9, 1.3), (1.9, -1.0), (0, -2.7), (-1.9, -1.0), (-1.9, 1.3)]
        k = (1.0, .92, .82)[n - 1]
        T = R @ turn(-90)
        s.lathe(p(x, z), R @ turn(0, 90), [(2.7 * k, -.4), (2.6 * k, .3), (1.4 * k, 1.5), (.05, 1.6)], m, 6, soft=False)


def mask(b):
    """Trunk and head of the carrier, which hide what is behind."""
    s = Shape()
    from outfits import SHE, tunic
    if b.b["hip"] > 18:
        trunk(s, b, [(-3.0, 4.9, 5.4), (-1.5, 4.8, 5.3)] + SHE, "team")
    else:
        tunic(s, b, "team", low=-4.2)
    r = b.b["head"]
    s.blob(b.head, (r, r * .94, r * 1.05), "team", b.HEAD)
    s.names = ["mask"] * len(s.names)
    return s


def main(out, which, times, parts=""):
    """`parts`: only what has this in its name, as `icon`."""
    import paint
    looks = {**LOOKS, "mask": dict(mask=True, color=(0, 0, 0))}
    CELL = dict(s3=dict(cell=(76, 72), point=(38, 48)), s4=dict(cell=(100, 92), point=(50, 58)))
    HOLD = dict(s3=dict(cell=(76, 72), point=(38, 50)), s4=dict(cell=(108, 92), point=(54, 66)))
    def save(name, got, point):
        body, _, fallen = got
        np.savez_compressed(f"{out}/{name}.npz", body=body, shadow=fallen, point=point)
        print(name, body.shape, flush=True)
    for name in which:
        if name == "sign":
            shapes = []
            for n in (1, 2, 3):
                shapes.append(Shape())
                sign(shapes[-1], n)
            save("sign", paint.sheet(shapes, looks, "s4", f"{out}/sign", times, headings=(0,), **CELL["s4"]), CELL["s4"]["point"])
            continue
        game, pile, hold, body, icon, scale = W[name]
        if pile and parts in "pile":
            shapes = []
            for n in range(1, 9):
                shapes.append(Shape())
                pile(shapes[-1], n)
            save(f"{name}-pile", paint.sheet(shapes, looks, game, f"{out}/{name}", times, headings=(0,), **CELL[game]), CELL[game]["point"])
        if parts in "back":
            s, b = Shape(), Body(body, stand(body, lean=6))
            hold(s, b)
            save(f"{name}-back", paint.sheet([s], looks, game, f"{out}/{name}", times, masks=[mask(b)], **HOLD[game]), HOLD[game]["point"])
        if icon and parts in "icon":
            # the panels of the other game show them
            sizes = [("icon", "s4", 32, scale)] if game == "s3" else [(f"icon{px}", "s3", px, k * scale) for px, k in ((18, .62), (24, .84), (30, 1.06))]
            for tag, manner, px, k in sizes:
                s = Shape()
                icon(s)
                save(f"{name}-{tag}", paint.sheet([s], looks, manner, f"{out}/{name}", times, headings=(0,), cell=(px, px), point=(px // 2, px // 2), scale=k), (px // 2, px // 2))
        # buttons for what the hall of machines makes
        for px, k in ((36, .74), (48, .99), (60, 1.24)) if name in HEAPS and parts in "icon" else ():
            s = Shape()
            HEAPS[name](s, 4)
            at = (px // 2, round(px * .62))
            save(f"{name}-icon{px}", paint.sheet([s], looks, "s3", f"{out}/{name}", times, headings=(0,), cell=(px, px), point=at, scale=k), at)


if __name__ == "__main__":
    a = sys.argv[sys.argv.index("--") + 1:]
    main(a[0], a[1].split(",") if len(a) > 1 and a[1] != "*" else [*W, "sign"], int(a[2]) if len(a) > 2 else 3, *a[3:4])
