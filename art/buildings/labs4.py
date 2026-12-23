# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Laboratories of the alchemists: each has its still, coloured waters in glass and its own way to look at the stars."""
from four import *


def still(pot, x, y, q, z=0, turn=0, tint=(1, 1, 1), to=(24, 0, 6), rivets="iron"):
    """A copper with a long beak that leads into something else."""
    with at(x, y, z, turn):
        lathe(pot, [(q * .5, 0), (q * .86, q * .25), (q, q * .75), (q * .9, q * 1.2), (q * .55, q * 1.6), (q * .4, q * 1.75), (q * .42, q * 1.95), (q * .62, q * 2.2), (q * .6, q * 2.6), (q * .3, q * 2.95), (.1, q * 3.0)], 26, tint=tint, vary=0)
        for t, k in ((.75, 1.02), (1.78, .46)):
            tube(rivets, [polar(w * 20, q * k + .2, q * t) for w in range(19)], q * .08, 6, wobble=0)
        for w in range(0, 360, 30):
            rock(rivets, polar(w, q * 1.03, q * .75), (q * .11,) * 3, 1, 0)
        t = V(to)
        bent(pot, (q * .3, 0, q * 2.55), (t.x * .55, t.y * .5, q * 3.0), t, [q * .3, q * .3, q * .27, q * .25, q * .22, q * .2, q * .18, q * .16, q * .15, q * .14], 9, tint=tint)


def hearth(stone, x, y, q, h, z=0, turn=180, tints=WARM):
    """A round hearth, its fire towards `turn`."""
    with at(x, y, z):
        lathe("dark", [(q - 2, 0), (q - 2, h - .5), (.1, h - .5)], 16, vary=0)
        drum(stone, q, q * .94, 0, h, 4.4, 6, 3, lambda w, zz: min((w - turn) % 360, (turn - w) % 360) < 32 and zz < h * .72, tints)
        o = polar(turn)
        fire("ember", o * (q - 1.6), o, q * 1.0, h * .8, 22)


def shelf(wood, a, b, z, out, bottles, size=2.6):
    """A board on a wall with bottles."""
    d, o = face(a, b)
    a, b = V((*a, 0)), V((*b, 0))
    box(wood, a + UP * z, o * out, UP * 1.5, b - a, .4, .2)
    n = len(bottles)
    for i, c in enumerate(bottles):
        p = a.lerp(b, (i + .5) / n) + o * out * .5
        flask(p.x, p.y, size * r(.85, 1.1), z + 1.4, c, r(.5, 1.1), r(.5, .75))


def roman4(frame):
    """A stone house with a blue tiled roof, beside it an eight-sided glazed room under a copper dome that opens for a
    telescope; before it a still on a hearth and a great flask of green water, a tall chimney."""
    material("verdigris", [(30, 62, 48), (74, 128, 100), (160, 204, 164)], (.25, .25, .25), 6, (.3, .7), .4, .5, .2, crevice=.9)
    material("copper", [(92, 34, 10), (186, 88, 36), (250, 176, 110)], (.2, .2, .2), 4, (.3, .7), .25, .28, .5, crevice=.9)
    AT.append(AT[-1] @ Matrix.Scale(1.18, 4))
    roman_lab(frame)
    AT.pop()


