# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Still more houses for the Romans of The Settlers II - 10th Anniversary, for peoples of the third game: where gems are
dug and where strange things are brewed. See `roman.py`."""
import math
from kit import House
import paint
from african_crafts import FLOWERS, GEMS, crystals, flask
from roman import STONE, amphora, arched, chimney, column, gabled, lattice, walls
from roman_country import SULPHUR, cart, leanto, mound, rails
from roman_town import WOOD, basket, low_wall

COPPER = paint.LIME.dyed(.95, .55, .3)
BREW = paint.PLASTER.dyed(.45, .95, .35)


# Small things

def table(h, x, z, wide, deep, high=.8, turn=0.0, y=0.0):
    with h.at(x, y, z, turn=turn):
        h.box((-wide / 2, high - .1, -deep / 2), (wide / 2, high, deep / 2), paint.BOARDS, bottom=True)
        for a in (-1, 1):
            for c in (-1, 1):
                h.beam((a * (wide / 2 - .1), -.1, c * (deep / 2 - .1)), (a * (wide / 2 - .1), high - .08, c * (deep / 2 - .1)), .11, .11, WOOD, closed=False)


def still(h, x, z, turn=0.0, size=1.0, y=0.0):
    """A kettle of copper on a fire of stone, its pipe ends over a jar."""
    with h.at(x, y, z, turn=turn, size=size):
        h.round([(.8, -.1), (.74, .7), (.5, .74)], paint.PALE.of(fine=90), 12, repeat=3)
        h.box((-.32, 0, .52), (.32, .55, .86), STONE)
        h.panel(-.2, .05, .2, .42, paint.EMBERS, .87, fit=True)
        h.burst("fire", (0, .25, .9))
        h.round([(.45, .7), (.6, .98), (.46, 1.28), (.24, 1.4), (.24, 1.5)], COPPER, 11, repeat=2)
        h.round([(.3, 1.48), (.25, 1.7), (0, 1.84)], COPPER.dyed(.85, .82, .8), 11, repeat=2)
        h.log((.08, 1.7, .08), (.95, 1.45, .5), .05, COPPER, sides=6)
        h.log((.94, 1.47, .49), (1.1, .75, .6), .045, COPPER, sides=6)
        amphora(h, 1.12, .62, 0, .52)


# The houses

def gem_mine():
    """A hill where crystals look out of the rock, behind a gate with columns; on a table they are sorted."""
    h = House(101)
    rock = paint.GREEN_ROCK.dyed(.95, .88, .95)
    mound(h, 0, -3.8, 4.0, 3.6, rock, 1.35, 2.2)
    with h.at(0, 0, -.55):
        h.hollow(-.95, 0, .95, 2.4, 1.8, paint.DARK_UP.dyed(.5, .42, .36))
        for c in (-.1, -.9):
            for s in (-1, 1):
                h.beam((s * .84, 0, c), (s * .84, 2.2, c), .18, .18, paint.BEAM, closed=False)
            h.beam((-.95, 2.22, c), (.95, 2.22, c), .18, .18, paint.BEAM)
        for s in (-1, 1):
            h.box((min(s * 1.0, s * 1.75), -.3, -.55), (max(s * 1.0, s * 1.75), 2.45, .1), paint.PALE_BLOCKS)
            column(h, s * 1.35, .5, 2.45, .24, sides=8)
        h.box((-1.85, 2.45, -.6), (1.85, 2.85, .85), paint.WHITE_MARBLE, ends=paint.WHITE_MARBLE)
        gabled(h, -1.5, .85, 1.75, 2.85, 3.75, along="z", ends=(0, .1), over=.2)
        h.face([(-1.85, 2.85, .86), (1.85, 2.85, .86), (0, 3.72, .86)], [STONE.at(0, 0), STONE.at(1, 0), STONE.at(.5, .3)], STONE.picture, STONE.tint)
        # The sign: a cut stone
        with h.at(0, 3.17, .9, lean=90):
            h.round([(.26, 0), (.15, .13), (0, .15)], GEMS[1], 6, repeat=1, smooth=False)
    rails(h, -2.1, 2.2)
    cart(h, 0, 1.35, 3)
    for k, (x, z) in enumerate(((-.22, 1.05), (.22, 1.45), (-.1, 1.8))):
        crystals(h, x, .55, z, .62, k, 5, 40 * k)
    for x, y, z, s, c, turn, lean in ((-2.55, 1.7, -1.75, 1.3, 2, -45, 42), (2.5, 2.05, -2.1, 1.5, 0, 48, 38), (-1.4, 3.3, -3.4, 1.15, 1, -30, 18), (1.2, 3.35, -4.5, 1.0, 3, 60, 14),
                                      (-3.5, .8, -3.6, 1.1, 0, -80, 52), (3.6, .8, -3.3, 1.0, 1, 75, 55), (-.6, 2.3, -6.9, 1.3, 2, 180, 45), (2.65, .1, -.2, .75, 1, 20, 12)):
        crystals(h, x, y, z, s, c, 6, turn, lean)
    # Where they are sorted
    with h.at(-3.1, 0, .75, turn=14):
        leanto(h, -1.25, 1.25, -.95, 1.9, 2.7, 2.1, posts=2)
        for s in (-1, 1):
            h.beam((s * 1.1, -.2, -.85), (s * 1.1, 2.55, -.85), .16, .16, WOOD, closed=False)
        table(h, 0, -.05, 1.9, .9)
        for k, x in enumerate((-.6, 0, .6)):
            with h.at(x, .8, h.rnd(-.12, .12)):
                h.round([(.16, 0), (.25, .1), (.2, .1)], paint.PLASTER.dyed(.86, .5, .34), 9)
                crystals(h, 0, .04, 0, .33, k, 5, 30 * k)
    for x, z, c in ((2.55, 1.0, 3), (3.4, .55, 0)):
        basket(h, x, z, paint.HOLLOW, .42)
        crystals(h, x, .25, z, .6, c, 6)
    for x, z, r in ((-4.1, -1.3, .5), (4.05, -1.0, .5), (1.7, 1.9, .28)):
        h.stone(x, r * .4, z, r, rock, seed=int(x * 10) + 70)
    h.log((2.0, 1.1, .25), (2.15, -.05, .45), .045, WOOD, sides=5)
    h.beam((1.7, 1.08, .2), (2.3, 1.12, .3), .08, .08, paint.IRON)
    h.entry = [0, 0, -.1]
    return h


def laboratory():
    """A learned man's house with a round tower, from whose top green steam rises; flasks and a still below the side roof."""
    h = House(102)
    x, z, w, d = -1.5, -3.5, 2.3, 2.1
    walls(h, w, d, 3.5, x, z, holes=[h.gap(2.7, 1.25, 2.15)], band=paint.BLUE_BAND, peaks=(None, 5.15, None, 5.15))
    gabled(h, x - w, x + w, d, 3.5, 5.2, z=z)
    with h.on((x - w, z + d), (x + w, z + d)):
        arched(h, 2.7, 1.25, 2.15)
        lattice(h, 1.05, 1.5, .6)
    with h.on((x - w, z - d), (x - w, z + d)):
        for a in (1.2, 3.0):
            lattice(h, a, 1.5, .6)
    with h.on((x + w, z - d), (x - w, z - d)):
        for a in (1.2, 3.4):
            lattice(h, a, 1.5, .6)
    door = list(h.entry)
    # The tower at the back: windows all around below a pointed roof
    with h.at(2.0, 0, -5.2):
        h.round([(1.75, -.3), (1.7, .6)], paint.COBBLES, 14, repeat=5)
        h.round([(1.6, .6), (1.55, 5.1)], paint.PLASTER, 14, repeat=3)
        h.round([(1.72, 5.0), (1.84, 5.12), (1.84, 5.32), (1.5, 5.32)], STONE, 14, repeat=6)
        for k in range(7):
            a = 2 * math.pi * k / 7
            with h.at(math.sin(a) * 1.45, 5.3, math.cos(a) * 1.45, turn=math.degrees(a)):
                column(h, 0, 0, 1.45, .14, sides=6)
        h.round([(.5, 5.3), (.55, 5.7), (.42, 5.75)], paint.PALE, 10, repeat=2)
        h.round([(.4, 5.72), (.6, 5.98), (.46, 6.22)], COPPER, 10, repeat=2)
        h.disc(.47, 6.18, BREW, 10)
        h.burst("whitesmoke", (0, 6.3, 0))
        h.round([(1.72, 6.72), (1.72, 6.92)], STONE, 14, repeat=6)
        h.round([(2.0, 6.85), (1.05, 7.75), (0, 8.9)], paint.BLACK_TILES, 14, repeat=6, smooth=False)
        h.round([(0, 6.9), (1.98, 6.84)], paint.DARK_ALONG.dyed(.6, .6, .6), 14, repeat=4)
        h.ball(0, 9.02, 0, .2, paint.GILDED, 8, 5)
        for a, y in ((20, 2.0), (70, 3.4), (150, 2.2), (-155, 3.4)):
            with h.at(turn=a):
                with h.at(0, 0, 1.56):
                    lattice(h, 0, y, .55)
    chimney(h, x - 1.2, 3.9, z - 1.0, 1.9, .75)
    # The place of work beside the door
    f = z + d
    with h.at(0, 0, -2.9):
        h.box((1.0, -.3, -.6), (4.5, .08, 2.9), paint.COBBLES, top=paint.FLAGS)
        leanto(h, 1.05, 4.4, -.5, 2.8, 3.1, 2.3, paint.BLACK_TILES, 2)
        still(h, 3.55, .5, 20, 1.0, .08)
        table(h, 2.15, 1.75, 1.8, .7, .8, y=.08)
        for a, c, s, colour, long in ((1.45, 1.7, .6, GEMS[0], 1), (1.8, 1.9, .48, GEMS[1], .6), (2.15, 1.65, .72, FLOWERS[1], 1.2), (2.5, 1.85, .5, GEMS[3], .8), (2.85, 1.7, .6, GEMS[2], 1)):
            flask(h, a, .88, c, s, colour, long)
    # Stones, sulphur, herbs
    crystals(h, 4.0, 0, 1.0, .85, 1, 6)
    crystals(h, 3.4, 0, 1.35, .65, 0, 5, 30)
    h.barrel(-4.35, -1.6, .38, .85, open=SULPHUR)
    h.barrel(-4.3, -.75, .36, .8, open=paint.LAKE.dyed(.9, .35, 1.3))
    amphora(h, -3.4, -.75, 0, .8, (.5, .62, .75))
    amphora(h, -2.95, -.35, 0, .7)
    for k in range(4):
        h.bush(-4.15 + .6 * k, .75 + .1 * (k % 2), .5, ((.8, 1, .7), (1, 1, .6))[k % 2])
    low_wall(h, [(-4.7, .2), (-4.7, 1.3), (-1.9, 1.3)], .5, .3)
    h.entry = door
    return h


HOUSES = {"gem-mine": gem_mine, "laboratory": laboratory}
