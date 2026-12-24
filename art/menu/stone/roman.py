# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The Romans: marble, gold and Pompeian red. A city gate, a wall with three reliefs, courses of travertine."""
from mason import *


def materials():
    stone("marble", (164, 152, 134), (206, 196, 176), (234, 226, 210), vein=(120, 116, 116), much=.45, rough=.42, bump=.18, dirt=(70, 48, 26), dirty=.75, worn=.3)
    stone("relief", (186, 172, 146), (218, 206, 182), (240, 231, 212), scale=.02, rough=.6, bump=.22, dirt=(64, 38, 18), dirty=1.0, worn=.5, reach=9)
    stone("travertine", (152, 134, 106), (192, 174, 142), (222, 208, 180), scale=.022, rough=.7, bump=.4, dirt=(48, 34, 18), dirty=.95, moss=.8, worn=.5, pits=.55, tooled=.8)
    stone("plate", (196, 184, 162), (222, 212, 192), (240, 233, 218), scale=.01, vein=(170, 156, 134), much=.3, rough=.5, bump=.12, dirt=(70, 48, 26), dirty=.8, worn=.35, reach=8)
    stone("porphyry", (74, 14, 22), (98, 20, 28), (122, 30, 36), scale=.02, rough=.28, bump=.06, dirt=(20, 6, 6), dirty=.7, worn=.25, polish=.35, spots=((206, 150, 140), .34, .20), reach=8)
    stone("tuff", (96, 84, 66), (134, 118, 92), (168, 152, 122), scale=.02, rough=.8, bump=.6, dirt=(34, 26, 14), dirty=.95, moss=1.0, worn=.45, pits=.4, tooled=.9)
    plaster("green", (30, 104, 66), (48, 134, 84))
    plaster("ash", (108, 98, 86), (134, 122, 106))
    plaster("red", (140, 26, 16), (176, 44, 26))
    plaster("blue", (26, 58, 110), (44, 86, 140))
    plaster("deep", (34, 62, 92), (54, 84, 112))
    plaster("heaven", (70, 132, 176), (120, 174, 200))
    plaster("dark", (40, 30, 26), (58, 44, 36))
    gold("gold")
    gold("bronze", (190, 128, 62), .38, (40, 24, 10))
    wood("timber", (84, 46, 16), (150, 92, 38), (206, 146, 74))
    for n_, d_ in (("fresh", "x"), ("freshz", "z")):
        wood(n_, (170, 112, 50), (218, 160, 86), (246, 204, 134), d_)
    wood("timberz", (84, 46, 16), (150, 92, 38), (206, 146, 74), "z")
    plain("rope", (196, 156, 92), .8, .3, .5, .5)
    plain("iron", (90, 92, 98), .45, .3, .2, .3, .6)
    plain("ivy", (62, 108, 26), .5, .2, .12, .2, shine=.5, dirty=.5, soft=.1)
    plain("vine", (92, 62, 34), .8, .3, .3, .5)
    plain("grass", (92, 138, 34), .6, .2, .1, .2, dirty=.3)
    plain("scarlet", (178, 20, 16), .75, .16, .3, .25, dirty=.5)
    plain("linen", (226, 212, 178), .8, .12, .3, .25, dirty=.5)


def column(x, top, foot, r, y, stone_="marble", capital=46):
    z0, z1 = Z(foot, y), Z(top, y)
    w = r * 1.5
    block(x - w, x + w, z0, z0 + r * .5, y - w, y + w, stone_, 2, .3, 1.2)
    b = z0 + r * .5
    t = lambda z, R, h: [(R + h * math.sin(a), z + h - h * math.cos(a)) for a in np.linspace(0, math.pi, 9)]
    lathe(x, y, t(b, r * 1.12, r * .22) + t(b + r * .5, r * 1.02, r * .15), stone_, 48)
    shaft = b + r * .82
    head = z1 - capital
    zs = np.linspace(shaft, head, 60)
    k = (zs - shaft) / (head - shaft)
    prof = [(r * (1 - .13 * q ** 1.6) * (1 + .10 * math.exp(-q * 60) + .06 * math.exp(-(1 - q) * 70)), z) for q, z in zip(k, zs)]
    flutes = lambda w_, z: 1 - .085 * np.clip(np.abs(np.sin(w_ * 10)) ** .7, .18, 1) * np.where((z > shaft + r * .3) & (z < head - r * .25), 1, .3)
    lathe(x, y, prof, stone_, 240, flutes)
    # the capital: a bell in two rows of leaves, volutes, a hollow plate on top
    q = r * .87
    lathe(x, y, [(q * 1.12, head - 2), (q * 1.12, head + 2), (q * .92, head + 3), (q * .95, head + capital * .5), (q * 1.25, head + capital * .84)], "gold", 40)
    for row, (n, h, out, turn_) in enumerate(((9, .46, .42, 0), (9, .74, .52, .5))):
        for i in range(n):
            a = 2 * math.pi * (i + turn_) / n - math.pi / 2
            if math.sin(a) > .5:
                continue
            acanthus(x, y, a, head + 2, q * .98, capital * h, q * out, q * .44)
    for i in range(4):
        a = math.pi / 4 + i * math.pi / 2
        if math.sin(a) > 0:
            continue
        c, s = math.cos(a), math.sin(a)
        pts = []
        for j in range(16):
            u = j / 15 * 2.6 * math.pi
            R = q * .30 * (1 - j / 19)
            d = q * 1.42 + R * math.sin(u)
            pts.append((x + c * d, y + s * d, head + capital * .72 + R * math.cos(u)))
        tube(pts, [q * .11] * 16, "gold", 7, 2)
    w = q * 1.5
    block(x - w, x + w, z1 - capital * .17, z1, y - w, y + w, "gold", 2, .2, 0)


