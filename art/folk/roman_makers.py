# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Houses for the Romans of The Settlers II - 10th Anniversary after the rules of Widelands: where its peoples forge, weave,
sew, bake and smoke. See `roman.py`."""
import math
import numpy as np
from kit import House
import paint
from roman import STONE, chimney, cuirass, hipped, pelt, rack
from roman_country import heap, leanto
from roman_crafts import table
from roman_town import BLACK_RIDGE, BLUE, CLOTH, GREEN, RED, WHITE, WOOD, YELLOW, awning, basket, crate, flowers
from roman_yards import GOLDEN, SLATE, WATER, arch, block, fish, open_shed

LOAF = paint.PLASTER.dyed(.86, .55, .25)
PURPLE = (.5, .25, .6)


# What they have in common

def sign(h, x, y, z=0.0):
    """An arm on the wall one works on with a board below; `with sign(…)` works on the board's front, seen from the side."""
    h.beam((x, y, z), (x, y, z + 1.15), .09, .09, paint.IRON)
    for c in (.3, .95):
        h.string((x, y, z + c), (x, y - .25, z + c), .04, paint.IRON)
    h.box((x - .05, y - 1.0, z + .2), (x + .05, y - .25, z + 1.05), paint.BOARDS, bottom=True)
    return h.at(x - .06, y - .62, z + .62, turn=-90)


def anvil(h, x, z, turn=0.0):
    with h.at(x, 0, z, turn=turn):
        h.log((0, -.1, 0), (0, .55, 0), .36, sides=9)
        h.box((-.18, .55, -.14), (.18, .75, .14), paint.IRON)
        h.box((-.42, .73, -.17), (.36, .93, .17), paint.IRON.dyed(1.1, 1.1, 1.15))
        h.beam((.36, .84, 0), (.72, .9, 0), .14, .12, paint.IRON)
        h.log((-.2, .98, -.3), (.1, .98, .35), .04, paint.BRIGHT, sides=5)
        h.beam((-.02, 1.0, .25), (.24, 1.0, .17), .14, .14, paint.IRON)


def axe(h, x, y, z, turn=0.0, roll=0.0, long=1.2, size=1.0, tint=(1.1, 1.1, 1.2), double=True):
    """Its handle down, the blade above."""
    with h.at(x, y, z, turn=turn, roll=roll, size=size):
        h.log((0, -long / 2, 0), (0, long / 2, 0), .04, paint.BRIGHT, sides=5)
        for s in (1, -1) if double else (1,):
            p = [(0, .3, 0), (s * .32, .16, 0), (s * .4, .4, 0), (s * .32, .64, 0), (0, .5, 0)]
            a = paint.IRON.dyed(*tint)
            for side in (1, -1):
                q = [(u, v, .03 * side) for u, v, _ in p][::s * side]
                h.face(q, [a.at(.5 + u, v) for u, v, _ in q], a.picture, a.tint)


def helmet(h, x, y, z, turn=0.0, size=1.0, crest=RED, metal=(1.05, 1.05, 1.1)):
    with h.at(x, y, z, turn=turn, size=size):
        h.round([(.27, 0), (.27, .2), (.2, .38), (0, .46)], GOLDEN if metal is None else paint.IRON.dyed(*metal), 9, repeat=2)
        h.box((-.3, .0, .1), (.3, .07, .34), GOLDEN)
        c = CLOTH.dyed(*crest)
        for k in range(5):
            a, b = math.pi * (k / 5 * .9 + .05), math.pi * ((k + 1) / 5 * .9 + .05)
            h.beam((0, .12 + math.sin(a) * .42, math.cos(a) * .34), (0, .12 + math.sin(b) * .42, math.cos(b) * .34), .07, .18, c, c)


