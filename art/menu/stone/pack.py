# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Puts finished pictures of `pieces.py` into the crate: trims them, writes WebP and a table of places.

    python3 pack.py FOLDER TRIBE… [medals faces land street]

FOLDER has TRIBE-gate.png, TRIBE-hall.png, TRIBE-painted-*.png, TRIBE-room.png, TRIBE-crew.png, TRIBE-sheet.png and TRIBE-cloths.png with their
json files, and roman-medals.png for `medals`.
The table has one line for each piece: file, name, x, y, width, height, how far its shadow reaches beyond (all in pixels of
the file) and, for parts of a large picture, where they lie on it in units."""
import json
import os
import sys
from concurrent.futures import ThreadPoolExecutor
from PIL import Image, ImageChops, ImageDraw, ImageEnhance, ImageFilter, ImageMath

HERE = os.path.dirname(os.path.abspath(__file__))
METHOD = int(os.environ.get("METHOD", "6"))      # 2: fast, for a try
OUT = os.environ.get("OUT", HERE + "/../../../crates/wusel-skin-stone/assets")


# several files at once
HANDS = ThreadPoolExecutor(3)


def save(im, name, quality):
    def write():
        # what cannot be seen has no colour: smaller files and clean edges
        im.save(f"{OUT}/{name}.webp", quality=quality, method=METHOD, exact=False)
        print(f"{name}: {im.width} x {im.height}, {os.path.getsize(f'{OUT}/{name}.webp') // 1024} KB")
    HANDS.submit(write)


def soft(im, r=2.0, step=6):
    """Shadows without the grain of the wall they fell on, which would be most of the file. Edges of pieces stay as they are."""
    a = im.getchannel("A").point(lambda v: 255 if v >= 246 else 0 if v < 3 else v)
    near = a.point(lambda v: 255 if v > 225 else 0).filter(ImageFilter.MaxFilter(5))
    far = ImageChops.invert(near)
    # the mean of what is around, without the pieces
    all_, m = ImageChops.multiply(a, far).filter(ImageFilter.GaussianBlur(r)).convert("I"), far.filter(ImageFilter.GaussianBlur(r)).convert("I")
    b = ImageMath.unsafe_eval("convert(min(a * 255 / max(m, 1), 255), 'L')", a=all_, m=m) if hasattr(ImageMath, "unsafe_eval") else ImageMath.eval("convert(min(a * 255 / max(m, 1), 255), 'L')", a=all_, m=m)
    b = b.point(lambda v: 0 if v < 13 else min(255, (v + step // 2) // step * step))
    out = im.copy()
    out.putalpha(Image.composite(a, b, near))
    return out


# Stretched in the program: their shadows have to be the same all along an edge.
PLATES = ("stone", "board", "main", "card", "panel", "frame", "leaf", "title", "field", "strip", "tab", "row", "bubble", "back", "key", "groove", "level", "rail", "laid", "token")


def moved(im, dx, dy):
    out = Image.new("L", im.size)
    out.paste(im, (dx, dy))
    return out


def alone(im, out):
    """Without the shadows of its neighbours on the sheet: the light comes from above and left, so whatever is dark at these two
    edges belongs to somebody else. Looks no further than `out` pixels into the picture."""
    a = im.getchannel("A")
    dark = a.point(lambda v: 255 if 0 < v < 246 else 0)
    dark.paste(0, (round(out), round(out), im.width, im.height))
    at = dark.load()
    for x, y in [(x, y) for x in range(im.width) for y in (0, 1)] + [(x, y) for y in range(im.height) for x in (0, 1)]:
        if at[x, y] == 255:
            ImageDraw.floodfill(dark, (x, y), 128)
            at = dark.load()
    # a little more: its soft edge
    gone = dark.point(lambda v: 255 if v == 128 else 0).filter(ImageFilter.MaxFilter(5))
    gone = ImageChops.darker(gone, a.point(lambda v: 0 if v >= 200 else 255))
    a.paste(0, (0, 0), gone)
    im = im.copy()
    im.putalpha(a)
    return im


def cast(im, out):
    """The shadow of a plate made anew: as long as in the picture, but even, softer the farther it is from the stone, and
    never cut off by the border. `out` is the width of that border in pixels."""
    a = im.getchannel("A")
    body = a.point(lambda v: 255 if v >= 246 else 0)
    x0, y0, x1, y1 = body.getbbox()
    middle = [a.getpixel((x, (y0 + y1) // 2)) for x in range(x1, im.width)]
    long = min(sum(v > 90 for v in middle), out * .74)
    if long < 1:
        return im
    parts = 4
    shadow = Image.new("L", im.size)
    for i in range(1, parts + 1):
        reach = long * (.55 + .5 * i / parts)
        swept, n = body, 1
        # the stone moved along the light, doubled again and again
        while n < reach:
            step_ = min(n, reach - n)
            swept = ImageChops.lighter(swept, moved(swept, round(step_), round(step_ * .92)))
            n += step_
        shadow = ImageChops.add(shadow, swept.filter(ImageFilter.GaussianBlur(1.0 + .5 * i)).point(lambda v: v * 182 // 255 // parts))
    # edges of the stone as they are; where the light comes from there is none
    near = body.filter(ImageFilter.MaxFilter(3))
    new = im.copy()
    new.putalpha(Image.composite(ImageChops.lighter(a, shadow), shadow, near))
    # what is only shadow is black
    black = Image.new("RGB", im.size, (8, 6, 4))
    rgb = Image.composite(im.convert("RGB"), black, near)
    rgb.putalpha(new.getchannel("A"))
    return rgb


def calm(im, much, lift):
    """Less of the large blotches of a rough stone where words will stand on it, and a little more light; its grain stays."""
    x0, y0, x1, y1 = im.getchannel("A").point(lambda v: 255 if v >= 246 else 0).getbbox()
    box, soft_ = (x0 + 12, y0 + 12, x1 - 12, y1 - 12), 8
    if box[2] - box[0] < 60 or box[3] - box[1] < 40:
        return im
    inner = im.crop(box).convert("RGB")
    grey = inner.convert("L")
    middle = sorted(grey.resize((64, 64)).getdata())[2048]
    by = grey.filter(ImageFilter.GaussianBlur(22)).point([min(255, round(100 * lift * (middle / max(v, 1)) ** much)) for v in range(256)])
    calc = getattr(ImageMath, "unsafe_eval", None) or ImageMath.eval
    new = Image.merge("RGB", [calc("convert(min(c * f / 100, 255), 'L')", c=c.convert("I"), f=by.convert("I")) for c in inner.split()])
    edge = Image.new("L", new.size)
    edge.paste(255, (soft_, soft_, new.width - soft_, new.height - soft_))
    out = im.copy()
    new = Image.composite(new, inner, edge.filter(ImageFilter.GaussianBlur(soft_ / 2)))
    new.putalpha(im.getchannel("A").crop(box))
    out.paste(new, box[:2])
    return out


# Plates for words, and how much calmer they are than the masons left them.
CALM = {"viking": (("panel", "leaf", "card", "field", "main", "bubble", "strip"), .72, 1.07)}


def polished(im, much):
    """The bright specks of porphyry, where letters of gold will stand on it: this much of them goes."""
    a = im.getchannel("A")
    rgb = im.convert("RGB")
    dull = rgb.filter(ImageFilter.MedianFilter(7))
    hue, sat, _ = rgb.convert("HSV").split()
    # (only the red stone, not its gilded rim)
    red = ImageChops.multiply(hue.point([255 if v < 10 or v > 236 else 0 for v in range(256)]), sat.point([255 if v > 70 else 0 for v in range(256)]))
    grey = sat.point([255 if v <= 110 else 0 for v in range(256)])
    stone = ImageChops.lighter(red, grey).filter(ImageFilter.MinFilter(3)).filter(ImageFilter.MaxFilter(5))
    x0, y0, x1, y1 = a.point(lambda v: 255 if v >= 246 else 0).getbbox()
    inner = Image.new("L", im.size)
    inner.paste(255, (x0 + 10, y0 + 10, x1 - 10, y1 - 10))
    mask = ImageChops.multiply(stone, inner).filter(ImageFilter.GaussianBlur(1)).point(lambda v: round(v * much))
    out = Image.composite(dull, rgb, mask)
    out.putalpha(a)
    return out


def golden(im, color=(255, 214, 134)):
    """The plate of what a page is for is of yellow marble, so that it is found among the pale ones."""
    a = im.getchannel("A")
    rgb = im.convert("RGB")
    x0, y0, x1, y1 = a.point(lambda v: 255 if v >= 246 else 0).getbbox()
    inner = Image.new("L", im.size)
    inner.paste(255, (x0 + 20, y0 + 20, x1 - 20, y1 - 20))
    out = Image.composite(ImageChops.multiply(rgb, Image.new("RGB", im.size, color)), rgb, inner.filter(ImageFilter.GaussianBlur(3)))
    out.putalpha(a)
    return out


def load(path):
    with open(path + ".json") as f:
        return Image.open(path + ".png").convert("RGBA"), json.load(f)


# What the program puts on the page itself, and never as a plate of the toolkit.
THINGS = ("linen", "tuft", "board", "back", "coin", "cloth", "hang", "pole", "rack", "token", "laid", "laurel", "frame")


def ending(im, far):
    """The shadow of a head does not end at a line, where its piece of the sheet does."""
    a, w, h = im.getchannel("A"), im.width, im.height
    across, down = Image.new("L", (w, 1)), Image.new("L", (1, h))
    across.putdata([min(255, int(255 * (w - 1 - i) / far)) for i in range(w)])
    down.putdata([min(255, int(255 * (h - 1 - i) / far)) for i in range(h)])
    im.putalpha(ImageChops.multiply(ImageChops.multiply(a, across.resize((w, h))), down.resize((w, h))))
    return im


def sheet(folder, tribe, kinds, lines, quality=76):
    """Pieces beside each other; the plates and the other things of a people in two files."""
    files, spare, kind_of = {}, {}, {}
    for kind in kinds:
        im, d = load(f"{folder}/{tribe}-{kind}")
        k = d["scale"]
        for name, p in d["at"].items():
            (x0, y0, x1, y1), out = p["at"], p["out"]
            r = round((x0 - out) * k), round((y0 - out) * k), round((x1 + out) * k), round((y1 + out) * k)
            to = "things" if kind in ("sheet", "cloths") and name.split(".")[0] in THINGS else kind
            files.setdefault(to, []).append((r[3] - r[1], r[2] - r[0], name, r, out, im))
            spare[name], kind_of[name] = out * k, kind
    for to, all_ in files.items():
        wide, x, y, row, spots = 1480 if to in ("crew", "medals") else 1400, 0, 0, 0, []
        for h, w, name, r, out, im in sorted(all_, key=lambda p: p[:3], reverse=True):
            if x + w > wide:
                x, y, row = 0, y + row, 0
            if to == "faces":
                save(soft(ending(im.crop(r), spare[name] * .8), 11, 4), name.replace(".", "-"), quality)
                lines.append(f"{name} {name} 0 0 {w} {h} {out * k:.2f}")
                continue
            spots.append((x, y, r, im, name))
            lines.append(f"{to} {name} {x} {y} {w} {h} {out * k:.2f}")
            x, row = x + w + 2, max(row, h + 2)
        if not spots:
            continue
        out_ = Image.new("RGBA", (wide, y + row))
        for x, y, r, im, name in spots:
            piece = im.crop(r)
            if kind_of[name] in ("sheet", "cloths"):
                # (grass has hardly any border, and is only in the lower half)
                piece = alone(piece, piece.height * .4 if name.startswith("tuft") else spare[name])
            if name.startswith("cloth"):
                edge = round(spare[name]) - 1
                piece.paste((0, 0, 0, 0), (0, 0, edge, piece.height))
            words, much, lift = CALM.get(tribe, ((), 0, 1))
            if name in words:
                piece = calm(piece, much, lift)
            if name == "main":
                piece = golden(piece)
            if name.endswith(".hot") and tribe != "viking":
                piece = polished(piece, .85)
            if kind_of[name] == "medals":
                piece = ending(piece, spare[name] * .8)
            if name.split(".")[0] in PLATES and name != "row":
                piece = cast(piece, spare[name])
            out_.paste(piece, (x, y))
            if name == "row":  # only its line, not the shadow of the piece above it
                out_.paste((0, 0, 0, 0), (x, y, x + r[2] - r[0], y + (r[3] - r[1]) * 3 // 4))
                w, h = r[2] - r[0], r[3] - r[1]
                line = out_.crop((x, y, x + w, y + h))
                ends = Image.new("L", (w, 1))
                ends.putdata([min(255, max(0, min(i - 6, w - 7 - i) * 9)) for i in range(w)])
                line.putalpha(ImageChops.multiply(line.getchannel("A"), ends.resize((w, h))))
                out_.paste(line, (x, y))
        save(soft(out_), f"{tribe}-{to}", quality)
    return k


def scene(folder, tribe, kind, lines, quality=82):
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


def room(folder, tribe, lines, quality=84):
    """The wall of a page and the plinth below it: two pictures, for the start page has only the plinth."""
    im, d = load(f"{folder}/{tribe}-room")
    k = d["scale"]
    for name, y0, y1 in (("room", 30, 970), ("foot", 950, 1080)):
        part = im.crop((0, round(y0 * k), im.width, min(im.height, round(y1 * k))))
        save(part, f"{tribe}-{name}", quality)
        lines.append(f"{name} {name} 0 0 {part.width} {part.height} 0 0.00 {round(y0 * k) / k:.2f}")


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
    save(im, f"{tribe}-painted", 82)


def main():
    folder, tribes = sys.argv[1], sys.argv[2:]
    os.makedirs(OUT, exist_ok=True)
    for t in tribes:
        lines = []
        if t == "land":
            # (a little clearer: it is seen through a gate)
            im = ImageEnhance.Color(ImageEnhance.Contrast(Image.open(f"{folder}/land.png").convert("RGB")).enhance(1.10)).enhance(1.08)
            save(im, "land", 74)
            continue
        if t == "street":
            # its last columns go over into the first ones: what is wider sees it again
            im = Image.open(f"{folder}/street.png").convert("RGBA")
            over = im.width - 1920
            fade = Image.new("L", (over, 1))
            fade.putdata([round(255 * i / over) for i in range(over)])
            first, last = im.crop((0, 0, over, im.height)), im.crop((1920, 0, im.width, im.height))
            im.paste(Image.composite(first, last, fade.resize((over, im.height))), (0, 0))
            im = im.crop((0, 40, 1920, 260))
            save(ImageEnhance.Color(im).enhance(.92), "street", int(os.environ.get("QUALITY", 72)))
            continue
        if t == "medals":
            k = sheet(folder, "roman", ["medals"], lines, 84)
        elif t == "faces":
            # each in a file of its own, for a page shows only a few of them
            k = sheet(folder, "roman", ["faces"], lines, int(os.environ.get("QUALITY", 66)))
        else:
            k = sheet(folder, t, ["sheet", "cloths"], lines)
            sheet(folder, t, ["crew"], lines, 82)
            for kind in ("gate", "hall"):
                if os.path.exists(f"{folder}/{t}-{kind}.png"):
                    scene(folder, t, kind, lines)
            room(folder, t, lines)
            if os.path.exists(f"{folder}/{t}-painted-ranked.png"):
                painted(folder, t, lines)
        with open(f"{OUT}/{t}.txt", "w") as f:
            f.write(f"# made by art/menu/stone/pack.py\nscale {k}\n" + "\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
