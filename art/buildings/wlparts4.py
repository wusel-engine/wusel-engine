# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""What the houses of Widelands' peoples share, drawn for the tribes of The Settlers IV (`wl4.py`): the hand of each tribe
(its materials and its house) and the things that say what somebody does there. A part asks `W` for the tribe's own wood,
iron and clay, so every house can be built in all four manners."""
from trades4 import *
from skins4 import BOARDS, antlers, block
from wine4 import BUNTING, STAVES, baskets, picker, tun
from cata4 import balls
from guards4 import rack
from labs4 import still


class Hand:
    """How a tribe builds: names of its materials, tints, the stones of its chimneys."""
    def __init__(self, name, wood, plank, dark, iron, pot, stone, tints, ground, rock_, floor):
        self.name, self.wood, self.plank, self.dark, self.iron, self.pot = name, wood, plank, dark, iron, pot
        self.stone, self.tints, self.ground, self.rock, self.floor = stone, tints, ground, rock_, floor


HANDS = dict(roman4=Hand("roman", "beam", "board", "bark", "iron", "clay", "stone", GREENISH, "roman", "stone", "slab"),
             viking4=Hand("viking", "pale", "timber", "umber", "steel", "clay", "stone", GREY, "viking", "stone", "pave"),
             mayan4=Hand("mayan", "wood", "wood", "wood", "steel", "clay", "rosy", TAN, "mayan", "stone", "rosy"),
             trojan4=Hand("trojan", "wood", "wood", "umber", "steel", "pot", "blue", COOL, "trojan", "blue", "flag"))
W = Hand(*[""] * 11)
PLACE = {}                                    # points of the model the game needs: see places4.py
BRIGHT = [(1.0, .2, .14), (1.0, .8, .3), (.25, .5, 1.0), (.3, .75, .4), (1.0, .95, .85)]
LOAF = [(1.25, .8, .4), (1.05, .62, .3), (1.4, .95, .5)]
FISH = [(.62, .72, .84), (.5, .6, .74), (.8, .84, .9)]
LEAFY = [(1, 1, 1), (.7, .85, .7), (1.25, 1.2, .8), (.55, .7, .55)]
BERRIES = dict(red=(1.0, .08, .1), blue=(.25, .3, .95), black=(.2, .14, .3), orange=(1.0, .5, .05), purple=(.6, .12, .6))


def own():
    """The materials that no tribe of the game, or not every one, has yet."""
    stuff()
    def more(name, *a, **k):
        if name not in MATERIAL:
            material(name, *a, **k)
    more("clay", [(110, 44, 12), (190, 92, 34), (236, 150, 78)], (.3, .3, .3), 5, (.3, .7), .4)
    more("straw", [(138, 86, 10), (224, 172, 48), (255, 232, 130)], (.4, .4, .12), 3, (.2, .6), 0, crevice=.45)
    more("steel", [(34, 44, 62), (84, 102, 132), (190, 206, 226)], (.3, .3, .06), 4, (.3, .7), .25, .3, .5, crevice=.8)
    more("bark", [(60, 28, 14), (130, 74, 40), (200, 134, 84)], (.7, .7, .07), 6, (.3, .7), 1.0)
    more("sand", [(150, 112, 58), (212, 172, 104), (246, 216, 154)], (.3, .3, .3), 6, (.3, .7), .4)
    more("water", [(10, 52, 96), (32, 110, 168), (150, 214, 240)], (.16, .16, .16), 4, (.35, .8), .15, .25, glow=.1, crevice=.1)
    more("wool", [(168, 158, 140), (238, 232, 216), (255, 254, 248)], (.5, .5, .5), 3, (.3, .7), .5, crevice=.7)
    more("marble", [(150, 148, 158), (226, 224, 228), (255, 255, 255)], (.16, .16, .16), 6, (.3, .6), .2, .2, crevice=.5)
    more("brick", [(104, 36, 18), (180, 74, 42), (230, 134, 92)], (.35, .35, .35), 5, (.3, .7), .5)
    more("mud", [(64, 34, 18), (134, 82, 48), (194, 140, 92)], (.3, .3, .3), 6, (.3, .7), .5)
    more("gilt", [(120, 74, 4), (230, 164, 26), (255, 236, 130)], (.3, .3, .3), 3, (.3, .7), .2, .25, .4, glow=.1, crevice=.7)
    more("sod", [(28, 46, 10), (78, 96, 26), (140, 150, 56)], (.4, .4, .4), 5, (.3, .7), .9)
    more("fruit", [(150, 150, 150), (255, 255, 255)], (.4, .4, .4), 2, (.3, .7), 0, .3, glow=.06, crevice=.6)


def spots(middle=(18, 14), door=None, takes=(-20, -50), gives=(-52, -42), works=(-62, 4)):
    """The places on the ground; see places4.py."""
    PLACE.update(middle=(*middle, 0), takes=(*takes, 0), gives=(*gives, 0), works=(*works, 0))
    if door:
        PLACE["door"] = (*door, 0) if len(door) == 2 else door


def flag(x, y, z):
    PLACE["flag"] = (x, y, z)


# ---- houses ------------------------------------------------------------------------------------------------------------

def mayan_house(frame, x0, y0, x1, y1, H, R, look, gate, windows):
    """A block of stone; look 1: under straw, look 2: with a room on its roof."""
    skip = {}
    for k, u, v in ([gate] if gate else []):
        skip.setdefault(k, []).append((u, v, 0, 30))
        skip[-1 - k] = [(u, v)]
    for k, u, v in windows:
        skip.setdefault(k, []).append((u, v, 14, 28))
    skips = {k: hole(*v) if k >= 0 else v for k, v in skip.items()}
    sides = around(x0, y0, x1, y1)
    if look == 1:
        lay = lambda a, b, p, q, s: ashlar("stone", a, b, p, q, 7.4, 12, 4.6, s, TAN, bevel=1.3)
        walls(lay, x0, y0, x1, y1, 0, 14 if frame else H, {k: v for k, v in skips.items() if k >= 0})
        if frame:
            for x in (x0 + 2, x1 - 2):
                for y in (y0 + 2, y1 - 2):
                    tube("wood", ((x, y, 0), (x, y, H)), 2.6, 8, "clay")
            half = min(x1 - x0, y1 - y0) / 2
            for a, b in around(x0 + 2, y0 + 2, x1 - 2, y1 - 2):
                tube("wood", ((*a, H), (*b, H)), 2.3, 8, "clay")
                d, o = face(a, b)
                tube("wood", (V((*a, H)), V((*a, H + R)) + (d - o) * (half - 4)), 2, 8, "clay")
            return
        for a, b in sides[:2]:
            fret(a, b, H - 10, 7, back=rnd.choice([(.42, .3, .27), (.74, .16, .1)]))
        thatch(x0, y0, x1, y1, H - 2, H + R, min(x1 - x0, y1 - y0) / 2 - .6, 8)
    else:
        mayan_block(frame, x0, y0, x1, y1, H, skips, floor=("slab", "violet", "gold")[int(x1 + y1 + H) % 3], back=((.42, .3, .27), (.74, .16, .1))[int(H) % 2])
        if look == 2:
            a0, b0, a1, b1 = x0 + 12, y0 + 12, x1 - 4, y1 - 4
            mayan_block(frame, a0, b0, a1, b1, H + 32, {0: hole((9, 21, H + 8, H + 20))}, z=H, floor="gold")
        if frame:
            return
        for x, y in ((x0 + 1, y0 + 1), (x1 - 1, y0 + 1), (x0 + 1, y1 - 1)):
            cube(x, y, H + 1, 11, 11)
        talud(x0, y0, x1, y1, 0, 10, 4, {gate[0]: hole((gate[1] - 6, gate[2] + 6, 0, 40))} if gate else ())
    if gate:
        opening(*sides[gate[0]], gate[1], gate[2], 0, 30, "wood", "wood", 2.6, 0, [(1.2, 1, .9), (.9, .8, .75)])
    for k, u, v in windows:
        window(*sides[k], u, v, 14, 28, "wood", (.6, .4, .2), (1, 1), 1.8)


def house(frame, x0, y0, x1, y1, H, R, look=0, gate=None, windows=(), main=True):
    """A plain house in the tribe's manner. look 0, 1, 2: what covers it. The gate and the windows: (side, from, to)."""
    L, half = y1 - y0, (x1 - x0) / 2
    columns, rows = max(4, round((L + 14) / 7.6)), max(3, round(math.hypot(half + 8, R) / 7))
    if W.name == "roman":
        cover, tints = (("tile", REDS), ("board", BOARDS), ("slate", SLATES))[look]
        roman_house(frame, x0, y0, x1, y1, H, R, cover, tints, gate, windows, columns, rows, back=3 if L > 40 else 1.5, posts=half > 16)
        top = ((x0 + x1) / 2, y0 - 5, H + R + 6)
    elif W.name == "viking":
        cover, tints = (("shingle", WOODS), ("moss", [(1, 1, 1), (.8, .9, .7), (1.15, 1.1, .8)]), ("scale", GREYS))[look]
        small = half < 17
        viking_house(frame, x0, y0, x1, y1, H, R, cover, tints, gate, windows, green=round(L * 1.5) if look == 1 else 0, columns=columns, rows=rows,
                     rise=4 if small else 7, over=6 if small else 8, front=7 if small else 9)
        top = ((x0 + x1) / 2, y0 - 7, H + R + 10)
    elif W.name == "mayan":
        mayan_house(frame, x0, y0, x1, y1, H, R, look, gate, windows)
        top = ((x0 + x1) / 2, (y0 + y1) / 2, H + R) if look == 1 else (x1 - 6, y1 - 6, H + 12 + 32 * (look == 2))
    else:
        trojan_house(frame, x0, y0, x1, y1, H, R, ("orange", "reed", "tile")[look], gate, windows, 14, columns, rows,
                     None if look < 2 else [(.85, .7, .65), (.7, .6, .6), (1, .85, .75)])
        top = ((x0 + x1) / 2, y0 - 4, H + R + 8)
    if main:
        flag(*top)
        if gate:
            k, u, v = gate
            PLACE["door"] = (x0 - 9, y1 - (u + v) / 2, 0) if k == 0 else (x0 + (u + v) / 2, y0 - 9, 0)


