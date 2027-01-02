# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Houses for the Romans of The Settlers II - 10th Anniversary after the rules of Widelands: where its peoples breed, gather,
eat and drink. See `roman.py`."""
import math
import numpy as np
from kit import House
import paint
from roman import STONE, arched, chimney, gabled, lattice
from roman_country import cart, leanto
from roman_crafts import table
from roman_makers import sign
from roman_town import CLOTH, RED, WHITE, WOOD, awning, basket, bench, crate, flowers, shutters, tree
from roman_yards import block, fish, pond

FLEECE = paint.PLASTER.dyed(1.0, .98, .9)
EARTH = paint.CLAY_WALL.dyed(.62, .46, .34)
BERRIES = ((.75, .1, .15), (.2, .2, .6), (.95, .55, .1))


# What they have in common

def sheep(h, x, z, turn=0.0, size=1.0, grazes=False, y=0.0):
    with h.at(x, y, z, turn=turn, size=size):
        for k, (a, b, c, r) in enumerate(((0, .62, .22, .34), (0, .64, -.22, .36), (.1, .72, 0, .3), (-.1, .72, 0, .3))):
            h.ball(a, b, c, r, FLEECE.dyed(*(3 * (.94 + .03 * k,))), 8, 5, .92)
        d = paint.HIDE.dyed(.3, .25, .22)
        for s in (-1, 1):
            for c in (-.32, .32):
                h.beam((s * .17, 0, c), (s * .17, .42, c), .09, .09, d, closed=False)
        head = (0, .32, .74) if grazes else (0, .92, .68)
        h.beam((0, .68, .4), head, .2, .2, FLEECE)
        h.beam(head, np.add(head, (0, -.16 if grazes else -.06, .2)), .18, .2, d, d)
        for s in (-1, 1):
            h.beam(np.add(head, (s * .08, .05, 0)), np.add(head, (s * .22, .02, -.03)), .1, .03, d, d)


def deer(h, x, z, turn=0.0, size=1.0, tint=(1.7, 1.25, .85), horns="antlers", grazes=False, y=0.0):
    """Slender, with antlers, or with the straight horns of an antelope."""
    c = paint.HIDE.dyed(*tint)
    with h.at(x, y, z, turn=turn, size=size):
        h.beam((0, .98, -.5), (0, 1.02, .5), .36, .42, c, c)
        h.beam((0, .92, -.44), (0, .94, .44), .3, .46, c.dyed(.94, .94, .94), c)
        for s in (-1, 1):
            for a, b in ((-.42, -.5), (.4, .42)):
                h.beam((s * .13, .9, a), (s * .13, .45, b), .12, .14, c, closed=False)
                h.beam((s * .13, .47, b), (s * .13, 0, a), .07, .08, c.dyed(.7, .7, .7), closed=False)
        head = (0, .55, 1.05) if grazes else (0, 1.72, .82)
        h.beam((0, 1.08, .42), head, .17, .24, c, c)
        nose = np.add(head, (0, -.24, .2) if grazes else (0, -.08, .36))
        h.beam(np.add(head, (0, 0, -.06)), nose, .17, .18, c, c.dyed(.4, .4, .4))
        h.beam((0, 1.1, -.5), (0, .95, -.64), .1, .06, paint.PLASTER, paint.PLASTER)
        for s in (-1, 1):
            at = lambda u, v, w: np.add(head, (s * u, v, w))
            h.beam(at(.06, .07, -.05), at(.24, .12, -.1), .1, .03, c, c)
            if horns == "antlers":
                for p, q in (((.05, .08, 0), (.24, .42, -.14)), ((.24, .42, -.14), (.22, .78, -.02)), ((.16, .28, -.08), (.2, .46, .14)), ((.24, .5, -.12), (.4, .68, -.14))):
                    h.beam(at(*p), at(*q), .045, .045, paint.BONE, paint.BONE)
            elif horns:
                h.beam(at(.05, .08, -.02), at(.1, .42, -.16), .05, .05, paint.HOLLOW.dyed(.5, .45, .4))
                h.beam(at(.1, .42, -.16), at(.08, .72, -.14), .035, .035, paint.HOLLOW.dyed(.5, .45, .4))


def antlers(h, x, y, z=0.06, size=1.0):
    """A hunter's sign on the wall one works on."""
    with h.at(x, y, z, size=size):
        h.round_at((0, -.1, 0), [(0, -.24), (.2, -.1), (.22, .1), (0, .24)], paint.BEAM, 7)
        for s in (-1, 1):
            for p, q in (((.04, .1), (.4, .42)), ((.4, .42), (.44, .85)), ((.24, .28), (.2, .62)), ((.41, .55), (.68, .78))):
                h.beam((s * p[0], p[1], .16), (s * q[0], q[1], .2), .07, .07, paint.BONE, paint.BONE)


