# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Headquarters: the house with which a match on the rules of The Settlers II begins, store, barracks and home in one, so
the largest thing of its tribe that is no castle. The gate looks to the front right (-y), where that game has its flags."""
from four import *
from gems4 import whitewash

SLATES = [(.46, .5, .66), (.36, .4, .58), (.58, .62, .78), (.4, .46, .72), (.52, .52, .56), (.3, .34, .5), (.62, .5, .6)]
REDS = [(1, 1, 1), (1.14, .95, .85), (.7, .62, .6), (.88, .8, .74), (1.1, 1.15, 1.05), (.8, .9, .7)]
GREENISH = [(1.1, 1.14, 1.04), (.94, 1.06, .88), (1.26, 1.26, 1.1), (.86, .9, .84), (1.14, 1.22, 1.0)]
PALE = [(1.42, 1.38, 1.26), (1.2, 1.18, 1.08), (1.3, 1.3, 1.14)]
CREAM = [(.96, .94, .9), (.82, .8, .77), (1.04, 1.02, .98)]
BURNT = [(1.12, 1.08, 1), (.8, .74, .68), (1.28, 1.18, 1.06), (1, 1, .84), (.64, .56, .52), (1.2, .96, .86)]
BLOOMS = [(1.1, .3, .45), (.9, .15, .2), (1.1, .6, .7)]


def site(lay, wood, boxes, make=None):
    """Half built: low walls, the skeleton of every part. boxes: (x0, y0, x1, y1, from, height, rise of the roof, axis)."""
    B = make or (lambda a, b, q=2.5: beam(wood, a, b, q))
    for x0, y0, x1, y1, z, H, R, axis in boxes:
        if z == 0:
            walls(lay, x0, y0, x1, y1, 0, min(14, H), (), 0)
        timbers(wood, x0, y0, x1, y1, H, R, axis, 2.5, 6, 6, True, z, 2, make=B)
        if H - z > 60:
            for a, b in around(x0, y0, x1, y1):
                B((*a, (H + z) / 2), (*b, (H + z) / 2), 2.2)


def voussoirs(mat, x, mid, half, spring, tints, n=9, thick=9.5, deep=8, key=1.35, out=0):
    """An arch of large stones that looks to the left (-x), with its jambs; the opening is dark."""
    pts = [(x + 2, mid + half, 0)] + [(x + 2, mid + half * math.cos(math.pi * i / 12), spring + half * math.sin(math.pi * i / 12)) for i in range(13)] + [(x + 2, mid - half, 0)]
    poly("dark", pts)
    for i in range(n):
        w = math.pi * (i + .5) / n
        u, t = V((0, -math.cos(w), math.sin(w))), V((0, math.sin(w), math.cos(w)))
        c = math.pi * (half + thick / 2) / n
        box(mat, V((x - out - 4, mid, spring)) + u * (half - .6) - t * c / 2, V((deep, 0, 0)), u * thick * (key if i == n // 2 else 1), t * c * .95, 1.4, .4, tint=tints[i % len(tints)])
    m = max(1, round(spring / 8.4))
    for e in (-1, 1):
        for i in range(m):
            box(mat, (x - out - 4, mid + e * (half + thick / 2 - .3) - thick / 2, i * spring / m), (deep + .8, 0, 0), (0, thick, 0), (0, 0, spring / m - .3), 1.4, .4, tint=tints[(i + e) % len(tints)])


def hoarding(x0, y0, x1, y1, z, high=17, out=6, mat="beam", floor="board", tints=((.62, .4, .26), (.74, .48, .3), (.52, .34, .22)), bays=2, q=2.3, roofless=True):
    """The fighting platform of wood that crowns the Romans' towers."""
    a0, b0, a1, b1 = x0 - out, y0 - out, x1 + out, y1 + out
    B = lambda a, b, w=q: beam(mat, a, b, w)
    for t in (.12, .5, .88):
        B((a0 - 2, y0 + (y1 - y0) * t, z - 2), (a1 + 2, y0 + (y1 - y0) * t, z - 2), q)
        B((x0 + (x1 - x0) * t, b0 - 2, z - 4), (x0 + (x1 - x0) * t, b1 + 2, z - 4), q)
    planks(floor, (a0, b0, z), (a1 - a0, 0, 0), (0, b1 - b0, 0), max(4, round((b1 - b0) / 7)), 1.6, tints, .6, 1)
    for a, b in around(a0, b0, a1, b1):
        p, s = V((*a, z)), V((*b, z))
        for i in range(bays):
            u, v = p.lerp(s, i / bays), p.lerp(s, (i + 1) / bays)
            B(u, u + UP * (high + 2.5), q * 1.1)
            B(u + UP * 2, v + UP * (high - 1), q * .7)
            B(v + UP * 2, u + UP * (high - 1), q * .7)
        d = (s - p).normalized() * 3
        B(p + UP * high - d, s + UP * high + d, q)
        B(p + UP * 1 - d, s + UP * 1 + d, q)


def tower(lay, foot, x0, y0, x1, y1, z1, high=34, out=5, skip=()):
    """A stone tower on a foot that leans against it."""
    core("dark", x0 + 3, y0 + 3, x1 - 3, y1 - 3, 0, z1 - 1)
    walls(foot, x0 - out, y0 - out, x1 + out, y1 + out, 0, high, skip, 0)
    walls(lay, x0, y0, x1, y1, high - 2, z1, skip, 0)


def slit(a, b, q, z, tint=(1.2, 1.18, 1.1), mat="stone", w=4, h=13):
    """A narrow window with stones round it in the wall a → b."""
    d, o = face(a, b)
    p = V((*a, z)) + d * q + o * 1
    poly("dark", [p + d * w / 2, p - d * w / 2, p - d * w / 2 + UP * h, p + d * w / 2 + UP * h])
    box(mat, p - d * (w / 2 + 3) - UP * 4 - o * 2, o * 4, UP * 4, d * (w + 6), .9, .3, tint=tint)
    box(mat, p - d * (w / 2 + 3) + UP * h - o * 2, o * 3.6, UP * 4.6, d * (w + 6), .9, .3, tint=tint)


def torch(x, y, z, mat="iron", s=1.0):
    """A burning bowl."""
    with at(x, y, z):
        lathe(mat, [(1.4 * s, 0), (1.6 * s, 3 * s), (4.4 * s, 6 * s), (5 * s, 8 * s), (3.8 * s, 8 * s), (.1, 6.6 * s)], 14, vary=.05)
        for i in range(9):
            w = i * 137.5
            q = 3 * s * math.sqrt(i / 9)
            blade("ember", polar(w, q, 6.6 * s), polar(w + 60, .8 * s, (9 - i * .6) * s), 3.2 * s, (-1, -1, .4), .3, tint=(1, r(.7, 1.1), r(.5, 1)))


def eagle(x, y, z, high=34, pole="beam"):
    """The standard of the Romans: an eagle with spread wings over a wreath."""
    tube(pole, ((x, y, z), (x, y, z + high)), 1.7, 8, "cut")
    with at(x, y, z + high, -45):
        box("ochre", (-6.4, -1, -13), (12.8, 0, 0), (0, 2, 0), (0, 0, 8), .4, .1, tint=(1.3, .2, .2))
        tube("ochre", ((-8, 0, -4), (8, 0, -4)), 1.2, 6, tint=(1.5, 1.3, .8))
        rock("ochre", (0, 0, 2.4), (3, 3, 4), 1, .1, tint=(1.6, 1.4, .8))
        rock("ochre", (0, -1.4, 7), (1.8, 2.4, 1.8), 1, .1, tint=(1.6, 1.4, .8))
        for s in (-1, 1):
            for i in range(5):
                blade("ochre", (s * 1.6, 0, 4 - i * .9), (s * (10.5 - i * 1.5), 0, 8 - i * 2.6), 2.4, (0, -1, 0), 0, tint=(1.7, 1.45, .8), id=(.1 * i, .5 + s * .2, .3))


