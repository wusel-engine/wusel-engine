# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""What is seen of a miracle, a net, and the small signs over soldiers under a spell.

    python3 effects.py OUT          (numpy and Pillow; no Blender)

Everything is painted from formulas: sparks on their ways, flashes, ropes. A picture has hard edges like the effects of The
Settlers III, one unit is a pixel, x to the right, y down, the point on the land at 0. OUT gets one file for each: body
[1, frames, h, w, 4], shadow, point."""
import math
import os
import sys
import numpy as np
from PIL import Image, ImageDraw

TIMES = 4
TAU = 2 * math.pi


class Canvas:
    """Pictures that are painted larger and then shrunk; a pixel is there or not."""

    def __init__(self, w, h, x, y):
        self.size, self.point = (w, h), (x, y)
        self.im = Image.new("RGBA", (w * TIMES, h * TIMES))
        self.d = ImageDraw.Draw(self.im)
        self.sparks, self.threads = [], []

    def thread(self, a, b, color):
        """A line one pixel wide."""
        self.threads.append((a, b, color))

    def at(self, x, y):
        return (x + self.point[0]) * TIMES, (y + self.point[1]) * TIMES

    def line(self, pts, width, color):
        p = [self.at(*q) for q in pts]
        self.d.line(p, color, max(1, round(width * TIMES)), "curve")
        for q in p:
            self.dot(q, width / 2, color)

    def dot(self, q, r, color):
        r *= TIMES
        self.d.ellipse([q[0] - r, q[1] - r, q[0] + r, q[1] + r], color)

    def blob(self, x, y, r, color):
        self.dot(self.at(x, y), r, color)

    def shape(self, pts, color):
        self.d.polygon([self.at(*q) for q in pts], color)

    def spark(self, x, y, color, size=1):
        """One pixel, or a few."""
        self.sparks.append((x, y, color, size))

    def done(self, least=.45):
        a = np.array(self.im).astype(float)
        w, h = self.size
        a = a.reshape(h, TIMES, w, TIMES, 4)
        cover = a[..., 3:] / 255
        rgb = (a[..., :3] * cover).sum((1, 3)) / np.maximum(cover.sum((1, 3)), .001)
        solid = cover.mean((1, 3))[..., 0] >= least
        out = np.zeros((h, w, 4), np.uint8)
        out[solid] = np.concatenate([np.clip(rgb, 0, 255), np.full((h, w, 1), 255)], -1)[solid]
        if self.threads:
            fine = Image.fromarray(out)
            d = ImageDraw.Draw(fine)
            for a, b, c in self.threads:
                d.line([round(a[0] + self.point[0]), round(a[1] + self.point[1]), round(b[0] + self.point[0]), round(b[1] + self.point[1])], (*c[:3], 255))
            out = np.array(fine)
        for n, (x, y, c, size) in enumerate(self.sparks):
            i, j = round(x + self.point[0]), round(y + self.point[1])
            # (not all lie the same way)
            for dx, dy in (((0, 0), (1, 0), (0, 1), (1, 1)), ((0, 0), (0, 1), (1, 0), (1, 1)), ((0, 0), (1, 1), (1, 0), (0, 1)))[n % 3][:size]:
                if 0 <= i + dx < w and 0 <= j + dy < h:
                    out[j + dy, i + dx] = (*c, 255)
        return out


def mix(a, b, t):
    t = min(max(t, 0), 1)
    return tuple(int(p + (q - p) * t) for p, q in zip(a, b))


def ramp(colors, t):
    t = min(max(t, 0), .9999) * (len(colors) - 1)
    return mix(colors[int(t)], colors[int(t) + 1], t % 1)


def smooth(a, b, x):
    t = min(max((x - a) / (b - a), 0), 1)
    return t * t * (3 - 2 * t)


# --- miracles

def rising(colors, seed, down=False, n=820, rings=8):
    """A ring of sparks that opens and rises in ribbons, turning; `down`: it comes from above and closes in on the land."""
    r = np.random.RandomState(seed)
    ribbon = r.randint(0, rings, n)
    late, side, out, hue, long = r.rand(n), r.normal(0, 1, n), r.normal(0, 1, n), r.rand(n), .55 + .45 * r.rand(rings)

    def frame(t):
        c = Canvas(92, 116, 46, 84)
        if down:
            t = 1 - t
        for i in range(n):
            # the ribbon is a snake: its head goes first, `late` is the place along it
            u = t * 1.42 - late[i] * .42
            if not 0 < u < 1 or hue[i] < smooth(.62, 1, t) * 1.05:
                continue
            k = ribbon[i]
            a = k * TAU / rings + .35 * math.sin(u * 7 + k * 2.1) + 1.2 * u + side[i] * .05 * (1 + u)
            wide = 23 + 14 * smooth(0, .9, u) + out[i] * 1.1
            z = 62 * long[k] * u ** 1.3
            y = math.sin(a) * wide * .62 - z + out[i] * .8
            c.spark(math.cos(a) * wide, y, ramp(colors, hue[i] * .7 + .3 * late[i]), 4 if hue[i] > .9 else 3 if hue[i] > .72 else 1)
        return c.done()
    return frame


def burst(colors, seed, n=230, wide=13, lift=8, stars=0, star=(255, 255, 255)):
    """Small, out of one point: it swells, then falls apart."""
    r = np.random.RandomState(seed)
    a, q, hue = r.rand(n) * TAU, np.sqrt(r.rand(n)), r.rand(n)
    b, far = r.rand(stars) * TAU, .5 + .5 * r.rand(stars)

    def frame(t):
        c = Canvas(44, 48, 22, 36)
        open_ = smooth(0, .55, t) * .75 + .25 * t
        for i in range(n):
            if hue[i] < (t - .45) * 1.75:
                continue
            k = max(q[i], .85 * smooth(.45, 1, t))
            c.spark(math.cos(a[i]) * k * wide * open_, math.sin(a[i]) * k * wide * open_ * .92 - lift - 3 * t, ramp(colors, hue[i] * .5 + k * .5), 4 if t < .55 and hue[i] > .4 else 1 + 2 * (hue[i] > .7))
        for i in range(stars):
            u = (t - .15 - .25 * (i % 3) / 3) / .6
            if 0 < u < 1:
                x, y, s = math.cos(b[i]) * wide * far[i] * (.4 + u), math.sin(b[i]) * wide * far[i] * (.4 + u) * .8 - lift - 4 - 6 * u, 2.6 * math.sin(math.pi * u)
                twinkle(c, x, y, s, star)
        return c.done()
    return frame


def twinkle(c, x, y, s, color):
    s = round(s)
    for k in range(-s, s + 1):
        q = color if k else (255, 255, 255)
        c.spark(x + k, y, q)
        c.spark(x, y + k, q)


def promoted(seed=5):
    """Three stars climb around him from under his feet and line up over his head."""
    r = np.random.RandomState(seed)
    dust = r.rand(170, 3)

    def star(c, x, y, s, k):
        o = lambda s: [(x + math.sin(i * TAU / 10) * s * (1 if i % 2 == 0 else .46), y - math.cos(i * TAU / 10) * s * (1 if i % 2 == 0 else .46)) for i in range(10)]
        c.shape(o(s + 1.5), (134, 70, 0, 255))
        c.shape(o(s), (255, 206, 40, 255) if k < .8 else (255, 240, 130, 255))

    def frame(t):
        c = Canvas(44, 64, 22, 50)
        for p, q, w in dust:
            u = t * 1.3 - q * .5
            if 0 < u < .8 * (1.6 - t):
                c.spark(math.cos(p * TAU + u * 3) * (12 - 5 * u), math.sin(p * TAU + u * 3) * (7 - 3 * u) - 34 * u, ramp([(255, 250, 200), (255, 208, 40), (206, 120, 8)], w), 1 + 2 * (w > .7))
        if .02 < t < .96:
            for i in sorted(range(3), key=lambda i: math.sin(i * TAU / 3 + 4.4 * t)):
                u = smooth(0, .62, t)
                a = i * TAU / 3 + 6.6 * u
                e = smooth(.52, .78, t)
                x = math.cos(a) * 14 * (1 - e) + (i - 1) * 9.5 * e
                y = math.sin(a) * 7 * (1 - e) - 36 * u - (3 * (i == 1)) * e
                star(c, x, y, 2.7 + 1.1 * e, t)
                if t > .8 and i == int(t * 30) % 3:
                    twinkle(c, x, y - 2, 2, (255, 255, 220))
        return c.done(.5)
    return frame


def soldier():
    """A man with helmet, shield and sword: {(x, height): (his colour, whether it is his outline)}."""
    c = Canvas(40, 48, 20, 44)
    ink, steel, skin, red, gold, wood = (30, 30, 44, 255), (196, 208, 226, 255), (240, 182, 130, 255), (206, 40, 34, 255), (246, 196, 66, 255), (120, 72, 34, 255)
    limbs = [((-3, -10), (-4, 0), 4.0, skin), ((3, -10), (4, 0), 4.0, skin), ((-4.4, 0), (-3, 0), 3.4, wood), ((3.6, 0), (5, 0), 3.4, wood), ((-6, -21), (-10, -13), 3.8, skin), ((6, -21), (9, -14), 3.8, skin)]
    for p, q, w, color in limbs:
        c.line([p, q], w + 2.2, ink)
    for p, q, w, color in limbs:
        c.line([p, q], w, color)
    c.shape([(-7.6, -24.4), (7.6, -24.4), (8, -7.2), (-8, -7.2)], ink)
    c.shape([(-6.4, -23.4), (6.4, -23.4), (6.8, -13), (-6.8, -13)], steel)
    c.shape([(-6.8, -12.4), (6.8, -12.4), (7, -8.2), (-7, -8.2)], red)
    c.line([(-6.4, -12.8), (6.4, -12.8)], 1.6, gold)
    c.blob(0, -29, 6.2, ink)
    c.blob(0, -28.4, 5.0, skin)
    c.shape([(-5.4, -29.6), (-4.4, -33.6), (0, -35.4), (4.4, -33.6), (5.4, -29.6)], steel)
    c.line([(-3.4, -36.4), (3.4, -36.4)], 4.6, ink)
    c.line([(-3.4, -36.6), (3.4, -36.6)], 2.8, red)
    for x in (-2, 2):
        c.blob(x, -27.8, .8, ink)
    c.line([(-11, -12), (-14, -28)], 3.6, ink)  # sword
    c.line([(-11.4, -14), (-13.8, -27)], 1.8, (244, 250, 255, 255))
    c.line([(-13.2, -13.2), (-9, -14)], 1.8, gold)
    c.blob(9.4, -15.4, 7.2, ink)  # shield
    c.blob(9.4, -15.4, 6.0, red)
    c.blob(9.4, -15.4, 2.2, gold)
    a = c.done()
    solid = np.pad(a[..., 3] > 0, 1)
    rim = solid & ~(np.roll(solid, 1, 0) & np.roll(solid, -1, 0) & np.roll(solid, 1, 1) & np.roll(solid, -1, 1))
    return {(int(x) - 21, 45 - int(y)): (tuple(int(v) for v in a[y - 1, x - 1, :3]), bool(rim[y, x])) for y, x in zip(*np.where(solid))}


def vanish(seed=9):
    """A pale ring goes up around a soldier. What it has passed is seen no more: only his outline is left, and goes out."""
    r = np.random.RandomState(seed)
    dots = r.rand(420, 4)
    man = [(x, z, color, rim, r.rand()) for (x, z), (color, rim) in soldier().items()]

    def frame(t):
        c = Canvas(76, 76, 38, 58)
        up = 41 * smooth(.14, .7, t)
        fade = smooth(.72, 1, t)
        ring = []
        for p, q, w, v in dots:
            b = p * TAU + t * 5
            if w < .55:  # the ring
                if v < fade:
                    continue
                k = 17 + (q - .5) * 3 + 9 * fade
                ring.append((math.sin(b) > 0, math.cos(b) * k, math.sin(b) * k * .58 - up, ramp([(255, 255, 255), (150, 226, 255), (64, 142, 236)], q * .8 + .2 * fade), 1 + (q > .3)))
            else:  # what is left below it
                z = v * up
                if z > 0 and (q + t * 2.2) % 1 < .2 * (1 - fade):
                    k = 17 * math.sqrt(q)
                    c.spark(math.cos(p * TAU) * k, math.sin(p * TAU) * k * .58 - z, ramp([(214, 244, 255), (120, 180, 255)], w))
        for front, *dot in ring:
            if not front:
                c.spark(*dot)
        for x, z, color, rim, v in man:
            if z > up:
                c.spark(x, -z, color)
            elif rim and v > smooth(.8, 1.05, t):
                c.spark(x, -z, (196, 234, 255) if (x + z) % 3 else (120, 190, 250))
        for front, *dot in ring:
            if front:
                c.spark(*dot)
        return c.done()
    return frame


def fortify(seed=3):
    """The leaves of a gate fall shut, a beam drops before them, and it shines."""
    r = np.random.RandomState(seed)
    p = r.rand(90, 4)
    wood, iron, ink = [(214, 140, 62), (170, 98, 36), (112, 58, 20)], [(236, 244, 255), (150, 170, 194), (70, 86, 110)], (30, 16, 8)

    def leaf(c, side, off):
        """The left (-1) or right (1) one, `off` from the middle."""
        for i in range(12):
            x = side * (off + i)
            tall = round(27 - (i / 11) ** 2 * 7)
            for z in range(tall + 1):
                edge = i in (0, 11) or z in (0, tall)
                band = z in (5, 6, 18, 19) and i > 1
                color = ink if edge else iron[(z % 2) + (side > 0)] if band else wood[(i // 3 + (side > 0) + (z * 7 + i // 3 * 5) % 11 // 9) % 3] if i % 3 else wood[2]
                c.spark(x - (side < 0), -z, color)

    def frame(t):
        c = Canvas(68, 68, 34, 50)
        gone = smooth(.86, 1, t)
        off = 19 * (1 - smooth(.04, .4, t) ** 1.6)
        if t < .97:
            for side in (-1, 1):
                leaf(c, side, round(off))
        drop = smooth(.42, .56, t)
        if drop > 0 and t < .97:
            z = 12 + 26 * (1 - drop ** 2)
            for x in range(-15, 15):
                for k in range(5):
                    c.spark(x, -z - k + 2, ink if x in (-15, 14) or k in (0, 4) else iron[0] if k == 3 else iron[1] if (x + 40) % 7 else iron[2])
        glow = smooth(.54, .64, t) * (1 - gone)
        for a, q, w, v in p:
            if 0 < glow and v < glow:  # the light runs around it
                b, far = a * TAU, 1.1 + .35 * q * smooth(.54, .9, t)
                c.spark(math.cos(b) * 15 * far, math.sin(b) * 17 * far - 14, ramp([(255, 255, 230), (255, 224, 110), (230, 150, 20)], w), 1 + 2 * (w > .6))
        if .56 < t < .84:
            twinkle(c, -9 + 40 * (t - .56), -13 - 6 * math.sin(t * 20), 4, (255, 255, 240))
        im = c.done()
        if gone > 0:  # it goes out grain by grain
            im[r.rand(*im.shape[:2]) < gone * .7] = 0
        return im
    return frame


def zigzag(r, a, b, n, much):
    """A jagged way between two points."""
    p = np.linspace(a, b, n + 1)
    d = np.array(b, float) - a
    side = np.array([-d[1], d[0]]) / max(np.hypot(*d), .1)
    for i in range(1, n):
        p[i] += side * r.uniform(.45, 1) * much * (1 if i % 2 else -1) + d / n * r.uniform(-.25, .25)
    return [tuple(q) for q in p]


def flash(c, pts, width, colors):
    for w, col in zip((1.0, .55), colors):
        for i in range(len(pts) - 1):
            k = 1 - .55 * i / (len(pts) - 1)
            c.line(pts[i:i + 2], width * w * k, (*col, 255))


BLUE = ((74, 150, 255), (232, 248, 255))
GOLD = ((255, 176, 24), (255, 252, 206))


def struck(seed, colors, sparks, high=74, n=9):
    """Lightning hits a man: it comes, stands for a moment, and leaves sparks."""
    r = np.random.RandomState(seed)
    p = r.rand(120, 3)
    ways = [zigzag(r, (r.uniform(-9, 9), -high), (0, -9), 6, 5.5) for _ in range(3)]
    arms = [[zigzag(r, w[k], (w[k][0] + r.choice([-1, 1]) * r.uniform(8, 15), w[k][1] + r.uniform(12, 22)), 3, 2.6) for k in (2, 3)] for w in ways]

    def frame(t):
        c = Canvas(56, 92, 28, 80)
        i = int(t * n)
        if i < 5 and i != 3:
            k = [0, 0, 1, 1, 2][i]
            way = ways[k][:4] if i == 0 else ways[k]
            flash(c, way, [2.2, 4.2, 3.6, 0, 2.2][i], colors)
            if i:
                for arm in arms[k][:2 if i < 3 else 1]:
                    flash(c, arm, 1.9, colors)
        u = (t - .12) / .88
        if u > 0:
            for a, q, w in p:
                if w < u * 1.02 - .06:
                    continue
                b = a * TAU
                f = (3 + 15 * q) * smooth(0, .6, u)
                c.spark(math.cos(b) * f, math.sin(b) * f * .7 - 9 - 9 * u * q + 13 * u * u, ramp(sparks, q * .5 + u * .5), 4 if w > .4 + .6 * u else 3 if w > .7 else 1)
        return c.done()
    return frame


def blow(seed=4, n=8):
    """The war machine hits from afar: a broad flash falls aslant, tears the ground open and throws up glowing stones."""
    r = np.random.RandomState(seed)
    ways = [zigzag(r, (34, -96), (0, -2), 7, 6.5), zigzag(r, (30, -96), (0, -2), 7, 6.5)]
    arms = [[zigzag(r, w[k], (w[k][0] + m * r.uniform(12, 20), w[k][1] + r.uniform(14, 24)), 3, 3) for k, m in ((2, 1), (3, -1), (4, 1))] for w in ways]
    cracks = [zigzag(r, (0, 0), (math.cos(a) * q, math.sin(a) * q * .6), 3, 2.6) for a, q in ((.2, 26), (1.1, 20), (2.2, 22), (3.0, 27), (3.9, 18), (5.3, 19))]
    stones = r.rand(26, 4)
    p = r.rand(150, 3)

    def frame(t):
        c = Canvas(84, 116, 40, 100)
        i = int(t * n + .001)
        if i == 0:
            flash(c, ways[0][:5], 3.4, BLUE)
        if i in (1, 2, 3):
            way = ways[i % 2]
            for arm in arms[i % 2][:4 - i]:
                flash(c, arm, 2.4, BLUE)
            flash(c, way, [0, 5.6, 6.4, 3.0][i], BLUE if i < 3 else GOLD)
        if i >= 2:
            k = (0, 0, 1, 1, .85, .6, .4, .25)[i]
            for w in cracks:  # they cool down
                flash(c, w[:max(2, round(len(w) * min(1, k + .2)))], 2.6 * k + .8, GOLD if i < 4 else ((190, 60, 12), (255, 150, 30)))
        if i in (2, 3):
            q = (13, 8)[i - 2]
            c.blob(0, -5, q, (255, 196, 64, 255))
            c.blob(0, -5, q * .66, (255, 253, 224, 255))
        u = (i - 1.5) / (n - 2)
        if u > 0:
            for a, q, w, z in stones:
                b, f = a * TAU, (6 + 24 * q) * u ** .7
                h = 78 * (.4 + .6 * w) * u * (1 - u * .95)
                c.blob(math.cos(b) * f, math.sin(b) * f * .55 - h, 1.7 - .8 * u + z * .7, (*ramp([(255, 214, 90), (226, 96, 24), (92, 70, 62)], min(1, u * 1.1)), 255))
            for a, q, w in p:
                if w < u * 1.05 - .1:
                    continue
                b, f = a * TAU, (4 + 27 * q) * smooth(0, .7, u)
                c.spark(math.cos(b) * f, math.sin(b) * f * .55 - 4 - 16 * u * w, ramp([(255, 255, 255), (150, 214, 255), (52, 104, 226)], q * .4 + u * .6), 3 if w > .6 else 1)
        return c.done()
    return frame


def thor(seed=2, n=12):
    """Thor's hammer: it falls out of a flash, hits the house, and the ground bursts."""
    r = np.random.RandomState(seed)
    p = r.rand(520, 4)
    long = [zigzag(r, (r.uniform(-12, 12), -122), (0, -8), 8, 8.5) for _ in range(3)]
    arms = [[zigzag(r, w[k], (w[k][0] + s * r.uniform(17, 30), w[k][1] + r.uniform(18, 34)), 4, 4) for k, s in ((3, -1), (4, 1), (6, -1))] for w in long]
    crown = [zigzag(r, (math.cos(b) * 5, -8 + math.sin(b) * 3), (math.cos(b) * r.uniform(30, 42), -8 + math.sin(b) * 22), 4, 3.6) for b in np.arange(9) * TAU / 9 + .3]

    def hammer(c, x, y, a, k=1.0):
        ca, sa = math.cos(a), math.sin(a)
        q = lambda u, v: (x + (u * ca - v * sa) * k, y + (u * sa + v * ca) * k)
        rim = (34, 44, 72, 255)
        c.shape([q(-2.6, -29), q(2.6, -29), q(2.6, -4), q(-2.6, -4)], rim)
        c.shape([q(-1.4, -28), q(1.6, -28), q(1.6, -4), q(-1.4, -4)], (170, 96, 36, 255))
        for v in (-24, -18, -12):
            c.shape([q(-1.6, v), q(1.8, v - 2), q(1.8, v), q(-1.6, v + 2)], (255, 208, 70, 255))
        c.shape([q(-14, -6), q(-12.5, -8), q(12.5, -8), q(14, -6), q(14, 6), q(12.5, 8), q(-12.5, 8), q(-14, 6)], rim)
        c.shape([q(-12.6, -6.6), q(12.6, -6.6), q(12.6, 6.6), q(-12.6, 6.6)], (142, 164, 196, 255))
        c.shape([q(-12.6, -6.6), q(12.6, -6.6), q(10, -3), q(-10, -3)], (232, 242, 255, 255))
        c.shape([q(-12.6, 6.6), q(12.6, 6.6), q(10, 3.4), q(-10, 3.4)], (84, 102, 140, 255))
        for u in (-9.2, 7.6):
            c.shape([q(u, -6.6), q(u + 1.8, -6.6), q(u + 1.8, 6.6), q(u, 6.6)], (255, 200, 64, 255))
        c.shape([q(-3, 0), q(0, -3), q(3, 0), q(0, 3)], (120, 226, 255, 255))

    def frame(t):
        c = Canvas(104, 140, 52, 124)
        i = int(t * n + 1e-6)
        # the flash that shows its way, then the hammer in it
        if i < 7 and i != 5:
            k = (0, 0, 1, 1, 2, 2, 2)[i]
            way = long[k][:5] if i == 0 else long[k]
            flash(c, way, (2.6, 5.4, 4.6, 6.4, 5.6, 0, 3.0)[i], BLUE)
            for arm in arms[k][:(1, 3, 2, 3, 3, 0, 1)[i]]:
                flash(c, arm, 2.4 if i < 6 else 1.6, BLUE)
        if i in (1, 2, 3):
            y = (-92, -58, -22)[i - 1]
            for k, w in ((2, (74, 150, 255)), (1, (150, 210, 255))):
                c.line([(0, y - 26), (0, y - 26 - 15 * k)], 9 - 3 * k, (*w, 255))
            hammer(c, 0, y, (.42, .22, 0)[i - 1])
        u = (t - 3.6 / n) / (1 - 3.6 / n)
        if u > 0:
            if i in (4, 5, 6):
                for way in crown[::1 if i == 4 else 2]:
                    flash(c, way[:5 if i == 4 else 4], (3.4, 0, 2.4)[i - 4] or 2.8, BLUE if i % 2 == 0 else GOLD)
                size = (13, 10, 6)[i - 4]
                c.blob(0, -10, size, (255, 214, 70, 255))
                c.blob(0, -11, size * .66, (255, 255, 232, 255))
            for a, q, w, v in p:
                if w < u * 1.05 - .05:
                    continue
                b, s = a * TAU, smooth(0, .75, u)
                f = (6 + 40 * q) * s
                x = math.cos(b) * f
                y = math.sin(b) * f * .5 - 8 - (34 * v + 6) * (4 * s * (1 - s)) * .9
                col = ramp([(255, 255, 220), (255, 214, 50), (255, 116, 12), (128, 40, 20)], u * .7 + q * .3) if v > .3 else ramp([(236, 250, 255), (110, 190, 255), (50, 90, 220)], u)
                c.spark(x, y, col, 4 if w > .25 + .5 * u else 3 if w > .6 else 1)
        return c.done()
    return frame


