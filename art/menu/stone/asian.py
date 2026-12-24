# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The Asians: grey granite, red lacquered columns, roofs of glazed tiles with ends that turn up, a round gate of the moon.

The ground plan is that of `roman.py` (every name lies at the same place); what is built on it is their own."""
import roman as R_
from roman import *


def materials():
    stone("marble", (118, 122, 122), (160, 164, 160), (194, 196, 188), scale=.016, vein=(92, 98, 102), much=.4, rough=.62, bump=.28, dirt=(38, 40, 36), dirty=.85, worn=.4, tooled=.2)
    stone("relief", (186, 176, 154), (216, 208, 186), (238, 232, 214), scale=.02, rough=.6, bump=.2, dirt=(66, 48, 32), dirty=1.0, worn=.45, reach=9)
    stone("travertine", (110, 112, 108), (152, 152, 144), (186, 184, 172), scale=.022, rough=.74, bump=.45, dirt=(36, 36, 30), dirty=.9, worn=.55, pits=.25, tooled=.7)
    stone("plate", (212, 208, 194), (232, 228, 214), (246, 243, 232), scale=.01, vein=(170, 176, 172), much=.45, rough=.4, bump=.1, dirt=(74, 66, 54), dirty=.7, worn=.3, reach=8)
    stone("porphyry", (120, 14, 10), (156, 24, 16), (182, 38, 24), scale=.012, rough=.2, bump=.05, dirt=(40, 6, 6), dirty=.6, worn=.2, polish=.6, reach=8)
    stone("tuff", (86, 90, 88), (124, 126, 120), (156, 156, 146), scale=.02, rough=.8, bump=.6, dirt=(32, 32, 28), dirty=.9, worn=.5, pits=.3, tooled=.9)
    plaster("green", (26, 104, 82), (46, 138, 108))
    plaster("ash", (142, 142, 132), (170, 168, 156))
    plaster("red", (30, 92, 88), (52, 122, 112))                    # the wall: celadon
    plaster("blue", (16, 40, 52), (28, 60, 74))                     # black lacquer with a little blue
    plaster("deep", (124, 26, 18), (150, 40, 28))                   # behind the bare reliefs: vermilion
    plaster("heaven", (158, 196, 190), (206, 224, 208))
    plaster("dark", (40, 34, 30), (58, 50, 44))
    plaster("chalk", (214, 206, 188), (236, 230, 214))
    plaster("jade", (34, 124, 98), (62, 160, 126))
    plaster("azure", (26, 74, 142), (46, 104, 176))
    plaster("lacquer", (166, 30, 18), (190, 46, 28))
    gold("gold")
    gold("bronze", (188, 138, 64), .38, (40, 28, 12))
    # glazed: tiles of the roofs, columns
    stone("tile", (14, 78, 66), (24, 112, 92), (54, 146, 118), scale=.03, rough=.22, bump=.08, dirt=(8, 28, 26), dirty=.8, worn=.35, polish=.55, reach=8)
    stone("shaft", (132, 18, 12), (164, 30, 18), (190, 48, 28), scale=.006, rough=.24, bump=.05, dirt=(48, 8, 8), dirty=.6, worn=.25, polish=.5, reach=8)
    wood("timber", (84, 40, 22), (142, 78, 40), (192, 124, 70))
    for n_, d_ in (("fresh", "x"), ("freshz", "z")):
        wood(n_, (184, 134, 66), (224, 178, 100), (246, 214, 144), d_)
    wood("timberz", (112, 22, 14), (156, 40, 22), (186, 66, 38), "z")
    plain("rope", (208, 178, 118), .8, .3, .5, .5)
    plain("iron", (104, 98, 92), .42, .3, .2, .3, .7)
    plain("ivy", (92, 146, 44), .5, .2, .12, .2, shine=.5, dirty=.5, soft=.1)
    plain("vine", (96, 134, 48), .4, .2, .1, .2, shine=.6)
    plain("grass", (86, 126, 48), .6, .25, .1, .2, dirty=.3)
    plain("scarlet", (196, 28, 16), .5, .12, .1, .2, shine=.5, dirty=.5)
    plain("linen", (238, 230, 208), .8, .12, .3, .25, dirty=.5)
    plain("glow", (255, 150, 60), .6, .1, .1, .1, emit=.35)


def column(x, top, foot, r, y, stone_="marble", capital=46):
    """Red lacquer on a drum of stone, golden rings, brackets below the beam."""
    z0, z1 = Z(foot, y), Z(top, y)
    w = r * 1.42
    block(x - w, x + w, z0, z0 + r * .42, y - w, y + w, stone_, 2, .3, 1.0)
    b = z0 + r * .42
    lathe(x, y, [(r * 1.02, b), (r * 1.34, b + r * .16), (r * 1.42, b + r * .42), (r * 1.30, b + r * .68), (r * 1.0, b + r * .80)], stone_, 48)
    shaft, head = b + r * .80, z1 - capital
    zs = np.linspace(shaft, head, 30)
    k = (zs - shaft) / max(1, head - shaft)
    prof = [(r * .93 * (1 - .06 * q ** 2), z) for q, z in zip(k, zs)]
    lathe(x, y, prof, "shaft", 56)
    ring = lambda z, h, q=1.0, m="gold": lathe(x, y, [(r * .9 * q, z), (r * .99 * q, z + h * .2), (r * 1.01 * q, z + h * .5), (r * .99 * q, z + h * .8), (r * .9 * q, z + h)], m, 40)
    ring(shaft + 1, 5)
    if head - shaft > 150:
        # a band with key fret near its upper end, painted
        z = head - 44
        lathe(x, y, [(r * .92, z), (r * .955, z + 1), (r * .955, z + 29), (r * .92, z + 30)], "azure", 48)
        for q in (z - 4, z + 29):
            ring(q, 5)
        for i in range(8):
            a = -math.pi * (i + .5) / 8
            q = r * .97
            for u, v in ((0, 0),):
                ball((x + math.cos(a) * q, y + math.sin(a) * q, z + 15), (4.2, 4.2, 4.2), "gold", 8)
    ring(head - 6, 6)
    # brackets: three layers that reach further out each
    h = capital / 3.4
    for i, (half, c) in enumerate(((.9, "jade"), (1.32, "azure"), (1.78, "jade"))):
        z = head + i * h
        d = r * (1.0 + i * .22)
        block(x - r * half * .72, x + r * half * .72, z, z + h * .62, y - d, y + d, c, 3, .15, .2, 6)
        for m in (-1, 0, 1):
            u = x + m * r * half * .72
            block(u - r * .24, u + r * .24, z + h * .55, z + h * 1.02, y - d - 2, y + d, "gold" if i == 1 else "lacquer", 1.5, .1, .1, 6)
    block(x - r * 1.5, x + r * 1.5, z1 - h * .42, z1, y - r * 1.5, y + r * 1.4, "shaft", 1.5, .1, .1)


def cornice(x0, x1, sy, h, out, y, mat, dentil=True):
    """A roof of glazed tiles; sy is its upper edge at the front. Its ends turn up."""
    yf = y - out
    z = Z(sy, yf)
    if not dentil:
        moulding(x0, x1, [(y + 40, z), (yf, z), (yf, z - h * .34), (yf + 5, z - h * .40), (yf + 5, z - h * .72), (y - out * .3, z - h), (y + 40, z - h)], mat)
        return
    c, half = (x0 + x1) / 2, (x1 - x0) / 2
    up = lambda x: h * .55 * max(0, (abs(x - c) - (half - h * 2.6)) / (h * 2.6)) ** 2
    low = z - h * .62                                               # the edge of the eaves
    back = y + 26
    # the roof itself, below the round tiles
    n = max(8, int((x1 - x0) / 24))
    v, f = [], []
    for i in range(n + 1):
        x = x0 + (x1 - x0) * i / n
        u = up(x)
        v += [(x, yf - 3, low - 3 + u), (x, yf - 3, low + 3 + u), (x, (yf + back) / 2 - 6, low + h * .30 + u * .8), (x, back, z + 2 + u * .5), (x, back, low - 8)]
        if i:
            a = 5 * i
            f += [(a - 5 + q, a + q, a + q + 1, a - 4 + q) for q in range(4)]
    mesh("roof", v, f, "tile", False)
    pitch = 13.5 if h < 34 else 16
    m = int((x1 - x0) / pitch)
    for i in range(m + 1):
        x = x0 + (x1 - x0) * i / m
        u = up(x)
        r = pitch * .30
        tube([(x, yf - 5, low + 4 + u), (x, (yf + back) / 2 - 7, low + h * .30 + 4 + u * .8), (x, back, z + 4 + u * .5)], [r, r, r], "tile", 8, 3)
        ball((x, yf - 6, low + 4 + u), (r * 1.18, 2.2, r * 1.18), "gold" if i % 2 else "tile", 8)
        if i < m:                                                   # between them a small tongue
            q = x + (x1 - x0) / m / 2
            ball((q, yf - 3, low - 1 + up(q)), (r * .9, 1.6, r * .95), "tile", 7)
    # the ridge
    pts = [(x0 + (x1 - x0) * i / 40, back - 8, z + 3 + up(x0 + (x1 - x0) * i / 40) * .8) for i in range(41)]
    tube(pts, [(h * .11, h * .12)] * 41, "tile", 10, 1)
    for m_ in (-1, 1):                                              # it ends in a curl
        e = np.array(pts[-1 if m_ > 0 else 0], float)
        curl = [e + (m_ * h * .30 * t, -3, h * (.62 * t ** 1.4)) for t in np.linspace(0, 1, 6)] + [e + (m_ * h * .10, -3, h * .72)]
        tube([tuple(q) for q in curl], [h * .12, h * .12, h * .11, h * .10, h * .08, h * .06, h * .03], "gold", 9, 4)
    # below the eaves: a painted beam and the ends of the rafters
    zb = z - h * 1.0
    block(x0 + 10, x1 - 10, zb, low, y - out * .28, y + 40, "lacquer", 1.5, .1, .1, 30)
    k = int((x1 - x0 - 24) / 15)
    for i in range(k + 1):
        x = x0 + 12 + (x1 - x0 - 24) * i / k
        block(x - 3.4, x + 3.4, zb + h * .06, low - h * .02, y - out * .72, y, ("jade", "chalk", "azure", "chalk")[i % 4], 1, .1, .1, 8)


def lantern(x, sy, y, size):
    """Of red paper, with golden caps and a tassel."""
    z = Z(sy, y)
    form = lambda w, q: 1 - .05 * np.abs(np.sin(w * 6))
    prof = [(size * (.36 + .64 * math.sin(math.pi * t) ** .7), z - size * .82 + size * 1.64 * t) for t in np.linspace(.04, .96, 18)]
    lathe(x, y, prof, "scarlet", 72, form)
    for a, b in ((z + size * .74, z + size * .98), (z - size * .98, z - size * .74)):
        lathe(x, y, [(size * .30, a), (size * .44, a + 1), (size * .44, b - 1), (size * .30, b)], "gold", 30)
    tube([(x, y, z + size * .9), (x, y, z + size * 2.0)], [1.2, 1.2], "rope", 6, 1)
    for i in range(7):
        a = i / 6 - .5
        tube([(x + a * size * .3, y - 2, z - size * .95), (x + a * size * .5, y - 2, z - size * 1.8)], [1.4, 1.1], "scarlet", 5, 2)


def ring_of_stone(c, zc, rx, rz, y, wide, mat, n=22):
    """Wedges around a round opening."""
    for i in range(n):
        a0, a1 = 2 * math.pi * i / n, 2 * math.pi * (i + 1) / n
        g = .010

        def bend(p, a0=a0, a1=a1):
            a = a0 + g / 2 + (a1 - a0 - g) * p[:, 0] / 60
            q = p[:, 2]
            return np.stack([c - (rx + q) * np.cos(a), p[:, 1], zc + (rz + q) * np.sin(a)], 1)
        block(0, 60, 0, wide, y, y + 90, mat, 3, .4, 1.3, 6, warp=bend)


def cloud(x, sy, y, size, mat, m=1):
    """A cloud of curls."""
    P = lambda a, b: (x + m * a * size, y, Z(sy, y) + b * size)
    for cx, cz, r, s in ((0, 0, .5, 1), (-.72, -.12, .34, 1), (.66, -.14, .36, -1)):
        pts = []
        for j in range(20):
            t = j / 19
            a = s * (t * 4.6 + .4)
            q = r * (1 - t * .78)
            pts.append(P(cx + q * math.cos(a), cz + q * math.sin(a)))
        tube(pts, [(size * .075 * (1 - .4 * j / 19), 1.8) for j in range(20)], mat, 7, 2)
    tube([P(-1.15, -.42), P(-.4, -.50), P(.4, -.50), P(1.25, -.40)], [(size * .05, 1.6), (size * .08, 1.8), (size * .08, 1.8), (size * .03, 1.2)], mat, 7, 4)


def gate(x0, x1):
    """A round gate in a white wall between red columns, a roof above it, the name on a board of black lacquer below a second roof."""
    c = (x0 + x1) / 2
    y = -44
    R, top, low = 176, 262, 636
    mid = (top + low) / 2
    zc, rz = Z(mid, y), Z(top, y) - Z(mid, y)
    # the wall with its hole, on a foot of stone
    n = 96
    zt, zl = Z(216, y), Z(low + 8, y)
    v, f = [], []
    for i in range(n + 1):
        a = 2 * math.pi * i / n
        ca, sa = math.cos(a), math.sin(a)
        k = min(((x1 - c) if ca > 0 else (c - x0)) / max(1e-6, abs(ca)), ((zt - zc) if sa > 0 else (zc - zl)) / max(1e-6, abs(sa)))
        v += [(c + (R + 12) * ca, y, zc + (rz + 12) * sa), (c + k * ca, y, zc + k * sa)]
        if i:
            f.append((2 * i - 2, 2 * i - 1, 2 * i + 1, 2 * i))
    mesh("wall", v, f, "chalk", False)
    # (the corners between the last rays)
    for sx in (x0, x1):
        for sz in (zt, zl):
            mesh("wall", [(sx, y + .5, sz), (sx + (c - sx) * .35, y + .5, sz), (sx, y + .5, sz + (zc - sz) * .35)], [(0, 1, 2)], "chalk", False)
    for a, b in ((x0 + 2, c - R * .80), (c + R * .80, x1 - 2)):
        ashlar_wall(a, b, 590, low + 8, y - 8, 27, 74, "marble", 40)
    ring_of_stone(c, zc, R, rz, y - 16, 26, "marble")
    for m in (-1, 1):
        cloud(c + m * (R + 38), 292, y - 2, 27, "gold", m)
    for x in (x0 + 34, x1 - 34):
        block(x - 40, x + 40, Z(low + 24, y - 26), Z(low - 4, y - 26), y - 60, y + 20, "marble", 3, .5, 1.5)
        column(x, 230, low - 4, 23, y - 26, "marble", 50)
    # the beam between the columns, painted
    ya = y - 48
    block(x0 - 2, x1 + 2, Z(231, ya), Z(201, ya), ya, y + 60, "lacquer", 2, .2, .2)
    for i in range(9):
        q = x0 + 34 + i * (x1 - x0 - 68) / 8
        a, b = q - 25, q + 25
        block(a, b, Z(226, ya - 2), Z(209, ya - 2), ya - 3, ya + 4, ("azure", "jade")[i % 2], 2, .1, .1, 9)
        frame(a, b, Z(226, ya - 3), Z(209, ya - 3), [(-1, ya - 1), (-1, ya - 5), (1.6, ya - 5), (1.6, ya + 2)], "gold")
        ball((q, ya - 4, Z(217.5, ya - 4)), (5, 2, 5), "gold", 9)
    cornice(x0 - 16, x1 + 16, 178, 31, 32, ya, "marble")
    yb = y - 26
    block(x0 + 16, x1 - 16, Z(168, yb), Z(66, yb), yb, yb + 50, "shaft", 2, .2, .2)
    cornice(x0 - 4, x1 + 4, 55, 32, 28, yb, "marble")
    a, b = x0 + 40, x1 - 40
    z0, z1 = Z(166, yb - 6), Z(83, yb - 6)
    block(a, b, z0, z1, yb - 6, yb + 10, "blue", 2, .3, .4)
    frame(a, b, z0, z1, [(-7, yb - 5), (-7, yb - 9), (-3, yb - 14), (1, yb - 14), (3, yb - 9), (3, yb + 10)], "gold")
    for x in (x0 + 78, x1 - 78):
        lantern(x, 282, y - 74, 19)
    RECTS["title"] = [a + 10, 90, b - 10, 160]
    RECTS["saved"] = [c - R, top, c + R, low]
    block(x0 - 14, x1 + 14, Z(786, y - 34), Z(750, y - 34), y - 34, y + 60, "marble", 4, .7, 2)


def tower(x, sy, y, wide, high, floors, open_=0, mats=None):
    """A tower of several roofs; the last `open_` floors are only beams."""
    lit = STATE["lit"]
    g = (lambda m: m) if lit else (lambda m: "relief")
    z = Z(sy, y)
    h = high / (floors + .5)
    for i in range(floors):
        w = wide * (1 - .15 * i)
        a = z + i * h
        if i >= floors - open_:
            for q in np.linspace(-.40, .40, 4):
                tube([(x + q * w, y - 7, a), (x + q * w, y - 7, a + h * .98)], [2.6, 2.4], g("fresh"), 7, 1)
            tube([(x - w * .50, y - 9, a + h * .60), (x + w * .50, y - 9, a + h * .60)], [2.6, 2.6], g("fresh"), 7, 1)
            tube([(x - w * .46, y - 9, a + h * .95), (x + w * .46, y - 9, a + h * .95)], [2.6, 2.6], g("fresh"), 7, 1)
            tube([(x - w * .40, y - 10, a + h * .06), (x + w * .05, y - 10, a + h * .58)], [2, 2], g("fresh"), 7, 1)
            continue
        block(x - w * .40, x + w * .40, a, a + h * .66, y - 12, y + 4, g("chalk"), 2, .2, .4, 9)
        for q in (-.40, -.14, .14, .40):
            tube([(x + q * w, y - 13, a), (x + q * w, y - 13, a + h * .66)], [w * .026, w * .026], g("shaft"), 8, 1)
        block(x - w * .10, x + w * .10, a + 1, a + h * .50, y - 14, y - 8, g("dark" if i == 0 else "blue"), 1.5, .1, .2, 8)
        # its roof
        W, n = w * .62, 15
        for j in range(n):
            t = j / (n - 1) * 2 - 1
            u = abs(t) ** 3 * h * .24
            tube([(x + t * W, y - 18, a + h * .60 + u), (x + t * W * .84, y - 13, a + h * .78 + u * .5), (x + t * W * .64, y - 5, a + h * 1.0)], [w * .040, w * .036, w * .03], g("tile"), 7, 3)
        tube([(x + t * W, y - 19, a + h * .58 + abs(t) ** 3 * h * .24) for t in np.linspace(-1.04, 1.04, 13)], [w * .02] * 13, g("gold"), 7, 1)
    if not open_:
        a = z + floors * h
        tube([(x, y - 6, a - 2), (x, y - 6, a + h * .5)], [w * .05, w * .015], g("gold"), 9, 2)
        for q in (.10, .24):
            ball((x, y - 6, a + h * q), w * .075, g("gold"), 9)


def pine(x, sy, y, high, m=1):
    """Bent by the wind, its needles in flat clouds."""
    lit = STATE["lit"]
    z = Z(sy, y)
    P = lambda a, b, d=0: (x + m * a * high, y - 6 - d, z + b * high)
    stem = [P(0, 0), P(.05, .22), P(-.07, .45), P(.06, .68), P(.02, .9)]
    tube(stem, [high * .05, high * .042, high * .035, high * .026, high * .014], "bark" if lit else "relief", 9, 5)
    for a, b, w in ((.30, .46, .22), (-.32, .62, .24), (.28, .78, .22), (-.02, .98, .26)):
        tube([P(-.02, b - .12), P(a * .6, b - .03), P(a, b)], [high * .022, high * .018, high * .01], "bark" if lit else "relief", 7, 3)
        pl = []
        for _ in range(110):
            u, v = rnd.gauss(0, .42), rnd.random()
            if abs(u) > 1:
                continue
            pl.append((P(a + u * w, b + v * w * .34 * (1 - u * u), 2 + rnd.random() * 9), (rnd.uniform(-.4, .4), -1, .5), (rnd.uniform(-.8, .8), 0, 1), high * .055, (1, 1, 1)))
        leaves(pl, "leafy" if lit else "relief", "laurel")


def peaks(x0, x1, sy, y, many, mat):
    """Steep mountains out of the mist."""
    n = 160
    top = []
    for i in range(n + 1):
        x = x0 + (x1 - x0) * i / n
        top.append(max([h * max(0, 1 - (abs(x - a) / w) ** 2.6) for a, w, h in many] + [6]) + rnd.uniform(-1.2, 1.2))
    v, f = [], []
    for i, h in enumerate(top):
        x = x0 + (x1 - x0) * i / n
        v += [(x, y, Z(sy, y)), (x, y - 3, Z(sy, y) + h * .6), (x, y - 1, Z(sy, y) + h), (x, y + 3, Z(sy, y) + h)]
        if i:
            a = 4 * i
            f += [(a - 4 + q, a + q, a + q + 1, a - 3 + q) for q in range(3)]
    mesh("peaks", v, f, mat, True)


def campaigns(x0, x1, sy0, sy1, y):
    """A ship with sails of mats before steep mountains, somebody with a lance on the shore."""
    import ship
    lit = STATE["lit"]
    k = (sy1 - sy0) / 260
    c = (x0 + x1) / 2
    ball((x0 + 52 * k, y + 2, Z(sy0 + 44 * k, y)), (24 * k, 6, 24 * k), "scarlet" if lit else "relief", 18)
    peaks(x0, x1, sy0 + 182 * k, y, [(x0 + 30 * k, 34 * k, 70 * k), (x0 + 96 * k, 30 * k, 96 * k), (x1 - 96 * k, 36 * k, 132 * k), (x1 - 40 * k, 34 * k, 98 * k), (x1 - 4 * k, 30 * k, 120 * k)], "hill2" if lit else "relief")
    s = ship.shape("asian")
    carve(s, ship.LOOKS, (c - 40 * k, sy0 + 196 * k), 1.66 * k, y, 30, 46, 10, 6, sub=0)
    waves(x0 + 6, x1 - 6, sy0 + 198 * k, y - 6, 4, 21 * k)
    ground(x0, x1, sy1 - 12, y, 12, 24)
    a, b = figure("s3-asian-special3", "walk", .3)
    carve(a, b, (x1 - 88 * k, sy1 - 10), 4.4 * k, y, 34, 140, 8, 18, flip=True)


def free_play(x0, x1, sy0, sy1, y):
    """A tower grows, its last floor is still beams; one works, one brings wood."""
    lit = STATE["lit"]
    k = (sy1 - sy0) / 260
    c = (x0 + x1) / 2
    peaks(x0, x1, sy0 + 190 * k, y, [(x0 + 16 * k, 40 * k, 90 * k), (x0 + 80 * k, 34 * k, 60 * k), (x1 - 66 * k, 34 * k, 84 * k), (x1 - 10 * k, 34 * k, 120 * k)], "hill" if lit else "relief")
    pine(x0 + 44 * k, sy1 - 30 * k, y, 150 * k)
    tower(c + 14 * k, sy1 - 18 * k, y, 148 * k, 214 * k, 4, 1)
    ground(x0, x1, sy1 - 12, y, 12, 30)
    a, b = figure("s3-asian-vehiclemaker", "work", .10)
    carve(a, b, (x0 + 66 * k, sy1 - 10), 3.7 * k, y, 30, 34, 8, 18)
    a, b = figure("s3-asian-burner", "walk_log", .3)
    carve(a, b, (x1 - 60 * k, sy1 - 10), 3.7 * k, y, 32, 214, 8, 18)


def ranked(x0, x1, sy0, sy1, y):
    """Two leaders before a large red sun, clouds beside it."""
    lit = STATE["lit"]
    k = (sy1 - sy0) / 260
    c = (x0 + x1) / 2
    r = 62 * k
    ball((c, y + 1, Z(sy0 + 92 * k, y)), (r, 7, r), "scarlet" if lit else "relief", 26)
    for m in (-1, 1):
        cloud(c + m * 96 * k, sy0 + 46 * k, y - 5, 27 * k, "gold" if lit else "relief", m)
    ground(x0, x1, sy1 - 12, y, 12, 30)
    for m, name, t in ((-1, "s3-asian-leader", .34), (1, "s3-amazon-leader", .50)):
        moves = __import__("people").F[name]["moves"]
        a, b = figure(name, next(q for q in moves if not q.startswith("walk")), t)
        carve(a, b, (c + m * 82 * k, sy1 - 11), 5.0 * k, y, 38, 30 if m < 0 else 150, 8, 14)


def bamboo(x, sy, y, high, n=5, lean=.05):
    """Stems with knots, leaves in bunches that hang."""
    for i in range(n):
        a, h = lean * rnd.uniform(-1, 1.4), high * rnd.uniform(.6, 1.0)
        d, q, r = y - rnd.random() * 14, x + rnd.uniform(-24, 24), rnd.uniform(3.4, 4.8)
        z = Z(sy, y)
        at = lambda t: (q + a * h * t + a * h * t * t, d, z + h * t)
        step = 26 / h
        t = 0
        pl = []
        while t < 1:
            e = min(1, t + step)
            tube([at(t), at(e)], [r * (1 - .5 * t), r * (1 - .5 * e)], "vine", 9, 1)
            ball(at(e), (r * 1.16 * (1 - .5 * e), r * 1.16 * (1 - .5 * e), 1.6), "ivy", 8)
            if t > .3:
                m = rnd.choice((-1, 1))
                p = at(e)
                b = (p[0] + m * rnd.uniform(14, 26), p[1] - 4, p[2] + rnd.uniform(2, 12))
                tube([p, b], [1.0, .6], "vine", 5, 1)
                for _ in range(7):
                    u = rnd.random()
                    o = tuple(p[w] + (b[w] - p[w]) * (.35 + .65 * u) for w in range(3))
                    pl.append((o, (rnd.uniform(-.4, .4), -1, .3), (m * rnd.uniform(.2, 1.1), 0, -rnd.uniform(.3, 1.0)), rnd.uniform(15, 24), (1, 1, 1)))
            t = e
        leaves(pl, "ivy", "laurel")


def green():
    """Bamboo beside the gate and at the end of the hall."""
    bamboo(50, 786, -96, 190, 5)
    yield
    bamboo(1886, 768, -70, 330, 6, -.05)
    bamboo(642, 768, -70, 150, 3)


PORTERS = ["s3-asian-vehiclemaker", "s3-asian-burner", "s3-asian-servant", "s3-asian-gardener", "s3-asian-hunter", "s3-asian-saboteur"]
# hall, room and stones are built as in `roman.py`, with these parts
R_.__dict__.update(column=column, cornice=cornice, PORTERS=PORTERS)

LIGHT = ((.64, .48, -.76), 4.1, (1, .92, .78), (.52, .64, .84), .44, (1.0, .82, .60))
WALLS = dict(R_.WALLS)
REST = dict(chip=(5, 1.2, 3.6))
CREW = [("smith", "s3-asian-vehiclemaker", "work", 8, 6), ("stone", "s3-asian-vehiclemaker", "walk_stone", 14, 8), ("wood", "s3-asian-burner", "walk_log", 14, 8), ("back", "s3-asian-servant", "walk", 150, 1), ("chief", "s3-asian-leader", "walk", 14, 1)]
