# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Wares of Widelands that no other game has, as in `wares.py`. What is a better kind of the same thing has the same shape
in other colours.
PYTHONDONTWRITEBYTECODE=1 blender -b --factory-startup --python wares_widelands.py -- FOLDER [names…]"""
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from wares import *  # noqa: E402,F403
from wares import write  # noqa: E402

RED, BLUE, PURPLE = rgb(196, 34, 30), rgb(34, 104, 190), rgb(128, 66, 168)
FUR, BRONZE, BLACK, GREY, ORANGE = rgb(118, 76, 42), rgb(206, 130, 50), rgb(44, 42, 48), rgb(144, 146, 152), rgb(222, 112, 40)
ALONG = V([0.0, 0.0, 1.0])


# Weapons and tools: the grip at 0, the end to the front

def edged(w, left, right, thick, colour=STEEL):
    """Metal that is thick in its middle and sharp at both sides: points (x, z) along each of them."""
    left, right = (V([(x, 0.0, z) for x, z in side], float) for side in (left, right))
    thick = np.broadcast_to(thick, len(left))
    for y in (1, -1):
        ridge = (left + right) / 2 + UP * (y * thick / 2)[:, None]
        for side in (left, right):
            for i in range(len(left) - 1):
                p = V([side[i], side[i + 1], ridge[i + 1], ridge[i]])
                n = np.cross(p[2] - p[0], p[3] - p[1])
                w.add(p, [n * (np.sign(n[1]) * y or 1)] * 4, p[:, [0, 2]], V(colour) * (1.12 if side is left else 0.94), METAL, [[0, 1, 2], [0, 2, 3]])


def shaft(w, begin, end, colour=OAK, thick=0.03, wrap=None):
    w.rod((0, 0, begin), (0, 0, end), thick, colour, WOOD, 7)
    if wrap is not None:
        for z in (-0.14, -0.05, 0.04, 0.13):
            w.rod((0, 0, z - 0.03), (0, 0, z + 0.03), thick * 1.3, wrap, CLOTH, 7)


def axehead(w, z, side, reach, wide, colour=STEEL, thick=0.07, beard=0.0):
    """`wide`: how long its edge is; `beard`: how far that reaches down."""
    rows = ((0.0, 0.07), (0.35, 0.08), (0.75, 0.5 * wide * 0.78), (1.0, 0.5 * wide))
    edged(w, [(side * reach * k * (0.86 if k == 1.0 else 1), z + half) for k, half in rows], [(side * reach * k * (0.86 if k == 1.0 else 1), z - half - beard * k * k) for k, half in rows], [thick, thick * 0.8, thick * 0.4, 0.0], colour)
    edged(w, [(side * reach * 0.86, z + wide * 0.5), (side * reach, z + wide * 0.2), (side * reach, z - wide * 0.2)],
          [(side * reach * 0.72, z + wide * 0.3), (side * reach * 0.7, z), (side * reach * 0.86, z - wide * 0.5 - beard)], 0.014, colour * 1.1)


def axe(w, colour=STEEL, reach=0.24, wide=0.24, beard=0.0, handle=OAK, back=None, wrap=None, collar=None, high=0.8):
    shaft(w, -0.36, high, handle, 0.032, wrap)
    z = high - 0.1
    axehead(w, z, 1, reach, wide, colour, beard=beard)
    w.rod((0, 0, z - 0.08), (0, 0, z + 0.08), 0.055, collar if collar is not None else colour * 0.8, METAL, 8)
    if back == "double":
        axehead(w, z, -1, reach, wide, colour, beard=beard)
    elif back == "spike":
        w.turned((-0.03, 0, z), (-1, 0, 0), [(0, 0.05), (0.16, 0.0)], colour, METAL, 6)
    else:
        w.beam((-0.1, 0, z), (0, 0, z), 0.07, 0.1, colour * 0.85, METAL)


def axbattle(w):
    axe(w, IRON * 1.25, 0.26, 0.32, handle=DARK, back="double", high=0.9)


def axbroad(w):
    axe(w, STEEL, 0.34, 0.46, 0.06, high=0.88)


def axbronze(w):
    axe(w, BRONZE, 0.25, 0.28, 0.03, high=0.84)


def axsharp(w):
    axe(w, STEEL * 1.1, 0.27, 0.28, 0.05, back="spike", high=0.84)


def axwarriors(w):
    axe(w, STEEL * 1.1, 0.34, 0.5, handle=DARK, back="double", wrap=RED, collar=GOLD, high=0.94)
    w.ball((0, 0, 0.94), 0.055, GOLD, METAL, 8)


def spear(w, colour=STEEL, shaft_=OAK, wide=0.12, long=0.34, collar=None, band=None, foot=None):
    shaft(w, -0.75, 1.02, shaft_, 0.027)
    if colour is not None:
        edged(w, [(0.03, 1.0), (wide / 2, 1.0 + long * 0.3), (0.0, 1.0 + long)], [(-0.03, 1.0), (-wide / 2, 1.0 + long * 0.3), (0.0, 1.0 + long)], [0.06, 0.05, 0.0], colour)
        w.turned((0, 0, 0.9), ALONG, [(0, 0.032), (0.02, 0.042), (0.14, 0.036)], collar if collar is not None else colour * 0.8, METAL, 8)
    if band is not None:
        for z in (0.68, 0.74, 0.8):
            w.ring((0, 0, z), ALONG, 0.033, 0.018, band, CLOTH, 9, 4)
    if foot is not None:
        w.turned((0, 0, -0.74), (0, 0, -1), [(-0.14, 0.03), (-0.1, 0.042), (0, 0.042), (0.08, 0.0)], foot, METAL, 8)


def spearadvanced(w):
    spear(w, STEEL * 1.1, wide=0.17, long=0.38, collar=GOLD, foot=GOLD)
    w.turned((0, 0, 0.7), ALONG, [(0, 0.03), (0.02, 0.055), (0.16, 0.055), (0.18, 0.03)], BLUE, CLOTH, 9)
    for s in (-1, 1):
        edged(w, [(0.03 * s, 0.98), (0.17 * s, 1.08)], [(0.03 * s, 0.92), (0.17 * s, 1.08)], [0.05, 0.0], GOLD)


def spearhardened(w):
    """Its end was held into the fire."""
    spear(w, None, rgb(150, 86, 48), band=RED)
    w.turned((0, 0, 0.98), ALONG, [(0, 0.027, rgb(80, 50, 36)), (0.06, 0.03, BLACK), (0.3, 0.0, BLACK)], BLACK, WOOD, 7)


def spearheavy(w):
    spear(w, IRON * 1.2, DARK, 0.22, 0.44, foot=IRON)


def spearstone(w):
    spear(w, GREY * 1.1, PINE, 0.16, 0.28, collar=ROPE)
    for z in (0.9, 0.94, 0.98):
        w.ring((0, 0, z), ALONG, 0.04, 0.014, ROPE, CLOTH, 8, 4)


def spearwar(w):
    spear(w, STEEL * 1.1, DARK, 0.2, 0.4, collar=GOLD, foot=IRON)
    for i in range(7):
        a = i * 2 * PI / 7
        out = V([math.cos(a), math.sin(a), 0])
        leaf(w, out * 0.03 + ALONG * 0.88, unit(out * 0.5 - ALONG), 0.26, 0.05, RED if i % 3 else GOLD, 0.1, 2)


def spearwooden(w):
    spear(w, None, PINE)
    w.turned((0, 0, 1.0), ALONG, [(0, 0.027), (0.26, 0.0)], PINE * 1.15, WOOD, 7)


def prongs(w, z, way, colour, size=1.0, barbs=True):
    """The head of a trident; `way` 1 or -1 along z."""
    w.turned((0, 0, z - 0.06 * way), (0, 0, way), [(0, 0.032), (0.02, 0.045), (0.12, 0.04)], colour * 0.85, METAL, 8)
    for s in (-1, 1):
        w.tube([(0, 0, z), (0.08 * s * size, 0, z + 0.02 * way), (0.15 * s * size, 0, z + 0.1 * way * size), (0.16 * s * size, 0, z + 0.3 * way * size)], 0.022 * size, colour, METAL, 5)
    w.rod((0, 0, z), (0, 0, z + 0.34 * way * size), 0.022 * size, colour, METAL, 6)
    for x, far in ((-0.16, 0.28), (0.0, 0.32), (0.16, 0.28)):
        x, a, b = x * size, z + far * way * size, z + (far + 0.16) * way * size
        half = 0.05 * size if barbs else 0.03
        edged(w, [(x + 0.02, a), (x + half, a + 0.01 * way), (x, b)], [(x - 0.02, a), (x - half, a + 0.01 * way), (x, b)], [0.04, 0.035, 0.0], colour * 1.08)


def tridentlight(w):
    shaft(w, -0.75, 0.86)
    prongs(w, 0.84, 1, BRONZE * 0.85, 0.85, False)


def tridentlong(w):
    shaft(w, -0.95, 0.96)
    prongs(w, 0.94, 1, BRONZE * 1.1)


def tridentsteel(w):
    shaft(w, -0.95, 0.96)
    prongs(w, 0.94, 1, STEEL)


def tridentdouble(w):
    shaft(w, -0.75, 0.86, REDWOOD)
    prongs(w, 0.84, 1, STEEL)
    prongs(w, -0.73, -1, STEEL)


def tridentheavy(w):
    shaft(w, -0.75, 0.86, DARK, 0.038)
    for z in (-0.5, -0.3, 0.3, 0.5):
        w.rod((0, 0, z - 0.05), (0, 0, z + 0.05), 0.052, GOLD, METAL, 8)
    prongs(w, 0.84, 1, STEEL * 1.1, 1.3)
    prongs(w, -0.73, -1, STEEL * 1.1, 1.3)


def sword(w, wide=0.1, long=0.95, hilt=STEEL, grip=DARK, turn_=0.0, at=(0, 0, 0)):
    w.put(at, (0, turn_, 0))
    w.rod((0, 0, -0.14), (0, 0, 0.1), 0.028, grip, CLOTH, 7)
    w.ball((0, 0, -0.17), 0.045, hilt, METAL, 8)
    w.beam((-0.15, 0, 0.12), (0.15, 0, 0.12), 0.05, 0.05, hilt, METAL)
    for s in (-1, 1):
        w.ball((0.15 * s, 0, 0.12), 0.034, hilt, METAL, 6)
    half = wide / 2
    edged(w, [(half * 0.9, 0.13), (half, long * 0.5), (half * 0.95, long * 0.82), (0, long)], [(-half * 0.9, 0.13), (-half, long * 0.5), (-half * 0.95, long * 0.82), (0, long)], [0.04, 0.036, 0.03, 0.0], STEEL)
    w.put()


def swordbroad(w):
    sword(w, 0.21, 0.92, GOLD)


def sworddouble(w):
    """Two, crossed."""
    sword(w, 0.1, 0.95, GOLD, RED, 0.5, (-0.2, 0.03, -0.1))
    sword(w, 0.1, 0.95, GOLD, RED, -0.5, (0.2, 0.075, -0.1))


def machete(w):
    w.rod((0, 0, -0.16), (0, 0, 0.12), 0.034, REDWOOD, WOOD, 7)
    w.ball((0, 0, -0.17), 0.045, REDWOOD, WOOD, 7)
    edged(w, [(0.03, 0.1), (0.05, 0.4), (0.09, 0.62), (0.02, 0.8)], [(-0.04, 0.1), (-0.04, 0.4), (-0.04, 0.62), (-0.03, 0.78)], [0.03, 0.03, 0.026, 0.0], STEEL)


def chisel(w):
    w.turned((0, 0, -0.14), ALONG, [(0, 0), (0, 0.04), (0.06, 0.055), (0.18, 0.042), (0.26, 0.034), (0.26, 0.034), (0.26, 0)], OAK, WOOD, 9)
    w.rod((0, 0, 0.11), (0, 0, 0.16), 0.038, BRASS, METAL, 8)
    edged(w, [(0.03, 0.14), (0.03, 0.34), (0.055, 0.46)], [(-0.03, 0.14), (-0.03, 0.34), (-0.055, 0.46)], [0.045, 0.04, 0.0], STEEL)


def hookpole(w):
    shaft(w, -0.75, 1.2, PINE, 0.026)
    a = np.linspace(0, 3.6, 7)
    w.turned((0, 0, 1.1), ALONG, [(0, 0.032), (0.14, 0.03)], IRON, METAL, 8)
    w.tube([(0, 0, 1.2)] + [(0.13 - 0.13 * math.cos(x), 0, 1.3 + 0.13 * math.sin(x)) for x in a], [0.026] * 7 + [0.006], STEEL, METAL, 6)


def milkingtongs(w):
    """Two bent bars that turn about a pin."""
    for s in (-1, 1):
        y = 0.018 * s
        w.tube([(0.03 * s, y, -0.2), (0.09 * s, y, -0.1), (0.1 * s, y, 0.0), (0.05 * s, y, 0.13), (-0.02 * s, y, 0.22), (-0.11 * s, y, 0.32), (-0.13 * s, y, 0.44), (-0.03 * s, y, 0.54)], 0.022, BRONZE * 0.8, METAL, 6)
    w.rod((0, -0.05, 0.2), (0, 0.05, 0.2), 0.03, STEEL, METAL, 8)


def needles(w):
    """Three long ones and a red thread through their eyes."""
    for i, x in enumerate((-0.09, 0.0, 0.09)):
        w.turned((x * 0.5, 0, -0.16), (x * 1.4, 0, 1), [(0, 0.008), (0.02, 0.016), (0.4, 0.012), (0.62, 0)], STEEL, METAL, 5)
        w.ring((x * 0.5 - x * 0.05, 0, -0.18), UP, 0.026, 0.008, STEEL, METAL, 8, 4)
    w.tube([(-0.05, 0, -0.18), (0, 0.03, -0.24), (0.05, 0, -0.18), (0.16, 0.0, -0.1), (0.13, 0.03, 0.08), (0.2, 0, 0.2), (0.15, 0.0, 0.36)], 0.013, RED, CLOTH, 5)


# What one wears: it lies, the neck to the front

def shirt(w, colour, stuff=CLOTH, sleeves=None, trim=None, hem=None, belt=None, long=0.76, part=0.24):
    """Gives how high its front is at x, z. `sleeves` False: it has none."""
    begin = 0.38 - long

    def size(z):
        t = (z + 0.38) / 0.76
        return (0.3 + 0.03 * math.cos(t * 5), 0.15 + 0.04 * math.sin(t * 2.6)) if z < 0.3 else (0.27, 0.11)

    rows = []
    for z in np.linspace(begin, 0.38, 7):
        wide, deep = size(z)
        rows.append([(wide * math.cos(a), 0.19 + deep * math.sin(a), z) for a in np.linspace(0, 2 * PI, w.many(16, 8) + 1)])
    w.sheet(rows, colour, stuff, 0.02)
    w.sheet([rows[-1], [(x * 0.42, 0.19 + (y - 0.19) * 0.7, 0.43) for x, y, _ in rows[-1]]], colour * 0.95, stuff, 0.02)
    if hem is not None:
        w.tube(rows[0][:-1], 0.032, hem, CLOTH, 5, True)
    if trim is not None:
        w.ring((0, 0.2, 0.43), (0, 0.25, 1), 0.115, 0.035, trim, CLOTH, 12, 5)
    if sleeves is not False:
        c = colour if sleeves is None else sleeves
        for s in (-1, 1):
            w.tube([(0.2 * s, 0.19, 0.31), (0.33 * s, 0.18, 0.27), (0.46 * s, 0.15, 0.27 - part)], [0.1, 0.11, 0.1], c, stuff, 8)
            if hem is not None:
                w.ring((0.46 * s, 0.15, 0.27 - part), (0.5 * s, -0.1, -part * 2), 0.095, 0.026, hem, CLOTH, 9, 4)
    if belt is not None:
        wide, deep = size(-0.1)
        w.tube([(wide * 1.04 * math.cos(a), 0.19 + deep * 1.08 * math.sin(a), -0.1) for a in np.linspace(0, 2 * PI, 11)[:-1]], 0.032, belt, CLOTH, 5, True)
    return lambda x, z: 0.19 + size(z)[1] * math.sqrt(max(1 - (x / size(z)[0]) ** 2, 0)) + 0.012


def front(w, at, points, colour, thick=0.016, stuff=CLOTH, lift=0.0):
    """A patch that lies on a shirt: rows of points (x, z)."""
    w.sheet([[(x, at(x, z) + lift, z) for x, z in row] for row in points], colour, stuff, thick)


def band(x0, x1, z0, z1, n=4, rows=3):
    return [[(x, z) for x in np.linspace(x0, x1, n)] for z in np.linspace(z0, z1, rows)]


def rings(w, at, z0=-0.34, z1=0.3):
    """The rings of chain mail, as rows of them."""
    for i, z in enumerate(np.linspace(z0, z1, 9)):
        points = [(x, at(x, z), z + 0.012 * (-1) ** k) for k, x in enumerate(np.linspace(-0.27, 0.27, 11))]
        w.tube(points, 0.012, IRON * (1.15 if i % 2 else 0.8), METAL, 4)


def chain(w):
    at = shirt(w, IRON, METAL, trim=IRON * 1.3, hem=IRON * 1.3)
    rings(w, at)


def gilded(w):
    at = shirt(w, IRON * 0.9, METAL, trim=GOLD, hem=IRON * 1.2)
    rings(w, at, -0.34, -0.1)
    front(w, at, [[(x * k, z) for x in np.linspace(-1, 1, 6)] for k, z in ((0.03, -0.18), (0.16, -0.06), (0.21, 0.06), (0.22, 0.18), (0.2, 0.29))], GOLD, 0.03, METAL, 0.022)
    w.beam((0, at(0, -0.14) + 0.02, -0.14), (0, at(0, 0.2) + 0.02, 0.28), 0.03, 0.03, GOLD * 1.2, METAL)


def wooden(w):
    """Boards, tied to each other."""
    for y, c in ((0.04, 0.85), (0.34, 1.0)):
        for i in range(5):
            x = (i - 2) * 0.118
            end = 0.36 if i in (0, 4) else 0.28 if i in (1, 3) else 0.2
            deep = -0.05 * (i - 2) ** 2 / 4 * (1 if y > 0.2 else -1)
            w.beam((x, y + deep, -0.36), (x, y + deep, end), 0.112, 0.035, OAK * c * w.dice.uniform(0.9, 1.1))
    for z in (-0.28, -0.02, 0.16):
        w.tube([(x, y, z) for x, y in ((-0.31, 0.19), (-0.27, 0.32), (0, 0.378), (0.27, 0.32), (0.31, 0.19), (0.27, 0.06), (0, 0.01), (-0.27, 0.06))], 0.022, ROPE, CLOTH, 5, True)
    for s in (-1, 1):
        w.tube([(0.23 * s, 0.3, 0.34), (0.23 * s, 0.24, 0.45), (0.23 * s, 0.12, 0.45), (0.23 * s, 0.07, 0.34)], 0.026, ROPE, CLOTH, 5)


def garment(w):
    at = shirt(w, FUR, trim=WOOL, hem=WOOL)
    front(w, at, band(-0.025, 0.025, -0.36, 0.34, 2, 4), FUR * 0.5)
    for s in (-1, 1):
        w.tube([(0.03 * s, at(0.03, 0.14), 0.12), (0.09 * s, at(0.09, 0.3) + 0.01, 0.3), (0.1 * s, 0.27, 0.42)], [0.02, 0.05, 0.05], WOOL, CLOTH, 6)


def garmentold(w):
    """Rags."""
    grey = rgb(132, 126, 108)
    at = shirt(w, grey, trim=grey * 0.7)
    for i in range(8):
        x = -0.25 + i * 0.07
        w.plate([(x - 0.035, at(x, -0.36) - 0.02, -0.36), (x + 0.035, at(x, -0.36) - 0.02, -0.36), (x + 0.01, 0.2, -0.43 - 0.05 * (i % 3))], 0.014, grey * (0.8 + 0.1 * (i % 3)), CLOTH)
    for x, z, c in ((-0.13, 0.1, rgb(150, 100, 56)), (0.12, -0.12, grey * 0.55), (0.06, 0.2, grey * 0.6), (-0.1, -0.2, rgb(110, 100, 84))):
        front(w, at, band(x - 0.05, x + 0.05, z - 0.05, z + 0.045, 2, 2), c)


def garmentstudded(w):
    at = shirt(w, rgb(104, 46, 34), trim=IRON * 1.2, hem=IRON * 1.1)
    for z in (-0.25, -0.1, 0.05, 0.2):
        for x in (-0.19, -0.065, 0.065, 0.19):
            w.ball((x, at(x, z) - 0.005, z), (0.03, 0.03), STEEL * 1.1, METAL, 5, UP, True)


def garmentgolden(w):
    at = shirt(w, rgb(216, 186, 142), trim=GOLD, hem=GOLD, belt=GOLD)
    front(w, at, band(-0.03, 0.03, -0.36, 0.34, 2, 4), GOLD, 0.024, METAL)
    for s in (-1, 1):
        for z in (-0.24, 0.05, 0.19):
            w.ball((0.14 * s, at(0.14, z) - 0.005, z), (0.034, 0.03), GOLD, METAL, 6, UP, True)


def tunic(w):
    shirt(w, GREEN * 1.05, trim=GREEN * 0.6, belt=rgb(176, 110, 50))


def vest(w):
    """Quilted."""
    c = rgb(224, 198, 158)
    at = shirt(w, c, sleeves=False, trim=c * 0.8, hem=c * 0.8)
    for k in range(-4, 5):
        for s in (-1, 1):
            points = [(x, z) for z in np.linspace(-0.35, 0.33, 7) for x in [k * 0.11 + s * (z + 0.01) * 0.6] if abs(x) < 0.26]
            if len(points) > 1:
                w.tube([(x, at(x, z) - 0.002, z) for x, z in points], 0.009, c * 0.62, CLOTH, 4)


def protector(w):
    c = rgb(164, 92, 56)
    at = shirt(w, c, sleeves=rgb(208, 150, 74), trim=c * 0.7, hem=c * 0.7, belt=GREEN * 1.2, part=0.12)
    for x in (-0.18, -0.06, 0.06, 0.18):
        w.tube([(x, at(x, z), z) for z in (-0.34, -0.16)], 0.014, c * 0.6, CLOTH, 4)
        w.tube([(x, at(x, z), z) for z in (-0.04, 0.12, 0.3)], 0.014, c * 0.6, CLOTH, 4)


def tabard(w):
    at = shirt(w, BLUE, sleeves=False, trim=BLUE * 0.6, hem=BLUE * 0.6)
    front(w, at, band(-0.035, 0.035, -0.28, 0.27, 2, 5), WOOL)
    front(w, at, band(-0.16, 0.16, 0.05, 0.12, 6, 2), WOOL, 0.02)


def tabardgolden(w):
    at = shirt(w, BLUE, sleeves=False, trim=GOLD, hem=GOLD)
    for s in (-1, 1):
        front(w, at, band(0.18 * s, 0.22 * s, -0.36, 0.28, 2, 6), GOLD, 0.022, METAL, 0.012)
    front(w, at, [[(x * k, z) for x in (-1, -0.3, 0.3, 1)] for k, z in ((0.005, -0.18), (0.11, 0.02), (0.005, 0.22))], GOLD, 0.03, METAL)


def coat(w):
    at = shirt(w, RED, trim=WOOL, hem=GOLD, belt=GOLD)
    front(w, at, [[(x * k, z) for x in (-1, -0.4, 0.4, 1)] for k, z in ((0.14, -0.35), (0.11, -0.12), (0.15, 0.1), (0.12, 0.28))], rgb(214, 150, 50), 0.022)
    for s in (-1, 1):
        for i in range(5):
            w.ball((s * (0.15 + 0.06 * i), 0.3 - 0.012 * i * i, 0.33 - 0.02 * i), 0.055, WOOL * w.dice.uniform(0.92, 1.04), CLOTH, 6)


def helm(w, colour, rim=None, cheeks=True, nose=True, high=0.3, ridge=None, foot=0.17):
    """It looks to the front."""
    rim = colour * 0.75 if rim is None else rim
    k = np.linspace(0, 1, 6)
    w.turned((0, foot, 0), UP, [(high * math.sin(t * PI / 2), 0.25 * math.cos(t * PI / 2) ** 0.8) for t in k], colour, METAL, 14)
    w.turned((0, foot, 0), UP, [(0.02, 0.24, BLACK), (high * 0.6, 0.18, BLACK), (high * 0.8, 0, BLACK)], BLACK, CLOTH, 10)
    w.ring((0, foot + 0.01, 0), UP, 0.25, 0.026, rim, METAL, 14, 5)
    if cheeks:
        for s in (-1, 1):
            w.sheet([[(s * 0.25 * math.cos(a) * k, y, 0.25 * math.sin(a) * k) for a in (t, t + 0.35, t + 0.7)] for y, k, t in ((foot, 1.0, 0.1), (foot * 0.45, 0.97, 0.18), (0.0, 0.9, 0.35))], colour * 0.9, METAL, 0.022)
        w.sheet([[(0.25 * math.sin(a) * k, y, -0.25 * math.cos(a) * k) for a in np.linspace(-1, 1, 6)] for y, k in ((foot, 1.0), (foot * 0.3, 1.1))], colour * 0.85, METAL, 0.022)
    if nose:
        w.beam((0, foot + 0.02, 0.255), (0, foot * 0.35, 0.265), 0.045, 0.025, rim, METAL)
    if ridge is not None:
        w.tube([(0, foot + 0.005 + (high + 0.008) * math.sin(a), 0.26 * math.cos(a)) for a in np.linspace(0, PI, 9)], 0.024, ridge, METAL, 5)


def helmet(w):
    helm(w, STEEL, ridge=IRON)


def helmetarmor(w):
    """A red crest from the front to the back."""
    helm(w, STEEL, IRON)
    rows = [[(0, 0.17 + r * 0.3 * math.sin(a) + 0.01, r * 0.25 * math.cos(a)) for r in (1.0, 1.25, 1.5)] for a in np.linspace(0.5, PI + 0.1, 9)]
    w.sheet(rows, RED, CLOTH, 0.07)


def helmetgolden(w):
    helm(w, GOLD, rgb(236, 150, 40), ridge=rgb(236, 150, 40))
    w.ball((0, 0.2, 0.25), (0.045, 0.04), RED, METAL, 7, ALONG, True)
    w.turned((0, 0.46, 0), UP, [(0, 0.05), (0.03, 0.03), (0.06, 0.05), (0.12, 0.0)], RED, CLOTH, 7)


def helmetmask(w):
    """It covers the face."""
    helm(w, STEEL, IRON, nose=False)
    w.sheet([[(0.245 * math.sin(a) * k, y, 0.255 * math.cos(a) * k) for a in np.linspace(-1.1, 1.1, 7)] for y, k in ((0.19, 1.0), (0.1, 1.02), (0.02, 0.9), (-0.0, 0.8))], GREY * 1.05, METAL, 0.024)
    for s in (-1, 1):
        w.ball((0.095 * s, 0.135, 0.243), (0.042, 0.016), BLACK, CLOTH, 7, (0.35 * s, 0, 1), True)
        w.tube([(0.04 * s, 0.175, 0.265), (0.1 * s, 0.187, 0.25), (0.16 * s, 0.17, 0.21)], 0.014, STEEL, METAL, 4)
    w.beam((0, 0.17, 0.262), (0, 0.085, 0.285), 0.035, 0.04, STEEL, METAL)
    w.beam((-0.05, 0.045, 0.245), (0.05, 0.045, 0.245), 0.02, 0.018, BLACK, CLOTH)


def helmetwar(w):
    helm(w, GREY, GOLD, ridge=GOLD)
    horn = rgb(240, 222, 184)
    for s in (-1, 1):
        w.rod((0.2 * s, 0.25, 0), (0.28 * s, 0.27, 0), 0.062, GOLD, METAL, 9)
        w.tube([(0.26 * s, 0.265, 0), (0.37 * s, 0.3, 0), (0.44 * s, 0.4, 0), (0.44 * s, 0.53, 0), (0.39 * s, 0.63, 0)], [0.055, 0.05, 0.042, 0.027, 0.004], horn, STONE, 8)


def helmetwooden(w):
    helm(w, OAK, LINEN, ridge=LINEN, nose=False)


def shield(w):
    """Round; it lies with its boss up."""
    w.turned((0, 0, 0), UP, [(0.0, 0.0), (0.0, 0.4), (0.0, 0.4), (0.05, 0.4, IRON * 1.2), (0.05, 0.4, IRON * 1.2), (0.075, 0.3, IRON * 1.2), (0.075, 0.3, RED), (0.105, 0.17, RED), (0.105, 0.17, IRON * 1.3), (0.115, 0.0, IRON * 1.3)], IRON, METAL, 20)
    w.ring((0, 0.045, 0), UP, 0.4, 0.024, STEEL, METAL, 20, 5)
    w.ring((0, 0.08, 0), UP, 0.3, 0.014, GOLD, METAL, 18, 4)
    w.ball((0, 0.1, 0), (0.11, 0.1), GOLD, METAL, 10, half=True)
    for i in range(8):
        a = i * PI / 4
        w.ball((0.35 * math.cos(a), 0.055, 0.35 * math.sin(a)), (0.032, 0.03), GOLD, METAL, 6, half=True)


def boots(w, colour, sole=DARK, top=None, high=0.56):
    for s in (-1, 1):
        x = 0.16 * s
        w.turned((x, 0.06, -0.08), UP, [(0, 0.1), (0.14, 0.095), (high - 0.06, 0.125), (high - 0.06, 0.125), (high - 0.06, 0.1), (high - 0.06, 0.1), (high - 0.2, 0, BLACK)], colour, CLOTH, 10)
        w.tube([(x, 0.1, -0.13), (x, 0.11, 0.0), (x, 0.095, 0.14), (x, 0.075, 0.23)], [0.085, 0.105, 0.09, 0.055], colour, CLOTH, 9)
        w.plate([(x - 0.085, 0.02, -0.19), (x + 0.085, 0.02, -0.19), (x + 0.095, 0.02, 0.1), (x + 0.05, 0.02, 0.27), (x - 0.05, 0.02, 0.27), (x - 0.095, 0.02, 0.1)], 0.045, sole, CLOTH)
        if top is not None:
            w.ring((x, high - 0.02, -0.08), UP, 0.122, 0.034, top, CLOTH, 11, 5)
    return [-0.16, 0.16]


def bootssturdy(w):
    for x in boots(w, rgb(126, 74, 46)):
        for y, r in ((0.17, 0.105), (0.4, 0.118)):
            w.turned((x, y, -0.08), UP, [(0, r), (0.05, r + 0.002)], STEEL, METAL, 11)
        w.ball((x, 0.08, 0.15), (0.1, 0.13), STEEL, METAL, 8, (0, 0.25, 1), True)


def bootsswift(w):
    for x in boots(w, rgb(134, 78, 46), top=WOOL):
        side = 1 if x > 0 else -1
        for i in range(4):   # a wing
            leaf(w, V([x + 0.11 * side, 0.24 + 0.05 * i, -0.08]), unit(V([0.25 * side, 0.15 + 0.22 * i, -1])), 0.3 - 0.03 * i, 0.055, WOOL, 0.1, 2)


def bootshero(w):
    for x in boots(w, RED, BLACK, GOLD):
        for y in (0.2, 0.29, 0.38, 0.47):
            w.ball((x, y, 0.025 + (y - 0.2) * 0.06), (0.035, 0.025), GOLD, METAL, 6, ALONG, True)
        w.turned((x, 0.15, -0.08), UP, [(0, 0.104), (0.035, 0.103)], GOLD, METAL, 11)


# What is carried

def logs(w, bark, heart):
    for i, (x, y) in enumerate(((-0.14, 0.13), (0.14, 0.13), (0.0, 0.35))):
        z = w.dice.uniform(-0.04, 0.04)
        c = bark * w.dice.uniform(0.88, 1.12)
        w.turned((x, y, z - 0.56), ALONG, [(0, 0, heart * 0.8), (0, 0.06, heart), (0, 0.115, heart), (0, 0.115, heart), (0.0, 0.132), (0.5, 0.127), (1.12, 0.13), (1.12, 0.13), (1.12, 0.113, heart), (1.12, 0.113, heart), (1.121, 0.06, heart * 0.85), (1.12, 0, heart)], c, WOOD, 10)


def balsa(w):
    logs(w, rgb(226, 204, 168), rgb(250, 234, 204))


def ironwood(w):
    logs(w, rgb(116, 44, 34), rgb(214, 112, 84))


def rubber(w):
    for i, (x, y, z) in enumerate(((-0.17, 0.15, 0.13), (0.17, 0.15, 0.13), (-0.16, 0.15, -0.19), (0.17, 0.15, -0.19), (0.0, 0.38, -0.03))):
        w.ball((x, y, z), (0.17, 0.15), BLACK * w.dice.uniform(0.9, 1.5), METAL, 11)


def openbasket(w):
    """An empty one with a handle."""
    w.turned((0, 0, 0), UP, [(0, 0), (0, 0.24), (0, 0.24), (0.17, 0.3), (0.34, 0.33), (0.34, 0.33), (0.34, 0.3), (0.34, 0.3), (0.08, 0.22, DARK), (0.06, 0, DARK)], PINE, CLOTH, 14)
    for y, r in ((0.34, 0.32), (0.2, 0.312), (0.08, 0.275)):
        w.ring((0, y, 0), UP, r, 0.024, PINE * 0.75, CLOTH, 14, 5)
    w.tube([(0, 0.34 + 0.34 * math.sin(a), 0.31 * math.cos(a)) for a in np.linspace(0, PI, 9)], 0.028, OAK, CLOTH, 6)


def strongbeer(w):
    """A tankard of wood with foam."""
    w.turned((0, 0, 0), UP, [(0, 0), (0, 0.23), (0, 0.23), (0.25, 0.215), (0.5, 0.2), (0.5, 0.2)], REDWOOD, WOOD, 13)
    for y in (0.05, 0.36):
        w.turned((0, y, 0), UP, [(0, 0.236 - y * 0.05), (0.06, 0.233 - y * 0.05)], STEEL, METAL, 13)
    w.tube([(0.2, 0.42, 0), (0.33, 0.43, 0), (0.38, 0.33, 0), (0.36, 0.17, 0), (0.22, 0.11, 0)], 0.036, REDWOOD * 0.8, WOOD, 6)
    for i in range(9):
        a, r = i * 2.4, 0.15 * math.sqrt(i / 8)
        w.ball((r * math.cos(a), 0.52 + 0.07 * (1 - r / 0.15), r * math.sin(a)), (0.1, 0.085), WOOL, CLOTH, 7)
    w.tube([(-0.17, 0.5, 0.09), (-0.2, 0.43, 0.11), (-0.205, 0.3, 0.11)], [0.045, 0.035, 0.02], WOOL, CLOTH, 5)


def roots(w, colour, cut, tops, wide):
    for i, (x, y) in enumerate(((-0.2, 0.09), (0.0, 0.09), (0.2, 0.09), (-0.1, 0.25), (0.1, 0.25))):
        bend, c = w.dice.uniform(-0.04, 0.04), colour * w.dice.uniform(0.85, 1.15)
        w.tube([(x, y, 0.36), (x, y, 0.28), (x + bend, y, 0.0), (x * 0.9, y * 0.95, -0.28), (x * 0.8 - bend, y * 0.8, -0.5)], [wide * 0.85, wide, wide * 0.85, wide * 0.5, 0.012], c, STONE, 8)
        w.turned((x, y, 0.355), ALONG, [(0, wide * 0.86), (0.012, 0)], cut, CLOTH, 8)
        if tops is not None:
            for s in (-1, 0, 1):
                leaf(w, V([x, y, 0.35]), unit(V([0.45 * s, 0.25, 1])), 0.22, 0.035, tops, 0.15, 2)
    w.tube([(-0.3, 0.05, 0.1), (-0.2, 0.3, 0.1), (0, 0.36, 0.1), (0.2, 0.3, 0.1), (0.3, 0.05, 0.1)], 0.018, ROPE, CLOTH, 4)


def blackroot(w):
    roots(w, rgb(82, 62, 50), rgb(150, 110, 130), LEAF, 0.085)


def cassava(w):
    roots(w, rgb(152, 84, 48), rgb(250, 244, 230), None, 0.105)


def sack(w, cloth, filled, rope=ROPE, pieces=None):
    """An open one."""
    w.turned((0, 0, 0), UP, [(0, 0), (0, 0.22), (0, 0.22), (0.08, 0.3), (0.26, 0.31), (0.4, 0.24), (0.47, 0.28), (0.47, 0.28), (0.455, 0.22), (0.455, 0.22, filled), (0.51, 0.12, filled), (0.53, 0, filled)], cloth, CLOTH, 14)
    w.ring((0, 0.39, 0), UP, 0.25, 0.022, rope, CLOTH, 14, 5)
    if pieces is not None:
        for i in range(16):
            a, r = i * 2.4, 0.2 * math.sqrt((i + 0.4) / 16)
            w.ball((r * math.cos(a), 0.475 + 0.055 * (1 - (r / 0.2) ** 2), r * math.sin(a)), (0.03, 0.05), pieces * w.dice.uniform(0.8, 1.2), METAL, 5, unit(w.dice.normal(size=3)))


def rootflour(w):
    sack(w, rgb(188, 184, 172), rgb(146, 92, 172), PURPLE)


def cocoa(w):
    sack(w, rgb(176, 124, 72), DARK, pieces=rgb(122, 62, 36))


def bricks(w):
    c = rgb(186, 70, 54)
    for y, row in ((0.085, ((-0.21, 0.16), (0.21, 0.16), (-0.21, -0.17), (0.21, -0.17))), (0.265, ((-0.1, 0.0), (0.24, 0.02))), (0.445, ((0.02, 0.0),))):
        for x, z in row:
            long = (0.38, 0.165, 0.29) if y < 0.2 else (0.29, 0.165, 0.46)
            w.block((x, y, z), long, c * w.dice.uniform(0.88, 1.12), 0.01, w.dice.uniform(-0.06, 0.06))


def clay(w):
    for at, size, turn_ in (((-0.03, 0.15, 0.0), (0.56, 0.3, 0.66), 0.1), ((0.06, 0.34, 0.03), (0.34, 0.2, 0.4), 0.6)):
        c = rgb(160, 92, 62)
        w.ball(at, (size[2] * 0.5, size[1] * 0.56), c * w.dice.uniform(0.95, 1.1), STONE, 12)
    for i in range(6):
        a = i * 1.05
        w.ball((0.27 * math.cos(a), 0.1, 0.27 * math.sin(a)), (0.13, 0.1), rgb(160, 92, 62) * w.dice.uniform(0.85, 1.12), STONE, 7)


def chocolate(w):
    """A pot of clay with a spoon."""
    brown = rgb(112, 54, 30)
    w.turned((0, 0, 0), UP, [(0, 0), (0, 0.15), (0, 0.15), (0.14, 0.25), (0.3, 0.3), (0.42, 0.28), (0.46, 0.31), (0.46, 0.31), (0.46, 0.27), (0.46, 0.27), (0.4, 0.26, brown), (0.4, 0.26, brown), (0.405, 0, brown)], CLAY, STONE, 14)
    w.turned((0, 0.27, 0), UP, [(0, 0.3), (0.05, 0.306)], RED, STONE, 14)
    w.turned((0, 0.452, 0), UP, [(0, 0.316), (0.02, 0.314)], LINEN, STONE, 14)
    w.rod((0.05, 0.38, 0), (0.24, 0.72, -0.06), 0.024, PINE, WOOD, 6)
    w.ball((0.25, 0.74, -0.06), 0.04, PINE, WOOD, 6)


def folded(w, colour, tie=None, layers=3):
    for i in range(layers):
        y, c = 0.065 + i * 0.115, colour * (0.88 + 0.08 * i)
        long = 0.36 - 0.012 * i
        w.sheet([[(x, y + h, z) for z in np.linspace(-long, long, 3)] for x, h in ((0.27, -0.045), (-0.24, -0.045), (-0.3, 0.0), (-0.24, 0.045), (0.27, 0.045), (0.285, 0.0), (0.27, -0.045))], c, CLOTH, 0.012)
        for s in (-1, 1):
            w.plate([(x, y + h, s * long * 0.985) for x, h in ((0.27, -0.045), (-0.24, -0.045), (-0.295, 0.0), (-0.24, 0.045), (0.27, 0.045))], 0.01, c * 0.75, CLOTH)
    if tie is not None:
        top = 0.125 + (layers - 1) * 0.115
        w.tube([(0.3, 0.01, 0), (0.3, top, 0), (-0.3, top, 0), (-0.315, 0.01, 0)], 0.024, tie, CLOTH, 5)


def cloth(w):
    folded(w, PURPLE)
    w.sheet([[(x, y, z) for z in (0.14, 0.24, 0.34)] for x, y in ((0.1, 0.345), (0.285, 0.345), (0.31, 0.26), (0.31, 0.1))], PURPLE * 1.25, CLOTH, 0.012)
    w.tube([(0.315, 0.1, 0.14), (0.318, 0.09, 0.24), (0.315, 0.1, 0.34)], 0.022, GOLD, CLOTH, 4)


def spidercloth(w):
    folded(w, rgb(240, 244, 250), rgb(238, 200, 70))


def diamond(w):
    c = rgb(150, 210, 250)
    for at, size, way in (((0, 0.3, 0), 0.58, (0.25, 1, 0.3)), ((0.28, 0.13, 0.16), 0.26, (0.7, 1, 0.3)), ((-0.25, 0.12, 0.2), 0.22, (-0.6, 1, 0.5))):
        w.turned(at, unit(way), [(-0.5 * size, 0, BLUE * 1.4), (0, 0.5 * size, c), (0.24 * size, 0.32 * size, c * 1.5), (0.25 * size, 0.3 * size, WOOL * 1.2), (0.25 * size, 0, WOOL * 1.2)], c, METAL, 8, smooth=False)


def quartz(w):
    w.ball((0, 0.0, 0), (0.33, 0.14), GREY, STONE, 10, half=True)
    for i in range(9):
        a, r = i * 2.4, 0.2 * math.sqrt(i / 8)
        out = V([r * math.cos(a), 0, r * math.sin(a)])
        size = 0.62 - 1.5 * r + w.dice.uniform(-0.04, 0.04)
        wide = 0.1 - 0.14 * r
        c = mix(WOOL, rgb(196, 160, 236), w.dice.uniform(0.1, 0.8))
        w.turned(out + UP * 0.06, unit(UP + out * 2.6), [(0, wide * 0.8, c * 0.8), (size * 0.72, wide, c), (size, 0, c * 1.2)], c, METAL, 6, smooth=False)


def firestones(w):
    for s, c in ((-1, GREY), (1, rgb(92, 90, 94))):
        lump(w, (0.19 * s, 0.16, 0.02 * s), 0.52, c * 1.1)
    for i in range(6):
        a = i * PI / 5 - 0.05
        way = unit([math.cos(a), 0.35 + math.sin(a), 0.2 * (-1) ** i])
        w.turned(V([0, 0.34, 0]) + way * 0.05, way, [(0, 0.03, rgb(255, 130, 20)), (0.3, 0, rgb(255, 240, 110))], ORANGE, CLOTH, 4)


def fruit(w):
    """In a bowl."""
    w.turned((0, 0, 0), UP, [(0, 0), (0, 0.16), (0, 0.16), (0.14, 0.28), (0.26, 0.33), (0.26, 0.33), (0.26, 0.3), (0.26, 0.3), (0.2, 0, DARK)], rgb(176, 110, 54), WOOD, 14)
    for i in range(19):
        a, r = i * 2.4, 0.25 * math.sqrt((i + 0.2) / 19)
        c = (rgb(214, 50, 44), rgb(226, 78, 60), rgb(250, 204, 70), rgb(178, 36, 66))[i % 4]
        w.ball((r * math.cos(a), 0.27 + 0.18 * (1 - (r / 0.26) ** 2), r * math.sin(a)), 0.078, c, METAL, 7)
    for a in (0.3, 2.5):
        leaf(w, V([0.05 * math.cos(a), 0.5, 0.05 * math.sin(a)]), unit(V([math.cos(a), 0.3, math.sin(a)])), 0.2, 0.07, LEAF)


def golddust(w):
    w.turned((0, 0, 0), UP, [(0, 0), (0, 0.17), (0, 0.17), (0.12, 0.28), (0.24, 0.35), (0.24, 0.35), (0.24, 0.31), (0.24, 0.31), (0.19, 0.28, GOLD), (0.19, 0.28, GOLD), (0.3, 0.15, GOLD), (0.34, 0, GOLD * 1.2)], OAK, WOOD, 14)
    for i in range(14):
        a, r = i * 2.4, 0.25 * math.sqrt((i + 0.4) / 14)
        w.ball((r * math.cos(a), 0.2 + 0.14 * (1 - r / 0.28), r * math.sin(a)), w.dice.uniform(0.015, 0.03), GOLD * 1.25, METAL, 4)


def coil(w, at, radius, colour, thick=0.016, turns=14):
    """A ball of thread: rings about all ways."""
    at = V(at, float)
    w.ball(at, radius, colour * 0.75, CLOTH, 11)
    for i in range(turns):
        way = unit(w.dice.normal(size=3))
        w.ring(at + way * radius * 0.25, way, radius * 0.98, thick, colour * w.dice.uniform(0.85, 1.15), CLOTH, 16, 4)


def goldthread(w):
    coil(w, (0, 0.3, 0), 0.28, GOLD)
    w.tube([(0.18, 0.08, 0.16), (0.3, 0.02, 0.24), (0.36, 0.02, 0.36), (0.26, 0.02, 0.46)], 0.018, GOLD, CLOTH, 5)


def spidersilk(w):
    """On a spool, which lies."""
    white = rgb(238, 242, 250)
    for s in (-1, 1):
        w.rod((0, 0.24, 0.25 * s), (0, 0.24, 0.34 * s), 0.24, OAK, WOOD, 14)
    w.turned((0, 0.24, -0.25), ALONG, [(0, 0.15), (0.1, 0.19), (0.25, 0.2), (0.4, 0.19), (0.5, 0.15)], white, CLOTH, 14)
    for z in np.linspace(-0.2, 0.2, 7):
        w.ring((0, 0.24, z), ALONG, 0.2 - abs(z) * 0.08, 0.009, white * 0.8, CLOTH, 14, 4)


def grout(w):
    """A tub with a stick to stir."""
    grey = rgb(206, 200, 188)
    w.turned((0, 0, 0), UP, [(0, 0), (0, 0.27), (0, 0.27), (0.38, 0.33), (0.38, 0.33), (0.38, 0.29), (0.38, 0.29), (0.31, 0.28, grey), (0.31, 0.28, grey), (0.35, 0.1, grey), (0.36, 0, grey)], OAK, WOOD, 14)
    for y in (0.07, 0.26):
        w.turned((0, y, 0), UP, [(0, 0.278 + y * 0.158), (0.05, 0.286 + y * 0.158)], IRON, METAL, 14)
    w.rod((0, 0.3, 0), (0.2, 0.76, 0.06), 0.03, PINE, WOOD, 7)


def honeybread(w):
    crust, gold = rgb(190, 122, 60), rgb(255, 196, 44)
    w.tube([(0, 0.13, -0.38), (0, 0.17, -0.22), (0, 0.18, 0.0), (0, 0.17, 0.22), (0, 0.13, 0.38)], [0.06, 0.15, 0.18, 0.15, 0.06], crust, CLOTH, 11)
    w.ball((0, 0.16, 0), (0.22, 0.185), gold, METAL, 11, half=True)
    for i in range(7):
        a = i * 0.9
        out = V([math.cos(a), 0, math.sin(a) * 1.05])
        w.tube([out * 0.16 + UP * 0.28, out * 0.235 + UP * 0.2, out * 0.25 + UP * (0.1 - 0.03 * (i % 2))], [0.04, 0.036, 0.03], gold, METAL, 5)


def liana(w):
    """A long green one, rolled up."""
    for i in range(5):
        w.ring((w.dice.uniform(-0.02, 0.02), 0.06 + 0.055 * i, w.dice.uniform(-0.02, 0.02)), unit([w.dice.uniform(-0.15, 0.15), 1, w.dice.uniform(-0.15, 0.15)]), 0.27 - 0.018 * (i % 3), 0.043, mix(GREEN, rgb(70, 92, 36), w.dice.uniform()), CLOTH, 18, 6)
    for i in range(11):
        a = i * 2.4
        out = V([math.cos(a), 0, math.sin(a)])
        leaf(w, out * 0.28 + UP * w.dice.uniform(0.1, 0.32), unit(out + UP * w.dice.uniform(0.0, 0.9)), 0.17, 0.06, LEAF * w.dice.uniform(0.8, 1.15), 0.2, 2)


def rope(w):
    for i in range(5):
        w.ring((0, 0.055 + 0.075 * (i // 2), 0), UP, 0.28 if i % 2 == 0 else 0.2, 0.047, rgb(232, 210, 170) * w.dice.uniform(0.9, 1.06), CLOTH, 18, 6)
    for a in np.linspace(0, 2 * PI, 27)[:-1]:   # how it is twisted
        out, side = V([math.cos(a), 0, math.sin(a)]), V([-math.sin(a), 0, math.cos(a)])
        w.tube([out * 0.315 + side * 0.02 + UP * 0.172, out * 0.28 + UP * 0.254, out * 0.245 - side * 0.02 + UP * 0.235], 0.007, ROPE * 0.55, CLOTH, 3)
    w.tube([(0.24, 0.2, 0.1), (0.34, 0.14, 0.22), (0.36, 0.05, 0.36), (0.28, 0.045, 0.48)], 0.044, rgb(232, 210, 170), CLOTH, 6)


def marble(w):
    w.block((0, 0.24, 0), (0.56, 0.48, 0.74), rgb(232, 236, 242), 0.025, 0.06, round_=0.06)
    for points in ([(-0.2, 0.495, -0.3), (0.02, 0.495, -0.12), (-0.06, 0.495, 0.1), (0.2, 0.495, 0.33)], [(0.06, 0.494, -0.35), (0.14, 0.494, -0.16), (0.27, 0.494, -0.06)], [(0.288, 0.1, -0.24), (0.288, 0.24, -0.02), (0.288, 0.42, 0.18)]):
        w.tube(points, 0.007, rgb(150, 160, 180), STONE, 4)


def column(w):
    """It lies."""
    white = rgb(234, 238, 244)
    for s in (-1, 1):
        w.block((0, 0.22, 0.56 * s), (0.44, 0.44, 0.12), white, 0.008, round_=0.04)
        w.rod((0, 0.22, 0.44 * s), (0, 0.22, 0.5 * s), 0.2, white, STONE, 14)
    w.turned((0, 0.22, -0.46), ALONG, [(0, 0.165), (0.92, 0.15)], white * 0.94, STONE, 14)
    for i in range(10):
        a = i * PI / 5
        w.rod((0.16 * math.cos(a), 0.22 + 0.16 * math.sin(a), -0.45), (0.148 * math.cos(a), 0.22 + 0.148 * math.sin(a), 0.45), 0.024, white, STONE, 4)


def meal(w):
    w.turned((0, 0, 0), UP, [(0, 0), (0, 0.2), (0, 0.2), (0.07, 0.38), (0.09, 0.38), (0.09, 0.38), (0.05, 0.27), (0.045, 0)], rgb(236, 234, 224), STONE, 18)
    w.ring((0, 0.085, 0), UP, 0.36, 0.01, RED, STONE, 18, 4)
    w.ball((-0.12, 0.05, 0.02), (0.17, 0.15), rgb(158, 66, 38), CLOTH, 10, half=True)
    w.rod((-0.2, 0.12, 0.12), (-0.3, 0.17, 0.27), 0.022, WOOL, STONE, 6)
    w.ball((-0.31, 0.175, 0.28), 0.036, WOOL, STONE, 6)
    for i in range(6):
        w.ball((0.13 + 0.06 * (i % 2), 0.08 + 0.03 * (i // 4), -0.12 + 0.06 * (i % 4)), (0.06, 0.05), rgb(250, 212, 96), CLOTH, 6)
    for i in range(7):
        a = i * 2.4
        leaf(w, V([0.1, 0.06, 0.17]), unit(V([math.cos(a), 0.7, math.sin(a)])), 0.14, 0.05, LEAF * w.dice.uniform(0.85, 1.15), 0.3, 2)


def ration(w):
    """Something to eat in a cloth, tied."""
    c = rgb(236, 220, 188)
    w.turned((0, 0, 0), UP, [(0, 0), (0.0, 0.16), (0.07, 0.27), (0.2, 0.31), (0.33, 0.22), (0.4, 0.08), (0.43, 0.07), (0.46, 0.11)], c, CLOTH, 13)
    w.ring((0, 0.41, 0), UP, 0.082, 0.03, RED, CLOTH, 10, 5)
    for s in (-1, 1):
        leaf(w, V([0.02 * s, 0.43, 0]), unit(V([0.8 * s, 1, 0.1])), 0.26, 0.085, c * 1.05, 0.1)
        leaf(w, V([0, 0.43, 0.02 * s]), unit(V([0.1, 1, 0.7 * s])), 0.18, 0.07, c * 0.9, 0.1)


def reed(w):
    for i in range(24):
        a, r = i * 2.4, 0.19 * math.sqrt(i / 23)
        x, y, long = r * math.cos(a), 0.2 + r * math.sin(a), w.dice.uniform(0.5, 0.64)
        c = mix(rgb(224, 190, 90), LEAF, 0.0 if i % 3 else 0.7) * w.dice.uniform(0.9, 1.1)
        w.tube([(x * 0.9, y, -0.56), (x * 0.9, 0.2 + (y - 0.2) * 0.9, 0), (x * 1.25, 0.2 + (y - 0.2) * 1.2, long)], [0.026, 0.026, 0.01], c, CLOTH, 5)
    for z in (-0.25, 0.14):
        w.ring((0, 0.2, z), ALONG, 0.2, 0.025, ROPE, CLOTH, 13, 5)


def scrap(w, gold=False):
    """Broken things out of metal."""
    bright = GOLD if gold else IRON
    for i, (x, y, z) in enumerate(((-0.2, 0.07, 0.15), (0.2, 0.07, 0.16), (-0.02, 0.07, -0.2), (0.05, 0.2, 0.02), (-0.24, 0.08, -0.16), (0.26, 0.07, -0.14))):
        lump(w, (x, y, z), 0.3, IRON * w.dice.uniform(0.7, 1.15) if i % 2 or not gold else GOLD * 0.8)
    w.ring((0.2, 0.26, 0.16), (0.7, 0.8, 0.5), 0.15, 0.03, bright if gold else rgb(140, 84, 60), METAL, 12, 5)
    w.put((-0.12, 0.26, 0.02), (0.35, 0.7, 0.2))
    edged(w, [(0.05, -0.3), (0.06, 0.1), (-0.01, 0.34)], [(-0.05, -0.3), (-0.06, 0.1), (-0.05, 0.26)], [0.03, 0.03, 0.0], STEEL)
    w.put()
    w.tube([(0.02, 0.2, -0.3), (0.1, 0.36, -0.2), (0.28, 0.38, -0.16), (0.34, 0.24, -0.1)], 0.034, bright, METAL, 6)
    w.beam((-0.33, 0.12, 0.28), (0.08, 0.3, 0.3), 0.08, 0.035, IRON * 1.1 if not gold else GOLD, METAL)


def scrapmixed(w):
    scrap(w, True)


def smokedfish(w):
    """Three on a rod, which two posts would hold."""
    c = rgb(206, 142, 50)
    w.rod((0, 0.52, -0.42), (0, 0.52, 0.42), 0.026, OAK, WOOD, 7)
    for i, z in enumerate((-0.25, 0.0, 0.25)):
        d = c * w.dice.uniform(0.85, 1.15)
        w.tube([(0, 0.5, z), (0, 0.44, z), (0, 0.32, z), (0, 0.18, z), (0, 0.1, z)], [0.03, 0.075, 0.1, 0.06, 0.02], d, METAL, 8)
        w.plate([(0, 0.13, z), (0, 0.0, z - 0.085), (0, 0.035, z), (0, 0.0, z + 0.085)], 0.014, d * 0.7, CLOTH, (1, 0, 0))
        w.ring((0, 0.515, z), ALONG, 0.036, 0.01, ROPE, CLOTH, 8, 4)
        for s in (-1, 1):
            w.ball((0.06 * s, 0.43, z + 0.02), 0.014, BLACK, METAL, 4)
            for y in (0.24, 0.32):
                w.tube([(0.082 * s, y + 0.02, z - 0.06), (0.1 * s, y, z), (0.082 * s, y + 0.02, z + 0.06)], 0.008, d * 0.55, CLOTH, 3)


def snack(w):
    """Bread, meat and cheese on a board."""
    w.beam((0, 0.035, -0.4), (0, 0.035, 0.4), 0.42, 0.06, OAK)
    w.tube([(-0.06, 0.14, -0.3), (-0.06, 0.16, -0.2), (-0.06, 0.165, 0.0), (-0.06, 0.15, 0.1)], [0.05, 0.11, 0.12, 0.08], rgb(206, 146, 80), CLOTH, 9)
    for z in (-0.18, -0.08, 0.02):
        w.tube([(-0.15, 0.24, z), (-0.06, 0.285, z + 0.02), (0.03, 0.24, z + 0.03)], 0.012, LINEN, CLOTH, 4)
    w.plate([(0.0, 0.14, 0.12), (0.0, 0.14, 0.36), (0.17, 0.14, 0.3)], 0.15, rgb(252, 208, 66), CLOTH, UP)
    for i in range(3):
        w.turned((0.13, 0.07 + 0.01 * i, -0.24 + 0.11 * i), unit([0.2, 1, 0.35]), [(0, 0), (0, 0.075), (0, 0.075), (0.025, 0.075), (0.025, 0.075), (0.026, 0)], rgb(190, 60, 50), CLOTH, 9)


def stonebowl(w):
    """To grind in."""
    c = rgb(186, 180, 168)
    w.turned((0, 0, 0), UP, [(0, 0), (0, 0.18), (0, 0.18), (0.05, 0.15), (0.16, 0.26), (0.38, 0.32), (0.38, 0.32), (0.38, 0.25), (0.38, 0.25), (0.2, 0.18, c * 0.6), (0.14, 0, c * 0.6)], c, STONE, 14)
    w.turned((0.02, 0.18, 0), unit([0.5, 1, -0.1]), [(0, 0), (0, 0.07), (0.1, 0.065), (0.3, 0.035), (0.48, 0.045), (0.5, 0)], c * 1.15, STONE, 8)


def wool(w):
    for i in range(20):
        k = (i + 0.5) / 20
        y, a = 1 - 1.25 * k, i * 2.399963
        r = math.sqrt(max(1 - y * y, 0))
        w.ball((0.24 * r * math.cos(a), 0.2 + 0.17 * y, 0.3 * r * math.sin(a)), w.dice.uniform(0.11, 0.15), WOOL * w.dice.uniform(0.92, 1.04), CLOTH, 7)


# (each bears the name it has in Widelands)
WARES = {"ax": axe, "ax-battle": axbattle, "ax-broad": axbroad, "ax-bronze": axbronze, "ax-sharp": axsharp, "ax-warriors": axwarriors, "spear": spear,
         "spear-advanced": spearadvanced, "spear-hardened": spearhardened, "spear-heavy": spearheavy, "spear-stone-tipped": spearstone, "spear-war": spearwar,
         "spear-wooden": spearwooden, "trident-light": tridentlight, "trident-long": tridentlong, "trident-steel": tridentsteel, "trident-double": tridentdouble,
         "trident-heavy-double": tridentheavy, "sword-long": sword, "sword-broad": swordbroad, "sword-double": sworddouble, "machete": machete, "chisel": chisel,
         "hook-pole": hookpole, "milking-tongs": milkingtongs, "needles": needles, "armor-chain": chain, "armor-gilded": gilded, "armor-wooden": wooden,
         "fur-garment": garment, "fur-garment-old": garmentold, "fur-garment-studded": garmentstudded, "fur-garment-golden": garmentgolden, "tunic": tunic,
         "vest-padded": vest, "protector-padded": protector, "tabard": tabard, "tabard-golden": tabardgolden, "warriors-coat": coat, "helmet": helmet,
         "armor-helmet": helmetarmor, "helmet-golden": helmetgolden, "helmet-mask": helmetmask, "helmet-warhelm": helmetwar, "helmet-wooden": helmetwooden,
         "shield-advanced": shield, "boots-sturdy": bootssturdy, "boots-swift": bootsswift, "boots-hero": bootshero, "balsa": balsa, "ironwood": ironwood,
         "rubber": rubber, "basket": openbasket, "beer-strong": strongbeer, "blackroot": blackroot, "cassavaroot": cassava, "blackroot-flour": rootflour,
         "cocoa-beans": cocoa, "brick": bricks, "clay-lump": clay, "chocolate": chocolate, "cloth": cloth, "spidercloth": spidercloth, "diamond": diamond,
         "quartz": quartz, "firestones": firestones, "fruit": fruit, "gold-dust": golddust, "gold-thread": goldthread, "spider-silk": spidersilk, "grout": grout,
         "honey-bread": honeybread, "liana": liana, "rope": rope, "marble": marble, "marble-column": column, "meal": meal, "ration": ration, "reed": reed,
         "scrap-iron": scrap, "scrap-metal-mixed": scrapmixed, "smoked-fish": smokedfish, "snack": snack, "stone-bowl": stonebowl, "wool": wool}

if __name__ == "__main__":
    write(WARES)
