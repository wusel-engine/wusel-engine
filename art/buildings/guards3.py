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


def arched(side, wall, s, z, w, high, fill, stones, ring=3.4, thick=2.0):
    """An opening with a round top in a wall (side 0: x = wall, side 1: y = wall), stones round it; `fill`: its material or a function
    that gets the way to put points on the wall: along, up, out."""
    P = (lambda a, h, out=0.0: Vector((wall - out, a, h))) if side == 0 else (lambda a, h, out=0.0: Vector((a, wall - out, h)))
    r, n = w / 2, 8
    top = z + high - r
    rim = lambda q: [(s - q, z)] + [(s - q * math.cos(math.pi * i / n), top + q * math.sin(math.pi * i / n)) for i in range(n + 1)] + [(s + q, z)]
    v = [P(a, h, .3) for a, h in rim(r + .4)]
    f = mesh("hole", v, [tuple(range(len(v)))[::1 if side == 0 else -1]], fill if not callable(fill) else M["dark"])
    if callable(fill):
        fill(P)
    if framed():
        return
    inner, outer = rim(r), rim(r + ring)
    inner[0:1], outer[0:1] = [(s - r, z), (s - r, (z + top) / 2)], [(s - r - ring, z), (s - r - ring, (z + top) / 2)]
    inner[-1:], outer[-1:] = [(s + r, (z + top) / 2), (s + r, z)], [(s + r + ring, (z + top) / 2), (s + r + ring, z)]
    for i in range(len(inner) - 1):
        c = Vector((sum(q[0] for q in (inner[i], outer[i], inner[i + 1], outer[i + 1])) / 4, sum(q[1] for q in (inner[i], outer[i], inner[i + 1], outer[i + 1])) / 4))
        k = [c + (Vector(q) - c) * .9 for q in (inner[i], outer[i], outer[i + 1], inner[i + 1])]
        e = thick * (.8 + .4 * rnd.random())
        v = [P(q.x, q.y, -.4) for q in k] + [P(q.x, q.y, e) for q in k]
        mesh("ring", v, [(4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)], stones[i % len(stones)])


def guard_roman():
    """A square house of large pale stones on a broad foot, an arched door of golden boards and an arched black window with rings of
    bricks; on it, a little wider, a low storey between golden beams from which the two soldiers look out, under one broad red roof
    with pale ridges."""
    _, clay, ridge, brick, slate, red = rome()
    white, wood = lime(), works3.trim()
    stones = [material(f"pale{i}", c, (.35, .35, .35), detail=4, bump=.5) for i, c in enumerate((
        [(130, 112, 84), (190, 172, 138), (244, 230, 200)], [(108, 92, 70), (162, 144, 114), (222, 206, 174)], [(134, 128, 112), (192, 186, 168), (244, 240, 226)]))]
    gold = material("oak", [(116, 58, 2), (216, 132, 14), (255, 204, 74)], (.6, .6, .08), detail=5, bump=.4)
    shiny = shine("shiny", [(170, 96, 0), (250, 184, 30), (255, 240, 150)], .36, .35)
    crimson_ = material("crimson", [(130, 6, 6), (206, 22, 16), (244, 74, 48)], (.6, .6, .6), bump=.2)
    Q, H, T, m = 42, 43, 57, 21
    hole = lambda s, z: 22 < s < 36 and 11 < z < 32
    way = lambda s, z: m - 11 < s < m + 11 and z < 31
    for n, s in enumerate(shaft(0, 0, Q, Q, 0, H, .6)):
        back(s)
        blocks(s, stones, 8.4, 16, 2.4, even=.5, gap=.13, skip=(hole, way, None, None)[n])
    for n, s in enumerate(shaft(-2, -2, Q + 2, Q + 2, 0, 9)[:2]):
        blocks(s, stones, 9, 20, 3.4, even=.6, gap=.11, skip=way if n == 1 else None)
    arched(0, -.2, 13, 11, 10, 19, M["dark"], brick, 3.6)

    def boards_(P):
        for i in range(6):
            u = m - 7.5 + i * 3
            h = 19 + 8 * math.sqrt(max(0, 1 - ((u - m) / 8.4) ** 2))
            box(P(u, 0, .8), (2.7, 1.4, h), gold, wear=.2)
        if not framed():
            for h in (5, 16):
                box(P(m, h, 1.8), (16, .8, 2.2), M["iron"], wear=.1)
    arched(1, -.2, m, 0, 17, 28, boards_, brick, 4.4, 3)
    # the storey the soldiers look out of
    k = 3.4
    c = ((-k, -k), (Q + k, -k), (Q + k, Q + k), (-k, Q + k))
    for n, s in enumerate(shaft(-k + 1.6, -k + 1.6, Q + k - 1.6, Q + k - 1.6, H, T)):
        back(s)
        L = Q + 2 * k - 3.2
        blocks(s, stones, 7.4, 13, 1.4, even=.5, gap=.12, skip=lambda s_, z, n=n, L=L: n < 2 and 4 < z < 12 and any(abs(s_ - L * f) < 5 for f in (.3, .7)))
    for i in range(4):
        p, q = c[i], c[(i + 1) % 4]
        beam((*p, H), (*q, H), 4, gold)
        beam((*p, T), (*q, T), 3.6, gold)
        beam((*p, H - 5), (*p, T + 1), 4.4, gold)
    pyramid((m, m, 0), Q / 2 + 7, T, T + 25, 6, 5.4, clay, stones[0], stones[1], 4)
    if not framed():
        lathe((m, m, T + 24), fine([(3, 0), (4, 3), (1.6, 6), (.3, 12)]), shiny, 16)
        box((-3.4, 31, 11), (1.8, 11.4, 18), shiny, 0, 0, wear=.2)              # the shield of the legion
        box((-4.6, 31, 12.4), (1.8, 9, 15.2), crimson_, 0, 0, wear=.2)
        disc((-5.8, 31, 20), (-1, 0, 0), 3, shiny, None, True, .9)
        pave(m - 12, -20, m + 12, -5, [white, stones[0]])
    planks((Q + 6, -10, 0), M["plank"], 4)


