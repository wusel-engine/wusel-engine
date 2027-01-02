# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Houses for the Romans of The Settlers II - 10th Anniversary after the rules of Widelands: where its soldiers live and
watch. See `roman.py`."""
import math
import numpy as np
from kit import House
import paint
from roman import STONE, arched, chimney, cornice, gabled, hipped, lattice
from roman_dark import brazier
from roman_town import BLACK_RIDGE, BLUE, CLOTH, RED, WOOD, crate, dummy, low_wall, standard, target, weapons
from roman_yards import SLATE, arch, block

KEEP, SHAFT = paint.WALLING, paint.GREY_WALL
CREAM = (.95, .88, .66)


# What they have in common

def pole(h, x, y, z, high=1.6, size=.8):
    """The owner's flag flies from it."""
    h.log((x, y - .1, z), (x, y + high, z), .07, paint.BEAM, sides=6)
    h.ball(x, y + high + .06, z, .11, paint.GILDED, 7, 4)
    h.flag(x, y + high, z, size)


def hanging(h, x, y, long=1.6, wide=.6, tint=RED, z=.07):
    """A cloth on the wall one works on, with a golden wreath."""
    c, gold = CLOTH.dyed(*tint), paint.GILDED.of(fine=220)
    h.beam((x - wide / 2 - .1, y, z + .03), (x + wide / 2 + .1, y, z + .03), .07, .07, paint.BEAM)
    p = [(x - wide / 2, y - long, z), (x, y - long - wide * .4, z), (x + wide / 2, y - long, z), (x + wide / 2, y, z), (x - wide / 2, y, z)]
    h.face(p, [c.at(0, .1), c.at(.3, 0), c.at(.6, .1), c.at(.6, 1), c.at(0, 1)], c.picture, c.tint)
    n, m = 10, (x, y - long * .5)
    for k in range(n):
        a, b = 2 * math.pi * k / n, 2 * math.pi * (k + 1) / n
        q = [(m[0] + math.cos(t) * r * wide, m[1] + math.sin(t) * r * wide, z + .015) for t, r in ((a, .2), (a, .32), (b, .32), (b, .2))]
        h.face(q, [gold.at(*v) for v in ((0, 0), (0, .5), (.5, .5), (.5, 0))], gold.picture, gold.tint)
    h.box((x - wide / 2, y - .14, z), (x + wide / 2, y - .05, z + .012), gold)


def square_tower(h, x, z, w, d, high, stone=KEEP, sides="frbl", slits=(), teeth=True, foot=.16, low=-.3, every=.85, ledge=True, holes=()):
    """Four walls with teeth on top. `slits`: on which wall, how far along, how high up. Returns where its top is."""
    l, r, f, b = x - w, x + w, z + d, z - d
    edge = {"f": ((l, f), (r, f)), "r": ((r, f), (r, b)), "b": ((r, b), (l, b)), "l": ((l, b), (l, f))}
    for s in sides:
        h.wall(*edge[s], high, stone, low, holes if s == "f" else ())
    if foot:
        for s in sides:
            p, q = edge[s]
            long = math.dist(p, q)
            with h.on(p, q):
                # A foot of stone that leaves room for the gate
                cuts = sorted((a, c) for a, _, c, _ in holes) if s == "f" else []
                at = -foot
                for a, c in cuts + [(long + foot, None)]:
                    if a - at > .05:
                        h.box((at, low, -.1), (a, .55, foot), paint.COBBLES)
                    at = c
    h.flat([(l, -f), (r, -f), (r, -b), (l, -b)], paint.FLAGS.dyed(.75, .75, .75), (0, high - .05, 0), (1, 0, 0), (0, 0, -1))
    o = .14 if ledge else 0
    if ledge:
        for s in sides:
            p, q = edge[s]
            with h.on(p, q):
                h.box((-o, high - .42, -.05), (math.dist(p, q) + o, high - .24, o), STONE)
    if teeth:
        out = {"f": ((l - o, f + o), (r + o, f + o)), "r": ((r + o, f + o), (r + o, b - o)), "b": ((r + o, b - o), (l - o, b - o)), "l": ((l - o, b - o), (l - o, f + o))}
        for p, q in out.values():
            with h.on(p, q):
                h.box((0, high - .24, -.3), (math.dist(p, q), high + .12, 0), stone)
            h.crenels(p, q, high + .1, .5, .3, every, stone)
    for s, a, y, *wide in slits:
        with h.on(*edge[s]):
            lattice(h, a, y, *(wide or (.36, .95)))
    return high


