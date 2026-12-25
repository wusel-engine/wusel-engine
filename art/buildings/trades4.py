# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""What the houses of the five trades share that are added to The Settlers II by its fans (skinner, tannery, leather works,
vineyard, winery), for the tribes of The Settlers IV: hides, vats, leather, armour, presses, vines, and a plain house in the
manner of each tribe. The houses are in `skins4.py` and `wine4.py`."""
from heads4 import *
from guards4 import half_timbered

HIDES = [(1, 1, 1), (.82, .74, .66), (1.12, 1.04, .94), (.92, .8, .66), (1.05, .86, .74)]
FURS = [(1, 1, 1), (.7, .62, .56), (1.3, 1.15, .95), (1.1, .8, .55), (.86, .84, .86)]
LEATHERS = [(1, 1, 1), (.72, .62, .56), (1.2, 1.05, .86), (.95, .7, .5)]
GRAPES = [(1, 1, 1), (.7, .62, .8), (1.3, 1.1, 1.2), (.85, .7, .7), (1.0, .8, 1.25)]
VINES = [(1, 1, 1), (.62, .78, .6), (1.3, 1.2, .8), (.82, 1, .7), (.5, .62, .5)]


def stuff():
    """The materials that no tribe has yet."""
    material("hide", [(132, 74, 40), (222, 162, 108), (252, 222, 178)], (.25, .25, .25), 4, (.3, .7), .3)
    material("fur", [(44, 22, 10), (124, 70, 32), (200, 140, 80)], (.5, .5, .1), 3, (.25, .7), .8, crevice=.6)
    material("leather", [(66, 22, 6), (146, 62, 20), (216, 126, 60)], (.2, .2, .2), 4, (.3, .7), .2, .4, crevice=.7)
    material("liquor", [(44, 16, 4), (118, 52, 14), (190, 110, 44)], (.15, .15, .15), 3, (.3, .7), .1, .2, glow=.06, crevice=.2)
    material("must", [(70, 4, 26), (150, 18, 56), (230, 90, 120)], (.2, .2, .2), 3, (.3, .7), .1, .2, glow=.08, crevice=.2)
    material("grape", [(26, 6, 40), (88, 28, 112), (186, 130, 214)], (.5, .5, .5), 3, (.3, .7), 0, .35, glow=.05, crevice=.9)
    material("vine", [(24, 84, 8), (74, 160, 24), (170, 220, 70)], (.3, .3, .3), 2, (.3, .7), 0, crevice=.6)
    # what one tribe has and another lacks: sawn wood, dark wood, brass, earth
    if "cut" not in MATERIAL:
        material("cut", [(134, 84, 34), (206, 150, 78), (246, 206, 134)], (.5, .5, .08), 3, (.3, .7), .3)
    if "umber" not in MATERIAL:
        material("umber", [(30, 14, 8), (88, 46, 24), (164, 100, 58)], (.7, .7, .06), 6, (.3, .7), .9)
    if "brass" not in MATERIAL:
        material("brass", [(74, 46, 2), (176, 124, 14), (252, 214, 84)], (.2, .2, .2), 4, (.3, .7), .25, .3, .5, crevice=.9)
    if "earth" not in MATERIAL:
        material("earth", [(30, 20, 8), (98, 68, 30), (170, 128, 62)], (.3, .3, .3), 7, (.28, .72), 1.0)


# ---- hides and leather ------------------------------------------------------------------------------------------------

# half of a hide, spread out: across, up
HALF = [(.0, 1.0), (.2, .96), (.26, .74), (.7, .9), (.82, .72), (.46, .42), (.42, -.2), (.5, -.44), (.84, -.66), (.72, -.86), (.3, -.7), (.1, -.82), (.05, -1.15)]


def pelt(c, u, w, s, mat="hide", tint=None, bulge=.08):
    """A whole hide, its legs spread, round c in the plane of u (across) and w (up)."""
    c, u, w = V(c), V(u).normalized(), V(w).normalized()
    n = u.cross(w)
    n = n if n.dot(V((-1, -1, .6))) > 0 else -n
    rim = HALF + [(-x, y) for x, y in HALF[:0:-1]]
    rim = [(x * r(.92, 1.08), y * r(.95, 1.05)) for x, y in rim]
    out = [c + u * x * s + w * y * s + n * r(-.02, .05) * s for x, y in rim]
    inner = [c + u * x * s * .55 + w * y * s * .55 + n * bulge * s for x, y in rim]
    m = len(rim)
    piece(mat, out + inner + [c + n * bulge * 1.2 * s], [(i, (i + 1) % m, m + (i + 1) % m, m + i) for i in range(m)] + [(m + i, m + (i + 1) % m, 2 * m) for i in range(m)],
          [u, n, w], c, tint=tint or rnd.choice(HIDES), vary=.12, shade=[.62] * m + [1.02] * m + [1.12])


def stretcher(x, y, turn, s, wood, mat="hide", tint=None, lean=.3, q=1.5, z=0):
    """A hide laced into a frame of four poles that leans back; it looks to -x."""
    with at(x, y, z, turn):
        w = V((lean, 0, 1)).normalized()
        f = lambda a, b: V((0, a * s, 0)) + w * (b * s)
        for a in (-1, 1):
            tube(wood, (f(a * 1.02, 0), f(a * .95, 2.75)), q, 8, "cut", .12)
        for b in (.18, 2.5):
            tube(wood, (f(-1.25, b) - V((q, 0, 0)), f(1.25, b + r(-.06, .06)) - V((q, 0, 0))), q, 8, "cut", .12)
        tube(wood, (f(0, 2.4) + V((q, 0, 0)), V((lean * 2.4 * s + s * .9, 0, 0))), q * .9, 7, "cut", .1)
        c = f(0, 1.36) - V((q + .4, 0, 0))
        pelt(c, (0, -1, 0), w, s * .98, mat, tint)
        for a, b in ((.7, .9), (.82, .72), (.44, .1), (.84, -.66), (.72, -.86)):
            for e in (-1, 1):
                p = c + V((0, a * e * s * .94, 0)) + w * b * s * .94
                tube("rope", (p, f(e * .98, 1.36 + b * 1.12) - V((q * .6, 0, 0))), .5, 4, wobble=0)


def hung(a, b, h, count, wood, mats=("hide",), long=15, tints=None, posts=2, q=1.7, wide=.8):
    """Hides over a pole from a to b at the height h."""
    a, b = V((*a, 0)), V((*b, 0))
    d = (b - a).normalized()
    o, L = V((d.y, -d.x, 0)), (b - a).length
    for i in range(posts):
        p = a + d * L * (i / (posts - 1) if posts > 1 else .5)
        tube(wood, (p + o * 4.5, p + UP * h - o * 1.4 + UP * 3), q, 8, "cut", .1)
        tube(wood, (p - o * 4.5, p + UP * h + o * 1.4 + UP * 3), q, 8, "cut", .1)
    tube(wood, (a - d * 4 + UP * h, b + d * 4 + UP * h), q, 8, "cut", .08)
    for i in range(count):
        m = (i + .5) * L / count
        half, mat, tint = L / count * wide / 2, mats[i % len(mats)], rnd.choice(tints or (FURS if mats[i % len(mats)] == "fur" else HIDES))
        for s in (1, -1):
            l, vs, k, rows = long * r(.8, 1.12), [], 5, 4
            for j in range(rows + 1):
                t = j / rows
                for e in range(k):
                    x = (e / (k - 1) - .5) * 2
                    low = t * l * (1 if j < rows else 1 - .3 * abs(math.cos(x * 2.6)) * r(.5, 1.2))
                    vs.append(a + d * (m + x * half * (1 + .12 * math.sin(t * 5 + i))) + o * s * (q + .3 + t * 1.6 + .5 * math.sin(x * 5 + i)) + UP * (h + q * .9 - low))
            piece(mat, vs, [(j * k + e, j * k + e + 1, (j + 1) * k + e + 1, (j + 1) * k + e) for j in range(rows) for e in range(k - 1)], [d, o, UP], a, tint=tint, vary=.15, smooth=True,
                  shade=[1.12 - .34 * j / rows for j in range(rows + 1) for _ in range(k)])


def vat(x, y, q, h, wood, hoop, z=0, fill="liquor", tints=WOODS, hide=None, foam=True):
    """An open tub of staves, full of something."""
    with at(x, y, z):
        staves(wood, [(q * .92, 0), (q * .98, h * .5), (q, h)], max(10, round(q * 1.7)), tints)
        for t in (.2, .74):
            tube(hoop, [polar(w * 18, q * (.94 + .07 * t) + .5, h * t) for w in range(21)], .95, 6, wobble=.01)
        lathe(fill, [(q - 1.2, h - .2), (q * .5, h), (.1, h + .1)], 22, vary=.1)
        if foam:
            for i in range(9):
                p = polar(i * 137.5, (q - 3) * math.sqrt((i + .5) / 9), h + .1)
                rock(fill, p, (1.8, 1.5, .5), 1, 0, tint=(1.7, 1.6, 1.5), vary=.2)
        if hide:
            o, d = polar(hide), polar(hide + 90)
            vs = [o * (q + e) + d * a + UP * (h + b) for e, b in ((-4, .4), (0, 1.4), (1.3, -.4), (1.6, -h * .3), (1.9, -h * .56)) for a in (-5.4, -1.8, 2, 5)]
            piece("hide", vs, [(j * 4 + i, j * 4 + i + 1, j * 4 + i + 5, j * 4 + i + 4) for j in range(4) for i in range(3)], [d, o, UP], vs[0], tint=rnd.choice(HIDES), vary=.12, smooth=True)


def pit(x0, y0, x1, y1, stone, tints, fill="liquor", high=7, wide=6, size=10):
    """A basin of stone in the ground."""
    poly(fill, [(x0, y0, high - 2.6), (x1, y0, high - 2.6), (x1, y1, high - 2.6), (x0, y1, high - 2.6)], vary=.1)
    for a, b in around(x0 - wide, y0 - wide, x1 + wide, y1 + wide):
        d, o = face(a, b)
        L = (V((*b, 0)) - V((*a, 0))).length - wide
        n = max(1, round(L / size))
        for i in range(n):
            box(stone, V((*a, 0)) + d * (wide * .0 + L * i / n), d * (L / n - .5), o * -wide, UP * (high + r(-.4, .5)), 1.4, .5, tint=rnd.choice(tints))
    for i in range(7):
        rock(fill, (r(x0 + 2, x1 - 2), r(y0 + 2, y1 - 2), high - 2.5), (2, 1.5, .5), 1, 0, tint=(1.7, 1.6, 1.5), vary=.2)


def roll(x, y, z, turn, q, L, mat="leather", tint=None):
    """Leather rolled up, tied with cord."""
    with at(x, y, z, turn):
        tube(mat, ((0, -L / 2, q), (0, L / 2, q)), q, 12, "hide", .05, tint=tint or rnd.choice(LEATHERS))
        for e in (-L / 2 - .3, L / 2 + .3):
            tube("dark", [V((q * .74 * (1 - i / 16) * math.cos(i * .9), e, q + q * .74 * (1 - i / 16) * math.sin(i * .9))) for i in range(15)], .32, 4, wobble=0)
        for t in (-.28, .28):
            tube("rope", [V(((q + .3) * math.cos(w * .63), t * L, q + (q + .3) * math.sin(w * .63))) for w in range(11)], .55, 4, wobble=0)


def rolls(x, y, turn, q, L, count=3):
    """Rolls in a pyramid."""
    with at(x, y, 0, turn):
        for j in range(2):
            for i in range(count - j):
                roll((i - (count - j - 1) / 2) * q * 2.04, r(-.8, .8), j * q * 1.74, 0, q, L * r(.92, 1.04))


def armour(x, y, turn, wood, s=1.0, stud="iron", tint=(1, 1, 1), helmet=True, z=0):
    """Leather armour on a stand; it looks to -x."""
    with at(x, y, z, turn, s):
        for w in (45, 135, 225, 315):
            tube(wood, ((0, 0, 4), polar(w, 9)), 1.4, 7, "cut")
        tube(wood, ((0, 0, 2), (0, 0, 38)), 1.7, 8, "cut")
        tube(wood, ((0, -9.4, 31), (0, 9.4, 31)), 1.5, 8, "cut")
        AT.append(AT[-1] @ Matrix.Diagonal((.72, 1, 1, 1)))
        lathe("leather", [(6.6, 13.6), (6.2, 16), (7.6, 24), (8, 28), (6.4, 31.4), (3, 32.6), (2.4, 32.2)], 26, tint=tint, vary=.05)
        staves("leather", [(8.8, 5.6), (6.8, 14.4)], 11, [mix(tint, (.6, .5, .45), .35), tint], 1.4, vary=.12)
        tube("leather", [polar(i * 18, 6.7, 15.4) for i in range(21)], 1.2, 6, wobble=0, tint=(.5, .42, .4))
        AT.pop()
        rock(stud, (-5.4, 0, 15.4), (1.2, 2, 1.8), .9, 0, tint=(1.5, 1.4, 1.1))
        for e in (-1, 1):
            for i in range(2):
                rock("leather", (0, e * (8 + i * 1.7), 30.4 - i * 2.8), (4.8 - i * .4, 3.8, 2.8), .96, .03, tint=mix(tint, (1.2, 1.1, 1), .3 * (1 - i)))
            for k in range(3):
                rock(stud, (-5.4 + .4 * k, e * (3.4 + k * .3), 21 + k * 3.2), (.9, .9, .9), 1, 0, tint=(1.5, 1.45, 1.3))
        if helmet:
            lathe("leather", [(4.6, 37), (4.8, 40), (4, 43.6), (2, 45.8), (.1, 46.4)], 18, tint=tint, vary=.05)
            tube(stud, [polar(i * 24, 4.8, 37.6) for i in range(16)], .7, 5, wobble=0, tint=(1.3, 1.25, 1.1))
            rock(stud, (0, 0, 46.8), (1, 1, 1.4), 1, 0, tint=(1.5, 1.45, 1.3))


def bench(x, y, turn, wood, L=26, deep=11, h=14):
    """A table with leather on it, a knife and a hammer; its long side looks to -x."""
    with at(x, y, 0, turn):
        for a in (-1, 1):
            for b in (0, 1):
                beam(wood, (b * (deep - 3) + 1.5, a * (L / 2 - 2.4), 0), (b * (deep - 3) + 1.5, a * (L / 2 - 2.4), h), 1.5)
        planks(wood, (0, -L / 2, h), (0, L, 0), (deep, 0, 0), 3, 1.8, None, .4, .6)
        pelt((deep * .48, -L * .16, h + 2.5), (0, 1, 0), (1, .2, 0), 7.4, "leather", LEATHERS[2], .02)
        tube("iron", ((3, L * .26, h + 2.5), (8.6, L * .32, h + 2.5)), .7, 5, tint=(1.4, 1.4, 1.4))
        tube(wood, ((4, L * .4, h + 2.6), (9.6, L * .38, h + 2.6)), .8, 5)
        rock("iron", (4, L * .4, h + 3), (1.3, 2.4, 1.3), .7, 0)
        roll(deep * .5, L * .06, h + 1.6, 80, 1.8, 9)


# ---- wine --------------------------------------------------------------------------------------------------------------

def berry(x, y, z, q):
    rock("grape", (x, y, z), (q, q, q), 1, 0, None, 1, tint=rnd.choice(GRAPES), vary=.4)


def bunch(x, y, z, s=1.0):
    """Grapes that hang from (x, y, z)."""
    for i in range(12):
        t = i / 12
        p = polar(i * 137.5, 2.8 * (1 - t) ** .7 * s)
        berry(x + p.x, y + p.y, z - t * 8.6 * s, 1.75 * s)


def filled(x, y, z, q, count=26, high=3, size=2.1):
    """A heap of grapes in something round."""
    for i in range(count):
        p = polar(i * 137.5, q * math.sqrt((i + .5) / count))
        berry(x + p.x, y + p.y, z + high * (1 - (i + .5) / count), size)


def press(x, y, turn, wood, iron, s=1.0, pot=None, tints=WOODS):
    """A wine press: a cage of slats in a tray, above it the screw between two posts; the juice runs to -x."""
    with at(x, y, 0, turn, s):
        for w in (45, 135, 225, 315):
            box(wood, polar(w, 11) - V((2.4, 2.4, 0)), (4.8, 0, 0), (0, 4.8, 0), (0, 0, 6), .8, .3)
        staves(wood, [(15, 5), (16, 11)], 24, tints)
        tube(iron, [polar(w * 18, 16, 8) for w in range(21)], .9, 6, wobble=0)
        lathe("must", [(14.6, 10.8), (.1, 11)], 20, vary=.1)
        for i in range(16):
            p = polar(i * 22.5, 10.6)
            beam(wood, p + UP * 10, p + UP * 27, 1.5, tint=rnd.choice(tints))
        lathe("must", [(9.6, 11), (9.4, 24), (.1, 24.6)], 18, tint=(.7, .6, .7), vary=.1)
        for z in (14, 23):
            tube(iron, [polar(w * 18, 11.8, z) for w in range(21)], 1, 6, wobble=0)
        filled(0, 0, 24.6, 8.4, 20, 1.4)
        lathe(wood, [(9.4, 27), (9.4, 30), (3.4, 30.4), (3.4, 34), (.1, 34)], 18, tint=(1.1, 1, .9))
        tube(iron, ((0, 0, 32), (0, 0, 57)), 1.9, 9, wobble=.02)
        for i in range(8):
            tube(iron, [polar(w * 40 + i * 30, 2.4, 34 + i * 2.6 + w * .28) for w in range(10)], .5, 4, wobble=0, tint=(1.4, 1.4, 1.4))
        for e in (-1, 1):
            beam(wood, (0, e * 19, 0), (0, e * 19, 51), 2.7)
            beam(wood, (-8, e * 19, 1.6), (8, e * 19, 1.6), 2.4)
        beam(wood, (0, -23, 49), (0, 23, 49), 3)
        tube(wood, (polar(35, -15, 55.6), polar(35, 15, 55.6)), 1.5, 8, "cut")
        beam(wood, (-13, 0, 8.6), (-22, 0, 7), 1.6)
        if pot:
            jar(pot, -24, 0, 5.4, 6, neck=.9, handles=False)
            lathe("must", [(4.4, 5.9), (.1, 6)], 12, vary=0)


def vines(a, b, wood, h=22, posts=4, leafy=60, heavy=1.0, s=1.0, stake=1.5):
    """A row of vines on stakes and cords from a to b."""
    a, b = V((*a, 0)), V((*b, 0))
    L = (b - a).length
    d = (b - a) / L
    o = V((d.y, -d.x, 0))
    for i in range(posts):
        p = a + d * L * i / (posts - 1)
        tube(wood, (p, p + UP * (h + 4 + r(-1, 2)) + o * r(-.6, .6)), stake, 7, "cut", .12)
    for z in (h * .5, h):
        tube("rope", [a + d * L * i / 12 + UP * (z - 1.2 * abs(math.sin(i * math.pi * (posts - 1) / 12))) for i in range(13)], .5, 4, wobble=0)
    if not leafy:
        return
    for i in range(round(L / 11)):
        p = a + d * (i + .5) * 11
        tube("bark" if "bark" in MATERIAL else wood, [p, p + UP * h * .3 + d * 1.6 + o, p + UP * h * .6 - d * 1.4, p + UP * h * .95 + d * 3], [1.6, 1.3, 1.1, .7], 6, tint=(.6, .55, .5))
    pts = []
    for _ in range(int(leafy * L / 40)):
        t, z = rnd.random(), h * (.3 + .85 * rnd.random() ** .7)
        pts.append(a + d * t * L + o * r(-3.6, 3.6) * s + UP * z)
    leaves("vine", pts, 4.6 * s, VINES)
    for i in range(round(L / 7 * heavy)):
        p = a + d * (i + .5) * 7 / heavy + o * (4.4 if o.dot(V((-1, -1, 0))) > 0 else -4.4)
        bunch(p.x, p.y, h * r(.62, .9), .92 * s)


def climbing(pts, size=4.2, grapes=0, s=1.0):
    """Vine leaves at the points, bunches at some of them."""
    leaves("vine", pts, size, VINES)
    for p in rnd.sample(list(pts), min(len(pts), grapes)):
        bunch(p[0] - 1.6, p[1] - 1.6, p[2], s)


# ---- a plain house of each tribe ---------------------------------------------------------------------------------------

def roman_house(frame, x0, y0, x1, y1, H, R, cover="tile", tints=REDS, gate=None, windows=(), columns=10, rows=6, wood="beam", door="board", tone=GREENISH, back=3, pane=(.95, .74, .25), posts=True):
    """Stone under a sagging roof of tiles or boards; the ridge runs along y. gate, windows: (side, from, to) on the sides 0
    (left) and 1 (right)."""
    lay, sides = roman_lay(tone), around(x0, y0, x1, y1)
    skip = {}
    for k, u, v in ([gate] if gate else []):
        skip.setdefault(k, []).append((u, v, 0, 32))
    for k, u, v in windows:
        skip.setdefault(k, []).append((u, v, 16, 32))
    walls(lay, x0, y0, x1, y1, 0, 14 if frame else H, {k: hole(*v) for k, v in skip.items()})
    timbers(wood, x0, y0, x1, y1, H, R, "y", 2.6, 7, 7, frame)
    if frame:
        return
    gables(lay, x0, y0, x1, y1, H, R, "y", 4)
    if posts:
        for x, y in ((x0 + 1, y0 + 1), (x1 - 1, y0 + 1), (x0 + 1, y1 - 1)):
            pier("stone", x, y, 9, H - 4, 5, PALE)
    with warp(hanging(1, y0 - 7, y1 + 7, H - 6, H + R + 3, back)):
        for a, u, w in pitch(x0, y0, x1, y1, H + 3.6, R, "y", 8, 7):
            sheet("dark", a, u, w)
            if cover == "board":
                planks("board", a + normal(u, w) * 1.2, w, u, columns + 2, 1.8, tints, .6, 2.4, 1, vary=.3, warp=1.2)
                for t in (.12, .52, .92):
                    beam(wood, a + w * t + normal(u, w) * 3.2 - u * .01, a + w * t + u * 1.01 + normal(u, w) * 3.2, 1.6)
            else:
                tiles(cover, a, u, w, columns, rows, 1.9, tints, askew=1.9, lift=1.9, sag=1.6)
        a, u, _ = pitch(x0, y0, x1, y1, H + 3.6, R, "y", 8, 7)[0]
        for i in range(6):
            beam(wood, a + u * i / 6 + UP * 2.8, a + u * (i + 1.02) / 6 + UP * 2.8, 2.9)
    if gate:
        opening(*sides[gate[0]], gate[1], gate[2], 0, 32, wood, door, 2.6, 4, [(.62, .3, .2), (.74, .38, .24)])
    for k, u, v in windows:
        window(*sides[k], u, v, 17, 32, wood, pane, (1, 1), 1.7)


def chimney(x, y, z, high, mat="stone", tints=GREENISH, q=7.4, top="bark"):
    with at(x, y):
        drum(mat, q + .8, q, z, z + high, 6, 9, 4, tints=tints)
        drum(mat, q + 2, q + 2, z + high - 3, z + high + 3, 6, 8, 5, tints=tints)
        lathe("dark", [(q - 2, z + high + 2.4), (.1, z + high + 2.4)], 12, vary=0)
        smoke((0, 0, z + high + 5))


def turf(x0, y0, x1, y1, H, R, over, front, count=60, high=11, flowers=((1.1, 1.05, .4), (1.1, 1.1, 1.1))):
    """Grass that grows on a roof."""
    for a, u, w in pitch(x0, y0, x1, y1, H + 5, R, "y", over, front):
        for _ in range(count):
            t, k = rnd.random(), rnd.random()
            p = a + u * t + w * k
            with at(p.x, p.y, p.z + 2):
                grass("grass", 0, 0, high * r(.6, 1.15), 6, 4)
                if rnd.random() < .12:
                    leaves("cloth", [(r(-2, 2), r(-2, 2), high * .7) for _ in range(3)], 2, flowers)


def viking_house(frame, x0, y0, x1, y1, H, R, cover="shingle", tints=WOODS, gate=None, windows=(), wood="timber", rise=9, green=0, Z=8, columns=10, rows=6, over=9, front=10, pane=(1.0, .76, .32), door="umber"):
    """Logs on boulders under a steep hanging roof; `green`: how much grass grows on it."""
    B = lambda a, b, q=2.4, **k: beam("pale", a, b, q, **k)
    sides = around(x0, y0, x1, y1)
    for a, b in around(x0 - 4, y0 - 4, x1 + 4, y1 + 4):
        boulder_wall(a, b, 0, Z, 9)
    if frame:
        for x in (x0, x1):
            for y in (y0, (y0 + y1) / 2, y1):
                B((x, y, 0), (x, y, H), 2.6)
        for a, b in sides:
            B((*a, H), (*b, H), 2.4)
        viking_roof(x0, y0, x1, y1, H, R, cover, tints, columns, rows, over, front, True, rise, size=.9)
        return
    core("dark", x0 + 2, y0 + 2, x1 - 2, y1 - 2, 0, H)
    n = round((H - Z) / 5.8)
    for k, (a, b) in enumerate(sides):
        d, o = face(a, b)
        L, p = (V((*b, 0)) - V((*a, 0))).length, V((*a, 0))
        cuts = [(u, v, 0, 33) for s, u, v in ([gate] if gate else []) if s == k] + [(u, v, 17, 33) for s, u, v in windows if s == k]
        for i in range(n):
            z, at_ = Z + 3 + (i + .5 * (k % 2)) * (H - Z) / n, -5
            for u, v, z0, z1 in sorted(c for c in cuts if c[2] - 2 < z < c[3] + 1) + [(L + 5, L + 5, 0, 0)]:
                if u - at_ > 1:
                    tube(wood, (p + d * at_ + UP * z, p + d * u + UP * z), 3.1, 8, "cut", .06, tint=rnd.choice(DARK))
                at_ = v
        for u, v, z0, z1 in cuts:
            if z0:
                window(a, b, u, v, z0, z1, "pale", pane, (1, 1), 1.8, out=2.6)
            else:
                opening(a, b, u, v, 2, z1, "pale", door, 2.7, 0, [(1.2, 1, .9), (.9, .78, .7)], 3)
    m, half = (x0 + x1) / 2, (x1 - x0) / 2
    for y in (y0, y1):
        for i in range(5):
            q = half * (1 - (i + .5) / 5.6)
            tube(wood, ((m - q, y, H + 3 + i * R / 6), (m + q, y, H + 3 + i * R / 6)), 3.1, 8, "cut", .06, tint=rnd.choice(DARK))
    viking_roof(x0, y0, x1, y1, H, R, cover, tints, columns, rows, over, front, False, rise, size=.9)
    if green:
        with warp(hanging(1, y0 - front, y1 + front, H - 14, H + R + 3, rise)):
            turf(x0, y0, x1, y1, H, R, over, front, green)


def trojan_house(frame, x0, y0, x1, y1, H, R, cover="reed", gate=None, windows=(), foot=14, columns=9, rows=6, tones=None, pane=(.96, .8, .4), door="wood"):
    """White plaster on blue stones, under reed or burnt tiles; the ridge runs along y."""
    sides = around(x0, y0, x1, y1)
    skip = {}
    for k, u, v in ([gate] if gate else []):
        skip.setdefault(k, []).append((u, v, 0, 31))
    for k, u, v in windows:
        skip.setdefault(k, []).append((u, v, 16, 30))
    if frame:
        walls(lambda a, b, p, q, s: ashlar("blue", a, b, p, q, 7.4, 12, 5, s, COOL, bevel=1.4), x0, y0, x1, y1, 0, 14, {k: hole(*v) for k, v in skip.items()}, 0)
        timbers("wood", x0, y0, x1, y1, H, R, "y", 2.5, 7, 8, True)
        return
    whitewash(x0, y0, x1, y1, 0, H, {k: hole(*v) for k, v in skip.items()}, foot)
    timbers("wood", x0, y0, x1, y1, H, R, "y", 2.4, 6, 8, False)
    m = (x0 + x1) / 2
    for y in (y0, y1):
        poly("plaster", [(x0, y, H), (x1, y, H), (m, y, H + R)], tint=(.94, .93, .9))
    for _ in range(18):
        x, z = r(-1, 1), abs(rnd.gauss(0, 7))
        rock("blue", (m + x * (x1 - x0) / 2 * (1 - z / R) * .9, y0 - r(-.3, .4), H + 3 + z), (r(2.4, 3.8), 1.4, r(2, 3)), .84, .3, (V((1, 0, 0)), V((0, -1, 0)), UP), tint=rnd.choice(COOL), vary=.35)
    if cover == "reed":
        reed_roof(x0, y0, x1, y1, H + 3, R, 8, 9)
    else:
        for a, u, w in pitch(x0, y0, x1, y1, H + 3.6, R, "y", 8, 8):
            sheet("dark", a, u, w)
            tiles(cover, a, u, w, columns, rows, 1.9, tones or BURNT, askew=2.2, lift=2, sag=1.4)
            n = normal(u, w)
            for q in (.0, .97):
                for i in range(5):
                    box("cream", a + u * q - u.normalized() * 1 + w * (i + .04) / 5 + n * 1.4, u.normalized() * 6, n * 3.4, w * .92 / 5, 1.1, .3, tint=CREAM[i % 3])
        a, u, _ = pitch(x0, y0, x1, y1, H + 3.6, R, "y", 8, 8)[0]
        for i in range(8):
            box("cream", a + u * (i + .04) / 8 + V((-3.8, 0, 1.4)), V((7.6, 0, 0)), UP * 3.6, u * .92 / 8, 1.3, .3, tint=CREAM[i % 3])
    if gate:
        opening(*sides[gate[0]], gate[1], gate[2], 0, 31, "wood", door, 2.5, 3, [(1.1, 1, .9), (.85, .8, .72)])
    for k, u, v in windows:
        window(*sides[k], u, v, 16, 30, "wood", pane, (1, 1), 1.6)


def yard(kind, x0, y0, x1, y1, corner=None):
    """What lies on the ground before a house."""
    if kind == "roman":
        flags("slab", ragged(x0, y0, x1, y1, 8, corner), x0, y0, x1, y1, 9.5, [(1, 1, 1), (.86, .88, .92), (1.08, 1.06, 1.04), (.8, .82, .74)], -.2, .12, 1.4, 1.2)
    elif kind == "viking":
        flags("pave", ragged(x0, y0, x1, y1, 10, corner), x0, y0, x1, y1, 9, [(1, 1, 1), (.84, .8, .76), (.94, .86, .78), (.7, .7, .72), (.8, .8, .78)], -.2, .1, 1.3, 1.2)
    elif kind == "mayan":
        flags("rosy", ragged(x0, y0, x1, y1, 9, corner), x0, y0, x1, y1, 8.4, [(1, .96, .9), (.78, .74, .7), (1.1, 1.0, .88), (.9, .8, .66)], -.4, .1, 1.2)
    else:
        crazy("flag", ragged(x0, y0, x1, y1, 9, corner), x0, y0, x1, y1, 11.5, [(1, 1, 1), (.8, .8, .84), (1.12, 1.1, 1.06), (.9, .88, .8), (.7, .7, .74)], -.4, "earth", (1.0, 1.25, .62))


def beside(x, y, gap):
    """The place moved to the nearest thing that touches the ground, so that nothing lies alone in the meadow."""
    m = AT[-1].inverted()
    low = [m @ V(v) for name, p in PILES.items() if name != "grass" for v in p["v"]]
    low = [q for q in low if q.z < 6]
    if not low:
        return x, y
    q = min(low, key=lambda q: (q.x - x) ** 2 + (q.y - y) ** 2)
    k = min(1, gap / (math.hypot(x - q.x, y - q.y) or 1))
    return q.x + (x - q.x) * k, q.y + (y - q.y) * k


def rocks(mat, places, *more):
    """Boulders that lie against what stands there."""
    boulders(mat, [(*beside(x, y, size * .7), size) for x, y, size in places], *more)


def tufts(*places, high=10, count=10):
    """Grass that grows at the foot of what stands there."""
    for x, y in places:
        grass("grass", *beside(x, y, 1.5), high, count, 4)
