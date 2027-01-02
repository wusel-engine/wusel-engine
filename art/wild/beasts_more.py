# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Makes the tame animals of The Settlers III and of Widelands, in the same way as `beasts.py` makes the others: a pig, and
what carries wares for each people of Widelands: horse, ox, reindeer and tapir.
PYTHONDONTWRITEBYTECODE=1 blender -b --factory-startup --python beasts_more.py -- FOLDER [pig horse …]"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from beasts_fourth import *  # noqa: E402 F403


def patches(p, size, seed, at=0.5):
    return step(at - 0.03, at + 0.03, noise(p * size, seed))


class Pig(Boar):
    high, thick = 0.70, 0.34
    fine, smooth, triangles = 0.02, 6, 2400
    pace = dict(seconds=0.95, far=0.72, duty=0.62, lift=0.07, low=0.02, order=(0.75, 0.25, 0.0, 0.5), fold=0.9)

    def build(self):
        joint, lump = self.joint, self.lump
        joint("body", None, (0, 0.76, -0.42))
        joint("chest", "body", (0, 0.78, 0.05))
        joint("neck", "chest", (0, 0.80, 0.42))
        joint("head", "neck", (0, 0.82, 0.62))
        joint("tail", "body", (0, 0.92, -0.80))
        joint("tail.end", "tail", (0, 0.98, -0.90))
        lump("body", (0, 0.76, -0.50), 0.345, (0, 0.72, -0.05), 0.385, 0.92)
        lump("chest", (0, 0.72, -0.05), 0.385, (0, 0.77, 0.30), 0.345, 0.90)
        lump("neck", (0, 0.80, 0.36), 0.315, (0, 0.82, 0.60), 0.240, 0.95)
        lump("head", (0, 0.84, 0.64), 0.230, (0, 0.76, 0.82), 0.180, 1.0)
        lump("head", (0, 0.74, 0.86), 0.140, (0, 0.67, 1.06), 0.100, 1.05)
        for side in (1, -1):
            lump("head", (side * 0.15, 1.03, 0.66), 0.062, (side * 0.21, 1.02, 0.84), 0.030, 1.1)
        lump("tail", (0, 0.92, -0.80), 0.032, (0.03, 1.00, -0.90), 0.026)
        lump("tail.end", (0.03, 1.00, -0.90), 0.026, (0.06, 0.93, -0.95), 0.024)
        lump("tail.end", (0.06, 0.93, -0.95), 0.024, (0.0, 0.88, -0.93), 0.022)
        fore = [(0.18, 0.60, 0.30), (0.185, 0.40, 0.24), (0.18, 0.20, 0.30), (0.18, 0.06, 0.30), (0.18, 0.045, 0.35)]
        hind = [(0.18, 0.62, -0.50), (0.195, 0.41, -0.38), (0.185, 0.23, -0.57), (0.185, 0.06, -0.53), (0.185, 0.045, -0.47)]
        for name, side in (("l", 1), ("r", -1)):
            self.leg("f" + name, "chest", side, fore, (0.170, 0.095, 0.058, 0.055, 0.046))
            self.leg("h" + name, "body", side, hind, (0.220, 0.120, 0.058, 0.055, 0.046))

    def rough(self, p):
        return 0.010 * (noise(p * 7, 2) - 0.5)

    def coat(self, p, n, on):
        x, y, z = np.abs(p[:, 0]), p[:, 1], p[:, 2]
        c = np.tile(V([0.95, 0.66, 0.58]), (len(p), 1))
        c = mix(c, [0.99, 0.79, 0.71], step(0.2, 0.9, n[:, 1]) * 0.8)
        c = mix(c, [0.78, 0.47, 0.41], step(0.2, 0.9, -n[:, 1]) * 0.7)
        c = mix(c, [0.55, 0.38, 0.30], step(0.62, 0.75, noise(p * 5, 8)) * step(0.5, 0.3, y) * 0.6)
        head = on == "head"
        c = mix(c, [0.90, 0.48, 0.44], head * step(1.08, 1.13, z))
        c = mix(c, [0.45, 0.16, 0.15], head * step(1.13, 1.145, z) * (np.hypot(x - 0.045, (y - 0.68) * 0.7) < 0.022))
        c = mix(c, [0.88, 0.50, 0.46], head * step(0.95, 1.0, y) * step(0.12, 0.15, x) * step(0.2, 0.8, -n[:, 1]))
        return mix(c, [0.32, 0.22, 0.20], np.char.startswith(on, "foot") * step(0.07, 0.04, y))

    eyes = ((0.150, 0.880, 0.815), 0.019, (0.25, 0.14, 0.08))
    nose = None
    fur = (40, 40, 14, 0.10)