def roman_lab(frame):
    x0, y0, x1, y1, H, R = 0, 0, 54, 66, 42, 29
    B = lambda a, b, q=2.4: beam("beam", a, b, q)
    lay = lambda a, b, z0, z1, s: ashlar("stone", a, b, z0, z1, 7, 12, 4, s, WARM)
    walls(lay, x0, y0, x1, y1, 0, 12 if frame else H, {0: hole((20, 36, 0, 32)), 1: hole((15, 37, 12, 32))})
    timbers("beam", x0, y0, x1, y1, H, R, "y", 2.5, 6, 6, frame)
    side, end = around(x0, y0, x1, y1)[:2]
    if not frame:
        gables(lay, x0, y0, x1, y1, H, R, "y", 4)
        blues = [(1, 1, 1), (.72, .8, .86), (1.2, 1.14, 1.08), (.5, .58, .64), (.9, 1.05, 1), (1.36, .96, .8), (.8, .88, .76), (.62, .76, .9)]
        for a, u, w in pitch(x0, y0, x1, y1, H + 3.4, R, "y", 7, 4):
            sheet("dark", a, u, w)
            tiles("slate", a, u, w, 9, 6, 1.6, blues, askew=2.4, lift=2.2, sag=2.6)
        a, u, _ = pitch(x0, y0, x1, y1, H + 3.4, R, "y", 7, 4)[0]
        B(a - V((0, 3, -2.6)), a + u + V((0, 3, 2.6)), 2.6)
        opening(*side, 20, 36, 0, 32, "beam", "board", 2.2, 3, [(.62, .42, .28), (.74, .5, .34)])
        window(*end, 15, 37, 12, 32, "beam", (.95, .72, .2), (2, 1), 1.7)
        planks("beam", (14, -8, 10), (24, 0, 0), (0, 8, 0), 2, 1.4, [(1, 1, 1)], .4, .2)
        for i, c in enumerate((RUBY, EMERALD, SAPPHIRE, TOPAZ)):
            flask(17 + i * 6, -4, 2.7, 11.6, c, .9, .6)
    # chimney
    with at(44, 52):
        if frame:
            drum("stone", 8.4, 8, 0, 20, 6, 8, 4, tints=WARM)
        else:
            drum("stone", 10.4, 7.6, 36, 92, 6.2, 9, 4, tints=[(.9, .92, .96), (1.04, 1.04, 1.04), (.7, .72, .78)])
            drum("stone", 11.6, 11, 60, 65, 5, 8, 4, tints=[(.95, .95, 1)])
            drum("stone", 9.4, 9.4, 90, 96, 6, 8, 4, tints=[(1.05, 1.06, 1.1)])
            lathe("dark", [(5, 96), (.1, 96)], 12, vary=0)
            smoke((0, 0, 98))
    # the glazed room, eight-sided
    cx, cy, q, h = -26, 62, 25, 44
    corner = [V((cx, cy, 0)) + polar(22.5 + 45 * i, q) for i in range(8)]
    for i in range(8):
        a, b = corner[(i + 1) % 8], corner[i]                # outside on the right
        if i in (7, 0):
            continue
        ashlar("stone", a.xy, b.xy, 0, 13, 6.4, 9, 4, None, WARM)
        B(a, a + UP * h, 2.2)
        B(b, b + UP * h, 2.2)
        B(a + UP * h, b + UP * h, 2.4)
        B(a + UP * 14, b + UP * 14, 2)
        if not frame:
            window(a.xy, b.xy, 2.6, (b - a).length - 2.6, 16, h - 2.6, "beam", [(.45, .62, .78), (.5, .7, .6), (.62, .6, .8)][i % 3], (1, 2), 1.3)
    with at(cx, cy):
        lathe("dark", [(q - 4, 0), (q - 4, h), (.1, h)], 8, vary=0)
        dome = lambda t: (q + 3.4) * math.cos(t * math.pi / 2) ** .8, lambda t: h + 2 + 27 * math.sin(t * math.pi / 2)
        if frame:
            for w in range(8):
                bent("beam", polar(22.5 + 45 * w, q, h), polar(22.5 + 45 * w, q * .78, h + 20), polar(22.5 + 45 * w, 6, h + 27), 1.9, 7)
            tube("beam", [polar(w * 45, 6, h + 27) for w in range(9)], 1.9, 6)
        else:
            n = 16
            for w in range(n):                # copper sheets, one is missing: there the telescope looks out
                if w in (9, 10):
                    continue
                e = 360 / n
                rows = 5
                for k in range(rows):
                    t0, t1 = k / rows * .88, (k + 1.05) / rows * .88
                    a = [polar(w * e, dome[0](t0) + .5, dome[1](t0)), polar(w * e + e * .97, dome[0](t0) + .5, dome[1](t0)), polar(w * e + e * .97, dome[0](t1), dome[1](t1)), polar(w * e, dome[0](t1), dome[1](t1))]
                    piece("verdigris", a, [(0, 1, 2, 3)], [a[1] - a[0], UP, a[3] - a[0]], tint=rnd.choice([(1, 1, 1), (.85, .9, .88), (1.12, 1.08, 1.02), (.95, .8, .66)]), vary=.2)
                if w % 2 == 0:
                    tube("verdigris", [polar(w * e, dome[0](t / 8 * .88) + 1, dome[1](t / 8 * .88)) for t in range(9)], 1.1, 6, wobble=0, tint=(1.15, 1.12, 1.05))
            lathe("dark", [(dome[0](t / 6) - 3, dome[1](t / 6) - 2) for t in range(6)], 24, vary=0)
            tube("beam", [polar(w * 45 + 22.5, q + 3, h + 1.4) for w in range(9)], 2.2, 6, wobble=0)
            lathe("copper", [(7, dome[1](.86)), (7.4, dome[1](.86) + 3), (3, dome[1](.86) + 6), (1.2, dome[1](.86) + 8), (2.4, dome[1](.86) + 11), (.1, dome[1](.86) + 14)], 16, vary=0)
            o = polar(214)
            tube("copper", (o * 5 + UP * (h + 10), o * 24 + UP * (h + 27)), [3.6, 3.8], 12, "dark", wobble=0)
            tube("copper", (o * 21 + UP * (h + 24.4), o * 36 + UP * (h + 37.6)), [4.6, 5], 12, "dark", wobble=0)
            for t in (.3, .98):
                p = (o * 21 + UP * (h + 24.4)).lerp(o * 36 + UP * (h + 37.6), t)
                n_ = (o * 15 + UP * 13.2).normalized()
                u, v = n_.cross(UP).normalized(), n_.cross(n_.cross(UP)).normalized()
                tube("iron", [p + (u * math.cos(k * .7) + v * math.sin(k * .7)) * 5.2 for k in range(10)], .9, 6, wobble=0)
    if frame:
        return
    # still and great flask
    hearth("stone", -21, 15, 15.4, 15, 0, 212)
    still("copper", -21, 15, 14.6, 15, -90, to=(33, 0, 6))
    cask("bark", "iron", -21, -20, 9, 19, lid=True)
    with at(-48, 32):
        drum("stone", 10, 9, 0, 6, 6, 7, 5, None, WARM)
        lathe("dark", [(8, 5), (.1, 5)], 14, vary=0)
        flask(0, 0, 12, 5, (.06, .5, .16), .8, .72)
        tube("copper", [polar(w * 20, 4.6, 29) for w in range(19)], 1.3, 6, wobble=0)
    flags("slab", ragged(-60, -30, 0, 44, 10), -60, -30, 0, 44, 8.4, [(1, 1, 1), (.8, .78, .76), (1.08, 1.05, 1), (.7, .72, .7)], -.3, 0)
    crate("board", "beam", 4, -16, 13, 11, 0, 14, [(.7, .5, .34), (.85, .64, .42)])
    flask(4, -16, 4.4, 11.4, (.7, .08, .1), 1, .6)
    for x, y in ((-66, 40), (62, -10), (24, -26), (-52, -24), (-50, 90)):
        grass("grass", x, y, 8, 9)


