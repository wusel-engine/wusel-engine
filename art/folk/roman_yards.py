# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Houses for the Romans of The Settlers II - 10th Anniversary after the rules of Widelands: where its peoples dig, burn,
hew and build. See `roman.py`."""
import math
import numpy as np
from kit import House, unit
import paint
from roman import STONE, arched, chimney, column, cornice, gabled, hipped, lattice, walls
from roman_country import cart, heap, leanto, mound, rails
from roman_town import BLACK_RIDGE, CLOTH, RED, WOOD, basket, shutters

MUD = paint.CLAY_WALL.dyed(.95, .66, .48)
WATER = paint.LAKE.dyed(.75, .95, 1.1)
GRASS = paint.MOSSY.dyed(.8, 1, .5)
QUICKLIME = paint.WHITE_MARBLE.dyed(1, 1, .97)
SLATE = paint.BLACK_TILES.dyed(.85, .95, 1.15)
SCRAP = paint.IRON.dyed(.85, .88, .95)
GOLDEN = paint.GILDED.of(fine=200)


# Parts of houses

def block(h, x, z, w, d, eaves, ridge, door=None, along="x", tiles=paint.TILES, band=paint.BAND, wall=paint.PLASTER, front=(), right=(), back=(), left=(), gaps=(), over=.45, ends=(.35, .35),
          sides="frbl", hip=None, low=-.3):
    """A house of one piece. `door`: where in the front wall counted from its left end, how wide, how high, with which picture (none: a round one).
    Windows: where in their wall, how high up, `s` for one with shutters, how wide. `hip`: half as long as its ridge, when its roof rises from all sides."""
    holes = list(gaps) + ([h.gap(*door[:3])] if door else [])
    top = None if hip is not None else ridge - .06
    walls(h, w, d, eaves, x, z, holes, band=band, paint_=wall, sides=sides, low=low, peaks=(None, top, None, top) if along == "x" else (top, None, top, None))
    crest = BLACK_RIDGE if tiles.picture == paint.BLACK_TILES.picture else paint.RIDGE
    if hip is not None:
        hipped(h, w, d, eaves, ridge, hip, x, z, over=over, paint_=tiles, crest=crest)
    elif along == "x":
        gabled(h, x - w, x + w, d, eaves, ridge, z=z, ends=ends, over=over, paint_=tiles, crest=crest)
    else:
        gabled(h, z - d, z + d, w, eaves, ridge, x=x, along="z", ends=ends, over=over, paint_=tiles, crest=crest)
    l, r, f, b = x - w, x + w, z + d, z - d
    for (p, q, windows) in (((l, f), (r, f), front), ((r, f), (r, b), right), ((r, b), (l, b), back), ((l, b), (l, f), left)):
        with h.on(p, q):
            for at, y, *more in windows:
                if more and more[0] == "s":
                    shutters(h, at, y, *(more[1:] or (.8,)))
                else:
                    lattice(h, at, y, *more)
    if door:
        with h.on((l, f), (r, f)):
            if len(door) > 3:
                h.door(*door)
            else:
                arched(h, *door)


def arch(h, middle, wide, high, deep=1.2, low=0.0, stone=STONE, inside=paint.HOLLOW, thick=.24, rise=None):
    """An opening with a round head in the wall one works on, without a door; its hole is `gap(…)` with the same numbers."""
    rise = wide / 2 if rise is None else rise
    h.hollow(middle - wide / 2, low, middle + wide / 2, low + high, deep, inside)
    a = np.linspace(math.pi, 0, 9)
    line = [(-wide / 2, 0)] + [(math.cos(q) * wide / 2, high - rise + math.sin(q) * rise) for q in a] + [(wide / 2, 0)]
    for k, (p, q) in enumerate(zip(line, line[1:])):
        h.beam((middle + p[0], low + p[1], .0), (middle + q[0], low + q[1], .0), .26, thick, stone.dyed(*(3 * ((.9, 1)[k % 2],))), stone)
        if 0 < k < len(line) - 2:
            corner = (math.copysign(wide / 2, p[0] + q[0]), high)
            three = [(middle + v[0], low + v[1], .012) for v in (corner, q, p)]
            if np.cross(np.subtract(three[1], three[0]), np.subtract(three[2], three[0]))[2] < 0:
                three = three[::-1]
            h.face(three, [stone.at(.5 + (v[0] - middle) / stone.wide, (v[1] - low) / stone.high) for v in three], stone.picture, stone.tint)


def open_shed(h, l, r, k, f, eaves, ridge, tiles=paint.TILES, wall=True, posts=3):
    """A roof on posts along x; `wall`: boards at its back."""
    z, d = (k + f) / 2, (f - k) / 2
    for c in (k, f):
        for n in range(posts):
            a = l + (r - l) * n / (posts - 1)
            h.beam((a, -.2, c), (a, eaves, c), .22, .22, WOOD, closed=False)
        h.beam((l - .15, eaves - .05, c), (r + .15, eaves - .05, c), .2, .22, WOOD)
    for a in (l, r):
        h.beam((a, eaves - .05, k), (a, eaves - .05, f), .18, .2, WOOD)
        h.beam((a, eaves, z), (a, ridge - .1, z), .16, .16, WOOD, closed=False)
    if wall:
        h.box((l, -.2, k - .06), (r, eaves - .1, k + .06), paint.UP.dyed(.8, .72, .64))
    gabled(h, l, r, d, eaves, ridge, z=z, ends=(.3, .3), over=.4, paint_=tiles, crest=BLACK_RIDGE if tiles.picture == paint.BLACK_TILES.picture else paint.RIDGE)


def pond(h, x, z, rx, rz, y=.1, stones=18, water=WATER, sides=20, seed=3):
    """Water with stones around it."""
    a = np.linspace(0, 2 * math.pi, sides, endpoint=False)
    h.face([(x + math.sin(q) * rx, y, z + math.cos(q) * rz) for q in a], [water.at(.5 + math.sin(q) * .48, .5 - math.cos(q) * .48) for q in a], water.picture, water.tint)
    for k in range(stones):
        q = 2 * math.pi * (k + h.rnd(-.15, .15)) / stones
        h.stone(x + math.sin(q) * (rx + .12), y + .02, z + math.cos(q) * (rz + .12), h.rnd(.26, .4), paint.BOULDERS, seed=seed * 31 + k)


def fish(h, x, y, z, turn=0.0, size=1.0, tint=(1, 1, 1), hangs=False):
    """Its head to the right, or up when it hangs."""
    a = paint.FISH
    with h.at(x, y, z, turn=turn, roll=90 if hangs else 0, size=size):
        line = [(.42, 0, 0), (.2, .13, .05), (-.15, .1, .04), (-.34, .02, 0), (-.15, -.1, .04), (.2, -.13, .05)]
        for s in (1, -1):
            p = [(u, v, w * s) for u, v, w in line][::-s]
            h.face(p, [a.at(.5 + u, .5 + v * 3.2) for u, v, _ in p], a.picture, tint, [(0, 0, s)] * 6)
            t = [(-.3, 0, .01 * s), (-.5, .14, .01 * s), (-.46, 0, .01 * s), (-.5, -.14, .01 * s)][::s]
            h.face(t, [a.at(.3 + u * .3, .5 + v) for u, v, _ in t], a.picture, tuple(.8 * c for c in tint))


def wheelbarrow(h, x, z, turn=0.0, what=None):
    with h.at(x, 0, z, turn=turn):
        h.wheel(0, .28, .85, .28, turn=90, spokes=4)
        for s in (-1, 1):
            h.beam((s * .1, .28, .85), (s * .34, .62, -1.1), .08, .08, paint.BEAM)
            h.beam((s * .3, -.05, -.45), (s * .28, .5, -.4), .08, .08, paint.BEAM)
        h.box((-.36, .48, -.5), (.36, .56, .5), paint.BOARDS, bottom=True)
        for s in (-1, 1):
            h.box((s * .36 - .03, .5, -.5), (s * .36 + .03, .84, .5), paint.BOARDS)
            h.box((-.36, .5, s * .5 - .03), (.36, .84, s * .5 + .03), paint.BOARDS)
        if what is not None:
            heap(h, 0, 0, .44, .5, what, .6, 7)


def spade(h, x, z, turn=0.0, lean=-14.0, y=0.0):
    with h.at(x, y, z, turn=turn, lean=lean):
        h.log((0, .3, 0), (0, 1.65, 0), .045, paint.BRIGHT, sides=5)
        h.beam((-.16, 1.65, 0), (.16, 1.65, 0), .07, .07, paint.BRIGHT)
        h.box((-.17, -.1, -.02), (.17, .4, .02), paint.IRON)


def pickaxes(h, x, y, z, size=1.0):
    """Two crossed ones, a miners' sign."""
    with h.at(x, y, z, size=size):
        for s in (-1, 1):
            h.beam((s * .55, -.55, .04 * s), (-s * .5, .5, .04 * s), .1, .1, paint.BRIGHT)
            h.beam((-s * .82, .3, .04 * s), (-s * .5, .5, .04 * s), .09, .1, paint.IRON)
            h.beam((-s * .5, .5, .04 * s), (-s * .22, .78, .04 * s), .09, .1, paint.IRON)


