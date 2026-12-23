# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Puts finished figures into the crate `wusel-drawings`: pack.py FOLDER_WITH_THE_NPZ_FILES

Every move of a figure becomes one sheet with a palette, a row for each direction and a column for each frame.
What a pixel belongs to stands in its alpha: 255 the figure, 254 the player's colour (grey says how light), anything else
the shadow. The sheets of a figure share their colours."""
import collections
import glob
import os
import re
import sys
import numpy as np
from PIL import Image

HOME = os.path.dirname(os.path.abspath(__file__))
CRATE = os.path.join(HOME, "..", "..", "crates", "wusel-drawings")
TRIBES = ["s3-roman", "s3-egyptian", "s3-asian", "s3-amazon", "s4-roman", "s4-viking", "s4-mayan", "s4-trojan"]
RUST = dict(zip(TRIBES, ["S3Romans", "S3Egyptians", "S3Asians", "S3Amazons", "S4Romans", "S4Vikings", "S4Mayans", "S4Trojans"]))
PEOPLE = dict(cart="TradeCart", burner="Charburner", alchemist="Alchemist", hunter="Hunter", grower="Grower", ammoman="AmmunitionMaker", vehiclemaker="VehicleMaker",
              servant="TempleServant", gardener="Gardener", saboteur="Saboteur", leader="Leader", warship="Warship",
              **{f"pikeman{i}": f"Pikeman({i})" for i in (1, 2, 3)}, **{f"special{i}": f"Special({i})" for i in (1, 2, 3)})
GOODS = dict(log="Log", plank="Board", board="Board", coal="Coal", flasks="Flasks", gems="Gems", sulfur="Sulfur", metals="Metals", gold="Gold", iron="Iron", meat="Meat",
             stone="Stone", drink="Drink", ammo="Ammunition", plant="Plant", crop="Crop")
ACTS = dict(walk="Walk", empty="Walk", full="Loaded", mix="Work", work="Work", shoot="Work", take="Stoop", take_game="Skin", plant="Plant", fight="Fight", heal="Heal", turn="Turn", build="Built")
SHADOW = dict(s3=136, s4=128)
GREYS = 30


def act(move):
    if move in ACTS:
        return ACTS[move]
    how, good = move.split("_", 1)
    return f"{dict(walk='Carry', take='Take')[how]}(Good::{GOODS[good]})"


def palette(pixels, n):
    """The colours of a figure: all of them if they are few enough."""
    c, k = np.unique(pixels, axis=0, return_counts=True)
    if len(c) <= n:
        return c
    q = Image.fromarray(np.repeat(c, np.minimum(k, 40), 0)[None]).quantize(n, method=Image.Quantize.MEDIANCUT, kmeans=2)
    return np.unique(np.array(q.getpalette()[:3 * n], np.uint8).reshape(-1, 3), axis=0)


def nearest(pixels, table):
    c, back = np.unique(pixels, axis=0, return_inverse=True)
    weight = np.array([.55, .8, .45])
    d = (((c[:, None].astype(float) - table[None]) * weight) ** 2).sum(2)
    return d.argmin(1)[back.reshape(-1)]


def main(src):
    found = collections.defaultdict(dict)
    for f in glob.glob(f"{src}/s*.npz"):
        m = re.match(r"(s[34]-[a-z]+)-([a-z]+[123]?)-([a-z_]+)\.npz$", os.path.basename(f))
        if m and m[1] in TRIBES and m[2] in PEOPLE:
            found[m[1], m[2]][m[3]] = f
    rows, tables, total = [], [], 0
    for tribe in TRIBES:
        for person in PEOPLE:
            moves = found.get((tribe, person))
            if not moves:
                continue
            sheets = {m: np.load(f) for m, f in sorted(moves.items(), key=lambda v: (list(ACTS).index(v[0]) if v[0] in ACTS else 99, v[0]))}
            sheets = {m: {k: z[k] for k in z.files} for m, z in sheets.items()}
            mine = lambda z: (z["body"][..., 3] > 0) & (z["grey"] == 0)
            table = palette(np.concatenate([z["body"][mine(z)][:, :3] for z in sheets.values()]), 256 - 2 - GREYS)
            greys = np.round(np.linspace(8, 255, GREYS)).astype(np.uint8)
            colours = np.concatenate([[(0, 0, 0)] * 2, np.repeat(greys[:, None], 3, 1), table]).astype(np.uint8)
            alpha = bytes([0, SHADOW[tribe[:2]]] + [254] * GREYS)
            folder = f"{CRATE}/people/{tribe}"
            os.makedirs(folder, exist_ok=True)
            acts = []
            for move, z in sheets.items():
                g, px = z["grey"], z["point"]
                i = np.zeros(g.shape, np.uint8)
                i[z["shadow"]] = 1
                i[g > 0] = 2 + np.abs(g[g > 0][:, None].astype(int) - greys[None]).argmin(1)
                i[mine(z)] = 2 + GREYS + nearest(z["body"][mine(z)][:, :3], table)
                used = (i > 0).any((0, 1))
                y, x = np.where(used.any(1))[0], np.where(used.any(0))[0]
                i = i[:, :, y[0]:y[-1] + 1, x[0]:x[-1] + 1]
                d, n, h, w = i.shape
                im = Image.fromarray(i.transpose(0, 2, 1, 3).reshape(d * h, n * w))
                im.putpalette(colours.tobytes())
                file = f"{person}-{move}.png"
                im.save(f"{folder}/{file}", optimize=True, transparency=alpha)
                total += os.path.getsize(f"{folder}/{file}")
                acts.append(f"    Act::new(Move::{act(move)}, include_bytes!(\"../people/{tribe}/{file}\"), [{d}, {n}], [{px[0] - x[0]}, {px[1] - y[0]}]),\n")
            name = f"{tribe}_{person}".upper().replace("-", "_")
            tables.append(f"static {name}: [Act; {len(acts)}] = [\n{''.join(acts)}];\n")
            rows.append(f"    Person {{ job: Job::{PEOPLE[person]}, tribe: Tribe::{RUST[tribe]}, acts: &{name} }},\n")
    uses = "Act, Job, Move, Person, Tribe" if not any("Good::" in r for r in tables) else "Act, Good, Job, Move, Person, Tribe"
    with open(f"{CRATE}/src/people_table.rs", "w") as f:
        f.write("// SPDX-License-Identifier: GPL-3.0-or-later\n\n//! Written by `art/people/pack.py`.\n\n"
                f"use crate::people::{{{uses}}};\n\n" + "\n".join("#[rustfmt::skip]\n" + q for q in tables) + f"\n#[rustfmt::skip]\npub static ALL: [Person; {len(rows)}] = [\n{''.join(rows)}];\n")
    print(len(rows), "figures,", sum(len(m) for m in found.values()), "sheets,", total // 1024, "KB")


if __name__ == "__main__":
    if len(sys.argv) > 2:  # to try it out somewhere else
        CRATE = sys.argv[2]
    main(sys.argv[1])