def acanthus(x, y, a, z, r, h, out, wide):
    n, m = 13, 9
    p = []
    for i in range(n):
        v = i / (n - 1)
        rad = r + 1.5 + out * v ** 3.2 + .8
        zz = z + h * (v if v < .82 else .82 + .18 * math.sin((v - .82) / .18 * math.pi) * .55)
        w = wide * (math.sin(math.pi * min(1, .22 + v * .72)) ** .6) * (.80 + .20 * abs(math.sin(v * 4.5 * math.pi)))
        for j in range(m):
            u = j / (m - 1) * 2 - 1
            d = rad + 1.6 * (1 - u * u) - .8 * abs(math.sin(u * 2.5 * math.pi))
            p.append((x + math.cos(a) * d - math.sin(a) * u * w, y + math.sin(a) * d + math.cos(a) * u * w, zz - 1.5 * u * u))
    mesh("leaf", p, grid_faces(n, m, False), "gold")


def cornice(x0, x1, sy, h, out, y, mat, dentil=True):
    """Hangs over by `out`; sy is its upper edge at the front."""
    yf = y - out
    z = Z(sy, yf)
    prof = [(y + 40, z), (yf, z), (yf, z - h * .16)] + quarter(yf + 2, z - h * .18, y - out * .45, z - h * .46, True) + [(y - out * .45, z - h * .60), (y - out * .30, z - h * .60)] + quarter(y - out * .30, z - h * .62, y, z - h, False) + [(y + 40, z - h)]
    moulding(x0, x1, prof, mat)
    if dentil:
        n = int((x1 - x0) / 13)
        for i in range(n):
            a = x0 + (i + .25) * (x1 - x0) / n
            block(a, a + 6.5, z - h * .78, z - h * .58, y - out * .52, y - out * .1, mat, 1, .1, .5, 7, off=(5, 5, 5))


def wreath(x, sy, y, r, mat="gold", ribbon=None):
    pl = []
    for m in (-1, 1):
        for i in range(17):
            a = -math.pi / 2 + m * (.12 + i / 16 * 2.75)
            c, s = math.cos(a), math.sin(a)
            for k, q in ((-1, .86), (0, 1), (1, 1.14)):
                at = (x + c * r * q, y - 5 - 3 * (k == 0), Z(sy, y) + s * r * q)
                up = Vector((-s * m, 0, c * m)) + Vector((c, 0, s)) * k * .7
                pl.append((at, (rnd.uniform(-.3, .3), -1, .25), up, r * .42, (1, 1, 1)))
    leaves(pl, mat, "laurel")
    if ribbon:
        for m in (-1, 1):
            tube([(x, y - 9, Z(sy, y) - r), (x + m * r * .4, y - 8, Z(sy, y) - r * 1.35), (x + m * r * .75, y - 5, Z(sy, y) - r * 1.2)], [(3, 1), (5, 1), (6, 1)], ribbon, 8, 5, side=np.array((0, 1, 0)))


def tablet(name, x0, x1, sy0, sy1, y, deep=16, ears=True, lit=None, rim=7, metal=None):
    """A name plate with the two swallow tails of Roman tablets."""
    lit = STATE["lit"] if lit is None else lit
    z0, z1 = Z(sy1, y), Z(sy0, y)
    m = (z0 + z1) / 2
    block(x0, x1, z0, z1, y, y + deep, "porphyry" if lit else "plate", 3, .15, .8)
    prof = [(-rim, y + 1), (-rim, y - 2), (-rim * .55, y - 6), (-rim * .1, y - 6), (rim * .1, y - 2), (rim * .1, y + deep)]
    frame(x0, x1, z0, z1, prof, metal or ("gold" if lit else "bronze"))
    if ears:
        for k, x in ((-1, x0), (1, x1)):
            h = (z1 - z0)
            pts = [(x + k * 1, m - h * .10), (x + k * 24, m - h * .30), (x + k * 24, m + h * .30), (x + k * 1, m + h * .10)]
            v = [(a, y + 2, b) for a, b in pts] + [(a, y + deep, b) for a, b in pts]
            mesh("ear", v, [(0, 1, 2, 3)[::k], (4, 5, 1, 0)[::k], (6, 7, 3, 2)[::k], (5, 6, 2, 1)[::k]], "gold" if lit else "bronze", False)
            ball((x + k * 15, y + 1, m), (3.4, 3, 3.4), "gold" if lit else "bronze", 8)
    RECTS[name] = [x0 + rim, screen(0, y, z1)[1] + rim, x1 - rim, screen(0, y, z0)[1] - rim]


