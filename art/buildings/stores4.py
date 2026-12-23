# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Storehouses: two wings with a taller part in the corner behind a yard where the game puts its stacks. The yard is a
circle of radius 56 round the origin and stays empty; nothing before it is higher than a low wall."""
from four import *

YARD = 56


def roman4(frame):
    """A stone barn with a hoist in its gable, a tower for grain under red tiles in the corner, an open shed on stone
    pillars; pale slabs in the yard, a wall of thick stones before it."""
    x0, y0, x1, y1, H, R = 60, -46, 106, 50, 42, 30
    lay = lambda a, b, z0, z1, s: ashlar("stone", a, b, z0, z1, 7.4, 12, 4.4, s, WARM, bevel=1.1)
    B = lambda a, b, q=2.3: beam("beam", a, b, q)
    side, end = around(x0, y0, x1, y1)[:2]
    gate = (44, 74, 0, 34)
    walls(lay, x0, y0, x1, y1, 0, 14 if frame else H, {0: hole(gate, (14, 26, 15, 30), (82, 92, 15, 30)), 1: hole((15, 31, 15, 32))})
    timbers("beam", x0, y0, x1, y1, H, R, "y", 2.6, 7, 7, frame)
    # the gable over the gate with the hoist
    m, dz = y1 - 59, H + 20
    for y in (m - 15, m + 15):
        B((x0 - 3, y, 0 if frame else H - 4), (x0 - 3, y, dz), 2.3)
    B((x0 - 3, m - 17, dz), (x0 - 3, m + 17, dz), 2.3)
    for s in (-1, 1):
        B((x0 - 6, m + s * 21, dz - 3), (x0 - 6, m, dz + 15), 2.3)
    B((x0 - 22, m, dz + 13), (x0 + 24, m, dz + 13), 2.6)
    tones = [(1, 1, 1), (1.12, .95, .8), (.62, .58, .54), (1.2, .74, .5), (.8, .88, .7), (1.05, 1.1, 1.0), (.8, .6, .46)]
    if not frame:
        gables(lay, x0, y0, x1, y1, H, R, "y", 4)
        for a, u, w in pitch(x0, y0, x1, y1, H + 3.6, R, "y", 8, 6):
            sheet("dark", a, u, w)
            tiles("ochre", a, u, w, 12, 6, 1.7, tones, askew=1.9, lift=1.8, sag=1.8)
        for q in (0, 1):
            pier("stone", x0 + 1 + q * 44, y0 + 1, 10, H - 4, 6, WARM)
        opening(*side, *gate[:2], 0, 34, "beam", None, 3, 6)
        window(*side, 14, 26, 15, 30, "beam", (.4, .42, .5))
        window(*side, 82, 92, 15, 30, "beam", (.4, .42, .5))
        window(*end, 15, 31, 15, 32, "beam", (.35, .36, .45))
        d, o = face(*side)                                 # both wings of the gate stand open
        for q, s, k in ((gate[0], -1, .95), (gate[1], 1, .8)):
            p = V((*side[0], 0)) + d * q + o * 3
            w = d * s * 15 * (1 - .75 * k) + o * 15 * k
            planks("board", p, UP * 32, w, 4, 1.8, [(.62, .3, .2), (.74, .38, .24), (.52, .26, .18)], .5, .3)
            for z in (6, 25):
                beam("iron", p + UP * z + o * .4 - d * s * 1.2, p + w + UP * z + o * .4 - d * s * 1.2, .9)
        planks("board", (x0 - 4, m - 13, H - 4), (0, 26, 0), (0, 0, 22), 5, 1.6, [(.9, .66, .4), (1, .8, .5), (.7, .5, .32)], .5, .3)
        poly("dark", [(x0 - 6, m - 6, H), (x0 - 6, m + 6, H), (x0 - 6, m + 6, H + 15), (x0 - 6, m - 6, H + 15)][::-1])
        for s in (-1, 1):
            planks("ochre", (x0 - 8, m, dz + 18), (32, 0, 0), (0, s * 24, -21), 4, 1.8, tones, .5, 1.2, 4)
        tube("rope", ((x0 - 19, m, dz + 12), (x0 - 19, m, 30)), .8, 6)
        tube("iron", [V((x0 - 19, m, dz + 8)) + V((0, 3.2 * math.cos(w * .7), 3.2 * math.sin(w * .7))) for w in range(10)], 1.2, 6)
        sack(x0 - 19, m, 5.4, 17)
    # the tower in the corner
    X0, Y0, X1, Y1, T, U = 54, 54, 100, 100, 66, 88
    walls(lay, X0, Y0, X1, Y1, 0, 14 if frame else T, {0: hole((16, 28, 48, 62)), 1: hole((16, 28, 48, 62))})
    sides = around(X0, Y0, X1, Y1)
    out = 4
    big = around(X0 - out, Y0 - out, X1 + out, Y1 + out)
    for x in (X0 - out, X1 + out):
        for y in (Y0 - out, Y1 + out):
            B((x, y, 0 if frame else T - 1), (x, y, U), 2.8)
    for a, b in big:
        B((*a, T), (*b, T), 2.6)
        B((*a, U), (*b, U), 2.4)
        p, q = V((*a, 0)), V((*b, 0))
        B(p.lerp(q, .5) + UP * T, p.lerp(q, .5) + UP * U, 2)
        for s, t in ((.02, .48), (.98, .52)):
            B(p.lerp(q, s) + UP * (T + 2), p.lerp(q, t) + UP * (U - 2), 1.7)
    tip = V(((X0 + X1) / 2, (Y0 + Y1) / 2, U + 34))
    if frame:
        for x in (X0 - 9, X1 + 9):
            for y in (Y0 - 9, Y1 + 9):
                B((x, y, U - 2), tip, 2.2)
    else:
        core("dark", X0 - out + 2, Y0 - out + 2, X1 + out - 2, Y1 + out - 2, T, U)
        for a, b in big:
            ashlar("stone", a, b, T + 1, U, 7, 9, 2, None, [(1.2, 1.15, 1), (1.05, 1.02, .9), (.95, .95, .9)], out=-1)
        for s in sides[:2]:
            window(*s, 16, 28, 48, 62, "beam", (.4, .42, .5))
        reds = [(1, 1, 1), (1.14, .95, .85), (.7, .62, .6), (.88, .8, .74), (1.1, 1.15, 1.05), (.8, .9, .7)]
        hip("tile", X0 - out, Y0 - out, X1 + out, Y1 + out, U - 3, U + 33, 25, 7, 7, 8.4, reds, 1.8, .28, "tile")
        rock("iron", tip + UP * 4, (3, 3, 4), 1, 0)
        tube("iron", (tip, tip + UP * 13), [1.4, .5], 6)
    # the shed
    a0, b0, a1, b1, low, high = -46, 64, X0 - 1, 94, 33, 47
    lay((a1, b1), (a0, b1), 0, 12 if frame else high - 1, None)
    lay((a0, b1), (a0, b0 + 4), 0, 12 if frame else low + 3, None)
    for x in (a0 + 5, 4, a1 - 8):
        pier("stone", x, b0 + 2, 10, 12 if frame else low - 3, 2 if frame else 4, WARM)
        if frame:
            B((x, b0 + 2, 0), (x, b0 + 2, low), 2.2)
        B((x, b0 - 5, low - 2), (x, b1 + 2, high + 1.6), 2)
    B((a0 - 4, b0 + 1, low), (a1, b0 + 1, low), 2.6)
    if not frame:
        gold = [(.86, .84, .62), (.92, .72, .34), (.72, .7, .62), (.5, .24, .13), (.62, .32, .18), (1.0, .88, .5), (.4, .2, .12)]
        k = (high - low) / (b1 - b0)
        planks("board", (a0 - 6, b0 - 7, low + 3 - 7 * k), (0, b1 - b0 + 10, (b1 - b0 + 10) * k), (a1 - a0 + 6, 0, 0), 12, 1.8, gold, .9, 2.4, 1, vary=.3, warp=1.6)
        for t in (4, 32):
            B((a0 - 6, b0 - 7 + t, low + 5.4 + (t - 7) * k), (a1, b0 - 7 + t, low + 5.4 + (t - 7) * k), 1.7)
        planks("board", (a0 + 3, b1 - 11, 24), (a1 - a0 - 6, 0, 0), (0, 8, 0), 2, 1.4, [(.7, .5, .3)], .4, 0)
        for i, c in enumerate(((1, 1, 1), (1.2, .9, .7), (.8, .8, .9), (1.1, 1, .8), (.7, .6, .6), (1, .9, .8))):
            jar("clay", a0 + 12 + i * 14, b1 - 8, 4.4, 12, 25.4, tint=c, handles=False)
        crate("board", "beam", -24, 76, 17, 15, 0, 4, [(.8, .6, .4), (.95, .8, .55)])
        cask("bark", "iron", -8, 78, 7.6, 19)
        cask("bark", "iron", 18, 76, 7.6, 19)
        for x, y in ((30, 74), (40, 72)):
            sack(x, y, 6.2, 0, (r(.9, 1.1),) * 3)
        pale = [(1, 1, 1), (.86, .88, .92), (1.08, 1.06, 1.04), (.72, .72, .74), (.92, .86, .76), (.8, .82, .74)]
        flags("slab", ragged(-56, -56, 59, 63, 8), -56, -56, 58, 63, 11, pale, 0, 0, 1.6, 1.2)
        cask("bark", "iron", 51, 44, 7, 17)
        for x, y in ((-64, 40), (26, -66), (70, -58), (-58, 86), (112, -40)):
            grass("grass", x, y, 9, 9)
    for (a, b, n) in (((-57, 56), (-57, -22), 9), ((-20, -57), (54, -57), 9)):    # the wall before it
        a, b = V((*a, 0)), V((*b, 0))
        d = (b - a) / n
        o = V((d.y, -d.x, 0)).normalized()
        for i in range(n):
            if frame and i % 3:
                continue
            for z in range(1 if frame else 2):
                j = r(-.6, .6)
                box("stone", a + d * (i + .5 * z + .02) - o * (5 - j), o * 9, UP * r(5.6, 6.4) + V((0, 0, 0)), d * .95, 1.3, .6, tint=rnd.choice(WARM), vary=.28) if z == 0 else \
                    box("stone", a + d * (i + .02) - o * (4.4 - j) + UP * 6.2, o * 7.6, UP * r(4, 5.4), d * .94, 1.3, .6, tint=rnd.choice(WARM), vary=.28)
    for x, y in ((-57, -27), (-25, -57)):
        pier("stone", x, y, 12, 12 if frame else 19, 2 if frame else 3, WARM, None if frame else "stone")


def viking4(frame):
    """A tall storehouse on boulders, so that no mouse gets in: logs below, a wider loft of boards above, a steep roof of
    stone scales with steel rims and crossed beams; beside it a rack under plates of steel; a yard of broken flags."""
    x0, y0, x1, y1, Z, M, H, R = 62, -34, 102, 44, 13, 42, 70, 36
    B = lambda a, b, q=2.6, **k: beam("pale", a, b, q, **k)
    for x in (x0 + 2, x1 - 2):
        for y in (y0 + 2, (y0 + y1) / 2, y1 - 2):
            for i in range(3):
                rock("stone", (x + r(-1, 1), y + r(-1, 1), 3 + i * 4), (9.4 - i * 1.4, 9.4 - i * 1.4, 4.4), .68, .35, tint=rnd.choice(GREY))
            if frame:
                B((x, y, 10), (x, y, H), 2.4)
    for y in (y0 + 2, y1 - 2):
        tube("umber", ((x0 - 7, y, Z), (x1 + 7, y, Z)), 3.4, 9, "cut")
    for x in (x0 + 1, x1 - 1):
        tube("umber", ((x, y0 - 7, Z + 1), (x, y1 + 7, Z + 1)), 3.4, 9, "cut")
    j = 8                                                # the loft reaches out
    a0, b0, a1, b1 = x0 - j, y0 - j, x1 + 4, y1 + 4
    for y in (y0 - 2, y0 + 22, y0 + 48, y1 + 1):
        tube("pale", ((a0 - 5, y, M), (a1, y, M)), 3, 9, "cut")
    for x in (a0 + 2, a1 - 4):
        tube("pale", ((x, b0 - 4, M + 1), (x, b1 + 4, M + 1)), 3, 9, "cut")
    door = (y0 + 26, y0 + 50)
    if not frame:
        core("dark", x0 + 2, y0 + 2, x1 - 2, y1 - 2, Z, M)
        for i in range(5):                               # logs that cross at the corners
            z = Z + 5 + i * 5.4
            for y in (y0, y1):
                tube("umber", ((x0 - 5 - r(0, 2), y, z), (x1 + 5, y, z)), 3, 8, "cut", .06, tint=rnd.choice(DARK))
            for x in (x0, x1):
                for u, v in (((y0 - 5 - r(0, 2), door[0]), (door[1], y1 + 5 + r(0, 2))) if x == x0 else ((y0 - 5, y1 + 5),)):
                    tube("umber", ((x, u, z + 2.6), (x, v, z + 2.6)), 3, 8, "cut", .06, tint=rnd.choice(DARK))
        poly("dark", [(x0 - 1, door[0], Z), (x0 - 1, door[1], Z), (x0 - 1, door[1], M), (x0 - 1, door[0], M)][::-1])
        for y in door:
            B((x0 - 3, y, Z), (x0 - 3, y, M), 2.6)
        cask("umber", "steel", x0 + 6, door[1] - 8, 6, 17, Z + 2)
        planks("umber", (x0 - 4, door[1] + 1, Z + 2), UP * 26, (-15, 9, 0), 3, 1.8, [(1.2, 1, .8), (.9, .8, .7)], .5, .4)
        core("dark", a0 + 2, b0 + 2, a1 - 2, b1 - 2, M + 2, H)
        for i, (a, b) in enumerate(around(a0, b0, a1, b1)):
            d, o = face(a, b)
            L = (V((*b, 0)) - V((*a, 0))).length
            planks("umber", V((*a, M + 2)), UP * (H - M - 2), d * L, round(L / 6), 1.8, DARK, .6, .8, warp=.8)
        side, end = around(a0, b0, a1, b1)[:2]
        opening(*side, 34, 56, M + 5, M + 24, "pale", "umber", 2.4, 0, [(1.3, 1.1, .9), (1, .86, .74)], 2.6)
        for q in (14, 74):
            window(*side, q - 6, q + 6, M + 7, M + 20, "pale", (.95, .7, .3), (1, 1), 1.5, out=2.6)
        window(*end, 16, 34, M + 7, M + 21, "pale", (.5, .4, .3), (1, 1), 1.5, out=2.6)
        m = (a0 + a1) / 2
        for i in range(6):
            q = (a1 - a0) / 2 * (1 - (i + .4) / 6.6)
            tube("umber", ((m - q, b0, H + 3 + i * 6), (m + q, b0, H + 3 + i * 6)), 3.2, 8, "cut", .06, tint=rnd.choice(DARK))
        with at(m, b0 - 4, H + 14):                      # a shield in the gable
            AT.append(AT[-1] @ Matrix.Rotation(math.radians(90), 4, "X"))
            lathe("umber", [(10, 0), (9.4, 1.6), (3, 2.6), (.1, 2.8)], 24, vary=0, tint=(1.4, .6, .5))
            tube("steel", [polar(w * 15, 10, 1) for w in range(25)], 1.3, 6, wobble=0)
            rock("steel", (0, 0, 3), (3.4, 3.4, 2), 1, 0, tint=(1.3, 1.3, 1.3))
            AT.pop()
    for x in (a0, a1):
        for y in (b0, b1):
            B((x, y, M), (x, y, H), 2.9)
    for a, b in around(a0, b0, a1, b1):
        B((*a, H), (*b, H), 2.7)
    viking_roof(a0, b0, a1, b1, H, R, "scale", GREYS, 12, 7, 8, 10, frame, 10, curve=1.2, sag=2, pointed=.32)
    # the stairs
    for y in (door[0] - 1, door[1] - 2):
        B((x0 - 1, y, Z + 1), (x0 - 19, y, 1), 1.8)
    if not frame:
        for i in range(3):
            planks("pale", (x0 - 8 - i * 5, door[0] - 1, Z - 1.6 - i * 4), (0, door[1] - door[0], 0), (5.6, 0, 0), 1, 2, None, .3, 1)
    # the rack beside it
    p0, q0, p1, q1, low, high = -46, 64, 54, 92, 34, 47
    for x in (p0, 3, p1 - 3):
        tube("pale", ((x, q0, 0), (x, q0, low)), 3, 9, "cut")
        rock("stone", (x, q0 - 1, 2), (7, 6.4, 5), .7, .35, tint=rnd.choice(GREY))
        tube("pale", ((x, q1, 0), (x, q1, high)), 3, 9, "cut")
        B((x, q0 - 6, low - 1), (x, q1 + 4, high + 2), 2.2)
    for y, z in ((q0, low), (q1, high)):
        tube("pale", ((p0 - 7, y, z + 2), (p1 + 3, y, z + 2)), 2.7, 9, "cut")
    if not frame:
        fieldstones("stone", (p1, q1), (p0, q1), 0, 16, 8, 5, None, GREY)
        fieldstones("stone", (p0, q1), (p0, q0 + 4), 0, 14, 8, 5, None, GREY)
        planks("umber", (p0, q1, 15), UP * (high - 14), (p1 - p0, 0, 0), 17, 1.6, DARK, .5, .8)
        planks("umber", (p0, q1, 13), UP * 25, (0, q0 - q1 + 4, 0), 5, 1.6, DARK, .5, .8)
        k = (high - low) / (q1 - q0)
        for row in range(3):                             # plates that overlap
            y = q0 - 8 + row * (q1 - q0 + 12) / 3
            planks("steel", (p0 - 7 + r(-1, 1), y, low + 4.4 + (y - q0) * k), (0, 14.4, 14.4 * k - 1.4), (p1 - p0 + 12, 0, 0), 11, 1.4, [(.8, .8, .84), (.62, .6, .66), (1.1, 1.1, 1.14), (.9, .74, .62)], .5, 1.2, warp=.6)
            for i in range(11):
                rock("bone", (p0 - 2 + i * 10.2, y + 2, low + 6.6 + (y - q0) * k), (1.2, 1.2, 1.2), 1, 0)
        cask("umber", "steel", -28, 76, 8, 21)
        cask("umber", "steel", -10, 74, 8, 21)
        crate("timber", "pale", 14, 76, 17, 16, 0, 6, [(.8, .66, .5), (1, .9, .7)])
        for x, y in ((30, 72), (40, 76)):
            sack(x, y, 6.6, 0, (r(.9, 1.1),) * 3)
        for i in range(4):                               # dried fish hang from the beam
            x = -38 + i * 6
            rock("bone", (x, q0 - 3, 23), (1.9, 1, 6), .9, .2, tint=(.95, .88, .72))
            piece("bone", [(x, q0 - 3, 18), (x - 2.4, q0 - 3, 14), (x + 2.4, q0 - 3, 14)], [(0, 1, 2)], tint=(.85, .8, .62))
        pale = [(1, 1, 1), (.84, .8, .76), (1.06, 1.05, 1.02), (.94, .86, .78), (.7, .7, .72)]
        flags("pave", ragged(-57, -57, 60, 62, 9), -57, -57, 60, 62, 9.4, pale, 0, 0, 1.5, 1.3)
        cask("umber", "steel", 56, -52, 7, 18)
        for x, y in ((-66, 36), (30, -66), (72, -54), (-58, 82), (112, -34), (-66, -40)):
            grass("grass", x, y, 12, 12, 4)
    for x, y, s in ((-60, 50, 1), (-62, 34, .8), (-60, -44, 1), (-50, -60, .9), (46, -61, 1), (30, -62, .7), (-62, 10, .7), (-20, -62, .75)):
        if frame and s < 1:
            continue
        rock("stone", (x, y, 3 * s), (8 * s, 6.6 * s, 6 * s), .7, .35, (polar(x), polar(x + 90), UP), tint=rnd.choice(GREY))
    for x, y in ((-60, -30), (-32, -61)):                # two carved posts where one enters
        tube("pale", ((x, y, 0), (x, y, 17), (x, y - 1, 25)), [3.6, 3.4, 4.4], 9, "cut")
        rock("stone", (x + 1, y + 1, 1), (7, 6, 4), .7, .35, tint=rnd.choice(GREY))


def mayan4(frame):
    """A storehouse of stone in steps: a hall with a painted band and a wide door between pillars, a higher part in the
    corner, golden slabs on the roofs behind a parapet of blocks, a sun of gold on the crest; on a step beside it a granary under straw."""
    lay = lambda a, b, z0, z1, s: ashlar("stone", a, b, z0, z1, 7.4, 12, 4.6, s, TAN, bevel=1.3)
    B = lambda a, b, q=2.4, **k: tube("wood", (a, b), q, 8, "clay", .08, **k)
    red = (.95, .4, .7)
    block = lambda *a, **k: mayan_block(frame, *a, band="fret", floor="gold", slab=8.6, back=red, **k)

    # the hall with its door
    x0, y0, x1, y1, H = 62, -48, 108, 50, 56
    gate, mid = (20, 78, 0, 37), 49
    openings = {0: hole(gate), 1: hole((17, 29, 20, 32))}
    block(x0, y0, x1, y1, H, {**openings, -1: [gate[:2]]})
    side, end = around(x0, y0, x1, y1)[:2]
    d, o = face(*side)
    if not frame:
        talud(x0, y0, x1, y1, 0, 17, 5, {0: hole((gate[0] - 6, gate[1] + 6, 0, 37))})
        poly("dark", [V((*side[0], z)) + d * q + o * .2 for q, z in ((gate[1], 0), (gate[0], 0), (gate[0], 37), (gate[1], 37))])
        e, n = face(*end)
        poly("dark", [V((*end[0], z)) + e * t + n * .3 for t, z in ((29, 20), (17, 20), (17, 32), (29, 32))])
        for t in (2, 5, 8):
            beam("wood", V((*end[0], 20)) + e * (17 + t) + n * 1, V((*end[0], 32)) + e * (17 + t) + n * 1, .9)
        for q in gate[:2]:                                # red posts of the door
            s = 1 if q == gate[0] else -1
            box("paint", V((*side[0], 1)) + d * (q + s * (4.6 if s > 0 else 8.2)) + o * .4, o * 2, UP * 35, d * 3.6, .5, .3, tint=(.74, .7, .7))
        for i, (q, w, h, m) in enumerate(((13, 6.4, 20, "clay"), (24, 5.6, 17, "clay"), (39, 6.4, 19, "clay"), (50, 5.4, 16, "clay"))):    # goods just inside
            p = V((*side[0], 0)) + d * (gate[0] + q) + o * 3
            if i in (1, 3):
                sack(p.x, p.y, 7.4, 1, (1, .92, .8))
            else:
                jar(m, p.x, p.y, w, h, 1, band=("paint", "jade")[i // 2], tint=(.95, .9, .85))
    for q in (*gate[:2], mid):                            # pillars, a stone with signs over them
        p = V((*side[0], 0)) + d * q + o * 6
        pier("rosy", p.x, p.y, 10.4, 12 if frame else 37, 2 if frame else 4, TAN, bevel=1)
        if not frame and q != mid:
            carved(p + V((-5.2, 4.2, 24)), V((0, -1, 0)), V((-1, 0, 0)), 8.4, 8.4)
    if not frame:
        p = V((*side[0], 37)) + d * (gate[0] - 8) + o * 1
        w = gate[1] - gate[0] + 16
        box("rosy", p, o * 11.4, UP * 12, d * w, 1.2, .4, tint=(1.05, 1.03, .98))
        glyphs(p + o * 11.6 + UP * 2.4 + d * 14, d, o, w - 28, 7.4, 3.7)
        for q in (2.4, w - 11.2):
            carved(p + o * 11.4 + UP * 1.8 + d * q, d, o, 8.8, 8.8)
        box("rosy", p + UP * 12 - d * 1.6 + o * -1, o * 14, UP * 3.4, d * (w + 3.2), 1, .4, tint=(1.12, 1.1, 1.04))
        for x, y in ((x0 + 1, y0 + 1), (x1 - 1, y0 + 1)):
            cube(x, y, H + 1, 13, 12)
            rock("brass", (x, y, H + 14.4), (4, 4, 3.4), .8, .05)
    # the corner, higher, with the comb of stone that the houses of this tribe carry
    X0, Y0, X1, Y1, T = 54, 52, 106, 102, 80
    block(X0, Y0, X1, Y1, T, {0: hole((17, 33, 42, 56)), 1: hole((17, 33, 42, 56))})
    if frame:
        for y in (Y0 + 12, Y1 - 12):
            B((X0 + 26, y, T), (X0 + 26, y, T + 44), 2.4)
        B((X0 + 26, Y0 + 9, T + 42), (X0 + 26, Y1 - 9, T + 42), 2.2)
        B((X0 + 26, Y0 + 12, T + 4), (X0 + 26, Y1 - 12, T + 38), 1.8)
    else:
        talud(X0, Y0, X1, Y1, 0, 26, 6)
        for s in around(X0, Y0, X1, Y1)[:2]:
            e, n = face(*s)
            poly("dark", [V((*s[0], h)) + e * t + n * .4 for t, h in ((33, 42), (17, 42), (17, 56), (33, 56))])
            box("rosy", V((*s[0], 38)) + e * 13, n * 4.4, UP * 4, e * 24, 1, .4, tint=(1.1, 1.1, 1.04))
            box("rosy", V((*s[0], 56)) + e * 14, n * 3.4, UP * 4, e * 22, 1, .4, tint=(1.05, 1.05, 1))
        for x, y in ((X0 + 1, Y0 + 1), (X1 - 1, Y0 + 1), (X0 + 1, Y1 - 1)):
            cube(x, y, T + 1, 13.6, 13)
            rock("brass", (x, y, T + 15.4), (4.2, 4.2, 3.6), .8, .05)
        left, front = (V((0, -1, 0)), V((-1, 0, 0))), (V((1, 0, 0)), V((0, -1, 0)))
        mid = (Y0 + Y1) / 2
        tiers = (X0 + 11, Y0 + 8, X1 - 8, Y1 - 8, T, T + 13), (X0 + 15, Y0 + 11, X1 - 12, Y1 - 11, T + 13, T + 40), (X0 + 18, mid - 9, X1 - 16, mid + 9, T + 40, T + 52)
        for ax, ay, bx, by, z0, z1 in tiers:
            box("rosy", (ax, ay, z0), (bx - ax, 0, 0), (0, by - ay, 0), (0, 0, z1 - z0), 1.6, .3, tint=(1, .98, .95), vary=.05)
            box("rosy", (ax - 2.6, ay - 2.6, z1 - 3.4), (bx - ax + 5.2, 0, 0), (0, by - ay + 5.2, 0), (0, 0, 4.4), 1.2, .3, tint=(1.16, 1.14, 1.06))
        glyphs((X0 + 11, Y1 - 11, T + 2), *left, Y1 - Y0 - 22, 7, 3.8)
        glyphs((X0 + 14, Y0 + 8, T + 2), *front, X1 - X0 - 25, 7, 3.8)
        for z in (T + 15, T + 25.6):
            carved((X0 + 15, Y1 - 11.6, z), *left, 6.4, 9.6, back=red)
            carved((X0 + 15, Y0 + 18, z), *left, 6.4, 9.6, back=red)
            carved((X0 + 16.4, Y0 + 11, z), *front, 10, 9.6, back=red)
            carved((X0 + 27.6, Y0 + 11, z), *front, 10, 9.6, back=red)
        box("rust", (X0 + 14.6, mid - 8.6, T + 14.6), (1, 0, 0), (0, 17.2, 0), (0, 0, 21.4), .2, .1, tint=red)
        sun((X0 + 13.6, mid, T + 27), 10.6)
        carved((X0 + 18, mid + 6, T + 41), *left, 12, 7.4, back=red)
        carved((X0 + 20, mid - 9, T + 41), *front, 12, 7.4, back=red)
    # the granary on a step
    gx, gy, q, h, top = 2, 84, 27, 50, 90
    for a, b in around(-36, 64, 53, 104)[:4]:
        lay(a, b, 0, 9, None)
    piece("stone", [(-34, 66, 8.6), (53, 66, 8.6), (53, 102, 8.6), (-34, 102, 8.6)], [(0, 1, 2, 3)], vary=0)
    if not frame:
        flags("stone", lambda x, y: True, -35, 65, 46, 97, 8, TAN, 8.4, 0, 1.3)
    with at(gx, gy, 9):
        lathe("dark", [(q - 3, 0), (q - 3, 10 if frame else h - 9)], 24, vary=0)
        drum("stone", q, q - 1, 0, 8 if frame else h - 9, 6.6, 10, 5, lambda w, z: min((w - 262) % 360, (262 - w) % 360) < 21 and z < 24, TAN)
        if frame:
            for w in range(20, 380, 60):
                B(polar(w, q - 3), polar(w, q - 4, h - 8), 2.2)
                B(polar(w, q + 4, h - 13), polar(w, 1, top - 9), 2)
            tube("wood", [polar(w * 15, q - 3, h - 9) for w in range(25)], 1.9, 7)
        else:
            o2, d2 = polar(262), polar(352)
            poly("dark", [o2 * (q + .4) + d2 * s + UP * z for s, z in ((9, 0), (-9, 0), (-9, 24), (9, 24))])
            tones = [(1, 1, 1), (.84, .74, .55), (1.1, 1.05, .95), (.6, .48, .32), (.95, .85, .6)]
            under = cone(3, q + 7, top - 8, h - 13, 3)
            lathe("rust", [(max(.5, p.x - 1.4), p.z - 1) for p in (under(0, t / 8)[0] for t in range(8, -1, -1))], 28, vary=0, tint=(.5, .42, .3))
            straw("straw", under, lambda t: 2 * math.pi * (3 + (q + 5) * t), 12, 14, 1.05, .85, tones, 1.8, .2)
            for w in range(0, 360, 14):
                blade("straw", polar(w, 1.4, top - 11), polar(w, r(1.5, 5), r(9, 14)), 1.6, polar(w + 90), .5)
            tube("paint", [polar(w * 45, 3, top - 7) for w in range(9)], 1.2, 6, wobble=0)
            for t in (.38, .8):
                p = under(0, t)[0]
                tube("jade" if t < .5 else "violet", [polar(w * 10, p.x + 1.6, p.z + 1.2) for w in range(37)], 1.1, 6, wobble=.05)
    if not frame:
        for x, y, q, h, b in ((-30, 73, 6.6, 20, "violet"), (-24, 92, 6, 18, "jade"), (38, 73, 7.4, 23, "paint"), (46, 80, 6, 18, "jade")):
            jar("clay", x, y, q, h, 9.6, band=b, tint=(r(.9, 1.1), r(.9, 1), .85))
        for i in range(2):                                # a step down to the yard
            box("rosy", (-12, 56 + i * 4, 0), (28, 0, 0), (0, 6, 0), (0, 0, 3 + i * 3), 1.2, .5, tint=rnd.choice(TAN))
        warm = [(.92, .9, .86), (.8, .76, .7), (.7, .64, .56), (1, .98, .92), (.88, .8, .66), (.76, .78, .8)]
        inside = ragged(-52, -52, 62, 70, 1)
        flags("gold", inside, -51, -51, 61, 68, 13, warm, .3, 0, 1.6, 1.25)
        for x, y, q in ((54, 44, 6.4),):
            basket("clay", "clay", x, y, q, 9)
            for i in range(13):
                w = i * 137.5
                p = polar(w, q * .72 * math.sqrt(i / 13), 9 + 2.4 * (1 - i / 13))
                tube("straw", (p + V((x, y, 0)), p + V((x, y, 0)) + polar(r(0, 360), 4.4, 1.4)), [1.5, .7], 6, tint=(1.1, 1, .7))
        for x, y in ((-66, 12), (12, -66), (-56, 80), (116, -36), (-64, -40)):
            grass("grass", x, y, 11, 12, 4)
    for a, b in (((-56, 60), (-56, -20)), ((-20, -56), (60, -56))):     # blocks round the yard
        a, b = V((*a, 0)), V((*b, 0))
        m = 7
        d = (b - a) / m
        o = V((d.y, -d.x, 0)).normalized()
        for i in range(m):
            if frame and i % 3:
                continue
            e = r(-.6, .8)
            box("violet", a + d * (i + .03) - o * (5.4 - e), o * 11, UP * r(6, 7.4), d * .94, 1.6, .6, tint=rnd.choice(TAN), vary=.28)
    for x, y in ((-56, -26), (-26, -56)):
        pier("stone", x, y, 13, 7 if frame else 15, 1 if frame else 2, TAN, None if frame else "rosy", 1.5)
        if not frame:
            box("jade", (x - 6.6, y - 3, 5), (-.9, 0, 0), (0, 6, 0), (0, 0, 5), .3, .1)
            box("paint", (x - 3, y - 6.6, 5), (6, 0, 0), (0, -.9, 0), (0, 0, 5), .3, .1)


def trojan4(frame):
    """A magazine under a roof of bundled reed: below a hall between thick columns with great jars before the store door,
    above white plaster that falls from the stones, with a hatch and a beam for the rope; in the corner a round tower
    under tiles, a shed of half logs on a wall of blue stones, a court of broken slabs."""
    x0, y0, x1, y1, M, H, R = 64, -48, 106, 48, 37, 74, 32
    B = lambda a, b, q=2.3, **k: tube("wood", (a, b), q, 8, "cut", .12, **k)
    S = lambda a, b, q=2.1, **k: beam("wood", a, b, q, tint=(.74, .72, .62), **k)
    quoin = lambda x, y, z0, z1, s=9: [box("blue", (x - s / 2 + r(-.6, .6), y - s / 2 + r(-.6, .6), z0 + i * 7), (s, 0, 0), (0, s, 0), (0, 0, 6.6), 1.3, .5, tint=rnd.choice(COOL)) for i in range(int((z1 - z0) / 7))]
    red = [(.8, .72, .7), (.62, .56, .56), (.95, .82, .76)]
    blooms = [(1.1, .3, .45), (.9, .15, .2), (1.1, .6, .7)]
    # below: cut stones behind, thick columns before them
    back = x0 + 13
    core("dark", back + 2, y0 + 3, x1 - 3, y1 - 3, 0, 12 if frame else M)
    door = hole((34, 62, 0, 32))
    for a, b, s in (((back, y1), (back, y0), door), ((back, y0), (x1, y0), None), ((x1, y0), (x1, y1), None)):
        ashlar("blue", a, b, 0, 12 if frame else M, 8, 13, 5, s, COOL, bevel=1.3)
        d, o = face(a, b)
        L = (V((*b, 0)) - V((*a, 0))).length
        if not frame:                         # a foot of red bricks
            for i in range(int(L / 7)):
                if not (s and s(i * 7 + 3, 2)):
                    box("pot", V((*a, 0)) + d * (i * 7 + .3), o * 3, UP * 4.6, d * 6.4, .6, .3, tint=rnd.choice(red))
    quoin(x1 - 1, y0 + 1, 0, 14 if frame else M)
    for y in (y0 + 6, -2, y1 - 10):
        with at(x0 - 1, y):
            drum("blue", 11, 10.4, 0, 6, 6, 8, 6, None, COOL, bevel=1.2)
            lathe("blue", [(9.6, 5.2), (.1, 5.8)], 14, tint=(.9, .9, .92))
            if frame:
                S((0, 0, 5), (0, 0, M), 2.6)
                continue
            drum("blue", 6.6, 5.8, 6, M - 5, 7, 9, 6, None, [(1.05, 1.04, 1.02), (.86, .86, .9), (1.16, 1.14, 1.1)], bevel=1.2)
            box("blue", (-8, -8, M - 6), (16, 0, 0), (0, 16, 0), (0, 0, 5), 1.2, .5, tint=(1.12, 1.1, 1.06))
    if not frame:
        flags("flag", lambda x, y: True, x0 - 10, y0, back - 8, y1 - 8, 9, [(1, 1, 1), (.85, .85, .88), (1.1, 1.08, 1.05)], 0, 0)
        poly("dark", [(back - .4, y1 - q, z) for q, z in ((62, 0), (34, 0), (34, 26), (40, 31), (48, 33), (56, 31), (62, 26))])
        for i in range(7):                    # the arch of the store door
            w = 180 * (i + .5) / 7
            u = V((0, -math.cos(math.radians(w)), math.sin(math.radians(w)) * .8))
            t = V((0, math.sin(math.radians(w)), math.cos(math.radians(w)) * .8))
            box("flag", V((back - 1, 0, 21)) + u * 13.4 - t * 3.2, V((4.4, 0, 0)) * -1, u * 7, t * 6.4, 1, .4, tint=(1.15, 1.12, 1.06))
        for i, (y, q) in enumerate(((34, 8.6), (23, 7.4), (-21, 8.6), (-33, 7.6))):
            jar("pot", back - 9, y, q, q * 3.5, 1.4, tint=[(1, 1, 1), (1.15, 1.0, .9), (.8, .75, .75)][i % 3], band="brass" if i % 2 == 0 else None, turn=20)
        for x, y, k in ((back - 6, 12, 8), (back - 7, -7, 7.4)):
            sack(x, y, k, 1.4, (1, .95, .85))
    # above: plaster on stones
    a0, b0, a1 = x0 - 6, y0 - 4, x1 + 2
    up = around(a0, b0, a1, y1)
    for x in (a0, a1):
        for y in (b0, y1):
            S((x, y, M), (x, y, H), 2.9)
    for a, b in up:
        S((*a, M), (*b, M), 3.4)
        S((*a, H), (*b, H), 2.8)
    if frame:
        for t in (.33, .67):
            y = b0 + (y1 - b0) * t
            S((a0, y, M), (a0, y, H), 2.2)
        for u, v in (((a0, y1), (a0, y1 - 28)), ((a0, b0), (a0, b0 + 28)), ((a0, b0), (a1, b0))):
            S((*u, M + 2), (*v, H - 3), 1.8)
    else:
        core("dark", a0 + 3, b0 + 3, a1 - 3, y1 - 3, M, H)
        for i, (a, b) in enumerate(up[:2]):
            d, o = face(a, b)
            L = (V((*b, 0)) - V((*a, 0))).length
            p = V((*a, 0))
            poly("plaster", [p + UP * M, p + d * L + UP * M, p + d * L + UP * H, p + UP * H], tint=(.94, .93, .9))
            for _ in range(80 if i == 0 else 34):          # the plaster has come off here and there
                c = rnd.choice((.1, .1, .56, .9))
                q, z = c * L + rnd.gauss(0, 6), M + 5 + abs(rnd.gauss(0, 8))
                if 3 < q < L - 3 and z < H - 5:
                    rock("blue", p + d * q + UP * z + o * r(-.5, .3), (r(2.6, 4.4), 1.5, r(2, 3)), .84, .3, (d, o, UP), tint=rnd.choice(COOL), vary=.35)
            ivy([p + d * rnd.choice((.2, .84)) * L + d * rnd.gauss(0, 6) + UP * (M + 2 + abs(rnd.gauss(0, 7))) + o * 1.6 for _ in range(26)], 2.6, [(.9, 1.1, .5), (.6, .8, .4)])
            for e in (0, L):                               # stones at the corners
                if i == 0 or e == L:
                    c = p + d * e - o * 2.4 + d * (2.4 if e == 0 else -2.4)
                    quoin(c.x, c.y, M + 3, H - 1, 8.4)
        d, o = face(*up[0])
        L = y1 - b0
        for q in (.17, .72):
            window(*up[0], L * q, L * q + 13, M + 11, M + 27, "wood", (.3, .32, .4), (1, 1), 1.7)
        opening(*up[0], L * .42, L * .42 + 19, M + 3, M + 30, "wood", "wood", 2.4, 0, [(.8, .72, .6), (.6, .54, .46)])
        y = y1 - L * .42 - 9.5                             # beam and rope over the hatch
        S((a0 + 4, y, H - 2), (a0 - 14, y, H + 1), 2.6)
        tube("rope", ((a0 - 11.4, y, H - 1), (a0 - 11.4, y, M + 16)), 1, 5)
        sack(a0 - 11.4, y, 6.4, M + 3, (1, .92, .8))
    # the roof
    mid = (a0 + a1) / 2
    timbers("wood", a0, b0, a1, y1, H, R, "y", 2.4, 5, 8, frame, M)
    if not frame:
        poly("plaster", [(a0, b0, H), (a1, b0, H), (mid, b0, H + R)], tint=(.94, .93, .9))
        for _ in range(26):
            x, z = r(-1, 1), abs(rnd.gauss(0, 8))
            rock("blue", (mid + x * (a1 - a0) / 2 * (1 - z / R) * .9, b0 - r(-.3, .4), H + 3 + z), (r(2.6, 4), 1.4, r(2, 3)), .84, .3, (V((1, 0, 0)), V((0, -1, 0)), UP), tint=rnd.choice(COOL), vary=.35)
        S((mid, b0 - 1, H), (mid, b0 - 1, H + R), 2.2)
        reed_roof(a0, b0, a1, y1, H + 3, R, 8, 9)
    # the tower
    cx, cy, q, T = 76, 80, 28, 104
    with at(cx, cy):
        lathe("dark", [(q - 3, 0), (q - 3, 16 if frame else T)], 24, vary=0)
        drum("blue", q + 5, q + 1, 0, 16 if frame else 48, 8, 12, 6, tints=COOL, bevel=1.3)
        if frame:
            for w in range(0, 360, 45):
                S(polar(w, q - 3), polar(w, q - 4, T), 2.3)
                S(polar(w, q + 8, T - 8), polar(w, 1, T + 36), 2.1)
            for z in (44, T):
                tube("wood", [polar(w * 15, q - 3, z) for w in range(25)], 2, 7)
        else:
            lathe("plaster", [(q, 47), (q - 1, T)], 40, vary=.05, tint=(.94, .93, .9))
            for _ in range(110):
                w, z = rnd.choice((165, 222, 290)) + rnd.gauss(0, 12), 50 + abs(rnd.gauss(0, 15))
                if z < T - 6:
                    rock("blue", polar(w, q - .9, z), (1.6, r(2.8, 4.4), r(2, 3)), .84, .3, (polar(w), polar(w + 90), UP), tint=rnd.choice(COOL), vary=.35)
            drum("blue", q + 1.6, q + 1.6, T - 9, T - 1, 8, 10, 4, tints=COOL)
            for w in (196, 252):
                o, d = polar(w), polar(w + 90)
                poly("dark", [o * (q + 1) + d * s * 5 + UP * z for s, z in ((1, 72), (-1, 72), (-1, 86), (1, 86))])
                box("blue", o * (q - 1) - d * 7 + UP * 68, o * 4, UP * 4, d * 14, .8, .3, tint=(1.12, 1.1, 1.05))
                box("blue", o * (q - 1) - d * 7 + UP * 86, o * 3.4, UP * 4, d * 14, .8, .3, tint=(1.05, 1.04, 1))
            tones = [(1, 1, 1), (.76, .72, .68), (1.14, 1.06, .96), (.9, .92, .8), (.62, .56, .52), (1.05, .88, .8)]
            cap("orange", None, 0, 0, q + 10, T - 6, T + 34, 7, 8.6, tones, lift=2.4, belly=-1.5, top=2.4)
            jar("pot", 0, 0, 5.6, 15, T + 32, tint=(.9, .85, .85), band="brass")
    # the shed
    p0, q0, p1, q1, low, high = -42, 66, 48, 94, 40, 54
    ashlar("blue", (p1, q1), (p0, q1), 0, 12 if frame else high, 8, 13, 5, None, COOL, bevel=1.3)
    ashlar("blue", (p0, q1), (p0, q0 + 12), 0, 12 if frame else 26, 8, 12, 5, None, COOL, bevel=1.3)
    for x in (p0 + 2, 4, p1 - 3):
        box("blue", (x - 5.6, q0 - 5, 0), (11, 0, 0), (0, 11, 0), (0, 0, 8), 1.3, .5, tint=rnd.choice(COOL))
        B((x, q0 + 1, 7), (x, q0 + 1, low), 3.4)
        B((x, q0 - 5, low - 1), (x, q1 + 2, high), 2.4)
        for s in (-1, 1):
            if p0 < x + s * 10 < p1:
                B((x, q0 + 1, low - 13), (x + s * 11, q0 + 1, low - 1), 1.8)
    B((p0 - 5, q0 + 1, low + 1), (p1 + 6, q0 + 1, low + 1), 3)
    if not frame:
        tones = [(1, .96, .84), (.72, .68, .56), (1.2, 1.12, .98), (.9, .74, .6), (.56, .5, .42), (.86, .9, .66)]
        n = 25
        for i in range(n):                    # half logs
            x = p0 - 6 + (p1 - p0 + 12) * (i + .5) / n
            e = r(-2, 2.4)
            tube("wood", ((x + r(-.8, .8), q1 + 4, high + 5.4), (x, (q0 + q1) / 2, (low + high) / 2 + 4 + r(-.6, .6)), (x + r(-1, 1), q0 - 8 - e, low + 1.4)), r(2.1, 2.7), 7, "cut", .16, tint=rnd.choice(tones))
        B((p0 - 8, q0 - 1, low + 6.6), (p1 + 6, q0 - 1, low + 6.6), 1.6)
        ivy([(p0 - 3 - r(0, 3), q0 + r(8, 28), 28 - abs(rnd.gauss(0, 11))) for _ in range(64)], 4, None, blooms, .16)
        ivy([(p0 + r(-7, 16), q0 + r(-7, 20), low + 7 + r(0, 8)) for _ in range(64)], 4, None, blooms, .2)
        reds = [(1, 1, 1), (1.15, 1.0, .9), (.8, .75, .75)]
        for i, (x, y, s) in enumerate(((-24, 80, 8.4), (-7, 78, 9), (36, 76, 8.6), (20, 82, 7.6))):
            jar("pot", x, y, s, s * 3.3, tint=reds[i % 3], band="brass" if i == 1 else None, turn=70)
        crate("wood", "wood", -34, 65, 14, 12, 0, 10, [(1.1, 1, .9), (.85, .8, .7)])
        # the court
        slabs = [(1, 1, 1), (.8, .8, .84), (1.12, 1.1, 1.06), (.9, .88, .8), (.7, .7, .74), (.86, .9, 1.0)]
        edge = ragged(-56, -56, 60, 66, 13)
        crazy("flag", edge, -58, -58, 62, 68, 12.4, slabs, 0, "earth", (1.0, 1.25, .62))
        for i in range(26):                   # straw that has fallen
            x, y, w = r(-50, 54), r(-50, 60), r(0, 360)
            tube("rope", ((x, y, 2.2), V((x, y, 2.4)) + polar(w, r(4, 7))), .7, 4, wobble=0, tint=(1.1, 1, .5))
        for x, y in ((-62, 30), (24, -66), (-20, -64), (116, -40), (-58, 58), (66, -62)):
            grass("grass", x, y, 10, 11, 4)
        for x, y in ((-55, 52), (52, -55)):
            pier("blue", x, y, 11, 15, 2, COOL, "blue")
            jar("pot", x, y, 5.4, 9, 18, .8, handles=False)
            ivy([(x + r(-6, 6), y + r(-6, 6), r(25, 33)) for _ in range(26)], 3.8, None, blooms, .4)
    for x, y, s in ((-60, 30, 1), (-61, 8, .7), (-60, -44, 1), (-46, -60, .9), (26, -61, 1), (4, -62, .7), (-58, -58, .8)):
        if frame and s < 1:
            continue
        rock("blue", (x, y, 2 * s), (7.6 * s, 6 * s, 5 * s), .72, .35, (polar(x), polar(x + 90), UP), tint=rnd.choice(COOL))
