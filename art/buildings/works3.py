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
        [(150, 93, 4), (218, 155, 18), (252, 208, 62)], [(132, 79, 4), (200, 135, 16), (240, 187, 50)]))]
    orange = material("orange", [(112, 60, 4), (184, 110, 18), (234, 156, 44)], (.6, .6, .1), detail=5, bump=.6)
    trim = material("trim", [(172, 106, 4), (238, 172, 22), (255, 218, 78)], (.5, .5, .5), detail=5, bump=.4)
    return (gold, pale, foot, orange), trim, teeth


def rome():
    """walls, tiles, ridge, bricks, slate, red boards."""
    walls = [material(f"rubble{i}", c, (.9, .9, .9), detail=7, bump=.7, contrast=(.22, .78)) for i, c in enumerate((
        [(70, 66, 50), (140, 134, 108), (214, 206, 178)], [(54, 54, 42), (112, 110, 90), (180, 176, 150)], [(96, 82, 60), (172, 152, 120), (238, 222, 190)]))]
    clay = straw_colors("clay", [(70, 14, 0), (130, 32, 2), (196, 54, 6), (250, 96, 24)], (.5, .5, .5), .8, 3)
    ridge = material("ridge", [(84, 22, 0), (152, 42, 6), (212, 70, 18)], (.4, .4, .4), bump=.4)
    brick = [material(f"brick{i}", c, (.6, .6, .6), detail=5, bump=.5) for i, c in enumerate((
        [(92, 24, 10), (168, 62, 34), (228, 124, 88)], [(70, 18, 8), (132, 44, 24), (196, 92, 60)]))]
    slate = material("slate", [(34, 50, 76), (78, 108, 142), (150, 178, 206)], (.5, .5, .5), detail=5, bump=.4)
    red = material("reddoor", [(70, 0, 2), (132, 4, 8), (178, 16, 16)], (.7, .7, .06), detail=4, bump=.5)
    return walls, clay, ridge, brick, slate, red


def greystone():
    """Grey-white blocks with a few warm ones, as the houses of the Romans have them."""
    return [material(f"greystone{i}", c, (.9, .9, .9), detail=7, bump=.6) for i, c in enumerate((
        [(74, 76, 70), (152, 154, 142), (232, 232, 218)], [(56, 58, 54), (118, 120, 110), (192, 194, 180)], [(92, 84, 68), (176, 166, 140), (246, 238, 214)]))]


def goldwood():
    """The orange timber of their houses."""
    return material("goldwood", [(104, 50, 6), (190, 108, 22), (246, 172, 66)], (.6, .6, .1), detail=5, bump=.5)


def trim():
    """Their timber where it frames a house: less orange, darker."""
    return material("trim", [(74, 32, 4), (154, 78, 16), (214, 128, 40)], (.6, .6, .1), detail=5, bump=.5)


def yellow():
    return material("sulfur", [(104, 88, 2), (196, 176, 16), (240, 228, 58), (255, 252, 176)], (.4, .4, .4), detail=7, rough=.9, bump=.8, contrast=(.26, .72))


def straw():
    return [material(f"reed{i}", c, (.6, .6, .06), detail=4, bump=.5) for i, c in enumerate((
        [(140, 88, 0), (222, 172, 8), (255, 226, 60)], [(120, 70, 0), (196, 142, 6), (244, 200, 40)]))]


def boarded_door(x0, x1, high, mat, wood, y=-1.0, posts_=True):
    """A door of boards in the right wall between two posts."""
    boards(((x0, y, 0), (x1, y, 0), (x1, y, high), (x0, y, high)), 4, mat, 1.2)
    if posts_:
        for x in (x0 - 1.4, x1 + 1.4):
            upright((x, y - 1.2, 0), (x, y - 1.2, high + 1), 3.2, wood)
        beam((x0 - 4, y - 1.6, high + 1.6), (x1 + 4, y - 1.6, high + 1.6), 3.4, wood)


# ---- makers of ammunition ---------------------------------------------------------------------------------------------

def ammo_roman():
    """Round stones for the catapult: a mason's house of stone with red tiles; the balls lie in a heap before it, a catapult
    stands beside the door."""
    walls, clay, ridge, brick, slate, red = rome()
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
        upright((x, -.6, 0), (x, -.6, H), 3.2, M["beam"])
    upright((-1, D + 1, 0), (-1, D + 1, H), 3.2, M["beam"])
    chimney((W / 2 + 9, D * .68, H + R - 12), 20, brick, slate)
    planks((10, -26, 0), M["plank"], 4)
    # the balls: a heap on slabs between timbers, one that comes out of its block
    balls = material("ballstone", [(84, 84, 76), (156, 156, 142), (236, 234, 216)], (.16, .16, .16), detail=5, bump=.6, contrast=(.2, .8))
    pave(-37, 9, -5, 47, greystone())
    for p, q in (((-38, 7), (-38, 49)), ((-4, 7), (-4, 49)), ((-40, 7), (-2, 7))):
        beam((*p, 2.4), (*q, 2.4), 4.4, M["beam"])
    heap((-21, 28), 1.6, 12.0, 5.5, balls)
    catapult((53, -17), balls, [M["plank"], M["beam"]], walls, trim())
    freshly((-21, -7), balls, 0)


def pave(x0, y0, x1, y1, mats, size=8.0):
    """Flat slabs on the ground."""
    nx, ny = round((x1 - x0) / size), round((y1 - y0) / size)
    for i in range(nx):
        for j in range(ny):
            if few(.4):
                box((x0 + (i + .5) * (x1 - x0) / nx, y0 + (j + .5) * (y1 - y0) / ny, 0), (size - .7, size - .7, 1.6), mats[(i * 2 + j) % len(mats)], wear=.6)


def heap(at, z, step, r_, mat, rows=3):
    """Stone balls laid in a pyramid."""
    r = random.Random(4)
    for k in range(rows if not framed() else 0):
        for i in range(rows - k):
            for j in range(rows - k):
                m = (rows - k - 1) / 2
                hewn((at[0] + (i - m) * step, at[1] + (j - m) * step, z + r_ + k * step * .69), r_ + r.random(), mat, 7 * i + 3 * j + 31 * k)


