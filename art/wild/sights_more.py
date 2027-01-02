# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""What stands about in The Settlers III and in Widelands but not in the Tenth, as in `sights.py`:
blender -b --factory-startup --python sights_more.py -- FOLDER [names…]"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sights import *  # noqa: E402 F403

BOARD, SOIL, SAND = rgb(158, 84, 48), rgb(150, 88, 54), rgb(206, 160, 100)
LINEN, ROPE, BRASS = rgb(240, 230, 206), rgb(208, 180, 122), rgb(214, 170, 74)
RUBY, EMERALD, SAPPHIRE = rgb(232, 30, 44), rgb(30, 190, 78), rgb(44, 96, 236)


def sign(what, much):
    """Of a geologist: two boards at a post, and on them as much as there is below."""
    def build(w):
        w.beam((0, -0.3, 0), (0, 1.62, 0), 0.15, 0.15, DARK, thin=0.85)
        for y, turn_, wide in ((1.28, 0.05, 1.06), (0.92, -0.06, 0.98)):
            c, s = math.cos(turn_) * wide / 2, math.sin(turn_) * wide / 2
            w.beam((-c, y - s, 0.1), (c, y + s, 0.1), 0.07, 0.32, BOARD * (1 if y > 1 else 0.86))
        w.nails([(x, y, 0.15) for y in (1.28, 0.92) for x in (-0.05, 0.05)], (0, 0, 1), 0.025, IRON)
        for i, x in enumerate({1: (0,), 2: (-0.24, 0.24), 3: (-0.34, 0, 0.34)}[much]):
            at = V([x, 1.1 + (0.1 if i == 1 and much == 3 else 0), 0.2])
            if what == "gems":
                colour = (RUBY, EMERALD, SAPPHIRE)[i]
                w.turned(at - V([0, 0, 0.06]), (0, 0.12, 1), [(0, 0), (0, 0.2), (0.07, 0.19, colour * 1.1), (0.15, 0.11, colour * 1.5), (0.15, 0, colour * 1.9)], colour, METAL, 7, i, smooth=False)
            else:
                for k in range(few(w, 4, 2)):
                    q = at + V([0.09 * math.cos(k * 1.7), 0.08 * math.sin(k * 1.7), 0.0])
                    w.block(q, (0.19, 0.17, 0.17), rgb(252, 226, 44), 0.2, k * 1.1, STONE, 0.4 * k, 0.3)
        rubble(w, (0, 0, 0), 0.3, 6, 0.2, GREY)
        grass(w, (0.12, 0, 0.1), 7, 0.25, 0.4, GRASS)
    return build


def borderpost(w):
    """A short post with a round head in the colour of whoever owns the land."""
    w.turned((0, -0.25, 0), UP, [(0, 0.16), (0.3, 0.15), (1.0, 0.12), (1.0, 0.12), (1.0, 0.18), (1.08, 0.18), (1.08, 0.18), (1.08, 0.1), (1.16, 0.1)], PINE, WOOD, 9)
    w.own = True
    w.ball((0, 1.05, 0), 0.25, BRASS, METAL, 12)
    w.turned((0, 0.3, 0), UP, [(0, 0.155), (0.2, 0.15)], BRASS, CLOTH, 9)
    w.own = False
    rubble(w, (0, 0, 0), 0.26, 5, 0.18, GREY)