def bundle(h, a, b, r=.2, what=paint.REED.of(fine=110)):
    """Reeds or twigs tied twice."""
    a, b = np.asarray(a, float), np.asarray(b, float)
    h.log(a, b, r, what, what, 7, .9)
    d = unit(b - a)
    long = np.linalg.norm(b - a)
    for t in (.25, .7):
        h.log(a + d * (t * long - .05), a + d * (t * long + .05), r * 1.08, paint.ROPE, paint.ROPE, 7)


# What is dug

def clay_pit():
    """A hole full of wet clay, steps of planks lead down to it; the house keeps its tools under a low roof."""
    h = House(107)
    block(h, .6, -4.3, 2.2, 1.75, 3.1, 4.9, (1.6, 1.2, 2.15), tiles=paint.TILES, band=None, wall=MUD.dyed(1.05, 1.25, 1.35), front=((3.3, 1.4, "s"),), right=((1.1, 1.5), (2.4, 1.5)), back=((1.2, 1.5), (3.0, 1.5)), left=((1.7, 1.5),))
    door = list(h.entry)
    door[0] = 0
    chimney(h, 2.0, 3.6, -5.1, 2.0, .7)
    with h.at(3.9, 0, -4.2):
        leanto(h, -1.05, 1.1, -1.5, 2.7, 3.0, 2.2)
        h.box((-1.05, -.2, -1.55), (1.1, 2.9, -1.4), paint.UP.dyed(.8, .72, .64))
        for k in range(3):
            for j in range(4):
                h.box((-.85 + .55 * k, .2 * j, -.95), (-.4 + .55 * k, .2 * j + .18, -.1), MUD.dyed(*(3 * (h.rnd(.85, 1.1),))))
        spade(h, .85, .9, -20)
        spade(h, .5, 1.1, 15, -18)
    # The pit: a wall of earth around it, clay inside, water at its bottom
    x, z = -2.3, .1
    with h.at(x, 0, z, size=1.0):
        h.round([(2.45, -.25), (2.2, .28), (1.95, .42), (1.7, .36), (1.45, .06)], MUD, 18, repeat=5, wild=.05)
        h.ring(.75, 1.5, .09, MUD.dyed(.8, .75, .72), 18)
        h.disc(.85, .1, paint.LAKE.dyed(.95, .75, .6), 14)
        for a, r, s in ((40, 1.15, .3), (130, 1.1, .24), (215, 1.2, .33), (300, 1.0, .22), (5, 1.9, .28), (265, 1.95, .3)):
            q = math.radians(a)
            h.stone(math.sin(q) * r, .2 if r < 1.5 else .42, math.cos(q) * r, s, MUD.dyed(.9, .85, .85), seed=a)
        # A plank over its rim
        h.beam((1.0, .2, -.3), (2.75, .5, -.75), .55, .08, paint.BOARDS)
        for t in (.2, .4, .6, .8):
            h.beam((1.0 + 1.75 * t - .1, .28 + .3 * t, -.3 - .45 * t - .27), (1.0 + 1.75 * t + .1, .28 + .3 * t, -.3 - .45 * t + .27), .08, .05, paint.BEAM)
        spade(h, -.55, .95, 30, 10, .1)
        # A hoist: three poles, a bucket on its rope
        for a in (20, 140, 260):
            q = math.radians(a)
            h.log((math.sin(q) * 1.75, .2, math.cos(q) * 1.75), (math.sin(q) * .08, 3.3, math.cos(q) * .08), .08, paint.BEAM, sides=6)
        h.round_at((0, 3.05, 0), [(.14, 0), (.16, .1), (.14, .2)], paint.ROPE, 7)
        with h.moving("work", "slide", (0, 0, 0), (0, 1, 0), .9, 5):
            h.string((0, 1.15, 0), (0, 3.1, 0), .06, paint.ROPE)
            h.round([(.2, .6), (.28, 1.0)], paint.UP.of(fine=130), 9, repeat=2)
            h.disc(.26, .97, MUD, 9)
            for s in (-1, 1):
                h.string((s * .27, 1.0, 0), (0, 1.2, 0), .04, paint.IRON)
    wheelbarrow(h, 1.9, -.2, -70, MUD)
    heap(h, 3.4, -.6, .95, .75, MUD)
    heap(h, 2.95, .35, .6, .45, MUD.dyed(.9, .85, .8))
    h.bush(-1.9, -2.5, .55)
    h.bush(-2.7, -2.8, .7, (.9, 1, .7))
    h.entry = door
    return h


