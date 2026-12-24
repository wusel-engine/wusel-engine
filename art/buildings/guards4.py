# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Guard huts, the smallest houses of soldiers in The Settlers II: a room for two with the arms outside. They are no
towers, which the tribes have already; the door is at the front right (-y)."""
from heads4 import *


def rack(x, y, turn, wood, tip="iron", n=4, high=34, shaft=None, colors=None):
    """Spears that lean on a rail."""
    with at(x, y, 0, turn):
        for s in (-1, 1):
            beam(wood, (s * (n * 3.4), 3, 0), (s * (n * 3.4), 3, high * .62), 1.5)
        beam(wood, (-n * 3.4 - 3, 3, high * .6), (n * 3.4 + 3, 3, high * .6), 1.4)
        for i in range(n):
            u = (i - (n - 1) / 2) * 5.4 + r(-.6, .6)
            a, b = V((u, -4.4, 0)), V((u + r(-1, 1), 4.6, high + r(-1.5, 2.5)))
            tube(shaft or wood, (a, b), .95, 6, wobble=.02, tint=(1.15, 1.05, .95))
            d = (b - a).normalized()
            w = V((1.9, 0, 0))
            piece(tip, [b - d, b + d * 2 - w, b + d * 2 + w, b + d * 9, b + d * 2 - V((0, 1.1, 0)), b + d * 2 + V((0, 1.1, 0))], [(0, 1, 4), (0, 4, 2), (1, 3, 4), (4, 3, 2), (0, 2, 5), (0, 5, 1), (1, 5, 3), (5, 2, 3)], tint=(1.3, 1.3, 1.3), vary=.1)
            if colors:
                blade("cloth", b - d * 2, (r(-2, 2), -2, -8), 3, (0, -1, .2), .5, tint=colors[i % len(colors)])


def half_timbered(x0, y0, x1, y1, z0, z1, bays=3, wood="beam"):
    """The two walls one sees, of light plaster between beams, with a window in the middle of each."""
    for a, b in around(x0, y0, x1, y1)[:2]:
        d, o = face(a, b)
        L, p = (V((*b, 0)) - V((*a, 0))).length, V((*a, 0))
        poly("slab", [p + UP * z0, p + d * L + UP * z0, p + d * L + UP * z1, p + UP * z1], tint=(1.12, 1.0, .8))
        for z in (z0, z1):
            beam(wood, p + UP * z + o * .8 - d * 2, p + d * (L + 2) + UP * z + o * .8, 2.7)
        for i in range(bays + 1):
            beam(wood, p + d * L * i / bays + UP * z0 + o * .8, p + d * L * i / bays + UP * z1 + o * .8, 2.2)
        for i, k in ((0, 1), (bays - 1, -1)):
            u, v = p + d * L * (i + (k < 0)) / bays, p + d * L * (i + (k > 0)) / bays
            beam(wood, u + UP * z0 + o * .6, v + UP * z1 + o * .6, 1.7)
        window(a, b, L * (bays // 2) / bays + 3, L * (bays // 2 + 1) / bays - 3, z0 + 5, z1 - 5, wood, (1.0, .76, .32), (1, 1), 1.5, out=1.6)


def roman4(frame):
    """A guardhouse: a stone room with the arch of the gate, on it a wider floor of beams and plaster under red tiles,
    beside it arms below blue slate; before it the eagle, and fire on the wall."""
    lay = roman_lay()
    x0, y0, x1, y1, W, H, R, o = -10, -16, 40, 36, 33, 54, 38, 6
    if frame:
        site(lay, "beam", [(x0, y0, x1, y1, 0, W, 0, "y"), (x0 - o, y0 - o, x1 + o, y1 + o, W, H, R, "y")])
        for y in (-12, 30):
            beam("beam", (-40, y, 0), (-40, y, 24), 2.3)
        beam("beam", (-40, -18, 25), (-40, 36, 25), 2.4)
        return
    m = (x0 + x1) / 2
    walls(lay, x0, y0, x1, y1, 0, W, {1: hole((13, 37, 0, 30))}, 4)
    for x, y in ((x0, y0), (x1, y0), (x0, y1)):
        for i in range(4):
            box("stone", (x - 5.4, y - 5.4, i * 8.4), (10.8, 0, 0), (0, 10.8, 0), (0, 0, 8), 1.6, .5, tint=PALE[i % 3])
    with at(m, y0 - 1, 0, 90):
        voussoirs("ochre", 0, 0, 11, 15, [(1.3, 1.05, .86), (1.1, .9, .74), (1.4, 1.15, 1.0)], 9, 7.6, 8, 1.5)
        planks("board", (-2, 11, 0), UP * 23, (-10, 4, 0), 3, 1.8, [(.62, .3, .2), (.74, .38, .24), (.52, .26, .18)], .5, .3)
        flags("slab", ragged(-32, -20, -3, 20, 4), -32, -20, -3, 20, 10, [(1, 1, 1), (.86, .88, .92), (1.08, 1.06, 1.04), (.8, .82, .74)], 0, 0, 1.5, 1.2)
    # the upper floor
    a0, b0, a1, b1 = x0 - o, y0 - o, x1 + o, y1 + o
    for t in (.06, .36, .66, .96):
        beam("beam", (a0 + (a1 - a0) * t, b0 - 3, W - 1), (a0 + (a1 - a0) * t, y1, W - 1), 2.4)
        beam("beam", (a0 - 3, b0 + (b1 - b0) * t, W - 1), (x1, b0 + (b1 - b0) * t, W - 1), 2.4)
    core("dark", a0 + 2, b0 + 2, a1 - 2, b1 - 2, W, H)
    half_timbered(a0, b0, a1, b1, W + 2, H)
    hip("tile", a0, b0, a1, b1, H + 1, H + R + 3, 30, 6, 9, 8, REDS, 1.9, .28, "slab")
    c = ((a0 + a1) / 2, (b0 + b1) / 2)
    with at(*c, H + R + 1):
        lathe("ochre", [(7, 0), (6, 3), (2.4, 5), (4, 8), (3, 11), (.1, 13)], 16, vary=.05, tint=(1.6, 1.35, .75))
    # shields beside the arch
    for q in (-20, 20):
        with at(m + q, y0 - 7, 19):
            AT.append(AT[-1] @ Matrix.Rotation(math.radians(90), 4, "X"))
            lathe("tile", [(6.6, 0), (6.2, 1.6), (2, 2.8), (.1, 3)], 22, vary=0, tint=(1.3, .5, .42))
            tube("ochre", [polar(w * 15, 6.6, 1) for w in range(25)], 1.2, 6, wobble=0, tint=(1.6, 1.4, .8))
            rock("ochre", (0, 0, 3.2), (2.4, 2.4, 1.8), 1, 0, tint=(1.6, 1.4, .8))
            AT.pop()
    # arms under slate
    for y in (-12, 10, 32):
        pier("stone", -40, y, 8, 8, 1, PALE)
        beam("beam", (-40, y, 8), (-40, y, 19), 2.2)
        beam("beam", (-45, y, 19), (x0, y, 29), 1.8)
    beam("beam", (-40, -19, 21), (-40, 39, 21), 2.3)
    a, u, w = V((x0 - 3, -20, 31)), V((0, 60, 0)), V((-34, 0, -11))
    sheet("dark", a, u, w)
    tiles("slate", a, u, w, 8, 5, 1.9, SLATES, askew=1.8, lift=1.8)
    flags("slab", ragged(-48, -20, x0 - 4, 40, 4), -48, -20, x0 - 4, 40, 10, [(1, 1, 1), (.86, .88, .92), (1.08, 1.06, 1.04), (.8, .82, .74)], 0, 0, 1.5, 1.2)
    rack(-26, 20, -90, "beam", "iron", 4, 22)
    cask("bark", "iron", -30, -7, 6, 14)
    # the wall before it, with fire and the eagle
    for a, b in (((-44, -26), (-44, -50)), ((-44, -50), (-14, -50))):
        d, e = face(a, b)
        L, n = (V((*b, 0)) - V((*a, 0))).length, 3
        for i in range(n):
            for z in range(2):
                box("stone", V((*a, z * 6.6)) + d * L * (i + .5 * z * (i < n - 1)) / n - e * (5 - z), e * (9 - z), UP * r(5.8, 6.4), d * L / n * .95, 1.3, .6, tint=rnd.choice(GREENISH), vary=.28)
    pier("stone", -44, -50, 12, 20, 3, PALE, "stone")
    torch(-44, -50, 22, s=1.25)
    eagle(52, -28, 0, 44)
    for x, y in ((-62, 10), (24, -56), (66, -10), (-60, -40)):
        grass("grass", x, y, 8, 9)


def viking4(frame):
    """A low house of logs on boulders under scales of stone, whose gable is hung with shields; behind it the mast with the
    lookout; spears in a rack, a piece of palisade, a dragon at the door."""
    x0, y0, x1, y1, Z, H, R = -16, -32, 38, 34, 9, 44, 31
    mx, my, T = -36, 36, 86
    B = lambda a, b, q=2.4, **k: beam("pale", a, b, q, **k)
    m = (x0 + x1) / 2
    for a, b in around(x0 - 4, y0 - 4, x1 + 4, y1 + 4):
        boulder_wall(a, b, 0, Z, 9)
    if frame:
        for x in (x0, x1):
            for y in (y0, (y0 + y1) / 2, y1):
                B((x, y, 0), (x, y, H), 2.6)
        viking_roof(x0, y0, x1, y1, H, R, "scale", GREYS, 9, 6, 8, 9, True, 8, size=.9)
        tube("pale", ((mx, my, 0), (mx, my, T)), 3.4, 9, "cut")
        return
    core("dark", x0 + 2, y0 + 2, x1 - 2, y1 - 2, 0, H)
    door = (17, 37)
    for i in range(6):
        z = Z + 3 + i * 5.8
        for y in (y0, y1):
            for u, v in (((x0 - 5, x0 + door[0]), (x0 + door[1], x1 + 5)) if y == y0 else ((x0 - 5, x1 + 5),)):
                tube("timber", ((u, y, z), (v, y, z)), 3, 8, "cut", .06, tint=rnd.choice(DARK))
        for x in (x0, x1):
            tube("timber", ((x, y0 - 5, z + 2.6), (x, y1 + 5, z + 2.6)), 3, 8, "cut", .06, tint=rnd.choice(DARK))
    poly("dark", [(x0 + door[1], y0 - 1, 2), (x0 + door[0], y0 - 1, 2), (x0 + door[0], y0 - 1, H), (x0 + door[1], y0 - 1, H)])
    for q in door:
        B((x0 + q, y0 - 3, 1), (x0 + q, y0 - 3, H + 2), 2.6)
    B((x0 + door[0] - 6, y0 - 4, H + 2), (x0 + door[1] + 6, y0 - 4, H + 2), 2.8)
    for i in range(6):
        q = (x1 - x0) / 2 * (1 - (i + .3) / 6.4)
        tube("umber", ((m - q, y0, H + 4 + i * 5.4), (m + q, y0, H + 4 + i * 5.4)), 3, 8, "cut", .06, tint=rnd.choice(DARK))
    shield((m, y0 - 4, H + 15), -90, 9, (1.7, .5, .36))
    viking_roof(x0, y0, x1, y1, H, R, "scale", GREYS, 9, 6, 8, 10, False, 9, size=1.05, curve=1.2, sag=1.6, pointed=.32)
    for y, c in ((-16, (.7, .9, 1.6)), (18, (1.6, 1.3, .5))):
        shield((x0 - 5, y, 27), 180, 8.6, c)
    dragon((x0 + door[0] - 9, y0 - 12, 0), -96, .8)
    planks("pale", (x0 + door[0] - 1, y0 - 5, 3), (door[1] - door[0] + 2, 0, 0), (0, -11, 0), 2, 2, None, .3, 1)
    rack(-34, 0, -90, "pale", "steel", 4, 30, "umber")
    # the lookout: a basket of boards with shields round it, a ladder, a horn, a small roof
    tube("pale", ((mx, my, 0), (mx, my, T + 34)), 3.6, 10, "cut", .05)
    for w in (30, 120, 210, 300):
        B(polar(w, 1, T - 20) + V((mx, my, 0)), polar(w, 14, T) + V((mx, my, 0)), 1.9)
        B(polar(w, 14, T) + V((mx, my, 0)), polar(w, 14, T + 19) + V((mx, my, 0)), 1.7)
    with at(mx, my, T):
        disc("timber", 17, 3, 6, DARK, 0, 2.2)
        staves("timber", [(16.4, 0), (17.6, 13)], 18, DARK, 1.6)
        for h in (2.6, 11.4):
            tube("steel", [polar(w * 15, 18.4, h) for w in range(25)], 1.1, 6, wobble=0)
        cap("scale", None, 0, 0, 20, 21, 44, 5, 7, GREYS, lift=2, belly=1, top=1.4)
        rock("bone", (0, 0, 46), (2.6, 2.6, 4), 1, .1)
    for w, c in ((186, (1.7, .5, .36)), (232, (.7, .9, 1.6)), (278, (1.6, 1.3, .5))):
        shield(polar(w, 19.4, T + 7) + V((mx, my, 0)), w, 6.6, c)
    for e in (-4, 4):
        tube("pale", ((mx - 14, my - 9 + e, 0), (mx - 9, my - 9 + e, T + 6)), 1.4, 6, "cut")
    for i in range(9):
        z = 6 + i * 8.4
        tube("pale", ((mx - 14 + 5 * z / T, my - 14.6, z), (mx - 14 + 5 * z / T, my - 3.4, z)), 1.2, 6, "cut")
    for i in range(5):                           # what is left of a palisade at the corner
        p = V((x0 - 26 + i * 7.4, y0 - 20 - i * 2, 0))
        h = 13 + (i % 2) * 3 + r(-1, 1)
        tube("pale", (p, p + UP * h, p + UP * (h + 6)), [3, 2.8, .4], 7, tint=(.8, .74, .68))
    tube("rope", [V((x0 - 28 + i * 3.4, y0 - 23.4 - i * .92, 9 + (i % 2) * .6)) for i in range(11)], 1, 5)
    for x, y, s in ((40, -36, .9), (-48, 30, .9), (-36, 48, .8), (44, 8, .9), (30, -46, .7)):
        rock("stone", (x, y, 3 * s), (8 * s, 6.6 * s, 6.4 * s), .7, .35, (polar(x), polar(x + 90), UP), tint=rnd.choice(GREY))
    cask("umber", "steel", -34, -26, 6.4, 15)
    for x, y in ((-62, 8), (52, -26), (-20, -62)):
        grass("grass", x, y, 10, 11, 4)


def standard(x, y, z, high, q, colors=((1.0, .15, .1), (.15, .35, 1.0), (.2, .8, .35), (1.0, .7, .1))):
    """A fan of long feathers round a golden disc, on a pole; it looks at whoever comes."""
    out, side = V((-.7071, -.7071, 0)), V((.7071, -.7071, 0))
    c = V((x, y, z + high))
    tube("wood", ((x, y, z), c), 1.7, 8, "clay")
    for k, (n, size) in enumerate(((13, 1), (9, .66))):
        for i in range(n):
            w = math.radians(-24 + 228 * i / (n - 1))
            d = side * math.cos(w) + UP * math.sin(w)
            blade("cloth", c + d * q * .2 + out * (k + 1), d * q * size, 4.6, out, .12, tint=colors[(i + k) % len(colors)], id=(.06 * i % 1, .4 + .3 * k, .3))
    rock("brass", c + out * 3, (q * .36, q * .36, q * .36), .95, .03, vary=.1)
    rock("jade", c + out * (3 + q * .34), (1.8, 1.8, 1.8), 1, 0)


def mayan4(frame):
    """A thick tower in two tiers of sloping stones with an orange band between them and a rim of blue stones, over it the
    wide hat of straw under which the watch sits; a shed of red boards for the spears, a painted shield, fire at the gate."""
    B = lambda a, b, q=2.4, **k: tube("wood", (a, b), q, 8, "clay", .08, **k)
    x0, y0, x1, y1, M, H, T = -22, -22, 38, 38, 33, 57, 72
    c0, c1, d0, d1 = -4, 26, -4, 26                 # the posts of the hat
    gate = (19, 41)

    def tier(mat, e0, e1, z0, z1, high, long, tints, skip=None):
        rows = round((z1 - z0) / high)
        for i in range(rows):
            e, h = e0 + (e1 - e0) * i / rows, (z1 - z0) / rows
            for k, (a, b) in enumerate(around(x0 + e, y0 + e, x1 - e, y1 - e)):
                ashlar(mat, a, b, z0 + h * i, z0 + h * (i + 1), high, long, 5, (lambda q, z, e=e: skip(q + e, z)) if skip and k == 1 else None, tints, bevel=1.1)

    if frame:
        tier("stone", 0, 2, 0, 15, 7.5, 12, TAN, hole((*gate, 0, 40)))
        for x in (x0 + 5, x1 - 5):
            for y in (y0 + 5, y1 - 5):
                B((x, y, 0), (x, y, H), 2.6)
        for a, b in around(x0 + 5, y0 + 5, x1 - 5, y1 - 5):
            for z in (M, H):
                B((*a, z), (*b, z), 2.3)
            B((*a, 15), V((*a, M)).lerp(V((*b, M)), .5), 1.7)
        for x in (c0, c1):
            for y in (d0, d1):
                B((x, y, H), (x, y, T), 2.4)
        for a, b in around(c0, d0, c1, d1):
            B((*a, T), (*b, T), 2.2)
        return
    core("dark", x0 + 9, y0 + 9, x1 - 9, y1 - 9, 0, H)
    light = [(1.16, 1.14, 1.08), (1.04, 1.0, .94), (1.2, 1.12, 1.0), (.92, .9, .92)]
    tier("stone", 0, 5, 0, M, 8.2, 13, TAN, hole((*gate, 0, 28)))
    tier("rosy", 6, 10, M + 4, H, 4.6, 7, [(.96, .94, .9), (.8, .77, .74), (1.1, 1.06, 1.0), (.88, .86, .88)])
    for i in range(4):                              # light stones at the corners
        e, h = 5 * i / 4 - 1.3, M / 4
        for k, (x, y) in enumerate(((x0 + e, y0 + e), (x1 - e, y0 + e), (x0 + e, y1 - e))):
            u, v = (11, 7) if i % 2 else (7, 11)
            box("rosy", (x if k != 1 else x - u, y if k != 2 else y - v, i * h + .3), (u, 0, 0), (0, v, 0), (0, 0, h - .7), 1.6, .5, tint=light[(i + k) % 4])
    for (a, b), (c, e) in zip(around(x0 + 5, y0 + 5, x1 - 5, y1 - 5), around(x0 + 9, y0 + 9, x1 - 9, y1 - 9)):
        for u, v, mat, z, h, out, long, tints in ((a, b, "slab", M, 4.4, 3.4, 13, [(1, 1, 1), (.86, .8, .74), (1.08, 1.04, 1)]),
                                                  (c, e, "violet", H, 8, 5, 12, [(1.05, 1.05, 1.05), (.86, .86, .9), (1.2, 1.2, 1.16)])):
            d, o = face(u, v)
            L = (V(u).to_3d() - V(v).to_3d()).length + 2 * out
            n = round(L / long)
            for i in range(n):
                box(mat, V((*u, z)) + d * (L * i / n - out) - o * 6, o * (6 + out), UP * (h + (r(-.5, .7) if h > 6 else 0)), d * (L / n - .5), 1.3, .4, tint=rnd.choice(tints))
    piece("dark", [(c0 - 8, d0 - 8, H + 4), (c1 + 8, d0 - 8, H + 4), (c1 + 8, d1 + 8, H + 4), (c0 - 8, d1 + 8, H + 4)], [(0, 1, 2, 3)], vary=0)
    for a, b in around(x0 + 5, y0 + 5, x1 - 5, y1 - 5)[:2]:       # red teeth under the band
        d, o = face(a, b)
        L = (V((*b, 0)) - V((*a, 0))).length
        for i in range(6):
            q = V((*a, M)) + d * (L * (i + .5) / 6) + o * 1.9
            piece("paint", [q - d * 4, q + d * 4, q - UP * 7.4 + o * .8], [(0, 1, 2)], tint=(.95, .8, .75), vary=.15)
    # the gate: thick posts, a lintel, a step of blue stones
    for x in (gate[0] + x0 - 6, gate[1] + x0 - 1):
        for i in range(3):
            box("rosy", (x, y0 - 2.6, i * 9), (7, 0, 0), (0, 9, 0), (0, 0, 8.6), 1.5, .5, tint=light[(i * 2 + 1) % 4])
    box("rosy", (gate[0] + x0 - 9, y0 - 3.4, 27), (40, 0, 0), (0, 10, 0), (0, 0, 7), 1.8, .6, tint=(1.18, 1.14, 1.06))
    poly("dark", [(gate[0] + x0, y0 + 7, 0), (gate[1] + x0, y0 + 7, 0), (gate[1] + x0, y0 + 7, 28), (gate[0] + x0, y0 + 7, 28)])
    poly("dark", [(gate[0] + x0 - 2, y0 - 2, .4), (gate[1] + x0 + 2, y0 - 2, .4), (gate[1] + x0 + 2, y0 + 8, .4), (gate[0] + x0 - 2, y0 + 8, .4)])
    for i in range(3):
        box("violet", (gate[0] + x0 - 6 + i * 11.6, y0 - 15, 0), (11, 0, 0), (0, 14, 0), (0, 0, 4.4), 1.2, .5, tint=(1.1, 1.1, 1.1) if i % 2 else (.92, .92, .96))
    # the hat of straw
    for x in (c0, c1):
        for y in (d0, d1):
            B((x, y, H + 4), (x, y, T + 2), 2.6)
    for a, b in around(c0, d0, c1, d1):
        d, o = face(a, b)
        B(V((*a, T)) - d * 5, V((*b, T)) + d * 5, 2.1)
    m, n = (c0 + c1) / 2, (d0 + d1) / 2
    thatch(c0, d0, c1, d1, T, T + 28, 13.4, 13, None, 12)
    for i in range(22):
        w = r(0, 360)
        blade("straw", polar(w, 1.4, T + 25) + V((m, n, 0)), polar(w, 5, 11), 1.5, (-1, -1, .4), 0, tint=rnd.choice([(1, 1, 1), (.8, .66, .45), (1.1, 1.05, .95)]))
    for h, q in ((26.5, 3.6), (29.6, 2.8)):
        tube("rust", [polar(w * 30, q, T + h) + V((m, n, 0)) for w in range(13)], 1.5, 6, wobble=0)
    # the shed of red boards and what stands in it
    s0, s1, X = 4, 38, x0 - 23
    for y in (s0 + 2, s1 - 2):
        B((X + 2, y, 0), (X + 2, y, 17), 2.3)
    B((X + 2, s0 - 2, 17), (X + 2, s1 + 2, 17), 2)
    planks("wood", (x0 + 3, s0 - 2, 30), (X - 3 - x0 - 3, 0, -13), (0, s1 - s0 + 5, 0), 6, 1.8, [(1.25, 1.1, 1.0), (.95, .85, .8), (1.4, 1.25, 1.1)], ragged=1.8)
    for i in range(6):
        for t in (.12, .88):
            rock("steel", V((x0 + 3, s0 - 2 + (s1 - s0 + 5) * (i + .5) / 6, 32.4)) + V((X - 6 - x0, 0, -13)) * t, (.9, .9, .7), 1, 0, tint=(1.2, 1.2, 1.2))
    for i, c in enumerate(((1.1, .2, .15), (.2, .4, 1.0), (1.1, .2, .15))):
        y = s0 + 12 + i * 7
        tube("clay", ((X + 11, y, 0), (x0 - 4, y - 1, 24)), 1.2, 6, tint=(1.2, 1.1, 1))
    jar("clay", X + 3, s0 + 1, 5.4, 15, 0, band="jade", tint=(1.1, 1.0, .9))
    # one great shield with feathers on the side towards the light
    p = V((x0 - 1.4, -9, 17))
    for i in range(18):
        w = math.radians(i * 20)
        blade("cloth", p + V((0, math.cos(w), math.sin(w))) * 6, V((-1.6, math.cos(w) * 8, math.sin(w) * 8)), 4.4, (-1, 0, 0), 0, tint=((1.0, .15, .1), (.15, .35, 1.0), (.2, .7, .35))[i % 3], id=(.05 * i, .5, .7))
    rock("brass", p, (2.4, 8, 8), .95, .03, vary=.1)
    rock("jade", p - V((1.8, 0, 0)), (1.8, 3, 3), 1, 0)
    bowl(gate[1] + x0 + 13, y0 - 9, 0, .95)
    for x, y in ((-52, -14), (56, -20), (-14, -44), (-58, 34)):
        grass("grass", x, y, 10, 11, 4)


def helm(z, size=1.0):
    """A helmet of bronze with its brush, as large as a man; it looks to the front left."""
    with at(0, 0, z, 215, size):
        lathe("brass", [(7.6, 0), (8.6, 4), (8.8, 9), (8, 14), (5.4, 18), (.1, 19.6)], 24, vary=.05)
        poly("dark", [(8.9, 2.4, 0), (8.9, -2.4, 0), (9.2, -2.4, 8), (9.2, 2.4, 8)])
        for s in (-1, 1):
            rock("dark", (7.6, s * 4, 9.6), (1.6, 2.2, 1.7), 1, 0, fine=1)
        bent("brass", (8.8, 0, 13), (10.6, 0, 9), (10, 0, 4), [1.4, 1.2, 1.1, 1, .8], 4)
        for i in range(12):
            w = math.radians(32 + 142 * i / 11)
            q = V((math.cos(w) * 9, 0, 9 + math.sin(w) * 10.6))
            d = V((math.cos(w), 0, math.sin(w)))
            box("steel", q - V((0, 1.7, 0)), (0, 3.4, 0), d * 8, V((-d.z, 0, d.x)) * 3.2, .7, .4, tint=(.55, .8, 1.6) if i % 3 else (1.5, 1.5, 1.4))


def trojan4(frame):
    """A round house among columns on two steps, shields of bronze between them, on its roof of burnt tiles a helmet; a
    rack of spears, vines."""
    W = lambda a, b, q=2.4, **k: beam("wood", a, b, q, **k)
    q, c, T = 24, 35, 46
    gate = lambda w, z: abs((w - 270 + 180) % 360 - 180) < 27 and z < 31
    for i in range(2):
        drum("cream", c + 10 - i * 5, c + 9.4 - i * 5, i * 3.6, i * 3.6 + 3.6, 3.6, 12, 9, None, CREAM, bevel=1)
        lathe("dark", [(c + 6 - i * 5, i * 3.6 + 3), (.1, i * 3.6 + 3)], 24, vary=0)
    if frame:
        drum("blue", q, q, 7, 18, 7.4, 11, 6, gate, COOL, bevel=1.3)
        for w in range(0, 360, 45):
            W(polar(w + 22.5, c, 7), polar(w + 22.5, c, T), 2.6)
            W(polar(w + 22.5, c, T), polar(w, 1, T + 32), 2)
        tube("wood", [polar(w * 15, c, T) for w in range(25)], 2.4, 7)
        return
    disc("flag", c + 3, 4, 10, [(1, 1, 1), (.8, .8, .84), (1.12, 1.1, 1.06), (.9, .88, .8)], 6, 1.4)
    lathe("plaster", [(q, 6), (q, T)], 30, vary=.05)
    drum("blue", q + 1.6, q + 1.4, 7, 15, 8, 11, 6, gate, COOL, bevel=1.3)
    with at(0, -q - 1, 7, 90):                     # the door
        poly("dark", [(-2, 10, 0), (-2, -10, 0), (-2, -10, 29), (-2, 10, 29)])
        for s in (-1, 1):
            box("cream", (-5, s * 11.4 - 2.4, 0), (7, 0, 0), (0, 4.8, 0), (0, 0, 29), 1, .3, tint=CREAM[1])
            planks("brass", (-4, s * 10, .5), UP * 27, (-7, -s * 1.6, 0), 2, 1.6, [(.8, .74, .7), (.95, .9, .8)], .4, .2)
        box("cream", (-6, -16, 29), (8, 0, 0), (0, 32, 0), (0, 0, 4.4), 1, .3, tint=CREAM[2])
    for w in (112.5, 157.5, 202.5, 247.5, 292.5, 337.5):
        p = polar(w, c)
        column(p.x, p.y, 6, T, 4.7)
    # the beam on the columns
    drum("cream", c + 5, c + 5, T, T + 5, 5, 13, 11, None, CREAM, bevel=1)
    lathe("steel", [(c + 3.4, T + 5), (c + 3.4, T + 10)], 40, vary=0, tint=(.6, .85, 1.5))
    for i in range(24):
        rock("brass", polar(i * 15, c + 4, T + 7.4), (1.7, 1.7, 1.9), 1, 0, fine=1)
    drum("cream", c + 7, c + 7, T + 9.6, T + 13, 3.4, 13, 13, None, CREAM, bevel=.9)
    cap("orange", None, 0, 0, c + 8, T + 13, T + 40, 8, 7, [(1, 1, 1), (.8, .74, .7), (1.2, 1.1, .95), (.9, .8, .72), (1.05, .8, .6), (.64, .56, .54)], lift=2.5, belly=3, top=8)
    roof = lambda w, t: polar(w, (c + 8) * (1 - t) + 8 * t + 12 * t * (1 - t) + 1.6, T + 15 + 27 * t)
    for w, wide, high, count in ((158, 13, .8, 150), (330, 9, .5, 70)):       # vines climb over it
        ivy([roof(rnd.gauss(w, wide * (1.1 - t)), t) for t in (high * rnd.random() ** 1.3 for _ in range(count))], 4.4, None, BLOOMS, .22)
    with at(0, 0, T + 38):
        drum("cream", 9.4, 9, 0, 5, 5, 8, 6, None, CREAM, bevel=1)
    helm(T + 43, 1.12)
    # shields between the columns
    for w in (180, 225):
        p = polar(w, c + 1, 26)
        AT.append(AT[-1] @ Matrix.Translation(p) @ Matrix.Rotation(math.radians(w), 4, "Z") @ Matrix.Rotation(math.radians(90), 4, "Y"))
        lathe("brass", [(9.4, 0), (9, 2), (4, 3.6), (.1, 4)], 26, vary=0)
        tube("steel", [polar(e * 15, 6.8, 3) for e in range(25)], .9, 5, wobble=0, tint=(.6, .85, 1.5))
        AT.pop()
        W(polar(w, c + 1, 34), polar(w, c + 1, T), .8)
    rack(-50, 14, -90, "wood", "brass", 4, 32)
    ivy([polar(rnd.gauss(152, 9), c + r(4, 9), r(6, 52)) for _ in range(110)], 4.2, None, BLOOMS, .2)
    ivy([polar(rnd.gauss(328, 8), c + r(4, 9), r(6, 46)) for _ in range(70)], 4.2, None, BLOOMS, .2)
    crazy("flag", lambda x, y: c + 11 < math.hypot(x, y) < c + 24 + 5 * noise.noise((x * .07, y * .07, 1)) and x + y < 0, -64, -64, 50, 50, 11, [(1, 1, 1), (.8, .8, .84), (1.12, 1.1, 1.06), (.9, .88, .8)], 0, "earth", (1.0, 1.25, .62))
    jar("pot", -40, -34, 6.4, 19, 1, band="brass", turn=60)
    boulders("blue", ((-58, 30, 6), (46, -34, 6), (-62, -18, 5)), COOL, BLOOMS)
    for x, y in ((-68, 6), (40, -52), (-24, -66)):
        grass("grass", x, y, 9, 10, 4)
