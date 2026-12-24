# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The light round a house one points at (Blender's Python): glow.py MASKS OUT PREFIX
Every picture of MASKS (scene.py … mask=HOUSE) becomes a small WebP that is added to the village. Prints the lines for
village.scene."""
import os, sys
from PIL import Image, ImageChops, ImageDraw, ImageFilter as F

src, out, prefix = sys.argv[1:4]
WARM = (255, 206, 104)
for f in sorted(os.listdir(src)):
    if not f.startswith(prefix) or not f.endswith(".png"):
        continue
    name = f[len(prefix):-4]
    a = Image.open(os.path.join(src, f)).convert("RGBA").getchannel("A").filter(F.MaxFilter(5)).filter(F.MinFilter(5))
    hole = ImageChops.invert(a.point(lambda v: 255 if v > 100 else 0))
    for corner in ((0, 0), (a.width - 1, 0), (0, a.height - 1), (a.width - 1, a.height - 1)):
        if hole.getpixel(corner):
            ImageDraw.floodfill(hole, corner, 0)            # what is still white is a hole in the house
    a = ImageChops.lighter(a, hole.filter(F.MaxFilter(3)))
    # a bright line along the edge, a wide soft glow outside, a breath of light on the house itself
    line = ImageChops.subtract(a.filter(F.MaxFilter(5)), a.filter(F.MinFilter(3))).filter(F.GaussianBlur(1.1))
    soft = ImageChops.subtract(a.filter(F.MaxFilter(9)).filter(F.GaussianBlur(9)), a)
    g = ImageChops.add(ImageChops.add(line.point(lambda v: int(v * .95)), soft.point(lambda v: int(v * .6))), a.point(lambda v: int(v * .13)))
    x0, y0, x1, y1 = g.getbbox()
    x0, y0, x1, y1 = x0 // 2 * 2, y0 // 2 * 2, min(a.width, x1 + x1 % 2), min(a.height, y1 + y1 % 2)
    g = g.crop((x0, y0, x1, y1))
    im = Image.merge("RGB", [g.point(lambda v, c=c: v * c // 255) for c in WARM])
    to = f"{prefix}lit-{name}.webp"
    im.save(os.path.join(out, to), quality=82, method=6)
    print(f"{name}: lit = village.{to[:-5]} {x0} {y0} {x1 - x0} {y1 - y0} light   # {os.path.getsize(os.path.join(out, to)) // 1024} kB")