def coal_burner():
    """Logs burn to coal under earth, smoke comes out of holes; the house has a great chimney at its end."""
    h = House(108)
    block(h, -.5, -4.4, 2.5, 1.8, 3.3, 5.2, (2.5, 1.2, 2.15), tiles=paint.RED_TILES, front=((.9, 1.4, "s"), (4.15, 1.4, "s")), left=((1.1, 1.5), (2.5, 1.5)), back=((1.2, 1.5), (3.8, 1.5)))
    door = list(h.entry)
    # The chimney beside the house with its own fire
    x, z = 2.85, -4.3
    h.box((x - .85, -.3, z - .95), (x + .85, 1.9, z + .95), paint.BRICKS)
    h.box((x - .95, 1.9, z - 1.05), (x + .95, 2.1, z + 1.05), STONE)
    chimney(h, x, 2.1, z, 4.5, 1.15, paint.BRICKS)
    with h.on((x - .85, z + .95), (x + .85, z + .95)):
        h.panel(.4, .05, 1.3, 1.0, paint.EMBERS, .03, fit=True)
        for p, q in (((.3, 0), (.3, 1.05)), ((1.4, 0), (1.4, 1.05)), ((.2, 1.1), (1.5, 1.1))):
            h.beam((*p, .06), (*q, .06), .2, .2, STONE, STONE)
    h.burst("fire", (x, .4, z + 1.15))
    # The heap of earth, open at one side so that one sees the logs
    with h.at(-2.6, 0, .15):
        earth = paint.MOSSY.dyed(.62, .5, .36)
        line = [(1.95, -.15), (1.85, .45), (1.5, 1.05), (.95, 1.5), (.35, 1.72), (0, 1.72)]
        h.round(line, earth, 18, repeat=4, half=(75, 360 + 15), wild=.035)
        for k in range(8):
            a = math.radians(18 + 54 * k / 7)
            lean = (math.sin(a) * .5, 1.35, math.cos(a) * .5)
            h.log((math.sin(a) * 1.6, -.05, math.cos(a) * 1.6), lean, .17, paint.BARK, sides=6)
        for k in range(5):
            a = math.radians(24 + 42 * k / 4)
            h.log((math.sin(a) * 1.2, .9, math.cos(a) * 1.2), (math.sin(a) * .3, 1.75, math.cos(a) * .3), .14, paint.BARK.dyed(.5, .5, .5), sides=6)
        for a, y, r in ((150, .75, 1.72), (-60, .6, 1.8), (-110, .95, 1.6)):
            q = math.radians(a)
            h.stone(math.sin(q) * r, y, math.cos(q) * r, .2, paint.HOLLOW.dyed(.3, .3, .3))
        h.burst("smoke", (0, 1.8, 0))
        h.burst("smoke", (-1.2, 1.1, .8), 1.0)
    # Logs and coal
    with h.at(4.3, 0, -1.5, turn=82):
        h.pile(0, 0, 2.1, .2, 4, 5)
    heap(h, 1.9, .6, .85, .65, paint.CARBON.of(fine=90))
    basket(h, 2.95, .8, paint.CARBON.of(fine=90), .38)
    basket(h, 3.55, .3, paint.CARBON.of(fine=90), .36)
    h.log((.95, 1.3, .95), (1.5, .2, .65), .045, paint.BRIGHT, sides=5)
    h.box((1.35, .1, .45), (1.75, .16, .85), paint.IRON)
    with h.at(-4.25, 0, -2.2):
        h.log((0, -.1, 0), (0, .6, 0), .38, sides=9)
        h.log((.1, .6, .1), (.55, 1.25, .2), .045, paint.BRIGHT, sides=5)
        h.beam((-.08, .62, .0), (.2, .78, .14), .2, .06, paint.IRON)
    h.entry = door
    return h


