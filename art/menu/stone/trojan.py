# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The Trojans: walls of large grey stones, red wooden columns that grow thicker upwards, frescoes with waves, black and orange clay.

The ground plan is that of `roman.py`; what is built on it is their own."""
import roman as R_
from roman import *
import workers
from outfits import TROY, figure as register, trojan4
from trades import MAN4


@register("s4-trojan-worker", "s4", MAN4, {**TROY, **workers.IRONMEN}, workers.work(13))
def _(s, b, x):
    trojan4(s, b)
    workers.craft(s, b, x)


def materials():
    stone("marble", (138, 128, 116), (184, 174, 158), (218, 210, 194), scale=.016, vein=(120, 104, 90), much=.3, rough=.7, bump=.4, dirt=(48, 36, 24), dirty=.9, worn=.5, moss=.25, pits=.2)
    stone("relief", (190, 172, 146), (220, 204, 178), (240, 228, 206), scale=.02, rough=.62, bump=.24, dirt=(66, 42, 22), dirty=1.0, worn=.5, reach=9)
    stone("travertine", (124, 116, 104), (166, 156, 140), (202, 192, 174), scale=.02, rough=.76, bump=.5, dirt=(40, 32, 20), dirty=.95, moss=.7, worn=.5, pits=.35, tooled=.6)
    stone("plate", (202, 188, 160), (226, 214, 188), (242, 233, 212), scale=.01, vein=(190, 160, 120), much=.3, rough=.5, bump=.12, dirt=(74, 48, 26), dirty=.8, worn=.35, reach=8)
    stone("porphyry", (98, 22, 12), (132, 34, 18), (160, 50, 28), scale=.02, rough=.3, bump=.08, dirt=(26, 8, 6), dirty=.7, worn=.25, polish=.3, spots=((220, 150, 110), .28, .14), reach=8)
    stone("tuff", (92, 86, 76), (130, 122, 108), (164, 154, 138), scale=.02, rough=.82, bump=.6, dirt=(32, 28, 18), dirty=.95, moss=.8, worn=.45, pits=.4, tooled=.6)
    plaster("green", (40, 108, 70), (62, 138, 92))
    plaster("ash", (124, 110, 92), (150, 134, 114))
    plaster("red", (44, 92, 132), (74, 126, 164))                    # the wall: a fresco in blue
    plaster("blue", (28, 22, 20), (48, 38, 34))                      # the frieze: black glaze
    plaster("night", (22, 50, 96), (38, 76, 130))
    plaster("deep", (132, 60, 30), (164, 84, 46))                    # behind the bare reliefs: orange clay
    plaster("heaven", (78, 146, 184), (134, 188, 208))
    plaster("dark", (40, 32, 26), (56, 46, 38))
    plaster("rust", (150, 32, 18), (184, 50, 30))
    plaster("cream", (226, 208, 170), (242, 230, 200))
    plaster("clay_", (196, 98, 42), (222, 128, 66))
    plaster("glaze", (30, 24, 24), (50, 42, 40))
    gold("gold")
    gold("bronze", (196, 124, 58), .36, (44, 22, 8))
    wood("timber", (88, 50, 20), (150, 94, 44), (200, 142, 78))
    for n_, d_ in (("fresh", "x"), ("freshz", "z")):
        wood(n_, (160, 104, 48), (210, 152, 82), (240, 198, 128), d_)
    wood("timberz", (88, 50, 20), (150, 94, 44), (200, 142, 78), "z")
    wood("redz", (110, 20, 12), (154, 34, 20), (186, 54, 32), "z", .7)
    plain("rope", (196, 160, 96), .8, .3, .5, .5)
    plain("iron", (150, 100, 52), .45, .3, .2, .3, .6)
    plain("ivy", (92, 116, 56), .5, .2, .12, .2, shine=.5, dirty=.5, soft=.1)          # olive
    plain("vine", (96, 74, 46), .8, .3, .3, .5)
    plain("grass", (112, 136, 50), .6, .2, .1, .2, dirty=.3)
    plain("scarlet", (184, 30, 18), .75, .16, .3, .25, dirty=.5)
    plain("linen", (232, 218, 186), .8, .12, .3, .25, dirty=.5)


def column(x, top, foot, r, y, stone_="marble", capital=46):
    """Red wood on a low base of stone, thicker above than below; a black cushion and a plate at its head."""
    z0, z1 = Z(foot, y), Z(top, y)
    w = r * 1.3
    lathe(x, y, [(w * .97, z0), (w, z0 + 2), (w, z0 + r * .36), (w * .94, z0 + r * .44), (r * .7, z0 + r * .44)], stone_, 48)
    head = z1 - capital
    shaft = z0 + r * .44
    zs = np.linspace(shaft, head, 50)
    k = (zs - shaft) / (head - shaft)
    flutes = lambda w_, z: 1 - .03 * np.abs(np.sin(w_ * 9))
    lathe(x, y, [(r * (.76 + .22 * q), z) for q, z in zip(k, zs)], "redz", 160, flutes)
    q = r * .98
    lathe(x, y, [(q - 1, head - 7), (q + 1.6, head - 5.5), (q + 1.6, head - 2), (q, head)], "gold", 40)
    c = capital * .52
    cushion = [(q * .98, head)] + [(q * 1.0 + q * .56 * math.sin(math.pi * t) ** .75, head + c * t) for t in np.linspace(.06, .94, 12)] + [(q * 1.06, head + c)]
    lathe(x, y, cushion, "glaze", 48)
    lathe(x, y, [(q * 1.05, head + c), (q * 1.22, head + c + 1), (q * 1.22, head + c + capital * .10), (q * 1.05, head + c + capital * .11)], "gold", 40)
    # white leaves painted on the cushion
    for i in range(9):
        a = 2 * math.pi * (i + .5) / 9 - math.pi / 2
        if math.sin(a) < .4:
            p = []
            for t in np.linspace(.12, .88, 9):
                rr = q + q * .56 * math.sin(math.pi * t) ** .75 + .9
                for u in (-1, 0, 1):
                    ww = r * .13 * math.sin(math.pi * t)
                    p.append((x + math.cos(a) * rr - math.sin(a) * u * ww, y + math.sin(a) * rr + math.cos(a) * u * ww, head + c * t))
            mesh("leaf", p, grid_faces(9, 3, False), "cream")
    b = q * 1.42
    block(x - b, x + b, head + c + capital * .11, z1 - capital * .12, y - b, y + b, "glaze", 1.5, .2, .3)
    block(x - b - 2, x + b + 2, z1 - capital * .14, z1, y - b - 2, y + b, stone_, 1.5, .3, .8)


def discs(x0, x1, z, r, y, mats, pitch=2.5):
    """The painted ends of round beams."""
    n = int((x1 - x0) / (r * pitch))
    for i in range(n):
        x = x0 + (i + .5) * (x1 - x0) / n
        m = mats[i % len(mats)]
        w = np.arange(28) * 2 * math.pi / 28
        for rr, d, mat in ((r, 3.0, "cream"), (r * .76, 4.4, m), (r * .30, 5.6, "cream")):
            p = [(x + rr * math.cos(t), y - d, z + rr * math.sin(t) / C) for t in w] + [(x + rr * math.cos(t), y + 6, z + rr * math.sin(t) / C) for t in w]
            f = [tuple(range(28))] + [(j + 28, (j + 1) % 28 + 28, (j + 1) % 28, j) for j in range(28)]
            o = mesh("disc", p, f, mat, False)


def cornice(x0, x1, sy, h, out, y, mat, dentil=True):
    """A plate of stone over the round ends of the beams, a fillet of wood below."""
    yf = y - out
    z = Z(sy, yf)
    moulding(x0, x1, [(y + 40, z), (yf, z), (yf, z - h * .26), (yf + 5, z - h * .32), (y + 40, z - h * .32)], mat, chip=2)
    block(x0 + 6, x1 - 6, z - h * .82, z - h * .30, y - out * .30, y + 30, "night" if dentil else mat, 1.5, .4, .3, 12)
    if dentil:
        discs(x0 + 8, x1 - 8, z - h * .56, h * .225 * C, y - out * .30, ("rust", "glaze", "clay_"))
    moulding(x0 + 3, x1 - 3, [(y + 40, z - h * .82), (y - out * .5, z - h * .82), (y - out * .5, z - h), (y + 40, z - h)], "redz" if dentil else mat, chip=.8)


def meander(x0, x1, sy0, sy1, y, mat):
    """A band that winds back into itself."""
    h = sy1 - sy0
    n = max(1, round((x1 - x0) / (h * 1.25)))
    w = (x1 - x0) / n
    u, v = w / 5, h / 5
    for i in range(n):
        a = x0 + i * w
        for q0, q1, r0, r1 in ((0, 5, 4.1, 5), (0, .9, 0, 5), (0, 4, 0, .9), (3.1, 4, 0, 3.4), (1.7, 4, 2.5, 3.4)):
            block(a + q0 * u, a + q1 * u + .2, Z(sy0 + r1 * v, y), Z(sy0 + r0 * v, y), y - 3, y + 2, mat, .8, .1, .3, 9, vary=.02)


def spirals(x0, x1, sy, y, r, mat):
    """Waves that run after each other."""
    n = max(1, round((x1 - x0) / (r * 2.5)))
    w = (x1 - x0) / n
    for i in range(n):
        x = x0 + (i + .5) * w
        pts = []
        for j in range(26):
            u = j / 25
            a = -math.pi / 2 - u * 3.4 * math.pi
            R = r * (1 - .86 * u)
            pts.append((x + R * math.cos(a), y - 2.4, Z(sy, y) + R * math.sin(a) / C))
        tube([(x + w * .5 + r * .1, y - 2.4, Z(sy, y) - r * .98 / C)] + pts, [(r * .13, 1.6)] * 27, mat, 7, 2, side=np.array((0, 1, 0)))


def horns(x, sy, y, w, mat="cream"):
    """The horns of a bull in stone, as they stand on their roofs."""
    z, u = Z(sy, y), w / 10
    for m in (-1, 1):
        tube([(x + m * 1.0 * u, y, z + 1.2 * u), (x + m * 3.4 * u, y, z + 1.6 * u), (x + m * 4.4 * u, y, z + 4.2 * u), (x + m * 4.2 * u, y, z + 8.0 * u)], [(1.5 * u, 1.3 * u), (1.6 * u, 1.3 * u), (1.2 * u, 1.0 * u), (.25 * u, .25 * u)], mat, 12, 6)
    block(x - 4.6 * u, x + 4.6 * u, z - .4 * u, z + 1.8 * u, y - 1.7 * u, y + 1.7 * u, mat, 3, .4, 1)


def horse(x, sy, y, size, m, mat, mane):
    """A horse of planks that stands with its forefeet on something; m: where it looks."""
    P = lambda a, b, c=0: (x + m * a * size, y + c * size, Z(sy, y) + b * size)
    tube([P(-.9, .95), P(-.3, 1.05), P(.35, 1.2), P(.62, 1.5)], [(q * size, q * size * .62) for q in (.36, .34, .38, .3)], mat, 14, 5)
    tube([P(.5, 1.3), P(.85, 1.95), P(1.0, 2.35)], [(q * size, q * size * .6) for q in (.33, .23, .18)], mat, 12, 5)
    tube([P(.92, 2.4), P(1.3, 2.22), P(1.52, 2.02)], [(q * size, q * size * .66) for q in (.2, .15, .11)], mat, 12, 4)
    for a, b, c, d, e in ((-1.0, .85, -1.06, .42, -.95), (-.75, .8, -.66, .42, -.72), (.5, 1.1, .82, .92, .86), (.3, 1.0, .5, .7, .55)):
        tube([P(a, b), P(c, d), P(e, 0 if a < 0 else .42)], [size * q for q in (.17, .10, .085)], mat, 9, 4)
        ball(P(e + .04, .04 if a < 0 else .46), (size * .12, size * .1, size * .07), mane, 8)
    tube([P(-1.15, 1.05), P(-1.45, .9), P(-1.5, .4)], [size * q for q in (.10, .11, .04)], mane, 8, 4)
    tube([P(.28, 1.66, -.02), P(.66, 2.15, -.02), P(.84, 2.62, -.02)], [(size * .10, size * .16)] * 3, mane, 8, 4)
    tube([P(.9, 2.5), P(.88, 2.72)], [size * .06, size * .02], mat, 7, 1)
    ball(P(1.1, 2.36, -.12), (size * .045,) * 3, "glaze" if mat != "relief" else mat, 7)


def boulders(x0, x1, sy0, sy1, y, high, long, mat, deep=40):
    """Large stones of many shapes, small ones in the gaps."""
    s, row = sy0, 0
    while s < sy1 - 2:
        h = min(high * rnd.uniform(.86, 1.16), sy1 - s)
        if sy1 - s - h < high * .45:
            h = sy1 - s
        cuts = [x0]
        while cuts[-1] < x1:
            cuts.append(cuts[-1] + long * rnd.uniform(.55, 1.4))
        cuts[-1] = x1
        if len(cuts) > 2 and x1 - cuts[-2] < long * .35:
            del cuts[-2]
        slants = [0] + [rnd.uniform(-.24, .24) * h for _ in cuts[1:-1]] + [0]
        za, zb = Z(s + h, y), Z(s, y)
        for (a, sa), (b, sb) in zip(zip(cuts, slants), zip(cuts[1:], slants[1:])):
            def lean_(p, a=a, b=b, sa=sa, sb=sb):
                t = (p[:, 2] - (za + zb) / 2) / max(1, zb - za)
                u = (p[:, 0] - a) / (b - a)
                q = p.copy()
                q[:, 0] += (sa * (1 - u) + sb * u) * t
                return q
            block(a + .8, b - .8, za + .8, zb - .8, y + rnd.uniform(-5, 2), y + deep, mat, 7, 1.6, 2.6, 7, tint=rnd.choice([(1, 1, 1), (.9, .92, .96), (1.06, 1.02, .95), (.96, .9, .84)]), warp=lean_)
        s += h
        row += 1


def gate(x0, x1):
    """Posts and a lintel of single stones; above it two horses at a column, as over the oldest gates. The name between beam ends."""
    c = (x0 + x1) / 2
    y = -44
    R, low, top = 176, 636, 300
    for a, b in ((x0 - 2, c - R), (c + R, x1 + 2)):
        boulders(a, b, 230, low + 8, y, 62, 84, "marble", 74)
        mesh("back", [(a + 4, y + 34, Z(low, y)), (b - 2, y + 34, Z(low, y)), (b - 2, y + 34, Z(232, y)), (a + 4, y + 34, Z(232, y))], [(0, 1, 2, 3)], "dark", False)
    for m in (-1, 1):
        block(*sorted((c + m * (R - 1), c + m * (R + 24))), Z(low + 6, y - 8), Z(top - 4, y - 8), y - 14, y + 60, "travertine", 6, 1.2, 3)

    def arched(p):
        q = p.copy()
        q[:, 2] += 15 * (1 - ((p[:, 0] - c) / (R + 40)) ** 2) * (p[:, 2] > Z(top - 20, y))
        return q
    block(c - R - 40, c + R + 40, Z(top, y - 14), Z(top - 46, y - 14), y - 20, y + 60, "travertine", 6, 1.2, 3, warp=arched)
    # the triangle over it
    zt, zb = Z(182, y - 4), Z(top - 50, y - 4)
    mesh("panel", [(c - 150, y - 4, zb), (c + 150, y - 4, zb), (c + 60, y - 4, zt), (c - 60, y - 4, zt)], [(0, 1, 2, 3)], "rust", False)
    for x in (x0 + 34, x1 - 34):
        block(x - 40, x + 40, Z(low + 24, y - 26), Z(low - 4, y - 26), y - 60, y + 20, "marble", 4, .8, 2)
        column(x, 230, low - 4, 23, y - 26, "marble", 56)
    ya = y - 48
    s0 = 244
    for m in (-1, 1):
        horse(c - m * 62, s0, ya + 24, 27, m, "clay_", "glaze")
    column(c, 190, s0, 9, ya + 22, "marble", 18)
    # architrave with waves, beam ends, attic
    block(x0 - 4, c - 104, Z(230, ya), Z(192, ya), ya, y + 60, "night", 2, .5, .8, 12)
    block(c + 104, x1 + 4, Z(230, ya), Z(192, ya), ya, y + 60, "night", 2, .5, .8, 12)
    spirals(x0 + 4, c - 110, 211, ya, 13, "cream")
    spirals(c + 110, x1 - 4, 211, ya, 13, "cream")
    cornice(x0 - 12, x1 + 12, 154, 38, 26, ya, "marble")
    yb = y - 26
    boulders(x0 + 6, x1 - 6, 62, 166, yb, 52, 120, "marble", 60)
    block(x0 + 10, x1 - 10, Z(164, yb), Z(68, yb), yb + 24, yb + 50, "dark", 1, 0, 0, 40)
    cornice(x0 - 2, x1 + 2, 42, 26, 22, yb, "marble", False)
    for i in range(5):
        horns(x0 + 40 + i * (x1 - x0 - 80) / 4, 44, yb + 6, 46)
    a, b = x0 + 40, x1 - 40
    z0, z1 = Z(166, yb - 6), Z(80, yb - 6)
    block(a, b, z0, z1, yb - 6, yb + 10, "night", 2, .3, .4)
    frame(a, b, z0, z1, [(-7, yb - 5), (-7, yb - 9), (-3, yb - 14), (1, yb - 14), (3, yb - 9), (3, yb + 10)], "gold")
    RECTS["title"] = [a + 10, 86, b - 10, 160]
    RECTS["saved"] = [c - R, 262, c + R, low]
    block(x0 - 14, x1 + 14, Z(786, y - 34), Z(750, y - 34), y - 34, y + 60, "marble", 5, 1.1, 3)


def campaigns(x0, x1, sy0, sy1, y):
    """The great horse on its wheels before the towers; a leader shows the way."""
    k = (sy1 - sy0) / 260
    c = (x0 + x1) / 2
    lit = STATE["lit"]
    m = "soil" if lit else "relief"
    hills(x0, x1, sy0 + 196 * k, y, [40, 52, 40, 30, 34, 50, 62, 50, 40], "hill" if lit else "relief", 3)
    # walls and towers of the city
    base = sy0 + 196 * k
    for a, b, h in ((0, .30, 88), (.30, .62, 58), (.62, .84, 104), (.84, 1, 62)):
        q0, q1 = x0 + (x1 - x0) * a, x0 + (x1 - x0) * b
        z = Z(base, y)
        block(q0, q1 - 1, z, z + h * k, y - 8, y + 4, m, 2, .6, 1.2)
        n = max(2, int((q1 - q0) / (15 * k)))
        for i in range(n):
            u = q0 + (i + .25) * (q1 - q0) / n
            block(u, u + (q1 - q0) / n * .5, z + h * k - 1, z + h * k + 10 * k, y - 9, y + 4, m, 1.5, .4, .8)
    horse(c - 44 * k, sy1 - 40 * k, y - 16, 66 * k, 1, "bark" if lit else "relief", "cloth" if lit else "relief")
    z = Z(sy1 - 36 * k, y)
    block(c - 128 * k, c + 40 * k, z - 6 * k, z + 6 * k, y - 34, y, "bark" if lit else "relief", 2, .5, 1)
    for dx in (-104, 16):
        x = c + dx * k
        w = np.arange(40) * 2 * math.pi / 40
        tube([(x + 15 * k * math.cos(t), y - 36, z - 8 * k + 15 * k * math.sin(t)) for t in np.append(w, 0)], [3.4 * k] * 41, "bark" if lit else "relief", 8, 1)
        for i in range(3):
            a = i * math.pi / 3
            tube([(x - 14 * k * math.cos(a), y - 36, z - 8 * k - 14 * k * math.sin(a)), (x + 14 * k * math.cos(a), y - 36, z - 8 * k + 14 * k * math.sin(a))], [2 * k] * 2, "bark" if lit else "relief", 6, 1)
    ground(x0, x1, sy1 - 12, y, 12, 30)
    a, b = figure("s4-trojan-pikeman3", "walk", .3)
    carve(a, b, (x1 - 62 * k, sy1 - 10), 4.0 * k, y, 34, 30, 8, 18)


def free_play(x0, x1, sy0, sy1, y):
    """A store house goes up: one hammers, one brings planks."""
    k = (sy1 - sy0) / 260
    c = (x0 + x1) / 2
    hills(x0, x1, sy0 + 150 * k, y, [70, 90, 104, 84, 56, 40, 50, 70, 60], "hill" if STATE["lit"] else "relief", 3)
    tree(x0 + 66 * k, sy1 - 16 * k, y - 2, 184 * k)
    carve_house(house("trojan4", "store"), (c + 8 * k, sy1 - 14 * k), 1.45 * k, y, 30, 2, azimuth=52, elevation=16)
    ground(x0, x1, sy1 - 12, y, 12, 30)
    a, b = figure("s4-trojan-worker", "work", .10)
    carve(a, b, (x0 + 54 * k, sy1 - 10), 3.7 * k, y, 30, 34, 8, 18)
    a, b = figure("s4-trojan-burner", "walk_plank", .3)
    carve(a, b, (x1 - 54 * k, sy1 - 10), 3.7 * k, y, 32, 214, 8, 18)


def ranked(x0, x1, sy0, sy1, y):
    """Two warriors under a wreath."""
    k = (sy1 - sy0) / 260
    c = (x0 + x1) / 2
    wreath(c, sy0 + 62 * k, y - 2, 36 * k, "gold" if STATE["lit"] else "relief", "cloth" if STATE["lit"] else "relief")
    ground(x0, x1, sy1 - 12, y, 12, 30)
    for m, name, t in ((-1, "s4-trojan-pikeman3", .34), (1, "s4-roman-pikeman3", .50)):
        moves = __import__("people").F[name]["moves"]
        a, b = figure(name, next(q for q in moves if not q.startswith("walk")), t)
        carve(a, b, (c + m * 86 * k, sy1 - 11), 4.5 * k, y, 38, 30 if m < 0 else 150, 8, 14)


def green():
    """Olive branches and vine."""
    ivy([(40, 780, -90), (60, 700, -92), (50, 600, -100), (66, 500, -96)], count=56, size=15, spread=28)
    yield
    ivy([(1896, 768, -60), (1880, 640, -62), (1868, 480, -60), (1878, 330, -64), (1850, 250, -78), (1800, 236, -84)], count=120, size=16, spread=42)
    ivy([(640, 768, -70), (628, 700, -72), (634, 600, -70), (628, 520, -66)], count=42, size=14, spread=22)


PORTERS = ["s4-trojan-worker", "s4-trojan-burner", "s4-trojan-alchemist", "s4-trojan-worker", "s4-trojan-burner"]
R_.__dict__.update(column=column, cornice=cornice, PORTERS=PORTERS)

LIGHT = ((.68, .48, -.74), 4.1, (1, .91, .74), (.46, .58, .82), .42, (1.0, .80, .56))
WALLS = {**R_.WALLS, "kept": "night"}
REST = dict(chip=(8, 1.8, 5.0))
CREW = [("smith", "s4-trojan-worker", "work", 8, 6), ("stone", "s4-trojan-worker", "walk_stone", 14, 8), ("wood", "s4-trojan-burner", "walk_plank", 14, 8), ("back", "s4-trojan-alchemist", "walk", 150, 1), ("chief", "s4-trojan-pikeman3", "walk", 14, 1)]
