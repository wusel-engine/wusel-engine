# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Houses for the Africans of The Settlers II - 10th Anniversary after the rules of Widelands: where its soldiers live and
watch. See `african.py`."""
import math
from kit import House
import paint
from african import CLAY, WOOD, basket, drum, jar, leaves, mask, on, pole, porch, shield, shutter, skin, skull, thatch
from african_town import beams, spears, terrace

FLOOR = paint.FLAGS.dyed(.9, .8, .7)


# What they have in common

def flagpole(h, x, y, z, high=1.7, size=.85):
    """The owner's flag flies from it."""
    h.log((x, y - .2, z), (x, y + high, z), .075, WOOD, sides=6)
    h.ball(x, y + high + .08, z, .14, paint.BONE, 7, 4)
    h.flag(x, y + high, z, size)


def hut(h, x, z, r, high, top, foot=paint.DROPS, windows=(), y=1.5, size=.75, skirts=3, sides=10, over=.95, roll=0.0, door=None, bend=1.28, wall=paint.MUD, ground=0.0, turn=0.0, tip=.12, low=.35):
    """A round one with its roof of straw. `windows`: how far to the left of its front. `door`: how wide and high, the porch before it then stands `r` + .25 to the front."""
    with h.at(x, ground, z, turn=turn):
        gap = (math.degrees(math.asin(min(.95, (door[0] / 2 + .1) / r))), door[1]) if door else None
        out = drum(h, r, high, foot=foot, wall=wall, sides=max(12, min(18, round(r * 7))), gap=gap)
        with h.at(roll=roll, lean=.6):
            thatch(h, r + over, high - low, top, out(high - .2), skirts=skirts, sides=sides, bend=bend, tip=tip)
        for a in windows:
            with on(h, out, a, y):
                shutter(h, 0, 0, size)
        if door:
            porch(h, r + .25, *door[:2], 1.0, top=door[1] + .45, broad=door[0] + .75, picture=door[2] if len(door) > 2 else paint.BONE_DOOR)
    return out


def fire(h, x, z, y=0.0, high=1.15):
    """Burns in a bowl on three sticks."""
    with h.at(x, y, z):
        for k in range(3):
            a = 2 * math.pi * k / 3 + .4
            h.log((math.sin(a) * .42, -.1, math.cos(a) * .42), (-math.sin(a) * .14, high + .1, -math.cos(a) * .14), .05, WOOD, sides=5)
        h.round([(.1, high - .22), (.34, high - .05), (.38, high + .12), (.32, high + .1)], CLAY, 9, repeat=2)
        h.disc(.34, high + .06, paint.EMBERS, 9)
        h.burst("fire", (0, high + .08, 0))


def torch(h, x, z, high=2.3, y=0.0):
    h.log((x, y - .2, z), (x, y + high, z), .08, WOOD, sides=6)
    h.round_at((x, y + high - .08, z), [(.08, 0), (.2, .22), (.16, .26)], paint.ROPE, 7)
    h.ball(x, y + high + .2, z, .14, paint.EMBERS, 6, 3)
    h.burst("fire", (x, y + high + .2, z))


def horns(h, x, y, z, size=1.0, wide=1.0):
    """Two great ones that bend upwards."""
    for s in (-1, 1):
        line = [(s * .45 * wide, 0), (s * .95 * wide, .12), (s * 1.3 * wide, .55), (s * 1.28 * wide, 1.1), (s * 1.05 * wide, 1.5)]
        for k, (a, b) in enumerate(zip(line, line[1:])):
            h.log((x + a[0] * size, y + a[1] * size, z), (x + b[0] * size, y + b[1] * size, z), (.22 - .045 * k) * size, paint.BONE, paint.BONE, 8, .78 if k < 3 else .08)


def rungs(h, a, b, n=None, wide=.5):
    """A ladder between two places, along x or z."""
    (x0, y0, z0), (x1, y1, z1) = a, b
    flat = math.hypot(x1 - x0, z1 - z0) or 1
    u, v = -(z1 - z0) / flat * wide / 2, (x1 - x0) / flat * wide / 2
    for s in (-1, 1):
        h.log((x0 + s * u, y0, z0 + s * v), (x1 + s * u, y1, z1 + s * v), .055, WOOD, sides=5)
    n = n or int(math.dist(a, b) / .42)
    for k in range(n):
        t = (k + .5) / n
        c = (x0 + (x1 - x0) * t, y0 + (y1 - y0) * t, z0 + (z1 - z0) * t)
        h.log((c[0] - u * 1.2, c[1], c[2] - v * 1.2), (c[0] + u * 1.2, c[1], c[2] + v * 1.2), .04, WOOD, sides=5)


