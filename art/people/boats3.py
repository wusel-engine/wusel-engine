# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The carriers in their boats on the waterways of The Settlers II, for the four peoples of The Settlers III.

    blender -b --python boats3.py -- OUT PEOPLE[,PEOPLE] ACT[,ACT] [draft]      acts: walk (frame 0 rests), over

Everything as in `boats.py`, whose hulls and rowers these are, too: each people has its own boat, dress and way to row."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import boats
import outfits
from boats import G, bench, hull, paddling, pushing, ribs, two_oars
from cart import C, WOOD
from outfits import *

LOOKS3 = {**BASE, **WOOD, **dict(
    # Romans: orange pine under a red rail; Egyptians: bundles of reed; Asians: grey planks with dark red; Amazons: a hollowed trunk with a float
    r1=C(236, 126, 48, vary=.42, grain=G, bump=.8), r2=C(196, 88, 34, vary=.42, grain=G, bump=.8), r3=C(128, 58, 28, vary=.4, grain=G),
    reed=C(250, 196, 74, vary=.42, grain=(.10, 1.5, 1.5), bump=1), reed2=C(206, 142, 44, vary=.42, grain=(.10, 1.5, 1.5), bump=1), tie=C(150, 48, 26, vary=.25), blue3=C(40, 66, 196, vary=.2),
    g1=C(196, 172, 128, vary=.35, grain=G, bump=.8), g2=C(150, 124, 88, vary=.4, grain=G, bump=.8), lacquer=C(140, 40, 34, vary=.3), straw2=C(244, 194, 84, vary=.2, grain=(1.2, .3, 1.2)), lantern=C(240, 70, 30, vary=.15, glow=.25),
    b1=C(172, 88, 44, vary=.45, grain=G, bump=1), b2=C(110, 48, 32, vary=.45, grain=G, bump=1), b3=C(224, 146, 58, vary=.35, grain=G, bump=.8), leaf=C(62, 146, 46, vary=.3), leaf2=C(36, 102, 36, vary=.3),
    foam=C(226, 240, 246, vary=.1, glow=.2), bronze=C(246, 184, 48, shine=.55, rough=.3, vary=.15), red=C(204, 36, 24, vary=.2), white=C(246, 240, 226, vary=.12),
    wet=C(220, 160, 84, vary=.25), inside=C(108, 62, 36, vary=.3, grain=G))}


def dress_roman(s, b):
    outfits.roman(s, b)
    belt(s, b, "strap", .08, .6, 1.2, None)


def dress_egyptian(s, b):
    egyptian(s, b, belt=("blue", "red"))


def dress_asian(s, b):
    asian(s, b, bare=False, knot=False)
    ring(s, b, .08, 5.7, 6.2, .7, 1.3, "leather")
    straw_hat(s, b, "straw2", "team")


def dress_amazon(s, b):
    amazon(s, b, low=-2.0, cuffs="leather")
    headband(s, b, "leather", .44, 1.2, .8, knot=False)


# she sits on her heels: as long above the belt as she is, her legs only as long as there is room for them
KNEELING = {**WOMAN, "hip": 14.8, "thigh": 6.9, "shin": 6.5, "spine": 11.4, "upper": 5.8, "lower": 5.6}
boats.DRESS.update({"3roman": dress_roman, "3egyptian": dress_egyptian, "3asian": dress_asian, "3amazon": dress_amazon})
boats.BODY.update({"3roman": MAN, "3egyptian": MAN, "3asian": MAN, "3amazon": KNEELING})


def rope(s, at, x, mat, out=.5, wide=.8):
    """A band around the hull."""
    w, h = at(x)
    for e in (1, -1):
        s.tube([V(x, e * w * .5, -.2), V(x, e * (w * .86 + out), h * .35), V(x, e * (w + out), h * .72), V(x, e * (w - .2), h + .6)], [(wide, .45)] * 4, mat, 7, 2, side=V(1, 0, 0))


def roman3(s, t, hull_=True, man=True):
    """A stout boat of orange pine, a red rail, a spur at the bow, the stern bent forward like a feather."""
    at = SHAPES["roman"](s if hull_ else Shape())
    if hull_:
        for x in (-12, 2):
            bench(s, at, x, "r1")
        ribs(s, at, (-18, -6, 9, 18), "r3")
        for k, m in ((0, "red"), (1.7, "white"), (3.4, "red")):     # three feathers
            s.tube([V(-23.4 - k * .2, 0, 8), V(-27.0 + k * .1, 0, 13.6 - k * .3), V(-26.4 + k * .7, 0, 19.6 - k * .7), V(-22.0 + k * .9, 0, 22.4 - k * 1.2)], [(1.4, .8), (1.3, .8), (1.2, .7), (.5, .3)], m, 9, 4)
        s.tube([V(23, 0, 3.0), V(28.6, 0, 1.8), V(31.6, 0, 2.2)], (1.6, 1.3, .6), "bronze", 9, 2)
        s.tube([V(24, 0, 7.4), V(27.6, 0, 10.4), V(28.0, 0, 13.6)], (1.4, 1.2, .9), "red", 9, 3)
        for x in (-15, -4.5, 13):                                   # white discs on the side
            w, h = at(x)
            for e in (1, -1):
                s.lathe(V(x, e * (w + .1), h - 2.9), turn(0, 0, -90 * e), [(.1, .9), (1.5, .7), (1.8, 0), (.1, -.2)], "white", 12)
    if man:
        two_oars(s, "3roman", at, t, 2.0, 5.8, ("wet", "white", "r3"), only=not hull_)


