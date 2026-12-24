# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The meeting place: twelve fixed places in two rows of six for whoever sits at this screen, a fire, and the tents of
guests from afar. What comes and goes (people, banners, tents) is a sprite; the places themselves are in the picture."""
from houses import *

# a figure for each colour a player can have (PLAYER_COLORS of the engine), so one is known by both
FOLK = ("s4-roman-burner", "s4-viking-ammoman", "s4-mayan-burner", "s4-trojan-burner", "s3-amazon-gardener", "s3-egyptian-gardener",
        "s3-asian-hunter", "s4-roman-grower", "s4-viking-alchemist", "s3-amazon-hunter", "s3-roman-ammoman", "s3-asian-vehiclemaker",
        "s4-mayan-burner", "s4-roman-pikeman2", "s4-viking-ammoman", "s3-egyptian-gardener", "s4-trojan-burner", "s3-roman-gardener", "s3-asian-hunter", "s4-viking-alchemist")
COLORS = ((240, 21, 21), (69, 62, 210), (0, 200, 54), (250, 238, 0), (190, 75, 255), (253, 160, 36), (33, 197, 181), (230, 255, 255), (255, 128, 190), (146, 84, 40),
          (160, 222, 96), (112, 128, 144), (150, 200, 255), (128, 0, 48), (24, 96, 48), (24, 32, 112), (216, 188, 140), (128, 128, 24), (96, 32, 120), (48, 44, 48))
GUESTS = ((44, 92, 170), (170, 60, 130), (30, 128, 100), (206, 124, 26), (150, 40, 36), (96, 76, 170), (90, 120, 40), (60, 130, 150), (120, 80, 50), (90, 96, 110))   # tents
BANNER = (-18, 4)                                          # where the banner stands, from the middle of the place, in units


def linear(c):
    return tuple((q / 255) ** 2.2 for q in c)


def place():
    """A round flat stone; whoever is here stands on it."""
    lathe("slab", [(.1, 2.2), (14.6, 2.2), (15.8, 1.2), (16, 0)], 30, vary=.05)
    for i in range(9):
        a = polar(i * 40 + r(-8, 8), 17.4, -.4)
        rock("stone", a, (3.2, 2.6, 1.8), .8, .25, (V((a.x, a.y, 0)).normalized(), V((-a.y, a.x, 0)).normalized(), UP), tint=rnd.choice(PALE))


def pole():
    """The bare pole of a free place."""
    tube("beam", ((0, 0, 0), (0, 0, 44)), [1.5, 1.1], 7, wobble=.02, tint=(1.0, .9, .8))
    rock("gilt", (0, 0, 45.6), (1.8, 1.8, 2.2), 1, 0, vary=0)
    for k in range(5):
        rock("stone", polar(k * 72, 3.0, .4), (2.0, 1.8, 1.5), .75, .3, tint=(1.1, 1.1, 1.05))


def banner_cloth(color, wide=21, long=25, wave=0.0):
    """The cloth of a seat with its bar, flat towards us so that a number can be written on it."""
    up = UP * math.cos(E) + AWAY * math.sin(E) * .35
    tube("beam", (UP * 41 - RIGHT * (wide / 2 + 2) + FRONT * 1.6, UP * 41 + RIGHT * (wide / 2 + 2) + FRONT * 1.6), 1.1, 7, tint=(1.0, .9, .8))
    for s in (-1, 1):
        rock("gilt", UP * 41 + RIGHT * s * (wide / 2 + 2.6) + FRONT * 1.6, (1.3, 1.3, 1.3), 1, 0, vary=0)
    n, m = 12, 9
    pts = []
    for j in range(m + 1):
        t = j / m
        for i in range(n + 1):
            u = i / n
            cut = 4.4 * abs(2 * u - 1) * t ** 2
            pts.append(UP * (40.6 - t * long + cut) + RIGHT * ((u - .5) * wide + math.sin(t * 3 + wave) * .8 * t) + FRONT * (2.6 + math.sin(u * 6.3 + t * 2 + wave) * .55 * (.3 + t)))
    piece("cloth", pts, [((j + 1) * (n + 1) + i, (j + 1) * (n + 1) + i + 1, j * (n + 1) + i + 1, j * (n + 1) + i) for j in range(m) for i in range(n)], tint=color, vary=0, smooth=True)


def log_bench(long):
    """A long log along the row, flattened above."""
    n = max(2, round(long / 150))
    for i in range(n):
        a, b = -long / 2 + long * i / n + 3, -long / 2 + long * (i + 1) / n - 3
        tube("bark", (RIGHT * a + UP * 6, RIGHT * b + UP * 6), 5.4, 12, "cut", wobble=.04, tint=(.52, .62, .66))
        for x in (a + 14, b - 14):
            rock("stone", RIGHT * x + UP * 1, (6, 5, 3), .75, .3, tint=(.95, .95, .92))


def campfire(step=0):
    """Stones in a ring, logs leaning together, flames (another shape with each step); a kettle on a tripod."""
    rnd.seed(5)
    for i in range(11):
        a = polar(i * 360 / 11, 14, 1.4)
        rock("stone", a, (4.6, 4, 3.4), .75, .3, tint=rnd.choice(WARM))
    for i in range(6):
        a = polar(i * 60 + 12, 9.6)
        tube("bark", (a, V((-a.x * .12, -a.y * .12, 13))), 1.9, 8, "cut", tint=(.7, .6, .55))
    for i in range(30):
        q = r(0, 7)
        rock("ember", polar(r(0, 360), q, 1.5 + r(0, 2)), (2, 2, 1.6), .7, .3, tint=(1, r(.6, 1), .6))
    rnd.seed(100 + step)
    for i in range(7):
        w, q, h = i * 51, r(0, 3.4), r(15, 25) * (1.2 if i == 0 else .8)
        p = polar(w, q)
        lathe_pts = [(.1, 2), (3.6, 5), (3.2, 10), (1.7, h * .75), (.1, h)]
        with at(p.x, p.y, 0):
            lathe("lamp", lathe_pts, 10, tint=(1, r(.45, .8), .25), vary=0)
    top = V((0, 0, 52))
    for i in range(3):
        a = polar(i * 120 + 45, 21)
        tube("bark", (a, top + polar(i * 120 + 225, 4, 3)), 1.5, 7, "cut", tint=(1.05, .95, .85))
    tube("iron", (top, V((0, 0, 41))), .6, 5)
    lathe("iron", [(.1, 25), (6, 26), (8.4, 31), (7.6, 36), (6.6, 37.6), (7.4, 38.6), (6.2, 38.6), (5.6, 36)], 22, vary=0, tint=(.6, .6, .64))
    bent("iron", V((0, 0, 37)) - RIGHT * 7, V((0, 0, 48)), V((0, 0, 37)) + RIGHT * 7, .6, 10, vary=0)


def tent(color=(.16, .34, .62), open_=True):
    """A traveller's tent of canvas, its front to us, with stripes and a pennant in the colour of the guests; a chest before it."""
    w, h, d = 31, 44, 50                                   # half width, height, depth
    back = AWAY * d
    ridge = 5
    for s in (-1, 1):
        n = 7
        for i in range(n):
            u0, u1 = i / n, (i + 1) / n
            g = lambda u, t: RIGHT * s * (w * (1 - t) ** 1.12) + UP * (h * t - math.sin(math.pi * t) * 2.6) + back * u - UP * 1.6 * math.sin(math.pi * u) * t
            m = 6
            pts = [g(u, t / m) for t in range(m + 1) for u in (u0, u1)]
            faces = [(2 * t, 2 * t + 1, 2 * t + 3, 2 * t + 2) for t in range(m)]
            piece("canvas" if i % 2 else "cloth", pts, faces if s < 0 else [f[::-1] for f in faces], tint=(1, 1, 1) if i % 2 else color, vary=0, smooth=True)
        # the flap of the front, turned back
        edge = lambda t: RIGHT * s * (w * (1 - t) ** 1.12) + UP * (h * t - math.sin(math.pi * t) * 2.6)
        m = 8
        pts = []
        for t in range(m + 1):
            u = t / m
            e = edge(u)
            inner = e * 1 - RIGHT * s * (15 * (1 - u) ** .8) + FRONT * (1.5 + 5 * (1 - u))
            pts += [e + FRONT * .6, inner]
        piece("canvas", pts, [(2 * t, 2 * t + 1, 2 * t + 3, 2 * t + 2) for t in range(m)] + [(2 * t + 2, 2 * t + 3, 2 * t + 1, 2 * t) for t in range(m)], vary=0, tint=(1.04, 1.0, .94), smooth=True)
    m = 8
    for q, mat, t in ((back, "canvas", (.9, .9, .9)), (AWAY * 6, "dark", (.5, .4, .35))):
        pts = [RIGHT * s * (w * .97 * (1 - k / m) ** 1.12) + UP * (h * k / m - math.sin(math.pi * k / m) * 2.6) + q for k in range(m + 1) for s in (-1, 1)]
        piece(mat, pts, [(2 * k, 2 * k + 1, 2 * k + 3, 2 * k + 2) for k in range(m)], vary=0, tint=t)
    tube("beam", (RIGHT * 0 + FRONT * 1, UP * (h + 17) + FRONT * 1), 1.7, 8, tint=(1.05, .95, .85))
    tube("beam", (back, back + UP * (h + 5)), 1.5, 8)
    rock("gilt", UP * (h + 19) + FRONT, (2, 2, 2.4), 1, 0, vary=0)
    n, m = 10, 4                                           # pennant
    pts = [UP * (h + 15.5 - v / m * 9 * (1 - u / n * .85) - 3.6 * (u / n)) + RIGHT * (1.5 + u / n * 24) + FRONT * (1 + math.sin(u * .9) * 1.4 * u / n) for v in range(m + 1) for u in range(n + 1)]
    piece("cloth", pts, [(v * (n + 1) + u, v * (n + 1) + u + 1, (v + 1) * (n + 1) + u + 1, (v + 1) * (n + 1) + u) for v in range(m) for u in range(n)], tint=color, vary=0, smooth=True)
    for s in (-1, 1):                                      # ropes and pegs
        for q in (V((0, 0, 0)), back):
            tube("rope", (q + UP * (h * .55) + RIGHT * s * w * .44, q + RIGHT * s * (w + 11)), .5, 5)
            tube("bark", (q + RIGHT * s * (w + 11) - UP * 1, q + RIGHT * s * (w + 12.6) + UP * 4), 1.1, 6)
    p = RIGHT * 21 + FRONT * 13                            # a travelling chest
    with at(p.x, p.y, 0, -45):
        box("board", (-8, -5.4, 0), (16, 0, 0), (0, 10.8, 0), (0, 0, 7.6), .8, .1, tint=(.85, .66, .5))
        box("board", (-8.4, -5.8, 7.8), (16.8, 0, 0), (0, 11.6, 0), (0, 0, 3), 1.2, .1, tint=(.95, .74, .56))
        for x in (-6, 4.4):
            box("iron", (x, -6.2, 0), (1.7, 0, 0), (0, 12.4, 0), (0, 0, 11), .3, 0, vary=0)