class Carrier(Beast):
    """It has a cloth on its back, with a girth round its belly, for what it carries."""
    cloth, hem = (0.62, 0.12, 0.10), (0.93, 0.76, 0.34)
    saddle = (-0.45, 0.20, 1.20)      # from, to, how far down
    top = 1.40                        # of the cloth

    def joint(self, name, on, at):
        super().joint(name, on, at)
        if name == "chest":
            # (what it carries lies there: the engine looks for the bone of this name)
            super().joint("load", "chest", (0, self.top, (self.saddle[0] + self.saddle[1]) / 2))

    def idle(self, t):
        down = float(step(0.10, 0.24, V(t)) - step(0.70, 0.84, V(t)))
        chews = math.sin(10 * TWO * t) * down
        return {
            "neck": (self.bows * down, 0.10 * math.sin(TWO * t) * down, 0),
            "head": (0.28 * down + 0.03 * chews, 0.25 * math.sin(TWO * t) * (1 - down), 0),
            "tail": (0, 0, 0.30 * math.sin(4 * TWO * t)),
            "tail.end": (0, 0, 0.35 * math.sin(4 * TWO * t - 0.9)),
        }
    bows = 0.9

    def on_back(self, p, on):
        a, b, low = self.saddle
        return np.isin(on, ("body", "chest")) * step(a - 0.01, a + 0.01, p[:, 2]) * step(b + 0.01, b - 0.01, p[:, 2]) * step(low - 0.01, low + 0.01, p[:, 1])

    def rough(self, p):
        far = self.far(p)
        on = V([self.lumps[i][0] for i in far.argmin(1)])
        return self.on_back(p, on) * 0.025

    def dressed(self, c, p, on):
        a, b, low = self.saddle
        z, y = p[:, 2], p[:, 1]
        belt = np.isin(on, ("body", "chest")) * (np.abs(z - (a + b) / 2) < 0.045)
        c = mix(c, [0.25, 0.14, 0.08], belt * 1.0)
        on_ = self.on_back(p, on)
        c = mix(c, self.cloth, on_)
        edge = np.minimum(np.minimum(z - a, b - z), y - low)
        return mix(c, self.hem, on_ * (edge > 0.025) * (edge < 0.075))


