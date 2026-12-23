# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Puts finished pictures into the crate `wusel-drawings`: pack.py FOLDER_WITH_THE_PICTURES [NAME...]

Without names it takes every building it finds in the folder. Beside the pictures of a building
the crate keeps their numbers in a small file; the table is written from all of these files, so
buildings that are already there stay. `pack.py -` only writes the table."""
import glob
import json
import os
import sys
from PIL import Image

HOME = os.path.dirname(os.path.abspath(__file__))
CRATE = os.path.join(HOME, "..", "..", "crates", "wusel-drawings")
# picture's name in the folder, kind, manner
BUILDINGS = [("burner", "Charburner", "S2Romans"), ("residence", "Residence", "S2Romans"), ("healer", "Healer", "S2Romans"),
             ("laboratory", "Laboratory", "S2Romans"), ("hunter3", "Hunter", "S3Romans")]
BUILDINGS += [(f"hunter3-{who}", "Hunter", f"S3{who.title()}s") for who in ("egyptian", "asian", "amazon")]
BUILDINGS += [(f"mine3-{who}", "Stonemine", f"S3{who.title()}s") for who in ("roman", "egyptian", "asian", "amazon")]
PEOPLES = dict(roman="S3Romans", egyptian="S3Egyptians", asian="S3Asians", amazon="S3Amazons")
BUILDINGS += [("ammo_roman", "Ammomaker", "S3Romans"), ("ammo_egypt", "Ammomaker", "S3Egyptians"), ("ammo_amazon", "Ammomaker", "S3Amazons"),
              ("vine_roman", "Drinkcrop", "S3Romans"), ("barley_egypt", "Drinkcrop", "S3Egyptians"),
              ("sulfur_roman", "Sulfurmine", "S3Romans"), ("sulfur_egypt", "Sulfurmine", "S3Egyptians")]
BUILDINGS += [(f"ornament-{who}{n}", f"Ornament{n}", manner) for who, manner in PEOPLES.items() for n in range(1, 13)]
KINDS = ["Charburner", "Residence", "Healer", "Laboratory", "Hunter", "Stonemine", "Ammomaker", "Drinkcrop", "Sulfurmine"]
KINDS += [f"Ornament{n}" for n in range(1, 13)]
CROPS = ["vine", "barley"]
STAGES = ["grow0", "grow1", "grow2", "grow3", "ripe", "harvested"]
FOLDER = dict(S2Romans="s2-romans", S3Romans="s3-romans", S3Egyptians="s3-egyptians", S3Asians="s3-asians", S3Amazons="s3-amazons")
ORDER = ["house", "shadow", "frame", "frameshadow", "door", "winter", "winterdoor"]

# The pictures of The Settlers III share one canvas a building. Here: where the corner of the model lies in it and how many
# pixels one length of the model has (both as in `finish` of kit3.py); then points of the model: the middle of the house,
# which lies on the point of the map, the foot of the flag on the roof, the threshold, and free ground for goods.
CORNER = (92, 136)
MODELS = {
    "mine3-roman": (1.1, (17, 22, 0), (17, 47, 73), (-18, 24, 0), (-12, -4, 0)),
    "mine3-egyptian": (1.12, (22, 21, 0), (9, 33, 64), (-1, 24, 0), (-14, 2, 0)),
    "mine3-asian": (1.02, (20, 20, 0), (20, 20, 83), (-3, 17, 0), (-12, -8, 0)),
    "mine3-amazon": (1.1, (27, 27, 0), (27, 27, 83), (-24, 22, 0), (-6, -4, 0)),
    "hunter3-egyptian": (1.1, (23, 30, 0), (18, 43, 66), (-1, 43, 0), (-14, 12, 0)),
    "hunter3-asian": (1.12, (20, 28, 0), (20, 28, 68), (-2, 6, 0), (-14, 28, 0)),
    "hunter3-amazon": (1.02, (28, 28, 0), (28, 28, 81), (4, 21, 0), (0, -6, 0)),
}
# The same for `works3.py`, whose canvas is larger; the last point is the top of the chimney.
WORKS = {
    "ammo_roman": (1.0, (21, 27, 0), (21, 44, 60), (21, -2, 0), (-6, -20, 0), (30, 37, 73)),
    "ammo_egypt": (1.04, (22, 24, 0), (30, 30, 62), (23, -4, 0), (14, -44, 0), None),
    "ammo_amazon": (1.1, (24, 29, 0), (24, 52, 57), (22, -12, 0), (-32, -4, 0), (60, 44, 75)),
    "vine_roman": (1.0, (21, 28, 0), (21, 48, 68), (15, -4, 0), (8, -34, 0), (30, 41, 83)),
    "barley_egypt": (1.0, (26, 30, 0), (58, 34, 78), (19, -4, 0), (12, -30, 0), None),
    "sulfur_roman": (1.04, (16, 18, 0), (16, 28, 60), (-22, 18, 0), (-10, -26, 0), (2, 50, 68)),
    "sulfur_egypt": (1.0, (26, 24, 0), (36, 36, 58), (24, -4, 0), (50, -24, 0), (70, 12, 45)),
}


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


def pixel(unit, x, y, z, corner=CORNER):
    """Where a point of the model lies in the canvas; the camera looks down by 42 degrees."""
    return corner[0] + unit * .7071 * (x - y), corner[1] - unit * (.7431 * z + .4731 * (x + y))


def cut(src, name):
    """Pictures and numbers of a building of The Settlers III, whose pictures are as large as the canvas."""
    if name in MODELS:
        unit, *points = MODELS[name]
        node, *spots = [[round(v) for v in pixel(unit, *p)] for p in points]
        spots = [[x - node[0], y - node[1]] for x, y in spots]
        about = dict(door_y=0, yard=dict(zip(("flag", "door", "goods"), spots)))
    elif name in WORKS:
        unit, *points = WORKS[name]
        node, *spots = [[round(v) for v in pixel(unit, *p, (108, 156))] for p in points if p]
        spots = [[x - node[0], y - node[1]] for x, y in spots]
        about = dict(door_y=0, yard=dict(zip(("flag", "door", "goods"), spots)))
        if len(spots) > 3:
            about["smoke"] = [0, *spots[3]]
    elif name.startswith("ornament"):
        node, about = (72, 136), dict(door_y=0)
    else:
        node, about = (72, 87), dict(door_y=0, smoke=[0, -6, -62], yard=dict(flag=[32, -27], door=[25, 16], goods=[-18, 22]))
    pictures = {}
    for what, file in dict(house="house", shadow="house-shadow", frame="frame", frameshadow="frame-shadow").items():
        im = Image.open(f"{src}/{name}-{file}.png").convert("RGBA")
        x, y, r, b = im.getchannel("A").getbbox()
        pictures[what] = im.crop((x, y, r, b))
        about[what] = [node[0] - x, node[1] - y]
    return pictures, about


def take(src, name, kind, manner):
    folder = f"{CRATE}/pictures/{FOLDER[manner]}"
    os.makedirs(folder, exist_ok=True)
    if manner == "S2Romans":
        with open(f"{src}/{name}.json") as f:
            about = json.load(f)
        pictures = {what: Image.open(f"{src}/{name}-{what}.png") for what in ORDER if what in about}
    else:
        pictures, about = cut(src, name)
    for what, im in pictures.items():
        im, extra = small(im)
        im.save(f"{folder}/{kind.lower()}-{what}.png", optimize=True, **extra)
    with open(f"{folder}/{kind.lower()}.json", "w") as f:
        json.dump(about, f)
        f.write("\n")


def fields(src):
    """The plants of the fields: a picture and a shadow for every stage."""
    folder, about = f"{CRATE}/pictures/fields", {}
    os.makedirs(folder, exist_ok=True)
    for crop in CROPS:
        for stage in STAGES:
            for what in ("", "-shadow"):
                im = Image.open(f"{src}/field-{crop}-{stage}{what}.png").convert("RGBA")
                x, y, r, b = im.getchannel("A").getbbox()
                im, extra = small(im.crop((x, y, r, b)))
                im.save(f"{folder}/{crop}-{stage}{what}.png", optimize=True, **extra)
                about[f"{crop}-{stage}{what}"] = [40 - x, 58 - y]
    with open(f"{folder}/fields.json", "w") as f:
        json.dump(about, f)
        f.write("\n")


def table():
    rows, statics = [], []
    for manner, folder in FOLDER.items():
        for kind in KINDS:
            path = f"{CRATE}/pictures/{folder}/{kind.lower()}.json"
            if not os.path.exists(path):
                continue
            with open(path) as f:
                about = json.load(f)
            own = f"{folder}_{kind}".replace("-", "_").upper()
            pictures = [f"    Picture::new(include_bytes!(\"../pictures/{folder}/{kind.lower()}-{what}.png\"), "
                        f"[{about[what][0]}, {about[what][1]}], {str('shadow' in what).lower()}),\n" for what in ORDER if what in about]
            smoke, yard = about.get("smoke"), about.get("yard")
            smoke = f"Some(({smoke[0]}, [{smoke[1]}, {smoke[2]}]))" if smoke else "None"
            yard = f"Some(Yard {{ {', '.join(f'{k}: [{x}, {y}]' for k, (x, y) in yard.items())} }})" if yard else "None"
            statics.append(f"#[rustfmt::skip]\nstatic {own}: [Picture; {len(pictures)}] = [\n{''.join(pictures)}];\n")
            rows.append(f"    Art {{\n        kind: Kind::{kind},\n        manner: Manner::{manner},\n        pictures: &{own},\n"
                        f"        snow: {str('winter' in about).lower()},\n        door_y: {about['door_y']},\n        smoke: {smoke},\n"
                        f"        yard: {yard},\n    }},\n")
    with open(f"{CRATE}/src/table.rs", "w") as f:
        f.write("// SPDX-License-Identifier: GPL-3.0-or-later\n\n//! Written by `art/buildings/pack.py`.\n\n"
                "use crate::{Art, Kind, Manner, Picture, Yard};\n\n" + "\n".join(statics) +
                f"\npub static ALL: [Art; {len(rows)}] = [\n{''.join(rows)}];\n")
        with open(f"{CRATE}/pictures/fields/fields.json") as g:
            about = json.load(g)
        plants = "".join("    [\n" + "".join(
            f"        Picture::new(include_bytes!(\"../pictures/fields/{crop}-{stage}{what}.png\"), "
            f"[{about[f'{crop}-{stage}{what}'][0]}, {about[f'{crop}-{stage}{what}'][1]}], {str(bool(what)).lower()}),\n"
            for stage in STAGES for what in ("", "-shadow")) + "    ],\n" for crop in CROPS)
        f.write(f"\n/// For each crop its stages, each with its shadow.\n#[rustfmt::skip]\npub static FIELDS: [[Picture; {2 * len(STAGES)}]; {len(CROPS)}] = [\n{plants}];\n")


if __name__ == "__main__":
    src, names = sys.argv[1], sys.argv[2:]
    for name, kind, manner in BUILDINGS if src != "-" else []:
        if name in names or not names and glob.glob(f"{src}/{name}-house.png"):
            take(src, name, kind, manner)
            print(name)
    if src != "-" and (names and "fields" in names or not names and glob.glob(f"{src}/field-*-ripe.png")):
        fields(src)
        print("fields")
    table()
