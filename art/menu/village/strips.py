# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""What moves on the village (Blender's Python): strips.py SCENE.json SPRITES.png OUT PREFIX [SHIP.png] [NEAR.npy]
Cuts the sheet of sprites.py into one WebP for each settler and prints the `[moving …]` parts for village.scene."""
import json, math, os, sys
from PIL import Image

scene, sheet, out, prefix, *more = sys.argv[1:]
where, im, of = json.load(open(scene)), Image.open(sheet).convert("RGBA"), json.load(open(sheet[:-4] + ".json"))
# the ground they stand on leaves a haze
im.putalpha(im.getchannel("A").point(lambda a: max(0, round((a - 10) * 255 / 245))))
(C, D), (fx, fy), rows = of["cell"], of["foot"], [json.dumps(r) for r in of["rows"]]
fit = where["scale"] / of["scale"]                         # the sheet is made for the largest scene
near = lambda y: round(((y - 540) * 1.1106 / where["scale"] + 400) / 960 * 255) + 4
total, done = 0, {}


def save(picture, name):
    global total
    to = os.path.join(out, f"{name}.webp")
    picture.save(to, quality=80, alpha_quality=80, method=6)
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
        # no wider and higher than what is in any of its cells: all of it lies on the card
        cells = [[im.crop((i * C, r * D, i * C + C, r * D + D)) for i in range(12)] for r in use]
        seen = [c.getchannel("A").point(lambda a: 255 if a > 20 else 0).getbbox() for row in cells for c in row]
        x0, y0, x1, y1 = (f(b[i] for b in seen if b) for i, f in enumerate((min, min, max, max)))
        x0, y0, x1, y1 = max(0, x0 - 2), max(0, y0 - 2), min(C, x1 + 2), min(D, y1 + 2)
        w, h = x1 - x0, y1 - y0
        strip = Image.new("RGBA", (w * 12, h * len(use)))
        for j, row in enumerate(cells):
            for i, c in enumerate(row):
                strip.paste(c.crop((x0, y0, x1, y1)), (i * w, j * h))
        done[strip_] = dict(size=f"{w * fit:.1f} {h * fit:.1f}", pin=f"{(fx * C - x0) / w:.3f} {(fy * D - y0) / h:.3f}")
        save(strip, strip_)
    k = dict(picture=f"village.{strip_}", frames=12, **done[strip_], pictures=12)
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