def pipe(x, y, z, high):
    """The tribe's chimney."""
    chimney(x, y, z, high, W.stone, W.tints, 7, W.dark if W.name != "trojan" else "wood")


def B(a, b, q=2.4, **k):
    """A timber as the tribe cuts it."""
    if W.name in ("roman", "viking"):
        beam(W.wood, a, b, q, **k)
    else:
        tube(W.wood, (a, b), q, 8, "cut" if W.name == "trojan" else "clay", .08, **k)


def roof(x0, y0, x1, y1, low, high, frame=False, posts=2, side=0):
    """A roof on posts that leans on a house: side 0: it falls to the left (-x), 1: to the front right (-y)."""
    n = [(x0 + 3, y0 + 4 + (y1 - y0 - 8) * i / (posts - 1)) for i in range(posts)] if side == 0 else [(x0 + 4 + (x1 - x0 - 8) * i / (posts - 1), y0 + 3) for i in range(posts)]
    for x, y in n:
        B((x, y, 0), (x, y, low), 2.5)
    a, b = ((x0 + 3, y0, low + 1), (x0 + 3, y1, low + 1)) if side == 0 else ((x0, y0 + 3, low + 1), (x1, y0 + 3, low + 1))
    B(a, b, 2.3)
    for x, y in n:
        B((x, y, low + 1), (x1, y, high + 1) if side == 0 else (x, y1, high + 1), 2)
    if frame:
        return
    if side == 0:
        a, u, w = V((x1, y0 - 3, high + 4)), V((0, y1 - y0 + 6, 0)), V((x0 - x1 - 5, 0, low - high - 2))
    else:
        a, u, w = V((x0 - 3, y1, high + 4)), V((x1 - x0 + 6, 0, 0)), V((0, y0 - y1 - 5, low - high - 2))
    L = w.length
    if W.name == "mayan":
        planks("wood", a, w, u, max(4, round(u.length / 6)), 1.8, [(1.5, 1.25, 1.1), (1.1, .95, .85), (1.7, 1.4, 1.2)], ragged=1.8)
        return
    sheet("dark", a, u, w)
    cover, tints = dict(roman=("tile", REDS), viking=("shingle", WOODS), trojan=("orange", BURNT))[W.name]
    tiles(cover, a, u, w, max(4, round(u.length / 7)), max(3, round(L / 7.4)), 1.9, tints, askew=1.9, lift=1.9, sag=1)


def bower(x0, y0, x1, y1, H, R, frame=False):
    """A roof on four posts with two slopes, in the tribe's cover; the ridge runs along y."""
    for x in (x0, x1):
        for y in (y0, y1):
            B((x, y, 0), (x, y, H), 2.6)
        B((x, y0 - 3, H), (x, y1 + 3, H), 2.3)
    m = (x0 + x1) / 2
    for y in (y0, y1):
        B((x0, y, H), (x1, y, H), 2.1)
        B((x0, y, H), (m, y, H + R), 2)
        B((x1, y, H), (m, y, H + R), 2)
    if frame:
        B((m, y0 - 3, H + R), (m, y1 + 3, H + R), 2.3)
        return
    if W.name == "mayan":
        thatch(x0, y0, x1, y1, H - 1, H + R, min(x1 - x0, y1 - y0) / 2 - .6, 6, layers=7)
    elif W.name == "trojan":
        reed_roof(x0, y0, x1, y1, H, R, 5, 5)
    else:
        cover, tints = dict(roman=("board", BOARDS), viking=("shingle", WOODS))[W.name]
        for a, u, w in pitch(x0, y0, x1, y1, H + 2, R, "y", 5, 5):
            sheet("dark", a, u, w)
            tiles(cover, a, u, w, max(4, round(u.length / 7)), 4, 1.9, tints, askew=1.9, lift=1.9)
        B((m, y0 - 6, H + R + 4), (m, y1 + 6, H + R + 4), 2.4)


# ---- walls and towers of soldiers ------------------------------------------------------------------------------------------

def course(a, b, z0, z1, skip=None, pale=False):
    """A wall in the tribe's masonry (the Vikings': logs)."""
    if W.name == "viking":
        d, o = face(a, b)
        L, n = (V((*b, 0)) - V((*a, 0))).length, max(1, round((z1 - z0) / 5.8))
        for i in range(n):
            z, at_, run = z0 + (i + .5) * (z1 - z0) / n, -4, None
            q = -4
            while q <= L + 4:                 # the parts of a log beside the openings
                shut = skip and skip(q, z)
                if run is None and not shut:
                    run = q
                if run is not None and (shut or q + 2 > L + 4):
                    if q - run > 1:
                        tube("timber", (V((*a, z)) + d * run, V((*a, z)) + d * q), 3.1, 8, "cut", .06, tint=rnd.choice(DARK))
                    run = None
                q += 2
    elif W.name == "roman":
        ashlar("stone", a, b, z0, z1, 7.6, 12, 4.6, skip, PALE if pale else GREENISH, bevel=1.2)
    elif W.name == "mayan":
        ashlar("rosy" if pale else "stone", a, b, z0, z1, 7.4, 12, 4.6, skip, TAN, bevel=1.3)
    else:
        ashlar("cream" if pale else "blue", a, b, z0, z1, 7.6, 12, 5, skip, CREAM if pale else COOL, bevel=1.3)


