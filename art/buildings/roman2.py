# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Four houses for the Romans of The Settlers II: `python3 roman2.py OUT [name ...]`."""
import json
import os
import sys
import numpy as np
from PIL import Image
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from model import Model
from pixels import Canvas, R, rgba

W, P = "plaster", "plinth"


def walls(m, x0, y0, x1, y1, z, foot=8, z0=0, mat=W):
    """Plastered walls with the red foot."""
    if foot and z0 == 0:
        m.box(x0, y0, 0, x1, y1, foot, P)
        m.box(x0, y0, foot, x1, y1, z, mat)
    else:
        m.box(x0, y0, z0, x1, y1, z, mat)


def ledge(m, x0, y0, x1, y1, z, h=1.6, out=1.0, mat="ledge"):
    m.box(x0 - out, y0 - out, z, x1, y1, z + h, mat, weight=1.3)


def windows(m, left, plane, places, z, w=None, h=7):
    for at in places:
        m.on_wall(left, plane, at, z, w or (4 if left else 6), h, "lattice")


def rail(m, x0, y0, x1, y1, z, left=True, right=True, out=4, h=7):
    """A wooden balcony around the front corner."""
    a, b = x0 - (out if left else 0), y0 - (out if right else 0)
    m.box(a, b, z - 2, x1, y1, z, "rail", weight=1.2)
    if left:
        m.on_wall(True, a, b, z + h - 2, y1 - b, 2, "rail", 0.1, 2.0)
        for k in range(int(b), int(y1) + 1, 5):
            m.on_wall(True, a, k, z, 1.2, h, "rail", 0.1, 3.0)
    if right:
        m.on_wall(False, b, a, z + h - 2, x1 - a, 2, "rail", 0.1, 2.0)
        for k in range(int(a), int(x1) + 1, 5):
            m.on_wall(False, b, k, z, 1.2, h, "rail", 0.1, 3.0)


def pile(m, x0, x1, y, rows, r=2.5, mat="bark"):
    """Logs lying along the right wall, `rows` of them from below."""
    import pixels
    real = pixels.METRIC
    for k, n in enumerate(rows):
        for i in range(n):
            dx = pixels.dice(k, i, 3) * 2
            m.log((x0 + dx, y + (i - (n - 1) / 2) * 2 * r / real[1], r / real[2] + k * 1.75 * r / real[2]),
                  (x1 + dx, y + (i - (n - 1) / 2) * 2 * r / real[1], r / real[2] + k * 1.75 * r / real[2]), r, mat)


SIGN_STAFF = """
..aaaaaab
.abbbbbb.
..b....b.
.wddddddk
.wdddgddk
.wdssgddk
.wsddgssk
.wdssgdsk
.wdddgssk
.wdssgddk
.wsddgddk
.wdssgddk
.wdddgddk
.wkkkkkkk
""".split()


