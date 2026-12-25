# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The five trades that are added to The Settlers II by its fans (skinner, tannery, leather works, winery, vineyard) for the four
peoples of The Settlers III. Here are a house of each people that takes many forms, and the yards of the trades; the vats, hides,
armour, presses and vines are those of `trades4.py` and `wine4.py`, seen by the camera and in the light of The Settlers III.
blender -b --python trades3.py -- OUT NAME[,NAME] house|frame [times] [samples]"""
import os
import sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from guards3 import *
import four
import kit
import trades4 as t4
import wine4 as w4


# ---- what the yards are made of ---------------------------------------------------------------------------------------

WOOD = dict(roman=[(112, 56, 6), (196, 118, 18), (250, 190, 66)], egypt=[(84, 24, 6), (150, 56, 16), (212, 108, 44)],
            asian=[(52, 10, 14), (118, 30, 28), (186, 74, 54)], amazon=[(70, 30, 14), (140, 72, 30), (210, 132, 62)])


def yard(people):
    """From here on `t4` and `w4` can be used, with the wood of this people; `placed` puts what they made into the picture."""
    kit.PILES.clear()
    kit.MATERIAL.clear()
    kit.AT[:] = [Matrix.Identity(4)]
    kit.seed(11)
    four.common()
    kit.material("wood", WOOD[people], (.5, .5, .06), 4, (.3, .7), .5)
    kit.material("cut", [(150, 96, 40), (214, 160, 88), (248, 212, 142)], (.5, .5, .08), 3, (.3, .7), .3)
    kit.material("clay", [(112, 44, 10), (188, 92, 34), (240, 152, 84)], (.3, .3, .3), 4, (.3, .7), .3)
    kit.material("leaf", [(14, 62, 8), (44, 118, 20), (124, 186, 50)], (.3, .3, .3), 2, (.3, .7), 0, crevice=.6)
    t4.stuff()


def placed():
    if kit.PILES:
        kit.build()
    kit.PILES.clear()


# ---- houses -----------------------------------------------------------------------------------------------------------

def pale():
    """Large pale stones, as at the towers of the Romans."""
    return [material(f"pale{i}", c, (.35, .35, .35), detail=4, bump=.5) for i, c in enumerate((
        [(130, 112, 84), (190, 172, 138), (244, 230, 200)], [(108, 92, 70), (162, 144, 114), (222, 206, 174)], [(134, 128, 112), (192, 186, 168), (244, 240, 226)]))]


def oak():
    return material("oak", [(116, 58, 2), (216, 132, 14), (255, 204, 74)], (.6, .6, .08), detail=5, bump=.4)


ROOFS = dict(red=None, straw=[(96, 52, 0), (178, 118, 4), (236, 182, 28), (255, 232, 96)], slate=[(26, 34, 46), (62, 78, 98), (112, 134, 156), (182, 200, 214)],
             wood=[(56, 24, 4), (120, 62, 14), (184, 110, 34), (236, 170, 80)])


def roman(x0, y0, W, D, H, R, door, windows=(), roof="red", over=5, chimney_=None):
    """Large pale stones, golden timbers, a gable to us. door: (wall, place along it, width, height); windows: the same."""
    _, clay, ridge, brick, slate, red = rome()
    stones, gold = pale(), oak()
    tile = clay if roof == "red" else straw_colors(roof, ROOFS[roof], (.5, .5, .5), .8, 3)
    holes = [door, *windows]
    spot = lambda n, s: (y0 + D - s) if n == 0 else x0 + s
    skip = lambda n, s, z: any(n == k and abs(spot(n, s) - p) < w / 2 + 3 and (z < h + 2 if i == 0 else 10 < z < 12 + h + 3) for i, (k, p, w, h) in enumerate(holes))
    a, b = gabled(x0, y0, W, D, H, R, stones, tile, ridge, "y", 0, 4, 6, 11, 11, skip=skip, bare=True, high=8, long=15, gap=.11)
    clay_roof(a, b, (1, 0, 0), W / 2, R, over, 6, tile, gold, gold)
    beam((x0 - 3, y0 - 1.8, H), (x0 + W + 3, y0 - 1.8, H), 3.4, gold)
    beam((x0 - 1.8, y0 - 3, H - 1), (x0 - 1.8, y0 + D + 3, H - 1), 3, gold)
    for x, y in ((x0 - .8, y0 - .8), (x0 + W + .8, y0 - .8), (x0 - .8, y0 + D + .8)):
        upright((x, y, 0), (x, y, H + 1), 4, gold)
    for i, (k, p, w, h) in enumerate(holes):
        face_ = x0 - .2 if k == 0 else y0 - .2

        def slats(P, p=p, w=w, h=h):
            n = max(3, round(w / 3))
            for j in range(n):
                u = p - w / 2 + (j + .5) * w / n
                box(P(u, 0, .8), (w / n - .3, 1.4, h - w / 2 + w / 2 * math.sqrt(max(0, 1 - ((u - p) / (w / 2 + .6)) ** 2)) - .6), red, wear=.2)
        arched(k, face_, p, 0 if i == 0 else 12, w, h, slats if i == 0 else M["dark"], brick, 3.4, 2.6)
    if chimney_ and not framed():
        x, y, z, high = chimney_
        chimney((x, y, z), high, brick, slate, 9, 11, 2)
    return stones, gold


def egyptian(x0, y0, W, D, H, door, windows=(), top=None, bands=None):
    """A block of golden stones under a painted rim. door: (wall, place, width, height)."""
    mats, trim, teeth = egypt()
    teal, paint = teals(), reds()
    I = 4
    skeleton(x0 + 3, y0 + 3, x0 + W - 3, y0 + D - 3, (H - 1,), 3.4, M["beam"], I)
    spot = lambda n, s: D - s if n == 0 else s
    holes = [door, *windows]
    for n, w in enumerate(shaft(x0, y0, x0 + W, y0 + D, 0, H, I)):
        back(w)
        blocks(w, mats[0], 6.6, 12, 1.8, even=.55, gap=.06,
               skip=lambda s, z, n=n: any(n == k and abs(spot(n, s) - p) < b / 2 + 1 and (z < h if i == 0 else 11 < z < 11 + h) for i, (k, p, b, h) in enumerate(holes)))
    for n, w in enumerate(shaft(x0 - 2.4, y0 - 2.4, x0 + W + 2.4, y0 + D + 2.4, 0, 6, .6)[:2]):
        blocks(w, trim, 6, 17, 2.4, even=.6, gap=.07, skip=lambda s, z, n=n: n == door[0] and abs(spot(n, s - 2.4) - door[1]) < door[2] / 2 + 3)
    crown(x0 + I, y0 + I, x0 + W - I, y0 + D - I, H, trim, bands or [teal[0], trim, teal[2], trim], mats[2], 4, step=7.4)
    k, p, b, h = door
    gate((x0 + 1.4, y0 + p, 0) if k == 0 else (x0 + p, y0 + 1.4, 0), (-1, 0) if k == 0 else (0, -1), b, h, mats, trim, 12, paint=[trim, teal[2]])
    for k, p, b, h in windows:                        # dark, with a golden frame
        P = lambda a, z, o: Vector((x0 + I * z / H - o, y0 + a, z)) if k == 0 else Vector((x0 + a, y0 + I * z / H - o, z))
        mesh("hole", [P(p - b / 2, 11, .1), P(p + b / 2, 11, .1), P(p + b / 2, 11 + h, .1), P(p - b / 2, 11 + h, .1)], [(0, 1, 2, 3)], M["dark"])
        for e in (-1, 1):
            beam(P(p + e * (b / 2 + 1), 10, 1), P(p + e * (b / 2 + 1), 12 + h, 1), 2.4, trim)
            beam(P(p - b / 2 - 3, 11 + h * (e + 1) / 2 + e * .8, 1.2), P(p + b / 2 + 3, 11 + h * (e + 1) / 2 + e * .8, 1.2), 2.4, trim)
    if top:
        turret((x0 + top[0], y0 + top[1], H + 8), top[2], top[3], mats, trim, [paint[0], trim, teal[2], trim])
    return mats, trim, teal, paint


def awning(a, b, reach, low, colors, wood, high=27):
    """Striped cloth on two poles before the lit wall, from a to b along y; `reach` to the left."""
    x, y0, y1 = a[0], a[1], b[1]
    ivory = material("ivory", [(196, 180, 140), (250, 242, 214)], (.6, .6, .6), bump=.1)
    for y in (y0 + 2, y1 - 2):
        upright((x - reach, y, 0), (x - reach, y, low), 2.6, wood)
    beam((x - reach, y0 - 1, low), (x - reach, y1 + 1, low), 2.4, wood)
    n = max(5, round((y1 - y0) / 6))
    for i in range(n if not framed() else 0):
        p, q = y0 + (y1 - y0) * i / n, y0 + (y1 - y0) * (i + 1) / n
        g = lambda s, y: Vector((x + 3 - (reach + 5) * s, y, high - (high - low + .6) * s - 8 * s * (1 - s)))
        m = [colors[0], ivory, colors[1 % len(colors)], ivory][i % 4]
        mesh("cloth", [g(s, y) for s in [j / 6 for j in range(7)] for y in (p, q)], [(2 * j, 2 * j + 1, 2 * j + 3, 2 * j + 2) for j in range(6)], m)
        mesh("fringe", [g(1, p), g(1, q), (g(1, p) + g(1, q)) / 2 - UP * 4], [(0, 1, 2)], m)


TILES = dict(green=[(6, 14, 12), (18, 54, 44), (36, 92, 76), (80, 136, 108), (168, 210, 178)], blue=[(8, 12, 30), (22, 40, 84), (44, 76, 138), (96, 134, 184), (182, 208, 234)],
             brown=[(24, 10, 4), (70, 32, 12), (118, 62, 26), (168, 104, 52), (226, 172, 108)], ochre=[(60, 30, 0), (130, 76, 6), (190, 124, 22), (230, 172, 58), (252, 220, 136)])


def asian(x0, y0, W, D, B, F, tile="green", door=1, bays=5, flat=None, crested=True, spread=6.4):
    """Plaster between dark red posts on a foot of stones, a hipped roof of tiles with golden horns. The door is in the middle of the
    wall `door`."""
    _, gold, lattice, _, white, chalk = cathay()
    maroon = crimson()
    ashlar = [material(f"block{i}", c, (.6, .6, .6), detail=6, bump=.6) for i, c in enumerate((
        [(84, 84, 74), (146, 148, 130), (206, 206, 184)], [(100, 100, 88), (170, 170, 152), (226, 224, 206)], [(72, 76, 64), (126, 134, 112), (178, 184, 156)]))]
    roof = tiles("tile_" + tile, TILES[tile])
    L = W if door == 1 else D
    for n, w in enumerate(shaft(x0 - 2, y0 - 2, x0 + W + 2, y0 + D + 2, 0, B, 1)):
        back(w)
        blocks(w, ashlar, 6, 11, 1.8, even=.4, gap=.1, skip=(lambda s, z: abs(s - L / 2 - 2) < L / bays / 2) if n == door else None)
    for x, y in ((x0 - 2, y0 - 2), (x0 + W + 2, y0 - 2), (x0 - 2, y0 + D + 2)):
        quoins(x, y, B, chalk, 0, 6.4, 4.6)
    for n, w in enumerate(shaft(x0, y0, x0 + W, y0 + D, B, F)):
        panels(w, bays, white, maroon, lattice, (bays // 2,) if n == door else (), (1, bays - 2) if n < 2 else (), .32, 2.8)
    corners(((x0 - .8, y0 - .8), (x0 + W + .8, y0 - .8), (x0 - .8, y0 + D + .8), (x0 + W + .8, y0 + D + .8)), B, F, 4, maroon)
    skeleton(x0 + 1, y0 + 1, x0 + W - 1, y0 + D - 1, (B, F - 2), 3, maroon)
    for p, q in (((x0 - 1.4, y0 - 4), (x0 - 1.4, y0 + D + 4)), ((x0 - 4, y0 - 1.4), (x0 + W + 4, y0 - 1.4))):
        beam((*p, B), (*q, B), 3.2, gold)
    c = (x0 + W / 2, y0 + D / 2)
    flat = flat or (W * .22, D * .26)
    hipped(c, (W / 2 + spread, D / 2 + spread), flat, F + 1, F + 12, 4, roof, maroon, gold, gold, gold, None, horn=8, spread=.2)
    if crested:
        crest(c, flat, F + 11, F + 23, 3, roof, maroon, white, gold, gold, rise=5)
    if not framed():
        for i in range(max(1, round(B / 4))):                       # steps
            z, o = B - 1 - i * 4, 6 + i * 4
            box((x0 + W / 2, y0 - o, 0) if door == 1 else (x0 - o, y0 + D / 2, 0), (15, 10, z) if door == 1 else (10, 15, z), chalk if i % 2 else ashlar[1], wear=.6)
    return maroon, gold, roof, chalk, ashlar


SHINGLE = dict(straw=[(84, 46, 0), (166, 108, 6), (232, 178, 30), (255, 230, 110)], bark=[(30, 14, 6), (86, 44, 18), (146, 88, 40), (214, 152, 88)],
               green=[(4, 26, 14), (14, 70, 36), (36, 122, 58), (150, 210, 130)], steel=[(52, 58, 72), (120, 130, 148), (190, 200, 214), (246, 250, 255)])


def amazon(c, r_, H, high, roof="straw", ribs=9, over=6, front=270, windows=(200,), porch=True):
    """A round house of tan stones on a white foot under a pointed roof with ribs of bent wood; the way in between two horns."""
    tan = [material(f"tan{i}", q, (.6, .6, .6), detail=6, bump=.6) for i, q in enumerate((
        [(116, 90, 58), (186, 154, 108), (240, 216, 168)], [(98, 72, 44), (160, 128, 88), (218, 188, 140)]))]
    maroon = material("maroon", [(46, 14, 18), (104, 40, 40), (166, 78, 62)], (.6, .6, .06), detail=5, bump=.5)
    red = material("redrib", [(110, 6, 6), (190, 24, 18), (246, 92, 66)], (.6, .6, .1), detail=4, bump=.3)
    gold = shine("gold", [(196, 120, 0), (255, 200, 24), (255, 246, 150)], .34, .35)
    wood = material("bentwood", [(82, 34, 4), (170, 84, 18), (240, 150, 52)], (.6, .6, .1), detail=5, bump=.4)
    cover = straw_colors("shingle_" + roof, SHINGLE[roof], (.5, .5, .5), .85, 3)
    chalk = material("chalk", [(120, 120, 124), (194, 196, 200), (250, 250, 250)], (.5, .5, .5), detail=5, bump=.4)
    f = math.radians(front)
    hole = lambda a, z: near(a, f, 8.4 / r_) and z < 23 or any(near(a, math.radians(v), 4.4 / r_) and 12 < z < 25 for v in windows)
    bricks(c, [(r_, 0), (r_ - 1.4, H)], tan, 5, 8.4, 2.6, skip=hole)
    bricks(c, [(r_ + 2.4, 0), (r_ + 1.4, 9)], [chalk], 5, 9, 3.4, skip=lambda a, z: near(a, f, 9 / r_))
    n = max(8, round(r_ * .42))
    for i in range(n):
        a = 2 * math.pi * (i + .5) / n + .16
        if not near(a, f, 9.6 / r_):
            stick((c[0] + (r_ + .8) * math.cos(a), c[1] + (r_ + .8) * math.sin(a), 0), (c[0] + r_ * math.cos(a), c[1] + r_ * math.sin(a), H + 2), 2, maroon, n=8)
    for v in windows if not framed() else ():
        a = math.radians(v)
        d, e = Vector((math.cos(a), math.sin(a), 0)), Vector((-math.sin(a), math.cos(a), 0))
        o = Vector((*c, 12)) + d * (r_ + .8)
        curve([o + e * 4.4 * math.cos(t) + UP * (6 + 6.4 * math.sin(t)) for t in [math.pi * k / 10 for k in range(11)]], 1.4, gold, 7, 0)
        for s in (-1, 1):
            stick(o + e * 4.4 * s, o + e * 4.4 * s + UP * 6, 1.4, gold, n=7)
        stick(o - e * 5.4, o + e * 5.4, 1.5, wood, n=7)
    hoop(c, r_ + 1.4, H + 1, 2.4, wood, 36)
    scales(c, H, r_ + over, high, max(6, round(high * .3)), round((r_ + over) * 1.9), cover, (wood, gold), ribs, 4.6, .2, 2.2, wood, 1.2)
    if framed():
        return tan, maroon, red, gold, wood, chalk
    lathe((*c, H + high - 2), fine([(3, 0), (4, 2.6), (1.8, 5), (3, 8), (.3, 14)]), gold, 16)
    d, e = Vector((math.cos(f), math.sin(f), 0)), Vector((-math.sin(f), math.cos(f), 0))
    o = Vector((*c, 0)) + d * r_
    mesh("inside", [o - d * 2 - e * 9, o - d * 2 + e * 9, o - d * 2 + e * 9 + UP * 23, o - d * 2 - e * 9 + UP * 23], [(0, 1, 2, 3)], M["dark"])
    P = lambda a, y, k=0: o + d * y - e * (10 + k) * math.cos(a) + UP * (25 + k) * math.sin(a) ** .6
    long = (.6, 4.6, 8.8, 12.6, 14.8) if porch else (.6, 2.4, 4.2, 5.4, 6.8)
    for y, w, q in zip(long, (1.8, 1.6, 1.6, 2.5, 1.3), (maroon, wood, maroon, red, gold)):
        curve([P(math.pi * i / 12, y) for i in range(13)], w, q, 9)
    for i in range(10):
        a0, a1 = math.pi * (.05 + .9 * i / 10), math.pi * (.05 + .9 * (i + 1) / 10)
        mesh("board", [P(a0, -1, -.5), P(a0, long[3], -.5), P(a1, long[3], -.5), P(a1, -1, -.5)], [(0, 1, 2, 3)], [maroon, wood][i % 2])
    return tan, maroon, red, gold, wood, chalk


def scaffold(*at):
    """Planks that lie ready while the house is built."""
    for p in at:
        planks((*p, 0), M["plank"], 4)


# ---- skinner: hides over a pole, hides laced into frames ---------------------------------------------------------------

def hides(rack, frames, h=32, count=3, long=18, tints=None):
    t4.hung(rack[0], rack[1], h, count, "wood", long=long, tints=tints, q=1.7, wide=.86)
    for i, (x, y, turn, s) in enumerate(frames):
        t4.stretcher(x, y, turn, s, "wood", "hide", t4.HIDES[(0, 3, 4, 2)[i % 4]], .3, 1.5)


def skinner_roman():
    """A small house of pale stones under a yellow roof, its gable to us; hides hang along the lit wall."""
    roman(0, 0, 38, 46, 34, 17, (1, 19, 14, 24), ((0, 34, 9, 13),), "straw")
    scaffold((44, -10))
    if not framed():
        yard("roman")
        hides(((-17, 14), (-17, 50)), ((-38, 10, 8, 13), (-23, -20, 42, 13)))
        four.cask("wood", "iron", 50, -8, 6.4, 15)
        t4.tufts((-40, 50), (56, -20), (-40, -20))
        placed()


def skinner_egypt():
    """A low block with a striped cloth, under which hides dry."""
    mats, trim, teal, paint = egyptian(0, 0, 46, 50, 29, (1, 23, 17, 22), (), (24, 27, 24, 17))
    awning((0, 8), (0, 46), 24, 21, [paint[0], teal[2]], M["red"])
    scaffold((52, -12))
    if not framed():
        yard("egypt")
        hides(((-36, 30), (-36, 58)), ((-38, 12, 8, 13.5), (-24, -18, 42, 13)), 27, 2, 16)
        t4.pelt((-14, 27, 9), (0, -1, 0), (.9, 0, .4), 11, "hide", t4.HIDES[3])
        four.jar("clay", 56, -4, 6, 18)
        placed()


def skinner_asian():
    """A small house of plaster and dark red timber under brown tiles; hides on poles and in frames."""
    asian(0, 0, 36, 40, 8, 34, "brown")
    scaffold((44, -12))
    if not framed():
        yard("asian")
        hides(((-20, 10), (-20, 46)), ((-40, 8, 8, 13), (-24, -20, 42, 13)))
        four.jar("clay", 50, -2, 6, 17)
        placed()


def skinner_amazon():
    """A round hut under straw between frames with skins; one of them is spotted."""
    amazon((22, 24), 20, 30, 30, "straw", windows=(196,))
    scaffold((50, 0))
    if not framed():
        yard("amazon")
        hides(((-18, 26), (-14, 58)), ((-35, 9, 4, 14), (-21, -20, 40, 13)), 31, 3, 17, [(1, 1, 1), (1.15, .8, .5), (.8, .7, .62)])
        four.jar("clay", 48, 8, 5.6, 17)
        placed()


# ---- tannery: vats full of tan, hides over their rims ------------------------------------------------------------------

def tubs(*places, hoop="iron"):
    for i, (x, y, q, h) in enumerate(places):
        t4.vat(x, y, q, h, "wood", hoop, hide=(205, 235, 215)[i % 3], tints=t4.WOODS)


def tannery_roman():
    """A long house under red tiles with a chimney; three vats stand before the lit wall, hides dry at the gable."""
    roman(0, 0, 38, 58, 34, 18, (0, 18, 13, 24), ((0, 44, 9, 13), (1, 19, 11, 14)), "red", chimney_=(30, 40, 38, 18))
    scaffold((46, -8))
    if not framed():
        yard("roman")
        tubs((-19, 52, 12, 13), (-28, 24, 12, 13), (-20, -4, 11, 12))
        t4.hung((12, -20), (42, -20), 22, 2, "wood", long=13, q=1.5, wide=.8)
        t4.tufts((-42, 40), (56, -26), (-30, -20))
        placed()


def tannery_egypt():
    """Two blocks, the lower one before the higher; basins of stone in the ground, tan and red dye in them."""
    mats, trim, teal, paint = egyptian(8, 26, 48, 36, 40, (0, 18, 14, 22), (), (30, 18, 22, 14))
    egyptian(14, -6, 36, 30, 22, (1, 18, 15, 17))
    scaffold((58, -14))
    if not framed():
        yard("egypt")
        kit.material("stone", [(128, 80, 20), (206, 148, 54), (252, 214, 122)], (.3, .3, .3), 4, (.3, .7), .5)
        kit.material("dye", [(120, 0, 8), (200, 18, 22), (252, 90, 70)], (.15, .15, .15), 3, (.3, .7), .1, .2, glow=.08, crevice=.2)
        tints = [(1, 1, 1), (.86, .84, .8), (1.1, 1.06, 1)]
        t4.pit(-19, 20, -3, 35, "stone", tints, size=9, wide=5)
        t4.pit(-19, 2, -3, 17, "stone", tints, "dye", size=9, wide=5)
        t4.pit(-19, -16, -3, -1, "stone", tints, size=9, wide=5)
        t4.hung((58, -32), (58, -6), 24, 2, "wood", long=14, q=1.5, wide=.8)
        four.jar("clay", 2, -10, 6, 18)
        placed()


def tannery_asian():
    """A wide house under green tiles; vats on a floor of slabs and a copper kettle over a fire."""
    maroon, gold, roof, chalk, ashlar = asian(0, 0, 42, 54, 8, 36, "green", 1, 5)
    scaffold((50, -12))
    if not framed():
        yard("asian")
        tubs((-20, 50, 11.5, 13), (-26, 24, 12, 13), (-22, -4, 11, 12), hoop="brass")
        t4.hung((53, -34), (53, -8), 24, 2, "wood", long=14, q=1.6, wide=.8)
        four.jar("clay", 60, 12, 6, 17)
        placed()


def tannery_amazon():
    """A round house under bark with a second small one leaning on it; vats and a rack with hides."""
    amazon((24, 22), 21, 30, 29, "bark", windows=())
    amazon((10, 58), 13, 26, 21, "bark", 7, 4, 235, (), False)
    scaffold((54, -4))
    if not framed():
        yard("amazon")
        tubs((-22, 32, 12, 13), (-24, 4, 11.5, 12), (-9, -19, 10.5, 12))
        t4.hung((-32, 44), (-12, 74), 27, 3, "wood", long=16, q=1.6, wide=.84)
        placed()


# ---- leather works: armour on stands, rolls of leather, a bench --------------------------------------------------------

def goods(stands, roll_, bench=None, tint=(1, 1, 1), stud="iron"):
    for i, (x, y, turn) in enumerate(stands):
        t4.armour(x, y, turn, "wood", 1.0, stud, (1.5, 1.75, 2.2) if i % 2 else tint)      # dark leather and pale
    if roll_:
        t4.rolls(*roll_)
    if bench:
        t4.bench(*bench)


def leather_roman():
    """A house of pale stones under slate with a roof on posts along its lit wall, below it the bench; armour on stands."""
    stones, gold = roman(0, 0, 40, 52, 38, 17, (1, 20, 14, 25), ((0, 14, 9, 13),), "slate")
    tile = straw_colors("slate", ROOFS["slate"], (.5, .5, .5), .8, 3)
    for y in (24, 52):
        upright((-24, y, 0), (-24, y, 22), 3, gold)
    beam((-24, 21, 22), (-24, 55, 22), 3, gold)
    slope(lambda u, t: Vector((-1 - 27 * t, 38 - u, 32 - 9 * t)), lambda t: 18, 4, 4.4, tile, 12, .42, .32, 1.5, 1.3)
    scaffold((48, -10))
    if not framed():
        yard("roman")
        goods(((-30, 12, 6), (-20, -14, 26)), (30, -22, 80, 4.4, 20), (-20, 38, 0, "wood", 22, 10, 13))
        t4.tufts((-36, 54), (56, -24), (-34, -8))
        placed()


def leather_egypt():
    """A block of two storeys, before it armour under a blue and white cloth and red leather in rolls."""
    mats, trim, teal, paint = egyptian(0, 0, 50, 50, 30, (1, 25, 17, 23), ((0, 12, 8, 11),), (27, 28, 30, 18))
    awning((0, 20), (0, 54), 26, 24, [teal[2], teal[0]], M["red"], 29)
    scaffold((58, -10))
    if not framed():
        yard("egypt")
        goods(((-36, 44, 0), (-28, 8, 14)), (-6, -26, 70, 4.4, 20), None, (1.15, .85, .7), "brass")
        four.jar("clay", 58, -2, 6, 18)
        placed()


def leather_asian():
    """A house under blue tiles; two suits of armour before it, a bench, rolls."""
    asian(0, 0, 40, 46, 8, 36, "blue")
    scaffold((48, -12))
    if not framed():
        yard("asian")
        goods(((-20, 48, 0), (-24, 19, 0)), (-10, -30, 60, 4.4, 20), (-28, -8, 14, "wood", 22, 10, 13), (.9, .55, .5), "brass")
        placed()


def leather_amazon():
    """A round house under green shingles, on its wall two round shields; armour on a stand, rolls and a bench."""
    c, r = (24, 24), 22
    amazon(c, r, 32, 31, "green", windows=())
    scaffold((54, 0))
    if not framed():
        red = material("shieldred", [(110, 6, 6), (190, 24, 18), (246, 92, 66)], (.6, .6, .1), detail=4, bump=.3)
        chalk = material("chalk", [(120, 120, 124), (194, 196, 200), (250, 250, 250)], (.5, .5, .5), detail=5, bump=.4)
        gold = shine("gold", [(196, 120, 0), (255, 200, 24), (255, 246, 150)], .34, .35)
        for v, m in ((172, chalk), (222, red)):
            a = math.radians(v)
            d = Vector((math.cos(a), math.sin(a), .1))
            disc(Vector((*c, 20)) + d * (r + 2.4), d, 7.4, m, gold, True, 1.5)
        yard("amazon")
        goods(((-22, 27, 0),), (0, -28, 52, 4.4, 19), (-26, -8, 20, "wood", 20, 10, 13), (1.3, 1.25, 1.2), "brass")
        placed()


# ---- winery: a press, casks or jars, baskets full of grapes ------------------------------------------------------------

def winery_roman():
    """A stately house of pale stones under red tiles; the press stands in the yard, great casks at the shady side."""
    roman(0, 0, 42, 56, 38, 19, (0, 36, 14, 26), ((0, 12, 9, 13), (1, 21, 10, 14)), "red")
    scaffold((52, -14))
    if not framed():
        yard("roman")
        t4.press(-28, 30, 6, "wood", "iron", .86, "clay", t4.WOODS)
        w4.tun(12, -16, 9, 22, "wood", "iron", rest="wood")
        w4.tun(34, -16, 9, 22, "wood", "iron", rest="wood")
        w4.baskets("cut", "wood", (-32, -4, 7), (-16, -14, 6.4))
        t4.climbing([(-4 - kit.r(0, 2), kit.r(44, 60), 34 - abs(kit.rnd.gauss(0, 12))) for _ in range(46)], 4, 4)
        placed()


def winery_egypt():
    """A block with vines on its roof and a basin in which the grapes are trodden, jars along the wall."""
    mats, trim, teal, paint = egyptian(0, 0, 50, 52, 32, (1, 25, 17, 23), ((0, 36, 9, 11),))
    scaffold((58, -12))
    if not framed():
        yard("egypt")
        kit.material("stone", [(128, 80, 20), (206, 148, 54), (252, 214, 122)], (.3, .3, .3), 4, (.3, .7), .5)
        for x in (10, 40):
            for y in (10, 42):
                kit.tube("wood", ((x, y, 40), (x, y, 56)), 1.6, 8, "cut")
        for y in (10, 26, 42):
            kit.tube("wood", ((6, y, 56), (44, y, 56)), 1.4, 8, "cut")
        t4.climbing([(kit.r(6, 44), kit.r(6, 46), 57 + kit.r(-1, 3)) for _ in range(130)], 4.6)
        t4.climbing([(kit.r(4, 9), kit.r(6, 46), 55 - abs(kit.r(-8, 8))) for _ in range(50)], 4.4, 7, 1.0)
        with kit.at(-28, 30):
            four.drum("stone", 17, 17, 0, 10, 5, 9, 5)
            four.lathe("must", [(13, 7.4), (.1, 7.6)], 22, vary=.1)
            t4.filled(0, 0, 7.4, 11.6, 60, 3, 2)
        for i, (x, y) in enumerate(((56, 6), (50, -8), (4, -16))):
            four.jar("clay", x, y, 6.2, 19, tint=((1, 1, 1), (1.15, 1.05, .9), (.85, .8, .75))[i])
        w4.baskets("cut", "wood", (-28, -4, 7), (-12, -18, 6.4))
        placed()


def winery_asian():
    """A house under golden tiles on a high foot, the press before it; jars beside the way in."""
    asian(0, 0, 42, 50, 10, 38, "ochre")
    scaffold((52, -14))
    if not framed():
        yard("asian")
        t4.press(-26, 32, 4, "wood", "brass", .84, "clay", t4.WOODS)
        for i in range(3):
            four.jar("clay", (-4, 38, 50)[i], (-16, -20, -14)[i], 5.4, 17, band="brass", tint=((1, 1, 1), (1.15, 1.05, .9), (.85, .8, .75))[i])
        w4.baskets("cut", "wood", (-34, -4, 7), (-18, -14, 6.4))
        placed()


def winery_amazon():
    """A round house under green shingles that vines climb; a press, jars, baskets."""
    amazon((26, 26), 23, 32, 30, "green", windows=())
    scaffold((58, 0))
    if not framed():
        yard("amazon")
        t4.press(-20, 34, 4, "wood", "brass", .8, "clay", t4.WOODS)
        for a, h in ((215, 1), (232, .8), (322, 1)):
            a = math.radians(a)
            four.jar("clay", 26 + 33 * math.cos(a), 26 + 33 * math.sin(a), 5.6 * h + .4, 18 * h)
        w4.baskets("cut", "wood", (-26, 2, 7), (-14, -14, 6.4))
        placed()


# ---- vineyard: rows of vines at a small house ---------------------------------------------------------------------------

def rows(*lines, h=19, leafy=66, s=.92, heavy=1.0):
    for a, b, posts in lines:
        t4.vines(a, b, "wood", h, posts, leafy if not framed() else 0, heavy, s, 1.3)


def vineyard_egypt():
    """Terraces of golden stones with vines, on the highest a little house; a channel brings the water."""
    mats, trim, teeth = egypt()
    earth = M["earth"]
    for i, (a, b, z) in enumerate(((-34, -30, 9), (-14, -12, 19))):
        for w in shaft(a, b, 62, 66, 0 if i == 0 else 9, z, .6)[:2]:
            back(w)
            blocks(w, mats[0], 5, 11, 2, even=.5, gap=.07)
        if not framed():
            mesh("ground", [(a, b, z - 1), (62, b, z - 1), (62, 66, z - 1), (a, 66, z - 1)], [(0, 1, 2, 3)], earth)
        for p, q in (((a, b), (a, 66)), ((a, b), (62, b))):
            beam((*p, z), (*q, z), 3, trim)
    moved((6, 8, 19), lambda: egyptian(0, 0, 46, 46, 27, (1, 23, 15, 19), ((0, 23, 8, 10),)))
    scaffold((70, -20))
    if not framed():
        yard("egypt")
        with kit.at(0, 0, 9):
            rows(((-25, -20), (-25, 64), 5), ((-22, -22), (60, -22), 5))
        with kit.at(0, 0, 19):
            rows(((-5, 0), (-5, 64), 4), h=17)
        w4.baskets("cut", "wood", (-46, 10, 7), (-44, -12, 6.4))
        four.jar("clay", -44, 34, 6, 18)
        placed()


def vineyard_asian():
    """Rows of vines before a pavilion under green tiles."""
    asian(4, 10, 34, 40, 8, 34, "green")
    scaffold((52, -10))
    yard("asian")
    rows(((-16, -8), (-16, 56), 5), ((-32, -8), (-32, 56), 5), ((-48, 0), (-48, 52), 4))
    if not framed():
        w4.baskets("cut", "wood", (-14, -24, 7), (4, -26, 6.4))
        w4.picker(-60, 40, 0, "wood", 22, 4)
        four.jar("clay", 50, 6, 6, 17)
    placed()


def vineyard_amazon():
    """A round terrace of pale and tan stones; on it a ring of vines, in the middle the hut, steps up to its porch."""
    c, r, z, front = (24, 24), 42, 11, math.radians(270)
    earth = M["earth"]
    stones = [material(f"terrace{i}", q, (.4, .4, .4), detail=5, bump=.5) for i, q in enumerate((
        [(120, 116, 110), (194, 190, 180), (250, 248, 238)], [(116, 90, 58), (186, 154, 108), (240, 216, 168)], [(108, 102, 94), (172, 166, 154), (232, 228, 214)]))]
    bricks(c, [(r, 0), (r - 1, z)], stones, 5.6, 11, 3, skip=lambda a, h: near(a, front, .2), filled=False)
    if not framed():
        lathe((*c, 0), [(r - 2, 0), (r - 2.6, z - 1)], earth, 48, 1.2)
    moved((0, 0, z), lambda: amazon(c, 17, 26, 28, "straw", windows=(196,)))
    hoop(c, r - .6, z + .6, 2.2, material("bentwood", [(82, 34, 4), (170, 84, 18), (240, 150, 52)], (.6, .6, .1), detail=5, bump=.4), 48)
    for i in range(3):
        box((c[0], c[1] - r - 6.6 + 3.8 * i, 0), (15 - i, 5, z * (i + 1) / 3), stones[i % 2], wear=.4)
    scaffold((62, -14))
    yard("amazon")
    ring = [(c[0] + 34.5 * math.cos(math.radians(a)), c[1] + 34.5 * math.sin(math.radians(a))) for a in range(-66, 235, 25)]
    with kit.at(0, 0, z):
        for i, (p, q) in enumerate(zip(ring, ring[1:])):
            t4.vines(p, q, "wood", 17, 3 if i == 0 else 2, 0 if framed() else 36, .8, .92, 1.3)
    if not framed():
        w4.baskets("cut", "wood", (-24, -4, 7), (-10, -20, 6.4))
        four.jar("clay", 60, -8, 5.6, 17)
    placed()


UNIT = {f"{trade}_{who}": 1.0 for trade in ("skinner", "tannery", "leather", "winery", "vineyard") for who in ("roman", "egypt", "asian", "amazon")
        if (trade, who) != ("vineyard", "roman")}

if __name__ == "__main__":
    main(globals(), UNIT)
