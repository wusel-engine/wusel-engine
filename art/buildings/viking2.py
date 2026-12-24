# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Houses for the Vikings of The Settlers II that only Widelands' economies know: `python3 viking2.py OUT [name ...]`.

Their manner: thatch in soft bands along the eaves, its straws one or two pixels long; rough walls, light at the left and dark at the
right, with a pale corner; boards two pixels wide with dark gaps; a dark line below the eaves, a black smoke hole in the ridge,
ivy at the corners."""
import math
import os
import sys
import numpy as np
import pixels
import roman2
from model import Model
from pixels import Canvas, R, dice, pick, soft, two

THATCH = [(91, 47, 19), (123, 59, 19), (135, 71, 23), (147, 87, 31), (159, 103, 39), (171, 119, 47), (183, 139, 55), (195, 159, 67),
          (207, 175, 75), (219, 195, 87), (231, 215, 99), (243, 235, 111), (255, 255, 127)]
RUST = [(55, 7, 0), (91, 27, 19), (111, 47, 31), (123, 59, 19), (135, 71, 23), (147, 87, 31), (159, 103, 39), (171, 119, 47), (195, 159, 67)]
SHAKES = [(35, 39, 35), (55, 63, 55), (79, 87, 79), (107, 111, 107), (131, 139, 131), (159, 163, 159)]
OAK = [(55, 7, 0), (91, 47, 19), (115, 71, 35), (139, 99, 55), (167, 131, 83), (191, 163, 115), (219, 199, 151)]
UMBER = [(55, 7, 0), (87, 51, 39), (103, 67, 55), (123, 87, 71), (143, 111, 91), (163, 135, 115), (183, 159, 139), (203, 183, 167)]
MOSS = [(35, 39, 35), (0, 63, 23), (7, 87, 23), (15, 111, 19), (39, 135, 27), (75, 159, 43), (115, 183, 63)]
SAND = [(55, 63, 55), (75, 67, 59), (99, 87, 75), (115, 103, 87), (135, 123, 107), (159, 147, 131), (179, 167, 151), (199, 191, 175), (219, 211, 199)]
DRIFT = [(75, 67, 59), (99, 87, 75), (115, 103, 87), (135, 123, 107), (159, 147, 131), (179, 167, 151), (199, 191, 175), (219, 211, 199)]
HARD = ("door2", "hatch", "stake")


def thatch(ramp, lo, hi, rough=1.0, verge=None):
    """Straw in bands along the eaves; `lo`, `hi`: the place in the ramp of a slope in the shade and of one in the sun."""
    def paint(p):
        if p.side == "T":
            return ramp[lo]
        band = dice(math.floor(p.Z / 2.1 + .4 * soft(p.x, p.y, 9, 9, 4)), p.seed, 2) - .5
        straw = .6 * dice((p.x + p.y) // 2, p.y, 3) + .55 * dice(p.x, p.y, 13) - .575
        drift = soft(p.x, p.y, 13, 8, p.seed) - .5
        i = lo + (hi - lo) * p.tone + rough * (2.0 * band + 4.2 * straw + 3.0 * drift)
        if p.shade:
            i -= 2
        if p.up < 1 or p.left < 1:
            i = max(i + 2.4, hi + .6 + dice(p.x, p.y, 6) * 2)
        elif p.down < 1:
            i += 1.2
        if verge and (p.up < 1 or p.left < 1):
            return pick(verge, 4 + dice(p.x, p.y, 6) * 3)
        return pick(ramp, i)
    return paint


def eaves(p):
    return p.up < 1 and p.over in pixels.ROOFS


def rough(ramp, left, right, corner=2.0):
    """Walls of rubble and lime."""
    def paint(p):
        n = (soft(p.x, p.y + p.x * (.5 if p.side == "L" else -.33), 2.2, 1.7, p.seed) - .5) * 3.4 + (dice(p.x, p.y, 8) - .5) * 1.3
        if p.side == "L":
            if eaves(p):
                return R["grey"][3]
            return pick(ramp, left + n - (1.6 if p.shade else 0) - (p.down < 1) * .6 + (p.right < 1) * .8)
        if eaves(p) or p.up == 1 and p.over in pixels.ROOFS and dice(p.x, 4) > .5:
            return R["grey"][2 if dice(p.x, 5) > .4 else 1]
        i = right + n * .8 - (.8 if p.shade else 0) - (p.down < 1) * .7
        if p.left < 2 and p.before not in HARD:
            i += corner - p.left * .7
        return pick(ramp, i)
    return paint


def boards(left, right, gap=2):
    """Upright boards with dark gaps; `left`, `right`: ramp and the places in it for wood and gap."""
    def paint(p):
        ramp, wood, dark = left if p.side == "L" else right
        k = p.x // 2
        n = dice(k, 17 + p.seed) - .5
        if p.side == "R" and eaves(p):
            return (0, 0, 0) if dice(p.x, 3) > .5 else ramp[0]
        i = dark if p.x % gap == 0 else wood + n * 1.6 + (dice(p.x, p.y // 3, 5) - .5) * 1.2
        return pick(ramp, i - (1 if p.shade and p.side == "L" else 0) - (p.down < 1) * .8 + (p.side == "R" and p.left < 1) * 1.6)
    return paint


def staves(p):
    """Broad boards of two woods in turn, a dark gap beside each."""
    k, a = p.x // 3, p.x % 3
    n = dice(k, 23 + p.seed) - .5
    if p.side == "R" and eaves(p):
        return (0, 0, 0)
    ramp, i = (UMBER, 4.6) if k % 2 else (OAK, 3.2)
    if p.side == "R":
        i -= 2.0
    if a == 0:
        i -= 2.4
    return pick(ramp, i + n * 1.4 + (dice(p.x, p.y // 2, 5) - .5) * 1.7 - (p.shade and 1) - (p.down < 1) * .8 + (p.side == "R" and p.left < 1) * 2)


def logs(ramp, left, right):
    """Trunks that lie on each other, three pixels high."""
    def paint(p):
        y = (p.y + (p.x // 2)) if p.side == "L" else p.y - (p.x - 1) // 3
        k = y % 3
        n = dice(p.x // 5, y // 3, p.seed) - .5
        base = left if p.side == "L" else right
        if p.side == "R" and eaves(p):
            return R["grey"][1]
        i = base + n * 1.4 + (dice(p.x, y, 4) - .5) * .9 + (1.0, 0.2, -2.6)[k]
        return pick(ramp, i - (1 if p.shade else 0))
    return paint


def rubble(p):
    """Single stones on something round: brown and grey ones, of different length, dark at their right and below."""
    y = p.y + round((soft(p.x, 3, 5, 5, 8) - .5) * 1.6)
    row = y // 4
    x = p.x + int(dice(row, 5) * 7)
    k = x // 5
    cut_ = 5 * k + int(dice(k, row, 7) * 3) - 1                 # where the joint of this cell lies
    k, a = (k, x - cut_) if x > cut_ else (k - 1, 9)
    ramp = SAND if dice(k, row, 9) > .3 else R["grey"][2:]
    i = (1.7 + 6.0 * p.tone) * len(ramp) / 9 + (dice(k, row, 6) - .5) * 2.4 + (a == 1 and y % 4 == 0) * .8
    if x == cut_ or y % 4 == 3:
        i -= 2.2
    return pick(ramp, i + (dice(p.x, p.y, 2) - .5) - (.6 if p.shade else 0) + (p.up < 1) * 1.4)


def door(ramp, k):
    def paint(p):
        if p.left < 1:
            return (0, 0, 0) if p.side == "R" else ramp[1]
        if p.up < 1:
            return (55, 7, 0)
        if p.right < 1:
            return R["plaster"][5 if p.side == "R" else 4]
        if p.left == 2 and p.down in (6, 7):
            return R["grey"][6 if p.down == 7 else 3]
        return pick(ramp, k + (dice(p.x // 2, 4) > .5) - (p.down < 1))
    return paint


def reeds(p):
    """Straws that stand together."""
    n = dice(p.x, p.y // 4, 3) - .5
    i = 3.4 + p.tone * 8 + n * 3.4 - (p.x % 3 == 0) * 1.8 - (p.right < 1) * 3 - (1 if p.shade else 0)
    return pick(THATCH, i)


def bog(p):
    """Wet ground with a ragged edge."""
    if dice(p.x // 2, p.y, 21) > p.top * 3.4 + .1:
        return None
    n = soft(p.x, p.y, 5, 1.6, 5)
    if p.top > .32 and n > .4:
        return ((67, 67, 79), (71, 75, 83), (95, 99, 111), (147, 155, 163))[min(3, int(dice(p.x // 3, p.y, 6) * 3 + (n > .8)))]
    return pick([(31, 71, 0), (47, 91, 7), (67, 115, 11), (79, 59, 23), (91, 67, 31)], dice(p.x, p.y, 2) * 5)

def crags(p):
    """Rock in hard facets: a light edge at the upper left of each, dark cracks between them."""
    ramp = SAND if dice(p.n, 5) > .35 else R["grey"][1:]
    i = -.6 + 9.4 * p.tone ** 1.25 + (dice(p.n, 6) - .5) * 1.8 + (soft(p.x, p.y, 2.4, 2, 6) - .5) * 1.8 + (dice(p.x, p.y, 2) - .5) * 1.0
    if p.right < 1 or p.down < 1:
        i -= 2.4
    elif p.up < 1 or p.left < 1:
        i += 1.2
    return pick(ramp, i * len(ramp) / 9 - (.8 if p.shade else 0))


def hull(p):
    """The planks of a boat that lies keel up."""
    row = int(p.Z * .62 + 40 + .3 * math.sin(p.x * .13))
    i = 1.0 + 4.6 * p.tone + (dice(p.x // 5, row, 4) - .5) * 1.5 + (dice(p.x, p.y, 8) - .5) * .9
    if p.Z * .62 + 40 - row < .34:
        i -= 1.9
    return pick(OAK if p.tone > .5 else UMBER, i - (1 if p.shade else 0) + (p.up < 1) * 1.6)


def shaft(p):
    """A way into the mountain: black, its floor a little lighter."""
    return R["grey"][1 if p.down < 2 and dice(p.x, p.y) > .4 else 0]

def palisade(p):
    """Trunks side by side with pointed ends."""
    k, n = p.x % 3, dice(p.x // 3, 12)
    if p.up < 1 and k == 2 or p.up == 1 and k == 2 and n > .4:
        return None if p.up < 1 else (55, 7, 0)
    i = .8 + p.tone * 5.2 + (k == 0) * 1.2 - (k == 2) * 2.0 + (n - .5) * 1.8 - (dice(p.x, p.y // 3) < .15) - (1 if p.shade else 0)
    return pick(OAK if n > .3 else UMBER, i + (p.up < 2) * 1.4 - (p.down < 1) * 1.2)


def sand(p):
    """Trodden sand."""
    n = soft(p.x, p.y, 5, 2, 5) * 2.6 + (dice(p.x, p.y, 2) - .5) * 1.5
    return pick([(147, 87, 31), (171, 119, 47), (183, 139, 55), (195, 159, 67), (191, 163, 115), (219, 199, 151)], 1.9 + n - (1.6 if p.shade else 0))

def brook(p):
    """Running water between grass."""
    side = min(p.X + 4, 6 - p.X)
    if side < 1 + dice(p.x, p.y) * 1.6:
        return pick(MOSS, 1 + dice(p.x, p.y, 4) * 5) if dice(p.x, p.y, 9) > .25 else None
    n = soft(p.x, p.y + p.x * .5, 4, 1.4, 6)
    return pick([(51, 51, 59), (0, 47, 123), (71, 75, 83), (0, 71, 147), (95, 99, 111), (0, 91, 163), (119, 127, 135), (199, 207, 215)],
                (4.6 if n > .7 else 3.0 if n > .45 else 1.6) + (dice(p.x, p.y) > .92) * 2.4 - (1.4 if p.shade else 0))

def wall(p):
    """The stones of a fortress in courses, with a jagged top."""
    if p.up < 2 and p.x % 4 < 2 and p.down > 6 and p.over != "yellow":
        return (35, 39, 35)
    y = p.y + (p.x // 2 if p.side == "L" else -(p.x // 3) if p.side == "R" else 0)
    row = y // 3
    k = (p.x + (row & 1) * 2) // 4
    i = {"L": 6.6, "R": 3.6}.get(p.side, 2.0 + p.tone * 6.8) + (dice(k, row, 3) - .5) * 1.8 + (dice(p.x, p.y, 7) - .5) * 1.1
    if y % 3 == 0 or (p.x + (row & 1) * 2) % 4 == 0:
        i -= 1.1
    return pick(R["grey"], i + (p.up < 2) * 1.6 - (1.2 if p.shade else 0) - (p.down < 2) * .6)


def awning(a, b):
    def paint(p):
        n = (p.x + (p.y // 2 if p.side != "R" else 0)) // 4 % 2
        ramp = R[a] if n else R[b]
        return pick(ramp, 2.4 + p.tone * 5.4 + (dice(p.x, p.y, 4) - .5) * .8 - (1.4 if p.shade else 0) - (p.down < 1) * 1.6)
    return paint


def lawn(p):
    """A slope of grass and stones at the foot of a wall."""
    n = dice(p.x, p.y, 4)
    if p.down < 2 and n > .45:
        return pick(SAND, 3 + dice(p.x, p.y, 8) * 5) if n > .6 else None
    return pick([(0, 63, 23), (31, 71, 0), (47, 91, 7), (67, 115, 11), (91, 135, 19), (115, 159, 31), (139, 179, 43)], p.tone * 5.6 + (soft(p.x, p.y, 3, 2, 3) - .5) * 3 + (n - .5) * 1.4)

def slabs(edge):
    """Flat stones on the ground."""
    def paint(p):
        row = (p.y + p.x // 5) // 3
        k = (p.x + row * 3) // 7
        i = 4.6 + (dice(k, row, 3) - .5) * 2.4 + (dice(p.x, p.y, 5) - .5) * 1.2
        if edge and (min(p.left, p.right) < 3 or min(p.up, p.down) < 2) and dice(p.x // 2, p.y, 3) > .55:
            return None
        if (p.y + p.x // 5) % 3 == 0 or (p.x + row * 3) % 7 == 0:
            i -= 1.8
            if dice(p.x, p.y, 9) > .93:
                return MOSS[3]
        return pick(SAND, i - (1.6 if p.shade else 0))
    return paint


def meadow(p):
    n = dice(p.x, p.y, 4)
    return None if n > .42 else pick(R["grass"], 1.5 + n * 9 - (1 if p.shade else 0))


pixels.MATS.update(
    yellow=thatch(THATCH, 4, 10.5), amber=thatch(THATCH, 1.6, 7.6), rust=thatch(RUST, 1.4, 6.6, .8), shakes=thatch(SHAKES, .8, 3.8, .55), drift=thatch(DRIFT, .6, 5.0, .8, None),
    lime=rough(R["plaster"], 5.6, 2.6), rock=rough(R["grey"], 5.2, 3.0, 1.4),
    oak=boards((OAK, 3.8, 1.4), (OAK, 1.9, 0)), umber=boards((UMBER, 4.4, 2.2), (UMBER, 2.2, 1.0)),
    bundle=lambda p: pick(THATCH, 3), straws=lambda p: pick(THATCH, 5 + 6 * dice(p.x, p.y, 3) - (p.down < 1) * 2.5 - (p.right < 1) * 1.6),
    stave=staves, trunks=logs(OAK, 4.0, 2.2), dome=rubble,
    door2=door([(55, 7, 0), (91, 27, 19), (111, 47, 31), (135, 71, 51)], 1.6), hatch=lambda p: (0, 0, 0) if p.up or p.side == "L" else (35, 39, 35),
    stake=lambda p: UMBER[5 if p.left < 1 else 2], reeds=reeds, bog=bog, sod=lambda p: pick(MOSS, 1.5 + p.tone * 3.6 + (dice(p.x, p.y, 3) - .5) * 3),
    slabs=slabs(True), slabs2=slabs(False), lawn2=meadow, wall=wall, redcloth=awning("red", "linen"), bluecloth=awning("water", "linen"), lawn=lawn, mossy=thatch([(0, 63, 23), (31, 71, 0), (47, 91, 7), (67, 115, 11), (91, 135, 19), (115, 159, 31), (139, 179, 43), (167, 203, 59)], 1.2, 5.6, .8),
    brook=brook, rubble2=rubble, palisade=palisade, sand=sand, crag=crags, hull=hull, shaft=shaft, timber=pixels.ramped("tan", 1, 6, .6, (2, 3)), oldtimber=pixels.ramped("wood", 0, 6, .6, (2, 3)),
    white=pixels.ramped("plaster", 4, 8, .6), char=pixels.ramped("coal", 0, 6, .9), soot=lambda p: (0, 0, 0),
)
pixels.ROOFS |= {"mossy", "yellow", "amber", "rust", "shakes", "drift"}


def ivy(c, x, y, w, h, seed=0, climb=0, flowers=None):
    """A bush at the foot of a wall, light at the upper left, nearly black at the lower right; `climb`: how far a thin shoot goes up."""
    for j in range(h + climb):
        for i in range(-w, w + 1):
            if j < h:
                d = (abs(i) / (w * (1.35 - .8 * j / h))) ** 2 + (j / (h * 1.05)) ** 3 * .8
            else:
                d = .2 + abs(i - round(1.4 * math.sin(j * .7))) * .55
            if d > .72 + dice(x + i, j, seed) * .5:
                continue
            a, b = x + i, y - j
            if 0 <= a < c.w and 0 <= b < c.h:
                t = 3.0 - i / w * 1.7 + (j / h - .5) * 1.6 + (dice(i, j, seed + 9) - .5) * 3.4
                rgb = pick(MOSS, t)
                if flowers and dice(i, j, seed + 3) > .78:
                    rgb = flowers[int(dice(i, j, 5) * len(flowers))]
                c.rgb[b, a], c.solid[b, a], c.what[b, a] = rgb, True, "bush"


def hole(c, ridge):
    """The smoke hole at a place of the ridge that runs to the right."""
    x, y = [int(v) for v in c.project(ridge)]
    for i in range(5):
        b = y - (i + 1) // 3
        for j in range(1, 3 if i in (1, 2, 3) else 2):
            c.rgb[b + j, x + i], c.what[b + j, x + i] = (0, 0, 0), "stamp"


def at(c, x, y, z=0):
    return [int(v) for v in c.project((x, y, z))]


def grass(c, spots, seed=0):
    for x, y in spots:
        for i in range(3):
            if dice(x, i, seed) > .3:
                c.stamp(x + i, y - (dice(x, i, 4) > .5), ["g" if dice(i, y) > .5 else "G"], dict(g=(15, 111, 19), G=(0, 63, 23)), "bush")


def reedyard():
    """Where reed is grown for thatching: a low cottage with a deep yellow roof, sheaves tied and set up at its wall, a wet bed
    where the reed still stands."""
    m = Model()
    m.box(4, 0, 0, 38, 22, 17, "lime", "lime", None)
    m.gable_x(4, 0, 38, 22, 17, 15, "yellow", "umber", 3.4, 3)
    m.box(8, -6, 0, 24, 6, 15, "lime", "lime", None)
    m.gable_y(8, -6, 24, 11, 15, 12, "yellow", "umber", 3, 2.6)
    m.on_wall(False, -6, 13, 0, 7, 13, "door2")
    m.on_wall(True, 4, 8, 8, 6, 6, "hatch")
    # an open shed at the right with cut reed in it
    m.box(38, 4, 0, 53, 20, 13, None, "soot", None)
    for i, z in enumerate((0, 0, 0, 1, 1)):
        k = (39.6, 44.2, 48.8, 41.9, 46.5)[i]
        m.tube([(k, 3.4, 2.4 + z * 4.2), (k, 14, 2.4 + z * 4.2)], 2.3, "bundle", 12, 1.2)
        m.face([(k + 1.8 * math.cos(t), 3.1, 2.4 + z * 4.2 + 2.1 * math.sin(t)) for t in [2 * math.pi * q / 12 for q in range(12)]], "straws", 1.4)
    for k in (39, 51):
        m.on_wall(False, 2.4, k, 0, 1.8, 12.4, "stake", 0, 1.7)
    m.face([(37.4, 0.6, 12), (55, 0.6, 12), (55, 21, 22), (37.4, 21, 22)], "amber")
    sheaves = (28.4, -3.2, 3.8, 14), (35, -3.0, 4.0, 15.6)
    for x, y, r, h in sheaves:
        m.lathe(x, y, [(r, 0), (r * .78, h * .45), (r * .5, h * .62), (r * .84, h * .86), (r * .5, h)], "reeds", 30)
    bed = (-11, 9)
    m.face(m.ring(*bed, 0, 17, 28), "bog", 1)
    m.frame_box(4, 0, 38, 22, 17)
    m.beam((4, 0, 17), (4, 11, 32), (4, 22, 17)), m.beam((38, 0, 17), (38, 11, 32), (38, 22, 17)), m.beam((4, 11, 32), (38, 11, 32))
    c = Canvas(m, 112, 80, (46, 64)).paint()
    rope = dict(k=(91, 47, 19), l=(139, 99, 55))
    for x, y, r, h in sheaves:
        a, b = at(c, x, y, h * .62)
        for i in range(-2, 3):
            c.stamp(a + i, b + (abs(i) < 2), ["l" if i < 0 else "k"], rope)
    # what still stands in the water; the far ones first
    stems = sorted(((bed[0] + (dice(k, 1) - .5) * 17, bed[1] + (dice(k, 2) - .5) * 13, k) for k in range(46)), key=lambda q: -q[0] - q[1])
    for u, v, k in stems:
        a, b = at(c, u, v)
        h = 7 + int(dice(k, 3) * 7)
        lean = dice(k, 4) - .5
        for j in range(h):
            t = j / h
            col = pick([(31, 71, 0), (47, 91, 7), (91, 135, 19), (139, 179, 43), (195, 159, 67), (219, 195, 87)], t * 4.4 + dice(k, 5) * 1.4 - .4 * (k % 3 == 0))
            c.stamp(a + round(lean * t * 3), b - j, ["x"], dict(x=col), "bush")
        if dice(k, 6) > .5:
            c.stamp(a + round(lean * 3), b - h - 1, ["b", "b", "c"], dict(b=(91, 47, 19), c=(123, 87, 71)), "bush")
    ivy(c, *at(c, 4, 25), 4, 6, 3)
    hole(c, (23, 11, 32))
    ivy(c, *at(c, 7, -3), 3, 6, 9, 0, [(243, 235, 111), (219, 127, 43)])
    grass(c, (at(c, 27, -7), at(c, 38, -3)))
    return c, {}


def limekiln():
    """A round kiln of heavy stones with a glowing mouth, built against the burner's house with its grey shakes; white lime in a
    heap, blocks to be burnt, charcoal."""
    m = Model()
    m.box(8, 8, 0, 42, 30, 19, "lime", "lime", None)
    m.gable_x(8, 8, 42, 30, 19, 14, "amber", "umber", 3, 2.6)
    m.box(42, 12, 0, 56, 26, 10, None, "logends", None)
    m.on_wall(False, 10, 53.6, 0, 1.8, 11, "stake", 0, 1.7)
    m.face([(41.6, 8, 11), (58, 8, 11), (58, 28, 20), (41.6, 28, 20)], "yellow")
    m.on_wall(False, 8, 25, 0, 7, 15, "door2")
    m.on_wall(False, 8, 35, 7, 4, 6, "hatch")
    x, y = 3, 8
    m.lathe(x, y, [(14.5, 0), (13.8, 7), (12, 15), (9.6, 22), (8.6, 25)], "dome", 52)
    m.lathe(x, y, [(9.6, 24.6), (9.6, 27)], "dome", 52)
    m.face(m.ring(x, y, 27.1, 7.6, 32), "soot", 1.2)
    m.frame_box(8, 8, 42, 30, 19)
    m.beam((8, 8, 19), (8, 19, 33), (8, 30, 19)), m.beam((42, 8, 19), (42, 19, 33), (42, 30, 19)), m.beam((8, 19, 33), (42, 19, 33))
    m.beam((-6, 0, 0), (-6, 0, 14)), m.beam((8, -4, 0), (8, -4, 14)), m.beam((-6, 0, 14), (8, -4, 14))
    c = Canvas(m, 108, 84, (44, 66)).paint()
    ax, ay = at(c, x, y)
    glow = dict(k=(0, 0, 0), K=(35, 39, 35), d=(91, 27, 19), r=(159, 75, 0), o=(219, 127, 43), y=(255, 219, 23), Y=(255, 255, 0),
                s=(179, 167, 151), S=(115, 103, 87), t=(219, 211, 199))
    mouth = ["...ttsS...", "..tkkkkS..", ".tkkkkkkS.", "tkkkdddkkS", "skdrrrrdkS", "sdrooyorKS", "sroyyYyorS", "srYYyYYyoS"]
    c.stamp(ax - 6, ay - 2, mouth, glow, "fire")
    for i, q in enumerate(((-3, 6), (-1, 7), (1, 6), (2, 7), (4, 6), (0, 8))):    # a warm shine before it
        c.stamp(ax + q[0], ay + q[1], ["orroro"[i]], glow, "fire")
    heap(c, *at(c, 17, -3), 9, 7, [(135, 123, 107), (159, 147, 131), (199, 191, 175), (219, 211, 199), (243, 235, 223), (255, 251, 243)], 3)
    heap(c, *at(c, 0, 25), 7, 6, [(0, 0, 0), (0, 0, 0), (35, 39, 35), (55, 63, 55), (107, 111, 107)], 5)
    block = dict(a=(183, 187, 183), b=(131, 139, 131), c=(79, 87, 79), d=(55, 63, 55))
    u, v = at(c, 36, 4)
    for i, j in ((-1, 0), (6, -1), (2, -4)):
        c.stamp(u + i, v - 4 + j, ["..aaa.", ".aaabc", "bbbbcc", "bbbbcd", ".bbcd."], block)
    ivy(c, *at(c, 8, 32), 4, 7, 2, 4)
    hole(c, (28, 19, 33))
    grass(c, (at(c, -6, 4), at(c, 8, -5)))
    return c, dict(smoke=(ax, ay - 30))


def heap(c, x, y, w, h, ramp, seed):
    """Something poured out: `x`, `y` the middle of its foot."""
    for i in range(-w, w + 1):
        top = h * (1 - (abs(i) / w) ** 1.5) + (dice(i // 2, seed) - .5) * 1.6
        for j in range(-int(2.4 * (1 - (i / w) ** 2)), int(top) + 1):
            t = .56 - i / w * .4 + j / h * .18 + (dice(x + i, j, seed) - .5) * .55
            c.stamp(x + i, y - j, ["x"], dict(x=pick(ramp, t * len(ramp))), "stamp")


def tavern():
    """A hall of boards with a rust-brown thatch and dragon heads at its ridge; a sign with a mug and a loaf, a table with
    a bench before it, a joint of meat over a fire."""
    m = Model()
    m.box(4, 0, 0, 43, 25, 20, "stave", "stave", None)
    m.gable_x(4, 0, 43, 25, 20, 17, "rust", "umber", 3.6, 3)
    m.box(9, -7, 0, 25, 4, 16, "stave", "stave", None)
    m.gable_y(9, -7, 25, 13, 16, 12, "amber", "umber", 3, 2.6)
    m.on_wall(False, -7, 13, 0, 8, 14.5, "door2")
    m.on_wall(False, 0, 32, 8, 6, 6, "hatch")
    for k in (.2, 37.6):
        m.on_wall(False, 0, 4 + k, 0, 1.6, 20, "stake", .2, 1.4)
    m.on_wall(True, 4, 9, 8, 7, 7, "hatch")
    # the kitchen of stone at the back left
    m.box(9, 25, 0, 32, 38, 13, "lime", "lime", None)
    m.gable_x(9, 25, 32, 38, 13, 9, "amber", "umber", 2.6, 2.4)
    m.frame_box(4, 0, 43, 25, 20)
    m.beam((4, 0, 20), (4, 12.5, 37), (4, 25, 20)), m.beam((43, 0, 20), (43, 12.5, 37), (43, 25, 20)), m.beam((4, 12.5, 37), (43, 12.5, 37))
    m.frame_box(9, 25, 32, 38, 13)
    c = Canvas(m, 112, 90, (50, 74)).paint()
    w = dict(a=(219, 199, 151), b=(167, 131, 83), c=(139, 99, 55), d=(115, 71, 35), k=(91, 47, 19), K=(55, 7, 0), x=(0, 0, 0))
    p = at(c, 1, 12.5, 37)
    c.stamp(p[0] - 5, p[1] - 5, [".aa...", "aabb..", "a.bcb.", "...bck", "..abck", ".abbck"], w)
    p = at(c, 44, 12.5, 37)
    c.stamp(p[0] - 1, p[1] - 6, ["..aa.", ".abbc", ".bc.c", "abc..", "bck..", "bck..", "ck..."], w)
    # the sign on an arm at the gable
    s = dict(w, W=(243, 235, 223), g=(159, 163, 159), G=(55, 63, 55), y=(255, 191, 51), o=(219, 127, 43), r=(159, 75, 0), m=(183, 139, 55))
    p = at(c, 4, 22, 21)
    c.stamp(p[0] - 5, p[1] - 3, ["...aabbcc", "aabbk..k.", "bGGGGGGGk", "bGWWGGGGk", "bGyoGmmGk", "bGyooymmk", "bGyoGmmrk", "ckkkkkkkK"], s)
    # table and bench
    t = dict(w, W=(243, 235, 223), g=(159, 163, 159), o=(219, 127, 43), y=(255, 191, 51))
    u, v = at(c, 34, -7)
    c.stamp(u, v - 7, ["..........aab.", ".......aabbbbb", "....aabbbbbbcK", ".aabbbbbbbcK.K", "bbbbbbbcckK..K", "KbbbcckK...K..", "K.K...K....K..", "K.....K......."], t)
    c.stamp(u + 4, v - 8, ["W.", "yb", "ob"], t)
    c.stamp(u + 9, v - 10, ["W.", "yb", "ob"], t)
    c.stamp(u + 1, v + 1, ["........aab", ".....aabbcK", "..aabbbcK.K", "bbbbccK....", "KbcKK......", "K..K......."], t)
    # the joint over the fire
    f = dict(w, r=(159, 75, 0), o=(219, 127, 43), y=(255, 219, 23), Y=(255, 255, 0), m=(135, 71, 51), M=(159, 99, 71), n=(183, 131, 99), g=(107, 111, 107), G=(55, 63, 55), h=(183, 187, 183))
    u, v = at(c, -6, 13)
    c.stamp(u - 8, v - 8, ["k...........k", "bk..MMn....bk", "bkkMmMnMkkkbk", "bKMmmMMmm..bK", "b..mKmmK...b.", "b....r.....b.", "b...ryr....b.", "b..royyo...b.", "K..oyYyor..K.", "..gKoooKgG...", ".hggKKKKggG..", "..gG...gG...."], f, "fire")
    ivy(c, *at(c, 44, 0), 4, 9, 4, 7)
    ivy(c, *at(c, 9, 39), 3, 5, 6)
    hole(c, (27, 12.5, 37))
    ivy(c, *at(c, 8, -4), 3, 5, 8, 0, [(223, 99, 99), (195, 35, 35)])
    grass(c, (at(c, 3, -2), at(c, 28, -4)))
    return c, dict(smoke=(72, 26))

def crag(m, x, y, r, h, seed, z=0, mat="crag"):
    """A rock with a few flat sides; `r` in pixels."""
    n = 6 + int(dice(seed, 1) * 2)
    turn = dice(seed, 2)
    low = [(x + r * (.85 + .35 * dice(seed, k, 3)) * math.cos(2 * math.pi * (k / n + turn)) / 1.291,
            y + r * (.85 + .35 * dice(seed, k, 3)) * math.sin(2 * math.pi * (k / n + turn)) / 1.581, z) for k in range(n)]
    lean = ((dice(seed, 4) - .5) * r * .4, (dice(seed, 5) - .5) * r * .4)
    top = [(x + (a - x) * (.42 + .2 * dice(seed, k, 6)) + lean[0], y + (b - y) * (.42 + .2 * dice(seed, k, 6)) + lean[1], z + h * (.72 + .28 * dice(seed, k, 7)))
           for k, (a, b, _) in enumerate(low)]
    for k in range(n):
        j = (k + 1) % n
        m.face([low[k], low[j], top[j]], mat, 1.0, None)
        m.face([low[k], top[j], top[k]], mat, 1.0, None)
    mid = (x + lean[0], y + lean[1], z + h)
    for k in range(n):
        m.face([top[k], top[(k + 1) % n], mid], mat, 1.0, None)


SPEAR = ["w.", "Ww", "wk", ".b", ".b", ".b", ".b", ".b", ".b", ".b", ".b"]


def charcoal():
    """The clamp smokes under earth before a hut of logs; wood is stacked at its wall, coal lies in a basket."""
    m = Model()
    m.box(12, 12, 0, 44, 33, 17, "trunks", "trunks", None)
    m.gable_x(12, 12, 44, 33, 17, 14, "rust", "umber", 3.2, 3)
    m.on_wall(False, 12, 24, 0, 7, 13.5, "door2")
    m.on_wall(True, 12, 20, 8, 6, 6, "hatch")
    # wood for the next clamp, below a roof of its own
    m.box(44, 14, 0, 58, 26, 10, None, "logends", None)
    m.on_wall(False, 11.4, 56, 0, 1.8, 11, "stake", 0, 1.7)
    m.face([(43.6, 9.4, 11), (60, 9.4, 11), (60, 28, 19.5), (43.6, 28, 19.5)], "amber")
    x, y = 3, 11
    m.lathe(x, y, [(17.4, 0), (16.8, 5.6)], "billets", 52)
    m.lathe(x, y, [(17, 5.4), (15.8, 9), (13, 14.4), (9, 18.4), (3, 20.6)], "turf", 52)
    m.lathe(x, y, [(3.2, 20), (2.6, 21.4)], "turf", 20, 1.2, "black")
    m.frame_box(12, 12, 44, 33, 17)
    m.beam((12, 12, 17), (12, 22.5, 31), (12, 33, 17)), m.beam((44, 12, 17), (44, 22.5, 31), (44, 33, 17)), m.beam((12, 22.5, 31), (44, 22.5, 31))
    m.beam((-10, 4, 0), (12, 10, 0)), m.beam((-8, 14, 0), (8, 2, 0))
    c = Canvas(m, 116, 84, (48, 68)).paint()
    ember = dict(r=(159, 75, 0), y=(251, 159, 75), k=(55, 7, 0))
    ax, ay = at(c, x, y)
    for a, b in ((-9, -1), (3, 1), (11, -3)):
        c.stamp(ax + a, ay + b, ["kr", "ry"], ember, "fire")
    heap(c, *at(c, 26, -3), 7, 5, [(0, 0, 0), (0, 0, 0), (35, 39, 35), (55, 63, 55), (107, 111, 107)], 5)
    p = dict(roman2.WOOD, h=(107, 111, 107), y=(159, 163, 159), K=(0, 0, 0))
    u, v = at(c, 37, 3)
    c.stamp(u - 2, v - 8, roman2.COAL, p)
    ivy(c, *at(c, 12, 35), 4, 7, 3)
    ivy(c, *at(c, 45, 11), 3, 5, 8)
    hole(c, (30, 22.5, 31))
    grass(c, (at(c, 14, -5), at(c, -7, 2)))
    return c, dict(smoke=(ax, ay - 23))


def barracks():
    """Where recruits become soldiers: a long hall of stone under a hipped roof, round shields on its wall, spears against
    it, a post with a helmet to strike at."""
    m = Model()
    m.box(2, 0, 0, 44, 29, 20, "rock", "rock", None)
    m.hip(2, 0, 44, 29, 20, 17, "amber", 2.4)
    m.box(15, -6, 0, 29, 4, 16, "umber", "umber", None)
    m.gable_y(15, -6, 29, 14, 16, 11, "yellow", "umber", 3, 2.6)
    m.on_wall(False, -6, 18.4, 0, 7.4, 13.6, "door2")
    m.frame_box(2, 0, 44, 29, 20)
    for p, q in (((2, 0), (16.5, 14.5)), ((2, 29), (16.5, 14.5)), ((44, 0), (29.5, 14.5)), ((44, 29), (29.5, 14.5))):
        m.beam((*p, 20), (*q, 37))
    m.beam((16.5, 14.5, 37), (29.5, 14.5, 37))
    c = Canvas(m, 116, 90, (52, 70)).paint()
    w = dict(a=(219, 199, 151), b=(167, 131, 83), c=(139, 99, 55), d=(115, 71, 35), k=(91, 47, 19), K=(55, 7, 0), x=(0, 0, 0))
    s = dict(w, g=(79, 87, 79), G=(35, 39, 35), h=(159, 163, 159), H=(239, 251, 255), r=(171, 79, 67), R=(131, 39, 31), D=(91, 15, 7), y=(243, 235, 111), Y=(195, 159, 67), Z=(147, 87, 31),
             t=(31, 71, 0), u=(47, 91, 7), v=(0, 91, 163), V=(0, 47, 123), z=(0, 143, 195))
    shapes = ["..bbbb..", ".brrRRk.", "brryyRDk", "bryHhYDk", "brRhgYDk", "bRRYYDDk", ".kDDDDk.", "..kkkk.."]
    others = {"r": "y", "R": "Y", "D": "Z", "y": "r", "Y": "R"}
    for i, k in enumerate((5.5, 14.5, 23.5)):
        u, v = at(c, 2, k, 11)
        c.stamp(u - 4, v - 4, shapes if i != 1 else ["".join(others.get(q, q) for q in row) for row in shapes], s)
    # spears against the wall beside the door
    f = dict(w, w=(159, 163, 159), W=(239, 251, 255))
    for k, d in ((33, 0), (35.4, 1), (38, 0)):
        u, v = at(c, k, -2, 0)
        c.stamp(u, v - 19 + d, ["W.", "ww", "wk", ".b", ".b", ".b", "bk", "b.", "b.", "bk", "b.", "b.", "b.", "bk", "b.", "b.", "k."], f)
    # the post with a helmet, a red coat and a shield of its own
    u, v = at(c, -9, 1)
    c.stamp(u - 6, v - 18, ["....hHh......", "...hHHhg.....", "...hhggG.....", "...gxGxG.....", "....bbk......", "...rrrRRR....", "..rrrRRRDD...", ".brrrrRRDDb..", "bb.rrRRRD.bbb",
                             "...yYYYYZ....", "...rrRRRD....", "...rrRRRD....", "...r.abkD....", ".....abk.....", ".....abk.....", ".....abk.....", "...uuabkt....", "..uuttKKtt..."], s)
    ivy(c, *at(c, 45, 0), 4, 8, 4, 5)
    ivy(c, *at(c, 2, 31), 3, 6, 6)
    grass(c, (at(c, 28, -9), at(c, 10, -5)))
    return c, {}


def scouthut():
    """A cottage with a lookout built onto it: four posts, a platform with a rail under a small pointed roof, a ladder."""
    m = Model()
    m.box(14, 0, 0, 44, 21, 15, "lime", "lime", None)
    m.gable_x(14, 0, 44, 21, 15, 14, "amber", "umber", 3.2, 3)
    m.on_wall(False, 0, 20, 0, 7, 13, "door2")
    m.on_wall(False, 0, 34, 6, 6, 6, "hatch")
    # the lookout at the left end, on a foot of stone
    x0, y0, x1, y1, z = -3, 5, 13, 20, 35
    m.box(x0, y0, 0, x1, y1, 11, "rock", "rock", "rock")
    for x, y in ((x0 + 1, y0 + 1), (x1 - 1, y0 + 1), (x0 + 1, y1 - 1), (x1 - 1, y1 - 1)):
        m.tube([(x, y, 11), (x, y, z + 14)], 1.15, "timber", 6, 1.7)
    for p, q in (((x0 + 1, y0 + 1, 12), (x1 - 1, y0 + 1, z - 3)), ((x0 + 1, y1 - 1, 12), (x0 + 1, y0 + 1, z - 3))):
        m.tube([p, q], .8, "timber", 6, 1.7)
    m.box(x0 - 1.4, y0 - 1.4, z, x1 + 1.4, y1 + 1.4, z + 8, "umber", "umber", "black", 1.2)
    m.hip(x0, y0, x1, y1, z + 15, 13, "yellow", 2.8)
    m.frame_box(14, 0, 44, 21, 15)
    m.beam((14, 0, 15), (14, 10.5, 29), (14, 21, 15)), m.beam((44, 0, 15), (44, 10.5, 29), (44, 21, 15)), m.beam((14, 10.5, 29), (44, 10.5, 29))
    m.frame_box(x0, y0, x1, y1, z)
    c = Canvas(m, 108, 104, (48, 80)).paint()
    w = dict(a=(219, 199, 151), b=(167, 131, 83), c=(139, 99, 55), k=(91, 47, 19), K=(55, 7, 0))
    # the ladder leans at the light side
    u, v = at(c, x0 - 7, y0 + 5, 0)
    top = at(c, x0 - 2, y0 + 5, z + 1)
    n = v - top[1]
    for j in range(n + 1):
        x = round(u + (top[0] - u) * j / n)
        c.stamp(x, v - j, ["a...b"] if j % 4 else ["abbkb"], w)
    # a horn below the eaves, a bundle for the way at the wall
    f = dict(w, m=(87, 51, 39), n=(123, 87, 71), o=(163, 135, 115), h=(243, 235, 223), H=(199, 191, 175), g=(79, 87, 79), r=(151, 59, 47), R=(111, 27, 15))
    u, v = at(c, 30, -1, 8)
    c.stamp(u - 1, v - 2, ["k...k", "hH.gH", ".hHHg", "..Hg."], f)
    u, v = at(c, 40, -4)
    c.stamp(u - 4, v - 7, ["..onnm..", ".rrrrRR.", "onnnmmmk", "onnnmmmk", "rrrrRRRK", "onnnmmmk", ".nnmmmk."], f)
    ivy(c, *at(c, x0, y1 + 2), 4, 7, 3)
    ivy(c, *at(c, 45, 1), 3, 7, 9, 4)
    hole(c, (32, 10.5, 29))
    grass(c, (at(c, 14, -5), at(c, -8, 6)))
    return c, {}


def deepmine():
    """A shaft that goes deeper than others: a frame of beams with a wheel over it stands on the rocks, ropes run down into it;
    a gate of beams, a cart with ore."""
    m = Model()
    rocks = ((-6, 22, 9, 9), (6, 32, 12, 17), (22, 34, 12, 20), (38, 28, 11, 15), (48, 16, 9, 9), (2, 14, 11, 13), (14, 22, 14, 22), (30, 20, 13, 21),
             (42, 10, 9, 9), (6, 4, 8, 7), (32, 6, 8, 12), (13, 8, 7, 12), (-8, 10, 6, 4))
    for i, (x, y, r, h) in enumerate(rocks):
        crag(m, x, y, r, h, i + 3)
    # the gate
    m.on_wall(False, 1.5, 17, 0, 11, 14.5, "shaft", 0, 2)
    for x in (16.4, 28):
        m.tube([(x, .6, 0), (x, .6, 15)], 1.4, "timber", 6, 2)
    m.tube([(14.6, .4, 15.4), (30.4, .4, 15.4)], 1.5, "timber", 6, 2)
    # the frame over the shaft
    top = (22, 17, 53)
    for x, y in ((12, 9), (32, 9), (12, 27), (32, 27)):
        m.tube([(x, y, 14), (top[0] + (x - 22) * .22, top[1] + (y - 18) * .2, 50)], 1.3, "timber", 6, 1.6)
    for z, q in ((26, .74), (39, .46)):
        m.tube([(22 - 10 * q, 18 - 9 * q, z), (22 + 10 * q, 18 - 9 * q, z)], 1, "timber", 6, 1.6)
        m.tube([(22 - 10 * q, 18 - 9 * q, z), (22 - 10 * q, 18 + 9 * q, z)], 1, "timber", 6, 1.6)
    m.frame_box(12, 4, 34, 26, 16)
    for x, y in ((12, 4), (34, 4), (12, 26), (34, 26)):
        m.beam((x, y, 16), (23 + (x - 23) * .2, 15 + (y - 15) * .2, 50))
    m.beam((18, 11, 50), (28, 11, 50)), m.beam((18, 11, 50), (18, 19, 50))
    c = Canvas(m, 112, 104, (46, 88)).paint()
    w = dict(a=(219, 199, 151), b=(167, 131, 83), c=(139, 99, 55), k=(91, 47, 19), K=(55, 7, 0), x=(0, 0, 0), g=(79, 87, 79), G=(35, 39, 35), h=(159, 163, 159), H=(211, 215, 211))
    u, v = at(c, 22, 17, 52)
    c.stamp(u - 6, v - 7, ["....aaaab....", "..aab.k.bbk..", ".ab..kak..bk.", ".a.k..k..k.k.", "ab..k.k.k..bk", "a....kck....k", "aaaaackckbbbk", "b....kck....k", "bb..k.k.k..kk", ".b.k..k..k.k.", ".bk..kbk..kk.", "..bkk.k.kkK..", "....kkkkK...."], w)
    for j in range(7, 34):
        c.stamp(u - (j % 2), v + j - 1, ["k" if j % 3 else "c"], w) if c.what[v + j - 1, u] != "timber" else None
    # a cart on its way out
    u, v = at(c, 25, -8)
    o = dict(w, r=(151, 59, 47), R=(111, 27, 15), y=(211, 131, 115), n=(75, 79, 75))
    c.stamp(u - 6, v - 9, ["...yrrRr.....", "..yrryrRRr...", "bbabbbbbbbkk.", "bccbccbcckkK.", ".bccbccbckkK.", ".kkkkkkkkkK..", "..hgG..hgG...", ".hgGg.hgGg...", ".gG.G.gG.G...", "..GG...GG...."], o)
    for x, y, s in ((-9, 16, 3), (50, 10, 5), (0, 34, 8)):
        ivy(c, *at(c, x, y), 5, 7, s)
    grass(c, (at(c, 10, -4), at(c, 38, 0), at(c, -9, 6)))
    return c, {}

def arc(m, x, y, low, high, a0, a1, mat, n=24, weight=1.0):
    """A piece of something round between two rings, each (radius, z); angles in turns."""
    g = ("round", m.part())
    def ring(r, z, t):
        return x + r * math.cos(2 * math.pi * t) / 1.291, y + r * math.sin(2 * math.pi * t) / 1.581, z
    for i in range(n):
        a, b = a0 + (a1 - a0) * i / n, a0 + (a1 - a0) * (i + 1) / n
        m.face([ring(*low, a), ring(*low, b), ring(*high, b), ring(*high, a)], mat, weight, g)


def dragon(c, x, y, left):
    """A carved head at the end of a beam."""
    w = dict(a=(219, 199, 151), b=(167, 131, 83), c=(139, 99, 55), k=(91, 47, 19), K=(55, 7, 0))
    rows = [".aa...", "aabb..", "a.bcb.", "...bck", "..abck", ".abbck"] if left else ["..aa.", ".abbc", ".bc.c", "abc..", "bck..", "bck..", "ck..."]
    c.stamp(x, y, rows, w)


def battlearena():
    """A ring of trunks around sand, a stand under a thatched roof round its back, a gate with a dragon's head, shields on the
    trunks, two axes on the sand."""
    m = Model()
    x, y, r = 24, 21, 42
    m.lathe(x, y, [(r + 3, 0), (r + 1, 3)], "rubble2", 72)
    m.lathe(x, y, [(r, 2), (r, 13)], "palisade", 72)
    m.face(m.ring(x, y, 1, r - 1, 60), "sand")
    arc(m, x, y, (r - 9, 1), (r - 9, 5), -.02, .52, "oldtimber", 40)
    arc(m, x, y, (r - 9, 5), (r - 5, 5), -.02, .52, "timber", 40)
    arc(m, x, y, (r - 5, 5), (r - 5, 18), -.02, .52, "soot", 40)
    for k in range(8):                               # posts, and the roof they carry
        t = -.02 + .54 * k / 7
        p = x + (r - 9.6) * math.cos(2 * math.pi * t) / 1.291, y + (r - 9.6) * math.sin(2 * math.pi * t) / 1.581
        m.tube([(*p, 1), (*p, 17)], 1.1, "timber", 6, 1.7)
    arc(m, x, y, (r - 12, 15.4), (r - 3.4, 26), -.04, .54, "amber", 40)
    arc(m, x, y, (r + 4, 17), (r - 3.4, 26), -.04, .54, "yellow", 40)
    # the gate
    m.box(17, -9, 0, 33, -1, 17, "umber", "umber", None)
    m.gable_y(17, -9, 33, 2, 17, 11, "yellow", "umber", 3, 2.6)
    m.on_wall(False, -9, 20.6, 0, 9, 14.6, "door2")
    for t in range(24):
        a, b = t / 24 * 2 * math.pi, (t + 1) / 24 * 2 * math.pi
        p, q = [(x + r * math.cos(v) / 1.291, y + r * math.sin(v) / 1.581) for v in (a, b)]
        m.beam((*p, 0), (*q, 0)), m.beam((*p, 12), (*q, 12))
        if t % 2 == 0:
            m.beam((*p, 0), (*p, 12))
    m.floor.append(m.ring(x, y, 0, r - 2, 40))
    for t in range(-1, 14):
        v = t / 24 * 2 * math.pi
        m.beam((x + (r - 10) * math.cos(v) / 1.291, y + (r - 10) * math.sin(v) / 1.581, 16), (x + (r - 3) * math.cos(v) / 1.291, y + (r - 3) * math.sin(v) / 1.581, 26))
    m.frame_gable_y(17, -9, 33, -1, 17, 11)
    c = Canvas(m, 124, 98, (54, 72)).paint()
    s = dict(g=(79, 87, 79), G=(35, 39, 35), h=(159, 163, 159), H=(239, 251, 255), r=(171, 79, 67), R=(131, 39, 31), D=(91, 15, 7), y=(243, 235, 111), Y=(195, 159, 67), Z=(147, 87, 31),
             b=(167, 131, 83), k=(91, 47, 19), K=(55, 7, 0), a=(219, 199, 151), v=(0, 91, 163), V=(0, 47, 123), z=(0, 143, 195))
    red = ["..bbbb..", ".brrRRk.", "brryyRDk", "bryHhYDk", "brRhgYDk", "bRRYYDDk", ".kDDDDk.", "..kkkk.."]
    blue = [q.translate(str.maketrans("rRD", "zvV")) for q in red]
    for i, t in enumerate((.53, .59, .65)):
        u, v = at(c, x + r * math.cos(2 * math.pi * t) / 1.291, y + r * math.sin(2 * math.pi * t) / 1.581, 6.4)
        c.stamp(u - 4, v - 4, blue if i == 1 else red, s)
    dragon(c, *[v + d for v, d in zip(at(c, 25, -11.6, 28), (-6, -5))], True)
    # two who strike at each other's shields are not there yet: their things lie on the sand
    u, v = at(c, x - 4, y - 1)
    c.stamp(u - 5, v - 7, ["...a......h.", "...ab....hh.", "..hhb...hhk.", ".hhkk..bhk..", "..k.ab.bk...", ".....abb....", ".....bab....", "....bk.ab...", "...bk...ab..", "..bk.....k.."], s)
    u, v = at(c, x + 10, y + 1)
    c.stamp(u - 4, v - 3, [".brryRk.", "bryHhYDk", "bRRyYDDk", ".kkkkkk."], s)
    ivy(c, *at(c, x - r / 1.291 - 1, y + 4), 4, 6, 3)
    ivy(c, *at(c, 47, 2), 5, 7, 8)
    grass(c, (at(c, 8, -8), at(c, 36, -9), at(c, -10, 6)))
    return c, {}


def trainingcamp():
    """A long hall, and before it a yard with a fence: a figure of straw to strike at, a target for the axes, stones to lift."""
    m = Model()
    m.box(14, 14, 0, 56, 39, 20, "stave", "stave", None)
    m.gable_x(14, 14, 56, 39, 20, 18, "drift", "umber", 3.6, 3)
    m.box(30, 7, 0, 46, 18, 16, "stave", "stave", None)
    m.gable_y(30, 7, 46, 28, 16, 12, "amber", "umber", 3, 2.6)
    m.on_wall(False, 7, 34.4, 0, 8, 14.5, "door2")
    m.on_wall(True, 14, 23, 9, 7, 7, "hatch")
    m.face([(-10, -8, 0), (27, -8, 0), (30, 4, 0), (30, 13, 0), (14, 13, 0), (12, 38, 0), (-10, 38, 0)], "sand")
    m.frame_box(14, 14, 56, 39, 20)
    m.beam((14, 14, 20), (14, 26.5, 38), (14, 39, 20)), m.beam((56, 14, 20), (56, 26.5, 38), (56, 39, 20)), m.beam((14, 26.5, 38), (56, 26.5, 38))
    m.frame_gable_y(30, 7, 46, 14, 16, 12)
    # the fence
    posts = [(-10, 38), (-10, 28), (-10, 18), (-10, 8), (-10, -8)], [(-10, -8), (0, -8), (10, -8), (19, -8)]
    for line in posts:
        for q in line:
            m.tube([(*q, 0), (*q, 9)], 1, "timber", 6, 1.8)
        for z in (3.6, 7.4):
            m.tube([(*line[0], z), (*line[-1], z)], .7, "oldtimber", 6, 1.9)
    c = Canvas(m, 128, 102, (60, 78)).paint()
    w = dict(a=(219, 199, 151), b=(167, 131, 83), c=(139, 99, 55), k=(91, 47, 19), K=(55, 7, 0), h=(159, 163, 159), H=(239, 251, 255), g=(107, 111, 107), G=(55, 63, 55), r=(171, 79, 67), R=(131, 39, 31),
             D=(91, 15, 7), y=(243, 235, 111), Y=(219, 195, 87), Z=(171, 119, 47), z=(123, 59, 19), W=(243, 235, 223))
    dragon(c, *[v + d for v, d in zip(at(c, 11, 26.5, 38), (-5, -5))], True)
    dragon(c, *[v + d for v, d in zip(at(c, 57, 26.5, 38), (-1, -6))], False)
    # the straw figure on its post
    u, v = at(c, 4, 2)
    c.stamp(u - 7, v - 20, [".....yYZ......", "....yYYZz.....", "....yYZZz.....", ".....YZz......", "...rrrRRR.....", "yYyYYYZZZzyYz.", ".yYYyYYZZzZz..", "....yYYZz.....", "....yYZZz.....", "...kkkkkkk....", "....yYYZz.....",
                             "...yYYZZzz....", "...yYzZZzz....", "...Yz.kbz.....", "......kb......", "......kb......", "......kb......", ".....akbk.....", "....akkKKk...."], w)
    # the target: rings on a stand, an axe in it
    u, v = at(c, -2, 27)
    c.stamp(u - 7, v - 19, ["....WWWWW.....", "..WWrrrrrWk...", ".WrrWWWWWrrk..", ".WrWWrrrWWrk..", "WrWWrrRrrWWrk.", "WrWrrDhhrrWrk.", "WrWWrhhkrWWrk.", ".WrWWrrkWWrk..", ".WrrWWWWkrrk..", "..kWrrrrrkk...", "...akkkkkbk...", "...a..k...bk..",
                             "..ab..k...bk..", "..a...k....bk.", ".ab...k....bk.", ".a....k.....b.", ".K....K.....K."], w)
    # stones to lift
    u, v = at(c, 15, -1)
    for i, j in ((0, 0), (6, -2)):
        c.stamp(u + i - 3, v + j - 4, [".hhg.", "hhggG", "hggGG", ".GGG."], w)
    # shields at the porch
    red = ["..bbb..", ".brrRk.", "brryRDk", "bryHYDk", "bRRYDDk", ".kDDDk.", "..kkk.."]
    u, v = at(c, 49, 14, 9)
    c.stamp(u - 2, v - 4, red, w)
    ivy(c, *at(c, 57, 14), 4, 8, 4, 6)
    hole(c, (40, 26.5, 38))
    grass(c, (at(c, -6, -11), at(c, 24, -7), at(c, -12, 12)))
    return c, {}

W2 = dict(a=(219, 199, 151), b=(167, 131, 83), c=(139, 99, 55), d=(115, 71, 35), k=(91, 47, 19), K=(55, 7, 0), x=(0, 0, 0), W=(243, 235, 223), w=(199, 191, 175),
          g=(107, 111, 107), G=(55, 63, 55), h=(159, 163, 159), H=(239, 251, 255), y=(243, 235, 111), Y=(219, 195, 87), Z=(171, 119, 47), o=(219, 127, 43),
          r=(171, 79, 67), R=(131, 39, 31), D=(91, 15, 7), f=(255, 219, 23), F=(255, 255, 0), e=(159, 75, 0), m=(135, 71, 51), M=(183, 131, 99), n=(207, 163, 127),
          v=(0, 91, 163), V=(0, 47, 123), z=(0, 143, 195), l=(15, 111, 19), L=(0, 63, 23))
CASK = [".bbbb..", "baabck.", "gGGGGGk", "abbccdk", "abbccdk", "gGGGGGk", "babcdkK", ".kkkkK."]
LYING = ["..kkkk..", ".gbbbbg.", "kabccbgk", "kbckkcgk", "kbckkcgk", "kcbccbgK", ".gkkkkgK", "..KKKK.."]


def bed(c, x, y):
    """The sign of an inn: a bed and a mug."""
    c.stamp(x, y, ["aabbccccc", "bbk.k..kk", "bGGGGGGGk", "bGWGGGGGk", "bGWwrrrGk", "bGmmmmmGk", "bGkGGGkGk", "ckkkkkkkK"], W2)


def inn():
    """A house of lime with an upper floor of boards that stands out over it; a sign with a bed, casks, a bench under the window."""
    m = Model()
    m.box(6, 2, 0, 40, 26, 13, "lime", "lime", None)
    m.box(4, 0, 13, 42, 28, 24, "stave", "stave", None)
    m.gable_x(4, 0, 42, 28, 24, 17, "yellow", "umber", 3.4, 3)
    m.box(40, 6, 0, 54, 24, 13, "lime", "lime", None)
    m.face([(40, 2, 13), (57, 2, 13), (57, 26, 23), (40, 26, 23)], "amber")
    m.on_wall(False, 2, 15, 0, 7.4, 12.6, "door2")
    m.on_wall(False, 2, 28, 5, 7, 6, "hatch")
    for k in (9, 21, 32):
        m.on_wall(False, 0, k, 16.4, 4, 5, "hatch")
    for k in (6, 17):
        m.on_wall(True, 4, k, 16.4, 5, 5, "hatch")
    m.frame_box(6, 2, 40, 26, 24, 13)
    m.beam((6, 2, 24), (6, 14, 41), (6, 26, 24)), m.beam((40, 2, 24), (40, 14, 41), (40, 26, 24)), m.beam((6, 14, 41), (40, 14, 41))
    m.frame_lean(40, 6, 54, 24, 13, 9)
    c = Canvas(m, 112, 94, (46, 76)).paint()
    p = at(c, 4, 26, 26)
    bed(c, p[0] - 6, p[1] - 2)
    u, v = at(c, 5, 6)
    c.stamp(u - 9, v - 5, CASK, W2), c.stamp(u - 3, v - 2, CASK, W2)
    u, v = at(c, 29, -4)
    c.stamp(u - 1, v - 5, ["........aab", ".....aabbcK", "..aabbbcK.K", "bbbbccK....", "KbcKK......", "K..K......."], W2)
    ivy(c, *at(c, 55, 7), 3, 7, 3, 4)
    ivy(c, *at(c, 6, 29), 4, 6, 5)
    hole(c, (23, 14, 41))
    grass(c, (at(c, 14, -5), at(c, 38, -3)))
    return c, dict(smoke=at(c, 25, 14, 44))


def biginn():
    """The great inn: a hall of two floors with a rust-brown roof and a gable to the street, a gallery on carved posts, tables
    before it, casks, the sign."""
    m = Model()
    m.box(6, 4, 0, 54, 32, 14, "lime", "lime", None)
    m.box(6, 4, 14, 54, 32, 26, "stave", "stave", None)
    m.gable_x(6, 4, 54, 32, 26, 20, "rust", "umber", 4, 3.4)
    m.box(13, -4, 0, 32, 8, 13, "lime", "lime", None)
    m.box(13, -4, 13, 32, 8, 25, "umber", "umber", None)
    m.gable_y(13, -4, 32, 20, 25, 15, "yellow", "umber", 3.4, 3)
    m.on_wall(False, -4, 18.4, 0, 8.4, 12.6, "door2")
    for k in (16, 25):
        m.on_wall(False, -4, k, 16.6, 4, 5.6, "hatch")
    for k in (37, 46):
        m.on_wall(False, 4, k, 4.6, 5, 6, "hatch")
    for k in (9, 21):
        m.on_wall(True, 6, k, 17, 6, 6, "hatch")
    m.on_wall(True, 6, 14, 4, 7, 7, "hatch")
    # the gallery at the right of the gable
    m.face([(32, -1, 14), (55, -1, 14), (55, 4, 14), (32, 4, 14)], "timber")
    m.on_wall(False, -1, 32, 14, 23, 5, "oldtimber", 0, 1.4)
    for k in (39, 46.6, 53.6):
        m.on_wall(False, -1, k, 0, 1.6, 14, "stake", .2, 1.8)
    m.frame_box(6, 4, 54, 32, 26, 14)
    m.beam((6, 4, 26), (6, 18, 46), (6, 32, 26)), m.beam((54, 4, 26), (54, 18, 46), (54, 32, 26)), m.beam((6, 18, 46), (54, 18, 46))
    m.frame_gable_y(13, -4, 32, 4, 25, 15)
    c = Canvas(m, 124, 104, (52, 84)).paint()
    dragon(c, *[v + d for v, d in zip(at(c, 3, 18, 46), (-5, -5))], True)
    dragon(c, *[v + d for v, d in zip(at(c, 55, 18, 46), (-1, -6))], False)
    p = at(c, 6, 32, 24)
    bed(c, p[0] - 5, p[1] - 1)
    t = dict(W2)
    u, v = at(c, 1, 9)
    c.stamp(u - 9, v - 7, ["..........aab.", ".......aabbbbb", "....aabbbbbbcK", ".aabbbbbbbcK.K", "bbbbbbbcckK..K", "KbbbcckK...K..", "K.K...K....K..", "K.....K......."], t)
    c.stamp(u - 5, v - 8, ["W.", "yb", "ob"], t), c.stamp(u, v - 10, ["W.", "yb", "ob"], t)
    c.stamp(u - 8, v + 1, ["........aab", ".....aabbcK", "..aabbbcK.K", "bbbbccK....", "KbcKK......", "K..K......."], t)
    u, v = at(c, 44, -4)
    c.stamp(u - 6, v - 7, LYING, W2), c.stamp(u + 2, v - 10, LYING, W2), c.stamp(u - 2, v - 13, LYING, W2)
    ivy(c, *at(c, 55, 4), 4, 9, 3, 6)
    ivy(c, *at(c, 6, 34), 4, 7, 5, 4)
    hole(c, (36, 18, 46))
    grass(c, (at(c, 14, -8), at(c, 34, -6), at(c, -4, 14)))
    return c, dict(smoke=at(c, 38, 18, 49))


def helmsmithy():
    """A smithy of stone below dark shakes: the fire glows in the open front, a chimney of rubble, an anvil, helmets on stakes."""
    m = Model()
    m.box(6, 2, 0, 46, 27, 18, "rock", "rock", None)
    m.gable_x(6, 2, 46, 27, 18, 16, "shakes", "umber", 3.2, 3)
    m.box(11, -4, 0, 27, 6, 15, "rock", "rock", None)
    m.gable_y(11, -4, 27, 18, 15, 11, "amber", "umber", 3, 2.6)
    m.on_wall(False, -4, 15.6, 0, 7.4, 13, "door2")
    m.on_wall(False, 2, 31, 0, 13, 13, "soot", .3, 1.2)
    m.on_wall(False, 2, 29.4, 0, 1.8, 15, "stake", .6, 1.7), m.on_wall(False, 2, 43.6, 0, 1.8, 15, "stake", .6, 1.7)
    # the chimney at the light end
    m.box(-1, 10, 0, 7, 21, 27, "rock", "rock", None)
    m.box(1, 12, 27, 6, 19, 40, "rock", "rock", "soot")
    m.frame_box(6, 2, 46, 27, 18)
    m.beam((6, 2, 18), (6, 14.5, 34), (6, 27, 18)), m.beam((46, 2, 18), (46, 14.5, 34), (46, 27, 18)), m.beam((6, 14.5, 34), (46, 14.5, 34))
    m.frame_gable_y(11, -4, 27, 2, 15, 11)
    c = Canvas(m, 112, 92, (48, 74)).paint()
    u, v = at(c, 36, 2, 0)
    c.stamp(u - 4, v - 8, ["...eoe..", "..eoffo.", ".eofFFfo", "geoffoeg", "ghgGghgG", "GgGGgGGG"], W2, "fire")
    u, v = at(c, 37, -5)                              # the anvil on its block
    c.stamp(u - 4, v - 8, ["HhhhgggG", ".hggggG.", "...gG...", "..hgGG..", "..bbck..", "..bcck..", "..bckK.."], W2)
    # helmets on stakes along the light wall
    for y, i in ((-1, 0), (6, 1)):
        u, v = at(c, 1, y)
        c.stamp(u - 5, v - 16, ["w.....W" if i else ".......", "Wk...kw" if i else "...Y...", ".khHhG." if i else "..hHg..", ".hHHhgG" if i else ".hHhgG.", ".YYYZZZ" if i else ".YYYZZ.", ".gxYxG." if i else ".gxYxG.", "...bk..", "...bk..", "...bk..", "...bk..", "...bk..", "...bk..", "...bk..", "..lbkL."], W2)
    ivy(c, *at(c, 49, 5), 3, 6, 3, 3)
    ivy(c, *at(c, 6, 29), 4, 6, 5)
    grass(c, (at(c, 10, -7), at(c, 46, -3)))
    return c, dict(smoke=at(c, 3.5, 15.5, 42))


def warmill():
    """Great axes are ground here: a hall of boards, at its light wall a wheel in a run of water that turns the stone; a double
    axe over the door."""
    m = Model()
    m.box(10, 0, 0, 48, 26, 20, "stave", "stave", None)
    m.gable_x(10, 0, 48, 26, 20, 17, "drift", "umber", 3.4, 3)
    m.box(20, -6, 0, 36, 4, 16, "stave", "stave", None)
    m.gable_y(20, -6, 36, 14, 16, 12, "yellow", "umber", 3, 2.6)
    m.on_wall(False, -6, 24, 0, 8, 14, "door2")
    m.box(48, 6, 0, 58, 24, 12, "rock", "rock", None)
    m.face([(48, 2, 12), (60.5, 2, 12), (60.5, 26, 20), (48, 26, 20)], "shakes")
    # the run of water
    m.face([(-4, -4, 0.4), (6, -4, .4), (6, 31, .4), (-4, 31, .4)], "brook")
    m.frame_box(10, 0, 48, 26, 20)
    m.beam((10, 0, 20), (10, 13, 37), (10, 26, 20)), m.beam((48, 0, 20), (48, 13, 37), (48, 26, 20)), m.beam((10, 13, 37), (48, 13, 37))
    m.frame_gable_y(20, -6, 36, 0, 16, 12)
    # the wheel stands before the wall
    x, y, z = 5, 13, 12
    rim = lambda r, t, d: (x + d, y + r * math.cos(2 * math.pi * t) / 1.581, z + r * math.sin(2 * math.pi * t) / 1.095)
    for i in range(16):
        a, b = i / 16, (i + 1) / 16
        m.face([rim(18, a, -3), rim(18, b, -3), rim(14.6, b, -3), rim(14.6, a, -3)], "timber", 1.3, ("rim", 1))
        m.face([rim(18, a, -3), rim(18, b, -3), rim(18, b, 2), rim(18, a, 2)], "oldtimber", 1.2, None)
        m.face([rim(18.8, a, -3.2), rim(14, a, -3.2), rim(14, a, 2), rim(18.8, a, 2)], "timber", 1.4, None)
    for i in range(4):
        m.tube([rim(15, i / 8, -2.6), rim(15, i / 8 + .5, -2.6)], .9, "timber", 6, 1.8)
    m.tube([(x - 4, y, z), (10, y, z)], 2, "oldtimber", 8, 1.6)
    m.beam((2, y, 0), (2, y, z), (10, y, z))
    c = Canvas(m, 116, 96, (50, 76)).paint()
    u, v = at(c, 28, -9, 24)
    c.stamp(u - 5, v - 2, [".hh.ab.hh..", "hHHhbkhHHg.", "hHhgbkhHhgG", "hHhgbkhHggG", ".hgGbkhggG.", "..G.bk.G...", "....bk.....", "....bk....."], W2)
    u, v = at(c, 41, -5)                             # a grindstone in its frame
    c.stamp(u - 5, v - 9, ["...hhg.....", "..hHhgG....", ".hHhhggG.a.", ".hhkkggGab.", "aabkkbbbbbk", "b.hggGGG.bk", "b..gGG...bk", "K........K."], W2)
    ivy(c, *at(c, 59, 6), 3, 6, 3)
    ivy(c, *at(c, 10, 34), 4, 6, 5)
    hole(c, (30, 13, 37))
    grass(c, (at(c, 22, -9), at(c, 9, -5)))
    return c, {}


def microbrewery():
    """A round house of rubble under a cap of straw; a copper kettle in an open shed, casks before the door."""
    m = Model()
    x, y = 14, 14
    m.lathe(x, y, [(25, 0), (24, 16)], "dome", 60)
    m.lathe(x, y, [(28, 13.6), (17.6, 24.4), (6, 35), (2, 37.4)], "yellow", 60)
    m.lathe(x, y, [(3, 36.6), (3.4, 39), (1, 41)], "amber", 20)
    m.box(9, -8, 0, 22, 2, 14, "lime", "lime", None)
    m.gable_y(9, -8, 22, 8, 14, 10, "amber", "umber", 3, 2.6)
    m.on_wall(False, -8, 12, 0, 7, 12.6, "door2")
    # the shed with the kettle
    m.box(34, 8, 0, 55, 22, 17, None, "soot", None)
    for k in (34, 53.4):
        m.on_wall(False, 5, k, 0, 1.8, 17, "stake", 0, 1.7)
    m.face([(28, 2.4, 15.6), (58, 2.4, 15.6), (58, 20, 23), (28, 20, 23)], "amber")
    m.face([(28, 20, 23), (58, 20, 23), (58, 32, 15), (28, 32, 15)], "amber")
    m.face([(56, 5, 15.6), (56, 20, 22.6), (56, 32, 15)], "umber")
    m.lathe(45, 4, [(7.4, 0), (7.4, 3)], "rock", 30)
    m.ball(45, 4, 7, 7.4, "copper", 1, 30, 1.2, -.4)
    m.tube([(45, 4, 11), (45, 4, 14), (50, 6, 15)], 1.3, "copper", 8, 1.6)
    for t in range(12):
        a, b = [(x + 24 * math.cos(v) / 1.291, y + 24 * math.sin(v) / 1.581) for v in (t * math.pi / 6, (t + 1) * math.pi / 6)]
        m.beam((*a, 0), (*b, 0)), m.beam((*a, 15), (*b, 15)), m.beam((*a, 0), (*a, 15)), m.beam((*a, 15), (x, y, 38))
    m.floor.append(m.ring(x, y, 0, 24, 30))
    m.frame_lean(34, 5, 55, 22, 16, 10)
    c = Canvas(m, 112, 88, (42, 70)).paint()
    u, v = at(c, 45, 2)
    c.stamp(u - 4, v - 1, ["eofFfoe", ".kKkKk."], W2, "fire")
    u, v = at(c, 1, -6)
    c.stamp(u - 7, v - 7, CASK, W2), c.stamp(u, v - 5, CASK, W2), c.stamp(u - 4, v - 12, CASK, W2)
    u, v = at(c, 12, -11, 17)
    c.stamp(u - 6, v - 1, ["bbbbbk", "GWWwGk", "GyoGmk", "GyoomK", "GyoG.K", "KKKKK."], W2)
    ivy(c, *at(c, -5, 20), 4, 6, 3)
    ivy(c, *at(c, 57, 8), 3, 6, 5)
    grass(c, (at(c, 4, -8), at(c, 24, -9)))
    return c, dict(smoke=at(c, 46, 14, 26))

def weavingmill():
    """A long low hall whose front stands open: a loom with red cloth in it; cloths hang on a line to dry, balls of yarn in a basket."""
    m = Model()
    m.box(6, 6, 0, 62, 32, 18, "lime", "lime", None)
    m.gable_x(6, 6, 62, 32, 18, 17, "yellow", "umber", 3.6, 3)
    m.box(9, -1, 0, 26, 10, 15, "lime", "lime", None)
    m.gable_y(9, -1, 26, 21, 15, 12, "rust", "umber", 3, 2.6)
    m.on_wall(False, -1, 14, 0, 7.4, 13, "door2")
    m.on_wall(False, 6, 33, 0, 24, 14, "soot", .3, 1.1)
    for k in (31.6, 44.6, 57):
        m.on_wall(False, 6, k, 0, 1.8, 16, "stake", .6, 1.7)
    for k in (11, 22):
        m.on_wall(True, 6, k, 6, 6, 6, "hatch")
    m.frame_box(6, 6, 62, 32, 18)
    m.beam((6, 6, 18), (6, 19, 35), (6, 32, 18)), m.beam((62, 6, 18), (62, 19, 35), (62, 32, 18)), m.beam((6, 19, 35), (62, 19, 35))
    m.frame_gable_y(9, -1, 26, 6, 15, 12)
    c = Canvas(m, 128, 94, (46, 72)).paint()
    # the loom in the dark of the hall
    u, v = at(c, 34.6, 6, 0)
    loom = ["........aab", ".....aabbbc", "..aabbbrrRc", "abbbrrrrRRc", "a.brrrrrRRc", "a.brWrrRWRc", "a.brrrrRRRc", "a.bWrrWrRRc", "a.brrrrRRDc", "a.brrrRRDDc", "a.bbbbccckc", "a..b....k.c", "b..b....k.K"]
    c.stamp(u, v - 15, loom, W2)
    u, v = at(c, 48, 6, 0)
    c.stamp(u, v - 12, [".......aab", "....aabbWc", "aabbWwWwzc", "a.WwWwzvzc", "a.wzvzvzvc", "a.zvzvzVvc", "a.vzvzVvVc", "a.bbbbccck", "a..b....kK", "K..K....K."], W2)
    # cloths on a line at the light side
    p, q = at(c, -6, 24, 13), at(c, -6, 2, 13)
    c.stamp(q[0], q[1], ["a", "b", "b", "b", "b", "b", "b", "b", "b", "b", "b", "b", "b", "K"], W2)
    c.stamp(p[0], p[1], ["a", "b", "b", "b", "b", "b", "b", "b", "b", "b", "b", "b", "b", "K"], W2)
    n = q[0] - p[0]
    for i in range(1, n):
        x, y = p[0] + i, p[1] + 1 + (q[1] - p[1]) * i // n + (1 if n * .2 < i < n * .8 else 0)
        c.stamp(x, y, ["w"], W2)
        part = (i - 2) // 7
        if (i - 2) % 7 < 6 and part in (0, 1, 2):
            col = ("Wrr", "Wvz", "WYy")[part]
            long = 9 - (i % 5 == 0) - (part == 1) * 2
            for j in range(1, long):
                k = 0 if j in (3, 6) else 1 if (i - 2) % 7 > 3 or j > long - 2 else 2
                c.stamp(x, y + j, [col[k]], W2)
    u, v = at(c, 34, -3)
    c.stamp(u - 4, v - 6, [".rr.WW.z.", "rrRWWwzzv", "bRRbwwbvc", "kbabacbck", ".bcbckck.", "..kkkkk.."], W2)
    ivy(c, *at(c, 63, 6), 4, 8, 3, 5)
    ivy(c, *at(c, 6, 34), 4, 7, 5)
    hole(c, (40, 19, 35))
    grass(c, (at(c, 10, -5), at(c, 44, -3), at(c, -8, 12)))
    return c, {}


def gamekeeper():
    """The keeper's cottage under moss, antlers on its gable; a fenced meadow with a rack of hay and two deer."""
    m = Model()
    m.box(16, 6, 0, 46, 28, 15, "trunks", "trunks", None)
    m.gable_x(16, 6, 46, 28, 15, 15, "mossy", "umber", 3.2, 3)
    m.on_wall(False, 6, 23, 0, 7, 13, "door2")
    m.on_wall(False, 6, 36, 6, 5, 5, "hatch")
    m.on_wall(True, 16, 14, 6, 6, 5, "hatch")
    m.frame_box(16, 6, 46, 28, 15)
    m.beam((16, 6, 15), (16, 17, 30), (16, 28, 15)), m.beam((46, 6, 15), (46, 17, 30), (46, 28, 15)), m.beam((16, 17, 30), (46, 17, 30))
    line = [(12, 34), (-8, 34), (-12, 20), (-10, 2), (2, -4), (14, 0)]
    m.face([(p[0], p[1], .3) for p in line], "lawn2")
    for p, q in zip(line, line[1:]):
        for k in range(2):
            a = (p[0] + (q[0] - p[0]) * k / 2, p[1] + (q[1] - p[1]) * k / 2)
            m.tube([(*a, 0), (*a, 9)], 1, "timber", 6, 1.8)
        for z in (3.4, 7):
            m.tube([(*p, z), (*q, z)], .7, "oldtimber", 6, 1.9)
    m.tube([(*line[-1], 0), (*line[-1], 9)], 1, "timber", 6, 1.8)
    c = Canvas(m, 116, 90, (54, 70)).paint()
    u, v = at(c, 13, 17, 24)
    c.stamp(u - 5, v - 6, ["w..w...w..w", "W.W.w.w.W.W", ".WWw...wWW.", "..Ww...wW..", "...WbbcW...", "....bbk....", "....bck....", ".....k....."], W2)
    deer = dict(W2, a=(191, 163, 115), b=(167, 131, 83), c=(139, 99, 55), k=(91, 47, 19), K=(55, 7, 0))
    u, v = at(c, -2, 18)
    c.stamp(u - 6, v - 11, ["W.W.........", ".Ww.........", ".ab.........", "Kabb........", "..ab........", "..aabbbbbb..", "...abbbccck.", "...bbcccckkW", "...b.k..c.k.", "...b.k..c.k.", "...K.K..K.K."], deer)
    u, v = at(c, 0, 7)
    c.stamp(u - 3, v - 7, ["..bbbbb.....", ".abbbccck...", ".bbccckkab..", ".b.k.c.kabb.", ".b.k.c.k.abK", ".K.K.K.K..k."], deer)
    # a rack of hay
    u, v = at(c, 8, 27)
    c.stamp(u - 5, v - 10, [".yyYyYy...", "yYyYyYYZ..", "bYyYYZYZk.", ".bYYZYZk..", ".kbYZZk...", "..kbbk....", "..k..k....", ".k....k...", ".K....K..."], W2)
    ivy(c, *at(c, 47, 7), 4, 8, 3, 3)
    hole(c, (30, 17, 30))
    grass(c, (at(c, 20, 0), at(c, 38, 1)))
    return c, {}