def deep_mine():
    """A shaft goes down from the top of a hill, a wheel under a roof winds its rope; below stand a gate and a pillar with the miners' sign."""
    h = House(109)
    rock = paint.GREEN_ROCK.dyed(.95, .95, .9)
    mound(h, 0, -4.0, 4.1, 3.4, rock, 1.35, 2.2)
    with h.at(0, 0, -.6):
        h.hollow(-.95, 0, .95, 2.35, 1.9, paint.DARK_UP.dyed(.5, .42, .36))
        for c in (.05, -.9):
            for s in (-1, 1):
                h.beam((s * .9, -.1, c), (s * .9, 2.2, c), .26, .26, paint.BEAM, closed=False)
            h.beam((-1.25, 2.3, c), (1.25, 2.3, c), .28, .28, paint.BEAM)
        for s in (-1, 1):
            h.box((min(s * 1.02, s * 1.7), -.3, -.7), (max(s * 1.02, s * 1.7), 2.2, .0), paint.PALE_BLOCKS)
        gabled(h, -1.5, .55, 1.6, 2.5, 3.2, along="z", ends=(0, .1), over=.2)
        h.face([(-1.5, 2.5, .3), (1.5, 2.5, .3), (0, 3.15, .3)], [paint.UP.at(0, 0), paint.UP.at(1, 0), paint.UP.at(.5, .4)], paint.UP.picture, (.8, .72, .64))
    # The winding house on the top
    with h.at(0, 3.3, -4.0):
        h.round([(1.95, -.5), (1.9, .12)], paint.COBBLES, 12, repeat=5)
        h.ring(.65, 1.92, .12, paint.FLAGS, 12)
        h.disc(.7, .1, paint.HOLLOW.dyed(.25, .25, .25), 12)
        for a in (-1.35, 1.35):
            for c in (-1.2, 1.2):
                h.beam((a, 0, c), (a, 2.75, c), .22, .22, WOOD, closed=False)
                h.beam((a, 2.0, c), (a * .5, 2.7, c), .13, .13, WOOD)
        for c in (-1.2, 1.2):
            h.beam((-1.6, 2.72, c), (1.6, 2.72, c), .2, .2, WOOD)
        for a in (-1.35, 1.35):
            h.beam((a, 2.72, -1.5), (a, 2.72, 1.5), .2, .2, WOOD)
        hipped(h, 1.55, 1.4, 2.85, 4.35, .3, over=.5)
        for s in (-1, 1):
            h.beam((s * .85, .1, -.55), (s * .85, 1.45, 0), .15, .15, WOOD)
            h.beam((s * .85, .1, .55), (s * .85, 1.45, 0), .15, .15, WOOD)
        with h.moving("work", "spin", (0, 1.4, 0), (1, 0, 0), 360, 5):
            h.log((-1.0, 1.4, 0), (1.25, 1.4, 0), .1, paint.BEAM, sides=7)
            h.log((-.5, 1.4, 0), (.35, 1.4, 0), .24, paint.ROPE.of(fine=60), paint.LOG_END, 9)
            h.wheel(1.2, 1.4, 0, .85, turn=90, spokes=8)
        h.string((0, .05, .22), (0, 1.4, .24), .07, paint.ROPE)
    # A way of planks up to it
    for k in range(9):
        a = math.radians(64 - 7 * k)
        r = 4.05 - .27 * k
        h.box((math.sin(a) * r - .42, .05 + .37 * k, -4.0 + math.cos(a) * r - .2), (math.sin(a) * r + .42, .22 + .37 * k, -4.0 + math.cos(a) * r + .24), paint.BOARDS)
    # The pillar
    with h.at(3.45, 0, .55):
        h.box((-.62, -.2, -.62), (.62, .3, .62), STONE)
        column(h, 0, 0, 3.5, .27, .3)
        h.box((-.3, 3.8, -.3), (.3, 4.0, .3), STONE)
        pickaxes(h, 0, 4.55, 0, .95)
        for a, r, s in ((20, .9, .32), (80, 1.0, .26), (150, .95, .3), (-60, .9, .34), (-130, 1.0, .25)):
            q = math.radians(a)
            h.stone(math.sin(q) * r, .1, math.cos(q) * r, s, (paint.LUMPS, paint.RUST.dyed(1.2, 1, .8))[a % 40 == 0], seed=a + 200)
    rails(h, -2.1, 2.0)
    cart(h, 0, 1.2, 4, paint.LUMPS)
    heap(h, -2.5, .8, .95, .7, paint.LUMPS)
    heap(h, -3.6, .2, .7, .5, paint.RUST.dyed(1.25, 1, .8))
    for x, y, z, s in ((-2.7, .5, -1.35, .7), (2.8, .5, -1.45, .65), (-4.0, .4, -2.9, .7), (4.1, .4, -4.3, .75), (-3.6, .35, -6.2, .7), (.5, .4, -8.0, .8), (-1.9, 2.5, -2.4, .5)):
        h.stone(x, y, z, s, paint.BOULDERS, seed=int(abs(x) * 10) + 90)
    h.bush(-3.4, -1.2, .6)
    h.bush(3.75, -2.2, .65, (.9, 1, .7))
    h.bush(-1.6, -7.3, .7)
    h.entry = [0, 0, -.1]
    return h


# What is burnt, hewn and sorted

def lime_kiln():
    """A round kiln, filled from above; white lime lies before it, the grey stone it is made of beside it."""
    h = House(110)
    block(h, .5, -4.2, 2.3, 1.8, 3.3, 5.1, (1.8, 1.2, 2.15), wall=paint.COBBLES.dyed(1.1, 1.08, 1.0), band=None, front=((3.5, 1.4, "s"),), right=((1.1, 1.5), (2.5, 1.5)), back=((1.2, 1.5), (3.3, 1.5)))
    door = list(h.entry)
    with h.at(-2.95, 0, -3.3):
        stone = paint.STONES
        h.round([(1.85, -.3), (1.75, .5), (1.5, 2.6), (1.4, 3.6)], stone, 16, repeat=5)
        h.round([(1.55, 3.55), (1.6, 3.65), (1.6, 3.9), (1.1, 3.9), (1.05, 3.5)], STONE.dyed(.85, .84, .82), 16, repeat=5)
        h.disc(1.08, 3.6, paint.EMBERS.of(fine=40), 14)
        h.burst("fire", (0, 3.7, 0))
        h.burst("smoke", (0, 4.2, 0))
        h.round([(1.68, 1.3), (1.66, 1.5)], STONE, 16, repeat=5)
        # Its mouth
        with h.at(0, 0, 1.55):
            h.box((-.85, -.2, -.5), (-.42, 1.35, .35), stone)
            h.box((.42, -.2, -.5), (.85, 1.35, .35), stone)
            h.box((-.95, 1.2, -.5), (.95, 1.55, .42), STONE)
            h.panel(-.42, .0, .42, 1.2, paint.EMBERS, .12, fit=True)
            h.burst("fire", (0, .35, .3))
    # A ramp of planks to its top
    h.beam((-1.6, 3.85, -4.0), (-2.5, 3.75, -3.6), .8, .1, paint.BOARDS)
    for x, z in ((-1.55, -4.35), (-1.55, -3.65)):
        h.beam((x, 3.2, z), (x, 4.7, z), .1, .1, WOOD)
    with h.at(3.95, 0, -4.2):
        leanto(h, -1.0, 1.1, -1.5, 2.9, 3.1, 2.25)
        h.box((-1.0, -.2, -1.55), (1.1, 3.0, -1.4), paint.UP.dyed(.8, .72, .64))
        for a, c in ((-.5, -.8), (.15, -.9), (.75, -.7), (-.2, -.2)):
            h.sack(a, c, .36, .72, paint=paint.SACK.dyed(1.2, 1.2, 1.2))
        h.sack(.2, -.5, .34, .66, .6, paint.SACK.dyed(1.2, 1.2, 1.2))
    heap(h, 1.7, .4, 1.15, .85, QUICKLIME)
    heap(h, 2.75, -.25, .7, .5, QUICKLIME)
    spade(h, 1.35, 1.25, 10, -24)
    for x, z, s in ((-4.7, -1.0, .55), (-3.95, -.5, .42), (-4.5, -.1, .36), (-3.3, .1, .3), (-4.3, -.75, .4)):
        h.stone(x, s * .5, z, s, paint.GREY_ROCK.of(fine=40), seed=int(abs(x) * 20))
    h.stone(-4.3, .85, -.75, .36, paint.GREY_ROCK.of(fine=40), seed=8)
    wheelbarrow(h, -1.9, .55, 25, paint.GREY_ROCK.of(fine=60))
    for k in range(3):
        with h.at(-1.55, 0, -1.75 + .0 * k):
            h.log((-.45 + .3 * k, .14, -.3), (-.4 + .3 * k, .14, .9), .13, paint.BARK, sides=6)
    h.bush(3.6, -.9, .5)
    h.entry = door
    return h


