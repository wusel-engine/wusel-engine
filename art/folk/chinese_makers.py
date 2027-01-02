# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Houses for the Chinese of The Settlers II - 10th Anniversary after the rules of Widelands: where their soldiers keep watch and
where they spin gold, weave, smoke, breed fish and spiders, plant and build boats. See `chinese.py`."""
import math
import numpy as np
from kit import House
import paint
from african_farms import bed
from chinese import END, WOOD, basket, gate, hole, jar, lantern, plinth, post, rail, swept, tub, walls
from chinese_town import RED, banner, gong, halberds, panes, sides, stone_lamp, tree
from roman_crafts import table
from roman_makers import anvil, cuirass, fire_arch, helmet, hung, loom
from roman_town import BLUE, CLOTH, YELLOW
from roman_town import RED as RED_CLOTH
from roman_yards import boat, fish

GOLD = paint.GILT.dyed(1.15, 1.1, 1.0)
THREAD = CLOTH.dyed(1.25, .95, .25)
WEB = CLOTH.dyed(1.1, 1.1, 1.15)
DARK_STONE = paint.STONES.dyed(.72, .74, .78)


# What they have in common

def hall(h, x, z, w, d, low, top, ridge, half, roof=paint.ROOF_BLACK, tiles=paint.CREST, door=None, front=(), side=(), back=(), area=paint.PAPER, paint_=paint.CREAM, wood=WOOD, frieze=paint.FRIEZE.of(fine=118),
         gaps=(), over=.8, rise=.45, foot=True, gables=None, rows=(1.15, 2.3), wide=.9, posts=(), r=.19, stone=paint.RUBBLE):
    """One floor of a house with its roof. `door`: the picture of its gate, at x = 0. Windows: how far along their wall."""
    if foot:
        plinth(h, w, d, low, x, z, stone)
    at = w - x
    holes = list(gaps) + ([hole(at, 1.35, 2.1, low)] if door else [])
    walls(h, w, d, low, top, x, z, holes, paint_=paint_, wood=wood, frieze=frieze, posts=posts)
    s = sides(w, d, x, z)
    entry = None
    if door:
        with h.on(*s["f"]):
            gate(h, at, 1.35, 2.1, low, door, wood, two=True)
        entry = list(h.entry)
    for k, many in (("f", front), ("l", side), ("r", side), ("b", back)):
        if many:
            panes(h, s[k], many, low + rows[0], low + rows[1], wide, area)
    swept(h, w, d, top, ridge, half, over, rise, x, z, roof, tiles, r=r, gables=gables)
    return s, entry


def slope(h, x, z, w, d, high, more, stone=DARK_STONE, holes=(), top=paint.PALE_BLOCKS):
    """A foot of great stones, `more` wider below than above. Its holes are in the front, from the left end of its lower edge."""
    low, up = [(x - w - more, z + d + more), (x + w + more, z + d + more), (x + w + more, z - d - more), (x - w - more, z - d - more)], [(x - w, z + d), (x + w, z + d), (x + w, z - d), (x - w, z - d)]
    long_up = math.hypot(high, more)
    for n in range(4):
        a, b = np.array((low[n][0], 0, low[n][1]), float), np.array((low[(n + 1) % 4][0], 0, low[(n + 1) % 4][1]), float)
        long = float(np.linalg.norm(b - a))
        right = (b - a) / long
        u = np.array((up[n][0], high, up[n][1]), float) - a - right * more
        h.flat([(0, 0), (long, 0), (long - more, long_up), (more, long_up)], stone, tuple(a), tuple(right), tuple(u), holes=holes if n == 0 else ())
        h.flat([(0, 0), (long, 0), (long, .3), (0, .3)], stone, (a[0], -.3, a[2]), tuple(right))
        # The edge stones
        p, q = low[n], up[n]
        h.beam((p[0], -.1, p[1]), (q[0], high, q[1]), .3, .3, stone.dyed(1.15, 1.15, 1.15), closed=False)
    h.box((x - w - .08, high - .1, z - d - .08), (x + w + .08, high + .12, z + d + .08), paint.PALE_BLOCKS, top=top)


def flagpole(h, x, y, z, high=1.9, size=.95):
    h.log((x, y - .25, z), (x, y + high, z), .07, paint.RED_BEAM, sides=7)
    h.ball(x, y + high + .1, z, .15, paint.GILT, 8, 5)
    h.flag(x, y + high, z, size)


def slits(h, wall, middles, low, high, wide=.34):
    with h.on(*wall):
        for m in middles:
            h.hollow(m - wide / 2, low, m + wide / 2, high, .02, paint.GLOOM)
            h.frame(m - wide / 2, low, m + wide / 2, high, .09, .08, WOOD, True, .05)


def bridge(h, x, z, turn, long=3.0, wide=.9, rise=.95, low=.35):
    """Red and round like a cat's back."""
    with h.at(x, low, z, turn=turn):
        n = 8
        line = [(-long / 2 + long * k / n, rise * math.sin(math.pi * k / n)) for k in range(n + 1)]
        for (a, p), (b, q) in zip(line, line[1:]):
            h.beam((a, p, 0), (b, q, 0), .1, wide, RED, closed=False, up=(0, 1, 0))
            for s in (-1, 1):
                h.beam((a, p + .62, s * wide / 2), (b, q + .62, s * wide / 2), .1, .1, paint.RED_BEAM, closed=False)
        for k, (a, p) in enumerate(line):
            if k % 2 == 0:
                for s in (-1, 1):
                    h.beam((a, p - .1, s * wide / 2), (a, p + .78, s * wide / 2), .11, .11, paint.RED_BEAM)
                    h.ball(a, p + .84, s * wide / 2, .09, paint.GILT, 6, 4)


