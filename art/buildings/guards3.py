# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Guard huts for the four peoples of The Settlers III: the smallest military building of The Settlers II, for two soldiers.
Lower than the small towers these peoples have, and without their merlons and baskets.
blender -b --python guards3.py -- OUT NAME[,NAME] house|frame [times] [samples]"""
import os
import sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from heads3 import *


def rack(a, b, count, wood, shafts, high=25, tops=None):
    """Spears that lean at a rail from a to b."""
    if framed():
        return
    a, b = Vector((*a, 0)), Vector((*b, 0))
    d = (b - a).normalized()
    n = Vector((d.y, -d.x, 0))
    for p in (a, b):
        stick(p, p + UP * 15, 1.5, wood, n=8)
    beam(a + UP * 13.6 - d * 2, b + UP * 13.6 + d * 2, 2.2, wood)
    for i in range(count):
        p = a.lerp(b, (i + .5) / count)
        spear(p + n * 5, p - n * 1.2 + UP * high + d * (rnd.random() - .5) * 3, shafts, .85)
        if tops:
            box(p - n * .9 + UP * (high - 4), (2.6, 2.6, 2), tops, wear=.1)


def palisade(points, high, mat, r=2.1, rope=None):
    """Pointed stakes side by side."""
    for (x0, y0), (x1, y1) in zip(points, points[1:]):
        L = math.hypot(x1 - x0, y1 - y0)
        n = max(2, round(L / (2 * r)))
        for i in range(n):
            if few(.4):
                t = (i + .5) / n
                p = Vector((x0 + (x1 - x0) * t, y0 + (y1 - y0) * t, 0))
                h = high * (.93 + .12 * rnd.random())
                stick(p, p + UP * h, r, mat, n=8)
                stick(p + UP * h, p + UP * (h + 4.4), r, mat, .2, n=8)
        if rope and not framed():
            for h in (.35, .72):
                stick((x0, y0, high * h), (x1, y1, high * h), r * 1.25, rope, n=7)


def guard_roman():
    """A low house of grey blocks; its loft of timber stands out over the walls under four slopes of red tiles. Shields hang beside
    the door, spears lean at a rail, a fire burns in an iron basket."""
    _, clay, ridge, brick, slate, red = rome()
    stones, white, wood, gold = dark_blocks(), lime(), works3.trim(), works3.goldwood()
    W, D, H, T, G = 42, 42, 24, 43, 4.4
    door = (13, 30)
    for n, s in enumerate(shaft(0, 0, W, D, 0, H)):
        back(s)
        blocks(s, stones, 5.6, 9, 2, even=.4, gap=.09, skip=(lambda s_, z: door[0] < s_ < door[1]) if n == 1 else (lambda s_, z: 15 < s_ < 24 and 8 < z < 19) if n == 0 else None)
    for x, y in ((-.6, -.6), (W + .6, -.6), (-.6, D + .6)):
        quoins(x, y, H, white, 0, 7, 5)
    boarded_door(door[0] + 2, door[1] - 2, H - 1, red, wood)
    planks((14, -26, 0), M["plank"], 4)
    # the loft
    lo = (-G, -G, W + G, D + G)
    for n, s in enumerate(shaft(*lo, H + 2, T)):
        hole = (lambda i: i in (3, 4)) if n < 2 else (lambda i: False)
        c = [Vector(p) for p in s]
        for i in range(8 if few(.5) else 0):
            if not hole(i):
                p, q = c[0].lerp(c[1], i / 8), c[0].lerp(c[1], (i + 1) / 8)
                boards((p, q, q + UP * (T - H - 2), p + UP * (T - H - 2)), 1, [M["plank"], gold][(i * 3 + n) % 2], 1.2)
        back([p.lerp(c[2] if k < 2 else c[0], .004) for k, p in enumerate(c)], M["dark"])
        beam(c[0].lerp(c[1], .36) + UP * 5, c[0].lerp(c[1], .64) + UP * 5, 2.4, wood)
    skeleton(lo[0] + 1, lo[1] + 1, lo[2] - 1, lo[3] - 1, (H + 2, T - 1), 3.2, wood)
    for p, q in (((lo[0], lo[1]), (lo[2], lo[1])), ((lo[0], lo[1]), (lo[0], lo[3]))):
        for z, w, m in ((H + 1, 3.8, wood), (T, 3.2, wood)):
            beam((*p, z), (*q, z), w, m)
        n = 5
        for i in range(n + 1):                      # ends of the beams that carry it
            a = Vector((*p, H - .6)).lerp(Vector((*q, H - .6)), (i + .15) / (n + .3))
            o = Vector((0, -1, 0)) if p[1] == q[1] else Vector((-1, 0, 0))
            beam(a - o * 6, a + o * 2.2, 2.8, gold)
    for x, y in ((lo[0], lo[1]), (lo[2], lo[1]), (lo[0], lo[3])):
        upright((x, y, H + 1), (x, y, T), 3.6, wood)
    pyramid((W / 2, D / 2, 0), W / 2 + G + 3.4, T, T + 21, 6, 4.4, clay, wood, gold, 4)
    if not framed():
        shiny = shine("shiny", [(170, 96, 0), (250, 184, 30), (255, 240, 150)], .36, .35)
        lathe((W / 2, D / 2, T + 20), fine([(2.6, 0), (3.4, 2.6), (1.4, 5), (.3, 10)]), shiny, 16)
        crimson_ = material("crimson", [(130, 6, 6), (206, 22, 16), (244, 74, 48)], (.6, .6, .6), bump=.2)
        for x, z in ((7, 12.4), (36, 12.4)):        # shields with golden rims
            box((x, -3.2, z - 7.6), (10.4, 1.6, 15.2), shiny, wear=.2)
            box((x, -4.2, z - 6.6), (8.4, 1.6, 13.2), crimson_, wear=.2)
            disc((x, -5.4, z), (0, -1, 0), 2.5, shiny, None, True, .8)
    rack((-13, 8), (-13, 36), 4, wood, M["plank"], 27)
    fires((-15, -7, 0), 6, M["iron"], 9)
    if not framed():
        pave(10, -24, 33, -3, [white, stones[0]])


def guard_egypt():
    """One storey of golden blocks with a painted rim; on its roof a striped cloth between four red posts gives shade to who looks
    out. Shields of hide and a jar stand at the wall."""
    mats, trim, teeth = egypt()
    teal, paint = teals(), reds()
    bands = [teal[0], trim, teal[2], trim]
    shiny = shine("shiny", [(170, 96, 0), (250, 184, 30), (255, 240, 150)], .36, .35)
    W, D, H, I = 46, 46, 27, 5
    skeleton(3, 3, W - 3, D - 3, (H - 1,), 3.6, M["beam"], I)
    planks((8, -30, 0), M["plank"], 4)
    walls_(W, D, H, I, mats, trim, (1, 13, 33, 23), fans=1.5, big=(6.4, 11))
    crown(I, I, W - I, D - I, H, trim, bands, mats[2], 4, step=7.6)
    gate((23, 1.6, 0), (0, -1), 18, 22, mats, trim, 14, paint=[trim, teal[2]])
    # the shade on the roof
    ivory = material("ivory", [(196, 180, 140), (250, 242, 214)], (.6, .6, .6), bump=.1)
    a, b, z = I + 4, W - I - 4, H + 8
    for x, y in ((a, a), (b, a), (a, b), (b, b)):
        stick((x, y, z), (x, y, z + 21), 1.7, M["red"], 1.5, .03, 9)
        if not framed():
            lathe((x, y, z + 20.4), fine([(1.6, 0), (2.8, 1.8), (.3, 5)]), shiny, 12)
    if not framed():
        n, c = 9, (a + b) / 2
        for i in range(n):
            u0, u1 = a - 4 + (b - a + 8) * i / n, a - 4 + (b - a + 8) * (i + 1) / n
            roof = lambda s, y: Vector((c + (b - a + 8) / 2 * s, y, z + 25 - 6 * abs(s) ** 1.3 - 1.6 * math.sin((y - a) / (b - a) * math.pi)))
            m = [paint[0], ivory, teal[2], ivory][i % 4]
            v = [roof(s, y) for s in [j / 6 - 1 for j in range(13)] for y in (u0, u1)]
            mesh("cloth", v, [(2 * j, 2 * j + 1, 2 * j + 3, 2 * j + 2) for j in range(12)], m)
            e = roof(-1, u0), roof(-1, u1)
            mesh("fringe", [e[0], e[1], (e[0] + e[1]) / 2 - UP * 4.4], [(0, 1, 2)], m)
        for s in (-1, 0, 1):
            stick(roof(s, a - 5) - UP * .9, roof(s, b + 5) - UP * .9, 1.0, M["red"], n=7)
    # shields of hide, spears, a jar, a bowl of fire
    if not framed():
        for y, m_ in ((15, paint[0]), (29, teal[2])):
            c = Vector((-5.6, y, 11))
            v, k = [], 18
            for j in range(k):
                t = 2 * math.pi * j / k
                v.append(c + Vector((3.0 * math.sin(t) * .5, 5.4 * math.cos(t) * (1 if math.sin(t) < .4 else .82), 9.4 * math.sin(t))))
            mesh("shield", v, [tuple(range(k))], m_)
            curve(v + v[:1], 1.1, trim, 7, 0)
            curve([c + Vector((-1.6, 0, -7)), c + Vector((1.4, 0, 7.4))], .9, shiny, 7, 0)
    rack((-13, 36), (-13, 46), 2, M["red"], M["plank"], 27)
    jar((-9, -4, 0), .8, material("jar", [(96, 40, 8), (178, 92, 34), (236, 156, 90)], (.4, .4, .4), detail=5, bump=.4), teal[2])
    fires((50, -12, 0), 5.4, shiny, 9)


def guard_asian():
    """A house of plaster and dark red timber on a foot of green stones, one roof of blue tiles with golden ends; a gong in a frame to give
    the alarm, lances at a rail."""
    _, gold, lattice, _, white, chalk = cathay()
    maroon = crimson()
    ashlar = [material(f"block{i}", c, (.6, .6, .6), detail=6, bump=.6) for i, c in enumerate((
        [(64, 68, 54), (126, 132, 110), (186, 190, 162)], [(82, 86, 72), (154, 158, 136), (212, 212, 190)], [(56, 66, 48), (108, 122, 92), (158, 168, 132)]))]
    blue = tiles("tile", [(6, 14, 12), (18, 54, 44), (36, 92, 76), (80, 136, 108), (168, 210, 178)])
    shiny = shine("shiny", [(170, 96, 0), (250, 184, 30), (255, 240, 150)], .36, .35)
    lantern = material("lantern", [(170, 10, 4), (236, 40, 16), (255, 130, 60)], (.4, .4, .4), emit=.35)
    W, D, B, F = 40, 42, 13, 43
    door = (12, 28)
    for n, w in enumerate(shaft(-2, -2, W + 2, D + 2, 0, B, 1)):
        back(w)
        blocks(w, ashlar, 6, 10, 1.8, even=.4, gap=.1, skip=(lambda s, z: door[0] + 2 < s < door[1] + 2) if n == 1 else None)
    for x, y in ((-2, -2), (W + 2, -2), (-2, D + 2)):
        quoins(x, y, B, chalk, 0, 6.4, 4.6)
    for n, w in enumerate(shaft(0, 0, W, D, B, F)):
        panels(w, 5, white, maroon, lattice, (2,) if n == 1 else (), (1, 3) if n == 0 else (), .32, 2.8)
    corners(((-.8, -.8), (W + .8, -.8), (-.8, D + .8), (W + .8, D + .8)), B, F, 4, maroon)
    skeleton(1, 1, W - 1, D - 1, (B, F - 2), 3, maroon)
    for p, q in (((-1.4, -4), (-1.4, D + 4)), ((-4, -1.4), (W + 4, -1.4))):
        beam((*p, B), (*q, B), 3.2, gold)
    planks((14, -26, 0), M["plank"], 4)
    c = (W / 2, D / 2)
    hipped(c, (W / 2 + 6.4, D / 2 + 6.4), (9, 11), F + 1, F + 12, 4, blue, maroon, gold, gold, gold, None, horn=8, spread=.2)
    crest(c, (9, 11), F + 11, F + 23, 3, blue, maroon, white, gold, gold, rise=5)
    # steps to the door
    m = sum(door) / 2
    if not framed():
        for i in range(3):
            box((m, -8 - i * 4.2, 0), (18, 12 - i * 2.4, B - 3 - i * 3.6), chalk if i % 2 else ashlar[1], wear=.6)
        for x in (door[0] - 3, door[1] + 3):
            stick((x, -5.4, F - 1), (x, -5.4, F - 5), .5, M["rope"], n=5)
            lathe((x, -5.4, F - 15), fine([(1.8, 0), (3.8, 1.8), (4.2, 4.6), (3.8, 7.6), (1.8, 9.4)]), lantern, 16)
    # the gong
    g = Vector((-19, 13, 15))
    for y in (-10, 10):
        beam(g + Vector((0, y, -15)), g + Vector((0, y, 14)), 3, maroon)
        beam(g + Vector((-6, y, -14)), g + Vector((6, y, -14)), 3, maroon)
    beam(g + Vector((0, -15, 13)), g + Vector((0, 15, 13)), 3, maroon)
    curve([g + Vector((0, -18, 19)), g + Vector((0, -10, 16.4)), g + Vector((0, 10, 16.4)), g + Vector((0, 18, 19))], 1.7, gold, 8, 0)
    if not framed():
        disc(g + Vector((-1, 0, 0)), (-1, -.2, .1), 8.4, shiny, gold, True, 1.4)
        for y in (-5, 5):
            stick(g + Vector((0, y, 6)), g + Vector((0, y, 12)), .5, M["rope"], n=5)
    rack((-14, 32), (-14, 50), 3, maroon, gold, 33, lantern)


def guard_amazon():
    """A small round hut of tan stones under a green pointed roof with ribs of bent wood, half as high as a tower; round shields with
    feathers, a curved fence of boards, spears."""
    tan = [material(f"tan{i}", c, (.6, .6, .6), detail=6, bump=.6) for i, c in enumerate((
        [(100, 74, 44), (172, 138, 92), (232, 204, 152)], [(84, 60, 34), (144, 112, 72), (204, 172, 124)]))]
    maroon = material("maroon", [(46, 14, 18), (104, 40, 40), (166, 78, 62)], (.6, .6, .06), detail=5, bump=.5)
    red = material("redrib", [(110, 6, 6), (190, 24, 18), (246, 92, 66)], (.6, .6, .1), detail=4, bump=.3)
    gold = shine("gold", [(196, 120, 0), (255, 200, 24), (255, 246, 150)], .34, .35)
    wood = material("bentwood", [(82, 34, 4), (170, 84, 18), (240, 150, 52)], (.6, .6, .1), detail=5, bump=.4)
    green_ = straw_colors("shingle", [(4, 26, 14), (14, 70, 36), (36, 122, 58), (150, 210, 130)], (.5, .5, .5), .85, 3)
    chalk = material("chalk", [(120, 120, 124), (194, 196, 200), (250, 250, 250)], (.5, .5, .5), detail=5, bump=.4)
    leafy = material("leafgreen", [(20, 60, 4), (60, 124, 20), (130, 190, 60)], (.5, .5, .5), bump=.2)
    c, r, H = (24, 24), 22, 34
    front = math.radians(270)
    hole = lambda a, z: near(a, front, .38) and z < 22 or near(a, math.radians(200), .2) and 14 < z < 25
    bricks(c, [(r, 0), (r - 1.4, H)], tan, 4.4, 7, 2.6, skip=hole)
    bricks(c, [(r + 2.4, 0), (r + 1.6, 9)], [chalk], 5, 8, 3.4, skip=lambda a, z: near(a, front, .42))
    planks((12, -22, 0), M["plank"], 4)
    n = 9
    for i in range(n):
        a = 2 * math.pi * (i + .5) / n + .16
        if not near(a, front, .45):
            stick((c[0] + (r + .8) * math.cos(a), c[1] + (r + .8) * math.sin(a), 0), (c[0] + r * math.cos(a), c[1] + r * math.sin(a), H + 2), 2, maroon, n=8)
    hoop(c, r + 1.4, H + 1, 2.4, wood, 34)
    scales(c, H, r + 6.6, 27, 8, 48, green_, (wood, maroon), 8, 4, .2, 2.4, wood, 1.3)
    if not framed():
        lathe((*c, H + 25), fine([(3, 0), (4, 2.6), (1.8, 5), (3, 8), (.3, 14)]), gold, 16)
        # the way in between two horns, a rib over it
        y1 = c[1] - r
        mesh("inside", [(c[0] - 9, y1 + 2, 0), (c[0] + 9, y1 + 2, 0), (c[0] + 9, y1 + 2, 23), (c[0] - 9, y1 + 2, 23)], [(0, 1, 2, 3)], M["dark"])
        P = lambda a, y, k=0: Vector((c[0] - (10 + k) * math.cos(a), y, (23 + k) * math.sin(a) ** .6))
        for y, w, q in ((y1 - .6, 1.8, maroon), (y1 - 5, 1.6, wood), (y1 - 9.4, 2.4, red), (y1 - 11.6, 1.2, gold)):
            curve([P(math.pi * i / 12, y) for i in range(13)], w, q, 9)
        for i in range(10):
            a0, a1 = math.pi * (.05 + .9 * i / 10), math.pi * (.05 + .9 * (i + 1) / 10)
            mesh("board", [P(a0, y1 + 1, -.5), P(a0, y1 - 9, -.5), P(a1, y1 - 9, -.5), P(a1, y1 + 1, -.5)], [(0, 1, 2, 3)], [maroon, wood][i % 2])
        # shields on the wall, feathers below them
        for v, m_ in ((172, red), (228, leafy)):
            a = math.radians(v)
            d, e = Vector((math.cos(a), math.sin(a), .1)), Vector((-math.sin(a), math.cos(a), 0))
            o = Vector((*c, 15)) + d * (r + 2.6)
            for k in range(-2, 3):
                g = o + e * k * 2.2 - UP * 5
                mesh("feather", [g - e, g + e, g + e * (.6 + k * .3) - UP * 6.4 + d, g - e * (.6 - k * .3) - UP * 6.4 + d], [(0, 1, 2, 3)], [chalk, m_, chalk][k % 3])
            disc(o, d, 6.4, m_, gold, True, 1.4)
        pave(c[0] - 11, y1 - 24, c[0] + 11, y1 - 11, [chalk, tan[0]])
    # a fence that bends away from the door
    pts = [(-3 - 20 * math.sin(t), 0 - 15 * (1 - math.cos(t)) + 4 - t * 2) for t in (0, .4, .8, 1.2)]
    palisade(pts, 13, wood, 2.2, red)
    rack((-12, 34), (-9, 50), 3, maroon, M["plank"], 27)


UNIT = dict(guard_roman=1.0, guard_egypt=1.0, guard_asian=1.0, guard_amazon=1.0)

if __name__ == "__main__":
    main(globals(), UNIT)
