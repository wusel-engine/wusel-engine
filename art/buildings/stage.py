# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Helpers for Blender: procedural materials, rough wood, thatch, stones, camera and light.
Lengths are pixels of the picture at its own size; X to the right back, Y to the left back."""
import math
import os
import random
import bpy
import numpy as np
from mathutils import Matrix, Vector, noise

rnd = random.Random(7)


def reset():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    MATS.clear()


def linear(c):
    return tuple(((v / 255) / 12.92 if v <= 10 else ((v / 255 + .055) / 1.055) ** 2.4) for v in c) + (1,)


MATS = {}


def material(name, colors, scale=(1, 1, 1), detail=4, rough=.8, bump=.4, metal=0.0, contrast=(.3, .7), space="Object", emit=0, alpha=None, wave=None):
    """Colours along a noise; `scale` stretches it (grain of wood, straws)."""
    if name in MATS:
        return MATS[name]
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    t = m.node_tree
    n, l = t.nodes, t.links
    b = n["Principled BSDF"]
    b.inputs["Roughness"].default_value, b.inputs["Metallic"].default_value = rough, metal
    co = n.new("ShaderNodeTexCoord")
    mp = n.new("ShaderNodeMapping")
    mp.inputs["Scale"].default_value = scale
    source = co.outputs[space]
    l.new(source, mp.inputs["Vector"])
    # every piece looks different
    info = n.new("ShaderNodeObjectInfo")
    mul = n.new("ShaderNodeMath")
    mul.operation, mul.inputs[1].default_value = "MULTIPLY", 500
    l.new(info.outputs["Random"], mul.inputs[0])
    l.new(mul.outputs[0], mp.inputs["Location"])
    ns = n.new("ShaderNodeTexNoise")
    ns.inputs["Scale"].default_value, ns.inputs["Detail"].default_value = 1, detail
    l.new(mp.outputs[0], ns.inputs["Vector"])
    ramp = n.new("ShaderNodeValToRGB")
    e = ramp.color_ramp.elements
    while len(e) < len(colors):
        e.new(.5)
    for i, c in enumerate(colors):
        e[i].position = contrast[0] + (contrast[1] - contrast[0]) * i / max(1, len(colors) - 1)
        e[i].color = linear(c)
    l.new(ns.outputs["Fac"], ramp.inputs["Fac"])
    # and has its own brightness
    hsv = n.new("ShaderNodeHueSaturation")
    val = n.new("ShaderNodeMapRange")
    val.inputs["To Min"].default_value, val.inputs["To Max"].default_value = .72, 1.25
    l.new(info.outputs["Random"], val.inputs["Value"])
    l.new(val.outputs[0], hsv.inputs["Value"])
    l.new(ramp.outputs[0], hsv.inputs["Color"])
    l.new(hsv.outputs[0], b.inputs["Base Color"])
    if emit:
        l.new(hsv.outputs[0], b.inputs["Emission Color"])
        b.inputs["Emission Strength"].default_value = emit
    if alpha is not None:
        b.inputs["Alpha"].default_value = alpha
    bp = n.new("ShaderNodeBump")
    bp.inputs["Strength"].default_value, bp.inputs["Distance"].default_value = bump, 1
    l.new(ns.outputs["Fac"], bp.inputs["Height"])
    l.new(bp.outputs[0], b.inputs["Normal"])
    MATS[name] = m
    return m


def mesh(name, verts, faces, mat, smooth=False):
    me = bpy.data.meshes.new(name)
    me.from_pydata([tuple(v) for v in verts], [], faces)
    me.update()
    if smooth:
        me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))
    o = bpy.data.objects.new(name, me)
    bpy.context.collection.objects.link(o)
    me.materials.append(mat)
    return o


def stick(a, b, r, mat, r1=None, wobble=.12, n=10, cut=None, sides=None):
    """A log or pole from a to b. Its own z axis is its length, for the grain."""
    a, b = Vector(a), Vector(b)
    d = b - a
    k = max(3, int(d.length / 4))
    seed = rnd.random() * 99
    v, f = [], []
    r1 = r if r1 is None else r1
    for i in range(k + 1):
        z = d.length * i / k
        q = r + (r1 - r) * i / k
        ox, oy = [wobble * r * noise.noise((seed + c * 7, z * .08, 0)) * 2 for c in (0, 1)]
        for j in range(n):
            w = 2 * math.pi * j / n
            p = q * (1 + wobble * noise.noise((math.cos(w) + seed, math.sin(w), z * .15)))
            v.append((ox + p * math.cos(w), oy + p * math.sin(w), z))
    for i in range(k):
        for j in range(n):
            f.append((i * n + j, i * n + (j + 1) % n, (i + 1) * n + (j + 1) % n, (i + 1) * n + j))
    o = mesh("stick", v, f, mat, True)
    o.matrix_world = Matrix.Translation(a) @ d.to_track_quat("Z", "Y").to_matrix().to_4x4()
    for i in (0, k):
        c = mesh("cut", v[i * n:(i + 1) * n], [tuple(range(n)) if i else tuple(reversed(range(n)))], cut or mat)
        c.matrix_world = o.matrix_world
    return o


def board(corner, along, across, thick, mat, gap=0.0):
    """A plank: `along` its length, `across` its width; thickness towards their normal."""
    c, u, v = Vector(corner), Vector(along), Vector(across)
    n = u.cross(v).normalized() * thick
    j = lambda s: Vector([(rnd.random() - .5) * s for _ in range(3)])
    p = [c + v * gap, c + u + v * gap, c + u + v * (1 - gap), c + v * (1 - gap)]
    p = [q + j(thick * .5) for q in p]
    L, X = u.length, v.length
    # own axes: z along the grain
    m = Matrix((v.normalized(), n.normalized(), u.normalized())).transposed().to_4x4()
    m.translation = c
    inv = m.inverted()
    pts = [inv @ q for q in p] + [inv @ (q + n) for q in p]
    o = mesh("board", pts, [(3, 2, 1, 0), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)], mat)
    o.matrix_world = m
    bv = o.modifiers.new("b", "BEVEL")
    bv.width, bv.segments = min(thick, X) * .22, 2
    return o


BALL = {}


def stone(at, size, mat, flat=.8, seed=None):
    if not BALL:
        import bmesh
        bm = bmesh.new()
        bmesh.ops.create_icosphere(bm, subdivisions=3, radius=1)
        BALL["v"] = [v.co.copy() for v in bm.verts]
        BALL["f"] = [tuple(v.index for v in f.verts) for f in bm.faces]
        bm.free()
    s = rnd.random() * 99 if seed is None else seed
    out = []
    for p in BALL["v"]:
        q = Vector([max(-.72, min(.72, c)) for c in p])
        out.append(q * (1 + .35 * noise.noise(p * 1.1 + Vector((s, 0, 0)))))
    o = mesh("stone", out, BALL["f"], mat, True)
    size = size if hasattr(size, "__len__") else (size, size, size * flat)
    o.scale, o.location, o.rotation_euler = size, at, (0, 0, rnd.random() * .5 - .25)
    return o


def stones(x0, y0, x1, y1, z0, z1, mat, size=5.0, out=1.0, turn=False):
    """A dry wall from (x0, y0) to (x1, y1)."""
    a, b = Vector((x0, y0, 0)), Vector((x1, y1, 0))
    L = (b - a).length
    d = (b - a) / L
    z, row = z0, 0
    while z < z1 - .3:
        h = min(size * (.6 + .3 * rnd.random()), z1 - z)
        p = -size * .3 * (row % 2)
        while p < L:
            w = size * (.8 + .7 * rnd.random())
            q = min(p + w, L)
            if q - max(p, 0) > 1:
                m = (max(p, 0) + q) / 2
                s = ((q - max(p, 0)) * .72, size * .5 + out, h * .72)
                if abs(d.y) > abs(d.x):
                    s = (s[1], s[0], s[2])
                stone(a + d * m + Vector((0, 0, z + h / 2)), s, mat)
            p += w
        z += h
        row += 1


def sheet(origin, u, v, nu, nv, lift, mat, smooth=True, tone=None):
    """A surface over a parallelogram, raised by lift(s, t) in 0..1 along its normal."""
    o, u, v = Vector(origin), Vector(u), Vector(v)
    n = u.cross(v).normalized()
    if n.z < 0:
        n = -n
    verts = [o + u * (i / nu) + v * (j / nv) + n * lift(i / nu, j / nv) for j in range(nv + 1) for i in range(nu + 1)]
    faces = [(j * (nu + 1) + i, j * (nu + 1) + i + 1, (j + 1) * (nu + 1) + i + 1, (j + 1) * (nu + 1) + i) for j in range(nv) for i in range(nu)]
    # own axes for the grain: x along u, z along v
    m = Matrix((u.normalized(), n, v.normalized())).transposed().to_4x4()
    m.translation = o
    inv = m.inverted()
    ob = mesh("sheet", [inv @ p for p in verts], faces, mat, smooth)
    ob.matrix_world = m
    if tone:
        c = ob.data.color_attributes.new("tone", "FLOAT_COLOR", "POINT")
        for j in range(nv + 1):
            for i in range(nu + 1):
                q = tone(i / nu, j / nv)
                c.data[j * (nu + 1) + i].color = (q, q, q, 1)
    return ob


def straw_colors(name, colors, scale, amount=.55, detail=3):
    """Straw whose colour follows the attribute `tone` of the sheet, broken up by noise."""
    m = material(name, colors, scale, detail=detail, bump=.5, contrast=(.12, .9))
    t = m.node_tree
    n, l = t.nodes, t.links
    ramp = next(x for x in n if x.type == "VALTORGB")
    ns = next(x for x in n if x.type == "TEX_NOISE")
    at = n.new("ShaderNodeAttribute")
    at.attribute_name = "tone"
    mix = n.new("ShaderNodeMath")
    mix.operation = "MULTIPLY_ADD"
    mix.inputs[1].default_value = amount
    sub = n.new("ShaderNodeMath")
    sub.operation = "MULTIPLY_ADD"
    sub.inputs[1].default_value, sub.inputs[2].default_value = 1 - amount * .35, -.14
    l.new(ns.outputs["Fac"], sub.inputs[0])
    l.new(at.outputs["Fac"], mix.inputs[0])
    l.new(sub.outputs[0], mix.inputs[2])
    l.new(mix.outputs[0], ramp.inputs["Fac"])
    return m


def outline(points, plane, mat, thick=.6, puff=1.0, step=1.0, hole=None):
    """A flat shape (hide) as a slightly puffed skin; `plane(a, b, c)` gives the place."""
    from mathutils.geometry import delaunay_2d_cdt
    xs, ys = [p[0] for p in points], [p[1] for p in points]
    inner = []
    x = min(xs)
    while x < max(xs):
        y = min(ys)
        while y < max(ys):
            if inside(points, x, y):
                inner.append((x, y))
            y += step
        x += step
    vs = [Vector(p) for p in points] + [Vector(p) for p in inner]
    r = delaunay_2d_cdt(vs, [], [list(range(len(points)))], 1, 1e-4)
    def lift(p):
        return puff * .5 * noise.noise((p.x * .12, p.y * .12, 3)) + thick
    return mesh("skin", [plane(p.x, p.y, lift(p)) for p in r[0]], r[2], mat, True)


def inside(poly, x, y):
    c, j = False, len(poly) - 1
    for i in range(len(poly)):
        (xi, yi), (xj, yj) = poly[i], poly[j]
        if (yi > y) != (yj > y) and x < (xj - xi) * (y - yi) / (yj - yi) + xi:
            c = not c
        j = i
    return c


def camera(elevation, azimuth, size, corner):
    """Orthographic; one unit is one pixel. `corner`: where the origin is, from the left and
    from above, in a picture of `size`."""
    w, h = size
    e, a = math.radians(elevation), math.radians(azimuth)
    back = Vector((-math.sin(a) * math.cos(e), -math.cos(a) * math.cos(e), math.sin(e)))
    right = Vector((math.cos(a), -math.sin(a), 0))
    up = back.cross(right)
    mid = right * (w / 2 - corner[0]) + up * (corner[1] - h / 2)
    cam = bpy.data.cameras.new("cam")
    cam.type, cam.ortho_scale, cam.clip_end = "ORTHO", max(w, h), 5000
    o = bpy.data.objects.new("cam", cam)
    bpy.context.collection.objects.link(o)
    m = Matrix((right, up, back)).transposed().to_4x4()
    m.translation = mid + back * 1000
    o.matrix_world = m
    bpy.context.scene.camera = o
    return right, up, back


def light(travel, sun=4.0, sky=(1, .93, .82), sky_strength=.55, soft=4):
    l = bpy.data.lights.new("sun", "SUN")
    l.energy, l.angle, l.color = sun, math.radians(soft), (1, .96, .88)
    o = bpy.data.objects.new("sun", l)
    o.rotation_mode = "QUATERNION"
    o.rotation_quaternion = Vector(travel).to_track_quat("-Z", "Y")
    bpy.context.collection.objects.link(o)
    w = bpy.data.worlds.new("w")
    w.use_nodes = True
    w.node_tree.nodes["Background"].inputs[0].default_value = (*sky, 1)
    w.node_tree.nodes["Background"].inputs[1].default_value = sky_strength
    bpy.context.scene.world = w


def render(path, size, times=4, samples=48):
    s = bpy.context.scene
    s.render.engine = "CYCLES"
    s.cycles.device, s.cycles.samples = "CPU", samples
    s.cycles.use_denoising = False
    s.cycles.max_bounces = 3
    s.render.film_transparent = True
    s.render.resolution_x, s.render.resolution_y = size[0] * times, size[1] * times
    s.render.resolution_percentage = 100
    s.view_settings.view_transform = "Standard"
    s.render.image_settings.file_format, s.render.image_settings.color_mode = "PNG", "RGBA"
    s.render.threads_mode, s.render.threads = "FIXED", int(os.environ.get("THREADS", 6))
    s.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)


def shadow(path, size, corner, axes, travel, times=3):
    """All triangles thrown on the ground along the light, as a list for `finish.py`."""
    right, up, _ = axes
    deps = bpy.context.evaluated_depsgraph_get()
    out = []
    t = Vector(travel) / -travel[2]
    for o in bpy.context.scene.objects:
        if o.type != "MESH" or o.hide_render or o.name.startswith("ground"):
            continue
        ev = o.evaluated_get(deps)
        me = ev.to_mesh()
        me.calc_loop_triangles()
        g = [ev.matrix_world @ v.co for v in me.vertices]
        g = [p + t * max(p.z, 0) for p in g]
        q = np.array([(corner[0] + p.dot(right) - 0, corner[1] - Vector((p.x, p.y, 0)).dot(up)) for p in g])
        for tri in me.loop_triangles:
            out.append(q[list(tri.vertices)])
        ev.to_mesh_clear()
    np.save(path, np.array(out, np.float32))
