# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The hunter's hut for the Romans of The Settlers III.
blender -b --python hunter3.py -- OUT house|frame [times] [samples]"""
import math
import os
import sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from stage import *

SIZE, CORNER = (150, 130), (78, 112)
TRAVEL = (.617, -.223, -1.0)
W, D, H, RISE = 46, 52, 37, 23     # right wall, left wall, height, roof

reset()
args = sys.argv[sys.argv.index("--") + 1:]
out, what = args[0], args[1]
times, samples = int(args[2]) if len(args) > 2 else 4, int(args[3]) if len(args) > 3 else 40

logs = material("logs", [(66, 28, 4), (150, 72, 14), (214, 118, 30)], (.45, .45, .05), bump=.8)
cut = material("cut", [(150, 90, 30), (238, 170, 80)], (.6, .6, .6), bump=.2)
beam = material("beam", [(70, 32, 6), (150, 76, 16), (210, 120, 30)], (.5, .5, .06), bump=.7)
plank = material("plank", [(84, 36, 6), (178, 84, 18), (240, 140, 36)], (.6, .6, .05), bump=.6)
red = material("red", [(150, 0, 6), (206, 6, 14), (236, 20, 24)], (.7, .7, .05), bump=.4)
rock = material("rock", [(52, 44, 34), (150, 132, 104), (250, 230, 194)], (.35, .35, .35), bump=.9)
grey = material("grey", [(60, 60, 60), (132, 130, 124), (210, 206, 196)], (.4, .4, .4), bump=.9)
straw = material("straw", [(70, 34, 0), (120, 66, 0), (170, 108, 0), (200, 140, 0)], (.42, .3, .035), detail=3, bump=.6, contrast=(.3, .62))
roofing = straw_colors("roofing", [(74, 36, 0), (164, 94, 0), (222, 156, 0), (246, 200, 0)], (.55, .3, .07), .5, 5)
bone = material("bone", [(236, 214, 170), (255, 250, 232)], (.3, .3, .3), bump=.3)
leather = material("leather", [(92, 42, 12), (150, 82, 34), (206, 138, 76)], (.16, .16, .16), bump=.4)
yew = material("yew", [(214, 140, 50), (250, 204, 110)], (.5, .5, .05))
fur = material("fur", [(110, 70, 30), (176, 122, 66), (226, 178, 116)], (.3, .3, .3), detail=6, bump=.8)
pale = material("pale", [(190, 140, 90), (244, 214, 170)], (.2, .2, .2), bump=.4)
rope = material("rope", [(180, 150, 90), (240, 220, 160)], (.5, .5, .5))
tar = material("tar", [(34, 16, 6), (70, 36, 14), (96, 52, 22)], (.6, .6, .05), bump=.6)
dark = material("dark", [(8, 5, 3), (16, 10, 6)], bump=0)
iron = material("iron", [(90, 96, 110), (170, 180, 196)], (.4, .4, .4), rough=.4, metal=.6)
green = material("green", [(20, 60, 10), (70, 130, 20)], (.5, .5, .5))
brick = material("brick", [(110, 40, 24), (190, 84, 60), (240, 150, 120)], (.5, .5, .5), bump=.6)
frame = what == "frame"


def courses(a, b, z0, z1, mat, high=2.7, long=7.5, skip=None):
    """Flat stones laid in rows, black gaps between them."""
    a, b = Vector((*a, 0)), Vector((*b, 0))
    L = (b - a).length
    d = (b - a) / L
    rows = round((z1 - z0) / high)
    for row in range(rows):
        z, p = z0 + (row + .5) * high, -long * rnd.random()
        while p < L:
            w = long * (.45 + .9 * rnd.random())
            q0, q1 = max(p, 0), min(p + w, L)
            p += w
            m = (q0 + q1) / 2
            if q1 - q0 < 1.2 or skip and skip(m, z):
                continue
            size = ((q1 - q0) * .70, 2.4 + rnd.random() * 1.2, high * .66)
            if abs(d.y) > abs(d.x):
                size = (size[1], size[0], size[2])
            stone(a + d * m + Vector((0, 0, z + rnd.random() * .5)), size, mat)


DOOR = (14, 33)


def cabin():
    full = H if not frame else 11
    top = lambda x: H + RISE * (1 - abs(x - W / 2) / (W / 2)) - 4
    courses((0, 0), (0, D), 0, full, rock)
    courses((0, 0), (W, 0), 0, H + RISE if not frame else 11, rock,
            skip=lambda x, z: DOOR[0] - 1 < x < DOOR[1] + 1 and z < 27 or z > min(top(x), H))
    for i, (x0, y0, x1, y1) in enumerate(((2, 2, W, 2), (2, 2, 2, D), (W, 2, W, D), (2, D, W, D))):
        mesh("inside", [(x0, y0, 0), (x1, y1, 0), (x1, y1, full - 2), (x0, y0, full - 2)], [(0, 1, 2, 3)], dark)
    if frame:
        courses((W, 0), (W, D), 0, 11, rock)
        courses((0, D), (W, D), 0, 11, rock)
        mesh("ground", [(0, 0, .3), (W, 0, .3), (W, D, .3), (0, D, .3)], [(0, 1, 2, 3)], plank)
    else:
        mesh("inside", [(2, 2, H - 2), (W, 2, H - 2), (W / 2, 2, H + RISE - 5)], [(0, 1, 2)], dark)
    # leaning posts at the corners
    for (x, y), (u, v) in (((0, 0), (-7, -7)), ((0, D), (-8, 3)), ((W, 0), (3, -8))):
        stick((x + u, y + v, 0), (x - (2.4 if u < 0 else -1), y - (2.4 if v < 0 else -1), H + 2), 2.7, beam, 2.3, .15, cut=cut)
    if not frame:
        stick((-2.5, -5, H + .5), (-2.5, D + 4, H + .5), 2.2, beam, cut=cut)
        stick((-5, -3, H - 2), (W + 5, -3, H - 2), 2.2, beam, cut=cut)


def gable():
    k = RISE / (W / 2)
    for m in (-1, 1):
        stick((W / 2 + m * (W / 2 + 5), -4.4, H - 5 * k), (W / 2, -4.4, H + RISE + 1), 2.2, beam, cut=cut)
    # dark boards behind the antlers
    for i in range(10):
        x = i * W / 10
        a = max(0, 1 - abs(x + W / 20 - W / 2) / (W / 2)) * RISE
        board((x, .6, H - 2), (0, 0, a + 2), (W / 10, 0, 0), 1.2, tar)


def doorway():
    x0, x1 = DOOR
    for x in (x0 - 1, x1 + 1):
        stick((x, -3.4, 0), (x, -3.4, 26), 2.3, beam, cut=cut)
    # a small roof of boards
    stick((x0 - 5, -3.8, 27), (x1 + 5, -3.8, 27), 2.0, beam, cut=cut)
    for i in range(5):
        w = (x1 - x0 + 12) / 5
        board((x0 - 6 + i * w, -.5, 33), (0, -10, -5), (w, 0, 0), 1.6, plank)
    n = 5
    for i in range(n):
        board((x0 + 1 + i * (x1 - x0 - 2) / n, -1.4, .5), (0, 0, 25), ((x1 - x0 - 2) / n, 0, 0), 1.2, red)
    stone((x0 + 8, -7, .6), (8, 4, 1.6), grey, seed=3)


def thatch():
    """Straw in thick rolls from the ridge to the eaves."""
    over, front = 7.0, 7.0
    k = over / (W / 2)
    rolls = 4.0

    def phase(s, t, seed):
        wave = noise.noise((s * 2.2, seed, t * 2)) * .16 + noise.noise((s * 8, seed, 4)) * .05
        return (t * rolls + wave) % 1.0

    def tone(seed):
        return lambda s, t: max(0.0, math.sin(math.pi * min(1, phase(s, t, seed) * 1.12))) ** .7

    def lift(seed):
        def f(s, t):
            u = phase(s, t, seed)
            roll = 4.6 * max(0.0, math.sin(math.pi * u)) ** .55
            strand = 1.5 * noise.noise((s * 34, t * 3, seed)) + 1.0 * noise.noise((s * 80, t * 12, seed))
            ends = -9 * max(0, abs(s - .5) * 2 - .93)
            return .6 + roll + strand + ends + 1.6 * noise.noise((s * 4, t * 3, seed + 5))
        return f
    top = H + RISE + 1.5
    a, b = Vector((W / 2, -front, top)), Vector((W / 2, D + front, top))
    for side in (-1, 1):
        v = Vector((side * W / 2 * (1 + k), 0, -RISE * (1 + k)))
        n = 3 if side < 0 else 8
        sheet(a, b - a, v, 260, 110, lift(n), roofing, tone=tone(n))
        # the thick edges
        for e in (0, 1):
            p = (a if e == 0 else b) + Vector((0, 1.2 if e == 0 else -1.2, -1.6))
            for i in range(20):
                stick(p + v * (i / 20), p + v * ((i + 1.3) / 20), 2.0, straw, wobble=.35, n=7)
        c, d = a + v + Vector((0, 1, -.8)), b + v + Vector((0, -1, -.8))
        for i in range(16):
            stick(c + (d - c) * (i / 16), c + (d - c) * ((i + 1.2) / 16), 1.7, straw, wobble=.35, n=7)
    for i in range(12):
        p = a + (b - a) * (i / 12)
        stick(p + Vector((0, 0, .5)), p + (b - a) / 11 + Vector((0, 0, .5)), 2.7, straw, wobble=.35, n=8)


def rafters():
    stick((0, 0, H + 1), (0, D, H + 1), 2.6, beam, cut=cut)
    stick((W, 0, H + 1), (W, D, H + 1), 2.6, beam, cut=cut)
    for y in (0, D):
        stick((W / 2, y, 0 if y == 0 and False else 4), (W / 2, y, H + RISE), 2.2, beam, cut=cut) if y else None
    for y in (0, 20, 40, D):
        for side in (0, W):
            stick((side + (-4 if side == 0 else 4), y, H - 3), (W / 2, y, H + RISE + 1), 2.1, beam, cut=cut)
        if y in (0, D):
            stick((0, y, H + 1), (W, y, H + 1), 2.2, beam, cut=cut)
    stick((W / 2, -6, H + RISE + 1), (W / 2, D + 6, H + RISE + 1), 2.5, beam, cut=cut)


def antlers(at, s):
    """Two branching horns that look to the front right."""
    x, y, z = at
    P = lambda a, b, c=0: Vector((x + a * s, y - c * s, z + b * s))
    for m in (-1, 1):
        main = [(1, 0), (5, 1.6), (9, 5), (10.5, 10), (8.5, 15)]
        w = [1.2, 1.25, 1.15, .95, .5]
        for (a, b), (c, d), r0, r1 in zip(main, main[1:], w, w[1:]):
            stick(P(m * a, b), P(m * c, d), r0 * s * 1.25, bone, r1 * s * 1.25, .05, 8)
        for (a, b), (c, d) in (((5, 1.8), (4.6, 9)),):
            stick(P(m * a, b), P(m * c, d, 1.0), 1.3 * s, bone, .7 * s, .05, 8)
    stone(P(0, -1, .8), (2.0 * s, 1.4 * s, 2.8 * s), bone, seed=3)
    stone(P(0, -4, 1.7), (1.2 * s, 1.2 * s, 2.0 * s), bone, seed=4)
    for m in (-1, 1):
        stone(P(m * 1.0, -1.2, 2.1), (.6 * s, .5 * s, .7 * s), dark, seed=5)


HIDE = [(0, 1), (3, 1.4), (6, 0), (9.5, 2), (10.4, -1), (7.6, -4), (7.8, -13), (10.6, -17), (8.6, -19), (5, -16.4), (2, -18), (.7, -22), (-.7, -22),
        (-2, -18), (-5, -16.4), (-8.6, -19), (-10.6, -17), (-7.8, -13), (-7.6, -4), (-10.4, -1), (-9.5, 2), (-6, 0), (-3, 1.4)]


def rack(x, y0, y1, z):
    """A pole on two pairs of legs, with a skin and two hares; along the left wall."""
    for y in (y0, y1):
        for m in (-1, 1):
            stick((x + m * 6, y - m * .8, 0), (x - m * 1.6, y + m * .8, z + 4), 2.6, beam, 2.2, cut=cut)
    stick((x, y0 - 5, z + 1), (x, y1 + 5, z + 1), 2.3, beam, cut=cut)
    m = y0 + 16
    at = lambda a, b, c=0: Vector((x - 2.6 - c, m - a, z + 1 + b))
    outline([(a * 1.26, b * 1.08) for a, b in HIDE], at, pale, .5, 1.4, .9)
    outline([(a * 1.02, (b + 9) * .9 - 9.6) for a, b in HIDE], at, leather, 1.3, 1.6, .9)
    for k in (y1 - 9,):
        game(x - 2.4, k, z + 1)


def bow(x, y):
    """Leans at the wall beside the door."""
    pts = []
    for i in range(13):
        t = i / 12 * 2 - 1
        pts.append(Vector((x + 7.5 * (1 - t * t), y - 5 + 4.0 * (t + 1) / 2, 1 + 15 * (t + 1))))
    for i, (a, b) in enumerate(zip(pts, pts[1:])):
        w = 1.7 - .6 * abs(i - 5.5) / 5.5
        stick(a, b, w, yew, w, .02, 8)
    stick(pts[0], pts[-1], .55, rope, n=5)


def game(x, y, z):
    """A hare hangs from the eaves by its feet."""
    stick((x, y, z), (x, y, z - 5), .4, rope, n=5)
    stick((x, y, z - 3), (x, y, z - 9), .8, fur, 1.4, .1, 8)
    stone((x, y, z - 13), (2.6, 2.4, 6.4), fur, seed=y)
    stone((x, y - .4, z - 20.5), (1.8, 1.8, 2.8), fur, seed=y + 2)
    for m in (-1, 1):
        stick((x, y + m * .9, z - 22), (x - .5, y + m * 1.6, z - 27), .7, fur, .4, .1, 6)
    stone((x - 1.8, y, z - 12), (1.3, 1.5, 4.2), pale, seed=y)


def chimney(x, y, z, high=17):
    r = 5.0
    for k, (a, b) in enumerate((((x - r, y - r), (x + r, y - r)), ((x - r, y - r), (x - r, y + r)), ((x + r, y - r), (x + r, y + r)), ((x - r, y + r), (x + r, y + r)))):
        courses(a, b, z - high, z, grey if k < 2 else rock, 2.5, 4.4)
    mesh("hole", [(x - r, y - r, z - 1.5), (x + r, y - r, z - 1.5), (x + r, y + r, z - 1.5), (x - r, y + r, z - 1.5)], [(0, 1, 2, 3)], dark)


cabin()
if frame:
    rafters()
    for i in range(4):
        board((-24 + i * 1.2, 4 + i * 5.4, .6 + (i % 2) * 1.4), (13, 26, 0), (4.4, -2.2, 0), 1.6, plank)
    stick((-14, 44, 1.5), (-6, 74, 1.5), 1.6, beam, cut=cut)
else:
    gable()
    doorway()
    thatch()
    chimney(W / 2 + 3, D * .72, H + RISE + 12)
    antlers((W / 2, -5.5, H + 1), 1.35)
    rack(-20, 6, 48, 25)
    bow(38, -5)

axes = camera(42, 45, SIZE, CORNER)
if __name__ == "__main__":
    print("built")
light(TRAVEL, 3.5, sky=(1, .9, .7), sky_strength=.28)
os.makedirs(out, exist_ok=True)
shadow(f"{out}/hunter3-{what}-shadow.npy", SIZE, CORNER, axes, TRAVEL)
render(f"{out}/hunter3-{what}-x{times}.png", SIZE, times, samples)
