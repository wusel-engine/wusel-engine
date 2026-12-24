# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""From the renders to the files of the skin: pack.py RENDERS OUT signs|rooms|start|party|guests|walker|puff [names …]
Boards get the shadow they throw on what is behind them; everything becomes WebP. Prints what it all weighs."""
import json
import os
import sys

from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageStat

# boards that hang or stand before something; planks and the like lie flat on it
LIFTED = {"big": 1.0, "big-red": 1.0, "big-gold": 1.0, "big-gold-red": 1.0, "small": .8, "small-red": .8, "small-dark": .8, "panel": 1.2, "sheet": .7, "slip": .7, "slip-gold": .7, "slip-red": .7,
          "card": .8, "card-gold": .8, "card-red": .8, "bubble": .8, "frame": .8, "seal": .6, "knob": .6}
QUALITY = {"rooms": 80, "start": 84}
# what stands on the village is a little brighter than it was rendered: it is to be read before the houses
BRIGHT = {"big": 1.13, "big-red": 1.15, "big-gold": 1.13, "big-gold-red": 1.15, "small": 1.13, "small-red": 1.15}


def light(im, k):
    r, g, b, a = im.split()
    up = [round(255 * min(1, v / 255 * k - max(0, v / 255 * k - .86) * .45)) for v in range(256)]
    return Image.merge("RGBA", (r.point(up), g.point(up), b.point(up), a))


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


def quiet(im):
    """The joints between the planks of a panel become faint: text runs across them."""
    px, grey = im.load(), im.convert("L")
    x0, x1 = 110, im.width - 110
    light = [ImageStat.Stat(grey.crop((x0, y, x1, y + 1))).mean[0] for y in range(im.height)]
    for y in range(60, im.height - 60):
        usual = sorted(light[y - 14:y + 15])[14]
        if light[y] < usual - 5:
            for x in range(52, im.width - 52):              # mostly what is a little above
                p, q = px[x, y], px[x, y - 9]
                px[x, y] = (*(int(c * .14 + d * .82) for c, d in zip(p[:3], q[:3])), p[3])
    return im


def puff(to, size=96):
    """A ball of smoke that is soft all round."""
    noise = Image.effect_noise((size, size), 60).filter(ImageFilter.GaussianBlur(size / 11))
    noise = noise.point(lambda v: max(0, min(255, int((v - 128) * 9 + 178))))
    ball = Image.new("L", (size, size), 0)
    ImageDraw.Draw(ball).ellipse((size * .16, size * .16, size * .84, size * .84), fill=235)
    ball = ImageChops.multiply(ball.filter(ImageFilter.GaussianBlur(size / 9)), noise)
    im = Image.merge("RGBA", (*Image.new("RGB", ball.size, (232, 228, 220)).split(), ball))
    im.save(os.path.join(to, "puff.webp"), quality=85, method=6)


def party(src, out):
    """The sheet of party.py: a picture for each figure and tent, and a strip of the fire."""
    im, of = Image.open(src).convert("RGBA"), json.load(open(src[:-4] + ".json"))
    C, D = of["cell"]
    cell = lambda col, row: im.crop((col * C, row * D, (col + 1) * C, (row + 1) * D))
    all_ = {f"folk{i}": cell(i % 10, i // 10) for i in range(20)}
    all_ |= {f"tent{i}": cell(i, 7) for i in range(10)} | {"place": cell(0, 6), "fire": im.crop((C, 6 * D, 9 * C, 7 * D))}
    total = 0
    for n, c in all_.items():
        c = light(c, 1.0 if n == "fire" else 1.14)
        if n != "fire":                                    # no shadow of the neighbours, and an end to their own that is not cut off
            px = c.load()
            for x in range(C):
                k = 0 if x < .2 * C else min(1, max(0, (.97 * C - x) / (.24 * C)))
                for y in range(D):
                    r, g, b, a = px[x, y]
                    if y >= D - 4 or (max(r, g, b) < 30 and (y < 6 or y >= D - 9)):
                        px[x, y] = (0, 0, 0, 0)
                    elif max(r, g, b) < 14 and a < 215 and not n.startswith("tent"):
                        px[x, y] = (r, g, b, round(max(0, a - 16) * 215 / 199 * k))   # (the ground leaves a haze)
        c.save(os.path.join(out, n + ".webp"), quality=86, alpha_quality=90, method=6)
        total += os.path.getsize(os.path.join(out, n + ".webp"))
    print(f"{len(all_)} pictures, {total / 1024:.0f} kB, cell {C}x{D}")


def guests(src, out):
    """The two rows of guests.py (SRC-0.png, SRC-1.png): a picture for each colour, and the empty stool."""
    total = 0
    for row in (0, 1):
        im = Image.open(f"{src}-{row}.png").convert("RGBA")
        k = im.width / 2400
        for i in range(11 if row == 0 else 10):
            x = 200 + i * 180 - 75
            to = os.path.join(out, "stool.webp" if i == 10 else f"back{row * 10 + i}.webp")
            im.crop([round(q * k) for q in (x, 20, x + 150, 270)]).save(to, quality=86, alpha_quality=90, method=6)
            total += os.path.getsize(to)
    print(f"21 pictures, {total / 1024:.0f} kB")


def walker(src, out, cell=160, first=3):
    """The sheet of walker.py: he rests with both feet on the ground (step `first`), and no shadow reaches into the next cell."""
    for n, q, k in (("walker", 86, .7), ("walker.seat", 84, .4)):         # (the colour of his clothes is soft enough at that size)
        im = Image.open(src[:-4] + n[6:] + ".png").convert("RGBA")
        if n == "walker":
            # a shadow is black and not quite there
            r, g, b, a = im.split()
            dark = ImageChops.lighter(ImageChops.lighter(r, g), b).point(lambda v: 255 if v < 14 else 0)
            dark = ImageChops.multiply(dark, a.point(lambda v: 255 if v < 215 else 0))
            keep = Image.new("L", (cell, 1))
            keep.putdata([max(0, round(255 * (x / cell - .24) / .1)) if x < cell * .34 else 255 if x < cell * .7 else max(0, round(255 * (cell * .97 - x) / (cell * .27))) for x in range(cell)])
            ramp = Image.new("L", im.size)
            for x in range(0, im.width, cell):
                ramp.paste(keep.resize((cell, im.height)), (x, 0))
            im.putalpha(ImageChops.multiply(a, Image.composite(ramp, Image.new("L", im.size, 255), dark)))
        turned = Image.new("RGBA", im.size)
        turned.paste(im.crop((first * cell, 0, im.width, im.height)), (0, 0))
        turned.paste(im.crop((0, 0, first * cell, im.height)), (im.width - first * cell, 0))
        turned = turned.resize((round(im.width * k), round(im.height * k)), Image.LANCZOS)
        to = os.path.join(out, n + ".webp")
        turned.save(to, quality=q, alpha_quality=90, method=6)
        print(f"{n:12} {turned.width}x{turned.height} {os.path.getsize(to) / 1024:.0f} kB")


def start(src, out, name, scale, crops, quality, wide=0):
    """One render with land around the page: a picture for each shape of window. crops: name -> x, y, w, h in pixels of it at
    100 percent."""
    im = Image.open(src).convert("RGB")
    for n, box in crops.items():
        c = im.crop([round(q * scale) for q in (box[0], box[1], box[0] + box[2], box[1] + box[3])])
        if wide:                                           # no larger than that
            c = c.resize((wide, round(wide * c.height / c.width)), Image.LANCZOS)
        to = os.path.join(out, name.replace("*", n))
        c.save(to + ".webp", quality=quality, method=6)
        c.resize((48, round(48 * c.height / c.width)), Image.LANCZOS).save(to + ".tiny.webp", quality=70, method=6)
        print(f"{os.path.basename(to):20} {c.width}x{c.height} {os.path.getsize(to + '.webp') / 1024:7.0f} kB")


# the land around the 1920 x 1080 of the page: scene.py desktop … more=320,0,320,120
AROUND = {"tall": (320, 0, 1920, 1200), "wide": (0, 0, 2560, 1080)}


def main():
    src, out, kind, *names = sys.argv[1:]
    os.makedirs(out, exist_ok=True)
    if kind == "puff":
        return puff(out)
    if kind == "walker":
        return walker(src, out)
    if kind == "guests":
        return guests(src, out)
    if kind == "party":
        return party(src, out)
    if kind == "start":                                    # pack.py RENDER.png OUT start NAME PERCENT [QUALITY [WIDTH]], a * in NAME: every shape
        name, percent, *q = names
        return start(src, out, name, int(percent) / 100, AROUND if "*" in name else {"": (0, 0, 2400, 1080)}, int(q[0]) if q else QUALITY["start"], int(q[1]) if len(q) > 1 else 0)
    total = 0
    for f in sorted(os.listdir(src)):
        n, e = os.path.splitext(f)
        if e != ".png" or (names and n not in names):
            continue
        im = Image.open(os.path.join(src, f))
        to = os.path.join(out, n + ".webp")
        if kind == "signs":
            im = im.convert("RGBA")
            if n == "post":                                # it is stretched to any height
                x0, y0, x1, y1 = im.getbbox()
                im = im.crop((x0 - 1, y0, x1 + 1, y1))
            if n == "panel":
                im = quiet(im)
            im = light(im, BRIGHT.get(n, 1)) if n in BRIGHT else im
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
