# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Whoever is at this screen and the guests from afar, one picture of equal cells with shadows:
blender -b --python party.py -- OUT.png [samples] [evening]
Rows: 20 colours standing (2 rows of 10), waving (2), waving on (2), then a free place and 8 pictures of the fire, then 10 tents."""
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from camp import *
from moves import stand

a = sys.argv[sys.argv.index("--") + 1:]
evening = "evening" in a
SCALE, LEFT, RIGHT_, ABOVE, BELOW = 2.25, 34, 44, 53, 15   # units round the feet
fresh()
tribe(four.roman)
light(**(EVENING if evening else DAY))
C, D = round((LEFT + RIGHT_) * SCALE), round((ABOVE + BELOW) * SCALE)
v = View(C * 10, D * 8, SCALE)
at_ = lambda i, j: v.at(i * C + LEFT * SCALE, j * D + ABOVE * SCALE)
POSES = ((lambda b: stand(b)), (lambda b: stand(b, handR=(1.6, -8.4, 8.6), elbowR=(0, -1, -.2), handL=(1.2, 6.4, -8.0))),
         (lambda b: stand(b, handR=(1.4, -5.0, 10.4), elbowR=(0, -1, -.2), handL=(1.2, 6.4, -8.0))))
for j, pose in enumerate(POSES):
    for i, kind in enumerate(FOLK):
        p = at_(i % 10, j * 2 + i // 10)
        b = p + RIGHT * BANNER[0] + FRONT * (BANNER[1] / math.sin(E))
        put(thing("place", place), p)
        put(thing("pole", pole), b)
        put(thing(f"cloth{i}", banner_cloth, linear(COLORS[i]), 21, 25, i * 1.3), b)
        posed(kind, f"p{j}", pose, p + UP * 2.2, 90 if j == 0 else 100, COLORS[i], 1.44 if kind.startswith("s4") else 1.42 if "amazon" in kind else 1.55)
p = at_(0, 6)
put(thing("place", place), p)
put(thing("pole", pole), p + RIGHT * BANNER[0] + FRONT * (BANNER[1] / math.sin(E)))
for i in range(8):
    put(thing(f"fire{i}", campfire, i), at_(1 + i, 6))
    lamp(at_(1 + i, 6) + UP * 18 + FRONT * 4, 9000 if not evening else 60000, (1, .5, .16), 5)
for i, c in enumerate(GUESTS):
    put(thing(f"tent{i}", tent, linear(c)), at_(i, 7) + FRONT * 5, size=.76)
bpy.ops.mesh.primitive_plane_add(size=9000)
bpy.context.object.is_shadow_catcher = True
v.camera()
render(a[0], v.w, v.h, int(a[1]), transparent=True)
json.dump(dict(cell=[C, D], foot=[LEFT * SCALE, ABOVE * SCALE], scale=SCALE), open(a[0].rsplit(".", 1)[0] + ".json", "w"))