def pier(w):
    """A way of planks out over the water, from z 0 to 7; its near end lies on the land."""
    for i in range(few(w, 21, 7)):
        k = few(w, 21, 7)
        z = 7.0 * (i + 0.5) / k
        long = 1.15 + w.dice.uniform(-0.07, 0.07)
        w.beam((-long, 0.62, z), (long, 0.62 + w.dice.uniform(-0.015, 0.015), z + w.dice.uniform(-0.03, 0.03)), 7.0 / k * 0.9, 0.1, (PINE if i % 3 else OAK) * w.dice.uniform(0.8, 1.02))
    for x in (-0.85, 0.85):
        w.beam((x, 0.48, 0), (x, 0.48, 6.9), 0.16, 0.2, DARK)
    for j, z in enumerate((0.9, 2.9, 4.9, 6.75)):
        for s in (-1, 1):
            high = 1.55 if j % 2 else 0.95
            w.rod((s * 1.12, -2.2, z), (s * 1.12, high, z), 0.14, DARK * 1.15, WOOD, 8, 0.9)
            w.ring((s * 1.12, high - 0.18, z), UP, 0.14, 0.03, ROPE, CLOTH, 10, 4)
        w.beam((-1.2, 0.3, z), (1.2, 0.3, z), 0.14, 0.16, DARK)
    for s in (-1, 1):
        w.tube([(s * 1.12, 1.3 - 0.45 * math.sin(k * PI / 6), 2.9 + 3.85 * k / 6) for k in range(7)], 0.03, ROPE, CLOTH, 5)
    w.ring((0.55, 0.7, 5.8), UP, 0.26, 0.05, ROPE, CLOTH, 14, 5)
    w.ring((0.55, 0.77, 5.8), UP, 0.2, 0.05, ROPE * 0.9, CLOTH, 14, 5)
    w.own = True
    w.sheet([[(-1.12 - 0.02, 1.5 - 0.32 * b, 6.75 - 0.75 * a) for a in np.linspace(0, 1, 4)] for b in np.linspace(0, 1, 3)], LINEN, CLOTH, 0.02)
    w.own = False





def bridge(busy):
    """Over a hollow in the way, from x -3 to 3 with its middle at 1.05; `busy`: wider and of stone."""
    arch = lambda x: 1.05 * (1 - (x / 3.05) ** 2)  # noqa: E731

    def build(w):
        wide, n = (1.05, 15) if busy else (0.78, 19)
        n = few(w, n, 7)
        if busy:
            for s in (-1, 1):
                for i in range(n):
                    x = -3 + 6 * (i + 0.5) / n
                    low = max(0.62 * math.sqrt(max(1 - (x / 1.9) ** 2, 0)) - 0.05, -0.25) if abs(x) < 1.9 else -0.3
                    high = arch(x) + 0.42
                    w.block((x, (low + high) / 2, s * wide), (6 / n * 1.02, high - low, 0.3), mix(GREY, WHITE, 0.4) * w.dice.uniform(0.82, 1.1), 0.05, 0)
                    w.block((x, high + 0.05, s * wide), (6 / n * 1.04, 0.13, 0.42), WHITE * 0.82, 0.02, 0)
            for i in range(n):
                x = -3 + 6 * (i + 0.5) / n
                slope = math.atan(-2 * 1.05 * x / 3.05 ** 2)
                q = V([math.cos(slope), math.sin(slope), 0]) * 3.25 / n
                w.beam(V([x, arch(x) - 0.08, 0]) - q, V([x, arch(x) - 0.08, 0]) + q, wide * 2, 0.16, SAND * w.dice.uniform(0.72, 0.95), STONE)
            return
        for i in range(n):
            x = -3 + 6 * (i + 0.5) / n
            w.beam((x, arch(x) - 0.05, -wide - w.dice.uniform(0, 0.07)), (x, arch(x) - 0.05, wide + w.dice.uniform(0, 0.07)), 6 / n * 0.9, 0.1, (PINE if i % 2 else OAK) * w.dice.uniform(0.85, 1.05))
        xs = np.linspace(-3.05, 3.05, 9)
        for s in (-1, 1):
            w.tube([(x, arch(x) - 0.2, s * 0.6) for x in xs], 0.13, DARK, WOOD, 7)
            w.tube([(x, arch(x) + 0.72, s * (wide + 0.02)) for x in xs[1:-1]], 0.05, OAK, WOOD, 6)
            for x in xs[1:-1:2]:
                w.rod((x, arch(x) - 0.3, s * (wide + 0.02)), (x, arch(x) + 0.82, s * (wide + 0.02)), 0.07, OAK, WOOD, 7)
            for x in (-2.7, 2.7):
                boulder(w, (x * 1.05, -0.1, s * 0.95), (0.42, 0.4, 0.4), GREY, MOSS, 0.2, int(x + 5 + s), 6)
    return build


