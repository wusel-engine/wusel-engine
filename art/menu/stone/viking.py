# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The Vikings: carved timber, shingles, turf, rune stones and granite, by the light of evening fires."""
import roman as R_
from roman import *
import outfits
from fighters import ARMS, STEEL3, STOUT4, casque, caps, leading, points as aim, shield
from goods import axes, tool
from outfits import VIKING, beard, belt, face, figure as register, limbs, ring, tunic, vest


# ---- a chief with a horned helmet and an axe -------------------------------------------------------------------------

@register("s4-viking-chief", "s4", STOUT4, {**VIKING, **ARMS, **STEEL3, **dict(hair=dict(color=(222, 128, 34)), fur=dict(color=(120, 74, 40), vary=.3), horn=dict(color=(236, 222, 190)), boots=dict(color=(112, 62, 26)), shoes=dict(color=(112, 62, 26)))}, leading(12), wide=True)
def _(s, b, x):
    face(s, b, brow="hair", nose=1.15)
    limbs(s, b, shoes="shoes", cuffs="leather", leggings=("trousers", 1.35, .4), sleeve=("team", .4, .6))
    tunic(s, b, "team", low=-4.4)
    vest(s, b, "leather", gap=16, out=.5)
    ring(s, b, .08, 5.7, 6.2, .9, 1.6, "gold2")
    caps(s, b, "fur", 1.35)
    casque(s, b, "steel", "gold", 1.12, cheeks=False, nape=False, side=8)
    r = b.b["head"]
    for m in (1, -1):
        s.tube([b.head + b.HEAD @ V3(*q) for q in ((0, m * r * .9, r * .5), (0, m * r * 1.45, r * .72), (.2, m * r * 1.62, r * 1.65))], (1.35, 1.15, .2), "horn", 9, 5)
    beard(s, b, "hair", 1.45)
    h, d = b.arms["R"][2], aim(b)
    end, Q = tool(s, h, d, 14.5, "handle" if "handle" in s.names else "shaft", .8, .3)
    for m in (1, -1):
        # (both reach over the handle: plates are round at their corners)
        s.plate([(-1.9, -m * 1.8), (1.9, -m * 1.8), (3.9, m * 4.6), (.2, m * 6.0), (-3.5, m * 4.6)][::m], 1.3, "blade", end, Q)
    shield(s, b, "round", 1.55, "team", "iron", "iron", "white")


V3 = lambda *a: np.array(a, float)


# ---- materials -------------------------------------------------------------------------------------------------------

