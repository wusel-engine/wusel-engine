# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The wares, plants and ponds of Widelands for the look of The Settlers IV: pictures of our own models for the 3D view
(`../wild`: `wares_widelands.py`, `things_widelands.py` …), seen and lit as the houses of `iv.py`.
blender -b --factory-startup --python glb4.py -- FOLDER_OF_MODELS OUT [NAME…]       NAME: wares/marble, things/blueberries
Writes OUT/NAME-x4.png (things: NAME-STAGE) and -fallen.npy, the triangles of the shadow; `small_glb4.py` makes the pictures."""
import json
import math
import os
import struct
import sys
import tempfile
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import bpy
import numpy as np
import stage
from four import LIGHT4

TIMES = 4
FIELD = 56 / 6 / .5                    # pixels of the picture for a length of the 3D view
THINGS = "blackroot", "cassava", "cocoa", "fishpond-dry", "fishpond-young", "fishpond", "dike", "blueberries", "blackcurrants", \
    "redcurrants", "hackberries", "juniper", "raspberries", "seabuckthorn", "stinktree", "strawberries"
KINDS = {5126: "<f4", 5121: "u1", 5125: "<u4", 5123: "<u2"}
WIDE = dict(SCALAR=1, VEC2=2, VEC3=3, VEC4=4)
COS = math.sqrt(.5)


class Model:
    def __init__(self, path):
        with open(path, "rb") as f:
            data = f.read()
        size = struct.unpack("<I", data[12:16])[0]
        self.about, self.data = json.loads(data[20:20 + size]), data[28 + size:]

    def part(self, view):
        v = self.about["bufferViews"][view]
        at = v.get("byteOffset", 0)
        return self.data[at:at + v["byteLength"]], v.get("byteStride")

    def numbers(self, n):
        a = self.about["accessors"][n]
        data, stride = self.part(a["bufferView"])
        kind, wide = np.dtype(KINDS[a["componentType"]]), WIDE[a["type"]]
        rows = np.ndarray((a["count"], wide), kind, data, a.get("byteOffset", 0), (stride or kind.itemsize * wide, kind.itemsize))
        return rows / np.iinfo(kind).max if a.get("normalized") else rows

    def image(self, texture):
        about = self.about["images"][self.about["textures"][texture]["source"]]
        with tempfile.NamedTemporaryFile(suffix=".png", delete=False) as f:
            f.write(self.part(about["bufferView"])[0])
        image = bpy.data.images.load(f.name)
        image.pack()
        os.unlink(f.name)
        return image

    def material(self, n):
        about = self.about["materials"][n]
        pbr = about.get("pbrMetallicRoughness", {})
        m = bpy.data.materials.new(about.get("name", "m"))
        m.use_nodes = True
        nodes, links = m.node_tree.nodes, m.node_tree.links
        skin = nodes["Principled BSDF"]
        skin.inputs["Roughness"].default_value = .8
        colour = nodes.new("ShaderNodeVertexColor")
        colour.layer_name = "colour"
        out = colour.outputs["Color"]
        if "baseColorTexture" in pbr:
            picture = nodes.new("ShaderNodeTexImage")
            picture.image = self.image(pbr["baseColorTexture"]["index"])
            both = nodes.new("ShaderNodeMix")
            both.data_type, both.blend_type = "RGBA", "MULTIPLY"
            one, two = [i for i in both.inputs if i.type == "RGBA"]
            next(i for i in both.inputs if i.name == "Factor" and i.type == "VALUE").default_value = 1
            links.new(out, one)
            links.new(picture.outputs["Color"], two)
            out = next(o for o in both.outputs if o.type == "RGBA")
            if about.get("alphaMode") == "MASK":
                cut = nodes.new("ShaderNodeMath")
                cut.operation, cut.inputs[1].default_value = "GREATER_THAN", about.get("alphaCutoff", .5)
                links.new(picture.outputs["Alpha"], cut.inputs[0])
                links.new(cut.outputs[0], skin.inputs["Alpha"])
        links.new(out, skin.inputs["Base Color"])
        return m

    def parts(self, mesh, turn):
        """Each material's part, its corners as the camera's world has them, and its triangles."""
        shapes = []
        for p in self.about["meshes"][mesh]["primitives"]:
            has = p["attributes"]
            x, y, z = self.numbers(has["POSITION"]).astype(float).T
            c, s = math.cos(turn), math.sin(turn)
            x, back = c * x + s * z, s * x - c * z
            at = np.stack([COS * (x + back), COS * (back - x), y], 1)
            corners = self.numbers(p["indices"]).reshape(-1, 3).astype(int)
            shapes.append((p, at, corners))
        return shapes


def show(model, mesh, out, turn=0.0, scale=1.0, longest=None):
    stage.reset()
    shapes = model.parts(mesh, turn)
    points = np.concatenate([at[corners.reshape(-1)] for _, at, corners in shapes])
    a, e = math.radians(45), math.radians(42)
    right = np.array([math.cos(a), -math.sin(a), 0])
    up = np.array([math.sin(a) * math.sin(e), math.cos(a) * math.sin(e), math.cos(e)])
    lift = 0.0
    if longest:
        seen = np.stack([points @ right, points @ up], 1)
        scale = longest / np.ptp(seen, 0).max()
        lift = -points[:, 2].min() * scale       # wares lie on the ground
    points = points * scale + (0, 0, lift)
    for p, at, corners in shapes:
        at = at * scale + (0, 0, lift)
        me = bpy.data.meshes.new("m")
        me.from_pydata(at.tolist(), [], corners.tolist())
        loops = corners.reshape(-1)
        has = p["attributes"]
        if "TEXCOORD_0" in has:
            uv = model.numbers(has["TEXCOORD_0"]).astype(float)[loops]
            uv[:, 1] = 1 - uv[:, 1]
            me.uv_layers.new(name="uv").data.foreach_set("uv", uv.reshape(-1))
        colour = np.ones((len(loops), 4))
        if "COLOR_0" in has:
            rows = model.numbers(has["COLOR_0"])[loops]
            colour[:, :3] = rows[:, :3]
        me.color_attributes.new("colour", "FLOAT_COLOR", "CORNER").data.foreach_set("color", colour.reshape(-1))
        me.polygons.foreach_set("use_smooth", [True] * len(me.polygons))
        me.materials.append(model.material(p["material"]))
        o = bpy.data.objects.new("m", me)
        bpy.context.collection.objects.link(o)
    # as large as it has to be, with the shadow
    t = np.array(LIGHT4) / -LIGHT4[2]
    low = points + np.maximum(points[:, 2:], 0) * t
    low[:, 2] = 0
    x, y = np.concatenate([points, low]) @ right, np.concatenate([points, low]) @ up
    left, below = math.floor(-x.min()) + 3, math.floor(-y.min()) + 3
    size = left + math.ceil(x.max()) + 3, below + math.ceil(y.max()) + 3
    corner = left, size[1] - below
    np.save(f"{out}-fallen.npy", np.stack([corner[0] + low @ right, corner[1] - low @ up], -1).reshape(-1, 3, 2).astype(np.float32))
    with open(f"{out}.json", "w") as f:
        json.dump(dict(size=size, origin=corner), f)
    stage.camera(42, 45, size, corner)
    stage.light(LIGHT4, 4.2, (1, .95, .88), .45, 3)
    s = bpy.context.scene
    s.render.engine, s.cycles.device, s.cycles.samples, s.cycles.use_denoising = "CYCLES", "CPU", 48, False
    s.cycles.max_bounces = 2
    s.render.film_transparent = True
    s.render.resolution_x, s.render.resolution_y, s.render.resolution_percentage = size[0] * TIMES, size[1] * TIMES, 100
    s.view_settings.view_transform = "Standard"
    s.render.image_settings.file_format, s.render.image_settings.color_mode = "PNG", "RGBA"
    s.render.threads_mode, s.render.threads = "FIXED", int(os.environ.get("THREADS", 3))
    s.render.filepath = f"{out}-x{TIMES}.png"
    bpy.ops.render.render(write_still=True)


def main(folder, out, names):
    if not names:
        names = sorted("wares/" + f[:-4] for f in os.listdir(f"{folder}/wares") if f.endswith(".glb")) + [f"things/{n}" for n in THINGS]
    for name in names:
        model, short = Model(f"{folder}/{name}.glb"), name.split("/")[1]
        if name.startswith("wares/"):
            arms = short.startswith(("ax", "sword", "spear", "trident", "lance", "hook", "machete"))
            show(model, 0, f"{out}/ware-{short}", longest=44 if arms else 33)
            continue
        meshes = [m["name"] for m in model.about["meshes"]]
        for stage_ in range(8):
            if f"{stage_}.near" in meshes:
                show(model, meshes.index(f"{stage_}.near"), f"{out}/thing-{short}-{stage_}", scale=FIELD)


if __name__ == "__main__":
    folder, out, *names = sys.argv[sys.argv.index("--") + 1:]
    os.makedirs(out, exist_ok=True)
    main(folder, out, names)
