# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Small things that ornaments are made of: smooth tubes, plinths, columns, shrubs, flowers, palms, cloth, fire,
figures; and how an ornament looks while it is built. On top of `parts3.py`."""
import os
import sys
import numpy as np
from mathutils import geometry
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from parts3 import *


def flat(name, dark, mid, light, scale=.5, **more):
    return material(name, [dark, mid, light], (scale,) * 3, **{**dict(detail=5, bump=.4), **more})


def tube(points, radii, mat, n=10, smooth=True):
    """A bent tube through the points, as thick as `radii` say."""
    p = [Vector(q) for q in points]
    radii = list(radii) if hasattr(radii, "__len__") else [radii] * len(p)
    up = Vector((0, 0, 1))
    v, f, u = [], [], None
    for i, q in enumerate(p):
        d = (p[min(i + 1, len(p) - 1)] - p[max(i - 1, 0)]).normalized()
        if u is None:
            u = d.cross(up)
            u = Vector((1, 0, 0)) if u.length < .1 else u.normalized()
        u = (u - d * u.dot(d)).normalized()
        w = d.cross(u)
        for k in range(n):
            a = 2 * math.pi * k / n
            v.append(q + (u * math.cos(a) + w * math.sin(a)) * radii[i])
    for i in range(len(p) - 1):
        for k in range(n):
            f.append((i * n + k, i * n + (k + 1) % n, (i + 1) * n + (k + 1) % n, (i + 1) * n + k))
    f += [tuple(reversed(range(n))), tuple(range((len(p) - 1) * n, len(p) * n))]
    return mesh("tube", v, f, mat, smooth)


def smooth_line(points, steps=6):
    """More points on a bent line."""
    p = [Vector(q) for q in points]
    p = [p[0] * 2 - p[1], *p, p[-1] * 2 - p[-2]]
    out = []
    for i in range(1, len(p) - 2):
        for k in range(steps):
            t = k / steps
            a, b, c, d = p[i - 1:i + 3]
            out.append((b * 2 + (c - a) * t + (a * 2 - b * 5 + c * 4 - d) * t * t + (b * 3 - a - c * 3 + d) * t ** 3) * .5)
    return out + [p[-2]]


def swell(points, radii, mat, steps=5, n=10):
    """`tube` along a rounded line; the radii are spread over it."""
    q = smooth_line(points, steps)
    k = len(radii) - 1
    r = []
    for i in range(len(q)):
        t = i / (len(q) - 1) * k
        j = min(int(t), k - 1)
        r.append(radii[j] + (radii[j + 1] - radii[j]) * (t - j))
    return tube(q, r, mat, n)


def egg(at, size, mat, turn=0.0, rough=.12, seed=1, tilt=0.0):
    """A smooth lump."""
    if not stage.BALL:
        stone((0, 0, -500), 1, M["rock"])
    v = [p * (1 + rough * noise.noise(p * 1.7 + Vector((seed * 3.3, 0, 0)))) for p in stage.BALL["v"]]
    o = mesh("egg", v, stage.BALL["f"], mat, True)
    size = size if hasattr(size, "__len__") else (size,) * 3
    o.location, o.scale, o.rotation_euler = at, size, (0, tilt, turn)
    return o


def ahead(at, turn=205):
    """Own directions of a thing that looks along `turn` degrees: P(forward, to its left, up)."""
    a = math.radians(turn)
    d, s = Vector((math.cos(a), math.sin(a), 0)), Vector((-math.sin(a), math.cos(a), 0))
    o = Vector(at)
    return lambda f=0, l=0, u=0: o + d * f + s * l + Vector((0, 0, u))


def steps(sizes, mat, at=(0, 0), z=0.0, turn=0.0):
    """Square slabs on each other: (width, depth, height); returns the height."""
    for w, d, h in sizes:
        box((at[0], at[1], z), (w, d, h), mat, turn, wear=.4)
        z += h
    return z


def rounds(sizes, mat, at=(0, 0), z=0.0, n=28):
    """Round slabs on each other: (radius, height)."""
    for r, h in sizes:
        lathe((*at, z), [(r - .4, 0), (r, .4), (r, h - .5), (r - .6, h), (.1, h)], mat, n, .25)
        z += h
    return z


def column(at, r, high, mat, flutes=11, taper=.86):
    """A fluted shaft with foot and capital; `high` counts all."""
    x, y, z = at
    box((x, y, z), (r * 2.9, r * 2.9, 2), mat, wear=.3)
    lathe((x, y, z + 2), [(r * 1.35, 0), (r * 1.4, .9), (r * 1.05, 2)], mat, 20, 0)
    lathe((x, y, z), [(r * .88, 2), (r * .8, high - 5)], M["dark"], 20, 0)
    for i in range(flutes):
        a = 2 * math.pi * (i + .3) / flutes
        c, s = math.cos(a) * r * .84, math.sin(a) * r * .84
        stick((x + c, y + s, z + 3.4), (x + c * taper, y + s * taper, z + high - 5), r * .25, mat, r * .23, .03, 7)
    lathe((x, y, z + high - 5.4), [(r * .9, 0), (r * 1.1, .8), (r * .95, 1.4), (r * 1.4, 3)], mat, 20, 0)
    box((x, y, z + high - 2.4), (r * 2.9, r * 2.9, 2.4), mat, wear=.3)


def shrub(at, size, mats, count=120, leaf_=2.0, core=None):
    """A clipped bush or a tree top: leaves all over an egg."""
    size = size if hasattr(size, "__len__") else (size,) * 3
    core = core or material("shade", [(4, 20, 2), (12, 40, 6)], (1, 1, 1), bump=0)
    egg(at, [v * .84 for v in size], core)
    r = random.Random(int(sum(size) * 7 + at[0] * 3 + at[2]))
    for i in range(count):
        z = 1 - 2 * (i + .5) / count
        a = i * 2.39996
        q = math.sqrt(1 - z * z)
        n = Vector((q * math.cos(a), q * math.sin(a), z))
        if n.dot(Vector((.6, .6, -.5))) > .62:
            continue
        k = .9 + .16 * r.random()
        leaf(Vector(at) + Vector((n.x * size[0] * k, n.y * size[1] * k, n.z * size[2] * k)), n + Vector((-.2 + .5 * (r.random() - .5), .5 * (r.random() - .5), .5)), leaf_, mats[int(r.random() * len(mats))])


def leafage():
    return [flat(f"leafage{i}", *c, detail=3, bump=.3) for i, c in enumerate((
        ((10, 50, 6), (34, 116, 20), (92, 184, 50)), ((6, 36, 6), (22, 86, 16), (66, 144, 36)), ((36, 66, 8), (84, 134, 26), (150, 200, 66))))]


def blossom(at, r, petals, heart=None, n=5, look=(-.5, -.35, .8)):
    """An open flower."""
    p, d = Vector(at), Vector(look).normalized()
    u = d.cross(Vector((0, 0, 1))).normalized()
    v = d.cross(u)
    t = rnd.random() * 6
    for i in range(n):
        a = t + 2 * math.pi * i / n
        e = u * math.cos(a) + v * math.sin(a)
        s = d.cross(e)
        q = [p, p + e * r * .6 + s * r * .42 + d * r * .2, p + e * r * 1.1 + d * r * .34, p + e * r * .6 - s * r * .42 + d * r * .2]
        mesh("petal", q, [(0, 1, 2, 3)], petals)
    if heart:
        egg(p + d * r * .16, r * .32, heart)


def flowers(where, count, r, mats, heart, stalk=0.0, green_=None):
    for i in range(count):
        p = Vector(where(i))
        if stalk:
            stick(p - Vector((0, 0, stalk)), p, .4, green_, n=5)
        blossom(p, r * (.8 + .4 * rnd.random()), mats[i % len(mats)], heart, look=(-.5 + .5 * rnd.random(), -.4 + .5 * rnd.random(), .9))


def frond(at, direction, long, mat, droop=1.0, wide=4.0, n=9):
    """A palm leaf: a bent rib with narrow leaves on both sides."""
    o, d = Vector(at), Vector(direction).normalized()
    s = Vector((-d.y, d.x, 0)).normalized()
    P = lambda t: o + d * long * t + Vector((0, 0, long * (.42 * t - .95 * droop * t * t)))
    tube([P(i / 7) for i in range(8)], [.7 - .07 * i for i in range(8)], mat, 5)
    for i in range(n):
        t = .12 + .86 * i / n
        w = wide * math.sin(math.pi * (.16 + .8 * t)) ** .7
        a, b = P(t), P(min(1, t + .1))
        for m in (-1, 1):
            tip = P(min(1.08, t + .16)) + s * m * w - Vector((0, 0, w * .55))
            mesh("leaf", [a, b, tip], [(0, 1, 2)], mat)


def flame(at, size=1.0):
    """Fire in three colours."""
    hot = [material(f"fire{i}", [c, d], (.4, .4, .4), bump=0, emit=e) for i, (c, d, e) in enumerate((((190, 30, 0), (240, 80, 0), .9), ((250, 130, 0), (255, 180, 20), 1.0), ((255, 230, 90), (255, 250, 180), 1.0)))]
    x, y, z = at
    for i in range(9):
        a = i * 2.4
        q = 2.6 * size * math.sqrt(i / 9)
        h = size * (13 - 1.1 * i + 2 * math.sin(i * 1.7))
        b = Vector((x + q * math.cos(a), y + q * math.sin(a), z))
        tube([b, b + Vector((.5 * size, 0, h * .3)), b + Vector((-.4 * size, .3 * size, h * .65)), b + Vector((.6 * size, 0, h))], [1.6 * size, 2.0 * size, 1.1 * size, .1], hot[0 if i > 5 else 1], 7)
    for i in range(4):
        a = i * 1.6 + 3.6
        b = Vector((x + 2.0 * size * math.cos(a) - 1.4 * size, y + 2.0 * size * math.sin(a) - 1.2 * size, z + .5))
        tube([b, b + Vector((0, 0, 3 * size)), b + Vector((.3 * size, 0, 7 * size))], [1.2 * size, 1.2 * size, .1], hot[2], 6)


def cloth(corners, mats, stripes, sag=3.0, folds=0.0, along=True):
    """A striped cloth between four corners that hangs through; stripes run from the first edge to the opposite one."""
    a, b, c, d = (Vector(p) for p in corners)
    n = (b - a).cross(d - a).normalized()
    g = 14
    P = lambda s, t: (a * (1 - s) + b * s) * (1 - t) + (d * (1 - s) + c * s) * t + Vector((0, 0, -sag * 16 * s * (1 - s) * t * (1 - t))) + n * folds * math.sin(s * stripes * 3.1)
    for k in range(stripes):
        s0, s1 = k / stripes, (k + 1) / stripes
        v = [P(s0 + (s1 - s0) * i / 3, j / g) for j in range(g + 1) for i in range(4)]
        mesh("cloth", v, [(j * 4 + i, j * 4 + i + 1, (j + 1) * 4 + i + 1, (j + 1) * 4 + i) for j in range(g) for i in range(3)], mats[k % len(mats)], True)


def rock_ring(r, size, mat, count=16, at=(0, 0), z=0.0, flat_=.7):
    for i in range(count):
        a = 2 * math.pi * (i + .3 * rnd.random()) / count
        stone((at[0] + r * math.cos(a), at[1] + r * math.sin(a), z + size * flat_ * .5), (size * (.8 + .4 * rnd.random()), size * .9, size * flat_), mat)


def ground(r, mat, at=(0, 0), z=0.6, bump=.5):
    lathe((*at, 0), [(r, 0), (r - .6, z), (r * .5, z + .3), (.1, z + .4)], mat, 28, bump)


def robed(at, high, mat, turn=205, arm=True, hold=None):
    """A figure of stone in a long gown on `at`: one arm raised, the other at the folds."""
    P = ahead(at, turn)
    k = high / 40
    x, y, z = at
    s = math.radians(turn)
    # the gown: folds all round
    prof = fine([(6.2, 0), (5.6, 6), (4.6, 15), (4.4, 21), (5.2, 27), (4.4, 31), (1.8, 33)], 3)
    n, v = 44, []
    for r, h in prof:
        for i in range(n):
            a = 2 * math.pi * i / n
            q = r * (1 + .10 * math.sin(a * 9 + h * .12) * (1 if h < 24 else .4)) * (1 - .22 * abs(math.cos(a - s)))
            v.append((x + k * q * math.cos(a), y + k * q * math.sin(a), z + k * h))
    m = len(prof) - 1
    mesh("robe", v, [(j * n + i, j * n + (i + 1) % n, (j + 1) * n + (i + 1) % n, (j + 1) * n + i) for j in range(m) for i in range(n)], mat, True)
    # a sash across the breast
    tube([P(3.2 * k, -5 * k, 29 * k), P(5 * k, -1 * k, 25 * k), P(5 * k, 3 * k, 20 * k), P(2.4 * k, 5.4 * k, 17 * k)], [1.0 * k, 1.5 * k, 1.5 * k, 1.0 * k], mat, 7)
    egg(P(.4 * k, 0, 36.4 * k), (2.5 * k, 2.4 * k, 3.2 * k), mat)
    egg(P(-.5 * k, 0, 37.8 * k), (2.7 * k, 2.8 * k, 2.5 * k), mat, seed=5, rough=.4)
    egg(P(2.7 * k, 0, 36 * k), (.7 * k, .7 * k, .9 * k), mat)
    tube([P(0, 5 * k, 30 * k), P(1.4 * k, 7.2 * k, 24 * k), P(4.6 * k, 5 * k, 20.5 * k)], [1.7 * k, 1.5 * k, 1.1 * k], mat, 8)
    if arm:
        hand = P(5.4 * k, -9 * k, 39 * k)
        tube([P(0, -4.8 * k, 30 * k), P(1.6 * k, -8.4 * k, 32 * k), hand], [1.8 * k, 1.5 * k, 1.0 * k], mat, 8)
        if hold:
            hold(hand)
    return P


# ---- while it is built ------------------------------------------------------------------------------------------------

def half_built(share=.42):
    """Cuts everything above a part of its height off and puts a scaffold round what is there."""
    import bmesh
    deps = bpy.context.evaluated_depsgraph_get()
    boxes = []
    for o in list(bpy.context.scene.objects):
        if o.type == "MESH":
            c = [o.matrix_world @ v.co for v in o.data.vertices]
            if c and max(p.z for p in c) > -100:
                boxes.append((o, min(p.x for p in c), max(p.x for p in c), min(p.y for p in c), max(p.y for p in c), min(p.z for p in c), max(p.z for p in c)))
    top = max(b[6] for b in boxes)
    filling = material("filling", [(74, 60, 44), (128, 108, 82), (182, 160, 128)], (.5, .5, .5), detail=6, bump=.8)
    cut = max(7.0, top * share)
    for o, *_, low, high in boxes:
        if low > cut:
            bpy.data.objects.remove(o)
        elif high > cut:
            for mod in list(o.modifiers):
                o.modifiers.remove(mod)
            bm = bmesh.new()
            bm.from_mesh(o.data)
            bm.transform(o.matrix_world)
            r = bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=(0, 0, cut), plane_no=(.1, -.06, 1), clear_outer=True)
            rim_ = [e for e in r["geom_cut"] if isinstance(e, bmesh.types.BMEdge)]
            closed = bmesh.ops.holes_fill(bm, edges=rim_, sides=0)["faces"] if rim_ else True
            edge_ = [v.co.copy() for v in {v for e in rim_ for v in e.verts}]
            bm.to_mesh(o.data)
            bm.free()
            o.matrix_world = Matrix.Identity(4)
            # no black hollows: a wall that is not finished shows its filling, a column its core
            if o.data.materials and o.data.materials[0] == M["dark"]:
                o.data.materials[0] = filling
            if not closed and len(edge_) > 5:
                hull = [edge_[i] for i in geometry.convex_hull_2d([p.xy for p in edge_])]
                if 2 < max((p - q).length for p in hull for q in hull) < 22 and min(np.ptp([p.x for p in hull]), np.ptp([p.y for p in hull])) > 1.5:
                    mesh("lid", [p - Vector((0, 0, .15)) for p in hull], [tuple(range(len(hull)))], o.data.materials[0])
    near_ = [b for b in boxes if b[5] < cut]
    x0, x1, y0, y1 = (f(b[i] for b in near_) for i, f in ((1, min), (2, max), (3, min), (4, max)))
    x0, x1, y0, y1 = max(x0, -26) - 3, min(x1, 26) + 3, max(y0, -26) - 3, min(y1, 26) + 3
    high = cut + min(14, top * .22)
    for x, y in ((x0, y0), (x1, y0), (x1, y1), (x0, y1)):
        stick((x, y, 0), (x, y, high + 4), 1.7, M["beam"], 1.4, cut=M["cut"])
    for a, b in (((x0, y0), (x1, y0)), ((x1, y0), (x1, y1)), ((x1, y1), (x0, y1)), ((x0, y1), (x0, y0))):
        stick((*a, high), (*b, high), 1.3, M["plank"], cut=M["cut"])
    stick((x0, y1, 2), (x0, y0, high - 2), 1.1, M["plank"], cut=M["cut"])
    for i in range(3):
        board((x0 + (x1 - x0) * (.2 + .22 * i), y1 + 2, high + 1.4), Vector((0, y0 - y1 - 4, 0)), Vector((5, 0, 0)), 1.3, M["plank"])
    for i in range(3):
        a = .5 + rnd.random() * .5
        d = Vector((math.cos(a), -math.sin(a), 0)) * 17
        board((x0 - 6 + i * 3, y0 - 5 - i * 3, .5 + i % 2), d, Vector((d.y, -d.x, 0)).normalized() * 3.6, 1.2, M["plank"])