def riches(seed=6):
    """Out of the mountain leaps what is in it: gold, ore, coloured stones."""
    r = np.random.RandomState(seed)
    p = r.rand(76, 5)
    hues = [((255, 246, 170), (255, 200, 30), (180, 104, 0)), ((255, 246, 170), (255, 200, 30), (180, 104, 0)), ((255, 170, 180), (236, 24, 50), (120, 0, 24)), ((180, 255, 200), (24, 200, 84), (0, 92, 44)),
            ((190, 214, 255), (50, 110, 250), (14, 34, 140)), ((224, 232, 240), (150, 164, 182), (74, 84, 104))]

    def frame(t):
        c = Canvas(84, 76, 42, 58)
        for a, q, w, v, z in p:
            u = (t - .26 * v) / .70
            if not 0 < u < 1:
                continue
            x = math.cos(a * TAU) * (6 + 28 * q) * u
            y = math.sin(a * TAU) * (6 + 28 * q) * u * .5 - (26 + 22 * z) * 4 * u * (1 - u) * .62
            light, mid, dark = hues[int(w * 5.99)]
            s = 1.3 + 1.1 * z
            c.shape([(x - s, y), (x, y - s * 1.25), (x + s, y), (x, y + s * 1.25)], (*mid, 255))
            c.shape([(x - s, y), (x, y - s * 1.25), (x, y)], (*light, 255))
            c.shape([(x + s, y), (x, y + s * 1.25), (x, y)], (*dark, 255))
            if (int(t * 24) + int(w * 50)) % 8 == 0:
                twinkle(c, x, y - 1, 2, (255, 255, 200))
        for a, q, w, v, z in p[:60]:  # dust where it breaks out
            if t < .7 and w > t:
                c.spark(math.cos(a * TAU) * 13 * (.3 + t) * q, math.sin(a * TAU) * 7 * (.3 + t) * q - 2 - 5 * z * t, ramp([(214, 200, 176), (134, 118, 98)], z), 2)
        return c.done(.36)
    return frame


