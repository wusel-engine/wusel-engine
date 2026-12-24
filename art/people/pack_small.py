# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Puts finished small things into the crate `wusel-drawings`: pack_small.py FOLDER_WITH_THE_NPZ_FILES [CRATE]

Each becomes one sheet with a palette, a row for each direction and a column for each frame. What a pixel belongs to stands
in its alpha: 255 the thing, anything else the shadow. Pictures for panels get a black rim; those for The Settlers III lie on
slate, and their second frame is the pressed button."""
import json
import math
import os
import sys
import numpy as np
from PIL import Image

HOME = os.path.dirname(os.path.abspath(__file__))
CRATE = os.path.join(HOME, "..", "..", "crates", "wusel-drawings")
WARES = dict(sling="Sling", lance="FireLance", net="Net", standard="Standard", pot="FirePot", grapes="Grapes", shots="StoneBalls", bolts="Bolts", gems="Gems", medic="MedicBag",
             bundle="ArrowBundle", charge="PowderCharge")
FOUR = ("gems", "medic", "bundle", "charge")
SPELLS = dict(bloodlust="Bloodlust", fear="Fear", wrath="WrathOfThor", punish="PunishBowmen", ranks="RaiseRank", mines="RestockMines", gates="FortifyDoors", unseen="Invisibility", peace="Pacify",
              lightning="Lightning", riches="MoreResources", pioneers="Pioneers", forestfire="BurnWood", forest="Forest", noarrows="NoArrows", callhelp="CallHelp",
              fishmeat="FishToMeat", stoneiron="StoneToIron", goldstone="GoldToStone", irongold="IronToGold", drain="Drain", thaw="Thaw", todesert="MakeDesert", tomeadow="MakeMeadow")
SHADOW = {3: 136, 4: 128}


def near(solid, corners=False):
    """What touches it."""
    p = np.pad(solid, 1)
    out = p[:-2, 1:-1] | p[2:, 1:-1] | p[1:-1, :-2] | p[1:-1, 2:]
    if corners:
        out |= p[:-2, :-2] | p[:-2, 2:] | p[2:, :-2] | p[2:, 2:]
    return out & ~solid


def slate(w, h, seed):
    """Blue stone with slanting grain, lit from the upper left."""
    r = np.random.RandomState(seed)
    y, x = np.mgrid[0:h, 0:w].astype(float)
    grain = np.zeros((h, w))
    for size, much in ((7.0, .8), (3.2, 1.0), (1.5, .55)):
        # long in the direction of the grain, short across it
        along, across = (x - y * .8) / (size * 2.6), (x * .8 + y) / size
        i, j = np.floor(along).astype(int), np.floor(across).astype(int)
        a, b = along - i, across - j
        a, b = a * a * (3 - 2 * a), b * b * (3 - 2 * b)
        t = r.rand(256, 256)
        v = lambda p, q: t[p % 256, q % 256]
        grain += much * ((v(i, j) * (1 - a) + v(i + 1, j) * a) * (1 - b) + (v(i, j + 1) * (1 - a) + v(i + 1, j + 1) * a) * b - .5)
    light = np.clip(.47 + grain * .62 + (r.rand(h, w) - .5) * .30, 0, 1)[..., None]
    return np.array([25, 42, 63]) * (1 - light) + np.array([116, 140, 172]) * light + (r.rand(h, w, 3) - .5) * 10


def around(solid, reach):
    """How far every point outside is from the thing (up to `reach`), and how much it lies at its upper left (1) or lower
    right (-1)."""
    h, w = solid.shape
    far, side = np.full((h, w), 99.0), np.zeros((h, w))
    p = np.pad(solid, reach)
    for dy in range(-reach, reach + 1):
        for dx in range(-reach, reach + 1):
            d = math.hypot(dx, dy)
            if 0 < d <= reach + .3:
                hit = p[reach + dy:reach + dy + h, reach + dx:reach + dx + w]
                far = np.where(hit, np.minimum(far, d), far)
                side += hit * (dx + dy) / d / d ** 2
    side = side / np.maximum(np.abs(side), .9)
    return np.where(solid, 0, far), np.where(solid, 0, side)


# The frames of the larger buttons, from the outside inwards: above, at the left, and below and at the right.
BEVEL = {
    (60, 40): ([(98, 138, 148), (138, 176, 182), (160, 194, 206), (106, 142, 152), (74, 98, 110)], [(68, 104, 108), (110, 142, 148), (122, 146, 152), (94, 120, 126), (66, 92, 100)], [(0, 2, 2), (6, 14, 16), (12, 24, 26), (28, 44, 48), (48, 66, 76)]),
    (48, 32): ([(98, 142, 148), (156, 190, 196), (134, 172, 180), (82, 108, 116)], [(78, 112, 112), (122, 148, 156), (106, 134, 138), (72, 96, 102)], [(0, 2, 2), (6, 14, 16), (16, 32, 32), (38, 54, 60)]),
    (36, 24): ([(118, 138, 158), (184, 210, 224), (90, 120, 126)], [(98, 112, 126), (138, 160, 170), (68, 100, 110)], [(0, 2, 2), (2, 12, 16), (32, 54, 56)]),
    (36, 36): ([(170, 200, 218), (92, 114, 132)], [(138, 162, 174), (112, 134, 148)], [(4, 10, 16), (32, 42, 50)]),
    (48, 48): ([(164, 202, 212), (108, 142, 148), (74, 98, 114)], [(130, 160, 168), (130, 156, 164), (88, 114, 122)], [(8, 20, 24), (24, 36, 38), (46, 66, 70)]),
    (60, 60): ([(166, 204, 220), (122, 160, 168), (90, 118, 130), (66, 90, 106)], [(130, 156, 164), (138, 158, 164), (110, 138, 142), (82, 108, 114)], [(8, 18, 24), (18, 32, 34), (36, 54, 56), (58, 76, 86)]),
}


def patches(r, h, w, high, wide):
    """Soft noise from 0 to 1 whose spots are `wide` and `high`."""
    t = r.rand(h // high + 3, w // wide + 3)
    y, x = np.mgrid[0:h, 0:w] / np.array([high, wide], float)[:, None, None]
    i, j = y.astype(int), x.astype(int)
    a, b = y - i, x - j
    return (t[i, j] * (1 - a) + t[i + 1, j] * a) * (1 - b) + (t[i, j + 1] * (1 - a) + t[i + 1, j + 1] * a) * b


def frame(out, solid, r, pressed):
    """The rough stone frame of the larger buttons: bright above and at the left, nearly black below and at the right;
    pushed in it is the other way round. What is shown may reach over its inner lines."""
    h, w = solid.shape
    if pressed:
        out, solid = out[::-1, ::-1], solid[::-1, ::-1]
    top, left, low = (np.array(q, float) for q in BEVEL[w, h])
    y, x = np.mgrid[0:h, 0:w].astype(float)
    # no edge is quite straight
    wave = lambda a, b: (patches(r, h, w, a, b) - .5) * 1.1
    along, down = wave(2, 7), wave(7, 2)

    def line(table, d, soft):
        """Colours at the distance d from the edge, and how much of them covers the stone."""
        n = len(table) - 1
        k = np.clip(d, 0, n)
        i = np.minimum(k.astype(int), n - 1)
        t = (k - i)[..., None]
        return table[i] * (1 - t) + table[i + 1] * t, np.clip((n + soft - d) / soft, 0, 1)

    a, b = y + along * (y > .5), x + down * (x > .5)
    (upper, ka), (side, kb) = line(top, a, 1.4), line(left, b, 1.4)
    t = np.clip((b - a) * .8 + .5, 0, 1)[..., None]
    lit = upper * t + side * (1 - t)
    # weathered: green where it is dark, white where it shines
    rough = patches(r, h, w, 2, 5) * .6 + r.rand(h, w) * .4
    lit = lit * (.84 + .62 * rough)[..., None] * (1 + (rough[..., None] - .5) * np.array([.24, -.04, .02]))
    k = np.maximum(ka, kb)
    k = np.where((k < 1) & solid, 0, k)[..., None]
    out = out * (1 - k) + lit * k
    a, b = h - 1 - y + along * (h - 1 - y > .5), w - 1 - x + down * (w - 1 - x > .5)
    deep, k = line(low, np.minimum(a, b), 1.8)
    moss = patches(r, h, w, 1, 4) * (np.minimum(a, b) > .8)
    deep = deep * (.6 + .7 * rough)[..., None] + np.array([6, 26, 18]) * (moss ** 2)[..., None]
    k = np.where((k < 1) & solid, 0, k)[..., None]
    out = np.clip(out * (1 - k) + deep * k, 0, 255).astype(np.uint8)
    return out[::-1, ::-1] if pressed else out


# Sparks: their middle, their arms and the tips of these.
SPARKS = dict(star=((255, 226, 60), (84, 208, 244), (44, 118, 206)), sun=((255, 255, 236), (255, 226, 96), (246, 150, 24)),
              red2=((255, 226, 210), (255, 70, 82), (176, 20, 40)), green2=((250, 255, 200), (150, 240, 96), (70, 160, 50)))


def arrows(rgb, solid, spots):
    """The golden hands that show what becomes what: light above, dark below, with a brown edge."""
    rgb, solid = rgb.copy(), solid.copy()
    h, w = solid.shape
    y, x = np.mgrid[0:h, 0:w].astype(float)
    for what, cx, cy, r in spots:
        if what != "arrow":
            continue
        cx, cy = round(cx), round(cy) + (0 if r > 3.4 else .5)
        u, v = (x - cx) / r, (y - cy) / r
        inside = lambda u, v: ((u > -1.02) & (u < .02) & (np.abs(v) < .46)) | ((u >= -.02) & (np.abs(v) < 1.12 * (1.02 - u)) & (np.abs(v) < 1.06))
        m = inside(u, v)
        step = 1 / r
        below = m & ~(inside(u, v + step) & inside(u + step, v))
        above = m & ~inside(u, v - step)
        c = np.where((v < -.5 * step)[..., None], (255, 238, 150), (246, 176, 74))
        c = np.where((v > .5 * step)[..., None], (238, 146, 6), c)
        c = np.where(above[..., None], (255, 226, 140), c)
        c = np.where(below[..., None], (150, 88, 4), c)
        rgb[m], solid[m] = c[m], True
    return rgb, solid


def sparks(rgba, spots):
    """Stars with four points."""
    h, w = rgba.shape[:2]
    for what, cx, cy, r in spots:
        if what == "arrow":
            continue
        middle, arm, tip = SPARKS[what]
        n = int(np.clip(round(r), 1, 4))
        x, y = round(cx), round(cy)
        for i in range(n, -1, -1):
            for dx, dy in ((i, 0), (-i, 0), (0, i), (0, -i)):
                if 1 <= x + dx < w - 1 and 1 <= y + dy < h - 1:
                    rgba[y + dy, x + dx] = (*(middle if i == 0 or n > 3 and i == 1 else tip if i == n and n > 1 else arm), 255)
        if n > 2:
            for dx in (1, -1):
                for dy in (1, -1):
                    if 1 <= x + dx < w - 1 and 1 <= y + dy < h - 1:
                        rgba[y + dy, x + dx] = (*tip, 255)
    return rgba


def button(thing, solid, seed, pressed, rim=False):
    """The thing let into slate, in a frame that stands out, or is pushed in. `rim`: outlined in black, as ammunition is."""
    h, w = solid.shape
    out = slate(w, h, seed)
    r = np.random.RandomState(seed + 500)
    far, side = around(solid, 3 if min(w, h) >= 22 else 2)
    if rim:
        out = np.where(near(solid, True)[..., None], 6, out)
    else:
        # the hollow it lies in: its upper left edge is dark, the lower right one catches the light
        deep = np.clip(1.5 - far * .42, 0, 1) * np.clip(.42 + side * .55, 0, 1)
        out *= (1 - .86 * deep)[..., None]
        lip = np.where((far > 1.2) & (far < 3), np.clip(-side - .25, 0, 1), 0)[..., None] * .5
        out = out * (1 - lip) + np.array([158, 176, 192]) * lip
        if min(w, h) >= 24 and w > h:  # a wide, shallow hollow
            far, side = around(solid, 6)
            wide = np.clip(1.15 - far * .17, 0, 1) * np.clip(.55 + side * .45, 0, 1)
            out *= (1 - .34 * wide)[..., None]
            ring = np.exp(-((far - 5.2) / .9) ** 2) * np.clip(-side * 1.4, 0, 1) * (far < 7)
            out += (ring * .34 * patches(r, h, w, 3, 3))[..., None] * np.array([170, 184, 206])
    out = np.where(solid[..., None], thing, out)
    if pressed:
        out = out * .66
    if (w, h) in BEVEL:
        return frame(out, solid, r, pressed)
    edge = lambda k: [np.s_[k, k:w - k], np.s_[k:h - k, k], np.s_[h - 1 - k, k:w - k], np.s_[k:h - k, w - 1 - k]]
    lit, dark = np.array([164, 188, 198.]), np.array([12, 32, 38.])
    if pressed:
        lit, dark = dark, np.array([140, 164, 176.])
    wide = 2 if min(w, h) >= 22 else 1
    for k in range(wide):
        a, b, c, d = edge(k)
        fade = (.85, .6)[k] if wide == 2 else .7
        for q in (a, b):
            n = out[q].shape[0]
            out[q] = out[q] * (1 - fade) + lit * (fade * (.86 + .34 * r.rand(n, 1)))
        for q in (c, d):
            n = out[q].shape[0]
            out[q] = out[q] * (.12 + .2 * k) + dark * ((.88 - .2 * k) * (.6 + .6 * r.rand(n, 1)))
    return np.clip(out, 0, 255).astype(np.uint8)


def embossed(rgb, solid):
    """A sign of IV's panels: a dark edge at the upper left, a cream one at the lower right."""
    far, side = around(solid, 2)
    edge = (far > 0) & (far < 2.3)
    t = np.clip(.5 - side * .75, 0, 1)[..., None]
    c = np.where(t < .5, np.array([14, 6, 2]) * (1 - 2 * t) + np.array([78, 76, 56]) * 2 * t, np.array([78, 76, 56]) * (2 - 2 * t) + np.array([224, 218, 174]) * (2 * t - 1))
    c = np.where((far > 1.5)[..., None], c * .8 + np.array([92, 96, 70]) * .2, c)
    out = np.zeros((*solid.shape, 4), np.uint8)
    out[edge] = np.concatenate([c[edge], np.full((edge.sum(), 1), 255)], 1)
    out[solid] = np.concatenate([rgb[solid], np.full((solid.sum(), 1), 255)], 1)
    return out


