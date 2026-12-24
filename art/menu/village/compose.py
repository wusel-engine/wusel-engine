# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Sets the sprites on the village (with Blender's Python): compose.py SCENE.png SPRITES.png SHIP.png OUT.png            one picture
compose.py SCENE.png SPRITES.png SHIP.png OUT.mp4 OVERLAY.png [seconds]                                             a clip"""
import json, math, os, subprocess, sys
import numpy as np
from PIL import Image, ImageFilter

bg, sheet, ship, out = sys.argv[1:5]
where, sp = json.load(open(bg.rsplit(".", 1)[0] + ".json")), json.load(open(sheet.rsplit(".", 1)[0] + ".json"))
base = Image.open(bg).convert("RGB")
(C, D), rows, S = sp["cell"], sp["rows"], Image.open(sheet).convert("RGBA")
(FX, FY), (SX, SY) = sp["foot"], sp["ship"]
W, H = base.size
SHIP = Image.open(ship).convert("RGBA")
full = 2400 if where["scale"] > 2 else 1920
f = W / full                                             # tests are smaller
if f != 1:
    base = base.resize((full, 1080), Image.LANCZOS)
cells = {(j, i): S.crop((i * C, j * D, (i + 1) * C, (j + 1) * D)) for j in range(len(rows)) for i in range(12)}
SMOKE = where.get("smoke", [])
# how near every pixel of the village is, so that a house hides who walks behind it
E, SC = math.radians(42), where["scale"]
DEPTH = np.load(bg.rsplit(".", 1)[0] + "-depth.npy") if os.path.exists(bg.rsplit(".", 1)[0] + "-depth.npy") else None
if DEPTH is not None and DEPTH.shape != (1080, full):
    DEPTH = np.asarray(Image.fromarray(DEPTH.astype(np.float32)).resize((full, 1080), Image.NEAREST))
ground = lambda y: (y - 540) / SC / math.sin(E) * math.cos(E)


def seen(sprite, x, y, feet):
    """The sprite set down with its corner at x, y, without what stands in front of its feet's place."""
    if DEPTH is None:
        return sprite
    w, h = sprite.size
    a = np.asarray(sprite).copy()
    x0, y0, x1, y1 = max(0, x), max(0, y), min(full, x + w), min(1080, y + h)
    if x0 >= x1 or y0 >= y1:
        return sprite
    ys = np.arange(y0, y1)
    near = np.maximum(ground(feet) + (feet - ys) / SC / math.cos(E) * math.sin(E), ground(ys))[:, None]
    hide = DEPTH[y0:y1, x0:x1] > near + 9
    a[y0 - y:y1 - y, x0 - x:x1 - x, 3][hide] = 0
    return Image.fromarray(a)


def puff(img, x, y, r, a, c=(236, 234, 230)):
    d = Image.new("L", (int(r * 4), int(r * 4)), 0)
    yy, xx = np.mgrid[0:d.size[1], 0:d.size[0]]
    k = np.clip(1 - np.hypot(xx - r * 2, yy - r * 2) / (r * 1.7), 0, 1) ** 1.6 * a * 255
    img.paste(c, (int(x - r * 2), int(y - r * 2)), Image.fromarray(k.astype(np.uint8)))


def picture(t):
    """t in seconds."""
    img = base.copy()
    q = where["ship"]
    h = math.radians(q["heading"])
    go = -9 + 3.5 * t
    x, y = q["x"] + math.cos(h) * go, q["y"] + math.sin(h) * .67 * go + math.sin(t * 1.9) * 1.3
    s2 = SHIP.rotate(math.sin(t * 1.4) * .7, Image.BICUBIC, center=(SHIP.width * SX, SHIP.height * SY))
    k = where["scale"] * q["size"]
    for i in range(26):                                   # the wake
        u = i / 26
        for e in (-1, 1):
            wx = x + math.cos(h) * (-92 * k * .95 - u * 105)
            wy = y + math.sin(h) * .67 * (-92 * k * .95 - u * 105) + e * (5 + u * 20)
            puff(img, wx, wy, 5 + u * 7, .30 * (1 - u), (232, 246, 246))
    img.paste(s2, (int(round(x - SHIP.width * SX)), int(round(y - SHIP.height * SY))), s2)
    for m in sorted(where["movers"], key=lambda m: m["y"]):
        n = t * 12
        h = math.radians(m["head"])
        way = min(m["go"] * n / 12, m.get("stop", 1e9))   # who has arrived stands
        x, y = m["x"] + math.cos(h) * way, m["y"] + math.sin(h) * .67 * way
        c = cells[rows.index(m["row"]), 6 if way == m.get("stop") else int(m["frame"] + n) % 12]
        px, py = int(round(x - C * FX)), int(round(y - D * FY))
        c = seen(c, px, py, y)
        img.paste(c, (px, py), c)
    for sx, sy, size in SMOKE:
        for i in range(9):
            u = (i / 9 + t / 4.5) % 1
            puff(img, sx + u * 46 * size + math.sin(u * 7 + sx) * 4, sy - u * 74 * size, (6 + 20 * u) * size, .5 * (1 - u) * min(1, u * 8))
    return img


if out.endswith(".png"):
    picture(float(sys.argv[5]) if len(sys.argv) > 5 else 0).save(out)
    json.dump(where, open(out.rsplit(".", 1)[0] + ".json", "w"))
else:
    over = Image.open(sys.argv[5]).convert("RGBA")
    secs, fps = float(sys.argv[6]) if len(sys.argv) > 6 else 5, 24
    p = subprocess.Popen(["ffmpeg", "-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{full}x1080", "-r", str(fps), "-i", "-", "-an", "-c:v", "libx264", "-crf", "19", "-preset", "medium", "-threads", "3", "-pix_fmt", "yuv420p", "-movflags", "+faststart", out], stdin=subprocess.PIPE)
    for i in range(int(secs * fps)):
        im = picture(i / fps)
        im.paste(over, (0, 0), over)
        p.stdin.write(im.tobytes())
    p.stdin.close()
    p.wait()