def berries(h, x, z, r=.42, tint=BERRIES[0], y=0.0):
    """A low bush full of them."""
    h.bush(x, z, r, (.8, .95, .6), y)
    c = CLOTH.dyed(*tint)
    for k in range(9):
        a, b = 2.4 * k, .25 + .06 * (k % 7)
        h.ball(x + math.sin(a) * r * .85 * math.cos(b), y + r * (.45 + b * .9), z + math.cos(a) * r * .85 * math.cos(b), r * .14, c, 5, 3)


def bed(h, l, k, r, f, high=.22):
    """Earth between boards."""
    h.box((l, -.1, k), (r, high - .04, f), paint.BOARDS, top=EARTH)
    for p, q in (((l, k), (r, k)), ((r, k), (r, f)), ((r, f), (l, f)), ((l, f), (l, k))):
        h.beam((p[0], high - .06, p[1]), (q[0], high - .06, q[1]), .1, .2, paint.BOARDS)


def tankard(h, x, y, z, size=1.0):
    with h.at(x, y, z, size=size):
        h.round([(.14, 0), (.12, .3)], paint.UP.of(fine=200), 7, repeat=1)
        h.round([(.13, .28), (.12, .38), (0, .42)], FLEECE, 7, repeat=1)
        h.beam((.13, .08, 0), (.24, .1, 0), .04, .04, paint.BEAM)
        h.beam((.24, .08, 0), (.24, .26, 0), .04, .04, paint.BEAM)


def round_table(h, x, z, r=.6, high=.78, cups=2, stools=3):
    with h.at(x, 0, z):
        h.log((0, -.1, 0), (0, high - .04, 0), .12, paint.BEAM, sides=7)
        h.round([(r * .96, high - .1), (r, high)], paint.PLANK_ENDS, 12, repeat=4)
        h.disc(r, high, paint.BOARDS, 12)
        h.disc(r * .96, high - .1, paint.BOARDS.dyed(.5, .5, .5), 12, True)
        for k in range(cups):
            a = 2.5 * k + .6
            tankard(h, math.sin(a) * r * .5, high, math.cos(a) * r * .5, .8)
        for k in range(stools):
            a = 2 * math.pi * k / stools + .5
            with h.at(math.sin(a) * (r + .5), 0, math.cos(a) * (r + .5)):
                h.round([(.16, -.05), (.14, .42), (.22, .46), (.22, .54)], paint.BEAM, 8, repeat=2)
                h.disc(.22, .54, paint.LOG_END, 8)


def bread(h, x, y, z, size=1.0):
    h.ball(x, y + .08 * size, z, .2 * size, paint.PLASTER.dyed(.86, .55, .25), 7, 4, .6)


# The houses

