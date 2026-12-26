# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""What every scene of the village needs: things built once and set down many times, our people, ground, water, trees,
camera and light. One unit is one pixel of a picture at scale 1; seen from 42 degrees, x to the right back, y to the
left back, as the buildings in art/buildings."""
import math
import os
import random
import sys
import bpy
import numpy as np
from mathutils import Matrix, Vector, noise

HERE = os.path.dirname(os.path.abspath(__file__))
ART = os.path.dirname(os.path.dirname(HERE))
sys.path[:0] = [HERE, ART + "/buildings", ART + "/people"]
import kit
import four
import stage
from kit import *
from four import *

V = Vector
E = math.radians(42)
RIGHT = V((math.sqrt(.5), -math.sqrt(.5), 0))
AWAY = V((math.sqrt(.5), math.sqrt(.5), 0))
FRONT = -AWAY


class View:
    """The picture: size in pixels and how many pixels a unit has. at(x, y) = place on the ground under a pixel."""
    def __init__(self, w, h, scale, more=(0, 0, 0, 0)):
        self.w, self.h, self.scale = w, h, scale
        self.more = more                                   # land beyond the page: left, top, right, bottom, in pixels
        self.W, self.H = w + more[0] + more[2], h + more[1] + more[3]

    def at(self, x, y, z=0.0):
        p = RIGHT * ((x - self.w / 2) / self.scale) + AWAY * ((self.h / 2 - y) / self.scale / math.sin(E))
        return V((p.x, p.y, z))

    def pixel(self, p):
        p = V(p)
        return (self.w / 2 + p.dot(RIGHT) * self.scale, self.h / 2 - (p.dot(AWAY) * math.sin(E) + p.z * math.cos(E)) * self.scale)

    def camera(self):
        cam = bpy.data.cameras.new("cam")
        cam.type, cam.ortho_scale, cam.clip_end = "ORTHO", max(self.W, self.H) / self.scale, 6000
        o = bpy.data.objects.new("cam", cam)
        bpy.context.scene.collection.objects.link(o)
        back = FRONT * math.cos(E) + UP * math.sin(E)
        m = Matrix((RIGHT, back.cross(RIGHT), back)).transposed().to_4x4()
        l, t, r_, u = self.more
        m.translation = back * 2500 + RIGHT * ((r_ - l) / 2 / self.scale) + back.cross(RIGHT) * ((t - u) / 2 / self.scale)
        o.matrix_world = m
        bpy.context.scene.camera = o


# ---- things that are built once --------------------------------------------------------------------------------------

THINGS = {}


def flush(col):
    """The piles of the kit become meshes in this collection."""
    for name, p in kit.PILES.items():
        if not p["v"]:
            continue
        me = bpy.data.meshes.new(name)
        me.from_pydata(p["v"], [], p["f"])
        me.polygons.foreach_set("use_smooth", p["smooth"])
        for key, kind, dim in (("local", "FLOAT_VECTOR", "vector"), ("tint", "FLOAT_COLOR", "color")):
            a = me.attributes.new(key, kind, "POINT")
            a.data.foreach_set(dim, np.array(p[key], np.float32).ravel())
        me.update()
        o = bpy.data.objects.new(name, me)
        col.objects.link(o)
        me.materials.append(kit.MATERIAL[name])
    kit.PILES.clear()


TRIBE = [None]


def tribe(f):
    if TRIBE[0] is not f:
        four.common()
        f()
        extra()
        TRIBE[0] = f


def extra():
    """Materials that the kit has not."""
    material("gilt", [(150, 92, 10), (236, 172, 40), (255, 232, 130)], (.2, .2, .2), 3, (.25, .75), .15, .3, .7, glow=.06, crevice=.6)
    material("lime", [(176, 166, 146), (232, 224, 206), (252, 247, 236)], (.12, .12, .12), 7, (.25, .6), .5)
    material("sand", [(150, 116, 62), (212, 176, 110), (240, 214, 154)], (.2, .2, .2), 6, (.3, .7), .5, crevice=.5)
    material("canvas", [(200, 186, 152), (240, 230, 204)], (.4, .4, .1), 4, (.3, .7), .4, crevice=.5)
    material("bronze", [(60, 36, 10), (150, 96, 34), (226, 172, 84)], (.25, .25, .25), 4, (.3, .7), .2, .35, .6, crevice=.8)
    material("reed", [(150, 96, 10), (236, 184, 44), (255, 236, 130)], (.4, .4, .12), 3, (.2, .65), 0, crevice=.8)
    material("needle", [(6, 34, 20), (18, 78, 40), (58, 134, 62)], (.3, .3, .3), 2, (.3, .7), 0, crevice=1.0)
    material("foliage", [(20, 60, 6), (62, 118, 18), (150, 186, 52)], (.3, .3, .3), 2, (.3, .7), 0, crevice=.9)
    material("turf", [(66, 104, 26), (124, 160, 48), (196, 206, 96)], (.3, .3, .3), 2, (.3, .7), 0, crevice=.35)
    material("trunk", [(40, 22, 10), (94, 58, 32), (150, 106, 66)], (.8, .8, .1), 6, (.3, .7), 1.0)
    material("lamp", [(255, 170, 60), (255, 220, 130)], (.3, .3, .3), 1, (.3, .7), 0, glow=LAMP[0], crevice=0)
    if LAMP[0] > 5:                                         # evening: windows lit
        material("glass", [(255, 150, 50), (255, 226, 150)], (.08, .08, .08), 2, (.3, .7), 0, .3, glow=3.2, crevice=.3)
    material("water", [(20, 92, 128), (60, 160, 190), (190, 236, 240)], (.2, .2, .2), 4, (.3, .75), .3, .12, crevice=.3)


LAMP = [2.2]


def thing(name, build, *args, who=four.roman, seed=11, **k):
    """A collection with what build() makes, once."""
    if name not in THINGS:
        kit.PILES.clear()
        kit.AT[:] = [Matrix.Identity(4)]
        kit.seed(seed)
        tribe(who)
        before = set(bpy.data.objects)
        col = bpy.data.collections.new(name)
        build(*args, **k)
        flush(col)
        for o in set(bpy.data.objects) - before - set(col.objects):
            for c in list(o.users_collection):
                c.objects.unlink(o)
            col.objects.link(o)
        THINGS[name] = col
    return THINGS[name]


def put(col, at_, turn=0, size=1.0, name=None, tilt=None):
    e = bpy.data.objects.new(name or col.name, None)
    e.instance_type, e.instance_collection = "COLLECTION", col
    m = Matrix.Translation(V(at_)) @ Matrix.Rotation(math.radians(turn), 4, "Z") @ Matrix.Scale(size, 4)
    if tilt:
        m = m @ Matrix.Rotation(math.radians(tilt), 4, V((1, 0, 0)))
    e.matrix_world = m
    bpy.context.scene.collection.objects.link(e)
    return e


# ---- our people, carts, ships: shapes of art/people with colours of their own ----------------------------------------

LOOK = {}


def look(key, d, team):
    c = d["color"]
    c = tuple(v * d.get("bright", 1) for v in team) if c == "team" else c
    k = (key, tuple(round(v) for v in c))
    if k in LOOK:
        return LOOK[k]
    m = bpy.data.materials.new("look-" + key)
    m.use_nodes = True
    n, l = m.node_tree.nodes, m.node_tree.links
    b = n["Principled BSDF"]
    b.inputs["Roughness"].default_value = d.get("rough", .5) if d.get("shine") else .85
    b.inputs["Specular IOR Level"].default_value = min(1, .25 + d.get("shine", 0) * 1.2)
    if d.get("shine", 0) > .4:
        b.inputs["Metallic"].default_value = .55
    lin = stage.linear([min(255, v) for v in c])
    vary = d.get("vary", .1)
    co, mp, ns, mr, mx = (n.new("ShaderNode" + q) for q in ("TexCoord", "Mapping", "TexNoise", "MapRange", "VectorMath"))
    mp.inputs["Scale"].default_value = d.get("grain", (.5, .5, .5))
    ns.inputs["Scale"].default_value, ns.inputs["Detail"].default_value = 1, 4
    l.new(co.outputs["Object"], mp.inputs[0])
    l.new(mp.outputs[0], ns.inputs["Vector"])
    mr.inputs["From Min"].default_value, mr.inputs["From Max"].default_value = .3, .7
    mr.inputs["To Min"].default_value, mr.inputs["To Max"].default_value = 1 - vary * 1.5, 1 + vary * 1.5
    l.new(ns.outputs["Fac"], mr.inputs["Value"])
    mx.operation = "SCALE"
    mx.inputs[0].default_value = lin[:3]
    l.new(mr.outputs[0], mx.inputs["Scale"])
    l.new(mx.outputs[0], b.inputs["Base Color"])
    if d.get("bump"):
        bp = n.new("ShaderNodeBump")
        bp.inputs["Strength"].default_value, bp.inputs["Distance"].default_value = d["bump"] * .6, .6
        l.new(ns.outputs["Fac"], bp.inputs["Height"])
        l.new(bp.outputs[0], b.inputs["Normal"])
    if d.get("glow"):
        b.inputs["Emission Color"].default_value = lin
        b.inputs["Emission Strength"].default_value = d["glow"]
    LOOK[k] = m
    return m


def shaped(name, shape, looks, team=(196, 34, 28)):
    """A mesh of a Shape of art/people."""
    me = bpy.data.meshes.new(name)
    me.from_pydata(np.concatenate(shape.verts).tolist(), [], shape.faces)
    for k in shape.names:
        me.materials.append(look(k, looks[k], team))
    me.polygons.foreach_set("material_index", shape.mats)
    me.polygons.foreach_set("use_smooth", shape.soft)
    me.update()
    return bpy.data.objects.new(name, me)


RED, BLUE, GREEN, YELLOW, PURPLE, WHITE = (200, 30, 26), (34, 74, 190), (40, 130, 50), (232, 176, 30), (120, 50, 150), (226, 222, 210)
FIGURES = {}


def man(kind, move, frame, at_, heading, team=RED, size=1.44):
    """One of our people. heading: degrees clockwise from the right of the picture, as the games count."""
    import people
    key = (kind, move, frame, team)
    if key not in FIGURES:
        shapes, looks, _ = people.build(kind, move, lambda n: [frame % n])
        s = next(q for q in shapes if q)
        FIGURES[key] = shaped(f"{kind}-{move}-{frame}", s, looks, team).data
    o = bpy.data.objects.new(kind, FIGURES[key])
    o.matrix_world = Matrix.Translation(V(at_)) @ Matrix.Rotation(-math.radians(heading + 45), 4, "Z") @ Matrix.Scale(size, 4)
    bpy.context.scene.collection.objects.link(o)
    return o


def posed(kind, key, pose_, at_, heading, team=RED, size=1.44, extra_=None, looks=None):
    """One of our people in a pose of its own: pose_(build) -> pose."""
    import people
    from figure import Body, Shape
    k = (kind, key, team, bool(looks))
    if k not in FIGURES:
        f = people.F[kind]
        s = Shape()
        x = dict(load=None, t=None, plank=False)
        x.update(extra_ or {})
        f["dress"](s, Body(f["build"], pose_(f["build"])), x)
        FIGURES[k] = shaped(f"{kind}-{key}", s, {n: looks for n in f["looks"]} if looks else f["looks"], team).data
    o = bpy.data.objects.new(kind, FIGURES[k])
    o.matrix_world = Matrix.Translation(V(at_)) @ Matrix.Rotation(-math.radians(heading + 45), 4, "Z") @ Matrix.Scale(size, 4)
    bpy.context.scene.collection.objects.link(o)
    return o


def seated(b, **more):
    from moves import stand
    g = stand(b, handL=(6.4, 3.0, -4.6), handR=(6.6, -3.0, -4.2))
    g.update(root=(0, 0, -7.4), footL=(7.2, 3.4, 0, 0, 8), footR=(6.6, -3.4, 0, 0, -8), lean=4)
    g.update(more)
    return g


def custom(key, build_, at_, heading, looks, team=RED, size=1.44):
    """A shape made by build_(shape)."""
    from figure import Shape
    if key not in FIGURES:
        s = Shape()
        build_(s)
        FIGURES[key] = shaped(str(key), s, looks, team).data
    o = bpy.data.objects.new(str(key), FIGURES[key])
    o.matrix_world = Matrix.Translation(V(at_)) @ Matrix.Rotation(-math.radians(heading + 45), 4, "Z") @ Matrix.Scale(size, 4)
    bpy.context.scene.collection.objects.link(o)
    return o


# ---- ground ----------------------------------------------------------------------------------------------------------

def smooth(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def line_points(pts, step=6):
    """A soft line through the points (pixels)."""
    p = [np.array(q, float) for q in pts]
    p = [2 * p[0] - p[1]] + p + [2 * p[-1] - p[-2]]
    out = []
    for i in range(len(p) - 3):
        a, b, c, d = p[i:i + 4]
        m = max(2, int(np.linalg.norm(c - b) / step))
        for t in np.arange(m) / m:
            out.append(.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t ** 3))
    out.append(p[-2])
    return np.array(out)


def far_from(points, X, Y, squash):
    """Distance of every place to the nearest of the points; heights of the picture count more, as one looks aslant."""
    d = np.full(X.shape, 1e9)
    for i in range(0, len(points), 40):
        q = points[i:i + 40]
        d = np.minimum(d, np.hypot(X[..., None] - q[:, 0], (Y[..., None] - q[:, 1]) / squash).min(-1))
    return d


def fractal(X, Y, scale, seed=0, octaves=4):
    """Noise without a loop over the points: value noise."""
    rng = np.random.RandomState(seed)
    out, amp, total = np.zeros(X.shape), 1.0, 0
    for _ in range(octaves):
        g = rng.rand(64, 64)
        x, y = X / scale % 64, Y / scale % 64
        i, j = x.astype(int) % 64, y.astype(int) % 64
        fx, fy = x - np.floor(x), y - np.floor(y)
        fx, fy = fx * fx * (3 - 2 * fx), fy * fy * (3 - 2 * fy)
        a = g[i, j] * (1 - fx) + g[(i + 1) % 64, j] * fx
        b = g[i, (j + 1) % 64] * (1 - fx) + g[(i + 1) % 64, (j + 1) % 64] * fx
        out += amp * (a * (1 - fy) + b * fy)
        total += amp
        amp, scale = amp * .5, scale / 2.03
    return out / total


class Land:
    """roads: [(points in pixels, width in units)], yards: [(x, y, rx, ry)] worn earth, shore: function(X, Y) -> units into the
    sea (negative on land), hills: [(x, y, rx, ry, high)], mounds: the same, but green and flat on top."""
    def __init__(self, view, roads=(), yards=(), shore=None, hills=(), step=2.6, margin=70, colors=None, snow=0, mounds=()):
        self.view = view
        s = view.scale
        l, t, r_, u = (q / s for q in view.more)
        xs = np.arange(-margin - l, view.w / s + margin + r_, step)
        ys = np.arange(-margin - t, view.h / s + margin * 2.4 + u, step * .75)
        X, Y = np.meshgrid(xs, ys)                      # units of the picture
        self.xs, self.ys = xs, ys
        road = np.zeros(X.shape)
        wob = (fractal(X, Y, 14, 5) - .5) * 9
        for pts, wide in roads:
            q = line_points(np.array(pts, float) / s, 3)
            road = np.maximum(road, 1 - smooth(wide * .36, wide * .74, far_from(q, X, Y, math.sin(E)) + wob))
        for x, y, rx, ry in yards:
            d = np.hypot((X - x / s) / (rx / s), (Y - y / s) / (ry / s))
            road = np.maximum(road, 1 - smooth(.72, 1.05, d + wob * .02))
        sea = shore(X * s, Y * s) / s + wob * 1.2 if shore else np.full(X.shape, -99.0)
        sand = smooth(-34, -14, sea + wob)
        H = (fractal(X, Y / math.sin(E), 90, 3) - .5) * 5 - .8
        for hx, hy, rx, ry, high in hills:
            d = np.hypot((X - hx / s) / (rx / s), (Y - hy / s) / (ry / s))
            k = np.clip(1 - d, 0, 1)
            H += high * k ** 1.15 * (.62 + .76 * fractal(X, Y, 34, 9, 5))
        rockiness = smooth(9, 26, H)
        for hx, hy, rx, ry, high in mounds:
            H += high * smooth(1, .42, np.hypot((X - hx / s) / (rx / s), (Y - hy / s) / (ry / s)))
        H -= road * .9
        H = np.where(sea > -30, H * smooth(30, 8, -(-sea)) if False else H * (1 - smooth(-34, -8, sea)) - 1.0 - smooth(-14, 40, sea) * 26, H)
        self.X, self.Y, self.H, self.road, self.sea, self.sand, self.rock = X, Y, H, road, sea, sand, rockiness
        self.taken = []
        n, m = X.shape
        P = np.empty((n * m, 3))
        dx, dy = X.ravel() - view.w / s / 2, view.h / s / 2 - Y.ravel()
        P[:, 0] = RIGHT.x * dx + AWAY.x * dy / math.sin(E)
        P[:, 1] = RIGHT.y * dx + AWAY.y * dy / math.sin(E)
        P[:, 2] = H.ravel()
        idx = np.arange(n * m).reshape(n, m)
        f = np.stack([idx[:-1, :-1], idx[1:, :-1], idx[1:, 1:], idx[:-1, 1:]], -1).reshape(-1, 4)
        o = self.surface("ground", P, f, dict(road=road, sand=sand, rock=rockiness))
        o.data.materials.append(ground_material(colors, snow))
        if shore:
            W = P.copy()
            W[:, 2] = -5
            keep = (sea.ravel()[f] > -30).any(1)
            o = self.surface("sea", W, f[keep], dict(deep=np.clip(sea / 150, -1, 1)))
            o.data.materials.append(water_material())

    def surface(self, name, P, f, fields):
        me = bpy.data.meshes.new(name)
        me.vertices.add(len(P))
        me.vertices.foreach_set("co", P.astype(np.float32).ravel())
        me.loops.add(len(f) * 4)
        me.loops.foreach_set("vertex_index", f.astype(np.int32).ravel())
        me.polygons.add(len(f))
        me.polygons.foreach_set("loop_start", np.arange(0, len(f) * 4, 4, dtype=np.int32))
        me.polygons.foreach_set("use_smooth", np.ones(len(f), bool))
        me.update(calc_edges=True)
        for k, v in fields.items():
            a = me.attributes.new(k, "FLOAT", "POINT")
            a.data.foreach_set("value", v.astype(np.float32).ravel())
        o = bpy.data.objects.new(name, me)
        bpy.context.scene.collection.objects.link(o)
        return o

    def look_up(self, field, x, y):
        """A field at pixels x, y."""
        s = self.view.scale
        i = np.clip(((np.asarray(x) / s - self.xs[0]) / (self.xs[1] - self.xs[0])).astype(int), 0, len(self.xs) - 1)
        j = np.clip(((np.asarray(y) / s - self.ys[0]) / (self.ys[1] - self.ys[0])).astype(int), 0, len(self.ys) - 1)
        return field[j, i]

    def at(self, x, y):
        """The place on the ground that is drawn at the pixel, about."""
        p = self.view.at(x, y)
        p.z = float(self.look_up(self.H, x, y))
        return p

    def keep_free(self, x, y, rx, ry):
        self.taken.append((x, y, rx, ry))

    def free(self, x, y, room=1.0):
        return not any(((x - a) / (b * room)) ** 2 + ((y - c) / (d * room)) ** 2 < 1 for a, c, b, d in ((q[0], q[1], q[2], q[3]) for q in self.taken))

    def scatter(self, cols, count, seed, road=.15, sand=.2, room=1.0, sizes=(.8, 1.2), rock_=.5, near=None, where=None, tilt=False):
        rng = random.Random(seed)
        done = 0
        for _ in range(count * 6):
            if done >= count:
                break
            if near:
                cx, cy, r_ = rng.choice(near)
                a, q = rng.random() * 6.283, math.sqrt(rng.random()) * r_
                x, y = cx + math.cos(a) * q, cy + math.sin(a) * q * .67
            else:
                l, t, r_, u = self.view.more
                x, y = rng.uniform(-60 - l, self.view.w + 60 + r_), rng.uniform(-40 - t, self.view.h + 120 + u)
            if where and not where(x, y):
                continue
            if self.look_up(self.road, x, y) > road or self.look_up(self.sand, x, y) > sand or self.look_up(self.rock, x, y) > rock_ or not self.free(x, y, room):
                continue
            put(rng.choice(cols), self.at(x, y), rng.random() * 360, rng.uniform(*sizes))
            done += 1


def _node(n, kind, **k):
    q = n.new("ShaderNode" + kind)
    for a, b in k.items():
        setattr(q, a, b)
    return q


def ground_material(colors=None, snow=0):
    c = dict(grass=[(34, 66, 14), (74, 116, 26), (118, 150, 40), (170, 176, 66)], earth=[(74, 48, 24), (136, 96, 52), (186, 144, 90)],
             sand=[(176, 138, 78), (222, 188, 124), (246, 222, 166)], rock=[(52, 50, 48), (112, 108, 100), (178, 172, 160)])
    c.update(colors or {})
    m = bpy.data.materials.new("ground")
    m.use_nodes = True
    n, l = m.node_tree.nodes, m.node_tree.links
    b = n["Principled BSDF"]
    b.inputs["Roughness"].default_value, b.inputs["Specular IOR Level"].default_value = .95, .1
    geo = _node(n, "NewGeometry")

    def noise_(scale, detail=5, rough=.6, stretch=None):
        t = _node(n, "TexNoise")
        t.inputs["Scale"].default_value, t.inputs["Detail"].default_value, t.inputs["Roughness"].default_value = scale, detail, rough
        if stretch:
            mp = _node(n, "Mapping")
            mp.inputs["Scale"].default_value = stretch
            mp.inputs["Rotation"].default_value = (0, 0, math.radians(20))
            l.new(geo.outputs["Position"], mp.inputs["Vector"])
            l.new(mp.outputs[0], t.inputs["Vector"])
        else:
            l.new(geo.outputs["Position"], t.inputs["Vector"])
        return t.outputs["Fac"]

    def ramp(fac, cols, lo=.3, hi=.7):
        q = _node(n, "ValToRGB")
        e = q.color_ramp.elements
        while len(e) < len(cols):
            e.new(.5)
        for i, k in enumerate(cols):
            e[i].position = lo + (hi - lo) * i / (len(cols) - 1)
            e[i].color = stage.linear(k)
        l.new(fac, q.inputs["Fac"])
        return q.outputs[0]

    def mixed(f, a, d):
        q = _node(n, "Mix", data_type="RGBA")
        l.new(f, q.inputs["Factor"])
        l.new(a, q.inputs["A"])
        l.new(d, q.inputs["B"])
        return q.outputs["Result"]

    def field(name, by=.35, lo=.35, hi=.65, tex=None):
        a = _node(n, "Attribute", attribute_name=name)
        ad = _node(n, "Math", operation="MULTIPLY_ADD")
        ad.inputs[1].default_value = by
        l.new(tex, ad.inputs[0])
        l.new(a.outputs["Fac"], ad.inputs[2])
        mr = _node(n, "MapRange")
        mr.inputs["From Min"].default_value, mr.inputs["From Max"].default_value = lo + by / 2, hi + by / 2
        l.new(ad.outputs[0], mr.inputs["Value"])
        return mr.outputs[0]

    fine, broad, mid = noise_(.32, 6, .7), noise_(.011, 3), noise_(.07, 5, .65)
    mixf = _node(n, "Math", operation="MULTIPLY_ADD")
    mixf.inputs[1].default_value = .55
    l.new(fine, mixf.inputs[0])
    half = _node(n, "Math", operation="MULTIPLY")
    half.inputs[1].default_value = .5
    l.new(mid, half.inputs[0])
    half2 = _node(n, "Math", operation="MULTIPLY_ADD")
    half2.inputs[1].default_value = .55
    l.new(broad, half2.inputs[0])
    sub = _node(n, "Math", operation="SUBTRACT")
    sub.inputs[1].default_value = .30
    l.new(half.outputs[0], sub.inputs[0])
    l.new(sub.outputs[0], half2.inputs[2])
    l.new(half2.outputs[0], mixf.inputs[2])
    col = ramp(mixf.outputs[0], c["grass"], .34, .78)
    pebble = noise_(.5, 6, .75)
    col = mixed(field("road", .5, .3, .62, fine), col, ramp(pebble, c["earth"], .32, .68))
    col = mixed(field("sand", .4, .3, .6, fine), col, ramp(pebble, c["sand"], .3, .7))
    col = mixed(field("rock", .6, .3, .55, mid), col, ramp(noise_(.12, 8, .72), c["rock"], .3, .7))
    l.new(col, b.inputs["Base Color"])
    bp = _node(n, "Bump")
    bp.inputs["Strength"].default_value, bp.inputs["Distance"].default_value = .7, 2.2
    l.new(noise_(.22, 8, .7), bp.inputs["Height"])
    l.new(bp.outputs[0], b.inputs["Normal"])
    return m


def water_material():
    m = bpy.data.materials.new("sea")
    m.use_nodes = True
    n, l = m.node_tree.nodes, m.node_tree.links
    b = n["Principled BSDF"]
    b.inputs["Roughness"].default_value = .12
    b.inputs["Specular IOR Level"].default_value = .5
    geo = _node(n, "NewGeometry")
    a = _node(n, "Attribute", attribute_name="deep")
    wob = _node(n, "TexNoise")
    wob.inputs["Scale"].default_value, wob.inputs["Detail"].default_value = .05, 5
    l.new(geo.outputs["Position"], wob.inputs["Vector"])
    ad = _node(n, "Math", operation="MULTIPLY_ADD")
    ad.inputs[1].default_value = .22
    l.new(wob.outputs["Fac"], ad.inputs[0])
    l.new(a.outputs["Fac"], ad.inputs[2])
    rp = _node(n, "ValToRGB")
    e = rp.color_ramp.elements
    stops = [(.02, (232, 246, 240)), (.075, (160, 224, 212)), (.12, (92, 200, 200)), (.3, (40, 158, 184)), (.6, (24, 116, 156)), (1.0, (18, 84, 130))]
    while len(e) < len(stops):
        e.new(.5)
    for i, (p, c) in enumerate(stops):
        e[i].position, e[i].color = p, stage.linear(c)
    l.new(ad.outputs[0], rp.inputs["Fac"])
    l.new(rp.outputs[0], b.inputs["Base Color"])
    mp = _node(n, "Mapping")
    mp.inputs["Scale"].default_value, mp.inputs["Rotation"].default_value = (.05, .13, 1), (0, 0, math.radians(38))
    l.new(geo.outputs["Position"], mp.inputs["Vector"])
    w = _node(n, "TexNoise")
    w.inputs["Scale"].default_value, w.inputs["Detail"].default_value, w.inputs["Roughness"].default_value = 1, 5, .55
    l.new(mp.outputs[0], w.inputs["Vector"])
    bp = _node(n, "Bump")
    bp.inputs["Strength"].default_value, bp.inputs["Distance"].default_value = .8, 9
    l.new(w.outputs["Fac"], bp.inputs["Height"])
    l.new(bp.outputs[0], b.inputs["Normal"])
    # shallow water is clear
    al = _node(n, "MapRange")
    al.inputs["From Min"].default_value, al.inputs["From Max"].default_value = .0, .16
    al.inputs["To Min"].default_value, al.inputs["To Max"].default_value = .0, .94
    l.new(ad.outputs[0], al.inputs["Value"])
    l.new(al.outputs[0], b.inputs["Alpha"])
    return m


# ---- plants ----------------------------------------------------------------------------------------------------------

GREENS = [(1, 1, 1), (.8, .9, .8), (1.15, 1.1, .8), (.9, 1.05, .7), (1.25, 1.2, .8)]


def tuft(count=26, spread=11, high=6):
    for _ in range(count):
        a, q = r(0, 6.283), spread * math.sqrt(rnd.random())
        p = V((math.cos(a) * q, math.sin(a) * q, -.4))
        w = r(0, 6.283)
        blade("turf", p, V((math.cos(w) * r(.2, .6), math.sin(w) * r(.2, .6), 1)) * high * r(.55, 1.15), r(.8, 1.4), V((-.5, -.5, .7)), .4, tint=rnd.choice(GREENS), vary=.3)


def flower(color, count=7, spread=7):
    tuft(8, spread * .8, 5)
    for _ in range(count):
        a, q = r(0, 6.283), spread * math.sqrt(rnd.random())
        p = V((math.cos(a) * q, math.sin(a) * q, r(3.4, 6)))
        leaves("cloth", [p + V((r(-.7, .7), r(-.7, .7), r(-.3, .3))) for _ in range(5)], 2.5, [color, mix(color, (1, 1, 1), .25)], (-.4, -.4, .9))


def fir(high=78, wide=21, rows=11):
    tube("trunk", ((0, 0, -2), (0, 0, high * .5), (0, 0, high * .96)), [2.7, 1.9, .5], 7)
    for i in range(rows):
        t = i / (rows - 1)
        z, q = high * (.13 + .84 * t), wide * (1 - t) ** .8 + 1.4
        n = max(5, int(15 * (1 - t * .7)))
        for k in range(n):
            w = 360 * (k + r(-.3, .3)) / n + i * 40
            o, s = polar(w), polar(w + 90)
            L = q * r(.84, 1.14)
            droop = V((0, 0, -L * r(.42, .6)))
            a, b = V((0, 0, z + 3)), o * L + V((0, 0, z)) + droop
            for m in range(7):                          # twigs on both sides of a bough
                p = a.lerp(b, .22 + .78 * m / 6)
                for e in (-1, 1):
                    d = (o * .85 + s * e * .75 + V((0, 0, -.55))) * L * .34 * (1 - .45 * m / 6)
                    blade("needle", p, d, r(2.4, 3.6), V((-.4, -.4, .8)), .3, tint=rnd.choice(GREENS), vary=.32)
            blade("needle", a.lerp(b, .4), (b - a) * .68, 4, V((-.4, -.4, .8)), .2, tint=rnd.choice(GREENS), vary=.3)


def oak(high=62, crown=26, tints=GREENS, blossoms=None, leafy=1500):
    tube("trunk", ((0, 0, -2), (r(-2, 2), r(-2, 2), high * .3), (r(-4, 4), r(-4, 4), high * .62)), [4.4, 3.2, 2], 8)
    clouds = []
    for i in range(9):
        w, q = i * 137.5, crown * .62 * math.sqrt(i / 8.5)
        c = polar(w, q, high * .66 + r(-6, 8) - q * .25)
        clouds.append((c, crown * r(.38, .56)))
        tube("trunk", ((0, 0, high * .36), c * .5 + V((0, 0, high * .3)), c), [2.2, 1.4, .7], 6)
    for c, s in clouds:
        rock("foliage", c, (s * .8, s * .8, s * .7), 1, .3, tint=(.4, .45, .4), vary=0)
        pts = []
        for _ in range(leafy // 9):
            d = V((r(-1, 1), r(-1, 1), r(-.5, 1)))
            pts.append(c + d.normalized() * s * r(.86, 1.12))
        leaves("foliage", pts, 4.6, tints)
        if blossoms:
            leaves("cloth", rnd.sample(pts, len(pts) // 3), 3.8, blossoms)


def bush(size=9, blossoms=None):
    pts = []
    for _ in range(130):
        d = V((r(-1, 1), r(-1, 1), r(0, 1))).normalized()
        pts.append(V((d.x * size, d.y * size, d.z * size * .9 + 1)) * r(.85, 1.1))
    rock("foliage", (0, 0, size * .3), (size * .8, size * .8, size * .7), 1, .2, tint=(.35, .4, .35), vary=0)
    leaves("foliage", pts, 4, GREENS)
    if blossoms:
        leaves("cloth", rnd.sample(pts, 36), 3, blossoms)


def pebbles(n=5, size=3):
    for _ in range(n):
        rock("stone", (r(-7, 7), r(-7, 7), 0), (size * r(.5, 1.2), size * r(.5, 1), size * r(.4, .8)), .72, .35, tint=rnd.choice(GREY))


def crag(size=16, n=6):
    for i in range(n):
        s = size * r(.5, 1.1)
        rock("stone", (r(-1, 1) * size * .8, r(-1, 1) * size * .8, s * .4), (s * .7, s * .6, s * r(.7, 1.3)), .62, .5, tint=mix(rnd.choice(GREY), (1.1, 1.08, 1), .5), smooth=False, fine=3)


def plants():
    return dict(tufts=[thing(f"tuft{i}", tuft, r(20, 32), seed=i + 1) if False else thing(f"tuft{i}", tuft, 26, 11, 5 + i % 3, seed=i + 1) for i in range(6)],
                flowers=[thing(f"flower{i}", flower, c, seed=20 + i) for i, c in enumerate(((1, 1, 1), (.75, .45, .95), (1, .82, .2), (.95, .3, .35)))],
                firs=[thing(f"fir{i}", fir, h, w, n, seed=30 + i) for i, (h, w, n) in enumerate(((84, 22, 12), (68, 20, 10), (98, 24, 13)))],
                oaks=[thing(f"oak{i}", oak, h, w, seed=40 + i) for i, (h, w) in enumerate(((62, 27), (54, 23)))],
                bushes=[thing(f"bush{i}", bush, s, b, seed=50 + i) for i, (s, b) in enumerate(((9, None), (7, None), (8, [(1, .5, .6), (1, .8, .85)])))],
                pebbles=[thing(f"pebbles{i}", pebbles, 5, 2.6 + i, seed=60 + i) for i in range(3)],
                crags=[thing(f"crag{i}", crag, 13 + 5 * i, 5 + i, seed=70 + i) for i in range(3)])


# ---- light and picture -----------------------------------------------------------------------------------------------

DAY = dict(travel=(.80, -.56, -1.0), sun=4.6, sun_color=(1, .93, .80), sky=.62, sky_color=(.70, .82, 1.0), soft=2.5)
EVENING = dict(travel=(.95, -.62, -.62), sun=3.6, sun_color=(1, .60, .30), sky=.55, sky_color=(.40, .48, .95), soft=3)


def light(travel, sun, sun_color, sky, sky_color, soft):
    q = bpy.data.lights.new("sun", "SUN")
    q.energy, q.angle, q.color = sun, math.radians(soft), sun_color
    o = bpy.data.objects.new("sun", q)
    o.rotation_mode = "QUATERNION"
    o.rotation_quaternion = V(travel).to_track_quat("-Z", "Y")
    bpy.context.scene.collection.objects.link(o)
    w = bpy.data.worlds.new("w")
    w.use_nodes = True
    w.node_tree.nodes["Background"].inputs[0].default_value = (*sky_color, 1)
    w.node_tree.nodes["Background"].inputs[1].default_value = sky
    bpy.context.scene.world = w


def lamp(at_, power=3000, color=(1, .62, .25), size=4):
    q = bpy.data.lights.new("lamp", "POINT")
    q.energy, q.color, q.shadow_soft_size = power, color, size
    o = bpy.data.objects.new("lamp", q)
    o.location = at_
    bpy.context.scene.collection.objects.link(o)


def depth(path, v):
    """How near every pixel is: units towards the eye from the middle of the ground, as a numpy file."""
    s = bpy.context.scene
    render(path + "-tmp.png", v.W, v.H, 1, 2)               # sets everything up
    os.remove(path + "-tmp.png")
    s.render.resolution_percentage = 100
    bpy.context.view_layer.use_pass_z = True
    s.cycles.use_denoising = False
    s.use_nodes = True
    t = s.node_tree
    t.nodes.clear()
    l = t.nodes.new("CompositorNodeRLayers")
    c = t.nodes.new("CompositorNodeComposite")
    t.links.new(l.outputs["Depth"], c.inputs["Image"])
    s.render.image_settings.file_format, s.render.image_settings.color_depth = "OPEN_EXR", "32"
    s.render.filepath = path + ".exr"
    bpy.ops.render.render(write_still=True)
    i = bpy.data.images.load(path + ".exr")
    a = np.empty(v.W * v.H * 4, np.float32)
    i.pixels.foreach_get(a)
    a = a.reshape(v.H, v.W, 4)[::-1, :, 0]
    np.save(path + ".npy", (2500 - a).astype(np.float32))
    os.remove(path + ".exr")
    print("depth", (2500 - a).min(), (2500 - a).max(), flush=True)


def render(path, w, h, samples=48, percent=100, transparent=False, border=None, look_="AgX - Punchy"):
    s = bpy.context.scene
    s.render.engine = "CYCLES"
    c = s.cycles
    c.device, c.samples = "CPU", samples
    c.use_adaptive_sampling, c.adaptive_threshold = True, .04
    c.use_denoising, c.denoiser = True, "OPENIMAGEDENOISE"
    c.denoising_input_passes, c.denoising_prefilter = "RGB_ALBEDO_NORMAL", "FAST"
    c.max_bounces, c.diffuse_bounces, c.glossy_bounces, c.transparent_max_bounces = 4, 2, 2, 8
    c.caustics_reflective = c.caustics_refractive = False
    s.render.film_transparent = transparent
    s.render.resolution_x, s.render.resolution_y, s.render.resolution_percentage = w, h, percent
    s.view_settings.view_transform = "Standard"
    s.render.image_settings.file_format = "PNG"
    s.render.image_settings.color_mode = "RGBA" if transparent else "RGB"
    s.render.threads_mode, s.render.threads = "FIXED", 3
    s.render.use_persistent_data = False
    if border:
        s.render.use_border, s.render.use_crop_to_border = True, True
        s.render.border_min_x, s.render.border_max_x = border[0] / w, border[2] / w
        s.render.border_min_y, s.render.border_max_y = 1 - border[3] / h, 1 - border[1] / h
    s.render.filepath = path
    bpy.ops.render.render(write_still=True)


def fresh():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    stage.MATS.clear(); kit.PILES.clear(); kit.MATERIAL.clear(); THINGS.clear(); LOOK.clear(); FIGURES.clear()
    TRIBE[0] = None
