# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Workshops and mines that some peoples of The Settlers III do not have: makers of ammunition (Romans, Egyptians,
Amazons), growers of what the drink is made of (Romans, Egyptians), sulfur mines (Romans, Egyptians).
blender -b --python works3.py -- OUT NAME house|frame [times] [samples]"""
import os
import sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import kit3
from parts3 import *


# ---- what is shared ---------------------------------------------------------------------------------------------------

def egypt():
    """The stones of `kit3.egypt`, a little more yellow, as the houses of that people are when measured."""
    (_, pale, foot, _), trim, teeth = kit3.egypt()
    gold = [material(f"gold{i}", c, (.4, .4, .4), detail=6, bump=.6, contrast=(.22, .78)) for i, c in enumerate((
        [(150, 86, 4), (218, 146, 18), (252, 200, 62)], [(132, 72, 4), (200, 126, 16), (240, 178, 50)]))]
    orange = material("orange", [(112, 52, 4), (184, 100, 18), (234, 146, 44)], (.6, .6, .1), detail=5, bump=.6)
    trim = material("trim", [(172, 106, 4), (238, 172, 22), (255, 218, 78)], (.5, .5, .5), detail=5, bump=.4)
    return (gold, pale, foot, orange), trim, teeth


def rome():
    """walls, tiles, ridge, bricks, slate, red boards."""
    walls = [material(f"rubble{i}", c, (.9, .9, .9), detail=7, bump=.7, contrast=(.22, .78)) for i, c in enumerate((
        [(70, 66, 50), (140, 134, 108), (214, 206, 178)], [(54, 54, 42), (112, 110, 90), (180, 176, 150)], [(96, 82, 60), (172, 152, 120), (238, 222, 190)]))]
    clay = straw_colors("clay", [(70, 18, 0), (134, 40, 2), (202, 66, 6), (255, 110, 26)], (.5, .5, .5), .8, 3)
    ridge = material("ridge", [(84, 22, 0), (152, 42, 6), (212, 70, 18)], (.4, .4, .4), bump=.4)
    brick = [material(f"brick{i}", c, (.6, .6, .6), detail=5, bump=.5) for i, c in enumerate((
        [(92, 24, 10), (168, 62, 34), (228, 124, 88)], [(70, 18, 8), (132, 44, 24), (196, 92, 60)]))]
    slate = material("slate", [(34, 50, 76), (78, 108, 142), (150, 178, 206)], (.5, .5, .5), detail=5, bump=.4)
    red = material("reddoor", [(70, 0, 2), (132, 4, 8), (178, 16, 16)], (.7, .7, .06), detail=4, bump=.5)
    return walls, clay, ridge, brick, slate, red


def yellow():
    return material("sulfur", [(116, 78, 0), (206, 158, 6), (252, 222, 44), (255, 250, 176)], (.28, .28, .28), detail=7, rough=.5, bump=.5, contrast=(.26, .72))


def straw():
    return [material(f"reed{i}", c, (.6, .6, .06), detail=4, bump=.5) for i, c in enumerate((
        [(140, 88, 0), (222, 172, 8), (255, 226, 60)], [(120, 70, 0), (196, 142, 6), (244, 200, 40)]))]


def boarded_door(x0, x1, high, mat, wood, y=-1.0, posts_=True):
    """A door of boards in the right wall between two posts."""
    boards(((x0, y, 0), (x1, y, 0), (x1, y, high), (x0, y, high)), 4, mat, 1.2)
    if posts_:
        for x in (x0 - 1.4, x1 + 1.4):
            beam((x, y - 1.2, 0), (x, y - 1.2, high + 1), 3.2, wood)
        beam((x0 - 4, y - 1.6, high + 1.6), (x1 + 4, y - 1.6, high + 1.6), 3.4, wood)


# ---- makers of ammunition ---------------------------------------------------------------------------------------------

def ammo_roman():
    """Bolts for the ballista: a joiner's house of stone with red tiles; the bolts lie on trestles before it and stand in a barrel."""
    walls, clay, ridge, brick, slate, red = rome()
    pale = material("ash", [(150, 96, 30), (222, 166, 76), (255, 218, 136)], (.7, .7, .06), detail=4, bump=.4)
    crimson = material("crimson", [(120, 4, 4), (204, 20, 14), (244, 70, 44)], (.5, .5, .5))
    W, D, H, R = 42, 54, 35, 23
    hole = (15, 38, 6, 26)
    a, b = gabled(0, 0, W, D, H, R, walls, clay, ridge, "y", 6, 7, 9, 17,
                  skip=lambda n, s, z: (hole[0] < s < hole[1] and hole[2] < z < hole[3]) if n == 0 else 13 < s < 30 and z < 27)
    # the open workshop window, its shutter held up by a pole
    y0, y1 = D - hole[1], D - hole[0]
    for y in (y0 - 1, y1 + 1):
        beam((-1.4, y, hole[2] - 2), (-1.4, y, hole[3] + 2), 3, M["beam"])
    for z in (hole[2] - 1.6, hole[3] + 1.6):
        beam((-1.8, y0 - 4, z), (-1.8, y1 + 4, z), 3, M["beam"])
    boarded_door(14, 29, 25, red, M["beam"])
    for x in (-1, W + 1):
        beam((x, -1.6, 0), (x, -1.6, H), 3.2, M["beam"])
    beam((-1, D + 1, 0), (-1, D + 1, H), 3.2, M["beam"])
    chimney((W / 2 + 9, D * .68, H + R - 12), 20, brick, slate)
    planks((10, -26, 0), M["plank"], 4)
    # the trestles with the bolts
    x0, x1 = -28, -9
    for y in (13, 41):
        beam((x0 - 2, y, 9), (x1 + 2, y, 9), 3.4, M["beam"])
        for x in (x0, x1):
            beam((x - 2, y, 0), (x + 1, y, 9), 3, M["beam"])
            beam((x, y, 9), (x + (-2 if x == x0 else 2), y, 20), 2.6, M["beam"])
    for k, n in enumerate((4, 3, 2)):
        for i in range(n):
            x = (x0 + x1) / 2 + (i - (n - 1) / 2) * 5.0
            j = rnd.random() * 3
            bolt((x, 53 - j, 12 + k * 4.0), (x, 0 - j, 12 + k * 4.0), pale, crimson, 1.4, 10, 3.0, 9)
    # a barrel full of them beside the door
    cask((40, -14, 0), 6.4, 15, (M["plank"], M["beam"]), M["iron"])
    for i, (u, v) in enumerate(((-2.6, -1.6), (2.4, -2.6), (0, 2.6), (3.0, 1.6), (-2.8, 2.2))):
        bolt((40 + u * .6, -14 + v * .6, 4), (40 + u * 1.8, -14 + v * 1.8, 36 + 3 * (i % 3)), pale, crimson, 1.25, 9, 2.8, 0.1)


def teals():
    return [material(f"teal{i}", c, (.6, .6, .6), detail=4, bump=.3) for i, c in enumerate((
        [(0, 60, 66), (14, 118, 122), (60, 170, 160)], [(170, 96, 4), (234, 158, 20), (255, 208, 70)], [(8, 50, 96), (20, 92, 150), (60, 140, 190)]))]


