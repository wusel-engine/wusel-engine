# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The finished pictures from the large renders: the README's banner, the pictures a launcher and a web page want.

    finish.py site SITE.png OUT_FOLDER              banner.webp social.jpg wide.png
    finish.py place PLACE.png NAME2.png OUT_FOLDER  capsule.png as it was first: a piece of the banner's scene
    finish.py tile TILE.png NAME2.png OUT.png       capsule.png: the upright tile from a scene of its own, 600x900
    finish.py handheld PLACE.png NAME1.png OUT.png  packaging/portmaster/screenshot.png, the name in one row
    finish.py strip STRIP.png OUT_FOLDER [FILE]     hero.png (wide, without the name), or card.jpg (with it)
    finish.py logo NAME2.png OUT_FOLDER             logo.png (the name alone, free)

SITE and PLACE are `brand.py site` and `brand.py place` at 2:1, STRIP is `place` at 1920x620 or `site` at
1240x400, NAME1 and NAME2 come from `compose.py name`.
"""
import os
import sys

import numpy as np
from PIL import Image

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from compose import cut, shadow, shine  # noqa: E402

AIR = np.array((255, 197, 129), np.float32)                 # the even colour the renders have for a sky
STOPS = [(0, (70, 66, 132)), (.30, (138, 92, 142)), (.58, (222, 124, 112)), (.82, (255, 172, 106)), (1, (255, 206, 138))]


def sky(img, horizon):
    """An evening sky in place of the even air, from the upper edge to `horizon` (a part of the height). Only air that hangs
    together with the upper edge changes, lamps and straw of the same colour do not."""
    a = np.asarray(img.convert("RGB")).astype(np.float32)
    h, w = a.shape[:2]
    k = np.clip(1.25 - np.sqrt(((a - AIR) ** 2).sum(2)) / 60, 0, 1)
    seen = np.minimum.accumulate(k > .02, axis=0)           # down from the edge until something stands in the way
    k = k * seen
    y = np.arange(h) / h / horizon
    g = np.stack([np.interp(y, [p for p, _ in STOPS], [c[i] for _, c in STOPS]) for i in range(3)], 1)[:, None, :]
    a = a * (1 - k[..., None]) + (g + (a - AIR)) * k[..., None]
    grain = np.random.default_rng(4).normal(0, .8, (h, w, 1))   # no steps in the soft colours
    return Image.fromarray(np.clip(a + grain * k[..., None], 0, 255).astype(np.uint8)).convert("RGBA")


def packed(img, path, most=0):
    """As good as it goes below `most` bytes; a .png as it is (Steam wants its pictures so)."""
    if path.endswith("png"):
        img.convert("RGB").save(path)
        return print(os.path.basename(path), img.size, os.path.getsize(path) // 1000, "KB")
    for q in range(94, 40, -3):
        img.convert("RGB").save(path, quality=q, **(dict(method=6) if path.endswith("webp") else dict(optimize=True, subsampling=0)))
        if os.path.getsize(path) <= most:
            break
    print(os.path.basename(path), img.size, os.path.getsize(path) // 1000, "KB, quality", q)


def part(img, top, low, size):
    """The rows from `top` to `low` (parts of the height), as wide as `size` wants them, from the middle."""
    w, h = img.size
    y0, y1 = round(h * top), round(h * low)
    wide = min(w, round((y1 - y0) * size[0] / size[1]))
    x0 = (w - wide) // 2
    y1 = y0 + round(wide * size[1] / size[0])
    return img.crop((x0, y0, x0 + wide, y1)).resize(size, Image.LANCZOS)


def site(render, out):
    pic = sky(Image.open(render), .27)
    pic = shine(pic, soft=pic.height / 90)
    packed(part(pic, .07, .94, (2560, 1114)) if pic.width >= 2560 else part(pic, .07, .94, (1920, 835)), out + "/banner.webp", 480_000)
    packed(part(pic, 0, 1, (1280, 640)), out + "/social.jpg", 900_000)
    packed(part(pic, .03, .97, (920, 430)), out + "/wide.png")


def rows(name, wide, gap):
    """The name in two rows, `gap` between them."""
    n = cut(Image.open(name).convert("RGBA"))
    free = np.where(np.asarray(n)[..., 3].max(1) == 0)[0]
    two = [cut(n.crop((0, 0, n.width, free[0]))), cut(n.crop((0, free[-1] + 1, n.width, n.height)))]
    k = wide / n.width
    two = [t.resize((round(t.width * k), round(t.height * k)), Image.LANCZOS) for t in two]
    done = Image.new("RGBA", (wide, two[0].height + gap + two[1].height), (0, 0, 0, 0))
    y = 0
    for t in two:
        done.alpha_composite(t, ((wide - t.width) // 2, y))
        y += t.height + gap
    return done


def under(render, size, x, low, more, horizon):
    """A part of the place from `x` to the row `low`, with `more` rows of sky above."""
    a = Image.open(render).convert("RGB")
    k = a.height / 960
    x0, y1, more = round(x * k), round(low * k), round(more * k)
    wide = round((y1 + more) * size[0] / size[1])
    pic = Image.new("RGB", (wide, y1 + more), tuple(int(v) for v in AIR))
    pic.paste(a.crop((x0, 0, x0 + wide, y1)), (0, more))
    return shine(sky(pic, horizon), soft=a.height / 90).resize(size, Image.LANCZOS)


def signed(pic, n, y, k=1):
    """With the name `n` in the middle, from the row `y` on."""
    layer = Image.new("RGBA", pic.size, (0, 0, 0, 0))
    layer.alpha_composite(n, ((pic.width - n.width) // 2, y))
    pic.alpha_composite(shadow(layer, 3 * k, 8 * k, 10 * k, .8))
    pic.alpha_composite(layer)
    return pic


def place(render, name, out):
    packed(signed(under(render, (600, 900), 842, 738, 222, .46), rows(name, 500, 14), 34), out + "/capsule.png")


def tile(render, name, out):
    pic = sky(Image.open(render), .40)
    pic = shine(pic, soft=pic.height / 90)
    k = pic.width / 600
    pic = signed(pic, rows(name, round(470 * k), round(13 * k)), round(26 * k), k)
    packed(pic.resize((600, 900), Image.LANCZOS), out)


def handheld(render, name1, out):
    n = cut(Image.open(name1).convert("RGBA"))
    n = n.resize((570, round(n.height * 570 / n.width)), Image.LANCZOS)
    pic = signed(under(render, (640, 480), 560, 890, 90, .27), n, 14)
    pic = pic.convert("RGB")
    pic.quantize(palette=pic.quantize(256), dither=Image.Dither.FLOYDSTEINBERG).save(out, optimize=True)     # small enough for git


def strip(render, out, to="hero.png"):
    pic = Image.open(render)
    pic = shine(sky(pic, .17), soft=pic.height / 60)
    packed(pic, f"{out}/{to}", 600_000)


def logo(name, out):
    wide = cut(Image.open(name).convert("RGBA")).width      # (the rows as close together as on the tile)
    rows(name, wide, round(wide * .028)).save(out + "/logo.png", optimize=True)


if __name__ == "__main__":
    dict(site=site, place=place, tile=tile, strip=strip, logo=logo, handheld=handheld)[sys.argv[1]](*sys.argv[2:])
