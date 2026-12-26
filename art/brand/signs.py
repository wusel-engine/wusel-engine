# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The buttons of the README: a red board of the village's menu with a golden picture and golden words (with Blender's Python):
signs.py FOLDER

Shown half as large as they are. The pictures stand for the systems without showing anybody's logo."""
import math
import os
import sys
import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
SKINS = os.path.join(HERE, "..", "..", "crates")
BOARD = os.path.join(SKINS, "wusel-skin-village", "assets", "big-red.webp")
BLACK = os.path.join(HERE, "..", "menu", "village", "fonts", "AlegreyaSC-Black.ttf")
SANS = os.path.join(SKINS, "wusel-skin-village", "assets", "AlegreyaSans-Bold.ttf")
W, H = 540, 176
SIGNS = (("windows", "Windows", "Setup, 64-bit"), ("linux", "Linux", "and Steam Deck"), ("macos", "macOS", "Apple Silicon and Intel"),
         ("android", "Android", "Phones and tablets"), ("portmaster", "PortMaster", "Handhelds, experimental"), ("warpzone", "Warpzone", "Launcher, all systems"))


class Pen:
    """Shapes on a field of 100 × 100, eight times finer than they are used."""
    def __init__(self, px):
        self.k = px * 8 / 100
        self.im = Image.new("L", (px * 8, px * 8), 0)
        self.d = ImageDraw.Draw(self.im)
        self.px = px

    def poly(self, pts, on=255):
        self.d.polygon([(x * self.k, y * self.k) for x, y in pts], fill=on)

    def oval(self, x, y, rx, ry=None, on=255):
        ry = ry or rx
        self.d.ellipse([(x - rx) * self.k, (y - ry) * self.k, (x + rx) * self.k, (y + ry) * self.k], fill=on)

    def box(self, x0, y0, x1, y1, r=0, on=255):
        self.d.rounded_rectangle([x0 * self.k, y0 * self.k, x1 * self.k, y1 * self.k], r * self.k, fill=on)

    def line(self, pts, wide, on=255):
        self.d.line([(x * self.k, y * self.k) for x, y in pts], fill=on, width=round(wide * self.k), joint="curve")

    def done(self):
        return self.im.resize((self.px, self.px), Image.LANCZOS)


def picture(name, px):
    p = Pen(px)
    if name == "windows":                                   # the window of a house: frame, bars, sill and a round top
        p.oval(50, 40, 36), p.box(14, 38, 86, 84), p.box(6, 82, 94, 94, 3)
        p.oval(50, 40, 27, on=0), p.box(23, 38, 77, 76, on=0)
        p.box(46, 10, 54, 80), p.box(20, 42, 80, 50)
    elif name == "linux":                                   # a penguin
        p.oval(50, 24, 19, 20), p.oval(50, 58, 30, 36)
        p.poly([(24, 44), (6, 70), (14, 76), (30, 62)]), p.poly([(76, 44), (94, 70), (86, 76), (70, 62)])
        p.oval(50, 64, 19, 25, on=0), p.oval(43, 20, 4.5, 5.5, on=0), p.oval(57, 20, 4.5, 5.5, on=0)
        p.poly([(41, 29), (59, 29), (50, 39)], on=0)
        p.oval(35, 93, 15, 6), p.oval(65, 93, 15, 6)
    elif name == "macos":                                   # an apple, whole, from the orchard
        p.oval(34, 56, 25, 28), p.oval(66, 56, 25, 28), p.oval(50, 70, 26, 24)
        p.line([(50, 36), (52, 20), (58, 8)], 7)
        p.poly([(58, 22), (66, 8), (86, 4), (82, 18), (70, 26)])
        p.poly([(40, 24), (60, 24), (50, 38)], on=0)
        p.line([(50, 38), (52, 20), (57, 9)], 6)
    elif name == "android":                                 # a phone with a small house on it
        p.box(24, 3, 76, 97, 9), p.box(31, 13, 69, 83, 2, on=0), p.oval(50, 90, 3.6, on=0)
        p.poly([(50, 28), (66, 46), (62, 46), (62, 66), (38, 66), (38, 46), (34, 46)]), p.box(46, 54, 54, 66, on=0)
    elif name == "portmaster":                              # a handheld
        p.box(2, 24, 98, 78, 16), p.box(27, 32, 73, 70, 3, on=0)
        p.box(12.4, 38, 17.6, 56, on=0), p.box(6, 44.4, 24, 49.6, on=0)
        p.oval(82, 42, 4, on=0), p.oval(90, 50, 4, on=0)
        p.poly([(50, 38), (62, 51), (59, 51), (59, 65), (41, 65), (41, 51), (38, 51)])
    else:                                                   # a globe: everybody together
        p.oval(50, 50, 45), p.oval(50, 50, 37, on=0)
        for rx in (18,):
            q = Pen(px)
            q.oval(50, 50, rx + 4, 41), q.oval(50, 50, rx - 4, 41, on=0)
            p.im = Image.fromarray(np.maximum(np.asarray(p.im), np.asarray(q.im)))
            p.d = ImageDraw.Draw(p.im)
        p.box(8, 46, 92, 54), p.box(15, 25, 85, 32), p.box(15, 68, 85, 75)
    return p.done()


