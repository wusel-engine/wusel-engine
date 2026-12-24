# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Houses for the Nubians of The Settlers II that only Widelands' economies know: `python3 amazon2.py OUT [name ...]`.

Their manner: walls of mud with rows of wooden pins, soft battlements and horns through which sticks go; round huts of sticks under
cones of straw with frayed eaves, golden where the sun is and rusty at the right; round roofs of mud, skulls, cacti, pale sand."""
import math
import os
import sys
import numpy as np
import pixels
import roman2
from model import Model
from pixels import Canvas, R, dice, pick, soft
from viking2 import OAK, UMBER, at, crag, ivy

TAN = [(55, 7, 0), (91, 47, 19), (115, 71, 35), (139, 99, 55), (167, 131, 83), (191, 163, 115), (219, 199, 151)]
GOLD = [(55, 7, 0), (91, 47, 19), (123, 59, 19), (135, 71, 23), (147, 87, 31), (171, 119, 47), (183, 139, 55), (195, 159, 67), (207, 175, 75), (219, 195, 87), (231, 215, 99), (243, 235, 111)]
PLUM = [(35, 39, 35), (55, 7, 0), (87, 51, 39), (103, 67, 55), (123, 87, 71), (143, 111, 91), (163, 135, 115)]
P = dict(k=(0, 0, 0), K=(55, 7, 0), a=(219, 199, 151), b=(167, 131, 83), c=(139, 99, 55), d=(115, 71, 35), D=(91, 47, 19),
         W=(243, 235, 223), w=(219, 211, 199), U=(179, 167, 151), T=(135, 123, 107), S=(99, 87, 75),
         H=(211, 215, 211), h=(159, 163, 159), g=(107, 111, 107), G=(55, 63, 55), n=(35, 39, 35),
         r=(191, 71, 59), R=(151, 39, 31), q=(91, 15, 7), y=(243, 235, 111), Y=(207, 175, 75), Z=(147, 87, 31), o=(219, 127, 43), O=(187, 99, 19), e=(159, 75, 0),
         z=(31, 183, 215), x=(0, 115, 179), X=(0, 47, 123), l=(115, 183, 63), L=(39, 135, 27), M=(7, 87, 23), m=(0, 63, 23),
         p=(207, 163, 127), P=(159, 99, 71), E=(111, 47, 31), v=(147, 99, 171), V=(75, 39, 103))


# ---- materials
def sticks(ramp, base, gap):
    """Upright poles of different thickness with black between them."""
    def paint(p):
        k, i = p.x // 5, p.x % 5
        a = int(dice(k, 3, p.seed) * 2.99)
        t = base + p.tone * 4.4 + (dice(k, i // 2, 5) - .5) * 1.6 + (dice(p.x, p.y // 4, 6) - .5) * 1.3
        dark = i == a or i == (a + 2 + (dice(k, 8) > .5)) % 5
        if p.up < 2 and p.over in pixels.ROOFS:
            return (0, 0, 0) if dice(p.x, 9) > .35 else ramp[0]
        if dark:
            return (0, 0, 0) if dice(p.x, p.y // 5, 2) > .5 - gap else ramp[0]
        return pick(ramp, t - (1.4 if p.shade else 0) - (p.down < 1) * .8)
    return paint


def adobe(p):
    """Mud, smoothed by hand: light at the left, a warm grain, worn at its foot."""
    r = R["plaster"]
    i = {"L": 6.2, "R": 3.0, "T": 6.8}.get(p.side, .5 + p.tone * 7.0)
    i += (soft(p.x, p.y, 4, 5, p.seed) - .5) * 1.6 + (dice(p.x, p.y, 3) - .5) * .7
    g = dice(p.x, p.y, 11)
    if p.side != "T":
        if p.down < 4 and dice(p.x, p.y, 7) > .45 + p.down * .1:
            i -= 1
        if p.up < 1:
            i += 1.1
        if p.up < 2 and p.over in pixels.ROOFS:
            return R["plaster"][1 if p.side == "R" else 3]
        if p.side == "L" and p.right < 1 or p.side == "R" and p.left < 1:
            i += .9
    if p.shade:
        i -= 1.3
    if g > .975:
        return (207, 163, 127) if i > 5 else (159, 99, 71) if i > 3 else (103, 67, 55)
    return pick(r, i)


def coat(p):
    """The bluish mud of their watch houses."""
    i = {"L": 6.2, "R": 2.6, "T": 7}.get(p.side, .6 + p.tone * 6.6) + (soft(p.x, p.y, 3, 4, p.seed) - .5) * 1.8 + (dice(p.x, p.y, 3) - .5) * 1.3
    return pick([(51, 51, 59), (55, 63, 55), (71, 75, 83), (107, 111, 107), (131, 139, 131), (159, 163, 159), (183, 187, 183), (211, 215, 211), (255, 243, 211)], i - (1.2 if p.shade else 0) + (p.up < 1))


def straws(a, b, ramp, z0, z1, n):
    """Straw that runs down from a top, or from a ridge between `a` and `b`."""
    dx, dy = (b[0] - a[0]) * 1.291, (b[1] - a[1]) * 1.581
    long = math.hypot(dx, dy)

    def paint(p):
        X, Y = (p.X - a[0]) * 1.291, (p.Y - a[1]) * 1.581
        t = max(0, min(1, (X * dx + Y * dy) / long ** 2)) if long else 0
        X, Y = X - t * dx, Y - t * dy
        far = math.hypot(X, Y)
        turn = math.atan2(Y, X) / (2 * math.pi)
        k = int((turn + 1) * n + t * long / 1.5 + (dice(int(far / 4), 6) - .5) * 1.2)
        i = len(ramp) * (.06 + .84 * p.tone ** 1.1)
        i += (dice(k, int(far / 4.5 + dice(k, 4) * 3), 2) - .5) * len(ramp) * .29 + (dice(p.x, p.y, 3) - .5) * len(ramp) * .16 + (soft(p.x, p.y, 7, 6, 5) - .5) * len(ramp) * .12
        if p.down < 1:
            i -= len(ramp) * (.12 if dice(p.x, 5) > .5 else -.1)
        return pick(ramp, i - (len(ramp) * .16 if p.shade else 0))
    return paint


RAMPS = dict(tan=TAN, gold=GOLD, plum=PLUM)


def cone(m, a, z0, r, z1, ramp="tan", b=None, belly=.9, fray=2.4, seed=0):
    """A roof of straw over a point or over a line from `a` to `b`; its lower edge is frayed."""
    b = b or a
    n = 96
    name = f"straw{len(pixels.MATS)}"
    pixels.MATS[name] = straws(a, b, RAMPS[ramp], z0, z1, 84)
    pixels.ROOFS.add(name)
    dx, dy = b[0] - a[0], b[1] - a[1]
    rings, g = [], ("round", m.part())
    for s in range(7):
        t = s / 6
        ring = []
        for i in range(n):
            w = 2 * math.pi * i / n
            q = b if dx * math.cos(w) + dy * math.sin(w) > 0 else a
            j = dice(i, seed, 5) if s == 0 else .5
            rr = max(.05, r * (1 - t) ** belly + (j - .5) * fray)
            ring.append((q[0] + rr * math.cos(w) / 1.291, q[1] + rr * math.sin(w) / 1.581, z0 + (z1 - z0) * t - (j * 1.8 if s == 0 else 0)))
        rings.append(ring)
    for low, high in zip(rings, rings[1:]):
        for i in range(n):
            j = (i + 1) % n
            m.face([low[i], low[j], high[j], high[i]], name, 1.0, g)


def ring_wall(m, a, r, z0, z1, mat, b=None, r1=None, top=None):
    """A round wall, or one with two round ends."""
    b = b or a
    n = 64
    dx, dy = b[0] - a[0], b[1] - a[1]
    g = ("round", m.part())
    low, high = [], []
    for i in range(n):
        w = 2 * math.pi * i / n
        q = b if dx * math.cos(w) + dy * math.sin(w) > 0 else a
        for out, rr, z in ((low, r, z0), (high, r if r1 is None else r1, z1)):
            out.append((q[0] + rr * math.cos(w) / 1.291, q[1] + rr * math.sin(w) / 1.581, z))
    for i in range(n):
        j = (i + 1) % n
        m.face([low[i], low[j], high[j], high[i]], mat, 1.0, g)
    if top:
        m.face(high, top)


def lean(m, x0, y0, x1, y1, z0, z1, by=1.5, mat="adobe", top="adobe", w=1.0):
    """Walls that lean inwards a little."""
    a, b, c, d = (x0, y0), (x1, y0), (x1, y1), (x0, y1)
    A, B, C, D = (x0 + by, y0 + by), (x1 - by, y0 + by), (x1 - by, y1 - by), (x0 + by, y1 - by)
    for (p, q, P_, Q_) in ((a, d, A, D), (a, b, A, B), (b, c, B, C), (d, c, D, C)):
        m.face([(*p, z0), (*q, z0), (*Q_, z1), (*P_, z1)], mat, w)
    if top:
        m.face([(*A, z1), (*B, z1), (*C, z1), (*D, z1)], top)


def crest(m, x0, y0, x1, y1, z, step=6.2, high=3.4, back=True, mat="adobe"):
    """Soft battlements: the wall ends in a row of round lumps."""
    def side(point, lo, hi, deep):
        n = max(2, round((hi - lo) / step))
        w = (hi - lo) / n
        line = [(lo, z + .8)]
        for i in range(n):
            for k in range(7):
                t = math.pi * (1 - k / 6)
                line.append((lo + w * (i + .5) + w * .43 * math.cos(t), z + .8 + high * math.sin(t) ** .8))
        line.append((hi, z + .8))
        g = ("round", m.part())
        for (a, p), (b, q) in zip(line, line[1:]):
            for d in (0, deep):
                m.face([(*point(a, d), z - 1), (*point(b, d), z - 1), (*point(b, d), q), (*point(a, d), p)], mat, 1.2, (mat, g, d))
            m.face([(*point(a, 0), p), (*point(b, 0), q), (*point(b, deep), q), (*point(a, deep), p)], mat, 1.0, (mat, g, "top"))
    side(lambda k, d: (k, y0 + d), x0, x1, 1.8), side(lambda k, d: (x0 + d, k), y0, y1, 1.8)
    if back:
        side(lambda k, d: (k, y1 - d), x0, x1, 1.8), side(lambda k, d: (x1 - d, k), y0, y1, 1.8)


HORNS = []


def horn(m, x, y, z0, z1, r=2.6, mat="adobe"):
    """A pillar at a corner, thinner to the top, sticks go through it."""
    m.lathe(x, y, [(r, z0), (r * .92, (z0 + z1) / 2), (r * .66, z1 - 1.6), (r * .25, z1)], mat, 16, 1.25)
    HORNS.append((x, y, z1))


def spire(m, x, y, z, r, h, mat="adobe"):
    """The end of a tower: rounded steps and a point."""
    m.lathe(x, y, [(r, z), (r * .96, z + h * .2), (r * .62, z + h * .32), (r * .6, z + h * .45), (r * .34, z + h * .55), (r * .3, z + h * .68), (.3, z + h)], mat, 24, 1.1)


# ---- by hand
def finish(c):
    """The sticks in the horns."""
    for n, (x, y, z) in enumerate(HORNS):
        u, v = at(c, x, y, z)
        c.stamp(u - 3, v + 1, ["....KK", ".cdK..", "DK...."] if n % 2 else ["...cK", ".KDK.", "dK..."], P)
        c.stamp(u + 1, v + 7, ["cK"], P), c.stamp(u - 3, v + 9, ["Kd"], P)
    HORNS.clear()
    return c


def pins(c, left, plane, lo, hi, zs, step=7.0):
    """Rows of wooden pins in a wall; only where one sees the wall."""
    for n, z in enumerate(zs):
        k = lo + (step / 2 if n % 2 else 0)
        while k <= hi:
            u, v = at(c, plane, k, z) if left else at(c, k, plane, z)
            if 0 <= v < c.h - 1 and 0 <= u < c.w - 1 and c.what[v, u] in ("adobe", "coat") and c.what[v, u + 1] in ("adobe", "coat"):
                c.stamp(u, v, ["oD", ".K"] if left else ["cK", ".K"], dict(P, o=(191, 131, 67)))
            k += step


def slots(m, left, plane, places, z, h=5, w=None):
    """Small black windows, in pairs."""
    for k in places:
        for q in (0, 3.6 if not left else 3.2):
            m.on_wall(left, plane, k + q, z, w or (1.9 if left else 2.4), h, "black")


def desert(p):
    """Sand that ends in single grains."""
    e = min(p.left, p.right, (p.up + 1) * 2, (p.down + 1) * 2)
    if dice(p.x, p.y, 5) > .24 + e * .13:
        return None
    return pick([(135, 123, 107), (159, 99, 71), (183, 131, 99), (199, 143, 111), (207, 163, 127), (219, 211, 199), (231, 195, 159)], 1.2 + dice(p.x, p.y, 2) * 4.6 + soft(p.x, p.y, 6, 3, 2) * 1.6 - (1.8 if p.shade else 0))


def yard(p):
    """Trodden ground with straw."""
    e = min(p.left, p.right, (p.up + 1) * 2, (p.down + 1) * 2)
    if dice(p.x // 2, p.y, 5) > .3 + e * .12:
        return None
    if dice(p.x // 2, p.y, 8) > .93:
        return (195, 159, 67)
    return pick(R["plaster"], 1.4 + soft(p.x, p.y, 6, 2, 2) * 2.4 + dice(p.x, p.y, 2) * 1.6 - (1 if p.shade else 0))


def greydoor(p):
    """A door of old planks in a black gap."""
    if p.left < 2 or p.up < 2:
        return (0, 0, 0)
    return pick(R["grey"], (2.2, 4.6, 3.4, 5.2)[p.x % 4] + (dice(p.x, p.y // 3) - .5) * 1.4 - (p.down < 1) * 1.2)


def web(p):
    """A window with a lattice of iron."""
    if p.left < 1 or p.up < 1:
        return R["plaster"][2]
    return R["grey"][5] if (p.x + p.y) % 4 == 0 or (p.x - p.y) % 4 == 0 else (0, 0, 0)


def trunk(p):
    """The bark of a baobab: smooth folds, grey and a little pink."""
    f = soft(p.x, p.y, 2.0, 10, p.seed)
    ramp = [(55, 7, 0), (75, 67, 59), (87, 51, 39), (103, 67, 55), (123, 87, 71), (143, 111, 91), (159, 147, 131), (179, 167, 151), (199, 191, 175)]
    return pick(ramp, .6 + p.tone * 6.2 + (f - .5) * 3.6 + (dice(p.x, p.y, 4) - .5) * .9 - (1.6 if p.shade else 0))


def mask(p):
    """The front of a house as a painted face of wood: eyes, a long nose, teeth above the door; read off the place on it."""
    x, z = (p.X - MASK[0]) / MASK[2], (p.Z - MASK[1]) / MASK[3]          # -1 to 1, 0 to 1
    g = dice(p.x, p.y, 3) - .5
    a = abs(x)
    red, bone, black = R["red"], [(159, 147, 131), (179, 167, 151), (199, 191, 175), (219, 211, 199)], (0, 0, 0)
    edge = a ** 2.2 + abs(z * 2 - 1.04) ** 3
    if edge > .86:
        return pick(TAN, 2.6 + g * 2 + (p.left < 2) * 1.4)
    if edge > .74:
        return bone[int(2 + g * 2)] if int((math.atan2(z - .5, x) + 4) * 7) % 2 else pick(red, 3)
    ex, ez = (a - .44) * .9, (z - .6 - (a - .44) * .14) * 2.7
    d = ex * ex + ez * ez
    if d < .016:
        return black
    if d < .062:
        return pick(bone, 1.6 + z + g * 2)
    if d < .1:
        return black
    if .1 < a < .8 and .74 < z - (a - .44) * .14 < .8:
        return pick([(207, 175, 75), (183, 139, 55), (147, 87, 31)], .6 + g * 2 + (x > 0))
    if a < .09 + (.74 - z) * .3 and .42 < z < .84:
        return pick(TAN, (4.8 if x < 0 else 2.4) + g)
    if .3 < z < .4 and a < .62:
        return black if int((x + 2) * 9) % 2 and z < .37 else bone[int(2 + g * 2)]
    if z > .82 and int((x + 2) * 6) % 2:
        return pick([(207, 175, 75), (183, 139, 55), (147, 87, 31)], 1 + g * 2)
    if a > .5 and int(z * 16) % 3 == 0 and z < .56:
        return pick([(207, 175, 75), (183, 139, 55), (147, 87, 31)], 1 + g * 2)
    return pick(red, 3.4 + g * 1.6 - (x > .3))


MASK = [0, 0, 1, 1]


def dugout(p):
    """The side of a boat that was a trunk."""
    y = p.y + p.x // 3 if p.side == "R" else p.y - p.x // 2
    return pick(UMBER, 1.8 + p.tone * 5.4 + (dice(p.x // 5, y) - .5) * 1.8 + (p.up < 1) * 1.8 - (p.down < 1) * 1.4)


def rope(p):
    return pick(GOLD, 3 + p.tone * 7 + ((p.x + p.y) % 3 == 0) * -3)


def cloth(a, b, wide=4):
    def paint(p):
        n = (p.x + (p.y // 2 if p.side != "R" else 0)) // wide % 2
        ramp = a if n else b
        return pick(ramp, .6 + p.tone * (len(ramp) + .6) + (dice(p.x, p.y, 4) - .5) * .8 - (1.2 if p.shade else 0) - (p.down < 1) * 1.4)
    return paint


OCHRE = [(115, 71, 35), (147, 87, 31), (171, 119, 47), (195, 159, 67), (207, 175, 75), (219, 195, 87)]
BLOOD = [(55, 7, 0), (91, 15, 7), (131, 39, 31), (151, 59, 47), (171, 79, 67)]
SEA = [(0, 47, 123), (0, 71, 147), (0, 91, 163), (0, 115, 179), (31, 183, 215)]
BONE = [(115, 103, 87), (135, 123, 107), (159, 147, 131), (179, 167, 151), (199, 191, 175), (219, 211, 199), (243, 235, 223)]
pixels.MATS.update(mask=mask, dugout=dugout, rope=rope, blood=cloth(BLOOD, OCHRE), sea2=cloth(SEA, BONE), beans=lambda p: pick([(55, 7, 0), (91, 27, 19), (111, 47, 31), (135, 71, 51), (159, 99, 71)], dice(p.x, p.y, 6) * 4.6),
                   mudrow=lambda p: None if min(p.left, p.right) < 2 and dice(p.x, p.y) > .5 else pick([(55, 39, 11), (67, 47, 15), (79, 59, 23), (91, 67, 31), (119, 91, 51)], soft(p.x, p.y, 4, 1.6, 6) * 3 + dice(p.x, p.y, 2) * 1.6),
                   ebony=lambda p: pick([(0, 0, 0), (35, 39, 35), (51, 51, 59), (55, 63, 55), (79, 87, 79)], p.tone * 4.6 + (dice(p.x // 3, p.y) - .5) * 1.4), ironwood=lambda p: pick([(55, 7, 0), (91, 15, 7), (91, 27, 19), (111, 47, 31), (135, 71, 51), (159, 99, 71)], p.tone * 5 + (dice(p.x // 3, p.y) - .5) * 1.6),
                   balsa=lambda p: pick(TAN, 1.4 + p.tone * 5.2 + (dice(p.x // 3, p.y) - .5) * 2), rosecut=lambda p: (191, 103, 91) if dice(p.x, p.y) > .4 else (171, 79, 67), greycut=lambda p: (107, 111, 107) if dice(p.x, p.y) > .4 else (79, 87, 79))
pixels.MATS.update(sticks=sticks(UMBER, 1.5, .1), canes=sticks(OAK, 1.1, .16), adobe=adobe, coat=coat, desert=desert, yard=yard, greydoor=greydoor, webgate=web, trunk=trunk)

SKULL = [".WWH.", "WWWHh", "nWnHh", "WWnHg", ".nHn."]
CACTUS = ["...lM...", "...lM.l.", ".l.lM.lM", "lM.lMlLM", "lLlLLLM.", ".MMlLM..", "...lM...", "...LM...", "...lm..."]
FLAME = ["...e...", "..eO...", "..OyO..", ".eOyOe.", ".OyyyO.", "..OyO.."]


def leaves(c, x, y, w, h, seed, ramp=((0, 63, 23), (7, 87, 23), (15, 111, 19), (39, 135, 27), (75, 159, 43), (115, 183, 63))):
    """A tuft of a crown, light from the upper left."""
    for j in range(-h, h + 1):
        for i in range(-w, w + 1):
            d = (i / w) ** 2 + (j / h) ** 2
            if d > .7 + dice(x + i, y + j, seed) * .5:
                continue
            a, b = x + i, y + j
            if 0 <= a < c.w and 0 <= b < c.h:
                c.rgb[b, a] = pick(ramp, 2.6 - i / w * 1.5 - j / h * 1.7 + (dice(a, b, seed + 1) - .5) * 3)
                c.solid[b, a], c.what[b, a] = True, "bush"


def grass(c, spots):
    """Blades of grass at the foot of the walls: each spot goes to the nearest picture in its row."""
    for x, y in spots:
        if not 0 <= y < c.h:
            continue
        near = [q for q in range(max(0, x - 16), min(c.w, x + 17)) if c.solid[y, q]]
        if near:
            q = min(near, key=lambda q: abs(q - x))
            d = 1 if x > q else -1
            for i in range(1, 4):
                if dice(x, i) > .25:
                    c.stamp(q + d * i, y - (dice(x, i, 4) > .5), ["L" if dice(i, y) > .6 else "M"], P, "bush")


def mast(c, x, y, z, high):
    """The ringed pole of their soldiers."""
    u, v = at(c, x, y, z)
    for i in range(high):
        c.stamp(u, v - high + i, ["yY" if i < 2 else "ob" if i % 5 == 2 else "cD" if i % 5 < 4 else "KK"], P)


# ---- the houses
def sooty(p):
    """Mud above a fire: blacker and blacker to its top."""
    a = adobe(p)
    k = (p.Z - 15) / 13 + (soft(p.x, p.y, 3, 5, 4) - .5) * .7
    if k <= 0:
        return a
    return pick([(35, 39, 35), (55, 47, 43), (75, 67, 59), (99, 87, 75), (115, 103, 87), (135, 123, 107), (159, 147, 131), (179, 167, 151)], sum(a) / 3 / 31 * (1 - min(.62, k * .5)))


def burnt(p):
    """Mud that a fire inside has blackened from the middle up."""
    a = adobe(p)
    k = (p.Z - 26) / 20 + (soft(p.x, p.y, 3, 6, 4) - .5) * .6
    return a if k <= 0 else pick([(35, 39, 35), (55, 47, 43), (75, 67, 59), (99, 87, 75), (115, 103, 87), (135, 123, 107), (159, 147, 131), (179, 167, 151)], sum(a) / 3 / 31 * (1 - min(.66, k * .62)))


def granite(p):
    """Grey stone with a light upper edge."""
    i = {"L": 5.4, "R": 2.6, "T": 7}.get(p.side, .4 + p.tone * 7.4) + (soft(p.x, p.y, 2.4, 2, p.seed) - .5) * 2 + (dice(p.x, p.y, 3) - .5) * 1.2
    i += (1.4 if p.up < 1 or p.left < 1 else 0) - (1.6 if p.right < 1 or p.down < 1 else 0) - (1.4 if p.shade else 0)
    return pick([(51, 51, 59), (71, 75, 83), (83, 87, 95), (107, 111, 107), (131, 139, 131), (147, 155, 163), (171, 179, 187), (199, 207, 215)], i)


def chips(p):
    """Trodden ground with splinters of stone."""
    e = min(p.left, p.right, (p.up + 1) * 2, (p.down + 1) * 2)
    if dice(p.x // 2, p.y, 5) > .22 + e * .1:
        return None
    if dice(p.x, p.y, 8) > .9:
        return (171, 179, 187)
    return pick([(83, 87, 95), (107, 111, 107), (115, 103, 87), (135, 123, 107), (159, 147, 131)], soft(p.x, p.y, 6, 2, 2) * 2.6 + dice(p.x, p.y, 2) * 2 - (1 if p.shade else 0))


def leaf(ramp):
    """A crown of leaves as II paints its trees: little tufts, light at their upper left, black green between them."""
    def paint(p):
        e = min(p.left, p.right, p.up, p.down)
        if e < 1 and dice(p.x, p.y, 3) > .42:
            return None
        y = p.y + int(dice(p.x // 5, 2, p.seed) * 3) + (p.x % 5 > 2)
        row, j = y // 3, y % 3
        x = p.x + int(dice(row, 1, p.seed) * 5)
        k, i = x // 4, x % 4
        t = .1 + p.tone * 4.4 + (dice(k, row, 7) - .5) * 3.0 + (soft(p.x, p.y, 7, 5, 5) - .5) * 2.4
        t += (1.0 if i < 2 and j == 0 else 0) - (1.5 if j == 2 or i == 3 else 0) + (dice(p.x, p.y, 4) - .5) * 1.0
        return pick(ramp, t - (1 if p.shade else 0))
    return paint


def round_arch(m, a, r, turn, z, w, h, mat, lift=.6):
    """An opening with a round head in a round wall."""
    n, g = 8, (mat, m.part())
    q = []
    for i in range(n + 1):
        t = 2 * math.pi * turn + (i / n - .5) * w / r * 1.25
        k = abs(2 * i / n - 1)
        q.append(((a[0] + (r + lift) * math.cos(t) / 1.291, a[1] + (r + lift) * math.sin(t) / 1.581), z + h - w * .5 + w * .5 * math.sqrt(max(0, 1 - k * k))))
    for (p, u), (k, v) in zip(q, q[1:]):
        m.face([(*p, z), (*k, z), (*k, v), (*p, u)], mat, 1.3, g)


def stair(m, x0, x1, y0, y1, h, n=7, mat="adobe"):
    """Steps along the left wall, up to the back."""
    d = (y1 - y0) / n
    for i in range(n):
        m.box(x0, y0 + i * d, 0, x1, y1, h * (i + 1) / n, mat, mat, mat)


def block(m, x0, y0, x1, y1, z0, z1, by=1.1, step=6.2, high=3.2, mid=True):
    """A part of a house of mud: walls that lean, soft battlements."""
    lean(m, x0, y0, x1, y1, z0, z1, by), crest(m, x0 + by, y0 + by, x1 - by, y1 - by, z1, step, high)
    m.frame_box(x0, y0, x1, y1, z1, (z0 + z1) / 2 if mid else z0 or None, z0 == 0)


def awning(m, a, b, r, z0, z1, posts, ramp="gold", seed=0):
    """A roof of straw on posts."""
    for x, y in posts:
        m.tube([(x, y, 0), (x, y, z0 + 2)], 1.3, "timber", 6, 1.7)
        m.beam((x, y, 0), (x, y, z0))
    cone(m, a, z0, r, z1, ramp, b, seed=seed)
    q = b or a
    ps = list(posts)
    for p, k in zip(ps, ps[1:] + ps[:1]):
        m.beam((*p, z0), (*k, z0))
    for x, y in ps:
        m.beam((x, y, z0), (*(a if abs(x - a[0]) + abs(y - a[1]) < abs(x - q[0]) + abs(y - q[1]) else q), z1 - 1))


def drum_house(m, a, r, z0, z1, over, top, ramp="gold", mat="adobe", seed=0):
    """A round part of mud under a cone."""
    ring_wall(m, a, r, z0, z1 + 1, mat, r1=r * .95)
    cone(m, a, z1, r + over, top, ramp, seed=seed)
    k = r * .7
    c = [(a[0] + x * k / 1.291, a[1] + y * k / 1.581) for x, y in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    for p, q in zip(c, c[1:] + c[:1]):
        m.beam((*p, z0), (*p, z1)), m.beam((*p, z1), (*q, z1)), m.beam((*p, z1), (*a, top - 1))
        if z0 == 0:
            m.beam((*p, 0), (*q, 0))
    if z0 == 0:
        m.floor.append([(*p, 0) for p in c])


def ring_pins(c, a, r, turns, zs):
    for n, z in enumerate(zs):
        for w in turns:
            w = 2 * math.pi * (w + (.018 if n % 2 else 0))
            u, v = at(c, a[0] + (r + .4) * math.cos(w) / 1.291, a[1] + (r + .4) * math.sin(w) / 1.581, z)
            if 0 <= v < c.h - 1 and 0 <= u < c.w - 1 and c.what[v, u] in ("adobe", "coat") and c.what[v, u + 1] in ("adobe", "coat"):
                c.stamp(u, v, ["oD", ".K"] if w < 4.2 else ["cK", ".K"], dict(P, o=(191, 131, 67)))


def fires(c, places):
    for x, y, z in places:
        u, v = at(c, x, y, z)
        c.stamp(u - 2, v - 4, ["..e..", ".eO..", ".OyOe", "eyYyO", ".eOe."], P, "fire")


def dome(m, x, y, z, r, mat="adobe"):
    """A round roof of mud with a point."""
    m.lathe(x, y, [(r, z), (r, z + r * .28), (r * .9, z + r * .7), (r * .57, z + r * 1.06), (r * .19, z + r * 1.24), (r * .09, z + r * 1.42), (.3, z + r * 1.64)], mat, 36)
    k = r * .7
    c = [(x + a * k / 1.291, y + b * k / 1.581) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    m.beam((*c[0], z), (x, y, z + r * 1.2), (*c[2], z)), m.beam((*c[1], z), (x, y, z + r * 1.2), (*c[3], z))


def hanks(c, a, b, n, cols, deep):
    """Hanks of dyed yarn on a pole between two points."""
    p, q = at(c, *a), at(c, *b)
    w = q[0] - p[0]
    for i in range(w + 1):
        x, y = p[0] + i, round(p[1] + (q[1] - p[1]) * i / w)
        c.stamp(x, y, ["b" if i % 6 else "D"], P)
        k, j = i * n // (w + 1), (i * n % (w + 1)) * 6 // (w + 1)
        if j < 5:
            col = cols[k % len(cols)]
            d = deep + (k * 7) % 3 - (j in (0, 4))
            for h in range(1, d):
                c.stamp(x, y + h, [col[1 if j == 2 and h % 3 else 0 if j < 2 else 2 if j > 3 else 1]], P)


def scout():
    """A tall round tower of mud with a gallery of planks under a roof of straw; at its foot a house with steps, a skull, a shield, spears."""
    m = Model()
    a = (20, 24)
    m.face(m.ring(18, 18, .05, 36, 48), "desert")
    block(m, 4, 10, 38, 34, 0, 21)
    m.lathe(*a, [(14, 21), (12.6, 26), (11.4, 40), (10.6, 58)], "adobe", 48)
    for z, r in ((38, 12.6), (24, 14.4)):            # rings of mud round the tower
        m.lathe(*a, [(r - 1.4, z - 1.2), (r, z), (r - .6, z + 1.4)], "adobe", 48, 1.1)
    for i in range(12):                              # what carries the gallery
        w = 2 * math.pi * i / 12
        m.tube([(a[0] + 10.6 * math.cos(w) / 1.291, a[1] + 10.6 * math.sin(w) / 1.581, 51), (a[0] + 16 * math.cos(w) / 1.291, a[1] + 16 * math.sin(w) / 1.581, 57)], .9, "timber", 6, 1.7)
    m.cylinder(*a, 57, 59, 16.6, "planks", "planks", None, 40, 1.2)
    ring_wall(m, a, 16.2, 59, 64, "canes")
    m.cylinder(*a, 59, 72, 9, "deep", None, None, 24)
    for i in range(8):
        w = 2 * math.pi * (i + .3) / 8
        m.tube([(a[0] + 15.6 * math.cos(w) / 1.291, a[1] + 15.6 * math.sin(w) / 1.581, 59), (a[0] + 15.6 * math.cos(w) / 1.291, a[1] + 15.6 * math.sin(w) / 1.581, 74)], 1.1, "timber", 6, 1.8)
    cone(m, a, 72, 21, 91, "gold", seed=3)
    on_round(m, a, 12, .73, 29, 3.4, 7, "black"), on_round(m, a, 11, .66, 44, 3, 6, "black"), on_round(m, a, 11, .84, 43, 3, 6, "black")
    m.on_wall(False, 10, 14, 0, 7, 14, "door"), slots(m, False, 10, (27,), 12), slots(m, True, 4, (16, 25), 12)
    horn(m, 5, 11, 0, 30), horn(m, 37, 11, 0, 30), horn(m, 5, 33, 0, 30)
    m.frame_box(11, 16, 29, 32, 58, 40, False), m.frame_box(9, 14, 31, 34, 73, 59, False), m.beam((9, 14, 73), (20, 24, 90), (31, 34, 73)), m.beam((31, 14, 73), (20, 24, 90), (9, 34, 73))
    c = Canvas(m, 96, 134, (44, 116)).paint()
    pins(c, True, 4.6, 12, 32, (18, 8), 6), pins(c, False, 10.6, 7, 36, (18,), 6)
    ring_pins(c, a, 11.6, [.5 + .055 * i for i in range(10)], (48, 34))
    mast(c, *a, 90, 10)
    c.stamp(*at(c, 16.4, 9.6, 21), SKULL, P)
    u, v = at(c, 29, 7)                              # spears and a shield at the wall
    c.stamp(u - 4, v - 15, ["H..H..H", "h..h..h", ".b.b.b.", ".b.b.b.", ".d.b.d.", ".rrrRR.", "rrYYYRq", "rYkYkRq", "rrYYYRq", "rYkYkRq", "rrYYYRq", ".rRRqq.", "..bbd..", ".b.b.d."], P)
    for x, y in ((-6, 14), (42, 4)):
        u, v = at(c, x, y)
        c.stamp(u - 4, v - 8, CACTUS, P, "bush")
    return finish(c), {}


def tailor():
    """A house of mud with a round tower, dyed cloths dry on a line from it, a robe with feathers on a stand, a basket of feathers."""
    m = Model()
    lean(m, 0, 0, 32, 26, 0, 24, 1.2), crest(m, 1.2, 1.2, 30.8, 24.8, 24)
    ring_wall(m, (24, 26), 15, 0, 42, "adobe", r1=13.4)
    m.lathe(24, 26, [(14.4, 42), (13.6, 44), (11.4, 48), (7, 51), (2.6, 53), (1.2, 56), (.3, 58)], "adobe", 36)
    m.on_wall(False, 0, 22, 0, 7, 14, "door"), m.arch(False, 0, 4, 0, 9, 14, "black")
    slots(m, True, 0, (6, 15), 13)
    for x in (1, 13):
        m.tube([(x, -7, 0), (x, -7, 14)], .9, "timber", 6, 1.8)
    m.face([(0, -8, 14), (14, -8, 14), (14, -.4, 18.4), (0, -.4, 18.4)], "sea2"), m.face([(0, -8, 11.8), (14, -8, 11.8), (14, -8, 14), (0, -8, 14)], "sea2")
    on_round(m, (24, 26), 13.7, .7, 32, 2.8, 6, "black"), on_round(m, (24, 26), 13.7, .78, 32, 2.8, 6, "black"), on_round(m, (24, 26), 13.7, .58, 32, 2.8, 6, "black")
    horn(m, 1, 1, 0, 32), horn(m, 31, 1, 0, 31), horn(m, 1, 25, 0, 32)
    m.tube([(54, 2, 0), (54, 2, 22)], 1.2, "timber", 6, 1.8)
    m.frame_box(0, 0, 32, 26, 24, 12), m.frame_box(13, 16, 35, 36, 42, 24, False)
    c = Canvas(m, 104, 92, (36, 78)).paint()
    pins(c, True, 1, 4, 24, (21, 9.5), 6), pins(c, False, 1, 5, 28, (21, 9.5), 6)
    a, b = at(c, 32, 1, 26), at(c, 54, 2, 21)        # the line and what hangs on it
    n = b[0] - a[0]
    for i in range(1, n):
        x, y = a[0] + i, round(a[1] + (b[1] - a[1]) * i / n + 2.4 * math.sin(math.pi * i / n))
        c.stamp(x, y, ["K"], P)
        for lo, hi, col, deep in ((2, 8, "rRq", 12), (9, 14, "yYZ", 9), (15, 21, "zxX", 11)):
            if lo <= i < hi:
                for j in range(1, deep + (i % 3 == 0)):
                    c.stamp(x, y + j, [col[0 if (i - lo) % 4 == 1 else 2 if (i - lo) % 4 == 3 or j == deep - 1 else 1]], P)
    u, v = at(c, 40, -8)                             # the robe
    c.stamp(u - 5, v - 16, ["....lz....", "...lyrz...", "....pP....", "..rrYYRq..", ".rRYYYYRq.", ".rrRRRRqq.", "..rRRRRq..", "..yYYYYZ..", "..rRRRRq..", "..rRRRRq..", ".rrRRRRqq.", ".rRRRRRqq.", ".yYyYyYZZ.", "....dD....", "...dDKK..."], P)
    u, v = at(c, 9, -6)
    c.stamp(u - 4, v - 8, ["..z..l.", ".zx.rlL", ".xyzrRL", "bababdD", "abababD", ".babdD."], P)
    grass(c, (at(c, -3, 14), at(c, 26, -8), at(c, 58, -3)))
    return finish(c), {}


def fortification():
    """The largest: a wall with soft battlements and four towers with spires round a stepped keep, a gate between two horns, skulls."""
    m = Model()
    m.face(m.ring(28, 22, .05, 64, 60), "desert")

    def tower(x, y, w, z, h):
        lean(m, x, y, x + w, y + w * .92, 0, z, 1.0), crest(m, x + .6, y + .6, x + w - .6, y + w * .92 - .6, z, 5, 3)
        spire(m, x + w / 2, y + w * .46, z, w * .52, h)
        m.on_wall(True, x, y + w * .3, z - 11, 2.4, 6, "black"), m.on_wall(False, y, x + w * .4, z - 11, 2.8, 6, "black")
    lean(m, 0, 0, 56, 42, 0, 20, 1.0), crest(m, 1, 1, 55, 41, 20)
    lean(m, 14, 14, 46, 38, 20, 38, 1.0), crest(m, 15, 15, 45, 37, 38)
    lean(m, 21, 19, 39, 35, 38, 58, 1.0), crest(m, 22, 20, 38, 34, 58, 5.4, 3)
    spire(m, 30, 27, 58, 8, 17)
    slots(m, False, 14, (18, 30), 27), slots(m, True, 14, (17, 26), 27)
    slots(m, False, 19, (25,), 47), slots(m, True, 19, (24,), 47)
    tower(-6, -5, 15, 34, 15), tower(47, -4, 15, 34, 15), tower(-6, 33, 15, 35, 15)
    m.box(19, -5, 0, 37, 0, 26, "adobe", "adobe", "adobe"), crest(m, 19, -5, 37, 0, 26, 6, 3.2, False)
    m.arch(False, -5, 22, 0, 12, 18, "webgate", .4, 1.6)
    horn(m, 18.6, -5.6, 0, 35, 3), horn(m, 37.6, -5.6, 0, 35, 3)
    m.frame_box(-6, -5, 62, 42, 20, 10), m.frame_box(14, 14, 46, 38, 38, 20, False), m.frame_box(21, 19, 39, 35, 58, 38, False)
    c = Canvas(m, 148, 138, (64, 112)).paint()
    for x, y, w, z in ((-6, -5, 15, 34), (47, -4, 15, 34), (-6, 33, 15, 35)):
        zs = [z - 3 - 7.5 * k for k in range(4)]
        pins(c, True, x + .5, y + 2, y + w - 3, zs, 5.4), pins(c, False, y + .5, x + 2, x + w - 2, zs, 5.4)
    pins(c, True, .6, 12, 32, (16, 7), 6.4), pins(c, False, .6, 11, 46, (16, 7), 6.4)
    pins(c, True, 14.6, 16, 36, (35,), 6), pins(c, False, 14.6, 16, 44, (35, 24), 6), pins(c, True, 21.6, 21, 34, (55, 45), 5.4), pins(c, False, 19.6, 23, 38, (55, 45), 5.4)
    for x, y, z in ((20, -5.4, 24), (34, -5.4, 24)):
        c.stamp(*at(c, x, y, z), SKULL, P)
    mast(c, 30, 27, 70, 16)
    for x, y in ((-14, 10), (8, -12), (58, -14)):
        u, v = at(c, x, y)
        c.stamp(u - 4, v - 8, CACTUS, P, "bush")
    return finish(c), {}


def on_round(m, a, r, turn, z, w, h, mat, b=None, lift=.5):
    """A door or a window that follows a round wall; `turn`: where, .75 looks to the right front, .5 to the left."""
    n, g = 6, (mat, m.part())
    q = b if b and (b[0] - a[0]) * math.cos(2 * math.pi * turn) + (b[1] - a[1]) * math.sin(2 * math.pi * turn) > 0 else a
    row = []
    for i in range(n + 1):
        t = 2 * math.pi * turn + (i / n - .5) * w / r * 1.25
        row.append((q[0] + (r + lift) * math.cos(t) / 1.291, q[1] + (r + lift) * math.sin(t) / 1.581))
    for p, k in zip(row, row[1:]):
        m.face([(*p, z), (*k, z), (*k, z + h), (*p, z + h)], mat, 1.3, g)


def charcoal():
    """Two ovens of mud like beehives, black with soot at the top and red in their mouths; a house, logs under a roof of straw, coal in a bin."""
    m = Model()
    block(m, 22, 18, 54, 40, 0, 24)
    horn(m, 23, 19, 0, 32), horn(m, 53, 19, 0, 32)
    m.on_wall(False, 18, 26, 0, 7, 13.6, "door"), slots(m, False, 18, (38, 46), 14), slots(m, True, 22, (30,), 14)
    for x, y, r, h in ((4, 34, 14, 27), (4, 9, 16, 30)):
        m.lathe(x, y, [(r, 0), (r, h * .2), (r * .92, h * .46), (r * .68, h * .72), (r * .36, h * .88), (r * .27, h * .95), (r * .32, h)], "sooty", 40, 1.0, "soot")
        m.frame_box(x - r * .6, y - r * .5, x + r * .6, y + r * .5, h * .7, h * .35)
    m.arch(True, 4 - 12.2, 4, 0, 9, 11, "dark", .5, 1.4), m.arch(False, 9 - 10, .6, 0, 9, 11, "dark", .5, 1.4)
    awning(m, (45, 5), None, 18, 14, 28, ((36, -3), (54, -3), (54, 13), (36, 13)), "tan", 4)
    for row, xs in enumerate(((38.6, 43.4, 48.2, 53), (41, 45.8, 50.6), (43.4, 48.2))):
        for k in xs:
            m.log((k, -3, 2.2 + row * 3.8), (k, 12, 2.2 + row * 3.8), 2.5)
    m.box(14, -12, 0, 30, -11, 3.4, "adobe"), m.box(14, -12, 0, 15.4, -1, 3.4, "adobe"), m.box(29, -12, 0, 30.4, -1, 3.4, "adobe")
    m.lathe(22, -5, [(9, 0), (7, 4.6), (1.6, 8)], "coal", 24)
    c = Canvas(m, 122, 90, (50, 74)).paint()
    pins(c, True, 22.6, 21, 38, (21, 9), 6), pins(c, False, 18.6, 24, 52, (21,), 6)
    fires(c, ((-7.6, 8, 2), (5, -1, 2)))
    grass(c, (at(c, -4, -8), at(c, 34, -12), at(c, 60, 0)))
    return finish(c), dict(smoke=tuple(at(c, 4, 9, 31)))


def pot(m, x, y, r=2.6, h=4.6, mat="pot", what="mudrow"):
    m.lathe(x, y, [(r * .7, 0), (r, h * .5), (r * .86, h)], mat, 16, 1.3), m.face(m.ring(x, y, h + .1, r * .8, 14), what, 1.3)


SAPLINGS = [["..l..", ".lLM.", "lLLMM", ".LMM.", "..D..", "..D.."], [".l.l.", "lLlLM", ".LLM.", "lLLMM", "..DM.", "..D.."], ["..r..", ".lrL.", "lLLMM", "rLrM.", ".LMM.", "..D.."]]


def gardening():
    """A house of mud with a tower, leaves climb over it; at its side a roof of canes for shade, before it beds with young trees, a jar."""
    m = Model()
    block(m, 14, 14, 48, 38, 0, 24)
    block(m, 33, 21, 47, 36, 24, 40, .8, 5.2, 3)
    horn(m, 15, 15, 0, 32), horn(m, 47, 15, 0, 32)
    m.on_wall(False, 14, 34, 0, 7, 14, "door"), m.arch(False, 14, 18, 0, 10, 14, "black")
    slots(m, False, 21, (38,), 30), slots(m, True, 14, (18, 29), 13)
    for y in (12, 24, 36):
        m.tube([(-9, y, 0), (-9, y, 16)], 1, "timber", 6, 1.8)
    m.face([(-11, 10, 16), (14, 10, 20), (14, 38, 20), (-11, 38, 16)], "lattice2")
    m.box(-7, 14, 0, 7, 36, 4, "adobe", "adobe", "mudrow")
    m.box(10, -6, 0, 30, 4, 4.4, "adobe", "adobe", "mudrow"), m.box(44, 0, 0, 62, 9, 4.4, "adobe", "adobe", "mudrow")
    m.lathe(38, 1, [(2.8, 0), (4.8, 3.6), (4.6, 6.4), (2, 8.6), (1.9, 10), (2.9, 11.4)], "pot", 24, 1.1), m.face(m.ring(38, 1, 11.4, 2.2, 12), "black")
    c = Canvas(m, 122, 90, (52, 74)).paint()
    pins(c, True, 14.6, 16, 36, (21, 9), 6), pins(c, False, 14.6, 17, 46, (21,), 6), pins(c, False, 21.6, 35, 46, (37,), 5), pins(c, True, 33.6, 23, 35, (37, 29), 5)
    for i, (x, y) in enumerate(((13, -1), (20, -1), (27, -1), (47, 4.6), (53, 4.6), (59, 4.6), (-3, 16), (3, 16))):
        u, v = at(c, x, y, 4.4)
        c.stamp(u - 2, v - 9, SAPLINGS[i % 3], P, "bush"), c.stamp(u, v - 3, ["D", "K"], P)
    leaves(c, *at(c, 24, 14, 25), 9, 3, 4), leaves(c, *at(c, 16, 14, 20), 3, 6, 9), leaves(c, *at(c, 45, 14, 21), 4, 6, 12), leaves(c, *at(c, 34, 21, 27), 5, 3, 7)
    grass(c, (at(c, 4, -8), at(c, 36, -8), at(c, 64, -2)))
    return finish(c), {}


def man_of_straw(c, x, y, z=0):
    u, v = at(c, x, y, z)
    c.stamp(u - 4, v - 14, ["...aY....", "...YZ....", "...Zd....", "aYYyYYYZd", ".d.YYZ.d.", "...rRq...", "...YYZ...", "...YZd...", "...ZYd...", "....D....", "....D....", "....D....", "...KDK..."], P)


GONG = [".D.......D.", ".bdddddddD.", ".b..k.k..D.", ".b.yYYYZ.D.", ".byYYYYZZD.", ".bYYyyYZZD.", ".bYYyYZZeD.", ".bYYYZZeeD.", ".b.ZZZee.D.", ".b.......D.", ".b.......D.", ".b.......D.", "Kd......KDK"]


def skullpole(c, x, y, high=18):
    u, v = at(c, x, y)
    c.stamp(u, v - high, ["bD"] * high, P), c.stamp(u - 2, v - high - 3, SKULL, P)


def training():
    """A ring of sand in a wall of mud with lumps, a gate between horns with skulls; at the back a tower and a round hall under straw;
    in the ring men of straw, a target and a gong."""
    m = Model()
    x, y, r = 18, 4, 38
    m.face(m.ring(x, y, .05, r + 5, 60), "desert"), m.face(m.ring(x, y, .1, r - 2, 50), "sand")
    block(m, 2, 30, 22, 46, 0, 40)
    spire(m, 12, 38, 40, 6, 12)
    slots(m, False, 30, (10,), 29), slots(m, True, 2, (36,), 29), slots(m, False, 30, (10,), 16)
    drum_house(m, (44, 34), 17, 0, 24, 5.6, 46, "gold", seed=7)
    on_round(m, (44, 34), 16.6, .73, 0, 8, 15, "hatch"), on_round(m, (44, 34), 16.4, .62, 10, 3, 6, "black"), on_round(m, (44, 34), 16.4, .84, 10, 3, 6, "black")
    n = 72
    point = lambda t, q, z: (x + q * math.cos(t) / 1.291, y + q * math.sin(t) / 1.581, z)
    for i in range(n):
        t, a, b = i / n, 2 * math.pi * i / n, 2 * math.pi * (i + 1) / n
        if .13 < t < .3 or .76 < t < .84:
            continue
        h = 9
        m.face([point(a, r, 0), point(b, r, 0), point(b, r - .8, h), point(a, r - .8, h)], "adobe", 1.0, ("round", "ring"))
        m.face([point(a, r - 4, 0), point(b, r - 4, 0), point(b, r - 3.6, h), point(a, r - 3.6, h)], "adobe", 1.0, ("round", "in"))
        m.face([point(a, r - .8, h), point(b, r - .8, h), point(b, r - 3.6, h), point(a, r - 3.6, h)], "adobe", 1.0, ("round", "top"))
        if i % 3 == 1:
            m.lathe(*point((a + b) / 2, r - 2.2, 0)[:2], [(2.5, h - 1), (2.3, h + 1.4), (1.2, h + 2.8), (.2, h + 3.2)], "adobe", 12, 1.05)
    for i in range(8):                               # the gate between two horns
        a, b = (2 * math.pi * (.768 + (i + k) * .008) for k in (0, 1))
        m.face([point(a, r - 1, 0), point(b, r - 1, 0), point(b, r - 1, 12), point(a, r - 1, 12)], "greydoor", 1.3, ("gate", "gate"))
    for t in (.755, .845):
        horn(m, *point(2 * math.pi * t, r - 2, 0)[:2], 0, 20, 3.2)
    for t in range(8):
        a, b = (2 * math.pi * (t + k) / 8 for k in (0, 1))
        m.beam(point(a, r, 0), point(b, r, 0)), m.beam(point(a, r, 0), point(a, r, 9)), m.beam(point(a, r, 9), point(b, r, 9))
    c = Canvas(m, 134, 116, (56, 88)).paint()
    pins(c, True, 2.6, 32, 45, (36, 26, 16), 5.6), pins(c, False, 30.6, 5, 21, (36, 26, 14), 5.6)
    ring_pins(c, (x, y), r, [.36 + .034 * k for k in range(12)] + [.87, .9, .93], (6,))
    man_of_straw(c, 2, 14), man_of_straw(c, 11, 0)
    u, v = at(c, 25, 14)
    c.stamp(u - 5, v - 13, GONG, P)
    u, v = at(c, 37, 0)                              # a target
    c.stamp(u - 4, v - 11, ["..WWWU..", ".WrrrRU.", "WrWWUrRU", "WrWyYUrU", "WrWYYUrU", "UrRUUrRU", ".UrrRRU.", "..UUUU..", ".b....D.", ".b....D."], P)
    for t in (.755, .845):
        u, v = at(c, *point(2 * math.pi * t, r - 1.6, 13))
        c.stamp(u - 2, v - 2, SKULL, P)
    return finish(c), {}


def gathering():
    """A round hall of mud with arches all round on a terrace with steps, two roofs of straw one above the other; carved poles at its gate."""
    m = Model()
    a, r = (20, 16), 27
    m.lathe(*a, [(r + 8, 0), (r + 7.4, 5)], "adobe", 60, 1.0, "adobe")
    for i, h in enumerate((5, 3.4, 1.8)):
        m.box(13, -9 - i * 2.4, 0, 29, 2, h, "adobe", "adobe", "adobe")
    ring_wall(m, a, r - 1, 5, 25, "adobe", r1=r - 2.4)
    for t in (.44, .51, .58, .65, .835, .905, .975):
        round_arch(m, a, r - 1, t, 5, 8, 13, "black")
    round_arch(m, a, r - 1, .742, 5, 11, 15.4, "black"), on_round(m, a, r - 1, .75, 5, 6.6, 12, "greydoor", lift=1.2)
    cone(m, a, 24, r + 6.5, 44, "gold", belly=.8, seed=9)
    ring_wall(m, a, 10, 38, 48, "canes")
    cone(m, a, 47, 16, 63, "gold", seed=2)
    m.cylinder(-3, 6, 5, 12, 4, "blood", "white", None, 18, 1.3), m.cylinder(42, 7, 5, 11, 3.6, "blood", "white", None, 18, 1.3)
    k = [(a[0] + 21 * math.cos(w) / 1.291, a[1] + 21 * math.sin(w) / 1.581) for w in [math.pi * (i + .5) / 4 for i in range(8)]]
    for p, q in zip(k, k[1:] + k[:1]):
        m.beam((*p, 0), (*q, 0)), m.beam((*p, 0), (*p, 24)), m.beam((*p, 24), (*q, 24)), m.beam((*p, 24), (*a, 46))
    m.floor.append([(*p, 0) for p in k])
    c = Canvas(m, 104, 116, (50, 96)).paint()
    ring_pins(c, a, r - 2, [.42 + .035 * i for i in range(17)], (22,)), ring_pins(c, a, r + 8, [.45 + .03 * i for i in range(18)], (3,))
    pole = ["r.YyZ.q", "rrYYZqq", ".rYYZq.", "..WWU..", ".WkWkU.", ".WWWUU.", "..kWk..", ".rrRRq.", ".rYrYq.", ".rrRRq.", "..kkq..", ".xxXXX.", ".xyxyX.", ".xxXXX.", "..WkW..", ".bccDD.", ".bkckD.", ".bccDD.", "..dDK..", ".KdDKK."]
    for x, y in ((9, -11), (32, -10)):
        u, v = at(c, x, y)
        c.stamp(u - 3, v - 19, pole, P)
    mast(c, *a, 62, 8)
    grass(c, (at(c, 0, -16), at(c, 48, -8)))
    return finish(c), {}


def ropeweaver():
    """A hall of mud with a dome and arches, a round part under straw; in the arches ropes run from a wheel to a post, above them hanks of
    dyed yarn hang on a pole."""
    m = Model()
    block(m, -8, 16, 42, 40, 0, 22)
    dome(m, 9, 28, 22, 13.4)
    for k in (-5, 6.4, 17.8, 29.2):
        m.arch(False, 16, k, 0, 8.6, 14, "black")
    slots(m, True, -8, (20, 31), 12)
    drum_house(m, (46, 28), 15, 0, 34, 5.6, 54, "gold", seed=5)
    on_round(m, (46, 28), 14.6, .79, 0, 7.6, 14, "door"), on_round(m, (46, 28), 14.4, .74, 23, 5, 7, "black"), on_round(m, (46, 28), 14.4, .88, 15, 3, 6, "black")
    horn(m, -7, 17, 0, 31), horn(m, -7, 39, 0, 31)
    for i in range(3):
        m.tube([(-12, 3 + i * 4, 6 + i * 1.2), (38, 3 + i * 4, 6 + i * 1.2)], .6, "rope", 6, 2.0)
    for y in (2, 12):
        m.tube([(38, y, 0), (38, y, 11)], 1.3, "timber", 6, 1.8)
    m.tube([(38, 1, 9), (38, 13, 9)], 1.1, "timber", 6, 1.8)
    c = Canvas(m, 122, 102, (54, 84)).paint()
    pins(c, True, -7.4, 19, 38, (19, 8), 6), ring_pins(c, (46, 28), 14.6, [.56 + .045 * i for i in range(10)], (31, 12))
    hanks(c, (-4, 15, 21), (38, 15, 21), 7, ("rRq", "yYZ", "zxX", "yYZ", "rRq", "wUT", "zxX"), 9)
    u, v = at(c, -13, 6, 8)
    c.stamp(u - 5, v - 7, ["...bccD...", ".bb.d.DD..", ".b..d..D..", "b...d...D.", "bccdKdccD.", "c...d...D.", ".c..d..D..", ".cc.d.DD..", "...cDDK...", "...bD.D...", "...b..D...", "..bD...D..", "..K....K.."], P)
    coil = [".yYYZ.", "yY..Ze", "YZddZe", "ZYYZee", ".Zeee."]
    for x, y in ((46, 4), (52, 6)):
        u, v = at(c, x, y)
        c.stamp(u - 3, v - 4, coil, P)
    grass(c, (at(c, -16, 0), at(c, 20, -4), at(c, 62, 6)))
    return finish(c), {}


def market():
    """A hall with three arches and a dome, before it carpets and two stalls with cloths, baskets of fruit, jars."""
    m = Model()
    m.face([(-8, -14, .05), (62, -14, .05), (62, 22, .05), (-8, 30, .05)], "yard")
    lean(m, 8, 14, 56, 36, 0, 24, 1.0), crest(m, 9, 15, 55, 35, 24)
    for k in (13, 25, 37):
        m.arch(False, 14, k, 0, 9, 15.4, "black")
    m.on_wall(False, 14, 48.4, 0, 6, 13, "door")
    m.lathe(34, 25, [(14, 24), (14, 28), (12.6, 34), (8, 39), (2.6, 41.4), (1.2, 44), (.3, 47)], "adobe", 36)
    slots(m, True, 8, (20, 29), 13)
    horn(m, 9, 15, 0, 33), horn(m, 55, 15, 0, 32)

    def stall(x0, y0, x1, y1, stuff, high=15):
        m.box(x0, y0, 0, x1, y1, 5.6, "canes", "canes", "planks")
        for x, y in ((x0, y0), (x1, y0), (x0, y1), (x1, y1)):
            m.tube([(x, y, 5), (x, y, high)], .9, "timber", 6, 1.8)
        x, y = (x0 + x1) / 2, (y0 + y1) / 2
        q = [(x0 - 2.4, y0 - 2.4, high - 2), (x1 + 2.4, y0 - 2.4, high - 2), (x1 + 2.4, y1 + 2.4, high - 2), (x0 - 2.4, y1 + 2.4, high - 2)]
        for i in range(4):
            m.face([q[i], q[(i + 1) % 4], (x, y, high + 7)], stuff)
    stall(-8, 8, 6, 18, "blood"), stall(17, -10, 33, 0, "sea2")
    m.face([(-4, -12, .3), (9, -12, .3), (9, 1, .3), (-4, 1, .3)], "carpet")
    m.lathe(45, -4, [(2.6, 0), (4.6, 3.4), (4.2, 6), (1.8, 8), (2.3, 9)], "pot", 20, 1.1), m.lathe(52, -1, [(2, 0), (3.6, 2.6), (3.2, 4.6), (1.4, 6), (1.8, 7)], "pot", 18, 1.1)
    m.frame_box(8, 14, 56, 36, 24, 12), m.beam((22, 15, 24), (34, 25, 40), (46, 35, 24)), m.beam((22, 35, 24), (34, 25, 40), (46, 15, 24))
    c = Canvas(m, 126, 94, (58, 74)).paint()
    pins(c, True, 9, 17, 34, (20, 8), 6), pins(c, False, 15, 12, 54, (21,), 6)
    for x, y, rows in ((-7, 8, [".rR.oO.lL.", "rRqOoelLMK"]), (18, -10, [".yY.PE.wU..r", "yYZPEKwUTrRq"])):
        for i in range(len(rows[1])):
            u, v = at(c, x + 1 + i * 1.12, y, 5.6)
            c.stamp(u, v - 2, [rows[0][i], rows[1][i]], P)
    for x, y, rows in ((0, -4, ["..oOo..", ".OoeOe.", "abababD", ".babdD."]), (5, -9, ["..lLl..", ".LlMLM.", "abababD", ".babdD."]), (12, -13, ["...rR..", ".rRrqR.", "abababD", ".babdD."])):
        u, v = at(c, x, y)
        c.stamp(u - 3, v - 4, rows, P)
    ivy(c, *at(c, 8, 35), 4, 6, 3, 6)
    return finish(c), {}


def carpet(p):
    """A carpet on the ground: a border, stripes and lozenges."""
    e = min(p.left, p.right, p.up * 2, p.down * 2)
    if e < 1:
        return (207, 175, 75) if (p.x + p.y) % 2 else (147, 87, 31)
    if e < 3:
        return (91, 15, 7)
    return [(171, 79, 67), (131, 39, 31), (207, 175, 75), (0, 71, 147)][((p.x + p.y * 2) // 3 + (p.x - p.y * 2) // 3) % 4]


def initiation():
    """A round hall of mud; its front is a great painted mask with horns and the door is its mouth; torches, drums, skulls on poles."""
    m = Model()
    m.face(m.ring(22, 12, .05, 43, 50), "desert")
    ring_wall(m, (24, 25), 24, 0, 24, "adobe", r1=22.4)
    m.lathe(24, 25, [(23, 24), (22.4, 26), (18.6, 30.4), (12, 34), (5, 36), (2, 39), (.4, 43)], "adobe", 48)
    for i in range(12):                              # lumps round the edge
        w = 2 * math.pi * i / 12
        m.lathe(24 + 22 * math.cos(w) / 1.291, 25 + 22 * math.sin(w) / 1.581, [(2.6, 23), (2.4, 27), (1.4, 29.4), (.3, 30.6)], "adobe", 12, 1.1)
    y = -4
    m.box(18, -3, 0, 37, 12, 22, "adobe", "adobe", "adobe")
    MASK[:] = [27, 0, 17, 39]
    oval = [(27 + 17 * (1 - abs(2 * k / 30 - 1) ** 3.4) * s, 39 * k / 30) for s, ks in ((-1, range(0, 31)), (1, range(30, -1, -1))) for k in ks]
    m.face([(a, y, b) for a, b in oval], "mask", 1.1, ("mask", 1))
    m.face([(a, y + 1.6, b) for a, b in oval], "deep", 1.0, ("mask", 2))
    m.on_wall(False, y, 23, 0, 8, 13, "greydoor", .5, 1.6)
    for q in (-1, 1):
        m.tube([(27 + 9 * q, y + 1, 36), (27 + 16 * q, y + 1, 41), (27 + 18 * q, y + 1, 48), (27 + 13 * q, y + 1, 54)], 2.8, "ebony", 12, 1.4, .5)
    m.cylinder(51, 0, 0, 8, 4.4, "blood", "white", None, 18, 1.3), m.cylinder(58, 5, 0, 6, 3.6, "blood", "white", None, 18, 1.3)
    m.frame_box(6, 8, 43, 37, 25, 12), m.beam((6, 8, 25), (24, 22, 40), (43, 37, 25)), m.beam((43, 8, 25), (24, 22, 40), (6, 37, 25)), m.beam((12, 1, 0), (12, 1, 36), (42, 1, 36), (42, 1, 0))
    c = Canvas(m, 116, 98, (48, 82)).paint()
    for x, y in ((3, -5), (47, -10)):                # torches
        u, v = at(c, x, y)
        c.stamp(u - 3, v - 23, FLAME, P, "fire"), c.stamp(u - 1, v - 17, ["gGn", ".g.", ".b.", ".b.", ".D.", ".b.", ".b.", ".D.", ".b.", ".b.", ".D.", ".b.", ".b.", ".D.", ".b.", ".K."], P)
    skullpole(c, -10, 7, 14)
    for w in (.45, .52, .59):
        w *= 2 * math.pi
        for z in (20, 11):
            u, v = at(c, 24 + 24 * math.cos(w) / 1.291, 25 + 24 * math.sin(w) / 1.581, z)
            c.stamp(u, v, ["oD", ".K"], dict(P, o=(191, 131, 67)))
    grass(c, (at(c, -10, 12), at(c, 30, -16)))
    return finish(c), {}


COCOA = ["...lLlL....", ".lLlLLMLM..", "lLLoLMLLMM.", "LlLOMlLMrMM", ".LMLLLrLMM.", "lLoLMLqMMm.", ".MOMMLMmm..", "...mDKm....", "....dK.....", "....dK.....", "....dK.....", "...dDKK...."]


def cocoafarm():
    """A house of mud with steps to its flat roof, there the beans dry; a round tower under straw; trees with red and yellow pods in a bed."""
    m = Model()
    lean(m, 2, 12, 36, 40, 0, 21, 1.1), m.frame_box(2, 12, 36, 40, 21, 10)
    for q in ((3, 13, 35, 14.6), (3, 13, 4.6, 39), (3, 37.4, 35, 39)):        # an edge round the roof, the beans in it
        m.box(q[0], q[1], 21, q[2], q[3], 23.4, "adobe", "adobe", "adobe")
    m.face([(4.6, 14.6, 21.3), (35, 14.6, 21.3), (35, 37.4, 21.3), (4.6, 37.4, 21.3)], "beans")
    stair(m, -6, 2, 14, 38, 21, 8)
    drum_house(m, (42, 28), 15, 0, 34, 5.6, 54, "gold", seed=3)
    on_round(m, (42, 28), 14.4, .73, 23, 6, 9, "black"), on_round(m, (42, 28), 14.4, .84, 12, 3, 6, "black")
    m.on_wall(False, 12, 25, 0, 7, 14, "door"), m.arch(False, 12, 5, 0, 10, 14, "black"), slots(m, False, 12, (17.6,), 12, w=1.7)
    horn(m, 3, 13, 0, 31), horn(m, 35, 13, 0, 30)
    m.box(39, 1, 0, 60, 11, 4.4, "adobe", "adobe", "mudrow")
    m.box(-4, -7, 0, 21, 2, 4.4, "adobe", "adobe", "mudrow")
    c = Canvas(m, 118, 104, (54, 86)).paint()
    pins(c, True, 2.6, 14, 38, (18, 8), 6), pins(c, False, 12.6, 5, 34, (18.6,), 6), ring_pins(c, (42, 28), 14.6, [.56 + .045 * i for i in range(10)], (31, 21, 10))
    for x, y in ((-1, -3), (8, -3), (17, -3), (44, 5), (53, 5)):
        u, v = at(c, x, y, 4)
        c.stamp(u - 5, v - 11, COCOA if x % 2 else [q[::-1] for q in COCOA], P, "bush")
    u, v = at(c, 30, 4)
    c.stamp(u - 4, v - 6, ["..oOr..", ".OorRqO", "abababD", "bababdD", ".babdK."], P)
    u, v = at(c, 22, 16, 21)                         # a rake among the beans
    c.stamp(u, v - 9, ["......bD", ".....bD.", "....bD..", "K..bD...", "KKbD....", ".KK.....", "..KK...."], P)
    grass(c, (at(c, 28, -8), at(c, -12, 10), at(c, 62, -6)))
    return finish(c), {}


CASSAVA = [["l..l..l", ".lLlLM.", "lLLLMMl", "..LDM..", ".l.D.M.", "...D..."], [".l..l..", "l.lL..M", ".LLLMM.", "lM.DLM.", "...D.m.", "...D..."]]


def cassava():
    """Three granaries of mud on stone feet, each under a hat of straw, and a dwelling; before them cassava grows inside a low wall of mud."""
    m = Model()

    def granary(x, y, w, z, ramp, top, seed):
        for a, b in ((x + 1, y + 1), (x + w - 3, y + 1), (x + 1, y + w - 3)):
            m.box(a, b, 0, a + 2.6, b + 2.6, 4, "stones")
        m.box(x - .8, y - .8, 3.6, x + w + .8, y + w + .8, 5.4, "timber", "timber", "timber")
        lean(m, x, y, x + w, y + w, 5.4, z, 1.0), m.frame_box(x, y, x + w, y + w, z, 5)
        cone(m, (x + w / 2, y + w / 2), z - 1, w * .98, z + top, ramp, belly=.95, seed=seed)
        m.beam((x, y, z), (x + w / 2, y + w / 2, z + top - 2), (x + w, y + w, z)), m.beam((x + w, y, z), (x + w / 2, y + w / 2, z + top - 2), (x, y + w, z))
        m.on_wall(False, y, x + w * .3, z - 14, 5, 7, "hatch")
    granary(-8, 32, 14, 26, "tan", 16, 3), granary(10, 24, 16, 32, "gold", 18, 6)
    block(m, 32, 16, 58, 38, 0, 22)
    m.on_wall(False, 16, 36, 0, 7, 14, "door"), slots(m, False, 16, (48,), 12), slots(m, True, 32, (18,), 12)
    horn(m, 33, 17, 0, 31), horn(m, 57, 17, 0, 31)
    drum_house(m, (48, 30), 9, 22, 30, 4.6, 42, "tan", seed=8)
    for q in ((-16, -8, 32, -6), (-16, -8, -14.4, 26), (30.4, -8, 32, 6)):
        m.box(q[0], q[1], 0, q[2], q[3], 4.4, "adobe", "adobe", "adobe")
    m.face([(-14, -6, .1), (30, -6, .1), (30, 24, .1), (-14, 24, .1)], "mudrow")
    c = Canvas(m, 126, 98, (58, 78)).paint()
    for x, y, w, z in ((-8, 32, 14, 26), (10, 24, 16, 32)):
        pins(c, True, x + .5, y + 2, y + w - 1, (z - 5, z - 13), 5), pins(c, False, y + .5, x + 2, x + w - 1, (z - 4, z - 17), 5)
    pins(c, True, 32.6, 18, 37, (19, 8), 6), pins(c, False, 16.6, 34, 56, (19,), 6)
    for y in (20, 11, 2):
        for i in range(6):
            u, v = at(c, 26 - i * 7.4, y)
            c.stamp(u - 3, v - 6 - (i % 2), CASSAVA[(i + y) % 2], P, "bush")
    u, v = at(c, 42, 6)
    c.stamp(u - 4, v - 7, ["..p.P..", ".pPpPE.", "pPEpPPE", "abababD", "bababdD", ".babdK."], P)
    u, v = at(c, 53, 15)                             # a hoe at the wall
    c.stamp(u, v - 12, ["hG.", "GbD", ".b.", ".b.", ".D.", ".b.", ".b.", ".D.", ".b.", ".D."], P)
    grass(c, (at(c, 38, -6), at(c, -20, 4), at(c, 60, 6)))
    return finish(c), {}


FISH = [["h", "H", "h", "g", "h"], ["r", "R", "r", "R", "q"], ["H", "h", "H", "g", "G"], ["R", "r", "R", "q", "."]]


def smokery():
    """An oven of mud like a beehive with a fire in its mouth, racks full of fish and meat, a house with a flat roof on which more dries."""
    m = Model()
    lean(m, 20, 10, 54, 34, 0, 23, 1.2), crest(m, 21.2, 11.2, 52.8, 32.8, 23)
    m.on_wall(False, 10, 34, 0, 7, 13.6, "door"), slots(m, False, 10, (45,), 12), slots(m, True, 20, (24,), 13)
    horn(m, 21, 11, 0, 31), horn(m, 53, 11, 0, 30)
    m.lathe(6, 16, [(16, 0), (16, 6), (14.6, 14), (10.6, 21), (5.6, 25), (4, 28), (4.6, 30)], "adobe", 40, 1.0, "soot")
    m.arch(True, 6 - 12.3, 11, 0, 9, 11, "dark", .4, 1.4), m.arch(False, 16 - 10.1, 3, 0, 9, 11, "dark", .4, 1.4)
    for x0, y0, x1 in ((16, -7, 40),):
        for k in (x0, x1):
            m.tube([(k, y0 - 3, 0), (k, y0, 15)], .9, "timber", 5, 1.8), m.tube([(k, y0 + 3, 0), (k, y0, 15)], .9, "timber", 5, 1.8)
        m.tube([(x0 - 1, y0, 14.6), (x1 + 1, y0, 14.6)], .8, "timber", 5, 1.8), m.tube([(x0, y0 - 1.4, 7.6), (x1, y0 - 1.4, 7.6)], .7, "oldtimber", 5, 1.7)
    m.frame_box(20, 10, 54, 34, 23, 11), m.frame_box(-4, 8, 16, 25, 22, 10)
    c = Canvas(m, 114, 84, (42, 72)).paint()
    pins(c, True, 21, 13, 32, (20, 8), 6), pins(c, False, 11, 24, 52, (20, 8), 6)
    for i in range(12):
        for z, y in ((14, -7), (7, -8.4)):
            u, v = at(c, 17 + i * 1.95, y, z)
            c.stamp(u, v, [q for q in FISH[(i * 3 + z) % 4] if q != "."], P)
    for i in range(7):                               # on the roof
        u, v = at(c, 28 + i * 3.4, 22, 25)
        c.stamp(u - 1, v - 1, [["hHg"], ["rRq"]][i % 2], P)
    for x, y, z in ((-7, 14.6, 2), (7.6, 5.6, 2)):
        u, v = at(c, x, y, z)
        c.stamp(u - 2, v - 4, ["..e..", ".eO..", ".OyOe", "eyYyO", ".eOe."], P, "fire")
    u, v = at(c, 48, -4)
    c.stamp(u - 4, v - 6, ["..hHg..", ".HhgHhG", "abababD", "bababdD", ".babdK."], P)
    grass(c, (at(c, 8, -10), at(c, 58, 0)))
    return finish(c), dict(smoke=tuple(at(c, 6, 16, 32)))


def lianacutter():
    """A stepped house of mud with a round part under straw, overgrown with lianas that hang from its battlements; cut ones hang in coils on
    the wall and lie before the arch, a knife with a curved blade beside the door."""
    m = Model()
    block(m, 0, 14, 42, 38, 0, 25)
    block(m, 3, 21, 22, 37, 25, 43, .9, 5.4, 3), spire(m, 12.5, 29, 43, 6.4, 11)
    slots(m, False, 21, (9,), 32), slots(m, True, 3, (28,), 32)
    drum_house(m, (42, 30), 13, 0, 35, 5.4, 53, "tan", seed=1)
    on_round(m, (42, 30), 12.6, .73, 26, 5, 7, "black"), on_round(m, (42, 30), 12.6, .86, 24, 3, 6, "black")
    m.arch(False, 14, 4, 0, 13, 17, "black"), m.on_wall(False, 14, 28, 0, 7.4, 15, "door"), slots(m, True, 0, (19, 29), 12)
    horn(m, 1, 15, 0, 34), horn(m, 1, 37, 0, 34), horn(m, 41, 15, 0, 33)
    c = Canvas(m, 110, 104, (50, 88)).paint()
    pins(c, True, .6, 17, 36, (21, 8), 6), pins(c, False, 14.6, 4, 40, (21,), 6), pins(c, True, 3.6, 23, 36, (39, 29), 5), pins(c, False, 21.6, 5, 21, (39, 29), 5)
    ring_pins(c, (42, 30), 12.6, [.6 + .05 * i for i in range(8)], (32,))

    def vine(x, y, z, n, k):
        """One that hangs down a wall, leaves at both sides, thinner to its end."""
        u, v = at(c, x, y, z)
        for i in range(n):
            w = u + round(.9 * math.sin(i * .45 + k))
            c.stamp(w, v + i, ["M" if i % 3 else "L"], P, "bush")
            if i % 3 == k % 3:
                left = (i // 3 + k) % 2
                c.stamp(w - (2 if left else -1), v + i, ["lL" if i < n * .7 else ".L", "Mm"] if left else ["Ll", "mM"], P, "bush")
    for x, y, z, w, h, seed in ((-.2, 32, 26, 6, 2, 4), (-.2, 21, 26, 4, 2, 7), (13, 13.6, 26, 6, 2, 9), (2.6, 32, 44, 4, 2, 3), (15, 20.6, 43, 4, 2, 6)):
        leaves(c, *at(c, x, y, z), w, h, seed)
    for k, q in enumerate(((-.2, 35, 25, 16), (-.2, 31.4, 25, 21), (-.2, 24.4, 25, 12), (-.2, 20.4, 25, 17), (8.6, 13.6, 25, 7), (18.6, 13.6, 25, 18), (2.6, 34, 43, 11), (17.6, 20.6, 42, 12))):
        vine(*q, k)
    coil = [".ccbD.", "cD..DK", "bDKKDK", "cDDDKK", ".DKKK."]
    for x in (21.6, 38):                             # on pegs
        u, v = at(c, x, 13.4, 13)
        c.stamp(u - 1, v - 1, [".K.", "LbD", "bKD", "LKK", "bKD", ".D."], P)
    for x, y in ((10, 7), (17, 6), (13, 3)):
        u, v = at(c, x, y)
        c.stamp(u - 3, v - 4, coil, P), c.stamp(u - 2, v - 5, ["L.l"], P, "bush")
    return finish(c), {}


def rareplantation():
    """A garden inside walls of mud with a basin of water: a black tree, one with red blossoms and a golden one, each in a ring of stones;
    a gate tower with a dome, a round house under straw."""
    m = Model()
    m.face([(-16, -6, .05), (34, -6, .05), (34, 40, .05), (-16, 40, .05)], "yard")
    h = 9
    m.box(-18, -8, 0, 32, -5, h, "adobe", "adobe", "adobe"), crest(m, -18, -8, 32, 40, h, 5.6, 3, False)
    m.box(-18, -8, 0, -15.6, 40, h, "adobe", "adobe", "adobe")
    block(m, 28, -9, 48, 9, 0, 30, 1.0, 5.2, 3)
    dome(m, 38, 0, 30, 9)
    m.arch(False, -9, 32.6, 0, 10.6, 19, "deep"), m.on_wall(False, -9, 34.4, 0, 7, 14, "door", .6), slots(m, True, 28, (-3, 3), 20)
    horn(m, 29, -8, 0, 38, 2.4), horn(m, 47, -8, 0, 38, 2.4), horn(m, -17, -7, 0, 18, 2.6), horn(m, -17, 39, 0, 18, 2.6)
    drum_house(m, (48, 26), 15, 0, 24, 5.4, 45, "gold", seed=12)
    on_round(m, (48, 26), 14.6, .87, 11, 3, 6, "black"), on_round(m, (48, 26), 14.6, .62, 12, 3, 6, "black")
    m.box(7, 8, 0, 25, 22, 3, "adobe", "adobe", "adobe"), m.face([(9, 10, 3.1), (23, 10, 3.1), (23, 20, 3.1), (9, 20, 3.1)], "pool")
    for (x, y), bark, mat, balls in (((22, 32), "ebony", "crownblue", ((0, 0, 26, 11), (-1, 0, 35, 9), (0, 0, 43, 7), (0, 0, 50, 4))),
                                     ((-6, 28), "ironwood", "flame", ((0, 0, 24, 11), (-7, 1, 20, 8), (7, 1, 21, 8), (1, 1, 30, 8))),
                                     ((-6, 7), "balsa", "crowngold", ((0, 0, 20, 9), (-6, 0, 17, 6.6), (6, 0, 18, 7), (0, 1, 26, 6)))):
        m.lathe(x, y, [(7.8, 0), (7.4, 3), (5.6, 3.2)], "stones", 24, 1.0, "mudrow")
        m.tube([(x, y, 2), (x + 1, y, 12), (x, y, balls[0][2])], 2, bark, 8, 1.4, 1.4)
        for a, b, z, r in balls:
            m.ball(x + a, y + b, z, r, mat, .72, 24, 1.0, -.8)
    m.frame_box(-18, -8, 32, 40, h)
    c = Canvas(m, 130, 102, (62, 82)).paint()
    pins(c, True, -17.6, -6, 38, (6,), 6), pins(c, False, -7.6, -15, 26, (6,), 6), pins(c, True, 28.6, -7, 8, (27, 14), 5), pins(c, False, -8.6, 30, 47, (27,), 5), ring_pins(c, (48, 26), 14.6, [.6 + .05 * i for i in range(8)], (21, 7))
    for x, y in ((28, 16), (12, 27), (5, 25), (28, 22), (10, 2), (18, 3)):        # flowers
        u, v = at(c, x, y)
        c.stamp(u - 1, v - 3, [[".y.", "yOl", "LM."], [".r.", "rRl", "LM."], [".w.", "wzl", "LM."]][(x + y) % 3], P, "bush")
    grass(c, (at(c, 10, -14), at(c, -24, 10), at(c, 56, 2)))
    return finish(c), {}


def rarecutter():
    """A stepped house of mud with a round part under straw; before it a pile of trunks, black, red and pale, held by posts; a long saw on
    the wall, an axe in a stump."""
    m = Model()
    block(m, 4, 18, 42, 42, 0, 25)
    block(m, 8, 25, 28, 41, 25, 43, .9, 5.4, 3)
    spire(m, 18, 33, 43, 6.4, 12)
    slots(m, False, 25, (16,), 32), slots(m, True, 8, (32,), 32), slots(m, True, 4, (22, 33), 14)
    drum_house(m, (46, 28), 14, 0, 31, 5.4, 51, "gold", seed=13)
    on_round(m, (46, 28), 13.8, .76, 0, 7.4, 14, "door"), on_round(m, (46, 28), 13.6, .74, 22, 5, 6, "black"), on_round(m, (46, 28), 13.6, .88, 14, 3, 6, "black")
    m.arch(False, 18, 28, 0, 9, 15, "black")
    horn(m, 5, 19, 0, 34), horn(m, 5, 41, 0, 34)
    kinds = [("balsa", "cut"), ("ironwood", "rosecut"), ("ebony", "greycut")]
    for row in range(4):
        for i in range(5 - row):
            bark, cut = kinds[(i + row * 2) % 3]
            k = -9 + i * 6.4 + row * 3.2
            m.log((k, -4, 3.4 + row * 5.2), (k, 14, 3.4 + row * 5.2), 3.9, bark, cut)
    for k in (-14, 21.6):
        m.tube([(k, -2, 0), (k, -2, 14)], 1.2, "timber", 6, 1.8), m.tube([(k, 11, 0), (k, 11, 14)], 1.2, "timber", 6, 1.8)
    m.cylinder(37, 0, 0, 5, 5, "trunk", "cut", None, 24, 1.1)
    c = Canvas(m, 116, 108, (52, 88)).paint()
    pins(c, True, 4.6, 20, 40, (22, 10), 6), pins(c, False, 18.6, 7, 38, (22,), 6), pins(c, True, 8.6, 27, 40, (40, 29), 5), pins(c, False, 25.6, 10, 27, (40, 29), 5), ring_pins(c, (46, 28), 13.6, [.6 + .05 * i for i in range(8)], (28, 11))
    u, v = at(c, 37, 0, 5)
    c.stamp(u - 3, v - 6, ["......bD", ".Hh..bD.", "HHhgbD..", "HhhgD...", ".Hgg....", "..g....."], P)
    u, v = at(c, 25.6, 17.4)                         # a long saw at the wall
    c.stamp(u, v - 16, ["D..", "bHg", "hH.", "bHg", "gh.", "hHg", "hH.", "gHg", "hH.", "hHg", "gh.", "bHg", "D.."], P)
    grass(c, (at(c, -18, -2), at(c, 26, -8), at(c, 58, 6)))
    return finish(c), {}


def ferryyard():
    """A boat house of mud with two high arches and a stepped tower, a round part under straw; before it a painted boat made of one trunk
    with a bird's head at its bow, paddles at the wall."""
    m = Model()
    block(m, -4, 18, 34, 42, 0, 26)
    block(m, -1, 25, 17, 41, 26, 44, .9, 5.4, 3), spire(m, 8, 33, 44, 6, 11)
    slots(m, False, 25, (6,), 33), slots(m, True, -1, (31,), 33)
    m.arch(False, 18, 0, 0, 14, 19, "black"), m.arch(False, 18, 17, 0, 14, 19, "black"), slots(m, True, -4, (20, 34), 15)
    horn(m, -3, 19, 0, 34), horn(m, -3, 41, 0, 34)
    drum_house(m, (41, 28), 14, 0, 31, 5.4, 50, "gold", seed=14)
    on_round(m, (41, 28), 13.6, .77, 0, 7.4, 14, "door"), on_round(m, (41, 28), 13.4, .74, 22, 5, 6, "black"), on_round(m, (41, 28), 13.4, .88, 13, 3, 6, "black")
    n, x0, x1, y = 24, -8, 42, 1

    def rib(t, side, k):
        w = 6.4 * (1 - abs(2 * t - 1) ** 2.6) * (.4 + .6 * k ** .7)
        return x0 + (x1 - x0) * t, y + side * w, .8 + 8.4 * k + 9 * max(0, 2 * t - 1) ** 3 * k + 6 * max(0, 1 - 2 * t) ** 3 * k
    for i in range(n):
        a, b = i / n, (i + 1) / n
        for j in range(5):
            for side in (-1, 1):
                m.face([rib(a, side, j / 5), rib(b, side, j / 5), rib(b, side, (j + 1) / 5), rib(a, side, (j + 1) / 5)], ("dugout", "dugout", "dugout", "band", "dugout")[j] if side < 0 else "dugout", 1.1, ("round", "hull", side))
        m.face([rib(a, -1, .4), rib(b, -1, .4), rib(b, 1, .4), rib(a, 1, .4)], "deep")
    for t in (.26, .42, .58, .74):
        m.tube([rib(t, -1, .92), rib(t, 1, .92)], .9, "timber", 6, 1.7)
    tip = rib(.99, 0, 1)
    m.tube([tip, (tip[0] + 2, tip[1], tip[2] + 7)], 1.7, "dugout", 8, 1.5, .8)
    c = Canvas(m, 116, 108, (50, 90)).paint()
    pins(c, True, -3.4, 21, 40, (23, 11), 6), pins(c, False, 18.6, -2, 32, (23,), 6), ring_pins(c, (41, 28), 13.6, [.56 + .045 * i for i in range(10)], (28, 11)), pins(c, True, -.4, 27, 40, (41, 30), 5), pins(c, False, 25.6, 1, 16, (41, 30), 5)
    u, v = at(c, *tip)
    c.stamp(u - 1, v - 13, ["..ww..", ".wWWU.", "yWkWUq", "YZWWUq", "..rRq."], P)     # a bird's head at the bow
    u, v = at(c, -5, 26)                             # paddles at the wall
    c.stamp(u - 4, v - 15, [".bb...bD.", "bccD.bcDD", "bcDD.bcDK", "bcDK.bDDK", ".bD...bD.", "..b...D..", "..bD.bD..", "...b.D...", "...bDD...", "...Db....", "..D..b...", "..D..b...", ".D....b..", ".D....D.."], P)
    grass(c, (at(c, 10, -10), at(c, 52, 0), at(c, -12, 14)))
    return finish(c), {}


