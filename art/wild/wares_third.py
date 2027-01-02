# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Wares of The Settlers III that neither the Tenth nor IV have, as in `wares.py`.
PYTHONDONTWRITEBYTECODE=1 blender -b --factory-startup --python wares_third.py -- FOLDER [names…]"""
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from wares import *  # noqa: E402,F403
from wares import write  # noqa: E402

RUBY, EMERALD, SAPPHIRE, AMETHYST = rgb(226, 30, 44), rgb(30, 176, 74), rgb(40, 92, 226), rgb(150, 62, 196)
STONES = (RUBY, EMERALD, SAPPHIRE, AMETHYST)
ORANGE, GREY = rgb(222, 112, 40), rgb(140, 142, 146)


def gem(w, at, size, colour, way=UP, sides=6):
    """A cut stone: a table, a belt and a point."""
    w.turned(at, way, [(-0.62 * size, 0), (0, 0.5 * size), (0.26 * size, 0.34 * size, colour * 1.25), (0.27 * size, 0, colour * 1.5)], colour, METAL, sides, w.dice.uniform(0, 6), smooth=False)


def gems(w):
    w.turned((0, 0, 0), UP, [(0, 0), (0, 0.2), (0, 0.2), (0.1, 0.3), (0.24, 0.34), (0.32, 0.31), (0.32, 0.31), (0.32, 0.27), (0.32, 0.27), (0.24, 0, DARK * 0.5)], rgb(86, 58, 42), CLOTH, 14)
    w.ring((0, 0.31, 0), UP, 0.3, 0.03, rgb(120, 82, 52), CLOTH, 14, 5)
    for i in range(17):
        a, r = i * 2.4, 0.25 * math.sqrt((i + 0.2) / 17)
        way = unit([math.cos(a) * r * 2, 1, math.sin(a) * r * 2] + w.dice.normal(size=3) * 0.35)
        gem(w, (r * math.cos(a), 0.33 + 0.16 * (1 - (r / 0.25) ** 2), r * math.sin(a)), 0.17, STONES[i % 4], way)


def rice(w):
    """An open sack with white grains, a sheaf beside it."""
    w.turned((0, 0, 0), UP, [(0, 0), (0, 0.22), (0, 0.22), (0.08, 0.3), (0.26, 0.31), (0.4, 0.25), (0.46, 0.29), (0.46, 0.29), (0.45, 0.22), (0.45, 0.22, LINEN), (0.5, 0.13, WOOL), (0.53, 0, WOOL)], rgb(206, 178, 122), CLOTH, 14)
    w.ring((0, 0.385, 0), UP, 0.262, 0.018, ROPE, CLOTH, 14, 5)
    for i in range(22):
        a, r = i * 2.4, 0.2 * math.sqrt((i + 0.5) / 22)
        w.ball((r * math.cos(a), 0.475 + 0.055 * (1 - (r / 0.2) ** 2), r * math.sin(a)), (0.016, 0.03), WOOL, METAL, 4, unit(w.dice.normal(size=3)))
    for i in range(5):
        a = 0.5 + i * 0.16
        out = V([math.cos(a), 0, math.sin(a)])
        foot, top = out * 0.33 + UP * 0.02, out * 0.27 + UP * (0.56 + 0.05 * (i % 2)) + V([0.1 * (i - 2), 0, 0])
        w.rod(foot, top, 0.011, YOUNG, CLOTH, 4)
        w.turned(top, unit(out + UP * 0.1 + V([0.2 * (i - 2), 0, 0])), [(0, 0.012), (0.08, 0.03), (0.2, 0.01)], rgb(232, 206, 112), CLOTH, 5)


def lance(w):
    """The fire lance: a staff with a tube of bamboo that burns at its end."""
    w.rod((0, 0, -0.75), (0, 0, 1.0), 0.026, rgb(150, 50, 34), WOOD, 7)
    for z in (-0.72, -0.12, 0.12):
        w.ring((0, 0, z), (0, 0, 1), 0.03, 0.01, GOLD, METAL, 9, 4)
    w.turned((0, 0, 0.55), (0, 0, 1), [(0, 0.03), (0.02, 0.06), (0.14, 0.06), (0.15, 0.068), (0.165, 0.06), (0.4, 0.06), (0.42, 0.07), (0.46, 0.07), (0.46, 0.07), (0.46, 0.045), (0.46, 0.045), (0.4, 0, rgb(40, 20, 10))], rgb(226, 188, 74), WOOD, 10)
    for z in (0.62, 0.86):
        for i in range(3):
            w.ring((0, 0, z + i * 0.022), (0, 0, 1), 0.061, 0.011, rgb(190, 36, 26), CLOTH, 10, 4)
    w.turned((0, 0, 1.0), (0, 0, 1), [(0, 0.04, rgb(255, 120, 20)), (0.09, 0.06, rgb(255, 170, 30)), (0.28, 0, rgb(255, 240, 120))], ORANGE, CLOTH, 7)
    for i in range(3):
        a = i * 2.1
        w.turned((0.03 * math.cos(a), 0.03 * math.sin(a), 1.02), unit([math.cos(a) * 0.45, math.sin(a) * 0.45, 1]), [(0, 0.025, rgb(255, 120, 20)), (0.16, 0, rgb(255, 220, 80))], ORANGE, CLOTH, 5)


def metals(w):
    """Bars of a bright metal, blue beside the iron."""
    blue = rgb(150, 178, 214)
    for i, (x, y) in enumerate(((-0.2, 0), (0.0, 0), (0.2, 0), (-0.1, 0.13), (0.1, 0.13))):
        z = w.dice.uniform(-0.03, 0.03)
        w.beam((x, y + 0.062, z - 0.32), (x, y + 0.062, z + 0.32), 0.17, 0.12, blue, METAL, edge=0.3)
    w.beam((-0.22, 0.325, -0.1), (0.24, 0.325, 0.12), 0.16, 0.12, blue, METAL, edge=0.3)
    for z in (-0.17, 0.17):
        w.tube([(-0.3, 0.01, z), (-0.3, 0.12, z), (-0.2, 0.262, z), (0.2, 0.262, z), (0.3, 0.12, z), (0.3, 0.01, z)], 0.014, ROPE, CLOTH, 5)


def chemicals(w):
    """Two bottles and a jar in an open box."""
    for s in (-1, 1):
        w.beam((-0.34, 0.1, 0.2 * s), (0.34, 0.1, 0.2 * s), 0.03, 0.2, OAK)
        w.beam((0.33 * s, 0.1, -0.2), (0.33 * s, 0.1, 0.2), 0.03, 0.2, OAK)
    w.beam((-0.33, 0.02, 0), (0.33, 0.02, 0), 0.38, 0.03, PINE)
    for x, z, colour, high in ((-0.18, 0.03, rgb(70, 206, 90), 0.5), (0.19, -0.05, rgb(230, 70, 60), 0.44)):
        w.turned((x, 0.03, z), UP, [(0, 0), (0, 0.1), (0, 0.1), (0.05, 0.14), (high * 0.34, 0.145), (high * 0.5, 0.1, colour * 1.2), (high * 0.62, 0.045, LINEN), (high * 0.86, 0.042, LINEN), (high * 0.88, 0.058, LINEN), (high * 0.92, 0.058, LINEN), (high * 0.92, 0.04, OAK), (high, 0.036, OAK), (high, 0.036, OAK), (high, 0, OAK)], colour, METAL, 12)
    w.turned((0.01, 0.03, 0.06), UP, [(0, 0), (0, 0.08), (0, 0.08), (0.2, 0.09), (0.24, 0.07), (0.26, 0.085), (0.3, 0.085), (0.3, 0.085), (0.32, 0, rgb(90, 130, 200))], rgb(232, 232, 226), STONE, 12)
    w.ring((0.01, 0.17, 0.06), UP, 0.09, 0.01, rgb(60, 96, 190), STONE, 12, 4)


def firepot(w, at, size=1.0):
    at = V(at, float)
    w.turned(at, UP, [(a * size, r * size, *c) for a, r, *c in ((0, 0), (0, 0.13, rgb(120, 54, 110)), (0, 0.13, rgb(120, 54, 110)), (0.05, 0.11, rgb(120, 54, 110)), (0.07, 0.15), (0.17, 0.235), (0.28, 0.235), (0.39, 0.13), (0.41, 0.09), (0.44, 0.1), (0.46, 0.1), (0.46, 0.1), (0.47, 0, DARK))], ORANGE, STONE, 13)
    w.ring(at + UP * 0.225 * size, UP, 0.24 * size, 0.014 * size, rgb(250, 206, 70), STONE, 14, 4)
    w.tube([at + V(p) * size for p in ((0, 0.45, 0), (0.02, 0.53, 0), (0.07, 0.58, 0.02), (0.13, 0.58, 0.03))], 0.014 * size, LINEN, CLOTH, 4)
    w.turned(at + V([0.13, 0.57, 0.03]) * size, UP, [(-0.03 * size, 0, rgb(255, 110, 20)), (0.03 * size, 0.04 * size, rgb(255, 170, 30)), (0.13 * size, 0, rgb(255, 240, 120))], ORANGE, CLOTH, 6)


def firepots(w):
    firepot(w, (-0.2, 0, 0.1), 0.86)
    firepot(w, (0.22, 0, 0.12), 0.78)
    firepot(w, (0.03, 0, -0.24), 0.9)


def cannonballs(w):
    """Seven of stone, in a ring of rope so that they don't roll."""
    w.ring((0, 0.035, 0), UP, 0.33, 0.035, ROPE, CLOTH, 18, 6)
    for i in range(7):
        a, r = i * PI / 3, 0.0 if i == 6 else 0.2
        w.ball((r * math.cos(a), 0.1, r * math.sin(a)), 0.1, GREY * w.dice.uniform(0.75, 1.15), STONE, 12)
    for i in range(3):
        a = i * PI * 2 / 3 + 0.52
        w.ball((0.115 * math.cos(a), 0.26, 0.115 * math.sin(a)), 0.1, GREY * w.dice.uniform(0.75, 1.15), STONE, 12)
    w.ball((0, 0.42, 0), 0.1, GREY, STONE, 12)