def supplies(seed=8):
    """Bread falls out of a warm light before the mine."""
    r = np.random.RandomState(seed)
    glow = burst([(255, 255, 230), (255, 226, 120), (240, 160, 40)], seed, 150, 12, 16)

    def loaf(c, x, y, k, a):
        ca, sa = math.cos(a), math.sin(a)
        q = lambda u, v: (x + (u * ca - v * sa) * k, y + (u * sa + v * ca) * k)
        ring = lambda e, f: [q(e * math.cos(b), f * math.sin(b)) for b in np.arange(14) * TAU / 14]
        c.shape(ring(4.4, 2.9), (104, 52, 12, 255))
        c.shape(ring(3.6, 2.2), (232, 150, 52, 255))
        c.shape([q(-2.6, -1.4), q(2.0, -1.8), q(1.2, -.5), q(-2.4, -.3)], (255, 214, 130, 255))

    def frame(t):
        c = Canvas(44, 48, 22, 36)
        for i, (x, late) in enumerate(((-9, 0), (8, .10), (-1, .20))):
            u = (t - .12 - late) / .42
            if u > 0:
                y = -25 * (1 - min(u, 1) ** 2) - (3.0 * abs(math.sin((u - 1) * 5)) * math.exp(-3 * (u - 1)) if u > 1 else 0)
                if t < .93:
                    loaf(c, x, y - 1 + 2 * (i == 2), smooth(0, .35, u), .3 * (i - 1))
        front = c.done()
        behind = glow(min(1, t * 1.15))
        out = behind.copy()
        out[front[..., 3] > 0] = front[front[..., 3] > 0]
        return out
    return frame