# The houses

def barracks():
    """A great round hall; whoever wants to become a soldier goes in through the mouth of a horned giant."""
    h = House(138)
    z = -4.3
    with h.at(0, 0, z):
        out = drum(h, 3.1, 3.6, sides=18, gap=(20, 2.2))
        beams(h, out, 3.2, 14, skip=(0, 20, 340))
        for a in (-60, 60, 120, 180, -120):
            with on(h, out, a, 1.9):
                shutter(h, 0, 0, .85)
        with h.at(roll=1):
            thatch(h, 4.2, 3.2, 7.3, out(3.3), sides=11, bend=1.22, tip=.1)
    f = -.85
    porch(h, f, 1.5, 2.2, 1.3, top=3.3, broad=3.0, picture=paint.SKULL_DOOR, half=True)
    # The giant: his face above the gate, teeth around it, horns at its sides
    mask(h, 0, 2.25, f + .08, 2.5, lean=6)
    horns(h, 0, 3.3, f - .15, 1.15, 1.0)
    for k in range(5):
        x = -.56 + .28 * k
        h.round_at((x, 2.28, f + .12), [(0, -.34), (.09, 0)], paint.BONE, 6)
    for s in (-1, 1):
        h.round_at((s * 1.02, 0, f + .16), [(.24, 0), (.18, .3), (.06, .95), (0, 1.15)], paint.BONE, 8)
        torch(h, s * 2.0, .25, 2.4)
    spears(h, 3.0, .15, -12)
    spears(h, -3.0, .15, 12)
    jar(h, -4.1, -1.2, 1.0)
    jar(h, 4.1, -1.3, .9)
    h.entry = [0, 0, f + .5]
    return h


