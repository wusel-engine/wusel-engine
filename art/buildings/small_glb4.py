# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""What `glb4.py` rendered, as small pictures in one sheet for wares and one for what lies on the land:
small_glb4.py FOLDER [CRATE]        writes CRATE/folk/wares4.png, folk/land4.png and src/four_table.rs; without CRATE only FOLDER/*.png
A cell has the thing with alpha 255 and its shadow with alpha 128; all stand on the same point of their cells."""
import json
import os
import re
import sys
import numpy as np
from finish4 import fallen, small
from PIL import Image

HOME = os.path.dirname(os.path.abspath(__file__))
# in the order of `land::Thing`; the pond has a model for each stage
LAND = [[(n, s) for s in range(k)] for n, k in (("blackroot", 5), ("cassava", 5), ("cocoa", 4))]
LAND += [[("fishpond-dry", 0), ("fishpond-young", 0), ("fishpond", 0)], [("dike", 0)]]
LAND += [[(n, s) for s in range(4)] for n in ("blueberries", "blackcurrants", "redcurrants", "hackberries", "juniper", "raspberries",
                                              "seabuckthorn", "stinktree", "strawberries")]
WARE = dict(gain=1.25, gamma=1.0, black=.03, sharp=.5, color=1.1, edge=.5)
THING = dict(gain=1.2, gamma=1.0, black=.04, sharp=.45, color=1.05, edge=.6)


def names():
    """Those of the wares, as `Ware` of the crate counts them."""
    with open(f"{HOME}/../../crates/wusel-drawings/src/wares_table.rs") as f:
        return re.findall(r'"([a-z_]+)"', f.read().split("NAMES")[1].split("];")[0])


def one(folder, name, options):
    rgb, solid = small(folder, name, 4, **options)
    h, w = solid.shape
    dark = fallen(folder, name, h, w, solid)
    with open(f"{folder}/{name}.json") as f:
        point = json.load(f)["origin"]
    rgba = np.dstack([np.where(solid[..., None], rgb, 0), np.where(solid, 255, np.where(dark, 128, 0))]).astype(np.uint8)
    Image.fromarray(rgba).save(f"{folder}/{name}.png")
    return rgba, point


def sheet(cells, file, columns):
    """`cells`: rows of pictures with their points. Returns the cell's point."""
    flat = [c for row in cells for c in row]
    left, top = (max(p[i] for _, p in flat) for i in (0, 1))
    right = max(im.shape[1] - p[0] for im, p in flat)
    below = max(im.shape[0] - p[1] for im, p in flat)
    w, h = left + right, top + below
    out = np.zeros((h * len(cells), w * columns, 4), np.uint8)
    for r, row in enumerate(cells):
        for c, (im, p) in enumerate(row):
            y, x = r * h + top - p[1], c * w + left - p[0]
            out[y:y + im.shape[0], x:x + im.shape[1]] = im
    Image.fromarray(out).save(file, optimize=True)
    print(file, len(cells), columns, (w, h), os.path.getsize(file))
    return left, top


if __name__ == "__main__":
    folder, *crate = sys.argv[1:]
    nothing = np.zeros((1, 1, 4), np.uint8), (0, 0)      # empty buckets: the game's own
    other = dict(clay="clay-lump")
    wares = [[nothing if n == "buckets" else one(folder, f"ware-{other.get(n, n.replace('_', '-'))}", WARE)] for n in names()]
    land = [[one(folder, f"thing-{n}-{s}", THING) for n, s in row] for row in LAND]
    to = f"{crate[0]}/folk" if crate else folder
    a, b = sheet(wares, f"{to}/wares4.png", 1), sheet(land, f"{to}/land4.png", 5)
    if crate:
        line = lambda what, name, rows, columns, at: \
            f'\npub static {what}: Sheet = Sheet::new(include_bytes!("../folk/{name}.png"), [{rows}, {columns}], [{at[0]}, {at[1]}]);\n'
        with open(f"{crate[0]}/src/four_table.rs", "w") as f:
            f.write("// SPDX-License-Identifier: GPL-3.0-or-later\n\n//! Written by `art/buildings/small_glb4.py`.\n\nuse crate::sheet::Sheet;\n")
            f.write(line("WARES", "wares4", len(wares), 1, a) + line("LAND", "land4", len(land), 5, b))
