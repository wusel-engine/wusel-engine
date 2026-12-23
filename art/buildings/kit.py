# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""A kit for buildings of The Settlers III and IV, for Blender: every stone, tile, board and straw is a piece of its own.

Lengths are pixels of the picture at its own size; X goes to the right back, Y to the left back, Z up. All pieces of a
material become one mesh. Each piece carries its own axes (for the grain), its own colour and a number of its own, by
which `finish4.py` finds the seams between pieces."""
import math
import os
import random
import sys
import bpy
import numpy as np
from mathutils import Matrix, Vector, noise
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import stage

V = Vector
rnd = random.Random(5)
PILES = {}
AT = [Matrix.Identity(4)]


def seed(n):
    rnd.seed(n)
    stage.rnd.seed(n)


def reset():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    stage.MATS.clear()
    PILES.clear()
    MATERIAL.clear()
    AT[:] = [Matrix.Identity(4)]


class at:
    """Everything inside the `with` is built at another place, turned by `turn` degrees."""
    def __init__(self, x=0, y=0, z=0, turn=0, scale=1):
        self.m = Matrix.Translation((x, y, z)) @ Matrix.Rotation(math.radians(turn), 4, "Z") @ Matrix.Scale(scale, 4)

    def __enter__(self):
        AT.append(AT[-1] @ self.m)

    def __exit__(self, *_):
        AT.pop()


def r(a, b):
    return a + (b - a) * rnd.random()


def mix(a, b, t):
    return tuple(x + (y - x) * t for x, y in zip(a, b))


# ---- pieces ----------------------------------------------------------------------------------------------------------

def piece(mat, verts, faces, axes=None, origin=None, tint=(1, 1, 1), vary=.25, smooth=False, shade=None, id=None):
    """`axes`: three vectors, the third along the grain. `tint` multiplies the colour, `vary` is how much brightness
    differs from piece to piece, `shade` one factor for each point."""
    p = PILES.setdefault(mat, dict(v=[], f=[], local=[], tint=[], id=[], smooth=[], n=0))
    m = AT[-1]
    o = V(origin) if origin is not None else V(verts[0])
    ax = [V(a).normalized() for a in axes] if axes else [V((1, 0, 0)), V((0, 1, 0)), V((0, 0, 1))]
    off = V((rnd.random() * 97, rnd.random() * 97, rnd.random() * 97))
    b = 1 + (rnd.random() * 2 - 1) * vary
    key = (rnd.random(), rnd.random(), rnd.random()) if id is None else id
    n = p["n"]
    for i, q in enumerate(verts):
        q = V(q)
        d = q - o
        p["v"].append(tuple(m @ q))
        p["local"].append((d.dot(ax[0]) + off.x, d.dot(ax[1]) + off.y, d.dot(ax[2]) + off.z))
        s = b * (shade[i] if shade else 1)
        p["tint"].append((tint[0] * s, tint[1] * s, tint[2] * s, 1))
        p["id"].append((*key, 1))
    p["f"] += [tuple(j + n for j in f) for f in faces]
    p["smooth"] += [smooth] * len(faces)
    p["n"] += len(verts)


def box(mat, corner, u, v, w, bevel=.5, jitter=.25, **k):
    """A block with cut edges. u, v, w: its edges; w is along the grain."""
    c, u, v, w = V(corner), V(u), V(v), V(w)
    if u.cross(v).dot(w) < 0:
        c, u = c + u, -u
    ax = [u.normalized(), v.normalized(), w.normalized()]
    L = [u.length, v.length, w.length]
    b = min(bevel, min(L) * .35)
    pts, index = [], {}
    for i in range(8):
        s = [(i >> a) & 1 for a in range(3)]
        q = c + u * s[0] + v * s[1] + w * s[2] + V([(rnd.random() - .5) * 2 * jitter for _ in range(3)])
        for a in range(3):
            index[i, a] = len(pts)
            d = V((0, 0, 0))
            for e in range(3):
                if e != a:
                    d += ax[e] * (b if s[e] == 0 else -b)
            pts.append(q + d)
    faces = []
    for a in range(3):
        e, f = (a + 1) % 3, (a + 2) % 3
        for side in (0, 1):
            q = [side << a | x << e | y << f for x, y in ((0, 0), (1, 0), (1, 1), (0, 1))]
            loop = [index[i, a] for i in q]
            faces.append(loop if side else loop[::-1])
    mid = sum(pts, V((0, 0, 0))) / 24
    for a in range(3):
        e, f = (a + 1) % 3, (a + 2) % 3
        for x in (0, 1):
            for y in (0, 1):
                i, j = x << e | y << f, 1 << a | x << e | y << f
                faces.append([index[i, e], index[j, e], index[j, f], index[i, f]])
    for i in range(8):
        faces.append([index[i, 0], index[i, 1], index[i, 2]])
    out = []
    for f in faces:
        q = [pts[i] for i in f]
        n = (q[1] - q[0]).cross(q[2] - q[0])
        out.append(f if n.dot(sum(q, V((0, 0, 0))) / len(q) - mid) > 0 else f[::-1])
    piece(mat, pts, out, ax, c, **k)


SPHERE = {}


def sphere(n):
    if n not in SPHERE:
        import bmesh
        bm = bmesh.new()
        bmesh.ops.create_icosphere(bm, subdivisions=n, radius=1)
        SPHERE[n] = [v.co.copy() for v in bm.verts], [tuple(v.index for v in f.verts) for f in bm.faces]
        bm.free()
    return SPHERE[n]


def rock(mat, mid, size, square=.72, rough=.3, axes=None, fine=2, **k):
    """A stone; `square`: how much of a box it has (1 = ball)."""
    vs, fs = sphere(fine)
    s = rnd.random() * 99
    ax = [V(a).normalized() for a in axes] if axes else [V((1, 0, 0)), V((0, 1, 0)), V((0, 0, 1))]
    mid = V(mid)
    out = []
    for p in vs:
        q = V([max(-square, min(square, c)) for c in p]) / square * (.8 + .2 * square)
        q *= 1 + rough * noise.noise(p * 1.3 + V((s, 0, 0)))
        out.append(mid + ax[0] * q.x * size[0] + ax[1] * q.y * size[1] + ax[2] * q.z * size[2])
    k.setdefault("smooth", True)
    piece(mat, out, fs, ax, mid, **k)


def tube(mat, points, radii, n=9, caps=None, wobble=.1, grain=True, **k):
    """A log, beam or rope along points. `caps`: material of its ends."""
    pts = [V(p) for p in points]
    if not hasattr(radii, "__len__"):
        radii = [radii] * len(pts)
    if len(pts) == 2:                      # more points, so that it can be a little crooked
        a, b = pts
        m = max(2, int((b - a).length / 7))
        pts = [a + (b - a) * i / m for i in range(m + 1)]
        radii = [radii[0] + (radii[-1] - radii[0]) * i / m for i in range(m + 1)]
    s = rnd.random() * 99
    key = (rnd.random(), rnd.random(), rnd.random())
    tint = k.pop("tint", (1, 1, 1))
    t0 = (pts[-1] - pts[0]).normalized()
    side = t0.cross(V((0, 0, 1)))
    if side.length < .1:
        side = t0.cross(V((0, 1, 0)))
    side.normalize()
    verts, faces = [], []
    for i, p in enumerate(pts):
        t = (pts[min(i + 1, len(pts) - 1)] - pts[max(i - 1, 0)]).normalized()
        side = (side - t * side.dot(t)).normalized()
        up = t.cross(side)
        q = p + (side * noise.noise((s, i * .9, 0)) + up * noise.noise((s, i * .9, 9))) * radii[i] * wobble * 2
        for j in range(n):
            w = 2 * math.pi * j / n
            d = radii[i] * (1 + wobble * noise.noise((math.cos(w) * 1.5 + s, math.sin(w) * 1.5, i * .5)) * 1.5)
            verts.append(q + side * d * math.cos(w) + up * d * math.sin(w))
    for i in range(len(pts) - 1):
        for j in range(n):
            faces.append((i * n + j, i * n + (j + 1) % n, (i + 1) * n + (j + 1) % n, (i + 1) * n + j))
    ax = [side, t0.cross(side), t0]
    piece(mat, verts, faces, ax, pts[0], tint, smooth=True, id=key, **k)
    for end in (0, len(pts) - 1):
        ring = verts[end * n:(end + 1) * n]
        piece(caps or mat, ring, [tuple(range(n)) if end else tuple(reversed(range(n)))], ax, pts[end], id=None if caps else key,
              tint=(1, 1, 1) if caps else tint, vary=.15)


def lathe(mat, profile, n=40, bump=None, a0=0, a1=360, **k):
    """Turned round the z axis: profile = [(radius, z)…]; bump(angle, i) moves a point outwards."""
    full = a1 - a0 >= 360
    m = n if full else n + 1
    vs, fs = [], []
    for i, (q, z) in enumerate(profile):
        for j in range(m):
            w = math.radians(a0 + (a1 - a0) * j / n)
            d = q + (bump(w, i) if bump else 0)
            vs.append((d * math.cos(w), d * math.sin(w), z))
    for i in range(len(profile) - 1):
        for j in range(n if not full else m):
            a, b = i * m + j, i * m + (j + 1) % m
            fs.append((a, b, b + m, a + m))
    k.setdefault("smooth", True)
    piece(mat, vs, fs, origin=(0, 0, 0), **k)


def poly(mat, pts, **k):
    pts = [V(p) for p in pts]
    u = (pts[1] - pts[0]).normalized()
    n = u.cross(pts[-1] - pts[0]).normalized()
    k.setdefault("vary", 0)
    piece(mat, pts, [tuple(range(len(pts)))], [u, n, n.cross(u)], pts[0], **k)


def core(mat, x0, y0, x1, y1, z0, z1):
    """What is seen through the gaps."""
    box(mat, (x0, y0, z0), (x1 - x0, 0, 0), (0, y1 - y0, 0), (0, 0, z1 - z0), 0, 0, vary=0)


# ---- parts of buildings ----------------------------------------------------------------------------------------------

def ashlar(mat, a, b, z0, z1, high=5, long=9, deep=3, skip=None, tints=None, lean=0, gap=.5, bevel=.8, out=1, vary=.25):
    """Cut stones in rows from a to b; the outside is on the right of a → b. `lean`: how far the top stands back."""
    a, b = V((*a, 0)), V((*b, 0))
    L, d = (b - a).length, (b - a).normalized()
    o = V((d.y, -d.x, 0))
    rows = max(1, round((z1 - z0) / high))
    h = (z1 - z0) / rows
    for row in range(rows):
        z = z0 + row * h
        back = lean * (row + .5) / rows
        p = -long * (.5 if row % 2 else 0) - r(0, 2)
        while p < L - .2:
            w = long * r(.7, 1.35)
            q0, q1 = max(p, 0), min(p + w, L)
            if L - q1 < long * .3:
                q1 = L
            p = q1 if q1 == L else p + w
            if q1 - q0 < 1 or skip and skip((q0 + q1) / 2, z + h / 2):
                continue
            t = rnd.choice(tints) if tints else (1, 1, 1)
            stand = r(-.1, .5) * out
            c = a + d * (q0 + gap / 2) + V((0, 0, z + gap / 2)) + o * (stand - back)
            box(mat, c, -o * deep, V((0, 0, h - gap)), d * (q1 - q0 - gap), bevel, .3, tint=t, vary=vary)


def fieldstones(mat, a, b, z0, z1, size=6, deep=3, skip=None, tints=None, vary=.3):
    """Round stones, laid without mortar."""
    a, b = V((*a, 0)), V((*b, 0))
    L, d = (b - a).length, (b - a).normalized()
    o = V((d.y, -d.x, 0))
    z, row = z0, 0
    while z < z1 - .5:
        h = min(size * r(.6, .85), z1 - z)
        p = -size * r(0, .8)
        while p < L:
            w = size * r(.8, 1.6)
            q0, q1 = max(p, 0), min(p + w, L)
            p += w
            if q1 - q0 < 1.2 or skip and skip((q0 + q1) / 2, z + h / 2):
                continue
            t = rnd.choice(tints) if tints else (1, 1, 1)
            rock(mat, a + d * (q0 + q1) / 2 + V((0, 0, z + h / 2)) - o * (deep * .5 - r(0, 1)), ((q1 - q0) * .54, deep * .7, h * .56), .7, .3,
                 (d, o, (0, 0, 1)), tint=t, vary=vary)
        z += h
        row += 1


def ring(count, radius, z=0, a0=0, a1=360):
    """Places on a circle: (point, outwards, along)."""
    for i in range(count):
        w = math.radians(a0 + (a1 - a0) * (i + .5) / count)
        o = V((math.cos(w), math.sin(w), 0))
        yield o * radius + V((0, 0, z)), o, V((-o.y, o.x, 0))


def drum(mat, r0, r1, z0, z1, high=5, long=9, deep=3, skip=None, tints=None, round_=False, gap=.5, vary=.25, swell=None, bevel=.8):
    """A round wall of stones, radius r0 below and r1 above; swell(t) adds to it."""
    rows = max(1, round((z1 - z0) / high))
    h = (z1 - z0) / rows
    for row in range(rows):
        t = (row + .5) / rows
        q = r0 + (r1 - r0) * t + (swell(t) if swell else 0)
        q1 = r0 + (r1 - r0) * (t + 1 / rows) + (swell(t + 1 / rows) if swell else 0)
        n = max(6, round(2 * math.pi * q / long))
        turn = 180 / n * (row % 2) + r(0, 3)
        up = V((0, 0, h)) + V((0, 0, 0))
        for p, o, d in ring(n, q, z0 + row * h, turn, 360 + turn):
            if skip and skip(math.degrees(math.atan2(o.y, o.x)) % 360, z0 + row * h + h / 2):
                continue
            w = 2 * math.pi * q / n
            k = dict(tint=rnd.choice(tints) if tints else (1, 1, 1), vary=vary)
            slope = (o * (q1 - q) + up).normalized()
            out = d.cross(slope).normalized()
            if out.dot(o) < 0:
                out = -out
            if round_:
                rock(mat, p + slope * h / 2 - out * (deep * .5 - r(0, .8)), (w * .54, deep * .7, h * .56), .7, .3, (d, out, slope), **k)
            else:
                box(mat, p - d * (w - gap) / 2 + slope * gap / 2 + out * r(-.1, .5), -out * deep, slope * (h - gap), d * (w - gap), bevel, .3, **k)


def planks(mat, corner, along, across, count, thick=1.2, tints=None, gap=.35, ragged=1.5, parts=1, bevel=.4, vary=.22, warp=.6):
    """Boards side by side over a slope or wall: `along` their length, `across` over all of them."""
    c, u, w = V(corner), V(along), V(across)
    n = u.cross(w).normalized()
    if n.z < -.01:
        n = -n
    e, one = u.normalized(), w / count
    f = w.normalized()
    for i in range(count):
        cuts = [0] + sorted(r(.3, .7) if parts == 2 else (j + r(-.2, .2)) / parts for j in range(1, parts)) + [1]
        for a, b in zip(cuts, cuts[1:]):
            s0, s1 = r(-ragged, ragged) if a == 0 else .25, r(-ragged, ragged) if b == 1 else -.25
            p = c + u * a + e * s0 + one * i + f * gap / 2 + n * r(0, warp)
            box(mat, p, one - f * gap, n * thick, u * (b - a) + e * (s1 - s0) + n * r(-warp, warp), bevel, .15, tint=rnd.choice(tints) if tints else (1, 1, 1), vary=vary)


def tiles(mat, corner, along, down, columns, rows, thick=1.2, tints=None, lap=1.35, curve=0, sag=0, skip=None, vary=.25, askew=.5, lift=1.0, pointed=0):
    """A slope of tiles or shingles, row over row from the eaves up. `corner`: where the ridge begins.
    curve: how round a tile is across; sag: how much the slope hangs through."""
    c, u, w = V(corner), V(along), V(down)
    n = u.cross(w).normalized()
    if n.z < 0:
        n = -n
    e, f = u.normalized(), w.normalized()
    cw, rh = u.length / columns, w.length / rows
    place = lambda s, t: c + u * s + w * t - n * sag * 4 * t * (1 - t)
    for row in range(rows):
        t0, t1 = row / rows, min(1.02, (row + lap) / rows)
        shift = .5 * (row % 2)
        for i in range(-1, columns + 1):
            s0, s1 = (i + shift) / columns, (i + 1 + shift) / columns
            s0, s1 = max(s0, 0), min(s1, 1)
            if s1 - s0 < .25 / columns or skip and skip((s0 + s1) / 2, (t0 + t1) / 2):
                continue
            tint = rnd.choice(tints) if tints else (1, 1, 1)
            k = dict(tint=tint, vary=vary)
            g = min(.22, cw * .06) / u.length
            a = place(s0 + g, t0) + n * r(0, .2)
            low = place(s0 + g, t1) + n * (lift + r(0, askew)) + e * r(-askew, askew) * .5 + f * r(-askew, askew)
            side = u * (s1 - s0 - 2 * g)
            d = low - a
            nn = side.cross(d).normalized()
            if nn.dot(n) < 0:
                nn = -nn
            if not curve and not pointed:
                box(mat, a, side, nn * thick, d, min(.35, thick * .3), .12, **k)
                continue
            m = 6
            vs, fs = [], []
            for z in (0, 1):
                for j in range(m + 1):
                    q = j / m
                    high = curve * math.sin(math.pi * q)
                    base = a + side * q + d * z + nn * high - (d * pointed * (abs(2 * q - 1) ** 2) if z else V((0, 0, 0)))
                    vs += [base, base + nn * thick]
            at_ = lambda z, j, h: z * (m + 1) * 2 + j * 2 + h
            for j in range(m):
                fs.append((at_(0, j, 1), at_(1, j, 1), at_(1, j + 1, 1), at_(0, j + 1, 1)))
                fs.append((at_(0, j, 0), at_(0, j + 1, 0), at_(1, j + 1, 0), at_(1, j, 0)))
                fs.append((at_(1, j, 0), at_(1, j + 1, 0), at_(1, j + 1, 1), at_(1, j, 1)))
                fs.append((at_(0, j, 0), at_(0, j, 1), at_(0, j + 1, 1), at_(0, j + 1, 0)))
            for j in (0, m):
                q = (at_(0, j, 0), at_(1, j, 0), at_(1, j, 1), at_(0, j, 1))
                fs.append(q if j == 0 else q[::-1])
            piece(mat, vs, fs, [e, nn, d], a, **k)


def blade(mat, a, d, width, up, bend=0, **k):
    """A straw or blade of grass from a along d, flat side towards `up`."""
    a, d, up = V(a), V(d), V(up).normalized()
    s = d.cross(up).normalized() * width / 2
    m = a + d * .55 + up * bend * .4
    e = a + d - up * bend * .6
    k.setdefault("id", (.2, .9, .5))          # no seams between straws
    piece(mat, [a - s, a + s, m + s * .9, m - s * .9, e], [(0, 1, 2, 3), (3, 2, 4)], [s, up, d], a, **k)


def straw(mat, place, area, layers, long, width=.9, density=.55, tints=None, stand=1.4, wild=.18, vary=.3, below=None):
    """Thatch: place(s, t) gives (point, down, outwards) for s, t in 0..1, t from the ridge to the eaves; `area` =
    (length of the ridge, length of the slope). Straws lie in layers from the eaves up."""
    for layer in range(layers):
        t = 1 - (layer + .75) / layers
        L = area(t) if callable(area) else area
        n = int(L * density / width * 2.2)
        for i in range(n):
            s = (i + rnd.random()) / n
            p, d, o = place(s, max(0, t + r(-.5, .5) / layers))
            side = d.cross(o)
            q = (d + side * r(-wild, wild)).normalized() * long * r(.7, 1.2)
            blade(mat, p + o * r(0, stand), q + o * r(-.02, .10) * long, width * r(.7, 1.4), o, r(-.5, 1.2), tint=rnd.choice(tints) if tints else (1, 1, 1), vary=vary)


def slope(corner, along, down, sag=0):
    """The place function of a flat slope for `straw`."""
    c, u, w = V(corner), V(along), V(down)
    n = u.cross(w).normalized()
    if n.z < 0:
        n = -n
    d = w.normalized()
    return lambda s, t: (c + u * s + w * t - n * sag * 4 * t * (1 - t), d, n)


def cone(top, low, z_top, z_low, belly=0):
    """The place function of a round roof."""
    def place(s, t):
        w = 2 * math.pi * s
        o = V((math.cos(w), math.sin(w), 0))
        q = top + (low - top) * t + belly * 4 * t * (1 - t)
        z = z_top + (z_low - z_top) * t
        dq = (low - top) + belly * 4 * (1 - 2 * t)
        d = (o * dq + V((0, 0, z_low - z_top))).normalized()
        n = (V((0, 0, 1)) - d * d.z).normalized()
        return o * q + V((0, 0, z)), d, n
    return place


def grass(mat, x, y, high=8, count=9, spread=3, tints=None):
    for _ in range(count):
        w = rnd.random() * 2 * math.pi
        o = V((math.cos(w), math.sin(w), 0))
        blade(mat, V((x, y, 0)) + o * r(0, spread * .5), o * r(.15, .6) * high + V((0, 0, high * r(.5, 1))), r(.8, 1.5), V((-.5, -.5, .7)), 0,
              tint=rnd.choice(tints) if tints else (1, 1, 1), vary=.35)


def leaves(mat, points, size=3, tints=None, facing=(-.6, -.45, .65)):
    f = V(facing)
    for p in points:
        n = (f + V([r(-.7, .7) for _ in range(3)])).normalized()
        u = n.cross(V((r(-1, 1), r(-1, 1), r(-1, 1)))).normalized()
        w = n.cross(u)
        s = size * r(.6, 1.25)
        p = V(p)
        piece(mat, [p, p + u * s * .55 + w * s * .4, p + w * s * 1.15, p - u * s * .55 + w * s * .4], [(0, 1, 2, 3)], [u, n, w], p,
              tint=rnd.choice(tints) if tints else (1, 1, 1), vary=.35)


def heap(mat, x, y, radius, high, size=2.4, count=60, z=0, tints=None, rough=.5, stretch=(1, 1)):
    """Lumps, thrown on a heap."""
    for i in range(count):
        q = math.sqrt((i + .5) / count)
        w = i * 2.39996
        px, py = x + radius * q * math.cos(w) * stretch[0], y + radius * q * math.sin(w) * stretch[1]
        s = size * r(.6, 1.25)
        a = V((r(-1, 1), r(-1, 1), r(-1, 1))).normalized()
        b = a.cross(V((r(-1, 1), r(-1, 1), r(-1, 1)))).normalized()
        rock(mat, (px, py, z + high * (1 - q * q) + s * .35), (s * r(.7, 1.3), s * r(.6, 1), s * r(.6, .9)), .55, rough, (a, b, a.cross(b)), 1,
             tint=rnd.choice(tints) if tints else (1, 1, 1), smooth=False)


def logs(bark, cut, corner, along, across, up, count, rows, radius, tints=None, pyramid=True, ragged=1.5):
    """A stack of logs: `along` a log, `across` from one to the next."""
    c, u, w, z = V(corner), V(along), V(across).normalized(), V(up).normalized()
    for row in range(rows):
        n = count - row if pyramid else count - (row % 2)
        for i in range(n):
            q = radius * r(.85, 1.1)
            p = c + w * (2 * i + (row if pyramid else row % 2) + 1) * radius * 1.02 + z * (radius + row * radius * 1.74)
            e = u.normalized()
            tube(bark, [p + e * r(-ragged, ragged), p + u + e * r(-ragged, ragged)], q, 8, cut, .08, tint=rnd.choice(tints) if tints else (1, 1, 1))


def split_logs(bark, cut, count, r0, r1, z0, z1, radius, tints=None, skip=None, turn=0):
    """Logs that stand round a clamp and lean on it."""
    for i in range(count):
        w = 360 * (i + r(-.2, .2)) / count + turn
        if skip and skip(w % 360):
            continue
        a = math.radians(w)
        o = V((math.cos(a), math.sin(a), 0))
        q = radius * r(.8, 1.2)
        z = z1 + r(-1.5, 1.5)
        tube(bark, [o * r0 + V((0, 0, z0)), o * r1 + V((0, 0, z))], [q, q * .92], 8, cut, .1, tint=rnd.choice(tints) if tints else (1, 1, 1))


def basket(weave, rim, x, y, radius, high, z=0):
    """Woven, open above."""
    with at(x, y, z):
        lathe(rim, [(radius * .7, .5), (radius * .95, high * .9), (.1, high * .75)], 14, vary=0, tint=(.35, .3, .25))
        rows = max(3, round(high / 1.6))
        for i in range(rows):
            t = i / (rows - 1)
            q = radius * (.78 + .25 * t)
            pts = [(q * math.cos(w * math.pi / 7) * (1 + .05 * (-1) ** (w + i)), q * math.sin(w * math.pi / 7) * (1 + .05 * (-1) ** (w + i)), .8 + t * (high - .8)) for w in range(15)]
            tube(weave if i < rows - 1 else rim, pts, high / rows * .62, 5, None, .02, vary=.2)


def beam(mat, a, b, q=2.4, high=None, bevel=.7, **k):
    """A squared timber from a to b, 2q wide."""
    a, b = V(a), V(b)
    d = (b - a).normalized()
    s = d.cross(V((0, 0, 1)))
    s = s.normalized() if s.length > .1 else V((1, 0, 0))
    u = s.cross(d).normalized()
    h = high or q
    k.setdefault("vary", .15)
    box(mat, a - s * q - u * h, s * 2 * q, u * 2 * h, b - a, bevel, .4, **k)


def bent(mat, a, mid, b, q, steps=9, **k):
    """A timber or bough bent through mid."""
    a, m, b = V(a), V(mid), V(b)
    c = m * 2 - (a + b) / 2
    pts = [a * (1 - t) ** 2 + c * 2 * t * (1 - t) + b * t * t for t in (i / steps for i in range(steps + 1))]
    k.setdefault("wobble", .05)
    tube(mat, pts, q, **k)


def clods(mat, profile, size, thick=1.6, tints=None, skip=None, rough=.35, gap=.94, vary=.3, shade=None, wild=0):
    """Sods, clods or daubs laid in rows over a round body; profile = [(radius, z)…] from below to the top.
    wild: how much they differ in size, place and tilt."""
    pts = [V((q, 0, z)) for q, z in profile]
    run = [0]
    for a, b in zip(pts, pts[1:]):
        run.append(run[-1] + (b - a).length)
    rows = max(1, round(run[-1] / size))
    for row in range(rows):
        s = (row + .5) / rows * run[-1]
        i = max(j for j in range(len(run) - 1) if run[j] <= s)
        t = (s - run[i]) / (run[i + 1] - run[i])
        p, up = pts[i].lerp(pts[i + 1], t), (pts[i + 1] - pts[i]).normalized()
        n = max(4, round(2 * math.pi * p.x / (size * 1.25)))
        for j in range(n):
            w = 2 * math.pi * (j + .5 * (row % 2) + r(-.12, .12)) / n
            if skip and skip(math.degrees(w) % 360, p.z):
                continue
            turn = Matrix.Rotation(w, 3, "Z")
            o, u = turn @ V((up.z, 0, -up.x)), turn @ up
            tint = rnd.choice(tints) if tints else (1, 1, 1)
            if shade:
                f = shade(math.degrees(w) % 360, p.z)
                tint = tuple(c * f for c in tint)
            half, tall, side, at_ = math.pi * p.x / n * gap, run[-1] / rows * .52, o.cross(u), turn @ p
            if wild:
                k, tilt = r(1 - .4 * wild, 1 + .55 * wild), r(-.5, .5) * wild
                half, tall = half * k, tall * k * r(.8, 1.2)
                at_ = at_ + u * r(-.5, .5) * wild * size * .6 + o * (k - 1) * 1.2
                side, u = side * math.cos(tilt) + u * math.sin(tilt), u * math.cos(tilt) - side * math.sin(tilt)
            rock(mat, at_ + o * r(-.3, .5), (half, thick * r(.8, 1.3), tall), .75, rough, (side, o, u), tint=tint, vary=vary)


def mouth(at_, out, wide, high, stones, dark, ember=None, count=9, size=3, deep=4, tints=None):
    """An arched opening: `at_` its middle on the ground, `out` the way it looks. Stones around it, fire in it."""
    o = V((*out, 0)).normalized()
    d = V((-o.y, o.x, 0))
    c = V(at_)
    half, spring = wide / 2, high - wide / 2
    path = [c + d * half + V((0, 0, z)) for z in (0, spring)] + \
           [c + d * half * math.cos(w) + V((0, 0, spring + half * math.sin(w))) for w in (math.pi * i / 10 for i in range(1, 10))] + \
           [c - d * half + V((0, 0, z)) for z in (spring, 0)]
    poly(dark, [p + o * .3 for p in path])
    total = sum((b - a).length for a, b in zip(path, path[1:]))
    for i in range(count):
        s = (i + .5) / count * total
        for a, b in zip(path, path[1:]):
            L = (b - a).length
            if s <= L:
                break
            s -= L
        p, u = a.lerp(b, min(1, s / L)), (b - a).normalized()
        rock(stones, p + u.cross(o) * size * .1 + o * .6, (total / count * .54, deep * .5, size * .6), .72, .25, (u, o, u.cross(o)), tint=rnd.choice(tints) if tints else (1, 1, 1))
    if ember:
        fire(ember, c, o, wide, high)


def fire(mat, c, o, wide, high, count=26):
    """Embers that lie inside an opening."""
    d = V((-o.y, o.x, 0))
    for _ in range(count):
        q = r(-.38, .38)
        z = r(0, .34) * (1 - abs(q) * 1.6)
        s = wide * r(.05, .1)
        rock(mat, c + d * q * wide + V((0, 0, z * high + s * .6)) + o * r(.3, 1), (s * 1.2, s, s), .6, .5, (d, o, (0, 0, 1)), 1, smooth=False, tint=(1, r(.5, 1), r(.4, 1)))


# ---- materials -------------------------------------------------------------------------------------------------------

MATERIAL = {}


STYLE = dict(grit=.62, shine=.3, polish=0)


def style(**k):
    """How all materials that follow look: grit = strength of the finest grain, shine = highlights, polish = less rough."""
    STYLE.update(k)


def material(name, colors, grain=(.3, .3, .3), detail=5, contrast=(.3, .7), bump=.5, rough=.85, metal=0, glow=0, crevice=1.0, wear=.25):
    """Colours along a noise in the piece's own axes, times the piece's tint, darker in crevices."""
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    m.use_backface_culling = False
    t = m.node_tree
    n, l = t.nodes, t.links
    b = n["Principled BSDF"]
    b.inputs["Roughness"].default_value, b.inputs["Metallic"].default_value = rough - STYLE["polish"], metal
    b.inputs["Specular IOR Level"].default_value = STYLE["shine"]
    a = n.new("ShaderNodeAttribute")
    a.attribute_name = "local"
    mp = n.new("ShaderNodeMapping")
    mp.inputs["Scale"].default_value = grain
    l.new(a.outputs["Vector"], mp.inputs["Vector"])
    ns = n.new("ShaderNodeTexNoise")
    ns.inputs["Scale"].default_value, ns.inputs["Detail"].default_value = 1, detail
    ns.inputs["Roughness"].default_value = STYLE["grit"]
    l.new(mp.outputs[0], ns.inputs["Vector"])
    ramp = n.new("ShaderNodeValToRGB")
    e = ramp.color_ramp.elements
    while len(e) < len(colors):
        e.new(.5)
    for i, c in enumerate(colors):
        e[i].position = contrast[0] + (contrast[1] - contrast[0]) * i / max(1, len(colors) - 1)
        e[i].color = stage.linear(c)
    l.new(ns.outputs["Fac"], ramp.inputs["Fac"])
    tint = n.new("ShaderNodeAttribute")
    tint.attribute_name = "tint"
    mul = n.new("ShaderNodeMix")
    mul.data_type, mul.blend_type = "RGBA", "MULTIPLY"
    mul.inputs["Factor"].default_value = 1
    l.new(ramp.outputs[0], mul.inputs["A"])
    l.new(tint.outputs["Color"], mul.inputs["B"])
    color = mul.outputs["Result"]
    if crevice:
        ao = n.new("ShaderNodeAmbientOcclusion")
        ao.samples = 4
        ao.inputs["Distance"].default_value = 5
        pw = n.new("ShaderNodeMath")
        pw.operation = "POWER"
        pw.inputs[1].default_value = 1.6 * crevice
        l.new(ao.outputs["AO"], pw.inputs[0])
        dim = n.new("ShaderNodeMix")
        dim.data_type, dim.blend_type = "RGBA", "MULTIPLY"
        dim.inputs["Factor"].default_value = 1
        l.new(color, dim.inputs["A"])
        l.new(pw.outputs[0], dim.inputs["B"])
        color = dim.outputs["Result"]
    l.new(color, b.inputs["Base Color"])
    if glow:
        l.new(mul.outputs["Result"], b.inputs["Emission Color"])
        b.inputs["Emission Strength"].default_value = glow
    if bump:
        bp = n.new("ShaderNodeBump")
        bp.inputs["Strength"].default_value, bp.inputs["Distance"].default_value = bump, 1
        l.new(ns.outputs["Fac"], bp.inputs["Height"])
        l.new(bp.outputs[0], b.inputs["Normal"])
    own = n.new("ShaderNodeAttribute")
    own.attribute_name = "own"
    out = n.new("ShaderNodeOutputAOV")
    out.aov_name = "piece"
    l.new(own.outputs["Color"], out.inputs["Color"])
    MATERIAL[name] = m
    return name


def build():
    """Turns the piles into meshes. Returns all triangles, for the shadow."""
    tris = []
    for name, p in PILES.items():
        me = bpy.data.meshes.new(name)
        me.from_pydata(p["v"], [], p["f"])
        me.polygons.foreach_set("use_smooth", p["smooth"])
        for key, kind, dim in (("local", "FLOAT_VECTOR", "vector"), ("tint", "FLOAT_COLOR", "color"), ("own", "FLOAT_COLOR", "color")):
            at_ = me.attributes.new(key, kind, "POINT")
            at_.data.foreach_set(dim, np.array(p["id" if key == "own" else key], np.float32).ravel())
        me.update()
        o = bpy.data.objects.new(name, me)
        bpy.context.collection.objects.link(o)
        me.materials.append(MATERIAL[name])
        me.calc_loop_triangles()
        ix = np.empty(len(me.loop_triangles) * 3, np.int32)
        me.loop_triangles.foreach_get("vertices", ix)
        tris.append(np.array(p["v"], np.float32)[ix].reshape(-1, 3, 3))
    return np.concatenate(tris)


# ---- picture ---------------------------------------------------------------------------------------------------------

def picture(out, name, size, corner, travel, times=4, samples=24, sun=4.2, sky=.32, sky_color=(1, .95, .88), sun_color=(1, .95, .86), threads=3):
    """Writes OUT/name-xTIMES.png, -piece.png (the numbers of the pieces) and -fallen.npy (triangles of the shadow)."""
    tris = build()
    right, up, _ = stage.camera(42, 45, size, corner)
    stage.light(travel, sun, sky_color, sky, 3)
    bpy.data.lights["sun"].color = sun_color
    t = np.array(travel) / -travel[2]
    q = tris + np.maximum(tris[..., 2:], 0) * t
    q[..., 2] = 0
    flat = np.stack([corner[0] + q @ np.array(right), corner[1] - q @ np.array(up)], -1)
    np.save(f"{out}/{name}-fallen.npy", flat.astype(np.float32))
    s = bpy.context.scene
    layer = s.view_layers[0]
    v = layer.aovs.add()
    v.name, v.type = "piece", "COLOR"
    s.use_nodes = True
    tree = s.node_tree
    tree.nodes.clear()
    rl = tree.nodes.new("CompositorNodeRLayers")
    f = tree.nodes.new("CompositorNodeOutputFile")
    f.base_path = out
    f.format.file_format, f.format.color_mode, f.format.color_depth = "PNG", "RGB", "8"
    f.file_slots[0].path = f"{name}-piece-"
    f.format.color_management = "OVERRIDE"
    f.format.view_settings.view_transform = "Raw"
    tree.links.new(rl.outputs["piece"], f.inputs[0])
    c = tree.nodes.new("CompositorNodeComposite")
    tree.links.new(rl.outputs["Image"], c.inputs[0])
    s.render.engine = "CYCLES"
    s.cycles.device, s.cycles.samples = "CPU", samples
    s.cycles.use_denoising = False
    s.cycles.use_adaptive_sampling = True
    s.cycles.adaptive_threshold = .03
    s.cycles.max_bounces, s.cycles.diffuse_bounces, s.cycles.glossy_bounces = 2, 2, 1
    s.render.film_transparent = True
    s.render.resolution_x, s.render.resolution_y = size[0] * times, size[1] * times
    s.render.resolution_percentage = 100
    s.view_settings.view_transform = "Standard"
    s.render.image_settings.file_format, s.render.image_settings.color_mode = "PNG", "RGBA"
    s.render.threads_mode, s.render.threads = "FIXED", int(os.environ.get("THREADS", threads))
    s.render.filepath = f"{out}/{name}-x{times}.png"
    bpy.ops.render.render(write_still=True)
    piece_file = f"{out}/{name}-piece-{s.frame_current:04d}.png"
    os.replace(piece_file, f"{out}/{name}-piece.png")
    print("pieces", {k: p["n"] for k, p in PILES.items()}, "triangles", len(tris))
