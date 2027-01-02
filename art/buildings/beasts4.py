# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The pack animals of Widelands for the look of The Settlers IV: pictures of our models for the 3D view (`../wild/beasts_more.py`).
blender -b --factory-startup --python beasts4.py -- FOLDER_OF_MODELS OUT [NAME…]          then, with numpy and Pillow:
python beasts4.py OUT CRATE         writes CRATE/folk/beasts4.png and src/beasts4_table.rs: a row for each animal and direction"""
import json
import math
import os
import sys
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

NAMES = "ox", "horse", "reindeer", "tapir"       # as `folk::Beast`
STEPS, TIMES = 8, 4
SIZE, CORNER = (96, 84), (44, 56)
ROOM = 24                                        # more to the right, where the shadow falls
FIELD = 56 / 6 / .5                              # as in `glb4.py`
# where they go on the picture, from the east clockwise; the slanted roads of The Settlers II seen from 42 degrees
WAYS = [0, -56, -124, 180, 124, 56]


def render(folder, out, names):
    import bpy
    import stage
    from four import LIGHT4
    a, e = math.radians(45), math.radians(42)
    right = np.array([math.cos(a), -math.sin(a), 0])
    up = np.array([math.sin(a) * math.sin(e), math.cos(a) * math.sin(e), math.cos(e)])
    t = np.array(LIGHT4) / -LIGHT4[2]
    for name in names or NAMES:
        stage.reset()
        bpy.ops.import_scene.gltf(filepath=f"{folder}/beasts/{name}.glb")
        s = bpy.context.scene
        rig = next(o for o in s.objects if o.type == "ARMATURE")
        body = [o for o in s.objects if o.type == "MESH" and any(m.type == "ARMATURE" for m in o.modifiers)]
        for o in list(s.objects):                # shapes that only show the bones
            if o.type == "MESH" and o not in body:
                bpy.data.objects.remove(o)
        walk = next(x for x in bpy.data.actions if x.name.startswith("walk"))
        for track in rig.animation_data.nla_tracks:
            track.mute = True
        rig.animation_data.action = walk
        if getattr(walk, "slots", None):
            rig.animation_data.action_slot = walk.slots[0]
        pole = bpy.data.objects.new("pole", None)
        s.collection.objects.link(pole)
        rig.parent = pole
        pole.scale = [FIELD] * 3
        stage.camera(42, 45, SIZE, CORNER)
        stage.light(LIGHT4, 4.2, (1, .95, .88), .45, 3)
        s.render.engine, s.cycles.device, s.cycles.samples, s.cycles.use_denoising = "CYCLES", "CPU", 24, False
        s.cycles.max_bounces = 2
        s.render.film_transparent = True
        s.render.resolution_x, s.render.resolution_y, s.render.resolution_percentage = SIZE[0] * TIMES, SIZE[1] * TIMES, 100
        s.view_settings.view_transform = "Standard"
        s.render.image_settings.file_format, s.render.image_settings.color_mode = "PNG", "RGBA"
        s.render.threads_mode, s.render.threads = "FIXED", int(os.environ.get("THREADS", 3))
        begin, end = walk.frame_range
        loads = []
        for way, angle in enumerate(WAYS):
            pole.rotation_euler = (0, 0, math.radians(angle + 45))
            for step in range(STEPS):
                now = begin + (end - begin) * step / STEPS
                s.frame_set(int(now), subframe=now % 1)
                graph = bpy.context.evaluated_depsgraph_get()
                corners = []
                for o in body:
                    seen = o.evaluated_get(graph)
                    me = seen.to_mesh()
                    me.calc_loop_triangles()
                    at = np.empty(len(me.vertices) * 3)
                    me.vertices.foreach_get("co", at)
                    m = np.array(seen.matrix_world)
                    at = at.reshape(-1, 3) @ m[:3, :3].T + m[:3, 3]
                    tri = np.empty(len(me.loop_triangles) * 3, int)
                    me.loop_triangles.foreach_get("vertices", tri)
                    corners.append(at[tri])
                    seen.to_mesh_clear()
                points = np.concatenate(corners)
                # its back, in the middle between chest and tail
                near = points[np.hypot(points[:, 0], points[:, 1]) < .22 * FIELD]
                back = np.array([0, 0, near[:, 2].max()])
                loads.append([round(float(back @ right)), round(-float(back @ up))])
                low = points + np.maximum(points[:, 2:], 0) * t
                low[:, 2] = 0
                flat = np.stack([CORNER[0] + low @ right, CORNER[1] - low @ up], -1)
                file = f"{out}/beast-{name}-{way}{step}"
                np.save(f"{file}-fallen.npy", flat.reshape(-1, 3, 2).astype(np.float32))
                s.render.filepath = f"{file}-x{TIMES}.png"
                bpy.ops.render.render(write_still=True)
        with open(f"{out}/beast-{name}.json", "w") as f:
            json.dump(loads, f)
        print(name, loads[0], loads[8])


def pack(out, crate):
    from PIL import Image
    from finish4 import fallen, small
    w, h = SIZE[0] + ROOM, SIZE[1]
    sheet, loads = np.zeros((h * len(NAMES) * 6, w * STEPS, 4), np.uint8), []
    for n, name in enumerate(NAMES):
        with open(f"{out}/beast-{name}.json") as f:
            at = json.load(f)
        loads.append([at[way * STEPS:(way + 1) * STEPS] for way in range(6)])
        for way in range(6):
            for step in range(STEPS):
                file = f"beast-{name}-{way}{step}"
                rgb, solid = small(out, file, TIMES, gain=1.2, black=.03, sharp=.45, edge=.55)
                rgb, solid = np.pad(rgb, ((0, 0), (0, ROOM), (0, 0))), np.pad(solid, ((0, 0), (0, ROOM)))
                dark = fallen(out, file, h, w, solid)
                y, x = (n * 6 + way) * h, step * w
                sheet[y:y + h, x:x + w] = np.dstack([np.where(solid[..., None], rgb, 0), np.where(solid, 255, np.where(dark, 128, 0))])
    Image.fromarray(sheet).save(f"{crate}/folk/beasts4.png", optimize=True)
    print(os.path.getsize(f"{crate}/folk/beasts4.png"))
    with open(f"{crate}/src/beasts4_table.rs", "w") as f:
        f.write("// SPDX-License-Identifier: GPL-3.0-or-later\n\n//! Written by `art/buildings/beasts4.py`.\n\nuse crate::sheet::Sheet;\n\n")
        f.write(f'pub static BEASTS: Sheet = Sheet::new(include_bytes!("../folk/beasts4.png"), [{len(NAMES) * 6}, {STEPS}], [{CORNER[0]}, {CORNER[1]}]);\n\n')
        f.write(f"/// Where their backs are, from their point, for each animal, direction and step.\n#[rustfmt::skip]\npub static BACKS: [[[[i8; 2]; {STEPS}]; 6]; {len(NAMES)}] = [\n")
        for animal in loads:
            f.write("    [\n" + "".join(f"        {way},\n" for way in animal) + "    ],\n")
        f.write("];\n")


if __name__ == "__main__":
    if "--" in sys.argv:
        folder, out, *names = sys.argv[sys.argv.index("--") + 1:]
        os.makedirs(out, exist_ok=True)
        render(folder, out, names)
    else:
        pack(*sys.argv[1:3])
