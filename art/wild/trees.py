# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Grows the trees for `wild.rs`: a skeleton of branches, on it cards with whole twigs, which are painted here leaf by
leaf: large ones in strong colours, as in a picture book. Each file has variants of one species, each of them for three
distances, and is as large as beside a person of 1.9.
PYTHONDONTWRITEBYTECODE=1 blender -b --factory-startup --python trees.py -- FOLDER [names…]"""
import os
import sys
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from glb import File, Shape, half, load, png  # noqa: E402

args = sys.argv[sys.argv.index("--") + 1:]
assets, wanted = args[0], args[1:]
CELL = 512
UP = np.array([0.0, 1.0, 0.0])


def unit(v):
    v = np.asarray(v, float)
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


def mix(a, b, t):
    return a + (b - a) * t


# ---- Twigs ----------------------------------------------------------------------------------------------------------

class Leaf:
    """A picture of a leaf (colour times opacity), with its stem below, for a few sizes."""

    def __init__(self, picture):
        picture = picture.copy()
        picture[..., :3] *= picture[..., 3:]
        self.sizes = [picture]
        while min(self.sizes[-1].shape[:2]) > 24:
            self.sizes.append(half(self.sizes[-1]))


def painted(outline, colours, veins=7, size=256, gloss=0.35):
    """A leaf from its outline: `outline(t)` is half of its width, `t` from the stem to the tip. One side lies in the light.
    `colours`: in the shade, as it is, in the light."""
    wide = max(outline(np.linspace(0, 1, 99)))
    n = max(int(size * wide * 2.1), 12)
    y, x = np.mgrid[0:size, 0:n] + 0.5
    t = 1 - y / size
    x = (x - n / 2) / size
    edge = outline(np.clip(t, 0, 1))
    alpha = np.clip((edge - np.abs(x)) * size * 0.7 + 0.5, 0, 1)
    across = np.clip(np.abs(x) / np.maximum(edge, 1e-3), 0, 1)
    light = np.where(x < 0, 0.62, 0.34) + 0.18 * (t - 0.4) - 0.3 * across ** 4
    # Between the veins it bulges a little
    lines = np.abs(((t * veins - across * 0.55 * veins * edge / wide) % 1) - 0.5) * 2
    light += 0.12 * (lines - 0.5) * (across > 0.06)
    light += gloss * np.exp(-((x / wide + 0.42) / 0.16) ** 2 - ((t - 0.6) / 0.22) ** 2)
    light = np.where(np.abs(x) < 0.011 + 0.012 * (1 - t), 0.88, light)
    light = np.clip(light, 0, 1)[..., None]
    low, middle, high = (np.array(c, float) / 255 for c in colours)
    colour = np.where(light < 0.5, mix(low, middle, light * 2), mix(middle, high, light * 2 - 1))
    return Leaf(np.concatenate([colour, alpha[..., None]], -1).astype(np.float32))


def egg(wide, belly=0.42):
    """Broadest at `belly`, pointed at the tip."""
    k = np.log(0.5) / np.log(belly)
    return lambda t: wide / 2 * np.sin(np.pi * np.clip(t, 0, 1) ** k) ** 0.8 * (1 - 0.12 * t)


class Paper:
    def __init__(self, size=CELL):
        self.rgba = np.zeros((size, size, 4), np.float32)

    def over(self, box, picture):
        (y0, y1), (x0, x1) = box
        self.rgba[y0:y1, x0:x1] = picture + self.rgba[y0:y1, x0:x1] * (1 - picture[..., 3:])

    def box(self, points, more=2):
        size = len(self.rgba)
        low, high = np.floor(points.min(0) - more).astype(int), np.ceil(points.max(0) + more).astype(int)
        low, high = np.clip(low, 0, size), np.clip(high, 0, size)
        return (low[1], high[1]), (low[0], high[0])

    def leaf(self, leaf, at, angle, long, wide=1.0, tint=(1, 1, 1), shadow=0.35):
        """`at`: where the stem begins; `angle`: 0 = to the top, clockwise; `long`: in pixels."""
        h, w = leaf.sizes[0].shape[:2]
        level = int(np.clip(np.floor(np.log2(max(h / long, 1))), 0, len(leaf.sizes) - 1))
        picture = leaf.sizes[level]
        h, w = picture.shape[:2]
        scale = long / h
        along = np.array([np.sin(angle), -np.cos(angle)])
        side = np.array([np.cos(angle), np.sin(angle)])
        broad = w * scale * wide / 2
        at = np.asarray(at, float)
        corners = np.array([at + a * along * long + b * side * broad for a in (0, 1) for b in (-1, 1)])
        box = self.box(corners, 8)
        (y0, y1), (x0, x1) = box
        if y0 >= y1 or x0 >= x1:
            return
        y, x = np.mgrid[y0:y1, x0:x1] + 0.5

        def look(dx, dy):
            px, py = x - at[0] - dx, y - at[1] - dy
            v = h - (px * along[0] + py * along[1]) / scale - 0.5
            u = (px * side[0] + py * side[1]) / (scale * wide) + w / 2 - 0.5
            inside = (u > -1) & (u < w) & (v > -1) & (v < h)
            framed = np.pad(picture, ((1, 2), (1, 2), (0, 0)))
            u, v = np.clip(u, -1, w) + 1, np.clip(v, -1, h) + 1
            iu, iv = np.floor(u).astype(int), np.floor(v).astype(int)
            fu, fv = (u - iu)[..., None], (v - iv)[..., None]
            top = mix(framed[iv, iu], framed[iv, iu + 1], fu)
            low = mix(framed[iv + 1, iu], framed[iv + 1, iu + 1], fu)
            return mix(top, low, fv) * inside[..., None]
        if shadow:
            self.rgba[y0:y1, x0:x1, :3] *= 1 - shadow * look(3.0, 6.0)[..., 3:]
        self.over(box, look(0, 0) * np.array([*tint, 1.0], np.float32))

    def line(self, a, b, thick, colour):
        a, b = np.asarray(a, float), np.asarray(b, float)
        box = self.box(np.array([a, b]), thick + 2)
        (y0, y1), (x0, x1) = box
        if y0 >= y1 or x0 >= x1:
            return
        y, x = np.mgrid[y0:y1, x0:x1] + 0.5
        t = np.clip(((x - a[0]) * (b - a)[0] + (y - a[1]) * (b - a)[1]) / max((b - a) @ (b - a), 1e-9), 0, 1)
        far = np.hypot(x - a[0] - t * (b - a)[0], y - a[1] - t * (b - a)[1])
        cover = np.clip(thick / 2 + 0.5 - far, 0, 1)[..., None]
        light = 1.15 - 0.5 * np.clip((x - a[0] - t * (b - a)[0]) / thick + 0.5, 0, 1)[..., None]
        self.over(box, np.concatenate([cover * light * np.array(colour), cover], -1).astype(np.float32))

    def done(self):
        """Colours also where there is nothing: smaller sizes mix them in."""
        levels = [self.rgba]
        while len(levels[-1]) > 1:
            levels.append(half(levels[-1]))
        filled = levels[-1][..., :3] / np.maximum(levels[-1][..., 3:], 1e-4)
        for level in levels[-2::-1]:
            larger = filled.repeat(2, 0).repeat(2, 1)
            a = level[..., 3:]
            filled = np.where(a > 1e-3, level[..., :3] / np.maximum(a, 1e-3), larger)
            filled = mix(larger, filled, np.clip(a * 4, 0, 1))
        return np.concatenate([filled, self.rgba[..., 3:]], -1)


def twig(r, kinds, long, count, bark=(0.30, 0.23, 0.16), spread=(0.5, 1.1), wide=1.0, blossom=0.0, full=1.0):
    """A twig that grows from the middle of the lower edge, with leaves of the length `long`."""
    paper = Paper()
    n = CELL
    todo = []

    def arm(at, angle, length, thick, leaves):
        steps = 7
        points = [np.array(at, float)]
        for i in range(steps):
            angle += r.normal(0, 0.07)
            points.append(points[-1] + length / steps * np.array([np.sin(angle), -np.cos(angle)]))
        for i, (a, b) in enumerate(zip(points, points[1:])):
            paper.line(a, b, thick * (1 - 0.6 * i / steps), bark)
        for i in range(leaves):
            t = (i + 0.6 + r.uniform(-0.2, 0.2)) / leaves
            at = t * steps
            k = min(int(at), steps - 1)
            p = mix(points[k], points[k + 1], at - k)
            turn = r.uniform(*spread) * (1 - 0.35 * t) * (1 if i % 2 else -1)
            todo.append((t, p, angle + turn + r.normal(0, 0.15)))
        todo.append((1.2, points[-1], angle + r.normal(0, 0.2)))
        return points, angle

    main, angle = arm((n / 2, n - 4), r.normal(0, 0.05), n * 0.74, 9, count)
    for i in range(6):
        k = 1 + i * 5 // 6
        length = n * (0.36 - 0.035 * i) * r.uniform(0.85, 1.1)
        arm(main[k], angle + (1 if i % 2 else -1) * r.uniform(0.55, 0.95), length, 5, int(count * 0.62))
    order = r.permutation(len(todo))
    for i in order:
        t, p, angle = todo[i]
        if r.random() > full:
            continue
        light = r.uniform(0.72, 1.08)
        tint = light * np.array([r.uniform(0.92, 1.08), 1.0, r.uniform(0.85, 1.05)])
        size = long * r.uniform(0.75, 1.15) * (1.0 if t < 1 else 0.85)
        paper.leaf(kinds[r.integers(len(kinds))], p, angle, size, wide * r.uniform(0.7, 1.05), tint)
    for i in range(int(blossom)):
        t, p, angle = todo[r.integers(len(todo))]
        flower(paper, r, p + r.normal(0, 14, 2))
    return paper.done()


def flower(paper, r, at):
    size = r.uniform(8, 13)
    turn, light = r.uniform(0, 6.3), r.uniform(0.85, 1.0)
    for i in range(5):
        a = turn + i * 2 * np.pi / 5
        b = np.asarray(at) + size * 0.55 * np.array([np.sin(a), -np.cos(a)])
        paper.line(b, b + 0.1, size, light * np.array([1.0, 0.86, 0.90]))
    paper.line(at, np.asarray(at) + 0.1, size * 0.4, (0.85, 0.6, 0.45))


def bough(r, kinds, full=1.0, width=1.0):
    """Of a conifer: small boughs to both sides of a stick."""
    paper = Paper()
    n = CELL
    paper.line((n / 2, n - 2), (n / 2, n * 0.2), 7, (0.27, 0.2, 0.14))
    count = 11
    for i in range(count):
        t = i / (count - 1)
        for side in (-1, 1):
            at = (n / 2, n * (0.93 - 0.72 * t))
            long = n * mix(0.46, 0.2, t ** 1.4) * width * r.uniform(0.85, 1.1)
            angle = side * mix(1.05, 0.55, t) + r.normal(0, 0.07)
            light = r.uniform(0.75, 1.1)
            if r.random() <= full:
                paper.leaf(kinds[r.integers(len(kinds))], at, angle, long, r.uniform(0.75, 1.0), (light,) * 3, 0.3)
    paper.leaf(kinds[1], (n / 2, n * 0.42), r.normal(0, 0.05), n * 0.41, 0.9)
    return paper.done()


def frond(r, kinds, old=0.0):
    """A leaf of a palm: long thin ones to both sides of a stick."""
    paper = Paper()
    n = CELL
    count = 52
    for i in range(count):
        t = (i + 0.5) / count
        for side in (-1, 1):
            if r.random() < 0.04:
                continue
            long = n * 0.5 * np.sin(np.pi * mix(0.16, 0.93, t)) ** 0.7 * r.uniform(0.88, 1.05)
            angle = side * mix(1.25, 0.35, t ** 1.3) + r.normal(0, 0.05)
            light = r.uniform(0.7, 1.08)
            tint = light * mix(np.array([0.95, 1.0, 0.9]), np.array([1.5, 1.0, 0.7]), old)
            at = (n / 2, n * mix(0.97, 0.06, t))
            paper.leaf(kinds[r.integers(len(kinds))], at, angle, long, 0.024 * n / long, tint, 0.3)
    paper.line((n / 2, n - 2), (n / 2, n * 0.08), 6, (0.62, 0.62, 0.30))
    return paper.done()


def sheet(cells):
    """Four pictures as one."""
    return np.concatenate([np.concatenate(cells[:2], 1), np.concatenate(cells[2:], 1)], 0)


# ---- Wood -----------------------------------------------------------------------------------------------------------

class Plant:
    """What grows: sticks (points, radii, rank) and cards (place, direction, side, length, width, …)."""

    def __init__(self, r, high):
        self.r, self.high = r, high
        self.sticks, self.cards = [], []
        self.cells = 4      # pictures of twigs
        self.bark = Shape()

    def sway(self, places):
        return 0.11 * np.clip(places[:, 1] / self.high, 0, 1.2) ** 1.6 * self.high / 10

    def tube(self, shape, points, radii, sides, colour, wide=1.3):
        points, radii = np.asarray(points, float), np.asarray(radii, float)
        along = unit(np.gradient(points, axis=0))
        side = unit(np.cross(along[0], [0.31, 0.2, 0.93]))
        rings, normals, uv = [], [], []
        turns = max(1, round(2 * np.pi * radii[0] / wide))
        length = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(points, axis=0), axis=1))])
        angles = np.arange(sides + 1) / sides * 2 * np.pi
        for p, d, radius, v in zip(points, along, radii, length):
            side = unit(side - d * (side @ d))
            other = np.cross(d, side)
            out = np.cos(angles)[:, None] * side + np.sin(angles)[:, None] * other
            rings.append(p + radius * out)
            normals.append(out)
            uv.append(np.stack([angles / (2 * np.pi) * turns, np.full(sides + 1, -v / wide)], 1))
        places = np.concatenate(rings)
        i = (np.arange(len(points) - 1)[:, None] * (sides + 1) + np.arange(sides)).reshape(-1)
        n = sides + 1
        triangles = np.concatenate([np.stack([i, i + 1, i + n], 1), np.stack([i + 1, i + n + 1, i + n], 1)])
        triangles = triangles[:, [0, 2, 1]] if self.turned(points, places, triangles, sides) else triangles
        uv2 = np.stack([self.sway(places), np.zeros(len(places))], 1)
        shape.add(places, np.concatenate(normals), np.concatenate(uv), uv2, colour, triangles)

    def stem(self, shape, points, radii, sides, colour, roots, wide=1.6):
        """A trunk whose roots begin high up: ribs that go out to all sides at the ground."""
        points, radii = np.asarray(points, float), np.asarray(radii, float)
        angles = np.arange(sides + 1) / sides * 2 * np.pi
        ribs = np.zeros((len(points), sides + 1))
        for at, much, narrow, twist in roots:
            turn = at + twist * points[:, 1:2]
            near = np.exp((np.cos(angles[None] - turn) - 1) * narrow)
            y = np.clip(points[:, 1:2], -0.2, 99)
            ribs += near * much * (np.exp(-y / 0.26) * 1.0 + 0.3 * np.exp(-y / 1.4) + 0.07)
        reach = radii[:, None] * (0.78 + ribs)
        out = np.stack([np.cos(angles), np.zeros(sides + 1), np.sin(angles)], 1)
        places = points[:, None] + reach[..., None] * out
        along = np.gradient(places, axis=0)
        ring = np.roll(places[:, :-1], -1, 1) - np.roll(places[:, :-1], 1, 1)
        ring = np.concatenate([ring, ring[:, :1]], 1)
        normals = unit(np.cross(along, ring))
        normals *= np.where((normals * out).sum(-1, keepdims=True) < -0.3, -1, 1)
        deep = np.clip(0.62 + 1.1 * ribs / np.maximum(ribs.max(1, keepdims=True), 0.05), 0.5, 1.15)
        deep *= mix(0.72, 1.0, np.clip(points[:, 1:2] / 0.6, 0, 1))
        length = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(points, axis=0), axis=1))])
        turns = max(1, round(2 * np.pi * radii[len(radii) // 2] / wide))
        uv = np.stack(np.broadcast_arrays(angles[None] / (2 * np.pi) * turns, -length[:, None] / wide), -1)
        n = sides + 1
        i = (np.arange(len(points) - 1)[:, None] * n + np.arange(sides)).reshape(-1)
        triangles = np.concatenate([np.stack([i, i + n, i + 1], 1), np.stack([i + 1, i + n, i + n + 1], 1)])
        places = places.reshape(-1, 3)
        a, b, c = places[triangles[sides * 3]]
        if np.cross(b - a, c - a) @ (a - points[3]) < 0:
            triangles = triangles[:, ::-1]
        light = np.repeat(deep.reshape(-1, 1), 3, 1) * np.asarray(colour)[:3]
        light = np.concatenate([light, np.ones((len(light), 1))], 1)
        uv2 = np.stack([self.sway(places), np.zeros(len(places))], 1)
        shape.add(places, normals.reshape(-1, 3), uv.reshape(-1, 2), uv2, light, triangles)

    def rooted(self, much=1.0, count=6, narrow=8.0):
        """Gives the trunk its roots."""
        r = self.r
        first = r.uniform(0, 6.3)
        self.roots = [(first + (i + r.uniform(-0.25, 0.25)) * 6.283 / count, much * r.uniform(0.6, 1.25), narrow * r.uniform(0.8, 1.4),
                       r.normal(0, 0.16)) for i in range(count)]
        points, radii, _ = self.sticks[0]
        ys = np.array([-0.35, 0, 0.12, 0.28, 0.5, 0.8, 1.2, 1.8, 2.6, *np.linspace(3.4, points[-1, 1], 5)])
        if points[-1, 1] < 4:
            ys = np.concatenate([ys[:7], np.linspace(1.2, points[-1, 1], 5)[1:]])
        fine = np.stack([np.interp(ys, points[:, 1], points[:, k]) for k in range(3)], 1)
        fine[:, 1] = ys
        plain = radii[-1] + (radii.max() / 1.75 - radii[-1]) * (1 - np.clip(ys / points[-1, 1], 0, 1)) ** 0.8
        self.sticks[0] = (fine, plain, 0)
        return self

    @staticmethod
    def turned(points, places, triangles, sides):
        a, b, c = places[triangles[0]]
        return np.cross(b - a, c - a) @ (a - points[0]) < 0


def curve(a, b, c, steps):
    t = np.linspace(0, 1, steps + 1)[:, None]
    return (1 - t) ** 2 * a + 2 * t * (1 - t) * b + t ** 2 * c


def turned(azimuth, rise):
    """East is 0; `rise`: 0 level, 90° up."""
    return np.array([np.cos(azimuth) * np.cos(rise), np.sin(rise), np.sin(azimuth) * np.cos(rise)])


class Crown:
    """How far the leaves reach: an egg with some dents."""

    def __init__(self, r, middle, wide, high, rough=0.16, low=1.0):
        self.middle, self.size = np.array([0, middle, 0.0]), np.array([wide, high, wide])
        self.low = low
        self.lobes = [(unit(r.normal(size=3)), r.uniform(0.5, 1.0), r.uniform(2, 4)) for _ in range(9)]
        self.rough = rough

    def reach(self, way):
        """How far it reaches from its middle, 1 = as an egg."""
        way = unit(way)
        bumps = sum(much * np.cos(np.arccos(np.clip(way @ to, -1, 1)) * often) for to, much, often in self.lobes)
        return 1 + self.rough * bumps / 2.2

    def end(self, start, way):
        """Where a branch that begins at `start` leaves it."""
        for far in np.linspace(0.2, 2.2 * self.size.max(), 60):
            p = start + way * far
            if self.deep(p) >= 1:
                return far
        return far

    def deep(self, p):
        """0 in its middle, 1 at its surface."""
        q = (np.asarray(p) - self.middle) / self.size
        if q[1] < 0:
            q = q / np.array([1, self.low, 1])
        far = np.linalg.norm(q)
        return far / self.reach(q) if far > 1e-6 else 0.0


def broadleaf(r, high, clear, crown, mains, card, thick, rise=(0.35, 1.0), bend=0.25, lean=0.3, subs=7, each=7,
              droop=0.0, bark=(1, 1, 1, 1)):
    """A tree with a trunk, branches at it, smaller ones at those, and twigs at the smaller ones."""
    p = Plant(r, high)
    top = crown.middle[1] + crown.size[1] * 0.72
    steps = 9
    ys = np.linspace(0, top, steps + 1)
    drift = np.cumsum(r.normal(0, lean * 0.09, (steps + 1, 2)), 0)
    drift -= drift[0]
    trunk = np.stack([drift[:, 0], ys, drift[:, 1]], 1)
    radii = thick * (1 - 0.8 * (ys / top) ** 1.1)
    trunk[0, 1] = -0.7
    roots = np.concatenate([[trunk[0]], [[0, 0.12, 0]], [[0, 0.7, 0]], trunk[1:]])
    radii = np.concatenate([[thick * 1.75], [thick * 1.45], [thick * 1.08], radii[1:]])
    p.sticks.append((roots, radii, 0))
    on = lambda y: np.array([np.interp(y, ys, trunk[:, 0]), y, np.interp(y, ys, trunk[:, 2])])  # noqa: E731
    angle = r.uniform(0, 6.3)
    for i in range(mains):
        t = (i + 0.5) / mains
        y = mix(clear, top * 0.97, t ** 0.85)
        angle += 2.399 + r.normal(0, 0.25)
        start = on(y)
        way = turned(angle, mix(rise[0], rise[1], t) + r.normal(0, 0.1))
        far = crown.end(start, way) * r.uniform(0.82, 0.98)
        end = start + way * far
        middle = start + way * far * 0.5 + UP * (-bend * far * 0.5) + r.normal(0, 0.05 * far, 3)
        points = curve(start, middle, end, 6)
        first = min(thick * (0.62 - 0.3 * t), 0.09 + 0.055 * far)
        p.sticks.append((points, np.linspace(first, 0.035, 7), 1))
        for k in range(subs):
            s = mix(0.28, 0.97, (k + r.uniform(0.2, 0.8)) / subs)
            at = points[0] + (points - points[0])[min(int(s * 6), 5)]
            at = mix(at, points[min(int(s * 6), 5) + 1], s * 6 - min(int(s * 6), 5))
            along = unit(end - start)
            side = unit(np.cross(along, r.normal(size=3)))
            out = unit(at - crown.middle + 1e-3)
            way = unit(along * 0.55 + side * 0.9 + out * 0.5 + UP * r.uniform(-0.1, 0.35))
            far = min(crown.end(at, way), 0.55 * crown.size.min() + 0.4) * r.uniform(0.75, 1.0)
            tip = at + way * far - UP * droop * far
            small = curve(at, at + way * far * 0.55 + UP * 0.08 * far, tip, 4)
            p.sticks.append((small, np.linspace(0.05, 0.015, 5), 2))
            for c in range(each):
                q = mix(0.22, 1.0, (c + r.uniform(0.1, 0.9)) / each)
                n = min(int(q * 4), 3)
                place = mix(small[n], small[n + 1], q * 4 - n) + r.normal(0, 0.12, 3) * card
                out = unit(place - crown.middle + 1e-3)
                way = unit(unit(tip - at) * 0.5 + out * 0.7 + r.normal(0, 0.45, 3) - UP * droop)
                p.cards.append((place, way, r.normal(size=3), card * r.uniform(0.8, 1.2)))
    p.crown = crown
    p.colour = bark
    return p


def dressed(p, file, name, materials, parts=((1.0, 1.0), (0.5, 1.36), (0.14, 2.35)), soft=0.3, dark=0.42, flutter=0.05):
    """The plant for three distances: with all twigs, and with few larger ones."""
    r = p.r
    order = r.permutation(len(p.cards))
    dice = r.random((len(p.cards), 4))
    for level, (part, larger) in zip(("near", "mid", "far"), parts):
        bark, green = Shape(), Shape()
        for points, radii, rank in p.sticks:
            sides = {"near": (9, 5, 3), "mid": (6, 3, 0), "far": (4, 0, 0)}[level][rank]
            if rank == 0 and level != "far" and getattr(p, "roots", None):
                keep = range(len(points)) if level == "near" else [0, 1, 3, 5, 7, 9, 11, len(points) - 1]
                keep = np.unique(np.minimum(keep, len(points) - 1))
                p.stem(bark, points[keep], radii[keep], 30 if level == "near" else 14, np.array(p.colour, float), p.roots)
            elif sides:
                keep = slice(None) if level == "near" or rank else slice(None, None, 2 if level == "mid" else 4)
                keep = np.unique(np.concatenate([np.arange(len(points))[keep], [len(points) - 1]]))
                p.tube(bark, points[keep], radii[keep], sides, np.array(p.colour, float))
        for i in order[:int(len(order) * part + 0.5)]:
            place, way, side, size, *which = p.cards[i]
            size = size * larger
            # (large ones would stick out)
            place = place - way * size * (0.25 if level == "near" else 0.42)
            side = unit(np.cross(way, side))
            face = np.cross(side, way)
            rows = 3 if level == "near" else 2
            t = np.linspace(0, 1, rows)
            bow = np.array([0, 0.13, 0]) if rows == 3 else np.zeros(2)
            places = np.concatenate([
                [place + way * size * a + side * size * 0.5 * s + face * size * b for s in (-1, 1)]
                for a, b in zip(t, bow)])
            out = (places - p.crown.middle) / p.crown.size
            normals = unit(unit(out) + UP * 0.55 + face * soft * (1 if face @ out.mean(0) > 0 else -1))
            deep = np.array([p.crown.deep(q) for q in places])
            light = mix(dark, 1.0, np.clip(deep, 0, 1.05) ** 1.3) * mix(0.8, 1.0, np.clip(out[:, 1] * 0.5 + 0.5, 0, 1))
            shade = 0.9 + 0.2 * dice[i, 1]
            colour = np.stack([light * shade * mix(0.94, 1.06, dice[i, 2]), light * shade, light * shade * 0.97,
                               np.ones(len(places))], 1)
            cell = which[0] if which else int(dice[i, 0] * p.cells)
            corner = np.array([cell % 2, cell // 2]) * 0.5
            u = np.tile([0.012, 0.488], rows)
            if dice[i, 3] < 0.5:
                u = 0.5 - u
            uv = corner + np.stack([u, np.repeat(mix(0.496, 0.01, t), 2)], 1)
            sway = np.stack([p.sway(places), np.repeat(t, 2) * flutter * larger ** 0.5], 1)
            k = np.arange(rows - 1)[:, None] * 2
            triangles = np.concatenate([k + [0, 1, 2], k + [2, 1, 3]])
            green.add(places, normals, uv, sway, colour, triangles)
        file.mesh(f"{name}.{level}", [(materials[0], bark.done()), (materials[1], green.done())])
        print(f"  {name}.{level}: {len(bark.triangles)} + {len(green.triangles)} triangles")


def bark_picture(name, colours):
    """The relief of a free picture of bark, in three colours: grooves, wood, ridges."""
    grey = load(f"{assets}/bark/{name}.colour.png")[..., :3].mean(-1)
    grey = np.clip((grey - grey.mean()) / (grey.std() * 3.6) + 0.5, 0, 1)[..., None]
    low, middle, high = (np.array(c, float) / 255 for c in colours)
    return np.where(grey < 0.5, mix(low, middle, grey * 2), mix(middle, high, grey * 2 - 1)).astype(np.float32)


def white_bark(r):
    """Of a birch."""
    n = CELL
    y, x = np.mgrid[0:n, 0:n] / n
    picture = np.ones((n, n, 3), np.float32) * [0.93, 0.92, 0.88]
    picture *= (0.93 + 0.07 * np.sin(x * 2 * np.pi * 3 + np.sin(y * 2 * np.pi * 2)))[..., None]
    for _ in range(46):
        a, b, long, high = r.random(), r.random(), r.uniform(0.05, 0.22), r.uniform(0.006, 0.028)
        dx, dy = np.abs((x - a + 0.5) % 1 - 0.5) / long, np.abs((y - b + 0.5) % 1 - 0.5) / high
        cover = np.clip((1 - dx ** 2 - dy ** 2) * 2.5, 0, 1)[..., None]
        picture = mix(picture, np.array([0.09, 0.08, 0.08]), cover)
    return picture


def materials(file, bark, tint, green=None, leaf=(1, 1, 1), through=0.35, cut=0.42):
    """`tint`: three colours for the bark's picture, or a picture."""
    picture = bark_picture(bark, tint) if isinstance(tint, tuple) else tint
    colour = file.picture(png(picture))
    bumps = file.picture(open(f"{assets}/bark/{bark}.normal.png", "rb").read())
    found = [file.add("materials", {
        "name": "bark", "normalTexture": bumps, "extras": {"sway": 1.0},
        "pbrMetallicRoughness": {"baseColorTexture": colour, "roughnessFactor": 0.95, "metallicFactor": 0},
    })]
    if green is not None:
        file.json["extensionsUsed"] = ["KHR_materials_diffuse_transmission"]
        found.append(file.add("materials", {
            "name": "leaves", "alphaMode": "MASK", "alphaCutoff": cut, "doubleSided": True, "extras": {"sway": 1.0},
            "extensions": {"KHR_materials_diffuse_transmission": {"diffuseTransmissionFactor": through}},
            "pbrMetallicRoughness": {"baseColorFactor": [*leaf, 1], "baseColorTexture": file.picture(png(green)),
                                     "roughnessFactor": 0.72, "metallicFactor": 0},
        }))
    return found


