# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Small solid things for the pictures of wares in the manner of The Settlers II: what they are made of, and the painter.

A thing is a list of solids, each a function that says how far a point is from its surface. One unit is a pixel of the picture for
windows; x goes to the right, y towards us, z up, and the middle is (0, 0, 0). `paint` looks at it a little from above, with the
light from the upper left, and gives every pixel one colour of the ramp of the solid that covers most of it."""
import math
import os
import sys
import numpy as np

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "buildings"))
from pixels import R, dice, pick

FINE, SIZE = 3, 24
LIGHT = np.array([-.56, .52, .64])
LIGHT /= np.linalg.norm(LIGHT)
# the colours of the game
PALETTE = "".join("""
0000000000a7001b23001b7b002f7b0037830037bf003f17003f8b00479300539b005ba30063870067870067ab006b87006f870073870073b3007bdb007fbb008fc3009bcb00abd300d3f7
072f230757170f3b1b0f6f13133300133ba7173b00175f1b1f47001fb7d723272323471b272727274f0027871b2b8f3f2f27232f5b0733333b3367d337070037270b373f373767073f3f47
3fc7db432f0f43730b43c373474b5347532f4b1b434b7b0f4b9f2b4f3b174f4f4f4f574f53372753575f5733275b0f075b1b135b2f135b431f5b87135f43775f5b435f636f5f9fff63275f
63574b63d3df63f7af67433767473767634b6767006793176b4f276b6f6b6b6f7b6f1b0f6f2f1f734723734f3f73675773675f736f57739f1f73b73f775b33777777777f877b377b7b3b13
7b57477b5b9b7b7b5f7f5b477fa72383271f83673f837f6f838b8387000087471787473387674f877b6b87876b878b938b63378bb32b8bdfe78f47978f6f5b8f734b8f735b8f9377931b1b
93571f936f5b93775f938b7b939ba3973b2f97970097bf339b77bf9b7f639b9b7f9bcf579f4b009f5faf9f63479f67279f7b639f835b9f93839fa39f9fa7afa38367a38773a39783a3a78b
a73b0ba74b00a78353a7876fa7cb3bab4f43ab772fab8b6bab8f6babb3bbaf0000af73cbafaf97b38f73b3937bb3a78fb3a797b78363b78b37b79f7bb79f8bb7afa3b7bba7b7bbb7b7c3cb
b7db4bbb6313bb9777bb97e7bf6707bf675bbf8be3bf9f87bfa373c32323c36b0fc39f43c39f7fc3c7b3c7ab87c7ab8fc7ab93c7bfafc7cfd7cbb7a7cbcb00cbeb73cfa37fcfaf4bcfb393
d38373d3a7ffd3b79fd3bba3d3d7d3d3dfe3d70000d79f00d7bf9bdb7f2bdbc357dbc797dbd3c7df6363df9327dfc7afdfcba7dfcbb7dfd3c7dfebefe79f8fe7c39fe7d3afe7d3bbe7d763
ebdbcbefdfbbeffbfff3dfcbf3eb6ff3ebdff7e7c7fb9f4bfbefe3ff0000ff008fffb3b3ffbb47ffbf33ffbfb3ffdb17ffe7c7ffefdbfff3d3fffbf3ffff00ffff7fffffff
""".split())
PALETTE = np.array([[int(PALETTE[i + k:i + k + 2], 16) for k in (0, 2, 4)] for i in range(0, len(PALETTE), 6)], float)
STEPS = 15
length = lambda v: np.sqrt((v * v).sum(-1))


def ball(c, r):
    c, r = np.array(c, float), np.array(r if np.ndim(r) else (r, r, r), float)
    return lambda p: (length((p - c) / r) - 1) * r.min()


def rod(a, b, r, s=None):
    """Round, from a to b, with the radius r there and s here."""
    a, b, s = np.array(a, float), np.array(b, float), r if s is None else s
    ab = b - a

    def f(p):
        t = np.clip(((p - a) @ ab) / (ab @ ab), 0, 1)
        return length(p - a - t[..., None] * ab) - (r + (s - r) * t)
    return f


def bow(points, r, s=None):
    """Rods from point to point."""
    n, s = len(points) - 1, r if s is None else s
    parts = [rod(points[i], points[i + 1], r + (s - r) * i / n, r + (s - r) * (i + 1) / n) for i in range(n)]
    return lambda p: np.min([f(p) for f in parts], 0)


def arc(c, r, start, stop, n=8, y=0.0):
    """Points on a circle in the picture, degrees from the right and up."""
    return [(c[0] + r * math.cos(math.radians(start + (stop - start) * i / n)), y, c[1] + r * math.sin(math.radians(start + (stop - start) * i / n))) for i in range(n + 1)]


def box(c, h, soft=.4, yaw=0.0, lean=0.0):
    """Half its size is h; turned round the upright axis and then in the picture."""
    c, h = np.array(c, float), np.array(h, float) - soft
    y, l = math.radians(yaw), math.radians(lean)

    def f(p):
        q = p - c
        x, z = q[..., 0] * math.cos(l) + q[..., 2] * math.sin(l), -q[..., 0] * math.sin(l) + q[..., 2] * math.cos(l)
        x, w = x * math.cos(y) + q[..., 1] * math.sin(y), -x * math.sin(y) + q[..., 1] * math.cos(y)
        d = np.abs(np.stack([x, w, z], -1)) - h
        return length(np.maximum(d, 0)) + np.minimum(d.max(-1), 0) - soft
    return f


def outline(points):
    """How far a point of a plane is from an outline; less than nothing inside."""
    v = np.array(points, float)

    def f(x, z):
        far, sign = np.full(x.shape, 1e9), np.ones(x.shape)
        for i in range(len(v)):
            a, b = v[i], v[i - 1]
            ex, ez, wx, wz = b[0] - a[0], b[1] - a[1], x - a[0], z - a[1]
            t = np.clip((wx * ex + wz * ez) / (ex * ex + ez * ez), 0, 1)
            far = np.minimum(far, (wx - ex * t) ** 2 + (wz - ez * t) ** 2)
            c = np.stack([z >= a[1], z < b[1], ex * wz > ez * wx])
            sign = np.where(c.all(0) | (~c).all(0), -sign, sign)
        return sign * np.sqrt(far)
    return f


def plate(points, thick, bevel=1.5, y=0.0):
    """An outline in the picture, thick in the middle, thin at its edge: blades, coats."""
    shape = outline(points)

    def f(p):
        d, w = shape(p[..., 0], p[..., 2]), np.abs(p[..., 1] - y)
        here = thick * np.sqrt(np.clip(-d / bevel, 0, 1))
        return np.where(d < 0, w - here, np.hypot(np.maximum(d, 0), w)) * .6
    return f


def turned(points, c=(0, 0, 0), front=False):
    """An outline (distance from the axis, height) turned round an upright axis, or round one that points at us."""
    shape, c = outline(points), np.array(c, float)

    def f(p):
        q = p - c
        return shape(np.hypot(q[..., 0], q[..., 2]), q[..., 1]) if front else shape(np.hypot(q[..., 0], q[..., 1]), q[..., 2])
    return f


def ring(c, wide, r, axis=1):
    c, others = np.array(c, float), [i for i in range(3) if i != axis]

    def f(p):
        q = p - c
        return np.hypot(np.hypot(q[..., others[0]], q[..., others[1]]) - wide, q[..., axis]) - r
    return f


def rich(ramp, known={}):
    """The ramp with more steps, the first ones darker: between its colours lie others of the palette. The Settlers II has about
    sixteen colours in the picture of a good."""
    key = tuple(ramp)
    if key not in known:
        way = np.array([[c * .42 for c in ramp[0]], *ramp], float)
        at = np.linspace(0, len(way) - 1, STEPS)
        mixed = np.stack([np.interp(at, range(len(way)), way[:, k]) for k in range(3)], -1)
        known[key] = [tuple(int(v) for v in PALETTE[(((PALETTE - c) * (1, 1.2, .9)) ** 2).sum(1).argmin()]) for c in mixed]
    return known[key]


class Thing:
    def __init__(self, turn=0.0, down=24.0, flag=.6, load=.42):
        """`turn`: in the picture; `down`: how steeply we look at it; `flag`, `load`: its size at a flag and in a basket."""
        self.solids, self.turn, self.down, self.flag, self.load = [], math.radians(turn), math.radians(down), flag, load

    def add(self, solid, ramp, light=0.0, look=None, shine=0.0):
        """`look(p)`: lighter or darker at the points p; `shine`: how much it glitters."""
        self.solids.append((solid, ramp, light, look, shine))
        return self

    def far(self, p):
        return np.stack([s[0](p) for s in self.solids])


def paint(thing, scale=1.0, size=SIZE):
    """The picture, with the thing in its middle."""
    n = size * FINE
    g = (np.arange(n) + .5) / FINE - size / 2
    x, up = np.meshgrid(g / scale, -g / scale)
    c, s = math.cos(thing.turn), math.sin(thing.turn)
    down, sin = math.cos(thing.down), math.sin(thing.down)
    # the thing turns in the picture first, then we look down on it
    turned_back = lambda v: np.stack([v[..., 0] * c + v[..., 2] * s, v[..., 1], -v[..., 0] * s + v[..., 2] * c], -1)
    ray = np.array([0, -down, -sin])
    start = np.stack([x, up * -sin, up * down], -1).reshape(-1, 3) - ray * 26
    t, live = np.zeros(len(start)), np.arange(len(start))
    hit = np.zeros(len(start), bool)
    for _ in range(90):
        d = thing.far(turned_back(start[live] + ray * t[live, None])).min(0)
        near = d < .04
        hit[live[near]] = True
        t[live] += np.maximum(d, .03) * .85
        live = live[~near & (t[live] < 54)]
        if not len(live):
            break
    tone, which = np.zeros(len(start)), np.full(len(start), -1)
    at = np.flatnonzero(hit)
    if len(at):
        world = start[at] + ray * t[at, None]
        p = turned_back(world)
        which[at] = thing.far(p).argmin(0)
        e = .12
        slope = np.stack([thing.far(turned_back(world + d)).min(0) - thing.far(turned_back(world - d)).min(0) for d in np.eye(3) * e], -1)
        normal = slope / (length(slope)[..., None] + 1e-9)
        lit = normal @ LIGHT
        open_ = np.clip(thing.far(turned_back(world + normal * 1.6)).min(0) / 1.6, 0, 1)
        shadow = np.ones(len(at))
        for step in (1.2, 2.4, 4, 6):
            shadow = np.minimum(shadow, np.clip(.45 + thing.far(turned_back(world + normal * .5 + LIGHT * step)).min(0) / step * 1.2, 0, 1))
        value = (.24 + .72 * np.maximum(lit, 0) * shadow + .1 * np.minimum(lit, 0)) * (.45 + .55 * open_)
        half = LIGHT - ray
        glint = np.maximum(normal @ (half / np.linalg.norm(half)), 0) ** 14
        for i, (_, ramp, light, look, shine) in enumerate(thing.solids):
            mine = which[at] == i
            if mine.any():
                value[mine] += light + shine * glint[mine] + (look(p[mine]) if look else 0)
        tone[at] = value * 1.2 - .12
    out = np.zeros((size, size, 4), np.uint8)
    tone, which = tone.reshape(n, n), which.reshape(n, n)
    there = (which.reshape(size, FINE, size, FINE) >= 0).sum((1, 3)) * 2 >= FINE * FINE
    for j in range(size):
        for i in range(size):
            w, v = which[j * FINE:(j + 1) * FINE, i * FINE:(i + 1) * FINE], tone[j * FINE:(j + 1) * FINE, i * FINE:(i + 1) * FINE]
            if there[j, i]:
                k = np.bincount(w[w >= 0]).argmax()
                ramp = thing.solids[k][1]
                # painted by hand: no two pixels beside each other are quite the same
                grain = (dice(i, j, k, 3) - .5) * .16 + (dice(i // 2, j, k, 5) - .5) * .06
                if scale < .9 and there[j, i - 1] and there[j - 1, i] and not (there[j, min(i + 1, size - 1)] and there[min(j + 1, size - 1), i]):
                    grain -= .2                      # small things have no black line, but a dark edge at the lower right
                out[j, i] = (*pick(rich(ramp), (v[w == k].mean() + grain) * STEPS), 255)
    return out


def rimmed(picture):
    """With a black line around it."""
    a = picture[..., 3] > 0
    p = np.pad(a, 1)
    rim = (p[:-2, 1:-1] | p[2:, 1:-1] | p[1:-1, :-2] | p[1:-1, 2:]) & ~a
    out = picture.copy()
    out[rim] = (0, 0, 0, 255)
    return out
