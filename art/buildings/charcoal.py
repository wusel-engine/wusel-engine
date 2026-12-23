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
    material("ember", [(150, 20, 0), (255, 110, 10), (255, 220, 90)], (.35, .35, .35), 3, (.35, .65), 0, glow=1.6, crevice=0)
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

def mayan4(frame):
    """A hut of posts under a shaggy straw roof; before it a stepped plinth of cut stones that carries the clamp, a
    painted band around its foot, four draught holes with fire."""
    material("stone", [(58, 48, 34), (150, 130, 98), (222, 204, 168)], (.35, .35, .35), 8, (.3, .7), 1.1)
    material("wood", [(38, 10, 6), (98, 34, 18), (156, 72, 40)], (.7, .7, .07), 6, (.3, .7), .9)
    material("straw", [(96, 66, 2), (208, 160, 10), (255, 228, 70)], (.4, .4, .12), 3, (.25, .7), 0, crevice=1.2)
    material("paint", [(140, 16, 10), (204, 36, 20)], (.4, .4, .4), 4)
    material("earth", [(24, 18, 14), (78, 62, 46), (150, 126, 94)], (.4, .4, .4), 8, (.3, .7), 1.2)
    material("clay", [(110, 44, 12), (190, 92, 34), (236, 150, 78)], (.3, .3, .3), 5, (.3, .7), .4)
    tan = [(1, 1, 1), (1.1, 1.02, .86), (.82, .8, .8), (.95, .95, .85), (1.12, 1.08, 1.02), (.9, .82, .7)]
    W, D, H, R = 58, 58, 30, 46
    B = lambda a, b, q=2.0: tube("wood", (a, b), q, 8, "clay", .12)
    ashlar("stone", (-4, D + 4), (-4, -4), 0, 5, 5, 10, 6, tints=tan)
    ashlar("stone", (-4, -4), (W + 4, -4), 0, 5, 5, 10, 6, tints=tan)
    ashlar("stone", (W + 4, -4), (W + 4, D + 4), 0, 5, 5, 10, 6, tints=tan)
    ashlar("stone", (W + 4, D + 4), (-4, D + 4), 0, 5, 5, 10, 6, tints=tan)
    poly("stone", [(-3, -3, 4.5), (W + 3, -3, 4.5), (W + 3, D + 3, 4.5), (-3, D + 3, 4.5)], tint=(.5, .45, .4))
    if not frame:
        core("dark", 3, 3, W - 3, D - 3, 4, H)
    n = 11
    for i in range(n + 1):
        q = i / n
        for a, b, gap in (((0, D), (0, 0), False), ((0, 0), (W, 0), True), ((W, 0), (W, D), False), ((W, D), (0, D), False)):
            if gap and .3 < q < .65 or i == n or frame and i % 3:
                continue
            x, y = a[0] + (b[0] - a[0]) * q, a[1] + (b[1] - a[1]) * q
            tube("wood", ((x, y, 4), (x + r(-.6, .6), y + r(-.6, .6), H + 2)), 3.4 if i == 0 else 2.5, 8, "clay", .15, vary=.35)
    for z in (16, H):
        for a, b in (((0, D), (0, 0)), ((W, 0), (W, D)), ((W, D), (0, D))) + ((((0, 0), (W, 0)),) if z == H else ()):
            o = V((b[1] - a[1], a[0] - b[0], 0)).normalized()
            tube("wood", (V((*a, z)) + o * -3, V((*b, z)) + o * -3), 1.5, 7, "clay")
    top = H + R
    over = 13
    eaves = [(-over, -over), (W + over, -over), (W + over, D + over), (-over, D + over)]
    low = H - 6
    e = 9
    ridge = [V((W / 2, D / 2 - e, top)), V((W / 2, D / 2 + e, top))]
    for (x, y), p in zip(eaves, (ridge[0], ridge[0], ridge[1], ridge[1])):
        B((x, y, low), p, 2.4)
    B(ridge[0] - V((0, 7, 0)), ridge[1] + V((0, 7, 0)), 2.8)
    if frame:
        for t in (.35, .7):
            c = [V((x, y, low)).lerp(p, t) for (x, y), p in zip(eaves, (ridge[0], ridge[0], ridge[1], ridge[1]))]
            for a, b in zip(c, c[1:] + c[:1]):
                B(a, b, 1.7)
    if True:
        ys = [(1, 1, 1), (1.05, .95, .7), (.8, .7, .4), (.95, .85, .5), (1.1, 1.05, 1)]
        faces = ((eaves[3], eaves[0], ridge[1], ridge[0]), (eaves[0], eaves[1], ridge[0], ridge[0]), (eaves[1], eaves[2], ridge[0], ridge[1]), (eaves[2], eaves[3], ridge[1], ridge[1]))
        for a, b, c, d in faces:
            a, b = V((*a, low)), V((*b, low))
            mid = (a + b) / 2 - (c + d) / 2
            along = (b - a).normalized()
            nn = along.cross(mid).normalized()
            nn = nn if nn.z > 0 else -nn

            def place(s, t, a=a, b=b, c=c, d=d, nn=nn, mid=mid):
                p, q = c.lerp(d, s), a.lerp(b, s)
                return p.lerp(q, t), (q - p).normalized().lerp(mid.normalized(), .5).normalized(), nn
            if not frame:
                poly("straw", [a, b, d, c] if (d - c).length > .1 else [a, b, c], tint=(.42, .36, .2))
            length = lambda t, a=a, b=b, c=c, d=d: (d - c).length + ((b - a).length - (d - c).length) * t
            if frame:
                straw("straw", lambda s, t: place(s, .72 + .28 * t), lambda t: length(.72 + .28 * t), 4, 13, 1.3, .5, ys)
            else:
                straw("straw", place, length, 13, 13, 1.3, .55, ys)
    if not frame:
        for y in (D / 2 - 11, D / 2, D / 2 + 11):
            tube("paint", ((W / 2 - 7, y, top - 3), (W / 2, y, top + 4), (W / 2 + 7, y, top - 3)), 1.6, 7)
        planks("wood", (22, -1.5, 5), (0, 0, 22), (13, 0, 0), 4, 1.2, [(.8, .8, .8), (1.1, 1, 1)], .5, .2)
    # plinth and clamp
    with at(-40, 30):
        for q, z0, z1 in ((40, 0, 7), (34, 7, 14)):
            for i in range(8):
                a, b = polar(45 * i + 22.5 + 45, q), polar(45 * i + 22.5, q)
                if frame and z0 and i in (0, 1, 2):
                    continue
                ashlar("stone", b.xy, a.xy, z0, z1, 7, 10, 7, tints=tan, bevel=1.2)
            piece("stone", [polar(45 * i + 22.5, q - 1, z1 - .5) for i in range(8)], [tuple(range(8))], tint=(.6, .55, .48))
        if frame:
            split_logs("wood", "clay", 24, 27, 24, 13, 36, 3.4, skip=lambda w: 20 < w < 200)
        else:
            hole = lambda w: 224 < w < 262
            lathe("dark", [(26, 13), (23, 36)], 24, vary=0)
            split_logs("wood", "clay", 30, 28.5, 26, 13, 33, 3.4, [(1.2, 1.1, 1), (1, 1, 1), (.8, .7, .7), (1.5, 1.2, 1)], hole)
            cap = [(27, 30), (27, 36), (25, 42), (21, 48), (15.5, 52.5), (8, 56)]
            lathe("earth", [(q - 1.5, z) for q, z in cap], 40, vary=0, tint=(.35, .35, .3))
            clods("earth", cap, 5.6, 2.2, [(1, 1, 1), (.75, .72, .7), (1.2, 1.1, .95), (1.05, .8, .6)])
            pts = [polar(w * 7.5, 28.8, 31 + (1.2 if w % 2 else -1.2)) for w in range(49)]
            tube("paint", [polar(w * 7.5, 28.4, 31) for w in range(49)], 2.2, 7, wobble=.02)
            for w in range(0, 360, 15):
                rock("straw", polar(w, 30, 31), (1.4, 1.4, 1.4), 1, 0)
            drum("stone", 8.5, 8, 54, 60, 6, 7, 4, tints=tan)
            lathe("dark", [(6, 58), (.1, 58)], 12, vary=0)
            heap("ember", 0, 0, 4, 1, 1.5, 12, 57.5)
            o = polar(243)
            mouth(o * 29.5 + V((0, 0, 13)), o.xy, 15, 18, "stone", "dark", "ember", 9, 5, 5, tan)
    if not frame:
        heap("coal", -10, -22, 13, 8, 2.8, 90)
        for x, y, q in ((10, -20, 6.5), (-24, -22, 5.5)):
            with at(x, y):
                lathe("clay", [(q * .5, 0), (q * .95, q * .5), (q, q * .9), (q * .75, q * 1.35), (q * .85, q * 1.5), (q * .6, q * 1.45), (.1, q * 1.2)], 18)
                heap("coal", 0, 0, q * .55, 2, 2, 14, q * 1.3)
        logs("wood", "clay", (W + 12, -4, 0), (0, 34, 0), (1, 0, 0), UP, 3, 2, 3.8, [(1.3, 1.1, 1), (1, 1, 1)])
    for x, y in ((W + 6, -8), (2, -12), (-80, 20), (-66, -8), (-78, 48), (24, -10), (W + 14, -8)):
        grass("grass", x, y, 10, 10)


