# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Charcoal burners for the tribes of The Settlers III and IV that have none.
blender -b --python charcoal.py -- OUT TRIBE house|frame [times] [samples]"""
import os
import sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from kit import *

LIGHT4 = (.72, -.72, -1.0)
LIGHT3 = (.617, -.223, -1.0)
UP = V((0, 0, 1))


def polar(w, q=1.0, z=0.0):
    a = math.radians(w)
    return V((q * math.cos(a), q * math.sin(a), z))


def common():
    material("coal", [(10, 11, 16), (34, 38, 50), (92, 100, 122)], (.5, .5, .5), 3, (.35, .75), .3, .45, crevice=.8)
    material("ember", [(56, 6, 0), (226, 62, 4), (255, 216, 92)], (.5, .5, .5), 3, (.36, .7), 0, glow=1.1, crevice=0)
    material("dark", [(6, 5, 5), (14, 10, 8)], bump=0, crevice=0)
    material("grass", [(20, 62, 8), (58, 128, 16), (120, 178, 40)], (.4, .4, .1), 2, (.3, .7), 0, crevice=.4)
    material("iron", [(40, 46, 56), (104, 114, 128), (196, 206, 216)], (.25, .25, .25), 4, (.3, .7), .25, .35, .55, crevice=.8)


# ---- IV, Romans ------------------------------------------------------------------------------------------------------

def tousled(cap, amount=1.6, i0=0):
    """Bumps for a body of earth."""
    s = rnd.random() * 99
    return lambda w, i: amount * noise.noise((math.cos(w) * 2.2 + s, math.sin(w) * 2.2, i * .7)) * (i >= i0)


def turf(earth, cap, size, tints, thick=2.2, bare=.3, skip=None, wild=0):
    """Earth with sods on it: large and small ones, some missing; wild ones with soot towards the smoke hole."""
    s = rnd.random() * 99
    top, low = cap[-1][1], cap[0][1]
    soot = (lambda w, z: 1 - .62 * max(0, (z - low) / (top - low) - .45 + .3 * noise.noise((math.cos(math.radians(w)) * 2 + s, math.sin(math.radians(w)) * 2, z * .05))) / .55) if wild else None
    lathe(earth, [(q - .6, z) for q, z in cap], 48, tousled(cap, 1.2), vary=0, tint=(.8, .74, .66) if not wild else (.6, .54, .48))
    gone = lambda w, z: noise.noise((math.cos(math.radians(w)) * 1.7 + s, math.sin(math.radians(w)) * 1.7, z * .09)) > bare or bool(skip and skip(w, z))
    clods(earth, cap, size, thick, tints, gone, .6, 1.02, .3, soot, wild)


def roman4(frame):
    """A stone house with a roof of coloured boards as the smelters have it, a chimney; in its corner the clamp: logs on
    end held by an iron band, sods above, a stone ring for the smoke. A red tiled lean-to covers the logs."""
    style(grit=.74, shine=.55, polish=.25)
    material("stone", [(48, 48, 46), (132, 130, 122), (226, 224, 210)], (.3, .3, .3), 8, (.28, .72), 1.2)
    material("slate", [(12, 26, 42), (44, 80, 108), (150, 204, 226)], (.3, .3, .3), 7, (.28, .72), .9)
    style(shine=.12, polish=0)
    material("beam", [(62, 34, 2), (138, 86, 8), (208, 146, 30)], (.7, .7, .06), 5, (.3, .7), .5)
    material("board", [(90, 50, 8), (196, 134, 30), (250, 204, 88)], (.9, .9, .05), 5, (.3, .68), .6)
    material("bark", [(44, 18, 8), (118, 58, 28), (190, 120, 70)], (.7, .7, .07), 6, (.3, .7), 1.0)
    material("cut", [(150, 100, 52), (240, 206, 140)], (.6, .6, .6), 4, (.3, .7), .3)
    style(shine=.45, polish=.2)
    material("earth", [(34, 22, 8), (114, 80, 36), (206, 160, 84)], (.3, .3, .3), 7, (.28, .72), 1.0)
    material("slab", [(110, 94, 56), (180, 162, 112), (226, 210, 164)], (.4, .4, .4), 7, (.3, .7), .7)
    material("tile", [(84, 22, 4), (190, 64, 22), (250, 134, 74)], (.3, .3, .3), 5, (.3, .7), .5)
    warm = [(1, 1, 1), (1.14, 1.02, .88), (.8, .8, .86), (.92, .98, .9), (1.15, 1.12, 1.05)]
    gold = [(.95, .92, .62), (.9, .74, .34), (.7, .68, .56), (.44, .19, .1), (.52, .27, .12), (1.02, .95, .54), (.28, .15, .1), (.5, .42, .26), (.74, .58, .28), (.4, .3, .18), (.6, .58, .4)]
    W, D, H, R = 56, 64, 50, 28
    top = 14 if frame else H
    door = lambda q, z: 20 < q < 40 and z < 31
    if not frame:
        core("dark", 2.5, 2.5, W - 2.5, D - 2.5, 0, H - 1)
    for a, b, s in (((0, D), (0, 0), None), ((0, 0), (W, 0), door), ((W, 0), (W, D), None), ((W, D), (0, D), None)):
        ashlar("stone", a, b, 0, top, 7.4, 13, 4, s, warm)
    B = lambda a, b, q=2.4: beam("beam", a, b, q)
    for x, y in ((0, 0), (W, 0), (0, D), (W, D)):
        B((x, y, 0), (x, y, H + 1), 3.2)
    for x in (0, W):
        B((x, -5, H), (x, D + 5, H), 2.6)
    for y in (0, D):
        B((-3, y - 1, H), (W + 3, y - 1, H), 2.6)
    for x in (20, 40):
        B((x, -2, 0), (x, -2, 31), 2.3)
    B((16, -2, 32), (44, -2, 32), 2.6)
    over = 7
    k = R / (W / 2)
    peak = H + R + 3
    for y in (-over, D + over, *((D * .33, D * .66) if frame else ())):
        for s in (-1, 1):
            B((W / 2 + s * (W / 2 + over), y, H + 3 - over * k), (W / 2, y, peak), 2.4)
    B((W / 2, -over - 3, peak + 1), (W / 2, D + over + 3, peak + 1), 2.8)
    for y in (0, D):
        B((W / 2, y - 1, H), (W / 2, y - 1, peak - 2), 2)
    if not frame:
        gx = lambda z: (peak - 3 - z) / k
        for y, m in ((0, 1), (D, -1)):
            for i in range(4):
                z0, z1 = H + 1 + i * (R - 4) / 4, H + 1 + (i + 1) * (R - 4) / 4
                ashlar("stone", (W / 2 - m * gx(z0), y), (W / 2 + m * gx(z0), y), z0, z1, 7, 11, 3, tints=warm)
        for s in (-1, 1):
            a = V((W / 2, -over + 1, peak))
            down = V((s * (W / 2 + over + 2), 0, -(R + (over + 2) * k)))
            along = V((0, D + 2 * over - 2, 0))
            poly("dark", [a, a + along, a + along + down, a + down])
            planks("board", a, along, down, 12, 1.9, gold, .8, 2.4, 2, vary=.5, warp=3)
            for y in (-1.5, along.length * .34, along.length * .67, along.length + 1.5):
                B(a + V((s, y, 1)), a + down + V((0, y, 1)), 2.1)
            B(a + down * .97 + V((0, -2, 1)), a + down * .97 + V((0, D + 2 * over, 1)), 2.2)
        planks("board", (28, -.6, 1), (0, 0, 29), (10, 0, 0), 3, 1.2, [(.5, .26, .13), (.62, .34, .17)], .5, .2)
        with at(W / 2 + 2, D * .62):          # chimney
            drum("stone", 10.5, 10, peak - 12, peak + 2, 5, 8, 3, tints=warm)
            drum("stone", 8, 7.4, peak - 2, peak + 14, 5.4, 8, 3, tints=[(.85, .92, 1.0), (1, 1.04, 1.08), (.7, .76, .84)])
            tube("stone", [polar(w * 20, 7.4, peak + 14) for w in range(19)], 2, 7, wobble=.05, tint=(.9, .95, 1))
            lathe("dark", [(5, peak + 13), (.1, peak + 13)], 12, vary=0)
        # canopy of red tiles before the gable, over the logs and the door
        for x in (13, W + 1):
            B((x, -25, 0), (x, -25, 25), 2.5)
            B((x, -25, 17), (x, -14, 27), 1.7)
        B((9, -25, 26), (W + 5, -25, 26), 2.3)
        tiles("tile", (W + 6, -1, 41), (-W + 0, 0, 0), (0, -29, -14), 9, 5, 1.7, [(1, 1, 1), (1.15, .95, .85), (.66, .55, .5), (.85, .9, .75), (1.2, 1.15, 1), (.5, .42, .42)], askew=1.8, lift=1.6, curve=.8, vary=.35)
    logs("bark", "cut", (36, -15, 0), (20, 0, 0), (0, -1, 0), UP, 4, 1 if frame else 4, 4, [(1.1, 1, .95), (.85, .8, .8), (1.3, 1.1, 1)])
    with at(-29, 27, scale=.88):
        drum("stone", 38, 36.5, 0, 13, 6.5, 10, 7, lambda w, z: 226 < w < 260, warm, round_=True)
        if frame:
            split_logs("bark", "cut", 28, 33, 29, 0, 26, 3.8, skip=lambda w: 60 < w < 190 or 225 < w < 262)
            for w in (30, 120, 210, 300):
                B(polar(w, 30), polar(w, 3, 52), 2)
        else:
            hole = lambda w: 224 < w < 262
            lathe("dark", [(31, 0), (27, 26), (24, 32)], 24, vary=0)
            reds = [(1, 1, 1), (1.2, .95, .85), (.62, .54, .54), (.9, .78, .68), (1.3, 1.05, .85)]
            split_logs("bark", "cut", 26, 34, 30.5, 0, 27, 4.4, reds, hole)
            cap = [(32, 25), (32.5, 30), (29.5, 36.5), (27, 42), (20.5, 48.5), (14, 52), (8, 55.5)]
            turf("earth", cap, 8.6, [(1, 1, 1), (.7, .62, .56), (1.2, 1.06, .85), (.62, 1, .3), (.52, .96, .26), (.78, 1.1, .36), (.9, .74, .52), (1.4, 1.2, .85), (.6, 1, .3)], 2.6, .36, None, .7)
            tube("iron", [polar(w * 9, 35, 16) for w in range(41)], 1.9, 6, wobble=.02)
            for w in range(0, 360, 20):
                rock("iron", polar(w, 36.8, 16), (1.1, 1.1, 1.1), 1, 0)
            for w in (190, 215, 268, 292):    # poles that hold the earth
                tube("bark", [polar(w + (i - 3) * r(-1, 1), q + 2.6, z) for i, (q, z) in enumerate([(36, 18)] + cap[1:6])], 1.9, 7, "cut", .2, tint=(1.1, 1, .8))
            drum("stone", 8.5, 7.5, 54, 64, 5, 7, 3, tints=warm, round_=True)
            lathe("dark", [(6, 60), (.1, 60)], 12, vary=0)
            heap("ember", 0, 0, 4, 1, 1.5, 12, 60)
            o = polar(243)
            mouth(o * 36, o.xy, 19, 23, "stone", "dark", "ember", 9, 6, 6, warm)
            for w in range(0, 360, 30):
                grass("grass", *polar(w + 8, 38).xy, 7, 5)
    if not frame:
        heap("coal", -12, -21, 16, 12, 3.2, 110)
        with at(6, -17):
            basket("board", "beam", 0, 0, 6.5, 9)
            heap("coal", 0, 0, 4.5, 3, 2.2, 22, 8)
    for i in range(11):                       # paving before the door
        x, y = 14 + (i % 4) * 8.6 + r(-1.2, 1.2) + (i // 4) * 5, -50 - (i // 4) * 7.6 + r(-1.2, 1.2) + (i % 4) * 1.2
        o = polar(r(-14, 14))
        box("slab", V((x, y, -.4)), o * r(6, 7.6), V((-o.y, o.x, 0)) * -r(6, 7.6), UP * 1.8, .7, .8, tint=rnd.choice(warm), vary=.35)
    for x, y in ((W + 27, 2), (4, -5), (-62, 2)):
        grass("grass", x, y, 9, 10)


# ---- IV, Mayans ------------------------------------------------------------------------------------------------------

def tier(mat, x0, y0, x1, y1, z0, z1, lean, high, long, tints, deep=7, bevel=1.2):
    """A square step of cut stones that lean back, with its floor."""
    c = [V((x0, y0, 0)), V((x1, y0, 0)), V((x1, y1, 0)), V((x0, y1, 0))]
    rows = max(1, round((z1 - z0) / high))
    h = (z1 - z0) / rows
    for i in range(rows):
        q = lean * (i + .5) / rows
        for j in range(4):
            a, b = c[j], c[(j + 1) % 4]
            d = (b - a).normalized()
            o = V((d.y, -d.x, 0))
            ashlar(mat, (a + d * q - o * q).xy, (b - d * q - o * q).xy, z0 + i * h, z0 + (i + 1) * h, h, long, deep, tints=tints, bevel=bevel)
    q = lean + 2
    planks(mat, (x0 + q, y0 + q, z1 - 1.4), (x1 - x0 - 2 * q, 0, 0), (0, y1 - y0 - 2 * q, 0), max(2, round((y1 - y0) / 8)), 1.2, [mix(t, (.55, .45, .3), .5) for t in tints], .6, 0,
           max(2, round((x1 - x0) / 10)), warp=.3)


def mayan4(frame):
    with at(scale=1.1):
        mayan_burner(frame)


def mayan_burner(frame):
    """A stepped block of cut stones with stairs and a painted frieze; on it the clamp of standing logs under clods, a
    stone ring for the smoke. Behind it a tall house of stone that narrows upwards, logs under a roof of straw."""
    style(grit=.92, shine=.5, polish=.15)
    material("stone", [(40, 33, 24), (178, 160, 126), (255, 246, 220)], (.6, .6, .6), 10, (.3, .66), 1.5)
    material("paving", [(118, 80, 16), (212, 162, 62), (255, 226, 140)], (.4, .4, .4), 8, (.3, .7), 1.1)
    material("slab", [(140, 54, 4), (238, 126, 24), (255, 192, 92)], (.3, .3, .3), 7, (.28, .7), .8)
    material("violet", [(40, 14, 110), (92, 44, 190)], (.4, .4, .4), 4)
    material("wood", [(38, 10, 6), (104, 36, 18), (170, 84, 48)], (.7, .7, .07), 6, (.3, .7), .9)
    material("straw", [(150, 88, 2), (248, 190, 22), (255, 240, 120)], (.4, .4, .12), 3, (.2, .6), 0, crevice=.45)
    material("paint", [(96, 16, 10), (180, 40, 22)], (.4, .4, .4), 4)
    material("jade", [(10, 70, 44), (36, 134, 80)], (.4, .4, .4), 4)
    material("rust", [(90, 30, 4), (170, 74, 14), (226, 124, 40)], (.4, .4, .4), 6)
    material("earth", [(56, 32, 10), (168, 112, 50), (250, 200, 120)], (.4, .4, .4), 8, (.3, .7), 1.2)
    material("clay", [(110, 44, 12), (190, 92, 34), (236, 150, 78)], (.3, .3, .3), 5, (.3, .7), .4)
    tan = [(1, 1, 1), (1.1, 1.05, .9), (.78, .78, .8), (.95, .98, .9), (1.14, 1.12, 1.1), (.9, .85, 1.0)]
    with at(6, 4):
        W, D, H, lean = 62, 62, 60, 8
        tier("stone", -6, -6, W + 6, D + 6, 0, 6, 0, 6, 11, [mix(t, (.74, .74, 1.0), .8) for t in tan], 7, 1.1)
        gate = lambda m, z: 16 < m < 36 and z < 34
        top = 18 if frame else H
        if not frame:
            piece("dark", [(3, 3, 4), (W - 3, 3, 4), (W - 3, D - 3, 4), (3, D - 3, 4), (lean + 2, lean + 2, H), (W - lean - 2, lean + 2, H), (W - lean - 2, D - lean - 2, H), (lean + 2, D - lean - 2, H)],
                  [(0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)], vary=0)
        for n, (a, b) in enumerate(around(0, 0, W, D)):
            u, v = V((*a, 0)), V((*b, 0))
            d = (v - u).normalized()
            o = V((d.y, -d.x, 0))
            rows = round((top - 6) / 6.7)
            for i in range(rows):
                z0, z1 = 6 + (H - 6) / round((H - 6) / 6.7) * i, 6 + (H - 6) / round((H - 6) / 6.7) * (i + 1)
                q = lean * (z0 - 6) / (H - 6)
                hole = (lambda m, _, q=q, z=(z0 + z1) / 2: gate(m + q, z)) if n == 1 else None
                ashlar("stone", (u + d * q - o * q).xy, (v - d * q - o * q).xy, z0, z1, z1 - z0, 10.5, 5, hole, tan, bevel=.65, out=1.7, vary=.55)
                p = u + d * q - o * q         # stout corner stones
                k = r(6.4, 8.6)
                box("stone", p - V((1.4, 1.4, -z0)), V((k, 0, 0)) if n in (0, 1) else V((k, 0, 0)), (0, k, 0), UP * (z1 - z0 - .5), .8, .4, tint=rnd.choice(tan), vary=.45)
            if not frame:                     # a row of carved stones
                z = H - 17
                q = lean * (z - 6) / (H - 6)
                lo, hi = u + d * (q + 5) - o * q, v - d * (q + 5) - o * q
                for i in range(4):
                    w = (hi - lo).length / 4
                    p = lo + d * w * i + UP * z
                    box("stone", p + o * 1.6 + d * .4, -o * 4, UP * 9 - o * 1.1, d * (w - .8), .7, .3, tint=(1.12, 1.1, 1.06), vary=.3)
                    for k, c in ((.62, "dark"), (.3, "rust" if i % 2 else "jade")):
                        box(c, p + o * (1.9 + (.62 - k)) + d * w * (.5 - k / 2) + UP * (4.4 - 4.4 * k) - o * .1, -o * 1, UP * 9 * k - o * 1.1 * k, d * w * k, .2, .1, vary=.1)
            if frame:
                tube("wood", (u + UP * 4, u + (d - o) * lean + UP * (H + 2)), 2.6, 8, "clay")
                for z in (H - 16, H):
                    q = (d - o) * lean * z / H
                    tube("wood", (u + q + UP * z, v + q - 2 * d * lean * z / H + UP * z), 2, 8, "clay")
                continue
            q = lean - 1.5
            lo, hi = u + d * q - o * q, v - d * q - o * q
            m = (hi - lo).length
            beam("stone", lo + UP * (H - 1) + o * 1.6, hi + UP * (H - 1) + o * 1.6, 2.8, 1.5, tint=(1.1, 1.06, 1))
            box("rust", lo + UP * H - o * 3, o * 4, UP * 9, d * m, .3, .1, vary=0)
            n_ = 6
            for i in range(n_):               # the frieze: steps in four colours
                p, w = lo + d * m * (i + .5) / n_ + o * 1.1 + UP * (H + .6), m / n_ / 2
                for c, k, h in (("violet", .98, 2.6), ("jade", .66, 5.2), ("straw", .34, 7.8)):
                    box(c, p - d * w * k + o * (1 - k) * .8, o * .8, UP * h, d * 2 * w * k, .2, .1, vary=.15)
            for i in range(4):               # caps of the wall and square battlements, few and large
                p, w = lo + d * m * i / 4, m / 4
                box("stone", p - o * 5.4 + UP * (H + 9), o * 8, UP * 4.2, d * (w - .6), .45, .1, tint=tan[(i * 2 + n) % 6], vary=.3)
                if i < 3:
                    q_ = lo + d * (9.6 + (m - 19.2 - 6.4) * i / 2) - o * 4.6 + UP * (H + 13)
                    box("stone", q_, o * 6.2, UP * 5.6, d * 6.4, .4, .1, tint=tan[(i + n) % 6], vary=.3)
                    box("slab", q_ + o * .7 + d * .8 + UP * 5.4, o * 4.8, UP * 1.5, d * 4.8, .4, .1, vary=.2)
            box("stone", lo - o * 5.4 - d * 1.8 + UP * (H + 9), o * 8.2, UP * 9.4, d * 8.2, .5, .1, tint=(1.08, 1.03, .95), vary=.2)
            box("stone", lo - o * 4.6 - d * 1 + UP * (H + 18.2), o * 6.6, UP * 3, d * 6.6, .5, .1, tint=(1.14, 1.1, 1.02), vary=.2)
        if frame:
            for i in range(3):
                tube("wood", ((16 + i * 11, lean, H + 2), (16 + i * 11, D - lean, H + 2)), 2, 8, "clay")
        else:
            planks("paving", (lean + 4, lean + 4, H + 9.4), (W - 2 * lean - 8, 0, 0), (0, D - 2 * lean - 8, 0), 8, 1.6, [(1, 1, 1), (.72, .66, .58), (1.12, 1.1, 1.05), (.9, .76, .56), (.56, .5, .45), (1, .84, .6)], .9, 0, 7, warp=.7)
            # the gate: posts of stone, a lintel with a mask of steps
            y = lambda z: lean * (z - 6) / (H - 6)
            poly("dark", [(16, .8, 6), (36, .8, 6), (35, 5, 34), (17, 5, 34)])
            planks("wood", (17, 1, 6), (0, 3.4, 26), (9, 0, 0), 3, 1.2, [(.9, .85, .8), (1.3, 1.1, 1)], .5, .2)
            for x in (12.4, 35.4):
                box("stone", (x, -3, 6), (0, 5, 0), (0, 2.6, 26), (4.6, 0, 0), 1.1, .4, tint=(1.12, 1.1, 1.05), vary=.3)
            box("stone", (10, -2, 32), (0, 6, 0), (0, .8, 6.4), (32, 0, 0), 1.2, .4, tint=tan[4])
            box("slab", (20, -2.4, 38.4), (0, 6, 0), (0, .6, 5), (12, 0, 0), 1, .4)
            box("jade", (23.6, -3, 39.4), (0, 2, 0), (0, .3, 2.8), (4.8, 0, 0), .4, .2)
            # boards over the logs
            for y in (6, 46):
                tube("wood", ((W + 30, y, 0), (W + 30, y, 22)), 2.4, 8, "clay")
            planks("wood", (W + 1, 2, 38), (33, 0, -17), (0, 54, 0), 11, 1.6, [(1, 1, 1), (.62, .55, .55), (1.4, 1.15, 1), (.85, .8, .8)], .8, 3, warp=1.6)
            for t in (.3, .75):
                tube("wood", ((W + 1 + 33 * t, -1, 40.4 - 17 * t), (W + 1 + 33 * t, 55, 40.4 - 17 * t)), 1.5, 8, "clay", tint=(.8, .75, .7))
            logs("wood", "clay", (W + 7, 6, 0), (0, 38, 0), (1, 0, 0), UP, 2, 3, 4, [(1.4, 1.2, 1), (1, 1, 1)])
    # the stepped block
    with at(-38, 26):
        S, Z = 34, 16
        tier("stone", -S - 4, -S - 4, S + 4, S + 4, 0, 5, 0, 5, 12, tan)
        tier("stone", -S, -S, S, S, 5, 14 if frame else Z - 5, 2, 5, 9, tan)
        if not frame:
            tier("stone", -S - 1, -S - 1, S + 1, S + 1, Z - 5, Z, 0, 5, 9, [mix(t, (1.15, 1.1, 1.05), .6) for t in tan])
            for side, turn in ((0, 0), (1, 90), (2, 180), (3, 270)):
                with at(turn=turn):
                    for i in range(5):        # the frieze
                        y = -26 + i * 13
                        if side == 0 and abs(y) < 14:
                            continue
                        box("slab", (-S + .8, y - 5, 5.8), (-1.6, 0, 0), (0, 10, 0), (0, 0, 8.4), .6, .2)
                        box(("jade", "violet")[i % 2], (-S - .4, y - 2.6, 7.6), (-1.2, 0, 0), (0, 5.2, 0), (0, 0, 4.6), .4, .1)
                    box("stone", (-S - 2, -S - 2, Z), (10, 0, 0), (0, 10, 0), (0, 0, 7), 1.6, .5, tint=tan[4])
            for i in range(4):                # stairs
                box("stone", (-S - 14 + i * 4, -9, 0), (4.6, 0, 0), (0, 18, 0), (0, 0, 5 + i * 5), 1, .4, tint=(1.2, 1.02, .62))
            for y in (-12.5, 9):
                box("stone", (-S - 13, y, 0), (13, 0, 0), (0, 3.6, 0), (0, 0, 10), 1.2, .5, tint=tan[4])
                box("stone", (-S - 7, y, 9), (8, 0, 0), (0, 3.6, 0), (0, 0, 11), 1.2, .5, tint=tan[0])
        b = 12 if frame else Z
        if frame:
            split_logs("wood", "clay", 24, 28, 25, b, b + 26, 3.8, skip=lambda w: 20 < w < 200)
        else:
            lathe("dark", [(26, b), (23, b + 22)], 24, vary=0)
            split_logs("wood", "clay", 28, 30, 27, b, b + 18.6, 4, [(1.3, 1.15, 1), (1, 1, 1), (.75, .65, .65), (1.6, 1.3, 1)], lambda w: 230 < w < 256)
            cap = [(28.6, b + 27), (28.4, b + 29.6), (26.8, b + 35), (22.4, b + 41), (16, b + 46.5), (8.5, b + 50)]
            turf("earth", cap, 7, [(1, 1, 1), (.7, .64, .58), (1.12, 1.06, .95), (1.1, .82, .56), (.46, .76, .28), (.5, .44, .4), (1.25, 1.2, 1.02)], 2.4, .5, None, .6)
            # a painted band between the logs and the earth, as on their round houses
            lathe("paint", [(29, b + 17), (32.2, b + 17.6), (32.2, b + 25.4), (31, b + 27), (27, b + 27.4)], 48, vary=0)
            for i, (p, o, d) in enumerate(ring(27, 32, b + 18.2)):
                c = ("straw", "jade")[i % 2]
                box(c, p - d * 2.7, o * 1.2, UP * 3.4, d * 5.4, .3, .1, vary=.15)
                box(c, p - d * 1.2 + UP * 3, o * 1.2, UP * 3.2, d * 2.4, .3, .1, vary=.15)
            for w, k in ((190, 2), (262, 3), (285, 1)):    # draught holes in the earth
                q, z = cap[k]
                o = polar(w)
                rock("ember", o * (q + 1) + UP * z, (2.2, 1.4, 2.2), 1, .1, (V((-o.y, o.x, 0)), o, UP))
                tube("stone", [o * (q + 1.6) + UP * z + (V((-o.y, o.x, 0)) * math.cos(a) + UP * math.sin(a)) * 2.9 for a in (i * math.pi / 5 for i in range(11))], 1.1, 6, tint=(.7, .66, .6))
            drum("stone", 9.4, 10.4, b + 47, b + 56, 4.6, 7, 3, tints=tan)
            lathe("dark", [(7.6, b + 54), (.1, b + 54)], 12, vary=0)
            heap("ember", 0, 0, 5.4, 1, 1.5, 16, b + 53.5)
            o = polar(243)
            mouth(o * 29.5 + UP * b, o.xy, 14, 19, "stone", "dark", "ember", 9, 5, 5, tan)
    if not frame:
        heap("coal", -1, -24, 18, 14, 3.4, 135)
        logs("wood", "clay", (38, -8, 0), (22, 0, 0), (0, -1, 0), UP, 3, 3, 3.8, [(1.5, 1.3, 1.1), (1.1, 1, 1), (1.9, 1.6, 1.3)])
        with at(17, -15):
            lathe("clay", [(4, 0), (7, 4), (7.6, 7), (5.6, 10.4), (6.4, 11.6), (4.6, 11), (.1, 9)], 18)
            heap("coal", 0, 0, 4.2, 2, 2.2, 14, 9.6)
    for x, y in ((66, -6), (-76, -8), (-79, 30), (W + 34, 4), (W + 32, 44), (18, -26)):
        grass("grass", x, y, 10, 10)


# ---- IV, Trojans -----------------------------------------------------------------------------------------------------

def trojan4(frame):
    """A whitewashed house with blue-grey corner stones under a roof of brushwood, vines on it; the clamp stands in a
    ring of blue stones on cobbles, bundles of twigs over the earth."""
    style(grit=.72, shine=.5, polish=.25)
    material("plaster", [(112, 100, 92), (206, 198, 192), (250, 246, 238)], (.16, .16, .16), 9, (.26, .56), .9)
    material("blue", [(38, 40, 52), (106, 110, 128), (200, 204, 216)], (.35, .35, .35), 8, (.3, .7), 1.0)
    material("rose", [(66, 48, 40), (150, 118, 98), (214, 184, 160)], (.35, .35, .35), 8, (.3, .7), 1.0)
    material("wood", [(48, 24, 8), (118, 68, 24), (180, 120, 56)], (.7, .7, .07), 6, (.3, .7), .9)
    material("twig", [(34, 16, 4), (108, 64, 20), (206, 154, 70)], (.4, .4, .12), 3, (.25, .7), 0, crevice=1.2)
    material("cut", [(150, 100, 52), (236, 196, 130)], (.6, .6, .6), 4, (.3, .7), .3)
    material("earth", [(24, 16, 10), (76, 54, 34), (140, 108, 70)], (.4, .4, .4), 8, (.3, .7), 1.2)
    material("tile", [(66, 28, 8), (160, 80, 30), (230, 154, 90)], (.35, .35, .35), 6, (.3, .7), .8)
    material("leaf", [(40, 66, 8), (110, 140, 24), (200, 206, 70)], (.3, .3, .3), 2, (.3, .7), 0, crevice=.7)
    W, D, H, R = 54, 66, 57, 27
    B = lambda a, b, q=2.0: tube("wood", (a, b), q, 8, "cut", .12)
    top = 20 if frame else H
    walls = (((0, D), (0, 0)), ((0, 0), (W, 0)), ((W, 0), (W, D)), ((W, D), (0, D)))
    blues = [(1, 1, 1), (.72, .72, .78), (1.15, 1.12, 1.08), (1, .92, .84), (.88, .92, 1.08), (.58, .56, .56)]
    for i, (a, b) in enumerate(walls):
        a, b = V((*a, 0)), V((*b, 0))
        if frame:
            ashlar("rose", a.xy, b.xy, 0, top - 6 * i % 13, 6, 10, 4)
        else:
            poly("plaster", [a, b, b + UP * H, a + UP * H])
        fieldstones("rose", a.xy, b.xy, 0, 7, 7, 4)
        if not frame:                         # the plaster has come off in places
            d = (b - a).normalized()
            o = V((d.y, -d.x, 0))
            for q, z, k in ((.16, 12, 9), (.9, 13, 10), (.55, 10, 6), (.86, 38, 7), (.2, 41, 6)):
                for _ in range(int(k * 1.6)):
                    m, h = r(-1, 1) * k * 1.3, r(-1, 1) * k * .8
                    if (m / k / 1.3) ** 2 + (h / k / .8) ** 2 < 1:
                        rock(rnd.choice(("rose", "rose", "blue")), a.lerp(b, q) + d * m + UP * max(3, z + h) + o * r(-.4, .3), (r(2, 3.2), 1.4, r(1.6, 2.4)), .8, .3, (d, o, UP), vary=.35)
        o = V((b.y - a.y, a.x - b.x, 0)).normalized()
        for z in range(0, int(top), 7):          # corner pillar
            box("blue", a - V((4.5, 4.5, -z)) + V((r(-.6, .6), r(-.6, .6), 0)), (9, 0, 0), (0, 9, 0), (0, 0, 6.6), 1.2, .5, tint=rnd.choice(blues))
    over = 9
    k = R / (W / 2)
    peak = H + R + 2
    for y in (-over + 2, D + over - 2, *((D * .33, D * .66) if frame else ())):
        for s in (-1, 1):
            B((W / 2 + s * (W / 2 + over), y, H + 1 - over * k), (W / 2, y, peak), 2.2)
    B((W / 2, -over - 2, peak), (W / 2, D + over + 2, peak), 2.6)
    for x in (0, W):
        B((x, -over, H), (x, D + over, H), 2.4)
    for y in (-2, D + 2):
        B((-4, y, H), (W + 4, y, H), 2.4)
    if frame:
        for x in (0, W):
            for y in (0, D / 2, D):
                B((x, y, 0), (x, y, H + 1), 2.4)
    else:
        for y in (0, D):
            poly("plaster", [(0, y, H), (W, y, H), (W / 2, y, peak - 2)])
        B((W / 2, -2, H), (W / 2, -2, peak - 3), 2)
        for a, b in (((5, 28), (W - 5, 28)), ((W * .36, 8), (W * .36, H)), ((W * .68, 8), (W * .68, H)), ((5, 30), (W * .34, H - 3)), ((W - 5, 30), (W * .7, H - 3)), ((W * .26, H + 1), (W / 2, H + 13)), ((W * .74, H + 1), (W / 2, H + 13))):
            tube("wood", ((a[0], -.8, a[1]), (b[0], -.8, b[1])), 1.7, 8, "cut", .12)      # timbers of the gable
        for x in (6, W / 2, W - 6):
            tube("wood", ((x, 6, H - 1), (x, -8, H - 1)), 2, 8, "cut", .1)
        for s in (-1, 1):
            a = V((W / 2, -over, peak + 1))
            down = V((s * (W / 2 + over + 3), 0, -(R + (over + 3) * k)))
            along = V((0, D + 2 * over, 0))
            poly("dark", [a, a + along, a + along + down, a + down])
            q = rnd.random() * 99                 # moss in patches, some tiles have slipped
            moss = lambda x, t, q=q: noise.noise((x * 4 + q, t * 3, 0))
            gone = [(r(0, 1), r(.1, .95)) for _ in range(5)]
            miss = lambda x, t: any(abs(x - x1) < .045 and abs(t - t1) < .08 for x1, t1 in gone)
            for i in range(12):               # battens show where tiles are missing
                tube("wood", (a + down * (i + .5) / 12, a + along + down * (i + .5) / 12), .9, 5)
            tiles("tile", a, along, down, 12, 8, 1.6, [(1, 1, 1), (1.1, 1.02, .9), (.56, .5, .5), (.8, .62, .55), (1.2, 1.3, 1.2), (.62, .95, .5), (.42, .42, .46), (1.1, .8, .7), (.55, .85, .45)], curve=1.4, sag=2.6, askew=3, lift=1.7, skip=miss, vary=.35)
            f = down.normalized()             # a rim of blue stones round the slope
            nn = along.cross(down).normalized()
            nn = nn if nn.z > 0 else -nn
            for y, e in ((0, 1), (along.length, -1)):
                for i in range(9):
                    t = (i + .5) / 9
                    if rnd.random() < .45:
                        continue
                    q, h = r(1.4, 2.8), down.length / 9
                    box("blue", a + V((0, y + e * 1.2 - q, 0)) + down * (i / 9) + nn * (1.4 - 6.4 * t * (1 - t) + r(0, .6)), (0, 2 * q, 0), f * (h - r(.3, 1.2)), nn * 2, .7, .5, tint=rnd.choice(blues), vary=.35)
            for i in range(9):                # rafters stick out under the eaves
                p = a + along * ((i + .5) / 9) + down * .86 - nn * .6
                tube("wood", (p, p + down * r(.17, .21)), 1.5, 7, "cut", .1)
            for i in range(14):
                if rnd.random() < .6:
                    continue
                box("blue", a + along * (i / 14) + down * .955 + nn * (1.6 + r(0, .6)), along / 14 - V((0, r(.3, 1), 0)), f * r(3.4, 4.6), nn * 2, .7, .5, tint=rnd.choice(blues), vary=.35)
        n = 13
        for i in range(n):                    # ridge
            y = -over - 1 + i * (D + 2 * over + 2) / n
            rock(*(("blue", (W / 2, y + 3, peak + 2.2 - 1.6 * math.sin(math.pi * i / n)), (3, 3.6, 2.4)) if i % 3 else ("tile", (W / 2, y + 3, peak + 2), (3.4, 3.8, 2))), .8, .25, tint=rnd.choice(blues), vary=.3)
        with at(W / 2 + 4, D * .72):
            drum("blue", 7.6, 8.4, peak - 8, peak + 9, 5.6, 8, 4, tints=blues)
            lathe("dark", [(6, peak + 7), (.1, peak + 7)], 12, vary=0)
        # door with an arch of blue stones and a window to the left
        mouth((-.5, 22, 0), (-1, 0), 18, 30, "blue", "dark", None, 11, 5, 6, blues)
        planks("wood", (-1.2, 15, 1), (0, 0, 23), (0, 14, 0), 4, 1, [(.9, .9, .9), (1.2, 1.1, 1)], .5, .2)
        poly("dark", [(-.4, 42, 16), (-.4, 52, 16), (-.4, 52, 29), (-.4, 42, 29)])
        for a, b in (((-1, 41, 15), (-1, 53, 15)), ((-1, 41, 30), (-1, 53, 30)), ((-1, 41.5, 15), (-1, 41.5, 30)), ((-1, 52.5, 15), (-1, 52.5, 30)), ((-1, 47, 15), (-1, 47, 30))):
            beam("wood", a, b, 1.2)
        for a, b in (((0, 0), (0, D)), ((0, 0), (W, 0))):
            u, v = V((*a, H - 3)), V((*b, H - 3))
            beam("blue", u, v, 2, 1.6, tint=(1.05, 1, 1))
        vine = [(-2 - r(0, 2.5), 62 + r(-9, 5) * (1.1 - q), H * q * 1.05) for q in (r(0, 1) for _ in range(110))]
        for i in range(120):
            t = r(0, .75)
            q = V((W / 2, D + over - 3, peak + 4)).lerp(V((-over, D + over - 3, H - over * k + 3)), 1 - t)
            vine.append(q + V((0, -abs(r(-1, 1)) * 17 * (1 - t), r(0, 1.5))))
        leaves("leaf", vine, 3.8, [(1, 1, 1), (.6, .8, .5), (1.25, 1.1, .8), (1.1, .9, .4)])
        for p in rnd.sample(vine, 26):
            leaves("tile", [V(p) + V((-1.6, -1, 1))] * 3, 2.4, [(1.2, .5, .6), (1.1, .9, .9)])
    # cobbles
    for i in range(230):
        p = V((r(-52, 8), r(-50, 34), 0))
        if (p.x + 20) ** 2 / 25 ** 2 + (p.y + 8) ** 2 / 38 ** 2 > r(.85, 1) or p.x > -4 and p.y > -6 or (p.x + 26) ** 2 + (p.y + 4) ** 2 < 130:
            continue
        rock("blue" if i % 3 else "rose", (p.x, p.y, .2), (r(3, 4.6), r(2.6, 4), 1.4), .75, .3, (polar(r(0, 90)), polar(r(90, 180)), UP), tint=(.62, .6, .58) if (p.x + 24) ** 2 + (p.y + 8) ** 2 < 500 else (.85, .84, .8), vary=.35)
    # the clamp lies: logs in layers under earth and brushwood, held by a wall of blue stones at its end
    with at(-6, -33, turn=-90):
        q0, L, rise = 25, 58, 1.16
        browns = [(1, 1, 1), (1.15, 1.05, .8), (.62, .55, .5), (.8, .7, .5), (1.2, 1.15, .95)]
        arch = lambda w, q=q0: V((-q * math.cos(math.radians(w)), 0, q * rise * math.sin(math.radians(w)) + 4))
        fieldstones("blue", (-q0 - 2, L), (-q0 - 2, 0), 0, 8, 7, 6, tints=blues)
        fieldstones("blue", (q0 + 2, 0), (q0 + 2, L), 0, 8, 7, 6, tints=blues)
        for y, s in ((0, -1), (L, 1)):
            if frame and s > 0:
                continue
            for i in range(17):
                w = 180 * (i + .5) / 17
                p = arch(w, q0 + .5) + V((0, y, 0))
                u = (arch(w + 2) - arch(w - 2)).normalized()
                rock("blue", p, (5.0 if i % 2 else 4.4, 4.4, 3.7), .74, .25, (u, (0, 1, 0), u.cross(V((0, 1, 0)))), tint=rnd.choice(blues))
            poly("dark", [arch(w, q0 - 3) + V((0, y + s * 1, 0)) for w in range(0, 181, 15)])
            z = 0
            while z < q0 * rise:              # ends of the logs
                half = (q0 - 7) * math.sqrt(max(0, 1 - (z / (q0 * rise)) ** 2))
                n = int(half * 2 / 7.4)
                for i in range(n):
                    x = (i - (n - 1) / 2) * 7.4 + r(-.5, .5)
                    if not (s < 0 and z < 9 and abs(x) < 9):
                        tube("wood", ((x, y - s * 6, z + 5), (x, y + s * r(2, 4.5), z + 5)), r(3, 3.9), 9, "cut", .12)
                z += 6.4
        if not frame:
            fire("ember", V((0, -3, 0)), V((0, -1, 0)), 20, 20, 34)
        if frame:
            for y in (L * .33, L * .66, L):
                bent("wood", arch(8) + V((0, y, 0)), arch(90) + V((0, y, 0)), arch(172) + V((0, y, 0)), 2, 14, caps="cut")
        else:
            m = 12
            for i in range(m):
                w0, w1 = 180 * i / m, 180 * (i + 1) / m
                p0, p1 = arch(w0, q0 - 2), arch(w1, q0 - 2)
                piece("earth", [p0, p1, p1 + V((0, L, 0)), p0 + V((0, L, 0))], [(0, 1, 2, 3)], vary=0, tint=(.4, .4, .35))
                mid, u = arch((w0 + w1) / 2), (p1 - p0)
                o = u.cross(V((0, 1, 0))).normalized()
                o = o if o.dot(mid - V((0, 0, 4))) > 0 else -o
                for j in range(9):
                    rock("earth", mid + V((0, (j + .5 + .5 * (i % 2)) * L / 9.6 + r(-.5, .5), 0)) + o * r(-.4, .4), (u.length * .56, L / 18, 2.4), .75, .35, (u, (0, 1, 0), o),
                         tint=rnd.choice([(1, 1, 1), (.75, .72, .7), (1.2, 1.1, .95), (.8, .95, .5)]), vary=.3)
            for s in (-1, 1):                 # brushwood hangs over the upper half
                def place(a_, t, s=s):
                    w = 90 - s * (4 + 50 * t)
                    p, q = arch(w, q0 + 2), arch(w - s * 2, q0 + 2)
                    d = (q - p).normalized()
                    n = d.cross(V((0, 1, 0)))
                    return p + V((0, 4 + a_ * (L - 7), 0)), d, n if n.z > 0 or n.x * -s > 0 else -n
                straw("twig", place, L, 5, 11, 1.5, .62, browns, 2.6, .4)
                tube("wood", (arch(90 - s * 34, q0 + 4) + V((0, 1, 0)), arch(90 - s * 34, q0 + 4) + V((0, L - 1, 0))), 1.4, 7, "cut", .2)
            for y in (L * .3, L * .72):
                with at(0, y, arch(90).z - 1):
                    drum("blue", 6.6, 6, 0, 7, 7, 6, 3.6, tints=blues, round_=True)
                    lathe("dark", [(4.6, 5), (.1, 5)], 12, vary=0)
                    heap("ember", 0, 0, 2.6, .8, 1.2, 9, 4.6)
    if not frame:
        heap("coal", -26, -4, 13, 10, 3, 90)
        with at(-15, 8):
            lathe("tile", [(3, 0), (6, 4), (7, 8), (5, 12), (5.6, 13.5), (4, 13), (.1, 11)], 18)
            heap("coal", 0, 0, 3.6, 2, 1.9, 12, 12)
        logs("wood", "cut", (-16, 48, 0), (0, 24, 0), (1, 0, 0), UP, 2, 2, 3.9, [(1.1, 1.05, 1), (.85, .85, .85)])
        leaves("leaf", [(r(38, 58), -33 - r(16, 28), r(2, 24)) for _ in range(80)], 3.6, [(1, 1, 1), (.6, .8, .5), (1.25, 1.1, .8)])
    for x, y in ((W + 6, -4), (-20, 60), (-36, -50), (-6, -62), (W + 10, -50), (-24, 34), (30, -62)):
        grass("grass", x, y, 9, 10)


# ---- III, Egyptians --------------------------------------------------------------------------------------------------

def around(a, b, c, d):
    """The four sides of a rectangle, outside on the right."""
    return ((a, d), (a, b)), ((a, b), (c, b)), ((c, b), (c, d)), ((c, d), (a, d))


def egypt3(frame):
    """A golden house that narrows upwards, its gate between leaning posts to the left; at its right a tall round kiln
    with projecting beams and a dome black with soot, embers in its mouth."""
    material("sand", [(168, 84, 4), (230, 138, 22), (255, 190, 70)], (.2, .2, .2), 6, (.2, .75), .5, crevice=.8)
    material("mud", [(110, 72, 30), (170, 122, 66), (216, 172, 112)], (.4, .4, .4), 8, (.3, .7), .8)
    material("pale", [(150, 124, 92), (206, 180, 144), (244, 224, 192)], (.4, .4, .4), 5, (.3, .7), .4)
    material("wood", [(66, 22, 4), (146, 60, 14), (214, 112, 34)], (.7, .7, .07), 5, (.3, .7), .7)
    material("orange", [(170, 86, 4), (244, 150, 16), (255, 206, 72)], (.6, .6, .07), 5, (.3, .7), .4)
    material("clay", [(128, 62, 4), (208, 122, 20), (250, 184, 74)], (.35, .35, .35), 8, (.3, .72), .9)
    material("red", [(180, 14, 2), (236, 40, 10)], (.4, .4, .4), 3)
    material("teal", [(0, 84, 110), (20, 150, 170)], (.4, .4, .4), 3)
    material("yellow", [(230, 160, 0), (255, 226, 40)], (.4, .4, .4), 3)
    st = [(1, 1, 1), (1.05, 1, .92), (.84, .78, .7), (1.12, 1.1, 1.05), (.96, .88, .76), (.7, .62, .54), (1.02, .92, .7)]
    W, D, H = 50, 50, 45
    lean = 8

    def wall(corners, z0, z1, back, skip=None, long=12):
        rows = round((z1 - z0) / 5.6)
        h = (z1 - z0) / rows
        for n, (a, b) in enumerate(corners):
            u, v = V((*a, 0)), V((*b, 0))
            d = (v - u).normalized()
            o = V((d.y, -d.x, 0))
            for i in range(rows):
                q = back * i / rows
                z = z0 + i * h
                ashlar("sand", (u + d * q - o * q).xy, (v - d * q - o * q).xy, z, z + h, h, long, 4, (lambda m, _, q=q, z=z: skip(m + q, z + h / 2)) if skip and n == 0 else None, st, gap=.35, bevel=.8, out=1.0, vary=.24)

    def crown(x0, y0, x1, y1, z, colors, stones, merlons, beams):
        """What ends a wall: beam heads, a pale edge, inlays in two colours between golden beams, merlons."""
        for a, b in around(x0, y0, x1, y1):
            u, v = V((*a, 0)), V((*b, 0))
            m, d = (v - u).length, (v - u).normalized()
            o = V((d.y, -d.x, 0))
            beam("pale", u + UP * (z + .6), v + UP * (z + .6), 1.7, 1.1)
            beam("orange", u + UP * (z + 3), v + UP * (z + 3), 1.4, 1.4)
            for i in range(stones):
                box(colors[i % 2], u + d * m * i / stones + o * .5 + UP * (z + 4.2), o * .9, UP * 3.4, d * m / stones, .3, .1, vary=.15)
            beam("orange", u + UP * (z + 8.6), v + UP * (z + 8.6), 1.7, 1.5)
            for i in range(merlons):
                p = u + d * m * (i + .5) / merlons
                box("orange", p - d * 1.6 - o * 1.6 + UP * (z + 9.6), o * 3.3, UP * r(2.6, 3.4), d * 3.2, .7, .3, vary=.25)
            for i in range(beams):
                p = u + d * m * (i + .5) / beams
                tube("wood", (p - o * 3 + UP * (z - 2.6), p + o * 3.6 + UP * (z - 2.6)), 1.3, 7, "orange")
    for a, b in around(-6, -6, W + 6, D + 6):
        ashlar("mud", a, b, 0, 2.6, 2.6, 13, 9, tints=st, bevel=.8)
    for a, b in around(-2.4, -2.4, W + 2.4, D + 2.4):
        ashlar("pale", a, b, 2.4, 5, 2.6, 11, 5, lambda m, z: a[0] == b[0] < 0 and 15 < m < 37, bevel=.7)
    gate = lambda m, z: 14 < m < 35 and z < 28
    HL, in_ = 35, 11                          # height of the terrace, how far the upper storey stands back
    if not frame:
        for x0, x1, z0, z1, k in ((1, W - 1, 0, HL, lean - 2), (in_ + 1, W - in_ - 1, HL - 2, H + 14, 2)):
            c = [(x0, x0), (x1, x0), (x1, x1), (x0, x1)]
            e = [(x0 + k, x0 + k), (x1 - k, x0 + k), (x1 - k, x1 - k), (x0 + k, x1 - k)]
            if z0 == 0:                       # the hollow behind the gate
                c = [(9, 1), (x1, 1), (x1, x1), (9, x1)]
                e = [(9, k), (x1 - k, k), (x1 - k, x1 - k), (9, x1 - k)]
            piece("dark", [(*p, z0) for p in c] + [(*p, z1) for p in e], [(0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)], vary=0)
    wall(around(0, 0, W, D), 2.6, 14 if frame else HL, (lean - 2) * (.3 if frame else 1), gate)
    if frame:
        for x, y in ((3, 3), (W - 3, 3), (3, D - 3), (W - 3, D - 3)):
            tube("orange", ((x, y, 0), (x + (W / 2 - x) * .22, y + (D / 2 - y) * .22, HL + 6)), 2, 8, "pale")
        for x, y in ((in_, in_), (W - in_, in_), (in_, D - in_), (W - in_, D - in_)):
            tube("orange", ((x, y, HL), (x, y, H + 18)), 1.8, 8, "pale")
        for z, q in ((HL - 8, 5), (HL + 4, 6), (HL + 6, in_), (H + 16, in_)):
            for a, b in around(q, q, W - q, D - q):
                tube("orange", ((*a, z), (*b, z)), 1.8, 8, "pale")
        for i in range(3):
            tube("wood", ((17 + i * 8, in_ - 2, H + 18), (17 + i * 8, D - in_ + 2, H + 18)), 1.6, 8, "pale")
    else:
        q = lean - 3.4
        core("dark", q + .8, q + .8, W - q - .8, D - q - .8, HL - 5, HL + 5)
        poly("mud", [(-5.4, -5.4, 1.6), (W + 5.4, -5.4, 1.6), (W + 5.4, D + 5.4, 1.6), (-5.4, D + 5.4, 1.6)], tint=(.6, .55, .5))
        crown(q, q, W - q, D - q, HL, ("teal", "yellow"), 12, 8, 4)
        poly("clay", [(q, q, HL + 6), (W - q, q, HL + 6), (W - q, D - q, HL + 6), (q, D - q, HL + 6)], tint=(.8, .74, .66))
        wall(around(in_, in_, W - in_, D - in_), HL + 6, H + 14, 2, None, 9)
        q = in_ + 1
        core("dark", q + .8, q + .8, W - q - .8, D - q - .8, H + 9, H + 19)
        crown(q, q, W - q, D - q, H + 14, ("red", "yellow"), 8, 5, 3)
        z = H + 14
        poly("wood", [(q + 1, q + 1, z + 7.4), (W - q - 1, q + 1, z + 7.4), (W - q - 1, D - q - 1, z + 7.4), (q + 1, D - q - 1, z + 7.4)], tint=(.9, .8, .7))
        for i in range(5):                    # lattice of the roof
            t = (i + .5) / 5
            tube("orange", ((q + (W - 2 * q) * t + r(-.8, .8), q + 1, z + 7.8), (q + (W - 2 * q) * t + r(-.8, .8), D - q - 1, z + 7.8)), r(1, 1.4), 7, tint=(.9 * r(.75, 1.1), .62, .5))
            tube("orange", ((q + 1, q + (D - 2 * q) * t + r(-.8, .8), z + 8.8), (W - q - 1, q + (D - 2 * q) * t + r(-.8, .8), z + 8.8)), r(1, 1.4), 7, tint=(.95 * r(.8, 1.1), .68, .52))
        for x, y, dx, dy in ((in_ - .2, D / 2 - 3, 0, 1), (W / 2 - 3, in_ - .2, 1, 0)):   # windows of the upper storey
            o = V((-dy, -dx, 0))
            d = V((dx, dy, 0))
            p = V((x, y, HL + 14)) + o * .6
            box("dark", p, o * .6, UP * 10, d * 6, .2, .1, vary=0)
            box("pale", p - d * 1.6 - UP * 2, o * 1.8, UP * 2, d * 9.2, .4, .2)
            box("orange", p - d * 1.6 + UP * 10, o * 1.8, UP * 2.2, d * 9.2, .4, .2)
            for t in (-1.4, 5.6):
                box("orange", p + d * t, o * 1.6, UP * 10, d * 1.8, .4, .2)
        # leaning posts and niches in the wall to the right
        up = lambda m, z, out=0: V((m, (lean - 2) * (z - 2.6) / (HL - 2.6) - out, z))
        for m in (10, 24, 38):
            t = (m - W / 2) * .12
            a, b = up(m, 2.6), up(m - t, HL - 3)
            box("orange", a - V((2, 2.6, 0)), (4, 0, 0), (0, 4, 0), b - a, .8, .3)
            box("pale", up(m - t, HL - 5, 3.6) - V((3, 0, 0)), (6, 0, 0), (0, 5, 0), (0, 0, 2.4), .5, .2)
        for m in (17, 31):
            t = (m - W / 2) * .06
            box("dark", up(m - t - 2.4, 14, .4), (4.8, 0, 0), (0, 1.6, 0), up(m, 23) - up(m, 14), .2, .1, vary=0)
            box("pale", up(m - t - 3.6, 11.6, 1.8), (7.2, 0, 0), (0, 3, 0), (0, 0, 2), .4, .2)
            box("teal", up(m - t - 3.6, 23, 1.8), (7.2, 0, 0), (0, 3, 0), (0, 0, 2.4), .4, .2)
        # the gate
        poly("mud", [(-9, 10, 2.8), (14, 10, 2.8), (14, 40, 2.8), (-9, 40, 2.8)], tint=(.8, .75, .7))
        for y in (12, 32.5):
            box("orange", (-11, y, 2), (3.6, 0, 0), (0, 3.6, 0), (14, 0, 28), .8, .3)
        box("orange", (.5, 9, 28.5), (4.5, 0, 0), (0, 0, 4), (0, 30, 0), .8, .3)
    # the kiln
    with at(W + 24, 1):
        KH = 48
        hole = lambda w, z: z < 18 and 214 < w < 236
        if not frame:
            for i, (p, o, d) in enumerate(ring(24, 24.4, 25)):
                box("teal" if i % 2 else "yellow", p - d * 2.9 - o * 1.4, o * 2.4, UP * 3.4, d * 5.8, .4, .1, vary=.15)
            for z in (24.4, 29.4):
                tube("orange", [polar(w * 9, 24.9 - (z - 24) * .14, z) for w in range(41)], 1.2, 7, wobble=.02)
        for p, o, d in ring(14, 29):
            box("mud", p - d * 6.4 - o * 5, o * 7, UP * 3, d * 12.8, 1, .4, vary=.2)
        r0, r1 = 26, 19
        drum("sand", r0, r0 + (r1 - r0) * .3 if frame else r1, 2.6, 16 if frame else KH, 5.8, 12, 4, hole, st, gap=.35, bevel=.8, vary=.24, swell=lambda t: 1.4 * math.sin(math.pi * t))
        if not frame:                         # painted ring at the foot, as on the roofs
            for i, (p, o, d) in enumerate(ring(34, 27.6, 3)):
                if not 208 < math.degrees(math.atan2(o.y, o.x)) % 360 < 242:
                    box("red" if i % 2 else "yellow", p - d * 2.4 - o * 2, o * 2.6, UP * 3, d * 4.8, .4, .1, vary=.1)
        for p, o, d in ring(13, 25, 0, 6, 366):
            if not 205 < math.degrees(math.atan2(o.y, o.x)) % 360 < 245:
                box("orange", p + UP * 9 - d * 1.4, o * .1 + V((0, 0, 2.6)), d * 2.8, o * 9 - UP * 8, .6, .3, vary=.2)
        if frame:
            for w in range(0, 360, 60):
                tube("orange", (polar(w, 24), polar(w, 12, KH + 8)), 1.6, 8, "pale")
            tube("orange", [polar(w * 30, 16.8, KH - 10) for w in range(13)], 1.4, 7)
        else:
            lathe("dark", [(24, 0), (17.5, KH)], 24, vary=0)
            for p, o, d in ring(9, 20.6, KH - 5, 14, 374):
                tube("wood", (p - o * 2, p + o * 4), 1.3, 7, "orange")
            tube("orange", [polar(w * 9, 20.4, KH + 1) for w in range(41)], 1.8, 7, wobble=.02)
            for i, (p, o, d) in enumerate(ring(26, 19.4, KH + 2.4)):
                box("red" if i % 2 else "yellow", p - d * 2.2 - o, o * 2.2, UP * 3, d * 4.4, .4, .1, vary=.1)
            tube("orange", [polar(w * 9, 18.8, KH + 6.4) for w in range(41)], 1.4, 7, wobble=.02)
            lump = lambda w, i: .8 * noise.noise((math.cos(w) * 3, math.sin(w) * 3, i * .7)) * (i < 6)
            cap = [(18, KH + 6), (18.2, KH + 9.5), (17.4, KH + 13), (15.6, KH + 16), (13, KH + 18.4), (10, KH + 20)]
            black = [1, 1, .92, .74, .42, .2]
            lathe("clay", cap, 48, lump, vary=0, shade=[max(.12, min(1, black[i] + .3 * noise.noise((math.cos(j * .131) * 3, math.sin(j * .131) * 3, i * .9)) * (0 < i))) for i in range(6) for j in range(48)])
            drum("mud", 10.5, 9.5, KH + 18.5, KH + 23, 4.5, 6, 3, tints=[(.6, .55, .5), (.42, .38, .36), (.75, .7, .62)], round_=True)
            lathe("dark", [(9.4, KH + 21), (.1, KH + 21)], 14, vary=0)
            heap("ember", 0, 0, 5, .8, 1.5, 18, KH + 20.4)
            o = polar(225)
            mouth(o * 26.4 + UP * 1.5, o.xy, 14, 19, "sand", "dark", "ember", 9, 4.4, 5, [(.8, .7, .6), (.55, .48, .42), (.95, .9, .85)])
            for s in (-1, 1):                 # draught holes
                p = polar(225 + s * 40, 23, 24)
                o = polar(225 + s * 40)
                d = V((-o.y, o.x, 0))
                box("dark", p - d * 1.8 + o * .4, o * 1.6, UP * 4.6, d * 3.6, .2, .1, vary=0)
    if not frame:
        heap("coal", 28, -23, 13, 9, 2.5, 120)
        basket("orange", "wood", 14, -16, 5, 7)
        heap("coal", 14, -16, 3.4, 2, 1.8, 14, 6.5)
        logs("wood", "orange", (-31, 41, 0), (21, 0, 0), (0, 1, 0), UP, 3, 2, 3.1, [(1, 1, 1), (1.3, 1.1, 1), (.7, .6, .6)])


# ---- III, Asians -----------------------------------------------------------------------------------------------------

def swung(W, D, H, R, over, sag=5, up=7):
    """A slope that hangs through and whose corners rise: place(side, q, t), q along the ridge, t from it down."""
    k = R / (W / 2)
    peak = H + R + 2

    def place(s, q, t, lift=0):
        rise = up * abs(2 * q - 1) ** 2.4
        return V((W / 2 + s * (W / 2 + over) * t, -over + (D + 2 * over) * q, peak - (R + over * k * .55) * t - sag * 4 * t * (1 - min(t, 1)) + rise + lift))
    return place, peak


def round_tiles(mat, under, place, tints, columns, rows):
    """Bent tiles in columns that run down the slope."""
    for s in (-1, 1):
        for i in range(columns):
            for j in range(4):
                q0, q1 = i / columns, (i + 1) / columns
                piece(under, [place(s, q, t, -.8) for q, t in ((q0, j / 4), (q1, j / 4), (q1, (j + 1) / 4), (q0, (j + 1) / 4))], [(0, 1, 2, 3)], vary=0)
            for row in range(rows):
                q, t = (i + .5) / columns, (row + .55) / rows
                a = place(s, q, t)
                e = place(s, (i + 1) / columns, t) - place(s, i / columns, t)
                d = place(s, q, (row + 1) / rows) - place(s, q, row / rows)
                n = e.cross(d).normalized()
                n = n if n.z > 0 else -n
                rock(mat, a + n * r(.2, .7), (e.length * .5, 2.0, d.length * r(.56, .74)), .78, .26, (e, n, d + n * 1.2), tint=rnd.choice(tints), vary=.3)


def swung_roof(W, D, H, R, over, columns, rows, tints, sag=5, up=7, tile="tile"):
    place, peak = swung(W, D, H, R, over, sag, up)
    round_tiles(tile, "dark", place, tints, columns, rows)
    for s in (-1, 1):
        for q, m in ((-.015, -1), (1.015, 1)):    # boards along the gable, their tips rise
            pts = [place(s, q, t / 8, .8) for t in range(9)]
            pts.append(pts[-1] + V((s * 4, 0, 1.6)))
            pts.append(pts[-1] + V((s * 2.4, 0, 3)))
            tube("gilt", pts, [1.9] * 9 + [2, 1.6], 8, wobble=.05)
        tube("timber", [place(s, q / 10, 1.0, -1.4) for q in range(11)], 1.2, 7, wobble=.05)
    pts = [place(0, q / 12, 0, 1.6) for q in range(13)]
    pts = [pts[0] + V((0, -6, 7)), pts[0] + V((0, -3.4, 2.6))] + pts + [pts[-1] + V((0, 3.4, 2.6)), pts[-1] + V((0, 6, 7))]
    tube("gilt", pts, [1.8, 2.2] + [2.3] * 13 + [2.2, 1.8], 9, wobble=.04)
    for q in (0, 5, 11):                      # caps on the ridge
        box("timber", pts[2 + q] - V((2.6, 1.6, 1.4)), (5.2, 0, 0), (0, 3.2, 0), (0, 0, 4.6), .7, .3)
    return peak


def asian3(frame):
    """A timbered house with cream panels under a swung roof of mossy tiles, a lattice door to the left; before its gable a
    kiln of plaster on a stone foot, a red shed full of logs behind."""
    material("timber", [(50, 20, 8), (114, 54, 22), (182, 106, 54)], (.7, .7, .07), 5, (.3, .7), .7)
    material("gilt", [(86, 34, 6), (164, 80, 20), (240, 162, 58)], (.7, .7, .07), 4, (.3, .7), .5)
    material("tile", [(28, 38, 24), (100, 116, 76), (212, 220, 172)], (.3, .3, .2), 4, (.25, .75), .5)
    material("cream", [(168, 146, 110), (224, 206, 170), (250, 238, 210)], (.3, .3, .3), 6, (.25, .65), .3)
    material("lattice", [(110, 74, 10), (170, 122, 28), (214, 168, 60)], (.6, .6, .1), 4, (.3, .7), .4)
    material("maroon", [(56, 10, 14), (126, 34, 36), (188, 74, 66)], (.7, .7, .07), 5, (.3, .7), .7)
    material("stone", [(44, 46, 38), (116, 118, 100), (200, 202, 180)], (.35, .35, .35), 7, (.3, .7), 1.0)
    material("plaster", [(56, 42, 28), (136, 110, 76), (214, 188, 142)], (.22, .22, .22), 9, (.3, .7), 1.1)
    material("straw", [(130, 96, 16), (222, 180, 62), (255, 232, 130)], (.6, .6, .07), 3, (.25, .7), .2)
    material("cut", [(150, 96, 48), (232, 184, 116)], (.6, .6, .6), 4, (.3, .7), .3)
    moss = [(1, 1, 1), (1.2, 1.18, 1.14), (.7, .74, .72), (1.15, 1.08, .7), (.84, .95, .74), (.84, .92, 1.05), (.46, .5, .5), (1.45, 1.42, 1.25), (.6, .62, .5)]
    W, D, H, R = 42, 58, 42, 23
    P = lambda a, b, q=2.0, m="timber": beam(m, a, b, q)

    def timbered(W, D, H, posts_x, posts_y, panel, rails):
        for x in posts_x:
            for y in (0, D):
                P((x, y, 0), (x, y, H + 1), 3 if x in (0, W) else 1.9)
        for y in posts_y:
            for x in (0, W):
                P((x, y, 0), (x, y, H + 1), 1.9)
        for a, b in around(0, 0, W, D):
            for z in rails:
                P((*a, z), (*b, z), 1.5)
        if frame:
            return
        core("dark", 2, 2, W - 2, D - 2, 0, H)
        for a, b in around(0, 0, W, D):
            if panel == "cream":
                poly(panel, [(*a, 10), (*b, 10), (*b, H), (*a, H)])
                u, v = V((*a, 0)), V((*b, 0))
                d = (v - u).normalized()
                fieldstones("stone", a, b, 0, 10, 4, 2, tints=[(1.1, 1.1, 1.1), (.8, .8, .8), (1.4, 1.35, 1.3)])
            else:
                planks(panel, (*a, 0), (0, 0, H), V((*b, 0)) - V((*a, 0)), max(4, round((V(b) - V(a)).length / 3.6)), 1, [(1, 1, 1), (.75, .7, .7), (1.2, 1.1, 1)], .8, .2)
    timbered(W, D, H, (0, 21, W), (18.5, 37.5), "cream", (10, 27, H) if not frame else (H,))
    if not frame:                             # lattice door to the left, lattice window in the gable
        box("lattice", (-2.4, 20, 1), (2, 0, 0), (0, 16, 0), (0, 0, 28), .4, .2, vary=0)
        for y in (20, 25.2, 30.4, 35.4):
            box("lattice", (-3.4, y - .4, 1), (1.2, 0, 0), (0, 1.4, 0), (0, 0, 28), .3, .1, tint=(1.3, 1.25, 1.1), vary=0)
        for z in (1, 8, 15, 22, 28):
            box("lattice", (-3.4, 20, z), (1.2, 0, 0), (0, 0, 1.4), (0, 16, 0), .3, .1, tint=(1.3, 1.25, 1.1), vary=0)
        for i in range(3):
            box("timber", (-13 + i * 4, 17, i * 1.6), (3.8, 0, 0), (0, 0, 1.4), (0, 22, 0), .4, .3, tint=(1.3, 1.1, 1))
        for y in (0, D):
            poly("cream", [(0, y, H), (W, y, H), (W / 2, y, H + R)] if y == 0 else [(W, y, H), (0, y, H), (W / 2, y, H + R)])
            P((W / 2, y, H), (W / 2, y, H + R), 1.5)
            P((W * .24, y, H + 9), (W * .76, y, H + 9), 1.3)
            for i in range(7):                # heads of the beams
                box("gilt", (W * (i + .5) / 7 - 1.5, y - 4 if y == 0 else y + 1, H - 2.4), (3, 0, 0), (0, 3, 0), (0, 0, 3), .5, .2)
        swung_roof(W, D, H, R, 7, 15, 10, moss)
    else:
        place, peak = swung(W, D, H, R, 7)
        for q in (.05, .35, .65, .95):
            for s in (-1, 1):
                tube("timber", [place(s, q, t / 6) for t in range(7)], 1.8, 8, "cut")
        for s in (-1, 1):
            for t in (.5, .95):
                tube("timber", [place(s, q / 8, t, 1) for q in range(9)], 1.4, 8, "cut")
        tube("timber", [place(0, q / 10, 0, 2) for q in range(11)], 2.2, 8)
    # the shed for the logs, open to the left
    with at(5, D + 9):
        w, d, h = 25, 27, 21
        for x in (0, w):
            for y in (0, d):
                P((x, y, 0), (x, y, h), 2)
        for x in (0, w):
            P((x, -4, h), (x, d + 4, h), 1.6)
        for y in (0, d):
            P((0, y, h), (w, y, h), 1.6)
        if not frame:
            for y in (0, d):
                planks("maroon", (0, y, 0), (0, 0, h), (w, 0, 0), 7, 1, None, .8)
            planks("maroon", (w, 0, 0), (0, 0, h), (0, d, 0), 8, 1, None, .8)
            piece("maroon", [(0, 0, h), (w, 0, h), (w / 2, 0, h + 12)], [(0, 1, 2)], tint=(.8, .75, .75))
            for s in (-1, 1):
                a = V((w / 2, -5, h + 14))
                planks("maroon", a, (s * (w / 2 + 6), 0, -14.5), (0, d + 10, 0), 11, 1.3, [(1, 1, 1), (.7, .66, .66), (1.3, 1.1, 1.05), (.85, .8, .8)], .8, 1.4)
                for t in (.35, .8):
                    tube("timber", (a + V((s * (w / 2 + 6) * t, -2.5, 2.2 - 14.5 * t)), a + V((s * (w / 2 + 6) * t, d + 12.5, 2.2 - 14.5 * t))), 1.3, 7, "cut")
            tube("gilt", ((w / 2, -8, h + 17.4), (w / 2, -4, h + 16), (w / 2, d + 4, h + 16), (w / 2, d + 8, h + 17.4)), 2, 8, "cut")
        logs("timber", "cut", (-3, 4, 0), (w, 0, 0), (0, 1, 0), UP, 3, 3, 3.3, [(1.1, 1, .9), (.9, .8, .8)])
    # the kiln
    with at(8, -30, scale=.9):
        grey = [(1, 1, 1), (.8, .82, .8), (1.15, 1.14, 1.08), (.92, .98, .85)]
        hole = lambda w, z: 212 < w < 242
        drum("stone", 23, 23, 0, 17, 5.7, 9, 5, hole, grey)
        cap = [(22, 16), (22.4, 20), (21, 26), (17.6, 31), (12.6, 34.5), (7, 36)]
        if frame:
            for w in range(0, 180, 45):
                bent("timber", polar(w, 21, 8), (0, 0, 33), polar(w + 180, 21, 8), 1.6, caps="cut")
            tube("timber", [polar(w * 30, 19, 20) for w in range(13)], 1.3, 7)
        else:
            lathe("dark", [(20, 0), (20, 13)], 24, vary=0)
            lump = lambda w, i: .9 * noise.noise((math.cos(w) * 2.4, math.sin(w) * 2.4, i * .8))
            n = 48
            smoke = []
            for q, z in cap:
                for j in range(n):
                    w = 360 * j / n
                    smoke.append(1 - .75 * max(0, 1 - abs(w - 227) / 26) * (1 if z > 15 else .8) - (.35 if z > 30 else 0))
            lathe("plaster", [(q - 1, z) for q, z in cap], n, lump, vary=0, shade=[.6 * q for q in smoke])
            clods("plaster", cap, 4.9, 1.8, [(1, 1, 1), (.8, .76, .72), (1.15, 1.1, 1.02), (.9, .8, .66), (.62, .56, .52), (.95, 1, .84)], None, .3, .95, .4)
            for w in range(0, 360, 45):
                if abs(w - 225) > 5:
                    tube("timber", [polar(w, q + .6, z) for q, z in cap[:5]], [1.9, 1.9, 1.8, 1.7, 1.5], 7, wobble=.05)
            tube("timber", [polar(w * 9, 23.2, 17.4) for w in range(41)], 1.9, 7, wobble=.05)
            tube("gilt", [polar(w * 12, 13.6, 35) for w in range(31)], 1.6, 7, wobble=.05)
            with at(3, 3):
                sooty = [(1, 1, 1), (.8, .82, .84), (1.15, 1.14, 1.12), (.62, .62, .62)]
                for a, b in around(-7, -7, 7, 7):
                    ashlar("stone", a, b, 29, 54, 5, 7, 3, tints=sooty, bevel=.7)
                    ashlar("stone", (V(a) * 1.22).xy, (V(b) * 1.22).xy, 54, 58, 4, 7, 4, tints=[(.42, .4, .4), (.55, .52, .5), (.32, .3, .3)], bevel=.7)
                core("dark", -5, -5, 5, 5, 29, 55.5)
            o = polar(227)
            mouth(o * 23.4, o.xy, 13, 18, "stone", "dark", "ember", 9, 4.4, 5, grey)
    if not frame:
        heap("coal", -19, -20, 12, 9.5, 2.9, 95)
        for _ in range(9):                    # lumps that rolled away
            w, q = r(150, 300), r(12, 17)
            rock("coal", polar(w, q) + V((-19, -20, .8)), (r(1, 1.9), r(1, 1.7), r(.8, 1.4)), .6, .5)

        def bale(a, b, q):
            a, b = V(a), V(b)
            tube("straw", (a, b), q, 12, "coal", .05, vary=.15)
            for t in (.15, .5, .85):
                p, d = a.lerp(b, t), (b - a).normalized()
                s = d.cross(UP).normalized()
                tube("timber", [p + (s * math.cos(w * math.pi / 6) + UP * math.sin(w * math.pi / 6)) * (q + .3) for w in range(13)], .7, 5, wobble=0)
        for x, z in ((0, 3.8), (8, 3.8), (4, 10.6)):
            bale((36 + x, -20, z), (36 + x, -8, z), 3.8)


# ---- III, Amazons ----------------------------------------------------------------------------------------------------

def amazon3(frame):
    """Two round bodies of bent boughs grown together: a hut of field stones under a roof of wide straw strips, and the
    clamp, a ribbed dome filled with sods, an iron ring for the smoke on top."""
    material("bough", [(70, 24, 6), (166, 80, 24), (232, 140, 58)], (.6, .6, .07), 5, (.3, .7), .6)
    material("plum", [(50, 10, 10), (112, 34, 30), (170, 76, 62)], (.6, .6, .07), 5, (.3, .7), .6)
    material("stone", [(96, 92, 88), (200, 196, 188), (255, 252, 246)], (.3, .3, .3), 7, (.28, .68), .8)
    material("straw", [(116, 66, 4), (212, 146, 26), (255, 216, 92)], (.6, .6, .06), 4, (.25, .7), .4, crevice=1.2)
    material("sod", [(24, 24, 8), (84, 80, 28), (152, 146, 62)], (.4, .4, .4), 7, (.3, .7), 1.1)
    material("cut", [(150, 96, 48), (240, 192, 120)], (.6, .6, .6), 4, (.3, .7), .3)
    material("leaf", [(8, 80, 10), (34, 150, 24), (120, 214, 60)], (.3, .3, .3), 2, (.3, .7), 0, crevice=.6)
    material("red", [(150, 20, 14), (206, 48, 30)], (.4, .4, .4), 3)
    material("blue", [(40, 50, 120), (100, 110, 190)], (.4, .4, .4), 3)
    grey = [(1, 1, 1), (.85, .85, .9), (1.1, 1.08, 1), (.95, .9, .82)]

    def band(q, z, n):
        """Triangles in two colours between two hoops."""
        for i, (p, o, d) in enumerate(ring(n, q, z)):
            for m, s in (("red", 1), ("blue", -1)):
                b = p + d * (math.pi * q / n if s < 0 else 0)
                w = math.pi * q / n
                piece(m, [b - d * w * .9 + UP * (0 if s > 0 else 5.4), b + d * w * .9 + UP * (0 if s > 0 else 5.4), b + UP * (5.4 if s > 0 else 0)], [(0, 1, 2)], vary=.1)

    def cap_(q, z, top, belly, count, ribs, strips):
        """A roof of strips that run down from the tip, ribs over them."""
        place = cone(1.5, q, top, z, belly)
        lathe("dark", [(max(.1, place(0, t)[0].x - .8), place(0, t)[0].z - .8) for t in (0, .25, .5, .75, .98)], 30, vary=0)
        for row, (t0, t1) in enumerate(((.55, 1.03), (.22, .72), (0, .36))):
            n = max(8, round(count * (t1 * .85 + .1)))
            for i in range(n):
                a = (i + r(.0, .3)) / n
                p, _, o = place(a, t0)
                e, _, _ = place(a + r(-.006, .006), t1 + r(-.04, .04))
                d = e - p
                side = d.cross(o).normalized()
                w1 = 2 * math.pi * (V((e.x, e.y, 0)).length) / n * .46
                w0 = 2 * math.pi * (V((p.x, p.y, 0)).length) / n * .5
                u = o * (.4 + row * .5 + r(0, .8))
                piece("straw", [p - side * w0 + u, p + side * w0 + u, e + side * w1 + u * 1.4, e - side * w1 + u * 1.4, p + u + o * .8, e + u * 1.4 + o * .9], [(0, 4, 5, 3), (4, 1, 2, 5)],
                      [side, o, d], p, tint=rnd.choice(strips), vary=.28)
        for i in range(ribs):
            w = (i + .3) / ribs
            for dw, m in ((-.011, "plum"), (.011, "bough")):
                pts = [place(w + dw * (1.5 - t * .5), t)[0] + place(w, t)[2] * 2.6 for t in (0, .2, .4, .6, .8, .96)]
                o = V((math.cos(2 * math.pi * (w + dw)), math.sin(2 * math.pi * (w + dw)), 0))
                pts += [o * (q + 2.2) + UP * (z - 5), o * (q + 1.4) + UP * (z - 14), o * (q - .6) + UP * (z - 26), o * (q - 2.6) + UP * (z - 40), o * (q - 2.4) + UP * 0]
                if m == "bough" or not 262 < math.degrees(2 * math.pi * w) < 282:
                    tube(m, pts[:7] if 246 < math.degrees(2 * math.pi * w) < 292 else pts, 2.1 if m == "bough" else 1.7, 8, "cut", .05)
        for i in range(7):
            o = polar(i * 51)
            tube("bough", (UP * (top - 3) + o * 1.8, UP * (top + 7) + o * 2.8), 1.5, 7, "cut", .1)
        tube("straw", [polar(w * 30, 3.6, top + 1.5) for w in range(13)], 1.0, 6)

    def ribs_(q, H, n, turn, skip):
        for i in range(n):
            w = 360 * i / n + turn
            if skip(w % 360):
                continue
            for dw, m in ((-4.5, "plum"), (0, "bough"), (4.5, "plum")):
                o = polar(w + dw)
                bent(m, o * (q + (4.6 if m == "bough" else 3.8)), o * (q + 2.6) + UP * H * .55, o * (q + 2) + UP * H, 1.8 if m == "bough" else 1.3, caps="cut")

    with at(15, 11):
        q0, H = 23, 46
        door = lambda w, z: 252 < w < 288 and z < 25
        if not frame:
            lathe("dark", [(q0 - 2, 0), (q0 - 2, H + 5)], 24, vary=0)
        drum("stone", q0, q0, 0, 11 if frame else H - 4, 7, 9, 4, door, grey, True)
        if frame:
            ribs_(q0, H, 8, 5, lambda w: 255 < w < 285)
        for z in (H - 3, H + 4):
            tube("plum", [polar(w * 12, q0 + 2, z) for w in range(31)], 1.4, 8, wobble=.05)
        if frame:
            for i in range(8):
                bent("bough", polar(45 * i, q0 + 6, H + 2), polar(45 * i, q0 * .6, H + 16), polar(45 * i, 1.5, H + 31), 1.7, caps="cut")
        else:
            band(q0 + 2.4, H - 2, 14)
            cap_(q0 + 7, H + 4, H + 34, -2.6, 62, 8, [(.95, .92, .8), (.6, .5, .36), (1.08, 1.02, .75), (.4, .32, .24), (.85, .74, .42)])
            o = polar(270)
            d = V((-o.y, o.x, 0))
            for s, m in ((10, "bough"), (7.6, "plum")):
                pts = [o * (q0 + 3) + d * (s * 1.02 * math.cos(math.radians(w))) + UP * (13 + (s * 1.5) * math.sin(math.radians(w))) for w in range(-40, 221, 20)]
                tube(m, [pts[0] - UP * 8 + d * 2] + pts + [pts[-1] - UP * 8 - d * 2], 2.2 if m == "bough" else 1.4, 8, "cut", .05)
            for z, half in ((0, 6), (7, 7), (14, 7), (20, 5)):
                poly("dark", [o * (q0 + 1.4) - d * half + UP * z, o * (q0 + 1.4) + d * half + UP * z, o * (q0 + 1.4) + d * half * .9 + UP * (z + 7), o * (q0 + 1.4) - d * half * .9 + UP * (z + 7)])
            leaves("leaf", [polar(r(180, 360), q0 + 3.5, H + r(-6, -3)) for _ in range(60)], 2.8, [(1, 1, 1), (.7, .9, .6)])
    with at(-24, 20):
        q0 = 25
        cap = [(q0, 0), (q0 + 1, 9), (q0 - .5, 18), (q0 - 4, 27), (q0 - 9, 34), (q0 - 14.5, 38)]
        hole = lambda w, z: 224 < w < 262 and z < 20
        for p, o, d in ring(18, q0 + 1.5):
            if not 226 < math.degrees(math.atan2(o.y, o.x)) % 360 < 260:
                rock("stone", p + UP * 3, (4.6, 3.8, 4), .7, .3, (d, o, UP), tint=rnd.choice(grey))
        if not frame:
            lathe("dark", [(q - 1.5, z) for q, z in cap], 24, vary=0)
            turf("sod", cap, 6.8, [(1, 1, 1), (.75, .8, .6), (1.35, 1.0, .75), (1.3, .85, .55), (.7, 1, .5), (.5, .45, .4)], 2.2, .34, hole)
        for i in range(9):
            w = 40 * i + 3
            if 226 < w < 260:
                continue
            for dw, m in ((-4, "plum"), (0, "bough"), (4, "plum")):
                tube(m, [polar(w + dw * (q0 / max(q, 8)) ** .3, q + (2.2 if m == "bough" else 1.4), z) for q, z in cap], [2, 2, 1.9, 1.8, 1.7, 1.6] if m == "bough" else [1.3] * 6, 8, "cut", .05)
        if frame:
            tube("bough", [polar(w, q0 - 1, 25) for w in range(262, 262 + 325, 12)], 1.5, 8, "cut", .05)
        else:
            lathe("iron", [(10.5, 36.5), (11.5, 39.5), (10.5, 44), (8.3, 43.5), (8.3, 38)], 24)
            for w in range(0, 360, 45):
                rock("iron", polar(w, 11.4, 41), (1.2, 1.2, 1.2), 1, 0)
            lathe("dark", [(9, 41), (.1, 41)], 14, vary=0)
            heap("ember", 0, 0, 6, 1.4, 1.6, 20, 40.3)
            o = polar(243)
            d = V((-o.y, o.x, 0))
            for z in range(4):
                poly("dark", [o * (q0 + 1.6) + d * 8 + UP * z * 5, o * (q0 + 1.6) - d * 8 + UP * z * 5, o * (q0 + 1.6) - d * (8 - z) + UP * (z + 1) * 5, o * (q0 + 1.6) + d * (8 - z) + UP * (z + 1) * 5])
            for s, m in ((9.4, "bough"), (7.4, "plum")):
                bent(m, o * (q0 + 4) - d * s, o * (q0 + 3) + UP * (s * 2.6), o * (q0 + 4) + d * s, 2.1 if m == "bough" else 1.2, 12, caps="cut")
            fire("ember", o * (q0 + 2.4), o, 14, 20, 30)
    if not frame:
        heap("coal", -8, -20, 10, 7.5, 2.4, 75)
        logs("bough", "cut", (32, -24, 0), (0, 18, 0), (1, 0, 0), UP, 3, 2, 3.2, [(1.1, 1, 1), (.8, .7, .7)])
        leaves("leaf", [polar(r(120, 330), r(25, 28), r(0, 3)) + V((-23, 25, 0)) for _ in range(30)], 2.8, [(1, 1, 1), (.7, .9, .6)])


TRIBES = dict(roman4=(roman4, (236, 200), (112, 162), LIGHT4), mayan4=(mayan4, (290, 256), (134, 200), LIGHT4), trojan4=(trojan4, (250, 224), (100, 162), LIGHT4),
              egypt3=(egypt3, (200, 176), (70, 140), LIGHT3), asian3=(asian3, (200, 176), (84, 132), LIGHT3), amazon3=(amazon3, (170, 150), (74, 116), LIGHT3))

if __name__ == "__main__":
    args = sys.argv[sys.argv.index("--") + 1:]
    out, tribe, what = args[:3]
    times, samples = int(args[3]) if len(args) > 3 else 4, int(args[4]) if len(args) > 4 else 24
    make, size, corner, travel = TRIBES[tribe]
    reset()
    seed(11)
    common()
    make(what == "frame")
    os.makedirs(out, exist_ok=True)
    picture(out, f"{tribe}-{what}", size, corner, travel, times, samples)