def statue(h, x, z, y=0.0, size=1.0, turn=0.0):
    """Somebody of marble, wrapped in a long cloth."""
    m = paint.WHITE_MARBLE
    with h.at(x, y, z, turn=turn, size=size):
        h.round([(.34, 0), (.3, .5), (.26, 1.0), (.3, 1.3), (.28, 1.55), (.1, 1.66), (.09, 1.76)], m, 9, repeat=2)
        h.ball(0, 1.92, .02, .18, m, 8, 5, 1.15)
        h.log((-.27, 1.5, 0), (-.36, 1.15, .1), .08, m, m, 6)
        h.log((-.36, 1.15, .1), (-.05, 1.05, .3), .07, m, m, 6)
        h.log((.27, 1.5, 0), (.4, 1.75, .12), .08, m, m, 6)
        h.log((.4, 1.75, .12), (.42, 2.1, .2), .065, m, m, 6)
        h.log((-.3, 1.52, .12), (.2, .75, .28), .07, m, m, 6)


def stonemason():
    """Marble under a roof on columns: blocks, a pillar that lies ready, a statue almost done."""
    h = House(111)
    block(h, -1.4, -3.9, 1.9, 2.1, 5.0, 6.7, (1.4, 1.25, 2.2), along="z", tiles=paint.RED_TILES, front=((2.9, 1.45, "s"), (1.0, 3.4), (2.7, 3.4)), left=((1.1, 1.5), (3.0, 1.5), (1.1, 3.4), (3.0, 3.4)), back=((1.0, 1.6), (2.8, 1.6), (1.9, 3.5)))
    door = list(h.entry)
    door[0] = 0
    cornice(h, 1.9, 2.1, 2.9, -1.4, -3.9, .16, .12)
    l, r, k, f = .85, 4.6, -5.9, -2.1
    h.box((l, -.3, k), (r, .06, f + .3), paint.COBBLES, top=paint.FLAGS)
    h.wall((r, k), (l, k), 3.1, paint.PLASTER, 0)
    h.wall((l, k + .3), (r, k + .3), 3.1, paint.PLASTER.dyed(.9, .9, .9), 0)
    for x in (1.1, 2.75, 4.35):
        column(h, x, f, 3.0, .22, .06, sides=8)
    h.box((r - .5, 0, k), (r, 3.05, k + .5), paint.PALE.of(fine=110))
    h.box((l, 3.0, f - .2), (r + .1, 3.3, f + .25), paint.WAVES.of(fine=150), bottom=True)
    gabled(h, l, r, 1.95, 3.3, 4.75, z=(k + f) / 2, ends=(-.1, .3), paint_=paint.TILES)
    h.face([(r, 3.2, f), (r, 3.2, k), (r, 4.65, (k + f) / 2)], [STONE.at(0, 0), STONE.at(.9, 0), STONE.at(.45, .6)], STONE.picture, STONE.tint)
    white = paint.WHITE_MARBLE
    h.box((1.4, 0, -5.3), (2.4, .9, -4.4), white)
    h.box((1.65, -.1, -.85), (2.65, .5, .15), white)
    statue(h, 2.15, -.35, .5, 1.15, -12)
    h.box((3.0, 0, -5.3), (4.0, 1.0, -4.4), white)
    h.box((3.05, 1.0, -5.2), (3.8, 1.55, -4.5), white.dyed(.92, .92, .95))
    with h.at(3.55, 0, -2.95, turn=14):
        h.box((-.6, 0, -.4), (.6, .7, .4), white.dyed(.95, .95, 1))
        h.beam((-.3, .74, .1), (.25, .78, -.1), .09, .09, paint.IRON)
        h.log((.2, .78, .22), (.45, .95, .0), .04, paint.BRIGHT, sides=5)
        h.box((.36, .86, -.12), (.56, 1.02, .1), paint.IRON)
    # A pillar lies on logs
    for x in (-3.9, -2.5):
        h.log((x, .12, .35), (x + .1, .12, 1.55), .12, paint.BARK, sides=6)
    with h.at(-4.55, .58, .95, roll=-90):
        h.round([(.36, 0), (.36, .2), (.3, .3), (.27, 2.5), (.34, 2.62), (.34, 2.8)], paint.GROOVES, 12, repeat=2)
        h.disc(.34, 2.8, white, 12)
        h.disc(.36, 0, white, 12, down=True)
    for x, z, s, t in ((1.5, .9, .55, 12), (3.2, -.75, .9, -14), (3.05, .55, .6, 30), (-4.1, -1.1, .8, 8), (4.35, .1, .7, 40)):
        with h.at(x, 0, z, turn=t):
            h.box((-s / 2, -.1, -s / 2), (s / 2, s * .8, s / 2), white.dyed(*(3 * (h.rnd(.9, 1),))))
    with h.at(3.15, .72, -.75, turn=8):
        h.box((-.33, 0, -.33), (.33, .5, .33), white)
    for k in range(12):
        h.stone(h.rnd(1.3, 4.6), .05, h.rnd(-.4, 1.6), h.rnd(.07, .17), white, seed=k + 60)
    h.bush(-3.75, -2.1, .6)
    h.entry = door
    return h