def portcullis(h, middle, wide, high, low=0.0, z=-.35):
    """Crossed iron bars in a gate, half drawn up."""
    for k in range(5):
        x = middle - wide / 2 + wide * (k + .5) / 5
        h.beam((x, low + high * .45, z), (x, low + high, z), .09, .09, paint.IRON, closed=False)
        h.round_at((x, low + high * .45 - .2, z), [(0, 0), (.07, .2)], paint.IRON, 4)
    for y in (.55, .78):
        h.beam((middle - wide / 2, low + high * y, z), (middle + wide / 2, low + high * y, z), .08, .08, paint.IRON)


# The houses

def barracks():
    """A long house for recruits with a raised hall over its gate."""
    h = House(116)
    block(h, -2.9, -4.0, 1.9, 1.9, 3.5, 5.0, tiles=paint.RED_TILES, front=((.9, 1.5), (2.1, 1.5), (3.1, 1.5)), left=((1.0, 1.5), (2.8, 1.5)), back=((1.0, 1.6), (2.6, 1.6)), ends=(.35, 0), sides="fbl")
    block(h, 2.9, -4.0, 1.9, 1.9, 3.5, 5.0, tiles=paint.RED_TILES, front=((.7, 1.5), (1.8, 1.5), (2.9, 1.5)), right=((1.0, 1.5), (2.8, 1.5)), back=((1.0, 1.6), (2.6, 1.6)), ends=(0, .35), sides="frb")
    block(h, 0, -3.9, 1.55, 2.3, 5.6, 6.9, tiles=paint.TILES, hip=.3, gaps=[h.gap(1.55, 1.6, 2.6)], front=((.55, 3.9), (1.55, 4.0), (2.55, 3.9)), right=((1.0, 4.2), (2.3, 4.2), (3.6, 4.2)), left=((1.0, 4.2), (2.3, 4.2), (3.6, 4.2)), back=((1.0, 3.8), (2.1, 3.8)), over=.5)
    cornice(h, 1.55, 2.3, 3.45, 0, -3.9, .18, .14)
    with h.on((-1.55, -1.6), (1.55, -1.6)):
        arch(h, 1.55, 1.6, 2.6, .7)
        h.hollow(.75, 0, 2.35, 2.6, .7)
        with h.moving("door", "swing", (.75, 0, -.5), (0, 1, 0), 100, .5):
            h.panel(.75, 0, 2.35, 2.55, paint.GREAT_GATE, -.5, fit=True)
    h.box((-1.0, -.3, -1.6), (1.0, .07, -.9), paint.FLAGS)
    for s in (-1, 1):
        with h.on((-4.8, -2.1), (4.8, -2.1)):
            hanging(h, 4.8 + s * 2.25, 3.25, 1.4, .55, RED if s < 0 else BLUE)
        standard(h, s * 1.55, -.9, high=3.2)
    # Shields above the gate and weapons beside it
    with h.on((-1.55, -1.6), (1.55, -1.6)):
        for s in (-1, 1):
            h.shield(1.55 + s * 1.15, 2.6, .3, .05)
    weapons(h, 3.4, -.9, 0, 2.0)
    weapons(h, -3.5, -.9, 0, 2.0)
    dummy(h, 3.3, 1.2, -25, spin=True)
    target(h, -3.3, 1.2, 25)
    h.panel_flat((-1.3, -.9), (1.3, 1.2), .03, paint.COBBLES)
    h.entry = [0, 0, -1.1]
    return h