def awning(mat, a, along, down, n, tints, posts, wood, sag=5):
    """A striped cloth on posts."""
    a, u, w = V(a), V(along), V(down)
    for i in range(n):
        pts, m = [], 6
        for j in range(m + 1):
            t = j / m
            p = a + w * t - UP * sag * 4 * t * (1 - t) * .5
            pts += [p + u * i / n, p + u * (i + 1) / n]
        piece(mat, pts, [(2 * j, 2 * j + 1, 2 * j + 3, 2 * j + 2) for j in range(m)], [u, u.cross(w), w], a, tint=tints[i % len(tints)], vary=.08, smooth=True)
        e = a + w + u * (i + .5) / n
        piece(mat, [e - u * .5 / n, e + u * .5 / n, e - UP * 6], [(0, 1, 2)], [u, u.cross(w), w], a, tint=tints[i % len(tints)], vary=.08)
    for t in posts:
        p = a + w + u * t
        beam(wood, (p.x, p.y, 0), p + UP * 1.5, 1.9)
    beam(wood, a + w - u * .03, a + w + u * 1.03, 1.6)


# ---- Romans ----------------------------------------------------------------------------------------------------------

def roman_lay(tints=GREENISH, high=7.6):
    return lambda a, b, z0, z1, s: ashlar("stone", a, b, z0, z1, high, 12, 4.6, s, tints, bevel=1.2)


def roman_foot(a, b, z0, z1, s):
    ashlar("stone", a, b, z0, z1, 10, 15, 6, s, PALE + GREENISH, lean=4, bevel=1.7)


def roman_ridge(a, b, n=8):
    d = (b - a) / n
    side = d.cross(UP).normalized()
    for i in range(n):
        box("slab", a + d * i - side * 4, side * 8, UP * 3.6, d * .93, 1.4, .5, tint=rnd.choice([(1.05, 1, .92), (.86, .82, .74), (1.15, 1.1, 1)]))


def roman_porch(half, spring, G, K, deep, mat="tile", tints=REDS, wide=9):
    """A gable of stone with the great arch, in front of a wall at x = 0; it looks to -x."""
    lay, h = roman_lay(), half + wide + 1
    px = -deep
    voussoirs("stone", px, 0, half, spring, PALE, 9, 9.4, 8, 1.5)
    inside = lambda q, z: abs(q - h) < half + 6 and z < spring + 2 or (q - h) ** 2 + max(0, z - spring) ** 2 < (half + 7) ** 2
    lay((px, h), (px, -h), 0, G, inside)
    lay((px, -h), (3, -h), 0, G, None)
    lay((3, h), (px, h), 0, G, None)
    for i in range(4):
        w = h * (1 - (i + .5) / 4)
        if w > 3:
            lay((px, w), (px, -w), G + K * i / 4, G + K * (i + 1) / 4, None)
    q = h + 6
    for s in (-1, 1):
        a, u, w = V((px - 6, 0, G + K + 5)), V((deep + 26, 0, 0)), V((0, s * q, -q * K / h))
        sheet("dark", a, u, w)
        tiles(mat, a, u, w, max(4, round((deep + 26) / 8)), 5, 2.1, tints, askew=1.8, lift=2)
        beam("beam", a + V((1, 0, 0)) - UP * 2, a + w + V((1, 0, 0)) - UP * 2, 2.4, tint=(.72, .74, .78))
    roman_ridge(V((px - 8, 0, G + K + 5)), V((26, 0, G + K + 5)), 6)


def roman4(frame):
    """The praetorium: a hall under blue slate with the great arch in its gable, behind it the keep with its platform of
    wood, a wing for the settlers under red tiles; in the court before it goods under a striped cloth and the eagle."""
    lay = roman_lay()
    hx0, hy0, hx1, hy1, H, R = 16, -52, 80, 34, 54, 38
    wx0, wy0, wx1, wy1, W, S = -66, 24, 20, 72, 40, 27
    kx0, ky0, kx1, ky1, T = 32, 28, 80, 76, 112
    if frame:
        site(lay, "beam", [(hx0, hy0, hx1, hy1, 0, H, R, "y"), (wx0, wy0, wx1, wy1, 0, W, S, "x"), (kx0, ky0, kx1, ky1, 0, T - 24, 0, "y")])
        hoarding(kx0, ky0, kx1, ky1, T - 24)
        return
    # the wing
    side, end = around(wx0, wy0, wx1, wy1)[:2]
    walls(lay, wx0, wy0, wx1, wy1, 0, 20, {1: hole((32, 54, 0, 30))}, inside=4)
    core("dark", wx0 + 3, wy0 + 3, wx1 - 3, wy1 - 3, 0, W)
    for a, b in around(wx0 - 1, wy0 - 1, wx1, wy1 + 1)[:2]:             # above the stone: plaster between beams
        d, o = face(a, b)
        L = (V((*b, 0)) - V((*a, 0))).length
        p = V((*a, 0))
        poly("slab", [p + UP * 20, p + d * L + UP * 20, p + d * L + UP * W, p + UP * W], tint=(1.1, .98, .78))
        for z in (20, W):
            beam("beam", p + UP * z + o * .8, p + d * L + UP * z + o * .8, 2.4)
        n = 4 if L < 60 else 6
        for i in range(n + 1):
            beam("beam", p + d * L * i / n + UP * 20 + o * .8, p + d * L * i / n + UP * W + o * .8, 2.1)
    timbers("beam", wx0, wy0, wx1, wy1, W, S, "x", 2.4, 7, 7)
    gx = wx0 - 1
    m = (wy0 + wy1) / 2
    poly("slab", [(gx, wy1, W), (gx, wy0, W), (gx, m, W + S)], tint=(1.1, .98, .78))
    for y0, z0, y1, z1 in ((m, W, m, W + S), (wy0 + 11, W, wy0 + 11, W + 11), (wy1 - 11, W, wy1 - 11, W + 11), (wy0 + 11, W + 11, wy1 - 11, W + 11)):
        beam("beam", (gx - .8, y0, z0), (gx - .8, y1, z1), 1.9)
    window((gx, wy1), (gx, wy0), 7, 19, 24, 37, "beam", (.35, .55, .8), (1, 1), 1.5, out=1.4)
    window((gx, wy1), (gx, wy0), 29, 41, 24, 37, "beam", (.95, .74, .3), (1, 1), 1.5, out=1.4)
    window(*end, 8, 21, 23, 36, "beam", (.35, .5, .75), (1, 1), 1.5, out=2.4)
    opening(*end, 33, 53, 0, 27, "beam", "board", 2.6, 0, [(.6, .34, .2), (.72, .42, .26), (.5, .28, .18)])
    for a, u, w in pitch(wx0, wy0, wx1, wy1, W + 3.6, S, "x", 8, 7):
        sheet("dark", a, u, w)
        tiles("tile", a, u, w, 11, 6, 1.9, REDS, askew=1.9, lift=1.8, sag=1.2)
    a, u, _ = pitch(wx0, wy0, wx1, wy1, W + 3.6, S, "x", 8, 7)[0]
    roman_ridge(a + UP * 1.4, a + u + UP * 1.4, 8)
    # the hall
    side, end = around(hx0, hy0, hx1, hy1)[:2]
    walls(lay, hx0, hy0, hx1, hy1, 0, H, inside=4)
    timbers("beam", hx0, hy0, hx1, hy1, H, R, "y", 2.6, 7, 6)
    gables(lay, hx0, hy0, hx1, hy1, H, R, "y", 5)
    for a, u, w in pitch(hx0, hy0, hx1, hy1, H + 3.6, R, "y", 8, 5):
        sheet("dark", a, u, w)
        tiles("slate", a, u, w, 10, 7, 2, SLATES, askew=2, lift=1.9, sag=1.6, pointed=.3)
    # stones in steps over the front gable
    m, k = (hx0 + hx1) / 2, 6
    for i in range(k):
        for s in (-1, 1):
            x = m + s * (hx1 - hx0 + 6) / 2 * (1 - (i + .5) / k)
            z = H + R * i / k + 3
            box("ochre", (x - 5, hy0 - 7, z), (10, 0, 0), (0, 9, 0), (0, 0, R / k + 7), 1.3, .5, tint=rnd.choice([(1.3, 1.02, .84), (1.12, .9, .74), (1.42, 1.16, 1.0)]))
    box("ochre", (m - 6, hy0 - 7.5, H + R + 3), (12, 0, 0), (0, 10, 0), (0, 0, 9), 1.6, .5, tint=(1.4, 1.14, .96))
    slit(*end, 32, H + 13, (1.4, 1.34, 1.2), "stone", 6, 12)
    with at(m, hy0, 0, 90):
        roman_porch(15, 21, 36, 24, 14)
    for q in (12, 34):
        slit(*side, 14 + q, 26, (1.4, 1.34, 1.2), "stone", 6, 13)
    # the keep
    tower(lay, roman_foot, kx0, ky0, kx1, ky1, T, 44, 5)
    for s in around(kx0, ky0, kx1, ky1)[:2]:
        for q in (13, 35):
            slit(*s, q, T - 34, (1.42, 1.38, 1.26))
        for a in (4, 44):
            box("stone", V((*s[0], T - 14)) + face(*s)[0] * (a - 3), face(*s)[1] * 6, UP * 10, face(*s)[0] * 6, 1.4, .4, tint=PALE[1])
    hoarding(kx0, ky0, kx1, ky1, T, 15, 4, tints=((.5, .37, .27), (.62, .44, .31), (.42, .31, .24)))
    # the court
    flags("slab", ragged(-64, -62, 18, 24, 7), -66, -64, 18, 24, 11, [(1, 1, 1), (.86, .88, .92), (1.08, 1.06, 1.04), (.72, .72, .74), (.92, .86, .76), (.8, .82, .74)], 0, 0, 1.6, 1.2)
    blue, white = (.16, .34, .95), (1.0, .97, .88)
    awning("cloth", (15, 22, 36), (0, -58, 0), (-26, 0, -12), 8, [blue, white], (.03, .5, .97), "beam")
    crate("board", "beam", 2, 10, 14, 13, 0, 4, [(.8, .6, .4), (.95, .8, .55)])
    crate("board", "beam", 3, 9, 10, 9, 13.4, 24, [(.9, .66, .4), (1, .86, .6)])
    for x, y in ((3, -8), (-10, -4)):
        cask("bark", "iron", x, y, 7.2, 18)
    for x, y, k in ((2, -24, 6.6), (-8, -21, 6), (-1, -33, 6.2)):
        sack(x, y, k, 0, (r(.9, 1.1),) * 3)
    for i, c in enumerate(((1, 1, 1), (1.2, .9, .7), (.8, .8, .9))):
        jar("clay", -58 + i * 10, 17, 4.8, 14, 0, tint=c, handles=False)
    for a, b, n in (((-66, 18), (-66, -40), 6), ((-42, -64), (-4, -64), 4)):   # the wall before it
        a, b = V((*a, 0)), V((*b, 0))
        d = (b - a) / n
        o = V((d.y, -d.x, 0)).normalized()
        for i in range(n):
            for z in range(2):
                box("stone", a + d * (i + .5 * z * (i < n - 1)) - o * (5 - z) + UP * z * 6.4, o * (9 - z), UP * r(5.6, 6.2), d * .95, 1.3, .6, tint=rnd.choice(GREENISH), vary=.28)
    for x, y in ((-65, -44), (-46, -63)):
        pier("stone", x, y, 12, 22, 3, PALE, "stone")
        torch(x, y, 25)
    eagle(-52, -50, 0, 52)
    for x, y in ((-74, 10), (-20, -74), (92, -58), (-76, 60), (8, -84)):
        grass("grass", x, y, 9, 9)


