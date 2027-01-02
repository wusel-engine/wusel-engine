# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Puts finished figures into the crate `wusel-drawings`: pack.py FOLDER_WITH_THE_NPZ_FILES
pack.py --add FOLDER: only more moves for figures that are there, in their colours.
pack.py --new FOLDER: only whole figures, new ones or in place of those that are there.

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
              scout="Scout", officer="Officer", rower="Rower", catapult="Catapult",
              **{f"pikeman{i}": f"Pikeman({i})" for i in (1, 2, 3)}, **{f"special{i}": f"Special({i})" for i in (1, 2, 3)})
GOODS = dict(log="Log", plank="Board", board="Board", coal="Coal", flasks="Flasks", gems="Gems", sulfur="Sulfur", metals="Metals", gold="Gold", iron="Iron", meat="Meat",
             stone="Stone", drink="Drink", ammo="Ammunition", plant="Plant", crop="Crop")
ACTS = dict(walk="Walk", empty="Walk", full="Loaded", mix="Work", work="Work", shoot="Work", take="Stoop", take_game="Skin", plant="Plant", fight="Fight", heal="Heal", die="Die", turn="Turn", build="Built", over="Over")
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


def cut(z, greys, table):
    """The numbers of the colours, without the empty edges, and where its left upper corner is."""
    g = z["grey"]
    mine = (z["body"][..., 3] > 0) & (g == 0)
    i = np.zeros(g.shape, np.uint8)
    i[z["shadow"]] = 1
    i[g > 0] = 2 + np.abs(g[g > 0][:, None].astype(int) - greys[None]).argmin(1)
    i[mine] = 2 + GREYS + nearest(z["body"][mine][:, :3], table)
    tidy(i)
    used = (i > 0).any((0, 1))
    y, x = np.where(used.any(1))[0], np.where(used.any(0))[0]
    return i[:, :, y[0]:y[-1] + 1, x[0]:x[-1] + 1], x[0], y[0]


def tidy(i):
    """Takes out what a long tool left in the cell next to its own: a few pixels at the edge, far from the figure."""
    d, n, h, w = i.shape
    for cell in i.reshape(d * n, h, w):
        for part, long in ((cell, h), (cell.T, w)):
            count = (part >= 2).sum(1)
            r = np.where(count)[0]
            for q in np.where(np.diff(r) > 5)[0]:
                for rows, end in ((r[:q + 1], 0), (r[q + 1:], long - 1)):
                    if end in rows and count[rows].sum() < 12:
                        k = part[rows]
                        k[k >= 2] = 0
                        part[rows] = k
    return i


def save(i, file, colours, alpha):
    d, n, h, w = i.shape
    im = Image.fromarray(i.transpose(0, 2, 1, 3).reshape(d * h, n * w))
    im.putpalette(colours.tobytes())
    im.save(file, optimize=True, transparency=alpha)
    return os.path.getsize(file)


def entry(move, tribe, file, i, point, x, y):
    return f"    Act::new(Move::{act(move)}, packed!(\"people/{tribe}/{file}\"), [{i.shape[0]}, {i.shape[1]}], [{point[0] - x}, {point[1] - y}]),\n"


def add(src):
    path = f"{CRATE}/src/people_table.rs"
    text, total, count = open(path).read(), 0, 0
    for f in sorted(glob.glob(f"{src}/s*.npz")):
        m = re.match(r"(s[34]-[a-z]+)-([a-z]+[123]?)-([a-z_]+)\.npz$", os.path.basename(f))
        if not m:
            continue
        tribe, person, move = m.groups()
        folder, file = f"{CRATE}/people/{tribe}", f"{person}-{move}.png"
        old = Image.open(f"{folder}/{person}-walk.png")
        colours = np.array(old.getpalette("RGB"), np.uint8).reshape(-1, 3)
        z = np.load(f)
        i, x, y = cut({k: z[k] for k in z.files}, colours[2:2 + GREYS, 0], colours[2 + GREYS:])
        total += save(i, f"{folder}/{file}", colours, bytes([0, SHADOW[tribe[:2]]] + [254] * GREYS))
        name = f"{tribe}_{person}".upper().replace("-", "_")
        rows = re.search(rf"static {name}: \[Act; \d+\] = \[\n(.*?)\];\n", text, re.S)
        kept = [r for r in rows[1].splitlines(True) if f"/{file}" not in r] + [entry(move, tribe, file, i, z["point"], x, y)]
        text = text[:rows.start()] + f"static {name}: [Act; {len(kept)}] = [\n{''.join(kept)}];\n" + text[rows.end():]
        count += 1
    open(path, "w").write(text)
    print(count, "more sheets,", total // 1024, "KB")


def figures(src):
    """The figures of the folder: tribe, person, its table, its row in the list of all, and the size of its files."""
    found = collections.defaultdict(dict)
    for f in glob.glob(f"{src}/s*.npz"):
        m = re.match(r"(s[34]-[a-z]+)-([a-z]+[123]?)-([a-z_]+)\.npz$", os.path.basename(f))
        if m and m[1] in TRIBES and m[2] in PEOPLE:
            found[m[1], m[2]][m[3]] = f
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
            acts, size = [], 0
            for move, z in sheets.items():
                i, x, y = cut(z, greys, table)
                file = f"{person}-{move}.png"
                size += save(i, f"{folder}/{file}", colours, alpha)
                acts.append(entry(move, tribe, file, i, z["point"], x, y))
            name = f"{tribe}_{person}".upper().replace("-", "_")
            yield (f"static {name}: [Act; {len(acts)}] = [\n{''.join(acts)}];\n",
                   f"    Person {{ job: Job::{PEOPLE[person]}, tribe: Tribe::{RUST[tribe]}, acts: &{name} }},\n", size)


def write(tables, rows):
    uses = "Act, Job, Move, Person, Tribe" if not any("Good::" in r for r in tables) else "Act, Good, Job, Move, Person, Tribe"
    with open(f"{CRATE}/src/people_table.rs", "w") as f:
        f.write("// SPDX-License-Identifier: GPL-3.0-or-later\n\n//! Written by `art/people/pack.py`.\n\n"
                f"use crate::pack::packed;\nuse crate::people::{{{uses}}};\n\n" + "\n".join("#[rustfmt::skip]\n" + q for q in tables) + f"\n#[rustfmt::skip]\npub static ALL: [Person; {len(rows)}] = [\n{''.join(rows)}];\n")


def main(src, kept=False):
    tables, rows = [], []
    if kept:
        text = open(f"{CRATE}/src/people_table.rs").read()
        tables = re.findall(r"^(static \w+: \[Act; .*?^\];\n)", text, re.S | re.M)
        rows = re.findall(r"^    Person \{.*\n", text, re.M)
        assert len(tables) == len(rows)
    count = total = 0
    for table, row, size in figures(src):
        name = table.split(":")[0] + ":"
        old = next((i for i, t in enumerate(tables) if t.startswith(name)), None)
        if old is None:
            tables.append(table)
            rows.append(row)
        else:
            tables[old], rows[old] = table, row
        count, total = count + 1, total + size
    write(tables, rows)
    print(count, "figures,", total // 1024, "KB; now there are", len(rows))


if __name__ == "__main__":
    how = sys.argv[1] if sys.argv[1] in ("--add", "--new") else None
    a = sys.argv[1 + bool(how):]
    if len(a) > 1:  # to try it out somewhere else
        CRATE = a[1]
    add(a[0]) if how == "--add" else main(a[0], how == "--new")