def barrier():
    """Two towers of unlike height with a gate between them, and a piece of wall that goes on."""
    h = House(117)
    square_tower(h, -2.3, -2.9, 1.25, 1.5, 5.2, slits=(("f", 1.25, 3.2), ("l", 1.5, 1.6), ("l", 1.5, 3.4), ("b", 1.25, 3.2), ("f", .6, 1.5)))
    square_tower(h, 2.35, -3.1, 1.3, 1.6, 6.8, slits=(("f", 1.3, 4.9), ("r", 1.6, 1.6), ("r", 1.6, 3.2), ("r", 1.6, 4.9), ("b", 1.3, 4.6), ("l", 1.0, 5.4), ("f", 2.0, 1.5)))
    for s, x, z in ((-1, -3.55, -1.4), (1, 1.05, -1.5)):
        with h.on((x, z), (x + 2.5, z)):
            hanging(h, 1.25 if s < 0 else 1.05, 2.75 if s < 0 else 4.3, 1.35, .62)
    # The gate with its own little roof
    h.wall((-1.05, -2.0), (1.05, -2.0), 3.6, KEEP, -.3, holes=[h.gap(1.05, 1.6, 2.5)])
    h.wall((1.05, -4.2), (-1.05, -4.2), 3.6, KEEP, -.3)
    with h.on((-1.05, -2.0), (1.05, -2.0)):
        arch(h, 1.05, 1.6, 2.5, 1.9, inside=paint.STONES.dyed(.6, .6, .6))
        portcullis(h, 1.05, 1.6, 2.5)
        for q in (.45, 1.05, 1.65):
            lattice(h, q, 2.95, .26, .4)
    gabled(h, -1.05, 1.05, 1.15, 3.6, 4.7, z=-3.1, ends=(0, 0), over=.35)
    # The wall goes on to the left and breaks off
    for k, (x, high) in enumerate(((-3.83, 2.6), (-4.45, 2.1), (-5.0, 1.3))):
        h.box((x - .35, -.3, -3.6), (x + .35, high, -2.6), KEEP)
        if k < 2:
            h.box((x - .15, high - .02, -2.95), (x + .2, high + .45, -2.6), KEEP)
    for x, z, s in ((-5.5, -2.7, .45), (-5.3, -2.0, .32), (-4.7, -2.1, .36), (4.1, -2.0, .5), (4.2, -1.3, .3), (-3.9, -1.0, .4)):
        h.stone(x, s * .4, z, s, paint.BOULDERS, seed=int(abs(x) * 20))
    pole(h, 2.35, 6.8, -3.1, 2.0, .8)
    brazier(h, -1.5, -.6)
    weapons(h, 2.5, -.7, 0, 1.6)
    h.panel_flat((-1.2, -1.95), (1.2, .5), .03, paint.COBBLES)
    for x, z, r in ((-4.2, -1.7, .5), (3.9, -4.3, .6), (-3.4, -4.8, .55)):
        h.bush(x, z, r)
    h.entry = [0, 0, -1.6]
    return h