OSTRICH = [".....nn..", "....nWkH.", ".....p...", ".....p...", ".....p...", "..nnnp...", ".nGnnn...", "WnnGnnn..", "WWnnnn...", ".U.pn....", "...p.p...", "...p.p...", "..pp.pp.."]
GIRAFFE = [".K.K......", ".b.b......", "yYoYy.....", "YkYYZ.....", "ZYYYZ.....", "...YoZ....", "...ZYZ....", "...YYo....", "...oYZ....", "...YoZ....", "...YYZZ...", "...ZYYoYy.", "...YoYYYoY", "...YYYoYYZ", "...ZoYYYoZ", "....YZZoYZ", "....Y.Z.ZD", "....o.D.ZD", "....Y.D.ZD", "....Y.D.Z.", "....Y.D.Z.", "....K.K.K."]
GAZELLE = ["......K.K", "......K.K", "......oOk", ".....oO..", ".oOOOOO..", "WoOOOOe..", ".WUOUOe..", ".O.e.O.e.", ".O.e.O.e.", ".O.e.O.e."]


def keeper():
    """A round lodge of mud under straw with a tower, two tusks stand as an arch at its door; in a pen with a low wall a giraffe, an ostrich
    and a gazelle."""
    m = Model()
    drum_house(m, (42, 28), 17, 0, 26, 6, 48, "gold", seed=15)
    block(m, 8, 32, 27, 48, 0, 38, 1.0, 5.4, 3)
    dome(m, 17.5, 40, 38, 8.4)
    slots(m, True, 8, (37,), 27), slots(m, False, 32, (14,), 27)
    horn(m, 9, 33, 0, 46, 2.4), horn(m, 26, 33, 0, 46, 2.4), horn(m, 9, 47, 0, 46, 2.4)
    on_round(m, (42, 28), 16.6, .74, 0, 8, 15, "door"), on_round(m, (42, 28), 16.4, .62, 11, 3, 6, "black"), on_round(m, (42, 28), 16.4, .86, 11, 3, 6, "black")
    for q in (-1, 1):
        x = 41.4 + 7 * q
        m.tube([(x, 16, 0), (x + 2.2 * q, 16, 9), (x + 1 * q, 16, 16), (x - 3 * q, 16, 20), (x - 6.4 * q, 16, 21.4)], 2.3, "ivory", 12, 1.5, .5)
    a, r = (6, 6), 28
    m.face(m.ring(*a, .05, r, 48), "sand")
    point = lambda t, q, z: (a[0] + q * math.cos(t) / 1.291, a[1] + q * math.sin(t) / 1.581, z)
    n = 54
    for i in range(n):
        w, k = 2 * math.pi * i / n, 2 * math.pi * (i + 1) / n
        for q0, q1 in ((r, r - .6), (r - 3.4, r - 2.8)):
            m.face([point(w, q0, 0), point(k, q0, 0), point(k, q1, 6.4), point(w, q1, 6.4)], "adobe", 1.0, ("round", q0))
        m.face([point(w, r - .6, 6.4), point(k, r - .6, 6.4), point(k, r - 2.8, 6.4), point(w, r - 2.8, 6.4)], "adobe", 1.0, ("round", "top"))
        if i % 3 == 0:
            m.lathe(*point(w, r - 1.7, 0)[:2], [(2.1, 5.6), (2, 7.8), (1, 9), (.2, 9.4)], "adobe", 10, 1.05)
    k = [point(2 * math.pi * i / 6, r, 0) for i in range(6)]
    for p, q in zip(k, k[1:] + k[:1]):
        m.beam(p, q), m.beam((*p[:2], 6), (*q[:2], 6)), m.beam(p, (*p[:2], 6))
    m.floor.append(k)
    c = Canvas(m, 120, 106, (50, 86)).paint()
    pins(c, True, 8.6, 34, 47, (35, 22, 12), 5.4), pins(c, False, 32.6, 11, 26, (35, 22), 5.4)
    ring_pins(c, (42, 28), 16.6, [.58 + .04 * i for i in range(9)], (23, 8)), ring_pins(c, a, r, [.4 + .042 * i for i in range(14)], (3.6,))
    for x, y, rows in ((-6, 12, GIRAFFE), (12, 18, OSTRICH), (13, 3, GAZELLE), (2, -2, [q[::-1] for q in GAZELLE])):
        u, v = at(c, x, y)
        c.stamp(u - 4, v - len(rows), rows, P)
    u, v = at(c, 41.6, 16, 23)
    c.stamp(u - 2, v - 3, SKULL, P)
    grass(c, (at(c, 34, -4), at(c, -22, 6), at(c, 58, 6)))
    return finish(c), {}


