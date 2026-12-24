# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Houses for the Vikings of The Settlers II that only the Frisians of Widelands know: `python3 frisian2.py OUT [name ...]`.
What the two share with the Barbarians is in `viking2.py`.

Their manner is that of the Vikings (see there), but the walls are of brick, as those of II's own hunter: rows one pixel high, a brick two
or three pixels long, light and pinkish at the left, dark at the right; the better houses have gables with steps."""
import math
import os
import sys
import pixels
import roman2
from empire2 import look
from model import Model
from pixels import Canvas, R, dice, pick, soft
from viking2 import CASK, MOSS, OAK, THATCH, UMBER, at, boards, crag, heap, hole, ivy

BLACK = (0, 0, 0)
P = look(s=(55, 63, 55), j=(159, 163, 159), J=(211, 215, 211), f=(255, 191, 51), F=(255, 255, 0), A=(83, 87, 95), B=(51, 51, 59), Q=(147, 155, 163),
         I=(239, 251, 255), N=(143, 111, 91), m=(0, 63, 23), p=(195, 35, 35), P=(147, 27, 27), c=(207, 163, 127), C=(159, 99, 71))
BRICK = [(55, 7, 0), (87, 51, 39), (103, 67, 55), (111, 47, 31), (135, 71, 51), (143, 111, 91), (159, 99, 71), (163, 135, 115), (183, 131, 99), (183, 159, 139), (207, 163, 127)]
CLAY = [(91, 27, 19), (111, 47, 31), (135, 71, 51), (159, 99, 71), (187, 99, 19), (183, 131, 99), (207, 163, 127)]


# ---- materials
def brick(p):
    """Courses one pixel high, their joints shifted; here and there a brick of another fire."""
    y = p.y + (p.x // 2 if p.side == "L" else -(p.x // 3))
    q = p.x + (y & 1) * 2 + (y // 2 % 2)
    n = dice(q // 3, y, 3)
    if p.up < 1 and p.over in pixels.ROOFS:
        return R["wood"][1] if p.side == "L" else BLACK if dice(p.x, 4) > .5 else (55, 7, 0)
    if p.side == "T":
        return pick(BRICK, 8 + n * 2)
    if p.side == "L":
        return pick(BRICK, 6.6 + n * 2.6 + (n > .9) * 1.2 - (n < .08) * 2 + (q % 3 == 0) * .9 + (soft(p.x, p.y, 7, 5, 2) - .5) * 1.6 - (1.8 if p.shade else 0) - (p.down < 1) * 1.6)
    return pick(BRICK, 1.1 + n * 2 + (n > .88) * 1.4 + (q % 3 == 0) * .8 + (soft(p.x, p.y, 7, 5, 2) - .5) * 1.2 - (p.down < 1) * .8 + (1.6 if p.left < 1 else 0))


def coping(p):
    """Pale stones on top of a wall of brick."""
    return pick(R["plaster"], {"L": 6.4, "R": 3.6}.get(p.side, 7.6) + (dice(p.x, p.y) - .5) * 1.4)


def timbered(p):
    """Pale clay between dark timbers."""
    v = p.y + (p.x // 2 if p.side == "L" else -(p.x // 3))
    if p.up < 1 or p.down < 1 or p.left < 1 or p.right < 1 or p.x % 6 == 0 or v % 9 == 0:
        return UMBER[(2 if p.side == "L" else 0) + (dice(p.x, p.y) > .7)]
    return pick(R["plaster"], (5.6 if p.side == "L" else 2.8) + (dice(p.x, p.y) - .5) * 1.4 - (1.6 if p.shade else 0))


def skep(p):
    """A hive wound of straw: rings of three pixels."""
    k = int(p.Z * 1.1) % 3
    return pick(THATCH, 2.5 + p.tone * 9 - (k == 0) * 2.6 + (dice(p.x, p.y) - .5) * 1.4)


def pit(p):
    """The rim of a pit: clay that was thrown up, light at the left."""
    n = soft(p.x, p.y, 3, 2, 5) * 2 + dice(p.x, p.y, 2) - 1.5
    return pick(CLAY, p.tone * 5 + n * 1.5 + .6 - (1.4 if p.shade else 0))


def mire(p):
    """Wet clay with puddles at the bottom of the pit."""
    n = soft(p.x, p.y, 5, 1.8, 7) + (dice(p.x, p.y, 2) - .5) * .4
    if n > .7:
        return R["steel"][(3 if n > .8 else 2) + (dice(p.x // 2, p.y) > .8) * 2]
    return pick([(55, 7, 0), (87, 51, 39), (111, 47, 31), (135, 71, 51)], .4 + n * 4 - (1.6 if p.shade or p.up < 2 else 0))


def pondwater(p):
    n = soft(p.x, p.y, 4, 1.5, 6) + (dice(p.x, p.y, 2) - .5) * .3
    return (155, 223, 231) if n > .95 else pick([(0, 47, 19), (7, 75, 51), (0, 99, 135), (0, 107, 135), (0, 143, 195)], .8 + n * 3.2 - (1.4 if p.up < 2 or p.shade else 0))


def dike(p):
    """A bank of turf: smooth, light at its top."""
    n = soft(p.x, p.y, 5, 2, 3) + (dice(p.x, p.y, 4) - .5) * .5
    return pick([(0, 63, 23), (31, 71, 0), (47, 91, 7), (67, 115, 11), (91, 135, 19), (115, 159, 31), (139, 179, 43)], .4 + p.tone * 5 + (n - .5) * 2.4 + (p.up < 1) * 1)


def bed(p):
    k = math.floor(p.Y + 100) % 6
    return pick(R["earth"], (1 if k in (0, 5) else 3.6) + dice(p.x, p.y) * 1.8 - (1 if p.shade else 0))


def yard(p):
    """Trodden ground with a ragged edge."""
    if dice(p.x, p.y, 21) > p.top * 3.2 + .1:
        return None
    return pick(R["plaster"], 1.6 + (soft(p.x, p.y, 3, 1.4, 5) + (dice(p.x, p.y, 2) - .5) * .6) * 4)


pixels.MATS.update(
    brick=brick, coping=coping, timbered=timbered, skep=skep, pit=pit, mire=mire, pondwater=pondwater, dike=dike, bed=bed, yardf=yard,
    lightpost=lambda p: OAK[5 if p.left < 1 else 3], darkpost=lambda p: OAK[0 if p.left < 1 else 1],
    bars2=lambda p: OAK[3 if p.side == "L" else 1] if p.x % 3 == 0 or p.up < 1 else BLACK,
    glassy=lambda p: UMBER[1] if p.up < 1 or p.left < 1 or p.right < 1 or p.x % 4 == 0 else R["steel"][(4 if p.side == "L" else 2) + (dice(p.x // 2, p.y // 3) > .6)],
    netting=lambda p: R["plaster"][5] if (p.x + p.y) % 3 == 0 or (p.x - p.y) % 3 == 0 else None,
    turf2=pixels.MATS["sod"])


# ---- parts of a house
def cottage(m, x0, y0, x1, y1, z, h, roof, wall="brick", gable="oak", over=3.4, front=3, posts=True, mid=None):
    """Walls under a roof whose ridge runs to the right."""
    m.box(x0, y0, 0, x1, y1, z, wall, wall, None)
    m.gable_x(x0, y0, x1, y1, z, h, roof, gable, over, front)
    if posts:
        m.on_wall(True, x0, y0, 0, 1.6, z, "lightpost", .1, 1.5), m.on_wall(False, y0, x0, 0, 1.6, z, "darkpost", .1, 1.5)
    ym = (y0 + y1) / 2
    m.frame_box(x0, y0, x1, y1, z, mid)
    m.beam((x0, y0, z), (x0, ym, z + h), (x0, y1, z)), m.beam((x1, y0, z), (x1, ym, z + h), (x1, y1, z)), m.beam((x0, ym, z + h), (x1, ym, z + h))


def wing(m, x0, y0, x1, y1, z, h, roof, deep, wall="brick", gable="oak", over=3, front=2.6, posts=True):
    """A part that stands out to the front, its gable above the door; `deep`: how far its roof runs back."""
    m.box(x0, y0, 0, x1, y1, z, wall, wall, None)
    m.gable_y(x0, y0, x1, deep, z, h, roof, gable, over, front)
    if posts:
        m.on_wall(True, x0, y0, 0, 1.6, z, "lightpost", .1, 1.5), m.on_wall(False, y0, x0, 0, 1.6, z, "darkpost", .1, 1.5)
    m.frame_gable_y(x0, y0, x1, y1, z, h)


def steps(m, left, plane, a, b, z, h, n=4, mat="brick", thick=3):
    """A gable with steps above a wall: `a` to `b` along the wall, each step with a pale stone on it."""
    for i in range(n):
        k = (b - a - 5) / 2 * i / (n - 1)
        lo, hi, z0, z1 = a + k, b - k, z + h * i / n, z + h * (i + 1) / n
        if left:
            m.box(plane - thick / 2, lo, z0, plane + thick / 2, hi, z1, mat, mat, "coping", 1.1)
        else:
            m.box(lo, plane - thick / 2, z0, hi, plane + thick / 2, z1, mat, mat, "coping", 1.1)


def stepped(m, x0, y0, x1, y1, z, h, roof, deep, mat="brick", posts=True):
    """A part that stands out to the front with a stepped gable."""
    wing(m, x0, y0, x1, y1, z, h, roof, deep, gable=mat, over=2.2, front=-1, posts=posts)
    steps(m, False, y0, x0 - 1.4, x1 + 1.4, z, h + 5, mat=mat)


def dormer(m, x0, x1, y, z0, z1, h, roof, deep, gable="timbered"):
    """A small gable in the front of a roof."""
    m.box(x0, y, z0, x1, deep, z1, gable, gable, None), m.gable_y(x0, y, x1, deep, z1, h, roof, gable, 1.8, 1.6)


def lean_to(m, x0, x1, y, out, z0, z1, roof):
    """A roof along the right wall that falls to the front, on posts."""
    for k in (x0 + 1, x1 - 2.6):
        m.on_wall(False, y - out + 1.4, k, 0, 1.8, z0 + 1, "stake", 0, 1.8)
    m.face([(x0 - 1, y - out - 1, z0), (x1 + 1.6, y - out - 1, z0), (x1 + 1.6, y, z1), (x0 - 1, y, z1)], roof, 1.0, ("lean", m.part()))
    m.beam((x0, y - out, 0), (x0, y - out, z0), (x1, y - out, z0), (x1, y - out, 0))


def tuft(c, *spots):
    for x, y in spots:
        ivy(c, x, y + 1, 2, 3, x)


def basket(c, x, y, z, rows):
    """A basket on the ground with something in it: `rows` lie on top."""
    u, v = at(c, x, y, z)
    c.stamp(u - 4, v - 3 - len(rows), rows + ["abbabbk", "bkabkbk", "abkbkkk", ".kkkkk."], P)


def pole(c, x, y, z, high):
    """The ringed pole of II's military houses, gilded at its top."""
    u, v = at(c, x, y, z)
    c.stamp(u - 1, v - high, ["yY"] * 3 + [("Nu", "ut", "tK")[i // 2 % 3] for i in range(high - 3)], P)
    return u, v - high


ROUND = [".hHh.", "hrRrg", "HRyRg", "hrRDg", ".ggs."]


# ---- the houses
def outpost():
    """A house of brick with two floors for soldiers, its upper one with small windows under a hipped roof with a pole; a lower part with steps
    at its gable, round shields on the wall."""
    m = Model()
    m.box(3, 3, 0, 31, 29, 5, "rock", "rock", "coping")
    m.box(4, 4, 5, 30, 28, 32, "brick", "brick", None)
    m.box(3, 3, 18, 31, 29, 19.6, "coping", "coping", "coping", 1.2)
    m.on_wall(True, 4, 4, 5, 1.6, 27, "lightpost", .1, 1.4), m.on_wall(False, 4, 4, 5, 1.6, 27, "darkpost", .1, 1.4)
    for k in (9, 16, 23):
        m.on_wall(True, 4, k, 23, 2.4, 6, "hatch"), m.on_wall(False, 4, k, 23, 2.4, 6, "hatch")
    m.hip(4, 4, 30, 28, 32, 15, "yellow", 4)
    m.box(30, 8, 0, 50, 26, 16, "brick", "brick", None)
    m.gable_x(30, 8, 49, 26, 16, 11, "amber", "brick", 2.6, 0)
    m.on_wall(False, 4, 12, 0, 8, 14, "door2"), m.on_wall(False, 8, 38, 6, 4, 5, "hatch")
    m.frame_box(4, 4, 30, 28, 32, 18), m.frame_box(30, 8, 50, 26, 16)
    m.beam((4, 4, 32), (17, 16, 47), (30, 4, 32)), m.beam((4, 28, 32), (17, 16, 47)), m.beam((30, 17, 27), (50, 17, 27), (50, 8, 16))
    c = Canvas(m, 104, 104, (42, 92)).paint()
    for x, y, z in ((26, 3.6, 15), (3.4, 20, 15), (3.4, 11, 15)):
        u, v = at(c, x, y, z)
        c.stamp(u - 2, v - 1, ROUND, P)
    top = pole(c, 17, 16, 46, 17)
    u, v = at(c, 45, 6)
    c.stamp(u, v - 18, ["I...", "Qj.I", "Aj.Q", ".k.Q", ".b.k", ".bb.", ".bb.", ".bb.", ".cb.", ".bb.", ".bb.", ".bc.", ".cb.", "..bb", "..b.", "..b.", "..c."], P)
    ivy(c, *at(c, 4, 31), 4, 7, 5), tuft(c, at(c, 8, 1), at(c, 51, 8))
    return c, dict(mast=top)


def claypit():
    """A low hut beside a pit of wet clay with a plank and a ladder into it; dug clay in heaps, a barrow, spades at the wall."""
    m = Model()
    cottage(m, 10, 8, 40, 30, 14, 14, "rust")
    m.on_wall(False, 8, 15, 0, 7, 12.6, "door2"), m.on_wall(True, 10, 15, 5, 6, 6, "hatch")
    lean_to(m, 27, 41, 8, 6, 10, 15, "rust")
    m.lathe(-7, 6, [(21, 0), (19, 3.4), (16.6, 4.4), (13.6, .3)], "pit", 40), m.face(m.ring(-7, 6, .3, 13.8, 34), "mire")
    m.floor.append(m.ring(-7, 6, 0, 17, 20))
    c = Canvas(m, 112, 80, (54, 62)).paint()
    u, v = at(c, -7, 6)                              # a plank, a ladder, heaps
    for i in range(17):
        c.stamp(u - 20 + i, v - 5 + i // 3, ["a", "b", "k"], P)
    c.stamp(u + 3, v - 11, ["b...b", "baaab", "b...b", "baaab", "b...b", "baaak", "b...b", "baaak", "k...k"], P)
    heap(c, u + 15, v + 7, 6, 6, CLAY, 4)
    u, v = at(c, 34, -2)                             # a barrow with clay
    c.stamp(u - 6, v - 8, ["....CcC......", "..CcCECE...bb", ".aaaaaaabbbk.", ".kbbbbbbk....", "..kbbbbk.....", ".hsk..k......", "hs.s..k......", ".ss..........", "............."], P)
    u, v = at(c, 24, 7)
    c.stamp(u, v - 13, ["bb.", ".b.", ".b.", ".b.", ".b.", ".k.", ".b.", ".b.", "gAg", "QAA", "QAB", ".A."], P)
    ivy(c, *at(c, 10, 33), 4, 7, 5), ivy(c, *at(c, 43, 8), 3, 7, 3), hole(c, (26, 19, 28))
    return c, {}


def smokery():
    """A smokehouse of brick with an open louvre on its ridge; behind bars of wood hang fish and hams above the fire, wood is stacked beside it."""
    m = Model()
    cottage(m, 4, 2, 42, 27, 19, 16, "rust", gable="brick", front=-1, over=2.6, mid=10)
    steps(m, True, 4, .4, 28.6, 19, 21)
    m.box(17, 10, 31, 30, 19, 39, "umber", "umber", None), m.gable_x(17, 10, 30, 19, 39, 5, "amber", "oak", 2.4, 2)
    m.on_wall(False, 2, 8, 0, 7.4, 13.6, "door2")
    m.on_wall(False, 2, 20, 0, 19, 16, "soot", .3, 1.2)
    for k in (19, 28.6, 38.4):
        m.on_wall(False, 2, k, 0, 1.6, 17, "stake", .6, 1.7)
    for z in (14, 8.6):
        m.on_wall(False, 2, 19.4, z, 20, 1.1, "stake", .6, 1.7)
    m.on_wall(True, 4, 9, 7, 6, 7, "hatch")
    m.box(42, 6, 0, 54, 24, 9, None, "logends", "bark")
    c = Canvas(m, 108, 92, (42, 76)).paint()
    for z in (14, 8.6):
        for k in range(6):
            if k == 3:
                continue
            u, v = at(c, 21.4 + k * 3, 1.6, z)
            c.stamp(u, v, [("oe", "cC", "oO")[k % 3], ("Oe", "CE", "Oe")[k % 3], ("Oe", "CE", "eE")[k % 3], (".E", "E.", "E.")[k % 3]], P)
    for k in (24, 33):
        u, v = at(c, k, 1.4, 0)
        c.stamp(u - 3, v - 3, [".e.f...", "eOfFfOe", "OfFFFfO"], P, "fire")
    u, v = at(c, 0, 12)
    c.stamp(u - 6, v - 6, CASK, P)
    ivy(c, *at(c, 4, 30), 4, 7, 5), tuft(c, at(c, 14, -1))
    return c, dict(smoke=(at(c, 24, 14, 45)[0], at(c, 24, 14, 45)[1]))


def beekeeper():
    """A cottage with a gable of timbers; at its side hives of straw stand on boards below a small roof, flowers grow before them."""
    m = Model()
    cottage(m, 0, 4, 32, 28, 15, 17, "amber", gable="timbered", mid=8)
    dormer(m, 12, 22, 6, 17, 23, 7, "amber", 16)
    m.on_wall(False, 4, 6, 0, 7, 13, "door2"), m.on_wall(False, 4, 19, 6, 6, 5, "glassy"), m.on_wall(True, 0, 12, 6, 7, 6, "glassy")
    m.on_wall(False, 6, 14.6, 18, 4.6, 5, "hatch")
    # the stand of the hives
    m.box(33, 2, 0, 58, 10, 5, "oak", "oak", "planks"), m.on_wall(False, 11, 33, 5, 25, 17, "soot", 0, 1)
    for k in (37.4, 45.4, 53.4):
        m.lathe(k, 5.6, [(4.4, 5), (5, 7), (4.8, 11), (3.4, 14.4), (1.2, 16.4), (.4, 18)], "skep", 24, 1.3)
    for k in (32.6, 57):
        m.on_wall(False, 1.4, k, 0, 1.6, 22, "stake", 0, 1.8)
    m.face([(31.4, 3.4, 22), (60, 3.4, 22), (60, 14, 28), (31.4, 14, 28)], "rust")
    m.beam((33, 2, 0), (33, 2, 22), (58, 2, 22), (58, 2, 0)), m.beam((33, 11, 0), (33, 11, 27), (58, 11, 27), (58, 11, 0))
    c = Canvas(m, 108, 84, (34, 70)).paint()
    for k in (37.4, 45.4, 53.4):
        u, v = at(c, k, 2.6, 7)
        c.stamp(u - 1, v - 1, ["nn", "nn"], P)
    for i in range(9):                               # flowers
        x = 33 + i * 3.1
        ivy(c, *at(c, x, -1.6 + dice(i) * 2), 2, 3 + int(dice(i, 2) * 2), i, 0, [(243, 235, 111), (219, 127, 43), (195, 35, 35), (243, 235, 223)][i % 4:][:2])
    ivy(c, *at(c, 0, 30), 4, 7, 5, 3), hole(c, (24, 16, 32))
    return c, {}


def coalburner():
    """The burner's hut of logs on a foot of brick with a chimney; a clamp of earth smokes at its side, stacked trunks, coal in baskets."""
    m = Model()
    m.box(10, 6, 0, 44, 30, 7, "brick", "brick", None), m.box(10, 6, 7, 44, 30, 16, "trunks", "trunks", None)
    m.gable_x(10, 6, 44, 30, 16, 16, "rust", "oak", 3.4, 3)
    m.box(32, 1, 0, 42, 8, 40, "brick", "brick", "coping", 1.05), m.face([(34, 2.6, 40.2), (40, 2.6, 40.2), (40, 6.4, 40.2), (34, 6.4, 40.2)], "soot", 1.4)
    m.box(31, 0, 0, 43, 8, 8, "rock", "rock", "coping")
    m.on_wall(False, 6, 16, 0, 7.4, 13.6, "door2"), m.on_wall(True, 10, 14, 8, 6, 5, "hatch")
    m.frame_box(10, 6, 44, 30, 16), m.beam((10, 6, 16), (10, 18, 32), (10, 30, 16)), m.beam((44, 6, 16), (44, 18, 32), (44, 30, 16)), m.beam((10, 18, 32), (44, 18, 32)), m.frame_box(32, 1, 42, 8, 40)
    m.box(45, 6, 0, 57, 13, 10, "bark", "logends", "bark"), m.frame_box(45, 6, 57, 13, 10)
    m.lathe(-5, 9, [(14.4, 0), (14, 4), (11.6, 8.6), (7.4, 11.8), (2.4, 13.2), (0, 13.4)], "turf")
    m.lathe(-5, 9, [(15.2, 0), (15.2, 3.4)], "billets", cap=None)
    m.floor.append(m.ring(-5, 9, 0, 13, 20))
    c = Canvas(m, 110, 86, (46, 72)).paint()
    for i, (x, y, z) in enumerate(((-10, 0, 5), (-1, 1, 4), (-15, 6, 3))):
        u, v = at(c, x, y, z)
        c.stamp(u, v, ["eO", "Of"][:1 + i % 2], P, "fire")
    basket(c, 47, 0, 0, ["..nsG..", ".GnGsn.", "nsnnGnn"]), basket(c, 27, 2, 0, ["..nsG..", ".GnGsn.", "nsnnGnn"])
    return c, dict(smoke=(at(c, -5, 9, 14)[0], at(c, -5, 9, 14)[1]))


def sewingroom():
    """A long house of brick, before it a part with a stepped gable, a wide window beside it; furs are stretched on a frame, a robe hangs on a
    stand, bales of cloth lie on the sill."""
    m = Model()
    cottage(m, 4, 6, 52, 30, 17, 17, "amber", gable="timbered", mid=9)
    stepped(m, 9, -3, 28, 9, 18, 13, "amber", 22)
    m.on_wall(False, -3, 12, 0, 7.4, 13.4, "door2"), m.on_wall(False, -3, 21.6, 6, 4, 6, "glassy"), m.on_wall(False, -4.6, 16, 21, 5, 5, "hatch", .4)
    m.on_wall(False, 6, 32, 4, 17, 10, "glassy"), m.on_wall(False, 6, 31, 2.8, 19, 1.4, "coping", .6, 1.5)
    m.on_wall(True, 4, 12, 6, 5, 7, "glassy"), m.on_wall(True, 4, 21, 6, 5, 7, "glassy")
    c = Canvas(m, 114, 86, (44, 72)).paint()
    u, v = at(c, -4, 24)                             # a fur in its frame
    c.stamp(u - 6, v - 17, ["b...........", "baab........", "b..baab.....", "bnn...baab..", "bCNCn....bab", "bCcNCCn.nCkb", "bnCcNNCCCNCb", "b.CcNNNNCCnb", "bnCNcNNNCn.b", "bCNNNcNNNn.b", "bCNCCNNCNCnb", "baCn.nCNnCCb", "bkbaabnCn..b", "b...bkaabn.b", "b......bkaab", "k..........b", "...........k"], P)
    u, v = at(c, 53, 0)                              # a robe on a stand
    c.stamp(u - 5, v - 17, ["....aa....", "...EccE...", ".rrEccErR.", "rRrEEErRRD", "rR.rErR.RD", "rR.rErR.RD", "EC.rErR.CN", "...rErR...", "..rRErRD..", "..rRErRD..", ".rrRErRRD.", ".rRrErRRD.", ".EECEECCN.", "....bk....", "....bk....", "...bbkk..."], P)
    u, v = at(c, 43, 4)
    c.stamp(u - 5, v - 6, ["..rrrrrr..", ".RrrrrrrD.", "zzzzzxYYYZ", "xzzzzxyYYZ", ".xxxxX.ZZ."], P)
    hole(c, (36, 18, 34)), tuft(c, at(c, 20, -6))
    return c, {}


def aquafarm():
    """A hut of brick at a pond with a rim of field stones that was dug for fish; a landing of planks over the water, a net to dry on poles, a tub with fish."""
    m = Model()
    cottage(m, 12, 10, 46, 34, 15, 17, "rust", gable="timbered", mid=8)
    m.on_wall(False, 10, 18, 0, 7, 13, "door2"), m.on_wall(False, 10, 32, 6, 7, 5, "glassy"), m.on_wall(True, 12, 18, 6, 6, 6, "glassy")
    m.face(m.ring(-3, 5, .3, 24, 40), "pondwater")
    for k in range(26):
        a = 2 * math.pi * (k + dice(k, 7) * .3) / 26
        if .02 < k / 26 < .2:                        # behind it stands the house
            continue
        crag(m, -3 + 24 * math.cos(a) / 1.291, 5 + 24 * math.sin(a) / 1.581, 3 + dice(k, 5) * 1.2, 3 + dice(k, 6) * 1.6, k + 40)
    for x in (-3, 4):
        for y in (-3, 8):
            m.on_wall(True, x, y, 0, 1.6, 5, "stake", 0, 1.6)
    m.box(-4, -3, 4, 5, 11, 5.4, "umber", "umber", "planks")
    m.floor.append(m.ring(-3, 5, 0, 24, 20))
    c = Canvas(m, 112, 84, (54, 66)).paint()
    for i, (x, y) in enumerate(((-12, 9), (-10, 0), (-9, 15), (7, -1), (2, -5), (-14, 4))):
        u, v = at(c, x, y, 1)
        c.stamp(u - 1, v - 1, [("QIQ.", "..jA"), ("oOo.", "...e"), (".QIj", "A..."), ("IQj.", "..Q.")][i % 4], P)
    u, v = at(c, 50, 8)
    c.stamp(u - 7, v - 16, ["b..........b", "bjj......jjb", "bj.jjjjjj.jb", "b.j.j.j.j.jb", "bj.j.j.j.j.b", "b.j.j.j.j.jb", "kj.j.j.j.j.k", "b.j.j.j.j.jb", "b..j.j.j.j.b", "b...jhjhj..b", "b....h.h...b", "k..........k", "b..........b", "b..........b", "k..........k"], P)
    u, v = at(c, 30, 3)                              # a tub with fish
    c.stamp(u - 4, v - 7, ["..I..jQ.", ".QjQIjA.", "aQIjjQbk", "abbkbbkk", "hHhhggGG", "abbkbbkk", "kbbkbkkn", ".knnnnn."], P)
    for i, (x, y) in enumerate(((-19, 12), (-21, 8), (9, -10), (12, -8))):   # rushes
        u, v = at(c, x, y)
        c.stamp(u - 2, v - 10, ["..b..", "..bM.", "b.kM.", "bMLM.", "kMLMM", "LMLM.", "LMLMm", ".MLMm", ".MMm.", ".Mmm."], P)
    hole(c, (28, 22, 32)), tuft(c, at(c, 47, 8))
    return c, {}


BERRIES = {"r": [(195, 35, 35), (171, 79, 67)], "b": [(0, 71, 147), (99, 39, 95)], "y": [(255, 191, 51), (219, 127, 43)]}


def berryfarm():
    """A cottage with a wing, before it a garden with three rows of bushes, one with red, one with blue, one with yellow berries; full baskets, a rake."""
    m = Model()
    cottage(m, 0, 16, 40, 38, 15, 15, "amber", gable="timbered", mid=8)
    wing(m, 4, 9, 19, 18, 15, 12, "amber", 28, gable="timbered")
    m.on_wall(False, 9, 8, 0, 7, 13, "door2"), m.on_wall(False, 16, 24, 6, 8, 5, "glassy"), m.on_wall(True, 0, 25, 6, 6, 6, "glassy")
    m.box(22, -12, 0, 54, 11, 1, None, None, "bed", 1.0)
    m.frame_box(22, -12, 54, 11, 0)
    c = Canvas(m, 112, 84, (48, 66)).paint()
    for i, kind in enumerate("ybr"):
        y = 8 - i * 7.6
        for k in range(4):
            ivy(c, *at(c, 25.4 + k * 7.6, y, 1), 4, 8 + int(dice(i, k) * 2), i * 9 + k)
            for n in range(7):                       # berries
                u, v = at(c, 25.4 + k * 7.6, y, 1)
                a, b = u - 3 + int(dice(i, k, n) * 7), v - 1 - int(dice(i, k, n + 20) * 7)
                c.stamp(a, b, ["x"], dict(x=BERRIES[kind][n % len(BERRIES[kind])]), "bush")
    for x in range(22, 55, 4):                       # a low fence of stakes and rods
        u, v = at(c, x, -12)
        c.stamp(u, v - 5, ["a", "b", "b", "b", "k"], P)
        if x < 54:
            c.stamp(u + 1, v - 4, ["...bb", "bbb.k", "...bb", "bbk.."], P)
    for y in range(-12, 12, 4):
        u, v = at(c, 22, y)
        c.stamp(u, v - 5, ["a", "a", "b", "b", "k"], P)
        if y < 8:
            c.stamp(u - 3, v - 6, ["a..", "baa", "a.b", "baa"], P)
    basket(c, 13, 0, 0, [".pP.pP.", "pPppPpP"]), basket(c, 3, 3, 0, [".xz.xX.", "xXxzxxX"])
    ivy(c, *at(c, 0, 41), 4, 8, 5, 4), hole(c, (30, 27, 30))
    return c, {}


def collector():
    """The house of the one who gathers berries in the woods: a wing with a gable of timbers, below a lean-to full baskets, a ladder, a hand cart."""
    m = Model()
    cottage(m, 2, 8, 50, 30, 15, 16, "rust", gable="timbered", mid=8)
    wing(m, 7, 0, 23, 10, 16, 14, "rust", 21, gable="timbered")
    m.on_wall(False, 0, 11, 0, 7.4, 13.4, "door2"), m.on_wall(True, 2, 15, 6, 6, 6, "glassy"), m.on_wall(False, 0, 13, 18, 4, 5, "hatch")
    m.on_wall(False, 8, 27, 0, 21, 13, "soot", .2, 1), lean_to(m, 26, 48, 8, 6, 11, 17, "amber")
    c = Canvas(m, 110, 84, (40, 70)).paint()
    basket(c, 30, 4, 0, ["..pP...", ".pPpPp.", "pPppPpP"]), basket(c, 37, 4, 0, ["..xz...", ".xXxzx.", "xXxxXxX"]), basket(c, 44, 4, 0, ["..fo...", ".ofofo.", "fofoofo"])
    basket(c, 33, 0, 0, [".pP.pP.", "pPppPpP"])
    u, v = at(c, 52, 9)                              # a ladder
    for i in range(24):
        c.stamp(u - i // 5, v - i, ["b..b" if i % 4 else "baab"], P)
    u, v = at(c, 0, 0)                               # the cart
    c.stamp(u - 13, v - 9, ["..lL.pPp..lLM...", ".LlMpPpPpLlLMm..", "aaaaaaaaaaaaaaab", "bkbbkbbkbbkbbkk.", "kbbbbbbbbbbbkkbb", "..hHh....hHh....", ".hgkgh..hgkgh...", ".Hk.kg..Hk.kg...", ".hgkgs..hgkgs...", "..hgs....hgs...."], P)
    ivy(c, *at(c, 2, 33), 4, 8, 5, 3), hole(c, (34, 19, 31)), tuft(c, at(c, 24, -3))
    return c, {}


def diker():
    """A tall house of brick with steps at its gable behind a dike with rows of stakes against the water; trunks, a barrow with earth."""
    m = Model()
    cottage(m, 5, 10, 41, 34, 20, 16, "drift", gable="brick", front=-1, over=2.6, mid=10)
    steps(m, True, 5, 8.4, 35.6, 20, 21)
    m.on_wall(False, 10, 12, 0, 7.4, 14, "door2"), m.on_wall(False, 10, 25, 7, 8, 7, "glassy")
    m.on_wall(True, 5, 15, 9, 5, 7, "hatch"), m.on_wall(True, 5, 25, 9, 5, 7, "hatch"), m.on_wall(True, 3.5, 20, 23, 4, 5, "hatch", .4)
    # the dike: a long bank along the left, water before it
    pts = [(-2, 0), (-7, 8), (-11, 8), (-18, 0)]
    for (a, z0), (b, z1) in zip(pts, pts[1:]):
        m.face([(a, -6, z0), (a, 40, z0), (b, 40, z1), (b, -6, z1)], "dike")
    m.face([(-2, -6, 0), (-7, -6, 8), (-11, -6, 8), (-18, -6, 0)], "dike")
    m.face([(-18, -6, .1), (-18, 40, .1), (-27, 40, .1), (-27, -6, .1)], "pondwater")
    for k in range(-5, 41, 4):
        m.tube([(-18.6, k, 0), (-18, k, 7)], 1.1, "timber", 6, 1.7)
    for i, (y, z) in enumerate(((3, 1.8), (-.4, 1.8), (1.3, 4.8))):
        m.log((26, y, z), (44, y, z), 2, "bark")
    m.frame_box(-18, -6, -2, 40, 0)
    c = Canvas(m, 134, 96, (72, 78)).paint()
    u, v = at(c, 9, 0)
    c.stamp(u - 6, v - 9, ["....dtd......", "..dtdtdkt..bb", ".aaaaaaabbbk.", ".kbbbbbbk....", "..kbbbbk.....", ".hsk..k......", "hs.s..k......", ".ss.........."], P)
    ivy(c, *at(c, 43, 9), 4, 8, 5, 3), hole(c, (25, 22, 36))
    return c, {}


def honeybakery():
    """A bakery of brick with a round oven before its gable, loaves on a board under the eaves, a jar of honey on the sign."""
    m = Model()
    cottage(m, 10, 4, 46, 28, 17, 17, "amber", gable="timbered")
    dormer(m, 28, 39, 6, 19, 25, 8, "amber", 17), m.on_wall(False, 6, 31.4, 20, 4.6, 5, "hatch")
    m.on_wall(False, 4, 15, 0, 7.4, 13.4, "door2")
    m.on_wall(False, 4, 26, 5, 16, 8, "hatch"), m.box(25, .6, 0, 43, 4, 5.4, "umber", "umber", "planks")
    m.lathe(3, 14, [(13, 0), (13, 7), (11.4, 11), (8, 14.4), (3.4, 16.4), (0, 16.8)], "brickround")
    m.box(1, 19, 10, 8, 24, 36, "brick", "brick", "coping")
    m.face([(2.4, 20.4, 36.2), (6.6, 20.4, 36.2), (6.6, 22.8, 36.2), (2.4, 22.8, 36.2)], "soot", 1.4)
    m.floor.append(m.ring(3, 14, 0, 12, 20)), m.beam((1, 19, 0), (1, 19, 36), (8, 19, 36), (8, 19, 0))
    c = Canvas(m, 106, 84, (42, 72)).paint()
    u, v = at(c, -4, 6, 0)                           # its mouth
    c.stamp(u - 5, v - 11, ["..dcccd..", ".dcnnncd.", "dcnnnnncd", "cnnefennc", "cneOfOenc", "cnOfFfOnc", "cnofFFfoc", "ccccccccc"], P, "fire")
    for i in range(5):
        u, v = at(c, 26 + i * 3.4, 1.2, 6.4)
        c.stamp(u, v - 2, [".oO.", "oOOe", ".ee."] if i % 2 else [".fo.", "foOe", ".ee."], P)
    u, v = at(c, 46, 3, 13)                          # the sign
    c.stamp(u - 3, v - 3, ["kbbbbbbk", "..k..k..", ".aaaaaaa", ".aYyyYba", ".abOObba", ".aoOOeba", ".aoOeeba", ".aaaaaak"], P)
    basket(c, 20, -3, 0, ["..yYy..", ".YyYZY.", "yYZyYZZ"])
    ivy(c, *at(c, 10, 31), 4, 8, 5), ivy(c, *at(c, 48, 5), 3, 6, 6), hole(c, (20, 16, 34))
    return c, dict(smoke=(at(c, 4.5, 21, 37)[0], at(c, 4.5, 21, 37)[1] - 1))


def recycling():
    """A hall with a wide open front where old things are taken apart: a heap of dented helmets and blades, one of worn furs, crates, a pair of scales."""
    m = Model()
    m.box(4, 4, 0, 52, 30, 17, "brick", "umber", None)
    m.gable_x(4, 4, 52, 30, 17, 16, "rust", "timbered", 3.4, 3)
    m.box(24, 3, 16, 43, 12, 21, "brick", "brick", None), m.gable_y(24, 3, 43, 16, 21, 10, "rust", "brick", 2, -1), steps(m, False, 3, 22.8, 44.2, 21, 14)
    m.on_wall(False, 1.4, 31, 21, 5, 6, "hatch", .4)
    m.on_wall(True, 4, 4, 0, 1.6, 17, "lightpost", .1, 1.5)
    m.on_wall(False, 4, 8, 0, 7.4, 13.6, "door2")
    m.on_wall(False, 4, 19, 0, 31, 15, "soot", .3, 1.1)
    for k in (18, 33.6, 49.6):
        m.on_wall(False, 4, k, 0, 1.8, 17, "stake", .6, 1.7)
    m.on_wall(True, 4, 8, 6, 6, 7, "hatch"), m.on_wall(True, 4, 19, 6, 6, 7, "hatch")
    m.frame_box(4, 4, 52, 30, 17), m.beam((4, 4, 17), (4, 17, 33), (4, 30, 17)), m.beam((52, 4, 17), (52, 17, 33), (52, 30, 17)), m.beam((4, 17, 33), (52, 17, 33))
    c = Canvas(m, 112, 84, (44, 70)).paint()
    heap(c, *at(c, 27, 0), 9, 9, [(35, 39, 35), (51, 51, 59), (83, 87, 95), (119, 127, 135), (171, 179, 187)], 5)
    u, v = at(c, 27, 0)
    c.stamp(u - 7, v - 11, [".....I........", "..QjQ.I....Q..", ".QIQjA.I..I...", ".QjQAA..QI....", "..AABB.QQA....", "......IQjjA...", ".I....QjAAB..I", "..I....AB...I.", "...Q.......Q.."], P)
    heap(c, *at(c, 43, 0), 8, 7, [(55, 7, 0), (87, 51, 39), (123, 87, 71), (163, 135, 115), (203, 183, 167)], 6)
    u, v = at(c, 43, 0)
    c.stamp(u - 6, v - 6, ["....CcC......", "..CNNcNC.....", ".CNC..NCrRr..", "......RrRRDD.", ".....RRDDD..."], P)
    u, v = at(c, -3, 14)                             # scales
    c.stamp(u - 6, v - 17, ["......y......", ".bbbbbYbbbbb.", ".k....b....k.", "k.k...b...k.k", "k.k...b...k.k", "YyYZ..b..YyYZ", ".ZZ...b...ZZ.", "......b......", "......k......", "......b......", "......b......", "......b......", ".....bbk.....", "....bbbkk...."], P)
    u, v = at(c, 1, 4)
    c.stamp(u - 12, v - 5, ["aaaaaaa", "abkbabk", "bakabbk", "abbkbak", "kkkkkkk"], P)
    ivy(c, *at(c, 4, 33), 4, 7, 5), ivy(c, *at(c, 54, 6), 3, 7, 6), hole(c, (12, 17, 33))
    return c, {}


def tailor():
    """The master's house: two floors of brick between gables with steps, a large window, a golden coat of fur on a stand, cloth on the sill."""
    m = Model()
    cottage(m, 4, 2, 42, 27, 27, 16, "rust", gable="brick", front=-1, over=2.6, mid=14)
    steps(m, True, 4, .4, 28.6, 27, 21)
    m.box(3, 1, 14.4, 42, 27, 15.8, "coping", "coping", None, 1.2)
    m.on_wall(False, 2, 9, 0, 7.4, 13.4, "door2"), m.on_wall(False, 2, 21, 4, 16, 9, "glassy"), m.on_wall(False, 2, 20, 2.8, 18, 1.4, "coping", .6, 1.5)
    for k in (10, 20, 30):
        m.on_wall(False, 2, k, 18, 6, 6.4, "glassy")
    for k in (6, 17):
        m.on_wall(True, 4, k, 18, 6, 6.4, "glassy"), m.on_wall(True, 4, k, 5, 6, 7, "glassy")
    m.on_wall(True, 3, 11, 31, 6, 6, "hatch", 1.4)
    c = Canvas(m, 108, 96, (42, 84)).paint()
    u, v = at(c, 45, 0)
    c.stamp(u - 5, v - 17, ["....aa....", "...YffY...", ".YyYffYyZ.", "yYZYyYYZYZ", "yY.YyYZ.YZ", "YZ.ZyYZ.ZZ", "...YyYZ...", "..YyYYZZ..", "..YyZYYZ..", ".YyYZYYZZ.", ".YyYZYYZZ.", ".WwWwWwUw.", "....bk....", "....bk....", "...bbkk..."], P)
    u, v = at(c, 24, .6, 5)
    c.stamp(u, v - 3, ["rrR.zzx.", "RRD.xxX."], P)
    u, v = at(c, 3, 26, 14)                          # scissors on the sign
    c.stamp(u - 9, v - 3, ["bbbbbbbbk", "aaaaaaaa.", "aIa.aIaa.", "aaQaQaaa.", "aaaAaaaa.", "aaQaQaaa.", "arRarRaa.", "aaaaaaaa."], P)
    ivy(c, *at(c, 4, 30), 4, 8, 5, 4), hole(c, (26, 14.5, 43)), tuft(c, at(c, 34, -1))
    return c, {}


def tower():
    """A strong square tower of brick on a foot of grey stones, its top a gallery with merlons, a stair tower and a low house beside it; a pole."""
    m = Model()
    m.box(2, 2, 0, 32, 30, 8, "rock", "rock", "coping")
    m.box(4, 4, 8, 30, 28, 50, "brick", "brick", None)
    m.on_wall(True, 4, 4, 8, 1.6, 42, "lightpost", .1, 1.4), m.on_wall(False, 4, 4, 8, 1.6, 42, "darkpost", .1, 1.4)
    for z in (25, 40):
        m.box(3.2, 3.2, z, 30.8, 28.8, z + 1.4, "coping", "coping", None, 1.2)
    # the gallery
    m.box(1.6, 1.6, 50, 32.4, 30.4, 56, "brick", "brick", "soot"), m.box(4.4, 4.4, 56.02, 29.6, 27.6, 56.1, None, None, "umber")
    for k in range(5):
        a = 1.6 + k * 6.6
        m.box(a, 1.6, 56, a + 4.2, 4, 61, "brick", "brick", "coping", 1.3)
        m.box(1.6, a - (k == 4) * .4, 56, 4, a + 3.8, 61, "brick", "brick", "coping", 1.3)
        m.box(a, 28, 56, a + 4.2, 30.4, 61, "brick", "brick", "coping", 1.3), m.box(30, a, 56, 32.4, a + 3.8, 61, "brick", "brick", "coping", 1.3)
    for z in (15, 30, 43):
        m.on_wall(True, 4, 15, z, 2.6, 6.4, "hatch")
        if z != 15:
            m.on_wall(False, 4, 16, z, 2.6, 6.4, "hatch")
    m.arch(False, 2, 11, 0, 12, 16, "coping", .3), m.arch(False, 2, 12.6, 0, 8.8, 14, "door2", .8)
    m.box(32, 8, 0, 54, 28, 16, "brick", "brick", None), m.gable_x(32, 8, 53, 28, 16, 12, "shakes", "brick", 2.6, 0)
    m.on_wall(False, 8, 39, 6, 3, 6, "hatch"), m.on_wall(False, 8, 47, 6, 3, 6, "hatch")
    m.frame_box(4, 4, 30, 28, 56, 28), m.frame_box(32, 8, 54, 28, 16), m.beam((32, 18, 28), (54, 18, 28), (54, 8, 16))
    c = Canvas(m, 108, 128, (44, 112)).paint()
    top = pole(c, 16, 26, 56, 24)
    for x, y, z in ((25, 3.6, 22), (3.4, 22, 22), (3.4, 9, 22)):
        u, v = at(c, x, y, z)
        c.stamp(u - 2, v - 1, ROUND, P)
    ivy(c, *at(c, 2, 32), 4, 7, 5, 6), ivy(c, *at(c, 56, 8), 3, 6, 4), tuft(c, at(c, 6, -1), at(c, 28, -1))
    return c, dict(mast=top)


def woodtower():
    """A high lookout of beams, crossed and with a ladder, a cabin of boards on it under a pointed roof of straw, a pole; a foot of brick."""
    m = Model()
    m.box(2, 2, 0, 24, 22, 9, "brick", "brick", "umber"), m.box(1.4, 1.4, 8, 24, 22, 9.4, "coping", "coping", "planks", 1.1)
    m.on_wall(False, 2, 8, 0, 7.4, 8.8, "hatch")
    legs = [(4, 4), (22, 4), (4, 20), (22, 20)]
    for x, y in legs:
        m.tube([(x, y, 9), (13 + (x - 13) * .72, 12 + (y - 12) * .72, 50)], 1.2, "timber", 6, 1.9)
    for z0, z1 in ((10, 29), (30, 49)):
        f = lambda z: 1 - .28 * (z - 9) / 41
        for (a, b), (d, e) in ((legs[0], legs[1]), (legs[1], legs[0]), (legs[0], legs[2]), (legs[2], legs[0]), (legs[2], legs[3]), (legs[1], legs[3])):
            m.tube([(13 + (a - 13) * f(z0), 12 + (b - 12) * f(z0), z0), (13 + (d - 13) * f(z1), 12 + (e - 12) * f(z1), z1)], .7, "oldtimber", 6, 1.7)
    m.box(1, 1, 48, 25, 23, 50, "umber", "umber", "planks", 1.2)
    m.box(4, 4, 50, 22, 20, 64, "oak", "oak", None)
    m.on_wall(True, 4, 9, 55, 6, 6, "hatch"), m.on_wall(False, 4, 10, 55, 6, 6, "hatch")
    for left in (True, False):
        m.on_wall(left, 1, 1, 54, 22 if left else 24, 1.2, "stake", .1, 1.8)
        for k in (1, 8, 15, 21.4):
            m.on_wall(left, 1, k, 50, 1.2, 5, "stake", .1, 1.8)
    m.hip(4, 4, 22, 20, 64, 13, "yellow", 4)
    m.box(24, 6, 0, 42, 21, 12, "brick", "brick", None), m.gable_x(24, 6, 41, 21, 12, 10, "rust", "oak", 2.6, 0)
    m.on_wall(False, 6, 30, 0, 7, 11, "door2")
    m.frame_box(2, 2, 24, 22, 9), m.frame_box(24, 6, 42, 21, 12), m.beam((24, 13.5, 22), (42, 13.5, 22), (42, 6, 12))
    for x, y in legs:
        m.beam((x, y, 9), (x, y, 64))
    m.beam((4, 4, 50), (22, 4, 50)), m.beam((4, 4, 50), (4, 20, 50)), m.beam((4, 4, 64), (22, 4, 64)), m.beam((4, 4, 64), (4, 20, 64)), m.beam((4, 4, 64), (13, 12, 77), (22, 4, 64)), m.beam((4, 20, 64), (13, 12, 77))
    c = Canvas(m, 88, 126, (36, 114)).paint()
    u, v = at(c, 17, 1)
    for i in range(48):
        c.stamp(u + i // 12, v - 9 - i + 9, ["b..b" if i % 3 else "baak"], P)
    top = pole(c, 13, 12, 75, 14)
    ivy(c, *at(c, 2, 25), 4, 6, 5), tuft(c, at(c, 5, -1), at(c, 43, 6))
    return c, dict(mast=top)


def brickround(p):
    """The bricks of an oven, sooty at the top."""
    n = dice((p.x + (p.y & 1) * 2) // 3, p.y, 3) + (dice(p.x, p.y) - .5) * .35
    return pick(BRICK, .4 + p.tone * 6.2 + n * 3 - max(0, p.Z - 12) * .5 - (1.2 if p.shade else 0))


pixels.MATS["brickround"] = brickround
HOUSES = dict(foutpost=(outpost, 13, None), fclaypit=(claypit, 13, None), fsmoke=(smokery, 13, (1, None)), fbees=(beekeeper, 13, None),
              fcoal=(coalburner, 13, (2, None)), fsewing=(sewingroom, 13, None), faqua=(aquafarm, 13, None), fberry=(berryfarm, 13, None),
              fcollector=(collector, 13, None), fdiker=(diker, 13, None), fhoney=(honeybakery, 13, (1, None)), frecycling=(recycling, 13, None),
              ftailor=(tailor, 13, None), ftower=(tower, 13, None), fwoodtower=(woodtower, 13, None))

if __name__ == "__main__":
    os.makedirs(sys.argv[1], exist_ok=True)
    for name in sys.argv[2:] or HOUSES:
        print(name, roman2.save(name, sys.argv[1], HOUSES))