def dove(c, x, y, side, beat, k=1.0, twig=False):
    """`side`: where it looks; `beat`: 0 to 1, a stroke of its wings."""
    q = lambda a, b: (x + side * a * k, y + b * k)
    lift = math.cos(beat * TAU)
    lift = math.copysign(max(abs(lift), .5), lift)
    ink, white, grey = (92, 112, 140, 255), (255, 255, 255, 255), (196, 210, 230, 255)
    far = [q(2, -.6), q(.5, -6.5 * lift - 1), q(-3.4, -8.5 * lift - .5), q(-2.4, -.4)]
    near = [q(2.4, 0), q(.2, -7.6 * lift), q(-4.8, -10.0 * lift), q(-3.0, .6)]
    for pts, color, rim in ((far, grey, .9), (near, white, 1.1)):
        if pts is near:
            c.line([q(-4.6, .6), q(2.4, .2)], 4.8 * k, ink)
            c.line([q(3.6, -1.6), q(3.7, -1.6)], 4.4 * k, ink)
            c.shape([q(-4, -.8), q(-9.4, -1.8), q(-9.4, 2.4), q(-4, 1.8)], ink)
            c.line([q(-4.0, .5), q(2.4, .2)], 3.0 * k, white)
            c.shape([q(-4, -.2), q(-8.4, -1.0), q(-8.4, 1.6), q(-4, 1.2)], grey)
            c.blob(*q(3.7, -1.6), 1.5 * k, white)
            c.line([q(5.4, -1.4), q(6.6, -1.0)], 1.2 * k, (255, 150, 40, 255))
            if twig:
                c.line([q(6.4, -1.6), q(7.4, 2.8)], .8 * k, (96, 70, 30, 255))
                for u, v in ((8.6, -.2), (5.8, 1.0), (8.9, 2.0), (6.6, 3.6)):
                    c.blob(*q(u, v), 1.15 * k, (52, 176, 44, 255))
        c.line(pts + pts[:1], 2 * rim * k, ink)
        c.shape(pts, color)


