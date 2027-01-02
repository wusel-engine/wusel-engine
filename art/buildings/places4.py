# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Places at the buildings of `iv.py`, and the ground they take, for The Settlers IV.

The places are points of the models: the middle that lies on the point of the map, the foot of the flag on the roof, the
threshold, free ground for what the building needs, for what it makes, and where somebody works outside. The smoke is in
the models themselves. What they cover of the ground is read off the finished model."""
import first
import json
import numpy as np
import wl4_needs as wl4
from PIL import Image, ImageDraw, ImageFilter

SCALE = {"roman4-lab": 1.18, "viking4-lab": 1.14, "mayan4-lab": 1.1, "trojan4-lab": 1.1, "roman4-gems": 1, "viking4-gems": 1.2,
         "mayan4-gems": 1.16, "trojan4-gems": 1.12, "viking4-ammo": 1.08,
         "roman4-head": 1.1, "viking4-head": 1.07, "mayan4-head": 1.1, "trojan4-head": 1.1,
         "roman4-guard": 1.2, "viking4-guard": 1.1, "mayan4-guard": 1.2, "trojan4-guard": 1.2,
         "roman4-cata": 1, "viking4-cata": 1.1, "mayan4-cata": 1.06, "trojan4-cata": 1.1,
         "roman4-tent": 1, "viking4-tent": 1, "mayan4-tent": 1, "trojan4-tent": 1, "one4-castle": 1.46}
SCALE.update({f"{t}4-{n}": 1.2 for t in ("roman", "viking", "mayan", "trojan") for n in ("skinner", "tannery", "leather", "winery", "vineyard")})
# The houses of Widelands' peoples (wl4.py)
SCALE.update({f"{tribe}-{kind}": 1.2 for tribe, kinds in wl4.NEEDS.items() for kind in kinds})
SCALE.update({f"{tribe}-{kind}": s for tribe in wl4.NEEDS for kind, s in dict(barracks=1.15, arena=1.15, colosseum=1.25, citadel=1.25, high_tower=1.25).items()})
PLACES = {
    # name: middle, flag, door, takes, gives, works; of the catapults also where the machine stands
    "roman4-store": ((0, 0, 0), (77, 77, 118), (56, -9, 0), (-20, 40, 0), (0, -30, 0), (28, -9, 0)),
    "viking4-store": ((0, 0, 0), (80, -50, 106), (46, 4, 0), (-20, 40, 0), (0, -30, 0), (28, 4, 0)),
    "mayan4-store": ((0, 0, 0), (80, 77, 134), (52, 0, 0), (-20, 40, 0), (0, -30, 0), (28, 0, 0)),
    "trojan4-store": ((0, 0, 0), (84, -48, 112), (56, 0, 0), (-20, 40, 0), (0, -30, 0), (28, 0, 0)),
    "roman4-gems": ((24, 0, 0), (56, 56, 126), (-14, -2, 0), (10, -84, 0), (-44, -44, 0), (-76, -2, 0)),
    "viking4-gems": ((24, 0, 0), (28, -32, 104), (-8, 0, 0), (-50, 40, 0), (-60, -34, 0), (-58, 0, 0)),
    "mayan4-gems": ((30, 0, 0), (44, 0, 112), (-22, 0, 0), (-40, 56, 0), (-56, -36, 0), (-58, 4, 0)),
    "trojan4-gems": ((24, 2, 0), (63, 45, 124), (-20, 2, 0), (-62, 44, 0), (-64, -40, 0), (-82, 2, 0)),
    "roman4-lab": ((24, 30, 0), (27, -4, 76), (-40, 4, 0), (-20, -44, 0), (-62, -20, 0), (-54, 12, 0)),
    "viking4-lab": ((24, 30, 0), (26, -8, 82), (-14, -12, 0), (-76, 30, 0), (-42, -44, 0), (-40, -30, 0)),
    "mayan4-lab": ((34, 36, 0), (44, 44, 124), (-14, 51, 0), (-60, 60, 0), (-30, -50, 0), (-62, -10, 0)),
    "trojan4-lab": ((24, 20, 0), (24, 26, 99), (-6, 12, 0), (-68, 20, 0), (-20, -70, 0), (-40, -34, 0)),
    "viking4-ammo": ((24, 30, 0), (28, -8, 82), (-6, 19, 0), (-40, 60, 0), (-34, -50, 0), (-66, -28, 0)),
    "roman4-vines": ((24, 36, 0), (28, -5, 80), (-8, 8, 0), (-30, -44, 0), (-66, -40, 0), (-40, 0, 0)),
    "roman4-head": ((20, 0, 0), (56, 52, 114), (48, -80, 0), (-11, -62, 0), (10, -100, 0), (-72, 0, 0)),
    "viking4-head": ((16, 0, 0), (27, 31, 144), (27, -64, 11), (-30, -84, 0), (12, -115, 0), (-70, 10, 0)),
    "mayan4-head": ((20, 0, 0), (58, 16, 99), (35, -34, 16), (-30, -90, 0), (4, -100, 0), (-96, 0, 0)),
    "trojan4-head": ((22, 0, 0), (56, 60, 112), (46, -74, 5), (-20, -90, 0), (10, -98, 0), (-70, 0, 0)),
    "roman4-guard": ((12, 4, 0), (15, 10, 94), (15, -36, 0), (-20, -70, 0), (-48, -42, 0), (-70, 10, 0)),
    "viking4-guard": ((10, 4, 0), (11, 0, 87), (13, -46, 3), (-36, -64, 0), (-60, -40, 0), (-70, 6, 0)),
    "mayan4-guard": ((9, 8, 0), (11, 11, 103), (8, -34, 0), (-19, -48, 0), (-33, -34, 0), (-76, 8, 0)),
    "trojan4-guard": ((4, 4, 0), (14, -14, 73), (0, -48, 2), (-50, -64, 0), (-56, -42, 0), (-76, 4, 0)),
    "roman4-cata": ((6, 0, 0), (34, 34, 90), (-18, -68, 0), (-60, -90, 0), (-90, -76, 0), (-104, 0, 0), (-15, -15, 33)),
    "viking4-cata": ((6, 0, 0), (28, 29, 84), (7, -70, 0), (-46, -92, 0), (-63, -69, 0), (-96, 0, 0), (-10, -10, 31)),
    "mayan4-cata": ((6, 0, 0), (28, 28, 92), (-12, -70, 14), (-56, -96, 0), (-66, -72, 0), (-98, 0, 0), (-12, -12, 37)),
    "trojan4-cata": ((6, 0, 0), (30, 30, 112), (6, -68, 0), (-46, -92, 0), (-63, -69, 0), (-98, 0, 0), (-10, -10, 32)),
    "roman4-skinner": ((20, 14, 0), (26, 4, 74), (27, -2, 0), (-24, -54, 0), (54, -32, 0), (-52, 12, 0)),
    "viking4-skinner": ((18, 12, 0), (23, -4, 72), (23, -6, 0), (-20, -58, 0), (54, -34, 0), (-54, 8, 0)),
    "mayan4-skinner": ((16, 16, 0), (51, 51, 54), (30, -7, 0), (-20, -44, 0), (52, -28, 0), (-48, 4, 0)),
    "trojan4-skinner": ((20, 14, 0), (26, 4, 72), (27, 0, 0), (-24, -54, 0), (54, -32, 0), (-54, 12, 0)),
    "roman4-tannery": ((16, 14, 0), (34, -4, 78), (-4, 16, 0), (-14, -52, 0), (-50, -46, 0), (-64, 0, 0)),
    "viking4-tannery": ((14, 14, 0), (31, -8, 82), (-2, 16, 0), (-30, -42, 0), (-58, -24, 0), (-62, 16, 0)),
    "mayan4-tannery": ((16, 16, 0), (58, 64, 58), (0, 22, 0), (-24, -44, 0), (-54, -38, 0), (-60, 0, 0)),
    "trojan4-tannery": ((16, 14, 0), (35, 0, 74), (0, 20, 0), (-24, -48, 0), (-56, -40, 0), (-60, 4, 0)),
    "roman4-leather": ((14, 12, 0), (29, -8, 88), (-6, 32, 0), (-10, -46, 0), (-38, -40, 0), (-54, 24, 0)),
    "viking4-leather": ((14, 12, 0), (29, -8, 84), (-4, 16, 0), (-20, -48, 0), (-50, -34, 0), (-56, 16, 0)),
    "mayan4-leather": ((18, 16, 0), (36, 34, 90), (0, 16, 0), (-16, -32, 0), (-44, -4, 0), (-40, 12, 0)),
    "trojan4-leather": ((14, 12, 0), (33, -4, 76), (-2, 16, 0), (-16, -36, 0), (-52, -8, 0), (-58, 24, 0)),
    "roman4-winery": ((16, 14, 0), (34, -4, 78), (-4, 19, 0), (-20, -48, 0), (-38, -48, 0), (-64, 22, 0)),
    "viking4-winery": ((14, 14, 0), (30, -8, 84), (-2, 16, 0), (-24, -46, 0), (-56, -40, 0), (-66, 0, 0)),
    "mayan4-winery": ((16, 16, 0), (58, 64, 78), (0, 22, 0), (4, -40, 0), (-36, -28, 0), (-66, 10, 0)),
    "trojan4-winery": ((14, 14, 0), (33, -4, 76), (-2, 18, 0), (-24, -44, 0), (-56, -42, 0), (-68, 20, 0)),
    "viking4-vineyard": ((14, 20, 0), (37, 10, 68), (36, 8, 0), (-10, -34, 0), (14, -34, 0), (-49, -26, 0)),
    "mayan4-vineyard": ((14, 20, 0), (40, 44, 99), (-58, 46, 0), (-66, -30, 0), (-20, -50, 0), (-72, 6, 0)),
    "trojan4-vineyard": ((14, 20, 0), (35, 6, 68), (34, 4, 0), (-30, -30, 0), (20, -30, 0), (-60, -20, 0)),
    "roman4-tent": ((39, 40, 0), (39, -1, 75), (11, -75, 0), (-23, -71, 0), (-4, -92, 0), (-46, 23, 0)),
    "viking4-tent": ((41, 40, 0), (41, -9, 76), (7, -71, 0), (-27, -67, 0), (-6, -88, 0), (-39, 44, 0)),
    "mayan4-tent": ((44, 40, 0), (44, 44, 94), (8, -72, 0), (-26, -68, 0), (-8, -88, 0), (-41, 23, 0)),
    "trojan4-tent": ((0, 0, 0), (0, 0, 98), (-35, -98, 0), (-69, -94, 0), (-47, -116, 0), (-102, 0, 0)),
}
# The castle of first.py, with a flag on every roof; its piles are for show, since nobody builds it.
CASTLE = lambda p: (1.3 * p[0], 1.3 * p[1], 1.56 * p[2])                # `P` of first4.py
TIPS = {"one4-castle": [CASTLE(p) for p in first.tips()]}
PLACES["one4-castle"] = tuple(map(CASTLE, (first.NODE, first.tips()[0], first.DOOR, (-30, -44, 0), first.GOODS, (-52, 6, 0))))
FEET = {"mayan4-head": (27, -84, 0), "mayan4-cata": (-12, -92, 0)}    # where the stairs to a raised threshold begin
# The tents' yards have their gap where PLACES says; on the map people stop at the entrance of the tent itself: door, takes, gives, works.
INSIDE = {
    "roman4-tent": ((39, -26, 0), (-33, -15, 0), (1, -49, 0), (-46, 23, 0)),
    "viking4-tent": ((41, -14, 0), (-27, 6, 0), (7, -28, 0), (-39, 44, 0)),
    "mayan4-tent": ((44, -16, 0), (-28, -15, 0), (6, -49, 0), (-41, 23, 0)),
    "trojan4-tent": ((-19, -53, 0), (-89, -38, 0), (-55, -72, 0), (-102, 0, 0)),
}
NAMES = "flag", "door", "takes", "gives", "works", "stand"
LOOSE = {"grass", "leaf", "ivy"}              # one can walk through these


def learn(folder, name):
    """What the model of a house of wl4.py says about its places."""
    with open(f"{folder}/{name}-house.json") as f:
        about = json.load(f)
    if "places" in about:
        PLACES[name] = [tuple(p) for p in about["places"]]


def pixel(name, p):
    """A point of the model in pixels from the model's origin; the camera looks down by 42 degrees."""
    s = SCALE.get(name, 1)
    return s * .7071 * (p[0] - p[1]), -s * (.4731 * (p[0] + p[1]) + .7431 * p[2])