def materials():
    stone("granite", (140, 142, 142), (180, 181, 176), (212, 210, 200), scale=.02, rough=.72, bump=.45, dirt=(34, 32, 26), dirty=.95, moss=1.0, worn=.45, spots=((60, 60, 64), .30, .22))
    stone("relief", (164, 162, 154), (198, 195, 184), (224, 220, 206), scale=.02, rough=.66, bump=.3, dirt=(48, 34, 24), dirty=1.0, worn=.45, reach=9)
    stone("rune", (120, 122, 122), (156, 157, 152), (188, 187, 176), scale=.018, rough=.72, bump=.4, dirt=(34, 30, 24), dirty=.9, worn=.5, moss=.35, spots=((70, 70, 74), .28, .2))
    stone("tuff", (78, 80, 80), (108, 110, 106), (140, 140, 132), scale=.02, rough=.8, bump=.6, dirt=(24, 24, 18), dirty=.95, moss=1.0, worn=.35)
    for n, d in (("", "x"), ("z", "z")):
        wood("timber" + n, (52, 28, 12), (98, 58, 26), (148, 96, 48), d)
        wood("pine" + n, (156, 104, 54), (204, 152, 90), (236, 196, 132), d)
        wood("tar" + n, (28, 20, 16), (48, 34, 26), (74, 54, 40), d)
        wood("redwood" + n, (92, 14, 10), (136, 24, 16), (170, 40, 26), d)
    for n, d in (("fresh", "x"), ("freshz", "z")):
        wood(n, (150, 98, 46), (200, 142, 76), (232, 188, 120), d)
    stone("plate", (156, 157, 154), (194, 194, 186), (222, 219, 206), scale=.018, rough=.68, bump=.35, dirt=(34, 30, 24), dirty=.85, worn=.5, spots=((74, 74, 78), .26, .2))
    wood("shingle", (60, 44, 34), (108, 84, 62), (158, 132, 100), "z", .6)
    plaster("deep", (92, 24, 16), (118, 36, 24))
    plaster("heaven", (40, 82, 108), (62, 116, 138))
    gold("gold", (240, 176, 66), .36)
    gold("bronze", (120, 122, 130), .45, (26, 26, 28), .8)            # iron with the Vikings
    plain("rope", (196, 156, 92), .8, .3, .5, .5)
    plain("iron", (84, 86, 94), .42, .3, .2, .35, .7)
    plain("grass", (92, 122, 34), .6, .25, .1, .2, dirty=.3)
    plain("ivy", (70, 104, 34), .5, .2, .12, .2, shine=.5, dirty=.5)
    plain("vine", (92, 62, 34), .8, .3, .3, .5)
    plain("scarlet", (168, 22, 16), .8, .16, .3, .25, dirty=.5)
    plain("linen", (222, 208, 176), .8, .12, .3, .25, dirty=.5)
    plain("fire0", (255, 74, 8), dirty=0, emit=1.6)
    plain("fire1", (255, 160, 36), dirty=0, emit=2.4)
    plain("sod", (74, 62, 32), .9, .4, .12, .8)
    stone("porphyry", (84, 14, 12), (118, 22, 16), (146, 34, 24), scale=.02, rough=.5, bump=.3, dirt=(20, 6, 6), dirty=.8, worn=.4)
    plaster("blue", (58, 40, 30), (78, 56, 42))                       # the ground of the frieze: tarred wood
    stone("woad", (20, 44, 74), (32, 66, 104), (52, 92, 132), scale=.02, rough=.6, bump=.3, dirt=(8, 14, 26), dirty=.8, worn=.35)
    plaster("green", (40, 92, 44), (62, 120, 56))
    if STATE["lit"]:
        paint("serpent", (226, 164, 52), STATE["stone"], .05)
        paint("runes", (30, 18, 14), STATE["stone"], 0)
    else:
        paint("runes", (110, 22, 14), STATE["stone"], .1)


# ---- carving ---------------------------------------------------------------------------------------------------------

def braid(path, wide, thick, mat, turns, strands=3, y=0.0, flat=.8):
    """Bands that cross over and under each other along a path [(x, z), …]."""
    q = np.array(path, float)
    d = np.linalg.norm(np.diff(q, axis=0), axis=1)
    L = np.concatenate([[0], np.cumsum(d)])
    n = int(turns * 26)
    t = np.linspace(0, 1, n)
    px, pz = np.interp(t * L[-1], L, q[:, 0]), np.interp(t * L[-1], L, q[:, 1])
    tx, tz = np.gradient(px), np.gradient(pz)
    k = np.hypot(tx, tz)
    nx, nz = -tz / k, tx / k
    for i in range(strands):
        a = 2 * math.pi * (t * turns + i / strands)
        o = np.sin(a) * wide / 2
        h = np.sin(2 * a) if strands == 3 else np.cos(a) * (1 if i else -1)
        tube([(x + o_ * u, y - thick * (1.1 + .8 * h_), z + o_ * w) for x, z, u, w, o_, h_ in zip(px, pz, nx, nz, o, h)], [(thick, thick * flat)] * n, mat, 8, 1)


def post(x, top, foot, r, y, mat="timberz", carve_="pinez", band="iron"):
    """A square post with carved bands on its front and a ring of iron above and below."""
    z0, z1 = Z(foot, y), Z(top, y)
    block(x - r, x + r, z0, z1, y - r, y + r, mat, 5, .9, 2.0, 7)
    braid([(x, z0 + r * .8), (x, z1 - r * .8)], r * 1.15, r * .15, carve_, max(2, (z1 - z0) / (r * 4.6)), 3, y - r)
    for z in (z0 + r * .35, z1 - r * .45):
        block(x - r - 2, x + r + 2, z - r * .22, z + r * .22, y - r - 3, y + r, band, 2, .3, .6)
        for m in (-.6, 0, .6):
            ball((x + m * r, y - r - 3.5, z), (2.4, 2, 2.4), band, 6)