class Horse(Carrier):
    high, thick = 1.50, 0.42
    fine, smooth, triangles = 0.03, 6, 3200
    pace = dict(seconds=1.05, far=1.70, duty=0.62, lift=0.18, low=0.04, order=(0.75, 0.25, 0.0, 0.5), fold=1.0)
    saddle = (-0.52, 0.18, 1.42)
    top = 1.83

    def build(self):
        joint, lump = self.joint, self.lump
        joint("body", None, (0, 1.52, -0.66))
        joint("chest", "body", (0, 1.52, 0.02))
        joint("neck", "chest", (0, 1.68, 0.52))
        joint("head", "neck", (0, 2.28, 0.98))
        joint("tail", "body", (0, 1.72, -1.06))
        joint("tail.end", "tail", (0, 1.30, -1.24))
        lump("body", (0, 1.52, -0.72), 0.380, (0, 1.44, -0.10), 0.385, 0.88)
        lump("chest", (0, 1.44, -0.10), 0.385, (0, 1.48, 0.42), 0.390, 0.78)
        lump("neck", (0, 1.62, 0.50), 0.310, (0, 1.98, 0.78), 0.215, 0.62)
        lump("neck", (0, 1.98, 0.78), 0.215, (0, 2.26, 0.96), 0.165, 0.62)
        lump("neck", (0, 1.86, 0.42), 0.085, (0, 2.42, 0.86), 0.075, 0.5)
        lump("head", (0, 2.26, 1.02), 0.170, (0, 2.10, 1.24), 0.135, 0.78)
        lump("head", (0, 2.10, 1.24), 0.135, (0, 1.88, 1.48), 0.092, 0.85)
        lump("head", (0, 2.40, 0.98), 0.070, (0, 2.30, 1.14), 0.050, 0.8)
        for side in (1, -1):
            lump("head", (side * 0.08, 2.38, 0.95), 0.050, (side * 0.105, 2.56, 0.96), 0.022, 0.8)
        lump("tail", (0, 1.72, -1.04), 0.080, (0, 1.32, -1.24), 0.090)
        lump("tail.end", (0, 1.32, -1.24), 0.095, (0, 0.74, -1.26), 0.050)
        fore = [(0.20, 1.30, 0.44), (0.21, 0.94, 0.34), (0.20, 0.46, 0.43), (0.20, 0.12, 0.44), (0.20, 0.075, 0.52)]
        hind = [(0.20, 1.38, -0.72), (0.23, 0.96, -0.50), (0.21, 0.58, -0.86), (0.21, 0.12, -0.78), (0.21, 0.075, -0.70)]
        for name, side in (("l", 1), ("r", -1)):
            self.leg("f" + name, "chest", side, fore, (0.220, 0.120, 0.066, 0.064, 0.082))
            self.leg("h" + name, "body", side, hind, (0.310, 0.155, 0.070, 0.064, 0.082))

    def coat(self, p, n, on):
        x, y, z = np.abs(p[:, 0]), p[:, 1], p[:, 2]
        c = np.tile(V([0.46, 0.22, 0.09]), (len(p), 1))
        c = mix(c, [0.60, 0.33, 0.15], step(0.1, 0.9, n[:, 1]) * 0.6)
        c = mix(c, [0.28, 0.12, 0.05], step(0.2, 0.9, -n[:, 1]) * 0.6)
        dark = V([0.09, 0.06, 0.05])
        # mane, tail, and the tuft between the ears
        behind = z - 0.52 - (y - 1.68) * 0.77
        c = mix(c, dark, (on == "neck") * step(-0.155, -0.175, behind) * step(0.11, 0.08, x))
        head = on == "head"
        c = mix(c, dark, head * step(2.36, 2.40, y) * step(0.055, 0.045, x))
        c = mix(c, dark, np.char.startswith(on, "tail"))
        legs = legs_of(on)
        c = mix(c, [0.16, 0.08, 0.05], legs * step(0.70, 0.45, y))
        c = mix(c, [0.93, 0.90, 0.84], legs * step(0.34, 0.31, y) * np.char.startswith(on, "shank.h"))
        c = mix(c, [0.93, 0.90, 0.84], head * step(0.045, 0.030, x) * step(0.1, 0.5, n[:, 1]) * step(1.05, 1.10, z))
        c = mix(c, [0.26, 0.15, 0.12], head * step(1.46, 1.54, z))
        c = mix(c, dark, np.char.startswith(on, "foot") * step(0.13, 0.10, y))
        return self.dressed(c, p, on)

    eyes = ((0.108, 2.235, 1.155), 0.026, (0.16, 0.08, 0.04))
    nose = None
    fur = (30, 30, 14, 0.10)