def viking4(frame):
    """The hall of a brewer of magic: a dark house under stone scales with crossed beams, a round tower of staves with
    iron hoops and a pointed roof; on the paved yard a great cauldron glows green over the fire before two rune stones."""
    AT.append(AT[-1] @ Matrix.Scale(1.14, 4))
    viking_lab(frame)
    AT.pop()


def viking_lab(frame):
    x0, y0, x1, y1, H, R = 0, 0, 52, 66, 44, 33
    B = lambda a, b, q=2.6, **k: beam("pale", a, b, q, **k)
    for x, y in ((x0, y0), (x1, y0), (x0, y1), (x1, y1)):
        for i in range(2):
            rock("stone", (x + r(-1, 1), y + r(-1, 1), 3 + i * 6), (9 - i * 1.6, 9 - i * 1.6, 5.4), .66, .35, tint=rnd.choice(GREYS))
        B((x, y, 8), (x, y, H), 3)
    for a, b in around(x0, y0, x1, y1):
        fieldstones("stone", a, b, 0, 8, 8, 5, None, GREYS)
        B((*a, H), (*b, H), 2.8)
        if frame:
            for t in (.33, .66):
                p = V((*a, 0)).lerp(V((*b, 0)), t)
                B(p + UP * 6, p + UP * H, 2.2)
            B((*a, 26), (*b, 26), 2.1)
    side, end = around(x0, y0, x1, y1)[:2]
    if not frame:
        core("dark", x0 + 3, y0 + 3, x1 - 3, y1 - 3, 0, H)
        for a, b in around(x0, y0, x1, y1):
            L = (V((*b, 0)) - V((*a, 0))).length
            for i in range(6):
                tube("umber", (V((*a, 10 + i * 5.8)), V((*b, 10 + i * 5.8))), 3.2, 8, "cut", .06, tint=rnd.choice(DARK))
        opening(*side, 38, 56, 6, 36, "pale", "umber", 2.6, 0, [(1.2, 1, .9), (.9, .78, .7)], 3)
        window(*end, 15, 37, 17, 34, "pale", (.4, .9, .35), (2, 1), 1.7, out=3)
        for i in range(6):
            q = 26 * (1 - (i + .4) / 6.6)
            tube("umber", ((26 - q, y0, H + 3 + i * 5.4), (26 + q, y0, H + 3 + i * 5.4)), 3.1, 8, "cut", .06, tint=rnd.choice(DARK))
        g = V((26, y0 - 5, H + 12))           # the sign of the craft in the gable
        tube("steel", [g + V((7 * math.cos(w * .5236), 0, 7 * math.sin(w * .5236))) for w in range(13)], 1.6, 6, wobble=0, tint=(1.2, 1.2, 1.2))
        rock("glass", g, (5.6, 3, 5.6), 1, 0, tint=(.25, .8, .2), vary=0)
    viking_roof(x0, y0, x1, y1, H, R, "shingle", WOODS, 12, 7, 9, 11, frame, 10, curve=1.2, sag=2)
    # the tower
    with at(-24, 76):
        q, h = 26, 56
        drum("stone", q + 4, q + 2, 0, 9, 9, 10, 7, tints=GREYS)
        if frame:
            for w in range(0, 360, 45):
                tube("pale", (polar(w, q, 4), polar(w, q + 2, h)), 2.6, 8, "cut")
                B(polar(w, q + 10, h - 6), polar(w, 2, h + 46), 2.2)
            for z in (32, h):
                tube("pale", [polar(w * 12, q + 1, z) for w in range(31)], 2.4, 7, wobble=.05)
        else:
            staves("umber", [(q, 7), (q + 1, 20), (q + 2, 40), (q + 2, h)], 26, DARK)
            for z in (15, 47):
                tube("steel", [polar(w * 10, q + 2.4, z) for w in range(37)], [2.6] * 37, 6, wobble=0)
                for w in range(150, 330, 20):
                    rock("bone", polar(w, q + 5, z), (1.3, 1.3, 1.3), 1, 0)
            for w in (190, 240):
                o, d = polar(w), polar(w + 90)
                c = o * (q + 2.4)
                window((c + d * 7).xy, (c - d * 7).xy, 0, 14, 22, 40, "pale", (.96, .74, .3), (1, 1), 1.7, out=1)
            lathe("dark", [(q + 9, h - 4), (.1, h - 2)], 24, vary=0)
            cap("scale", None, 0, 0, q + 11, h - 6, h + 44, 9, 8.6, GREYS, belly=-3.4, top=3, lift=2, round_=True)
            for w in range(0, 360, 45):       # ribs of steel
                f = lambda t: (q + 11 + (3 - q - 11) * t - 3.4 * 4 * t * (1 - t), h - 6 + 50 * t)
                tube("steel", [polar(w + 12, f(t / 8)[0] + 3, f(t / 8)[1] + 1.4) for t in range(9)], 1.7, 6, wobble=0)
            tube("pale", ((0, 0, h + 40), (0, 0, h + 54), (-4, -3, h + 62)), [3.4, 3, 1.4], 8, "cut", .15)
            smoke((0, 0, h + 60))
    if frame:
        return
    # the yard with the cauldron
    pale = [(1, 1, 1), (.84, .8, .76), (.94, .86, .78), (.7, .7, .72), (.8, .8, .78)]
    flags("pave", ragged(-66, -24, -4, 46, 10), -66, -24, -4, 46, 9, pale, -.2, 0, 1.3, 1.2)
    cx, cy, k = -32, 10, 1.42
    for i in range(9):
        w = i * 360 / 9
        rock("stone", (cx + 19 * math.cos(math.radians(w)), cy + 19 * math.sin(math.radians(w)), 2.4), (6, 5.4, 4.6), .7, .35, tint=rnd.choice(GREYS))
        tube("umber", (V((cx, cy, 3)) + polar(w, 14, -1), V((cx, cy, 6))), 2.3, 6, "cut")
    heap("ember", cx, cy, 13, 4, 2.6, 46, 1.6)
    for w in (75, 195, 315):
        tube("pale", (V((cx, cy, 0)) + polar(w, 25), V((cx, cy, 62)) - polar(w, 4)), 2.5, 8, "cut")
    tube("rope", [V((cx, cy, 55)) + polar(w * 45, 5) for w in range(9)], 1.6, 6)
    with at(cx, cy, 9, 0, k):
        lathe("steel", [(3, 0), (9, 2), (12.4, 7), (12.6, 12), (10.6, 16), (12, 18), (10.4, 18.4), (10, 16)], 24, vary=0, tint=(.62, .62, .64))
        tube("steel", [polar(w * 20, 12.8, 9) for w in range(19)], 1.1, 6, wobble=0)
        lathe("glass", [(10.4, 16.6), (6, 17.6), (.1, 18.2)], 20, vary=0, tint=(.1, .56, .06))
        for i in range(11):
            rock("glass", polar(i * 137.5, 1.6 + (i % 4) * 2.2, 17.6), (1.9, 1.9, 1.6), 1, 0, tint=(.3, .85, .14))
        for w in (15, 195):
            tube("bone", [polar(w, 12.9, 14) + V((0, 0, 3 * math.sin(j * .8))) + polar(w + 90, 2.6 * math.cos(j * .8)) for j in range(9)], .8, 5, wobble=0)
        smoke((0, 0, 20))
    # rune stones
    for x, y, s, lean in ((-62, 38, 1.15, -.08), (-52, -24, 1.0, .06)):
        with at(x, y, 0, turn=r(-10, 10), scale=s):
            rock("stone", (0, lean * 20, 15), (5.4, 9.4, 18), .66, .5, tint=(.74, .75, .72))
            leaves("moss", [(-5 + r(-1, 1), r(-8, 8), r(0, 9)) for _ in range(20)] + [(r(-3, 1), lean * 40 + r(-6, 6), r(29, 33)) for _ in range(10)], 2.6)
            rock("stone", (2, 4, 1), (8, 9, 4), .7, .35, tint=rnd.choice(GREYS))
            for z, w in ((23, 0), (15, 1), (7, 0)):
                for q0, q1, v0, v1 in (((-3, -3, -2.8, 2.8), (-3, 2.4, 2.8, .4)) if w else ((-1, -1, -3, 3), (-1, 3.2, 2.6, 0), (-1, 3.2, 0, 2.6))):
                    tube("glass", ((-5.8, lean * 20 + q0, z + v0), (-5.8, lean * 20 + q1, z + v1)), 1.1, 5, wobble=0, tint=(.16, .6, .16))
    # flasks and casks along the shaded side
    planks("pale", (4, -10, 13), (44, 0, 0), (0, 9, 0), 2, 1.8, None, .4, .4)
    for x in (8, 44):
        tube("pale", ((x, -8, 0), (x, -8, 13)), 2, 8, "cut")
    for x, q, c in ((11, 5, (.55, .1, .75)), (24, 5.8, (.1, .5, .15)), (37, 4.8, (.75, .3, .06))):
        flask(x, -6, q, 14.6, c, .9, .7)
    cask("umber", "steel", 60, -8, 8, 20)
    blooms = [(1.0, .2, .24), (.95, .1, .12), (1.1, .5, .4)]
    ivy([(x1 / 2 + s * (4 + 30 * t), y1 + 8 - abs(rnd.gauss(0, 15)), H + R + 9 - (R + 8) * t + 3 * math.sin(t * 3)) for s in (-1, 1) for t in (r(0, 1) for _ in range(75))], 4.2, None, blooms, .14)
    ivy([(x0 - 9 - r(0, 3), 44 + r(-8, 8), H - 2 - abs(rnd.gauss(0, 12))) for _ in range(40)], 4, None, blooms, .14)
    boulders("stone", ((-64, 74, 8), (-58, 58, 6), (-74, 62, 5), (56, -22, 8), (46, -26, 5.4), (68, 2, 7), (-16, -30, 6), (-26, -34, 4.6)), None, [(1, .3, .7), (1.1, 1.1, 1.1), (1, .2, .5)])
    for x, y in ((-74, 14), (34, -26), (70, -22), (-66, -14), (-58, 88), (4, -30)):
        grass("grass", x, y, 12, 12, 4)


