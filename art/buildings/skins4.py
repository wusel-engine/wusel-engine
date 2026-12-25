# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Skinner, tannery and leather works, which fans added to The Settlers II, for the tribes of The Settlers IV. The parts are
in `trades4.py`. The house stands behind, the work is done before it: at the skinner's hides dry in frames, at the tannery
they lie in vats, at the leather works armour stands on its poles."""
from trades4 import *

RAW = [(1, 1, 1), (1.1, 1.0, .9), (.86, .78, .7)]
BOARDS = [(.86, .84, .62), (.92, .72, .34), (.72, .7, .62), (.5, .24, .13), (.62, .32, .18), (1.0, .88, .5)]


def block(x, y, wood, h=10, q=7, knife="iron"):
    """A chopping block with a knife in it and a skin beside it."""
    tube(wood, ((x, y, 0), (x, y, h)), q, 12, "cut", .06)
    beam(knife, (x + 1, y - 2, h - .5), (x + 3, y + 1, h + 6), 1.3, .5, tint=(1.5, 1.5, 1.5))
    beam(wood, (x + 3, y + 1, h + 6), (x + 4.4, y + 3, h + 9.6), 1.2)


def antlers(x, y, z, s=1.0, mat="cut"):
    """On a gable that looks to the front right (-y)."""
    rock(mat, (x, y, z), (2.2 * s, 2 * s, 3.4 * s), .8, .1)
    for e in (-1, 1):
        bent(mat, (x + e * 1.4 * s, y - .6, z + 2 * s), (x + e * 8 * s, y - 2, z + 5 * s), (x + e * 8.6 * s, y - 2.6, z + 14 * s), [(1.3 - .13 * i) * s for i in range(7)], 6)
        for t, l in ((5, 5), (8, 4.4)):
            tube(mat, ((x + e * (5 + t * .3) * s, y - 1.6, z + t * s), (x + e * (4 + t * .1) * s, y - 2.6, z + (t + l) * s)), (.9 * s, .4 * s), 5)


# ---- skinner -----------------------------------------------------------------------------------------------------------

def skinner_roman4(frame):
    """A high house of stone under boards with a lower wing; furs over a tall rack, two hides in their frames."""
    x0, y0, x1, y1, H, R = 6, 8, 46, 56, 46, 23
    roman_house(frame, x1 - 2, y0 + 8, x1 + 26, y1 - 2, 29, 15, "tile", REDS, (1, 7, 22), (), 7, 4, back=2, posts=False)
    roman_house(frame, x0, y0, x1, y1, H, R, "board", BOARDS, (1, 12, 30), ((0, 26, 42),), 9, back=4)
    if frame:
        for y in (20, 66):
            tube("bark", ((-22, y, 0), (-22, y, 44)), 2.6, 9, "cut", .1)
        return
    pelt((x0 - 6, y1 - 12, 24), (0, -1, 0), (0, 0, 1), 11, "fur", FURS[2], .04)
    hung((-24, 70), (-24, 18), 46, 4, "bark", ("hide", "fur", "hide", "fur"), 23, q=2.2)
    antlers((x0 + x1) / 2, y0 - 3, H + 5, 1.2)
    stretcher(-36, -2, 20, 15, "bark", "hide", RAW[1], q=1.9)
    stretcher(0, -34, 60, 13.5, "bark", "hide", RAW[2], q=1.9)
    block(28, -22, "bark", 11, 8)
    cask("bark", "iron", 62, 2, 7.6, 18)
    basket("cut", "board", 46, -10, 7.6, 9)
    heap("fur", 46, -10, 5.6, 3, 3.2, 12, 8, FURS, .3)
    yard("roman", -48, -48, 50, 12, 6)
    tufts((-54, 34), (76, -12), (-46, -44), (-36, 78), (24, -50))


def skinner_viking4(frame):
    """A hut of logs whose roof is a meadow, on boulders, with a wing under shingles; reindeer hides over a tall rack and in frames."""
    x0, y0, x1, y1, H, R = 4, 6, 42, 52, 42, 24
    viking_house(frame, x1 - 2, y0 + 10, x1 + 24, y1 - 2, 27, 15, "shingle", WOODS, None, (), columns=6, rows=4, rise=4, over=6, front=7)
    viking_house(frame, x0, y0, x1, y1, H, R, "moss", [(1, 1, 1), (.8, .9, .7), (1.15, 1.1, .8)], (1, 10, 28), ((0, 26, 42),), green=80, columns=8, rows=5, rise=7, over=6)
    if frame:
        return
    antlers((x0 + x1) / 2, y0 - 13, H + R - 4, 1.3, "bone")
    hung((-24, 68), (-24, 14), 46, 4, "pale", ("fur", "hide", "fur", "hide"), 23, q=2.2)
    stretcher(-36, -8, 20, 15, "pale", "hide", RAW[0], q=1.9)
    stretcher(0, -38, 60, 13.5, "pale", "fur", FURS[2], q=1.9)
    block(28, -26, "pale", 11, 8)
    cask("umber", "steel", 60, -2, 7.6, 18)
    rocks("stone", [(-14, -8, 6), (-50, 22, 6), (-50, 30, 4), (72, 8, 7), (-46, 62, 5)], None, [(1, .3, .7), (1.1, 1.1, 1.1), (1, .2, .5)])
    yard("viking", -46, -48, 46, 6, 6)
    tufts((-54, 50), (74, -12), (-48, -36), (24, -52), (-54, 4), high=12, count=12)


def skinner_mayan4(frame):
    """A block of warm stones with a red band and a painted one; a shed of red boards leans on it, hides hang under it and dry in the
    wind on the roof; a jaguar's coat in a great frame at the corner."""
    x0, y0, x1, y1, H = 0, 0, 58, 58, 46
    gate, X = (20, 40), -25
    mayan_block(frame, x0, y0, x1, y1, H, {1: hole((*gate, 0, 30)), -2: [gate]}, floor="slab", back=(.74, .16, .1))
    B = lambda a, b, q=2.3, **k: tube("wood", (a, b), q, 8, "clay", .08, **k)
    for y in (24, 56):
        B((X + 2, y, 0), (X + 2, y, 23), 2.4)
    B((X + 2, 21, 23), (X + 2, 59, 23), 2.1)
    if frame:
        return
    side, end = around(x0, y0, x1, y1)[:2]
    opening(*end, *gate, 0, 30, "wood", "wood", 2.8, 0, [(1.2, 1, .9), (.9, .8, .75)])
    talud(x0, y0, x1, y1, 0, 12, 4, {1: hole((gate[0] - 5, gate[1] + 5, 0, 40))})
    for x, y in ((x0 + 1, y0 + 1), (x1 - 1, y0 + 1), (x0 + 1, y1 - 1)):
        cube(x, y, H + 1, 12, 11)
    for (a, b), lo, hi in ((side, 40, 58), (end, 0, 58)):        # the painted band
        d, o = face(a, b)
        for i in range(lo // 5, hi // 5 + 1):
            for j in range(2):
                box("cloth", V((*a, 0)) + d * min(i * 5, 53) + UP * (25.5 + j * 3) + o * .2, o * 1.2, d * 4.8, UP * 2.8, .2, .1,
                    tint=((1.0, .7, .1), (.1, .55, .3), (.3, .22, .75), (.9, .14, .1))[(i + 2 * j + (i // 2) * j) % 4])
    planks("wood", (x0 + 2, 21, 34), (X - 4, 0, -10), (0, 38, 0), 7, 1.8, [(1.5, 1.25, 1.1), (1.1, .95, .85), (1.7, 1.4, 1.2)], ragged=1.8)
    for i in range(7):
        for t in (.12, .88):
            rock("steel", V((x0 + 2, 21 + 38 * (i + .5) / 7, 36.4)) + V((X - 4, 0, -10)) * t, (.9, .9, .7), 1, 0, tint=(1.3, 1.3, 1.3))
    hung((X + 3, 57), (X + 3, 23), 20, 3, "wood", ("hide", "fur", "hide"), 15, q=1.4, wide=.84)
    with at(0, 0, H + 2):
        hung((32, 48), (32, 12), 28, 3, "wood", ("hide", "hide", "fur"), 20, q=2, wide=.86)
    s, jx, jy = 16, -26, -4                    # the jaguar, with its spots
    with at(jx, jy, 0, 16):
        stretcher(0, 0, 0, s, "wood", "slab", (1.1, .9, .55), q=2)
        for i in range(28):
            a, b = r(-.5, .5), r(-.55, .75)
            rock("dark", (.3 * s * (1.36 + b) * .96 - 3.8, a * s * (1 if abs(b) < .5 else .7), s * (1.36 + b) * .96), (.5, 1.4, 1.3), 1, 0, fine=1)
    jar("clay", 54, -12, 8, 23, band="jade", tint=(1.1, 1, .9))
    jar("clay", 68, -4, 6, 16, band="paint", tint=(1, .85, .7))
    block(0, -26, "wood")
    yard("mayan", -46, -42, 52, 0, 4)
    tufts((-46, 66), (76, 4), (-50, -22), (60, -28), (-14, 72))


def skinner_trojan4(frame):
    """A white house on blue stones under reed, beside it a stump of a tower with a clay jar on it; hides over a tall rack, on the wall
    and in frames."""
    x0, y0, x1, y1, H, R = 6, 8, 46, 56, 42, 24
    with at(62, 40):
        drum("blue", 17, 15, 0, 14 if frame else 62, 7.4, 11, 5, tints=COOL, bevel=1.3)
        if not frame:
            drum("rose", 17.4, 17.4, 60, 67, 7, 9, 5, tints=COOL)
            lathe("dark", [(14, 65), (.1, 65)], 18, vary=0)
            jar("pot", 0, 0, 8.4, 24, z=64, band="brass")
    trojan_house(frame, x0, y0, x1, y1, H, R, "reed", (1, 12, 30), ((0, 26, 42),), 16)
    if frame:
        for y in (20, 66):
            tube("wood", ((-22, y, 0), (-22, y, 44)), 2.6, 9, "cut", .1)
        return
    pelt((x0 - 6.6, y1 - 12, 24), (0, -1, 0), (0, 0, 1), 11, "fur", FURS[2], .04)
    hung((-24, 70), (-24, 18), 46, 4, "wood", ("hide", "fur", "hide", "hide"), 23, q=2.2)
    stretcher(-36, -4, 20, 15, "wood", "hide", RAW[0], q=1.9)
    stretcher(0, -36, 60, 13.5, "wood", "hide", RAW[2], q=1.9)
    block(28, -20, "wood", 11, 8, knife="steel")
    jar("pot", 60, 4, 7, 21, band="brass")
    jar("pot", -46, 34, 6.4, 14, neck=.85, handles=False)
    ivy([(x1 - 2 - r(0, 12), y0 - r(3, 6), H + 2 - abs(rnd.gauss(0, 12))) for _ in range(46)], 4.4, None, BLOOMS, .16)
    rocks("blue", ((-14, 78, 7), (-36, 80, 5), (76, 10, 7), (-54, 14, 5)), COOL, BLOOMS)
    yard("trojan", -48, -48, 48, 8, 8)
    tufts((-54, 56), (78, -10), (-48, -40), (24, -52))


# ---- tannery -----------------------------------------------------------------------------------------------------------

def tannery_roman4(frame):
    """A house with a chimney under red tiles, before it three great tubs of bark liquor, a basin of stone, hides over poles."""
    x0, y0, x1, y1, H, R = 6, 0, 62, 70, 42, 29
    roman_house(frame, x0, y0, x1, y1, H, R, "tile", REDS, (0, 44, 64), ((1, 18, 36), (0, 14, 28)), 11, 6)
    if frame:
        for x, y, q in ((-34, 52, 15), (-38, 18, 15)):
            tube("bark", [polar(w * 18, q) + V((x, y, 2)) for w in range(21)], 1.8, 6)
        return
    chimney(46, 52, H + 4, 34)
    for i, (x, y, q, k) in enumerate(((-34, 56, 15.5, 200), (-42, 20, 15.5, 240), (-30, -14, 14, 225))):
        vat(x, y, q, 17, "board", "iron", hide=k, tints=[(.72, .5, .34), (.86, .62, .42), (.56, .38, .28)], fill="liquor")
    pit(6, -44, 38, -22, "stone", PALE)
    pelt((20, -32, 5.4), (1, -.2, 0), (.2, 1, 0), 9, "hide", RAW[2], .02)
    hung((50, -34), (50, 0), 25, 3, "bark", ("hide",), 16)
    tube("bark", ((-34, 56, 17), (-22, 62, 40)), 1.3, 7, "cut")   # a paddle
    logs("bark", "cut", (66, 6, 0), (0, 30, 0), (13, 0, 0), UP, 3, 2, 3.4, None)
    yard("roman", -62, -52, 44, 70, 60)
    tufts((-64, 66), (76, -6), (-58, -40), (18, -58), (66, -40))


def tannery_viking4(frame):
    """A long house of logs under shingles; a tower of staves for the liquor whose spout fills the tubs, hides on a tall rack."""
    x0, y0, x1, y1, H, R = 6, 0, 56, 68, 40, 32
    viking_house(frame, x0, y0, x1, y1, H, R, "shingle", WOODS, (0, 42, 62), ((1, 15, 34), (0, 13, 28)), columns=11, rows=7)
    B = lambda a, b, q=2.4, **k: beam("pale", a, b, q, **k)
    for x in (-34, -16):
        for y in (62, 80):
            B((x, y, 0), (x, y, 28), 2.6)
    for a, b in around(-36, 60, -14, 82):
        B((*a, 28), (*b, 28), 2.4)
    if frame:
        return
    B((-34, 62, 4), (-16, 62, 24), 1.8)
    B((-34, 80, 4), (-34, 62, 24), 1.8)
    vat(-25, 71, 14, 22, "umber", "steel", 29, foam=False, tints=DARK)
    planks("pale", (-31, 57, 27), (-6, -14, -6), (7, -3, 0), 2, 1.6)                      # the spout
    for i, (x, y, q, k) in enumerate(((-36, 34, 14.5, 215), (-34, 0, 14.5, 235))):
        vat(x, y, q, 16, "timber", "steel", hide=k, tints=DARK)
    # the tall rack
    hung((2, -36), (50, -36), 31, 4, "pale", ("hide", "fur", "hide", "hide"), 19, posts=2, q=2)
    cask("umber", "steel", -12, -24, 8, 19)
    heap("bark" if "bark" in MATERIAL else "umber", 66, 14, 11, 9, 3.2, 60, 0, [(1.2, 1, .8), (.9, .8, .7)])
    rocks("stone", ((-52, 56, 7), (-54, 14, 5), (70, -8, 7), (-46, -20, 6), (62, -14, 5)), None, [(1, .3, .7), (1.1, 1.1, 1.1), (1, .2, .5)])
    yard("viking", -58, -46, 58, 56, 46)
    tufts((-60, 74), (74, 34), (-56, -10), (26, -52), (70, -30), high=12, count=12)


def tannery_mayan4(frame):
    """A block with the painted band, beside it basins cut in stone in two steps, filled with red and brown; a striped cloth
    over the hides."""
    x0, y0, x1, y1, H = 8, 6, 64, 70, 46
    gate = (38, 58)
    mayan_block(frame, x0, y0, x1, y1, H, {0: hole((*gate, 0, 30)), 1: hole((20, 34, 14, 28)), -1: [gate]}, floor="slab")
    B = lambda a, b, q=2.3, **k: tube("wood", (a, b), q, 8, "clay", .08, **k)
    if frame:
        for a, b in around(-46, 16, -14, 62):
            ashlar("rosy", a, b, 0, 6, 6, 10, 5, None, TAN, bevel=1.2)
        return
    side, end = around(x0, y0, x1, y1)[:2]
    opening(*side, *gate, 0, 30, "wood", "wood", 2.6, 0, [(1.2, 1, .9), (.9, .8, .75)])
    window(*end, 20, 34, 14, 28, "wood", (.6, .4, .2), (1, 1), 1.8)
    talud(x0, y0, x1, y1, 0, 10, 4, {0: hole((gate[0] - 6, gate[1] + 6, 0, 40))})
    for x, y in ((x0 + 1, y0 + 1), (x1 - 1, y0 + 1), (x0 + 1, y1 - 1)):
        cube(x, y, H + 1, 11, 11)
    # basins in two steps
    material("dye", [(96, 10, 6), (190, 34, 16), (240, 110, 70)], (.15, .15, .15), 3, (.3, .7), .1, .2, glow=.06, crevice=.2)
    pit(-44, 44, -20, 68, "rosy", TAN, "liquor", 13, 6.5)
    pit(-46, 8, -20, 32, "rosy", TAN, "dye", 9, 6.5)
    pit(-42, -26, -18, -4, "rosy", TAN, "liquor", 7, 6.5)
    pelt((-33, 20, 7.4), (1, .3, 0), (-.3, 1, 0), 8, "hide", RAW[1], .02)
    # hides under the cloth
    hung((8, -30), (54, -30), 23, 4, "wood", ("hide", "hide", "fur", "hide"), 16)
    stripes = [(.8, .16, .1), (.95, .85, .6), (.12, .5, .6), (.95, .6, .12)]
    awning("cloth", (4, 3, 41), (56, 0, 0), (0, -26, -9), 12, stripes, (.02, .98), "wood", 5)
    jar("clay", -4, -12, 6.6, 19, band="paint", tint=(1.1, 1, .9))
    jar("clay", 70, -10, 7.4, 22, band="jade", tint=(1, .9, .8))
    yard("mayan", -58, -46, 62, 66, 60)
    tufts((-60, 40), (78, 10), (-54, -34), (36, -52), (-30, 80))


def tannery_trojan4(frame):
    """Plaster and stones under reed, a round furnace with a kettle of bronze, tubs, an open roof over the hides."""
    x0, y0, x1, y1, H, R = 8, 4, 62, 72, 41, 27
    trojan_house(frame, x0, y0, x1, y1, H, R, "reed", (0, 42, 61), ((1, 19, 33), (0, 14, 27)), 14)
    W = lambda a, b, q=2.3, **k: tube("wood", (a, b), q, 8, "cut", .14, **k)
    fx, fy = -30, 60
    with at(fx, fy):
        drum("rose", 17, 15, 0, 8 if frame else 17, 7, 10, 6, lambda w, z: min((w - 215) % 360, (215 - w) % 360) < 26 and z < 13, COOL)
    if frame:
        return
    with at(fx, fy):
        lathe("dark", [(13, 0), (13, 16.6), (.1, 16.6)], 16, vary=0)
        fire("ember", polar(215) * 14, polar(215), 14, 12, 26)
        lathe("brass", [(12, 15), (15, 20), (15.6, 26), (13.4, 31), (14.6, 32.4), (13, 32.4)], 28, tint=(.8, .74, .68), vary=.05)
        lathe("liquor", [(13, 31.4), (.1, 31.8)], 20, vary=.1)
        for w in (20, 200):
            tube("brass", [polar(w, 15.6, 25) + polar(w, 3 * math.sin(i * .5)) + UP * 3.4 * math.cos(i * .5) for i in range(8)], .9, 5, wobble=0)
        smoke((0, 0, 34))
    for i, (x, y, q, k) in enumerate(((-40, 22, 14.5, 215), (-34, -12, 14.5, 235))):
        vat(x, y, q, 16, "wood", "brass", hide=k)
    hung((4, -36), (50, -36), 27, 4, "wood", ("hide", "hide", "fur", "hide"), 17, posts=3)
    jar("pot", -8, -22, 6.6, 20, band="brass")
    jar("pot", 68, -4, 7.4, 23, tint=(.85, .8, .8))
    rocks("blue", ((-54, 44, 6), (-52, 4, 5), (74, 14, 7), (-18, 80, 7)), COOL, BLOOMS)
    ivy([(x1 - 16 + r(0, 14), y0 - r(3, 6), H + 2 - abs(rnd.gauss(0, 12))) for _ in range(46)], 4, None, BLOOMS, .16)
    yard("trojan", -58, -48, 60, 62, 54)
    tufts((-58, 72), (78, -20), (-54, -30), (28, -54))


# ---- leather works -----------------------------------------------------------------------------------------------------

def leather_roman4(frame):
    """A workshop with a wide open front, above it a room of beams and plaster under tiles; armour on stands, rolls of leather."""
    lay = roman_lay()
    x0, y0, x1, y1, W, H, R, o = 2, 2, 56, 62, 32, 54, 28, 5
    if frame:
        site(lay, "beam", [(x0, y0, x1, y1, 0, W, 0, "y"), (x0 - o, y0 - o, x1 + o, y1 + o, W, H, R, "y")])
        return
    side = around(x0, y0, x1, y1)[0]
    walls(lay, x0, y0, x1, y1, 0, W, {0: hole((10, 50, 0, 30)), 1: hole((18, 36, 12, 28))}, 16)
    poly("dark", [(x0 + 12, y1 - 50, 0), (x0 + 12, y1 - 10, 0), (x0 + 12, y1 - 10, 31), (x0 + 12, y1 - 50, 31)])
    for q in (10, 30, 50):
        beam("beam", (x0 - 2, y1 - q, 0), (x0 - 2, y1 - q, W), 3)
    for q in (18, 24, 38, 44):                 # leather hung up inside
        pelt((x0 + 3, y1 - q, 20), (0, 1, 0), (0, 0, 1), 7, "leather", LEATHERS[q % 4])
    window(*around(x0, y0, x1, y1)[1], 18, 36, 12, 28, "beam", (.95, .74, .25), (2, 1), 1.7)
    a0, b0, a1, b1 = x0 - o, y0 - o, x1 + o, y1 + o
    for t in (.06, .36, .66, .96):
        beam("beam", (a0 + (a1 - a0) * t, b0 - 3, W - 1), (a0 + (a1 - a0) * t, y1, W - 1), 2.4)
        beam("beam", (a0 - 3, b0 + (b1 - b0) * t, W - 1), (x1, b0 + (b1 - b0) * t, W - 1), 2.4)
    core("dark", a0 + 2, b0 + 2, a1 - 2, b1 - 2, W, H)
    half_timbered(a0, b0, a1, b1, W + 2, H)
    timbers("beam", a0, b0, a1, b1, H, R, "y", 2.4, 6, 7, False, W)
    m = (a0 + a1) / 2
    poly("slab", [(a0, b0, H), (a1, b0, H), (m, b0, H + R)], tint=(1.12, 1.0, .8))
    beam("beam", (m, b0 - 1, H), (m, b0 - 1, H + R), 2.2)
    with warp(hanging(1, b0 - 7, b1 + 7, H - 6, H + R + 3, 3)):
        for a, u, w in pitch(a0, b0, a1, b1, H + 3.6, R, "y", 8, 7):
            sheet("dark", a, u, w)
            tiles("tile", a, u, w, 11, 6, 1.9, REDS, askew=1.9, lift=1.9, sag=1.6)
        a, u, _ = pitch(a0, b0, a1, b1, H + 3.6, R, "y", 8, 7)[0]
        roman_ridge(a + UP * 1.5, a + u + UP * 1.5, 9)
    armour(-28, 48, 0, "beam", 1.05, tint=LEATHERS[0])
    armour(-34, 20, 8, "beam", 1.05, tint=LEATHERS[2])
    bench(-28, -10, 20, "beam", 26)
    rolls(26, -20, 90, 4.6, 24)
    tube("beam", ((a0 - 1, y1 - 2, 46), (a0 - 15, y1 - 2, 46)), 1.5, 7, "cut")           # the sign
    shield((a0 - 9, y1 - 5, 36), 200, 7.4, (1.2, .5, .3), "iron")
    tube("rope", ((a0 - 9, y1 - 2, 46), (a0 - 9, y1 - 4, 42)), .6, 4)
    cask("bark", "iron", 62, -8, 7, 17)
    yard("roman", -50, -36, 48, 62, 50)
    tufts((-52, 60), (74, -14), (-46, -28), (8, -44))


def leather_viking4(frame):
    """A smithy-like house under scales of stone, its gable hung with leather shields; armour, a great table, rolls."""
    x0, y0, x1, y1, H, R = 4, 0, 54, 62, 42, 32
    viking_house(frame, x0, y0, x1, y1, H, R, "scale", GREYS, (0, 36, 56), ((1, 15, 34), (0, 11, 25)), columns=10, rows=7)
    B = lambda a, b, q=2.4, **k: beam("pale", a, b, q, **k)
    for y in (-2, 26):
        B((-30, y, 0), (-30, y, 24), 2.6)
    B((-30, -7, 25), (-30, 31, 25), 2.4)
    if frame:
        return
    a, u, w = V((x0 - 2, -7, 36)), V((0, 38, 0)), V((-34, 0, -11))
    sheet("dark", a, u, w)
    tiles("scale", a, u, w, 6, 4, 1.9, GREYS, askew=2, lift=2)
    for i, (x, z, c) in enumerate(((17, 56, (1.4, .6, .5)), (29, 62, (.8, .55, .35)), (41, 56, (.5, .6, 1.2)))):
        shield((x, y0 - 4, z), 270, 6.6, c)
    for y in (4, 20):
        pelt((-32.6, y, 14), (0, 1, 0), (0, 0, 1), 7.4, "leather", LEATHERS[y % 3])
    armour(-34, 52, 0, "pale", 1.08, "steel", LEATHERS[0])
    armour(-30, -24, 26, "pale", 1.08, "steel", LEATHERS[3])
    bench(-4, -30, 62, "pale", 26)
    rolls(38, -20, 90, 4.8, 24)
    rocks("stone", ((-48, 38, 6), (-46, -10, 5), (66, -10, 7), (62, 12, 5)), None, [(1, .3, .7), (1.1, 1.1, 1.1), (1, .2, .5)])
    yard("viking", -52, -44, 50, 60, 46)
    tufts((-54, 60), (72, -26), (-50, -30), (18, -46), high=12, count=12)


def leather_mayan4(frame):
    """A round hall of warm stones with a painted band under a pointed roof of orange tiles; a shed of red boards over the workbench,
    a great shield with feathers on the wall, armour on its stand."""
    cx, cy, q, H, R = 36, 34, 30, 58, 28
    X, s0, s1 = -26, 40, 74                    # the shed
    way = 208
    door = lambda w, z: min((w - way) % 360, (way - w) % 360) < 20 and z < 31
    B = lambda a, b, w=2.3, **k: tube("wood", (a, b), w, 8, "clay", .08, **k)
    for y in (s0 + 2, s1 - 2):
        B((X + 2, y, 0), (X + 2, y, 23), 2.4)
    B((X + 2, s0 - 2, 23), (X + 2, s1 + 2, 23), 2.1)
    with at(cx, cy):
        if frame:
            drum("stone", q, q, 0, 15, 7.5, 12, 5, door, TAN)
            for w in range(8, 360, 45):
                B(polar(w, q - 2), polar(w, q - 2, H), 2.6)
                B(polar(w, q + 5, H - 3), polar(w, 1, H + R - 4), 2)
            tube("wood", [polar(w * 15, q - 2, H) for w in range(25)], 2.1, 7)
            return
        warm = [(1.12, 1.06, .92), (1, .95, .84), (1.2, 1.14, 1.0), (.9, .85, .76)]
        lathe("dark", [(q - 3, 0), (q - 3, H)], 24, vary=0)
        drum("stone", q + 3, q + 2, 0, 8, 8, 13, 7, door, warm, bevel=1.4)
        drum("stone", q, q - .5, 8, 40, 8, 13, 5, door, warm, bevel=1.3)
        colors = ((1.0, .7, .1), (.9, .14, .1), (.1, .55, .3), (.3, .22, .75))
        for i in range(56):                    # the painted band
            w = i * 360 / 56
            for j in range(3):
                p, d = polar(w, q - .6), polar(w + 90)
                box("cloth", p - d * 1.6 + UP * (40.4 + j * 3), polar(w, 1.4), d * 3.2, UP * 2.8, .2, .1, tint=colors[(i + (j if i % 8 < 4 else -j)) % 4])
        drum("rosy", q + 1.6, q + 1.6, 49.6, 54, 5, 11, 5, tints=[(1.14, 1.12, 1.04), (1, .98, .94)], bevel=1.3)
        tiles_ = [(1, 1, 1), (.84, .74, .66), (1.12, 1.1, 1.0), (.95, .8, .6), (.72, .56, .46)]
        cap("slab", None, 0, 0, q + 6, H - 3, H + R, 6, 9, tiles_, lift=2.5, belly=2.4, top=3)
        lathe("brass", [(3.4, H + R - 2), (4.4, H + R + 1), (2.2, H + R + 4), (3, H + R + 7), (.2, H + R + 12)], 18, vary=0)
        for e in (-1, 1):                      # the gate, a fire behind it
            p = polar(way + e * 21, q + 1)
            pier("rosy", p.x, p.y, 8.4, 31, 4, TAN)
        u, v = polar(way - 21, q + 1, 31), polar(way + 21, q + 1, 31)
        box("rosy", u - (v - u) * .18 + polar(way) * -3, (v - u) * 1.36, polar(way) * 9, UP * 7, 1.6, .6, tint=(1.16, 1.14, 1.06))
        p, d, o = polar(292, q + 1.4, 25), polar(22), polar(292)      # the shield
        for i in range(18):
            w = math.radians(i * 20)
            blade("cloth", p + d * math.cos(w) * 7 + UP * math.sin(w) * 7, d * math.cos(w) * 8 + UP * math.sin(w) * 8 + o * 1.6, 4.6, (-.3, -1, 0), 0,
                  tint=((1.0, .15, .1), (.15, .35, 1.0), (.2, .7, .35))[i % 3], id=(.05 * i, .5, .7))
        rock("leather", p + o, (8.4, 4, 9), .95, .03, vary=.1, tint=(1.2, .9, .65))
        rock("brass", p + o * 4.4, (4, 2, 4), 1, 0)
    planks("wood", (cx - q + 5, s0 - 2, 36), (X - 6 - (cx - q + 3), 0, -12), (0, s1 - s0 + 4, 0), 6, 1.8, [(1.5, 1.25, 1.1), (1.1, .95, .85), (1.7, 1.4, 1.2)], ragged=1.8)
    for i in range(6):
        for t in (.12, .88):
            rock("steel", V((cx - q + 5, s0 - 2 + (s1 - s0 + 4) * (i + .5) / 6, 38.4)) + V((X - 6 - (cx - q + 3), 0, -12)) * t, (.9, .9, .7), 1, 0, tint=(1.3, 1.3, 1.3))
    hung((X + 4, s1 - 1), (X + 4, s0 + 1), 20, 3, "wood", ("leather",), 14, LEATHERS, q=1.4, wide=.8)
    armour(-26, 4, 14, "wood", 1.12, "brass", (1.3, 1.15, .9))
    bench(2, -22, 40, "wood", 24)
    rolls(48, -20, 90, 4.8, 24)
    jar("clay", 72, -10, 7, 20, band="jade", tint=(1.1, 1, .9))
    yard("mayan", -40, -36, 58, 18, 18)
    tufts((-46, 34), (82, -14), (-42, -20), (18, -40), (-34, 82))


def leather_trojan4(frame):
    """A white house under burnt tiles with pale rims and an open porch on columns; armour of the guard, a bench, rolls."""
    x0, y0, x1, y1, H, R = 6, 2, 60, 64, 42, 26
    trojan_house(frame, x0, y0, x1, y1, H, R, "orange", (0, 38, 57), ((1, 19, 34), (0, 12, 26)), 14, 10, 6)
    if frame:
        return
    p = V((x1 - 27, y0 - 3, 47))               # a round shield in the gable
    AT.append(AT[-1] @ Matrix.Translation(p) @ Matrix.Rotation(math.radians(270), 4, "Z") @ Matrix.Rotation(math.radians(90), 4, "Y"))
    lathe("brass", [(8, 0), (7.6, 1.8), (3.4, 3), (.1, 3.4)], 26, vary=0)
    tube("leather", [polar(e * 15, 5.8, 2.6) for e in range(25)], .9, 5, wobble=0)
    AT.pop()
    for y in (56, 30):                         # the porch
        with at(-24, y):
            drum("cream", 7, 6.6, 0, 4, 4, 9, 6, None, CREAM, bevel=1)
        column(-24, y, 4, 27, 4.2)
    box("cream", (-29, 24, 27), (10, 0, 0), (0, 38, 0), (0, 0, 5), 1.2, .4, tint=CREAM[2])
    a, u, w = V((x0 + 1, 22, 42)), V((0, 42, 0)), V((-36, 0, -9))
    sheet("dark", a, u, w)
    tiles("orange", a, u, w, 6, 4, 1.9, BURNT, askew=2.2, lift=2)
    armour(-38, 50, 0, "wood", 1.05, "brass", LEATHERS[0])
    armour(-34, 8, 12, "wood", 1.05, "brass", LEATHERS[2])
    bench(-18, -20, 30, "wood", 26)
    rolls(30, -22, 90, 4.8, 24)
    jar("pot", 62, -10, 6.6, 20, band="brass")
    ivy([(x1 - 12 + r(0, 12), y0 - r(3, 6), H + 2 - abs(rnd.gauss(0, 12))) for _ in range(46)], 4, None, BLOOMS, .16)
    rocks("blue", ((-52, 30, 6), (-48, -12, 5), (72, 10, 7)), COOL, BLOOMS)
    yard("trojan", -54, -44, 54, 60, 48)
    tufts((-56, 62), (76, -20), (-48, -32), (10, -46))
