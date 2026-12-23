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
    """A leaning shaft house of golden blocks with a hoist on its roof; blocks of limestone beside it."""
    mats, trim, teeth = egypt()
    lime = material("lime", [(150, 126, 92), (208, 184, 142), (244, 228, 192)], (.6, .6, .6), detail=5, bump=.35, contrast=(.2, .8))
    W, D, H, I = 42, 40, 56, 7
    skeleton(3, 3, W - 3, D - 3, (24, 42, H - 1), 3.6, M["beam"], I)
    planks((8, -22, 0), M["plank"], 4)
    door = (0, 9, 25, 27)
    pylon(W, D, H, I, mats, trim, teeth, (door,))
    # the way in: jambs, a lintel, two leaning boards and a floor of planks
    y0, y1 = D - door[2], D - door[1]
    for y in (y0 - 1, y1 + 1):
        beam((-1, y, 0), (2.6, y, 28), 4, mats[1])
    beam((1.6, y0 - 4, 28.5), (1.6, y1 + 4, 28.5), 4.4, mats[1])
    leaning((2, y0 - 2), trim, 21, 27, 4.4, y1 - y0 + 4)
    boards(((-20, y0 + 1, .4), (1, y0 + 1, .4), (1, y1 - 1, .4), (-20, y1 - 1, .4)), 6, M["brown"], 1, gap=.05)
    # the hoist on the roof
    m = W / 2 + 4
    hoist((m, 12, H + 13), (0, -26, 2), 19, trim, (12, 11, 9), lime, 3.6)
    for k in (-6, 6):
        beam((m + k, 12, H + 2), (m, 9, H + 15), 3, trim)
    beam((m, 11, H + 13), (m, 30, H + 3), 3, M["plank"])
    pile((18, -13, 0), lime, (14, 13, 9.5), ((0, 0, 0), (16, 1, 0), (3, 3, 1)), .02)
    boulder((-3, D + 9, 5), (12, 12, 13), seed=3)
    boulder((W + 8, 14, 4), (12, 13, 12), seed=5)
    boulder((W + 10, -8, 1), (9, 8, 8), seed=8)
    boulder((-8, -9, 1), (7, 7, 6), seed=11)


def roman():
    """Masonry with a red roof whose gable carries the hoist; a porch of planks over the way in."""
    wall = material("wall", [(96, 86, 66), (164, 150, 120), (226, 212, 178)], (.6, .6, .6), detail=6, bump=.5)
    clay = straw_colors("clay", [(74, 18, 0), (124, 32, 2), (178, 50, 6), (232, 80, 18)], (.5, .5, .5), .8, 3)
    ridge = material("ridge", [(84, 22, 0), (152, 42, 6), (212, 70, 18)], (.4, .4, .4), bump=.4)
    W, D, H, R = 34, 36, 53, 17
    left, right, far, rear = shaft(0, 0, W, D, 0, H)
    for w in (left, right, far, rear):
        back(w)
    blocks(left, wall, 6, 10, 2, even=.4, gap=.07)
    blocks(right, wall, 6, 10, 2, even=.4, gap=.07, skip=lambda s, t: 11 < s < 23 and 33 < t < 47)
    blocks(far, wall, 6, 10, 2, even=.4, gap=.07)
    blocks(rear, wall, 6, 10, 2, even=.4, gap=.07)
    # corner posts and a belt of timber
    posts(((-1, -1), (W + 1, -1), (-1, D + 1)), 0, H, 3.4, M["beam"])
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
        tiled(a, b - a, v, 3 if side < 0 else 8, 6, 12, clay, 1.8, (260, 110), 1.3)
        c, d = a + v + Vector((-side * 2, 2, -2)), b + v + Vector((-side * 2, -2, -2))
        beam(c, d, 2.2, M["beam"])
        beam(a + Vector((0, 1, -2.6)), c, 2.4, M["beam"])
    n = 9
    for i in range(n):
        p, q = a + (b - a) * (i / n), a + (b - a) * ((i + 1.12) / n)
        stick(p + Vector((0, 0, .6)), q + Vector((0, 0, 1.1)), 2.0, ridge, 2.4, .1, 9)
    hoist((W / 2, 1, H + R - 5), (0, -21, 0), 13, M["plank"])
    # the way in
    x, y0, y1, h = -20, 5, 30, 27
    for y in (y0, y1):
        beam((x, y, 0), (x, y, h), 4.4, M["beam"])
        beam((x - 14, y - 1, 0), (x, y - 1, 19), 4.2, M["plank"], 2.4)
    beam((x, y0 - 2, h), (x, y1 + 2, h), 2.6, M["beam"])
    boards(((0, y0, 0), (x, y0, 0), (x, y0, h), (0, y0, h + 9)), 5, M["brown"], 1.2)
    boards(((x, y1, 0), (0, y1, 0), (0, y1, h + 9), (x, y1, h)), 5, M["brown"], 1.2)
    mesh("inside", [(-2.4, y0 + 1, 0), (-2.4, y1 - 1, 0), (-2.4, y1 - 1, h), (-2.4, y0 + 1, h)], [(0, 1, 2, 3)], M["dark"])
    boards(((x - 5, y1 + 4, h - 2), (x - 5, y0 - 4, h - 2), (1, y0 - 4, h + 11), (1, y1 + 4, h + 11)), 8, M["plank"], 1.6, gap=.06, ragged=.14)
    pile((15, -14, 0), M["block"], (14, 13, 10), ((0, 0, 0), (15.5, 1, 0), (2, 2, 1)), .02)
    beam((W, 2, 34), (W + 20, -2, 6), 4.6, M["plank"], 2.4)
    boulder((-6, 45, 6), (11, 13, 13), seed=3)
    boulder((W + 11, 9, 4), (13, 14, 13), seed=6)
    boulder((W + 14, -12, 1), (10, 8, 8), seed=8)
    boulder((-9, -8, 2), (8, 7, 7), seed=13)


