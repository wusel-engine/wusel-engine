# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The carpenter's kit: hewn beams, boards, pegs, iron, rope, chains, lantern, settlers. One unit is one pixel of the
picture; x to the right, z up, y away from the eye. The camera looks a little down (TILT), so beams show their tops."""
import math
import os
import random
import sys
import bpy
import numpy as np
from mathutils import Matrix, Vector, noise

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "..", "people"))  # the figures
TILT = math.radians(16)
CT, ST = math.cos(TILT), math.sin(TILT)
rnd = random.Random(11)
W, H = 1920, 1080
MATS = {}


def P(x, y, depth=0.0):
    """The point of the world that is seen at pixel (x, y) and lies `depth` behind the front."""
    return Vector((x, depth, ((H - y) - depth * ST) / CT))


def lin(c):
    return tuple(((v / 255) / 12.92 if v <= 10 else ((v / 255 + .055) / 1.055) ** 2.4) for v in c[:3]) + (1,)


def reset(w, h, percent, samples):
    global W, H
    W, H = w, h
    bpy.ops.wm.read_factory_settings(use_empty=True)
    MATS.clear()
    s = bpy.context.scene
    s.render.engine, s.cycles.device, s.cycles.samples = "CYCLES", "CPU", samples
    s.cycles.use_denoising, s.cycles.denoiser = True, "OPENIMAGEDENOISE"
    s.cycles.max_bounces, s.cycles.diffuse_bounces, s.cycles.glossy_bounces = 4, 2, 2
    s.cycles.use_adaptive_sampling, s.cycles.adaptive_threshold = True, .04
    s.cycles.sample_clamp_indirect = 4
    s.render.film_transparent = True
    s.view_settings.view_transform = "Standard"
    s.render.resolution_x, s.render.resolution_y, s.render.resolution_percentage = w, h, percent
    s.render.image_settings.file_format, s.render.image_settings.color_mode = "PNG", "RGBA"
    s.render.image_settings.color_depth = "8"
    s.render.threads_mode, s.render.threads = "FIXED", 3
    cam = bpy.data.cameras.new("cam")
    cam.type, cam.ortho_scale, cam.clip_end = "ORTHO", max(w, h), 20000
    o = bpy.data.objects.new("cam", cam)
    s.collection.objects.link(o)
    right, up, back = Vector((1, 0, 0)), Vector((0, ST, CT)), Vector((0, -CT, ST))
    m = Matrix((right, up, back)).transposed().to_4x4()
    m.translation = right * (w / 2) + up * (h / 2) + back * 5000
    o.matrix_world = m
    s.camera = o


def light(sun=4.2, color=(1.0, .90, .74), sky=1.0, travel=(.56, .62, -.78), soft=2.5, top=(.50, .62, .86), side=(.95, .88, .74), low=(.13, .14, .08)):
    l = bpy.data.lights.new("sun", "SUN")
    l.energy, l.color, l.angle = sun, color, math.radians(soft)
    o = bpy.data.objects.new("sun", l)
    o.rotation_mode = "QUATERNION"
    o.rotation_quaternion = Vector(travel).to_track_quat("-Z", "Y")
    bpy.context.scene.collection.objects.link(o)
    w = bpy.data.worlds.new("w")
    w.use_nodes = True
    n, k = w.node_tree.nodes, w.node_tree.links
    co, sep, r = n.new("ShaderNodeTexCoord"), n.new("ShaderNodeSeparateXYZ"), n.new("ShaderNodeValToRGB")
    mr = n.new("ShaderNodeMapRange")
    mr.inputs["From Min"].default_value, mr.inputs["From Max"].default_value = -1, 1
    k.new(co.outputs["Generated"], sep.inputs[0])
    k.new(sep.outputs["Z"], mr.inputs["Value"])
    k.new(mr.outputs[0], r.inputs["Fac"])
    e = r.color_ramp.elements
    e[0].position, e[0].color = .30, (*low, 1)
    e[1].position, e[1].color = 1, (*top, 1)
    a = e.new(.52)
    a.color = (*side, 1)
    a = e.new(.66)
    a.color = (*top, 1)
    k.new(r.outputs[0], n["Background"].inputs[0])
    n["Background"].inputs[1].default_value = sky
    bpy.context.scene.world = w


def lamp(at, power, color=(1, .62, .26), size=10):
    l = bpy.data.lights.new("lamp", "POINT")
    l.energy, l.color, l.shadow_soft_size = power, color, size
    o = bpy.data.objects.new("lamp", l)
    o.location = at
    bpy.context.scene.collection.objects.link(o)
    return o


# --- materials

def image(name, data=False):
    i = bpy.data.images.load(os.path.join(HERE, "tex", name), check_existing=True)
    if data:
        i.colorspace_settings.name = "Non-Color"
    return i


class Nodes:
    def __init__(self, name):
        self.m = bpy.data.materials.new(name)
        self.m.use_nodes = True
        self.n, self.l = self.m.node_tree.nodes, self.m.node_tree.links
        self.b = self.n["Principled BSDF"]

    def add(self, kind, **more):
        a = self.n.new("ShaderNode" + kind)
        for k, v in more.items():
            setattr(a, k, v)
        return a

    def link(self, a, b):
        self.l.new(a, b)

    def math(self, op, a, b=None, clamp=False):
        q = self.add("Math", operation=op, use_clamp=clamp)
        for i, v in enumerate((a, b)):
            if v is None:
                continue
            if hasattr(v, "links"):
                self.link(v, q.inputs[i])
            else:
                q.inputs[i].default_value = v
        return q.outputs[0]

    def range(self, v, a, b, c, d):
        q = self.add("MapRange")
        self.link(v, q.inputs["Value"])
        for k, x in zip(("From Min", "From Max", "To Min", "To Max"), (a, b, c, d)):
            q.inputs[k].default_value = x
        return q.outputs[0]

    def mix(self, f, a, b, mode="MIX"):
        q = self.add("Mix", data_type="RGBA", blend_type=mode)
        for i, v in ((0, f), (6, a), (7, b)):
            if hasattr(v, "links"):
                self.link(v, q.inputs[i])
            else:
                q.inputs[i].default_value = v
        return q.outputs[2]

    def edge(self, radius=5, samples=2):
        """1 on outer edges."""
        bv = self.add("Bevel", samples=samples)
        bv.inputs["Radius"].default_value = radius
        g = self.add("NewGeometry")
        d = self.add("VectorMath", operation="DOT_PRODUCT")
        self.link(bv.outputs[0], d.inputs[0])
        self.link(g.outputs["Normal"], d.inputs[1])
        return self.range(d.outputs["Value"], .985, .80, 0, 1)

    def dirt(self, dist=26, samples=2):
        ao = self.add("AmbientOcclusion", samples=samples)
        ao.inputs["Distance"].default_value = dist
        return self.range(ao.outputs["AO"], .25, .95, 0, 1)


def wood(name, tex, size=700, turned=False, tint=(255, 255, 255), sat=1.0, val=1.0, contrast=1.0, rough=.72, bump=1.0, vary=.16, edge=.5, edgecol=(214, 186, 146), dirt=.55, paint=None, worn=.35, dirtcol=(30, 20, 12)):
    """tex: a CC0 picture; size: how many pixels one tile covers; paint: a colour that has come off where the wood is worn."""
    if name in MATS:
        return MATS[name]
    q = Nodes(name)
    uv = q.add("UVMap")
    mp = q.add("Mapping")
    mp.inputs["Scale"].default_value = (1 / size,) * 3
    if turned:
        mp.inputs["Rotation"].default_value = (0, 0, math.pi / 2)
    q.link(uv.outputs[0], mp.inputs[0])
    d = q.add("TexImage", image=image(tex + "_diff_2k.jpg"))
    q.link(mp.outputs[0], d.inputs[0])
    disp = q.add("TexImage", image=image(tex + "_disp_2k.jpg", True))
    q.link(mp.outputs[0], disp.inputs[0])
    info = q.add("ObjectInfo")
    hs = q.add("HueSaturation")
    hs.inputs["Saturation"].default_value = sat
    q.link(q.range(info.outputs["Random"], 0, 1, val * (1 - vary), val * (1 + vary)), hs.inputs["Value"])
    q.link(d.outputs[0], hs.inputs["Color"])
    bc = q.add("BrightContrast")
    bc.inputs["Contrast"].default_value = contrast - 1
    q.link(hs.outputs[0], bc.inputs[0])
    col = q.mix(1.0, bc.outputs[0], lin(tint), "MULTIPLY")
    height = disp.outputs[0]
    if paint:
        # where the paint is gone: a picture of peeling paint (there the wood is orange, the paint blue), more of it at the edges
        t2 = q.add("TexImage", image=image("wood_peeling_paint_weathered_diff_2k.jpg"))
        mp2 = q.add("Mapping")
        mp2.inputs["Scale"].default_value = (1 / 460,) * 3
        if not turned:
            mp2.inputs["Rotation"].default_value = (0, 0, math.pi / 2)
        q.link(uv.outputs[0], mp2.inputs[0])
        q.link(mp2.outputs[0], t2.inputs[0])
        sep = q.add("SeparateColor")
        q.link(t2.outputs[0], sep.inputs[0])
        bare = q.math("SUBTRACT", sep.outputs[0], sep.outputs[2])
        ns = q.add("TexNoise")
        ns.inputs["Scale"].default_value, ns.inputs["Detail"].default_value = .014, 4
        q.link(uv.outputs[0], ns.inputs["Vector"])
        k = q.math("ADD", q.range(bare, 0, .16, 0, .8), q.range(ns.outputs["Fac"], .30, .70, worn - .85, worn - .15))
        k = q.math("ADD", k, q.math("MULTIPLY", q.edge(8, 3), .55))
        cover = q.range(k, .42, .60, 1, 0)
        grey = q.add("RGBToBW")
        q.link(bc.outputs[0], grey.inputs[0])
        shade = q.mix(1.0, lin(paint), q.range(grey.outputs[0], .10, .34, .62, 1.22), "MULTIPLY")
        col = q.mix(cover, col, shade)
        height = q.math("ADD", q.math("MULTIPLY", grey.outputs[0], 1.1), q.math("MULTIPLY", cover, .30))
        q.link(q.range(cover, 0, 1, rough, .55), q.b.inputs["Roughness"])
    else:
        q.b.inputs["Roughness"].default_value = rough
        if edge:
            col = q.mix(q.math("MULTIPLY", q.edge(5), edge), col, lin(edgecol))
    if dirt:
        col = q.mix(q.math("MULTIPLY", q.math("SUBTRACT", 1.0, q.dirt()), dirt), col, lin(dirtcol))
    q.link(col, q.b.inputs["Base Color"])
    bp = q.add("Bump")
    bp.inputs["Strength"].default_value, bp.inputs["Distance"].default_value = .8, 9 * bump
    q.link(height, bp.inputs["Height"])
    q.link(bp.outputs[0], q.b.inputs["Normal"])
    q.b.inputs["Specular IOR Level"].default_value = .32
    MATS[name] = q.m
    return q.m


def plain(name, color, rough=.7, metal=0.0, vary=.12, grain=.08, bump=0.0, glow=0.0, edge=None, dirt=.4, sheen=0.0, coat=0.0):
    if name in MATS:
        return MATS[name]
    q = Nodes(name)
    co, ns = q.add("TexCoord"), q.add("TexNoise")
    ns.inputs["Scale"].default_value, ns.inputs["Detail"].default_value = grain, 4
    q.link(co.outputs["Object"], ns.inputs["Vector"])
    hs = q.add("HueSaturation")
    hs.inputs["Color"].default_value = lin(color)
    q.link(q.range(ns.outputs["Fac"], .3, .7, 1 - vary, 1 + vary), hs.inputs["Value"])
    col = hs.outputs[0]
    if edge:
        col = q.mix(q.edge(3), col, lin(edge))
    if dirt:
        col = q.mix(q.math("MULTIPLY", q.math("SUBTRACT", 1.0, q.dirt(14)), dirt), col, lin((26, 18, 12)))
    q.link(col, q.b.inputs["Base Color"])
    q.b.inputs["Roughness"].default_value, q.b.inputs["Metallic"].default_value = rough, metal
    q.b.inputs["Sheen Weight"].default_value = sheen
    q.b.inputs["Coat Weight"].default_value = coat
    if glow:
        q.b.inputs["Emission Color"].default_value = lin(color)
        q.b.inputs["Emission Strength"].default_value = glow
    if bump:
        bp = q.add("Bump")
        bp.inputs["Strength"].default_value, bp.inputs["Distance"].default_value = .7, bump
        q.link(ns.outputs["Fac"], bp.inputs["Height"])
        q.link(bp.outputs[0], q.b.inputs["Normal"])
    MATS[name] = q.m
    return q.m


def endgrain(name="endgrain", light_=(176, 136, 92), dark=(104, 70, 42)):
    if name in MATS:
        return MATS[name]
    q = Nodes(name)
    co, wv = q.add("TexCoord"), q.add("TexWave", wave_type="RINGS", rings_direction="Z")
    wv.inputs["Scale"].default_value, wv.inputs["Distortion"].default_value, wv.inputs["Detail"].default_value, wv.inputs["Detail Scale"].default_value = .055, 5, 3, .6
    q.link(co.outputs["Object"], wv.inputs["Vector"])
    ns = q.add("TexNoise")
    ns.inputs["Scale"].default_value = .07
    q.link(co.outputs["Object"], ns.inputs["Vector"])
    col = q.mix(wv.outputs["Fac"], lin(light_), lin(dark))
    col = q.mix(q.range(ns.outputs["Fac"], .45, .75, 0, .6), col, lin(dark))
    q.link(col, q.b.inputs["Base Color"])
    q.b.inputs["Roughness"].default_value = .85
    bp = q.add("Bump")
    bp.inputs["Distance"].default_value = 1.2
    q.link(wv.outputs["Fac"], bp.inputs["Height"])
    q.link(bp.outputs[0], q.b.inputs["Normal"])
    MATS[name] = q.m
    return q.m


class M:
    """The materials by their use."""
    beam = staticmethod(lambda: wood("beam", "rough_wood", 640, tint=(226, 190, 150), sat=1.12, val=1.18, contrast=1.16, edge=.45, edgecol=(196, 160, 116), bump=1.6))
    old = staticmethod(lambda: wood("old", "rough_wood", 640, tint=(246, 232, 208), sat=.85, val=2.2, contrast=.86, edge=.5, edgecol=(244, 230, 204), bump=1.1, dirt=.55, vary=.12))
    oak = staticmethod(lambda: wood("oak", "oak_veneer_01", 620, tint=(226, 196, 160), sat=.9, val=.78, contrast=1.15, edge=.6, edgecol=(236, 204, 156), bump=.5))
    dark = staticmethod(lambda: wood("dark", "oak_veneer_01", 560, tint=(168, 120, 84), sat=1.0, val=.42, contrast=1.1, edge=.6, edgecol=(160, 116, 76), bump=.6, rough=.5))
    fresh = staticmethod(lambda: wood("fresh", "white_oak_veneer", 520, tint=(255, 240, 196), sat=1.05, val=1.78, contrast=1.12, edge=.5, edgecol=(255, 238, 198), bump=.5, dirt=.45))
    planed = staticmethod(lambda: wood("planed", "white_oak_veneer", 760, tint=(255, 243, 220), sat=.92, val=2.05, contrast=1.05, edge=.5, edgecol=(250, 234, 204), bump=.35, dirt=.45, vary=.05))
    bark = staticmethod(lambda: wood("bark", "pine_bark", 230, tint=(230, 200, 176), sat=.8, val=.95, edge=0, bump=2.0, dirt=.5))
    blue = staticmethod(lambda: wood("blue", "oak_veneer_01", 620, tint=(214, 194, 166), sat=.55, val=.60, paint=(28, 62, 88), worn=.28, bump=.7))
    green = staticmethod(lambda: wood("green", "oak_veneer_01", 620, tint=(214, 194, 166), sat=.55, val=.60, paint=(44, 76, 46), worn=.28, bump=.7))
    honey = staticmethod(lambda: wood("honey", "oak_veneer_01", 700, tint=(255, 236, 206), sat=.80, val=1.62, contrast=1.10, edge=.55, edgecol=(255, 232, 190), bump=.5, dirt=.5, vary=.06))
    red = staticmethod(lambda: wood("red", "oak_veneer_01", 620, tint=(214, 194, 166), sat=.55, val=.60, paint=(122, 30, 24), worn=.28, bump=.7))
    chosen = staticmethod(lambda: wood("chosen", "oak_veneer_01", 620, tint=(214, 194, 166), sat=.60, val=.66, paint=(40, 78, 44), worn=.24, bump=.6))
    iron = staticmethod(lambda: plain("iron", (74, 76, 82), .42, .75, .25, .09, 1.1, edge=(150, 152, 158), dirt=.5))
    gold = staticmethod(lambda: plain("gold", (255, 196, 84), .30, .82, .10, .06, .6, dirt=.45, glow=.16))
    brass = staticmethod(lambda: plain("brass", (226, 168, 78), .34, 1.0, .14, .08, .5, dirt=.5))
    rope = staticmethod(lambda: plain("rope", (196, 164, 112), .9, 0, .22, .5, .5, dirt=.6))
    peg = staticmethod(lambda: plain("peg", (206, 160, 100), .7, 0, .15, .2, .4, edge=(236, 200, 146), dirt=.5))
    leather = staticmethod(lambda: plain("leather", (104, 56, 30), .5, 0, .2, .12, .6, edge=(160, 98, 58), dirt=.5))
    shaving = staticmethod(lambda: plain("shaving", (244, 208, 146), .7, 0, .12, .1, 0, dirt=.3))


# --- shapes

def link(o, parent=None):
    bpy.context.scene.collection.objects.link(o)
    if parent:
        o.parent = parent
    return o


def mesh(name, v, f, mats, uvs=None, smooth=False, index=None):
    me = bpy.data.meshes.new(name)
    me.from_pydata([tuple(q) for q in v], [], f)
    for m in mats if isinstance(mats, (list, tuple)) else [mats]:
        me.materials.append(m)
    if uvs is not None:
        l = me.uv_layers.new(name="UVMap")
        l.data.foreach_set("uv", [c for q in uvs for c in q])
    if index:
        me.polygons.foreach_set("material_index", index)
    if smooth:
        me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))
    me.update()
    return bpy.data.objects.new(name, me)


def empty(at=(0, 0, 0), roll=0.0, parent=None):
    """A place to hang things on; roll in degrees, to the right."""
    o = bpy.data.objects.new("hang", None)
    o.location = at
    o.rotation_euler = (0, math.radians(roll), 0)
    return link(o, parent)


def beam(a, b, w, d, mat=None, wob=2.2, cham=5, end=None, parent=None, twist=0.0):
    """A hewn beam from a to b: w across, d deep."""
    a, b = Vector(a), Vector(b)
    L = (b - a).length
    t = (b - a).normalized()
    side = t.cross(Vector((0, 0, 1) if abs(t.y) > .95 else (0, 1, 0))).normalized()
    deep = side.cross(t).normalized()
    if deep.y < 0:
        side, deep = -side, -deep
    n = max(4, int(L / 26))
    seed = rnd.random() * 500
    u0, v0 = (rnd.random() * .22 + .53) * 640, rnd.random() * 3000  # the part of the picture without dents, they would come again
    c = cham
    q = [(-w / 2 + c, -d / 2), (-w / 6, -d / 2), (w / 6, -d / 2), (w / 2 - c, -d / 2), (w / 2, -d / 2 + c), (w / 2, d / 2 - c), (w / 2 - c, d / 2), (-w / 2 + c, d / 2), (-w / 2, d / 2 - c), (-w / 2, -d / 2 + c)]
    per = [0]
    for i in range(len(q)):
        x0, y0 = q[i]
        x1, y1 = q[(i + 1) % len(q)]
        per.append(per[-1] + math.hypot(x1 - x0, y1 - y0))
    k = len(q)
    v = []
    for i in range(n + 1):
        z = L * i / n
        for j, (x, y) in enumerate(q):
            ox = noise.noise((seed + j * 3.1, z * .011, 0)) * wob + noise.noise((seed, z * .004, 9)) * wob * 1.6
            oy = noise.noise((seed + j * 3.1, z * .011, 50)) * wob
            v.append(a + t * z + side * (x + ox) + deep * (y + oy))
    f, uv = [], []
    for i in range(n):
        for j in range(k):
            m = (j + 1) % k
            f.append((i * k + j, i * k + m, (i + 1) * k + m, (i + 1) * k + j))
            z0, z1 = L * i / n + v0, L * (i + 1) / n + v0
            uv += [(per[j] + u0, z0), (per[j + 1] + u0, z0), (per[j + 1] + u0, z1), (per[j] + u0, z1)]
    o = mesh("beam", v, f, mat or M.beam(), uv)
    link(o, parent)
    for i, r in ((0, True), (n, False)):
        ring = [Vector(p) for p in v[i * k:(i + 1) * k]]
        mid = sum(ring, Vector()) / k + side * w * .1 + deep * d * .12
        fr = Matrix((side, deep, t)).transposed()
        pts = [fr.inverted() @ (p - mid) for p in ring]
        e = mesh("end", pts, [tuple(reversed(range(k))) if r else tuple(range(k))], end or endgrain(), [(p.x, p.y) for p in (reversed(pts) if r else pts)])
        e.matrix_local = Matrix.Translation(mid) @ fr.to_4x4()
        link(e, parent)
    return o


def rough_line(pts, step=22, jit=1.0, closed=True):
    out = []
    n = len(pts)
    for i in range(n if closed else n - 1):
        a, b = Vector((*pts[i], 0)), Vector((*pts[(i + 1) % n], 0))
        k = max(1, int((b - a).length / step))
        for j in range(k):
            p = a + (b - a) * j / k
            if j:
                nn = (b - a).normalized().cross(Vector((0, 0, 1)))
                p += nn * noise.noise((p.x * .021, p.y * .021, i * 7.7 + rnd.random() * .3)) * jit * 2
            out.append((p.x, p.y))
    return out


def slab(outline, thick, mat, at=(0, 0, 0), roll=0.0, grain="x", bevel=3.0, jit=1.0, parent=None, step=22, segs=2):
    """A board: outline in x and z around `at`, its front at y = at.y, `thick` behind it."""
    p = rough_line(outline, step, jit) if jit else [tuple(q) for q in outline]
    if sum(p[i - 1][0] * p[i][1] - p[i][0] * p[i - 1][1] for i in range(len(p))) < 0:
        p = p[::-1]
    n = len(p)
    v = [(x, 0, z) for x, z in p] + [(x, thick, z) for x, z in p]
    f = [tuple(range(n)), tuple(reversed(range(n, 2 * n)))] + [(i, i + n, (i + 1) % n + n, (i + 1) % n) for i in range(n)]
    u0, v0 = rnd.random() * 4000, rnd.random() * 4000
    g = (lambda x, y, z: (z + y + u0, x + y * .3 + v0)) if grain == "x" else (lambda x, y, z: (x + y + u0, z + y * .3 + v0))
    uv = [g(*v[i]) for q in f for i in q]
    o = mesh("slab", v, f, mat, uv)
    o.location, o.rotation_euler = at, (0, math.radians(roll), 0)
    if bevel:
        m = o.modifiers.new("b", "BEVEL")
        m.width, m.segments, m.limit_method, m.angle_limit = bevel, segs, "ANGLE", math.radians(35)
        m.harden_normals = False
    return link(o, parent)


def rect(w, h, x=0, z=0):
    """Around its middle."""
    return [(x - w / 2, z - h / 2), (x + w / 2, z - h / 2), (x + w / 2, z + h / 2), (x - w / 2, z + h / 2)]


def lathe(profile, mat, at=(0, 0, 0), n=24, rot=None, parent=None, smooth=True, caps=True):
    """Turned: profile = (radius, height) along z."""
    v, f = [], []
    for r, h in profile:
        for j in range(n):
            a = 2 * math.pi * j / n
            v.append((r * math.cos(a), r * math.sin(a), h))
    for i in range(len(profile) - 1):
        for j in range(n):
            f.append((i * n + j, i * n + (j + 1) % n, (i + 1) * n + (j + 1) % n, (i + 1) * n + j))
    if caps:
        f += [tuple(reversed(range(n))), tuple((len(profile) - 1) * n + j for j in range(n))]
    uv = [(v[i][0] + v[i][1], v[i][2]) for q in f for i in q]
    o = mesh("lathe", v, f, mat, uv, smooth)
    o.location = at
    if rot:
        o.rotation_euler = rot
    if smooth:
        o.modifiers.new("e", "EDGE_SPLIT").split_angle = math.radians(40)
    return link(o, parent)


TOFRONT = (math.radians(90), 0, 0)  # turns z towards the eye


def peg(at, r=7, out=5, mat=None, parent=None):
    """A wooden peg, seen from its end; eight-sided."""
    o = lathe([(r, -4), (r, out - 2), (r * .82, out), (r * .3, out + .6)], mat or M.peg(), at, 8, TOFRONT, parent, False)
    o.rotation_euler = (math.radians(90), math.radians(rnd.random() * 45), 0)
    return o


def nail(at, r=4.5, parent=None, mat=None):
    return lathe([(r, -2), (r, 0), (r * .85, r * .35), (r * .5, r * .6), (r * .1, r * .7)], mat or M.iron(), at, 12, TOFRONT, parent)


def strap(outline, at, roll=0, parent=None, thick=4, nails=(), mat=None):
    o = slab(outline, thick, mat or M.iron(), at, roll, bevel=1.4, jit=.6, parent=parent, step=16)
    for x, z in nails:
        nail((x, -1, z), parent=o, mat=mat)
    return o


def tube(points, r, mat, parent=None, cyclic=False, res=3):
    c = bpy.data.curves.new("tube", "CURVE")
    c.dimensions, c.bevel_depth, c.bevel_resolution = "3D", r, res
    s = c.splines.new("POLY")
    s.points.add(len(points) - 1)
    for p, q in zip(s.points, points):
        p.co = (*q, 1)
    s.use_cyclic_u, s.use_smooth = cyclic, True
    c.materials.append(mat)
    return link(bpy.data.objects.new("tube", c), parent)


def rope(points, r=5, parent=None, mat=None, turn_=5.5):
    """Three strands laid around the line."""
    p = [Vector(q) for q in points]
    out = []
    for i in range(len(p) - 1):
        k = max(1, int((p[i + 1] - p[i]).length / 3))
        out += [p[i].lerp(p[i + 1], j / k) for j in range(k)]
    out.append(p[-1])
    s = 0
    lines = [[], [], []]
    for i, q in enumerate(out):
        t = (out[min(i + 1, len(out) - 1)] - out[max(i - 1, 0)]).normalized()
        a = t.cross(Vector((.13, .95, .21))).normalized()
        b = t.cross(a)
        if i:
            s += (q - out[i - 1]).length
        for j in range(3):
            w = s / (r * turn_) * 2 * math.pi / 1.0 + j * 2 * math.pi / 3
            lines[j].append(q + (a * math.cos(w) + b * math.sin(w)) * r * .52)
    for l in lines:
        tube(l, r * .56, mat or M.rope(), parent, res=2)


def sag(a, b, depth, n=14):
    a, b = Vector(a), Vector(b)
    return [a.lerp(b, i / n) - Vector((0, 0, depth * 4 * (i / n) * (1 - i / n))) for i in range(n + 1)]


def knot(at, r=9, parent=None):
    at = Vector(at)
    for k in range(3):
        w = [i * 2 * math.pi / 12 for i in range(12)]
        rope([at + Vector((math.cos(a) * r, -abs(math.sin(a)) * 1.0 - 2, (k - 1) * r * .62 + math.sin(a) * r * .35)) for a in w + w[:1]], r * .36, parent)


def chain(a, b, size=13, r=2.6, parent=None):
    a, b = Vector(a), Vector(b)
    d = b - a
    pitch = size * 1.45
    n = max(1, round(d.length / pitch))
    me = bpy.data.curves.get("link%g" % size)
    if not me:
        me = bpy.data.curves.new("link%g" % size, "CURVE")
        me.dimensions, me.bevel_depth, me.bevel_resolution = "3D", r, 3
        s = me.splines.new("POLY")
        pts = [(math.cos(w) * size * .5, 0, math.sin(w) * size * .5 + math.copysign(size * .42, math.sin(w))) for w in [math.pi * 2 * (i + .5) / 20 for i in range(20)]]
        s.points.add(len(pts) - 1)
        for p, q in zip(s.points, pts):
            p.co = (*q, 1)
        s.use_cyclic_u, s.use_smooth = True, True
        me.materials.append(M.iron())
    q = d.normalized().to_track_quat("Z", "Y")
    for i in range(n):
        o = bpy.data.objects.new("link", me)
        o.rotation_mode = "QUATERNION"
        from mathutils import Quaternion
        o.rotation_quaternion = q @ Quaternion((0, 0, 1), math.radians(18 if i % 2 else 108))
        o.location = a + d * (i + .5) / n
        link(o, parent)


def ring(at, r=13, t=3.4, parent=None, mat=None, yaw=0):
    at = Vector(at)
    c = math.cos(math.radians(yaw)), math.sin(math.radians(yaw))
    return tube([at + Vector((math.cos(w) * r * c[0], math.cos(w) * r * c[1], math.sin(w) * r)) for w in [i * math.pi / 14 for i in range(28)]], t, mat or M.iron(), parent, True)


def log(a, b, r, parent=None):
    a, b = Vector(a), Vector(b)
    t = (b - a).normalized()
    L = (b - a).length
    x = t.cross(Vector((.1, .2, .95))).normalized()
    y = t.cross(x)
    n, k = max(3, int(L / 22)), 20
    seed = rnd.random() * 99
    v, f, uv = [], [], []
    for i in range(n + 1):
        for j in range(k):
            w = 2 * math.pi * j / k
            q = r * (1 + .09 * noise.noise((math.cos(w) * 1.5 + seed, math.sin(w) * 1.5, i * .3)))
            v.append(a + t * (L * i / n) + (x * math.cos(w) + y * math.sin(w)) * q)
    for i in range(n):
        for j in range(k):
            f.append((i * k + j, i * k + (j + 1) % k, (i + 1) * k + (j + 1) % k, (i + 1) * k + j))
            c = 2 * math.pi * r / k
            uv += [(j * c, L * i / n + seed * 9), ((j + 1) * c, L * i / n + seed * 9), ((j + 1) * c, L * (i + 1) / n + seed * 9), (j * c, L * (i + 1) / n + seed * 9)]
    link(mesh("log", v, f, M.bark(), uv, True), parent)
    for i, s in ((0, -1), (n, 1)):
        mid = a + t * (L * i / n)
        fr = Matrix((x, y, t)).transposed()
        pts = [fr.inverted() @ (Vector(p) - mid) * .97 + Vector((0, 0, s * .4)) for p in v[i * k:(i + 1) * k]]
        e = mesh("cut", pts, [tuple(range(k)) if s > 0 else tuple(reversed(range(k)))], endgrain("freshcut", (240, 204, 146), (206, 154, 92)))
        e.matrix_local = Matrix.Translation(mid) @ fr.to_4x4()
        link(e, parent)


def lantern(at, size=1.0, parent=None, power=60000, lit=True, glow=14):
    """Hangs from its ring at `at`."""
    g = empty(at, 0, parent)
    k = size
    iron = M.iron()
    ring((0, 0, -9 * k), 9 * k, 1.8 * k, g)
    lathe([(2 * k, -18 * k), (6 * k, -22 * k), (22 * k, -34 * k), (24 * k, -38 * k), (20 * k, -38 * k)], iron, (0, 0, 0), 8, None, g, False)
    lathe([(23 * k, -92 * k), (23 * k, -86 * k), (17 * k, -84 * k)], iron, (0, 0, 0), 8, None, g, False)
    for i in range(6):
        w = i * math.pi / 3 + .3
        x, y = math.cos(w) * 18 * k, math.sin(w) * 18 * k
        tube([(x, y, -38 * k), (x, y, -86 * k)], 1.7 * k, iron, g, res=1)
    lathe([(4.5 * k, -84 * k), (4.5 * k, -66 * k), (1 * k, -65 * k)], plain("wax", (240, 226, 190), .5, glow=.6), (0, 0, 0), 10, None, g)
    fl = plain("flame" if lit else "wick", (255, 176, 64) if lit else (60, 50, 40), .5, glow=glow if lit else 0, dirt=0)
    lathe([(.6 * k, -65 * k), (3.6 * k, -58 * k), (2.6 * k, -51 * k), (.3 * k, -44 * k)], fl, (0, 0, 0), 10, None, g)
    if lit and power:
        q = lamp((0, 0, -58 * k), power, size=5 * k)
        q.parent = g
    return g


# --- people

def settler(name, move, frame, at, heading, scale=2.6, team=(178, 30, 28), pose=None, looks=None, parent=None, extra=None, lie=None):
    """A figure of ours: heading 0 looks to the right, -90 at us. Its feet stand on `at`."""
    from figure import Body, Shape
    from people import F
    f = F[name]
    frames = f["moves"][move](f["build"])
    p, x = frames[frame % len(frames)]
    p, x = dict(p), dict(x)
    if pose:
        p.update(pose)
    if extra is not None:
        x.update(extra)
    x["plank"] = "plank" in move
    s, b = Shape(), Body(f["build"], p)
    f["dress"](s, b, x)
    v = np.concatenate(s.verts)
    mats = []
    for k in s.names:
        l = {**f["looks"][k], **((looks or {}).get(k, {}))}
        c = l["color"]
        c = tuple(min(255, q * l.get("bright", 1)) for q in team) if isinstance(c, str) else c
        key = f"p-{k}-{'-'.join(str(int(q)) for q in c)}"
        mats.append(plain(key, c, .38 if l.get("shine", 0) > .3 else .62, .8 if l.get("shine", 0) > .45 and k not in ("glass",) else 0, l.get("vary", .1), .4, .25 if l.get("bump") else 0, dirt=.55, sheen=.15))
    o = mesh("settler", v.tolist(), s.faces, mats, None, False, s.mats)
    o.data.polygons.foreach_set("use_smooth", s.soft)
    o.location, o.rotation_euler, o.scale = at, (0, 0, math.radians(heading)), (scale,) * 3
    if lie is not None:  # on his back, the head towards `lie` degrees
        o.matrix_world = Matrix.Translation(at) @ Matrix.Rotation(math.radians(lie), 4, "Z") @ Matrix.Rotation(math.radians(-90), 4, "Y") @ Matrix.Scale(scale, 4)
    link(o, parent)
    return b


def catcher(foot_y, slope=26, depth=0.0):
    """The ground of the landscape behind: takes shadows only."""
    a = P(-4000, foot_y, depth)
    d = Vector((0, math.cos(math.radians(slope)), math.sin(math.radians(slope)))) * 6000
    o = mesh("catch", [a, a + Vector((12000, 0, 0)), a + Vector((12000, 0, 0)) + d, a + d], [(0, 1, 2, 3)], plain("c", (128, 128, 128)))
    o.is_shadow_catcher = True
    return link(o)


def render(path):
    s = bpy.context.scene
    s.render.filepath = path
    bpy.ops.render.render(write_still=True)