def sheep_farm():
    """A barn and a pen with a low white wall, full of sheep."""
    h = House(130)
    block(h, 1.0, -5.3, 2.7, 1.9, 3.3, 5.4, (1.7, 1.5, 2.35), tiles=paint.TILES, front=((3.9, 1.4),), left=((1.9, 1.5),), right=((1.1, 1.5), (2.7, 1.5)), back=((1.3, 1.5), (4.0, 1.5)))
    door = list(h.entry)
    door[0] = 0
    with h.at(-2.75, 0, -5.3):
        leanto(h, -1.5, 1.05, -1.5, 2.9, 3.0, 2.0)
        h.box((-1.5, -.2, -1.6), (1.05, 2.9, -1.45), paint.UP.dyed(.8, .72, .64))
        for k in range(3):
            h.log((-1.1 + .8 * k, .4, -1.0), (-1.1 + .8 * k, .4, .1), .4, paint.BALE, paint.BALE_END, 9)
        h.log((-.7, 1.05, -1.0), (-.7, 1.05, .1), .4, paint.BALE, paint.BALE_END, 9)
    # The pen on the right and in front of it
    low = paint.PLASTER
    def wall(points):
        for a, b in zip(points, points[1:]):
            h.box((min(a[0], b[0]) - .14, -.2, min(a[1], b[1]) - .14), (max(a[0], b[0]) + .14, .8, max(a[1], b[1]) + .14), low)
            h.box((min(a[0], b[0]) - .2, .8, min(a[1], b[1]) - .2), (max(a[0], b[0]) + .2, .92, max(a[1], b[1]) + .2), paint.RED_TILES.of(fine=120))
    wall([(1.35, -3.2), (1.35, 1.2)])
    wall([(1.35, 1.2), (5.1, 1.2)])
    wall([(5.1, 1.2), (5.1, -3.4)])
    h.panel_flat((1.5, -3.3), (5.0, 1.1), .03, paint.MOSSY.dyed(.9, 1, .6))
    for x, z, t, g in ((2.3, -2.2, 30, False), (3.7, -2.4, -60, True), (2.5, -.6, 120, True), (4.1, -.5, 200, False), (3.3, .35, 75, True)):
        sheep(h, x, z, t, .95, g)
    with h.at(4.3, 0, -1.55, turn=10):
        h.box((-.55, .1, -.2), (.55, .4, .2), paint.BOARDS, top=paint.BALE)
    sheep(h, -1.9, -1.2, 140, .95)
    basket(h, -3.0, -2.2, FLEECE, .42)
    basket(h, -3.6, -1.5, FLEECE, .38)
    h.bush(-4.2, -3.0, .5)
    h.entry = door
    return h


def berry_farm():
    """A cottage behind beds of berries."""
    h = House(131)
    block(h, -.6, -5.2, 2.3, 1.7, 3.0, 4.7, (2.9, 1.2, 2.1), tiles=paint.TILES, front=((1.2, 1.2, "s"),), left=((1.7, 1.5),), right=((1.7, 1.5),), back=((1.2, 1.5), (3.4, 1.5)))
    door = list(h.entry)
    door[0] = 0
    chimney(h, -2.0, 3.8, -5.9, 1.7, .7)
    for (l, k, r, f), t in (((-4.2, -2.6, -1.2, -1.4), 0), ((-4.2, -.7, -1.2, .5), 1), ((1.2, -2.6, 4.3, -1.4), 2), ((1.2, -.7, 4.3, .5), 0)):
        bed(h, l, k, r, f)
        for n in range(4):
            berries(h, l + .42 + (r - l - .84) * n / 3, (k + f) / 2 + .1 * (-1) ** n, .44, BERRIES[t], .18)
    h.fence([(-.9, 1.0), (-4.6, 1.0), (-4.6, -3.2)], .85, 1.2, 2)
    h.fence([(.9, 1.0), (4.7, 1.0), (4.7, -3.2)], .85, 1.2, 2)
    with h.at(2.9, 0, -4.9):
        table(h, 0, 0, 1.7, .9, .75)
        for x, t in ((-.45, 0), (.4, 1)):
            basket(h, x, 0, CLOTH.dyed(*BERRIES[t]), .32, .75, .35)
    basket(h, 2.2, -3.6, CLOTH.dyed(*BERRIES[0]), .38)
    basket(h, 3.1, -3.5, CLOTH.dyed(*BERRIES[2]), .38)
    h.barrel(-3.5, -4.4, .42, .95, open=paint.WATER)
    h.entry = door
    return h


