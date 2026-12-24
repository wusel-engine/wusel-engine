# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""What grows and lies on the land of Widelands and is not in The Settlers II, in its manner: fields of blackroot and cassava, berry
bushes, cocoa trees, the ponds that a clay digger leaves, dikes.

    python3 land2.py OUT [NAME...]

Everything is painted plant by plant, pixel by pixel, light from the upper left. A plant stands on its foot: how high a pixel lies
above it says where its shadow falls. Point 0, 0 of a picture is the place on the map."""
import json
import math
import os
import sys
from PIL import Image
from pixels import dice, pick, soft

BLACK, SOOT = (0, 0, 0), (35, 39, 35)
MOSS = [BLACK, (0, 63, 23), (7, 87, 23), (15, 111, 19), (39, 135, 27), (75, 159, 43), (115, 183, 63), (155, 207, 87)]
GRASS = [(0, 63, 23), (15, 111, 19), (39, 135, 27), (75, 159, 43), (115, 183, 63), (155, 207, 87), (203, 235, 115)]
SEA = [BLACK, (7, 47, 35), (15, 59, 27), (23, 95, 27), (43, 143, 63), (67, 195, 115), (115, 183, 63)]
SILVER = [BLACK, (7, 47, 35), (15, 59, 27), (79, 87, 79), (107, 111, 107), (159, 163, 159), (211, 215, 211)]
OLIVE = [(19, 51, 0), (47, 91, 7), (71, 83, 47), (103, 103, 0), (115, 159, 31), (139, 179, 43), (195, 159, 67)]
TEAL = [BLACK, (7, 47, 35), (15, 59, 27), (23, 95, 27), (43, 143, 63), (43, 143, 63), (115, 183, 63)]
EARTH = [(55, 39, 11), (67, 47, 15), (79, 59, 23), (91, 67, 31), (119, 91, 51)]
WOOD = [(55, 7, 0), (91, 27, 19), (111, 47, 31), (135, 71, 51), (159, 99, 71), (183, 131, 99)]
CLAY = [(55, 7, 0), (91, 27, 19), (111, 47, 31), (135, 71, 51), (159, 99, 71), (187, 99, 19), (183, 131, 99), (207, 163, 127)]
ROOT = [BLACK, (35, 39, 35), (51, 51, 59), (71, 75, 83), (95, 67, 119)]
STRAW = [(147, 87, 31), (183, 139, 55), (207, 175, 75), (231, 215, 99)]
RED, BLUE, DARK = [(135, 0, 0), (195, 35, 35), (255, 179, 179)], [(0, 47, 123), (0, 91, 163), (31, 183, 215)], [(0, 0, 0), (51, 51, 59), (147, 155, 163)]
ORANGE, PINK, YELLOW = [(187, 99, 19), (219, 127, 43), (243, 235, 111)], [(147, 27, 27), (223, 99, 99), (255, 179, 179)], [(183, 139, 55), (243, 235, 111), (255, 255, 127)]


class Land:
    def __init__(self):
        self.px, self.under = {}, set()

    def put(self, x, y, rgb, foot=None):
        """A pixel; `foot`: the line on which its plant stands."""
        x, y = round(x), round(y)
        self.px[x, y] = rgb
        if foot is not None and foot >= y:
            h = foot - y
            for d in (0, 1):
                self.under.add((round(x + .55 * h) + d, round(foot - .18 * h)))

    def ground(self, w, h, thick, ramp=EARTH, seed=0):
        """Earth between the plants, thinner towards the edge of the field."""
        for y in range(-h, h + 1):
            for x in range(-w, w + 1):
                e = 1 - abs(x) / w - abs(y) / h
                if e > 0 and dice(x, y, seed) < thick * min(1, .3 + e * 1.4):
                    self.put(x, y, pick(ramp, soft(x, y, 5, 2, seed) * 3 + dice(x, y, 7) * 2))

    def save(self, path):
        xs, ys = [x for x, _ in self.px], [y for _, y in self.px]
        x0, y0, w, h = min(xs), min(ys), max(xs) - min(xs) + 1, max(ys) - min(ys) + 1
        im = Image.new("RGBA", (w, h))
        for (x, y), rgb in self.px.items():
            im.putpixel((x - x0, y - y0), (*rgb, 255))
        im.save(path + ".png")
        about = dict(plant=[-x0, -y0])
        dark = [p for p in self.under if p not in self.px] or [(0, 0)]
        xs, ys = [x for x, _ in dark], [y for _, y in dark]
        a0, b0 = min(xs), min(ys)
        im = Image.new("RGBA", (max(xs) - a0 + 1, max(ys) - b0 + 1))
        for x, y in dark:
            im.putpixel((x - a0, y - b0), (0, 0, 0, 64))
        im.save(path + "-shadow.png")
        about["shadow"] = [-a0, -b0]
        with open(path + ".json", "w") as f:
            json.dump(about, f)


def places(w, h, dx, dy, seed):
    """Where plants stand in a field: rows, but not to the ruler; from the back to the front."""
    spots = []
    for j in range(-h // dy - 1, h // dy + 2):
        for i in range(-w // dx - 1, w // dx + 2):
            x = (i + (j % 2) / 2) * dx + (dice(i, j, seed) - .5) * dx * .5
            y = j * dy + (dice(i, j, seed + 1) - .5) * dy * .6
            if abs(x) / w + abs(y) / h < .94:
                spots.append((x, y))
    return sorted(spots, key=lambda s: s[1])


def blade(land, x, y, long, lean, bow, ramp, light, seed=0, foot=None):
    """A long leaf from `x`, `y`: goes up, leans over and hangs."""
    for i in range(max(2, round(long * 1.6))):
        t = i / (long * 1.6)
        land.put(x + lean * long * t ** 1.4, y - long * (t * 1.25 - bow * t ** 3), pick(ramp, light + t * 2.6 + (dice(i, seed) - .5) * 1.6), y if foot is None else foot)


# ---- fields
def blackroot(stage):
    """Long leaves over black roots that push out of the earth."""
    land = Land()
    w, h = 34, 11
    land.ground(w, h, (.62, .55, .45, .4, .8)[stage], seed=3)
    long = (3, 5.5, 8.5, 11, 0)[stage]
    for n, (x, y) in enumerate(places(w, h, (7, 8, 9, 9, 9)[stage], (3, 3, 4, 4, 4)[stage], 5)):
        if stage == 4:                               # holes, what was torn off
            for i in range(-2, 3):
                land.put(x + i, y, BLACK if abs(i) < 2 else EARTH[4]), land.put(x + i, y + 1, EARTH[int(1 + dice(i, n) * 2)])
            if dice(n, 3) > .35:
                for i in range(5):
                    land.put(x + 2 + i, y + 1 - (i in (1, 2, 3)) + (dice(n, i) > .8), pick(OLIVE, 2.4 + dice(n, i, 2) * 3.4))
            if dice(n, 5) > .8:
                land.put(x - 3, y, ROOT[3]), land.put(x - 2, y - 1, ROOT[2]), land.put(x - 3, y + 1, ROOT[1])
            continue
        blades = (2, 4, 6, 8)[stage]
        order = sorted(range(blades), key=lambda k: -abs(k - (blades - 1) / 2))
        for k in order:
            q = (k - (blades - 1) / 2) / max(1, blades / 2)
            blade(land, x + q, y, long * (1 - .22 * abs(q)) * (.85 + dice(n, k) * .3), q * .85, .35 + abs(q) * .45, GRASS, 1.9 - q * 1.4 - (stage == 3) * .3, n * 9 + k)
        if stage > 1:                                # the root
            for i in range(-1, 2 + (stage > 2)):
                for j in range(2 + (stage > 2)):
                    land.put(x + i, y - j + 1, ROOT[max(0, min(4, int(2.4 - i * 1.2 + j * .8 + dice(n, i, j) * .9)))], y + 1)
        elif stage:
            land.put(x, y, ROOT[1]), land.put(x + 1, y, ROOT[0])
    return land


def cassava(stage):
    """Shrubs with thin red stems, on each a star of narrow leaves."""
    land = Land()
    w, h = 34, 11
    land.ground(w, h, (.6, .5, .4, .34, .74)[stage], [(91, 67, 31), (103, 67, 55), (119, 91, 51), (135, 71, 51), (159, 99, 71)], seed=6)
    for n, (x, y) in enumerate(places(w, h, (7, 8, 10, 11, 9)[stage], (3, 3, 4, 5, 4)[stage], 8)):
        x, y = round(x), round(y)
        if stage == 4:                               # stubs and leaves on the ground
            for j in range(3 + (dice(n) > .6)):
                land.put(x, y - j, WOOD[4 if j else 2], y), land.put(x + 1, y - j, WOOD[1], y)
            land.put(x, y - 3, (207, 163, 127), y)
            if dice(n, 4) > .4:
                for i, j in ((3, 0), (4, -1), (5, 0), (4, 1), (6, 1)):
                    land.put(x + i, y + j, pick(OLIVE, 2 + dice(n, i) * 3))
            continue
        high = (2, 5, 9, 13)[stage]
        stems = ((0, 0),) if stage < 2 else ((-3, .74), (3, .8), (0, 1)) if stage == 3 else ((-2, .8), (1, 1))
        for lean, part in stems:
            top = high if stage < 2 else round(high * part)
            for j in range(top):
                land.put(x + lean * j / top, y - j, WOOD[3 if j % 3 else 1], y)
            cx, cy, r = x + lean, y - top, (2, 3, 4, 5)[stage]
            for k in range(7 if stage else 4):       # the leaves of a star
                a = math.pi * (k / (6 if stage else 3)) * 1.3 - math.pi * .15
                for i in range(r + 1):
                    u, v = cx + math.cos(a) * i * 1.15, cy - math.sin(a) * i * .75 + (i / r) ** 2 * r * .34
                    land.put(u, v, pick(TEAL, 3.4 + math.cos(a) * -1.5 + math.sin(a) * .7 + i * .22 + (dice(n, k, i) - .5) * 1.2), y)
            if stage:
                land.put(cx, cy, TEAL[6], y)
    return land


# ---- bushes with berries
KINDS = dict(blueberry=(MOSS, BLUE, "dome", 11, 14), currantblack=(MOSS, DARK, "upright", 9, 15), currantred=(GRASS, RED, "upright", 9, 15),
             hackberry=(OLIVE, ORANGE, "thorns", 11, 15), juniper=(SEA, BLUE, "cone", 6.5, 22), raspberry=(GRASS, PINK, "canes", 10, 16),
             seabuckthorn=(SILVER, ORANGE, "upright", 9, 16), stinktree=(OLIVE, RED, "tree", 9, 22), strawberry=(GRASS, RED, "low", 11, 7))


TUFTS = dict(                                        # across, height, half width, half height; parts of the bush, from the back to the front
    dome=((-.05, .66, .55, .36), (-.52, .5, .46, .36), (.5, .44, .5, .36), (-.2, .3, .5, .32), (.36, .22, .46, .26)),
    upright=((.05, .82, .5, .24), (-.5, .7, .46, .26), (.52, .64, .46, .26), (-.12, .54, .56, .26), (.3, .36, .5, .22), (-.4, .34, .42, .2)),
    tree=((.05, .84, .56, .24), (-.5, .62, .48, .28), (.54, .56, .46, .28), (.02, .48, .6, .3), (-.24, .26, .44, .2), (.36, .24, .4, .2)),
    low=((-.1, .7, .46, .42), (-.6, .42, .4, .42), (.56, .44, .44, .42), (-.12, .26, .4, .36), (.3, .2, .34, .3)))


def leafy(land, x, y, w, h, ramp, seed, shape="dome", gap=0.0):
    """Leaves in tufts, each light at its upper left and dark below; the whole bush sinks into black at the lower right."""
    def leaf(a, b, tone):
        land.put(a, b, pick(ramp, (tone + (dice(a, b, seed + 2) - .5) * 1.7) * len(ramp) / 7.2), y)
    if shape == "cone":                              # storeys of twigs, each wider than the one above it
        for j in range(round(h) + 1):
            t = min(1, j / h)
            wide = w * ((1 - t) ** .85 * (.72 + .34 * ((-j) % 4) / 3) + .06)
            for i in range(-round(wide), round(wide) + 1):
                if abs(i) <= wide - dice(x + i, j, seed) * 1.2:
                    leaf(x + i, y - j - (abs(i) > wide * .6), 2.6 - i / w * 3.4 - ((-j) % 4 == 0) * 1.5 + t * .9)
        return
    for n, (cx, cz, rx, rz) in enumerate(TUFTS[shape]):
        cx, cz, rx, rz = x + cx * w, cz * h, max(1.2, rx * w * (.9 + dice(n, seed) * .25)), max(1.1, rz * h * (.9 + dice(n, seed, 1) * .25))
        for j in range(-round(rz) - 1, round(rz) + 2):
            for i in range(-round(rx) - 1, round(rx) + 2):
                a, b = round(cx) + i, round(y - cz) - j
                d = math.hypot(i / rx, j / rz)
                if b > y or d > 1.12 - dice(a, b, seed + 3) * .42 or dice(a, b, seed + 5) < gap:
                    continue
                leaf(a, b, 2.35 - i / rx * 1.3 + j / rz * 1.6 - (a - x) / w * 2.0 + ((y - b) / h - .5) * 1.5 - (d > .75 and (j < 0 or i > rx * .5)) * 1.3)


def berries(land, x, y, w, h, colour, seed, many, low=.1, hang=False):
    """Berries that keep apart from each other, each with its light and its dark side."""
    spots = []
    for n in range(many * 6):
        a, b = round(x + (dice(n, seed) - .5) * 1.8 * w), round(y - h * (low + dice(n, seed, 1) * (.95 - low)))
        if len(spots) >= many or (a, b) not in land.px or (a + 1, b) not in land.px or any(abs(a - c) < 3 and abs(b - d) < (5 if hang else 3) for c, d in spots):
            continue
        spots.append((a, b))
        shade = a > x + w * .35
        land.put(a, b, colour[1 if shade else 2 if dice(n, seed, 2) > .5 else 1], y), land.put(a + 1, b, colour[0], y)
        land.put(a, b + 1, colour[0 if shade else 1], y)
        if hang:
            land.put(a, b + 2, colour[1], y), land.put(a, b + 3, colour[0], y)
        elif dice(n, seed, 3) > .4:
            land.put(a + 1, b + 1, colour[0], y)


def bush(name, stage):
    """Three bushes of a kind; the last stage bears."""
    ramp, colour, shape, w, h = KINDS[name]
    land = Land()
    size = (.34, .58, .82, 1)[stage]
    for n, (x, y) in enumerate(((-9, -5), (11, -3), (-1, 6))):
        x, y = x + round((dice(n, 2, len(name)) - .5) * 4), y + round((dice(n, 3, len(name)) - .5) * 2)
        a, b, seed = max(1.4, w * size), max(2, h * size), n * 31 + len(name) * 7
        for j in (-1, 0, 1, 2):                      # earth at the foot
            for i in range(-round(a), round(a) + 1):
                if (i / a) ** 2 + ((j - .5) / 2) ** 2 < 1 - dice(i, j, seed) * .7:
                    land.put(x + i, y + j, EARTH[int(1 + dice(i, n, j) * 3)])
        if shape == "canes":                         # a thicket out of which long shoots hang over
            leafy(land, x, y, a * .8, b * .74, ramp, seed, "dome")
            many = 3 + stage
            for k in sorted(range(many), key=lambda k: -abs(k - (many - 1) / 2)):
                q = (k + .5) / many * 2 - 1
                for i in range(round(b * 1.5)):
                    t = i / (b * 1.5)
                    u, v = x + q * a * (.35 + .8 * t ** 1.3), y - b * (.35 + t * 1.7 - t * t * (1.05 + abs(q) * .5))
                    if t > .2:
                        land.put(u, v, WOOD[4 if q < .3 else 2], y)
                    if i % 3 == 1 and t > .2:        # leaves in threes along the shoot
                        for d, e in ((-1, 0), (0, -1), (1, 0), (-1, 1), (1, 1)):
                            land.put(u + d, v + e, pick(ramp, 3.6 - q * 1.6 - d * .8 - e * 1.1 + dice(k, i, d) * 1.2), y)
        elif shape == "thorns":                      # a tangle of twigs with few leaves
            for k in range(4 + stage * 3):
                q = (k + .5) / (4 + stage * 3) * 2 - 1
                for i in range(round(b)):
                    land.put(x + q * a * i / b + (dice(k, i // 2) - .5) * 1.6, y - i * (1 - abs(q) * .35), WOOD[2 + (i % 3 == 0) * 2 - (q > .3)], y)
            leafy(land, x, y - 1, a, b, ramp, seed, "dome", .42)
        elif shape == "tree":                        # a crown on a thin stem
            low = round(b * .3)
            for i in range(low + 2):
                land.put(x, y - i, WOOD[4], y), land.put(x + 1, y - i, WOOD[1], y)
            crown = Land()
            leafy(crown, x, y - low, a, b * .8, ramp, seed, "tree", .1)
            for (u, v), rgb in crown.px.items():
                land.put(u, v, rgb, y)
        else:
            leafy(land, x, y, a, b, ramp, seed, shape)
        if shape == "upright" and stage:             # stems below the leaves
            for i in (-3, 0, 3):
                for j in range(2 + (stage > 1)):
                    land.put(x + i * (1 + j * .3) * size, y - j, WOOD[1 + (i < 1) * 2], y)
        if name == "strawberry" and stage == 2:
            berries(land, x, y, a, b, [(219, 211, 199), (255, 255, 255), (243, 235, 111)], seed, 5, .3)
        if stage == 3:
            berries(land, x, y - (b * .3 if shape == "tree" else 0), a, b * (.8 if shape == "tree" else 1), colour, seed, dict(seabuckthorn=20, raspberry=15, strawberry=8, juniper=11, hackberry=11).get(name, 12),
                    hang=name in ("currantred", "currantblack", "stinktree"))
        elif stage == 2 and name != "strawberry":
            berries(land, x, y, a, b, [ramp[3], ramp[5], ramp[6]], seed, 6)
    return land


# ---- cocoa
def cocoa(stage):
    """A slender tree with large hanging leaves; when it bears, pods in yellow, orange and red hang at its stem."""
    land = Land()
    high, wide = (7, 17, 29, 35)[stage], (3, 7, 12, 15)[stage]
    bare = round(high * (.3, .42, .44, .46)[stage])
    boughs = [(0, high - 2)]
    if stage:
        n = (0, 4, 7, 9)[stage]
        boughs += [(wide * (.72 if k % 3 else .4) * (-1 if k % 2 else 1), bare + (high - bare) * (k + .5) / n * .86) for k in range(n)]
    for bx, bz in boughs:                            # branches
        for i in range(12):
            t = i / 11
            z0 = max(bare - 2, bz * .62)
            land.put(bx * t, -(z0 + (bz - z0) * t ** .7), WOOD[1 + (bx < 0) * 2], 0)
    for k, (bx, bz) in enumerate(sorted(boughs, key=lambda q: q[0])):      # leaves hang from their ends
        many = (5, 9, 14, 17)[stage]
        r = (2.4, 3.6, 4.8, 5.6)[stage]
        for n in range(many):
            a = 2 * math.pi * (n + dice(n, k)) / many
            d = r * (.35 + .65 * dice(n, k, 2))
            x, y = bx + math.cos(a) * d * 1.2, -(bz + math.sin(a) * d * .8)
            tone = 3.3 - x / wide * 1.5 + math.sin(a) * 1.5 - math.cos(a) * .6 + (dice(n, k, 4) - .5) * 2
            s = 1 if math.cos(a) > 0 else -1
            for i, (u, v) in enumerate(((0, 0), (s, 0), (s, 1), (2 * s, 1), (2 * s, 2)) if stage else ((0, 0), (s, 0), (s, 1))):
                land.put(x + u, y + v, pick(MOSS if stage else GRASS, tone - i * .45), 0)
    for i in range(bare + 2):                        # the stem in front
        fat = 1 if stage < 2 else 2
        for j in range(fat + (i == 0 and stage > 1)):
            land.put(j - fat // 2, -i, WOOD[(4 if j == 0 else 1) - (i % 4 == 0)], 0)
    if stage == 3:
        for n, (x, z) in enumerate(((-3, 7), (2, 9), (-3, 13), (3, 15), (-4, 18), (6, 17), (0, 20), (-8, 19), (9, 22))):
            ramp = (YELLOW, ORANGE, RED)[n % 3]
            for j in range(4):
                for i in range(2 if j in (0, 3) else 3):
                    land.put(x + i - (0 if j in (0, 3) else 1) + 0, -z + j, BLACK if j == 3 and i else ramp[1 if i == 0 or j == 0 else 0], 0)
            land.put(x - 1, -z + 1, ramp[2], 0)
    elif stage == 2:
        for x, z in ((-2, 9), (2, 13), (-3, 16)):
            for j in range(3):
                land.put(x, -z + j, GRASS[5 - j], 0), land.put(x + 1, -z + j, GRASS[2], 0)
    for i in range(-3 - stage, 5 + stage):           # grass and earth at the foot
        if dice(i, stage) > .35:
            land.put(i, (dice(i, 2) > .5) * 1, EARTH[int(dice(i, 3) * 4)] if dice(i, 4) > .4 else GRASS[int(1 + dice(i, 5) * 3)])
    return land


# ---- ponds
WATER = [(7, 47, 35), (15, 59, 27), (0, 99, 135), (0, 107, 135), (0, 143, 195), (31, 183, 215)]


def pond(stage):
    """0: the pit of the clay digger, 1: with water and young fish, 2: with grown fish and rushes."""
    land = Land()
    w, h = 21, 9
    for y in range(-h - 4, h + 5):
        for x in range(-w - 5, w + 6):
            d = math.hypot(x / w, y / h) + (soft(x, y, 5, 3, 4) - .5) * .16
            n = dice(x, y, 3)
            if d > 1.26 - n * .1:
                continue
            if d > .93:                              # the clay thrown up around it: the outer side towards us is dark
                light = 4.6 - x / w * 1.5 - (d - 1.08) * 9 * (y / h) - (1.2 if x > 0 and y > 0 else 0)
                clump = dice((x + y % 3) // 3, y // 2, 8) - .5
                land.put(x, y, pick(CLAY, light + clump * 3 + (n - .5) * 1.4), y + 2 if d > 1 else None)
            elif not stage:                          # walls and bottom: the far left wall lies in the shade
                wall = d > .58
                light = 2.6 + (x / w * 1.8 + y / h * 1.5) * 1.1 if wall else 1.6 + soft(x, y, 5, 1.6, 6) * 2.4
                land.put(x, y, pick(CLAY, light + (n - .5) * 1.5 - (d > .84 and x + 2 * y < 0) * 1.6))
            else:
                if d > .84 and (y < 0 or x < -8):
                    land.put(x, y, CLAY[int(n * 2)] if y < 2 else WATER[0])
                    continue
                v = soft(x, y, 5, 1.4, 6)
                land.put(x, y, WATER[5] if v > .86 and n > .5 else pick(WATER, .8 + v * 3.4 + (n - .5) * .7 - x / w * .5))
    if not stage:                                    # a puddle, marks of the spade
        for x in range(-7, 6):
            for y in range(1, 4):
                if (x + .5) ** 2 / 42 + (y - 2) ** 2 / 2.4 < 1:
                    land.put(x, y, WATER[(3 if x < 0 else 2) + (dice(x, y) > .85) * 2])
        for x, y in ((-10, -2), (6, -4), (12, 1), (-3, -5)):
            for i in range(4):
                land.put(x + i, y, CLAY[1]), land.put(x + i, y - 1, CLAY[6])
    fish = [["oO.o", ".eoe"], [".oOo", "oee."], ["Iij.", ".jIj"]]
    names = dict(o=ORANGE[1], O=ORANGE[2], e=(159, 75, 0), i=(159, 163, 159), I=(239, 251, 255), j=(83, 87, 95))
    if stage == 1:
        for n, (x, y) in enumerate(((-10, 1), (-3, 4), (5, -2), (11, 2), (-2, -3), (4, 3))):
            land.put(x, y, names["oi"[n % 2]]), land.put(x + 1, y, names["ej"[n % 2]])
    elif stage == 2:
        for n, (x, y) in enumerate(((-12, 2), (-4, 4), (6, -3), (9, 3), (-5, -4))):
            for j, row in enumerate(fish[n % 3]):
                for i, k in enumerate(row):
                    if k != ".":
                        land.put(x + i, y + j, names[k])
        for x, y in ((0, 0), (2, -1), (3, 0), (1, 1)):    # one jumps: a ring of light
            land.put(x, y, (239, 251, 255))
        for n, (x, y, high) in enumerate(((-19, 0, 10), (-17, 3, 12), (-15, 5, 9), (17, -4, 11), (19, -2, 9), (14, -6, 8))):       # rushes
            for k in (-1, 0, 1):
                blade(land, x + k, y, high * (1 - abs(k) * .25), k * .22, .1, GRASS, 1.4 - k * .8, n * 5 + k)
            land.put(x, y - high, WOOD[1], y), land.put(x, y - high + 1, WOOD[2], y), land.put(x, y - high - 1, WOOD[3], y)
    return land


def dike(_):
    """A bank of turf behind stakes with rods woven between them."""
    land = Land()
    for i in range(-22, 23):                         # it runs to the right and a little up, as the walls of the houses do
        base = 7 - i / 3.4
        end = min(1, (22.5 - abs(i)) / 4)
        top = 11 * end ** .5 + (soft(i, 1, 4, 1, 3) - .5) * 2
        for j in range(round(top) + 1):
            t = j / 11
            back = t * 5
            tone = 1.6 + t * 4.4 - i / 22 * .8 + (soft(i, j, 4, 2, 5) - .5) * 2.6 + (dice(i, j, 2) - .5) * 1.3
            land.put(i - back * .4, base - j, pick(MOSS, tone), base)
        for j in range(round(3 * end)):
            land.put(i, base + 1 - j, EARTH[int(dice(i, j) * 3)], base + 1)
    for n, i in enumerate(range(-20, 23, 5)):
        base = 9 - i / 3.4
        for j in range(10):
            land.put(i, base - j, (207, 163, 127) if j == 9 else WOOD[4 if j % 4 else 3], base), land.put(i + 1, base - j, WOOD[1 if j < 9 else 3], base)
    for i in range(-19, 21):                         # rods, over one stake and under the next
        k, r = divmod(i + 20, 5)
        base = 9 - i / 3.4
        for row in range(3):
            if r in (0, 1) and (k + row) % 2:
                continue
            land.put(i, base - 1 - row * 2.4, pick(WOOD, 4.4 - row * .2 + (dice(i // 3, row) - .5) * 1.6 - (r > 3)), base)
    for n in range(12):                              # flowers and blades of grass
        x = -20 + n * 3.6
        blade(land, x, 0 - x / 3.4 - 3 + dice(n) * 2, 3 + dice(n, 2) * 2, dice(n, 3) - .5, .1, GRASS, 2.4, n)
    return land


THINGS = dict(blackroot=(blackroot, 5), cassava=(cassava, 5), cocoa=(cocoa, 4), pond=(pond, 3), dike=(dike, 1))
THINGS.update({name: (lambda stage, name=name: bush(name, stage), 4) for name in KINDS})

if __name__ == "__main__":
    os.makedirs(sys.argv[1], exist_ok=True)
    for name in sys.argv[2:] or THINGS:
        paint, stages = THINGS[name]
        for s in range(stages):
            paint(s).save(os.path.join(sys.argv[1], f"{name}{s}"))
        print(name, stages)