def sword(c, x, y, angle, k=1.0):
    """Its grip is at x, y; `angle` as on a clock's face, from the right over the top to the left."""
    a, b = math.cos(angle), -math.sin(angle)
    q = lambda u, v: (x + (a * u - b * v) * k, y + (b * u + a * v) * k)
    ink = (40, 48, 66, 255)
    c.line([q(-6, 0), q(24, 0)], 5.0 * k, ink)
    c.line([q(0, -5), q(0, 5)], 4.2 * k, ink)
    c.line([q(1, 0), q(21, 0)], 3.2 * k, (176, 192, 214, 255))
    c.shape([q(20, -1.6), q(25, 0), q(20, 1.6)], (176, 192, 214, 255))
    c.line([q(1, -.7), q(21, -.7)], 1.3 * k, (250, 253, 255, 255))
    c.line([q(-5, 0), q(-1, 0)], 2.2 * k, (134, 78, 34, 255))
    c.line([q(0, -4.4), q(0, 4.4)], 2.2 * k, (246, 194, 60, 255))
    c.blob(*q(-6, 0), 1.7 * k, (246, 194, 60, 255))


def doves(seed=13):
    """Two crossed swords fall apart and lie down, and a white dove with a green twig rises between them."""
    r = np.random.RandomState(seed)
    p = r.rand(40, 4)

    def frame(t):
        c = Canvas(76, 80, 38, 66)
        for a, q, w, v in p:  # light where they part, then petals
            u = (t - .26 - .3 * v) / .5
            if 0 < u < 1:
                x = math.cos(a * TAU) * (5 + 20 * q) * (.5 + .5 * min(1, u * 2)) + 2 * math.sin(u * 8 + w * 6)
                y = math.sin(a * TAU) * (4 + 7 * q) - (8 + 26 * w) * (1 - u) - 2
                c.spark(x, y, ramp([(255, 255, 255), (220, 246, 214), (150, 214, 150)], w), 1 + 2 * (u < .75 and w > .5))
        fall = smooth(.2, .52, t) ** 1.5
        k = min(1, .5 + t * 6) * (1 - smooth(.72, .9, t))
        if k > .1:
            for side in (1, -1):
                angle = math.radians(50 + (176 - 50) * fall)
                sword(c, side * -12, -5 + 4 * fall, angle if side > 0 else math.pi - angle, .92 * k)
        u = (t - .3) / .7
        if u > 0:
            e = u ** 1.3
            dove(c, -1 + 5 * math.sin(u * 3.2), -10 - 38 * e, 1, u * 4.0 + .5, .5 + 1.0 * min(1, u * 3) - .75 * smooth(.82, 1, u), True)
        return c.done(.4)
    return frame