# ---- Vikings ---------------------------------------------------------------------------------------------------------

def shield(p, out, q=9, tint=(1.4, .6, .5), metal="steel"):
    """A round shield on a wall that looks to `out` (degrees)."""
    p, w = V(p), math.radians(out)
    AT.append(AT[-1] @ Matrix.Translation(p) @ Matrix.Rotation(w, 4, "Z") @ Matrix.Rotation(math.radians(90), 4, "Y"))
    lathe("umber", [(q, 0), (q * .94, 1.6), (q * .3, 2.6), (.1, 2.8)], 24, vary=0, tint=tint)
    tube(metal, [polar(e * 15, q, 1) for e in range(25)], q * .13, 6, wobble=0)
    rock(metal, (0, 0, 3), (q * .33, q * .33, 2), 1, 0, tint=(1.3, 1.3, 1.3))
    AT.pop()


def dragon(p, out, size=1.0, mat="pale"):
    """A post whose head is a dragon's; it looks to `out` (degrees)."""
    with at(*p, out, size):
        tube(mat, ((0, 0, 0), (.5, 0, 14), (0, 0, 26), (-2, 0, 36), (0, 0, 44), (6, 0, 49)), [4.4, 4, 3.6, 3.6, 3.8, 3.4], 9, "cut")
        rock(mat, (9, 0, 50), (7, 3.4, 3), .8, .15)
        rock(mat, (9, 0, 45.4), (5.6, 2.6, 1.6), .8, .15)
        for s in (-1, 1):
            rock("ember", (8, s * 3, 51.6), (1.3, 1, 1.2), 1, 0)
            bent("bone", (3, s * 2.4, 52), (-3, s * 4, 56), (-4, s * 5, 62), [1.5, 1.4, 1.2, 1, .8, .5], 5)
        for i in range(5):
            blade("steel", (-3 + (i == 4) * 3, 0, 30 + i * 5), (-6, 0, 4), 3, (0, -1, 0), 0)


def boulder_wall(a, b, z0, z1, size=9, tints=GREY):
    fieldstones("stone", a, b, z0, z1, size, 6, None, tints)


