# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The settler who walks to what somebody points at: blender -b --python walker.py -- OUT.png [samples]
Eight headings on the screen (the first to the right, then clockwise) of twelve steps, 160 pixels a cell for 106 units at 1080
lines. OUT.png has him in white, OUT.seat.png only his clothes, to be laid over in the colour of a person."""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from houses import *
import people

a = sys.argv[sys.argv.index("--") + 1:]
CELL, SCALE, SIZE, FEET = 160, 2.25, 1.9, .84              # FEET: how far down in a cell he stands
KIND, FIRST = "s4-roman-burner", 3                         # the first picture is the one in which his feet are side by side
N = len(people.F[KIND]["moves"]["walk"](people.F[KIND]["build"])) - 1


def sheet(team, path, shadow):
    fresh()
    tribe(four.roman)
    light(**DAY)
    v = View(CELL * 12, CELL * 8, SCALE)
    for j in range(8):
        t = math.tau * j / 8
        for i in range(12):
            man(KIND, "walk", (i + FIRST) % N + 1, v.at((i + .5) * CELL, (j + FEET) * CELL), math.degrees(math.atan2(math.sin(t) / .67, math.cos(t))), team, SIZE)
    if shadow:
        bpy.ops.mesh.primitive_plane_add(size=9000)
        bpy.context.object.is_shadow_catcher = True
    v.camera()
    render(path, v.w, v.h, int(a[1]) if len(a) > 1 else 16, transparent=True)
    i = bpy.data.images.load(path)
    q = np.empty(v.w * v.h * 4, np.float32)
    i.pixels.foreach_get(q)
    return q.reshape(v.h, v.w, 4)


base = a[0].rsplit(".", 1)[0]
white = sheet((235, 235, 235), a[0], True)
one, two = (sheet(c, f"{base}-{n}.png", False) for n, c in enumerate(((235, 20, 20), (20, 235, 20))))
# clothes are where the two differ; how bright they are in white is the light on them
far = np.abs(one[..., :3] - two[..., :3]).max(-1)
bright = white[..., :3].max(-1)
cloth = np.clip(far / np.maximum(bright * .82, .05), 0, 1) * one[..., 3]
out = np.empty_like(white)
out[..., :3], out[..., 3] = bright[..., None], cloth
i = bpy.data.images.new("seat", white.shape[1], white.shape[0], alpha=True)
i.pixels.foreach_set(out.ravel())
i.filepath_raw, i.file_format = base + ".seat.png", "PNG"
i.save()
for n in (0, 1):
    os.remove(f"{base}-{n}.png")
