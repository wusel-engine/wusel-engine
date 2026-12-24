# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Headquarters for the four peoples of The Settlers III, who begin their own game without a house: with them a match of The
Settlers II starts. They are seats of a leader and stores in one, no castles, which these peoples have already.
blender -b --python heads3.py -- OUT NAME[,NAME] house|frame [times] [samples]"""
import os
import sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import works3
from last3 import *
from parts3 import heap as spice
from works3 import egypt, rome, teals, reds, crown, gate, turret, collar, walls_, footing, quoins, lime, boarded_door, pave
from places3 import CORNER


# ---- what is shared ---------------------------------------------------------------------------------------------------

def jar(at, q, mat, band_=None):
    """A big clay jar."""
    if framed():
        return
    lathe(at, fine([(3 * q, 0), (6.2 * q, 6 * q), (6.6 * q, 10 * q), (3.4 * q, 15 * q), (2.9 * q, 17 * q), (4.2 * q, 18.6 * q)]), mat, 22)
    lathe(at, [(3.4 * q, 18.2 * q), (.2, 17.6 * q)], M["dark"], 14, name="inside")
    if band_:
        hoop(at[:2], 6.7 * q, at[2] + 9 * q, .9 * q, band_, 20)


def sacks(at, count, mat):
    if framed():
        return
    x, y, z = at
    for i, (a, b, c) in enumerate(((0, 0, 0), (9, 1, 0), (4.6, 7, 0), (4.6, 2.6, 6.4))[:count]):
        lathe((x + a, y + b, z + c), fine([(3.6, 0), (5.2, 2.6), (4.8, 6), (1.7, 8.4), (2.6, 10.4)]), mat, 16, .7)
        hoop((x + a, y + b), 1.9, z + c + 8.4, .6, M["rope"], 10)


def lumber(at, count, long, mats, across=5.0):
    """Planks in a pile, along y."""
    if framed():
        return
    x, y, z = at
    for k in range(count):
        for i in range(3):
            box((x + (i - 1) * across + rnd.random() - .5, y + rnd.random() * 2 - 1, z + k * 2.7), (across - .5, long * (.94 + .08 * rnd.random()), 2.4), mats[(i + k) % len(mats)], (rnd.random() - .5) * .05, wear=.3)


def banner(foot, high, out, wide, cloth, pole, top=None, drop=18.0, strip=None):
    """A pole with a cross beam from which a cloth hangs, turned to us."""
    foot, d = Vector(foot), Vector((*out, 0)).normalized()
    stick(foot, foot + UP * high, 1.5, pole, 1.2, .04, 9)
    if framed():
        return
    a = foot + UP * (high - 5)
    n = Vector((d.y, -d.x, 0))
    stick(a - d * wide * .6, a + d * wide * .6, 1.0, pole, n=7)
    k = 7
    v = [a + d * wide * (i / k - .5) + n * (1.2 + math.sin(i * 1.7 + j) * .7) - UP * drop * j / 5 for j in range(6) for i in range(k + 1)]
    f = [(j * (k + 1) + i, j * (k + 1) + i + 1, (j + 1) * (k + 1) + i + 1, (j + 1) * (k + 1) + i) for j in range(5) for i in range(k)]
    mesh("cloth", v, f, cloth, True)
    if strip:
        curve([a - d * wide * .5 + n * 1.9 - UP * drop, a + d * wide * .5 + n * 1.9 - UP * drop], 1.1, strip, 6, 0)
    if top:
        lathe(foot + UP * high, fine([(1.2, 0), (2.8, 2.4), (1.4, 4.6), (.2, 7)]), top, 14)


def fires(at, r, bronze, foot=9.0):
    """A bowl with fire on three legs."""
    if framed():
        return
    x, y, z = at
    for i in range(3):
        a = 2 * math.pi * i / 3 + .5
        stick((x + r * math.cos(a), y + r * math.sin(a), z), (x + r * .7 * math.cos(a), y + r * .7 * math.sin(a), z + foot + 2), .8, bronze, n=6)
    lathe((x, y, z + foot), fine([(1.4, 0), (r * .8, 1.6), (r, 5)]) + [(r - 1, 5)], bronze, 18)
    embers((x, y, z + foot + 4.4), r - 1.4, r - 1.4, 26, 1.8)
    flame = material("flame", [(255, 60, 0), (255, 170, 20), (255, 240, 120)], (.3, .3, .3), emit=1.6)
    for i in range(7):
        a = i * 2.4
        q = (r - 2.6) * math.sqrt(i / 7)
        p = Vector((x + q * math.cos(a), y + q * math.sin(a), z + foot + 4))
        stick(p, p + Vector((.6, -.4, 7.4 - i * .6)), 1.7, flame, .15, .1, 7)


# ---- Romans -----------------------------------------------------------------------------------------------------------

def column(at, high, mat, r=2.7):
    lathe(at, [(r + 1.6, 0), (r + 1.6, 1.6), (r + .5, 2.6), (r, 4), (r * .9, high - 4), (r + .8, high - 2.4), (r + 1.7, high - 1.6), (r + 1.7, high)], mat, 16)


def head_roman():
    """The seat of the legate: a high hall whose red roof looks to us with a porch of white columns before it, beside it a
    tower with a gallery of beams, at the other side the low store with goods before its wall."""
    walls, clay, ridge, brick, slate, red = rome()
    stones, white, wood, gold = dark_blocks(), lime(), works3.trim(), works3.goldwood()
    glass = material("pane", [(20, 34, 110), (50, 80, 190), (150, 180, 250)], (.3, .3, .3), rough=.3, bump=.1)
    shiny = shine("shiny", [(170, 96, 0), (250, 184, 30), (255, 240, 150)], .36, .35)
    W, D, H, R = 56, 72, 46, 24
    door = (17, 39)
    a, b = gabled(0, 0, W, D, H, R, stones, clay, ridge, "y", 7, 8, 9, 15, 11, skip=lambda n, s, z: n == 1 and door[0] < s < door[1] and z < 34, bare=True)
    clay_roof(a, b, (1, 0, 0), W / 2, R, 8, 8, clay, wood, gold)
    for x, y in ((-.6, -.6), (W + .6, -.6), (-.6, D + .6)):
        quoins(x, y, H, white, 0, 7, 5)
    beam((-3, -1.8, H), (W + 3, -1.8, H), 3.6, wood)
    beam((-1.8, -3, H - 1), (-1.8, D + 3, H - 1), 3.2, wood)
    planks((10, -44, 0), M["plank"], 5)
    window((-.6, 11, 27), 0, 9, 13, wood, glass, 2, True)
    boarded_door(20, 36, 29, red, wood)
    # the porch
    m, w, y0, P = W / 2, 21, -21, 5
    for q, z in ((3.4, 0), (0, 2.6)):
        box((m, (y0 - 1.5) / 2 - q / 2, z), (2 * w + 6 + 2 * q, -y0 + 3 + q, 2.6), white, wear=.7)
    for i in range(4):
        x = m - w + 2 * w * i / 3
        if few(.6):
            column((x, y0 + 2, P), 28, white)
    beam((m - w - 4, y0 + 2, P + 30), (m + w + 4, y0 + 2, P + 30), 5, white)
    for x in (m - w, m + w):
        beam((x, y0, P + 30), (x, 0, P + 30), 4.4, white)
    z, q = P + 32.6, 14
    if not framed():
        mesh("wall", [(m - w - 3, y0, z), (m + w + 3, y0, z), (m, y0, z + q)], [(0, 1, 2)], white)
        disc((m, y0 - 1.2, z + 5.6), (0, -1, 0), 4.6, shiny, shiny, True, .8)
    clay_roof((m, y0 - 4, z + q + 1), (m, 1, z + q + 1), (1, 0, 0), w + 3, q, 4, 5, clay, wood, gold, seed=9)
    # the tower
    x0, x1, u0, u1, T = W - 3, W + 27, 2, 32, 76
    for n, s in enumerate(shaft(x0, u0, x1, u1, 0, T)):
        back(s)
        blocks(s, stones, 5, 8.4, 2, even=.4, gap=.09, skip=(lambda s_, t: 11.6 < s_ < 18.4 and 50 < t < 62) if n < 2 else None)
    quoins(x1 + .4, u0 - .4, T - 16, white, 0, 6.4, 5)
    quoins(x0 - .4, u0 - .4, T - 16, white, 0, 6.4, 5)
    skeleton(x0 + 1, u0 + 1, x1 - 1, u1 - 1, (36, T - 1), 3.2, wood)
    window(((x0 + x1) / 2, u0 - .4, 28), 1, 8, 13, wood, glass, 2, True)
    g, k = T - 6, 4.6
    c = ((x0 - k, u0 - k), (x1 + k, u0 - k), (x1 + k, u1 + k), (x0 - k, u1 + k))
    for i in range(4):
        p, r_ = c[i], c[(i + 1) % 4]
        for h, s in ((g - 1, 3.6), (g + 13, 3.2)):
            beam((*p, h), (*r_, h), s, gold)
        beam((*p, g - 1), (*p, g + 25), 3.4, gold)
        for j in range(3):
            f, t = Vector((*p, g)).lerp(Vector((*r_, g)), j / 3), Vector((*p, g)).lerp(Vector((*r_, g)), (j + 1) / 3)
            if few(.5):
                beam(f, t + UP * 12, 1.8, gold)
                beam(t, f + UP * 12, 1.8, gold)
    mesh("roof", [(*p, g) for p in c], [(0, 1, 2, 3)], M["plank"])
    pyramid(((x0 + x1) / 2, (u0 + u1) / 2, 0), 23, g + 24, g + 44, 6, 4.4, clay, wood, gold, 4)
    if not framed():
        lathe(((x0 + x1) / 2, (u0 + u1) / 2, g + 43), fine([(3, 0), (4, 3), (1.6, 6), (.3, 12)]), shiny, 16)
    # the store against the left wall
    s0, s1, X, h, t = 28, 74, -27, 22, 35
    for n, s in enumerate(shaft(X, s0, 0, s1, 0, h)):
        back(s)
        blocks(s, stones, 5, 8.4, 2, even=.4, gap=.09)
    if not framed():
        blocks(((X, s0, h), (0, s0, h), (0, s0, h + .1), (X, s0, h + .1)), stones, 1, 8, 2)
        mesh("wall", [(X, s0, h), (0, s0, h), (0, s0, t)], [(0, 1, 2)], white)
    quoins(X - .4, s0 - .4, h, white, 0, 6.4, 5)
    y, L = (s0 + s1) / 2, (s1 - s0) / 2 + 5
    slope(lambda u, v: Vector((-1 - (-X + 6) * v, y - u, t + 3 - (t - h + 4) * v)), lambda v: L, 5, 4.4, clay, 12, .42, .32, 1.5, 1.3)
    beam((X - 5, y - L, h - 1), (X - 5, y + L, h - 1), 2.4, wood)
    for e in (-1, 1):
        beam((0, y + e * (L - 1), t + 1), (X - 6, y + e * (L - 1), h - 2), 2.4, wood)
    for v in (40, 58):
        window((X - .6, v, 8), 0, 8, 9, wood, glass, 2)
    # goods, the standard of the legion
    cask((-13, 17, 0), 6, 13, (M["plank"], M["beam"]), M["iron"])
    cask((-24, 12, 0), 5.4, 12, (M["plank"], M["beam"]), M["iron"])
    crate((-14, 0, 0), (13, 11, 9), M["plank"], .2, M["cut"])
    pile((-31, -3, 0), white, (9, 8, 6), ((0, 0, 0), (9.6, .6, 0), (4.6, .4, 1)), .4)
    cloth = material("cloth", [(120, 0, 4), (196, 12, 12), (240, 60, 40)], (.6, .6, .1), bump=.2)
    banner((-3, -17, 0), 50, (1, -.4), 13, cloth, gold, shiny, 20, shiny)
    banner((W + 3, -17, 0), 50, (1, -.4), 13, cloth, gold, shiny, 20, shiny)


# ---- Egyptians --------------------------------------------------------------------------------------------------------

def head_egypt():
    """The palace of the pharaoh: two towers with leaning walls stand before a stepped house and hold the gate between them; a
    dome rises over it; stone needles with golden tips at the way in, jars and baskets under a striped cloth."""
    mats, trim, teeth = egypt()
    teal, paint = teals(), reds()
    bands = [teal[0], trim, teal[2], trim]
    lemon = material("lemon", [(176, 128, 6), (236, 196, 30), (255, 236, 110)], (.5, .5, .5), detail=3, bump=.2)
    pale = [material(f"dome{i}", c, (.5, .5, .5), detail=6, bump=.6) for i, c in enumerate((
        [(120, 96, 72), (196, 172, 140), (240, 224, 196)], [(100, 78, 56), (172, 146, 114), (222, 200, 168)]))]
    shiny = shine("shiny", [(170, 96, 0), (250, 184, 30), (255, 240, 150)], .36, .35)
    W, D, H, I = 84, 80, 32, 7
    skeleton(4, 4, W - 4, D - 4, (H - 1,), 4, M["beam"], I)
    planks((20, -50, 0), M["plank"], 5)
    walls_(W, D, H, I, mats, trim, (1, 28, 56, 30), fans=1.5, big=(6.6, 12))
    crown(I, I, W - I, D - I, H, trim, bands, mats[2], 6)
    c = (W / 2 + 4, D / 2 + 5)
    turret((*c, H + 8), 46, 16, mats, trim, [lemon, teal[0]])
    # the dome on its drum
    z = H + 8 + 16 + 9
    if not framed():
        bricks(c, [(16, z), (15, z + 9)], mats[0], 4.6, 6, 2.2)
        collar(c, 13.4, z + 8, paint, trim, 28, 5, 4)
        for k in range(7):
            t0, t1 = k / 7 * 1.45, (k + 1) / 7 * 1.45
            for i in range(20 - 2 * k):
                n = 20 - 2 * k
                a, b = 2 * math.pi * (i + .5 * (k % 2) + .03) / n, 2 * math.pi * (i + .5 * (k % 2) + .97) / n
                q = lambda t, e: Vector((c[0] + 15 * math.cos(t) * math.cos(e), c[1] + 15 * math.cos(t) * math.sin(e), z + 12 + 17 * math.sin(t)))
                mesh("shell", [q(t0, a), q(t0, b), q(t1 - .02, b), q(t1 - .02, a)], [(0, 1, 2, 3)], pale[(i * 3 + k) % 2])
        lathe((*c, z + 11), [(14.4 * math.cos(t * .15), 16.4 * math.sin(t * .15)) for t in range(11)], M["earth"], 24)
        lathe((*c, z + 28), fine([(3, 0), (3.6, 2), (1.4, 4), (2.4, 6.4), (.3, 13)]), shiny, 16)
    # the towers at the gate
    for x in (13, W - 13):
        w, T, i_ = 14, 52, 5
        for q, h, y in ((4.4, 2.6, 0), (2.4, 2.6, 2.4)):
            box((x, -9, y), (2 * w + 2 * q, 24 + 2 * q, h), footing(), wear=1.4)
        for n, s in enumerate(shaft(x - w, -21, x + w, 3, 0, T, i_)):
            back(s, mats[3])
            blocks(s, mats[0], 6, 10, 1.8, even=.6, gap=.06)
        for k, zz in enumerate((8, 30)):
            e = i_ * zz / T - 1
            for p, r_ in (((x - w + e, -21 + e), (x + w - e, -21 + e)), ((x - w + e, -21 + e), (x - w + e, 3))):
                if few(.4):
                    beam((*p, zz), (*r_, zz), 2.6, trim)
        # a tall painted figure of the falcon's eye: a disc between wings
        if not framed():
            e = i_ * 40 / T
            y = -21 + e - 1.4
            disc((x, y, 40), (0, -1, .1), 4, paint[0], shiny, False, .8)
            for k in (-1, 1):
                for j in range(5):
                    a = .2 + j * .24
                    d = Vector((k * math.cos(a), .1 * math.sin(a), math.sin(a)))
                    o = Vector((-d.z * k, 0, d.x * k))
                    g = Vector((x, y, 37.4)) + d * 4
                    mesh("wing", [g, g + d * 5 + o * 1.1, g + d * (9.6 - j * .8), g + d * 5 - o * 1.1], [(0, 1, 2, 3)], [teal[0], lemon, teal[2]][j % 3])
            for k in range(4):              # painted reeds round the foot
                for j in range(-1, 2):
                    b = Vector((x - 9 + k * 6, -21 + i_ * 10 / T - 1.6, 11.4))
                    d = Vector((j * .3, .1, 1)).normalized()
                    o = Vector((1.1, 0, 0))
                    mesh("blade", [b, b + d * 6 + o, b + d * 11, b + d * 6 - o], [(0, 1, 2, 3)], [teal[2], lemon, teal[0]][j + 1])
        crown(x - w + i_, -21 + i_, x + w - i_, 3 - i_, T, trim, bands, mats[2], 3, step=6.4)
    gate((W / 2, 1.6, 0), (0, -1), 24, 29, mats, trim, 17, paint=[trim, teal[2]])
    # masts with long pennants
    for x, m_ in ((13 + 16, paint[0]), (W - 13 - 16, paint[2])):
        stick((x, -24, 0), (x, -20, 84), 1.5, M["red"], 1.1, .04, 9)
        if not framed():
            lathe((x, -20, 84), fine([(1.4, 0), (2.8, 2), (.3, 6)]), shiny, 12)
            v = [Vector((x + s * 21, -20.4 - 1.6 * math.sin(s * 7), 82 - 7 * s - w_ * (9 - 6 * s))) for s in [j / 8 for j in range(9)] for w_ in (0, 1)]
            mesh("cloth", v, [(2 * j, 2 * j + 1, 2 * j + 3, 2 * j + 2) for j in range(8)], m_, True)
    # needles
    for x in (W / 2 - 22, W / 2 + 22):
        box((x, -40, 0), (11, 11, 4), footing(), wear=.6)
        s, e = 3.7, 2.4
        lo, hi = [(x + a * s, -40 + b * s, 4) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))], [(x + a * e, -40 + b * e, 34) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        if few(.5):
            mesh("needle", lo + hi, [(0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)], trim)
            mesh("tip", hi + [(x, -40, 40)], [(0, 1, 4), (1, 2, 4), (2, 3, 4), (3, 0, 4)], shiny)
            for k in range(6 if not framed() else 0):
                h = 8 + k * 4
                q = s + (e - s) * (h - 4) / 30 + .2
                box((x - q, -40, h), (.8, 3, 2.2), [teal[2], M["red"]][k % 2], wear=0)
                box((x, -40 - q, h), (3, .8, 2.2), [M["red"], teal[2]][k % 2], wear=0)
    # goods under a striped cloth
    ivory = material("ivory", [(196, 180, 140), (250, 242, 214)], (.6, .6, .6), bump=.1)
    X, y0, y1 = -31, 22, 66
    for y in (y0, y1):
        beam((X, y, 0), (X, y, 25), 2.8, M["red"])
    beam((X, y0 - 3, 25), (X, y1 + 3, 25), 2.6, M["red"])
    n = 9
    for i in range(n if not framed() else 0):
        a, b = y0 - 3 + (y1 - y0 + 6) * i / n, y0 - 3 + (y1 - y0 + 6) * (i + 1) / n
        q = lambda s, y: Vector((4 + (X - 8) * s, y, 34 - 9 * s - 4 * 4 * s * (1 - s) * .6))
        mesh("cloth", [q(s, y) for s in [j / 6 for j in range(7)] for y in (a, b)], [(2 * j, 2 * j + 1, 2 * j + 3, 2 * j + 2) for j in range(6)], [paint[0], ivory, teal[2], ivory][i % 4])
    clay_ = material("jar", [(96, 40, 8), (178, 92, 34), (236, 156, 90)], (.4, .4, .4), detail=5, bump=.4)
    for x, y, q in ((-20, 58, 1.0), (-19, 44, .9), (-31, 13, .95), (-20, 7, .8)):
        jar((x, y, 0), q, clay_, teal[2])
    for x, y, m_ in ((-19, 30, lemon), (-32, -2, M["red"])):
        if not framed():
            lathe((x, y, 0), fine([(5, 0), (6.6, 4), (7, 9)]), M["rope"], 18, .4)
            spice((x, y, 8), 6, 4, m_, 24, 2.0)


# ---- Asians -----------------------------------------------------------------------------------------------------------

def head_asian():
    """The house of the shogun: three storeys of plaster and red timber under blue roofs on a high foot of stones; a gatehouse
    with steps before it, a wing for the stores, red lanterns, a drum in its own little house."""
    _, gold, lattice, _, white, chalk = cathay()
    maroon = crimson()
    ashlar = [material(f"block{i}", c, (.6, .6, .6), detail=6, bump=.6) for i, c in enumerate((
        [(64, 68, 54), (126, 132, 110), (186, 190, 162)], [(82, 86, 72), (154, 158, 136), (212, 212, 190)], [(56, 66, 48), (108, 122, 92), (158, 168, 132)]))]
    blue = tiles("tile", [(6, 14, 12), (18, 54, 44), (36, 92, 76), (80, 136, 108), (168, 210, 178)])
    shiny = shine("shiny", [(170, 96, 0), (250, 184, 30), (255, 240, 150)], .36, .35)
    lantern = material("lantern", [(170, 10, 4), (236, 40, 16), (255, 130, 60)], (.4, .4, .4), emit=.35)
    W, B, F = 62, 17, 46
    door = (20, 42)
    for n, w in enumerate(shaft(-3, -3, W + 3, W + 3, 0, B, 2)):
        back(w)
        blocks(w, ashlar, 7, 12, 1.8, even=.4, gap=.1, skip=(lambda s, z: door[0] + 2 < s < door[1] + 4) if n == 1 else None)
    for x, y in ((-2.6, -2.6), (W + 2.6, -2.6), (-2.6, W + 2.6)):
        quoins(x, y, B, chalk, 0, 7, 5)
    for n, w in enumerate(shaft(0, 0, W, W, B, F)):
        panels(w, 6, white, maroon, lattice, (2, 3) if n == 1 else (), ((1, 4) if n == 0 else (0, 5)) if n < 2 else (), .32, 2.8)
    corners(((-.8, -.8), (W + .8, -.8), (-.8, W + .8), (W + .8, W + .8)), B, F, 4.2, maroon)
    skeleton(1, 1, W - 1, W - 1, (B, F - 2), 3, maroon)
    for p, q in (((-1.6, -4), (-1.6, W + 4)), ((-4, -1.6), (W + 4, -1.6))):
        beam((*p, B), (*q, B), 3.4, gold)
    planks((14, -46, 0), M["plank"], 5)
    c = (W / 2, W / 2)
    hipped(c, (W / 2 + 9, W / 2 + 9), (18, 18), F + 1, F + 13, 5, blue, maroon, gold, gold, gold, None, horn=9, spread=.2)
    a, b, z = W / 2 - 19, W / 2 + 19, F + 8
    for n, w in enumerate(shaft(a, a, b, b, z, z + 20)):
        panels(w, 4, white, maroon, lattice, (), (1, 2) if n < 2 else (), .24, 2.6)
    hipped(c, (26, 26), (11, 11), z + 21, z + 31, 4, blue, maroon, gold, gold, gold, None, horn=8, spread=.2)
    a, b, y = W / 2 - 11.5, W / 2 + 11.5, z + 27
    for n, w in enumerate(shaft(a, a, b, b, y, y + 17)):
        panels(w, 3, white, maroon, lattice, (), (1,) if n < 2 else (), .2, 2.4)
    hipped(c, (17.5, 17.5), (7.6, 7.6), y + 18, y + 25, 3, blue, maroon, gold, gold, gold, None, horn=7, spread=.2)
    crest(c, (7.6, 7.6), y + 24, y + 36, 3, blue, maroon, white, gold, gold, rise=5)
    if not framed():
        for k in (-1, 1):                    # golden fish on the ridge
            p = Vector((c[0], c[1] + k * 9, y + 38))
            curve([p, p + Vector((0, k * 2, 4)), p + Vector((0, -k * 1, 8)), p + Vector((0, -k * 4, 11))], 2.3, shiny, 9, .02, .5)
    # gatehouse and steps
    x0, x1, y0 = door[0] - 3, door[1] + 3, -24
    m = (x0 + x1) / 2
    if not framed():
        mesh("inside", [(door[0], -.6, 0), (door[1], -.6, 0), (door[1], -.6, B + 24), (door[0], -.6, B + 24)], [(0, 1, 2, 3)], M["dark"])
    for i in range(4):
        box((m, -4 - i * 4.4 - 6, 0), (door[1] - door[0] + 6, 17.4 - i * 4.0, B - 3 - i * 3.6), chalk if i % 2 else ashlar[1], wear=.6)
    for x in (x0, x1):
        beam((x, y0, 0), (x, y0, B + 24), 4.6, maroon)
        beam((x, y0, B + 22), (x, 2, B + 22), 3.2, maroon)
        box((x, y0 - .4, 0), (7, 7, 4), chalk, wear=.4)
    beam((x0 - 6, y0, B + 20), (x1 + 6, y0, B + 20), 3.6, gold)
    beam((x0 - 5, y0, B + 25), (x1 + 5, y0, B + 25), 3.8, maroon)
    L, top = (x1 - x0) / 2 + 9, B + 40
    for s in (-1, 1):
        at = lambda u, t, s=s: Vector((m + s * (L + 1) * t, -12 - s * u, top - 14 * t - 4 * t * (1 - t) + 2.4 * abs(u / 17) ** 4))
        slope(at, lambda t: 17, 4, 4.4, blue, 21 + s, .36, .2)
        curve([at(17 * s, t) + UP * 1.7 for t in (0, .3, .6, .9, 1.16)], 1.9, maroon, 8, .02)
        curve([at(17 * s, t) + UP * 3.4 for t in (.6, .9, 1.16)], 1.2, gold, 7, 0)
        beam(at(-16, 1) - UP * 1.6, at(16, 1) - UP * 1.6, 2.2, gold)
    if not framed():
        mesh("wall", [(m - L * .8, y0 + .6, B + 27), (m + L * .8, y0 + .6, B + 27), (m, y0 + .6, top - 1)], [(0, 1, 2)], white)
        beam((m, y0, B + 27), (m, y0, top), 2.2, maroon)
        disc((m, y0 - 1.6, B + 31), (0, -1, 0), 3.4, shiny, None, True, .8)
    curve([(m, -30, top + 5), (m, -27, top + 2.4), (m, -20, top + 1.6), (m, 0, top + 1.6)], 2, maroon, 8, .02)
    for x in (x0 - 3, x1 + 3):
        if not framed():
            stick((x, y0 - 1, B + 20), (x, y0 - 1, B + 16), .5, M["rope"], n=5)
            lathe((x, y0 - 1, B + 5), fine([(2, 0), (4.2, 2), (4.6, 5), (4.2, 8.4), (2, 10.6)]), lantern, 16)
            for h in (0, 10):
                lathe((x, y0 - 1, B + 4.6 + h), [(2.6, 0), (2.6, 1.6), (.2, 1.6)], M["dark"], 12, name="cap")
    # the wing for the stores
    X, u0, u1, h = -31, 25, 63, 27
    for n, w in enumerate(shaft(X, u0, 0, u1, 0, 8)):
        blocks(w, ashlar, 4.4, 8, 2, even=.4, gap=.1)
    for n, w in enumerate(shaft(X + 1, u0 + 1, 0, u1 - 1, 8, h)):
        if n != 2:
            panels(w, 4 if n % 2 == 0 else 3, white, maroon, lattice, (), (1, 2) if n == 0 else (1,) if n == 1 else (), .24, 2.6)
    corners(((X, u0), (X, u1)), 4, h, 3.8, maroon)
    q = (X / 2 - 1, (u0 + u1) / 2)
    hipped(q, (-X / 2 + 6, (u1 - u0) / 2 + 7), (5, 11), h + 1, h + 9, 3, blue, maroon, gold, gold, None, None, horn=6, spread=.2)
    crest(q, (6, 11), h + 8, h + 17, 3, blue, maroon, white, gold, rise=4)
    # a drum under its own roof, sacks of rice, a rack of goods
    g = (-24, -8)
    for x, y in ((-1, -1), (1, -1), (-1, 1), (1, 1)):
        beam((g[0] + x * 8, g[1] + y * 8, 0), (g[0] + x * 8, g[1] + y * 8, 21), 2.6, maroon)
    hipped(g, (13, 13), (3, 3), 22, 31, 2, blue, maroon, gold, None, None, None, horn=5, pitch=4.4, spread=.2)
    if not framed():
        lathe((*g, 30), fine([(2.4, 0), (3, 2), (.3, 6)]), shiny, 12)
        o, d = Vector((g[0], g[1], 11)), Vector((-1, -.3, 0)).normalized()
        n = Vector((-d.y, d.x, 0))
        ring = lambda r, t, k: [o + d * t + (n * math.cos(e) + UP * math.sin(e)) * r for e in [2 * math.pi * i / 20 for i in range(20)]]
        p = ring(6.4, -6, 0) + ring(7.6, 0, 0) + ring(6.4, 6, 0)
        mesh("drum", p, [(k * 20 + i, k * 20 + (i + 1) % 20, (k + 1) * 20 + (i + 1) % 20, (k + 1) * 20 + i) for k in range(2) for i in range(20)], lantern, True)
        mesh("skin", [v + d * .3 for v in ring(6.2, 6, 0)], [tuple(range(20))], white)
        curve(ring(6.4, 6, 0) + ring(6.4, 6, 0)[:1], .9, gold, 6, 0)
    sacks((-17, 12, 0), 4, M["rope"])
    lumber((W + 11, -9, 0), 4, 24, (M["plank"], M["beam"]))


# ---- Amazons ----------------------------------------------------------------------------------------------------------

def lookout(at, q, T, look, tan, chalk, wood, maroon, leafy, red):
    """A round tower of tan stones with a basket of boards on top; `look`: where its window looks, in degrees."""
    x, y = at
    bricks((x, y), [(q + 1, 0), (q - 1.4, T)], tan, 4.4, 7, 2.4, skip=lambda a, z_: near(a, math.radians(look), .2) and 26 < z_ < 38)
    bricks((x, y), [(q + 2.6, 0), (q + 2, 9)], [chalk], 5, 8, 3)
    if framed():                              # what will carry the basket
        for i in range(8):
            a = 2 * math.pi * (i + .5) / 8
            stick((x + q * math.cos(a), y + q * math.sin(a), 0), (x + (q - 1.4) * math.cos(a), y + (q - 1.4) * math.sin(a), T), 1.7, maroon, n=8)
        hoop((x, y), q, T * .5, 1.4, wood, 26)
    m = 18
    for i in range(m if few(.4) else 0):
        a, b = 2 * math.pi * (i + .06) / m, 2 * math.pi * (i + .94) / m
        P = lambda e, w, h: Vector((x + w * math.cos(e), y + w * math.sin(e), h))
        h = T + 17 + (3 if i % 2 else 0)
        col = (wood, maroon, wood, leafy)[i % 4]
        v = [P(a, q - 1, T - 4), P(b, q - 1, T - 4), P(b, q + 4.4, T + 8), P(a, q + 4.4, T + 8), P(b, q + 5, h), P(a, q + 5, h)]
        v += [P(e, w - 1.6, k) for e, w, k in ((a, q - 1, T - 4), (b, q - 1, T - 4), (b, q + 4.4, T + 8), (a, q + 4.4, T + 8), (b, q + 5, h), (a, q + 5, h))]
        mesh("stave", v, [(0, 1, 2, 3), (3, 2, 4, 5), (7, 6, 9, 8), (8, 9, 11, 10), (5, 4, 10, 11), (0, 3, 9, 6), (3, 5, 11, 9), (1, 7, 8, 2), (2, 8, 10, 4)], col)
    for h, w in ((T - 4, q), (T + 7, q + 4.6), (T + 14, q + 5.4)):
        hoop((x, y), w, h, 1.4, red if h == T + 7 else wood, 28)
    mesh("roof", [(x + (q + 3) * math.cos(2 * math.pi * i / 20), y + (q + 3) * math.sin(2 * math.pi * i / 20), T + 9) for i in range(20)], [tuple(range(20))], M["plank"])


def head_amazon():
    """The hall of the queen: a wide round house of rubble under a green roof with ribs of bent wood, a crown of windows on
    top; an arched way in; two round towers with baskets of boards; horns, shields, goods along the wall."""
    tan = [material(f"tan{i}", c, (.6, .6, .6), detail=6, bump=.6) for i, c in enumerate((
        [(100, 74, 44), (172, 138, 92), (232, 204, 152)], [(84, 60, 34), (144, 112, 72), (204, 172, 124)]))]
    maroon = material("maroon", [(46, 14, 18), (104, 40, 40), (166, 78, 62)], (.6, .6, .06), detail=5, bump=.5)
    red = material("redrib", [(110, 6, 6), (190, 24, 18), (246, 92, 66)], (.6, .6, .1), detail=4, bump=.3)
    gold = shine("gold", [(196, 120, 0), (255, 200, 24), (255, 246, 150)], .34, .35)
    wood = material("bentwood", [(82, 34, 4), (170, 84, 18), (240, 150, 52)], (.6, .6, .1), detail=5, bump=.4)
    green_ = straw_colors("shingle", [(4, 26, 14), (14, 70, 36), (36, 122, 58), (150, 210, 130)], (.5, .5, .5), .85, 3)
    chalk = material("chalk", [(120, 120, 124), (194, 196, 200), (250, 250, 250)], (.5, .5, .5), detail=5, bump=.4)
    leafy = material("leafgreen", [(20, 60, 4), (60, 124, 20), (130, 190, 60)], (.5, .5, .5), bump=.2)
    c, r, H = (36, 38), 34, 33
    front = math.radians(270)
    hole = lambda a, z: near(a, front, .34) and z < 27 or any(near(a, math.radians(v), .13) and 13 < z < 25 for v in (180, 212, 308))
    bricks(c, [(r, 0), (r - 1.6, H)], tan, 4.4, 7, 2.6, skip=hole)
    bricks(c, [(r + 2.2, 0), (r + 1.4, 8)], [chalk], 5, 8, 3.4, skip=lambda a, z: near(a, front, .36))
    planks((14, -44, 0), M["plank"], 5)
    n = 14
    for i in range(n):                        # posts in the wall
        a = 2 * math.pi * (i + .5) / n + .1
        if not near(a, front, .4):
            stick((c[0] + (r + .6) * math.cos(a), c[1] + (r + .6) * math.sin(a), 0), (c[0] + r * math.cos(a), c[1] + r * math.sin(a), H + 2), 2, maroon, n=8)
    if not framed():
        for v in (180, 212, 308):             # windows with golden frames
            a = math.radians(v)
            d, e = Vector((math.cos(a), math.sin(a), 0)), Vector((-math.sin(a), math.cos(a), 0))
            o = Vector((*c, 13)) + d * (r + .8)
            curve([o + e * 4.6 * math.cos(t) + UP * (5 + 8.4 * math.sin(t)) for t in [math.pi * k / 10 for k in range(11)]], 1.4, gold, 7, 0)
            for s in (-1, 1):
                stick(o + e * 4.6 * s, o + e * 4.6 * s + UP * 5.4, 1.4, gold, n=7)
            stick(o - e * 5.4, o + e * 5.4, 1.5, wood, n=7)
    hoop(c, r + 1.4, H + 1, 2.4, wood, 40)
    scales(c, H, r + 9, 37, 11, 72, green_, (wood, gold), 12, 5, .13, 2.5, wood, 1.3)
    # the crown of windows
    z = H + 31
    bricks(c, [(10.4, z), (10.4, z + 11)], [maroon, wood], 11, 5, 2)
    if not framed():
        for i in range(10):
            a = 2 * math.pi * i / 10
            stick((c[0] + 11 * math.cos(a), c[1] + 11 * math.sin(a), z), (c[0] + 11 * math.cos(a), c[1] + 11 * math.sin(a), z + 12), 1.2, gold, n=6)
        for k in (1, 11):
            hoop(c, 11.4, z + k, 1.5, wood, 24)
    scales(c, z + 11, 16, 15, 5, 30, green_, (wood,), 8, 2, .3, 1.8, wood, 1.2, 4)
    if not framed():
        lathe((*c, z + 25), fine([(3.6, 0), (4.4, 3), (2, 6), (3.4, 9), (.3, 16)]), gold, 16)
    # two towers with baskets
    for at, q, T in (((-13, 62), 14, 55), ((76, 6), 13.4, 60)):
        lookout(at, q, T, 200 if at[0] < 0 else 262, tan, chalk, wood, maroon, leafy, red)
    # the way in: ribs of red and gold
    y1 = c[1] - r
    if not framed():
        mesh("inside", [(c[0] - 11, y1 + 2.4, 0), (c[0] + 11, y1 + 2.4, 0), (c[0] + 11, y1 + 2.4, 29), (c[0] - 11, y1 + 2.4, 29)], [(0, 1, 2, 3)], M["dark"])
    P = lambda a, y, k=0: Vector((c[0] - (14 + k) * math.cos(a), y, (33 + k) * math.sin(a) ** .6))
    for y, w, q in ((y1, 2, maroon), (y1 - 6, 1.7, wood), (y1 - 12, 1.7, maroon), (y1 - 18, 3, red), (y1 - 20.6, 1.5, gold)):
        curve([P(math.pi * i / 12, y) for i in range(13)], w, q, 9)
    for i in range(14 if few(.3) else 0):
        a0, a1 = math.pi * (.05 + .9 * i / 14), math.pi * (.05 + .9 * (i + 1) / 14)
        mesh("board", [P(a0, y1 + 2, -.5), P(a0, y1 - 18, -.5), P(a1, y1 - 18, -.5), P(a1, y1 + 2, -.5)], [(0, 1, 2, 3)], [maroon, wood][i % 2])
    if not framed():
        lathe((c[0], y1 - 19, 34), fine([(2.6, 0), (4, 2.6), (1.8, 5), (.3, 11)]), gold, 14)
        for s in (-1, 1):                     # great horns at the way in
            o = Vector((c[0] + s * 19, y1 - 21, 0))
            curve([o, o + Vector((s * 3, 0, 9)), o + Vector((s * 4.4, 0, 20)), o + Vector((s * 1, -1, 30)), o + Vector((-s * 4, -1, 36))], 3.2, M["bone"], 11, .04, .5)
            hoop((o.x + s * 2.4, o.y), 3.6, 8, 1.1, gold, 14)
        pave(c[0] - 13, y1 - 34, c[0] + 13, y1 - 20, [chalk, tan[0]])
        for k, (v, m_) in enumerate(((196, red), (228, leafy))):       # shields on the wall
            a = math.radians(v)
            d = Vector((math.cos(a), math.sin(a), .1))
            disc(Vector((*c, 20)) + d * (r + 2.4), d, 6, m_, gold, True, 1.4)
    # goods along the wall
    cask((-13, 32, 0), 6, 13, (M["plank"], M["beam"]), M["iron"])
    cask((-15, 18, 0), 5.6, 12, (M["plank"], maroon), M["iron"])
    sacks((-14, 2, 0), 3, M["rope"])
    lumber((3, -9, 0), 4, 24, (M["plank"], M["beam"]))
    fires((68, -26, 0), 6, gold, 13)


UNIT = dict(head_roman=1.12, head_egypt=1.0, head_asian=1.1, head_amazon=1.1)
SIZE3 = (280, 260)                                 # of the canvas, for all that only The Settlers II knows


def main(what_there_is, units):
    """Renders the buildings whose names are in the arguments; `units`: pixels of the picture for one length of each model."""
    args = sys.argv[sys.argv.index("--") + 1:]
    out, names, what = args[:3]
    times, samples = int(args[3]) if len(args) > 3 else 4, int(args[4]) if len(args) > 4 else 40
    for who in names.split(","):
        reset()
        stage.BALL.clear()
        stage.rnd.seed(7)
        paints()
        STATE["frame"] = what == "frame"
        what_there_is[who]()
        print("built", who, len(bpy.context.scene.objects), flush=True)
        if times:
            finish(out, f"{who}-{what}", times, samples, units[who], SIZE3, CORNER)


if __name__ == "__main__":
    main(globals(), UNIT)
