# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""What the buildings for the tribes of The Settlers IV have in common: materials of each tribe, walls, roofs, goods,
glass and crystals. Made of the pieces of `kit.py`; `iv.py` renders the buildings."""
from kit import *
import kit

LIGHT4 = (.72, -.72, -1.0)
UP = V((0, 0, 1))


def polar(w, q=1.0, z=0.0):
    a = math.radians(w)
    return V((q * math.cos(a), q * math.sin(a), z))


# ---- materials -------------------------------------------------------------------------------------------------------

def common():
    material("coal", [(10, 11, 16), (34, 38, 50), (92, 100, 122)], (.5, .5, .5), 3, (.35, .75), .3, .45, crevice=.8)
    material("ember", [(110, 10, 0), (236, 74, 4), (255, 190, 60)], (.6, .6, .6), 3, (.35, .7), 0, glow=1.1, crevice=0)
    material("dark", [(6, 5, 5), (14, 10, 8)], bump=0, crevice=0)
    material("grass", [(20, 62, 8), (58, 128, 16), (120, 178, 40)], (.4, .4, .1), 2, (.3, .7), 0, crevice=.4)
    material("iron", [(40, 46, 56), (104, 114, 128), (196, 206, 216)], (.25, .25, .25), 4, (.3, .7), .25, .35, .55, crevice=.8)
    material("sack", [(110, 84, 44), (190, 156, 96), (238, 212, 154)], (.5, .5, .5), 5, (.3, .7), .5)
    material("rope", [(130, 90, 30), (214, 172, 84)], (1, 1, .3), 3, (.3, .7), .4)
    # clear colours; the tint of a piece says which
    material("glass", [(196, 200, 206), (255, 255, 255)], (.08, .08, .08), 2, (.3, .7), 0, .12, glow=.12, crevice=.5)
    material("gem", [(130, 130, 144), (236, 236, 246)], (.2, .2, .2), 2, (.35, .65), 0, .24, glow=.12, crevice=.5)
    material("pane", [(120, 120, 128), (255, 255, 255)], (.35, .35, .35), 5, (.3, .7), .3, .55, glow=.1, crevice=.7)
    material("cloth", [(170, 170, 170), (255, 255, 255)], (.3, .3, .3), 3, (.3, .7), .2)


RUBY, EMERALD, SAPPHIRE, AMETHYST, TOPAZ = (.95, .05, .12), (.06, .78, .26), (.1, .3, 1.0), (.62, .16, .95), (1.0, .66, .08)
GEMS = [RUBY, EMERALD, SAPPHIRE, AMETHYST]


def roman():
    material("stone", [(46, 42, 38), (116, 108, 94), (196, 188, 168)], (.26, .26, .26), 7, (.28, .72), 1.0)
    material("beam", [(70, 32, 4), (146, 80, 12), (206, 128, 30)], (.7, .7, .06), 5, (.3, .7), .5)
    material("board", [(90, 50, 8), (196, 134, 30), (250, 204, 88)], (.9, .9, .05), 5, (.3, .68), .6)
    material("bark", [(60, 18, 8), (146, 58, 28), (212, 118, 66)], (.7, .7, .07), 6, (.3, .7), 1.0)
    material("cut", [(150, 100, 52), (240, 206, 140)], (.6, .6, .6), 4, (.3, .7), .3)
    material("earth", [(30, 20, 8), (98, 68, 30), (170, 128, 62)], (.3, .3, .3), 7, (.28, .72), 1.0)
    material("slab", [(110, 94, 56), (180, 162, 112), (226, 210, 164)], (.4, .4, .4), 7, (.3, .7), .7)
    material("tile", [(84, 18, 6), (166, 50, 24), (226, 114, 72)], (.3, .3, .3), 5, (.3, .7), .5)
    material("ochre", [(84, 48, 12), (168, 116, 42), (232, 182, 88)], (.3, .3, .3), 5, (.3, .7), .5)
    material("slate", [(24, 58, 84), (70, 122, 152), (158, 200, 214)], (.3, .3, .3), 6, (.3, .7), .6)
    material("leaf", [(8, 70, 6), (34, 140, 18), (120, 214, 50)], (.3, .3, .3), 2, (.3, .7), 0, crevice=.6)
    material("clay", [(120, 48, 16), (200, 98, 40), (240, 160, 90)], (.3, .3, .3), 5, (.3, .7), .4)


def viking():
    material("stone", [(36, 40, 44), (104, 110, 116), (206, 212, 216)], (.3, .3, .3), 8, (.3, .7), 1.2)
    material("pave", [(120, 106, 88), (204, 190, 168), (250, 242, 224)], (.35, .35, .35), 6, (.28, .68), .7)
    material("timber", [(60, 22, 4), (156, 82, 14), (226, 150, 40)], (.7, .7, .06), 6, (.3, .7), .9)
    material("pale", [(110, 70, 44), (190, 144, 104), (244, 214, 176)], (.7, .7, .06), 6, (.3, .7), 1.0)
    material("umber", [(30, 14, 8), (88, 46, 24), (164, 100, 58)], (.7, .7, .06), 6, (.3, .7), .9)
    material("shingle", [(44, 24, 12), (112, 70, 40), (200, 150, 98)], (.6, .6, .08), 6, (.3, .7), .9)
    material("scale", [(26, 28, 32), (62, 66, 74), (124, 130, 142)], (.35, .35, .35), 7, (.3, .7), 1.0)
    material("steel", [(34, 44, 62), (84, 102, 132), (190, 206, 226)], (.3, .3, .06), 4, (.3, .7), .25, .3, .5, crevice=.8)
    material("cut", [(170, 110, 52), (248, 212, 150)], (.6, .6, .6), 4, (.3, .7), .3)
    material("moss", [(24, 44, 4), (84, 112, 18), (170, 190, 56)], (.4, .4, .4), 4, (.3, .7), .6)
    material("leaf", [(60, 74, 14), (134, 150, 50), (222, 226, 128)], (.3, .3, .3), 2, (.3, .7), 0, crevice=.7)
    material("bone", [(150, 144, 130), (246, 244, 236)], (.4, .4, .2), 3, (.3, .7), .3)
    material("copper", [(40, 26, 10), (130, 84, 30), (232, 176, 90)], (.3, .3, .3), 4, (.3, .7), .25, .3, .5, crevice=.8)


def mayan():
    material("stone", [(50, 42, 30), (156, 138, 106), (244, 230, 196)], (.4, .4, .4), 8, (.3, .7), 1.1)
    material("rosy", [(60, 50, 42), (162, 144, 122), (244, 230, 208)], (.4, .4, .4), 8, (.3, .7), 1.1)
    material("gold", [(128, 88, 36), (210, 162, 88), (254, 226, 160)], (.4, .4, .4), 6, (.28, .7), .8)
    material("amber", [(112, 66, 4), (204, 142, 18), (252, 208, 84)], (.35, .35, .35), 6, (.3, .7), 1.0)
    material("violet", [(52, 50, 74), (116, 114, 146), (190, 190, 214)], (.35, .35, .35), 7, (.3, .7), .9)
    material("slab", [(130, 56, 6), (228, 134, 34), (255, 196, 96)], (.3, .3, .3), 7, (.28, .7), .8)
    material("wood", [(38, 10, 6), (104, 36, 18), (170, 84, 48)], (.7, .7, .07), 6, (.3, .7), .9)
    material("straw", [(150, 88, 2), (248, 190, 22), (255, 240, 120)], (.4, .4, .12), 3, (.2, .6), 0, crevice=.45)
    material("paint", [(140, 16, 10), (214, 40, 20)], (.4, .4, .4), 4)
    material("jade", [(10, 84, 50), (40, 160, 90)], (.4, .4, .4), 4)
    material("rust", [(90, 30, 4), (170, 74, 14), (226, 124, 40)], (.4, .4, .4), 6)
    material("clay", [(110, 44, 12), (190, 92, 34), (236, 150, 78)], (.3, .3, .3), 5, (.3, .7), .4)
    material("brass", [(74, 46, 2), (176, 124, 14), (252, 214, 84)], (.2, .2, .2), 4, (.3, .7), .25, .3, .5, crevice=.9)
    material("steel", [(40, 46, 56), (112, 124, 138), (214, 226, 232)], (.2, .2, .2), 5, (.3, .7), .3, .3, .5, crevice=.9)
    material("leaf", [(4, 60, 8), (20, 124, 24), (90, 200, 60)], (.3, .3, .3), 2, (.3, .7), 0, crevice=.6)


def trojan():
    material("plaster", [(130, 122, 126), (222, 216, 214), (255, 252, 246)], (.14, .14, .14), 8, (.22, .55), .6)
    material("blue", [(46, 50, 72), (116, 122, 154), (196, 202, 224)], (.35, .35, .35), 8, (.3, .7), 1.0)
    material("rose", [(66, 48, 40), (150, 118, 98), (214, 184, 160)], (.35, .35, .35), 8, (.3, .7), 1.0)
    material("flag", [(62, 62, 66), (134, 132, 130), (206, 204, 196)], (.35, .35, .35), 7, (.3, .7), 1.0)
    material("cream", [(150, 130, 100), (216, 202, 172), (252, 244, 222)], (.3, .3, .3), 6, (.26, .66), .6)
    material("wood", [(48, 24, 8), (118, 68, 24), (180, 120, 56)], (.7, .7, .07), 6, (.3, .7), .9)
    material("twig", [(34, 16, 4), (108, 64, 20), (206, 154, 70)], (.4, .4, .12), 3, (.25, .7), 0, crevice=1.2)
    material("cut", [(150, 100, 52), (236, 196, 130)], (.6, .6, .6), 4, (.3, .7), .3)
    material("earth", [(24, 16, 10), (76, 54, 34), (140, 108, 70)], (.4, .4, .4), 8, (.3, .7), 1.2)
    material("tile", [(74, 22, 8), (168, 62, 26), (228, 132, 78)], (.35, .35, .35), 6, (.3, .7), .8)
    material("orange", [(82, 38, 14), (164, 88, 42), (222, 150, 96)], (.35, .35, .35), 6, (.3, .7), .8)
    material("steel", [(26, 34, 50), (70, 86, 114), (184, 200, 222)], (.25, .25, .25), 5, (.3, .7), .3, .3, .5, crevice=.8)
    material("leaf", [(40, 66, 8), (110, 140, 24), (200, 206, 70)], (.3, .3, .3), 2, (.3, .7), 0, crevice=.7)
    material("pot", [(96, 14, 8), (178, 48, 28), (236, 122, 80)], (.3, .3, .3), 4, (.3, .7), .25, .4)
    material("brass", [(74, 46, 2), (190, 134, 20), (255, 220, 96)], (.2, .2, .2), 4, (.3, .7), .25, .3, .5, crevice=.9)


WARM = [(1, 1, 1), (1.14, 1.02, .88), (.8, .8, .86), (.92, .98, .9), (1.15, 1.12, 1.05)]
TAN = [(1, 1, 1), (1.1, 1.05, .9), (.78, .78, .8), (.95, .98, .9), (1.14, 1.12, 1.1), (.9, .85, 1.0)]
COOL = [(1, 1, 1), (.85, .85, .9), (1.12, 1.1, 1.08), (1, .95, .92)]
GREY = [(1, 1, 1), (.72, .74, .78), (1.25, 1.24, 1.2), (.9, .9, .96), (1.05, 1.0, .92)]
WOODS = [(1, 1, 1), (.72, .64, .58), (1.25, 1.12, .96), (.9, .8, .7), (1.1, .9, .75)]


# ---- walls and roofs -------------------------------------------------------------------------------------------------

def around(x0, y0, x1, y1):
    """The four sides of a rectangle, outside on the right: left (lit), front right (in shade), and the two behind."""
    return ((x0, y1), (x0, y0)), ((x0, y0), (x1, y0)), ((x1, y0), (x1, y1)), ((x1, y1), (x0, y1))


def face(a, b):
    """Along and outwards of a wall from a to b."""
    d = V((b[0] - a[0], b[1] - a[1], 0)).normalized()
    return d, V((d.y, -d.x, 0))


def walls(lay, x0, y0, x1, y1, z0, z1, skip=(), inside=3):
    """`lay(a, b, z0, z1, skip)` builds one side; skip = {side: function(along, z)} for doors and windows."""
    if inside:
        core("dark", x0 + inside, y0 + inside, x1 - inside, y1 - inside, z0, z1 - 1)
    for i, (a, b) in enumerate(around(x0, y0, x1, y1)):
        lay(a, b, z0, z1, dict(skip).get(i))


def hole(*holes):
    """A skip function: (from, to, below, above) along a wall."""
    return lambda q, z: any(a < q < b and c < z < d for a, b, c, d in holes)


def pitch(x0, y0, x1, y1, H, R, axis="y", over=6, front=6):
    """The two slopes of a gable roof as (corner at the ridge, along the ridge, down to the eaves); the first one is the
    slope the light falls on (axis y) or the one behind (axis x)."""
    out = []
    if axis == "y":
        m, half = (x0 + x1) / 2, (x1 - x0) / 2
        for s in (-1, 1):
            out.append((V((m, y0 - front, H + R)), V((0, y1 - y0 + 2 * front, 0)), V((s * (half + over), 0, -(half + over) * R / half))))
    else:
        m, half = (y0 + y1) / 2, (y1 - y0) / 2
        for s in (1, -1):
            out.append((V((x0 - front, m, H + R)), V((x1 - x0 + 2 * front, 0, 0)), V((0, s * (half + over), -(half + over) * R / half))))
    return out


def gables(lay, x0, y0, x1, y1, H, R, axis="y", steps=4, back=0):
    """The triangles of a wall under a gable roof."""
    m = (x0 + x1) / 2 if axis == "y" else (y0 + y1) / 2
    half = (x1 - x0) / 2 if axis == "y" else (y1 - y0) / 2
    for i in range(steps):
        z0, z1 = H + R * i / steps, H + R * (i + 1) / steps
        w = half * (1 - (i + .55) / steps)
        if w < 2:
            continue
        if axis == "y":
            lay((m - w, y0 + back), (m + w, y0 + back), z0, z1, None)
            lay((m + w, y1 - back), (m - w, y1 - back), z0, z1, None)
        else:
            lay((x0 + back, m + w), (x0 + back, m - w), z0, z1, None)
            lay((x1 - back, m - w), (x1 - back, m + w), z0, z1, None)


def timbers(mat, x0, y0, x1, y1, H, R, axis="y", q=2.4, over=6, front=6, frame=False, z=0, between=2, ridge=True, make=None, lift=1.5):
    """The skeleton: corner posts, plates, rafters at the ends, ridge; in the frame also posts and rafters between."""
    B = make or (lambda a, b, w=q: beam(mat, a, b, w))
    for x, y in ((x0, y0), (x1, y0), (x0, y1), (x1, y1)):
        B((x, y, z), (x, y, H), q * 1.15)
    for a, b in around(x0, y0, x1, y1):
        B((*a, H), (*b, H), q)
        if frame:
            for i in range(1, between + 1):
                p = V((*a, 0)).lerp(V((*b, 0)), i / (between + 1))
                B(p + UP * z, p + UP * H, q * .85)
    if R:
        long = (y1 - y0 if axis == "y" else x1 - x0) + 2 * front
        ends = [.0, 1.0] + ([(i + 1) / (between + 2) for i in range(between + 1)] if frame else [])
        for a, u, w in pitch(x0, y0, x1, y1, H + lift, R, axis, over, front):
            for t in ends:
                B(a + u * t, a + u * t + w, q)
        a, u, _ = pitch(x0, y0, x1, y1, H + lift, R, axis, over, front)[0]
        if ridge:
            e = u.normalized() * 3
            B(a - e + UP * .6, a + u + e + UP * .6, q * 1.1)


def sheet(mat, corner, along, down, below=.6, tint=(1, 1, 1)):
    """One closed face under the cover of a slope, so that nothing shines through."""
    c, u, w = V(corner), V(along), V(down)
    n = u.cross(w).normalized()
    n = n if n.z > 0 else -n
    c = c - n * below
    m = 14
    pts = [c + u * i / m + w * j / 6 for j in range(7) for i in range(m + 1)]
    piece(mat, pts, [(j * (m + 1) + i, j * (m + 1) + i + 1, (j + 1) * (m + 1) + i + 1, (j + 1) * (m + 1) + i) for j in range(6) for i in range(m)], vary=0, tint=tint)


def normal(along, down):
    n = V(along).cross(V(down)).normalized()
    return n if n.z > 0 else -n


class warp:
    """Moves every point that is built inside the `with`: f(x, y, z) -> (x, y, z), in the coordinates of the picture."""
    def __init__(self, f):
        self.f = f

    def __enter__(self):
        self.before = {k: p["n"] for k, p in PILES.items()}

    def __exit__(self, *_):
        for k, p in PILES.items():
            for i in range(self.before.get(k, 0), p["n"]):
                p["v"][i] = self.f(*p["v"][i])


def hanging(axis, a, b, z0, z1, amount):
    """A roof whose ends rise: nothing at the height z0, `amount` at the height z1 (axis 0: x, 1: y)."""
    m, half = (a + b) / 2, (b - a) / 2
    def f(x, y, z):
        q = ((x, y)[axis] - m) / half
        return x, y, z + amount * q * q * max(0, min(1.3, (z - z0) / (z1 - z0)))
    return f


def hip(mat, x0, y0, x1, y1, z0, z1, tip, out, rows, wide, tints, thick=1.8, vary=.25, edge=None, lift=2.6):
    """Four slopes that lean together; `tip`: how far they end before the middle of the short side meets; edge:
    material of the stones over the edges."""
    for a, b in around(x0, y0, x1, y1):
        d, o = face(a, b)
        u, v = V((*a, 0)), V((*b, 0))
        low, low2 = u + (o - d) * out + UP * z0, v + (o + d) * out + UP * z0
        high, high2 = u + (d - o) * tip + UP * z1, v - (d + o) * tip + UP * z1
        piece("dark", [low, low2, high2, high], [(0, 1, 2, 3)], vary=0)
        for k in range(rows):
            t0, t1 = k / rows, min(1, (k + 1.25) / rows)
            p, q = low.lerp(high, t0), low2.lerp(high2, t0)
            m = max(1, round((p - q).length / wide))
            for i in range(-1, m + 1):
                s0, s1 = max(0, (i + .5 * (k % 2)) / m), min(1, (i + 1 + .5 * (k % 2)) / m)
                if s1 - s0 < .2 / m:
                    continue
                e0, e1 = p.lerp(q, s0 + .02 / m), p.lerp(q, s1 - .04 / m)
                w = low.lerp(high, t1).lerp(low2.lerp(high2, t1), (s0 + s1) / 2) - (e0 + e1) / 2
                up = d.cross(w).normalized()
                up = up if up.z > 0 else -up
                box(mat, e0 + up * (lift + r(0, .6)), e1 - e0, up * thick, w - up * lift * .9, .6, .4, tint=rnd.choice(tints), vary=vary)
        if edge:
            for i in range(rows + 1):
                p, q = low.lerp(high, i / (rows + 1)), low.lerp(high, (i + 1.1) / (rows + 1))
                box(edge, p + UP * lift - (d + o) * 1.9, (d + o) * 3.8, UP * 2.6 - (o - d) * 1.4, q - p, .8, .4, tint=rnd.choice(tints), vary=vary)


def staves(mat, profile, n, tints=None, thick=1.2, a0=0, a1=360, vary=.25, turn=0):
    """Upright boards round a body: [(radius, z)…] from below to the top."""
    full = a1 - a0 >= 360
    for i in range(n):
        w0, w1 = a0 + (a1 - a0) * i / n + turn, a0 + (a1 - a0) * (i + .93) / n + turn
        vs, fs = [], []
        bump = r(-.25, .25)
        for q, z in profile:
            for w, k in ((w0, 0), ((w0 + w1) / 2, .25), (w1, 0)):
                vs.append(polar(w, q + k + bump, z))
        for j in range(len(profile) - 1):
            for k in (0, 1):
                fs.append((j * 3 + k, j * 3 + k + 1, j * 3 + k + 4, j * 3 + k + 3))
        piece(mat, vs, fs, [polar(w0 + 90), polar(w0), UP], vs[0], tint=rnd.choice(tints) if tints else (1, 1, 1), vary=vary)
    if full:
        q, z = profile[-1]
        lathe("dark", [(q - thick, profile[0][1]), (q - thick, z - .4), (.1, z - .4)], 16, vary=0)


def cap(mat, wall, x, y, radius, z0, z1, rows, wide, tints, z=0, lift=1.6, belly=0, top=.5, round_=False):
    """A round roof of tiles or stones that overlap."""
    with at(x, y, z):
        lathe("dark", [(radius - 1, z0), *(((radius + (top - radius) * t + belly * 4 * t * (1 - t)) - 1, z0 + (z1 - z0) * t - .8) for t in (.25, .5, .75, 1))], 24, vary=0)
        for k in range(rows):
            t0, t1 = k / rows, (k + 1.3) / rows
            f = lambda t: V((radius + (top - radius) * t + belly * 4 * t * (1 - t), 0, z0 + (z1 - z0) * t))
            p, q = f(t0), f(min(t1, 1))
            n = max(5, round(2 * math.pi * p.x / wide))
            for i in range(n):
                w = 360 * (i + .5 * (k % 2) + r(-.06, .06)) / n
                o, d = polar(w), polar(w + 90)
                low, high = o * p.x + UP * p.z, o * q.x + UP * q.z
                s = high - low
                up = d.cross(s).normalized()
                up = up if up.dot(o + UP) > 0 else -up
                half, half2 = math.pi * p.x / n * .95, math.pi * max(q.x, .3) / n * .98
                jog = r(0, .7)
                a = [low - d * half, low + d * half, high + d * half2, high - d * half2]
                vs = [a[0] + up * (lift + jog), a[1] + up * (lift + jog), a[2] + up * .3, a[3] + up * .3]
                vs += [a[0] + up * (jog - .2), a[1] + up * (jog - .2)]
                if round_:                    # the lower end is pointed
                    m = low - s.normalized() * half * .7
                    vs += [m + up * (lift + jog), m + up * (jog - .2)]
                    fs = [(0, 6, 1, 2, 3), (4, 7, 6, 0), (7, 5, 1, 6), (0, 3, 4), (1, 5, 2)]
                else:
                    fs = [(0, 1, 2, 3), (4, 5, 1, 0), (0, 3, 4), (1, 5, 2)]
                piece(mat, vs, fs, [d, up, s], low, tint=rnd.choice(tints), vary=.25)


def disc(mat, radius, rings, wide, tints, z=0, thick=1.6, a0=0, a1=360, gone=0, inner=0, skip=None):
    """Paving in rings."""
    step = (radius - inner) / rings
    for k in range(rings):
        q0, q1 = inner + k * step, inner + (k + 1) * step
        n = max(3, round(math.radians(a1 - a0) * (q0 + q1) / 2 / wide))
        for i in range(n):
            w0, w1 = a0 + (a1 - a0) * (i + .5 * (k % 2)) / n, a0 + (a1 - a0) * (i + .94 + .5 * (k % 2)) / n
            if rnd.random() < gone or skip and skip(polar((w0 + w1) / 2, (q0 + q1) / 2)):
                continue
            h = z + thick * r(.7, 1.1)
            c = [polar(w0, q0 + .4), polar(w1, q0 + .4), polar(w1, q1 - .2), polar(w0, q1 - .2)]
            mid = sum(c, V((0, 0, 0))) / 4
            top = [p.lerp(mid, .1) + UP * h for p in c]
            low = [p + UP * z for p in c]
            piece(mat, top + low, [(0, 1, 2, 3)] + [((j + 1) % 4, j, 4 + j, 4 + (j + 1) % 4) for j in range(4)], tint=rnd.choice(tints), vary=.22)


def flags(mat, inside, x0, y0, x1, y1, size, tints, z=0, gone=.06, thick=1.4, long=1.25):
    """Rectangular paving stones, where `inside(x, y)`."""
    y, row = y0, 0
    while y < y1:
        h = size * r(.85, 1.1)
        x = x0 - r(0, size)
        while x < x1:
            w = size * long * r(.7, 1.3)
            if inside(x + w / 2, y + h / 2) and rnd.random() > gone:
                box(mat, (x, y, z - 1), (w - .5, 0, 0), (0, h - .5, 0), (0, 0, thick + 1 + r(-.3, .3)), .7, .35, tint=rnd.choice(tints), vary=.22)
            x += w
        y += h
        row += 1


def cobbles(mats, inside, x0, y0, x1, y1, size, tints, z=0):
    y, row = y0, 0
    while y < y1:
        x = x0 + (row % 2) * size * .8
        while x < x1:
            px, py = x + r(-1, 1) * size * .2, y + r(-1, 1) * size * .2
            if inside(px, py):
                a = r(0, 90)
                rock(rnd.choice(mats), (px, py, z), (size * r(.75, 1.0), size * r(.6, .85), 1.6), .72, .3, (polar(a), polar(a + 90), UP), tint=rnd.choice(tints), vary=.3)
            x += size * 1.55
        y += size * 1.25
        row += 1


def ragged(x0, y0, x1, y1, bite=7, corner=None):
    """Inside of a yard whose edge is not straight."""
    def inside(x, y):
        e = bite * noise.noise((x * .07, y * .07, 4)) + bite * .4
        return x0 + e < x < x1 and y0 + e < y < y1 and (corner is None or x + y < corner)
    return inside


# ---- parts of the tribes' houses --------------------------------------------------------------------------------------

def pier(mat, x, y, s, high, rows, tints, top=None, bevel=1.2):
    """A pillar of blocks."""
    for i in range(rows):
        j = r(-.4, .4)
        box(mat, (x - s / 2 + j, y - s / 2 + j, high * i / rows), (s, 0, 0), (0, s, 0), (0, 0, high / rows - .4), bevel, .5, tint=rnd.choice(tints))
    if top:
        box(top, (x - s / 2 - 1.6, y - s / 2 - 1.6, high), (s + 3.2, 0, 0), (0, s + 3.2, 0), (0, 0, 3), 1, .4, tint=(1.12, 1.1, 1.05))


def heads(mat, mid, y, e, z, size=1.0):
    """Two carved beams that cross over a gable."""
    for s in (-1, 1):
        bent(mat, (mid - s * 9 * size, y, z - 9 * size), (mid + s * 5 * size, y + e * 2, z + 5 * size), (mid + s * 13 * size, y + e * 5, z + 21 * size), [q * size for q in (3.2, 3.6, 4, 4.2, 4, 3.6, 3.8, 4.4, 3.4, 1.4)], 9, caps="cut")


def viking_roof(x0, y0, x1, y1, H, R, cover, tints, columns, rows, over, front, frame, rise=9, wood="pale", size=1.0, **k):
    """A steep roof whose ridge hangs, with rims of steel and crossed beams at its ends; the ridge runs along y."""
    mid, peak, half = (x0 + x1) / 2, H + R + 3, (x1 - x0) / 2
    s_ = R / half
    B = lambda a, b, q=2.6: beam(wood, a, b, q)
    with warp(hanging(1, y0 - front, y1 + front, H - 14, peak, rise)):
        for t in ((y0 - front + 2, y1 + front - 2) if not frame else (y0 - front + 2, y0, (y0 + y1) / 2, y1, y1 + front - 2)):
            for s in (-1, 1):
                B((mid, t, peak), (mid + s * (half + over), t, H + 3 - over * s_))
        for s in (-1, 1):
            tube(wood, ((mid + s * half, y0 - front, H + 1), (mid + s * half, y1 + front, H + 1)), 2.8, 8, "cut")
        tube(wood, ((mid, y0 - front, peak), (mid, y1 + front, peak)), 3, 9, "cut")
        for y, e in ((y0 - front, -1), (y1 + front, 1)):
            heads(wood, mid, y, e, peak, size)
        if frame:
            return
        for a, u, w in pitch(x0, y0, x1, y1, H + 4, R, "y", over + 1, front):
            n = normal(u, w)
            sheet("dark", a, u, w)
            tiles(cover, a, u, w, columns, rows, 1.9, tints, askew=2, lift=2, **k)
            e = u.normalized()
            for q in (1, u.length - 1):
                p = a + e * (q - 3.4) + n * 3
                box("steel", p, e * 6.8, n * 1.5, w, .5, .2)
                for t in (.06, .5, .94):
                    rock("bone", p + e * 3.4 + n * 2 + w * t, (1.5, 1.5, 1.5), 1, 0)
        for s in (0, 1):
            planks("steel", (mid - 4.6 * (1 - s), y0 - front + 5, peak + 4 + 2.8 * s), (0, y1 - y0 + 2 * front - 10, 0), (4.6, 0, 2.8 - 5.6 * s), 1, 1, [(.5, .5, .54), (.62, .62, .66), (.44, .44, .5)], gap=.1, ragged=0, parts=8, warp=.2)


GREYS = [(1, 1, 1), (.72, .72, .78), (1.3, 1.28, 1.3), (.9, .88, .92), (1.1, 1.0, .95), (.8, .86, .8)]
DARK = [(1, 1, 1), (.76, .7, .66), (1.25, 1.12, 1), (.9, .8, .74), (1.1, .85, .7)]


def fret(a, b, z, high, out=1.6, back=(.42, .3, .27), line="rosy", tints=TAN):
    """A band with a winding line cut in stone, along a wall from a to b."""
    d, o = face(a, b)
    L = (V((*b, 0)) - V((*a, 0))).length
    n = max(1, round(L / high / 1.2))
    w = L / n
    for k in range(n):
        p = V((*a, z)) + d * k * w
        box("rust", p - o * .6, o * out, UP * high, d * w, .1, .05, tint=back)
        c = rnd.choice(tints)
        for x0, x1, y0, y1 in ((0, 1, 0, .16), (0, .15, .16, 1), (.15, .8, .84, 1), (.65, .8, .34, .84), (.36, .65, .34, .5)):
            box(line, p + d * x0 * w + UP * y0 * high + o * (out - 1), o * 1.7, UP * (y1 - y0) * high, d * (x1 - x0) * w, .3, .12, tint=c)


def carved(p, d, o, w, h, line="rosy", back=(.42, .3, .27), tint=(1, 1, 1)):
    """One stone with a square coil cut in it: p its lower corner, d along, o outwards."""
    p, t = V(p), .16
    box("rust", p - o * .6, o * 1.6, UP * h, d * w, .1, .05, tint=back)
    for x0, x1, y0, y1 in ((0, 1, 0, t), (0, t, t, 1), (t, 1, 1 - t, 1), (1 - t, 1, .3, 1 - t), (.38, 1 - t, .3, .46), (.38, .54, .46, .66)):
        box(line, p + d * x0 * w + UP * y0 * h + o * .6, o * 1.8, UP * (y1 - y0) * h, d * (x1 - x0) * w, .3, .1, tint=tint)


def glyphs(p, d, o, w, h, size=3.6):
    """A panel of small raised signs, some of them painted."""
    p = V(p)
    box("rust", p - o * .6, o * 1.4, UP * h, d * w, .1, .05, tint=(.4, .28, .25))
    m, n = max(1, round(w / size)), max(1, round(h / size))
    for i in range(m):
        for j in range(n):
            if rnd.random() < .12:
                continue
            c = rnd.choice(("rosy", "rosy", "rosy", "stone", "paint", "jade", "brass"))
            u, v = r(.5, .95), r(.5, .95)
            box(c, p + d * (i + r(0, 1 - u)) * w / m + UP * (j + r(0, 1 - v)) * h / n + o * .5, o * r(1.0, 1.9), UP * h / n * v, d * w / m * u, .4, .2)


def cube(x, y, z, s=11, h=10):
    """A stone at a corner of a parapet, a coil cut in the two sides one sees."""
    box("rosy", (x - s / 2, y - s / 2, z), (s, 0, 0), (0, s, 0), (0, 0, h), 1, .3, tint=rnd.choice([(1.1, 1.08, 1.02), (1, 1, 1)]))
    carved((x - s / 2, y + s / 2 - 1.4, z + 1.2), V((0, -1, 0)), V((-1, 0, 0)), s - 2.8, h - 2.6, tint=(1.1, 1.08, 1.02))
    carved((x - s / 2 + 1.4, y - s / 2, z + 1.2), V((1, 0, 0)), V((0, -1, 0)), s - 2.8, h - 2.6, tint=(1.1, 1.08, 1.02))


def sun(c, q):
    """A golden sun with a face, on a wall that looks to the left."""
    c = V(c)
    pt = lambda w, s, x=0: c + V((-x, -s * math.cos(math.radians(w)), s * math.sin(math.radians(w))))
    poly("rust", [pt(w, q * 1.12) for w in range(0, 360, 20)], tint=(.5, .3, .25))
    for i in range(12):                       # rays
        w, s = i * 30, q * (1.5 if i % 2 == 0 else 1.28)
        piece("brass", [pt(w - 11, q * .8, .6), pt(w + 11, q * .8, .6), pt(w, s, .6), pt(w, q * .9, 2.4)], [(0, 3, 2), (3, 1, 2), (0, 1, 3)], vary=.15)
    rock("brass", c - V((.6, 0, 0)), (2.6, q * .82, q * .82), 1, .02, vary=0)
    for e in (-1, 1):
        rock("jade", pt(90, q * .2, 3) + V((0, e * q * .34, 0)), (1, q * .17, q * .13), 1, 0, vary=0)
    box("brass", pt(270, q * .16, 2.6) - V((0, q * .1, 0)), (-1.6, 0, 0), (0, q * .2, 0), (0, 0, q * .34), .4, .1, vary=0)
    box("dark", pt(270, q * .5, 2.3) - V((0, q * .3, 0)), (-1, 0, 0), (0, q * .6, 0), (0, 0, q * .16), 0, 0, vary=0)


def talud(x0, y0, x1, y1, z, high, out, skip=()):
    """The foot of a wall that leans against it, in rows of cut stones."""
    rows = max(2, round(high / 6.4))
    for i in range(rows):
        e = 1 + out * (1 - i / rows)
        for k, (a, b) in enumerate(around(x0 - e, y0 - e, x1 + e, y1 + e)[:2]):
            s = dict(skip).get(k)
            ashlar("stone", a, b, z + high * i / rows, z + high * (i + 1) / rows, 7, 11, 5 + out / rows, (lambda q, h, s=s, e=e: s(q - e, h)) if s else None, TAN, bevel=1.1)


def reed_roof(x0, y0, x1, y1, H, R, over=7, front=8, tones=None):
    """A roof of bundled reed over boards, the bundles of the ridge bent over it and tied with cord; the ridge runs
    along y."""
    tones = tones or [(1, 1, 1), (.72, .64, .56), (1.2, 1.12, .95), (.88, .84, .62), (.56, .48, .4)]
    mid, half, peak, L = (x0 + x1) / 2, (x1 - x0) / 2 + over, H + R, y1 - y0 + 2 * front
    k = R / ((x1 - x0) / 2)
    for s in (-1, 1):
        a, u, w = V((mid, y0 - front, peak + 2)), V((0, L, 0)), V((s * half, 0, -k * half))
        n = normal(u, w)
        sheet("wood", a, u, w, 1, (.36, .32, .28))
        straw("twig", slope(a + n * 1.5, u, w, 1.5), L, 6, 21, 1.8, .8, tones, 2, .12)
        for t in (.42, .74):                  # cords
            p = a + w * t + n * 4.4
            tube("rope", [p + u * i / 28 + w.normalized() * (1.7 if i % 2 else -1.7) + n * r(-.4, .4) for i in range(29)], .7, 5, wobble=0, tint=(.92, .84, .72))
    m = int(L / 3)
    for i in range(m):
        y = y0 - front + (i + .5) * L / m
        c = rnd.choice([(1.1, .84, .66), (.9, .66, .5), (1.24, .98, .76), (.72, .54, .42)])
        g = r(-.6, .6)
        tube("twig", [(mid + j * 3.6, y + r(-.3, .3), peak + 7 + g - (abs(j) ** 1.35) * 1.55 * k) for j in range(-5, 6)], [1.1, 1.7, 1.9, 1.9, 2, 2, 2, 1.9, 1.9, 1.7, 1.1], 6, "cut", .1, tint=c)
    for s in (-1, 1):
        tube("rope", [(mid + s * 12 + (i % 2) * 1.6, y0 - front + L * i / 34, peak + 9 - 3.3 ** 1.35 * 1.55 * k) for i in range(35)], .7, 5, wobble=0, tint=(.92, .84, .72))


def crazy(mat, inside, x0, y0, x1, y1, size, tints, z=0, bed="earth", bed_tint=(1, 1, 1), gap=.9, thick=1.6):
    """Paving of broken slabs that fit into each other, on a bed that shows in the joints."""
    pts, y, row = [], y0 - size, 0
    while y < y1 + size:
        x = x0 - size + (row % 2) * size * .55
        while x < x1 + size:
            pts.append((x + r(-.3, .3) * size, y + r(-.3, .3) * size))
            x += size * 1.12
        y += size
        row += 1
    for px, py in pts:
        if not inside(px, py):
            continue
        cell = [(px - 2 * size, py - 2 * size), (px + 2 * size, py - 2 * size), (px + 2 * size, py + 2 * size), (px - 2 * size, py + 2 * size)]
        for qx, qy in pts:
            nx, ny = qx - px, qy - py
            e = nx * nx + ny * ny
            if e == 0 or e > (3 * size) ** 2:
                continue
            side = [(cx - px) * nx + (cy - py) * ny - e / 2 for cx, cy in cell]
            out = []
            for i in range(len(cell)):
                j = (i + 1) % len(cell)
                if side[i] <= 0:
                    out.append(cell[i])
                if side[i] * side[j] < 0:
                    t = side[i] / (side[i] - side[j])
                    out.append(tuple(cell[i][c] + (cell[j][c] - cell[i][c]) * t for c in (0, 1)))
            cell = out
        m = V((sum(c[0] for c in cell) / len(cell), sum(c[1] for c in cell) / len(cell), 0))
        ring_ = [V((*c, 0)) - m for c in cell]
        k, h = len(cell), z + r(-.3, .3)
        inner = lambda q, d: q * max(0, 1 - d / max(q.length, .01))
        piece(bed, [m + q * 1.16 + UP * (z - .6) for q in ring_], [tuple(range(k))], tint=bed_tint, vary=.12)
        vs = [m + inner(q, gap) + UP * (z - .6) for q in ring_] + [m + inner(q, gap) + UP * (h + thick - .8) for q in ring_] + [m + inner(q, gap + 1.2) + UP * (h + thick) for q in ring_]
        piece(mat, vs, [(i + l * k, (i + 1) % k + l * k, (i + 1) % k + (l + 1) * k, i + (l + 1) * k) for l in (0, 1) for i in range(k)] + [tuple(range(2 * k, 3 * k))], tint=rnd.choice(tints), vary=.2)


def boulders(mat, places, tints=None, blooms=None):
    """Stones at the foot of a wall (x, y, size)…, between them grass and flowers."""
    for i, (x, y, s) in enumerate(places):
        rock(mat, (x, y, s * .3), (s, s * .8, s * .66), .74, .4, (polar(x * 7), polar(x * 7 + 90), UP), tint=rnd.choice(tints or GREYS))
        if blooms and i % 2 == 0:
            grass("grass", x + 2, y - s, 9, 9, 3)
            leaves("cloth", [(x + r(-4, 4) - 1, y - s + r(-3, 3) - 1, r(5, 10)) for _ in range(6)], 2.5, blooms)


def mayan_block(frame, x0, y0, x1, y1, H, skip=(), band=True, teeth=0, z=0, paved=True, stone="stone", edge="rosy", pillars=False, floor="gold", slab=6.6, back=(.42, .3, .27)):
    """Walls of the Mayans with a base, a painted band, a cornice, a paved roof behind the parapet; from the height z up
    to H. `skip` as for `walls`, under -1 and -2 also where the base of the first two sides is open."""
    lay = lambda a, b, z0, z1, s: ashlar(stone, a, b, z0, z1, 7.4, 12, 4.6, s, TAN, bevel=1.3)
    B = lambda a, b, q=2.4, **k: tube("wood", (a, b), q, 8, "clay", .08, **k)
    roofs = [(1, 1, 1), (1.12, 1.06, .95), (.74, .66, .58), (.95, .88, .8), (1.06, .9, .7), (.9, .95, 1.0)]
    if frame:
        walls(lay, x0, y0, x1, y1, z, z + 14, skip)
        for x in (x0 + 2, x1 - 2):
            for y in (y0 + 2, y1 - 2):
                B((x, y, z), (x, y, H), 2.6)
        for a, b in around(x0 + 2, y0 + 2, x1 - 2, y1 - 2):
            B((*a, H), (*b, H), 2.4)
            p, q = V((*a, 0)), V((*b, 0))
            B(p.lerp(q, .5) + UP * z, p.lerp(q, .5) + UP * H, 2)
            B(p + UP * (z + 16), p.lerp(q, .5) + UP * (H - 3), 1.6)
        return
    walls(lay, x0, y0, x1, y1, z, H, skip)
    for i, (a, b) in enumerate(around(x0, y0, x1, y1)):
        d, o = face(a, b)
        L = (V((*b, 0)) - V((*a, 0))).length
        p = V((*a, 0))
        if i < 2 and band == "fret":
            fret(a, b, H - 13, 10.4, back=back)
        elif i < 2 and band:
            h, m = H - 13, max(3, round(L / 9))        # the band: red teeth under a row of plates
            for k in range(m):
                q, w = L * k / m, L / m
                box("stone", p + d * q + UP * h - o * .5, o * 1.8, UP * 10, d * (w - .4), .5, .2, tint=rnd.choice(TAN))
                piece("paint", [p + d * (q + t * w) + UP * (h + u) + o * 1.7 for t, u in ((.04, 9.4), (.5, 1), (.96, 9.4))], [(0, 1, 2)], tint=(.8, .8, .8), vary=.15)
                if k % 3 == 1:
                    rock(("jade", "violet", "amber")[k % 9 // 3], p + d * (q + w) + UP * (h + 2.6) + o * 1.6, (1.8, 1, 1.8), .7, .1)
        for z1, h, e in ((z, 6, 2.6), *(((H - 15, 3, 1.8),) if band else ()), (H - 3, 4, 3)):    # base, lower and upper cornice
            q = -e
            while q < L + e - 3:
                w = min(r(9, 13), L + e - q)
                if not (z1 == z and any(u - 3 < q + w / 2 < v + 3 for u, v in dict(skip).get(-1 - i, ()))):
                    box(edge if z1 > z else stone, p + d * q + UP * z1 - o * 3, o * (3 + e), UP * h, d * (w - .5), 1.1, .4, tint=rnd.choice(TAN))
                q += w
        if i < 2 and pillars:                         # yellow pillars with a head at the corners
            for t in (0, L) if i == 0 else (L,):
                c = p + d * t
                box("paint", c - V((6.4, 6.4, 0)) + UP * z, (12.8, 0, 0), (0, 12.8, 0), (0, 0, 4), 1, .4, tint=(.8, .8, .8))
                for k in range(5):
                    e = 5.2 - k * .3
                    box("amber", c - V((e, e, 0)) + UP * (z + 4 + (H - z - 4) * k / 5), (2 * e, 0, 0), (0, 2 * e, 0), (0, 0, (H - z - 4) / 5 - .5), 1.5, .5, tint=rnd.choice(TAN))
                rock("amber", c + UP * (H + 9), (5.6, 5.6, 7.4), .66, .3)
        m = max(3, round(L / 12))
        for k in range(m):                            # the parapet
            t = L * (k + .03) / m
            box(edge, p + d * t + UP * (H + 1) - o * 5, o * 7.4, UP * (r(6, 7) + (teeth if k % 2 == 0 else 0)), d * (L / m * .95), 1.0, .4, tint=rnd.choice(TAN))
    if not paved:
        return
    piece("dark", [(x0 + 3, y0 + 3, H + 1), (x1 - 3, y0 + 3, H + 1), (x1 - 3, y1 - 3, H + 1), (x0 + 3, y1 - 3, H + 1)], [(0, 1, 2, 3)], vary=0)
    flags(floor, lambda x, y: x0 + 3 < x < x1 - 2 and y0 + 3 < y < y1 - 2, x0 + 4, y0 + 4, x1 - 2, y1 - 2, slab, roofs, H + 1.6, 0, 1.3)


# ---- openings --------------------------------------------------------------------------------------------------------

def opening(a, b, q0, q1, z0, z1, frame="beam", door=None, thick=2.2, arch=0, tints=None, out=.6, lintel=1.5):
    """A dark opening with a timber frame in the wall a → b; `door`: material of its boards."""
    d, o = face(a, b)
    p = V((*a, 0)) + o * out
    top = [p + d * (q0 + (q1 - q0) * t) + UP * (z1 + arch * math.sin(math.pi * t)) for t in ((0, 1) if not arch else [i / 8 for i in range(9)])]
    poly("dark", [p + d * q1 + UP * z0, p + d * q0 + UP * z0, *top][::1])
    if door:
        n = max(2, round((q1 - q0) / 4))
        planks(door, p + d * q0 + UP * z0 + o * .4, UP * (z1 - z0), d * (q1 - q0), n, 1, tints, .5, .2)
    if frame:
        for q in (q0, q1):
            beam(frame, p + d * q + UP * z0, p + d * q + UP * z1, thick * .8)
        if arch:
            for s, t in zip(top, top[1:]):
                beam(frame, s, t + (t - s) * .15, thick * .8)
        else:
            beam(frame, p + d * (q0 - lintel * thick) + UP * z1, p + d * (q1 + lintel * thick) + UP * z1, thick)


def window(a, b, q0, q1, z0, z1, frame="beam", pane=(.5, .6, .75), bars=(1, 1), thick=1.2, mat="glass", out=.8):
    d, o = face(a, b)
    p = V((*a, 0)) + o * out
    n, m = bars[0] + 1, bars[1] + 1
    for i in range(n):
        for j in range(m):
            f = lambda s, t: p + d * (q0 + (q1 - q0) * s) + UP * (z0 + (z1 - z0) * t)
            piece(mat, [f(i / n, j / m), f((i + 1) / n, j / m), f((i + 1) / n, (j + 1) / m), f(i / n, (j + 1) / m)], [(0, 1, 2, 3)], tint=mix(pane, (1, 1, 1), r(0, .25)), vary=.2)
    e = o * .5
    for i in range(n + 1):
        q = q0 + (q1 - q0) * i / n
        beam(frame, p + e + d * q + UP * z0, p + e + d * q + UP * z1, thick if i in (0, n) else thick * .55)
    for j in range(m + 1):
        z = z0 + (z1 - z0) * j / m
        beam(frame, p + e + d * (q0 - thick) + UP * z, p + e + d * (q1 + thick) + UP * z, thick if j in (0, m) else thick * .55)


# ---- goods and tools -------------------------------------------------------------------------------------------------

def cask(wood, hoop, x, y, q, h, z=0, turn=0, tints=WOODS, lid=True, fill=None):
    with at(x, y, z, turn):
        body = [(q * .8, 0), (q * .97, h * .28), (q, h * .5), (q * .97, h * .72), (q * .8, h)]
        staves(wood, body, max(8, round(q * 1.9)), tints)
        for t, k in ((.14, .9), (.36, 1.0), (.64, 1.0), (.86, .9)):
            tube(hoop, [polar(w * 24, q * k + .5, h * t) for w in range(16)], .75, 5, wobble=.01)
        if fill:
            heap(fill[0], 0, 0, q * .62, 1.4, fill[1], fill[2], h - 1.6, fill[3] if len(fill) > 3 else None)
        elif lid:
            planks(wood, (-q * .62, -q * .62, h - 1.6), (q * 1.24, 0, 0), (0, q * 1.24, 0), 3, .8, tints, .4, 0, warp=.1)


def lying_cask(wood, hoop, x, y, q, h, z=0, turn=0, tints=WOODS, end=None):
    """A cask on its side, its axis along y (turned by `turn`)."""
    with at(x, y, z, turn):
        AT.append(AT[-1] @ Matrix.Translation((0, 0, q)) @ Matrix.Rotation(math.radians(90), 4, "X") @ Matrix.Translation((0, 0, -h / 2)))
        body = [(q * .8, 0), (q * .97, h * .28), (q, h * .5), (q * .97, h * .72), (q * .8, h)]
        staves(wood, body, max(8, round(q * 1.9)), tints)
        for t, k in ((.14, .9), (.36, 1.0), (.64, 1.0), (.86, .9)):
            tube(hoop, [polar(w * 24, q * k + .5, h * t) for w in range(16)], .75, 5, wobble=.01)
        for z_ in (.6, h - .6):
            lathe(end or wood, [(q * .78, z_), (.1, z_)], 14, vary=.1)
        AT.pop()


def crate(wood, frame, x, y, s, h, z=0, turn=0, tints=WOODS, deep=None):
    e = deep or s
    with at(x, y, z, turn):
        core("dark", -s / 2 + .8, -e / 2 + .8, s / 2 - .8, e / 2 - .8, 0, h - .8)
        for a, b in around(-s / 2, -e / 2, s / 2, e / 2):
            d, o = face(a, b)
            L = (V((*b, 0)) - V((*a, 0))).length
            planks(wood, V((*a, .3)), d * L, UP * (h - .6), max(2, round(h / 4)), 1, tints, .45, .2, warp=.2)
            for q in (.8, L - .8):
                beam(frame, V((*a, 0)) + d * q + o * .6, V((*a, h)) + d * q + o * .6, .9)
        planks(wood, (-s / 2, -e / 2, h - .6), (0, e, 0), (s, 0, 0), max(2, round(s / 4)), 1, tints, .45, .3, warp=.2)


def sack(x, y, s, z=0, tint=(1, 1, 1), lean=0):
    rock("sack", (x, y, z + s * .8), (s, s * .85, s * 1.05), .82, .22, (polar(lean), polar(lean + 90), UP), tint=tint, vary=.15)
    rock("sack", (x, y, z + s * 1.9), (s * .4, s * .36, s * .42), .8, .3, tint=tint, vary=.15)
    tube("rope", [V((x, y, z + s * 1.62)) + polar(w * 45, s * .42) for w in range(9)], s * .12, 5, wobble=.02)


def jar(mat, x, y, q, h, z=0, neck=.5, tint=(1, 1, 1), handles=True, band=None, turn=0):
    with at(x, y, z, turn):
        body = [(q * .42, 0), (q * .62, h * .08), (q * .95, h * .4), (q, h * .56), (q * .8, h * .74), (q * neck, h * .84), (q * neck * .95, h * .93), (q * neck * 1.35, h)]
        lathe(mat, body + [(q * neck * .9, h - .4), (.1, h - 1.2)], 20, tint=tint, vary=.12)
        lathe("dark", [(q * neck * .85, h + .1), (.1, h + .1)], 10, vary=0)
        if band:
            for t in (.5, .62):
                tube(band, [polar(w * 24, q * (1.0 if t < .6 else .95) + .1, h * t) for w in range(16)], q * .07, 5, wobble=0)
        if handles:
            for w in (45, 225):
                p = polar(w)
                bent(mat, p * q * neck + UP * h * .9, p * q * 1.25 + UP * h * .86, p * q * .84 + UP * h * .68, q * .1, 6, tint=tint)


def flask(x, y, q, z=0, liquid=EMERALD, neck=1.0, full=.7, stand=None, clear=(.2, .3, .29)):
    """A round bottle of glass with something coloured in it."""
    with at(x, y, z):
        ball = [(q * math.sin(math.radians(w)), q - q * math.cos(math.radians(w))) for w in range(12, 156, 12)]
        cut = max(2, int(len(ball) * full))
        lathe("glass", ball[:cut + 1], 22, tint=liquid, vary=0)
        lathe("glass", ball[cut:] + [(q * .3, q * 2.0), (q * .28, q * (2 + neck)), (q * .42, q * (2.1 + neck)), (q * .3, q * (2.1 + neck))], 22, tint=clear, vary=0)
        # the light in it
        rock("glass", polar(200, q * .62, q * 1.45), (q * .13, q * .13, q * .24), 1, 0, tint=(1.1, 1.15, 1.15), vary=0)
        if stand:
            for w in (90, 210, 330):
                tube(stand, (polar(w, q * 1.15, -q * 1.1), polar(w, q * .7, q * .5)), q * .09, 5)
            tube(stand, [polar(w * 24, q * .8, q * .45) for w in range(16)], q * .09, 5, wobble=0)


def crystal(p, d, q, L, color, sides=6, mat="gem", point=.35):
    """A crystal that grows from p along d; every face has a shade of its own."""
    p, d = V(p), V(d).normalized()
    side = d.cross(V((.3, .2, 1)) if abs(d.z) < .95 else V((1, 0, 0))).normalized()
    other = d.cross(side)
    turn = r(0, 6)
    rim = [side * math.cos(turn + i * 2 * math.pi / sides) * q * r(.85, 1.15) + other * math.sin(turn + i * 2 * math.pi / sides) * q * r(.85, 1.15) for i in range(sides)]
    neck = p + d * L * (1 - point)
    top = p + d * L + side * q * r(-.3, .3)
    for i in range(sides):
        a, b = rim[i], rim[(i + 1) % sides]
        f = r(.55, 1.15)
        piece(mat, [p + a, p + b, neck + b * .94, neck + a * .94], [(0, 1, 2, 3)], [a - b, a, d], p, tint=mix(color, (1, 1, 1), r(0, .16)), vary=0, shade=[f * .7, f * .7, f * 1.1, f * 1.1])
        f = r(.75, 1.4)
        piece(mat, [neck + a * .94, neck + b * .94, top], [(0, 1, 2)], [a - b, a, d], p, tint=mix(color, (1, 1, 1), r(.1, .4)), vary=0, shade=[f * .9, f * .9, f * 1.2])


def druse(x, y, count, size, colors, z=0, spread=.6, lean=.8, out=(0, 0)):
    """Crystals that grow from one place in all directions."""
    for i in range(count):
        w = 360 * i / count + r(-20, 20)
        t = (i % 3) / 3
        d = polar(w, lean * (.25 + t)) + V((out[0], out[1], 1))
        L = size * r(.7, 1.15) * (1.25 - .55 * t)
        crystal(V((x, y, z - 1)) + polar(w, size * spread * (.15 + .5 * t)), d, size * r(.13, .2), L, colors[i % len(colors)])


def jewels(x, y, radius, high, size, count, colors, z=0, stretch=(1, 1)):
    """A heap of loose stones with flat faces."""
    for i in range(count):
        q = math.sqrt((i + .5) / count)
        w = i * 137.5
        s = size * r(.7, 1.25)
        p = V((x + radius * q * math.cos(math.radians(w)) * stretch[0], y + radius * q * math.sin(math.radians(w)) * stretch[1], z + high * (1 - q * q)))
        crystal(p, V((r(-1, 1), r(-1, 1), r(.2, 1))), s * .75, s * 1.7, rnd.choice(colors), 5, point=.5)


def wheel(mat, hub, mid, axis, radius, thick=2.4, spokes=6, wide=2.4, rim_tint=(1, 1, 1), spoke=None):
    c, n = V(mid), V(axis).normalized()
    u = n.cross(UP).normalized()
    v = n.cross(u)
    pt = lambda w, q: c + (u * math.cos(w) + v * math.sin(w)) * q
    m = 20
    for i in range(m):
        w0, w1 = 2 * math.pi * i / m, 2 * math.pi * (i + 1.02) / m
        a, b = pt(w0, radius), pt(w1, radius)
        o = ((a + b) / 2 - c).normalized()
        box(mat, a - n * wide / 2 - o * thick, n * wide, o * thick, b - a, .3, .1, tint=rim_tint, vary=.12)
    for i in range(spokes):
        w = 2 * math.pi * (i + .3) / spokes
        beam(spoke or mat, c, pt(w, radius - thick * .7), thick * .34)
    tube(hub, (c - n * wide * 1.3, c + n * wide * 1.3), thick * .95, 10, wobble=.02)


def ivy(points, size=3.6, tints=None, blooms=None, share=.12):
    """Leaves at the points, flowers at some of them."""
    leaves("leaf", points, size, tints or [(1, 1, 1), (.6, .8, .5), (1.25, 1.1, .8), (.8, 1, .6)])
    if blooms:
        for p in rnd.sample(points, int(len(points) * share)):
            leaves("cloth", [V(p) + V((-1.6, -1, 1))] * 3, size * .62, blooms)


def smoke(*places):
    """Where the building smokes; written beside the picture."""
    NOTES["smoke"] = [tuple(AT[-1] @ V(p)) for p in places]


def note(name, *places):
    NOTES[name] = [tuple(AT[-1] @ V(p)) for p in places]


NOTES = {}


def canvas(travel=LIGHT4, margin=6):
    """How large the picture has to be, and where the origin lies in it."""
    a, e = math.radians(45), math.radians(42)
    right = np.array([math.cos(a), -math.sin(a), 0])
    up = np.array([math.sin(a) * math.sin(e), math.cos(a) * math.sin(e), math.cos(e)])
    pts = np.concatenate([np.array(p["v"], np.float32) for p in PILES.values()])
    low = pts + np.maximum(pts[:, 2:], 0) * np.array(travel) / -travel[2]
    low[:, 2] = 0
    x = np.concatenate([pts @ right, low @ right])
    y = np.concatenate([pts @ up, low @ up])
    left, below = math.floor(-x.min()) + margin, math.floor(-y.min()) + margin
    size = left + math.ceil(x.max()) + margin, below + math.ceil(y.max()) + margin
    place = lambda p: [round(left + float(np.array(p) @ right), 1), round(size[1] - below - float(np.array(p) @ up), 1)]
    return size, (left, size[1] - below), place