def coat(h, x, z, y=0.0, turn=0.0, tint=GREEN, trim=YELLOW, size=1.0, stand=True, sleeves=True):
    """A garment on a stand."""
    c, e = CLOTH.dyed(*tint), CLOTH.dyed(*trim)
    with h.at(x, y, z, turn=turn, size=size):
        if stand:
            h.beam((0, 0, 0), (0, 2.1, 0), .1, .1, paint.BEAM)
            for a, b in (((-.45, .05, 0), (.45, .05, 0)), ((0, .05, -.45), (0, .05, .45))):
                h.beam(a, b, .12, .1, paint.BEAM)
            h.ball(0, 2.12, 0, .1, paint.BRIGHT, 7, 4)
        h.round([(.56, .55), (.44, 1.1), (.36, 1.35), (.42, 1.7), (.2, 1.92), (.13, 1.95)], c, 11, repeat=2)
        h.round([(.575, .53), (.55, .67)], e, 11, repeat=3)
        h.round([(.375, 1.28), (.39, 1.38)], e, 11, repeat=3)
        h.round([(.24, 1.88), (.16, 1.98)], e, 9, repeat=2)
        if sleeves:
            for s in (-1, 1):
                h.log((s * .3, 1.74, 0), (s * .82, 1.22, .05), .13, c, c, 7, 1.25)
                h.log((s * .76, 1.28, .045), (s * .85, 1.19, .05), .17, e, e, 7)


def bolt(h, a, b, r=.16, tint=RED):
    """Cloth on a roll."""
    c = CLOTH.dyed(*tint)
    h.log(a, b, r, c, c.dyed(.75, .75, .75), 8)
    a, b = np.asarray(a, float), np.asarray(b, float)
    d = (b - a) / np.linalg.norm(b - a) * .1
    h.log(a - d, b + d, r * .3, paint.BRIGHT, paint.LOG_END, 5)


def hung(h, a, b, long=1.5, tint=RED, folds=6):
    """A broad cloth over a pole between two places, seen from both sides."""
    a, b, c = np.asarray(a, float), np.asarray(b, float), CLOTH.dyed(*tint)
    d = np.cross((0, 1, 0), (b - a) / np.linalg.norm(b - a))
    for s, drop in ((1, long), (-1, long * .7)):
        rows = []
        for y in (0, .5, 1):
            rows.append([a + (b - a) * t + (0, -drop * y, 0) + d * s * (.07 + .07 * y * math.sin(t * math.pi * folds)) for t in np.linspace(0, 1, folds * 2 + 1)])
        for up, down in zip(rows, rows[1:]):
            for k in range(folds * 2):
                q = [down[k], down[k + 1], up[k + 1], up[k]]
                n = d * s
                if np.dot(np.cross(q[1] - q[0], q[3] - q[0]), n) < 0:
                    q = q[::-1]
                shade = (.86, 1)[k % 2]
                h.face(q, [c.at(0, 0), c.at(.1, 0), c.at(.1, .4), c.at(0, .4)], c.picture, tuple(v * shade for v in c.tint))


def post(h, x, z, high, r=.09):
    h.log((x, -.2, z), (x, high, z), r, WOOD, sides=6)


def fire_arch(h, middle, wide, high, low=0.0, deep=.7):
    """A burning mouth in the wall one works on; needs its `gap`."""
    arch(h, middle, wide, high, deep, low, paint.BRICKS, paint.SOOT, .26)
    h.box((middle - wide / 2, low, -deep + .05), (middle + wide / 2, low + .2, -.08), paint.EMBERS.of(fine=60))
    for k in range(3):
        a = k * 2.1
        h.log((middle - wide * .32, low + .22 + .07 * k, -deep * .55 + .15 * math.cos(a)), (middle + wide * .32, low + .22 + .05 * k, -deep * .45 + .15 * math.sin(a)), .07, paint.BARK.dyed(.6, .5, .45), sides=5)
    h.burst("fire", (middle, low + .25, -.2))


# The houses