def egyptian3(s, t, hull_=True, man=True):
    """A boat of reed tied in bundles, both ends curl up and end in open flowers; its man stands and pushes a long oar."""
    at = SHAPES["egyptian"](s if hull_ else Shape())
    if hull_:
        for e in (1, -1):                                           # the thick bundles that are the rail
            u = np.linspace(-22, 22, 9)
            s.tube([V(x, e * (at(x)[0] - .2), at(x)[1] + .3) for x in u], [1.7] * 9, "reed", 10, 2)
        for x in (-19, -13, -7, 0, 7, 13, 19):
            rope(s, at, x, "tie", 1.1, .6)
        s.tube([V(-21, 0, 6.4), V(-26, 0, 9.4), V(-29.6, 0, 15), V(-28.4, 0, 21), V(-23.6, 0, 23.0)], (3.0, 2.6, 2.0, 1.7, 1.9), "reed", 11, 4)
        s.tube([V(21, 0, 6.4), V(26, 0, 9.0), V(29.6, 0, 14), V(30.6, 0, 19.4)], (3.0, 2.5, 1.9, 1.7), "reed", 11, 4)
        for p, d in ((V(-23.6, 0, 23.0), V(1, 0, .15)), (V(30.6, 0, 19.4), V(.12, 0, 1))):    # the flowers
            R = np.stack([unit(np.cross(V(0, 1, 0), d)), V(0, 1, 0), unit(d)], 1)
            s.lathe(p, R, [(1.8, -.4), (2.3, 0), (2.3, 1.2), (1.8, 1.4)], "tie", 12)
            s.lathe(p, R, [(1.6, 1.2), (3.2, 4.2), (2.8, 4.4), (.1, 2.6)], "blue3", 14)
        for x, z, r in ((-28.0, 12.4, 2.7), (28.2, 11.8, 2.6)):
            s.blob(V(x, 0, z), (r, r, .8), "tie", turn(0, 34 if x < 0 else -34), (6, 12))
        s.box(V(-13, 0, 2.6), (13, 10.4, 1.2), "wood2")
    if man:
        pushing(s, "3egyptian", at, t, -13.0, 3.2, ("wood", "blue3", "tie"), hull_)


def asian3(s, t, hull_=True, man=True):
    """A flat boat of grey planks, blunt at both ends, with dark red beams across; a lantern hangs over the bow, a mat lies on the stern."""
    at = SHAPES["asian"](s if hull_ else Shape())
    if hull_:
        for x in (-1, 13):
            bench(s, at, x, "g2")
        ribs(s, at, (-18, -8, 6, 18), "lacquer")
        s.box(V(-13, 0, 2.6), (14, 11, 1.2), "g1")
        for x, wide in ((-23.6, 15.0), (23.6, 14.0)):               # the ends of the boat: broad beams that stand out
            z = at(x)[1]
            s.box(V(x, 0, z + .7), (3.0, wide, 1.8), "lacquer")
            for e in (1, -1):
                s.box(V(x, e * wide / 2, z + .7), (3.4, 1.2, 2.2), "bronze")
        for i in range(4):                                          # planks of the stern, a mat over them
            s.box(V(-26.0 - i * 1.5, 0, 9.4 + i * .8), (1.4, 10.6 - i * .5, .9), "g1" if i % 2 else "g2")
        s.tube([V(24, 3.0, 9), V(25.4, 3.0, 17), V(28.4, 3.0, 21.6), V(31.0, 3.0, 21.4)], (.7, .65, .55, .4), "lacquer", 7, 4)
        s.rod(V(30.8, 3.0, 21.2), V(30.8, 3.0, 19.4), .3, "leather", n=5)
        s.lathe(V(30.8, 3.0, 14.6), np.eye(3), [(.9, 0), (2.1, .9), (2.4, 2.4), (2.1, 3.9), (.9, 4.8)], "lantern", 14)
        for z in (14.4, 19.2):
            s.lathe(V(30.8, 3.0, z), np.eye(3), [(.1, 0), (1.2, 0), (1.2, .6), (.1, .6)], "bronze", 10)
        for e in (1, -1):                                           # an eye at the bow
            w, h = at(18)
            s.blob(V(18, e * (w + .3), h - 2.6), (1.9, .5, 1.3), "white", n=(6, 9))
            s.blob(V(18.2, e * (w + .8), h - 2.6), (.8, .4, .8), "black", n=(5, 7))
    if man:
        pushing(s, "3asian", at, t, -13.0, 3.2, ("wood2", "lacquer", "lacquer"), hull_)