def slab(x0, x1, sy0, sy1, y, ground=None):
    """The bed of a relief in its frame of marble; its face lies 8 behind the frame."""
    z0, z1 = Z(sy1, y), Z(sy0, y)
    block(x0 - 2, x1 + 2, z0 - 2, z1 + 2, y, y + 14, ground or ("heaven" if STATE["lit"] else "deep"), 1, .5, 0, 9)
    prof = [(-1, y + 1), (-1, y - 6)] + [(-1 + 4 * t, y - 6 - 5 * math.sin(math.pi * t)) for t in np.linspace(0, 1, 6)] + [(5, y - 12), (13, y - 12)] + [(13 + 3 * math.sin(a), y - 12 + 8 * (1 - math.cos(a))) for a in np.linspace(0, math.pi / 2, 5)] + [(16, y + 10)]
    frame(x0, x1, z0, z1, prof, "gold" if STATE["lit"] else "marble", rough=.3 if not STATE["lit"] else .1)
    # a string of beads in gold between slab and frame
    n = int((x1 - x0) / 11), int((z1 - z0) / 11)
    for i in range(n[0] + 1):
        for z in (z0, z1):
            ball((x0 + (x1 - x0) * i / n[0], y - 8, z), 2.7, "gold" if STATE["lit"] else "marble", 6)
    for i in range(1, n[1]):
        for x in (x0, x1):
            ball((x, y - 8, z0 + (z1 - z0) * i / n[1]), 2.7, "gold" if STATE["lit"] else "marble", 6)


def waves(x0, x1, sy, y, rows=3, size=16):
    for r_ in range(rows):
        s = sy + r_ * size * .72
        n = int((x1 - x0) / (size * 2.1))
        for i in range(n + 1):
            x = x0 + (i + .5 * (r_ % 2)) * (x1 - x0) / n
            pts = []
            for j in range(12):
                u = j / 11
                a = u * 4.4 - .6
                R = size * (.62 - .42 * u)
                pts.append((min(x1 + 2, max(x0 - 2, x + R * math.sin(a) + size * .5 * u)), y - 3 - 3 * r_, Z(s, y) + R * math.cos(a) * .8))
            tube(pts, [size * .17] * 12, "wave" if STATE["lit"] else "relief", 7, 2)


def hills(x0, x1, sy, y, heights, mat, d=4):
    """A flat range of mountains with ridges."""
    n = 60
    xs = np.linspace(x0, x1, n)
    top = np.interp(xs, np.linspace(x0, x1, len(heights)), heights) + (noise(np.stack([xs / 14, xs * 0, xs * 0], 1), 3) - .5) * 14
    rows = []
    for k in np.linspace(0, 1, 14):
        h = top * k
        fold = np.abs(((xs * .06 + k * 1.3 + 3 * noise(np.stack([xs / 40, xs * 0 + k * 2, xs * 0], 1), 5)) % 1) - .5) * 2
        rows.append(np.stack([xs, y - d * (1 - .6 * k) - fold * 4 * (1 - k * .5), Z(sy, y) + h], 1))
    rows.append(rows[-1] + (0, 14, 0))
    mesh("hills", np.concatenate(rows), grid_faces(15, n, False), mat)


def tree(x, sy, y, size, mats=("leafy", "bark"), kind="round"):
    z = Z(sy, y)
    rel = not STATE["lit"]
    tube([(x, y - 5, z), (x + size * .03, y - 6, z + size * .3), (x - size * .02, y - 6, z + size * .62)], [size * .06, size * .045, size * .03], "relief" if rel else mats[1], 8)
    pl = []
    for i in range(int(120)):
        a, r_ = rnd.uniform(0, 6.28), math.sqrt(rnd.random())
        if kind == "pine":
            t = rnd.random()
            cx, cz, d = (rnd.uniform(-1, 1)) * (1 - t) * size * .32, size * (.22 + .80 * t), 6 + 5 * (1 - t)
        else:
            cx, cz, d = math.cos(a) * r_ * size * .36, size * (.74 + .32 * math.sin(a) * r_), 5 + 9 * (1 - r_)
        g = rnd.uniform(.7, 1.2)
        pl.append(((x + cx, y - d, z + cz), (cx / size * 1.5, -1, .5), (rnd.uniform(-.7, .7), 0, -1 if kind == "pine" else rnd.uniform(-1, .6)), size * .12, (g, g, g)))
    leaves(pl, "relief" if rel else mats[0], "laurel")


def relief_paints():
    if not STATE["lit"]:
        return
    paint("wave", (40, 128, 160), STATE["stone"], .05, .5, 1.1)
    paint("hill", (112, 122, 70), STATE["stone"], .1)
    paint("hill2", (150, 150, 160), STATE["stone"], .1)
    paint("soil", (164, 118, 58), STATE["stone"], .1)
    paint("leafy", (66, 122, 40), STATE["stone"], 0, bright=1.2)
    paint("bark", (120, 70, 34), STATE["stone"], 0)
    paint("cloth", (190, 24, 18), STATE["stone"], .05)


