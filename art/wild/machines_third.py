# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The war machines that only The Settlers III has, in the same way as `machines.py` makes the others: a cannon of the
Asians and a gong of the Amazons. blender -b --factory-startup --python machines_third.py -- FOLDER [cannon gong]"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import machines  # noqa: E402
from machines import *  # noqa: E402 F403

LACQUER, BRONZE, JADE = rgb(176, 36, 28), rgb(190, 128, 56), rgb(70, 150, 112)


class Cannon(Machine):
    """A barrel of bronze that ends in the head of a dragon, on a red cart with a roof over its powder."""
    clips = Machine.clips | {"shoot": (2.4, 60)}

    def build(self):
        self.bone("frame", "all", (0, 0.7, 0))
        for x in (-0.62, 0.62):
            self.beam((x, 0.85, -2.2), (x, 0.85, 1.7), 0.2, 0.3, LACQUER)
            self.beam((x, 1.0, 0.75), (x, 1.72, 0.55), 0.18, 0.5, LACQUER, up=(0, 0, 1))
            self.beam((x, 1.0, -0.45), (x, 1.6, 0.35), 0.14, 0.2, DARKWOOD, up=(0, 0, 1))
            self.turned((x * 1.03, 1.72, 0.5), (x, 0, 0), [(-0.12, 0.2), (0.1, 0.2), (0.1, 0.2), (0.14, 0.1), (0.16, 0)], BRASS, METAL, 12)
            curl = [(x, 0.85 + 0.25 * k / 6 + 0.16 * math.sin(k), 1.7 + 0.1 * k - 0.02 * k * k) for k in range(7)]
            self.tube(curl, np.linspace(0.13, 0.05, 7), BRASS, METAL, 7)
            for z in (-1.9, -0.7, 1.45):
                self.beam((x, 0.68, z), (x, 1.03, z), 0.25, 0.1, BRASS, METAL, up=(0, 0, 1))
        for z in (-2.1, -1.0, 0.1, 1.5):
            self.beam((-0.7, 0.82, z), (0.7, 0.82, z), 0.18, 0.18, DARKWOOD)
        for i in range(5):
            self.beam((-0.52 + 0.26 * i, 0.99, -2.2), (-0.52 + 0.26 * i, 0.99, -0.3), 0.24, 0.06, OAK if i % 2 else PINE)
        # Powder and balls under a small roof with turned-up corners
        for x in (-0.55, 0.55):
            for z in (-2.05, -1.0):
                self.rod((x, 0.95, z), (x, 2.12, z), 0.055, LACQUER, WOOD, 8)
        rows = []
        for v in np.linspace(-1, 1, 9):
            row = []
            for u in np.linspace(-1, 1, 9):
                up = 0.5 * (1 - abs(u)) ** 1.5 + 0.2 * (abs(u) * abs(v)) ** 3
                row.append((u * 0.88, 2.06 + up, -1.52 + v * 0.86))
            rows.append(row)
        self.own = True
        self.sheet(rows, LINEN, CLOTH, 0.07)
        self.own = False
        self.rod((0, 2.6, -2.42), (0, 2.6, -0.62), 0.07, BRASS, METAL, 8)
        for z in (-2.42, -0.62):
            self.ball((0, 2.64, z), 0.12, BRASS)
        self.turned((-0.2, 1.02, -1.75), UP, [(0, 0.2), (0.25, 0.25), (0.5, 0.2), (0.5, 0.2), (0.5, 0)], REDWOOD, WOOD, 12)
        for h in (0.1, 0.4):
            self.ring((-0.2, 1.02 + h, -1.75), UP, 0.225, 0.022, BRASS, METAL, 14, 5)
        for x, y, z in ((0.28, 1.15, -1.9), (0.28, 1.15, -1.6), (0.02, 1.15, -1.3), (0.3, 1.15, -1.3), (0.28, 1.35, -1.72)):
            self.ball((x, y, z), 0.135, BLACK, METAL, 10)
        # The barrel; it jumps back as it fires
        self.bone("barrel", "frame", (0, 1.72, 0.5))
        way = unit([0, 0.2, 1.0])
        at = V([0, 1.72, 0.5])
        self.turned(at, way, [(-1.42, 0), (-1.4, 0.08), (-1.3, 0.12), (-1.22, 0.06), (-1.18, 0.3), (-1.0, 0.4), (-0.8, 0.41), (-0.8, 0.41), (-0.8, 0.45), (-0.68, 0.45), (-0.68, 0.45), (-0.68, 0.37),
                               (0.0, 0.35), (0.0, 0.35), (0.0, 0.4), (0.1, 0.4), (0.1, 0.4), (0.1, 0.33), (0.9, 0.28), (0.9, 0.28), (0.9, 0.33), (1.0, 0.33), (1.0, 0.33), (1.0, 0.27), (1.35, 0.27)], BRONZE, METAL, 18)
        over = np.cross(way, (1, 0, 0))
        over *= np.sign(over[1])
        mouth = at + way * 1.35
        self.turned(mouth, way, [(-0.1, 0.3), (0.1, 0.38), (0.42, 0.33), (0.5, 0.27), (0.5, 0.27), (0.5, 0.18, BLACK), (0.2, 0.16, BLACK), (0.2, 0, BLACK)], BRONZE, METAL, 14)
        for s in (-1, 1):
            self.ball(mouth + over * 0.3 + V([s * 0.2, 0, 0]) + way * 0.1, 0.1, rgb(250, 240, 210), METAL, 9)
            self.ball(mouth + over * 0.33 + V([s * 0.22, 0, 0]) + way * 0.17, 0.05, BLACK, METAL, 7)
            horn = [mouth + over * (0.34 + 0.1 * k) + V([s * (0.2 + 0.035 * k), 0, 0]) - way * 0.13 * k for k in range(5)]
            self.tube(horn, np.linspace(0.07, 0.015, 5), BRASS, METAL, 6)
            for k in range(3):
                root = mouth + V([s * 0.33, 0, 0]) + over * (0.15 - 0.17 * k) - way * 0.02
                self.plate([root + over * 0.1, root + V([s * 0.24, 0, 0]) - way * 0.3, root - over * 0.1], 0.04, LACQUER, CLOTH, (0, 0, 1))
            beard = [mouth + V([s * (0.26 + 0.06 * k), 0, 0]) + way * (0.45 - 0.05 * k) + over * (-0.03 - 0.02 * k * k + 0.05 * k) for k in range(6)]
            self.tube(beard, np.linspace(0.035, 0.01, 6), BRASS, METAL, 5)
            for k in range(3):
                tooth = mouth + way * 0.5 + V([s * (0.06 + 0.07 * k), 0, 0]) + over * (0.25 - 0.045 * k)
                self.turned(tooth, way - over * 0.3, [(0, 0.035), (0.11, 0)], rgb(250, 244, 226), METAL, 5)
        for k in range(7):
            root = at + way * (-0.55 + 0.27 * k) + over * (0.36 - 0.012 * k)
            self.plate([root - way * 0.12, root + over * 0.2 - way * 0.1, root + way * 0.12], 0.05, JADE, METAL, (1, 0, 0))
        self.tube([at - way * 0.95 + over * 0.38, at - way * 1.0 + over * 0.52, at - way * 1.1 + over * 0.6], 0.025, ROPE, CLOTH, 5)
        for name, x, z in (("fl", 1, 0.95), ("fr", -1, 0.95), ("bl", 1, -1.55), ("br", -1, -1.55)):
            self.rolling(f"wheel.{name}", (x * 0.95, 0.68, z), 0.68, 0.16, LACQUER, 8, tyre=IRON, hub=BRASS)
        self.hang("frame")
        for z in (0.95, -1.55):
            self.rod((-0.95, 0.68, z), (0.95, 0.68, z), 0.08, IRON, METAL)

    def does(self, clip, t):
        out = super().does(clip, t)
        if clip == "shoot":
            kick = ease(0.0, 0.05, t) * (1 - ease(0.12, 0.7, t))
            hop = math.exp(-((t - 0.06) / 0.035) ** 2)
            out["barrel"] = ((-0.1 * hop, 0, 0), V([0, -0.09, -0.45]) * kick)
            out["frame"] = ((-0.035 * hop, 0, 0), V([0, 0.03 * hop, -0.12 * kick]))
        return out