def golden(mask, deep=3):
    """Gold with a rounded edge, light from the upper left, on a dark rim; the mask is white where gold is."""
    a = np.asarray(mask.filter(ImageFilter.GaussianBlur(1.6))).astype(np.float32) / 255 * 2.6
    gy, gx = np.gradient(a)
    n = np.dstack([-gx, -gy, np.ones_like(a)])
    n /= np.linalg.norm(n, axis=2, keepdims=True)
    light = n @ (np.array((-.52, -.68, .52)) / np.linalg.norm((-.52, -.68, .52)))
    h = mask.height
    box = mask.getbbox()
    t = np.clip((np.arange(h) - box[1]) / max(1, box[3] - box[1]), 0, 1)[:, None, None]
    base = np.array((255, 222, 104)) * (1 - t) + np.array((242, 142, 40)) * t
    color = np.clip(base * (.52 + .92 * np.clip(light, 0, 1))[..., None], 0, 255)
    gold = Image.fromarray(np.dstack([color, np.asarray(mask)]).astype(np.uint8), "RGBA")
    rim = mask.filter(ImageFilter.GaussianBlur(deep * .9)).point(lambda v: min(255, int(v * 5.5)))
    out = Image.new("RGBA", mask.size, (0, 0, 0, 0))
    dark = Image.new("RGBA", mask.size, (46, 14, 10, 0))
    dark.putalpha(rim)
    for y in range(deep):
        out.alpha_composite(dark, (0, y))
    out.alpha_composite(gold)
    return out


def words(text, font, size, wide, height, y):
    im = Image.new("L", (wide, height), 0)
    f = ImageFont.truetype(font, size)
    ImageDraw.Draw(im).text((0, y), text, font=f, fill=255, anchor="ls")
    return im


def button(name, title, more):
    board = Image.open(BOARD).convert("RGBA")
    board = board.crop(board.getchannel("A").point(lambda v: 255 if v > 200 else 0).getbbox())
    # its corners keep their form, the boards between them are as long as needed
    k = H / board.height
    board = board.resize((round(board.width * k), H), Image.LANCZOS)
    c, out = 60, Image.new("RGBA", (W, H), (0, 0, 0, 0))
    out.paste(board.crop((c, 0, board.width - c, H)).resize((W - 2 * c, H), Image.LANCZOS), (c, 0))
    out.paste(board.crop((0, 0, c, H)), (0, 0))
    out.paste(board.crop((board.width - c, 0, board.width, H)), (W - c, 0))
    px = 104
    sign = Image.new("L", (W, H), 0)
    sign.paste(picture(name, px), (34, (H - px) // 2 - 1))
    out.alpha_composite(golden(sign))
    x, size = 160, 56
    while ImageFont.truetype(BLACK, size).getlength(title) > W - x - 30:
        size -= 1
    t = Image.new("L", (W, H), 0)
    ImageDraw.Draw(t).text((x, 90), title, font=ImageFont.truetype(BLACK, size), fill=255, anchor="ls")
    out.alpha_composite(golden(t))
    size = 30
    while ImageFont.truetype(SANS, size).getlength(more) > W - x - 26:
        size -= 1
    f = ImageFont.truetype(SANS, size)
    s = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    ImageDraw.Draw(s).text((x + 2, 132), more, font=f, fill=(48, 8, 8, 200), anchor="ls")
    s = s.filter(ImageFilter.GaussianBlur(1.6))
    ImageDraw.Draw(s).text((x + 2, 130), more, font=f, fill=(255, 238, 210, 255), anchor="ls")
    out.alpha_composite(s)
    return out


if __name__ == "__main__":
    to = sys.argv[1]
    os.makedirs(to, exist_ok=True)
    for name, title, more in SIGNS:
        button(name, title, more).save(os.path.join(to, f"get-{name}.webp"), quality=88, method=6)
