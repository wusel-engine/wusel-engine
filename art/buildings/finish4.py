# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""From a large rendering of `kit.py` to the picture of the game: seams between pieces darker, smaller, sharper,
hard edges, fewer colours; and its shadow. finish4.py FOLDER NAME TIMES [key=value…]"""
import os
import sys
import numpy as np
from looks import LOOKS
from PIL import Image, ImageDraw


def seams(ids, solid):
    """How strong the border between two pieces is at each point of the large picture."""
    e = np.zeros(ids.shape[:2])
    for axis in (0, 1):
        d = np.abs(np.diff(ids, axis=axis)).max(2)
        d = np.clip((d - 14) / 40, 0, 1)
        pad = [(0, 0), (0, 0)]
        for k in ((1, 0), (0, 1)):
            pad[axis] = k
            e = np.maximum(e, np.pad(d, pad))
    return e * solid


def small(folder, name, times, seam=.45, sharp=.8, gain=1.0, gamma=1.0, color=1.1, black=0.0, bits=(5, 6, 5), warm=(1, 1, 1), edge=.55):
    a = np.array(Image.open(f"{folder}/{name}-x{times}.png").convert("RGBA")).astype(float)
    pieces = f"{folder}/{name}-piece.png"     # what comes from `glb4.py` is in one piece
    ids = np.array(Image.open(pieces).convert("RGB")).astype(float) if os.path.exists(pieces) else np.zeros(a.shape[:2] + (3,))
    h, w = a.shape[0] // times, a.shape[1] // times
    al = a[..., 3:] / 255
    rgb = a[..., :3] * (1 - seam * seams(ids, al[..., 0] > .5))[..., None]
    box = lambda v: v.reshape(h, times, w, times, -1).mean((1, 3))
    cover = box(al)[..., 0]
    rgb = box(rgb * al) / np.maximum(cover, 1e-6)[..., None]
    solid = cover >= .5
    m = np.pad(solid, 1).astype(float)[..., None]
    pad = np.pad(rgb, ((1, 1), (1, 1), (0, 0)), "edge")
    total, count = np.zeros_like(rgb), np.zeros((h, w, 1))
    for dy in (0, 1, 2):
        for dx in (0, 1, 2):
            total += (pad * m)[dy:dy + h, dx:dx + w]
            count += m[dy:dy + h, dx:dx + w]
    rgb = rgb + (rgb - total / np.maximum(count, 1)) * sharp
    # the rim is a little darker where nothing lies behind it
    rgb *= np.where(count[..., 0] < 9, 1 - (1 - edge) * (9 - count[..., 0]) / 5, 1).clip(edge, 1)[..., None]
    v = np.clip(rgb * gain * np.array(warm) / 255, 0, 1)
    v = np.clip((v - black) / (1 - black), 0, 1) ** gamma
    grey = v.mean(2, keepdims=True)
    v = np.clip(grey + (v - grey) * color, 0, 1)
    top = np.array([2 ** b - 1 for b in bits])
    return (np.round(np.round(v * top) * 255 / top)).astype(np.uint8), solid


def fallen(folder, name, h, w, solid, times=3):
    im = Image.new("L", (w * times, h * times))
    d = ImageDraw.Draw(im)
    for t in np.load(f"{folder}/{name}-fallen.npy") * times:
        d.polygon([tuple(p) for p in t], fill=255)
    cover = (np.array(im) > 0).reshape(h, times, w, times).mean((1, 3))
    return (cover >= .5) & ~solid


if __name__ == "__main__":
    folder, name, times = sys.argv[1:4]
    options = dict(LOOKS[name.split("-")[0]])
    options.update((k, float(v)) for k, v in (a.split("=") for a in sys.argv[4:]))
    dark = int(options.pop("shadow"))
    rgb, solid = small(folder, name, int(times), **options)
    h, w = solid.shape
    Image.fromarray(np.dstack([rgb, np.where(solid, 255, 0).astype(np.uint8)])).save(f"{folder}/{name}.png")
    s = fallen(folder, name, h, w, solid)
    Image.fromarray(np.dstack([np.zeros((h, w, 3), np.uint8), np.where(s, dark, 0).astype(np.uint8)])).save(f"{folder}/{name}-shadow.png")