def bolts(w):
    """A bundle of arrows as long as a man's arm, tied twice."""
    for i in range(9):
        a, r = i * 2.4, 0.095 * math.sqrt(i / 8)
        x, y, z = r * math.cos(a), 0.14 + r * math.sin(a), w.dice.uniform(-0.03, 0.03)
        w.rod((x, y, z - 0.42), (x * 1.15, y, z + 0.36), 0.019, PINE, WOOD, 5)
        w.turned((x * 1.15, y, z + 0.34), (0, 0, 1), [(0, 0.022), (0.03, 0.045), (0.2, 0)], rgb(200, 40, 30), METAL, 5)
        for k in range(3):
            b = k * PI * 2 / 3 + i
            up = V([math.cos(b), math.sin(b), 0])
            w.plate([V([x, y, z - 0.42]) + up * 0.015, V([x, y, z - 0.24]) + up * 0.015, V([x, y, z - 0.28]) + up * 0.062, V([x, y, z - 0.44]) + up * 0.062], 0.006, WOOL, CLOTH)
    for z in (-0.13, 0.17):
        w.ring((0.0, 0.14, z), (0, 0, 1), 0.125, 0.02, ROPE, CLOTH, 12, 5)


def liquor(w):
    """A jug with a red paper over its stopper."""
    glaze = rgb(66, 104, 150)
    w.turned((0, 0, 0), UP, [(0, 0), (0, 0.17), (0, 0.17), (0.05, 0.18), (0.2, 0.29), (0.34, 0.31), (0.46, 0.24), (0.52, 0.13), (0.56, 0.12), (0.58, 0.15)], glaze, STONE, 14)
    w.turned((0, 0.5, 0), UP, [(0, 0.2), (0.05, 0.145), (0.09, 0.15), (0.16, 0.13), (0.18, 0)], rgb(206, 40, 34), CLOTH, 12)
    w.ring((0, 0.555, 0), UP, 0.148, 0.014, GOLD, CLOTH, 12, 4)
    for y, r in ((0.17, 0.272), (0.4, 0.287)):
        w.ring((0, y, 0), UP, r, 0.011, WOOL, STONE, 16, 4)
    w.plate([(-0.09, 0.2, 0.3), (0.09, 0.2, 0.3), (0.09, 0.38, 0.305), (-0.09, 0.38, 0.305)], 0.02, rgb(232, 200, 120), CLOTH)


WARES = {"rice": rice, "gems": gems, "lance": lance, "metals": metals, "chemicals": chemicals, "fire-pots": firepots, "cannon-balls": cannonballs, "bolts": bolts, "liquor": liquor}

if __name__ == "__main__":
    write(WARES)
