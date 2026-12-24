# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Parts rendered again go into the picture with a soft edge (Blender's Python): paste.py PICTURE.png PART.png x0,y0,x1,y1 …"""
import sys
from PIL import Image, ImageDraw, ImageFilter
base = Image.open(sys.argv[1]).convert("RGB")
for part, box in zip(sys.argv[2::2], sys.argv[3::2]):
    x0, y0, x1, y1 = (int(q) for q in box.split(","))
    p = Image.open(part).convert("RGB")
    assert abs(p.width - (x1 - x0)) < 3 and abs(p.height - (y1 - y0)) < 3, p.size
    e = lambda at_edge: 0 if at_edge else 10
    m = Image.new("L", p.size, 0)
    ImageDraw.Draw(m).rectangle((e(x0 <= 0), e(y0 <= 0), p.width - e(x1 >= base.width), p.height - e(y1 >= base.height)), fill=255)
    base.paste(p, (x0, y0), m.filter(ImageFilter.GaussianBlur(4)))
base.save(sys.argv[1])