def dike(w):
    """Earth heaped up against the sea along x, held by stakes, with grass on top."""
    xs = np.linspace(-3, 3, few(w, 14, 5) + 1)
    outline = [(1.15, -0.25, SOIL * 0.75), (0.95, 0.35, SOIL), (0.62, 0.85, SOIL * 1.1), (0.35, 1.12, GRASS * 0.8), (0, 1.2, GRASS), (-0.35, 1.12, GRASS * 0.8), (-0.9, 0.5, GRASS * 0.7), (-1.25, -0.25, GRASS * 0.55)]
    bump = lambda x, k: 0.07 * math.sin(x * 2.3 + k * 1.7) + 0.04 * math.sin(x * 5.1 + k)  # noqa: E731
    places, tint, uv = [], [], []
    for x in xs:
        for k, (z, y, c) in enumerate(outline):
            places.append((x, y + bump(x, k) * (y > 0), z + bump(x + 1, k)))
            tint.append(c * w.dice.uniform(0.85, 1.12))
            uv.append((x, k * 0.5))
    m = len(outline)
    grid = V(places).reshape(len(xs), m, 3)
    normals = np.cross(np.gradient(grid, axis=0), np.gradient(grid, axis=1)).reshape(-1, 3)
    normals *= np.where(normals[:, 1:2] < 0, -1, 1)
    quads = [(i * m + k, i * m + k + 1, (i + 1) * m + k + 1, (i + 1) * m + k) for i in range(len(xs) - 1) for k in range(m - 1)]
    w.add(places, normals, uv, V(tint), STONE, [t for a, b, c, d in quads for t in ((a, b, c), (a, c, d))])
    for i in range(few(w, 13, 5)):
        x = -2.85 + 5.7 * i / max(few(w, 13, 5) - 1, 1)
        w.rod((x, -0.4, 1.16), (x + w.dice.uniform(-0.05, 0.05), 0.92 + w.dice.uniform(-0.1, 0.1), 0.98), 0.1, rgb(150, 66, 42) * w.dice.uniform(0.85, 1.15), WOOD, 7, 0.8)
    for y in (0.3, 0.66):
        w.tube([(x, y + 0.03 * math.sin(x * 4), 1.2 - 0.12 * y + 0.03 * math.cos(x * 6)) for x in np.linspace(-3, 3, 9)], 0.05, OAK, WOOD, 5)
    for i in range(9):
        grass(w, (-2.7 + 0.675 * i, 1.08, w.dice.uniform(-0.35, 0.3)), 5, 0.3, 0.45, GRASS * 1.05)


