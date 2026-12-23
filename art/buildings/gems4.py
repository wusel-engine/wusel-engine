# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Mines for gems: larger than a mine for coal, since the stones are also cleaned and cut here; what comes out lies in a
truck and grows from the rock before the entrance."""
from four import *


def truck(wood, iron, x, y, z, turn, colors, size=1.0):
    """A small truck full of gems on four wheels, its long side along x."""
    with at(x, y, z, turn, size):
        for sx in (-6, 6):
            for sy in (-6, 6):
                wheel(iron, iron, (sx, sy, 3.4), (0, 1, 0), 3.4, 1.2, 4, 1.4)
        a = [V((-9, -6, 5)), V((9, -6, 5)), V((9, 6, 5)), V((-9, 6, 5))]
        b = [V((-11.5, -7.6, 14)), V((11.5, -7.6, 14)), V((11.5, 7.6, 14)), V((-11.5, 7.6, 14))]
        for i in range(4):
            j = (i + 1) % 4
            planks(wood, a[i], a[j] - a[i], b[i] - a[i], 3, 1.3, [(1, 1, 1), (.8, .74, .7), (1.15, 1.05, .95)], .4, .3, warp=.2)
            beam(iron, a[i], b[i], .9)
            beam(iron, b[i], b[j], .9)
        poly("dark", [p + UP * -1.5 for p in b])
        jewels(0, 0, 8.4, 5, 2.5, 34, colors, 13, (1.15, .75))


def rose(c, d, o, q, stone, tints, tint=(1, 1, 1)):
    """A round window of coloured glass in a wall: c its middle, d along the wall, o outwards."""
    c = V(c)
    pt = lambda w, s: c + (d * math.cos(math.radians(w)) + UP * math.sin(math.radians(w))) * s
    poly("dark", [pt(w, q) for w in range(0, 360, 20)])
    n = 8
    for i in range(n):
        w0, w1 = 360 * i / n + 3, 360 * (i + 1) / n - 3
        m = (w0 + w1) / 2
        piece("pane", [p + o * .5 for p in (pt(w0, q * .38), pt(w1, q * .38), pt(w1, q * .92), pt(m, q * .98), pt(w0, q * .92))], [(0, 1, 2, 3, 4)], tint=tints[i % len(tints)], vary=.25)
    piece("pane", [pt(w, q * .3) + o * .6 for w in range(0, 360, 40)], [tuple(range(9))], tint=TOPAZ, vary=0)
    m = 16
    for i in range(m):                        # stones round it
        a, b = pt(360 * i / m, q), pt(360 * (i + .94) / m, q)
        out = ((a + b) / 2 - c).normalized()
        box(stone, a - o * 1.5, o * 4.4, out * q * .34, b - a, .9, .3, tint=tint, vary=.25)


def stone_sign(c, q, color):
    """A cut stone as a sign in a gable that looks to the left."""
    c = V(c)
    pt = lambda w, s, x: c + V((-x, -s * math.cos(math.radians(w)), s * math.sin(math.radians(w))))
    poly("dark", [pt(w, q * 1.34, 0) for w in range(0, 360, 20)])
    for i in range(12):
        a, b = pt(i * 30, q * 1.12, -1), pt(i * 30 + 28, q * 1.12, -1)
        out = ((a + b) / 2 - c)
        out.x = 0
        box("stone", a, V((-3.6, 0, 0)), out.normalized() * q * .4, b - a, .8, .3, tint=(1.2, 1.15, 1.06))
    for i in range(8):                        # facets round a flat face
        w = 22.5 + 45 * i
        piece("gem", [pt(w, q * 1.04, .6), pt(w + 45, q * 1.04, .6), pt(w + 45, q * .55, 3.4), pt(w, q * .55, 3.4)], [(0, 1, 2, 3)], tint=tuple(v * (.42, .8, .55, 1.0)[i % 4] for v in color), vary=.1)
    piece("gem", [pt(22.5 + 45 * i, q * .55, 3.4) for i in range(8)], [tuple(range(8))], tint=tuple(min(1, v * .9 + .06) for v in color), vary=0)


def outcrop(mat, places, tints):
    """A rock that shows above the ground: (x, y, size)…"""
    for x, y, s in places:
        rock(mat, (x, y, s * .4), (s, s * .9, s * .85), .72, .45, tint=rnd.choice(tints))


def rails(wood, x0, x1, y0, y1, z=0, sleepers=6, stop=True):
    for y in (y0, y1):
        tube("iron", ((x0, y, z + 3), (x1, y, z + 3)), 1.4, 6, wobble=.02, tint=(.9, .95, 1.1))
    for i in range(sleepers):
        x = x0 + (x1 - x0) * (i + .5) / sleepers
        beam(wood, (x, y0 - 4, z + 1), (x + r(-1, 1), y1 + 4, z + 1), 2.2, 1.2)
    if stop:
        for y in (y0, y1):
            box(wood, (x1 - 5, y - 2.8, z), (6, 0, 0), (0, 5.6, 0), (0, 0, 8), .8, .3, tint=(.8, .6, .45))
        box(wood, (x1 - 6, y0 - 7, z + 7), (0, 0, 5.4), (7, 0, 0), (0, y1 - y0 + 14, 0), .9, .3, tint=(.85, .62, .45))


def roman4(frame):
    """A house of rough stone over the adit: a gable with a round window of coloured glass, an arch from which rails lead
    out, behind it the tower with the wheel that lifts the stones, at its side the bench of the cutter under boards."""
    x0, y0, x1, y1, H, R = 0, -38, 58, 34, 42, 27
    B = lambda a, b, q=2.5: beam("beam", a, b, q, tint=(.72, .74, .78))
    green = [(1, 1, 1), (.86, .96, .82), (1.12, 1.1, .96), (.78, .8, .78), (1.02, 1.08, .9)]
    lay = lambda a, b, z0, z1, s: ashlar("stone", a, b, z0, z1, 7.4, 11, 4.6, s, green, bevel=1.2)
    mid = -2
    adit = (y1 - mid - 17, y1 - mid + 17)
    walls(lay, x0, y0, x1, y1, 0, 14 if frame else H, {0: hole((*adit, 0, 39)), 1: hole((18, 38, 14, 30))}, inside=6)
    timbers("beam", x0, y0, x1, y1, H, R, "y", 2.7, 7, 7, frame, make=B)
    side, end = around(x0, y0, x1, y1)[:2]
    d, o = face(*side)
    # the gable over the adit stands before the wall
    g0, g1, G, K = mid - 26, mid + 26, 50, 28
    px = x0 - 8
    if frame:
        for y in (g0, g1):
            B((px, y, 0), (px, y, G))
        B((px, g0, G), (px, g1, G))
        for y in (g0 - 4, g1 + 4):
            B((px, y, G - 4), (px, mid, G + K + 1))
        B((px - 4, mid, G + K), (x1 / 2, mid, G + K))
    else:
        lay((px, g1), (px, g0), 0, G, hole((9, 43, 0, 39)))
        lay((px, g0), (x0 + 3, g0), 0, G, None)
        for i in range(4):
            w = 26 * (1 - (i + .5) / 4)
            if w > 3:
                lay((px, mid + w), (px, mid - w), G + K * i / 4, G + K * (i + 1) / 4, None)
        poly("dark", [(px + 4, mid + 17, 0), (px + 4, mid - 17, 0), (px + 4, mid - 17, 40), (px + 4, mid + 17, 40)])
        n = 11                                # arch of large stones
        for i in range(n):
            w = 180 * (i + .5) / n
            u = V((0, -math.cos(math.radians(w)), math.sin(math.radians(w))))
            t = V((0, math.sin(math.radians(w)), math.cos(math.radians(w))))
            box("stone", V((px - 3, mid, 22)) + u * 16.6 - t * 3.6 * (1.16), V((7, 0, 0)), u * (10 if i == n // 2 else 8), t * 7.8 * 1.16, 1.2, .5, tint=rnd.choice([(1.25, 1.2, 1.1), (1.05, 1.0, .95)]))
        for s in (-1, 1):
            for i in range(3):
                box("stone", (px - 3, mid + s * 20.6 - 4.2, i * 7.2), (8, 0, 0), (0, 8.4, 0), (0, 0, 6.8), 1.2, .5, tint=rnd.choice([(1.25, 1.2, 1.1), (1.05, 1.0, .95)]))
        stone_sign((px - 4.6, mid, G + 8), 8, RUBY)
    tones = [(.86, .92, .74), (.98, .92, .72), (.66, .7, .6), (1.1, 1, .8), (.76, .74, .6), (.92, .74, .5), (.56, .6, .54)]
    if not frame:
        gables(lay, x0, y0, x1, y1, H, R, "y", 4)
        for a, u, w in pitch(x0, y0, x1, y1, H + 3.6, R, "y", 8, 6):
            sheet("dark", a, u, w)
            tiles("ochre", a, u, w, 10, 6, 1.8, tones, askew=1.8, lift=1.8, sag=1.6)
        a, u, _ = pitch(x0, y0, x1, y1, H + 3.6, R, "y", 8, 6)[0]
        B(a - V((0, 3, -2.8)), a + u + V((0, 3, 2.8)), 2.8)
        k = K / 26
        for s in (-1, 1):                     # roof of the gable
            a, u, w = V((px - 7, mid, G + K + 5)), V((x1 / 2 - px + 6, 0, 0)), V((0, s * 33, -33 * k))
            sheet("dark", a, u, w)
            tiles("ochre", a, u, w, 6, 5, 1.8, tones, askew=1.6, lift=1.8)
            B(a + V((1, 0, 0)) - UP * 2, a + w + V((1, 0, 0)) - UP * 2, 2.4)
        B((px - 9, mid, G + K + 6), (x1 / 2, mid, G + K + 6), 2.6)
        window(*end, 18, 38, 14, 30, "beam", (.95, .74, .3), (2, 1), 1.7)
    # the tower with the wheel
    a0, b0, a1, b1, T, U = 34, 32, 74, 72, 62, 102
    walls(lay, a0, b0, a1, b1, 0, 12 if frame else T, inside=4)
    for x in (a0 + 1, a1 - 1):
        for y in (b0 + 1, b1 - 1):
            B((x, y, 0 if frame else T - 2), (x, y, U), 2.9)
    for z in (T + 1, U):
        for a, b in around(a0 + 1, b0 + 1, a1 - 1, b1 - 1):
            B((*a, z), (*b, z), 2.6)
    c = V((a0 - 5, (b0 + b1) / 2, T + 19))
    reds = [(1, 1, 1), (1.14, .95, .85), (.7, .62, .6), (.88, .8, .74), (.8, .9, .7)]
    if not frame:
        core("dark", a0 + 14, b0 + 6, a1 - 4, b1 - 4, T, U)
        wheel("bark", "iron", c, (1, 0, 0), 18, 4, 6, 4, (1.3, 1.2, 1.1), "beam")
        B(c - V((5, 0, 0)), c + V((24, 0, 0)), 2.4)
        for y in (-9, 9):                     # what carries its axle
            B((c.x + 4, c.y + y, T - 14), (c.x + 4, c.y + y * .2, c.z + 3), 2.2)
        for y in (18, -18):
            tube("rope", (c + V((0, y, 0)), c + V((0, y, -34))), 1.2, 5)
        hip("tile", a0, b0, a1, b1, U - 2, U + 24, 21, 5, 5, 8.4, reds, 1.8, .28, "tile")
        rock("iron", ((a0 + a1) / 2, (b0 + b1) / 2, U + 31), (3, 3, 4), 1, 0)
    else:
        for x in (a0 - 6, a1 + 6):
            for y in (b0 - 6, b1 + 6):
                B((x, y, U - 2), ((a0 + a1) / 2, (b0 + b1) / 2, U + 28), 2.2)
    # the bench of the cutter at the side
    for x in (8, 50):
        B((x, y0 - 28, 0), (x, y0 - 28, 24), 2.5)
        B((x, y0 - 30, 23), (x, y0, 34), 2)
    B((2, y0 - 28, 25), (56, y0 - 28, 25), 2.4)
    if not frame:
        gold = [(.8, .76, .56), (.86, .66, .34), (.66, .64, .56), (.5, .26, .15), (.62, .34, .2), (.92, .8, .5)]
        planks("board", (1, y0 + 1, 38), (0, -34, -12), (56, 0, 0), 9, 1.7, gold, .8, 2, 1, vary=.3, warp=1.4)
        B((0, y0 - 24, 31.4), (58, y0 - 24, 31.4), 1.7)
        planks("board", (12, y0 - 24, 13), (32, 0, 0), (0, 10, 0), 2, 1.8, [(.7, .5, .34)], .4, .3)
        for x in (14, 42):
            B((x, y0 - 19, 0), (x, y0 - 19, 13), 2)
        jewels(22, y0 - 19, 5, 3, 2.4, 14, [RUBY, EMERALD, SAPPHIRE], 14.6)
        wheel("stone", "iron", (39, y0 - 24, 19), (0, 1, 0), 7, 4.4, 0, 3.4, (1.1, 1.05, 1))
    # rails, truck, rock with crystals
    rails("bark", 4, -46, mid - 6.5, mid + 6.5, 0, 6)
    outcrop("stone", ((-10, 48, 14), (4, 58, 17), (-24, 44, 9), (14, 50, 12), (-14, 62, 11), (-30, 56, 7)), [(.8, .78, .74), (.95, .92, .86), (.66, .64, .6)])
    if frame:
        return
    deep = [mix(c, (.02, .02, .03), .34) for c in (RUBY, EMERALD, SAPPHIRE)]
    truck("board", "iron", -28, mid, 3, 0, deep, 1.4)
    cobbles(["stone"], lambda x, y: ((x + 20) / 30) ** 2 + ((y - mid) / 21) ** 2 < 1, -54, -28, 8, 24, 4, [(.7, .66, .6), (.55, .5, .46), (.9, .86, .78)], 0)
    druse(-14, 48, 6, 22, [deep[2], deep[0], deep[2]], 9, .3, .8, (-.3, -.1))
    druse(-27, 44, 4, 13, [deep[0]], 5, .3, .8, (-.4, -.1))
    for x, y in ((-34, 34), (66, -44), (24, -76), (-52, 20), (-20, 60)):
        grass("grass", x, y, 9, 9)


def viking4(frame):
    """A house of the mountain on a mound of boulders: a steep roof of stone scales over a skirt of a second one, beams
    that cross like horns, posts beside the shaft; a geode as high as a man lies open at its corner."""
    AT.append(AT[-1] @ Matrix.Scale(1.2, 4))
    geode_house(frame)
    AT.pop()


def geode_house(frame):
    x0, y0, x1, y1, F, H, R = 0, -30, 56, 30, 12, 68, 34
    B = lambda a, b, q=2.7, **k: beam("pale", a, b, q, **k)
    mound = []
    for i in range(30):                       # the mound
        w = i * 360 / 30
        p = V((28, 0, 0)) + V((37 * math.cos(math.radians(w)), 40 * math.sin(math.radians(w)), 0))
        if p.x < 2 and abs(p.y) < 17:
            continue
        mound.append((p.x, p.y, r(7, 11)))
    outcrop("stone", mound, GREYS)
    # posts and walls
    for x, y in ((x0, y0), (x1, y0), (x0, y1), (x1, y1), (x0, -15), (x0, 15)):
        tube("umber", ((x, y, 2), (x, y, 46)), 3.8, 10, "cut")
    for a, b in around(x0, y0, x1, y1):
        B((*a, 40), (*b, 40), 2.8)
    if not frame:
        core("dark", x0 + 12, y0 + 3, x1 - 3, y1 - 3, 0, H)
        for i, (a, b) in enumerate(around(x0, y0, x1, y1)):
            d, o = face(a, b)
            L = (V((*b, 0)) - V((*a, 0))).length
            for q0, q1 in ((0, 14), (L - 14, L)) if i == 0 else ((0, L),):
                planks("umber", V((*a, 6)) + d * q0, UP * 36, d * (q1 - q0), round((q1 - q0) / 6), 1.8, DARK, .6, .8, warp=.8)
        poly("dark", [(x0 + 6, 15, 0), (x0 + 6, -15, 0), (x0 + 6, -15, 42), (x0 + 6, 15, 42)])
        for s in (-1, 1):                     # carved posts beside the shaft
            tube("pale", ((x0 - 5, s * 15, 0), (x0 - 5, s * 15, 34), (x0 - 7, s * 14, 45), (x0 - 13, s * 13, 49)), [3.6, 3.6, 4.4, 2.6], 9, "cut", .12)
            for z in (12, 24):
                tube("steel", [V((x0 - 5, s * 15, z)) + polar(w * 40, 4.4) for w in range(10)], 1.4, 6, wobble=0)
        B((x0 - 6, -19, 40), (x0 - 6, 19, 40), 2.8)
    # the skirt of the lower roof
    e = 12
    for i, (a, b) in enumerate(around(x0, y0, x1, y1)):
        d, o = face(a, b)
        p, q = V((*a, 0)), V((*b, 0))
        L = (q - p).length
        for t in (0, 1) if not frame else (0, .33, .66, 1):
            s = -d if t == 0 else d if t == 1 else V((0, 0, 0))
            B(p + d * L * t + (o + s) * e + UP * 37, p + d * L * t + UP * 55, 2.3)
        if frame:
            B(p + (o - d) * e + UP * 37, q + (o + d) * e + UP * 37, 2.2)
            continue
        for k in range(3):                    # rows of scales that follow the corners
            t0, t1 = k / 3, (k + 1.3) / 3
            f = lambda s, t: (p + (o - d) * e * (1 - t)).lerp(q + (o + d) * e * (1 - t), s) + UP * (39 + 17 * t)
            m = max(2, round((L + 2 * e * (1 - t0)) / 6.4))
            piece("dark", [f(0, t0) - UP, f(1, t0) - UP, f(1, 1) - UP, f(0, 1) - UP], [(0, 1, 2, 3)], vary=0)
            for j in range(m):
                a_, b_ = f((j + .04) / m, t0), f((j + .96) / m, t0)
                w = f((j + .5) / m, min(t1, 1)) - (a_ + b_) / 2
                n = d.cross(w).normalized()
                n = n if n.z > 0 else -n
                box("scale", a_ + n * (2.2 + r(0, .7)) - w * r(0, .16), b_ - a_, n * 1.8, w * 1.1 - n * 1.8, .8, .5, tint=rnd.choice([(.84, .93, 1.16), (.64, .7, .92), (1.05, 1.15, 1.4), (.78, .84, 1.0)]), vary=.28)
    # the upper house
    a0, b0, a1, b1 = x0 + 5, y0 + 5, x1 - 5, y1 - 5
    for x, y in ((a0, b0), (a1, b0), (a0, b1), (a1, b1)):
        B((x, y, 44), (x, y, H), 2.6)
    if not frame:
        for a, b in around(a0, b0, a1, b1)[:2]:
            L = (V((*b, 0)) - V((*a, 0))).length
            planks("umber", V((*a, 50)), UP * (H - 50), V((*b, 0)) - V((*a, 0)), round(L / 6), 1.8, DARK, .6, .5, warp=.6)
            for t in (.3, .7):
                window(a, b, L * t - 5, L * t + 5, 57, 66, "pale", (.95, .7, .3), (1, 0), 1.3, out=2.4)
        m = (a0 + a1) / 2
        for i in range(6):
            q = (a1 - a0) / 2 * (1 - (i + .4) / 6.6)
            tube("umber", ((m - q, b0, H + 3 + i * 5.6), (m + q, b0, H + 3 + i * 5.6)), 3.1, 8, "cut", .06, tint=rnd.choice(DARK))
        g = V((m, b0 - 5, H + 13))            # a great stone in the gable
        tube("steel", [g + V((6.4 * math.cos(w * .5236), 0, 6.4 * math.sin(w * .5236))) for w in range(13)], 1.6, 6, wobble=0, tint=(1.2, 1.2, 1.2))
        rock("gem", g, (5, 3, 5), .8, .1, None, 1, tint=AMETHYST, smooth=False)
    viking_roof(a0, b0, a1, b1, H, R, "shingle", WOODS, 11, 7, 9, 10, frame, 10, curve=1.2, sag=2)
    # a geode, open towards the light
    gx, gy = -14, -34
    if frame:
        outcrop("stone", ((gx, gy, 15), (gx + 12, gy - 6, 9)), GREYS)
        return
    u = V((-.7, -.35, .62)).normalized()
    v = u.cross(UP).normalized()
    w_ = v.cross(u)
    c = V((gx, gy, 13))
    for ring_, (deep, wide) in enumerate(((0, 20), (-7, 18.6), (-13, 13))):
        n = 14 - ring_ * 3
        for i in range(n):
            a = 2 * math.pi * (i + .5 * ring_) / n
            rock("stone", c + u * deep + (v * math.cos(a) + w_ * math.sin(a)) * wide * .84, (6.2, 5.6, 5.6), .7, .4, tint=rnd.choice(GREYS))
    piece("dark", [c - u * 9 + (v * math.cos(i * .5236) + w_ * math.sin(i * .5236)) * 15 for i in range(12)], [tuple(range(12))], vary=0)
    for i in range(44):
        a, q = i * 2.399, math.sqrt((i + .5) / 44)
        out = v * math.cos(a) + w_ * math.sin(a)
        p = c + out * q * 13.4 - u * 8 * (1 - q * q)
        crystal(p, u - out * q * .55 + V((r(-.35, .35), r(-.35, .35), r(-.2, .4))), r(1.9, 3.2), r(7, 17) * (1.1 - .3 * q), rnd.choice([(.24, .04, .42), (.36, .08, .6), (.5, .16, .78), (.16, .03, .32)]))
    outcrop("stone", ((gx + 17, gy - 8, 9), (gx - 16, gy + 10, 7), (gx + 4, gy - 16, 7)), GREYS)
    # rails, truck, basket
    rails("umber", 4, -42, -6.5, 6.5, 0, 5, False)
    deep = [mix(c, (.02, .02, .03), .36) for c in (AMETHYST, SAPPHIRE, AMETHYST, RUBY)]
    truck("umber", "steel", -29, 0, 3, 0, deep, 1.25)
    blooms = [(1.0, .2, .24), (.95, .1, .12), (1.1, .5, .4)]
    m = (a0 + a1) / 2
    ivy([(m + s * (4 + 29 * t), b1 + 7 - abs(rnd.gauss(0, 13)), H + R + 9 - (R + 8) * t + 3 * math.sin(t * 3)) for s in (-1, 1) for t in (r(0, 1) for _ in range(64))], 4.2, None, blooms, .14)
    ivy([(x1 - r(-6, 34), y0 - 9 - r(0, 5), 44 - abs(rnd.gauss(0, 12))) for _ in range(60)], 4.2, None, blooms, .14)
    boulders("stone", ((-22, 46, 8), (-10, 54, 6), (-34, 40, 5), (66, -40, 8), (54, -48, 6), (74, -28, 6)), None, [(1, .3, .7), (1.1, 1.1, 1.1), (1, .2, .5)])
    cask("umber", "steel", -14, 27, 7, 17)
    basket("cut", "umber", -28, 28, 7.6, 10)
    with at(-28, 28):
        jewels(0, 0, 5.6, 4, 2.4, 20, deep, 9)
    for x, y in ((-44, 40), (54, -52), (-46, -30), (78, 24), (-50, 14), (10, -58)):
        grass("grass", x, y, 12, 11, 4)


def mayan4(frame):
    """A shrine in two steps over the shaft: one enters through the open mouth of a stone face with rubies for eyes, over
    its tongue the baskets come out; on top the wheel that lifts them; crystals of jade colour in the rock beside it."""
    AT.append(AT[-1] @ Matrix.Scale(1.16, 4))
    shrine(frame)
    AT.pop()


def shrine(frame):
    B = lambda a, b, q=2.6, **k: tube("wood", (a, b), q, 8, "clay", .08, **k)
    x0, y0, x1, y1, H = 0, -42, 78, 42, 38
    mayan_block(frame, x0, y0, x1, y1, H, {0: hole((26, 58, 0, 30)), -1: [(22, 62)]}, "fret", floor="stone")
    X0, Y0, X1, Y1, T = 18, -28, 70, 28, 66
    mayan_block(frame, X0, Y0, X1, Y1, T, {0: hole((20, 36, 46, 53))}, "fret", 0, H if frame else H - 2, floor="stone")
    if not frame:
        talud(x0, y0, x1, y1, 0, 14, 5, {0: hole((12, 72, 0, 40))})
        for x, y in ((X0 + 1, Y0 + 1), (X1 - 1, Y0 + 1), (X0 + 1, Y1 - 1)):
            cube(x, y, T + 1, 10, 10)
        cube(x1 - 1, y0 + 1, H + 1, 11, 11)
    # the face
    fx = x0 - 16
    if frame:
        for y in (-25, 25):
            B((fx, y, 0), (fx, y, 38))
            B((fx, y, 38), (x0, y, 38), 2.3)
        B((fx, -27, 38), (fx, 27, 38))
    else:
        poly("dark", [(fx + 8, 16, 0), (fx + 8, -16, 0), (fx + 8, -16, 31), (fx + 8, 16, 31)])
        for s in (-1, 1):                     # cheeks in blocks, each a little further out
            for i, (z0, z1, wide, out) in enumerate(((0, 9, 14, 3), (9.4, 18, 12, 1), (18.4, 27, 13, 0))):
                a = min(s * 14, s * (14 + wide))
                box("stone", (fx - out, a, z0), (18 + out, 0, 0), (0, wide, 0), (0, 0, z1 - z0), 2.4, .6, tint=rnd.choice(TAN), vary=.2)
            box("rosy", (fx - 5, min(s * 13, s * 21), 0), (9, 0, 0), (0, 8, 0), (0, 0, 6), 2, .5, tint=(1.1, 1.05, 1))
            for z in (4.4, 13, 22):           # carved spirals
                tube("rust", [V((fx - 3.6 + (z > 9) * 2.6 + (z > 18) * 1, s * 21, z)) + V((0, 3.4 * (1 - k / 14) * math.cos(k * .8), 3.4 * (1 - k / 14) * math.sin(k * .8))) for k in range(12)], .9, 5, wobble=0)
        box("rosy", (fx - 4, -29, 27), (22, 0, 0), (0, 58, 0), (0, 0, 7), 2, .6, tint=(1.12, 1.08, 1.02))
        for i in range(6):                    # upper teeth
            y = -12.5 + i * 5
            s = 1.5 if i in (0, 5) else 1
            piece("rosy", [(fx - 3, y - 2.2, 27.4), (fx - 3, y + 2.2, 27.4), (fx + 1, y + 2.2, 27.4), (fx + 1, y - 2.2, 27.4), (fx - 2, y, 27.4 - 7 * s)], [(1, 0, 4), (0, 3, 4), (3, 2, 4), (2, 1, 4)], tint=(1.5, 1.5, 1.4), vary=.1)
        for i in range(5):                    # lower teeth beside the tongue
            if i in (1, 2, 3):
                continue
            rock("rosy", (fx - 3, -13 + i * 6.5, 4), (2.6, 2.6, 5), .5, .15, tint=(1.4, 1.4, 1.35))
        box("stone", (fx - 1, -24, 34), (18, 0, 0), (0, 48, 0), (0, 0, 14), 2.6, .7, tint=(1.05, 1.03, .98))
        for s in (-1, 1):                     # eyes
            c = V((fx - 1.6, s * 13, 41))
            tube("brass", [c + V((0, 5.6 * math.cos(w * .5236), 5 * math.sin(w * .5236))) for w in range(13)], 1.7, 6, wobble=0)
            poly("dark", [c + V((-.1, 5 * math.cos(w * .5236), -4.6 * math.sin(w * .5236))) for w in range(12)])
            rock("gem", c - V((1, 0, 0)), (2.4, 3.5, 3.4), .85, .1, None, 1, tint=(.9, .04, .1), smooth=False)
            box("rust", (fx - 4, s * 13 - 8, 46.6), (4, 0, 0), (0, 16, 0), (0, s * 0, 3), .8, .3)
        rock("stone", (fx - 4, 0, 38), (5, 4.6, 5.4), .74, .2, tint=(1.15, 1.1, 1.05))       # nose
        for i in range(7):                    # a crown of coloured plates
            y = -21 + i * 7
            box(("jade", "paint", "brass")[i % 3], (fx - 1 + (i % 2), y - 3, 48), (5, 0, 0), (0, 6.2, 0), (0, 0, 7 + 3.4 * (1 - abs(i - 3) / 3)), 1.2, .4, tint=(.72, .7, .66))
        for i in range(6):                    # the tongue
            box("paint", (fx - 28 + i * 7, -8, 0), (0, 0, 2 + i * .8), (0, 16, 0), (6.7, 0, 0), .9, .3, tint=(.44, .4, .38), vary=.3)
        # window in the upper step and pillars
        poly("dark", [(X0 - .4, 8, 45), (X0 - .4, -8, 45), (X0 - .4, -8, 53), (X0 - .4, 8, 53)])
        for y in (-3, 3):
            box("rosy", (X0 - 2, y - 1.4, 45), (3, 0, 0), (0, 2.8, 0), (0, 0, 8), .6, .2)
    # the wheel on top
    c = V((44, 0, T + 27))
    for y in (-10, 10):
        B((c.x - 19, y, T + 1), (c.x, y, c.z + 2), 2.7, tint=(1.4, 1.2, 1.1))
        B((c.x + 19, y, T + 1), (c.x, y, c.z + 2), 2.7, tint=(1.4, 1.2, 1.1))
    B((c.x, -17, c.z), (c.x, 17, c.z), 3, tint=(1.5, 1.25, 1.1))
    if not frame:
        for y in (-14, 14):
            tube("steel", ((c.x, y - 1.6, c.z), (c.x, y + 1.6, c.z)), 4.2, 10, wobble=0)
        wheel("wood", "steel", c, (0, 1, 0), 22, 5, 8, 5.4, (1.2, 1.2, 1.2), "wood")
        glyphs((X0 - 1, 24, H + 7), V((0, -1, 0)), V((-1, 0, 0)), 14, 8, 4)
        glyphs((X0 - 1, -10, H + 7), V((0, -1, 0)), V((-1, 0, 0)), 14, 8, 4)
        glyphs((x0 + 14, y0 - 1, 15), V((1, 0, 0)), V((0, -1, 0)), 52, 8.6, 4.2)
        for w in range(0, 360, 45):
            rock("brass", c + V((19 * math.cos(math.radians(w + 20)), -3.4, 19 * math.sin(math.radians(w + 20)))), (2, 1.2, 2), 1, 0)
        tube("rope", (c + V((-21, 0, 0)), (c.x - 23, 0, T + 2)), 1, 5)
        for x, y in ((x0 + 5, y0 + 5), (x0 + 5, y1 - 5)):    # bowls on the corners
            with at(x, y, H + 7):
                lathe("rosy", [(4, 0), (4.4, 2), (7, 5), (7.4, 8), (5.6, 8), (5, 6), (.1, 5.6)], 16, vary=.1, tint=(1.1, 1.05, 1))
                jewels(0, 0, 4.6, 3, 2.2, 12, [EMERALD, (.1, .8, .5), TOPAZ], 6)
    # the rock and what stands before the mouth
    outcrop("rosy", ((4, -52, 13), (20, -54, 11), (-10, -46, 9), (34, -52, 8), (-4, -60, 7)), TAN)
    if frame:
        return
    jade = [(.04, .46, .2), (.03, .36, .2), (.06, .52, .36)]
    druse(2, -52, 8, 25, jade, 8, .3, .85, (-.25, -.3))
    druse(-12, -44, 5, 13, jade, 3, .3, .8, (-.3, -.1))
    for x, y, q, cs in ((-32, 26, 9, [(.6, .04, .08), (.7, .44, .06), (.5, .03, .06)]), (-20, 38, 8, [*jade, (.07, .2, .65)])):
        basket("clay", "clay", x, y, q, 10)
        with at(x, y):
            jewels(0, 0, q * .74, 4, 2.6, 20, cs, 9)
    jar("clay", -6, 40, 6.4, 19, band="jade")
    for x, y in ((-48, 10), (-38, -26), (84, -34), (20, -72), (-24, 54), (-30, -48)):
        grass("grass", x, y, 11, 11, 4)


def trojan4(frame):
    """A vault like the treasuries of old kings: a way between walls of great stones, a door under a triangle of mosaic
    between two columns, behind it the round vault with moss and flowers and a windlass over its eye."""
    AT.append(AT[-1] @ Matrix.Scale(1.22, 4))
    vault(frame)
    AT.pop()


def vault(frame):
    q, cx, dome = 41, 40, 54
    blues = COOL + [(.8, .76, .72)]
    tiled = [(1, 1, 1), (.72, .66, .6), (1.16, 1.06, .94), (.9, .92, .76), (.58, .5, .46), (1.08, .86, .76)]
    big = lambda m, a, b, z0, z1, s=None: ashlar(m, a, b, z0, z1, 8.4, 14, 6, s, blues, bevel=1.5)
    # the vault
    with at(cx, 0):
        if frame:
            drum("rose", q, q, 0, 10, 8, 12, 6, lambda w, z: abs(w - 180) < 24, blues)
            for w in range(0, 360, 45):
                if w == 180:
                    continue
                bent("wood", polar(w, q - 3, 6), polar(w, q * .8, dome * .62), polar(w, 9, dome + 2), 2.4, 9, caps="cut")
            for t in (.35, .7):
                tube("wood", [polar(w * 10, (q - 3) * math.cos(t * 1.35), dome * math.sin(t * 1.35)) for w in range(37)], 2, 7)
        else:
            f = lambda t: ((q + 2) * math.cos(t * 1.36) ** .9, dome * math.sin(t * 1.36))
            lathe("dark", [(f(t / 10)[0] - 2, f(t / 10)[1] - 1) for t in range(11)], 32, vary=0)
            rows = 11
            for k in range(rows):             # rings of stones up to the eye
                (r0, z0), (r1, z1) = f(k / rows), f((k + 1) / rows)
                n = max(9, round(2 * math.pi * r0 / 12))
                for i in range(n):
                    w0, w1 = 360 * (i + .5 * (k % 2)) / n, 360 * (i + .95 + .5 * (k % 2)) / n
                    a, b = polar(w0, r0, z0), polar(w1, r0, z0)
                    c, d = polar(w1, r1 + .8, z1), polar(w0, r1 + .8, z1)
                    o = (b - a).cross(d - a).normalized()
                    o = o if o.dot(polar((w0 + w1) / 2) + UP * .4) > 0 else -o
                    j = r(1.4, 3)
                    m = (a + b + c + d) / 4
                    top = [p.lerp(m, .13) + o * j for p in (a, b, c, d)]
                    piece(rnd.choice(("blue", "blue", "blue", "flag", "rose")), top + [a, b, c, d], [(0, 1, 2, 3), (0, 4, 5, 1), (1, 5, 6, 2), (2, 6, 7, 3), (3, 7, 4, 0)], tint=rnd.choice(blues), vary=.28)
            drum("cream", 13, 12, dome - 4, dome + 3, 7, 9, 6, None, [(1, .98, .94), (.86, .84, .82)])
            lathe("dark", [(8, dome + 2), (.1, dome + 2)], 14, vary=0)
            blooms = [(1.1, .3, .45), (.9, .15, .2), (1.1, .6, .7)]
            pts = []
            for _ in range(300):              # moss and flowers
                w, t = r(190, 330), r(.1, .92)
                if noise.noise((w * .05, t * 4, 1)) > .08:
                    a = f(t)
                    pts.append(polar(w, a[0] + 3, a[1] + 2))
            ivy(pts, 4, None, blooms, .14)
        # the windlass
        for s in (-1, 1):
            for e in (-1, 1):
                tube("wood", ((e * 9, s * 11, dome - 2), (0, s * 10, dome + 22)), 2.3, 8, "cut")
        tube("wood", ((0, -16, dome + 20), (0, 16, dome + 20)), 3, 9, "cut")
        for x in (-12, 12):                   # a roof over it
            for y in (-13, 13):
                tube("wood", ((x, y, dome - 4), (x, y, dome + 34)), 2.4, 8, "cut")
            tube("wood", ((x, -19, dome + 34), (x, 19, dome + 34)), 2.2, 8, "cut")
        if not frame:
            hip("orange", -13, -15, 13, 15, dome + 33, dome + 52, 14, 5, 5, 7.6, tiled, 1.8, .28, "orange")
            jar("pot", 0, 0, 3.6, 8, dome + 51, band="brass")
        if not frame:
            tube("rope", ((0, -4, dome + 20), (0, 4, dome + 20)), 4.6, 9)
            wheel("wood", "steel", (0, -16, dome + 20), (0, 1, 0), 9, 2.4, 5, 2.4, (1.1, 1, .9))
            tube("rope", ((-4, 0, dome + 20), (-4, 0, dome + 2)), .9, 5)
    # the front
    W, F = 34, 70
    fx = -6
    if frame:
        big("flag", (fx, W), (fx, -W), 0, 12, hole((18, 50, 0, 40)))
        for y in (-W + 2, -14, 14, W - 2):
            beam("wood", (fx, y, 0), (fx, y, F), 2.6)
        beam("wood", (fx, -W, F), (fx, W, F), 2.6)
        beam("wood", (fx, -W, 38), (fx, W, 38), 2.4)
    else:
        big("flag", (fx, W), (fx, -W), 0, F, lambda a, z: 18 < a < 50 and z < 44 or z >= 44 and abs(a - 34) < 14 * (1 - (z - 49) / 19))
        big("flag", (fx, -W), (fx + 15, -W), 0, F)
        big("rose", (fx + 15, W), (fx, W), 0, F)
        big("rose", (fx + 15, -W), (fx + 15, W), 30, F)
        poly("dark", [(fx + 4, 16, 0), (fx + 4, -16, 0), (fx + 4, -16, 44), (fx + 4, 16, 44)])
        box("cream", (fx - 5, -23, 42), (13, 0, 0), (0, 46, 0), (0, 0, 7), 1.6, .5, tint=(.86, .83, .78))
        # the triangle of mosaic
        A = [V((fx - 1, 16, 49)), V((fx - 1, -16, 49)), V((fx - 1, 0, 68))]
        poly("dark", A)
        m = 5
        for i in range(m):
            for j in range(2 * (m - i) - 1):
                u, v = (A[1] - A[0]) / m, (A[2] - A[0]) / m
                p = A[0] + v * i + u * (j // 2)
                t = [p, p + u, p + v] if j % 2 == 0 else [p + u, p + u + v, p + v]
                g = sum(t, V((0, 0, 0))) / 3
                piece("pane", [g + (x - g) * .84 - V((.8, 0, 0)) for x in t], [(0, 1, 2)], tint=mix((RUBY, SAPPHIRE, EMERALD, TOPAZ, SAPPHIRE)[(i + j) % 5], (.1, .1, .1), .15), vary=.25)
        for i in range(3):
            beam("brass", A[i] - V((1, 0, 0)), A[(i + 1) % 3] - V((1, 0, 0)), 1.5)
        for i in range(9):                    # cornice
            box("blue", (fx - 4, -W - 3 + i * 8, F), (22, 0, 0), (0, 7.6, 0), (0, 0, 6), 1.4, .5, tint=rnd.choice(COOL))
        a, u, w = V((fx + 30, -W - 5, F + 24)), V((0, 2 * W + 10, 0)), V((-42, 0, -19))      # tiles over the front
        sheet("dark", a, u, w)
        tiles("orange", a, u, w, 9, 6, 1.8, tiled, curve=1.6, sag=1.6, askew=2.8, lift=2.3)
        n = normal(u, w)
        for t in (0, 1):
            for i in range(6):
                box("cream", a + u * t - V((0, 5 if t else 1, 0)) + w * (i + .04) / 6 + n * 2.2, V((0, 6, 0)), n * 3.4, w * .92 / 6, 1, .4, tint=rnd.choice([(.86, .83, .78), (.72, .7, .66), (.95, .92, .86)]))
        poly("flag", [(fx + 30, -W, F), (fx - 4, -W, F + 4), (fx + 30, -W, F + 22)])
    for s in (-1, 1):                         # columns
        with at(fx - 7, s * 21):
            box("blue", (-6.4, -6.4, 0), (12.8, 0, 0), (0, 12.8, 0), (0, 0, 6), 1.3, .4, tint=rnd.choice(COOL))
            if frame:
                continue
            n = 12
            lathe("cream", [(5.4, 6), (5.8, 7.4), (4.8, 9), (4.8, 24), (4.6, 36)], n * 3, lambda w, i: -.6 * (abs(math.sin(w * n / 2)) < .5) if i > 1 else 0, tint=(.92, .9, .88), smooth=False)
            for z in (9.4, 35):
                lathe("brass", [(5, z), (6.6, z + 1.2), (6.6, z + 2.6), (5, z + 3.4)], 18, vary=0)
            box("cream", (-7, -7, 38), (14, 0, 0), (0, 14, 0), (0, 0, 4), .9, .3, tint=(.86, .83, .78))
    # walls beside the way
    for s in (-1, 1):
        for i, (a, z) in enumerate(((-24, 24), (-40, 15))):
            if frame and i:
                continue
            b = -12 if i == 0 else -24
            z = 8 if frame else z
            if s > 0:
                big("blue", (b, 29), (a, 29), 0, z)
                big("blue", (a, 29), (a, 22), 0, z)
            big("blue", (a, s * 22 if s < 0 else 22), (b, s * 22 if s < 0 else 22), 0, z)
            if s < 0:
                big("blue", (a, -22), (a, -29), 0, z)
                big("blue", (a, -29), (b, -29), 0, z)
            if not frame:
                for k in range(2):
                    box("flag", (a - 1 + k * 8, s * 25.5 - 5.4, z), (7.6, 0, 0), (0, 10.8, 0), (0, 0, 3.6), 1.2, .5, tint=rnd.choice([(1.1, 1.08, 1.02), (.9, .88, .86)]))
    if frame:
        return
    crazy("flag", ragged(-56, -22, 2, 22, 5), -56, -22, 0, 24, 11, [(1, 1, 1), (.8, .8, .84), (1.12, 1.1, 1.06), (.9, .88, .8), (.7, .7, .74)], -.4, "earth", (1.0, 1.25, .62))
    deep = [mix(c, (.02, .02, .03), .34) for c in (RUBY, EMERALD, SAPPHIRE)]
    rails("wood", 4, -44, -6.5, 6.5, .6, 5, False)
    truck("wood", "steel", -32, 0, 3.4, 0, deep, 1.45)
    outcrop("blue", ((-30, -40, 11), (-16, -42, 9), (-42, -36, 7), (-2, -44, 7)), blues)
    druse(-28, -40, 8, 30, [deep[2], deep[0], deep[2]], 7, .3, .85, (-.25, -.2))
    for s in (-1, 1):                         # flowers on the walls
        jar("pot", -18, s * 25.5, 4.4, 8, 28, .8, handles=False)
        ivy([(-18 + r(-6, 6), s * 25.5 + r(-6, 6), r(35, 43)) for _ in range(24)], 3.6, None, [(1.1, .3, .45), (1.1, .6, .7)], .4)
    boulders("blue", ((92, 14, 8), (90, -20, 6), (84, -30, 8), (6, 46, 8), (-4, 52, 6)), blues, [(1.1, .3, .45), (.9, .15, .2), (1.1, .6, .7)])
    jar("pot", -46, 34, 7.4, 20, band="brass", tint=(1.1, .95, .9))
    jar("pot", -34, 40, 6.6, 12, neck=.8, tint=(.9, .85, .85), handles=False)
    with at(-34, 40):
        jewels(0, 0, 5, 3, 2.4, 16, deep, 11)
    for x, y in ((-62, 12), (-54, -34), (40, -54), (10, -56), (-20, 52), (88, -26)):
        grass("grass", x, y, 10, 11, 4)