def mayan4(frame):
    """A house of cut stones in steps with the painted band of the tribe; on its roof the round tower of a stargazer under
    a stone dome, slit open for a brass tube; built against it a still of brass over the fire and a great flask."""
    AT.append(AT[-1] @ Matrix.Scale(1.1, 4))
    mayan_lab(frame)
    AT.pop()


def mayan_lab(frame):
    x0, y0, x1, y1, H = 0, 0, 76, 78, 44
    gate = (14, 40)
    mayan_block(frame, x0, y0, x1, y1, H, {0: hole((*gate, 0, 30)), 1: hole((16, 28, 13, 25)), -1: [gate]}, "fret", 0, floor="stone")
    side, end = around(x0, y0, x1, y1)[:2]
    d, o = face(*side)
    if not frame:
        poly("dark", [V((*side[0], z)) + d * q + o * .2 for q, z in ((gate[1], 0), (gate[0], 0), (gate[0], 30), (gate[1], 30))])
        for i, c in enumerate(((.62, .1, .1), (.1, .42, .24), (.66, .46, .1), (.14, .18, .46), (.62, .1, .1))):
            box("cloth", (x0 - 1, y1 - gate[1] + 2 + i * 4.4, 3), (-.9, 0, 0), (0, 4.3, 0), (0, 0, 26), .3, .2, tint=c)
        e, n = face(*end)
        glyphs(V((*end[0], 13)) + e * 34 + n * 1, e, n, 34, 13.6, 4.2)
        for t in (32, 68.6):
            box("rosy", V((*end[0], 11)) + e * t, n * 3.4, UP * 18, e * 2.8, .8, .3, tint=(1.12, 1.1, 1.04))
        for q in (16,):
            poly("dark", [V((*end[0], z)) + e * t + n * .3 for t, z in ((q + 12, 12), (q, 12), (q, 24), (q + 12, 24))])
            box("rosy", V((*end[0], 9)) + e * (q - 2), n * 3.6, UP * 3, e * 16, 1, .4, tint=(1.1, 1.08, 1.04))
            for t in (3, 6, 9):
                beam("wood", V((*end[0], 12)) + e * (q + t) + n * 1, V((*end[0], 24)) + e * (q + t) + n * 1, .9)
        for i in range(2):
            box("rosy", (x0 - 8 - i * 6, y1 - gate[1] - 3, 0), (7, 0, 0), (0, 32, 0), (0, 0, 6 - i * 3), 1.4, .5, tint=rnd.choice(TAN))
    if not frame:
        talud(x0, y0, x1, y1, 0, 12, 5, {0: hole((gate[0] - 8, gate[1] + 8, 0, 40))})
        for x, y in ((x0 + 1, y0 + 1), (x1 - 1, y0 + 1), (x0 + 1, y1 - 1)):
            cube(x, y, H + 1, 12, 12)
    for q in gate:
        pier("stone", x0 - 4, y1 - q, 9.6, 12 if frame else 31, 2 if frame else 4, TAN)
    if not frame:
        box("rosy", (x0 - 10, y1 - gate[1] - 8, 31), (12, 0, 0), (0, 42, 0), (0, 0, 7), 1.6, .6, tint=(1.1, 1.08, 1.02))
        tube("brass", [V((x0 - 10.4, y1 - 27, 34.6)) + V((0, 3.4 * math.cos(w * .5236), 3 * math.sin(w * .5236))) for w in range(13)], 1, 6, wobble=0)
    # the tower of the stargazer
    with at(44, 44, H + 2):
        q, h = 29, 38
        if frame:
            drum("stone", q, q, 0, 8, 7, 10, 5, None, TAN)
            for w in range(0, 360, 45):
                bent("wood", polar(w, q - 3, 0), polar(w, q - 3, h + 10), polar(w, 4, h + 26), 2.2, 9, caps="clay")
            tube("wood", [polar(w * 15, q - 3, h) for w in range(25)], 2, 7)
        else:
            slit = 214
            near = lambda w: min((w - slit) % 360, (slit - w) % 360)
            lathe("dark", [(q - 4, 0), (q - 4, h), (q - 7, h + 14), (.1, h + 22)], 24, vary=0)
            drum("stone", q + 2, q + 1, 0, 7, 7, 11, 6, None, TAN, bevel=1.2)
            drum("stone", q, q - 1, 7, h - 8, 7, 10, 5, lambda w, z: near(w) < 14, TAN, bevel=1.2)
            n = 16
            for i in range(n):
                w = slit + 360 * (i + .5) / n
                if near(w) < 14:
                    continue
                a, b = polar(w - 360 / n * .47, q - .6), polar(w + 360 / n * .47, q - .6)
                box("rust", a + UP * (h - 8), polar(w) * 1.6, UP * 7, b - a, .3, .2, tint=(.7, .6, .55))
                box(("jade", "brass", "violet", "paint")[i % 4], a.lerp(b, .18) + polar(w) * 1.6 + UP * (h - 6.6), polar(w) * 1.2, UP * 4.2, (b - a) * .64, .5, .2)
                if i % 2 == 0:
                    u = (b - a).normalized()
                    carved(polar(w, q + .4, 11) - u * 6.4, u, polar(w), 12.8, 12.8, tint=(1.04, 1.02, .98))
            drum("rosy", q + 3, q + 3, h - 1, h + 4, 5, 11, 7, lambda w, z: near(w) < 12, TAN, bevel=1.4)
            f = lambda t: ((q - 1.6) * math.cos(t * math.pi / 2) ** .85, h + 4 + 27 * math.sin(t * math.pi / 2))
            for k in range(5):                # the dome, rings of blocks
                (r0, z0), (r1, z1) = f(k / 5), f(min(.985, (k + 1) / 5))
                m = max(6, round(2 * math.pi * r0 / 11))
                for i in range(m):
                    w0, w1 = 360 * (i + .5 * (k % 2)) / m, 360 * (i + .95 + .5 * (k % 2)) / m
                    if near((w0 + w1) / 2) < (13 if k < 4 else 0):
                        continue
                    c4 = [polar(w0, r0, z0), polar(w1, r0, z0), polar(w1, r1, z1), polar(w0, r1, z1)]
                    mid = sum(c4, V((0, 0, 0))) / 4
                    out = (mid - V((0, 0, h))).normalized() * r(1.6, 2.6)
                    piece("rosy", [p.lerp(mid, .1) + out for p in c4] + c4, [(0, 1, 2, 3), (0, 4, 5, 1), (1, 5, 6, 2), (2, 6, 7, 3), (3, 7, 4, 0)], tint=rnd.choice(TAN), vary=.25)
            for i in range(9):                # a crown of cut stones round the dome
                w = slit + 40 * (i + .5)
                p, u = polar(w, q + 1.6, h + 4), polar(w + 90)
                box("rosy", p - u * 4.4, polar(w) * -5, UP * 8.4, u * 8.8, 1, .3, tint=(1.08, 1.06, 1))
                carved(p + polar(w) * .2 - u * 3.4 + UP * 1, u, polar(w), 6.8, 6.6)
            lathe("brass", [(7, h + 30), (7.4, h + 32), (3.4, h + 35), (1.8, h + 38), (3.2, h + 42), (.1, h + 46)], 14, vary=0)
            o_ = polar(slit)                  # the tube
            a, b = o_ * 8 + UP * (h + 2), o_ * 36 + UP * (h + 22)
            tube("brass", (a, a.lerp(b, .62)), 4, 14, "dark", wobble=0)
            tube("brass", (a.lerp(b, .55), b), 5.2, 14, "dark", wobble=0)
            u = (b - a).normalized()
            v = u.cross(UP).normalized()
            w_ = v.cross(u)
            for t in (.56, .98):
                p = a.lerp(b, t)
                tube("brass", [p + (v * math.cos(j * .7) + w_ * math.sin(j * .7)) * 5.8 for j in range(10)], 1.2, 6, wobble=0, tint=(1.2, 1.15, 1))
    # what the work is done with, built against the wall in the light
    for x, y, q in ((-26, 16, 16), (-24, -20, 13)):
        with at(x, y):
            if frame:
                drum("rosy", q + 1, q, 0, 7, 7, 9, 5, None, TAN)
                continue
            drum("rosy", q + 1, q, 0, 12, 6, 9, 5, lambda w, z: min((w - 215) % 360, (215 - w) % 360) < 27 and y > 0, TAN)
            lathe("dark", [(q - 2, 0), (q - 2, 11.6), (.1, 11.6)], 16, vary=0)
            if y > 0:
                fire("ember", polar(215) * (q - 1.6), polar(215), q * .9, 12, 26)
    if frame:
        return
    still("brass", -26, 16, 15.6, 12, -90, (.72, .7, .7), (35, 2, 20), rivets="brass")
    with at(-24, -20, 11):
        flask(0, 0, 13.4, 0, (.03, .36, .22), .7, .74, clear=(.14, .27, .25))
        for t in (0, 1):
            tube("brass", [polar(w * 20, (5, 9.4)[t], (27, 3.4)[t]) for w in range(19)], 1.6, 6, wobble=0)
        for w in range(20, 380, 90):
            tube("brass", (polar(w, 9.4, 3), polar(w, 13.6, 13), polar(w, 12, 19)), 1.1, 6, wobble=0)
    smoke((-26, 16, 60))
    for x, y, q, c in ((-4, -14, 7, "paint"), (10, -12, 6, "jade"), (-46, 40, 7, "violet")):
        jar("clay", x, y, q, q * 3, band=c, tint=(1, .9, .8))
    flags("rosy", ragged(-54, -42, 2, 62, 9), -54, -42, -2, 62, 8.4, [(1, .96, .9), (.78, .74, .7), (1.1, 1.0, .88), (.9, .8, .66)], -.4, 0, 1.2)

    for x, y in ((-62, 4), (90, -10), (24, -22), (-20, 88), (-48, -36), (54, -16)):
        grass("grass", x, y, 11, 12, 4)