def ferryyard():
    """A hall for building ferries: a flat boat stands on logs before the open gable, planks lean at the wall, a pot of tar on a fire."""
    m = Model()
    m.box(14, 12, 0, 52, 38, 22, "stave", "stave", None)
    m.gable_x(14, 12, 52, 38, 22, 17, "shakes", "umber", 3.6, 3)
    m.on_wall(False, 12, 27, 0, 7.4, 13.6, "door2")
    m.on_wall(False, 12, 41, 8, 6, 6, "hatch")
    m.on_wall(True, 14, 17, 0, 16, 17, "soot", .3, 1.1)
    m.on_wall(True, 14, 15.4, 0, 1.8, 18.6, "stake", .6, 1.7), m.on_wall(True, 14, 32.6, 0, 1.8, 18.6, "stake", .6, 1.7)
    m.frame_box(14, 12, 52, 38, 22)
    m.beam((14, 12, 22), (14, 25, 39), (14, 38, 22)), m.beam((52, 12, 22), (52, 25, 39), (52, 38, 22)), m.beam((14, 25, 39), (52, 25, 39))
    # logs, and the ferry on them, half its side still open
    for k in (-13, -4, 5):
        m.log((k, 3, 1.6), (k + 3, 30, 1.6), 1.7, "timber", "cut")
    a, b, lo, hi, z = 8, 26, -16, 11, 3.4
    m.face([(lo + 4, a + 1, z), (hi - 3, a + 1, z), (hi - 3, b - 1, z), (lo + 4, b - 1, z)], "oldtimber")
    m.face([(lo + 4, a + 1, z), (hi - 3, a + 1, z), (hi, a, z + 8), (lo, a, z + 8)], "hull", 1.2, ("side", 1))
    m.face([(lo + 4, a + 1, z), (lo + 4, b - 1, z), (lo, b, z + 8), (lo, a, z + 8)], "hull", 1.2, ("side", 2))
    m.face([(hi - 3, a + 1, z), (hi - 3, b - 1, z), (hi, b, z + 8), (hi, a, z + 8)], "hull", 1.2, ("side", 3))
    m.face([(lo + 4, b - 1, z), (hi - 3, b - 1, z), (hi, b, z + 8), (lo, b, z + 8)], "hull", 1.2, ("side", 4))
    for q in ((lo, a, z + 8), (hi, a, z + 8)), ((lo, a, z + 8), (lo, b, z + 8)), ((lo, b, z + 8), (hi, b, z + 8)), ((hi, a, z + 8), (hi, b, z + 8)):
        m.tube(q, .9, "timber", 6, 1.8)
    for k in (-8, 0):
        m.tube([(k, a, z + 7), (k, b, z + 7)], .9, "timber", 6, 1.8)
    c = Canvas(m, 124, 98, (62, 76)).paint()
    # planks against the dark wall
    u, v = at(c, 45, 9)
    for i in range(4):
        c.stamp(u + 2 * i - 3, v - 19 - i, ["a", "b"] + ["b" if i % 2 else "a"] * 14 + ["c", "k"], W2)
        c.stamp(u + 2 * i - 2, v - 19 - i, ["b"] + ["c" if i % 2 else "k"] * 16 + ["K"], W2)
    u, v = at(c, 20, 0)
    c.stamp(u - 5, v - 10, [".b.....b.", "..b...b..", "...bbb...", "..kGGGk..", ".gGKKKGk.", ".gGGGGGk.", "..gGGGk..", ".beoFfeb.", "beofFfoek", ".KkKkKk.."], W2, "fire")
    dragon(c, *[v_ + d for v_, d in zip(at(c, 11, 25, 39), (-5, -5))], True)
    ivy(c, *at(c, 53, 13), 4, 8, 3, 5)
    hole(c, (36, 25, 39))
    grass(c, (at(c, 34, 6), at(c, -18, 14), at(c, 10, -3)))
    return c, {}