def residence():
    """An insula: three floors, wings, arcade and balcony."""
    m = Model()
    walls(m, 0, 0, 30, 26, 47)
    ledge(m, 0, 0, 30, 26, 19)
    m.gable_y(0, 0, 30, 26, 47, 11, "tile", W, 3)
    walls(m, 30, 6, 57, 26, 31)
    m.gable_x(30, 6, 57, 26, 31, 10, "tile", W, 3)
    walls(m, 5, 26, 30, 44, 30)
    m.gable_y(5, 26, 30, 44, 30, 9, "tile", W, 3)
    windows(m, True, 0, (4, 12, 20), 36)
    windows(m, False, 0, (4, 20), 36)
    windows(m, False, 0, (12,), 48, 5, 6)
    windows(m, True, 0, (5, 18), 23, 4, 8)
    windows(m, False, 6, (35, 46), 19)
    windows(m, True, 5, (31, 38), 18)
    windows(m, False, 6, (49,), 9, 5)
    m.arch(True, 0, 2.5, 0, 9, 17, "dark")
    m.arch(True, 0, 14, 0, 9, 17, "dark")
    m.on_wall(False, 0, 18, 1, 6, 17, "door")
    m.on_wall(False, 6, 39, 0, 7, 13, "dark")
    m.on_wall(False, 0, 11, 23, 6, 12, "dark")
    rail(m, 0, 0, 30, 26, 22, left=False)
    c = Canvas(m, 112, 96, (52, 92)).paint()
    # flowers below two windows, cloths over the balcony
    box = dict(f=(195, 35, 35), g=(223, 99, 99), l=(39, 135, 27), k=(103, 67, 55))
    for x, y in ((42, 66), (29, 59)):
        for i in range(6):
            c.stamp(x + i, y + i // 2, ["flglfl"[i], "k"], box)
    cloth = dict(w=(243, 235, 223), v=(199, 191, 175), b=(51, 103, 211), d=(19, 59, 167), r=(151, 59, 47))
    for i in range(5):
        c.stamp(62 + i, 61 - i // 3, ["w", "wwvww"[i], "w", "wvwwv"[i], "v"], cloth)
    for i in range(4):
        c.stamp(74 + i, 57 - (i + 2) // 3, ["b", "bbdb"[i], "b", "d"], cloth)
    c.bush(17, 74, 4, 9, "leaf", 4)
    c.bush(13, 72, 3, 6, "leaf", 7)
    return c, dict(door=(18, 1))


def burner():
    """The clamp of earth over standing logs, a hut, wood and coal."""
    m = Model()
    m.face(m.ring(20, 9, -.2, 42, 24), "ashes")
    walls(m, 18, 6, 47, 25, 21)
    m.gable_x(18, 6, 47, 25, 21, 10, "tile", W, 3)
    m.on_wall(False, 6, 21, 1, 6, 15, "door")
    windows(m, False, 6, (31,), 12)
    x, y = 0, 22
    m.lathe(x, y, [(21, 0), (20, 6)], "upright", 48)
    m.lathe(x, y, [(21, 5.5), (19.5, 10), (16, 16), (11.5, 20.5), (6, 23.5), (3, 24.5)], "turf", 48)
    m.lathe(x, y, [(3, 24), (2.6, 26.5)], "turf", 20, 1.2, "black")
    pile(m, 31, 44, -1, (3, 2, 1), 2.7)
    m.lathe(53, -1, [(9.5, 0), (6.5, 5), (2, 11)], "coal", 24)
    c = Canvas(m, 112, 80, (47, 64)).paint()
    ember = dict(r=(195, 107, 15), y=(255, 219, 23), k=(55, 7, 0))
    for x, y in ((9, 45), (16, 35), (41, 46)):
        c.stamp(x, y, [".k.", "kyk", "krk"], ember)
    # a ladder leans at the clamp
    wood = dict(a=(219, 199, 151), b=(139, 99, 55), k=(91, 47, 19))
    for i in range(22):
        c.stamp(13 + i // 4, 60 - i, ["ak.ak" if i % 3 else "abbbk"], wood)
    return c, dict(door=(22, 1))


def healer():
    """Baths with a dome, a pool, herbs, the staff with the snake."""
    m = Model()
    walls(m, 12, 7, 42, 30, 24)
    m.gable_y(12, 1, 42, 30, 24, 10, "tile", W, 3, 2)
    m.box(12, 1, 21, 42, 7, 24, None, "ledge", None)
    m.box(11, -1, 0, 43, 7, 2, "marble")
    for k in (13.5, 21.5, 33, 40.5):
        m.cylinder(k, 2.2, 2, 21.5, 1.8, "marble", n=16, weight=1.6)
    m.on_wall(False, 7, 26, 2, 6, 16, "door")
    windows(m, False, 7, (15, 35), 10, 4, 6)
    x, y = 4, 31
    m.lathe(x, y, [(12.5, 0), (12.5, 8)], P)
    m.lathe(x, y, [(12.5, 8), (12.5, 21)], W)
    m.lathe(x, y, [(12.5, 21), (14, 21.5), (14, 23.2), (12.5, 23.5)], "marble", 44, 1.4)
    m.lathe(x, y, [(12.6, 23), (12.1, 26.5), (10, 30.5), (6.8, 33), (2.8, 34.6), (.1, 35)], "marble")
    m.lathe(x, y, [(2.1, 34), (2.1, 36.5), (.1, 38)], "marble", 16)
    m.lathe(2, 11, [(8.5, 0), (8.5, 5)], "marble")
    m.face(m.ring(2, 11, 5.2, 8.2, 40), "ledge", 1.0)
    m.face(m.ring(2, 11, 5.4, 6.6, 40), "water", 1.2)
    m.box(45, -4, 0, 57, 5, 2, "rail", None, "beds")
    c = Canvas(m, 108, 84, (50, 74)).paint()
    c.stamp(1, 39, SIGN_STAFF, dict(a=(219, 199, 151), b=(139, 99, 55), w=(183, 187, 183), k=(35, 39, 35), d=(55, 63, 55), g=(219, 195, 87), s=(115, 183, 63)))
    return c, dict(door=(29, 1))


def laboratory():
    """The alchemist: furnace, copper still, glass, vials."""
    m = Model()
    walls(m, 20, 0, 48, 24, 38)
    m.gable_x(20, 0, 48, 24, 38, 11, "red", W, 3)
    walls(m, 0, 2, 20, 27, 19)
    m.box(-1, 1, 19, 20, 28, 21.5, "ledge", None, "flat")
    m.arch(True, 0, 8, 0, 14, 17, "bricks", .2, 1.0)
    m.arch(True, 0, 9.5, 0, 11, 15, "dark", .4)
    windows(m, False, 0, (25, 38), 26)
    windows(m, True, 20, (14,), 29)
    m.on_wall(False, 0, 24, 1, 6, 17, "door")
    m.on_wall(False, 0, 34, 10, 11, 9, "black")
    windows(m, False, 2, (6,), 9, 7)
    # the still on the terrace
    m.cylinder(6, 18, 21, 24, 5.4, "bricks")
    m.ball(6, 18, 28.5, 7, "copper", .8)
    m.cylinder(6, 18, 32, 36, 2.6, "copper")
    m.ball(6, 18, 38.5, 4.4, "copper", .8)
    m.tube([(7, 17, 40), (10, 13, 40), (13, 9, 37), (14.5, 7, 31)], 1.2, "copper")
    m.ball(14.5, 7, 25.5, 5, "glass", 1)
    m.cylinder(14.5, 7, 29, 32, 1.7, "glass")
    c = Canvas(m, 104, 88, (40, 80)).paint()
    c.stamp(23, 68, ["..r...", ".ry...", ".ryr.r", "ryyryr", "ryYyyr", ".oYYyr", "..oYyo", "...oo."],
            dict(r=(187, 99, 19), y=(255, 191, 51), Y=(255, 255, 0), o=(159, 75, 0)))
    # vials on a shelf in the open window
    x, y = 74, 56
    for i in range(11):
        c.stamp(x + i, y - (i + 1) // 3 + 4, ["s"], dict(s=(139, 99, 55)))
    for i, k in ((1, "b"), (3, "g"), (5, "r"), (7, "y"), (9, "b")):
        c.stamp(x + i, y - (i + 1) // 3 + 1, ["w", k, k], dict(w=(211, 223, 227), b=(51, 103, 211), g=(67, 195, 115), r=(223, 99, 99), y=(255, 219, 23)))
    return c, dict(door=(24, 1))


HOUSES = dict(burner=burner, residence=residence, healer=healer, laboratory=laboratory)


def save(name, c, out):
    house = rgba(c.rgb, c.solid)
    Image.fromarray(house).save(f"{out}/{name}.png")
    return house


if __name__ == "__main__":
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    for name in sys.argv[2:] or HOUSES:
        c, info = HOUSES[name]()
        save(name, c, out)
