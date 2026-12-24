# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Makes the files of the skin out of the renderings of pieces.py: python3 cut.py RENDERINGS ASSETS [QUALITY] [NAME …]
Beams become seamless, signs get their left halves, shadows end before the edge of the picture; writes the measures of all
pieces into ASSETS/pieces.txt. Needs numpy and Pillow."""
import json
import os
import sys
import numpy as np
from PIL import Image

SEAM = 90  # units over which the end of a beam becomes its beginning
QUALITY = {"wall": 74, "dark": 72, "plank": 78, "post-top": 80, "ground": 74, "tip": 80}
TURNED = ("sign", "tip", "brace")


def load(path):
    a = np.asarray(Image.open(path).convert("RGBA")).astype(np.float32) / 255
    a = a.copy()
    a[..., :3] *= a[..., 3:]
    return a


def save(a, path, quality):
    al = np.clip(a[..., 3:], 0, 1)
    rgb = np.where(al > 1e-3, a[..., :3] / np.maximum(al, 1e-3), 0)
    al = np.where(al < 3 / 255, 0, al)
    im = Image.fromarray((np.clip(np.concatenate([rgb, al], -1), 0, 1) * 255 + .5).astype(np.uint8), "RGBA")
    if al.min() > .995:
        im = im.convert("RGB")
    im.save(path, "WEBP", quality=quality, method=6, alpha_quality=88)


def soft_edge(a, n, x=True, y=True):
    """Shadows end at the edge of the picture."""
    h, w = a.shape[:2]
    r = lambda k: np.clip(np.minimum(np.arange(k) + .5, k - np.arange(k) - .5) / n, 0, 1)
    if x:
        a *= r(w)[None, :, None]
    if y:
        a *= r(h)[:, None, None]
    return a


def seamless(a, over):
    """Along x: the last `over` pixels lie over the first."""
    p = a.shape[1] - over
    t = np.linspace(0, 1, over)[None, :, None]
    t = t * t * (3 - 2 * t)
    out = a[:, :p].copy()
    out[:, :over] = a[:, p:] * (1 - t) + a[:, :over] * t
    return out


def cut(name, folder, out, quality):
    q = json.load(open(os.path.join(folder, name + ".json")))
    a, s, room = load(os.path.join(folder, name + ".png")), q["scale"], round(q["room"] * q["scale"])
    w, h, tile = q["w"], q["h"], q["tile"]
    if tile:
        x = tile in "xX"
        if not x:
            a = a.transpose(1, 0, 2)
        a = a[:, room:a.shape[1] - room]
        if tile.islower():
            a = seamless(a, round(SEAM * s))
        if room:
            a = soft_edge(a, max(2, room * .5), False, True)
        length = a.shape[1] / s
        if x:
            w = length
        else:
            a, h = a.transpose(1, 0, 2), length
    elif room:
        a = soft_edge(a, max(2, room * .45))
    base = name.rstrip("-0123456789")
    for turned in (False, True) if base in TURNED else (False,):
        n = name + "-left" if turned else name
        save(a[:, ::-1] if turned else a, os.path.join(out, n + ".webp"), QUALITY.get(name, QUALITY.get(base, quality)))
        e = q["edges"] or (0, 0, 0, 0)
        if turned:
            e = (e[2], e[1], e[0], e[3])
        yield f"{n} {w:g} {h:g} {q['room']} {q.get('high', 0)} {s:g} {' '.join('%g' % v for v in e)} {tile.lower() or '-'}"


def soft(out):
    """What needs no rendering: the light of a lantern (to be added), and a shade that gets darker to all sides."""
    n = 256
    y, x = (np.mgrid[0:n, 0:n] + .5) / n * 2 - 1
    r = np.clip(np.hypot(x, y), 0, 1)
    f = (1 - r) ** 2 * (1 + 2 * r) * .55 + np.exp(-(r / .16) ** 2) * .45 * (r < 1)
    a = np.zeros((n, n, 4), np.float32)
    a[..., 3] = f
    a[..., :3] = np.array((1, .74, .38)) * f[..., None]
    save(a, os.path.join(out, "glow.webp"), 90)
    yield f"glow {n} {n} 0 0 1 0 0 0 0 -"
    a = np.zeros((n, n, 4), np.float32)
    a[..., 3] = f = np.clip(1 - r ** 1.6, 0, 1)
    a[..., :3] = np.array((.05, .025, .01)) * f[..., None]
    save(a, os.path.join(out, "shade.webp"), 90)
    yield f"shade {n} {n} 0 0 1 0 0 0 0 -"


def main():
    folder, out = sys.argv[1:3]
    more = sys.argv[3:]
    quality = int(more.pop(0)) if more and more[0].isdigit() else 82
    os.makedirs(out, exist_ok=True)
    table, path = {}, os.path.join(out, "pieces.txt")
    if os.path.exists(path):
        table = {l.split()[0]: l.rstrip("\n") for l in open(path) if l.strip() and l[0] != "#"}
    for f in sorted(os.listdir(folder)):
        n = f[:-5]
        if f.endswith(".json") and os.path.exists(os.path.join(folder, n + ".png")) and (not more or n in more):
            for line in cut(n, folder, out, quality):
                table[line.split()[0]] = line
    for line in soft(out):
        table[line.split()[0]] = line
    with open(path, "w") as f:
        f.write("# name, width and height in units, room around it, more room above, pixels per unit, edges left top right bottom, seamless along\n")
        f.writelines(table[k] + "\n" for k in sorted(table))
    print(len(table), "pieces,", sum(os.path.getsize(os.path.join(out, x)) for x in os.listdir(out)) // 1024, "KiB")


if __name__ == "__main__":
    main()