def dragon(at, m, size, mat="pinez", eye="gold"):
    """The head of a beast on a long neck that looks outwards (m = -1: left)."""
    x, y, z = at
    P = lambda a, b, c=0: (x + m * a * size, y + c * size, z + b * size)
    tube([P(-1.0, -.5), P(-.2, -.1), P(.55, .5), P(.75, 1.15), P(1.05, 1.55)], [(q * size, q * size * .8) for q in (.34, .33, .29, .26, .25)], mat, 12, 6)
    tube([P(.92, 1.56), P(1.45, 1.62), P(1.95, 1.50), P(2.15, 1.56)], [(q * size, q * size * .85) for q in (.29, .27, .18, .10)], mat, 12, 5)
    tube([P(1.05, 1.34), P(1.50, 1.24), P(1.88, 1.20)], [(q * size, q * size * .8) for q in (.17, .13, .06)], mat, 10, 5)
    tube([P(1.0, 1.72), P(.72, 2.0), P(.36, 2.02)], [q * size for q in (.14, .10, .03)], mat, 8, 5)
    tube([P(1.95, 1.62), P(2.18, 1.86), P(2.02, 2.02)], [q * size for q in (.10, .07, .03)], mat, 8, 5)
    ball(P(1.28, 1.72, -.24), (size * .10,) * 3, eye, 8)
    for i in range(6):
        t = i / 5
        ball(P(-.5 + .95 * t + .1, .22 + .85 * t, -.05), (size * .11,) * 3, mat, 7)


def rune_strokes(x, z, h, k, mat, y, turn_=0.0):
    """One made-up sign out of a staff and twigs."""
    marks = (((0, 1, .5, .75),), ((0, .9, .5, .6), (0, .6, .5, .3)), ((0, .5, .5, .8),), ((-.4, .35, .4, .65),), ((0, 1, .45, .8), (.45, .8, 0, .6)), ((0, .7, .5, 1), (0, .3, .5, .6)), ((-.4, .8, 0, 1), (0, 1, .4, .8)))[k % 7]
    c, s = math.cos(turn_), math.sin(turn_)
    at = lambda a, b: (x + (a * c - (b - .5) * s) * h, y, z + (a * s + (b - .5) * c) * h)
    for a, b, d, e in ((0, 0, 0, 1),) + marks:
        tube([at(a, b), at(d, e)], [h * .085] * 2, mat, 6, 1)


def rune_stone(x0, x1, sy0, sy1, y):
    """A standing stone, its top round and a little askew, with the serpent that carries the inscription around the picture."""
    z0, z1 = Z(sy1, y), Z(sy0, y)
    c, w = (x0 + x1) / 2, (x1 - x0) / 2
    skew = rnd.uniform(-.05, .05)
    top = lambda x: 1 - .20 * abs((x - c) / w) ** 3.2 + skew * (x - c) / w

    def shape(p):
        q = p.copy()
        k = (p[:, 2] - z0) / (z1 - z0)
        q[:, 2] = z0 + (p[:, 2] - z0) * (1 + (top(np.clip(p[:, 0], x0, x1)) - 1) * np.clip(k, 0, 1.1) ** 2)
        return q
    block(x0 - 16, x1 + 16, z0 - 10, z1 + 14, y + 2, y + 40, "rune", 13, 2.6, 5, 8, warp=shape)
    e = 1
    a = np.linspace(-1, 1, 40)
    tops = [(c + u * (w - 2), z0 + (z1 - z0 - 4) * top(c + u * w)) for u in a]
    path = [(x0 + 2, z0 + 6)] + tops + [(x1 - 2, z0 + 6)]
    # the painted ground inside
    v = [(px, y - 1 + e, pz) for px, pz in path]
    mesh("ground", v, [tuple(reversed(range(len(v))))], "heaven" if STATE["lit"] else "deep", False)
    body = "serpent" if STATE["lit"] else "relief"
    inner = [(c + (px - c) * .955, z0 + (pz - z0) * .965 + 2) for px, pz in path]
    pts = [(px, y - 5, pz) for px, pz in inner]
    tube(pts, [(5, 10)] * len(pts), body, 12, 2, side=np.array((0.0, 1.0, 0.0)))
    # the head bites into the lower right corner, the tail curls on the left
    hx, hz = inner[-1]
    tube([(hx, y - 6, hz + 10), (hx - 12, y - 9, hz - 2), (hx - 34, y - 9, hz - 2), (hx - 48, y - 8, hz + 4)], [(11, 7), (14, 8), (10, 7), (4, 4)], body, 10, 5)
    ball((hx - 18, y - 17, hz + 3), (3, 2, 3), "runes", 6)
    tx, tz = inner[0]
    tube([(tx, y - 5, tz + 8), (tx + 8, y - 7, tz - 4), (tx + 24, y - 7, tz - 2), (tx + 26, y - 7, tz + 10), (tx + 16, y - 7, tz + 10)], [(9, 5), (7, 5), (5, 4), (4, 3), (2, 2)], body, 9, 5)
    q = np.array(inner)
    L = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(q, axis=0), axis=1))])
    n = int(L[-1] / 17)
    for i in range(2, n - 1):
        s_ = L[-1] * i / n
        px, pz = np.interp(s_, L, q[:, 0]), np.interp(s_, L, q[:, 1])
        ax, az = np.interp(s_ + 4, L, q[:, 0]) - px, np.interp(s_ + 4, L, q[:, 1]) - pz
        rune_strokes(px, pz, 13, rnd.randrange(7), "runes", y - 10.1, math.atan2(az, ax))


