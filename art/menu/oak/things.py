# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""What the carpenter makes out of the kit: boards, toys, the ground they stand on."""
from kit import *

D = math.radians


def board(mat, cx, cy, w, h, depth, roll=0, thick=15, outline=None, parts=1, parent=None, jit=1.0, grain="x"):
    """A board seen w × h pixels large around (cx, cy)."""
    g = empty(P(cx, cy, depth), roll, parent)
    k = 1 / CT
    if outline:
        slab([(x, z * k) for x, z in outline], thick, mat, (0, 0, 0), parent=g, jit=jit, grain=grain)
    else:
        for i in range(parts):
            hh = h * k / parts
            slab(rect(w + rnd.uniform(-5, 5) * (parts > 1), hh - 1.5, rnd.uniform(-2, 2) * (parts > 1), h * k / 2 - hh * (i + .5)), thick, mat, (0, rnd.uniform(-1.5, 1.5) * (parts > 1), 0), parent=g, jit=jit, grain=grain)
    return g


def edging(g, w, h, t=7, outline=None, mat=None):
    """The gold band around what is chosen."""
    k = 1 / CT
    mat = mat or M.gold()
    for a in (rect(w + t * 2, t, 0, h * k / 2 + t * .2), rect(w + t * 2, t, 0, -h * k / 2 - t * .2), rect(t, h * k + t, -w / 2 - t * .3), rect(t, h * k + t, w / 2 + t * .3)):
        slab(a, 24, mat, (0, -6, 0), parent=g, jit=.25, bevel=2.4, step=60)
    for x in (-1, 1):
        for z in (-1, 1):
            nail((x * (w / 2 + 1), -7, z * (h * k / 2)), 7, g, mat)


def arrow(w, h, left, tip=30, cut=10):
    """A pointing board, around its middle."""
    a = [(-w / 2, -h / 2), (w / 2 - tip, -h / 2), (w / 2, 0), (w / 2 - tip, h / 2), (-w / 2, h / 2), (-w / 2 + cut, 0)]
    return [(-x, z) for x, z in a][::-1] if left else a


