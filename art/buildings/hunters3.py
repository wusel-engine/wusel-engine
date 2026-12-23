# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Hunters' huts for the Egyptians, Asians and Amazons of The Settlers III (the Romans' is `hunter3.py`).
blender -b --python hunters3.py -- OUT egyptian|asian|amazon house|frame [times] [samples]"""
import os
import sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from kit3 import *

args = sys.argv[sys.argv.index("--") + 1:]
out, who, what = args[:3]
times, samples = int(args[3]) if len(args) > 3 else 4, int(args[4]) if len(args) > 4 else 40
frame = what == "frame"
reset()
paints()
STATE["frame"] = frame


def egyptian():
    """A plastered box with a roof of poles; a leopard's skin below the reeds, long horns on the rim."""
    plaster = material("plaster", [(92, 62, 36), (178, 134, 90), (208, 162, 114), (240, 204, 158)], (.42, .42, .42), detail=8, bump=1.0, contrast=(.27, .7))
    straw = [material(f"reed{i}", c, (.6, .6, .1), bump=.4) for i, c in enumerate((
        [(150, 110, 0), (226, 180, 4), (255, 220, 40)], [(120, 76, 0), (200, 146, 0), (240, 196, 20)]))]
    W, D, H, t = 47, 46, 50, 7
    for x0, y0, x1, y1, z in ((0, 0, W, t, H), (0, 0, t, D, H), (W - t, 0, W, D, H), (0, D - t, W, D, H), (1, 1, W - 1, D - 1, H - 5)):
        if frame and z < H:
            continue
        o = box(((x0 + x1) / 2, (y0 + y1) / 2, 0), (x1 - x0, y1 - y0, 8 if frame else z), plaster if z == H else M["dark"], wear=.2)
        o.modifiers["b"].width, o.modifiers["b"].segments = 1.6, 3
    for i in range(10):
        if not few(.5):
            continue
        y = t + (D - 2 * t) * (i + .5) / 10
        stick((t - 1, y, H - 3.6), (W - t + 1, y, H - 3.6), 1.4, M["red"], n=8)
    skeleton(3, 3, W - 3, D - 3, (H - 6,), 4, M["beam"])
    planks((10, -28, 0), M["plank"], 4)
    # the door at the right
    x0, x1, h = 18, 35, 35
    boards(((x0, -.6, 0), (x1, -.6, 0), (x1, -.6, h), (x0, -.6, h)), 4, M["beam"], 1.2)
    for x in (x0, x1):
        beam((x, -1.4, 0), (x, -1.4, h + 1), 3.8, M["red"])
    beam((x0 - 3, -1.8, h + 1), (x1 + 3, -1.8, h + 1), 4, M["red"])
    beam((x0 + 1, -2.2, 5), (x1 - 1, -2.2, 25), 2.6, M["red"])
    # the reeds at the left and the skin that hangs there
    x, y0, y1, h = -22, 3, 42, 38
    for y in (y0, y1):
        beam((x, y, 0), (x, y, h), 3.6, M["red"])
        beam((x - 1, y, h - 1), (2, y, h + 6), 3, M["red"])
    beam((x - 1, y0 - 3, h), (x - 1, y1 + 3, h), 3.2, M["red"])
    reeds((1, y0 - 3, h + 9), (0, y1 - y0 + 6, 0), (-23, 0, -7.5), 13, straw, 1.05)
    at = lambda a, b, c=0: Vector((x - 3.2 - c, (y0 + y1) / 2 - a, h - 1 + b))
    skin(PAW, lambda a, b, c=0: at(a * 1.35, b * 1.0, c), leopard)
    horns((-1, D / 2, H + 3), 1.7, M["bone"])
    spear((40, -10, 0), (41, -2, 47), M["plank"], .9)
    spear((46, -10, 0), (45, -2, 43), M["plank"], 1.0)
    bow((3, -11, 0), (.75, -.66, 0), (0, .2, 1), 34, M["plank"], 1.7)