def armor_smithy():
    """Two wings, between them a forge with two fires under a great chimney of red stone; armour stands before it."""
    h = House(123)
    block(h, -2.7, -4.0, 1.7, 2.1, 3.7, 5.3, along="z", tiles=paint.TILES, door=(2.7, 1.2, 2.2), front=((1.0, 1.5, "s"), (1.7, 3.5)), left=((1.1, 1.6), (2.9, 1.6)), back=((1.7, 1.6),))
    door = list(h.entry)
    block(h, 3.1, -4.3, 1.6, 1.8, 3.3, 4.8, along="z", tiles=paint.TILES, front=((1.6, 1.4, "s"), (1.6, 3.1)), right=((1.1, 1.6), (2.5, 1.6)), back=((1.6, 1.6),))
    brick = paint.BRICKS.dyed(1.1, .74, .62)
    l, r, f, k = -1.0, 1.5, -3.0, -5.6
    h.wall((l, f), (r, f), 3.0, brick, -.3, holes=[h.gap(.68, .85, 1.5, .5), h.gap(1.82, .85, 1.5, .5)])
    h.wall((r, k), (l, k), 3.0, brick, -.3)
    with h.on((l, f), (r, f)):
        for a in (.68, 1.82):
            fire_arch(h, a, .85, 1.5, .5)
        h.box((0, 2.25, 0), (2.5, 2.45, .3), STONE, bottom=True)
        h.box((.0, .3, 0), (2.5, .5, .35), STONE)
    for y, w, d in ((3.0, 1.25, 1.3), (3.8, .95, 1.0), (4.6, .7, .75)):
        h.box((.25 - w, y, -4.3 - d), (.25 + w, y + .8, -4.3 + d), brick)
        h.box((.25 - w - .08, y + .7, -4.3 - d - .08), (.25 + w + .08, y + .84, -4.3 + d + .08), STONE)
    chimney(h, .25, 5.4, -4.3, 2.0, 1.0, brick)
    # The door to the left wing is for the armourer; the fire for the work
    anvil(h, .5, -1.5, 20)
    table(h, 3.1, -1.5, 2.2, .9, .8)
    for x, t in ((2.45, None), (3.1, (1.05, 1.05, 1.1)), (3.75, None)):
        helmet(h, x, .8, -1.5, 15, 1.0, RED if t is None else BLUE, t)
    for x, z, c, t in ((-2.9, -.7, (1.5, 1.15, .45), 12), (-3.95, -1.1, (.95, .95, 1.05), 25)):
        cuirass(h, x, 0, z, t, c, 1.05)
    h.barrel(1.7, -.9, .36, .8, open=paint.WATER)
    heap(h, -.9, .5, .6, .42, paint.CARBON.of(fine=90))
    h.bush(-4.9, -3.0, .5)
    h.entry = door
    return h


def war_mill():
    """A wheel in its stream drives the hammers; axes, helmets and mail lie under a roof beside it."""
    h = House(124)
    block(h, .5, -4.2, 2.3, 1.9, 4.1, 5.9, (1.8, 1.3, 2.3), tiles=SLATE, wall=paint.PLASTER, front=((.7, 1.5), (3.6, 1.5, "s"), (.9, 3.0, .45), (2.3, 3.0, .45), (3.7, 3.0, .45)), right=((1.9, 3.1, .5),), back=((1.2, 1.6), (3.3, 1.6)))
    door = list(h.entry)
    door[0] = 0
    chimney(h, 1.9, 4.9, -4.9, 2.0, .85, paint.BRICKS)
    # The stream to the left with the wheel in it
    with h.at(-3.05, 0, -3.6):
        for s in (-1, 1):
            h.box((s * .95 - .2, -.3, -3.0), (s * .95 + .2, .45, 3.6), paint.COBBLES, top=STONE)
        h.panel_flat((-.8, -3.0), (.8, 3.6), .12, WATER)
        h.box((-.8, -.3, -3.1), (.8, .1, -2.9), paint.COBBLES)
        for c in (-.2,):
            h.box((-1.15, .45, c - .3), (-.75, 1.9, c + .3), paint.COBBLES, top=STONE)
        h.log((-1.1, 1.75, -.2), (1.4, 1.75, -.2), .14, paint.BEAM, paint.LOG_END, 7)
        with h.moving("work", "spin", (0, 1.75, -.2), (1, 0, 0), 360, 7):
            with h.at(0, 1.75, -.2):
                for n in range(12):
                    a, b = 2 * math.pi * n / 12, 2 * math.pi * (n + 1) / 12
                    p = lambda t, q: (0, math.cos(t) * q, math.sin(t) * q)
                    for s in (-.36, .36):
                        h.beam(np.add(p(a, 1.5), (s, 0, 0)), np.add(p(b, 1.5), (s, 0, 0)), .08, .2, WOOD, closed=False, up=p((a + b) / 2, 1))
                    h.beam(np.add(p(a, 1.3), (-.42, 0, 0)), np.add(p(a, 1.3), (.42, 0, 0)), .5, .05, paint.BOARDS, up=p(a, 1), closed=True)
                    if n % 2 == 0:
                        for s in (-.3, .3):
                            h.beam((s, 0, 0), np.add(p(a, 1.45), (s, 0, 0)), .08, .1, WOOD, closed=False)
    # The open shed with what was made
    open_shed(h, 3.1, 5.3, -5.2, -2.7, 2.6, 3.7, SLATE, posts=2)
    with h.at(4.2, 0, -5.05):
        for k, t in enumerate(((1.3, 1.0, .45), (1.1, 1.1, 1.2), (1.3, 1.0, .45))):
            axe(h, -.65 + .65 * k, 1.35, .08, roll=8 * (k - 1), long=1.5, tint=t)
    cuirass(h, 3.8, 0, -2.9, -10, (1.0, 1.0, 1.1), 1.0)
    cuirass(h, 4.85, 0, -3.1, -20, (1.5, 1.15, .45), 1.0)
    table(h, 3.5, -1.2, 1.9, .8, .75, 6)
    helmet(h, 3.0, .75, -1.25, 10, .95, RED, None)
    helmet(h, 3.9, .75, -1.15, 10, .95, BLUE)
    anvil(h, 1.9, -.9, -15)
    h.bush(-1.2, -1.9, .4)
    h.entry = door
    return h