def ship(at, k=1.0, yaw=-14):
    g = empty(at)
    g.rotation_euler = (0, 0, D(yaw))
    g.scale = (k,) * 3
    n, m = 22, 9
    L = 112
    hull = plain("hull", (176, 112, 58), .6, 0, .16, .10, .5, edge=(226, 176, 112))
    strake = plain("strake", (112, 62, 34), .6, 0, .16, .10, .5, edge=(190, 130, 80))

    def rib(t):
        """t from -1 (stern) to 1 (bow): half width, keel height, rail height."""
        q = max(0.0, 1 - abs(t) ** 2.6)
        return 30 * q ** .8, 26 * abs(t) ** 3.2, 38 + 44 * abs(t) ** 3.4
    for s in range(5):  # planks, one above the other
        v, f = [], []
        for i in range(n + 1):
            t = -1 + 2 * i / n
            b, z0, z1 = rib(t)
            for side in (0, 1):
                a0, a1 = s / 5, (s + 1.12) / 5
                for a in (a0, a1):
                    y = b * math.sin(a * math.pi / 2) ** .8 + 1.2 + (1.6 if a == a0 else 0)
                    v.append((t * L, (-y if side == 0 else y), z0 + (z1 - z0) * a ** 1.25))
        for i in range(n):
            j = i * 4
            f += [(j, j + 4, j + 5, j + 1), (j + 2, j + 3, j + 7, j + 6)]
        o = link(mesh("strake", v, f, hull if s % 2 else strake), g)
        q = o.modifiers.new("s", "SOLIDIFY")
        q.thickness = 3
    for t in (-1, 1):  # stems, curled
        pts = [(t * (L * (.93 + .07 * i / 5)), 0, 20 + i * 11) for i in range(6)] + [(t * (L + 6), 0, 88), (t * (L + 3), 0, 100), (t * (L - 7), 0, 104), (t * (L - 12), 0, 96), (t * (L - 7), 0, 91)]
        tube(pts, 4.6, strake, g)
    for i in range(7):  # shields at the rail
        x = -66 + i * 22
        c = [M.gold(), plain("sred", (150, 34, 28), .5), plain("scream", (232, 218, 186), .5), plain("sblue", (36, 74, 110), .5)][(i % 3) + 1]
        lathe([(10.5, 0), (10.5, 2), (8, 4), (2.8, 5), (2.6, 7), (.5, 8)], c, (x, -32 * max(0, 1 - abs(x / L) ** 2.6) ** .8 - 1, 40), 16, TOFRONT, g)
    tube([(0, 0, 10), (0, 0, 214)], 4.2, strake, g)
    tube([(-74, -6, 192), (74, -6, 192)], 3.6, strake, g)
    # the sail: striped, full of wind
    a, b = 13, 10
    v = []
    for i in range(b + 1):
        for j in range(a + 1):
            x, z = -70 + 140 * j / a, 190 - 122 * i / b
            y = -8 - 34 * math.sin(math.pi * (j / a) ** .9) ** .8 * math.sin(math.pi * min(1, i / b * .93 + .04)) ** .9
            v.append((x * (1 - .08 * i / b), y, z + 7 * math.sin(math.pi * j / a) * (i / b) ** 2))
    f = [(i * (a + 1) + j, i * (a + 1) + j + 1, (i + 1) * (a + 1) + j + 1, (i + 1) * (a + 1) + j) for i in range(b) for j in range(a)]
    s1 = plain("sail1", (238, 226, 198), .9, 0, .06, .05, .5, dirt=.4, sheen=.3)
    s2 = plain("sail2", (168, 38, 30), .9, 0, .08, .05, .5, dirt=.4, sheen=.3)
    o = link(mesh("sail", v, f, [s1, s2], None, True, [(j // 2) % 2 for i in range(b) for j in range(a)]), g)
    q = o.modifiers.new("s", "SUBSURF")
    q.levels = q.render_levels = 2
    for x in (-70, 70):
        tube([(x, -7, 190), (x * 1.25, 0, 60)], 1.1, M.rope(), g, res=1)
    v = [(0, 0, 214), (0, 0, 200), (-24, -5, 208), (-46, 3, 203), (-48, 3, 208), (-24, -5, 215)]
    link(mesh("pennant", v, [(0, 1, 2, 5), (5, 2, 3, 4)], s2), g)
    lathe([(5, 0), (6, 4), (3, 9), (.4, 11)], M.gold(), (0, 0, 212), 12, None, g)
    return g


def waves(at, w, mat, seed=0, amp=9, base=22, step=34, thick=9):
    pts = [(-w / 2, 0), (w / 2, 0)]
    n = int(w / 4)
    for i in range(n + 1):
        x = w / 2 - w * i / n
        u = ((x + seed) / step) % 1
        pts.append((x, base + amp * (2 * abs(u - .38) / (.62 if u > .38 else .38) - 1) ** 1 * (1 if u > .38 else 1.0) * -1 + amp * .4))
    return slab(pts, thick, mat, at, jit=0, bevel=1.6)


def house(at, k=1.0, yaw=34):
    """The headquarters: a stone foot, log walls, a steep roof of shingles, a chimney, a flag."""
    g = empty(at)
    g.rotation_euler, g.scale = (0, 0, D(yaw)), (k,) * 3
    st = [plain(f"stone{i}", c, .85, 0, .18, .16, 1.0, edge=(200, 196, 186)) for i, c in enumerate(((140, 136, 128), (122, 120, 116), (158, 150, 138)))]
    lg = plain("logs", (150, 98, 54), .75, 0, .22, .16, .8, edge=(214, 168, 112))
    X, Y = 62, 46

    def box(x0, x1, y0, y1, z0, z1, m, b=1.6):
        o = link(mesh("box", [(x, y, z) for z in (z0, z1) for x, y in ((x0, y0), (x1, y0), (x1, y1), (x0, y1))], [(3, 2, 1, 0), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)], m), g)
        q = o.modifiers.new("b", "BEVEL")
        q.width, q.segments = b, 2
        return o
    for z in range(2):
        for side in range(2):
            x = -X - 4
            while x < X:
                w = rnd.uniform(15, 25)
                box(x, min(x + w - 1.5, X + 4), -Y - 5, -Y + 6, z * 10, z * 10 + 9, rnd.choice(st))
                x += w
            y = -Y - 4
            while y < Y:
                w = rnd.uniform(15, 25)
                box(-X - 5, -X + 6, y, min(y + w - 1.5, Y + 4), z * 10, z * 10 + 9, rnd.choice(st))
                y += w
    box(-X + 3, X - 3, -Y + 3, Y - 3, 0, 72, plain("inner", (60, 38, 24)))
    for i in range(6):
        z = 25 + i * 9.2
        tube([(-X - 8, -Y, z), (X + 8, -Y, z)], 5, lg, g)
        tube([(-X, -Y - 8, z + 4.6), (-X, Y + 8, z + 4.6)], 5, lg, g)
    gx = -X
    for i in range(7):  # the gable
        z = 80 + i * 9
        y = (Y + 4) * (1 - (z - 76) / 70)
        tube([(gx, -y, z), (gx, y, z)], 5, lg, g)
    sh = [plain(f"shingle{i}", c, .8, 0, .15, .2, .7, edge=(196, 120, 88)) for i, c in enumerate(((150, 62, 40), (132, 52, 36), (168, 78, 48), (118, 50, 38)))]
    a = math.atan2(70, Y + 14)
    ln = math.hypot(70, Y + 14)
    for side in (-1, 1):
        for r in range(8):
            t0 = r / 8 * ln
            x = -X - 16 + rnd.uniform(-3, 3)
            while x < X + 14:
                w = rnd.uniform(9, 14)
                y0, z0 = side * ((Y + 14) - math.cos(a) * t0), 70 + math.sin(a) * t0
                up, out = Vector((0, -side * math.cos(a), math.sin(a))), Vector((0, side * math.sin(a), math.cos(a)))
                o = Vector((x, y0, z0)) + out * (3.6 + rnd.uniform(-.6, .6))
                e = Vector((min(w, X + 16 - x) - .8, 0, 0))
                h = up * (ln / 8 * 1.35) - out * 3.4
                d = out * 2.6
                p = [o - d, o + e - d, o + e + h - d, o + h - d, o, o + e, o + e + h, o + h]
                link(mesh("sh", p, [(3, 2, 1, 0), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)] if side < 0 else [(0, 1, 2, 3), (7, 6, 5, 4), (4, 5, 1, 0), (5, 6, 2, 1), (6, 7, 3, 2), (7, 4, 0, 3)], rnd.choice(sh)), g)
                x += w
    tube([(-X - 18, 0, 143), (X + 18, 0, 143)], 4.5, lg, g)
    box(-15, 15, -Y - 8, -Y + 2, 0, 52, plain("frame", (112, 66, 36), edge=(200, 150, 100)))
    box(-11, 11, -Y - 9.5, -Y, 2, 47, plain("door", (62, 38, 24), edge=(140, 96, 60)))
    for x in (-39, 39):
        box(x - 10, x + 10, -Y - 7, -Y + 2, 34, 58, plain("frame", (112, 66, 36)))
        box(x - 7, x + 7, -Y - 8, -Y, 37, 55, plain("window", (255, 196, 92), .4, glow=1.4, dirt=0))
    box(-X - 7, -X + 2, -9, 9, 82, 102, plain("frame", (112, 66, 36)))
    box(-X - 8, -X, -6, 6, 85, 99, plain("window", (255, 196, 92), .4, glow=1.4, dirt=0))
    for z in range(5):
        for a_, b_ in ((-9, 0), (0, 9)):
            box(26 + a_, 26 + b_ - 1, 6, 24, 104 + z * 10, 113 + z * 10, rnd.choice(st))
    return g


def fir(at, h=90, r=26, mat=None, parent=None):
    """Turned from one piece and painted, as toys are."""
    m = mat or plain("fir", (48, 92, 52), .6, 0, .18, .2, .6, edge=(110, 146, 88))
    p = [(4, 0), (4, h * .16)]
    for i in range(4):
        z = h * (.14 + .2 * i)
        q = r * (1 - .2 * i)
        p += [(q, z), (q * .98, z + 2), (q * .42, z + h * .25)]
    p.append((.4, h))
    lathe(p[:2], M.peg(), at, 10, None, parent)
    return lathe(p[2:], m, at, 18, None, parent, True)


def flag(at, h=70, color=(178, 30, 28), parent=None, w=34, wind=1):
    at = Vector(at)
    tube([at, at + Vector((0, 0, h))], 2.2, M.peg(), parent)
    v, f = [], []
    for i in range(9):
        for j in range(5):
            v.append(at + Vector((wind * i / 8 * w, math.sin(i * .9 + j * .2) * 3.5, h - 2 - j * h * .09 - 2.5 * math.sin(i / 8 * 2))))
    for i in range(8):
        for j in range(4):
            f.append((i * 5 + j, i * 5 + j + 1, i * 5 + j + 6, i * 5 + j + 5))
    link(mesh("flag", v, f, plain("flag%d" % color[0], color, .85, 0, .06, .1, 0, sheen=.4), None, True), parent)
    lathe([(3.6, 0), (4.4, 3), (2, 7), (.3, 8)], M.gold(), at + Vector((0, 0, h - 1)), 10, None, parent)


def arms(at, k=1.0):
    """A round shield, two swords behind it, a wreath of gold."""
    g = empty(at)
    g.scale = (k,) * 3
    steel = plain("steel", (196, 202, 212), .28, .9, .08, .1, .3, edge=(240, 244, 250), dirt=.4)
    for s in (-1, 1):
        q = empty((0, 12 + s * 3, 92), s * 38, g)
        slab([(-8, -40), (8, -40), (7.5, 118), (0, 138), (-7.5, 118)], 5, steel, (0, 0, 0), parent=q, jit=0, bevel=2.2, segs=1)
        slab(rect(48, 8, 0, -42), 9, M.brass(), (0, -2, 0), parent=q, jit=0, bevel=2.5)
        tube([(0, 2, -46), (0, 2, -76)], 5, M.leather(), q)
        lathe([(2, 0), (7, 3), (7, 8), (2, 11)], M.brass(), (0, 2, -88), 14, None, q)
    c = (0, -4, 92)
    face = [plain("shred", (142, 34, 28), .55, 0, .10, .06, .6, edge=(206, 140, 96)), plain("shcream", (232, 216, 180), .6, 0, .08, .06, .6)]
    prof = [(74, 0), (66, 5), (52, 10), (34, 14), (15, 16)]
    v, f, idx = [], [], []
    n = 48
    for r, h in prof:
        for j in range(n):
            w = 2 * math.pi * j / n
            v.append((c[0] + r * math.cos(w), c[1] - h, c[2] + r * math.sin(w)))
    for i in range(len(prof) - 1):
        for j in range(n):
            f.append((i * n + j, (i + 1) * n + j, (i + 1) * n + (j + 1) % n, i * n + (j + 1) % n))
            idx.append((j // 6) % 2)
    link(mesh("shield", [(x, y, z) for x, y, z in v], [tuple(reversed(q)) for q in f], face, None, True, idx), g)
    lathe([(70, 0), (78, 0), (78, 6), (70, 9)], M.iron(), c, 48, TOFRONT, g, caps=False)
    lathe([(17, 12), (18, 17), (13, 24), (6, 28), (.5, 29)], M.gold(), c, 24, TOFRONT, g)
    for j in range(12):
        w = 2 * math.pi * (j + .5) / 12
        nail((c[0] + 74 * math.cos(w), c[1] - 8, c[2] + 74 * math.sin(w)), 3.6, g, M.brass())
    leaf = [(0, 0), (6, 7), (7, 15), (4, 24), (0, 31), (-4, 24), (-7, 15), (-6, 7)]
    for s in (-1, 1):
        for i in range(10):
            w = -90 + s * (8 + i * 14.5)
            for o in (-1, 1):
                p = Vector((c[0] + 90 * math.cos(D(w)), c[1] - 8 - 3 * (i % 2), c[2] + 90 * math.sin(D(w))))
                t = w + s * 90 - 90 + o * 26 * s
                e = slab([(x * .92, z * .92) for x, z in leaf], 2.6, M.gold(), p, -t, jit=0, bevel=1.2, parent=g)
        tube([(c[0] + 90 * math.cos(D(-90 + s * i * 9)), c[1] - 6, c[2] + 90 * math.sin(D(-90 + s * i * 9))) for i in range(18)], 1.8, M.gold(), g)
    return g


def ground(y0=1012, back=330, front=-330, x0=-60, x1=1980, n=5200, bare=(), free=()):
    """free: (x0, x1, y): no grass there before this depth."""
    base = P(0, y0, 0).z
    hill = lambda x, y: base + 9 * noise.noise((x * .006, y * .008, 3)) + 4 * noise.noise((x * .03, y * .03, 8)) - max(0, (y - back * .55) / back) ** 2 * 60
    edge = lambda x: back * (.72 + .52 * noise.noise((x * .004, 4, 4)) + .16 * noise.noise((x * .017, 9, 4)))
    nx, ny = 120, 34
    v = []
    for i in range(nx + 1):
        x = x0 + (x1 - x0) * i / nx
        for j in range(ny + 1):
            y = front + (edge(x) - front) * j / ny
            v.append((x, y, hill(x, y)))
    f = [(i * (ny + 1) + j, (i + 1) * (ny + 1) + j, (i + 1) * (ny + 1) + j + 1, i * (ny + 1) + j + 1) for i in range(nx) for j in range(ny)]
    q = Nodes("soil")
    co, a, b = q.add("TexCoord"), q.add("TexNoise"), q.add("TexNoise")
    a.inputs["Scale"].default_value, a.inputs["Detail"].default_value = .011, 5
    b.inputs["Scale"].default_value, b.inputs["Detail"].default_value = .12, 5
    q.link(co.outputs["Object"], a.inputs["Vector"])
    q.link(co.outputs["Object"], b.inputs["Vector"])
    green = q.mix(b.outputs["Fac"], lin((84, 96, 24)), lin((150, 156, 48)))
    brown = q.mix(b.outputs["Fac"], lin((96, 66, 34)), lin((172, 128, 74)))
    q.link(q.mix(q.range(a.outputs["Fac"], .46, .58, 0, 1), green, brown), q.b.inputs["Base Color"])
    q.b.inputs["Roughness"].default_value = 1
    bp = q.add("Bump")
    bp.inputs["Distance"].default_value = 5
    q.link(b.outputs["Fac"], bp.inputs["Height"])
    q.link(bp.outputs[0], q.b.inputs["Normal"])
    link(mesh("soil", v, f, q.m, None, True))
    tufts = []
    cols = [plain(f"grass{i}", c, .8, 0, .25, .05, 0, dirt=.5) for i, c in enumerate(((116, 142, 30), (146, 164, 42), (92, 126, 30), (176, 180, 62)))]
    for c in range(8):
        v, f = [], []
        for _ in range(11):
            r, w = rnd.uniform(0, 7), rnd.uniform(0, 6.28)
            h, l, t = rnd.uniform(9, 24), rnd.uniform(3, 11), rnd.uniform(0, 6.28)
            p = Vector((r * math.cos(w), r * math.sin(w), 0))
            e, s = Vector((math.cos(t), math.sin(t), 0)), Vector((-math.sin(t), math.cos(t), 0)) * rnd.uniform(1.0, 1.7)
            k = len(v)
            v += [p - s, p + s, p + e * l * .35 + Vector((0, 0, h * .6)) + s * .7, p + e * l * .35 + Vector((0, 0, h * .6)) - s * .7, p + e * l + Vector((0, 0, h))]
            f += [(k, k + 1, k + 2, k + 3), (k + 3, k + 2, k + 4)]
        me = mesh("tuft", v, f, cols[c % 4]).data
        tufts.append(me)
    k = 0
    while k < n:
        x, y = rnd.uniform(x0, x1), rnd.uniform(front, edge(rnd.uniform(x0, x1)) + 6)
        if y > edge(x) + 5:
            continue
        if any(a < x < b and y < d for a, b, d in free):
            k += 1
            continue
        k += 1
        soil = noise.fractal((x * .011, y * .011, hill(x, y) * .011), 1, 2, 5)
        if any(((x - a) / b) ** 2 + ((y - c) / d) ** 2 < 1 for a, b, c, d in bare) and rnd.random() < .88:
            continue
        if noise.noise((x * .009, y * .009, 20)) > .18 and rnd.random() < .7:
            continue
        o = bpy.data.objects.new("tuft", rnd.choice(tufts))
        o.location, o.rotation_euler, o.scale = (x, y, hill(x, y) - 1), (0, 0, rnd.uniform(0, 6.28)), (rnd.uniform(.8, 1.35),) * 3
        link(o)
    for _ in range(46):
        x, y = rnd.uniform(x0, x1), rnd.uniform(front, back * .8)
        s = rnd.uniform(3, 9)
        stone((x, y, hill(x, y) + s * .3), (s, s * .8, s * .6))
    return hill


def stone(at, size, col=(150, 144, 132)):
    v, f = [], []
    n, m = 6, 9
    e = rnd.random() * 99
    for i in range(n + 1):
        a = math.pi * i / n
        for j in range(m):
            w = 2 * math.pi * j / m
            p = Vector((math.sin(a) * math.cos(w), math.sin(a) * math.sin(w), math.cos(a)))
            v.append(p * (1 + .3 * noise.noise(p * 1.7 + Vector((e, 0, 0)))))
    f = [(i * m + j, (i + 1) * m + j, (i + 1) * m + (j + 1) % m, i * m + (j + 1) % m) for i in range(n) for j in range(m)]
    o = mesh("stone", v, f, plain("pebble%d" % col[0], col, .9, 0, .2, .2, 1.0, edge=(206, 200, 188)))
    o.location, o.scale, o.rotation_euler = at, size, (0, 0, rnd.uniform(0, 6))
    return link(o)


def shavings(at, w, d, n, hill=None):
    for _ in range(n):
        x, y = at[0] + rnd.gauss(0, w), at[1] + rnd.gauss(0, d)
        z = hill(x, y) + 2 if hill else at[2]
        r, t = rnd.uniform(3, 6), rnd.uniform(0, 6.28)
        pts = []
        for i in range(9):
            a = i * .8
            pts.append((r * (1 + i * .06) * math.cos(a), r * (1 + i * .06) * math.sin(a)))
        v = [(p[0], -1.8 + i * .3, p[1]) for i, p in enumerate(pts)] + [(p[0], 1.8 + i * .3, p[1]) for i, p in enumerate(pts)]
        o = mesh("curl", v, [(i, i + 1, i + 10, i + 9) for i in range(8)], M.shaving(), None, True)
        o.location, o.rotation_euler = (x, y, z + r * .5), (rnd.uniform(-1, 1), rnd.uniform(-1, 1), t)
        link(o)


def sitting(**more):
    return dict(dict(root=(-1.5, 0, -12.6), lean=6, bend=8, footL=(9.6, 3.4, -10.5, 14, 8), footR=(8.6, -3.4, -11.2, 8, -10), handL=(6.4, 2.2, -1.6), handR=(6.4, -2.2, -1.6), nod=6, look=-14), **more)


def pigeon(at, k=1.0, yaw=0):
    """She brought the news."""
    g = empty(at)
    g.rotation_euler, g.scale = (0, 0, D(yaw)), (k,) * 3
    w, d = plain("dove", (226, 226, 226), .8, 0, .06, .2, .3), plain("dove2", (136, 146, 160), .7, 0, .10, .2, .3)

    def egg(p, r, m, pitch=0):
        n = 14
        v = [(math.sin(math.pi * i / 10) * math.cos(6.2832 * j / n), math.sin(math.pi * i / 10) * math.sin(6.2832 * j / n), -math.cos(math.pi * i / 10)) for i in range(11) for j in range(n)]
        f = [(i * n + j, i * n + (j + 1) % n, (i + 1) * n + (j + 1) % n, (i + 1) * n + j) for i in range(10) for j in range(n)]
        o = link(mesh("egg", v, f, m, None, True), g)
        o.location, o.scale, o.rotation_euler = p, r, (0, D(pitch), 0)
    egg((0, 0, 13), (13, 7, 7.5), w, -24)
    egg((-2, -5.0, 14), (11, 2.8, 5.6), d, -20)
    egg((9, 0, 24), (5.6, 5, 5.4), w)
    egg((-14, 0, 7), (9, 4.5, 1.7), d, -18)
    b = plain("beak", (226, 150, 60))
    tube([(14, 0, 23.6), (18, 0, 22.4)], 1.1, b, g, res=1)
    egg((11.6, -4.0, 25.4), (1.1, 1.1, 1.1), plain("bead", (30, 20, 16)))
    for y in (-2.6, 2.6):
        tube([(1, y, 0), (1.4, y, 6)], .9, b, g, res=1)


def box_frame(x, y, w, h, depth, mat, inner, t=9, deep=10):
    """A sunk field: a dark ground with a raised frame around it; x, y its middle."""
    g = empty(P(x, y, depth))
    k = h / CT
    slab(rect(w, k), 3, inner, (0, -.6, 0), parent=g, jit=0, bevel=0)
    for o, gr in ((rect(w + 2 * t, t, 0, k / 2 + t / 2), "x"), (rect(w + 2 * t, t, 0, -k / 2 - t / 2), "x"), (rect(t, k, -w / 2 - t / 2), "z"), (rect(t, k, w / 2 + t / 2), "z")):
        slab(o, deep, mat, (0, -deep, 0), parent=g, jit=.2, bevel=2.2, grain=gr)
    return g


def knob(at, r=17, mat=None):
    return lathe([(r, 0), (r, 7), (r * .86, 11), (r * .8, 11), (r * .62, 9), (r * .2, 9.5)], mat or M.brass(), at, 28, TOFRONT)


def raise_house(where, stage, yaw=27):
    """How a carpenter builds: sills on stones, posts, plates and braces, rafters, walls, the roof, the door and a flag."""
    g = empty(where)
    g.rotation_euler = (0, 0, D(yaw))
    X, Y, Z, R = 128, 84, 118, 104  # half length and depth, height of the wall, of the roof above it
    timber = dict(wob=.9, cham=2.5, parent=g)
    grey = [plain(f"stone{i}", c, .85, 0, .18, .16, 1.0, edge=(200, 196, 186)) for i, c in enumerate(((140, 136, 128), (122, 120, 116), (158, 150, 138)))]
    for x in range(-X, X + 1, 32):
        for y in (-Y, Y):
            o = stone((x, y, 6), (19, 15, 10), (140, 134, 124))
            o.parent = g
    for y in range(-Y + 28, Y - 10, 28):
        for x in (-X, X):
            o = stone((x, y, 6), (15, 17, 10), (140, 134, 124))
            o.parent = g
    for y in (-Y, Y):
        beam((-X - 12, y, 20), (X + 12, y, 20), 16, 16, M.honey(), **timber)
    for x in (-X, 0, X):
        beam((x, -Y - 8, 22), (x, Y + 8, 22), 14, 14, M.honey(), **timber)
    if stage < 2:
        return g
    posts = [(x, y) for x in (-X, 0, X) for y in (-Y, Y)]
    for x, y in posts:
        beam((x, y, 26), (x, y, Z), 14, 14, M.honey(), **timber)
    if stage < 3:
        return g
    for y in (-Y, Y):
        beam((-X - 14, y, Z + 6), (X + 14, y, Z + 6), 15, 15, M.honey(), **timber)
        for x, k in ((-X, 1), (0, -1), (0, 1), (X, -1)):
            beam((x + k * 4, y, Z - 34), (x + k * 40, y, Z + 2), 8, 9, M.honey(), **timber)
    for x in (-X, 0, X):
        beam((x, -Y - 12, Z + 18), (x, Y + 12, Z + 18), 12, 12, M.honey(), **timber)
    if stage < 4:
        return g
    top, foot = Z + 20 + R, Z + 14
    for i in range(7):
        x = -X + i * X / 3
        for k in (-1, 1):
            beam((x, k * (Y + 16), foot), (x, 0, top), 8, 10, M.honey(), **timber)
    beam((-X - 14, 0, top + 3), (X + 14, 0, top + 3), 9, 10, M.honey(), **timber)
    if stage < 7:
        fir((X - 24, 0, top + 6), 58, 15, None, g)
    if stage < 5:
        return g
    a, ln = math.atan2(top - foot, Y + 16), math.hypot(top - foot, Y + 16)

    def boards(x0, x1, holes=()):
        """The wall towards us."""
        z = 30
        while z < Z:
            h = min(rnd.uniform(14, 18), Z - z)
            cuts = sorted((q[0], q[1]) for q in holes if q[2] < z + h * .5 < q[3])
            p = x0
            for c0, c1 in cuts + [(x1, x1)]:
                if c0 - p > 4:
                    slab(rect(c0 - p, h - 1, (c0 + p) / 2, h / 2), 5, M.fresh(), (0, -Y - 4, z), parent=g, jit=.3, bevel=1.2)
                p = c1
            z += h
    boards(-X, X, ((-84, -42, 52, 92), (34, 72, 0, 100)))
    # the gable
    for i in range(12):
        y = -Y + (i + .5) * Y / 6
        h = Z - 28 + max(0, (1 - abs(y) / (Y + 16)) * (top - foot) + 10)
        o = slab(rect(Y / 6 - 1, h, 0, h / 2), 5, M.fresh(), (-X - 6, y, 28), parent=g, jit=.3, bevel=1.2, grain="z")
        o.rotation_euler = (0, 0, D(-90))
    if stage < 6:
        return g
    red = [plain(f"shingle{i}", c, .8, 0, .15, .2, .7, edge=(196, 120, 88)) for i, c in enumerate(((150, 62, 40), (132, 52, 36), (168, 78, 48), (118, 50, 38)))]
    n = 9
    for k in (-1, 1):
        for r in range(n):
            t0 = r / n * ln
            x = -X - 20 + rnd.uniform(-4, 4)
            while x < X + 18:
                w = min(rnd.uniform(13, 20), X + 22 - x)
                up, out = Vector((0, -k * math.cos(a), math.sin(a))), Vector((0, k * math.sin(a), math.cos(a)))
                o = Vector((x, k * ((Y + 20) - math.cos(a) * t0), foot - 4 + math.sin(a) * t0)) + out * (9 + rnd.uniform(-.6, .6))
                e, h, d = Vector((w - 1, 0, 0)), up * (ln / n * 1.35) - out * 3.4, out * 3
                p = [o - d, o + e - d, o + e + h - d, o + h - d, o, o + e, o + e + h, o + h]
                f = [(3, 2, 1, 0), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)]
                link(mesh("sh", p, f if k < 0 else [tuple(reversed(q)) for q in f], rnd.choice(red)), g)
                x += w
    tube([(-X - 24, 0, top + 12), (X + 24, 0, top + 12)], 5.5, M.honey(), g)
    if stage < 7:
        return g
    slab(rect(42, 74, 53, 37), 6, plain("door", (44, 92, 62), .6, 0, .1, .1, .5, edge=(150, 170, 130)), (0, -Y - 5, 28), parent=g, jit=.2, bevel=1.5)
    nail((66, -Y - 6, 62), 3, g, M.brass())
    slab(rect(34, 32, -63, 72), 3, plain("window", (255, 196, 92), .4, glow=1.4, dirt=0), (0, -Y - 1, 0), parent=g, jit=0, bevel=0)
    for o, q in ((rect(46, 6, -63, 53), "x"), (rect(46, 6, -63, 92), "x"), (rect(6, 40, -84, 72), "z"), (rect(6, 40, -42, 72), "z"), (rect(4, 38, -63, 72), "z")):
        slab(o, 5, M.dark(), (0, -Y - 8, 0), parent=g, jit=.2, bevel=1, grain=q)
    for i in range(6):
        for u in (0, 1):
            o = slab(rect(17, 11, 0, 5.5), 30, grey[(i + u) % 3], (-70 + (u * 18 - 9), 30, foot + 26 + i * 12), parent=g, jit=.2, bevel=1.6)
    flag((X - 20, -6, top + 4), 40, parent=g, w=30)
    return g


def valley():
    """A calm land for whoever has no match behind the pages yet: hills, woods of turned firs, a lake with the ship, a few houses."""
    far = 5200
    lake = lambda x, y: math.exp(-(((x + 330) / 760) ** 2 + ((y - 2350) / 620) ** 2) ** 2)
    def hill(x, y):
        h = 150 * noise.noise((x * .0009, y * .0011, 5)) + 46 * noise.noise((x * .003, y * .0034, 9)) + 7 * noise.noise((x * .02, y * .02, 2))
        rise = max(0, (y - 3000) / (far - 3000))
        return h + 620 * rise ** 1.5 * (1 + .55 * noise.noise((x * .0012, 7, 1))) - 210 * lake(x, y) + 90 * min(1, abs(x) / 2200) ** 2
    nx, ny = 220, 170
    v = [(x0, y0, hill(x0, y0)) for x0 in (-3600 + 7200 * i / nx for i in range(nx + 1)) for y0 in (-500 + (far + 500) * j / ny for j in range(ny + 1))]
    f = [(i * (ny + 1) + j, (i + 1) * (ny + 1) + j, (i + 1) * (ny + 1) + j + 1, i * (ny + 1) + j + 1) for i in range(nx) for j in range(ny)]
    q = Nodes("meadow")
    co, a, b = q.add("TexCoord"), q.add("TexNoise"), q.add("TexNoise")
    a.inputs["Scale"].default_value, a.inputs["Detail"].default_value = .0022, 4
    b.inputs["Scale"].default_value, b.inputs["Detail"].default_value = .035, 6
    q.link(co.outputs["Object"], a.inputs["Vector"])
    q.link(co.outputs["Object"], b.inputs["Vector"])
    fresh = q.mix(b.outputs["Fac"], lin((88, 122, 36)), lin((138, 160, 56)))
    ripe = q.mix(b.outputs["Fac"], lin((150, 150, 60)), lin((186, 176, 88)))
    q.link(q.mix(q.range(a.outputs["Fac"], .44, .66, 0, 1), fresh, ripe), q.b.inputs["Base Color"])
    q.b.inputs["Roughness"].default_value = 1
    link(mesh("meadow", v, f, q.m, None, True))
    level = -118
    w = [(-2600, 1000, level), (1900, 1000, level), (1900, 3900, level), (-2600, 3900, level)]
    link(mesh("lake", w, [(0, 1, 2, 3)], plain("lake", (52, 118, 160), .22, 0, .1, .05, .2, dirt=0)))
    # one of each kind, the others share its shape
    kinds = []
    for i, (h, r, c) in enumerate(((150, 42, (44, 86, 50)), (120, 38, (58, 104, 54)), (174, 46, (38, 76, 48)))):
        before = set(bpy.data.objects)
        fir((0, 0, -9000), h, r, plain(f"fir{i}", c, .7, 0, .2, .2, .6, edge=(110, 146, 88)))
        kinds.append([o.data for o in bpy.data.objects if o not in before])
    n = 0
    while n < 1500:
        y = far * rnd.random() ** .7
        x = rnd.uniform(-1, 1) * (700 + y * .62)
        z = hill(x, y)
        wood = noise.noise((x * .0016, y * .0019, 14)) + .25 * noise.noise((x * .008, y * .008, 3)) + .22 * max(0, (y - 3200) / 2000)
        if z < level + 14 or wood < .10 or y < 700 or abs(x + 330) < 330 and y < 1900:
            n += .05
            continue
        n += 1
        k = rnd.uniform(.75, 1.3)
        for d in rnd.choice(kinds):
            o = bpy.data.objects.new("tree", d)
            o.location, o.scale, o.rotation_euler = (x, y, z - 4), (k, k, k), (0, 0, rnd.uniform(0, 6.28))
            link(o)
    for x, y, k, yaw in ((560, 1750, .85, 32), (860, 2050, .8, -20), (-1330, 2000, .8, 24)):
        house(Vector((x, y, hill(x, y) - 6)), k, yaw)
    ship(Vector((-420, 2150, level + 6)), .8, -16)
    for _ in range(60):
        x, y = rnd.uniform(-1600, 1600), rnd.uniform(500, 3200)
        s = rnd.uniform(8, 26)
        if hill(x, y) > level:
            stone((x, y, hill(x, y) + s * .3), (s, s * .8, s * .6))
    # an eye on a hill, and the air of a morning between it and what is far
    s = bpy.context.scene
    cam = s.camera
    cam.data.type, cam.data.lens, cam.data.clip_end = "PERSP", 34, 30000
    at, to = Vector((0, -900, 640)), Vector((0, 2300, -60))
    cam.matrix_world = Matrix.Translation(at) @ (to - at).to_track_quat("-Z", "Y").to_matrix().to_4x4()
    s.render.film_transparent = False
    s.view_layers[0].use_pass_mist = True
    s.world.mist_settings.start, s.world.mist_settings.depth, s.world.mist_settings.falloff = 1800, 6200, "LINEAR"
    s.use_nodes = True
    t = s.node_tree
    t.nodes.clear()
    r, m, out = t.nodes.new("CompositorNodeRLayers"), t.nodes.new("CompositorNodeMixRGB"), t.nodes.new("CompositorNodeComposite")
    k = t.nodes.new("CompositorNodeMath")
    k.operation, k.inputs[1].default_value = "MULTIPLY", .72
    t.links.new(r.outputs["Mist"], k.inputs[0])
    t.links.new(k.outputs[0], m.inputs[0])
    t.links.new(r.outputs["Image"], m.inputs[1])
    m.inputs[2].default_value = (.62, .70, .74, 1)
    t.links.new(m.outputs[0], out.inputs[0])
