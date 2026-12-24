# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Paints figures with Blender: all directions and frames of a move on one sheet, as the games of 1998 and 2001 were
painted (light and shade are worked out in the colours of the screen, not in linear light), then makes them small."""
import math
import os
import bpy
import numpy as np
from mathutils import Matrix, Vector

# East first, then clockwise as seen from above, as Settlers II and IV number them. Degrees to the right of east.
HEADINGS = (0, 45, 135, 180, 225, 315)

MANNERS = dict(
    # scale: pixels per unit; bits per colour; directions are to the right, away from us, down
    # travel: of the light on the figure, fall: of its shadow (the games let nobody shade himself)
    s3=dict(scale=1.0, elevation=42, travel=(.52, .36, -1), fall=(.42, .05), key=.90, sky=.17, cell=(56, 56), point=(26, 40), bits=(5, 5, 5), sharp=.55, team=.78, crease=.42, reach=3.2),
    s4=dict(scale=1.44, elevation=42, travel=(.50, .36, -1), fall=(.42, -.07), key=1.02, sky=.18, cell=(84, 80), point=(38, 54), bits=(5, 6, 5), sharp=.5, team=1.0, crease=.24, reach=2.6),
)


def reset(samples):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    s = bpy.context.scene
    s.render.engine, s.cycles.device, s.cycles.samples = "CYCLES", "CPU", samples
    s.cycles.use_denoising, s.cycles.max_bounces, s.render.film_transparent = False, 0, True
    s.cycles.use_adaptive_sampling = False
    s.view_settings.view_transform = "Raw"
    s.render.resolution_percentage = 100
    s.render.threads_mode, s.render.threads = "FIXED", int(os.environ.get("THREADS", 3))
    s.render.image_settings.file_format, s.render.image_settings.color_mode = "OPEN_EXR_MULTILAYER", "RGBA"
    s.render.image_settings.color_depth = "16"
    a = s.view_layers[0].aovs.add()
    a.name, a.type = "team", "VALUE"
    w = bpy.data.worlds.new("w")
    w.use_nodes = True
    s.world = w


def material(name, look, manner):
    """look = dict(color=(r, g, b), rough=, shine=, vary=, grain=(x, y, z)) in colours of the screen."""
    m = bpy.data.materials.get(name)
    if m:
        return m
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    t = m.node_tree
    n, l = t.nodes, t.links
    n.clear()
    if look.get("mask"):  # hides what is behind and is not seen itself
        l.new(n.new("ShaderNodeHoldout").outputs[0], n.new("ShaderNodeOutputMaterial").inputs["Surface"])
        return m
    out, dif = n.new("ShaderNodeOutputMaterial"), n.new("ShaderNodeBsdfDiffuse")
    c = look["color"]
    team = c == "team"
    c = (manner["team"] * look.get("bright", 1),) * 3 if team else tuple(v / 255 for v in c)
    vary = look.get("vary", .10)
    if vary:
        co, mp, ns, mr, mx = (n.new("ShaderNode" + k) for k in ("TexCoord", "Mapping", "TexNoise", "MapRange", "VectorMath"))
        mp.inputs["Scale"].default_value = look.get("grain", (.5, .5, .5))
        ns.inputs["Scale"].default_value, ns.inputs["Detail"].default_value = 1, 3
        l.new(co.outputs["Object"], mp.inputs[0])
        l.new(mp.outputs[0], ns.inputs["Vector"])
        mr.inputs["From Min"].default_value, mr.inputs["From Max"].default_value = .3, .7
        mr.inputs["To Min"].default_value, mr.inputs["To Max"].default_value = 1 - vary, 1 + vary
        l.new(ns.outputs["Fac"], mr.inputs["Value"])
        mx.operation = "SCALE"
        mx.inputs[0].default_value = c
        l.new(mr.outputs[0], mx.inputs["Scale"])
        l.new(mx.outputs[0], dif.inputs["Color"])
        bump = look.get("bump", 0)
        if bump:
            b = n.new("ShaderNodeBump")
            b.inputs["Strength"].default_value, b.inputs["Distance"].default_value = bump, .6
            l.new(ns.outputs["Fac"], b.inputs["Height"])
            l.new(b.outputs[0], dif.inputs["Normal"])
    else:
        dif.inputs["Color"].default_value = (*c, 1)
    crease = look.get("crease", manner.get("crease", 0))
    if crease:  # corners and folds darken
        ao, mr, mx = (n.new("ShaderNode" + k) for k in ("AmbientOcclusion", "MapRange", "VectorMath"))
        ao.samples, ao.inputs["Distance"].default_value = 4, manner.get("reach", 5) * manner["scale"]
        mr.inputs["From Min"].default_value, mr.inputs["From Max"].default_value = .15, .95
        mr.inputs["To Min"].default_value, mr.inputs["To Max"].default_value = 1 - crease, 1
        mx.operation = "SCALE"
        if dif.inputs["Color"].is_linked:
            l.new(dif.inputs["Color"].links[0].from_socket, mx.inputs[0])
        else:
            mx.inputs[0].default_value = c
        l.new(ao.outputs["AO"], mr.inputs["Value"])
        l.new(mr.outputs[0], mx.inputs["Scale"])
        l.new(mx.outputs[0], dif.inputs["Color"])
    last = dif
    if look.get("shine"):
        g, add = n.new("ShaderNodeBsdfAnisotropic"), n.new("ShaderNodeAddShader")
        k = look["shine"]
        g.inputs["Color"].default_value = (k, k, k * .95, 1)
        g.inputs["Roughness"].default_value = look.get("rough", .45)
        l.new(dif.outputs[0], add.inputs[0])
        l.new(g.outputs[0], add.inputs[1])
        last = add
    if look.get("glow"):
        e, add = n.new("ShaderNodeEmission"), n.new("ShaderNodeAddShader")
        e.inputs["Color"].default_value = (*c, 1)
        e.inputs["Strength"].default_value = look["glow"]
        l.new(last.outputs[0], add.inputs[0])
        l.new(e.outputs[0], add.inputs[1])
        last = add
    l.new(last.outputs[0], out.inputs["Surface"])
    a = n.new("ShaderNodeOutputAOV")
    a.aov_name = "team"
    a.inputs["Value"].default_value = 1.0 if team else 0.0
    return m


def mesh(name, shape, looks, manner):
    me = bpy.data.meshes.new(name)
    v = np.concatenate(shape.verts)
    me.from_pydata(v.tolist(), [], shape.faces)
    for k in shape.names:
        me.materials.append(material(k, looks[k], manner))
    me.polygons.foreach_set("material_index", shape.mats)
    me.polygons.foreach_set("use_smooth", shape.soft)
    me.update()
    return me


def view(manner, w, h, times):
    s = bpy.context.scene
    e = math.radians(manner["elevation"])
    back, right = Vector((0, -math.cos(e), math.sin(e))), Vector((1, 0, 0))
    up = back.cross(right)
    cam = bpy.data.cameras.new("cam")
    cam.type, cam.ortho_scale, cam.clip_end = "ORTHO", max(w, h), 20000
    o = bpy.data.objects.new("cam", cam)
    s.collection.objects.link(o)
    m = Matrix((right, up, back)).transposed().to_4x4()
    m.translation = right * (w / 2) - up * (h / 2) + back * 5000
    o.matrix_world = m
    s.camera = o
    s.render.resolution_x, s.render.resolution_y = w * times, h * times
    return right, up, back


def sun(manner):
    l = bpy.data.lights.new("sun", "SUN")
    l.energy, l.angle, l.use_shadow = manner["key"] * math.pi, 0, False
    o = bpy.data.objects.new("sun", l)
    o.rotation_mode = "QUATERNION"
    o.rotation_quaternion = Vector(manner["travel"]).to_track_quat("-Z", "Y")
    bpy.context.scene.collection.objects.link(o)
    b = bpy.context.scene.world.node_tree.nodes["Background"]
    b.inputs[0].default_value, b.inputs[1].default_value = (1, 1, 1, 1), manner["sky"]


def read(path):
    import OpenImageIO as oiio
    f = oiio.ImageInput.open(path)
    out, k = {}, 0
    while f.seek_subimage(k, 0):
        s = f.spec()
        a = f.read_image(k, 0, 0, s.nchannels, "float").reshape(s.height, s.width, s.nchannels)
        for i, c in enumerate(s.channelnames):
            out[c.split(".", 1)[-1] if c.startswith("ViewLayer") else c] = a[..., i]
        k += 1
    f.close()
    return out


def sheet(shapes, looks, manner, out, times=3, samples=2, headings=HEADINGS, cell=None, point=None, masks=None, **light):
    """shapes: one per frame; masks: what hides them in the same frames. Writes OUT.npz with body, grey of the player's cloth, shadow for every heading and frame."""
    m = {**MANNERS[manner], **light}
    cell, point = cell or m["cell"], point or m["point"]
    reset(samples)
    w, h = cell[0] * len(shapes), cell[1] * len(headings)
    right, up, back = view(m, w, h, times)
    sun(m)
    objects, veils = [], []
    hidden = [mesh(f"mask{i}", q, looks, m) for i, q in enumerate(masks or [])]
    for i, shape in enumerate(shapes):
        me = mesh(f"frame{i}", shape, looks, m)
        for j, a in enumerate(headings):
            o = bpy.data.objects.new(f"figure{i}-{j}", me)
            bpy.context.scene.collection.objects.link(o)
            place = Matrix.Translation(right * (i * cell[0] + point[0]) - up * (j * cell[1] + point[1]))
            objects.append((o, place, Matrix.Rotation(-math.radians(a), 4, "Z") @ Matrix.Scale(m["scale"], 4)))
            o.matrix_world = place @ objects[-1][2]
            if masks:
                q = bpy.data.objects.new(f"mask{i}-{j}", hidden[i])
                bpy.context.scene.collection.objects.link(q)
                q.matrix_world, _ = o.matrix_world.copy(), veils.append(q)
    s = bpy.context.scene
    s.render.filepath = out + "-tmp.exr"
    bpy.ops.render.render(write_still=True)
    light = read(out + "-tmp.exr")
    for q in veils:
        q.hide_render = True
    # the same scene, pressed flat on the ground along the light
    t = m["fall"]
    flat = Matrix(((1, 0, t[0], 0), (0, 1, t[1], 0), (0, 0, .002, 0), (0, 0, 0, 1)))
    # an object forgets the shear of its own matrix, but not that of its parent's
    holder = bpy.data.objects.new("holder", None)
    s.collection.objects.link(holder)
    for o, place, own in objects:
        o.parent, o.matrix_parent_inverse, o.matrix_basis = holder, place @ flat, own
    b = bpy.data.materials.new("black")
    b.use_nodes = True
    b.node_tree.nodes.clear()
    e, u = b.node_tree.nodes.new("ShaderNodeEmission"), b.node_tree.nodes.new("ShaderNodeOutputMaterial")
    b.node_tree.links.new(e.outputs[0], u.inputs[0])
    s.view_layers[0].material_override = b
    s.cycles.samples = 1
    bpy.ops.render.render(write_still=True)
    dark = read(out + "-tmp.exr")
    os.remove(out + "-tmp.exr")
    pick = lambda d, k: next(d[c] for c in d if c.endswith(k))
    rgb = np.dstack([pick(light, "Combined." + c) for c in "RGB"])
    return finish(rgb, pick(light, "Combined.A"), pick(light, "team.X") if any(c.endswith("team.X") for c in light) else pick(light, "team.V"),
                  pick(dark, "Combined.A"), m, times, (len(headings), len(shapes)), cell)


