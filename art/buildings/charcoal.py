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
    material("ember", [(110, 10, 0), (236, 74, 4), (255, 190, 60)], (.6, .6, .6), 3, (.35, .7), 0, glow=1.1, crevice=0)
    material("dark", [(6, 5, 5), (14, 10, 8)], bump=0, crevice=0)
    material("grass", [(20, 62, 8), (58, 128, 16), (120, 178, 40)], (.4, .4, .1), 2, (.3, .7), 0, crevice=.4)
    material("iron", [(40, 46, 56), (104, 114, 128), (196, 206, 216)], (.25, .25, .25), 4, (.3, .7), .25, .35, .55, crevice=.8)


# ---- IV, Romans ------------------------------------------------------------------------------------------------------

def roman4(frame):
    """A stone house with a roof of coloured boards as the smelters have it; in its corner the clamp: a double row of
    standing logs held by an iron band, sods above, a stone ring for the smoke."""
    material("stone", [(52, 46, 40), (118, 108, 92), (194, 184, 162)], (.3, .3, .3), 8, (.3, .7), 1.0)
    material("beam", [(74, 36, 4), (156, 88, 14), (216, 140, 36)], (.7, .7, .06), 6, (.3, .7), .6)
    material("board", [(84, 48, 10), (190, 130, 32), (250, 204, 92)], (.9, .9, .05), 6, (.3, .68), .7)
    material("bark", [(60, 18, 8), (146, 58, 28), (212, 118, 66)], (.7, .7, .07), 7, (.3, .7), 1.0)
    material("cut", [(150, 100, 52), (240, 206, 140)], (.6, .6, .6), 4, (.3, .7), .3)
    material("earth", [(26, 16, 8), (86, 58, 28), (158, 118, 62)], (.4, .4, .4), 8, (.3, .7), 1.2)
    material("slab", [(110, 94, 56), (180, 162, 112), (226, 210, 164)], (.4, .4, .4), 8, (.3, .7), .7)
    warm = [(1, 1, 1), (1.14, 1.02, .88), (.8, .8, .86), (.92, .98, .9), (1.15, 1.12, 1.05)]
    gold = [(1, .92, .62), (1.05, .76, .32), (.95, .97, 1.1), (.48, .2, .12), (.58, .27, .16), (1.1, .85, .4), (.8, .56, .3)]
    W, D, H, R = 54, 62, 42, 28
    top = 14 if frame else H
    door = lambda q, z: 21 < q < 39 and z < 30
    core("dark", 2.5, 2.5, W - 2.5, D - 2.5, 0, top - 1)
    for a, b, s in (((0, D), (0, 0), None), ((0, 0), (W, 0), door), ((W, 0), (W, D), None), ((W, D), (0, D), None)):
        ashlar("stone", a, b, 0, top, 6, 11, 4, s, warm)
    B = lambda a, b, q=2.4: beam("beam", a, b, q)
    for x, y in ((0, 0), (W, 0), (0, D), (W, D)):
        B((x, y, 0), (x, y, H + 1), 3)
    for x in (0, W):
        B((x, -5, H), (x, D + 5, H), 2.6)
    for y in (0, D):
        B((-3, y - 1, H), (W + 3, y - 1, H), 2.4)
    for x in (21, 39):
        B((x, -2, 0), (x, -2, 31), 2.2)
    B((18, -2, 31), (42, -2, 31), 2.4)
    over = 7
    k = R / (W / 2)
    peak = H + R + 3
    for y in (-over, D + over, *((D * .33, D * .66) if frame else ())):
        for s in (-1, 1):
            B((W / 2 + s * (W / 2 + over), y, H + 3 - over * k), (W / 2, y, peak), 2.2)
    B((W / 2, -over - 3, peak + 1), (W / 2, D + over + 3, peak + 1), 2.6)
    for y in (0, D):
        B((W / 2, y - 1, H), (W / 2, y - 1, peak - 2), 2)
    if not frame:
        gx = lambda z: (peak - 3 - z) / k
        for y, m in ((0, 1), (D, -1)):
            for i in range(5):
                z0, z1 = H + 1 + i * (R - 4) / 5, H + 1 + (i + 1) * (R - 4) / 5
                ashlar("stone", (W / 2 - m * gx(z0), y), (W / 2 + m * gx(z0), y), z0, z1, 6, 10, 3, tints=warm)
        for s in (-1, 1):
            a = V((W / 2, -over + 1, peak))
            down = V((s * (W / 2 + over + 2), 0, -(R + (over + 2) * k)))
            planks("board", a, (0, D + 2 * over - 2, 0), down, 9, 1.6, gold, .8, 1.6, 1, vary=.2, warp=1.2)
            for y in (D * .30, D * .72):
                B(a + V((s, y + over - 1, 1)), a + down + V((0, y + over - 1, 1)), 1.8)
            B(a + down * .97 + V((0, -2, 1)), a + down * .97 + V((0, D + 2 * over, 1)), 2)
        planks("board", (23, -1.5, 1), (0, 0, 28), (14, 0, 0), 4, 1.2, [(.5, .26, .13), (.62, .34, .17)], .5, .2)
        # a small roof over the logs
        for x in (W + 2, W + 22):
            B((x, 8, 0), (x, 8, 30 if x < W + 9 else 22), 1.9)
        planks("board", (W, 4, 33), (24, 0, -11), (0, 46, 0), 8, 1.4, gold, .8, 1.5, 1, warp=1)
        B((W + 22, 3, 22), (W + 22, 52, 22), 1.8)
    logs("bark", "cut", (W + 4, 10, 0), (0, 34, 0), (1, 0, 0), UP, 3 if frame else 2, 2 if frame else 4, 4)
    with at(-36, 36):
        drum("stone", 37, 36, 0, 6, 6, 9, 5, tints=warm, round_=True)
        if frame:
            split_logs("bark", "cut", 30, 33, 29, 0, 26, 3.6, skip=lambda w: 60 < w < 190 or 225 < w < 262)
            for w in (30, 120, 210, 300):
                B(polar(w, 30), polar(w, 3, 52), 2)
        else:
            hole = lambda w: 224 < w < 262
            lathe("dark", [(31, 0), (27, 26), (24, 32)], 24, vary=0)
            reds = [(1, 1, 1), (1.15, .95, .85), (.7, .62, .62), (.9, .8, .7)]
            split_logs("bark", "cut", 30, 34, 30, 0, 25, 4, reds, hole)
            split_logs("bark", "cut", 26, 28, 25, 20, 37, 3.6, reds, turn=5)
            cap = [(27, 33), (27, 38), (24.5, 44), (20.5, 49), (15.5, 53), (8, 56.5)]
            lathe("earth", [(q - 1.5, z) for q, z in cap], 40, vary=0, tint=(.35, .35, .3))
            clods("earth", cap, 5.6, 2.2, [(1, 1, 1), (.75, .7, .65), (1.15, 1.05, .9), (.7, .95, .4), (.62, .9, .36)])
            tube("iron", [polar(w * 9, 34.6, 15) for w in range(41)], 1.7, 6, wobble=.02)
            for w in range(0, 360, 20):
                rock("iron", polar(w, 36.2, 15), (1, 1, 1), 1, 0)
            drum("stone", 8.5, 7.5, 55, 64, 4.5, 6, 3, tints=warm, round_=True)
            lathe("dark", [(6, 60), (.1, 60)], 12, vary=0)
            heap("ember", 0, 0, 4, 1, 1.5, 12, 60)
            for w in range(0, 360, 36):
                grass("grass", *polar(w + 8, 34).xy, 6, 4)
            o = polar(243)
            mouth(o * 35.5, o.xy, 17, 21, "stone", "dark", "ember", 9, 5, 5, warm)
    if not frame:
        heap("coal", -20, -15, 14, 9, 2.8, 100)
        with at(-3, -13):
            basket("board", "beam", 0, 0, 6.5, 9)
            heap("coal", 0, 0, 4.5, 3, 2.2, 22, 8)
    for x, y in ((8, -18), (18, -10), (30, -20), (18, -28), (42, -13), (34, -8), (52, -20)):
        rock("slab", (x, y, .3), (r(4.5, 6.5), r(3.5, 5), 1.3), .7, .35, ((r(.6, 1), r(-.6, .6), 0), (0, 1, 0), UP), vary=.3)
    for x, y in ((W + 2, -3), (4, -5), (-70, 18), (-62, 4), (-74, 44), (W + 24, 4)):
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
    """A stepped block of cut stones with stairs and a painted frieze; on it the clamp of standing logs under clods, a
    stone ring for the smoke. Behind it a hut under shaggy straw."""
    material("stone", [(50, 40, 28), (156, 136, 104), (236, 220, 186)], (.4, .4, .4), 8, (.3, .7), 1.1)
    material("wood", [(38, 10, 6), (104, 36, 18), (170, 84, 48)], (.7, .7, .07), 6, (.3, .7), .9)
    material("straw", [(150, 108, 2), (246, 200, 16), (255, 246, 110)], (.4, .4, .12), 3, (.2, .6), 0, crevice=.45)
    material("paint", [(140, 16, 10), (214, 40, 20)], (.4, .4, .4), 4)
    material("jade", [(10, 84, 50), (40, 160, 90)], (.4, .4, .4), 4)
    material("rust", [(90, 30, 4), (170, 74, 14), (226, 124, 40)], (.4, .4, .4), 6)
    material("earth", [(24, 18, 14), (82, 64, 46), (160, 132, 98)], (.4, .4, .4), 8, (.3, .7), 1.2)
    material("clay", [(110, 44, 12), (190, 92, 34), (236, 150, 78)], (.3, .3, .3), 5, (.3, .7), .4)
    tan = [(1, 1, 1), (1.1, 1.02, .86), (.8, .78, .78), (.95, .95, .85), (1.14, 1.1, 1.04), (.9, .8, .68)]
    ys = [(1, 1, 1), (1.05, .95, .7), (.72, .62, .35), (.95, .85, .5), (1.12, 1.08, 1)]
    with at(8, 8):
        W, D, H, R = 52, 56, 40, 42
        tier("stone", -5, -5, W + 5, D + 5, 0, 5, 0, 5, 10, tan, 6, .9)
        if not frame:
            core("dark", 3, 3, W - 3, D - 3, 4, H)
        n = 10
        for i in range(n):
            q = i / n
            for a, b, gap in (((0, D), (0, 0), False), ((0, 0), (W, 0), True), ((W, 0), (W, D), False), ((W, D), (0, D), False)):
                if gap and .35 < q < .75 or frame and i % 3:
                    continue
                x, y = a[0] + (b[0] - a[0]) * q, a[1] + (b[1] - a[1]) * q
                tube("wood", ((x, y, 4), (x + r(-.6, .6), y + r(-.6, .6), H + 2)), 3.4 if i == 0 else 2.7, 8, "clay", .15, vary=.35)
        for z in (18, H - 5):
            for a, b in (((0, D), (0, 0)), ((W, 0), (W, D)), ((W, D), (0, D))) + ((((0, 0), (W, 0)),) if z > 20 else ()):
                o = V((b[1] - a[1], a[0] - b[0], 0)).normalized()
                tube("wood", (V((*a, z)) + o * 3, V((*b, z)) + o * 3), 1.5, 7, "clay")
        top, low, over, e = H + R, H - 5, 8, 8
        eaves = [(-over, -over), (W + over, -over), (W + over, D + over), (-over, D + over)]
        ridge = [V((W / 2, D / 2 - e, top)), V((W / 2, D / 2 + e, top))]
        ends = (ridge[0], ridge[0], ridge[1], ridge[1])
        tube("wood", (ridge[0] - V((0, 8, -3)), ridge[1] + V((0, 8, 3))), 2.8, 8, "clay")
        if frame:
            for (x, y), p in zip(eaves, ends):
                tube("wood", ((x, y, low), p), 2.4, 8, "clay")
            for t in (.35, .7):
                c = [V((x, y, low)).lerp(p, t) for (x, y), p in zip(eaves, ends)]
                for a, b in zip(c, c[1:] + c[:1]):
                    tube("wood", (a, b), 1.7, 8, "clay")
        for a, b, c, d in ((eaves[3], eaves[0], ridge[1], ridge[0]), (eaves[0], eaves[1], ridge[0], ridge[0]), (eaves[1], eaves[2], ridge[0], ridge[1]), (eaves[2], eaves[3], ridge[1], ridge[1])):
            a, b = V((*a, low)), V((*b, low))
            fall = (a + b) / 2 - (c + d) / 2
            nn = (b - a).cross(fall).normalized()
            nn = nn if nn.z > 0 else -nn

            def place(s, t, a=a, b=b, c=c, d=d, nn=nn, fall=fall):
                p, q = c.lerp(d, s), a.lerp(b, s)
                return p.lerp(q, t) + nn * 2 * math.sin(math.pi * t), (q - p).normalized().lerp(fall.normalized(), .4).normalized(), nn
            length = lambda t, a=a, b=b, c=c, d=d: (d - c).length + ((b - a).length - (d - c).length) * t
            if frame:
                straw("straw", lambda s, t: place(s, .74 + .26 * t), lambda t: length(.74 + .26 * t), 4, 12, 1.1, .6, ys, 1.6, .25)
            else:
                piece("straw", [a, b, d, c] if (d - c).length > .1 else [a, b, c], [(0, 1, 2, 3) if (d - c).length > .1 else (0, 1, 2)], tint=(.6, .5, .3))
                straw("straw", place, length, 14, 13, 1.1, .8, ys, 2.4, .28)
        if not frame:
            for (x, y), p in zip(eaves, ends):  # straw over the hips
                q = V((x, y, low))
                for _ in range(150):
                    t = r(0, .97)
                    o = V((x - W / 2, y - D / 2, 60)).normalized()
                    blade("straw", p.lerp(q, t) + o * 2, ((q - p).normalized() + V((r(-.3, .3), r(-.3, .3), 0))) * 12, 1.3, o, .6, tint=rnd.choice(ys), vary=.3)
            for _ in range(160):              # the ridge, tousled
                p = ridge[0].lerp(ridge[1], r(-.3, 1.3)) + UP * r(0, 2)
                blade("straw", p, V((r(-1, 1) * 10, r(-.4, .4) * 8, r(-5, 5))), 1.3, UP, .5, tint=rnd.choice(ys), vary=.3)
            for y in (D / 2 - 9, D / 2 + 9):
                for q, m in ((0, "paint"), (2.6, "jade"), (5.2, "paint")):
                    bent(m, (W / 2 - 5, y + q, top - 1), (W / 2, y + q, top + 7), (W / 2 + 5, y + q, top - 1), 1.5)
            planks("wood", (20, -1.5, 5), (0, 0, 29), (18, 0, 0), 5, 1.2, [(.8, .8, .8), (1.1, 1, 1)], .5, .2)
            for x in (18.5, 39.5):
                tube("wood", ((x, -2.6, 4), (x, -2.6, 35)), 2.2, 8, "clay")
    # the stepped block
    with at(-38, 26):
        S, Z = 37, 20
        tier("stone", -S - 4, -S - 4, S + 4, S + 4, 0, 5, 0, 5, 12, tan)
        tier("stone", -S, -S, S, S, 5, 14 if frame else Z - 5, 2, 5, 9, tan)
        if not frame:
            tier("stone", -S - 1, -S - 1, S + 1, S + 1, Z - 5, Z, 0, 5, 9, [mix(t, (1.15, 1.1, 1.05), .6) for t in tan])
            for side, turn in ((0, 0), (1, 90), (2, 180), (3, 270)):
                with at(turn=turn):
                    for i in range(8):        # the frieze
                        y = -30 + i * 60 / 7
                        if side == 0 and abs(y) < 13:
                            continue
                        box("rust", (-S - .2 + 1, y - 3.4, 6.4), (-1.1, 0, 0), (0, 6.8, 0), (0, 0, 7.4), .5, .2)
                        box("stone", (-S - .6 + .6, y - 1.9, 7.8), (-1.2, 0, 0), (0, 3.8, 0), (0, 0, 4.4), .5, .2, tint=(1.1, 1.05, .95))
                        box("jade" if i % 2 else "paint", (-S - 1.4, y - .8, 9), (-.8, 0, 0), (0, 1.6, 0), (0, 0, 2), .2, .1)
                    box("stone", (-S - 2, -S - 2, Z), (10, 0, 0), (0, 10, 0), (0, 0, 7), 1.6, .5, tint=tan[4])
            for i in range(4):                # stairs
                box("stone", (-S - 14 + i * 4, -9, 0), (4.6, 0, 0), (0, 18, 0), (0, 0, 5 + i * 5), 1, .4, tint=(1.2, 1.02, .62))
            for y in (-12.5, 9):
                box("stone", (-S - 13, y, 0), (13, 0, 0), (0, 3.6, 0), (0, 0, 10), 1.2, .5, tint=tan[4])
                box("stone", (-S - 7, y, 9), (8, 0, 0), (0, 3.6, 0), (0, 0, 11), 1.2, .5, tint=tan[0])
        b = 12 if frame else Z
        if frame:
            split_logs("wood", "clay", 24, 25, 22, b, b + 24, 3.6, skip=lambda w: 20 < w < 200)
        else:
            lathe("dark", [(23, b), (20, b + 20)], 24, vary=0)
            split_logs("wood", "clay", 28, 27, 24, b, b + 19, 3.6, [(1.3, 1.15, 1), (1, 1, 1), (.75, .65, .65), (1.6, 1.3, 1)], lambda w: 230 < w < 256)
            cap = [(24.5, b + 16), (24.5, b + 21), (22.5, b + 27), (18.5, b + 32.5), (13.5, b + 36.5), (7.5, b + 39)]
            lathe("earth", [(q - 1.5, z) for q, z in cap], 40, vary=0, tint=(.35, .35, .3))
            clods("earth", cap, 5.4, 2.2, [(1, 1, 1), (.75, .72, .7), (1.2, 1.1, .95), (1.05, .8, .6)])
            pts = [polar(w * 7.5, 26.4, b + 17) for w in range(49)]
            tube("straw", pts, 1.8, 7, wobble=.02, tint=(.8, .75, .6))
            drum("stone", 8.5, 9.5, b + 37, b + 45, 4, 6, 3, tints=tan)
            lathe("dark", [(7, b + 43), (.1, b + 43)], 12, vary=0)
            heap("ember", 0, 0, 5, 1, 1.5, 16, b + 42.5)
            o = polar(243)
            mouth(o * 26.5 + UP * b, o.xy, 13, 17, "stone", "dark", "ember", 9, 4.5, 5, tan)
    if not frame:
        heap("coal", 0, -20, 13, 9, 2.8, 100)
        for x, y, q in ((19, -14, 6.5), (13, -25, 5.5)):
            with at(x, y):
                lathe("clay", [(q * .5, 0), (q * .95, q * .5), (q, q * .9), (q * .75, q * 1.35), (q * .85, q * 1.5), (q * .6, q * 1.45), (.1, q * 1.2)], 18)
                heap("coal", 0, 0, q * .55, 2, 2, 14, q * 1.3)
        logs("wood", "clay", (44, -14, 0), (0, 14, 0), (1, 0, 0), UP, 3, 2, 3.8, [(1.4, 1.2, 1), (1, 1, 1)])
    for x, y in ((72, -4), (-84, 20), (-78, -10), (-82, 62), (30, -12), (68, 2), (-22, -22), (-46, -22)):
        grass("grass", x, y, 10, 10)