def corners(rgba):
    """Golden angles around the button that is under the mouse."""
    out = rgba.copy()
    h, w = out.shape[:2]
    gold = [(255, 226, 120), (222, 164, 44), (120, 74, 10)]
    long = 9
    for sx in (1, -1):
        for sy in (1, -1):
            for k, c in enumerate(gold if sy > 0 else gold[::-1]):
                for i in range(long + 3):
                    # along the edge above or below, then along the side; the last pixel is dark
                    end = i >= long + 1
                    for x, y, t in ((i, k, long + 1), (k, i, long)):
                        if i < t + 1:
                            q = (h - 1 - y if sy < 0 else y, w - 1 - x if sx < 0 else x)
                            out[q] = (*((60, 34, 4) if end or i == t else c), 255)
    return out


def crisp(rgb, solid, much=.35):
    """Small pictures want a little more contrast between neighbours."""
    a = rgb.astype(float)
    s = np.pad(solid, 1)
    p = np.pad(a, ((1, 1), (1, 1), (0, 0)))
    total, n = np.zeros_like(a), np.zeros(solid.shape)
    for q in (np.s_[:-2, 1:-1], np.s_[2:, 1:-1], np.s_[1:-1, :-2], np.s_[1:-1, 2:]):
        total += p[q] * s[q][..., None]
        n += s[q]
    mean = total / np.maximum(n, 1)[..., None]
    return np.clip(a + (a - mean) * much * (n > 0)[..., None], 0, 255).astype(np.uint8)


