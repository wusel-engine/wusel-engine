# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""More parts for the peoples of The Settlers III, on top of `kit3.py`: gabled houses, round towers of
bricks with domes, barrels, plants, sulfur, bolts, stone balls, gongs."""
import os
import sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from kit3 import *


def framed():
    return STATE["frame"]


def lathe(at, profile, mat, n=36, bump=0.0, name="lathe", smooth=True, freq=.35):
    """A round body: `profile` is a list of (radius, height); `bump` breaks its surface up."""
    x, y, z = at
    s = rnd.random() * 99
    v = []
    for r, h in profile:
        for i in range(n):
            a = 2 * math.pi * i / n
            q = r + bump * noise.noise((r * math.cos(a) * freq + s, r * math.sin(a) * freq, h * freq)) * (r > 1)
            v.append((x + q * math.cos(a), y + q * math.sin(a), z + h))
    k = len(profile) - 1
    f = [(j * n + i, j * n + (i + 1) % n, (j + 1) * n + (i + 1) % n, (j + 1) * n + i) for j in range(k) for i in range(n)]
    f.append(tuple(range(k * n, (k + 1) * n)))
    return mesh(name, v, f, mat, smooth)


def fine(profile, steps=4):
    """More points on a profile, rounded."""
    out = []
    p = [profile[0], *profile, profile[-1]]
    for i in range(1, len(p) - 2):
        for k in range(steps):
            t = k / steps
            out.append(tuple(.5 * (2 * p[i][c] + (p[i + 1][c] - p[i - 1][c]) * t + (2 * p[i - 1][c] - 5 * p[i][c] + 4 * p[i + 1][c] - p[i + 2][c]) * t * t
                                   + (3 * p[i][c] - p[i - 1][c] - 3 * p[i + 1][c] + p[i + 2][c]) * t ** 3) for c in (0, 1)))
    return out + [profile[-1]]


def bricks(at, profile, mats, high=5.0, long=9.0, thick=2.4, skip=None, wear=.7, filled=True, gap=.5):
    """A round wall of blocks, its radius after `profile` [(radius, height), …]; `skip(angle, z)` leaves holes."""
    x, y = at[:2]
    top = profile[-1][1]

    def radius(z):
        for (r0, z0), (r1, z1) in zip(profile, profile[1:]):
            if z <= z1:
                return r0 + (r1 - r0) * (z - z0) / max(z1 - z0, 1e-6)
        return profile[-1][0]
    # in the frame the wall is higher here and lower there, but no stone hangs over a gap
    built = lambda a: top * (.34 + .5 * noise.noise((1.3 * math.cos(a), 1.3 * math.sin(a), x * .13 + y * .07)))
    z, row = profile[0][1], 0
    while z < top - .4:
        h = min(high * (.85 + .3 * rnd.random()), top - z)
        r = radius(z + h / 2)
        n = max(6, round(2 * math.pi * r / long))
        turn = rnd.random()
        for i in range(n):
            a = 2 * math.pi * (i + turn) / n % (2 * math.pi)
            if skip and skip(a, z + h / 2) or framed() and row and z + h > built(a):
                continue
            box((x + (r - thick / 2) * math.cos(a), y + (r - thick / 2) * math.sin(a), z), (thick * (.85 + .4 * rnd.random()), 2 * math.pi * r / n - gap, h - gap * .9), mats[int(rnd.random() * len(mats))], a, wear=wear)
        z += h
        row += 1
    if filled and not framed():
        lathe((x, y, 0), [(r - 1.7, z) for r, z in profile], M["dark"], name="inside")


def near(a, b, w):
    """Whether two angles in radians are closer than `w`."""
    return abs((a - b + math.pi) % (2 * math.pi) - math.pi) < w


def band(at, r, z, h, mats, count, thick=1.4):
    """Painted tiles round a tower."""
    if framed():
        return
    for i in range(count):
        a = 2 * math.pi * i / count
        if few(.2):
            box((at[0] + r * math.cos(a), at[1] + r * math.sin(a), z), (thick, 2 * math.pi * r / count - .3, h), mats[i % len(mats)], a, wear=.1)


def spokes(at, r, z, count, mat, reach=5.0, w=1.4, turn=.1, drop=1.0, only=None):
    """Poles that stick out of a round wall."""
    if framed() and z > 14:
        return
    for i in range(count):
        a = 2 * math.pi * i / count + turn + (rnd.random() - .5) * .12
        if only and not only(a % (2 * math.pi)) or not few(.6):
            continue
        d = Vector((math.cos(a), math.sin(a), 0))
        c = Vector((at[0], at[1], z))
        stick(c + d * (r - 3), c + d * (r + reach * (.75 + .5 * rnd.random())) - Vector((0, 0, drop)), w, mat, w * .9, cut=M["cut"])


def gabled(x0, y0, W, D, H, R, walls, tile, ridge, along="y", front=6.0, out=6.5, rows=6, columns=12, seed=3, skip=None, high=5.0, long=8.0,
           sag=0.0, thick=1.8, frame_wood=None, bare=False, gap=.07):
    """A stone house below a tiled gable roof; the ridge runs along `along`. `skip(wall, s, z)`: holes in the
    walls 0 (left), 1 (right). Returns the ends of the ridge."""
    wood = frame_wood or M["beam"]
    x1, y1 = x0 + W, y0 + D
    for n, w in enumerate(shaft(x0, y0, x1, y1, 0, H)):
        back(w)
        blocks(w, walls, high, long, 2, even=.4, gap=gap, skip=(lambda s, t, n=n: skip(n, s, t)) if skip and n < 2 else None)
    skeleton(x0 + 1, y0 + 1, x1 - 1, y1 - 1, (H - 2,), 3.4, wood)
    # the gables
    ends_ = (((x0, y0), (x1, y0)), ((x1, y1), (x0, y1))) if along == "y" else (((x0, y1), (x0, y0)), ((x1, y0), (x1, y1)))
    for a, b in ends_:
        a, b = Vector((*a, H)), Vector((*b, H))
        n = max(2, round(R / high))
        mesh("inside", [a, b, (a + b) / 2 + Vector((0, 0, R))], [(0, 1, 2)], M["dark"])
        for i in range(n if not framed() else 0):
            t = (i + .55) / n * .5
            p, q = a.lerp(b, t), b.lerp(a, t)
            u = Vector((0, 0, R / n))
            p, q = p + u * i, q + u * i
            blocks((p, q, q + u, p + u), walls, high, long, 1.8, even=.4, gap=gap, wrap=0)
    half, long_ = (W / 2, D) if along == "y" else (D / 2, W)
    k = out / half
    top = H + R + 1.5
    if along == "y":
        a, b = Vector((x0 + half, y0 - front, top)), Vector((x0 + half, y1 + front, top))
        side = Vector((1, 0, 0))
    else:
        a, b = Vector((x0 - front, y0 + half, top)), Vector((x1 + front, y0 + half, top))
        side = Vector((0, 1, 0))
    d = (b - a).normalized()
    if bare:
        return a, b
    bend = (lambda s, t: -sag * 4 * t * (1 - t)) if sag else None
    for m in (-1, 1):
        v = side * m * half * (1 + k) + Vector((0, 0, -R * (1 + k)))
        tiled(a, b - a, v, seed if m < 0 else seed + 5, rows, columns, tile, 1.8, (int(5.4 * (b - a).length), int(4.6 * v.length)), 1.3, bend)
        for e in (0, 1):
            g = a.lerp(b, e) + d * (1.4 if e == 0 else -1.4)
            beam(g + Vector((0, 0, -2.8)), g + v + Vector((0, 0, -2.4)), 2.4, wood)
        c = v + Vector((0, 0, -2.2)) - side * m * 2
        beam(a + c + d * 2, b + c - d * 2, 2.2, wood)
        for i in range(max(3, int(long_ / 9))):
            q = a.lerp(b, (i + .6) / max(3, int(long_ / 9))) + v
            beam(q - v * .16 + Vector((0, 0, -3)), q + Vector((0, 0, -3)) + side * m * .6, 1.9, wood)
    n = max(5, int((b - a).length / 5.4))
    for i in range(n if few(.3) else 0):
        p, q = a + (b - a) * (i / n), a + (b - a) * ((i + 1.12) / n)
        stick(p + Vector((0, 0, .6)), q + Vector((0, 0, 1.1)), 2.0, ridge, 2.4, .1, 9)
    return a, b


def chimney(at, high, brick, slate, w=9.0, d=11.0, pots=2):
    """A square chimney of bricks from `at` upwards with pots of slate."""
    if framed():
        return
    x, y, z = at
    for c in shaft(x - w / 2, y - d / 2, x + w / 2, y + d / 2, z, z + high):
        back(c)
        blocks(c, brick, 2.7, 4.6, 1.3, even=.6, gap=.1)
    for r, h, k in ((.9, 1.8, 0), (1.8, 1.8, 1.7)):
        for c in shaft(x - w / 2 - r, y - d / 2 - r, x + w / 2 + r, y + d / 2 + r, z + high - 1 + k, z + high - 1 + k + h):
            blocks(c, brick, 2, 4.6, 1.2, even=.6, gap=.08)
    mesh("inside", [(x - w / 2, y - d / 2, z + high + 1), (x + w / 2, y - d / 2, z + high + 1), (x + w / 2, y + d / 2, z + high + 1), (x - w / 2, y + d / 2, z + high + 1)], [(0, 1, 2, 3)], M["dark"])
    for i in range(pots):
        q = y + (i - (pots - 1) / 2) * d / pots
        z1 = z + high + 1.6
        for (u, v), (s, t) in (((-2.5, 0), (1.6, 6)), ((2.5, 0), (1.6, 6)), ((0, -2.5), (6, 1.6)), ((0, 2.5), (6, 1.6))):
            box((x + u, q + v, z1), (s, t, 5.4), slate, wear=.3)
        box((x, q, z1), (4, 4, 4.4), M["dark"], wear=0)


def cask(at, r, high, mats, hoop_, count=11, belly=1.14, full=None, level=.86):
    """A barrel of staves with two hoops; `full`: what is in it."""
    if framed():
        return
    x, y, z = at
    for i in range(count):
        a0, a1 = 2 * math.pi * i / count, 2 * math.pi * (i + .94) / count
        v = [(x + q * math.cos(a), y + q * math.sin(a), z + high * t) for t, q in ((0, r), (.25, r * (1 + (belly - 1) * .8)), (.5, r * belly), (.75, r * (1 + (belly - 1) * .8)), (1, r)) for a in (a0, a1)]
        v += [(x + (r - 1) * math.cos(a), y + (r - 1) * math.sin(a), z + high) for a in (a0, a1)] + [(x + (r - 1) * math.cos(a), y + (r - 1) * math.sin(a), z + high * .6) for a in (a0, a1)]
        mesh("stave", v, [(2 * k, 2 * k + 1, 2 * k + 3, 2 * k + 2) for k in range(6)], mats[i % len(mats)])
    for t in (.2, .8):
        hoop((x, y), r * (1 + (belly - 1) * .7) + .2, z + high * t, .75, hoop_, 16)
    if full:
        lathe((x, y, z), [(r - .6, high * level), (r * .5, high * level + .9), (.1, high * level + 1.2)], full, 14, .6)
    else:
        lathe((x, y, z), [(r - .8, high * .7)], M["dark"], 14, name="inside")


def leaf(at, out, size, mat):
    """One leaf that looks along `out`."""
    p, n = Vector(at), Vector(out).normalized()
    u = n.cross(Vector((rnd.random() - .5, rnd.random() - .5, rnd.random() - .2))).normalized()
    v = n.cross(u)
    s = size * (.75 + .5 * rnd.random())
    q = [p - u * s, p - u * s * .2 - v * s * .8 + n * .5, p + u * s, p - u * s * .2 + v * s * .8 + n * .5, p + n * s * .3]
    return mesh("leaf", q, [(0, 1, 4), (1, 2, 4), (2, 3, 4), (3, 0, 4)], mat)


def foliage(where, count, size, mats, up=.8):
    """Leaves at the places `where()` gives, turned to the light and to us."""
    if framed():
        return
    for _ in range(count):
        p, n = where()
        n = Vector(n) + Vector((-.5 + rnd.random() * .9 - .45, -.3 + rnd.random() * .9 - .45, up + rnd.random() * .6))
        leaf(p, n, size, mats[int(rnd.random() * len(mats))])


def grapes(at, mat, size=1.0):
    """A cluster that hangs from `at`."""
    if framed():
        return
    x, y, z = at
    for k, (n, r) in enumerate(((5, 1.9), (5, 2.0), (4, 1.4), (1, 0))):
        for i in range(n):
            a = 2 * math.pi * (i + .5 * k) / n
            stone((x + r * size * math.cos(a), y + r * size * math.sin(a), z - size * (1.2 + 2.0 * k)), 1.35 * size, mat, 1.0)


def sulfur(at, size, mat, seed=1, count=6):
    """Yellow rock that breaks into lumps with edges."""
    if framed():
        return
    r = random.Random(seed)
    x, y, z = at
    boulder(at, [v * .8 for v in size], mat, seed)
    for i in range(count):
        a = 2 * math.pi * (i + r.random() * .5) / count
        q = .45 + .4 * r.random()
        k = .34 + .2 * r.random()
        boulder((x + size[0] * q * math.cos(a), y + size[1] * q * math.sin(a), z + size[2] * (.45 - .5 * q + .5 * r.random())), [v * k for v in size], mat, seed * 13 + i)


def heap(at, radius, high, mat, count=26, size=2.2, seed=5):
    """Lumps in a pile."""
    if framed():
        return
    r = random.Random(seed)
    for i in range(count):
        q = radius * math.sqrt(r.random())
        a = r.random() * 6.283
        z = high * (1 - (q / radius) ** 1.4)
        stone((at[0] + q * math.cos(a), at[1] + q * math.sin(a), at[2] + z), size * (.7 + .6 * r.random()), mat, .85, r.random() * 99)
    lathe(at, [(radius * .95, 0), (radius * .6, high * .55), (.5, high * .95)], mat, 16, 1.0)


def crate(at, size, wood, turn=0.0, full=None):
    """An open box of boards; `full`: lumps in it."""
    if framed():
        return
    x, y, z = at
    w, d, h = size
    c, s = math.cos(turn), math.sin(turn)
    P = lambda u, v, q: Vector((x + u * c - v * s, y + u * s + v * c, z + q))
    for (a, b) in (((-w / 2, -d / 2), (w / 2, -d / 2)), ((w / 2, -d / 2), (w / 2, d / 2)), ((w / 2, d / 2), (-w / 2, d / 2)), ((-w / 2, d / 2), (-w / 2, -d / 2))):
        boards((P(*a, 0), P(*b, 0), P(*b, h), P(*a, h)), 2, wood, 1.4, False, gap=.06)
    for a, b in ((-1, -1), (1, -1), (-1, 1), (1, 1)):
        beam(P(a * w / 2, b * d / 2, 0), P(a * w / 2, b * d / 2, h + 1), 2.2, wood, turn=turn)
    mesh("inside", [P(-w / 2, -d / 2, h * .5), P(w / 2, -d / 2, h * .5), P(w / 2, d / 2, h * .5), P(-w / 2, d / 2, h * .5)], [(0, 1, 2, 3)], M["dark"])
    if full:
        r = random.Random(4)
        for i in range(int(w * d / 7)):
            u, v = (r.random() - .5) * (w - 3), (r.random() - .5) * (d - 3)
            stone(P(u, v, h * .8 + 2.6 * (1 - (2 * u / w) ** 2) * (1 - (2 * v / d) ** 2) + r.random()), 1.9 + r.random(), full, .9, r.random() * 99)


def bolt(tail, tip, shaft_, fletch, r=1.15, head=8.0, wide=2.7, feathers=8.0):
    """A bolt of a ballista: a thick shaft, a head of iron, three feathers."""
    if framed():
        return
    a, b = Vector(tail), Vector(tip)
    d = (b - a).normalized()
    m = b - d * head
    stick(a, m, r, shaft_, r, .03, 8)
    stick(m - d * 2.4, m, r * 1.35, M["iron"], r * 1.5, .01, 8)
    stick(m, m + d * head * .3, r * 1.1, M["iron"], wide, .01, 4)
    stick(m + d * head * .3, b, wide, M["iron"], .15, .01, 4)
    side = d.cross(Vector((0, 0, 1)))
    side = Vector((1, 0, 0)) if side.length < .1 else side.normalized()
    up = side.cross(d)
    for k in range(3):
        w = 2 * math.pi * k / 3 + math.pi / 2
        q = side * math.cos(w) + up * math.sin(w)
        p = a + d * 1.0
        n = q.cross(d) * .25
        v = [p + q * r * .6, p + q * (r + 2.3), p + d * feathers * .7 + q * (r + 2.3), p + d * feathers + q * r * .6]
        mesh("feather", [c + n for c in v] + [c - n for c in v], [(0, 1, 2, 3), (7, 6, 5, 4), (0, 4, 5, 1), (1, 5, 6, 2), (2, 6, 7, 3)], fletch)


def ball(at, r, mat, seed=1):
    """A round of stone, hewn by hand."""
    if framed():
        return None
    x, y, z = at
    if not stage.BALL:
        stone((0, 0, -500), 1, M["rock"])
    v = [p * (1 + .05 * noise.noise(p * 2.2 + Vector((seed * 7.7, 0, 0)))) for p in stage.BALL["v"]]
    o = mesh("ball", v, stage.BALL["f"], mat, True)
    o.location, o.scale = (x, y, z + r), (r, r, r)
    return o


def ball_pile(at, r, side, mat, turn=0.0):
    """Balls in a pyramid with `side` balls along each edge."""
    x, y, z = at
    c, s = math.cos(turn), math.sin(turn)
    for k in range(side):
        n = side - k
        for i in range(n):
            for j in range(n):
                u, v = (i - (n - 1) / 2) * 2.04 * r, (j - (n - 1) / 2) * 2.04 * r
                ball((x + u * c - v * s, y + u * s + v * c, z + k * r * 1.42), r, mat, k * 9 + i * 3 + j)


def disc(at, look, r, mat, rim=None, boss=True, thick=1.6):
    """A gong: a dished disc that looks along `look`."""
    if framed():
        return
    o, d = Vector(at), Vector(look).normalized()
    u = d.cross(Vector((0, 0, 1)))
    u = Vector((1, 0, 0)) if u.length < .1 else u.normalized()
    v = d.cross(u)
    n = 32
    prof = [(1.0, -thick), (1.0, 0), (.93, .7), (.86, .2), (.6, .9), (.36, 1.0), (.3, 1.9), (.16, 2.7), (.02, 2.9)] if boss else [(1.0, -thick), (1.0, 0), (.9, .6), (.5, .8), (.02, .8)]
    pts = [o + (u * math.cos(2 * math.pi * i / n) + v * math.sin(2 * math.pi * i / n)) * q * r + d * h * r * .1 for q, h in prof for i in range(n)]
    f = [(j * n + i, j * n + (i + 1) % n, (j + 1) * n + (i + 1) % n, (j + 1) * n + i) for j in range(len(prof) - 1) for i in range(n)]
    mesh("gong", pts, f, mat, True)
    if rim:
        curve([o + (u * math.cos(2 * math.pi * i / 20) + v * math.sin(2 * math.pi * i / 20)) * r * 1.02 for i in range(21)], r * .075, rim, 6)


def shine(name, colors, rough=.32, metal=.55, scale=(.2, .2, .2)):
    """Polished metal."""
    return material(name, colors, scale, detail=4, rough=rough, metal=metal, bump=.15, contrast=(.3, .7))


def pyramid(middle, half, z0, z1, rows, pitch, mat, hip, trim, seed=1):
    """A pointed roof of four slopes of clay tiles with straight hips."""
    m = Vector(middle)
    pick = lambda i, j, k: noise.cell((i * 1.7 + seed, j * 2.3 + k * 9.1, seed * .37))
    nu, nv = int(half * 2 * 3.4), 110
    for k in range(4):
        w = k * math.pi / 2
        e, f = Vector((math.cos(w), math.sin(w), 0)), Vector((-math.sin(w), math.cos(w), 0))
        verts, tones, there = [], [], []
        for j in range(nv + 1):
            t = j / nv
            for i in range(nu + 1):
                s = i / nu * 2 - 1
                v = t * rows + .2 * noise.noise((s * half * .2, seed + k, t * 3))
                row = math.floor(v)
                c = s * half * t / pitch + (row % 2) * .5
                column = math.floor(c)
                v, c = v - row, c - column
                verts.append(m + (e + f * s) * half * t + Vector((0, 0, z1 + (z0 - z1) * t + 1.5 * v + .9 * math.sin(math.pi * c) + .8 * pick(row, column + k * 31, 1))))
                edge = min(1, min(c, 1 - c) * 6, v * 3.4 + .1)
                tones.append(max(0, min(1, (.24 + .4 * pick(row, column + k * 31, 2) + .34 * (.45 + 1.2 * noise.noise((s * 3, t * 3, seed + k)))) * (.22 + .78 * edge))))
                there.append(noise.cell((column * 1.3 + k, 4.4, row // 2 * 1.7)) < .4)
        faces = [(q, q + nu + 1, q + nu + 2, q + 1) for j in range(nv) for i in range(nu) for q in (j * (nu + 1) + i,) if not framed() or there[q]]
        o = stage.mesh("tiles", verts, faces, mat)
        c = o.data.color_attributes.new("tone", "FLOAT_COLOR", "POINT")
        for i, q in enumerate(tones):
            c.data[i].color = (q, q, q, 1)
        P = lambda s, t, up=0: m + (e + f * s) * half * t + Vector((0, 0, z1 + (z0 - z1) * t + up))
        mesh("under", [P(0, 0, -1), P(-1, 1, -1), P(1, 1, -1)], [(0, 1, 2)], M["dark"])
        beam(P(-1, .985, -1.6), P(1, .985, -1.6), 2.2, trim)
        for i in range(int(half / 2.6)):
            p = P((i + .5) / int(half / 2.6) * 2 - 1, .97, -2.8)
            beam(p - e * 3, p + e * 1.8, 1.9, trim)
        n = max(4, int(half / 3))
        for i in range(n):
            a, b = P(1, i / n, 1.6), P(1, (i + 1.12) / n, 2.0)
            if few(.4):
                stick(a, b, 1.9, hip, 2.3, .1, 8)


def vaulted(x0, y0, W, D, z, high, rows, columns, mat, seed=3, power=.8, tall=1.2, plates=False, over=2.0):
    """A roof bent like a barrel, its axis along y; `rows` from the left eaves over the top to the right ones."""
    pick = lambda i, j, k: noise.cell((i * 1.7 + seed, j * 2.3 + k * 9.1, seed * .37))
    nu, nv = int(D * 4), 220
    at = lambda t, y, k=0.0: Vector((x0 + W / 2 - (W / 2 + over + k) * math.cos(math.pi * t), y, z + (high + k) * math.sin(math.pi * t) ** power))
    verts, tones, there = [], [], []
    for j in range(nv + 1):
        t = j / nv
        down = 1 - abs(2 * t - 1)       # 0 at the eaves, 1 at the top
        for i in range(nu + 1):
            v = (1 - down) * rows / 2
            row = min(math.floor(v), rows // 2)
            c = i / nu * columns + (0 if plates else (row % 2) * .5)
            column = math.floor(c)
            v, c = v - row, c - column
            verts.append(at(t, y0 + D * i / nu, tall * v + (.5 if plates else .9) * math.sin(math.pi * c) + .6 * pick(row, column + (t > .5) * 31, 1)))
            edge = min(1, min(c, 1 - c) * (7 if plates else 5), v * (6 if plates else 3) + .12)
            q = pick(row, column + (t > .5) * 31, 2)
            tones.append(max(0, min(1, ((.42 + .2 * q + .42 * (1 - v)) if plates else (.26 + .44 * q + .3 * (.45 + noise.noise((t * 6, i / nu * 4, seed))))) * (.2 + .8 * edge))))
            there.append(noise.cell((column * 1.3, 4.4, row + (t > .5) * 7.0)) < .4)
    faces = [(q, q + 1, q + nu + 2, q + nu + 1) for j in range(nv) for i in range(nu) for q in (j * (nu + 1) + i,) if not framed() or there[q]]
    o = stage.mesh("tiles", verts, faces, mat)
    c = o.data.color_attributes.new("tone", "FLOAT_COLOR", "POINT")
    for i, q in enumerate(tones):
        c.data[i].color = (q, q, q, 1)
    g = 16
    mesh("under", [at(k / g, y, -1.2) for k in range(g + 1) for y in (y0, y0 + D)], [(2 * k, 2 * k + 1, 2 * k + 3, 2 * k + 2) for k in range(g)], M["dark"])
    return at


def arch(at, y, k, w, mat, n=16, r1=None, t0=0.0, t1=1.0):
    """A bent rib over a vault, `at` as `vaulted` gives it."""
    curve([at(t0 + (t1 - t0) * i / n, y, k) for i in range(n + 1)], w, mat, 8, .05, r1)


def cellar(x0, x1, y0, y1, high, mat, ring, door, wood):
    """A vault of stones against a house, open towards -y, with a door of boards in it."""
    m, r = (x0 + x1) / 2, (x1 - x0) / 2
    P = lambda a, y, k=0.0: Vector((m - (r + k) * math.cos(a), y, (high + k) * math.sin(a) ** .8))
    n, rows = 12, max(2, round((y1 - y0) / 4.6))
    for j in range(rows):
        for i in range(n):
            if not few(.4):
                continue
            a0, a1 = math.pi * i / n, math.pi * (i + 1) / n
            y = y0 + (y1 - y0) * j / rows
            p, q = P(a0, y), P(a1, y)
            front = j == 0
            g = ring if front else mat
            board(p, Vector((0, (y1 - y0) / rows, 0)), q - p, 2.4 + (1.4 if front else 0) + rnd.random() * .5, g[int(rnd.random() * len(g))], .05)
    w = [P(math.pi * i / 14, y0 + 1.6, -1) for i in range(15)]
    mesh("inside", w, [tuple(range(15))], M["dark"])
    k = 6
    for i in range(k):
        u0, u1 = -.86 + 1.72 * i / k, -.86 + 1.72 * (i + 1) / k
        h = (high - 1.4) * (1 - max(abs(u0), abs(u1)) ** 2.4) ** .6
        if few(.2):
            boards(((m + r * u0, y0 + 1, 0), (m + r * u1, y0 + 1, 0), (m + r * u1, y0 + 1, h), (m + r * u0, y0 + 1, h)), 1, door, 1.0)


def window(at, side, w, high, frame_, glass, bars=2, round_=False):
    """A window with a frame on the left wall (`side` 0) or the right one (1); `at`: the middle of its sill."""
    if framed():
        return
    x, y, z = at
    e = Vector((0, -1, 0)) if side == 0 else Vector((1, 0, 0))
    n = Vector((-1, 0, 0)) if side == 0 else Vector((0, -1, 0))
    o = Vector(at)
    up = Vector((0, 0, 1))
    if round_:
        q = [o + e * w / 2 * math.cos(math.pi * i / 8) + up * (high - w / 2 + w / 2 * math.sin(math.pi * i / 8)) for i in range(9)]
        q = [o + e * w / 2] + q + [o - e * w / 2]
    else:
        q = [o + e * w / 2, o + e * w / 2 + up * high, o - e * w / 2 + up * high, o - e * w / 2]
    mesh("glass", [p + n * 1.2 for p in q], [tuple(range(len(q)))], glass)
    curve([p + n * 1.8 for p in q], 1.2, frame_, 6)
    beam(o + e * (w / 2 + 1.6) + n * 2, o - e * (w / 2 + 1.6) + n * 2, 2.4, frame_)
    for i in range(1, bars):
        d = e * (i / bars - .5) * w
        stick(o + d + n * 1.6, o + d + n * 1.6 + up * high * .94, .6, frame_, n=5)
    stick(o + e * w / 2 + n * 1.6 + up * high * .5, o - e * w / 2 + n * 1.6 + up * high * .5, .6, frame_, n=5)