# ---- IV, Trojans -----------------------------------------------------------------------------------------------------

def trojan4(frame):
    """A whitewashed house with blue-grey corner stones under a roof of brushwood, vines on it; the clamp stands in a
    ring of blue stones on cobbles, bundles of twigs over the earth."""
    material("plaster", [(120, 112, 116), (206, 200, 200), (252, 248, 240)], (.16, .16, .16), 8, (.25, .6), .7)
    material("blue", [(46, 50, 72), (116, 122, 154), (196, 202, 224)], (.35, .35, .35), 8, (.3, .7), 1.0)
    material("rose", [(66, 48, 40), (150, 118, 98), (214, 184, 160)], (.35, .35, .35), 8, (.3, .7), 1.0)
    material("wood", [(48, 24, 8), (118, 68, 24), (180, 120, 56)], (.7, .7, .07), 6, (.3, .7), .9)
    material("twig", [(40, 18, 4), (120, 70, 18), (204, 146, 56)], (.4, .4, .12), 3, (.25, .7), 0, crevice=1.2)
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
            poly("twig", [a, a + along, a + along + down, a + down], tint=(.35, .3, .25))
            straw("twig", slope(a, along, down), along.length, 10, 13, 1.5, .55, browns, 1.8, .14)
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
    for i in range(70):
        w, q = r(180, 330), r(20, 52)
        p = V((-26, 26, 0)) + polar(w, q)
        if p.x > -3 and p.y > -4:
            continue
        rock("blue" if i % 3 else "rose", (p.x, p.y, .2), (r(3, 4.6), r(2.6, 4), 1.4), .75, .3, (polar(r(0, 90)), polar(r(90, 180)), UP), tint=(.8, .8, .78), vary=.3)
    with at(-36, 34):
        drum("blue", 35, 33, 0, 13, 6.5, 10, 6, lambda w, z: 226 < w < 262, blues)
        if frame:
            split_logs("wood", "cut", 26, 30, 25, 2, 32, 3.6, skip=lambda w: 20 < w < 215)
        else:
            lathe("dark", [(32, 0), (30, 16)], 24, vary=0)
            split_logs("wood", "cut", 30, 30, 26.5, 8, 27, 3.6, [(1, 1, 1), (.75, .7, .7), (1.2, 1.1, 1)], lambda w: 230 < w < 256)
            cap = [(27.5, 24), (27.5, 31), (25.5, 38), (21.5, 45), (15.5, 50.5), (8, 55)]
            lathe("earth", [(q - 1.5, z) for q, z in cap], 40, vary=0, tint=(.35, .35, .3))
            clods("earth", cap, 5.6, 2.2, [(1, 1, 1), (.75, .72, .7), (1.2, 1.1, .95), (1.05, .8, .6)])
            straw("twig", cone(9, 23, 56, 41, 4), lambda t: 2 * math.pi * (9 + 14 * t), 4, 11, 1.5, .5, [(1, 1, 1), (.65, .55, .5), (1.2, 1.1, .9)], 1.5, .2)
            drum("plaster", 9, 8.5, 53, 60, 7, 7, 4)
            lathe("dark", [(6, 58), (.1, 58)], 12, vary=0)
            heap("ember", 0, 0, 4, 1, 1.5, 12, 57.5)
            o = polar(243)
            mouth(o * 34, o.xy, 17, 23, "blue", "dark", "ember", 9, 6, 6, blues)
    if not frame:
        heap("coal", -14, -18, 13, 9, 2.8, 95)
        with at(8, -16):
            lathe("tile", [(3, 0), (6, 4), (7, 8), (5, 12), (5.6, 13.5), (4, 13), (.1, 11)], 18)
            heap("coal", 0, 0, 3.6, 2, 1.9, 12, 12)
        logs("wood", "cut", (W + 8, 4, 0), (0, 36, 0), (1, 0, 0), UP, 3, 3, 3.9, [(1.1, 1.05, 1), (.85, .85, .85)])
    for x, y in ((W + 4, -8), (-74, 20), (-62, -2), (-72, 50), (W + 32, 8), (14, -8)):
        grass("grass", x, y, 9, 10)


