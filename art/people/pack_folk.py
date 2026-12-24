# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Puts the sheets of `people2.py` and `animals2.py` into the crate `wusel-drawings`: pack_folk.py FOLDER_WITH_THE_SHEETS

Writes `folk/` there and `src/folk_table.rs`. `pack_folk.py wares FOLDER` does the same with those of `wares2.py`: all of them on one
sheet, a row for each, in `folk/wares.png`, and their names in `src/wares_table.rs`. `pack_folk.py works FOLDER` puts the sheets of
`works.py` there and writes `src/works_table.rs`."""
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
from wares2 import SIZE, WARES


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


def wares(src):
    names = sorted(WARES)
    out = Image.new("RGBA", (SIZE * 3, SIZE * len(names)))
    for n, name in enumerate(names):
        out.paste(Image.open(f"{src}/{name}.png").convert("RGBA"), (0, n * SIZE))
    out, more = small(out)
    out.save(f"{CRATE}/folk/wares.png", optimize=True, **more)
    with open(f"{CRATE}/src/wares_table.rs", "w") as f:
        f.write("// SPDX-License-Identifier: GPL-3.0-or-later\n\n//! Written by `art/people/pack_folk.py`.\n\nuse crate::sheet::Sheet;\n\n")
        f.write(f"/// Widelands' names, in the order of the rows and of the alphabet.\n#[rustfmt::skip]\npub static NAMES: [&str; {len(names)}] = [\n")
        for n in range(0, len(names), 6):
            f.write("    " + " ".join(f'"{name}",' for name in names[n:n + 6]) + "\n")
        f.write(f'];\n\npub static WARES: Sheet = Sheet::new(include_bytes!("../folk/wares.png"), [{len(names)}, 3], [{SIZE // 2}, {SIZE // 2}]);\n')


def works(src):
    import works as painter                          # it makes the cells of `people2` wider, so not at the top
    with open(f"{src}/works.json") as f:
        table = json.load(f)
    with open(f"{CRATE}/src/works_table.rs", "w") as f:
        f.write("// SPDX-License-Identifier: GPL-3.0-or-later\n\n//! Written by `art/people/pack_folk.py`.\n\n"
                "use crate::folk::{Trade, Work};\nuse crate::sheet::Sheet;\n\n")
        f.write(f"/// In the order of the trades.\n#[rustfmt::skip]\npub static WORKS: [Work; {len(table)}] = [\n")
        for trade, animation, program, pictures, ms in sorted(table, key=lambda w: list(PEOPLE).index(w[0])):
            name = painter.name_of(trade, animation, program)
            im = Image.open(f"{src}/{name}.png")
            assert im.size == (len(pictures) * painter.W, 2 * H), name
            im, more = small(im)
            im.save(f"{CRATE}/folk/{name}.png", optimize=True, **more)
            f.write(f'    Work {{\n        trade: Trade::{RUST[trade]},\n        animation: "{animation}",\n        program: "{program}",\n'
                    f"        pictures: &{pictures},\n        step_ms: {ms},\n"
                    f'        sheet: Sheet::new(include_bytes!("../folk/{name}.png"), [2, {len(pictures)}], [{painter.OX}, {OY}]),\n    }},\n')
        f.write("];\n")


# The names of the enum `Trade` where they are not just those of Widelands in another spelling.
RUST = {name: "".join(part.capitalize() for part in name.split("_")) for name in PEOPLE}
RUST |= dict(claydigger="ClayDigger", fishbreeder="FishBreeder")


if __name__ == "__main__":
    dict(wares=wares, works=works)[sys.argv[1]](sys.argv[2]) if len(sys.argv) > 2 else main(sys.argv[1])