# --- a net

ROPE2, DARK, LIGHT = (206, 150, 74), (84, 48, 16), (255, 236, 184)


def meshes(c, place, rows, around, front=False, rings=(-1,)):
    """Ropes aslant, as a net is knotted, and the rope with the weights around it. place(ring 0..1, angle) says where a knot
    is; `front`: only what is before the one it lies on."""
    ropes = []
    for i in range(around):
        for turn in (1, -1):
            ropes.append([(k / rows, (i + turn * k / 2) * TAU / around) for k in range(rows + 1)])
    for k in rings:
        ropes.append([((rows + 1 + k) / rows, i * TAU / around / 3) for i in range(3 * around + 1)])
    for off, col in (((1, 1), DARK), ((0, 0), None)):
        for rope in ropes:
            for (k, a), (l, b) in zip(rope, rope[1:]):
                if front and math.sin((a + b) / 2) < -.12:
                    continue
                p, q = place(k, a), place(l, b)
                lit = .5 - .5 * math.cos((a + b) / 2 - .7)  # from the left
                c.thread((p[0] + off[0], p[1] + off[1]), (q[0] + off[0], q[1] + off[1]), col or mix(LIGHT, ROPE2, 1 - lit))
    for i in range(around):
        x, y = place(1, i * TAU / around + (rows % 2) * math.pi / around)
        if front and math.sin(i * TAU / around) < -.12:
            continue
        c.spark(x, y, (38, 42, 52), 4)
        c.spark(x, y, (184, 194, 208), 1)