def finish(rgb, alpha, team, dark, m, times, grid, cell):
    h, w = alpha.shape[0] // times, alpha.shape[1] // times
    box = lambda v: v.reshape(h, times, w, times, -1).mean((1, 3))
    a = box(alpha)[..., 0]
    cover = np.maximum(a, 1e-6)[..., None]
    c = np.clip(box(rgb) / cover, 0, None)
    team = box(team)[..., 0] / cover[..., 0]
    solid = a >= .5
    if m["sharp"]:
        p, q = np.pad(c * solid[..., None], ((1, 1), (1, 1), (0, 0))), np.pad(solid, 1).astype(float)[..., None]
        s = sum(p[y:y + h, x:x + w] for y in range(3) for x in range(3)) / np.maximum(sum(q[y:y + h, x:x + w] for y in range(3) for x in range(3)), 1)
        c = c + (c - s) * m["sharp"]
    n = (2 ** np.array(m["bits"]) - 1)
    c = np.round(np.clip(c, 0, 1) * n) / n * 255
    mine = solid & (team > .5)
    body, grey = np.zeros((h, w, 4), np.uint8), np.zeros((h, w), np.uint8)
    body[solid & ~mine] = np.concatenate([c, np.full((h, w, 1), 255)], 2)[solid & ~mine]
    grey[mine] = np.maximum(c.mean(2), 1)[mine]
    for _ in range(2 * times // 3):  # their shadows are a little thinner than the figures
        q = np.pad(dark, 1)
        dark = np.minimum.reduce([dark, q[:-2, 1:-1], q[2:, 1:-1], q[1:-1, :-2], q[1:-1, 2:]])
    fallen = (box(dark)[..., 0] >= .5) & ~solid
    cut = lambda v: v.reshape(grid[0], cell[1], grid[1], cell[0], *v.shape[2:]).swapaxes(1, 2)
    return cut(body), cut(grey), cut(fallen)