def web(h, l, b, r, t, z=.0, rings=5, spokes=8):
    """Spun between the edges of a frame, on the wall one works on."""
    cx, cy = (l + r) / 2, (b + t) / 2
    ends = []
    for k in range(spokes):
        a = 2 * math.pi * (k + .5) / spokes
        f = min((r - l) / 2 / max(abs(math.cos(a)), 1e-6), (t - b) / 2 / max(abs(math.sin(a)), 1e-6))
        ends.append((f * math.cos(a), f * math.sin(a)))
        h.beam((cx, cy, z), (cx + ends[-1][0], cy + ends[-1][1], z), .035, .02, WEB, closed=False)
    for n in range(1, rings + 1):
        f = .17 * n
        for p, q in zip(ends, ends[1:] + ends[:1]):
            k = min(math.hypot(*p), math.hypot(*q), min(r - l, t - b) / 2 * 1.15)
            e = [(cx + v[0] / math.hypot(*v) * f * k, cy + v[1] / math.hypot(*v) * f * k) for v in (p, q)]
            h.beam((*e[0], z), (*e[1], z), .028, .02, WEB, closed=False)


def spider(h, x, y, z, size=.2, tint=(.35, .2, .18)):
    """Sits on a web of the wall one works on."""
    c = paint.LIME.dyed(*tint)
    h.ball(x, y - size * .35, z, size * .62, c, 8, 5)
    h.ball(x, y + size * .4, z, size * .38, c.dyed(.8, .8, .8), 7, 4)
    for s in (-1, 1):
        for k in range(4):
            a = .9 - .6 * k
            knee = (x + s * size * 1.15 * math.cos(a), y + size * (.25 + 1.2 * math.sin(a)), z + size * .55)
            h.beam((x, y + size * .2, z), knee, size * .13, size * .13, c, closed=False)
            h.beam(knee, (x + s * size * 1.9 * math.cos(a), y + size * (.1 + 1.9 * math.sin(a)), z - .02), size * .1, size * .1, c, closed=False)


def frame(h, x, z, turn, wide, high, what, low=.35):
    """Of bamboo; `what(l, b, r, t)` fills it."""
    with h.at(x, 0, z, turn=turn):
        for s in (-1, 1):
            h.log((s * wide / 2, -.2, 0), (s * wide / 2, high + .2, 0), .07, paint.BAMBOO, paint.GREEN_WOOD, 6)
        for y in (low, high):
            h.log((-wide / 2 - .2, y, 0), (wide / 2 + .2, y, 0), .06, paint.BAMBOO, paint.GREEN_WOOD, 6)
        what(-wide / 2, low, wide / 2, high)


# Where their soldiers are

def barracks():
    """Two floors below red roofs with a wing on each side; weapons, drum and banners stand before the gate."""
    h = House(157)
    low = .4
    hall(h, -2.9, -4.1, 1.5, 1.6, low, 2.9, 4.5, .8, paint.ROOF_RED, front=(.8, 2.0), side=(.9, 2.3), back=(1.5,), paint_=paint.UPRIGHT, area=paint.BARS, frieze=None, rows=(1.0, 1.95))
    hall(h, 2.9, -4.1, 1.5, 1.6, low, 2.9, 4.5, .8, paint.ROOF_RED, front=(1.0, 2.2), side=(.9, 2.3), back=(1.5,), paint_=paint.UPRIGHT, area=paint.BARS, frieze=None, rows=(1.0, 1.95))
    _, entry = hall(h, 0, -4.0, 1.9, 2.1, low, 3.4, 4.9, 1.2, paint.ROOF_RED, door=paint.DRAGON_GATE, side=(), back=(1.2, 2.6), wood=paint.RED_BEAM, over=.7)
    hall(h, 0, -4.0, 1.45, 1.5, 4.0, 5.9, 8.0, .8, paint.ROOF_RED, tiles=paint.GILT, front=(.85, 2.05), side=(.9, 2.1), back=(1.45,), wood=paint.RED_BEAM, over=.85, rise=.55, foot=False, rows=(.6, 1.3), wide=.85)
    flagpole(h, 0, 8.0, -4.0, 1.6)
    for s in (-1, 1):
        lantern(h, s * 1.15, 2.15, -1.35, .6, .5)
        banner(h, s * 4.5, -1.3, 4.3, 0, wide=.75, long=2.1)
    halberds(h, 2.9, -1.3, -6)
    gong(h, -2.8, -.9, 14, .95)
    h.entry = entry
    return h