def collector():
    """Whoever gathers fruit in the woods lives in a cottage with a store for baskets."""
    h = House(132)
    block(h, -.5, -3.9, 2.0, 1.7, 2.9, 4.6, (2.5, 1.2, 2.1), tiles=paint.RED_TILES, front=((.95, 1.2, "s"),), left=((1.7, 1.5),), back=((1.0, 1.5), (3.0, 1.5)))
    door = list(h.entry)
    door[0] = 0
    chimney(h, -1.6, 3.6, -4.7, 1.7, .7)
    with h.at(2.9, 0, -3.9):
        leanto(h, -1.35, 1.2, -1.4, 2.8, 2.9, 2.0)
        h.box((-1.35, -.2, -1.5), (1.2, 2.8, -1.35), paint.UP.dyed(.8, .72, .64))
        h.box((-1.2, .7, -1.3), (1.1, .78, -.3), paint.BOARDS, bottom=True)
        for k, t in enumerate(((.85, .15, .12), (.95, .75, .15), (.35, .3, .62))):
            basket(h, -.8 + .75 * k, -.8, CLOTH.dyed(*t), .32, .78, .36)
            basket(h, -.8 + .75 * k, .3, CLOTH.dyed(*((.95, .6, .15), (.8, .12, .15), (.55, .75, .2))[k]), .34)
    cart(h, 2.9, .3, 66, None)
    with h.at(2.9, .62, .3, turn=66):
        for x, z, t in ((-.25, -.35, (.85, .15, .12)), (.25, .1, (.95, .75, .15)), (-.2, .45, (.3, .3, .65))):
            basket(h, x, z, CLOTH.dyed(*t), .28, 0, .34)
    # A back basket, a ladder against a tree
    tree(h, -3.3, -1.6, 3.0, 1.15, (.85, 1, .7))
    for k in range(8):
        a = 2.4 * k
        h.ball(-3.3 + math.sin(a) * 1.02, 2.5 + .7 * math.sin(k * 1.7), -1.6 + math.cos(a) * 1.02, .11, CLOTH.dyed(.9, .12, .1), 6, 3)
    for s in (-.2, .2):
        h.beam((-2.5 + s, -.05, -.25), (-2.9 + s, 2.3, -1.2), .07, .07, paint.BRIGHT)
    for k in range(6):
        t = (k + .6) / 6.4
        h.beam((-2.7 - .4 * t, 2.35 * t, -.25 - .95 * t), (-2.3 - .4 * t, 2.35 * t, -.25 - .95 * t), .05, .05, paint.BRIGHT)
    basket(h, -1.7, -.6, CLOTH.dyed(.9, .12, .1), .36)
    h.bush(-3.0, -4.6, .55)
    h.entry = door
    return h


def fish_breeder():
    """A round pond with a little pier beside the house; the fish are fed until they are big."""
    h = House(133)
    block(h, .9, -4.6, 2.2, 1.7, 3.0, 4.7, (1.3, 1.2, 2.1), tiles=paint.TILES, front=((3.2, 1.2, "s"),), left=((1.7, 1.5),), right=((1.7, 1.5),), back=((1.1, 1.5), (3.3, 1.5)))
    door = list(h.entry)
    door[0] = 0
    with h.on((-1.3, -2.9), (3.1, -2.9)):
        with sign(h, 4.1, 2.85):
            fish(h, 0, 0, .05, 0, .75, (1.1, .8, .5))
    pond(h, -2.6, -.3, 2.1, 1.9, .12, 20, seed=5)
    for x, z, t in ((-3.3, -.7, 30), (-2.2, .5, 140), (-3.0, .7, 250)):
        fish(h, x, .15, z, t, .8, (1.2, .6, .35))
    for k in range(7):
        h.beam((-1.15 - .24 * k, .48, -.8), (-1.15 - .24 * k, .48, .1), .2, .06, paint.BOARDS)
    for x in (-1.1, -2.6):
        for z in (-.75, .05):
            h.log((x, -.1, z), (x, .62, z), .07, WOOD, sides=6)
    for k in range(7):
        a = 2.0 + .2 * k
        h.beam((-2.6 + math.sin(a + 1.9) * 1.95, 0, -.3 + math.cos(a + 1.9) * 1.75), (-2.6 + math.sin(a + 1.9) * 2.05, h.rnd(.9, 1.5), -.3 + math.cos(a + 1.9) * 1.85), .05, .05, paint.MOSSY.dyed(.7, 1, .4))
    # A net dries on poles
    for x in (1.9, 3.9):
        h.log((x, -.2, -.6), (x, 2.1, -.6), .07, WOOD, sides=6)
    h.log((1.7, 2.0, -.6), (4.1, 2.0, -.6), .05, WOOD, sides=6)
    h.net((1.95, .5, -.3), (3.85, .5, -.3), (3.85, 1.95, -.6), (1.95, 1.95, -.6))
    for x, z in ((2.6, .7), (3.4, .5)):
        with h.at(x, 0, z):
            h.round([(.3, 0), (.36, .55)], paint.UP.of(fine=110), 9, repeat=2)
            h.disc(.34, .42, paint.WATER, 9)
            fish(h, 0, .5, 0, 40, .55, (1.1, .7, .45))
    h.bush(3.7, -3.0, .5)
    h.entry = door
    return h


