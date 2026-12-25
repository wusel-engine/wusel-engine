# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The renders of ways.py and the banner as the files of the setup in the menu's village:
(Blender's) python3 ways_pack.py RENDERS SITE.png PLACE.png
RENDERS has install.png … walk.png; SITE and PLACE are `brand.py site` and `brand.py place` at 2:1: the name, and the same land
before there was one."""
import os
import sys
import numpy as np
from PIL import Image, ImageEnhance, ImageFilter

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from compose import shine  # noqa: E402
from finish import sky  # noqa: E402

CRATES = os.path.join(HERE, "..", "..", "crates")
OUT = os.path.join(CRATES, "wusel-skin-village", "assets")
total = 0


def save(img, name, quality):
    global total
    to = os.path.join(OUT, f"setup-{name}.webp")
    img.save(to, "WEBP", quality=quality, alpha_quality=90, method=6)
    total += os.path.getsize(to)
    print(f"{name}: {img.size[0]} x {img.size[1]}, {os.path.getsize(to) // 1024} KB")


renders, site, place = sys.argv[1:4]


def scene(render):
    """In the evening light of the banner, with less sky and less meadow."""
    pic = sky(Image.open(render), .27)
    pic = shine(pic, soft=pic.height / 90).convert("RGB").resize((1920, 960), Image.LANCZOS)
    return pic.crop((0, 90, 1920, 890))


site, place = scene(site), scene(place)
save(site, "site", 80)
save(place, "place", 76)
# the land goes on below the scene, dim and with nothing to look at
ground = site.crop((0, 680, 1920, 800)).resize((96, 54), Image.LANCZOS).filter(ImageFilter.GaussianBlur(9)).resize((480, 270), Image.BICUBIC)
save(ImageEnhance.Brightness(ground).enhance(.5), "ground", 60)



def rounded(img):
    """The land under the wider scenes goes a little beyond the render: its lower edge as an arc."""
    w, h = img.size
    a = np.asarray(img).copy()
    x, y = np.meshgrid(np.arange(w), np.arange(h))
    edge = h - 1 - 26 * ((x - w / 2) / (w / 2)) ** 2 - 26 * np.abs((x - w / 2) / (w / 2)) ** 6
    a[..., 3] = (a[..., 3] * np.clip(edge - y, 0, 1)).astype(np.uint8)
    return Image.fromarray(a)


W, H = 480, 280
for name in ("install", "portable", "start", "update", "remove"):
    img = Image.open(os.path.join(renders, name + ".png")).convert("RGBA")
    if np.asarray(img)[-1, :, 3].any():
        img = rounded(img)
    img = img.crop(img.getchannel("A").getbbox())
    k = min(W / img.width, H / img.height)
    img = img.resize((round(img.width * k), round(img.height * k)), Image.LANCZOS)
    card = Image.new("RGBA", (W, H))
    card.paste(img, ((W - img.width) // 2, H - img.height))
    save(card, name, 84)
save(Image.open(os.path.join(renders, "walk.png")).convert("RGBA"), "walk", 86)

# the games: the medals of the stone look, in colours and below in stone
medals = Image.open(os.path.join(CRATES, "wusel-skin-stone", "assets", "roman-medals.webp")).convert("RGBA")
spots = {}
for line in open(os.path.join(CRATES, "wusel-skin-stone", "assets", "medals.txt")):
    if line.startswith("medals "):
        _, name, x, y, *_ = line.split()
        spots[name[len("medal."):]] = int(x), int(y)
S = 144
strip = Image.new("RGBA", (5 * S, 2 * S))
for n, who in enumerate(("legion", "roman3", "egyptian", "roman", "smith")):
    for row, name in enumerate((who, who + ".bare")):
        x, y = spots[name]
        strip.paste(medals.crop((x, y, x + 262, y + 262)).resize((S, S), Image.LANCZOS), (n * S, row * S))
save(strip, "games", 84)
print(total // 1024, "KB in all")
