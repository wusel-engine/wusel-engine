# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The signs of games.py (1.png … 4.png, w.png in FOLDER) into the crate of the menu, all cut alike, so that their ground and
their size stay the same: games_pack.py FOLDER"""
import os
import sys
from PIL import Image

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "crates", "wusel-menu", "signs")
all_ = {n: Image.open(os.path.join(sys.argv[1], f + ".png")).convert("RGBA") for n, f in zip(("s1", "s2", "s3", "s4", "wl"), "1234w")}
boxes = [i.getchannel("A").point(lambda a: 255 if a > 8 else 0).getbbox() for i in all_.values()]
box = (min(b[0] for b in boxes), min(b[1] for b in boxes), max(b[2] for b in boxes), max(b[3] for b in boxes))
os.makedirs(OUT, exist_ok=True)
for n, i in all_.items():
    f = os.path.join(OUT, n + ".webp")
    i.crop(box).save(f, quality=90, alpha_quality=95, method=6)
    print(n, box, os.path.getsize(f))