def asian():
    """A pavilion of poles over a stone room on stilts; blocks below a lean-to, a sign at the way."""
    post = material("post", [(92, 24, 6), (168, 62, 18), (228, 108, 44)], (.6, .6, .06), detail=5, bump=.7)
    maroon = material("maroon", [(40, 8, 6), (84, 26, 16), (126, 48, 28)], (.6, .6, .06), detail=5, bump=.7)
    pole = [material(f"pole{i}", c, (.6, .6, .08), detail=4, bump=.5) for i, c in enumerate((
        [(150, 74, 0), (226, 132, 10), (255, 176, 40)], [(120, 50, 0), (200, 100, 6), (240, 150, 24)]))]
    under = material("under", [(20, 4, 2), (60, 16, 8)], (.6, .6, .6))
    tile = straw_colors("tile", [(22, 30, 24), (66, 84, 64), (112, 132, 102), (178, 192, 152)], (.5, .5, .5), .8, 3)
    gold = material("goldwood", [(170, 90, 6), (232, 148, 28), (255, 194, 70)], (.6, .6, .1), detail=4, bump=.4)
    ashlar = [material(f"ashlar{i}", c, (.6, .6, .6), detail=6, bump=.5) for i, c in enumerate((
        [(72, 74, 64), (122, 126, 110), (176, 178, 158)], [(86, 92, 80), (146, 152, 132), (212, 212, 190)], [(60, 72, 58), (104, 120, 98), (150, 160, 134)]))]
    W, D, F, H = 32, 32, 34, 60
    low, high = shaft(1, 1, W - 1, D - 1, 0, F), shaft(0, 0, W, D, F, H)
    for n, w in enumerate(low):
        back(w)
        boards(w, 8, maroon, 1.4)
    for n, w in enumerate(high):
        back(w)
        blocks(w, ashlar, 5.8, 9.5, 1.8, even=.4, gap=.07, skip=(lambda s, t: 11 < s < 21 and 7 < t < 18) if n == 1 else None)
    posts(((-.6, -.6), (W + .6, -.6), (-.6, D + .6), (W + .6, D + .6)), 0, H + 1, 4, post)
    for x, y in ((-1, -1), (-1, D + 1), (W + 1, -1)):
        ends((x, y, F), 3.2, post)
        ends((x, y, H - 1), 2.8, post, 2)
    for z in (F, H):
        for a, b in (((-1.6, -1, z), (-1.6, D + 1, z)), ((-1, -1.6, z), (W + 1, -1.6, z)), ((W + 1.6, -1, z), (W + 1.6, D + 1, z)), ((-1, D + 1.6, z), (W + 1, D + 1.6, z))):
            beam(a, b, 2.6, post)
    skeleton(1, 1, W - 1, D - 1, (F - 2, H - 2), 3, post)
    planks((10, -34, 0), M["plank"], 4)
    # the pavilion: four slopes of poles, thick hips that turn up
    m, z1 = W / 2, H + 23
    tiled_pavilion((m, D / 2, 0), W / 2 + 9, H, z1, 2.5, 7, 4.2, tile, maroon, gold, 5, 6)
    beam((m, D / 2, z1 - 2), (m, D / 2, z1 + 7), 3.4, post)
    # the way in at the left
    x, y0, y1, h = -19, 4, 28, 23
    for y in (y0, y1):
        beam((x, y, 0), (x, y, h + 1), 3.6, post)
        ends((x, y, h), 2.6, post, 2)
        beam((x, y, h), (0, y, h + 9), 2.4, post)
    beam((x, y0 - 3, h), (x, y1 + 3, h), 2.6, post)
    blocks(((x, y0, 0), (0, y0, 0), (0, y0, 17), (x, y0, 15)), ashlar, 5.8, 9, 1.6, even=.4, gap=.07)
    back(((x, y0 + .5, 0), (0, y0 + .5, 0), (0, y0 + .5, h + 8), (x, y0 + .5, h)))
    boards(((0, y1, 0), (x, y1, 0), (x, y1, h), (0, y1, h + 8)), 6, maroon, 1.4)
    mesh("inside", [(-1.4, y0, 0), (-1.4, y1, 0), (-1.4, y1, h + 6), (-1.4, y0, h + 6)], [(0, 1, 2, 3)], M["dark"])
    tiled((2, y0 - 5, h + 13), (0, y1 - y0 + 10, 0), (x - 9, 0, -13), 5, 6, 8, tile, 1.5, (170, 80), 1.0, lambda s, t: -2.5 * 4 * t * (1 - t) + 2 * abs(2 * s - 1) ** 3)
    for y in (y0 - 5, y1 + 5):
        curve([(2 + (x - 9) * t, y, h + 14.6 - 13 * t - 2.5 * 4 * t * (1 - t) + 2) for t in (0, .25, .5, .75, 1.06)], 1.7, maroon)
    curve([(x - 7.4, y, h - .6 + 2 * abs(2 * (y - y0) / (y1 - y0) - 1) ** 3) for y in (y0 - 4, y0 + 4, (y0 + y1) / 2, y1 - 4, y1 + 4)], 1.1, gold)
    # a lean-to at the right with what is cut
    y, x0, x1 = -19, 9, W + 1
    for x in (x0, x1):
        beam((x, y, 0), (x, y, 19), 3.2, post)
        beam((x, y, 19), (x, 0, 27), 2.4, post)
    beam((x0 - 3, y, 19), (x1 + 3, y, 19), 2.6, post)
    poles((x0 - 3, 0, 31), (x1 + 3, 0, 31), (x0 - 3, y - 4, 20), (x1 + 3, y - 4, 20), 9, pole, under, 1.25, 2, 2)
    pile((15, -13, 0), M["block"], (11, 11, 8), ((0, 0, 0), (12, 1, 0)), .02)
    pile((8, -28, 0), M["block"], (12, 11, 8.5), ((0, 0, 0),), .06)
    sign((-38, 20, 0), post, maroon)
    boulder((-8, 45, 6), (11, 13, 14), seed=3)
    boulder((W + 14, 14, 4), (12, 13, 12), seed=5)
    boulder((W + 14, -8, 1), (9, 8, 8), seed=8)


