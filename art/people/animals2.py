# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The pack animals of Widelands in the manner of The Settlers II: ox, horse, reindeer, tapir.

    python3 animals2.py OUT [NAME...]

Body, neck, head and legs are round bodies and lines, as in `people2.py`. A sheet has eight steps across and six rows, the directions in
the order east, south-east, south-west, west, north-west, north-east. What an animal carries stands in its basket,
at the point `load`, seen from its own."""
import json
import math
import os
import sys
import numpy as np
from PIL import Image
from people2 import H, NIGHT, OX, OY, R, W, WHITE, Figure

FORWARD = [(1, 0), (.74, .67), (-.74, .67), (-1, 0), (-.74, -.67), (.74, -.67)]     # a little more from the side than the people
BROWN = [(0, 0, 0), (55, 7, 0), (91, 47, 19), (111, 47, 31), (135, 71, 51), (159, 99, 71), (183, 131, 99)]
TAPIR = [(0, 0, 0), (47, 39, 35), (67, 47, 15), (103, 71, 55), (127, 91, 71), (159, 123, 99), (179, 143, 115)]
PALE = [(0, 0, 0), (91, 67, 31), (119, 91, 51), (167, 131, 83), (195, 159, 67)]      # baskets, black inside
HORN = [(91, 67, 31), (143, 111, 91), (183, 159, 123), (199, 171, 135), (223, 199, 175)]
DARK = [(0, 0, 0), (55, 39, 11), (91, 47, 19), (91, 67, 31), (139, 99, 55)]
# for each leg where it is joined and when it is lifted
LEGS = ((1, 1, 0), (-1, 1, .75), (1, -1, .5), (-1, -1, .25))

SHADES = sorted({tuple(c) for ramp in R.values() for c in ramp if c != (75, 67, 59)} | {*NIGHT, *BROWN, *TAPIR, *HORN, *PALE, *DARK})


class Animal(Figure):
    def __init__(self, way, step):
        super().__init__(way, step)
        self.nod = (0, 0, 1, 1)[step % 4] * .5
        self.at = dict(ground=(0, 0), body=(0, self.nod))

    def basis(self):
        fx, fy = FORWARD[self.way]
        return np.array([[fx, fy, 0], [-fy, fx, 0], [0, 0, 1]], float)

    def edges(self):
        """What lies clearly behind something else is darker beside it, or a head would vanish before its own body."""
        cell, depth = self.cells[0], self.depth[0]
        there, dark = cell[..., 3] > 0, []
        for y in range(1, H - 1):
            for x in range(1, W - 1):
                if there[y, x] and any(there[b, a] and depth[b, a] > depth[y, x] + 3.2 for a, b in ((x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1))):
                    dark.append((y, x))
        for y, x in dark:
            want = cell[y, x, :3] * .62
            cell[y, x, :3] = min(SHADES, key=lambda c: sum((a - b) ** 2 for a, b in zip(c, want)))

    def legs(self, ramp, long, wide, high, hoof, stride=2.8, thick=1.0):
        for front, side, phase in LEGS:
            t = (self.step / 8 + phase) % 1
            swing = stride * (1 - 4 * t if t < .5 else 4 * t - 3)            # on the ground it goes back, in the air it comes forward
            lift = 1.8 * math.sin((t - .5) * 2 * math.pi) if t > .5 else 0
            f0, r0 = front * long, side * wide
            near = self.spot("ground", (0, r0, 0))[2] > 0
            tone = ramp if near else ramp[:max(2, len(ramp) - 2)]
            knee = (f0 + swing * .4 + (.7 if front > 0 else -.9), r0, high * .5 + lift * .5)
            self.ball("body", (f0, r0 * .9, high), (1.9, 1.3, 2.6), tone, 0, behind=0)
            for a, b in (((f0, r0, high), knee), (knee, (f0 + swing, r0, lift))):
                for n in range(9):
                    q = [u + (v - u) * n / 8 for u, v in zip(a, b)]
                    x, y, d = self.spot("ground", q)
                    wideness = thick if q[2] > high * .55 else 0
                    self.put(0, x, y, tone[int(len(tone) * (.55 if near else .4))], d)
                    if wideness:
                        self.put(0, x + 1, y, tone[int(len(tone) * .3)], d - .1)
            x, y, d = self.spot("ground", (f0 + swing, r0, lift))
            self.put(0, x, y, hoof, d + .2)

    def pack(self, ramp=PALE, f=0.0, wide=3.4, high=8.6, size=1.0):
        """A basket at its right side, held by a rope across the back."""
        r, u = wide + 1.2, high + 2
        self.load = f, r, u + 1.6                    # a ware stands in it
        self.ball("body", (f, r, u), (3 * size, 1.9, 5.4 * size), ramp, .06, behind=0, keep=lambda a, b, c: c < 1,
                  look=lambda a, b, c: np.where((np.floor(c) + np.floor(a)) % 2 > 0, .1, -.1))
        for n in range(20):                          # its rim
            t = n * math.pi / 10
            self.dot("body", (f + 3 * size * math.cos(t), r + 1.8 * math.sin(t), u + 1.4), ramp[2 + (math.sin(t) + math.cos(t) * .5 < .3)], near=.6)
        for n in range(7):
            t = n * math.pi / 6
            self.dot("body", (f + .4, math.cos(t) * (wide + .4), high + 1.6 + 2.6 * math.sin(t)), ramp[1], near=.3)


def ox(a):
    hide = BROWN
    a.legs(hide, 4.6, 1.9, 6.4, NIGHT[1], 2.4)
    a.ball("body", (-1, 0, 9), (6.8, 3.4, 3.9), hide, .06), a.ball("body", (3.4, 0, 10), (3.9, 3.2, 4.1), hide, .08)
    a.ball("body", (7.4, 0, 10.4), (2.6, 2.0, 2.4), hide, .08), a.ball("body", (9.8, 0, 9), (2.0, 1.5, 1.8), hide, .1)
    a.ball("body", (11.2, 0, 8), (1.1, 1.3, 1.1), R["tan"][3:], .1)
    for s in (-1, 1):                                # horns
        for f, r, u, c in ((8.4, 1.8, 12.2, 0), (8.5, 2.5, 12.6, 1), (8.7, 3.2, 13, 2), (9.1, 3.6, 13.8, 3), (9.5, 3.4, 14.6, 4)):
            a.dot("body", (f, s * r, u), HORN[c])
        a.dot("body", (10.4, s * 1.5, 9.8), NIGHT[0], near=1.2)
    a.line("body", (-7.8, 0, 11), (-8.8, 0, 5.4), hide[:3]), a.dot("body", (-8.8, 0, 4.6), NIGHT[1])
    a.pack()


def horse(a):
    hide, mane = R["copper"][1:7], NIGHT[:3]
    a.legs(hide, 4.8, 1.6, 7.6, NIGHT[1], 3.0)
    a.ball("body", (-.6, 0, 10), (6.8, 2.9, 3.2), hide, .06), a.ball("body", (-4.4, 0, 10.4), (3, 2.8, 3.2), hide, .08), a.ball("body", (4.2, 0, 10.4), (2.9, 2.6, 3.4), hide, .06)
    for n in range(6):                               # the neck stands up
        a.ball("body", (5.6 + n * .55, 0, 12 + n * 1.0), (2.1 - n * .1, 1.5, 2), hide, .08)
        a.dot("body", (3.9 + n * .55, 0, 13.6 + n * 1.0), mane[n % 2 + 1], near=1.6), a.dot("body", (3.4 + n * .55, 0, 12.8 + n * 1.0), mane[1], near=1.4)
    a.ball("body", (9.2, 0, 17), (1.9, 1.3, 1.6), hide, .1), a.ball("body", (11, 0, 15.6), (1.7, 1.1, 1.3), hide, .1), a.dot("body", (12.4, 0, 14.8), NIGHT[2])
    for s in (-1, 1):
        a.dot("body", (8, s * .9, 19), hide[3]), a.dot("body", (9.8, s * 1.2, 17.4), NIGHT[0], near=1.2)
    a.dot("body", (11, 0, 16.8), WHITE[3], near=1.4), a.dot("body", (10.2, 0, 17.8), WHITE[3], near=1.4)
    for n in range(8):
        a.dot("body", (-7.4 - math.sin(n * .35) * 1.6, 0, 11.6 - n), mane[1 + n % 2]), a.dot("body", (-8.2 - math.sin(n * .35) * 1.6, 0, 11 - n), mane[1])
    a.pack(DARK, high=9.4)


def reindeer(a):
    hide, pale = [(63, 63, 71), *R["plaster"][1:6]], R["linen"][:5]
    a.legs(hide, 4.4, 1.6, 7.2, NIGHT[1], 2.8)
    a.ball("body", (-.6, 0, 9.6), (6.4, 2.9, 3.1), hide, .06), a.ball("body", (-5.8, 0, 9.6), (1.4, 1.9, 2.2), pale, .1)
    a.ball("body", (4.4, 0, 9.8), (2.6, 2.4, 3.2), pale, .0)
    for n in range(4):                               # a white mane at its throat
        a.ball("body", (5.6 + n * .8, 0, 11 + n * .7), (1.9, 1.5, 2.2), pale, .05)
    a.ball("body", (9, 0, 14), (1.9, 1.4, 1.6), hide, .08), a.ball("body", (10.9, 0, 12.8), (1.6, 1.1, 1.2), hide, .08), a.dot("body", (12.3, 0, 12.4), NIGHT[1])
    horn = R["copper"][3:]
    for s in (-1, 1):
        a.dot("body", (9.4, s * 1.4, 14.4), NIGHT[0], near=1.2)
        beam = ((8, .8, 16), (7.2, 1.6, 17), (6.4, 2.4, 18), (6, 3, 19), (6, 3.4, 20), (6.6, 3.6, 21), (7.4, 3.4, 22), (8.4, 3, 22.6),
                (7.6, 2.6, 18.6), (8.6, 2.8, 19.2), (5, 3.4, 20.6), (9, 1.2, 16.8), (10, 1.2, 17.2))
        for n, (f, r, u) in enumerate(beam):
            a.dot("body", (f, s * r, u), horn[(3 if s < 0 else 2) - (n > 7)], near=1)
    a.pack(DARK, high=9.0)


def tapir(a):
    hide = TAPIR
    a.legs(hide, 4.2, 1.8, 5.6, NIGHT[1], 2.2, 1.0)
    a.ball("body", (-2.4, 0, 9.2), (5.2, 3.3, 3.9), hide, .06), a.ball("body", (2.4, 0, 8.8), (4, 2.9, 3.5), hide, .06)
    a.ball("body", (6.4, 0, 10), (2.7, 2, 2.4), hide, .1), a.ball("body", (8.6, 0, 9.4), (1.8, 1.3, 1.5), hide, .16)
    for n in range(4):                               # the snout hangs down
        a.dot("body", (10 + n * .5, 0, 9.4 - n), hide[6 - (n > 1)], near=1), a.dot("body", (9.4 + n * .5, .5, 9 - n), hide[3], near=.8)
    for n in range(6):                               # a dark crest
        a.dot("body", (2 + n * .9, 0, 12.2 + n * .06), hide[1], near=1)
    for s in (-1, 1):
        a.dot("body", (5.6, s * 1.7, 12.6), WHITE[3], near=1), a.dot("body", (5.6, s * 1.7, 11.6), hide[1], near=1), a.dot("body", (8, s * 1.7, 10.4), NIGHT[0], near=1.4)
    a.pack(PALE, f=-.8, high=7.8, size=.9)


ANIMALS = dict(ox=ox, horse=horse, reindeer=reindeer, tapir=tapir)


def sheet(name):
    """The sheet and, for each direction and step, where the foot of the load is."""
    out, load = np.zeros((6 * H, 8 * W, 4), np.uint8), []
    for way in range(6):
        for step in range(8):
            a = Animal(way, step)
            ANIMALS[name](a)
            a.edges()
            out[way * H:(way + 1) * H, step * W:(step + 1) * W] = a.cells[0]
            x, y, _ = a.spot("body", a.load)
            load.append([round(x - OX), round(y - OY)])
    return Image.fromarray(out), load


if __name__ == "__main__":
    os.makedirs(sys.argv[1], exist_ok=True)
    for name in sys.argv[2:] or ANIMALS:
        im, load = sheet(name)
        im.save(os.path.join(sys.argv[1], f"{name}.png"), optimize=True)
        with open(os.path.join(sys.argv[1], f"{name}.json"), "w") as f:
            json.dump(load, f)
        print(name)