def teeth(x0, y0, x1, y1, z, high=10):
    """The battlements of the tribe round a platform."""
    for a, b in around(x0, y0, x1, y1):
        if W.name == "trojan":
            merlons(a, b, z, 9, high, 5)
            continue
        d, o = face(a, b)
        L = (V((*b, 0)) - V((*a, 0))).length
        n = max(2, round(L / 13))
        for i in range(n):
            p = V((*a, z)) + d * (L * (i + .14) / n)
            if W.name == "viking":
                for k in (0, 1):
                    q = p + d * (L / n * .44 * k + 2)
                    tube("pale", (q - UP * 6, q + UP * (high + r(-1, 1)), q + UP * (high + 6)), [2.5, 2.4, .4], 7, "cut", .05)
            else:
                box("stone" if W.name == "roman" else "rosy", p - o * 5, o * 6.6, UP * high * r(.95, 1.05), d * (L / n * .62), 1.3, .5, tint=rnd.choice(PALE if W.name == "roman" else TAN))


def tower(frame, x0, y0, x1, y1, H, top="roof", gate=None, R=None, slits=True):
    """A tower in the tribe's manner; top: roof, teeth. gate: (side, from, to)."""
    skip = {gate[0]: hole((gate[1], gate[2], 0, 27))} if gate else {}
    out, sides = 4, around(x0, y0, x1, y1)
    R = R or (x1 - x0) * .62
    if frame:
        for a, b in sides:
            course(a, b, 0, 14, skip.get(sides.index((a, b))))
            p, q = V((*a, 0)), V((*b, 0))
            B(p, p + UP * H, 2.6)
            for z in (H * .5, H):
                B(p + UP * z, q + UP * z, 2.2)
            B(p + UP * 14, q + UP * H * .5, 1.8)
        return
    core("dark", x0 + 3, y0 + 3, x1 - 3, y1 - 3, 0, H)
    for i, (a, b) in enumerate(sides):
        if W.name == "viking":
            boulder_wall(a, b, 0, 15, 8)
        elif not gate or gate[0] != i:
            d, o = face(a, b)
            e = (o - d) * 3, (o + d) * 3
            course((a[0] + e[0].x, a[1] + e[0].y), (b[0] + e[1].x, b[1] + e[1].y), 0, 13, None, True)
        course(a, b, 0, H, skip.get(i))
        if slits and i < 2:
            L = (V((*b, 0)) - V((*a, 0))).length
            slit(a, b, L / 2, H * (.62 if gate and gate[0] == i else .45), W.tints[2], W.stone, 4, 11)
    if gate:
        opening(*sides[gate[0]], gate[1], gate[2], 0, 27, W.wood, W.plank, 2.4, 3, [(1, .9, .8), (.8, .7, .62)])
    box(W.stone if W.name != "viking" else "pale", (x0 - out, y0 - out, H - 3), (x1 - x0 + 2 * out, 0, 0), (0, y1 - y0 + 2 * out, 0), (0, 0, 4), 1, .3, tint=W.tints[2])
    planks(W.plank, (x0 - out + 1, y0 - out + 1, H + 1), (x1 - x0 + 2 * out - 2, 0, 0), (0, y1 - y0 + 2 * out - 2, 0), 6, 1.4, WOODS, .4, .5)
    teeth(x0 - out, y0 - out, x1 + out, y1 + out, H + 1, 9)
    if top == "teeth":
        flag((x0 + x1) / 2, (y0 + y1) / 2, H + 3)
        return
    u0, v0, u1, v1, h = x0 + 1, y0 + 1, x1 - 1, y1 - 1, H + 22
    for x in (u0, u1):
        for y in (v0, v1):
            B((x, y, H), (x, y, h), 2.4)
    for a, b in around(u0, v0, u1, v1):
        B((*a, h), (*b, h), 2.2)
    m = (x0 + x1) / 2
    if W.name == "roman":
        hip("tile", u0, v0, u1, v1, h, h + R, (u1 - u0) / 2 - 1, 7, 5, 8, REDS, 1.9, .28, "slab")
        flag(m, (y0 + y1) / 2, h + R + 2)
    elif W.name == "viking":
        viking_roof(u0, v0, u1, v1, h, R, "scale", GREYS, 7, 5, 6, 8, False, 5, size=.8)
        flag(m, v0 - 6, h + R + 8)
    elif W.name == "mayan":
        thatch(u0, v0, u1, v1, h - 1, h + R, min(u1 - u0, v1 - v0) / 2 - .6, 7, layers=8)
        flag(m, (y0 + y1) / 2, h + R)
    else:
        hip("orange", u0, v0, u1, v1, h, h + R, (u1 - u0) / 2 - 1, 7, 5, 8, BURNT, 1.9, .28, "cream")
        flag(m, (y0 + y1) / 2, h + R + 2)


def rampart(frame, a, b, H, skip=None, top=True):
    """A wall of a fortress from a to b."""
    d, o = face(a, b)
    L = (V((*b, 0)) - V((*a, 0))).length
    course(a, b, 0, 12 if frame else H, skip)
    if frame:
        return
    p = V((*a, 0)) - o * 9
    course((p + d * L).xy, p.xy, 0, H)
    box(W.floor, V((*a, H - 1)) + o * 1, d * L, o * -11, UP * 2.4, .6, .2, tint=(.9, .9, .9))
    if top:
        n = max(1, round(L / 12))
        for i in range(n):
            q = V((*a, H)) + d * (L * (i + .2) / n)
            if W.name == "viking":
                tube("pale", (q + d * 3 - UP * 8, q + d * 3 + UP * 8, q + d * 3 + UP * 14), [2.6, 2.5, .4], 7, "cut", .05)
            else:
                box(W.stone, q - o * 3, o * 5, UP * 9, d * L / n * .58, 1.2, .4, tint=rnd.choice(W.tints))


def banner(x, y, high=44, color=(1, .18, .14), size=1.0):
    """A long cloth on a pole with a cross-bar."""
    B((x, y, 0), (x, y, high), 1.8)
    s = V((.7071, -.7071, 0)) * 7.4 * size
    c = V((x, y, high - 3)) + V((-1.6, -1.6, 0))
    tube(W.wood, (c - s * 1.15, c + s * 1.15), 1.2, 6)
    rows = 6
    vs = [c + s * e * (1 - .0 * j) - UP * (j * 4.4 * size) + V((-1, -1, 0)) * math.sin(j * 1.1) * .8 for j in range(rows) for e in (-1, 1)] + [c - UP * (rows * 4.4 + 2) * size]
    piece("cloth", vs, [(2 * j, 2 * j + 1, 2 * j + 3, 2 * j + 2) for j in range(rows - 1)] + [(2 * rows - 2, 2 * rows - 1, 2 * rows)], tint=color, vary=.1)
    rock("brass", (x, y, high + 1.5), (2, 2, 2.6), 1, 0)