def citadel():
    """Walls between four towers, in their midst a keep with a hall at its side."""
    h = House(118)
    l, r, k, f = -4.3, 4.3, -9.6, -1.9
    for p, q, slits in (((l, f), (r, f), ()), ((r, f), (r, k), (2.3, 3.9, 5.5)), ((r, k), (l, k), (2.5, 4.3, 6.1)), ((l, k), (l, f), (2.3, 3.9, 5.5))):
        h.wall(p, q, 3.5, KEEP, -.3, holes=[h.gap(4.3, 1.9, 2.7)] if q == (r, f) else ())
        h.crenels(p, q, 3.5, .55, .4, .9, KEEP)
        with h.on(p, q):
            long = math.dist(p, q)
            h.flat([(-long, .0), (0, .0), (0, 3.5), (-long, 3.5)], KEEP.dyed(.8, .8, .8), (0, 0, -.55), (-1, 0, 0))
            h.box((0, 3.3, -.55), (long, 3.52, 0), paint.FLAGS)
            for a in slits:
                lattice(h, a, 1.6, .36, .95)
    h.panel_flat((l, k), (r, f), .04, paint.COBBLES)
    # The corners
    for x, z, high, s in ((l, f, 5.0, "fl"), (r, f, 5.0, "fr"), (r, k, 5.4, "br"), (l, k, 5.4, "bl")):
        square_tower(h, x, z, 1.05, 1.05, high, slits=[(c, 1.05, y) for c in s for y in (1.7, 3.4)], every=.8)
    # The gate
    for s in (-1, 1):
        square_tower(h, s * 1.6, f + .25, .6, .75, 4.5, slits=(("f", .6, 2.9, .3, .8),), every=.6)
    h.box((-1.05, 3.4, f - .4), (1.05, 4.0, f + .55), KEEP, bottom=True)
    h.crenels((-1.05, f + .55), (1.05, f + .55), 4.0, .45, .3, .7, KEEP)
    with h.on((l, f), (r, f)):
        arch(h, 4.3, 1.9, 2.7, .55)
        portcullis(h, 4.3, 1.9, 2.7)
        hanging(h, 4.3 + 2.65, 2.9, 1.3, .6)
        hanging(h, 4.3 - 2.65, 2.9, 1.3, .6)
    with h.on((-1.0, f + .55), (1.0, f + .55)):
        h.shield(1.0, 3.6, .33, .05, ((.16, .3, .62), CREAM))
    # The keep
    square_tower(h, -1.1, -6.9, 1.8, 1.7, 9.6, SHAFT, slits=[(s, a, y) for s in "frbl" for a in (1.0, 2.5) for y in (5.0, 7.3)], every=.9)
    cornice(h, 1.8, 1.7, 6.6, -1.1, -6.9, .2, .1)
    square_tower(h, -1.9, -7.7, .75, .75, 11.2, SHAFT, slits=(("f", .75, 10.0, .3, .6), ("l", .75, 10.0, .3, .6)), foot=0, low=9.5, every=.6)
    pole(h, -1.9, 11.2, -7.7, 1.9, 1.0)
    # The hall
    block(h, 2.0, -6.7, 1.3, 1.9, 6.0, 7.9, along="z", tiles=paint.RED_TILES.dyed(1, .78, .72), band=None, wall=KEEP, front=((.75, 4.1, .45), (1.85, 4.1, .45), (1.3, 6.1, .4)), right=((.9, 4.2, .45), (2.2, 4.2, .45), (3.2, 4.2, .45)), back=((1.3, 4.2, .45),))
    chimney(h, 2.7, 6.6, -7.9, 2.0, .7)
    for s in (-1, 1):
        brazier(h, s * 1.9, -.35)
        standard(h, s * 2.85, -.45, high=3.0)
    h.panel_flat((-1.4, f + .3), (1.4, .5), .03, paint.COBBLES)
    for x, z, s in ((-5.4, -3.2, .55), (-5.5, -6.0, .7), (5.5, -4.5, .6), (5.45, -7.3, .5), (3.9, -.35, .42), (-3.9, -.3, .5)):
        h.stone(x, s * .35, z, s, paint.BOULDERS, seed=int(abs(x * z) * 3))
    for x, z, r in ((-5.35, -4.6, .6), (5.4, -6.0, .65), (5.3, -3.4, .5), (-3.3, .1, .45)):
        h.bush(x, z, r)
    h.entry = [0, 0, -1.5]
    return h


