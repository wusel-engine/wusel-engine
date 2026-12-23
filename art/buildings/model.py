# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Buildings as lists of flat polygons, for two painters: `pixels.py` (small pictures in the
manner of The Settlers II) and `render.py` (Blender: large pictures and The Settlers III).

Units are pixels of the small picture along three axes: X runs along the right wall (to the
right and up a third), Y along the left wall (to the left and up a half), Z up. The front
corner of a house is its origin. Round things are given with their radius in pixels.
"""
import math

# Real length of one unit along each axis (the camera looks down at 24 degrees).
METRIC = (1.2910, 1.5811, 1.0954)


class Model:
    def __init__(self):
        self.faces = []   # (points, material, group, weight)
        self.beams = []   # (a, b) for the wooden frame
        self.floor = []   # polygons of rubble under the frame
        self.group = 0

    def face(self, points, mat, weight=1.0, group=None):
        self.faces.append(([tuple(map(float, p)) for p in points], mat, group, weight))

    def part(self):
        self.group += 1
        return self.group

    # -- flat things
    def box(self, x0, y0, z0, x1, y1, z1, left, right=None, top=None, weight=1.0):
        right, top = right or left, top or left
        g = self.part()
        if left:
            self.face([(x0, y0, z0), (x0, y1, z0), (x0, y1, z1), (x0, y0, z1)], left, weight, (g, 0))
        if right:
            self.face([(x0, y0, z0), (x1, y0, z0), (x1, y0, z1), (x0, y0, z1)], right, weight, (g, 1))
        if top:
            self.face([(x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)], top, weight, (g, 2))

    def gable_y(self, x0, y0, x1, y1, z, h, roof, wall, over=2.0, front=None):
        """Ridge runs to the back left; the gable looks to the right."""
        m = (x0 + x1) / 2
        o, front = over, over if front is None else front
        d = o * h / (m - x0)
        self.face([(x0, y0, z), (x1, y0, z), (m, y0, z + h)], wall, 1.0, ("gable", self.part()))
        a, b = y0 - front, y1 + 1
        self.face([(x0 - o, a, z - d), (x0 - o, b, z - d), (m, b, z + h), (m, a, z + h)], roof)
        self.face([(x1 + o, a, z - d), (x1 + o, b, z - d), (m, b, z + h), (m, a, z + h)], roof)

    def gable_x(self, x0, y0, x1, y1, z, h, roof, wall, over=2.0, front=None):
        """Ridge runs to the right; the gable looks to the left."""
        m = (y0 + y1) / 2
        o, front = over, over if front is None else front
        d = o * h / (m - y0)
        self.face([(x0, y0, z), (x0, y1, z), (x0, m, z + h)], wall, 1.0, ("gable", self.part()))
        a, b = x0 - front, x1 + 1
        self.face([(a, y0 - o, z - d), (b, y0 - o, z - d), (b, m, z + h), (a, m, z + h)], roof)
        self.face([(a, y1 + o, z - d), (b, y1 + o, z - d), (b, m, z + h), (a, m, z + h)], roof)

    def hip(self, x0, y0, x1, y1, z, h, roof, over=2.0):
        o = over
        x0, y0, x1, y1 = x0 - o, y0 - o, x1 + o, y1 + o
        w, d = x1 - x0, y1 - y0
        if w > d:
            a, b = (x0 + d / 2, (y0 + y1) / 2, z + h), (x1 - d / 2, (y0 + y1) / 2, z + h)
        else:
            a, b = ((x0 + x1) / 2, y0 + w / 2, z + h), ((x0 + x1) / 2, y1 - w / 2, z + h)
        c = [(x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)]
        if w > d:
            self.face([c[0], c[1], b, a], roof), self.face([c[3], c[0], a], roof)
            self.face([c[1], c[2], b], roof), self.face([c[2], c[3], a, b], roof)
        else:
            self.face([c[0], c[1], a], roof), self.face([c[3], c[0], a, b], roof)
            self.face([c[1], c[2], b, a], roof), self.face([c[2], c[3], b], roof)

    def court(self, x0, y0, x1, y1, z, h, depth, roof, over=2.0, hole=(9, 7), pit="black"):
        """A roof around a yard: outer slopes go up to a rim, inner ones down to an opening."""
        o = over
        out = [(x0 - o, y0 - o), (x1 + o, y0 - o), (x1 + o, y1 + o), (x0 - o, y1 + o)]
        rim = [(x0 + depth, y0 + depth), (x1 - depth, y0 + depth), (x1 - depth, y1 - depth), (x0 + depth, y1 - depth)]
        cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
        a, b = hole
        inn = [(cx - a / 2, cy - b / 2), (cx + a / 2, cy - b / 2), (cx + a / 2, cy + b / 2), (cx - a / 2, cy + b / 2)]
        for i in range(4):
            j = (i + 1) % 4
            self.face([(*out[i], z), (*out[j], z), (*rim[j], z + h), (*rim[i], z + h)], roof)
            self.face([(*rim[i], z + h), (*rim[j], z + h), (*inn[j], z + h * .25), (*inn[i], z + h * .25)], roof)
        self.face([(*p, z + h * .25) for p in inn], pit)

    # -- round things; r is the radius in pixels of the picture
    @staticmethod
    def ring(cx, cy, z, r, n, turn=0.0):
        return [(cx + r * math.cos(2 * math.pi * (i / n + turn)) / METRIC[0],
                 cy + r * math.sin(2 * math.pi * (i / n + turn)) / METRIC[1], z) for i in range(n)]

    def lathe(self, cx, cy, profile, mat, n=44, weight=1.0, cap=None, lid=None):
        """`profile`: (radius, z) from below to above."""
        g = ("round", self.part())
        rings = [self.ring(cx, cy, z, max(r, 0.01), n) for r, z in profile]
        for a, b in zip(rings, rings[1:]):
            for i in range(n):
                j = (i + 1) % n
                self.face([a[i], a[j], b[j], b[i]], mat, weight, g)
        if cap:
            self.face(rings[-1], cap, weight)

    def cylinder(self, cx, cy, z0, z1, r, mat, cap=None, r1=None, n=36, weight=1.0):
        self.lathe(cx, cy, [(r, z0), (r if r1 is None else r1, z1)], mat, n, weight, cap or mat)

    def ball(self, cx, cy, z, r, mat, squash=1.0, n=32, weight=1.0, low=-0.5):
        steps = [low + (0.5 - low) * i / 8 for i in range(9)]
        self.lathe(cx, cy, [(r * math.cos(math.pi * t), z + r * squash * math.sin(math.pi * t) / METRIC[2])
                            for t in steps], mat, n, weight)

    def tube(self, points, r, mat, n=8, weight=1.4, r1=None):
        """A pipe or log through points; `r` in pixels."""
        real = [tuple(c * m for c, m in zip(p, METRIC)) for p in points]
        g, rings = ("round", self.part()), []
        for i, p in enumerate(real):
            a, b = real[max(i - 1, 0)], real[min(i + 1, len(real) - 1)]
            t = [b[k] - a[k] for k in range(3)]
            length = math.sqrt(sum(c * c for c in t)) or 1
            t = [c / length for c in t]
            up = (0, 0, 1) if abs(t[2]) < 0.9 else (0, 1, 0)
            u = (t[1] * up[2] - t[2] * up[1], t[2] * up[0] - t[0] * up[2], t[0] * up[1] - t[1] * up[0])
            k = math.sqrt(sum(c * c for c in u))
            u = [c / k for c in u]
            v = (t[1] * u[2] - t[2] * u[1], t[2] * u[0] - t[0] * u[2], t[0] * u[1] - t[1] * u[0])
            q = r if r1 is None else r + (r1 - r) * i / (len(real) - 1)
            rings.append([tuple((p[c] + q * (u[c] * math.cos(w) + v[c] * math.sin(w))) / METRIC[c] for c in range(3))
                          for w in (2 * math.pi * k / n for k in range(n))])
        for a, b in zip(rings, rings[1:]):
            for i in range(n):
                j = (i + 1) % n
                self.face([a[i], a[j], b[j], b[i]], mat, weight, g)
        return rings

    def log(self, a, b, r, bark="bark", cut="cut"):
        """From left to right; the sawn end is a little smaller than the log."""
        self.tube([a, b], r, bark, 12, 1.0)
        rings = self.tube([(a[0] - .3, *a[1:]), (a[0] - .2, *a[1:])], r * .72, cut, 12, 1.5)
        self.face(rings[0], cut, 1.5, self.faces[-1][2])

    # -- on walls. `left`: on the wall that looks to the left, `at` counts to the back
    def on_wall(self, left, plane, at, z, w, h, mat, lift=0.3, weight=1.3):
        if left:
            x = plane - lift
            p = [(x, at, z), (x, at + w, z), (x, at + w, z + h), (x, at, z + h)]
        else:
            y = plane - lift
            p = [(at, y, z), (at + w, y, z), (at + w, y, z + h), (at, y, z + h)]
        self.face(p, mat, weight, (mat, self.part()))

    def arch(self, left, plane, at, z, w, h, mat, lift=0.3, weight=1.2, n=10):
        r, pts = w / 2, []
        rise = r * (METRIC[1] if left else METRIC[0]) / METRIC[2]
        pts = [(at, z), (at + w, z)] + [(at + r + r * math.cos(math.pi * i / n), z + h - rise + rise * math.sin(math.pi * i / n))
                                        for i in range(n + 1)]
        if left:
            self.face([(plane - lift, a, b) for a, b in pts], mat, weight, (mat, self.part()))
        else:
            self.face([(a, plane - lift, b) for a, b in pts], mat, weight, (mat, self.part()))

    # -- the wooden frame
    def beam(self, *points):
        self.beams += list(zip(points, points[1:]))

    def frame_box(self, x0, y0, x1, y1, z, mid=None, base=True):
        c = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
        for i in range(4):
            a, b = c[i], c[(i + 1) % 4]
            self.beam((*a, 0), (*a, z))
            for h in ([0] if base else []) + ([mid] if mid else []) + [z]:
                self.beam((*a, h), (*b, h))
        if base:
            self.floor.append([(*p, 0) for p in c])

    def frame_gable_y(self, x0, y0, x1, y1, z, h, mid=None, base=True):
        """The box and the rafters of a roof whose ridge runs to the back left."""
        self.frame_box(x0, y0, x1, y1, z, mid, base)
        m = (x0 + x1) / 2
        for y in (y0, y1):
            self.beam((x0, y, z), (m, y, z + h), (x1, y, z))
        self.beam((m, y0, z + h), (m, y1, z + h))

    def frame_lean(self, x0, y0, x1, y1, z, h, base=True):
        """A roof that falls to the front."""
        for x in (x0, x1):
            self.beam((x, y0, 0), (x, y0, z))
            self.beam((x, y1, 0), (x, y1, z + h))
            self.beam((x, y0, z), (x, y1, z + h))
            if base:
                self.beam((x, y0, 0), (x, y1, 0))
        for y, k in ((y0, z), (y1, z + h)):
            self.beam((x0, y, k), (x1, y, k))
            if base:
                self.beam((x0, y, 0), (x1, y, 0))
        if base:
            self.floor.append([(x0, y0, 0), (x1, y0, 0), (x1, y1, 0), (x0, y1, 0)])