def viking4(frame):
    """The mead hall: a long house on a foot of boulders, stairs up to the great door in its gable, a tower with a roof of
    its own that breaks through the ridge, along the side an aisle under plates of steel with shields and casks."""
    x0, y0, x1, y1, Z, H, R = -8, -56, 62, 74, 13, 58, 46
    B = lambda a, b, q=2.6, **k: beam("pale", a, b, q, **k)
    m = (x0 + x1) / 2
    t0, u0, t1, u1, T0, T, S = 3, 6, 51, 56, 74, 114, 32
    # the foot
    for a, b in around(x0 - 5, y0 - 6, x1 + 5, y1 + 5):
        boulder_wall(a, b, 0, Z, 10)
    piece("dark", [(x0 - 4, y0 - 5, Z - .5), (x1 + 4, y0 - 5, Z - .5), (x1 + 4, y1 + 4, Z - .5), (x0 - 4, y1 + 4, Z - .5)], [(0, 1, 2, 3)], vary=0)
    if frame:
        for y in (y0, y0 + 43, y1 - 43, y1):
            for x in (x0, x1):
                B((x, y, Z), (x, y, H), 2.8)
        for a, b in around(x0, y0, x1, y1):
            B((*a, H), (*b, H), 2.7)
        viking_roof(x0, y0, x1, y1, H, R, "scale", GREYS, 14, 7, 8, 10, True, 10)
        for x in (t0, t1):
            for y in (u0, u1):
                B((x, y, H), (x, y, T), 2.6)
        for a, b in around(t0, u0, t1, u1):
            B((*a, T), (*b, T), 2.6)
        viking_roof(t0, u0, t1, u1, T, S, "scale", GREYS, 7, 5, 7, 8, True, 8, size=.9)
        return
    core("dark", x0 + 3, y0 + 3, x1 - 3, y1 - 3, Z, H)
    door = (22, 48)
    for i, (a, b) in enumerate(around(x0, y0, x1, y1)):
        d, o = face(a, b)
        L = (V((*b, 0)) - V((*a, 0))).length
        for u, v in (((0, door[0]), (door[1], L)) if i == 1 else ((0, L),)):
            planks("timber", V((*a, Z)) + d * u, UP * (H - Z), d * (v - u), max(2, round((v - u) / 6)), 1.8, DARK, .6, .8, warp=.8)
        n = 2 if i == 1 else 4
        for k in range(n + 1):
            B(V((*a, Z)) + d * L * k / n + o, V((*a, H)) + d * L * k / n + o, 3)
        B(V((*a, Z + 2)) + o, V((*b, Z + 2)) + o, 3)
        B(V((*a, H)) + o, V((*b, H)) + o, 3)
    # gable: boards, a beam, the shield of the chief
    for i in range(8):
        q = (x1 - x0) / 2 * (1 - (i + .3) / 8.4)
        tube("umber", ((m - q, y0, H + 4 + i * 5.6), (m + q, y0, H + 4 + i * 5.6)), 3.1, 8, "cut", .06, tint=rnd.choice(DARK))
    # the great door
    end = (x0, y0), (x1, y0)
    poly("dark", [(x0 + door[1], y0 - 1, Z), (x0 + door[0], y0 - 1, Z), (x0 + door[0], y0 - 1, Z + 34), (x0 + door[1], y0 - 1, Z + 34)])
    for q, s in ((door[0], -1), (door[1], 1)):
        planks("umber", (x0 + q, y0 - 2, Z + 1), UP * 31, (s * 9, -11, 0), 3, 1.8, [(1.7, .7, .5), (1.4, .56, .42), (1.55, .64, .46)], .5, .4)
        for z in (8, 24):
            beam("steel", (x0 + q, y0 - 3.2, Z + z), (x0 + q + s * 9, y0 - 14, Z + z), 1.1)
        dragon((x0 + q + s * 6, y0 - 7, Z), -90 + s * 8, .84)
    B((x0 + door[0] - 8, y0 - 4, Z + 36), (x0 + door[1] + 8, y0 - 4, Z + 36), 3.4)
    shield((m, y0 - 4, H + 14), -90, 12, (1.7, .5, .36))
    for s in (-1, 1):
        shield((m + s * 25, y0 - 3, Z + 30), -90, 7.4, (.8, .9, 1.5) if s < 0 else (1.6, 1.3, .5))
    viking_roof(x0, y0, x1, y1, H, R, "scale", GREYS, 15, 8, 8, 12, False, 11, size=1.15, curve=1.2, sag=2, pointed=.32)
    # the tower
    core("dark", t0 + 3, u0 + 3, t1 - 3, u1 - 3, T0 - 8, T)
    for a, b in around(t0, u0, t1, u1):
        d, o = face(a, b)
        L = (V((*b, 0)) - V((*a, 0))).length
        planks("timber", V((*a, T0 - 8)), UP * (T - T0 + 8), d * L, round(L / 6), 1.8, DARK, .6, .8, warp=.8)
        for k in range(3):
            B(V((*a, T0 - 8)) + d * L * k / 2 + o, V((*a, T)) + d * L * k / 2 + o, 2.7)
        B(V((*a, T)) + o, V((*b, T)) + o, 2.8)
        B(V((*a, T0 + 12)) + o, V((*b, T0 + 12)) + o, 2.2)
        for q in (.25, .75):
            window(a, b, L * q - 6, L * q + 6, T0 + 17, T - 6, "pale", (1.0, .7, .25), (1, 1), 1.5, out=2.6)
    for i in range(5):
        q = (t1 - t0) / 2 * (1 - (i + .4) / 5.6)
        tube("umber", ((27 - q, u0, T + 4 + i * 5.6), (27 + q, u0, T + 4 + i * 5.6)), 3, 8, "cut", .06, tint=rnd.choice(DARK))
    viking_roof(t0, u0, t1, u1, T, S, "scale", GREYS, 8, 5, 8, 9, False, 9, curve=1.2, sag=1.4, pointed=.32)
    # the aisle
    p0, q0, q1, low, high = -46, -40, 66, 30, 49
    for y in (q0, q0 + 35, q1 - 35, q1):
        rock("stone", (p0, y, 3), (7, 6.4, 6), .7, .35, tint=rnd.choice(GREY))
        tube("pale", ((p0, y, 0), (p0, y, low)), 3, 9, "cut")
        B((p0 - 5, y, low - 1), (x0, y, high + 1), 2.3)
    tube("pale", ((p0, q0 - 7, low + 2), (p0, q1 + 6, low + 2)), 2.8, 9, "cut")
    k = (high - low) / (x0 - p0)
    for row in range(3):
        x = p0 - 7 + row * (x0 - p0 + 8) / 3
        planks("steel", (x, q0 - 6 + r(-1, 1), low + 4.6 + (x - p0) * k), (16, 0, 16 * k - 1.4), (0, q1 - q0 + 12, 0), 11, 1.4, [(.8, .8, .84), (.62, .6, .66), (1.1, 1.1, 1.14), (.9, .74, .62)], .5, 1.2, warp=.6)
        for i in range(11):
            rock("bone", (x + 2, q0 - 1 + i * 10.6, low + 6.8 + (x + 2 - p0) * k), (1.2, 1.2, 1.2), 1, 0)
    boulder_wall((p0, q1), (p0, q1 - 33), 0, 16, 8)
    boulder_wall((x0 - 4, q1 + 1), (p0, q1 + 1), 0, 16, 8)
    for y, c in ((q0 + 17, (1.6, .5, .36)), (q0 + 53, (.7, .9, 1.6)), (q1 - 17, (1.6, 1.3, .5))):
        shield((p0 - 3, y, low + 1), 180, 9, c)
    flags("pave", lambda x, y: True, p0 - 3, q0, x0 - 8, q1 - 4, 9, [(1, 1, 1), (.84, .8, .76), (.94, .86, .78)], 0, 0, 1.4, 1.2)
    cask("umber", "steel", -32, -24, 8, 20)
    cask("umber", "steel", -18, -30, 7.4, 18)
    lying_cask("umber", "steel", -28, 6, 9, 22, 1, 90)
    crate("timber", "pale", -30, 38, 16, 14, 0, 6, [(.8, .66, .5), (1, .9, .7)])
    for x, y in ((-34, 22), (-24, 24)):
        sack(x, y, 6.4)
    # the stairs
    for i in range(4):
        planks("pale", (x0 + door[0] - 3, y0 - 9 - i * 7, Z - 1 - i * 3.4), (door[1] - door[0] + 6, 0, 0), (0, -7.6, 0), 1, 2.4, None, .3, 1)
        core("dark", x0 + door[0], y0 - 15 - i * 7, x0 + door[1], y0 - 9 - i * 7, 0, max(.6, Z - 2 - i * 3.4))
    for x in (x0 + door[0] - 4, x0 + door[1] + 4):
        B((x, y0 - 8, Z), (x, y0 - 40, 1), 2.4)
    flags("pave", ragged(-6, -112, 60, -88, 6), -6, -112, 62, -86, 9.4, [(1, 1, 1), (.84, .8, .76), (1.06, 1.05, 1.02), (.7, .7, .72)], 0, 0, 1.4, 1.3)
    for x, y, s in ((-54, -48, 1), (-20, -64, .9), (76, -60, 1), (4, -92, .8), (52, -96, .8), (-56, 72, .8), (-2, -72, .7), (58, -72, .7)):
        rock("stone", (x, y, 3 * s), (8.6 * s, 7 * s, 7 * s), .7, .35, (polar(x), polar(x + 90), UP), tint=rnd.choice(GREY))
    for x, y in ((-60, -30), (-62, 40), (84, -70), (-8, -82), (62, -88)):
        grass("grass", x, y, 12, 12, 4)


# ---- Mayans ----------------------------------------------------------------------------------------------------------

RED = (.95, .4, .7)