def recycling_centre():
    """Old iron and broken armour are sorted under an open roof and lie in heaps before it."""
    h = House(112)
    block(h, -1.5, -4.0, 2.0, 1.9, 4.6, 6.3, (1.5, 1.2, 2.15), along="z", tiles=paint.RED_TILES, band=None, wall=paint.BRICKS, front=((3.0, 1.4, "s"), (2.0, 3.3)), left=((1.0, 1.6), (2.8, 1.6)), back=((1.1, 1.6), (2.9, 1.6)))
    door = list(h.entry)
    door[0] = 0
    open_shed(h, .75, 4.5, -5.7, -2.4, 2.9, 4.4, paint.TILES)
    for a in (.75, 4.5):
        h.box((a - .06, -.2, -5.7), (a + .06, 1.3, -3.6), paint.BOARDS)
    # Bins with what has been sorted
    for k, (what, t) in enumerate(((SCRAP, "iron"), (GOLDEN, "gold"), (paint.COPPER, "copper"))):
        x = 1.45 + 1.15 * k
        h.box((x - .5, -.1, -5.3), (x + .5, .85, -5.2), paint.BOARDS)
        h.box((x - .5, -.1, -4.25), (x + .5, .7, -4.15), paint.BOARDS)
        for s in (-.5, .5):
            h.box((x + s - .05, -.1, -5.3), (x + s + .05, .85, -4.15), paint.BOARDS)
        for n in range(8):
            h.stone(x + h.rnd(-.3, .3), .62 + h.rnd(0, .25), -4.72 + h.rnd(-.35, .35), h.rnd(.13, .24), what, seed=n + 11 * k)
    # A bench with a great pair of shears that opens and closes
    with h.at(2.7, 0, -2.9):
        h.box((-.9, .72, -.35), (.9, .86, .35), paint.BOARDS, bottom=True)
        for s in (-.78, .78):
            h.beam((s, -.1, 0), (s, .74, 0), .14, .5, paint.BEAM, closed=False)
        h.beam((-.6, .95, 0), (.35, .95, 0), .1, .1, paint.IRON)
        with h.moving("work", "swing", (-.55, .97, 0), (0, 0, 1), 26, 1.4):
            h.beam((-.55, 1.0, 0), (.75, 1.06, 0), .1, .1, paint.IRON)
            h.log((.7, 1.06, 0), (1.15, 1.1, 0), .06, paint.BRIGHT, sides=6)
    # The heap: a helmet, a broken wheel, blades, a pot
    x, z = 2.7, .0
    heap(h, x, z, 1.25, .75, SCRAP.dyed(.8, .78, .76))
    for k in range(24):
        a, r = h.rnd(0, 6.28), h.rnd(.2, 1.2)
        p = np.array([x + math.sin(a) * r, .78 - .55 * r, z + math.cos(a) * r])
        if k % 5 == 1:
            with h.at(*p, turn=h.rnd(0, 360), lean=h.rnd(20, 70)):
                h.shield(0, 0, .3, 0, ((.6, .25, .18), (.75, .7, .6)))
        elif k % 2 == 0:
            d = h.rnd(0, 6.28)
            h.beam(p - (.1, .1, .1), p + (math.sin(d) * .55, h.rnd(.1, .6), math.cos(d) * .55), .13, .04, SCRAP.dyed(1.1, 1.1, 1.15) if k % 4 else paint.RUST.dyed(1.2, .95, .8))
        else:
            h.stone(*p, h.rnd(.12, .22), SCRAP if k % 4 else GOLDEN, seed=k + 40)
    with h.at(2.35, .62, .45, lean=35, turn=-20):
        h.round([(.27, 0), (.28, .18), (.18, .36), (0, .42)], SCRAP.dyed(1.15, 1.15, 1.2), 9, repeat=2)
        h.beam((0, .3, -.22), (0, .52, .15), .05, .16, CLOTH.dyed(*RED))
    h.wheel(3.75, .5, .25, .55, turn=-35, lean=-14)
    with h.at(-2.9, 0, -.95, turn=10):
        for j in range(4):
            for k in range(4 - j):
                h.box((-.95 + .5 * k + .25 * j, .24 * j, -.3), (-.5 + .5 * k + .25 * j, .24 * j + .22, .3), paint.BRICKS.dyed(*(3 * (h.rnd(.85, 1.1),))))
    with h.at(-3.0, 0, .55, turn=-16):
        h.box((-.6, 0, -.4), (.6, .5, .4), paint.GATE.of(fine=130), top=paint.HOLLOW.dyed(.4, .35, .3))
        for k in range(7):
            h.beam((-.4 + .13 * k, .35, h.rnd(-.2, .2)), (-.45 + .15 * k, h.rnd(.8, 1.15), h.rnd(-.3, .3)), .09, .03, paint.IRON)
    basket(h, 1.35, .75, GOLDEN, .34)
    h.barrel(4.75, -1.7, .38, .9, open=SCRAP)
    h.entry = door
    return h


# At the water