class Ox(Carrier):
    high, thick = 1.25, 0.50
    fine, smooth, triangles = 0.032, 6, 3000
    pace = dict(seconds=1.25, far=1.35, duty=0.64, lift=0.13, low=0.04, order=(0.75, 0.25, 0.0, 0.5), fold=0.85)
    saddle = (-0.62, 0.10, 1.32)
    top = 1.75
    cloth, hem = (0.18, 0.28, 0.52), (0.90, 0.84, 0.66)

    def build(self):
        Bull.build(self)
        # (no hump, longer horns)
        self.lumps = [l for l in self.lumps if not (l[0] == "chest" and l[1][1] > 1.6) and not (l[0] == "head" and l[1][1] >= 1.70)]
        self.lump("chest", (0, 1.52, 0.44), 0.27, (0, 1.50, 0.02), 0.25, 0.9)
        for side in (1, -1):
            self.lump("head", (side * 0.12, 1.72, 1.16), 0.066, (side * 0.46, 1.74, 1.16), 0.054)
            self.lump("head", (side * 0.46, 1.74, 1.16), 0.054, (side * 0.62, 1.96, 1.24), 0.036)
            self.lump("head", (side * 0.62, 1.96, 1.24), 0.036, (side * 0.60, 2.16, 1.32), 0.016)

    def coat(self, p, n, on):
        x, y, z = np.abs(p[:, 0]), p[:, 1], p[:, 2]
        c = np.tile(V([0.93, 0.89, 0.80]), (len(p), 1))
        brown = patches(p * [1, 1, 1], 1.7, 11, 0.52)
        c = mix(c, [0.56, 0.27, 0.12], brown)
        c = mix(c, [0.50, 0.38, 0.30], step(0.2, 0.9, -n[:, 1]) * 0.45)
        head = on == "head"
        c = mix(c, [0.52, 0.25, 0.11], head * step(0.05, 0.09, x))
        c = mix(c, [0.86, 0.66, 0.58], head * step(1.52, 1.60, z) * step(1.32, 1.24, y))
        horn = head * step(1.665, 1.685, y) * step(0.19, 0.21, x)
        c = mix(c, [0.92, 0.87, 0.72], horn)
        c = mix(c, [0.16, 0.13, 0.12], horn * step(2.02, 2.08, y))
        c = mix(c, [0.16, 0.12, 0.10], np.char.startswith(on, "foot") * step(0.17, 0.12, y))
        c = mix(c, [0.40, 0.20, 0.10], (on == "tail.end") * step(0.86, 0.80, y))
        return self.dressed(c, p, on)

    eyes, nose, fur = Bull.eyes, Bull.nose, Bull.fur