def citadel():
    """A castle of mud in steps, four round towers at its corners, skulls on its walls."""
    h = House(139)
    l, r, k, f = -4.0, 4.0, -9.0, -1.7
    brick = paint.MUD_BRICKS
    # The wall leans inwards, its top can be walked on
    e = .35
    low, top = [(l - e, f + e), (r + e, f + e), (r + e, k - e), (l - e, k - e)], [(l, f), (r, f), (r, k), (l, k)]
    for n in range(4):
        a, b, c, d = low[n], low[(n + 1) % 4], top[(n + 1) % 4], top[n]
        long = math.dist(a, b)
        d_ = ((b[0] - a[0]) / long, 0, (b[1] - a[1]) / long)
        up = (d[0] - a[0] - d_[0] * e, 3.5, d[1] - a[1] - d_[2] * e)
        holes = [(long / 2 - .95, .3, long / 2 + .95, 2.75)] if n == 0 else ()
        h.flat([(0, 0), (long, 0), (long - e, 3.53), (e, 3.53)], brick, (a[0], -.03, a[1]), d_, up, holes=holes)
        h.flat([(0, 0), (long, 0), (long, .4), (0, .4)], paint.STONES, (a[0], -.38, a[1]), d_)
    h.panel_flat((l, k), (r, f), 3.45, FLOOR)
    for p, q in (((l, f), (r, f)), ((r, f), (r, k)), ((r, k), (l, k)), ((l, k), (l, f))):
        with h.on(p, q):
            long = math.dist(p, q)
            h.box((0, 3.35, -.35), (long, 3.85, 0), paint.MUD)
            h.panel(1.0, 2.75, long - 1.0, 3.05, paint.ZIGZAG.of(fine=110), .06)
            for c in range(int((long - 2) / 1.0)):
                h.round_at((1.4 + c * 1.0, 3.8, -.17), [(.24, 0), (.2, .35), (0, .52)], paint.MUD, 7)
    # The corners
    for x, z, high, s in ((l, f, 5.2, -1), (r, f, 5.2, 1), (r, k, 5.9, 1), (l, k, 5.9, -1)):
        with h.at(x, 0, z):
            out = drum(h, 1.35, high, foot=paint.STONE_FOOT, sides=14, lean=.84)
            beams(h, out, high - .55, 9, long=.35)
            terrace(h, out, high, edge=.38, sides=14)
            front = z > -4
            for a, y in ((0 if front else 180, 2.3), (s * 90, 2.3), (s * 45 if front else s * 135, 3.9)):
                with on(h, out, a, y):
                    shutter(h, 0, 0, .62)
            if front:
                with on(h, out, 0, 3.6, 4):
                    skull(h, 0, 0, .05, .62)
    # The gate: a lattice of stakes in an arch of mud
    with h.at(0, 0, f + .55):
        h.hollow(-.95, 0, .95, 2.7, .9, paint.MUD.dyed(.35, .3, .28))
        for s in (-1, 1):
            h.round_at((s * 1.3, 0, 0), [(.52, -.3), (.42, 2.8), (.3, 3.3), (0, 3.55)], paint.MUD, 10)
            torch(h, s * 2.15, .75, 2.1)
        h.box((-1.3, 2.65, -.35), (1.3, 3.25, .3), paint.MUD, bottom=True)
        with h.moving("door", "slide", (0, 0, 0), (0, 1, 0), 1.9, .7):
            for c in range(5):
                h.round_at((-.72 + .36 * c, 0, -.12), [(0, .0), (.07, .2), (.07, 2.7)], WOOD, 5)
            for y in (.6, 1.3, 2.0):
                h.log((-.9, y, -.05), (.9, y, -.05), .055, WOOD, sides=5)
        mask(h, 0, 2.8, .32, 1.35, lean=4)
    # The steps inside: two floors and the seat of the chief
    with h.at(0, 3.4, -5.6):
        out = drum(h, 2.6, 2.6, foot=None, sides=16, lean=.9, low=0)
        h.round([(out(1.9) + .02, 1.9), (out(2.25) + .02, 2.25)], paint.ZIGZAG, 16, repeat=8)
        terrace(h, out, 2.6, edge=.35, sides=16)
        for a in (-50, 50, 130, 180, -130):
            with on(h, out, a, 1.2):
                shutter(h, 0, 0, .7)
        with on(h, out, 0, 0, 3):
            h.panel(-.5, 0, .5, 1.7, paint.WEAVE.dyed(.95, .8, .65), .05, fit=True)
            for s in (-1, 1):
                h.log((s * .58, 0, .05), (s * .58, 1.8, .02), .09, WOOD, sides=6)
        with h.at(0, 2.5, -.2):
            o = drum(h, 1.5, 2.1, foot=None, sides=14, lean=.94, low=0)
            for a in (-35, 35, 180, 90, -90):
                with on(h, o, a, 1.1):
                    shutter(h, 0, 0, .58)
            thatch(h, 2.35, 1.8, 4.7, o(2), skirts=2, sides=9, bend=1.22, tip=.13, knob=False)
    flagpole(h, 0, 10.4, -5.8, 1.9, 1.0)
    for s in (-1, 1):
        pole(h, s * 3.1, .1, 2.3, .7, s * 10)
        for a in (-3.9, -6.2):
            with h.at(s * (4.0 + .22), 1.5, a, turn=s * 90):
                shield(h, 0, 0, 1.3, .1)
    h.entry = [0, 0, -.9]
    return h