def jaguar(z=0, size=1.0, step=0):
    """The gate of the Mayans: one enters through the open mouth of a stone jaguar. It looks to -x, its wall at x = 16."""
    with at(0, 0, z, 0, size):
        poly("dark", [(8, 16, 0), (8, -16, 0), (8, -16, 31), (8, 16, 31)])
        for s in (-1, 1):                     # cheeks in blocks, each a little further out
            for i, (z0, z1, wide, out) in enumerate(((0, 9, 14, 3), (9.4, 18, 12, 1), (18.4, 27, 13, 0))):
                box("stone", (-out, min(s * 14, s * (14 + wide)), z0), (18 + out, 0, 0), (0, wide, 0), (0, 0, z1 - z0), 2.4, .6, tint=rnd.choice(TAN), vary=.2)
            for z_ in (4.4, 13, 22):          # carved spirals
                tube("rust", [V((-3.6 + (z_ > 9) * 2.6 + (z_ > 18) * 1, s * 21, z_)) + V((0, 3.4 * (1 - k / 14) * math.cos(k * .8), 3.4 * (1 - k / 14) * math.sin(k * .8))) for k in range(12)], .9, 5, wobble=0)
        box("rosy", (-4, -29, 27), (22, 0, 0), (0, 58, 0), (0, 0, 7), 2, .6, tint=(1.12, 1.08, 1.02))
        for i in range(6):                    # teeth
            y, k = -12.5 + i * 5, 1.7 if i in (0, 5) else 1
            piece("rosy", [(-3, y - 2.2, 27.4), (-3, y + 2.2, 27.4), (1, y + 2.2, 27.4), (1, y - 2.2, 27.4), (-2, y, 27.4 - 7 * k)], [(1, 0, 4), (0, 3, 4), (3, 2, 4), (2, 1, 4)], tint=(1.5, 1.5, 1.4), vary=.1)
        for y in (-13, 13):
            rock("rosy", (-3, y, 5), (2.6, 2.6, 6), .5, .15, tint=(1.4, 1.4, 1.35))
        box("stone", (-1, -25, 34), (18, 0, 0), (0, 50, 0), (0, 0, 15), 2.6, .7, tint=(1.05, 1.03, .98))
        for s in (-1, 1):                     # eyes and ears
            c = V((-1.6, s * 13, 41))
            tube("brass", [c + V((0, 5.6 * math.cos(w * .5236), 5 * math.sin(w * .5236))) for w in range(13)], 1.7, 6, wobble=0)
            poly("dark", [c + V((-.1, 5 * math.cos(w * .5236), -4.6 * math.sin(w * .5236))) for w in range(12)])
            rock("jade", c - V((1, 0, 0)), (2.4, 3.5, 3.4), .85, .1, None, 1, tint=(.5, 1.5, .8), smooth=False)
            box("stone", (1, s * 22 - 6, 46), (12, 0, 0), (0, 12, 0), (0, s * 2, 13), 2.6, .6, tint=(1.08, 1.05, 1))
            box("paint", (-.4, s * 22 - 3 + s * .8, 48), (3, 0, 0), (0, 6, 0), (0, s * 1, 8), 1.2, .3, tint=(.7, .6, .6))
        rock("stone", (-4, 0, 38), (5, 5.4, 5.4), .74, .2, tint=(1.15, 1.1, 1.05))
        for i in range(5):                    # a crown of coloured plates
            y = -14 + i * 7
            box(("jade", "paint", "brass")[i % 3], (-1 + (i % 2), y - 3, 48), (5, 0, 0), (0, 6.2, 0), (0, 0, 8 + 4 * (1 - abs(i - 2) / 2)), 1.2, .4, tint=(.72, .7, .66))


def steps(width, z, count, deep=6, mat="gold", side="rosy", ramp=8):
    """A flight of stairs that comes down towards -x from the height z at x = 0, between two sloping walls."""
    for i in range(count):
        h = z * (count - i) / (count + 1)
        n = max(2, round(width / 11))
        for k in range(n):
            box(mat, (-(i + 1) * deep, -width / 2 + k * width / n, 0), (deep + 1, 0, 0), (0, width / n - .5, 0), (0, 0, h), 1.1, .4, tint=rnd.choice([(1.05, 1, .95), (.86, .82, .76), (1.15, 1.1, 1.04)]))
    if ramp:
        L = (count + .4) * deep
        for s in (-1, 1):
            y = s * (width / 2 + ramp / 2)
            m = max(2, round(L / 11))
            for k in range(m):
                a, b = k / m, (k + 1) / m
                za, zb = z * (1 - a) + 4, z * (1 - b) + 4
                vs = [(-L * u, y + e * ramp / 2, h) for u, h in ((a + .01, za), (b - .01, zb)) for e in (-1, 1)] + [(-L * u, y + e * ramp / 2, 0) for u in (a + .01, b - .01) for e in (-1, 1)]
                piece(side, vs, [(0, 1, 3, 2), (0, 2, 6, 4), (1, 5, 7, 3), (2, 3, 7, 6), (0, 4, 5, 1)], tint=rnd.choice(TAN), vary=.2)
            pier(side, -L - 1, y, ramp + 2, 11, 1, TAN, side)


def bowl(x, y, z, s=1.0):
    """A bowl of stone with fire in it."""
    with at(x, y, z, 0, s):
        lathe("rosy", [(5, 0), (4.4, 3), (8, 7), (8.6, 10), (6.8, 10), (6, 8), (.1, 7.6)], 16, vary=.1, tint=(1.1, 1.05, 1))
        for i in range(12):
            w = i * 137.5
            blade("ember", polar(w, 5 * math.sqrt(i / 12), 8), polar(w + 60, 1.4, 14 - i * .7), 4.4, (-1, -1, .4), .3, tint=(1, r(.7, 1.1), r(.5, 1)))


def crest(x0, y0, x1, y1, z, scale=1.0):
    """The comb of stone with the golden sun that the houses of the Mayans carry; it looks to -x and to -y."""
    left, front = (V((0, -1, 0)), V((-1, 0, 0))), (V((1, 0, 0)), V((0, -1, 0)))
    mid = (y0 + y1) / 2
    tiers = (x0, y0, x1, y1, z, z + 13), (x0 + 4, y0 + 3, x1 - 4, y1 - 3, z + 13, z + 40), (x0 + 7, mid - 9, x1 - 8, mid + 9, z + 40, z + 52)
    for ax, ay, bx, by, z0, z1 in tiers:
        box("rosy", (ax, ay, z0), (bx - ax, 0, 0), (0, by - ay, 0), (0, 0, z1 - z0), 1.6, .3, tint=(1, .98, .95), vary=.05)
        box("rosy", (ax - 2.6, ay - 2.6, z1 - 3.4), (bx - ax + 5.2, 0, 0), (0, by - ay + 5.2, 0), (0, 0, 4.4), 1.2, .3, tint=(1.16, 1.14, 1.06))
    glyphs((x0, y1 - 3, z + 2), *left, y1 - y0 - 6, 7, 3.8)
    glyphs((x0 + 3, y0, z + 2), *front, x1 - x0 - 6, 7, 3.8)
    w = (x1 - x0 - 14) / 2
    for h in (z + 15, z + 25.6):
        carved((x0 + 4, y1 - 3.6, h), *left, 6.4, 9.6, back=RED)
        carved((x0 + 4, y0 + 10, h), *left, 6.4, 9.6, back=RED)
        for k in (0, 1):
            carved((x0 + 5.4 + k * (w + 1.2), y0 + 3, h), *front, w, 9.6, back=RED)
    box("rust", (x0 + 3.6, mid - 8.6, z + 14.6), (1, 0, 0), (0, 17.2, 0), (0, 0, 21.4), .2, .1, tint=RED)
    sun((x0 + 2.6, mid, z + 27), 10.6)
    carved((x0 + 7, mid + 6, z + 41), *left, 12, 7.4, back=RED)
    carved((x0 + 9, mid - 9, z + 41), *front, min(12, x1 - x0 - 18), 7.4, back=RED)


