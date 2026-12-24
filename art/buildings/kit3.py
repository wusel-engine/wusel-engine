# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""What the peoples of The Settlers III build with: walls of blocks, boulders, leaning props, roofs of
tiles, reeds, poles and straw. For Blender, on top of `stage.py`; the same axes and lengths."""
import math
import os
import sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import stage
from stage import *
from mathutils import Matrix

SIZE, CORNER = (190, 170), (92, 136)
TRAVEL = (.617, -.223, -1.0)
M = {}
STATE = dict(frame=False)


def mesh(name, *what, **more):
    """As in `stage.py`; a building that is still a frame has nothing dark inside."""
    if STATE["frame"] and name in ("inside", "under", "wall", "skins", "tooth"):
        return None
    return stage.mesh(name, *what, **more)


def few(share):
    """For a frame: whether this piece is there already."""
    return not STATE["frame"] or rnd.random() < share


def skeleton(x0, y0, x1, y1, levels, w, mat, inset=0.0, brace=True):
    """Posts and beams of a tower, to be seen while it is built."""
    if not STATE["frame"]:
        return
    c = ((x0, y0), (x1, y0), (x1, y1), (x0, y1))
    top = levels[-1]
    at = lambda k, z: Vector((c[k][0] + (inset if c[k][0] == x0 else -inset) * z / top, c[k][1] + (inset if c[k][1] == y0 else -inset) * z / top, z))
    for k in range(4):
        beam(at(k, 0), at(k, top), w, mat)
        for z in levels:
            beam(at(k, z), at((k + 1) % 4, z), w * .8, mat)
    if brace:
        beam(at(0, 2), at(1, levels[0]), w * .7, mat)
        beam(at(3, 2), at(0, levels[0]), w * .7, mat)


def planks(at, mat, count=4, long=24, turn=.4):
    """What lies about while something is built."""
    if not STATE["frame"]:
        return
    for i in range(count):
        a = turn + (rnd.random() - .5) * .9
        d = Vector((math.cos(a), math.sin(a), 0)) * long * (.7 + .4 * rnd.random())
        p = Vector(at) + Vector((i * 2.2 * -math.sin(turn), i * 2.2 * math.cos(turn), 1 + 1.3 * (i % 3)))
        board(p, d, Vector((-d.y, d.x, 0)).normalized() * 4, 1.4, mat)


def paints():
    """The materials all peoples share; after `reset()`."""
    M.clear()
    add = lambda name, colors, scale, **more: M.__setitem__(name, material(name, colors, scale, **more))
    add("dark", [(8, 5, 3), (16, 10, 6)], (1, 1, 1), bump=0)
    add("rock", [(34, 34, 24), (84, 84, 66), (134, 134, 110), (206, 206, 178)], (5, 5, 5), detail=8, bump=.12, contrast=(.27, .73))
    add("block", [(112, 104, 88), (168, 160, 140), (212, 206, 186)], (.6, .6, .6), detail=5, bump=.35, contrast=(.2, .8))
    add("edge", [(156, 150, 134), (232, 228, 214)], (.5, .5, .5), detail=5, bump=.5)
    add("plank", [(92, 40, 4), (184, 98, 16), (240, 158, 40)], (.7, .7, .06), detail=5, bump=.7)
    add("beam", [(74, 32, 4), (150, 76, 14), (212, 124, 34)], (.6, .6, .06), detail=5, bump=.7)
    add("brown", [(48, 22, 4), (104, 54, 12), (156, 88, 24)], (.6, .6, .06), detail=5, bump=.7)
    add("red", [(56, 10, 0), (112, 26, 4), (164, 50, 14)], (.6, .6, .06), detail=5, bump=.7)
    add("cut", [(120, 72, 28), (204, 142, 70)], (.6, .6, .6), bump=.2)
    add("rope", [(160, 126, 70), (236, 208, 140)], (.5, .5, .5))
    add("iron", [(70, 78, 96), (150, 162, 184), (214, 222, 236)], (.4, .4, .4), rough=.45, metal=.4)
    add("bone", [(140, 108, 66), (206, 180, 134), (240, 222, 186)], (.3, .3, .3), bump=.3)
    add("earth", [(60, 40, 22), (112, 80, 46), (150, 112, 70)], (.5, .5, .5), detail=6, bump=1)
    return M


def box(at, size, mat, turn=0.0, tilt=0.0, wear=.5):
    """A block that stands on `at` (middle of its foot)."""
    x, y, z = (s / 2 for s in size)
    j = lambda: (rnd.random() - .5) * wear
    v = [(a * x + j(), b * y + j(), c * z + j()) for c in (-1, 1) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    o = mesh("block", v, [(3, 2, 1, 0), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)], mat)
    o.location, o.rotation_euler = Vector(at) + Vector((0, 0, z)), (tilt, 0, turn)
    b = o.modifiers.new("b", "BEVEL")
    b.width, b.segments = min(size) * .09 + .15, 2
    return o


def boulder(at, size, mat=None, seed=None):
    """A broken rock with edges; `size` half its lengths."""
    if STATE["frame"]:
        return None
    if not stage.BALL:
        stone((0, 0, -500), 1, M["rock"])
    s = rnd.random() * 99 if seed is None else seed
    cuts = []
    r = random.Random(s)
    for _ in range(11):
        n = Vector((r.gauss(0, 1), r.gauss(0, 1), r.gauss(0, 1) * .8 + .2)).normalized()
        cuts.append((n, .46 + .34 * r.random()))
    out = []
    for p in stage.BALL["v"]:
        q = p * 1.0
        for n, d in cuts:
            over = q.dot(n) - d
            if over > 0:
                q = q - n * over * .94
        out.append(q * (1.18 + .16 * noise.noise(p * 2.6 + Vector((s, 0, 0)))))
    o = mesh("boulder", out, stage.BALL["f"], mat or M["rock"])
    size = size if hasattr(size, "__len__") else (size, size, size)
    o.scale, o.location, o.rotation_euler = size, at, (0, 0, r.random() * 6)
    return o


def pane(p0, p1, p2, p3):
    """A place on a wall: s along its foot from p0 to p1, t upwards; p2 above p1."""
    p0, p1, p2, p3 = (Vector(p) for p in (p0, p1, p2, p3))
    return lambda s, t: (p0 * (1 - s) + p1 * s) * (1 - t) + (p3 * (1 - s) + p2 * s) * t


def blocks(corners, mat, high=5.0, long=9.0, thick=1.6, skip=None, gap=.05, even=.5, shift=True, wrap=1.0):
    """Courses of blocks on a wall that may lean. `skip(along, up)` in pixels leaves holes. They reach round
    the corners by `wrap`."""
    corners = [Vector(p) for p in corners]
    d = (corners[1] - corners[0]).normalized() * wrap
    corners = [corners[0] - d, corners[1] + d, corners[2] + d, corners[3] - d]
    at = pane(*corners)
    c = [Vector(p) for p in corners]
    L, H = (c[1] - c[0]).length, ((c[3] - c[0]).length + (c[2] - c[1]).length) / 2
    rows = max(1, round(H / high))
    for row in range(rows):
        t0, t1 = row / rows, (row + 1) / rows
        p = -long * (.5 * (row % 2) if shift else 0) - (long * .3 * rnd.random() if even < 1 else 0)
        while p < L - .2:
            w = long * (1 - (1 - even) * rnd.random())
            a, b = max(p, 0), min(p + w, L)
            p += w
            if b - a < 1 or skip and skip((a + b) / 2, (t0 + t1) / 2 * H):
                continue
            if STATE["frame"] and row > rows * (.18 + .5 * noise.noise((a * .09, corners[0][0] * .3 + corners[0][1], 4))):
                continue
            a, b = a / L, b / L
            o, u, v = at(a, t0), at(b, t0) - at(a, t0), at(a, t1) - at(a, t0)
            g = gap * v.length
            m = u.normalized() * g * .8
            board(o + m, u - 2 * m, v, thick * (.75 + .5 * rnd.random()), mat[int(rnd.random() * len(mat))] if isinstance(mat, list) else mat, gap)


def back(corners, mat=None, deep=.8):
    """The dark behind the joints of a wall."""
    if STATE["frame"]:
        return None
    c = [Vector(p) for p in corners]
    n = (c[1] - c[0]).cross(c[3] - c[0]).normalized()
    return mesh("inside", [p - n * deep for p in c], [(0, 1, 2, 3)], mat or M["dark"])


def boards(corners, count, mat, thick=1.0, upright=True, skip=None, gap=.04, ragged=0.0):
    """Planks side by side on a wall or roof."""
    at = pane(*corners)
    for i in range(count):
        if skip and skip(i) or not few(.2):
            continue
        a, b = i / count, (i + 1) / count
        e = ragged * (rnd.random() - .5)
        if upright:
            o, u, v = at(b, 0), at(b, 1 + e) - at(b, 0), at(a, 0) - at(b, 0)
        else:
            o, u, v = at(0, a), at(1 + e, a) - at(0, a), at(0, b) - at(0, a)
        n = u.cross(v)
        want = (at(1, 0) - at(0, 0)).cross(at(0, 1) - at(0, 0))
        if n.dot(want) < 0:
            o, v = o + v, -v
        board(o, u, v, thick * (.7 + .6 * rnd.random()), mat[int(rnd.random() * len(mat))] if isinstance(mat, list) else mat, gap)


def beam(a, b, w, mat, h=None, turn=0.0):
    """A squared timber from a to b."""
    a, b = Vector(a), Vector(b)
    d = (b - a).normalized()
    side = d.cross(Vector((0, 0, 1)))
    side = Vector((math.cos(turn), math.sin(turn), 0)) if side.length < .1 else side.normalized()
    up = side.cross(d)
    h = h or w
    return board(a - side * w / 2 - up * h / 2, b - a, side * w, h, mat)


def upright(a, b, w, mat):
    """A post with its middle on the line from a to b: `beam` stands one a breadth behind that line, inside a wall to the right."""
    back_ = Vector((0, w, 0))
    beam(Vector(a) - back_, Vector(b) - back_, w, mat)


def posts(points, z0, z1, w, mat):
    for x, y in points:
        upright((x, y, z0), (x, y, z1), w, mat)


def reeds(a, along, down, count, mats, thick=1.0, over=.07, droop=1.0):
    """A roof of reeds that lie in a zigzag, dark between them. `down`: the slope."""
    a, u, v = Vector(a), Vector(along), Vector(down)
    n = u.cross(v).normalized()
    n = -n if n.z < 0 else n
    c = [a + u * s + v * t - n * 1.0 for s, t in ((.03, .03), (.97, .03), (.97, .95), (.03, .95))]
    mesh("under", c, [(0, 1, 2, 3)], M["dark"])
    if STATE["frame"]:
        for t in (.1, .55, .95):
            stick(a + v * t - n * .8, a + u + v * t - n * .8, 1.1, M["red"])
    for i in range(2 * count):
        if not few(.4):
            continue
        j = lambda k: (rnd.random() - .5) * k / count
        top, foot = i // 2 + i % 2, i // 2 + 1 - i % 2
        s, t = top / count + j(.5), foot / count + j(.5)
        if i % 5 == 2:
            t += .6 / count
        s, t = max(-.03, min(1.03, s)), max(-.03, min(1.03, t))
        lift = n * (.4 + .9 * (i % 2))
        p = a + u * s - v * over * rnd.random() + lift
        q = a + u * t + v * (1 + over * (rnd.random() * 1.8 - .4)) + lift - Vector((0, 0, droop))
        stick(p, q, thick * (.8 + .4 * rnd.random()), mats[int(rnd.random() * len(mats))], wobble=.05, n=7)


def tiled(a, along, down, seed, rows, columns, mat, tall=1.3, fine=(330, 150), round_=.8, bend=None, shift=.5, vary=.4, joint=6, depth=1):
    """A slope of clay tiles; each one has its own colour and lies a little askew."""
    pick = lambda i, j, k: noise.cell((i * 1.7 + seed, j * 2.3 + k * 9.1, seed * .37))

    def tile(s, t):
        v = t * rows + .22 * noise.noise((s * 5, seed, t * 3))
        row = math.floor(v)
        u = s * columns + (row % 2) * shift + .12 * noise.noise((s * 7, t * 7, seed))
        return row, math.floor(u), v - row, u - math.floor(u)

    def lift(s, t):
        row, column, v, u = tile(s, t)
        return .4 + depth * (tall * v + round_ * math.sin(math.pi * u) + .8 * pick(row, column, 1)) - 5 * max(0, abs(s - .5) * 2 - .96) + (bend(s, t) if bend else 0)

    def tone(s, t):
        row, column, v, u = tile(s, t)
        edge = min(1, min(u, 1 - u) * joint, v * 3.4 + .1)
        patch = .45 + 1.2 * noise.noise((s * 4, t * 3, seed + 3))
        return max(0.0, min(1.0, (.44 - vary / 2 + vary * pick(row, column, 2) + .34 * patch) * (.22 + .78 * edge)))
    o = sheet(a, along, down, fine[0], fine[1], lift, mat, tone=tone, smooth=False)
    if STATE["frame"]:
        import bmesh
        there = lambda row, column: noise.cell((column * 1.3 + seed, 4.4, row // 3 * 1.7)) < .42
        bm = bmesh.new()
        bm.from_mesh(o.data)
        bm.faces.ensure_lookup_table()
        gone = [f for f in bm.faces if not there(*tile((f.index % fine[0] + .5) / fine[0], (f.index // fine[0] + .5) / fine[1])[:2])]
        bmesh.ops.delete(bm, geom=gone, context="FACES")
        bm.to_mesh(o.data)
        bm.free()
        a, u, v = Vector(a), Vector(along), Vector(down)
        for k in range(5):
            s = (k + .5) / 5
            beam(a + u * s - Vector((0, 0, 1.6)), a + u * s + v * .97 - Vector((0, 0, 1.6)), 2.4, M["beam"])
        for t in (.4, .8):
            beam(a + u * .04 + v * t - Vector((0, 0, 1)), a + u * .96 + v * t - Vector((0, 0, 1)), 1.6, M["beam"])
    return o


def curve(points, r, mat, n=8, wobble=.05, r1=None):
    """A bent pole through the points."""
    p = [Vector(q) for q in points]
    r1 = r if r1 is None else r1
    k = len(p) - 1
    for i in range(k):
        stick(p[i], p[i + 1] + (p[i + 1] - p[i]).normalized() * r * .3, r + (r1 - r) * i / k, mat, r + (r1 - r) * (i + 1) / k, wobble, n)


def poles(ridge0, ridge1, eave0, eave1, count, mats, under, r=.95, sag=2.4, over=2.5, steps=4, turnup=0.0):
    """A slope of round poles from the ridge down to the eaves, hanging through a little."""
    a, b, c, d = (Vector(p) for p in (ridge0, ridge1, eave0, eave1))
    n = (b - a + d - c).cross((c + d) / 2 - (a + b) / 2).normalized()
    n = -n if n.z < 0 else n

    def at(s, t):
        lift = -sag * 4 * t * (1 - t) + turnup * (2 * s - 1) ** 2 * t * t
        return (a * (1 - s) + b * s) * (1 - t) + (c * (1 - s) + d * s) * t + Vector((0, 0, lift))
    g = 6
    mesh("under", [at(i / g, j / g) - n * 1.1 for j in range(g + 1) for i in range(g + 1)],
         [(j * (g + 1) + i, j * (g + 1) + i + 1, (j + 1) * (g + 1) + i + 1, (j + 1) * (g + 1) + i) for j in range(g) for i in range(g)], under)
    if STATE["frame"]:
        for t in (.05, .5, .95):
            stick(at(0, t) - n, at(1, t) - n, 1.3, M["beam"])
    for i in range(count):
        if not few(.4):
            continue
        s = (i + .5) / count
        e = 1 + (rnd.random() * .8 + .3) * over / ((c + d) / 2 - (a + b) / 2).length
        curve([at(s, t * e / steps) + n * .4 for t in range(steps + 1)], r * (.85 + .3 * rnd.random()), mats[int(rnd.random() * len(mats))], 7)


def frieze(corners, count, colors, thick=.6):
    """A band of triangles that point up and down on a wall."""
    if STATE["frame"]:
        return
    at = pane(*corners)
    n = (at(1, 0) - at(0, 0)).cross(at(0, 1) - at(0, 0)).normalized()
    for i in range(count):
        a, m, b = i / count, (i + .5) / count, (i + 1) / count
        for q, c, k in (((at(a, 0), at(b, 0), at(m, 1)), colors[0], 1), ((at(m, 1), at(b, 0), at(b + .5 / count, 1)) if i < count - 1 else None, colors[1], .6)):
            if q:
                mesh("tooth", [p + n * thick * k for p in q], [(0, 1, 2)], c)


def pylon(W, D, H, inset, mats, trim, teeth, doors=(), rim=4.0, high=6.4, long=13, roof=True, band_=None, plain=False, pegs=0):
    """The leaning walls of an Egyptian house: a foot of rough stones, golden blocks, pale courses, a painted band,
    a rim with knobs and a grid of beams as its roof. `doors`: (wall, from, to, height) on wall 0 (left) or 1 (right).
    `band_`: colours of the painted tiles below the rim."""
    gold, pale, foot, orange = mats
    i_ = lambda z: inset * z / H
    corner = lambda z, out: ((i_(z) - out, i_(z) - out), (W - i_(z) + out, i_(z) - out), (W - i_(z) + out, D - i_(z) + out), (i_(z) - out, D - i_(z) + out))

    def ring(z, out, h, w, mat, long=0.0, gap=.25):
        if STATE["frame"] and z > 4:    # nothing to rest on yet
            return
        c = corner(z, out)
        for k in range(4):
            (x0, y0), (x1, y1) = c[k], c[(k + 1) % 4]
            L = max(abs(x1 - x0), abs(y1 - y0))
            n = max(1, round(L / long)) if long else 1
            for j in range(n):
                if not few(.45):
                    continue
                m = (j + .5) / n
                x, y = x0 + (x1 - x0) * m, y0 + (y1 - y0) * m
                along = L / n - gap
                size = (along, w, h) if k % 2 == 0 else (w, along, h)
                hole = [d for d in doors if d[0] == {3: 0, 0: 1}.get(k) and z < d[3] and d[1] - 1 < (D - y if k == 3 else x) < d[2] + 1]
                if not hole:
                    box((x, y, z), size, mat[j % len(mat)] if isinstance(mat, list) else mat, wear=.6 if mat is foot else .15)
    # the plinth: two steps of worn brown stone
    base = material("plinth", [(84, 56, 26), (150, 104, 54), (204, 154, 90)], (.5, .5, .5), detail=6, bump=.8)
    if not plain:
        for out, h in ((9.5, 2.4), (6, 5.2)):
            ring(0, out - 3, h, 7, base, 13, .1)
    top = H - 8
    for k, w in enumerate(shaft(0, 0, W, D, 0, H, inset)):
        back(w, orange)
        hole = [d for d in doors if d[0] == k]
        blocks(w, gold, high, long, 1.7, even=.55, gap=.06, skip=(lambda s, t: any(d[1] < s + i_(t) < d[2] and t < d[3] for d in hole)) if hole else None)
        for d in hole:
            p = lambda s, t: (i_(t) - .4, D - s, t) if k == 0 else (s, i_(t) - .4, t)
            mesh("inside", [p(d[1], 0), p(d[2], 0), p(d[2] - 1.5, d[3]), p(d[1] + 1.5, d[3])], [(0, 1, 2, 3)], M["dark"])
    if not plain:
        ring(H * .42, 2.3, 1.7, 1.6, pale)
    ring(top - 2.4, 2.8, 2.2, 2.4, pale)
    for k in range(4):
        a, b = corner(top, 1.2), corner(H, 1.2)
        j = (k + 1) % 4
        band = ((*a[k], top), (*a[j], top), (*b[j], H), (*b[k], H))
        back(band, trim if band_ else teeth[2], 0)
        if not band_:
            frieze(band, max(4, round((W - 2 * inset) / 5)), teeth)
    if pegs:
        ring(pegs, 3.4, 2.6, 5, trim, 9, 6.2)
    if band_:
        ring(top + 1, 1.9, 6.2, 1.6, list(band_), 4.4, 1.5)
    # stones that stick out at the corners
    for i in range(int((top - 8) / 6)):
        z = 5 + i * 6
        for x, y in corner(z, .4)[:2] + corner(z, .4)[3:]:
            if not STATE["frame"] or i < 2:
                box((x, y, z), (6.5, 6.5, 4.6) if i % 2 else (5.2, 5.2, 4.6), gold[i % 2], wear=.8)
    ring(H, 3.0, rim, 5.0, trim)
    ring(H + rim - .3, 2.8, 2.8, 3.8, trim, 7, 2.8)
    for x, y in corner(H, 2.8):
        if not STATE["frame"]:
            box((x, y, H + rim - 1), (5.4, 5.4, 5.4), trim, 0, 0, .2)
    (x0, y0), _, (x1, y1), _ = corner(H, -1)
    mesh("inside", [(x0, y0, H + .6), (x1, y0, H + .6), (x1, y1, H + .6), (x0, y1, H + .6)], [(0, 1, 2, 3)], foot)
    n = max(3, round((x1 - x0) / 6))
    for i in range(n if roof else 0):
        m = (i + .5) / n
        if few(.6):
            beam((x0, y0 + (y1 - y0) * m, H + 1.4), (x1, y0 + (y1 - y0) * m, H + 1.4), 1.9, orange)
        if few(.4):
            beam((x0 + (x1 - x0) * m, y0, H + 2.4), (x0 + (x1 - x0) * m, y1, H + 2.4), 1.9, orange)


def egypt(bump=.6, spread=.22, bright=False):
    """gold, pale, foot, orange; trim; the three colours of the band."""
    gold = [material(f"gold{i}", c, (.4, .4, .4), detail=6, bump=bump, contrast=(spread, 1 - spread)) for i, c in enumerate((
        [(164, 88, 6), (234, 150, 22), (255, 204, 70)] if bright else [(150, 78, 4), (214, 132, 16), (250, 186, 56)],
        [(150, 76, 4), (220, 130, 16), (252, 186, 54)] if bright else [(128, 62, 4), (196, 112, 14), (238, 164, 44)]))]
    pale = material("pale", [(130, 104, 76), (198, 170, 134), (240, 222, 190)], (.5, .5, .5), detail=5, bump=.4)
    foot = material("foot", [(84, 60, 38), (140, 108, 74), (190, 156, 116)], (.45, .45, .45), detail=6, bump=.7)
    if bright:
        material("plinth", [(96, 62, 22), (146, 100, 44), (190, 140, 74)], (.4, .4, .4), detail=4, bump=.3, contrast=(.1, .9))
    orange = material("orange", [(110, 44, 4), (180, 86, 18), (232, 130, 40)], (.6, .6, .1), detail=5, bump=.6)
    trim = material("trim", [(170, 96, 4), (234, 158, 20), (255, 208, 70)], (.5, .5, .5), detail=5, bump=.4)
    flat = lambda name, a, b: material(name, [a, b], (.8, .8, .8), bump=.1)
    return (gold, pale, foot, orange), trim, (flat("cream", (214, 190, 140), (250, 236, 200)), flat("crimson", (150, 14, 4), (216, 34, 10)), flat("night", (30, 26, 40), (56, 48, 60)))


def leaning(at, mats, long=20, high=24, w=4.2, apart=14, side=0):
    """Two golden boards that lean at a door; `side` 0: door at the left, 1: at the right."""
    x, y = at
    for m in (0, apart):
        a, b = ((x - long, y + m, 0), (x + 1, y + m, high)) if side == 0 else ((x + m, y - long, 0), (x + m, y + 1, high))
        beam(a, b, w, mats, 3)


def tiled_pavilion(middle, half, z0, z1, flat, rows, pitch, mat, hip, trim=None, sag=4.0, turnup=5.0, seed=1, horns=True):
    """As `pavilion`, of tiles; ends of rafters in `trim` below the eaves; the hips end in horns."""
    m = Vector(middle)
    rise = lambda t, s=0: z1 + (z0 - z1) * t - sag * 4 * t * (1 - t) + turnup * abs(s) ** 4 * t * t
    pick = lambda i, j, k: noise.cell((i * 1.7 + seed, j * 2.3 + k * 9.1, seed * .37))
    nu, nv = int(half * 2 * 3.4), 100
    for k in range(4):
        w = k * math.pi / 2
        e, f = Vector((math.cos(w), math.sin(w), 0)), Vector((-math.sin(w), math.cos(w), 0))

        def tile(u, t):
            v = t * rows + .15 * noise.noise((u * .2, seed + k, t * 3))
            row = math.floor(v)
            c = u / pitch
            return row, math.floor(c), v - row, c - math.floor(c)
        verts, tones, there = [], [], []
        for j in range(nv + 1):
            t = j / nv
            wide = flat + (half - flat) * t
            for i in range(nu + 1):
                s = i / nu * 2 - 1
                row, column, v, c = tile(s * wide, t)
                lift = 1.4 * v + .9 * math.sin(math.pi * c) + .7 * pick(row, column + k * 31, 1)
                verts.append(m + e * wide + f * s * wide + Vector((0, 0, rise(t, s) + lift)))
                edge = min(1, min(c, 1 - c) * 3, v * 3 + .1)
                tones.append(max(0, min(1, (.38 + .24 * pick(row, column + k * 31, 2) + .3 * (.45 + noise.noise((s * 3, t * 3, seed + k)))) * (.2 + .8 * edge))))
                there.append(noise.cell((column * 1.3 + k, 4.4, row // 2 * 1.7)) < .4)
        faces = [(q, q + 1, q + nu + 2, q + nu + 1) for j in range(nv) for i in range(nu) for q in (j * (nu + 1) + i,) if not STATE["frame"] or there[q]]
        o = stage.mesh("tiles", verts, faces, mat)
        c = o.data.color_attributes.new("tone", "FLOAT_COLOR", "POINT")
        for i, q in enumerate(tones):
            c.data[i].color = (q, q, q, 1)
        P = lambda s, t, up=0: m + e * (flat + (half - flat) * t) + f * s * (flat + (half - flat) * t) + Vector((0, 0, rise(t, s) + up))
        g = 8
        mesh("under", [P(i / g * 2 - 1, j / g, -1) for j in range(g + 1) for i in range(g + 1)], [(j * (g + 1) + i, (j + 1) * (g + 1) + i, (j + 1) * (g + 1) + i + 1, j * (g + 1) + i + 1) for j in range(g) for i in range(g)], M["dark"])
        curve([P(s / 4 - 1, 1, -1) for s in range(9)], 1.1, trim or hip)
        for i in range(int(half / 2.4)):
            s = (i + .5) / int(half / 2.4) * 2 - 1
            p = P(s, .97, -2.6)
            beam(p - e * 3, p + e * 2.2, 2.0, trim or hip)
        d = e + f
        q = [m + d * (flat + (half - flat) * t) + Vector((0, 0, rise(min(t, 1), 1) + 1.6 + (3.5 if t > 1 else 0))) for t in ((0, .25, .5, .75, 1, 1.13) if horns else (0, .25, .5, .75, 1))]
        curve(q, 2.1, hip, r1=1.7)


def scales(at, z, r, high, rows, columns, mat, rib, count, bulge=3.0, turn=.2, w=1.6, edge_=None, foot=1.0, seed=1):
    """A round pointed roof of small shingles in rings, with thick ribs over it."""
    x, y = at
    pick = lambda i, j, k: noise.cell((i * 1.7 + seed, j * 2.3 + k * 9.1, seed * .37))
    Z = lambda t: z + high * (1 - t) + bulge * 4 * t * (1 - t)
    nu, nv = 330, 90
    verts, tones, there = [], [], []
    for j in range(nv + 1):
        t = .04 + .96 * j / nv
        for i in range(nu):
            s = i / nu
            v = t * rows
            row = math.floor(v)
            n = max(6, round(columns * (row + .7) / rows))
            c = s * n + (row % 2) * .5
            column, c, v = math.floor(c) % n, c - math.floor(c), v - row
            q = r * t + .3
            a = 2 * math.pi * s
            verts.append((x + q * math.cos(a), y + q * math.sin(a), Z(t) + 1.3 * v + .6 * math.sin(math.pi * c) + .6 * pick(row, column, 1)))
            e = min(1, min(c, 1 - c) * 5, v * 3 + .1)
            tones.append(max(0, min(1, (.3 + .3 * pick(row, column, 2) + .3 * (.45 + noise.noise((math.cos(a) * 2, math.sin(a) * 2, t * 3 + seed)))) * (.2 + .8 * e))))
            there.append(noise.cell((column * .4, 4.4, row // 2 * 1.7)) < .4)
    faces = [(j * nu + (i + 1) % nu, j * nu + i, (j + 1) * nu + i, (j + 1) * nu + (i + 1) % nu) for j in range(nv) for i in range(nu) if not STATE["frame"] or there[j * nu + i]]
    o = stage.mesh("scales", verts, faces, mat)
    c = o.data.color_attributes.new("tone", "FLOAT_COLOR", "POINT")
    for i, q in enumerate(tones):
        c.data[i].color = (q, q, q, 1)
    P = lambda a, t, k=0: Vector((x + (r * t + k) * math.cos(a), y + (r * t + k) * math.sin(a), Z(t) + k + 1))
    for i in range(count):
        a = 2 * math.pi * i / count + turn
        curve([P(a, t, .8) for t in (.05, .3, .6, .85, 1 + foot * 2.6 / r)], w * .85, rib[0], r1=w)
        if len(rib) > 1:
            curve([P(a + .06 / max(t, .3), t, .5) for t in (.05, .3, .6, .85, 1 + foot * 2.2 / r)], w * .7, rib[1], r1=w * .8)
    if edge_:
        hoop(at, r + .6, z + .4, w * .7, edge_, 30)


def pavilion(middle, half, z0, z1, flat, count, mats, under, hip, r=1.2, sag=4.0, turnup=5.0, over=2.2):
    """Four slopes of poles that all run straight down, thick hips with ends that turn up."""
    m = Vector(middle)
    rise = lambda t, s=0: z1 + (z0 - z1) * t - sag * 4 * t * (1 - t) + turnup * abs(s) ** 3 * t * t
    for k in range(4):
        w = k * math.pi / 2
        e, f = Vector((math.cos(w), math.sin(w), 0)), Vector((-math.sin(w), math.cos(w), 0))
        P = lambda s, t, up=0: m + e * (flat + (half - flat) * t) + f * s * half + Vector((0, 0, rise(t, s) + up))
        g = 10
        v = [P((i / g * 2 - 1) * (flat + (half - flat) * j / g) / half, j / g, -1.2) for j in range(g + 1) for i in range(g + 1)]
        mesh("under", v, [(j * (g + 1) + i, j * (g + 1) + i + 1, (j + 1) * (g + 1) + i + 1, (j + 1) * (g + 1) + i) for j in range(g) for i in range(g)], under)
        for i in range(count):
            s = (i + .5) / count * 2 - 1
            t0 = max(0, (abs(s) * half - flat) / (half - flat))
            t1 = 1 + over * (.4 + .8 * rnd.random()) / half
            if t1 - t0 > .08 and few(.4):
                curve([P(s, t0 + (t1 - t0) * j / 4) for j in range(5)], r * (.88 + .24 * rnd.random()), mats[int(rnd.random() * len(mats))], 7)
        d = e + f
        q = [m + d * (flat + (half - flat) * t) + Vector((0, 0, rise(min(t, 1), 1) + 1 + (3.5 if t > 1 else 0))) for t in (0, .25, .5, .75, 1, 1.13)]
        curve(q, 1.9, hip, r1=1.6)


def ends(at, w, mat, reach=3.0):
    """Timbers that cross at a corner and stick out."""
    x, y, z = at
    beam((x - reach - w / 2, y, z), (x + w, y, z), w, mat)
    beam((x, y - reach - w / 2, z - w * .5), (x, y + w, z - w * .5), w, mat)


def cobbles(at, r0, r1, z0, z1, mat, size=5.0, skip=None, thick=1.8, wide=1.0):
    """A round wall of rubble; `skip(angle, z)` leaves holes. Angle 0 looks along x, grows towards y."""
    x, y = at
    z, row = z0, 0
    while z < z1 - .5:
        h = size * (.7 + .3 * rnd.random())
        r = r0 + (r1 - r0) * (z - z0) / (z1 - z0)
        w, end = rnd.random(), 2 * math.pi
        first = w
        while w < first + end - .02:
            d = min(size * wide * (.8 + .7 * rnd.random()) / r, first + end - w)
            m = w + d / 2
            w += d
            if skip and skip(m % end, z + h / 2) or not few(1 - .22 * row):
                continue
            o = stone((x + r * math.cos(m), y + r * math.sin(m), z + h / 2), (thick, d * r * .6, h * .6), mat)
            o.rotation_euler = (0, 0, m)
        z += h
        row += 1
        if STATE["frame"] and z > z0 + (z1 - z0) * .3:
            break
    n = 28
    v = [(x + (q - 1) * math.cos(2 * math.pi * i / n), y + (q - 1) * math.sin(2 * math.pi * i / n), k) for q, k in ((r0, z0), (r1, z1)) for i in range(n)]
    mesh("inside", v, [(i, (i + 1) % n, n + (i + 1) % n, n + i) for i in range(n)], M["dark"])


def cone(at, z, r, high, ribs, slats, rib, mats, w=1.5, bulge=2.0, turn=.2, over=2.0, foot=1.0):
    """A round pointed roof: thin slats with thick ribs over them."""
    x, y = at
    R = lambda t: r * t
    Z = lambda t: z + high * (1 - t) + bulge * 4 * t * (1 - t)
    P = lambda a, t, k=0: Vector((x + (R(t) + k) * math.cos(a), y + (R(t) + k) * math.sin(a), Z(t) + k))
    n = 32
    ring = [P(2 * math.pi * i / n, t, -1.2) for t in (.02, .35, .7, 1) for i in range(n)]
    mesh("under", ring, [(j * n + i, j * n + (i + 1) % n, (j + 1) * n + (i + 1) % n, (j + 1) * n + i) for j in range(3) for i in range(n)], M["dark"])
    for i in range(slats):
        if not few(.35):
            continue
        a = 2 * math.pi * (i + .5) / slats
        e = 1 + over * (rnd.random() - .3) / r
        c = 2 * math.pi * r / slats
        m = mats[int(rnd.random() * len(mats))]
        q = [P(a, t * e) for t in (.06, .36, .68, 1)]
        for j in range(3):
            stick(q[j], q[j + 1], c * .46 * (.12 + .3 * j), m, c * .46 * (.12 + .3 * (j + 1)), .05, 6)
    for i in range(ribs):
        a = 2 * math.pi * i / ribs + turn
        curve([P(a, t, 1.0) for t in (.05, .3, .6, .85, 1 + foot * 2.6 / r)], w * .8, rib, r1=w)


def zigzag(at, r, z0, z1, count, up, down, mats=None, turn=0.0):
    """A painted band of triangles round a tower."""
    x, y = at
    P = lambda a, z, k=0: (x + (r + k) * math.cos(a), y + (r + k) * math.sin(a), z)
    c = 2 * math.pi / count
    for i in range(count):
        a = i * c + turn
        mesh("tooth", [P(a, z0, .6), P(a + c, z0, .6), P(a + c / 2, z1, .6)], [(0, 1, 2)], up)
        mesh("tooth", [P(a + c / 2, z1, .6), P(a + c, z0, .6), P(a + c * 1.5, z1, .6)], [(0, 1, 2)], down)


def hoop(at, r, z, w, mat, n=24, tall=1.0, tilt=None):
    x, y = at
    for i in range(n):
        a, b = 2 * math.pi * i / n, 2 * math.pi * (i + 1.15) / n
        stick((x + r * math.cos(a), y + r * math.sin(a), z), (x + r * math.cos(b), y + r * math.sin(b), z), w, mat, n=7, wobble=.03)


def ribs(at, r0, r1, z0, z1, count, mats, w=1.6, belly=1.5, turn=0.0, skip=None):
    """Bent posts all round a tower."""
    x, y = at
    for i in range(count):
        a = 2 * math.pi * i / count + turn
        if skip and skip(a % (2 * math.pi)):
            continue
        q = []
        for k in range(5):
            t = k / 4
            r = r0 + (r1 - r0) * t + belly * (4 * (t - .5) ** 2)
            q.append((x + r * math.cos(a), y + r * math.sin(a), z0 + (z1 - z0) * t))
        curve(q, w * 1.15, mats[i % len(mats)], r1=w * .9)


def sign(at, wood, panel, thing=None, high=28):
    """A small board on a post that looks to the front left and shows a block."""
    if STATE["frame"]:
        return
    x, y, z = at
    beam((x, y, z), (x, y, z + high), 4, wood)
    for k in (-1, 1):
        beam((x - 2, y - 9.5, z + high - 10 + k * 7), (x - 2, y + 9.5, z + high - 10 + k * 7), 2.6, wood)
        beam((x - 2, y + k * 8, z + high - 19), (x - 2, y + k * 8, z + high - 1), 2.6, wood)
    box((x - .8, y, z + high - 17), (1.4, 16, 14), panel)
    box((x - 2.6, y, z + high - 14.5), (3, 10, 8), thing or M["edge"], tilt=.2)


PAW = [(0, 1), (3, .4), (3.8, -2.6), (3.2, -5), (6.4, -5.4), (10.6, -3), (12.4, -5), (9.2, -9.4), (8.2, -13), (8.4, -18), (9.4, -21.4),
       (13, -24), (11.6, -26.8), (7, -26), (3.4, -25.8), (1.4, -27), (1.3, -31), (2.1, -34.6), (.6, -36)]    # the same, broader


def painted(name="painted", bump=.5):
    """Takes its colours from the points of the mesh, for skins."""
    if name in stage.MATS:
        return stage.MATS[name]
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    n, l = m.node_tree.nodes, m.node_tree.links
    b = n["Principled BSDF"]
    b.inputs["Roughness"].default_value = .9
    at = n.new("ShaderNodeAttribute")
    at.attribute_name = "paint"
    ns = n.new("ShaderNodeTexNoise")
    ns.inputs["Scale"].default_value, ns.inputs["Detail"].default_value = .5, 6
    mix = n.new("ShaderNodeHueSaturation")
    r = n.new("ShaderNodeMapRange")
    r.inputs["From Min"].default_value, r.inputs["From Max"].default_value = .3, .7
    r.inputs["To Min"].default_value, r.inputs["To Max"].default_value = .7, 1.3
    l.new(ns.outputs["Fac"], r.inputs["Value"])
    l.new(r.outputs[0], mix.inputs["Value"])
    l.new(at.outputs["Color"], mix.inputs["Color"])
    l.new(mix.outputs[0], b.inputs["Base Color"])
    stage.MATS[name] = m
    return m


# The skins of our own beasts: half of an outline, from the nose down the right side to the tail.
CAT = [(0, 1), (2.4, .6), (3.2, -2), (2.8, -4.6), (5, -5.6), (9.6, -3.6), (11, -5.2), (7.6, -9), (6.4, -12), (6.8, -17), (7.6, -20.5),
       (11, -23.4), (10, -25.6), (6, -25), (3, -24.6), (1.2, -26), (1.1, -31), (1.7, -35), (.6, -36.6)]
DEER = [(0, 2), (1.8, 1), (1.6, -3), (4, -4.4), (10, -2), (10.6, -3.8), (6.4, -8), (5.8, -13), (6.4, -18), (11, -23), (9.6, -24.4), (5, -22), (2, -22.4), (0, -24.6)]


def skin(shape, plane, paint, thick=.7, puff=1.4, step=.55):
    """A stretched skin. `plane(a, b, c)` gives the place of a point and its height over the wall,
    `paint(a, b)` its colour; both count in the measures of the shape."""
    if STATE["frame"]:
        return None
    whole = shape + [(-a, b) for a, b in reversed(shape) if a > 0]
    o = outline(whole, plane, painted(), thick, puff, step)
    # the places of the points: outline() keeps their order, so they are found again by turning the plane back
    origin, ex, ey = Vector(plane(0, 0, 0)), Vector(plane(1, 0, 0)) - Vector(plane(0, 0, 0)), Vector(plane(0, 1, 0)) - Vector(plane(0, 0, 0))
    c = o.data.color_attributes.new("paint", "FLOAT_COLOR", "POINT")
    for i, v in enumerate(o.data.vertices):
        d = v.co - origin
        a, b = d.dot(ex) / ex.length_squared, d.dot(ey) / ey.length_squared
        col = paint(a, b)
        if rim(whole, a, b) < .6:
            col = tuple(q * .3 for q in col)
        c.data[i].color = linear(col)
    return o


def rim(poly, x, y):
    """How far a point is from the edge of an outline."""
    p, best = Vector((x, y, 0)), 1e9
    for (ax, ay), (bx, by) in zip(poly, poly[1:] + poly[:1]):
        a, d = Vector((ax, ay, 0)), Vector((bx - ax, by - ay, 0))
        t = max(0, min(1, (p - a).dot(d) / max(d.length_squared, 1e-9)))
        best = min(best, (p - a - d * t).length)
    return best


def tiger(a, b):
    k = math.sin(b * 1.2 + 2.0 * noise.noise((a * .4, b * .4, 1)) + abs(a) * .5)
    edge = abs(a) / 6
    if k > .84 - .03 * abs(a) and abs(a) > 2.2 + 1.4 * noise.noise((b, 3, 1)):
        return (74, 26, 4)
    return (236, 112 + 44 * min(edge, 1), 10 + 60 * max(0, edge - .8))


def leopard(a, b):
    """Dark rosettes in crooked rows on orange."""
    k = 4.1
    for i in range(-1, 2):
        for j in range(-1, 2):
            u, v = math.floor(a / k) + i, math.floor(b / k) + j
            h = noise.cell_vector((u * 1.37, v * 2.11, 5.0))
            x, y = (u + .5 + (h.x - .5) * .5 + (v % 2) * .5) * k, (v + .5 + (h.y - .5) * .5) * k
            if (a - x) ** 2 + (b - y) ** 2 < (.8 + .5 * h.z) ** 2:
                return (66, 30, 8)
    return (222, 140, 44) if abs(a) < 6 else (236, 180, 96)


def brown_hide(a, b):
    k = noise.noise((a * .35, b * .35, 7)) + max(0, .5 - abs(a) * .16)
    return (150 - 66 * k, 88 - 46 * k, 40 - 24 * k)


def horns(at, size, mat, side=(0, 1, 0), look=(-1, 0, 0), shape=None):
    """A skull with two horns: `side` is where they spread, `look` where it looks."""
    if STATE["frame"]:
        return
    o, a, c = Vector(at), Vector(side), Vector(look)
    P = lambda u, w, k=0: o + (a * u + Vector((0, 0, w)) + c * k) * size
    main = shape or [(1, 0), (3.4, 2), (4.6, 6), (4.0, 10.5), (2.8, 14)]
    for m in (-1, 1):
        curve([P(m * u, w) for u, w in main], 1.7 * size, mat, 8, .06, .6 * size)
    stone(P(0, -1.2, .6), tuple(abs(a[i]) * 2.0 * size + abs(c[i]) * 1.6 * size + (2.6 * size if i == 2 else 0) for i in range(3)), mat, seed=3)
    stone(P(0, -4.4, 1.6), tuple(abs(a[i]) * 1.1 * size + abs(c[i]) * 1.5 * size + (2.4 * size if i == 2 else 0) for i in range(3)), mat, seed=4)
    for m in (-1, 1):
        stone(P(m * 1.1, -1.4, 2.0), .62 * size, M["dark"], seed=5)


def bow(foot, side, lean, long, mat, w=1.2):
    """A strung bow; `side` is where it bends to."""
    if STATE["frame"]:
        return
    f, s, u = Vector(foot), Vector(side), Vector(lean).normalized()
    q = []
    for i in range(11):
        t = i / 10
        q.append(f + u * long * t + s * (math.sin(math.pi * t) * long * .24 - (1.6 if i in (0, 10) else 0)))
    curve(q[:6], w * .7, mat, 7, .02, w)
    curve(q[5:], w, mat, 7, .02, w * .7)
    stick(q[0], q[-1], .35, M["rope"], n=5, wobble=.01)


def quiver(at, lean, mat, feathers, long=13):
    if STATE["frame"]:
        return
    f, u = Vector(at), Vector(lean).normalized()
    stick(f, f + u * long, 2.2, mat, 2.8, .05)
    for i in range(5):
        j = Vector((rnd.random() - .5, rnd.random() - .5, 0)) * 3.4
        stick(f + u * long * .8 + j, f + u * (long + 5 + 2 * rnd.random()) + j * 1.4, .45, M["plank"], n=5)
        stone(f + u * (long + 5) + j * 1.4, (1.0, 1.0, 2.2), feathers)


def spear(foot, top, mat, r=.8):
    if STATE["frame"]:
        return
    f, t = Vector(foot), Vector(top)
    d = (t - f).normalized()
    stick(f, t, r, mat, n=7, wobble=.03)
    stick(t, t + d * 2.4, 1.0, M["iron"], 1.7, .02, 6)
    stick(t + d * 2.4, t + d * 8, 1.7, M["iron"], .2, .02, 6)


def bird(at, mat, wing, size=1.0):
    """A shot bird that hangs by its feet from `at`."""
    if STATE["frame"]:
        return
    x, y, z = at
    s = size
    stick((x, y, z), (x, y, z - 4 * s), .35, M["rope"], n=5)
    stone((x, y, z - 8 * s), (2.6 * s, 2.8 * s, 4.6 * s), mat, seed=y)
    for m in (-1, 1):
        stone((x - .8 * s, y + m * 2.4 * s, z - 9 * s), (1.4 * s, 1.5 * s, 5 * s), wing, seed=y + m)
    stick((x, y, z - 11 * s), (x - .6, y + .8, z - 16 * s), 1.0 * s, mat, .7 * s, .05, 7)
    stone((x - .7, y + .9, z - 17 * s), 1.4 * s, wing, seed=1)


def hoist(top, out, drop, wood, size=(11, 11, 9), mat=None, w=3.6):
    """A beam that sticks out from `top` by `out`, with a pulley and a cut block on ropes."""
    top, out = Vector(top), Vector(out)
    end = top + out
    beam(top - out * .2, end, w, wood)
    if STATE["frame"]:
        return None
    p = end - out.normalized() * 2.6
    for k in (-.8, .8):
        stick(p + Vector((k, -k, -1)), p + Vector((k, -k, -drop)), .6, M["rope"], n=5, wobble=.02)
    stone(p + Vector((0, 0, -2.4)), (1.9, 1.9, 1.9), M["iron"], seed=4)
    b = p + Vector((0, 0, -drop - size[2]))
    box(b, size, mat or M["block"], wear=.8)
    # slings round the block
    x, y, z = size[0] / 2 + .3, size[1] / 2 + .3, size[2]
    for q in ((b + Vector((0, -y, 0)), b + Vector((0, -y, z))), (b + Vector((-x, 0, 0)), b + Vector((-x, 0, z)))):
        stick(q[0], q[1], .5, M["rope"], n=5, wobble=.02)
        stick(q[1], p + Vector((0, 0, -drop + 2)), .45, M["rope"], n=5, wobble=.02)
    return b


def pile(at, mat=None, size=(9, 8, 6.5), plan=((0, 0, 0), (9.6, .6, 0), (4.6, .4, 1)), turn=0.0):
    """Cut blocks in a stack: `plan` in pixels along x and y and in layers."""
    if STATE["frame"]:
        return
    c, s = math.cos(turn), math.sin(turn)
    for x, y, k in plan:
        w = [v * (.9 + .2 * rnd.random()) for v in size[:2]] + [size[2]]
        box(Vector(at) + Vector((x * c - y * s, x * s + y * c, k * size[2])), w, mat or M["block"], turn + (rnd.random() - .5) * .24, wear=.9)


def pick(at, to, long=13):
    """A pickaxe that leans or lies: from its foot `at` towards `to`."""
    a = Vector(at)
    d = (Vector(to) - a).normalized()
    e = a + d * long
    stick(a, e, .8, M["plank"], n=7, wobble=.03)
    side = Vector((.7, -.7, 0))
    for m in (-1, 1):
        stick(e, e + side * m * 3.2 - d * .5, 1.1, M["iron"], .9, .02, 7)
        stick(e + side * m * 3.2 - d * .5, e + side * m * 5.8 - d * 2.2, .9, M["iron"], .3, .02, 7)


def shaft(x0, y0, x1, y1, z0, z1, inset=0.0):
    """The four walls of a tower that may lean inwards: left, right, back right, back left, as seen by us."""
    a, b, c, d = (x0, y0), (x1, y0), (x1, y1), (x0, y1)
    i = inset
    A, B_, C, D = (x0 + i, y0 + i), (x1 - i, y0 + i), (x1 - i, y1 - i), (x0 + i, y1 - i)
    side = lambda p, q, Q, P_: ((*p, z0), (*q, z0), (*Q, z1), (*P_, z1))
    return side(d, a, A, D), side(a, b, B_, A), side(b, c, C, B_), side(c, d, D, C)


def finish(out, name, times, samples, unit=1.0, size=None, corner=None, sun=3.6, sky=.17):
    """Renders; `unit`: pixels of the small picture for one length of the model."""
    size, corner, turn = size or SIZE, corner or CORNER, float(os.environ.get("TURN", 0))
    if turn:
        corner = (size[0] * .5, size[1] * (.55 - .13 * math.cos(math.radians(turn + 180))))
    axes = camera(42, 45 + turn, [v / unit for v in size], [v / unit for v in corner])
    light(TRAVEL, sun, sky=(1, .9, .7), sky_strength=sky)
    os.makedirs(out, exist_ok=True)
    shadow(f"{out}/{name}-shadow.npy", size, [v / unit for v in corner], axes, TRAVEL)
    np.save(f"{out}/{name}-shadow.npy", np.load(f"{out}/{name}-shadow.npy") * unit)
    render(f"{out}/{name}-x{times}.png", size, times, samples)


def timbered(wall, count, white, wood, lattice, windows=(), doors=(), sill=.0, w=2.8):
    """A wall of plaster between posts; `windows` and `doors` name the bays with a lattice."""
    at = pane(*wall)
    n = (at(1, 0) - at(0, 0)).cross(at(0, 1) - at(0, 0)).normalized()
    back(wall, M["dark"], .4)
    for i in range(count):
        a, b = i / count, (i + 1) / count
        whole = i in doors
        z = 0 if whole else .36
        if not whole and few(.3):
            boards([at(a + .02, sill), at(b - .02, sill), at(b - .02, .34), at(a + .02, .34)], 1, white, .8, gap=0)
        if whole or i in windows:
            c = [at(a + .03, z), at(b - .03, z), at(b - .03, .94), at(a + .03, .94)]
            back(c, M["brown"], -.5)
            up, over = (5, 3) if whole else (3, 3)
            if not STATE["frame"]:
                for k in range(over + 1):
                    beam(c[0].lerp(c[1], k / over) + n, c[3].lerp(c[2], k / over) + n, 1.3, lattice)
                for k in range(up + 1):
                    beam(c[0].lerp(c[3], k / up) + n, c[1].lerp(c[2], k / up) + n, 1.3, lattice)
        elif few(.3):
            boards([at(a + .02, z), at(b - .02, z), at(b - .02, .97), at(a + .02, .97)], 1, white, .8, gap=0)
    for i in range(count + 1):
        beam(at(i / count, 0) + n * .8, at(i / count, 1) + n * .8, w, wood)
    for t in (.35, 1):
        beam(at(0, t) + n * 1.0, at(1, t) + n * 1.0, w, wood)
    if sill < .1:
        beam(at(0, .03) + n, at(1, .03) + n, w, wood)


def horned(middle, half, z0, zm, z1, flat, mat, hip, trim, white, rows=(3, 4), pitch=4.4, sag=2.0, turnup=5.0, seed=1):
    """A hip roof with a small gable on it, its ridge along y with horns at both ends."""
    m = Vector(middle)
    tiled_pavilion(middle, half, z0, zm, flat, rows[0], pitch, mat, hip, trim, sag, turnup, seed)
    L, f = flat + .5, flat + 3
    a, b = m + Vector((0, -f, z1)), m + Vector((0, f, z1))
    bend = lambda s, t: -2.0 * 4 * t * (1 - t) + 3.0 * abs(2 * s - 1) ** 3
    for side in (-1, 1):
        v = Vector((side * (flat + 3.5), 0, -(z1 - zm) - .5))
        tiled(a, b - a, v, seed + 2 + side, rows[1], max(4, round(2 * f / pitch)), mat, 1.4, (170, 90), 1.0, bend, 0, .24, 3)
        for s in (0, 1):
            curve([a + (b - a) * s + v * t + Vector((0, 0, bend(s, t) + 2.4)) for t in (0, .3, .6, .85, 1.16)], 1.9, hip, 8)
    for y, turn in ((-L, 1), (L, -1)):
        c = [m + Vector((-flat, y, zm)), m + Vector((flat, y, zm)), m + Vector((0, y, z1))]
        mesh("wall", c if turn > 0 else c[::-1], [(0, 1, 2)], white)
        beam(c[0] + Vector((0, -turn, 1)), c[1] + Vector((0, -turn, 1)), 2.4, hip)
        beam((c[0] + c[1]) / 2 + Vector((0, -turn, 0)), c[2] + Vector((0, -turn, 0)), 2.2, hip)
    q = [a + (b - a) * s + Vector((0, 0, 3 * abs(2 * min(max(s, 0), 1) - 1) ** 3 + 2.2 + k)) for s, k in ((-.24, 6), (-.08, 1.4), (.08, 0), (.3, 0), (.7, 0), (.92, 0), (1.08, 1.4), (1.24, 6))]
    curve(q, 2.2, hip, 8)
    for s in (.3, .5, .7):
        box(a + (b - a) * s + Vector((0, 0, 2.4)), (4.6, 2.2, 3.4), trim, wear=.2)


def fence(points, wood, high=12):
    """Posts with two rails."""
    p = [Vector((*q, 0)) for q in points]
    for q in p:
        beam(q, q + Vector((0, 0, high)), 3.6, wood)
    for a, b in zip(p, p[1:]):
        for z in (.38, .8):
            beam(a + Vector((0, 0, high * z)), b + Vector((0, 0, high * z)), 2.2, wood)


def moved(by, build):
    """Moves everything that `build` makes."""
    before = set(bpy.data.objects)
    build()
    for o in set(bpy.data.objects) - before:
        o.location = o.location + Vector(by)


def stretched(middle, along, build):
    """Makes what `build` makes longer along y, seen from `middle`."""
    before = set(bpy.data.objects)
    build()
    bpy.context.view_layer.update()
    m = Matrix.Translation((0, middle, 0)) @ Matrix.Scale(along, 4, (0, 1, 0)) @ Matrix.Translation((0, -middle, 0))
    for o in set(bpy.data.objects) - before:
        o.matrix_world = m @ o.matrix_world


def shed(x0, y0, x1, y1, high, rise, wood, roof, back_=None):
    """An open shed of posts with a roof of planks, its ridge along y."""
    for x in (x0, x1):
        for y in (y0, y1):
            beam((x, y, 0), (x, y, high), 3.4, wood)
        beam((x, y0 - 2, high), (x, y1 + 2, high), 2.8, wood)
    m, o = (x0 + x1) / 2, 4
    if back_:
        boards(((x1, y1, 0), (x0, y1, 0), (x0, y1, high), (x1, y1, high)), 5, back_, 1.2)
        boards(((x1, y0, 0), (x1, y1, 0), (x1, y1, high), (x1, y0, high)), 6, back_, 1.2)
    k = (m - x0 + o) / (m - x0)
    foot = high + 2 + rise * (1 - k)
    n = max(5, round((y1 - y0 + 2 * o) / 3.6))
    top = high + rise + 2
    boards(((x0 - o, y1 + o, foot), (x0 - o, y0 - o, foot), (m, y0 - o, top), (m, y1 + o, top)), n, roof, 1.4, gap=.05, ragged=.05)
    boards(((x1 + o, y0 - o, foot), (x1 + o, y1 + o, foot), (m, y1 + o, top), (m, y0 - o, top)), n, roof, 1.4, gap=.05, ragged=.05)
    for t in (.2, .62):
        for side in (-1, 1):
            x = m + side * (m - x0 + o) * (1 - t)
            beam((x, y0 - o - 1, foot + (top - foot) * t + 1.6), (x, y1 + o + 1, foot + (top - foot) * t + 1.6), 1.8, wood)
    curve([(m, y0 - o - 4, top + 3.6), (m, y0 - o, top + 1.2), (m, (y0 + y1) / 2, top + .6), (m, y1 + o, top + 1.2), (m, y1 + o + 4, top + 3.6)], 1.8, wood)
    for y in (y0 - o, y1 + o):
        for x in (x0 - o, x1 + o):
            beam((m, y, top), (x, y, foot + .6), 2.2, wood)


def buck(a, b):
    """The skin of a deer: dark along the back, paler at its feet."""
    k = abs(a) / 7 + .5 * noise.noise((a * .3, b * .3, 2))
    return (206, 150, 92) if k > 1.3 else (158, 84, 34) if k > .4 else (112, 52, 20)


def fox(a, b):
    """A light red skin with a dark back."""
    k = abs(a) / 7 + .4 * noise.noise((a * .3, b * .3, 6))
    return (238, 190, 120) if k > 1.35 else (224, 132, 44) if k > .32 else (136, 66, 22)