def asian():
    """A low house with shingles and blue posts; a tiger's skin on a frame of bamboo before it."""
    blue = material("blue", [(26, 40, 92), (62, 92, 164), (112, 146, 214)], (.6, .6, .06), detail=5, bump=.6)
    batten = material("batten", [(56, 10, 10), (112, 30, 22), (164, 60, 40)], (.6, .6, .06), detail=5, bump=.6)
    shingle = straw_colors("shingle", [(56, 26, 8), (106, 58, 20), (156, 94, 38), (206, 136, 62)], (.5, .5, .5), .8, 3)
    bamboo = material("bamboo", [(150, 96, 10), (222, 164, 40), (250, 208, 90)], (.6, .6, .1), detail=4, bump=.4)
    wall = [material(f"wall{i}", c, (.6, .6, .6), detail=6, bump=.5) for i, c in enumerate((
        [(120, 92, 76), (188, 152, 128), (232, 204, 180)], [(96, 74, 62), (160, 126, 106), (208, 176, 150)]))]
    W, D, H, R = 38, 46, 40, 25
    for n, w in enumerate(shaft(0, 0, W, D, 0, H)):
        back(w)
        if n in (0, 2):
            blocks(w, wall, 5.6, 9, 1.8, even=.4, gap=.08, skip=(lambda s, t: 18 < s < 32 and t < 30) if n == 0 else None)
        else:
            blocks([w[0], w[1], Vector(w[1]) + Vector((0, 0, 16)), Vector(w[0]) + Vector((0, 0, 16))], wall, 5.6, 9, 1.8, even=.4, gap=.08)
            boards([Vector(w[0]) + Vector((0, 0, 16)), Vector(w[1]) + Vector((0, 0, 16)), w[2], w[3]], 8, M["brown"], 1.3)
    posts(((-1, -1), (W + 1, -1), (-1, D + 1), (W + 1, D + 1)), 0, H + 1, 5, blue)
    for y in (13, 29):
        beam((-1.6, y, 0), (-1.6, y, 31), 3.6, blue)
    beam((-2, 10, 31), (-2, 32, 31), 3.6, blue)
    beam((-1, -2, 17), (W + 1, -2, 17), 3, blue)
    skeleton(1, 1, W - 1, D - 1, (H - 1,), 3.4, M["beam"])
    planks((16, -24, 0), M["plank"], 4)
    # gables
    for y, turn in ((0, 1), (D, -1)):
        n = 8
        for i in range(n):
            top = R * (1 - abs((i + .5) / n - .5) * 2) * .82
            c = [(W * i / n, y, H - 1), (W * (i + 1) / n, y, H - 1), (W * (i + 1) / n, y, H + top), (W * i / n, y, H + top)]
            boards(c if turn > 0 else [c[1], c[0], c[3], c[2]], 1, M["brown"], 1.2)
    # the roof hangs through and turns up at its ends
    o, f, top = 9, 7, H + R + 2
    k = 1 + o / (W / 2)
    bend = lambda s, t: -5.5 * 4 * t * (1 - t) * .8 + 5 * abs(2 * s - 1) ** 3
    a, b = Vector((W / 2, -f, top)), Vector((W / 2, D + f, top))
    for side in (-1, 1):
        v = Vector((side * W / 2 * k, 0, -R * k * .92))
        tiled(a, b - a, v, 3 if side < 0 else 8, 8, 17, shingle, 1.6, (270, 120), .4, bend)
        m = (b - a).cross(v).normalized()
        m = -m if m.z < 0 else m
        for t in (.26, .52, .78, .97) if not frame else (.97,):
            q = [a + (b - a) * s + v * t + m * (bend(min(max(s, 0), 1), t) + 3.0) for s in (-.05, .1, .3, .5, .7, .9, 1.05)]
            curve(q, 1.15, batten, 7, .06)
        for s in (0, 1):
            curve([a + (b - a) * s + v * t + m * (bend(s, t) + 1.6) for t in (0, .25, .5, .75, 1.04)], 1.7, M["beam"], 8)
    q = [a + (b - a) * s + Vector((0, 0, bend(min(max(s, 0), 1), 0) + 2 + (4 if s < 0 or s > 1 else 0))) for s in (-.1, .02, .2, .5, .8, .98, 1.1)]
    curve(q, 2.5, blue)
    # the skin of a tiger in its frame
    x, y0, y1, z = -27, -8, 34, 39
    for y in (y0, y1):
        stick((x, y, 0), (x, y, z + 4), 2.0, M["beam"], 1.8, .06, cut=M["cut"])
    for h in (5, z):
        stick((x - .8, y0 - 4, h), (x - .8, y1 + 4, h), 1.8, M["beam"], 1.7, .06, cut=M["cut"])
    skin(PAW, lambda a, b, c=0: Vector((x - .4 - c, y1 - 2 + b * 1.02, 22 + a * 1.5)), tiger)
    for y, h in ((y0, 9), (y0, 35), (y1, 9), (y1, 35)):
        stick((x - .6, y, h), (x - .6, y + (7 if y == y0 else -7), h + (3 if h < 20 else -3)), .5, M["rope"], n=5)
    horns((W / 2, -8, H + 9), 1.3, M["bone"], (1, 0, 0), (0, -1, 0), [(1, 0), (4, 1.6), (6.4, 5), (6.6, 9), (5, 12)])
    crimson = material("crimson", [(120, 4, 4), (210, 24, 16)], (.5, .5, .5))
    quiver((29, -9, 0), (0, .3, 1), M["plank"], crimson, 20)
    bow((13, -10, 0), (-.7, .7, 0), (0, .2, 1), 36, bamboo, 1.7)


