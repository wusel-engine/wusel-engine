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
    white = material("white", [(150, 138, 116), (206, 196, 172), (238, 232, 212)], (.6, .6, .6), detail=5, bump=.3)
    W, D, F, H = 35, 36, 33, 56
    low, high = shaft(0, 0, W, D, 0, F), shaft(1, 1, W - 1, D - 1, F, H)
    for n, w in enumerate(low):
        back(w)
        blocks(w, ashlar, 6.4, 10.5, 1.8, even=.4, gap=.07, skip=(lambda s, t: 8 < s < 27 and t < 28) if n == 0 else None)
    for n, w in enumerate(high):
        back(w, maroon, .2)
        # plaster between timbers
        at = pane(*w)
        for i in range(3):
            c = [at(s_, t) for s_, t in ((i / 3 + .05, .1), ((i + 1) / 3 - .03, .1), ((i + 1) / 3 - .03, .92), (i / 3 + .05, .92))]
            if n < 2 and i == 1:
                back(c, M["dark"], -.4)
                for k in range(1, 3):
                    beam(c[0].lerp(c[1], k / 3), c[3].lerp(c[2], k / 3), 1.1, gold)
                beam(c[0].lerp(c[3], .5), c[1].lerp(c[2], .5), 1.1, gold)
            elif few(.3):
                boards(c, 1, white, .8, gap=0)
    posts(((-.6, -.6), (W + .6, -.6), (-.6, D + .6), (W + .6, D + .6)), 0, H + 1, 4.6, post)
    for x, y in ((-1, -1), (-1, D + 1), (W + 1, -1)):
        ends((x, y, F), 3.8, post)
    for z in (F, H - 1):
        for a, b in (((-1.6, -1, z), (-1.6, D + 1, z)), ((-1, -1.6, z), (W + 1, -1.6, z)), ((W + 1.6, -1, z), (W + 1.6, D + 1, z)), ((-1, D + 1.6, z), (W + 1, D + 1.6, z))):
            beam(a, b, 3.2, post)
    skeleton(1, 1, W - 1, D - 1, (F - 2, H - 2), 3, post)
    planks((10, -34, 0), M["plank"], 4)
    m, z1 = W / 2, H + 19
    tiled_pavilion((m, D / 2, 0), W / 2 + 9, H, z1, 3, 6, 4.4, tile, maroon, post, 4.5, 6)
    box((m, D / 2, z1 - 1), (6, 6, 4), maroon)
    box((m, D / 2, z1 + 3), (3.6, 3.6, 4), gold)
    # the shaft: a black hole in the left wall between heavy timbers, a ramp of planks
    y0, y1, h = 9, 28, 27
    mesh("inside", [(-1.9, y0, 0), (-1.9, y1, 0), (-1.9, y1, h), (-1.9, y0, h)], [(0, 1, 2, 3)], M["dark"])
    for y in (y0 - 1, y1 + 1):
        beam((-3, y, 0), (-3, y, h + 1), 4.4, post)
        beam((-20, y, 0), (-3, y, 20), 3.8, post, 3)
    beam((-3.4, y0 - 5, h + 1), (-3.4, y1 + 5, h + 1), 4.6, post)
    boards(((-22, y0 + 1, .5), (-2, y0 + 1, .5), (-2, y1 - 1, .5), (-22, y1 - 1, .5)), 6, M["brown"], 1.2, gap=.05)
    box((-15, (y0 + y1) / 2, 1.6), (11, 10, 8), M["block"], .06, wear=.9)
    # a lean-to at the right over what is cut
    y, x0, x1 = -20, 8, W + 1
    for x in (x0, x1):
        beam((x, y, 0), (x, y, 20), 3.8, post)
        beam((x, y, 20), (x, 0, 29), 2.8, post)
    beam((x0 - 3, y, 20), (x1 + 3, y, 20), 3, post)
    tiled((x0 - 4, 0, 32), (x1 - x0 + 8, 0, 0), (0, y - 6, -13), 5, 5, 8, tile, 1.4, (160, 80), 1.0, lambda s, t: -2 * 4 * t * (1 - t) + 2 * abs(2 * s - 1) ** 3, 0, .24)
    for x in (x0 - 4, x1 + 4):
        curve([(x, (y - 6) * t, 34.6 - 13 * t - 2 * 4 * t * (1 - t)) for t in (0, .25, .5, .75, 1.06)], 1.9, maroon)
    pile((16, -13, 0), M["block"], (12, 12, 9), ((0, 0, 0), (13, 1, 0)), .02)
    pile((6, -30, 0), M["block"], (13, 12, 9.5), ((0, 0, 0),), .06)
    sign((-34, 36, 0), post, maroon)
    boulder((-2, 46, 7), (13, 13, 15), seed=3)
    boulder((W + 13, 14, 5), (13, 14, 14), seed=5)
    boulder((W + 15, -9, 2), (10, 9, 10), seed=8)
    boulder((-9, -12, 2), (8, 8, 8), seed=13)