def outpost():
    """A little castle with black roofs on a foot of grey stone."""
    h = House(158)
    z = -4.0
    with h.at(-1.0, 0, 0):
        slope(h, 0, z, 2.2, 1.9, 1.2, .35)
        hall(h, 0, z, 2.1, 1.8, 1.3, 3.5, 5.0, 1.2, front=(), frieze=None, foot=False, over=.75)
        s = sides(2.1, 1.8, 0, z)
        slits(h, s["f"], (.7, 1.5), 2.1, 2.9)
        for k in "lrb":
            slits(h, s[k], (.8, 1.8, 2.8), 2.1, 2.9)
        hall(h, 0, z, 1.35, 1.2, 4.1, 5.8, 7.8, .6, front=(), frieze=None, foot=False, over=.75, rise=.5, paint_=paint.UPRIGHT)
        t = sides(1.35, 1.2, 0, z)
        for k in "frlb":
            panes(h, t[k], (math.dist(*t[k]) / 2,), 4.75, 5.5, 1.5, paint.BARS)
        flagpole(h, 0, 7.8, z, 1.7)
    # The gate house stands out to the front
    _, entry = hall(h, 0, -1.9, 1.15, .95, .25, 2.9, 4.1, .35, door=paint.IRON_GATE, side=(), over=.6, rise=.4, r=.16, frieze=None)
    for s in (-1, 1):
        lantern(h, s * .98, 1.75, -.62, .5, .4)
    hall(h, 2.4, -3.3, 1.1, 1.3, .9, 2.9, 4.1, .4, front=(1.1,), side=(1.3,), frieze=None, stone=DARK_STONE, over=.6, rise=.4, r=.16, rows=(.7, 1.5), area=paint.BARS)
    stone_lamp(h, 2.1, -.3, .95)
    halberds(h, -2.6, -.5, 8, 1.7, 4)
    tree(h, 3.3, -5.4, 2.4, lean=-1)
    h.entry = entry
    return h


def high_tower():
    """Four roofs, one above the other, on a foot of stone as high as a house."""
    h = House(159)
    z = -4.2
    slope(h, 0, z, 2.3, 2.3, 3.0, .95)
    # The gate has its own little porch before the stones
    with h.on((-1.1, -.95), (1.1, -.95)):
        h.wall((0, 0), (2.2, 0), 2.7, paint.PALE_BLOCKS, -.2, [hole(1.1, 1.35, 2.1, .1)])
        gate(h, 1.1, 1.35, 2.1, .1, paint.IRON_GATE, two=True)
    entry = list(h.entry)
    for a, b in (((1.1, -.95), (1.1, -2.2)), ((-1.1, -2.2), (-1.1, -.95))):
        h.wall(a, b, 2.7, paint.PALE_BLOCKS, -.2)
    swept(h, 1.1, .6, 2.7, 3.6, .7, .4, .3, 0, -1.6, paint.ROOF_RED, r=.14, tail=.18)
    y = 3.1
    for n, (w, high, ridge) in enumerate(((2.05, 1.75, 1.15), (1.65, 1.6, 1.05), (1.28, 1.5, .95), (.92, 1.4, 1.9))):
        walls(h, w, w, y, y + high, 0, z, frieze=None, wood=paint.RED_BEAM if n % 2 else WOOD)
        s = sides(w, w, 0, z)
        for k in "frbl":
            m = 2 * w
            slits(h, s[k], [m * (c + .5) / (4 - n) for c in range(4 - n)], y + .5, y + 1.2, .32)
        swept(h, w, w, y + high, y + high + ridge, .0 if n < 3 else .35, .85, .5, 0, z, paint.ROOF_RED, paint.GILT if n == 3 else paint.CREST, r=.16)
        y += high + .42
    h.round_at((0, y + 1.4, z), [(.15, 0), (.26, .18), (.1, .36)], paint.GILT, 8)
    flagpole(h, 0, y + 1.6, z, 1.6, 1.0)
    banner(h, 3.5, -.6, 4.2, 0, wide=.75, long=2.1)
    stone_lamp(h, -1.75, .1, 1.0)
    halberds(h, -3.1, -.1, 14, 1.5, 4)
    tree(h, 3.9, -3.4, 2.2, lean=-1)
    h.entry = entry
    return h