# ---- the three pictures ----------------------------------------------------------------------------------------------

def spruce(x, sy, y, size):
    z = Z(sy, y)
    green, bark = ("leafy", "bark") if STATE["lit"] else ("relief", "relief")
    tube([(x, y - 3, z), (x, y - 4, z + size * .3)], [size * .05, size * .045], bark, 8, 1)
    n = 6
    for t in range(n):
        k = t / n
        low, high = z + size * (.16 + .74 * k), z + size * (.16 + .74 * k + .30 - .06 * k)
        w = size * .27 * (1 - .78 * k)
        m = 26
        v, f = [(x, y - 5, high)], []
        for i in range(m + 1):
            a = -1 + 2 * i / m
            jag = size * (.022 if i % 2 else -.012) * (1 - .4 * k)
            v += [(x + a * w * .5, y - 5 - 9 * math.sqrt(max(0, 1 - a * a)) * .6, (high + low) / 2), (x + a * w, y - 5 - 15 * math.sqrt(max(0, 1 - a * a)), low + abs(a) * size * .05 - jag), (x + a * w * .9, y, low + abs(a) * size * .05 + size * .02)]
        for i in range(m):
            p, q = 1 + 3 * i, 4 + 3 * i
            f += [(0, p, q), (p, p + 1, q + 1, q), (p + 1, p + 2, q + 2, q + 1)]
        g = 1 - .12 * (t % 2)
        mesh("spruce", v, f, green, False, (g, g, g))


def longship():
    import ship
    from cart import C as col
    s = ship.Shape()
    at = ship.hull(s, -88, 88, 18, 9, (22, 24), ("r1", "r2"), ("rdeck", "rdeck2", "r1", "rdeck", "r2"), rail="r3")
    W = ship.V
    s.tube([W(80, 0, 20), W(92, 0, 34), W(96, 0, 50), W(92, 0, 62), W(98, 0, 68)], [3.4, 3.0, 2.8, 3.0, 3.0], "r2", 10, 5)
    s.tube([W(97, 0, 69), W(106, 0, 70), W(114, 0, 66)], [(3.6, 3), (3.0, 2.6), (1.2, 1.2)], "r2", 10, 4)
    s.tube([W(95, 0, 72), W(89, 0, 77), W(83, 0, 77)], [1.8, 1.3, .4], "r2", 8, 4)
    s.tube([W(-80, 0, 20), W(-92, 0, 36), W(-94, 0, 52), W(-88, 0, 62), W(-80, 0, 60), W(-80, 0, 52)], [3.2, 2.8, 2.4, 2.0, 1.5, .8], "r2", 10, 5)
    ship.shields(s, at, range(-56, 62, 14), ("team", "canvas"), 7.6)
    ship.mast(s, -4, 9, 88, "r3", 2.0, ((-66, 0, 22), (70, 0, 22)))
    ship.square_sail(s, -4, 30, 84, 42, ("sail", "canvas"), belly=10, yaw=-14)
    return s, {**ship.LOOKS, "team": dict(color=(196, 26, 20))}


