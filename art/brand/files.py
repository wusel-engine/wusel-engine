# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The symbols of our files (savegame, replay, map, match), drawn anew for every size: files.py [SHEET.png]

A sheet in the blue of the icon with a golden sign on it. The edges lie on whole pixels in each size, and the small ones have
fewer and larger parts. Writes packaging/files/<kind>-<size>.png and packaging/windows/<kind>.ico."""
import io
import math
import os
import struct
import sys
from PIL import Image, ImageChops, ImageDraw, ImageFilter

HOME = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
SIZES = (16, 20, 24, 32, 40, 48, 64, 96, 128, 256)
# (the sizes that desktops of Linux ask for)
LINUX = (16, 24, 32, 48, 64, 128, 256)
KINDS = ("save", "replay", "map", "match")

GOLD = ((255, 236, 164), (245, 190, 70), (190, 116, 26))
PAPER = ((255, 247, 222), (240, 222, 176), (214, 186, 130))
BLUE = ((52, 112, 168), (26, 70, 118), (12, 36, 70))
RED = ((236, 92, 66), (204, 50, 38), (140, 24, 22))
GREEN = ((150, 190, 84), (104, 158, 60), (66, 118, 44))
EDGE = (6, 18, 38)


class Page:
    def __init__(self, n):
        global K   # so many times as large it is drawn
        K = 16 if n <= 48 else 8 if n < 128 else 4
        self.n, self.im = n, Image.new("RGBA", (n * K, n * K), (0, 0, 0, 0))

    def shape(self, draw):
        m = Image.new("L", self.im.size, 0)
        draw(ImageDraw.Draw(m))
        return m

    def poly(self, *points):
        return self.shape(lambda d: d.polygon([(x * K, y * K) for x, y in points], 255))

    def box(self, x0, y0, x1, y1, r=0):
        return self.shape(lambda d: d.rounded_rectangle((x0 * K, y0 * K, x1 * K - 1, y1 * K - 1), r * K, 255))

    def ring(self, x, y, r, wide, a, b):
        return self.shape(lambda d: d.arc(((x - r) * K, (y - r) * K, (x + r) * K, (y + r) * K), a, b, 255, max(1, round(wide * K))))

    def paint(self, mask, colours, light=255):
        """From above to below in three colours, over what the shape covers."""
        box = mask.getbbox()
        if not box:
            return
        h, out = box[3] - box[1], Image.new("RGBA", (1, mask.height))
        for y in range(mask.height):
            t = min(1, max(0, (y - box[1]) / max(1, h - 1))) * 2
            a, b = (colours[0], colours[1]) if t < 1 else (colours[1], colours[2])
            t -= t >= 1
            out.putpixel((0, y), tuple(round(p + (q - p) * t) for p, q in zip(a, b)) + (255,))
        layer = out.resize(mask.size)
        layer.putalpha(mask.point(lambda v: v * light // 255))
        self.im.alpha_composite(layer)

    def flat(self, mask, colour, light=255):
        self.paint(mask, (colour,) * 3, light)

    def raised(self, mask, colours, wide):
        """A thing with a dark edge and a shadow, and light on its upper rim."""
        w = max(1, round(wide * K))
        self.flat(ImageChops.offset(mask, 0, w).filter(ImageFilter.GaussianBlur(w)), EDGE, 150)
        self.flat(mask.filter(ImageFilter.MaxFilter(w | 1)), EDGE, 235)
        self.paint(mask, colours)
        if self.n >= 48:
            self.flat(ImageChops.subtract(mask, ImageChops.offset(mask, 0, max(1, w // 2))), (255, 255, 255), 150)

    def done(self):
        a = self.im.convert("RGBa").resize((self.n, self.n), Image.BOX)
        a = a.convert("RGBA")
        # (a shape reaches a sixteenth of a pixel too far at the right and below)
        a.putalpha(a.getchannel("A").point(lambda v: 0 if v < 32 else v))
        return a


def sheet(p):
    """The page: how wide it is, its fold, and where a sign has room."""
    n = p.n
    side = max(1, round(n * .11))
    top, low = (0, n) if n <= 24 else (round(n * .03), n - round(n * .03))
    fold = max(4, round(n * .24))
    line = max(1, round(n / 40))
    x0, x1 = side, n - side
    page = p.poly((x0, top), (x1 - fold, top), (x1, top + fold), (x1, low), (x0, low))
    inner = p.poly((x0 + line, top + line), (x1 - fold - line * .4, top + line), (x1 - line, top + fold + line * .4), (x1 - line, low - line), (x0 + line, low - line))
    p.paint(page, GOLD)
    p.paint(inner, BLUE)
    corner = p.poly((x1 - fold, top), (x1, top + fold), (x1 - fold, top + fold))
    p.paint(corner, GOLD)
    if n >= 32:
        p.paint(p.poly((x1 - fold + line, top + 2.4 * line), (x1 - 2.4 * line, top + fold - line), (x1 - fold + line, top + fold - line)), PAPER)
    return x0 + line, top + fold, x1 - line, low - line


def save(p, x0, y0, x1, y1):
    """A disk."""
    n = p.n
    s = round((x1 - x0) * (.86 if n <= 24 else .74))
    s -= (x1 - x0 - s) % 2
    x, y = x0 + (x1 - x0 - s) // 2, round(y0 + (y1 - y0 - s) / 2 + (0 if n > 24 else 0))
    cut = s * .2
    disk = p.poly((x, y), (x + s - cut, y), (x + s, y + cut), (x + s, y + s), (x, y + s))
    p.raised(disk, GOLD, max(.6, n / 48))
    # the slide above, the label below
    a, b, c = round(s * .25), round(s * .7), max(2, round(s * .32))
    p.paint(p.box(x + a, y, x + b, y + c), BLUE)
    if n >= 32:
        p.paint(p.box(x + round(s * .5), y + max(1, round(s * .05)), x + round(s * .62), y + c - max(1, round(s * .05))), GOLD)
    m = max(1, round(s * .16))
    label = p.box(x + m, y + round(s * .5), x + s - m, y + s)
    p.paint(label, PAPER)
    if n >= 40:
        step = s * .13
        for k in range(3 if n >= 64 else 2):
            t = max(1, round(s * .035))
            q = round(y + s * .5 + step * (k + .75) * (1 if n >= 64 else 1.25))
            p.flat(p.box(x + m * 2, q, x + s - m * 2, q + t), (120, 96, 56))


def replay(p, x0, y0, x1, y1):
    """Played once more: an arrow round the sign for playing."""
    n = p.n
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    if n <= 24:
        h = round((y1 - y0) * .84)
        h -= h % 2
        w = round(h * .82)
        x = round(cx - w * .42)
        p.raised(p.poly((x, cy - h / 2), (x + w, cy), (x, cy + h / 2)), GOLD, .6)
        return
    r = (x1 - x0) * .4
    wide = max(2, r * .24)
    ring = p.ring(cx, cy, r, wide, -30, 250)
    # its head, at the upper end
    a = math.radians(250)
    mid = r - wide / 2
    at = (cx + mid * math.cos(a), cy + mid * math.sin(a))
    along, out = (-math.sin(a), math.cos(a)), (math.cos(a), math.sin(a))
    long, half = wide * 1.7, wide * 1.35
    head = p.poly(*[(at[0] + along[0] * u + out[0] * v, at[1] + along[1] * u + out[1] * v) for u, v in ((long, 0), (-.1 * wide, half), (-.1 * wide, -half))])
    p.raised(ImageChops.lighter(ring, head), GOLD, max(.6, n / 56))
    t = r * .5
    p.raised(p.poly((cx - t * .62, cy - t), (cx + t, cy), (cx - t * .62, cy + t)), PAPER, max(.5, n / 64))


def map_(p, x0, y0, x1, y1):
    """A folded map with a way to a cross."""
    n = p.n
    w = round((x1 - x0) * (.92 if n <= 24 else .82) / 3) * 3
    h = round((y1 - y0) * (.8 if n <= 24 else .66))
    x, y = round(x0 + (x1 - x0 - w) / 2), round(y0 + (y1 - y0 - h) / 2)
    up = max(1, round(h * .13))
    part = w // 3
    tops = [y + up, y, y + up, y]
    whole = p.poly(*[(x + part * k, tops[k]) for k in range(4)], *[(x + part * k, tops[k] + h - up) for k in (3, 2, 1, 0)])
    p.raised(whole, PAPER, max(.6, n / 56))
    for k in range(3):
        side = p.poly((x + part * k, tops[k]), (x + part * (k + 1), tops[k + 1]), (x + part * (k + 1), tops[k + 1] + h - up), (x + part * k, tops[k] + h - up))
        p.paint(side, GOLD if k == 1 else PAPER, 255 if k != 1 else 190)
    # land in it, and what is marked there: from 32 pixels on a way to a cross
    land = [(0, .52), (.14, .44), (.3, .56), (.46, .5), (.6, .7), (.8, .74), (1, .62), (1, 1.2), (0, 1.2)]
    p.paint(ImageChops.multiply(whole, p.poly(*[(x + w * a, y + h * b) for a, b in land])), GREEN, 235 if n <= 24 else 215)
    for k in (1, 2):
        t = max(1, round(n / 64))
        p.flat(ImageChops.multiply(whole, p.box(x + part * k - t, y, x + part * k, y + h)), EDGE, 80)
    if n <= 24:
        d = 2 if n < 20 else 3
        a, b = x + w - part // 2 - d // 2 - 1, y + round(h * .24)
        return p.paint(p.box(a, b, a + d, b + d), RED)
    if n >= 32:
        dots, r = 5 if n >= 48 else 4, max(1, n * .017)
        for k in range(dots):
            t = k / dots
            q = (x + w * (.12 + .56 * t), y + h * (.8 - .42 * t + .1 * math.sin(t * 7)))
            p.flat(p.shape(lambda d: d.ellipse([(c + s * r) * K for s in (-1, 1) for c in q], 255)), (112, 72, 24))
    # the cross
    c, s, t = (x + w * .8, y + h * .36), w * .11, w * .045
    s, t = max(s, 1.5), max(t, .8)
    cross = [(-t, 0), (-s - t, -s), (-s, -s - t), (0, -t), (s, -s - t), (s + t, -s), (t, 0), (s + t, s), (s, s + t), (0, t), (-s, s + t), (-s - t, s)]
    p.paint(p.poly(*[(c[0] + a, c[1] + b) for a, b in cross]), RED)


def match(p, x0, y0, x1, y1):
    """A flag, as on the button with which a match goes on."""
    n = p.n
    h = round((y1 - y0) * (.9 if n <= 24 else .76))
    w = round((x1 - x0) * (.8 if n <= 24 else .66))
    x, y = round((x0 + x1 - w) / 2), round((y0 + y1 - h) / 2)
    pole = max(1 if n < 24 else 2, round(n * .045))
    top, low = y + (0 if n <= 24 else round(h * .06)), y + round(h * .6)
    rim = max(.6, n / 56)
    if n <= 24:
        cloth = p.poly((x + pole, top), (x + w, top + (low - top) * .5), (x + pole, low))
    else:
        # (it waves: both edges go down and up once)
        steps, wave = 24, h * .06
        edge = [(x + pole + (w - pole) * k / steps, wave * math.sin(math.tau * k / steps)) for k in range(steps + 1)]
        cloth = p.poly(*[(a, top + wave + b) for a, b in edge], *[(a, low - wave + b) for a, b in reversed(edge)])
    p.raised(cloth, RED, rim)
    p.raised(p.box(x, y, x + pole, y + h, pole * .3), GOLD, rim)
    if n >= 48:
        r = pole * .95
        cx = x + pole / 2
        p.raised(p.shape(lambda d: d.ellipse([c * K for c in (cx - r, y - r, cx + r, y + r)], 255)), GOLD, rim)


def picture(kind, n):
    p = Page(n)
    {"save": save, "replay": replay, "map": map_, "match": match}[kind](p, *sheet(p))
    return p.done()


def ico(pictures):
    out, at = b"", 6 + 16 * len(pictures)
    head = struct.pack("<HHH", 0, 1, len(pictures))
    for im in pictures:
        f = io.BytesIO()
        im.save(f, "PNG", optimize=True)
        head += struct.pack("<BBBBHHII", im.width % 256, im.height % 256, 0, 0, 1, 32, len(f.getvalue()), at + len(out))
        out += f.getvalue()
    return head + out


def main():
    all_ = {k: [picture(k, n) for n in SIZES] for k in KINDS}
    os.makedirs(os.path.join(HOME, "packaging/files"), exist_ok=True)
    for kind, pictures in all_.items():
        for im in pictures:
            if im.width in LINUX:
                im.save(os.path.join(HOME, f"packaging/files/{kind}-{im.width}.png"), optimize=True)
        with open(os.path.join(HOME, f"packaging/windows/{kind}.ico"), "wb") as f:
            f.write(ico(pictures))
    if len(sys.argv) > 1:
        out = Image.new("RGB", (1180, 1130), (242, 242, 242))
        ImageDraw.Draw(out).rectangle((590, 0, 1180, 1130), fill=(32, 32, 36))
        for row, kind in enumerate(KINDS):
            for half in (0, 590):
                x = 10
                for im in reversed(all_[kind]):
                    if im.width in (256, 64, 48, 32, 24, 16):
                        out.paste(im, (half + x, 14 + row * 280), im)
                        x += im.width + 14
                # the small ones once more, four times as large
                x = 280
                for im in all_[kind][:4:2]:
                    big = im.resize((im.width * 5, im.width * 5), Image.NEAREST)
                    out.paste(big, (half + x, 100 + row * 280), big)
                    x += big.width + 14
        out.save(sys.argv[1])


if __name__ == "__main__":
    main()