def terrace(x0, y0, x1, y1, z0, z1, out=5, mat="stone", floor="gold", slab=9, rim="violet", skip=(), tones=None):
    """A step of a pyramid: walls that lean, a rim of blue stones, golden slabs."""
    rows = max(2, round((z1 - z0) / 7))
    core("dark", x0 + 6, y0 + 6, x1 - 6, y1 - 6, z0, z1 - 1)
    for i in range(rows):
        e = out * (1 - i / rows)
        for k, (a, b) in enumerate(around(x0 - e, y0 - e, x1 + e, y1 + e)):
            s = dict(skip).get(k)
            ashlar(mat, a, b, z0 + (z1 - z0) * i / rows, z0 + (z1 - z0) * (i + 1) / rows, 7, 12, 6, (lambda q, h, s=s, e=e: s(q - e, h)) if s else None, TAN, bevel=1.2)
    for a, b in around(x0 - 2, y0 - 2, x1 + 2, y1 + 2):
        ashlar(rim, a, b, z1 - 4, z1 + 2, 6, 12, 9, None, TAN, bevel=1.4)
    piece("dark", [(x0, y0, z1 - .4), (x1, y0, z1 - .4), (x1, y1, z1 - .4), (x0, y1, z1 - .4)], [(0, 1, 2, 3)], vary=0)
    flags(floor, lambda x, y: x0 + 5 < x < x1 - 4 and y0 + 5 < y < y1 - 4, x0 + 6, y0 + 6, x1 - 5, y1 - 5, slab, tones or [(.92, .9, .86), (.8, .76, .7), (1, .98, .92), (.88, .8, .66)], z1, 0, 1.4)


def mayan_site(boxes):
    """Half built: the skeletons of the blocks."""
    for b in boxes:
        mayan_block(True, *b[:4], b[5], z=b[4])


def mayan4(frame):
    """The palace of the jaguar: on a terrace of golden slabs, stairs up to the gate, which is the mouth of the beast;
    behind it two floors with winding bands and the comb with the golden sun, beside it a wing for the stores."""
    P = 15
    if frame:
        lay = lambda a, b, z0, z1, s: ashlar("stone", a, b, z0, z1, 7.4, 12, 4.6, s, TAN, bevel=1.3)
        walls(lay, -66, -58, 76, 76, 0, P - 1, (), 0)
        mayan_site([(-4, -10, 74, 74, 0, 64), (20, 14, 72, 72, 64, 98), (-60, 34, -4, 74, 0, 50)])
        return
    terrace(-66, -58, 76, 76, 0, P, 5)
    # the wing
    mayan_block(False, -58, 32, 0, 72, P + 38, {0: hole((12, 28, 12 + P, 28 + P)), 1: hole((6, 46, 0, P + 24))}, z=P, floor="gold", slab=8.6, back=RED)
    side, end = around(-58, 32, 0, 72)[:2]
    poly("dark", [(-4, 40, P), (-54, 40, P), (-54, 40, P + 24), (-4, 40, P + 24)])
    window(*side, 12, 28, P + 11, P + 21, "wood", (.2, .16, .14), (2, 0), 1.4)
    for x in (-51, -34, -17):
        with at(x, 31, P):
            drum("rosy", 5, 4.6, 0, 22, 7, 9, 4, tints=TAN)
            lathe("paint", [(5.4, 3), (5.6, 3.6), (5.6, 6), (5.4, 6.6)], 18, vary=0, tint=(.8, .75, .75))
    for i, (x, q, h, b) in enumerate(((-43, 6.4, 18, "paint"), (-26, 6, 17, "jade"))):
        jar("clay", x, 36, q, h, P + 1, band=b, tint=(.95, .9, .85))
    # the house
    mayan_block(False, -4, -10, 74, 74, P + 48, {1: hole((22, 56, 0, P + 30)), 0: hole((20, 36, P + 14, P + 28), (56, 62, 0, 99))}, z=P, floor="gold", slab=8.6, back=RED)
    s0 = (-4, 74), (-4, -10)
    for q in (48, 64):
        window(*s0, q, q + 10, P + 12, P + 26, "wood", (.2, .16, .14), (1, 0), 1.4)
    mayan_block(False, 16, 10, 72, 72, 98, {0: hole((10, 22, 74, 88), (40, 52, 74, 88)), 1: hole((22, 34, 74, 88))}, z=P + 48, floor="gold", slab=8.6, back=RED)
    for a, b, qs in (((16, 72), (16, 10), (10, 40)), ((16, 10), (72, 10), (22,))):
        d, o = face(a, b)
        for q in qs:
            poly("dark", [V((*a, h)) + d * t + o * .4 for t, h in ((q + 12, 74), (q, 74), (q, 86), (q + 12, 86))])
            box("rosy", V((*a, 71)) + d * (q - 3), o * 4, UP * 3.4, d * 18, 1, .4, tint=(1.1, 1.1, 1.04))
    for x, y, z in ((-3, -9, P + 49), (73, -9, P + 49), (17, 11, 99), (71, 11, 99), (17, 71, 99), (-57, 33, P + 39), (-57, 71, P + 39)):
        cube(x, y, z, 12, 11)
        rock("brass", (x, y, z + 13.4), (4, 4, 3.4), .8, .05)
    crest(28, 26, 64, 66, 99)
    # gate and stairs
    with at(35, -10, 0, 90):
        with at(-17):
            jaguar(P, 1.06)
    with at(35, -58, 0, 90):
        steps(36, P + 1, 3, 8, ramp=9)
    for x in (12, 58):
        bowl(x, -50, P + 2, .9)
    # the court
    for x, y, q, h, b in ((-54, 18, 7, 21, "violet"), (-44, 24, 6, 17, "jade"), (-16, 22, 7, 20, "paint")):
        jar("clay", x, y, q, h, P + 1, band=b, tint=(r(.9, 1.1), r(.9, 1), .85))
    for x, y, k in ((-32, 20, 7), (-24, 12, 6.4)):
        sack(x, y, k, P + 1, (1, .92, .8))
    basket("clay", "clay", -52, -2, 7.4, 10, P + 1)
    for i in range(13):
        w = i * 137.5
        p = polar(w, 5.4 * math.sqrt(i / 13), 11 + P + 2.4 * (1 - i / 13)) + V((-52, -2, 0))
        tube("straw", (p, p + polar(r(0, 360), 4.4, 1.4)), [1.5, .7], 6, tint=(1.1, 1, .7))
    with at(-44, -36, P):                      # the stone with the deeds of the king
        box("violet", (-9, -7, 0), (18, 0, 0), (0, 14, 0), (0, 0, 5), 1.4, .4)
        box("rosy", (-4, -6, 5), (8, 0, 0), (0, 12, 0), (0, 0, 32), 2.4, .5, tint=(1.05, 1.02, .96))
        glyphs((-4, 4.6, 8), V((0, -1, 0)), V((-1, 0, 0)), 9.2, 26, 4)
        glyphs((-3, -6, 8), V((1, 0, 0)), V((0, -1, 0)), 6, 26, 3.4)
    for x, y in ((-80, 20), (-64, -74), (92, -56), (-82, 64), (2, -92)):
        grass("grass", x, y, 11, 12, 4)


def thatch(x0, y0, x1, y1, z0, z1, tip, over=8, tones=None, layers=11, mat="straw"):
    """Four slopes of straw that lean together."""
    tones = tones or [(1, 1, 1), (.84, .74, .55), (1.1, 1.05, .95), (.6, .48, .32), (.95, .85, .6)]
    for a, b in around(x0, y0, x1, y1):
        d, o = face(a, b)
        u, v = V((*a, z0)) + (o - d) * over, V((*b, z0)) + (o + d) * over
        p, q = V((*a, z1)) + (d - o) * tip, V((*b, z1)) - (d + o) * tip
        piece("rust", [x - UP * 1.2 for x in (u, v, q, p)], [(0, 1, 2, 3)], vary=0, tint=(.5, .42, .3))
        down = ((u + v) / 2 - (p + q) / 2).normalized()
        n = d.cross(down).normalized()
        n = n if n.z > 0 else -n
        place = lambda s, t, u=u, v=v, p=p, q=q: (p.lerp(q, s).lerp(u.lerp(v, s), t), down, n)
        straw(mat, place, lambda t, u=u, v=v, p=p, q=q: (q - p).length + ((v - u).length - (q - p).length) * t, layers, 14, 1.05, .85, tones, 1.8, .2)


# ---- Trojans ---------------------------------------------------------------------------------------------------------