def thrown():
    """It turns and opens on its way."""
    def frame(t):
        c = Canvas(52, 44, 26, 22)
        open_ = 6 + 13 * smooth(0, .8, t)
        tilt = .58 + .10 * math.sin(t * TAU)
        spin = t * 2.4

        def place(k, a):
            r = open_ * k * (1 + .12 * math.sin(3 * a + t * 9) * k)
            # the weights run ahead, the middle hangs behind
            return math.cos(a + spin) * r, math.sin(a + spin) * r * tilt - 6.0 * (1 - k * k) * (.5 + .5 * t)
        meshes(c, place, 2 if t < .4 else 3, 5 if t < .2 else 7)
        return c.done()
    return frame


def caught(n=10):
    """Four pictures in which it falls over him, then six that go round: he tugs at it."""
    def frame(t):
        c = Canvas(48, 56, 24, 44)
        i = int(t * n + 1e-6)
        fall = min(1, (i + 1) / 4)
        tug = 0 if i < 4 else math.sin((i - 4) * TAU / 6)
        side = 0 if i < 4 else math.cos((i - 4) * TAU / 6)

        def place(k, a):
            # over head and shoulders, then down to the ground
            top = -27 - 12 * (1 - fall)
            wide = (4 + 11 * k) * (1 - fall) + (5.4 * min(1, k * 3.2) + 7.6 * smooth(.2, 1, k)) * fall
            hang = fall * k ** 1.2 * 27
            x = math.cos(a) * wide + 2.6 * tug * math.sin(math.pi * min(1, k * 1.3))
            if side * math.cos(a) > 0:  # an elbow
                x += 3.8 * side * math.sin(math.pi * k) ** 2
            return x, top + hang + math.sin(a) * wide * .46
        meshes(c, place, 4, 9, front=fall > .7)
        return c.done()
    return frame