# ---- The species ----------------------------------------------------------------------------------------------------

# Grooves, wood, ridges
ORANGE = ((44, 22, 8), (152, 98, 48), (244, 190, 118))
RED = ((50, 22, 8), (166, 92, 46), (246, 176, 112))
GREY = ((48, 36, 24), (138, 112, 80), (222, 200, 160))
DARK = ((38, 26, 14), (112, 82, 46), (190, 156, 104))
IRONWOOD = ((58, 14, 12), (150, 52, 40), (232, 130, 100))
MILKY = ((74, 66, 54), (176, 164, 140), (244, 236, 214))
LIGHT = ((104, 92, 62), (206, 190, 148), (255, 246, 214))
ROSE = ((52, 26, 24), (142, 84, 74), (214, 156, 140))

# Of a leaf: in the shade, as it is, in the light
GREEN = ((2, 40, 2), (58, 174, 16), (190, 252, 84))
YELLOW = ((8, 48, 2), (112, 190, 14), (232, 255, 100))
BLUE = ((0, 44, 18), (28, 166, 74), (140, 250, 156))
PALE = ((22, 46, 4), (148, 188, 44), (244, 252, 140))
GOLD = ((60, 46, 0), (222, 200, 40), (255, 250, 150))
COPPER = ((44, 6, 2), (188, 62, 28), (255, 168, 92))


