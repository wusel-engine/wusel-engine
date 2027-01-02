# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Still more houses for the Chinese of The Settlers II - 10th Anniversary, for peoples of the third game: gems, honey,
mead and what is brewed from stranger things. See `chinese.py`."""
import math
from kit import House
import paint
from african_crafts import FLOWERS, GEMS, crystals, flask, flowers
from chinese import END, WOOD, basket, board, gate, hole, jar, lantern, pavilion, plinth, swept, tub, walls
from chinese_country import jars
from chinese_town import RED, SULPHUR, banner, panes, sides, stone_lamp, tree
from roman_country import cart, mound, rails

HONEY = paint.CREAM.dyed(1.1, .62, .1)
MEAD = paint.CREAM.dyed(1.05, .78, .25)
COPPER = paint.LIME.dyed(.95, .55, .3)


# Small things

def hive(h, x, y, z, size=1.0, turn=0.0):
    """Woven of bamboo, a hat of straw on it."""
    with h.at(x, y, z, turn=turn, size=size):
        h.round([(.3, 0), (.34, .3), (.3, .56)], paint.BAMBOO_WALL.of(fine=90), 9, repeat=2)
        for c in (.03, .5):
            h.round([(.34, c), (.34, c + .07)], paint.ROPE, 9, repeat=1)
        h.round([(.52, .48), (.3, .74), (0, .92)], paint.ROOF_STRAW[1], 9, repeat=1)
        h.disc(.5, .49, paint.GLOOM, 9, down=True)
        dark = paint.GLOOM.dyed(.4, .35, .3)
        h.face([(-.08, .1, .345), (.08, .1, .345), (.07, .2, .35), (-.07, .2, .35)], [dark.at(*c) for c in ((0, 0), (1, 0), (1, 1), (0, 1))], dark.picture, dark.tint, solid=False)


def counter(h, x, z, wide, deep, high=.8, turn=0.0, y=0.0):
    with h.at(x, y, z, turn=turn):
        h.box((-wide / 2, high - .1, -deep / 2), (wide / 2, high, deep / 2), WOOD, top=paint.FAIR_BOARDS, bottom=True)
        for a in (-1, 1):
            for c in (-1, 1):
                h.beam((a * (wide / 2 - .1), -.1, c * (deep / 2 - .1)), (a * (wide / 2 - .1), high - .08, c * (deep / 2 - .1)), .1, .1, paint.RED_BEAM, END, closed=False)


# The houses

def gem_mine():
    """A hill where crystals look out of the rock, a red gate with a roof before it; on a table they are sorted."""
    h = House(103)
    rock = paint.GREEN_ROCK.dyed(.85, .92, .95)
    mound(h, 0, -4.1, 4.0, 3.6, rock, 1.35, 2.5)
    with h.at(0, 0, -.75):
        h.hollow(-1.0, 0, 1.0, 2.4, 2.0, paint.GLOOM)
        for c in (.05, -1.0):
            for s in (-1, 1):
                h.beam((s * 1.08, -.2, c), (s * 1.08, 2.42, c), .24, .24, paint.RED_BEAM, closed=False)
            h.beam((-1.5, 2.52, c), (1.5, 2.52, c), .22, .26, paint.RED_BEAM, END)
        for s in (-1, 1):
            h.beam((s * 1.35, 2.72, -1.2), (s * 1.35, 2.72, .75), .16, .18, WOOD, END)
            h.beam((s * 1.12, 1.95, .1), (s * 1.3, 2.68, .62), .13, .13, WOOD, END)
            h.box((min(s * 1.15, s * 2.05), -.2, -1.0), (max(s * 1.15, s * 2.05), 2.35, -.82), paint.UPRIGHT)
        with h.on((-1, .18), (1, .18)):
            board(h, .45, 2.36, 1.55, 2.7, paint.HALL_SIGN, .04)
        swept(h, 1.35, .85, 2.75, 4.05, .7, .45, .35, 0, -.2, paint.ROOF_GREEN, r=.14, tail=.2)
        for s in (-1, 1):
            lantern(h, s * 1.55, 1.75, .95, .55, .5)
    rails(h, -2.6, 2.3)
    cart(h, 0, 1.3, 0)
    for k, (x, z) in enumerate(((-.22, 1.0), (.22, 1.4), (-.1, 1.75))):
        crystals(h, x, .55, z, .62, k, 5, 40 * k)
    for x, y, z, s, c, turn, lean in ((-2.55, 1.75, -2.0, 1.3, 3, -45, 42), (2.5, 2.1, -2.4, 1.5, 1, 48, 38), (-1.3, 3.4, -3.9, 1.2, 0, -30, 18), (1.1, 3.5, -4.9, 1.0, 2, 60, 14),
                                      (-3.5, .9, -3.9, 1.1, 1, -80, 52), (3.6, .8, -3.6, 1.0, 0, 75, 55), (-.6, 2.4, -7.3, 1.3, 3, 180, 45)):
        crystals(h, x, y, z, s, c, 6, turn, lean)
    # The table below its own small roof
    with h.at(3.3, 0, .55, turn=-12):
        pavilion(h, 0, 0, .95, .7, 2.0, 2.95, paint.ROOF_GREEN, red=True, over=.4, rise=.25)
        counter(h, 0, 0, 1.5, .8)
        for k, x in enumerate((-.45, 0, .45)):
            with h.at(x, .8, h.rnd(-.1, .1)):
                h.round([(.14, 0), (.22, .1), (.18, .1)], RED, 9)
                crystals(h, 0, .04, 0, .32, k + 1, 5, 30 * k)
    for x, z, c in ((-2.4, .9, 2), (-3.2, .45, 0)):
        basket(h, x, z, .44, .42, paint.GLOOM)
        crystals(h, x, .25, z, .62, c, 6)
    tree(h, -2.4, -5.6, 2.2, 1.6)
    for x, z, r in ((-4.1, -1.2, .5), (-1.7, 1.75, .28)):
        h.stone(x, r * .4, z, r, rock, seed=int(x * 10) + 70)
    h.log((-1.5, 1.1, .5), (-1.65, -.05, .7), .045, WOOD, sides=5)
    h.beam((-1.8, 1.08, .45), (-1.2, 1.12, .55), .08, .08, paint.IRON)
    h.entry = [0, 0, -.3]
    return h


def beekeeper():
    """A small house below straw among flowers; hives of bamboo stand on shelves and on posts."""
    h = House(104)
    x, z, w, d, low, top = -1.5, -3.5, 1.9, 1.6, .3, 2.6
    plinth(h, w, d, low, x, z)
    walls(h, w, d, low, top, x, z, [hole(2.3, 1.2, 1.95, low)], paint_=paint.WARM_CREAM, frieze=None, posts=(-.4,))
    s = sides(w, d, x, z)
    with h.on(*s["f"]):
        gate(h, 2.3, 1.2, 1.95, low, paint.PLAIN_DOOR, out=.18)
    door = list(h.entry)
    panes(h, s["f"], (.8,), .95, 1.95, .95)
    for k in "lrb":
        panes(h, s[k], (1.6,), .95, 1.95, .95)
    swept(h, w, d, top, 4.9, .85, .8, .25, x, z, paint.ROOF_STRAW, paint.CREST.dyed(.9, .75, .5), r=.17, tail=.12)
    # Shelves with hives below small roofs of bamboo
    for a, c, turn in ((2.9, -4.6, 0), (3.3, -1.4, 0)):
        with h.at(a, 0, c, turn=turn):
            for e in (-1, 1):
                for g in (-.42, .42):
                    h.log((e * 1.4, -.2, g), (e * 1.4, 2.35, g), .06, paint.BAMBOO, paint.GREEN_WOOD, 6)
            for y in (.4, 1.35):
                h.box((-1.55, y - .08, -.46), (1.55, y, .46), paint.FAIR_BOARDS, bottom=True)
                for k in range(3):
                    hive(h, -.95 + .95 * k, y, 0, .95, h.rnd(-15, 15))
            for e in (1, -1):
                o, right = ((-1.75, 2.2, .9), (1, 0, 0)) if e > 0 else ((1.75, 2.2, -.9), (-1, 0, 0))
                up, long = (0, .6, -.9 * e), math.hypot(.6, .9)
                h.flat([(0, 0), (3.5, 0), (3.5, long), (0, long)], paint.ROOF_STRAW[1], o, right, up)
                h.flat([(0, 0), (3.5, 0), (3.5, long), (0, long)], paint.GLOOM, (-o[0], o[1] - .08, o[2]), (-right[0], 0, 0), up)
            h.log((-1.8, 2.82, 0), (1.8, 2.82, 0), .08, paint.BAMBOO, paint.GREEN_WOOD, 6)
    for a, c in ((-4.3, -.6), (-3.4, .4), (-4.4, 1.1)):
        h.log((a, -.2, c), (a, .55, c), .12, paint.ROUND_WOOD, END, 7)
        h.box((a - .36, .5, c - .36), (a + .36, .58, c + .36), paint.FAIR_BOARDS, bottom=True)
        hive(h, a, .58, c, 1.0, h.rnd(-20, 20))
    # Honey and the smoke that calms them
    counter(h, 1.2, .55, 1.3, .7, .7)
    for a, c in ((.85, .5), (1.5, .6)):
        jar(h, a, c, .42, .7, cover=False)
    tub(h, 2.45, 1.0, .42, .5, HONEY)
    with h.at(-1.9, 0, 1.45):
        h.round([(.2, 0), (.26, .3), (.2, .36)], RED, 8)
        h.burst("whitesmoke", (0, .5, 0))
    for k, (a, c) in enumerate(((4.5, .6), (3.6, .8), (4.5, -3.2), (2.0, -3.1), (1.2, -6.0), (4.4, -6.2), (-4.3, -2.3), (-3.0, 1.5), (-4.6, 2.0), (-2.6, .7), (1.4, -1.6))):
        flowers(h, a, c, h.rnd(.9, 1.2), 5, k)
    tree(h, -4.2, -5.9, 2.9)
    h.entry = door
    return h


def meadery():
    """Honey and water ferment in great tubs below a golden roof; jars with red cloths wait for whoever drinks them."""
    h = House(105)
    x, z, w, d, low, top = -1.6, -4.2, 2.4, 1.9, .35, 3.1
    plinth(h, w, d, low, x, z)
    walls(h, w, d, low, top, x, z, [hole(3.2, 1.35, 2.15, low)], paint_=paint.WARM_CREAM, wood=paint.RED_BEAM, posts=(-.05,), rail=1.15)
    s = sides(w, d, x, z)
    with h.on(*s["f"]):
        gate(h, 3.2, 1.35, 2.15, low, paint.LATTICE_DOOR, paint.RED_BEAM, two=True)
        board(h, .5, 1.25, 1.95, 2.5, paint.PAPER_WIDE)
    door = list(h.entry)
    for k in "lb":
        panes(h, s[k], (1.0, 2.8), 1.25, 2.5)
    swept(h, w, d, top, 5.9, 1.0, .85, .5, x, z, paint.ROOF_BROWN, paint.GILT)
    # Its sign: a hive over the door
    a = x - w + 3.2
    h.string((a, 3.25, z + d + .62), (a, 3.0, z + d + .62), .05, paint.ROPE)
    hive(h, a, 2.3, z + d + .62, .8)
    # The tubs below their own roof
    px, pz = 3.0, -4.1
    h.box((1.15, -.3, -6.0), (4.85, .2, -2.2), paint.RUBBLE, top=paint.PALE_BLOCKS)
    pavilion(h, px, pz, 1.5, 1.5, 3.2, 5.0, paint.ROOF_BROWN, over=.55, rise=.42, half=.35)
    with h.at(0, .2, 0):
        for a, c, r, high in ((px - .65, pz - .6, .72, 1.25), (px + .85, pz - .55, .68, 1.2), (px + .1, pz + .75, .72, 1.05)):
            tub(h, a, c, r, high, MEAD, 11)
        h.log((px + .1, .8, pz + .8), (px + .5, 2.1, pz + 1.15), .045, paint.BAMBOO, paint.GREEN_WOOD, 5)
    # Water is made hot
    with h.at(1.25, 0, -.35):
        h.round([(.6, -.1), (.55, .55), (.42, .58)], paint.RUBBLE_FOOT, 10, repeat=3)
        h.panel(-.18, .05, .18, .36, paint.EMBERS, .58, fit=True)
        h.burst("fire", (0, .2, .6))
        h.round([(.35, .5), (.52, .75), (.5, .95), (.42, .93)], COPPER, 10, repeat=2)
        h.disc(.44, .88, HONEY, 10)
        h.burst("whitesmoke", (0, 1.0, 0))
    # Honey that waits, mead that is ready
    jars(h, -2.9, -1.0, 3, .72)
    jar(h, -4.35, -.85, .95)
    hive(h, 2.85, 0, .05, 1.0, 10)
    hive(h, 3.65, 0, -.35, 1.0, -15)
    hive(h, 3.35, 0, .75, .95, 30)
    tub(h, 2.1, .95, .4, .45, HONEY)
    banner(h, -4.8, -.1, 3.9, 0, wide=.75, long=1.8)
    h.entry = door
    return h


def laboratory():
    """A tower of two roofs in which they look for the pill of long life; before it a great cauldron of bronze smokes."""
    h = House(106)
    x, z, low = -1.4, -4.3, .5
    plinth(h, 2.3, 2.1, low, x, z)
    walls(h, 2.3, 2.1, low, 3.3, x, z, [hole(2.3, 1.45, 2.15, low)], paint_=paint.CREAM, wood=paint.RED_BEAM, posts=(-1.1, 1.1))
    s = sides(2.3, 2.1, x, z)
    with h.on(*s["f"]):
        gate(h, 2.3, 1.45, 2.15, low, paint.LATTICE_DOOR, paint.RED_BEAM, two=True)
    door = list(h.entry)
    for m in (.62, 3.98):
        panes(h, s["f"], (m,), 1.25, 2.6, .72, paint.PAPER_TALL)
    for k in "lrb":
        panes(h, s[k], (1.1, 3.1), 1.25, 2.55)
    swept(h, 2.3, 2.1, 3.3, 5.6, 1.5, .85, .5, x, z, paint.ROOF_PLUM)
    # The upper room, its windows full of colours
    with h.at(0, 0, 0):
        walls(h, 1.35, 1.25, 4.3, 6.3, x, z, paint_=paint.WARM_CREAM, wood=paint.RED_BEAM)
        t = sides(1.35, 1.25, x, z)
        for k in "frbl":
            with h.on(*t[k]):
                long = math.dist(*t[k])
                for i, m in enumerate((long / 2 - .5, long / 2 + .5)):
                    board(h, m - .36, 5.0, m + .36, 5.85, paint.PAPER.dyed(*((.6, 1.1, .9), (1.1, .7, 1.1))[i]))
        swept(h, 1.35, 1.25, 6.3, 8.3, .25, .75, .5, x, z, paint.ROOF_PLUM, paint.GILT, r=.16)
    h.round_at((x, 8.3, z), [(.16, 0), (.3, .2), (.12, .42), (.2, .58), (0, .95)], paint.GILT, 8)
    # The cauldron with three feet
    with h.at(2.1, 0, -.9):
        h.round([(1.05, -.2), (1.05, .18)], paint.RUBBLE, 8, repeat=4, smooth=False)
        h.disc(1.05, .18, paint.PALE_BLOCKS, 8)
        bronze = paint.LIME.dyed(.62, .5, .3)
        for k in range(3):
            a = 2 * math.pi * (k + .5) / 3
            h.beam((math.sin(a) * .6, .1, math.cos(a) * .6), (math.sin(a) * .5, .95, math.cos(a) * .5), .17, .17, bronze)
        h.round([(.3, .68), (.66, .88), (.76, 1.25), (.62, 1.55), (.74, 1.68), (.6, 1.68), (.55, 1.55)], bronze, 12, repeat=3)
        h.disc(.58, 1.58, paint.LAKE.dyed(.45, 1.25, .5), 12)
        for e in (-1, 1):
            h.beam((e * .62, 1.62, 0), (e * .78, 2.05, 0), .1, .3, bronze)
        h.disc(.34, .26, paint.EMBERS, 8)
        h.burst("fire", (0, .3, 0))
        h.burst("whitesmoke", (0, 1.7, 0))
    # Flasks and stones below the side roof
    with h.at(3.2, 0, -4.4):
        h.box((-1.35, -.3, -1.5), (1.45, .16, 1.5), paint.RUBBLE, top=paint.PALE_BLOCKS)
        pavilion(h, 0, 0, 1.15, 1.2, 2.5, 3.9, paint.ROOF_PLUM, over=.5, rise=.35)
        counter(h, 0, .55, 2.0, .7, .8, y=.16)
        for a, c, q, colour, long in ((-.75, .5, .58, GEMS[0], 1), (-.35, .7, .46, GEMS[1], .6), (.02, .45, .7, FLOWERS[1], 1.2), (.4, .65, .5, GEMS[3], .8), (.76, .5, .6, GEMS[2], 1)):
            flask(h, a, .96, c, q, colour, long)
        jar(h, -.6, -.7, .8, .16)
        jar(h, .3, -.75, .85, .16)
    crystals(h, 4.1, 0, -1.35, .85, 1, 6)
    crystals(h, 3.75, 0, -.75, .65, 0, 5, 30)
    for a, c, what in ((-4.2, -1.1, SULPHUR), (-3.5, -.55, paint.LAKE.dyed(.9, .35, 1.3)), (-4.3, -.05, paint.LAKE.dyed(.45, 1.25, .5))):
        tub(h, a, c, .38, .55, what, 9)
    basket(h, -2.9, .35, .36, .4, paint.CREAM.dyed(.42, .62, .22))
    stone_lamp(h, .35, .35, .8)
    tree(h, -4.45, -5.6, 3.0)
    h.entry = door
    return h


HOUSES = {"gem-mine": gem_mine, "beekeeper": beekeeper, "meadery": meadery, "laboratory": laboratory}