def gamekeeper():
    """A house of logs with antlers on its gable and a fenced meadow with deer."""
    h = House(134)
    x, z, w, d = .5, -5.0, 1.8, 1.8
    gaps = [h.gap(w - x, 1.1, 2.0)]
    for p, q, holes in (((x - w, z + d), (x + w, z + d), gaps), ((x + w, z - d), (x - w, z - d), ())):
        h.wall(p, q, 2.8, paint.PLANK_WALL, -.2, holes, 4.55)
    for p, q in (((x + w, z + d), (x + w, z - d)), ((x - w, z - d), (x - w, z + d))):
        h.wall(p, q, 2.8, paint.PLANK_WALL, -.2)
        with h.on(p, q):
            h.window(1.8, 1.15, .8, .8)
    for a in (-1, 1):
        for c in (-1, 1):
            h.log((x + a * w, -.2, z + c * d), (x + a * w, 2.8, z + c * d), .17, paint.BARK, sides=7)
    for y in (.5, 1.1, 1.7, 2.3):
        for c in (-1, 1):
            h.log((x - w - .35, y, z + c * d), (x - w - .05, y, z + c * d), .15, paint.BARK, sides=7)
            h.log((x + w + .05, y, z + c * d), (x + w + .35, y, z + c * d), .15, paint.BARK, sides=7)
    gabled(h, z - d, z + d, w, 2.8, 4.6, x=x, along="z", ends=(.3, .6), over=.55, paint_=paint.SHAKES.dyed(.62, .88, .48), board=WOOD, crest=WOOD)
    with h.on((x - w, z + d), (x + w, z + d)):
        h.door(w - x, 1.1, 2.0)
        h.window(2.7, 1.15, .7, .8)
        antlers(h, w, 3.2, size=1.0)
    door = list(h.entry) if h.entry else [0, 0, z + d]
    chimney(h, 1.5, 3.4, -5.9, 2.0, .75, paint.COBBLES)
    # The meadow
    l, r, k, f = -4.9, -1.0, -5.2, 1.3
    h.panel_flat((l + .1, k + .1), (r - .1, f - .1), .03, paint.MOSSY.dyed(.9, 1, .6))
    h.fence([(r, k), (l, k), (l, f), (r, f), (r, k + 2.2)], 1.05, 1.3, 3)
    deer(h, -3.6, -.5, 35, .95)
    deer(h, -2.1, .2, -50, .85, horns=None, grazes=True)
    deer(h, -3.0, -3.0, 130, .85, horns=None)
    with h.at(-2.0, 0, -1.9, turn=8):
        for s in (-1, 1):
            h.beam((s * .6, -.1, -.3), (s * .6, .8, .3), .09, .09, WOOD)
            h.beam((s * .6, -.1, .3), (s * .6, .8, -.3), .09, .09, WOOD)
        h.log((-.75, .68, 0), (.75, .68, 0), .3, paint.BALE, paint.BALE_END, 8)
    # A sign with a heart
    h.log((1.6, -.2, -.9), (1.6, 1.9, -.9), .08, WOOD, sides=6)
    h.box((1.15, 1.15, -.84), (2.05, 1.95, -.76), paint.BOARDS, bottom=True)
    line = [(0, -.26), (.24, .0), (.24, .17), (.12, .25), (0, .15), (-.12, .25), (-.24, .17), (-.24, .0)]
    red = CLOTH.dyed(*RED)
    for a, b in zip(line, line[1:] + line[:1]):
        h.face([(1.6, 1.52, -.74), (1.6 + a[0], 1.52 + a[1], -.74), (1.6 + b[0], 1.52 + b[1], -.74)], [red.at(.5 + v[0], .5 + v[1]) for v in ((0, 0), a, b)], red.picture, red.tint)
    h.pile(3.4, -4.4, 1.9, .16, 4, 4, turn=90)
    crate(h, 2.9, -1.9, .7, turn=12)
    h.bush(3.1, -3.0, .5)
    h.entry = [0, 0, door[2]]
    return h


