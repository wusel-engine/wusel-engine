# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Puts the renders of brand.py together (with Blender's Python):
compose.py banner RENDER.png NAME.png OUT.png X,Y,WIDTH [sky] [evening] [size=WxH]    the name on the picture: its middle and width, in parts of the picture
compose.py name RENDER.png OUT.png [ROWS]                                      the golden letters get their gradient, their dark rim and depth
compose.py icon RENDER.png OUT.png [SIZE] [ground=dusk|green|gold|none]       a tile with round corners
compose.py sheet OUT.png BANNER.png ICON.png [SMALL_ICON.png]                 how both look where they are shown"""
import sys
import numpy as np
from PIL import Image, ImageDraw, ImageFilter


def dusk(w, h, at=(.30, .52), wide=.62):
    """The evening behind something that stands free: a warm glow in blue dusk."""
    y, x = np.mgrid[0:h, 0:w]
    d = np.hypot((x / w - at[0]) * w / h, y / h - at[1]) / (wide * 1.55)
    t = np.clip(d, 0, 1)[..., None]
    stops = [(0, (255, 196, 116)), (.28, (238, 140, 84)), (.55, (150, 82, 98)), (.8, (72, 56, 98)), (1, (38, 36, 74))]
    out = np.zeros((h, w, 3))
    for (a, c), (b, e) in zip(stops, stops[1:]):
        k = np.clip((t - a) / (b - a), 0, 1)
        out = np.where(t >= a, np.array(c) * (1 - k) + np.array(e) * k, out)
    out += np.random.default_rng(1).normal(0, 1.2, (h, w, 1))   # no steps in the gradient
    return Image.fromarray(np.clip(out, 0, 255).astype(np.uint8)).convert("RGBA")


def shadow(img, right, down, soft, dark, color=(20, 10, 24)):
    a = img.getchannel("A").filter(ImageFilter.GaussianBlur(soft)).point(lambda v: int(v * dark))
    s = Image.new("RGBA", img.size, (*color, 0))
    s.putalpha(a)
    out = Image.new("RGBA", img.size, (0, 0, 0, 0))
    out.paste(s, (round(right), round(down)))
    return out


def shine(img, much=.35, soft=9, above=170):
    """Light spreads a little round what is bright."""
    a = np.asarray(img.convert("RGB")).astype(np.float32)
    k = np.clip((a.max(2, keepdims=True) - above) / (255 - above), 0, 1)
    b = Image.fromarray((a * k).astype(np.uint8)).filter(ImageFilter.GaussianBlur(soft))
    b = np.asarray(b).astype(np.float32) * much
    return Image.fromarray(np.clip(255 - (255 - a) * (255 - b) / 255, 0, 255).astype(np.uint8)).convert("RGBA")


def evening(img, sky=(255, 197, 129)):
    """The even colour of the air becomes an evening sky, violet above; what stands far away in it takes a little of that."""
    a = np.asarray(img.convert("RGB")).astype(np.float32)
    h = a.shape[0]
    far = np.sqrt(((a - np.array(sky, np.float32)) ** 2).sum(2, keepdims=True))
    k = np.clip(1.15 - far / 90, 0, 1)
    y = (np.arange(h) / h)[:, None, None]
    stops = [(0, (78, 62, 122)), (.16, (150, 88, 128)), (.30, (226, 126, 104)), (.44, (255, 178, 104)), (1, sky)]
    g = np.zeros((h, 1, 3))
    for (p, c), (q, d) in zip(stops, stops[1:]):
        t = np.clip((y - p) / (q - p), 0, 1)
        g = np.where(y >= p, np.array(c) * (1 - t) + np.array(d) * t, g)
    return Image.fromarray(np.clip(a + (g - np.array(sky)) * k, 0, 255).astype(np.uint8)).convert("RGBA")


def cut(img):
    return img.crop(img.getchannel("A").getbbox())


def name(render, out, rows="1"):
    a = Image.open(render).convert("RGBA")
    m = round(a.width * .03)
    img = Image.new("RGBA", (a.width + 2 * m, a.height + 2 * m), (0, 0, 0, 0))
    img.paste(a, (m, m))
    q = np.asarray(img).astype(np.float32)
    ys = np.where(q[..., 3].max(1) > 20)[0]                 # the rows of letters: from bright yellow above to orange below
    n, y0, y1 = int(rows), ys[0], ys[-1] + 1
    t = np.zeros(q.shape[0])
    for y in range(y0, y1):
        t[y] = ((y - y0) / (y1 - y0) * n) % 1
    t = t[:, None, None]
    top, low = np.array((1.10, 1.14, 1.35)), np.array((.98, .72, .50))
    q[..., :3] = np.clip(q[..., :3] * (top * (1 - t) + low * t), 0, 255)
    img = Image.fromarray(q.astype(np.uint8))
    k = max(1, round(a.width / 170))
    def rim(by, color):                                     # spread, then cut off sharply; small gaps between the letters close
        big = img.getchannel("A").filter(ImageFilter.GaussianBlur(by * 1.1)).point(lambda v: 255 if v > 5 else 0)
        big = big.filter(ImageFilter.GaussianBlur(by * .7)).point(lambda v: max(0, min(255, (v - 150) * 6)))
        r = Image.new("RGBA", img.size, (*color, 0))
        r.putalpha(big)
        return r
    done = Image.new("RGBA", img.size, (0, 0, 0, 0))
    dark = rim(round(k * .8), (46, 20, 14))
    for y in range(k, -1, -1):                              # its depth
        done.alpha_composite(dark, (0, y))
    done.alpha_composite(img)
    cut(done).save(out)


def banner(render, name_, out, place, *more):
    pic = Image.open(render).convert("RGBA")
    size = next((tuple(int(v) for v in m[5:].split("x")) for m in more if m.startswith("size=")), pic.size)
    pic = pic.resize(size, Image.LANCZOS)
    w, h = size
    if "sky" in more:                                       # it stands free: evening behind it, a shadow below
        back = dusk(w, h)
        back.alpha_composite(shadow(pic, 0, h * .045, h * .03, .55))
        back.alpha_composite(pic)
        pic = back
    if "evening" in more:
        pic = evening(pic)
    pic = shine(pic, soft=h / 60)
    if name_ != "-":
        x, y, wide = (float(v) for v in place.split(","))
        n = cut(Image.open(name_).convert("RGBA"))
        n = n.resize((round(w * wide), round(n.height * w * wide / n.width)), Image.LANCZOS)
        layer = Image.new("RGBA", size, (0, 0, 0, 0))
        layer.alpha_composite(n, (round(w * x - n.width / 2), round(h * y - n.height / 2)))
        pic.alpha_composite(shadow(layer, h * .006, h * .016, h * .02, .85))
        pic.alpha_composite(layer)
    pic.convert("RGB").save(out)


GROUND = dict(dusk=((255, 190, 110), (196, 98, 82), (52, 44, 88)), green=((150, 196, 84), (70, 134, 58), (24, 62, 44)), gold=((255, 224, 140), (232, 160, 60), (140, 74, 34)),
              sea=((130, 206, 226), (48, 128, 178), (22, 50, 104)))


def icon(render, out, size="256", ground="ground=dusk", fill="fill=.94"):
    n, S = int(size), 1024
    pic = cut(Image.open(render).convert("RGBA"))
    k = float(fill[5:]) * S / max(pic.size)
    pic = pic.resize((round(pic.width * k), round(pic.height * k)), Image.LANCZOS)
    tile = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    if ground != "ground=none":
        a, b, c = (np.array(q, float) for q in GROUND[ground[7:]])
        y, x = np.mgrid[0:S, 0:S] / S
        t = np.clip(np.hypot(x - .5, y - .42) / .72, 0, 1)[..., None]
        g = np.where(t < .5, a + (b - a) * t * 2, b + (c - b) * (t * 2 - 1))
        tile = Image.fromarray(g.astype(np.uint8)).convert("RGBA")
        mask = Image.new("L", (S, S), 0)
        ImageDraw.Draw(mask).rounded_rectangle((0, 0, S - 1, S - 1), S * .22, 255)
    layer = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    layer.alpha_composite(pic, ((S - pic.width) // 2, (S - pic.height) // 2))
    tile.alpha_composite(shadow(layer, 0, S * .025, S * .02, .6))
    tile.alpha_composite(layer)
    if ground != "ground=none":
        tile.putalpha(mask)
    tile.resize((n, n), Image.LANCZOS).save(out)


def sheet(out, banner_, icon_, small=None):
    b, i, s = Image.open(banner_).convert("RGB"), Image.open(icon_).convert("RGBA"), Image.open(small or icon_).convert("RGBA")
    W = 1920
    page = Image.new("RGB", (W, b.height + 330), (24, 25, 32))
    page.paste(b, ((W - b.width) // 2, 0))
    y = b.height + 30
    card = b.copy()                                         # the card of the website: 372 x 120, cut like CSS cover
    k = max(372 / card.width, 120 / card.height)
    card = card.resize((round(card.width * k), round(card.height * k)), Image.LANCZOS)
    page.paste(card.crop(((card.width - 372) // 2, (card.height - 120) // 2, (card.width + 372) // 2, (card.height + 120) // 2)), (30, y))
    x = 440
    for ground in ((24, 25, 32), (242, 242, 244)):
        ImageDraw.Draw(page).rectangle((x, y - 10, x + 700, y + 270), fill=ground)
        q = x + 16
        for n in (256, 128, 64, 48, 32, 16):
            t = (s if n <= 32 else i).resize((n, n), Image.LANCZOS)
            page.paste(t, (q, y + 256 - n - 5), t)
            q += n + 18
        x += 730
    page.save(out)


if __name__ == "__main__":
    dict(banner=banner, name=name, icon=icon, sheet=sheet)[sys.argv[1]](*sys.argv[2:])
