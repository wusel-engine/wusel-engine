# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Houses for the Romans of The Settlers II that only Widelands' economies know: `python3 empire2.py OUT [name ...]`.

Their manner: walls of plaster with stains and a red foot, light at the left; roofs of tiles in a chequered pattern, orange, red or
brown; black windows behind a lattice; sheds of reddish boards; what the trade needs stands before the door."""
import math
import os
import sys
import pixels
import roman2
from model import Model
from pixels import Canvas, R, dice, pick, soft
from roman2 import WOOD, chimney, ledge, rail, sign, walls, windows
from viking2 import at, crag, grass, ivy                 # and the materials that it adds

W = "plaster"


def mud(p):
    """The ground of a pen: dark earth with straw on it."""
    n = soft(p.x, p.y, 5, 2, 5) * 3.4 + (dice(p.x, p.y, 2) - .5) * 1.4
    return R["straw"][3] if dice(p.x // 2, p.y, 8) > .93 else pick(R["earth"], 1.2 + n - (1.4 if p.shade else 0))


pixels.MATS["mud"] = mud
ALL = dict(WOOD, K=(55, 7, 0), n=(0, 0, 0), g=(79, 87, 79), G=(35, 39, 35), h=(131, 139, 131), H=(183, 187, 183), W=(243, 235, 223), w=(219, 211, 199), U=(179, 167, 151),
           T=(135, 123, 107), S=(99, 87, 75), r=(171, 79, 67), R=(131, 39, 31), D=(91, 15, 7), y=(243, 235, 111), Y=(207, 175, 75), Z=(147, 87, 31), o=(219, 127, 43),
           O=(187, 99, 19), e=(159, 75, 0), v=(99, 59, 123), V=(59, 27, 79), q=(147, 99, 171), l=(115, 183, 63), L=(39, 135, 27), M=(7, 87, 23),
           c=(207, 163, 127), C=(159, 99, 71), E=(111, 47, 31), z=(0, 143, 195), x=(0, 91, 163), X=(0, 47, 123))
AMPHORA = [".cE.", ".cE.", "cbCE", "cCCE", "cCCE", ".CE.", ".CE."]
CASK = [".CttE.", "CttCEE", "gggGGG", "tttCEE", "tttCEE", "gggGGG", ".tCEE."]
SACK = [".Uw..", ".SU..", "wWwU.", "WwwUS", "wwUUS", ".UUS."]


def look(**more):
    return dict(ALL, a=(219, 199, 151), b=(167, 131, 83), k=(91, 47, 19), t=(143, 111, 91), **more)


def shed(m, x0, y0, x1, y1, z, h, roof="brown", mat="boards"):
    """A shed of boards, open to the front, its roof falls to the front."""
    m.box(x0, y0, 0, x1, y1, z, None, "black", None)
    m.box(x0, y0, 0, x0 + .6, y1, z, mat, None, None)
    for k in (x0, (x0 + x1) / 2 - 1, x1 - 2):
        m.on_wall(False, y0 - 2, k, 0, 2, z, "post", 0, 1.7)
    m.face([(x0 - 2, y0 - 4, z - 1), (x1 + 2, y0 - 4, z - 1), (x1 + 2, y1, z + h), (x0 - 2, y1, z + h)], roof)


def tavern():
    """Two floors, and beside them the room where one eats: a counter to the street with jars let into it below a striped cloth, the
    sign with the jug, a table with benches, amphoras."""
    m = Model()
    walls(m, 0, 0, 27, 24, 35)
    ledge(m, 0, 0, 27, 24, 18)
    m.gable_y(0, 0, 27, 24, 35, 9, "orange", W, 3)
    walls(m, 27, 3, 52, 24, 21)
    m.gable_x(27, 3, 52, 24, 21, 9, "tile", W, 2.5)
    chimney(m, 40, 17, 22, 36, 6, 4)
    windows(m, True, 0, (4, 14), 23)
    windows(m, False, 0, (4, 16), 23)
    windows(m, True, 0, (13,), 8)
    m.on_wall(False, 0, 6, 1, 6, 16, "door")
    windows(m, False, 0, (18,), 8, 5, 7)
    m.on_wall(False, 3, 31, 8, 18, 8, "dark")
    m.box(30, 0, 0, 50, 3, 7, "plinth", "plinth", "ledge")
    m.face([(29, -3, 16), (51, -3, 16), (51, 3, 20), (29, 3, 20)], "redcloth")
    m.face([(29, -3, 14), (51, -3, 14), (51, -3, 16), (29, -3, 16)], "redcloth")
    m.frame_gable_y(0, 0, 27, 24, 35, 9, 18)
    m.frame_gable_y(27, 3, 52, 24, 19, 0)
    m.beam((27, 13.5, 28), (52, 13.5, 28)), m.beam((52, 3, 19), (52, 13.5, 28), (52, 24, 19))
    c = Canvas(m, 108, 84, (42, 76)).paint()
    sign(c, 7, 37, ["yyyyyyy", "yyccEyx", "yycEbbx", "yccCEbx", "ycCCEbx", "yccCbxx", "yycExyx", "yyyyyyx"], look(y=(199, 191, 175), x=(159, 147, 131)))
    p = look()
    for i, k in enumerate((33, 37, 41, 45)):         # jars let into the counter
        u, v = at(c, k, 0, 7)
        c.stamp(u, v - 2, [("cC", "oO", "cE", "wU")[i], "EE"], p)
    u, v = at(c, 30, -13)                            # a table with a jug and a loaf, a bench before it
    c.stamp(u - 8, v - 9, ["......cE....oe....", "......CEC..oOOe...", "...aaabaabbaabbbk.", "aabbabbabbabbbkkk.", "bbbbbbbbbbkkkkK.k.", "k.kK......kK....k.", "k..k......k.......",
                           "...aabbabbabk.....", "...bkkkkkkkkK.....", "...k.......k......"], p)
    u, v = at(c, 56, -2)
    c.stamp(u - 5, v - 8, CASK, p), c.stamp(u + 1, v - 6, AMPHORA, p)
    ivy(c, *at(c, 0, 24), 3, 6, 4, 6)
    grass(c, (at(c, -3, 14), at(c, 46, -9)))
    return c, dict(smoke=tuple(at(c, 43, 19, 38)))


def inn():
    """A house round a yard with a gallery, a wing of three floors, the gate for carts, a sign with grapes."""
    m = Model()
    walls(m, 0, 0, 36, 32, 27)
    ledge(m, 0, 0, 36, 32, 14)
    m.court(0, 0, 36, 32, 27, 8, 9, "tile", 2.5, (12, 9), "soot")
    walls(m, 36, 6, 60, 30, 42)
    ledge(m, 36, 6, 60, 30, 28)
    m.gable_y(36, 6, 60, 30, 42, 9, "red", W, 3)
    walls(m, 6, 32, 28, 46, 18)
    m.gable_y(6, 32, 28, 46, 18, 7, "brown", W, 2.5)
    windows(m, True, 0, (3, 12, 21), 17, 4, 6)
    windows(m, False, 0, (4, 14, 25), 17, 5, 6)
    windows(m, False, 6, (40, 50), 31, 5, 7)
    windows(m, False, 6, (40, 50), 17, 5, 7)
    windows(m, True, 6, (36,), 8)
    m.arch(False, 0, 16, 0, 13, 13, "dark")
    m.on_wall(False, 0, 5, 0, 6, 13, "door")
    m.on_wall(False, 6, 44, 0, 7, 12, "dark")
    m.arch(True, 0, 9, 0, 10, 12, "dark")
    rail(m, 36, 6, 60, 26, 28, left=False, out=5)
    m.frame_box(0, 0, 36, 32, 27, 14)
    m.beam((9, 9, 35), (27, 9, 35), (27, 23, 35), (9, 23, 35), (9, 9, 35))
    m.frame_gable_y(36, 6, 60, 30, 42, 9, 21)
    m.frame_gable_y(6, 32, 28, 46, 18, 7)
    c = Canvas(m, 122, 98, (54, 88)).paint()
    grape = ["yyLlyyy", "yLlkLyx", "yqvqvyx", "yvqvVyx", "yyqvVxx", "yyvVyyx", "yyyVyyx", "yyyyyyx"]
    sign(c, 12, 43, grape, look(y=(219, 199, 151), x=(191, 163, 115)))
    p = look()
    u, v = at(c, 52, -1)
    c.stamp(u - 4, v - 8, CASK, p), c.stamp(u + 3, v - 10, CASK, p)
    cloth = look()
    for i in range(6):                               # bedding aired on the gallery
        c.stamp(*[a + b for a, b in zip(at(c, 42 + i, 1, 33), (0, 0))], [["W", "w", "W", "w", "U"], ["w", "W", "w", "U", "U"]][i % 2], cloth)
    for i in range(4):
        c.stamp(*at(c, 52 + i, 1, 33), [["r", "R", "r", "D"], ["R", "r", "R", "D"]][i % 2], cloth)
    ivy(c, *at(c, 6, 45), 4, 7, 3, 4)
    grass(c, (at(c, 34, -5), at(c, -3, 30)))
    return c, {}


def loom(m, x, y, w, h):
    """An upright loom on a wall that looks to the right."""
    m.on_wall(False, y, x, 1, w, h, "post", .5, 1.5)


def weavingmill():
    """A long house with a wide opening in which a loom stands with half a carpet; a wing with an open loft from which dyed cloths hang;
    three vats of dye, a basket of wool."""
    m = Model()
    walls(m, 0, 4, 34, 26, 21)
    m.gable_x(0, 4, 34, 26, 21, 10, "orange", W, 3)
    windows(m, True, 0, (11,), 8, 5, 8)
    m.on_wall(False, 4, 3, 0, 6, 15, "door")
    m.on_wall(False, 4, 12, 1, 19, 16, "black", .3, 1.2)
    for k in (11, 31):
        m.on_wall(False, 4, k, 0, 1.8, 18, "post", 1, 1.5)
    m.on_wall(False, 4, 10, 16.4, 23, 2, "post", 1, 1.5)
    walls(m, 34, 0, 56, 26, 26)
    ledge(m, 34, 0, 56, 26, 20)
    m.box(34, 0, 26, 56, 26, 38, None, None, None)
    m.face([(34.6, 5, 26), (56, 5, 26), (56, 5, 38), (34.6, 5, 38)], "gloom"), m.face([(39, 0, 26), (39, 26, 26), (39, 26, 38), (39, 0, 38)], "gloom")
    m.face([(34, 0, 26), (56, 0, 26), (56, 26, 26), (34, 26, 26)], "loft")
    for k in (34, 44, 54.4):
        m.on_wall(False, 0, k, 26, 1.7, 12, "post", 0, 1.6)
    for k in (0, 12, 24.4):
        m.on_wall(True, 34, k, 26, 1.6, 12, "post", 0, 1.6)
    m.on_wall(False, 0, 34, 27, 22, 1.6, "rail", 1, 1.6), m.on_wall(True, 34, 0, 27, 26, 1.6, "rail", 1, 1.6)
    m.gable_y(34, 0, 56, 26, 38, 9, "brown", W, 3)
    windows(m, False, 0, (38, 47), 9, 5, 7)
    # the vats
    for k, dye in ((44, "dyeblue"), (32, "dyered"), (20, "dyeyellow")):
        m.cylinder(k, -9, 0, 5.4, 5.4, "staves", "timber", None, 24, 1.2), m.face(m.ring(k, -9, 5.7, 4, 24), dye, 1.5)
    m.frame_box(0, 4, 34, 26, 21, 10)
    m.beam((0, 4, 21), (0, 15, 31), (0, 26, 21)), m.beam((0, 15, 31), (34, 15, 31))
    m.frame_gable_y(34, 0, 56, 26, 38, 9, 20)
    c = Canvas(m, 108, 92, (38, 80)).paint()
    p = look()
    u, v = at(c, 15, 3, 2)                           # the loom: beam, warp, the finished part with its pattern
    rows = ["abbbbbbbbbbbk", "bW.w.W.w.W.wk", "bw.W.w.W.w.Wk", "bW.w.W.w.W.wk", "bw.W.w.W.w.Wk", "bRrRyRrRyRrRk", "brYrRrYrRrYrk", "bRrRyRrRyRrRk", "bxzxXxzxXxzxk", "bbbbbbbbbbbbk", "k...........K"]
    for i in range(13):
        for j, row in enumerate(rows):
            if row[i] != ".":
                c.stamp(u + i, v - 12 + j - i // 3, [row[i]], p)
    for front, k, w, col, deep in ((1, 36.4, 6, "rRD", 11), (1, 46.4, 7, "yYZ", 9), (0, 2, 7, "zxX", 9), (0, 14.5, 8, "rRD", 8)):      # cloths below the beam of the loft
        for i in range(w):
            u, v = at(c, k + i, 0, 37) if front else at(c, 34, k + i, 37)
            for j in range(deep - (i % 3 == 1)):
                c.stamp(u, v + j, [col[0 if i % 3 == 0 and front or not front and i % 3 != 1 else 2 if j == deep - 2 or i == w - 1 and front else 1]], p)
    u, v = at(c, 7, -7)
    c.stamp(u - 4, v - 6, ["..wW...", ".WwWwU.", "WwwUwUU", "abababk", "babkbkK", ".bkbkK."], p)
    ivy(c, *at(c, 0, 25), 3, 6, 5, 4)
    grass(c, (at(c, -5, 8), at(c, 56, -7)))
    return c, {}


def stonemason():
    """A house with a workshop that is open to the front; in its dark opening stands a finished statue; a column on trestles along the
    wall, blocks, a capital."""
    m = Model()
    walls(m, 0, 10, 28, 34, 35)
    ledge(m, 0, 10, 28, 34, 20)
    m.gable_y(0, 10, 28, 34, 35, 9, "orange", W, 3)
    windows(m, True, 0, (13, 25), 24, 4, 7), windows(m, False, 10, (5, 17), 24, 5, 7)
    m.on_wall(False, 10, 5, 1, 6, 15, "door"), windows(m, False, 10, (18,), 9, 5, 7)
    m.box(28, 14, 0, 58, 34, 20, None, "soot", None)
    m.box(56, 6, 0, 59, 34, 19, W, W, None), m.box(28, 6, 17, 59, 8, 19.6, "ledge", "ledge", None, 1.2)
    m.face([(26, 3, 19), (61, 3, 19), (61, 34, 29), (26, 34, 29)], "brown")
    for k in (30, 57.4):
        m.cylinder(k, 6, 0, 18, 1.8, "marble", n=16, weight=1.7)
    m.face([(26, 0, .1), (58, 0, .1), (58, 14, .1), (28, 14, .1)], "slabs2")
    # the column at the left wall
    for k in (9, 26):
        m.box(-12, k, 0, -4, k + 2, 3, "rail", "rail", "rail")
    m.tube([(-8, 4, 6), (-8, 32, 6)], 3.6, "marble", 18, 1.2)
    # blocks and the foot of the statue
    m.box(49, -8, 0, 59, -1, 6, W, W, W), m.box(51, -6, 6, 58, -1, 11, W, W, W), m.box(18, -11, 0, 25, -5, 5, W, W, W)
    m.box(35, -1, 0, 43, 6, 6, "ledge", W, "ledge")
    m.frame_gable_y(0, 10, 28, 34, 35, 9, 20)
    m.frame_lean(28, 6, 59, 34, 18, 11)
    c = Canvas(m, 118, 92, (50, 78)).paint()
    p = look()
    u, v = at(c, 39, 2, 6)                           # the statue
    c.stamp(u - 4, v - 16, ["...wU...", "..WwUT..", "..wwUT..", "...wU...", ".WwwUUT.", "WwwUwUUT", "WwWwUTUT", ".wWwUTST", ".WWwUTT.", ".WwwUTS.", ".wWwUTT.", ".WwUwTT.", ".WwUwTS.", "WwwUwUTT", "WwUwUUTS", "wwUwUUTT"], p)
    u, v = at(c, 34, -11)                            # a capital
    c.stamp(u - 5, v - 7, ["WWWWWWWWU", "wUwUwUUTT", ".wUwUUTT.", "..wUUTT..", "..WwUTT..", "..WwUTS.."], p)
    for x, y in ((14, -6), (42, -8), (10, 1), (28, -15)):
        u, v = at(c, x, y)
        c.stamp(u, v - 1, ["WwU", ".TS"] if dice(x, y) > .4 else ["wT"], p)
    u, v = at(c, 14, 7)                              # mallet and chisels at the wall
    c.stamp(u, v - 6, ["aab", "bbk", ".b.", ".b.", ".k."], p)
    ivy(c, *at(c, 0, 33), 4, 7, 3, 7)
    grass(c, (at(c, 62, 0), at(c, 4, -4)))
    return c, {}


def winery():
    """The press with its long beam below a roof, big round jars half in the ground, casks, baskets of grapes, vines on the wall."""
    m = Model()
    walls(m, 0, 8, 26, 32, 31)
    ledge(m, 0, 8, 26, 32, 16)
    m.gable_y(0, 8, 26, 32, 31, 9, "brown", W, 3)
    windows(m, True, 0, (13, 23), 20, 4, 7)
    windows(m, False, 8, (4, 16), 20, 5, 7)
    m.on_wall(False, 8, 5, 1, 6, 14, "door")
    m.box(26, 12, 0, 54, 32, 20, None, "deep", None)
    m.box(54, 4, 0, 57, 32, 16.5, W, W, None)
    m.face([(25, 0, 17), (59, 0, 17), (59, 32, 30), (25, 32, 30)], "orange")
    for k in (27, 41, 55):
        m.cylinder(k, 3, 0, 17.5, 1.7, "marble", n=16, weight=1.6)
    # the press: basket, screw, beam
    m.cylinder(36, 7, 0, 3, 7, "stone", "stone")
    m.cylinder(36, 7, 3, 9, 4.6, "staves", "char")
    m.tube([(29, 7, 12), (53, 7, 13)], 1.4, "timber", 8, 1.6)
    m.tube([(50, 7, 0), (50, 7, 15)], 1.1, "oldtimber", 8, 1.6)
    # round jars in the ground
    for x, y in ((14, -8), (24, -10), (18, 0)):
        m.ball(x, y, 1, 5, "pot", 1.0, 24)
        m.cylinder(x, y, 5, 6.6, 2.7, "pot", "soot", None, 20)
    m.frame_gable_y(0, 8, 26, 32, 31, 9, 16)
    m.frame_lean(26, 3, 56, 32, 17, 12)
    c = Canvas(m, 112, 86, (42, 74)).paint()
    p = look()
    u, v = at(c, 41, -8)
    c.stamp(u - 5, v - 6, ["..vqV...", ".qvVqvV.", "vqVvqVVq", "aababkbk", "bababkkK", ".babkkK."], p)
    u, v = at(c, 52, -5)
    c.stamp(u - 3, v - 6, CASK, p), c.stamp(u + 4, v - 8, CASK, p)
    for i, (y, z) in enumerate(((10, 14), (14, 16), (18, 14), (22, 16), (27, 14))):     # a vine along the left wall
        u, v = at(c, 0, y, z)
        c.stamp(u - 1, v, [".lL.", "lLLM", "LqvM", ".vV."] if i % 2 else ["lL..", "LlLM", ".LMM"], p, "bush")
    ivy(c, *at(c, 0, 30), 3, 6, 3, 8)
    grass(c, (at(c, 8, -10), at(c, 33, -12)))
    return c, {}


SHEEP = ["....wWWWww...", "nn.WWWWWWWw..", "nGnWWWwWWwU..", "nnnWWwWwwUU..", ".n.wwwUwUUT..", "...TUUTUTTS..", "...n.n..n.n.."]


def sheepfarm():
    """A barn of boards with a door for the hay, a low house, a pen with sheep behind a wall of rough stones, a trough."""
    m = Model()
    m.box(26, 14, 0, 54, 36, 22, "boards", "boards", None)
    m.gable_x(26, 14, 54, 36, 22, 13, "brown", "boards", 3)
    m.on_wall(False, 14, 33, 0, 12, 16, "dark")
    m.on_wall(True, 26, 22, 21, 6, 8, "black")
    walls(m, 0, 16, 26, 36, 18)
    m.gable_y(0, 16, 26, 36, 18, 9, "orange", W, 3)
    windows(m, True, 0, (21, 29), 8, 4, 7)
    windows(m, False, 16, (4,), 8, 5, 7)
    m.on_wall(False, 16, 15, 0, 6, 14, "door")
    # the pen
    m.box(24, -13, 0, 56, -11, 5, "stones", "stones", "ledge")
    m.box(22, -13, 0, 24, 6, 5, "stones", "stones", "ledge")
    m.box(56, -13, 0, 58, 10, 5, "stones", "stones", "ledge")
    m.face([(24, -11, .2), (56, -11, .2), (56, 14, .2), (24, 14, .2)], "mud")
    m.box(44, 6, 0, 54, 10, 3, "rail", "rail", "water")
    m.frame_box(26, 14, 54, 36, 22, 11)
    m.beam((26, 14, 22), (26, 25, 35), (26, 36, 22)), m.beam((26, 25, 35), (54, 25, 35), (54, 14, 22))
    m.frame_gable_y(0, 16, 26, 36, 18, 9)
    c = Canvas(m, 116, 84, (44, 66)).paint()
    p = look()
    for x, y, flip in ((31, 6, 0), (47, 1, 1), (35, -6, 1)):
        u, v = at(c, x, y)
        c.stamp(u - 5, v - 5, [r[::-1] if flip else r for r in SHEEP], p)
    u, v = at(c, 28, 24, 24)                         # hay in the door of the loft
    c.stamp(u - 4, v - 1, ["yYy.", "YyYZ", "ZYZY", ".Z.Z"], p)
    ivy(c, *at(c, 0, 35), 4, 6, 3, 4)
    ivy(c, *at(c, 59, 9), 3, 5, 7)
    grass(c, (at(c, 20, -10), at(c, 38, -16), at(c, 6, 12)))
    return c, {}


def market():
    """A yard with a covered walk on columns round two sides, stalls with striped cloths before it, jars, sacks, a cart of cabbages."""
    m = Model()
    m.face([(-4, -8, 0), (54, -8, 0), (56, 26, 0), (-4, 30, 0)], "slabs")
    walls(m, 18, 20, 58, 40, 24)
    m.gable_x(18, 20, 58, 40, 24, 10, "orange", W, 3)
    for k in (23, 45, 53):
        m.on_wall(False, 20, k, 14, 4, 7, "lattice")
    m.on_wall(False, 20, 33, 0, 7, 15, "door")
    walls(m, 0, 30, 18, 44, 34)
    ledge(m, 0, 30, 18, 44, 20)
    m.hip(0, 30, 18, 44, 34, 9, "red", 3)
    windows(m, True, 0, (34,), 24, 4, 7)
    windows(m, False, 30, (6,), 24, 5, 7)
    m.arch(True, 0, 32, 0, 9, 14, "dark")
    m.face([(17, 11, 14), (30, 11, 14), (30, 20, 18), (17, 20, 18)], "tile"), m.face([(42, 11, 14), (59, 11, 14), (59, 20, 18), (42, 20, 18)], "tile")
    for k in (19, 28, 44, 51, 57):
        m.cylinder(k, 12.5, 0, 14.5, 1.4, "marble", n=14, weight=1.6)

    def stall(x0, y0, x1, y1, cloth, high=16):
        m.box(x0, y0, 0, x1, y1, 6, "planks", "planks", "timber")
        for x, y in ((x0, y0), (x1, y0), (x0, y1), (x1, y1)):
            m.tube([(x, y, 6), (x, y, high)], .9, "timber", 6, 1.8)
        m.face([(x0 - 2, y0 - 3, high - 1), (x1 + 2, y0 - 3, high - 1), (x1 + 2, y1 + 1, high + 4), (x0 - 2, y1 + 1, high + 4)], cloth)
        m.face([(x0 - 2, y0 - 3, high - 3), (x1 + 2, y0 - 3, high - 3), (x1 + 2, y0 - 3, high - 1), (x0 - 2, y0 - 3, high - 1)], cloth)
    stall(-6, 8, 9, 17, "redcloth")
    stall(16, -8, 34, 0, "bluecloth")
    m.frame_box(18, 20, 58, 40, 24, 12)
    m.beam((18, 20, 24), (18, 30, 34), (18, 40, 24)), m.beam((18, 30, 34), (58, 30, 34), (58, 20, 24))
    m.frame_box(0, 30, 18, 44, 34, 20)
    c = Canvas(m, 122, 98, (54, 82)).paint()
    p = look()
    for x, y, rows in ((-4, 8, [".rR.oO.lL.", "rRDoOelLM."]), (18, -8, [".yY.vV.wU..", "yYZvVqwUTcE"])):
        for i in range(len(rows[1])):
            u, v = at(c, x + 1 + i * 1.1, y, 6)
            c.stamp(u, v - 2, [rows[0][i], rows[1][i]], p)
    u, v = at(c, 46, -3)                             # a cart of cabbages
    c.stamp(u - 7, v - 11, ["....lLl.....", "..lLlLLlL...", ".lLMlLLMLM..", "aabbbbbbbbbbk", "abkbkbkbkkkk.", ".bbkkbkkbkk..", "..bggb..bggb.", ".bg..gb.g..gk", ".bg..gb.g..gk", "..bggk..bggk."], p)
    u, v = at(c, 4, -2)
    c.stamp(u - 6, v - 6, SACK, p), c.stamp(u - 1, v - 5, SACK, p), c.stamp(u + 6, v - 9, AMPHORA, p)
    ivy(c, *at(c, 0, 44), 4, 7, 3, 6)
    return c, {}


def ferryyard():
    """A boathouse with two wide arches, a dwelling with a gallery; at its left a boat on rollers, half planked, with its ribs; oars, rope."""
    m = Model()
    walls(m, 0, 6, 38, 30, 22)
    m.gable_x(0, 6, 38, 30, 22, 11, "tile", W, 3)
    m.arch(False, 6, 2, 0, 16, 19, "bricks", .2, 1), m.arch(False, 6, 20, 0, 16, 19, "bricks", .2, 1)
    m.arch(False, 6, 3.6, 0, 12.8, 17, "dark", .5), m.arch(False, 6, 21.6, 0, 12.8, 17, "dark", .5)
    windows(m, True, 0, (16,), 21, 4, 6)
    walls(m, 38, 2, 58, 26, 34)
    m.gable_y(38, 2, 58, 26, 34, 9, "orange", W, 3)
    rail(m, 38, 2, 58, 22, 19, left=False, out=5)
    m.on_wall(False, 2, 42, 0, 6, 14, "door")
    m.on_wall(False, 2, 43, 19, 6, 11, "dark")
    windows(m, False, 2, (52,), 23, 4, 6), windows(m, False, 2, (51,), 7, 5, 7)
    m.face([(-22, 2, .1), (-3, -2, .1), (38, -8, .1), (38, 6, .1), (0, 6, .1), (-4, 32, .1), (-20, 32, .1)], "slabs")
    for k in (7, 16, 25):
        m.log((-19, k, 1.4), (-5, k, 1.4), 1.4, "bark")
    # the boat, seen from its side
    y0, y1, x = 0, 32, -12
    n = 14

    def rib(t, side, k):
        w = 6.4 * (1 - (2 * t - 1) ** 4) * (.55 + .45 * k)
        return x + side * w, y0 + (y1 - y0) * t, 3 + 7 * k + 6 * (2 * t - 1) ** 4 * k
    for i in range(n):
        for j in range(4):
            a, b = i / n, (i + 1) / n
            for side in (-1, 1):
                m.face([rib(a, side, j / 4), rib(b, side, j / 4), rib(b, side, (j + 1) / 4), rib(a, side, (j + 1) / 4)], "strakes" if side < 0 else "char", 1.2)
    for i in range(2, n - 1, 2):
        m.tube([rib(i / n, 1, 1.3), rib(i / n, 1, .5)], .8, "timber", 6, 1.6), m.tube([rib(i / n, 1, .9), rib(i / n, -1, .9)], .8, "timber", 6, 1.6)
    for t in (.02, .98):
        q = rib(t, 0, 1)
        m.tube([(q[0], q[1], 6), (q[0], q[1] + (3 if t > .5 else -3), 18)], 1.2, "timber", 6, 1.8)
    m.frame_box(0, 6, 38, 30, 22, 11)
    m.beam((0, 6, 22), (0, 18, 33), (0, 30, 22)), m.beam((0, 18, 33), (38, 18, 33), (38, 6, 22))
    m.frame_gable_y(38, 2, 58, 26, 34, 9, 18)
    c = Canvas(m, 128, 96, (56, 80)).paint()
    p = look()
    u, v = at(c, 38, 2)
    for i, q in enumerate((0, 3)):                   # oars between the arches and at the dwelling
        c.stamp(u - 20 - q + 3, v - 13 + q // 3, ["ab", "ab", "bk", "b.", "b.", "k.", "b.", "b.", "k.", "b.", "b.", "k.", "b.", "k.", "b."], p)
    u, v = at(c, 57, -4)
    c.stamp(u - 4, v - 7, CASK, p)
    u, v = at(c, 24, -7)                             # a coil of rope and boards
    c.stamp(u - 4, v - 3, [".aabb..", "ab..kba", "abkkbbk", ".bbkkk."], p)
    grass(c, (at(c, -4, -6), at(c, 48, -8)))
    return c, {}


BANNER = ["....Y....", "..YYyYY..", "....Y....", ".rrRrRrD.", ".rYYyYrD.", ".RYrRYRD.", ".rYYyYrD.", ".RrRrRRD.", ".Y.Y.Y.Y.", "....b....", "....b....", "....k....", "....b....", "....b....", "....k....", "....b....", "....k...."]


def barracks():
    """Two long houses with a gate between them, over it a gallery; the standard of a troop, shields in a row, spears in a rack."""
    m = Model()
    walls(m, 0, 0, 22, 34, 22)
    m.gable_y(0, 0, 22, 34, 22, 9, "red", W, 3)
    walls(m, 38, 6, 60, 36, 22)
    m.gable_y(38, 6, 60, 36, 22, 9, "red", W, 3)
    walls(m, 22, 2, 38, 30, 33)
    ledge(m, 22, 2, 38, 30, 21)
    m.hip(22, 2, 38, 30, 33, 9, "tile", 2.5)
    m.arch(False, 2, 24.5, 0, 11, 18, "dark")
    windows(m, False, 2, (24.5, 31.5), 24, 4, 6)
    windows(m, True, 0, (4, 13, 22), 9, 4, 7)
    m.on_wall(False, 0, 8, 0, 6, 15, "door")
    windows(m, False, 0, (9,), 20, 4, 5)
    windows(m, False, 6, (42, 52), 11, 5, 7)
    windows(m, False, 6, (47,), 20, 4, 5)
    m.face([(18, -14, 0), (40, -14, 0), (38, 2, 0), (22, 2, 0)], "gravel")
    m.frame_gable_y(0, 0, 22, 34, 22, 9, 11)
    m.frame_gable_y(38, 6, 60, 36, 22, 9, 11)
    m.frame_box(22, 2, 38, 30, 33, 20)
    c = Canvas(m, 118, 84, (46, 72)).paint()
    p = look()
    u, v = at(c, 42, -13)
    c.stamp(u - 4, v - 16, BANNER, p)
    for i, x in enumerate((47, 52, 57)):             # shields at the wall
        u, v = at(c, x, 4)
        c.stamp(u - 1, v - 8, ["rrRD", "rYRD", "rYYD", "YyYY", "RYYD", "rYRD", "rRDD"], p)
    u, v = at(c, -10, 14)                            # spears in a rack
    c.stamp(u - 6, v - 11, ["..H..H..H...", "..h..h..h...", "..b..b..b...", "..b..k..b...", "..k..b..k...", "..b..b..b...", "aabbabbabbk.", "k.b..b..b.K.", "k.k..b..k.K.", "k.b..k..b.K.", "aabbabbabbk.", "k.........K."], p)
    ivy(c, *at(c, 0, 34), 4, 7, 3, 5)
    grass(c, (at(c, 10, -8), at(c, 58, -2)))
    return c, {}


def oval(m, x, y, r, z0, z1, mat, a=0.0, b=1.0, n=64, weight=1.0, squeeze=1.0, r1=None):
    """A part of an upright ring, or of a slanting one if `r1` is given."""
    pts = lambda q, z: [(x + q * math.cos(2 * math.pi * (a + (b - a) * i / n)) / 1.291, y + squeeze * q * math.sin(2 * math.pi * (a + (b - a) * i / n)) / 1.581, z) for i in range(n + 1)]
    low, high = pts(r, z0), pts(r if r1 is None else r1, z1)
    g = ("round", m.part())
    for i in range(n):
        m.face([low[i], low[i + 1], high[i + 1], high[i]], mat, weight, g)


def arcade(rows):
    """The outside of an arena: storeys of arches between flat pillars, a ledge above each; `rows`: (foot, height, arches round it)."""
    def paint(p):
        t = math.atan2((p.Y - 21) * 1.581, (p.X - 24) * 1.291) / (2 * math.pi)
        r = R["plaster"]
        i = 1.4 + p.tone * 6.6 + (soft(p.x, p.y, 2, 4, 5) - .5) * 1.6 - (1.2 if p.shade else 0)
        for foot, high, n in rows:
            if foot <= p.Z < foot + high:
                k = p.Z - foot
                if k > high - 2.0:
                    return pick(r, i + 1.6)
                q = abs((t * n) % 1 - .5) * 2                    # 0 in the middle of an arch, 1 at a pillar
                top = high - 4.4
                if k < top - (3.2 * (q / .62) ** 3 if q < .62 else 99) and k > .6:
                    return (0, 0, 0) if q < .46 or p.tone > .5 else R["grey"][1]
                if q > .84:
                    return pick(r, i + .9)
                return pick(r, i - .4)
        return pick(R["red"], 1.4 + p.tone * 5) if p.Z < rows[0][0] else pick(r, i + 1.2)
    return paint


def seats(p):
    """Steps of stone in a ring."""
    i = 2.0 + p.tone * 4.6 + (dice(p.x, p.y, 4) - .5) * .8 + (1.5 if int(p.Z * .62 + 40.2) % 2 else -.6)
    return pick(R["plaster"], i - (1.6 if p.shade else 0))


def arena():
    """A ring of low arches round a place of sand, steps of stone behind it under a striped cloth, a gate house with columns."""
    m = Model()
    x, y, r = 24, 21, 42
    oval(m, x, y, r, 0, 15, "arches", n=90)
    oval(m, x, y, r + 1, 15, 16.6, "ledge", n=90, weight=1.4)
    m.face(m.ring(x, y, 1, r - 2, 60), "sand")
    oval(m, x, y, r - 15, 1, 5, W, n=70)
    oval(m, x, y, r - 15, 5, 16, "steps", n=80, r1=r - 1)
    oval(m, x, y, r - 1.4, 16, 25, W, .02, .46, 50), oval(m, x, y, r - .6, 25, 26.6, "ledge", .02, .46, 50, weight=1.4)
    oval(m, x, y, r - 6, 14, 25, "steps", .02, .46, 50, r1=r - 2)
    oval(m, x, y, r - 15, 21, 26.4, "redcloth", .07, .41, 40, r1=r - 1.2)
    m.box(15, -13, 0, 34, 2, 8, "plinth", "plinth", None), m.box(15, -13, 8, 34, 2, 19, W, W, None)
    m.gable_y(15, -13, 34, 4, 19, 8, "red", W, 3)
    m.on_wall(False, -13, 20.6, 0, 7.4, 14.6, "door")
    for k in (17, 32):
        m.cylinder(k, -15, 0, 18, 1.6, "marble", n=16, weight=1.7)
    m.box(15.4, -16.4, 18, 34, -13, 20, "ledge", "ledge", "ledge", 1.3)
    windows(m, True, 15, (-8,), 10, 4, 6)
    for t in range(28):
        a, b = t / 28 * 2 * math.pi, (t + 1) / 28 * 2 * math.pi
        q, w = [(x + r * math.cos(v) / 1.291, y + r * math.sin(v) / 1.581) for v in (a, b)]
        for h in (0, 15) + ((25,) if t < 13 else ()):
            m.beam((*q, h), (*w, h))
        if t % 2 == 0:
            m.beam((*q, 0), (*q, 25 if t < 13 else 15))
    m.floor.append(m.ring(x, y, 0, r - 2, 40))
    m.frame_gable_y(15, -13, 34, 2, 19, 8)
    c = Canvas(m, 122, 100, (54, 76)).paint()
    p = look()
    for i, k in enumerate((.02, .13, .24, .35, .46)):
        u, v = at(c, x + (r - 1) * math.cos(2 * math.pi * k) / 1.291, y + (r - 1) * math.sin(2 * math.pi * k) / 1.581, 26)
        c.stamp(u, v - 8, ["Y", "b", "b", "k", "b", "b", "k", "b"], p)
        c.stamp(u + 1, v - 7, [["rrR.", "rRRD", "RD.."], ["zzx.", "zxxX", "xX.."]][i % 2], p)
    u, v = at(c, x - 9, y + 5)                       # a sword and a round shield on the sand
    c.stamp(u - 7, v - 5, ["H.....rrr..", ".Hh..rRyRD.", "..HhkRyYyRD", "...kbRRyRDD", "..k.bkDDDD."], p)
    ivy(c, *at(c, x - r / 1.291 - 1, y + 2), 4, 6, 3, 3)
    ivy(c, *at(c, 50, -2), 4, 6, 8)
    grass(c, (at(c, 8, -13), at(c, 40, -13)))
    return c, {}


def colosseum():
    """Two storeys of arches round the sand, the upper one broken off at the left; steps of stone, a cloth against the sun."""
    m = Model()
    x, y, r = 24, 21, 47
    oval(m, x, y, r, 0, 17, "arcade", n=90)
    oval(m, x, y, r + 1, 17, 18.6, "ledge", n=90, weight=1.4)
    oval(m, x, y, r - 1.5, 17, 32, "arcade", -.13, .47, 60)
    oval(m, x, y, r - .4, 32, 33.6, "ledge", -.13, .47, 60, weight=1.4)
    m.face(m.ring(x, y, 1, r - 2, 60), "sand")
    oval(m, x, y, r - 20, 1, 6, W, n=70)
    oval(m, x, y, r - 20, 6, 18, "steps", n=80, r1=r - 1)
    oval(m, x, y, r - 9, 14, 30, "steps", -.12, .46, 60, r1=r - 2.4)
    oval(m, x, y, r - 17, 28, 33.6, "redcloth", .0, .2, 24, r1=r - 1.4)
    m.box(17, -12, 0, 31, 0, 20, W, W, None)
    m.gable_y(17, -12, 31, 2, 20, 7, "red", W, 2.5)
    m.on_wall(False, -12, 20.4, 0, 7, 14.6, "door")
    for t in range(28):
        a, b = t / 28 * 2 * math.pi, (t + 1) / 28 * 2 * math.pi
        q, w = [(x + r * math.cos(v) / 1.291, y + r * math.sin(v) / 1.581) for v in (a, b)]
        for h in (0, 17) + ((32,) if t < 13 else ()):
            m.beam((*q, h), (*w, h))
        if t % 2 == 0:
            m.beam((*q, 0), (*q, 32 if t < 13 else 17))
    m.floor.append(m.ring(x, y, 0, r - 2, 40))
    c = Canvas(m, 130, 112, (58, 82)).paint()
    p = look()
    for i, k in enumerate((-.1, .02, .14, .26, .38, .46)):
        u, v = at(c, x + (r - 1) * math.cos(2 * math.pi * k) / 1.291, y + (r - 1) * math.sin(2 * math.pi * k) / 1.581, 33)
        c.stamp(u, v - 7, ["Y", "b", "b", "k", "b", "b", "k"], p)
        c.stamp(u + 1, v - 6, [["rrR.", "rRRD", "RD.."], ["yyY.", "yYYZ", "YZ.."]][i % 2], p)
    ivy(c, *at(c, x - r / 1.291 - 1, y + 2), 4, 7, 3, 5)
    ivy(c, *at(c, 52, -1), 5, 7, 8, 3)
    grass(c, (at(c, 8, -16), at(c, 38, -13)))
    return c, {}


def trainingcamp():
    """A house for the troop on a low rampart with stakes, a wooden tower, on the ground posts with arms of wood, a rack, a drum."""
    m = Model()
    m.box(14, 16, 0, 56, 40, 22, "stones", "stones", None)
    m.gable_x(14, 16, 56, 40, 22, 11, "red", W, 3)
    windows(m, False, 16, (20, 46), 9, 5, 7)
    windows(m, True, 14, (25,), 10, 5, 8)
    m.on_wall(False, 16, 33, 0, 7, 15, "door")
    m.box(40, 24, 22, 54, 38, 46, "boards", "boards", None)
    rail(m, 40, 24, 54, 38, 40, out=3)
    m.hip(40, 24, 54, 38, 49, 9, "brown", 3)
    for x, y in ((40, 24), (54, 24), (40, 38)):
        m.tube([(x, y, 40), (x, y, 50)], .9, "timber", 6, 1.8)
    # the place before it with its stakes
    ring = [(-8, 30), (-8, 2), (4, -10), (26, -10)]
    m.face([(-7, 30, .2), (-7, 2, .2), (4, -9, .2), (52, -9, .2), (56, 16, .2), (14, 16, .2), (14, 30, .2)], "sand")
    for (a, b), (e, f) in zip(ring, ring[1:]):
        m.face([(a, b, 0), (e, f, 0), (e, f, 9), (a, b, 9)], "palisade", 1.2)
    m.face([(42, -10, 0), (56, -10, 0), (56, -10, 9), (42, -10, 9)], "palisade", 1.2)
    m.face([(56, -10, 0), (60, 12, 0), (60, 12, 9), (56, -10, 9)], "palisade", 1.2)
    m.frame_box(14, 16, 56, 40, 22, 11)
    m.beam((14, 16, 22), (14, 28, 33), (14, 40, 22)), m.beam((14, 28, 33), (40, 28, 33))
    m.frame_box(40, 24, 54, 38, 46, 34, False)
    c = Canvas(m, 124, 100, (52, 84)).paint()
    p = look()
    man = ["..aa..", "..bb..", "abbbbk", "..bk..", ".rRRD.", ".RyyD.", ".rRRD.", "..bk..", "..bk..", "..kK.."]
    for x, y in ((2, 16), (8, 4), (24, 2)):
        u, v = at(c, x, y)
        c.stamp(u - 3, v - 10, man, p)
    u, v = at(c, 46, 6)
    c.stamp(u - 6, v - 11, ["..H..H..H..", "..b..b..b..", "..b..k..b..", "..k..b..k..", "aabbabbabbk", "k.b..b..b.K", "k.k..k..k.K", "aabbabbabbk", "k.........K"], p)
    u, v = at(c, 47, 38, 58)
    c.stamp(u, v - 9, ["Yrr..", "brRRD", "bRRD.", "kD...", "b....", "b....", "k....", "b....", "b...."], p)
    ivy(c, *at(c, 14, 41), 4, 7, 3, 4)
    grass(c, (at(c, 30, -12), at(c, -12, 10), at(c, 10, -12)))
    return c, {}


pixels.MATS.update(arcade=arcade(((1.5, 15.5, 22), (18.6, 13.4, 22))), steps=seats, strakes=lambda p: strakes(p), sea=lambda p: sea(p))


def strakes(p):
    """The planks of a boat."""
    row = int(p.Z * .8 + 40)
    i = 1.6 + 4.0 * p.tone + (dice(p.x // 6, row, 4) - .5) * 1.6 - (p.Z * .8 + 40 - row < .3) * 1.8 + (p.up < 1) * 2
    return pick(R["tan"], i)


def sea(p):
    """Water at a flat shore: dark, a few bright lines, grass at its ragged edge."""
    edge = min(p.up, p.down)
    if edge < 1 and dice(p.x // 2, p.y, 7) > .4 or min(p.left, p.right) < 4 and dice(p.x, p.y, 5) > .4:
        return pick(R["leaf"], dice(p.x, p.y, 4) * 4) if dice(p.x, p.y, 9) > .5 else None
    n = soft(p.x, p.y + p.x // 3, 5, 1.4, 6)
    return pick([(51, 51, 59), (0, 47, 123), (71, 75, 83), (0, 71, 147), (95, 99, 111), (0, 91, 163), (119, 127, 135), (199, 207, 215)],
                (4.6 if n > .72 else 3.0 if n > .45 else 1.6) + (dice(p.x, p.y) > .94) * 2.4)


def deepmine():
    """A green hill with rocks, on it a winch with a tread wheel under a tiled roof; the gate of beams, a column with hammer and pick,
    a cart and a heap of mixed ore."""
    m = Model()
    m.lathe(23, 22, [(38, 0), (35, 7), (28, 15), (19, 20), (4, 21)], "hill", 60)
    for i, (x, y, r, h) in enumerate(((-6, 20, 8, 13), (2, 8, 9, 13), (12, 4, 7, 12), (0, 32, 8, 12), (40, 6, 9, 12), (49, 16, 8, 9))):
        crag(m, x, y, r, h, i + 11)
    m.box(17, -3, 0, 33, 12, 18, "stones", "stones", "hill")
    m.on_wall(False, -3, 19, 0, 12, 15.5, "shaft", .3, 2)
    for x in (18.2, 31.4):
        m.tube([(x, -4, 0), (x, -4, 16)], 1.5, "timber", 6, 2)
    m.tube([(16, -4.4, 16.6), (33.8, -4.4, 16.6)], 1.7, "timber", 6, 2)
    # the winch
    for x, y in ((14, 14), (34, 14), (14, 31), (34, 31)):
        m.tube([(x, y, 12), (x, y, 40)], 1.3, "timber", 6, 1.7)
    m.hip(14, 14, 34, 31, 39, 10, "tile", 3.5)
    ring = lambda q, y: [(24 + q * math.cos(t) / 1.291, y, 29.5 + q * math.sin(t) / 1.0954) for t in [2 * math.pi * k / 20 for k in range(21)]]
    for (a, b, d), (e, f, g) in zip(ring(9, 18), ring(9, 18)[1:]):
        m.face([(a, 18, d), (e, 18, g), (e, 25, g), (a, 25, d)], "oldtimber")
    m.tube(ring(9.4, 18), .9, "timber", 6, 1.7)
    for k in range(3):
        t = math.pi * k / 3 + .3
        m.tube([(24 - 9 * math.cos(t) / 1.291, 17.6, 29.5 - 9 * math.sin(t) / 1.0954), (24 + 9 * math.cos(t) / 1.291, 17.6, 29.5 + 9 * math.sin(t) / 1.0954)], .6, "timber", 5, 1.5)
    m.cylinder(50, 2, 0, 2.6, 4, "marble", "white", None, 20, 1.3), m.cylinder(50, 2, 2.6, 30, 2.3, "marble", None, 2, 16, 1.5)
    m.cylinder(50, 2, 30, 32, 3.4, "marble", "white", None, 20, 1.5)
    m.lathe(42, -8, [(9, 0), (5, 6), (1, 10)], "ore", 24)
    m.frame_box(14, 4, 34, 28, 16)
    for x, y in ((14, 4), (34, 4), (14, 28), (34, 28)):
        m.beam((x, y, 16), (x, y, 40))
    m.beam((14, 4, 40), (34, 4, 40), (34, 28, 40), (14, 28, 40), (14, 4, 40)), m.beam((14, 4, 40), (24, 16, 50), (34, 4, 40))
    c = Canvas(m, 114, 96, (46, 82)).paint()
    bronze = dict(a=(231, 195, 159), b=(183, 131, 99), k=(111, 47, 31), K=(55, 7, 0))
    u, v = at(c, 50, 2, 32)
    c.stamp(u - 4, v - 9, ["ab.....aa", "abk..aabk", ".abkabbk.", "..abbk...", "..aabk...", ".ab.abk..", "ab...abk.", "bk....abk", ".k.kkkk.."], bronze)
    o = dict(ALL, a=(219, 199, 151), b=(167, 131, 83), k=(91, 47, 19), s=(35, 39, 35))
    u, v = at(c, 20, -13)
    c.stamp(u - 6, v - 9, ["...yhrRs.....", "..hhYrsRRs...", "bbabbbbbbbkk.", "bccbccbcckkK.", ".bccbccbckkK.", ".kkkkkkkkkK..", "..hgG..hgG...", ".hgGg.hgGg...", ".gG.G.gG.G...", "..GG...GG...."], o)
    for x, y, s in ((-8, 28, 8), (8, -2, 5), (52, 12, 3)):
        ivy(c, *at(c, x, y), 5, 7, s)
    grass(c, (at(c, 4, -6), at(c, 30, -16), at(c, -14, 14)))
    return c, {}


def ore(p):
    """A heap of stones of all kinds: grey, rusty, black, a few that glitter."""
    k = dice(p.x // 2, p.y // 2, 3)
    ramp = R["coal"] if k < .3 else R["copper"][:6] if k < .55 else R["grey"][1:8]
    return (243, 235, 111) if dice(p.x, p.y, 9) > .95 else pick(ramp, p.tone * 5 + (dice(p.x, p.y, 2) - .5) * 2)


pixels.MATS["ore"] = ore


def hill(p):
    """A slope overgrown with bushes: dark hollows, bright tufts, a stone here and there."""
    n = soft(p.x, p.y, 3.2, 2.2, 11) * .7 + soft(p.x, p.y, 1.3, 1.1, 4) * .3
    if dice(p.x // 3, p.y // 2, 21) > .965:
        return pick(R["plaster"], 2 + p.tone * 5)
    return pick([(0, 63, 23), (7, 87, 23), (31, 71, 0), (47, 91, 7), (39, 135, 27), (67, 115, 11), (91, 135, 19)], .4 + p.tone * 3.4 + (n - .5) * 7 + (dice(p.x, p.y, 4) - .5) - (1.2 if p.shade else 0))


pixels.MATS["hill"] = hill


def armorsmithy():
    """The forge in an arch of bricks with its chimney, a house beside it; on a rack a coat of bronze and helmets with crests, an anvil."""
    m = Model()
    walls(m, 20, 0, 50, 24, 23)
    m.gable_x(20, 0, 50, 24, 23, 11, "brown", W, 3)
    windows(m, False, 0, (41,), 9, 5, 7)
    m.on_wall(False, 0, 31, 1, 6, 15, "door")
    walls(m, 0, 2, 20, 26, 21)
    m.box(-1, 1, 21, 20, 26, 23.4, "ledge", None, "flat")
    m.arch(True, 0, 7, 0, 14, 16, "bricks", .2, 1)
    m.arch(True, 0, 8.6, 0, 10.8, 14, "dark", .4)
    m.arch(False, 2, 3, 0, 14, 16, "bricks", .2, 1)
    m.arch(False, 2, 4.4, 0, 11, 14, "dark", .4)
    m.box(7, 16, 23, 16, 24, 44, "bricks", "bricks", "rim")
    m.face([(8.6, 17.6, 44.2), (14.6, 17.6, 44.2), (14.6, 22.4, 44.2), (8.6, 22.4, 44.2)], "black", 1.4)
    walls(m, 6, 26, 26, 42, 26)
    m.gable_y(6, 26, 26, 42, 26, 8, "red", W, 2.5)
    windows(m, True, 6, (32,), 12, 4, 7)
    m.frame_gable_y(20, 0, 50, 24, 23, 0, 12)
    m.beam((20, 0, 23), (20, 12, 34), (20, 24, 23)), m.beam((20, 12, 34), (50, 12, 34), (50, 0, 23))
    m.frame_box(0, 2, 20, 26, 21, 10)
    m.frame_gable_y(6, 26, 26, 42, 26, 8, 13)
    c = Canvas(m, 108, 90, (50, 80)).paint()
    p = look()
    for x, y in (at(c, -.4, 12, 2), at(c, 7, 1.6, 1.6)):
        c.stamp(x - 2, y - 4, ["..e..", ".eO..", ".OyOe", "eyYyO", ".eOe."], p, "fire")
    # the rack: a coat of bronze between two helmets
    u, v = at(c, 40, -8)
    c.stamp(u - 10, v - 13, ["..rrR............rrR.", ".rrRRD..........rrRRD", ".HhhgR..a.aa.b..HhhgR", ".hyYgR.yYyyYYZ..hyYgR", ".hh.g..YyYYyZe..hh.g.", ".gh.g..yYyYYZe..gh.g.", "..b....YyYYZZe...b...", "..b.....yYYZe....b...", "aabaabbaYyYZebaabbbbk", "bkkkkkkkrRrRDkkkkkkkK", ".k......rRrRD......K.", ".k.......b.k.......K.", ".k.................K."], p)
    u, v = at(c, -8, 14)                             # the anvil
    c.stamp(u - 5, v - 6, [".HHHHhhg", "hhhhggG.", "..hgG...", "..bbk...", ".bbbkK..", ".bbkkK.."], p)
    ivy(c, *at(c, 6, 41), 4, 6, 3, 4)
    grass(c, (at(c, 22, -9), at(c, 2, -8)))
    return c, dict(smoke=tuple(at(c, 11.6, 20, 46)))


def scouthouse():
    """A small plastered house with a turret, open on all sides under its roof, a map painted on the wall, a knapsack and a staff."""
    m = Model()
    walls(m, 0, 0, 32, 24, 21)
    m.gable_x(0, 0, 32, 24, 21, 10, "red", W, 3)
    m.on_wall(False, 0, 9, 1, 6, 15, "door")
    windows(m, False, 0, (22,), 9, 5, 7)
    walls(m, 32, 4, 52, 25, 41)
    ledge(m, 32, 4, 52, 25, 24)
    windows(m, False, 4, (43,), 9, 5, 7)
    windows(m, False, 4, (39,), 29, 5, 7)
    windows(m, True, 32, (12,), 32, 4, 6)
    # the lookout: a gallery round a room of arches
    rail(m, 32, 4, 53, 25, 41, out=3)
    m.box(34, 6, 41, 51, 24, 54, W, W, None)
    for k in (35.4, 43):
        m.arch(False, 6, k, 41, 6.4, 10.5, "black")
    for k in (8, 16):
        m.arch(True, 34, k, 41, 5.4, 10.5, "black")
    for x, y in ((29.6, 1.6), (53, 1.6), (29.6, 25)):
        m.tube([(x, y, 41), (x, y, 54)], .8, "timber", 6, 1.9)
    m.hip(32, 4, 53, 26, 54, 10, "orange", 4)
    m.frame_box(0, 0, 32, 24, 21, 10)
    m.beam((0, 0, 21), (0, 12, 31), (0, 24, 21)), m.beam((0, 12, 31), (32, 12, 31), (32, 0, 21))
    m.frame_box(32, 4, 52, 25, 41, 24)
    c = Canvas(m, 104, 98, (36, 88)).paint()
    p = look(s=(203, 191, 131))
    chart = ["kkkkkkkkkk", "kslllszzzk", "kslLlszxzk", "kssllsszzk", "kszsslslsk", "kszzsslLsk", "kzxzzslrsk", "kzzzssssrk", "kkkkkkkkkk"]
    for i in range(14):                              # the map on the wall
        u, v = at(c, 0, 19 - i, 18)
        for j, row in enumerate(chart):
            c.stamp(u, v + j, [row[round(i * 9 / 13)]], p)
    u, v = at(c, 24, -5)                             # a knapsack with a rolled cloak, a staff at the wall
    c.stamp(u - 5, v - 8, [".rRrRRD.", "rRRrRRDD", ".aaCCEk.", "abCCCEEK", "bCCyECEK", "bCCCCEEK", ".CEEEEK."], p)
    u, v = at(c, 30, -1)
    c.stamp(u, v - 16, ["aa.", "b.b", "b.k", "ab.", ".b.", ".b.", ".k.", ".b.", ".b.", ".b.", ".k.", ".b.", ".b.", ".k."], p)
    ivy(c, *at(c, 0, 24), 3, 6, 3, 6)
    ivy(c, *at(c, 53, 4), 4, 5, 6)
    grass(c, (at(c, 4, -8), at(c, 40, -5)))
    return c, {}


def vineyard():
    """A house with a wing, before it a walk of columns overgrown with vines, at the left two rows of them on a terrace, a vat in
    which the grapes are trodden."""
    m = Model()
    walls(m, 0, 16, 32, 38, 21)
    m.gable_x(0, 16, 32, 38, 21, 10, "red", W, 3)
    walls(m, 32, 12, 53, 34, 33)
    ledge(m, 32, 12, 53, 34, 19)
    m.gable_y(32, 12, 53, 34, 33, 9, "tile", W, 3)
    windows(m, False, 12, (36, 44), 23, 5, 7)
    m.on_wall(False, 12, 44, 0, 6, 14, "door")
    windows(m, False, 16, (6, 18), 3, 5, 6)
    windows(m, True, 0, (25,), 9, 4, 7)
    # the walk
    for k in (1, 14, 28):
        m.cylinder(k, 3, 0, 14, 1.6, "marble", n=16, weight=1.6)
    m.face([(-3, 0, 14.6), (31, 0, 14.6), (31, 16, 16), (-3, 16, 16)], "vines")
    m.face([(-3, 0, 11), (31, 0, 11), (31, 0, 15.6), (-3, 0, 15.6)], "tendrils"), m.face([(-3, 0, 11), (-3, 16, 12), (-3, 16, 17), (-3, 0, 15.6)], "tendrils")
    # the terrace
    m.box(-25, 12, 0, -9, 38, 6, "stones", "stones", "mud")
    # the vat
    m.cylinder(39, -6, 0, 5.4, 9, "pot", "timber", None, 30, 1.2), m.face(m.ring(39, -6, 5.6, 7, 30), "must", 1.4)
    m.box(-25, 11, 6, -9, 12.4, 7.2, "ledge", "ledge", "ledge", 1.3), m.box(-26, 11, 6, -24, 38, 7.2, "ledge", "ledge", "ledge", 1.3)
    m.frame_box(0, 16, 32, 38, 21, 10)
    m.beam((0, 16, 21), (0, 27, 31), (0, 38, 21)), m.beam((0, 27, 31), (32, 27, 31))
    m.frame_gable_y(32, 12, 53, 34, 33, 9, 19)
    m.frame_lean(0, 3, 30, 16, 14, 1)
    c = Canvas(m, 128, 92, (66, 76)).paint()
    p = look()
    vine = [["..lL..", ".lLlLM", "lLLMLM", "LqvLM.", ".vVLlM", "..V.M.", "...k..", "...k.."], [".lLl..", "lLLLM.", "LlLqvM", ".LMvVM", "lLM.V.", ".M....", "..k...", "..k..."]]
    for x in (-13, -22):
        for i in range(5):
            u, v = at(c, x, 36 - i * 5.4, 6)
            c.stamp(u - 3, v - 10 - (i % 2), vine[(i + x) % 2], p, "bush")
    u, v = at(c, 14, -8)
    c.stamp(u - 4, v - 6, ["..vqV...", ".qvVqvV.", "vqVvqVVq", "aababkbk", "bababkkK", ".babkkK."], p)
    u, v = at(c, 53, 7)
    c.stamp(u - 1, v - 5, CASK, p)
    ivy(c, *at(c, 0, 37), 3, 6, 5, 4)
    grass(c, (at(c, 8, -7), at(c, -18, 8), at(c, 34, -12)))
    return c, {}


def vines(p):
    """Leaves on a roof of laths, grapes between them."""
    n = soft(p.x, p.y, 2.4, 1.7, 5)
    if dice(p.x // 2, p.y // 2, 6) > .88:
        return R["leaf"][0] if p.y % 2 else [(147, 99, 171), (99, 59, 123)][p.x % 2]
    return R["leaf"][1] if n < .16 else pick([(7, 87, 23), (39, 135, 27), (47, 91, 7), (71, 151, 39), (115, 183, 63)], 5.2 * n + (dice(p.x, p.y) - .5) * 1.6 - (1.2 if p.shade else 0))


def tendrils(p):
    """What hangs over its edge."""
    deep = 2 + dice(p.x // 2, 4) * 5
    if p.up > deep:
        return None
    if p.up > deep - 2.4 and dice(p.x // 2, 9) > .5:
        return [(147, 99, 171), (99, 59, 123), (59, 27, 79)][min(2, p.x % 2 + (p.side == "R"))]
    return pick([(0, 63, 23), (7, 87, 23), (39, 135, 27), (71, 151, 39)], dice(p.x, p.y, 3) * 3 + (p.side == "L"))


def must(p):
    """Trodden grapes."""
    return [(59, 27, 79), (99, 59, 123), (147, 99, 171), (99, 59, 123)][int(dice(p.x, p.y, 5) * 3.99)]


GOLD = dict(y=(255, 255, 127), Y=(219, 195, 87), b=(139, 99, 55), k=(91, 47, 19))


def mast(c, x, y, z, high):
    """The bare pole with a gilded tip that every military building of this tribe has."""
    u, v = at(c, x, y, z)
    c.stamp(u, v - high, ["yY", "yY"] + ["bk"] * (high - 2), GOLD)


def crown(m, x0, y0, x1, y1, z, mat="inside"):
    """The top of a tower with merlons, and the platform in it."""
    m.face([(x0 + .6, y0 + .6, z - 4), (x1, y0 + .6, z - 4), (x1, y1, z - 4), (x0 + .6, y1, z - 4)], "loft")
    m.face([(x0, y1, z - 5), (x1, y1, z - 5), (x1, y1, z), (x0, y1, z)], mat), m.face([(x1, y0, z - 5), (x1, y1, z - 5), (x1, y1, z), (x1, y0, z)], mat)


def teeth(m, x0, y0, x1, y1, z, high=4.5, back=True):
    """A platform behind a parapet of blocks: every merlon is a stone of its own."""
    m.face([(x0, y0, z - 2), (x1, y0, z - 2), (x1, y1, z - 2), (x0, y1, z - 2)], "loft")
    n, k = max(2, round((x1 - x0) / 6.5)), max(2, round((y1 - y0) / 6.5))
    for i in range(n):
        a = x0 + (x1 - x0 - 3.6) * i / (n - 1)
        for y in (y0, y1 - 2.4) if back else (y0,):
            m.box(a, y, z - 2, a + 3.6, y + 2.4, z + high, "ashlar", "ashlar", "cope", 1.2)
    for i in range(1, k):
        b = y0 + (y1 - y0 - 3.4) * i / (k - 1)
        for x in (x0, x1 - 2.6) if back else (x0,):
            m.box(x, b, z - 2, x + 2.6, b + 3.4, z + high, "ashlar", "ashlar", "cope", 1.2)


def outpost():
    """A foot of grey blocks with a stair to it, on it a plastered floor with a gallery and a low roof of slate; a red cloth, a fire basket."""
    m = Model()
    m.box(14, 8, 0, 42, 34, 25, "ashlar", "ashlar", "slabs2")
    m.box(12.6, 6.6, 0, 42, 34, 5, "ashlar", "ashlar", "cope")
    m.arch(False, 8, 20, 0, 9, 16, "grate", .4, 1.6)
    m.on_wall(True, 14, 14, 11, 3, 7, "black"), m.on_wall(True, 14, 25, 11, 3, 7, "black"), m.on_wall(False, 8, 34.6, 10, 3, 7, "black")
    rail(m, 14, 8, 42, 34, 27, out=3)
    walls(m, 18, 12, 40, 32, 44, 0, 25)
    m.box(17.6, 11.6, 25, 40, 32, 29, "plinth", "plinth", None)
    m.on_wall(False, 12, 21, 27, 6, 13, "dark"), windows(m, False, 12, (32,), 32, 5, 7), windows(m, True, 18, (15, 24), 32, 4, 7)
    for x, y in ((11.6, 5.6), (42, 5.6), (11.6, 33)):
        m.tube([(x, y, 27), (x, y, 44)], .8, "timber", 6, 1.9)
    m.hip(14, 8, 42, 34, 44, 11, "lead", 3.4)
    # the low wing at its left
    walls(m, 0, 14, 14, 32, 17)
    m.gable_y(0, 14, 14, 32, 17, 7, "red", W, 2.5)
    windows(m, True, 0, (20,), 8, 4, 6), m.on_wall(False, 14, 4, 0, 5.6, 12, "dark")
    m.face([(16, -6, .1), (33, -6, .1), (31, 8, .1), (18, 8, .1)], "slabs")
    m.frame_box(14, 8, 42, 34, 25, 12), m.frame_box(18, 12, 40, 32, 44, 25, False)
    m.frame_gable_y(0, 14, 14, 32, 17, 7)
    c = Canvas(m, 98, 110, (40, 98)).paint()
    mast(c, 28, 21, 52, 16)
    p = look()
    u, v = at(c, 29.6, 8, 23)                        # a cloth over the wall
    for i, col in enumerate(("rRrRrRrRrRrRr", "RrYYrRYYRrRRrD", "rYRRYrRyRYrRRD", "RRYYRRYYRRRDD", "DDDDDDDDDDDD")):
        c.stamp(u + i, v - i // 3, list(col), p)
    u, v = at(c, 38, -2)                             # a basket of iron with a fire
    c.stamp(u - 3, v - 15, ["...e...", "..eO...", "..OyO..", ".eOyOe.", ".GyyOG.", "gGOyOGG", ".gGGGG.", "..gG...", "...G...", "...G...", "...G...", "..GgG..", ".G.G.G."], p, "fire")
    ivy(c, *at(c, 0, 31), 3, 6, 3, 5)
    ivy(c, *at(c, 44, 8), 4, 5, 5)
    grass(c, (at(c, 6, 2), at(c, 34, -7)))
    return c, {}


def barrier():
    """A gate between two square towers, a covered walk above it, walls on both sides that end in the rock; long red cloths."""
    m = Model()
    for x in (0, 36):
        m.box(x, 6, 0, x + 18, 24, 40, "ashlar", "ashlar", None), teeth(m, x, 6, x + 18, 24, 40)
        m.box(x - 1, 5, 0, x + 18, 24, 4, "ashlar", "ashlar", "cope")
        m.on_wall(True, x, 14, 27, 3, 8, "black"), m.on_wall(False, 6, x + 2.6, 27, 2.6, 8, "black"), m.on_wall(False, 6, x + 12.6, 27, 2.6, 8, "black")
    m.on_wall(True, 0, 14, 11, 3, 7, "black")
    m.box(18, 10, 0, 36, 22, 27, "ashlar", "ashlar", None)
    m.arch(False, 10, 20.4, 0, 13, 19, "grate", .4, 1.6)
    for k in (19.4, 34.8):
        m.cylinder(k, 7.6, 0, 20, 1.7, "marble", n=16, weight=1.7)
    m.box(17.6, 6, 20, 36, 10, 22.6, "ledge", "ledge", "ledge", 1.3)
    m.face([(17.6, 4, 27), (36, 4, 27), (36, 15, 34), (17.6, 15, 34)], "tile"), m.face([(17.6, 15, 34), (36, 15, 34), (36, 26, 27), (17.6, 26, 27)], "tile")
    m.box(2, 24, 0, 9, 42, 17, "ashlar", "ashlar", "slabs2"), teeth(m, 2, 24, 9, 42, 17, 3.4, False)
    m.box(54, 12, 0, 66, 20, 17, "ashlar", "ashlar", "slabs2"), teeth(m, 54, 12, 66, 20, 17, 3.4, False)
    m.face([(18, -8, .2), (36, -8, .2), (36, 10, .2), (18, 10, .2)], "slabs")
    for i, (x, y, r, h) in enumerate(((2, 44, 8, 14), (-3, 30, 5, 6), (67, 14, 7, 13), (58, 7, 5, 5))):
        crag(m, x, y, r, h, i + 5)
    for x in (0, 36):
        m.frame_box(x, 6, x + 18, 24, 40, 20)
    m.beam((18, 10, 24), (36, 10, 24)), m.beam((18, 10, 14), (36, 10, 14)), m.beam((18, 15, 34), (36, 15, 34))
    c = Canvas(m, 130, 104, (54, 90)).paint()
    mast(c, 45, 15, 38, 24)
    p = look()
    for x in (6.4, 42.4):                            # cloths on the towers
        u, v = at(c, x, 6, 25)
        for i, col in enumerate(("rRrRrRrRrRrRr.", "RrYYrRYYRrRRrD", "rYRRYrRyRYrRRD", "RYRRYRRyRYRRRD", "RRYYRRYYRRRDD.", "DDDDDDDDDDDD..")):
            c.stamp(u + i, v - i // 3, list(col.replace(".", "")), p)
    for x, y, w, h, k, n in ((0, 27, 4, 7, 3, 7), (56, 9, 4, 6, 5, 4), (-4, 36, 4, 5, 8, 0)):
        ivy(c, *at(c, x, y), w, h, k, n)
    grass(c, (at(c, 10, -4), at(c, 42, -4)))
    return c, {}


def castle():
    """The largest: walls with five square towers on a rock, behind them a hall under a red roof and a high keep; a gate between columns."""
    m = Model()
    m.lathe(26, 22, [(56, 0), (54, 3), (50, 9)], "lawn", 80)
    m.face(m.ring(26, 22, 9, 50, 60), "slabs2")
    for i, (x, y, r, h) in enumerate(((-13, 14, 9, 12), (-2, -5, 8, 10), (8, -11, 7, 8), (44, -10, 8, 10), (58, 2, 8, 11), (-12, 30, 7, 13), (62, 14, 7, 11))):
        crag(m, x, y, r, h, i + 21)

    def tower(x0, y0, w, d, z):
        m.box(x0, y0, 5, x0 + w, y0 + d, z, "wall", "wall", None), crown(m, x0, y0, x0 + w, y0 + d, z)
        m.on_wall(False, y0, x0 + w / 2 - 1.2, z - 13, 2.6, 6, "black"), m.on_wall(True, x0, y0 + d / 2 - 1, z - 13, 2.6, 6, "black")
    # inside
    m.box(28, 24, 9, 52, 38, 34, "wall2", "wall2", None)
    m.gable_x(28, 24, 52, 38, 34, 11, "red", "wall2", 3)
    for k in (33, 40, 47):
        m.on_wall(False, 24, k, 25, 3, 6, "lattice")
    m.box(8, 24, 9, 26, 40, 60, "wall", "wall", None), crown(m, 8, 24, 26, 40, 60)
    for z in (44, 30):
        m.on_wall(False, 24, 12, z, 3, 7, "black"), m.on_wall(False, 24, 19, z, 3, 7, "black"), m.on_wall(True, 8, 30, z, 3, 7, "black")
    # the walls
    ring = [(-6, 34), (-6, 2), (16, -4), (37, -4), (58, 4), (58, 22)]
    for (a, b), (e, f) in zip(ring, ring[1:]):
        m.face([(a, b, 4), (e, f, 4), (e, f, 26), (a, b, 26)], "wall")
    tower(-11, 32, 12, 11, 36), tower(-12, -4, 13, 12, 38), tower(52, 0, 12, 11, 38)
    tower(7, -10, 9, 10, 34), tower(39, -9, 9, 10, 34)
    m.box(18, -7, 3, 36, 0, 30, "wall", "wall", None), crown(m, 18, -7, 36, 0, 30)
    m.arch(False, -7, 21, 3, 12, 18, "grate", .4, 1.8)
    m.face([(18, -24, 0), (34, -24, 0), (33, -4, 5), (19, -4, 5)], "slabs2")
    for k in (19.6, 34.4):
        m.cylinder(k, -9, 3, 21, 1.6, "marble", n=14, weight=1.7)
    m.box(17.6, -10.4, 21, 36.4, -7, 23.6, "ledge", "ledge", "ledge", 1.3)
    m.frame_box(8, 24, 26, 40, 60, 30), m.frame_box(28, 24, 52, 38, 34, 20)
    for a, b in zip(ring, ring[1:]):
        for h in (0, 13, 25):
            m.beam((*a, h), (*b, h))
        m.beam((*a, 0), (*a, 34))
    m.beam((58, 22, 0), (58, 22, 34)), m.beam((28, 24, 34), (28, 31, 45), (28, 38, 34)), m.beam((28, 31, 45), (52, 31, 45), (52, 24, 34))
    m.floor.append([(q[0], q[1], 0) for q in ring] + [(46, 40, 0), (8, 44, 0)])
    c = Canvas(m, 142, 134, (64, 104)).paint()
    mast(c, 17, 32, 56, 20)
    p = look()
    for x, y, z in ((11.5, -10, 22), (43.5, -9, 22)):
        u, v = at(c, x, y, z)
        c.stamp(u - 2, v - 1, ["rrRRD", "rYRYD", "rRyRD", "rYRYD", "rRyRD", "rRRRD", ".R.D."], p)
    for x, y, w, h, s, k in ((-10, 22, 4, 7, 3, 8), (46, -3, 5, 7, 5, 6), (3, -9, 5, 6, 9, 4), (62, 8, 4, 6, 11, 4)):
        ivy(c, *at(c, x, y), w, h, s, k)
    return c, {}


def grate(p):
    """A gate of iron bars."""
    if p.left < 1 or p.up < 1:
        return R["grey"][5]
    return R["grey"][5] if p.x % 3 == 0 else R["grey"][4] if (p.y + p.x // 3) % 4 == 0 else (0, 0, 0)


def ashlar(p):
    """Grey blocks in even courses: a bright upper edge, a dark joint, little grain."""
    y = p.y + (p.x // 2 if p.side == "L" else -(p.x // 3) if p.side == "R" else 0)
    row = y // 4
    x = p.x + (row & 1) * 3
    i = {"L": 6.3, "R": 3.4}.get(p.side, 4.6) + (dice(x // 6, row, 3) - .5) * 1.5 + (dice(p.x, p.y, 7) - .5) * .7
    if y % 4 == 3 or x % 6 == 5:
        i -= 1.5
    elif y % 4 == 0:
        i += .6
    if p.up < 2 and p.over in pixels.ROOFS:
        i -= 1.6
    return pick(R["grey"], i - (1.3 if p.shade else 0) + (p.side == "R" and p.left < 1) * 1.8)


def lead(p):
    """A roof of dark slates with a bluish shine."""
    c = pixels.tiles(p, "slate")
    return c and tuple(int(v * k) for v, k in zip(c, (.62, .64, .72)))


pixels.ROOFS.add("lead")
pixels.MATS.update(lead=lead, ashlar=ashlar, cope=lambda p: R["grey"][7 + (dice(p.x, p.y, 2) > .4)], vines=vines, tendrils=tendrils, must=must, arches=arcade(((3, 12, 20),)),
                   dyeblue=lambda p: [(0, 71, 147), (0, 91, 163), (0, 143, 195)][int(dice(p.x, p.y, 3) * 2.99)], dyered=lambda p: [(91, 15, 7), (131, 39, 31), (171, 79, 67)][int(dice(p.x, p.y, 3) * 2.99)],
                   dyeyellow=lambda p: [(195, 159, 67), (219, 195, 87), (243, 235, 111)][int(dice(p.x, p.y, 3) * 2.99)])
pixels.MATS.update(inside=lambda p: (35, 39, 35) if p.up < 2 and p.x % 4 < 2 else pick(R["grey"], 3.4 + p.tone * 1.6 + (dice(p.x, p.y, 4) - .5) * 1.2 + (p.up < 2) * 2), loft=lambda p: R["grey"][2 + (dice(p.x, p.y, 3) > .55) + (dice(p.x, p.y, 4) > .9)], grate=grate, wall2=lambda p: stones2(p))


def stones2(p):
    """The stones of the military houses: grey, laid in courses, a pale corner."""
    y = p.y + (p.x // 2 if p.side == "L" else -(p.x // 3) if p.side == "R" else 0)
    row = y // 3
    k = (p.x + (row & 1) * 2) // 4
    i = {"L": 6.4, "R": 3.7}.get(p.side, 4.4) + (dice(k, row, 3) - .5) * 1.7 + (dice(p.x, p.y, 7) - .5) - (1.0 if y % 3 == 0 or (p.x + (row & 1) * 2) % 4 == 0 else 0)
    if p.up < 1 and p.over in pixels.ROOFS:
        i -= 2
    return pick(R["grey"], i - (1.2 if p.shade else 0) + (p.side == "R" and p.left < 1) * 1.6)


HOUSES = dict(etavern=(tavern, 13, (1, None)), einn=(inn, 13, None), eweaving=(weavingmill, 13, None), emason=(stonemason, 13, None),
              ewinery=(winery, 13, None), esheep=(sheepfarm, 13, None),
              emarket=(market, 13, None), eferry=(ferryyard, 13, None), ebarracks=(barracks, 13, None), earena=(arena, 13, None),
              ecolosseum=(colosseum, 13, None), etraining=(trainingcamp, 13, None),
              edeepmine=(deepmine, 13, None), earmor=(armorsmithy, 13, (2, None)), escout=(scouthouse, 13, None), evineyard=(vineyard, 13, None),
              eoutpost=(outpost, 13, None), ebarrier=(barrier, 13, None), ecastle=(castle, 13, None))

if __name__ == "__main__":
    os.makedirs(sys.argv[1], exist_ok=True)
    for name in sys.argv[2:] or HOUSES:
        print(name, roman2.save(name, sys.argv[1], HOUSES))