# ---- III, Egyptians --------------------------------------------------------------------------------------------------

def egypt3(frame):
    """A round kiln of sandstone that narrows upwards, black with soot around its mouth and holes; at it a low house
    with a flat roof of beams, logs under a mat of reeds."""
    material("sand", [(104, 50, 6), (200, 120, 30), (250, 184, 84)], (.3, .3, .3), 6, (.25, .7), .8)
    material("mud", [(120, 84, 46), (196, 154, 104), (238, 206, 160)], (.4, .4, .4), 8, (.3, .7), 1.2)
    material("wood", [(56, 18, 4), (124, 52, 16), (186, 96, 36)], (.7, .7, .07), 5, (.3, .7), .8)
    material("orange", [(120, 60, 8), (206, 124, 26), (250, 180, 70)], (.6, .6, .07), 5, (.3, .7), .6)
    material("reed", [(150, 110, 4), (232, 190, 16), (255, 240, 96)], (.6, .6, .07), 3, (.25, .7), .2)
    material("red", [(170, 10, 4), (226, 30, 12)], (.4, .4, .4), 3)
    material("yellow", [(210, 150, 0), (255, 220, 30)], (.4, .4, .4), 3)
    st = [(1, 1, 1), (1.08, 1, .85), (.88, .84, .8), (1.05, 1.05, 1.05), (.95, .88, .75)]
    W, D, H = 40, 42, 34
    lean = 5
    full = 12 if frame else H
    door = lambda q, z: 12 < q < 27 and z < 22
    if not frame:
        piece("dark", [(1, 1, 0), (W - 1, 1, 0), (W - 1, D - 1, 0), (1, D - 1, 0), (lean + 1, lean + 1, H - 2), (W - lean - 1, lean + 1, H - 2), (W - lean - 1, D - lean - 1, H - 2), (lean + 1, D - lean - 1, H - 2)],
              [(0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7), (4, 5, 6, 7)], vary=0)
    for a, b, s in (((0, D), (0, 0), None), ((0, 0), (W, 0), door), ((W, 0), (W, D), None), ((W, D), (0, D), None)):
        rows = max(1, round(full / 5))
        for i in range(rows):
            q = lean * i / (H / 5)
            u, v = V((*a, 0)), V((*b, 0))
            d = (v - u).normalized()
            o = V((d.y, -d.x, 0))
            ashlar("sand", (u + d * q - o * q).xy, (v - d * q - o * q).xy, i * 5, i * 5 + 5, 5, 9, 4, (lambda m, z, i=i: s(m, i * 5 + 2)) if s else None, st)
    if frame:
        for x, y in ((3, 3), (W - 3, 3), (3, D - 3), (W - 3, D - 3)):
            tube("orange", ((x, y, 0), (x + (W / 2 - x) * .15, y + (D / 2 - y) * .15, H + 2)), 2, 8, "reed")
        for a, b in (((5, 5), (W - 5, 5)), ((W - 5, 5), (W - 5, D - 5)), ((W - 5, D - 5), (5, D - 5)), ((5, D - 5), (5, 5))):
            tube("orange", ((*a, H), (*b, H)), 1.8, 8, "reed")
        for i in range(3):
            tube("wood", ((8 + i * 10, 2, H + 2), (8 + i * 10, D - 2, H + 2)), 1.8, 8, "reed")
    else:
        # rim, merlons and beams of the roof
        x0, x1, y1 = lean - 2, W - lean + 2, D - lean + 2
        for a, b in (((x0, y1), (x0, x0)), ((x0, x0), (x1, x0)), ((x1, x0), (x1, y1)), ((x1, y1), (x0, y1))):
            ashlar("mud", a, b, H, H + 4, 4, 9, 5, tints=st, bevel=1)
            u, v = V((*a, 0)), V((*b, 0))
            n = 6
            for i in range(n):
                p = u.lerp(v, (i + .5) / n)
                o = V(((v - u).y, -(v - u).x, 0)).normalized()
                rock("red" if i % 2 else "yellow", p + o * .8 + UP * (H - 1.6), (2.4, 2.4, 1.4), .7, 0, vary=.1)
        for i in range(7):
            x = x0 + 5 + i * (x1 - x0 - 10) / 6
            tube("wood", ((x, x0 + 3, H + 1.5), (x, y1 - 3, H + 1.5)), 2, 8, "reed", vary=.35)
        for i in range(4):
            tube("orange", ((lean - 8, 9 + i * 8, H - 5), (lean + 2, 9 + i * 8, H - 5)), 1.4, 7, "reed")
        # doorway with leaning stones
        box("orange", (10, -4, 0), (3.4, 0, 0), (0, 4, 0), (1.5, 3.5, 24), .7, .3)
        box("orange", (26, -4, 0), (3.4, 0, 0), (0, 4, 0), (-1.5, 3.5, 24), .7, .3)
        box("orange", (9.5, -2, 22.5), (0, 4, 0), (0, 0, 3.4), (20, 0, 0), .7, .3)
        # reeds over the logs
        tube("wood", ((W + 17, 3, 0), (W + 17, 3, 19)), 1.7, 8, "reed")
        tube("wood", ((W + 17, D - 6, 0), (W + 17, D - 6, 19)), 1.7, 8, "reed")
        for i in range(15):
            y = i * (D - 2) / 14
            tube("reed", ((W - 5, y, 29 + r(-.5, .5)), (W + 21 + r(-2, 2), y + r(-3, 3), 18 + r(-.5, .5))), 1.3, 6, vary=.3)
        logs("wood", "reed", (W + 2, 3, 0), (0, D - 9, 0), (1, 0, 0), UP, 2, 3, 3.4, [(1, 1, 1), (1.25, 1.1, 1)])
    # the kiln
    with at(-27, 27):
        KH = 50
        belly = lambda t: 2.4 * math.sin(math.pi * t)
        hole = lambda w, z: z < 17 and 228 < w < 258
        for p, o, d in ring(20, 28.5):
            box("mud", p - d * 4.2 - o * 4, o * 6, UP * 4, d * 8.4, 1, .4, vary=.2)
        drum("sand", 26, 21, 2, 16 if frame else KH - 9, 4.8, 8, 4, hole, st, swell=belly)
        if frame:
            for w in range(0, 360, 60):
                tube("orange", (polar(w, 25), polar(w, 14, KH)), 1.6, 8, "reed")
            tube("orange", [polar(w * 30, 18, KH - 14) for w in range(13)], 1.4, 7)
        else:
            lathe("dark", [(23, 0), (21, 20), (18, KH - 8), (12, KH - 3)], 24, vary=0)
            soot = lambda w, z: .5 if z > KH - 5 else .8
            clods("sand", [(20.5, KH - 9), (19.5, KH - 4), (16.5, KH), (12.5, KH + 2.5)], 4.4, 1.8, st, shade=lambda w, z: max(.16, min(1, (KH - 1 - z) / 10 + .3)))
            drum("mud", 12, 11, KH + 1, KH + 6, 5, 6, 3, tints=[(.34, .3, .3), (.24, .22, .22), (.45, .4, .36)], round_=True)
            lathe("dark", [(10, KH + 4), (.1, KH + 4)], 14, vary=0)
            heap("ember", 0, 0, 7, 1.6, 1.8, 24, KH + 3)
            for i, (p, o, d) in enumerate(ring(24, 22, KH - 10.5)):
                box("red" if i % 2 else "yellow", p - d * 2.4 - o * 1, o * 2.4, UP * 2.6, d * 4.8, .5, .2, vary=.1)
            for p, o, d in ring(11, 24, 25, 10, 370):
                tube("orange", (p - o * 3, p + o * 4), 1.5, 7, "reed")
            for p, o, d in ring(9, 26.6, 33 - 21, 128, 226):
                pass
            o = polar(243)
            mouth(o * 26.6 + UP * 1, o.xy, 13, 17, "mud", "dark", "ember", 9, 4, 5, [(.8, .75, .7), (.5, .46, .44), (1, 1, 1)])
    if not frame:
        heap("coal", -8, -13, 10.5, 7, 2.2, 90)
        basket("reed", "wood", 6, -11, 5, 7)
        heap("coal", 6, -11, 3.4, 2, 1.8, 14, 6.5)