def catapult(at, ball, wood, weight, rim):
    """A frame on the ground, the arm drawn up, a ball in its cup, a box of stones as its weight."""
    if framed():
        return
    x, y = at
    for v in (8, -8):
        beam((x - 15, y + v, 3), (x + 15, y + v, 3), 5.6, wood[0])
        beam((x - 10, y + v, 4), (x, y + v, 25), 4.6, wood[1])
        beam((x + 10, y + v, 4), (x, y + v, 25), 4.6, wood[1])
    for u in (-14, 14):
        beam((x + u, y + 11, 3), (x + u, y - 11, 3), 5, wood[1])
    stick((x, y + 12, 25), (x, y - 12, 25), 2.6, M["beam"], cut=M["cut"])
    f, t = Vector((x + 8, y, 14)), Vector((x - 16, y, 45))
    beam(f, t, 5.4, wood[0])
    box((x + 9, y, 5), (10, 10, 11), weight[0] if isinstance(weight, (list, tuple)) else weight, .1, .2, 1)
    lathe(t + Vector((-1, 0, -2)), [(1, 0), (5, 1.4), (6.6, 4), (6.8, 6), (5, 5), (.2, 4.6)], M["beam"], 18, .5)
    hoop((t.x - 1, t.y), 6.8, t.z + 1.6, .8, rim, 18)
    hewn(t + Vector((-1, 0, 4.4)), 5.6, ball, 77)
    for k in (.5, .62, .74):
        p = f.lerp(t, k)
        for h in (-1, 0, 1):
            hoop((p.x, p.y), 3.6, p.z + h, .8, M["rope"], 10)


def freshly(at, ball, seed):
    """A ball that comes out of its block, mallet and chips."""
    if framed():
        return
    r = random.Random(seed)
    pale_ = material("freshstone", [(120, 112, 90), (212, 200, 168), (255, 250, 224)], (.3, .3, .3), detail=5, bump=.6)
    x, y = at
    box((x, y, 0), (15, 15, 8), pale_, .5, 0, 1.6)
    hewn((x, y, 8.6), 6.6, ball, 95)
    p = Vector((x + 12, y - 9, 1.6))
    stick(p, p + Vector((11, 5, 1.4)), 1.3, M["plank"], n=7)
    stick(p + Vector((9, 0, 2)), p + Vector((12.4, 8, 2.4)), 3, M["cut"], 3, .04, 12)
    for i in range(12):
        stone((x - 9 + r.random() * 24, y - 14 + r.random() * 9, .5), 1 + 1.1 * r.random(), pale_, .7, i)


def ballista(at, wood, ash, fletch, iron, rim):
    """A great crossbow on a stand of beams, drawn, with a bolt in its groove; it looks to the left."""
    if framed():
        return
    x, y = at
    for u in (-13, 13):
        beam((x + u, y - 13, 3), (x + u, y + 13, 3), 5, wood[1])
    beam((x - 17, y, 3), (x + 17, y, 3), 5.6, wood[0])
    for u in (-11, 11):
        beam((x + u, y, 4), (x + u * .25, y, 23), 4.8, wood[1])
        for v in (-10, 10):
            beam((x + u, y + v, 4), (x + u * .5, y, 19), 3.4, wood[1])
    tail, nose = Vector((x + 20, y, 22)), Vector((x - 21, y, 31))
    d = (nose - tail).normalized()
    beam(tail, nose, 5.6, wood[0])
    up = Vector((d.z, 0, -d.x)) if d.x < 0 else Vector((-d.z, 0, d.x))
    head = nose - d * 5 + up * 1
    # two bundles of rope in frames of wood, an arm out of each, the string back to the lock
    ends = []
    for v in (-1, 1):
        q = head + Vector((0, v * 6.4, 0))
        stick(q - up * 6, q + up * 8, 3.0, M["rope"], n=12)
        for h in (-7, 8):
            box(q + up * h - Vector((0, 0, 1.4)), (8.4, 8.4, 3), rim, 0, 0, .2)
        a, b = q + up * 1, q + Vector((9, v * 17, 2))
        stick(a, b, 2.2, wood[0], 1.4, n=9)
        ends.append(b)
    lock = tail + d * 11 + up * 4
    for b in ends:
        stick(b, lock, .7, M["rope"], n=5)
    box(lock - Vector((0, 0, 2)), (5, 5, 4), iron, 0, 0, .2)
    bolt(lock - d * 2, nose + d * 9 + up * 4, ash, fletch, 1.6, 10, 3.2, 9)
    # the winch behind
    stick(tail + d * 3 + Vector((0, -8, 1)), tail + d * 3 + Vector((0, 8, 1)), 1.7, M["beam"], cut=M["cut"])
    for v in (-8, 8):
        for w in (0, math.pi / 2):
            c = tail + d * 3 + Vector((0, v, 1))
            e = Vector((math.cos(w + .5), 0, math.sin(w + .5))) * 6
            stick(c - e, c + e, .9, M["plank"], n=6)


def teals():
    return [material(f"teal{i}", c, (.6, .6, .6), detail=4, bump=.3) for i, c in enumerate((
        [(0, 60, 66), (14, 118, 122), (60, 170, 160)], [(170, 96, 4), (234, 158, 20), (255, 208, 70)], [(8, 50, 96), (20, 92, 150), (60, 140, 190)]))]


def crown(x0, y0, x1, y1, z, trim, bands, floor, beams=3, wood=None, step=8.0, pitch=3.0, grid=False):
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
    if framed():
        # the lower moulding lies, two corners of the upper one stand on it, beams wait for the floor
        for p, q in (((x0, y0), (x1, y0)), ((x0, y0), (x0, y1)), ((x1, y0), (x1, y1)), ((x0, y1), (x1, y1))):
            beam((*p, z + 1.3), (*q, z + 1.3), 3.4, trim)
        for x, y in ((x0 - .6, y0 - .6), (x1 + .6, y0 - .6), (x0 - .6, y1 + .6)):
            box((x, y, z + 2.6), (5, 5, 5), trim, wear=.3)
        for i in range(4):
            k = (i + .5) / 4
            beam((x0, y0 + (y1 - y0) * k, z + 3.4), (x1, y0 + (y1 - y0) * k, z + 3.4), 2.6, wood or M["brown"])
        return
    ring(z, .6, 2.6, 3.4, [trim])
    ring(z + 2.6, 2.0, 6.4, 3.4, bands, pitch)
    ring(z + 9.0, 2.0, 2.2, 4.2, [trim])
    ring(z + 11.2, 1.8, 3.4, 4.0, [trim], step, step * .46)
    for x, y in ((x0 - 1.8, y0 - 1.8), (x1 + 1.8, y0 - 1.8), (x0 - 1.8, y1 + 1.8), (x1 + 1.8, y1 + 1.8)):
        if few(.5):
            box((x, y, z + 11), (5.4, 5.4, 6.6), trim, wear=.3)
    mesh("roof", [(x0, y0, z + 8), (x1, y0, z + 8), (x1, y1, z + 8), (x0, y1, z + 8)], [(0, 1, 2, 3)], floor)
    for i in range(beams):
        k = (i + .5) / beams
        if few(.6):
            beam((x0 + 1, y0 + (y1 - y0) * k, z + 9), (x1 - 1, y0 + (y1 - y0) * k, z + 9), 2.4, wood or M["brown"])
        if few(.6) and grid:
            beam((x0 + (x1 - x0) * k, y0 + 1, z + 10.6), (x0 + (x1 - x0) * k, y1 - 1, z + 10.6), 2.2, wood or M["brown"])