class Reindeer(Carrier):
    high, thick = 1.10, 0.36
    fine, smooth, triangles = 0.024, 4, 3400
    pace = dict(seconds=0.95, far=1.30, duty=0.60, lift=0.16, low=0.03, order=(0.75, 0.25, 0.0, 0.5), fold=1.0)
    saddle = (-0.42, 0.14, 1.06)
    top = 1.39
    cloth, hem = (0.16, 0.40, 0.44), (0.94, 0.88, 0.74)

    def build(self):
        joint, lump = self.joint, self.lump
        joint("body", None, (0, 1.12, -0.52))
        joint("chest", "body", (0, 1.12, 0.02))
        joint("neck", "chest", (0, 1.20, 0.44))
        joint("head", "neck", (0, 1.60, 0.84))
        joint("tail", "body", (0, 1.26, -0.84))
        joint("tail.end", "tail", (0, 1.16, -0.93))
        lump("body", (0, 1.13, -0.56), 0.290, (0, 1.08, -0.05), 0.310, 0.86)
        lump("chest", (0, 1.08, -0.05), 0.310, (0, 1.12, 0.36), 0.310, 0.82)
        lump("neck", (0, 1.20, 0.42), 0.260, (0, 1.58, 0.80), 0.165, 0.80)
        lump("neck", (0, 1.00, 0.54), 0.130, (0, 1.36, 0.80), 0.100, 0.7)
        lump("head", (0, 1.64, 0.86), 0.140, (0, 1.56, 1.02), 0.115, 0.9)
        lump("head", (0, 1.55, 1.03), 0.112, (0, 1.42, 1.23), 0.082, 0.9)
        for side in (1, -1):
            lump("head", (side * 0.10, 1.70, 0.82), 0.042, (side * 0.27, 1.73, 0.78), 0.024)
            # Antlers: a long bow back and up, one branch over the brow, some at the top
            bow = [(0.06, 1.76, 0.88), (0.19, 1.98, 0.72), (0.34, 2.26, 0.62), (0.40, 2.52, 0.74), (0.34, 2.72, 0.94)]
            for i, (a, b) in enumerate(zip(bow, bow[1:])):
                lump("head", (side * a[0], *a[1:]), 0.042 - 0.005 * i, (side * b[0], *b[1:]), 0.037 - 0.005 * i)
            for a, b in (((0.09, 1.82, 0.84), (0.10, 1.94, 1.14)), ((0.38, 2.46, 0.70), (0.48, 2.70, 0.62)), ((0.40, 2.52, 0.74), (0.50, 2.78, 0.82)), ((0.26, 2.12, 0.66), (0.30, 2.30, 0.44))):
                lump("head", (side * a[0], *a[1:]), 0.030, (side * b[0], *b[1:]), 0.019)
        lump("tail", (0, 1.26, -0.82), 0.070, (0, 1.14, -0.93), 0.050)
        lump("tail.end", (0, 1.16, -0.93), 0.050, (0, 1.06, -0.95), 0.034)
        fore = [(0.16, 0.96, 0.36), (0.17, 0.70, 0.28), (0.16, 0.36, 0.36), (0.16, 0.08, 0.37), (0.16, 0.050, 0.45)]
        hind = [(0.16, 1.02, -0.56), (0.18, 0.72, -0.40), (0.165, 0.44, -0.66), (0.165, 0.08, -0.60), (0.165, 0.050, -0.52)]
        for name, side in (("l", 1), ("r", -1)):
            self.leg("f" + name, "chest", side, fore, (0.170, 0.090, 0.050, 0.052, 0.056))
            self.leg("h" + name, "body", side, hind, (0.230, 0.115, 0.050, 0.052, 0.056))

    def rough(self, p):
        return super().rough(p) + 0.02 * noise(p * [14, 6, 14], 3) * step(1.0, 1.1, p[:, 1]) * step(1.45, 1.35, p[:, 1]) * (p[:, 2] > 0.4)

    def coat(self, p, n, on):
        x, y, z = np.abs(p[:, 0]), p[:, 1], p[:, 2]
        c = np.tile(V([0.45, 0.34, 0.26]), (len(p), 1))
        c = mix(c, [0.56, 0.45, 0.36], step(0.2, 0.9, n[:, 1]) * 0.6)
        c = mix(c, [0.88, 0.84, 0.77], step(0.2, 0.8, -n[:, 1]) * 0.8)
        c = mix(c, [0.90, 0.87, 0.80], (on == "neck") * step(0.02, 0.10, z - 0.44 - (y - 1.20) * 0.9))
        c = mix(c, [0.90, 0.87, 0.80], np.char.startswith(on, "tail"))
        c = mix(c, [0.25, 0.18, 0.14], legs_of(on) * step(0.62, 0.40, y))
        c = mix(c, [0.90, 0.87, 0.80], legs_of(on) * step(0.16, 0.14, y) * step(0.08, 0.10, y))
        head = on == "head"
        c = mix(c, [0.30, 0.21, 0.16], head * step(1.02, 1.12, z) * step(1.7, 1.6, y))
        horn = head * np.maximum(step(1.80, 1.83, y), step(1.77, 1.80, y) * (x < 0.14))
        c = mix(c, [0.74, 0.60, 0.44], horn)
        c = mix(c, [0.93, 0.87, 0.74], horn * step(2.5, 2.75, y))
        c = mix(c, [0.10, 0.08, 0.07], np.char.startswith(on, "foot") * step(0.08, 0.06, y))
        return self.dressed(c, p, on)

    eyes = ((0.112, 1.620, 0.985), 0.022, (0.14, 0.08, 0.05))
    nose = ((0, 1.420, 1.305), 0.040)
    fur = (40, 40, 16, 0.22)