def high_tower():
    """Square and high, four floors of brick on a foot of stone, a small house leans on it."""
    h = House(119)
    brick = paint.BRICKS.dyed(1.0, .82, .74)
    x, z, w = -.4, -3.6, 1.9
    square_tower(h, x, z, w, w, 9.8, brick, holes=[h.gap(w - x, 1.3, 2.3)], slits=[("f", a, y, .5) for a in (1.0, 2.8) for y in (3.5, 5.7, 7.8)] + [(s, a, y, .5) for s in "rbl" for a in (1.0, 2.8) for y in (1.5, 3.5, 5.7, 7.8)], every=.85, foot=.22)
    for y in (2.8, 5.0, 7.1):
        for p, q in (((x - w, z + w), (x + w, z + w)), ((x + w, z + w), (x + w, z - w)), ((x + w, z - w), (x - w, z - w)), ((x - w, z - w), (x - w, z + w))):
            with h.on(p, q):
                h.box((-.1, y, -.05), (2 * w + .1, y + .18, .1), STONE)
    with h.on((x - w, z + w), (x + w, z + w)):
        arched(h, w - x, 1.3, 2.3)
        for a in (.75, 3.05):
            h.shield(a, 2.15, .34, .05, ((.75, .2, .12), CREAM))
        hanging(h, 1.9, 6.75, 1.4, .6)
    door = list(h.entry)
    pole(h, x, 9.8, z, 2.1, 1.0)
    block(h, 2.75, -4.2, 1.2, 1.35, 2.7, 4.0, tiles=paint.BLACK_TILES, band=None, wall=paint.COBBLES, front=((1.2, 1.2, "s"),), right=((1.3, 1.3),), back=((1.2, 1.3),), ends=(-.1, .3), sides="frb")
    brazier(h, 1.75, -.9)
    weapons(h, -2.6, -1.0, 15, 1.5)
    crate(h, 3.3, -2.3, .7, turn=14)
    h.barrel(2.55, -2.35, .36, .85)
    h.bush(-2.9, -3.0, .55)
    h.bush(4.2, -3.1, .5)
    h.entry = door
    return h


def outpost():
    """A strong ground floor of stone, above it a gallery of wood below a broad roof."""
    h = House(120)
    x, z, w = .3, -3.7, 1.85
    square_tower(h, x, z, w, w, 3.9, holes=[h.gap(w - x, 1.3, 2.3)], slits=(("f", 3.1, 1.6), ("r", 1.0, 1.6), ("r", 2.7, 1.6), ("b", 1.85, 1.6), ("l", 2.7, 2.0)), teeth=False)
    with h.on((x - w, z + w), (x + w, z + w)):
        arched(h, w - x, 1.3, 2.3)
        hanging(h, 3.1, 3.4, .7, .5)
    door = list(h.entry)
    # The gallery runs around a room
    o = w + .75
    h.box((x - o, 3.8, z - o), (x + o, 4.0, z + o), paint.BOARDS, bottom=True)
    for turn in (0, 90, 180, 270):
        with h.at(x, 0, z, turn=turn):
            for a in (-1.6, 0, 1.6):
                h.beam((a, 3.0, w), (a, 3.8, o - .1), .16, .16, WOOD)
            h.beam((-o, 4.95, o - .08), (o, 4.95, o - .08), .14, .14, WOOD)
            for k in range(8):
                q = -o + .08 + (2 * o - .16) * k / 8
                h.box((q + .05, 4.0, o - .12), (q + .5, 4.75, o - .05), paint.UP)
            for a in (-o + .1, 0):
                h.beam((a, 4.0, o - .08), (a, 6.5, o - .08), .18, .18, WOOD, closed=False)
    for p, q in (((-1, 1), (1, 1)), ((1, 1), (1, -1)), ((1, -1), (-1, -1)), ((-1, -1), (-1, 1))):
        a, b = (x + p[0] * 1.5, z + p[1] * 1.5), (x + q[0] * 1.5, z + q[1] * 1.5)
        h.wall(a, b, 6.5, paint.PLASTER, 4.0)
        with h.on(a, b):
            for m in (.8, 2.2):
                lattice(h, m, 4.95, .5)
    hipped(h, o, o, 6.5, 8.3, 0, x, z, over=.45, paint_=SLATE, crest=BLACK_RIDGE)
    pole(h, x, 8.2, z, 1.6, .9)
    # A low house beside it
    block(h, -2.8, -4.3, 1.3, 1.4, 2.6, 3.8, tiles=paint.RED_TILES, front=((1.2, 1.1, "s"),), left=((1.4, 1.2),), back=((1.3, 1.3),), ends=(.3, -.1), sides="fbl")
    brazier(h, 2.3, -.9)
    low_wall(h, [(-4.1, -1.2), (-4.1, .3), (-2.0, .3)], .7, .3)
    weapons(h, -2.7, -1.6, 10, 1.5)
    crate(h, 3.0, -2.5, .7, turn=10)
    h.stone(3.2, .15, -3.8, .45, seed=4)
    h.bush(2.9, -1.5, .45)
    h.panel_flat((-1.0, -1.3), (1.0, .5), .03, paint.COBBLES)
    h.entry = door
    return h