def market():
    """A square of flat stones: the hall of the scales at its back, two stalls under striped cloth with fruit, cloth and pots, a cart."""
    m = Model()
    m.face([(-10, -10, 0), (52, -10, 0), (56, 34, 0), (-10, 40, 0)], "slabs")
    m.box(16, 18, 0, 54, 40, 19, "lime", "lime", None)
    m.gable_x(16, 18, 54, 40, 19, 16, "amber", "umber", 3.4, 3)
    m.box(26, 11, 0, 41, 22, 15, "umber", "umber", None)
    m.gable_y(26, 11, 41, 30, 15, 11, "yellow", "umber", 3, 2.6)
    m.on_wall(False, 11, 30, 0, 7.4, 13, "door2")
    m.on_wall(True, 16, 26, 7, 6, 6, "hatch")
    def stall(x0, y0, x1, y1, cloth):
        m.box(x0, y0, 0, x1, y1, 7, "oak", "oak", "timber")
        for x, y in ((x0, y0), (x1, y0), (x0, y1), (x1, y1)):
            m.tube([(x, y, 7), (x, y, 18)], .9, "timber", 6, 1.8)
        mid = (y0 + y1) / 2
        m.face([(x0 - 2, y0 - 3, 17), (x1 + 2, y0 - 3, 17), (x1 + 2, mid, 23), (x0 - 2, mid, 23)], cloth)
        m.face([(x0 - 2, y1 + 3, 17), (x1 + 2, y1 + 3, 17), (x1 + 2, mid, 23), (x0 - 2, mid, 23)], cloth)
        m.face([(x0 - 2, y0 - 3, 14.6), (x1 + 2, y0 - 3, 14.6), (x1 + 2, y0 - 3, 17), (x0 - 2, y0 - 3, 17)], cloth)
    stall(-8, 18, 10, 29, "redcloth")
    stall(0, -5, 18, 6, "bluecloth")
    m.frame_box(16, 18, 54, 40, 19)
    m.beam((16, 18, 19), (16, 29, 35), (16, 40, 19)), m.beam((54, 18, 19), (54, 29, 35), (54, 40, 19)), m.beam((16, 29, 35), (54, 29, 35))
    m.frame_gable_y(26, 11, 41, 18, 15, 11)
    c = Canvas(m, 124, 100, (56, 80)).paint()
    fruit = ["....oo.", ".rroooY", "rRroYYy", "bbbbbbb"]
    for (x, y), g in (((-6, 17), (("r", "R"), ("Y", "Z"), ("l", "L"))), ((2, -6), (("o", "e"), ("W", "w"), ("z", "v")))):
        for i, (q, w) in enumerate(g):
            u, v = at(c, x + 5.6 * i, y, 7)
            c.stamp(u, v - 3, ["." + q + w + ".", q + q + w + w, "bccK"], W2)
    u, v = at(c, 42, 5)                              # a cart with sacks
    c.stamp(u - 8, v - 11, ["....WWw......", "..WWwwwWw....", ".WWwwgWwww...", "aabbbbbbbbbbb", "abcbcbcbcckk.", ".bbcckbcckk..", "..bggb.bggb..", ".bg..gbg..gk.", ".bg..gbg..gk.", "..bggk.bggk.."], W2)
    ivy(c, *at(c, 56, 24), 4, 8, 3, 4)
    grass(c, (at(c, 20, -13), at(c, -12, 8)))
    return c, {}


