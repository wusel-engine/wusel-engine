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
    """A house of two steps: an antelope's skin beside the door, long horns above it, a bow at the corner."""
    mats, trim, teeth = egypt(.4, .12)
    paint_ = [material(f"teal{i}", c, (.6, .6, .6), detail=4, bump=.3) for i, c in enumerate(([(0, 60, 66), (14, 118, 122), (60, 170, 160)], [(130, 12, 4), (210, 40, 14), (240, 80, 30)]))]
    W, D, H, I = 46, 60, 40, 6
    skeleton(3, 3, W - 3, D - 3, (H - 1,), 4, M["beam"], I)
    planks((10, -28, 0), M["plank"], 4)
    door = (0, 8, 25, 27)
    pylon(W, D, H, I, mats, trim, teeth, (door, (1, 18, 33, 24)), band_=paint_, pegs=30)
    moved((14, 16, H), lambda: pylon(27, 31, 22, 3, mats, trim, teeth, band_=paint_, plain=True, pegs=9))
    for x in (17, 34):
        beam((x, -1, 0), (x, 3, 25), 3.6, mats[1])
    beam((13, 2.4, 25.5), (38, 2.4, 25.5), 4, trim)
    leaning((16, 3), trim, 15, 24, 3.6, 19, 1)
    y0, y1 = D - door[2], D - door[1]
    for y in (y0 - 1, y1 + 1):
        beam((-1, y, 0), (3.4, y, 28), 4, mats[1])
    beam((2.4, y0 - 4, 28.5), (2.4, y1 + 4, 28.5), 4.4, trim)
    leaning((3, y0 - 2), trim, 21, 27, 4.4, y1 - y0 + 4)
    boards(((-20, y0 + 1, .6), (1, y0 + 1, .6), (1, y1 - 1, .6), (-20, y1 - 1, .6)), 5, M["brown"], 1, gap=.05)
    # the skin hangs on the wall from a pole
    at = lambda a, b, c=0: Vector((-4.2 - c + (34 + b) * .14, 16.5 - a * .92, 30 + b * .7))
    if not frame:
        boards((at(-15.5, -37, -1), at(15.5, -37, -1), at(15.5, 2, -1), at(-15.5, 2, -1)), 1, mats[1], 1, gap=0)
        for p, q in ((at(-16, -38), at(-16, 3)), (at(16, -38), at(16, 3)), (at(-17, 2.6), at(17, 2.6)), (at(-17, -37.6), at(17, -37.6))):
            beam(p, q, 2.6, trim)
    skin(PAW, at, buck)
    horns((I - 6, (y0 + y1) / 2, H + 5), 1.5, M["bone"], shape=[(1, 0), (4, 1.4), (6, 5), (5.8, 10), (4.4, 15)])
    spear((W - 2, -13, 0), (W - 6, 3, 52), M["plank"], 1.1)
    spear((W - 7, -13, 0), (W - 9, 3, 47), M["plank"], 1.1)


def asian():
    """A timbered house with a hanging roof; a deer's skin on a frame and antlers on the gable."""
    wood = material("wood", [(48, 12, 10), (108, 36, 26), (164, 68, 48)], (.6, .6, .06), detail=5, bump=.6)
    dark = material("darkwood", [(40, 8, 12), (92, 24, 26), (140, 50, 44)], (.6, .6, .06), detail=5, bump=.6)
    shingle = straw_colors("tile", [(16, 20, 28), (52, 62, 74), (98, 112, 120), (176, 190, 184)], (.5, .5, .5), .8, 3)
    lattice = material("lattice", [(84, 56, 6), (150, 106, 22), (200, 150, 50)], (.6, .6, .1), detail=4, bump=.4)
    white = material("white", [(170, 156, 126), (224, 212, 184), (248, 242, 224)], (.6, .6, .6), detail=5, bump=.3)
    wall = [material(f"wall{i}", c, (.6, .6, .6), detail=6, bump=.6) for i, c in enumerate((
        [(100, 98, 86), (164, 160, 142), (222, 218, 198)], [(80, 80, 72), (134, 134, 120), (188, 186, 168)]))]
    W, D, H, R = 42, 44, 40, 23
    for n, w in enumerate(shaft(0, 0, W, D, 0, H)):
        if n == 0:
            timbered(w, 4, white, wood, lattice, (), (3,))
        elif n == 1:
            timbered(w, 4, white, wood, lattice, (1, 2))
        else:
            back(w, dark, 0)
            boards(w, 9, dark, 1.3)
    posts(((-1, -1), (W + 1, -1), (-1, D + 1), (W + 1, D + 1)), 0, H - 2, 4.4, wood)
    skeleton(1, 1, W - 1, D - 1, (H - 1,), 3.4, wood)
    planks((16, -24, 0), M["plank"], 4)
    gold = material("goldwood", [(150, 84, 6), (214, 138, 24), (250, 184, 60)], (.6, .6, .1), detail=4, bump=.4)
    for x, y in ((-1, -1), (-1, D + 1), (W + 1, -1)):
        box((x - 1.6, y - 1.6, 12), (3, 3, 3), gold, wear=.2)
    horned((W / 2, D / 2, 0), W / 2 + 7, H + 1, H + 11, H + 28, 14, shingle, wood, gold, white, (3, 4), 4.6, 2.4, 5, 4)
    # a skin on the white wall, below a pole
    if not frame:
        boards(((-2.6, D - 3, 5), (-2.6, 13, 5), (-2.6, 13, 38), (-2.6, D - 3, 38)), 1, white, .8, gap=0)
    at = lambda a, b, c=0: Vector((-4 - c, D * .64 - a * 1.0, 34 + b * .8))
    stick(at(-14, 1.4, .6), at(14, 1.4, .6), 1.4, wood)
    skin(PAW, at, buck)
    # an open shed with what was shot, and a fence
    plum = material("plum", [(44, 8, 14), (104, 30, 32), (152, 62, 52)], (.6, .6, .06), detail=5, bump=.6)
    shed(-6, D + 13, 17, D + 37, 26, 12, wood, plum, M["brown"])
    fence(((-30, D + 34), (-32, D + 14), (-20, D)), wood)
    feather = material("feather", [(90, 60, 30), (170, 120, 70), (226, 190, 140)], (.6, .6, .6), detail=5, bump=.5)
    cream = material("cream", [(150, 120, 84), (226, 200, 160)], (.6, .6, .6), bump=.4)
    for i, y in enumerate((D + 17, D + 25, D + 33)):
        bird((-8, y, 27), feather, cream, 1.05)
    horns((W / 2, D / 2 - 19, H + 20), 1.6, M["bone"], (1, 0, 0), (0, -1, 0), [(1, 0), (4, 1.6), (6.4, 5), (6.6, 9), (5, 12)])