def palette(pixels, n):
    c, k = np.unique(pixels, axis=0, return_counts=True)
    if len(c) <= n:
        return c
    q = Image.fromarray(np.repeat(c, np.minimum(k, 40), 0)[None]).quantize(n, method=Image.Quantize.MEDIANCUT, kmeans=2)
    return np.unique(np.array(q.getpalette()[:3 * n], np.uint8).reshape(-1, 3), axis=0)


def nearest(pixels, table):
    c, back = np.unique(pixels, axis=0, return_inverse=True)
    d = (((c[:, None].astype(float) - table[None]) * (.55, .8, .45)) ** 2).sum(2)
    return d.argmin(1)[back.reshape(-1)]


def save(path, rgb, solid, dark, shadow, point, cut=True):
    """[rows, frames, h, w]; returns the size of the file, the rows and frames, and where the point is."""
    table = palette(rgb[solid], 254)
    i = np.zeros(solid.shape, np.uint8)
    i[dark] = 1
    i[solid] = 2 + nearest(rgb[solid], table)
    x0 = y0 = 0
    if cut:
        used = (i > 0).any((0, 1))
        y, x = np.where(used.any(1))[0], np.where(used.any(0))[0]
        x0, y0 = x[0], y[0]
        i = i[:, :, y[0]:y[-1] + 1, x[0]:x[-1] + 1]
    d, n, h, w = i.shape
    im = Image.fromarray(i.transpose(0, 2, 1, 3).reshape(d * h, n * w))
    im.putpalette(np.concatenate([[(0, 0, 0)] * 2, table]).astype(np.uint8).tobytes())
    im.save(path, optimize=True, transparency=bytes([0, shadow]))
    return os.path.getsize(path), (d, n), (int(point[0] - x0), int(point[1] - y0))