def campaigns(x0, x1, sy0, sy1, y):
    k = (sy1 - sy0) / 260
    c = (x0 + x1) / 2
    s, looks = longship()
    carve(s, looks, (c - 22 * k, sy0 + 192 * k), 1.55 * k, y, 28, 44, 9, 4, sub=0)
    waves(x0 + 26, x1 - 26, sy0 + 194 * k, y - 6, 3, 21 * k)
    ground(x0 + 24, x1 - 24, sy1 - 16, y, 12, 24)
    a, b = figure("s4-viking-chief", "walk", .3)
    carve(a, b, (x1 - 84 * k, sy1 - 14), 4.1 * k, y, 34, 40, 8, 16)


def free_play(x0, x1, sy0, sy1, y):
    k = (sy1 - sy0) / 260
    c = (x0 + x1) / 2
    spruce(x0 + 60 * k, sy1 - 22 * k, y - 2, 196 * k)
    carve_house(house("viking4", "cottage"), (c + 8 * k, sy1 - 18 * k), 1.62 * k, y, 30, 2, azimuth=62, elevation=13)
    ground(x0 + 24, x1 - 24, sy1 - 16, y, 12, 30)
    a, b = figure("s4-viking-worker", "work", .10)
    carve(a, b, (x0 + 74 * k, sy1 - 14), 3.5 * k, y, 30, 34, 8, 18)
    a, b = figure("s4-viking-worker", "walk_board", .3)
    carve(a, b, (x1 - 74 * k, sy1 - 14), 3.5 * k, y, 32, 214, 8, 18)


def ranked(x0, x1, sy0, sy1, y):
    k = (sy1 - sy0) / 260
    c = (x0 + x1) / 2
    # a drinking horn on chains instead of the wreath: the winner's
    ground(x0 + 24, x1 - 24, sy1 - 16, y, 12, 30)
    body = "gold" if STATE["lit"] else "relief"
    z = Z(sy0 + 62 * k, y)
    tube([(c + 30 * k, y - 8, z + 16 * k), (c + 14 * k, y - 10, z - 2 * k), (c - 10 * k, y - 10, z - 10 * k), (c - 34 * k, y - 8, z - 2 * k), (c - 42 * k, y - 6, z + 10 * k)], [(13 * k, 9), (11 * k, 8), (8 * k, 7), (5 * k, 5), (1.5, 1.5)], body, 14, 6)
    for dx, dz in ((26, 12), (-30, 0)):
        tube([(c + dx * k, y - 8, z + dz * k), (c + dx * k * .9, y - 5, Z(sy0 + 22 * k, y))], [2, 2], "rope" if STATE["lit"] else "relief", 7, 1)
    for m, t in ((-1, .34), (1, .50)):
        a, b = figure("s4-viking-chief", "fight", t)
        if m > 0:
            b = {**b, "team": dict(color=(38, 84, 150)), "hair": dict(color=(226, 200, 120))}
        carve(a, b, (c + m * 74 * k, sy1 - 14), 4.5 * k, y, 38, 30 if m < 0 else 150, 8, 14)


@register("s4-viking-worker", "s4", {**STOUT4, "head": 4.6}, {**VIKING, **R_.__dict__.get("GEAR", {}), **__import__("workers").IRONMEN}, __import__("workers").work(13))
def _(s, b, x):
    import workers
    face(s, b, brow="hair", nose=1.15)
    outfits.hair(s, b, "hair", "short", 1.1)
    beard(s, b, "hair", 1.1)
    limbs(s, b, shoes="boots", cuffs="glove", leggings=("trousers", 1.3, .4))
    tunic(s, b, low=-3.0)
    outfits.apron(s, b, "leather", top=.5, low=-4.4, wide=52, bib=36)
    belt(s, b)
    workers.craft(s, b, x)


# ---- the building ----------------------------------------------------------------------------------------------------

def turf(x0, x1, sy, y, deep=60, high=20):
    """Sods on the roof's edge, long grass on them."""
    z = Z(sy, y)
    x = x0
    while x < x1:
        w = rnd.uniform(34, 60)
        block(x, min(x + w, x1), z - high, z + rnd.uniform(-2, 3), y, y + deep, "sod", 8, 2.2, 5, 7)
        x += w
    n = int((x1 - x0) / 11)
    tufts([(rnd.uniform(x0, x1), sy + rnd.uniform(-2, 8), y + rnd.uniform(-2, deep * .6)) for _ in range(n)], high=20, count=11, spread=12)