def scaffold(h, x, z, w, top, high, tiles=paint.TILES, wood=WOOD, wide=.24, floors=2, ladder=None, roof=1.5):
    """A tower of four legs with crosses between them; on its top a place to watch from under a roof. `w`: half as wide at its foot, `top`: above."""
    with h.at(x, 0, z):
        legs = [(-1, 1), (1, 1), (1, -1), (-1, -1)]
        at = lambda c, y: np.array([c[0] * (w + (top - w) * y / high), y, c[1] * (w + (top - w) * y / high)])
        ys = [high * k / floors for k in range(floors + 1)]
        for n, c in enumerate(legs):
            e = legs[(n + 1) % 4]
            h.beam(at(c, -.3), at(c, high), wide, wide, wood, closed=False)
            for y0, y1 in zip(ys, ys[1:]):
                h.beam(at(c, y0 + .25), at(e, y1 - .15), .12, .14, wood)
                h.beam(at(e, y0 + .25), at(c, y1 - .15), .12, .14, wood)
                h.beam(at(c, y1 - .05), at(e, y1 - .05), .16, .18, wood)
        o = top + .4
        h.box((-o, high - .02, -o), (o, high + .16, o), paint.BOARDS, bottom=True)
        for turn in (0, 90, 180, 270):
            with h.at(turn=turn):
                for k in range(6):
                    q = -o + 2 * o * k / 6
                    h.box((q + .03, high + .16, o - .12), (q + 2 * o / 6 - .03, high + 1.0, o - .04), paint.UP.dyed(.95, .9, .85))
                h.beam((-o, high + 1.05, o - .08), (o, high + 1.05, o - .08), .14, .12, wood)
                h.beam((-o + .08, high, o - .08), (-o + .08, high + 2.35, o - .08), .18, .18, wood, closed=False)
                h.beam((-o, high + 2.35, o - .08), (o, high + 2.35, o - .08), .16, .18, wood)
        if tiles:
            hipped(h, o, o, high + 2.4, high + 2.4 + roof, 0, over=.45, paint_=tiles, crest=BLACK_RIDGE if tiles.picture == paint.BLACK_TILES.picture else paint.RIDGE)
        if ladder is not None:
            with h.at(turn=ladder):
                for s in (-.25, .25):
                    h.beam((s, -.1, w + .75), (s, high + .9, o + .02), .09, .09, paint.BRIGHT)
                n = int(high / .42)
                for k in range(n):
                    t = (k + .5) / n
                    c = w + .75 + (o + .02 - w - .75) * t
                    h.beam((-.25, high * t, c), (.25, high * t, c), .06, .06, paint.BRIGHT)