# ---- IV, Trojans -----------------------------------------------------------------------------------------------------

def trojan4(frame):
    """A whitewashed house with blue-grey corner stones under a roof of brushwood, vines on it; the clamp stands in a
    ring of blue stones on cobbles, bundles of twigs over the earth."""
    material("plaster", [(120, 112, 116), (206, 200, 200), (252, 248, 240)], (.16, .16, .16), 8, (.25, .6), .7)
    material("blue", [(46, 50, 72), (116, 122, 154), (196, 202, 224)], (.35, .35, .35), 8, (.3, .7), 1.0)
    material("rose", [(66, 48, 40), (150, 118, 98), (214, 184, 160)], (.35, .35, .35), 8, (.3, .7), 1.0)
    material("wood", [(48, 24, 8), (118, 68, 24), (180, 120, 56)], (.7, .7, .07), 6, (.3, .7), .9)
    material("twig", [(34, 16, 4), (108, 64, 20), (206, 154, 70)], (.4, .4, .12), 3, (.25, .7), 0, crevice=1.2)
    material("cut", [(150, 100, 52), (236, 196, 130)], (.6, .6, .6), 4, (.3, .7), .3)
    material("earth", [(24, 16, 10), (76, 54, 34), (140, 108, 70)], (.4, .4, .4), 8, (.3, .7), 1.2)
    material("tile", [(110, 26, 8), (196, 66, 24), (240, 124, 64)], (.35, .35, .35), 6, (.3, .7), .6)
    material("leaf", [(40, 66, 8), (110, 140, 24), (200, 206, 70)], (.3, .3, .3), 2, (.3, .7), 0, crevice=.7)
    W, D, H, R = 54, 66, 42, 30
    B = lambda a, b, q=2.0: tube("wood", (a, b), q, 8, "cut", .12)
    top = 20 if frame else H
    walls = (((0, D), (0, 0)), ((0, 0), (W, 0)), ((W, 0), (W, D)), ((W, D), (0, D)))
    blues = [(1, 1, 1), (.85, .85, .9), (1.12, 1.1, 1.08), (1, .95, .92)]
    for i, (a, b) in enumerate(walls):
        a, b = V((*a, 0)), V((*b, 0))
        if frame:
            ashlar("rose", a.xy, b.xy, 0, top - 6 * i % 13, 6, 10, 4)
        else:
            poly("plaster", [a, b, b + UP * H, a + UP * H])
        fieldstones("rose", a.xy, b.xy, 0, 7, 7, 4)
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
    if not frame:
        for y in (0, D):
            poly("plaster", [(0, y, H), (W, y, H), (W / 2, y, peak - 2)])
        B((W / 2, -2, H), (W / 2, -2, peak - 3), 2)
        browns = [(1, 1, 1), (1.15, 1.05, .8), (.62, .55, .5), (.8, .7, .5), (1.2, 1.15, .95)]
        for s in (-1, 1):
            a = V((W / 2, -over, peak + 1))
            down = V((s * (W / 2 + over + 3), 0, -(R + (over + 3) * k)))
            along = V((0, D + 2 * over, 0))
            poly("twig", [a, a + along, a + along + down, a + down], tint=(.3, .25, .2))
            straw("twig", slope(a, along, down), along.length, 12, 13, 1.1, .7, browns, 2.4, .2)
            for t in (.3, .72):
                tube("wood", (a + down * t + V((s * 1.5, 0, 2)), a + down * t + along + V((s * 1.5, 0, 2))), 1.3, 7, "cut", .2)
        for i in range(9):
            y = -over + 4 + i * (D + 2 * over - 8) / 8
            for s in (-1, 1):
                tube("wood", ((W / 2 - s * 4, y, peak + 6), (W / 2 + s * 8, y + r(-1, 1), peak - 6)), 1.3, 6, "cut", .2)
        # door with an arch of blue stones on the right wall
        mouth((30, -.5, 0), (0, -1), 17, 29, "blue", "dark", None, 11, 5, 6, blues)
        planks("wood", (23, -1.3, 1), (0, 0, 22), (14, 0, 0), 4, 1, [(.9, .9, .9), (1.1, 1, 1)], .5, .2)
        vine = []
        for i in range(120):
            q, z = r(0, 1), r(0, 1)
            vine.append((W - 1 - 9 * z * r(-.5, 1.4), -4 - r(0, 1.5), H * z * 1.15))
        for i in range(70):
            z = r(-.05, 1)
            vine.append((W / 2 + (W / 2 + over) * (1 - z) + 1, -over + r(-1, 9), H - over * k + (R + over * k) * z + 4))
        leaves("leaf", vine, 3.6, [(1, 1, 1), (.6, .8, .5), (1.25, 1.1, .8), (1.3, .7, .4)])
    # cobbles
    for i in range(110):
        p = V((r(-62, 30), r(-34, 2), 0))
        if (p.x + 16) ** 2 / 50 ** 2 + (p.y + 12) ** 2 / 24 ** 2 > r(.7, 1) or (p.x ** 2 + (p.y + 16) ** 2 < 150):
            continue
        rock("blue" if i % 3 else "rose", (p.x, p.y, .2), (r(3, 4.6), r(2.6, 4), 1.4), .75, .3, (polar(r(0, 90)), polar(r(90, 180)), UP), tint=(.8, .8, .78), vary=.3)
    # the clamp lies: logs in layers under earth and brushwood, held by a wall of blue stones at its end
    with at(-36, 2):
        q0, L, rise = 25, 58, 1.28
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
                straw("twig", place, L, 5, 10, 1.4, .55, browns, 1.6, .25)
                tube("wood", (arch(90 - s * 34, q0 + 4) + V((0, 1, 0)), arch(90 - s * 34, q0 + 4) + V((0, L - 1, 0))), 1.4, 7, "cut", .2)
            for y in (L * .3, L * .72):
                with at(0, y, arch(90).z - 1):
                    drum("plaster", 7.6, 7, 0, 8, 8, 7, 4, tints=[(.8, .78, .76), (.66, .64, .64), (.9, .88, .85)])
                    lathe("dark", [(5.4, 5.6), (.1, 5.6)], 12, vary=0)
                    heap("ember", 0, 0, 3.6, 1, 1.4, 12, 5.2)
    if not frame:
        heap("coal", 0, -16, 12, 9, 2.8, 95)
        with at(17, -17):
            lathe("tile", [(3, 0), (6, 4), (7, 8), (5, 12), (5.6, 13.5), (4, 13), (.1, 11)], 18)
            heap("coal", 0, 0, 3.6, 2, 1.9, 12, 12)
        logs("wood", "cut", (W + 10, 0, 0), (0, 36, 0), (1, 0, 0), UP, 3, 3, 3.9, [(1.1, 1.05, 1), (.85, .85, .85)])
        leaves("leaf", [(-36 + r(-29, -18), 2 + r(38, 60), r(2, 26)) for _ in range(90)], 3.6, [(1, 1, 1), (.6, .8, .5), (1.25, 1.1, .8), (1.3, .7, .4)])
    for x, y in ((W + 4, -8), (-68, 20), (-66, 0), (-68, 50), (W + 34, 4), (16, -6)):
        grass("grass", x, y, 9, 10)