def flame(p):
    """The crown of a tree in blossom: tufts of red and orange over dark leaves."""
    a = leaf(LEAF)(p)
    if a is None:
        return None
    n = soft(p.x, p.y, 3, 2.4, 8) + (p.tone - .5) * .5
    if n <= .4:
        return a
    return pick([(131, 39, 31), (151, 39, 31), (191, 71, 59), (219, 87, 43), (219, 127, 43)], (n - .3) * 6 + (dice(p.x, p.y, 2) - .5) * 1.6)


def pool(p):
    """Clear water in a basin; it glitters."""
    if dice(p.x // 3, p.y, 3) > .93:
        return (155, 223, 231)
    return pick(SEA[1:], .8 + soft(p.x, p.y, 5, 1.6, 3) * 2.6 + dice(p.x // 2, p.y) - (1.6 if p.up < 2 or p.shade else 0))


def trellis(p):
    """A roof of crossed canes with leaves on it."""
    if (p.x + p.y) % 4 == 1 and dice(p.x, p.y, 3) > .3:
        return None
    if dice(p.x // 3, p.y // 2, 8) <= .3:
        return pick([(7, 87, 23), (39, 135, 27), (75, 159, 43)], dice(p.x, p.y) * 3)
    return pick(TAN, 2.4 + p.tone * 3 - ((p.x - p.y) % 4 == 0) * 1.6 + dice(p.x, p.y) * .8)


ROOTS = [["..p.p..", ".pPpPp.", "pPEpPEp", "abababD", "bababdD", ".babdK."], ["...a...", ".pWpwP.", "PpPwPpE", "abababD", "bababdD", ".babdK."]]
PODS = [["..o.r..", ".oOrRy.", "rRyoOrR", "abababD", "bababdD", ".babdK."], ["..y.o..", ".yYoOr.", "oOrRyYo", "abababD", "bababdD", ".babdK."]]
SHIELD = [".rrrRR.", "rrYYYRq", "rYkYkRq", "rrYYYRq", "rYkYkRq", "rrYYYRq", ".rRRqq."]


def cook():
    """A kitchen in the open: two black pots on a hearth of mud with a fire below each, roots of cassava in baskets below a roof of straw, the house
    of the cook behind."""
    m = Model()
    m.face(m.ring(20, 2, .05, 44, 48), "yard")
    block(m, 14, 14, 52, 38, 0, 23)
    drum_house(m, (40, 28), 10, 23, 32, 5, 46, "tan", seed=4)
    m.on_wall(False, 14, 18, 0, 7, 14, "door"), slots(m, False, 14, (31, 42), 12), slots(m, True, 14, (21,), 12)
    horn(m, 15, 15, 0, 32), horn(m, 51, 15, 0, 32)
    lean(m, 28, -12, 58, -1, 0, 8, .6), m.frame_box(28, -12, 58, -1, 8)
    for x in (31, 46):
        m.arch(False, -12, x, 0, 7.4, 6.6, "dark", .5, 1.4)
    for x in (35.6, 50):
        m.lathe(x, -6.4, [(4.6, 8), (8, 11.6), (8.8, 15.4), (7.8, 19), (6.6, 20.4), (8, 22)], "ebony", 28, 1.2), m.face(m.ring(x, -6.4, 21.2, 6.6, 20), "mash", 1.4)
    awning(m, (-4, 16), None, 17, 17, 31, ((-12, 9), (4, 9), (-12, 23), (4, 23)), "gold", 2)
    c = Canvas(m, 122, 90, (50, 72)).paint()
    pins(c, True, 14.6, 17, 37, (19, 8), 6), pins(c, False, 14.6, 17, 50, (19,), 6)
    fires(c, ((34.8, -12.6, 1), (49.6, -12.6, 1)))
    for i, (x, y) in enumerate(((-7, 16), (1, 13), (-3, 6))):
        u, v = at(c, x, y)
        c.stamp(u - 3, v - 6, ROOTS[i % 2], P)
    u, v = at(c, 43, -6.4, 22)                       # a ladle
    c.stamp(u - 6, v - 9, ["b....", "bb...", ".bD..", "..bD.", "..bD.", "...bD"], P)
    u, v = at(c, 20, -8)
    c.stamp(u - 5, v - 4, ["..pP......", "pPEpPpP...", ".PEpPEpPp.", "....pPE..."], P)
    return finish(c), dict(smoke=tuple(at(c, 42, -6, 24)))


def chocolate():
    """The brewer of chocolate: a round tower of mud under a dark roof on the house, a wide vat of brown brew above a fire, tall jars at the wall, beans
    drying on a mat, baskets full of pods."""
    m = Model()
    block(m, 10, 14, 54, 38, 0, 23)
    drum_house(m, (24, 27), 12, 23, 36, 5.6, 55, "plum", seed=6)
    on_round(m, (24, 27), 11.6, .73, 27, 3.4, 6, "black"), on_round(m, (24, 27), 11.6, .55, 27, 3, 6, "black")
    m.on_wall(False, 14, 17, 0, 7, 14, "door"), slots(m, False, 14, (46,), 13), slots(m, True, 10, (20, 29), 12)
    horn(m, 11, 15, 0, 32), horn(m, 53, 15, 0, 32)
    for i in range(4):
        x = 29.4 + i * 6.6
        m.lathe(x, 9, [(2, 0), (3.7, 4), (3.9, 8), (2.6, 11.4), (1.9, 12.6), (2.6, 14)], ("pot", "jar")[i % 2], 16, 1.3), m.face(m.ring(x, 9, 13.8, 1.8, 12), "beans", 1.4)
    m.lathe(-6, 9, [(14.6, 0), (14.4, 8), (13, 11.4)], "adobe", 40)
    m.lathe(-6, 9, [(11, 11), (14, 15), (15, 19.4), (13.6, 19.8)], "pot", 40, 1.2), m.face(m.ring(-6, 9, 18.6, 13.8, 36), "brew", 1.3)
    m.arch(False, 9 - 9.2, -9, 0, 8, 7.4, "dark", .4, 1.4), m.arch(True, -6 - 11.3, 5, 0, 8, 7.4, "dark", .4, 1.4)
    m.frame_box(-15, 0, 3, 18, 12)
    for x0, y0, x1, y1, mat in ((23, -13, 49, 0, "band"), (24.6, -11.4, 47.4, -1.6, "beans")):
        m.face([(x0, y0, .1 if mat == "band" else .3), (x1, y0, .1 if mat == "band" else .3), (x1, y1, .1 if mat == "band" else .3), (x0, y1, .1 if mat == "band" else .3)], mat)
    c = Canvas(m, 122, 98, (52, 80)).paint()
    pins(c, True, 10.6, 17, 37, (19, 8), 6), pins(c, False, 14.6, 13, 52, (19,), 6), ring_pins(c, (24, 27), 11.4, [.5 + .055 * i for i in range(10)], (35,))
    fires(c, ((-5, -1, 1.4), (-18, 9, 1.4)))
    u, v = at(c, 0, 6, 19)                           # a paddle in the brew
    c.stamp(u - 1, v - 14, ["......b", ".....bD", ".....b.", "....bD.", "....b..", "...bD..", "...b...", "..bD...", "..b....", ".bD....", ".b.....", "bD.....", "b......"], P)
    for i, (x, y) in enumerate(((13, 1), (55, 4))):
        u, v = at(c, x, y)
        c.stamp(u - 3, v - 6, PODS[i], P)
    grass(c, (at(c, 8, -4), at(c, 58, 8)))
    return finish(c), dict(smoke=tuple(at(c, -6, 9, 20)))


def furnace():
    """The gold smelter: a tall furnace of mud, black at its top where flames come out, gold runs from its mouth into a mould; bars of gold, coal, a pair
    of bellows, the house with soft battlements behind."""
    m = Model()
    block(m, 22, 14, 56, 38, 0, 23)
    m.on_wall(False, 14, 39, 0, 7, 14, "door"), slots(m, False, 14, (50,), 12), slots(m, True, 22, (28,), 13)
    horn(m, 55, 15, 0, 32), horn(m, 23, 37, 0, 32)
    m.lathe(6, 16, [(20, 0), (19.6, 8), (17, 20), (12.6, 31), (9.4, 40), (8.4, 46), (9.4, 49)], "burnt", 44)
    m.face(m.ring(6, 16, 48.4, 8, 24), "glow", 1.4)
    for z, r in ((14, 19.4), (30, 13.8)):
        m.lathe(6, 16, [(r - 1.2, z - 1.4), (r + .4, z), (r - 1, z + 1.4)], "burnt", 44, 1.1)
    m.arch(False, 16 - 12.6, 1, 0, 10, 13, "dark", .4, 1.4), m.arch(False, 16 - 12.9, 2.6, 0, 7, 9.6, "glow", .4, 1.7)
    m.arch(True, 6 - 15.4, 11, 0, 8, 9, "dark", .4, 1.4)
    m.frame_box(-6, 6, 18, 26, 34, 16)
    m.box(2, -14, 0, 22, -7, 3, "stones", "stones", "stones"), m.frame_box(2, -14, 22, -7, 0)
    for i in range(4):
        m.face([(3.6 + i * 4.6, -12.8, 3.1), (6.8 + i * 4.6, -12.8, 3.1), (6.8 + i * 4.6, -8.2, 3.1), (3.6 + i * 4.6, -8.2, 3.1)], "molten", 1.4)
    m.face([(5, -7, .2), (7.4, -7, .2), (7.4, 3, .2), (5, 3, .2)], "molten", 1.3)
    c = Canvas(m, 120, 100, (54, 80)).paint()
    pins(c, True, 22.6, 24, 37, (19, 8), 6), pins(c, False, 14.6, 28, 54, (19,), 6)
    ring_pins(c, (6, 16), 14.6, [.46 + .05 * i for i in range(10)], (24,))
    u, v = at(c, 6, 16, 50)                          # flames
    c.stamp(u - 5, v - 7, ["....e......", "...eO...e..", "..eOo..eO..", "..OyO.eOoe.", ".eOyyOOyOe.", ".OyWyyyyyO.", "eOyyWyyyOe."], P, "fire")
    fires(c, ((-10, 14.6, 1.4),))
    u, v = at(c, 33, 0)                              # bars of gold
    c.stamp(u - 9, v - 8, [".....WyyyY........", "....yYYYYZ........", "..WyyyYWyyyY......", ".yYYYYZyYYYYZ.....", "WyyyYWyyyYWyyyY...", "yYYYYZyYYYYZyYYYZ.", ".ZZZZ..ZZZZ..ZZZ.."], P)
    u, v = at(c, 50, 4)                              # coal
    c.stamp(u - 4, v - 8, ["...n.G..", "..GnnGn.", ".nGnhnnG", "abababbD", "bababadD", "abababdD", ".babdDK."], P)
    u, v = at(c, 24, 4)                              # bellows
    c.stamp(u - 8, v - 7, [".......bb.b", "....EPPb.b.", "HhEPpPPbb..", "..EEPPPb...", "....EEEbD..", "......D..D."], P)
    return finish(c), dict(smoke=tuple(at(c, 6, 16, 52)))


def stoneworkshop():
    """Makes tools of stone: grey blocks and boulders before a wide gate, a bench with axes and tips of spears, a round grindstone, a cloth for shade."""
    m = Model()
    m.face(m.ring(24, -2, .05, 42, 48), "chips")
    block(m, 8, 14, 52, 38, 0, 23), block(m, 9, 20, 28, 37, 23, 40)
    slots(m, False, 20, (15,), 30), slots(m, True, 9, (26,), 30), slots(m, True, 8, (19, 29), 11)
    m.on_wall(False, 14, 12, 0, 7, 14, "door"), m.arch(False, 14, 25, 0, 21, 16.4, "dark", .4, 1.4)
    horn(m, 9, 15, 0, 31), horn(m, 51, 15, 0, 32)
    m.face([(23, 14, 21.6), (48, 14, 21.6), (48, 3, 15.6), (23, 3, 15.6)], "ochre2")
    for k in (23.6, 47.4):
        m.tube([(k, 3.4, 0), (k, 3.4, 16)], 1.0, "timber", 6, 1.8)
    for x0, y0, x1, y1, h in ((-14, 0, -2, 9, 8), (-12, 10, -1, 19, 7), (-12, 3, -3, 12, 14)):   # hewn blocks
        z = 0 if h < 10 else 8
        m.box(x0, y0, z, x1, y1, h, "granite2", "granite2", "granite2")
    crag(m, 6, -10, 8, 10, 3, mat="granite2"), crag(m, 15, -13, 5.4, 6, 8, mat="granite2")
    m.box(28, -10, 0, 48, -3, 8, None, None, "timber")
    for x in (28, 46):
        for y in (-10, -5):
            m.box(x, y, 0, x + 2, y + 2, 7, "timber", "timber", None)
    m.box(28, -10, 7, 48, -3, 8.4, "timber", "timber", "planks")
    c = Canvas(m, 120, 94, (56, 76)).paint()
    pins(c, True, 8.6, 17, 37, (19, 6), 6), pins(c, False, 14.6, 11, 50, (20,), 6), pins(c, True, 9.6, 22, 36, (37, 27), 5), pins(c, False, 20.6, 11, 27, (37, 27), 5)
    for i, tool in enumerate((["hHH.", "HhgH", "gg.b", "...b", "...D", "...b"], [".H..", "Hhg.", ".b..", ".b..", ".D..", ".b.."], ["HhHh", "hghg", ".bD.", ".b..", ".b..", ".D.."])):
        u, v = at(c, 31 + i * 6, -7, 8.4)
        c.stamp(u - 2, v - 5, tool, P)
    u, v = at(c, 58, 2)                              # the grindstone in its frame
    c.stamp(u - 6, v - 13, ["....hHHh.....", "..hHHhhhg....", ".HHhhggghg...", ".HhhGbGgggb..", "HhhgbDbggGbb.", "HhggGbGggGb..", ".hggggggGbb..", ".bhgggGG..b..", ".b..GG.b..b..", "b..b....b..b.", "D..D....D..D."], P)
    return finish(c), {}


def observation():
    """A tower of mud in three steps, each with soft battlements, a balcony of wood on beams, a spire with the ringed pole; shields and a skull at the gate."""
    m = Model()
    m.face(m.ring(17, 14, .05, 38, 48), "desert")
    block(m, 0, 0, 38, 32, 0, 25), block(m, 6, 6, 32, 28, 25, 56, 1.8, 5.4)
    block(m, 11, 10, 27, 24, 56, 74, 1.0, 4.8, 3), spire(m, 19, 17, 74, 7.4, 18)
    for k in (8, 16, 24):                            # the balcony
        m.tube([(k + 2, 7, 34), (k + 2, -2, 40)], .9, "timber", 6, 1.8)
    m.box(4, -3, 40, 34, 8, 41.6, "timber", "timber", "planks", 1.2)
    m.box(4, -3, 41.6, 34, -2.2, 46.6, "canes", "canes", None, 1.3), m.box(4, -3, 41.6, 4.8, 8, 46.6, "canes", None, None, 1.3)
    m.on_wall(False, 6, 15, 41.6, 6, 10, "black"), slots(m, True, 6, (16,), 42), slots(m, True, 6, (11,), 31), slots(m, False, 10, (17,), 63), slots(m, True, 11, (15,), 63)
    m.on_wall(False, 0, 14, 0, 7.4, 14.4, "door"), slots(m, False, 0, (28,), 13), slots(m, True, 0, (9, 20), 13)
    horn(m, 1, 1, 0, 35), horn(m, 37, 1, 0, 34), horn(m, 1, 31, 0, 34), horn(m, 7, 7, 25, 64, 2.2), horn(m, 31, 7, 25, 64, 2.2)
    c = Canvas(m, 104, 136, (48, 118)).paint()
    pins(c, True, .6, 4, 30, (21, 9), 6), pins(c, False, .6, 4, 36, (21,), 6), pins(c, True, 6.8, 9, 27, (52, 37, 29), 5.4), pins(c, False, 6.8, 9, 31, (54, 33), 5.4)
    pins(c, True, 11.6, 12, 23, (72, 60), 4.8), pins(c, False, 10.6, 13, 26, (72, 60), 4.8)
    mast(c, 19, 17, 86, 18)
    c.stamp(*at(c, 16.6, -.6, 21), SKULL, P)
    for x, y, z in ((10, -.8, 12), (-1, 25, 13)):
        u, v = at(c, x, y, z)
        c.stamp(u - 3, v - 4, SHIELD, P)
    u, v = at(c, 31, -2)                             # spears
    c.stamp(u - 1, v - 15, ["H..H..", "h..h..", ".b.b..", ".b.b..", ".b.b..", ".D.D..", ".b.b..", ".b.b..", "..bb..", "..bD..", "..bb..", "..bb..", "..DD..", "..bb.."], P)
    for x, y in ((-9, 8), (42, -6)):
        u, v = at(c, x, y)
        c.stamp(u - 4, v - 8, CACTUS, P, "bush")
    return finish(c), {}


def sentry():
    """A look-out for one in the top of a baobab without leaves: a platform between its branches with a rail and a hut under straw, a ladder; a small house of mud at the foot."""
    m = Model()
    m.face(m.ring(16, 12, .05, 30, 40), "desert")
    block(m, 20, 6, 48, 28, 0, 20, 1.0, 5.6, 3), slots(m, True, 20, (13,), 10)
    m.on_wall(False, 6, 26, 0, 7, 13, "door"), slots(m, False, 6, (40,), 9)
    horn(m, 21, 7, 0, 26, 2.2), horn(m, 47, 7, 0, 27, 2.2)
    a = (8, 14)
    m.lathe(*a, [(17, 0), (12, 3), (9.6, 9), (8.4, 20), (8, 30), (10, 39)], "bark2", 32)
    for dx, dy, dz in ((-14, 4, 12), (13, -6, 9), (-5, -12, 7), (4, 15, 22), (17, 6, 20), (-13, 15, 25)):     # bare branches, each with two twigs
        mid, end = (a[0] + dx * .7, a[1] + dy * .7, 33 + dz * .5), (a[0] + dx * 1.25, a[1] + dy * 1.25, 33 + dz)
        m.tube([(a[0], a[1], 31), mid], 2.6, "bark2", 8, 1.2), m.tube([mid, end], 1.5, "bark2", 6, 1.4)
        m.tube([end, (end[0] + dx * .35, end[1] + dy * .1, end[2] + 6)], .7, "bark2", 5, 1.7), m.tube([end, (end[0] + dx * .1, end[1] + dy * .4, end[2] + 4)], .7, "bark2", 5, 1.7)
    m.cylinder(*a, 43, 45, 17, "planks", "planks", None, 40, 1.2), ring_wall(m, a, 16.6, 45, 50, "canes")
    m.cylinder(*a, 45, 58, 9.4, "canes", None, None, 28), on_round(m, a, 9.4, .72, 45, 6, 10, "black")
    for i in range(7):
        w = 2 * math.pi * (i + .3) / 7
        m.tube([(a[0] + 15.8 * math.cos(w) / 1.291, a[1] + 15.8 * math.sin(w) / 1.581, 45), (a[0] + 15.8 * math.cos(w) / 1.291, a[1] + 15.8 * math.sin(w) / 1.581, 60)], 1.0, "timber", 6, 1.8)
    cone(m, a, 58, 19.4, 77, "tan", seed=9)
    m.frame_box(0, 6, 16, 22, 45, 24), m.beam((0, 6, 45), (0, 6, 60), (16, 6, 60), (16, 6, 45)), m.beam((0, 6, 60), (8, 14, 76), (16, 22, 60), (0, 22, 60), (0, 6, 60)), m.beam((16, 6, 60), (8, 14, 76))
    c = Canvas(m, 106, 122, (48, 104)).paint()
    pins(c, False, 6.6, 23, 46, (16,), 5), pins(c, True, 20.6, 8, 25, (15, 6), 5)
    u, v = at(c, 1, 2)                               # the ladder
    for i in range(47):
        c.stamp(u + i // 6, v - i, ["b...D" if i % 4 else "baaaD"], P)
    mast(c, *a, 76, 11)
    u, v = at(c, 36, 5)
    c.stamp(u - 1, v - 10, SHIELD, P)
    u, v = at(c, 32, -6)
    c.stamp(u - 4, v - 8, CACTUS, P, "bush")
    return finish(c), {}


LEAF = [(0, 47, 19), (0, 63, 23), (7, 87, 23), (15, 111, 19), (39, 135, 27), (75, 159, 43), (115, 183, 63), (143, 203, 79)]
IVORY = [(135, 123, 107), (179, 167, 151), (219, 211, 199), (243, 235, 223), (255, 255, 255)]
pixels.MATS.update(hatch=pixels.MATS["door"], carpet=carpet, lattice2=trellis, pool=pool, flame=flame, sooty=sooty,
                   band=lambda p: (BONE[5 - (p.shade > 0)], BLOOD[3], OCHRE[4], BLOOD[2])[(p.x // 2) % 4],
                   burnt=burnt, glow=lambda p: [(159, 75, 0), (219, 127, 43), (255, 191, 51), (255, 255, 0)][min(3, int((p.y % 4 < 2) * .6 + dice(p.x, p.y) * 1.4 + min(p.left, p.right, 3) * .6))], molten=lambda p: [(255, 191, 51), (255, 255, 0), (255, 243, 211)][int(dice(p.x, p.y) * 2.6)],
                   mash=lambda p: pick(BONE, 3.4 + p.tone * 1.4 + (soft(p.x, p.y, 2, 1, 3) - .5) * 4), brew=lambda p: pick([(55, 7, 0), (87, 51, 39), (111, 47, 31), (135, 71, 51), (159, 99, 71)], .8 + soft(p.x, p.y, 3, 1.2, 4) * 3 - (1 if p.up < 2 else 0)),
                   jar=lambda p: pick([(55, 7, 0), (91, 27, 19), (111, 47, 31), (135, 71, 51), (159, 99, 71), (183, 131, 99)], -.4 + p.tone * 6 + (dice(p.x, p.y) - .5) * .8),
                   bark2=lambda p: pick([(87, 51, 39), (103, 67, 55), (123, 87, 71), (143, 111, 91), (163, 135, 115), (179, 159, 139), (199, 191, 175)],
                                        -.6 + p.tone * 6.4 + (soft(p.x, p.y, 1.6, 9, p.seed) - .5) * 4 + (dice(p.x, p.y, 4) - .5) * .8 - (1.2 if p.shade else 0)),
                   ochre2=cloth(OCHRE, BLOOD), chips=chips, granite2=granite,
                   ivory=lambda p: pick(IVORY, .4 + p.tone * 4.6 + (dice(p.x, p.y) - .5) * .6),
                   crownblue=leaf([(0, 47, 19), (0, 63, 23), (7, 75, 51), (15, 95, 67), (39, 119, 83), (87, 151, 107)]),
                   crowngold=leaf([(47, 63, 11), (75, 87, 15), (103, 115, 23), (135, 143, 35), (171, 171, 55), (207, 203, 91)]))
HOUSES = dict(acharcoal=(charcoal, 13, (2, None)), agarden=(gardening, 13, None), atraining=(training, 13, None), agathering=(gathering, 13, None),
              atailor=(tailor, 13, None), arope=(ropeweaver, 13, None), afortress=(fortification, 13, None), amarket=(market, 13, None),
              ainitiation=(initiation, 13, None), acocoa=(cocoafarm, 13, None), ascout=(scout, 13, None), acassava=(cassava, 13, None),
              asmoke=(smokery, 13, (1, None)), aliana=(lianacutter, 13, None), araretrees=(rareplantation, 13, None), ararecut=(rarecutter, 13, None),
              aferry=(ferryyard, 13, None), akeeper=(keeper, 13, None), acook=(cook, 13, (1, None)), achocolate=(chocolate, 13, (1, None)),
              afurnace=(furnace, 13, (2, None)), astone=(stoneworkshop, 13, None), aobserve=(observation, 13, None), asentry=(sentry, 13, None))

if __name__ == "__main__":
    os.makedirs(sys.argv[1], exist_ok=True)
    for name in sys.argv[2:] or HOUSES:
        print(name, roman2.save(name, sys.argv[1], HOUSES))