def crown(x0, y0, x1, y1, z, trim, bands, floor, beams=3, wood=None, step=8.0, pitch=3.0):
    """The heavy rim of an Egyptian roof: a moulding, a row of painted tiles, a wider moulding, knobs with taller ones at
    the corners. The walls end at `z`."""
    def ring(z, out, h, w, mats, long=0.0, gap=.3):
        a, b, c, d = x0 - out, y0 - out, x1 + out, y1 + out
        for (p, q), (u, v) in (((a, b), (c, b)), ((a, b), (a, d)), ((c, b), (c, d)), ((a, d), (c, d))):
            L = max(u - p, v - q)
            n = max(1, round(L / long)) if long else 1
            for j in range(n):
                if few(.35):
                    m = (j + .5) / n
                    e = L / n - (gap if long else -w)
                    box((p + (u - p) * m, q + (v - q) * m, z), (e, w, h) if u > p else (w, e, h), mats[j % len(mats)], wear=.12)
    ring(z, .6, 2.6, 3.4, [trim])
    ring(z + 2.6, 2.0, 6.4, 3.4, bands, pitch)
    ring(z + 9.0, 2.0, 2.2, 4.2, [trim])
    ring(z + 11.2, 1.8, 3.4, 4.0, [trim], step, step * .46)
    for x, y in ((x0 - 1.8, y0 - 1.8), (x1 + 1.8, y0 - 1.8), (x0 - 1.8, y1 + 1.8), (x1 + 1.8, y1 + 1.8)):
        if few(.5):
            box((x, y, z + 11), (5.4, 5.4, 6.6), trim, wear=.3)
    mesh("roof", [(x0, y0, z + 8), (x1, y0, z + 8), (x1, y1, z + 8), (x0, y1, z + 8)], [(0, 1, 2, 3)], floor)
    for i in range(beams):
        y = y0 + (y1 - y0) * (i + .6) / (beams + .2)
        if few(.6):
            beam((x0 + 1, y, z + 9), (x1 - 1, y, z + 9), 2.2, wood or M["beam"])


def gate(at, out, wide, high, mats, trim, reach=15.0, lean=2.0, cheeks=None, slats=5):
    """The way into an Egyptian house: a deep dark door between two posts that lean against the wall, under a small slanting roof."""
    o = Vector((*out, 0)).normalized()
    q = Vector((-o.y, o.x, 0))
    at = Vector(at)
    P = lambda a, b, z: at + q * a + o * b + Vector((0, 0, z))
    w = wide / 2
    mesh("inside", [P(-w, .8, 0), P(w, .8, 0), P(w, .8 - lean, high), P(-w, .8 - lean, high)], [(0, 1, 2, 3)], M["dark"])
    for k in (-1, 1):
        a = k * (w + 1)
        mesh("cheek", [P(a, 0, 0), P(a, reach - 3, 0), P(a, 1 - lean, high + 2), P(a, -lean - 3, high + 2)], [(0, 1, 2, 3)], cheeks or mats[3])
        beam(P(a, reach, 0), P(a, 1.6 - lean, high + 3), 4.8, trim)
    boards((P(-w, reach, .6), P(w, reach, .6), P(w, 0, .6), P(-w, 0, .6)), max(3, round(wide / 4)), M["brown"], 1, gap=.05)
    n = max(3, round((wide + 8) / slats))
    for i in range(n):
        if few(.4):
            a0, a1 = -w - 4 + (wide + 8) * i / n, -w - 4 + (wide + 8) * (i + 1) / n - .5
            c = [P(a0, 5.6, high + 1), P(a1, 5.6, high + 1), P(a1, -lean, high + 8), P(a0, -lean, high + 8)]
            mesh("slat", c + [v - Vector((0, 0, 1.8)) for v in c], [(0, 1, 2, 3), (4, 5, 1, 0), (5, 6, 2, 1), (7, 4, 0, 3)], [trim, mats[0][0]][i % 2])
    beam(P(-w - 5, 5.4, high + .2), P(w + 5, 5.4, high + .2), 3.4, trim)


def turret(at, w, high, mats, trim, bands, floor=None):
    """A second storey on an Egyptian roof."""
    if framed():
        return
    x, y, z = at
    a, b = x - w / 2, y - w / 2
    for n, q in enumerate(shaft(a, b, a + w, b + w, z, z + high, 2.0)):
        back(q)
        blocks(q, mats[0], 5.4, 9, 1.6, even=.55, gap=.06, skip=(lambda s, t: abs(s - w / 2) < 3.4 and 4 < t < 12) if n < 2 else None)
        if n < 2:
            c = [Vector(v) for v in q]
            e = (c[1] - c[0]).normalized()
            g = (c[0] + c[1]) / 2 + (Vector((-1, 0, 0)) if n == 0 else Vector((0, -1, 0)))
            i = Vector((1, 0, 0)) if n == 0 else Vector((0, 1, 0))
            mesh("hole", [g - e * 3.4 + i * .1 + Vector((0, 0, 4)), g + e * 3.4 + i * .1 + Vector((0, 0, 4)), g + e * 3.4 + i * .9 + Vector((0, 0, 12.4)), g - e * 3.4 + i * .9 + Vector((0, 0, 12.4))], [(0, 1, 2, 3)], M["dark"])
            for k in (-1, 1):
                beam(g + e * k * 4.4 + Vector((0, 0, 3)), g + e * k * 4.4 + Vector((0, 0, 13)), 1.9, trim)
            beam(g - e * 5.4 + Vector((0, 0, 13)), g + e * 5.4 + Vector((0, 0, 13)), 2, trim)
    crown(a + 2, b + 2, a + w - 2, b + w - 2, z + high, trim, bands, floor or mats[1], 2, step=7.4)


def collar(at, r, z, colors, trim, n=30, high=7.0, out=5.0):
    """A skirt of painted stripes under the dome of a round tower, between two golden rings."""
    x, y = at
    d = lambda i, q, h: (x + q * math.cos(2 * math.pi * i / n), y + q * math.sin(2 * math.pi * i / n), h)
    if framed():
        return
    for i in range(n):
        mesh("stripe", [d(i, r + out, z), d(i + 1, r + out, z), d(i + 1, r, z + high), d(i, r, z + high)], [(0, 1, 2, 3)], colors[i % len(colors)])
    lathe((x, y, z - 2.6), [(r - 1, 0), (r + out + 1.2, .3), (r + out + 1.6, 1.6), (r + out, 2.8), (r - 1, 2.8)], trim, 40, .1)
    lathe((x, y, z + high - .8), [(r - 2, 0), (r + 1.4, .2), (r + 1.4, 1.6), (r - 2, 2)], trim, 36, .1)


def reds():
    """red, yellow, blue, yellow"""
    c = lambda n, a, b: material(n, [a, b], (.8, .8, .8), bump=.2)
    y = c("yellow_", (222, 160, 8), (255, 226, 40))
    return [c("red_", (160, 14, 4), (232, 44, 14)), y, c("blue_", (20, 26, 120), (44, 60, 196)), y]