def diker():
    """Before the house lies a piece of dike with its stakes, as they build it at the shore."""
    h = House(113)
    block(h, .9, -4.2, 2.3, 1.7, 3.2, 5.0, (1.4, 1.2, 2.15), tiles=SLATE, band=None, wall=paint.BRICKS, front=((2.95, 1.4, "s"), (4.0, 1.4, "s")), right=((1.0, 1.5), (2.4, 1.5), (1.7, 3.2)), back=((1.2, 1.5), (3.3, 1.5)), left=((1.0, 1.5),))
    door = list(h.entry)
    door[0] = 0
    chimney(h, 2.4, 3.9, -4.9, 2.0, .7)
    # The dike runs to the front at the left, water before it
    k, f = -6.0, 2.1
    l = [(-2.0, -.1), (-2.75, .95), (-3.25, .95), (-4.1, -.1)]
    for (x0, y0), (x1, y1), what in zip(l, l[1:], (GRASS, GRASS.dyed(1.1, 1.1, 1), GRASS.dyed(.85, .9, .9))):
        h.flat([(0, 0), (f - k, 0), (f - k, math.hypot(x1 - x0, y1 - y0)), (0, math.hypot(x1 - x0, y1 - y0))], what, (x0, y0, f), (0, 0, -1), (x1 - x0, y1 - y0, 0))
    for z, s in ((f, 1), (k, -1)):
        p = [(x, y, z) for x, y in l]
        h.face(p if s < 0 else p[::-1], [MUD.at(.1 * c, .1 + .5 * y) for c, (x, y) in enumerate(l)][::1 if s < 0 else -1], MUD.picture, MUD.tint)
    h.box((-5.3, -.3, k), (-4.0, .06, f), MUD.dyed(.7, .7, .7), top=WATER)
    for n in range(13):
        z = k + .3 + (f - k - .6) * n / 12
        h.log((-4.0, -.3, z), (-3.95 + h.rnd(-.04, .04), .75 + h.rnd(-.08, .08), z), .11, paint.BARK, sides=6)
    for y in (.3, .55):
        h.beam((-3.86, y, k + .1), (-3.86, y, f - .1), .07, .1, paint.BRIGHT)
    for z in (-4.6, -2.3, -.1, 1.4):
        h.stone(-4.45, .05, z, h.rnd(.24, .36), paint.BOULDERS, seed=int(abs(z) * 10) + 70)
    for z in (-5.2, -1.2, .8):
        h.bush(-2.4 - h.rnd(0, .3), z, .3, (1, 1, .6), .4)
    # A mallet falls on a new stake
    with h.at(-3.0, .9, 1.5):
        h.log((0, -.2, 0), (0, .5, 0), .1, paint.BARK, sides=6)
        with h.moving("work", "slide", (0, 0, 0), (0, 1, 0), .5, 1.6):
            h.log((-.3, .62, 0), (.3, .62, 0), .17, paint.BEAM, sides=8)
            h.log((0, .62, 0), (.0, .66, .9), .045, paint.BRIGHT, sides=5)
    for j, n in ((0, 3), (1, 2), (2, 1)):
        for a in range(n):
            y, x = .22 + .36 * j, 2.9 + .44 * a + .22 * j
            bundle(h, (x - .1, y, -1.6), (x, y, .3), .21, paint.BARK.of(fine=120).dyed(1.1, .95, .75))
    wheelbarrow(h, -.9, .7, -60, GRASS.dyed(.8, .6, .5))
    h.pile(1.55, 1.1, 1.4, .12, 2, 4, turn=12)
    spade(h, 4.35, -1.1, -20)
    spade(h, 4.0, -.95, 10, -18)
    h.bush(3.7, -2.1, .55)
    h.entry = door
    return h


def reed_yard():
    """Reeds are tied to bundles and dried below a roof of them."""
    h = House(114)
    reed = paint.REED.of(fine=75, plain=True)
    block(h, .2, -4.1, 2.5, 1.8, 3.1, 5.3, (2.3, 1.2, 2.15), tiles=reed, over=.6, wall=paint.COBBLES.dyed(1.1, 1.08, 1), band=None, front=((.9, 1.4, "s"), (4.0, 1.4, "s")), right=((1.0, 1.5), (2.5, 1.5)), back=((1.2, 1.5), (3.7, 1.5)), left=((1.0, 1.5), (2.5, 1.5)))
    door = list(h.entry)
    # Bundles lean on a rail
    for s, x0 in ((1, 2.0),):
        h.beam((x0, 1.45, -.6), (x0 + 2.5, 1.45, -.6), .12, .12, WOOD)
        for x in (x0 + .1, x0 + 2.4):
            h.beam((x, -.1, -.6), (x, 1.5, -.6), .14, .14, WOOD)
        for k in range(5):
            x = x0 + .3 + .48 * k
            bundle(h, (x, 0, .05 + h.rnd(-.06, .06)), (x + h.rnd(-.08, .08), 2.0 + h.rnd(-.1, .2), -.75), .22)
    with h.at(-3.5, 0, -3.3):
        leanto(h, -1.0, .75, -1.5, 2.9, 2.9, 2.1, reed)
        for j, n in ((0, 4), (1, 3), (2, 2)):
            for k in range(n):
                bundle(h, (-.75 + .42 * k + .21 * j, .22 + .36 * j, -1.2), (-.75 + .42 * k + .21 * j, .22 + .36 * j, .9), .21)
    # Reeds stand in the wet at the left
    pond(h, -2.9, .75, 1.35, .85, .04, 9, WATER.dyed(.8, .85, .7), seed=5)
    a = paint.LEAVES
    for k in range(26):
        q, r = h.rnd(0, 6.28), h.rnd(.3, 1.3)
        x, z, high = -2.9 + math.sin(q) * r, .7 + math.cos(q) * r * .65, h.rnd(1.2, 2.0)
        sway = h.rnd(-.18, .18)
        green = CLOTH.dyed(h.rnd(.5, .68), h.rnd(.62, .76), .28)
        h.log((x, -.05, z), (x + sway, high, z + h.rnd(-.1, .1)), .035, green, green, 4, .6)
        if k % 2:
            h.log((x + sway * .9, high * .88, z), (x + sway * 1.05, high + .22, z), .07, paint.BARK.dyed(.75, .5, .35), paint.BARK, 5)
        for s in (-1, 1):
            p = [(x - .03, .1, z), (x + .05, .1, z), (x + s * .4, high * .8, z + .12)]
            h.face(p, [green.at(.1, .1), green.at(.2, .1), green.at(.15, .8)], green.picture, tuple(.9 * c for c in green.tint), [(0, .6, .8)] * 3, solid=False)
    # A bench to tie them on
    with h.at(1.5, 0, 1.0, turn=-10):
        for s in (-.55, .55):
            h.beam((s, -.05, -.3), (s, .75, .3), .09, .09, WOOD)
            h.beam((s, -.05, .3), (s, .75, -.3), .09, .09, WOOD)
        bundle(h, (-1.0, .62, 0), (1.0, .62, 0), .24)
    with h.at(.0, 0, 1.35, turn=35):
        bundle(h, (-.7, .2, 0), (.7, .2, 0), .2)
    h.bush(-1.9, -2.0, .5)
    h.entry = door
    return h


