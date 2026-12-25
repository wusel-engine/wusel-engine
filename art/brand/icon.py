# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The icon (compose.py) as the files the programs are built with:
python3 icon.py ICON.png SMALL.png
SMALL is the one with fewer and larger parts, for up to 32 pixels."""
import os
import sys
from PIL import Image

PACKAGING = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "packaging")
large, small = (Image.open(p).convert("RGBA") for p in sys.argv[1:3])
sizes = (16, 20, 24, 32, 40, 48, 64, 96, 128, 256)
all_ = [(small if n <= 32 else large).resize((n, n), Image.LANCZOS) for n in sizes]
all_[-1].save(os.path.join(PACKAGING, "windows", "icon.ico"), append_images=all_[:-1], sizes=[(n, n) for n in sizes])
large.resize((256, 256), Image.LANCZOS).save(os.path.join(PACKAGING, "icon.png"), optimize=True)