def main(src):
    os.makedirs(f"{CRATE}/small", exist_ok=True)
    rows, total = [], 0

    def put(name, what, body, dark, game, point, cut=True):
        nonlocal total
        solid = body[..., 3] > 0
        size, (d, n), at = save(f"{CRATE}/small/{name}.png", body[..., :3], solid, dark & ~solid, SHADOW[game], point, cut)
        total += size
        rows.append(f"    (Small::{what}, Sheet::new(include_bytes!(\"../small/{name}.png\"), [{d}, {n}], [{at[0]}, {at[1]}])),\n")

    def load(name):
        f = f"{src}/{name}.npz"
        if not os.path.exists(f):
            return None
        z = np.load(f)
        return {k: z[k] for k in z.files}

    for n, (key, ware) in enumerate(WARES.items()):
        game = 4 if key in FOUR else 3
        for part, what in (("pile", f"Pile(Ware::{ware})"), ("back", f"Carried(Ware::{ware})")):
            z = load(f"{key}-{part}")
            if z:
                # the carrier has a shadow of his own
                put(f"{key}-{part}", what, z["body"], z["shadow"] if part == "pile" else np.zeros_like(z["shadow"]), game, z["point"])
        for px in (0, 18, 24, 30, 36, 48, 60):
            z = load(f"{key}-icon{px or ''}")
            if not z:
                continue
            body = z["body"][0, 0]
            solid, rgb = body[..., 3] > 0, crisp(body[..., :3], body[..., 3] > 0)
            if px:
                both = np.array([[button(rgb, solid, 40 + n, on, px > 30) for on in (False, True)]])
                full = np.concatenate([both, np.full((*both.shape[:-1], 1), 255, np.uint8)], -1)
            else:
                full = embossed(rgb, solid)[None, None]
            put(f"{key}-icon{px or ''}", f"Icon(Ware::{ware}, {px or 32})", full, np.zeros(full.shape[:-1], bool), game, (0, 0), cut=False)
    z = load("sign")
    if z:
        put("gem-sign", "GemSign", z["body"], z["shadow"], 4, z["point"])
    for n, (key, spell) in enumerate(SPELLS.items()):
        for px in (24, 32, 40, 34):
            z = load(f"sign-{key}-{px}")
            if not z:
                continue
            body = z["body"][0, 0]
            spots = json.loads(str(z["spots"])) if "spots" in z else []
            rgb, solid = arrows(crisp(body[..., :3], body[..., 3] > 0), body[..., 3] > 0, spots)
            dark = np.zeros((1, 1, *solid.shape), bool)
            if px == 34:
                # at rest it throws a shadow, under the mouse it shines
                one = sparks(np.concatenate([rgb, solid[..., None] * 255], -1).astype(np.uint8), spots)
                lit = one.copy()
                lit[..., :3] = np.clip(one[..., :3] * 1.14 + 10, 0, 255)
                full, dark = np.array([[one, corners(lit)]]), np.zeros((1, 2, *solid.shape), bool)
                dark[0, 0, 2:, 2:] = solid[:-2, :-2]
            else:
                one = button(rgb, solid, 70 + n, False)
                full = sparks(np.concatenate([one, np.full((*one.shape[:-1], 1), 255, np.uint8)], -1), spots)[None, None]
            put(f"spell-{key}{px}", f"Spell(Spell::{spell}, {px})", full, dark, 4 if px == 34 else 3, (0, 0), cut=False)
    effects = [(f"fx-{k}", f"Effect(Spell::{v})") for k, v in SPELLS.items()] + [(f"fx-sign-{k}", f"Mark(Spell::{SPELLS[k]})") for k in ("bloodlust", "fear", "unseen")] + [("fx-blow", "Blow"), ("fx-net", "Net"), ("fx-caught", "Caught"), ("fx-boulder", "Boulder")]
    for name, what in effects:
        z = load(name)
        if z:
            put(name, what, z["body"], z["shadow"], 4 if name == "fx-boulder" else 3, z["point"])
    with open(f"{CRATE}/src/small_table.rs", "w") as f:
        f.write("// SPDX-License-Identifier: GPL-3.0-or-later\n\n//! Written by `art/people/pack_small.py`.\n\nuse crate::sheet::Sheet;\nuse crate::small::{Small, Spell, Ware};\n\n"
                f"#[rustfmt::skip]\npub static ALL: [(Small, Sheet); {len(rows)}] = [\n{''.join(rows)}];\n")
    print(len(rows), "sheets,", total // 1024, "KB")


if __name__ == "__main__":
    if len(sys.argv) > 2:  # to try it out somewhere else
        CRATE = sys.argv[2]
    main(sys.argv[1])