# ---- III, Asians -----------------------------------------------------------------------------------------------------

def curved_roof(mat, W, D, H, R, over, tints, columns, rows, sag=5, up=6):
    """A gable roof along y whose slopes hang through and whose corners rise."""
    k = R / (W / 2)
    peak = H + R + 2
    L = D + 2 * over
    for s in (-1, 1):
        for row in range(rows):
            t0, t1 = row / rows, (row + 1.4) / rows
            for i in range(columns):
                q0, q1 = i / columns, (i + 1) / columns

                def at_(q, t):
                    lift = up * abs(2 * q - 1) ** 2.4
                    x = (W / 2 + over) * t
                    z = peak - (R + over * k * .55) * t - sag * 4 * t * (1 - t) * (1 if t < 1 else 0) + lift
                    return V((W / 2 + s * x, -over + L * q, z))
                a, b, c = at_(q0, t0), at_(q1, t0), at_(q0, min(t1, 1.04))
                e = b - a
                d = c - a
                n = e.cross(d).normalized()
                n = n if n.z > 0 else -n
                g = .3
                box(mat, a + e.normalized() * g + n * (.2 + r(0, .5)), e * (1 - 2 * g / e.length), n * 1.5, d + n * r(.6, 1.5), .4, .25, tint=rnd.choice(tints), vary=.28)
    return peak