def gate(at, out, wide, high, mats, trim, reach=15.0, lean=2.0, cheeks=None, slats=5, paint=None, hood=True):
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
        f, t = P(a, reach, 0), P(a, 1.6 - lean, high + 3)
        n = (9 if len(paint) < 3 else 15) if paint and not framed() else 1
        for i in range(n):
            beam(f.lerp(t, i / n), f.lerp(t, (i + 1) / n), 5.2 if paint and i % 2 else 4.8, paint[i % len(paint)] if n > 1 else trim)
    boards((P(-w, reach, .6), P(w, reach, .6), P(w, 0, .6), P(-w, 0, .6)), max(3, round(wide / 4)), M["brown"], 1, gap=.05)
    n = max(3, round((wide + 8) / slats))
    for i in range(n):
        if hood and few(.4):
            a0, a1 = -w - 4 + (wide + 8) * i / n, -w - 4 + (wide + 8) * (i + 1) / n - .5
            c = [P(a0, 5.6, high + 1), P(a1, 5.6, high + 1), P(a1, -lean, high + 8), P(a0, -lean, high + 8)]
            mesh("slat", c + [v - Vector((0, 0, 1.8)) for v in c], [(0, 1, 2, 3), (4, 5, 1, 0), (5, 6, 2, 1), (7, 4, 0, 3)], [trim, mats[0][0]][i % 2])
    beam(P(-w - 5, 5.4 if hood else 2.2 - lean, high + (.2 if hood else 4)), P(w + 5, 5.4 if hood else 2.2 - lean, high + (.2 if hood else 4)), 3.4 if hood else 5, trim)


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
    crown(a + 2, b + 2, a + w - 2, b + w - 2, z + high, trim, bands, floor or mats[2], 4, step=7.4, grid=True)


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


def hewn(at, r, mat, seed):
    """A ball of stone as the mallet leaves it: nearly round, with flat places."""
    if not stage.BALL:
        stone((0, 0, -500), 1, M["rock"])
    q = random.Random(seed)
    cuts = [(Vector((q.gauss(0, 1), q.gauss(0, 1), q.gauss(0, 1))).normalized(), .84 + .1 * q.random()) for _ in range(16)]
    v = []
    for p in stage.BALL["v"]:
        d = p.normalized()
        k = min([1] + [c / max(d.dot(n), .01) for n, c in cuts if d.dot(n) > .3])
        v.append(Vector(at) + d * r * k)
    return stage.mesh("ball", v, stage.BALL["f"], mat)


def ammo_egypt():
    """Bolts for the ballista: a stepped house of golden blocks, a walled yard full of bolts beside it, a ballista that tries them."""
    mats, trim, teeth = egypt()
    pale = material("ash", [(150, 96, 30), (222, 166, 76), (255, 218, 136)], (.7, .7, .06), detail=4, bump=.4)
    crimson = material("crimson", [(120, 4, 4), (204, 20, 14), (244, 70, 44)], (.5, .5, .5))
    teal = teals()
    bands = [teal[0], trim, teal[2], trim]
    W, D, H, I = 54, 54, 32, 6
    skeleton(3, 3, W - 3, D - 3, (H - 1,), 4, M["beam"], I)
    planks((8, -30, 0), M["plank"], 4)
    walls_(W, D, H, I, mats, trim, (1, 12, 36, 28))
    crown(I, I, W - I, D - I, H, trim, bands, mats[2], 5)
    turret((W / 2 + 3, D / 2 + 3, H + 8), 28, 13, mats, trim, bands)
    gate((24, 1.6, 0), (0, -1), 22, 27, mats, trim, 17, paint=[trim, teal[2]])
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
    # the bolts on two timbers, crosswise in three rows
    for y in (9, 30):
        beam((-35, y, 10.4), (-4, y, 10.4), 3.6, M["beam"])
    for k, n in enumerate((5, 4, 3)):
        for i in range(n):
            x, j = -19.5 + (i - (n - 1) / 2) * 5.8, rnd.random() * 3
            bolt((x, 40 - j, 14 + k * 4.6), (x, -6 - j, 14 + k * 4.6), pale, crimson, 1.6, 11, 3.4, 10)
    ballista((52, -21), [M["plank"], M["beam"]], pale, crimson, M["iron"], trim)


def footing():
    """The brown stone below their houses."""
    return material("slab", [(56, 34, 14), (104, 70, 32), (156, 112, 60)], (.12, .12, .3), detail=6, bump=.5, contrast=(.2, .8))


def walls_(W, D, H, I, mats, trim, door=None, fans=1.5, big=(6.6, 12), foot=None, gap=.055):
    """The plinth and the leaning walls of an Egyptian house. `door`: (wall, from, to, height)."""
    if foot:
        # one course of loose heavy stones all round
        for (a, b), (c, d) in (((-7, -4), (W + 7, -4)), ((-4, -1), (-4, D + 7)), ((W + 4, -1), (W + 4, D + 7)), ((-1, D + 4), (W + 1, D + 4))):
            L, at = max(c - a, d - b), 0
            while at < L - 2 and not (framed() and at > L * .7):
                e = min(6.5 + 5 * rnd.random(), L - at)
                e = L - at if L - at - e < 3 else e
                along = c - a > d - b
                if not (door and b == -4 and along and door[1] - 6 < a + at + e / 2 < door[2] + 1):
                    box((a + at + e / 2, b, 0) if along else (a, b + at + e / 2, 0), (e - .7, 8, 5 + rnd.random()) if along else (8, e - .7, 5 + rnd.random()), foot, wear=1.2)
                at += e
        box((W / 2, D / 2, 0), (W + 2, D + 2, 4), footing(), wear=.4)
    else:
        for q, h, z in ((8, 2.6, 0), (5.4, 2.6, 2.4)):
            box((W / 2, D / 2, z), (W + 2 * q, D + 2 * q, h), footing(), wear=1.6)
    for w in shaft(-1.6, -1.6, W + 1.6, D + 1.6, 3, 7.4):
        blocks(w, mats[2], 4.4, 9, 2.6, even=.5, gap=.06)
    for k, w in enumerate(shaft(0, 0, W, D, 0, H, I)):
        back(w, mats[3])
        hole = door and door[0] == k
        blocks(w, mats[0], *big, 1.8, even=.6, gap=.09 if foot else gap, skip=(lambda s, t: door[1] < s + I * t / H < door[2] and t < door[3]) if hole else None)
    # a corner of golden knots, a golden course round the foot, painted fans on it
    lean = lambda z: I * z / H
    z = 7.0
    n = 0
    while z < H - 3:
        for x, y in ((lean(z), lean(z)), (W - lean(z), lean(z)), (lean(z), D - lean(z))):
            if few(.6) and not (framed() and z > 17):
                box((x, y, z), (5.8, 5.8, 3.4) if n % 2 else (4.4, 4.4, 2.6), [mats[3], trim][n % 2], wear=.9)
        z += 3.3 if n % 2 else 2.5
        n += 1
    if framed():
        return
    c = 13.5
    e = lean(c) - ((fans or 2.4) - .1)
    a, b = (door[1] - 3, door[2] + 3) if door and door[0] == 1 else (W / 2, W / 2)
    beam((e, e, c), (e, D - e, c), 2.6, trim)
    beam((e, e, c), (a, e, c), 2.6, trim)
    beam((b, e, c), (W - e, e, c), 2.6, trim)
    if not fans:
        return
    paint = [teals()[0], material("ivory", [(196, 180, 140), (250, 242, 214)], (.6, .6, .6), bump=.1), teals()[2]]
    walls = ((lambda u, z: Vector((lean(z) - fans, u, z)), (9, D - 9)), (lambda u, z: Vector((u, lean(z) - fans, z)), (W - 7, *((7,) if a > 14 else ()))))
    for at, spots in walls:
        for u in spots:
            for k in range(-2, 3):
                f, t = k * .34, 12.5 - abs(k)
                d = (math.sin(f), math.cos(f))
                g = lambda along, side: at(u + 1.1 * k + d[0] * along + d[1] * side, c + 1 + d[1] * along - d[0] * side)
                mesh("blade", [g(0, 0), g(t * .6, 1.25), g(t, 0), g(t * .6, -1.25)], [(0, 1, 2, 3)], paint[abs(k) % 3])