# ---- III, Egyptians --------------------------------------------------------------------------------------------------

def egypt3(frame):
    """A tall round kiln of sandstone that narrows upwards, black with soot around its mouth; at it a low house with a
    golden rim, leaning door stones and logs under a mat of reeds."""
    material("sand", [(150, 78, 8), (226, 140, 32), (255, 196, 84)], (.22, .22, .22), 6, (.22, .72), .6)
    material("mud", [(96, 76, 50), (164, 138, 104), (214, 192, 156)], (.4, .4, .4), 8, (.3, .7), 1.0)
    material("wood", [(56, 18, 4), (132, 54, 14), (196, 100, 34)], (.7, .7, .07), 5, (.3, .7), .8)
    material("orange", [(140, 72, 6), (232, 146, 22), (255, 200, 70)], (.6, .6, .07), 5, (.3, .7), .5)
    material("reed", [(150, 110, 4), (236, 196, 16), (255, 242, 96)], (.6, .6, .07), 3, (.25, .7), .2)
    material("red", [(170, 10, 4), (226, 30, 12)], (.4, .4, .4), 3)
    material("yellow", [(220, 160, 0), (255, 224, 30)], (.4, .4, .4), 3)
    st = [(1, 1, 1), (1.05, .98, .85), (.9, .85, .78), (1.06, 1.04, 1), (.95, .86, .7)]
    W, D, H = 40, 44, 32
    lean = 5
    ring4 = lambda a, b, c, d: (((a, d), (a, b)), ((a, b), (c, b)), ((c, b), (c, d)), ((c, d), (a, d)))
    for a, b in ring4(-5, -5, W + 5, D + 5):
        ashlar("mud", a, b, 0, 3, 3, 11, 8, tints=st, bevel=.8)
    full = 12 if frame else H
    if not frame:
        q = lean + 1
        piece("dark", [(1, 1, 0), (W - 1, 1, 0), (W - 1, D - 1, 0), (1, D - 1, 0), (q, q, H - 2), (W - q, q, H - 2), (W - q, D - q, H - 2), (q, D - q, H - 2)],
              [(0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7), (4, 5, 6, 7)], vary=0)
    door = lambda m, z: 12 < m < 28 and z < 23
    for n, (a, b) in enumerate(ring4(0, 0, W, D)):
        for i in range(round(full / 5)):
            q = lean * i / (H / 5)
            u, v = V((*a, 0)), V((*b, 0))
            d = (v - u).normalized()
            o = V((d.y, -d.x, 0))
            ashlar("sand", (u + d * q - o * q).xy, (v - d * q - o * q).xy, 3 + i * 5, 3 + i * 5 + 5, 5, 10, 4, (lambda m, z, i=i: door(m + i, i * 5 + 5)) if n == 1 else None, st, gap=.3, bevel=.6, out=.6, vary=.14)
    H += 3
    if frame:
        for x, y in ((3, 3), (W - 3, 3), (3, D - 3), (W - 3, D - 3)):
            tube("orange", ((x, y, 0), (x + (W / 2 - x) * .15, y + (D / 2 - y) * .15, H + 2)), 2, 8, "reed")
        for a, b in ring4(5, 5, W - 5, D - 5):
            tube("orange", ((*a, H), (*b, H)), 1.8, 8, "reed")
        for i in range(3):
            tube("wood", ((10 + i * 10, 2, H + 2), (10 + i * 10, D - 2, H + 2)), 1.8, 8, "reed")
    else:
        x0, x1, y1 = lean - 2, W - lean + 2, D - lean + 2
        for a, b in ring4(x0, x0, x1, y1):    # golden rim with knobs
            u, v = V((*a, 0)), V((*b, 0))
            o = V(((v - u).y, -(v - u).x, 0)).normalized()
            beam("orange", u + UP * (H + 1.5), v + UP * (H + 1.5), 2.6, 2.2)
            n = 7
            for i in range(n):
                p = u.lerp(v, (i + .5) / n)
                box("red" if i % 2 else "yellow", p + o * 1.2 + UP * (H - 3) - (v - u).normalized() * 2, o * 1.4, UP * 2.2, (v - u).normalized() * 4, .4, .2, vary=.1)
            box("yellow", u - V((3.2, 3.2, -H + .5)), (6.4, 0, 0), (0, 6.4, 0), (0, 0, 7), 1.4, .3, tint=(1, .84, .6))
        for i in range(8):
            x = x0 + 4.5 + i * (x1 - x0 - 9) / 7
            tube("wood", ((x, x0 + 2, H + .4), (x, y1 - 2, H + .4)), 2, 8, "reed", vary=.35)
        for i in range(4):
            tube("orange", ((W - 6, 9 + i * 9, H - 7), (W + 4, 9 + i * 9, H - 7)), 1.4, 7, "reed")
        poly("dark", [(12, .8, 3), (28, .8, 3), (26, 4, 25), (14, 4, 25)])
        for x, s in ((9, 1), (28, -1)):
            box("orange", (x, -7, 3), (3.4, 0, 0), (0, 3.4, 0), (s * 1.6, 9, 24), .7, .3)
        box("orange", (8, -.5, 26), (0, 4, 0), (0, 0, 3.6), (24, 0, 0), .8, .3)
        # reeds over the logs
        for y in (3, D - 6):
            tube("wood", ((W + 21, y, 0), (W + 21, y, 19)), 1.8, 8, "reed")
        for i in range(17):
            y = i * (D - 2) / 16
            tube("reed", ((W - 4, y, 30 + r(-.5, .5)), (W + 25 + r(-2, 2), y + r(-3, 3), 18 + r(-.5, .5))), 1.3, 6, vary=.3)
        logs("wood", "reed", (W + 6, 1, 0), (0, D - 8, 0), (1, 0, 0), UP, 2, 3, 3.4, [(1, 1, 1), (1.3, 1.1, 1)])
    # the kiln
    with at(-30, 26):
        KH = 58
        belly = lambda t: 1.6 * math.sin(math.pi * t)
        hole = lambda w, z: z < 19 and 226 < w < 260
        for p, o, d in ring(15, 32):
            box("mud", p - d * 6.4 - o * 5, o * 7, UP * 4, d * 12.8, 1, .4, vary=.2)
        r0, r1 = 28, 18.5
        drum("sand", r0, r0 + (r1 - r0) * .25 if frame else r1, 3, 17 if frame else KH - 6, 5, 11, 4, hole, st, swell=belly, gap=.3, bevel=.6, vary=.14)
        if frame:
            for w in range(0, 360, 60):
                tube("orange", (polar(w, 26), polar(w, 14, KH)), 1.6, 8, "reed")
            tube("orange", [polar(w * 30, 18.5, KH - 18) for w in range(13)], 1.4, 7)
        else:
            lathe("dark", [(25, 0), (20, 26), (16.5, KH - 7), (13, KH - 1)], 24, vary=0)
            tube("orange", [polar(w * 12, 20.4, KH - 16) for w in range(31)], 1.6, 7, wobble=.02)
            for i, (p, o, d) in enumerate(ring(22, 19.8, KH - 13.8)):
                box("red" if i % 2 else "yellow", p - d * 2.5 - o, o * 2.6, UP * 3.4, d * 5, .5, .2, vary=.1)
            tube("orange", [polar(w * 12, 20, KH - 9) for w in range(31)], 1.6, 7, wobble=.02)
            dim = [(.42, .36, .34), (.3, .27, .27), (.55, .46, .4)]
            clods("sand", [(18.8, KH - 8), (18, KH - 4), (16, KH), (14, KH + 3)], 4.2, 1.8, dim, vary=.2)
            drum("mud", 14, 13.5, KH + 1, KH + 6, 5, 7, 4, tints=[(.3, .28, .3), (.2, .19, .2), (.4, .37, .36)], round_=True)
            lathe("dark", [(11.5, KH + 3.5), (.1, KH + 3.5)], 14, vary=0)
            heap("ember", 0, 0, 8.5, 1.4, 1.8, 26, KH + 2.4)
            for p, o, d in ring(12, 25, 31, 6, 366):
                tube("orange", (p - o * 3, p + o * 5), 1.5, 7, "reed")
            o = polar(243)
            mouth(o * 28.6 + UP * 2, o.xy, 14, 18, "mud", "dark", "ember", 9, 4, 5, [(.75, .7, .66), (.5, .46, .44), (1, 1, 1)])
    if not frame:
        heap("coal", -9, -15, 10.5, 7, 2.2, 90)
        basket("reed", "wood", 5, -14, 5, 7)
        heap("coal", 5, -14, 3.4, 2, 1.8, 14, 6.5)