def horse(p, out, size=1.0, mat="brass"):
    """The head of a horse, as on the helmets and gates of the Trojans; it looks to `out` (degrees)."""
    with at(*p, out, size):
        lathe("cream", [(9, 0), (9.4, 2), (8, 4), (7.4, 6), (.1, 6)], 18, vary=.05)
        tube(mat, ((-5, 0, 4), (-4, 0, 10), (-2, 0, 17), (1.6, 0, 24), (5.6, 0, 29)), [7.4, 6.2, 5.2, 4.6, 4], 12, wobble=.03, vary=.05)
        tube(mat, ((3, 0, 30), (7, 0, 28.4), (12, 0, 24), (17, 0, 18.6), (18.6, 0, 16.4)), [3.4, 4.3, 3.5, 2.7, 2.2], 12, wobble=.03, vary=.05)
        for s in (-1, 1):
            blade(mat, (4, s * 2.2, 31), (-1, s * 1.2, 7), 3.4, (1, 0, 0), 0, tint=(1.2, 1.15, 1.1))
            rock("dark", (9.4, s * 3.5, 27), (1.2, .7, 1), 1, 0, fine=1)
            rock("dark", (17.6, s * 1.9, 18), (.8, .5, .6), 1, 0, fine=1)
        for i in range(10):
            t = i / 9
            q = V((5 - 13 * t + 4 * t * (1 - t), 0, 34 - 27 * t))
            box("steel", q - V((0, 1.4, 0)), (0, 2.8, 0), V((-5.6, 0, 1.6 - 3 * t)), V((-1.5, 0, -3)), .5, .3, tint=(.55, .8, 1.5))


def merlons(a, b, z, wide=9, high=13, gap=6, deep=7, mat="blue"):
    """Pointed teeth on a wall."""
    d, o = face(a, b)
    L = (V((*b, 0)) - V((*a, 0))).length
    n = max(1, round((L + gap) / (wide + gap)))
    w = (L + gap) / n
    for i in range(n):
        p = V((*a, z)) + d * (i * w) - o * (deep - 1)
        k, h, t = w - gap, high * r(.92, 1.08), rnd.choice(COOL)
        box(mat, p, o * deep, UP * h * .72, d * k, 1.3, .5, tint=t)
        q = p + UP * h * .72
        vs = [q, q + d * k, q + d * k + o * deep, q + o * deep, q + d * k * .28 + UP * h * .42, q + d * k * .72 + UP * h * .42, q + d * k * .72 + o * deep + UP * h * .42, q + d * k * .28 + o * deep + UP * h * .42]
        piece(mat, vs, [(0, 1, 5, 4), (3, 7, 6, 2), (0, 4, 7, 3), (1, 2, 6, 5), (4, 5, 6, 7)], [o, d, UP], tint=t)


def column(x, y, z0, z1, q=6, tints=((1.12, 1.12, 1.1), (.95, .97, 1), (1.24, 1.24, 1.2))):
    """A fluted column with rings of brass."""
    with at(x, y, z0):
        z = z1 - z0
        box("blue", (-q - 2, -q - 2, 0), (2 * q + 4, 0, 0), (0, 2 * q + 4, 0), (0, 0, 5), 1.5, .4, tint=COOL[2])
        drum("cream", q, q * .92, 5, z - 7, 9, q * 1.1, q, None, list(tints), bevel=1)
        for i in range(12):
            tube("blue", (polar(i * 30, q + .1, 6), polar(i * 30, q * .93, z - 8)), q * .09, 4, wobble=0, tint=(.8, .8, .9))
        for h in (7, z - 9):
            lathe("brass", [(q, h), (q * 1.24, h + 1), (q * 1.24, h + 2.2), (q, h + 3)], 20, vary=0)
        lathe("cream", [(q, z - 7), (q * 1.4, z - 3.4), (q * 1.4, z - 3)], 18, vary=.05, tint=CREAM[0])
        box("cream", (-q - 2.4, -q - 2.4, z - 3.4), (2 * q + 4.8, 0, 0), (0, 2 * q + 4.8, 0), (0, 0, 3.4), 1, .3, tint=CREAM[2])