def scout_house():
    """A slender tower of boards, red and open at its top; the scouts live in the low house before it."""
    h = House(160)
    z = -4.9
    x = 1.5
    plinth(h, 1.2, 1.2, .35, x, z)
    walls(h, 1.15, 1.15, .35, 6.0, x, z, paint_=paint.UPRIGHT, frieze=None, rail=3.2)
    s = sides(1.15, 1.15, x, z)
    for k in "frbl":
        slits(h, s[k], (1.15,), 4.3, 5.1, .3)
    h.box((x - 1.6, 5.95, z - 1.6), (x + 1.6, 6.12, z + 1.6), paint.RED_BEAM, top=paint.FAIR_BOARDS, bottom=True)
    c = [(x - 1.5, z + 1.5), (x + 1.5, z + 1.5), (x + 1.5, z - 1.5), (x - 1.5, z - 1.5)]
    for a, b in zip(c, c[1:] + c[:1]):
        rail(h, a, b, 6.2, .6, paint.RED_FRET, paint.RED_BEAM)
        post(h, *a, 8.1, 6.1, .1, False)
    swept(h, 1.5, 1.5, 8.05, 9.9, .5, .65, .55, x, z, paint.ROOF_CRIMSON, r=.17)
    lantern(h, x, 7.15, z + 1.35, .5, .4)
    flagpole(h, x, 9.9, z, 1.3, .85)
    _, entry = hall(h, -.9, -3.0, 2.0, 1.4, .3, 2.7, 4.3, 1.1, paint.ROOF_CRIMSON, door=paint.PLAIN_DOOR, front=(.9,), side=(1.4,), back=(1.0,), frieze=None, rows=(.85, 1.85))
    # A map lies on the table
    with h.at(2.6, 0, -1.3, turn=-12):
        h.box((-.75, .66, -.45), (.75, .76, .45), WOOD, top=paint.FAIR_BOARDS, bottom=True)
        for a in (-.62, .62):
            for b in (-.34, .34):
                h.beam((a, -.1, b), (a, .68, b), .1, .1, paint.RED_BEAM, closed=False)
        h.panel_flat((-.55, -.3), (.55, .3), .775, paint.CREAM.dyed(1.05, .95, .75))
        for p, q, t in (((-.4, .1), (-.05, -.12), (.2, .4, .9)), ((-.05, -.12), (.35, .0), (.2, .4, .9)), ((.2, .15), (.36, .24), (.8, .15, .1)), ((.36, .15), (.2, .24), (.8, .15, .1))):
            h.beam((p[0], .785, p[1]), (q[0], .785, q[1]), .05, .02, paint.CREAM.dyed(*t), closed=False)
        for u in (-.58, .58):
            h.log((u, .8, -.34), (u, .8, .34), .045, WOOD, sides=6)
    banner(h, -3.7, -1.1, 3.9, 0, wide=.7, long=1.9)
    jar(h, -3.0, -.6, .8)
    h.entry = entry
    return h


# Where they make things

def gold_spinner():
    """Green roofs with golden ridges; a great wheel turns in the open gate and draws gold out into thread."""
    h = House(161)
    x, z, low = -1.4, -3.7, .35
    w, d = 2.6, 1.7
    _, entry = hall(h, x, z, w, d, low, 3.1, 5.2, 1.5, paint.ROOF_GREEN, paint.GILT, door=paint.LATTICE_DOOR, side=(.95, 2.45), back=(1.3, 3.6), gaps=[(.45, low, 2.75, 2.7)], posts=(.4,))
    with h.on(*sides(w, d, x, z)["f"]):
        h.hollow(.45, low, 2.75, 2.7, 1.2, paint.GLOOM)
        h.frame(.45, low, 2.75, 2.7, .16, .14, WOOD, False, .1)
        with h.moving("work", "spin", (1.6, 1.45, -.25), (0, 0, 1), 360, 2.6):
            for a in range(8):
                t = 2 * math.pi * a / 8
                u = t + 2 * math.pi / 8
                h.beam((1.6, 1.45, -.25), (1.6 + .85 * math.cos(t), 1.45 + .85 * math.sin(t), -.25), .06, .06, GOLD, closed=False)
                h.beam((1.6 + .85 * math.cos(t), 1.45 + .85 * math.sin(t), -.25), (1.6 + .85 * math.cos(u), 1.45 + .85 * math.sin(u), -.25), .11, .16, GOLD, closed=False)
            h.ball(1.6, 1.45, -.25, .17, paint.RED_BEAM, 8, 5)
        for s in (-1, 1):
            h.beam((1.6 + s * .55, low, -.45), (1.6, 1.5, -.45), .1, .1, paint.RED_BEAM, closed=False)
        h.string((2.35, 1.9, -.25), (2.95, 1.15, .75), .035, THREAD)
        h.round_at((2.95, .55, .8), [(.06, 0), (.24, .15), (.24, .45), (.06, .6)], THREAD, 9)
    hall(h, 2.5, -4.7, 1.35, 1.4, low, 4.3, 6.3, .7, paint.ROOF_GREEN, paint.GILT, front=(1.35,), side=(1.4,), back=(1.35,), rows=(2.3, 3.2), rise=.5, wide=1.2)
    # Thread dries on a frame of bamboo
    def skeins(l, b, r, t):
        for c in range(6):
            u = l + (r - l) * (c + .5) / 6
            for s in (-1, 1):
                h.log((u, t, s * .05), (u + .02, t - 1.25, s * .09), .075, THREAD, sides=6)
            h.ball(u + .02, t - 1.3, 0, .13, THREAD, 7, 4)
    frame(h, 3.1, -1.9, -8, 2.3, 1.95, skeins, .2)
    with h.at(-3.7, 0, -.7, turn=8):
        h.box((-.7, .62, -.4), (.7, .72, .4), WOOD, top=paint.FAIR_BOARDS, bottom=True)
        for a in (-.58, .58):
            for b in (-.3, .3):
                h.beam((a, -.1, b), (a, .64, b), .1, .1, paint.RED_BEAM, closed=False)
        for c, u in enumerate((-.45, -.1, .3)):
            h.round_at((u, .72, .05 * (-1) ** c), [(.16, 0), (.17, .05), (.07, .08), (.07, .32), (.17, .35), (.16, .4)], THREAD if c != 1 else GOLD, 9)
    basket(h, 1.5, -.2, .4, .42, GOLD)
    stone_lamp(h, 3.7, -.6, .9)
    tree(h, -3.4, -6.1, 2.4)
    h.entry = entry
    return h