def citadel():
    """The strongest of all: a wall with round towers on a green slope, behind it a keep under a tall roof of straw with a pole."""
    m = Model()
    m.lathe(24, 20, [(52, 0), (47, 6)], "lawn", 72)
    m.face(m.ring(24, 20, 6, 47, 60), "slabs2")

    def tower(x, y, r, z):
        m.lathe(x, y, [(r, 3), (r, z)], "wall", 40)
        m.face(m.ring(x, y, z - 5, r - .4, 30), "soot")
    # the keep
    m.box(17, 20, 6, 38, 37, 41, "wall", "wall", None)
    m.hip(17, 20, 38, 37, 41, 19, "yellow", 3.4)
    for k in (21, 30):
        m.on_wall(False, 20, k, 30, 3, 6, "hatch")
    m.on_wall(True, 17, 26, 30, 4, 6, "hatch")
    m.tube([(27.5, 28.5, 59), (27.5, 28.5, 72)], 1, "oldtimber", 6, 1.8)
    # the walls and their towers
    ring = [(-5, 28), (-5, 6), (10, -6), (36, -6), (52, 12)]
    for (a, b), (e, f) in zip(ring, ring[1:]):
        m.face([(a, b, 3), (e, f, 3), (e, f, 22), (a, b, 22)], "wall")
    tower(-5, 28, 7, 28), tower(52, 12, 7, 28), tower(-5, 6, 8, 31), tower(10, -6, 8, 31), tower(37, -6, 8, 31)
    m.arch(False, -6, 18, 2, 11, 16, "shaft", .4, 1.6)
    m.face([(17, -18, 1), (28, -18, 1), (29, -6, 3), (17, -6, 3)], "slabs2")
    m.frame_box(17, 20, 38, 37, 41, 22)
    for p, q in zip(ring, ring[1:]):
        for h in (0, 11, 21):
            m.beam((*p, h), (*q, h))
        m.beam((*p, 0), (*p, 24))
    m.beam((52, 12, 0), (52, 12, 24)), m.beam((17, 20, 41), (27.5, 28.5, 59), (38, 20, 41)), m.beam((17, 37, 41), (27.5, 28.5, 59))
    m.floor.append([(p[0], p[1], 0) for p in ring] + [(46, 34, 0), (8, 40, 0)])
    c = Canvas(m, 126, 120, (56, 92)).paint()
    red = ["..bbb..", ".brrRk.", "brryRDk", "bryHYDk", "bRRYDDk", ".kDDDk.", "..kkk.."]
    for x, y in ((-5, 6), (10, -6), (37, -6)):
        u, v = at(c, x, y, 19)
        c.stamp(u - 5, v + 1, red, W2)
    ivy(c, *at(c, -9, 22), 4, 6, 3, 5)
    ivy(c, *at(c, 48, 0), 4, 6, 5, 6)
    return c, {}


HOUSES = dict(reedyard=(reedyard, 13, None), limekiln=(limekiln, 13, (2, None)), tavern=(tavern, 13, (1, None)),
              charcoal=(charcoal, 13, (2, None)), barracks=(barracks, 13, None), scouthut=(scouthut, 13, None), deepmine=(deepmine, 13, None),
              battlearena=(battlearena, 13, None), trainingcamp=(trainingcamp, 13, None),
              inn=(inn, 13, (1, None)), biginn=(biginn, 13, (1, None)), helmsmithy=(helmsmithy, 13, (2, None)), warmill=(warmill, 13, None),
              microbrewery=(microbrewery, 13, (1, None)), weavingmill=(weavingmill, 13, None), gamekeeper=(gamekeeper, 13, None),
              ferryyard=(ferryyard, 13, None), market=(market, 13, None), citadel=(citadel, 13, None))

if __name__ == "__main__":
    os.makedirs(sys.argv[1], exist_ok=True)
    for name in sys.argv[2:] or HOUSES:
        print(name, roman2.save(name, sys.argv[1], HOUSES))