def amazon():
    """A round tower of rubble between bent ribs below a roof of stone slabs; a vaulted way in."""
    bark = [material(f"bark{i}", c, (.6, .6, .06), detail=5, bump=.6) for i, c in enumerate((
        [(110, 44, 10), (190, 92, 30), (238, 146, 66)], [(56, 14, 14), (112, 34, 30), (160, 62, 50)]))]
    rubble = [material(f"rubble{i}", c, (4, 4, 4), detail=5, bump=.1) for i, c in enumerate((
        [(130, 126, 116), (190, 186, 172), (240, 236, 220)], [(110, 102, 88), (166, 156, 136), (220, 210, 186)]))]
    slate = straw_colors("slate", [(18, 40, 36), (54, 92, 82), (104, 142, 126), (176, 202, 182)], (.5, .5, .5), .8, 3)
    flat = [material(f"flat{i}", c, (3, 3, 3), detail=5, bump=.1) for i, c in enumerate((
        [(150, 118, 90), (212, 180, 146), (248, 226, 196)], [(124, 96, 74), (186, 152, 122), (232, 204, 172)]))]
    slab = [material(f"slab{i}", c, (.5, .5, .1), detail=5, bump=.5) for i, c in enumerate((
        [(80, 84, 88), (138, 144, 146), (196, 202, 200)], [(64, 70, 66), (112, 120, 112), (168, 174, 160)]))]
    blue, crimson = material("blue", [(20, 24, 120), (50, 54, 190)], (.5, .5, .5)), material("crimson", [(110, 8, 8), (176, 26, 20)], (.5, .5, .5))
    any_ = lambda: rubble[int(rnd.random() * 2)]
    c, r, H = (25, 25), 20, 49
    n = len(bpy.data.objects)
    cobbles(c, r, r - 1.5, 0, H - 9, flat[0], 6.4, wide=2.0)
    for k in (-.085, .085):
        ribs(c, r + 3.5, r + .6, 0, H - 8, 10, bark, 1.9, 2.4, .2 + k)
    for z in (H - 9, H):
        hoop(c, r + 1.6, z, 1.5, bark[0])
    zigzag(c, r + 1.2, H - 8, H - .5, 15, blue, crimson)
    scales(c, H + 1, r + 5, 26, 7, 38, slate, bark, 9, 3, .16, 1.6, bark[1])
    hoop(c, 2.6, H + 25, 1.2, bark[1], 10)
    for i in range(5):
        a = i * 1.257
        stick((c[0] + 1.4 * math.cos(a), c[1] + 1.4 * math.sin(a), H + 22), (c[0] + 1.8 * math.cos(a), c[1] + 1.8 * math.sin(a), H + 32 + rnd.random() * 3), 1.3, bark[0], n=7)
    # the vaulted way in, open to the front left
    y0, y1, x1 = 8, 34, 8
    for k, x in enumerate((-17, -8.5, 0)):
        q = [(x, y0 + (y1 - y0) * (.5 - .5 * math.cos(math.pi * i / 10)), 25 * math.sin(math.pi * i / 10) ** .75) for i in range(11)]
        curve(q, 2.2 if k == 0 else 1.6, bark[k % 2])
        if k < 2:
            for i in range(10):
                p, s_ = Vector(q[i]), Vector(q[i + 1])
                g = 3
                for j in range(g if few(.3) else 0):
                    a = p + (s_ - p) * .5 + Vector((8.5 * (j + .5) / g, 0, 0))
                    o = stone(a, (1.7 + .2, 2.9, (s_ - p).length * .56), any_())
                    d = s_ - p
                    o.rotation_euler = (math.atan2(-d.y, d.z), 0, 0)
    planks((22, -20, 0), M["plank"], 4)
    m = (y0 + y1) / 2
    mesh("inside", [(1, m + 12 * math.cos(math.pi * i / 8), 23 * math.sin(math.pi * i / 8)) for i in range(9)], [tuple(range(9))], M["dark"])
    pile((30, -11, 0), rubble[0], (13, 12, 9), ((0, 0, 0), (13, 2, 0), (5, 1, 1)), .1)
    pile((-4, -3, 0), rubble[0], (12, 11, 8.5), ((0, 0, 0),), .3)


globals()[who]()
print("built")
finish(out, f"mine3-{who}-{what}", times, samples)