class Tapir(Carrier):
    high, thick = 0.85, 0.40
    fine, smooth, triangles = 0.024, 6, 2600
    pace = dict(seconds=0.95, far=1.00, duty=0.62, lift=0.10, low=0.03, order=(0.75, 0.25, 0.0, 0.5), fold=0.9)
    saddle = (-0.42, 0.10, 0.98)
    top = 1.32
    cloth, hem = (0.86, 0.50, 0.10), (0.20, 0.44, 0.30)
    bows = 0.55

    def build(self):
        joint, lump = self.joint, self.lump
        joint("body", None, (0, 0.96, -0.48))
        joint("chest", "body", (0, 0.96, 0.05))
        joint("neck", "chest", (0, 1.02, 0.46))
        joint("head", "neck", (0, 1.12, 0.78))
        joint("tail", "body", (0, 1.04, -0.90))
        joint("tail.end", "tail", (0, 0.96, -0.97))
        lump("body", (0, 0.97, -0.55), 0.370, (0, 0.93, -0.05), 0.385, 0.86)
        lump("chest", (0, 0.93, -0.05), 0.385, (0, 0.95, 0.36), 0.335, 0.84)
        lump("neck", (0, 1.00, 0.42), 0.300, (0, 1.12, 0.74), 0.210, 0.78)
        lump("neck", (0, 1.28, 0.34), 0.060, (0, 1.36, 0.72), 0.055, 0.6)
        lump("head", (0, 1.14, 0.78), 0.200, (0, 1.08, 0.98), 0.155, 0.82)
        lump("head", (0, 1.07, 1.00), 0.145, (0, 1.00, 1.20), 0.088, 0.85)
        # the short trunk
        lump("head", (0, 1.05, 1.18), 0.080, (0, 0.98, 1.33), 0.062, 0.9)
        lump("head", (0, 0.98, 1.33), 0.062, (0, 0.86, 1.38), 0.045, 1.0)
        for side in (1, -1):
            lump("head", (side * 0.12, 1.30, 0.74), 0.056, (side * 0.17, 1.42, 0.72), 0.040, 0.9)
        lump("tail", (0, 1.04, -0.88), 0.050, (0, 0.94, -0.97), 0.030)
        lump("tail.end", (0, 0.94, -0.97), 0.030, (0, 0.88, -0.98), 0.024)
        fore = [(0.19, 0.78, 0.36), (0.20, 0.52, 0.28), (0.19, 0.26, 0.36), (0.19, 0.07, 0.36), (0.19, 0.055, 0.42)]
        hind = [(0.19, 0.80, -0.56), (0.21, 0.53, -0.40), (0.20, 0.30, -0.64), (0.20, 0.07, -0.60), (0.20, 0.055, -0.53)]
        for name, side in (("l", 1), ("r", -1)):
            self.leg("f" + name, "chest", side, fore, (0.190, 0.110, 0.072, 0.068, 0.060))
            self.leg("h" + name, "body", side, hind, (0.250, 0.140, 0.072, 0.068, 0.060))

    def coat(self, p, n, on):
        x, y, z = np.abs(p[:, 0]), p[:, 1], p[:, 2]
        c = np.tile(V([0.17, 0.14, 0.15]), (len(p), 1))
        c = mix(c, [0.28, 0.24, 0.25], step(0.1, 0.9, n[:, 1]) * 0.7)
        pale = np.isin(on, ("body", "upper.hl", "upper.hr", "chest")) * step(0.02, -0.02, z + 0.06 * np.sin(y * 7)) * step(0.62, 0.68, y)
        c = mix(c, [0.90, 0.88, 0.84], pale)
        head = on == "head"
        c = mix(c, [0.92, 0.90, 0.86], head * step(1.385, 1.40, y))
        c = mix(c, [0.48, 0.38, 0.37], head * step(1.28, 1.40, z))
        return self.dressed(c, p, on)

    eyes = ((0.140, 1.160, 0.965), 0.019, (0.16, 0.09, 0.05))
    nose = None
    fur = (34, 34, 14, 0.12)


KINDS = {"pig": Pig, "horse": Horse, "ox": Ox, "reindeer": Reindeer, "tapir": Tapir}


if __name__ == "__main__":
    beasts.KINDS = KINDS
    folder, *wanted = sys.argv[sys.argv.index("--") + 1:]
    for name in wanted or KINDS:
        beasts.make(name, folder)
