# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Makes the goods that no other set of models has: blender -b --factory-startup --python wares.py -- FOLDER [names…]
Each becomes `wares/<name>.glb`. What a carrier has on the shoulder lies on y = 0 and is long along z; a tool or weapon has
its grip at 0. A person is 2.5 high."""
import math
import os
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import glb  # noqa: E402
from craft import CLOTH, METAL, STONE, UP, V, WOOD, Work, dress, grain, looks, mix, rgb, unit  # noqa: E402

PI = math.pi
OAK, PINE, DARK, REDWOOD = rgb(168, 108, 56), rgb(214, 166, 98), rgb(92, 60, 36), rgb(170, 74, 38)
IRON, STEEL, GOLD, BRASS = rgb(118, 122, 132), rgb(196, 206, 220), rgb(255, 200, 44), rgb(216, 164, 62)
ROPE, LEATHER, LINEN = rgb(208, 180, 122), rgb(140, 84, 44), rgb(240, 230, 206)
CLAY, WOOL, SKIN = rgb(196, 100, 56), rgb(246, 242, 230), rgb(96, 84, 78)
GREEN, LEAF, YOUNG = rgb(76, 130, 48), rgb(98, 160, 58), rgb(166, 200, 92)


def barrel(w, at, high, wide, wood, hoops, top):
    """It stands."""
    at = V(at, float)
    side = [(0, 0), (0, wide * 0.8), (0, wide * 0.8)] + [(high * k, wide * (0.8 + 0.2 * math.sin(k * PI))) for k in (0.2, 0.5, 0.8)] + [(high, wide * 0.8), (high, wide * 0.8), (high, wide * 0.7), (high, wide * 0.7), (high * 0.93, wide * 0.7), (high * 0.93, wide * 0.7), (high * 0.93, 0, top)]
    side[-2] = (high * 0.93, wide * 0.7, top)
    w.turned(at, UP, side, wood, WOOD, 12)
    for k in (0.14, 0.38, 0.62, 0.86):
        r = wide * (0.8 + 0.2 * math.sin(k * PI)) + 0.008
        w.turned(at + UP * (high * k - 0.02), UP, [(0, r), (0.045, r)], hoops, METAL, 12)


def lump(w, at, size, colour, n=8):
    """A piece of something broken: few flat sides."""
    dice = w.dice
    k = [(-0.5, 0.0), (-0.42, 0.55), (0.05, 1.0), (0.4, 0.6), (0.5, 0.0)]
    rows = [(a * size * dice.uniform(0.9, 1.2), r * size * 0.62 * dice.uniform(0.85, 1.15)) for a, r in k]
    w.turned(at, dice.normal(size=3), rows, colour * dice.uniform(0.85, 1.15), STONE, 6, dice.uniform(0, 6), smooth=False)


def basket(w, high, wide, colour=PINE):
    w.turned((0, 0, 0), UP, [(0, 0), (0, wide * 0.72), (0, wide * 0.72), (high * 0.5, wide * 0.92), (high, wide), (high, wide), (high, wide * 0.9), (high, wide * 0.9), (high * 0.7, 0, DARK)], colour, CLOTH, 14)
    w.ring((0, high, 0), UP, wide * 0.96, 0.03, colour * 0.8, CLOTH, 14, 5)
    w.ring((0, high * 0.45, 0), UP, wide * 0.9, 0.02, colour * 0.7, CLOTH, 14, 4)


def goldbar(w):
    for x, y in ((-0.1, 0.0), (0.1, 0.0), (0.0, 0.13)):
        z = 0.02 * (x + y) * 10
        low, high, long = 0.09, 0.062, 0.34
        rows = [[(-low, 0), (low, 0), (high, 0.125), (-high, 0.125)]]
        ring = rows[0]
        c = [V([x + a, y + b, z - long * (1 if b == 0 else 0.93)]) for a, b in ring] + [V([x + a, y + b, z + long * (1 if b == 0 else 0.93)]) for a, b in ring]
        for face in ((0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7), (0, 3, 2, 1), (4, 5, 6, 7)):
            p = V([c[i] for i in face])
            n = np.cross(p[1] - p[0], p[2] - p[0])
            n *= np.sign(n @ (p.mean(0) - V([x, y + 0.06, z])))
            w.add(p, [n] * 4, [(0, 0), (0.2, 0), (0.2, 0.7), (0, 0.7)], GOLD, METAL, [[0, 1, 2], [0, 2, 3]])


def sulfur(w):
    basket(w, 0.3, 0.36)
    for i in range(11):
        a, r = i * 2.4, 0.07 + 0.2 * math.sqrt(i / 11)
        lump(w, (r * math.cos(a), 0.34 + 0.16 * (1 - r / 0.27), r * math.sin(a)), 0.24, rgb(250, 226, 40))


def grapes(w):
    basket(w, 0.3, 0.36)
    for i in range(26):
        a, r = i * 2.4, 0.3 * math.sqrt((i + 0.3) / 26)
        w.ball((r * math.cos(a), 0.31 + 0.2 * (1 - (r / 0.3) ** 2) + 0.02 * (i % 3), r * math.sin(a)), 0.075, rgb(104, 36, 128) if i % 5 else rgb(150, 60, 160), METAL, 6)
    for a in (0.4, 2.6, 4.4):
        out = V([math.cos(a), 0.0, math.sin(a)])
        leaf(w, out * 0.2 + UP * 0.44, unit(out + UP * 0.25), 0.3, 0.14, LEAF)


def leaf(w, at, way, long, wide, colour, bend=0.25, rows=4):
    side = unit(np.cross(way, UP + V([0.01, 0, 0.02])))
    up = np.cross(side, way)
    k = np.linspace(0, 1, rows + 1)
    w.sheet([[at + way * long * t + up * (0.1 * wide * abs(s) * 2 - bend * long * t * t) + side * s * wide * math.sin(min(t * 0.92 + 0.08, 1) * PI) ** 0.8 for s in (-1, 0, 1)] for t in k], colour, CLOTH, 0.012)


def amphora(w, at, high, wide, colour, band, cork, tilt=(0, 0, 0)):
    w.turned(at, UP, [(0, 0), (0, wide * 0.4), (0, wide * 0.4), (0.06 * high, wide * 0.34), (0.3 * high, wide * 0.88), (0.5 * high, wide, colour), (0.52 * high, wide, band), (0.6 * high, wide * 0.94, band),
                      (0.62 * high, wide * 0.92, colour), (0.78 * high, wide * 0.42), (0.92 * high, wide * 0.36), (0.94 * high, wide * 0.5), (high, wide * 0.5), (high, wide * 0.5), (high * 1.02, 0, cork)], colour, STONE, 12)
    at = V(at, float)
    for s in (-1, 1):
        w.tube([at + V([s * wide * r, high * h, 0]) for r, h in ((0.36, 0.9), (0.78, 0.92), (0.95, 0.78), (0.86, 0.64))], 0.022, colour * 0.9, STONE, 5)


def wine(w):
    amphora(w, (0, 0, 0), 0.72, 0.27, CLAY, rgb(110, 26, 60), rgb(110, 26, 60))


def tequila(w):
    """A gourd in a net with a stopper."""
    c = rgb(222, 178, 84)
    w.turned((0, 0, 0), UP, [(0, 0), (0.01, 0.13), (0.09, 0.24), (0.2, 0.28), (0.33, 0.22), (0.42, 0.13), (0.5, 0.15), (0.58, 0.14), (0.64, 0.07), (0.7, 0.05), (0.7, 0.05), (0.7, 0.0)], c, METAL, 12)
    w.turned((0, 0.42, 0), UP, [(-0.03, 0.15), (0.0, 0.165), (0.03, 0.15)], rgb(40, 150, 150), CLOTH, 12)
    w.rod((0, 0.68, 0), (0, 0.78, 0), 0.045, OAK, WOOD, 7)
    for s in (-1, 1):
        w.tube([(0.2 * s, 0.33, 0.0), (0.24 * s, 0.5, 0.0), (0.1 * s, 0.62, 0.0)], 0.016, ROPE, CLOTH, 4)


def oil(w):
    amphora(w, (0, 0, 0), 0.66, 0.29, rgb(236, 206, 140), rgb(40, 74, 168), rgb(248, 190, 30))


def honey(w):
    """A pot with a cloth over it."""
    w.turned((0, 0, 0), UP, [(0, 0), (0, 0.17), (0, 0.17), (0.12, 0.25), (0.28, 0.27), (0.42, 0.2), (0.46, 0.2)], rgb(236, 158, 40), STONE, 12)
    w.turned((0, 0.44, 0), UP, [(-0.12, 0.29), (-0.05, 0.25), (0.0, 0.225), (0.05, 0.21), (0.09, 0.12), (0.1, 0.0)], LINEN, CLOTH, 12)
    w.ring((0, 0.42, 0), UP, 0.236, 0.018, rgb(190, 40, 34), CLOTH, 12, 4)
    for a in (0.6, 2.4, 5.0):   # what has run down
        out = V([math.cos(a), 0, math.sin(a)])
        w.tube([out * 0.235 + UP * 0.36, out * 0.275 + UP * 0.28, out * 0.268 + UP * 0.16], [0.03, 0.035, 0.05], rgb(255, 206, 60), METAL, 5)


def mead(w):
    barrel(w, (0, 0, 0), 0.6, 0.29, rgb(214, 148, 66), rgb(232, 178, 40), rgb(255, 224, 130))
    w.ball((0, 0.55, 0), (0.2, 0.09), rgb(255, 244, 214), CLOTH, 10, half=True)


def gunpowder(w):
    barrel(w, (0, 0, 0), 0.56, 0.27, rgb(150, 44, 36), IRON, rgb(44, 42, 46))
    w.ball((0, 0.5, 0), (0.18, 0.12), rgb(40, 40, 44), STONE, 9, half=True)
    w.tube([(0.05, 0.6, 0.02), (0.1, 0.72, 0.05), (0.2, 0.74, 0.02), (0.26, 0.66, 0.04)], 0.014, ROPE, CLOTH, 4)


def ammo(w):
    """Balls out of stone, on each other."""
    for x, y, z in ((-0.17, 0.17, -0.18), (0.17, 0.17, -0.18), (0, 0.17, 0.13), (0, 0.43, -0.07)):
        w.ball((x, y, z), 0.18, rgb(152, 150, 148) * w.dice.uniform(0.85, 1.15), STONE, 11)


def armor(w):
    """A cuirass: it lies as it is carried, the neck to the front."""
    rows, k = [], np.linspace(0, 1, 7)
    for t in k:
        wide, deep = 0.27 + 0.07 * math.sin(t * 2.6), 0.16 + 0.07 * math.sin(t * 2.4)
        z = -0.36 + 0.72 * t
        rows.append([(wide * math.cos(a), 0.2 + deep * math.sin(a), z) for a in np.linspace(0, 2 * PI, w.many(14, 8) + 1)])
    w.sheet(rows, STEEL, METAL, 0.03)
    for t, c in ((0, GOLD), (6, GOLD), (2, IRON)):
        w.tube(rows[t][:-1], 0.026, c, METAL, 5, True)
    for s in (-1, 1):
        w.ball((s * 0.3, 0.2, 0.27), (0.14, 0.13), STEEL * 0.9, METAL, 9, (s, 0.1, 0.35), True)
        w.ring((s * 0.31, 0.2, 0.28), (s, 0.1, 0.35), 0.135, 0.018, GOLD, METAL, 10, 4)
        w.ball((s * 0.11, 0.41, 0.1), (0.1, 0.045), STEEL, METAL, 8, (0, 1, 0.1), True)
    w.beam((0, 0.42, -0.3), (0, 0.425, 0.24), 0.03, 0.03, GOLD, METAL)


def agave(w):
    """The heart of one, its leaves cut off, some still there."""
    w.ball((0, 0.24, 0), (0.26, 0.26), rgb(238, 232, 190), STONE, 12)
    for i in range(34):
        k = (i + 0.5) / 34
        y, a = 1 - 2 * k, i * 2.399963
        r = math.sqrt(1 - y * y)
        out = V([r * math.cos(a), y, r * math.sin(a)])
        if y > -0.75:
            w.turned(V([0, 0.24, 0]) + out * 0.2, out, [(0, 0.055), (0.085, 0.04), (0.085, 0.04), (0.085, 0.0, YOUNG)], mix(GREEN, YOUNG, 0.5), CLOTH, 5)
    for a in (0.3, 1.9, 3.5, 5.0):
        out = V([math.cos(a) * 0.55, 1.0, math.sin(a) * 0.55])
        leaf(w, V([0, 0.42, 0]), unit(out), 0.5, 0.075, rgb(96, 158, 128), 0.2)


def flower(w, at, way, wide, petals=11, heart=rgb(134, 80, 34), colour=rgb(255, 200, 20)):
    way = unit(way)
    a = unit(np.cross(way, [0.3, 0.2, 1.0]))
    b = np.cross(way, a)
    for i in range(petals):
        x = i * 2 * PI / petals
        out = a * math.cos(x) + b * math.sin(x)
        side = np.cross(way, out)
        w.sheet([[at + out * wide * r + side * s * wide * t + way * wide * 0.12 * r for s in (-1, 1)] for r, t in ((0.4, 0.16), (0.8, 0.27), (1.12, 0.05))], colour * w.dice.uniform(0.9, 1.1), CLOTH, 0.01)
    w.ball(at, (wide * 0.43, wide * 0.16), heart, CLOTH, 9, way, True)
    w.ball(at, (wide * 0.5, wide * 0.12), GREEN, CLOTH, 7, -way, True)


def sunflowers(w):
    """Tied together, their heads to the front."""
    for i, (x, y) in enumerate(((-0.17, 0.12), (0.0, 0.08), (0.17, 0.13), (-0.08, 0.28), (0.11, 0.29))):
        head = V([x * 1.6, y + 0.08, 0.42 + 0.05 * (i % 2)])
        w.tube([(x * 0.6, y * 0.7, -0.72), (x * 0.45, y * 0.8, -0.2), (x, y, 0.2), head], 0.028, GREEN, CLOTH, 5)
        flower(w, head, (x * 1.5, 0.45, 0.9), 0.2, 9)
    for z in (-0.5, 0.0):
        leaf(w, V([0, 0.16, z]), unit(V([0.9, 0.35, 0.3])), 0.34, 0.1, LEAF)
        leaf(w, V([0, 0.16, z + 0.1]), unit(V([-0.9, 0.35, 0.2])), 0.34, 0.1, LEAF)
    w.ring((0, 0.13, -0.22), (0, 0, 1), 0.13, 0.026, ROPE, CLOTH, 10, 5)


def lying(w, body, head, legs, tail=None, horns=None, ears=None):
    """An animal over a shoulder: its legs hang down on one side, tied."""
    w.tube([(-0.52, 0.16, -0.02), (-0.4, 0.24, 0), (-0.1, 0.3, 0), (0.2, 0.3, 0), (0.44, 0.24, 0), (0.54, 0.2, 0.03)], [0.09, 0.19, 0.25, 0.25, 0.18, 0.1], body, CLOTH, 11)
    if w.woolly:
        for i in range(24):
            a, x = i * 2.4, -0.4 + 0.8 * ((i * 7) % 24) / 24
            r = 0.2 - 0.1 * abs(x)
            w.ball((x, 0.28 + r * math.sin(a), r * math.cos(a)), 0.1, body * w.dice.uniform(0.92, 1.05), CLOTH, 6)
    w.tube([(0.44, 0.26, 0), (0.6, 0.2, 0.08), (0.7, 0.06, 0.14)], [0.13, 0.1, 0.09], head, CLOTH, 8)
    w.tube([(0.68, 0.12, 0.12), (0.76, -0.02, 0.17), (0.8, -0.14, 0.2)], [0.1, 0.1, 0.055], head, CLOTH, 8)
    for s in (-1, 1):
        w.ball((0.74 + 0.02 * s, 0.05, 0.17 + 0.09 * s), 0.018, rgb(20, 18, 18), METAL, 5)
        if ears is not None:
            leaf(w, V([0.7, 0.12, 0.12 + 0.07 * s]), unit(V([0.1, -0.2, s])), 0.15, 0.04, ears)
        if horns is not None:
            w.tube([(0.68, 0.18, 0.12 + 0.05 * s), (0.62, 0.32, 0.12 + 0.09 * s), (0.5, 0.4, 0.12 + 0.13 * s), (0.4, 0.38, 0.12 + 0.15 * s)], [0.035, 0.03, 0.022, 0.008], horns, STONE, 5)
    for x, k in ((-0.36, -0.2), (-0.26, -0.13), (0.24, 0.13), (0.34, 0.2)):
        w.tube([(x, 0.18, 0.12), (x * 1.04, 0.0, 0.22), (x * 0.9, -0.24, 0.23)], [0.07, 0.045, 0.034], legs, CLOTH, 6)
        w.rod((x * 0.9, -0.24, 0.23), (x * 0.88, -0.31, 0.23), 0.04, rgb(40, 34, 32), METAL, 6)
    if tail is not None:
        w.tube([(-0.5, 0.18, 0), (-0.6, 0.12, 0.02), (-0.62, 0.0, 0.03)], [0.05, 0.05, 0.02], tail, CLOTH, 5)


def sheep(w):
    w.woolly = True
    lying(w, WOOL, SKIN, SKIN, WOOL, None, SKIN)


def goat(w):
    w.woolly = False
    c = rgb(222, 206, 180)
    lying(w, c, c * 0.95, rgb(120, 88, 60), rgb(120, 88, 60), rgb(90, 80, 70), rgb(190, 160, 130))
    w.tube([(0.79, -0.12, 0.2), (0.76, -0.26, 0.21)], [0.04, 0.008], rgb(120, 88, 60), CLOTH, 5)


def goose(w):
    """Held together at its feet; the neck hangs down."""
    white, orange = rgb(250, 250, 248), rgb(248, 140, 26)
    w.tube([(0, 0.12, -0.46), (0, 0.2, -0.28), (0, 0.22, 0.0), (0, 0.17, 0.24), (0, 0.12, 0.34)], [0.03, 0.15, 0.21, 0.15, 0.08], white, CLOTH, 11)
    w.tube([(0, 0.13, 0.3), (0, 0.06, 0.46), (0.02, -0.14, 0.52), (0.04, -0.34, 0.5)], [0.08, 0.055, 0.048, 0.05], white, CLOTH, 8)
    w.ball((0.045, -0.38, 0.5), (0.075, 0.09), white, CLOTH, 8)
    w.turned((0.05, -0.43, 0.5), (0.1, -1, 0.1), [(0, 0.045), (0.08, 0.035), (0.14, 0.0)], orange, METAL, 7)
    for s in (-1, 1):
        w.ball((0.045 + 0.065 * s, -0.37, 0.52), 0.013, rgb(20, 18, 18), METAL, 5)
        for i in range(3):
            leaf(w, V([0.15 * s, 0.26 - 0.05 * i, 0.16 - 0.03 * i]), unit(V([0.22 * s, -0.16 - 0.1 * i, -1])), 0.5 - 0.05 * i, 0.09, white * (0.96 - 0.05 * i), 0.1)
        w.tube([(0.07 * s, 0.3, -0.12), (0.05 * s, 0.42, -0.2)], 0.018, orange, METAL, 5)
        leaf(w, V([0.05 * s, 0.42, -0.2]), unit(V([0.3 * s, 0.9, -0.3])), 0.13, 0.05, orange, 0.0, 2)


def blowgun(w):
    """Long, out of cane with painted rings; held near the mouth."""
    cane = rgb(222, 178, 96)
    w.rod((0, 0, -0.5), (0, 0, 1.55), 0.036, cane, WOOD, 7)
    for z, c in ((-0.46, REDWOOD), (0.16, rgb(40, 150, 150)), (0.5, REDWOOD), (0.86, cane * 0.6), (1.2, rgb(40, 150, 150)), (1.5, REDWOOD)):
        w.rod((0, 0, z), (0, 0, z + 0.06), 0.046, c, CLOTH, 7)
    w.turned((0, 0, -0.5), (0, 0, -1), [(-0.02, 0.036), (0.05, 0.06), (0.05, 0.06), (0.05, 0.0, DARK)], cane, WOOD, 8)
    for s in (-1, 1):
        leaf(w, V([0, -0.04, 1.2]), unit(V([0.35 * s, -1, 0.1])), 0.24, 0.045, rgb(224, 60, 40) if s > 0 else rgb(250, 200, 40), 0.1)


def longbow(w):
    """Its grip at 0, the string towards the archer (-x), the arms up and down along z."""
    points = [(-0.2, 0, -0.82), (-0.13, 0, -0.74), (0.0, 0, -0.5), (0.06, 0, -0.22), (0.045, 0, 0), (0.06, 0, 0.22), (0.0, 0, 0.5), (-0.13, 0, 0.74), (-0.2, 0, 0.82)]
    w.tube(points, [0.014, 0.022, 0.03, 0.034, 0.032, 0.034, 0.03, 0.022, 0.014], rgb(158, 84, 38), WOOD, 7)
    w.rod((0.05, 0, -0.1), (0.05, 0, 0.1), 0.042, LEATHER, CLOTH, 7)
    w.tube([(-0.17, 0, -0.78), (-0.18, 0, 0.78)], 0.007, LINEN, CLOTH, 4)


def battleaxe(w):
    w.rod((0, 0, -0.4), (0, 0, 0.92), 0.036, DARK, WOOD, 7)
    for z in (-0.3, -0.16, -0.02):
        w.rod((0, 0, z), (0, 0, z + 0.05), 0.046, LEATHER, CLOTH, 7)
    for s in (-1, 1):
        a = np.linspace(-1, 1, 7)
        outer = [(s * (0.36 - 0.05 * t * t), 0, 0.72 + 0.27 * t) for t in a]
        inner = [(s * 0.05, 0, 0.72 + 0.08 * t) for t in a]
        half = [(s * 0.2, 0, 0.72 + 0.13 * t) for t in a]
        for y in (-1, 1):
            rows = V([inner, half, outer], float)
            rows[0, :, 1], rows[1, :, 1], rows[2, :, 1] = 0.035 * y, 0.022 * y, 0
            normal = V([0.0, y, 0.0])
            i = (np.arange(2)[:, None] * 7 + np.arange(6)).reshape(-1)
            w.add(rows.reshape(-1, 3), [normal] * 21, rows.reshape(-1, 3)[:, [0, 2]], np.concatenate([[IRON] * 7, [IRON * 1.1] * 7, [STEEL * 1.1] * 7]), METAL,
                  np.concatenate([np.stack([i, i + 7, i + 1], 1), np.stack([i + 1, i + 7, i + 8], 1)]))
    w.rod((0, 0, 0.62), (0, 0, 0.82), 0.06, IRON, METAL, 8)
    w.turned((0, 0, 0.9), (0, 0, 1), [(0, 0.04), (0.16, 0.0)], STEEL, METAL, 6)


def backpack(w):
    """A small catapult with straps, as somebody has it on the back."""
    for s in (-1, 1):
        w.beam((0.2 * s, 0.04, -0.4), (0.2 * s, 0.04, 0.42), 0.07, 0.07, OAK)
        w.beam((0.2 * s, 0.06, -0.1), (0.2 * s, 0.44, 0.06), 0.05, 0.05, REDWOOD)
        w.beam((0.2 * s, 0.06, 0.34), (0.2 * s, 0.44, 0.08), 0.05, 0.05, REDWOOD)
        w.tube([(0.12 * s, 0.0, -0.3), (0.12 * s, -0.14, -0.1), (0.12 * s, -0.14, 0.14), (0.12 * s, 0.0, 0.32)], 0.024, LEATHER, CLOTH, 5)
    w.rod((-0.25, 0.44, 0.07), (0.25, 0.44, 0.07), 0.04, IRON, METAL)
    w.rod((-0.25, 0.1, -0.02), (0.25, 0.1, -0.02), 0.06, ROPE, CLOTH)
    w.beam((0, 0.1, -0.02), (0, 0.34, -0.44), 0.06, 0.06, PINE)
    w.ball((0, 0.4, -0.5), (0.13, 0.09), IRON, METAL, 9, (0, -1, -0.3), True)
    w.ball((0, 0.43, -0.5), 0.09, rgb(150, 148, 146), STONE, 8)


def explosivearrow(w):
    """Three of them, tied: behind their points sits a small red pot with a fuse."""
    for x, y in ((-0.1, 0.05), (0.1, 0.05), (0.0, 0.18)):
        w.rod((x, y, -0.62), (x, y, 0.6), 0.02, PINE, WOOD, 5)
        w.turned((x, y, 0.6), (0, 0, 1), [(0, 0.045), (0.16, 0.0)], STEEL, METAL, 5)
        w.turned((x, y, 0.3), (0, 0, 1), [(0, 0.02), (0.05, 0.07), (0.16, 0.075), (0.22, 0.03)], rgb(206, 44, 32), STONE, 8)
        w.tube([(x, y + 0.06, 0.36), (x + 0.02, y + 0.13, 0.32), (x + 0.05, y + 0.14, 0.26)], 0.01, ROPE, CLOTH, 4)
        for a in (0.5, 2.6, 4.7):
            out = V([math.cos(a), math.sin(a), 0]) * 0.08
            at = V([x, y, -0.6])
            w.sheet([[at, at + out], [at + V([0, 0, 0.2]), at + out * 0.7 + V([0, 0, 0.18])]], LINEN, CLOTH, 0.008)
    w.ring((0, 0.09, -0.2), (0, 0, 1), 0.13, 0.018, ROPE, CLOTH, 10, 4)


WARES = {"gold-bar": goldbar, "sulfur": sulfur, "grapes": grapes, "wine": wine, "tequila": tequila, "oil": oil, "honey": honey, "mead": mead, "gunpowder": gunpowder,
         "ammo": ammo, "armor": armor, "agave": agave, "sunflowers": sunflowers, "sheep": sheep, "goat": goat, "goose": goose, "blowgun": blowgun, "longbow": longbow,
         "battle-axe": battleaxe, "backpack-catapult": backpack, "explosive-arrow": explosivearrow}


# How they are on a pile, where they are not as somebody carries them

def ingot(w):
    low, high, long, tall = 0.13, 0.085, 0.38, 0.19
    c = [V([a, b, z * long * (1 if b == 0 else 0.92)]) for z in (-1, 1) for a, b in ((-low, 0), (low, 0), (high, tall), (-high, tall))]
    for face in ((0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7), (0, 3, 2, 1), (4, 5, 6, 7)):
        p = V([c[i] for i in face])
        n = np.cross(p[1] - p[0], p[2] - p[0])
        n *= np.sign(n @ (p.mean(0) - V([0, tall / 2, 0])))
        w.add(p, [n] * 4, [(0, 0), (0.2, 0), (0.2, 0.7), (0, 0.7)], rgb(236, 196, 84), METAL, [[0, 1, 2], [0, 2, 3]])


def standing(w, body, head, legs, horns=None):
    """An animal that waits; it looks to the south."""
    w.tube([(0, 0.52, -0.5), (0, 0.56, -0.36), (0, 0.58, 0), (0, 0.58, 0.28), (0, 0.56, 0.42)], [0.1, 0.21, 0.25, 0.23, 0.12], body, CLOTH, 11)
    if w.woolly:
        for i in range(26):
            a, z = i * 2.4, -0.42 + 0.8 * ((i * 7) % 26) / 26
            r = 0.21 - 0.1 * abs(z)
            w.ball((r * math.cos(a), 0.58 + r * math.sin(a), z), 0.105, body * w.dice.uniform(0.92, 1.05), CLOTH, 6)
    w.tube([(0, 0.62, 0.36), (0, 0.8, 0.52), (0, 0.84, 0.6)], [0.14, 0.11, 0.1], body if w.woolly else head, CLOTH, 8)
    w.tube([(0, 0.88, 0.52), (0, 0.84, 0.66), (0, 0.74, 0.82)], [0.1, 0.1, 0.055], head, CLOTH, 8)
    for s in (-1, 1):
        w.ball((0.085 * s, 0.86, 0.66), 0.018, rgb(20, 18, 18), METAL, 5)
        leaf(w, V([0.08 * s, 0.9, 0.55]), unit(V([s, 0.1, -0.1])), 0.16, 0.045, legs)
        if horns is not None:
            w.tube([(0.05 * s, 0.94, 0.54), (0.08 * s, 1.08, 0.46), (0.12 * s, 1.12, 0.32), (0.14 * s, 1.06, 0.24)], [0.035, 0.03, 0.022, 0.008], horns, STONE, 5)
        for z in (-0.32, 0.28):
            w.tube([(0.13 * s, 0.45, z), (0.13 * s, 0.24, z + 0.02), (0.13 * s, 0.06, z)], [0.075, 0.045, 0.036], legs, CLOTH, 6)
            w.rod((0.13 * s, 0.06, z), (0.13 * s, 0.0, z + 0.01), 0.045, rgb(40, 34, 32), METAL, 6)
    w.tube([(0, 0.62, -0.48), (0, 0.52, -0.58), (0, 0.4, -0.6)], [0.05, 0.05, 0.02], body, CLOTH, 5)


def sheepstands(w):
    w.woolly = True
    standing(w, WOOL, SKIN, SKIN)


def goatstands(w):
    w.woolly = False
    c, brown = rgb(222, 206, 180), rgb(120, 88, 60)
    standing(w, c, c * 0.95, brown, rgb(90, 80, 70))
    w.tube([(0, 0.7, 0.78), (0, 0.56, 0.78)], [0.04, 0.008], brown, CLOTH, 5)


def goosestands(w):
    white, orange = rgb(250, 250, 248), rgb(248, 140, 26)
    w.tube([(0, 0.5, -0.46), (0, 0.42, -0.28), (0, 0.38, 0.0), (0, 0.42, 0.2), (0, 0.5, 0.3)], [0.03, 0.15, 0.22, 0.18, 0.1], white, CLOTH, 11)
    w.tube([(0, 0.46, 0.22), (0, 0.66, 0.36), (0, 0.86, 0.34), (0, 0.98, 0.36)], [0.11, 0.065, 0.05, 0.055], white, CLOTH, 8)
    w.ball((0, 1.0, 0.39), (0.085, 0.08), white, CLOTH, 8)
    w.turned((0, 0.99, 0.45), (0, -0.15, 1), [(0, 0.045), (0.08, 0.035), (0.15, 0.0)], orange, METAL, 7)
    for s in (-1, 1):
        w.ball((0.07 * s, 1.02, 0.42), 0.014, rgb(20, 18, 18), METAL, 5)
        for i in range(3):
            leaf(w, V([0.17 * s, 0.5 - 0.06 * i, 0.16 - 0.03 * i]), unit(V([0.12 * s, 0.05 - 0.05 * i, -1])), 0.55 - 0.05 * i, 0.1, white * (0.93 - 0.07 * i), 0.1)
        w.rod((0.09 * s, 0.24, 0.0), (0.09 * s, 0.03, 0.02), 0.022, orange, METAL, 5)
        leaf(w, V([0.09 * s, 0.03, -0.02]), unit(V([0.2 * s, 0.02, 1])), 0.17, 0.06, orange, 0.0, 2)


def sunflowersstand(w):
    for i, (x, z) in enumerate(((-0.14, 0.1), (0.15, 0.06), (0.0, -0.14))):
        head = V([x * 1.7, 0.86 - 0.13 * z / 0.14 + 0.05 * i, z * 1.2 + 0.1])
        w.tube([(x * 0.4, 0, z * 0.4), (x, 0.45, z), head], 0.028, GREEN, CLOTH, 5)
        flower(w, head, (x * 1.2, 0.75, 0.8), 0.2, 10)
        leaf(w, V([x * 0.8, 0.3, z * 0.8]), unit(V([x * 6, 0.4, z * 6 + 0.3])), 0.34, 0.1, LEAF)


def backpackstands(w):
    w.put((0, 0.42, 0), (-PI / 2 + 0.12, 0, 0))
    backpack(w)
    w.put()


PILED = {"gold-bar-piled": ingot, "sheep-piled": sheepstands, "goat-piled": goatstands, "goose-piled": goosestands, "sunflowers-piled": sunflowersstand, "backpack-catapult-piled": backpackstands}


def write(things):
    """Each of `things` as `wares/<name>.glb`; its dice follow from its place in the list."""
    folder, *wanted = sys.argv[sys.argv.index("--") + 1:]
    # (they are small: a quarter of the picture does)
    pictures = {"grain": glb.png(glb.half(glb.half(grain()))), "dress": glb.png(dress())}
    for number, (name, build) in enumerate(things.items()):
        if wanted and name not in wanted:
            continue
        w = Work(0.55, number + 1)
        build(w)
        file = glb.File()
        done = w.open()
        materials = looks(file, {k: p for k, p in pictures.items() if k == "grain" or len(done[True].triangles)})
        file.mesh(name, [(materials[own], shape) for own, shape in done.items() if len(shape.triangles)])
        path = Path(folder) / "wares" / f"{name}.glb"
        path.parent.mkdir(parents=True, exist_ok=True)
        file.save(path)
        print(f"{name}: {sum(len(s.triangles) for s in done.values())} triangles, {path.stat().st_size // 1024} kB")


if __name__ == "__main__":
    write(WARES | PILED)
