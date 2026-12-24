# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""What moves on the village (Blender's Python): strips.py SCENE.json SPRITES.png OUT PREFIX [SHIP.png] [NEAR.npy]
Cuts the sheet of sprites.py into one WebP for each settler and prints the `[moving …]` parts for village.scene."""
import json, math, os, sys
from PIL import Image

scene, sheet, out, prefix, *more = sys.argv[1:]
where, im, of = json.load(open(scene)), Image.open(sheet).convert("RGBA"), json.load(open(sheet[:-4] + ".json"))
(C, D), (fx, fy), rows = of["cell"], of["foot"], [json.dumps(r) for r in of["rows"]]
fit = where["scale"] / of["scale"]                         # the sheet is made for the largest scene
near = lambda y: round(((y - 540) * 1.1106 / where["scale"] + 400) / 960 * 255) + 4
total, done = 0, set()


def save(picture, name):
    global total
    to = os.path.join(out, f"{name}.webp")
    picture.save(to, quality=84, alpha_quality=90, method=6)
    total += os.path.getsize(to)


def moving(name, **k):
    print(f"[moving {name}]")
    for a, b in k.items():
        print(f"{a} = {b}")
    print()


counts = {}
for m in where["movers"]:
    kind, move, head, team, size = m["row"]
    counts[kind[-5:]] = n = counts.get(kind[-5:], 0) + 1
    name = f"{kind.split('-')[-1]}{n}"
    if m["go"]:
        there = sorted([head, (head + 180) % 360], key=lambda h: -math.cos(math.radians(h)))
        use = [rows.index(json.dumps([kind, move, h, team, size])) for h in there]
    else:
        use = [rows.index(json.dumps(m["row"]))]
    strip_ = "mover" + "-".join(map(str, use))
    if strip_ not in done:
        strip = Image.new("RGBA", (C * 12, D * len(use)))
        for j, r in enumerate(use):
            strip.paste(im.crop((0, r * D, C * 12, r * D + D)), (0, j * D))
        done.add(strip_)
        save(strip, strip_)
    k = dict(picture=f"village.{strip_}", frames=12, size=f"{C * fit:.0f} {D * fit:.0f}", pin=f"{fx} {fy}", pictures=12)
    x, y = m["x"], m["y"]
    if m["go"]:
        long = m.get("stop", 170)
        t = math.radians(head)
        x1, y1 = x + math.cos(t) * long, y + math.sin(t) * .67 * long
        k.update(rows=2, path=f"{x:.0f},{y:.0f},{near(y)} {x1:.0f},{y1:.0f},{near(y1)}", speed=round(m["go"]), pause=1.5, back="true")
    else:
        k.update(path=f"{x:.0f},{y:.0f},{near(y) + (12 if kind != 'flag' else 6)}", pictures=8 if kind == "flag" else 12)
    moving(name, **k)
if more and more[0].endswith(".png"):
    ship = Image.open(more[0]).convert("RGBA")
    save(ship, prefix + "ship")
    q = where["ship"]
    moving("ship", picture=f"village.{prefix}ship", size=f"{ship.width} {ship.height}", pin=f"{of['ship'][0]} {of['ship'][1]}", path=f"{q['x']},{q['y']},{near(q['y']) + 8}", bob="1.6 5.5")
for n, (x, y, k) in enumerate(where.get("smoke", [])):
    moving(f"smoke{n + 1}", picture="village.puff", size=f"{26 * k:.0f} {26 * k:.0f}", path=f"{x:.0f},{y:.0f},255", many=7, life=6.5, drift=f"{26 * k:.0f} {-74 * k:.0f}", grows=2.6)
print(f"# together {total / 1024:.0f} kB", file=sys.stderr)