def weaving_mill():
    """A loom stands in the open gate, silk in many colours hangs beside the house."""
    h = House(162)
    x, z, low = -1.2, -4.0, .35
    w, d = 2.7, 1.9
    _, entry = hall(h, x, z, w, d, low, 3.0, 4.7, 1.6, paint.ROOF_BLACK, door=paint.LATTICE_DOOR, side=(1.0, 2.8), back=(1.3, 3.9), gaps=[(.5, low, 2.85, 2.65)], posts=(.45,))
    with h.on(*sides(w, d, x, z)["f"]):
        h.hollow(.5, low, 2.85, 2.65, 1.7, paint.GLOOM)
        h.frame(.5, low, 2.85, 2.65, .16, .14, WOOD, False, .1)
        with h.at(0, low, 0):
            loom(h, 1.68, -.45, 0, RED_CLOTH, 1.02)
    hall(h, x, z, 1.6, 1.25, 3.95, 5.4, 7.2, .9, paint.ROOF_BLACK, front=(.85, 2.35), side=(1.25,), back=(1.6,), foot=False, frieze=None, rows=(.45, 1.1), wide=1.1)
    def silks(l, b, r, t):
        for c, tint in enumerate((RED_CLOTH, YELLOW, BLUE)):
            u = l + .08 + (r - l - .1) * c / 3
            hung(h, (u, t + .05, 0), (u + (r - l) / 3 - .1, t + .05, 0), 1.65, tint, 3)
    frame(h, 3.3, -2.9, -10, 2.5, 2.25, silks, .2)
    for a, b, t in ((2.3, -.6, RED), (3.2, -.9, paint.LAKE.dyed(.8, .9, 1.3)), (3.0, .1, paint.CREAM.dyed(1.1, .8, .15))):
        tub(h, a, b, .42, .5, t, 10)
    with h.at(-2.9, 0, -.6):
        h.round([(.3, 0), (.5, .28), (.5, .36)], paint.BAMBOO_WALL.of(fine=90), 10, repeat=2)
        for a, c, t in ((-.18, -.1, RED_CLOTH), (.2, -.1, BLUE), (0, .2, YELLOW), (0, 0, (.95, .9, .8))):
            h.ball(a, .42 + (.14 if c == 0 else 0), c, .19, CLOTH.dyed(*t), 8, 5)
    jar(h, -4.2, -1.2, .85)
    tree(h, 3.6, -5.6, 2.4, lean=-1)
    h.entry = entry
    return h


def spider_farm():
    """Spiders spin in the gate and on a frame of bamboo; their silk is wound up on spools."""
    h = House(163)
    x, z, low = -1.2, -4.0, .35
    w, d = 2.7, 1.9
    _, entry = hall(h, x, z, w, d, low, 3.0, 4.7, 1.6, paint.ROOF_BLACK, door=paint.PLAIN_DOOR, side=(1.0, 2.8), back=(1.3, 3.9), gaps=[(.5, low, 2.85, 2.65)], posts=(.45,), paint_=paint.WARM_CREAM)
    with h.on(*sides(w, d, x, z)["f"]):
        h.hollow(.5, low, 2.85, 2.65, .8, paint.GLOOM)
        h.frame(.5, low, 2.85, 2.65, .16, .14, WOOD, False, .1)
        web(h, .5, low, 2.85, 2.65, -.02)
        with h.moving("work", "slide", (0, 0, 0), (.5, .8, 0), .45, 3.0):
            spider(h, 1.55, 1.25, .05, .24, (.75, .25, .1))
    hall(h, x, z, 1.5, 1.2, 3.95, 5.4, 7.2, .8, paint.ROOF_BLACK, front=(.8, 2.2), side=(1.2,), back=(1.5,), foot=False, frieze=None, rows=(.45, 1.1), wide=1.0, area=paint.BARS)
    def spun(l, b, r, t):
        web(h, l, b, r, t, .0, 5, 8)
        spider(h, .05, (b + t) / 2, .05, .22, (.22, .2, .24))
        h.ball(.55, (b + t) / 2 + .5, .06, .09, WEB, 6, 4)
    frame(h, 3.3, -2.6, -14, 2.3, 2.5, spun, .25)
    for a, b in ((2.2, -.5), (2.75, -.2), (3.3, -.6)):
        h.round_at((a, 0, b), [(.24, 0), (.24, .06), (.1, .1), (.19, .16), (.19, .42), (.1, .48), (.24, .52), (.24, .58)], WEB, 9)
    basket(h, -2.9, -.6, .45, .45, WEB)
    tree(h, 3.5, -5.5, 2.5, lean=-1)
    h.entry = entry
    return h