def palisade(points, high=26, q=3):
    """Trunks with pointed ends side by side."""
    for a, b in zip(points, points[1:]):
        a, b = V((*a, 0)), V((*b, 0))
        n = max(1, round((b - a).length / (q * 1.9)))
        for i in range(n):
            p, h = a.lerp(b, (i + .5) / n), high * r(.92, 1.06)
            tube(W.plank if W.name != "mayan" else "wood", (p, p + UP * h, p + UP * (h + q * 2.2)), [q, q * .95, .3], 7, "cut", .05, tint=rnd.choice(WOODS))


def fence(points, high=12, q=1.5, rails=2):
    for a, b in zip(points, points[1:]):
        a, b = V((*a, 0)), V((*b, 0))
        n = max(1, round((b - a).length / 15))
        for i in range(n + 1):
            p = a.lerp(b, i / n)
            B(p, p + UP * (high + r(0, 2)), q)
        for k in range(rails):
            z = high * (k + .8) / rails
            B(a + UP * z + (a - b).normalized() * 2, b + UP * z + (b - a).normalized() * 2, q * .7)


# ---- arms --------------------------------------------------------------------------------------------------------------

def helmet(x, y, z, s=1.0, tint=(1, 1, 1), crest_=None):
    with at(x, y, z, 215, s):
        lathe(W.iron, [(4.6, 0), (4.9, 3), (4.4, 6.4), (2.4, 9), (.1, 10)], 18, tint=tint, vary=.05)
        tube("brass", [polar(i * 24, 4.9, 1) for i in range(16)], .8, 5, wobble=0)
        if W.name == "viking":
            for e in (-1, 1):
                bent("bone", (0, e * 4.4, 6), (0, e * 9, 8), (0, e * 9, 14), [1.5, 1.3, 1, .7, .3], 4)
        else:
            for i in range(7):
                blade("cloth", (3 - i * 1.3, 0, 9.4 - abs(i - 2) * .5), (-1.4, 0, 6), 2.4, (0, 1, 0), 0, tint=crest_ or (1, .15, .12))


def anvil(x, y, turn=20):
    with at(x, y, 0, turn):
        tube(W.dark, ((0, 0, 0), (0, 0, 9)), 6.4, 12, "cut", .06)
        box(W.iron, (-4, -2.6, 9), (8, 0, 0), (0, 5.2, 0), (0, 0, 3), .8, .2)
        box(W.iron, (-7, -3.2, 12), (13, 0, 0), (0, 6.4, 0), (0, 0, 4), .8, .2, tint=(1.3, 1.3, 1.35))
        tube(W.iron, ((6, 0, 14), (12, 0, 14.6)), (2.4, .4), 7, tint=(1.3, 1.3, 1.35))
        B((-2, -2, 17), (4, 6, 17), .9)
        box(W.iron, (-4.4, -4, 15.8), (3, 0, 0), (0, 5, 0), (0, 0, 3), .5, .2)


def axe(a, b, s=1.0, twin=True):
    """A battle axe whose shaft runs from a to b (its head)."""
    a, b = V(a), V(b)
    d = (b - a).normalized()
    tube(W.dark, (a, b), 1.1 * s, 6, tint=(1.3, 1.2, 1.1))
    u = d.cross(V((-.6, -.6, .5))).normalized()
    for e in (-1, 1) if twin else (1,):
        c = b - d * 4 * s
        vs = [c - d * 1.5 * s, c + d * 1.5 * s, c + u * e * 7 * s + d * 6 * s, c + u * e * 8.4 * s, c + u * e * 7 * s - d * 6 * s]
        piece("steel", vs, [(0, 1, 2, 3), (0, 3, 4)], tint=(1.5, 1.5, 1.55), vary=.1)


def target(x, y, turn, s=11):
    """Rings on a stand of three legs; it looks to -x."""
    with at(x, y, 0, turn):
        for e in (-1, 1):
            B((3, e * 8, 0), (0, e * 3, 30), 1.5)
        B((14, 0, 0), (0, 0, 30), 1.5)
        for i, (q, t) in enumerate(((1, (1.0, .95, .85)), (.76, (1, .2, .15)), (.52, (1, .95, .85)), (.28, (1, .2, .15)))):
            piece("straw" if i == 0 else "cloth", [(-2.2 - i * .5, q * s * math.cos(w * .2618), 19 + q * s * math.sin(w * .2618)) for w in range(24)], [tuple(range(24))], tint=t, vary=.1)
        tube(W.wood, [(-2, s * math.cos(w * .2618), 19 + s * math.sin(w * .2618)) for w in range(25)], 1.3, 6, wobble=0)
        for p in ((3, 22), (-4, 16)):
            tube("cut", ((-3, p[0], p[1]), (-13, p[0] + 1, p[1] + 2)), .6, 5)


def dummy(x, y, turn=45, s=1.0, coat=(1, .2, .15)):
    """A figure of straw with a helmet and a shield."""
    with at(x, y, 0, 0, s):
        B((0, 0, 0), (0, 0, 34), 1.8)
        with at(turn=-45):
            tube("straw", ((-12, 0, 26), (12, 0, 26)), 2.6, 8, tint=(1, .9, .7))
            lathe("straw", [(4, 11), (6.6, 15), (6.8, 24), (5, 29), (2, 31)], 16)
            lathe("cloth", [(7, 16), (7.1, 23)], 16, tint=coat)
            tube("rope", [polar(w * 24, 6.9, 15.4) for w in range(16)], .9, 5, wobble=0)
            rock("sack", (0, 0, 35.4), (4.2, 4.2, 4.8), .95, .05)
        shield((-7, -5, 22), 200, 6.4, (1.5, .5, .4))


def arms(x, y, turn, n=4, high=32):
    rack(x, y, turn, W.wood, W.iron, n, high)


# ---- yard ---------------------------------------------------------------------------------------------------------------

def table(x, y, turn=0, L=24, deep=10, h=11, cloth=None):
    with at(x, y, 0, turn):
        for a in (-1, 1):
            for b in (0, 1):
                B((b * (deep - 3) + 1.5, a * (L / 2 - 2.4), 0), (b * (deep - 3) + 1.5, a * (L / 2 - 2.4), h), 1.4)
        planks(W.plank, (0, -L / 2, h), (0, L, 0), (deep, 0, 0), 3, 1.8, WOODS, .4, .6)
        if cloth:
            box("cloth", (-.4, -L * .36, h + 1.8), (deep + .8, 0, 0), (0, L * .72, 0), (0, 0, .6), .2, .1, tint=cloth)


def settle_(x, y, turn=0, L=22):
    """A bench to sit on."""
    with at(x, y, 0, turn):
        for a in (-1, 1):
            B((2, a * (L / 2 - 3), 0), (2, a * (L / 2 - 3), 6), 1.6)
        planks(W.plank, (0, -L / 2, 6), (0, L, 0), (5, 0, 0), 1, 1.6, WOODS)


def mugs(x, y, turn, L, h=13, n=3):
    with at(x, y, h, turn):
        for i in range(n):
            with at(r(2, 8), (i - (n - 1) / 2) * L / n):
                lathe(W.pot if i % 2 else W.dark, [(1.7, 0), (1.9, 4), (1.3, 4), (.1, 3.4)], 10, vary=.1)


def loaves(x, y, z, n=5, spread=(4, 9)):
    for i in range(n):
        rock("clay", (x + r(-1, 1) * spread[0], y + (i - (n - 1) / 2) * 2 * spread[1] / n, z + 1.6), (3, 2.2, 2), .95, .06, tint=rnd.choice(LOAF))