def loom(h, x, z, turn=0.0, tint=RED, size=1.0):
    """Upright, a striped cloth grows on it."""
    with h.at(x, 0, z, turn=turn, size=size):
        for s in (-1, 1):
            h.beam((s * .85, -.1, .1), (s * .85, 2.1, -.1), .14, .14, WOOD, closed=False)
            h.beam((s * .85, 0, -.5), (s * .85, 0, .6), .14, .12, WOOD)
        for y, c in ((2.05, -.1), (.35, .07)):
            h.log((-1.0, y, c), (1.0, y, c), .1, WOOD, sides=7)
        for k in range(15):
            u = -.7 + 1.4 * k / 14
            h.beam((u, 1.1, .0), (u, 2.0, -.08), .025, .025, CLOTH.dyed(.95, .9, .8), closed=False)
        for k in range(6):
            c = CLOTH.dyed(*(tint if k % 2 else (.95, .9, .8)))
            y = .4 + .125 * k
            for s in (1, -1):
                q = [(-.72, y, .07 * 1 + .01 * s), (.72, y, .07 + .01 * s), (.72, y + .125, .055 + .01 * s), (-.72, y + .125, .055 + .01 * s)][::s]
                h.face(q, [c.at(0, 0), c.at(.5, 0), c.at(.5, .06), c.at(0, .06)], c.picture, c.tint)
        with h.moving("work", "slide", (0, 0, 0), (1, 0, 0), .9, 2.4):
            h.beam((-.6, 1.18, .1), (-.25, 1.18, .1), .1, .06, paint.BRIGHT)


def weaving_mill():
    """Cloths of many colours hang from a gallery, a loom stands in an open hall, tubs of dye before it."""
    h = House(125)
    block(h, 0, -4.4, 3.2, 1.9, 4.8, 6.4, tiles=paint.RED_TILES, door=(3.2, 1.2, 2.15), gaps=[h.gap(1.35, 1.9, 2.3)], front=((1.3, 3.3), (3.2, 3.3), (5.1, 3.3), (5.0, 1.2, "s")), left=((1.2, 1.6), (2.6, 1.6), (1.9, 3.4)), right=((1.2, 1.6), (2.6, 1.6), (1.9, 3.4)), back=((1.2, 1.6), (3.2, 1.6), (5.2, 1.6), (2.2, 3.4), (4.2, 3.4)))
    door = list(h.entry)
    door[0] = 0
    with h.on((-3.2, -2.5), (3.2, -2.5)):
        arch(h, 1.35, 1.9, 2.3, 1.5, inside=paint.PLASTER.dyed(.5, .45, .42), rise=.5)
        # The gallery with its cloths
        h.box((-.1, 2.72, 0), (6.5, 2.9, .95), paint.BOARDS, bottom=True)
        for a in (.1, 2.3, 4.1, 6.3):
            h.beam((a, 2.1, .02), (a, 2.75, .8), .13, .13, WOOD)
            h.beam((a, 2.8, .87), (a, 3.85, .87), .13, .13, WOOD, closed=False)
        h.beam((-.1, 3.8, .87), (6.5, 3.8, .87), .13, .12, WOOD)
        for a, b, t, long in ((.25, 1.15, BLUE, 1.9), (1.3, 2.15, YELLOW, 1.55), (4.25, 5.1, RED, 1.9), (5.25, 6.15, PURPLE, 1.6)):
            hung(h, (a, 3.9, .87), (b, 3.9, .87), long, t, 4)
    loom(h, -1.85, -3.0, 0, RED, .98)
    for x, z, t in ((1.7, -.9, BLUE), (2.85, -.7, RED), (2.3, .2, YELLOW)):
        with h.at(x, 0, z):
            h.round([(.5, -.1), (.56, .7)], paint.UP.of(fine=90), 11, repeat=3)
            h.round([(.56, .7), (.5, .7), (.49, .55)], paint.PLANK_ENDS, 11, repeat=3)
            h.disc(.5, .58, CLOTH.dyed(*t), 11)
            h.round([(.575, .5), (.58, .6)], paint.IRON, 11, repeat=3)
    h.log((2.85, .5, -.7), (3.15, 1.6, -.5), .045, paint.BRIGHT, sides=5)
    basket(h, -2.9, -1.0, CLOTH.dyed(.98, .95, .88), .42)
    basket(h, -2.1, -.4, CLOTH.dyed(.98, .95, .88), .36)
    bolt(h, (3.6, .2, -2.0), (4.5, .2, -1.6), .18, GREEN)
    bolt(h, (3.45, .2, -1.65), (4.35, .2, -1.25), .18, RED)
    h.bush(-3.8, -3.2, .5)
    h.entry = door
    return h