def shingles(x0, x1, sy0, sy1, y0, y1, rows, wide):
    """A roof that comes down towards us: y0 at the ridge, y1 at the eaves."""
    for r_ in range(rows):
        t0, t1 = r_ / rows, (r_ + 1.35) / rows
        x = x0 - rnd.uniform(0, wide)
        while x < x1:
            w = wide * rnd.uniform(.8, 1.2)
            a, b = max(x, x0), min(x + w, x1)
            if b - a > 6:
                f = lambda t: y0 + (y1 - y0) * t - 7
                za, zb = Z(sy0 + (sy1 - sy0) * t0, f(t0)), Z(sy0 + (sy1 - sy0) * min(t1, 1.05), f(min(t1, 1.05)))
                lift = 6

                def lean(p, za=za, zb=zb, ya=f(t0), yb=f(min(t1, 1.05))):
                    q = p.copy()
                    k = (za - p[:, 2]) / (za - zb)
                    q[:, 1] = ya + (yb - ya) * k + p[:, 1] - lift * k
                    return q
                g = rnd.uniform(.72, 1.2)
                block(a + .7, b - .7, zb + rnd.uniform(-3, 3), za, 0, 7, "shingle", 2.5, .6, 1.8, 7, tint=(g, g, g * .97), warp=lean)
            x += w


def gate(x0, x1):
    c, y = (x0 + x1) / 2, -44
    R, spring, low = 176, 432, 636
    zc = Z(spring, y)
    R_.backing(c, zc, R + 8, x0 + 4, x1 - 4, Z(low, y), Z(214, y), y + 46, "tar")
    # upright planks with a round doorway cut out of them
    n = 13
    w = (x1 - x0) / n
    for i in range(n):
        a, b = x0 + i * w, x0 + (i + 1) * w
        near = min(abs(a - c), abs(b - c)) if (a - c) * (b - c) > 0 else 0
        m_ = max(abs(a - c), abs(b - c))
        if near >= R:
            block(a + .8, b - .8, Z(low + 8, y), Z(212, y), y, y + 60, "timberz", 4, .9, 2, 7, tint=(rnd.uniform(.8, 1.15),) * 3)
        else:
            z = zc + math.sqrt(max(0, (R + 2) ** 2 - min(near, R) ** 2))
            zl = zc + math.sqrt(max(0, (R + 2) ** 2 - min(m_, R) ** 2))
            top = Z(212, y)

            def cutout_(p, a=a, b=b, top=top):
                q = p.copy()
                d = np.sqrt(np.maximum(0, (R + 2) ** 2 - np.minimum(np.abs(p[:, 0] - c), R + 2) ** 2))
                edge = zc + d
                edge = np.where(np.abs(p[:, 0] - c) >= R + 2, Z(low + 8, y), edge)
                q[:, 2] = edge + p[:, 2] * (top - edge)
                return q
            block(a + .8, b - .8, 0, 1, y, y + 60, "timberz", .01, 0, 0, 3 if False else 6, warp=cutout_, tint=(rnd.uniform(.8, 1.15),) * 3)
    # the carved frame of the doorway: a band with a braid, iron at its feet
    arc = [(c - R - 14, Z(low + 4, y))] + [(c - (R + 14) * math.cos(a), zc + (R + 14) * math.sin(a)) for a in np.linspace(0, math.pi, 40)] + [(c + R + 14, Z(low + 4, y))]
    tube([(px, y - 6, pz) for px, pz in arc], [(9, 18)] * len(arc), "tarz", 12, 2, side=np.array((0.0, 1.0, 0.0)))
    braid(arc, 25, 3.6, "pinez", 23, 3, y - 13)
    for x in (x0 + 26, x1 - 26):
        post(x, 204, low - 2, 25, y - 28)
        block(x - 38, x + 38, Z(low + 24, y - 30), Z(low - 6, y - 30), y - 66, y + 20, "granite", 9, 2, 4)
    # eaves beam, shingles, ridge with two beasts
    yb = y - 62
    block(x0 - 20, x1 + 20, Z(222, yb), Z(190, yb), yb, y + 40, "timber", 5, 1, 2.4)
    braid([(x0 - 8, Z(206, yb)), (x1 + 8, Z(206, yb))], 17, 2.6, "pine", 26, 3, yb)
    shingles(x0 - 26, x1 + 26, 60, 194, y + 70, yb - 14, 5, 34)
    # boards behind them, so that no sky shows between two
    mesh("wall", [(x0 - 18, y + 84, Z(62, y + 84)), (x1 + 18, y + 84, Z(62, y + 84)), (x1 + 18, yb, Z(188, yb)), (x0 - 18, yb, Z(188, yb))], [(0, 1, 2, 3)], "tar", False)
    block(x0 - 12, x1 + 12, Z(64, y + 62), Z(46, y + 62), y + 48, y + 80, "timber", 6, 1, 2)
    for m, x in ((-1, x0 - 2), (1, x1 + 2)):
        dragon((x, y + 52, Z(57, y + 52)), m, 18.5)
    a, b = x0 + 40, x1 - 40
    yt = yb - 10
    block(a - 9, b + 9, Z(168, yt), Z(78, yt), yt, yt + 16, "tar", 5, .8, 2)
    frame(a, b, Z(160, yt), Z(86, yt), [(-5, yt + 1), (-5, yt - 4), (0, yt - 6), (4, yt - 4), (4, yt + 1)], "gold")
    for x in (a + 26, b - 26):
        for z in (Z(82, yt), Z(165, yt)):
            ball((x, yt - 5, z), (5, 3, 5), "iron", 8)
    RECTS["title"] = [a + 10, 90, b - 10, 158]
    RECTS["saved"] = [c - R, spring - R, c + R, low]
    block(x0 - 14, x1 + 14, Z(786, y - 34), Z(750, y - 34), y - 34, y + 60, "granite", 8, 1.6, 4)


