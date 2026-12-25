# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""`finish4.py` for the buildings of `iv.py`: small4.py FOLDER NAME-house|frame TIMES [key=value…]"""
import sys
import numpy as np
from finish4 import fallen, small
from looks import FOUR
from PIL import Image

# light and contrast, measured beside the buildings of the tribe; for one building where it needs its own
TRIBE = dict(
    roman4=dict(FOUR, gain=1.12, black=.05),
    viking4=dict(FOUR, gain=1.55, black=.07, sharp=.55, seam=.4, color=1.0),
    mayan4=dict(FOUR, gain=1.02, black=.08, sharp=.3),
    trojan4=dict(FOUR, gain=1.12, black=.08, sharp=.25, seam=.3))
ONE = {
    "roman4-store": dict(gain=1.22, gamma=1.2),
    "viking4-store": dict(gain=1.25, gamma=1.1, sharp=.3, seam=.45),
    "mayan4-store": dict(gain=1.2, gamma=1.2, sharp=.25, seam=.4, color=.95),
    "trojan4-store": dict(gain=1.34, gamma=1.2, seam=.4, color=.9),
    "roman4-gems": dict(gain=1.3),
    "trojan4-gems": dict(gain=1.22),
    "trojan4-lab": dict(gain=1.22),
    "mayan4-gems": dict(gain=1.2),
    "mayan4-lab": dict(gain=1.25),
    "mayan4-head": dict(gain=1.24, gamma=1.1),
    "roman4-guard": dict(gain=1.32, black=.06, color=.88),
    "roman4-cata": dict(gain=1.2, black=.06, color=.85),
    "viking4-head": dict(gain=1.4),
    "viking4-guard": dict(gain=1.8),
    "viking4-cata": dict(gain=1.4),
    "mayan4-guard": dict(gain=1.2, gamma=1.1),
    "mayan4-cata": dict(gain=1.02, color=.9),
    "trojan4-head": dict(gain=1.18),
    "trojan4-guard": dict(gain=1.26, color=.82),
    "trojan4-cata": dict(gain=1.0),
    "roman4-skinner": dict(gain=1.02, color=.8),
    "roman4-tannery": dict(gain=1.04, color=.8),
    "roman4-leather": dict(color=.8),
    "roman4-winery": dict(gain=1.2, color=.85),
    "viking4-skinner": dict(gain=1.15, color=.95),
    "viking4-tannery": dict(gain=1.15, color=.95),
    "viking4-leather": dict(gain=1.35),
    "viking4-winery": dict(gain=1.35),
    "mayan4-skinner": dict(gain=1.25, gamma=1.05, color=.95),
    "mayan4-tannery": dict(color=.9),
    "mayan4-leather": dict(gain=1.25, gamma=1.08, color=.88),
    "mayan4-winery": dict(gain=1.35, gamma=1.15),
    "mayan4-vineyard": dict(gain=1.15, gamma=1.1),
    "trojan4-skinner": dict(gain=1.3, color=.9),
    "trojan4-tannery": dict(gain=1.4, gamma=1.15, color=.95),
    "trojan4-vineyard": dict(gain=1.35, gamma=1.15),
}

if __name__ == "__main__":
    folder, name, times = sys.argv[1:4]
    building = name.rsplit("-", 1)[0]
    options = dict(TRIBE[building.split("-")[0]], **ONE.get(building, {}))
    options.update((k, float(v)) for k, v in (a.split("=") for a in sys.argv[4:]))
    dark = int(options.pop("shadow"))
    rgb, solid = small(folder, name, int(times), **options)
    h, w = solid.shape
    Image.fromarray(np.dstack([rgb, np.where(solid, 255, 0).astype(np.uint8)])).save(f"{folder}/{name}.png")
    s = fallen(folder, name, h, w, solid)
    Image.fromarray(np.dstack([np.zeros((h, w, 3), np.uint8), np.where(s, dark, 0).astype(np.uint8)])).save(f"{folder}/{name}-shadow.png")
