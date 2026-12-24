# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Puts the sheets of `people2.py` and `animals2.py` into the crate `wusel-drawings`: pack_folk.py FOLDER_WITH_THE_SHEETS

Writes `folk/` there and `src/folk_table.rs`."""
import json
import os
import sys
from PIL import Image

HOME = os.path.dirname(os.path.abspath(__file__))
CRATE = os.path.join(HOME, "..", "..", "crates", "wusel-drawings")
sys.path.insert(0, os.path.join(HOME, "..", "buildings"))
sys.path.insert(0, HOME)
from animals2 import ANIMALS
from pack import small
from people2 import H, OX, OY, PEOPLE, W


def main(src):
    os.makedirs(f"{CRATE}/folk", exist_ok=True)
    where = f"[{OX}, {OY}]"

    def sheet(name, rows):
        im = Image.open(f"{src}/{name}.png")
        assert im.size == (8 * W, rows * H), name
        im, more = small(im)
        im.save(f"{CRATE}/folk/{name}.png", optimize=True, **more)
        return f'Sheet::new(include_bytes!("../folk/{name}.png"), [{rows}, 8], {where})'

    with open(f"{CRATE}/src/folk_table.rs", "w") as f:
        f.write("// SPDX-License-Identifier: GPL-3.0-or-later\n\n//! Written by `art/people/pack_folk.py`.\n\nuse crate::sheet::Sheet;\n\n")
        f.write("/// For each trade what is always worn, and what is only there while nothing else is carried.\n#[rustfmt::skip]\n")
        f.write(f"pub static OUTFITS: [[Sheet; 2]; {len(PEOPLE)}] = [\n")
        for name in PEOPLE:
            f.write(f"    [\n        {sheet(name + '-dress', 12)},\n        {sheet(name + '-tool', 12)},\n    ],\n")
        f.write(f"];\n\n#[rustfmt::skip]\npub static BEASTS: [Sheet; {len(ANIMALS)}] = [\n")
        for name in ANIMALS:
            f.write(f"    {sheet(name, 6)},\n")
        f.write("];\n\n/// Where the foot of the ware in the basket of a pack animal is, from its point, for each direction and step.\n#[rustfmt::skip]\n")
        f.write(f"pub static LOADS: [[[[i8; 2]; 8]; 6]; {len(ANIMALS)}] = [\n")
        for name in ANIMALS:
            with open(f"{src}/{name}.json") as g:
                load = json.load(g)
            f.write("    [\n" + "".join(f"        {json.dumps(load[k:k + 8])},\n" for k in range(0, 48, 8)) + "    ],\n")
        f.write("];\n")


if __name__ == "__main__":
    main(sys.argv[1])