def inn():
    """Two floors around a little court, a wing that is higher, and a sign that says what there is."""
    h = House(135)
    block(h, -2.4, -4.9, 1.8, 2.3, 5.4, 7.0, along="z", tiles=paint.RED_TILES, front=((.9, 1.2, "s"), (2.6, 1.2, "s"), (.9, 3.3, "s"), (2.6, 3.3, "s")), left=((1.1, 1.5), (3.2, 1.5), (1.1, 3.5), (3.2, 3.5)), back=((1.8, 1.5), (1.8, 3.5)))
    block(h, 1.7, -5.2, 2.5, 1.9, 4.4, 5.9, (.8, 1.3, 2.25), tiles=paint.TILES, hip=1.0, front=((2.4, 1.2, "s"), (4.0, 1.2, "s"), (1.2, 2.9, "s"), (2.7, 2.9, "s"), (4.1, 2.9, "s")), right=((1.0, 1.5), (2.7, 1.5), (1.9, 2.9)), back=((1.4, 1.5), (3.6, 1.5)), sides="frb")
    door = list(h.entry)
    door[0] = 0
    chimney(h, 3.1, 5.0, -5.9, 1.9, .8)
    with h.on((-4.2, -2.6), (-.6, -2.6)):
        with sign(h, 3.45, 2.95):
            tankard(h, -.05, -.25, .05, 1.1)
        flowers(h, .9, 3.2, .05, .95)
        flowers(h, 2.6, 3.2, .05, .95)
    with h.on((-.8, -3.3), (4.2, -3.3)):
        awning(h, 1.9, 4.9, 2.6, 1.3, .5, (RED, WHITE), 8)
    h.panel_flat((-.5, -3.2), (4.9, .9), .03, paint.COBBLES)
    round_table(h, 2.3, -.7)
    round_table(h, 4.0, -.9, .55, cups=1)
    for a, z in ((-3.9, -1.9), (-3.0, -1.8), (-3.45, -1.75)):
        h.barrel(a, z, .4, .95, 0 if a != -3.45 else .9, lying=90 if a == -3.45 else None)
    tree(h, -1.3, .2, 2.7, .95)
    bench(h, -2.7, .1, 0, 1.3)
    h.entry = door
    return h


def tavern():
    """A house where workers get their meal: a counter under red and white cloth, barrels, a table."""
    h = House(136)
    block(h, -.4, -4.2, 2.4, 1.9, 4.9, 6.5, (2.8, 1.2, 2.2), tiles=paint.RED_TILES, gaps=[h.gap(1.2, 1.6, 1.2, .9)], front=((.9, 3.1, "s"), (2.4, 3.1, "s"), (3.9, 3.1, "s")), left=((1.0, 1.5), (2.7, 1.5), (1.9, 3.3)), right=((1.9, 3.3),), back=((1.2, 1.5), (3.5, 1.5), (1.2, 3.3), (3.5, 3.3)))
    door = list(h.entry)
    door[0] = 0
    chimney(h, -1.8, 5.4, -5.0, 1.9, .8)
    with h.on((-2.8, -2.3), (2.0, -2.3)):
        h.hollow(.4, .9, 2.0, 2.1, .9, paint.BOARDS.dyed(.45, .4, .35))
        h.frame(.4, .9, 2.0, 2.1, .15, .14)
        h.box((.2, .8, 0), (2.2, .92, .5), paint.BOARDS, bottom=True)
        for a in (.6, 1.0):
            tankard(h, a, .92, .28, .8)
        bread(h, 1.5, .92, .28)
        bread(h, 1.85, .92, .25, .9)
        awning(h, .1, 2.15, 2.75, 1.25, .5, (RED, WHITE), 6)
        h.box((-.1, 2.8, -.02), (4.9, 2.96, .1), STONE)
        with sign(h, 4.1, 2.8):
            bread(h, 0, .02, .04, 1.1)
            tankard(h, .05, -.33, .05, .8)
    with h.at(3.1, 0, -4.4):
        leanto(h, -1.05, 1.0, -1.4, 2.6, 2.7, 2.0)
        h.box((-1.05, -.2, -1.5), (1.0, 2.6, -1.35), paint.UP.dyed(.8, .72, .64))
        for x, y, z in ((-.5, 0, -.8), (.45, 0, -.8), (0, .82, -.8)):
            h.barrel(x, z, .42, 1.1, y, lying=0)
    round_table(h, 2.2, -.5, .62)
    round_table(h, -2.3, .2, .58, cups=1)
    h.barrel(3.6, -1.6, .4, .95)
    h.bush(-3.4, -3.2, .5)
    h.entry = door
    return h


