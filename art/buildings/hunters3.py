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
    mats, trim, teeth = egypt()
    straw = [material(f"reed{i}", c, (.6, .6, .1), bump=.4) for i, c in enumerate((
        [(130, 90, 0), (200, 154, 4), (240, 200, 34)], [(104, 64, 0), (174, 122, 0), (220, 172, 16)]))]
    W, D, H, I = 48, 46, 43, 6
    skeleton(3, 3, W - 3, D - 3, (H - 1,), 4, M["beam"], I)
    planks((10, -28, 0), M["plank"], 4)
    door = (1, 19, 35, 27)
    pylon(W, D, H, I, mats, trim, teeth, (door,))
    for x in (door[1] - 1, door[2] + 1):
        beam((x, -1, 0), (x, 2.6, 28), 4, mats[1])
    beam((door[1] - 4, 1.6, 28.5), (door[2] + 4, 1.6, 28.5), 4.4, mats[1])
    # the reeds at the left and the skin that hangs there
    x, y0, y1, h = -20, 4, 41, 32
    for y in (y0, y1):
        beam((x, y, 0), (x, y, h), 3.6, M["red"])
        beam((x - 1, y, h - 1), (6, y, h + 6), 3, M["red"])
    beam((x - 1, y0 - 3, h), (x - 1, y1 + 3, h), 3.2, M["red"])
    reeds((5, y0 - 2, h + 9), (0, y1 - y0 + 4, 0), (-27, 0, -8), 12, straw, 1.05)
    at = lambda a, b, c=0: Vector((x - 3.2 - c, (y0 + y1) / 2 - a, h - 1 + b))
    skin(PAW, lambda a, b, c=0: at(a * 1.35, b * .86, c), leopard)
    horns((I - 4, D / 2, H + 10), 1.75, M["bone"])
    spear((42, -8, 0), (41, 5, 48), M["plank"], .9)
    spear((47, -8, 0), (45, 5, 44), M["plank"], 1.0)
    bow((2, -9, 0), (.75, -.66, 0), (0, .24, 1), 36, M["beam"], 2.2)


def asian():
    """A low house with shingles and blue posts; a tiger's skin on a frame of bamboo before it."""
    batten = material("batten", [(56, 10, 10), (112, 30, 22), (164, 60, 40)], (.6, .6, .06), detail=5, bump=.6)
    blue = material("post", [(70, 30, 8), (136, 68, 22), (194, 110, 48)], (.6, .6, .06), detail=5, bump=.6)
    shingle = straw_colors("shingle", [(26, 30, 22), (78, 86, 60), (128, 136, 98), (192, 196, 150)], (.5, .5, .5), .8, 3)
    bamboo = material("bamboo", [(150, 96, 10), (222, 164, 40), (250, 208, 90)], (.6, .6, .1), detail=4, bump=.4)
    wall = [material(f"wall{i}", c, (.6, .6, .6), detail=6, bump=.5) for i, c in enumerate((
        [(130, 112, 76), (204, 184, 136), (244, 230, 186)], [(104, 90, 62), (172, 152, 110), (222, 204, 160)]))]
    W, D, H, R = 38, 46, 40, 25
    for n, w in enumerate(shaft(0, 0, W, D, 0, H)):
        back(w)
        if n in (0, 2):
            blocks(w, wall, 5.6, 9, 1.8, even=.4, gap=.08, skip=(lambda s, t: 18 < s < 32 and t < 30) if n == 0 else None)
        else:
            blocks([w[0], w[1], Vector(w[1]) + Vector((0, 0, 16)), Vector(w[0]) + Vector((0, 0, 16))], wall, 5.6, 9, 1.8, even=.4, gap=.08)
            boards([Vector(w[0]) + Vector((0, 0, 16)), Vector(w[1]) + Vector((0, 0, 16)), w[2], w[3]], 8, M["brown"], 1.3)
    posts(((-1, -1), (W + 1, -1), (-1, D + 1), (W + 1, D + 1)), 0, H - 3, 5, blue)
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
    bend = lambda s, t: -6.5 * 4 * t * (1 - t) * .8 + 7 * abs(2 * s - 1) ** 3
    a, b = Vector((W / 2, -f, top)), Vector((W / 2, D + f, top))
    for side in (-1, 1):
        v = Vector((side * W / 2 * k, 0, -R * k * .92))
        tiled(a, b - a, v, 3 if side < 0 else 8, 8, 13, shingle, 1.6, (270, 120), 1.2, bend, 0, .2)
        m = (b - a).cross(v).normalized()
        m = -m if m.z < 0 else m
        for t in (.98,):
            q = [a + (b - a) * s + v * t + m * (bend(min(max(s, 0), 1), t) + 3.0) for s in (-.05, .1, .3, .5, .7, .9, 1.05)]
            curve(q, 1.15, batten, 7, .06)
        for s in (0, 1):
            curve([a + (b - a) * s + v * t + m * (bend(s, t) + 1.6) for t in (0, .25, .5, .75, 1.05)], 2.2, M["beam"], 8)
    q = [a + (b - a) * s + Vector((0, 0, bend(min(max(s, 0), 1), 0) + 2 + (4 if s < 0 or s > 1 else 0))) for s in (-.1, .02, .2, .5, .8, .98, 1.1)]
    curve(q, 2.9, blue)
    # the skin of a tiger in its frame
    x, y0, y1, z = -27, -8, 34, 39
    for y in (y0, y1):
        stick((x, y, 0), (x, y, z + 5), 2.8, M["brown"], 2.5, .08, cut=M["cut"])
    for h in (5, z):
        stick((x - .8, y0 - 4, h), (x - .8, y1 + 4, h), 2.4, M["brown"], 2.2, .08, cut=M["cut"])
    skin(PAW, lambda a, b, c=0: Vector((x - 1.6 - c, y1 - 2 + b * 1.04, 22 + a * 1.75)), tiger)
    for y, h in ((y0, 9), (y0, 35), (y1, 9), (y1, 35)):
        stick((x - .6, y, h), (x - .6, y + (7 if y == y0 else -7), h + (3 if h < 20 else -3)), .5, M["rope"], n=5)
    horns((W / 2, -10, H + 8), 1.7, M["bone"], (1, 0, 0), (0, -1, 0), [(1, 0), (4, 1.6), (6.4, 5), (6.6, 9), (5, 12)])
    crimson = material("crimson", [(120, 4, 4), (210, 24, 16)], (.5, .5, .5))
    quiver((29, -9, 0), (0, .3, 1), M["plank"], crimson, 20)
    bow((13, -10, 0), (-.7, .7, 0), (0, .2, 1), 36, M["plank"], 2.2)