def smokery():
    """A house of boards below brown roofs with a vent on its ridge; fire burns behind a round mouth of stone."""
    h = House(164)
    x, z, low = -1.5, -3.9, .35
    w, d = 2.6, 1.8
    plinth(h, w, d, low, x, z)
    _, entry = hall(h, x, z, w, d, low, 3.0, 4.9, 1.5, paint.ROOF_BROWN, door=paint.PLAIN_DOOR, side=(.95, 2.65), back=(1.3, 3.8), gaps=[(.7, low, 2.3, 1.75)], paint_=paint.UPRIGHT, frieze=None, foot=False, area=paint.BARS, rows=(1.1, 2.0))
    with h.on(*sides(w, d, x, z)["f"]):
        # The mouth, its stones in a ring
        h.hollow(.7, low, 2.3, 1.75, .9, paint.SOOT)
        for k in range(9):
            a = math.pi * k / 8
            with h.at(1.5 + .88 * math.cos(a), low + .55 + .88 * math.sin(a), .08, roll=math.degrees(a)):
                h.box((-.17, -.19, -.12), (.17, .19, .14), DARK_STONE.dyed(1.2, 1.2, 1.2), bottom=True)
        for s in (-1, 1):
            h.box((1.5 + s * .88 - .17, low - .3, -.1), (1.5 + s * .88 + .17, low + .4, .22), DARK_STONE.dyed(1.2, 1.2, 1.2))
        h.box((.75, low, -.8), (2.25, low + .16, -.05), paint.EMBERS.of(fine=60))
        for k in range(3):
            h.log((1.0, low + .2 + .06 * k, -.5 + .15 * k), (2.0, low + .22 + .04 * k, -.3 - .1 * k), .07, paint.BARK.dyed(.6, .5, .45), sides=5)
        h.burst("fire", (1.5, low + .25, -.2))
    # The vent
    walls(h, .95, .6, 4.1, 5.2, x, z, frieze=None, paint_=paint.BARS)
    swept(h, .95, .6, 5.2, 6.3, .55, .5, .35, x, z, paint.ROOF_BROWN, r=.15, tail=.2)
    h.burst("smoke", (x - .7, 5.3, z + .7))
    h.burst("smoke", (x + .7, 5.3, z + .7), 1.3)
    # The open side: fish on racks below a roof of its own
    h.box((1.45, -.3, -5.4), (4.5, .2, -2.3), paint.RUBBLE, top=paint.PALE_BLOCKS)
    for a in (1.7, 4.25):
        for b in (-5.15, -2.55):
            post(h, a, b, 2.6, .2, .11, False)
    swept(h, 1.3, 1.3, 2.55, 3.9, .75, .55, .35, 2.98, -3.85, paint.ROOF_BROWN, r=.15, tail=.2)
    for b in (-4.6, -3.1):
        h.log((1.7, 2.05, b), (4.25, 2.05, b), .055, paint.BAMBOO, paint.GREEN_WOOD, 6)
        for c in range(6):
            fish(h, 2.0 + .4 * c, 1.6, b, 15, .85, (.95, .72, .44), True)
    for b in (-4.0,):
        h.box((2.2, .2, b - .35), (3.8, .5, b + .35), DARK_STONE, top=paint.EMBERS)
        h.burst("whitesmoke", (3.0, .6, b))
    h.pile(2.7, -.9, 1.6, .14, 3, 4, turn=8)
    basket(h, 1.45, -.5, .42, .45, paint.FISH)
    tub(h, -3.2, -.8, .45, .55, paint.LAKE, 10)
    h.entry = entry
    return h


# Where they breed, plant and build boats

def fish_breeder():
    """A red bridge bends over the pond beside the house; golden fish swim in it."""
    h = House(165)
    _, entry = hall(h, -.9, -4.4, 2.1, 1.5, .3, 2.8, 4.7, 1.2, paint.ROOF_BLACK, door=paint.PLAIN_DOOR, front=(.95,), side=(1.5,), back=(1.1, 3.1), rows=(.9, 1.9))
    l, r, k, f = 1.3, 4.9, -3.7, .6
    h.box((l, -.25, k), (r, .12, f), DARK_STONE, top=paint.LAKE)
    for a, b in (((l - .25, k - .25), (r + .25, k)), ((l - .25, f), (r + .25, f + .25)), ((l - .25, k), (l, f)), ((r, k), (r + .25, f))):
        h.box((a[0], -.3, a[1]), (b[0], .42, b[1]), DARK_STONE, top=paint.PALE_BLOCKS)
    bridge(h, (l + r) / 2, -1.9, 0, 4.0, .85, .95, .35)
    for a, b, t, tint in ((2.0, -.2, 40, (1.5, .62, .2)), (3.1, .0, -70, (1.5, .62, .2)), (4.1, -.6, 160, (1.3, 1.25, 1.15)), (2.4, -3.0, 20, (1.5, .62, .2)), (3.9, -3.1, -120, (1.3, 1.25, 1.15))):
        with h.at(a, .15, b, turn=t, lean=90):
            fish(h, 0, 0, 0, 0, .95, tint)
    for a, b in ((1.75, -3.25), (4.4, .1), (4.55, -2.7), (1.7, .15)):
        for c in range(3):
            q = h.rnd(.13, .2)
            h.round_at((a + .3 * math.sin(2.1 * c), .15, b + .24 * math.cos(2.1 * c)), [(q, 0), (0, .012)], paint.GRAIN.dyed(.35, .8, .25), 8)
        h.ball(a, .22, b, .09, paint.CREAM.dyed(1.15, .6, .75), 6, 4)
    stone_lamp(h, -1.5, -1.6, .95)
    def strung(l_, b, r_, t):
        for c in range(4):
            h.string((l_ + .1, t - .35 * c, 0), (r_ - .1, t - .35 * c, 0), .025, WEB)
            h.string((l_ + .2 + (r_ - l_ - .4) * c / 3, b, 0), (l_ + .2 + (r_ - l_ - .4) * c / 3, t, 0), .025, WEB)
    frame(h, -3.1, -1.5, 12, 1.5, 1.8, strung, .4)
    tub(h, -2.0, -.3, .42, .5, paint.LAKE, 10)
    tree(h, 3.6, -5.2, 2.7, lean=-1)
    h.entry = entry
    return h