def fruits(x, y, z, q, colors, count=16, high=3, size=1.9):
    """Something round in a heap."""
    for i in range(count):
        p = polar(i * 137.5, q * math.sqrt((i + .5) / count))
        rock("fruit", (x + p.x, y + p.y, z + high * (1 - (i + .5) / count)), (size, size, size), 1, 0, None, 1, tint=rnd.choice(colors), vary=.25)


def full(x, y, q, colors, size=1.9, count=18):
    """A basket full of something round."""
    basket("cut", W.dark, x, y, q, q * 1.1)
    fruits(x, y, q * 1.05, q - 1.2, colors, count, 3, size)


def stall(x, y, turn, colors, kind=0, L=34):
    """A table with goods under a striped cloth; one buys at its left side (-x)."""
    with at(x, y, 0, turn):
        for a in (-1, 1):
            B((18, a * L / 2, 0), (18, a * L / 2, 37), 2)
        awning("cloth", (19, L / 2 + 3, 38), (0, -L - 6, 0), (-26, 0, -9), 8, colors, (.06, .94), W.wood, 3)
        table(0, 0, 0, L - 4, 13, 12)
        if kind == 0:
            for i, c in enumerate((((1, .2, .1), (1, .5, .1)), ((.4, .8, .2), (.7, .9, .2)), ((.9, .7, .1), (1, .85, .2)))):
                with at(6, (i - 1) * 9.6, 14):
                    basket("cut", W.dark, 0, 0, 4.2, 3.6)
                    fruits(0, 0, 3.4, 3.2, c, 10, 2, 1.6)
        elif kind == 1:
            for i, c in enumerate(BRIGHT[:4]):
                tube("cloth", ((1, -11 + i * 7, 15.6), (12, -11 + i * 7, 15.6)), 2.5, 10, tint=c)
            tube("cloth", ((1, -7, 20), (12, -7, 20)), 2.4, 10, tint=BRIGHT[4])
        else:
            for i in range(4):
                jar(W.pot, 6, -11 + i * 7.4, 3, 8 + i % 2 * 2, z=14, handles=False)


def cart(x, y, turn=0, load=None):
    """Two wheels and a shaft that rests on the ground."""
    with at(x, y, 0, turn):
        for e in (-9, 9):
            wheel(W.dark, W.iron, (0, e, 8), (0, 1, 0), 8, 2, 6, 2)
        planks(W.plank, (-13, -6.6, 9), (26, 0, 0), (0, 13.2, 0), 4, 1.4, WOODS)
        for e in (-7, 7):
            planks(W.plank, (-13, e, 10), (26, 0, 0), (0, 0, 7), 2, 1.2, WOODS)
        for e in (-4, 4):
            B((-13, e, 9.6), (-34, e, 2), 1.3)
        if load:
            load()


def sign(x, y, what, high=40, turn=0):
    """A board on a post: mug, bed."""
    with at(x, y, 0, turn):
        B((0, 0, 0), (0, 0, high), 2)
        B((-1, 2, high - 3), (-1, -16, high - 3), 1.5)
        box(W.plank, (-2, -15, high - 17), (1.6, 0, 0), (0, 12, 0), (0, 0, 12), .5, .3, tint=(.7, .6, .55))
        with at(-3, -9, high - 15):
            if what == "mug":
                box("gilt", (-1, -2.6, 1), (1, 0, 0), (0, 5, 0), (0, 0, 7), .5, .1)
                box("wool", (-1.6, -3.2, 7), (1.6, 0, 0), (0, 6.2, 0), (0, 0, 2.4), .6, .1)
                tube("gilt", ((-.6, -2.8, 6), (-.6, -4.6, 5), (-.6, -4.6, 3), (-.6, -2.8, 2)), .7, 5, wobble=0)
            else:
                box("gilt", (-1, -4.6, 2), (1, 0, 0), (0, 9.2, 0), (0, 0, 2), .3, .1)
                box("gilt", (-1, 3.6, 2), (1, 0, 0), (0, 1.2, 0), (0, 0, 6), .2, .1)
                box("wool", (-1.4, 0, 4), (1, 0, 0), (0, 3.2, 0), (0, 0, 2), .4, .1)


def oven(x, y, q, h, turn=215, stone=None, tints=None, dome=True, wide=24):
    """A round oven, black and glowing inside."""
    stone, tints = stone or W.stone, tints or W.tints
    with at(x, y):
        drum(stone, q * 1.06, q, 0, h, 6.6, 9, 5, lambda w, z: min((w - turn) % 360, (turn - w) % 360) < wide and z < h * .62, tints)
        lathe("dark", [(q - 4, 0), (q - 4, h * .9), (.1, h)], 16, vary=0)
        fire("ember", polar(turn) * (q - 3.4), polar(turn), q * .9, h * .7, 24)
        if dome:
            clods(stone, [(q, h), (q * .9, h + q * .42), (q * .62, h + q * .78), (q * .3, h + q * .98)], 7, 2, tints, rough=.25, wild=.1)
            lathe("dark", [(q - 1, h), (q * .8, h + q * .4), (q * .3, h + q * .9), (.1, h + q)], 18, vary=0)
            lathe(stone, [(4.6, h + q * .86), (4.4, h + q * 1.2), (3, h + q * 1.2), (.1, h + q * 1.1)], 12, vary=.1, tint=(.6, .55, .5))
            smoke((0, 0, h + q * 1.3))


def kettle(x, y, q=12, fill="liquor", mat=None, turn=215):
    """A big kettle over a fire between stones."""
    with at(x, y):
        drum(W.stone, q + 2, q + 1, 0, 9, 7, 10, 5, lambda w, z: min((w - turn) % 360, (turn - w) % 360) < 26, W.tints)
        lathe("dark", [(q - 3, 0), (q - 3, 8.6), (.1, 8.6)], 16, vary=0)
        fire("ember", polar(turn) * (q - 1), polar(turn), q, 9, 22)
        lathe(mat or ("copper" if "copper" in MATERIAL else "brass"), [(q * .7, 8), (q, 12), (q * 1.05, 18), (q * .92, 23), (q, 24.4), (q * .9, 24.4)], 26, vary=.05, tint=(1, .9, .8))
        lathe(fill, [(q * .9, 23.4), (.1, 23.8)], 20, vary=.1)
        smoke((0, 0, 27))


def bed(x0, y0, x1, y1, rows, step, plant, edge=True, soil="earth", high=3):
    """Tilled ground in a rim of stones, `plant(x, y)` in rows along y."""
    poly(soil, [(x0, y0, high - .6), (x1, y0, high - .6), (x1, y1, high - .6), (x0, y1, high - .6)], tint=(.9, .8, .7), vary=.1)
    if edge:
        for a, b in around(x0, y0, x1, y1):
            d, o = face(a, b)
            L = (V((*b, 0)) - V((*a, 0))).length
            n = max(1, round(L / 9))
            for i in range(n):
                box(W.stone if W.name != "viking" else "pale", V((*a, 0)) + d * L * i / n, d * (L / n - .5), o * 4, UP * (high + 1), 1, .4, tint=rnd.choice(W.tints))
    for i in range(rows):
        x = x0 + (x1 - x0) * (i + .5) / rows
        for k in range(8):                     # the ridge it stands on
            y = y0 + (y1 - y0) * (k + .5) / 8
            rock(soil, (x, y, high - .4), ((x1 - x0) / rows * .32, (y1 - y0) / 15, 1.8), .9, .3, tint=rnd.choice([(.8, .7, .6), (1.05, .9, .8)]))
        m = max(1, round((y1 - y0) / step))
        for k in range(m):
            if plant:
                plant(x + r(-1, 1), y0 + (y1 - y0) * (k + .5) / m + r(-1, 1))


