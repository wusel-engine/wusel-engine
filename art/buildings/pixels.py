# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Paints a model of `model.py` pixel by pixel in the manner of the 256-colour games of 1996:
every pixel belongs to one surface, surfaces have few colours, tiles are a chequered pattern,
windows a lattice; light falls from the left. Nothing is scaled down, nothing is blurred.
"""
import math
import numpy as np
from model import METRIC

FINE = 5
LIGHT = np.array([-0.62, 0.48, 0.62]) / np.linalg.norm([-0.62, 0.48, 0.62])
SHADOW = (0.55, 0.0)      # how far a shadow falls along X for one pixel of height

R = dict(
    plaster=[(75, 67, 59), (99, 87, 75), (115, 103, 87), (135, 123, 107), (159, 147, 131), (179, 167, 151), (199, 191, 175), (219, 211, 199), (243, 235, 223)],
    wood=[(55, 7, 0), (87, 51, 39), (103, 67, 55), (123, 87, 71), (143, 111, 91), (163, 135, 115), (183, 159, 139), (203, 183, 167)],
    red=[(55, 7, 0), (91, 15, 7), (111, 27, 15), (131, 39, 31), (151, 59, 47), (171, 79, 67), (191, 103, 91), (211, 131, 115), (231, 159, 143)],
    tan=[(55, 7, 0), (91, 47, 19), (115, 71, 35), (139, 99, 55), (167, 131, 83), (191, 163, 115), (219, 199, 151)],
    orange=[(159, 75, 0), (187, 99, 19), (219, 127, 43), (251, 159, 75), (255, 191, 51)],
    grey=[(0, 0, 0), (35, 39, 35), (55, 63, 55), (79, 87, 79), (107, 111, 107), (131, 139, 131), (159, 163, 159), (183, 187, 183), (211, 215, 211)],
    steel=[(51, 51, 59), (71, 75, 83), (95, 99, 111), (119, 127, 135), (147, 155, 163), (171, 179, 187), (199, 207, 215), (239, 251, 255)],
    leaf=[(0, 63, 23), (7, 87, 23), (15, 111, 19), (39, 135, 27), (75, 159, 43), (115, 183, 63)],
    grass=[(31, 71, 0), (47, 91, 7), (67, 115, 11), (91, 135, 19), (115, 159, 31), (139, 179, 43), (167, 203, 59)],
    straw=[(123, 59, 19), (147, 87, 31), (171, 119, 47), (183, 139, 55), (195, 159, 67), (207, 175, 75), (219, 195, 87), (243, 235, 111)],
    copper=[(55, 7, 0), (91, 27, 19), (111, 47, 31), (135, 71, 51), (159, 99, 71), (183, 131, 99), (207, 163, 127), (231, 195, 159), (255, 231, 199)],
    earth=[(55, 39, 11), (67, 47, 15), (79, 59, 23), (91, 67, 31), (107, 79, 39), (119, 91, 51), (131, 103, 63), (143, 115, 75)],
    ash=[(35, 39, 35), (55, 63, 55), (75, 67, 59), (99, 87, 75), (115, 103, 87), (131, 127, 111), (147, 139, 123)],
    coal=[(0, 0, 0), (0, 0, 0), (35, 39, 35), (35, 39, 35), (55, 63, 55), (79, 87, 79), (107, 111, 107)],
    bark=[(55, 7, 0), (87, 51, 39), (87, 51, 39), (103, 67, 55), (123, 87, 71), (143, 111, 91), (163, 135, 115)],
    water=[(0, 47, 123), (0, 71, 147), (0, 91, 163), (0, 115, 179), (0, 143, 195), (31, 183, 215), (99, 211, 223), (239, 251, 255)],
    glass=[(0, 63, 23), (23, 95, 27), (43, 143, 63), (67, 195, 115), (99, 247, 175), (239, 251, 255)],
    bottle=[(31, 71, 0), (47, 91, 7), (67, 115, 11), (91, 135, 19), (139, 179, 43), (223, 235, 239)],
    linen=[(159, 147, 131), (179, 167, 151), (199, 191, 175), (219, 211, 199), (243, 235, 223), (255, 251, 243)],
    gold=[(147, 87, 31), (183, 139, 55), (219, 195, 87), (255, 255, 127)],
)
FIRE = [(159, 75, 0), (187, 99, 19), (219, 127, 43), (255, 191, 51), (255, 219, 23), (255, 255, 0)]
SNOW = [(127, 135, 175), (151, 163, 195), (163, 175, 207), (179, 191, 219), (191, 203, 231), (207, 219, 243), (223, 235, 255), (255, 255, 255)]


def dice(*n):
    """A fixed random number of 0 to 1 for a place."""
    h = 2166136261
    for v in n:
        h = ((h ^ (int(v) & 0xffffffff)) * 16777619) & 0xffffffff
        h ^= h >> 13
    h = (h * 0x5bd1e995) & 0xffffffff
    return ((h ^ (h >> 15)) & 0xffff) / 65535


def soft(x, y, sx, sy, seed=0):
    """Smooth noise of 0 to 1 with cells of sx by sy."""
    x, y = x / sx, y / sy
    i, j = math.floor(x), math.floor(y)
    a, b = x - i, y - j
    a, b = a * a * (3 - 2 * a), b * b * (3 - 2 * b)
    c = [dice(i + p, j + q, seed) for q in (0, 1) for p in (0, 1)]
    return (c[0] * (1 - a) + c[1] * a) * (1 - b) + (c[2] * (1 - a) + c[3] * a) * b


class Px:
    """What a material knows of its pixel."""
    __slots__ = "x y X Y Z tone side up down left right shade n seed top over under before after".split()


def pick(ramp, i):
    return ramp[max(0, min(len(ramp) - 1, int(i)))]


# ---- materials: Px -> colour or None (nothing there)
def plaster(p, warm=0):
    r = R["plaster"]
    n = soft(p.x, p.y + p.x * (.5 if p.side == "L" else -.33), 1.6, 4.5, p.seed)
    if p.side == "T":
        return pick(r, 6 + (n > .8) - (n < .2))
    if p.side == "S":
        i = 1.6 + p.tone * 6.4 - (n < .16) + (n > .92) + (two(1, 0, p) - .5) * .5
        return pick(r, round(i) - (p.up < 1) - (1 if p.shade else 0))
    if p.side == "L":
        if p.up < 1 and p.over in ROOFS:
            return R["wood"][4] if dice(p.x, 71) > .5 else r[7]
        i = 6 - (n < .22) - (n < .07) + (n > .93)
        i += p.right < 1 and p.down > 2 and dice(p.y, 3) > .35
    else:
        i = 3 - (n < .16) + (n > .9)
        i -= p.up < 2 and p.over in ROOFS and dice(p.x, p.up, 5) > .3
        i += p.right in (1, 2) and p.up > 1
    return pick(r, i - (1 if p.shade else 0))


def plinth(p):
    r = R["red"]
    n = dice(p.x // 3, 7 + p.seed)
    if p.side == "S":
        return pick(r, round(2.2 + p.tone * 4.4 - (n < .3) * .6) - (p.down < 1 and dice(p.x) > .4))
    if p.side == "L":
        return pick(r, 6 - (n < .4) - (dice(p.x, p.y) < .06) + (p.right < 1) - (p.shade and 1))
    return pick(r, 4 - (n < .45) - (p.down < 1 and dice(p.x) > .3) + (p.right == 0 and 1))


def two(a, b, p, wide=1):
    return a if ((p.x // wide) + p.y) & 1 else b


def tiles(p, kind):
    """Roof tiles: rows of light and dark."""
    t, o, d = R["tan"], R["orange"], R["red"]
    lit = p.tone > .55
    lit &= kind != "brown"
    n = soft(p.x, p.y, 3.5, 2.5, 11)
    edge = p.up < 1 or (p.side != "T" and p.right < 1 and False)
    pair, first = ((p.x + p.y % 2 * 2) // 2) & 1, (p.x + p.y % 2 * 2) & 1
    if kind == "tile":
        if lit:
            if p.down < 1:
                return pick(t, 5 if dice(p.x // 2, 1) > .3 else 4)
            if edge:
                return pick(t, 5)
            if pair:
                return t[4 if first == 0 else 5]
            n += (dice(p.x // 2, p.y, 8) - .5) * .5
            return o[3] if n > .98 else o[2] if n > .66 else o[1] if n > .14 else o[0]
        if edge:
            return pick(t, 4 if dice(p.x // 2, 2) > .3 else 3)
        if p.down < 1:
            return R["wood"][2] if dice(p.x // 2, 3) > .4 else R["wood"][1]
        return t[3 if n > .8 else 2] if pair else t[1]
    if kind == "orange":
        if lit:
            if edge or p.down < 1:
                return o[3] if dice(p.x // 2, 9) > .3 else o[2]
            n += (dice(p.x // 2, p.y, 8) - .5) * .7
            if pair:
                return o[4 if n > 1.1 else 3 if n > .6 else 2]
            return o[2 if n > .8 else 1]
        if edge:
            return o[2]
        if p.down < 1:
            return R["wood"][1]
        return o[0 if n > .35 else 1] if pair and n > .2 else t[2]
    if kind == "red":
        row = (p.x + p.y * 2) % 4 < 2
        n += (dice(p.x // 2, p.y, 8) - .5) * .4
        if lit:
            return pick(d, 5 + (edge or row) - (n < .22))
        if edge:
            return pick(d, 5 if (p.x // 2) % 2 else 6)
        return pick(d, 3 if row and n > .35 else 1 if n < .2 and not row else 2)
    if kind == "brown":
        if lit:
            return pick(t, 5 if edge or p.down < 1 else (4 if pair else 3) + (n > .85))
        if edge:
            return pick(t, 4 if dice(p.x // 2, 2) > .3 else 3)
        if p.down < 1:
            return R["wood"][2] if dice(p.x // 2, 3) > .4 else R["wood"][1]
        return t[2] if pair else t[1]
    if kind == "slate":
        g = R["steel"]
        return pick(g, (4 if lit else 1) + (edge and 1) + two(1, 0, p) + (n > .8))
    if kind == "straw":
        g = R["straw"]
        k = dice(p.x // 1, (p.y + p.x // 2) // 3, 8)
        return pick(g, (4 if lit else 1) + (k > .6) + (edge and 1) - (k < .2))
    raise KeyError(kind)


def flat(p):
    """A flat roof with a light rim, stained by rain."""
    r = R["plaster"]
    rim = ("", "ledge", "plaster")
    if p.under in rim or p.before in rim:
        return r[8]
    if p.over in rim or p.after in rim:
        return r[6]
    n = soft(p.x - p.y, p.y, 5, 2.4, 3) + (dice(p.x, p.y) - .5) * .22
    return r[6 if n > .62 else 4 if n < .27 else 5]


def bench(p):
    """A low bench: a light board on dark feet."""
    if p.up < 1:
        return R["tan"][5]
    return R["tan"][2] if p.left < 2 or p.right < 2 else (0, 0, 0)


def fire(p):
    n = dice(p.x, p.y // 2, 3)
    return pick(FIRE, 5.6 - abs(p.left - p.right) * .9 - p.down * .1 - n * 1.6 + min(p.up, 2) * .6)


def boards(p, ramp="wood"):
    """Upright boards."""
    r = R[ramp]
    n, m = dice(p.x // 2, 17 + p.seed), dice(p.x, p.y // 5, 5)
    if p.side == "L":
        return pick(r, (5 if ramp == "wood" else 4) - (n < .4) + (m > .85) - (p.x % 2 == 0 and n > .2) - (p.up < 1) - (p.shade and 1))
    return pick(r, 1 + (n > .62) - (m < .12) + (m > .95))


def railing(p):
    r = R["wood"]
    if p.side == "T":
        return r[3 + (dice(p.x, p.y) > .5)]
    if p.side == "L":
        return r[0] if p.left + p.right < 2 and p.up + p.down > 1 else r[6 - (dice(p.x, p.y // 2) < .4)]
    return r[0] if p.left + p.right < 2 and p.up + p.down > 1 else r[2 + (dice(p.x, 5) > .55)]


def logends(p):
    """Sawn ends of a pile of logs on a wall that looks to the left, bark on the other one."""
    y = p.y + (p.x // 2 if p.side == "L" else -(p.x // 3))
    t, b = R["tan"], R["bark"]
    row = y // 4
    if p.side == "R":
        i, j = (p.x + (row & 1) * 2) % 4, y % 4
        n = dice((p.x + (row & 1) * 2) // 4, row)
        if i in (1, 2) and j in (1, 2):
            return t[4 if i + j == 2 and n > .3 else 3 if n > .25 else 2]
        if (i, j) in ((0, 0), (3, 0), (0, 3), (3, 3)):
            return (0, 0, 0)
        return t[2 if i + j < 4 else 1]
    if p.side == "L":
        i, j = (p.x + (row & 1) * 2) % 4, y % 4
        if i in (1, 2) and j in (1, 2):
            return t[6 if i == 1 and j == 1 else 5]
        if (i, j) in ((0, 0), (3, 0), (0, 3), (3, 3)):
            return b[0]
        return t[4] if i + j < 4 else t[3]
    if p.side == "T":
        return b[5 - (p.y % 3 == 0) - (dice(p.x // 4, p.y) < .3)]
    return (b[4], b[3], b[1], b[0])[y % 4] if dice(p.x // 3, row) > .25 else (b[3], b[3], b[1], b[0])[y % 4]


def upright(p):
    """Split logs standing side by side, their feet darker."""
    b = R["bark"]
    k = p.x % 3
    n = dice(p.x // 3, 12)
    return pick(b, 1 + p.tone * 4 + (k == 0) * 1.2 - (k == 2) * 1.6 + (n > .6) - (dice(p.x, p.y // 3) < .15) - (p.down < 1))


def billets(p):
    """Split logs on end around the clamp: strips of three pixels, light, wood, crack."""
    t, b = R["tan"], R["bark"]
    k, n = (p.x + 1) % 3, dice((p.x + 1) // 3, p.seed)
    i = (1 if p.tone < .4 else 2 if p.tone < .66 else 3) + (n > .7) - (n < .2)
    if p.up < 1:
        return pick(t, i + 2)
    if k == 2 or p.down < 1 and n > .5:
        return b[0 if i < 3 else 1]
    if k == 0:
        return pick(t, i + 1)
    return pick(b, i + 1) if n > .4 else pick(t, i)


def crop(p):
    """Beds of herbs in rows."""
    k = int(p.Y * 1.0) % 4
    n = dice(p.x, p.y, 6)
    if k < 1 and n > .35:
        return R["earth"][2 + int(n * 3)]
    if n > .955:
        return ((219, 99, 99), (243, 235, 111), (211, 167, 255))[int(dice(p.x, p.y) * 3)] if dice(p.x, 3) < 1 else None
    return pick(R["leaf"], 1 + n * 3.6 + (k == 3))


def lattice(p):
    if p.left < 1 and p.side == "L" or p.up < 1:
        return R["grey"][3] if p.side == "L" else R["grey"][2]
    if p.side == "R" and p.right < 1:
        return R["plaster"][4]
    return two((0, 0, 0), R["wood"][2] if p.side == "R" else R["wood"][3], p)


def door(p):
    if p.side == "L":
        if p.right < 1 or p.up < 1:
            return R["wood"][1]
        return R["wood"][3 + (dice(p.x // 2, 4) > .5)]
    if p.left < 1 or p.up < 1:
        return R["wood"][0]
    if p.right < 1:
        return R["grey"][3]
    if p.down < 1:
        return R["grey"][2]
    if p.left == 1 and p.down in (7, 8):
        return R["grey"][5 - p.down + 6]
    return R["wood"][1 + (dice(p.x, p.y // 4, 5) > .62)]


def dark(p):
    """An opening: black, a little light at its right jamb and on the floor."""
    if p.side == "L":
        return R["grey"][3] if p.left < 1 else R["grey"][2] if p.left < 2 and dice(p.y) > .5 else (0, 0, 0)
    if p.right < 1:
        return R["grey"][4]
    if p.right < 2 or (p.down < 2 and dice(p.x, p.y) > .4):
        return R["grey"][2]
    if p.right < 4 and two(1, 0, p):
        return R["grey"][1]
    return (0, 0, 0)


def deep(p):
    """The dim room behind columns."""
    if p.up < 2:
        return (0, 0, 0)
    n = soft(p.x, p.y, 3, 5, 3)
    return R["grey"][1 + (p.up > 5) + (n > .75)] if n > .3 or p.up > 6 else (0, 0, 0)


def water(p):
    """Still water in the shade: slate grey, a few bright lines."""
    r = R["steel"]
    if p.up < 2:
        return r[0]
    y = p.y + p.x // 3
    if y % 3 == 0 and soft(p.x, p.y, 2.5, 1, 6) > .62:
        return r[6 if dice(p.x // 2, p.y) > .5 else 5]
    return r[2 + (soft(p.x, p.y, 3, 1.5, 6) > .55)]


def masonry(p):
    """Grey stone of a chimney."""
    r = R["grey"] if (p.x // 2 + p.y // 2) % 3 else R["steel"]
    n = dice(p.x // 2, (p.y + p.x // 2) // 2, 3) + (dice(p.x, p.y, 4) - .5) * .4
    i = (5.4 if p.side == "L" else 2.6) + n * 2.2 - 1.1 + (p.up < 1 and p.side == "L")
    return pick(r, i - (r is not R["grey"]))


def rim(p):
    return R["grey"][8 if p.before != "rim" or p.under != "rim" and dice(p.x) > .4 else 6]


def post(p):
    return R["tan"][5 if p.left < 1 else 2]


def ramped(name, lo=0, hi=None, rough=0.0, scale=(1.0, 1.0), dither=.5):
    r = R[name]
    top = len(r) - 1 if hi is None else hi

    def paint(p):
        n = (dice(p.x // scale[0], p.y // scale[1], p.seed) - .5) * rough
        i = lo + (p.tone - (.18 if p.shade else 0) + n) * (top - lo) + (two(1, 0, p) - .5) * dither
        return pick(r, max(lo, min(top, round(i))))
    return paint


def stones(p):
    """Rubble masonry."""
    r = R["grey"] if p.side == "R" else R["plaster"]
    y = p.y + (p.x // 2 if p.side == "L" else -(p.x // 3))
    row = y // 3
    k = (p.x + (row & 1) * 2) // 4
    joint = y % 3 == 0 or (p.x + (row & 1) * 2) % 4 == 0
    return pick(r, (5 if p.side == "L" else 3) + (dice(k, row, 3) > .6) - (dice(k, row, 9) < .3) - (joint and 1))


def bricks(p):
    r = R["red"]
    y = p.y + (p.x // 2 if p.side == "L" else -(p.x // 3))
    joint = (p.x + (y // 2 % 2) * 2) % 4 == 0 and y % 2 == 0
    n = dice(p.x // 2, y // 2, 3)
    i = p.tone * 6.2 + .6
    return pick(r, round(i) + (n > .75) - (n < .2) - (joint and 1))


def gravel(p):
    """Trodden ground with a ragged edge; `top` is how near to the middle it is."""
    if dice(p.x, p.y, 21) > p.top * 2.2 + .12:
        return None
    n = soft(p.x, p.y, 3, 1.4, 5) + (dice(p.x, p.y, 2) - .5) * .5
    return pick(R["plaster"], 2 + n * 4) if dice(p.x, p.y, 33) > .07 else R["grey"][4]


def ashes(p):
    if dice(p.x // 2, p.y, 21) > p.top * 3 - .05:
        return None
    n = soft(p.x, p.y, 3.5, 1.4, 8) + (dice(p.x // 2, p.y, 2) - .5) * .35
    return pick(((75, 67, 59), (99, 87, 75), (115, 103, 87), (135, 123, 107), (159, 147, 131)), n * 5)


def turf(p):
    """Earth over the clamp: sooty at the top."""
    e, a = R["earth"], R["ash"]
    n = (dice(p.x, p.y, 3) - .5) + (soft(p.x, p.y, 4, 3, 9) - .5) * .8
    # few hard steps, as painted by hand: straw-coloured light, brown, dark foot
    v = p.tone + n * .16 + (soft(p.x, p.y, 5, 3, 31) - .5) * .22
    k = 0 if v < .22 else 1 if v < .42 else 2 if v < .66 else 3 if v < .86 else 4
    if p.Z > 20 + n * 4:
        return ((35, 39, 35), (55, 63, 55), (75, 67, 59), (99, 87, 75), (115, 103, 87))[k]
    if dice(p.x // 2, p.y, 14) > .8:
        k = max(0, k - 1)
    return ((67, 47, 15), (87, 51, 39), (115, 71, 35), (139, 99, 55), (167, 131, 83))[k]


def cone(p):
    """Coal: black with blinking edges on the light's side."""
    n = dice(p.x // 2, p.y // 2, 4) + (dice(p.x, p.y, 4) - .5) * .5
    if p.tone < .4:
        return R["grey"][1 + (n > .9)] if n > .72 else (0, 0, 0)
    return pick(R["grey"], 1.2 + n * 3.6 + (p.tone > .7) * .7) if (p.x + p.y) % 2 or n > .5 else R["grey"][1]


def beds(p):
    """Rows of herbs on dark earth."""
    k = int(p.Y * 1.0 + 100) % 4
    n = dice(p.x, p.y, 6)
    if k == 0:
        return R["earth"][1 + int(n * 3)]
    if n > .93 and k == 2:
        return ((223, 99, 99), (243, 235, 111), (211, 167, 255))[int(p.X) // 6 % 3]
    return pick(R["leaf"], n * 3.2 + (k == 3) * 2 - (k == 1))


def glow(p):
    n = soft(p.x, p.y, 2, 1.5, 3)
    return pick(FIRE, 1 + (1 - min(p.up, 6) / 6) * 1.5 + n * 3) if p.down > 0 else (91, 15, 7)


MATS = dict(
    plaster=plaster, plinth=plinth, lattice=lattice, door=door, dark=dark, stones=stones, bricks=bricks,
    gravel=gravel, ashes=ashes, glow=glow, boards=boards, black=lambda p: (0, 0, 0),
    planks=lambda p: boards(p, "tan"),
    tile=lambda p: tiles(p, "tile"), orange=lambda p: tiles(p, "orange"), red=lambda p: tiles(p, "red"),
    brown=lambda p: tiles(p, "brown"), slate=lambda p: tiles(p, "slate"), straw=lambda p: tiles(p, "straw"),
    deep=deep, masonry=masonry, rim=rim, post=post, beamstone=lambda p: R["plaster"][7 if p.up < 1 else 5 if p.down else 3],
    billets=billets, bench=bench, gloom=lambda p: R["plaster"][4 if two(1, 0, p) else 3],
    marble=ramped("plaster", 2, 8, .05, dither=.2), ledge=lambda p: R["plaster"][{"L": 7, "R": 4}.get(p.side, 8) - (dice(p.x, p.y) < .12)], beam=ramped("tan", 1, 6, .2),
    rail=railing, logends=logends, upright=upright, crop=crop, iron=ramped("steel", 0, 7, .1), copper=ramped("copper", 0, 6, .05),
    clay=ramped("red", 2, 8, .15), pot=ramped("copper", 2, 7, .1), stone=ramped("grey", 2, 8, .3),
    turf=turf, leaf=ramped("leaf", 0, 5, .7), coal=cone, fire=fire, flat=flat, beds=beds,
    bark=ramped("bark", 0, 6, .4, (1, 3)), cut=ramped("tan", 4, 6, .5), glass=ramped("bottle", 0, 5, 0),
    water=water, linen=ramped("linen", 0, 5, .2), gold=ramped("gold", 0, 3, .2),
    staves=ramped("wood", 1, 7, .35, (2, 9)),
)
ROOFS = {"tile", "orange", "red", "brown", "slate", "straw"}


class Canvas:
    def __init__(self, model, width, height, corner):
        """`corner`: the pixel of the model's origin."""
        self.w, self.h, self.corner, self.model = width, height, corner, model
        self.rgb = np.zeros((height, width, 3), np.uint8)
        self.solid = np.zeros((height, width), bool)
        self.what = np.full((height, width), "", object)
        self.raster()

    def project(self, p):
        return (self.corner[0] + p[0] - p[1], self.corner[1] - p[0] / 3 - p[1] / 2 - p[2])

    def raster(self):
        W, H, F = self.w * FINE, self.h * FINE, self.model.faces
        depth, ident = np.full((H, W), 1e9), np.full((H, W), -1, int)
        # the light's own picture: how high the uppermost thing over a place is
        LS, L0 = 2, 260
        sun = np.full((400 * LS, 500 * LS), -1e9)
        self.normals = []
        for n, (pts, mat, group, weight) in enumerate(F):
            q = np.array(pts)
            real = q * METRIC
            nrm = np.cross(real[1] - real[0], real[2] - real[0])
            k = 2
            while np.linalg.norm(nrm) < 1e-9 and k + 1 < len(q):
                nrm = np.cross(real[k] - real[0], real[k + 1] - real[0]); k += 1
            nrm = nrm / (np.linalg.norm(nrm) or 1)
            if nrm @ np.array([-1 / METRIC[0], -1 / METRIC[1], 5 / 6 / METRIC[2]]) < 0:
                nrm = -nrm      # towards the viewer
            self.normals.append(nrm)
            sx = (self.corner[0] + q[:, 0] - q[:, 1]) * FINE
            sy = (self.corner[1] - q[:, 0] / 3 - q[:, 1] / 2 - q[:, 2]) * FINE
            self.fill(np.stack([sx, sy], 1), q[:, 0] + q[:, 1] - q[:, 2], depth, ident, n, 1)
            lx, ly = (q[:, 0] + SHADOW[0] * q[:, 2] + 100) * LS, (q[:, 1] + 100) * LS
            if mat not in ("gravel", "ashes"):
                self.fill(np.stack([lx, ly], 1), q[:, 2], sun, None, 0, -1)
        self.sun, self.LS = sun, LS
        self.depth, self.ident = depth, ident

    @staticmethod
    def fill(p, d, depth, ident, n, sign):
        H, W = depth.shape
        x0, x1 = max(int(p[:, 0].min()), 0), min(int(p[:, 0].max()) + 2, W)
        y0, y1 = max(int(p[:, 1].min()), 0), min(int(p[:, 1].max()) + 2, H)
        if x0 >= x1 or y0 >= y1:
            return
        yy, xx = np.mgrid[y0:y1, x0:x1] + .5
        for i in range(1, len(p) - 1):
            a, b, c = p[0], p[i], p[i + 1]
            det = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])
            if abs(det) < 1e-9:
                continue
            u = ((xx - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (yy - a[1])) / det
            v = ((b[0] - a[0]) * (yy - a[1]) - (xx - a[0]) * (b[1] - a[1])) / det
            z = d[0] + u * (d[i] - d[0]) + v * (d[i + 1] - d[0])
            box = depth[y0:y1, x0:x1]
            hit = (u >= -1e-6) & (v >= -1e-6) & (u + v <= 1 + 1e-6)
            hit &= (z < box - 1e-6) if sign > 0 else (z > box)
            box[hit] = z[hit]
            if ident is not None:
                ident[y0:y1, x0:x1][hit] = n

    def paint(self):
        F, w, h = self.model.faces, self.w, self.h
        ids = self.ident.reshape(h, FINE, w, FINE).swapaxes(1, 2).reshape(h, w, -1)
        weight = np.array([f[3] for f in F] + [0.0])
        own = np.full((h, w), -1)
        for y in range(h):
            for x in range(w):
                v, c = np.unique(ids[y, x], return_counts=True)
                c = c * weight[v]
                if c.sum() >= FINE * FINE * .5:
                    own[y, x] = v[np.argmax(c)]
        # faces of one group (a round thing, a wall) count as one surface
        label = {}
        surf = np.full((h, w), -1)
        for y in range(h):
            for x in range(w):
                n = own[y, x]
                if n >= 0:
                    key = (F[n][1], F[n][2] if F[n][2] is not None else n)
                    surf[y, x] = label.setdefault(key, len(label))
        self.own, self.surf = own, surf

        def run(x, y, dx, dy):
            k, s = 0, surf[y, x]
            while k < 12:
                x, y = x + dx, y + dy
                if not (0 <= x < w and 0 <= y < h) or surf[y, x] != s:
                    return k
                k += 1
            return k
        self.info = {}
        for y in range(h):
            for x in range(w):
                n = own[y, x]
                if n < 0:
                    continue
                pts, mat, group, _ = F[n]
                nrm, q = self.normals[n], np.array(pts[0])
                # the place on the face behind the middle of the pixel
                sx, sy = x + .5 - self.corner[0], self.corner[1] - (y + .5)
                g = nrm * METRIC
                # X - Y = sx, X/3 + Y/2 + Z = sy, g.(P - q) = 0
                m = np.array([[1, -1, 0], [1 / 3, 1 / 2, 1], g])
                try:
                    P = np.linalg.solve(m, [sx, sy, g @ q])
                except np.linalg.LinAlgError:
                    P = q
                p = Px()
                p.x, p.y, p.n, p.seed = x, y, n, surf[y, x]
                p.X, p.Y, p.Z = P
                p.side = "L" if nrm[0] < -.9 else "R" if nrm[1] < -.9 else "T" if nrm[2] > .98 else "S"
                p.tone = float(max(0, min(1, .20 + .80 * max(0, nrm @ LIGHT) + .1 * nrm[2])))
                p.up, p.down, p.left, p.right = run(x, y, 0, -1), run(x, y, 0, 1), run(x, y, -1, 0), run(x, y, 1, 0)
                other = lambda a, b: F[own[b, a]][1] if 0 <= a < w and 0 <= b < h and own[b, a] >= 0 else ""
                p.over, p.under, p.before, p.after = other(x, y - 1), other(x, y + 1), other(x - 1, y), other(x + 1, y)
                lx, ly = int((P[0] + SHADOW[0] * P[2] + 100) * self.LS), int((P[1] + 100) * self.LS)
                inside = 0 <= ly < self.sun.shape[0] and 0 <= lx < self.sun.shape[1]
                p.shade = bool(inside and self.sun[ly, lx] > P[2] + 2.5)
                if p.side == "R" and p.shade:
                    ly = int((P[1] - 5 + 100) * self.LS)
                    p.shade = bool(0 <= ly and self.sun[ly, lx] > P[2] + 4)
                if mat in ("gravel", "ashes"):
                    c = np.array(pts)[:, :2].mean(0)
                    r = max(np.hypot(*(np.array(a[:2]) - c)) for a in pts)
                    p.top = max(0, 1 - np.hypot(P[0] - c[0], P[1] - c[1]) / r)
                else:
                    p.top = 0
                self.info[x, y] = p
                color = MATS[mat](p)
                if color is not None:
                    self.rgb[y, x], self.solid[y, x], self.what[y, x] = color, True, mat
        return self

    # ---- by hand
    def stamp(self, x, y, rows, colors, what="stamp"):
        """Small things drawn as letters; '.' leaves the picture as it is."""
        for j, row in enumerate(rows):
            for i, c in enumerate(row):
                if c != "." and 0 <= y + j < self.h and 0 <= x + i < self.w:
                    self.rgb[y + j, x + i], self.solid[y + j, x + i] = colors[c], True
                    self.what[y + j, x + i] = what

    def bush(self, x, y, w, h, ramp="leaf", seed=0, density=.8):
        """Leaves in a heap, lighter at the upper left; `y` is the ground."""
        r = R[ramp]
        for j in range(h):
            for i in range(-w, w + 1):
                d = (i / w) ** 2 + ((j - h * .35) / (h * .7)) ** 2
                if d > .75 + dice(x + i, j, seed) * .5 or dice(i, j, seed + 5) > density:
                    continue
                a, b = x + i, y - j
                if 0 <= a < self.w and 0 <= b < self.h:
                    t = .5 - i / w * .35 + (j / h - .5) * .5 + (dice(i, j, seed + 9) - .5) * .7
                    self.rgb[b, a], self.solid[b, a], self.what[b, a] = pick(r, t * len(r)), True, "bush"

    # ---- other pictures of the same building
    def shadow(self):
        """The part of the shadow that the building does not hide."""
        out = np.zeros((self.h, self.w), bool)
        deep = np.zeros((self.h * 3, self.w * 3))
        for pts, mat, _, _ in self.model.faces:
            if mat in ("gravel", "ashes"):
                continue
            q = np.array(pts)
            x, y = q[:, 0] + SHADOW[0] * q[:, 2], q[:, 1]
            p = np.stack([(self.corner[0] + x - y) * 3, (self.corner[1] - x / 3 - y / 2) * 3], 1)
            self.fill(p, np.ones(len(p)), deep, None, 0, -1)
        cover = (deep > 0).reshape(self.h, 3, self.w, 3).mean((1, 3))
        out = (cover >= .5) & ~(self.solid & (self.what != "gravel") & (self.what != "ashes"))
        # crumbs along the edge of the picture are no shadow
        for _ in range(2):
            n = sum(np.roll(out, s, a).astype(int) for s in (1, -1) for a in (0, 1))
            out &= n >= 2
        return out

    def frame(self):
        """Beams on rubble: the first stage of building, and its shadow."""
        t = R["tan"]
        rgb, solid = np.zeros_like(self.rgb), np.zeros_like(self.solid)
        shade = np.zeros_like(self.solid)
        fine = np.zeros((self.h, self.w))
        for poly in self.model.floor:
            p = np.array([self.project(a) for a in poly])
            self.fill(p, np.ones(len(p)), fine, None, 0, -1)
        for y, x in zip(*np.nonzero(fine)):
            if dice(x // 2, y, 41) + dice(x, y, 42) * .5 > .62:
                rgb[y, x], solid[y, x] = (131, 127, 111), True
        order = sorted(self.model.beams, key=lambda b: -(b[0][0] + b[0][1] + b[1][0] + b[1][1]))
        for a, b in order:
            p, q = self.project(a), self.project(b)
            ga, gb = [(self.corner[0] + c[0] + SHADOW[0] * c[2] - c[1], self.corner[1] - (c[0] + SHADOW[0] * c[2]) / 3 - c[1] / 2) for c in (a, b)]
            for u, v in ((p, q), (ga, gb)):
                k = int(max(abs(u[0] - v[0]), abs(u[1] - v[1]))) + 1
                steep = abs(u[0] - v[0]) < 1
                for i in range(k + 1):
                    x, y = u[0] + (v[0] - u[0]) * i / k, u[1] + (v[1] - u[1]) * i / k
                    x, y = int(math.floor(x)), int(math.floor(y))
                    if not (1 <= x < self.w - 1 and 1 <= y < self.h - 1):
                        continue
                    if u is p:
                        n = dice(x, y, 7)
                        if steep:
                            rgb[y, x - 1], rgb[y, x] = t[6 if n > .12 else 5], t[4 if n > .3 else 3 if n > .1 else 2]
                            solid[y, x - 1] = solid[y, x] = True
                        else:
                            rgb[y - 1, x] = t[6 if n > .25 else 5]
                            solid[y - 1, x] = True
                            if n < .35:
                                rgb[y, x], solid[y, x] = t[4 if n > .15 else 3], True
                    else:
                        shade[y, x] = True
        return rgb, solid, shade & ~solid

    def winter(self):
        """Snow on everything that looks up, icicles below the eaves."""
        rgb, solid = self.rgb.copy(), self.solid.copy()
        swap = {(0, 63, 23): (19, 51, 0), (7, 87, 23): (31, 75, 0), (15, 111, 19): (47, 99, 0), (39, 135, 27): (71, 123, 11), (75, 159, 43): (95, 147, 23),
                (115, 183, 63): (119, 171, 35), (51, 51, 59): (43, 43, 51), (71, 75, 83): (67, 67, 79), (95, 99, 111): (87, 91, 111), (119, 127, 135): (107, 111, 143),
                (147, 155, 163): (127, 135, 175), (171, 179, 187): (151, 163, 195), (199, 207, 215): (179, 191, 219), (239, 251, 255): (223, 235, 255)}
        for y, x in zip(*np.nonzero(solid)):
            c = tuple(int(v) for v in rgb[y, x])
            if c in swap:
                rgb[y, x] = swap[c]
        F = self.model.faces
        for (x, y), p in self.info.items():
            if not self.solid[y, x] or self.what[y, x] in ("stamp", "bush", "fire", "glow", "water", "gravel", "ashes", "molten", "brew", "mash"):
                continue
            mat, nz = F[p.n][1], self.normals[p.n][2]
            lit = p.tone > .55
            if mat == "turf" and p.Z > 16 + soft(p.x, p.y, 3, 2, 5) * 3:
                continue        # warm
            if nz > .35 and mat not in ("black", "soot"):
                patch = soft(p.x + p.y, p.y - p.x * .4, 9, 6, 77 + p.seed) + (dice(p.x, p.y, 1) - .5) * .06
                bare = patch > .58 and mat in ROOFS and p.up > 1 and p.down > 0
                if bare:
                    continue
                n = soft(p.x, p.y, 3, 2, 70)
                rgb[y, x] = pick(SNOW, (5.4 if lit else 1.6) + n * 2.6 + (p.up < 1 and 1))
            elif nz > .3 and mat != "soot" and dice(p.x, p.y, 6) > .35:
                rgb[y, x] = pick(SNOW, 5 + 2 * dice(p.x, p.y))
        # icicles and drifts on ledges
        for x in range(self.w):
            for y in range(1, self.h - 1):
                p, q = self.info.get((x, y)), self.info.get((x, y + 1))
                if p is None or F[p.n][1] not in ROOFS and F[p.n][1] not in ("ledge",) or p.down > 0:
                    continue
                if q is not None and self.normals[q.n][2] > .35:
                    continue
                if dice(x // 1, y // 9, 90) < .42:
                    continue
                k = 1 + int(dice(x, 91) ** 2.2 * (7 if F[p.n][1] in ROOFS else 3))
                for j in range(1, k + 1):
                    if y + j < self.h and solid[y + j, x]:
                        rgb[y + j, x] = pick(SNOW, 7 if j < k else 5)
        # what was drawn by hand gets a white cap
        for x in range(self.w):
            for y in range(1, self.h):
                if self.what[y, x] in ("stamp", "bush") and self.what[y - 1, x] != self.what[y, x]:
                    for j in range(1 + (dice(x, y, 4) > .5)):
                        if y + j < self.h and self.what[y + j, x] in ("stamp", "bush") and dice(x, 8) > .25:
                            rgb[y + j, x] = pick(SNOW, 7 - j)
        return rgb, solid


def rgba(rgb, solid, alpha=255):
    return np.dstack([rgb, np.where(solid, alpha, 0).astype(np.uint8)])
