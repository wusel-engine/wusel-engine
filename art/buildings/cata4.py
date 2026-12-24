# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Emplacements of the catapults of The Settlers II: a firm deck with room for the machine to turn, behind it a room for
the crew, stones to throw. The machine is no part of the picture: it turns and throws (`../people/engines.py`)."""
from guards4 import *



def balls(x, y, rows, q, mat, tints, z=0, turn=0):
    """Round stones in a pyramid."""
    with at(x, y, z, turn):
        for k in range(rows):
            n = rows - k
            for i in range(n):
                for j in range(n):
                    p = V(((i - (n - 1) / 2) * 2 * q, (j - (n - 1) / 2) * 2 * q, q + k * q * 1.42))
                    rock(mat, p, (q, q, q), .97, .05, tint=rnd.choice(tints))


def deck(mat, inside, x0, x1, step, z, tints, thick=1.8):
    """Boards along y; `inside(x)`: from where to where."""
    x = x0
    while x < x1:
        a, b = inside(x + step / 2)
        if b - a > 4:
            box(mat, (x + .3, a + r(-.6, .6), z), (step - .6, 0, 0), (0, 0, thick), (0, b - a, 0), .4, .2, tint=rnd.choice(tints))
        x += step


def roman4(frame):
    """A bastion of stone with a deck of boards, under a lean-to of slate the stones for the machine, the room of the crew
    in the corner under red tiles."""
    lay = roman_lay()
    x0, y0, x1, y1, Z = -56, -56, 52, 52, 30
    a0, b0, a1, b1, H = 16, 16, 52, 52, 64
    gate = (30, 56)
    if frame:
        walls(roman_foot, x0 - 5, y0 - 5, x1 + 5, y1 + 5, 0, 14, {1: hole((*gate, 0, 30))}, 0)
        site(lay, "beam", [(x0 + 3, y0 + 3, x1 - 3, y1 - 3, 0, Z - 2, 0, "y"), (a0, b0, a1, b1, Z, H - 4, 14, "y")])
        return
    g = {1: hole((gate[0], gate[1], 0, 27))}
    walls(roman_foot, x0 - 5, y0 - 5, x1 + 5, y1 + 5, 0, 20, g, 0)
    walls(lay, x0, y0, x1, y1, 18, Z, (), 5)
    core("dark", x0 + 4, y0 + 8, x1 - 4, y1 - 4, 0, Z - 1)
    for x, y in ((x0, y0), (x1, y0), (x0, y1)):      # corners
        for i in range(5):
            s = 13 - i * .8
            box("stone", (x - s / 2 - (1 if x < 0 else -1), y - s / 2 - (1 if y < 0 else -1), i * 7.4), (s, 0, 0), (0, s, 0), (0, 0, 7.2), 1.7, .5, tint=PALE[i % 3])
    for a, b in around(x0 - 2, y0 - 2, x1 + 2, y1 + 2):
        ashlar("stone", a, b, Z - 1, Z + 5, 6, 12, 6, None, PALE, bevel=1.4)
    # the gate
    with at(x0 - 5 + sum(gate) / 2, y0 - 6, 0, 90):
        voussoirs("ochre", 3, 0, 11.5, 14, [(1.3, 1.05, .86), (1.1, .9, .74), (1.4, 1.15, 1.0)], 9, 7.4, 8, 1.4)
        planks("board", (2.4, 11, 0), UP * 22, (-9, 3, 0), 3, 1.8, [(.62, .3, .2), (.74, .38, .24), (.52, .26, .18)], .5, .3)
        flags("slab", ragged(-26, -17, 0, 17, 4), -26, -17, 0, 17, 10, [(1, 1, 1), (.86, .88, .92), (1.08, 1.06, 1.04), (.8, .82, .74)], 0, 0, 1.5, 1.2)
    # the deck
    deck("board", lambda x: (y0 + 4, y1 - 4 if x < a0 else b0), x0 + 4, x1 - 4, 6.6, Z + 1, ((.62, .46, .33), (.74, .54, .38), (.52, .39, .29), (.68, .5, .34)))
    for w in range(0, 360, 30):                       # the ring on which it turns
        p, q_ = polar(w, 24) + V((-15, -15, 0)), polar(w + 30, 24) + V((-15, -15, 0))
        beam("beam", p + UP * (Z + 3.4), q_ + UP * (Z + 3.4), 1.7)
    # the room of the crew
    walls(lay, a0, b0, a1, b1, Z, H, {0: hole((12, 26, Z, Z + 24))}, 4)
    side, front = around(a0, b0, a1, b1)[:2]
    opening(*side, 12, 26, Z, Z + 23, "beam", None, 2)
    window(*front, 12, 24, Z + 13, Z + 26, "beam", (.95, .72, .3), (1, 1), 1.6)
    hip("tile", a0, b0, a1, b1, H, H + 25, 17, 8, 6, 8, REDS, 1.9, .28, "slab")
    rock("ochre", ((a0 + a1) / 2, (b0 + b1) / 2, H + 27), (3.4, 3.4, 4), 1, .05, tint=(1.6, 1.3, .7))
    # stones under slate
    lx = x0 - 29
    for y in (-14, 17, 48):
        pier("stone", lx + 5, y, 8, 7, 1, PALE)
        beam("beam", (lx + 5, y, 7), (lx + 5, y, 19), 2)
        beam("beam", (lx, y, 17), (x0 - 4, y, 27), 1.8)
    beam("beam", (lx + 5, -20, 20), (lx + 5, 54, 20), 2.2)
    a, u, w = V((x0 - 3, -22, 30)), V((0, 78, 0)), V((-29, 0, -10))
    sheet("dark", a, u, w)
    tiles("slate", a, u, w, 9, 4, 1.9, SLATES, askew=1.8, lift=1.8)
    flags("slab", ragged(lx - 6, -58, x0 - 6, 54, 5), lx - 6, -58, x0 - 6, 54, 11, [(1, 1, 1), (.86, .88, .92), (1.08, 1.06, 1.04), (.8, .82, .74)], 0, 0, 1.5, 1.2)
    balls(-73, 30, 2, 6, "stone", PALE)
    balls(-73, 3, 2, 6, "stone", GREENISH)
    balls(-74, -38, 3, 5.4, "stone", PALE, 0, 8)
    balls(38, -42, 2, 4.6, "stone", PALE, Z + 2)      # and beside the machine
    torch(x0 + 1, y0 + 1, Z + 5, s=1.1)
    eagle(x0 + 1, y1 - 1, Z + 5, 38)
    cask("bark", "iron", 26, 6, 5, 12, Z + 2)
    for x, y in ((-91, 14), (-60, -72), (66, -46), (20, -74)):
        grass("grass", x, y, 10, 11)


def viking4(frame):
    """A mound of boulders with a deck of split logs, shields round its edge; the hut of the crew under scales of stone."""
    C, Q, Z = (0, 0), 56, 27
    B = lambda a, b, q=2.4, **k: beam("pale", a, b, q, **k)
    gate = lambda w, z: abs((w - 276 + 180) % 360 - 180) < 14 and z < 24
    x0, y0, x1, y1, H, R = 10, 10, 46, 48, Z + 28, 30
    if frame:
        drum("stone", Q + 8, Q + 4, 0, 12, 11, 15, 8, gate, GREY, True)
        for w in range(0, 360, 24):
            tube("timber", (polar(w, Q - 3), polar(w, Q - 4, Z)), 2.8, 7, "cut", tint=rnd.choice(DARK))
        tube("pale", [polar(w * 12, Q - 4, Z) for w in range(31)], 2.4, 7)
        for x in (x0, x1):
            for y in (y0, y1):
                B((x, y, 0), (x, y, H), 2.4)
        viking_roof(x0, y0, x1, y1, H, R, "scale", GREYS, 8, 5, 7, 8, True, 7, size=.8)
        return
    drum("stone", Q + 8, Q - 1, 0, Z, 11, 15, 9, gate, GREY, True)
    lathe("dark", [(Q - 8, 0), (Q - 8, Z - 1), (.1, Z - 1)], 30, vary=0)
    half = lambda x: math.sqrt(max(0, (Q - 1) ** 2 - x * x))
    deck("timber", lambda x: (-half(x), half(x)), -Q, Q, 6.4, Z, DARK, 2.4)
    for i in range(24):                               # its rim: logs in short pieces
        a, b = polar(i * 15 + .8, Q), polar(i * 15 + 14.2, Q)
        tube("timber", (a + UP * (Z + 1.6), b + UP * (Z + 1.6)), 3.6, 8, "cut", .06, tint=rnd.choice(DARK))
    for i in range(9):
        p = polar(118 + i * 17, Q + 1)
        B(p + UP * (Z - 2), p + UP * (Z + 13), 2)
    tube("rope", [polar(118 + i * 4, Q + 1, Z + 12 - 1.6 * math.sin(math.pi * ((i * 4) % 17) / 17)) for i in range(35)], 1.2, 5)
    for i, w in enumerate((128, 145, 162, 179, 196, 213, 230, 247)):
        shield(polar(w - 1, Q + 5, Z + 1), w, 8.4, [(1.7, .5, .36), (.7, .9, 1.6), (1.6, 1.3, .5)][i % 3])
    # a ring of steel for the machine
    tube("steel", [polar(w * 15, 24, Z + 2.6) + V((-10, -10, 0)) for w in range(25)], 1.5, 6, wobble=0)
    # the gate
    g = polar(276, Q + 4)
    d, o = polar(6), polar(276)
    for s in (-1, 1):
        p = g + d * s * 14 + o * 3
        B(p, p + UP * 27, 3)
        dragon(g + d * s * 18 + o * 5, 276 + s * 8, .92)
    B(g - d * 21 + o * 3 + UP * 27, g + d * 21 + o * 3 + UP * 27, 3.2)
    poly("dark", [g - o * 6 + d * s * 14 + UP * z for s, z in ((1, 0), (-1, 0), (-1, 27), (1, 27))])
    shield(g + o * 7 + UP * 29, 276, 8, (1.7, .5, .36))
    crazy("pave", lambda x, y: math.hypot(x - g.x, y - g.y + 4) < 25 and math.hypot(x, y) > Q + 5, -30, -92, 42, -56, 11, [(1, 1, 1), (.84, .8, .76), (1.06, 1.05, 1.02), (.94, .86, .78)], 0, "umber", (.7, .62, .55))
    # the hut
    core("dark", x0 + 2, y0 + 2, x1 - 2, y1 - 2, Z, H)
    for a, b in around(x0, y0, x1, y1):
        d_, o_ = face(a, b)
        L = (V((*b, 0)) - V((*a, 0))).length
        planks("timber", V((*a, Z)), UP * (H - Z), d_ * L, round(L / 6), 1.8, DARK, .6, .8, warp=.8)
        for q in (0, L):
            B(V((*a, Z)) + d_ * q + o_, V((*a, H)) + d_ * q + o_, 2.4)
        B(V((*a, H)) + o_, V((*b, H)) + o_, 2.4)
    side, front = around(x0, y0, x1, y1)[:2]
    opening(*side, 12, 26, Z, Z + 21, "pale", None, 2, out=2.4)
    window(*front, 12, 24, Z + 9, Z + 21, "pale", (1.0, .7, .25), (1, 1), 1.5, out=2.6)
    m = (x0 + x1) / 2
    for i in range(5):
        q = (x1 - x0) / 2 * (1 - (i + .4) / 5.6)
        tube("umber", ((m - q, y0, H + 3 + i * 5.4), (m + q, y0, H + 3 + i * 5.4)), 2.8, 8, "cut", .06, tint=rnd.choice(DARK))
    viking_roof(x0, y0, x1, y1, H, R, "scale", GREYS, 7, 5, 7, 8, False, 8, size=.95, curve=1.2, sag=1.4, pointed=.32)
    # stones to throw
    for x, y, s in ((-66, 6, 8), (-74, -8, 7.4), (-62, -16, 7), (-68, -3, 6.6)):
        z = 14 if s == 6.6 else 0
        rock("stone", (x, y, s + z), (s, s, s), .95, .16, tint=(1.25, 1.25, 1.3))
    for x, y in ((-6, 40), (2, 33), (-12, 32), (-5, 35)):
        z = 8 if (x, y) == (-5, 35) else 0
        rock("stone", (x, y, Z + 7 + z), (5.4, 5.4, 5.4), .95, .14, tint=(1.2, 1.2, 1.26))
    for w in (104, 150, 172, 205, 236, 254, 312, 330):
        p = polar(w, Q + 12)
        rock("stone", (p.x, p.y, 3), (r(7, 11), r(6, 9), r(5, 8)), .7, .35, (polar(w), polar(w + 90), UP), tint=rnd.choice(GREY))
    for w in (142, 188, 240, 306, 326):
        p = polar(w, Q + 20)
        grass("grass", p.x, p.y, 11, 12, 4)


def mayan4(frame):
    """Two steps of a pyramid, stairs up to the golden slabs on which the machine stands, a sunshade of straw over the
    stones, fire at the corners."""
    tiers = [(-60, -60, 54, 54, 0, 17), (-48, -48, 48, 48, 17, 32)]
    B = lambda a, b, q=2.4, **k: tube("wood", (a, b), q, 8, "clay", .08, **k)
    Z = 34
    h0, h1, H = 12, 44, Z + 30
    if frame:
        lay = lambda a, b, z0, z1, s: ashlar("stone", a, b, z0, z1, 7.4, 12, 4.6, s, TAN, bevel=1.3)
        walls(lay, *tiers[0][:4], 0, 14, (), 0)
        for a, b in around(-46, -46, 46, 46):
            for i in range(4):
                p = V((*a, 0)).lerp(V((*b, 0)), i / 4)
                B(p, p + UP * Z)
            B(V((*a, Z)), V((*b, Z)))
        for x in (h0, h1):
            for y in (h0, h1):
                B((x, y, 0), (x, y, H))
                B((x + (x - 28) * .2, y + (y - 28) * .2, H - 4), (28, 28, H + 24), 2)
        return
    for i, t in enumerate(tiers):
        terrace(*t, 5, slab=8.6)
    with at(-12, -48, 0, 90):
        steps(28, Z, 6, 7, ramp=8)
    for i, ((x0, y0, x1, y1, _, z), k) in enumerate(zip(tiers, (.95, .8))):
        for x, y in ((x0 + 5, y0 + 5), (x1 - 5, y0 + 5), (x0 + 5, y1 - 5)):
            cube(x, y, z + 1, 12 * k, 11 * k)
            if i == 0:
                bowl(x, y, z + 1 + 11 * k, .78 * k)
            elif x + y < -20:
                rock("brass", (x, y, z + 3 + 11 * k), (4, 4, 4), 1, .04)
            else:
                standard(x, y, z + 11 * k, 24, 14)
    d, o = face(*around(-53, -53, 53, 53)[0])
    for i in range(4):
        carved(V((-53.6, 38 - i * 19, 20)), d, o, 10, 9, back=RED)
    for q in (22, 34):
        d, o = face((-53, -53), (53, -53))
        carved(V((q, -53.6, 20)), d, o, 10, 9, back=RED)
    # the wheel of stone on which it turns
    with at(-12, -12, Z):
        lathe("rosy", [(27, 0), (27, 2.6), (24, 3.4), (.1, 3.4)], 40, vary=0, tint=(.92, .84, .78))
        for w in range(0, 360, 30):
            box("paint" if w % 60 else "jade", polar(w - 5, 20, 3) , polar(w) * 5, polar(w + 90) * 4.4, UP * 1.3, .5, .2, tint=(.85, .75, .75))
    # sunshade
    for x in (h0, h1):
        for y in (h0, h1):
            tube("paint", ((x, y, Z), (x, y, H)), 2.8, 9, tint=(.8, .72, .72))
            tube("brass", [V((x, y, 0)) + polar(w * 45, 3.2, H - 6) for w in range(9)], .9, 5, wobble=0)
    for a, b in around(h0, h0, h1, h1):
        B((*a, H), (*b, H), 2.4)
    thatch(h0, h0, h1, h1, H + 2, H + 27, 13, 7, layers=8)
    rock("brass", (28, 28, H + 30), (3.4, 3.4, 4), .9, .05)
    balls(28, 28, 3, 5, "rosy", [(1.1, 1.05, 1), (.95, .9, .86), (1.2, 1.12, 1.05)], Z + 1)
    balls(-73, 24, 2, 7, "rosy", [(1.1, 1.05, 1), (.95, .9, .86), (1.2, 1.12, 1.05)], 0, 6)
    jar("clay", -72, 0, 6, 16, band="jade", tint=(.95, .9, .85))
    for x, y in ((-80, 44), (-74, -24), (68, -44), (-46, -96), (24, -80)):
        grass("grass", x, y, 11, 12, 4)


def trojan4(frame):
    """A round bastion of rose boulders with blue teeth at the back, its gate of white stones under a shield, a small tower
    under burnt tiles; vines and flowers."""
    W = lambda a, b, q=2.4, **k: beam("wood", a, b, q, **k)
    Q, Z = 56, 30
    rose = [(1.05, .95, .88), (.86, .78, .74), (1.2, 1.1, 1.0), (.95, .92, .9), (1.1, .92, .8)]
    gate = lambda w, z: abs((w - 276 + 180) % 360 - 180) < 15 and z < 26
    drum("rose", Q + 8, Q + 2, 0, 12 if frame else 20, 10, 14, 8, gate, rose, True)
    if frame:
        for w in range(0, 360, 24):
            W(polar(w, Q - 3), polar(w, Q - 4, Z), 2.4)
        tube("wood", [polar(w * 12, Q - 4, Z) for w in range(31)], 2.2, 7)
        with at(30, 30):
            for w in range(0, 360, 60):
                W(polar(w, 14), polar(w, 14, 70), 2.1)
                W(polar(w, 15, 68), polar(w, 1, 92), 1.9)
            tube("wood", [polar(w * 20, 14, 70) for w in range(19)], 2, 7)
        return
    lathe("dark", [(Q - 7, 0), (Q - 7, Z - 2), (.1, Z - 2)], 30, vary=0)
    drum("blue", Q + 1, Q, 18, Z + 3, 8, 12, 8, gate, COOL, bevel=1.4)
    drum("cream", Q + 2, Q + 2, Z + 2, Z + 6, 4, 12, 9, None, CREAM, bevel=1.1)
    for i in range(8):
        w = -28 + i * 21
        a, b = polar(w + 6.4, Q + 1), polar(w - 6.4, Q + 1)
        merlons((a.x, a.y), (b.x, b.y), Z + 5, 12, 16, 0, 7)
    disc("flag", Q - 5, 6, 11, [(1, 1, 1), (.8, .8, .84), (1.12, 1.1, 1.06), (.9, .88, .8)], Z - 1, 1.6)
    tube("brass", [polar(w * 15, 24, Z + 1) + V((-10, -10, 0)) for w in range(25)], 1.7, 6, wobble=0)
    for w in range(0, 360, 45):
        rock("brass", polar(w, 24, Z + 1.4) + V((-10, -10, 0)), (2.6, 2.6, 1.8), 1, 0, fine=1)
    # the gate
    g = polar(276, Q)
    with at(g.x, g.y, 0, 96):
        for s in (-1, 1):
            for i in range(4):
                box("cream", (-13, s * 15 - 4.4, i * 6.8), (17, 0, 0), (0, 8.8, 0), (0, 0, 6.5), 1.2, .3, tint=CREAM[(i + s) % 3])
        box("cream", (-15, -23, 27.2), (19, 0, 0), (0, 46, 0), (0, 0, 6), 1.2, .4, tint=CREAM[2])
        poly("dark", [(-8, 12, 0), (-8, -12, 0), (-8, -12, 28), (-8, 12, 28)])
        for s in (-1, 1):
            planks("brass", (-9, s * 11.4, .5), UP * 26, (-4, -s * 8, 0), 3, 1.8, [(.8, .74, .7), (.95, .9, .8), (.7, .66, .62)], .4, .2)
        crazy("flag", ragged(-40, -20, -8, 20, 3), -40, -20, -8, 20, 11, [(1, 1, 1), (.8, .8, .84), (1.12, 1.1, 1.06), (.9, .88, .8)], 0, "earth", (1.0, 1.25, .62))
    horse((g.x - 1, g.y - 9, 33), 276, .8)
    # the tower of the crew
    with at(30, 30):
        q, T = 17, 80
        lathe("dark", [(q - 3, 0), (q - 3, T)], 24, vary=0)
        drum("blue", q + 2, q + 1, Z - 2, Z + 14, 8, 11, 6, tints=COOL, bevel=1.3)
        lathe("plaster", [(q, Z + 12), (q - 1, T)], 36, vary=.05, tint=(.94, .93, .9))
        drum("blue", q + 1.6, q + 1.6, T - 9, T - 1, 8, 10, 4, tints=COOL)
        for w, z, h in ((222, Z + 1, 22), (190, 56, 12), (262, 56, 12)):
            o, d = polar(w), polar(w + 90)
            k = 6 if h > 20 else 3.6
            poly("dark", [o * (q + 2.4) + d * s * k + UP * u for s, u in ((1, z), (-1, z), (-1, z + h), (1, z + h))])
            box("cream", o * (q + .4) - d * (k + 3) + UP * (z + h), o * 5, UP * 4, d * (2 * k + 6), .8, .3, tint=CREAM[1])
            if h < 20:
                box("cream", o * (q - 1) - d * (k + 2) + UP * (z - 4), o * 5, UP * 4, d * (2 * k + 4), .8, .3, tint=CREAM[0])
        cap("orange", None, 0, 0, q + 8, T - 5, T + 24, 6, 8.4, BURNT, lift=2.4, belly=-1.5, top=2.4)
        jar("pot", 0, 0, 4.4, 11, T + 22, tint=(.9, .85, .85), band="brass", handles=False)
    # stones, vines
    balls(-72, 6, 2, 7, "cream", CREAM, 0, 12)
    balls(-14, 38, 2, 4.8, "cream", CREAM, Z)
    jar("pot", -62, -36, 6.6, 20, 0, band="brass", turn=70)
    for w0, w1, n in ((136, 164, 110), (206, 228, 70), (304, 330, 70)):
        ivy([polar(r(w0, w1), Q + r(3, 7), Z + 5 - abs(rnd.gauss(0, 13))) for _ in range(n)], 4.4, None, BLOOMS, .2)
    for w in (120, 158, 196, 214, 238, 250, 306, 326):
        p = polar(w, Q + 13)
        rock("rose", (p.x, p.y, 3), (r(6, 10), r(5, 8), r(5, 7)), .72, .35, (polar(w), polar(w + 90), UP), tint=rnd.choice(rose))
    for w in (146, 186, 232, 312, 334):
        p = polar(w, Q + 20)
        grass("grass", p.x, p.y, 10, 11, 4)
