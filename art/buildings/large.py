# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The four houses of `roman2.py` as large pictures: the same models with real materials.
blender -b --python large.py -- OUT [name] [times] [samples]"""
import math
import os
import sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import roman2
from model import METRIC
from stage import *

args = sys.argv[sys.argv.index("--") + 1:]
out, names = args[0], [args[1]] if len(args) > 1 else list(roman2.HOUSES)
times, samples = int(args[2]) if len(args) > 2 else 4, int(args[3]) if len(args) > 3 else 40


class Taken(Exception):
    pass


def model(name):
    """The model a house gives to its painter, the size of the picture and its corner."""
    def take(m, w, h, corner):
        raise Taken(m, (w, h), corner)
    roman2.Canvas = take
    try:
        roman2.HOUSES[name][0]()
    except Taken as t:
        return t.args


real = lambda p: Vector([c * m for c, m in zip(p, METRIC)])
M = {}


def materials():
    plain = lambda n, c, s=.5, **k: M.__setitem__(n, material(n, c, (s, s, s), **k))
    plain("plaster", [(206, 192, 172), (240, 230, 214), (252, 246, 236)], .22, bump=.18)
    plain("plinth", [(116, 44, 30), (158, 72, 50), (190, 100, 74)], .3, bump=.4)
    plain("ledge", [(214, 202, 184), (252, 246, 236)], .5, bump=.2)
    plain("dark", [(10, 8, 6), (26, 20, 16)], bump=0)
    plain("rim", [(176, 160, 140), (232, 222, 206)], .6)
    plain("masonry", [(110, 92, 76), (176, 156, 134), (212, 196, 176)], .7, bump=.8)
    plain("bricks", [(110, 40, 24), (178, 84, 56), (222, 128, 92)], .8, bump=.7)
    plain("turf", [(50, 36, 18), (112, 78, 40), (160, 120, 70)], .5, bump=1.0, detail=7)
    plain("copper", [(150, 70, 20), (210, 116, 44), (240, 160, 80)], .3, rough=.32, metal=.75, bump=.1)
    plain("glass", [(60, 120, 60), (110, 180, 90)], .3, rough=.15, bump=0)
    plain("water", [(70, 96, 120), (120, 150, 170), (190, 210, 220)], .5, rough=.12, bump=.3)
    plain("marble", [(206, 198, 186), (252, 248, 240)], .5, bump=.1)
    plain("leaf", [(20, 70, 14), (60, 130, 34), (120, 180, 60)], .9)
    plain("coal", [(6, 6, 8), (30, 32, 36), (80, 84, 92)], .8, rough=.45)
    plain("fire", [(220, 60, 0), (250, 130, 20), (255, 210, 90)], .9, emit=.8, bump=0)
    plain("linen", [(206, 186, 150), (246, 234, 208)], .5, bump=.3)
    plain("clay", [(150, 80, 50), (206, 134, 96)], .6)
    plain("slate", [(44, 52, 46), (70, 80, 72)], .5)
    plain("bloom", [(196, 50, 50), (232, 120, 110), (244, 220, 110)], .9)
    plain("paint", [(196, 160, 70), (222, 190, 100)], .5)
    M["wood"] = material("wood", [(78, 44, 18), (140, 92, 46), (190, 140, 82)], (.5, .5, .06), bump=.6)
    M["old"] = material("old", [(62, 40, 26), (110, 78, 54), (150, 114, 84)], (.6, .6, .06), bump=.7)
    M["cut"] = material("cut", [(176, 130, 76), (232, 198, 142)], (.7, .7, .7), bump=.2)
    M["tile"] = straw_colors("tile", [(120, 66, 30), (184, 108, 50), (226, 156, 84), (248, 204, 140)], (.4, .4, .4), .85, 3)
    M["ridge"] = material("ridge", [(150, 84, 38), (204, 130, 66), (240, 184, 112)], (.3, .3, .3), bump=.3)
    plain("soot", [(14, 12, 10), (44, 38, 32), (86, 74, 60)], .6, bump=1.0, detail=7)
    M["brown"] = straw_colors("brown", [(66, 34, 14), (112, 68, 32), (150, 100, 54), (186, 138, 84)], (.4, .4, .4), .85, 3)


PLAIN = dict(deep="dark", black="dark", beamstone="ledge", flat="rim", beds="turf", pit="dark")
WOODEN = dict(rail="wood", planks="wood", bench="old", post="old", door="wood")


def roof(pts, mat):
    """Rows of round tiles; `pts` go along the eaves and come back along the ridge."""
    a, b, c, d = pts
    u, v = c - d, a - d     # along the ridge, down the slope
    columns, rows = max(4, round(u.length / 3.1)), max(3, round(v.length / 4.4))
    seed = rnd.random() * 90
    pick = lambda i, j: noise.cell((i * 1.7 + seed, j * 2.3, 1.3))

    def parts(s, t):
        y, x = t * rows, s * columns
        return min(int(y), rows - 1), min(int(x), columns - 1), y % 1, x % 1

    def lift(s, t):
        j, i, y, x = parts(s, t)
        return .2 + 1.0 * abs(math.sin(math.pi * x)) + .9 * y + .4 * pick(i, j)

    def tone(s, t):
        j, i, y, x = parts(s, t)
        return max(0, min(1, (.25 + .7 * pick(i, j)) * (.35 + .65 * min(1, min(x, 1 - x) * 5, y * 4 + .3))))
    sheet(d, u, v, columns * 10, rows * 9, lift, M[mat], tone=tone, smooth=False)
    if mat == "tile":
        n = max(3, round(u.length / 4.5))
        for i in range(n):
            stick(d + u * (i / n) + Vector((0, 0, .5)), d + u * ((i + 1.1) / n) + Vector((0, 0, .9)), 1.25, M["ridge"], 1.5, .05, 10)


def panel(pts, mat):
    """A window or a door on a wall."""
    a, b, c, d = pts[:4]
    n = (b - a).cross(d - a).normalized()
    if n.x + n.y > 0:
        n = -n
    mesh("hole", [p + n * .1 for p in pts], [tuple(range(len(pts)))], M["dark"])
    u, v = b - a, d - a
    if mat == "door":
        for i in range(4):
            board(a + u * i / 4 + n * .2, v, u / 4, .7, M["wood"], .04)
        for t in (.2, .72):
            stick(a + v * t + n * 1.1, a + v * t + u + n * 1.1, .5, M["coal"])
    else:
        for s in (.33, .67):
            stick(a + u * s + n * .4, a + u * s + v + n * .4, .32, M["wood"])
        for t in (.28, .52, .76):
            stick(a + v * t + n * .4, a + v * t + u + n * .4, .32, M["wood"])
    for p, q in ((a, d), (b, c), (d, c), (a, b)):
        stick(p + n * .4, q + n * .4, .62, M["old"])


def build(m):
    rounds = {}
    for pts, mat, group, _ in m.faces:
        p = [real(q) for q in pts]
        if mat == "gloom" or mat == "rail" and all(q[0] == 0 for q in pts):
            continue    # painted shadows; the end of a balcony inside a wall
        if mat in ("tile", "brown"):
            roof(p, mat)
        elif mat in ("lattice", "door"):
            panel(p, mat)
        elif mat == "logends":
            # the visible side of the shed: billets, their ends to the front
            x0, x1 = min(q.x for q in p), max(q.x for q in p)
            z1, y, r = max(q.z for q in p), p[0].y, 1.75
            if p[1].x - p[0].x > 1:
                for j in range(int(z1 / (1.75 * r)) + 1):
                    x = x0 + r * (1 + j % 2)
                    while x < x1:
                        stick((x, y - 1.4 - rnd.random(), r + j * 1.75 * r), (x, y + 6, r + j * 1.75 * r), r * (.86 + .2 * rnd.random()), M["old"], cut=M["cut"])
                        x += 2 * r
            else:
                mesh("side", p, [tuple(range(len(p)))], M["old"])
        elif group and group[0] == "round":
            rounds.setdefault((mat, group), []).append(p)
        else:
            key = PLAIN.get(mat, WOODEN.get(mat, mat))
            mesh(mat, p, [tuple(range(len(p)))], M[key])
    for (mat, _), faces in rounds.items():
        if mat == "billets":
            ring = {tuple(round(c, 2) for c in q) for p in faces for q in p}
            low, high = min(z for _, _, z in ring), max(z for _, _, z in ring)
            foot = sorted((q for q in ring if q[2] == low), key=lambda q: math.atan2(q[1] - sum(a[1] for a in ring) / len(ring), q[0] - sum(a[0] for a in ring) / len(ring)))
            for q in foot:
                stick((q[0], q[1], low), (q[0] + rnd.random() * .4, q[1], high + rnd.random()), 1.15, M["old"], cut=M["cut"])
        index, verts, polys = {}, [], []
        for p in faces:
            poly = []
            for q in p:
                key = tuple(round(c, 3) for c in q)
                if key not in index:
                    index[key] = len(verts)
                    verts.append(q)
                if index[key] not in poly:
                    poly.append(index[key])
            if len(poly) > 2:
                polys.append(tuple(poly))
        o = mesh(mat, verts, polys, M[PLAIN.get(mat, mat) if mat != "billets" else "dark"], True)
        if mat == "turf":
            s, d = o.modifiers.new("s", "SUBSURF"), o.modifiers.new("d", "DISPLACE")
            s.levels = s.render_levels = 2
            d.texture = bpy.data.textures.new("lumps", "CLOUDS")
            d.texture.noise_scale, d.strength, d.mid_level = 2.6, 1.7, .4


def bush(at, size, n=26):
    for i in range(n):
        a, r, z = rnd.random() * 6.3, rnd.random() ** .5 * size, rnd.random()
        stone(real(at) + Vector((r * math.cos(a) * (1 - z * .5), r * math.sin(a) * (1 - z * .5), z * size * 1.5 + .6)), size * .24, M["leaf"])


def basket(at):
    p = real(at)
    for k in range(5):
        for i in range(14):
            w, w2 = 2 * math.pi * i / 14, 2 * math.pi * (i + 1.1) / 14
            r = 3.1 + k * .22
            stick(p + Vector((r * math.cos(w), r * math.sin(w), .6 + k * 1.1)), p + Vector((r * math.cos(w2), r * math.sin(w2), .6 + k * 1.1)), .6, M["cut" if (i + k) % 2 else "wood"], n=6)
    for i in range(26):
        a, r = rnd.random() * 6.3, rnd.random() * 2.9
        stone(p + Vector((r * math.cos(a), r * math.sin(a), 5.6 + (3 - r) * .7 + rnd.random() * .5)), .9 + rnd.random() * .5, M["coal"])


def burner():
    # soot around the hole
    for i in range(70):
        a, r = rnd.random() * 6.3, 2.2 + rnd.random() ** 1.6 * 6
        stone(real((-5, 16, 0)) + Vector((r * math.cos(a), r * math.sin(a), (24.1 - .055 * r * r) * METRIC[2])), (1.5, 1.5, .8), M["soot"])
    for a in (2.6, 3.5, 4.5):
        stone(real((-5, 16, 7)) + Vector((14.2 * math.cos(a), 14.2 * math.sin(a), 0)), (1, 1, .9), M["fire"])
    basket((36, -2, 0)), basket((43, -2.4, 0))


def healer():
    line = lambda y: real((-1.6, y, 17))
    stick(line(0), line(23), .3, M["old"])
    for k, y in enumerate((20.5, 17, 13.5, 10, 6.5)):
        p = line(y)
        if k % 2:
            for j in (-1, 1):
                board(p + Vector((-.2, j * .8 - .9, 0)), (0, 0, -6.5 - j), (0, 1.7, 0), .3, M["linen"])
        else:
            for i in range(16):
                stick(p, p + Vector((rnd.random() * 2 - 1.4, rnd.random() * 3.4 - 1.7, -4 - rnd.random() * 2.6)), .34, M["leaf"], .7, n=6)
            for i in range(5 if k else 0):
                stone(p + Vector((-1.6, rnd.random() * 3 - 1.5, -3.4 - rnd.random() * 2.6)), .6, M["bloom"])
    # the sign with the snake
    s = real((-3, 40, 10))
    stick(s + Vector((0, 0, 10.5)), s + Vector((8, 0, 10.5)), .8, M["wood"], cut=M["cut"])
    board(s + Vector((-3.6, 0, 0)), (0, 0, 9), (8, -2, 0), .9, M["slate"])
    pts = [s + Vector((.6 + 2.1 * math.sin(i * .85), -2.2 - .5 * math.sin(i * .85), 1 + i * .62)) for i in range(12)]
    for a, b in zip(pts, pts[1:]):
        stick(a, b, .62, M["leaf"], n=8)
    for i in range(34):
        stone(real((-3 + (i % 2) * 2.2 - 1, 4 + i * .48, 4.6 + rnd.random())), 1.1 + rnd.random() * .5, M["leaf"])
    pot = real((23.7, -2, 0))
    stone(pot + Vector((0, 0, 2.2)), (2.2, 2.2, 2.4), M["clay"], seed=1), stone(pot + Vector((0, 0, 4.8)), (1.5, 1.5, .8), M["dark"], seed=1)
    mortar = real((16, -3, 0))
    stone(mortar + Vector((0, 0, 2)), (2.6, 2.6, 2.2), M["marble"], seed=2), stone(mortar + Vector((0, 0, 4)), (1.9, 1.9, .5), M["dark"], seed=2)
    stick(mortar + Vector((0, 0, 3)), mortar + Vector((2.2, 0, 8)), .6, M["cut"])


def laboratory():
    for i in range(7):
        a = i * .9
        stone(real((-.6, 14.4, 1.4)) + Vector((rnd.random() - .5, 3.4 * math.cos(a), 1.2 + 1.6 * abs(math.sin(a)))), (.9, 1.2, 1.9), M["fire"])
    for i, c in enumerate(("glass", "copper", "water", "clay")):
        p = real((29 + i * 3.2, -1.8, 3.8))
        stone(p + Vector((0, 0, 1.3)), (1.3, 1.3, 1.6), M[c], seed=1)
        stick(p + Vector((0, 0, 2)), p + Vector((0, 0, 5)), .5, M[c], n=8)


def residence():
    bush((-4, 28, 0), 4), bush((-3.4, 24, 0), 3)
    for y in (5, 18):
        for i in range(12):
            stone(real((-1.3, y - .4 + i * .42, 22.2 + rnd.random())), .8, M["leaf" if i % 3 else "bloom"])
    for x, w, c in ((8, 6, "linen"), (21, 5, "paint")):
        board(real((x, -4.8, 28.5)), (0, 0, -7), (w, 0, 0), .4, M[c])


for name in names:
    reset()
    M.clear()
    materials()
    m, size, corner = model(name)
    build(m)
    globals()[name]()
    # the camera of the small pictures: right walls rise 1 in 3, left ones 1 in 2
    camera(24, math.degrees(math.acos(1 / METRIC[0])), size, corner)
    light((.70, -.12, -1.0), 3.8, sky=(1, .95, .88), sky_strength=.5)
    os.makedirs(out, exist_ok=True)
    render(f"{out}/{name}-large.png", size, times, samples)