def guard_egypt():
    """A block of golden stones with a painted crown and a dome in which somebody keeps watch; a painted gate, at the lit wall
    a striped cloth over spears, shields of hide and a jar."""
    mats, trim, teeth = egypt()
    teal, paint = teals(), reds()
    bands = [teal[0], trim, teal[2], trim]
    pale = [material(f"dome{i}", c, (.5, .5, .5), detail=6, bump=.6) for i, c in enumerate((
        [(120, 96, 72), (196, 172, 140), (240, 224, 196)], [(100, 78, 56), (172, 146, 114), (222, 200, 168)]))]
    shiny = shine("shiny", [(170, 96, 0), (250, 184, 30), (255, 240, 150)], .36, .35)
    W, D, H, I = 52, 52, 30, 5
    skeleton(3, 3, W - 3, D - 3, (H - 1,), 3.6, M["beam"], I)
    planks((10, -36, 0), M["plank"], 4)
    walls_(W, D, H, I, mats, trim, (1, 15, 37, 26), fans=1.5, big=(6.4, 11))
    crown(I, I, W - I, D - I, H, trim, bands, mats[2], 4, step=7.6)
    gate((W / 2, 1.6, 0), (0, -1), 20, 25, mats, trim, 15, paint=[trim, teal[2]])
    # the dome on its drum, with holes to look out
    c, z, r = (W / 2 + 3, D / 2 + 3), H + 8, 13
    if not framed():
        lathe((*c, z), [(r - 1.4, 0), (r - 1.4, 13)], M["dark"], 22, name="inside")
        bricks(c, [(r, z), (r - .4, z + 12)], mats[0], 4.2, 6, 2.2, skip=lambda a, h: any(near(a, math.radians(v), .2) for v in (180, 225, 270)) and z + 3 < h < z + 11)
        collar(c, r - 1.4, z + 11, paint, trim, 26, 5, 4.4)
        q = r - .6
        for k in range(6):
            t0, t1, n = k / 6 * 1.45, (k + 1) / 6 * 1.45, 18 - 2 * k
            for i in range(n):
                a, b = 2 * math.pi * (i + .5 * (k % 2) + .03) / n, 2 * math.pi * (i + .5 * (k % 2) + .97) / n
                g = lambda t, e: Vector((c[0] + q * math.cos(t) * math.cos(e), c[1] + q * math.cos(t) * math.sin(e), z + 15 + 13 * math.sin(t)))
                mesh("shell", [g(t0, a), g(t0, b), g(t1 - .02, b), g(t1 - .02, a)], [(0, 1, 2, 3)], pale[(i * 3 + k) % 2])
        lathe((*c, z + 14), [((q - .6) * math.cos(t * .15), 12.4 * math.sin(t * .15)) for t in range(11)], M["earth"], 22)
        lathe((*c, z + 27), fine([(2.6, 0), (3.2, 2), (1.2, 4), (2.2, 6), (.3, 12)]), shiny, 14)
    # the cloth at the lit wall
    ivory = material("ivory", [(196, 180, 140), (250, 242, 214)], (.6, .6, .6), bump=.1)
    X, y0, y1 = -23, 8, 46
    for y in (y0, y1):
        upright((X, y, 0), (X, y, 20), 2.8, M["red"])
    beam((X, y0 - 3, 20), (X, y1 + 3, 20), 2.6, M["red"])
    n = 8
    for i in range(n if not framed() else 0):
        a, b = y0 - 3 + (y1 - y0 + 6) * i / n, y0 - 3 + (y1 - y0 + 6) * (i + 1) / n
        g = lambda s, y: Vector((3 + (X - 6) * s, y, 28 - 8 * s - 9 * s * (1 - s)))
        m = [paint[0], ivory, teal[2], ivory][i % 4]
        mesh("cloth", [g(s, y) for s in [j / 6 for j in range(7)] for y in (a, b)], [(2 * j, 2 * j + 1, 2 * j + 3, 2 * j + 2) for j in range(6)], m)
        mesh("fringe", [g(1, a), g(1, b), (g(1, a) + g(1, b)) / 2 - UP * 4.6], [(0, 1, 2)], m)
    rack((-9, 14), (-9, 42), 5, M["red"], M["plank"], 22)
    if not framed():
        for x, m_ in ((7, paint[0]), (45, teal[2])):   # shields of hide at both sides of the gate
            o = Vector((x, -5.6, 11))
            v = [o + Vector((5.4 * math.cos(t) * (1 if math.sin(t) < .4 else .82), 1.5 * math.sin(t), 9.4 * math.sin(t))) for t in [2 * math.pi * j / 18 for j in range(18)]]
            mesh("shield", v[::-1], [tuple(range(18))], m_)
            curve(v + v[:1], 1.1, trim, 7, 0)
            curve([o + Vector((0, -1.6, -7)), o + Vector((0, 1.4, 7.4))], .9, shiny, 7, 0)
    jar((-15, -3, 0), .95, material("jar", [(96, 40, 8), (178, 92, 34), (236, 156, 90)], (.4, .4, .4), detail=5, bump=.4), teal[2])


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
    """A small round hut of tan stones on a white foot, under a green pointed roof with ribs of bent wood and gold; beside it a lookout
    with a basket of boards, lower than a tower; round shields with feathers, spears."""
    tan = [material(f"tan{i}", c, (.6, .6, .6), detail=6, bump=.6) for i, c in enumerate((
        [(100, 74, 44), (172, 138, 92), (232, 204, 152)], [(84, 60, 34), (144, 112, 72), (204, 172, 124)]))]
    maroon = material("maroon", [(46, 14, 18), (104, 40, 40), (166, 78, 62)], (.6, .6, .06), detail=5, bump=.5)
    red = material("redrib", [(110, 6, 6), (190, 24, 18), (246, 92, 66)], (.6, .6, .1), detail=4, bump=.3)
    gold = shine("gold", [(196, 120, 0), (255, 200, 24), (255, 246, 150)], .34, .35)
    wood = material("bentwood", [(82, 34, 4), (170, 84, 18), (240, 150, 52)], (.6, .6, .1), detail=5, bump=.4)
    green_ = straw_colors("shingle", [(4, 26, 14), (14, 70, 36), (36, 122, 58), (150, 210, 130)], (.5, .5, .5), .85, 3)
    chalk = material("chalk", [(120, 120, 124), (194, 196, 200), (250, 250, 250)], (.5, .5, .5), detail=5, bump=.4)
    leafy = material("leafgreen", [(20, 60, 4), (60, 124, 20), (130, 190, 60)], (.5, .5, .5), bump=.2)
    c, r, H = (24, 24), 21, 33
    front = math.radians(270)
    hole = lambda a, z: near(a, front, .38) and z < 22 or near(a, math.radians(200), .2) and 14 < z < 25
    bricks(c, [(r, 0), (r - 1.4, H)], tan, 4.4, 7, 2.6, skip=hole)
    bricks(c, [(r + 2.4, 0), (r + 1.4, 10)], [chalk], 5, 8, 3.4, skip=lambda a, z: near(a, front, .42))
    planks((12, -22, 0), M["plank"], 4)
    n = 9
    for i in range(n):
        a = 2 * math.pi * (i + .5) / n + .16
        if not near(a, front, .45):
            stick((c[0] + (r + .8) * math.cos(a), c[1] + (r + .8) * math.sin(a), 0), (c[0] + r * math.cos(a), c[1] + r * math.sin(a), H + 2), 2, maroon, n=8)
    hoop(c, r + 1.4, H + 1, 2.4, wood, 34)
    scales(c, H, r + 6, 29, 9, 52, green_, (wood, gold), 10, 4.4, .2, 2.1, wood, 1.2)
    lookout((-3, 56), 10.4, 43, 205, tan, chalk, wood, maroon, leafy, red)
    if not framed():
        lathe((*c, H + 27), fine([(3, 0), (4, 2.6), (1.8, 5), (3, 8), (.3, 14)]), gold, 16)
        # the way in between two horns, a rib over it
        y1 = c[1] - r
        mesh("inside", [(c[0] - 9, y1 + 2, 0), (c[0] + 9, y1 + 2, 0), (c[0] + 9, y1 + 2, 23), (c[0] - 9, y1 + 2, 23)], [(0, 1, 2, 3)], M["dark"])
        P = lambda a, y, k=0: Vector((c[0] - (11 + k) * math.cos(a), y, (26 + k) * math.sin(a) ** .6))
        for y, w, q in ((y1 - .6, 1.8, maroon), (y1 - 5, 1.6, wood), (y1 - 9.6, 1.6, maroon), (y1 - 14, 2.6, red), (y1 - 16.4, 1.4, gold)):
            curve([P(math.pi * i / 12, y) for i in range(13)], w, q, 9)
        for i in range(10):
            a0, a1 = math.pi * (.05 + .9 * i / 10), math.pi * (.05 + .9 * (i + 1) / 10)
            mesh("board", [P(a0, y1 + 1, -.5), P(a0, y1 - 14, -.5), P(a1, y1 - 14, -.5), P(a1, y1 + 1, -.5)], [(0, 1, 2, 3)], [maroon, wood][i % 2])
        # shields on the wall, feathers below them
        for v, m_ in ((168, red), (212, leafy)):
            a = math.radians(v)
            d, e = Vector((math.cos(a), math.sin(a), .1)), Vector((-math.sin(a), math.cos(a), 0))
            o = Vector((*c, 18)) + d * (r + 2.6)
            for k in range(-2, 3):
                g = o + e * k * 2.2 - UP * 5
                mesh("feather", [g - e, g + e, g + e * (.6 + k * .3) - UP * 6.4 + d, g - e * (.6 - k * .3) - UP * 6.4 + d], [(0, 1, 2, 3)], [chalk, m_, chalk][k % 3])
            disc(o, d, 6.8, m_, gold, True, 1.5)
        pave(c[0] - 11, y1 - 27, c[0] + 11, y1 - 15, [chalk, tan[0]])
    rack((-14, 14), (-12, 32), 3, maroon, M["plank"], 25)
    fires((50, -4, 0), 5.4, gold, 9)


UNIT = dict(guard_roman=1.0, guard_egypt=1.0, guard_asian=1.0, guard_amazon=1.0)

if __name__ == "__main__":
    main(globals(), UNIT)