def asian3(frame):
    """A house of boards between blue posts under a swung roof of shingles, as the woodworkers have it; before it a kiln of
    clay on a stone foot with a square chimney, coal in bales of straw."""
    material("board", [(110, 72, 36), (184, 136, 86), (230, 190, 138)], (.7, .7, .06), 5, (.3, .7), .7)
    material("blue", [(14, 30, 74), (44, 76, 146), (104, 140, 208)], (.6, .6, .07), 5, (.3, .7), .6)
    material("shingle", [(62, 26, 8), (142, 72, 26), (204, 124, 60)], (.7, .7, .07), 6, (.3, .7), .9)
    material("stone", [(50, 50, 44), (124, 124, 112), (206, 206, 192)], (.35, .35, .35), 7, (.3, .7), 1.0)
    material("clay", [(110, 66, 34), (186, 132, 80), (232, 190, 134)], (.25, .25, .25), 7, (.3, .7), .9)
    material("straw", [(120, 90, 20), (206, 168, 62), (250, 226, 130)], (.6, .6, .07), 3, (.25, .7), .2)
    material("cut", [(150, 96, 48), (232, 184, 116)], (.6, .6, .6), 4, (.3, .7), .3)
    material("gold", [(150, 84, 10), (230, 150, 24)], (.5, .5, .1), 3)
    W, D, H, R = 42, 50, 30, 26
    P = lambda a, b, q=2.0: tube("blue", (a, b), q, 9, "blue", .06)
    corners = ((0, 0), (W, 0), (0, D), (W, D))
    for x, y in (*corners, (0, D / 2), (W, D / 2), (13, 0), (29, 0)):
        P((x, y, 0), (x, y, H + 2), 2.4 if (x, y) in corners else 2)
    for z in (H, *(() if frame else (3,))):
        for a, b in (((0, 0), (W, 0)), ((W, 0), (W, D)), ((W, D), (0, D)), ((0, D), (0, 0))):
            if z == 3 and a == (0, 0):
                continue
            P((*a, z), (*b, z), 1.7)
    if not frame:
        core("dark", 1.5, 1.5, W - 1.5, D - 1.5, 0, H)
        tb = [(1, 1, 1), (1.1, 1.05, .95), (.8, .75, .7)]
        for a, b, o in (((0, 0), (0, D), (-1, 0)), ((W, 0), (W, D), (1, 0)), ((0, D), (W, D), (0, 1)), ((0, 0), (13, 0), (0, -1)), ((29, 0), (W, 0), (0, -1))):
            planks("board", V((*a, 1)) + V((*o, 0)) * .2, V((*b, 0)) - V((*a, 0)), (0, 0, H - 1), 5, 1.2, tb, .5, .2, warp=.4)
        planks("shingle", (15, .4, 1), (0, 0, 26), (12, 0, 0), 4, 1, [(.8, .8, .8), (1, .9, .8)], .4, .2)
    over = 8
    tints = [(1, 1, 1), (1.15, 1.02, .9), (.72, .66, .62), (.9, .75, .6), (1.05, .8, .65)]
    if frame:
        k = R / (W / 2)
        for y in (-over + 2, D * .33, D * .66, D + over - 2):
            for s in (-1, 1):
                a, b = V((W / 2 + s * (W / 2 + over), y, H - 2)), V((W / 2, y, H + R))
                bent("shingle", a, (a + b) / 2 - UP * 4, b, 1.8, caps="cut")
        P((W / 2, -over, H + R + 1), (W / 2, D + over, H + R + 1), 2.2)
        for s in (-1, 1):
            tube("shingle", ((W / 2 + s * (W / 2 + 2), -over, H + 1), (W / 2 + s * (W / 2 + 2), D + over, H + 1)), 1.5, 8, "cut")
    else:
        peak = curved_roof("shingle", W, D, H, R, over, tints, 11, 8)
        # ridge with rising ends, boards along the gables
        bent("blue", (W / 2, -over - 6, peak + 13), (W / 2, D / 2, peak + 1), (W / 2, D + over + 6, peak + 13), 2.6, 12)
        for y in (-over - .5, D + over + .5):
            for s in (-1, 1):
                a, b = V((W / 2, y, peak + 7)), V((W / 2 + s * (W / 2 + over + 2), y, H + 3))
                bent("shingle", a, (a + b) / 2 - UP * 4.5, b, 1.9, caps="cut", tint=(1.3, 1.1, .8))
        for y in (-.5, D + .5):
            planks("board", (4, y, H + 2), (W - 8, 0, 0), (0, 0, R * .42), 3, 1, tb, .5)
            poly("dark", [(2, y, H), (W - 2, y, H), (W / 2, y, peak - 3)])
            P((W / 2, y - .6, H), (W / 2, y - .6, peak + 2), 1.6)
        for i in range(6):
            for s in (0, W):
                y = 4 + i * (D - 8) / 5
                tube("gold", ((s, y, H + .5), (s + (-5 if s == 0 else 5), y, H - 1.5)), 1.2, 6, "gold")
    # the kiln
    with at(-26, 25):
        grey = [(1, 1, 1), (.8, .8, .82), (1.15, 1.12, 1.05), (.9, .95, .85)]
        hole = lambda w, z: 226 < w < 260
        drum("stone", 25, 24, 0, 11, 5.5, 8, 5, hole, grey, True)
        cap = [(23.5, 10), (23.5, 16), (22, 22), (18.5, 28), (13.5, 32), (7, 34.5)]
        if frame:
            for w in range(0, 180, 45):
                bent("shingle", polar(w, 22, 8), (0, 0, 33), polar(w + 180, 22, 8), 1.6, caps="cut")
            tube("shingle", [polar(w * 30, 20, 20) for w in range(13)], 1.3, 7)
        else:
            lathe("dark", [(22, 0), (21.5, 12)], 24, vary=0)
            lathe("clay", [(q - 1.2, z) for q, z in cap], 40, vary=0, tint=(.4, .36, .32))
            near = lambda w, z: 1 - .6 * max(0, 1 - abs(w - 243) / 26) * (z > 12)
            clods("clay", cap, 5, 1.9, [(1, 1, 1), (.85, .8, .76), (1.1, 1.05, 1)], (lambda w, z: z < 15 and 228 < w < 258), shade=lambda w, z: near(w, z) * (1 if z < 27 else .55))
            drum("stone", 6.5, 5.5, 32, 48, 4, 5.5, 3, tints=[(.6, .6, .62), (.8, .8, .8), (.5, .5, .5)])
            lathe("dark", [(5, 46.5), (.1, 46.5)], 12, vary=0)
            tube("straw", [polar(w * 12, 24.4, 13) for w in range(31)], 1.5, 7, wobble=.05)
            o = polar(243)
            mouth(o * 25.5, o.xy, 14, 18, "stone", "dark", "ember", 9, 4.5, 5, grey)
    if not frame:
        heap("coal", -10, -12, 10, 7, 2.2, 85)
        # bales of coal
        def bale(a, b, q):
            a, b = V(a), V(b)
            tube("straw", (a, b), q, 12, "coal", .05, vary=.15)
            for t in (.2, .5, .8):
                p, d = a.lerp(b, t), (b - a).normalized()
                s = d.cross(UP).normalized()
                tube("shingle", [p + (s * math.cos(w * math.pi / 6) + UP * math.sin(w * math.pi / 6)) * (q + .3) for w in range(13)], .6, 5, wobble=0)
        for i, (x, z) in enumerate(((0, 4), (8.4, 4), (4.2, 11))):
            bale((W - 8 + x, -17, z), (W - 8 + x, -4, z), 4)
        logs("shingle", "cut", (W + 7, 6, 0), (0, 32, 0), (1, 0, 0), UP, 3, 3, 3.3, [(1.1, 1, .9), (.9, .8, .8)])