def places(name):
    """In pixels from the point of the building."""
    mid = pixel(name, PLACES[name][0])
    return {n: [round(a - b) for a, b in zip(pixel(name, p), mid)] for n, p in zip(NAMES, PLACES[name][1:])}


def tips(name):
    """The ends of the roofs, in pixels from the point of the building."""
    mid = pixel(name, PLACES[name][0])
    return [[round(a - b) for a, b in zip(pixel(name, p), mid)] for p in TIPS.get(name, ())]


def ground(name, piles, high=6, eaves=6, gaps=8, size=260):
    """Rows of cells where nobody can walk: (row, first, last)…, from the point of the building. A cell to the right is 24
    pixels, one down 12 and half a cell to the left. `eaves`: how far roofs stand out over the ground beside a house;
    `gaps`: half the width of openings that nobody fits through, as between the beams of an arbour."""
    im = Image.new("L", (2 * size, 2 * size))
    d = ImageDraw.Draw(im)
    for mat, p in piles.items():
        if mat in LOOSE:
            continue
        v = np.array(p["v"], np.float32)
        for f in p["f"]:
            q = v[list(f)]
            if q[:, 2].max() > high:
                d.polygon([(float(x) + size, float(y) + size) for x, y in q[:, :2]], fill=255)
    taken = np.array(im.filter(ImageFilter.MaxFilter(2 * gaps + 1)).filter(ImageFilter.MinFilter(2 * (gaps + eaves) + 1))) > 0
    mid, spans = pixel(name, PLACES[name][0]), []
    for y in range(-14, 15):
        row = []
        for x in range(-16, 17):
            across, up = (mid[0] + 24 * (x - y / 2)) / .7071, -(mid[1] + 12 * y) / .4731
            a, b = round((up + across) / 2) + size, round((up - across) / 2) + size
            if 0 <= a < 2 * size and 0 <= b < 2 * size and taken[b, a]:
                row.append(x)
        for x in row:                         # runs of neighbours
            if spans and spans[-1][0] == y and spans[-1][2] == x - 1:
                spans[-1][2] = x
            else:
                spans.append([y, x, x])
    return spans


def plan(name, spans):
    """The ground plan with the door, the piles and the place of work, each on the nearest free cell."""
    taken = {(x, y) for y, a, b in spans for x in range(a, b + 1)}
    found, spots = [], places(name)
    if name in FEET:
        spots["door"] = [a - b for a, b in zip(pixel(name, FEET[name]), pixel(name, PLACES[name][0]))]
    for n, p in zip(NAMES[1:5], INSIDE.get(name, ())):
        spots[n] = [a - b for a, b in zip(pixel(name, p), pixel(name, PLACES[name][0]))]
    for n in NAMES[1:5]:
        near = lambda c: (24 * (c[0] - c[1] / 2) - spots[n][0]) ** 2 + (12 * c[1] - spots[n][1]) ** 2
        found.append(min(((x, y) for y in range(-14, 15) for x in range(-16, 17) if (x, y) not in taken and (x, y) not in found), key=near))
    return dict(blocked=spans, **dict(zip(NAMES[1:5], map(list, found))))
