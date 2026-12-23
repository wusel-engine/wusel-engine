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
    """A small house of golden blocks: an antelope's skin beside the door, long horns above it, a bow at the corner."""
    mats, trim, teeth = egypt()
    paint_ = [material("red_", [(150, 14, 4), (220, 40, 12)], (.8, .8, .8), bump=.2), material("yellow_", [(214, 150, 10), (255, 214, 50)], (.8, .8, .8), bump=.2)]
    W, D, H, I = 42, 60, 46, 8
    skeleton(3, 3, W - 3, D - 3, (H - 1,), 4, M["beam"], I)
    planks((10, -28, 0), M["plank"], 4)
    door = (0, 8, 24, 28)
    pylon(W, D, H, I, mats, trim, teeth, (door,), band_=paint_)
    y0, y1 = D - door[2], D - door[1]
    for y in (y0 - 1, y1 + 1):
        beam((-1, y, 0), (3.4, y, 29), 4, mats[1])
    beam((2.4, y0 - 4, 29.5), (2.4, y1 + 4, 29.5), 4.4, trim)
    leaning((3, y0 - 2), trim, 21, 28, 4.4, y1 - y0 + 4)
    boards(((-20, y0 + 1, .6), (1, y0 + 1, .6), (1, y1 - 1, .6), (-20, y1 - 1, .6)), 5, M["brown"], 1, gap=.05)
    # the skin hangs on the wall from a pole
    at = lambda a, b, c=0: Vector((-3.6 - c + (36 + b) * .16, 17.5 - a * 1.06, 36 + b * .86))
    stick(at(-15, 1.6, 1), at(15, 1.6, 1), 1.6, M["red"], 1.4, .06, cut=M["cut"])
    skin(PAW, at, buck)
    horns((I - 5, (y0 + y1) / 2, H + 7), 1.9, M["bone"])
    spear((W - 8, -11, 0), (W - 9, 4, 52), M["plank"], 1.0)
    spear((W - 3, -11, 0), (W - 5, 4, 47), M["plank"], 1.0)
    bow((4, -12, 0), (.75, -.66, 0), (0, .3, 1), 36, M["beam"], 2.2)