def boulder(n=8):
    """The stone of a catapult: it turns in the air (first row); its shadow (second row)."""
    r = np.random.RandomState(12)
    lumps = [(v / np.linalg.norm(v), much) for v, much in zip(r.normal(size=(26, 3)), r.uniform(-.16, .12, 26))]
    grain = [(v / np.linalg.norm(v), k, p) for v, k, p in zip(r.normal(size=(12, 3)), r.uniform(5, 13, 12), r.uniform(0, TAU, 12))]
    size, middle, radius = 20, 10, 7.4
    q = (np.arange(size * TIMES) + .5) / TIMES - middle
    x, y = np.meshgrid(q, q)
    body, light = np.zeros((2, n, size, size, 4), np.uint8), np.array([-.55, -.62, .56])
    stops, colors = [0, .28, .55, .8, 1], np.array([(30, 28, 30), (84, 80, 78), (138, 132, 124), (196, 190, 176), (244, 240, 226)], float)
    for i in range(n):
        w = -i * TAU / n
        turn = np.array([[math.cos(w), -math.sin(w), 0], [math.sin(w), math.cos(w), 0], [0, 0, 1]]) @ np.array([[1, 0, 0], [0, .8, -.6], [0, .6, .8]])

        def far(p):
            """How far the stone reaches in a direction."""
            p = p @ turn
            out = np.full(p.shape[:-1], radius)
            for v, much in lumps:
                out += radius * much * np.exp((p @ v - 1) * 9)
            return out
        z = np.sqrt(np.maximum(0, radius ** 2 - x ** 2 - y ** 2))
        p = np.stack([x, y, z], -1) / np.maximum(np.sqrt(x ** 2 + y ** 2 + z ** 2), .01)[..., None]
        reach = far(p)
        inside = x ** 2 + y ** 2 < reach ** 2
        z = np.where(inside, np.sqrt(np.maximum(0, reach ** 2 - x ** 2 - y ** 2)), 0)
        gy, gx = np.gradient(z, 1 / TIMES)
        normal = np.stack([-gx, -gy, np.ones_like(z)], -1)
        normal /= np.linalg.norm(normal, axis=-1, keepdims=True)
        turned = p @ turn
        speckles = sum(np.sin(turned @ v * k + s) for v, k, s in grain) / 12
        shade = np.clip(.16 + .84 * np.maximum(0, normal @ light) + speckles * .42, 0, 1)
        rgb = np.stack([np.interp(shade, stops, colors[:, c]) for c in range(3)], -1)
        cover = inside.reshape(size, TIMES, size, TIMES).mean((1, 3))
        small = (rgb * inside[..., None]).reshape(size, TIMES, size, TIMES, 3).sum((1, 3)) / np.maximum(inside.reshape(size, TIMES, size, TIMES).sum((1, 3)), 1)[..., None]
        solid = cover > .5
        edge = solid & ~(np.roll(solid, 1, 0) & np.roll(solid, -1, 0) & np.roll(solid, 1, 1) & np.roll(solid, -1, 1))
        small[edge] *= .62
        body[0, i, solid] = np.concatenate([small, np.full((size, size, 1), 255)], -1)[solid].round()
    shadow = np.zeros((2, n, size, size), bool)
    shadow[1] = ((x / 7.6) ** 2 + (y / 4.2) ** 2 < 1).reshape(size, TIMES, size, TIMES).mean((1, 3)) > .5
    return body, shadow, (middle, middle)


# --- signs over the heads: as small as those of The Settlers III, drawn dot by dot

SIGNS = {
    "bloodlust": """
..######..
.###..##R.
###.wW##RR
##.wWWWoRR
##wWWWWob#
###WWWob##
#R##wob###
RRR#ob#W##
.R#ob#WWW.
..ob####..""",
    "fear": """
..######..
.##vVVv##.
##vVVVVv##
#vVVVVVVv#
#vk#VV#kv#
#vk#VV#kv#
##vVkkVv##
###vVVv###
.##VkkV##.
..######..""",
    "unseen": """
..######..
.##cCCc##.
##c####c##
##C#..#C##
#.c####c.#
##.CccC.##
###.##.###
##C#..#C##
.#c####c#.
..#c##c#..""",
}
INK = {"#": (0, 0, 0), "W": (255, 255, 255), "w": (176, 188, 202), "o": (196, 118, 48), "b": (116, 62, 20), "R": (232, 12, 20), "V": (232, 214, 255), "v": (150, 92, 220), "k": (44, 8, 74), "C": (214, 246, 255), "c": (92, 176, 232), ".": (20, 34, 66)}


def sign(name):
    rows = SIGNS[name].split()
    out = np.zeros((1, 1, 10, 10, 4), np.uint8)
    for y, row in enumerate(rows):
        for x, k in enumerate(row):
            corner = min(x, 9 - x) + min(y, 9 - y) < 2
            if not (corner and k == "."):
                out[0, 0, y, x] = (*INK[k], 255)
    return out


RED = [(255, 150, 90), (255, 34, 24), (206, 0, 10), (110, 0, 12)]
LILAC = [(250, 240, 255), (206, 150, 255), (142, 66, 236), (66, 14, 132)]
WAYS = dict(  # name: (frames, picture)
    bloodlust=(24, rising(RED, 11)), fear=(24, rising(LILAC, 12, down=True)), peace=(24, doves()), ranks=(18, promoted()), unseen=(24, vanish()), gates=(20, fortify()),
    mines=(20, supplies()), riches=(20, riches()), lightning=(12, struck(21, BLUE, [(255, 255, 255), (130, 206, 255), (40, 90, 220)])), punish=(12, struck(22, ((226, 20, 20), (255, 226, 190)), [(255, 240, 190), (255, 120, 20), (160, 10, 10)], 58)),
    wrath=(12, thor()), blow=(8, blow()), net=(8, thrown()), caught=(10, caught()))


def main(out, which):
    os.makedirs(out, exist_ok=True)
    for name, (n, frame) in WAYS.items():
        if which and name not in which:
            continue
        body = np.array([[frame(i / n if name in ("net", "caught", "wrath", "lightning", "punish", "blow") else i / (n - 1)) for i in range(n)]])
        point = {"wrath": (52, 124), "blow": (40, 100), "lightning": (28, 80), "punish": (28, 80), "net": (26, 22), "caught": (24, 44), "bloodlust": (46, 84), "fear": (46, 84), "peace": (38, 66), "ranks": (22, 50), "unseen": (38, 58), "gates": (34, 50),
                 "mines": (22, 36), "riches": (42, 58)}[name]
        np.savez_compressed(f"{out}/fx-{name}.npz", body=body, shadow=np.zeros(body.shape[:-1], bool), point=point)
        print(name, body.shape[1:4], int((body[..., 3] > 0).sum() / n), flush=True)
    if not which or "boulder" in which:
        body, shadow, point = boulder()
        np.savez_compressed(f"{out}/fx-boulder.npz", body=body, shadow=shadow, point=point)
    for name in SIGNS:
        np.savez_compressed(f"{out}/fx-sign-{name}.npz", body=sign(name), shadow=np.zeros((1, 1, 10, 10), bool), point=(5, 5))


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2:])
