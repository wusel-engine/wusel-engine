# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""A mason's kit for Blender: blocks, mouldings, columns, arches, reliefs, leaves, and the materials of several peoples.

One unit is one pixel of the finished picture. X goes right, Z up, Y away from us; the camera looks from the front and a
little from above, so ledges show their upper side. `Z(sy, y)` gives the height at which a point of depth y lies on
screen row sy."""
import math
import os
import random
import sys
import bpy
import numpy as np
from mathutils import Matrix, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
sys.path[:0] = [HERE, HERE + "/../../people", HERE + "/../../buildings"]
TILT = math.radians(14)
C, S = math.cos(TILT), math.sin(TILT)
SIZE = [1920, 1080]
rnd = random.Random(7)
MAT, BUILT = {}, {}
STATE = dict(lit=False)
RECTS = {}


def Z(sy, y=0.0):
    return (SIZE[1] - sy - y * S) / C


def screen(x, y, z):
    return x, SIZE[1] - (y * S + z * C)


def linear(c):
    return tuple((v / 255 / 12.92 if v / 255 <= .04045 else ((v / 255 + .055) / 1.055) ** 2.4) for v in c[:3])


# ---- noise -----------------------------------------------------------------------------------------------------------

def _hash(i, j, k, seed):
    n = (i.astype(np.int64) * 73856093) ^ (j.astype(np.int64) * 19349663) ^ (k.astype(np.int64) * 83492791) ^ (seed * 2654435761)
    n = (n ^ (n >> 13)) * 1274126177 & 0xffffffff
    return ((n ^ (n >> 16)) & 0xffff) / 65535.0


def noise(p, seed=0):
    """Smooth noise 0..1 for points (n, 3)."""
    f = np.floor(p)
    t = p - f
    t = t * t * (3 - 2 * t)
    i, j, k = f[:, 0], f[:, 1], f[:, 2]
    out = 0
    for a in (0, 1):
        for b in (0, 1):
            for c in (0, 1):
                w = (t[:, 0] if a else 1 - t[:, 0]) * (t[:, 1] if b else 1 - t[:, 1]) * (t[:, 2] if c else 1 - t[:, 2])
                out = out + w * _hash(i + a, j + b, k + c, seed)
    return out


def fbm(p, seed=0, n=3):
    return sum(noise(p * 2 ** i, seed + i) * .5 ** i for i in range(n)) / sum(.5 ** i for i in range(n))


# ---- meshes ----------------------------------------------------------------------------------------------------------

def mesh(name, verts, faces, mat, smooth=True, tint=(1, 1, 1), off=None, mats=None, index=None, soft=None, sub=0):
    me = bpy.data.meshes.new(name)
    v = np.asarray(verts, float)
    me.from_pydata(v.tolist(), [], faces if isinstance(faces, list) else faces.tolist())
    for m in (mats or [mat]):
        me.materials.append(bpy.data.materials[m])
    if index is not None:
        me.polygons.foreach_set("material_index", index)
    me.polygons.foreach_set("use_smooth", soft if soft is not None else [smooth] * len(me.polygons))
    a = me.attributes.new("tint", "FLOAT_COLOR", "POINT")
    t = np.ones((len(v), 4), np.float32)
    t[:, :3] = tint
    a.data.foreach_set("color", t.ravel())
    b = me.attributes.new("off", "FLOAT_VECTOR", "POINT")
    o = np.empty((len(v), 3), np.float32)
    o[:] = off if off is not None else [rnd.random() * 900 for _ in range(3)]
    b.data.foreach_set("vector", o.ravel())
    me.update()
    ob = bpy.data.objects.new(name, me)
    bpy.context.collection.objects.link(ob)
    if sub:
        m = ob.modifiers.new("s", "SUBSURF")
        m.levels = m.render_levels = sub
    return ob


def ticks(a, b, r, step):
    """Places along an edge, dense in its rounded ends."""
    r = min(r, (b - a) / 2)
    n = max(1, int(round((b - a - 2 * r) / step)))
    mid = np.linspace(a + r, b - r, n + 1)
    e = np.array([0, .18, .5]) * r
    return np.unique(np.round(np.concatenate([a + e, mid, b - e]), 4))


def block(x0, x1, z0, z1, y0, y1, mat, r=4.0, rough=.7, chip=2.5, step=7, tint=None, vary=.07, warp=None, back=False, seed=None, off=None, top=True):
    """A stone with round, chipped edges; y0 is its front. `warp` bends the finished points (arches)."""
    X, Y, W = ticks(x0, x1, r, step), ticks(y0, y1, r, step * 2), ticks(z0, z1, r, step)
    lo, hi = np.array([x0, y0, z0]), np.array([x1, y1, z1])
    parts, faces, n = [], [], 0

    def side(A, B, make, flip):
        nonlocal n
        a, b = np.meshgrid(A, B, indexing="ij")
        p = make(a.ravel(), b.ravel())
        i = np.arange(len(A) * len(B)).reshape(len(A), len(B)) + n
        q = np.stack([i[:-1, :-1], i[1:, :-1], i[1:, 1:], i[:-1, 1:]], -1).reshape(-1, 4)
        faces.append(q[:, ::-1] if flip else q)
        parts.append(p)
        n += len(p)
    full = lambda v, a: np.full(len(a), v)
    side(X, W, lambda a, b: np.stack([a, full(y0, a), b], 1), False)
    side(Y, W, lambda a, b: np.stack([full(x0, a), a, b], 1), True)
    side(Y, W, lambda a, b: np.stack([full(x1, a), a, b], 1), False)
    side(X, Y, lambda a, b: np.stack([a, b, full(z1, a)], 1), False)
    side(X, Y, lambda a, b: np.stack([a, b, full(z0, a)], 1), True)
    if back:
        side(X, W, lambda a, b: np.stack([a, full(y1, a), b], 1), True)
    p = np.concatenate(parts)
    f = np.concatenate(faces)
    p, inv = np.unique(np.round(p, 3), axis=0, return_inverse=True)
    f = inv.reshape(-1)[f]
    r_ = min(r, (hi - lo).min() / 2 * .98)
    q = np.clip(p, lo + r_, hi - r_)
    d = p - q
    L = np.linalg.norm(d, axis=1, keepdims=True)
    nrm = d / np.maximum(L, 1e-6)
    edge = np.sort(np.abs(d), 1)[:, 1] / r_
    s = rnd.randrange(9999) if seed is None else seed
    p = q + nrm * r_
    bump = (fbm(p / 26, s) - .5) * 2 * rough + (fbm(p / 7, s + 5) - .5) * rough * .7
    bite = np.clip(noise(p / 11, s + 9) - .56, 0, 1) * chip * 2.6 * edge
    p = p + nrm * (bump - bite)[:, None]
    if warp:
        p = warp(p)
    t = tint or (1, 1, 1)
    k = 1 + (rnd.random() * 2 - 1) * vary
    return mesh("block", p, f, mat, True, tuple(v * k for v in t), off)


def grid_faces(n, m, closed):
    i = np.arange(n * m).reshape(n, m)
    j = np.concatenate([i, i[:, :1]], 1) if closed else i
    return np.stack([j[:-1, :-1], j[:-1, 1:], j[1:, 1:], j[1:, :-1]], -1).reshape(-1, 4)


def smooth_profile(pts, step=2.5):
    """Subdivides a profile; corners stay."""
    out = []
    for (a, b), (c, d) in zip(pts, pts[1:]):
        k = max(1, int(math.hypot(c - a, d - b) / step))
        out += [(a + (c - a) * t / k, b + (d - b) * t / k) for t in range(k)]
    return np.array(out + [pts[-1]], float)


def quarter(y0, z0, y1, z1, hollow=False, n=6):
    """A quarter round (or hollow) between two points of a profile."""
    out = []
    for i in range(n + 1):
        a = math.pi / 2 * i / n
        t, u = (math.sin(a), 1 - math.cos(a)) if hollow else (1 - math.cos(a), math.sin(a))
        out.append((y0 + (y1 - y0) * t, z0 + (z1 - z0) * u))
    return out


def moulding(x0, x1, profile, mat, step=9, rough=.6, chip=1.2, tint=(1, 1, 1), off=None, returns=True, vary=.04):
    """A profile [(y, z), …] from its upper back to its lower back drawn along x; the ends are closed."""
    q = np.array(profile, float)
    xs = np.linspace(x0, x1, max(2, int((x1 - x0) / step)))
    p = np.concatenate([np.stack([np.full(len(q), x), q[:, 0], q[:, 1]], 1) for x in xs])
    s = rnd.randrange(9999)
    b = (fbm(p / 24, s) - .5) * 2 * rough - np.clip(noise(p / 9, s + 3) - .66, 0, 1) * chip * 5
    p[:, 1] -= b
    n, m = len(xs), len(q)
    f = grid_faces(n, m, False)
    f = [tuple(v) for v in f]
    if returns:
        f += [tuple(range(m)), tuple(reversed(range((n - 1) * m, n * m)))]
    k = 1 + (rnd.random() * 2 - 1) * vary
    o = mesh("moulding", p, f, mat, True, tuple(v * k for v in tint), off)
    o.data.polygons.foreach_set("use_smooth", [len(v) == 4 for v in f])
    sharp(o)
    return o


def sharp(o, angle=38):
    """Edges sharper than this stay sharp."""
    bpy.context.view_layer.objects.active = o
    o.select_set(True)
    bpy.ops.object.shade_smooth_by_angle(angle=math.radians(angle))
    o.select_set(False)


def frame(x0, x1, z0, z1, profile, mat, tint=(1, 1, 1), rough=.4, off=None):
    """A moulded frame around a rectangle: profile = [(outwards, y), …] from inside to outside."""
    q = np.array(profile, float)
    ring = []
    for (cx, cz, sx, sz) in ((x0, z0, -1, -1), (x1, z0, 1, -1), (x1, z1, 1, 1), (x0, z1, -1, 1)):
        ring.append(np.stack([cx + sx * q[:, 0], q[:, 1], cz + sz * q[:, 0]], 1))
    rows = []
    for i in range(4):
        a, b = ring[i], ring[(i + 1) % 4]
        n = max(2, int(np.abs(a[0] - b[0]).max() / 12))
        rows += [a + (b - a) * t / n for t in range(n)]
    p = np.concatenate(rows)
    s = rnd.randrange(999)
    p[:, 1] -= (fbm(p / 18, s) - .5) * 2 * rough
    f = grid_faces(len(q), len(rows), True)
    p = p.reshape(len(rows), len(q), 3).transpose(1, 0, 2).reshape(-1, 3)
    o = mesh("frame", p, f, mat, True, tint, off)
    sharp(o)
    return o


def lathe(x, y, profile, mat, n=48, form=None, tint=(1, 1, 1), off=None, smooth_=True):
    """Turned around the vertical through (x, y): profile = [(radius, z), …] upwards."""
    q = np.array(profile, float)
    w = np.arange(n) * 2 * math.pi / n
    r = q[:, :1] * (form(w[None], q[:, 1:]) if form else np.ones((1, n)))
    p = np.stack([x + r * np.cos(w), y + r * np.sin(w), np.repeat(q[:, 1:], n, 1)], -1).reshape(-1, 3)
    o = mesh("lathe", p, grid_faces(len(q), n, True), mat, True, tint, off)
    sharp(o, 42)
    return o


def tube(points, radii, mat, n=10, steps=4, tint=(1, 1, 1), flat=1.0, side=None):
    from figure import Shape
    s = Shape()
    s.tube([np.array(p, float) for p in points], radii if hasattr(radii, "__len__") else [radii] * len(points), "m", n, steps, flat, side)
    return mesh("tube", np.concatenate(s.verts), s.faces, mat, True, tint)


def ball(at, r, mat, n=12, tint=(1, 1, 1)):
    r = r if hasattr(r, "__len__") else (r, r, r)
    e = np.linspace(-math.pi / 2, math.pi / 2, n)
    p = [(math.cos(v) * r[0], z) for v, z in zip(e, np.sin(e) * r[2])]
    w = np.arange(n * 2) * math.pi / n
    q = np.array([[(at[0] + a * math.cos(t), at[1] + a * r[1] / r[0] * math.sin(t), at[2] + z) for t in w] for a, z in p])
    return mesh("ball", q.reshape(-1, 3), grid_faces(n, 2 * n, True), mat, True, tint)


def leaf_shape(kind):
    if kind == "ivy":
        return [(0, 0), (.30, -.10), (.55, .10), (.40, .30), (.62, .52), (.34, .56), (.22, .78), (0, 1.12)]
    if kind == "laurel":
        return [(0, 0), (.16, .15), (.24, .42), (.18, .72), (0, 1.05)]
    return [(0, 0), (.20, .15), (.30, .45), (.20, .75), (0, 1)]


def leaves(places, mat, kind="ivy"):
    """places: (position, normal, up, size, tint). All leaves become one mesh."""
    half = leaf_shape(kind)
    v, f, t = [], [], []
    for at, nrm, up, size, tint in places:
        nrm, up = Vector(nrm).normalized(), Vector(up)
        up = (up - nrm * up.dot(nrm)).normalized()
        side = up.cross(nrm)
        at = Vector(at)
        k = len(v)
        mid = [at + up * (z * size) + nrm * (size * (.10 * math.sin(z * 2.6))) for _, z in half]
        for m in (-1, 1):
            for (x, z), c in zip(half, mid):
                v.append(c + side * (m * x * size) - nrm * (abs(x) * size * .32))
                t.append(tint)
        v += mid
        t += [tuple(q * .82 for q in tint)] * len(half)
        n = len(half)
        for j, m in ((0, 1), (1, -1)):
            for i in range(n - 1):
                q = (k + j * n + i, k + 2 * n + i, k + 2 * n + i + 1, k + j * n + i + 1)
                f.append(q if m > 0 else q[::-1])
    if not v:
        return
    o = mesh("leaves", [tuple(p) for p in v], f, mat, True)
    a = np.ones((len(v), 4), np.float32)
    a[:, :3] = t
    o.data.attributes["tint"].data.foreach_set("color", a.ravel())
    return o


def ivy(path, mat="ivy", size=17, count=60, spread=26, y=None, wood="vine", hang=0.0):
    """A stem along path [(x, sy, y), …] with leaves on both sides that look at us."""
    pts = [Vector((x, y_, Z(sy, y_))) for x, sy, y_ in path]
    tube([tuple(p) for p in pts], [2.6 - 1.7 * i / len(pts) for i in range(len(pts))], wood, 7, 5)
    out = []
    n = len(pts) - 1
    for i in range(count):
        t = rnd.random() ** .85 * n
        k = min(n - 1, int(t))
        p = pts[k].lerp(pts[k + 1], t - k)
        q = spread * (1 - .55 * t / n)
        g = rnd.gauss(0, .5) * q, rnd.gauss(0, .5) * q
        p = p + Vector((g[0], -2 - rnd.random() * 9, g[1] - hang * rnd.random()))
        a = rnd.uniform(-1.1, 1.1)
        s = size * rnd.uniform(.55, 1.12)
        light = rnd.uniform(.55, 1.25)
        warm = rnd.random()
        out.append((p, (rnd.uniform(-.5, .4), -1, rnd.uniform(-.1, .7)), (math.sin(a), 0, -math.cos(a)), s, (light * (.8 + .5 * warm), light, light * (.75 - .25 * warm))))
    return leaves(out, mat)


def tufts(places, mat="grass", high=22, count=16, spread=12):
    """Tufts of grass at (x, sy, y)."""
    v, f, t = [], [], []
    for x, sy, y in places:
        z = Z(sy, y)
        for _ in range(count):
            a, b = rnd.gauss(0, .5) * spread, rnd.uniform(-5, 5)
            h, lean, w = high * rnd.uniform(.5, 1.15), rnd.gauss(0, .5) * high * .6, rnd.uniform(1.2, 2.2)
            k = len(v)
            for q in (0, .5, 1):
                c = (x + a + lean * q * q, y + b - 3 * q, z + h * q)
                ww = w * (1 - q)
                v += [(c[0] - ww, c[1], c[2]), (c[0] + ww + .1, c[1], c[2])]
                s = .55 + .6 * q
                t += [(s * rnd.uniform(.9, 1.1), s, s * .8)] * 2
            f += [(k, k + 1, k + 3, k + 2), (k + 2, k + 3, k + 5, k + 4)]
    o = mesh("grass", v, f, mat, True)
    a = np.ones((len(v), 4), np.float32)
    a[:, :3] = t
    o.data.attributes["tint"].data.foreach_set("color", a.ravel())
    return o


# ---- materials -------------------------------------------------------------------------------------------------------

class Net:
    """Writes node trees shorter."""

    flat = None

    def __init__(self, name):
        self.m = bpy.data.materials.new(name)
        self.m.use_nodes = True
        self.t = self.m.node_tree
        self.t.nodes.clear()

    def __call__(self, kind, out=0, set_=None, **inputs):
        n = self.t.nodes.new("ShaderNode" + kind)
        for k, v in (set_ or {}).items():
            setattr(n, k, v)
        for k, v in inputs.items():
            i = n.inputs[int(k[1:])] if k[0] == "i" and k[1:].isdigit() else n.inputs[k.replace("_", " ")]
            self.put(i, v)
        return n.outputs[out]

    def put(self, i, v):
        if isinstance(v, bpy.types.NodeSocket):
            self.t.links.new(v, i)
        elif i.type == "RGBA" and len(v) == 3:
            i.default_value = (*v, 1)
        else:
            i.default_value = v

    def math(self, op, a, b=0.0, c=None, clamp=False):
        n = self.t.nodes.new("ShaderNodeMath")
        n.operation, n.use_clamp = op, clamp
        for i, v in zip(n.inputs, (a, b, c)):
            if v is not None:
                self.put(i, v)
        return n.outputs[0]

    def ramp(self, v, stops):
        n = self.t.nodes.new("ShaderNodeValToRGB")
        e = n.color_ramp.elements
        while len(e) < len(stops):
            e.new(.5)
        for q, (p, c) in zip(e, stops):
            q.position, q.color = p, (*c, 1) if len(c) == 3 else c
        self.put(n.inputs[0], v)
        return n.outputs[0]

    def range(self, v, a, b, c=0.0, d=1.0):
        return self("MapRange", set_=dict(interpolation_type="SMOOTHSTEP"), i0=v, i1=a, i2=b, i3=c, i4=d)

    def mix(self, f, a, b, how="MIX"):
        n = self.t.nodes.new("ShaderNodeMix")
        n.data_type, n.blend_type = "RGBA", how
        n.clamp_factor = True
        s = [i for i in n.inputs if i.enabled]
        self.put(s[0], f)
        self.put(s[1], a)
        self.put(s[2], b)
        return [o for o in n.outputs if o.enabled][0]

    def scale(self, v, k):
        k = k if hasattr(k, "__len__") else (k, k, k)
        return self("VectorMath", set_=dict(operation="MULTIPLY"), i0=v, i1=k)

    def add(self, a, b):
        return self("VectorMath", set_=dict(operation="ADD"), i0=a, i1=b)

    def place(self):
        g = self("NewGeometry", "Position")
        a = self("Attribute", "Vector", dict(attribute_name="off"))
        return self.add(g, a)

    def noise(self, v, scale, detail=4, rough=.55, distort=0.0):
        return self("TexNoise", "Fac", None, Vector=self.scale(v, scale), Scale=1.0, Detail=detail, Roughness=rough, Distortion=distort)

    def tint(self):
        return self("Attribute", "Color", dict(attribute_name="tint"))

    def done(self, color, rough=.7, metal=0.0, bump=None, strength=.3, shine=.4, emit=None, coat=0.0):
        k = dict(Base_Color=color, Roughness=rough, Metallic=metal, Specular_IOR_Level=shine)
        if bump is not None:
            k["Normal"] = self("Bump", Strength=strength, Distance=1.0, Height=bump)
        if coat:
            k["Coat_Weight"], k["Coat_Roughness"] = coat, .12
        if emit:
            k["Emission_Color"], k["Emission_Strength"] = emit
        b = self("BsdfPrincipled", **k)
        # only what the camera sees directly is worked out in full; light that bounces meets a plain colour
        easy = self("BsdfDiffuse", Color=self.flat or (.4, .35, .28))
        n = self.t.nodes.new("ShaderNodeMixShader")
        self.t.links.new(self("LightPath", "Is Camera Ray"), n.inputs[0])
        self.t.links.new(easy, n.inputs[1])
        self.t.links.new(b, n.inputs[2])
        o = self.t.nodes.new("ShaderNodeOutputMaterial")
        self.t.links.new(n.outputs[0], o.inputs[0])
        return self.m


def weather(n, color, p, dirt=(38, 26, 14), much=.75, reach=11.0, worn=.35, moss=0.0, ground=None):
    """Dark in corners, light at worn edges, green where water stands."""
    ao = n("AmbientOcclusion", "AO", dict(samples=3), Distance=reach)
    spots = n.noise(p, .05, 4, .6)
    k = n.math("MULTIPLY", n.range(ao, .95, .30), much)
    k = n.math("MULTIPLY", k, n.range(spots, .2, .62, .55, 1.0), clamp=True)
    color = n.mix(k, color, n.mix(1.0, color, linear(tuple(min(255, v * 2.3 + 40) for v in dirt)), "MULTIPLY"))
    color = n.mix(n.math("MULTIPLY", k, k), color, linear(dirt))
    if worn:
        g = n("NewGeometry", "Normal")
        b = n("Bevel", 0, dict(samples=2), Radius=2.6)
        d = n("VectorMath", "Value", dict(operation="DOT_PRODUCT"), i0=g, i1=b)
        e = n.math("MULTIPLY", n.range(d, .985, .80), n.range(ao, .55, .9))
        color = n.mix(n.math("MULTIPLY", e, worn), color, n.mix(.65, color, (1, .97, .88)))
    if moss:
        up = n("SeparateXYZ", 2, None, Vector=n("NewGeometry", "Normal"))
        w = n.math("ADD", n.math("MULTIPLY", n.range(up, .15, .9), .55), n.math("MULTIPLY", n.range(ao, .9, .35), .55))
        w = n.math("MULTIPLY", w, n.range(n.noise(p, .021, 5, .65), .5, .66), clamp=True)
        green = n.mix(n.noise(p, .22, 3), linear((44, 58, 14)), linear((128, 146, 44)))
        color = n.mix(n.math("MULTIPLY", w, moss, clamp=True), color, green)
    return color


def stone(name, dark, mid, light, vein=None, much=.5, scale=.012, grain=.35, bump=.35, rough=.62, dirt=(46, 32, 18), dirty=.75, moss=0.0, worn=.35, polish=0.0, spots=None, reach=11.0, pits=0.0, tooled=0.0):
    n = Net(name)
    n.flat = linear(mid)
    p = n.place()
    a = n.noise(p, scale, 6, .6, .4)
    c = n.ramp(a, [(.30, linear(dark)), (.50, linear(mid)), (.70, linear(light))])
    if vein:
        w = n.noise(n.add(p, n.scale(n("TexNoise", 1, None, Vector=n.scale(p, .011), Scale=1.0, Detail=3.0), 60)), .0085, 4, .62)
        w = n.math("ABSOLUTE", n.math("SUBTRACT", w, .5))
        w = n.math("MULTIPLY", n.range(w, .035, 0), n.range(n.noise(p, .02, 2), .35, .62))
        c = n.mix(n.math("MULTIPLY", w, much), c, linear(vein))
    f = n.noise(p, grain, 5, .7)
    c = n.mix(.5, c, n.ramp(f, [(.25, (.62, .62, .62)), (.75, (1.35, 1.35, 1.35))]), "MULTIPLY")
    if spots:  # porphyry, granite: little crystals
        col, size, share = spots
        v = n("TexVoronoi", 0, None, Vector=n.scale(p, size), Scale=1.0, Randomness=1.0)
        c = n.mix(n.range(v, share, share * .72), c, linear(col))
    if pits:
        h = n.range(n.noise(p, (.045, .045, .16), 4, .7), .36, .28)
        c = n.mix(n.math("MULTIPLY", h, pits), c, linear(tuple(v * .42 for v in mid)))
    if tooled:  # slanting strokes in patches, as the claw chisel leaves them
        turn_ = n("VectorRotate", 0, dict(rotation_type="Y_AXIS"), Vector=p, Angle=.42)
        strokes = n.noise(turn_, (.035, .035, .30), 3, .6)
        t_ = n.math("MULTIPLY", n.range(strokes, .40, .60), n.range(n.noise(p, .012, 3), .36, .56))
        c = n.mix(n.math("MULTIPLY", t_, .34 * tooled), c, n.mix(1.0, c, (.50, .46, .42), "MULTIPLY"))
    c = n.mix(1.0, c, n.tint(), "MULTIPLY")
    c = weather(n, c, p, dirt, dirty, reach, worn, moss)
    h = n.math("ADD", n.math("MULTIPLY", f, .6), n.math("MULTIPLY", n.noise(p, .08, 4, .6), 1.2))
    if pits:
        h = n.math("SUBTRACT", h, n.math("MULTIPLY", n.range(n.noise(p, (.045, .045, .16), 4, .7), .38, .28), 2.2 * pits))
    if tooled:
        h = n.math("SUBTRACT", h, n.math("MULTIPLY", t_, 1.6 * tooled))
    n.done(c, rough, 0, h, bump, .45, coat=polish)
    return name


def paint(name, color, base, share=.0, rough=.6, bright=1.0, bump=.25, gloss=0.0, metal=0.0):
    """Paint on a relief: a little uneven, worn off at the edges so the stone looks through. share: how much is gone."""
    n = Net(name)
    n.flat = linear(color)
    p = n.place()
    c = tuple(v * bright for v in linear(color))
    f = n.noise(p, .11, 4, .6)
    c = n.mix(1.0, c, n.ramp(f, [(.25, (.70, .70, .72)), (.75, (1.28, 1.26, 1.2))]), "MULTIPLY")
    under = linear(base)
    gone = n.range(n.noise(p, .055, 5, .7), .30 + .30 * share, .24 + .30 * share)
    c = n.mix(gone, c, under)
    c = weather(n, c, p, (30, 18, 12), .8, 9.0, .45)
    n.done(c, rough, metal, n.noise(p, .3, 3), bump, .4, coat=gloss)
    return name


def plaster(name, color, light, moss=0.0):
    n = Net(name)
    n.flat = linear(color)
    p = n.place()
    a = n.noise(p, .008, 6, .62)
    c = n.mix(n.range(a, .32, .68), linear(color), linear(light))
    c = n.mix(.55, c, n.ramp(n.noise(p, .16, 5, .7), [(.25, (.68, .68, .68)), (.75, (1.3, 1.3, 1.3))]), "MULTIPLY")
    crack = n("TexVoronoi", 0, dict(feature="DISTANCE_TO_EDGE"), Vector=n.scale(n.add(p, n.scale(n("TexNoise", 1, None, Vector=n.scale(p, .05), Scale=1.0), 26)), .009), Scale=1.0)
    k = n.math("MULTIPLY", n.range(crack, .012, .003), n.range(n.noise(p, .008, 2), .47, .56))
    c = n.mix(n.math("MULTIPLY", k, .8), c, linear((60, 20, 14)))
    c = weather(n, c, p, (34, 12, 8), .8, 26.0, 0, moss)
    n.done(c, .8, 0, n.math("SUBTRACT", n.noise(p, .13, 5, .65), k), .3, .25)
    return name


def gold(name, color=(255, 190, 70), rough=.32, dark=(96, 48, 8), metal=.92):
    n = Net(name)
    n.flat = linear(color)
    p = n.place()
    c = n.mix(n.range(n.noise(p, .06, 5, .65), .28, .7), linear(tuple(v * .80 for v in color)), linear(color))
    ao = n("AmbientOcclusion", "AO", dict(samples=3), Distance=8.0)
    k = n.range(ao, .92, .35)
    c = n.mix(k, c, linear(dark))
    n.done(c, n.mix(k, (rough,) * 3, (.7,) * 3), metal, n.noise(p, .16, 4, .6), .22, .5)
    return name


def plain(name, color, rough=.7, vary=.25, grain=.12, bump=.25, metal=0.0, shine=.35, dirty=.6, emit=0.0, stretch=None, soft=0.0):
    n = Net(name)
    n.flat = linear(color)
    p = n.place()
    s = stretch or (grain,) * 3
    f = n.noise(p, s, 5, .62)
    c = n.mix(1.0, linear(color), n.ramp(f, [(.25, (1 - vary,) * 3), (.75, (1 + vary,) * 3)]), "MULTIPLY")
    c = n.mix(1.0, c, n.tint(), "MULTIPLY")
    if dirty:
        c = weather(n, c, p, (24, 14, 8), dirty, 8.0, .15)
    n.done(c, rough, metal, f, bump, shine, emit=(c, emit) if emit else None)
    if soft:
        n.t.nodes["Principled BSDF"].inputs["Subsurface Weight"].default_value = soft
    return name


def wood(name, dark, mid, light, along="x", scale=1.0, worn=.3):
    n = Net(name)
    n.flat = linear(mid)
    p = n.place()
    long, fine = .012 / scale, .16 / scale
    s = dict(x=(long, fine, fine), y=(fine, long, fine), z=(fine, fine, long))[along]
    f = n.noise(p, s, 6, .65, .6)
    c = n.ramp(f, [(.28, linear(dark)), (.5, linear(mid)), (.72, linear(light))])
    g = n.noise(p, tuple(v * 3.4 for v in s), 4, .7)
    c = n.mix(.6, c, n.ramp(g, [(.25, (.6, .6, .6)), (.75, (1.35, 1.35, 1.35))]), "MULTIPLY")
    c = n.mix(1.0, c, n.tint(), "MULTIPLY")
    c = weather(n, c, p, (20, 10, 5), .85, 9.0, worn)
    n.done(c, .68, 0, n.math("ADD", f, n.math("MULTIPLY", g, .6)), .55, .35)
    return name


def picture_mat(name, path, x0, x1, z0, z1, glow=.75):
    """A picture stretched over a rectangle of the front."""
    n = Net(name)
    g = n("NewGeometry", "Position")
    t = n.scale(n.add(g, (-x0, 0, -z0)), (1 / (x1 - x0), 1, 1 / (z1 - z0)))
    q = n("SeparateXYZ", 0, None, Vector=t)
    uv = n("CombineXYZ", 0, None, X=q, Y=q.node.outputs[2])
    im = n("TexImage", 0, dict(image=bpy.data.images.load(path), extension="EXTEND", interpolation="Cubic"), Vector=uv)
    n.done(im, .9, 0, shine=0, emit=(im, glow))
    return name


# ---- figures ---------------------------------------------------------------------------------------------------------

def figure(name, move, t, looks=None):
    """Shape and looks of a settler in one moment of a move (t: 0..1)."""
    import people
    f = people.F[name]
    n = len(f["moves"][move](f["build"]))
    k = min(n - 1, int(round(t * (n - 1))))
    shapes, looks_, _ = people.build(name, move, lambda _: [k])
    return shapes[k], {**looks_, **(looks or {})}


def look_mat(key, look, how):
    """The material of one part of a figure. how: 'live', 'stone' or 'paint'."""
    team = STATE.get("team", (196, 26, 20))
    c = look["color"]
    c = tuple(min(255, v * look.get("bright", 1)) for v in team) if c == "team" else c
    name = f"{how}-{key}-{'-'.join(str(int(v)) for v in c)}"
    if name in bpy.data.materials:
        return name
    if how == "paint":
        g = key in ("gold", "brass", "bronze", "grip")
        return paint(name, c, STATE["stone"], .12, .55, 1.05, metal=.5 if g else 0)
    k = look.get("shine", 0)
    return plain(name, c, look.get("rough", .62) if k else .72, min(.4, look.get("vary", .1) + .06), .35, .2, metal=.75 if k > .35 else 0, shine=.3 + k, dirty=.7)


def turned(v, heading, elevation):
    """Points seen from the front after a turn (degrees to the right-hand side towards us): right, up, towards us."""
    a, e = math.radians(heading), math.radians(elevation)
    x = v[:, 0] * math.cos(a) + v[:, 1] * math.sin(a)
    y = -v[:, 0] * math.sin(a) + v[:, 1] * math.cos(a)
    z = v[:, 2]
    return np.stack([x, y * math.sin(e) + z * math.cos(e), -y * math.cos(e) + z * math.sin(e)], 1)


def carve(shape, looks, at, size, y, deep=18, heading=30, elevation=8, lift=0.0, mat="relief", sub=1, flip=False, how=None):
    """A model pressed flat into the front of a slab: at = (x, sy) of the model's origin, size = pixels per unit,
    y = the slab's face, deep = how far it stands out at most."""
    v = np.concatenate(shape.verts)
    q = turned(v, heading, elevation)
    if flip:
        q[:, 0] *= -1
    w = q[:, 2]
    lo, hi = np.percentile(w, 4), np.percentile(w, 99.5)
    t = np.clip((w - lo) / (hi - lo), -.3, 1.2)
    d = lift + deep * (.12 + .88 * t)
    p = np.stack([at[0] + q[:, 0] * size, y - d, Z(at[1], y) + q[:, 1] * size / C], 1)
    faces = [tuple(reversed(f)) for f in shape.faces] if flip else shape.faces
    if (how or ("paint" if STATE["lit"] else "stone")) == "paint":
        mats = [look_mat(k, looks[k], "paint") for k in shape.names]
        return mesh("carved", p, faces, None, mats=mats, index=shape.mats, soft=shape.soft, sub=sub)
    return mesh("carved", p, faces, mat, soft=shape.soft, sub=sub)


