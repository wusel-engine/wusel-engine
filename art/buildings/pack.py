# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Puts finished pictures into the crate `wusel-drawings`: pack.py FOLDER_WITH_THE_PICTURES"""
import json
import os
import sys
from PIL import Image

HOME = os.path.dirname(os.path.abspath(__file__))
CRATE = os.path.join(HOME, "..", "..", "crates", "wusel-drawings")
KINDS = [("burner", "Charburner", "S2Romans"), ("residence", "Residence", "S2Romans"), ("healer", "Healer", "S2Romans"),
         ("laboratory", "Laboratory", "S2Romans"), ("hunter3", "Hunter", "S3Romans")]
ORDER = ["house", "shadow", "frame", "frameshadow", "door", "winter", "winterdoor"]
FOLDER = dict(S2Romans="s2-romans", S3Romans="s3-romans")


def small(im):
    """With a palette if its colours fit into one."""
    im = im.convert("RGBA")
    colors = im.getcolors(256)
    if not colors:
        return im, {}
    table = sorted(c for _, c in colors)
    out = Image.new("P", im.size)
    out.putpalette([v for c in table for v in c[:3]])
    at = {c: i for i, c in enumerate(table)}
    out.putdata([at[c] for c in im.getdata()])
    return out, dict(transparency=bytes(c[3] for c in table))


def hut(src):
    """The hunter's pictures share one canvas: cut them out and note where the node lies."""
    node = (72, 87)
    about = dict(door_y=0, smoke=[0, -6, -62])
    for name, file in dict(house="house", shadow="house-shadow", frame="frame", frameshadow="frame-shadow").items():
        im = Image.open(f"{src}/hunter3-{file}.png").convert("RGBA")
        x, y, r, b = im.getchannel("A").getbbox()
        im.crop((x, y, r, b)).save(f"{src}/hunter3-{name}-cut.png")
        about[name] = [node[0] - x, node[1] - y]
    with open(f"{src}/hunter3.json", "w") as f:
        json.dump(about, f)


src, rows, statics = sys.argv[1], [], []
hut(src)
for name, kind, manner in KINDS:
    with open(f"{src}/{name}.json") as f:
        about = json.load(f)
    folder = f"{CRATE}/pictures/{FOLDER[manner]}"
    os.makedirs(folder, exist_ok=True)
    pictures, own = [], kind.upper()
    for what in ORDER:
        if what not in about:
            continue
        im, extra = small(Image.open(f"{src}/{name}-{what}{'-cut' if name == 'hunter3' else ''}.png"))
        file = f"{kind.lower()}-{what}.png"
        im.save(f"{folder}/{file}", optimize=True, **extra)
        x, y = about[what]
        pictures.append(f"    Picture::new(include_bytes!(\"../pictures/{FOLDER[manner]}/{file}\"), [{x}, {y}], {str('shadow' in what).lower()}),\n")
    smoke = about.get("smoke")
    smoke = f"Some(({smoke[0]}, [{smoke[1]}, {smoke[2]}]))" if smoke else "None"
    statics.append(f"#[rustfmt::skip]\nstatic {own}: [Picture; {len(pictures)}] = [\n{''.join(pictures)}];\n")
    rows.append(f"    Art {{\n        kind: Kind::{kind},\n        manner: Manner::{manner},\n        pictures: &{own},\n"
                f"        snow: {str('winter' in about).lower()},\n        door_y: {about['door_y']},\n        smoke: {smoke},\n    }},\n")
with open(f"{CRATE}/src/table.rs", "w") as f:
    f.write("// SPDX-License-Identifier: GPL-3.0-or-later\n\n//! Written by `art/buildings/pack.py`.\n\n"
            "use crate::{Art, Kind, Manner, Picture};\n\n" + "\n".join(statics) +
            f"\npub static ALL: [Art; {len(rows)}] = [\n{''.join(rows)}];\n")