# ---- III, Asians -----------------------------------------------------------------------------------------------------

def swung(W, D, H, R, over, sag=5, up=7):
    """A slope that hangs through and whose corners rise: place(side, q, t), q along the ridge, t from it down."""
    k = R / (W / 2)
    peak = H + R + 2

    def place(s, q, t, lift=0):
        rise = up * abs(2 * q - 1) ** 2.4
        return V((W / 2 + s * (W / 2 + over) * t, -over + (D + 2 * over) * q, peak - (R + over * k * .55) * t - sag * 4 * t * (1 - min(t, 1)) + rise + lift))
    return place, peak


def shingles(mat, under, place, tints, columns, rows):
    for s in (-1, 1):
        for i in range(columns):
            for j in range(4):
                q0, q1 = i / columns, (i + 1) / columns
                a, b, c, d = (place(s, q, t, -.8) for q, t in ((q0, j / 4), (q1, j / 4), (q1, (j + 1) / 4), (q0, (j + 1) / 4)))
                piece(under, [a, b, c, d], [(0, 1, 2, 3)], vary=0)
        for row in range(rows):
            for i in range(columns):
                q0, q1 = (i + .10 + r(-.05, .05)) / columns, (i + .9 + r(-.05, .05)) / columns
                t0, t1 = row / rows, (row + 1.25 + r(-.12, .12)) / rows
                a, b, c = place(s, q0, t0), place(s, q1, t0), place(s, q0, min(t1, 1.05))
                e, d = b - a, c - a
                n = e.cross(d).normalized()
                n = n if n.z > 0 else -n
                box(mat, a + n * r(.1, .6), e, n * 1.4, d + n * r(.5, 1.5), .4, .2, tint=rnd.choice(tints), vary=.25)