def ammo_amazon():
    """Discs for the gong: a vaulted foundry with a roof of steel plates; the big gong hangs between two horns, the discs lie in piles."""
    tan = [material(f"tan{i}", c, (.6, .6, .6), detail=6, bump=.6) for i, c in enumerate((
        [(120, 72, 20), (200, 138, 52), (250, 204, 116)], [(96, 54, 12), (166, 108, 36), (226, 168, 82)]))]
    maroon = material("maroon", [(46, 14, 18), (104, 40, 40), (166, 78, 62)], (.6, .6, .06), detail=5, bump=.5)
    red = material("redrib", [(110, 6, 6), (190, 24, 18), (246, 92, 66)], (.6, .6, .1), detail=4, bump=.3)
    horn = material("horn", [(48, 66, 92), (112, 142, 176), (204, 222, 240)], (.4, .4, .1), detail=5, rough=.5, bump=.3)
    gold = shine("gold", [(196, 120, 0), (255, 200, 24), (255, 246, 150)], .34, .35)
    wood = material("bentwood", [(70, 26, 6), (150, 72, 20), (226, 132, 52)], (.6, .6, .1), detail=5, bump=.4)
    slate = straw_colors("slate", [(6, 34, 16), (16, 84, 40), (44, 140, 64), (150, 214, 130)], (.5, .5, .5), .85, 3)
    chalk = material("chalk", [(120, 120, 124), (194, 196, 200), (250, 250, 250)], (.5, .5, .5), detail=5, bump=.4)
    W, D, H, R = 48, 58, 30, 25
    hole = (13, 33)
    for n, w in enumerate(shaft(0, 0, W, D, 0, H)):
        back(w)
        blocks(w, tan, 3.8, 6.4, 1.8, even=.6, gap=.08, skip=(lambda s, z: hole[0] < s < hole[1] and z < 26) if n == 1 else None)
        if n < 2:
            blocks([w[0], w[1], Vector(w[1]) + Vector((0, 0, 10)), Vector(w[0]) + Vector((0, 0, 10))], chalk, 5, 7.5, 3.4, even=.5, gap=.06, skip=(lambda s, z: hole[0] - 1 < s < hole[1] + 1) if n == 1 else None)
    skeleton(1, 1, W - 1, D - 1, (H - 1,), 3.2, maroon)
    planks((12, -28, 0), M["plank"], 4)
    at = vaulted(0, -2, W, D + 4, H, R, 16, 17, slate, tall=1.5)
    # ribs of wood with a lining of gold; rivets
    for y in (-3, D * .36, D * .7, D + 3):
        arch(at, y, 2.2, 2.7, wood)
        if 0 < y < D:
            arch(at, y - 3, .6, 1.2, maroon)
            arch(at, y + 3, .6, 1.2, maroon)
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
    m = 23
    P = lambda a, y, k=0: Vector((m - (13 + k) * math.cos(a), y, (31 + k) * math.sin(a) ** .6))
    mesh("inside", [(hole[0], .4, 0), (hole[1], .4, 0), (hole[1], .4, 26), (hole[0], .4, 26)], [(0, 1, 2, 3)], M["dark"])
    for y, w, q in ((-1.6, 1.8, maroon), (-6.5, 1.5, wood), (-12, 2.7, red), (-14.4, 1.4, gold)):
        curve([P(math.pi * i / 12, y) for i in range(13)], w, q, 9)
    for i in range(10 if few(.3) else 0):
        a0, a1 = math.pi * (.08 + .84 * i / 10), math.pi * (.08 + .84 * (i + 1) / 10)
        mesh("board", [P(a0, 0, -.5), P(a0, -12, -.5), P(a1, -12, -.5), P(a1, 0, -.5)], [(0, 1, 2, 3)], maroon if i % 2 else M["beam"])
    bronze = shine("bronze", [(110, 44, 6), (196, 112, 30), (250, 196, 96)], .4, .3)
    # a knob on the front of the ridge, plates of steel over the front of the roof
    if not framed():
        lathe((W / 2, -4, H + R - 1), fine([(3, 0), (4.4, 3), (2, 5.6), (3.6, 9), (.2, 15)]), gold, 16)
        for y, m in ((D * .36, wood), (D * .7, wood), (D + 3, wood)):
            curve([(W / 2 - 5, y, H + R), (W / 2 - 1, y - 1, H + R + 4), (W / 2 + 1, y - 3, H + R + 9), (W / 2, y - 6, H + R + 13)], 2.4, m, 8, .02, .3)
    # the gong hangs before the house between two tall posts with horned tips
    g = Vector((-25, 27, 28))
    look, side = Vector((-1, -.5, .3)), Vector((-.34, .94, 0))
    for m in (-1, 1):
        q = [g + side * m * u + Vector((0, 0, w)) for u, w in ((20, -28), (23.4, -14), (23.6, 4), (22.4, 20), (25, 29), (31, 35))]
        curve(q, 3.2, wood, 10, .05, .7)
        if not framed():
            for t, r_ in ((1, 3.9), (3, 3.3)):
                stick(q[t] - Vector((0, 0, 1.7)), q[t] + Vector((0, 0, 1.7)), r_, horn, n=10)
            egg_ = q[4]
            stick(egg_ - Vector((0, 0, 1)), egg_ + Vector((0, 0, 1)), 2.6, gold, n=10)
        beam(q[0] + Vector((-9, 0, 1)), q[0] + Vector((9, 0, 1)), 4, maroon)
    beam(g + side * -23 + Vector((0, 0, 21)), g + side * 23 + Vector((0, 0, 21)), 4.4, maroon)
    disc(g, look, 17.6, gold, None)
    if not framed():
        for m in (-1, 1):
            stick(g + side * m * 8 + Vector((0, 0, 14)), g + side * m * 10 + Vector((0, 0, 23)), 1.1, M["rope"], n=5)
        n = look.normalized()
        u = Vector((-n.y, n.x, 0)).normalized()
        v = n.cross(u)
        curve([g + (u * math.cos(t) + v * math.sin(t)) * 17.6 for t in [2 * math.pi * i / 32 for i in range(33)]], 1.5, gold, 7, 0)
        disc(g + n * 1.4, look, 12.6, bronze, None, False)
        disc(g + n * 2.2, look, 6, gold, gold)
        t = g + side * -27 + Vector((-9, -1, -26))
        stick(t, t + Vector((7, 2, 25)), 1.3, wood, n=7)
        stick(t + Vector((5.4, -2.4, 24)), t + Vector((8.6, 6.4, 27)), 4, red, 4, .04, 12)
    # one in the making on a block of stone, the hammer on it
    if not framed():
        for w in shaft(-13, -26, 9, -6, 0, 9):
            back(w)
            blocks(w, chalk, 4.6, 8, 2, even=.5, gap=.07)
        mesh("top", [(-13, -26, 9), (9, -26, 9), (9, -6, 9), (-13, -6, 9)], [(0, 1, 2, 3)], chalk)
        disc((-2, -16, 11), (-.1, -.08, 1), 12, bronze, gold, thick=2)
        h_ = Vector((3, -11, 19))
        beam((8, -32, 6), h_, 2.6, wood)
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
        cap = [material(f"shingle{i}", v, (.5, .5, .5), detail=6, bump=.6, contrast=(.25, .75)) for i, v in enumerate((
            [(10, 44, 20), (30, 100, 48), (110, 180, 100)], [(6, 32, 14), (20, 76, 36), (76, 146, 78)]))]
        rows = 5
        for k in range(rows):
            r0, r1 = 19.4 - 3.1 * k, 15.6 - 3.1 * k
            for i in range(26 - 4 * k):
                t0, t1 = (2 * math.pi * (i + e + .5 * (k % 2)) / (26 - 4 * k) for e in (.03, .97))
                z = 42 + 3.9 * k
                mesh("shingle", [(c[0] + r * math.cos(t), c[1] + r * math.sin(t), z + h) for r, t, h in ((r0, t0, 0), (r0, t1, 0), (r1, t1, 5.4), (r1, t0, 5.4))], [(0, 1, 2, 3)], cap[(i * 5 + k) % 3 > 1])
        lathe((*c, 42), [(18.8, -1), (12, 8), (5, 18), (.2, 19)], M["dark"], 24, 0)
        for i in range(8):
            t = 2 * math.pi * (i + .3) / 8
            curve([(c[0] + r * math.cos(t), c[1] + r * math.sin(t), z) for r, z in ((21.6, 41.4), (19.6, 43), (12.6, 51.6), (5.4, 61))], 1.5, wood if i % 2 else maroon, 7, 0)
        lathe((*c, 59), [(6.4, 0), (5.2, 1), (4.8, 12), (6.6, 12.6), (6.6, 16), (4.8, 16.2), (4.2, 10), (.2, 10)], bronze, 18, .2)
        for z in (3, 9):
            hoop(c, 5.6, 59 + z, .9, horn, 16)


