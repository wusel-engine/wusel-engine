# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The street before the building on the first page, with grass at both sides and what waits there to be carried.

    blender -b --python street.py -- OUT.png [samples] [scale %]

Line 100 of the picture is the foot of the wall; above it only things stand out. The last 160 columns are the same land as
the first ones, `pack.py` fades one into the other: a wide window shows the street several times."""
import math
import sys
sys.path.insert(0, __file__.rsplit("/", 1)[0])
from mason import *
import roman

P = sys.argv[sys.argv.index("--") + 1:]
OUT, SAMPLES, SCALE = P[0], int(P[1]) if len(P) > 1 else 8, int(P[2]) if len(P) > 2 else 100
W, H, OVER, FOOT = 2080, 300, 160, 100


def G(y):
    """The line of the ground in this depth."""
    return H - y * S


def deep(sy):
    return (H - sy) / S


def around(x):
    """What stands in the first columns stands in the last ones, too."""
    return [x, x + W - OVER] if x < OVER else [x]


def ground():
    n = Net("soil")
    n.flat = linear((120, 98, 66))
    p = n("NewGeometry", "Position")
    a, b = n.noise(p, .012, 5, .65), n.noise(p, .22, 5, .7)
    earth = n.mix(b, linear((98, 74, 46)), linear((186, 156, 112)))
    green = n.mix(b, linear((52, 74, 22)), linear((124, 142, 52)))
    y = n("SeparateXYZ", 1, None, Vector=p)
    lo, hi = deep(196), deep(126)
    rough = n.math("MULTIPLY", n.math("SUBTRACT", a, .5), 150)
    y = n.math("ADD", y, rough)
    side = n.math("MAXIMUM", n.range(y, lo + 26, lo - 14), n.range(y, hi - 26, hi + 14))
    c = n.mix(side, earth, green)
    ao = n("AmbientOcclusion", "AO", dict(samples=4), Distance=26.0)
    c = n.mix(n.range(ao, .95, .3), c, linear((34, 26, 14)))
    n.done(c, .92, 0, b, .5, .1)
    mesh("ground", [(-900, -900, 0), (W + 900, -900, 0), (W + 900, deep(FOOT) + 4, 0), (-900, deep(FOOT) + 4, 0)], [(0, 1, 2, 3)], "soil", False)


def worn(cx, cy, w, d, seed):
    """No slab has corners like the next one."""
    k = [((seed * p) % 97 / 97 - .5) * .34 for p in (3, 7, 11, 13)]

    def f(p):
        u, v = (p[:, 0] - cx) / w, (p[:, 1] - cy) / d
        round_ = 1 - .30 * (2 * np.abs(u)) ** 3 * (2 * np.abs(v)) ** 2
        q = p.copy()
        q[:, 0] = cx + (p[:, 0] - cx) * round_ + (k[0] * v + k[1] * u * v) * w * .8
        q[:, 1] = cy + (p[:, 1] - cy) * round_ + (k[2] * u + k[3] * u * v) * d * .8
        return q
    return f


def paving():
    """Slabs in rows, older and looser at the sides."""
    lo, hi = deep(190), deep(130)
    y, row = lo, 0
    while y < hi - 20:
        d = rnd.uniform(58, 78)
        x = -60.0 + 37 * (row % 2)
        first = []
        while x < W - OVER - 40:
            w = rnd.uniform(34, 84)
            if x + w > W - OVER - 40:
                w = W - OVER - 60 + 37 * (row % 2) - x + 0.0
                if w < 30:
                    break
            first.append((x, w))
            x += w
        rim = row == 0 or y + d >= hi - 20
        for x, w in first:
            if rnd.random() < (.24 if rim else .03):
                continue
            t = rnd.uniform(.80, 1.12)
            tint = (t, t * rnd.uniform(.95, 1.0), t * rnd.uniform(.86, .98))
            sink, jx, jy = rnd.uniform(-2.2, .8), rnd.uniform(-2, 2), rnd.uniform(-5, 5) * (2.2 if rim else 1)
            seed = rnd.randrange(9999)
            for q in ([x] if x >= OVER + 60 else [x, x + W - OVER]):
                block(q + 1.5 + jx, q + w - 1.5 + jx, -22, 2.6 + sink * .6, y + 4 + jy, y + d - 4 + jy, "slab", 8.5, 1.6, 4.5, 7, tint, 0, warp=worn(q + w / 2, y + d / 2, w, d, seed), seed=seed)
        y += d
        row += 1


def green():
    """Grass, thick at the sides and thin between the slabs, and flowers in it."""
    low, tall = [], []
    for _ in range(2300):
        x = rnd.uniform(-20, W - OVER)
        up = rnd.random() < .42
        sy = rnd.uniform(101, 126 - 10 * rnd.random()) if up else 300 - 104 * rnd.random() ** .85
        if sy < 206 and not up and rnd.random() < .6:
            continue
        for q in around(x):
            (tall if sy > 226 and rnd.random() < .35 else low).append((q, sy, deep(sy)))
    for _ in range(150):
        x, sy = rnd.uniform(0, W - OVER), rnd.uniform(130, 194)
        for q in around(x):
            low.append((q, sy, deep(sy)))
    tufts(low, "grass", 13, 9, 13)
    tufts(tall, "grass", 22, 12, 13)
    for _ in range(170):
        x, sy = rnd.uniform(0, W - OVER), rnd.choice((rnd.uniform(104, 116), rnd.uniform(206, 290), rnd.uniform(200, 290)))
        c = rnd.choice(("white", "poppy", "yolk", "white", "bell"))
        for _ in range(rnd.randrange(1, 5)):
            a, b, h = x + rnd.gauss(0, 9), sy + rnd.gauss(0, 2.4), rnd.uniform(9, 17)
            for q in around(a):
                y = deep(b)
                tube([(q, y, 0), (q + 1, y - 1, h)], [.6, .5], "grass", 5, 1)
                ball((q + 1, y - 2, h + 1), (3.0, 3.0, 1.9), c, 6)
    for _ in range(60):
        x, sy = rnd.uniform(0, W - OVER), rnd.choice((rnd.uniform(103, 122), rnd.uniform(198, 280)))
        r = rnd.uniform(3, 8)
        for q in around(x):
            ball((q, deep(sy), r * .3), (r, r * 1.2, r * .75), "slab", 7, (rnd.uniform(.8, 1.05),) * 3)


def things():
    import cart
    from figure import Shape, V

    # (the colours of the figures are made for a few pixels)
    calm = dict(wood=(176, 118, 62), wood2=(142, 88, 44), wood3=(104, 64, 34), rim=(136, 84, 42), jar=(186, 104, 66), jar2=(226, 188, 136), sack=(206, 180, 132))
    looks = {k: dict(v, color=calm.get(k, v["color"])) for k, v in cart.LOOKS.items()}

    def put(s, x, sy, size, heading):
        settler(s, looks, (x, sy), size, deep(sy), heading)
    put(cart.shape("roman", 0, True), 1716, 172, 2.35, 14)
    s = Shape()
    for i, (x, y, k) in enumerate(((0, 0, 2.0), (7.5, 2.5, 1.75), (14, -1, 2.1), (-7, 4, 1.6))):
        cart.amphora(s, V(x, y, 0), k * .95, lean=(0, (-4, 5, 0, -7)[i]))
    put(s, 236, 142, 2.6, 0)
    s = Shape()
    cart.crate(s, V(0, 0, 5), (12, 10, 10), 12)
    cart.crate(s, V(13, 1.5, 4), (10, 9, 8), -9)
    cart.crate(s, V(1.5, .5, 13.6), (8.5, 8, 7), 31)
    cart.sacks(s, [(24, -1, 2.6), (29.5, 2, 2.6), (26.6, 1, 6.4)])
    put(s, 318, 148, 2.6, 0)
    s = Shape()
    cart.sacks(s, [(0, 0, 2.6), (6.4, 1.6, 2.6)])
    cart.amphora(s, V(-9, 1, 0), 1.7)
    put(s, 1866, 140, 2.6, 0)


def main():
    reset((W, H), lit=True, seed=11)
    roman.materials()
    stone("slab", (126, 118, 102), (176, 166, 146), (214, 206, 188), scale=.03, rough=.72, bump=.5, dirt=(52, 42, 24), dirty=.9, moss=.35, worn=.6, pits=.35)
    plain("white", (240, 238, 228), .7, .1, .3, .2, dirty=.2)
    plain("poppy", (206, 30, 18), .7, .15, .3, .2, dirty=.2)
    plain("yolk", (246, 192, 34), .7, .12, .3, .2, dirty=.2)
    plain("bell", (88, 104, 200), .7, .12, .3, .2, dirty=.2)
    plain("grass", (104, 128, 44), .7, .25, .1, .2, dirty=.3)
    ground()
    paving()
    green()
    things()
    # the wall: it is not seen, but keeps the light away
    o = mesh("wall", [(-900, deep(FOOT) + 3, -5), (W + 900, deep(FOOT) + 3, -5), (W + 900, deep(FOOT) + 3, 700), (-900, deep(FOOT) + 3, 700)], [(0, 1, 2, 3)], "travertine", False)
    o.visible_camera = False
    light()
    render(OUT, SAMPLES, SCALE)


main()