def high_tower():
    """Three steps of mud, above them a wooden balcony from which one sees far."""
    h = House(140)
    x, z = 0, -3.7
    with h.at(x, 0, z):
        out = drum(h, 2.5, 3.5, foot=paint.STONE_FOOT, sides=16, gap=(19, 2.1), lean=.9)
        terrace(h, out, 3.5, edge=.3)
        beams(h, out, 3.15, 12)
        for a in (-60, 60, 120, 180, -120):
            with on(h, out, a, 1.9):
                shutter(h, 0, 0, .75)
        for a in (-33, 33):
            with on(h, out, a, 2.0, 4):
                shield(h, 0, 0, 1.35, .08)
        with h.at(0, 3.4, 0):
            up = drum(h, 1.85, 3.4, foot=None, sides=14, lean=.88, low=0)
            h.round([(up(2.3) + .02, 2.3), (up(2.65) + .02, 2.65)], paint.ZIGZAG, 14, repeat=7)
            for a in (-80, 0, 80, 180):
                with on(h, up, a, 1.3):
                    shutter(h, 0, 0, .66)
            # The balcony
            for k in range(10):
                a = 2 * math.pi * k / 10
                h.log((math.sin(a) * 1.5, 2.65, math.cos(a) * 1.5), (math.sin(a) * 2.45, 3.4, math.cos(a) * 2.45), .08, WOOD, sides=5)
            h.ring(1.4, 2.6, 3.48, paint.OLD_BOARDS, 20)
            h.round([(2.6, 3.34), (2.6, 3.48)], paint.OLD_BOARDS, 20, repeat=8)
            h.round([(1.5, 3.36), (2.6, 3.34)][::-1], paint.OLD_BOARDS.dyed(.55, .5, .45), 20, repeat=8)
            for k in range(20):
                a = 2 * math.pi * k / 20
                h.log((math.sin(a) * 2.5, 3.4, math.cos(a) * 2.5), (math.sin(a) * 2.52, 4.25, math.cos(a) * 2.52), .05, WOOD, sides=5)
            h.round([(2.47, 4.18), (2.58, 4.18), (2.58, 4.3), (2.47, 4.3)], WOOD, 20, repeat=10)
            with h.at(0, 3.3, 0):
                o = drum(h, 1.25, 1.9, foot=None, sides=12, lean=.95, low=0)
                for a in (-90, 0, 90, 180):
                    with on(h, o, a, 1.0):
                        shutter(h, 0, 0, .55)
                thatch(h, 2.25, 1.65, 4.2, o(1.8), skirts=2, sides=9, bend=1.2, tip=.13, knob=False)
    flagpole(h, x, 10.6, z, 1.8, 1.0)
    porch(h, -.95, 1.2, 2.05, 1.1, top=2.6, broad=2.0)
    skull(h, 0, 2.3, -.88, .55)
    fire(h, 1.9, -.3)
    spears(h, -2.7, -.4, 14)
    jar(h, 2.9, -1.6, 1.0)
    jar(h, 3.2, -2.5, .8)
    h.entry = [0, 0, -.4]
    return h


def nest(h, r=1.25, high=.95):
    """Woven of twigs, somebody stands in it."""
    wicker = paint.WICKER.of(fine=70)
    h.round([(r * .35, -.35), (r * .85, 0), (r, high * .55), (r * 1.04, high)], wicker, 14, repeat=5)
    h.round([(r * 1.04, high), (r * .94, high), (r * .8, .1)], wicker.dyed(.7, .65, .6), 14, repeat=5)
    h.disc(r * .84, .1, paint.OLD_BOARDS, 14)
    for k in range(16):
        a = 2.39 * k
        q = a + .55
        y = high * (.1 + .9 * (k % 5) / 5)
        h.log((math.sin(a) * r * 1.02, y, math.cos(a) * r * 1.02), (math.sin(q) * r * 1.15, y + h.rnd(-.1, .3), math.cos(q) * r * 1.15), .035, WOOD, sides=4)


def sentry():
    """A nest in a dead tree, a ladder goes up to it; whoever is free sleeps in the hut below."""
    h = House(141)
    # The hut with the door
    hut(h, 0, -2.5, 1.55, 2.2, 4.5, paint.GREEN_FOOT, (90, 180), 1.35, .65, 2, 8, .8, door=(1.1, 1.9))
    # The tree
    x, z = -2.5, -3.0
    bark = paint.BARK.dyed(1.1, 1.0, .9)
    line = [(x, -.3, z), (x - .1, 1.6, z + .05), (x + .1, 3.4, z - .1), (x, 4.9, z)]
    for k, (a, b) in enumerate(zip(line, line[1:])):
        h.log(a, b, .48 - .09 * k, bark, paint.LOG_END, 9, .84)
    for a, b, r in (((x, .2, z), (x - .95, -.15, z + .5), .24), ((x, .2, z), (x + .6, -.15, z + .8), .24), ((x, .2, z), (x - .3, -.15, z - .95), .24), ((x + .05, 3.1, z), (x - 1.5, 4.7, z - .5), .2), ((x + .05, 3.3, z), (x + 1.35, 4.8, z - .6), .2), ((x, 3.6, z), (x + .1, 4.9, z + 1.1), .18), ((x - 1.5, 4.7, z - .5), (x - 2.0, 6.2, z - .7), .13), ((x + 1.35, 4.8, z - .6), (x + 1.6, 6.5, z - 1.0), .13), ((x - 1.05, 4.2, z - .35), (x - 2.0, 4.6, z + .3), .09)):
        h.log(a, b, r, bark, paint.LOG_END, 7, .6)
    with h.at(x, 4.95, z):
        nest(h, 1.3, 1.0)
        for s, c in ((-1, .9), (1, .9), (1, -.9), (-1, -.9)):
            h.log((s * .88, 0, c), (s * .85, 2.3, c), .06, WOOD, sides=5)
        thatch(h, 1.75, 2.0, 3.6, 1.5, skirts=2, sides=8, bend=1.2, tip=.14, knob=False)
    flagpole(h, x, 8.4, z, 1.3, .8)
    rungs(h, (x - .1, -.1, z + 2.05), (x, 5.6, z + 1.25))
    with h.at(x + .42, 1.9, z + .25, turn=45):
        skull(h, 0, 0, .05, .6)
    fire(h, 1.9, -.6)
    spears(h, 2.6, -1.8, -20, 1.4, 4)
    jar(h, 1.8, -3.9, .9)
    h.entry = [0, 0, -.2]
    return h