def sentry():
    """A tower of beams on a ring of stone, a ladder goes up to where somebody watches."""
    h = House(121)
    x, z = -.9, -3.3
    for p, q, holes in (((-2.7, -1.5), (.9, -1.5), [h.gap(2.7, 1.2, 1.5)]), ((.9, -1.5), (.9, -5.1), ()), ((.9, -5.1), (-2.7, -5.1), ()), ((-2.7, -5.1), (-2.7, -1.5), ())):
        h.wall(p, q, 1.3, paint.COBBLES, -.3, holes)
        with h.on(p, q):
            long = math.dist(p, q)
            for a, b in (((-.1, 2.05), (3.35, 3.7)) if holes else ((-.1, long + .1),)):
                h.box((a, 1.22, -.34), (b, 1.42, .1), STONE)
            h.flat([(-long, 0), (0, 0), (0, 1.3), (-long, 1.3)], paint.COBBLES.dyed(.8, .8, .8), (0, 0, -.3), (-1, 0, 0), holes=[(-3.3, 0, -2.1, 1.3)] if holes else ())
    h.panel_flat((-2.7, -5.1), (.9, -1.5), .04, paint.FLAGS)
    scaffold(h, x, z, 1.25, .95, 6.0, ladder=90)
    pole(h, x, 9.75, z, 1.3, .8)
    block(h, 2.6, -4.5, 1.25, 1.35, 2.5, 3.8, tiles=paint.RED_TILES, front=((1.25, 1.05, "s"),), right=((1.35, 1.2),), back=((1.2, 1.2),), ends=(.3, .3))
    brazier(h, 1.5, -.9)
    weapons(h, 3.1, -2.1, -10, 1.5)
    h.pile(-3.6, -2.6, 1.6, .15, 3, 4, turn=85)
    h.barrel(-2.2, -.9, .36, .85)
    h.bush(-3.3, -4.6, .55)
    h.bush(4.1, -3.5, .5)
    h.entry = [0, 0, -1.2]
    return h


def map_(h, l, b, r, t, z=.05):
    """A map painted on the wall one works on: land in the sea, a river, a way to a red cross."""
    sea, land = CLOTH.dyed(.35, .58, .85), CLOTH.dyed(.5, .68, .3)
    h.panel(l, b, r, t, sea, z)
    at = lambda u, v, o=0.0: (l + (r - l) * u, b + (t - b) * v, z + .012 + o)
    for shape in (((.08, .12), (.34, .08), (.58, .2), (.62, .5), (.45, .78), (.2, .86), (.06, .55)), ((.72, .45), (.9, .4), (.95, .7), (.8, .88), (.68, .7))):
        h.face([at(*p) for p in shape], [land.at(.1 + u * .4, .1 + v * .4) for u, v in shape], land.picture, land.tint)
    for line, c, w in ((((.2, .84), (.3, .6), (.28, .4), (.4, .1)), sea, .05), (((.12, .3), (.3, .28), (.45, .45), (.5, .6)), CLOTH.dyed(.95, .85, .5), .035)):
        for p, q in zip(line, line[1:]):
            h.beam(at(*p, .008), at(*q, .008), w, .01, c, up=(0, 0, 1), closed=False)
    for s in (-1, 1):
        h.beam(at(.47, .66 - .07 * s, .012), at(.56, .66 + .07 * s, .012), .04, .01, CLOTH.dyed(*RED), up=(0, 0, 1), closed=False)
    for p, q in (((l, b), (r, b)), ((r, b), (r, t)), ((r, t), (l, t)), ((l, t), (l, b))):
        h.beam((*p, z + .03), (*q, z + .03), .12, .1, paint.BEAM)