def amazon():
    """A round tower of rubble between bent ribs below a roof of stone slabs; a vaulted way in."""
    bark = [material(f"bark{i}", c, (.6, .6, .06), detail=5, bump=.6) for i, c in enumerate((
        [(110, 44, 10), (190, 92, 30), (238, 146, 66)], [(56, 14, 14), (112, 34, 30), (160, 62, 50)]))]
    rubble = [material(f"rubble{i}", c, (4, 4, 4), detail=5, bump=.1) for i, c in enumerate((
        [(96, 92, 84), (160, 156, 144), (220, 216, 200)], [(92, 86, 74), (148, 140, 122), (206, 198, 176)]))]
    slate = straw_colors("slate", [(10, 34, 26), (34, 82, 60), (72, 126, 92), (136, 180, 138)], (.5, .5, .5), .8, 3)
    flat = [material(f"flat{i}", c, (3, 3, 3), detail=5, bump=.1) for i, c in enumerate((
        [(150, 118, 90), (212, 180, 146), (248, 226, 196)], [(124, 96, 74), (186, 152, 122), (232, 204, 172)]))]
    slab = [material(f"slab{i}", c, (.5, .5, .1), detail=5, bump=.5) for i, c in enumerate((
        [(80, 84, 88), (138, 144, 146), (196, 202, 200)], [(64, 70, 66), (112, 120, 112), (168, 174, 160)]))]
    blue, crimson = material("blue", [(20, 24, 120), (50, 54, 190)], (.5, .5, .5)), material("crimson", [(110, 8, 8), (176, 26, 20)], (.5, .5, .5))
    any_ = lambda: rubble[int(rnd.random() * 2)]
    c, r, H = (26, 26), 20, 50
    n = len(bpy.data.objects)
    cobbles(c, r, r - 1.5, 0, H - 9, flat[0], 7.6, wide=2.0)
    for k in (-.085, .085):
        ribs(c, r + 3.5, r + .6, 0, H - 8, 8, bark if k > 0 else bark[::-1], 2.1, 2.6, .2 + k * 1.2)
    for z in (H - 9, H):
        hoop(c, r + 1.6, z, 1.5, bark[0])
    zigzag(c, r + 1.2, H - 8, H - .5, 15, blue, crimson)
    scales(c, H + 1, r + 6, 25, 7, 34, slate, bark, 8, 2, .2, 2.0, bark[1])
    hoop(c, 4.4, H + 23.5, 1.0, M["iron"], 14)
    hoop(c, 2.6, H + 25, 1.2, bark[1], 10)
    for i in range(5):
        a = i * 1.257
        stick((c[0] + 1.4 * math.cos(a), c[1] + 1.4 * math.sin(a), H + 22), (c[0] + 1.8 * math.cos(a), c[1] + 1.8 * math.sin(a), H + 32 + rnd.random() * 3), 1.3, bark[0], n=7)
    # the vaulted way in, open to the front left, black inside
    y0, y1, tall, deep = 5, 40, 31, 23
    arch = lambda x, k=0: [(x, (y0 + y1) / 2 - ((y1 - y0) / 2 + k) * math.cos(math.pi * i / 12), (tall + k) * math.sin(math.pi * i / 12) ** .62) for i in range(13)]
    for x, k, w, b in ((-deep - 1.5, 0, 3.0, 0), (-deep + 1.5, 2.2, 2.4, 1), (-deep / 2, 1.4, 2.0, 1), (0, 1.4, 2.0, 0)):
        curve(arch(x, k), w, bark[b], 9)
    q = arch(0)
    for i in range(12):
        p, s_ = Vector(q[i]), Vector(q[i + 1])
        for j in range(4 if few(.3) else 0):
            d = s_ - p
            o = stone(p + d * .5 + Vector((-deep * (j + .5 + .4 * (i % 2 - .5)) / 4, 0, 0)), (deep / 4 * .56, 1.8, d.length * .56), rubble[int(rnd.random() * 2)])
            o.rotation_euler = (math.atan2(-d.y, d.z), 0, 0)
    hole = [(-deep + 5, (y0 + y1) / 2 + ((y1 - y0) / 2 - 1) * math.cos(math.pi * i / 10), (tall - 1) * math.sin(math.pi * i / 10) ** .62) for i in range(11)]
    mesh("inside", hole, [tuple(range(11))], M["dark"])
    boards(((-deep - 13, 15, .5), (-deep + 4, 15, .5), (-deep + 4, 30, .5), (-deep - 13, 30, .5)), 4, M["brown"], 1.2, gap=.06)
    box((-deep - 6, 22.5, 1.6), (10, 11, 8), rubble[0], .05, wear=1.2)
    planks((22, -20, 0), M["plank"], 4)
    # cut blocks against the tower
    pile((24, -9, 0), rubble[1], (13, 12, 9.5), ((0, 0, 0), (14.5, 3, 0), (4, 2, 1)), .1)
    pile((8, -9, 0), rubble[1], (11, 10, 8), ((0, 0, 0),), .5)


globals()[who]()
print("built")
finish(out, f"mine3-{who}-{what}", times, samples, dict(roman=1.04, egyptian=1.14, asian=1.08, amazon=1.12)[who])
