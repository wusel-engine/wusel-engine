# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The plates of a people who cut their stones like the Romans: the Roman ones in its own colours.

    python3 kin.py FOLDER TRIBE…

Reads roman-sheet.png and roman-cloths.png (with their json) in FOLDER and writes TRIBE-sheet and TRIBE-cloths there.
What a plate is made of says `WALLS` in the module of the people, which colours that has its `materials()`; both are only
read, no Blender is needed. Light is multiplied with the colour of a stone, so the picture of a red stone becomes the picture
of a brown one by multiplying it with brown and dividing it by red."""
import colorsys
import os
import re
import shutil
import sys
from PIL import Image, ImageFilter
import json

HERE = os.path.dirname(os.path.abspath(__file__))
SIZE = 25


def linear(v):
    v /= 255
    return v / 12.92 if v <= .04045 else ((v + .055) / 1.055) ** 2.4


def srgb(v):
    v = min(1, max(0, v))
    return v * 12.92 if v <= .0031308 else 1.055 * v ** (1 / 2.4) - .055


def colours(tribe):
    """Name of a material: its middle colour, without grain and dirt."""
    with open(f"{HERE}/{tribe}.py") as f:
        text = f.read()
    out = {"gold": (255, 190, 70), "bronze": (188, 116, 52)}
    for name, rest in re.findall(r'^\s+(?:stone|plaster|gold)\("(\w+)",\s*(\(.*)$', text, re.M):
        c = [tuple(int(v) for v in t) for t in re.findall(r"\((\d+), (\d+), (\d+)\)", re.split(r"\w+=", rest)[0])]
        if len(c) == 2 and "gold(" not in rest and name not in ("gold", "bronze"):
            c = [tuple((a + b) / 2 for a, b in zip(*c))]
        out[name] = c[1] if len(c) > 2 else c[0]
    walls = dict(re.findall(r'(\w+)="(\w+)"', re.search(r"^WALLS = dict\((.*)\)", open(f"{HERE}/roman.py").read(), re.M)[1]))
    own = re.search(r"^WALLS = (.*)$", text, re.M)[1]
    walls.update(re.findall(r'"(\w+)": "(\w+)"', own))
    return out, walls


# what a piece is made of besides its rim, and the rim
BARE = {"stone": ("block", None), "board": ("board", "rim"), "main": ("board", "gold"), "card": ("board", "rim"), "panel": ("board", "rim"), "leaf": ("board", "gold"),
        "frame": ("marble", None), "title": ("kept", "gold"), "field": ("bed", "rim"), "strip": ("groove", "rim"), "bubble": ("board", None), "back": ("hot", "gold"),
        "key": ("block", None), "groove": ("groove", "rim"), "level": ("hot", None), "rail": ("groove", "rim"), "laid": ("laid", None),
        "tab": ("hot", "gold"), "row": ("hot", "gold"), "token": ("hot", None)}


def made_of(name):
    head, _, state = name.partition(".")
    if head not in BARE or (name.startswith("hang") or head in ("cloth", "coin")):
        return None
    if name in ("row", "token"):
        return None
    if state == "hot":
        return "hot", None if head == "token" else "gold"
    if state == "kept":
        return "kept", "gold" if head == "main" else "rim"
    return BARE[head]


def step(v, a, b):
    t = min(1, max(0, (v - a) / (b - a)))
    return t * t * (3 - 2 * t)


def table(body, metal, much=1.0):
    """Colours of a piece: `body` and `metal` are pairs (colour of the Romans, colour of this people); told apart by hue."""
    times = [[(linear(n) / linear(o)) ** (much if pair is body else 1) for o, n in zip(*pair)] if pair else (1, 1, 1) for pair in (body, metal)]
    h0 = colorsys.rgb_to_hsv(*(v / 255 for v in body[0]))
    out = []

    def one(r, g, b):
        h, s, v = colorsys.rgb_to_hsv(r, g, b)
        m = 0
        if metal:
            # rims are yellow: between 20 and 60 degrees and full of colour
            d = h * 360
            m = step(d, 14, 22) * (1 - step(d, 62, 80)) * step(s, *((.30, .45) if h0[1] > .5 else (.46, .62)))
        k = [m * b_ + (1 - m) * a_ for a_, b_ in zip(*times)]
        return tuple(srgb(linear(c * 255) * f) for c, f in zip((r, g, b), k))
    return ImageFilter.Color3DLUT.generate(SIZE, one)


def sheet(folder, tribe, kind):
    im, d = Image.open(f"{folder}/roman-{kind}.png").convert("RGBA"), json.load(open(f"{folder}/roman-{kind}.json"))
    (old, was), (new, now) = colours("roman"), colours(tribe)
    was["marble"], now["marble"] = "marble", now.get("carved", "marble")
    a, k, done = im.getchannel("A"), d["scale"], {}
    rgb = im.convert("RGB")
    for name, p in d["at"].items():
        of = made_of(name)
        if not of:
            continue
        pairs = tuple((old[was[r]], new[now[r]]) if r else None for r in of)
        if pairs not in done:
            # a red as bright as clay would take the letters their contrast
            done[pairs] = table(*pairs, .5 if of[0] == "hot" else 1)
        x0, y0, x1, y1 = p["at"]
        o = p["out"]
        box = [round(v * k) for v in (x0 - o, y0 - o, x1 + o, y1 + o)]
        rgb.paste(rgb.crop(box).filter(done[pairs]), box[:2])
    rgb.putalpha(a)
    rgb.save(f"{folder}/{tribe}-{kind}.png")
    shutil.copy(f"{folder}/roman-{kind}.json", f"{folder}/{tribe}-{kind}.json")


def room(folder, tribe):
    """The wall of the inner pages, until somebody has built one in this people's own shape."""
    im, d = Image.open(f"{folder}/roman-room.png").convert("RGBA"), json.load(open(f"{folder}/roman-room.json"))
    (old, _), (new, _) = colours("roman"), colours(tribe)
    k, wall = d["scale"], [linear(v) for v in new["red"]]
    mid = linear(old["red"][0])

    def table_(name):
        times = [linear(n) / linear(o) for o, n in zip(old[name], new[name])]

        def one(r, g, b):
            h, s, v = colorsys.rgb_to_hsv(r, g, b)
            h = (h * 360 + 180) % 360 - 180
            # red plaster gets its colour from its brightness only; leaves and gold stay
            red = (1 - step(abs(h - 4), 14, 22)) * step(s, .42, .60)
            pale = (1 - red) * (1 - step(s, .46, .62)) * (1 - step(h, 62, 80) * step(s, .2, .3))
            lit = linear(r * 255) / mid
            c = [linear(v * 255) for v in (r, g, b)]
            return tuple(srgb(red * w * lit + (1 - red) * (pale * t * v + (1 - pale) * v)) for v, t, w in zip(c, times, wall))
        return ImageFilter.Color3DLUT.generate(33, one)
    a, rgb = im.getchannel("A"), im.convert("RGB")
    foot = round(952 * k)
    top = rgb.crop((0, 0, im.width, foot)).filter(table_("marble"))
    low = rgb.crop((0, foot, im.width, im.height)).filter(table_("travertine"))
    rgb.paste(top, (0, 0))
    rgb.paste(low, (0, foot))
    rgb.putalpha(a)
    rgb.save(f"{folder}/{tribe}-room.png")
    shutil.copy(f"{folder}/roman-room.json", f"{folder}/{tribe}-room.json")


if __name__ == "__main__":
    for t in sys.argv[2:]:
        room(sys.argv[1], t)
        for k in ("sheet", "cloths"):
            sheet(sys.argv[1], t, k)
