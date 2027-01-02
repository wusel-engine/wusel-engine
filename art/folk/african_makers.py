# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Houses for the Africans of The Settlers II - 10th Anniversary after the rules of Widelands: where they cook, smelt, smoke, cut
stone, weave, sew and build boats. See `african.py`."""
import math
from kit import House
import paint
from african import CLAY, WOOD, basket, drum, jar, on, porch, sheet, shutter, thatch, tub
from african_crafts import table
from african_soldiers import FLOOR, hut
from african_town import canopy
from roman_makers import anvil, bolt, coat, hung, loom
from roman_town import BLUE, CLOTH, RED, WHITE, YELLOW
from roman_yards import arch, fish

GOLD = paint.GILDED.dyed(1.25, 1.1, .7)
SOOTY = (.5, .46, .44)


# What they have in common

def mud_house(h, l, k, r, f, high, front=(), right=(), back=(), left=(), gaps=(), size=.7, wall=paint.MUD, knobs=True, floor=True, band=True, ground=0.0, every=1.1):
    """A square one with a flat roof one can stand on. Windows: how far along their wall (seen from outside, from its left) and how high; `gaps`: holes in its front."""
    corners = [(l, f), (r, f), (r, k), (l, k)]
    for n, windows in enumerate((front, right, back, left)):
        a, b = corners[n], corners[(n + 1) % 4]
        h.wall(a, b, ground + high, wall, ground - .3, gaps if n == 0 else ())
        with h.on(a, b):
            long = math.dist(a, b)
            # The foot and the thick rim, with its teeth
            if not ground and (n or not gaps):
                h.box((-.05, ground - .3, 0), (long + .05, ground + .35, .08), paint.STONES)
            h.box((-.06, ground + high - .1, -.3), (long + .06, ground + high + .32, .07), wall, bottom=True)
            if band:
                h.panel(.25, ground + high - .55, long - .25, ground + high - .25, paint.ZIGZAG.of(fine=110), .03)
            many = max(1, round(long / every))
            for c in range(many):
                h.round_at(((c + .0) * long / many, ground + high + .28, -.12), [(.2, 0), (.16, .25), (0, .42)], wall, 7)
                if knobs and band:
                    u = (c + .5) * long / many
                    h.log((u, ground + high - .78, -.1), (u, ground + high - .78, .32), .07, WOOD, sides=5)
            for x, y in windows:
                shutter(h, x, ground + y, size)
    if floor:
        h.panel_flat((l, k), (r, f), ground + high + .02, FLOOR)


def hearth(h, x, wide, high, low=0.0, deep=.8, stone=paint.STONES):
    """A burning mouth in the wall one works on, as high as the gap it needs."""
    arch(h, x, wide, high, deep, low, stone, paint.SOOT, .2)
    h.box((x - wide / 2, low, -deep + .05), (x + wide / 2, low + .15, -.08), paint.EMBERS.of(fine=60))
    for k in range(3):
        a = k * 2.1
        h.log((x - wide * .34, low + .17 + .05 * k, -deep * .5 + .14 * math.cos(a)), (x + wide * .34, low + .17 + .04 * k, -deep * .45 + .14 * math.sin(a)), .06, paint.BARK.dyed(.6, .5, .45), sides=5)
    h.burst("fire", (x, low + .2, -.15))


def bars(h, x, y, z, rows=3, long=.5, turn=0.0):
    """Of gold, in a little heap."""
    with h.at(x, y, z, turn=turn):
        for n in range(rows):
            for c in range(rows - n):
                u = (c - (rows - n - 1) / 2) * .3
                with h.at(u, n * .17, 0):
                    h.flat([(-.13, 0), (.13, 0), (.09, .16), (-.09, .16)], GOLD, (0, 0, long / 2))
                    h.flat([(-.13, 0), (.13, 0), (.09, .16), (-.09, .16)], GOLD, (0, 0, -long / 2), (-1, 0, 0))
                    h.flat([(-long / 2, 0), (long / 2, 0), (long / 2, .165), (-long / 2, .165)], GOLD.dyed(.8, .8, .8), (.13, 0, 0), (0, 0, -1), (-.04, .16, 0))
                    h.flat([(-long / 2, 0), (long / 2, 0), (long / 2, .165), (-long / 2, .165)], GOLD.dyed(.8, .8, .8), (-.13, 0, 0), (0, 0, 1), (.04, .16, 0))
                    h.panel_flat((-.09, -long / 2), (.09, long / 2), .16, GOLD.dyed(1.2, 1.2, 1.2))


def awning(h, l, r, z, high, deep, one, other, drop=.5, n=7):
    """A striped cloth from a wall at `z`, held by two sticks."""
    for c in range(n):
        a, b = l + (r - l) * c / n, l + (r - l) * (c + 1) / n
        sheet(h, ((a, high - drop, z + deep), (b, high - drop, z + deep), (b, high, z), (a, high, z)), CLOTH, one if c % 2 else other, 3, .1)
    for x in (l + .06, r - .06):
        h.log((x, -.2, z + deep - .03), (x, high - drop + .08, z + deep - .03), .065, WOOD, sides=6)
    h.log((l - .1, high - drop, z + deep - .02), (r + .1, high - drop, z + deep - .02), .05, WOOD, sides=5)


# The houses

def cook():
    """Two great black pots on a bench with fires below; he eats and rests in the shade of a straw roof."""
    h = House(143)
    mud_house(h, -2.6, -5.0, 2.4, -1.6, 3.0, back=((1.3, 1.8), (3.6, 1.8)), right=((1.0, 1.9), (2.5, 1.9)), left=((1.7, 1.9),), gaps=[h.gap(2.6, 1.3, 2.1)], front=((1.0, 1.9),))
    with h.at(0, 3.0, -3.5):
        out = drum(h, 1.35, 1.1, foot=None, sides=12, low=0)
        for a in (0, 90, 180, 270):
            with on(h, out, a, .6):
                shutter(h, 0, 0, .5)
        thatch(h, 2.3, .85, 3.0, out(1), skirts=2, sides=9, bend=1.22)
    porch(h, -1.25, 1.15, 2.0, .6, top=2.45, broad=1.9)
    # The bench and its pots
    with h.at(3.1, 0, -.5, turn=-22):
        with h.on((-1.45, .6), (1.45, .6)):
            h.wall((0, 0), (2.9, 0), .95, paint.STONES, -.2, [h.gap(.75, .7, .6), h.gap(2.15, .7, .6)])
            for x in (.75, 2.15):
                hearth(h, x, .7, .6, deep=.7)
        h.wall((1.45, .6), (1.45, -.6), .95, paint.STONES, -.2)
        h.wall((1.45, -.6), (-1.45, -.6), .95, paint.STONES, -.2)
        h.wall((-1.45, -.6), (-1.45, .6), .95, paint.STONES, -.2)
        h.panel_flat((-1.45, -.6), (1.45, .6), .95, paint.FLAGS)
        iron = paint.CARBON.dyed(1.2, 1.2, 1.25)
        for x, soup in ((-.7, (.85, .5, .2)), (.7, (.75, .7, .3))):
            h.round_at((x, .93, 0), [(.3, 0), (.58, .22), (.62, .5), (.5, .74), (.56, .84), (.48, .84), (.44, .7)], iron, 12)
            with h.at(x, 0, 0):
                h.disc(.46, 1.66, paint.PLASTER.dyed(*soup), 12)
            for s in (-1, 1):
                h.round_at((x + s * .6, 1.48, 0), [(.0, -.09), (.1, 0), (0, .09)], iron, 6)
            h.burst("whitesmoke", (x, 1.7, 0), x + 1)
        with h.moving("work", "swing", (-.7, 1.7, 0), (0, 0, 1), 16, 1.5):
            h.log((-.7, 1.45, .1), (-.15, 2.75, .2), .05, WOOD, sides=5)
    # Shade
    with h.at(-3.7, 0, -1.2):
        canopy(h, 1.5, 1.9, 3.1, 5, sides=8, skirts=2)
        table(h, 0, 0, 1.1, .7, .7, 10)
        h.round_at((-.2, .7, 0), [(.12, 0), (.28, .14), (.24, .14)], CLAY, 9)
        h.round_at((.25, .7, .1), [(.1, 0), (.22, .12), (.18, .12)], CLAY, 9)
    jar(h, -2.0, -.7, .9)
    basket(h, -1.5, .35, .45, .55, what=paint.MEAL)
    for k, (x, z) in enumerate(((-2.4, .5), (-2.75, .25), (-2.5, .2))):
        h.ball(x, .2 + .0 * k, z, .22, paint.PLASTER.dyed(.95, .5, .15), 8, 5)
    h.pile(4.9, -2.4, 1.3, .13, 3, 4, turn=80)
    return h


def gold_smelter():
    """A cone that glows by day and night; what flows out of it cools in its moulds."""
    h = House(144)
    mud_house(h, -1.6, -5.4, 3.5, -1.9, 3.1, back=((1.3, 1.8), (3.6, 1.8)), right=((1.0, 1.9), (2.5, 1.9)), gaps=[h.gap(1.6, 1.3, 2.1)], front=((3.9, 1.9),))
    porch(h, -1.55, 1.15, 2.0, .6, top=2.45, broad=1.9)
    # The furnace
    with h.at(-3.1, 0, -3.0):
        mud = paint.MUD.dyed(.78, .7, .64)
        out = drum(h, 2.0, 1.9, foot=paint.STONE_FOOT, wall=mud, sides=16, gap=(20, 1.2), lean=.95)
        for a in (0, -90):
            if a:
                with on(h, out, a, 0, 0):
                    h.hollow(-.4, .25, .4, 1.15, .05, paint.EMBERS)
                    h.frame(-.4, .25, .4, 1.15, .16, .14, paint.STONES, True, .1)
                    h.burst("fire", (0, .4, .15))
        h.round([(out(1.9) + .1, 1.75), (out(1.9) + .1, 2.0), (1.72, 2.15), (1.2, 3.6), (.95, 4.9), (.9, 5.5)], mud.dyed(.75, .7, .68), 16, repeat=5)
        h.round([(.9, 5.5), (1.05, 5.6), (1.02, 5.85), (.8, 5.85), (.72, 5.45)], paint.SOOT, 14, repeat=3)
        h.disc(.76, 5.6, paint.EMBERS, 14)
        for c in range(8):
            a = 2 * math.pi * c / 8
            h.log((math.sin(a) * 1.55, 2.05, math.cos(a) * 1.55), (math.sin(a) * .98, 5.0, math.cos(a) * .98), .05, WOOD, sides=4)
        for x, z, t in ((0, 0, 0), (.3, .1, .5), (-.25, -.1, .9)):
            h.burst("fire", (x, 5.65, z), t)
        h.burst("smoke", (0, 6.2, 0))
        with h.at(0, 0, 1.96):
            hearth(h, 0, .95, 1.2, .0, .9)
            # A gutter, and the moulds
            h.box((-.22, -.1, 0), (.22, .22, 1.2), paint.STONES)
            h.panel_flat((-.1, 0), (.1, 1.2), .235, paint.EMBERS.dyed(1.3, 1.1, .7))
        with h.at(.1, 0, 3.75, turn=90):
            h.box((-.45, -.1, -1.1), (.45, .25, 1.1), paint.STONES, top=paint.SOOT)
            for c in range(5):
                h.box((-.32, .2, -.95 + .4 * c), (.32, .3, -.7 + .4 * c), GOLD if c else paint.EMBERS)
    bars(h, 2.3, .55, -.7, 4, .55, 10)
    h.box((1.5, -.1, -1.1), (3.1, .55, -.3), paint.OLD_BOARDS)
    for x, z, r in ((3.6, .1, .5),):
        basket(h, x, z, r, .55, what=paint.CARBON)
    basket(h, 3.9, -1.0, .45, .55, what=GOLD)
    anvil(h, 1.0, .35, 30)
    h.pile(4.4, -3.6, 1.8, .15, 4, 4, turn=88)
    return h


def smokery():
    """An oven as a dome with two fires; its smoke goes into the house beside it and through what hangs there."""
    h = House(145)
    mud_house(h, -1.5, -5.2, 3.9, -2.0, 3.0, back=((1.3, 1.8), (3.9, 1.8)), right=((1.0, 1.9), (2.3, 1.9)), gaps=[h.gap(1.5, 1.3, 2.1)], front=((3.9, 1.9),))
    for x in (.2, 1.6, 3.0):
        h.box((x - .45, 3.02, -3.9), (x + .45, 3.16, -3.3), paint.SOOT, top=paint.HOLLOW)
        h.burst("whitesmoke", (x, 3.1, -3.6), x)
    porch(h, -1.65, 1.15, 2.0, .6, top=2.45, broad=1.9)
    with h.at(-3.0, 0, -2.6):
        out = drum(h, 1.85, .9, foot=paint.STONE_FOOT, sides=16, gap=(21, .9), lean=1.0)
        line = [(1.85 * math.cos(t), .9 + 1.95 * math.sin(t)) for t in (0, .25, .5, .8, 1.1, 1.3)]
        h.round(line, paint.MUD.dyed(.88, .8, .74), 16, repeat=5)
        h.round([(.5, 2.7), (.42, 3.25), (.6, 3.35), (.6, 3.5), (.4, 3.5), (.36, 3.2)], paint.MUD.dyed(*SOOTY), 11, repeat=2)
        h.disc(.4, 3.3, paint.SOOT, 11)
        h.burst("smoke", (0, 3.5, 0))
        h.round([(1.9, .86), (1.93, .95), (1.84, 1.06)], paint.STONES, 16, repeat=8)
        with h.at(0, 0, 1.82):
            hearth(h, 0, .9, .9, .0, .9)
        with on(h, out, -75, 0, 0):
            h.hollow(-.36, .15, .36, .8, .03, paint.EMBERS)
            h.frame(-.36, .15, .36, .8, .14, .14, paint.STONES, True, .08)
            h.burst("fire", (0, .3, .1))
    # Fish on their racks
    for x, z, t in ((2.3, -.2, -8), (3.4, -1.1, -8)):
        with h.at(x, 0, z, turn=t):
            for s in (-1, 1):
                for c in (-1, 1):
                    h.log((s * .95, -.1, c * .38), (s * .95, 1.75, -c * .06), .055, WOOD, sides=5)
            h.log((-1.15, 1.66, 0), (1.15, 1.66, 0), .055, WOOD, sides=5)
            for k in range(5):
                if (k + (x > 3)) % 3 == 2:
                    h.round_at((-.76 + .38 * k, 1.0, 0), [(0, 0), (.13, .12), (.14, .32), (.03, .62)], paint.MEAT, 6)
                else:
                    fish(h, -.76 + .38 * k, 1.25, 0, 10, .8, (.95, .72, .44), True)
    h.pile(-3.3, .6, 1.4, .13, 3, 4, turn=6)
    jar(h, 4.5, -2.6, 1.0)
    basket(h, 1.1, .3, .45, .5, what=paint.FISH)
    return h


def stone_workshop():
    """Blocks are cut and ground below a striped cloth; grey stone lies all around."""
    h = House(146)
    mud_house(h, -1.5, -5.6, 3.6, -2.5, 3.0, back=((1.3, 1.8), (3.8, 1.8)), right=((1.0, 1.9), (2.3, 1.9)), gaps=[h.gap(1.5, 1.3, 2.1)], front=((3.6, 1.9),))
    mud_house(h, -3.9, -5.9, -1.4, -3.3, 4.7, front=((1.25, 3.1),), right=((1.3, 3.8),), back=((1.25, 2.6),), left=((.8, 2.0), (1.8, 3.4)))
    porch(h, -2.15, 1.15, 2.0, .6, top=2.45, broad=1.9)
    awning(h, 1.3, 3.9, -2.45, 2.55, 1.9, YELLOW, RED)
    # The bench, and a block on it that is being cut
    table(h, 2.5, -1.4, 1.9, .8, .75)
    h.box((1.95, .75, -1.7), (2.75, 1.25, -1.15), paint.PALE_BLOCKS)
    with h.moving("work", "swing", (2.9, 1.45, -1.3), (0, 0, 1), 30, .9):
        h.beam((2.95, 1.45, -1.3), (2.45, 1.6, -1.35), .05, .05, paint.BRIGHT)
        h.box((2.33, 1.45, -1.43), (2.51, 1.78, -1.27), paint.IRON, bottom=True)
    # A grindstone
    with h.at(3.9, 0, -.1, turn=-25):
        for s in (-1, 1):
            h.log((s * .2, -.1, -.45), (s * .2, .75, 0), .055, WOOD, sides=5)
            h.log((s * .2, -.1, .45), (s * .2, .75, 0), .055, WOOD, sides=5)
        with h.moving("work", "spin", (0, .75, 0), (1, 0, 0), 360, 1.6):
            with h.at(0, .75, 0, roll=90):
                h.round([(0, -.1), (.48, -.1), (.48, .1), (0, .1)], paint.ROCK, 16, repeat=6)
            h.log((-.4, .75, 0), (.4, .75, 0), .05, paint.IRON, sides=6)
    # Blocks and raw stone
    for x, y, z, t in ((-3.5, 0, -2.3, 6), (-2.35, 0, -2.45, -8), (-3.0, .62, -2.35, 3)):
        with h.at(x, y, z, turn=t):
            h.box((-.52, -.05, -.38), (.52, .6, .38), paint.PALE_BLOCKS)
    for k, (x, z, s) in enumerate(((-2.2, -.4, .55), (-3.0, -.9, .8), (-1.6, .35, .35), (1.3, .5, .4), (2.1, .25, .28))):
        h.stone(x, 0, z, s, paint.ROCK, seed=k + 3)
    with h.at(-3.6, 0, .2):
        h.round([(.3, 0), (.32, .45), (.36, .55), (.27, .55), (.2, .3)], paint.PALE, 10, repeat=2)
        h.disc(.24, .35, paint.HOLLOW, 10)
    return h


def tailor():
    """A tower with a dome, so that there is light from all sides to sew by; what is made hangs on a line."""
    h = House(147)
    mud_house(h, -2.5, -5.4, 2.5, -1.7, 3.2, back=((1.3, 1.9), (3.6, 1.9)), right=((1.0, 1.9), (2.6, 1.9)), left=((1.0, 1.9), (2.6, 1.9)), gaps=[h.gap(2.5, 1.3, 2.1)], front=((4.2, 2.0),))
    with h.at(0, 3.15, -3.7):
        out = drum(h, 1.6, 2.6, foot=None, sides=14, lean=.97, low=0, wall=paint.MUD)
        for c in range(6):
            with on(h, out, c * 60, .7, 0):
                h.hollow(-.3, 0, .3, 1.15, .02, paint.HOLLOW)
                h.frame(-.3, 0, .3, 1.15, .1, .1, WOOD, True, .05)
        h.round([(out(2.2) + .03, 2.2), (out(2.45) + .03, 2.45)], paint.ZIGZAG, 14, repeat=7)
        r = 1.72
        h.round([(r, 2.55), (r, 2.7)] + [(r * .96 * math.cos(t), 2.7 + 1.5 * math.sin(t)) for t in (.1, .4, .75, 1.1, 1.4)] + [(.0, 4.3)], paint.MUD, 14, repeat=5)
        h.log((0, 4.2, 0), (0, 5.1, 0), .06, WOOD, sides=5)
        h.ball(0, 5.1, 0, .15, paint.BONE, 7, 4)
    porch(h, -1.35, 1.15, 2.0, .6, top=2.45, broad=1.9)
    awning(h, -2.6, -1.0, -1.65, 2.5, 1.5, BLUE, WHITE, n=5)
    table(h, -1.8, -.9, 1.3, .6, .72)
    for k, t in enumerate((RED, BLUE, YELLOW)):
        bolt(h, (-2.3, .88 + (.24 if k == 2 else 0), -1.05 + .28 * (k % 2) + (.14 if k == 2 else 0)), (-1.4, .88 + (.24 if k == 2 else 0), -1.05 + .28 * (k % 2) + (.14 if k == 2 else 0)), .14, t)
    # The line
    for x in (2.7, 4.9):
        h.log((x, -.2, -1.9), (x, 2.7, -1.9), .07, WOOD, sides=6)
    for k, t in enumerate((RED, YELLOW, BLUE)):
        hung(h, (2.8 + .68 * k, 2.55, -1.9), (3.42 + .68 * k, 2.55, -1.9), 1.35, t, 3)
    h.string((2.7, 2.58, -1.9), (4.9, 2.58, -1.9), .05, paint.ROPE)
    coat(h, 2.5, -.2, turn=-14, tint=RED, trim=YELLOW)
    basket(h, 3.6, -.5, .42, .5, what=CLOTH.dyed(.95, .9, .8))
    jar(h, -3.2, -2.6, 1.0)
    return h


def weaving_mill():
    """An open hall with its looms behind coloured cloths; ropes are turned along the walk before it."""
    h = House(148)
    l, r, f = -3.9, 2.4, -2.6
    mud_house(h, l, -6.0, r, f, 3.1, back=((1.3, 1.8), (3.2, 1.8), (5.1, 1.8)), left=((1.0, 1.9), (2.5, 1.9)), gaps=[h.gap(.95, 1.25, 2.1), h.gap(2.42, 1.25, 2.1), h.gap(3.9, 1.3, 2.1)], front=((5.4, 1.9),))
    with h.on((l, f), (r, f)):
        for m in (.95, 2.42):
            arch(h, m, 1.25, 2.1, 1.0, 0, paint.MUD.dyed(.85, .75, .68), paint.MUD.dyed(.3, .27, .25), .16)
    porch(h, f + .35, 1.15, 2.0, .6, top=2.45, broad=1.9)
    # A dome and a round one with its roof of straw
    with h.at(-2.6, 3.1, -4.3):
        h.round([(1.15, 0)] + [(1.15 * math.cos(t), .15 + 1.05 * math.sin(t)) for t in (0, .35, .7, 1.05, 1.35)] + [(0, 1.3)], paint.MUD, 12, repeat=4)
        h.ball(0, 1.4, 0, .14, paint.BONE, 7, 4)
    hut(h, 2.7, -4.6, 1.6, 4.2, 6.4, paint.DROPS, (60, 140, -25), 3.0, .62, 2, 9, .9)
    # Cloths on a pole along the wall
    for x in (-3.8, .0):
        h.log((x - .2 if x < 0 else -1.0, 2.75, f - .1), (x - .2 if x < 0 else -1.0, 2.75, f + .5), .05, WOOD, sides=5)
    h.log((-4.15, 2.75, f + .42), (-.85, 2.75, f + .42), .055, WOOD, sides=5)
    for k, t in enumerate((RED, YELLOW, BLUE, RED, YELLOW)):
        hung(h, (-4.05 + .64 * k, 2.77, f + .42), (-3.48 + .64 * k, 2.77, f + .42), .95 + .12 * (k % 2), t, 2)
    loom(h, 3.3, -1.5, -16, BLUE, .95)
    # The rope walk
    for x in (-4.6, -1.0):
        for s in (-1, 1):
            h.log((x, -.1, .15 + s * .35), (x, 1.0, .15 + s * .2), .055, WOOD, sides=5)
        h.log((x, .9, -.3), (x, .9, .6), .055, WOOD, sides=5)
    for z in (-.1, .15, .4):
        h.string((-4.6, .95, z), (-1.0, .95, z), .06, paint.ROPE)
    with h.moving("work", "spin", (-4.6, .95, .15), (1, 0, 0), 360, 1.8):
        h.wheel(-4.72, .95, .15, .42, turn=90, wood=WOOD, spokes=5)
    for x, y in ((1.5, .12), (1.95, .12), (1.7, .32)):
        h.round_at((x, y - .12, .35), [(.1, 0), (.24, .05), (.24, .17), (.1, .22)], paint.ROPE, 10)
    return h


def ferry_yard():
    """Two arches open to the water; the long boat before them gets the head of a bird."""
    h = House(149)
    mud_house(h, -3.6, -6.0, 2.6, -2.8, 3.1, back=((1.3, 1.8), (3.2, 1.8), (5.0, 1.8)), right=((2.0, 1.9),), gaps=[h.gap(1.0, 1.4, 2.1), h.gap(3.6, 1.3, 2.1)])
    with h.on((-3.6, -2.8), (2.6, -2.8)):
        arch(h, 1.0, 1.4, 2.1, 1.0, 0, paint.MUD.dyed(.85, .75, .68), paint.MUD.dyed(.3, .27, .25), .18)
    porch(h, -2.45, 1.15, 2.0, .6, top=2.45, broad=1.9)
    mud_house(h, -3.5, -5.9, -1.3, -3.7, 1.7, ground=3.05, front=((1.1, .8),), right=((1.1, .8),), left=((1.1, .8),), size=.6, every=.8)
    hut(h, 1.5, -4.7, 1.25, 1.3, 3.5, None, (0, 60, 150, -60), .75, .5, 2, 9, .85, ground=3.1, low=.3)
    # The boat on its stocks
    with h.at(3.2, .32, -.75, turn=62):
        long, n = 4.9, 9
        planks = paint.ALONG.dyed(.62, .46, .36)
        def shell(k, deep):
            rows = []
            for c in range(n):
                t = -1 + 2 * c / (n - 1)
                w = .62 * k * max(1 - t * t, 0) ** .5 + .03
                keel, rim = deep + .5 * abs(t) ** 2.5, .62 + .45 * abs(t) ** 3
                rows.append([(w * a, keel + (rim - keel) * b, t * long / 2 * k) for a, b in ((-1, 1), (-.84, .42), (0, 0), (.84, .42), (1, 1))])
            return rows
        h.grid(shell(1.0, 0), planks)
        h.grid([row[::-1] for row in shell(.92, .09)], planks.dyed(.75, .7, .65))
        for t in (-.55, -.2, .15, .5):
            w = .62 * (1 - t * t) ** .5
            h.box((-w, .5, t * long / 2 - .11), (w, .57, t * long / 2 + .11), paint.OLD_BOARDS, bottom=True)
        for s in (-1, 1):
            for c in range(9):
                t = -.72 + .18 * c
                w = .62 * (1 - t * t) ** .5 + .05
                h.ball(s * w, .6 + .45 * abs(t) ** 3, t * long / 2, .07, paint.BONE if c % 2 else CLOTH.dyed(*RED), 5, 3)
        # Its bow: the neck, the head, the beak
        neck = [(0, .95, 2.35), (0, 1.5, 2.7), (0, 2.1, 2.7), (0, 2.45, 2.6)]
        for c, (a, b) in enumerate(zip(neck, neck[1:])):
            h.log(a, b, .13 - .02 * c, planks.dyed(1.1, 1.0, .95), sides=7)
        h.ball(0, 2.55, 2.67, .2, paint.BONE, 8, 5)
        h.log((0, 2.55, 2.8), (0, 2.45, 3.25), .09, paint.PLASTER.dyed(.95, .5, .12), sides=6, thin=.15)
        for s in (-1, 1):
            h.ball(s * .16, 2.6, 2.73, .045, paint.HOLLOW, 5, 3)
        h.log((0, .95, -2.35), (0, 1.7, -2.7), .11, planks, sides=7, thin=.5)
    with h.at(3.2, 0, -.75, turn=62):
        for z in (-1.3, 1.3):
            for s in (-1, 1):
                h.log((s * .75, -.1, z), (s * .3, .42, z), .08, WOOD, sides=6)
            h.log((-.6, .3, z), (.6, .3, z), .09, WOOD, sides=6)
    # Paddles against the wall, planks
    for k in range(3):
        x = -4.0 - .05 * k
        with h.at(x, 0, -3.6 - .55 * k, turn=-90, lean=-10):
            h.log((0, 0, .1), (0, 2.1, .1), .045, WOOD, sides=5)
            h.flat([(-.05, 1.4), (.05, 1.4), (.17, 1.75), (.14, 2.3), (0, 2.45), (-.14, 2.3), (-.17, 1.75)], paint.OLD_BOARDS, (0, 0, .15))
            h.flat([(-.05, 1.4), (.05, 1.4), (.17, 1.75), (.14, 2.3), (0, 2.45), (-.14, 2.3), (-.17, 1.75)], paint.OLD_BOARDS, (0, 0, .09), (-1, 0, 0))
    for k in range(4):
        h.box((3.1, .02 + .13 * k, -5.8), (4.0 - .1 * k, .13 + .13 * k, -3.6), paint.ALONG, bottom=True)
    tub(h, -2.9, -.9, .45, .55, paint.CARBON, sides=10)
    return h


HOUSES = {"cook": cook, "gold-smelter": gold_smelter, "smokery": smokery, "stone-workshop": stone_workshop, "tailor": tailor, "weaving-mill": weaving_mill, "ferry-yard": ferry_yard}
