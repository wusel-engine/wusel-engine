# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""How the people of `people2.py` who work outside do their work: what they wear, hold and handle, over and behind a figure of
The Settlers II.

    python3 works.py OUT [TRADE...]

The figure comes from the player's own installation; here is only the number of its picture and where its head and hands are. Most
work is done by the plain helper as he stands and waves to us (1752 to 1758): his right arm hangs, is held out or up. Whoever digs is the
planer (253 to 266); his cap is taken away, and in its place comes hair and the hat of the trade.

A sheet has a column for each picture and two rows: what lies over the figure and what lies behind it. Half transparent pixels of the
first row are drawn nowhere: there the game's own picture is left out. OUT/works.json has the numbers of the pictures and how
long each is seen."""
import json
import math
import os
import sys
import numpy as np
from PIL import Image
import people2 as P
from people2 import BARK, BRICK, H, HAIR, IRON, LEATHER, LIANA, NIGHT, ORANGE, OY, PEOPLE, R, SCARLET, SKIN, STEEL, STRAW, WHITE, WOOD, YELLOW, Figure, pick

W, OX = P.W, P.OX = 56, 34                           # there is more to see on the side of his right hand

FRONT, DIGS = len(P.FORWARD), len(P.FORWARD) + 1
P.FORWARD += [(0, 1), (.88, .47)]                    # he looks at us; he looks to the right
# The helper: head, right hand (on our left), other hand. The trunk is always in the same place.
DOWN, LOW, ASIDE, UP, OVER = 1752, 1753, 1754, 1755, 1756
HELPER = {DOWN: ((0, -16), (-6.5, -5)), LOW: ((0, -16), (-7.5, -7)), ASIDE: ((1, -16), (-8.5, -11.5)), UP: ((1, -16), (-7.5, -17)), OVER: ((1, -16), (-4.5, -17))}
OTHER = (5.5, -5)
# The planer: the eyes, where the iron of his spade begins and ends.
PLANER = {253: ((3, -16), (5, -3), (10, -1)), 254: ((3, -17), (3.4, -4), (8, -2)), 255: ((3, -16), (-1, -5), (0, -1)), 256: ((3, -15), (-3, -5), (-2, -1)),
          257: ((3, -15), (-2, -3), (-1, 0)), 258: ((3, -14), (-1.6, -2), (-.6, 0)), 259: ((3, -16), (2, -3), (6, -1)), 260: ((3, -16), (7.6, -6), (12, -6)),
          261: ((2, -16), (9, -8), (13, -10)), 262: ((2, -16), (6, -11), (7, -14)), 263: ((2, -16), (6, -11), (7, -14)), 264: ((2, -16), (9, -8), (13, -10)),
          265: ((3, -17), (3.4, -4), (8, -2)), 266: ((3, -17), (4, -2), (9, 0))}
LEAVES = R["leaf"]
SEA = R["water"]
OAK = R["wood"]


class Pose(Figure):
    """One picture of a work. Places are pixels to the right of and below the point he stands on."""

    def __init__(self, picture, n, of):
        super().__init__(0, 0)
        self.picture, self.n, self.of = picture, n, of
        self.way = FRONT if picture in HELPER else DIGS
        self.gone = np.zeros((H, W), bool)
        if picture in HELPER:
            head, hand = HELPER[picture]
            self.at = dict(head=head, trunk=(0, -9), hand=hand, other=OTHER, ground=(0, 0))
        else:
            (x, y), self.neck, self.tip = PLANER[picture]
            self.at = dict(head=(x - 1.6, y + .2), trunk=(-1, -9.5), hand=(3, -7), other=(-4, -8), ground=(0, 0))
            self.rub(x - 8, -30, x + 5, y - 1)       # his cap; what is left of it lies under the hair
            self.ball("head", (-.5, 0, .7), (3.2, 3, 2.6), HAIR, .05, keep=lambda f, r, u: (u > .9) | (f < -1.2), behind=0)

    def out(self):
        return -1

    def back(self):
        return 1

    def rub(self, x0, y0, x1, y1):
        """The game's picture is not drawn from one corner to the other."""
        for y in range(max(0, math.floor(y0) + OY), min(H, math.floor(y1) + OY + 1)):
            for x in range(max(0, math.floor(x0) + OX), min(W, math.floor(x1) + OX + 1)):
                self.gone[y, x] = True

    def px(self, x, y, rgb, depth=12.0, layer=0):
        self.put(layer, OX + x + .01, OY + y + .01, rgb, depth)

    def streak(self, x0, y0, x1, y1, ramp, depth=12.0, layer=0):
        """A thin line in the picture, light at its upper end."""
        n = max(1, math.ceil(max(abs(x1 - x0), abs(y1 - y0))))
        for i in range(n + 1):
            t = i / n
            self.px(round(x0 + (x1 - x0) * t), round(y0 + (y1 - y0) * t), pick(ramp, len(ramp) * (.8 - .5 * t) + (i % 3 == 0) * .4), depth, layer)

    def stamp(self, x, y, rows, colours, depth=12.0, layer=0):
        """A small thing; `x`, `y` is the middle of its lowest row."""
        for j, row in enumerate(rows):
            for i, c in enumerate(row):
                if c != ".":
                    self.px(round(x) + i - len(row) // 2, round(y) + j - len(rows) + 1, colours[c], depth, layer)

    def fist(self, on="hand"):
        x, y = self.at[on]
        self.px(math.floor(x), math.floor(y), SKIN[2], 14), self.px(math.floor(x) + 1, math.floor(y), SKIN[1], 14)

    def standing_basket(self, x, load=None, y=-1, size=1.0):
        """Set down on the ground beside him."""
        self.at["basket"] = (x, y)
        weave = lambda f, r, u: np.where((np.floor(u) + np.floor((f + r) * .8)) % 2 > 0, .13, -.13)
        self.ball("basket", (0, 0, 2.4), (3 * size, 3.4 * size, 4.4 * size), STRAW, .05, keep=lambda f, r, u: u < 1.6, look=weave, behind=0)
        for n in range(16 if load else 0):
            a, d = 2 * math.pi * n / 16 * 2.6, (n % 4 + .6) / 4.2
            self.dot("basket", (math.cos(a) * d * 2.2 * size, math.sin(a) * d * 2.7 * size, 3.8 + (1 - d) * 1.4), load[n % len(load)], behind=0, near=1.4)

    # ---- in place of the spade's iron
    def bare_shaft(self, reach=1.0):
        """Takes the iron away; the shaft goes on to where it began."""
        (a, b), (c, d) = self.neck, self.tip
        self.rub(min(a, c) - (1 if d > b + 1 else 0), min(b, d) - 1, max(a, c) + 2, min(1, max(b, d) + 1))
        for x, y0 in {255: ((1, -4), (2, -4)), 256: ((-4, -4), (-3, -4)), 257: ((-4, -2), (-3, -2)), 258: ((-4, -2), (-3, -1))}.get(self.picture, ()):
            for y in range(y0, 1):                   # the leg that was behind it
                if self.gone[y + OY, x + OX]:
                    self.px(x, y, SKIN[1 + (x in (1, -4))], -50)
        if 255 <= self.picture <= 258:
            for x in (-5, -4, -3, -2, 1, 2, 3):
                if self.gone[OY, x + OX]:
                    self.px(x, 0, SKIN[1], -50)
        v = np.array([c - a, d - b]) / (math.hypot(c - a, d - b) + 1e-9)
        return v, np.array([a, b]) + v * reach

    def hoe(self):
        v, end = self.bare_shaft(3)
        start = np.array(self.neck) - v * 1.5
        self.streak(*start, end[0], min(0, end[1]), BRICK[2:4])
        side = np.array([-v[1], v[0]]) if v[0] * v[0] > .3 else np.array([1, 0])
        for n in range(4):
            q = end + side * n
            self.px(q[0], min(0, q[1]), STEEL[6 - n]), self.px(q[0] + v[0], min(0, q[1] + v[1]), STEEL[3 - (n > 1)])

    def fork(self):
        v, end = self.bare_shaft(1)
        start = np.array(self.neck) - v * 1.5
        self.streak(*start, end[0], min(0, end[1]), BRICK[2:4])
        v = v / max(abs(v))
        side = np.array([0, 1]) if abs(v[0]) > abs(v[1]) else np.array([1, 0])
        for k in (-2, 0, 2):                         # three prongs with grass between them
            for n in range(1, 5):
                q = np.round(end + v * n) + side * k
                if q[1] <= 1:
                    self.px(*q, STEEL[6 if n < 4 else 5] if k <= 0 else STEEL[4])
        for k in range(-2, 3):
            q = np.round(end) + side * k
            self.px(q[0], min(1, q[1]), IRON[3 - (k > 0)])

    def clods(self, ramp):
        """What flies from the spade and what lies there."""
        for i, (x, y) in enumerate({259: ((5, -3), (7, -2)), 260: ((9, -8), (11, -8), (10, -7), (12, -3), (9, -3)), 261: ((11, -11), (12, -12), (10, -11), (13, -5), (11, -3)),
                                    262: ((8, -15), (6, -15), (12, -2), (14, -4)), 263: ((-4, -17), (-6, -18), (-7, -16)), 264: ((-8, -15), (-10, -13), (-9, -16))}.get(self.picture, ())):
            self.px(x, y, ramp[2 + (i + x) % 3]), self.px(x + 1, y, ramp[1])

    def heap(self, x, ramp, wide=4.6, high=3.4):
        self.at["heap"] = (x, 0)
        lumps = lambda f, r, u: np.where((np.floor(r * .9 + 9) * 5 + np.floor(u * 1.1) * 3 + np.floor(f)) % 4 < 1.5, -.2, .06)
        self.ball("heap", (0, 0, 0), (2.6, wide, high), ramp, -.02, keep=lambda f, r, u: u > 0, look=lumps, behind=0)


# ---- the works: a list of pictures and what is drawn with each of them
WORKS = {}


def work(trade, animation, pictures, program="", ms=125):
    """`ms`: how long each picture is seen; Widelands sows for a second, and lets a hare go in two."""
    def note(paint):
        WORKS[trade, animation, program] = tuple(pictures), paint, ms
        return paint
    return note


SPADE = range(253, 267)


@work("claydigger", "dig", SPADE, ms=100)
def dig_clay(f):
    f.heap(-12, BRICK[1:6]), f.clods(BRICK[1:])


@work("reed_farmer", "dig", SPADE, ms=100)
def dig_reed(f):
    bundle(f, -10)


@work("berry_farmer", "dig", SPADE, ms=100)
def dig_berries(f):
    seedling(f, -10, 0)


@work("cocoa_farmer", "dig", SPADE, ms=100)
def dig_cocoa(f):
    seedling(f, -10, 0, pods=True)


@work("cassava_farmer", "dig", SPADE, ms=100)
def dig_cassava(f):
    f.hoe(), f.standing_basket(-11, CASSAVA)


@work("blackroot_farmer", "harvesting", SPADE, ms=100)
def dig_blackroot(f):
    f.fork(), f.clods(NIGHT), f.standing_basket(-11, BLACKROOT)


CASSAVA = [(159, 99, 71), (183, 131, 99), (111, 47, 31), (207, 163, 127)]
BLACKROOT = [(35, 39, 35), (71, 75, 83), (95, 67, 119), (0, 0, 0)]
COCOA = [(219, 127, 43), (243, 235, 111), (195, 35, 35), (187, 99, 19)]


def bundle(f, x, y=0, high=14):
    """Cut reed that stands beside him or lies in his arm."""
    for n in range(7):
        lean = (n - 3) * .5
        f.streak(x + (n - 3) * .7 + lean, y - high + n * 5 % 3, x + (n - 3) * .6, y, (R["grass"][2:6] if n % 3 else STRAW[2:6]), 11 + n % 2)
    for dx in (-2, -1, 0, 1, 2):
        f.px(x + dx, y - high // 2, LEATHER[2 if dx < 1 else 0], 13.5)


def seedling(f, x, y, pods=False):
    """A young bush with its ball of earth."""
    f.stamp(x, y, ("..aB...", ".aBbca.", "aBrbcbc", ".bBbbrc", "..bccc.", "...e...", "..eEd..", "..Edd.."),
            dict(a=LEAVES[5], B=LEAVES[4], b=LEAVES[3], c=LEAVES[1], r=COCOA[0] if pods else SCARLET[2], e=OAK[2], E=BARK[3], d=BARK[1]))


SWING = (ASIDE, ASIDE, LOW, DOWN, DOWN, LOW, ASIDE, ASIDE)


def cut_reed(f):
    """A sickle goes round to his feet, reed falls over."""
    x, y = f.at["hand"]
    a = math.radians({ASIDE: 172, LOW: 205, DOWN: 212}[f.picture] - (f.n in (1, 4)) * 10)         # where its handle points
    x, y = math.floor(x), math.floor(y)
    f.streak(x, y, x + math.cos(a) * 2, y - math.sin(a) * 2, WOOD)
    mx, my = x + math.cos(a) * 5.4, y - math.sin(a) * 5.4                                          # the middle of the bow
    for n in range(9):
        b = a + math.pi - .2 - n * .42
        f.px(round(mx + math.cos(b) * 2.9), round(my - math.sin(b) * 2.9), STEEL[(3, 4, 5, 6, 6, 6, 5, 4, 3)[n]], 13)
    f.fist()
    fall = (f.n + 6) % 8
    for k in range(4):                               # the stalks before him
        lean = max(0, fall - 3 - k * .4) * 2.0 if fall < 7 else 0
        if fall < 7 or k % 2:
            f.streak(-13 - k * 1.6 - lean, -9 + lean * .8 + k % 2, -12 - k * 1.4, 0, R["grass"][1:6] if k % 2 else STRAW[2:7], 10)


@work("reed_farmer", "harvesting", SWING)
def reed_harvest(f):
    bundle(f, 8), cut_reed(f)


@work("gardener", "harvest", SWING)
def garden_harvest(f):
    bundle(f, 9), cut_reed(f)


def sow(f, seeds, shoot=False):
    """From a bag before him; `seeds`: the colours."""
    f.ball("other", (.6, -.2, .8), (2, 2.6, 2.8), LEATHER, .1, keep=lambda a, r, u: u < 1.4, behind=0)
    for n in range(4):
        f.px(4 + n, -7, seeds[n % len(seeds)], 13)
    for dx, dy in ((3, -9), (2, -10), (1, -11), (0, -12)):        # its strap
        f.px(dx, dy, LEATHER[1], 11)
    x, y = f.at["hand"]
    for k in range(13):
        t = f.n - 1.4 - k * .27
        if 0 < t < 5.4:                              # they fly from his hand in a curve
            sx, sy = -9.5 - t * (1.1 + k * 5 % 7 * .36), -11.5 - t * 1.2 + t * t * (.55 + k * 3 % 5 * .07)
            f.px(round(sx), round(min(sy, 1 - k % 3)), seeds[k % len(seeds)])
    f.fist()


SOWS = (DOWN, LOW, ASIDE, ASIDE, ASIDE, LOW, LOW, DOWN)


@work("reed_farmer", "planting", SOWS)
def reed_plant(f):
    sow(f, [STRAW[7], STRAW[5], R["grass"][5]])


@work("blackroot_farmer", "planting", SOWS)
def blackroot_plant(f):
    sow(f, [NIGHT[1], P.PURPLE[2], NIGHT[3]])


@work("gardener", "plant", (LOW, LOW, ASIDE, ASIDE, ASIDE, ASIDE, LOW, LOW), ms=150)
def garden_plant(f):
    """He draws a rake towards him."""
    x, y = f.at["hand"]
    far = (0, 1, 3, 4.5, 5, 4, 2.5, 1)[f.n]
    hx = -10 - far
    f.streak(x + 3, y - 7 + far * .4, hx, -1, WOOD)
    for r in range(-2, 4):
        f.px(hx + r * .9, -1 + (r > 0), IRON[4]), r % 2 or f.px(hx + r * .9, (r > 0), IRON[2])
    for k in range(5):                               # the ground it has gone over
        f.px(-16 + k * 1.7, 1 - k % 2, BARK[1 + k % 3], 5)
    f.fist()
    for k, dx in enumerate((8, 11)):                 # reed that has grown a little
        f.streak(dx, 0, dx - 1, -5 - k, R["grass"][2:6]), f.streak(dx + 1, 0, dx + 2, -4 - k, R["grass"][1:5])


@work("berry_farmer", "planting", (ASIDE, ASIDE, LOW, LOW, DOWN, DOWN, LOW, ASIDE))
def berry_plant(f):
    x, y = f.at["hand"]
    seedling(f, -10, (y + 7, y + 7, -3, -1, 0, 0, 0, 0)[f.n])
    f.fist()


@work("berry_farmer", "water", (LOW, LOW, ASIDE, ASIDE, ASIDE, ASIDE, LOW, LOW))
def berry_water(f):
    x, y = f.at["hand"]
    pour = f.picture == ASIDE
    f.stamp(x - (2 if pour else 1), y + 5, ("..hhh..", ".h...h.", "s.TTTtk", "Ss.Tttk", ".SsTttk", "..STttk", "...ttkk") if not pour else
            ("..hhhh.", ".h..TTk", "..TTTtk", ".STTttk", "SsTttkk", "s.ttk..", "...k..."),
            dict(h=IRON[3], T=STEEL[5], t=STEEL[3], k=STEEL[1], S=STEEL[6], s=STEEL[4]))
    seedling(f, -14, 0)
    for k in range(9 if pour else 3):
        t = (k * .37 + f.n * .29) % 1
        f.px(round(x - 5 - t * 2.6 - k % 3), round(y + 3 + t * t * 7), SEA[5 + k % 3], 13)
    f.fist()


@work("cassava_farmer", "planting_harvesting", (OVER, OVER, UP, ASIDE, LOW, LOW, LOW, UP))
def cassava_work(f):
    """The hoe comes down and brings roots up."""
    x, y = f.at["hand"]
    a = {0: 70, 1: 80, 2: 115, 3: 170, 4: 217, 5: 220, 6: 214, 7: 120}[f.n]
    c, s = math.cos(math.radians(a)), -math.sin(math.radians(a))
    f.streak(x - c * 4, y - s * 4, x + c * 9, y + s * 9, WOOD)
    for n in range(4):                               # its iron stands across
        f.px(round(x + c * 9 + s * n), round(y + s * 9 - c * n), STEEL[6 - n]), f.px(round(x + c * 8 + s * n), round(y + s * 8 - c * n), STEEL[3])
    f.fist()
    if 4 <= f.n <= 6:
        for k in range(5):
            f.px(-15 - k + f.n % 2, -1 - (k * 2 + f.n) % 4, BARK[1 + k % 3])
    f.stamp(-17, 1, (".aB..b", "aBbabc", "..bCc.", ".rR.Rr") if f.n > 4 else ("aB..b.", "BbabcB", ".cbCb.", "..cc.."),
            dict(a=LEAVES[5], B=LEAVES[4], b=LEAVES[3], c=LEAVES[1], C=LEAVES[2], r=CASSAVA[0], R=CASSAVA[3]), 9)
    f.standing_basket(11, CASSAVA)


@work("cocoa_farmer", "planting_harvesting", (UP, UP, OVER, OVER, UP, UP, OVER, OVER))
def cocoa_work(f):
    """A knife on a pole cuts pods from above him."""
    x, y = f.at["hand"]
    top = (-11 + (f.picture == OVER) * 2, -27 - f.n % 2)
    f.streak(*top, x + 1.6, y + 10, WOOD)
    for dx, dy, c in ((0, -1, 5), (-1, -2, 6), (-2, -2, 6), (-3, -1, 5), (-3, 0, 3), (-1, -1, 3), (-2, -1, 2)):
        f.px(top[0] + dx, top[1] + dy, STEEL[c], 13)
    f.fist()
    fall = (f.n - 2) * 5.2                           # a pod
    if fall >= 0:
        f.stamp(-14, min(0, -24 + fall), ("oy", "Oo", "ro"), dict(o=COCOA[0], y=COCOA[1], O=COCOA[3], r=COCOA[2]))
    f.stamp(-13, 0, ("oy.", "roO"), dict(o=COCOA[0], y=COCOA[1], O=COCOA[3], r=COCOA[2]), 8)
    f.standing_basket(11, COCOA)


@work("blackroot_farmer", "gathering", (LOW, DOWN, LOW, ASIDE, ASIDE, ASIDE, LOW, LOW), ms=150)
def blackroot_gather(f):
    """What he has dug out goes into the basket."""
    f.standing_basket(-11, BLACKROOT)
    x, y = f.at["hand"]
    if 1 <= f.n <= 5:
        drop = max(0, f.n - 4) * 3.4
        f.stamp(-10 if drop else x - 1, y + 4 + drop, ("g.g", "PkP", "kpk", ".k.", ".k."), dict(k=NIGHT[1], p=NIGHT[3], P=P.PURPLE[2], g=LEAVES[4]), 13 if drop < 5 else 7)
    f.fist()
    f.streak(9, -14, 8, 0, WOOD)                     # the fork stands in the ground
    for k in (-2, 0, 2):
        f.streak(9 + k, -18, 9 + k, -15, STEEL[3:])
    f.streak(7, -15, 11, -15, IRON[2:])


@work("fruit_collector", "gather", (ASIDE, UP, UP, ASIDE, LOW, DOWN, DOWN, LOW), ms=150)
def fruit_gather(f):
    x, y = f.at["hand"]
    ripe = ((195, 35, 35), (251, 159, 75), (115, 183, 63), (243, 235, 111), (195, 35, 35), (147, 27, 27))
    f.ball("other", (0, -.6, -1), (2.8, 3, 2.8), STRAW, .05, keep=lambda a, r, u: u < .6, behind=0)
    for n, rgb in enumerate(ripe):
        f.dot("other", (math.cos(n * 2.2) * 1.7, -.6 + math.sin(n * 2.2) * 1.9, 0), rgb, behind=0, near=2)
    if 2 <= f.n <= 5:
        f.stamp(x, y - 1, (".g.", "oOr", "rRd"), dict(g=LEAVES[4], o=ripe[1], O=ORANGE[4], r=ripe[4], R=SCARLET[3], d=ripe[5]))
    f.fist()


@work("liana_cutter", "work", (OVER, OVER, UP, ASIDE, ASIDE, UP, OVER, OVER))
def liana_work(f):
    """Lianas hang down from the tree; one falls."""
    for k, x in enumerate((-17, -14, -11)):
        fall = max(0, f.n - 3) * 4 if k == 1 else 0
        for y in range(-31 + fall, min(1, -7 + k * 2 + fall)):
            if k != 1 or f.n < 3 or y > -14 + fall or y < -17:
                bend = round(math.sin(y * .45 + k * 2) * 1.1)
                f.px(x + bend, y, LIANA[1 + (y // 2 + k) % 3], 9), y % 5 == k and f.px(x + bend + (1 if y % 2 else -1), y, LEAVES[4], 9)
    x, y = f.at["hand"]
    a = {0: 60, 1: 75, 2: 120, 3: 178, 4: 190, 5: 130, 6: 80, 7: 62}[f.n]
    c, s = math.cos(math.radians(a)), -math.sin(math.radians(a))
    for n in range(1, 9):
        f.px(round(x + c * n), round(y + s * n), WOOD[2] if n < 2 else STEEL[6], 13)
        n > 2 and f.px(round(x + c * n - s * 1.0), round(y + s * n + c * 1.0), STEEL[3 if n < 8 else 5], 12.5)
    f.fist()


WILLOW = [(67, 47, 15), (91, 67, 31), (119, 91, 51), (143, 115, 75)]


@work("diker", "work", (OVER, OVER, UP, ASIDE, ASIDE, ASIDE, UP, OVER), ms=150)
def diker_work(f):
    """He drives stakes into the ground; branches are woven between them."""
    hit = f.n in (3, 4)
    for k, x in enumerate((-19, -15, -11, -23)):
        top = -11 + (k == 1) * ((1 if f.n > 3 else 0) - (0 if f.n > 2 else 1)) + (k != 1) * 2
        for y in range(top, 1):
            f.px(x, y, OAK[5] if y == top else OAK[3], 10), f.px(x + 1, y, OAK[4] if y == top else OAK[1], 10)
    for x in range(-24, -6):                         # each branch goes before one stake and behind the next
        for k in range(3):
            y = round(-1.5 - k * 1.9 + math.sin(x * .8 + k * 3) * .5)
            before = ((x + 1) // 4 + k) % 2
            f.px(x, y, WILLOW[3 - (x + k) % 4 // 2 - (not before)], 9 + before * 2), f.px(x, y + 1, WILLOW[0], 8 + before * 2)
    x, y = f.at["hand"]
    a = {0: 55, 1: 65, 2: 115, 3: 172, 4: 172, 5: 160, 6: 110, 7: 60}[f.n]
    c, s = math.cos(math.radians(a)), -math.sin(math.radians(a))
    f.streak(x - c * 2, y - s * 2, x + c * 6, y + s * 6, BRICK[2:5])
    for u in np.arange(-3, 3.01, .5):                # its head stands across the handle
        for v in np.arange(-1.6, 1.61, .4):
            q = x + c * (6.6 + v) - s * u, y + s * (6.6 + v) + c * u
            f.px(round(q[0]), round(q[1]), OAK[max(1, min(7, round(4.5 - (q[0] - x - c * 6.6) * .6 - (q[1] - y - s * 6.6) * .8)))], 13)
    f.fist()
    if hit:
        for dx, dy in ((-19, -14), (-11, -14), (-20, -11)):
            f.px(dx, dy, OAK[6])


HARE = (".h.g...", ".ahg...", ".ahg...", "ahhh...", "hehhg..", "phhhg..", ".wwhhg.", ".whhhhg", ".whahhg", ".wwhhgW", "..ggdd.")
RUN = ("..hg......", "..ahg.....", ".hhhhhhg..", "hehhahhhgW", "phhhhhhhg.", ".wwh..hhg.", "ww.....ggd")
FUR = dict(h=BRICK[4], a=BRICK[6], g=BRICK[2], d=BRICK[1], p=P.RED[5], w=WHITE[1], W=WHITE[4], e=NIGHT[0])


def staff_beside(f):
    f.streak(7, -17, 6, 0, WOOD)
    f.px(6, -6, SKIN[2], 14), f.px(7, -6, SKIN[1], 14)


def hold_hare(f, down):
    """He holds it out and sets it down."""
    x, y = f.at["hand"]
    f.stamp(-11, min(0, y + 6 + down), HARE, FUR, 11)
    if down < 3:
        f.fist()


@work("gamekeeper", "releasein", (ASIDE, ASIDE, ASIDE, LOW, LOW, DOWN, DOWN, DOWN), ms=250)
def hare_out(f):
    staff_beside(f), hold_hare(f, (0, 0, 0, 0, 1, 2, 5, 5)[f.n])


@work("gamekeeper", "releaseout", (UP, OVER, UP, OVER, UP, OVER, ASIDE, LOW), ms=250)
def hare_off(f):
    staff_beside(f)
    hop(f, f.n)


def hop(f, n):
    if n < 6:
        f.stamp(-12 - n * 4, -(0, 3, 4, 2, 0, 3)[n], RUN, FUR, 11)


@work("wilderness_keeper", "release", (ASIDE, ASIDE, ASIDE, LOW, LOW, DOWN, DOWN, DOWN, UP, OVER, UP, OVER, UP, OVER, ASIDE, LOW), "release_game", ms=262)
def wild_out(f):
    hold_hare(f, (0, 0, 0, 0, 1, 2, 5, 5)[f.n]) if f.n < 8 else hop(f, f.n - 8)


FISH = (("..SS..f", ".SeSsSf", "SSssWsf", ".wWw..f"), (".SS.", "SeSs", "SsSW", ".sWw", ".sw.", "ff.f"))
SCALES = dict(S=STEEL[6], s=STEEL[3], e=NIGHT[0], w=WHITE[1], W=WHITE[4], f=STEEL[2])


def splash(f, x, big):
    for k in range(-3, 4):
        f.px(x + k * 1.4, 0 - (k % 2) * (1 + big) * .8, SEA[5 + (k + f.n) % 3], 10), f.px(x + k * 1.4, 1, SEA[4], 9)


def leap(f, t, x, y):
    """A fish on its way into the water: `t` from 0 to 1."""
    if t < 1:
        f.stamp(x - t * 7, y + 2 - 8 * t + (8 - y) * t * t, FISH[t > .55], SCALES, 13)
    else:
        splash(f, x - 7, 1)


@work("wilderness_keeper", "release", (LOW, ASIDE, ASIDE, ASIDE, ASIDE, LOW, DOWN, DOWN), "breed_fish")
def wild_fish(f):
    x, y = f.at["hand"]
    leap(f, max(0, f.n - 1) / 4, x - 2, y)
    f.fist()


@work("fishbreeder", "freeing", (LOW, LOW, ASIDE, ASIDE, ASIDE, ASIDE, ASIDE, LOW))
def fish_free(f):
    """He empties his tub into the water."""
    x, y = f.at["hand"]
    tip = f.picture == ASIDE
    f.stamp(x - 1, y + (4 if tip else 5), ("....hb.", "..hbbtd", "hWbtbtd", "wEbbtbd", ".wbtbd.", "..bdd..") if tip else ("..S.S..", "hwSEsWh", "bbtbtbd", "htbtbtd", ".btbtd.", ".hbtbd."),
            dict(S=STEEL[5], s=STEEL[3], E=SEA[6], w=SEA[5], W=SEA[6], h=OAK[5], b=OAK[4], t=OAK[3], d=OAK[1]))
    if tip:
        for k in range(12):
            t = (k * .31 + f.n * .23) % 1
            f.px(round(x - 5 - t * 3 - k % 2), round(y + 2 + t * t * 9), SEA[4 + k % 4], 11)
        splash(f, -16, f.n % 2)
        leap(f, (f.n - 2) / 4, x - 3, y + 1)
    f.fist()


@work("beekeeper", "beeswarm", (LOW, LOW, LOW, LOW, ASIDE, ASIDE, ASIDE, ASIDE, LOW, LOW, LOW, LOW), ms=100)
def bees(f):
    """They come home to the hive he holds out."""
    x, y = f.at["hand"]
    f.at["hive"] = (x - 2.5, y + .6)
    f.ball("hive", (0, 0, 0), (3, 3.2, 4), STRAW[1:7], .08, keep=lambda a, r, u: u > -2.4, look=lambda a, r, u: np.where(np.floor(u + .5) % 2 == 0, .12, -.12), hollow=False, behind=0)
    hx, hy = round(x - 2.5), round(y + 1)
    f.px(hx, hy, NIGHT[1], 14), f.px(hx - 1, hy, NIGHT[1], 14)
    for k in range(7):
        t = (k / 7 + f.n / 12) % 1
        r = 3 + 8 * abs(math.sin(math.pi * t))
        a = t * 2 * math.pi + k * 1.3
        bx, by = round(hx - 2 + math.cos(a) * r), round(hy - 1 + math.sin(a) * r * .8)
        if by < 1:
            f.px(bx, by, YELLOW[2], 15), f.px(bx + 1, by, NIGHT[1], 15), (k + f.n) % 2 and f.px(bx, by - 1, WHITE[4], 15)
    f.fist()


def sheet(trade, pictures, paint):
    out = np.zeros((2 * H, len(pictures) * W, 4), np.uint8)
    for n, picture in enumerate(pictures):
        f = Pose(picture, n, len(pictures))
        PEOPLE[trade](f, False), paint(f)
        over = f.cells[0]
        over[f.gone & (over[..., 3] == 0)] = (0, 0, 0, 128)
        out[:H, n * W:(n + 1) * W], out[H:, n * W:(n + 1) * W] = over, f.cells[1]
    return Image.fromarray(out)


def name_of(trade, animation, program):
    return "-".join(filter(None, ("work", trade, animation, program)))


if __name__ == "__main__":
    os.makedirs(sys.argv[1], exist_ok=True)
    for (trade, animation, program), (pictures, paint, _) in WORKS.items():
        if len(sys.argv) < 3 or trade in sys.argv[2:]:
            sheet(trade, pictures, paint).save(os.path.join(sys.argv[1], name_of(trade, animation, program) + ".png"), optimize=True)
            print(name_of(trade, animation, program))
    with open(os.path.join(sys.argv[1], "works.json"), "w") as file:
        json.dump([[*key, list(pictures), ms] for key, (pictures, _, ms) in WORKS.items()], file)