def settler(shape, looks, at, size, y, heading=30, sub=1):
    """A living one, in full depth; at = (x, sy) of his feet."""
    v = np.concatenate(shape.verts)
    a = math.radians(heading)
    p = np.stack([v[:, 0] * math.cos(a) + v[:, 1] * math.sin(a), -v[:, 0] * math.sin(a) + v[:, 1] * math.cos(a), v[:, 2]], 1) * size
    p += (at[0], y, Z(at[1], y))
    return mesh("settler", p, shape.faces, None, mats=[look_mat(k, looks[k], "live") for k in shape.names], index=shape.mats, soft=shape.soft, sub=sub)


def cottage(tribe="roman4"):
    """A small house whose roof is not finished: one row of tiles after the other goes up."""
    from four import WARM, around, ashlar, beam, box, face, gables, heads, hole, opening, pitch, planks, tiles, timbers, walls, window
    north = tribe == "viking4"
    wood_, tile_ = ("pale", "shingle") if north else ("beam", "tile")
    x0, y0, x1, y1, H, R = -34, -40, 34, 40, 40, 34
    lay = lambda a, b, z0, z1, s: ashlar("stone", a, b, z0, z1, 10, 17, 4, s, WARM, bevel=1.6)
    side, end = around(x0, y0, x1, y1)[:2]
    walls(lay, x0, y0, x1, y1, 0, H, {0: hole((28, 50, 0, 30)), 1: hole((22, 46, 12, 32))})
    gables(lay, x0, y0, x1, y1, H, R, "y", 4)
    timbers(wood_, x0, y0, x1, y1, H, R, "y", 3.4, 9, 9, True)
    opening(*side, 28, 50, 0, 30, wood_, None, 4, 6)
    window(*end, 22, 46, 12, 32, wood_, (.4, .42, .5))
    for i, (a, u, w) in enumerate(pitch(x0, y0, x1, y1, H + 4, R, "y", 9, 9)):
        gone = (lambda s, t: t < .30 or (t < .64 and s > .55)) if i == 0 else None
        tiles(tile_, a, u, w, 9, 6, 2.6, [(1, 1, 1), (1.1, .9, .85), (.85, .85, .9)], lift=2.0, sag=1.2, skip=gone)
    if north:
        for y, e in ((y0 - 9, -1), (y1 + 9, 1)):
            heads(wood_, (x0 + x1) / 2, y, e, H + R + 6, 1.3)


