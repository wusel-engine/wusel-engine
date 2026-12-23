# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Stone mines for the four peoples of The Settlers III, who have none.
blender -b --python mines3.py -- OUT roman|egyptian|asian|amazon house|frame [times] [samples]"""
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
    """A leaning shaft house of golden blocks with a hoist on its roof; cut sandstone beside it."""
    mats, trim, teeth = egypt()
    sand = material("sand", [(150, 104, 52), (212, 164, 96), (248, 214, 150)], (.5, .5, .5), detail=6, bump=.6, contrast=(.2, .8))
    crag = material("crag", [(70, 44, 20), (146, 98, 48), (206, 156, 92), (240, 204, 144)], (5, 5, 5), detail=8, bump=.12, contrast=(.27, .73))
    teal = [material(f"teal{i}", c, (.6, .6, .6), detail=4, bump=.3) for i, c in enumerate(([(0, 60, 66), (14, 118, 122), (60, 170, 160)], [(8, 50, 96), (20, 92, 150), (60, 140, 190)]))]
    W, D, H, I = 44, 42, 58, 8
    skeleton(3, 3, W - 3, D - 3, (24, 42, H - 1), 3.6, M["beam"], I)
    planks((8, -26, 0), M["plank"], 4)
    door = (0, 9, 27, 29)
    pylon(W, D, H, I, mats, trim, teeth, (door,), band_=teal)
    # the way in: jambs, a lintel, two leaning boards and a floor of planks
    y0, y1 = D - door[2], D - door[1]
    for y in (y0 - 1, y1 + 1):
        beam((-1, y, 0), (2.8, y, 30), 4, mats[1])
    beam((1.8, y0 - 4, 30.5), (1.8, y1 + 4, 30.5), 4.6, trim)
    leaning((2, y0 - 2), trim, 22, 29, 4.6, y1 - y0 + 4)
    boards(((-21, y0 + 1, .6), (1, y0 + 1, .6), (1, y1 - 1, .6), (-21, y1 - 1, .6)), 5, M["brown"], 1, gap=.05)
    # the hoist on the roof
    m = W / 2 + 3
    hoist((m, 12, H + 14), (0, -28, 2), 22, trim, (12, 11, 9), sand, 3.8)
    for k in (-6, 6):
        beam((m + k, 12, H + 2), (m, 9, H + 16), 3.2, trim)
    beam((m, 11, H + 14), (m, 30, H + 3), 3, trim)
    pile((20, -17, 0), sand, (14, 13, 9), ((0, 0, 0), (15.5, 1, 0), (4, 2, 1)), .02)
    boulder((W + 12, 16, 4), (11, 13, 11), crag, seed=5)
    boulder((W + 11, -4, 1), (8, 8, 7), crag, seed=8)


def roman():
    """Masonry with a red roof whose gable carries the hoist; a porch of planks over the way in."""
    wall = material("wall", [(104, 96, 78), (186, 174, 148), (246, 236, 208)], (.6, .6, .6), detail=6, bump=.5)
    clay = straw_colors("clay", [(70, 14, 0), (146, 34, 2), (214, 58, 8), (250, 96, 26)], (.5, .5, .5), .8, 3)
    ridge = material("ridge", [(84, 22, 0), (152, 42, 6), (212, 70, 18)], (.4, .4, .4), bump=.4)
    W, D, H, R = 34, 44, 54, 17
    left, right, far, rear = shaft(0, 0, W, D, 0, H)
    for w in (left, right, far, rear):
        back(w)
    blocks(left, wall, 5, 9, 2, even=.4, gap=.09)
    blocks(right, wall, 5, 9, 2, even=.4, gap=.09, skip=lambda s, t: 11 < s < 23 and 33 < t < 47)
    blocks(far, wall, 6, 10, 2, even=.4, gap=.07)
    blocks(rear, wall, 6, 10, 2, even=.4, gap=.07)
    # corner posts and a belt of timber
    posts(((W + 1, -1), (-1, D + 1)), 0, H, 3.4, M["beam"])
    pale = material("quoin", [(140, 130, 108), (216, 206, 180), (252, 246, 226)], (.6, .6, .6), detail=5, bump=.4)
    for i in range(3 if frame else 9):
        box((.6, .6, i * 5.8), (8.4, 5.4, 5.5) if i % 2 else (5.4, 8.4, 5.5), pale, wear=.8)
    for a, b in (((-2, -2.4, H - 1), (W + 2, -2.4, H - 1)), ((-2.4, -2, H - 1), (-2.4, D + 2, H - 1)), ((-2, -2.2, 30), (W + 2, -2.2, 30))):
        beam(a, b, 2.4, M["beam"])
    skeleton(1, 1, W - 1, D - 1, (26, H - 2), 3.4, M["beam"])
    planks((10, -24, 0), M["plank"], 4)
    # gables on the front right and the rear, boarded
    for y, turn in ((0, 1), (D, -1)):
        n = 8
        for i in range(n):
            m = (i + .5) / n
            top = R * (1 - abs(m - .5) * 2)
            x0, x1 = W * i / n, W * (i + 1) / n
            c = [(x0, y, H), (x1, y, H), (x1, y, H + top + 1), (x0, y, H + top + 1)]
            c = c if turn > 0 else [c[1], c[0], c[3], c[2]]
            boards(c, 1, M["beam"], 1.2)
    k = 6.5 / (W / 2)
    top, f = H + R + 1.5, 6
    a, b = Vector((W / 2, -f, top)), Vector((W / 2, D + f, top))
    for side in (-1, 1):
        v = Vector((side * W / 2 * (1 + k), 0, -R * (1 + k)))
        # the light only grazes the far side: flat tiles there, or each one throws a hard shadow
        tiled(a, b - a, v, 3 if side < 0 else 8, 11, 16, clay, 2.4, (320, 200), 1.2, None, .5, .5, 4, 1 if side < 0 else .12)
        c, d = a + v + Vector((-side * 2, 2, -2)), b + v + Vector((-side * 2, -2, -2))
        beam(c, d, 2.2, M["beam"])
        beam(a + Vector((0, 1, -2.6)), c, 2.4, M["beam"])
    n = 9
    for i in range(n):
        p, q = a + (b - a) * (i / n), a + (b - a) * ((i + 1.12) / n)
        stick(p + Vector((0, 0, .6)), q + Vector((0, 0, 1.1)), 2.0, ridge, 2.4, .1, 9)
    hoist((W / 2, 1, H + R - 5), (0, -21, 0), 13, M["plank"])
    # the way in
    x, y0, y1, h = -18, 13, 35, 27
    for y in (y0, y1):
        beam((x, y, 0), (x, y, h), 4.4, M["beam"])
        beam((x - 14, y - 1, 0), (x, y - 1, 19), 4.2, M["plank"], 2.4)
    beam((x, y0 - 2, h), (x, y1 + 2, h), 2.6, M["beam"])
    boards(((0, y0, 0), (x, y0, 0), (x, y0, h), (0, y0, h + 9)), 5, M["brown"], 1.2)
    boards(((x, y1, 0), (0, y1, 0), (0, y1, h + 9), (x, y1, h)), 5, M["brown"], 1.2)
    mesh("inside", [(-2.4, y0 + 1, 0), (-2.4, y1 - 1, 0), (-2.4, y1 - 1, h), (-2.4, y0 + 1, h)], [(0, 1, 2, 3)], M["dark"])
    tiled((1, y1 + 4, h + 13), (0, y0 - y1 - 8, 0), (x - 6, 0, -15), 5, 6, 9, clay, 2.4, (180, 110), 1.2, None, .5, .5, 4)
    beam((x - 4, y0 - 4, h + 1), (x - 4, y1 + 4, h + 1), 2.2, M["beam"])
    pile((15, -14, 0), pale, (12, 11, 8), ((0, 0, 0), (15.5, 1, 0), (2, 2, 1)), .02)
    beam((W, 2, 34), (W + 20, -2, 6), 4.6, M["plank"], 2.4)
    boulder((-6, 54, 5), (10, 11, 11), seed=3)
    boulder((W + 12, 14, 3), (10, 11, 10), seed=6)
    boulder((W + 6, -16, 1), (7, 6, 6), seed=13)


def asian():
    """A tiled house over a room of stone with the shaft in it; cut blocks below a lean-to."""
    maroon = material("maroon", [(44, 10, 10), (104, 32, 24), (158, 62, 44)], (.6, .6, .06), detail=5, bump=.6)
    tile = straw_colors("tile", [(10, 24, 16), (38, 70, 46), (78, 114, 78), (150, 180, 134)], (.5, .5, .5), .8, 3)
    gold = material("goldwood", [(150, 84, 6), (214, 138, 24), (250, 184, 60)], (.6, .6, .1), detail=4, bump=.4)
    lattice = material("lattice", [(84, 56, 6), (150, 106, 22), (200, 150, 50)], (.6, .6, .1), detail=4, bump=.4)
    ashlar = [material(f"ashlar{i}", c, (.6, .6, .6), detail=6, bump=.6) for i, c in enumerate((
        [(72, 74, 64), (122, 126, 110), (176, 178, 158)], [(90, 94, 84), (156, 160, 142), (218, 218, 200)], [(60, 72, 58), (104, 120, 98), (150, 160, 134)]))]
    white = material("white", [(176, 162, 136), (226, 216, 194), (248, 244, 230)], (.6, .6, .6), detail=5, bump=.3)
    W, D, F, H = 40, 40, 31, 57
    low, high = shaft(0, 0, W, D, 0, F), shaft(0, 0, W, D, F, H)
    hole = (13, 32, 27)
    for n, w in enumerate(low):
        back(w)
        blocks(w, ashlar, 6.2, 10, 1.8, even=.4, gap=.07, skip=(lambda s, t: hole[0] - 1 < s < hole[1] + 1 and t < hole[2] + 1) if n == 0 else None)
    for n, w in enumerate(high):
        timbered(w, 4, white, maroon, lattice, (1, 2) if n == 0 else (2,), (), .0, 2.6)
    posts(((-.8, -.8), (W + .8, -.8), (-.8, D + .8), (W + .8, D + .8)), 0, H + 1, 4.6, maroon)
    for x, y in ((-1, -1), (-1, D + 1), (W + 1, -1)):
        ends((x, y, F), 3.8, maroon)
        for z in (F, H - 2):
            box((x - 1.6, y - 1.6, z - 1), (3, 3, 3), gold, wear=.2)
    skeleton(1, 1, W - 1, D - 1, (F - 2, H - 2), 3, maroon)
    planks((10, -36, 0), M["plank"], 4)
    horned((W / 2, D / 2, 0), W / 2 + 8, H + 1, H + 10, H + 25, 12, tile, maroon, gold, white, (3, 4), 4.6, 2.4, 5)
    # the shaft: a black hole in the left wall between heavy timbers, a ramp of planks
    y0, y1, h = D - hole[1], D - hole[0], hole[2]
    mesh("inside", [(-1.9, y0, 0), (-1.9, y1, 0), (-1.9, y1, h), (-1.9, y0, h)], [(0, 1, 2, 3)], M["dark"])
    for y in (y0 - 1, y1 + 1):
        beam((-3, y, 0), (-3, y, h + 1), 4.4, maroon)
        beam((-19, y, 0), (-3, y, 20), 3.6, lattice, 3)
    beam((-3.4, y0 - 5, h + 1), (-3.4, y1 + 5, h + 1), 4.6, maroon)
    boards(((-23, y0 + 1, .5), (-2, y0 + 1, .5), (-2, y1 - 1, .5), (-23, y1 - 1, .5)), 5, M["brown"], 1.2, gap=.05)
    if not frame:
        box((-15, (y0 + y1) / 2, 1.6), (11, 10, 8), ashlar[1], .06, wear=.9)
    # a lean-to at the right over what is cut
    y, x0, x1 = -19, 13, W + 3
    for x in (x0, x1):
        beam((x, y, 0), (x, y, 19), 3.6, maroon)
        beam((x, y, 19), (x, 0, 27), 2.8, maroon)
    beam((x0 - 3, y, 19), (x1 + 3, y, 19), 3, maroon)
    planked = material("planked", [(46, 8, 10), (116, 28, 26), (176, 62, 48)], (.6, .6, .06), detail=5, bump=.6)
    boards(((x0 - 4, y - 7, 18), (x1 + 4, y - 7, 18), (x1 + 4, 0, 31), (x0 - 4, 0, 31)), 11, planked, 1.5, gap=.08, ragged=.12)
    for t in (.25, .7):
        beam((x0 - 5, (y - 7) * (1 - t), 18 + 13 * t + 1.6), (x1 + 5, (y - 7) * (1 - t), 18 + 13 * t + 1.6), 2, lattice)
    pile((20, -13, 0), ashlar[1], (12, 11, 8), ((0, 0, 0), (13, 1, 0)), .02)
    pile((-9, D + 7, 0), ashlar[1], (11, 11, 8), ((0, 0, 0), (1, 1, 1)), .1)


def amazon():
    """A round tower of slabs between white pillars below a shingled roof; a vaulted way in."""
    bark = [material(f"bark{i}", c, (.6, .6, .06), detail=5, bump=.6) for i, c in enumerate((
        [(96, 40, 8), (170, 84, 26), (226, 134, 56)], [(50, 12, 14), (108, 32, 32), (166, 66, 56)]))]
    rubble = [material(f"rubble{i}", c, (4, 4, 4), detail=5, bump=.1) for i, c in enumerate((
        [(96, 92, 84), (160, 156, 144), (220, 216, 200)], [(86, 76, 62), (140, 126, 106), (200, 186, 162)]))]
    chalk = material("chalk", [(120, 120, 124), (194, 196, 200), (250, 250, 250)], (.5, .5, .5), detail=5, bump=.4)
    slate = straw_colors("slate", [(6, 30, 24), (20, 74, 54), (48, 116, 84), (120, 178, 134)], (.5, .5, .5), .8, 3)
    flat = [material(f"flat{i}", c, (3, 3, 3), detail=5, bump=.1) for i, c in enumerate((
        [(176, 142, 110), (222, 190, 156), (252, 230, 200)], [(140, 104, 78), (188, 148, 116), (226, 190, 156)]))]
    leaf = material("leaf", [(10, 60, 10), (30, 130, 24), (80, 190, 50)], (.6, .6, .6))
    c, r, H = (27, 27), 21, 50
    for z in range(0, 40, 8):
        n = 14
        for k in range(n if few(1 - z / 30) else 0):
            a = 2 * math.pi * (k + .5 * (z // 8 % 2)) / n + .03 * rnd.random()
            box((c[0] + (r - 1.6) * math.cos(a), c[1] + (r - 1.6) * math.sin(a), z), (4 + rnd.random(), 2 * math.pi * r / n - .7, 7.3), flat[int(rnd.random() * 2)], a, wear=1.0)
    ring_ = [(c[0] + (r - 1.6) * math.cos(math.pi * k / 14), c[1] + (r - 1.6) * math.sin(math.pi * k / 14), z) for z in (0, 48) for k in range(28)]
    mesh("inside", ring_, [(k, (k + 1) % 28, 28 + (k + 1) % 28, 28 + k) for k in range(28)], M["dark"])
    # pillars of white stones, a timber gallery on them
    for i in range(8):
        a = 2 * math.pi * (i + .5) / 8 + .2
        for k in range(6):
            if few(.8 - .2 * k):
                w = 6.4 if k % 2 else 5.0
                box((c[0] + (r + 1.2) * math.cos(a), c[1] + (r + 1.2) * math.sin(a), k * 6), (5, w, 5.7), chalk, a, wear=.7)
        for k in range(0 if STATE["frame"] else 3):
            stone((c[0] + (r + 4) * math.cos(a + k * .06), c[1] + (r + 4) * math.sin(a + k * .06), 1 + k), (1.6, 1.6, 2), leaf)
        beam((c[0] + (r + 1.4) * math.cos(a), c[1] + (r + 1.4) * math.sin(a), 36), (c[0] + (r + 2.6) * math.cos(a), c[1] + (r + 2.6) * math.sin(a), H + 1), 3, bark[1], turn=a)
    hoop(c, r + 2, 36.5, 1.7, bark[1])
    hoop(c, r + 2.4, H - 1, 1.5, bark[1])
    for i in range(0 if STATE["frame"] else 30):
        a = 2 * math.pi * i / 30
        stick((c[0] + (r + .8) * math.cos(a), c[1] + (r + .8) * math.sin(a), 37), (c[0] + (r + 1.6) * math.cos(a), c[1] + (r + 1.6) * math.sin(a), H - 1), .8, bark[0], n=6)
    scales(c, H + 1, r + 8, 31, 8, 40, slate, (bark[1], bark[0]), 7, -3.0, .2, 1.4, bark[1], 1.6)
    hoop(c, 4.0, H + 27, 1.0, bark[1], 14)
    for i in range(6):
        a = i * 1.047
        stick((c[0] + 1.6 * math.cos(a), c[1] + 1.6 * math.sin(a), H + 24), (c[0] + 2.4 * math.cos(a), c[1] + 2.4 * math.sin(a), H + 35 + rnd.random() * 3), 1.3, bark[i % 2], n=7)
    # the vaulted way in, open to the front left, black inside
    y0, y1, tall, deep = 6, 38, 30, 24
    arch = lambda x, k=0: [(x, (y0 + y1) / 2 - ((y1 - y0) / 2 + k) * math.cos(math.pi * i / 12), (tall + k) * math.sin(math.pi * i / 12) ** .62) for i in range(13)]
    for x, k, w, b in ((-deep - 1.5, 0, 2.2, 1), (-deep + .6, 1.8, 2.0, 0), (-deep / 2 - 1, 1.6, 1.5, 1), (-deep / 2 + 1.6, 1.4, 1.4, 0), (0, 1.4, 1.8, 1)):
        curve(arch(x, k), w, bark[b], 9)
    q = arch(0)
    for i in range(12):
        p, s_ = Vector(q[i]), Vector(q[i + 1])
        for j in range(5 if few(.3) else 0):
            d = s_ - p
            o = stone(p + d * .5 + Vector((-deep * (j + .5 + .4 * (i % 2 - .5)) / 5, 0, 0)), (deep / 5 * .56, 1.8, d.length * .56), chalk if i in (0, 11) else flat[(i + j) % 2])
            o.rotation_euler = (math.atan2(-d.y, d.z), 0, 0)
    hole = [(-deep + 5, (y0 + y1) / 2 + ((y1 - y0) / 2 - 1) * math.cos(math.pi * i / 10), (tall - 1) * math.sin(math.pi * i / 10) ** .62) for i in range(11)]
    mesh("inside", hole, [tuple(range(11))], M["dark"])
    boards(((-deep - 14, 15, .5), (-deep + 4, 15, .5), (-deep + 4, 29, .5), (-deep - 14, 29, .5)), 4, M["brown"], 1.2, gap=.06)
    if not frame:
        box((-deep - 6, 22, 1.6), (10, 11, 8), flat[0], .05, wear=1.2)
    planks((22, -20, 0), M["plank"], 4)
    # cut blocks against the tower
    pile((25, -9, 0), flat[0], (12, 11, 8), ((0, 0, 0), (13, 3, 0), (5, 2, 1)), .1)


globals()[who]()
print("built")
finish(out, f"mine3-{who}-{what}", times, samples, dict(roman=1.1, egyptian=1.12, asian=1.02, amazon=1.1)[who])
