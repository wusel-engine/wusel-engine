# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""What is grown in The Settlers III and in Widelands but not in the Tenth, as in `plants.py`: rice in its water, fields of
blackroot and cassava, cocoa, and bushes with berries. The variants of a file are its stages, from young to ripe; the
fifth of a field is what the harvest leaves.
PYTHONDONTWRITEBYTECODE=1 blender -b --factory-startup --python crops.py -- FOLDER [names…]"""
import os
import sys
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from plants import plant, rgb  # noqa: E402
from trees import UP, mix, turned, unit, write  # noqa: E402

GROWN = [0.35, 0.6, 0.85, 1.0, 1.0]


def pane(t, wide, deep, high, colour, sides):
    """Still water: lighter in its middle."""
    a = np.linspace(0, 2 * np.pi, sides, endpoint=False)
    rim = np.stack([np.cos(a) * wide, a * 0 + high, np.sin(a) * deep], 1)
    places = np.concatenate([[[0, high, 0]], rim])
    colours = np.concatenate([np.concatenate([[colour * 1.25], [colour * 0.85] * sides]), np.ones((sides + 1, 1))], 1)
    i = np.arange(sides)
    t.hard.add(places, np.tile(UP, (sides + 1, 1)), np.zeros((sides + 1, 2)), np.zeros((sides + 1, 2)), np.clip(colours, 0, 1),
               np.stack([i * 0, i + 1, (i + 1) % sides + 1], 1))


def bank(t, r, wide, deep, high, thick, low, top, sides):
    """Earth heaped up round a field."""
    a = np.linspace(0, 2 * np.pi, sides + 1)
    k = [(-1.0, -0.05), (-0.45, 0.8), (0.0, 1.0), (0.45, 0.8), (1.0, -0.05)]
    wave = 1 + 0.25 * np.sin(a * 5 + 1) * np.sin(a * 3)
    rows = [np.stack([np.cos(a) * (wide + x * thick), high * y * wave, np.sin(a) * (deep + x * thick)], 1) for x, y in k]
    normals = [np.stack([np.cos(a) * x, a * 0 + 0.7, np.sin(a) * x], 1) for x, _ in k]
    light = 0.85 + 0.3 * r.random((sides + 1, 1))
    light[-1] = light[0]
    colours = [np.concatenate([np.clip(mix(low, top, max(y, 0)) * light, 0, 1), np.ones((sides + 1, 1))], 1) for _, y in k]
    n = sides + 1
    i = (np.arange(4)[:, None] * n + np.arange(sides)).reshape(-1)
    t.hard.add(np.concatenate(rows), unit(np.concatenate(normals)), np.zeros((5 * n, 2)), np.zeros((5 * n, 2)), np.concatenate(colours),
               np.concatenate([np.stack([i, i + n, i + 1], 1), np.stack([i + 1, i + n, i + n + 1], 1)]))


def within(r, i, wide, deep):
    """A place in a field that is round and a bit ragged."""
    a, far = r.uniform(0, 6.3), np.sqrt(r.random()) * (1 + 0.08 * np.sin(5 * i))
    return np.cos(a) * far * wide, np.sin(a) * far * deep


def rice(t, r, part, v):
    """In tufts that stand in water between low banks; the ears hang."""
    grown, gold = GROWN[v], [0, 0, 0.35, 1][v]
    pane(t, 2.75, 1.95, 0.07, rgb(74, 146, 168), 28 if part > 0.4 else 14)
    bank(t, r, 2.8, 2.0, 0.17, 0.3, rgb(112, 76, 40), rgb(126, 144, 62), 30 if part > 0.4 else 14)
    low, high = mix(rgb(50, 130, 26), rgb(170, 124, 30), gold), mix(rgb(150, 216, 60), rgb(248, 214, 92), gold)
    tufts = [(x * 0.44 + (0.22 if z % 2 else 0), z * 0.36) for z in range(-5, 6) for x in range(-6, 7)]
    tufts = [(x, z) for x, z in tufts if (x / 2.45) ** 2 + (z / 1.7) ** 2 < 1]
    blades = [10, 4, 2][0 if part > 0.6 else 1 if part > 0.3 else 2]
    for n, (x, z) in enumerate(tufts):
        at = np.array([x + r.normal(0, 0.03), 0.03, z + r.normal(0, 0.03)])
        light = r.uniform(0.82, 1.12)
        for i in range(blades):
            way = turned(i * 2.4 + n, r.uniform(1.05, 1.45))
            long = 1.15 * grown * r.uniform(0.8, 1.1)
            t.blade(at, way, long, 0.055 / part ** 0.75, r.uniform(0.3, 0.7), low * light, np.clip(high * light, 0, 1), 3)
        if v > 1:
            for i in range(3 if part > 0.6 else 1):
                way = turned(i * 2.1 + n, 1.25)
                top = at + way * 1.1 * grown
                hang = unit(turned(i * 2.1 + n, 0) - UP * (0.3 + 0.9 * gold))
                t.round(t.soft, top, [(-0.02, 0.012, 0.8), (0.12, 0.05, 1.0), (0.34, 0.012, 1.1)], mix(rgb(176, 206, 90), rgb(250, 212, 96), gold), 4, hang)


def blackroot(t, r, part, v):
    """Low and pale green in rows, over thick dark roots that look out of the earth."""
    rows = [(x * 0.62 + (0.31 if z % 2 else 0), z * 0.52) for z in range(-4, 5) for x in range(-5, 6)]
    for n, (x, z) in enumerate((x, z) for x, z in rows if (x / 2.85) ** 2 + (z / 2.05) ** 2 < 1):
        at = np.array([x + r.normal(0, 0.05), 0.0, z + r.normal(0, 0.05)])
        light, grown = r.uniform(0.8, 1.15), GROWN[v]
        root = rgb(52, 38, 50)
        if v != 4 or n % 2:
            t.round(t.hard, at, [(-0.04, 0.16, 0.7), (0.06 * grown + 0.03, 0.15 * grown + 0.03, 1.2), (0.16 * grown + 0.04, 0, 1.6)], root if v != 4 else rgb(104, 70, 38), 7 if part > 0.6 else 4)
        if v == 4:
            # (leaves that lie about, and holes)
            for i in range(4 if part > 0.6 else 2):
                t.blade(at + r.normal(0, 0.12, 3) * [1, 0, 1] + UP * 0.03, turned(r.uniform(0, 6.3), r.uniform(0.02, 0.35)), r.uniform(0.25, 0.45), 0.13 / part ** 0.5, 0.3,
                        rgb(84, 60, 20) * light, rgb(170, 132, 56) * light, 2)
            continue
        for i in range([9, 5, 3][0 if part > 0.6 else 1 if part > 0.3 else 2]):
            way = turned(i * 2.4 + n, r.uniform(0.45, 1.1))
            t.blade(at + UP * 0.05, way, 0.72 * grown * r.uniform(0.8, 1.15), 0.24 * grown / part ** 0.4, 0.7, rgb(40, 112, 26) * light, np.clip(rgb(158, 226, 96) * light, 0, 1), 3, 0.3)


def cassava(t, r, part, v):
    """Red stalks with leaves like hands."""
    rows = [(x * 0.72 + (0.36 if z % 2 else 0), z * 0.6) for z in range(-3, 4) for x in range(-4, 5)]
    red = rgb(176, 62, 46)
    for n, (x, z) in enumerate((x, z) for x, z in rows if (x / 2.8) ** 2 + (z / 2.0) ** 2 < 1):
        at = np.array([x + r.normal(0, 0.06), -0.03, z + r.normal(0, 0.06)])
        grown = GROWN[v]
        for s in range([1, 2, 2, 3, 2][v] if part > 0.3 else 1 + (v > 0)):
            way = turned(s * 2.1 + n, r.uniform(1.0, 1.35))
            long = 1.25 * grown * r.uniform(0.8, 1.1) if v < 4 else r.uniform(0.35, 0.6)
            t.round(t.soft, at, [(0, 0.045, 0.8), (long, 0.03, 1.3)], red, 5 if part > 0.6 else 3, way)
            if v == 4:
                continue
            top, light = at + way * long, r.uniform(0.8, 1.15)
            fingers = [5, 4, 3][0 if part > 0.6 else 1 if part > 0.3 else 2]
            for k in range(fingers):
                out = unit(turned(k * 2 * np.pi / fingers + n, 0.1) + way * 0.35)
                t.blade(top, out, 0.5 * (0.5 + 0.5 * grown), 0.16 / part ** 0.5, 0.8, rgb(18, 88, 50) * light, np.clip(rgb(92, 190, 112) * light, 0, 1), 3)
            if part > 0.6:
                for k in range(3):
                    t.blade(at + way * long * 0.6, unit(turned(k * 2.1 + n + 1, 0.1)), 0.36 * grown, 0.13, 0.9, rgb(12, 74, 46) * light, rgb(54, 150, 92) * light, 2)


def crown(t, r, part, at, size, count, leaf, colours, fruit=None, bear=0, big=0.07, flat=0.0):
    """Leaves all round a middle, each of them outwards; the fruit between them."""
    low, high = colours
    count = max(int(count * part), 9)
    # (so that nobody looks through it)
    k = np.linspace(-0.9, np.pi / 2, 5 if part > 0.6 else 4)
    t.round(t.soft, at, [(np.sin(a) * size[1] * 0.72, max(np.cos(a), 0) * size[0] * 0.72, 0.8 + 0.3 * np.sin(a)) for a in k], mix(low, high, 0.3), 10 if part > 0.6 else 6)
    for i in range(count):
        y = 1 - (i + 0.5) / count * 1.62
        a = i * 2.399 + r.normal(0, 0.15)
        out = np.array([np.cos(a) * np.sqrt(1 - y * y), y, np.sin(a) * np.sqrt(1 - y * y)])
        place = at + out * size * r.uniform(0.55, 0.85)
        light = (0.72 + 0.34 * max(y, -0.3)) * r.uniform(0.82, 1.18)
        way = unit(out + r.normal(0, 0.4, 3) + UP * (0.15 - flat))
        long = leaf * r.uniform(0.8, 1.25) / part ** 0.42
        t.blade(place, way, long, long * 0.58, 0.5, np.clip(low * light, 0, 1), np.clip(high * light, 0, 1), 2)
    if fruit is not None:
        for i in range(int(bear * max(part, 0.3))):
            y = 0.95 - (i + 0.5) / max(int(bear * max(part, 0.3)), 1) * 1.3
            a = i * 2.399 + 1
            out = np.array([np.cos(a) * np.sqrt(1 - y * y), y, np.sin(a) * np.sqrt(1 - y * y)])
            s = big / max(part, 0.3) ** 0.35
            t.round(t.hard, at + out * size * 1.08, [(-s, 0, 0.6), (-s * 0.5, s * 0.87, 0.75), (s * 0.45, s * 0.9, 1.1), (s, 0, 1.45)], fruit * r.uniform(0.85, 1.15), 6 if part > 0.6 else 4)


def three(r):
    """Where the plants of a group stand, and how large each is."""
    return [(np.array([x, 0, z]) + r.normal(0, 0.06, 3) * [1, 0, 1], s) for x, z, s in ((-1.0, -0.55, 1.0), (1.05, -0.35, 0.93), (-0.05, 0.85, 1.05))]


def berries(low, high, fruit, wide=0.78, tall=0.72, leaf=0.3, stem=0.0, count=150, bear=34, big=0.075):
    """Three bushes; on those that are large there are berries. `stem`: how high the crown is above the ground."""
    def grow(t, r, part, v):
        g = [0.38, 0.6, 0.85, 1.0][v]
        for at, s in three(r):
            s = s * g
            middle = at + UP * (stem + tall * 0.72) * s
            if stem:
                t.round(t.soft, at, [(-0.05, 0.09 * s, 0.7), (stem * s * 1.15, 0.06 * s, 1.1)], rgb(126, 72, 40), 6, unit(UP + r.normal(0, 0.05, 3)))
            crown(t, r, part, middle, np.array([wide, tall, wide]) * s, count * (0.5 + 0.5 * g), leaf * (0.55 + 0.45 * g), (low, high), fruit if v == 3 else None, bear, big)
    return grow


def juniper(t, r, part, v):
    """Narrow, pointed and blue-green."""
    g = [0.4, 0.62, 0.85, 1.0][v]
    for at, s in three(r):
        s, high = s * g, 2.5 * s * g
        count = int(210 * part * (0.5 + 0.5 * g))
        for i in range(count):
            q = (i + 0.5) / count
            a, out = i * 2.399, 0.52 * s * (1 - q) ** 0.8 * min(q * 9 + 0.5, 1)
            place = at + np.array([np.cos(a) * out * 0.55, 0.06 + q * high * 0.9, np.sin(a) * out * 0.55])
            light = r.uniform(0.75, 1.2) * (0.75 + 0.35 * q)
            t.blade(place, turned(a + r.normal(0, 0.3), r.uniform(0.75, 1.2)), (0.24 + 0.22 * (1 - q)) * (0.4 + 0.6 * s) / part ** 0.35, 0.13 / part ** 0.5, 0.0,
                    np.clip(rgb(8, 62, 44) * light, 0, 1), np.clip(rgb(76, 164, 124) * light, 0, 1), 2)
        if v == 3:
            for i in range(int(30 * max(part, 0.3))):
                q = (i + 0.5) / int(30 * max(part, 0.3)) * 0.85
                a, out = i * 2.399 + 0.8, 0.5 * s * (1 - q) ** 0.8 * min(q * 5 + 0.6, 1) * 0.86
                b = 0.06 / max(part, 0.3) ** 0.35
                t.round(t.hard, at + np.array([np.cos(a) * out, 0.15 + q * high * 0.9, np.sin(a) * out]), [(-b, 0, 0.6), (-b / 2, b * 0.87, 0.75), (b / 2, b * 0.87, 1.1), (b, 0, 1.4)], rgb(60, 92, 214), 6 if part > 0.6 else 4)


def strawberries(t, r, part, v):
    """Flat on the ground: first leaves, then white flowers, then fruit."""
    g = [0.42, 0.7, 0.9, 1.0][v]
    for n in range(7):
        a, far = n * np.pi / 3 + 0.3, 0 if n == 6 else 1.05
        at = np.array([np.cos(a) * far * 1.25, 0.0, np.sin(a) * far * 0.9]) * (0.6 + 0.4 * g)
        for i in range([13, 8, 5][0 if part > 0.6 else 1 if part > 0.3 else 2]):
            b = i * 2.4 + n
            stalk = turned(b, r.uniform(0.5, 1.15))
            top = at + stalk * r.uniform(0.3, 0.5) * g
            light = r.uniform(0.78, 1.15)
            for k in (-0.9, 0, 0.9):
                out = unit(turned(b + k, 0.15))
                t.blade(top, out, 0.3 * g / part ** 0.3, 0.24 * g / part ** 0.3, 0.5, np.clip(rgb(22, 98, 16) * light, 0, 1), np.clip(rgb(116, 198, 54) * light, 0, 1), 2)
        for i in range([5, 4, 3][0 if part > 0.6 else 1 if part > 0.3 else 2] if v > 1 else 0):
            b = i * 1.3 + n * 0.7
            if v == 2:
                t.petals(at + np.array([np.cos(b) * 0.33, 0.47, np.sin(b) * 0.33]), unit(UP + turned(b, 0) * 0.5), 0.14, rgb(252, 252, 246), rgb(250, 206, 40), 5)
            else:
                out = at + np.array([np.cos(b) * 0.5, 0.3, np.sin(b) * 0.5])
                t.round(t.hard, out, [(-0.13, 0, 0.9), (-0.05, 0.075, 1.0), (0.05, 0.1, 1.1), (0.1, 0.05, 0.9), (0.1, 0.0, 0.6)], rgb(232, 26, 30), 7 if part > 0.6 else 4)


def cocoa(t, r, part, v):
    """A small tree whose fruit hang at its trunk."""
    g = [0.24, 0.5, 0.8, 1.0][v]
    high = 3.6 * g
    lean = unit(UP + np.array([0.07, 0, 0.04]))
    t.round(t.soft, np.zeros(3), [(-0.06, 0.2 * g + 0.02, 0.7), (0.25 * g, 0.13 * g + 0.015, 0.9), (high * 0.72, 0.08 * g + 0.01, 1.1)], rgb(138, 82, 50), 8 if part > 0.6 else 5, lean)
    arms = 5
    for k in range(arms):
        a = k * 2 * np.pi / arms + 0.4
        way = turned(a, 0.55)
        start = lean * high * (0.56 + 0.04 * k)
        end = start + way * high * 0.3
        t.round(t.soft, start, [(0, 0.06 * g + 0.005, 0.8), (high * 0.3, 0.025 * g + 0.004, 1.0)], rgb(138, 82, 50), 5 if part > 0.6 else 3, way)
        crown(t, r, part, end + UP * 0.1 * g, np.array([0.72, 0.5, 0.72]) * g, 52 if g > 0.4 else 26, 0.62 * (0.4 + 0.6 * g), (rgb(8, 58, 14), rgb(70, 152, 40)), flat=0.55)
    crown(t, r, part, lean * high * 0.9, np.array([0.8, 0.5, 0.8]) * g, 66 if g > 0.4 else 30, 0.62 * (0.4 + 0.6 * g), (rgb(8, 62, 14), rgb(92, 172, 46)), flat=0.45)
    if v == 3:
        for i in range(11 if part > 0.3 else 6):
            a = i * 2.4
            at = lean * high * (0.16 + 0.035 * i)
            out = turned(a, 0)
            colour = (rgb(250, 150, 30), rgb(246, 206, 50), rgb(216, 70, 30))[i % 3]
            if i % 2:
                at, out = at + turned(a, 0.5) * 0.3 * i / 4, turned(a, 0)
            t.round(t.hard, at + out * 0.2 + UP * 0.1, [(0, 0.03, 0.6), (0.07, 0.1, 0.95), (0.2, 0.125, 1.05), (0.34, 0.07, 1.0), (0.42, 0, 0.9)], colour, 8 if part > 0.6 else 5, unit(out * 0.3 - UP))


def all():
    yield plant("rice", 31, 4, rice)
    yield plant("blackroot", 32, 5, blackroot)
    yield plant("cassava", 33, 5, cassava)
    yield plant("cocoa", 34, 4, cocoa)
    yield plant("blueberries", 35, 4, berries(rgb(8, 66, 20), rgb(66, 158, 52), rgb(44, 78, 226), 0.9, 0.62, 0.27))
    yield plant("blackcurrants", 36, 4, berries(rgb(8, 54, 18), rgb(58, 132, 48), rgb(30, 22, 52), 0.8, 0.78, 0.33))
    yield plant("redcurrants", 37, 4, berries(rgb(28, 92, 20), rgb(126, 198, 74), rgb(232, 26, 30), 0.8, 0.78, 0.32, 0.12))
    yield plant("hackberries", 38, 4, berries(rgb(62, 74, 14), rgb(168, 168, 58), rgb(248, 142, 30), 0.86, 0.74, 0.3, 0.3))
    yield plant("juniper", 39, 4, juniper)
    yield plant("raspberries", 40, 4, berries(rgb(52, 116, 26), rgb(172, 222, 92), rgb(224, 30, 60), 0.84, 0.82, 0.32, bear=40))
    yield plant("seabuckthorn", 41, 4, berries(rgb(36, 62, 58), rgb(134, 164, 150), rgb(252, 146, 26), 0.82, 0.8, 0.3, 0.15, bear=46))
    yield plant("stinktree", 42, 4, berries(rgb(50, 74, 12), rgb(150, 170, 48), rgb(222, 40, 26), 0.7, 0.74, 0.33, 0.85))
    yield plant("strawberries", 43, 4, strawberries)


if __name__ == "__main__":
    write(all())