def sewing_room():
    """Coats of cloth and hide are sewn here: one on its stand, a hide in its frame, rolls of cloth."""
    h = House(126)
    block(h, -.4, -3.9, 2.4, 1.8, 3.2, 4.9, (2.8, 1.2, 2.15), tiles=paint.TILES, front=((1.05, 1.15, "s", 1.5),), left=((1.1, 1.5), (2.5, 1.5)), right=((1.8, 1.5),), back=((1.2, 1.5), (3.5, 1.5)))
    door = list(h.entry)
    door[0] = 0
    chimney(h, -1.7, 4.0, -4.6, 1.7, .7)
    with h.on((-2.8, -2.1), (2.0, -2.1)):
        with sign(h, 3.85, 2.9):
            # A needle with its thread
            h.beam((-.28, -.2, .03), (.3, .22, .03), .05, .03, GOLDEN)
            for k in range(7):
                a, b = k * .9, (k + 1) * .9
                h.beam((.3 - .07 * k + .0, .22 - .03 * k + .08 * math.sin(a), .05), (.3 - .07 * (k + 1), .22 - .03 * (k + 1) + .08 * math.sin(b), .05), .03, .02, CLOTH.dyed(*RED))
    with h.at(3.2, 0, -3.9):
        leanto(h, -1.15, 1.0, -1.3, 2.5, 2.9, 2.1)
        h.box((-1.15, -.2, -1.4), (1.0, 2.8, -1.25), paint.UP.dyed(.8, .72, .64))
        for y in (.75, 1.5):
            h.box((-1.0, y, -1.25), (.9, y + .08, -.65), paint.BOARDS, bottom=True)
        for k, t in enumerate((RED, BLUE, YELLOW, GREEN, WHITE, PURPLE)):
            bolt(h, (-.75 + .62 * (k % 3), (.98, 1.73)[k // 3], -1.2), (-.75 + .62 * (k % 3), (.98, 1.73)[k // 3], -.6), .15, t)
    coat(h, 1.55, -.7, turn=-12, tint=(.62, .4, .24), trim=(.97, .94, .88), size=1.05)
    coat(h, 2.75, -.5, turn=-20, tint=RED, trim=YELLOW)
    rack(h, -2.5, -.5, 24, (1, .85, .7), 1.5, 1.8)
    table(h, -1.9, .9, 1.5, .8, .7, 12)
    pelt(h, -1.9, .74, 1.3, .8, .9, (.8, .65, .5), 12, -88)
    flowers(h, -3.4, .1, -2.3, .9, turn=-90)
    h.bush(-3.5, -4.6, .5)
    h.entry = door
    return h


def tailor():
    """Two floors with large windows, so that there is light to sew by; a tunic shows what is made."""
    h = House(127)
    block(h, 0, -4.1, 2.1, 1.9, 5.3, 6.7, (2.1, 1.2, 2.15), tiles=paint.RED_TILES, hip=.5, front=((.75, 1.1, "s", 1.0), (3.45, 1.1, "s", 1.0), (.85, 3.2, "s", 1.15), (2.1, 3.2, "s", 1.0), (3.35, 3.2, "s", 1.15)), left=((1.0, 1.1, "s", 1.0), (2.7, 1.1, "s", 1.0), (1.0, 3.2, "s", 1.0), (2.7, 3.2, "s", 1.0)), right=((1.9, 3.5, "s", 1.0),), back=((1.0, 1.6), (3.1, 1.6), (1.0, 3.5), (3.1, 3.5)))
    door = list(h.entry)
    with h.on((-2.1, -2.2), (2.1, -2.2)):
        h.box((-.1, 2.75, -.02), (4.3, 2.93, .12), STONE)
        with sign(h, 4.0, 2.7):
            for s in (-1, 1):
                h.beam((-.25, .2 * s, .03), (.28, -.16 * s, .03), .06, .03, paint.IRON.dyed(1.2, 1.2, 1.25))
                h.ball(-.3, .24 * s, .03, .09, paint.IRON, 6, 3)
    block(h, 3.15, -4.4, 1.15, 1.5, 2.6, 3.7, tiles=paint.RED_TILES, front=((1.1, 1.0, "s", 1.0),), right=((1.5, 1.2),), back=((1.1, 1.2),), ends=(-.1, .3), sides="frb")
    for x, z, t, e, a in ((-1.6, -.8, GREEN, YELLOW, 10), (1.75, -.9, BLUE, WHITE, -14)):
        coat(h, x, z, turn=a, tint=t, trim=e)
    table(h, 3.5, -1.5, 1.9, .85, .8, -8)
    for k, t in enumerate((RED, YELLOW, PURPLE)):
        bolt(h, (2.85, .96, -1.75 + .32 * k), (4.1, .96, -1.6 + .32 * k), .15, t)
    crate(h, -2.9, -1.6, .8, turn=10, what=CLOTH.dyed(*WHITE))
    for a, b, t in (((-3.6, 0, -3.2), (-3.2, 1.6, -3.5), RED), ((-3.7, 0, -3.7), (-3.25, 1.7, -3.9), BLUE)):
        bolt(h, a, b, .17, t)
    h.bush(-2.8, -5.0, .5)
    h.entry = door
    return h


def second_bakery():
    """Sweet bread comes out of a great oven with a dome beside the house."""
    h = House(128)
    block(h, -1.0, -4.1, 2.2, 1.9, 3.3, 5.0, (3.2, 1.2, 2.15), tiles=paint.TILES, front=((1.2, 1.15, "s", 1.3),), left=((1.1, 1.5), (2.7, 1.5)), back=((1.2, 1.5), (3.1, 1.5)))
    door = list(h.entry)
    with h.on((-3.2, -2.2), (1.2, -2.2)):
        awning(h, .3, 2.2, 2.65, 1.2, .5, (YELLOW, WHITE), 6)
        h.box((.35, .95, .0), (2.1, 1.05, .55), paint.BOARDS, bottom=True)
        for k in range(5):
            h.ball(.55 + .33 * k, 1.1, .3, .16, LOAF.dyed(*(3 * (h.rnd(.85, 1.1),))), 7, 4, .7)
        with sign(h, 4.1, 2.95):
            # A pot of honey
            with h.at(0, -.28, .02, size=.8):
                h.round([(.14, 0), (.24, .18), (.2, .42), (.24, .5)], GOLDEN, 8, repeat=2, half=(-90, 90))
    with h.at(3.0, 0, -3.9):
        h.box((-1.75, -.3, -1.7), (1.75, .75, 1.75), paint.COBBLES, top=STONE)
        h.round([(1.62, .75), (1.58, 1.3), (1.25, 2.0), (.7, 2.45), (0, 2.6)], paint.CLAY_WALL.dyed(1.1, .85, .72), 16, repeat=4)
        h.box((-.85, .75, .9), (.85, 1.95, 1.72), paint.BRICKS)
        h.box((-.95, 1.95, .8), (.95, 2.12, 1.82), STONE)
        with h.at(z=1.74):
            h.panel(-.5, .85, .5, 1.65, paint.FIRE, fit=True)
            h.frame(-.5, .85, .5, 1.65, .16, .14, STONE, sill=False)
            h.box((-.65, .7, 0), (.65, .82, .35), STONE, bottom=True)
        h.burst("fire", (0, 1.0, 1.85))
    chimney(h, 3.0, 2.2, -4.9, 3.3, .95, paint.BRICKS)
    table(h, 3.1, -.9, 2.0, .85, .8)
    for k in range(6):
        h.ball(2.4 + .7 * (k % 3), .87, -1.1 + .4 * (k // 3), .2, LOAF.dyed(*(3 * (h.rnd(.85, 1.1),))), 7, 4, .65)
    h.log((1.35, .0, -1.0), (1.2, 2.2, -2.05), .045, paint.BRIGHT, sides=5)
    h.box((1.08, 2.1, -2.1), (1.32, 2.6, -2.04), paint.BOARDS)
    for x, z in ((-2.9, -1.4), (-2.35, -1.05), (-3.35, -.95)):
        h.sack(x, z, .36, .72)
    h.pile(4.0, -1.9 + 2.3, 1.3, .13, 3, 4, turn=6)
    h.bush(-3.7, -3.0, .5)
    h.entry = door
    return h


def smokery():
    """Fish and meat hang in open chambers over small fires, the smoke leaves through a vent along the roof."""
    h = House(129)
    block(h, 0, -4.2, 3.0, 2.0, 3.5, 5.4, (3.0, 1.2, 2.15), tiles=paint.BLACK_TILES, band=None, wall=paint.COBBLES, gaps=[h.gap(1.15, 1.4, 1.9, .35), h.gap(4.85, 1.4, 1.9, .35)], left=((1.1, 1.6), (2.9, 1.6)), right=((1.1, 1.6), (2.9, 1.6)), back=((1.2, 1.6), (3.0, 1.6), (4.8, 1.6)))
    door = list(h.entry)
    with h.on((-3, -2.2), (3, -2.2)):
        for m in (1.15, 4.85):
            fire_arch(h, m, 1.4, 1.9, .35, 1.0)
            h.beam((m - .7, 1.75, -.35), (m + .7, 1.75, -.35), .07, .07, paint.BEAM)
            for k in range(4):
                if k % 2:
                    h.round_at((m - .5 + .33 * k, 1.2, -.35), [(0, 0), (.12, .12), (.13, .3), (.03, .5)], paint.MEAT, 6)
                else:
                    fish(h, m - .5 + .33 * k, 1.42, -.33, 20, .7, (.95, .72, .45), True)
    # The vent on the ridge
    for s in (-1, 1):
        h.beam((-1.9, 5.15, -4.2 + s * .45), (-1.9, 5.95, -4.2 + s * .45), .14, .14, WOOD, closed=False)
        h.beam((1.9, 5.15, -4.2 + s * .45), (1.9, 5.95, -4.2 + s * .45), .14, .14, WOOD, closed=False)
        h.box((-1.9, 5.3, -4.2 + s * .42 - .03), (1.9, 5.5, -4.2 + s * .42 + .03), paint.BOARDS)
    h.box((-1.85, 5.4, -4.55), (1.85, 5.5, -3.85), paint.SOOT)
    hipped(h, 2.0, .6, 5.95, 6.55, 1.5, 0, -4.2, over=.25, paint_=paint.BLACK_TILES, crest=BLACK_RIDGE)
    h.burst("smoke", (-1.0, 5.9, -4.2))
    h.burst("smoke", (1.0, 5.9, -4.2), 1.2)
    # Racks with what is done, and wood
    for x, z, t in ((-2.7, -.3, 14), (2.7, -.3, -14)):
        with h.at(x, 0, z, turn=t):
            for s in (-1, 1):
                for c in (-1, 1):
                    h.log((s * .95, -.1, c * .4), (s * .95, 1.75, -c * .05), .06, WOOD, sides=5)
            h.log((-1.15, 1.68, 0), (1.15, 1.68, 0), .06, WOOD, sides=5)
            for k in range(5):
                fish(h, -.76 + .38 * k, 1.27, 0, 10, .8, (.95, .74, .45), True)
    h.pile(4.3, -3.4, 1.9, .16, 4, 4, turn=88)
    h.barrel(-3.9, -2.6, .4, .95)
    h.barrel(-4.0, -3.6, .4, .95)
    h.entry = door
    return h


HOUSES = {"armor-smithy": armor_smithy, "war-mill": war_mill, "weaving-mill": weaving_mill, "sewing-room": sewing_room, "tailor": tailor, "second-bakery": second_bakery, "smokery": smokery}
