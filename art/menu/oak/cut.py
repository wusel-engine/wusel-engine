# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Makes the files of the skin out of the renderings of pieces.py: python3 cut.py RENDERINGS ASSETS [QUALITY] [NAME …]
Beams become seamless, signs get their left halves, shadows end before the edge of the picture; writes the measures of all
pieces into ASSETS/pieces.txt. Needs numpy, scipy and Pillow."""
import json
import os
import sys
import numpy as np
from PIL import Image, ImageDraw
from scipy.ndimage import gaussian_filter, gaussian_filter1d, map_coordinates, median_filter
import icons
import letters

SEAM = 90  # units over which the end of a beam becomes its beginning
QUALITY = {"land": 68, "wall": 74, "dark": 72, "plank": 78, "post-top": 80, "ground": 74, "tip": 80}
ICONS = ("join", "load", "replays", "editor", "maps", "minds", "options", "honours", "library", "thanks", "quit", "ranked", "news", "generator")
# large, and nobody looks at them closely: so many of their pixels are kept
COARSE = {"dark": .75, "wall": .7, "frame": .9, "saw": .8, "lantern": .85, "land": .9}
FIGURES = ("sit", "dove", "pot", "toy-ship", "toy-house", "toy-arms", "pile", "logs", "raising")
TURNED = ("sign", "brace")
BACK = "sign-1"  # the only sign that also points to the left
SMALLER = {"sheet": .78}  # used so much smaller than it was made: its timber is thinner
LONG = ("sign", "painted-blue", "painted-green", "painted-red", "old", "new", "chosen", "plank", "plank-chosen")  # as long as needed: any part of the wood may stand beside an end
LIFT = {"sign": .74, "old": .8}  # grey wood that dark names stand on: lighter, most of all in its cracks
READ = {"wall": 0, "sheet": 54}  # texts stand on these; so many units around it are the frame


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


def lift(a, power):
    """Lighter, the dark more than the light."""
    al = np.maximum(a[..., 3:], 1e-3)
    return np.concatenate([np.clip(a[..., :3] / al, 0, 1) ** power * a[..., 3:], a[..., 3:]], -1)


def shadow(a, wall, s):
    """What a wall behind it, so far away, gets: the light comes from the upper left. Close to the piece it is darkest."""
    if not wall:
        return a
    al = a[..., 3]
    dark = np.zeros_like(al)
    for far, much in ((.16, .34), (.52, .42)):
        dx, dy = round(wall * far * .72 * s), round(wall * far * s)
        moved = np.zeros_like(al)
        moved[dy:, dx:] = al[:al.shape[0] - dy, :al.shape[1] - dx]
        dark = np.maximum(dark, gaussian_filter(moved, max(.8, wall * far * .42 * s)) * much)
    out = a.copy()
    out[..., 3] = al + dark * (1 - al)
    # not black: light comes from everywhere
    out[..., :3] += np.array((.055, .035, .02), np.float32) * (dark * (1 - al))[..., None]
    return out


def calm(a, s, rim):
    """The gaps between light planks are only hinted at: lines of a text lie across them."""
    lum = a[..., :3].mean(-1)
    around = median_filter(lum[:, ::4], (round(26 * s) | 1, 1)).repeat(4, 1)[:, :lum.shape[1]]
    part = np.clip((1 - lum / np.maximum(around, 1e-3) - .06) / .08, 0, 1)
    if rim:
        r = round(rim * s)
        inside = np.zeros_like(lum)
        inside[r:-r, r:-r] = 1
        part *= inside
    part = gaussian_filter(part, .8)[..., None] * .66
    wood = median_filter(a[:, ::4, :3], (round(26 * s) | 1, 1, 1)).repeat(4, 1)[:, :lum.shape[1]]
    out = a.copy()
    out[..., :3] += (wood - a[..., :3]) * part
    return out


def straight(a, s, room, edges, left=.25):
    """The upper and the lower edge of a board keep only so much of their waves: wood from anywhere fits its ends."""
    h, w = a.shape[:2]
    solid = a[..., 3] > .5
    x0, x1 = round((room + edges[0]) * s), w - round((room + edges[2]) * s)
    wood = np.arange(x0, x1)
    top, low = solid[:, x0:x1].argmax(0).astype(float), h - 1. - solid[::-1, x0:x1].argmax(0)
    at = np.arange(w)
    new, old = [], []
    for e in (top, low):
        e = gaussian_filter1d(e, 2 * s)
        middle = np.median(e)
        e = np.interp(at, wood, e)
        old.append(e)
        new.append(middle + (e - middle) * left)
    y = np.arange(h, dtype=float)[:, None]
    t = (y - new[0]) / (new[1] - new[0])
    source = np.where(t < 0, y - new[0] + old[0], np.where(t > 1, y - new[1] + old[1], old[0] + t * (old[1] - old[0])))
    where = np.stack([source, np.broadcast_to(at, (h, w))])
    print(f"  waves of {np.ptp(old[0]) / s:.1f} and {np.ptp(old[1]) / s:.1f} units", file=sys.stderr)
    return np.stack([map_coordinates(a[..., i], where, order=3, mode="nearest") for i in range(4)], -1).clip(0, 1).astype(np.float32)


def soft_edge(a, n, x=True, y=True):
    """Shadows end at the edge of the picture."""
    h, w = a.shape[:2]
    r = lambda k: np.clip(np.minimum(np.arange(k) + .5, k - np.arange(k) - .5) / n, 0, 1)
    if x:
        a *= r(w)[None, :, None]
    if y:
        a *= r(h)[:, None, None]
    return a


def fall(a, s, n=26):
    """The shadows of figures on what they stand on: weaker, and they end softly before the edge of the picture."""
    h, w = a.shape[:2]
    al = np.maximum(a[..., 3], 1e-3)
    dark = np.clip(1 - a[..., :3].max(-1) / al / .05, 0, 1)
    r = lambda k: np.clip(np.minimum(np.arange(k) + .5, k - np.arange(k) - .5) / (n * s), 0, 1)
    edge = r(w)[None, :] * r(h)[:, None]
    edge = edge * edge * (3 - 2 * edge) * .72
    return a * (1 - dark + dark * edge)[..., None]


def seamless(a, over):
    """Along x: the last `over` pixels lie over the first."""
    p = a.shape[1] - over
    t = np.linspace(0, 1, over)[None, :, None]
    t = t * t * (3 - 2 * t)
    out = a[:, :p].copy()
    out[:, :over] = a[:, p:] * (1 - t) + a[:, :over] * t
    return out


def smaller(a, size):
    return np.stack([np.asarray(Image.fromarray(a[..., i]).resize(size, Image.LANCZOS)) for i in range(4)], -1).clip(0, 1)


def strip(name, folder, out, quality):
    """The steps of a movement side by side."""
    q = json.load(open(os.path.join(folder, name + "-0.json")))
    room = round(q["room"] * q["scale"])
    one = lambda i: fall(load(os.path.join(folder, f"{name}-{i}.png")), q["scale"])
    all_ = [soft_edge(shadow(one(i), q.get("wall", 0), q["scale"]), max(2, room * .45)) for i in range(q["strip"])]
    s = q["scale"]
    if name in COARSE:
        size = (round(all_[0].shape[1] * COARSE[name]), round(all_[0].shape[0] * COARSE[name]))
        all_ = [smaller(a, size) for a in all_]
        s = size[0] / (q["w"] + 2 * q["room"])
    save(np.concatenate(all_, 1), os.path.join(out, name + ".webp"), quality)
    yield f"{name} {q['w']:g} {q['h']:g} {q['room']} {q.get('high', 0)} {s:g} 0 0 0 0 - {q['strip']}"


def cut(name, folder, out, quality):
    q = json.load(open(os.path.join(folder, name + ".json")))
    s, room = q["scale"], round(q["room"] * q["scale"])
    raw = load(os.path.join(folder, name + ".png"))
    w, h, tile = q["w"], q["h"], q["tile"]
    base = name.rstrip("-0123456789")
    if base in COARSE:
        s *= COARSE[base]
        size = (round(raw.shape[1] * COARSE[base]), round(raw.shape[0] * COARSE[base]))
        raw = smaller(raw, size)
    if base in LIFT:
        raw = lift(raw, LIFT[base])
    if base in LONG:
        raw = straight(raw, s, q["room"], q["edges"])
    for turned in (False, True) if name == BACK or base in TURNED and base != "sign" else (False,):
        a = raw[:, ::-1] if turned else raw
        if tile:
            x = tile in "xX"
            if not x:
                a = a.transpose(1, 0, 2)
            # the light comes from the left: of a turned one from above
            a = shadow(a, q.get("wall", 0), s)[:, room:a.shape[1] - room]
            if tile.islower():
                a = seamless(a, round(SEAM * s))
            if room:
                a = soft_edge(a, max(2, room * .5), False, True)
            length = a.shape[1] / s
            if x:
                w = length
            else:
                a, h = a.transpose(1, 0, 2), length
        else:
            if base in FIGURES:
                a = fall(a, s)
            if base in READ:
                a = calm(a, s, READ[base])
            # also of a turned piece the shadow falls to the right
            a = shadow(a, q.get("wall", 0), s)
            if room:
                a = soft_edge(a.copy(), max(2, room * .45))
        n = name + "-left" if turned else name
        save(a, os.path.join(out, n + ".webp"), QUALITY.get(name, QUALITY.get(base, quality)))
        e = q["edges"] or (0, 0, 0, 0)
        if turned:
            e = (e[2], e[1], e[0], e[3])
        k = SMALLER.get(base, 1)
        yield f"{n} {w * k:g} {h * k:g} {q['room'] * k:g} {q.get('high', 0) * k:g} {s / k:g} {' '.join('%g' % (v * k) for v in e)} {tile.lower() or '-'} 1"


def switch(out, steps=6):
    """A switch from off to on: a brass knob in a groove, which is painted green behind it. Two pixels a unit."""
    part = lambda n: Image.open(os.path.join(out, n + ".webp")).convert("RGBA")
    # the groove, 84 x 44 units and 8 around it, from its corners
    g, (w, h) = part("groove"), (200, 120)
    g = g.resize((g.width * 4 // 3, g.height * 4 // 3), Image.LANCZOS)
    box = Image.new("RGBA", (w, h))
    for x0, x1, a0, a1 in ((0, 48, 0, 48), (48, w - 48, 48, g.width - 48), (w - 48, w, g.width - 48, g.width)):
        for y0, y1, b0, b1 in ((0, 44, 0, 44), (44, h - 44, 44, g.height - 44), (h - 44, h, g.height - 44, g.height)):
            box.paste(g.crop((a0, b0, a1, b1)).resize((x1 - x0, y1 - y0), Image.LANCZOS), (x0, y0))
    left, right, top, low = 28, w - 28, 28, h - 28
    paint = np.asarray(part("painted-green").crop((330, 50, 330 + (right - left), 50 + (low - top))).convert("RGB")).astype(np.float32)
    shade = 1 - .5 * np.exp(-np.arange(low - top) / 5)[:, None, None]
    paint = Image.fromarray((paint * 1.75 * shade).clip(0, 255).astype(np.uint8))
    size = 100
    knob = part("knob-brass").resize((size, size), Image.LANCZOS)
    knob = Image.merge("RGBA", [c.point(lambda v: min(255, int(v * 1.22))) for c in knob.split()[:3]] + [knob.getchannel("A")])
    grey = Image.merge("RGBA", [knob.convert("L").point(lambda v, k=k: int(v * k)) for k in (.86, .8, .72)] + [knob.getchannel("A")])
    # (what is empty around the groove would only make every line higher)
    m, wide = 14, w - 28
    all_ = Image.new("RGBA", (wide * steps, h - 2 * m))
    for n in range(steps):
        t = n / (steps - 1)
        a, x = box.copy(), round(left + 32 + (right - left - 64) * t)
        if x > left + 34:
            a.paste(paint.crop((0, 0, x - left, low - top)), (left, top))
        k = Image.blend(grey, knob, t)
        d = ImageDraw.Draw(big := Image.new("L", (size * 4, size * 4)))
        line = [(-12, 0), (-3, 10), (13, -10)] if t > .5 else None
        c = lambda p: tuple((size / 2 + v) * 4 for v in p)
        for l in [line] if line else [[(-9, -9), (9, 9)], [(9, -9), (-9, 9)]]:
            d.line([c(p) for p in l], 255, 22, "curve")
            for p in l:
                d.ellipse([c(p)[0] - 11, c(p)[1] - 11, c(p)[0] + 11, c(p)[1] + 11], 255)
        k.paste((38, 18, 10, 255), (0, 0), big.resize((size, size), Image.LANCZOS))
        a.alpha_composite(k, (x - size // 2, h // 2 - size // 2))
        all_.paste(a.crop((m, m, w - m, h - m)), (n * wide, 0))
    all_.save(os.path.join(out, "switch.webp"), "WEBP", quality=88, method=6, alpha_quality=88)
    yield f"switch {wide // 2} {h // 2 - m} 0 0 2 0 0 0 0 - {steps}"


def soft(out):
    """What needs no rendering: the light of a lantern (to be added), the name and the small signs."""
    n = 256
    y, x = (np.mgrid[0:n, 0:n] + .5) / n * 2 - 1
    r = np.clip(np.hypot(x, y), 0, 1)
    f = (1 - r) ** 2 * (1 + 2 * r) * .55 + np.exp(-(r / .16) ** 2) * .45 * (r < 1)
    a = np.zeros((n, n, 4), np.float32)
    a[..., 3] = f
    a[..., :3] = np.array((1, .74, .38)) * f[..., None]
    save(a, os.path.join(out, "glow.webp"), 90)
    yield f"glow {n} {n} 0 0 1 0 0 0 0 - 1"
    save(letters.name(700, 112, 2), os.path.join(out, "name.webp"), 88)
    yield "name 700 112 0 0 2 0 0 0 0 - 1"
    # the signs of the signpost, white: they take the colour of what is burnt into wood
    for name in ICONS:
        im = icons.draw(name, 512).astype(np.float32) / 255
        a = np.ones((64, 64, 4), np.float32)
        a[..., 3] = im.reshape(64, 8, 64, 8).mean((1, 3))
        a[..., :3] *= a[..., 3:]
        save(a, os.path.join(out, f"icon-{name}.webp"), 90)
        yield f"icon-{name} 32 32 0 0 2 0 0 0 0 - 1"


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
        if f.endswith(".json") and os.path.exists(os.path.join(folder, n + ".png")) and (not more or any(n == m or m.endswith("*") and n.startswith(m[:-1]) for m in more)):
            q = json.load(open(os.path.join(folder, f)))
            if q.get("strip"):
                n = n.rstrip("0123456789").rstrip("-")
                if not f.endswith("-0.json") or not os.path.exists(os.path.join(folder, f"{n}-{q['strip'] - 1}.png")):
                    continue
            for line in (strip if q.get("strip") else cut)(n, folder, out, quality):
                table[line.split()[0]] = line
    for line in [*soft(out), *switch(out)]:
        table[line.split()[0]] = line
    with open(path, "w") as f:
        f.write("# name, width and height in units, room around it, more room above, pixels per unit, edges left top right bottom, seamless along, steps of a movement\n")
        f.writelines(table[k] + "\n" for k in sorted(table))
    names = sorted(x[:-5] for x in os.listdir(out) if x.endswith(".webp"))
    with open(os.path.join(out, "..", "src", "files.rs"), "w") as f:
        f.write("// SPDX-License-Identifier: GPL-3.0-or-later\n//! All pictures. Written by `art/menu/oak/cut.py`.\n\npub const FILES: [(&str, &[u8]); %d] = [\n" % len(names))
        f.writelines(f'    ("{n}", include_bytes!("../assets/{n}.webp")),\n' for n in names)
        f.write("];\n")
    print(len(table), "pieces,", sum(os.path.getsize(os.path.join(out, x)) for x in os.listdir(out)) // 1024, "KiB")


if __name__ == "__main__":
    main()
