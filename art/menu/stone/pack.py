# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Puts finished pictures of `pieces.py` into the crate: trims them, writes WebP and a table of places.

    python3 pack.py FOLDER TRIBE… [medals]

FOLDER has TRIBE-gate.png, TRIBE-hall.png, TRIBE-painted-*.png, TRIBE-room.png and TRIBE-sheet.png with their json files.
The table has one line for each piece: file, name, x, y, width, height, how far its shadow reaches beyond (all in pixels of
the file) and, for parts of a large picture, where they lie on it in units."""
import json
import os
import sys
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = HERE + "/../../../crates/wusel-skin-stone/assets"


def save(im, name, quality):
    # what cannot be seen has no colour: smaller files and clean edges
    im.save(f"{OUT}/{name}.webp", quality=quality, method=6, alpha_quality=92, exact=False)
    print(f"{name}: {im.width} x {im.height}, {os.path.getsize(f'{OUT}/{name}.webp') // 1024} KB")


def load(path):
    with open(path + ".json") as f:
        return Image.open(path + ".png").convert("RGBA"), json.load(f)


def sheet(folder, tribe, kind, lines, quality=88):
    im, d = load(f"{folder}/{tribe}-{kind}")
    k = d["scale"]
    for name, p in d["at"].items():
        (x0, y0, x1, y1), out = p["at"], p["out"]
        a, b, c, e = round((x0 - out) * k), round((y0 - out) * k), round((x1 + out) * k), round((y1 + out) * k)
        lines.append(f"{kind} {name} {a} {b} {c - a} {e - b} {out * k:.2f}")
    save(im, f"{tribe}-{kind}", quality)
    return k


def scene(folder, tribe, kind, lines, quality=86):
    """A large picture that is mostly empty: only the part with something on it."""
    im, d = load(f"{folder}/{tribe}-{kind}")
    k, box = d["scale"], d["border"]
    r = [round(v * k) for v in box] if box else [0, 0, im.width, im.height]
    r = [max(0, r[0]), max(0, r[1]), min(im.width, r[2]), min(im.height, r[3])]
    im = im.crop(r)
    save(im, f"{tribe}-{kind}", quality)
    lines.append(f"{kind} {kind} 0 0 {im.width} {im.height} 0 {r[0] / k:.2f} {r[1] / k:.2f}")
    for name, p in d["at"].items():
        x0, y0, x1, y1 = p["at"]
        lines.append(f"- {kind}.{name} {x0:.1f} {y0:.1f} {x1 - x0:.1f} {y1 - y0:.1f} 0")
    return d


def painted(folder, tribe, lines):
    """The three reliefs beside each other."""
    with open(f"{folder}/{tribe}-painted.json") as f:
        d = json.load(f)
    k, parts = d["scale"], []
    for n in ("campaigns", "free", "ranked"):
        x0, y0, x1, y1 = d["at"][n + "-relief"]["at"]
        r = [round((x0 - 6) * k), round((y0 - 6) * k), round((x1 + 6) * k), round((y1 + 6) * k)]
        parts.append((n, r, Image.open(f"{folder}/{tribe}-painted-{n}.png").convert("RGBA").crop(r)))
    im = Image.new("RGBA", (sum(p.width + 2 for *_, p in parts), max(p.height for *_, p in parts)))
    x = 0
    for n, r, p in parts:
        im.paste(p, (x, 0))
        lines.append(f"painted painted.{n} {x} 0 {p.width} {p.height} 0 {r[0] / k:.2f} {r[1] / k:.2f}")
        x += p.width + 2
    save(im, f"{tribe}-painted", 86)


def main():
    folder, tribes = sys.argv[1], sys.argv[2:]
    os.makedirs(OUT, exist_ok=True)
    for t in tribes:
        lines = []
        if t == "medals":
            k = sheet(folder, "all", "medals", lines, 84)
        else:
            k = sheet(folder, t, "sheet", lines)
            for kind in ("gate", "hall", "room"):
                if os.path.exists(f"{folder}/{t}-{kind}.png"):
                    scene(folder, t, kind, lines)
            if os.path.exists(f"{folder}/{t}-painted-ranked.png"):
                painted(folder, t, lines)
        with open(f"{OUT}/{'all-medals' if t == 'medals' else t}.txt", "w") as f:
            f.write(f"# made by art/menu/stone/pack.py\nscale {k}\n" + "\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