# ---- III, Amazons ----------------------------------------------------------------------------------------------------

def amazon3(frame):
    """A round hut of field stones between bent boughs under a straw roof; grown together with it the clamp, a dome of the
    same boughs filled with sods, an iron ring for the smoke on top."""
    material("bough", [(70, 22, 8), (152, 66, 28), (214, 122, 62)], (.6, .6, .07), 5, (.3, .7), .7)
    material("stone", [(72, 70, 66), (156, 154, 146), (232, 230, 220)], (.3, .3, .3), 7, (.28, .68), .9)
    material("straw", [(110, 62, 4), (206, 142, 24), (254, 214, 90)], (.5, .5, .1), 3, (.25, .7), .1, crevice=1.2)
    material("sod", [(24, 24, 8), (78, 74, 26), (140, 134, 56)], (.4, .4, .4), 7, (.3, .7), 1.1)
    material("cut", [(150, 96, 48), (240, 192, 120)], (.6, .6, .6), 4, (.3, .7), .3)
    material("leaf", [(8, 70, 10), (30, 134, 24), (110, 200, 60)], (.3, .3, .3), 2, (.3, .7), 0, crevice=.6)
    grey = [(1, 1, 1), (.85, .85, .9), (1.1, 1.08, 1), (.95, .9, .82)]
    with at(20, 18):
        q0, H = 25, 34
        door = lambda w, z: 252 < w < 292 and z < 24
        if not frame:
            lathe("dark", [(q0 - 2, 0), (q0 - 2, H)], 24, vary=0)
        drum("stone", q0, q0, 0, 11 if frame else H, 6, 8, 4, door, grey, True)
        for i in range(12):
            w = 360 * i / 12 + 12
            if 262 < w < 282:
                continue
            o = polar(w)
            bent("bough", o * (q0 + 4), o * (q0 + 1.6) + UP * H * .5, o * (q0 + 4) + UP * (H + 2), 2.0, caps="cut")
        tube("bough", [polar(w * 12, q0 + 2, H) for w in range(31)], 1.9, 8, wobble=.05)
        top = H + 30
        for i in range(10):
            w = 36 * i + 8
            bent("bough", polar(w, q0 + 9, H - 5), polar(w, q0 * .55, H + 13), polar(w, 1.5, top), 1.6, caps="cut") if frame else None
        if not frame:
            place = cone(1, q0 + 10, top, H - 5, -2)
            lathe("straw", [(.1, top - 1)] + [(place(0, t)[0].x - .6, place(0, t)[0].z) for t in (.25, .5, .75, 1)], 30, vary=0, tint=(.4, .32, .22))
            straw("straw", place, lambda t: 2 * math.pi * (1 + (q0 + 9) * t), 8, 10, 1.3, .6, [(1, 1, 1), (.75, .6, .4), (1.1, 1, .8), (.9, .75, .5)], 1.2, .1)
            for i in range(10):
                w = 36 * i + 8
                bent("bough", polar(w, q0 + 11, H - 4), polar(w, q0 * .56, H + 13.5), polar(w, 1.5, top + 2), 1.25, caps="cut", tint=(1.1, 1, 1))
            for i in range(26):
                o = polar(i * 13.8)
                blade("straw", UP * (top - 2) + o, o * r(2, 5) + UP * r(5, 10), 1.6, o + UP, .5, vary=.4)
            tube("bough", [polar(w * 30, 2.6, top + 1) for w in range(13)], 1.1, 6)
            o = polar(272)
            d = V((-o.y, o.x, 0))
            bent("bough", o * (q0 + 2) - d * 9, o * (q0 + 2) + UP * 29, o * (q0 + 2) + d * 9, 2.1, 12, caps="cut")
            leaves("leaf", [polar(r(0, 360), q0 + 3, H + r(-3, 1)) for _ in range(60)], 2.6, [(1, 1, 1), (.7, .9, .6)])
    with at(-20, 27):
        q0 = 23
        cap = [(q0, 0), (q0 + 1, 8), (q0, 16), (q0 - 3, 24), (q0 - 8, 31), (q0 - 14, 36)]
        hole = lambda w, z: 224 < w < 262 and z < 19
        for p, o, d in ring(20, q0 + 1):
            if not 228 < math.degrees(math.atan2(o.y, o.x)) % 360 < 258:
                rock("stone", p + UP * 2, (4, 3.4, 3), .7, .3, (d, o, UP), tint=rnd.choice(grey))
        if not frame:
            lathe("dark", [(q - 1.5, z) for q, z in cap], 24, vary=0)
            clods("sod", cap, 4.8, 1.8, [(1, 1, 1), (.75, .8, .6), (1.2, 1.0, .8), (1.1, .85, .6), (.7, 1, .5)], hole)
        for i in range(12):
            w = 30 * i + 3
            if 228 < w < 258:
                continue
            tube("bough", [polar(w, q + 1.6, z) for q, z in cap], [2.1, 2, 1.9, 1.8, 1.6, 1.5], 8, "cut", .05)
        for q, z in ((q0 + 1.4, 17),) if not frame else ((q0 + 1.4, 10), (q0 - 2, 25)):
            tube("bough", [polar(w, q, z) for w in range(262, 262 + 325, 12)], 1.5, 8, "cut", .05)
        if not frame:
            lathe("iron", [(9.5, 35), (10.5, 38), (9.5, 42), (7.5, 41), (7.5, 37)], 24)
            for w in range(0, 360, 45):
                rock("iron", polar(w, 10.4, 39), (1.1, 1.1, 1.1), 1, 0)
            lathe("dark", [(8, 39), (.1, 39)], 14, vary=0)
            heap("ember", 0, 0, 5, 1.4, 1.6, 18, 38.5)
            o = polar(243)
            d = V((-o.y, o.x, 0))
            poly("dark", [o * (q0 + 1.5) + d * 7.5, o * (q0 + 1.5) - d * 7.5, o * (q0 + .5) - d * 5.5 + UP * 13, o * (q0 - 1) + UP * 19, o * (q0 + .5) + d * 5.5 + UP * 13])
            bent("bough", o * (q0 + 4) - d * 9, o * (q0 + 2.5) + UP * 21, o * (q0 + 4) + d * 9, 2.2, 12, caps="cut")
            heap("ember", *(o * (q0 + 2)).xy, 5, 4, 1.8, 26)
    if not frame:
        heap("coal", -8, -9, 10, 7, 2.2, 85)
        logs("bough", "cut", (40, -20, 0), (0, 22, 0), (1, 0, 0), UP, 3, 2, 3.2, [(1.1, 1, 1), (.8, .7, .7)])
        leaves("leaf", [polar(r(0, 360), 1, 0) * r(20, 26) + V((-20, 27, r(0, 4))) for _ in range(40)], 2.6, [(1, 1, 1), (.7, .9, .6)])


TRIBES = dict(roman4=(roman4, (236, 200), (112, 162), LIGHT4), mayan4=(mayan4, (250, 210), (120, 168), LIGHT4), trojan4=(trojan4, (250, 210), (112, 170), LIGHT4),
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
