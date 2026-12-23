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

    def caps(a, b, n=8):
        """Pale stones along a ridge."""
        d = (b - a) / n
        side = d.cross(UP).normalized()
        for i in range(n):
            box("slab", a + d * i - side * 4, side * 8, UP * 3.6, d * .93, 1.4, .5, tint=rnd.choice([(1.05, 1, .92), (.86, .82, .74), (1.15, 1.1, 1)]))

    green = [(1.1, 1.14, 1.04), (.94, 1.06, .88), (1.26, 1.26, 1.1), (.86, .9, .84), (1.14, 1.22, 1.0)]
    pale = [(1.42, 1.38, 1.26), (1.2, 1.18, 1.08), (1.3, 1.3, 1.14)]
    lay = lambda a, b, z0, z1, s: ashlar("stone", a, b, z0, z1, 7.8, 12, 4.6, s, green, bevel=1.3)
    mid = -2
    adit = (y1 - mid - 20, y1 - mid + 20)
    walls(lay, x0, y0, x1, y1, 0, 14 if frame else H, {0: hole((*adit, 0, 46)), 1: hole((18, 38, 14, 30))}, inside=6)
    timbers("beam", x0, y0, x1, y1, H, R, "y", 2.7, 7, 7, frame, make=B)
    side, end = around(x0, y0, x1, y1)[:2]
    d, o = face(*side)
    # the gable over the adit stands before the wall
    g0, g1, G, K = mid - 30, mid + 30, 54, 31
    px = x0 - 8
    if frame:
        for y in (g0, g1):
            B((px, y, 0), (px, y, G))
        B((px, g0, G), (px, g1, G))
        for y in (g0 - 4, g1 + 4):
            B((px, y, G - 4), (px, mid, G + K + 1))
        B((px - 4, mid, G + K), (x1 / 2, mid, G + K))
    else:
        lay((px, g1), (px, g0), 0, G, hole((10, 50, 0, 46)))
        lay((px, g0), (x0 + 3, g0), 0, G, None)
        for i in range(4):
            w = 30 * (1 - (i + .5) / 4)
            if w > 3:
                lay((px, mid + w), (px, mid - w), G + K * i / 4, G + K * (i + 1) / 4, None)
        poly("dark", [(px + 4, mid + 20, 0), (px + 4, mid - 20, 0), (px + 4, mid - 20, 47), (px + 4, mid + 20, 47)])
        n = 9                                 # arch of large pale stones
        for i in range(n):
            w = 180 * (i + .5) / n
            u = V((0, -math.cos(math.radians(w)), math.sin(math.radians(w))))
            t = V((0, math.sin(math.radians(w)), math.cos(math.radians(w))))
            box("stone", V((px - 4, mid, 26)) + u * 18.6 - t * 4.4, V((8, 0, 0)), u * (14 if i == n // 2 else 10.4), t * 8.8, 1.5, .5, tint=pale[i % 3])
        for e in (-1, 1):
            for i in range(3):
                box("stone", (px - 4, mid + e * 23.6 - 5.4, i * 8.7), (9, 0, 0), (0, 10.8, 0), (0, 0, 8.3), 1.5, .5, tint=pale[(i + e) % 3])
        stone_sign((px - 4.6, mid, G + 11.5), 8, RUBY)
    tones = [(.86, .92, .74), (.98, .92, .72), (.66, .7, .6), (1.1, 1, .8), (.76, .74, .6), (.92, .74, .5), (.56, .6, .54)]
    if not frame:
        gables(lay, x0, y0, x1, y1, H, R, "y", 4)
        for a, u, w in pitch(x0, y0, x1, y1, H + 3.6, R, "y", 8, 6):
            sheet("dark", a, u, w)
            tiles("ochre", a, u, w, 8, 5, 2.2, tones, askew=2, lift=2, sag=1.6)
        a, u, _ = pitch(x0, y0, x1, y1, H + 3.6, R, "y", 8, 6)[0]
        caps(a + UP * 1.4, a + u + UP * 1.4)
        k = K / 30
        for s in (-1, 1):                     # roof of the gable
            a, u, w = V((px - 7, mid, G + K + 5)), V((x1 / 2 - px + 6, 0, 0)), V((0, s * 37, -37 * k))
            sheet("dark", a, u, w)
            tiles("ochre", a, u, w, 5, 4, 2.2, tones, askew=1.8, lift=2)
            B(a + V((1, 0, 0)) - UP * 2, a + w + V((1, 0, 0)) - UP * 2, 2.4)
        caps(V((px - 9, mid, G + K + 5)), V((x1 / 2, mid, G + K + 5)))
        window(*end, 18, 38, 14, 30, "beam", (.95, .74, .3), (2, 1), 1.7)
    # the tower with the wheel
    a0, b0, a1, b1, T, U = 32, 32, 80, 80, 66, 102
    foot = lambda a, b, z0, z1, s: ashlar("stone", a, b, z0, z1, 10, 15, 6, s, [c for c in pale + green], lean=4, bevel=1.7)
    walls(foot, a0 - 5, b0 - 5, a1 + 5, b1 + 5, 0, 12 if frame else 40, inside=8)
    if not frame:
        walls(lay, a0, b0, a1, b1, 38, T, inside=4)
        for a, b in around(a0 - 2, b0 - 2, a1 + 2, b1 + 2):      # its cornice
            ashlar("stone", a, b, T - 6, T, 6, 12, 5, None, pale, bevel=1.4)
    for x in (a0 + 1, a1 - 1):
        for y in (b0 + 1, b1 - 1):
            B((x, y, 0 if frame else T - 2), (x, y, U), 2.9)
    for z in (T + 1, U):
        for a, b in around(a0 + 1, b0 + 1, a1 - 1, b1 - 1):
            B((*a, z), (*b, z), 2.6)
    c = V((a0 - 6, (b0 + b1) / 2, T + 19))
    reds = [(1, 1, 1), (1.14, .95, .85), (.7, .62, .6), (.88, .8, .74), (.8, .9, .7)]
    if not frame:
        core("dark", a0 + 14, b0 + 6, a1 - 4, b1 - 4, T, U)
        wheel("bark", "iron", c, (1, 0, 0), 20, 4.4, 6, 4, (1.3, 1.2, 1.1), "beam")
        B(c - V((5, 0, 0)), c + V((24, 0, 0)), 2.4)
        for y in (-9, 9):                     # what carries its axle
            B((c.x + 4, c.y + y, T - 14), (c.x + 4, c.y + y * .2, c.z + 3), 2.2)
        for y in (20, -20):
            tube("rope", (c + V((0, y, 0)), c + V((0, y, -40))), 1.2, 5)
        hip("tile", a0, b0, a1, b1, U - 2, U + 24, 25, 6, 5, 11, reds, 2.2, .28, "slab")
        rock("iron", ((a0 + a1) / 2, (b0 + b1) / 2, U + 31), (3.4, 3.4, 4.4), 1, 0)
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
        a, u, w = V((-1, y0 + 1, 40)), V((60, 0, 0)), V((0, -36, -14))
        sheet("dark", a, u, w)
        tiles("slate", a, u, w, 7, 4, 2, [(.62, .68, .72), (.5, .56, .6), (.8, .84, .86), (.7, .7, .66), (.56, .66, .62)], askew=1.8, lift=2)
        planks("board", (12, y0 - 24, 13), (32, 0, 0), (0, 10, 0), 2, 1.8, [(.7, .5, .34)], .4, .3)
        for x in (14, 42):
            B((x, y0 - 19, 0), (x, y0 - 19, 13), 2)
        jewels(22, y0 - 19, 5, 3, 2.4, 14, [RUBY, EMERALD, SAPPHIRE], 14.6)
        wheel("stone", "iron", (39, y0 - 24, 19), (0, 1, 0), 7, 4.4, 0, 3.4, (1.1, 1.05, 1))
    # rails, truck, rock with crystals
    rails("bark", 4, -66, mid - 6.5, mid + 6.5, 0, 8)
    outcrop("stone", ((6, 62, 31), (-18, 54, 20), (-36, 47, 12), (20, 58, 34), (-20, 73, 15), (-42, 60, 8), (4, 88, 17), (28, 96, 12)), [(1.0, .98, .95), (1.14, 1.12, 1.06), (.84, .84, .8)])
    if frame:
        return
    deep = [mix(c, (.02, .02, .03), .34) for c in (RUBY, EMERALD, SAPPHIRE)]
    truck("board", "iron", -44, mid, 3, 0, deep, 1.4)
    cobbles(["stone"], lambda x, y: ((x + 28) / 40) ** 2 + ((y - mid) / 24) ** 2 < 1, -70, -30, 12, 26, 4.6, [(.7, .66, .6), (.55, .5, .46), (.9, .86, .78)], 0)
    druse(-24, 50, 7, 33, [deep[2], deep[0], deep[2]], 14, .3, .8, (-.4, -.1))
    druse(-38, 44, 4, 17, [deep[0]], 6, .3, .8, (-.4, -.1))
    druse(-8, 70, 5, 24, [deep[1], deep[2]], 26, .3, .8, (-.4, .1))
    for x, y in ((-54, 34), (66, -44), (24, -76), (-62, 24), (-44, 70)):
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
    """A house over the adit as the rich of the tribe build: before it a porch on two thick columns with a gable of mosaic,
    above whitewash with blue corners under burnt tiles; behind it the lantern with the windlass, at its side the rock."""
    AT.append(AT[-1] @ Matrix.Scale(1.12, 4))
    treasury(frame)
    AT.pop()


def whitewash(x0, y0, x1, y1, z0, z1, skip=(), foot=0, corner=9):
    """Plastered walls on a foot of blue stones, with blue stones at the corners."""
    if foot:
        walls(lambda a, b, p, q, s: ashlar("blue", a, b, p, q, 7.4, 12, 5, s, COOL, bevel=1.4), x0, y0, x1, y1, z0, z0 + foot, skip, 6)
    core("dark", x0 + 6, y0 + 6, x1 - 6, y1 - 6, z0, z1 - 1)
    for i, (a, b) in enumerate(around(x0, y0, x1, y1)):
        d, o = face(a, b)
        L = (V((*b, 0)) - V((*a, 0))).length
        gap = dict(skip).get(i)
        n, m = round(L / 4), round((z1 - z0 - foot) / 4)
        for p in range(n):
            for q in range(m):
                e, z = L * (p + .5) / n, z0 + foot + (z1 - z0 - foot) * (q + .5) / m
                if not (gap and gap(e, z)):
                    c = V((*a, z)) + d * e
                    u, v = d * L / n / 2, UP * (z1 - z0 - foot) / m / 2
                    piece("plaster", [c - u - v, c + u - v, c + u + v, c - u + v], [(0, 1, 2, 3)], [d, o, UP], V((0, 0, 0)), vary=0)
        for z in range(int(z0), int(z1) - 5, 7):
            for t, e in ((0, 1), (L, -1)):
                w = corner * (1.3 if (z // 7 + (t > 0)) % 2 else .8)
                c = V((*a, z)) + d * t
                box("blue", c + o * 1.4, d * e * w, o * -5, UP * 6.6, 1.3, .4, tint=rnd.choice(COOL))


def treasury(frame):
    x0, y0, x1, y1, H, R, mid = 0, -32, 54, 36, 60, 24, 2
    W = lambda a, b, q=2.4, **k: beam("wood", a, b, q, **k)
    tiled = [(1.12, 1.08, 1), (.8, .74, .68), (1.28, 1.18, 1.06), (1, 1, .84), (.64, .56, .52), (1.2, .96, .86)]
    light = [(.96, .94, .9), (.82, .8, .77), (1.04, 1.02, .98)]
    blooms = [(1.1, .3, .45), (.9, .15, .2), (1.1, .6, .7)]
    adit = hole((y1 - mid - 17, y1 - mid + 17, 0, 42))
    side, end = around(x0, y0, x1, y1)[:2]
    if frame:
        walls(lambda a, b, p, q, s: ashlar("blue", a, b, p, q, 7.4, 12, 5, s, COOL, bevel=1.4), x0, y0, x1, y1, 0, 13, {0: adit}, 0)
    else:
        whitewash(x0, y0, x1, y1, 0, H, {0: adit}, 14)
        for a, b in around(x0 - 2, y0 - 2, x1 + 2, y1 + 2):      # cornices
            ashlar("cream", a, b, H - 5, H, 5, 12, 5, None, light, bevel=1.1)
        poly("dark", [(x0 + 2, mid + 17, 0), (x0 + 2, mid - 17, 0), (x0 + 2, mid - 17, 43), (x0 + 2, mid + 17, 43)])
        for e in (-1, 1):
            for i in range(5):
                box("cream", (x0 - 2.4, mid + e * 18.6 - 3.4, i * 8.6), (7, 0, 0), (0, 6.8, 0), (0, 0, 8.3), 1.2, .3, tint=light[i % 3])
    timbers("wood", x0, y0, x1, y1, H, R, "y", 2.5, 7, 6, frame, 0, 2)
    if not frame:
        for y, o in ((y0, -1), (y1, 1)):      # gables
            poly("plaster", [(x0, y, H), (x1, y, H), ((x0 + x1) / 2, y, H + R)])
        c = V(((x0 + x1) / 2, y0 - .6, H + 8))
        lathe_ring = [c + V((math.cos(w * math.pi / 8), 0, math.sin(w * math.pi / 8))) * 5.6 for w in range(17)]
        poly("dark", lathe_ring[:-1])
        tube("blue", lathe_ring, 2, 6, wobble=.05)
        window(*end, 14, 30, 27, 46, "wood", (.3, .34, .42), (1, 1), 1.7)
        for a, u, w in pitch(x0, y0, x1, y1, H + 3.6, R, "y", 8, 7):
            sheet("dark", a, u, w)
            tiles("orange", a, u, w, 8, 6, 2.1, tiled, curve=1.6, sag=1.4, askew=2.4, lift=2.2)
            n = normal(u, w)
            for t in (0, 1):                  # stones along the verges
                for i in range(5):
                    box("cream", a + u * t - V((0, 5.4 if t else 1, 0)) + w * (i + .04) / 5 + n * 1.6, V((0, 6.4, 0)), n * 3.4, w * .92 / 5, 1.1, .4, tint=rnd.choice(light))
        a, u, _ = pitch(x0, y0, x1, y1, H + 3.6, R, "y", 8, 7)[0]
        for i in range(9):
            box("cream", a + u * (i + .04) / 9 + V((-4, 0, 1.4)), V((8, 0, 0)), UP * 3.8, u * .92 / 9, 1.4, .4, tint=rnd.choice(light))
    # the porch
    px, z = -23, 41
    for e in (-1, 1):
        with at(px + 7, mid + e * 21):
            box("blue", (-8, -8, 0), (16, 0, 0), (0, 16, 0), (0, 0, 6), 1.5, .4, tint=COOL[2])
            if frame:
                W((0, 0, 6), (0, 0, z), 3)
                continue
            drum("blue", 6.6, 6, 6, z - 7, 8, 11, 6, None, [(1.12, 1.12, 1.1), (.95, .97, 1), (1.24, 1.24, 1.2)], bevel=1)
            for h in (8, z - 9):
                lathe("brass", [(6, h), (7.7, h + 1), (7.7, h + 2.4), (6, h + 3.2)], 20, vary=0)
            lathe("cream", [(6, z - 7), (8.6, z - 3.4), (8.6, z - 3)], 18, vary=.05, tint=light[0])
            box("cream", (-8.6, -8.6, z - 3.4), (17.2, 0, 0), (0, 17.2, 0), (0, 0, 3.4), 1, .3, tint=light[2])
    g, K, q = z + 13, 24, 32                  # over the frieze, height of the gable, half its width
    if frame:
        for y in (mid - 21, mid + 21):
            W((px + 7, y, z), (x0, y, z))
            W((px + 7, y, z), (px + 7, mid, z + 22))
        W((px + 7, mid - 25, z), (px + 7, mid + 25, z), 2.8)
        W((px + 5, mid, z + 22), (x1 / 2, mid, z + 22))
    else:
        for i in range(5):                    # beam of stone and blue frieze with studs of gold
            box("cream", (px - 2, mid - 30 + i * 12, z), (10, 0, 0), (0, 11.7, 0), (0, 0, 6), 1, .3, tint=light[i % 3])
        for y in (mid - 30, mid + 25):
            box("cream", (px + 8, y, z), (x0 - px - 6, 0, 0), (0, 5, 0), (0, 0, 6), 1, .3, tint=light[1])
            box("steel", (px + 1, y + .8, z + 6), (x0 - px, 0, 0), (0, 3.4, 0), (0, 0, 5), .4, .1, tint=(.6, .85, 1.5))
        box("steel", (px - .6, mid - 29, z + 6), (7, 0, 0), (0, 58, 0), (0, 0, 5), .4, .1, tint=(.6, .85, 1.5))
        for i in range(8):
            rock("brass", (px - 1, mid - 25.6 + i * 7.3, z + 8.4), (1.5, 1.9, 1.9), 1, 0, fine=1)
        for i in range(5):
            box("cream", (px - 4, mid - 32 + i * 12.8, z + 11), (14, 0, 0), (0, 12.5, 0), (0, 0, 3.4), .9, .3, tint=light[(i + 1) % 3])
        A = [V((px + 1, mid + q - 5, g + 1)), V((px + 1, mid - q + 5, g + 1)), V((px + 1, mid, g + K - 3))]
        poly("dark", A)
        m = 5
        for i in range(m):                    # mosaic of cut stones
            for j in range(2 * (m - i) - 1):
                u, v = (A[1] - A[0]) / m, (A[2] - A[0]) / m
                p = A[0] + v * i + u * (j // 2)
                t = [p, p + u, p + v] if j % 2 == 0 else [p + u, p + u + v, p + v]
                c = sum(t, V((0, 0, 0))) / 3
                piece("pane", [c + (x - c) * .86 - V((.8, 0, 0)) for x in t], [(0, 1, 2)], tint=mix((SAPPHIRE, RUBY, SAPPHIRE, TOPAZ, EMERALD)[(i * 2 + j) % 5], (.1, .1, .1), .15), vary=.25)
        k = K / q
        for e in (-1, 1):
            a, u, w = V((px - 5, mid, g + K + 2)), V((x1 / 2 - px + 4, 0, 0)), V((0, e * (q + 5), -(q + 5) * k))
            sheet("dark", a, u, w)
            tiles("orange", a, u, w, 5, 4, 2.1, tiled, curve=1.4, askew=1.8, lift=2.2)
            n = normal(u, w)
            for i in range(4):
                box("cream", a - V((1.4, 0, 0)) + w * (i + .03) / 4 - n * 1, V((6.4, 0, 0)), n * 4.6, w * .94 / 4, 1.1, .3, tint=light[i % 3])
        for i in range(5):
            box("cream", (px - 6 + i * 10, mid - 3.6, g + K + 3), (9.5, 0, 0), (0, 7.2, 0), (0, 0, 3.6), 1.2, .3, tint=light[i % 3])
        jar("pot", px - 2, mid, 3.4, 8, g + K + 6, band="brass", handles=False)
    # the lantern with the windlass
    a0, b0, a1, b1, T, U = 44, 26, 82, 64, 76, 104
    if frame:
        walls(lambda a, b, p, q, s: ashlar("blue", a, b, p, q, 7.4, 12, 5, s, COOL, bevel=1.4), a0, b0, a1, b1, 0, 13, inside=0)
    else:
        whitewash(a0, b0, a1, b1, 0, T, (), 14, 8)
        for a, b in around(a0 - 2, b0 - 2, a1 + 2, b1 + 2):
            ashlar("cream", a, b, T - 5, T, 5, 11, 5, None, light, bevel=1.1)
        core("dark", a0 + 14, b0 + 14, a1 - 6, b1 - 6, T, U)
    for x in (a0 + 3, a1 - 3):
        for y in (b0 + 3, b1 - 3):
            if frame:
                W((x, y, 0), (x, y, U), 2.6)
            else:
                with at(x, y):
                    drum("blue", 3.8, 3.5, T, U - 2, 8, 8, 3, None, COOL, bevel=.8)
    for a, b in around(a0 + 1, b0 + 1, a1 - 1, b1 - 1):
        W((*a, U), (*b, U), 2.8)
    if frame:
        for x in (a0 - 5, a1 + 5):
            for y in (b0 - 5, b1 + 5):
                W((x, y, U - 2), ((a0 + a1) / 2, (b0 + b1) / 2, U + 23), 2.2)
    else:
        c = V((a0 + 4, (b0 + b1) / 2, T + 13))
        tube("wood", (c - V((0, 14, 0)), c + V((0, 14, 0))), 2.6, 9, "cut")
        tube("rope", (c - V((0, 7, 0)), c + V((0, 7, 0))), 4.8, 10)
        wheel("wood", "steel", c + V((-3, 0, 0)), (1, .15, 0), 11, 2.8, 6, 2.6, (1.2, 1.05, .9))
        hip("orange", a0, b0, a1, b1, U, U + 21, 20, 6, 5, 9.4, tiled, 2, .28, "cream")
        jar("pot", (a0 + a1) / 2, (b0 + b1) / 2, 4, 10, U + 20, band="brass", handles=False)
    # the rock at the side
    for x, y, h, q in ((10, -48, 5, 11), (26, -50, 9, 14), (44, -48, 13, 15), (62, -42, 14, 16), (76, -26, 12, 15), (18, -62, 5, 11), (36, -64, 6, 13),
                       (55, -62, 7, 14), (72, -52, 7, 13), (2, -42, 3, 7), (46, -78, 3, 9), (28, -76, 2, 8), (64, -76, 3, 9), (86, -38, 4, 10), (52, -42, 27, 11), (68, -36, 27, 10)):
        if not frame or h < 6:
            rock("blue", (x, y, h), (q, q * r(.8, 1), q * r(.75, .95)), .58, .45, tint=rnd.choice([(1.05, 1.05, 1.0), (1.28, 1.26, 1.2), (.86, .88, .92), (1.1, 1.0, .92)]), smooth=False, vary=.35)
    if frame:
        return
    deep = [mix(c, (.02, .02, .03), .34) for c in (RUBY, EMERALD, SAPPHIRE)]
    druse(26, -66, 7, 32, [deep[2], deep[0], deep[2]], 8, .3, .85, (-.35, -.3))
    druse(58, -58, 6, 26, [deep[1], deep[2]], 18, .3, .85, (-.2, -.3))
    druse(8, -58, 5, 15, [deep[0]], 3, .3, .85, (-.4, -.2))
    crazy("flag", ragged(-74, -24, 6, 28, 6), -74, -24, 0, 30, 12, [(1, 1, 1), (.8, .8, .84), (1.12, 1.1, 1.06), (.9, .88, .8), (.7, .7, .74)], -.4, "earth", (1.0, 1.25, .62))
    rails("wood", 4, -66, mid - 6.5, mid + 6.5, .6, 7, False)
    truck("wood", "steel", -50, mid, 3.4, 0, deep, 1.45)
    for y in (mid - 21, mid + 21):            # what climbs up the columns and over the porch
        jar("pot", px - 7, y + (12 if y > mid else -12), 6, 10, neck=.9, tint=(1, .9, .85), handles=False)
    ivy([(px - 6 + r(-6, 8), mid + 33 + r(-6, 6) - t * 9, 9 + t * 48) for t in (rnd.random() for _ in range(90))], 4, None, blooms, .28)
    ivy([(x0 + r(38, 54), y0 - r(1, 5), H - abs(rnd.gauss(0, 16))) for _ in range(60)], 4, None, blooms, .2)
    ivy([(r(-4, 22), y0 + r(-6, 22), H + 6 + 0.88 * 22 * rnd.random()) for _ in range(30)], 4, None, blooms, .2)
    boulders("blue", ((-14, 56, 8), (-26, 52, 5.4), (96, 20, 8), (-60, 38, 5)), COOL, blooms)
    jar("pot", -44, 40, 7.4, 20, band="brass", tint=(1.1, .95, .9))
    jar("pot", -30, 44, 6.6, 12, neck=.8, tint=(.9, .85, .85), handles=False)
    with at(-30, 44):
        jewels(0, 0, 5, 3, 2.4, 16, deep, 11)
    for x, y in ((-78, 18), (-66, -34), (-14, -56), (94, -44), (-34, 58), (30, -92)):
        grass("grass", x, y, 10, 11, 4)