def asian():
    """A timbered house with a hanging roof; a deer's skin on a frame and antlers on the gable."""
    wood = material("wood", [(66, 30, 8), (134, 72, 22), (194, 118, 48)], (.6, .6, .06), detail=5, bump=.6)
    dark = material("darkwood", [(40, 8, 12), (92, 24, 26), (140, 50, 44)], (.6, .6, .06), detail=5, bump=.6)
    shingle = straw_colors("shingle", [(24, 28, 12), (70, 80, 44), (122, 130, 80), (196, 200, 146)], (.5, .5, .5), .8, 3)
    lattice = material("lattice", [(84, 56, 6), (150, 106, 22), (200, 150, 50)], (.6, .6, .1), detail=4, bump=.4)
    white = material("white", [(170, 156, 126), (224, 212, 184), (248, 242, 224)], (.6, .6, .6), detail=5, bump=.3)
    wall = [material(f"wall{i}", c, (.6, .6, .6), detail=6, bump=.6) for i, c in enumerate((
        [(100, 98, 86), (164, 160, 142), (222, 218, 198)], [(80, 80, 72), (134, 134, 120), (188, 186, 168)]))]
    W, D, H, R = 40, 52, 42, 25
    for n, w in enumerate(shaft(0, 0, W, D, 0, H)):
        if n == 0:
            timbered(w, 5, white, wood, lattice, (1,), (3,))
        elif n == 1:
            blocks([w[0], w[1], Vector(w[1]) + Vector((0, 0, 12)), Vector(w[0]) + Vector((0, 0, 12))], wall, 5.6, 9, 1.8, even=.4, gap=.08)
            timbered([Vector(w[0]) + Vector((0, 0, 12)), Vector(w[1]) + Vector((0, 0, 12)), w[2], w[3]], 3, white, wood, lattice, (1,))
        else:
            back(w, dark, 0)
            boards(w, 9, dark, 1.3)
    posts(((-1, -1), (W + 1, -1), (-1, D + 1), (W + 1, D + 1)), 0, H - 2, 4.4, wood)
    skeleton(1, 1, W - 1, D - 1, (H - 1,), 3.4, wood)
    planks((16, -24, 0), M["plank"], 4)
    # gables
    for y, turn in ((0, 1), (D, -1)):
        n = 8
        for i in range(n):
            top = R * (1 - abs((i + .5) / n - .5) * 2) * .82
            c = [(W * i / n, y, H - 1), (W * (i + 1) / n, y, H - 1), (W * (i + 1) / n, y, H + top), (W * i / n, y, H + top)]
            boards(c if turn > 0 else [c[1], c[0], c[3], c[2]], 1, dark, 1.2)
    # the roof hangs through and turns up at its ends
    o, f, top = 9, 7, H + R + 2
    k = 1 + o / (W / 2)
    bend = lambda s, t: -6.5 * 4 * t * (1 - t) * .8 + 7 * abs(2 * s - 1) ** 3
    a, b = Vector((W / 2, -f, top)), Vector((W / 2, D + f, top))
    for side in (-1, 1):
        v = Vector((side * W / 2 * k, 0, -R * k * .92))
        tiled(a, b - a, v, 3 if side < 0 else 8, 7, 13, shingle, 1.8, (290, 130), 1.4, bend, 0, .24)
        m = (b - a).cross(v).normalized()
        m = -m if m.z < 0 else m
        for s in (0, 1):
            curve([a + (b - a) * s + v * t + m * (bend(s, t) + 1.6) + Vector((0, 0, 3 if t > 1 else 0)) for t in (0, .25, .5, .75, 1, 1.12)], 2.2, wood, 8)
    q = [a + (b - a) * s + Vector((0, 0, bend(min(max(s, 0), 1), 0) + 2 + (2 if s < 0 or s > 1 else 0))) for s in (-.07, .0, .2, .5, .8, 1.0, 1.07)]
    curve(q, 2.5, wood)
    # the skin on its frame
    x, y0, y1, z = -27, 27, 57, 34
    for y in (y0, y1):
        beam((x, y, 0), (x, y, z + 3), 3.4, wood)
    for h in (4, z):
        beam((x - .8, y0 - 3, h), (x - .8, y1 + 3, h), 2.6, wood)
    c0 = (y0 + y1) / 2
    skin(PAW, lambda a, b, c=0: Vector((x - 1.6 - c, c0 - a * 1.0, 33 + b * .8)), buck)
    for y, h in ((y0, 6), (y0, 32), (y1, 6), (y1, 32)):
        if not frame:
            stick((x - 1, y, h), (x - 1, y + (6 if y == y0 else -6), h + (6 if h < 20 else -4)), .55, M["rope"], n=5)
    fence(((x + 12, y1 + 12), (x + 26, y1 + 16)), wood)
    horns((W / 2, -9, H + 9), 1.7, M["bone"], (1, 0, 0), (0, -1, 0), [(1, 0), (4, 1.6), (6.4, 5), (6.6, 9), (5, 12)])
    crimson = material("crimson", [(120, 4, 4), (210, 24, 16)], (.5, .5, .5))
    quiver((31, -9, 0), (0, .3, 1), M["plank"], crimson, 20)
    bow((12, -10, 0), (-.7, .7, 0), (0, .2, 1), 34, M["plank"], 2.2)