def pediment(px, z, half, K, back, columns, q=5.6):
    """A porch on columns with a gable of mosaic, in front of a wall at x = back; it looks to -x. z: under its beam."""
    for y in columns:
        column(px + 7, y, 0, z, q)
    n = round(half / 6)
    w = 2 * half / n
    for i in range(n):
        box("cream", (px - 2, -half + i * w, z), (11, 0, 0), (0, w * .97, 0), (0, 0, 6), 1, .3, tint=CREAM[i % 3])
        box("cream", (px - 4, -half - 2 + i * (w + 4 / n), z + 11), (15, 0, 0), (0, w, 0), (0, 0, 3.4), .9, .3, tint=CREAM[(i + 1) % 3])
        rock("brass", (px - 1, -half + (i + .5) * w, z + 8.4), (1.5, 1.9, 1.9), 1, 0, fine=1)
    for y in (-half, half - 5):
        box("cream", (px + 8, y, z), (back - px - 6, 0, 0), (0, 5, 0), (0, 0, 6), 1, .3, tint=CREAM[1])
        box("steel", (px + 1, y + .8, z + 6), (back - px, 0, 0), (0, 3.4, 0), (0, 0, 5), .4, .1, tint=(.6, .85, 1.5))
    box("steel", (px - .6, -half + 1, z + 6), (7, 0, 0), (0, 2 * half - 2, 0), (0, 0, 5), .4, .1, tint=(.6, .85, 1.5))
    core("dark", px + 6, -half + 6, back, half - 6, z + 2, z + 13)
    g, m = z + 13, 6
    A = [V((px + 1, half - 4, g + 1)), V((px + 1, -half + 4, g + 1)), V((px + 1, 0, g + K - 3))]
    poly("dark", A)
    for i in range(m):
        for j in range(2 * (m - i) - 1):
            u, v = (A[1] - A[0]) / m, (A[2] - A[0]) / m
            p = A[0] + v * i + u * (j // 2)
            t = [p, p + u, p + v] if j % 2 == 0 else [p + u, p + u + v, p + v]
            c = sum(t, V((0, 0, 0))) / 3
            piece("pane", [c + (x - c) * .86 - V((.8, 0, 0)) for x in t], [(0, 1, 2)], tint=mix((SAPPHIRE, RUBY, SAPPHIRE, TOPAZ, SAPPHIRE)[(i * 2 + j) % 5], (.1, .1, .1), .15), vary=.25)
    q_, k = half + 4, K / half
    for e in (-1, 1):
        a, u, w = V((px - 5, 0, g + K + 2)), V((back - px + 34, 0, 0)), V((0, e * q_, -q_ * k))
        sheet("dark", a, u, w)
        tiles("orange", a, u, w, max(5, round(u.x / 9)), 5, 2.1, BURNT, curve=1.4, askew=1.8, lift=2.2)
        n = normal(u, w)
        for i in range(5):
            box("cream", a - V((1.4, 0, 0)) + w * (i + .03) / 5 - n * 1, V((6.4, 0, 0)), n * 4.6, w * .94 / 5, 1.1, .3, tint=CREAM[i % 3])
    for i in range(int((back - px + 34) / 10)):
        box("cream", (px - 6 + i * 10, -3.6, g + K + 3), (9.5, 0, 0), (0, 7.2, 0), (0, 0, 3.6), 1.2, .3, tint=CREAM[i % 3])


def trojan4(frame):
    """The palace: a white hall under burnt tiles with four columns and a gable of mosaic before its door, behind it the
    tower with pointed teeth, at the side a colonnade with a garden on its roof; in the court the head of the horse."""
    W = lambda a, b, q=2.4, **k: beam("wood", a, b, q, **k)
    x0, y0, x1, y1, H, R = 14, -44, 78, 42, 58, 30
    tx0, ty0, tx1, ty1, T = 32, 34, 78, 80, 108
    lx0, ly0, lx1, ly1, L = -60, 30, 18, 72, 38
    blue = lambda a, b, p, q, s: ashlar("blue", a, b, p, q, 7.4, 12, 5, s, COOL, bevel=1.4)
    if frame:
        site(blue, "wood", [(x0, y0, x1, y1, 0, H, R, "y"), (tx0, ty0, tx1, ty1, 0, T, 0, "y"), (lx0, ly0, lx1, ly1, 0, L, 0, "x")], W)
        return
    # the colonnade with the garden
    whitewash(lx0, ly0, lx1, ly1, 0, L, {1: hole((8, 70, 0, 30)), 0: hole((14, 28, 13, 27))}, 12)
    side, end = around(lx0, ly0, lx1, ly1)[:2]
    poly("dark", [(lx1 - 6, ly0 + 8, 0), (lx0 + 7, ly0 + 8, 0), (lx0 + 7, ly0 + 8, 31), (lx1 - 6, ly0 + 8, 31)])
    window(*side, 14, 28, 13, 27, "wood", (.3, .34, .42), (1, 1), 1.7)
    for x in (lx0 + 12, lx0 + 31, lx0 + 50):
        column(x, ly0, 0, 31, 4.6)
    for a, b in around(lx0 - 2, ly0 - 2, lx1, ly1 + 2):
        ashlar("cream", a, b, L - 5, L + 1, 6, 12, 5, None, CREAM, bevel=1.1)
    flags("flag", lambda x, y: lx0 + 3 < x < lx1 and ly0 + 3 < y < ly1, lx0 + 3, ly0 + 3, lx1, ly1 - 3, 9, [(1, 1, 1), (.85, .85, .88), (1.1, 1.08, 1.05)], L, 0)
    for a, b in around(lx0, ly0, lx1, ly1)[:2]:   # balustrade
        d, o = face(a, b)
        n = round((V((*b, 0)) - V((*a, 0))).length / 7)
        for i in range(n + 1):
            p = V((*a, L + 1)) + (V((*b, 0)) - V((*a, 0))) * i / n - o * 2
            tube("cream", (p, p + UP * 4, p + UP * 8), [1.6, 2.6, 1.5], 7, tint=CREAM[i % 3])
        beam("cream", V((*a, L + 10)) - o * 2, V((*b, L + 10)) - o * 2, 2.6, 1.6)
    for x in (lx0 + 8, lx0 + 34, lx0 + 60):       # an arbour on it
        for y in (ly0 + 14, ly1 - 4):
            W((x, y, L), (x, y, L + 26), 1.9)
        W((x, ly0 + 8, L + 27), (x, ly1 + 2, L + 27), 1.8)
    for y in (ly0 + 12, ly0 + 24, ly1 - 6):
        W((lx0 + 2, y, L + 30), (lx1 - 2, y, L + 30), 1.7)
    ivy([(r(lx0, lx1 - 8), r(ly0 + 8, ly1), L + 31 + r(0, 5)) for _ in range(230)], 4.6, None, BLOOMS, .16)
    ivy([(lx0 - 2 - r(0, 3), r(ly0 + 4, ly1 - 10), L + 4 - abs(rnd.gauss(0, 14))) for _ in range(70)], 4, None, BLOOMS, .16)
    # the hall
    whitewash(x0, y0, x1, y1, 0, H, {}, 14)
    for a, b in around(x0 - 2, y0 - 2, x1 + 2, y1 + 2):
        ashlar("cream", a, b, H - 5, H, 5, 12, 5, None, CREAM, bevel=1.1)
    m = (x0 + x1) / 2
    timbers("wood", x0, y0, x1, y1, H, R, "y", 2.5, 7, 6)
    poly("plaster", [(x0, y0, H), (x1, y0, H), (m, y0, H + R)])
    for a, u, w in pitch(x0, y0, x1, y1, H + 3.6, R, "y", 8, 7):
        sheet("dark", a, u, w)
        tiles("orange", a, u, w, 11, 7, 2.1, BURNT, curve=1.6, sag=1.4, askew=2.4, lift=2.2)
        n = normal(u, w)
        for i in range(5):
            box("cream", a - V((0, 1, 0)) + w * (i + .04) / 5 + n * 1.6, V((0, 6.4, 0)), n * 3.4, w * .92 / 5, 1.1, .4, tint=rnd.choice(CREAM))
    a, u, _ = pitch(x0, y0, x1, y1, H + 3.6, R, "y", 8, 7)[0]
    for i in range(12):
        box("cream", a + u * (i + .04) / 12 + V((-4, 0, 1.4)), V((8, 0, 0)), UP * 3.8, u * .92 / 12, 1.4, .4, tint=rnd.choice(CREAM))
    side = (x0, y1), (x0, y0)
    for q in (20, 46, 68):
        window(*side, q, q + 11, 26, 44, "wood", (.3, .34, .42), (1, 1), 1.7)
    # the door behind the porch
    poly("dark", [(m + 13, y0 - 1, 0), (m - 13, y0 - 1, 0), (m - 13, y0 - 1, 33), (m + 13, y0 - 1, 33)])
    for s in (-1, 1):
        planks("brass", (m + s * 13, y0 - 2, 1), UP * 31, (s * 3, -11, 0), 2, 1.6, [(.8, .74, .7), (.95, .9, .8)], .4, .2)
        box("cream", (m + s * 16 - 3, y0 - 4, 0), (6, 0, 0), (0, 5, 0), (0, 0, 36), 1, .3, tint=CREAM[2])
    with at(m, y0, 0, 90):
        for i in range(2):
            box("cream", (-34 - i * 6, -36, 0), (36, 0, 0), (0, 72, 0), (0, 0, 5 - i * 2.4), 1.2, .3, tint=CREAM[i])
        with at(0, 0, 4):
            pediment(-31, 36, 33, 24, 2, (-26, -9.5, 9.5, 26), 5)
    # the tower
    whitewash(tx0, ty0, tx1, ty1, 0, T, {}, 30, 10)
    for a, b in around(tx0 - 3, ty0 - 3, tx1 + 3, ty1 + 3):
        ashlar("blue", a, b, T - 8, T + 3, 6, 12, 7, None, COOL, bevel=1.3)
        merlons(a, b, T + 3, 9, 14, 6)
    flags("flag", lambda x, y: True, tx0, ty0, tx1 - 8, ty1 - 8, 9, [(1, 1, 1), (.8, .8, .84)], T, 0)
    for s in around(tx0, ty0, tx1, ty1)[:2]:
        for q in (12, 34):
            slit(*s, q, T - 34, (1.15, 1.14, 1.1), "blue", 5, 14)
        d, o = face(*s)
        for q in (4, 23, 42):
            W(V((*s[0], T - 18)) + d * q + o, V((*s[0], T - 8)) + d * q + o * 5, 2)
    # the court
    crazy("flag", ragged(-62, -56, 20, 30, 9), -64, -58, 16, 28, 12.4, [(1, 1, 1), (.8, .8, .84), (1.12, 1.1, 1.06), (.9, .88, .8), (.7, .7, .74), (.86, .9, 1.0)], 0, "earth", (1.0, 1.25, .62))
    for i in range(2):
        with at(-30, -22):
            drum("blue", 17 - i * 4, 17 - i * 4, i * 5, i * 5 + 5, 5, 9, 6, tints=COOL, bevel=1.2)
            lathe("blue", [(16 - i * 4, i * 5 + 4.6), (.1, i * 5 + 5)], 16, vary=.05)
    with at(-30, -22, 10):
        drum("cream", 7.4, 7, 0, 14, 7, 9, 5, tints=CREAM)
        horse((0, 0, 14), 200, 1.15)
    for i, (x, y, s) in enumerate(((-50, 20, 8), (-38, 24, 7), (4, 18, 8.4), (6, 2, 7.2))):
        jar("pot", x, y, s, s * 3.2, tint=[(1, 1, 1), (1.15, 1.0, .9), (.8, .75, .75)][i % 3], band="brass" if i % 2 else None, turn=70)
    crate("wood", "wood", 2, -14, 13, 12, 0, 10, [(1.1, 1, .9), (.85, .8, .7)])
    boulders("blue", ((-64, 18, 7), (-62, -36, 8), (-40, -58, 7), (-66, 58, 6)), COOL, BLOOMS)
    ivy([(x0 - 1 - r(0, 3), y0 + abs(rnd.gauss(0, 10)), 6 + r(0, 50)) for _ in range(80)], 4, None, BLOOMS, .2)
    for x, y in ((-72, 4), (-54, -60), (92, -40), (-8, -62), (88, -58)):
        grass("grass", x, y, 10, 11, 4)
