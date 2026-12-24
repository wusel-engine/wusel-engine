# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Houses for the Japanese of The Settlers II that only Widelands' economies know: `python3 atlantean2.py OUT [name ...]`.

Their manner: roofs of tiles that hang through a little, with a gable above a small roof at each end, tips that turn up and a thin
ridge with curled ends; tiles in columns down the slope, two dark colours in turn; plaster, light at the left and brown in the shade,
between reddish posts, or upright boards; windows of paper behind a grid; a foot of grey stones, little on the ground."""
import math
import os
import sys
import numpy as np
import pixels
import roman2
from empire2 import CASK, look
from model import Model
from pixels import Canvas, R, dice, pick, soft
from viking2 import at, boards, crag, ivy
from amazon2 import lean, leaves, round_arch

NOW = [None]                     # the canvas that is being painted
BLACK = (0, 0, 0)
INK = [(35, 39, 35), (55, 63, 55), (79, 87, 79), (107, 111, 107), (131, 139, 131), (159, 163, 159), (183, 187, 183), (211, 215, 211)]


def draw(m, w, h, corner):
    c = NOW[0] = Canvas(m, w, h, corner)
    c.box = {}
    return c.paint()


def place(p):
    """Where on its flat piece of wall a pixel lies: from the left, from above, and how wide and high the piece is."""
    c = NOW[0]
    if p.n not in c.box:
        q = np.array(c.model.faces[p.n][0])
        c.box[p.n] = (q.min(0), q.max(0))
    lo, hi = c.box[p.n]
    if p.side == "L":
        return int(hi[1] - p.Y), int(hi[2] - p.Z), hi[1] - lo[1], hi[2] - lo[2]
    return int(p.X - lo[0]), int(hi[2] - p.Z), hi[0] - lo[0], hi[2] - lo[2]


# ---- materials
def tiled(front, lit, spark=.05, rough=1.0, wide=2):
    """Tiles in columns that run down the slope; `front`, `lit`: four colours for a slope in the shade and for one in the light."""
    def paint(p):
        nx, ny, nz = NOW[0].normals[p.n]
        ramp = lit if nx < 0 and abs(nx) > abs(ny) or ny > .2 else front
        q = math.floor((p.Y * 1.1 if abs(nx) > abs(ny) else p.X * 1.22) + 400)
        k = q // wide
        i = (q % wide > 0) * 1.1 + ((p.x + p.y) & 1) * .55 + (dice(k, p.y // 3, 8) - .5) * rough + (soft(k, p.y, 2.5, 7, 11) - .5) * rough * 1.2
        i += (nz - .66) * 2.6 + (1.4 if dice(p.x, p.y, 4) < spark else 0) - (.5 if p.down < 1 and ramp is front else 0)
        return pick(ramp, round(i))
    return paint


def wall(ramp, left, right):
    """Smooth plaster with stains that run down."""
    def paint(p):
        n = soft(p.x, p.y + p.x * (.5 if p.side == "L" else -.33), 2.2, 5, p.seed) + (dice(p.x, p.y // 2, p.seed) - .5) * .3
        if p.side == "L":
            i = left - (n < .26) - (n < .08) + (n > .84) - (p.up < 1) * .8 - (1.2 if p.shade else 0) - (p.down < 1) * .8
        else:
            i = right - (n < .24) + (n > .86) - (p.up < 2) * 1.0 - (p.down < 1) * .6
        return pick(ramp, round(i))
    return paint


def beam(p):
    """Posts and sills of reddish wood."""
    r = R["wood"]
    n = dice(p.x, p.y // 3, 6)
    if p.side == "L":
        return pick(r, 5 - (n < .3) - (p.right < 1) - (p.up < 1) * 2)
    return pick(r, 3 - (p.right < 1) - (n < .25) - (p.up < 1) * 2)


def paper(ramp, left, right, wide=4, high=5):
    """A window or a sliding door of paper behind a grid."""
    def paint(p):
        u, v, w, h = place(p)
        i = left if p.side == "L" else right
        if u < 1 or u >= w - 1 or v < 1:
            return R["wood"][4 if p.side == "L" else 2]
        a, b = (u - 1) % wide, (v - 1) % high
        n = dice((u - 1) // wide, (v - 1) // high, p.seed)
        if a == wide - 1 or b == high - 1:
            return pick(ramp, i - 3 + (a != wide - 1 and 1))
        return pick(ramp, i + (n > .55) - (n < .2) - (b == 0 and dice(p.x) > .5) - (1 if p.up < 2 else 0))
    return paint


def stones(p):
    """The grey foot: small blocks."""
    y = p.y + (p.x // 2 if p.side == "L" else -(p.x // 3))
    n = dice((p.x + (y // 2 % 2) * 2) // 3, y // 2, 3) * .8 + dice(p.x, p.y, 5) * .5
    if p.side == "T":
        return pick(INK, 4.4 + n * 1.8)
    return pick(INK, (3.6 if p.side == "L" else 0) + n * 2.0 - (p.down < 1) * .7 + (p.up < 1) * .7 - (1 if p.shade and p.side == "L" else 0))


def cloth(ramp, folds=3):
    """Hanging cloth with folds."""
    def paint(p):
        k = (p.x + dice(p.x // folds) * 1.5) % folds
        return pick(ramp, (len(ramp) - 2 if p.side == "L" else len(ramp) - 2.6) - (k < 1) + (k >= 2) * .8 - (p.down < 1) - (p.shade and .8))
    return paint


def ridge(ramp):
    return lambda p: pick(ramp, p.tone * (len(ramp) - .6) + (dice(p.x // 2, p.y) - .5) * .8)


def plankfloor(p):
    r = R["wood"]
    if p.side == "T":
        return r[4 if (p.x + 3 * p.y) % 7 < 5 else 3]
    return r[1] if p.side == "R" else r[3]


RUSTY = [(55, 7, 0), (91, 27, 19), (111, 47, 31), (135, 71, 51), (159, 99, 71), (183, 131, 99)]
BRICK = [(55, 7, 0), (91, 15, 7), (111, 27, 15), (131, 39, 31), (151, 59, 47), (171, 79, 67)]
MATS = dict(
    slate=tiled([(35, 39, 35), (55, 63, 55), (55, 63, 55), (79, 87, 79)], [(79, 87, 79), (107, 111, 107), (107, 111, 107), (131, 139, 131)]),
    blue=tiled([(35, 39, 35), (51, 51, 59), (63, 63, 71), (71, 75, 83)], [(71, 75, 83), (83, 87, 95), (95, 99, 111), (119, 127, 135)]),
    rust=tiled([(91, 27, 19), (111, 47, 31), (55, 63, 55), (135, 71, 51)], [(111, 47, 31), (135, 71, 51), (159, 99, 71), (183, 131, 99)]),
    wine=tiled([(55, 7, 0), (91, 27, 19), (91, 27, 19), (115, 71, 35)], [(91, 27, 19), (115, 71, 35), (139, 99, 55), (167, 131, 83)]),
    moss=tiled([(35, 39, 35), (0, 63, 23), (35, 39, 35), (7, 87, 23)], [(79, 87, 79), (107, 111, 107), (107, 111, 107), (131, 139, 131)]),
    amber=tiled([(91, 47, 19), (115, 71, 35), (147, 87, 31), (159, 75, 0)], [(147, 87, 31), (187, 99, 19), (183, 139, 55), (219, 127, 43)]),
    lime=wall(R["plaster"], 6.2, 2.9), greylime=wall(INK, 5, 2.2), beam=beam, jstone=stones, plankfloor=plankfloor,
    paper=paper(INK, 6, 4.4), panes=paper(R["steel"], 5, 2.6, 4, 5),
    light=boards((R["tan"], 5, 3), (R["tan"], 2, 0)), dim=boards((R["wood"], 4, 2), (R["wood"], 1.6, 0)),
    greyridge=ridge(INK[1:5]), redridge=ridge(RUSTY[:5]), tanridge=ridge(R["tan"]),
    red=cloth(BRICK), indigo=cloth([(51, 51, 59), (0, 47, 123), (0, 71, 147), (0, 91, 163), (0, 115, 179)]), white=cloth(R["linen"][1:]),
)
ROOFS = ("slate", "blue", "rust", "wine", "moss", "amber")
pixels.MATS.update(MATS)
pixels.ROOFS.update(ROOFS)


# ---- parts of a house
def roof(m, x0, y0, x1, y1, z, h, mat, end="lime", top="greyridge", over=3.4, inset=None, hip=.42, lift=2.2, turn=False, bow=1.3, tips=True):
    """A roof that hangs through, its ridge along X (or along Y with `turn`): gables above a small roof at each end."""
    a0, a1, b0, b1 = (y0, y1, x0, x1) if turn else (x0, x1, y0, y1)
    half, mid = (b1 - b0) / 2, (b0 + b1) / 2
    inset = hip * (half + over) - over if inset is None else inset
    k = (over / (half + over)) ** bow
    low = (z - (z + h) * k) / (1 - k)

    def spot(a, b, c):
        return (b, a, c) if turn else (a, b, c)

    def ends(s):
        if s < hip:
            t = s / hip
            return a0 - over + (over + inset) * t, a1 + over - (over + inset) * t
        return a0 + inset - 1.6, a1 - inset + 1.6

    def point(s, u, back=False):
        """`s`: from the eaves to the ridge, `u`: from one end to the other."""
        e0, e1 = ends(s)
        c = max(0, (abs(2 * u - 1) - .62) / .38) ** 2 * lift * max(0, 1 - s / .5) ** 1.5 * (not back or u < .5)
        b = b0 - over + (half + over) * s
        return spot(e0 + (e1 - e0) * u, 2 * mid - b if back else b, low + (z + h - low) * s ** bow + c)
    ss = sorted({0, hip * .33, hip * .66, hip - 1e-4, hip, hip + (1 - hip) * .33, hip + (1 - hip) * .66, 1})
    us = [0, .06, .12, .19, .5, .81, .88, .94, 1]
    for back in (True, False):
        g = ("roof", m.part())
        for s, t in zip(ss, ss[1:]):
            if back and t <= hip:
                continue
            for u, v in zip(us, us[1:]):
                m.face([point(s, u, back), point(s, v, back), point(t, v, back), point(t, u, back)], mat, 1.0, g)
    g = ("pent", m.part())
    for s, t in zip(ss, ss[1:]):
        if t <= hip:
            lines = []
            for q in (s, t):
                p, r = point(q, 0), point(q, 0, True)
                line = []
                for w in (0, .15, .5, .85, 1):
                    drop = (p[2] - (low + (z + h - low) * q ** bow)) * (1 - (0 if w in (0, 1) else 1 if w == .5 else .7))
                    line.append((p[0] + (r[0] - p[0]) * w, p[1] + (r[1] - p[1]) * w, low + (z + h - low) * q ** bow + drop))
                lines.append(line)
            for i in range(4):
                m.face([lines[0][i], lines[0][i + 1], lines[1][i + 1], lines[1][i]], mat, 1.0, g)
    # the gable above the small roof
    e = a0 + inset
    prof = [(b0 - over + (half + over) * s, low + (z + h - low) * s ** bow) for s in ss if s >= hip]
    pts = [spot(e, b, c) for b, c in prof] + [spot(e, 2 * mid - b, c) for b, c in reversed(prof[:-1])]
    m.face([spot(e, mid, prof[0][1])] + pts, end, 1.0, ("gable", m.part()))
    a, b, c = ends(1)[0], ends(1)[1], z + h
    line = [(a, .9), (a + 3, .3), (b - 3, .3), (b, .9)]
    if tips:
        line = [(a - 1.8, 2.4), (a - .5, 1.2), (a + 3, .4), (b - 3, .4), (b + .5, 1.2), (b + 1.8, 2.7)]
    m.tube([spot(q, mid, c + d) for q, d in line], .95, top, 8, 1.7)
    q = [spot(a0 + inset, b0, z), spot(a0 + inset, mid, z + h), spot(a0 + inset, b1, z)]
    m.beam(*q), m.beam(q[1], spot(a1 - inset, mid, z + h), spot(a1 - inset, b0, z))


def house(m, x0, y0, x1, y1, z, h, mat, wall="lime", foot=0, z0=0, posts=True, footmat="jstone", mid=None, **more):
    """Walls between posts, on a foot of stone, and its roof."""
    if foot:
        m.box(x0 - .6, y0 - .6, z0, x1, y1, z0 + foot, footmat)
    m.box(x0, y0, z0 + foot, x1, y1, z, wall)
    if posts:
        for left, plane, places in ((True, x0, (y0, y1 - 1.6)), (False, y0, (x0, x1 - 1.6))):
            for k in places:
                m.on_wall(left, plane, k, z0 + foot, 1.6, z - z0 - foot, "beam", .15, 1.5)
    if h:
        roof(m, x0, y0, x1, y1, z, h, mat, more.pop("end", wall), **more)
    if z0 == 0:
        m.frame_box(x0, y0, x1, y1, z, mid)
    else:
        for a, b in ((x0, y0), (x1, y0), (x0, y1)):
            m.beam((a, b, z0), (a, b, z))
        m.beam((x0, y1, z), (x0, y0, z), (x1, y0, z))


def eaves(m, x0, x1, y, z, out, drop, mat, left=True):
    """A small roof along the right wall."""
    m.face([(x0 - 1.5, y - out, z - drop), (x1 + 1.5, y - out, z - drop), (x1, y, z), (x0, y, z)], mat, 1.0, ("eaves", m.part()))


P = look(p=(255, 191, 179), P=(231, 159, 143), s=(55, 63, 55), j=(159, 163, 159), J=(211, 215, 211), f=(255, 191, 51), F=(255, 255, 0), A=(83, 87, 95), B=(51, 51, 59), Q=(147, 155, 163),
         I=(239, 251, 255), N=(143, 111, 91), m=(0, 63, 23))
LAMP = [".n.", "rRD", "orD", "orD", "rRD", ".n."]
STONELAMP = ["...h...", "..Hhg..", ".HHhgs.", "Hhhggss", ".jyfs..", ".jffs..", ".Hhgs..", "..hg...", "..hg...", "..hs...", ".Hhgs..", "Hhhggs."]
BALE = [".YyYb.", "YybYYZ", "YYbYYZ", "yYbYZZ", ".ZZZd."]
TUB = ["NuuuK.", "nnnnnK", "wNutuK", "hhiigs", "NNutuK", "hhiigs", ".uttK."]
BONSAI = ["..lLm..", ".lLLMm.", "lLMmLMm", ".mklLMm", "..ktmm.", "...kt..", ".rrRRD.", ".rRRDD.", "..RDD.."]
JAR = [".nn.", "ACAB", "QAAB", "QAAB", "AABB", ".BB."]


def banner(c, x, y, high=24, cloth="wWU", signs=("k.k", ".k.", "kkk", ".k.", "...", "kk.", "..k", "kkk", "k.k", "..."), top="r"):
    """A tall narrow flag on a pole with writing on it that means nothing."""
    for j in range(high):
        c.stamp(x, y - j, ["b" if j % 5 else "k"], P)
    c.stamp(x, y - high, ["fbbbb"], P)
    for j in range(high - 8):
        row = signs[j % len(signs)] if 2 <= j < high - 10 else "..."
        c.stamp(x + 1, y - high + 1 + j, ["".join((top if j < 2 else cloth[0] if i == 0 else cloth[1] if i < 3 else cloth[2]) if row[max(0, i - 1):][:1] in (".", "") or i == 0 else row[i - 1] for i in range(4))], P)


def lamp(c, x, y, z):
    u, v = at(c, x, y, z)
    c.stamp(u - 1, v, LAMP, P)


def grass(c, spots):
    """Small tufts at the foot of the walls."""
    for x, y in spots:
        ivy(c, x, y + 1, 2, 3, x)


def curtain(m, x0, x1, y, z, h, mat="indigo", n=4, left=False):
    """Strips of cloth above an opening."""
    w = (x1 - x0) / n
    for k in range(n):
        m.on_wall(left, y, x0 + k * w, z - h, w - .35, h, mat, .5, 1.5)


def torii(m, x0, y0, x1, y1, h, mat="redwood", r=1.0):
    """A gate of two posts and two beams, the upper one hangs through."""
    def spot(t, z):
        return x0 + (x1 - x0) * t, y0 + (y1 - y0) * t, z
    for t in (0, 1):
        m.tube([spot(t, 0), spot(t, h)], r, mat, 8, 1.8)
    m.tube([spot(-.12, h * .74), spot(1.12, h * .74)], r * .8, mat, 8, 1.8)
    m.tube([spot(-.34, h + 2.4), spot(-.1, h + .7), spot(.5, h + .2), spot(1.1, h + .7), spot(1.34, h + 2.4)], r * 1.1, mat, 8, 1.8)


def bamboo(c, x, y, high, seed=0):
    """Canes with narrow leaves."""
    for k in range(3):
        a, h = x + k * 3 - 3, high - int(dice(seed, k) * high * .3)
        for j in range(h):
            c.stamp(a + round(j * j / 160 * (k - .6)), y - j, ["L" if j % 4 else "l"], P, "bush")
            if j > h * .3:
                for i in (-1, 1, -2, 2):
                    if dice(a, j, i, seed) > .45:
                        c.stamp(a + i + round(j * j / 160 * (k - .6)), y - j + abs(i) // 2, ["lLMm"[int(dice(j, i, k, seed) * 2.6) + (i > 0)]], P, "bush")


def weavingmill():
    """A long house whose front stands open: a loom with half a piece of cloth in it; a floor above with its own roof; dyed cloths hang
    from a pole at its side."""
    m = Model()
    house(m, 0, 0, 46, 24, 20, 15, "blue", mid=9)
    m.on_wall(True, 0, 3, 3, 8, 13, "paper"), m.on_wall(True, 0, 12.5, 3, 8, 13, "paper")
    m.on_wall(False, 0, 4, 0, 7, 16, "door")
    m.on_wall(False, 0, 15, 0, 28, 16, "dark")
    house(m, 14, 9, 36, 25, 42, 9, "blue", z0=25)
    m.on_wall(True, 14, 12, 33, 8, 6, "paper"), m.on_wall(False, 9, 18, 33, 12, 6, "panes")
    # the loom: a frame, the cloth on it, the threads above
    for k in (19, 34):
        m.on_wall(False, 0, k, 0, 1.4, 15, "post", .6, 1.8)
    m.on_wall(False, 0, 19, 12, 16.4, 1.4, "post", .8, 1.8)
    m.on_wall(False, 0, 20.6, 7, 13.2, 5, "threads", .5, 1.3), m.on_wall(False, 0, 20.6, 2, 13.2, 5, "red", .5, 1.3)
    # cloths on a pole
    for y in (26, 48):
        m.tube([(-2, y, 0), (-2, y, 23)], .8, "timber", 6, 1.8)
    m.tube([(-2, 25, 22), (-2, 50, 22)], .8, "timber", 6, 1.8)
    for k, (cloth_, long) in enumerate((("indigo", 15), ("ochre", 17), ("red", 13))):
        m.on_wall(True, -2, 27.4 + k * 6.8, 21.5 - long, 6, long, cloth_, .6, 1.4)
    c = draw(m, 128, 98, (62, 86))
    u, v = at(c, 48, -3)
    c.stamp(u - 4, v - 6, [".rR.xX.", "rRRDxXX", "aabbbbk", "kabkabk", "abkabkk", ".kkkkk."], P)
    ivy(c, *at(c, 0, 25), 3, 6, 3)
    return c, {}


def smokery():
    """A house of boards on a foot of stone; smoke leaves it through a small roof on the ridge, a fire glows in the wall, rows of fish hang
    below the eaves at its side."""
    m = Model()
    house(m, 0, 0, 36, 26, 22, 15, "rust", "light", foot=6, end="light", top="redridge", mid=9)
    house(m, 10, 9, 25, 18, 41, 6, "rust", "dim", z0=32, posts=False, end="light", top="redridge", over=2.6)
    m.on_wall(False, 0, 5, 0, 7, 17, "door")
    m.on_wall(True, 0, 9, 11, 9, 7, "paper")
    m.on_wall(False, 0, 17, 0, 13, 13, "jstone", .5), m.arch(False, 0, 18.6, 0, 9.8, 11, "black", 1.4), m.arch(False, 0, 20, 0, 7, 8, "glow", 2)
    # the rack with a roof
    house(m, 36, 7, 58, 24, 19, 0, "rust", "dim", posts=False)
    m.on_wall(False, 7, 38, 0, 19, 17, "dark")
    roof(m, 35, 5, 58, 24, 19, 8, "rust", "light", "redridge", 3)
    for k in (37, 47, 57):
        m.on_wall(False, 3.4, k, 0, 1.4, 18, "post", 0, 1.8)
    m.on_wall(False, 3.4, 37, 14, 21, 1.2, "post", 0, 1.8), m.on_wall(False, 3.4, 37, 7.4, 21, 1.2, "post", 0, 1.8)
    c = draw(m, 118, 92, (38, 80))
    for z in (14, 7.4):
        for k in range(6):
            if k == 3:
                continue
            u, v = at(c, 39 + k * 3, 3.2, z)
            c.stamp(u, v + 1, [("oe", "cC", "oO")[k % 3], ("Oe", "CE", "Oe")[k % 3], ("Oe", "CE", "eE")[k % 3], (".E", "E.", "E.")[k % 3], ("e.", ".E", "ee")[k % 3]], P)
    c.stamp(*[a + b for a, b in zip(at(c, 33, -4), (-3, -7))], TUB, P)
    u, v = at(c, 0, 15)
    c.stamp(u - 7, v - 7, ["..abb..", ".acbdc.", "aabbcdk", "cabkadk", "kbdakkk", ".kkkkk."], P)
    grass(c, (at(c, 0, 26), at(c, 60, 4)))
    return c, dict(smoke=(at(c, 17, 13, 48)[0], at(c, 17, 13, 48)[1] - 2))


def market():
    """A hall that is open to the front, with a wing; on benches in its openings fish, fruit and pots, curtains above them, paper lamps, a flag."""
    m = Model()
    house(m, 18, 16, 64, 40, 27, 15, "rust", mid=12, top="redridge")
    for k in (21, 35.5, 50):
        m.on_wall(False, 16, k, 0, 11.5, 20, "dark")
    curtain(m, 21, 32.5, 16, 20, 6, "indigo", 3), curtain(m, 35.5, 47, 16, 20, 6, "red", 3), curtain(m, 50, 61.5, 16, 20, 6, "indigo", 3)
    for k in (33.4, 47.9):
        m.on_wall(False, 16, k, 0, 1.6, 24, "beam", .3, 1.6)
    house(m, 0, 0, 18, 40, 19, 11, "slate", turn=True, mid=8)
    m.on_wall(False, 0, 6, 0, 6.4, 15, "door")
    for k in (4, 15, 26):
        m.on_wall(True, 0, k, 3, 8, 11, "paper")
    for a, b in ((20, 33), (35, 47.6), (49.6, 62)):
        m.box(a, 10, 0, b, 15, 6, "dim", "slats", "plankfloor")
    c = draw(m, 140, 104, (48, 90))
    for k in range(4):
        u, v = at(c, 21.4 + k * 2.9, 11, 7)
        c.stamp(u, v - 2, [("QI.", "IQ.", "Qj.", "IQ.")[k], ("AQQ", "QAQ", "AQA", "QAA")[k], "BAB"], P)
        u, v = at(c, 36.2 + k * 2.9, 11, 7)
        c.stamp(u, v - 2, [("oO.", "rR.", "lL.", "yY.")[k], ("OoO", "RrR", "LlM", "YyZ")[k], ("eOe", "DRD", "MLM", "ZYZ")[k]], P)
        u, v = at(c, 51 + k * 2.9, 11, 7)
        c.stamp(u, v - 4, [(".w.", ".c.", ".Q.", ".r.")[k], ("wWU", "cCE", "QIA", "rRD")[k], ("WwU", "cCE", "IQA", "RRD")[k], ("wUT", "CCE", "QAB", "RDD")[k], (".T.", ".E.", ".B.", ".D.")[k]], P)
    lamp(c, 16.4, -1, 18), lamp(c, 34.2, 14, 21), lamp(c, 48.7, 14, 21)
    for x, y, z in ((24, 1, 0), (29, 1, 0), (26.4, 1, 4)):
        u, v = at(c, x, y, z)
        c.stamp(u - 3, v - 4, BALE, P)
    u, v = at(c, 38, 3)
    c.stamp(u - 4, v - 5, [".oOoOe.", "oOooOOe", "abbabbk", "akbkbkk", ".bkbkk."], P)
    banner(c, *at(c, 66, 12), 26)
    grass(c, (at(c, 0, 36), at(c, 60, 9)))
    return c, {}


def barracks():
    """A long gatehouse of boards on a foot of stone, over its gate a room with a roof of its own; two tall flags, spears in a rack, a drum."""
    m = Model()
    house(m, 0, 0, 56, 22, 23, 12, "wine", "light", foot=7, end="light", top="redridge", mid=11)
    house(m, 17, -2, 39, 22, 42, 11, "wine", "lime", z0=22, top="redridge")
    m.box(17, -2, 0, 39, 0, 22, "light", "dim", None)
    m.on_wall(False, -2, 22, 0, 12, 17, "door"), m.on_wall(False, -2, 20.6, 0, 1.5, 19, "beam", .5, 1.6), m.on_wall(False, -2, 34, 0, 1.5, 19, "beam", .5, 1.6)
    m.on_wall(False, -2, 19, 18, 18, 2, "beam", .7, 1.6)
    m.on_wall(False, -2, 21, 27, 14, 7, "panes"), m.on_wall(True, 17, 6, 27, 9, 7, "paper")
    m.on_wall(True, 0, 6, 12, 9, 6, "bars"), m.on_wall(False, 0, 5, 12, 8, 6, "bars"), m.on_wall(False, 0, 42, 12, 11, 6, "bars")
    c = draw(m, 118, 106, (34, 94))
    for k in range(4):                               # spears against the wall
        u, v = at(c, 41.5 + k * 3.6, -2)
        c.stamp(u, v - 20, ["I.", "Qj", "Aj", "Rk", ".b", ".b", ".b", ".d", ".b", ".b", ".b", ".b", ".d", ".b", ".b", ".b", ".b", ".d", ".b"], P)
    u, v = at(c, -5, 5)                              # a drum on its stand
    c.stamp(u - 5, v - 11, ["..DrrrD...", ".DwWWwUD..", ".rWWwwUrD.", "DrWwwwUrRD", "DrWwwUUrRD", ".rwwUUTrD.", ".DUUUTTD..", "..DDDDDD..", ".bk...bk..", "bk.....bk."], P)
    banner(c, *at(c, -4, 21), 34, "RrR", top="k", signs=("...", "w.w", ".w.", "www", "...", ".w.", "www", ".w.", "...")), banner(c, *at(c, 62, 0), 32, "RrR", top="k", signs=("...", "w.w", ".w.", "www", "...", ".w.", "www", ".w.", "..."))
    grass(c, (at(c, 0, 14), at(c, 12, -1)))
    return c, {}


def blackroot():
    """A farmhouse under a deep roof of straw; black roots hang to dry in its shed; right before it a bed in which they grow."""
    m = Model()
    house(m, 0, 10, 36, 36, 20, 24, "thatch", "lime", top="tanridge", mid=10, hip=.3, over=3.6, bow=1.12, lift=1.2)
    house(m, 36, 13, 58, 34, 16, 9, "slate", "dim", end="dim")
    m.on_wall(False, 10, 4, 0, 7, 15, "door"), m.on_wall(False, 10, 14, 5, 19, 10, "paper")
    m.on_wall(True, 0, 13, 4, 8, 11, "paper"), m.on_wall(True, 0, 24, 4, 8, 11, "paper")
    m.on_wall(False, 13, 39, 0, 16, 14, "dark"), m.on_wall(False, 13, 39, 12, 16, 1.4, "post", 1, 1.8)
    m.box(14, -8, 0, 58, 7, 2.5, "jstone", "jstone", "furrows")
    m.frame_box(14, -8, 58, 7, 0)
    c = draw(m, 116, 96, (44, 80))
    for i in (2, 1, 0):
        for k in range(10):
            u, v = at(c, 16.5 + k * 4.2, -5.5 + i * 5, 2.5)
            n = dice(i, k)
            c.stamp(u - 2, v - 4 - (n > .6), [".L.l.", "LMLMm", ".MmM.", "..n.."] if n > .3 else ["..l..", ".LMm.", "LMmMm", "..n.."], P, "bush")
    for k in range(5):
        u, v = at(c, 40 + k * 3.2, 11.6, 11.6)
        c.stamp(u, v, [".b.", "hjs", "sGs", "sGn", ".Gn", ".n."] if k % 2 else [".b.", "jhs", "GsG", "GsG", "s.G", "n.n"], P)
    u, v = at(c, 5, 3)
    c.stamp(u - 9, v - 6, ["..l.L..", ".LMLMm.", "nsnGnsn", "abbabbk", "bkabkbk", "abkbkkk", ".bkkkk."], P)
    ivy(c, *at(c, 0, 37), 4, 7, 5)
    return c, {}


def charcoal():
    """A kiln of clay like a hump, black at its top, with a glowing mouth and a chimney; a shed with wood, coal in bales of straw."""
    m = Model()
    house(m, 14, 8, 48, 32, 20, 14, "slate", "dim", end="light", mid=10)
    m.on_wall(False, 8, 18, 0, 7, 15, "door")
    m.on_wall(False, 8, 29, 0, 17, 15, "dark")
    m.box(29.5, 4, 0, 46, 8, 11, "bark", "logends", "bark")
    x, y = 2, 15
    m.lathe(x, y, [(16.5, 0), (16.8, 4), (15.6, 9), (12.6, 14), (8, 17.4), (3, 19), (0, 19.3)], "kiln")
    m.cylinder(x + 3, y + 8, 12, 25, 3, "kiln", None, 2.4), m.cylinder(x + 3, y + 8, 25, 26.4, 3, "jstone", "black", 3)
    round_arch(m, (x, y), 16.6, .64, 0, 13, 13, "jstone", .3), round_arch(m, (x, y), 16.6, .64, 0, 9, 10.5, "black", 1.2), round_arch(m, (x, y), 16.6, .64, 0, 6, 7, "glow", 1.6)
    c = draw(m, 104, 88, (40, 76))
    for x, y in ((41, -1), (48, 0), (45, -1)):
        u, v = at(c, x, y, 0 if x != 45 else 5)
        c.stamp(u - 3, v - 5, [".yYbYZ.", "yYYbYZG", "YYZbZGn", "ZYYbZns", ".ZZdZGn"], P)
    u, v = at(c, 25, 4)
    c.stamp(u - 3, v - 6, [".GsGn.", "GnGsnG", "abbabk", "bkabkk", "abkbkk", ".kkkk."], P)
    grass(c, (at(c, -10, 24),))
    return c, dict(smoke=(at(c, 5, 23, 29)[0], at(c, 5, 23, 29)[1] - 2))


def ferryyard():
    """A boathouse with a wide open gable, a flat boat on rollers before it; a dwelling beside it, oars and rope."""
    m = Model()
    house(m, 0, 8, 28, 44, 24, 15, "wine", "light", end="light", top="redridge", turn=True, mid=12)
    m.on_wall(False, 8, 3, 0, 22, 20, "dark")
    m.on_wall(True, 0, 14, 9, 9, 8, "bars"), m.on_wall(True, 0, 30, 9, 9, 8, "bars")
    house(m, 28, 12, 52, 34, 18, 12, "slate", "lime", mid=8)
    m.on_wall(False, 12, 32, 0, 7, 15, "door"), m.on_wall(False, 12, 42, 4, 8, 9, "panes")
    # the boat
    y0, y1, x, n = -16, 16, 14, 12
    for k in (-10, -2, 6):
        m.log((5, k, 1.2), (24, k, 1.2), 1.3, "bark")

    def rib(t, side, k):
        w = 6.4 * (1 - (2 * t - 1) ** 4 * .7) * (.7 + .3 * k)
        return x + side * w, y0 + (y1 - y0) * t, 2.6 + 6 * k + 8 * max(0, .4 - t) ** 2 * 6 * (.3 + .7 * k)
    for i in range(n):
        a, b = i / n, (i + 1) / n
        for side in (-1, 1):
            m.face([rib(a, side, 0), rib(b, side, 0), rib(b, side, 1), rib(a, side, 1)], "strakes" if side < 0 else "char", 1.3)
        m.face([rib(a, -1, .5), rib(b, -1, .5), rib(b, 1, .5), rib(a, 1, .5)], "plankfloor", 1.1)
    m.face([rib(0, -1, 0), rib(0, 1, 0), rib(0, 1, 1), rib(0, -1, 1)], "dim", 1.4)
    for t in (.3, .55, .8):
        m.tube([rib(t, -1, 1), rib(t, 1, 1)], .8, "timber", 6, 1.6)
    c = draw(m, 118, 100, (50, 82))
    u, v = at(c, 54, 10)
    for q in (0, 3):
        c.stamp(u - 4 + q, v - 20 - q // 3, ["ab", "ab", "ab", "bk", "b.", "b.", "k.", "b.", "b.", "b.", "k.", "b.", "b.", "b.", "k.", "b.", "b.", "k."], P)
    u, v = at(c, 40, 7)
    c.stamp(u - 4, v - 3, [".aabb..", "ab..kba", "abkkbbk", ".bbkkk."], P)
    lamp(c, 40.5, 9, 17)
    grass(c, (at(c, 0, 40), at(c, 51, 12)))
    return c, {}


def fishbreeder():
    """A house beside a basin of stone with red and golden fish, a red bridge over it, a lamp of stone, a net at the wall."""
    m = Model()
    house(m, 14, 12, 48, 36, 20, 14, "slate", "lime", mid=9)
    m.on_wall(False, 12, 18, 0, 7, 16, "door"), m.on_wall(False, 12, 28, 4, 8, 11, "panes"), m.on_wall(False, 12, 37, 4, 8, 11, "panes")
    m.box(-12, -2, 0, 14, 36, 5, "jstone", "jstone", "jstone")
    m.face([(-10, 0, 5.1), (12.4, 0, 5.1), (12.4, 34, 5.1), (-10, 34, 5.1)], "pond")
    m.frame_box(-12, -2, 14, 36, 0)
    # the bridge
    for y in (13, 20):
        m.tube([(-13, y, 8), (-7, y, 13), (1, y, 15), (9, y, 13), (14, y, 9)], .9, "redwood", 8, 1.8)
        for x, z in ((-12, 7), (-5.5, 12), (1, 13.4), (7.5, 12)):
            m.tube([(x, y, z - 5), (x, y, z + 1)], .7, "redwood", 6, 1.8)
    prev = None
    for i in range(9):
        t = i / 8
        q = (-13 + 27 * t, 5 + 5.6 * math.sin(math.pi * t))
        if prev:
            m.face([(prev[0], 13, prev[1]), (q[0], 13, q[1]), (q[0], 20, q[1]), (prev[0], 20, prev[1])], "plankfloor", 1.2)
        prev = q
    c = draw(m, 116, 88, (54, 76))
    for i, (x, y, k) in enumerate(((-5, 5, 0), (3, 3, 1), (7, 9, 0), (-3, 27, 1), (5, 29, 0), (-7, 30, 2), (8, 24, 2))):
        u, v = at(c, x, y, 5)
        c.stamp(u - 2, v - 1, ([".ooe", "Oo.."], ["wro.", "..Rw"], ["ffo.", "..o."])[k], P)
    c.stamp(*[a + b for a, b in zip(at(c, 31, 6), (-3, -11))], STONELAMP, P)
    u, v = at(c, 48, 10)
    c.stamp(u - 5, v - 13, ["b.....b", "bj.j.jb", "b.j.j.b", "bj.j.jb", "b.j.j.k", "bj.j.jb", "k.j.j.b", "bj.j.jb", "b.jhj.b", "b..h..k", "b.....b", "k.....b", "b.....b"], P)
    ivy(c, *at(c, 14, 40), 4, 8, 5)
    return c, {}


def goldspinner():
    """A plastered house with a green roof and gilded ends; in its open front a wheel spins golden thread; hanks of it hang in the sun."""
    m = Model()
    house(m, 0, 0, 40, 24, 21, 15, "moss", "lime", top="goldridge", mid=9)
    m.on_wall(True, 0, 6, 4, 11, 12, "paper")
    m.on_wall(False, 0, 4, 0, 7, 16, "door"), m.on_wall(False, 0, 15, 0, 22, 16, "dark")
    m.on_wall(False, 0, 14, 0, 1.6, 17, "beam", .5, 1.6), m.on_wall(False, 0, 36, 0, 1.6, 17, "beam", .5, 1.6)
    house(m, 38, 8, 60, 25, 34, 11, "moss", "lime", top="goldridge", mid=16)
    m.on_wall(False, 8, 44, 21, 11, 8, "panes"), m.on_wall(False, 8, 46, 4, 9, 9, "bars")
    c = draw(m, 112, 92, (38, 80))
    u, v = at(c, 24, -1)                             # the wheel
    for i in range(48):
        a = 2 * math.pi * i / 48
        c.stamp(u + round(5.4 * math.cos(a)), v - 8 + round(5.8 * math.sin(a)), ["y" if math.sin(a - .8) < 0 else "Y"], P)
    for i in range(8):
        a = 2 * math.pi * i / 8 + .2
        for q in (1, 2, 3, 4):
            c.stamp(u + round(q * math.cos(a)), v - 8 + round(q * 1.05 * math.sin(a)), ["b"], P)
    c.stamp(u, v - 8, ["f"], P), c.stamp(u - 1, v - 2, ["bbk", "b.k"], P)
    c.stamp(u + 6, v - 8, ["yy......", "..yyYf..", ".....bfb", "......b.", "......b.", "......b.", ".....bbk"], P)
    u, v = at(c, -4, 24)                             # hanks on a pole
    c.stamp(u - 3, v - 17, ["b....................", "aaab.................", ".bbaaaab............."], P)
    for i in range(20):
        c.stamp(u - 3 + i, v - 17 + i // 2, ["a", "k"], P)
    for i in (0, 19):
        for j in range(17):
            c.stamp(u - 3 + i, v - 17 + i // 2 + j, ["b" if j % 6 else "k"], P)
    for k in range(4):
        x = u - 1 + k * 4 + k // 2
        c.stamp(x, v - 15 + (x - u + 3) // 2, ["fYO", "FyY", "yYZ", "FfY", "yYZ", "FyO", "yYZ", "fYZ", ".Y."][:7 + k % 3], P)
    u, v = at(c, 46, 1)
    c.stamp(u - 4, v - 6, ["..yfY..", ".yFYyZ.", "aabbbbk", "bkabkbk", "abkbkkk", ".kkkkk."], P)
    ivy(c, *at(c, 60, 8), 4, 6, 7)
    return c, {}


def scouthouse():
    """A small house, at its side a tower of boards for the watch, open below its roof, with a bell; a straw hat, a staff, a flag."""
    m = Model()
    house(m, 0, 0, 32, 22, 19, 13, "rust", "lime", top="redridge", mid=9)
    m.on_wall(False, 0, 6, 0, 7, 15, "door"), m.on_wall(False, 0, 18, 4, 9, 10, "panes")
    m.on_wall(True, 0, 6, 4, 10, 10, "paper")
    m.box(32, 4, 0, 50, 22, 6, "jstone")
    m.box(32.5, 4.5, 6, 49.5, 21.5, 46, "light", "dim", "plankfloor")
    for left, plane, a in ((True, 32.5, 4.5), (True, 32.5, 20), (False, 4.5, 32.5), (False, 4.5, 48)):
        m.on_wall(left, plane, a, 6, 1.6, 40, "beam", .15, 1.6)
    m.on_wall(False, 4.5, 38, 28, 6, 8, "bars"), m.on_wall(True, 32.5, 10, 31, 5, 8, "bars")
    m.box(30.5, 2.5, 46, 51.5, 22, 48, "beam", "beam", "plankfloor")
    for x, y in ((31.5, 3.5), (50, 3.5), (31.5, 21)):
        m.tube([(x, y, 48), (x, y, 64)], .9, "redwood", 6, 1.9)
    m.tube([(31.5, 21, 52.5), (31.5, 3.5, 52.5), (50.5, 3.5, 52.5)], .7, "redwood", 6, 1.8)
    m.box(36, 9, 48, 47, 18, 64, "black")
    roof(m, 31, 3, 51, 22, 64, 11, "rust", "lime", "redridge", 4)
    m.frame_box(32, 4, 50, 22, 46, 24)
    for x, y in ((32, 4), (50, 4), (32, 22), (50, 22)):
        m.beam((x, y, 46), (x, y, 64))
    m.beam((32, 22, 64), (32, 4, 64), (50, 4, 64))
    c = draw(m, 104, 120, (34, 108))
    u, v = at(c, 40.5, 3, 62)
    c.stamp(u - 2, v, ["..k..", ".yYZ.", ".yYZ.", "yYYZZ", "YZZZk"], P)
    u, v = at(c, 28, -1)                             # a hat, a staff, a bundle
    c.stamp(u, v - 15, ["b", "b", "k", "b", "b", "b", "k", "b", "b", "b", "b", "k", "b", "b", "k"], P)
    c.stamp(u - 7, v - 5, ["..yY...", ".yYYZ..", "yYYZZZk", ".kkkkk.", "..RrRD."], P)
    banner(c, *at(c, -4, 20), 26)
    grass(c, (at(c, 0, 14), at(c, 46, 3)))
    return c, {}


def web(c, places, bright="J", pale="j", rings=(.34, .62, .88)):
    """A cobweb between eight places of a frame, given around it: threads to its middle and rings that sag between them."""
    pts = [at(c, *p) for p in places]
    mx, my = sum(p[0] for p in pts) / 8, sum(p[1] for p in pts) / 8

    def line(p, q, letter):
        n = max(1, round(max(abs(p[0] - q[0]), abs(p[1] - q[1]))))
        for i in range(n + 1):
            c.stamp(round(p[0] + (q[0] - p[0]) * i / n), round(p[1] + (q[1] - p[1]) * i / n), [letter], P)
    for r in rings:
        ring = [(mx + (x - mx) * r, my + (y - my) * r) for x, y in pts]
        for p, q in zip(ring, ring[1:] + ring[:1]):
            line(p, q, pale)
    for p in pts:
        line((mx, my), p, bright)
    return round(mx), round(my)


def frame8(x0, x1, y0, y1, z0, z1):
    """Eight places around an upright rectangle: its corners and the middles of its sides."""
    x, y, z = (x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2
    return [(x0, y0, z0), (x, y, z0), (x1, y1, z0), (x1, y1, z), (x1, y1, z1), (x, y, z1), (x0, y0, z1), (x0, y0, z)]


SPIDER = ["n..n.n", ".nnnn.", "nRnnnn", ".nnnn.", "n..n.n"]


def spiderfarm():
    """A house with an upper floor where spiders are bred for their silk: a great web fills its open bay, another one a frame at its side;
    cocoons in a basket."""
    m = Model()
    house(m, 0, 0, 48, 25, 21, 14, "slate", "lime", mid=10)
    house(m, 20, 8, 42, 25, 43, 10, "slate", "lime", z0=24)
    m.on_wall(True, 20, 12, 34, 9, 6, "paper"), m.on_wall(False, 8, 25, 34, 12, 6, "bars")
    m.on_wall(True, 0, 5, 4, 8, 12, "paper"), m.on_wall(True, 0, 14, 4, 8, 12, "paper")
    m.on_wall(False, 0, 4, 0, 7, 16, "door")
    m.on_wall(False, 0, 16, 1, 27, 17, "black")
    for k in (15, 43):
        m.on_wall(False, 0, k, 0, 1.6, 19, "beam", .5, 1.6)
    m.on_wall(False, 0, 15, 0, 29, 1.4, "beam", .5, 1.6)
    for y in (28, 48):
        m.tube([(-2, y, 0), (-2, y, 28)], 1, "timber", 6, 1.8)
    m.tube([(-2, 26, 27), (-2, 50, 27)], 1, "timber", 6, 1.8), m.tube([(-2, 28, 5), (-2, 48, 5)], .8, "timber", 6, 1.8)
    c = draw(m, 122, 100, (60, 88))
    x, y = web(c, frame8(17, 42.6, 0, 0, 2, 16), "j", "g")
    c.stamp(x - 2, y - 2, ["E..E.E", ".EOEE.", "EEOOEE", ".EOEE.", "E..E.E"], P)
    x, y = web(c, frame8(-2, -2, 47.4, 29, 6.4, 26), "J", "j")
    c.stamp(x - 2, y - 2, SPIDER, P)
    u, v = at(c, 46, -3)                             # cocoons in a basket
    c.stamp(u - 4, v - 7, ["..WwW..", ".WwUWwU", "WwUWwUU", "abbabbk", "bkabkbk", "abkbkkk", ".kkkkk."], P)
    ivy(c, *at(c, 0, 25), 3, 6, 4)
    return c, {}


def armorsmithy():
    """The forge glows in an open front below a chimney of brick; an armour with its helmet stands before the wall, an anvil, a tub of water."""
    m = Model()
    house(m, 0, 0, 44, 26, 22, 15, "amber", "lime", top="tanridge", mid=10)
    m.box(29, 15, 24, 36, 21, 46, "lime", "lime", None), m.box(28.2, 14.4, 45, 36.4, 21.4, 47.4, "ledge"), m.face([(30, 16, 47.6), (35, 16, 47.6), (35, 19.8, 47.6), (30, 19.8, 47.6)], "black", 1.3)
    m.on_wall(False, 0, 4, 0, 7, 16, "door"), m.on_wall(False, 0, 15, 0, 25, 17, "dark")
    m.on_wall(False, 0, 14, 0, 1.6, 18, "beam", .5, 1.6), m.on_wall(False, 0, 39.6, 0, 1.6, 18, "beam", .5, 1.6)
    m.on_wall(False, 0, 28, 0, 9, 15, "jstone", .5), m.on_wall(False, 0, 29.4, 5, 6, 6, "glow", .8)
    m.on_wall(True, 0, 7, 5, 11, 12, "paper")
    house(m, 44, 5, 62, 24, 17, 9, "amber", "lime", top="tanridge")
    m.on_wall(False, 5, 48, 4, 9, 9, "bars")
    c = draw(m, 118, 94, (40, 82))
    u, v = at(c, 20, -1)
    c.stamp(u - 3, v - 5, ["IQQQQQA", ".AQAAB.", "..AB...", ".bbkk..", ".bkkk.."], P)
    u, v = at(c, 50, 1)                              # the armour on its stand
    c.stamp(u - 5, v - 19, ["f........f", "yf..rR..fY", ".yfRrRDfY.", "..RrrRDD..", ".kRRRDDDk.", "...wUTk...", "rRkrRrRkrD", "RDrRrRrDRD", "rRRrRrRDrD", "RDYyYyYZRD", "kkrRrRrDkk", "b.RrRrRD.k", "..rRrRrD..", ".rRDrRDrD.", ".RDDRDDRD.", "....bk....", "...bbkk..."], P)
    c.stamp(*[a + b for a, b in zip(at(c, 41, -4), (-3, -7))], TUB, P)
    ivy(c, *at(c, 0, 27), 3, 7, 6)
    return c, {}


def labyrinth():
    """Walls with caps of tiles round a yard of raked sand, ring in ring with gaps, in its middle a hall with two red roofs; a gate at the front."""
    m = Model()
    X, Y = 66, 52
    m.box(-2, -2, 0, X + 2, Y + 2, 3, "jstone", "jstone", "raked")

    def low(x0, y0, x1, y1):
        """A wall of plaster with tiles on it."""
        t = 1.3
        a, b, c_, d = (min(x0, x1) - t, min(y0, y1) - t, max(x0, x1) + t, max(y0, y1) + t)
        m.box(a, b, 3, c_, d, 9, "lime", "lime", None)
        o = 1.1
        if c_ - a > d - b:
            y = (b + d) / 2
            m.face([(a - o, b - o, 8.6), (c_ + o, b - o, 8.6), (c_ + o, y, 11.4), (a - o, y, 11.4)], "slate")
            m.face([(a - o, d + o, 8.6), (c_ + o, d + o, 8.6), (c_ + o, y, 11.4), (a - o, y, 11.4)], "slate")
        else:
            x = (a + c_) / 2
            m.face([(a - o, b - o, 8.6), (a - o, d + o, 8.6), (x, d + o, 11.4), (x, b - o, 11.4)], "slate")
            m.face([(c_ + o, b - o, 8.6), (c_ + o, d + o, 8.6), (x, d + o, 11.4), (x, b - o, 11.4)], "slate")
    low(0, 0, 0, Y), low(0, Y, X, Y), low(X, 0, X, Y), low(0, 0, 22, 0), low(38, 0, X, 0)
    low(12, 12, 12, Y - 10), low(12, Y - 10, 24, Y - 10), low(12, 12, 38, 12), low(X - 12, 12, X - 12, 34)
    low(0, 25, 6, 25), low(50, 0, 50, 6)
    # the hall in the middle
    house(m, 26, 26, 50, 43, 22, 8, "rust", "lime", z0=3, foot=2, top="redridge", over=4.4)
    house(m, 30, 29, 46, 40, 38, 9, "rust", "lime", z0=28, top="redridge", over=3.8)
    m.on_wall(False, 26, 35, 5, 7, 12, "hatch"), m.on_wall(True, 26, 31, 8, 7, 8, "paper")
    m.on_wall(False, 29, 33, 31, 10, 5, "panes"), m.on_wall(True, 30, 31, 31, 7, 5, "paper")
    # the gate
    house(m, 22, -4, 37, 2, 17, 7, "rust", "beam", top="redridge", over=3.6, posts=False, end="light", foot=0)
    m.on_wall(False, -4, 25, 0, 9, 14, "door", .5), m.on_wall(False, -4, 23, 0, 1.6, 16, "beam", .6, 1.6), m.on_wall(False, -4, 34.4, 0, 1.6, 16, "beam", .6, 1.6)
    m.frame_box(-2, -2, X + 2, Y + 2, 3)
    c = draw(m, 146, 120, (62, 102))
    c.stamp(*[a + b for a, b in zip(at(c, 14, -5), (-3, -11))], STONELAMP, P), c.stamp(*[a + b for a, b in zip(at(c, 45, -5), (-3, -11))], STONELAMP, P)
    u, v = at(c, 6, 44)                              # a cherry tree
    c.stamp(u - 1, v - 10, ["Nt", "Nt", "Nt", "Nu", "Nt", "Nu", "Nt", "Nut", "Nutt"], P)
    for a, b, q, r in ((-5, -13, 5, 4), (5, -14, 6, 4), (0, -18, 6, 5), (-1, -11, 4, 2)):
        leaves(c, u + a, v + b, q, r, 3, CHERRY)
    ivy(c, *at(c, -3, 30), 4, 5, 6), ivy(c, *at(c, 66, -3), 4, 5, 9)
    return c, {}


CHERRY = ((103, 67, 55), (171, 79, 67), (191, 103, 91), (211, 131, 115), (231, 159, 143), (255, 191, 179), (255, 251, 243))


def dungeon():
    """A stronghold on a leaning foot of great stones; its gate of iron bars leads down into the dark; above it a gallery with slits, at the back
    a keep with two roofs; torches, a post with arms to strike at."""
    m = Model()
    lean(m, 0, 0, 54, 36, 0, 18, 2.6, "bigstone", "bigstone")
    m.arch(False, 1.2, 20, 0, 13, 15, "jstone", .8), m.arch(False, 1.0, 21.6, 0, 9.8, 13, "grate", 1.4)
    house(m, 4, 3, 50, 19, 29, 8, "slate", "lime", z0=18, over=3.6)
    for k in (8, 15, 22, 29, 36, 43):
        m.on_wall(False, 3, k, 21, 2, 5.5, "black")
    for k in (6, 12):
        m.on_wall(True, 4, k, 21, 2, 5.5, "black")
    house(m, 12, 14, 42, 34, 47, 9, "slate", "lime", z0=18, over=4)
    for k in (16, 23, 30, 36):
        m.on_wall(False, 14, k, 38, 2, 5, "black")
    for k in (18, 25):
        m.on_wall(True, 12, k, 38, 2, 5, "black")
    house(m, 18, 17, 36, 31, 66, 11, "slate", "lime", z0=52, over=4)
    m.on_wall(False, 17, 22, 57, 10, 5, "bars"), m.on_wall(True, 18, 20, 57, 7, 5, "bars")
    m.frame_box(0, 0, 54, 36, 18)
    c = draw(m, 120, 124, (46, 110))
    for x in (16.4, 36):
        u, v = at(c, x, .4, 11)
        c.stamp(u - 1, v - 4, [".y.", "yFo", "ofe", ".k.", ".b.", ".k."], P, "fire")
    u, v = at(c, 48, -5)
    c.stamp(u - 5, v - 16, ["....bk....", "....bk....", "abbbbkbbbk", "....bk....", "...ybk....", "abbbbkbbk.", "....bk....", "....bk....", "...YYYZ...", "....bk....", "....bk....", "....bk....", "....bk....", "...bbkk...", "..bbbbkk.."], P)
    grass(c, (at(c, 0, 34), at(c, 10, 0), at(c, 54, 0)))
    ivy(c, *at(c, 0, 12), 4, 6, 6, 5)
    return c, {}


def pole(c, x, y, z, high):
    """The ringed pole of their soldiers."""
    u, v = at(c, x, y, z)
    c.stamp(u, v - high, ["fF", "yZ"] + [("rD", "RD", "kk")[(i // 2) % 3 if i % 2 else (i // 2) % 2] for i in range(high - 2)], P)


def guardhall():
    """A hall for guards on a leaning foot of stones: plaster and slits, a porch with a roof of its own over the gate, on the hall a second room under
    a roof with gables; the ringed pole, shields on the wall, a lamp of stone."""
    m = Model()
    lean(m, 0, 0, 50, 30, 0, 9, 1.4, "bigstone", "bigstone")
    house(m, 2, 2, 48, 28, 26, 10, "slate", "lime", z0=9, over=4.4)
    house(m, 13, 8, 37, 24, 45, 12, "slate", "lime", z0=26, over=4)
    m.on_wall(False, 8, 17, 36, 15, 6, "bars"), m.on_wall(True, 13, 11, 36, 9, 6, "bars")
    for k in (7, 14, 21):
        m.on_wall(True, 2, k, 15, 2.2, 6, "black")
    for k in (34, 40):
        m.on_wall(False, 2, k, 15, 2.2, 6, "black")
    m.box(8, -6, 0, 27, 2, 21, "lime", "lime", None), m.on_wall(False, -6, 14, 0, 7.4, 15, "door")
    for k in (8, 25.4):
        m.on_wall(False, -6, k, 0, 1.6, 21, "beam", .15, 1.6)
    m.on_wall(False, -6, 12.4, 0, 1.4, 17, "beam", .3, 1.6), m.on_wall(False, -6, 21.6, 0, 1.4, 17, "beam", .3, 1.6), m.on_wall(False, -6, 10.4, 16.6, 14.4, 1.8, "beam", .5, 1.6)
    roof(m, 8, -6, 27, 12, 21, 10, "slate", "lime", over=3, turn=True)
    m.frame_box(0, 0, 50, 30, 9), m.frame_box(8, -6, 27, 2, 21)
    for x, y in ((2, 2), (48, 2), (2, 28), (48, 28)):
        m.beam((x, y, 9), (x, y, 26))
    m.beam((2, 28, 26), (2, 2, 26), (48, 2, 26))
    c = draw(m, 114, 112, (42, 96))
    pole(c, 33, 16, 53, 19)
    for x, y, z in ((38.6, 1.4, 11.4), (1.2, 11, 11.4)):
        u, v = at(c, x, y, z)
        c.stamp(u - 1, v - 1, [".rR.", "rfyR", "RyZD", ".RD."], P)
    u, v = at(c, 34, -7)
    c.stamp(u - 3, v - 11, STONELAMP, P)
    grass(c, (at(c, 0, 26), at(c, 50, 0), at(c, 6, 0)))
    ivy(c, *at(c, 0, 25), 4, 6, 3, 4)
    return c, {}


def hightower():
    """A tower of four floors on a high leaning foot of great stones, each with a small roof all round, the last with gables; slits, a gallery for the
    watch at the top, the ringed pole, a flag."""
    m = Model()
    lean(m, 0, 0, 38, 32, 0, 23, 3.4, "bigstone", "bigstone")
    m.box(11, -1, 0, 25, 5, 19, "jstone", "jstone", "jstone"), m.on_wall(False, -1, 14.4, 0, 7.4, 15, "door")
    floors = ((3.4, 3.4, 34.6, 28.6, 23, 40, 7), (6.4, 5.8, 31.6, 26.2, 40, 56, 7), (9.4, 8.2, 28.6, 23.8, 56, 71, 6.4), (11.4, 9.8, 26.6, 22.2, 71, 85, 11))
    for n, (x0, y0, x1, y1, z0, z1, h) in enumerate(floors):
        house(m, x0, y0, x1, y1, z1, h, "wine", "lime", z0=z0, over=4 - n * .15, top="redridge", **({} if n == 3 else dict(hip=.92, tips=False)))
        for k in ((10, 19, 27), (12, 24), (14, 22), ())[n]:
            m.on_wall(False, y0, k, z0 + 7, 2, 6, "black")
        for k in ((9, 16, 22), (11, 19), (14,), ())[n]:
            m.on_wall(True, x0, k, z0 + 7, 1.9, 6, "black")
    m.on_wall(False, 9.8, 14, 76, 10, 6, "bars"), m.on_wall(True, 11.4, 12, 76, 8, 6, "bars")
    m.frame_box(0, 0, 38, 32, 23)
    c = draw(m, 100, 150, (44, 132))
    pole(c, 23, 16, 94, 16)
    banner(c, *at(c, 34, -5), 30, "RrR", top="k", signs=("...", "w.w", ".w.", "www", "...", ".w.", "www", ".w.", "..."))
    u, v = at(c, 7, -3)
    c.stamp(u - 3, v - 11, STONELAMP, P)
    ivy(c, *at(c, 0, 22), 4, 7, 3, 8)
    grass(c, (at(c, 0, 30), at(c, 38, 0)))
    return c, {}


def raked(p):
    """Bright sand with the lines of a rake."""
    n = dice(p.x, p.y, 5)
    i = 6 - ((p.y + p.x // 3) % 3 == 0) * 1.3 + (n > .85) - (n < .1) - (2 if p.shade else 0)
    return pick(R["plaster"], i)


def pond(p):
    """Still green water, darker at its back edge."""
    n = soft(p.x, p.y, 4, 1.5, 6) + (dice(p.x, p.y, 2) - .5) * .3
    if n > .93:
        return (155, 223, 231)
    return pick([(0, 47, 19), (7, 75, 51), (0, 99, 135), (0, 107, 135), (0, 143, 195)], 1 + n * 3 - (1.4 if p.up < 2 or p.shade else 0))


def furrows(p):
    k = math.floor(p.Y + 100) % 5
    return pick(R["earth"], (1 if k in (0, 4) else 4) + dice(p.x, p.y) * 1.6 - (1 if p.shade else 0))


def thatch(p):
    """Straw in layers, grey with age."""
    nx, ny, _ = NOW[0].normals[p.n]
    lit = nx < 0 and abs(nx) > abs(ny) or ny > .2
    k = math.floor((p.Y if abs(nx) > abs(ny) else p.X) * 1.2 + 400)
    n = (dice(k, p.y // 5, 3) - .5) * 1.7 + (soft(k, p.y, 5, 9, 5) - .5) * 1.6 + (dice(p.x, p.y) - .5) * .7 - ((p.y + p.x // 3 + int(dice(k, 8) * 2)) % 7 == 0) * .9
    ramp = [(87, 51, 39), (103, 67, 55), (99, 87, 75), (123, 87, 71), (135, 123, 107), (163, 135, 115), (183, 159, 139), (203, 183, 167)]
    return pick(ramp, (4.7 if lit else 2.3) + n + (1 if p.up < 1 else 0) - (1.4 if p.down < 1 and not lit else 0))


def kiln(p):
    """Smoothed clay, black with soot to its top, with cracks."""
    n = (dice(p.x, p.y) - .5) * .8 + (soft(p.x, p.y, 4, 3, 6) - .5) * 1.8
    black_ = max(0, (p.Z - 9) / 8) + (soft(p.x, p.y, 5, 4, 2) - .5) * .6
    if black_ > .6:
        return pick(INK, -.6 + p.tone * 3.6 + n * .7)
    return pick(R["copper"], .4 + p.tone * 5.6 + n - black_ * 2 - (1 if p.shade else 0))


def bigstone(p):
    """Great stones without mortar, no two of a size."""
    if p.side == "T":
        return pick(INK, 5 + dice(p.x, p.y))
    left = NOW[0].normals[p.n][0] < -.5
    y = p.y + (p.x // 2 if left else -(p.x // 3))
    row = (y + (dice(p.x // 9, 2) > .5) * 2) // 5
    off = p.x + int(dice(row, 4) * 7)
    k = off // 7
    joint = off % 7 == 0 or (y + (dice(p.x // 9, 2) > .5) * 2) % 5 == 0
    n = dice(k, row, 7)
    i = (4.6 if left else 1.6) + n * 1.8 + (dice(p.x, p.y) - .5) * .9 + (off % 7 == 1) * .7
    return pick(INK, 2.4 if joint and left else 0 if joint else i)


def bars(p):
    """A window with upright bars."""
    u, v, w, h = place(p)
    if v < 1 or u < 1 or u >= w - 1:
        return R["wood"][4 if p.side == "L" else 1]
    return R["tan"][4 if p.side == "L" else 2] if u % 2 == 0 else BLACK


pixels.MATS.update(
    raked=raked, pond=pond, furrows=furrows, thatch=thatch, kiln=kiln, bigstone=bigstone, bars=bars,
    slats=lambda p: R["wood"][3 if (p.down + 9) % 3 else 1], threads=lambda p: R["linen"][3 if p.x % 2 else 0], redwood=ridge([(55, 7, 0), (91, 15, 7), (111, 47, 31), (135, 71, 51), (171, 79, 67)]),
    goldridge=ridge([(147, 87, 31), (183, 139, 55), (207, 175, 75), (243, 235, 111)]), ochre=cloth(R["straw"][:6]),
    stripes=lambda p: (R["linen"][3 + (p.side != "S")] if (p.x + 400) % 6 < 3 else BRICK[4 if p.side == "S" else 2]))
pixels.ROOFS.add("thatch")
HOUSES = dict(jmarket=(market, 13, None), jbarracks=(barracks, 13, None), jblackroot=(blackroot, 13, None), jcharcoal=(charcoal, 13, (2, None)),
              jferry=(ferryyard, 13, None), jfish=(fishbreeder, 13, None), jgold=(goldspinner, 13, None), jscout=(scouthouse, 13, None),
              jsmoke=(smokery, 13, (1, None)), jspider=(spiderfarm, 13, None), jweaving=(weavingmill, 13, None), jarmor=(armorsmithy, 13, None),
              jlabyrinth=(labyrinth, 13, None), jdungeon=(dungeon, 13, None), jguard=(guardhall, 13, None), jtower=(hightower, 13, None))

if __name__ == "__main__":
    os.makedirs(sys.argv[1], exist_ok=True)
    for name in sys.argv[2:] or HOUSES:
        print(name, roman2.save(name, sys.argv[1], HOUSES))