def second_crop():
    """A farmhouse below steep straw, an open barn, and a long bed of dark roots."""
    h = House(166)
    straw = paint.CREST.dyed(.9, .75, .5)
    _, entry = hall(h, -.7, -4.2, 2.1, 1.6, .3, 2.5, 5.6, 1.2, paint.ROOF_STRAW, straw, door=paint.PLAIN_DOOR, front=(.85,), side=(1.6,), back=(1.1, 3.1), paint_=paint.WARM_CREAM, frieze=None, rows=(.85, 1.75), rise=.2, r=.17)
    # The barn
    h.box((2.2, -.3, -6.1), (4.8, .15, -3.6), paint.RUBBLE, top=paint.PALE_BLOCKS)
    for a, b in (((4.65, -3.75), (4.65, -5.95)), ((4.65, -5.95), (2.35, -5.95)), ((2.35, -5.95), (2.35, -3.75))):
        h.wall(a, b, 2.0, paint.UPRIGHT, .1)
        h.wall(b, a, 2.0, paint.GLOOM, .1)
    for a in (2.35, 4.65):
        h.beam((a, .1, -3.75), (a, 2.1, -3.75), .18, .18, WOOD, closed=False)
    swept(h, 1.2, 1.15, 2.0, 3.4, .7, .4, .1, 3.5, -4.85, paint.ROOF_BLACK, r=.15, tail=.08)
    for a, b in ((3.0, -4.6), (3.8, -4.9)):
        h.sheaf(a, .15, b, .3, 1.1)
    bed(h, 1.2, -2.9, 4.5, .5, 5, .5, .42, (.5, .85, .45))
    bed(h, -4.4, -1.9, -1.1, .5, 3, .5, .42, (.5, .85, .45))
    root = paint.BARK.dyed(.55, .42, .5)
    basket(h, -3.5, -2.6, .42, .45, root)
    for c in range(4):
        h.log((-3.65 + .1 * c, .42, -2.75 + .07 * c), (-3.45 + .07 * c, .62, -2.45), .07, root, root, 6, .3)
    jar(h, -4.2, -3.2, .8)
    tree(h, -3.9, -5.8, 2.6)
    h.entry = entry
    return h


def ferry_yard():
    """An open hall of bamboo below straw, before it a boat whose ribs still show."""
    h = House(167)
    straw = paint.CREST.dyed(.9, .75, .5)
    x, z = -2.1, -4.6
    h.box((x - 2.3, -.3, z - 1.9), (x + 1.2, .1, z + 1.9), paint.RUBBLE, top=paint.PALE_BLOCKS)
    for a, b in (((x + 1.1, z + 1.8), (x + 1.1, z - 1.8)), ((x + 1.1, z - 1.8), (x - 2.2, z - 1.8)), ((x - 2.2, z - 1.8), (x - 2.2, z + 1.8))):
        h.wall(a, b, 3.0, paint.BAMBOO_WALL, .05)
        h.wall(b, a, 3.0, paint.GLOOM, .05)
    for a in (x - 2.2, x + 1.1):
        h.log((a, 0, z + 1.8), (a, 3.1, z + 1.8), .13, paint.ROUND_WOOD, END, 8)
    swept(h, 1.65, 1.8, 3.0, 5.8, .9, .7, .25, x - .55, z, paint.ROOF_STRAW, straw, r=.17, tail=.12)
    # Planks inside, and trestles
    for k in range(5):
        h.box((x - 1.9 + .05 * k, .1 + .12 * k, z - 1.5), (x - 1.0, .21 + .12 * k, z + 1.2), paint.FAIR_BOARDS, bottom=True)
    _, entry = hall(h, 1.5, -4.7, 1.95, 1.5, .3, 2.7, 4.3, 1.0, paint.ROOF_BLACK, door=paint.PLAIN_DOOR, front=(2.6,), side=(1.5,), back=(1.0, 2.8), rows=(.9, 1.85), frieze=None, over=.55, rise=.2)
    boat(h, -2.75, -.9, 62, .35, 3.9, .75, .62, paint.FAIR_BOARDS.dyed(.9, .7, .55))
    with h.at(-2.75, 0, -.9, turn=62):
        for c in (-1.0, 1.0):
            for s in (-1, 1):
                h.log((s * .8, -.1, c), (s * .25, .4, c), .08, WOOD, END, 6)
            h.beam((-.7, .3, c), (.7, .3, c), .12, .12, WOOD, END)
    for k in range(3):
        with h.at(3.2 + .25 * k, 0, -2.75, lean=-12, turn=4 * k):
            h.log((0, -.1, 0), (0, 2.3, 0), .045, paint.BAMBOO, paint.GREEN_WOOD, 5)
            h.box((-.12, 1.6, -.03), (.12, 2.35, .03), paint.FAIR_BOARDS, bottom=True)
    h.pile(3.0, -.9, 2.2, .13, 3, 4, turn=78, paint=paint.BAMBOO)
    tub(h, 1.35, -.9, .42, .5, paint.SOOT, 10)
    tree(h, 3.7, -5.6, 2.3, lean=-1)
    h.entry = entry
    return h


