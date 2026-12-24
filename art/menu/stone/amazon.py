# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The Amazons: white limestone, domes and flowers of jade, violet plaster, a pointed gate under a golden moon.

The ground plan is that of `roman.py` (every name lies at the same place); what is built on it is their own."""
import roman as R_
from roman import *


def materials():
    stone("marble", (170, 164, 170), (210, 205, 206), (238, 234, 232), scale=.016, vein=(146, 134, 160), much=.4, rough=.55, bump=.22, dirt=(62, 54, 58), dirty=.8, worn=.4, moss=.12)
    stone("relief", (188, 176, 160), (220, 210, 194), (241, 234, 220), scale=.02, rough=.6, bump=.2, dirt=(66, 48, 40), dirty=1.0, worn=.45, reach=9)
    stone("travertine", (140, 134, 134), (180, 173, 168), (212, 205, 196), scale=.022, rough=.72, bump=.42, dirt=(46, 42, 36), dirty=.95, moss=.75, worn=.5, pits=.35, tooled=.6)
    stone("plate", (206, 200, 192), (229, 223, 213), (245, 240, 231), scale=.01, vein=(176, 166, 180), much=.35, rough=.45, bump=.1, dirt=(76, 62, 58), dirty=.75, worn=.3, reach=8)
    stone("porphyry", (96, 12, 40), (128, 20, 54), (156, 34, 70), scale=.016, rough=.24, bump=.05, dirt=(30, 4, 14), dirty=.65, worn=.22, polish=.5, reach=8)
    stone("tuff", (104, 98, 98), (142, 135, 130), (174, 167, 158), scale=.02, rough=.8, bump=.6, dirt=(38, 34, 30), dirty=.95, moss=.9, worn=.45, pits=.35, tooled=.7)
    stone("jade", (10, 84, 76), (22, 122, 108), (60, 162, 142), scale=.02, vein=(120, 200, 178), much=.3, rough=.2, bump=.05, dirt=(6, 34, 34), dirty=.75, worn=.35, polish=.55, reach=8)
    plaster("green", (28, 110, 88), (46, 142, 112))
    plaster("ash", (130, 124, 126), (158, 150, 148))
    plaster("red", (76, 46, 116), (106, 72, 148))                   # the wall: violet
    plaster("blue", (12, 66, 72), (24, 92, 96))                     # the frieze: dark jade
    plaster("deep", (58, 44, 98), (82, 64, 124))                    # behind the bare reliefs
    plaster("heaven", (126, 172, 204), (184, 208, 216))
    plaster("dark", (42, 34, 46), (60, 50, 62))
    plaster("chalk", (222, 214, 208), (242, 236, 228))
    gold("gold")
    gold("bronze", (192, 146, 78), .36, (44, 28, 14))
    wood("timber", (92, 56, 30), (152, 100, 56), (202, 150, 92))
    for n_, d_ in (("fresh", "x"), ("freshz", "z")):
        wood(n_, (166, 112, 58), (214, 160, 92), (242, 204, 140), d_)
    wood("timberz", (92, 56, 30), (152, 100, 56), (202, 150, 92), "z")
    plain("rope", (200, 168, 108), .8, .3, .5, .5)
    plain("iron", (150, 142, 150), .4, .3, .2, .3, .6)
    plain("ivy", (52, 120, 46), .5, .2, .12, .2, shine=.5, dirty=.5, soft=.1)
    plain("vine", (92, 72, 50), .8, .3, .3, .5)
    plain("grass", (84, 140, 52), .6, .2, .1, .2, dirty=.3)
    plain("bloom", (196, 96, 206), .55, .2, .15, .15, dirty=.25, soft=.1)
    plain("heart", (250, 206, 84), .6, .2, .2, .2, dirty=.3)
    plain("scarlet", (174, 26, 62), .75, .16, .3, .25, dirty=.5)
    plain("linen", (232, 222, 206), .8, .12, .3, .25, dirty=.5)


def petal(at, a, h, out, wide, mat, bend=1.0, down=False):
    """A pointed leaf around the axis at = (x, y, z); a: to which side, out: how far its tip leans."""
    x, y, z, r = at
    n, m = 11, 7
    p = []
    for i in range(n):
        v = i / (n - 1)
        d = r + out * math.sin(v * math.pi * .5) ** 2 * bend
        w = wide * math.sin(math.pi * min(.985, .20 + v * .80)) ** .8
        for j in range(m):
            u = j / (m - 1) * 2 - 1
            q = d + 1.4 * (1 - u * u)
            p.append((x + math.cos(a) * q - math.sin(a) * u * w, y + math.sin(a) * q + math.cos(a) * u * w, z + (-h if down else h) * v))
    f = grid_faces(n, m, False)
    mesh("petal", p, [tuple(reversed(q)) for q in f] if down else f, mat)


def lotus(x, y, z, r, h, mats=("jade", "gold"), n=9):
    """A flower that carries something: two rows of petals."""
    for row, (k, out, w) in enumerate(((1.0, .62, .46), (.66, .46, .40))):
        for i in range(n):
            a = 2 * math.pi * (i + .5 * row) / n - math.pi / 2
            if math.sin(a) < .45:
                petal((x, y, z, r + 1.5 * row), a, h * k, r * out, r * w, mats[row % len(mats)])


def column(x, top, foot, r, y, stone_="marble", capital=46):
    """A slender shaft with a golden ribbon around it, in a ring of buds; a lotus of jade at its head."""
    z0, z1 = Z(foot, y), Z(top, y)
    t = lambda z, R, h: [(R + h * math.sin(a), z + h - h * math.cos(a)) for a in np.linspace(0, math.pi, 9)]
    w = r * 1.42
    lathe(x, y, [(w - 2, z0), (w, z0 + 2), (w, z0 + r * .34), (w - 2, z0 + r * .4)], stone_, 8)
    b = z0 + r * .4
    lathe(x, y, t(b, r * 1.06, r * .2), "jade", 48)
    lathe(x, y, t(b + r * .44, r * .98, r * .12), "gold", 48)
    shaft, head = b + r * .72, z1 - capital
    zs = np.linspace(shaft, head, 60)
    k = (zs - shaft) / (head - shaft)
    R = lambda q: r * (.94 - .14 * q + .05 * math.sin(math.pi * q))
    lathe(x, y, [(R(q), z) for q, z in zip(k, zs)], stone_, 64)
    # the ribbon goes up to the right
    turns = max(1.5, (head - shaft) / (r * 5.2))
    m = int(40 * turns)
    pts = [(x + (R(i / m) + .5) * math.sin(2 * math.pi * turns * i / m), y - (R(i / m) + .5) * math.cos(2 * math.pi * turns * i / m), shaft + (head - shaft) * i / m) for i in range(m + 1)]
    tube(pts, [(1.1, r * .11)] * len(pts), "gold", 7, 1, side=np.array((0, 0, 1)))
    q = r * .82
    lathe(x, y, t(head - r * .22, q * 1.0, r * .11), "gold", 40)
    lathe(x, y, [(q * .96, head), (q * 1.05, head + capital * .4), (q * 1.32, head + capital * .8)], "jade", 40)
    lotus(x, y, head + 1, q * .98, capital * .84)
    e = q * 1.5
    block(x - e, x + e, z1 - capital * .15, z1, y - e, y + e, stone_, 2, .2, .4)


def buds(x0, x1, z, h, y, mats=("jade", "gold"), pitch=1.05):
    """Petals side by side that hang from a cornice; every second one is of the other colour, and shorter."""
    n = max(2, round((x1 - x0) / (h * pitch)))
    w = (x1 - x0) / n
    for i in range(n * 2):
        x = x0 + (i / 2 + .25) * w
        k = i % 2
        L, W = h * (1 if k == 0 else .72), w * (.46 if k == 0 else .30)
        p = []
        for a in range(9):
            v = a / 8
            q = W * math.sin(math.pi * min(.985, .30 + v * .70)) ** .75
            for b in range(5):
                u = b / 4 * 2 - 1
                p.append((x + u * q, y - 2 - (3.4 if k == 0 else 1.6) * (1 - u * u) - 1.5 * math.sin(v * 2.6), z - L * v))
        mesh("bud", p, grid_faces(9, 5, False), mats[k])


def cornice(x0, x1, sy, h, out, y, mat, dentil=True):
    """A round moulding over hanging petals of jade and gold."""
    yf = y - out
    z = Z(sy, yf)
    prof = [(y + 40, z), (yf + 3, z)] + [(yf + 3 - 3 * math.sin(a), z - h * .14 + h * .14 * math.cos(a)) for a in np.linspace(0, math.pi, 9)] + quarter(yf + 4, z - h * .30, y - out * .5, z - h * .50, True) + [(y - out * .5, z - h * .56), (y + 40, z - h * .56)]
    moulding(x0, x1, prof, mat, chip=1.2)
    moulding(x0 + 3, x1 - 3, [(y + 40, z - h * .56), (y - out * .16, z - h * .56), (y - out * .16, z - h), (y + 40, z - h)], mat, chip=.6)
    if dentil:
        buds(x0 + 6, x1 - 6, z - h * .54, h * .46, y - out * .22)


def moon(x, sy, y, r, mat="gold", turn=.0, much=.34):
    """A new moon that lies on its back; sy: its middle."""
    n = 30
    pts, w = [], []
    for i in range(n + 1):
        u = i / n
        a = -math.pi / 2 + turn + (u - .5) * 1.72 * math.pi
        k = math.sin(math.pi * u) ** .8
        q = r * (1 - much * .5 * k)
        pts.append((x + q * math.cos(a), y - 4, Z(sy, y) + q * math.sin(a)))
        w.append((max(.5, r * much * .5 * k), max(.5, 4.5 * k)))
    tube(pts, w, mat, 10, 2, side=np.array((0, 1, 0)))


def flower(x, sy, y, r, mats=("bloom", "heart"), n=6):
    """Open, and it looks at us."""
    z = Z(sy, y)
    pl = []
    a0 = rnd.random() * 2
    for i in range(n):
        a = a0 + 2 * math.pi * i / n
        c, s = math.cos(a), math.sin(a)
        pl.append(((x + c * r * .12, y, z + s * r * .12), (c * .35, -1, s * .35 + .1), (c, -.2, s), r, (rnd.uniform(.85, 1.15),) * 3))
    leaves(pl, mats[0], "round")
    ball((x, y - r * .2, z), (r * .24, r * .18, r * .24), mats[1], 7)


def dome(x, y, z, r, h, mat="jade", ribs=9, tip="gold", form=1.0):
    """A dome like a closed flower, with ribs and a tip."""
    prof = lambda v: r * (math.cos(v * math.pi / 2) ** .62 * (1 + .10 * form * math.sin(v * math.pi)) if v < 1 else 0)
    vs = np.linspace(0, .965, 24)
    lathe(x, y, [(prof(v), z + h * v) for v in vs] + [(1.0, z + h)], mat, 48)
    for i in range(ribs):
        a = -math.pi + math.pi * (i + .5) / ribs
        tube([(x + (prof(v) + .4) * math.cos(a), y + (prof(v) + .4) * math.sin(a), z + h * v) for v in vs], [max(.6, r * .035)] * len(vs), tip, 6, 1)
    if tip:
        ball((x, y, z + h + r * .05), r * .10, tip, 8)
        tube([(x, y, z + h), (x, y, z + h + r * .42)], [r * .05, r * .015], tip, 6, 1)


def outline(R, n=48):
    """The way through the gate: a half circle that ends in a point, from left to right around (0, 0)."""
    out = []
    for i in range(n + 1):
        a = math.pi * i / n
        r = R * (1 + .19 * math.exp(-((a - math.pi / 2) / .21) ** 2))
        out.append((-r * math.cos(a), r * math.sin(a)))
    return out


def gate(x0, x1):
    """A gate that ends in a point, white and jade by turns; a golden moon above it between two buds."""
    c = (x0 + x1) / 2
    y = -44
    R, spring, low = 176, 462, 636
    zc = Z(spring, y)
    top = 226
    for a, b in ((x0, c - R), (c + R, x1)):
        ashlar_wall(a, b, spring - 40, low + 8, y, 44, 96, "marble", 74)
    # behind the joints: nobody looks through them; violet plaster over the ring
    way = outline(R + 6)
    for yy, mat, x2, x3 in ((y + 34, "dark", x0 + 4, x1 - 4), (y + 6, "red", x0 + 8, x1 - 8)):
        z1 = Z(top if mat == "red" else 230, yy)
        v, f = [], []
        for i, (px, pz) in enumerate(way):
            v += [(c + px, yy, zc + pz), (c + px, yy, max(z1, zc + pz + 1))]
            if i:
                f.append((2 * i - 2, 2 * i, 2 * i + 1, 2 * i - 1))
        for a, b in ((x2, c - R - 5), (c + R + 5, x3)):
            f.append(tuple(len(v) + j for j in range(4)))
            v += [(a, yy, zc - 6), (b, yy, zc - 6), (b, yy, z1), (a, yy, z1)]
        mesh("over", v, f, mat, False)
        if mat == "dark":
            for a, b in ((x2, c - R), (c + R, x3)):
                mesh("beside", [(a, yy, Z(low, yy)), (b, yy, Z(low, yy)), (b, yy, zc), (a, yy, zc)], [(0, 1, 2, 3)], mat, False)
    # the ring
    line = [np.array(p) for p in outline(R, 200)]
    long = np.concatenate([[0], np.cumsum([np.linalg.norm(b - a) for a, b in zip(line, line[1:])])])
    px, pz = np.array([p[0] for p in line]), np.array([p[1] for p in line])

    def on(s):
        s = np.clip(s, 0, long[-1])
        q = np.stack([np.interp(s, long, px), np.interp(s, long, pz)], 1)
        e = np.stack([np.interp(s + 3, long, px) - np.interp(s - 3, long, px), np.interp(s + 3, long, pz) - np.interp(s - 3, long, pz)], 1)
        e /= np.linalg.norm(e, axis=1)[:, None]
        return q, np.stack([-e[:, 1], e[:, 0]], 1)
    n = 15
    for i in range(n):
        s0, s1 = long[-1] * i / n, long[-1] * (i + 1) / n

        def bend(p, s0=s0, s1=s1):
            q, out = on(s0 + 1 + (s1 - s0 - 2) * p[:, 0] / 60)
            w = q + out * p[:, 2:3]
            return np.stack([c + w[:, 0], p[:, 1], zc + w[:, 1]], 1)
        block(0, 60, 0, 30, y - (14 if i % 2 else 8), y + 74, "jade" if i % 2 else "marble", 3, .4, 1.2, 6, warp=bend)
    m = 70
    q, out = on(np.linspace(0, long[-1], m + 1))
    for e, r_ in ((35, 1.9),):
        tube([(c + a[0] + b[0] * e, y - 7, zc + a[1] + b[1] * e) for a, b in zip(q, out)], [r_] * (m + 1), "gold", 8, 1)
    for k in (-1, 1):
        moon(c + k * 176, 276, y + 5, 21, much=.42)
        flower(c + k * 176, 272, y - 1, 9)
    for x in (x0 + 34, x1 - 34):
        block(x - 40, x + 40, Z(low + 24, y - 26), Z(low - 4, y - 26), y - 60, y + 20, "marble", 3, .5, 1.5)
        column(x, top - 2, low - 4, 22, y - 26, "marble", 54)
    # architrave with flowers, petals, attic
    ya = y - 48
    block(x0 - 4, x1 + 4, Z(top + 12, ya), Z(top - 20, ya), ya, y + 60, "marble", 3, .5, 1.2)
    k = 15
    for i in range(k):
        x = x0 + 14 + i * (x1 - x0 - 28) / (k - 1)
        if i % 2:
            ball((x, ya - 1, Z(top - 4, ya)), (5, 3, 5), "gold", 8)
        else:
            flower(x, top - 4, ya - 2, 11, ("jade", "gold"), 6)
    cornice(x0 - 12, x1 + 12, 176, 36, 28, ya, "marble")
    yb = y - 26
    ashlar_wall(x0 + 4, x1 - 4, 66, 178, yb, 58, 150, "marble", 60)
    block(x0 + 10, x1 - 10, Z(172, yb), Z(70, yb), yb + 24, yb + 50, "dark", 1, 0, 0, 40)
    cornice(x0 - 6, x1 + 6, 46, 26, 22, yb, "marble")
    zt = Z(47, yb)
    for k in (-1, 1):
        dome(c + k * 218, yb + 8, zt, 27, 36, form=1.3)
        dome(c + k * 118, yb + 8, zt, 17, 24, form=1.3)
    block(c - 26, c + 26, zt - 2, zt + 6, yb - 8, yb + 20, "marble", 2, .4, .6)
    moon(c, 24, yb - 4, 20, much=.5)
    a, b = x0 + 40, x1 - 40
    z0, z1 = Z(166, yb - 6), Z(80, yb - 6)
    block(a, b, z0, z1, yb - 6, yb + 10, "blue", 2, .3, .4)
    frame(a, b, z0, z1, [(-7, yb - 5), (-7, yb - 9), (-3, yb - 14), (1, yb - 14), (3, yb - 9), (3, yb + 10)], "gold")
    RECTS["title"] = [a + 10, 86, b - 10, 160]
    RECTS["saved"] = [c - R, 258, c + R, low]
    block(x0 - 14, x1 + 14, Z(786, y - 34), Z(750, y - 34), y - 34, y + 60, "marble", 4, .7, 2)


def palm(x, sy, y, high, lean=0.0, mats=("leafy", "bark")):
    """A stem that bows, a bunch of leaves at its end."""
    lit = STATE["lit"]
    leaf, stem = mats if lit else ("relief", "relief")
    z = Z(sy, y)
    at = lambda t: (x + lean * high * t * t, y - 3 - 3 * t, z + high * t)
    pts = [at(t) for t in np.linspace(0, 1, 14)]
    tube(pts, [(high * (.045 - .018 * t), 4) for t in np.linspace(0, 1, 14)], stem, 10, 2)
    e = at(1)
    for i in range(9):
        a = math.pi * (-.08 + 1.16 * i / 8)
        L = high * rnd.uniform(.34, .44)
        q = [(e[0] + math.cos(a) * L * t, e[1] - 4 - 5 * math.sin(t * 2.6), e[2] + math.sin(a) * L * t * .8 - L * .62 * t * t) for t in np.linspace(0, 1, 7)]
        tube(q, [(high * .040 * math.sin(math.pi * min(.96, .08 + t)) ** .7 + .4, 1.6) for t in np.linspace(0, 1, 7)], leaf, 7, 3)


def temple(x, sy, y, w, high):
    """A round house of columns whose dome is not closed yet: ribs of wood stand where stones are missing."""
    lit = STATE["lit"]
    white, blue_, wood_ = ("chalk", "jadep", "bark") if lit else ("relief",) * 3
    if lit and "jadep" not in bpy.data.materials:
        paint("jadep", (40, 146, 128), STATE["stone"], .03, .4, 1.1)
    z = Z(sy, y)
    h = high / 100
    for i, (a, b) in enumerate(((0, 6), (6, 12))):
        block(x - w * (.62 - .06 * i), x + w * (.62 - .06 * i), z + a * h, z + b * h, y - 24 + 4 * i, y, white, 2, .3, .6)
    r = w * .47
    # the inner house, dark between the columns
    block(x - r * .62, x + r * .62, z + 12 * h, z + 52 * h, y - 5, y + 2, "deep" if lit else white, 2, .2, 0)
    for i in range(6):
        a = math.pi * (i + .5) / 6
        cx, d = x - r * math.cos(a), 6 + 13 * math.sin(a)
        lathe(cx, y - d, [(3.9 * h, z + 12 * h), (3.9 * h, z + 14 * h), (2.7 * h, z + 15 * h), (2.4 * h, z + 47 * h), (3.6 * h, z + 51 * h), (3.6 * h, z + 53 * h)], white, 14)
    for a, b, q, mat in ((53, 57, 1.10, white), (57, 61, 1.04, blue_), (61, 64, 1.12, white)):
        lathe(x, y + 6, [(r * q * .3, z + a * h), (r * q, z + a * h), (r * q, z + b * h), (r * q * .3, z + b * h)], mat, 40, lambda w_, z_: 1 - .0 * w_)
    # the dome: closed at the left, ribs at the right
    n, m = 12, 9
    prof = lambda v: r * .92 * math.cos(v * math.pi / 2) ** .62
    z2, hd = z + 64 * h, 34 * h
    for i in range(n):
        a0, a1 = math.pi + math.pi * i / n, math.pi + math.pi * (i + 1) / n
        full = m if i < n * .5 else max(1, int(m * (.62 - .10 * (i - n * .5))))
        p = []
        for j in range(full + 1):
            v = j / m * .96
            for u in np.linspace(0, 1, 4):
                a = a0 + (a1 - a0) * (.03 + .94 * u)
                q = prof(v) + 1.2 * math.sin(math.pi * u)
                p.append((x + q * math.cos(a), y + 4 + q * .42 * math.sin(a), z2 + hd * v))
        mesh("shell", p, grid_faces(full + 1, 4, False), blue_)
        if i >= n * .5 - 1:
            vs = np.linspace(0, .98, 12)
            tube([(x + prof(v) * math.cos(a1), y + 5 + prof(v) * .42 * math.sin(a1), z2 + hd * v) for v in vs], [1.5 * h] * 12, wood_, 6, 1)
    ball((x, y + 2, z2 + hd), (3.4 * h, 3, 3.4 * h), wood_, 8)


def campaigns(x0, x1, sy0, sy1, y):
    """Their ship before an island with palms; one of them has come ashore."""
    import ship
    lit = STATE["lit"]
    k = (sy1 - sy0) / 260
    c = (x0 + x1) / 2
    moon(x0 + 46 * k, sy0 + 44 * k, y - 1, 22 * k, "gold" if lit else "relief")
    hills(x0, x1, sy0 + 184 * k, y, [10, 12, 16, 20, 34, 56, 76, 84, 70, 46], "hill" if lit else "relief", 3)
    palm(x1 - 74 * k, sy0 + 122 * k, y - 2, 74 * k, .3)
    palm(x1 - 40 * k, sy0 + 128 * k, y - 2, 60 * k, -.2)
    s = ship.shape("amazon")
    carve(s, ship.LOOKS, (c - 44 * k, sy0 + 196 * k), 1.66 * k, y, 30, 46, 10, 6, sub=0)
    waves(x0 + 6, x1 - 6, sy0 + 198 * k, y - 6, 4, 21 * k)
    ground(x0, x1, sy1 - 12, y, 12, 24)
    a, b = figure("s3-amazon-special3", "walk", .3)
    carve(a, b, (x1 - 88 * k, sy1 - 10), 4.4 * k, y, 34, 140, 8, 18, flip=True)


def free_play(x0, x1, sy0, sy1, y):
    """A temple goes up among palms; one works, one brings wood."""
    lit = STATE["lit"]
    k = (sy1 - sy0) / 260
    c = (x0 + x1) / 2
    hills(x0, x1, sy0 + 190 * k, y, [70, 84, 76, 54, 40, 36, 46, 66, 88, 80], "hill" if lit else "relief", 3)
    palm(x0 + 56 * k, sy1 - 40 * k, y - 2, 150 * k, -.06)
    palm(x1 - 48 * k, sy1 - 60 * k, y - 2, 120 * k, .06)
    temple(c + 6 * k, sy1 - 18 * k, y, 168 * k, 214 * k)
    ground(x0, x1, sy1 - 12, y, 12, 30)
    a, b = figure("s3-amazon-vehiclemaker", "work", .10)
    carve(a, b, (x0 + 62 * k, sy1 - 10), 3.7 * k, y, 30, 34, 8, 18)
    a, b = figure("s3-amazon-burner", "walk_log", .3)
    carve(a, b, (x1 - 58 * k, sy1 - 10), 3.7 * k, y, 32, 214, 8, 18)


def ranked(x0, x1, sy0, sy1, y):
    """Two leaders under a wide moon and stars."""
    lit = STATE["lit"]
    k = (sy1 - sy0) / 260
    c = (x0 + x1) / 2
    mat = "gold" if lit else "relief"
    moon(c, sy0 + 78 * k, y - 1, 48 * k, mat)
    for dx, dy, r in ((-84, 40, 7), (-46, 24, 5), (84, 40, 7), (46, 24, 5), (0, 70, 9)):
        pl = [((c + dx * k, y - 3, Z(sy0 + dy * k, y)), (0, -1, 0), (math.cos(a), 0, math.sin(a)), r * k * 1.5, (1, 1, 1)) for a in np.arange(5) * 2 * math.pi / 5 + math.pi / 2]
        leaves(pl, mat, "laurel")
    ground(x0, x1, sy1 - 12, y, 12, 30)
    for m, name, t in ((-1, "s3-amazon-leader", .34), (1, "s3-egyptian-leader", .50)):
        moves = __import__("people").F[name]["moves"]
        a, b = figure(name, next(q for q in moves if not q.startswith("walk")), t)
        carve(a, b, (c + m * 84 * k, sy1 - 11), 4.8 * k, y, 38, 30 if m < 0 else 150, 8, 14)


def in_bloom(places, r=8):
    for x, sy, y in places:
        flower(x + rnd.uniform(-6, 6), sy + rnd.uniform(-6, 6), y - 12, r * rnd.uniform(.8, 1.25))


def green():
    """Creepers in bloom."""
    ivy([(40, 780, -90), (60, 700, -92), (50, 600, -100), (66, 500, -96)], count=52, size=15, spread=28)
    in_bloom([(44, 748, -92), (62, 690, -94), (48, 640, -98), (58, 580, -100), (66, 520, -97), (36, 700, -92)])
    yield
    ivy([(1896, 768, -60), (1880, 640, -62), (1868, 480, -60), (1878, 330, -64), (1850, 250, -78), (1800, 236, -84)], count=120, size=16, spread=42)
    ivy([(640, 768, -70), (628, 700, -72), (634, 600, -70), (628, 520, -66)], count=42, size=14, spread=22)
    in_bloom([(1892, 740, -62), (1872, 690, -62), (1888, 610, -62), (1866, 540, -61), (1884, 430, -61), (1868, 370, -62), (1882, 300, -66), (1850, 256, -80), (1816, 238, -84), (1896, 660, -62), (1876, 470, -60)], 9)
    in_bloom([(638, 730, -71), (626, 660, -71), (636, 590, -70), (630, 540, -67)], 7)


PORTERS = ["s3-amazon-vehiclemaker", "s3-amazon-burner", "s3-amazon-servant", "s3-amazon-gardener", "s3-amazon-hunter", "s3-amazon-saboteur"]
# hall, room and stones are built as in `roman.py`, with these parts
R_.__dict__.update(column=column, cornice=cornice, PORTERS=PORTERS)

LIGHT = ((.66, .48, -.74), 4.1, (1, .92, .80), (.54, .60, .86), .44, (1.0, .82, .66))
WALLS = dict(R_.WALLS)
REST = dict(chip=(6, 1.4, 4.2))
CREW_SIZE = 2.6      # (they are taller, and a hammer goes above that)
CREW = [("smith", "s3-amazon-vehiclemaker", "work", 8, 6), ("stone", "s3-amazon-vehiclemaker", "walk_stone", 14, 8), ("wood", "s3-amazon-burner", "walk_log", 14, 8), ("back", "s3-amazon-servant", "walk", 150, 1), ("chief", "s3-amazon-leader", "walk", 14, 1)]
