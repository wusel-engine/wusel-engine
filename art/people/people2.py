# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""What the people of Widelands wear and carry that nobody in The Settlers II has: hats, aprons, baskets, tools.

    python3 people2.py OUT [NAME...]

They are drawn over the plain helper of that game, whose body, tunic and arms the engine takes from the player's own installation;
none of it is in these pictures. Everything is made of a few round bodies, lines and dots that hang on his head, his trunk or his
right hand, lit from the upper left. A sheet has eight steps across and twelve rows: the six directions (east, south-east, south-west,
west, north-west, north-east) of what lies over him, then the same of what lies behind him. NAME-dress.png is always worn,
NAME-tool.png only as long as he carries nothing else."""
import json
import math
import os
import sys
import numpy as np
from PIL import Image

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "buildings"))
from pixels import R, dice, pick

W, H, OX, OY, FINE = 40, 40, 20, 32, 4               # a cell, where the figure's point lies in it, samples across a pixel
FORWARD = [(1, 0), (.6, .8), (-.6, .8), (-1, 0), (-.6, -.8), (.6, -.8)]          # on the ground: right, towards us
LIGHT = np.array([-.6, .4, .69])
SIN, COS = .42, .9075                                 # we look down on them a little
# Where the helper has his head and hands, measured in the game.
HEAD, TRUNK = [0, 3, -2, 1, 1, 0], [-.2, 1.8, -1, 1.2, 1.4, -.6]
TOP = [[t - (s % 4 != low) for s in range(8)] for t, low in ((-18, 0), (-16, 0), (-16, 0), (-18, 0), (-17, 0), (-17, 1))]
HAND = [[(-4.5, -6.5), (-3.5, -6.5), (-1.5, -6.5), (3.5, -6.5), (4.3, -9), (3.5, -7.5), (-.8, -6.6), (-2.5, -6.5)],
        [(-3, -8), (-3, -8), (-1.8, -6.6), (.5, -6.5), (2.5, -5.5), (.5, -6.5), (-1.5, -6.5), (-2.5, -7.5)],
        [(-5.5, -5.5), (-5.5, -6.5), (-5.5, -6.5), (-5, -7.5), (-5, -8), (-5, -8), (-5.5, -6.5), (-5.5, -6.5)],
        [(5.3, -6.5), (4.3, -6.5), (2.3, -6.5), (-2.7, -6.5), (-3.5, -9), (-2.7, -7.5), (1.6, -6.6), (3.3, -6.5)],
        [(6.5, -5.5), (4.7, -7.5), (4.2, -8.5), (4.2, -9), (4.2, -9), (4.2, -9), (4.7, -8.5), (5.5, -6.5)],
        [(1, -5.7), (-.3, -5.5), (.8, -6.5), (2.7, -6.5), (3.7, -7.5), (4.5, -8.8), (5, -8.5), (2.9, -6.7)]]

SKIN, HAIR = R["tan"][3:], [(55, 7, 0), (91, 47, 19), (115, 71, 35)]
WHITE, CLOTH, STRAW, WOOD, LEATHER, STEEL, IRON = R["linen"][1:], R["plaster"][2:], R["straw"], R["wood"][:5], R["tan"][:5], R["steel"][1:], R["steel"][:5]
RED, GREEN, GREY, GOLD, ORANGE, BRICK = R["red"][1:7], R["leaf"], R["grey"][2:], R["gold"], R["orange"], R["copper"][:7]
BARK, OAKEN = R["bark"][:5], R["wood"]
SCARLET = [(91, 15, 7), (147, 27, 27), (195, 35, 35), (223, 99, 99)]
OLIVE, YELLOW, NIGHT = R["grass"], [(183, 139, 55), (219, 195, 87), (255, 219, 23), (255, 255, 127)], [(0, 0, 0), (35, 39, 35), (51, 51, 59), (71, 75, 83), (95, 99, 111)]
PURPLE = [(35, 39, 35), (71, 75, 83), (95, 67, 119), (123, 91, 155), (155, 119, 191)]


class Figure:
    """One layer of one step. Points are (forward, to his right, up), in pixels, from the middle of the head, trunk or hand."""

    def __init__(self, way, step):
        self.way, self.step = way, step
        self.cells = [np.zeros((H, W, 4), np.uint8) for _ in range(2)]      # over him, behind him
        self.depth = [np.full((H, W), -1e9) for _ in range(2)]
        top = TOP[way][step]
        self.at = dict(head=(HEAD[way], top + 3 - (way % 3 == 0)), trunk=(TRUNK[way], top + 10), hand=HAND[way][step])

    def basis(self):
        fx, fy = FORWARD[self.way]
        return np.array([[fx, fy, 0], [-fy, fx, 0], [0, 0, 1]], float)       # forward, right, up in the world

    def spot(self, on, p):
        """Where a point lies in the cell, and how near to us it is."""
        x, y, z = np.array(p, float) @ self.basis()
        ax, ay = self.at[on]
        return OX + ax + x, OY + ay + y * SIN - z * COS, y * COS + z * SIN

    def layer(self, on, p, behind):
        if behind is not None:
            return int(behind)
        return int(on == "trunk" and (np.array(p, float) @ self.basis())[1] < -1.5)

    def put(self, layer, x, y, rgb, depth):
        x, y = int(math.floor(x)), int(math.floor(y))
        if 0 <= x < W and 0 <= y < H and depth >= self.depth[layer][y, x]:
            self.cells[layer][y, x], self.depth[layer][y, x] = (*rgb, 255), depth

    def ball(self, on, p, size, ramp, light=0.0, keep=None, look=None, behind=None, seed=0, hollow=True):
        """An ellipsoid. `keep(f, r, u)`: which part of it is there; `look(f, r, u)`: lighter or darker."""
        basis, (ax, ay) = self.basis(), self.at[on]
        cx, cy, reach = *self.spot(on, p)[:2], max(size) + 1.5
        x0, x1, y0, y1 = max(0, int(cx - reach)), min(W, int(cx + reach) + 1), max(0, int(cy - reach)), min(H, int(cy + reach) + 1)
        gx, gy = np.meshgrid(np.arange(x0 * FINE, x1 * FINE) / FINE + .5 / FINE - OX - ax, np.arange(y0 * FINE, y1 * FINE) / FINE + .5 / FINE - OY - ay)
        start = np.stack([gx, gy * SIN, -gy * COS], -1) @ basis.T - np.array(p, float)       # on the plane through its middle
        ray = np.array([0, COS, SIN]) @ basis.T
        s, r = start / size, ray / size
        a, b, c = (r * r).sum(), (s * r).sum(-1), (s * s).sum(-1) - 1
        root = b * b - a * c
        t = (-b + np.sqrt(np.maximum(root, 0))) / a
        there = root > 0
        point = start + t[..., None] * ray
        if keep is not None:                         # what is cut away in front lets us see the inside
            ok = keep(*np.moveaxis(point, -1, 0))
            t2 = (-b - np.sqrt(np.maximum(root, 0))) / a
            inner = start + t2[..., None] * ray
            ok2 = keep(*np.moveaxis(inner, -1, 0))
            inside = there & ~ok & ok2
            there, t, point = there & (ok | ok2 & hollow), np.where(ok, t, t2), np.where(ok[..., None], point, inner)
        else:
            inside = np.zeros_like(there)
        normal = point / np.square(size)
        normal /= np.linalg.norm(normal, axis=-1, keepdims=True) + 1e-9
        tone = (normal @ basis @ LIGHT) * .5 + .45 + light
        tone = np.where(inside, .08, tone)
        if look is not None:
            tone = tone + look(*np.moveaxis(point, -1, 0))
        layer = self.layer(on, p, behind)
        near = t + self.spot(on, p)[2]
        for y in range(y0, y1):
            for x in range(x0, x1):
                cut = (slice((y - y0) * FINE, (y - y0 + 1) * FINE), slice((x - x0) * FINE, (x - x0 + 1) * FINE))
                mask = there[cut]
                if mask.sum() >= FINE * FINE * .45:
                    v = tone[cut][mask].mean() * len(ramp) + (dice(x - OX, y - self.at[on][1], seed + self.way) - .5) * .5
                    self.put(layer, x, y, pick(ramp, v), near[cut][mask].mean())

    def line(self, on, p, q, ramp, behind=None, near=.6):
        """A thin line, light where it begins on the upper left; `ramp` from dark to light."""
        a, b = self.spot(on, p), self.spot(on, q)
        n = max(1, math.ceil(max(abs(a[0] - b[0]), abs(a[1] - b[1]))))
        layer = self.layer(on, [(u + v) / 2 for u, v in zip(p, q)], behind)
        for i in range(n + 1):
            x, y, d = (u + (v - u) * i / n for u, v in zip(a, b))
            self.put(layer, x, y, pick(ramp, len(ramp) * (.75 - .5 * (i / n)) + (i % 3 == 0) * .4), d + near)

    def dot(self, on, p, rgb, behind=None, near=.8):
        x, y, d = self.spot(on, p)
        self.put(self.layer(on, p, behind), x, y, rgb, d + near)

    def mark(self, on, dx, dy, rgb, depth=9.0, layer=0):
        """A pixel so far right of and below the point it hangs on, from wherever he is seen."""
        x, y = self.at[on]
        self.put(layer, OX + x + dx + .01, OY + y + dy + .01, rgb, depth)

    def out(self):
        """To which side he holds something out; always the same while he walks."""
        return (1, -1, -1, -1, 1, 1)[self.way]

    def back(self):
        """On which side one sees what he carries over his shoulder."""
        return (-1, -1, 1, 1, 1, -1)[self.way]

    def drawing(self, on, x, y, rows, colours, depth=9.0):
        """A small thing, pixel by pixel; `x`, `y` is its middle."""
        for j, row in enumerate(rows):
            for i, c in enumerate(row):
                if c != ".":
                    self.mark(on, x + i - len(row) // 2, y + j - len(rows) // 2, colours[c], depth)

    # ---- on the head
    def hat(self, ramp, brim=5.0, high=3.0, wide=3.1, band=None, light=0.0):
        """It sits above the eyes."""
        self.ball("head", (-.3, 0, 2.5), (brim, brim, .55), ramp, light)
        self.ball("head", (-.3, 0, 2.6), (wide, wide, high), ramp, light + .1, keep=lambda f, r, u: u > 0)
        if band:
            self.ball("head", (-.3, 0, 2.6), (wide + .5, wide + .5, high), band, .05, keep=lambda f, r, u: (u > .3) & (u < 1.35), hollow=False)

    def cap(self, ramp, high=2.6, wide=3.5, light=.05):
        """Over the hair, lower at the back."""
        self.ball("head", (-.3, 0, 1.2), (wide, wide, high), ramp, light, keep=lambda f, r, u: u > .7 - np.clip(1.2 - f, 0, 3) * .8)

    def kerchief(self, ramp):
        self.cap(ramp, 2.5, 3.5)
        self.ball("head", (-3.8, .4, -.8), (1.0, 1.3, 1.7), ramp, -.1)

    def hood(self, ramp, high=3.0):
        self.ball("head", (-.7, 0, .6), (3.8, 3.8, high + .4), ramp, .0, keep=lambda f, r, u: (f < .4) | (u > 1.4), hollow=False)

    def bun(self, ramp=HAIR):
        self.ball("head", (-3.2, 0, 1.6), (1.8, 1.8, 1.8), ramp, .1)

    # ---- on the trunk
    def basket(self, load=None, ramp=STRAW, size=1.0):
        """On his back, with what is in it on top."""
        weave = lambda f, r, u: np.where((np.floor(u) + np.floor((f + r) * .8)) % 2 > 0, .13, -.13)
        self.ball("trunk", (-4.6, 0, 1.4), (2.6 * size, 3.3 * size, 5.2 * size), ramp, .05, keep=lambda f, r, u: u < 1.4, look=weave)
        if load:
            for n in range(16):
                a, d = 2 * math.pi * n / 16 * 2.6, (n % 4 + .6) / 4.2
                self.dot("trunk", (-4.6 + math.cos(a) * d * 2.1, math.sin(a) * d * 2.8, 3 + (1 - d) * 1.7), load[n % len(load)], near=1.4)

    def strap(self, ramp=LEATHER):
        for side in (-2, 2):
            self.line("trunk", (2.6, side, 3.4), (2.9, side, 0), ramp)

    def apron(self, ramp, low=-4.6, high=2.0, wide=2.6):
        """Before his trunk; seen from behind only its strings. It leaves out where his arm swings before it."""
        fy = FORWARD[self.way][1]
        if fy < 0:
            for r in range(-3, 4):
                self.dot("trunk", (-2.8, r, -1), pick(ramp, len(ramp) * .6))
            return
        hand, sx = self.at["hand"], self.at["trunk"][0] + (-2 if fy else 0)
        shoulder = (sx, self.at["trunk"][1] - 2.5)
        for u in np.arange(low, high + .01, .5):
            for r in np.arange(-wide, wide + .01, .5):
                x, y, d = self.spot("trunk", (3.0 - .1 * r * r + (.4 if u < -2 else 0), r * (1 + (u < -2) * .15), u))
                px, py = math.floor(x) + .5 - OX, math.floor(y) + .5 - OY
                (ax, ay), (bx, by) = shoulder, hand
                t = max(0, min(1, ((px - ax) * (bx - ax) + (py - ay) * (by - ay)) / ((bx - ax) ** 2 + (by - ay) ** 2 + 1e-9)))
                if fy >= 0 and math.hypot(px - ax - t * (bx - ax), py - ay - t * (by - ay)) < 1.35:
                    continue
                self.put(0, x, y, pick(ramp, len(ramp) * (.62 - (x - OX - self.at["trunk"][0]) * .07 + u * .03)), d + 2)

    def skirt(self, ramp):
        """From the belt to the shoes, wider below; his arm swings before it."""
        tx, ty = self.at["trunk"]
        hx, hy = self.at["hand"]
        for y in range(9):
            wide = 2.6 + y * .22
            for x in range(-5, 6):
                if abs(x - .2) > wide:
                    continue
                px, py = tx + x, ty + 1.5 + y
                t = max(0, min(1, ((px - tx) * (hx - tx) + (py - ty + 2.5) * (hy - ty + 2.5)) / ((hx - tx) ** 2 + (hy - ty + 2.5) ** 2 + 1e-9)))
                if FORWARD[self.way][1] >= 0 and math.hypot(px - tx - t * (hx - tx), py - ty + 2.5 - t * (hy - ty + 2.5)) < 1.3:
                    continue
                fold = ((x + y // 4 + self.step // 2) % 3 == 0) * .22
                self.put(0, OX + px + .01, OY + py + .01, pick(ramp, len(ramp) * (.72 - (x + 4) * .07 - fold)), 1.5)

    def pouch(self, ramp=LEATHER):
        self.ball("trunk", (.2, 3.3, -2.4), (1.7, 1.0, 1.8), ramp, .1)

    # ---- in the hand
    def staff(self, up=11, down=6, ramp=WOOD, lean=.06):
        self.line("hand", (up * lean, 0, up), (-down * lean, 0, -down), ramp)
        self.dot("hand", (0, 0, 0), SKIN[2], near=1.5)
        self.dot("hand", (0, 0, 1), SKIN[1], near=1.5)
        return (up * lean, 0, up)


# ---- the trades: what they wear, what they have in the hand
def headband(f, ramp):
    f.ball("head", (-.2, 0, 1.9), (3.6, 3.6, 3), ramp, .1, keep=lambda a, r, u: (u > -.5) & (u < .7), hollow=False)


def reed_farmer(f, tool):
    if not tool:
        return f.hat(STRAW, 5.2, 2.6, band=GREEN)
    for n in range(7):                               # a bundle of reed on his back
        r, lean = (n - 3) * .8, (n - 3) * .5
        f.line("trunk", (-4.2 - n % 2 * .8, r * .6 + lean, 10 + n % 3), (-3.8 - n % 2 * .8, r * .7, -4), R["grass"][2:6] if n % 3 else STRAW[2:6])
    for r in (-2, -1, 0, 1, 2):
        f.dot("trunk", (-5, r, 2), LEATHER[1], near=1.6)
    sickle(f)


def sickle(f):
    f.line("hand", (0, 0, 0), (1.5, 0, 1), WOOD)
    for a in range(0, 200, 25):
        t = math.radians(a - 60)
        f.dot("hand", (3.4 + math.cos(t) * 2.4, 0, 3 + math.sin(t) * 2.6), STEEL[min(6, 2 + a // 40)])


def gardener(f, tool):
    if not tool:
        f.hat(GREEN, 4.6, 2.8, band=STRAW)
        return f.apron(OLIVE[1:6])
    top = f.staff(12, 6)
    for r in range(-3, 4):                           # a rake
        f.dot("hand", (top[0], r * .9, 12), IRON[3])
        if r % 2:
            f.dot("hand", (top[0] + .8, r * .9, 13), IRON[4])


def berry_farmer(f, tool):
    if not tool:
        return f.kerchief(SCARLET)
    f.basket([(195, 35, 35), (147, 27, 27), (0, 91, 163), (223, 99, 99)])


def cassava_farmer(f, tool):
    if not tool:
        return f.hat(BARK, 4.8, 2.4, band=ORANGE)
    f.basket([(159, 99, 71), (183, 131, 99), (111, 47, 31), (207, 163, 127)])
    top = f.staff(11, 5)
    f.line("hand", (top[0], 0, 11), (top[0] + 3.4, 0, 9.4), STEEL)     # a hoe
    f.line("hand", (top[0], 0, 10), (top[0] + 3.0, 0, 8.6), IRON)


def cocoa_farmer(f, tool):
    if not tool:
        return f.hat(STRAW, 5.4, 2.2, band=SCARLET)
    f.basket([(219, 127, 43), (243, 235, 111), (195, 35, 35), (187, 99, 19)])
    top = f.staff(14, 6)
    for x, u in ((1, 14.6), (2, 14.2), (2.6, 13.2), (2.2, 12.2)):     # a knife on a pole
        f.dot("hand", (top[0] + x, 0, u), STEEL[5 if u > 14 else 3])


def blackroot_farmer(f, tool):
    if not tool:
        return f.hat(NIGHT[1:], 4.8, 3.0, band=PURPLE[1:4])
    f.basket([(35, 39, 35), (71, 75, 83), (95, 67, 119), (0, 0, 0)])
    top = f.staff(10, 6)
    for r in (-1.6, 0, 1.6):                         # a fork
        f.line("hand", (top[0], r, 13.6), (top[0], r, 10.6), STEEL)
    f.line("hand", (top[0], -1.6, 10.4), (top[0], 1.6, 10.4), IRON)


def fruit_collector(f, tool):
    if not tool:
        return f.kerchief(ORANGE)
    f.ball("hand", (0, .6, -2.2), (2.8, 2.8, 2.6), STRAW, .05, keep=lambda a, r, u: u < .6)    # a basket at his arm
    for n, rgb in enumerate(((195, 35, 35), (251, 159, 75), (115, 183, 63), (243, 235, 111), (195, 35, 35), (147, 27, 27))):
        f.dot("hand", (math.cos(n * 2.2) * 1.7, .6 + math.sin(n * 2.2) * 1.7, -1.2), rgb, near=2)


LIANA = [(47, 91, 7), (71, 83, 47), (103, 103, 0), (139, 179, 43)]


def liana_cutter(f, tool):
    if not tool:
        return f.kerchief(GREEN)
    for ring, tint in ((3.3, 0), (2.3, 2)):          # lianas in rings on his back
        for a in range(0, 360, 14):
            t = math.radians(a)
            f.dot("trunk", (-4.4 - tint * .2, math.cos(t) * ring, math.sin(t) * ring * 1.35 + 1), LIANA[1 + tint // 2 + (a // 42) % 2], near=1)
            f.dot("trunk", (-3.6 - tint * .2, math.cos(t) * ring, math.sin(t) * ring * 1.35 + 1), LIANA[0], near=.5)
    for r in (-1, 0, 1):
        f.dot("trunk", (-5, r, 5), LEATHER[1], near=2)
    side = f.out()                                   # a broad knife
    for n, (dx, dy, c) in enumerate(((0, 0, WOOD[2]), (0, -1, WOOD[3]), (1, -2, STEEL[5]), (1, -3, STEEL[6]), (2, -4, STEEL[6]), (2, -5, STEEL[6]), (3, -6, STEEL[5]),
                                     (2, -2, STEEL[2]), (2, -3, STEEL[3]), (3, -4, STEEL[3]), (3, -5, STEEL[3]), (4, -6, STEEL[2]))):
        f.mark("hand", side * dx, dy, c)


def spade(f, up=9.0, blade=STEEL):
    top = f.staff(up, 7)
    f.ball("hand", (top[0] + .2, 0, up + 2.6), (.9, 2.1, 3), blade, .1)


def claydigger(f, tool):
    if not tool:
        f.cap(RED[:4], 2.8)
        return f.apron(BRICK[1:])
    f.basket([BRICK[3], BRICK[4], BRICK[5], BRICK[2]])
    spade(f, 9)


def diker(f, tool):
    if not tool:
        f.hat(YELLOW, 4.6, 2.8)                      # a hat against rain, long at the back
        return f.ball("head", (-3.2, 0, 1), (2.2, 3.4, 1.8), YELLOW, -.15)
    oak = R["wood"]                                  # a big mallet for the stakes
    f.drawing("hand", f.out(), -5, (".aabbbc", "aabbbcd", "abbbccd", ".bccdd.", "...ss..", "...st..", "...ss..", "...st..", "...ss..", "...st..", "...ss..", "...st..", "...t..."),
              dict(a=oak[7], b=oak[5], c=oak[3], d=oak[1], s=BRICK[5], t=BRICK[3]))
    f.mark("hand", 0, 0, SKIN[2])


def gamekeeper(f, tool):
    if not tool:
        f.hat(OLIVE[:5], 4.4, 3.2, band=LEATHER)
        return f.line("head", (-2.6, 2.2, 7.6), (-.6, 3, 3.4), WHITE)
    f.staff(9, 6)
    f.pouch()


def wilderness_keeper(f, tool):
    if not tool:
        headband(f, SCARLET)
        for r, rgb in ((-1.4, WHITE), (0, ORANGE), (1.4, GREEN[1:])):
            f.line("head", (-2.2, r * 1.5, 8.4 - abs(r)), (-2.6, r, 2.2), rgb)
        return None
    rows = (".h.g...", ".h.g...", ".ahg...", ".ahg...", "ahhh...", "hehhg..", "phhhg..", ".wwhhg.", ".whhhhg", ".whahhg", ".wwhhgW", "..ggdd.")       # he takes a hare out into the wild
    f.drawing("hand", f.out() * 2, -5, rows if f.out() < 0 else tuple(r[::-1] for r in rows),
              dict(h=BRICK[4], a=BRICK[6], g=BRICK[2], d=BRICK[1], p=RED[5], w=WHITE[1], W=WHITE[4], e=NIGHT[0]))
    f.mark("hand", 0, 0, SKIN[2]), f.mark("hand", f.out(), 0, SKIN[1])


def fishbreeder(f, tool):
    if not tool:
        return f.hat(R["water"][:5], 4.2, 2.6, band=WHITE)
    oak, sea = R["wood"], R["water"]
    f.drawing("hand", f.out(), 1, ("..S.S..", "...S...", "..SSs..", "hwSEsWh", "bbtbtbd", "htbtbtd", ".btbtd.", ".hbtbd."),    # a fish leaps in his tub
              dict(S=STEEL[5], s=STEEL[3], E=NIGHT[1], w=sea[5], W=sea[4], h=oak[5], b=oak[4], t=oak[3], d=oak[1]))


def beekeeper(f, tool):
    if not tool:
        way = f.way                                  # a veil hangs from the brim, open enough to see his eyes
        f.ball("head", (0, 0, -.4), (3.9, 3.9, 4), GREY[1:7], .05, keep=lambda a, r, u: ((a < 1.2) | (u < -1.4)) & (u < 2.6), hollow=False)
        return f.hat(STRAW, 5.4, 2.4, band=WHITE)
    side = (-1, -1, -1, 1, 1, 1)[f.way]              # a hive of straw under his arm
    f.ball("hand", (.2, .6, .2), (2.9, 2.9, 3.8), STRAW[1:7], .08, keep=lambda a, r, u: u > -2, look=lambda a, r, u: np.where(np.floor(u + .5) % 2 == 0, .12, -.12), hollow=False)
    f.mark("hand", 0, 1, NIGHT[1]), f.mark("hand", 1, 1, NIGHT[1])
    for dx, dy in ((4, -4), (2, -6), (5, -7)):       # bees
        f.mark("hand", side * dx, dy, YELLOW[2]), f.mark("hand", side * dx + 1, dy, NIGHT[1])


def shepherd(f, tool):
    if not tool:
        f.cap(R["linen"][:5], 3.2, 3.8)
        return f.pouch()
    top = f.staff(12, 6)
    for a in range(0, 230, 25):                      # the crook
        t = math.radians(a)
        f.dot("hand", (top[0] + 1.8 - math.cos(t) * 1.8, 0, 12.4 + math.sin(t) * 1.9), WOOD[4 if a < 120 else 2])


def recruit(f, tool):
    if not tool:
        f.cap(LEATHER, 2.6)
        return f.ball("head", (-.2, 0, 1.5), (3.8, 3.8, 3), IRON, .1, keep=lambda a, r, u: (u > -.5) & (u < .5), hollow=False)
    boss = lambda a, r, u: np.where(np.hypot(r, u) < 1.1, .45, np.where(np.hypot(r, u) > 3, -.3, np.where(np.abs(r) < .6, .15, 0)))
    f.ball("trunk", (-4, 0, .6), (1.3, 4, 4.2), RED[1:], .1, look=boss)
    f.staff(13, 6)
    for u, dx in ((13, 0), (14, 0), (15, 0), (12.6, 1), (12.6, -1)):     # a spear without its iron: a rag around the end
        f.dot("hand", (u * .06, dx, u), WHITE[2 + (dx <= 0)], near=1)


def trainer(f, tool):
    if not tool:
        f.cap(STEEL, 2.8)
        for n in range(6):                           # a crest
            f.dot("head", (2.2 - n, 0, 4.6 - (n - 2) ** 2 * .14), SCARLET[1 + (n < 3)], near=3)
            f.dot("head", (1.8 - n, 0, 5.4 - (n - 2) ** 2 * .14), SCARLET[2 + (n < 2)], near=3)
        return f.ball("trunk", (-2.9, 0, -.6), (1.1, 3.3, 4.8), SCARLET, .1)
    f.line("hand", (.6, 0, 1.6), (3, 0, 9.6), STEEL[3:]), f.line("hand", (1.6, 0, 1.6), (3.8, 0, 9), IRON)
    f.line("hand", (-.8, 0, 2.6), (2.6, 0, 1.2), GOLD)


def weaver(f, tool):
    if not tool:
        return f.cap(R["linen"][1:], 2.2)
    f.drawing("hand", f.out() * 2, -4, ("T.....t", "TtTtTtt", "T.w.w.t", "Tw.w.wt", "TabcabT", "TbcabcT", "TcabcaT", "TtTtTtt", "T.....t"),       # a small loom with cloth
              dict(a=PURPLE[4], b=PURPLE[3], c=RED[4], w=WHITE[3], t=R["wood"][2], T=BRICK[5]))
    f.mark("hand", 0, 0, SKIN[2])


def reel(f, thread):
    """A big reel of thread with a needle in it."""
    f.drawing("hand", f.out() * 2, -1, ("TTTTTTT", ".rRSRr.", ".SRrRd.", ".rRSRr.", ".SRrRd.", ".rRSRr.", "tTTTTTt", "..S....", "..S....", "...S..."),
              dict(T=OAKEN[5], t=OAKEN[3], r=thread[1], R=thread[2], S=thread[3], d=thread[0]))
    f.mark("hand", f.out() * 2, -9, STEEL[6]), f.mark("hand", f.out() * 2, -8, STEEL[6]), f.mark("hand", f.out() * 2, -7, STEEL[4])
    f.mark("hand", 0, 0, SKIN[2])


def seamstress(f, tool):
    if not tool:
        f.bun()
        return f.apron(WHITE)
    reel(f, SCARLET)


def seamstress_master(f, tool):
    if not tool:
        f.kerchief(SCARLET)
        return f.apron(WHITE)
    reel(f, GOLD)


def dressmaker(f, tool):
    if not tool:
        f.kerchief(PURPLE)
        return f.apron(CLOTH[1:])
    f.drawing("hand", f.out() * 3, -2, ("..kkk..", ".p.k.p.", "pPpPpPd", "p.pPp.d", "..pPd..", "..yYy..", "..pPp..", ".pPpPd.", ".pPpPd.", "pPpPpPd", "pPpPpPd", "wWwWwWw"),
              dict(k=WOOD[2], p=PURPLE[3], P=PURPLE[4], d=PURPLE[2], y=GOLD[1], Y=GOLD[3], w=WHITE[2], W=WHITE[4]))        # a gown on its hanger
    f.mark("hand", 0, 0, SKIN[2]), f.mark("hand", f.out(), 0, SKIN[1])


def innkeeper(f, tool):
    if not tool:
        f.cap(SCARLET, 1.9)
        return f.apron(WHITE, -5.4)
    side, oak = f.out(), R["wood"]                   # a mug that runs over
    f.drawing("hand", side, -1, (".wWw.", "wWWWw", "hbtbd", "hbtbd", "hbtbd", ".hbd."), dict(w=WHITE[2], W=WHITE[4], h=oak[5], b=oak[4], t=oak[3], d=oak[1]))
    f.mark("hand", side * 4, -1, IRON[2]), f.mark("hand", side * 4, 0, IRON[1])


def landlady(f, tool):
    if not tool:
        f.cap(WHITE, 3, 3.9)
        f.bun()
        f.skirt(ORANGE[:4])
        return f.apron(WHITE, -6.4, 0)
    f.drawing("hand", f.out() * 2, -3, ("..rRr..w", ".rRSRr.W", "rRRRrdwW", "TTTTTTTT", ".tttttt."),       # a tray with a roast and a jug
              dict(r=RED[2], R=RED[4], S=RED[5], d=RED[1], w=WHITE[1], W=WHITE[3], T=R["wood"][5], t=R["wood"][2]))
    f.mark("hand", 0, 0, SKIN[2]), f.mark("hand", f.out(), 0, SKIN[2])


def cook(f, tool):
    if not tool:
        f.ball("head", (-.3, 0, 2.6), (3.1, 3.1, 1.8), WHITE, 0, keep=lambda a, r, u: u > -.8)
        f.ball("head", (-.5, 0, 5.4), (3.7, 3.7, 2.4), WHITE, .1)
        return f.apron(WHITE, -5.4)
    f.line("hand", (1.6, 0, 6.4), (-.4, 0, -1), IRON)                  # a ladle
    f.ball("hand", (2.4, 0, 7.4), (1.7, 1.7, 1.3), STEEL, .1)


def smoker(f, tool):
    if not tool:
        f.cap(NIGHT, 2.4)
        return f.apron(LEATHER)
    side = f.back()
    for n in range(17):                              # a pole over his shoulder with smoked fish at its end
        f.mark("trunk", side * (n * .8 - 3), -n * .4, WOOD[3 if n % 3 else 1], 5)
    for x in (3, 6, 9):
        f.drawing("trunk", side * x, -x * .5 + 2, ("oO", "OY", "OY", "oO", ".o", "oO") if x < 9 else ("Oo", "Yd", "Od", "od", ".d", "od"),
                  dict(o=ORANGE[0], O=ORANGE[1], Y=GOLD[2], d=LEATHER[1]))


def lime_burner(f, tool):
    if not tool:
        f.kerchief(CLOTH)
        return f.apron(CLOTH[1:])
    f.drawing("trunk", f.back() * 5, -1, ("..wW.w..", ".wWWwWe.", "wWeWWwWe", "tttttttt", "TTtTTtTd", ".TtTTtd.", ".tTtTtd.", "..tttd.."),    # a hod full of white lumps
              dict(w=WHITE[2], W=WHITE[4], e=WHITE[0], t=R["wood"][3], T=R["wood"][5], d=R["wood"][1]), 1)


def brickmaker(f, tool):
    if not tool:
        f.cap(GREY, 2.0)
        return f.apron(BRICK[1:])
    side = f.back()                                  # a board full of bricks on his shoulder
    f.drawing("trunk", side * 5, -7, (".RRSjRRr", ".rrrjrrr", "RRjRRSjR", "rrjrrrjr", "RRSjRRRj", "rrrjrrrj", "TTTTTTTT", "..t..t.."),
              dict(R=RED[4], S=RED[5], r=RED[2], j=R["red"][0], T=OAKEN[5], t=OAKEN[2]), 3 if FORWARD[f.way][1] < .5 else 1)


def gold_smelter(f, tool):
    if not tool:
        f.kerchief(ORANGE[:4])
        return f.apron(LEATHER)
    side = f.out()
    for n in range(7):                               # long tongs with a crucible that glows
        f.mark("hand", side * n, .5 - .3 * n, IRON[1 + n % 2])
    f.drawing("hand", side * 7, -2, ("yYYy", "oYYo", "iiii", "kiik", ".kk."), dict(y=GOLD[2], Y=GOLD[3], o=ORANGE[3], i=IRON[2], k=IRON[0]), 10)


def stone_carver(f, tool):
    if not tool:
        headband(f, WHITE)
        return f.apron(CLOTH[1:])
    f.line("hand", (.4, 0, 4), (0, 0, -2), WOOD)     # a heavy mallet
    f.ball("hand", (.4, 0, 6), (1.8, 2.8, 2.1), R["wood"][2:8], .1, look=lambda a, r, u: np.where(np.abs(np.abs(r) - 1.8) < .5, -.3, 0))
    f.mark("hand", 0, 0, SKIN[2])
    f.ball("trunk", (-4.4, 0, 1), (2.2, 3, 2.9), GREY, .08)              # a block on his back
    f.line("trunk", (-6.4, -3, 1.4), (-6.4, 3, 1.4), LEATHER, near=2)


def armorsmith(f, tool):
    if not tool:
        f.kerchief(RED[:4])
        return f.apron(LEATHER)
    f.ball("trunk", (-4, 0, 1), (1.9, 3.6, 4.4), STEEL, .05, look=lambda a, r, u: np.where(np.abs(r) < .5, .15, np.where(np.abs(u + 1.4) < .4, -.3, 0)))   # a breastplate
    f.line("hand", (.6, 0, 5.4), (0, 0, -1.4), WOOD)
    f.ball("hand", (.8, 0, 6.2), (2, 1.2, 1.2), IRON, .1)


def helmsmith(f, tool):
    if not tool:
        headband(f, LEATHER)
        return f.apron(LEATHER)
    f.drawing("hand", f.out(), -1, ("...r..", ".rRR..", ".sSss.", "sSSsmd", "sSkkkk", "sSmkmd", "smm.dd"),
              dict(r=SCARLET[1], R=SCARLET[2], s=STEEL[3], S=STEEL[6], m=STEEL[2], d=IRON[1], k=NIGHT[1]))


def spiderbreeder(f, tool):
    if not tool:
        return f.hood(NIGHT, 3.2)
    f.drawing("hand", f.out(), 2, ("..b..", ".b.b.", "bbbbbbb", "bwkwkwd", "bwwkwwd", "bkkkkkd", "bwkwkwd", "ddddddd"),      # a cage with a spider in its web
              dict(b=R["wood"][3], d=R["wood"][1], w=WHITE[1], k=NIGHT[0]))


def cattlebreeder(f, tool):
    if not tool:
        return f.hat(LEATHER, 5.6, 2.6, band=WHITE)
    f.staff(9, 6)
    f.ball("hand", (1.2, .4, -2.4), (1.4, 1.4, 1.5), GOLD, .1)           # a bell


def horsebreeder(f, tool):
    if not tool:
        f.hat(NIGHT, 3.8, 3.4, band=SCARLET)
        return f.pouch()
    for a in range(0, 360, 20):                      # a rope in rings
        t = math.radians(a)
        f.dot("hand", (math.cos(t) * 2.4 + .4, .6, math.sin(t) * 3 - 2), STRAW[3 + (a // 20) % 4])
        f.dot("hand", (math.cos(t) * 1.6 + .4, 1, math.sin(t) * 2.2 - 2.2), STRAW[1 + (a // 20) % 4])


def reindeer_breeder(f, tool):
    if not tool:
        f.cap(R["water"][:4], 3.2, 3.4)
        f.ball("head", (-.2, 0, 1.9), (4, 4, 3), WHITE, 0, keep=lambda a, r, u: (u > -.6) & (u < .8), hollow=False)
        return f.ball("head", (-.3, 0, 5.4), (1.2, 1.2, 1.2), WHITE, .1)
    f.staff(8, 6)
    f.drawing("hand", 0, -10, ("a.a...b.b", "a.a...b.b", "aa.a.b.bb", ".aaa.bbb.", "...aab...", "....b...."), dict(a=WHITE[3], b=WHITE[1]))    # with antlers at its end


def tapir_breeder(f, tool):
    if not tool:
        headband(f, GREEN)
        return f.line("head", (-3.4, 0, 7), (-3, 0, 2.4), ORANGE)
    g = GREEN                                        # a big bundle of fodder
    f.drawing("hand", f.out() * 2, 0, (".a.b.a..", "a.bab.b.", ".babcba.", "babcbcbc", "..bcbd..", "..ooo...", "..cbd...", ".cb.dc..", "c..d..d."),
              dict(a=g[5], b=g[4], c=g[2], d=g[1], o=ORANGE[3]))


PEOPLE = {n.__name__: n for n in (
    reed_farmer, gardener, berry_farmer, cassava_farmer, cocoa_farmer, blackroot_farmer, fruit_collector, liana_cutter, claydigger, diker, gamekeeper,
    wilderness_keeper, fishbreeder, beekeeper, shepherd, spiderbreeder, cattlebreeder, horsebreeder, reindeer_breeder, tapir_breeder, recruit, trainer,
    weaver, seamstress, seamstress_master, dressmaker, innkeeper, landlady, cook, smoker, lime_burner, brickmaker, gold_smelter, stone_carver, armorsmith,
    helmsmith)}


def sheet(paint, tool):
    out = np.zeros((12 * H, 8 * W, 4), np.uint8)
    for way in range(6):
        for step in range(8):
            f = Figure(way, step)
            paint(f, tool)
            for layer in (0, 1):
                out[(way + layer * 6) * H:(way + layer * 6 + 1) * H, step * W:(step + 1) * W] = f.cells[layer]
    return Image.fromarray(out)


if __name__ == "__main__":
    os.makedirs(sys.argv[1], exist_ok=True)
    for name in sys.argv[2:] or PEOPLE:
        for tool in (False, True):
            sheet(PEOPLE[name], tool).save(os.path.join(sys.argv[1], f"{name}-{'tool' if tool else 'dress'}.png"), optimize=True)
        print(name)
