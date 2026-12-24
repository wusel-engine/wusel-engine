# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Winery and vineyard, which fans added to The Settlers II, for the tribes of The Settlers IV. The parts are in `trades4.py`.
At the winery stands the press, among casks and jars; at the vineyard the vines themselves. The Romans' vineyard is the one
of `vines4.py`."""
from trades4 import *

STAVES = [(.72, .5, .34), (.86, .62, .42), (.56, .38, .28)]
BUNTING = [(1.0, .2, .15), (1.0, .85, .4), (.3, .55, 1.0)]


def tun(x, y, q, L, wood, hoop, turn=0, z=0, tints=WOODS, end=None, rest="beam"):
    """A big cask on its side on two bearers; its end looks to -y."""
    with at(x, y, z, turn):
        for t in (-.3, .3):
            beam(rest, (-q * .8, t * L, 2), (q * .8, t * L, 2), 2.2)
        lying_cask(wood, hoop, 0, 0, q, L, 4, 0, tints, end)
        rock("brass", (0, -L / 2 - 2, 4 + q * .5), (1.2, 2.4, 1.2), .9, 0)


def picker(x, y, turn, wood, L=30, rungs=5):
    """A ladder that leans to +x."""
    with at(x, y, 0, turn):
        for e in (-5, 5):
            beam(wood, (0, e, 0), (L * .42, e, L), 1.5)
        for i in range(rungs):
            t = (i + .8) / (rungs + .4)
            beam(wood, (L * .42 * t - 1, -5.6, L * t), (L * .42 * t - 1, 5.6, L * t), 1.2)


def baskets(weave, rim, *places):
    for x, y, q in places:
        basket(weave, rim, x, y, q, q * 1.2)
        filled(x, y, q * 1.2 - .6, q - 1, 18, 2.6, 2)


# ---- winery ------------------------------------------------------------------------------------------------------------

def winery_roman4(frame):
    """A house of stone under tiles with an arched cellar door; the press stands before it, great casks lie at the side."""
    x0, y0, x1, y1, H, R = 6, 0, 62, 70, 43, 29
    roman_house(frame, x0, y0, x1, y1, H, R, "tile", REDS, (0, 40, 62), ((0, 12, 26),), 11, 6)
    for x in (8, 60):                          # a roof over the casks
        beam("beam", (x, y0 - 31, 0), (x, y0 - 31, 27), 2.7)
        beam("beam", (x, y0 - 33, 26), (x, y0, 39), 2.2)
    beam("beam", (2, y0 - 31, 28), (66, y0 - 31, 28), 2.6)
    if frame:
        with at(-32, 40):
            for e in (-1, 1):
                beam("beam", (0, e * 21, 0), (0, e * 21, 50), 3)
            beam("beam", (0, -25, 48), (0, 25, 48), 3)
        return
    a, u, w = V((0, y0 + 1, 43)), V((68, 0, 0)), V((0, -40, -14.6))
    sheet("dark", a, u, w)
    tiles("tile", a, u, w, 10, 5, 1.9, REDS, askew=1.9, lift=1.9, sag=1.4)
    tun(20, y0 - 18, 11.5, 27, "bark", "iron", end="board")
    tun(48, y0 - 18, 11.5, 27, "bark", "iron", end="board")
    chimney(48, 54, H + 4, 32)
    press(-32, 42, 8, "beam", "iron", 1.12, "clay", STAVES)
    baskets("cut", "board", (-54, 6, 8.4), (-36, -4, 7.4))
    cask("bark", "iron", -14, -16, 8, 20)
    cask("bark", "iron", -4, -30, 7.4, 18)
    jar("clay", -30, 78, 7, 21)
    climbing([(x0 - 6 - r(0, 2), y1 - r(-2, 26), 14 + abs(rnd.gauss(26, 9))) for _ in range(60)], 4.6, 5)
    yard("roman", -62, -44, 46, 72, 60)
    tufts((-66, 58), (76, -18), (-56, -30), (20, -50))


def winery_viking4(frame):
    """A hall of logs with a high shingled roof whose gable is a great cask; the press under its own little roof."""
    x0, y0, x1, y1, H, R = 6, 0, 54, 66, 38, 34
    viking_house(frame, x0, y0, x1, y1, H, R, "shingle", WOODS, (0, 40, 60), ((0, 12, 26),), columns=11, rows=7)
    B = lambda a, b, q=2.4, **k: beam("pale", a, b, q, **k)
    for x in (-54, -16):                       # the roof over the press
        for y in (8, 64):
            B((x, y, 0), (x, y, 52), 2.8)
    if frame:
        for x in (-54, -16):
            B((x, 4, 53), (x, 68, 53), 2.4)
        return
    # the front of a cask in the gable
    with at((x0 + x1) / 2, y0 - 1, 0):
        lying_cask("umber", "steel", 0, -5, 17, 14, 6, 0, DARK, "timber")
        rock("brass", (0, -14, 13), (1.6, 4, 1.6), .9, 0)
        tube("brass", ((0, -15, 14), (0, -15, 19)), 1, 6)
    jar("clay" if "clay" in MATERIAL else "brass", 30, -24, 5.4, 9, neck=.9, handles=False)
    press(-35, 36, 0, "timber", "steel", 1.0, None, DARK)
    for s in (0, 1):
        a, u, w = (V((-35, 2, 66)), V((0, 68, 0)), V((-26, 0, -14))) if s else (V((-35, 70, 66)), V((0, -68, 0)), V((26, 0, -14)))
        sheet("dark", a, u, w)
        tiles("shingle", a, u, w, 11, 3, 1.9, WOODS, askew=2, lift=2)
    B((-35, -1, 67), (-35, 73, 67), 2.6)
    baskets("pale", "timber", (-52, -10, 8), (-34, -18, 7.4))
    cask("umber", "steel", -10, -12, 8, 20)
    cask("umber", "steel", 4, -26, 8, 20)
    lying_cask("umber", "steel", 56, -16, 8, 19, 0, 70, DARK, "timber")
    rocks("stone", ((-62, 40, 6), (-60, 68, 7), (70, 2, 7), (-18, -34, 5)), None, [(1, .3, .7), (1.1, 1.1, 1.1), (1, .2, .5)])
    yard("viking", -60, -46, 60, 70, 52)
    tufts((-66, 16), (74, -20), (-46, -36), (26, -50), high=12, count=12)


def winery_mayan4(frame):
    """A stepped house, on it a bower of vines; the grapes are trodden in a basin of stone from which the juice runs."""
    x0, y0, x1, y1, H = 8, 6, 64, 70, 44
    gate = (38, 58)
    mayan_block(frame, x0, y0, x1, y1, H, {0: hole((*gate, 0, 30)), 1: hole((20, 36, 14, 28)), -1: [gate]}, floor="violet")
    B = lambda a, b, q=2.3, **k: tube("wood", (a, b), q, 8, "clay", .08, **k)
    if frame:
        with at(-34, 34):
            drum("rosy", 20, 20, 0, 8, 7, 11, 5, tints=TAN)
        return
    side, end = around(x0, y0, x1, y1)[:2]
    opening(*side, *gate, 0, 30, "wood", "wood", 2.6, 0, [(1.2, 1, .9), (.9, .8, .75)])
    window(*end, 20, 36, 14, 28, "wood", (.6, .4, .2), (1, 1), 1.8)
    talud(x0, y0, x1, y1, 0, 10, 4, {0: hole((gate[0] - 6, gate[1] + 6, 0, 40))})
    # the bower on the roof
    for x in (x0 + 6, x1 - 8):
        for y in (y0 + 6, (y0 + y1) / 2, y1 - 8):
            B((x, y, H), (x, y, H + 25), 2.2)
    for x in (x0 + 6, x1 - 8):
        B((x, y0 + 1, H + 26), (x, y1 - 3, H + 26), 2)
    for i in range(6):
        y = y0 + 3 + i * (y1 - y0 - 9) / 5
        B((x0 + 1, y, H + 28), (x1 - 3, y, H + 28), 1.7)
    climbing([(r(x0 + 1, x1 - 4), r(y0 + 1, y1 - 4), H + 29 + r(0, 4)) for _ in range(210)], 5.4)
    climbing([(x0 + 1 + r(-2, 1), r(y0, y1 - 4), H + 29 - abs(r(-9, 9))) for _ in range(70)], 5, 9, 1.1)
    climbing([(r(x0, x1 - 4), y0 + 1 + r(-2, 1), H + 29 - abs(r(-9, 9))) for _ in range(60)], 5, 7, 1.1)
    # the treading basin
    with at(-34, 34):
        drum("rosy", 24, 22, 0, 7, 7, 12, 6, tints=TAN, bevel=1.3)
        drum("rosy", 21, 21, 7, 15, 8, 11, 5, tints=TAN, bevel=1.3)
        lathe("must", [(16.4, 12.6), (.1, 13)], 24, vary=.15)
        filled(3, 3, 12.4, 13, 60, 3.4, 2.3)
        for w in (200,):
            box("gold", polar(w, 17) + polar(w + 90, -3) + UP * 9, polar(w + 90, 6), polar(w, 12), UP * 3.4, .8, .3)
            tube("must", [polar(w, 24, 12.6), polar(w, 29.6, 11), polar(w, 31, 5)], 1.3, 6)
        with at(*polar(200, 33)[:2]):
            jar("clay", 0, 0, 7.4, 8, neck=.92, handles=False, tint=(1.1, 1, .9))
            lathe("must", [(6, 7.9), (.1, 8)], 14, vary=0)
        for w in (80, 330):
            B(polar(w, 20, 10), polar(w, 20, 40), 1.8)
    B((-32, 16, 38), (-30, 54, 38), 1.8)
    jar("clay", 16, -16, 7.6, 23, band="paint", tint=(1.1, 1, .9))
    jar("clay", 34, -18, 7.6, 23, band="jade", tint=(1, .9, .8))
    jar("clay", 52, -16, 7.6, 23, band="paint", tint=(1.15, 1.05, .9))
    baskets("cut", "wood", (-30, -12, 8), (-12, -22, 7.4))
    yard("mayan", -62, -40, 62, 66, 60)
    tufts((-66, 62), (80, 0), (-54, -20), (24, -44))


def winery_trojan4(frame):
    """A white house under burnt tiles; the press between two columns, amphorae in a rack, vines on the wall."""
    x0, y0, x1, y1, H, R = 6, 2, 60, 68, 42, 26
    trojan_house(frame, x0, y0, x1, y1, H, R, "orange", (0, 40, 60), ((1, 12, 26), (0, 12, 26)), 14, 10, 6)
    if frame:
        return
    with at(-34, 40):
        drum("cream", 27, 26, 0, 4, 4, 11, 26, None, CREAM, bevel=1)
        lathe("flag", [(26, 4), (.1, 4.2)], 24, vary=.1)
    with at(-34, 40, 4):
        press(0, 0, 6, "wood", "brass", .98, None, STAVES)
    for y in (12, 68):
        column(-34, y, 4, 52, 4.6)
    box("cream", (-39, 6, 52), (10, 0, 0), (0, 68, 0), (0, 0, 6), 1.3, .4, tint=CREAM[2])
    climbing([(-34 + r(-6, 6), r(4, 76), 59 + r(-1, 4)) for _ in range(90)], 5)
    climbing([(-40 + r(-2, 1), r(4, 76), 58 - abs(r(-10, 10))) for _ in range(50)], 4.8, 7, 1.1)
    # amphorae in a rack on the shade side
    beam("wood", (8, -9, 12), (56, -9, 12), 1.8)
    beam("wood", (8, -22, 9), (56, -22, 9), 1.8)
    for x in (8, 56):
        beam("wood", (x, -9, 0), (x, -9, 13), 1.8)
        beam("wood", (x, -22, 0), (x, -22, 10), 1.8)
    for i in range(4):
        jar("pot", 14 + i * 12, -15, 5.6, 22, band="brass", tint=((1, 1, 1), (1.15, 1.0, .9), (.85, .8, .8), (1.1, 1.1, 1))[i])
    baskets("cut", "wood", (-52, -2, 8), (-32, -10, 7.4))
    jar("pot", -10, -20, 7.6, 24, band="brass")
    jar("pot", -58, 74, 6.6, 20)
    climbing([(x1 - r(0, 16), y0 - r(3, 6), H + 2 - abs(rnd.gauss(0, 12))) for _ in range(60)], 4.4, 4)
    yard("trojan", -62, -40, 58, 70, 56)
    tufts((-66, 60), (76, -14), (-54, -24), (16, -44))


# ---- vineyard ----------------------------------------------------------------------------------------------------------

def vineyard_viking4(frame):
    """A hut of logs under a green roof; before it three rows of vines on stakes, a wagon wheel, baskets."""
    x0, y0, x1, y1, H, R = 14, 18, 60, 72, 32, 27
    viking_house(frame, x0, y0, x1, y1, H, R, "moss", [(1, 1, 1), (.8, .9, .7), (1.15, 1.1, .8)], (1, 12, 32), ((0, 18, 33),), green=70, columns=8, rows=5, rise=7)
    for x in (-10, -36, -62):
        vines((x, 74), (x, -14), "pale", 25, 4, 0 if frame else 92, 1.0, 1.1, 1.9)
    if frame:
        return
    with at(66, -2, 0, 25):
        wheel("timber", "steel", (0, 0, 14), (0, 1, .25), 13)
    baskets("pale", "timber", (12, -12, 9), (32, -22, 7.6))
    with at(46, -8):
        staves("timber", [(11, 0), (11.8, 7), (12.4, 14)], 18, DARK)
        for z in (3, 11):
            tube("steel", [polar(w * 18, 12, z) for w in range(21)], 1.2, 6, wobble=0)
        filled(0, 0, 13, 10.4, 44, 4, 2.3)
    climbing([(r(x0 - 4, x0 + 20), y0 - 6 + r(-2, 1), 32 - abs(rnd.gauss(0, 9))) for _ in range(40)], 4.4, 3)
    rocks("stone", ((-76, 60, 6), (-76, 10, 5), (76, 18, 7), (-24, -28, 5), (70, 40, 6)), None, [(1, .3, .7), (1.1, 1.1, 1.1), (1, .2, .5)])
    tufts((-72, 84), (-50, -28), (0, -32), (82, -8), (-80, 34), high=12, count=12)


def vineyard_mayan4(frame):
    """Three terraces of cut stones on which vines grow, on the highest a little house under straw."""
    x0, y0, x1, y1 = 0, 0, 74, 84
    lay = lambda a, b, z0, z1: ashlar("stone", a, b, z0, z1, 7, 11, 5, None, TAN, bevel=1.3)
    for i, (a0, b0, z) in enumerate(((-52, -34, 12), (-26, -14, 25), (0, 6, 38))):
        zz = [0, 12, 25][i]
        for a, b in around(a0, b0, x1, y1)[:2]:
            lay(a, b, zz if not frame else 0, z if not frame else 7)
        if not frame:
            core("dark", a0 + 2, b0 + 2, x1, y1, zz, z - 3)
            poly("earth", [(a0 + 3, b0 + 3, z - 1), (x1, b0 + 3, z - 1), (x1, y1, z - 1), (a0 + 3, y1, z - 1)], tint=(1.05, .9, .8))
            for a, b in around(a0, b0, x1, y1)[:2]:
                d, o = face(a, b)
                L = (V((*b, 0)) - V((*a, 0))).length
                n = round(L / 13)
                for k in range(n):
                    box("rosy" if i % 2 else "gold", V((*a, z - 1)) + d * L * k / n + o * 1.4, d * (L / n - .5), o * -6.4, UP * 3.6, 1.1, .4, tint=rnd.choice(TAN))
    hut = (18, 24, 60, 68)
    H = 38
    if frame:
        for x in (hut[0], hut[2]):
            for y in (hut[1], hut[3]):
                tube("wood", ((x, y, 0), (x, y, H + 24)), 2.4, 8, "clay")
        for (a, b), (c, d) in around(*hut):
            tube("wood", ((a, b, H + 24), (c, d, H + 24)), 2.1, 8, "clay")
        for i in range(3):
            for y in (0, 34, 68):
                x = (-46, -20)[i % 2]
                tube("wood", ((x, y, 0), (x, y, 34)), 1.8, 8, "clay")
        return
    core("dark", hut[0] + 2, hut[1] + 2, hut[2] - 2, hut[3] - 2, H, H + 24)
    walls(lambda a, b, p, q, s: ashlar("slab", a, b, p, q, 8, 13, 4, s, [(1.1, 1.0, .82), (1, .92, .74), (1.16, 1.08, .92)], bevel=1), *hut, H, H + 24, {0: hole((14, 30, H, H + 20))})
    opening((hut[0], hut[3]), (hut[0], hut[1]), 14, 30, H, H + 20, "wood", None, 2.2)
    for a, b in around(*hut)[:2]:
        fret(a, b, H + 20, 5)
    thatch(hut[0], hut[1], hut[2], hut[3], H + 22, H + 56, 20.4)
    for y0_, x, z in ((-22, -39, 12), (-4, -13, 25)):
        with at(0, 0, z):
            vines((x, 82), (x, y0_ + 4), "wood", 19, 4, 86, 1.0, 1.1, 1.7)
    for y, x0_, z in ((-24, -30, 12), (-4, -6, 25)):
        with at(0, 0, z):
            vines((x0_, y), (72, y), "wood", 17, 4, 74, .9, 1.05, 1.7)
    climbing([(-53 + r(-3, 0), r(-32, 80), 13 - abs(r(-8, 8))) for _ in range(36)], 4.4, 4)
    baskets("cut", "wood", (-66, 20, 8), (-64, -10, 7))
    jar("clay", -62, 46, 7, 20, band="jade", tint=(1.1, 1, .9))
    picker(-70, 66, 0, "wood", 24, 4)
    tufts((-80, 40), (-60, -44), (20, -44), (82, -20), (-76, 0))


def vineyard_trojan4(frame):
    """A white hut under burnt tiles, grown over by vines, beside it a pergola on columns; rows of vines before it."""
    x0, y0, x1, y1, H, R = 12, 12, 58, 70, 35, 25
    trojan_house(frame, x0, y0, x1, y1, H, R, "orange", (1, 12, 31), ((0, 36, 50),), 14, 8, 6)
    xs, ys, T = (-26, 0), (18, 44, 70), 34
    for x in xs:
        for y in ys:
            if frame:                          # poles, until the columns stand
                tube("wood", ((x, y, 0), (x, y, T + 1)), 2.4, 8, "cut")
            elif x < 0:
                with at(x, y):
                    drum("cream", 6, 5.6, 0, 4, 4, 8, 5, None, CREAM, bevel=1)
                column(x, y, 4, T, 3.8)
    for x in xs:
        tube("wood", ((x, ys[0] - 9, T + 2), (x, ys[-1] + 8, T + 2)), 2.4, 8, "cut", .1)
    for i in range(6):
        y = ys[0] - 6 + i * (ys[-1] - ys[0] + 12) / 5
        tube("wood", ((xs[0] - 8, y, T + 6), (xs[1] + 8, y, T + 6)), 1.9, 8, "cut", .1)
    for x in (-48, -70):
        vines((x, 72), (x, -6), "wood", 23, 4, 0 if frame else 86, 1.0, 1.05, 1.7)
    if frame:
        return
    climbing([(r(xs[0] - 8, xs[1] + 8), r(ys[0] - 8, ys[-1] + 8), T + 8 + r(0, 4)) for _ in range(230)], 5.4)
    climbing([(xs[0] - 7 + r(-2, 1), r(ys[0] - 8, ys[-1] + 8), T + 8 - abs(r(-10, 10))) for _ in range(80)], 5, 8, 1.15)
    climbing([(r(xs[0] - 8, xs[1] + 8), ys[0] - 8 + r(-2, 1), T + 8 - abs(r(-9, 9))) for _ in range(36)], 5, 4, 1.1)
    climbing([(x1 - r(0, 16), y0 - r(3, 6), H + 2 - abs(rnd.gauss(0, 11))) for _ in range(70)], 4.6, 5)
    baskets("cut", "wood", (-20, -6, 8.4), (-2, -18, 7.4))
    jar("pot", 58, -8, 7.4, 23, band="brass")
    jar("pot", 44, -16, 6, 17, tint=(.85, .8, .8))
    picker(-40, 4, 180, "wood", 26, 4)
    rocks("blue", ((-84, 50, 6), (-82, 10, 5), (74, 26, 7), (-34, -22, 5)), COOL, BLOOMS)
    crazy("flag", ragged(-34, -26, 50, 12, 8), -34, -26, 50, 12, 11.5, [(1, 1, 1), (.8, .8, .84), (1.12, 1.1, 1.06), (.9, .88, .8)], -.4, "earth", (1.0, 1.25, .62))
    tufts((-84, 80), (-60, -20), (18, -36), (78, -4))