def ground(x0, x1, sy, y, high=14, d=16):
    """The strip of earth on which the people of a relief stand."""
    block(x0 + 1, x1 - 1, Z(sy + high, y), Z(sy, y), y - d, y + 4, "soil" if STATE["lit"] else "relief", 4, 1.2, 1.5, 7)


def campaigns(x0, x1, sy0, sy1, y):
    """A warship under full sail before a foreign coast, in front the bearer of the standard."""
    import ship
    k = (sy1 - sy0) / 260
    c = (x0 + x1) / 2
    hills(x0, x1, sy0 + 176 * k, y, [20, 40, 74, 58, 34, 62, 112, 140, 104], "hill2" if STATE["lit"] else "relief", 3)
    s = ship.shape("roman")
    carve(s, ship.LOOKS, (c - 36 * k, sy0 + 196 * k), 1.78 * k, y, 30, 46, 10, 4, sub=0)
    waves(x0 + 6, x1 - 6, sy0 + 198 * k, y - 6, 4, 21 * k)
    ground(x0, x1, sy1 - 12, y, 12, 24)
    a, b = figure("s3-roman-special3", "walk", .3)
    carve(a, b, (x1 - 88 * k, sy1 - 10), 4.4 * k, y, 34, 140, 8, 16, flip=True)


def free_play(x0, x1, sy0, sy1, y):
    """A house goes up: one hammers, one brings planks."""
    k = (sy1 - sy0) / 260
    c = (x0 + x1) / 2
    hills(x0, x1, sy0 + 150 * k, y, [70, 100, 84, 52, 30, 26, 44, 60, 50], "hill" if STATE["lit"] else "relief", 3)
    tree(x0 + 68 * k, sy1 - 16 * k, y - 2, 182 * k)
    carve_house(house("roman4", "cottage"), (c + 4 * k, sy1 - 14 * k), 1.95 * k, y, 30, 2, azimuth=62, elevation=13)
    ground(x0, x1, sy1 - 12, y, 12, 30)
    a, b = figure("s3-roman-vehiclemaker", "work", .10)
    carve(a, b, (x0 + 54 * k, sy1 - 10), 3.7 * k, y, 30, 34, 8, 18)
    a, b = figure("s4-roman-burner", "walk_plank", .3)
    carve(a, b, (x1 - 54 * k, sy1 - 10), 3.7 * k, y, 32, 214, 8, 18)


def ranked(x0, x1, sy0, sy1, y):
    """Two leaders with drawn swords under a wreath."""
    k = (sy1 - sy0) / 260
    c = (x0 + x1) / 2
    wreath(c, sy0 + 62 * k, y - 2, 36 * k, "gold" if STATE["lit"] else "relief", "cloth" if STATE["lit"] else "relief")
    ground(x0, x1, sy1 - 12, y, 12, 30)
    for m, name, t in ((-1, "s3-roman-leader", .34), (1, "s3-egyptian-leader", .50)):
        moves = __import__("people").F[name]["moves"]
        a, b = figure(name, next(q for q in moves if not q.startswith("walk")), t)
        carve(a, b, (c + m * 82 * k, sy1 - 11), 5.0 * k, y, 38, 30 if m < 0 else 150, 8, 14)