def house(tribe, kind, frame_=False, seed=11):
    """Pieces of one of our buildings: {material: (verts, faces, tints)} in its own axes."""
    import four
    import kit
    keep = kit.stage.bpy
    kit.PILES.clear()
    kit.AT[:] = [Matrix.Identity(4)]
    kit.seed(seed)
    real, kit.material = kit.material, lambda name, *a, **k: BUILT.setdefault(name, a[0] if a else k["colors"]) and name
    four.material = kit.material
    try:
        four.common()
        dict(roman4=four.roman, viking4=four.viking, mayan4=four.mayan, trojan4=four.trojan)[tribe]()
        four.NOTES.clear()
        cottage(tribe) if kind == "cottage" else getattr(__import__(dict(store="stores4", gems="gems4", lab="labs4", ammo="powder4", vines="vines4")[kind]), tribe)(frame_)
    finally:
        kit.material = real
    out = {k: (np.array(p["v"], float), p["f"], np.array(p["tint"])[:, :3], p["smooth"]) for k, p in kit.PILES.items()}
    kit.PILES.clear()
    return out


def carve_house(parts, at, size, y, deep=26, lift=0.0, mat="relief", skip=("grass",), mirror=False, how=None, azimuth=45, elevation=42):
    """One of our buildings, seen as in the games, pressed flat; at = (x, sy) of the middle of its foot."""
    a, e = math.radians(azimuth), math.radians(elevation)
    right = np.array([math.cos(a), -math.sin(a), 0])
    back = np.array([-math.sin(a) * math.cos(e), -math.cos(a) * math.cos(e), math.sin(e)])
    up = np.cross(back, right)
    allv = np.concatenate([p[0] for k, p in parts.items() if k not in skip])
    x, z, w = allv @ right, allv @ up, allv @ back
    cx, z0, lo, hi = (x.min() + x.max()) / 2, z.min(), w.min(), w.max()
    m = -1 if mirror else 1
    for k, (v, f, tint, smooth_) in parts.items():
        if k in skip:
            continue
        d = lift + deep * (v @ back - lo) / (hi - lo)
        p = np.stack([at[0] + m * (v @ right - cx) * size, y - d, Z(at[1], y) + (v @ up - z0) * size / C], 1)
        f = [tuple(reversed(q)) for q in f] if mirror else f
        if (how or ("paint" if STATE["lit"] else "stone")) == "paint":
            c = BUILT[k][len(BUILT[k]) // 2]
            name = f"house-{k}"
            if name not in bpy.data.materials:
                paint(name, c, STATE["stone"], .05, .6, 1.25)
            o = mesh("house", p, f, name, soft=smooth_)
        else:
            o = mesh("house", p, f, mat, soft=smooth_)


# ---- picture ---------------------------------------------------------------------------------------------------------

def reset(size=(1920, 1080), lit=False, seed=7, team=(196, 26, 20)):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    SIZE[:] = size
    rnd.seed(seed)
    STATE.clear()
    STATE.update(lit=lit, team=team, stone=(214, 200, 176))
    RECTS.clear()


def light(travel=(.66, .50, -.74), sun=4.1, color=(1, .90, .72), sky=(.46, .58, .84), strength=.40, warm=(1.0, .78, .52), soft=1.6):
    l = bpy.data.lights.new("sun", "SUN")
    l.energy, l.angle, l.color = sun, math.radians(soft), color
    o = bpy.data.objects.new("sun", l)
    o.rotation_mode = "QUATERNION"
    o.rotation_quaternion = Vector(travel).to_track_quat("-Z", "Y")
    bpy.context.collection.objects.link(o)
    w = bpy.data.worlds.new("w")
    w.use_nodes = True
    t = w.node_tree
    n, k = t.nodes, t.links
    b = n["Background"]
    # sky above, warm ground below, a bright band in front so that metal has something to mirror
    co, sep, r = n.new("ShaderNodeTexCoord"), n.new("ShaderNodeSeparateXYZ"), n.new("ShaderNodeValToRGB")
    k.new(co.outputs["Generated"], sep.inputs[0])
    mr = n.new("ShaderNodeMapRange")
    mr.inputs[1].default_value, mr.inputs[2].default_value = -1, 1
    k.new(sep.outputs[2], mr.inputs[0])
    k.new(mr.outputs[0], r.inputs[0])
    e = r.color_ramp.elements
    e.new(.5), e.new(.6)
    for q, (p, c) in zip(e, ((0, tuple(v * .5 for v in warm)), (.47, tuple(v * .75 for v in warm)), (.62, (1.25, 1.18, 1.05)), (1, sky))):
        q.position, q.color = p, (*c, 1)
    k.new(r.outputs[0], b.inputs[0])
    b.inputs[1].default_value = strength
    bpy.context.scene.world = w


T0 = __import__("time").time()


def render(path, samples=48, scale=100, crop=None, threads=3, border=None):
    s = bpy.context.scene
    w, h = SIZE
    cam = bpy.data.cameras.new("cam")
    cam.type, cam.ortho_scale, cam.clip_end = "ORTHO", max(w, h), 9000
    o = bpy.data.objects.new("cam", cam)
    s.collection.objects.link(o)
    back, right = Vector((0, -C, S)), Vector((1, 0, 0))
    up = back.cross(right)
    m = Matrix((right, up, back)).transposed().to_4x4()
    m.translation = right * (w / 2) + up * (h / 2) + back * 3000
    o.matrix_world = m
    s.camera = o
    s.render.engine = "CYCLES"
    c = s.cycles
    c.device, c.samples, c.use_adaptive_sampling, c.adaptive_threshold = "CPU", samples, True, .03
    c.use_denoising, c.denoiser = True, "OPENIMAGEDENOISE"
    c.denoising_input_passes, c.denoising_prefilter = "RGB_ALBEDO_NORMAL", "FAST"
    c.max_bounces, c.diffuse_bounces, c.glossy_bounces, c.transmission_bounces, c.transparent_max_bounces = 2, 2, 1, 0, 4
    c.sample_clamp_indirect = 4
    s.render.film_transparent = True
    s.render.resolution_x, s.render.resolution_y, s.render.resolution_percentage = w, h, scale
    s.view_settings.view_transform = "Standard"
    s.view_settings.look = "None"
    s.render.image_settings.file_format, s.render.image_settings.color_mode = "PNG", "RGBA"
    s.render.threads_mode, s.render.threads = "FIXED", threads
    if border:  # (x0, y0, x1, y1) of the screen: only this part, the rest stays empty
        s.render.use_border, s.render.use_crop_to_border = True, False
        s.render.border_min_x, s.render.border_max_x = border[0] / w, border[2] / w
        s.render.border_min_y, s.render.border_max_y = 1 - border[3] / h, 1 - border[1] / h
    s.render.filepath = path
    print(f"SCENE built in {__import__('time').time() - T0:.1f} s, {sum(len(q.data.polygons) for q in bpy.data.objects if q.type == 'MESH')} faces", flush=True)
    if os.environ.get("NORENDER"):
        return
    bpy.ops.render.render(write_still=True)
    print(f"DONE after {__import__('time').time() - T0:.1f} s", flush=True)


def ground_shadow(y0, z=None, mat=None):
    """The ground as a catcher of shadows."""
    z = Z(SIZE[1], y0) if z is None else z
    n = 4000
    o = mesh("ground", [(-n, -n, z), (n, -n, z), (n, n, z), (-n, n, z)], [(0, 1, 2, 3)], mat or "stone", False)
    o.is_shadow_catcher = True
    return o
