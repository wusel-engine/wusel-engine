# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Parts to build houses of: walls with openings, roofs of straw and shakes, beams, doors, barrels, stones.

x is to the right, y up, z to whoever stands before the house. A person is 2.5 high."""
import math
from contextlib import contextmanager
from dataclasses import dataclass, field
import numpy as np
import paint
from paint import Area


def unit(v):
    v = np.asarray(v, float)
    return v / max(np.linalg.norm(v), 1e-9)


def cut(points, axis, line, above):
    """What is left of a convex polygon (rows of 2) on one side of a line along an axis."""
    out, n = [], len(points)
    side = [(p[axis] - line) * (1 if above else -1) for p in points]
    for i in range(n):
        a, b, sa, sb = points[i], points[(i + 1) % n], side[i], side[(i + 1) % n]
        if sa >= -1e-9:
            out.append(a)
        if (sa > 1e-9 and sb < -1e-9) or (sa < -1e-9 and sb > 1e-9):
            t = sa / (sa - sb)
            out.append((a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t))
    return out


def large(points):
    x, y = np.array([p[0] for p in points]), np.array([p[1] for p in points])
    return abs(np.dot(x, np.roll(y, -1)) - np.dot(y, np.roll(x, -1))) / 2 if len(points) > 2 else 0


@dataclass
class Face:
    points: np.ndarray           # counter-clockwise as seen from its front
    uv: np.ndarray               # pixels
    picture: str
    tint: tuple
    normals: np.ndarray
    part: str
    solid: bool                  # Takes light from others
    sheet: int                   # Faces of one sheet lie beside each other …
    lies: np.ndarray             # … at these places of it, in units


@dataclass
class Move:
    """Something that moves: around or along an axis through a place."""
    kind: str
    at: list
    axis: list
    far: float
    seconds: float


@dataclass
class House:
    seed: int = 1
    faces: list = field(default_factory=list)
    moves: dict = field(default_factory=dict)
    bursts: list = field(default_factory=list)
    entry: list = field(default_factory=lambda: [0, 0, 0])
    stands: list = field(default_factory=list)
    flags: list = field(default_factory=list)

    def __post_init__(self):
        self.m, self.part, self.dice, self.colour, self.walls = np.eye(4), "still", np.random.default_rng(self.seed), (1, 1, 1), None
        self.sheets, self.there = 0, set()

    # Where it is built

    @contextmanager
    def at(self, x=0.0, y=0.0, z=0.0, turn=0.0, lean=0.0, roll=0.0, size=1.0):
        """`turn`: to the left as seen from above; `lean`: its top comes forward; `roll`: its top goes to the left; all in degrees."""
        old = self.m
        (st, ct), (sl, cl), (sr, cr) = ((math.sin(math.radians(a)), math.cos(math.radians(a))) for a in (turn, lean, roll))
        t = np.array([[ct, 0, st], [0, 1, 0], [-st, 0, ct]])
        l = np.array([[1, 0, 0], [0, cl, -sl], [0, sl, cl]])
        r = np.array([[cr, -sr, 0], [sr, cr, 0], [0, 0, 1]])
        new = np.eye(4)
        new[:3, :3] = t @ l @ r * size
        new[:3, 3] = x, y, z
        self.m = old @ new
        try:
            yield self
        finally:
            self.m = old

    @contextmanager
    def dyed(self, r, g, b):
        old, self.colour = self.colour, tuple(a * b for a, b in zip(self.colour, (r, g, b)))
        try:
            yield self
        finally:
            self.colour = old

    @contextmanager
    def moving(self, name, kind, at, axis, far, seconds):
        self.moves[name] = Move(kind, self.world(at).tolist(), unit(self.m[:3, :3] @ np.asarray(axis, float)).tolist(), far, seconds)
        old, self.part = self.part, name
        try:
            yield self
        finally:
            self.part = old

    def world(self, p):
        return self.m[:3, :3] @ np.asarray(p, float) + self.m[:3, 3]

    def burst(self, effect, at, begins=0.0, ends=None):
        self.bursts.append({"effect": effect, "from": self.world(at).round(3).tolist(), "begins": begins, "ends": ends})

    def flag(self, x, y, z, size=1.0):
        """Here flies the flag of whoever owns the house. It isn't part of the model: whoever shows the house has it."""
        self.flags.append({"at": self.world((x, y, z)).round(3).tolist(), "size": size})

    def rnd(self, low, high):
        return float(self.dice.uniform(low, high))

    # The base of all

    def sheet(self):
        self.sheets += 1
        return self.sheets

    def face(self, points, uv, picture, tint=(1, 1, 1), normals=None, solid=True, sheet=None, lies=None):
        """It is seen from both sides, its back in the light that falls on the back. `normals` say which side is the front;
        without them it is the one from which the corners go round to the left."""
        points = np.asarray(points, float)
        n = np.zeros(3)
        for i in range(1, len(points) - 1):
            n += np.cross(points[i] - points[0], points[i + 1] - points[0])
        if normals is None:
            normals = np.tile(unit(n), (len(points), 1))
        elif n @ np.mean(normals, 0) < 0:
            points, uv, normals = points[::-1], uv[::-1], normals[::-1]
            lies = None if lies is None else lies[::-1]
        turn = self.m[:3, :3]
        world = points @ turn.T + self.m[:3, 3]
        # One that lies on another one would only flicker with it
        key = (self.part, *sorted(tuple(p) for p in (world * 1000).round().astype(int).tolist()))
        if key in self.there:
            return
        self.there.add(key)
        normals = np.asarray(normals, float) @ turn.T
        normals /= np.maximum(np.linalg.norm(normals, axis=1, keepdims=True), 1e-9)
        tint = tuple(min(a * b, 1) for a, b in zip(tint, self.colour))
        if lies is None:
            # A sheet of its own
            sheet, right = self.sheet(), unit(world[1] - world[0])
            n = unit(np.cross(right, world[2] - world[0]))
            lies = (world - world[0]) @ np.stack([right, np.cross(n, right)], 1)
        else:
            lies = np.asarray(lies, float) * np.cbrt(abs(np.linalg.det(turn)))
        self.faces.append(Face(world, np.asarray(uv, float), picture, tint, normals, self.part, solid, sheet, lies))

    def flat(self, points, paint: Area, o=(0, 0, 0), right=(1, 0, 0), up=(0, 1, 0), holes=(), start=None, solid=True):
        """A convex polygon, given in the plane through `o`, painted with an area that begins again beside itself as often
        as needed. `holes`: left, bottom, right, top. `start`: where in the area its left lower corner lies (0 to 1)."""
        o, right, up = np.asarray(o, float), unit(right), unit(up)
        pieces = [list(map(tuple, points))]
        for l, b, r, t in holes:
            new = []
            for p in pieces:
                new += [cut(p, 0, l, False), cut(p, 0, r, True)]
                middle = cut(cut(p, 0, l, True), 0, r, False) if len(p) > 2 else []
                if len(middle) > 2:
                    new += [cut(middle, 1, b, False), cut(middle, 1, t, True)]
            pieces = [p for p in new if large(p) > 1e-4]
        xs, ys = [p[0] for p in points], [p[1] for p in points]
        x0, y0, wide, high = min(xs), min(ys), max(xs) - min(xs), max(ys) - min(ys)
        w, h = paint.wide, paint.high
        if start is None:
            start = (self.rnd(0, 1 - wide / w) if wide < w else 0, self.rnd(0, 1 - high / h) if high < h else 0)
        x0, y0 = x0 - start[0] * w, y0 - start[1] * h
        sheet = self.sheet()
        for p in pieces:
            px, py = [q[0] for q in p], [q[1] for q in p]
            for i in range(int((min(px) - x0) / w + 1e-6), int(math.ceil((max(px) - x0) / w - 1e-6))):
                stripe = cut(cut(p, 0, x0 + i * w, True), 0, x0 + (i + 1) * w, False)
                for j in range(int((min(py) - y0) / h + 1e-6), int(math.ceil((max(py) - y0) / h - 1e-6))):
                    piece = cut(cut(stripe, 1, y0 + j * h, True), 1, y0 + (j + 1) * h, False) if len(stripe) > 2 else []
                    if large(piece) < 1e-5:
                        continue
                    uv = []
                    for x, y in piece:
                        fx, fy = (x - x0) / w - i, (y - y0) / h - j
                        uv.append(paint.at(1 - fx if i % 2 and not paint.plain else fx, 1 - fy if j % 2 and not paint.plain else fy))
                    self.face([o + right * x + up * y for x, y in piece], uv, paint.picture, paint.tint, solid=solid, sheet=sheet, lies=piece)

    def panel(self, l, b, r, t, paint, z=0.0, fit=False, **more):
        """An upright rectangle to the front; `fit`: the whole area, whatever its size."""
        if fit:
            uv = [paint.at(0, 0), paint.at(1, 0), paint.at(1, 1), paint.at(0, 1)]
            self.face([(l, b, z), (r, b, z), (r, t, z), (l, t, z)], uv, paint.picture, paint.tint)
        else:
            self.flat([(l, b), (r, b), (r, t), (l, t)], paint, (0, 0, z), **more)

    def box(self, low, high, paint, ends=None, top=None, bottom=False, sides="lrfb"):
        """`paint` for its front and back; `ends`: for left and right."""
        (l, b, k), (r, t, f) = low, high
        ends, top = ends or paint, top or paint
        if "f" in sides:
            self.flat([(l, b), (r, b), (r, t), (l, t)], paint, (0, 0, f))
        if "b" in sides:
            self.flat([(-r, b), (-l, b), (-l, t), (-r, t)], paint, (0, 0, k), (-1, 0, 0))
        if "r" in sides:
            self.flat([(-f, b), (-k, b), (-k, t), (-f, t)], ends, (r, 0, 0), (0, 0, -1))
        if "l" in sides:
            self.flat([(k, b), (f, b), (f, t), (k, t)], ends, (l, 0, 0), (0, 0, 1))
        self.flat([(l, -f), (r, -f), (r, -k), (l, -k)], top, (0, t, 0), (1, 0, 0), (0, 0, -1))
        if bottom:
            self.flat([(l, k), (r, k), (r, f), (l, f)], paint, (0, b, 0), (1, 0, 0), (0, 0, 1))

    def beam(self, a, b, wide=0.2, thick=None, paint=paint.BEAM, end=paint.PLANK_ENDS, up=(0, 1, 0), closed=True):
        """From one place to another, `wide` to the side and `thick` upwards."""
        a, b, thick = np.asarray(a, float), np.asarray(b, float), wide if thick is None else thick
        along, long = unit(b - a), np.linalg.norm(b - a)
        if abs(np.dot(along, unit(up))) > .95:
            up = (0, 0, 1)
        side = unit(np.cross(along, up))
        up = np.cross(side, along)
        for out, across, high, deep in ((side, up, thick, wide), (-side, -up, thick, wide), (up, -side, wide, thick), (-up, side, wide, thick)):
            # (right hand: along × across looks outwards)
            self.flat([(0, -high / 2), (long, -high / 2), (long, high / 2), (0, high / 2)], paint, a + out * deep / 2, along, across)
        if closed:
            for o, right in ((b, -side), (a, side)):
                e = end.of(fine=min(end.right - end.left, end.bottom - end.top) / max(wide, thick))
                self.flat([(-wide / 2, -thick / 2), (wide / 2, -thick / 2), (wide / 2, thick / 2), (-wide / 2, thick / 2)], e, o, right, up)

    def round(self, rings, paint, sides=8, repeat=None, axis=None, smooth=True, half=None, wild=0.0):
        """Around the y axis: `rings` are radius and height from below; `half`: from and to which angle, in degrees; `wild`: how uneven it is."""
        a0, a1 = half or (0, 360)
        angles = np.radians(np.linspace(a0, a1, sides + 1))
        rings = np.asarray(rings, float)
        steps = np.linalg.norm(np.diff(rings, axis=0), axis=1)
        far = np.concatenate([[0], np.cumsum(steps)])
        around = max(rings[:, 0]) * abs(angles[-1] - angles[0])
        if repeat is None:
            repeat = max(1, round(around / paint.wide))
        high = max(far[-1], 1e-9)
        uneven = 1 + wild * self.dice.uniform(-1, 1, (len(rings), sides + 1))
        if half is None:
            uneven[:, -1] = uneven[:, 0]
        at = lambda i, k: np.array([math.sin(angles[k]) * rings[i][0] * uneven[i][k], rings[i][1], math.cos(angles[k]) * rings[i][0] * uneven[i][k]])
        rows = max(1, math.ceil(high / paint.high - 0.05))
        sheet, arc = self.sheet(), float(np.mean(rings[:, 0])) * abs(angles[1] - angles[0])
        # Whole sides for each time the picture is there, or a side would show what lies beside it in the game's picture
        repeat = min(round(repeat), sides)
        begins = [round(m * sides / repeat) for m in range(repeat + 1)]
        time = np.searchsorted(begins, np.arange(sides), "right") - 1
        for i in range(len(rings) - 1):
            dr, dy = rings[i + 1] - rings[i]
            for k in range(sides):
                corners = [(i, k), (i, k + 1), (i + 1, k + 1), (i + 1, k)]
                points = [at(*c) for c in corners]
                normals = [unit((math.sin(angles[c]) * dy, -dr, math.cos(angles[c]) * dy)) for _, c in corners] if smooth else None
                n = int(time[k])
                u0, u1 = ((j - begins[n]) / (begins[n + 1] - begins[n]) for j in (k, k + 1))
                if n % 2:
                    u0, u1 = 1 - u0, 1 - u1
                v0, v1 = far[i] / high * rows, far[i + 1] / high * rows
                n = math.floor(v0 + 1e-6)
                (v0, v1) = (v0 - n, min(v1 - n, 1)) if n % 2 == 0 else (1 - v0 + n, max(1 - v1 + n, 0))
                uv = [paint.at(u0, v0), paint.at(u1, v0), paint.at(u1, v1), paint.at(u0, v1)]
                lies, some = [(j * arc, far[c]) for c, j in corners], [0, 1, 2, 3]
                if rings[i + 1][0] < 1e-6:
                    some = [0, 1, 2]
                if rings[i][0] < 1e-6:
                    some = [0, 2, 3]
                points, uv, lies, normals = ([rows_[c] for c in some] if rows_ else None for rows_ in (points, uv, lies, normals))
                self.face(points, uv, paint.picture, paint.tint, normals, sheet=sheet, lies=lies)

    def disc(self, r, y, paint, sides=8, down=False):
        """A round end, the whole area on it."""
        a = np.linspace(0, 2 * math.pi, sides, endpoint=False) * (-1 if down else 1)
        self.face([(math.sin(k) * r, y, math.cos(k) * r) for k in a], [paint.at(.5 + math.sin(k) / 2, .5 - math.cos(k) / 2) for k in a], paint.picture, paint.tint)

    def log(self, a, b, r=0.15, paint=paint.BARK, end=paint.LOG_END, sides=7, thin=1.0):
        a, b = np.asarray(a, float), np.asarray(b, float)
        d = b - a
        long = np.linalg.norm(d)
        old = self.m
        up = unit(d)
        side = unit(np.cross(up, (0.31, 0.2, 0.93)))
        new = np.eye(4)
        new[:3, :3] = np.stack([side, up, np.cross(side, up)], 1)
        new[:3, 3] = a
        self.m = old @ new
        self.round([(r, 0), (r * thin, long)], paint.of(fine=paint.fine * 1.4), sides, repeat=1)
        self.disc(r * thin, long, end, sides)
        self.disc(r, 0, end, sides, down=True)
        self.m = old

    def grid(self, points, paint, rows=None, flip=False, smooth=True, from_top=False):
        """A bent sheet: `points[i][j]`, i to the right, j upwards. Each two columns take the whole width of the area."""
        p = np.asarray(points, float)
        n, m = p.shape[0] - 1, p.shape[1] - 1
        across = np.cross(np.gradient(p, axis=0), np.gradient(p, axis=1))
        normals = across / np.maximum(np.linalg.norm(across, axis=2, keepdims=True), 1e-9)
        far = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(p[n // 2], axis=0), axis=1))])
        side = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=2).mean(1))]) * (-1 if flip else 1)
        sheet = self.sheet()
        for i in range(n):
            for j in range(m):
                u0, u1 = ((i % 4) / 2, (i % 4 + 1) / 2)
                if u0 >= 1:
                    u0, u1 = 2 - u0, 2 - u1
                if rows:
                    v0, v1 = rows[j]
                else:
                    v0, v1 = far[j] / paint.high, far[j + 1] / paint.high
                    k = math.floor(v0 + 1e-6)
                    v0, v1 = v0 - k, min(v1 - k, 1)
                corners = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)]
                uv = [paint.at(u0, v0), paint.at(u1, v0), paint.at(u1, v1), paint.at(u0, v1)]
                if flip:
                    corners, uv = corners[::-1], uv[::-1]
                sign = -1 if flip else 1
                q = [p[c] for c in corners]
                if np.linalg.norm(q[2] - q[3]) < 1e-6:
                    corners, uv, q = corners[:3], uv[:3], q[:3]
                lies = [(side[a], far[b]) for a, b in corners]
                self.face(q, uv, paint.picture, paint.tint, [sign * normals[c] for c in corners] if smooth else None, sheet=sheet, lies=lies)

    # Walls

    def wall(self, a, b, high, paint, low=0.0, holes=(), peak=None, start=None):
        """From `a` to `b` (x and z, its outer side to the right hand of whoever goes there … as seen from outside `a` is left);
        `peak`: the height of a gable in its middle."""
        a, b = np.array([a[0], 0, a[1]], float), np.array([b[0], 0, b[1]], float)
        long = np.linalg.norm(b - a)
        points = [(0, low), (long, low), (long, high)] + ([(long / 2, peak)] if peak else []) + [(0, high)]
        self.flat(points, paint, a, b - a, holes=holes, start=start)

    @contextmanager
    def on(self, a, b, z=0.0):
        """Works on a wall from `a` to `b`: x along it, z out of it."""
        d = np.array([b[0] - a[0], b[1] - a[1]], float)
        turn = -math.degrees(math.atan2(d[1], d[0]))
        with self.at(a[0], 0, a[1], turn=turn):
            with self.at(z=z):
                yield self

    def corners(self, corners, high, wide=0.24, paint=paint.BEAM, low=0.0):
        for (x, z) in corners:
            self.beam((x, low, z), (x, high, z), wide, wide, paint, closed=False)

    def hollow(self, l, b, r, t, deep=0.5, paint=paint.HOLLOW, back=None, floor=None):
        """What one sees in an opening."""
        dark = paint.dyed(.5, .5, .5)
        self.panel(l, b, r, t, back or dark, -deep, fit=True)
        s = paint
        self.flat([(-deep, b), (0, b), (0, t), (-deep, t)], s, (l, 0, 0), (0, 0, 1), solid=False)
        self.flat([(0, b), (deep, b), (deep, t), (0, t)], s, (r, 0, 0), (0, 0, -1), solid=False)
        self.flat([(l, 0), (r, 0), (r, deep), (l, deep)], floor or s, (0, b, 0), (1, 0, 0), (0, 0, -1), solid=False)
        self.flat([(l, -deep), (r, -deep), (r, 0), (l, 0)], s, (0, t, 0), (1, 0, 0), (0, 0, 1), solid=False)

    def frame(self, l, b, r, t, wide=0.16, deep=0.14, paint=paint.BEAM, sill=True, over=0.12):
        self.beam((l - wide / 2, b, deep / 4), (l - wide / 2, t, deep / 4), wide, deep, paint, up=(0, 0, 1), closed=False)
        self.beam((r + wide / 2, b, deep / 4), (r + wide / 2, t, deep / 4), wide, deep, paint, up=(0, 0, 1), closed=False)
        self.beam((l - wide - over, t + wide / 2, deep / 3), (r + wide + over, t + wide / 2, deep / 3), deep * 1.2, wide, paint)
        if sill:
            self.beam((l - wide - over / 2, b - wide / 3, deep / 2), (r + wide + over / 2, b - wide / 3, deep / 2), deep * 1.6, wide * .7, paint)

    def door(self, middle, wide=1.1, high=2.0, paint=paint.DOOR, beam=paint.BEAM, step=True, low=0.0, z=0.0):
        """A door in the wall one works on (its hole is `gap`); it opens inwards, and there one goes in."""
        l, r = middle - wide / 2, middle + wide / 2
        self.hollow(l, low, r, low + high, 0.7)
        with self.moving("door", "swing", (l, low, -.12), (0, 1, 0), 100, 0.5):
            self.panel(l, low, r, low + high, paint, -0.12, fit=True)
            self.flat([(-r, low), (-l, low), (-l, low + high), (-r, low + high)], paint, (0, 0, -.18), (-1, 0, 0), start=(0, 0))
        self.frame(l, low, r, low + high, paint=beam, sill=False)
        if step:
            self.box((l - .2, low - .3, 0), (r + .2, low + .06, .5), globals()["paint"].FLAGS)
        self.entry = self.world((middle, low, .5)).tolist()

    @staticmethod
    def gap(middle, wide=1.1, high=2.0, low=0.0):
        return (middle - wide / 2, low, middle + wide / 2, low + high)

    def window(self, middle, low, wide=.7, high=.7, paint=paint.GRATE, beam=paint.BEAM, shutters=None):
        """On the wall, no hole needed."""
        l, r, t = middle - wide / 2, middle + wide / 2, low + high
        self.panel(l, low, r, t, paint, .02, fit=True)
        self.frame(l, low, r, t, .1, .14, beam, over=.05)
        if shutters:
            for x0, x1 in ((l - .12 - wide / 2, l - .12), (r + .12, r + .12 + wide / 2)):
                self.box((x0, low - .03, 0), (x1, t + .03, .07), shutters)

    def ivy(self, x, y, wide=1.6, high=1.2, z=.05, tint=(1, 1, 1), roll=0.0):
        a = paint.IVY
        with self.at(x, y, z, roll=roll):
            uv = [a.at(0, 0), a.at(1, 0), a.at(1, 1), a.at(0, 1)]
            self.face([(-wide / 2, 0, 0), (wide / 2, 0, 0), (wide / 2, high, 0.04), (-wide / 2, high, 0.04)], uv, a.picture, tint, solid=False)

    def bush(self, x, z, r=0.6, tint=(1, 1, 1), y=0.0):
        """Leaves that lean on each other."""
        a = paint.IVY
        for k in range(5):
            turn = k * 72 + self.rnd(-15, 15)
            with self.at(x, y - r * .15, z, turn=turn):
                w, h, out = r * self.rnd(1.0, 1.3), r * self.rnd(1.0, 1.35), r * .55
                points = [(-w, 0, out), (w, 0, out), (w * .8, h, out * .2), (-w * .8, h, out * .2)]
                uv = [a.at(0, 0), a.at(1, 0), a.at(1, 1), a.at(0, 1)]
                n = [unit((p[0] * .6, .9, p[2] + .4)) for p in points]
                self.face(points, uv, a.picture, tint, n, solid=False)
                self.face(points[::-1], uv[::-1], a.picture, tint, n[::-1], solid=False)

    def round_hole(self, x, y, r=.3, wood=paint.BEAM):
        """A round window without glass, on the wall one works on."""
        dark = paint.HOLLOW.dyed(.4, .4, .4)
        a = np.linspace(0, 2 * math.pi, 11)
        self.face([(x + math.cos(k) * r, y + math.sin(k) * r, .02) for k in a[:-1]], [dark.at(.5 + math.cos(k) / 2, .5 + math.sin(k) / 2) for k in a[:-1]], dark.picture, dark.tint)
        for b, c in zip(a, a[1:]):
            q = r * 1.28
            p = [(x + math.cos(b) * r, y + math.sin(b) * r, .05), (x + math.cos(b) * q, y + math.sin(b) * q, .05), (x + math.cos(c) * q, y + math.sin(c) * q, .05), (x + math.cos(c) * r, y + math.sin(c) * r, .05)]
            self.face(p, [wood.at(*e) for e in ((0, 0), (0, 1), (.15, 1), (.15, 0))], wood.picture, wood.tint)

    def panel_hole(self, outer, hole, paint, z=0.0):
        """An upright rectangle with an opening."""
        l, b, r, t = outer
        self.flat([(l, b), (r, b), (r, t), (l, t)], paint, (0, 0, z), holes=[hole])

    def panel_flat(self, low, high, y, paint):
        """It lies on the ground: x and z of two corners."""
        (l, k), (r, f) = low, high
        self.flat([(l, -f), (r, -f), (r, -k), (l, -k)], paint, (0, y, 0), (1, 0, 0), (0, 0, -1))

    def ring(self, r0, r1, y, paint, sides=12):
        for k in range(sides):
            a, b = 2 * math.pi * k / sides, 2 * math.pi * (k + 1) / sides
            p = [(math.sin(q) * r, y, math.cos(q) * r) for q, r in ((a, r1), (b, r1), (b, r0), (a, r0))]
            self.face(p, [paint.at(*c) for c in ((0, 0), (.3, 0), (.3, .15), (0, .15))], paint.picture, paint.tint)

    def sheaf(self, x, y, z, r=.3, high=1.3):
        with self.at(x, y, z, turn=self.rnd(0, 360), lean=self.rnd(-5, 5)):
            s = paint.GRAIN
            self.round([(r, 0), (r * .45, high * .5), (r * .5, high * .62), (r * 1.15, high)], s.of(fine=70), 7, repeat=2)
            self.round([(r * .52, high * .5), (r * .52, high * .6)], paint.ROPE.of(bottom=paint.ROPE.top + 8), 7)
            self.round([(r * 1.15, high), (0, high * .92)], s.dyed(.8, .75, .6), 7, repeat=2)

    # Roofs

    def roof(self, l, r, half, eaves, ridge, paint=paint.STRAW, fringe=paint.FRINGE, thick=0.24, over=0.45, rise=0.35, belly=0.12,
             flare=0.12, z=0.0, under=paint.DARK_ALONG, cap=True, back=None):
        """Along x from `l` to `r`, over walls `half` from its middle: the ridge climbs to both ends by `rise`, as a ship does.
        `back`: how far the back slope reaches, if not as far as the front one."""
        l, r = l - over, r + over
        long = r - l
        columns = max(4, 2 * round(long / paint.wide))
        xs = np.linspace(l, r, columns + 1)
        lift = rise * (2 * (xs - l) / long - 1) ** 2
        steep = (ridge - eaves) / half
        sides = [(1, half + over * .8)] + [(-1, (back or half) + over * .8)]
        for sign, reach in sides:
            low = ridge - steep * reach
            if back and sign < 0:
                low = ridge - steep * (back + over * .8)
            slope = math.hypot(reach, ridge - low)
            # From the eaves up: the bands of straw stay as high as they are
            rows, at = [], 0.0
            pieces = max(1, round(slope / paint.high * 2))
            ts = np.linspace(0, 1, pieces + 1)
            def profile(t):
                """0 at the eaves, 1 at the ridge: how far out and how high."""
                y = low + (ridge - low) * t + belly * math.sin(math.pi * min(1, t * 1.02)) + flare * (1 - t) ** 4
                return reach * (1 - t), y
            p = [[(x, profile(t)[1] + up * (.35 + .65 * t), z + sign * profile(t)[0]) for t in ts] for x, up in zip(xs, lift)]
            rows = [((j % 2) / 2, (j % 2 + 1) / 2) for j in range(pieces)]
            self.grid(p, paint, rows, flip=sign < 0)
            # What hangs down at the eaves, ragged
            if fringe:
                edge = [q[0] for q in p]
                hang = [[(x, y - thick * 1.05, zz + sign * .05), (x, y, zz)] for x, y, zz in edge]
                self.grid(hang, fringe, [(0, 1)], flip=sign < 0)
            else:
                edge = [q[0] for q in p]
                self.grid([[(x, y - thick, zz), (x, y, zz)] for x, y, zz in edge], paint, [(0, .12)], flip=sign < 0)
            # Below, and the ends
            inner = [[(x, y - thick, zz) for x, y, zz in q] for q in p]
            self.grid(inner, under.dyed(.7, .7, .7), flip=sign > 0)
            for end, k in ((0, -1), (-1, 1)):
                strip = [[inner[end][j], p[end][j]] for j in range(len(ts))]
                if (k > 0) == (sign > 0):
                    strip = strip[::-1]
                self.grid(strip, paint.of(fine=paint.fine * 1.6), [(.1, .1 + thick / paint.high * 1.6)], smooth=False)
        top = [(x, ridge + up, z) for x, up in zip(xs, lift)]
        if cap:
            self.ridge(top, thick * .85, paint)
        return top

    def ridge(self, top, r, paint, sides=5):
        """A roll of straw that lies on the ridge."""
        angles = np.radians(np.linspace(-118, 118, sides + 1))
        rows = [[(x, y - r * .35 + math.cos(a) * r, z + math.sin(a) * r * 1.25) for a in angles] for x, y, z in top]
        turned = paint.of(fine=paint.fine * 1.3)
        self.grid(rows, turned, [(k / sides * .9, (k + 1) / sides * .9) for k in range(sides)], flip=True)
        for q in (rows[0], rows[-1][::-1]):
            c = paint
            self.face(q[::-1], [c.at(.3 + .3 * math.sin(a), .3 + .3 * math.cos(a)) for a in angles][::-1], c.picture, tuple(.7 * t for t in c.tint))

    def riders(self, top, every=1.1, long=0.55, paint=paint.BEAM):
        """Pairs of sticks that ride on the ridge and hold the straw."""
        xs = [p[0] for p in top]
        for x in np.arange(xs[0] + .6, xs[-1] - .4, every):
            y, z = np.interp(x, xs, [p[1] for p in top]), top[0][2]
            for s in (-1, 1):
                self.beam((x + .05 * s, y + .38, z - .22 * s), (x + .05 * s, y - long * .55, z + long * s), .09, .09, paint)

    def verge(self, x, half, eaves, ridge, over=0.45, z=0.0, wide=0.24, thick=0.12, paint=paint.BEAM, head=1.0, rise=0.35, belly=.12, out=None):
        """Boards along a gable that cross above the ridge and end as heads of dragons; `head`: how large, 0 for none.
        They stand just before the straw at `x`, on the side to which `out` goes (1: to the right)."""
        out = out or (1 if x > 0 else -1)
        steep = (ridge - eaves) / half
        reach = half + over * .8
        for sign in (1, -1):
            ts = np.linspace(0, 1, 6)
            line = [(sign * reach * (1 - t), ridge - steep * reach * (1 - t) + belly * math.sin(math.pi * t) + rise * (.35 + .65 * t)) for t in ts]
            dx, dy = line[-1][0] - line[-2][0], line[-1][1] - line[-2][1]
            n = math.hypot(dx, dy)
            dx, dy = dx / n, dy / n
            width = [wide] * len(line)
            if head:
                # The neck goes on beyond the ridge and bends upwards, the snout looks outwards
                bx, by = line[-1]
                s = 1 if dx > 0 else -1
                for ax, ay, w in ((.22, .3, 1.15), (.36, .62, 1.25), (.42, .92, 1.25), (.6, 1.12, 1.6), (.92, 1.08, 1.2), (1.16, .93, .45)):
                    line.append((bx + s * ax * head, by + ay * head))
                    width.append(wide * w)
            shift = .02 + (thick * .55 if sign > 0 else 0)
            self.ribbon([(p[0] + z, p[1]) for p in line], width, x + out * shift, thick * .55, out, paint)

    def ribbon(self, line, width, x, thick, out, paint):
        """A bent board that stands upright in the plane x = `x`; `line`: z and y of its middle."""
        line = np.asarray(line, float)
        d = np.gradient(line, axis=0)
        d /= np.linalg.norm(d, axis=1, keepdims=True)
        side = np.stack([-d[:, 1], d[:, 0]], 1) * np.asarray(width)[:, None] / 2
        one, two = line + side, line - side
        far = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))])
        x0, x1 = (x, x + thick * out)
        for i in range(len(line) - 1):
            u0, u1 = far[i] / paint.wide % 1, 0
            u1 = u0 + (far[i + 1] - far[i]) / paint.wide
            if u1 > 1:
                u0, u1 = 0, u1 - u0
            uv = [paint.at(u0, 0), paint.at(u1, 0), paint.at(u1, 1), paint.at(u0, 1)]
            quad = [two[i], two[i + 1], one[i + 1], one[i]]
            front = [(x1, q[1], q[0]) for q in quad]
            back = [(x0, q[1], q[0]) for q in quad]
            # Which way round shows to the front
            n = np.cross(np.subtract(front[1], front[0]), np.subtract(front[2], front[0]))
            if n[0] * out < 0:
                front, fuv = front[::-1], uv[::-1]
            else:
                back, fuv = back[::-1], uv
            self.face(front, fuv, paint.picture, paint.tint)
            self.face(back, uv if len(fuv) and fuv is not uv else uv[::-1], paint.picture, paint.tint)
            for a, b, s in ((one[i], one[i + 1], 1), (two[i], two[i + 1], -1)):
                strip = [(x0, a[1], a[0]), (x0, b[1], b[0]), (x1, b[1], b[0]), (x1, a[1], a[0])]
                n = np.cross(np.subtract(strip[1], strip[0]), np.subtract(strip[2], strip[0]))
                away = np.array([0, side[i][1] * s, side[i][0] * s])
                suv = [paint.at(u0, .3), paint.at(u1, .3), paint.at(u1, .55), paint.at(u0, .55)]
                if np.dot(n, away) < 0:
                    strip, suv = strip[::-1], suv[::-1]
                self.face(strip, suv, paint.picture, tuple(.8 * t for t in paint.tint))

    def hip(self, w, d, eaves, ridge, half=0.0, paint=paint.STRAW, fringe=paint.FRINGE, over=0.45, thick=0.24, knee=.45, bend=.16, roll=.1, under=paint.DARK_ALONG):
        """A roof that rises from all four sides, to a point or a ridge `half` long to each side; steeper above its knee."""
        ow, od, low = w + over, d + over, eaves - over * .55
        levels = [(ow, od, low), (half + (ow - half) * (1 - knee), od * (1 - knee), low + (ridge - low) * (knee - bend * .6)), (half, 0, ridge)]
        for (w0, d0, y0), (w1, d1, y1) in zip(levels, levels[1:]):
            for right, out, a0, a1, o0, o1 in (((1, 0, 0), (0, 0, 1), w0, w1, d0, d1), ((-1, 0, 0), (0, 0, -1), w0, w1, d0, d1),
                                               ((0, 0, 1), (-1, 0, 0), d0, d1, w0, w1), ((0, 0, -1), (1, 0, 0), d0, d1, w0, w1)):
                right, out = np.array(right, float), np.array(out, float)
                up = np.array([0, y1 - y0, 0]) + out * (o1 - o0)
                long = np.linalg.norm(up)
                points = [(-a0, 0), (a0, 0)] + ([(a1, long), (-a1, long)] if a1 > 1e-3 else [(0, long)])
                self.flat(points, paint, out * o0 + (0, y0, 0), right, up, start=(.5, 0 if y0 == low else .5))
        for right, out, a, o in (((1, 0, 0), (0, 0, 1), ow, od), ((-1, 0, 0), (0, 0, -1), ow, od), ((0, 0, 1), (-1, 0, 0), od, ow), ((0, 0, -1), (1, 0, 0), od, ow)):
            right, out = np.array(right, float), np.array(out, float)
            edge = (fringe or paint)
            self.flat([(-a, 0), (a, 0), (a, thick * 1.05), (-a, thick * 1.05)], edge.of(top=edge.bottom - thick * 1.05 * edge.fine), out * o + (0, low - thick * 1.05, 0), right)
        self.flat([(-ow, -od), (ow, -od), (ow, od), (-ow, od)], under.dyed(.55, .55, .55), (0, low - thick * .5, 0), (1, 0, 0), (0, 0, 1), solid=False)
        if roll:
            for sx in (-1, 1):
                for sz in (-1, 1):
                    line = [np.array([sx * a, y, sz * b]) for a, b, y in levels]
                    for a, b in zip(line, line[1:]):
                        self.log(a, b, roll, paint, paint, 6)
            if half:
                self.log((-half - .1, ridge, 0), (half + .1, ridge, 0), roll * 1.5, paint, paint, 7)

    def crenels(self, a, b, y, high=.55, deep=.35, every=.95, paint=paint.STONES, share=.58):
        """Teeth on a wall from `a` to `b`."""
        a, b = np.array(a, float), np.array(b, float)
        long = np.linalg.norm(b - a)
        n = max(2, round(long / every))
        with self.on(a, b):
            for k in range(n):
                x = (k + .5) * long / n
                self.box((x - long / n * share / 2, y - .02, -deep), (x + long / n * share / 2, y + high, 0), paint)

    def tower(self, x, z, r, high, paint=paint.STONES, sides=12, teeth=8, foot=1.12, low=-.4, floor=None, lip=.14):
        """Round, of stone, with teeth."""
        with self.at(x, 0, z):
            self.round([(r * foot, low), (r * 1.02, .8), (r, high * .5), (r, high - .35), (r + lip, high - .15), (r + lip, high + .25)], paint, sides)
            self.disc(r + lip, high - .02, floor or globals()["paint"].FLAGS.dyed(.7, .7, .7), sides)
            for k in range(sides):
                a, b = 2 * math.pi * k / sides, 2 * math.pi * (k + 1) / sides
                q, s = r + lip, r + lip - .28
                p = [(math.sin(b) * s, high, math.cos(b) * s), (math.sin(a) * s, high, math.cos(a) * s), (math.sin(a) * s, high + .25, math.cos(a) * s), (math.sin(b) * s, high + .25, math.cos(b) * s)]
                self.face(p, [paint.at(*c) for c in ((0, 0), (.4, 0), (.4, .06), (0, .06))], paint.picture, paint.tint)
                t = [(math.sin(a) * q, high + .25, math.cos(a) * q), (math.sin(b) * q, high + .25, math.cos(b) * q), p[3], p[2]]
                self.face(t, [paint.at(*c) for c in ((0, 0), (.4, 0), (.4, .06), (0, .06))], paint.picture, paint.tint)
            for k in range(teeth):
                with self.at(turn=360 * (k + .5) / teeth):
                    wide = math.pi * r / teeth * .55
                    self.box((-wide, high + .2, r + lip - .3), (wide, high + .72, r + lip + .01), paint)

    def wheel(self, x, y, z, r=.55, turn=0.0, lean=0.0, wood=paint.BEAM, spokes=6):
        """Stands upright, looks to the front."""
        with self.at(x, y, z, turn=turn, lean=90 + lean):
            self.round([(r, -.05), (r, .05)], wood, 12, repeat=3)
            self.round([(r * .8, .05), (r * .8, -.05)], wood, 12, repeat=3)
            for s in (1, -1):
                for k in range(12):
                    a, b = 2 * math.pi * k / 12 * s, 2 * math.pi * (k + 1) / 12 * s
                    p = [(math.sin(q) * w, .05 * s, math.cos(q) * w) for q, w in ((a, r * .8), (a, r), (b, r), (b, r * .8))]
                    self.face(p, [wood.at(*c) for c in ((0, 0), (0, 1), (.2, 1), (.2, 0))], wood.picture, wood.tint)
            for k in range(spokes // 2):
                a = math.pi * k / (spokes // 2)
                self.beam((math.sin(a) * r * .85, 0, math.cos(a) * r * .85), (-math.sin(a) * r * .85, 0, -math.cos(a) * r * .85), .07, .07, wood, closed=False)
            self.round([(r * .17, -.1), (r * .17, .1)], wood, 7)
            self.disc(r * .17, .1, globals()["paint"].LOG_END, 7)

    def ball(self, x, y, z, r, paint, sides=8, rings=4, high=1.0):
        with self.at(x, y, z):
            a = np.linspace(-math.pi / 2, math.pi / 2, rings + 1)
            self.round([(max(math.cos(k) * r, 0), math.sin(k) * r * high) for k in a], paint, sides, repeat=1)

    def warrior(self, x, y, z, size=1.0, turn=0.0, metal=(1, 1, 1)):
        """A figure of metal on a pillar: helmet with horns, shield, the sword up in the air."""
        m = paint.LIME.dyed(*metal)
        dark = m.dyed(.75, .75, .75)
        with self.at(x, y, z, turn=turn, size=size):
            self.round([(.62, -.6), (.62, .1), (.45, .2), (.4, .75), (.55, .88), (.55, 1.0)], m, 10, repeat=1)
            self.disc(.55, 1.0, m, 10)
            with self.at(y=1.0):
                for s in (-1, 1):
                    self.round_at((s * .16, 0, .03 * s), [(.15, 0), (.13, .12), (.09, .2), (.14, .5), (.17, .85)], m, 6)
                self.round([(.34, .72), (.27, 1.0), (.36, 1.4), (.34, 1.6), (.12, 1.68)], m, 8, repeat=1)
                self.round([(.3, 1.02), (.3, .98)], dark, 8, repeat=1)
                self.ball(0, 1.86, .02, .2, m)
                self.round([(.235, 1.88), (.2, 2.02), (0, 2.16)], dark, 8, repeat=1)
                for s in (-1, 1):
                    self.beam((s * .2, 1.98, 0), (s * .36, 2.12, 0), .08, .08, m)
                    self.beam((s * .36, 2.1, 0), (s * .38, 2.32, 0), .05, .05, m)
                # Its right arm holds the sword up
                self.log((-.32, 1.5, 0), (-.62, 1.75, .1), .1, m, m, 6, .85)
                self.log((-.62, 1.75, .1), (-.6, 2.2, .14), .085, m, m, 6, .8)
                self.beam((-.6, 2.24, .14), (-.62, 3.35, .18), .11, .04, m)
                self.beam((-.78, 2.33, .15), (-.44, 2.33, .15), .07, .07, dark)
                self.log((.32, 1.5, 0), (.46, 1.12, .16), .1, m, m, 6, .85)
                with self.at(.5, 1.08, .3, turn=20, lean=84):
                    self.round([(.38, 0), (.36, .05), (.1, .11), (.08, .17), (0, .18)], m, 10, repeat=1)
                    self.disc(.38, 0, dark, 10, down=True)

    def round_at(self, at, rings, paint, sides):
        with self.at(*at):
            self.round(rings, paint, sides, repeat=1)

    def net(self, a, b, c, d, holes=.32, paint=paint.ROPE):
        """Strings between four corners, seen from both sides."""
        a, b, c, d = (np.asarray(q, float) for q in (a, b, c, d))
        n, m = max(2, round(np.linalg.norm(b - a) / holes)), max(2, round(np.linalg.norm(d - a) / holes))
        for k in range(n + m):
            for flip in (False, True):
                at = lambda u, v: a + (b - a) * (1 - u if flip else u) + (d - a) * v + (a - b + c - d) * (1 - u if flip else u) * v
                u0, v0 = (k / n, 0) if k <= n else (1, (k - n) / m)
                u1, v1 = (0, k / m) if k <= m else ((k - m) / n, 1)
                if abs(u0 - u1) > 1e-6:
                    self.string(at(u0, v0), at(u1, v1), .035, paint)

    def string(self, p, q, wide, paint):
        p, q = np.asarray(p, float), np.asarray(q, float)
        side = unit(np.cross(q - p, (.3, .5, .8))) * wide / 2
        uv = [paint.at(0, .2), paint.at(1, .2), paint.at(1, .8), paint.at(0, .8)]
        up = np.tile((0, .7, .7), (4, 1))
        self.face([p - side, q - side, q + side, p + side], uv, paint.picture, paint.tint, up)
        self.face([p + side, q + side, q - side, p - side], uv, paint.picture, paint.tint, up)

    # Things

    def barrel(self, x, z, r=0.42, high=1.0, y=0.0, lying=None, wood=paint.UP.of(fine=90), open=None):
        """`lying`: turned about by so much, on its side."""
        with self.at(x, y + (r if lying is not None else 0), z, turn=lying or 0, lean=90 if lying is not None else 0):
            o = -high / 2 if lying is not None else 0
            self.round([(r * .82, o), (r, o + high * .3), (r, o + high * .7), (r * .82, o + high)], wood, 9, repeat=2)
            self.disc(r * .8, o + high * (.9 if open else .97), open or paint.PLANK_ENDS.dyed(.75, .7, .65), 9)
            if lying is not None:
                self.disc(r * .8, o + high * .03, paint.PLANK_ENDS.dyed(.75, .7, .65), 9, down=True)
            for h in (.16, .84):
                q = r * (.82 + .18 * math.sin(math.pi * h) ** .7) * 1.035
                self.round([(q, o + high * (h - .05)), (q, o + high * (h + .05))], paint.IRON, 9, repeat=2)

    def stone(self, x, y, z, size, paint=paint.BOULDERS, flat=0.75, seed=None, edges=0):
        """A boulder; `size`: half of its width, height and depth or one number."""
        size = np.broadcast_to(size, 3).astype(float) * (1, flat if np.isscalar(size) else 1, 1)
        rings, sides = 4, 7
        at = {}
        dice = np.random.default_rng(seed if seed is not None else int(self.dice.integers(1 << 30)))
        for i in range(rings + 1):
            for k in range(sides):
                a, b = math.pi * i / rings, 2 * math.pi * (k + i * .5) / sides
                f = dice.uniform(.82, 1.12)
                d = np.array([math.sin(a) * math.sin(b), math.cos(a), math.sin(a) * math.cos(b)])
                at[i, k] = np.array([x, y, z]) + d * size * (f if 0 < i < rings else 1)
        for i in range(rings):
            for k in range(sides):
                n = (k + 1) % sides
                for tri in (((i, k), (i + 1, k), (i + 1, n)), ((i, k), (i + 1, n), (i, n))):
                    q = [at[a, 0 if a in (0, rings) else b] for a, b in tri]
                    if np.linalg.norm(np.cross(q[1] - q[0], q[2] - q[0])) < 1e-7:
                        continue
                    self.shade(q, paint, np.array([x, y, z]))
        return at

    def shade(self, q, paint, middle, bend=.6):
        """A triangle painted from the side to which it looks most."""
        q = np.asarray(q)
        n = unit(np.cross(q[1] - q[0], q[2] - q[0]))
        k = int(np.argmax(np.abs(n)))
        a, b = [(2, 1), (0, 2), (0, 1)][k]
        uv = []
        base = q.min(0)
        for p in q:
            # (from one place for all of a stone, so that its sides go on into each other)
            fx, fy = (p[a] - middle[a]) / paint.wide + .5, (p[b] - middle[b]) / paint.high + .5
            uv.append((fx, fy))
        uv = np.asarray(uv)
        uv -= np.floor(uv.min(0))
        over = uv.max(0) - 1
        uv -= np.maximum(over, 0)
        uv = [paint.at(*np.clip(c, 0, 1)) for c in uv]
        normals = [unit((1 - bend) * n + bend * unit(p - middle)) for p in q]
        self.face(q, uv, paint.picture, paint.tint, normals)

    def shield(self, x, y, r=0.42, z=0.04, colours=((.75, .16, .1), (.95, .85, .6)), parts=8):
        """Round, on the wall one works on, painted in turn."""
        with self.at(x, y, z, turn=0, lean=0):
            wood = paint.UP.of(fine=(paint.UP.bottom - paint.UP.top) / (2 * r))
            for k in range(parts):
                a, b = 2 * math.pi * k / parts, 2 * math.pi * (k + 1) / parts
                p = [(0, 0, .12), (math.cos(a) * r, math.sin(a) * r, .03), (math.cos(b) * r, math.sin(b) * r, .03)]
                uv = [wood.at(.5 + q[0] / r / 2.05, .5 + q[1] / r / 4.1) for q in p]
                self.face(p, uv, wood.picture, colours[k % len(colours)], [(0, 0, 1)] * 3)
                rim = [(q[0] * 1.08, q[1] * 1.08, z_) for q, z_ in ((p[1], 0), (p[2], 0))]
                self.face([p[1], rim[0], rim[1], p[2]], [paint.IRON.at(.1, .1), paint.IRON.at(.1, .4), paint.IRON.at(.9, .4), paint.IRON.at(.9, .1)], paint.IRON.picture)
            for k in range(6):
                a, b = 2 * math.pi * k / 6, 2 * math.pi * (k + 1) / 6
                q = r * .27
                p = [(0, 0, .24), (math.cos(a) * q, math.sin(a) * q, .11), (math.cos(b) * q, math.sin(b) * q, .11)]
                self.face(p, [paint.IRON.at(.5, .5), paint.IRON.at(.2, .2), paint.IRON.at(.8, .2)], paint.IRON.picture, (1, 1, 1),
                          [unit((v[0] * 2, v[1] * 2, .1)) for v in p])

    def pile(self, x, z, long=1.6, r=0.16, rows=3, wide=4, turn=0.0, y=0.0, paint=paint.BARK, posts=True):
        """Logs that lie on each other, along x."""
        with self.at(x, y, z, turn=turn):
            for j in range(rows):
                for k in range(wide - j):
                    c = (k - (wide - j - 1) / 2) * r * 2.02
                    s = self.rnd(-.08, .08)
                    self.log((-long / 2 + s, r + j * r * 1.72, c), (long / 2 + s, r + j * r * 1.72, c), r * self.rnd(.92, 1.0), paint, sides=6)

    def fence(self, points, high=0.95, every=1.3, rails=2, paint=paint.BEAM):
        """Posts along a line on the ground, rails between them."""
        for (a, b) in zip(points, points[1:]):
            a, b = np.asarray(a, float), np.asarray(b, float)
            n = max(1, round(np.linalg.norm(b - a) / every))
            for k in range(n + 1):
                q = a + (b - a) * k / n
                if k < n or b is points[-1] or True:
                    self.beam((q[0], -.1, q[1]), (q[0] + self.rnd(-.03, .03), high * self.rnd(.95, 1.1), q[1]), .15, .15, paint)
            for j in range(rails):
                y = high * (.38 + .42 * j)
                self.beam((a[0], y + self.rnd(-.03, .03), a[1]), (b[0], y + self.rnd(-.03, .03), b[1]), .08, .13, paint)

    def steps(self, l, r, z, n=3, high=0.2, deep=0.3, paint=paint.ALONG):
        """Down to the front from `z`."""
        for k in range(n):
            self.box((l, -.1, z), (r, high * (n - k), z + deep * (k + 1)), paint)

    def sack(self, x, z, r=0.4, high=0.75, y=0.0, paint=paint.SACK):
        with self.at(x, y, z, turn=self.rnd(0, 360), lean=self.rnd(-6, 6)):
            self.round([(r * .75, 0), (r, high * .25), (r * .9, high * .6), (r * .4, high * .85), (r * .25, high * .9), (r * .42, high * 1.05)], paint, 8, repeat=3)
            self.disc(r * .42, high * 1.04, paint.dyed(.5, .45, .4))
