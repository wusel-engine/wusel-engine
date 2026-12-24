# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The Mayans: pale limestone in steps, walls of red stucco, jade, masks with long noses, a corbelled arch in the forest.

The ground plan is that of `roman.py`; what is built on it is their own."""
import roman as R_
from roman import *
import outfits
import workers
from outfits import MAYA, face, figure as register, hair, limbs, tunic
from trades import SLIGHT4


@register("s4-mayan-worker", "s4", SLIGHT4, {**MAYA, **workers.IRONMEN}, workers.work(13))
def _(s, b, x):
    face(s, b, nose=1.1, eyes="slit")
    hair(s, b, style="cap", ridge=.75, waves=13)
    limbs(s, b, shoes="bare", cuffs="gold")
    tunic(s, b, "team", low=-2.6)
    workers.craft(s, b, x)


def materials():
    stone("marble", (150, 142, 118), (192, 184, 156), (224, 216, 188), scale=.016, rough=.74, bump=.42, dirt=(44, 40, 24), dirty=.95, moss=.55, worn=.5, pits=.35)
    stone("relief", (180, 170, 142), (212, 202, 174), (236, 228, 204), scale=.02, rough=.66, bump=.26, dirt=(60, 44, 22), dirty=1.0, worn=.5, reach=9)
    stone("travertine", (128, 122, 98), (170, 162, 132), (204, 196, 164), scale=.022, rough=.78, bump=.55, dirt=(34, 34, 18), dirty=.95, moss=1.0, worn=.5, pits=.5, tooled=.4)
    stone("plate", (196, 186, 156), (222, 212, 184), (240, 232, 208), scale=.012, vein=(180, 160, 120), much=.25, rough=.6, bump=.18, dirt=(64, 50, 26), dirty=.8, worn=.4, reach=8)
    stone("porphyry", (96, 18, 12), (130, 26, 18), (156, 40, 26), scale=.02, rough=.36, bump=.1, dirt=(24, 8, 6), dirty=.7, worn=.3, polish=.25, spots=((210, 130, 90), .26, .14), reach=8)
    stone("tuff", (84, 84, 62), (120, 118, 90), (154, 150, 118), scale=.02, rough=.82, bump=.65, dirt=(28, 28, 14), dirty=.95, moss=1.2, worn=.4, pits=.5)
    plaster("green", (30, 112, 74), (50, 142, 96))
    plaster("ash", (118, 112, 90), (146, 138, 112))
    plaster("red", (138, 34, 20), (172, 52, 30))
    plaster("blue", (18, 104, 112), (34, 136, 142))                  # their blue is a green one
    plaster("woad", (16, 84, 104), (30, 114, 132))
    plaster("deep", (18, 82, 84), (32, 108, 106))
    plaster("heaven", (58, 150, 160), (110, 186, 184))
    plaster("dark", (32, 32, 20), (48, 46, 32))
    plaster("jade", (20, 128, 96), (48, 164, 124))
    plaster("ochre", (206, 142, 44), (232, 176, 78))
    plaster("bone", (222, 212, 184), (240, 232, 208))
    gold("gold")
    gold("bronze", (62, 150, 122), .3, (12, 46, 36), .1)             # rims of jade
    wood("timber", (78, 50, 22), (132, 90, 46), (178, 130, 74))
    for n_, d_ in (("fresh", "x"), ("freshz", "z")):
        wood(n_, (150, 98, 46), (202, 146, 80), (234, 192, 124), d_)
    wood("timberz", (78, 50, 22), (132, 90, 46), (178, 130, 74), "z")
    plain("rope", (188, 156, 92), .8, .3, .5, .5)
    plain("iron", (40, 92, 78), .35, .3, .2, .3, .1)
    plain("ivy", (44, 112, 34), .5, .25, .12, .2, shine=.55, dirty=.5, soft=.1)
    plain("vine", (82, 72, 38), .8, .3, .3, .5)
    plain("grass", (74, 132, 38), .6, .25, .1, .2, dirty=.3)
    plain("scarlet", (186, 28, 18), .75, .16, .3, .25, dirty=.5)
    plain("linen", (232, 220, 186), .8, .12, .3, .25, dirty=.5)
    plain("quetzal", (16, 132, 92), .45, .3, .2, .3, shine=.7, dirty=.4)
    plain("quetzal2", (30, 96, 148), .45, .3, .2, .3, shine=.7, dirty=.4)


def fret(x0, x1, sy0, sy1, y, mat, flip=False):
    """A stair that ends in a hook."""
    w, h = (x1 - x0) / 6, (sy1 - sy0) / 5
    cells = ["......", "XXXX..", "X..XX.", "X...XX", "....XX"] if False else ["XXXX..", "X..X..", "X.XX.X", "X...XX", "X..XXX"]
    for j, r_ in enumerate(cells):
        for i, q in enumerate(r_):
            if q == "X":
                k = 5 - i if flip else i
                block(x0 + k * w, x0 + (k + 1) * w + .3, Z(sy0 + (j + 1) * h, y) - .3, Z(sy0 + j * h, y), y - 5, y + 3, mat, 1, .2, .5, 8, vary=.03)


def mask(x, sy, y, w):
    """The face of the god of rain: square eyes, teeth, ear plugs, a long nose that rolls up."""
    u = w / 10
    z = lambda s_: Z(s_, y)
    top = sy - u * 3.4
    for i in (-1, 1):
        for (a, b, c, d, mat, out) in ((.7, 3.3, 0, 2.4, "marble", 9), (1.1, 2.9, .4, 2.0, "jade", 11), (3.6, 5.0, .2, 4.6, "marble", 7), (3.9, 4.7, 1.6, 3.2, "ochre", 10)):
            q = sorted((x + i * a * u, x + i * b * u))
            block(q[0], q[1], z(top + d * u), z(top + c * u), y - out, y + 2, mat, 1.4, .3, .7, 7)
        ball((x + i * 2.0 * u, y - 13, z(top + 1.2 * u)), (u * .42, 3, u * .5), "dark", 9)
        block(*sorted((x + i * .5 * u, x + i * 3.5 * u)), z(top - .1 * u), z(top - .9 * u), y - 11, y + 2, "marble", 1.4, .3, .7, 7)
    block(x - 3.2 * u, x + 3.2 * u, z(top + 3.4 * u), z(top + 2.7 * u), y - 9, y + 2, "red", 1.2, .3, .6, 7)
    for i in range(6):
        a = x + (i - 2.5) * u * 1.02
        block(a - u * .42, a + u * .42, z(top + 4.7 * u), z(top + 3.4 * u), y - 9, y + 2, "bone", 1.6, .3, .6, 7)
    pts = [(x, y - 8, z(top + .4 * u)), (x, y - 20, z(top + 1.4 * u)), (x, y - 27, z(top + 3.0 * u)), (x + u * .1, y - 30, z(top + 3.9 * u)), (x + u * .7, y - 32, z(top + 4.1 * u)), (x + u * .8, y - 30, z(top + 3.3 * u))]
    tube(pts, [u * .8, u * .78, u * .62, u * .52, u * .44, u * .3], "marble", 11, 5)


def column(x, top, foot, r, y, stone_="marble", capital=46):
    """A square pillar out of drums with frets on them, a plate and a small mask at its head."""
    z0, z1 = Z(foot, y), Z(top, y)
    w = r * 1.05
    block(x - w * 1.36, x + w * 1.36, z0, z0 + r * .7, y - w * 1.3, y + w, stone_, 3, .6, 1.8)
    s0, s1 = top + capital * .92, foot - r * .55
    n = max(2, round((s1 - s0) / (r * 2.5)))
    h = (s1 - s0) / n
    for i in range(n):
        a, b = s0 + i * h, s0 + (i + 1) * h
        block(x - w, x + w, Z(b, y) + .8, Z(a, y) - .8, y - w, y + w, stone_, 3.4, .8, 2.2, tint=rnd.choice([(1, 1, 1), (.93, .94, .92), (1.05, 1.03, .96)]))
        if i % 2 == 0:
            m = min(h, 2 * w) * .32
            c = (a + b) / 2
            block(x - m - 3, x + m + 3, Z(c + m + 3, y), Z(c - m - 3, y), y - w - 1, y - w + 4, "red" if stone_ == "marble" else "jade", 1, .2, .4, 8)
            fret(x - m, x + m, c - m, c + m, y - w - 1, "bone", i % 4 == 0)
    block(x - w * 1.2, x + w * 1.2, Z(top + capital * .92, y), Z(top + capital * .74, y), y - w * 1.2, y + w, "jade", 2, .4, 1)
    mask(x, top + capital * .46, y - w, capital * .92)
    block(x - w, x + w, Z(top + capital * .8, y), Z(top, y), y - w, y + w, stone_, 2, .5, 1)
    block(x - w * 1.45, x + w * 1.45, z1 - capital * .15, z1, y - w * 1.4, y + w, stone_, 2, .5, 1.2)


def cornice(x0, x1, sy, h, out, y, mat, dentil=True):
    """Two slanted courses, between them a row of short round posts."""
    yf = y - out
    z = Z(sy, yf)
    moulding(x0, x1, [(y + 40, z), (yf, z), (yf + 1, z - h * .20), (y - out * .45, z - h * .40), (y + 40, z - h * .40)], mat, chip=2)
    moulding(x0 + 3, x1 - 3, [(y + 40, z - h * .72), (y - out * .30, z - h * .72), (y - out * .62, z - h * .84), (y - out * .62, z - h), (y + 40, z - h)], mat, chip=2)
    if not dentil:
        block(x0 + 8, x1 - 8, z - h * .74, z - h * .38, y - out * .14, y + 30, mat, 2, .5, 1)
        return
    block(x0 + 8, x1 - 8, z - h * .74, z - h * .38, y - out * .05, y + 30, "red", 2, .5, 0, 12)
    n = int((x1 - x0) / 12.5)
    for i in range(n):
        x = x0 + (i + .5) * (x1 - x0) / n
        lathe(x, y - out * .16, [(4.4, z - h * .74), (4.8, z - h * .56), (4.4, z - h * .38)], "jade" if i % 5 == 2 else mat, 12)


def feathers(x, sy, y, r, a0, a1, n, mats=("quetzal", "scarlet", "quetzal2"), wide=1.0, up=1.0):
    """A fan of long feathers around a point."""
    for i in range(n):
        a = a0 + (a1 - a0) * i / (n - 1)
        L = r * (1 if i % 2 else .84)
        c, s = math.cos(a), math.sin(a)
        P = lambda t, d=0: (x + c * L * t - s * d, y - 2 - 7 * math.sin(t * 2.6) - i % 2, Z(sy, y) + (s * L * t - 6 * t * t) * up + c * d)
        tube([P(.16), P(.5), P(.86), P(1)], [(r * .035 * wide, 1.4), (r * .075 * wide, 1.8), (r * .085 * wide, 1.6), (r * .02, .8)], mats[i % len(mats)], 7, 4)
        tube([P(.16), P(.95)], [.9, .5], "bone", 5, 3)


def corbel(c, R, y, low, spring, top, rows):
    """Half widths of the opening, from below to above: an arch of stones that come nearer to each other."""
    out = []
    for i in range(rows):
        t = (i + .5) / rows
        out.append((spring - (spring - top) * i / rows, spring - (spring - top) * (i + 1) / rows, R * (1 - .72 * t ** 1.35)))
    return out


def gate(x0, x1):
    """Three steps with a corbelled arch, masks at its sides, one with feathers above; the name on the highest step."""
    c = (x0 + x1) / 2
    y = -44
    R, spring, low, top = 176, 420, 636, 254
    for a, b in ((x0 - 2, c - R), (c + R, x1 + 2)):
        ashlar_wall(a, b, spring, low + 8, y, 46, 96, "marble", 74)
    steps = corbel(c, R, y, low, spring, top, 5)
    for i, (s1, s0, w) in enumerate(steps):
        for m in (-1, 1):
            a, b = sorted((c + m * w, c + m * (x1 - c - 4)))
            ashlar_wall(a, b, s0, s1, y - 2 - i, s1 - s0, 110, "marble", 74)
            # a light edge at each step
            block(*sorted((c + m * (w - 5), c + m * (w + 26))), Z(s0 + 8, y - 8), Z(s0 - 1, y - 8), y - 10, y + 40, "bone", 1.5, .4, 1)
        mesh("back", [(x0 + 6, y + 34, Z(s1, y)), (c - w, y + 34, Z(s1, y)), (c - w, y + 34, Z(s0, y)), (x0 + 6, y + 34, Z(s0, y))], [(0, 1, 2, 3)], "dark", False)
        mesh("back", [(c + w, y + 34, Z(s1, y)), (x1 - 6, y + 34, Z(s1, y)), (x1 - 6, y + 34, Z(s0, y)), (c + w, y + 34, Z(s0, y))], [(0, 1, 2, 3)], "dark", False)
    w = steps[-1][2]
    block(c - w - 30, c + w + 30, Z(top + 2, y - 6), Z(224, y - 6), y - 12, y + 40, "marble", 3, .6, 2)
    for x in (x0 + 34, x1 - 34):
        block(x - 40, x + 40, Z(low + 24, y - 26), Z(low - 4, y - 26), y - 60, y + 20, "marble", 3, .7, 2)
        column(x, 230, low - 4, 23, y - 26, "marble", 58)
    # the second step: a band of red with frets, the mask of the god in its middle
    ya = y - 48
    block(x0 - 8, x1 + 8, Z(232, ya), Z(222, ya), ya - 8, y + 60, "marble", 2, .6, 1.4)
    block(x0 - 2, x1 + 2, Z(224, ya), Z(180, ya), ya + 4, y + 60, "red", 2, .5, .4, 12)
    for i in range(12):
        x = x0 + 26 + i * (x1 - x0 - 52) / 11
        if abs(x - c) > 72:
            fret(x - 17, x + 17, 186, 219, ya + 4, "bone" if i % 2 else "jade", x > c)
    feathers(c, 214, ya + 2, 118, .16, math.pi - .16, 15, wide=.9, up=.44)
    mask(c, 205, ya - 2, 96)
    cornice(x0 - 12, x1 + 12, 160, 26, 26, ya, "marble")
    yb = y - 26
    ashlar_wall(x0 + 14, x1 - 14, 64, 172, yb, 56, 140, "marble", 60)
    block(x0 + 18, x1 - 18, Z(168, yb), Z(68, yb), yb + 24, yb + 50, "dark", 1, 0, 0, 40)
    cornice(x0 + 4, x1 - 4, 40, 28, 22, yb, "marble", False)
    for i in range(9):                                               # the crest on the roof
        x = x0 + 46 + i * (x1 - x0 - 92) / 8
        block(x - 15, x + 15, Z(44, yb), Z(30, yb), yb - 8, yb + 26, "marble", 2.5, .6, 1.8)
        block(x - 8, x + 8, Z(32, yb), Z(20, yb), yb - 6, yb + 24, "marble", 2.5, .6, 1.8)
    a, b = x0 + 40, x1 - 40
    z0, z1 = Z(166, yb - 6), Z(80, yb - 6)
    block(a, b, z0, z1, yb - 6, yb + 10, "woad", 2, .3, .4)
    frame(a, b, z0, z1, [(-7, yb - 5), (-7, yb - 9), (-3, yb - 14), (1, yb - 14), (3, yb - 9), (3, yb + 10)], "gold")
    RECTS["title"] = [a + 10, 86, b - 10, 160]
    RECTS["saved"] = [c - R, top, c + R, low]
    block(x0 - 14, x1 + 14, Z(786, y - 34), Z(750, y - 34), y - 34, y + 60, "marble", 4, .9, 2.6)


def steps_(x, sy, y, wide, high, mat):
    """A pyramid in five steps with a stair and a small temple."""
    for i in range(5):
        w = wide * (1 - .165 * i) / 2
        block(x - w, x + w, Z(sy, y) + high * .16 * i, Z(sy, y) + high * .16 * (i + 1) - .5, y - 14 + 2 * i, y + 4, mat, 2, .5, 1.2, 6)
    w = wide * .10
    for i in range(16):
        block(x - w, x + w, Z(sy, y) + high * .05 * i, Z(sy, y) + high * .05 * (i + 1), y - 19 + i * .5, y + 2, mat, 1, .2, .6, 7)
    b = Z(sy, y) + high * .80
    block(x - wide * .15, x + wide * .15, b, b + high * .15, y - 9, y + 3, mat, 2, .4, 1)
    block(x - wide * .05, x + wide * .05, b, b + high * .10, y - 11, y - 6, "dark" if STATE["lit"] else mat, 1, 0, 0)
    block(x - wide * .18, x + wide * .18, b + high * .14, b + high * .20, y - 12, y + 3, "cloth" if STATE["lit"] else mat, 2, .4, 1)


def campaigns(x0, x1, sy0, sy1, y):
    """A boat with a roof of straw before a pyramid in the forest, in front a warrior in the hide of a jaguar."""
    import ship
    k = (sy1 - sy0) / 260
    c = (x0 + x1) / 2
    hills(x0, x1, sy0 + 178 * k, y, [84, 96, 70, 60, 50, 60, 84, 70, 60], "hill" if STATE["lit"] else "relief", 3)
    steps_(x1 - 84 * k, sy0 + 178 * k, y, 170 * k, 150 * k, "soil" if STATE["lit"] else "relief")
    s = ship.shape("amazon")
    carve(s, ship.LOOKS, (c - 42 * k, sy0 + 196 * k), 1.7 * k, y, 30, 46, 10, 6, sub=0)
    waves(x0 + 6, x1 - 6, sy0 + 198 * k, y - 6, 4, 21 * k)
    ground(x0, x1, sy1 - 12, y, 12, 24)
    a, b = figure("s4-mayan-pikeman3", "walk", .3)
    carve(a, b, (x1 - 88 * k, sy1 - 10), 4.0 * k, y, 34, 140, 8, 18, flip=True)


def free_play(x0, x1, sy0, sy1, y):
    """A store house goes up: one hammers, one brings planks."""
    k = (sy1 - sy0) / 260
    c = (x0 + x1) / 2
    hills(x0, x1, sy0 + 150 * k, y, [80, 100, 84, 60, 44, 40, 60, 78, 60], "hill" if STATE["lit"] else "relief", 3)
    tree(x0 + 64 * k, sy1 - 16 * k, y - 2, 190 * k)
    carve_house(house("mayan4", "store"), (c + 8 * k, sy1 - 14 * k), 1.45 * k, y, 30, 2, azimuth=52, elevation=16)
    ground(x0, x1, sy1 - 12, y, 12, 30)
    a, b = figure("s4-mayan-worker", "work", .10)
    carve(a, b, (x0 + 54 * k, sy1 - 10), 3.7 * k, y, 30, 34, 8, 18)
    a, b = figure("s4-mayan-burner", "walk_plank", .3)
    carve(a, b, (x1 - 54 * k, sy1 - 10), 3.7 * k, y, 32, 214, 8, 18)


def ranked(x0, x1, sy0, sy1, y):
    """Two warriors under a mask with feathers."""
    k = (sy1 - sy0) / 260
    c = (x0 + x1) / 2
    if STATE["lit"]:
        feathers(c, sy0 + 78 * k, y - 1, 62 * k, .2, math.pi - .2, 9)
    r = 25 * k
    z = Z(sy0 + 70 * k, y)
    ball((c, y - 6, z), (r, 10, r), "gold" if STATE["lit"] else "relief", 20)
    tube([(c + math.cos(a) * r * 1.35, y - 5, z + math.sin(a) * r * 1.35) for a in np.linspace(0, 6.2832, 25)], [2.6 * k] * 25, "jade" if STATE["lit"] else "relief", 8, 1)
    for i in range(12):
        a = i * math.pi / 6
        ball((c + math.cos(a) * r * 1.35, y - 8, z + math.sin(a) * r * 1.35), 3.6 * k, "gold" if STATE["lit"] else "relief", 7)
    ground(x0, x1, sy1 - 12, y, 12, 30)
    for m, name, t in ((-1, "s4-mayan-pikeman3", .34), (1, "s4-viking-pikeman3", .50)):
        moves = __import__("people").F[name]["moves"]
        a, b = figure(name, next(q for q in moves if not q.startswith("walk")), t)
        carve(a, b, (c + m * 86 * k, sy1 - 11), 4.5 * k, y, 38, 30 if m < 0 else 150, 8, 14)


def palm_leaves(x, sy, y, size, n=9, up=1.0):
    """Broad leaves of the forest, out of one point."""
    for i in range(n):
        a = math.pi * (i + .5) / n + rnd.uniform(-.12, .12)
        L = size * rnd.uniform(.75, 1.1)
        d = rnd.random() * 12
        pts = [(x + math.cos(a) * L * t, y - d - 9 * math.sin(t * 2.4), Z(sy, y) + math.sin(a) * L * t * up - L * .34 * t * t) for t in np.linspace(0, 1, 7)]
        w = [size * .11 * math.sin(math.pi * min(.97, .06 + t)) ** .8 + .5 for t in np.linspace(0, 1, 7)]
        tube(pts, [(q, 1.3) for q in w], "ivy", 8, 3, tint=(rnd.uniform(.8, 1.25),) * 3)
        tube([(p[0], p[1] - 1.6, p[2]) for p in pts], [1.0, .9, .9, .8, .7, .6, .4], "grass", 5, 3)


def green():
    """The forest comes back: broad leaves and creepers."""
    palm_leaves(40, 780, -96, 92, 8)
    ivy([(34, 770, -92), (52, 640, -94), (44, 520, -98), (60, 420, -96)], count=54, size=15, spread=24)
    yield
    ivy([(1900, 768, -60), (1880, 640, -62), (1872, 480, -60), (1880, 330, -64), (1850, 250, -78), (1790, 236, -84)], count=120, size=17, spread=42)
    palm_leaves(1880, 772, -74, 110, 9)
    palm_leaves(638, 772, -72, 74, 7)


PORTERS = ["s4-mayan-worker", "s4-mayan-burner", "s4-mayan-alchemist", "s4-mayan-worker", "s4-mayan-burner"]
R_.__dict__.update(column=column, cornice=cornice, PORTERS=PORTERS)

LIGHT = ((.64, .48, -.74), 4.1, (1, .92, .72), (.48, .62, .70), .42, (.86, .86, .54))
WALLS = {**R_.WALLS, "kept": "woad"}
REST = dict(chip=(8, 1.9, 5.2))
CREW = [("smith", "s4-mayan-worker", "work", 8, 6), ("stone", "s4-mayan-worker", "walk_stone", 14, 8), ("wood", "s4-mayan-burner", "walk_plank", 14, 8), ("back", "s4-mayan-alchemist", "walk", 150, 1), ("chief", "s4-mayan-pikeman3", "walk", 14, 1)]
