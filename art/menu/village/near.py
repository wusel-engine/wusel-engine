# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""How near everything on the village is, for walkers who go behind a house (Blender's Python):
near.py DEPTH.npy OUT NAME: from what `scene.py … depth` has written, half as large, white is nearest. A * in NAME: a picture
for each shape of window, as pack.py cuts them."""
import os, sys
import numpy as np
from PIL import Image

src, out, name = sys.argv[1:4]
d = np.load(src)
# units towards the eye from the middle of the ground, as the numbers of `near` in strips.py
n = np.clip((d + 400) / 960 * 255, 0, 255).round().astype(np.uint8)
crops = {"tall": (320, 0, 1920, 1200), "wide": (0, 0, 2560, 1080)} if "*" in name else {"": (0, 0, d.shape[1], d.shape[0])}
for k, (x, y, w, h) in crops.items():
    # the nearest of four, so that nobody shines through a thin post
    a = n[y:y + h, x:x + w]
    a = np.maximum(np.maximum(a[::2, ::2], a[1::2, ::2]), np.maximum(a[::2, 1::2], a[1::2, 1::2]))
    a = a // 2 * 2                                         # half the steps are enough, and half the bytes
    to = os.path.join(out, name.replace("*", k) + ".webp")
    Image.fromarray(a).convert("RGB").save(to, lossless=True, quality=90, method=6)
    print(os.path.basename(to), a.shape, os.path.getsize(to) // 1024, "kB")
