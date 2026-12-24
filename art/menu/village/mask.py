# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The outline of a house without holes and with a smooth edge (Blender's Python): mask.py IN.png OUT.png"""
import sys
from PIL import Image, ImageChops, ImageDraw, ImageFilter as F
a = Image.open(sys.argv[1]).convert("RGBA").getchannel("A").filter(F.MaxFilter(7)).filter(F.MinFilter(7))
b = ImageChops.invert(a.point(lambda v: 255 if v > 100 else 0))     # white: not the house
ImageDraw.floodfill(b, (0, 0), 0)                                  # what is still white is a hole
a = ImageChops.lighter(a, b.filter(F.MaxFilter(3))).filter(F.GaussianBlur(.8))
i = Image.new("RGBA", a.size, (255, 255, 255, 0))
i.putalpha(a)
i.save(sys.argv[2])
