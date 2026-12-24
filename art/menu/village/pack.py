# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""From the renders to the files of the skin: pack.py RENDERS OUT signs|rooms|start [names …]
Boards get the shadow they throw on what is behind them; everything becomes WebP. Prints what it all weighs."""
import os
import sys

from PIL import Image, ImageChops, ImageFilter

# boards that hang or stand before something; planks and the like lie flat on it
LIFTED = {"big": 1.0, "big-red": 1.0, "big-gold": 1.0, "big-gold-red": 1.0, "small": .8, "small-red": .8, "small-dark": .8, "panel": 1.2, "sheet": .7, "slip": .7, "slip-gold": .7, "slip-red": .7,
          "card": .8, "card-gold": .8, "card-red": .8, "bubble": .8, "frame": .8, "seal": .6, "knob": .6}
QUALITY = {"rooms": 80, "start": 84}


def shadow(im, k):
    """Light from the upper left: the shadow falls to the lower right, soft."""
    a = im.getchannel("A")
    s = ImageChops.offset(a, round(5 * k), round(9 * k)).filter(ImageFilter.GaussianBlur(7 * k)).point(lambda v: int(v * .55))
    # nothing may be cut at the edge of the picture
    w, h = im.size
    m = Image.new("L", (w, h), 0)
    m.paste(255, (6, 6, w - 6, h - 6))
    s = ImageChops.multiply(s, m.filter(ImageFilter.GaussianBlur(3)))
    under = Image.new("RGBA", im.size, (22, 12, 4, 0))
    under.putalpha(s)
    return Image.alpha_composite(under, im)


def main():
    src, out, kind, *names = sys.argv[1:]
    os.makedirs(out, exist_ok=True)
    total = 0
    for f in sorted(os.listdir(src)):
        n, e = os.path.splitext(f)
        if e != ".png" or (names and n not in names):
            continue
        im = Image.open(os.path.join(src, f))
        to = os.path.join(out, n + ".webp")
        if kind == "signs":
            im = im.convert("RGBA")
            if n in LIFTED:
                im = shadow(im, LIFTED[n])
            im.save(to, quality=88, alpha_quality=90, method=6)
        else:
            im.convert("RGB").save(to, quality=QUALITY[kind], method=6)
            # a few pixels, shown until the file is read
            tiny = im.convert("RGB").resize((48, max(1, round(48 * im.height / im.width))), Image.LANCZOS)
            tiny.save(os.path.join(out, n + ".tiny.webp"), quality=70, method=6)
        total += os.path.getsize(to)
        print(f"{n:20} {im.width}x{im.height} {os.path.getsize(to) / 1024:7.0f} kB")
    print(f"together {total / 1048576:.2f} MB")


main()