# ---- growers ----------------------------------------------------------------------------------------------------------

def green():
    return [material(f"vine{i}", c, (.5, .5, .5), detail=3, bump=.3) for i, c in enumerate((
        [(12, 46, 4), (42, 102, 12), (98, 164, 34)], [(6, 34, 6), (24, 76, 12), (66, 130, 30)], [(48, 62, 6), (100, 124, 18), (164, 184, 52)]))]


def purple():
    return material("grape", [(34, 6, 40), (88, 24, 88), (168, 84, 156)], (.8, .8, .8), rough=.4, bump=.1)


def vine_roman():
    """The vintner's cottage: grapes hang from a trellis before it, a tub is full of them."""
    walls, clay, ridge, brick, slate, red = rome()
    glass = material("pane", [(20, 34, 110), (50, 80, 190), (150, 180, 250)], (.3, .3, .3), rough=.3, bump=.1)
    pale = [material(f"ashlar{i}", c, (.9, .9, .9), detail=7, bump=.5) for i, c in enumerate((
        [(78, 82, 68), (146, 152, 128), (214, 218, 194)], [(62, 66, 54), (122, 128, 106), (188, 194, 168)], [(90, 86, 68), (164, 160, 132), (228, 222, 194)]))]
    hoops = material("hoops", [(26, 28, 34), (62, 66, 78), (132, 138, 152)], (.4, .4, .4), detail=4, rough=.5, bump=.2)
    white = material("arch", [(98, 94, 78), (176, 170, 146), (234, 228, 204)], (.9, .9, .9), detail=7, bump=.6)
    red = material("reddoor2", [(104, 0, 2), (176, 6, 12), (224, 30, 28)], (.7, .7, .06), detail=4, bump=.5)
    W, D, H, R = 42, 56, 48, 18
    a, b = gabled(0, 0, W, D, H, R, pale, clay, ridge, "y", 6, 5.4, 7, 12, 11, gap=.16, high=5, long=9, skip=lambda n, s, z: n == 1 and 7 < s < 29 and z < 28)
    wood = trim()
    for x, y in ((-.6, -.6), (W + .6, -.6), (-.6, D + .6)):
        quoins(x, y, H, white, 0, 6.6, 5)
    beam((-1.8, -3, H - 2), (-1.8, D + 3, H - 2), 3.4, wood)
    beam((-3, -1.8, H - 7), (W + 3, -1.8, H - 7), 3.4, wood)
    beam((W / 2, -2, H + 9), (W / 2, -2, H + R - 2), 3, wood)
    for k in (-1, 1):
        beam((W / 2 + k * 17, -2, H - 1), (W / 2 + k * 2, -2, H + 14), 3, wood)
    window((-.6, 12, 17), 0, 11, 17, wood, glass, 2, True)
    window((W / 2 - 5, -.6, H - 4), 1, 10, 12, wood, glass, 2, True)
    # a ridge of golden timber
    stick(a + Vector((0, 0, 2)), b + Vector((0, 0, 2)), 1.8, wood, 1.8, .1)
    chimney((W / 2 + 9, D * .74, H + R - 11), 21, pale, slate, 11, 13, 2)
    planks((9, -30, 0), M["plank"], 4)
    # the cellar's door in a porch of stones that stands out from the wall
    m, r, foot, deep = 18, 13, 15, 13
    if not framed():
        n = 14
        for i in range(n):
            x0, x1 = (m - 10.6 + 21.2 * (i + e) / n for e in (0, 1))
            q = foot + math.sqrt(max(0, 10.9 ** 2 - ((x0 + x1) / 2 - m) ** 2))
            boards(((x0, 4 - deep, 0), (x1, 4 - deep, 0), (x1, 4 - deep, q), (x0, 4 - deep, q)), 1, red, 1.4)
    for k in range(2):
        y, d = -1.2 - deep * (k + .5) / 2, deep / 2 - .3
        for i in range(13):
            t = math.pi * i / 12
            if not framed() or min(i, 12 - i) < 3 - k:
                o = box((m - r * math.cos(t), y, foot + r * math.sin(t) - 2.4), (4.6, d, 4.8), [white, pale[2]][(i + k) % 2], wear=.4)
                o.rotation_euler = (0, t - math.pi / 2, 0)
        for x in (m - r, m + r):
            for z in range(3):
                box((x, y, z * 5), (5.6 if (z + k) % 2 else 5, d, 4.8), [white, pale[2]][(z + k) % 2], wear=.4)
    for z in (6, 16) if not framed() else ():
        beam((m - 9.8, 2.4 - deep, z), (m + 9.8, 2.4 - deep, z), 1.6, M["iron"])
    # a big barrel that lies on its cradle by the wall
    if not framed():
        c, r = Vector((41, -11.4, 8.8)), 7.6
        for i in range(14):
            t0, t1 = 2 * math.pi * i / 14, 2 * math.pi * (i + .92) / 14
            v = [c + Vector((q * math.cos(t), y, q * math.sin(t))) for y, q in ((-9, r * .84), (-4.5, r * .97), (0, r), (4.5, r * .97), (9, r * .84)) for t in (t0, t1)]
            mesh("stave", v, [(2 * k, 2 * k + 1, 2 * k + 3, 2 * k + 2) for k in range(4)], [M["plank"], M["brown"], M["beam"]][i % 3])
        disc(c + Vector((0, -8.2, 0)), (0, -1, 0), r * .82, M["plank"], boss=False)
        for y in (-7.8, -3.4, 3.4, 7.8):
            q = r * (.88 if abs(y) > 7 else .985) + .5
            curve([c + Vector((q * math.cos(t), y, q * math.sin(t))) for t in [2 * math.pi * k / 24 for k in range(25)]], .9, hoops, 6, 0)
        for y in (-5, 5):
            beam(c + Vector((-7, y, -7.4)), c + Vector((7, y, -7.4)), 2.4, M["beam"])
        stick(c + Vector((0, -8, -3)), c + Vector((0, -11.4, -3.4)), .9, M["beam"])
    # the trellis
    x0, y0, y1, h = -19, D * .62, D + 9, 21
    for y in (y0, (y0 + y1) / 2, y1):
        beam((x0, y, 0), (x0, y, h), 3.8, wood)
        beam((x0 - 6, y, h), (0, y, h + 3), 3.6, wood)
    for i in range(5):
        x = x0 + i * 4.8
        beam((x, y0 - 6, h + 2.6 + i * .6), (x, y1 + 5, h + 2.6 + i * .6), 2.4, [wood, M["cut"]][i % 2])
    leafy = [material(f"vineleaf{i}", c, (.3, .3, .3), detail=3, bump=.3) for i, c in enumerate((
        [(10, 32, 4), (40, 84, 14), (92, 142, 36)], [(6, 24, 4), (26, 62, 12), (66, 112, 28)]))]
    grape = material("darkgrape", [(34, 6, 44), (94, 34, 104), (178, 108, 178)], (.8, .8, .8), rough=.4, bump=.1)

    def roof():
        while True:
            x, y = x0 - 3 + rnd.random() * 20, y0 - 4 + rnd.random() * (y1 - y0 + 8)
            if math.sin(x * .33 + 1) * math.sin(y * .3 + .4) > -.12:
                break
        return (x, y, h + 4 + (x - x0) * .11 + rnd.random() * 2.4), (0, 0, .4)

    def rim_():
        y = y0 - 4 + rnd.random() * (y1 - y0 + 8)
        return (x0 - 3 - rnd.random() * 1.6, y, h + 3 - rnd.random() * 5 * (1 + math.sin(y * .5))), (-.6, 0, 0)

    def end():
        x = x0 - 3 + rnd.random() * 18
        return (x, y0 - 4.4 - rnd.random() * 1.5, h + 4 - rnd.random() * 5), (0, -.6, 0)
    foliage(roof, 46, 3.8, leafy)
    foliage(rim_, 20, 3.2, leafy)
    foliage(end, 13, 3.2, leafy)
    for y in (y0, (y0 + y1) / 2, y1):
        curve([(x0 - 2, y + 1.6, 0), (x0 - 3, y - 1, 8), (x0 - 1.6, y + 2, 16), (x0 - 2, y, h + 2)], 1.5, M["brown"], 7, .2, 1)
    for i, w in ((0, 2.0), (3.4, 1.8), (6.8, 2.0)):
        grapes((x0 - 4.4, y0 - 1 + (y1 - y0 + 3) * i / 8, h + .5 - 2.8 * (int(i * 3) % 3)), grape, w)
    for i in (0, 1.4):
        grapes((x0 + 4 + i * 8, y0 - 6, h - .5 - 1.6 * (i > 1)), grape, 1.2)
    # tub and basket
    cask((-9, -6, 0), 7.4, 9.6, (M["plank"], M["beam"]), hoops, 13, 1.04, grape, .9)
    if not framed():
        for i in range(26):
            a, q = rnd.random() * 6.283, 6.0 * math.sqrt(rnd.random())
            stone((-9 + q * math.cos(a), -6 + q * math.sin(a), 9.6 + 2.4 * (1 - q / 7)), 1.7, grape, 1)
        foliage(lambda: ((-9 + rnd.random() * 8 - 4, -6 + rnd.random() * 8 - 4, 12.6), (0, 0, 1)), 5, 2.4, leafy)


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
    plot of barley beside it, sheaves by the way in."""
    mats, trim, teeth = egypt()
    clay_ = material("adobe", [(166, 96, 6), (214, 138, 18), (246, 186, 50)], (.3, .3, .3), detail=7, bump=.8, contrast=(.15, .85))
    plaster = material("plaster", [(112, 88, 64), (192, 160, 122), (244, 220, 184)], (.3, .3, .3), detail=7, bump=.6, contrast=(.22, .78))
    leafy = material("blade", [(26, 60, 4), (76, 130, 20), (168, 206, 70)], (.4, .4, .4), detail=4, bump=.3)
    ear = barley()
    red = reds()
    teal = teals()
    W, D, H, I = 44, 46, 26, 5
    skeleton(3, 3, W - 3, D - 3, (H - 1,), 4, M["beam"], I)
    planks((8, -28, 0), M["plank"], 4)
    walls_(W, D, H, I, mats, trim, (1, 9, 29, 22), fans=2.4)
    crown(I, I, W - I, D - I, H, trim, [teal[0], trim, teal[2], trim], plaster, 0)
    gate((19, 1.6, 0), (0, -1), 17, 21, mats, trim, 16)
    # the granaries
    for c, r0, r1, top, dome, m, seed in (((W + 14, 34), 28, 19, 56, 19, clay_, 1), ((14, D + 17), 21, 14, 44, 13, clay_, 2)):
        bricks(c, [(r0, 0), ((r0 + r1) / 2 + .8, top * .5), (r1, top)], mats[0], 8, 14, 3, gap=1.1, wear=1.1, skip=(lambda a, z, r1=r1, top=top: near(a, math.radians(236), .2) and top * .62 < z < top * .82))
        bricks(c, [(r0 + 2.6, 0), (r0 + 2, 4.4)], [mats[1], mats[2]], 4.4, 9, 3)
        band(c, r0 + 1.6, 4.2, 2.6, [red[1], red[0], red[1]], 84, 2)
        spokes(c, r0 + .6, 9, 13, M["plank"], 9, 2.1, only=lambda a: math.radians(170) < a < math.radians(360))
        spokes(c, r1 + 1.4, top - 7, 9, M["plank"], 4, 1.8, .4, only=lambda a: math.radians(180) < a < math.radians(360))
        if not framed():
            a = math.radians(236)
            q = (r0 + r1) / 2 - .6 - (r0 - r1) * .2
            mesh("hole", [(c[0] + (q + 1.6 - k * .06) * math.cos(a + w), c[1] + (q + 1.6 - k * .06) * math.sin(a + w), z) for w, z, k in ((-.18, top * .62, 0), (.18, top * .62, 0), (.18, top * .82, 9), (-.18, top * .82, 9))], [(0, 1, 2, 3)], M["dark"])
            lathe((*c, top + 4), fine([(r1 - .4, 0), (r1, dome * .24), (r1 * .86, dome * .58), (r1 * .5, dome * .9), (r1 * .2, dome * 1.08), (.2, dome * 1.24)]), m, 40, .9)
        if seed == 1:
            collar(c, r1 + .4, top - 2, red, trim, 60, 7, 4.6)
        else:
            collar(c, r1 + .2, top - 2, red, trim, 48, 6, 4)
    # the threshing floor
    sheaf((20, 20, H + 8), 19, ear, (-1.5, -1.5), 7.4, 74)
    # a plot of barley inside a kerb
    x0, x1, y0, y1 = -34, -4, 0, 44
    for w in shaft(x0, y0, x1, y1, 0, 5):
        blocks(w, [mats[2], mats[1]], 5, 8, 3, even=.5, gap=.06)
    ground_ = M["earth"]
    mesh("soil", [(x0 + 1, y0 + 1, 4), (x1, y0 + 1, 4), (x1, y1 - 1, 4), (x0 + 1, y1 - 1, 4)], [(0, 1, 2, 3)], ground_)
    if not framed():
        for i in range(4):
            for j in range(9):
                x, y = x0 + 5 + i * 7 + rnd.random(), y0 + 3.4 + j * 4.7 + rnd.random()
                ears((x, y, 4), 17 + rnd.random() * 2.4, [ear[0], ear[1], leafy], (-2.4 - rnd.random(), -1.6 + rnd.random() * .6), 1.1, 7)
                for k in range(3):
                    a = rnd.random() * 6.283
                    curve([(x, y, 4), (x + math.cos(a), y + math.sin(a), 9), (x + 3.4 * math.cos(a), y + 3.4 * math.sin(a), 11.5)], .9, leafy, 4, .02, .2)
    # sheaves beside the way in
    for x, y, q in ((W + 4, -15, 1.25),):
        sheaf((x, y, 0), 19 * q, ear, (.6, 2), 7.6, 70)


# ---- sulfur mines -----------------------------------------------------------------------------------------------------

def quoins(x, y, high, mat, z=0.0, big=7.4, tall=4.8):
    """Pale stones in turn at the corner of a house; in a frame they stand up to some height."""
    i = 0
    if framed():
        high = z + (high - z) * (.35 + .5 * rnd.random())
    while z < high - 2:
        h = min(tall, high - z)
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
    stones = [walls[2], white, walls[0], white]
    a, b = gabled(0, 0, W, D, H, R, stones, clay, ridge, "y", 6, 7, 9, 16, 21, skip=lambda n, s, z: n == 0 and 8 < s < 34 and z < 25)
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
    window((W * .5 - 8, -.6, 19), 1, 9, 12, M["plank"], material("pane", [(20, 34, 110), (50, 80, 190), (150, 180, 250)], (.3, .3, .3), rough=.3, bump=.1), 2, True)
    # the furnace behind it: a stout stack of bricks and stone, black at the top, yellow where the fumes come out
    c = (8, D + 15)
    bricks(c, [(15, 0), (13.4, 34)], brick, 3.6, 6, 3)
    if not framed():
        bricks(c, [(14.6, 34), (14.2, 38)], [white], 4, 7, 4)
        bricks(c, [(11, 38), (8.6, 66)], stones, 3.8, 6, 3)
        bricks(c, [(8.6, 66), (7.8, 78)], [material("sooty", [(18, 16, 14), (52, 46, 40), (104, 92, 78)], (.6, .6, .6), detail=6, bump=.6)], 3.6, 5.4, 2.6)
        bricks(c, [(10, 78), (9.8, 82)], brick, 4, 5, 3.4)
        for k in (-3.8, 3.8):
            box((c[0], c[1] + k, 80), (9.4, 7.2, 8), slate, wear=.3)
            box((c[0], c[1] + k, 88), (5.4, 3.6, .3), M["dark"], wear=0)
        for i in range(7):
            t = math.pi * (.9 + .75 * i / 7)
            stone((c[0] + 11.4 * math.cos(t), c[1] + 11.4 * math.sin(t), 38.6), 1.5, yel, .7, i)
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
    c = (W - 8, -15)
    bricks(c, [(13, 0), (12.4, 9)], brick, 3.2, 5, 2.6, filled=False)
    if not framed():
        bricks(c, [(13.4, 9), (13.2, 12)], [white, walls[2]], 3, 5.6, 3.6, filled=False)
    heap((*c, 8), 11, 13, yel, 150, 1.6, 7)
    for x, y in ((-31, 8), (-28, 40), (W + 9, -4)):
        heap((x, y, 0), 4.4, 3, yel, 20, 1.4, 5)
    # rock
    boulder((W + 10, D - 6, 9), (15, 16, 22), seed=3)
    boulder((W + 12, 14, 5), (12, 13, 15), seed=6)
    boulder((W + 18, 28, 4), (12, 13, 12), seed=9)
    boulder((-6, D + 12, 6), (13, 12, 14), seed=8)
    boulder((6, -9, 3), (8, 7, 9), seed=4)
    boulder((-5, 0, 2), (6, 6, 6), seed=12)


def sulfur_egypt():
    """The head of a shaft: a broad house of large stones whose walls lean, with a painted crown; from its open roof rises a great
    wheel between two trestles, over the mouth of the shaft; a wide way in, and a walled trough full of sulfur in the sun."""
    (gold, pale, foot, _), trim, teeth = egypt()
    dark = material("umber", [(70, 30, 2), (140, 70, 10), (204, 118, 30)], (.6, .6, .1), detail=5, bump=.6)
    grey = material("footstone", [(78, 62, 44), (142, 118, 90), (200, 174, 140)], (.5, .5, .5), detail=6, bump=.8)
    mats = (gold, pale, foot, dark)
    yel = material("sulfur", [(98, 92, 4), (200, 190, 26), (240, 236, 84), (255, 254, 196)], (.4, .4, .4), detail=7, rough=.9, bump=.9, contrast=(.24, .76))
    teal = teals()
    wood = material("redwood", [(82, 30, 4), (160, 74, 16), (222, 130, 50)], (.6, .6, .1), detail=5, bump=.5)
    W, D, H, I = 58, 58, 44, 9
    skeleton(3, 3, W - 3, D - 3, (H - 1,), 4, M["beam"], I)
    planks((8, -32, 0), M["plank"], 4)
    walls_(W, D, H, I, mats, trim, (1, 16, 40, 29), fans=0, big=(7, 12.5), foot=grey)
    i = I * (H - 3) / H - 2
    for p, q in (((i, i), (W - i, i)), ((i, i), (i, D - i))):
        if few(.6):
            beam((*p, H - 3), (*q, H - 3), 2.6, trim)
    if not framed():
        for y in (D * .5,):
            f = lambda u, z, o=3.6: Vector((I * z / H - o, y + u, z))
            mesh("window", [f(5.4, 22), f(-5.4, 22), f(-4.8, 34), f(4.8, 34)], [(0, 1, 2, 3)], M["dark"])
            for m in (-1, 1):
                beam(f(6.4 * m, 21), f(5.6 * m, 35), 2.4, trim)
            beam(f(-7.8, 35.4), f(7.8, 35.4), 3, trim)
    crown(I, I, W - I, D - I, H, trim, [teal[0], trim, teal[2], trim], mats[2], 0)
    # the mouth of the shaft in the roof, a wheel over it
    m, z = (W / 2 + 1, D / 2 + 1), H + 8.4
    if not framed():
        s = 9.4
        mesh("shaft", [(m[0] - s, m[1] - s, z), (m[0] + s, m[1] - s, z), (m[0] + s, m[1] + s, z), (m[0] - s, m[1] + s, z)], [(0, 1, 2, 3)], M["dark"])
        for p, q in (((-s, -s), (s, -s)), ((s, -s), (s, s)), ((s, s), (-s, s)), ((-s, s), (-s, -s))):
            beam((m[0] + p[0], m[1] + p[1], z + .8), (m[0] + q[0], m[1] + q[1], z + .8), 2.6, wood)
        a = Vector((-.45, -.89, 0)).normalized()          # the axle; the wheel turns its face to us
        b = Vector((a.y, -a.x, 0))
        o = Vector((*m, z + 23))
        for k in (-1, 1):
            for x in (-1, 1):
                f = Vector((*m, z)) + a * 8.6 * k + b * 12.5 * x
                beam(f, o + a * 5.2 * k + Vector((0, 0, 1.6)), 3.6, trim)
        r = 13.5
        R_ = lambda t, q=r: o + (b * math.cos(t) + Vector((0, 0, math.sin(t)))) * q
        curve([R_(2 * math.pi * i / 32) for i in range(33)], 2.5, wood, 8, 0)
        for i in range(6):
            stick(o, R_(math.pi * i / 3 + .26), 1.5, trim, n=7)
        stick(o - a * 7, o + a * 7, 2.6, M["plank"], n=9)
        stick(R_(math.pi, r + 1.6), Vector((*m, z)) - b * (r - 4), .8, M["rope"], n=5)
    gate((28, 1.8, 0), (0, -1), 23, 29, mats, trim, 20)
    # the trough: worn stones round golden ones, sulfur heaped up in it
    x0, x1, y0, y1 = -35, -1, 6, 40
    for q, h, w_ in ((3, 4, grey), (0, 11, mats[0])):
        for w in shaft(x0 - q, y0 - q, x1, y1 + q, 0, h):
            blocks(w, w_, 5.5 if h > 5 else 4, 10, 2.6, even=.6, gap=.08)
    for p, q in (((x0, y0), (x1, y0)), ((x0, y0), (x0, y1)), ((x0, y1), (x1, y1))):
        if few(.5):
            beam((*p, 11.4), (*q, 11.4), 3, trim)
    z = 1 if framed() else 8
    mesh("bed", [(x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)], [(0, 1, 2, 3)], mats[2])
    if not framed():
        r = random.Random(11)
        for i, (u, v, z) in enumerate(((0, 0, 17), (-5, 2, 14), (5, -2, 14), (2, 6, 13), (-2, -6, 13))):
            stone(((x0 + x1) / 2 + u, (y0 + y1) / 2 + v, z), 7.5, yel, .9, 200 + i)
        for i in range(170):
            u, v = r.random() * 2 - 1, r.random() * 2 - 1
            h = 1 - (u * u + v * v) ** .5 * .85
            stone(((x0 + x1) / 2 + u * 15, (y0 + y1) / 2 + v * 15, 8 + 19 * max(h, 0)), 1.7 + 2.1 * r.random(), yel, .9, i)
        # the ends of the roof beams in the wall, rock that came out of the shaft
        for i in range(5):
            u, z = 14 + i * 7.5, H - 4.4
            e = I * z / H
            box((e - 1.4, u, z), (3.4, 2.6, 2.6), dark, wear=.5)
            if not 24 < u + 3 < 40:
                box((u + 3, e - 1.4, z), (2.6, 3.4, 2.6), dark, wear=.5)
    boulder((W + 12, 14, 4), (9, 10, 11), seed=3)
    boulder((W + 9, -2, 2), (6, 6, 6.5), seed=6)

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
