# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The name of the engine, cut into a beam and gilded: from the distance to the edge of each letter comes a slope, from the slope
its light. The last letter still waits for its gold."""
import os
import cv2
import numpy as np
from PIL import Image, ImageDraw, ImageFont

FONT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..", "crates", "wusel-skin-storybook", "assets", "Vollkorn-Black.ttf")
LIGHT = np.array([-.52, -.62, .59]) / np.linalg.norm([-.52, -.62, .59])  # from the upper left, towards us
S = 3  # drawn this many times larger


def shift(a, dx, dy):
    return cv2.warpAffine(a, np.float32([[1, 0, dx], [0, 1, dy]]), (a.shape[1], a.shape[0]))


def over(dst, rgb, a):
    a = a[..., None]
    dst[..., :3] = dst[..., :3] * (1 - a) + rgb * a
    dst[..., 3:] = dst[..., 3:] * (1 - a) + a


def cut(m, size, gold, px):
    """m: coverage of the letters; px: pixels of m in a unit; gold: where there is gold already (0 to 1), else light wood."""
    h, w = m.shape
    out = np.zeros((h, w, 4), np.float32)
    ins = cv2.distanceTransform((m > .5).astype(np.uint8), cv2.DIST_L2, 5)
    z = cv2.GaussianBlur(np.minimum(ins, size * .050), (0, 0), px * .42)
    n = np.dstack([cv2.Sobel(z, cv2.CV_32F, 1, 0, ksize=3) / 8 * 1.25, cv2.Sobel(z, cv2.CV_32F, 0, 1, ksize=3) / 8 * 1.25, np.ones_like(z)])
    n /= np.linalg.norm(n, axis=2, keepdims=True)
    lit = np.clip((n * LIGHT).sum(2), 0, 1)
    spec = np.clip((2 * (n * LIGHT).sum(2)[..., None] * n - LIGHT)[..., 2], 0, 1) ** 14
    # gold leaf: from a deep brown over orange to pale yellow
    stops = [0, .30, .52, .72, 1.0]
    cols = np.array([(140, 76, 16), (222, 142, 40), (255, 208, 92), (255, 236, 156), (255, 252, 226)], np.float32) / 255
    c = np.dstack([np.interp(np.clip(lit * 1.18 - .06, 0, 1), stops, cols[:, i]) for i in range(3)]) + spec[..., None] * .3 * np.array([1, .95, .75])
    g = cv2.GaussianBlur(np.random.RandomState(3).rand(h // 6 + 1, w // 6 + 1).astype(np.float32), (0, 0), 1.2)
    c = c * (1 + (cv2.resize(g, (w, h)) - .5) * .5)[..., None]
    bare = np.array((206, 176, 138), np.float32) / 255 * (.50 + .66 * lit)[..., None]
    c = np.clip(bare * (1 - gold[..., None]) + c * gold[..., None], 0, 1)
    # the lower right rim of the cut catches light, a dark line holds the letter to the wood
    fat = lambda k: cv2.dilate(m, np.ones((3, 3), np.uint8), iterations=max(1, int(px * k)))
    over(out, np.array([1, .90, .70]), cv2.GaussianBlur(np.clip(shift(fat(1), px * .7, px * .8) - m, 0, 1), (0, 0), px * .35) * .34)
    over(out, np.array([.07, .035, .015]), np.clip(cv2.GaussianBlur(fat(.8), (0, 0), px * .45), 0, 1) * .85)
    over(out, c, np.clip((m - .1) / .8, 0, 1))
    # shadow of the upper left wall inside the cut
    over(out, np.array([.10, .05, .02]), np.clip(m - shift(cv2.GaussianBlur(m, (0, 0), px * .5), px, px * 1.2), 0, 1) * m * .62)
    return out


def name(w, h, scale, text="Wusel Engine", size=100):
    """w by h units; the colours are weighted by their cover."""
    px = scale * S
    f = ImageFont.truetype(FONT, round(size * px))
    long = f.getlength(text)
    im = Image.new("L", (round(w * px), round(h * px)), 0)
    x = (im.width - long) / 2
    ImageDraw.Draw(im).text((x, h * .755 * px), text, 255, f, anchor="ls")
    m = np.asarray(im, np.float32) / 255
    # the painter comes from the lower left
    last = x + f.getlength(text[:-1])
    yy, xx = np.mgrid[0:im.height, 0:im.width]
    way = (xx - last) / (long / len(text)) - (yy / im.height - .5) * .9
    rough = cv2.resize(np.random.RandomState(5).rand(12, 90).astype(np.float32), (im.width, im.height), interpolation=cv2.INTER_CUBIC)
    a = cut(m, size * px, np.clip((.36 + rough * .24 - way) / .06, 0, 1).astype(np.float32), px)
    return cv2.resize(a, (round(w * scale), round(h * scale)), interpolation=cv2.INTER_AREA)