class Gong(Machine):
    """A great gong in a frame of tusks; a log on ropes beats against it, and the noise goes out to the front."""
    clips = Machine.clips | {"shoot": (3.0, 72)}

    def build(self):
        self.bone("frame", "all", (0, 0.7, 0))
        for x in (-0.72, 0.72):
            self.rod((x, 0.9, -2.2), (x, 0.9, 1.7), 0.15, PINE, sides=10)
        for i in range(9):
            self.rod((-0.9, 1.06, -2.0 + 0.4 * i), (0.9, 1.06, -2.0 + 0.4 * i), 0.075 if i % 2 else 0.09, OAK if i % 2 else PINE, sides=8)
        for x in (-0.72, 0.72):
            for z in (-1.6, 0.0, 1.3):
                self.ring((x, 0.98, z), (0, 0, 1), 0.2, 0.035, ROPE, CLOTH, 12, 5)
        # The frame of the gong: two tusks that meet above it
        for s in (-1, 1):
            a = np.linspace(0, 1, 12)
            tusk = [(s * (0.92 + 0.34 * math.sin(PI * k) - 0.75 * k ** 3), 1.0 + 2.55 * k, 0.85) for k in a]
            self.tube(tusk, np.linspace(0.17, 0.06, 12), BONE, METAL, 10)
            for k in (1, 3, 9):
                self.ring(tusk[k], V(tusk[k + 1]) - V(tusk[k - 1]), 0.18 - 0.01 * k, 0.035, LEATHER if k == 3 else ROPE, CLOTH, 12, 5)
            self.rod((s * 0.95, 1.1, -0.1), (s * 1.18, 2.1, 0.8), 0.06, DARKWOOD, sides=7)
            self.rod((s * 0.8, 1.1, -1.75), (s * 0.55, 2.95, -1.05), 0.08, DARKWOOD, sides=8)
            self.rod((s * 0.8, 1.1, -0.35), (s * 0.55, 2.95, -1.05), 0.08, DARKWOOD, sides=8)
        self.rod((-0.8, 2.92, -1.05), (0.8, 2.92, -1.05), 0.09, DARKWOOD, sides=8)
        self.rod((-0.62, 3.4, 0.85), (0.62, 3.4, 0.85), 0.085, DARKWOOD, sides=8)
        # A moon above, with feathers in the owner's colour
        face = V([0, 3.5, 0.98])
        self.turned(face, (0, 0, 1), [(-0.08, 0.3), (0.05, 0.27), (0.1, 0.16), (0.12, 0)], LEATHER, WOOD, 14)
        bow = np.linspace(0.25 * PI, 1.75 * PI, 13)
        self.tube([face + V([0.17 * math.sin(a), 0.17 * math.cos(a), 0.11]) for a in bow], 0.02 + 0.05 * np.sin(np.linspace(0, PI, 13)), BONE, METAL, 7)
        for k in range(7):
            a = (k - 3) * 0.33
            way = V([math.sin(a), math.cos(a), -0.15])
            side = V([math.cos(a), -math.sin(a), 0])
            root = face + way * 0.26 - V([0, 0, 0.06])
            long = 0.8 - 0.05 * abs(k - 3)
            self.own = k % 2 == 0
            self.sheet([[root + way * long * u + side * v * 0.1 * math.sin(PI * min(u * 0.85 + 0.12, 1)) for u in np.linspace(0, 1, 6)] for v in (-1, 0, 1)], LINEN if k % 2 == 0 else rgb(246, 190, 40), CLOTH, 0.025)
        self.own = False
        # The gong on its ropes
        self.bone("gong", "frame", (0, 3.4, 0.85))
        middle = V([0, 2.2, 0.85])
        for s in (-1, 1):
            self.rod((s * 0.38, 3.4, 0.85), (s * 0.5, 2.98, 0.85), 0.03, ROPE, CLOTH, 5)
        self.turned(middle, (0, 0, 1), [(-0.1, 0), (-0.06, 0.3), (-0.06, 0.86), (-0.1, 0.96), (-0.06, 1.0), (0.04, 1.0), (0.08, 0.94), (0.05, 0.86), (0.05, 0.86), (0.07, 0.6), (0.07, 0.6), (0.1, 0.57), (0.07, 0.54), (0.07, 0.54), (0.08, 0.32), (0.08, 0.32), (0.18, 0.26), (0.24, 0.12), (0.25, 0)], BRASS * 1.05, METAL, 32)
        for k in range(12):
            a = k * PI / 6
            self.ball(middle + V([math.cos(a) * 0.73, math.sin(a) * 0.73, 0.06]), 0.05, BRONZE * 0.8, METAL, 6)
        # The log that beats it
        self.bone("log", "frame", (0, 2.92, -1.05))
        for z in (-1.45, -0.65):
            self.tube([(-0.3, 2.9, -1.05), (-0.2, 2.2, z), (0, 1.98, z), (0.2, 2.2, z), (0.3, 2.9, -1.05)], 0.03, ROPE, CLOTH, 5)
        self.turned((0, 2.2, -2.0), (0, 0, 1), [(0, 0), (0, 0.17), (0.1, 0.19), (1.6, 0.17), (1.75, 0.17)], OAK, WOOD, 12)
        self.turned((0, 2.2, -0.3), (0, 0, 1), [(0, 0.17), (0.02, 0.27), (0.25, 0.3), (0.36, 0.22), (0.4, 0)], LEATHER, CLOTH, 12)
        for z in (-1.9, -0.25):
            self.ring((0, 2.2, z), (0, 0, 1), 0.2, 0.035, LACQUER, CLOTH, 12, 5)
        self.hang("frame")
        # Skins over the back, two drums
        for s in (-1, 1):
            self.turned((s * 0.48, 1.13, -1.95), UP, [(0, 0.16), (0.2, 0.2), (0.5, 0.25), (0.5, 0.25), (0.53, 0.23, BONE), (0.53, 0, BONE)], rgb(168, 72, 34), WOOD, 12)
            self.ring((s * 0.48, 1.58, -1.95), UP, 0.245, 0.03, ROPE, CLOTH, 12, 5)
        for name, x, z in (("fl", 1, 1.05), ("fr", -1, 1.05), ("bl", 1, -1.5), ("br", -1, -1.5)):
            # (discs of one trunk, without spokes)
            self.rolling(f"wheel.{name}", (x * 1.08, 0.68, z), 0.68, 0.2, OAK, 6, tyre=DARKWOOD, hub=BONE)
            self.turned((x * 1.08 - 0.07, 0.68, z), (1, 0, 0), [(0, 0), (0, 0.6), (0.14, 0.6), (0.14, 0.6), (0.14, 0)], PINE, WOOD, 18)
        self.hang("frame")
        for z in (1.05, -1.5):
            self.rod((-1.08, 0.68, z), (1.08, 0.68, z), 0.09, DARKWOOD)

    def does(self, clip, t):
        out = super().does(clip, t)
        if clip == "walk":
            out["gong"] = ((0.05 * math.sin(4 * PI * t), 0, 0), None)
            out["log"] = ((0.04 * math.sin(4 * PI * t + 1), 0, 0), None)
        if clip == "shoot":
            # (the log is drawn back while the machine waits; at the beginning it strikes)
            drawn = ease(0.55, 0.97, t)
            strike = min(t / 0.05, 1) ** 2 if t < 0.05 else math.exp(-(t - 0.05) * 11) * math.cos((t - 0.05) * 30)
            out["log"] = (((0.42 * (1 - t / 0.05) if t < 0.05 else 0) - 0.42 * strike + 0.42 * drawn, 0, 0), None)
            ring_ = 0 if t < 0.05 else math.exp(-(t - 0.05) * 4) * math.sin((t - 0.05) * 42)
            out["gong"] = ((-0.24 * ring_ * (1 - ease(0.8, 1, t)), 0, 0.05 * ring_ * (1 - ease(0.8, 1, t))), None)
        return out


MACHINES = {"cannon": Cannon, "gong": Gong}

if __name__ == "__main__":
    folder, *wanted = sys.argv[sys.argv.index("--") + 1:]
    machines.PICTURES = {"grain": glb.png(grain()), "dress": glb.png(dress())}
    for name in wanted or MACHINES:
        MACHINES[name]().save(name, folder)