def scout_house():
    """A low house with a map on its wall, and a slender tower that looks over the trees."""
    h = House(122)
    block(h, -.8, -3.6, 2.2, 1.7, 3.0, 4.6, (3.0, 1.2, 2.1), tiles=paint.RED_TILES, left=((.8, 1.5),), back=((1.2, 1.5), (3.2, 1.5)), ends=(.35, -.1))
    door = list(h.entry)
    door[0] = 0
    with h.on((-3.0, -1.9), (1.4, -1.9)):
        map_(h, .45, 1.15, 2.05, 2.35)
    x, z, w = 2.6, -4.1, 1.25
    for p, q in (((-1, 1), (1, 1)), ((1, 1), (1, -1)), ((1, -1), (-1, -1)), ((-1, -1), (-1, 1))):
        a, b = (x + p[0] * w, z + p[1] * w), (x + q[0] * w, z + q[1] * w)
        h.wall(a, b, paint.BAND.high, paint.BAND, 0)
        h.wall(a, b, 7.2, paint.PLASTER, paint.BAND.high)
        with h.on(a, b):
            for y in (2.0, 3.9, 5.6):
                lattice(h, w, y, .48)
            h.box((-.08, 3.3, 0), (2 * w + .08, 3.46, .1), STONE)
            h.box((-.5, 7.0, -.3), (2 * w + .5, 7.2, .5), STONE, bottom=True)
            for m in (.1, w, 2 * w - .1):
                h.beam((m, 6.4, 0), (m, 7.0, .42), .15, .15, STONE)
            for k in range(7):
                h.beam((-.42 + (2 * w + .84) * k / 7, 7.2, .42), (-.42 + (2 * w + .84) * k / 7, 7.95, .42), .09, .09, WOOD, closed=False)
            h.beam((-.5, 8.0, .42), (2 * w + .5, 8.0, .42), .13, .11, WOOD)
            for m in (-.4, w):
                h.beam((m, 7.2, .4), (m, 9.3, .4), .18, .18, WOOD, closed=False)
            h.beam((-.5, 9.3, .4), (2 * w + .5, 9.3, .4), .18, .18, WOOD)
    hipped(h, w + .45, w + .45, 9.4, 10.7, 0, x, z, over=.5)
    # A tube to look through turns on the top
    with h.at(x, 7.2, z):
        for a in (30, 150, 270):
            q = math.radians(a)
            h.log((math.sin(q) * .5, 0, math.cos(q) * .5), (0, 1.15, 0), .05, WOOD, sides=5)
        with h.moving("work", "swing", (0, 1.15, 0), (0, 1, 0), 110, 7):
            h.log((-.1, 1.1, -.6), (.1, 1.35, .85), .1, paint.GILDED.of(fine=150), paint.HOLLOW, 8, 1.35)
    # What one takes along
    with h.at(2.5, 0, -1.7):
        h.box((-.7, .5, -.4), (.7, .62, .4), paint.BOARDS, bottom=True)
        for s in (-.55, .55):
            h.beam((s, -.1, 0), (s, .5, 0), .14, .6, paint.BEAM, closed=False)
        h.log((-.5, .7, .1), (.3, .7, -.15), .07, CLOTH.dyed(.95, .88, .7), CLOTH, 7)
        h.box((-.1, .62, .05), (.5, .645, .36), CLOTH.dyed(.95, .88, .7))
    for k, x0 in enumerate((-2.95, -2.75, .95)):
        h.log((x0, -.05, -1.25), (x0 + .08, 2.2, -1.8), .05, paint.BRIGHT, sides=5)
    with h.at(-2.3, 0, -1.0, turn=20):
        h.round([(.3, 0), (.38, .3), (.3, .62), (.16, .7)], paint.HIDE, 8, repeat=2)
        h.log((-.42, .74, 0), (.42, .74, 0), .13, CLOTH.dyed(*BLUE), CLOTH.dyed(*BLUE), 7)
    h.bush(-3.4, -2.4, .55)
    h.bush(4.3, -3.2, .55, (.9, 1, .7))
    h.bush(4.2, -4.9, .45)
    h.entry = door
    return h


HOUSES = {"recruit-hall": barracks, "barrier": barrier, "citadel": citadel, "high-tower": high_tower, "outpost": outpost, "sentry": sentry, "scout-house": scout_house}
