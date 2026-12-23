# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Ammunition maker of the Vikings: a dark house on boulders under stone scales; a sooty furnace of field stones where shot
is cast, a bowl of stone where powder is ground, casks of powder and a pile of shot as high as a man's chest; the sign
over the yard is a shot with a burning fuse."""
from four import *


def shot(x, y, z, q, **k):
    rock("shot", (x + r(-.3, .3), y + r(-.3, .3), z + q), (q, q, q), 1, .05, vary=.3, **k)


def viking4(frame):
    material("shot", [(16, 17, 20), (48, 50, 56), (132, 136, 146)], (.4, .4, .4), 5, (.35, .75), .8, .5, .3, crevice=.8)
    AT.append(AT[-1] @ Matrix.Scale(1.08, 4))
    ammunition(frame)
    AT.pop()


def ammunition(frame):
    x0, y0, x1, y1, H, R = 0, 0, 56, 70, 44, 33
    B = lambda a, b, q=2.7, **k: beam("pale", a, b, q, **k)
    for x, y in ((x0, y0), (x1, y0), (x0, y1), (x1, y1)):
        for i in range(3):
            rock("stone", (x + r(-1, 1), y + r(-1, 1), 4 + i * 6), (10 - i * 1.7, 10 - i * 1.7, 5.4), .64, .35, tint=rnd.choice(GREYS))
        tube("umber", ((x, y, 14), (x, y, H)), 4, 10, "cut")
    for a, b in around(x0, y0, x1, y1):
        fieldstones("stone", a, b, 0, 11, 9, 6, None, GREYS)
        B((*a, H), (*b, H), 2.8)
        if frame:
            for t in (.35, .66):
                p = V((*a, 0)).lerp(V((*b, 0)), t)
                B(p + UP * 9, p + UP * H, 2.1)
            B((*a, 28), (*b, 28), 2.1)
    side, end = around(x0, y0, x1, y1)[:2]
    if not frame:
        core("dark", x0 + 3, y0 + 3, x1 - 3, y1 - 3, 0, H)
        for a, b in around(x0, y0, x1, y1):
            d, o = face(a, b)
            L = (V((*b, 0)) - V((*a, 0))).length
            planks("umber", V((*a, 10)), UP * (H - 11), d * L, round(L / 6), 1.8, DARK, .6, .8, warp=.8)
            B(V((*a, 31)) + o * 2, V((*b, 31)) + o * 2, 1.8)
        poly("dark", [(x0 - 2.4, 30, 4), (x0 - 2.4, 8, 4), (x0 - 2.4, 8, 38), (x0 - 2.4, 30, 38)])
        for y in (7, 31):
            B((x0 - 3, y, 0), (x0 - 3, y, 39), 2.7)
        B((x0 - 3.6, 3, 39.6), (x0 - 3.6, 35, 39.6), 3)
        for i in range(6):
            q = 28 * (1 - (i + .4) / 6.6)
            tube("umber", ((28 - q, y0, H + 3 + i * 5.4), (28 + q, y0, H + 3 + i * 5.4)), 3.1, 8, "cut", .06, tint=rnd.choice(DARK))
        with at(28, y0 - 4, H + 13):          # a shield in the gable
            AT.append(AT[-1] @ Matrix.Rotation(math.radians(90), 4, "X"))
            lathe("umber", [(10, 0), (9.4, 1.6), (3, 2.6), (.1, 2.8)], 24, vary=0, tint=(1.1, 1, .9))
            tube("steel", [polar(w * 15, 10, 1) for w in range(25)], 1.4, 6, wobble=0)
            for w in range(0, 360, 60):
                tube("steel", (polar(w, 3, 2.8), polar(w, 9.6, 1.6)), 1, 5, wobble=0)
            shot(0, 0, 0, 3.6)
            AT.pop()
    viking_roof(x0, y0, x1, y1, H, R, "scale", [(a * .84, b * .93, c * 1.16) for a, b, c in GREYS], 11, 7, 9, 11, frame, 10, curve=1.2, sag=2, pointed=.32)
    # the lean-to of steel plates at the side in shade, casks under it
    for x in (4, 52):
        tube("pale", ((x, y0 - 27, 0), (x, y0 - 27, 22)), 2.6, 8, "cut")
        rock("stone", (x, y0 - 28, 1), (6, 5, 3.6), .7, .35, tint=rnd.choice(GREYS))
    B((0, y0 - 27, 22), (56, y0 - 27, 22), 2.4)
    # the furnace
    fx, fy = -24, 74
    if frame:
        with at(fx, fy):
            drum("stone", 25, 24, 0, 12, 8, 11, 6, None, GREYS)
            for w in range(0, 360, 60):
                B(polar(w, 21), polar(w, 12, 58), 2.2)
            tube("pale", [polar(w * 20, 13, 56) for w in range(19)], 2, 7)
        return
    planks("timber", (-3, y0 - 2, 37), (0, -29, -15), (62, 0, 0), 9, 1.7, [(1, .96, .9), (.72, .64, .58), (1.2, 1.15, 1.05), (.86, .8, .76)], .7, 2.4, warp=1)
    for i in range(9):
        rock("bone", (0 + i * 6.9, y0 - 27, 25.6), (1.2, 1.2, 1.2), 1, 0)
    for x in (10, 27, 44):
        cask("umber", "steel", x, y0 - 15, 7.4, 18)
    with at(fx, fy):
        f = lambda t: 25 - 13 * t ** .8
        n = 11
        turn = 206
        for i in range(n):
            z0, z1 = 76 * i / n, 76 * (i + 1) / n
            soot = 1 - .66 * (i / n) ** 1.4
            drum("stone", f(i / n), f((i + 1) / n), z0, z1, 7, 10, 6, lambda w, z: min((w - turn) % 360, (turn - w) % 360) < 27 and z < 24, [tuple(c * soot for c in t) for t in GREYS], True, vary=.3)
        lathe("dark", [(f(t / 8) - 3, 76 * t / 8) for t in range(9)] + [(.1, 74)], 20, vary=0)
        for z in (30, 54):
            tube("steel", [polar(w * 12, f(z / 76) + 1.6, z) for w in range(31)], 2, 6, wobble=0, tint=(.8, .8, .84))
        o = polar(turn)
        fire("ember", o * 23.4, o, 20, 21, 90)
        mouth(o * 25, o.xy, 24, 25, "stone", "dark", None, 9, 6, 6, [(.8, .8, .84), (.6, .6, .64), (1, 1, 1)])
        smoke((0, 0, 80))
    # the yard
    pale = [(1, 1, 1), (.84, .8, .76), (.94, .86, .78), (.7, .7, .72), (.62, .6, .6)]
    flags("pave", ragged(-76, -26, -4, 54, 10), -76, -26, -4, 54, 9, pale, -.2, 0, 1.3, 1.2)
    # a pile of shot
    q, m = 5.4, 4
    for z in range(m):
        for i in range(m - z):
            for j in range(m - z):
                shot(-66 + (i + z / 2) * q * 2, 10 + (j + z / 2) * q * 2, z * q * 1.42, q)
    for s, a, b in ((0, (-73, 3), (-73, 50)), (1, (-73, 3), (-26, 3))):
        tube("umber", ((*a, 2.4), (*b, 2.4)), 2.8, 8, "cut")
    # the bowl where powder is ground, its pestle hangs from three poles
    bx, by = -18, 26
    with at(bx, by):
        rock("stone", (0, 0, 4), (13, 13, 6), .7, .3, tint=(.8, .8, .82))
        lathe("stone", [(10, 6), (13, 9), (14, 16), (13, 18), (11, 17), (9.6, 12), (.1, 11)], 22, tint=(.95, .95, .95), vary=.1)
        heap("coal", 0, 0, 9, 3, 2, 46, 13)
        beam("umber", (-1, -1, 15), (-3, -3, 44), 3, tint=(1.4, 1.2, 1))
        tube("steel", ((-1, -1, 14), (-1.6, -1.6, 24)), 4.4, 10, wobble=0, tint=(.9, .9, .9))
    # casks of powder, one open, and sulphur in a chest
    for i, (x, z) in enumerate(((-44, 0), (-27, 0), (-35.5, 14))):
        lying_cask("umber", "steel", x, -14, 8, 21, z, 0, WOODS, "umber")
    cask("umber", "steel", -10, -8, 8, 20, fill=("coal", 1.8, 24))
    blooms = [(1.0, .2, .24), (.95, .1, .12), (1.1, .5, .4)]
    ivy([((x0 + x1) / 2 + s * (4 + 32 * t), y1 + 8 - abs(rnd.gauss(0, 13)), H + R + 9 - (R + 8) * t + 3 * math.sin(t * 3)) for s in (-1, 1) for t in (r(0, 1) for _ in range(60))], 4.2, None, blooms, .14)
    boulders("stone", ((66, -22, 8), (58, -30, 5.4), (72, 0, 7), (-52, 62, 7), (-60, 54, 5)), None, [(1, .3, .7), (1.1, 1.1, 1.1), (1, .2, .5)])
    with at(-60, -14, 0, 8):
        crate("umber", "pale", 0, 0, 17, 9)
        heap("cloth", 0, 0, 7.4, 4, 2.4, 40, 8, [(.86, .68, .16), (.72, .52, .08), (.94, .8, .3)])
    # the sign: a shot with a burning fuse
    B((x0 - 4, 48, 50), (x0 - 30, 48, 50), 2.2)
    B((x0 - 4, 48, 36), (x0 - 18, 48, 49), 1.7)
    for y in (45.4, 50.6):
        tube("steel", ((x0 - 25, y, 49), (x0 - 25, y, 42)), .8, 5, wobble=0)
    shot(x0 - 25, 48, 25, 9)
    tube("rope", ((x0 - 25, 48, 42), (x0 - 29, 46, 48), (x0 - 34, 44, 47)), 1.3, 6)
    heap("ember", x0 - 35, 43.6, 2.6, 2, 1.8, 10, 45.4)
    for x, y in ((-86, 30), (64, -20), (-50, -32), (70, 40), (-60, 66), (0, -36)):
        grass("grass", x, y, 12, 12, 4)
