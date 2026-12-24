# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""From the renders to the files of the skin: pack.py RENDERS OUT signs|rooms|start|lamps|painting|flames|party|guests|walker|puff [names …]
Boards get the shadow they throw on what is behind them; everything becomes WebP. Prints what it all weighs."""
import json
import os
import sys

import numpy as np
from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageStat

# boards that hang or stand before something; planks and the like lie flat on it
LIFTED = {"big": 1.0, "big-red": 1.0, "big-gold": 1.0, "big-gold-red": 1.0, "small": .8, "small-red": .8, "small-dark": .8, "panel": 1.2, "sheet": .7, "slip": .7, "slip-gold": .7, "slip-red": .7,
          "card": .8, "card-gold": .8, "card-red": .8, "bubble": .8, "frame": .8, "seal": .6, "knob": .6}
QUALITY = {"rooms": 80, "start": 84}
# what stands on the village is a little brighter than it was rendered: it is to be read before the houses
BRIGHT = {"big": 1.13, "big-red": 1.15, "big-gold": 1.13, "big-gold-red": 1.15, "small": 1.13, "small-red": 1.15}

# what is chosen is honey-brown wood: quieter than the red of where somebody is
CHOSEN = {"slip-gold": (.86, .83, 1.0), "card-gold": (.86, .82, 1.0), "plank-gold": (.89, .81, .80)}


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


def flames(strip, to, n=8):
    """What glows of the fire, and its shine on the stones: light alone, for the evening. strip: its n pictures."""
    im = Image.open(strip).convert("RGBA")
    w, h = im.width // n, im.height
    out = Image.new("RGB", (w * n, h))
    for i in range(n):
        r, g, b, a = im.crop((i * w, 0, i * w + w, h)).split()
        warm = ImageChops.subtract(r, b).point(lambda v: max(0, min(255, (v - 60) * 4)))
        warm = ImageChops.multiply(ImageChops.multiply(warm, r.point(lambda v: max(0, min(255, (v - 150) * 4)))), a)
        hearth = Image.new("L", (w, h), 0)                 # not the tops of the poles
        ImageDraw.Draw(hearth).ellipse((w * .28, h * .5, w * .62, h * .97), fill=255)
        warm = ImageChops.multiply(warm, hearth.filter(ImageFilter.GaussianBlur(3)))
        c = Image.composite(Image.merge("RGB", (r, g, b)), Image.new("RGB", (w, h)), warm)
        shine = ImageChops.multiply(c.filter(ImageFilter.GaussianBlur(h / 11)), Image.new("RGB", (w, h), (255, 190, 110)))
        edge = Image.new("L", (w, h), 0)
        ImageDraw.Draw(edge).rectangle((10, 10, w - 10, h - 10), fill=255)
        shine = Image.composite(shine, Image.new("RGB", (w, h)), edge.filter(ImageFilter.GaussianBlur(5)))
        out.paste(ImageChops.add(c.point(lambda v: round(v * .8)), shine), (i * w, 0))
    out.save(to, quality=85, method=6)


def shine(im, scale, day, day_scale, x, y):
    """The light of the fire at x, y on the land round it, which `day` shows."""
    land = Image.open(day).convert("RGB")
    land = land.resize((round(land.width * scale / day_scale), round(land.height * scale / day_scale)), Image.LANCZOS)
    near = Image.new("L", land.size, 0)
    for k in range(40):                                    # weaker with the distance
        r = (1 - k / 40) * 330 * scale
        ImageDraw.Draw(near).ellipse((x * scale - r, y * scale - r * .62, x * scale + r, y * scale + r * .62), fill=round(250 * (k / 39) ** 1.7))
    land = ImageChops.multiply(land, Image.new("RGB", land.size, (255, 176, 96)))
    land = Image.composite(land, Image.new("RGB", land.size), near.filter(ImageFilter.GaussianBlur(6 * scale)))
    return ImageChops.add(im, land.crop((0, 0, *im.size)))


# Where the light comes from in the evening, in pixels of the room: x, y, how far it reaches to the sides and up and down, how
# bright, how white (or its colour), and how large the flame is that is seen, if there is one that does not burn at day.
LIGHTS = {
    "": [(350, 880, 850, 520, .8, .05, 0), (1300, 960, 1200, 400, .45, 0, 0)],
    "hall": [(428, 600, 900, 760, .9, 0, 0), (1500, 900, 900, 500, .5, 0, 0), (330, 900, 600, 400, .4, .2, 0)],
    "store": [(558, 178, 820, 860, .9, .1, 15), (900, 980, 1300, 420, .6, 0, 0)],
    "armoury": [(428, 365, 900, 820, .95, 0, 0), (1100, 960, 1100, 420, .6, .05, 0), (300, 900, 560, 420, .45, .1, 0)],
    "treasury": [(438, 565, 900, 800, .95, 0, 0), (1400, 960, 1000, 460, .6, 0, 0)],
    "gate": [(398, 445, 900, 780, .95, 0, 0), (1400, 960, 1000, 460, .5, 0, 0)],
    "lab": [(185, 900, 620, 560, .9, (90, 255, 130), 0), (185, 1020, 460, 260, .8, 0, 0), (1150, 960, 1200, 480, .65, .05, 0)],
    "toolmaker": [(330, 860, 760, 700, .95, 0, 0), (1250, 960, 1000, 460, .55, 0, 0)],
    "inn": [(700, 190, 760, 760, .8, .1, 15), (1560, 190, 760, 760, .8, .1, 15), (1050, 960, 1300, 460, .7, 0, 0), (270, 860, 420, 420, .45, 0, 0)],
}


# how dark a room is in the evening: `dusk` in rooms.rs
DUSK = (0x4A, 0x50, 0x88)


def lit(im, lights, wide=1200):
    """What the lamps of a room light up, added to its darkened picture in the evening: the picture itself, warmer, round each
    of them."""
    im = im.convert("RGB").resize((wide, round(wide * im.height / im.width)), Image.LANCZOS)
    k, out = wide / 2400, Image.new("RGB", im.size)
    for x, y, rx, ry, power, white, flame in lights:
        near = Image.new("L", (im.width // 4, im.height // 4), 0)
        d = ImageDraw.Draw(near)
        for i in range(60):                                # weaker with the distance
            q = (1 - i / 60) * k / 4
            d.ellipse((x * k / 4 - rx * q, y * k / 4 - ry * q, x * k / 4 + rx * q, y * k / 4 + ry * q), fill=round(255 * power * (i / 59) ** 1.5))
        near = near.filter(ImageFilter.GaussianBlur(3)).resize(im.size, Image.BICUBIC)
        warm = white if isinstance(white, tuple) else tuple(round(a + (b - a) * white) for a, b in zip((255, 168, 88), (255, 236, 210)))
        out = ImageChops.add(out, Image.composite(ImageChops.multiply(im, Image.new("RGB", im.size, warm)), Image.new("RGB", im.size), near))
        if flame:                                          # what burns there, and its halo
            for size, soft, color in ((flame * 5, flame * 2, (70, 38, 12)), (flame, flame * .4, (255, 214, 130))):
                spot = Image.new("RGB", im.size)
                ImageDraw.Draw(spot).ellipse(((x - size) * k, (y - size) * k, (x + size) * k, (y + size) * k), fill=color)
                out = ImageChops.add(out, spot.filter(ImageFilter.GaussianBlur(soft * k)))
    # the card adds light, not the numbers of a file: what gives the same together with the dark room
    dark, more = np.asarray(im) / 255 * np.array(DUSK) / 255, np.asarray(out) / 255
    more = (np.clip(dark + more, 0, 1) ** 2.2 - dark ** 2.2) ** (1 / 2.2)
    return Image.fromarray((more * 255).round().astype("uint8"))


def blurred(x, s):
    """Three boxes after each other are nearly a bell."""
    n = max(1, round(s * .95))
    for _ in range(3):
        for ax in (0, 1):
            c = np.cumsum(np.concatenate([np.repeat(np.take(x, [0], ax), n + 1, ax), x, np.repeat(np.take(x, [-1], ax), n, ax)], ax), ax, dtype=np.float64)
            x = ((np.take(c, range(2 * n + 1, c.shape[ax]), ax) - np.take(c, range(0, c.shape[ax] - 2 * n - 1), ax)) / (2 * n + 1)).astype(np.float32)
    return x


def calm(im, scale, k=.66):
    """Grass without most of its blades: what stands on it is to be seen, and the boards are to be read."""
    a = np.asarray(im, np.float32)
    r, g, b = a[..., 0], a[..., 1], a[..., 2]
    m = np.clip((g - 1.12 * r) / 14, 0, 1) * np.clip((g - 1.35 * b) / 14, 0, 1) * np.clip((g - 62) / 30, 0, 1)
    m = Image.fromarray((m * 255).astype(np.uint8)).filter(ImageFilter.MedianFilter(5)).filter(ImageFilter.GaussianBlur(1.2))
    m = np.asarray(m, np.float32)[..., None] / 255
    soft = blurred(a * m, 7.6 * scale) / np.maximum(blurred(m, 7.6 * scale), .02)
    return Image.fromarray(np.clip(a * (1 - m * k) + soft * m * k, 0, 255).astype(np.uint8))


def start(src, out, name, scale, crops, quality, wide=0, gain=0, fire=None):
    """One render with land around the page: a picture for each shape of window. crops: name -> x, y, w, h in pixels of it at
    100 percent."""
    im = Image.open(src).convert("RGB")
    im = im.point([min(255, round(v * gain)) for v in range(256)] * 3) if gain else im
    im = shine(im, scale, *fire) if fire else im
    im = im if gain else calm(im, scale)
    for n, box in crops.items():
        c = im.crop([round(q * scale) for q in (box[0], box[1], box[0] + box[2], box[1] + box[3])])
        if wide:                                           # no larger than that
            c = c.resize((wide, round(wide * c.height / c.width)), Image.LANCZOS)
        to = os.path.join(out, name.replace("*", n))
        c.save(to + ".webp", quality=quality, method=6)
        print(f"{os.path.basename(to):20} {c.width}x{c.height} {os.path.getsize(to + '.webp') / 1024:7.0f} kB")
        if gain:                                           # light that comes when it is there
            continue
        c.resize((48, round(48 * c.height / c.width)), Image.LANCZOS).save(to + ".tiny.webp", quality=70, method=6)


# the land around the 1920 x 1080 of the page: scene.py desktop … more=320,0,320,120
AROUND = {"tall": (320, 0, 1920, 1200), "wide": (0, 0, 2560, 1080)}


def painting(src, to, percent, x0, y0, x1, y1, w=560):
    """A piece of the village as somebody painted it who stood before it: brush strokes, warm colours, canvas."""
    from numpy.lib.stride_tricks import sliding_window_view
    k, h = percent / 100, round(w * (y1 - y0) / (x1 - x0))
    im = Image.open(src).convert("RGB").crop([round(v * k) for v in (x0 + 320, y0, x1 + 320, y1)]).resize((w, h), Image.LANCZOS)
    a, r = np.asarray(im, np.float32) / 255, 4
    p = np.pad(a, ((r, r), (r, r), (0, 0)), "edge")
    s = sliding_window_view(p, (r + 1, r + 1), axis=(0, 1))      # every point takes the calmest of the four squares around it
    mean, var = s.mean((-1, -2)), s.var((-1, -2)).sum(-1)
    ways = [(0, 0), (0, r), (r, 0), (r, r)]
    best = np.argmin([var[y:y + h, x:x + w] for y, x in ways], 0)
    a = np.choose(best[..., None], [mean[y:y + h, x:x + w] for y, x in ways])
    a = a ** .86 * (1.06, 1.0, .86)
    y, x = np.mgrid[:h, :w]
    a *= (1 + .035 * np.sin(x * 2.1) * np.sin(y * 2.1))[..., None]      # the threads of the canvas
    a *= (1.04 - .30 * (np.abs(x / w - .5) ** 3 + np.abs(y / h - .5) ** 3) * 4)[..., None]
    Image.fromarray((np.clip(a, 0, 1) * 255).astype(np.uint8)).save(to, quality=82, method=6)
    print(f"painting {w}x{h} {os.path.getsize(to) // 1000} kB")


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
    if kind == "painting":                                 # for the easel: pack.py DAY.png OUT painting PERCENT X0 Y0 X1 Y1
        return painting(src, os.path.join(out, "painting.webp"), *map(int, names))
    if kind == "flames":                                   # pack.py ASSETS/fire.webp ASSETS flames
        return flames(src, os.path.join(out, "flames.webp"))
    if kind == "lamps":                                    # for scene.py … lamps: pack.py RENDER.png OUT lamps NAME PERCENT [DAY.png PERCENT X Y, where a fire burns]
        name, percent, *fire = names
        fire = (fire[0], int(fire[1]) / 100, int(fire[2]), int(fire[3])) if fire else None
        return start(src, out, name, int(percent) / 100, AROUND if "*" in name else {"": (0, 0, 2400, 1080)}, 82, gain=1.2, fire=fire)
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
            if n in CHOSEN:
                im = Image.merge("RGBA", (*(c.point(lambda v, k=k: round(v * k)) for c, k in zip(im.split(), CHOSEN[n])), im.getchannel("A")))
            if n in LIFTED:
                im = shadow(im, LIFTED[n])
            im.save(to, quality=88, alpha_quality=90, method=6)
        else:
            im.convert("RGB").save(to, quality=QUALITY[kind], method=6)
            # a few pixels, shown until the file is read
            tiny = im.convert("RGB").resize((48, max(1, round(48 * im.height / im.width))), Image.LANCZOS)
            tiny.save(os.path.join(out, n + ".tiny.webp"), quality=70, method=6)
            lit(im, LIGHTS.get(n, LIGHTS[""])).save(os.path.join(out, n + "-lamps.webp"), quality=80, method=6)
            total += os.path.getsize(os.path.join(out, n + "-lamps.webp"))
        total += os.path.getsize(to)
        print(f"{n:20} {im.width}x{im.height} {os.path.getsize(to) / 1024:7.0f} kB")
    print(f"together {total / 1048576:.2f} MB")


main()