def armor_smithy():
    """Two fires burn under a great chimney beside the house; round shields and armour lie and stand before them."""
    h = House(168)
    x, z, low = -1.9, -4.1, .35
    w, d = 2.3, 1.8
    _, entry = hall(h, x, z, w, d, low, 3.1, 4.9, 1.3, paint.ROOF_RED, door=paint.PLAIN_DOOR, front=(.95, 3.65), side=(.95, 2.6), back=(1.2, 3.4), area=paint.BARS, rows=(1.0, 2.0))
    brick = paint.BRICKS.dyed(.8, .78, .86)
    l, r, f, k = .9, 4.3, -2.9, -5.6
    h.wall((l, f), (r, f), 2.7, brick, -.3, holes=[h.gap(.95, 1.0, 1.55, .5), h.gap(2.45, 1.0, 1.55, .5)])
    h.wall((r, k), (l, k), 2.7, brick, -.3)
    h.wall((r, f), (r, k), 2.7, brick, -.3)
    h.wall((l, k), (l, f), 2.7, brick, -.3)
    with h.on((l, f), (r, f)):
        for a in (.95, 2.45):
            fire_arch(h, a, 1.0, 1.55, .5)
        h.box((0, .28, 0), (3.4, .48, .35), paint.PALE_BLOCKS, top=paint.PALE_BLOCKS)
    swept(h, (r - l) / 2, (f - k) / 2, 2.7, 4.1, .9, .6, .35, (l + r) / 2, (f + k) / 2, paint.ROOF_RED, paint.CREST, r=.17)
    h.box((2.1, 3.0, -4.75), (3.1, 6.2, -3.75), brick)
    h.box((1.96, 5.75, -4.89), (3.24, 6.0, -3.61), paint.PALE_BLOCKS, top=paint.SOOT, bottom=True)
    h.burst("smoke", (2.6, 6.3, -4.25))
    anvil(h, 1.9, -1.2, 20)
    def steel(a, y, b, turn, size, tint, lean=-16):
        """A round shield that leans back, a boss in its middle."""
        with h.at(a, y, b, turn=turn, lean=lean, size=size), h.at(0, .6, 0, lean=90):
            h.round([(.6, -.04), (.6, .04), (.5, .1), (.2, .17)], paint.IRON.dyed(*tint), 14, repeat=2)
            h.round([(.2, .16), (.14, .26), (0, .3)], GOLD, 9)
            h.round([(.62, -.05), (.62, .07), (.54, .1)], GOLD, 14)
    table(h, 3.7, -1.1, 1.7, .9, .8, -8)
    for a, t in ((3.3, (1.3, 1.3, 1.4)), (4.1, None)):
        helmet(h, a, .8, -1.1, 15, .95, RED_CLOTH if t else BLUE, t)
    cuirass(h, -3.9, 0, -.9, 20, (.95, .95, 1.05), 1.0)
    for a, b, turn, tint in ((-2.95, -1.35, 10, (1.25, 1.3, 1.45)), (2.75, -2.25, -6, (1.1, 1.2, 1.45)), (4.75, -2.45, 24, (1.25, 1.3, 1.45))):
        steel(a, .0, b, turn, 1.1, tint)
    tub(h, .75, -.5, .4, .55, paint.LAKE, 10)
    tree(h, -5.0, -5.4, 2.3)
    h.entry = entry
    return h


HOUSES = {"recruit-hall": barracks, "outpost": outpost, "high-tower": high_tower, "scout-house": scout_house, "gold-spinner": gold_spinner, "weaving-mill": weaving_mill, "spider-farm": spider_farm, "smokery": smokery,
          "fish-breeder": fish_breeder, "second-crop": second_crop, "ferry-yard": ferry_yard, "armor-smithy": armor_smithy}
