# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""From a large rendering to the small picture of The Settlers III: smaller, sharper, 15-bit
colours, hard edges; and its shadow.
finish.py RENDER.png SHADOW.npy OUT TIMES [sharp gain gamma color hue]; hue: that of the stone of the Egyptians, in degrees"""
import sys
import numpy as np
from PIL import Image
from pixels import Canvas


def golden(rgb, hue, pull=.7):
    """Stone of one hue in light and in shade, as the houses of III's Egyptians have it; red, blue, green and grey stay."""
    top, low = rgb.max(2), rgb.min(2)
    d = np.maximum(top - low, 1e-6)
    h = 60 * (rgb[..., 1] - rgb[..., 2]) / d
    warm = (rgb[..., 0] >= top) * np.clip((h - 14) / 7, 0, 1) * np.clip((48 - h) / 7, 0, 1) * np.clip((d / np.maximum(top, 1) - .35) / .2, 0, 1)
    green = low + d * (h + (hue - h) * pull * warm) / 60
    return np.dstack([rgb[..., 0], np.where(warm > 0, green, rgb[..., 1]), rgb[..., 2]])


def small(path, times, sharp=1.0, gain=1.0, gamma=1.12, color=1.12, hue=0.0):
    a = np.array(Image.open(path).convert("RGBA")).astype(float)
    h, w = a.shape[0] // times, a.shape[1] // times
    al = a[..., 3:] / 255
    a = a[: h * times, : w * times]
    al = al[: h * times, : w * times]
    box = lambda v: v.reshape(h, times, w, times, -1).mean((1, 3))
    cover = box(al)[..., 0]
    rgb = box(a[..., :3] * al) / np.maximum(cover, 1e-6)[..., None]
    solid = cover >= .5
    # sharpen inside the building only
    pad = np.pad(rgb, ((1, 1), (1, 1), (0, 0)), "edge")
    m = np.pad(solid, 1).astype(float)[..., None]
    total, count = np.zeros_like(rgb), np.zeros_like(cover)[..., None]
    for dy in (0, 1, 2):
        for dx in (0, 1, 2):
            total += (pad * m)[dy:dy + h, dx:dx + w]
            count += m[dy:dy + h, dx:dx + w]
    blur = total / np.maximum(count, 1)
    rgb = rgb + (rgb - blur) * sharp
    rgb = 255 * (np.clip(rgb * gain / 255, 0, 1) ** gamma)
    grey = rgb.mean(2, keepdims=True)
    rgb = np.clip(grey + (rgb - grey) * color, 0, 255)
    if hue:
        rgb = golden(rgb, hue)
    # red tiles have hardly any blue, wood keeps a little
    red, green, blue = rgb[..., 0], rgb[..., 1], rgb[..., 2]
    less = np.clip(blue / np.maximum(red, 1) * 2.2 - .3, .25, 1)
    tile = np.clip((.52 - green / np.maximum(red, 1)) * 8, 0, 1)
    rgb[..., 2] = blue * (1 - tile * (1 - less))
    five = np.clip(np.round(rgb / 255 * 31), 0, 31)
    return (five * 255 / 31).astype(np.uint8), solid


def fallen(path, w, h, solid, times=3):
    deep = np.zeros((h * times, w * times))
    tris = np.load(path).astype(float) * times
    big = np.ptp(tris, axis=1).max(1) > 2.6
    # triangles smaller than a cell: their corners and middle are enough
    for p in (*tris[~big].swapaxes(0, 1), tris[~big].mean(1), *((tris[~big] + np.roll(tris[~big], 1, 1)) / 2).swapaxes(0, 1)):
        x, y = p[:, 0].astype(int), p[:, 1].astype(int)
        ok = (x >= 0) & (y >= 0) & (x < w * times) & (y < h * times)
        deep[y[ok], x[ok]] = 1
    for tri in tris[big]:
        Canvas.fill(tri, np.ones(3), deep, None, 0, -1)
    cover = (deep > 0).reshape(h, times, w, times).mean((1, 3))
    return (cover >= .5) & ~solid


if __name__ == "__main__":
    src, sh, out, times = sys.argv[1:5]
    rgb, solid = small(src, int(times), *[float(v) for v in sys.argv[5:]])
    h, w = solid.shape
    Image.fromarray(np.dstack([rgb, np.where(solid, 255, 0).astype(np.uint8)])).save(out + ".png")
    s = fallen(sh, w, h, solid)
    Image.fromarray(np.dstack([np.zeros((h, w, 3), np.uint8), np.where(s, 136, 0).astype(np.uint8)])).save(out + "-shadow.png")