def scout_house():
    """A slender round tower with a nest of wood on top; maps of hide hang at its foot."""
    h = House(142)
    with h.at(0, 0, -2.9):
        out = drum(h, 1.75, 6.3, foot=paint.BOARD_FOOT, sides=14, gap=(23, 2.0), lean=.62)
        for a, y in ((-70, 2.0), (80, 2.4), (180, 2.0), (-25, 3.5), (150, 4.2), (20, 4.9), (-100, 4.5)):
            with on(h, out, a, y, 8):
                shutter(h, 0, 0, .58)
        for y in (3.1,):
            h.round([(out(y) + .02, y), (out(y + .35) + .02, y + .35)], paint.ZIGZAG, 14, repeat=7)
        for k in range(8):
            a = 2 * math.pi * k / 8
            h.log((math.sin(a) * .95, 5.45, math.cos(a) * .95), (math.sin(a) * 1.75, 6.25, math.cos(a) * 1.75), .075, WOOD, sides=5)
        h.disc(1.5, 6.2, paint.OLD_BOARDS.dyed(.5, .45, .4), 14, True)
        with h.at(y=6.35):
            nest(h, 1.65, 1.0)
            for k in range(5):
                a = 2 * math.pi * k / 5 + .3
                h.log((math.sin(a) * 1.4, 0, math.cos(a) * 1.4), (math.sin(a) * 1.3, 2.3, math.cos(a) * 1.3), .065, WOOD, sides=5)
            thatch(h, 2.15, 2.0, 4.0, 1.9, skirts=2, sides=9, bend=1.2, tip=.13)
    porch(h, -.95, 1.15, 1.95, 1.1, top=2.45, broad=1.9)
    # A map on a hide
    with h.at(2.5, 0, -1.3, turn=-16, lean=-10):
        for s in (-1, 1):
            h.log((s * .95, -.1, 0), (s * .9, 2.2, 0), .065, WOOD, sides=6)
        for y in (.35, 2.05):
            h.log((-1.15, y, 0), (1.15, y, 0), .055, WOOD, sides=5)
        skin(h, paint.HALF_HIDE, 0, .45, .06, 1.5, tint=(1.35, 1.25, 1.05))
        for p, q, c in (((-.5, .8), (-.2, 1.1), (.15, .35, .8)), ((-.2, 1.1), (.05, 1.05), (.15, .35, .8)), ((.05, 1.05), (.35, 1.5), (.15, .35, .8)), ((.28, .75), (.5, .95), (.8, .12, .1)), ((.5, .75), (.28, .95), (.8, .12, .1))):
            h.beam((*p, .15), (*q, .15), .07, .03, paint.PLASTER.dyed(*c))
    for k in range(3):
        h.log((-1.9 - .18 * k, -.05, -.8 + .1 * k), (-1.6 - .1 * k, 2.1, -1.5), .045, WOOD, sides=5)
    basket(h, -2.5, -.4, .42, .6)
    h.log((-2.9, .72, -.4), (-2.1, .72, -.4), .14, paint.CLOTHS[0], sides=7)
    jar(h, -2.7, -1.9, .95)
    h.bush(1.8, -4.4, .5)
    for t in (0, 70):
        leaves(h, -1.9, 0, -4.2, 1.1, .9, turn=t)
    h.entry = [0, 0, -.4]
    return h


HOUSES = {"recruit-hall": barracks, "citadel": citadel, "high-tower": high_tower, "sentry": sentry, "scout-house": scout_house}