def bush(x, y, s=8, color=None, z=0, count=34, berries_=9, mat="leaf", tints=LEAFY):
    """A round bush, with berries if it has a colour."""
    pts = []
    for i in range(count):
        w, k = i * 137.5, (i + .5) / count
        p = polar(w, s * math.sqrt(1 - (2 * k - 1) ** 2), s * .95 + s * .85 * (2 * k - 1))
        pts.append((x + p.x, y + p.y, z + p.z))
    rock(mat, (x, y, z + s * .9), (s * .72, s * .72, s * .7), .95, .2, tint=(.35, .42, .35))
    leaves(mat, pts, s * .46, tints)
    if color:
        for _ in range(berries_):
            w, h = r(150, 300), r(.5, 1.5)
            p = polar(w, s * .98 * math.sqrt(max(.1, 1 - (h - 1) ** 2)), s * h)
            rock("fruit", (x + p.x, y + p.y, z + p.z), (1.5, 1.5, 1.5), 1, 0, None, 1, tint=color, vary=.2)


def tree(x, y, high, crown, count=150, tints=LEAFY, trunk=3.6, lianas=0, fruit=None, lean=0, palm=False):
    """A trunk with a crown of several tufts."""
    top = V((x + lean, y, high))
    tube("bark", ((x, y, 0), (x + lean * .3, y + 1, high * .5), top), [trunk * 1.35, trunk, trunk * .7], 9, None, .1)
    if palm:
        for i in range(11):
            o = polar(i * 360 / 11 + r(-9, 9))
            for k in range(9):
                t = k / 9
                p = top + o * crown * t + UP * (crown * .5 * t - crown * .95 * t * t)
                for e in (-1, 1):
                    blade("leaf", p, o.cross(UP) * e * crown * .34 * (1 - t * .6) + o * crown * .2 - UP * 2, 2.6, UP, .3, tint=rnd.choice(tints))
        return
    for i in range(5):
        o = polar(i * 72 + 20, crown * .52, (i % 2) * crown * .24)
        tube("bark", (top - UP * high * .2, top + o + UP * crown * .1), [trunk * .5, trunk * .25], 6)
    for i in range(6):
        c = top + (polar(i * 72 + 20, crown * .5, crown * .12 + (i % 2) * crown * .24) if i < 5 else UP * crown * .6)
        s = crown * .6
        rock("leaf", c, (s * .74, s * .74, s * .6), .95, .25, tint=(.34, .42, .34))
        pts = []
        for k in range(count // 6):
            h = (k + .5) / (count // 6) * 2 - 1
            pts.append(c + polar(k * 137.5, s * math.sqrt(1 - h * h), s * .82 * h))
        leaves("leaf", pts, crown * .28, tints)
    for i in range(lianas):
        w = 130 + 190 * i / max(1, lianas - 1)
        p = top + polar(w, crown * r(.5, .98), r(0, crown * .2))
        long = high * r(.45, .8)
        tube("vine", [p + V((math.sin(k * 1.3 + i) * 1.2, math.cos(k + i) * 1.2, -long * k / 6)) for k in range(7)], 1.0, 5, tint=rnd.choice(VINES))
        leaves("vine", [p + V((r(-1, 1), r(-1, 1), -long * r(.1, 1))) for _ in range(6)], 3.4, VINES)
    if fruit:
        for i in range(10):
            p = V((x + lean * r(.3, .9), y, high * r(.35, .95))) + polar(r(160, 290), trunk * 1.3)
            rock("fruit", p, (1.9, 1.9, 3.4), 1, .05, tint=rnd.choice(fruit), vary=.15)


def sprout(x, y, z=2, s=5, tints=LEAFY, n=7):
    """A young plant."""
    tube("vine", ((x, y, z), (x, y, z + s)), .6, 5)
    leaves("leaf", [(x + r(-1, 1) * s * .4, y + r(-1, 1) * s * .4, z + s * r(.5, 1.3)) for _ in range(n)], s * .62, tints)


def pond(x0, y0, x1, y1, fish=4, high=6, stone=True):
    """Water in a rim of stones."""
    if stone:
        pit(x0, y0, x1, y1, W.stone, W.tints, "water", high, 5.4, 9)
    else:
        m, n = ((x0 + x1) / 2, (y0 + y1) / 2), 22
        pts = [(m[0] + (x1 - x0) / 2 * r(.88, 1.06) * math.cos(w * 2 * math.pi / n), m[1] + (y1 - y0) / 2 * r(.88, 1.06) * math.sin(w * 2 * math.pi / n), .6) for w in range(n)]
        poly("water", pts)
    for i in range(fish):
        x, y, w = r(x0 + 5, x1 - 5), r(y0 + 5, y1 - 5), r(0, 360)
        with at(x, y, (high - 2) if stone else 1, w):
            fish_(0, 0, 0, 5.4)


def fish_(x, y, z, L=7, up=False, tint=None):
    """One fish: lying along x, or hanging with its head down."""
    d = V((0, 0, -1)) if up else V((1, 0, 0))
    u = V((.7071, -.7071, 0)) if up else V((0, 1, 0))
    c = V((x, y, z)) + d * L * .5
    n = d.cross(u)
    tint = tint or rnd.choice(FISH)
    rock("fruit", c, (L * .5, L * .2, L * .16), 1, .02, (d, u, n), 1, tint=tint, vary=.15)
    t = c - d * L * .42
    piece("fruit", [t, t - d * L * .28 + u * L * .2, t - d * L * .28 - u * L * .2], [(0, 1, 2)], tint=tint, vary=.1)


def fish_rack(a, b, h, n, rows=2, meat=False):
    """Fish, and some hams, that hang from poles."""
    a, b = V((*a, 0)), V((*b, 0))
    for p in (a, b):
        B(p, p + UP * (h + 2), 1.9)
    for k in range(rows):
        z = h - k * 15
        tube(W.wood, (a + UP * z, b + UP * z), 1.3, 7, "cut")
        for i in range(n):
            p = a.lerp(b, (i + .7) / (n + .4))
            if meat and i % 3 == 1:
                rock("leather", p + UP * (z - 6) + V((-1, -1, 0)), (2.6, 2.6, 4.4), .98, .05, tint=(1.3, .7, .6))
            else:
                fish_(p.x - 1, p.y - 1, z - 1, 10, True)


def sheaf(x, y, h=24, q=4, tint=(1, 1, 1), mat="straw", turn=None):
    """Reed or straw in a bundle that stands."""
    for i in range(60):
        o, s = polar(r(0, 360)), math.sqrt(rnd.random())
        blade(mat, V((x, y, 0)) + o * q * s, o * q * s * .5 + UP * h * r(.8, 1.1), 1.5, (-.6, -.6, .5), 0, tint=mix(tint, (.7, .6, .45), r(0, .6)))
    tube("rope", [V((x, y, h * .5)) + polar(w * 30, q * 1.05) for w in range(13)], 1, 5, wobble=0, tint=(.8, .6, .4))


def reeds(x0, y0, x1, y1, n=70, h=26):
    """Reed in the water."""
    for _ in range(n):
        x, y = r(x0, x1), r(y0, y1)
        blade("leaf", (x, y, 0), (r(-3, 3), r(-3, 3), h * r(.7, 1.15)), 1.7, (-.6, -.6, .4), .2, tint=rnd.choice(LEAFY + [(1.3, 1.1, .6)]))
        if rnd.random() < .2:
            tube("mud", ((x, y, h * .8), (x, y, h * 1.05)), 1.1, 6, tint=(.7, .5, .4))


def loom(x, y, turn=0, tint=(1, .2, .15), high=36):
    """An upright loom with half a cloth; it looks to -x."""
    with at(x, y, 0, turn):
        for e in (-14, 14):
            B((0, e, 0), (0, e, high), 2)
            B((-8, e, 1.5), (9, e, 1.5), 1.8)
        for z in (7, high - 2):
            tube(W.wood, ((0, -18, z), (0, 18, z)), 2.2, 9, "cut")
        for i in range(13):
            tube("wool", ((-2, -12 + i * 2, 8), (-2, -12 + i * 2, high - 3)), .5, 4, wobble=0)
        box("cloth", (-3, -12.6, 8), (1.2, 0, 0), (0, 25.2, 0), (0, 0, 13), .3, .1, tint=tint)
        for k in range(3):
            box("cloth", (-3.5, -12.6, 10 + k * 4), (.8, 0, 0), (0, 25.2, 0), (0, 0, 1.4), .2, .1, tint=(1, .9, .5))


def yarns(x, y, colors=BRIGHT, q=7):
    basket("cut", W.dark, x, y, q, q)
    for i in range(7):
        p = polar(i * 137.5, (q - 3) * math.sqrt((i + .5) / 7))
        rock("wool", (x + p.x, y + p.y, q + 1.4 * (i < 3)), (2.8, 2.8, 2.6), 1, .04, tint=colors[i % len(colors)])


def line(a, b, h, colors=BRIGHT, n=4, long=17):
    """Cloths that hang on a pole."""
    hung(a, b, h, n, W.wood, ("cloth",), long, colors, q=1.6, wide=.88)


def hanks(a, b, h, colors, n=6, long=15):
    """Yarn in loops on a pole."""
    a, b = V((*a, 0)), V((*b, 0))
    for p in (a, b):
        B(p, p + UP * (h + 2), 1.8)
    tube(W.wood, (a + UP * h, b + UP * h), 1.5, 7, "cut")
    for i in range(n):
        p, c = a.lerp(b, (i + .7) / (n + .4)) + UP * h, colors[i % len(colors)]
        d = (b - a).normalized() * 1.5
        for e in (-1, 0, 1):
            tube("gilt" if c == "gilt" else "wool", (p - d + V((-1, -1, 1.4)) * 1, p - d * (1.3 + e * .3) - UP * long * .8, p - UP * long * (1 + e * .04), p + d * (1.3 + e * .3) - UP * long * .8, p + d + V((-1, -1, 1.4)) * 1), 1.1, 5,
                 tint=(1, 1, 1) if c == "gilt" else c)


def coil(x, y, z=0, q=7, rings=4, tint=(1, 1, 1)):
    """A rope rolled up."""
    for i in range(rings):
        tube("rope", [V((x, y, z + 1.4 + i * 2.3)) + polar(w * 24, q * (1 - .05 * i)) for w in range(16)], 1.5, 6, wobble=.03, tint=tint)


def beehive(x, y, z=0, s=1.0):
    """A skep of straw."""
    with at(x, y, z, 0, s):
        for i in range(7):
            t = i / 7
            q = 7.4 * math.sqrt(1 - t * t * .96)
            tube("straw", [polar(w * 24, q, 1.4 + i * 2.1) for w in range(16)], 1.5, 6, wobble=.03, tint=mix((1, .92, .7), (.8, .62, .4), (i % 2) * .6))
        lathe("dark", [(6.4, 1), (.1, 14)], 12, vary=0)
        rock("dark", polar(215, 8.2, 3), (1.6, 1.6, 1.6), 1, 0)


def sheep(x, y, turn=0, s=1.0, head=(.25, .2, .2)):
    with at(x, y, 0, turn, s):
        for a in (-4, 4):
            for b in (-2, 2):
                tube("dark", ((a, b, 0), (a, b, 5)), .9, 5)
        rock("wool", (0, 0, 8.4), (7, 4.4, 4.6), .95, .3, vary=.08)
        for _ in range(16):
            w, h = r(0, 360), r(-.2, 1)
            p = polar(w, math.sqrt(1 - h * h))
            rock("wool", (p.x * 6.6, p.y * 4.2, 8.4 + h * 4.4), (2, 1.8, 1.8), 1, .2, fine=1, vary=.2)
        rock("umber", (8.4, 0, 9.6), (2.8, 1.9, 2.2), .95, .05, tint=head)
        for e in (-1, 1):
            rock("umber", (7, e * 2.6, 10.6), (.9, 1.5, .7), 1, 0, fine=1, tint=head)


def deer(x, y, turn=0, s=1.0, horns=True):
    with at(x, y, 0, turn, s):
        t = (1.5, 1.25, 1)
        for a in (-5, 5):
            for b in (-1.8, 1.8):
                tube("fur", ((a, b, 9), (a + r(-.6, .6), b, 0)), [1.3, .7], 6, tint=t)
        rock("fur", (0, 0, 11.6), (7.4, 3, 3.6), .96, .05, tint=t)
        tube("fur", ((5.6, 0, 13), (9, 0, 19)), [2.2, 1.5], 8, tint=t)
        rock("fur", (10.8, 0, 20), (3, 1.5, 1.6), .96, .03, tint=t)
        rock("wool", (-7.4, 0, 13), (1, 1.2, 1.6), 1, 0)
        for e in (-1, 1):
            rock("fur", (8.6, e * 2, 21.4), (.7, 1.6, .9), 1, 0, fine=1, tint=t)
            if horns:
                tube("cut", ((9.4, e, 21.4), (8, e * 4, 26), (9.4, e * 5, 30)), [.8, .6, .3], 5)
                tube("cut", ((8, e * 4, 26), (11.4, e * 4.4, 28)), [.6, .3], 5)


def boat(x, y, turn=0, L=62, half=False, z=0, wide=11, lie=True):
    """A flat boat along x, its bow at -x; half: still without planks at one side, so one sees the ribs."""
    with at(x, y, z, turn):
        n, rows, h = 12, 4, 13
        pt = lambda t, k, e: V((-L / 2 + L * t, e * wide * math.sin(math.pi * (.06 + .88 * t)) ** .55 * (.5 + .5 * (k / rows) ** .6), 3 + h * k / rows + 7 * (2 * t - 1) ** 4 * (k / rows + .2)))
        for e in (1, -1):
            for k in range(rows):
                if half and e == -1 and k > 0:
                    continue
                for i in range(n):
                    a, b, c, d = pt(i / n, k, e), pt((i + 1) / n, k, e), pt((i + 1) / n, k + 1.05, e), pt(i / n, k + 1.05, e)
                    piece(W.plank, [a, b, c, d], [(0, 1, 2, 3)], [V((0, 1, 0)), UP, V((1, 0, 0))], V((0, k, 0)), tint=WOODS[(k * 2 + (e > 0)) % 5], vary=.05, id=(.1 + .2 * k, .5, .4 + .2 * (i // 6)))
            tube(W.wood, [pt(i / n, rows + .1, e) for i in range(n + 1)], 1.1, 6, wobble=0)
        poly(W.dark, [pt(i / n, .6, 1) for i in range(n + 1)] + [pt(i / n, .6, -1) for i in range(n, -1, -1)], tint=(.9, .85, .8))
        for i in range(1, n, 2 if half else 3):
            tube(W.wood, [pt(i / n, k, -1) for k in (4.3, 3, 1.6, .5)] + [pt(i / n, k, 1) for k in (.5, 1.6, 3, 4.2)], 1.1, 6, wobble=0)
        if not half:
            for t in (.34, .62):
                B(pt(t, 3.2, -1), pt(t, 3.2, 1), 1.6)
        if lie:
            for t in (.24, .74):
                B((-L / 2 + L * t, -wide - 5, 1.6), (-L / 2 + L * t, wide + 5, 1.6), 2.4)


def shore(x0, y0, x1, y1):
    """Water before the left of a yard."""
    n = 16
    pts = [(x1 + r(-4, 3), y0 + (y1 - y0) * i / n, .3) for i in range(n + 1)] + [(x0 + 8 * abs(2 * i / n - 1) ** 3 + r(-2, 2), y1 - (y1 - y0) * i / n, .3) for i in range(n + 1)]
    poly("water", pts)
    for i in range(7):
        x, y = r(x0 + 8, x1 - 6), r(y0 + 8, y1 - 8)
        tube("water", ((x, y - 5, .8), (x + 1, y, 1), (x, y + 5, .8)), .6, 4, tint=(2, 1.6, 1.3))
    for i in range(10):
        rock(W.rock, (x1 + r(-3, 3), y0 + (y1 - y0) * (i + .5) / 10, 1), (r(2, 4.4), r(2, 4), r(1.6, 3)), .74, .35, tint=rnd.choice(W.tints))


def ladder(x, y, h, turn=0, lean=.24):
    with at(x, y, 0, turn):
        for e in (-4, 4):
            B((0, e, 0), (h * lean, e, h), 1.3)
        n = round(h / 6)
        for i in range(n):
            z = h * (i + .6) / n
            tube(W.wood, ((z * lean, -4.6, z), (z * lean, 4.6, z)), .9, 6, "cut")


def cabin(x0, y0, x1, y1, z, h, R, posts=True, frame=False):
    """A lookout: a platform with a rail under its own roof, on four posts."""
    for x in (x0, x1):
        for y in (y0, y1):
            B((x, y, 0), (x, y, z + h), 2.7)
    for a, b in around(x0, y0, x1, y1):
        p, q = V((*a, 0)), V((*b, 0))
        n = max(1, round(z / 34))
        for i in range(n):
            B(p + UP * z * i / n, q + UP * z * (i + 1) / n, 1.6)
        for k in (0, 10, h):
            B(p + UP * (z + k), q + UP * (z + k), 2)
        if not frame:
            m = 5
            for i in range(m):
                c = p.lerp(q, (i + .5) / m)
                box(W.plank, c + UP * (z + 1) - (q - p).normalized() * 2.4, (q - p).normalized() * 4.6, face(a, b)[1] * 1.4, UP * 9, .4, .3, tint=rnd.choice(WOODS))
    if frame:
        return
    planks(W.plank, (x0 - 2, y0 - 2, z), (x1 - x0 + 4, 0, 0), (0, y1 - y0 + 4, 0), 5, 1.6, WOODS)
    top = z + h
    m = (x0 + x1) / 2
    if W.name == "mayan":
        thatch(x0, y0, x1, y1, top - 1, top + R, min(x1 - x0, y1 - y0) / 2 - .6, 6, layers=7)
        return (m, (y0 + y1) / 2, top + R)
    if W.name == "viking":
        viking_roof(x0, y0, x1, y1, top, R, "shingle", WOODS, 6, 4, 6, 7, False, 4, size=.7)
        return (m, y0 - 6, top + R + 7)
    cover, tints, edge = ("tile", REDS, "slab") if W.name == "roman" else ("orange", BURNT, "cream")
    hip(cover, x0, y0, x1, y1, top, top + R, (x1 - x0) / 2 - 1, 7, 4, 8, tints, 1.9, .28, edge)
    return (m, (y0 + y1) / 2, top + R + 2)


def clamp(x, y, q, h, burning=True):
    """A heap of logs under earth that smoulders."""
    with at(x, y):
        split_logs("bark", "cut", round(q * 1.9), q * 1.02, q * .6, 0, h * .42, 2.6, WOODS)
        lathe("dark", [(q * .9, 0), (q * .7, h * .5), (.1, h)], 18, vary=0)
        clods("sod", [(q * .9, h * .3), (q * .74, h * .6), (q * .42, h * .88), (3, h)], 5.4, 2, [(1, 1, 1), (.8, .6, .4), (.6, .5, .4), (1.2, 1.1, .8)], rough=.4, wild=.3)
        rock("ember", polar(220, q * .8, h * .42), (2, 2, 1.6), .9, .3)
        smoke((0, 0, h + 2))


def barrow(x, y, turn=0, load=None, tints=None):
    """A barrow with one wheel, full of lumps."""
    with at(x, y, 0, turn):
        wheel(W.dark, W.iron, (-13, 0, 5), (0, 1, 0), 5, 1.8, 5, 1.6)
        for e in (-1, 1):
            B((-13, e * 2.4, 5), (18, e * 6.6, 9), 1.2)
            B((7, e * 5.6, 8), (7, e * 5.6, 0), 1.2)
        planks(W.plank, (-7, -6, 7), (15, 0, 1), (0, 12, 0), 3, 1.3, WOODS)
        for e in (-6, 6):
            planks(W.plank, (-7, e, 8), (15, 0, 1), (0, e * .3, 6), 1, 1.2, WOODS)
        if load:
            heap(load, 0, 0, 6, 5, 2.8, 22, 8.4, tints, stretch=(1.1, .8))


def tool(a, b, kind="spade", s=1.0):
    """A spade, pick or hammer whose shaft runs from a to b (its iron)."""
    a, b = V(a), V(b)
    d = (b - a).normalized()
    tube("cut", (a, b), .95 * s, 6)
    u = d.cross(V((-.6, -.6, .4))).normalized()
    if kind == "spade":
        piece(W.iron, [b + u * 2.6 * s, b - u * 2.6 * s, b - u * 2 * s + d * 7 * s, b + u * 2 * s + d * 7 * s], [(0, 1, 2, 3)], tint=(1.5, 1.5, 1.5))
    elif kind == "pick":
        tube(W.iron, (b - u * 7 * s - d * 2 * s, b, b + u * 7 * s - d * 2 * s), [.4, 1.4, .4], 6, tint=(1.3, 1.3, 1.3))
    else:
        box(W.iron, b - u * 4 * s - d * 1.6 * s, d * 3.4 * s, d.cross(u) * 3.2 * s, u * 8 * s, .6, .2, tint=(1.1, 1.1, 1.1))


def ground(x0, y0, x1, y1, corner=None):
    yard(W.ground, x0, y0, x1, y1, corner)


def stones(*places):
    """Boulders, with flowers as the tribe has them."""
    rocks(W.rock, places, *dict(roman=(GREENISH,), viking=(None, [(1, .3, .7), (1.1, 1.1, 1.1), (1, .2, .5)]), mayan=(TAN,), trojan=(COOL, BLOOMS))[W.name])


def meadow(*places):
    tufts(*places, high=12 if W.name == "viking" else 10, count=12 if W.name == "viking" else 10)