def frieze(x0, x1, sy, h, y, t=None):
    """Carriers bring goods from flag to flag. t: seconds since the start, for the film."""
    if t is None or t == 0:
        block(x0, x1, Z(sy + h, y), Z(sy, y), y, y + 20, "blue", 1, .3, 0, 12)
    who = ["s3-roman-vehiclemaker", "s4-roman-burner", "s3-roman-servant", "s3-roman-gardener", "s3-roman-ammoman", "s3-roman-grower", "s4-roman-alchemist", "s3-roman-hunter"]
    import people
    n = int((x1 - x0) / 47)
    size = (h - 9) / 41
    lost = 0 if t is None else 3
    for i in range(-lost, n):
        x = x0 + (i + .5) * (x1 - x0) / n
        if i % 7 == 3:  # a flag
            if t is None or t == 0:
                z = Z(sy + h - 2, y)
                tube([(x, y - 5, z), (x, y - 5, z + h - 8)], [1.5, 1.3], "relief", 6)
                fl = [(x + 1 + u * 20, y - 5 - 2.5 * math.sin(u * 5), z + h - 9 - v * 15 - 3 * u) for u in np.linspace(0, 1, 9) for v in (0, 1)]
                mesh("flag", fl, [(2 * j, 2 * j + 1, 2 * j + 3, 2 * j + 2) for j in range(8)], "scarlet")
            continue
        name = who[(i * 5 + i // 7) % len(who)]
        mv = [m for m in people.F[name]["moves"] if m.startswith("walk")]
        x += (t or 0) * 20
        if x > x1 - 10 or x < x0 + 6:
            continue
        a, b = figure(name, mv[(i * 3 + 1) % len(mv)], ((i * .37 + (t or 0)) % 1) * .999 + .001)
        o = carve(a, b, (x, sy + h - 3), size, y, 9, 28, 8, 0, sub=0)
        o.name = "carrier"


def film(path, x0, x1, seconds=5, fps=10, samples=8):
    """Only the band of the frieze, frame by frame."""
    keep = ("block", "moulding", "lathe", "leaf", "ball", "tube", "leaves", "flag", "carrier")
    for o in list(bpy.data.objects):  # what lies far from the band only costs time
        if o.type == "MESH":
            zs = [(o.matrix_world @ Vector(c)) for c in o.bound_box]
            hi = min(screen(*q)[1] for q in zs)
            if hi > 420 or not o.name.startswith(keep):
                bpy.data.objects.remove(o, do_unlink=True)
    for k in range(seconds * fps):
        for o in [o for o in bpy.data.objects if o.name.startswith("carrier")]:
            bpy.data.objects.remove(o, do_unlink=True)
        frieze(x0, x1, 270, 58, -48, k / fps + 1e-6)
        render(f"{path}-{k:03d}.png", samples, border=(626, 266, 1884, 332))


def standard(x, sy_foot, y, high, wide, drop, cloth, name, finial=True):
    """A cloth on a cross bar, as the legions carry it."""
    z = Z(sy_foot, y)
    tube([(x, y, z), (x, y, z + high)], [3.2, 2.7], "timberz", 10)
    zb = z + high - 20
    tube([(x - wide / 2 - 10, y - 5, zb), (x + wide / 2 + 10, y - 5, zb)], [2.8, 2.8], "gold", 10)
    for m in (-1, 1):
        ball((x + m * (wide / 2 + 11), y - 5, zb), 4.6, "gold")
    n, k = 40, 14
    p = []
    for i in range(k):
        v = i / (k - 1)
        for j in range(n):
            u = j / (n - 1)
            p.append((x - wide / 2 + wide * u, y - 9 - 2.4 * math.sin(u * 17 + v * 1.2) * (.25 + .75 * v) - 2 * v, zb - 3 - drop * v - 2.5 * math.sin(math.pi * u) * v))
    mesh("cloth", p, [tuple(f) for f in grid_faces(k, n, False)], cloth)
    for j in range(0, 27):
        u = (j + .5) / 27
        xx = x - wide / 2 + wide * u
        zt = zb - 3 - drop - 2.5 * math.sin(math.pi * u)
        tube([(xx, y - 11, zt + 1), (xx + .6, y - 12, zt - 9)], [1.5, 1.9], "gold", 6, 1)
    for m in (-1, 0, 1):
        tube([(x + m * (wide / 2 - 8), y - 6, zb + 3), (x + m * (wide / 2 - 8), y - 10, zb - 6)], [2, 2], "gold", 6)
    if finial:
        ball((x, y, z + high + 3), 5, "gold")
        wreath(x, screen(x, y, z + high + 20)[1], y + 4, 13)
    s = screen(x, y - 9, zb - 4)[1]
    RECTS[name] = [x - wide / 2 + 6, s + 3, x + wide / 2 - 6, s + drop * C - 3]


def crane(x, y, sy_foot, block_x0, block_x1, block_sy0, block_sy1, hook=136, back=90):
    """Two legs, a pulley, a winch; the next stone hangs from it."""
    z = Z(sy_foot, y)
    top = Vector(((block_x0 + block_x1) / 2, y - 26, Z(30, y)))
    for dy, dx in ((-14, -6), (22, 8)):
        tube([(x + dx, y + dy, z), tuple(top + Vector((0, dy * .12, 0)))], [8.5, 6.5], "freshz", 10)
    for t in (.16, .42, .7):
        a = Vector((x - 6, y - 14, z)).lerp(top, t)
        b = Vector((x + 8, y + 22, z)).lerp(top, t)
        tube([tuple(a), tuple(b)], [4, 4], "fresh", 8)
    # the winch between the legs with its spokes
    c = Vector((x, y, z)).lerp(top, .16) + Vector((-3, 0, 6))
    tube([tuple(c + Vector((0, -30, 0))), tuple(c + Vector((0, 24, 0)))], [6.5, 6.5], "fresh", 12)
    for i in range(4):
        a = i * math.pi / 4 + .3
        d = Vector((math.cos(a), 0, math.sin(a))) * 25
        tube([tuple(c + Vector((0, -26, 0)) - d), tuple(c + Vector((0, -26, 0)) + d)], [2.2, 2.2], "freshz", 8)
    tube([tuple(c + Vector((0, 0, 6))), tuple(top + Vector((-4, 0, -4)))], [1.4, 1.4], "rope", 6)
    tube([(x - back, y + 10, z + 4), tuple(top + Vector((0, 4, 0)))], [1.3, 1.3], "rope", 6)
    ball(tuple(top + Vector((0, -5, -8))), (8, 4, 8), "fresh")
    bx = (block_x0 + block_x1) / 2
    yy = y - 30
    zt, zb = Z(block_sy0, yy), Z(block_sy1, yy)
    for q in (-2.2, 2.2):
        tube([(bx + q, yy, top.z - 8), (bx + q, yy, zt + 30)], [1.4, 1.4], "rope", 6)
    ball((bx, yy, zt + 28), (6, 4, 7), "iron")
    for m in (-1, 1):
        tube([(bx, yy, zt + 24), (bx + m * (hook - 4), yy - 2, zt + 2)], [1.8, 1.8], "rope", 7)
        w = 5
        q = bx + m * hook
        tube([(q, yy + 30, zt + 3), (q, yy - 5, zt + 3), (q, yy - 5, zb - 3), (q, yy + 30, zb - 3)], [3, 3, 3, 3], "rope", 8, 5)
    block(block_x0, block_x1, zb, zt, yy, yy + 44, "plate", 5, .5, 2)
    RECTS["update"] = [block_x0 + 18, block_sy0 - 1, block_x1 - 18, block_sy1 - 5]


BIG, BIG_WIDE = ["join", "load", "options", "quit"], [1.22, .92, 1.16, .86]
FEW, FEW_WIDE = ["replays", "maps", "editor", "minds", "honours", "library", "thanks"], [1.06, 1.0, 1.02, 1.22, 1.24, .98, .78]


def carriers(one, other, move=("walk_stone", "walk_plank"), foot=1073, y=-262, flags=(446, 1838), men=(236, 1600), size=2.9):
    """Before the plinth goods go from flag to flag."""
    for x in flags:
        z = Z(foot, y)
        tube([(x, y, z), (x, y, z + 84)], [2.4, 1.9], "timberz", 9, 1)
        ball((x, y, z + 86), 3.6, "gold", 10)
        fl = [(x + 2 + u * 40, y - 5 * math.sin(u * 5), z + 82 - q * 27 - 5 * u * u) for u in np.linspace(0, 1, 14) for q in (0, 1)]
        mesh("flag", fl, [(2 * j, 2 * j + 1, 2 * j + 3, 2 * j + 2) for j in range(13)], "scarlet", True)
        for i in range(9):
            ball((x + rnd.uniform(-9, 9), y + rnd.uniform(-7, 7), z + rnd.uniform(0, 5)), (rnd.uniform(3, 6), 4, rnd.uniform(2.5, 4)), "tuff", 7)
    for who, mv, x, t in ((one, move[0], men[0], .3), (other, move[1], men[1], .35)):
        a, b = figure(who, mv, t)
        settler(a, b, (x, foot), size, y, 14)


def course(names, x0, x1, sy0, sy1, y, widths, deep=60, gap=3.5, mat="travertine", chip=(6, 1.5, 4.6)):
    """One row of stones with a name on each; the marked ones are porphyry in the lit picture."""
    total = sum(widths)
    x = x0
    for n, w in zip(names, widths):
        w = w / total * (x1 - x0)
        z0, z1 = Z(sy1, y), Z(sy0, y)
        d = rnd.uniform(-2.5, 2.5)
        if n and STATE["lit"]:
            block(x + gap / 2, x + w - gap / 2, z0, z1, y - 2, y + deep, "porphyry", 4, .3, 1.4)
            frame(x + gap / 2 + 10, x + w - gap / 2 - 10, z0 + 10, z1 - 10, [(-4, y), (-4, y - 5), (-1, y - 6), (1, y - 5), (1, y)], "gold")
        else:
            block(x + gap / 2, x + w - gap / 2, z0, z1, y + d, y + deep, mat, *chip, tint=rnd.choice([(1, 1, 1), (.94, .95, .97), (1.05, 1.02, .96), (.98, .94, .88)]))
        if n:
            RECTS[n] = [x + gap / 2 + 14, sy0 + 8, x + w - gap / 2 - 14, sy1 - 8]
        x += w


def laid_stone(x0, x1, sy0, sy1, y):
    """The stone with the news, already let down on the wall, its ropes still around it."""
    zt, zb = Z(sy0, y), Z(sy1, y)
    block(x0, x1, zb, zt, y, y + 50, "plate", 6, .7, 2.4)
    for q in (x0 + 46, x1 - 46):
        tube([(q, y + 34, zt + 3), (q, y - 5, zt + 3), (q, y - 5, zb - 1), (q, y + 34, zb - 1)], [3.6] * 4, "rope", 8, 5)
        tube([(q, y + 14, zt + 5), (q + 10, y + 6, zt + 13), (q + 26, y + 4, zt + 6), (q + 38, y + 8, zt + 4)], [3.2, 3.2, 3, 2.6], "rope", 7, 5)
    RECTS["update"] = [x0 + 60, sy0 + 2, x1 - 60, sy1 - 4]


def help_plate(x0, x1, sy0, sy1, y, mat="plate", rim="bronze"):
    """The pale stone in the plinth on which the sentence about the chosen entry stands."""
    block(x0, x1, Z(sy1, y), Z(sy0, y), y - 5, y + 20, mat, 4, .5, 1.4)
    frame(x0 + 7, x1 - 7, Z(sy1, y) + 7, Z(sy0, y) - 7, [(-2, y - 4), (-2, y - 7), (0, y - 8), (1.5, y - 7), (1.5, y - 4)], rim, rough=.05)
    RECTS["help"] = [x0 + 18, sy0 + 3, x1 - 18, sy1 - 3]


def ashlar_wall(x0, x1, sy0, sy1, y, high, long, mat, deep=40):
    s, row = sy0, 0
    while s < sy1 - 2:
        h = min(high * rnd.uniform(.9, 1.1), sy1 - s)
        if sy1 - s - h < high * .4:
            h = sy1 - s
        x = x0 - (long * .5 if row % 2 else 0)
        while x < x1:
            w = long * rnd.uniform(.75, 1.25)
            a, b = max(x, x0), min(x + w, x1)
            if x1 - b < long * .3:
                b = x1
            if b - a > 8:
                block(a + .8, b - .8, Z(s + h, y) + .8, Z(s, y) - .8, y + rnd.uniform(-2, 2), y + deep, mat, 3.5, .9, 2.4, tint=rnd.choice([(1, 1, 1), (.92, .93, .95), (1.06, 1.03, .97), (.97, .92, .85)]))
            x = b if b == x1 else x + w
        s += h
        row += 1


def gate(x0, x1):
    """An arch, half columns, an attic with a field for the name; what is seen through it lies behind the picture."""
    c = (x0 + x1) / 2
    y = -44
    R, spring, low = 176, 432, 636
    zc = Z(spring, y)
    # piers
    for a, b in ((x0, c - R), (c + R, x1)):
        ashlar_wall(a, b, spring, low + 8, y, 41, 110, "marble", 74)
    # the ring of wedges, the keystone stands out
    n = 13
    for i in range(n):
        key = i == n // 2
        a0, a1 = math.pi * i / n, math.pi * (i + 1) / n
        g = .012

        def bend(p, a0=a0, a1=a1):
            a = a0 + g / 2 + (a1 - a0 - g) * p[:, 0] / 60
            r_ = R + p[:, 2]
            return np.stack([c - r_ * np.cos(a), p[:, 1], zc + r_ * np.sin(a)], 1)
        block(0, 60, 0, 50 if key else 40, y - (22 if key else 9), y + 74, "marble", 3, .5, 1.6, 6, warp=bend)
    # spandrels in red behind the ring, wreaths on them
    top = 226
    mesh("spandrel", *spandrel(c, zc, R + 6, x0 + 8, x1 - 8, Z(top, y), y + 6), "red")
    for m in (-1, 1):
        wreath(c + m * (R + 52), 280, y + 5, 25)
    for x in (x0 + 34, x1 - 34):
        block(x - 40, x + 40, Z(low + 24, y - 26), Z(low - 4, y - 26), y - 60, y + 20, "marble", 3, .5, 1.5)
        column(x, top - 2, low - 4, 23, y - 26, "marble", 50)
    # architrave, cornice, attic, cornice
    ya = y - 48
    for i, (a, b, d) in enumerate(((top - 2, top + 13, 0), (top - 18, top - 2, 3))):
        moulding(x0 - 2 - d, x1 + 2 + d, [(y + 60, Z(a, ya - d)), (ya - d, Z(a, ya - d)), (ya - d, Z(b, ya - d)), (y + 60, Z(b, ya - d))], "marble")
    cornice(x0 - 12, x1 + 12, 176, 34, 30, ya, "marble")
    yb = y - 26
    ashlar_wall(x0 + 4, x1 - 4, 66, 178, yb, 58, 150, "marble", 60)
    cornice(x0 - 6, x1 + 6, 42, 28, 22, yb, "marble", False)
    a, b = x0 + 40, x1 - 40
    z0, z1 = Z(166, yb - 6), Z(80, yb - 6)
    block(a, b, z0, z1, yb - 6, yb + 10, "blue", 2, .3, .4)
    frame(a, b, z0, z1, [(-7, yb - 5), (-7, yb - 9), (-3, yb - 14), (1, yb - 14), (3, yb - 9), (3, yb + 10)], "gold")
    RECTS["title"] = [a + 10, 86, b - 10, 160]
    RECTS["saved"] = [c - R, spring - R, c + R, low]
    block(x0 - 14, x1 + 14, Z(786, y - 34), Z(750, y - 34), y - 34, y + 60, "marble", 4, .7, 2)


def spandrel(c, zc, R, x0, x1, z1, y):
    n = 60
    v, f = [], []
    for i in range(n + 1):
        a = math.pi * i / n
        x, z = c - R * math.cos(a), zc + R * math.sin(a)
        v += [(x, y, z), (x, y, z1)]
        if i:
            f.append((2 * i - 2, 2 * i, 2 * i + 1, 2 * i - 1))
    k = len(v)
    v += [(x0, y, zc - 4), (c - R, y, zc - 4), (c - R, y, z1), (x0, y, z1), (c + R, y, zc - 4), (x1, y, zc - 4), (x1, y, z1), (c + R, y, z1)]
    return v, f + [(k, k + 1, k + 2, k + 3), (k + 4, k + 5, k + 6, k + 7)]


def wall(x0, x1, bays, top=344, rel=(372, 634), tab=(664, 746), foot=752, r=18, h=58, inset=34):
    """Red plaster between columns, a frieze above, three reliefs with their names below."""
    y = 0
    block(x0 - 10, x1, Z(foot + 30, y), Z(top - 14, y), y, y + 60, "red", 2, .4, 0, 14)
    n = len(bays)
    step = (x1 - x0 - 44) / n
    xs = [x0 + 22 + step * i for i in range(n + 1)]
    yc = -30
    for x in xs:
        if inset > 30:
            block(x - r * 1.5, x + r * 1.5, Z(foot + 12, yc - 30), Z(tab[0] - 14, yc - 30), yc - 30, 10, "marble", 3, .4, 1.4)
        column(x, top, tab[0] - 12, r, yc, "marble", r * 2.3)
    ya = -56
    moulding(x0 - 8, x1 + 8, [(60, Z(top - 16, ya)), (ya, Z(top - 16, ya)), (ya, Z(top - 5, ya)), (ya + 3, Z(top - 5, ya)), (ya + 3, Z(top + 3, ya)), (60, Z(top + 3, ya))], "marble")
    frieze(x0 - 4, x1 + 4, top - 16 - h, h, ya + 8)
    cornice(x0 - 16, x1 + 16, top - 16 - h - 26, 28, 26, ya + 4, "marble")
    for (name, make), a, b in zip(bays, xs, xs[1:]):
        q0, q1 = a + r + 26, b - r - 26
        slab(q0, q1, *rel, -4)
        make(q0 + 1, q1 - 1, rel[0] + 1, rel[1] - 1, -4)
        RECTS[name + "-relief"] = [q0 - 16, rel[0] - 16, q1 + 16, rel[1] + 16]
        RECTS[name] = [a + inset, tab[0], b - inset, tab[1]]


def scaled(make, k, x, sy, *args):
    """Builds something k times as large: the screen point (0, 1080) of its own drawing comes to (x, sy)."""
    old, rects = set(bpy.data.objects), set(RECTS)
    make(*args)
    m = Matrix.Translation((x, 0, (SIZE[1] - sy) / C)) @ Matrix.Scale(k, 4)
    for o in set(bpy.data.objects) - old:
        o.matrix_world = m @ o.matrix_world
    for n in set(RECTS) - rects:
        a = RECTS[n]
        RECTS[n] = [x + k * a[0], sy - k * (SIZE[1] - a[1]), x + k * a[2], sy - k * (SIZE[1] - a[3])]


def people_at_work():
    """They are never quite finished."""
    def put(name, move, t, x, sy, y, heading, size=2.7, **looks):
        a, b = figure(name, move, t, looks)
        settler(a, b, (x, sy), size, y, heading)
    put("s3-roman-vehiclemaker", "work", .10, 912, 238, -44, 8, 2.9)
    put("s4-roman-alchemist", "walk", .5, 1428, 238, -52, 150, 2.9)
    put("s4-roman-burner", "walk_plank", .35, 740, 238, -52, 12, 2.9)


def green():
    """Ivy on the finished gate and the hall."""
    ivy([(40, 780, -90), (60, 700, -92), (50, 600, -100), (66, 500, -96)], count=60, size=17, spread=30)
    yield
    ivy([(1896, 768, -60), (1880, 640, -62), (1868, 480, -60), (1878, 330, -64), (1850, 250, -78), (1800, 236, -84)], count=130, size=19, spread=44)
    ivy([(640, 768, -70), (628, 700, -72), (634, 600, -70), (628, 520, -66)], count=46, size=15, spread=22)


def room(w, h):
    """The wall of every other page: columns at its sides, plaster between them, a cornice above and the plinth below."""
    y = 0
    block(26, w - 26, Z(h - 100, y), Z(120, y), y, y + 60, "red", 2, .4, 0, 14)
    for x in (38, w - 38):
        column(x, 214, h - 122, 20, -34, "marble", 46)
    ya = -58
    cornice(8, w - 8, 70, 30, 26, ya + 4, "marble")
    block(18, w - 18, Z(214, ya + 6), Z(98, ya + 6), ya + 6, 40, "marble", 2, .4, 1)
    moulding(14, w - 14, [(60, Z(202, ya)), (ya, Z(202, ya)), (ya, Z(212, ya)), (ya + 4, Z(212, ya)), (ya + 4, Z(220, ya)), (60, Z(220, ya))], "marble")
    block(10, w - 10, Z(h - 20, -66), Z(h - 130, -66), -66, -36, "tuff", 2, .3, 0, 30)
    course([None] * 6, -14, w + 14, h - 108, h + 20, -96, [.9, 1.3, 1.1, 1.4, .8, 1.2])
    tufts([(rnd.uniform(0, w), h - 6, -110) for _ in range(26)] + [(rnd.uniform(0, w), h - 112, -72) for _ in range(9)])


LIGHT = ()
WALLS = dict(block="travertine", board="plate", rim="bronze", gold="gold", hot="porphyry", kept="blue", bed="relief", groove="ash", good="green", pole="timberz", beam="fresh", post="freshz", laid="plate")
REST = dict(chip=(6, 1.5, 4.6))
