# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The icon in every size and place, from three renders of brand.py (with Blender's Python):
icons.py GEAR.png GEAR_SMALL.png LETTER_SMALL.png

The house on its wheel from 64 pixels on, the same with fewer and larger parts for 32 to 48, and for 16 to 24 pixels, where
no house can be told from another, the golden W on the same blue."""
import functools
import io
import os
import struct
import sys
import numpy as np
from PIL import Image, ImageDraw, ImageFilter
from compose import GROUND, cut, shadow

HOME = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
S = 1024


@functools.cache
def ground():
    """The blue of the evening sky, lighter in the middle."""
    n = S
    a, b, c = (np.array(q, float) for q in GROUND["sea"])
    y, x = (np.mgrid[0:n, 0:n] + .5) / n
    t = np.clip(np.hypot(x - .5, y - .42) / .72, 0, 1)[..., None]
    g = np.where(t < .5, a + (b - a) * t * 2, b + (c - b) * (t * 2 - 1))
    g += np.random.default_rng(1).uniform(-.5, .5, (n, n, 1))   # no steps in the gradient
    return Image.fromarray(np.clip(g + .5, 0, 255).astype(np.uint8)).convert("RGBA")


def free(render, fill, dark=.6):
    """What stands on the tile, with its shadow."""
    pic = cut(Image.open(render).convert("RGBA"))
    k = fill * S / max(pic.size)
    pic = pic.resize((round(pic.width * k), round(pic.height * k)), Image.LANCZOS)
    layer = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    layer.alpha_composite(pic, ((S - pic.width) // 2, (S - pic.height) // 2))
    out = shadow(layer, 0, S * .025, S * .02, dark)
    out.alpha_composite(layer)
    return out


def tile(what):
    out = ground().copy()
    out.alpha_composite(what)
    mask = Image.new("L", (S * 2, S * 2), 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, S * 2 - 1, S * 2 - 1), S * 2 * .22, 255)
    out.putalpha(mask.resize((S, S), Image.LANCZOS))
    return out


def scaled(im, n):
    """Smaller, with colours that do not take part where nothing is to be seen."""
    a = np.asarray(im).astype(np.float32)
    a[..., :3] *= a[..., 3:] / 255
    b = np.stack([np.asarray(Image.fromarray(a[..., i]).resize((n, n), Image.LANCZOS)) for i in range(4)], -1)
    al = np.clip(b[..., 3:], 0, 255)
    b[..., :3] = np.where(al > .5, b[..., :3] / np.maximum(al, .5) * 255, 0)
    b[..., 3:] = al
    return Image.fromarray(np.clip(b + .5, 0, 255).astype(np.uint8))


def letter(render, n):
    """The W with straight edges: its picture covers whole pixels."""
    pic = cut(Image.open(render).convert("RGBA"))
    out = ground().resize((n, n), Image.LANCZOS)
    w = n - 2 * max(1, round(n * .08))
    w -= (n - w) % 2
    h = round(w * pic.height / pic.width)
    small = pic.resize((w, h), Image.BOX)
    small = small.filter(ImageFilter.UnsharpMask(.6, 60, 0))
    q = np.asarray(small).astype(np.float32)
    lum = np.clip(q[..., :3] * np.linspace(1.12, .92, h)[:, None, None], 0, 255)
    small = Image.fromarray(np.dstack([lum, np.clip((q[..., 3] - 40) * 1.35, 0, 255)]).astype(np.uint8))
    at = ((n - w) // 2, (n - h) // 2)
    layer = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    layer.alpha_composite(small, at)
    dark = Image.new("RGBA", (n, n), (10, 26, 62, 0))       # a dark edge below it, one pixel
    dark.putalpha(layer.getchannel("A").point(lambda v: int(v * .75)))
    down = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    down.paste(dark, (0, 1))
    out.alpha_composite(down)
    out.alpha_composite(layer)
    mask = Image.new("L", (n * 16, n * 16), 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, n * 16 - 1, n * 16 - 1), n * 16 * .20, 255)
    out.putalpha(mask.resize((n, n), Image.BOX))
    return out


def ico(images):
    """Up to 128 pixels as Windows' own pictures, which every program reads, the largest as PNG."""
    head, body = struct.pack("<HHH", 0, 1, len(images)), b""
    for im in images:
        n = im.width
        if n >= 256:
            f = io.BytesIO()
            im.save(f, "PNG", optimize=True)
            data = f.getvalue()
        else:
            q = np.asarray(im)[::-1]
            line = (n + 31) // 32 * 4
            clear = np.packbits(np.pad(q[..., 3] == 0, ((0, 0), (0, line * 8 - n))), 1).tobytes()
            data = struct.pack("<IiiHHIIiiII", 40, n, 2 * n, 1, 32, 0, n * n * 4 + len(clear), 0, 0, 0, 0) + q[..., [2, 1, 0, 3]].tobytes() + clear
        head += struct.pack("<BBBBHHII", n % 256, n % 256, 0, 0, 1, 32, len(data), 6 + 16 * len(images) + len(body))
        body += data
    return head + body


def main(gear, gear_small, letter_small):
    large, middle = tile(free(gear, .92)), tile(free(gear_small, .95))
    size = lambda n: letter(letter_small, n) if n <= 24 else scaled(middle if n <= 48 else large, n)
    save = lambda im, *to: im.save(os.path.join(HOME, *to), optimize=True)
    save(large, "packaging", "icon.png")
    save(scaled(large, 256), "packaging", "icon-256.png")
    with open(os.path.join(HOME, "packaging", "windows", "icon.ico"), "wb") as f:
        f.write(ico([size(n) for n in (16, 20, 24, 32, 40, 48, 64, 96, 128, 256)]))
    # Android cuts its own shape out of a ground and a picture that lies on it; only the middle 66 of 108 parts are always seen
    front = scaled(free(gear, .56), 432)
    for app in ("android", os.path.join("warpzone", "android")):
        save(front, app, "res", "mipmap-xxxhdpi", "ic_launcher_foreground.png")
        save(scaled(large, 192), app, "res", "mipmap-xxxhdpi", "ic_launcher.png")
    return size, front, ground()


if __name__ == "__main__":
    main(*sys.argv[1:4])