def wall(x0, x1, bays):
    y, top, foot = 0, 344, 752
    x = x0 - 10
    while x < x1:  # split logs, upright
        w = rnd.uniform(26, 38)
        g = rnd.uniform(.75, 1.15)
        lathe(min(x + w / 2, x1 - 8), y + 48, [(w * .56, Z(foot + 30, y)), (w * .56, Z(foot - 100, y)), (w * .54, Z(top - 14, y))], "tarz", 18, None, (g * 1.6, g * 1.45, g * 1.35))
        x += w
    n = len(bays)
    step = (x1 - x0 - 44) / n
    xs = [x0 + 22 + step * i for i in range(n + 1)]
    yc = -30
    for i, x in enumerate(xs):
        block(x - 29, x + 29, Z(foot + 12, yc - 30), Z(662, yc - 30), yc - 30, 10, "granite", 9, 2, 4)
        post(x, top, 664, 19, yc)
    ya, h = -56, 58
    block(x0 - 12, x1 + 12, Z(top + 2, ya), Z(top - 16, ya), ya - 4, 60, "timber", 4, .9, 2)
    block(x0 - 4, x1 + 4, Z(top - 16, ya + 10), Z(top - 16 - h, ya + 10), ya + 10, 60, "tar", 2, .8, 1, 12)
    R_.frieze(x0 - 4, x1 + 4, top - 16 - h, h, ya + 8)
    block(x0 - 20, x1 + 20, Z(top - 16 - h, ya - 10), Z(top - 16 - h - 16, ya - 10), ya - 14, 60, "timber", 4, .9, 2)
    turf(x0 - 18, x1 + 18, 238, ya - 12, 74, 14)
    for (name, make), a, b in zip(bays, xs, xs[1:]):
        q0, q1 = a + 44, b - 44
        rune_stone(q0, q1, 372, 634, -4)
        make(q0 + 1, q1 - 1, 373, 633, -4)
        RECTS[name + "-relief"] = [q0 - 20, 352, q1 + 20, 650]
        RECTS[name] = [a + 34, 664, b - 34, 746]


def glow(x, sy, y, size=1.0):
    l = bpy.data.lights.new("fire", "POINT")
    l.energy, l.color, l.shadow_soft_size = 2.6e6 * size, (1, .50, .16), 12
    o = bpy.data.objects.new("fire", l)
    o.location = (x, y - 26, Z(sy, y) + 30 * size)
    bpy.context.collection.objects.link(o)