def twig(r, kinds, long, arms=5, each=4, bark=(0.32, 0.2, 0.1), spread=(0.5, 1.15), wide=1.0, full=1.0, extra=None, hang=0.0):
    """A twig that grows from the middle of the lower edge, with a few large leaves of the length `long`."""
    paper, n, todo = Paper(), CELL, []

    def arm(at, angle, length, thick, leaves):
        points = [np.array(at, float)]
        for _ in range(6):
            angle += r.normal(0, 0.08)
            points.append(points[-1] + length / 6 * np.array([np.sin(angle), -np.cos(angle)]))
        for i, (a, b) in enumerate(zip(points, points[1:])):
            paper.line(a, b, thick * (1 - 0.1 * i), bark)
        for i in range(leaves):
            t = (i + 0.7 + r.uniform(-0.2, 0.2)) / leaves
            k = min(int(t * 6), 5)
            turn = r.uniform(*spread) * (1 - 0.3 * t) * (1 if i % 2 else -1)
            todo.append((t, mix(points[k], points[k + 1], min(t * 6 - k, 1)), angle + turn))
        todo.append((1.2, points[-1], angle + r.normal(0, 0.2)))
        return points, angle

    main, angle = arm((n / 2, n - 3), r.normal(0, 0.06), n * 0.78 - long * 0.6, 9, each)
    for i in range(arms):
        side = 1 if i % 2 else -1
        arm(main[1 + i * 5 // arms], angle + side * r.uniform(0.6, 1.05), n * r.uniform(0.2, 0.32), 6, max(each - 1, 1))
    for i in r.permutation(len(todo)):
        t, p, angle = todo[i]
        if r.random() > full:
            continue
        light = r.choice([0.16, 0.55, 1.0, 1.3]) * r.uniform(0.94, 1.06)
        size = long * r.uniform(0.75, 1.15)
        p = np.clip(p, size * 0.16, n - size * 0.16)
        paper.leaf(kinds[r.integers(len(kinds))], p, angle, size, wide * r.uniform(0.72, 1.05), (light,) * 3, 0.5)
    if extra:
        extra(paper, r, [q[1] for q in todo])
    return paper.done()


def ball(paper, at, size, colour):
    """Something round in the light from the upper left."""
    box = paper.box(np.array([np.asarray(at) - size, np.asarray(at) + size]))
    (y0, y1), (x0, x1) = box
    if y0 >= y1 or x0 >= x1:
        return
    y, x = np.mgrid[y0:y1, x0:x1] + 0.5
    dx, dy = (x - at[0]) / size, (y - at[1]) / size
    cover = np.clip((1 - np.hypot(dx, dy)) * size + 0.5, 0, 1)[..., None]
    light = np.clip(0.95 - 0.35 * (dx + dy) - 0.25 * (dx * dx + dy * dy), 0.3, 1.25)[..., None]
    paper.over(box, np.concatenate([np.clip(cover * light * np.array(colour) / 255, 0, 1), cover], -1).astype(np.float32))


def fruits(count, size, colour):
    def put(paper, r, places):
        for _ in range(count):
            at = np.clip(places[r.integers(len(places))] + r.normal(0, 30, 2), size * 2, CELL - size * 2)
            ball(paper, at, size * r.uniform(0.85, 1.15), colour)
    return put


def blossoms(count, size, colours, heart=(240, 200, 60)):
    def put(paper, r, places):
        for _ in range(count):
            at = np.clip(places[r.integers(len(places))] + r.normal(0, 40, 2), size * 2, CELL - size * 2)
            colour, turn = colours[r.integers(len(colours))], r.uniform(0, 6.3)
            for i in range(5):
                a = turn + i * 2 * np.pi / 5
                ball(paper, at + size * 0.62 * np.array([np.sin(a), -np.cos(a)]), size * 0.5, colour)
            ball(paper, at, size * 0.28, heart)
    return put


def leafy(name, seed, leaf, grow, bark, bark_tint, variants=3, through=0.5, **more):
    """`leaf`: makes one picture of a twig from (random numbers, its number)."""
    def make():
        r = np.random.default_rng(seed)
        file = File()
        tint = bark_tint(r) if callable(bark_tint) else bark_tint
        look = materials(file, bark, tint, sheet([leaf(r, i) for i in range(4)]), through=through)
        for v in range(variants):
            dressed(grow(np.random.default_rng(seed * 100 + v)), file, str(v), look, **{"soft": 0.5, "dark": 0.13, **more})
        return file
    return name, make


def round_tree(r):
    """Dense and round, with a short trunk."""
    high = r.uniform(8.2, 9.0)
    crown = Crown(r, high * 0.62, high * 0.41, high * 0.36, 0.13, 0.75)
    return broadleaf(r, high, high * 0.32, crown, 15, 1.45, 0.4, (0.05, 1.15), 0.12, 0.5, 6, 5).rooted(0.9, 6)


def gnarled(r):
    """Its trunk forks, and each part has a crown of its own."""
    high = r.uniform(9.6, 10.6)
    p = Plant(r, high)
    thick = 0.6
    fork = high * r.uniform(0.27, 0.33)
    ys = np.linspace(0, fork, 5)
    points = np.stack([0.12 * np.sin(ys * 1.3), ys, 0.1 * np.cos(ys) - 0.1], 1)
    p.sticks.append((points, thick * mix(1.75, 0.95, np.linspace(0, 1, 5)), 0))
    p.rooted(0.9, 7, 9.0)
    top, first = points[-1], r.uniform(0, 6.3)
    crowns = [(first, 0.55, 0.62, 2.0), (first + 2.2, 0.62, 0.7, 1.9), (first + 4.1, 0.95, 0.9, 1.75), (first + 5.2, 0.35, 0.38, 1.35)]
    for angle, rise, far, wide in crowns:
        end = top + turned(angle, rise) * high * 0.46 * far * r.uniform(1.0, 1.15) + UP * high * 0.12
        middle = mix(top, end, 0.5) + turned(angle, 0) * high * 0.07
        points = curve(top - UP * 0.35, middle, end, 7)
        p.sticks.append((points, np.linspace(thick * 0.66, 0.1, 8), 1))
        small = Crown(r, 0, wide, wide * 0.78, 0.22)
        small.middle = end + UP * wide * 0.25
        for k in range(15):
            at = points[r.integers(4, 8)]
            way = unit(r.normal(size=3) + UP * 0.5 + unit(end - top) * 0.3)
            far_ = small.end(at, way) * r.uniform(0.7, 0.98)
            tip = at + way * far_
            arm = curve(at, mix(at, tip, 0.5) + UP * 0.2, tip, 4)
            p.sticks.append((arm, np.linspace(0.09, 0.02, 5), 2))
            for c in range(5):
                place = arm[min(1 + c, 4)] + r.normal(0, 0.12, 3)
                out = unit(place - small.middle + 1e-3)
                p.cards.append((place, unit(out * 0.8 + way * 0.4 + r.normal(0, 0.4, 3)), r.normal(size=3), 1.45 * r.uniform(0.85, 1.15)))
    p.crown = Crown(r, high * 0.66, high * 0.5, high * 0.33, 0.0)
    p.colour = (1, 1, 1, 1)
    return p


def birch(r):
    high = r.uniform(7.4, 8.4)
    crown = Crown(r, high * 0.64, high * 0.29, high * 0.36, 0.2, 0.85)
    return broadleaf(r, high, high * 0.3, crown, 14, 1.15, 0.2, (0.4, 1.2), 0.0, 0.8, 5, 5, 0.2).rooted(0.5, 5)


def large_leaves(r):
    high = r.uniform(9.0, 10.0)
    crown = Crown(r, high * 0.61, high * 0.44, high * 0.37, 0.15, 0.7)
    return broadleaf(r, high, high * 0.3, crown, 14, 1.75, 0.46, (0.0, 1.1), 0.1, 0.7, 5, 5).rooted(0.9, 6)


def willow(r):
    high = r.uniform(10.8, 12.0)
    crown = Crown(r, high * 0.57, high * 0.42, high * 0.4, 0.22, 1.0)
    return broadleaf(r, high, high * 0.24, crown, 15, 1.7, 0.5, (0.1, 1.1), -0.1, 0.6, 6, 6, 0.3).rooted(0.9, 7)


def ironwood(r):
    """A flat broad crown on a strong trunk."""
    high = r.uniform(8.4, 9.4)
    crown = Crown(r, high * 0.72, high * 0.5, high * 0.25, 0.16, 0.6)
    return broadleaf(r, high, high * 0.46, crown, 13, 1.35, 0.42, (0.1, 0.9), 0.05, 0.5, 6, 5).rooted(1.0, 8, 9.0)


def rubber(r):
    """Tall and narrow, bare up to its middle."""
    high = r.uniform(10.0, 11.2)
    crown = Crown(r, high * 0.72, high * 0.22, high * 0.27, 0.16, 0.85)
    return broadleaf(r, high, high * 0.5, crown, 13, 1.35, 0.25, (0.5, 1.2), 0.0, 0.25, 5, 5).rooted(0.5, 5)


def balsa(r):
    """A smooth straight trunk with few large leaves."""
    high = r.uniform(8.2, 9.2)
    crown = Crown(r, high * 0.7, high * 0.33, high * 0.27, 0.2, 0.75)
    return broadleaf(r, high, high * 0.45, crown, 9, 1.9, 0.33, (0.2, 1.1), 0.05, 0.3, 4, 4).rooted(0.6, 5)


def cypress(r):
    high = r.uniform(9.5, 11.0)
    crown = Crown(r, high * 0.53, high * 0.125, high * 0.47, 0.1, 0.95)
    return broadleaf(r, high, high * 0.08, crown, 26, 1.05, 0.25, (1.1, 1.35), 0.12, 0.15, 4, 5).rooted(0.6, 5)


def blossoming(r):
    high = r.uniform(6.6, 7.6)
    crown = Crown(r, high * 0.61, high * 0.46, high * 0.36, 0.18, 0.75)
    return broadleaf(r, high, high * 0.28, crown, 11, 1.4, 0.36, (0.25, 1.1), 0.12, 0.7, 5, 5).rooted(0.9, 6)


def bush(r):
    high = r.uniform(1.5, 2.1)
    crown = Crown(r, high * 0.4, high * 0.62, high * 0.56, 0.2, 0.7)
    return broadleaf(r, high, 0.08, crown, 8, 0.8, 0.06, (0.4, 1.2), 0.0, 0.2, 4, 4)


def tufted(r):
    """A pine: bare branches, each with a ball of long needles at its end."""
    high = r.uniform(9.2, 10.2)
    p = Plant(r, high)
    ys = np.linspace(0, high * 0.8, 9)
    lean = np.cumsum(r.normal(0, 0.09, (9, 2)), 0)
    points = np.stack([lean[:, 0] - lean[0, 0], ys, lean[:, 1] - lean[0, 1]], 1)
    p.sticks.append((points, 0.42 * mix(1.75, 0.35, np.linspace(0, 1, 9)), 0))
    p.rooted(0.8, 6)
    balls, angle = [], r.uniform(0, 6.3)
    for i in range(10):
        t = (i + 0.5) / 10
        angle += 2.399 + r.normal(0, 0.3)
        y = high * mix(0.4, 0.76, t)
        start = np.array([np.interp(y, ys, points[:, 0]), y, np.interp(y, ys, points[:, 2])])
        end = start + turned(angle, mix(0.12, 0.9, t)) * high * mix(0.4, 0.2, t) * r.uniform(0.85, 1.1) + UP * 0.5
        arm = curve(start, mix(start, end, 0.55) - UP * 0.35, end, 6)
        p.sticks.append((arm, np.linspace(0.17, 0.06, 7), 1))
        balls.append((end, r.uniform(0.95, 1.25)))
        for _ in range(2):
            a = arm[r.integers(2, 5)]
            b = a + unit(r.normal(size=3) + UP * 0.5) * r.uniform(0.8, 1.3)
            p.sticks.append((curve(a, mix(a, b, 0.5) + UP * 0.1, b, 3), np.linspace(0.06, 0.03, 4), 2))
            if r.random() < 0.6:
                balls.append((b, r.uniform(0.7, 0.9)))
    balls.append((points[-1] + UP * 0.4, 1.2))
    for middle, size in balls:
        first = r.uniform(0, 6.3)
        for i in range(13):
            z = 1 - (i + 0.5) / 13 * 1.45
            a = first + i * 2.399
            way = np.array([np.cos(a) * np.sqrt(1 - z * z), z, np.sin(a) * np.sqrt(1 - z * z)])
            p.cards.append((middle, unit(way + UP * 0.15), r.normal(size=3), size * r.uniform(0.95, 1.25)))
    p.crown = Crown(r, high * 0.7, high * 0.42, high * 0.28, 0.0)
    p.colour = (1, 1, 1, 1)
    return p


def mossy(r):
    """Crowns like umbrellas, one above the other, from which strands hang."""
    high = r.uniform(9.6, 10.6)
    p = Plant(r, high)
    p.cells = 3
    ys = np.linspace(0, high * 0.9, 9)
    lean = np.cumsum(r.normal(0, 0.12, (9, 2)), 0)
    points = np.stack([lean[:, 0] - lean[0, 0], ys, lean[:, 1] - lean[0, 1]], 1)
    p.sticks.append((points, 0.52 * mix(1.75, 0.6, np.linspace(0, 1, 9)), 0))
    p.rooted(0.9, 7, 9.0)
    angle = r.uniform(0, 6.3)
    for i, (up, out, wide) in enumerate(((0.45, 0.24, 1.35), (0.58, 0.2, 1.5), (0.7, 0.17, 1.55), (0.8, 0.1, 1.3), (0.95, 0.0, 1.35))):
        angle += 2.399
        middle = np.array([np.interp(high * up, ys, points[:, 0]), high * up, np.interp(high * up, ys, points[:, 2])])
        start = middle - UP * high * 0.07
        middle = middle + turned(angle, 0) * high * out
        p.sticks.append((curve(start, mix(start, middle, 0.6) - UP * 0.2, middle, 5), np.linspace(0.3, 0.1, 6), 1))
        for k in range(24):
            a, far = k * 2.399, np.sqrt((k + 0.5) / 24)
            way = np.array([np.cos(a) * far, 0.55 * np.sqrt(max(1 - far * far, 0)), np.sin(a) * far])
            place = middle + way * wide * 0.8
            p.cards.append((place, unit(way + UP * 0.35 + r.normal(0, 0.25, 3)), r.normal(size=3), 1.05 * r.uniform(0.85, 1.15)))
        for k in range(8):
            a = k * 0.785 + r.normal(0, 0.2)
            place = middle + np.array([np.cos(a), 0.1, np.sin(a)]) * wide * r.uniform(0.75, 1.05)
            p.cards.append((place, -UP + r.normal(0, 0.06, 3), np.array([np.cos(a), 0, np.sin(a)]), r.uniform(1.3, 2.0), 3))
    p.crown = Crown(r, high * 0.68, high * 0.4, high * 0.34, 0.0)
    p.colour = (1, 1, 1, 1)
    return p


def strands(r):
    """Moss that hangs down: the picture grows from its lower edge, so it is upside down."""
    paper, n = Paper(), CELL
    for i in range(16):
        x, long = n * (0.1 + 0.8 * r.random()), n * r.uniform(0.45, 0.95)
        for k in range(int(long / 16)):
            y = n - k * 16 - 6
            light = r.choice([0.6, 0.85, 1.05])
            size = 34 * mix(1, 0.5, k * 16 / long)
            paper.leaf(LEAF["yellow"], (x + 5 * np.sin(k * 0.7 + i), y), r.normal(0, 0.9), size, 1.0, (light,) * 3, 0.35)
    return paper.done()


def tuft(r, i):
    """Long needles to all sides from the middle of the lower edge."""
    paper, n = Paper(), CELL
    for k in range(230):
        t = k / 230
        a = r.uniform(-1.25, 1.25)
        long = n * r.uniform(0.62, 0.93) * (1 - 0.32 * abs(a) ** 1.5)
        light = mix(0.45, 1.0, t) * r.uniform(0.8, 1.2)
        colour = light * mix(np.array([0.05, 0.36, 0.22]), np.array([0.22, 0.66, 0.36]), r.random())
        start = np.array([n / 2 + r.normal(0, 6), n - 3.0])
        paper.line(start, start + long * np.array([np.sin(a), -np.cos(a)]), r.uniform(3.5, 6.5), np.clip(colour, 0, 1))
    return paper.done()


def haunted(r):
    """A bare tree with crooked arms, from which weeds hang in long straps."""
    p = gnarled(r)
    p.cards, small = [], 0
    kept = []
    for points, radii, rank in p.sticks:
        if rank == 2:
            small += 1
            if small % 3:
                continue
            tip = points[-1] + (points[-1] - points[0]) * 0.35
            points, radii = curve(points[0], points[2], tip, 4), np.linspace(0.13, 0.03, 5)
            for q in (0.55, 1.0):
                a = r.uniform(0, 6.3)
                at = points[0] + (tip - points[0]) * q
                p.cards.append((at, -UP + r.normal(0, 0.05, 3), np.array([np.cos(a), 0, np.sin(a)]), r.uniform(1.8, 3.4)))
        kept.append((points, radii, rank))
    p.sticks = kept
    return p


def straps(r, colours):
    """A few long ones side by side; they hang, so the picture is upside down."""
    paper, n = Paper(), CELL
    for i in range(4):
        x, long = n * (0.2 + 0.2 * i + r.uniform(-0.05, 0.05)), n * r.uniform(0.5, 0.97)
        steps = int(long / 10)
        for k in range(steps):
            at = np.array([x + 9 * np.sin(k * 0.21 + i), n - k * 10 - 4])
            light = r.uniform(0.75, 1.1) * mix(0.8, 1.1, k / steps)
            paper.line(at, at + [r.normal(0, 3), -14], mix(20, 11, k / steps), np.array(colours[i % len(colours)]) / 255 * light)
    return paper.done()


def dry(r):
    """A bush that has long dried up: twigs, and a few leaves at them."""
    high = r.uniform(2.2, 2.8)
    crown = Crown(r, high * 0.45, high * 0.6, high * 0.56, 0.3, 0.8)
    p = broadleaf(r, high, 0.08, crown, 13, 0.62, 0.11, (0.2, 1.2), -0.15, 0.2, 5, 2)
    p.sticks = [(points, radii * (1.0 if rank == 0 else 1.5), rank) for points, radii, rank in p.sticks]
    return p


def bough(r, i=0, dark=(0.03, 0.36, 0.18), light_=(0.2, 0.68, 0.26), extra=None):
    """Of a fir: broad layers of needles, light at their tips."""
    paper, n = Paper(), CELL
    paper.line((n / 2, n - 2), (n / 2, n * 0.15), 9, (0.3, 0.2, 0.1))
    count = 9
    for i in range(count):
        t = i / (count - 1)
        for side in (-1, 1):
            at = np.array([n / 2, n * (0.94 - 0.72 * t)])
            long = n * mix(0.47, 0.24, t ** 1.3) * r.uniform(0.88, 1.05)
            angle = side * mix(1.05, 0.5, t) + r.normal(0, 0.06)
            ahead = np.array([np.sin(angle), -np.cos(angle)])
            for k in range(26):
                q = (k + 0.5) / 26
                for s in (-1, 1):
                    a = angle + s * mix(0.75, 0.25, q)
                    light = mix(0.55, 1.25, q) * r.uniform(0.75, 1.15)
                    start = at + ahead * long * q * 0.86
                    size = n * 0.105 * mix(1, 0.7, q)
                    paper.line(start, start + size * np.array([np.sin(a), -np.cos(a)]), r.uniform(5, 8),
                               np.clip(light * mix(np.array(dark), np.array(light_), r.random()), 0, 1))
    if extra:
        extra(paper, r, [(n * a, n * b) for a, b in ((0.3, 0.6), (0.7, 0.6), (0.5, 0.35), (0.25, 0.8), (0.75, 0.8))])
    return paper.done()


def frond(r, colours, old=False):
    """A leaf of a palm: long thin ones to both sides of a stick."""
    paper, n = Paper(), CELL
    leaf = painted(egg(0.13, 0.4), colours, 0, 256, 0.2)
    count = 30
    for i in range(count):
        t = (i + 0.5) / count
        for side in (-1, 1):
            long = n * 0.5 * np.sin(np.pi * mix(0.2, 0.93, t)) ** 0.7 * r.uniform(0.9, 1.05)
            angle = side * mix(1.3, 0.3, t ** 1.3) + r.normal(0, 0.05)
            light = r.uniform(0.6, 1.15)
            tint = light * (np.array([1.9, 1.0, 0.8]) if old else np.ones(3))
            paper.leaf(leaf, (n / 2, n * mix(0.96, 0.07, t)), angle, long, 0.62 * n * 0.42 / long, tint, 0.5)
    paper.line((n / 2, n - 2), (n / 2, n * 0.06), 11, (0.8, 0.78, 0.38))
    return paper.done()


def broad(r, colours):
    """A leaf of a banana, torn here and there."""
    paper, n = Paper(), CELL
    paper.leaf(painted(egg(0.36, 0.5), colours, 26, CELL, 0.25), (n / 2, n - 2), 0, n * 0.98, 1.25, (1,) * 3, 0)
    for _ in range(9):
        t, side = r.uniform(0.25, 0.85), r.choice([-1, 1])
        a = np.array([n * (0.5 + side * 0.3), n * (1 - t)])
        b = a - np.array([side * n * 0.2, -n * 0.05])
        rows = slice(int(min(a[1], b[1])), int(max(a[1], b[1])) + 2)
        y, x = np.mgrid[rows, 0:n]
        near = np.abs((y - b[1]) - (x - b[0]) * (a[1] - b[1]) / (a[0] - b[0])) < 0.05 * np.abs(x - b[0])
        paper.rgba[rows][near & ((x - b[0]) * side > 0)] = 0
    return paper.done()


def fir(seed=8, bark=DARK, **colours):
    r = np.random.default_rng(seed)
    file = File()
    look = materials(file, "pine_bark", bark, sheet([bough(r, **colours) for _ in range(4)]), (1, 1, 1), 0.15, 0.4)
    for v in range(3):
        r = np.random.default_rng(800 + v)
        high = r.uniform(8.4, 10.0)
        wide = high * r.uniform(0.26, 0.3)
        p = Plant(r, high)
        p.colour = (1, 1, 1, 1)
        p.crown = Crown(r, high * 0.42, wide, high * 0.62, 0.0)
        ys = np.linspace(0, high * 0.97, 7)
        points = np.stack([np.zeros(7), ys, np.zeros(7)], 1)
        points[0, 1] = -0.7
        p.sticks.append((points, np.linspace(0.34, 0.02, 7) * 1.05, 0))
        boughs = []
        y, angle = high * 0.11, 0.0
        while y < high * 0.965:
            t = y / high
            count = int(mix(10, 5, t))
            for i in range(count):
                a = angle + i / count * 6.283 + r.normal(0, 0.14)
                long = wide * (1 - t) ** 0.8 * r.uniform(0.85, 1.12) * min(1, 0.72 + t * 3) + 0.3
                boughs.append((np.array([0, y + r.normal(0, 0.1), 0]), a, long, mix(-0.5, 0.75, t ** 1.5)))
            angle += 1.1 + r.normal(0, 0.2)
            y += mix(0.56, 0.32, t)
        tops(p, file, str(v), look, boughs, high, wide)
    return file


def tops(p, file, name, look, boughs, high, wide):
    """The boughs of a fir: bent cards, two of them as a roof."""
    r = p.r
    dice = r.random((len(boughs), 4))
    for level in ("near", "mid", "far"):
        bark, green = Shape(), Shape()
        points, radii, _ = p.sticks[0]
        keep = {"near": [0, 1, 2, 3, 4, 5, 6], "mid": [0, 3, 6], "far": [0, 6]}[level]
        p.tube(bark, points[keep], radii[keep], {"near": 8, "mid": 5, "far": 3}[level], np.array(p.colour, float))
        step, broad, rows = {"near": (1, 0.68, 4), "mid": (1, 0.78, 3), "far": (4, 1.5, 2)}[level]
        for i in range(0, len(boughs), step):
            start, angle, long, rise = boughs[i]
            t = np.linspace(0, 1, rows)
            ahead = np.array([np.cos(angle), 0, np.sin(angle)])
            side = np.array([-np.sin(angle), 0, np.cos(angle)])
            # First down (or up near the top), at its end a little up again
            line = start + ahead * long * t[:, None] + UP * (long * (rise * t + 0.16 * t ** 3))[:, None]
            for roll in ((-0.42, 0.42) if level == "near" else (0.0,)):
                across = side * np.cos(roll) + UP * np.sin(roll)
                places = np.concatenate([[q - across * long * broad * 0.5, q + across * long * broad * 0.5] for q in line])
                out = np.stack([places[:, 0] / wide, np.full(len(places), 0.35), places[:, 2] / wide], 1)
                normals = unit(out + UP * 0.35)
                deep = np.repeat(t, 2)
                light = mix(0.36, 1.0, deep ** 0.8) * mix(0.72, 1.0, start[1] / high) * (0.88 + 0.24 * dice[i, 1])
                colour = np.stack([light * mix(0.92, 1.1, dice[i, 2]), light, light, np.ones(len(places))], 1)
                cell = int(dice[i, 0] * 4)
                corner = np.array([cell % 2, cell // 2]) * 0.5
                uv = corner + np.stack([np.tile([0.012, 0.488], rows), np.repeat(mix(0.496, 0.01, t), 2)], 1)
                sway = np.stack([p.sway(places), deep * 0.035], 1)
                k = np.arange(rows - 1)[:, None] * 2
                green.add(places, normals, uv, sway, colour, np.concatenate([k + [0, 1, 2], k + [2, 1, 3]]))
        file.mesh(f"{name}.{level}", [(look[0], bark.done()), (look[1], green.done())])
        print(f"  {name}.{level}: {len(bark.triangles)} + {len(green.triangles)} triangles")


def ringed(r):
    """The trunk of a palm: rings of old leaves."""
    n = CELL
    y, x = np.mgrid[0:n, 0:n] / n
    zig = np.abs(((x * 8) % 1) - 0.5) * 0.35
    ring = (y * 5 + zig) % 1
    light = np.clip(ring ** 0.7 * 1.15 - 0.1 + 0.1 * np.sin(x * 2 * np.pi * 24), 0, 1)[..., None]
    low, middle, high = (np.array(c) / 255 for c in ((60, 34, 12), (156, 112, 48), (236, 206, 120)))
    return np.where(light < 0.5, mix(low, middle, light * 2), mix(middle, high, light * 2 - 1)).astype(np.float32)


def palm(seed, highs, count, long, thick, leaf, wide=0.24, hang=1.7):
    def make():
        r = np.random.default_rng(seed)
        file = File()
        look = materials(file, "bark_brown_02", ringed(r), sheet([leaf(r, i) for i in range(4)]), (1, 1, 1), 0.3, 0.4)
        for v in range(3):
            r = np.random.default_rng(seed * 100 + v)
            high = r.uniform(*highs)
            p = Plant(r, high)
            p.colour = (1, 1, 1, 1)
            bow = r.uniform(0.12, 0.3) * high
            a = r.uniform(0, 6.3)
            t = np.linspace(0, 1, 12)
            points = np.stack([np.cos(a) * bow * t ** 1.8, high * t, np.sin(a) * bow * t ** 1.8], 1)
            points[0, 1] = -0.6
            # Old leaves have left rings
            radii = thick * mix(1.25, 0.8, t) * np.where(np.arange(12) % 2, 1.0, 1.1)
            radii[:2] *= [1.5, 1.15]
            top = points[-1]
            fronds = [(i * 2.399 + r.normal(0, 0.15), mix(-0.75, 1.15, (i / (count - 1)) ** 0.8), long * r.uniform(0.85, 1.1),
                       r.random(3)) for i in range(count)]
            for level, rows, sides in (("near", 7, 8), ("mid", 4, 5), ("far", 3, 3)):
                bark, green = Shape(), Shape()
                keep = {"near": np.arange(12), "mid": np.array([0, 3, 6, 9, 11]), "far": np.array([0, 6, 11])}[level]
                p.tube(bark, points[keep], radii[keep], sides, np.ones(4))
                for i, (angle, rise, size, dice) in enumerate(fronds):
                    if level == "far" and i % 5 == 4:
                        continue
                    t = np.linspace(0, 1, rows)
                    ahead = np.array([np.cos(angle), 0, np.sin(angle)])
                    side = np.array([-np.sin(angle), 0, np.cos(angle)])
                    # It rises and then hangs over, more and more
                    bent = rise - hang * t ** 1.2
                    steps = np.stack([np.cos(bent), np.sin(bent)], 1) * size / (rows - 1)
                    way = np.concatenate([[[0, 0]], np.cumsum(steps[:-1], 0)])
                    line = top + ahead * way[:, :1] + UP * way[:, 1:]
                    up = ahead * -np.sin(bent)[:, None] + UP * np.cos(bent)[:, None]
                    half_wide = size * wide
                    # The leaflets hang down to both sides
                    left = line - side * half_wide - up * half_wide * 0.45
                    right = line + side * half_wide - up * half_wide * 0.45
                    places = np.stack([left, line, right], 1).reshape(-1, 3)
                    flat = np.stack([up - side * 0.4, up, up + side * 0.4], 1).reshape(-1, 3)
                    normals = unit(flat + UP * 0.25)
                    light = mix(0.55, 1.0, np.repeat(t, 3) ** 0.6) * mix(0.7, 1.0, i / count) * (0.9 + 0.2 * dice[0])
                    colour = np.stack([light, light, light, np.ones(len(places))], 1)
                    cell = 3 if i < 2 else int(dice[1] * 3)
                    corner = np.array([cell % 2, cell // 2]) * 0.5
                    uv = corner + np.stack([np.tile([0.012, 0.25, 0.488], rows), np.repeat(mix(0.496, 0.008, t), 3)], 1)
                    sway = np.stack([p.sway(places), np.repeat(t, 3) ** 1.5 * 0.12], 1)
                    k = np.arange(rows - 1)[:, None] * 3
                    tri = np.concatenate([k + [0, 1, 3], k + [3, 1, 4], k + [1, 2, 4], k + [4, 2, 5]])
                    green.add(places, normals, uv, sway, colour, tri)
                file.mesh(f"{v}.{level}", [(look[0], bark.done()), (look[1], green.done())])
                print(f"  {v}.{level}: {len(bark.triangles)} + {len(green.triangles)} triangles")
        return file
    return make


def dead():
    file = File()
    look = materials(file, "bark_brown_02", GREY)
    for v in range(3):
        r = np.random.default_rng(900 + v)
        high = r.uniform(6.0, 8.0)
        p = broadleaf(r, high, high * 0.3, Crown(r, high * 0.62, high * 0.36, high * 0.36, 0.35), 8, 1.0, 0.3, (0.2, 1.1), -0.15, 1.0,
                      4, 0)
        p.cards = []
        p.rooted(1.1, 6)
        for level, sides in (("near", (8, 5, 3)), ("mid", (6, 3, 3)), ("far", (4, 3, 0))):
            bark = Shape()
            for points, radii, rank in p.sticks:
                if rank == 0 and level != "far":
                    p.stem(bark, points, radii, 28 if level == "near" else 14, np.ones(4), p.roots)
                elif sides[rank]:
                    p.tube(bark, points, radii, sides[rank], np.ones(4))
            file.mesh(f"{v}.{level}", [(look[0], bark.done())])
            print(f"  {v}.{level}: {len(bark.triangles)} triangles")
    return file


SPINE, BLOOM = np.array([0.72, 0.76, 0.42, 1.0]), np.array([0.8, 0.02, 0.03, 1.0])


def spines(shape, r, points, _, size, many, near):
    """Small pale ones that stand off to all sides."""
    long = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(points, axis=0), axis=1))])
    for at in np.arange(0.35, long[-1], 0.27 if near else 0.5):
        middle = np.array([np.interp(at, long, points[:, k]) for k in range(3)])
        radius = np.interp(at, long, size)
        ahead = unit(np.array([np.interp(at + 0.1, long, points[:, k]) for k in range(3)]) - middle + 1e-9)
        a = unit(np.cross(ahead, [0.31, 0.2, 0.93]))
        b = np.cross(ahead, a)
        for k in range(many):
            w = (k + r.random()) / many * 2 * np.pi
            out = unit(np.cos(w) * a + np.sin(w) * b + ahead * 0.25)
            foot, side = middle + out * radius * 0.86, np.cross(out, ahead)
            wide = 0.03 if near else 0.05
            places = np.array([foot + side * wide, foot - side * wide * 0.6 + ahead * wide, foot - side * wide * 0.6 - ahead * wide, foot + out * (0.2 + radius * 0.14)])
            shape.add(places, np.repeat([out], 4, 0), np.zeros((4, 2)), np.zeros((4, 2)), np.repeat([SPINE], 4, 0), [[0, 1, 3], [1, 2, 3], [2, 0, 3]])


def bloom(shape, top, sides):
    turn = np.arange(sides + 1) / sides * 2 * np.pi
    rows = [(-0.06, 0.1, 0.5), (0.1, 0.2, 0.8), (0.27, 0.25, 1.0), (0.2, 0.05, 1.1)]
    places = np.concatenate([np.stack([np.cos(turn) * w * (1 + 0.16 * (np.arange(sides + 1) % 2)), np.full(sides + 1, y), np.sin(turn) * w], 1) + top for y, w, _ in rows])
    normals = np.concatenate([unit(np.stack([np.cos(turn), np.full(sides + 1, 0.4), np.sin(turn)], 1))] * 4)
    colour = np.concatenate([np.repeat([np.clip(BLOOM * [k, k, k, 1], 0, 1)], sides + 1, 0) for _, _, k in rows])
    n = sides + 1
    i = (np.arange(3)[:, None] * n + np.arange(sides)).reshape(-1)
    shape.add(places, normals, np.zeros((len(places), 2)), np.zeros((len(places), 2)), colour,
              np.concatenate([np.stack([i, i + n, i + 1], 1), np.stack([i + 1, i + n, i + n + 1], 1)]))


def bare():
    """One that forks low and has lost its leaves long ago: broad and crooked."""
    file = File()
    look = materials(file, "bark_brown_02", GREY)
    dark = np.array([0.62, 0.4, 0.33, 1.0])
    for v in range(3):
        p = gnarled(np.random.default_rng(930 + v))
        p.cards = []
        for level, sides in (("near", (8, 6, 4)), ("mid", (6, 4, 3)), ("far", (4, 3, 0))):
            bark = Shape()
            twigs = 0
            for points, radii, rank in p.sticks:
                twigs += rank == 2
                if rank == 0 and level != "far":
                    p.stem(bark, points, radii * 0.85, 28 if level == "near" else 14, dark, p.roots)
                elif sides[rank] and (rank < 2 or level == "near" or twigs % 2):
                    p.tube(bark, points, radii * [0.85, 1.0, 1.7][rank], sides[rank], dark)
            file.mesh(f"{v}.{level}", [(look[0], bark.done())])
            print(f"  {v}.{level}: {len(bark.triangles)} triangles")
    return file


def cactus():
    file = File()
    green = file.add("materials", {"name": "cactus", "pbrMetallicRoughness": {"roughnessFactor": 0.8, "metallicFactor": 0}})
    for v in range(3):
        r = np.random.default_rng(950 + v)
        high = r.uniform(3.6, 5.0)
        lines = [([(0, -0.5, 0), (0, high * 0.5, 0), (0, high, 0)], 0.42)]
        first = r.uniform(0, 6.3)
        for i in range(2 + v % 2):
            a = first + i * 2.6 + r.normal(0, 0.2)
            y, out, up = high * [0.3, 0.52, 0.4][i] * r.uniform(0.9, 1.1), r.uniform(1.0, 1.35), high * [0.42, 0.34, 0.2][i]
            c, s = np.cos(a), np.sin(a)
            lines.append(([(0, y, 0), (c * out, y - 0.1, s * out), (c * out, y + up, s * out)], 0.3))
        for level, sides, steps in (("near", 24, 12), ("mid", 12, 7), ("far", 6, 4)):
            shape = Shape()
            for (a, b, c), radius in lines:
                points = curve(*(np.array(q, float) for q in (a, b, c)), steps) if a[0] == c[0] else np.concatenate(
                    [curve(*(np.array(q, float) for q in (a, mix(np.array(a), np.array(b), 0.95), b)), 3)[:-1],
                     np.linspace(b, c, steps)])
                along = unit(np.gradient(points, axis=0))
                size = np.full(len(points), radius)
                points = np.concatenate([points, [points[-1] + along[-1] * radius * k for k in (0.5, 0.85, 1.0)]])
                size = np.concatenate([size, radius * np.array([0.87, 0.5, 0.02])])
                before = shape.count
                Plant(r, high).tube(shape, points, size, sides, np.ones(4))
                # Ribs: every second line lies deeper and is darker
                n = len(points) * (sides + 1)
                rib = np.tile(np.arange(sides + 1) % 2, len(points))[:, None]
                middle = np.repeat(points, sides + 1, 0)
                if sides > 6:
                    shape.lists[0][-1] = middle + (shape.lists[0][-1] - middle) * (1 - 0.2 * rib)
                green_, light = np.array([0.03, 0.2, 0.05, 1]), np.array([0.16, 0.5, 0.1, 1])
                shape.lists[4][-1] = mix(light, green_, rib) if sides > 6 else np.tile(mix(light, green_, 0.5), (n, 1))
                assert shape.count == before + n
                if level != "far":
                    spines(shape, np.random.default_rng(970 + v), points, None, size, 7 if level == "near" else 3, level == "near")
                if radius > 0.4 or v % 2:
                    bloom(shape, points[-1], 6 if level != "near" else 9)
            file.mesh(f"{v}.{level}", [(green, shape.done())])
            print(f"  {v}.{level}: {len(shape.triangles)} triangles")
    return file


SILVER = ((22, 44, 30), (112, 144, 112), (214, 230, 200))
PURPLE = ((44, 0, 34), (186, 22, 116), (255, 120, 190))
VIOLET = ((22, 0, 60), (96, 30, 170), (190, 130, 250))
WINE = ((24, 4, 6), (96, 20, 24), (190, 70, 60))
STRAW = ((70, 56, 26), (180, 160, 100), (246, 234, 180))
OLIVE = ((8, 14, 2), (62, 78, 22), (170, 176, 76))
DRY = ((36, 20, 4), (134, 90, 30), (226, 176, 90))
RUST = ((34, 10, 6), (138, 60, 34), (224, 132, 84))
PLUM = ((26, 8, 16), (110, 44, 54), (190, 110, 112))
BLACK = ((6, 14, 14), (26, 48, 46), (80, 112, 104))
LEAF = {
    "silver": painted(egg(0.7), SILVER, 6), "purple": painted(egg(0.42), PURPLE, 6), "violet": painted(egg(0.42), VIOLET, 6),
    "wine": painted(egg(0.5), WINE, 6), "straw": painted(egg(0.5), STRAW, 6), "olive": painted(egg(0.46), OLIVE, 7), "dry": painted(egg(0.36), DRY, 5),
    "green": painted(egg(0.72), GREEN), "yellow": painted(egg(0.72), YELLOW), "blue": painted(egg(0.7), BLUE),
    "pale": painted(egg(0.66), PALE), "gold": painted(egg(0.66), GOLD), "copper": painted(egg(0.72), COPPER),
    "large": painted(egg(0.86, 0.36), GREEN, 6), "large2": painted(egg(0.86, 0.36), BLUE, 6),
    "large3": painted(egg(0.86, 0.36), YELLOW, 6), "lance": painted(egg(0.26, 0.4), BLUE, 9), "lance2": painted(egg(0.26, 0.4), GREEN, 9),
}


def of(*names):
    return [LEAF[n] for n in names]


def species():
    yield leafy("round", 1, lambda r, i: twig(r, of("yellow", "yellow", "green", "green", "gold"), 112, 7, 4, full=0.88), round_tree, "bark_brown_02", ORANGE)
    yield leafy("roundblue", 11, lambda r, i: twig(r, of("blue", "blue", "green"), 110, 7, 4, full=0.88), round_tree, "bark_brown_02", ORANGE)
    yield leafy("gnarled", 2, lambda r, i: twig(r, of("green", "green", "yellow"), 112, 7, 4, full=0.88), gnarled, "bark_platanus", GREY)
    yield leafy("birch", 3, lambda r, i: twig(r, of("green", "green", "yellow", "yellow", "gold"), 112, 7, 4, full=0.72), birch, "bark_platanus", white_bark)
    yield leafy("large", 4, lambda r, i: twig(r, of("large", "large", "large2", "large3"), 142, 5, 4), large_leaves, "bark_brown_02", RED)
    yield leafy("willow", 9, lambda r, i: twig(r, of("lance", "lance", "lance2"), 150, 8, 8, wide=1.1,
                                              extra=fruits(16, 13, (238, 232, 160)) if i == 3 else None), willow, "bark_brown_02", DARK)
    yield leafy("cypress", 12, lambda r, i: twig(r, of("green", "blue"), 104, 7, 6), cypress, "bark_brown_02", DARK)
    yield leafy("cherry", 5, lambda r, i: twig(r, of("yellow", "green"), 100, 7, 4, extra=blossoms(26, 24, [(255, 214, 226), (255, 240, 244)])),
                blossoming, "bark_brown_02", ROSE)
    yield leafy("copper", 18, lambda r, i: twig(r, of("copper"), 104, 7, 4, full=0.9), blossoming, "bark_brown_02", ROSE)
    yield leafy("pine", 6, tuft, tufted, "pine_bark", ROSE)
    yield leafy("mossy", 7, lambda r, i: strands(r) if i == 3 else twig(r, of("yellow", "green"), 92, 8, 5), mossy, "bark_brown_02", ORANGE)
    yield leafy("bush", 13, lambda r, i: twig(r, of("green", "yellow", "blue"), 120, 7, 4), bush, "bark_brown_02", DARK)
    yield leafy("flowerbush", 14, lambda r, i: twig(r, of("green", "blue"), 112, 7, 4, extra=blossoms(9, 34, [(240, 70, 60), (250, 210, 60)])),
                bush, "bark_brown_02", DARK)
    # Bushes and trees that only the fourth game has
    yield leafy("silverbush", 21, lambda r, i: twig(r, of("silver"), 118, 7, 4, extra=fruits(9, 15, (226, 40, 44))), bush, "bark_brown_02", DARK)
    yield leafy("purplebush", 22, lambda r, i: twig(r, of("purple", "purple", "violet"), 150, 5, 3, full=0.7), bush, "bark_brown_02", ROSE)
    yield leafy("blackbush", 23, lambda r, i: twig(r, of("wine", "wine", "straw"), 104, 8, 4, extra=fruits(3, 15, (214, 30, 34))), bush, "bark_brown_02", DARK)
    yield leafy("darkbush", 24, lambda r, i: twig(r, of("olive"), 150, 6, 4, extra=fruits(4, 15, (226, 96, 90))), bush, "bark_brown_02", DARK)
    yield leafy("drybush", 25, lambda r, i: twig(r, of("dry"), 150, 4, 2, full=0.6), dry, "bark_brown_02", DARK)
    yield leafy("darktree", 26, lambda r, i: straps(r, [(150, 160, 62), (120, 134, 52), (176, 178, 84)]), haunted, "bark_brown_02", RUST, dark=0.75)
    yield leafy("violettree", 27, lambda r, i: straps(r, [(176, 186, 40), (140, 156, 36), (202, 206, 70)]), haunted, "bark_brown_02", PLUM, dark=0.75)
    # Those that Widelands' Amazons plant: with red wood and a broad crown; narrow, with bark that is cut for its milk; light ones
    yield leafy("ironwood", 31, lambda r, i: twig(r, of("blue", "green", "blue"), 116, 7, 4, extra=blossoms(7, 22, [(250, 236, 214)])), ironwood, "bark_brown_02", IRONWOOD)
    yield leafy("rubber", 32, lambda r, i: twig(r, of("lance2", "lance2", "green"), 156, 6, 4, wide=1.25), rubber, "bark_platanus", MILKY)
    yield leafy("balsa", 33, lambda r, i: twig(r, of("large3", "pale", "large3"), 150, 5, 4), balsa, "bark_platanus", LIGHT)
    yield "darkfir", lambda: fir(28, BLACK, dark=(0.03, 0.1, 0.11), light_=(0.1, 0.24, 0.22), extra=fruits(4, 44, (244, 120, 66)))
    yield "darkpalm", palm(29, (3.6, 4.1), 9, 1.7, 0.4, lambda r, i: broad(r, OLIVE), 0.2, 0.7)
    yield "fir", fir
    yield "palm", palm(15, (5.0, 6.4), 17, 4.3, 0.44, lambda r, i: frond(r, GREEN, i == 3))
    yield "tallpalm", palm(16, (8.0, 9.6), 17, 3.7, 0.26, lambda r, i: frond(r, YELLOW, i == 3))
    yield "banana", palm(17, (6.0, 7.2), 13, 3.3, 0.3, lambda r, i: broad(r, GREEN if i % 2 else BLUE), 0.2, 1.25)
    yield "lowpalm", palm(10, (0.9, 1.5), 15, 2.9, 0.4, lambda r, i: frond(r, BLUE, i == 3))
    yield "dead", dead
    yield "bare", bare
    yield "cactus", cactus


def write(all):
    os.makedirs(f"{assets}/things", exist_ok=True)
    for name, make in all:
        if not wanted or name in wanted:
            print(name)
            make().save(f"{assets}/things/{name}.glb")


if __name__ == "__main__":
    write(species())