def amazon():
    """A round hut between bent ribs, horns over the way in; a leopard's skin hangs on a frame beside it."""
    bark = [material(f"bark{i}", c, (.6, .6, .06), detail=5, bump=.6) for i, c in enumerate((
        [(96, 40, 8), (170, 84, 26), (226, 134, 56)], [(50, 12, 14), (108, 32, 32), (166, 66, 56)]))]
    chalk = material("chalk", [(110, 108, 106), (184, 182, 178), (246, 244, 238)], (4, 4, 4), detail=5, bump=.1)
    shake = straw_colors("shake", [(8, 30, 20), (22, 70, 48), (52, 112, 76), (126, 178, 126)], (.5, .5, .5), .8, 3)
    leaf = material("leaf", [(10, 60, 10), (30, 130, 24), (80, 190, 50)], (.6, .6, .6))
    crimson = material("crimson", [(110, 8, 8), (196, 26, 20)], (.5, .5, .5))
    c, r, H = (28, 28), 24, 45
    door = math.radians(205)
    near = lambda a, w: abs((a - door + math.pi) % (2 * math.pi) - math.pi) < w
    cobbles(c, r, r, 0, H, chalk, 7.4, wide=1.4, skip=lambda a, z: near(a, .36) and z < 31)
    for k in (-.045, .045):
        ribs(c, r + 3.4, r + 1.4, 0, H + 1, 8, (bark[1],) if k < 0 else (bark[0],), 1.5, 2.2, .1 + k, skip=lambda a: near(a, .3))
    hoop(c, r + 2, H - 1, 1.6, bark[1])
    for i in range(0 if frame else 40):
        a = 2 * math.pi * i / 40
        stone((c[0] + (r + 2.8) * math.cos(a), c[1] + (r + 2.8) * math.sin(a), H - 4 - rnd.random() * 2), (1.8, 1.8, 2.4), crimson if i % 4 == 0 else leaf)
    scales(c, H + 1, r + 8, 32, 8, 42, shake, (bark[1], bark[0]), 8, -3.2, .1, 1.35, bark[1], 1.6)
    hoop(c, 4.6, H + 30, 1.1, M["iron"], 14)
    for i in range(6):
        a = i * 1.047
        stick((c[0] + 1.6 * math.cos(a), c[1] + 1.6 * math.sin(a), H + 27), (c[0] + 3.2 * math.cos(a), c[1] + 3.2 * math.sin(a), H + 39 + rnd.random() * 3), 1.4, bark[i % 2], n=7)
    planks((30, -28, 0), M["plank"], 4)
    # the way in below horns
    d, e = Vector((math.cos(door), math.sin(door), 0)), Vector((-math.sin(door), math.cos(door), 0))
    m = Vector((*c, 0)) + d * (r + .6)
    mesh("inside", [m + e * u + Vector((0, 0, w)) for u, w in ((-9, 0), (9, 0), (9, 22), (5, 30), (-5, 30), (-9, 22))], [(0, 1, 2, 3, 4, 5)], M["dark"])
    for b, k in ((1, 0), (0, 2.4)):
        curve([m + d * (2 + k) + e * u + Vector((0, 0, w)) for u, w in ((-10 - k * .5, 0), (-10.4 - k * .5, 14), (-8 - k * .4, 25), (0, 32 + k * .3), (8 + k * .4, 25), (10.4 + k * .5, 14), (10 + k * .5, 0))], 1.9, bark[b], 9)
    horns(m + d * 10 + Vector((0, 0, 40)), 1.9, M["bone"], tuple(e), tuple(d), [(1, 0), (4.6, .8), (7.4, 3.6), (8.2, 7.6), (6.8, 11)])
    # the skin on a frame of branches, in the light from the left
    y0, y1, x, z = -38, -6, 34, 38
    for y, k in ((y0, 1.5), (y1, -1.5)):
        curve([(x, y, 0), (x - 1, y - k, z * .5), (x, y + k, z + 5)], 2.2, bark[1], 9, .1, 1.7)
    for h in (5, z):
        curve([(x - 1, y0 - 4, h), (x - 1.6, (y0 + y1) / 2, h + 1.4), (x - 1, y1 + 4, h)], 1.7, bark[0], 9)
    skin(PAW, lambda a, b, c_=0: Vector((x - 2 - c_, (y0 + y1) / 2 - a * 1.05, z - 1 + b * .86)), leopard)
    for y, h in ((y0, 6), (y0, z - 1), (y1, 6), (y1, z - 1)):
        stone((x - .6, y, h), (2.8, 2.8, 2.2), M["rope"])
    for i in range(2):
        spear((-4 - i * 3, 52 + i * 4, 0), (4 - i * 2, 47 + i * 3, 50 + 4 * i), M["plank"], 1.2)


globals()[who]()
print("built")
finish(out, f"hunter3-{who}-{what}", times, samples, dict(egyptian=1.08, asian=1.0, amazon=1.02)[who])