def fishpond(stage):
    """Dug out, with a rim of red earth. 0: dry but for a puddle; 1: water; 2: with fish in it and reeds."""
    def build(w):
        n = few(w, 34, 11)
        a = np.linspace(0, 2 * PI, n, endpoint=False)
        rows = [(3.15, -0.12, SOIL * 0.8), (2.85, 0.24, SOIL * 1.15), (2.55, 0.3, SOIL * 1.2), (2.25, 0.1, SOIL * 0.85), (1.5, 0.03, SOIL * 0.7), (0.0, 0.02, SOIL * 0.6)]
        places, tint = [], []
        for k, (r, y, c) in enumerate(rows):
            for j, x in enumerate(a):
                q = 1 + 0.045 * math.sin(3 * x + 1) + 0.03 * math.sin(7 * x + k * 0.3)
                places.append((math.sin(x) * r * q, y * (1 + 0.3 * math.sin(5 * x + 2)), math.cos(x) * r * q * 0.72))
                tint.append(c * w.dice.uniform(0.86, 1.14))
        grid = V(places).reshape(len(rows), n, 3)
        normals = np.cross(np.gradient(grid, axis=0), np.roll(grid, -1, 1) - np.roll(grid, 1, 1)).reshape(-1, 3)
        normals *= np.where(normals[:, 1:2] < 0, -1, 1)
        normals[-n:] = UP
        quads = [(k * n + j, k * n + (j + 1) % n, (k + 1) * n + (j + 1) % n, (k + 1) * n + j) for k in range(len(rows) - 1) for j in range(n)]
        w.add(places, normals, [(p[0], p[2]) for p in places], V(tint), STONE, [t for q in quads for t in ((q[0], q[1], q[2]), (q[0], q[2], q[3]))])
        for i in range(few(w, 15, 5)):
            x = i * 2 * PI / 15 * 1.01
            boulder(w, (math.sin(x) * 2.72, 0.16, math.cos(x) * 2.72 * 0.72), V([0.24, 0.17, 0.2]) * w.dice.uniform(0.8, 1.4), mix(SOIL, GREY, 0.6), None, 0.2, i, 4)
        if stage == 0:
            pool(w, (0.25, 0.06, 0.1), 0.75, rgb(70, 120, 150), 14, 1.5)
            return
        # (the water of `pool` is round: this is as oval as the rim)
        pool(w, (0, 0.15, 0), 1.72, rgb(50, 128, 190), 26, 1.4)
        for i in range(few(w, 7, 3) if stage == 2 else 0):
            b = i * 2.4
            at = V([math.sin(b) * (0.5 + 0.2 * i), 0.18, math.cos(b) * (0.3 + 0.14 * i)])
            way = unit([math.cos(b * 1.3), 0, math.sin(b * 1.3)])
            colour = (rgb(246, 130, 40), rgb(250, 236, 220), rgb(238, 90, 36))[i % 3]
            w.turned(at - way * 0.28, way, [(0, 0.01), (0.1, 0.05), (0.32, 0.085), (0.48, 0.06), (0.56, 0)], colour, METAL, 7)
            side = np.cross(way, UP)
            w.plate([at - way * 0.24, at - way * 0.46 + side * 0.13, at - way * 0.38, at - way * 0.46 - side * 0.13], 0.02, colour, CLOTH, UP)
        if stage == 2:
            lilies(w, (1.1, 0.16, -0.5), 0.5, 4)
            for x in (-1.0, -0.72, 2.3):
                at = V([math.sin(x) * 2.35, 0.12, math.cos(x) * 2.35 * 0.72])
                grass(w, at, 8, 0.3, 1.1, GRASS)
                for k in range(few(w, 3, 1)):
                    top = at + V([0.12 * k - 0.1, 1.15 + 0.12 * k, 0.06 * k])
                    w.tube([at, top], 0.02, GRASS * 0.8, CLOTH, 4)
                    w.rod(top - UP * 0.1, top + UP * 0.22, 0.055, rgb(120, 66, 26), CLOTH, 6)
        else:
            for x in (0.7, 3.6):
                grass(w, (math.sin(x) * 2.9, 0.15, math.cos(x) * 2.1), 6, 0.3, 0.5, GRASS)
    return build


SIGHTS = {
    "sign-gems-1": sign("gems", 1), "sign-gems-2": sign("gems", 2), "sign-gems-3": sign("gems", 3),
    "sign-sulfur-1": sign("sulfur", 1), "sign-sulfur-2": sign("sulfur", 2), "sign-sulfur-3": sign("sulfur", 3),
    "border-post": borderpost, "pier": pier, "bridge": bridge(False), "bridge-busy": bridge(True), "dike": dike,
    "fishpond-dry": fishpond(0), "fishpond-young": fishpond(1), "fishpond": fishpond(2),
}

if __name__ == "__main__":
    write(SIGHTS)