def amazon3(s, t, hull_=True, man=True):
    """A hollowed trunk with a float on two bent spars beside it, the bow a bird's head with a wreath of leaves; its woman kneels and paddles."""
    at = SHAPES["amazon"](s if hull_ else Shape())
    if hull_:
        s.tube([V(25, 0, 7.4), V(29.0, 0, 11.4), V(29.8, 0, 16.4), V(32.0, 0, 19.2)], (2.2, 1.8, 1.6, 1.8), "b1", 10, 4)
        s.tube([V(32.0, 0, 19.4), V(35.0, 0, 18.4), V(37.0, 0, 16.4)], (1.6, 1.1, .3), "bronze", 9, 3)
        for e in (1, -1):
            s.blob(V(32.4, e * 1.6, 20.0), (.6, .5, .6), "white", n=(5, 7))
        for i in range(9):                                          # the wreath
            a = 2 * math.pi * i / 9
            p, o = V(28.8, 0, 11.4), V(-.35 * math.sin(a), math.cos(a), .9 * math.sin(a))
            s.tube([p + o * 1.4, p + o * 3.2 + V(-.8, 0, 0), p + o * 4.4 + V(-2.2, 0, -.4)], [(.6, .3), (1.3, .4), (.3, .2)], "leaf" if i % 2 else "leaf2", 7, 2, side=V(.3, 1, .2))
        s.tube([V(-25, 0, 7.4), V(-29, 0, 10), V(-31, 0, 14)], [2.4, 1.8, .8], "b1", 9, 3)
        for x, m in ((-19.4, "red"), (-16.4, "b3"), (17.0, "b3"), (20.0, "red")):
            rope(s, at, x, m, .4, .8)
        # the float
        s.tube([V(-15, 15.6, 2.0), V(-9, 15.6, 1.2), V(10, 15.6, 1.2), V(16, 15.6, 2.6)], (.7, 1.7, 1.7, .6), "b3", 9, 4)
        for x in (-5.4, 13):
            w, h = at(x)
            s.tube([V(x, -w - .6, h + .4), V(x, 0, h + 2.2), V(x, 9.4, h + 2.6), V(x, 13.8, h - .6), V(x, 15.6, 2.0)], (.8, .9, .9, .8, .7), "b2", 8, 4)
            s.rod(V(x - 1, 15.6, 1.4), V(x + 1, 15.6, 1.4), 2.1, "tie", n=10)
            s.rod(V(x - .9, w - .2, h + 1.6), V(x + .9, w - .2, h + 1.6), 1.4, "tie", n=9)
    if man:
        paddling(s, "3amazon", at, t, -10.0, ("b3", "b2", "leaf"))


SHAPES = dict(
    roman=lambda s: hull(s, 25, 9.0, 7.0, (3.0, 2.4), ("r2", "r1", "r1"), "red", full=(.5, .7)),
    egyptian=lambda s: hull(s, 25, 7.8, 6.2, (2.6, 2.6), ("reed2", "reed", "reed2", "reed"), "reed", 4, blunt=(2.8, 2.6), full=(.6, .64), planks=("reed2",)),
    asian=lambda s: hull(s, 25, 8.2, 6.8, (3.6, 3.2), ("g2", "g1", "g2"), "lacquer", blunt=(6.0, 5.0), full=(.36, .4), keel=.72),
    amazon=lambda s: hull(s, 27, 6.8, 7.0, (1.4, 2.4), ("b1", "b2"), "b2", 2, blunt=(4.4, 3.4), full=(.55, .6), keel=.82))
PEOPLES = dict(roman=roman3, egyptian=egyptian3, asian=asian3, amazon=amazon3)
LOAD = dict(roman=(13, 3), egyptian=(5, 3), asian=(6, 3), amazon=(5, 2.6))   # x and z of the load
WHO = dict(roman=ROME, egyptian=EGYPT, asian=ASIA, amazon=AMAZON)
MORE = dict(cell=(96, 80), point=(48, 50), sharp=.5, crease=.34, reach=2.6)

if __name__ == "__main__":
    boats.main(PEOPLES, {k: {**LOOKS3, **v} for k, v in WHO.items()}, "s3", MORE)