def asian3(frame):
    """A house of boards between blue posts under a swung roof of shingles with battens, as the woodworkers have it; before
    it a kiln of pale clay on a stone foot with a tall chimney, the coal in bales of straw."""
    material("board", [(130, 96, 70), (206, 166, 132), (244, 214, 184)], (.5, .5, .06), 6, (.3, .7), .7)
    material("blue", [(16, 32, 80), (50, 84, 160), (120, 154, 222)], (.6, .6, .07), 5, (.3, .7), .6)
    material("shingle", [(76, 40, 12), (170, 98, 32), (230, 158, 74)], (.7, .7, .07), 6, (.3, .7), .8)
    material("batten", [(70, 14, 8), (134, 40, 24), (190, 76, 48)], (.7, .7, .07), 5, (.3, .7), .6)
    material("stone", [(50, 50, 44), (124, 124, 112), (206, 206, 192)], (.35, .35, .35), 7, (.3, .7), 1.0)
    material("clay", [(96, 58, 30), (178, 122, 74), (226, 176, 120)], (.25, .25, .25), 7, (.3, .7), .9)
    material("straw", [(130, 96, 16), (222, 180, 62), (255, 232, 130)], (.6, .6, .07), 3, (.25, .7), .2)
    material("cut", [(150, 96, 48), (232, 184, 116)], (.6, .6, .6), 4, (.3, .7), .3)
    W, D, H, R = 42, 48, 32, 24
    P = lambda a, b, q=2.0: beam("blue", a, b, q)
    corners = ((0, 0), (W, 0), (0, D), (W, D))
    for x, y in (*corners, (0, D / 2), (W, D / 2), (12, -.5), (30, -.5)):
        P((x, y, 0), (x, y, H + 1 if y != -.5 else 27), 2.7 if (x, y) in corners else 2)
    P((9, -1, 27), (33, -1, 27), 2)
    for a, b in (((0, 0), (W, 0)), ((W, 0), (W, D)), ((W, D), (0, D)), ((0, D), (0, 0))):
        P((*a, H), (*b, H), 1.8)
    tb = [(1, 1, 1), (1.05, 1, .95), (.8, .76, .74), (.92, .84, .78)]
    if not frame:
        core("dark", 1.5, 1.5, W - 1.5, D - 1.5, 0, H)
        for a, b in (((0, 0), (0, D)), ((W, 0), (W, D)), ((0, D), (W, D)), ((0, 0), (12, 0)), ((30, 0), (W, 0))):
            planks("board", (*a, 1), V((*b, 0)) - V((*a, 0)), (0, 0, H - 1), 5, 1.2, tb, .9, .2, warp=.7)
        planks("batten", (14, .2, 1), (0, 0, 24), (14, 0, 0), 4, 1, [(.7, .7, .7), (.9, .9, .8)], .4, .2)
        P((13, -.6, 13), (29, -.6, 13), .9)
    over = 8
    place, peak = swung(W, D, H, R, over)
    if frame:
        for q in (.06, .35, .65, .94):
            for s in (-1, 1):
                tube("shingle", [place(s, q, t / 6) for t in range(7)], 1.8, 8, "cut")
        for s in (-1, 1):
            for t in (.5, .95):
                tube("batten", [place(s, q / 8, t, 1) for q in range(9)], 1.4, 8, "cut")
        tube("blue", [place(0, q / 10, 0, 3) for q in range(11)], 2.2, 8)
    else:
        shingles("shingle", "dark", place, [(1, 1, 1), (1.1, .95, .75), (.62, .58, .52), (.85, .7, .5), (.75, .74, .7)], 13, 8)
        for s in (-1, 1):
            for t in (.3, .55, .8):           # battens that stick out
                tube("batten", [place(s, q / 10, t, 2.6) + V((0, (-6 if q == 0 else 6 if q == 10 else 0), 0)) for q in range(11)], 1.25, 7, "cut", .1, tint=(1, 1, 1) if t != .55 else (.6, .5, .6))
            for q in (-.02, 1.02):            # boards along the gable
                tube("shingle", [place(s, q, t / 8, .5) for t in range(9)], 1.7, 8, "cut", .05, tint=(1.25, .95, .6))
        tube("shingle", [place(0, q / 12, 0, 1.2) + V((-1.6, 0, 0)) for q in range(13)], 2.2, 8, "cut", .05, tint=(1.25, .95, .6))
        horn = lambda q: V((W / 2, -over - 5 + (D + 2 * over + 10) * q, peak + 3 + 13 * abs(2 * q - 1) ** 2.2))
        tube("blue", [horn(q / 14) for q in range(15)], 2.4, 9, wobble=.03, tint=(1.15, 1.1, 1.05))
        for y in (-.5, D + .5):
            poly("dark", [(2, y + .3, H), (W - 2, y + .3, H), (W / 2, y + .3, peak - 3)])
            planks("board", (5, y, H + 2), (W - 10, 0, 0), (0, 0, R * .4), 2, 1, tb, .6)
            P((W / 2, y - .6, H), (W / 2, y - .6, peak), 1.6)
    # the kiln
    with at(-28, 22):
        grey = [(1, 1, 1), (.8, .8, .82), (1.15, 1.12, 1.05), (.9, .95, .85)]
        hole = lambda w, z: 226 < w < 260
        drum("stone", 25, 24, 0, 12, 6, 9, 5, hole, grey, True)
        cap = [(23.5, 11), (23.5, 17), (21.5, 23), (17.5, 28), (12, 31.5), (6, 33)]
        if frame:
            for w in range(0, 180, 45):
                bent("shingle", polar(w, 22, 8), (0, 0, 33), polar(w + 180, 22, 8), 1.6, caps="cut")
            tube("shingle", [polar(w * 30, 20, 20) for w in range(13)], 1.3, 7)
        else:
            lathe("dark", [(22, 0), (21.5, 12)], 24, vary=0)
            lathe("clay", [(q - 1.2, z) for q, z in cap], 40, vary=0, tint=(.35, .3, .26))
            near = lambda w, z: (1 - .7 * max(0, 1 - abs(w - 243) / 24) * (z > 12)) * (1 if z < 28 else .5)
            clods("clay", cap, 7, 1.9, [(1, 1, 1), (.85, .82, .8), (1.08, 1.04, 1)], lambda w, z: z < 16 and 228 < w < 258, .25, shade=near, vary=.15)
            with at(5, 5):
                drum("stone", 7, 5.5, 26, 58, 4.5, 6.5, 3, tints=[(.75, .75, .78), (.95, .95, .95), (.6, .6, .62)])
                drum("stone", 7, 7, 58, 61.5, 3.5, 6, 4, tints=[(.4, .4, .42), (.55, .55, .55)])
                lathe("dark", [(5, 60), (.1, 60)], 12, vary=0)
            for q in (24.6,):
                tube("straw", [polar(w * 12, q, 14) for w in range(22, 50)], 1.7, 7, wobble=.05)
            o = polar(243)
            mouth(o * 25.8, o.xy, 14, 19, "stone", "dark", "ember", 9, 4.5, 5, grey)
    if not frame:
        heap("coal", -12, -14, 10, 7, 2.2, 85)

        def bale(a, b, q):
            a, b = V(a), V(b)
            tube("straw", (a, b), q, 12, "coal", .05, vary=.15)
            for t in (.15, .5, .85):
                p, d = a.lerp(b, t), (b - a).normalized()
                s = d.cross(UP).normalized()
                tube("batten", [p + (s * math.cos(w * math.pi / 6) + UP * math.sin(w * math.pi / 6)) * (q + .3) for w in range(13)], .7, 5, wobble=0)
        for x, z in ((0, 4.2), (8.8, 4.2), (4.4, 11.6)):
            bale((W - 2 + x, -16, z), (W - 2 + x, -3, z), 4.2)
        logs("shingle", "cut", (W + 7, 10, 0), (0, 30, 0), (1, 0, 0), UP, 3, 3, 3.3, [(1.1, 1, .9), (.9, .8, .8)])