def big_inn():
    """The greatest of them: stone below, a balcony above, a dormer in its roof, tables before the door."""
    h = House(137)
    x, z, w, d = 0, -5.0, 3.3, 2.3
    for p, q, holes in (((-w, z + d), (w, z + d), [h.gap(w, 1.4, 2.35)]), ((w, z + d), (w, z - d), ()), ((w, z - d), (-w, z - d), ()), ((-w, z - d), (-w, z + d), ())):
        h.wall(p, q, 2.95, paint.COBBLES, -.3, holes)
    with h.on((-w, z + d), (w, z + d)):
        arched(h, w, 1.4, 2.35)
        for a in (.85, 2.0, 4.6, 5.75):
            shutters(h, a, 1.15, .9)
    door = list(h.entry)
    for p, q in (((w, z + d), (w, z - d)), ((-w, z - d), (-w, z + d))):
        with h.on(p, q):
            for a in (1.2, 3.4):
                lattice(h, a, 1.3)
    with h.at(y=2.95):
        block(h, x, z, w + .12, d + .12, 2.6, 4.7, tiles=paint.RED_TILES, band=None, low=0, front=((.9, .8, "s"), (2.2, .8, "s"), (4.65, .8, "s"), (5.95, .8, "s")), left=((1.2, .9), (3.6, .9), (2.4, 2.9, .5)), right=((1.2, .9), (3.6, .9), (2.4, 2.9, .5)), back=((1.3, .9), (3.4, .9), (5.5, .9)))
        h.box((-w - .2, -.1, z - d - .2), (w + .2, .1, z + d + .2), STONE)
        # The balcony above the door
        f = z + d + .1
        h.box((-1.15, -.02, f), (1.15, .14, f + 1.05), paint.BOARDS, bottom=True)
        with h.on((-1.15, f), (1.15, f)):
            h.door(1.15, .95, 1.9, low=.14, step=False)
            for a in (.08, 2.22):
                h.beam((a, -.8, 0), (a, 0, .9), .13, .13, WOOD)
        for a in (-1.08, 1.08):
            h.beam((a, .1, f + .98), (a, 1.05, f + .98), .13, .13, WOOD, closed=False)
            h.beam((a, 1.0, f), (a, 1.0, f + 1.0), .11, .12, WOOD)
        for k in range(8):
            h.beam((-.94 + .27 * k, .14, f + .98), (-.94 + .27 * k, 1.0, f + .98), .07, .07, WOOD, closed=False)
        h.beam((-1.15, 1.03, f + .98), (1.15, 1.03, f + .98), .13, .12, WOOD)
        flowers(h, 0, .9, f + 1.03, 1.9)
        # The dormer
        with h.at(0, 0, z + 1.5):
            h.wall((-.75, .55), (.75, .55), 4.0, paint.PLASTER, 2.6, peak=4.75)
            for p, q in (((.75, .55), (.75, -1.2)), ((-.75, -1.2), (-.75, .55))):
                h.wall(p, q, 4.0, paint.PLASTER, 2.6)
            with h.on((-.75, .55), (.75, .55)):
                shutters(h, .75, 3.05, .8, .85)
            gabled(h, -1.5, .55, .75, 4.0, 4.8, along="z", ends=(0, .25), over=.25, paint_=paint.RED_TILES)
    chimney(h, -2.2, 6.4, -6.0, 2.1, .9)
    chimney(h, 2.3, 6.4, -6.0, 2.1, .9)
    h.entry = door
    with h.on((-w, z + d), (w, z + d)):
        with sign(h, w + 1.3, 2.75):
            tankard(h, -.05, -.25, .05, 1.1)
    h.panel_flat((-4.2, z + d + .2), (4.4, .9), .03, paint.COBBLES)
    round_table(h, 2.5, -.9)
    round_table(h, -2.5, -.8)
    round_table(h, 4.0, .3, .55, cups=1)
    for a, b, y, lie in ((4.0, -3.2, 0, None), (4.05, -4.2, 0, None), (4.0, -5.2, 0, None)):
        h.barrel(a, b, .42, 1.0, y, lying=lie)
    crate(h, -4.1, -3.4, .8, turn=8, what=CLOTH.dyed(.55, .75, .25))
    h.sack(-4.1, -4.5, .38, .75)
    h.bush(-3.9, -6.3, .55)
    h.entry = door
    return h


HOUSES = {"sheep-farm": sheep_farm, "berry-farm": berry_farm, "collector": collector, "fish-breeder": fish_breeder, "gamekeeper": gamekeeper, "inn": inn, "tavern": tavern, "big-inn": big_inn}