def trojan4(frame):
    """The house of a scholar: a round hall behind columns under weathered tiles, over its ring of marble an armillary
    sphere; joined to it a white wing under grey shingles with a chimney; before it one great flask and a still over the fire."""
    AT.append(AT[-1] @ Matrix.Scale(1.1, 4))
    trojan_lab(frame)
    AT.pop()


def trojan_lab(frame):
    cx, cy, q, h = 24, 26, 29, 58
    light = [(.98, .96, .93), (.84, .82, .8), (1.05, 1.03, 1)]
    S = lambda a, b, t=2.1, **k: beam("wood", a, b, t, **k)
    tones = [(1, 1, 1), (1.12, 1.02, .9), (.8, .72, .66), (1.05, .9, .8), (.9, .95, .9), (.66, .56, .5)]
    blooms = [(1.1, .3, .45), (.9, .15, .2), (1.1, .6, .7)]
    with at(cx, cy):
        for e, z in ((21, 0), (16, 4)):       # steps
            drum("cream", q + e, q + e, z, z + 4.6, 5, 13, 7, None, light)
            disc("cream", q + e - 2, 3, 13, [(.9, .88, .85), (.76, .74, .72), (.98, .95, .9)], z + 2.8, 1.4, inner=q - 6)
        door = lambda w, z: min((w - 205) % 360, (205 - w) % 360) < 19 and z < 40
        if frame:
            drum("rose", q, q, 8, 22, 7, 10, 5, door, COOL)
        else:
            lathe("dark", [(q - 3, 8), (q - 3, h)], 28, vary=0)
            lathe("plaster", [(q, 8), (q, h + 1)], 44, a0=227, a1=543, vary=0)
            drum("rose", q + 1, q + 1, 8, 24, 8, 11, 4, door, COOL)
            for _ in range(46):               # stones where the plaster has come off
                w, z = rnd.choice((160, 245, 285)) + r(-13, 13), 24 + abs(rnd.gauss(0, 9))
                if z < h - 4 and not door(w, z):
                    rock(rnd.choice(("rose", "blue")), polar(w, q + .3, z), (r(2.4, 3.6), 1.6, r(2, 3)), .8, .3, (polar(w + 90), polar(w), UP), vary=.35)
            poly("dark", [polar(186, q - 1, 8), polar(224, q - 1, 8), polar(224, q - 1, 38), polar(205, q + 1, 43), polar(186, q - 1, 38)])
            mouth(polar(205, q + 1, 8), polar(205).xy, 19, 34, "blue", "dark", None, 11, 5, 6, COOL)
            o, d = polar(262), polar(352)
            a, b = o * (q + 1.4) + d * 7.4, o * (q + 1.4) - d * 7.4
            window(b.xy, a.xy, 0, 14.8, 24, 42, "wood", (.96, .8, .4), (1, 1), 1.7, out=1)
        for i in range(7):                    # columns, wide apart
            w = 128 + i * 360 / 7
            p = polar(w, q + 10)
            with at(p.x, p.y, 8):
                box("blue", (-6.2, -6.2, 0), (12.4, 0, 0), (0, 12.4, 0), (0, 0, 5), 1.2, .4, tint=rnd.choice(COOL))
                t = h - 15
                if frame:
                    if i % 2 == 0:
                        S((0, 0, 4), (0, 0, t + 4), 2.4)
                    continue
                n = 10                        # fluted, with rings of brass
                lathe("cream", [(5.4, 5), (5.8, 6.4), (5, 8), (5, 24), (4.6, t)], n * 4, lambda w, i: -.8 * (abs(math.sin(w * n / 2)) < .5) if i > 1 else 0, tint=(1, .98, .95), smooth=False, vary=.05)
                for z in (8, t - 2):
                    lathe("brass", [(5, z), (6.8, z + 1), (6.8, z + 2.4), (5, z + 3.2)], 18, vary=0)
                box("cream", (-6.4, -6.4, t + 1), (12.8, 0, 0), (0, 12.8, 0), (0, 0, 4), 1, .2, tint=light[2])
        if frame:
            tube("wood", [polar(w * 10, q + 10, h) for w in range(37)], 2.2, 7)
        else:                                 # beam of stone, frieze with studs, cornice
            drum("cream", q + 15, q + 15, h - 2, h + 3.4, 6, 13, 10, None, light, bevel=.8)
            lathe("steel", [(q + 14.4, h + 3), (q + 14.4, h + 9.4)], 48, vary=0, tint=(.6, .85, 1.5))
            for i in range(28):
                p = polar(i * 360 / 28, q + 14.6, h + 6.2)
                rock("brass", p, (1.9, 1.9, 1.9), 1, 0, fine=1)
            drum("cream", q + 18, q + 18, h + 9, h + 12.6, 6, 12, 10, None, light, bevel=.8)
        if frame:
            for w in range(0, 360, 45):
                bent("wood", polar(w, q + 12, h + 4), polar(w, q * .86, h + 24), polar(w, 12, h + 33), 2.2, 9, caps="cut")
            tube("wood", [polar(w * 20, 12, h + 33) for w in range(19)], 2, 7)
        else:
            lathe("dark", [(q + 14, h + 9), (.1, h + 9)], 24, vary=0)
            cap("orange", None, 0, 0, q + 16.4, h + 11, h + 36, 8, 9.4, [(1, 1, 1), (.72, .68, .62), (1.16, 1.08, .96), (.9, .94, .74), (.56, .5, .46), (1.06, .86, .76), (.84, .8, .74)], belly=5, top=13, round_=False, lift=2.6)
            drum("cream", 14, 13.4, h + 32, h + 41, 9, 9, 6, None, light)
            lathe("dark", [(10, h + 39.6), (.1, h + 39.6)], 16, vary=0)
            c = V((0, 0, h + 60))
            lathe("brass", [(6, h + 38), (6.4, h + 41), (2.4, h + 44), (2.4, h + 45)], 12, vary=0)
            for ax, s, wd in ((V((1, .2, .1)), 17, 2.1), (V((.1, 1, .25)), 16.6, 1.8), (V((.35, -.3, 1)), 18, 2.4)):
                ax.normalize()
                u = ax.cross(V((.3, .8, .2))).normalized()
                v = ax.cross(u)
                tube("brass", [c + (u * math.cos(k * math.pi / 12) + v * math.sin(k * math.pi / 12)) * s for k in range(25)], wd, 6, wobble=0)
            rock("blue", c, (6.4, 6.4, 6.4), 1, .05, tint=(.7, .85, 1.3), vary=0)
            pts = []
            for _ in range(200):              # what grows on the roof
                w, t = r(230, 335), r(0, .8)
                if noise.noise((w * .06, t * 3, 5)) > .02:
                    e = q + 17 + (13 - q - 17) * t + 5 * 4 * t * (1 - t)
                    pts.append(polar(w, e + 3, h + 13 + 25 * t))
            ivy(pts, 4, None, blooms, .16)
    # the wing: plaster and timber under the same tiles
    x0, y0, x1, y1, H, R = 44, -40, 88, 22, 36, 24
    for i, (a, b) in enumerate(around(x0, y0, x1, y1)):
        d, o = face(a, b)
        p, L = V((*a, 0)), (V((*b, 0)) - V((*a, 0))).length
        fieldstones("rose", a, b, 0, 12, 8, 5, None, COOL)
        for z in range(0, 13 if frame else H - 4, 7):
            box("blue", p + UP * z - V((4.5, 4.5, 0)), (9, 0, 0), (0, 9, 0), (0, 0, 6.6), 1.3, .5, tint=rnd.choice(COOL))
        S(p + UP * H, V((*b, H)), 2.5)
        if not frame:
            poly("plaster", [p, V((*b, 0)), V((*b, H)), p + UP * H])
        for t in (.33, .67):
            S(p + d * L * t + UP * 11, p + d * L * t + UP * H, 2)
        S(p + UP * 13, p + d * L + UP * 13, 1.9)
        if frame:
            S(p + UP * 13, p + d * L * .33 + UP * H, 1.7)
    timbers("wood", x0, y0, x1, y1, H, R, "y", 2.3, 8, 7, frame, 0, 1)
    if not frame:
        core("dark", x0 + 3, y0 + 3, x1 - 3, y1 - 3, 0, H)
        sides = around(x0, y0, x1, y1)
        window(*sides[0], 25, 38, 16, 31, "wood", (.96, .8, .4), (1, 1), 1.6)
        window(*sides[1], 17, 28, 16, 31, "wood", (.3, .34, .42), (1, 1), 1.6)
        mid = (x0 + x1) / 2
        poly("plaster", [(x0, y0, H), (x1, y0, H), (mid, y0, H + R)])
        grey = [(.92, .84, .74), (.7, .64, .58), (1.08, 1, .88), (.8, .78, .74), (.56, .5, .46), (.95, .8, .66)]
        for a, u, w in pitch(x0, y0, x1, y1, H + 3.6, R, "y", 8, 7):      # weathered shingles between pale stones
            sheet("dark", a, u, w)
            tiles("flag", a, u, w, 8, 6, 1.9, grey, askew=2.4, lift=2, sag=1.4)
            n = normal(u, w)
            for i in range(5):
                box("cream", a - V((0, 1, 0)) + w * (i + .04) / 5 + n * 1.4, V((0, 6, 0)), n * 3.4, w * .92 / 5, 1.1, .3, tint=light[i % 3])
        a, u, _ = pitch(x0, y0, x1, y1, H + 3.6, R, "y", 8, 7)[0]
        for i in range(8):
            box("cream", a + u * (i + .04) / 8 + V((-3.8, 0, 1.4)), V((7.6, 0, 0)), UP * 3.6, u * .92 / 8, 1.3, .3, tint=light[i % 3])
        for i in range(5):                    # the beam under its gable
            box("cream", (x0 - 2 + i * 9.6, y0 - 4, H - 2), (9.3, 0, 0), (0, 5, 0), (0, 0, 5), 1, .3, tint=light[i % 3])
        eye = [V((mid, y0 - 1, H + 10)) + V((math.cos(w * math.pi / 8), 0, math.sin(w * math.pi / 8))) * 5 for w in range(17)]
        poly("pane", eye[:-1], tint=(.1, .3, .55))
        tube("brass", eye, 1.5, 6, wobble=0)
        with at(x1 - 8, y0 + 18):             # chimney
            drum("blue", 9.4, 7.6, H, H + 44, 6, 8, 5, None, COOL)
            drum("flag", 10, 10, H + 41, H + 47, 6, 8, 6, None, COOL)
            lathe("dark", [(6, H + 46), (.1, H + 46)], 12, vary=0)
            smoke((0, 0, H + 49))
        ivy([(x0 + r(8, 44), y0 - r(4, 7), H - 2 - abs(rnd.gauss(0, 13))) for _ in range(80)], 4, None, blooms, .16)
    # the vessels
    for x, y, s in ((-34, 46, 15), (4, -40, 13)):
        with at(x, y):
            drum("blue", s, s * .92, 0, 7 if frame else 12, 6, 9, 5, (lambda w, z: min((w - 215) % 360, (215 - w) % 360) < 28) if y < -20 else None, COOL)
    if frame:
        return
    with at(-34, 46, 11):
        lathe("dark", [(12, 0), (.1, 0)], 16, vary=0)
        flask(0, 0, 14, -1, (.05, .44, .24), .8, .74)
        tube("brass", [polar(w * 20, 5.2, 28) for w in range(19)], 1.7, 6, wobble=0)
        for w in range(20, 380, 90):
            tube("brass", (polar(w, 10, 0), polar(w, 14.4, 11), polar(w, 13, 18)), 1.2, 6, wobble=0)
    with at(4, -40):
        lathe("dark", [(10, 0), (10, 11.6), (.1, 11.6)], 16, vary=0)
        fire("ember", polar(215) * 11, polar(215), 13, 12, 26)
    still("brass", 4, -40, 12.4, 12, 290, (.8, .74, .66), to=(25, 0, 22))
    with at(12.5, -63.5):
        drum("blue", 8, 7.4, 0, 6, 6, 8, 5, None, COOL)
        lathe("dark", [(7, 5.6), (.1, 5.6)], 14, vary=0)
        flask(0, 0, 6.8, 6, (.5, .06, .05), .6, .7)
    jar("pot", 32, -52, 6.6, 20, tint=(1.05, .92, .85), band="brass")
    jar("pot", 44, -54, 6, 12, neck=.85, handles=False)
    crazy("flag", ragged(-62, -62, 16, 34, 8, 40), -62, -62, 18, 36, 12, [(1, 1, 1), (.8, .8, .84), (1.12, 1.1, 1.06), (.9, .88, .8), (.7, .7, .74)], -.4, "earth", (1.0, 1.25, .62))
    boulders("blue", ((-12, 74, 8), (-24, 70, 5.4), (100, -34, 8), (94, -44, 5.4), (102, 4, 6)), COOL, blooms)
    for x, y in ((-66, 44), (56, -60), (102, -40), (-30, -70), (-34, 76), (104, 8)):
        grass("grass", x, y, 10, 11, 4)