def cresset(x, sy, y, size=1.0):
    """A basket of iron with a fire in it."""
    z = Z(sy, y)
    for i in range(7):
        a = i * 2 * math.pi / 7
        c, s = math.cos(a) * size, math.sin(a) * size
        tube([(x + 6 * c, y + 6 * s, z - 24 * size), (x + 15 * c, y + 15 * s, z - 6 * size), (x + 13 * c, y + 13 * s, z + 8 * size)], [2, 2, 1.6], "iron", 6, 4)
    tube([(x, y, z - 24 * size), (x, y, z - 70 * size)], [4, 5], "iron", 8)
    for i in range(16):
        a, q = rnd.uniform(0, 6.28), rnd.random() * 10 * size
        h = size * rnd.uniform(18, 44) * (1.2 - q / 12 / size)
        bx, by = x + q * math.cos(a), y + q * math.sin(a)
        s = rnd.uniform(-5, 5)
        tube([(bx, by, z - 10 * size), (bx + s, by, z + h * .3), (bx - s * .6, by, z + h * .7), (bx + s * .7, by, z + h)], [5 * size, 6 * size, 3.4 * size, .3], "fire1" if q < 5 * size else "fire0", 8, 4)


def green():
    """The fires; what grows here grows on the roof."""
    glow(645, 470, -96)
    yield
    cresset(645, 470, -96)
    glow(1886, 330, -70)
    cresset(1886, 330, -70)


def room(w, h):
    """Logs between two carved posts, a beam with a braid above, granite below."""
    y = 0
    x = 20
    while x < w - 20:
        a = rnd.uniform(34, 48)
        g = rnd.uniform(.75, 1.15)
        lathe(min(x + a / 2, w - 34), y + 48, [(a * .56, Z(h - 70, y)), (a * .56, Z(h / 2, y)), (a * .54, Z(150, y))], "tarz", 18, None, (g * 1.6, g * 1.45, g * 1.35))
        x += a
    for x in (38, w - 38):
        block(x - 32, x + 32, Z(h - 96, -66), Z(h - 170, -66), -66, 10, "granite", 9, 2, 4)
        post(x, 210, h - 168, 22, -34)
    ya = -58
    block(4, w - 4, Z(212, ya), Z(98, ya), ya - 6, 50, "timber", 6, 1, 2.4, 14)
    for z in (108, 203):
        block(2, w - 2, Z(z + 5, ya - 8), Z(z - 5, ya - 8), ya - 12, ya, "bronze", 2, .3, .6, 14)
    turf(-4, w + 4, 66, ya - 14, 84, 26)
    block(10, w - 10, Z(h - 20, -66), Z(h - 130, -66), -66, -36, "tuff", 2, .3, 0, 30)
    R_.course([None] * 6, -14, w + 14, h - 108, h + 20, -96, [.9, 1.3, 1.1, 1.4, .8, 1.2], mat="granite", chip=(8, 1.8, 5))
    tufts([(rnd.uniform(0, w), h - 6, -110) for _ in range(30)] + [(rnd.uniform(0, w), h - 112, -72) for _ in range(14)])
    for x in (38, w - 38):
        glow(x, 430, -110, .8)


def boards():
    """Planks held by two straps of iron."""
    def board(mat, metal):
        def make(x0, x1, s0, s1):
            y = 3
            z0, z1 = Z(s1, y), Z(s0, y)
            block(x0, x1, z0, z1, y, y + 13, mat, 4, .5, 2.2, 7)
            if metal:
                rim_ = [(-3, y + 1), (-3, y - 4), (0, y - 5), (2, y - 4), (2, y + 1)]
                frame(x0 + 9, x1 - 9, z0 + 9, z1 - 9, rim_, metal)
            for x in (x0 + 5, x1 - 5):
                block(x - 7, x + 7, z0 - 5, z1 + 5, y - 5, y + 12, "bronze", 2, .4, .8)
                for z in (z0 + 8, z1 - 8):
                    ball((x, y - 6, z), (4, 3, 4), "bronze", 8)
        return make
    return dict(plain=board("pine", None), hot=board("redwood", "gold"), kept=board("woad", "gold"))


LIGHT = ((.74, .46, -.50), 3.3, (1, .70, .42), (.34, .42, .80), .52, (.8, .5, .34))
WALLS = dict(block="granite", board="plate", rim="bronze", gold="gold", hot="porphyry", kept="woad", bed="relief", groove="tar", good="green", pole="timberz", beam="timber", post="timberz", laid="plate", carved="timber")
REST = dict(chip=(9, 2, 4.6))
CREW = [("smith", "s4-viking-worker", "work", 8, 6), ("stone", "s4-viking-worker", "walk_stone", 14, 8), ("wood", "s4-viking-worker", "walk_board", 14, 8), ("back", "s4-viking-chief", "walk", 150, 1), ("chief", "s4-viking-chief", "walk", 14, 1)]