def amazon():
    """A round hut between bent ribs, horns over the way in; a leopard's skin hangs on a frame beside it."""
    bark = [material(f"bark{i}", c, (.6, .6, .06), detail=5, bump=.6) for i, c in enumerate((
        [(96, 40, 8), (170, 84, 26), (226, 134, 56)], [(50, 12, 14), (108, 32, 32), (166, 66, 56)]))]
    chalk = material("chalk", [(150, 142, 128), (212, 206, 192), (252, 250, 240)], (4, 4, 4), detail=5, bump=.1)
    shake = straw_colors("shake", [(6, 30, 24), (20, 74, 54), (48, 116, 84), (120, 178, 134)], (.5, .5, .5), .8, 3)
    leaf = material("leaf", [(10, 60, 10), (30, 130, 24), (80, 190, 50)], (.6, .6, .6))
    crimson = material("crimson", [(110, 8, 8), (196, 26, 20)], (.5, .5, .5))
    c, r, H = (28, 28), 24, 45
    door = math.radians(196)
    near = lambda a, w: abs((a - door + math.pi) % (2 * math.pi) - math.pi) < w
    cobbles(c, r, r, 0, H, chalk, 7.4, wide=1.4, skip=lambda a, z: near(a, .36) and z < 31)
    for k in (-.045, .045):
        ribs(c, r + 3.4, r + 1.4, 0, H + 1, 7, (bark[1],) if k < 0 else (bark[0],), 1.5, 2.2, .62 + k, skip=lambda a: near(a, .3))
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
    horns(m + d * 5 + Vector((0, 0, 37)), 1.5, M["bone"], tuple(e), tuple(d), [(1, 0), (4.6, .4), (7.4, 2.4), (8.6, 6), (7.4, 9.4)])
    # a skin on the wall that looks at us, below a pole
    w = math.radians(240)
    d, e = Vector((math.cos(w), math.sin(w), 0)), Vector((-math.sin(w), math.cos(w), 0))
    m = Vector((*c, 0)) + d * (r + 3.4)
    skin(PAW, lambda a, b, c_=0: m + e * a * 1.0 + d * c_ + Vector((0, 0, 37 + b * .92)), leopard)
    stick(m + e * -13 + Vector((0, 0, 37)), m + e * 13 + Vector((0, 0, 37.6)), 1.5, bark[1], 1.3)
    # a lower round hut at its side
    q, r1, h1 = (66, 14), 14, 24
    cobbles(q, r1, r1, 0, h1, chalk, 6.4, wide=1.4)
    for k in (-.06, .06):
        ribs(q, r1 + 2.6, r1 + 1.2, 0, h1 + 1, 6, (bark[1],) if k < 0 else (bark[0],), 1.4, 1.6, .5 + k)
    hoop(q, r1 + 1.6, h1 - .6, 1.4, bark[1])
    scales(q, h1 + 1, r1 + 6, 22, 6, 30, shake, (bark[1], bark[0]), 6, -2.2, .5, 1.25, bark[1], 1.6, seed=4)
    for i in range(5):
        a = i * 1.257
        stick((q[0] + 1.2 * math.cos(a), q[1] + 1.2 * math.sin(a), h1 + 18), (q[0] + 2.4 * math.cos(a), q[1] + 2.4 * math.sin(a), h1 + 28 + rnd.random() * 2), 1.2, bark[i % 2], n=7)
    for i in range(2):
        spear((-4 - i * 3, 52 + i * 4, 0), (4 - i * 2, 47 + i * 3, 50 + 4 * i), M["plank"], 1.2)


globals()[who]()
print("built")
finish(out, f"hunter3-{who}-{what}", times, samples, dict(egyptian=1.08, asian=1.0, amazon=1.02)[who])
