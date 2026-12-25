# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The buildings of `iv.py` at twice the size of the game, for players who use high resolution graphics there: the same
model in the same light, but with soft outlines, all colours, and edges as a brush would set them, light where a piece
begins above and dark where it ends below. large4.py FOLDER NAME-house|frame TIMES [key=value…]; TIMES: of the rendering, 8"""
import sys
import numpy as np
from finish4 import seams
from looks import FOUR
from PIL import Image, ImageDraw
from small4 import ONE, TRIBE

LARGE = dict(seam=.55, light=.45, dark=.22, calm=3, sharp=-.4, vivid=1.25, gain=1.26, deep=.03, brush=.2, fire=.6, timber=.3, gloss=.6, dabs=.45, mute=.45, wobble=1.7)


def shift(a, dy, dx):
    return np.roll(np.roll(a, dy, 0), dx, 1)


def calmed(rgb, ids, solid, rounds):
    """The grain within a piece is smoothed like paint, its borders stay."""
    out = rgb.copy()
    for step in [1, 2, 3][:int(rounds)]:
        total, weight = out.copy(), np.ones(ids.shape[:2])
        for dy, dx in ((step, 0), (-step, 0), (0, step), (0, -step), (step, step), (-step, -step), (step, -step), (-step, step)):
            near = np.abs(shift(ids, dy, dx) - ids).max(2) < 10
            other = shift(out, dy, dx)
            like = np.exp(-(np.abs(other - out).mean(2) / 34) ** 2)
            k = near * shift(solid, dy, dx) * like
            total += other * k[..., None]
            weight += k
        out = total / weight[..., None]
    return out


def strokes(ids, solid, width):
    """Strokes of a brush along the longer side of every piece, -1 to 1; width in points of the rendering."""
    key = (ids @ np.array([65536, 256, 1], np.float32)).astype(np.int64) * solid
    _, piece = np.unique(key, return_inverse=True)
    piece = piece.reshape(key.shape)
    y, x = np.mgrid[:key.shape[0], :key.shape[1]].astype(np.float64)
    count = np.maximum(np.bincount(piece.ravel()), 1)
    mean = lambda v: np.bincount(piece.ravel(), v.ravel()) / count
    x, y = x - mean(x)[piece], y - mean(y)[piece]
    angle = np.arctan2(2 * mean(x * y), mean(x * x) - mean(y * y)) / 2
    along, across = np.cos(angle)[piece], np.sin(angle)[piece]
    a, b = x * along + y * across, y * along - x * across
    b = b / width + np.sin(a / width / 9 + piece) * .7  # no hand draws quite straight
    chance = lambda n: (np.sin(n * 12.9898 + piece * 78.233 + np.floor(a / width / 14 + n * .37) * 3.7) * 43758.5453) % 1
    low = np.floor(b)
    t = b - low
    t = t * t * (3 - 2 * t)
    return (chance(low) * (1 - t) + chance(low + 1) * t) * 2 - 1


def wavering(shape, much, wave):
    """Where every point comes from when lines are drawn by hand: up to `much` points beside its place."""
    h, w = shape
    dice = np.random.default_rng(7)
    y, x = np.mgrid[:h, :w].astype(np.float32) / wave
    y0, x0 = y.astype(int), x.astype(int)
    ty, tx = [(3 - 2 * t) * t * t for t in (y - y0, x - x0)]
    out = []
    for size, own in ((h, 0), (w, 1)):
        n = dice.uniform(-1, 1, (int(h / wave) + 2, int(w / wave) + 2)).astype(np.float32)
        smooth = (n[y0, x0] * (1 - tx) + n[y0, x0 + 1] * tx) * (1 - ty) + (n[y0 + 1, x0] * (1 - tx) + n[y0 + 1, x0 + 1] * tx) * ty
        out.append(np.clip(np.mgrid[:h, :w][own] + (smooth * much).round().astype(int), 0, size - 1))
    return tuple(out)


def matte(rgb, ids, solid, width, much, dabs):
    """No gloss: what is much brighter than the rest of its piece is dimmed, and light goes over into dark in dabs of a
    brush instead of evenly."""
    key = (ids @ np.array([65536, 256, 1], np.float32)).astype(np.int64) * solid
    _, piece = np.unique(key, return_inverse=True)
    piece = piece.reshape(key.shape)
    level = rgb.mean(2)
    usual = (np.bincount(piece.ravel(), level.ravel()) / np.maximum(np.bincount(piece.ravel()), 1))[piece]
    tone = level / np.maximum(usual, 1)
    calm = np.where(tone > 1.1, 1.1 + (tone - 1.1) * (1 - much), tone)
    steps = 5
    dabbed = np.round(calm * steps + strokes(ids, solid, width) * .7) / steps
    calm = calm * (1 - dabs) + dabbed * dabs
    return rgb * (calm / np.maximum(tone, 1e-3))[..., None]


def large(folder, name, times, seam, light, dark, calm, sharp, vivid, gain=1.0, gamma=1.0, color=1.1, black=0.0, warm=(1, 1, 1), scale=2, deep=0.0, brush=0.0, fire=0.0, timber=0.0, gloss=0.0, dabs=0.0, mute=0.0, wobble=0.0, **_):
    a = np.array(Image.open(f"{folder}/{name}-x{times}.png").convert("RGBA")).astype(np.float32)
    ids = np.array(Image.open(f"{folder}/{name}-piece.png").convert("RGB")).astype(np.float32)
    if times > 4:  # a finer rendering has smoother edges; the brush works at four times the game's size
        f = times // 4
        h, w = a.shape[0] // f * f, a.shape[1] // f * f
        a, ids, times = a[:h, :w], ids[f // 2:h:f, f // 2:w:f], 4
        see = a[..., 3:] / 255
        mean = lambda v: v.reshape(h // f, f, w // f, f, -1).mean((1, 3))
        see, rgb = mean(see), mean(a[..., :3] * see)
        a = np.dstack([rgb / np.maximum(see, 1e-6), see * 255]).astype(np.float32)
    if wobble:
        from_ = wavering(ids.shape[:2], wobble * times / scale, 13 * times / scale)
        a, ids = a[from_], ids[from_]
    al = a[..., 3] / 255
    solid = al > .5
    rgb = calmed(a[..., :3], ids, solid, calm)
    k = times // scale
    line = seams(ids, solid)
    if gloss or dabs:
        rgb = matte(rgb, ids, solid, k * 1.6, gloss, dabs)
    # strokes: how far below the upper border of its piece a point lies, and how far above the lower one
    for sign, much in ((1, light), (-1, -dark)):
        stroke = np.zeros(al.shape, np.float32)
        for d in range(1, 2 * k):
            other = np.abs(shift(ids, sign * d, sign * d // 2) - ids).max(2) > 14
            stroke = np.maximum(stroke, other * (1 - (d - 1) / (2 * k)))
        rgb = rgb * (1 + much * stroke * solid)[..., None]
    # wood is known by its colour, a brown with more green in it than tiles have; it is darker and has more grain
    high, low = rgb.max(2), rgb.min(2)
    hue = (rgb[..., 1] - low) / np.maximum(high - low, 1)
    wood = np.clip((hue - .41) / .06, 0, 1) * np.clip((.72 - hue) / .08, 0, 1) * np.clip((high - low) / np.maximum(high, 1) * 4 - 1.8, 0, 1) * (rgb[..., 0] >= high)
    rgb = rgb * (1 + brush * (1 + 6 * timber * wood) * strokes(ids, solid, k * .9))[..., None]
    rgb = rgb * (1 - timber * wood[..., None] * np.array([1.0, .8, .8]))
    wide = np.max([shift(line, dy, dx) for dy in range(-(k // 4), k // 4 + 1) for dx in range(-(k // 4), k // 4 + 1)], 0)
    rgb = rgb * (1 - seam * wide)[..., None]
    h, w = a.shape[0] // k, a.shape[1] // k
    box = lambda v: v.reshape(h, k, w, k, -1).mean((1, 3))
    cover = box(al[..., None])
    rgb = box(rgb * al[..., None]) / np.maximum(cover, 1e-6)
    soft = sum(shift(rgb * cover, dy, dx) for dy in (-1, 0, 1) for dx in (-1, 0, 1)) / np.maximum(sum(shift(cover, dy, dx) for dy in (-1, 0, 1) for dx in (-1, 0, 1)), 1e-6)
    rgb = rgb + (rgb - soft) * sharp  # below zero: soft as with a brush
    v = np.clip(rgb * gain * np.array(warm) / 255, 0, 1)
    v = np.clip((v - black) / (1 - black), 0, 1) ** gamma
    grey = v.mean(2, keepdims=True)
    v = np.clip(grey + (v - grey) * color * vivid, 0, 1)
    cool = np.clip((np.maximum(v[..., 1], v[..., 2]) - v[..., 0]) * 5, 0, 1)[..., None] * mute  # blue and mint as on old paint
    v = v * (1 - cool) + (v.mean(2, keepdims=True) * .55 + v * .45) * np.array([1.0, .93, .78]) * cool
    red = np.clip((v[..., 0] - v[..., 1] - .1) * 2.6, 0, 1) * (v[..., 1] >= v[..., 2] * .9)  # tiles glow orange, not pink
    v[..., 2] *= 1 - fire * red
    v[..., 1] *= 1 + fire * .04 * red
    v = v + deep * np.array([1.0, .8, .5]) * (1 - v) ** 3  # the depths are dark brown, not black
    return (v * 255).round().astype(np.uint8), cover[..., 0]


def fallen(folder, name, h, w, cover, scale=2, times=3):
    im = Image.new("L", (w * times, h * times))
    d = ImageDraw.Draw(im)
    for t in np.load(f"{folder}/{name}-fallen.npy") * times * scale:
        d.polygon([tuple(p) for p in t], fill=255)
    return (np.array(im) > 0).reshape(h, times, w, times).mean((1, 3)) * (1 - cover)


if __name__ == "__main__":
    folder, name, times = sys.argv[1:4]
    building = name.rsplit("-", 1)[0]
    options = dict(TRIBE[building.split("-")[0]], **ONE.get(building, {}))
    options.update(LARGE)
    options.update((k, float(v)) for k, v in (a.split("=") for a in sys.argv[4:]))
    dark = int(options.pop("shadow"))
    rgb, cover = large(folder, name, int(times), **options)
    h, w = cover.shape
    Image.fromarray(np.dstack([rgb, (cover * 255).round().astype(np.uint8)])).save(f"{folder}/{name}-large.png")
    s = fallen(folder, name, h, w, cover)
    Image.fromarray(np.dstack([np.zeros((h, w, 3), np.uint8), (s * dark).round().astype(np.uint8)])).save(f"{folder}/{name}-large-shadow.png")
