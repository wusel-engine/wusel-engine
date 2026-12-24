# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""All that moves on the village, twelve frames each, with its shadow: blender -b --python sprites.py -- SCENE.json[,SCENE.json] OUT.png
[samples] [evening] [ship]. Several scenes share one sheet, at the size of the largest."""
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from houses import *
import people

a = sys.argv[sys.argv.index("--") + 1:]
scenes = [json.load(open(f)) for f in a[0].split(",")]
where = max(scenes, key=lambda w: w["scale"])
where["movers"] = [m for w in scenes for m in w["movers"]]
evening = "evening" in a
scale = where["scale"]
FOOT, SHIP_X = .32, .34                                   # where the feet and the middle of the ship are in their pictures
fresh()
tribe(four.roman)


def catcher(z=0):
    bpy.ops.mesh.primitive_plane_add(size=9000, location=(0, 0, z))
    bpy.context.object.is_shadow_catcher = True


light(**(EVENING if evening else DAY))
if "ship" in a:
    from scene import ship_at
    q = where["ship"]
    v = View(int(640 * scale / 1.5), int(400 * scale / 1.5), scale)
    ship_at(v.at(v.w * SHIP_X, v.h * .72), q["heading"], q["size"])
    catcher(-3.6)
    v.camera()
    render(a[1], v.w, v.h, int(a[2]), transparent=True)
    sys.exit()
# who walks turns round at the end of the way: a row to the right, then one to the left
for m in list(where["movers"]):
    if m["go"]:
        kind, move, head, team, size = m["row"]
        there = [head, (head + 180) % 360]
        there.sort(key=lambda h: -math.cos(math.radians(h)))
        where["movers"] += [dict(row=[kind, move, h, team, size]) for h in there]
        where["movers"].remove(m)
rows = []
C, D = int(180 * scale / 1.5), int(100 * scale / 1.5)     # wide enough for the shadow
for m in where["movers"]:
    if m["row"] not in rows:
        rows.append(m["row"])
v = View(C * 12, D * len(rows), scale)
for j, (kind, move, head, team, size) in enumerate(rows):
    for i in range(12):
        p = v.at((i + FOOT) * C, (j + .78) * D)
        if kind == "flag":
            put(thing(f"flag{i}", flagpole, tuple(q / 235 for q in team), i * math.pi / 6), p)
        else:
            n = len(people.F[kind]["moves"][move](people.F[kind]["build"]))
            man(kind, move, (i % (n - 1)) + 1 if move.startswith("walk") else int(i * n / 12), p, head, tuple(team), size)
catcher()
v.camera()
render(a[1], v.w, v.h, int(a[2]), transparent=True)
json.dump(dict(rows=rows, cell=[C, D], foot=[FOOT, .78], ship=[SHIP_X, .72], scale=scale), open(a[1].rsplit(".", 1)[0] + ".json", "w"))