def ammo_egypt():
    """Round stones for the catapult: a stepped house of golden blocks, a walled yard full of balls beside it, a catapult that tries them."""
    mats, trim, teeth = egypt()
    granite = material("ballstone", [(70, 64, 56), (146, 136, 118), (226, 216, 194)], (.5, .5, .5), detail=7, bump=.55, contrast=(.26, .74))
    teal = teals()
    bands = [teal[0], trim, teal[2], trim]
    W, D, H, I = 54, 54, 32, 6
    skeleton(3, 3, W - 3, D - 3, (H - 1,), 4, M["beam"], I)
    planks((8, -30, 0), M["plank"], 4)
    walls_(W, D, H, I, mats, trim, (1, 12, 34, 28))
    crown(I, I, W - I, D - I, H, trim, bands, mats[2], 5)
    turret((W / 2 + 3, D / 2 + 3, H + 8), 27, 18, mats, trim, bands)
    gate((23, 1.6, 0), (0, -1), 19, 25, mats, trim, 17)
    # the yard: worn stones round golden ones, a wall behind it that bends
    for n, (q, h, m) in enumerate(((3, 4, mats[2]), (0, 9, mats[0]))):
        for w in shaft(-37 - q, 1 - q, -1, 38 + q, 0, h):
            blocks(w, m, 4.4, 9, 2.4, even=.5, gap=.06)
    mesh("wall", [(-38, 0, 8.6), (-1, 0, 8.6), (-1, 39, 8.6), (-38, 39, 8.6)], [(0, 1, 2, 3)], mats[2])
    for i in range(9):
        x = -36 + 36 * i / 8
        z = 14 + 13 * (i / 8) ** 1.6
        for k in range(int(z // 5) + 1):
            if few(.4):
                box((x, 40, k * 5), (4.6, 5, min(5, z - k * 5) - .3), mats[0][(i + k) % 2], wear=.6)
        if few(.3):
            box((x, 40, z), (4.8, 6.6, 2.4), trim, 0, 0, .2)
    ball_pile((-19, 18.5, 9), 6.0, 3, granite)
    # the catapult: a frame on the ground, the arm drawn up, a ball in its cup, a box of stones as its weight
    if not framed():
        wood = [M["plank"], M["beam"]]
        for y in (-15, -29):
            beam((38, y, 3), (70, y, 3), 4.4, wood[0])
            beam((44, y, 4), (54, y, 25), 3.4, wood[1])
            beam((64, y, 4), (54, y, 25), 3.4, wood[1])
        for x in (39, 69):
            beam((x, -13, 3), (x, -31, 3), 4, wood[1])
        stick((54, -11, 25), (54, -33, 25), 2, M["beam"], cut=M["cut"])
        f, t = Vector((62, -22, 14)), Vector((36, -22, 46))
        beam(f, t, 4.2, wood[0])
        box((63, -22, 5), (10, 9, 10), mats[2], .1, .2, 1)
        lathe(t + Vector((-1, 0, -2)), [(1, 0), (5, 1.4), (6.6, 4), (6.8, 6), (5, 5), (.2, 4.6)], M["iron"], 18)
        ball(t + Vector((-1, 0, 2)), 5.2, granite, 77)
        for k in (.5, .62, .74):
            p = f.lerp(t, k)
            for h in (-1, 0, 1):
                hoop((p.x, p.y), 3.0, p.z + h, .7, M["rope"], 10)
    ball((2, -24, 0), 5.6, granite, 91)
    ball((-9, -14, 0), 5.6, granite, 95)


def walls_(W, D, H, I, mats, trim, door=None, pale=True):
    """The plinth and the leaning walls of an Egyptian house. `door`: (wall, from, to, height)."""
    for n, (q, h, m) in enumerate(((7, 2.8, mats[2]), (3.6, 5.6, mats[2]))):
        for w in shaft(-q, -q, W + q, D + q, 0, h):
            blocks(w, m, 3, 9, 3.4, even=.5, gap=.06)
    for k, w in enumerate(shaft(0, 0, W, D, 0, H, I)):
        back(w, mats[3])
        hole = door and door[0] == k
        blocks(w, mats[0], 6.6, 12, 1.8, even=.6, gap=.055, skip=(lambda s, t: door[1] < s + I * t / H < door[2] and t < door[3]) if hole else None)
    for z in (5, 12, 19, 26, 33, 40, 47, 54):
        if z > H - 5:
            break
        i = I * z / H
        for x, y in ((i, i), (W - i, i), (i, D - i)):
            if few(.4):
                box((x, y, z), (6.4, 6.4, 5) if (z // 7) % 2 else (5.2, 5.2, 5), mats[0][(z // 7) % 2], wear=.8)


def ammo_amazon():
    """Discs for the gong: a vaulted foundry with a roof of steel plates; the big gong hangs between two horns, the discs lie in piles."""
    tan = [material(f"tan{i}", c, (.6, .6, .6), detail=6, bump=.6) for i, c in enumerate((
        [(110, 62, 12), (186, 120, 34), (240, 184, 84)], [(86, 46, 8), (150, 92, 24), (210, 148, 60)]))]
    maroon = material("maroon", [(46, 14, 18), (104, 40, 40), (166, 78, 62)], (.6, .6, .06), detail=5, bump=.5)
    red = material("redrib", [(110, 6, 6), (190, 24, 18), (246, 92, 66)], (.6, .6, .1), detail=4, bump=.3)
    horn = material("horn", [(48, 66, 92), (112, 142, 176), (204, 222, 240)], (.4, .4, .1), detail=5, rough=.5, bump=.3)
    gold = shine("gold", [(196, 120, 0), (255, 200, 24), (255, 246, 150)], .34, .35)
    wood = material("bentwood", [(70, 26, 6), (150, 72, 20), (226, 132, 52)], (.6, .6, .1), detail=5, bump=.4)
    slate = straw_colors("slate", [(6, 34, 16), (16, 84, 40), (44, 140, 64), (150, 214, 130)], (.5, .5, .5), .85, 3)
    chalk = material("chalk", [(120, 120, 124), (194, 196, 200), (250, 250, 250)], (.5, .5, .5), detail=5, bump=.4)
    W, D, H, R = 48, 58, 30, 25
    hole = (14, 30)
    for n, w in enumerate(shaft(0, 0, W, D, 0, H)):
        back(w)
        blocks(w, tan, 3.8, 6.4, 1.8, even=.6, gap=.08, skip=(lambda s, z: hole[0] < s < hole[1] and z < 23) if n == 1 else None)
        if n < 2:
            blocks([w[0], w[1], Vector(w[1]) + Vector((0, 0, 5)), Vector(w[0]) + Vector((0, 0, 5))], chalk, 5, 7.5, 3.2, even=.5, gap=.06, skip=(lambda s, z: hole[0] - 1 < s < hole[1] + 1) if n == 1 else None)
    skeleton(1, 1, W - 1, D - 1, (H - 1,), 3.2, maroon)
    planks((12, -28, 0), M["plank"], 4)
    at = vaulted(0, -2, W, D + 4, H, R, 16, 17, slate, tall=1.5)
    # ribs of wood with a lining of gold; rivets
    for y in (-3, D * .36, D * .7, D + 3):
        arch(at, y, 2.2, 2.5, wood if y < 0 or y > D else maroon)
        if y < 0:
            arch(at, y - 3.6, 1.0, 1.7, maroon)
            arch(at, y - 5.4, -.6, 1.1, gold)
    for x in (-1.8, W + 1.8):
        beam((x, -4, H), (x, D + 4, H), 3, maroon)
        for y in (0, D * .36, D * .7, D):
            beam((x, y, 0), (x, y, H), 3.4, maroon)
    # the front: boards below the vault
    n = 9
    for i in range(n):
        m = (i + .5) / n
        top = R * (1 - (2 * m - 1) ** 2) ** .45 - 1
        boards(((W * i / n, -.6, H), (W * (i + 1) / n, -.6, H), (W * (i + 1) / n, -.6, H + top), (W * i / n, -.6, H + top)), 1, [maroon, M["beam"]][i % 2], 1.2)
    # a round window in it
    if not framed():
        for k, (r_, q) in enumerate(((6, wood), (4.6, M["dark"]))):
            disc((W / 2, -2.4 - k * .6, H + 14), (0, -1, 0), r_, q, boss=False)
    # the way in: a porch of red ribs
    m, x0, x1 = 22, 11, 33
    P = lambda a, y, k=0: Vector((m - (11 + k) * math.cos(a), y, (27 + k) * math.sin(a) ** .6))
    mesh("inside", [(hole[0], .4, 0), (hole[1], .4, 0), (hole[1], .4, 23), (hole[0], .4, 23)], [(0, 1, 2, 3)], M["dark"])
    for y, w, q in ((-1.6, 1.8, maroon), (-6.5, 1.5, wood), (-12, 2.4, maroon), (-14, 1.3, gold)):
        curve([P(math.pi * i / 12, y) for i in range(13)], w, q, 9)
    for i in range(10 if few(.3) else 0):
        a0, a1 = math.pi * (.08 + .84 * i / 10), math.pi * (.08 + .84 * (i + 1) / 10)
        mesh("board", [P(a0, 0, -.5), P(a0, -12, -.5), P(a1, -12, -.5), P(a1, 0, -.5)], [(0, 1, 2, 3)], maroon if i % 2 else M["beam"])
    soot = material("soot", [(8, 9, 12), (34, 38, 46), (96, 106, 120)], (.4, .4, .4), rough=.5, metal=.3, bump=.3)
    bronze = shine("bronze", [(110, 44, 6), (196, 112, 30), (250, 196, 96)], .4, .3)
    # a knob on the front of the ridge, plates of steel over the front of the roof
    if not framed():
        lathe((W / 2, -4, H + R - 1), fine([(3, 0), (4, 3), (2, 5.6), (3.4, 9), (.2, 13)]), gold, 16)
    # the gong between its horns
    g = Vector((-19, 27, 28))
    look, side = Vector((-1, -.55, .34)), Vector((-.34, .94, 0))
    for s in (-1, 1):
        q = [g + side * s * u + Vector((0, 0, w)) for u, w in ((13, -28), (19, -16), (21, -2), (18.4, 11), (11, 19))]
        curve(q, 3.0, wood, 10, .05, 1.9)
        if not framed():
            for t in (1, 3):
                stick(q[t] - Vector((0, 0, 1.5)), q[t] + Vector((0, 0, 1.5)), 3.7 if t == 1 else 3.1, horn, n=10)
        beam(g + side * s * 14 + Vector((-8, 0, -27)), g + side * s * 14 + Vector((8, 0, -27)), 3.6, maroon)
    beam(g + side * -17 + Vector((0, 0, 18)), g + side * 17 + Vector((0, 0, 18)), 3.8, maroon)
    disc(g, look, 15, gold, gold)
    if not framed():
        for s in (-1, 1):
            stick(g + side * s * 7 + Vector((0, 0, 12)), g + side * s * 7 + Vector((0, 0, 18)), .7, M["rope"], n=5)
    # rings and a dark middle, so that it is no coin
    n = look.normalized()
    for r_, q, k in ((11.4, maroon, 1.0), (7.6, maroon, 1.4)):
        u = Vector((-n.y, n.x, 0)).normalized()
        v = n.cross(u)
        curve([g + n * k + (u * math.cos(t) + v * math.sin(t)) * r_ for t in [2 * math.pi * i / 28 for i in range(29)]], .9, q, 6, 0)
    disc(g + n * 1.6, look, 4.4, bronze, bronze)
    # one in the making on a block of stone, the hammer beside it
    if not framed():
        for i, w in enumerate(shaft(-14, -21, 2, -5, 0, 9)):
            back(w)
            blocks(w, chalk, 4.6, 8, 2, even=.5, gap=.07)
        mesh("top", [(-14, -21, 9), (2, -21, 9), (2, -5, 9), (-14, -5, 9)], [(0, 1, 2, 3)], chalk)
        disc((-6, -13, 11), (-.12, -.1, 1), 9.4, bronze, gold, thick=2)
        beam((2, -27, 2), (-2, -8, 19), 2.4, wood)
        h_ = Vector((-2, -8, 19))
        stick(h_ + Vector((-6, -2, -1)), h_ + Vector((6, 2, 1)), 4.2, horn, 4.2, .05, 12)
        for k in (-5, 5):
            hoop((h_.x + k, h_.y + k * .33), 4.4, h_.z + k * .16, .8, maroon, 14)
    # the forge: a round tower with a glowing mouth, a crown of steel and a tall black pipe
    c = (W + 12, D - 14)
    bricks(c, [(15, 0), (13.4, 44)], tan, 4, 7, 2.6, skip=lambda a, z: near(a, math.radians(262), .42) and 5 < z < 20)
    bricks(c, [(17, 0), (16.4, 6)], [chalk], 6, 8, 3)
    if not framed():
        glow = material("glow", [(255, 90, 0), (255, 200, 60)], (.5, .5, .5))
        a = math.radians(262)
        for q, m, w, z0, z1 in ((13.2, glow, .4, 5, 20), (14.0, M["dark"], .4, 13, 20)):
            mesh("mouth", [(c[0] + q * math.cos(a + k), c[1] + q * math.sin(a + k), z) for k, z in ((-w, z0), (w, z0), (w, z1), (-w, z1))], [(0, 1, 2, 3)], m)
        for k in (0, 1, 2):
            hoop(c, 14.8, 24 + k * 9, 1.3, maroon if k != 1 else horn, 24)
        lathe((*c, 44), fine([(17, -1), (15.4, 5), (10, 11), (5.4, 13)]), horn, 26, .3)
        for i in range(12):
            t = 2 * math.pi * i / 12
            curve([(c[0] + q * math.cos(t), c[1] + q * math.sin(t), 44 + z) for q, z in ((17.4, -1), (15.8, 5), (10.4, 11), (5.6, 13.4))], .9, maroon if i % 2 else gold, 6, 0)
        lathe((*c, 55), [(5.4, 0), (4.8, 26), (6.4, 26.4), (6.4, 30), (4.6, 30.2), (4.2, 20), (.2, 20)], soot, 18, .2)
        for z in (6, 15, 23):
            hoop(c, 5.6, 55 + z, .9, gold if z == 15 else horn, 16)


# ---- growers ----------------------------------------------------------------------------------------------------------

def green():
    return [material(f"vine{i}", c, (.5, .5, .5), detail=3, bump=.3) for i, c in enumerate((
        [(12, 46, 4), (42, 102, 12), (98, 164, 34)], [(6, 34, 6), (24, 76, 12), (66, 130, 30)], [(48, 62, 6), (100, 124, 18), (164, 184, 52)]))]


def purple():
    return material("grape", [(46, 4, 58), (112, 22, 118), (206, 96, 200)], (.8, .8, .8), rough=.4, bump=.1)


def vine_roman():
    """The vintner's cottage: grapes hang from a trellis before it, a tub is full of them."""
    walls, clay, ridge, brick, slate, red = rome()
    glass = material("pane", [(20, 34, 110), (50, 80, 190), (150, 180, 250)], (.3, .3, .3), rough=.3, bump=.1)
    pale = [walls[2], walls[0], material("lime", [(120, 104, 78), (204, 188, 154), (250, 240, 214)], (.9, .9, .9), detail=7, bump=.6)]
    white = lime()
    W, D, H, R = 42, 56, 41, 20
    a, b = gabled(0, 0, W, D, H, R, pale, clay, ridge, "y", 6, 7, 8, 18, 11, skip=lambda n, s, z: n == 1 and 6 < s < 24 and z < 24)
    wood = M["plank"]
    for x, y in ((-.6, -.6), (W + .6, -.6), (-.6, D + .6)):
        quoins(x, y, H, white)
    beam((-1.8, -3, H - 2), (-1.8, D + 3, H - 2), 3.4, wood)
    beam((-3, -1.8, H - 1), (W + 3, -1.8, H - 1), 3.4, wood)
    beam((W / 2, -2, H), (W / 2, -2, H + R - 3), 3, wood)
    for k in (-1, 1):
        beam((W / 2 + k * 15, -2, H), (W / 2 + k * 2, -2, H + 13), 2.8, wood)
    window((-.6, 13, 15), 0, 11, 15, wood, glass, 2, True)
    # a ridge of golden timber, a loft with a door of boards on the roof
    stick(a + Vector((0, 0, 2)), b + Vector((0, 0, 2)), 1.7, M["cut"], 1.7, .1)
    if not framed():
        y, z = D * .4, H + 7
        for q in (((-3, y - 7, z - 3), (13, y - 7, z + 12), (13, y - 7, z + 12), (-3, y - 7, z + 9)), ((-3, y + 7, z - 3), (13, y + 7, z + 12), (13, y + 7, z + 12), (-3, y + 7, z + 9))):
            mesh("cheek", [Vector(v) for v in (q[0], q[1], q[3])], [(0, 1, 2)], white)
        boards(((-3.4, y + 7, z - 3), (-3.4, y - 7, z - 3), (-3.4, y - 7, z + 8), (-3.4, y + 7, z + 8)), 4, red, 1.2)
        for k in (-7.4, 7.4):
            beam((-4, y + k, z - 4), (-4, y + k, z + 9), 2.4, wood)
        for i in range(5):
            u = y - 9.4 + i * 4.7
            beam((-8 + rnd.random(), u, z + 8.4), (17, u, z + 17), 4.5, [wood, M["cut"]][i % 2], 1.6)
    chimney((W / 2 + 9, D * .74, H + R - 11), 19, brick, slate, 9, 10, 2)
    planks((8, -26, 0), M["plank"], 4)
    # the cellar's door in an arch of pale stones
    if few(.5):
        boards(((7, -1, 0), (23, -1, 0), (23, -1, 24), (7, -1, 24)), 4, red, 1.4)
    for i in range(11):
        t = math.pi * i / 10
        if few(.5):
            o = box((15 - 11 * math.cos(t), -1.6, 15 + 11 * math.sin(t) - 2.4), (5.4, 4.4, 4.6), white, wear=.4)
            o.rotation_euler = (0, t - math.pi / 2, 0)
    for x in (4, 26):
        for z in (0, 5, 10):
            if few(.6):
                box((x, -1.6, z), (6.4 if z == 5 else 5.4, 4.4, 4.7), white, wear=.4)
    for z in (6, 15):
        beam((8, -2.6, z), (22, -2.6, z), 1.6, M["iron"])
    # a big barrel that lies on its cradle by the wall
    if not framed():
        c, r = Vector((37, -20, 11)), 10
        for i in range(14):
            t0, t1 = 2 * math.pi * i / 14, 2 * math.pi * (i + .92) / 14
            v = [c + Vector((q * math.cos(t), y, q * math.sin(t))) for y, q in ((-12, r * .84), (-6, r * .97), (0, r), (6, r * .97), (12, r * .84)) for t in (t0, t1)]
            mesh("stave", v, [(2 * k, 2 * k + 1, 2 * k + 3, 2 * k + 2) for k in range(4)], [wood, M["cut"], M["beam"]][i % 3])
        disc(c + Vector((0, -11, 0)), (0, -1, 0), r * .82, M["cut"], boss=False)
        for y in (-10.4, -5, 5, 10.4):
            q = r * (.88 if abs(y) > 9 else .985) + .5
            curve([c + Vector((q * math.cos(t), y, q * math.sin(t))) for t in [2 * math.pi * k / 24 for k in range(25)]], .9, M["iron"], 6, 0)
        for y in (-7, 7):
            beam(c + Vector((-9, y, -9.4)), c + Vector((9, y, -9.4)), 3, M["beam"])
        stick(c + Vector((0, -11, -4)), c + Vector((0, -15, -4.6)), 1, M["beam"])
    # the trellis
    x0, y0, y1, h = -24, D * .44, D + 7, 26
    for y in (y0, (y0 + y1) / 2, y1):
        beam((x0, y, 0), (x0, y, h), 3.8, wood)
        beam((x0 - 6, y, h), (0, y, h + 3), 3.6, wood)
    for i in range(5):
        x = x0 + i * 5.4
        beam((x, y0 - 6, h + 2.6 + i * .6), (x, y1 + 5, h + 2.6 + i * .6), 2.4, [wood, M["cut"]][i % 2])
    leafy, grape = green(), purple()

    def roof():
        while True:
            x, y = x0 - 3 + rnd.random() * 23, y0 - 4 + rnd.random() * (y1 - y0 + 8)
            if math.sin(x * .33 + 1) * math.sin(y * .3 + .4) > -.12:
                break
        return (x, y, h + 4 + (x - x0) * .11 + rnd.random() * 2.4), (0, 0, .4)

    def rim_():
        y = y0 - 4 + rnd.random() * (y1 - y0 + 8)
        return (x0 - 3 - rnd.random() * 1.6, y, h + 3 - rnd.random() * 5 * (1 + math.sin(y * .5))), (-.6, 0, 0)

    def end():
        x = x0 - 3 + rnd.random() * 21
        return (x, y0 - 4.4 - rnd.random() * 1.5, h + 4 - rnd.random() * 5), (0, -.6, 0)
    foliage(roof, 120, 3.0, leafy)
    foliage(rim_, 60, 2.7, leafy)
    foliage(end, 40, 2.7, leafy)
    for y in (y0, (y0 + y1) / 2, y1):
        curve([(x0 - 2, y + 1.6, 0), (x0 - 3, y - 1, 8), (x0 - 1.6, y + 2, 16), (x0 - 2, y, h + 2)], 1.5, M["brown"], 7, .2, 1)
    for i, w in ((0, 1.7), (2.6, 1.5), (5.2, 1.8), (7.8, 1.6)):
        grapes((x0 - 4.4, y0 - 1 + (y1 - y0 + 3) * i / 8, h + .5 - 2.8 * (int(i * 3) % 3)), grape, w)
    for i in (0, 1.4):
        grapes((x0 + 4 + i * 8, y0 - 6, h - .5 - 1.6 * (i > 1)), grape, 1.2)
    # tub and basket
    cask((-11, -7, 0), 8.0, 10.4, (M["plank"], M["beam"]), M["iron"], 13, 1.04, grape, .9)
    if not framed():
        for i in range(26):
            a, q = rnd.random() * 6.283, 6.6 * math.sqrt(rnd.random())
            stone((-11 + q * math.cos(a), -7 + q * math.sin(a), 10.4 + 2.4 * (1 - q / 7)), 1.7, grape, 1)
        foliage(lambda: ((-11 + rnd.random() * 8 - 4, -7 + rnd.random() * 8 - 4, 13.4), (0, 0, 1)), 5, 2.4, leafy)


def sheaf(at, high, mats, lean=(0, 0), wide=4.4, count=34):
    """A sheaf of barley that stands: stalks, a band, long ears."""
    if framed():
        return
    x, y, z = at
    for i in range(int(count * .7)):
        a, q = rnd.random() * 6.283, math.sqrt(rnd.random())
        u, v = q * math.cos(a), q * math.sin(a)
        f = Vector((x + u * wide * .8, y + v * wide * .8, z))
        m = Vector((x + u * wide * .42 + lean[0] * .5, y + v * wide * .42 + lean[1] * .5, z + high * .5))
        t = Vector((x + u * wide * 1.15 + lean[0], y + v * wide * 1.15 + lean[1], z + high * (.92 + .16 * rnd.random())))
        w = mats[i % len(mats)]
        stick(f, m, .85, w, .75, .02, 5)
        stick(m, t, .75, w, .85, .02, 5)
        e = (t - m).normalized() * 5 + Vector((u * 1.6, v * 1.6, -.6))
        stick(t, t + e, 1.5, mats[(i + 1) % len(mats)], .4, .02, 5)
    hoop((x + lean[0] * .5, y + lean[1] * .5), wide * .5, z + high * .5, .9, M["red"], 12)


def barley():
    return [material(f"barley{i}", c, (.6, .6, .1), detail=4, bump=.4) for i, c in enumerate((
        [(150, 104, 12), (228, 184, 62), (255, 238, 150)], [(126, 82, 6), (204, 152, 36), (250, 218, 104)]))]


def ears(at, high, mats, lean, w=.7, awn=6.0):
    """One stalk of barley: its ear nods, long bristles stand off it."""
    x, y, z = at
    o = Vector((x, y, z))
    m, t = o + Vector((lean[0] * .3, lean[1] * .3, high * .62)), o + Vector((*lean, high))
    d = Vector((*lean, 0)).normalized() if lean[0] or lean[1] else Vector((-1, 0, 0))
    curve([o, m, t], w, mats[2] if len(mats) > 2 else mats[1], 5, .02, w * .8)
    e = t + d * 2.4 + Vector((0, 0, -.8))
    curve([t, e, e + d * 1.6 + Vector((0, 0, -2.2))], w * 2.1, mats[0], 6, .05, w)
    for k in (-1, 0, 1):
        stick(e, e + d * awn * .7 + Vector((-d.y, d.x, 0)) * k * 2.2 + Vector((0, 0, 1.4 - awn * .3)), w * .5, mats[0], .1, .02, 4)


def barley_egypt():
    """Where the barley for the beer grows: two granaries with domes and a low house with a sheaf on its threshing floor, a
    plot of barley beside it, a shadoof that lifts water out of a basin."""
    mats, trim, teeth = egypt()
    clay_ = material("adobe", [(136, 74, 2), (210, 132, 14), (250, 188, 48)], (.16, .16, .16), detail=7, bump=.7, contrast=(.2, .8))
    plaster = material("plaster", [(112, 88, 64), (192, 160, 122), (244, 220, 184)], (.3, .3, .3), detail=7, bump=.6, contrast=(.22, .78))
    water = material("water", [(20, 80, 140), (70, 150, 204), (190, 232, 250)], (.25, .25, .25), rough=.25, bump=.3)
    leafy = material("blade", [(26, 60, 4), (76, 130, 20), (168, 206, 70)], (.4, .4, .4), detail=4, bump=.3)
    ear = barley()
    red = reds()
    W, D, H, I = 44, 46, 26, 5
    skeleton(3, 3, W - 3, D - 3, (H - 1,), 4, M["beam"], I)
    planks((8, -28, 0), M["plank"], 4)
    walls_(W, D, H, I, mats, trim, (1, 9, 29, 22))
    crown(I, I, W - I, D - I, H, trim, red[:2], plaster, 0)
    gate((19, 1.6, 0), (0, -1), 17, 20, mats, trim, 15)
    # the granaries
    for c, r0, r1, top, dome, m, seed in (((W + 14, 34), 28, 19, 56, 19, clay_, 1), ((14, D + 17), 21, 14, 44, 12, plaster, 2)):
        bricks(c, [(r0, 0), ((r0 + r1) / 2 + .8, top * .5), (r1, top)], mats[0], 6.6, 12, 3, skip=(lambda a, z, r1=r1, top=top: near(a, math.radians(236), .2) and top * .62 < z < top * .82))
        bricks(c, [(r0 + 2.6, 0), (r0 + 2, 4.4)], [mats[1], mats[2]], 4.4, 9, 3)
        spokes(c, r0 + .6, 7, 15, trim, 6.5, 2.0, only=lambda a: math.radians(170) < a < math.radians(360))
        spokes(c, r1 + 1.4, top - 7, 9, M["plank"], 4, 1.8, .4, only=lambda a: math.radians(180) < a < math.radians(360))
        if not framed():
            a = math.radians(236)
            q = (r0 + r1) / 2 - .6 - (r0 - r1) * .2
            mesh("hole", [(c[0] + (q + 1.6 - k * .06) * math.cos(a + w), c[1] + (q + 1.6 - k * .06) * math.sin(a + w), z) for w, z, k in ((-.18, top * .62, 0), (.18, top * .62, 0), (.18, top * .82, 9), (-.18, top * .82, 9))], [(0, 1, 2, 3)], M["dark"])
            lathe((*c, top + 4), fine([(r1 - .4, 0), (r1, dome * .24), (r1 * .84, dome * .6), (r1 * .46, dome * .9), (.2, dome * 1.06)]), m, 40, .9)
        if seed == 1:
            collar(c, r1 + .4, top - 2, red, trim, 40, 7, 4.6)
        else:
            band(c, r1 + 1.4, top - 1, 5, red[:2], 26, 3)
            if not framed():
                lathe((*c, top + 3.6), [(r1 - 2, 0), (r1 + 2.4, .2), (r1 + 2.4, 2), (r1 - 2, 2.4)], trim, 34, .1)
    # the threshing floor
    sheaf((20, 20, H + 8), 19, ear, (-1.5, -1.5), 7.4, 74)
    # a plot of barley inside a kerb
    x0, x1, y0, y1 = -31, -3, 6, 46
    for w in shaft(x0, y0, x1, y1, 0, 5):
        blocks(w, [mats[2], mats[1]], 5, 8, 3, even=.5, gap=.06)
    ground_ = M["earth"]
    mesh("soil", [(x0 + 1, y0 + 1, 4), (x1, y0 + 1, 4), (x1, y1 - 1, 4), (x0 + 1, y1 - 1, 4)], [(0, 1, 2, 3)], ground_)
    if not framed():
        for i in range(5):
            for j in range(8):
                x, y = x0 + 4 + i * 5.4 + rnd.random() * 1.6, y0 + 3.4 + j * 4.7 + rnd.random() * 1.6
                ears((x, y, 4), 14 + rnd.random() * 4, [ear[0], ear[1], leafy], (-3 - rnd.random() * 1.6, -2 + rnd.random()), .8, 6)
                for k in range(3):
                    a = rnd.random() * 6.283
                    curve([(x, y, 4), (x + math.cos(a), y + math.sin(a), 9), (x + 3.4 * math.cos(a), y + 3.4 * math.sin(a), 11.5)], .9, leafy, 4, .02, .2)
    # sheaves beside the way in
    for x, y, q in ((W - 1, -15, 1), (W + 13, -13, 1.1)):
        sheaf((x, y, 0), 17 * q, ear, (rnd.random() * 2 - 1, 2), 6.0, 54)
    # the basin and the shadoof
    b = (-13, -15)
    bricks(b, [(12, 0), (14.4, 9)], [mats[0][0], mats[0][1], mats[2]], 4.4, 7.4, 3, filled=False)
    if not framed():
        curve([(b[0] + 14 * math.cos(t), b[1] + 14 * math.sin(t), 9.2) for t in [2 * math.pi * k / 30 for k in range(32)]], 1.9, mats[1], 8, .06)
        lathe((*b, 0), [(13, 8.4), (.2, 8.5)], water, 24, .3)
    p = Vector((-36, 1, 0))
    q = Vector((.7, .7, 0))
    for k in (-3, 3):
        beam(p + q * k * 1.6, p + q * k + Vector((0, 0, 26)), 3.4, M["plank"])
    beam(p - q * 5.6 + Vector((0, 0, 25)), p + q * 5.6 + Vector((0, 0, 25)), 3, M["beam"])
    s, t = p + Vector((-7, 9, 17)), p + Vector((23, -16, 37))
    stick(s, t, 2.6, M["plank"], 1.7, .1, cut=M["cut"])
    if not framed():
        stone(s, (6, 6, 5), mats[2], seed=3)
        stick(t, t + Vector((0, 0, -17)), .7, M["rope"], n=5)
        cask((t.x, t.y, 12), 4, 8, (M["plank"], M["beam"]), M["iron"], 9)


# ---- sulfur mines -----------------------------------------------------------------------------------------------------

def quoins(x, y, high, mat, z=0.0, big=7.4):
    """Pale stones in turn at the corner of a house."""
    i = 0
    while z < high - 2:
        h = min(4.8, high - z)
        if few(.4):
            box((x, y, z), (big, big * .66, h - .4) if i % 2 else (big * .66, big, h - .4), mat, wear=.6)
        z += h
        i += 1


def lime():
    return material("lime", [(136, 120, 94), (216, 202, 170), (254, 246, 224)], (.9, .9, .9), detail=7, bump=.6)


def sulfur_roman():
    """The shaft house: stone with pale corners below red tiles, a hatch of boards on the roof, a porch of heavy timber
    before the dark way in, grey rock behind; yellow sulfur in a walled bin and in a cart."""
    walls, clay, ridge, brick, slate, red = rome()
    yel = yellow()
    white = lime()
    W, D, H, R = 40, 44, 38, 21
    stones = [walls[2], walls[0], white]
    a, b = gabled(0, 0, W, D, H, R, stones, clay, ridge, "y", 6, 7, 8, 15, 21, skip=lambda n, s, z: n == 0 and 8 < s < 34 and z < 25)
    for x, y in ((-.6, -.6), (W + .6, -.6), (-.6, D + .6)):
        quoins(x, y, H, white)
    for z in (H - 2,):
        beam((-2, -1.8, z), (W + 2, -1.8, z), 3.4, M["plank"])
        beam((-1.8, -2, z), (-1.8, D + 2, z), 3.4, M["plank"])
    planks((6, -28, 0), M["plank"], 4)
    # beams and a round window in the gable
    beam((W / 2, -2, H), (W / 2, -2, H + R - 3), 3, M["plank"])
    for k in (-1, 1):
        beam((W / 2 + k * 14, -2, H), (W / 2, -2, H + 13), 2.8, M["plank"])
    boarded_door(W - 17, W - 5, 19, red, M["plank"])
    # the hatch on the roof, boards that are worn
    if not framed():
        o = Vector((W * .2, D * .56, H + 9))
        for i in range(6):
            y = o.y - 9.4 + i * 3.7
            f = Vector((-4 + rnd.random() * 2, y, o.z + 5.4))
            g = Vector((W * .5 + 1, y, o.z + 15.4 + rnd.random()))
            beam(f, g, 3.5, [M["plank"], M["cut"]][i % 2] if i % 3 else M["plank"], 1.5)
        for y in (o.y - 8, o.y + 8):
            for w in (((-1, y, o.z - 5), (12, y, o.z + 4), (12, y, o.z + 10), (-1, y, o.z + 5)),):
                mesh("cheek", w, [(0, 1, 2, 3)], white)
        mesh("inside", [(-1.4, o.y + 7, o.z - 4), (-1.4, o.y - 7, o.z - 4), (-1.4, o.y - 7, o.z + 5), (-1.4, o.y + 7, o.z + 5)], [(0, 1, 2, 3)], M["dark"])
    # the porch: thick timbers that lean, boards on top
    x, y0, y1, h = -20, 9, 37, 25
    m = (y0 + y1) / 2
    mesh("inside", [(-.6, y0, 0), (-.6, y1, 0), (-.6, y1, h), (-.6, y0, h)], [(0, 1, 2, 3)], M["dark"])
    for y in (y0 - 1, y1 + 1):
        beam((x - 9, y, 0), (x + 2, y, h + 1), 5, M["plank"])
        beam((-3, y, 0), (-3, y, h), 4.4, M["plank"])
        beam((x + 2, y, h), (0, y, h + 7), 3.6, M["plank"])
        beam((x - 2, y, 9), (-2, y, 12), 3, M["beam"])
    beam((x + 1, y0 - 6, h + 1.4), (x + 1, y1 + 6, h + 1.4), 4.6, M["plank"])
    n = 8
    for i in range(n):
        y = y0 - 5 + (y1 - y0 + 10) * (i + .5) / n
        if few(.4):
            beam((x - 5 + rnd.random() * 2, y, h + 3.4), (.6, y, h + 11), (y1 - y0 + 10) / n - .4, [M["plank"], M["cut"], M["plank"]][i % 3], 1.6)
    # rails out of the hill and a cart full of sulfur
    if not framed():
        for y in (m - 5, m + 5):
            beam((-34, y, 1), (0, y, 1), 1.7, M["iron"])
        for i in range(6):
            beam((-31 + i * 6, m - 8, .6), (-31 + i * 6, m + 8, .6), 2.2, M["beam"])
        crate((-24, m, 4), (16, 14, 9), M["plank"], 0, yel)
        for u in (-29, -19):
            disc((u, m - 8, 3.6), (0, -1, 0), 3.6, M["iron"])
    # the bin: bricks with a pale rim, a heap in it
    c = (W - 6, -24)
    bricks(c, [(13, 0), (12.4, 9)], brick, 3.2, 5, 2.6, filled=False)
    bricks(c, [(13.4, 9), (13.2, 12)], [white, walls[2]], 3, 5.6, 3.6, filled=False)
    heap((*c, 8), 11, 11, yel, 70, 2.3, 7)
    # rock
    boulder((W + 10, D - 6, 9), (15, 16, 22), seed=3)
    boulder((W + 12, 14, 5), (12, 13, 15), seed=6)
    boulder((W + 18, 28, 4), (12, 13, 12), seed=9)
    boulder((-6, D + 12, 6), (13, 12, 14), seed=8)


def sulfur_egypt():
    """The head of a shaft: a tall round tower of golden blocks that narrows, a painted crown, a hoist over its mouth, a gate
    with leaning posts between grey rocks, a heap of sulfur in a trough."""
    mats, trim, teeth = egypt()
    yel = yellow()
    red = reds()
    stripes = [red[0], red[1]]
    c = (30, 30)
    top = 58
    prof = [(29, 0), (23.5, 28), (18.4, top)]
    bricks(c, prof, mats[0], 6.8, 12, 3, skip=lambda a, z: near(a, math.pi, .4) and z < 27 or near(a, math.radians(262), .2) and 33 < z < 43)
    bricks(c, [(32.4, 0), (31.6, 4.6)], [mats[2], mats[2], mats[1]], 4.6, 9, 4, skip=lambda a, z: near(a, math.pi, .34))
    spokes(c, 29, 8, 15, trim, 7, 2.1, only=lambda a: math.radians(202) < a < math.radians(360))
    spokes(c, 20.6, top - 9, 11, M["plank"], 4.6, 1.9, .4)
    if not framed():
        a = math.radians(262)
        mesh("hole", [(c[0] + (23.4 - k * .16) * math.cos(a + w), c[1] + (23.4 - k * .16) * math.sin(a + w), 33 + k) for w, k in ((-.19, 0), (.19, 0), (.19, 10), (-.19, 10))], [(0, 1, 2, 3)], M["dark"])
    lathe((*c, top - 2), [(16, 0), (21, .4), (21.4, 2.6), (16, 3)], trim, 40, .1)
    band(c, 20.4, top + .8, 6, stripes, 34, 3)
    lathe((*c, top + 6.6), [(17, 0), (22.6, .4), (23, 3), (18, 3.4), (17.6, .6), (.2, .7)] if not framed() else [(17, 0), (21, .4), (21, 2), (17, 2)], trim, 40, .1)
    for i in range(14):
        a = 2 * math.pi * i / 14
        if few(.4):
            box((c[0] + 20.6 * math.cos(a), c[1] + 20.6 * math.sin(a), top + 9.6), (4.6, 5, 4.2), trim, a, wear=.2)
    if not framed():
        lathe((*c, top + 7.4), [(17.6, .2), (.2, .3)], mats[2], 30, .2)
        lathe((*c, top + 7.8), [(9.6, .2), (.2, .3)], M["dark"], 20)
    # the hoist over the mouth
    z = top + 8
    wood = M["plank"]
    for k in (-1, 1):
        beam((c[0] - 9, c[1] + 11 * k, z), (c[0], c[1] + 4 * k, z + 21), 3.2, wood)
        beam((c[0] + 9, c[1] + 11 * k, z), (c[0], c[1] + 4 * k, z + 21), 3.2, M["beam"])
    beam((c[0], c[1] - 8, z + 20), (c[0], c[1] + 8, z + 20), 3.4, wood)
    if not framed():
        stick((c[0], c[1], z + 19), (c[0], c[1], z + 9), .7, M["rope"], n=5)
        cask((c[0], c[1], z + 2), 5, 8, (M["plank"], M["beam"]), M["iron"], 9, 1.1, yel, .95)
    gate((3.6, 30, 0), (-1, 0), 22, 26, mats, trim, 21, 3)
    planks((14, -32, 0), M["plank"], 4)
    # grey rock on both sides, with yellow crusts
    rock = (((-2, 62, 6), (13, 13, 17), 3), ((14, 70, 4), (12, 11, 12), 12), ((66, 16, 8), (13, 14, 20), 6), ((58, 0, 3), (10, 10, 11), 8), ((68, 34, 4), (12, 12, 12), 9))
    for at, size, n in rock:
        boulder(at, size, seed=n)
    if not framed():
        for x, y, z_, k in ((57, -4, 11, 1), (61, 8, 20, 1.2), (-9, 58, 17, 1.1)):
            for i in range(5):
                stone((x + rnd.random() * 6 - 3, y + rnd.random() * 6 - 3, z_ - rnd.random() * 4), 2.2 * k, yel, .9, i)
    # the trough with sulfur before the tower
    x0, x1, y0, y1 = -4, 27, -30, -12
    for w in shaft(x0, y0, x1, y1, 0, 8):
        blocks(w, [mats[2], mats[0][1], mats[0][0]], 4.2, 8, 2.6, even=.5, gap=.06)
    for w in shaft(x0 + 3, y0 + 3, x1 - 3, y1 - 3, 3, 8):
        back(w, mats[3], -.4)
    if not framed():
        r = random.Random(11)
        for i in range(120):
            u, v = r.random() * 2 - 1, r.random() * 2 - 1
            h = (1 - u * u) ** .7 * (1 - v * v) ** .7
            stone(((x0 + x1) / 2 + u * 13, (y0 + y1) / 2 + v * 6.6, 5 + 10 * h), 1.8 + 1.5 * r.random(), yel, .9, i)


UNIT = dict(ammo_roman=1.0, ammo_egypt=1.04, ammo_amazon=1.1, vine_roman=1.0, barley_egypt=1.0, sulfur_roman=1.04, sulfur_egypt=1.0)

if __name__ == "__main__":
    args = sys.argv[sys.argv.index("--") + 1:]
    out, who, what = args[:3]
    times, samples = int(args[3]) if len(args) > 3 else 4, int(args[4]) if len(args) > 4 else 40
    reset()
    paints()
    STATE["frame"] = what == "frame"
    globals()[who]()
    print("built", len(bpy.context.scene.objects))
    finish(out, f"{who}-{what}", times, samples, UNIT[who], (220, 200), (108, 156))