def amazon():
    """A round hut below sewn skins, tusks beside the way in, a skin in a hoop."""
    bark = [material(f"bark{i}", c, (.6, .6, .06), detail=5, bump=.6) for i, c in enumerate((
        [(70, 26, 10), (138, 64, 30), (196, 108, 60)], [(56, 18, 12), (112, 44, 28), (170, 82, 54)]))]
    straw = [material(f"straw{i}", c, (.6, .6, .1), detail=4, bump=.5) for i, c in enumerate((
        [(130, 80, 10), (206, 146, 40), (244, 196, 84)], [(100, 56, 8), (176, 114, 30), (226, 166, 60)]))]
    loam = material("loam", [(130, 100, 64), (196, 164, 116), (232, 208, 160)], (.6, .6, .6), detail=6, bump=.6)
    pale = material("rubble", [(110, 104, 92), (176, 170, 154), (232, 226, 208)], (4, 4, 4), detail=5, bump=.1)
    leaf = material("leaf", [(10, 60, 10), (30, 130, 24), (80, 190, 50)], (.6, .6, .6))
    crimson = material("crimson", [(110, 8, 8), (196, 26, 20)], (.5, .5, .5))
    c, r, H = (27, 27), 23, 48
    n = 32
    v = [(c[0] + (r - .5) * math.cos(2 * math.pi * i / n), c[1] + (r - .5) * math.sin(2 * math.pi * i / n), z) for z in (0, H) for i in range(n)]
    mesh("wall", v, [(i, (i + 1) % n, n + (i + 1) % n, n + i) for i in range(n)], loam, True)
    door = math.radians(205)
    near = lambda a, w: abs((a - door + math.pi) % (2 * math.pi) - math.pi) < w
    cobbles(c, r + 1, r, 0, 17, pale, 7, wide=1.4, skip=lambda a, z: near(a, .42))
    ribs(c, r + 2.5, r + 1, 0, H + 1, 12, bark, 2.0, 2.0, .1, skip=lambda a: near(a, .3))
    hoop(c, r + 1.4, H - 1, 1.6, bark[0])
    for i in range(0 if frame else 34):
        a = 2 * math.pi * i / 34
        stone((c[0] + (r + 2.6) * math.cos(a), c[1] + (r + 2.6) * math.sin(a), H - 4 - rnd.random() * 2), (1.8, 1.8, 2.4), crimson if i % 4 == 0 else leaf)
    # the roof: skins sewn together, a skirt of straw below them
    cone(c, H + 1, r + 7, 13, 0, 60, bark[0], straw, bulge=1, over=4)
    R, Z0, Z1 = r + 4, H + 5, H + 31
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
    y0, y1, x, z = -37, -4, 35, 37
    if frame:
        return
    # a crooked frame of branches, tied at its corners, in the light from the left
    post_ = [((x, y0, 0), (x + 3, y0 + 2, z + 5)), ((x, y1, 0), (x + 3, y1 - 2, z + 4)), ((x - .6, y0 - 4, 5), (x - .6, y1 + 4, 7)), ((x + 2.4, y0 - 3, z + 1), (x + 2.4, y1 + 4, z - 1))]
    for i, (a, b) in enumerate(post_):
        stick(a, b, 2.4, bark[i // 2], 2.1, .22, cut=M["cut"])
    for q in ((x, y0, 6), (x, y1, 7), (x + 2, y0 + 2, z + 1), (x + 2, y1 - 2, z - 1)):
        stone(q, (3.4, 3.4, 2.6), M["rope"])
    skin(PAW, lambda a, b, c_=0: Vector((x + .6 + (b + 34) * .06 - c_, (y0 + y1) / 2 - a * 1.12, z - 1 + b * .88)), leopard)
    for i in range(2):
        spear((-10 - i * 2, 40 + i * 5, 0), (0 - i, 38 + i * 4, 56 + 4 * i), M["plank"], 1.4)


globals()[who]()
print("built")
finish(out, f"hunter3-{who}-{what}", times, samples, 1.12)
