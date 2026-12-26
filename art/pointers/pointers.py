# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Pointers of our own for all games, drawn from shapes: every size is drawn anew, so its edges are sharp.

pointers.py FOLDER [name…]   one picture for each pointer and size, and `pointers.json` with the points that click
pointers.py FOLDER sheet     all of them beside each other on light and dark ground
pointers.py FOLDER pack      the finished ones into `crates/wusel-drawings/pointers`, one file for each size, and their table

Places are in points of the usual size, 40x40; y goes down. The light comes from the upper left."""
import json
import pathlib
import sys
import numpy as np
from PIL import Image, ImageDraw

WIDE = 40
SIZES = [40, 60, 80, 120, 160]
FINE = {40: 320, 60: 300, 80: 320, 120: 360, 160: 320}
# the upper left of all shapes: outside there is room for the rim
ROOM = .9
EDGE = (34, 20, 12)
RIM = (255, 246, 222)
# (in the shade, plain, in the light)
GOLD = ((112, 58, 16), (224, 152, 38), (255, 240, 170))
IVORY = ((190, 160, 116), (250, 240, 214), (255, 255, 250))
STEEL = ((62, 70, 88), (158, 170, 188), (250, 252, 255))
WOOD = ((72, 36, 14), (150, 88, 40), (214, 150, 84))
LEAF = ((26, 74, 16), (82, 160, 38), (190, 232, 96))
SKIN = ((158, 88, 54), (240, 184, 140), (255, 232, 206))
RED = ((106, 12, 10), (212, 46, 34), (255, 168, 140))
BLUE = ((20, 44, 110), (58, 112, 204), (178, 214, 255))
SACK = ((94, 60, 30), (184, 132, 76), (240, 206, 150))
STONE = ((78, 74, 72), (160, 154, 148), (232, 228, 220))
DARK = ((14, 12, 18), (44, 42, 54), (128, 130, 150))
SAND = ((168, 116, 40), (238, 196, 104), (255, 236, 180))
GLASS = ((90, 140, 160), (178, 220, 232), (250, 255, 255))
LEATHER = ((112, 62, 26), (198, 130, 66), (250, 206, 142))
SKY = ((26, 78, 160), (84, 160, 240), (214, 240, 255))
COAL = ((18, 16, 26), (66, 64, 84), (190, 194, 220))
LIT = ((206, 120, 24), (255, 204, 92), (255, 246, 190))
EARTH = ((58, 32, 18), (126, 80, 48), (196, 146, 98))
HAIR = ((92, 48, 12), (196, 118, 36), (250, 200, 104))
VIOLET = ((62, 24, 120), (142, 82, 214), (226, 196, 255))
SPRING = ((40, 104, 20), (126, 204, 52), (226, 252, 140))
CLOTH = ((150, 140, 124), (244, 238, 224), (255, 255, 255))


class Shape:
    """How far every point is from a border, below zero inside."""

    def __init__(self, d):
        self.d = d

    def __or__(self, o):
        return Shape(np.minimum(self.d, o.d))

    def __sub__(self, o):
        return Shape(np.maximum(self.d, -o.d))

    def __and__(self, o):
        return Shape(np.maximum(self.d, o.d))

    def grown(self, by):
        return Shape(self.d - by)

    def soft(self, o, k):
        """Both as one body, without a crease."""
        h = np.clip(.5 + .5 * (o.d - self.d) / k, 0, 1)
        return Shape(o.d * (1 - h) + self.d * h - k * h * (1 - h))


class Sheet:
    def __init__(self, size):
        self.size, self.n = size, FINE[size]
        c = (np.arange(self.n) + .5) * WIDE / self.n - ROOM
        self.x, self.y = np.meshgrid(c, c)
        self.unit = WIDE / self.n
        self.k, self.at = 1.0, (0.0, 0.0)
        self.rgb = np.zeros((self.n, self.n, 3))
        self.a = np.zeros((self.n, self.n))
        self.all = np.full((self.n, self.n), 99.0)
        # as wide as a point of the screen at least
        self.edge = max(WIDE / size, .62) * (1.0 if size <= 60 else 1.12)

    def zoom(self, k, x, y):
        """What is drawn from here on is k times as large, with its origin at (x, y). Lines stay as they are."""
        self.x, self.y = (self.x - x) / k, (self.y - y) / k
        self.unit, self.edge = self.unit / k, self.edge / k
        self.at = self.at[0] + x * self.k, self.at[1] + y * self.k
        self.k *= k

    # --- shapes ---

    def poly(self, points, round=0.0):
        p = np.array(points, float)
        d, sign = np.full(self.x.shape, 1e9), np.ones(self.x.shape)
        for (ax, ay), (bx, by) in zip(p, np.roll(p, 1, 0)):
            ex, ey, wx, wy = bx - ax, by - ay, self.x - ax, self.y - ay
            t = np.clip((wx * ex + wy * ey) / max(ex * ex + ey * ey, 1e-9), 0, 1)
            d = np.minimum(d, (wx - ex * t) ** 2 + (wy - ey * t) ** 2)
            c = np.stack([self.y >= ay, self.y < by, ex * wy > ey * wx])
            sign = np.where(c.all(0) | (~c).all(0), -sign, sign)
        return Shape(sign * np.sqrt(d) - round)

    def bar(self, a, b, r, r2=None):
        """From one point to the other, round at the ends."""
        (ax, ay), (bx, by) = a, b
        ex, ey = bx - ax, by - ay
        t = np.clip(((self.x - ax) * ex + (self.y - ay) * ey) / max(ex * ex + ey * ey, 1e-9), 0, 1)
        return Shape(np.hypot(self.x - ax - ex * t, self.y - ay - ey * t) - (r + ((r if r2 is None else r2) - r) * t))

    def disc(self, x, y, r):
        return Shape(np.hypot(self.x - x, self.y - y) - r)

    def ring(self, x, y, r, w):
        return Shape(np.abs(np.hypot(self.x - x, self.y - y) - r) - w)

    def box(self, x, y, w, h, turn=0.0, round=.6):
        c, s = np.cos(np.radians(turn)), np.sin(np.radians(turn))
        corners = [(-1, -1), (1, -1), (1, 1), (-1, 1)]
        return self.poly([(x + c * i * (w / 2 - round) - s * j * (h / 2 - round), y + s * i * (w / 2 - round) + c * j * (h / 2 - round)) for i, j in corners], round)

    # --- paint ---

    def put(self, rgb, cover):
        self.rgb = rgb * cover[..., None] + self.rgb * (1 - cover[..., None])
        self.a = cover + self.a * (1 - cover)

    def cover(self, shape):
        return np.clip(.5 - shape.d / self.unit, 0, 1)

    def paint(self, shape, colors, bevel=2.0, flat=0.0, line=None, light=None):
        """A body with a dark line around it. `bevel`: how far its round border reaches in; `flat`: how much of
        the middle stays plain; `light`: brightness by place."""
        line = self.edge * .72 if line is None else line
        self.all = np.minimum(self.all, shape.d * self.k)
        if line > 0:
            self.put(np.array(EDGE, float), self.cover(shape.grown(line)))
        t = np.clip(-shape.d / bevel, 0, 1)
        height = np.sqrt(np.clip(1 - (1 - t) ** 2, 0, 1)) * bevel * (1 - flat)
        gy, gx = np.gradient(height, self.unit)
        z = 1 / np.sqrt(gx * gx + gy * gy + 1)
        shade = (gx * .52 + gy * .62 + .58) * z  # toward the light
        shade = np.clip(shade, 0, 1) if light is None else np.clip(shade + light, 0, 1)
        lo, mid, hi = (np.array(c, float) for c in colors)
        s = shade[..., None]
        rgb = np.where(s < .56, lo + (mid - lo) * s / .56, mid + (hi - mid) * (s - .56) / .44)
        self.put(rgb, self.cover(shape))

    def done(self):
        n, k = self.size, self.n // self.size
        unit, edge = self.unit * self.k, self.edge * self.k
        out = lambda by: np.clip(.5 - (self.all - by) / unit, 0, 1)
        rgb, a = self.rgb * self.a[..., None], self.a
        # below all the dark edge, a fine light rim to be found on dark ground, and a small soft shadow
        for color, by, much in ((EDGE, edge, 1.0), (RIM, edge + max(WIDE / n, .5) * .8, .86)):
            c = out(by) * much * (1 - a)
            rgb, a = rgb + np.array(color, float) * c[..., None], a + c
        off = max(1, int(1.3 / unit))
        low = np.clip(.9 - (np.roll(np.roll(self.all, off, 0), int(off * .7), 1) - edge) / 2.2, 0, 1) ** 2 * .42
        low[:off], low[:, :int(off * .7)] = 0, 0
        total = a + low * (1 - a)
        box = lambda v: v.reshape(n, k, n, k, -1).mean((1, 3))
        rgb, total = box(rgb), box(total[..., None])
        out = np.dstack([np.clip(rgb / np.maximum(total, 1e-6), 0, 255), total * 255]).round().astype(np.uint8)
        out[out[..., 3] == 0] = 0
        return Image.fromarray(out)


# --- what several have ---

def turned(points, angle, at=(0, 0), k=1.0):
    c, s = np.cos(np.radians(angle)), np.sin(np.radians(angle))
    return [(at[0] + k * (c * x - s * y), at[1] + k * (s * x + c * y)) for x, y in points]


def head(p, points):
    """An arrow of ivory with a rim of gold."""
    whole = p.poly(points)
    p.paint(whole, GOLD, 1.7)
    p.paint(whole.grown(-max(1.75, 1.2 * WIDE / p.size + .9)), IVORY, 1.4, .5, line=0)


def tip(p):
    """The small arrow in the corner of those that show a thing; the thing is drawn larger."""
    head(p, [(1, 1), (1, 14.6), (5.0, 11.0), (12.8, 10.6)])
    p.zoom(1.14, -2.1, -2.1)


def wood(p, a, b, r):
    p.paint(p.bar(a, b, r), WOOD, r)


def arrow_to(p, a, b, colors, r=1.5, wide=3.6, long=4.6):
    """An arrow as a thing: from a to b."""
    (ax, ay), (bx, by) = a, b
    n = np.hypot(bx - ax, by - ay)
    ux, uy = (bx - ax) / n, (by - ay) / n
    cx, cy = bx - ux * long, by - uy * long
    at = lambda f, s: (cx + ux * f - uy * s, cy + uy * f + ux * s)
    return p.poly([(ax - uy * r, ay + ux * r), at(0, r), at(0, wide), (bx, by), at(0, -wide), at(0, -r), (ax + uy * r, ay - ux * r)])


# --- the pointers: each returns the point that clicks ---

def arrow(p):
    p.zoom(1.12, -.12, -.12)
    head(p, [(1, 1), (1, 23.4), (6.3, 18.6), (10.0, 27.0), (14.4, 25.0), (10.8, 17.0), (17.6, 16.6)])
    return 1, 1


def glove(p, at, colors, cuff, band):
    """One that points: its finger goes from at(0, 0) toward greater y, the thumb is at the smaller x."""
    line = p.edge * .5
    p.paint(p.poly([at(-4.0, 22), at(4.2, 22), at(6.6, 30.4), at(-6.2, 30.4)], .5), cuff, 2.4)
    p.paint(p.bar(at(-5.9, 30.8), at(6.3, 30.8), 1.4), GOLD, 1.5, line=p.edge * .6)
    palm = p.poly([at(-3.2, 13.6), at(5.8, 13.6), at(7.4, 17.6), at(4.6, 23.4), at(-4.2, 23.4), at(-4.6, 17.6)], 1.2)
    p.paint(palm, colors, 3.0)
    p.paint(p.bar(at(-4.2, 19.4), at(-5.0, 13.0), 1.8, 1.4), colors, 1.8, line=line)              # the thumb
    for x, y, r in ((8.2, 16.8, 1.6), (5.9, 14.9, 1.8), (3.1, 13.8, 1.9)):                        # what is folded
        p.paint(p.bar(at(x, y), at(x - .9, y + 3.9), r), colors, 1.9, line=line)
    for y0, y1, r0, r1 in ((9.6, 15.6, 2.0, 2.2), (4.9, 10.0, 1.8, 2.0), (1.1, 5.0, 1.1, 1.75)):  # the finger, plate on plate
        p.paint(p.bar(at(-.6, y1), at(-.2 if y0 > 5 else 0, y0), r1, r0), colors, 1.9, line=line)
    p.paint(p.bar(at(-4.1, 23.2), at(4.3, 23.2), 1.25), band, 1.3, line=line)


def hand(p):
    """A gauntlet."""
    glove(p, lambda x, y: turned([(x, y)], -42, (1.4, 1.4))[0], STEEL, LEATHER, GOLD)
    return 1.4, 1.4


def scroll(p):
    """Only the four heads, into the corners; the point is where nothing is, in their middle."""
    for turn in range(4):
        p.paint(p.poly(turned([(0, -17.8), (6.7, -11.1), (6.7, -9.9), (2.0, -9.9), (1.5, -4.0), (-1.5, -4.0), (-2.0, -9.9), (-6.7, -9.9), (-6.7, -11.1)], 90 * turn + 45, (16, 16)), .3), GOLD, 1.9)
    return 16, 16


def sword(p):
    d = np.sqrt(.5)
    at = lambda along, side: (1 + d * (along - side), 1 + d * (along + side))
    p.paint(p.bar(at(26, 0), at(32, 0), 1.7), WOOD, 1.7)
    p.paint(p.disc(*at(34.8, 0), 2.5), GOLD, 2.2)
    blade = p.poly([(1, 1), at(4.4, 2.5), at(26, 3.0), at(26, -3.0), at(4.4, -2.5)])
    side = np.where(self_side(p) > 0, -.3, .16)
    p.paint(blade, STEEL, 1.2, .3, light=side)
    p.paint(p.bar(at(26, -6.6), at(26, 6.6), 1.8), GOLD, 1.7)
    return 1, 1


def self_side(p):
    return p.y - p.x


def spade(p, at, blade=15.6):
    """Its tip is at(0, 0), the handle goes toward greater y."""
    p.paint(p.poly([at(0, 0), at(3.0, 2.7), at(5.8, 7.6), at(6.2, blade), at(-6.2, blade), at(-5.8, 7.6), at(-3.0, 2.7)]), STEEL, 2.4)
    p.paint(p.poly([at(-1.7, 11), at(1.7, 11), at(1.7, 18.5), at(-1.7, 18.5)]), STEEL, 1.4, line=p.edge * .5)


def dig(p):
    """In the ground, with what it threw up."""
    tip(p)
    at = lambda x, y: turned([(x, y)], 215, (13.2, 32.0), .92)[0]
    wood(p, at(0, 14), at(0, 26.4), 1.45)
    wood(p, at(-4.2, 27), at(4.2, 27), 1.6)
    spade(p, at)
    p.paint(p.poly([(6.8, 31.4), (8.6, 28.4), (12.4, 26.6), (17.0, 27.8), (22.6, 27.2), (27.4, 28.6), (29.6, 31.4)], .5), EARTH, 2.2)
    for x, y, r in ((28.6, 24.0, 1.4), (8.4, 23.2, 1.1)):
        p.paint(p.disc(x, y, r), EARTH, 1.4, line=p.edge * .5)
    return 1, 1


def build(p):
    at = lambda x, y: turned([(x, y)], -45, (1, 1))[0]
    wood(p, at(0, 15), at(0, 35), 1.35)
    wood(p, at(-4, 36), at(4, 36), 1.6)
    spade(p, at)
    return 1, 1


def move(p):
    """One who runs, and where to."""
    tip(p)
    p.paint(arrow_to(p, (24.2, 18.8), (33.4, 18.8), LEAF, 1.9, 4.9, 5.4), LEAF, 1.8)
    limb = lambda points, r, colors, line=.6: p.paint(_chain(p, points, r), colors, r, line=p.edge * line)
    limb([(14.6, 16.6), (10.4, 17.6), (9.0, 21.0)], 1.35, SKIN)                 # behind him: an arm, a leg
    limb([(14.0, 23.4), (12.2, 27.2), (7.6, 28.2)], 1.7, SKIN)
    limb([(8.4, 28.1), (6.9, 25.9)], 1.75, LEATHER)
    limb([(15.6, 23.4), (20.0, 25.4), (19.4, 30.0)], 1.8, SKIN)
    limb([(19.4, 30.4), (22.2, 30.6)], 1.7, LEATHER)
    p.paint(p.poly([(14.0, 14.2), (18.4, 14.6), (18.4, 20.0), (18.6, 23.8), (12.0, 23.0), (13.0, 19.0)], .8), RED, 2.6)
    p.paint(p.bar((12.8, 20.9), (18.6, 21.4), .75), LEATHER, .8, line=0)
    limb([(15.6, 16.6), (17.0, 20.4), (20.8, 18.6)], 1.45, SKIN)
    p.paint(p.disc(17.8, 10.4, 4.0).soft(p.disc(21.4, 11.2, .9), .8), SKIN, 3.0)
    p.paint(p.disc(17.3, 9.9, 4.5) - p.poly([(16.6, 9.0), (26, 7.6), (26, 18), (14.6, 18), (14.6, 11.6), (16.6, 11.6)]), HAIR, 1.8, line=p.edge * .5)
    p.put(np.array(EDGE, float), p.cover(p.disc(19.8, 10.2, max(.62, p.edge * .55))))
    return 1, 1


def _chain(p, points, r):
    s = None
    for a, b in zip(points, points[1:]):
        q = p.bar(a, b, r)
        s = q if s is None else s | q
    return s


def patrol(p):
    tip(p)
    p.paint(arrow_to(p, (11.4, 16.6), (31, 16.6), BLUE, 2.1, 5.0, 6.2), SKY, 2.0)
    p.paint(arrow_to(p, (30.4, 26.4), (10.8, 26.4), BLUE, 2.1, 5.0, 6.2), SKY, 2.0)
    return 1, 1


def way(p):
    """First here, then there: a path with its points, and where it ends."""
    tip(p)
    points = [(11.6, 28.8), (24.0, 29.4), (18.4, 19.4), (33.6, 13.2)]
    (ax, ay), (bx, by) = points[-2:]
    n = np.hypot(bx - ax, by - ay)
    ux, uy = (bx - ax) / n, (by - ay) / n
    cx, cy = bx - ux * 6.4, by - uy * 6.4
    end = p.poly([(bx, by), (cx - uy * 4.6, cy + ux * 4.6), (cx + uy * 4.6, cy - ux * 4.6)], .2)
    p.paint(_chain(p, points[:-1] + [(cx, cy)], 1.5) | end, LEAF, 1.6)
    for x, y in points[:-1]:
        p.paint(p.disc(x, y, 3.0), LIT, 1.8, line=p.edge * .7)
    return 1, 1


def geologist(p):
    tip(p)
    wood(p, (14.6, 14.6), (29.4, 29.4), 1.9)
    # a bow around a point far down on the handle, pointed at both ends
    far = np.hypot(p.x - 28, p.y - 28)
    aside = np.degrees(np.arctan2(28 - p.y, 28 - p.x)) - 45
    p.paint(Shape(np.abs(far - 15.2 - (aside / 46) ** 2 * 1.4) - 3.3 * np.clip(1.06 - (aside / 46) ** 2, -1, 1)), STEEL, 2.2)
    return 1, 1


def gardener(p):
    tip(p)
    p.paint(p.poly([(11.6, 30.4), (13.4, 26.4), (17.6, 24.4), (24.4, 24.4), (28.6, 26.4), (30.4, 30.4)], .5), WOOD, 2.2)
    p.paint(p.bar((21, 26), (21, 17), 1.3), LEAF, 1.2)
    for way in (-1, 1):
        x = lambda v: 21 + way * v
        leaf = p.disc(x(1.2), 9.4, 9.8) & p.disc(x(10.0), 21.4, 10.4)
        side = p.poly([(x(-.4), 0), (x(16), 0), (x(16), 32), (x(-.4), 32)])
        p.paint(leaf & side, SPRING, 2.6)
    return 1, 1


def saboteur(p):
    tip(p)
    p.paint(p.box(24.4, 15.4, 5.6, 4.6, 45, .6), STEEL, 1.4)
    p.paint(p.disc(19.2, 21.8, 8.8), COAL, 7.6)
    p.paint(p.bar((26.0, 13.8), (27.2, 11.6), .9), SAND, .9)
    star = [(np.sin(a) * r + 27.0, np.cos(a) * r + 8.6) for a, r in zip(np.radians(np.arange(0, 360, 36)), [5.6, 2.6] * 5)]
    p.paint(p.poly(star), ((230, 90, 20), (255, 190, 50), (255, 250, 200)), 1.6, line=p.edge * .6)
    return 1, 1


def thief(p):
    tip(p)
    p.paint(p.bar((16.2, 11.0), (23.8, 11.0), 1.7, 1.7) | p.poly([(15.6, 10.4), (24.4, 10.4), (22.4, 14.6), (17.6, 14.6)], .7), SACK, 1.7)
    p.paint(p.disc(20.0, 22.6, 8.6).soft(p.disc(20, 16, 2.6), 3), SACK, 6.0)
    p.paint(p.bar((16.4, 14.8), (23.6, 14.8), 1.2), RED, 1.2, line=p.edge * .5)
    p.paint(p.disc(26.2, 25.6, 4.9), GOLD, 1.5, .3)
    p.paint(p.disc(26.2, 25.6, 2.0), GOLD, 1.0, line=0)
    return 1, 1


def star(p, x, y, r, inner, n, turn=0.0):
    a = np.radians(np.arange(2 * n) * 180 / n + 180 + turn)
    return p.poly([(x + np.sin(t) * q, y + np.cos(t) * q) for t, q in zip(a, [r, inner] * n)])


def magic(p):
    """A circle that aims, with a star in its middle."""
    p.paint(p.ring(16, 16, 10.4, 1.5), VIOLET, 1.5)
    for turn in range(4):
        p.paint(p.poly(turned([(-2.3, -14.6), (2.3, -14.6), (0, -6.8)], 90 * turn, (16, 16)), .2), GOLD, 1.4, line=p.edge * .6)
    p.paint(star(p, 16, 16, 5.0, 1.7, 4), LIT, 1.6, line=p.edge * .6)
    return 16, 16


def area(p):
    """A round piece of land: good in its middle, less so towards its rim."""
    tip(p)
    for r, colors in ((11.0, RED), (7.7, LIT), (4.3, SPRING)):
        p.paint(p.disc(20.8, 20.8, r), colors, 1.8, .2, line=p.edge * (.72 if r > 9 else .5))
    return 1, 1


def trade(p):
    tip(p)
    p.paint(p.box(21, 24.6, 19, 12, 0, .8), LEATHER, 1.6)
    for y in (22.6, 26.6):
        p.put(np.array(WOOD[0], float), p.cover(p.box(21, y, 16.4, max(.7, p.edge * .55), 0, .1)))
    p.paint(arrow_to(p, (21, 7.4), (21, 22.0), GOLD, 2.2, 5.4, 6.2), GOLD, 1.8)
    return 1, 1


def cart(p):
    tip(p)
    for x, r in ((16.4, 2.7), (21.0, 3.1), (25.6, 2.7)):
        p.paint(p.disc(x, 12.8, r), SAND, 2.4, line=p.edge * .5)
    p.paint(p.bar((28, 18.8), (31.4, 16.4), .9), WOOD, .9)
    p.paint(p.poly([(10.8, 13.8), (30.2, 13.8), (29.0, 21.4), (12.0, 21.4)], .4), LEATHER, 1.6)
    for x in (15.6, 25.4):
        p.paint(p.disc(x, 24.4, 5.0), DARK, 1.0, .8)
        p.paint(p.ring(x, 24.4, 4.1, 1.0) | p.disc(x, 24.4, 1.3), SACK, 1.0, line=0)
        p.paint(p.bar((x - 4, 24.4), (x + 4, 24.4), .45) | p.bar((x, 20.4), (x, 28.4), .45), SACK, .45, line=0)
    return 1, 1


def ship(p):
    tip(p)
    wood(p, (20.4, 24), (20.4, 8.4), .9)
    p.paint(p.poly([(21.8, 9.4), (29.8, 21.0), (21.8, 21.0)], .3), CLOTH, 1.8)
    p.paint(p.poly([(19.0, 12.8), (19.0, 21.0), (13.4, 21.0)], .3), RED, 1.6)
    p.paint(p.poly([(10.8, 23.2), (30.6, 23.2), (26.6, 29.6), (14.4, 29.6)], .5), WOOD, 1.8)
    return 1, 1


def enter(p):
    tip(p)
    gate = lambda r, top: p.disc(22.4, top, r) | p.box(22.4, (top + 30.4) / 2, 2 * r, 30.4 - top, 0, .1)
    p.paint(gate(8.6, 17.6), STONE, 1.6)
    p.paint(gate(5.4, 17.8), LIT, 2.4, .4, line=p.edge * .6)
    p.paint(arrow_to(p, (8.6, 23.6), (24.8, 23.6), LEAF, 2.0, 5.0, 6.0), LEAF, 1.8)
    return 1, 1


def forbidden(p):
    tip(p)
    p.paint(p.ring(20.4, 20.4, 7.8, 1.9) | p.bar((15.4, 15.4), (25.4, 25.4), 1.7), RED, 1.7)
    return 1, 1


def look(p):
    """A round eye in a sight."""
    p.paint(p.ring(16, 16, 11.2, 1.3), SKY, 1.4)
    for turn in range(4):
        p.paint(p.poly(turned([(-1.5, -14.8), (1.5, -14.8), (1.0, -7.4), (-1.0, -7.4)], 90 * turn, (16, 16)), .2), GOLD, 1.3, line=p.edge * .6)
    p.paint(p.disc(16, 16, 6.8), CLOTH, 2.4, .4, line=p.edge * .6)
    p.paint(p.disc(16, 16, 4.6), SKY, 2.6, line=p.edge * .4)
    p.paint(p.disc(16, 16, 2.2), DARK, 1.8, line=0)
    p.put(np.array((255, 255, 255), float), p.cover(p.disc(14.5, 14.2, 1.1)))
    return 16, 16


def wait(p):
    glass = p.poly([(9.4, 6), (22.6, 6), (22.0, 10.4), (17.4, 16), (22.0, 21.6), (22.6, 26), (9.4, 26), (10.0, 21.6), (14.6, 16), (10.0, 10.4)], .3)
    p.paint(glass, GLASS, 2.0, .3)
    p.paint(glass.grown(-1.0) & p.poly([(5, 9.6), (27, 9.6), (16.4, 16.6), (15.6, 16.6)]), SAND, 1.2, .4, line=0)
    p.paint(glass.grown(-1.0) & p.poly([(16, 18.6), (24, 25.2), (8, 25.2)]), SAND, 1.2, .3, line=0)
    for y in (4.4, 27.6):
        p.paint(p.bar((8.6, y), (23.4, y), 2.0), WOOD, 1.8)
    return 16, 16


def paused(p):
    p.paint(p.disc(16, 16, 11.4), BLUE, 3.6)
    for x in (12.2, 19.8):
        p.paint(p.box(x, 16, 4.2, 11.8, 0, .7), IVORY, 1.2, line=p.edge * .5)
    return 16, 16


def road(p):
    tip(p)
    p.paint(p.bar((12.4, 27.4), (27.6, 27.4), 2.9), SAND, 1.8)
    wood(p, (17, 26), (17, 11.0), 1.0)
    p.paint(p.poly([(18.4, 11.2), (29.6, 14.4), (18.4, 19.0)], .3), RED, 1.7)
    return 1, 1


ALL = dict(arrow=arrow, hand=hand, scroll=scroll, attack=sword, build=build, move=move, patrol=patrol, way=way,
           area=area, dig=dig, geologist=geologist, gardener=gardener, sabotage=saboteur, steal=thief, magic=magic, trade=trade, cart=cart,
           ship=ship, enter=enter, forbidden=forbidden, look=look, wait=wait, paused=paused, road=road)


LARGER = ["hand", "scroll", "attack", "build", "magic", "look", "wait", "paused"]


def draw(name, size):
    p = Sheet(size)
    if name in LARGER:
        p.zoom(1.08, -.08, -.08)
    x, y = ALL[name](p)
    if (x, y) != (1, 1):  # (of what is drawn larger; the tip of an arrow is where it is)
        x, y = x * p.k + p.at[0], y * p.k + p.at[1]
    return p.done(), (round((x + ROOM) * size / WIDE, 2), round((y + ROOM) * size / WIDE, 2))


def sheet(folder, sizes=(40, 80)):
    names = list(ALL)
    rows = -(-len(names) // 9)
    out = Image.new("RGB", (9 * 84 * 2, rows * 146 + 20), (92, 118, 56))
    d = ImageDraw.Draw(out)
    d.rectangle((9 * 84, 0, 9 * 168, out.height), fill=(38, 44, 58))
    for i, name in enumerate(names):
        for half in (0, 1):
            x, y = i % 9 * 84 + half * 9 * 84 + 5, i // 9 * 146 + 8
            for size, at in zip(sizes, (0, 42)):
                im = Image.open(f"{folder}/{name}-{size}.png")
                out.paste(im, (x, y + at), im)
            d.text((x, y + 122), name, fill="white")
    out.save(f"{folder}/sheet.png")


def pack(folder):
    """Five in a row, in the order of ALL, which is that of `Sign` in the crate."""
    crate = pathlib.Path(__file__).resolve().parents[2] / "crates/wusel-drawings"
    (crate / "pointers").mkdir(exist_ok=True)
    for size in SIZES:
        out = Image.new("RGBA", (5 * size, -(-len(ALL) // 5) * size))
        for i, name in enumerate(ALL):
            out.paste(Image.open(f"{folder}/{name}-{size}.png"), (i % 5 * size, i // 5 * size))
        out.save(crate / f"pointers/{size}.png", optimize=True)
    points = json.load(open(f"{folder}/pointers.json"))
    lines = ["// SPDX-License-Identifier: GPL-3.0-or-later", "", "//! Written by `art/pointers/pointers.py`.", "",
             "/// How large one is, and all of them.", f"pub static SHEETS: [(u32, &[u8]); {len(SIZES)}] = ["]
    lines += [f'    ({size}, include_bytes!("../pointers/{size}.png")),' for size in SIZES]
    lines += ["];", "", "/// The point that clicks, in hundredths of the usual size's pixels.", f"pub static POINTS: [[u32; 2]; {len(ALL)}] = ["]
    lines += [f"    [{', '.join(str(round(v * 100)) for v in points[name][str(WIDE)])}], // {name}" for name in ALL]
    (crate / "src/pointers_table.rs").write_text("\n".join(lines + ["];", ""]))


if __name__ == "__main__":
    folder, names = sys.argv[1], sys.argv[2:]
    if names == ["sheet"]:
        sheet(folder)
        sys.exit()
    if names == ["pack"]:
        pack(folder)
        sys.exit()
    points = {}
    for name in names or ALL:
        for size in SIZES:
            im, points.setdefault(name, {})[size] = draw(name, size)
            im.save(f"{folder}/{name}-{size}.png", optimize=True)
    if not names:
        json.dump(points, open(f"{folder}/pointers.json", "w"), indent=1)
