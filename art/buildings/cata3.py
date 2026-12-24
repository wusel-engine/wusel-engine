# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Emplacements of the catapults of The Settlers II for the four peoples of The Settlers III: a firm deck with room for the machine to
turn, behind it a room for the crew, stones to throw. The machine is no part of the picture: it turns and throws
(`../people/engines3.py`); `STAND` in places3.py says where it stands.
blender -b --python cata3.py -- OUT NAME[,NAME] house|frame [times] [samples]"""
import os
import sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from guards3 import *
from places3 import STAND


def floor(x0, y0, x1, y1, z, count, mats, over=0.0):
    """Boards of a deck, along y."""
    if framed():
        for i in range(5):
            y = y0 + (y1 - y0) * (i + .5) / 5
            beam((x0, y, z - 2), (x1, y, z - 2), 3, mats[-1])
        return
    mesh("under", [(x0, y0, z - 1), (x1, y0, z - 1), (x1, y1, z - 1), (x0, y1, z - 1)], [(0, 1, 2, 3)], M["dark"])
    for i in range(count):
        a, b = x0 + (x1 - x0) * i / count, x0 + (x1 - x0) * (i + 1) / count - .5
        box(((a + b) / 2, (y0 + y1) / 2 + rnd.random() * 1.6 - .8, z - 1), (b - a, y1 - y0 + over, 2), mats[rnd.randrange(len(mats) - 1)], wear=.2)


def ring(at, r, z, mat, w=.9):
    """The rail on which the machine turns."""
    if not framed():
        hoop(at, r, z + .5, w, mat, 30)


def shots(at, r, side, mat, turn=0.0):
    if not framed():
        ball_pile(at, r, side, mat, turn)


def ballstone(name="ballstone", warm=False):
    return material(name, [(96, 74, 50), (172, 144, 106), (240, 220, 180)] if warm else [(84, 84, 76), (156, 156, 142), (236, 234, 216)], (.16, .16, .16), detail=5, bump=.6, contrast=(.2, .8))


def cata_roman():
    """A bastion of grey blocks, its deck behind a rail of crossed timbers; the crew has a small tiled house in the corner behind, the
    stones lie under a lean-to and beside the steps."""
    _, clay, ridge, brick, slate, red = rome()
    stones, white, wood, gold = dark_blocks(), lime(), works3.trim(), works3.goldwood()
    x0, y0, x1, y1, Z = -6, -6, 66, 66, 22
    door = (16, 34)
    for n, s in enumerate(shaft(x0, y0, x1, y1, 0, Z)):
        back(s)
        blocks(s, stones, 5.6, 9.4, 2, even=.4, gap=.09, skip=(lambda s_, z: door[0] - x0 < s_ < door[1] - x0 and z < 19) if n == 1 else None)
        beam(Vector((*s[0][:2], Z)), Vector((*s[1][:2], Z)), 3.4, white)
    for x, y in ((x0 - .6, y0 - .6), (x1 + .6, y0 - .6), (x0 - .6, y1 + .6)):
        quoins(x, y, Z + 1, white, 0, 7.6, 5)
    floor(x0 + 2, y0 + 2, x1 - 2, y1 - 2, Z + 1, 12, (M["plank"], M["brown"], gold, M["beam"]))
    boards(((door[0] + 1, y0 - 1, 0), (door[1] - 1, y0 - 1, 0), (door[1] - 1, y0 - 1, 18), (door[0] + 1, y0 - 1, 18)), 4, red, 1.2)
    for x in door:
        upright((x, y0 - 1.6, 0), (x, y0 - 1.6, 20), 3.2, wood)
    beam((door[0] - 3, y0 - 1.8, 19.4), (door[1] + 3, y0 - 1.8, 19.4), 3.4, wood)
    planks((14, -34, 0), M["plank"], 4)
    # the rail on the two sides that we see is low, behind it is higher
    for (p, q), h in ((((x0, y0), (x1, y0)), 9), (((x0, y0), (x0, y1)), 9), (((x1, y0), (x1, y1)), 12), (((x0, y1), (x1, y1)), 12)):
        a, b = Vector((*p, Z + 2)), Vector((*q, Z + 2))
        for i in range(5):
            f = a.lerp(b, i / 4)
            beam(f, f + UP * (h + 1.6), 2.8, gold)
            if i < 4 and few(.4):
                t = a.lerp(b, (i + 1) / 4)
                beam(f, t + UP * h, 1.6, gold)
                beam(t, f + UP * h, 1.6, gold)
        if few(.7):
            beam(a + UP * h, b + UP * h, 2.8, gold)
    ring(STAND["cata_roman"][:2], 19, Z + 2, M["iron"])
    # the house of the crew
    u, v, w = 44, 44, 22
    H = Z + 17
    for n, s in enumerate(shaft(u, v, u + w, v + w, Z, H)):
        back(s)
        blocks(s, stones, 5, 8.4, 2, even=.4, gap=.09, skip=(lambda s_, z: 7 < s_ < 16 and z < 14) if n == 0 else (lambda s_, z: 7 < s_ < 15 and 5 < z < 13) if n == 1 else None)
    skeleton(u + 1, v + 1, u + w - 1, v + w - 1, (Z + 1, H - 1), 2.8, wood)
    quoins(u - .4, v - .4, H, white, Z, 6, 4.6)
    pyramid((u + w / 2, v + w / 2, 0), w / 2 + 6, H, H + 17, 5, 4.4, clay, wood, gold, 4)
    # stones under a lean-to of tiles
    X = x0 - 23
    for y in (24, 60):
        beam((X, y, 0), (X, y, 15), 2.8, wood)
        beam((X, y, 15), (x0, y, 21), 2.2, wood)
    beam((X, 20, 15), (X, 64, 15), 2.6, wood)
    slope(lambda a, t: Vector((x0 - 1 - 26 * t, 42 - a, 22 - 9 * t)), lambda t: 23, 4, 4.4, clay, 12, .42, .32, 1.5, 1.3)
    balls = ballstone()
    shots((-18, 38, 0), 5, 2, balls)
    shots((-18, 54, 0), 5, 2, balls, .2)
    shots((-14, 4, 0), 4.6, 3, balls, .1)
    shots((54, 8, Z + 2), 3.8, 2, balls, .2)
    if not framed():
        pave(10, -32, 38, -9, [white, stones[0]])
        shiny = shine("shiny", [(170, 96, 0), (250, 184, 30), (255, 240, 150)], .36, .35)
        cloth = material("cloth", [(120, 0, 4), (196, 12, 12), (240, 60, 40)], (.6, .6, .1), bump=.2)
        banner((x0 - 2, y0 - 2, 0), 54, (1, -.4), 12, cloth, gold, shiny, 18, shiny)


def cata_egypt():
    """A low broad house of golden blocks that is all deck: its painted rim with knobs runs round the machine. A second storey for the crew,
    the stones in a walled bin, two of them on a sledge."""
    mats, trim, teeth = egypt()
    teal, paint = teals(), reds()
    bands = [teal[0], trim, teal[2], trim]
    shiny = shine("shiny", [(170, 96, 0), (250, 184, 30), (255, 240, 150)], .36, .35)
    W, D, H, I = 74, 74, 18, 4
    skeleton(4, 4, W - 4, D - 4, (H - 1,), 3.6, M["beam"], I)
    planks((8, -36, 0), M["plank"], 4)
    walls_(W, D, H, I, mats, trim, (1, 16, 36, 16), fans=0, big=(6, 11))
    crown(I, I, W - I, D - I, H, trim, bands, mats[2], 0, step=8.2)
    floor(I + 3, I + 3, W - I - 3, D - I - 3, H + 9, 12, (M["brown"], M["plank"], M["brown"], M["beam"]))
    gate((26, 1.4, 0), (0, -1), 18, 17, mats, trim, 13, paint=[trim, teal[2]])
    ring(STAND["cata_egypt"][:2], 20, H + 10, M["red"])
    turret((W - I - 13, D - I - 13, H + 8), 24, 15, mats, trim, bands)
    # needles with golden tips at the front corners
    for x, y in ((-9, -9), (W + 9, -7)):
        box((x, y, 0), (9, 9, 4), footing(), wear=.6)
        s, e = 3.2, 2.0
        lo, hi = [(x + a * s, y + b * s, 4) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))], [(x + a * e, y + b * e, 33) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        if few(.5):
            mesh("needle", lo + hi, [(0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)], trim)
            mesh("tip", hi + [(x, y, 39)], [(0, 1, 4), (1, 2, 4), (2, 3, 4), (3, 0, 4)], shiny)
    balls = ballstone(warm=True)
    for s in shaft(-27, 24, -6, 62, 0, 7):
        blocks(s, mats[0], 3.6, 8, 2.4, even=.5, gap=.06)
    shots((-16.5, 34, 1), 4.8, 2, balls)
    shots((-16.5, 52, 1), 4.8, 2, balls, .15)
    if not framed():
        # a sledge with two stones
        for y in (4, 15):
            curve([(-12, y, 1.6), (-28, y, 1.6), (-33, y, 3), (-36, y, 6)], 1.5, M["red"], 8, .03)
        for x in (-14, -22, -29):
            beam((x, 2, 3.2), (x, 17, 3.2), 2.4, M["plank"])
        for x in (-17, -26):
            ball((x, 9.5, 8.8), 5, balls, int(-x))
        stick((-35, 10, 5), (-46, 6, .8), .7, M["rope"], n=5)
    shots((58, 14, H + 10), 3.6, 2, balls, .1)


def cata_asian():
    """A terrace of green stones with a parapet of plaster and dark red timber; behind it stands the hut of the crew under a roof of blue
    tiles. Steps lead up, a banner shows the wind, stones lie in frames of beams."""
    _, gold, lattice, _, white, chalk = cathay()
    maroon = crimson()
    ashlar = [material(f"block{i}", c, (.6, .6, .6), detail=6, bump=.6) for i, c in enumerate((
        [(64, 68, 54), (126, 132, 110), (186, 190, 162)], [(82, 86, 72), (154, 158, 136), (212, 212, 190)], [(56, 66, 48), (108, 122, 92), (158, 168, 132)]))]
    blue = tiles("tile", [(6, 14, 12), (18, 54, 44), (36, 92, 76), (80, 136, 108), (168, 210, 178)])
    shiny = shine("shiny", [(170, 96, 0), (250, 184, 30), (255, 240, 150)], .36, .35)
    x0, y0, x1, y1, Z = -6, -6, 66, 66, 24
    door = (18, 36)
    for n, w in enumerate(shaft(x0, y0, x1, y1, 0, Z, 2)):
        back(w)
        blocks(w, ashlar, 6.6, 11, 1.8, even=.4, gap=.1, skip=(lambda s, z: door[0] - x0 < s < door[1] - x0) if n == 1 else None)
    for x, y in ((x0 + .2, y0 + .2), (x1 - .2, y0 + .2), (x0 + .2, y1 - .2)):
        quoins(x, y, Z, chalk, 0, 7, 5)
    floor(x0 + 3, y0 + 3, x1 - 3, y1 - 3, Z + 1, 12, (M["brown"], maroon, M["brown"], maroon))
    planks((14, -36, 0), M["plank"], 4)
    ring(STAND["cata_asian"][:2], 19, Z + 2, M["iron"])
    # the parapet: white panels between posts; a gap over the steps
    q = 1.4
    for (a, b), h in ((((x0 + q, y0 + q), (door[0], y0 + q)), 9), (((door[1], y0 + q), (x1 - q, y0 + q)), 9), (((x0 + q, y1 - q), (x0 + q, y0 + q)), 9), (((x1 - q, y0 + q), (x1 - q, y1 - q)), 11), (((x1 - q, y1 - q), (x0 + q, y1 - q)), 11)):
        a, b = Vector((*a, Z)), Vector((*b, Z))
        L = (b - a).length
        n = max(1, round(L / 11))
        if not framed():
            for k in (0, .8):
                o = UP * 2 + (b - a).normalized().cross(UP) * k
                mesh("panel", [a + o, b + o, b + o + UP * (h - 3), a + o + UP * (h - 3)], [(0, 1, 2, 3)], white)
        for i in range(n + 1):
            f = a.lerp(b, i / n)
            upright(f, f + UP * (h + 1.4), 2.6, maroon)
            if few(.4):
                upright(f + UP * (h + 1.2), f + UP * (h + 2.8), 3.0, gold)
        for z in (1, h):
            beam(a + UP * z, b + UP * z, 2.6, maroon)
    # steps
    m = sum(door) / 2
    for i in range(6 if not framed() else 0):
        box((m, y0 + 10 - i * 4.4 - 6, 0), (door[1] - door[0], 13, Z - 1 - i * 4), chalk if i % 2 else ashlar[1], wear=.6)
    for x in (door[0] - 1, door[1] + 1):
        for k, (y, h) in enumerate(((y0 - 1, Z - 2), (y0 - 12, Z - 12))):
            box((x, y, 0), (4.4, 11, h), ashlar[k], wear=.6)
    # the hut
    u, v, w = 40, 40, 24
    F = Z + 19
    for n, s in enumerate(shaft(u, v, u + w, v + w, Z, F)):
        panels(s, 3, white, maroon, lattice, (1,) if n == 0 else (), (1,) if n == 1 else (), .32, 2.6)
    corners(((u, v), (u + w, v), (u, v + w)), Z, F, 3.6, maroon)
    skeleton(u + 1, v + 1, u + w - 1, v + w - 1, (Z + 1, F - 1), 2.6, maroon)
    c = (u + w / 2, v + w / 2)
    hipped(c, (w / 2 + 8, w / 2 + 8), (6, 6), F + 1, F + 10, 4, blue, maroon, gold, gold, gold, None, horn=8, spread=.2)
    crest(c, (6, 6), F + 9, F + 18, 2, blue, maroon, white, gold, gold, rise=4)
    # stones in frames
    balls = ballstone()
    for y in (22, 46):
        for a, b in (((-28, y - 9), (-28, y + 9)), ((-10, y - 9), (-10, y + 9)), ((-28, y - 9), (-10, y - 9)), ((-28, y + 9), (-10, y + 9))):
            beam((*a, 2), (*b, 2), 3.2, maroon)
    shots((-19, 22, 0), 4.4, 2, balls)
    shots((-19, 46, 0), 4.4, 3, balls)
    shots((52, 10, Z + 2), 3.6, 2, balls, .1)
    cloth = material("cloth", [(150, 80, 0), (232, 168, 16), (255, 226, 90)], (.6, .6, .1), bump=.2)
    if not framed():
        stick((x0 - 4, y0 - 4, 0), (x0 - 4, y0 - 4, 62), 1.5, maroon, 1.1, .03, 9)
        lathe((x0 - 4, y0 - 4, 61), fine([(1.6, 0), (3, 2), (.3, 7)]), shiny, 14)
        k = 7                                    # a tall narrow banner at the side of its pole
        v = [Vector((x0 - 3 + 9.6 * i / 3 * .8, y0 - 5.4 - 9.6 * i / 3 * .5 + math.sin(j * 1.4 + i) * .7, 59 - j * 4.6)) for j in range(k + 1) for i in range(4)]
        mesh("cloth", v, [(j * 4 + i, j * 4 + i + 1, j * 4 + i + 5, j * 4 + i + 4) for j in range(k) for i in range(3)], cloth, True)
        stick(v[0] + UP * .8, v[3] + UP * .8, 1.0, maroon, n=7)


def cata_amazon():
    """A round platform of tan stones with a wreath of bent boards, like a wide low tower; the hut of the crew under green shingles stands at its
    back, the way up lies between two horns."""
    tan = [material(f"tan{i}", c, (.6, .6, .6), detail=6, bump=.6) for i, c in enumerate((
        [(100, 74, 44), (172, 138, 92), (232, 204, 152)], [(84, 60, 34), (144, 112, 72), (204, 172, 124)]))]
    maroon = material("maroon", [(46, 14, 18), (104, 40, 40), (166, 78, 62)], (.6, .6, .06), detail=5, bump=.5)
    red = material("redrib", [(110, 6, 6), (190, 24, 18), (246, 92, 66)], (.6, .6, .1), detail=4, bump=.3)
    gold = shine("gold", [(196, 120, 0), (255, 200, 24), (255, 246, 150)], .34, .35)
    wood = material("bentwood", [(82, 34, 4), (170, 84, 18), (240, 150, 52)], (.6, .6, .1), detail=5, bump=.4)
    green_ = straw_colors("shingle", [(4, 26, 14), (14, 70, 36), (36, 122, 58), (150, 210, 130)], (.5, .5, .5), .85, 3)
    chalk = material("chalk", [(120, 120, 124), (194, 196, 200), (250, 250, 250)], (.5, .5, .5), detail=5, bump=.4)
    leafy = material("leafgreen", [(20, 60, 4), (60, 124, 20), (130, 190, 60)], (.5, .5, .5), bump=.2)
    c, r, Z = (33, 33), 40, 23
    front = math.radians(262)
    hole = lambda a, z: near(a, front, .24) and z < 20
    bricks(c, [(r, 0), (r - 1.6, Z)], tan, 4.6, 7.6, 2.6, skip=hole)
    bricks(c, [(r + 2.4, 0), (r + 1.6, 9)], [chalk], 5, 8.4, 3.4, skip=lambda a, z: near(a, front, .27))
    planks((14, -34, 0), M["plank"], 4)
    if not framed():
        lathe((*c, 0), [(r - 2, Z - 1), (.1, Z - 1)], M["dark"], 40, name="under")
        n = 13
        for i in range(n):                    # boards of the deck, as long as the round allows
            x = -r + 3 + (2 * r - 6) * (i + .5) / n
            h = math.sqrt(max(0, (r - 1.4) ** 2 - x * x))
            box((c[0] + x, c[1], Z - .6), ((2 * r - 6) / n - .5, 2 * h, 2), [M["plank"], M["brown"], wood][rnd.randrange(3)], wear=.2)
    else:
        for i in range(5):
            x = -r + 2 * r * (i + .5) / 5
            h = math.sqrt(r * r - x * x) - 2
            beam((c[0] + x, c[1] - h, Z), (c[0] + x, c[1] + h, Z), 3, maroon)
        for i in range(8):
            a = 2 * math.pi * (i + .5) / 8
            stick((c[0] + (r - 2) * math.cos(a), c[1] + (r - 2) * math.sin(a), 0), (c[0] + (r - 2) * math.cos(a), c[1] + (r - 2) * math.sin(a), Z), 2, maroon, n=8)
    ring(STAND["cata_amazon"][:2], 20, Z + 1, M["iron"])
    # the wreath of boards; behind it is higher
    m = 46
    P = lambda e, w, h: Vector((c[0] + w * math.cos(e), c[1] + w * math.sin(e), h))
    for i in range(m if few(.4) else 0):
        a, b = 2 * math.pi * (i + .06) / m, 2 * math.pi * (i + .94) / m
        e = (a + b) / 2
        h = Z + 9 + (2.4 if i % 2 else 0) + 5 * max(0, math.cos(e - math.radians(45)))
        col = (wood, maroon, wood, leafy)[i % 4]
        v = [P(a, r - 1, Z - 5), P(b, r - 1, Z - 5), P(b, r + 3, Z + 3), P(a, r + 3, Z + 3), P(b, r + 3.6, h), P(a, r + 3.6, h)]
        v += [P(q, w - 1.6, k) for q, w, k in ((a, r - 1, Z - 5), (b, r - 1, Z - 5), (b, r + 3, Z + 3), (a, r + 3, Z + 3), (b, r + 3.6, h), (a, r + 3.6, h))]
        mesh("stave", v, [(0, 1, 2, 3), (3, 2, 4, 5), (7, 6, 9, 8), (8, 9, 11, 10), (5, 4, 10, 11), (0, 3, 9, 6), (3, 5, 11, 9), (1, 7, 8, 2), (2, 8, 10, 4)], col)
    for h, w in ((Z - 5, r), (Z + 4, r + 3.6)):
        hoop(c, w, h, 1.6, red if h > Z else wood, 40)
    # the hut
    k = (52, 52)
    q, T = 12.4, Z + 19
    bricks(k, [(q, Z), (q - .8, T)], tan, 4.4, 6.4, 2.2, skip=lambda a, z: near(a, math.radians(225), .4) and z < Z + 14)
    for i in range(7):
        a = 2 * math.pi * (i + .5) / 7 + .2
        if not near(a, math.radians(225), .5):
            stick((k[0] + q * math.cos(a), k[1] + q * math.sin(a), Z), (k[0] + q * math.cos(a), k[1] + q * math.sin(a), T + 1), 1.7, maroon, n=8)
    if not framed():
        lathe((*k, Z), [(q - 2.4, 0), (q - 2.6, T - Z)], M["dark"], 24, name="inside")
    hoop(k, q + .8, T, 2, wood, 24)
    scales(k, T, q + 7, 22, 7, 34, green_, (wood, maroon), 7, 3, .2, 2, wood, 1.2)
    if not framed():
        lathe((*k, T + 20), fine([(2.6, 0), (3.6, 2.4), (1.6, 4.6), (.3, 10)]), gold, 16)
        # the way up
        d, e = Vector((math.cos(front), math.sin(front), 0)), Vector((-math.sin(front), math.cos(front), 0))
        o = Vector((*c, 0)) + d * r
        mesh("inside", [o - e * 9 - d * 2, o + e * 9 - d * 2, o + e * 9 - d * 2 + UP * 19, o - e * 9 - d * 2 + UP * 19], [(0, 1, 2, 3)], M["dark"])
        for s in (-1, 1):
            g = o + e * s * 11 + d * 3
            curve([g, g + e * s * 2 + UP * 8, g + e * s * 2.6 + UP * 18, g - e * s * 1 + UP * 26 + d, g - e * s * 5 + UP * 30 + d], 2.8, M["bone"], 11, .04, .5)
            hoop((g.x + e.x * s * 1.6, g.y + e.y * s * 1.6), 3.2, 7, 1.1, gold, 14)
        curve([o + e * 9 * math.cos(t) + UP * (10 + 10 * math.sin(t)) + d * 1.4 for t in [math.pi * j / 10 for j in range(11)]], 1.8, red, 8, 0)
        for i in range(4):
            a = o + d * (4 + i * 4.4)
            box((a.x, a.y, 0), (17, 5, 4.4 - i), [chalk, tan[0]][i % 2], math.atan2(e.y, e.x), wear=.7)
    balls = ballstone(warm=True)
    shots((-24, 26, 0), 4.6, 3, balls, .3)
    shots((-10, -10, 0), 4.6, 2, balls, .5)
    shots((60, 16, Z + 1), 3.6, 2, balls, .2)


UNIT = dict(cata_roman=1.0, cata_egypt=1.0, cata_asian=1.0, cata_amazon=1.0)

if __name__ == "__main__":
    main(globals(), UNIT)