# ---- III, Amazons ----------------------------------------------------------------------------------------------------

def amazon3(frame):
    """Two round bodies of bent boughs grown together: a hut of field stones under a roof of wide straw strips, and the
    clamp, a ribbed dome filled with sods, an iron ring for the smoke on top."""
    material("bough", [(70, 24, 6), (166, 80, 24), (232, 140, 58)], (.6, .6, .07), 5, (.3, .7), .6)
    material("plum", [(50, 10, 10), (112, 34, 30), (170, 76, 62)], (.6, .6, .07), 5, (.3, .7), .6)
    material("stone", [(84, 80, 76), (176, 172, 164), (246, 244, 236)], (.3, .3, .3), 7, (.28, .68), .8)
    material("straw", [(120, 62, 4), (222, 142, 24), (255, 206, 84)], (.6, .6, .06), 4, (.25, .7), .4, crevice=1)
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
            tube("bough", [place(w, t)[0] + place(w, t)[2] * 2.4 for t in (0, .2, .4, .6, .8, 1.08)], [1.9, 1.9, 1.8, 1.8, 1.7, 1.6], 8, "cut", .05)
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

    with at(20, 16):
        q0, H = 23, 38
        door = lambda w, z: 252 < w < 288 and z < 25
        if not frame:
            lathe("dark", [(q0 - 2, 0), (q0 - 2, H + 5)], 24, vary=0)
        drum("stone", q0, q0, 0, 11 if frame else H - 4, 7, 9, 4, door, grey, True)
        ribs_(q0, H, 8, 5, lambda w: 255 < w < 285)
        for z in (H - 3, H + 4):
            tube("plum", [polar(w * 12, q0 + 2, z) for w in range(31)], 1.4, 8, wobble=.05)
        if frame:
            for i in range(8):
                bent("bough", polar(45 * i, q0 + 6, H + 2), polar(45 * i, q0 * .6, H + 16), polar(45 * i, 1.5, H + 31), 1.7, caps="cut")
        else:
            band(q0 + 1.6, H - 2, 14)
            cap_(q0 + 6.5, H + 4, H + 31, -1, 44, 8, [(1, 1, 1), (.8, .7, .5), (1.12, 1.05, .8), (.6, .5, .35), (1.0, .85, .6)])
            o = polar(270)
            d = V((-o.y, o.x, 0))
            bent("bough", o * (q0 + 2) - d * 8.5, o * (q0 + 2) + UP * 30, o * (q0 + 2) + d * 8.5, 2.2, 12, caps="cut")
            leaves("leaf", [polar(r(180, 360), q0 + 3.5, H + r(-6, -3)) for _ in range(60)], 2.8, [(1, 1, 1), (.7, .9, .6)])
    with at(-23, 25):
        q0 = 24
        cap = [(q0, 0), (q0 + 1, 9), (q0 - .5, 18), (q0 - 4, 27), (q0 - 9, 34), (q0 - 14.5, 38)]
        hole = lambda w, z: 224 < w < 262 and z < 20
        for p, o, d in ring(18, q0 + 1.5):
            if not 226 < math.degrees(math.atan2(o.y, o.x)) % 360 < 260:
                rock("stone", p + UP * 3, (4.6, 3.8, 4), .7, .3, (d, o, UP), tint=rnd.choice(grey))
        if not frame:
            lathe("dark", [(q - 1.5, z) for q, z in cap], 24, vary=0)
            clods("sod", cap, 5.2, 1.8, [(1, 1, 1), (.75, .8, .6), (1.25, 1.0, .75), (1.2, .85, .55), (.7, 1, .5)], hole)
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
        heap("coal", -9, -11, 10, 7, 2.2, 85)
        logs("bough", "cut", (40, -20, 0), (0, 20, 0), (1, 0, 0), UP, 3, 2, 3.2, [(1.1, 1, 1), (.8, .7, .7)])
        leaves("leaf", [polar(r(120, 330), r(25, 28), r(0, 3)) + V((-23, 25, 0)) for _ in range(30)], 2.8, [(1, 1, 1), (.7, .9, .6)])


TRIBES = dict(roman4=(roman4, (236, 200), (112, 162), LIGHT4), mayan4=(mayan4, (250, 212), (118, 162), LIGHT4), trojan4=(trojan4, (250, 210), (112, 170), LIGHT4),
              egypt3=(egypt3, (170, 140), (72, 116), LIGHT3), asian3=(asian3, (170, 140), (72, 116), LIGHT3), amazon3=(amazon3, (170, 140), (70, 112), LIGHT3))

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
