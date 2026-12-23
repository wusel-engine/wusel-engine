# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The vine grower of the Romans, for economies in which one house grows what the drink is made of: a stone house with a
sagging roof, before it a stout arbour from which the grapes hang, a tub into which the baskets are emptied, a shed for
the casks."""
from four import *

GRAPE = [(1, 1, 1), (.7, .62, .8), (1.3, 1.1, 1.2), (.85, .7, .7), (1.0, .8, 1.25)]


def berry(x, y, z, q):
    rock("grape", (x, y, z), (q, q, q), 1, 0, None, 1, tint=rnd.choice(GRAPE), vary=.4)


def grapes(x, y, z, size=1.0):
    """A bunch that hangs from (x, y, z)."""
    for i in range(15):
        t = i / 15
        q = 3.4 * (1 - t) ** .7 * size
        p = polar(i * 137.5, q * .8)
        berry(x + p.x, y + p.y, z - t * 10 * size, 1.75 * size)


def roman4(frame):
    material("grape", [(26, 6, 40), (88, 28, 112), (186, 130, 214)], (.5, .5, .5), 3, (.3, .7), 0, .35, glow=.05, crevice=.9)
    x0, y0, x1, y1, H, R = 0, 0, 56, 78, 46, 30
    B = lambda a, b, q=2.6: beam("beam", a, b, q)
    green = [(1, 1, 1), (.86, .96, .82), (1.12, 1.1, .96), (.78, .8, .78), (1.02, 1.08, .9)]
    lay = lambda a, b, z0, z1, s: ashlar("stone", a, b, z0, z1, 7.6, 12, 4.6, s, green, bevel=1.2)
    walls(lay, x0, y0, x1, y1, 0, 14 if frame else H, {0: hole((40, 58, 0, 34)), 1: hole((18, 38, 16, 34))})
    timbers("beam", x0, y0, x1, y1, H, R, "y", 2.8, 7, 7, frame, make=B)
    side, end = around(x0, y0, x1, y1)[:2]
    if not frame:
        gables(lay, x0, y0, x1, y1, H, R, "y", 4)
        for q in (0, 1):
            pier("stone", x0 + 1 + q * 54, y0 + 1, 10, H - 4, 6, green)
        tones = [(1, 1, 1), (1.12, .95, .8), (.66, .62, .56), (1.25, .72, .46), (.8, .88, .7), (1.05, 1.1, 1.0), (1.2, .62, .4)]
        with warp(hanging(1, y0 - 7, y1 + 7, H - 6, H + R + 3, 5)):
            for a, u, w in pitch(x0, y0, x1, y1, H + 3.6, R, "y", 8, 6):
                sheet("dark", a, u, w)
                tiles("ochre", a, u, w, 11, 6, 1.8, tones, askew=2, lift=1.9, sag=1.8)
            a, u, _ = pitch(x0, y0, x1, y1, H + 3.6, R, "y", 8, 6)[0]
            m = 6
            for i in range(m):
                B(a + u * i / m + UP * 2.8, a + u * (i + 1.02) / m + UP * 2.8, 2.9)
        opening(*side, 40, 58, 0, 34, "beam", "board", 2.6, 4, [(.62, .3, .2), (.74, .38, .24)])
        window(*side, 14, 28, 17, 33, "beam", (.95, .74, .25), (1, 1), 1.8)
        window(*end, 18, 38, 16, 34, "beam", (.4, .42, .52), (2, 1), 1.8)
        with at(40, 60):                      # chimney with a little roof
            drum("stone", 8, 7, H + 6, H + 44, 6, 9, 4, tints=green)
            for x in (-5, 5):
                for y in (-5, 5):
                    beam("bark", (x, y, H + 43), (x, y, H + 52), 1.3)
            for s in (-1, 1):
                planks("bark", (0, -10, H + 59), (0, 20, 0), (s * 11, 0, -8), 3, 1.5, [(1.3, .9, .7), (1, .8, .7)], .4, 1)
            smoke((0, 0, H + 54))
    # the shed for casks at the side in shade
    for x in (6, 50):
        B((x, y0 - 30, 0), (x, y0 - 30, 26), 2.7)
        B((x, y0 - 32, 25), (x, y0, 38), 2.2)
    B((0, y0 - 30, 27), (56, y0 - 30, 27), 2.6)
    if not frame:
        gold = [(.86, .84, .62), (.92, .72, .34), (.72, .7, .62), (.5, .24, .13), (.62, .32, .18), (1.0, .88, .5)]
        planks("board", (-2, y0 + 1, 42), (0, -37, -13.6), (60, 0, 0), 9, 1.8, gold, .8, 2.2, 1, vary=.3, warp=1.5)
        B((-3, y0 - 26, 35.4), (59, y0 - 26, 35.4), 1.8)
        lying_cask("bark", "iron", 19, y0 - 18, 10, 24, 1, 0, WOODS, "board")
        lying_cask("bark", "iron", 41, y0 - 18, 10, 24, 1, 0, WOODS, "board")
    # the arbour before the lit side
    xs, ys, T = (-66, -36, -8), (6, 40, 76), 36
    P_ = lambda a, b, q=3: tube("bark", (a, b), q, 9, "cut", .14)
    for x in xs:
        for y in ys:
            P_((x, y, 0), (x, y, T), 3.6)
            box("stone", (x - 5.4, y - 5.4, 0), (10.8, 0, 0), (0, 10.8, 0), (0, 0, 6), 1.5, .5, tint=rnd.choice(green))
    for x in xs:
        P_((x, ys[0] - 10, T + 1), (x, ys[-1] + 9, T + 1), 3.2)
    n = 5 if frame else 7
    for i in range(n):
        y = ys[0] - 6 + i * (ys[-1] - ys[0] + 12) / (n - 1)
        P_((xs[0] - 10, y, T + 6), (xs[-1] + 5, y, T + 6), 2.4)
    if frame:
        return
    greens = [(1, 1, 1), (.62, .78, .6), (1.3, 1.2, .8), (.82, 1, .7), (.5, .62, .5)]
    top = []
    for _ in range(520):
        x, y = r(xs[0] - 9, xs[-1] + 6), r(ys[0] - 9, ys[-1] + 9)
        if noise.noise((x * .055, y * .055, 3)) > .0:
            top.append((x, y, T + 7 + r(0, 5)))
    ivy(top, 5.4, greens)
    for a, b, m in (((xs[0] - 9, ys[0] - 8), (xs[0] - 9, ys[-1] + 8), 110), ((xs[0] - 8, ys[0] - 9), (xs[-1] + 4, ys[0] - 9), 80)):
        a, b = V((*a, T + 6)), V((*b, T + 6))
        pts = []
        for _ in range(m):
            t = rnd.random()
            pts.append(a.lerp(b, t) + V((r(-1, 2), r(-1, 2), 2 - abs(r(-1, 1)) * (5 + 9 * abs(math.sin(t * 9))))))
        ivy(pts, 5, greens)
    for x in xs:                              # stems climb the posts
        for y in ys:
            tube("bark", [V((x, y, z)) + polar(z * 14, 4.4) for z in range(0, 39, 3)], [2 - z * .07 for z in range(13)], 6, tint=(.6, .7, .6))
            ivy([V((x, y, 0)) + polar(r(150, 330), 5, r(12, T)) for _ in range(12)], 4.4, greens)
    for i in range(7):
        grapes(xs[0] - 10, ys[0] - 2 + i * 12.4, T + 1 - (i % 2) * 4, 1.5)
    for i in range(5):
        grapes(xs[0] + 5 + i * 13, ys[0] - 10, T + 1 - (i % 2) * 4, 1.5)
    for x, y in ((-52, 24), (-22, 22), (-50, 58), (-24, 56), (-38, 40)):
        with at(x, y, T + 8):
            for i in range(12):
                p = polar(i * 137.5, 4 * math.sqrt(i / 12))
                berry(p.x, p.y, 2 - i * .1, 2.3)
    flags("slab", ragged(xs[0], ys[0], 2, ys[-1], 8), xs[0], ys[0], -2, ys[-1], 9, [(.9, .88, .84), (.7, .68, .64), (1, .98, .92)], -.3, 0)
    # the tub, a ladder, baskets
    with at(-30, -30):
        staves("board", [(19, 0), (20.4, 10), (21, 21)], 24, [(.72, .5, .34), (.86, .62, .42), (.56, .38, .28)])
        for z in (4, 17):
            tube("iron", [polar(w * 12, 20.8, z) for w in range(31)], 1.6, 6, wobble=0)
        lathe("dark", [(19, 17), (.1, 18)], 20, vary=0)
        for i in range(130):
            q = 17.6 * math.sqrt((i + .5) / 130)
            p = polar(i * 137.5, q)
            berry(p.x, p.y, 19 + 6 * (1 - (q / 18) ** 2), 2.5)
        ivy([polar(r(0, 360), r(2, 15), 24 + r(0, 1.5)) for _ in range(11)], 5, greens)
    for y in (-38, -25):
        beam("beam", (-62, y, 0), (-47, y, 30), 1.6)
    for i in range(4):
        beam("beam", (-60 + i * 3.6, -39.6, 5 + i * 7), (-60 + i * 3.6, -23.4, 5 + i * 7), 1.3)
    basket("cut", "board", -2, -24, 8.4, 11)
    for i in range(26):
        p = polar(i * 137.5, 7 * math.sqrt(i / 26))
        berry(-2 + p.x, -24 + p.y, 11 + 3 * (1 - i / 26), 2.2)
    jar("clay", -64, -8, 7, 22)
    for x, y in ((-86, 30), (68, -16), (20, -46), (-60, 96), (-58, -50)):
        grass("grass", x, y, 9, 9)
