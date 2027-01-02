# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Houses for the Africans of The Settlers II - 10th Anniversary after the rules of Widelands: where they plant, tend, gather and
keep animals. See `african.py`."""
import math
from kit import House
import paint
from african import WOOD, basket, jar, leaves, porch
from african_makers import mud_house
from african_soldiers import hut
from african_town import mud_wall
from roman_farms import deer

EARTH = paint.MEAL.dyed(.42, .3, .22)
COCOA = paint.MEAL.dyed(.36, .17, .12)
VINE = (.75, 1.0, .6)


# What they have in common

def bed(h, l, k, r, f, rows=2, every=.62, high=.5, tint=(.8, 1.1, .6), what=None):
    """Earth within a low border of mud, in it rows of young plants."""
    for a, b in (((l, k), (r, k + .2)), ((l, f - .2), (r, f)), ((l, k + .2), (l + .2, f - .2)), ((r - .2, k + .2), (r, f - .2))):
        h.box((a[0], -.2, a[1]), (b[0], .3, b[1]), paint.MUD.dyed(.95, .9, .88))
    h.panel_flat((l + .2, k + .2), (r - .2, f - .2), .2, EARTH)
    n = max(1, int((r - l - .5) / every))
    for a in range(rows):
        z = k + .2 + (f - k - .4) * (a + .5) / rows
        for c in range(n):
            x = l + (r - l) * (c + .5) / n + h.rnd(-.06, .06)
            t = h.rnd(0, 90)
            for turn in (t, t + 90):
                leaves(h, x, .18, z, high * 1.3, high * h.rnd(.85, 1.15), turn, tint=tint)
            if what and c % 2 == a % 2:
                h.ball(x + .1, .2 + high * .5, z + .14, .09, what, 6, 4)


def creeper(h, x, top, long, wide=.5, tint=VINE):
    """Hangs down the wall one works on."""
    n = max(1, round(long / .5))
    for k in range(n):
        y = top - long * (k + 1) / n
        w = wide * h.rnd(.75, 1.2)
        leaves(h, x + h.rnd(-.1, .1), y, .1 + .04 * (k % 2), w, long / n * 1.35, 0, 6, tint, False)
    h.string((x, top + .05, .07), (x + .08, top - long - .2, .07), .05, paint.LAKE.dyed(.35, .6, .2))


def tree(h, x, z, high=2.0, r=.8, tint=(.8, 1.0, .6), fruit=None, trunk=.13):
    """Round, maybe with flowers or fruit."""
    h.log((x, -.2, z), (x + .08, high, z), trunk, paint.BARK, sides=7, thin=.7)
    for k in range(3):
        a = 2.1 * k
        h.log((x + .05, high * .7, z), (x + .6 * r * math.sin(a), high + .1, z + .6 * r * math.cos(a)), trunk * .5, paint.BARK, sides=5)
    for dx, dy, dz, s in ((0, .35, 0, .8), (.5, 0, .2, .6), (-.45, .05, .3, .62), (0, -.02, -.5, .6)):
        h.bush(x + dx * r, z + dz * r, r * s, tint, high - .35 * r + dy * r)
    if fruit:
        for k in range(16):
            a, t = 2.4 * k, -.2 + 1.1 * k / 16
            h.ball(x + r * 1.0 * math.cos(t) * math.sin(a), high + .25 * r + r * .85 * math.sin(t), z + r * 1.0 * math.cos(t) * math.cos(a), .1 * r + .03, fruit, 5, 3)


def conifer(h, x, z, high=4.0, r=.85, tint=(.45, .8, .6)):
    """Slender, in steps."""
    h.log((x, -.2, z), (x, high * .9, z), .13, paint.BARK, sides=7, thin=.3)
    for k in range(5):
        y, w = high * (.2 + .16 * k), r * (1 - .17 * k)
        h.round_at((x, y, z), [(w, 0), (w * .55, high * .11), (.03, high * .23)], paint.IVY.dyed(*tint), 9)
        h.round_at((x, y, z), [(.05, .06), (w, 0)], paint.IVY.dyed(*(.5 * v for v in tint)), 9)


def tusk(h, a, b, out, r=.16):
    """Bends from `a` on the ground to its tip `b`, `out`: how far its middle stands to the side."""
    n = 6
    line = []
    for k in range(n + 1):
        t = k / n
        line.append(tuple(a[i] + (b[i] - a[i]) * t + out[i] * math.sin(math.pi * t) for i in range(3)))
    for k, (p, q) in enumerate(zip(line, line[1:])):
        h.log(p, q, r * (1 - .85 * k / n), paint.BONE, paint.BONE, 8, (1 - .85 * (k + 1) / n) / (1 - .85 * k / n))


# The houses

def drink_farm():
    """Cocoa dries on the flat roof, a stair leads up to it; it grows in the beds before the house."""
    h = House(150)
    l, r, k, f = -3.9, 1.5, -5.6, -2.0
    mud_house(h, l, k, r, f, 2.5, back=((1.3, 1.5), (4.0, 1.5)), gaps=[h.gap(3.9, 1.3, 2.0)], front=((1.9, 1.5),), floor=False)
    h.panel_flat((l, k), (r, f), 2.5, paint.FLAGS)
    # The beans, raked into rows
    for c in range(6):
        x = l + .75 + .62 * c
        h.flat([(0, 0), (2.7, 0), (2.7, .36), (0, .36)], COCOA, (x - .3, 2.52, -2.45), (0, 0, -1), (-.3, .2, 0))
        h.flat([(0, 0), (2.7, 0), (2.7, .36), (0, .36)], COCOA.dyed(1.3, 1.3, 1.3), (x - .6, 2.72, -2.45), (0, 0, -1), (-.3, -.2, 0))
    porch(h, -1.65, 1.15, 1.95, .6, top=2.35, broad=1.9)
    hut(h, 2.2, -4.4, 1.7, 3.5, 6.0, paint.DROPS, (20, 100, 180), 2.2, .7, 2, 9, .9)
    # The stair along the left wall
    n = 9
    for c in range(n):
        y = 2.5 * (c + 1) / n
        z = -1.4 - 3.4 * c / n
        h.box((l - 1.1, -.2, z - 3.4 / n), (l - .05, y, z), paint.MUD.dyed(.95, .92, .9), top=paint.FLAGS)
    bed(h, 1.3, -1.9, 4.3, -.3, 2, high=.75, what=paint.PLASTER.dyed(.75, .28, .1))
    bed(h, -4.1, -.9, -1.3, .5, 2, high=.75, what=paint.PLASTER.dyed(.75, .28, .1))
    basket(h, 1.3, .35, .42, .5, what=COCOA)
    jar(h, -1.4, -1.5, .8)
    return h


def gamekeeper():
    """Antelopes graze in a round pen of mud; two tusks stand above his door."""
    h = House(151)
    hut(h, 0, -3.9, 1.9, 2.6, 5.4, paint.GREEN_FOOT, (70, 180, -120), 1.6, .72, 3, 10, .95, door=(1.15, 2.0))
    for s in (-1, 1):
        tusk(h, (s * 1.25, -.1, -1.55), (s * .12, 3.05, -1.3), (s * .55, .2, 0), .19)
    mud_house(h, -4.0, -6.0, -1.9, -3.9, 5.2, front=((1.05, 1.9), (1.05, 3.6)), right=((1.0, 3.6),), back=((1.0, 2.6),), left=((1.0, 1.9), (1.0, 3.6)), every=.8)
    # The pen
    x, z, r = 3.0, -1.1, 2.0
    turn = [math.radians(a) for a in range(0, 361, 36)]
    mud_wall(h, [(x + r * math.cos(a), z + r * math.sin(a)) for a in turn][::-1], .8, .3, knobs=False)
    with h.at(x, 0, z):
        h.disc(r * .96, .05, paint.MEAL.dyed(.95, .78, .5), 16)
    for a, c, t, s, g, n in ((2.4, -1.6, 30, .82, False, "antelope"), (3.8, -1.2, -70, .78, True, "antelope"), (2.9, -.3, 110, .55, False, None)):
        deer(h, a, c, t, s, (2.6, 1.75, 1.0), horns=n, grazes=g, y=.05)
    h.sheaf(3.4, .05, -2.2, .25, .7)
    jar(h, -1.7, -1.4, .9)
    h.pile(-3.1, -2.6, 1.5, .12, 3, 4, turn=4)
    return h


def gardening_centre():
    """Young plants in beds and below a roof of leaves."""
    h = House(152)
    mud_house(h, -1.8, -5.2, 2.4, -2.0, 2.9, back=((1.0, 1.8), (3.2, 1.8)), right=((.9, 1.8), (2.3, 1.8)), gaps=[h.gap(1.8, 1.3, 2.1)], front=((3.5, 1.8),))
    mud_house(h, -.2, -4.9, 1.9, -2.9, 1.9, ground=2.85, front=((1.05, .95),), right=((1.0, .95),), back=((1.0, .95),), left=((1.0, .95),), size=.6, every=.8)
    porch(h, -1.65, 1.15, 2.0, .6, top=2.45, broad=1.9)
    with h.on((-1.8, -2.0), (2.4, -2.0)):
        for x, n in ((.3, 1.5), (2.95, 1.1), (3.95, 1.9)):
            creeper(h, x, 3.0, n)
    with h.on((2.4, -2.0), (2.4, -5.2)):
        creeper(h, .25, 3.0, 1.6)
        creeper(h, 1.6, 3.0, 1.1)
    # The roof of leaves on its sticks
    l, r, k, f, y = -4.6, -1.95, -4.6, -1.0, 2.0
    for x in (l, r):
        for z in (k, (k + f) / 2, f):
            h.log((x, -.2, z), (x, y, z), .07, WOOD, sides=6)
        h.log((x, y, k - .2), (x, y, f + .2), .06, WOOD, sides=5)
    for c in range(6):
        z = k + (f - k) * c / 5
        h.log((l - .2, y + .06, z), (r + .2, y + .06, z), .045, WOOD, sides=5)
    for c in range(4):
        for b in range(5):
            x, z = l + (r - l) * (c + .5) / 4, k + (f - k) * (b + .5) / 5
            h.bush(x + h.rnd(-.1, .1), z + h.rnd(-.1, .1), .36, (.8, 1.05, .55), y + .02)
    bed(h, l + .15, -3.9, r - .15, -1.3, 3, high=.4)
    bed(h, 1.3, -1.0, 3.6, .5, 2)
    bed(h, 2.95, -4.0, 4.6, -1.7, 3)
    jar(h, -1.5, .1, 1.0)
    jar(h, -2.0, -.2, .75)
    basket(h, 1.0, -1.25, .35, .4, what=EARTH)
    with h.at(4.2, 0, .1, lean=-6, roll=8):
        h.log((0, -.1, 0), (0, 1.5, 0), .045, WOOD, sides=5)
        h.box((-.15, -.1, -.03), (.15, .3, .03), paint.IRON)
    return h


def liana_cutter():
    """His house is overgrown with what he cuts; coils of it lie before the door."""
    h = House(153)
    l, r, k, f = -2.2, 2.3, -5.0, -1.9
    mud_house(h, l, k, r, f, 2.8, back=((1.2, 1.7), (3.3, 1.7)), right=((2.2, 1.8),), gaps=[h.gap(2.2, 1.3, 2.1)], front=((3.7, 1.8),))
    mud_house(h, l, k + .1, l + 2.1, -2.9, 1.9, ground=2.75, front=((1.05, .95),), left=((1.0, .95),), back=((1.0, .95),), size=.6, every=.8)
    hut(h, 1.2, -3.6, 1.15, 1.0, 3.2, None, (-10, 90, 180), .6, .5, 2, 9, .85, ground=2.8, low=.25)
    porch(h, -1.55, 1.15, 2.0, .6, top=2.45, broad=1.9)
    with h.on((l, f), (r, f)):
        for x, n in ((.15, 2.2), (.6, 1.3), (1.05, .8), (2.95, .9), (3.4, .55), (4.3, 2.0)):
            creeper(h, x, 2.95, n, .55)
    with h.on((l, k), (l, f)):
        for x, n in ((.4, 1.9), (1.1, 1.2), (1.9, 2.1), (2.7, 1.5)):
            creeper(h, x, 2.95, n, .55)
    with h.on((l, -2.9), (l + 2.1, -2.9)):
        creeper(h, .35, 4.8, 1.2)
        creeper(h, 1.7, 4.8, 1.5)
    with h.on((r, f), (r, k)):
        for x, n in ((.3, 1.8), (1.1, .9), (1.6, 1.4)):
            creeper(h, x, 2.95, n, .55)
    green = paint.ROPE.dyed(.6, 1.0, .4)
    for x, z, y in ((1.7, -.3, 0), (2.35, -.6, 0), (2.0, -.45, .2), (-1.5, -.2, 0)):
        for c, q in enumerate((.32, .36, .33)):
            h.round_at((x, y + .07 * c, z), [(q - .1, .0), (q, .03), (q, .09), (q - .1, .12), (q - .1, 0)], green, 11)
    # Some more over a frame
    for x in (2.9, 4.5):
        h.log((x, -.2, -1.9), (x, 1.9, -1.9), .065, WOOD, sides=6)
    h.log((2.7, 1.85, -1.9), (4.7, 1.85, -1.9), .06, WOOD, sides=5)
    for c in range(6):
        x = 3.1 + .24 * c
        for s in (-1, 1):
            h.log((x, 1.88, -1.9 + s * .05), (x + .03, .75 - .2 * (c % 3), -1.9 + s * .14), .04, green, sides=5)
    return h


def wood(h, x, z, turn, rows, long=2.3, r=.2):
    """Logs of many colours."""
    tints = [(.95, .36, .28), (.34, .32, .36), (1.3, 1.15, .9), (.9, .42, .3), (.38, .36, .4), (1.2, 1.05, .8)]
    with h.at(x, 0, z, turn=turn):
        for n in range(rows):
            for c in range(rows + 1 - n):
                t = tints[(n * 4 + c * 5) % 6]
                u = (c - (rows - n) / 2) * 2 * r
                w = h.rnd(-.12, .12)
                h.log((u, r + n * r * 1.74, -long / 2 + w), (u, r + n * r * 1.74, long / 2 + w), r * .97, paint.ALONG.dyed(*t), paint.LOG_END.dyed(*(min(1.5, .3 + .8 * v) for v in t)), 9)
        for s in (-1, 1):
            for c in (-1, 1):
                h.log((s * (rows + 1.3) * r, -.2, c * long * .32), (s * (rows + 1.3) * r, .95, c * long * .32), .06, WOOD, sides=5)


def rare_tree_cutter():
    """Dark red, black and pale logs lie before the house, the axe stands in its block."""
    h = House(154)
    l, r, k, f = -2.3, 2.3, -5.2, -2.0
    mud_house(h, l, k, r, f, 2.8, back=((1.2, 1.7), (3.3, 1.7)), right=((1.0, 1.8), (2.2, 1.8)), gaps=[h.gap(2.3, 1.3, 2.1)], front=((.8, 1.8), (3.8, 1.8)))
    mud_house(h, l, k + .1, l + 2.2, -2.9, 2.0, ground=2.75, front=((1.1, 1.0),), left=((1.1, 1.0),), back=((1.1, 1.0),), size=.6, every=.8)
    hut(h, 1.2, -3.7, 1.15, 1.0, 3.2, None, (-10, 90, 180), .6, .5, 2, 9, .85, ground=2.8, low=.25)
    porch(h, -1.65, 1.15, 2.0, .6, top=2.45, broad=1.9)
    wood(h, -2.6, -.7, 24, 3)
    wood(h, 3.6, -2.9, 8, 2, 2.1)
    with h.at(2.2, 0, -.1):
        h.log((0, -.1, 0), (0, .6, 0), .36, paint.BARK, paint.LOG_END, 11)
        with h.at(.02, .62, 0, turn=24, roll=-34):
            h.log((0, .1, 0), (0, 1.15, 0), .04, WOOD, sides=6)
            h.flat([(-.05, 0), (.05, 0), (.12, .3), (-.12, .3)], paint.IRON, (0, -.05, .05))
            h.flat([(-.05, 0), (.05, 0), (.12, .3), (-.12, .3)], paint.IRON, (0, -.05, -.05), (-1, 0, 0))
    for x, z, t in ((1.5, .4, 20), (2.8, .5, 70), (1.9, .55, -30)):
        with h.at(x, 0, z, turn=t):
            h.box((-.16, 0, -.05), (.16, .06, .05), paint.BRIGHT)
    return h


def rare_trees():
    """A walled garden where ironwood, rubber and balsa are raised, with a pool to water them."""
    h = House(155)
    hut(h, 0, -4.0, 1.75, 2.5, 5.2, paint.GREEN_FOOT, (150, -150), 1.5, .7, 3, 10, .9, door=(1.15, 2.0))
    mud_house(h, 1.6, -5.3, 3.5, -3.3, 3.4, front=((.95, 2.0),), right=((1.0, 2.0),), back=((1.0, 2.0),), every=.8)
    mud_wall(h, [(-1.3, -5.6), (-5.0, -5.6), (-5.0, .4), (-1.3, .4)], .85, .34)
    mud_wall(h, [(1.5, .4), (4.4, .4), (4.4, -3.5)], .85, .34)
    tree(h, -3.9, -3.9, 2.2, 1.0, (.85, .75, .45), paint.PLASTER.dyed(.95, .22, .08))
    conifer(h, -2.9, -1.9, 4.4, .95)
    tree(h, 3.3, -1.5, 1.5, .8, (1.1, 1.1, .5))
    # The pool
    with h.at(-3.6, 0, -.7):
        h.box((-.95, -.1, -.6), (.95, .3, .6), paint.STONES, top=paint.LAKE)
        for a, b in (((-1.05, -.7), (1.05, -.5)), ((-1.05, .5), (1.05, .7)), ((-1.05, -.5), (-.85, .5)), ((.85, -.5), (1.05, .5))):
            h.box((a[0], -.1, a[1]), (b[0], .42, b[1]), paint.STONES)
    for x, z in ((1.9, -.5), (2.5, -.3), (-4.4, -1.9)):
        h.round_at((x, 0, z), [(.16, 0), (.24, .3), (.2, .3)], paint.MUD.dyed(.85, .55, .4), 8)
        for t in (0, 90):
            leaves(h, x, .25, z, .6, .7, t, tint=(.85, 1.05, .6))
    jar(h, 1.6, -2.0, .85)
    return h


def second_crop():
    """Three little houses around a great bed of cassava."""
    h = House(156)
    hut(h, 0, -4.3, 1.65, 2.6, 5.3, paint.DROPS, (150, -150), 1.6, .7, 3, 10, .85, door=(1.15, 2.0))
    hut(h, -3.1, -4.4, 1.15, 2.0, 4.0, paint.GREEN_FOOT, (0, 100, -120), 1.25, .58, 2, 8, .7)
    mud_house(h, 1.9, -5.5, 4.3, -3.2, 2.5, front=((1.2, 1.6),), right=((1.1, 1.6),), back=((1.2, 1.6),), every=.8)
    with h.at(3.1, 2.5, -4.35):
        hut(h, 0, 0, .9, .8, 2.3, None, (0,), .45, .4, 2, 8, .7, low=.25)
    bed(h, 1.1, -2.5, 4.6, .6, 4, high=.6)
    bed(h, -4.6, -2.5, -1.1, .6, 4, high=.6)
    basket(h, .85, -2.4, .36, .45, what=paint.MUD.dyed(.6, .38, .25))
    with h.at(-.95, 0, -2.35):
        for c in range(3):
            h.log((-.25 + .2 * c, .1, -.2), (-.2 + .2 * c, .08, .35), .09, paint.MUD.dyed(.6, .38, .25), paint.BONE, 7, .5)
    return h


HOUSES = {"drink-farm": drink_farm, "gamekeeper": gamekeeper, "gardening-centre": gardening_centre, "liana-cutter": liana_cutter, "rare-tree-cutter": rare_tree_cutter, "rare-trees": rare_trees, "second-crop": second_crop}