def amazon():
    """A round hut below sewn skins, tusks beside the way in, a skin in a hoop."""
    bark = [material(f"bark{i}", c, (.6, .6, .06), detail=5, bump=.6) for i, c in enumerate((
        [(70, 26, 10), (138, 64, 30), (196, 108, 60)], [(56, 18, 12), (112, 44, 28), (170, 82, 54)]))]
    straw = [material(f"straw{i}", c, (.6, .6, .1), detail=4, bump=.5) for i, c in enumerate((
        [(130, 80, 10), (206, 146, 40), (244, 196, 84)], [(100, 56, 8), (176, 114, 30), (226, 166, 60)]))]
    loam = material("loam", [(130, 100, 64), (196, 164, 116), (232, 208, 160)], (.6, .6, .6), detail=6, bump=.6)
    leaf = material("leaf", [(10, 60, 10), (30, 130, 24), (80, 190, 50)], (.6, .6, .6))
    crimson = material("crimson", [(110, 8, 8), (196, 26, 20)], (.5, .5, .5))
    c, r, H = (27, 27), 25, 45
    n = 32
    v = [(c[0] + (r - .5) * math.cos(2 * math.pi * i / n), c[1] + (r - .5) * math.sin(2 * math.pi * i / n), z) for z in (0, H) for i in range(n)]
    mesh("wall", v, [(i, (i + 1) % n, n + (i + 1) % n, n + i) for i in range(n)], loam, True)
    door = math.radians(205)
    near = lambda a, w: abs((a - door + math.pi) % (2 * math.pi) - math.pi) < w
    cobbles(c, r, r, 0, 8, M["rock"], 6, skip=lambda a, z: near(a, .42))
    ribs(c, r + 2.5, r + 1, 0, H + 1, 12, bark, 2.0, 2.0, .1, skip=lambda a: near(a, .3))
    hoop(c, r + 1.4, H - 1, 1.6, bark[0])
    for i in range(0 if frame else 34):
        a = 2 * math.pi * i / 34
        stone((c[0] + (r + 2.6) * math.cos(a), c[1] + (r + 2.6) * math.sin(a), H - 4 - rnd.random() * 2), (1.8, 1.8, 2.4), crimson if i % 4 == 0 else leaf)
    # the roof: skins sewn together, a skirt of straw below them
    cone(c, H - 1, r + 8, 14, 0, 60, bark[0], straw, bulge=1, over=4)
    R, Z0, Z1 = r + 5, H + 2, H + 34
    paints_ = (leopard, brown_hide, lambda a, b: (196, 128, 62), leopard, lambda a, b: (120, 66, 30), brown_hide, leopard, lambda a, b: (214, 156, 86))
    g, k = 160, 60
    P = lambda s, t: (R * t * (1 + .05 * math.cos(8 * 2 * math.pi * s)), Z1 + (Z0 - Z1) * t + 4.4 * 4 * t * (1 - t) * .7 + 1.0 * noise.noise((s * 20, t * 5, 2)))
    vs, colors = [], []
    k = 1 if frame else k
    for j in range(k + 1):
        for i in range(g):
            s, t = i / g, .06 + .94 * j / k
            q, z = P(s, t)
            e = .04 * noise.noise((s * 30, t * 6, 5))
            patch = int(((s + (.0625 if t > .55 else 0) + e) % 1) * 8)
            u = ((s + (.0625 if t > .55 else 0) + e) % 1) * 8 - patch
            seam = min(u, 1 - u) * q * .78 < .55 or abs(t - .55 - e) < .022
            col = (38, 18, 8) if seam else paints_[(patch + (3 if t > .55 else 0)) % 8](s * 2 * math.pi * q * .8, t * 34)
            vs.append((c[0] + q * math.cos(2 * math.pi * s), c[1] + q * math.sin(2 * math.pi * s), z))
            colors.append(linear(col))
    o = mesh("skins", vs, [(j * g + (i + 1) % g, j * g + i, (j + 1) * g + i, (j + 1) * g + (i + 1) % g) for j in range(k) for i in range(g)], painted(), True)
    if o:
        at = o.data.color_attributes.new("paint", "FLOAT_COLOR", "POINT")
        for i, col in enumerate(colors):
            at.data[i].color = col
    planks((30, -28, 0), M["plank"], 4)
    for i in range(8):
        a = 2 * math.pi * i / 8 + .1
        curve([(c[0] + P(0, t)[0] * 1.0 * math.cos(a), c[1] + P(0, t)[0] * math.sin(a), P(0, t)[1] + 1.2) for t in (.05, .3, .6, .85, 1.12)], 1.3, bark[0], r1=1.6)
    for i in range(6):
        a = i * 1.047
        stick((c[0], c[1], Z1 - 3), (c[0] + 5 * math.cos(a), c[1] + 5 * math.sin(a), Z1 + 9 + 2 * rnd.random()), 1.2, bark[i % 2], n=7)
    hoop(c, 2.4, Z1 + 2, 1.1, M["rope"], 10)
    # the way in between two tusks
    d, e = Vector((math.cos(door), math.sin(door), 0)), Vector((-math.sin(door), math.cos(door), 0))
    m = Vector((*c, 0)) + d * (r + 1)
    mesh("inside", [m + e * u + Vector((0, 0, w)) for u, w in ((-9, 0), (9, 0), (9, 24), (5, 31), (-5, 31), (-9, 24))], [(0, 1, 2, 3, 4, 5)], M["dark"])
    for k_ in (-1, 1):
        q = [m + d * w + e * k_ * u + Vector((0, 0, z)) for u, w, z in ((13, 5, 0), (17, 12, 11), (17, 17, 24), (12.5, 19, 36), (4, 18, 45))]
        curve(q, 3.4, M["bone"], 9, .03, .8)
        for z in (2, 5):
            hoop((q[0].x + d.x, q[0].y + d.y), 3.8, z, 1.0, crimson, 10)
    # the skin in its hoop, and spears
    p, w = Vector((38, -24, 18)), 17
    x_, z_ = Vector((.55, -.835, 0)), Vector((.28, .19, .94)).normalized()
    look = x_.cross(z_)
    look = -look if look.dot(Vector((-1, -1, 0))) < 0 else look
    ring = [p + x_ * w * math.cos(2 * math.pi * i / 20) + z_ * (w * 1.05) * math.sin(2 * math.pi * i / 20) for i in range(21)]
    if frame:
        return
    curve(ring, 1.4, bark[0], 8, .03)
    skin(DEER, lambda a, b, c_=0: p + x_ * a * 1.25 + z_ * (b + 11) * 1.15 + look * c_, brown_hide, puff=1)
    for i in range(10):
        q = ring[i * 2]
        stick(q, q + (p - q) * .3, .4, M["rope"], n=5)
    for i in range(3):
        spear((58 + i * 3, -4 + i, 0), (54 + i * 2.6, 6 + i * 2, 52 + 3 * (i % 2)), M["plank"], 1.1)


globals()[who]()
print("built")
finish(out, f"hunter3-{who}-{what}", times, samples)
