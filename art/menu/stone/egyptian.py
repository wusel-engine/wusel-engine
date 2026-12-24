# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The Egyptians: golden sandstone, painted papyrus columns, a gate between two sloping towers.

The ground plan is that of `roman.py` (every name lies at the same place); what is built on it is their own."""
import roman as R_
from roman import *


def materials():
    stone("marble", (176, 132, 78), (214, 172, 112), (238, 206, 150), scale=.014, vein=(150, 100, 54), much=.35, rough=.68, bump=.3, dirt=(80, 44, 18), dirty=.8, worn=.45, tooled=.25)
    stone("relief", (196, 160, 108), (226, 194, 142), (244, 220, 176), scale=.02, rough=.64, bump=.24, dirt=(78, 42, 18), dirty=1.0, worn=.5, reach=9)
    stone("travertine", (164, 120, 70), (204, 160, 102), (232, 196, 140), scale=.02, rough=.74, bump=.45, dirt=(66, 38, 16), dirty=.9, worn=.55, pits=.3, tooled=.8)
    stone("plate", (206, 186, 150), (230, 214, 182), (246, 236, 212), scale=.01, vein=(196, 160, 110), much=.4, rough=.45, bump=.12, dirt=(80, 48, 22), dirty=.7, worn=.35, reach=8)
    stone("porphyry", (92, 20, 12), (124, 28, 18), (150, 42, 26), scale=.02, rough=.32, bump=.08, dirt=(24, 8, 6), dirty=.7, worn=.25, polish=.3, spots=((214, 160, 130), .30, .16), reach=8)
    stone("tuff", (128, 88, 48), (166, 122, 74), (196, 154, 102), scale=.02, rough=.8, bump=.6, dirt=(54, 30, 12), dirty=.9, worn=.5, pits=.35, tooled=.9)
    plaster("green", (30, 112, 84), (50, 144, 108))
    plaster("ash", (150, 122, 86), (176, 148, 108))
    plaster("red", (158, 74, 30), (196, 104, 48))                    # the wall: ochre
    plaster("blue", (20, 62, 116), (36, 92, 150))                    # lapis
    plaster("deep", (22, 74, 96), (36, 100, 122))
    plaster("heaven", (64, 150, 176), (112, 186, 200))
    plaster("dark", (54, 32, 18), (74, 46, 28))
    plaster("carnelian", (164, 40, 20), (196, 60, 32))
    plaster("lapis", (24, 60, 128), (40, 88, 164))
    plaster("malachite", (22, 118, 92), (44, 150, 116))
    plaster("sand", (214, 172, 108), (236, 200, 142))
    gold("gold")
    gold("bronze", (196, 134, 62), .38, (44, 26, 10))
    wood("timber", (96, 58, 24), (160, 104, 50), (212, 156, 86))
    for n_, d_ in (("fresh", "x"), ("freshz", "z")):
        wood(n_, (176, 120, 58), (222, 168, 96), (248, 212, 144), d_)
    wood("timberz", (96, 58, 24), (160, 104, 50), (212, 156, 86), "z")
    plain("rope", (204, 168, 104), .8, .3, .5, .5)
    plain("iron", (150, 100, 52), .45, .3, .2, .3, .6)
    plain("ivy", (70, 122, 40), .5, .2, .12, .2, shine=.5, dirty=.5, soft=.1)
    plain("vine", (96, 116, 44), .7, .3, .3, .4)
    plain("grass", (122, 140, 48), .6, .25, .1, .2, dirty=.3)
    plain("scarlet", (188, 32, 18), .75, .16, .3, .25, dirty=.5)
    plain("linen", (236, 224, 194), .8, .12, .3, .25, dirty=.5)


def bands(x, y, z, r, colours, high=4.6):
    """Rings of paint around a column, upwards from z."""
    for i, c in enumerate(colours):
        a = z + i * high
        lathe(x, y, [(r - 1, a + .3), (r + 1.1, a + .8), (r + 1.4, a + high / 2), (r + 1.1, a + high - .8), (r - 1, a + high - .3)], c, 40)


def column(x, top, foot, r, y, stone_="marble", capital=46):
    """A bundle of papyrus stems, tied with painted bands, its umbel open."""
    z0, z1 = Z(foot, y), Z(top, y)
    w = r * 1.42
    lathe(x, y, [(w * .96, z0), (w, z0 + 2), (w, z0 + r * .42), (w * .93, z0 + r * .5), (r * .8, z0 + r * .5)], stone_, 48)
    shaft, head = z0 + r * .5, z1 - capital
    zs = np.linspace(shaft, head, 60)
    k = (zs - shaft) / (head - shaft)
    prof = [(r * (.80 + .22 * math.sin(math.pi * min(1, .16 + q * 1.5)) - .14 * q), z) for q, z in zip(k, zs)]
    lobes = lambda w_, z: 1 + .075 * (np.abs(np.cos(w_ * 4)) ** .8 - .6) * np.where((z > shaft + r * .5) & (z < head - r * 1.1), 1, 0)
    lathe(x, y, prof, stone_, 160, lobes)
    h = head - shaft
    at = lambda q: np.interp(q, k, [p[0] for p in prof])
    bands(x, y, head - 26, at(.95), ["carnelian", "sand", "lapis", "sand", "malachite"])
    if h > 150:
        bands(x, y, shaft + h * .36, at(.36), ["lapis", "sand", "carnelian"], 5.5)
        # leaves at its foot
        for i in range(9):
            a = 2 * math.pi * (i + .5) / 9 - math.pi / 2
            if math.sin(a) < .4:
                petal(x, y, a, shaft + 1, r * .86, h * .15, r * .26, "malachite")
    # the umbel: a bell that opens upwards, with petals in three colours
    q = r * .74
    bell = [(q + (r * 1.52 - q) * t ** 2.3, head + (capital * .80) * t) for t in np.linspace(0, 1, 14)]
    lathe(x, y, bell + [(r * 1.40, head + capital * .84), (.5, head + capital * .84)], stone_, 64)
    n = 15
    for i in range(n):
        a = 2 * math.pi * (i + .5) / n - math.pi / 2
        if math.sin(a) > .4:
            continue
        for c, share, wide, d in (("malachite", .97, .22, .8), ("sand", .80, .13, 1.5), ("carnelian" if i % 2 else "lapis", .62, .085, 2.1)):
            p, m = [], 9
            for j in range(m):
                t = j / (m - 1) * share
                rr = q + (r * 1.52 - q) * t ** 2.3 + d
                ww = rr * wide * math.sin(math.pi * min(.985, .30 + .70 * j / (m - 1))) ** .55
                for u in (-1, 0, 1):
                    p.append((x + math.cos(a) * rr - math.sin(a) * u * ww, y + math.sin(a) * rr + math.cos(a) * u * ww, head + 1 + capital * .80 * t))
            mesh("petal", p, grid_faces(m, 3, False), c)
    b = r * .92
    block(x - b, x + b, z1 - capital * .17, z1, y - b, y + b, stone_, 1.5, .2, .6)


def petal(x, y, a, z, r, h, wide, mat):
    p, m = [], 8
    for j in range(m):
        t = j / (m - 1)
        ww = wide * math.cos(t * math.pi / 2) ** .6
        for u in (-1, 0, 1):
            p.append((x + math.cos(a) * (r + 1.8 - .5 * u * u) - math.sin(a) * u * ww, y + math.sin(a) * (r + 1.8 - .5 * u * u) + math.cos(a) * u * ww, z + h * t))
    mesh("petal", p, grid_faces(m, 3, False), mat)


def cornice(x0, x1, sy, h, out, y, mat, dentil=True):
    """A hollow that leans over, with painted leaves in it, a round bar below. sy is its upper edge at the front."""
    yf = y - out
    z = Z(sy, yf)
    a, b = z - h * .26, z - h * .84
    curve = [(y - out * (.10 + .90 * t ** 2.1), b + (a - b) * t) for t in np.linspace(0, 1, 10)]
    moulding(x0, x1, [(y + 40, z), (yf, z), (yf, a)] + curve[::-1] + [(y + 40, b)], mat)
    r = h * .11
    tube([(x0 - 2, y - r * .6, b - r * .8), (x1 + 2, y - r * .6, b - r * .8)], [r, r], "carnelian" if dentil else mat, 10, 2)
    if not dentil:
        return
    n = int((x1 - x0) / 11)
    for i in range(n):
        x, w = x0 + (i + .5) * (x1 - x0) / n, (x1 - x0) / n * .36
        c = ("lapis", "sand", "carnelian", "sand", "malachite", "sand")[i % 6]
        p = []
        for j, (cy, cz) in enumerate(curve):
            t = j / (len(curve) - 1)
            ww = w * (1 if t < .8 else math.sqrt(max(0, 1 - ((t - .8) / .2) ** 2)) * .98 + .02)
            for u in (-1, 0, 1):
                p.append((x + u * ww, cy - 1.0 - .9 * (1 - u * u), cz))
        mesh("leaf", p, grid_faces(len(curve), 3, False), c)


def sun(x, sy, y, wide):
    """A sun with two wings in rows of feathers."""
    z, r = Z(sy, y), wide * .082
    for m in (-1, 1):
        for row, (share, c, w, long) in enumerate(((1.0, "lapis", 5.4, .30), (.74, "carnelian", 4.6, .22), (.46, "malachite", 4.0, .17))):
            n = int(20 * share)
            for i in range(n):
                t = (i + .6) / n * share
                a = (x + m * (r * .8 + t * (wide / 2 - r)), z + r * .55 - t * r * .5 - row * .5)
                d = (m * (.25 + .75 * t), -1.0 + .45 * t)
                k = wide * long * .28 * (1 - .35 * t) / math.hypot(*d)
                tube([(a[0], y - 3 - row * 1.6, a[1]), (a[0] + d[0] * k, y - 2.2 - row * 1.6, a[1] + d[1] * k)], [(w * .5, 1.3), (w * .62, 1.2)], c, 7, 3)
        tube([(x + m * r * .7, y - 6, z + r * .5), (x + m * wide * .28, y - 6, z + r * .55), (x + m * wide * .5, y - 5, z + r * .12)], [(4.2, 2.8), (3.6, 2.4), (1.6, 1.2)], "gold", 9, 6)
    ball((x, y - 5, z), (r, r * .42, r), "gold", 20)
    for m in (-1, 1):                                               # two snakes look out beside it
        tube([(x + m * r * .7, y - 8, z - r * .7), (x + m * r * 1.4, y - 9, z - r * .9), (x + m * r * 1.5, y - 10, z - r * .1), (x + m * r * 1.75, y - 12, z + r * .25)], [r * .13, r * .15, r * .2, r * .1], "gold", 8, 5)


def signs(x0, x1, sy0, sy1, y, mat, cols=2):
    """Pictures in columns, cut into the wall: birds, eyes, water, suns; no word of any language."""
    w = (x1 - x0) / cols
    rows = int((sy1 - sy0) / (w * .98))
    h = (sy1 - sy0) / rows
    for i in range(cols):
        for j in range(rows):
            c = (x0 + w * (i + .5), y - .6, Z(sy0 + h * (j + .5), y))
            s = min(w, h) * .36
            P = lambda a, b: (c[0] + a * s, c[1], c[2] + b * s)
            t = lambda pts, r=.13, q=4: tube([P(*p) for p in pts], [(s * r, 1.2)] * len(pts), mat, 6, q)
            k = (i * 5 + j * 3 + int(x0)) % 8
            if k == 0:      # water
                for v in (-.5, 0, .5):
                    t([(-.9 + .3 * n, v + (.16 if n % 2 else -.16)) for n in range(7)], .10, 2)
            elif k == 1:    # a sun
                t([(math.cos(a) * .7, math.sin(a) * .7) for a in np.linspace(0, 6.28, 14)], .13, 2)
                ball(P(0, 0), (s * .2, 1.4, s * .2), mat, 7)
            elif k == 2:    # a bird
                t([(-.9, -.35), (-.2, -.2), (.35, .25), (.5, .75)], .24)
                t([(.45, .75), (.85, .66)], .13, 2)
                t([(.0, -.2), (.05, -.9), (.4, -.9)], .08, 2)
            elif k == 3:    # an eye
                t([(-.9, 0), (-.2, .5), (.55, .35), (.95, 0), (.3, -.35), (-.4, -.3), (-.9, 0)], .11)
                ball(P(.05, .05), (s * .24, 1.4, s * .24), mat, 7)
            elif k == 4:    # a reed
                t([(-.1, -.9), (0, .1), (.1, .9)], .10)
                t([(.1, .9), (.42, .4), (.05, -.1)], .13)
            elif k == 5:    # bread and a bar
                t([(-.8, .1), (-.5, .7), (0, .85), (.5, .7), (.8, .1), (-.8, .1)], .12, 3)
                t([(-.8, -.5), (.8, -.5)], .16, 1)
            elif k == 6:    # a snake
                t([(-.95, -.4), (-.4, .1), (.1, -.35), (.55, .05), (.6, .65), (.95, .6)], .12)
            else:           # a house
                t([(-.75, -.75), (-.75, .7), (.75, .7), (.75, -.75), (.25, -.75), (.25, .05)], .12, 1)


def lean(old, c, foot, high, share):
    """The outer edges of new things come nearer to the middle, the higher they are."""
    for o in set(bpy.data.objects) - old:
        v = np.zeros(len(o.data.vertices) * 3)
        o.data.vertices.foreach_get("co", v)
        v = v.reshape(-1, 3)
        t = np.clip((v[:, 2] - foot) / high, 0, 1.2)
        far = np.clip((np.abs(v[:, 0] - c) - 190) / 90, 0, 1)
        v[:, 0] = c + (v[:, 0] - c) * (1 - share * t * far)
        o.data.vertices.foreach_set("co", v.ravel())


def gate(x0, x1):
    """Two towers that lean inwards, between them a doorway with a sun above; the name on the beam."""
    c = (x0 + x1) / 2
    y = -44
    R, top, low = 176, 262, 636
    old = set(bpy.data.objects)
    for a, b in ((x0 - 6, c - R), (c + R, x1 + 6)):
        ashlar_wall(a, b, 236, low + 8, y, 50, 120, "marble", 74)
        mesh("back", [(a + 6, y + 30, Z(low, y)), (b - 2, y + 30, Z(low, y)), (b - 2, y + 30, Z(236, y)), (a + 6, y + 30, Z(236, y))], [(0, 1, 2, 3)], "dark", False)
    lean(old, c, Z(low, y), Z(40, y) - Z(low, y), .05)
    # the posts and the beam of the door
    for m in (-1, 1):
        x = c + m * (R + 9)
        block(x - 11, x + 11, Z(low + 4, y - 10), Z(top - 14, y - 10), y - 12, y + 40, "sand", 2, .3, .8)
        signs(x - 9, x + 9, top + 14, low - 8, y - 12, "carnelian", 1)
    block(c - R - 20, c + R + 20, Z(top, y - 14), Z(top - 34, y - 14), y - 16, y + 40, "marble", 2, .4, 1)
    old = set(bpy.data.objects)
    for x in (x0 + 34, x1 - 34):
        block(x - 40, x + 40, Z(low + 24, y - 26), Z(low - 4, y - 26), y - 60, y + 20, "marble", 3, .5, 1.5)
        column(x, 226, low - 4, 23, y - 26, "marble", 58)
    # the beam that lies on the columns, with the sun
    ya = y - 48
    block(x0 - 4, x1 + 4, Z(226, ya), Z(186, ya), ya, y + 60, "marble", 2, .5, 1.2)
    sun(c, 208, ya - 1, 330)
    for m in (-1, 1):
        signs(c + m * 222 - 44, c + m * 222 + 44, 192, 222, ya, "lapis", 3)
    cornice(x0 - 12, x1 + 12, 158, 30, 26, ya, "marble")
    yb = y - 26
    lean_ = set(bpy.data.objects)
    ashlar_wall(x0 + 6, x1 - 6, 60, 166, yb, 54, 150, "marble", 60)
    lean(lean_, c, Z(172, yb), Z(40, yb) - Z(172, yb), .03)
    cornice(x0 - 2, x1 + 2, 24, 42, 26, yb, "marble")
    a, b = x0 + 40, x1 - 40
    z0, z1 = Z(166, yb - 6), Z(80, yb - 6)
    block(a, b, z0, z1, yb - 6, yb + 10, "blue", 2, .3, .4)
    frame(a, b, z0, z1, [(-7, yb - 5), (-7, yb - 9), (-3, yb - 14), (1, yb - 14), (3, yb - 9), (3, yb + 10)], "gold")
    RECTS["title"] = [a + 10, 86, b - 10, 160]
    RECTS["saved"] = [c - R, top, c + R, low]
    block(x0 - 14, x1 + 14, Z(786, y - 34), Z(750, y - 34), y - 34, y + 60, "marble", 4, .7, 2)


def pyramid(x, sy, y, wide, high, mat, unfinished=0.0):
    """In courses; the last stones are missing."""
    n = 9
    h = high / n
    for i in range(n):
        w = wide * (1 - i / n)
        k = max(1, int(w / (wide / 9)))
        for j in range(k):
            if unfinished and i / n > unfinished and j / k > (1 - i / n) * 1.3 - .12:
                continue
            a = x - w / 2 + w * j / k
            d = 11 * (1 - i / n) + 2
            block(a + .4, a + w / k - .4, Z(sy, y) + i * h + .3, Z(sy, y) + (i + 1) * h - .3, y - d, y + 4, mat, 2, .5, 1.2, 6, vary=.12)


def palm(x, sy, y, high, bend=.12):
    rel = "relief"
    lit = STATE["lit"]
    z = Z(sy, y)
    p = [(x + bend * high * t * t, y - 6, z + high * t) for t in np.linspace(0, 1, 9)]
    tube(p, [high * .035 * (1.25 - .5 * i / 8) for i in range(9)], "bark" if lit else rel, 9, 2)
    for i in range(3, 26):
        t = i / 26
        ball((x + bend * high * t * t, y - 6, z + high * t), (high * .045 * (1.2 - .5 * t), high * .03, 1.6), "bark" if lit else rel, 6)
    cx, cz = p[-1][0], p[-1][2]
    for i, a in enumerate((-.45, -.1, .35, .9, 1.35, 1.75, 2.25, 2.8, 3.2, 3.55)):
        L = high * .42
        pts = [(cx + math.cos(a) * L * t, y - 8 - 3 * math.sin(t * 3) - (i % 3), cz + math.sin(a) * L * t * .75 - L * .55 * t * t) for t in np.linspace(0, 1, 8)]
        tube(pts, [high * .012 * (1.2 - t) + .4 for t in np.linspace(0, 1, 8)], "leafy" if lit else rel, 6, 1)
        pl = []
        for t in np.linspace(.12, 1, 11):
            q = np.array([np.interp(t, np.linspace(0, 1, 8), [e[d] for e in pts]) for d in range(3)])
            for m in (-1, 1):
                pl.append((tuple(q), (0, -1, .3), (math.cos(a) * .7 + m * math.sin(a) * .5, 0, -.9), high * .075 * (1.15 - .5 * t), (1, 1, 1)))
        leaves(pl, "leafy" if lit else rel, "laurel")


def campaigns(x0, x1, sy0, sy1, y):
    """A ship of the river with its bearer of the standard; pyramids at the shore."""
    import ship
    k = (sy1 - sy0) / 260
    c = (x0 + x1) / 2
    hills(x0, x1, sy0 + 176 * k, y, [26, 30, 44, 38, 30, 34, 48, 40, 30], "hill2" if STATE["lit"] else "relief", 3)
    pyramid(x1 - 74 * k, sy0 + 178 * k, y, 150 * k, 112 * k, "soil" if STATE["lit"] else "relief")
    s = ship.shape("egyptian")
    carve(s, ship.LOOKS, (c - 40 * k, sy0 + 196 * k), 1.72 * k, y, 30, 46, 10, 6, sub=0)
    waves(x0 + 6, x1 - 6, sy0 + 198 * k, y - 6, 4, 21 * k)
    ground(x0, x1, sy1 - 12, y, 12, 24)
    a, b = figure("s3-egyptian-special3", "walk", .3)
    carve(a, b, (x1 - 88 * k, sy1 - 10), 4.4 * k, y, 34, 140, 8, 18, flip=True)


def free_play(x0, x1, sy0, sy1, y):
    """A pyramid grows: one cuts a stone, one brings the next."""
    k = (sy1 - sy0) / 260
    c = (x0 + x1) / 2
    hills(x0, x1, sy0 + 178 * k, y, [30, 44, 36, 26, 30, 38, 52, 40, 28], "hill" if STATE["lit"] else "relief", 3)
    palm(x0 + 50 * k, sy1 - 40 * k, y, 156 * k, .10)
    pyramid(c + 16 * k, sy1 - 16 * k, y, 250 * k, 196 * k, "soil" if STATE["lit"] else "relief", .42)
    ground(x0, x1, sy1 - 12, y, 12, 30)
    a, b = figure("s3-egyptian-vehiclemaker", "work", .10)
    carve(a, b, (x0 + 60 * k, sy1 - 10), 3.7 * k, y, 30, 34, 8, 18)
    a, b = figure("s3-egyptian-vehiclemaker", "walk_stone", .3)
    carve(a, b, (x1 - 60 * k, sy1 - 10), 3.7 * k, y, 32, 214, 8, 18)


def ranked(x0, x1, sy0, sy1, y):
    """Two leaders with drawn swords under the sun."""
    k = (sy1 - sy0) / 260
    c = (x0 + x1) / 2
    r = 30 * k
    ball((c, y - 6, Z(sy0 + 56 * k, y)), (r, 9, r), "gold" if STATE["lit"] else "relief", 20)
    for i in range(11):
        a = math.pi * (i + .5) / 11 + math.pi
        p = (c + math.cos(a) * r * 1.2, y - 4, Z(sy0 + 56 * k, y) + math.sin(a) * r * 1.2)
        q = (c + math.cos(a) * r * 2.1, y - 3, Z(sy0 + 56 * k, y) + math.sin(a) * r * 2.1)
        tube([p, q], [(2.4 * k, 1.6), (4.6 * k, 1.8)], "gold" if STATE["lit"] else "relief", 7, 1)
    ground(x0, x1, sy1 - 12, y, 12, 30)
    for m, name, t in ((-1, "s3-egyptian-leader", .34), (1, "s3-asian-leader", .50)):
        moves = __import__("people").F[name]["moves"]
        a, b = figure(name, next(q for q in moves if not q.startswith("walk")), t)
        carve(a, b, (c + m * 82 * k, sy1 - 11), 5.0 * k, y, 38, 30 if m < 0 else 150, 8, 14)


def papyrus(x, sy, y, high, n=7):
    """A clump of reeds with open umbels."""
    for i in range(n):
        a, h = rnd.uniform(-.34, .34), high * rnd.uniform(.55, 1.0)
        d = y - rnd.random() * 14
        z = Z(sy, y)
        p = [(x + rnd.uniform(-8, 8) + math.sin(a) * h * t ** 1.5, d, z + math.cos(a) * h * t) for t in np.linspace(0, 1, 6)]
        p = [(p[0][0] + math.sin(a) * h * t ** 1.5, q[1], q[2]) for t, q in zip(np.linspace(0, 1, 6), p)]
        tube(p, [1.9, 1.8, 1.6, 1.4, 1.3, 1.2], "vine", 6, 2)
        top = p[-1]
        pl = []
        for j in range(26):
            b = rnd.uniform(-.2, math.pi + .2)
            s = high * rnd.uniform(.10, .15)
            tip = (top[0] + math.cos(b) * s, top[1] - 4 * rnd.random(), top[2] + math.sin(b) * s * .8)
            tube([top, tip], [.7, .5], "ivy", 4, 1)
            if j % 2:
                pl.append((tip, (0, -1, .4), (math.cos(b), 0, math.sin(b)), 5.5, (1.1, 1.05, .9)))
        leaves(pl, "ivy", "laurel")


def green():
    """Papyrus beside the gate and at the end of the hall."""
    papyrus(46, 786, -96, 150, 7)
    papyrus(66, 786, -98, 96, 5)
    yield
    papyrus(1888, 768, -70, 190, 8)
    papyrus(1866, 768, -72, 120, 6)
    papyrus(640, 768, -70, 130, 6)


PORTERS = ["s3-egyptian-vehiclemaker", "s3-egyptian-burner", "s3-egyptian-servant", "s3-egyptian-gardener", "s3-egyptian-ammoman", "s3-egyptian-grower", "s3-egyptian-hunter"]
# hall, room and stones are built as in `roman.py`, with these parts
R_.__dict__.update(column=column, cornice=cornice, PORTERS=PORTERS)

LIGHT = ((.62, .46, -.78), 4.4, (1, .90, .70), (.50, .60, .84), .42, (1.0, .80, .52))
WALLS = dict(R_.WALLS)
REST = dict(chip=(5, 1.4, 4.0))
CREW = [("smith", "s3-egyptian-vehiclemaker", "work", 8, 6), ("stone", "s3-egyptian-vehiclemaker", "walk_stone", 14, 8), ("wood", "s3-egyptian-burner", "walk_log", 14, 8), ("back", "s3-egyptian-servant", "walk", 150, 1), ("chief", "s3-egyptian-leader", "walk", 14, 1)]