def boat(h, x, z, turn=0.0, y=0.0, long=4.6, wide=.85, whole=1.0, planks=paint.ALONG.dyed(.95, .8, .66), ribs=True):
    """An open boat, its bow to the front; `whole`: how far up its planks go."""
    with h.at(x, y, z, turn=turn):
        n = 9
        ts = np.linspace(-1, 1, n)
        half = [wide * (1 - abs(t) ** 2.4) + .03 for t in ts]
        keel = [.12 + .75 * abs(t) ** 3 for t in ts]
        top = [1.05 + .6 * abs(t) ** 2.2 for t in ts]
        line = lambda i, s, v: (s * half[i] * math.sin(min(v, 1) * math.pi / 2) ** .8, keel[i] + (top[i] - keel[i]) * v ** 1.3, ts[i] * long / 2 * (1 - .05 * (1 - v)))
        for s in (-1, 1):
            vs = [v for v in np.linspace(0, 1, 5) if v <= whole + .01]
            grid = [[line(i, s, v) for v in vs] for i in range(n)]
            h.grid(grid, planks.of(fine=90), flip=s < 0)
            h.grid([[(p[0] * .95, p[1] + .03, p[2] * .99) for p in row] for row in grid], planks.of(fine=90).dyed(.7, .65, .6), flip=s > 0)
            for i in range(n - 1):
                h.beam(line(i, s, vs[-1]), line(i + 1, s, vs[-1]), .1, .1, paint.BEAM)
            if ribs:
                for i in range(1, n - 1):
                    for v, w in ((0, .33), (.33, .66), (.66, 1)):
                        p, q = np.array(line(i, s, v)) * (.93, 1, 1) + (0, .05, 0), np.array(line(i, s, w)) * (.93, 1, 1) + (0, .05, 0)
                        h.beam(p, q, .1, .08, paint.BRIGHT, up=(0, 0, 1), closed=False)
        for i in range(n - 1):
            h.beam((0, keel[i] - .05, ts[i] * long / 2 * .95), (0, keel[i + 1] - .05, ts[i + 1] * long / 2 * .95), .14, .16, paint.BEAM)
        for s in (-1, 1):
            h.beam((0, .8, s * long / 2 * .95), (0, 1.95, s * long / 2 * 1.06), .14, .18, paint.BEAM)
        if whole > .9:
            for t in (-.9, .2, 1.1):
                h.beam((-wide * .85, .85, t), (wide * .85, .85, t), .3, .07, paint.BOARDS)


def ferry_yard():
    """Two arches through which boats are pulled; one lies on its stocks beside the house, its planks not all on yet."""
    h = House(115)
    block(h, .2, -4.4, 2.7, 1.9, 3.3, 5.1, None, tiles=paint.TILES, gaps=[h.gap(2.5, 1.9, 2.6), h.gap(4.45, 1.3, 2.3)], back=((1.3, 1.6), (4.0, 1.6)), left=((1.0, 1.6),), ends=(.35, -.1))
    with h.on((-2.5, -2.5), (2.9, -2.5)):
        arch(h, 2.5, 1.9, 2.6, 2.2, inside=paint.DARK_UP)
        arch(h, 4.45, 1.3, 2.3, 2.0, inside=paint.DARK_UP)
        lattice(h, .8, 1.5)
        h.round_at((.8, 2.55, .06), [(.3, 0), (.3, .1)], paint.ROPE, 10)
    block(h, 3.9, -5.2, 1.25, 1.7, 5.4, 6.8, None, along="z", tiles=paint.RED_TILES, front=((.7, 3.5), (1.8, 3.5)), right=((.9, 1.6), (2.5, 1.6), (.9, 3.6), (2.5, 3.6)), back=((1.25, 3.5),), over=.35)
    # A balcony on it
    h.box((2.7, 2.85, -3.5), (5.1, 3.0, -2.6), paint.BOARDS, bottom=True)
    for x in (2.85, 4.95):
        h.beam((x, 2.1, -3.5), (x, 2.85, -2.75), .14, .14, WOOD)
    h.fence([(2.75, -2.68), (5.05, -2.68)], .01, 3, 0)
    for x in np.linspace(2.78, 5.02, 6):
        h.beam((x, 3.0, -2.68), (x, 3.75, -2.68), .09, .09, WOOD, closed=False)
    h.beam((2.7, 3.78, -2.68), (5.1, 3.78, -2.68), .12, .1, WOOD)
    # The stocks
    x, z = -3.95, -.9
    for c in (-1.7, -.6, .5, 1.6):
        h.beam((x - .8, .1, z + c), (x + .8, .1, z + c), .22, .25, paint.BEAM)
    boat(h, x, z, 0, .22, 4.7, .9, .55)
    for s in (-1, 1):
        for c in (-1.1, .9):
            h.beam((x + s * 1.35, -.1, z + c), (x + s * .75, 1.0, z + c), .1, .1, WOOD)
    # Planks, ropes, tar
    with h.at(2.9, 0, -.4, turn=8):
        for j in range(3):
            for k in range(3):
                h.beam((-.95, .1 + .14 * j, -.35 + .36 * k), (.95, .1 + .14 * j, -.33 + .36 * k), .3, .1, paint.ALONG)
    with h.at(-1.9, 0, .3):
        h.round([(.5, 0), (.42, .5), (.45, .55)], paint.IRON, 10, repeat=2)
        h.disc(.42, .46, paint.HOLLOW.dyed(.2, .2, .2), 10)
    for s, t in ((1.0, 24), (1.55, -18)):
        h.log((4.55, .05, -1.9 + s * .3), (4.9, 2.5, -2.55 + s * .3), .045, paint.BRIGHT, sides=5)
    for y in (0, .1, .2):
        h.round_at((1.35, y, .75), [(.32, 0), (.37, .05), (.32, .1)], paint.ROPE, 10)
    h.disc(.01, 0, paint.ROPE, 5)
    h.barrel(4.3, .2, .38, .9)
    h.barrel(4.95, -.3, .36, .85)
    # A way of logs for the boats
    for k in range(5):
        h.log((-.95, .05, -2.0 + .75 * k), (.95, .05, -2.0 + .75 * k), .09, paint.BARK, sides=6)
    h.entry = [0, 0, -2.3]
    return h


HOUSES = {"clay-pit": clay_pit, "coal-burner": coal_burner, "deep-mine": deep_mine, "lime-kiln": lime_kiln, "stonemason": stonemason, "recycling-centre": recycling_centre, "diker": diker, "reed-yard": reed_yard,
          "ferry-yard": ferry_yard}
