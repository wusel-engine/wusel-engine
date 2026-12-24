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


def ledge(m, x0, y0, x1, y1, z, h=2, out=1.0, mat="ledge"):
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


WOOD = dict(a=(219, 199, 151), b=(167, 131, 83), c=(139, 99, 55), d=(115, 71, 35), k=(91, 47, 19), K=(55, 7, 0),
            h=(183, 187, 183), i=(131, 139, 131), w=(143, 111, 91), v=(123, 87, 71), u=(103, 67, 55), t=(87, 51, 39))
CLAY = dict(a=(231, 195, 159), b=(207, 163, 127), c=(183, 131, 99), d=(159, 99, 71), e=(135, 71, 51), k=(91, 27, 19), K=(55, 7, 0),
            w=(243, 235, 223), v=(219, 211, 199), u=(179, 167, 151), t=(135, 123, 107), s=(99, 87, 75), x=(0, 0, 0))

BARREL = ["..tuut..", ".wvuutu.", "wwvuuttK", "hhiiiiiK", "wwvuuttK", "wwvvuutK", "hhiiiiiK", ".wvuutK.", "..uttK.."]
JAR = ["..de.", ".cek.", "..de.", ".bcde", "abcdk", "bbcdk", ".cdek", "..ek."]
POT = [".dxe.", "bcdek", "bcdek", ".dek."]
MORTAR = ["....u", "...u.", "wvxst", "vvuts", ".vus.", "..ts.", ".vuts"]


def chimney(m, x, y, z0, z1, w=7, d=5, mat="masonry"):
    m.box(x, y, z0, x + w, y + d, z1, mat, None, "rim")
    m.face([(x + 1.6, y + 1.3, z1 + .2), (x + w - 1.2, y + 1.3, z1 + .2), (x + w - 1.2, y + d - 1.1, z1 + .2), (x + 1.6, y + d - 1.1, z1 + .2)], "black", 1.3)


def sign(c, x, y, emblem, colors):
    """A board under a wooden arm, as the trades of this tribe have them."""
    p = {**WOOD, **dict(x=(35, 39, 35), y=(55, 63, 55), g=(107, 111, 107), W=(211, 215, 211), O=(187, 99, 19)), **colors}
    c.stamp(x, y, ["..........aa", ".....aababbc", "OaababbccO..", ".bcO........"], p)
    for j, row in enumerate(emblem):
        c.stamp(x + 1, y + 3 + j, ["Wg" + row], p)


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
    m.frame_gable_y(0, 0, 30, 26, 47, 11, 21)
    m.frame_box(30, 6, 57, 26, 31, 15)
    m.beam((30, 16, 41), (57, 16, 41)), m.beam((57, 6, 31), (57, 16, 41), (57, 26, 31))
    m.frame_gable_y(5, 26, 30, 44, 30, 9, 15)
    m.beam((36, -9, 0), (52, -5, 0)), m.beam((-13, 12, 0), (-9, 24, 0))
    c = Canvas(m, 112, 96, (52, 92)).paint()
    # flowers below two windows, cloths over the balcony
    box = dict(f=(195, 35, 35), g=(223, 99, 99), l=(39, 135, 27), k=(103, 67, 55))
    for x, y in ((42, 66), (29, 59)):
        for i in range(6):
            c.stamp(x + i, y + i // 2, ["flglfl"[i], "k"], box)
    cloth = dict(w=(243, 235, 223), v=(199, 191, 175), b=(195, 159, 67), d=(147, 87, 31), r=(151, 59, 47))
    for i in range(5):
        c.stamp(62 + i, 61 - i // 3, ["w", "wwvww"[i], "w", "wvwwv"[i], "v"], cloth)
    for i in range(4):
        c.stamp(74 + i, 57 - (i + 2) // 3, ["b", "bbdb"[i], "b", "d"], cloth)
    c.bush(19, 75, 4, 8, "leaf", 4, .7)
    c.bush(24, 77, 3, 5, "leaf", 7, .7)
    return c, {}


COAL = ["..hK.K..", ".KhKhKK.", "KhKyKKhK", "bacbacdk", "acdacdck", "kbackbak", "acdacdck", ".kbacbk.", "..kkkk.."]


def burner():
    """The clamp, logs on end below earth, in the corner of a house; a shed full of wood, coal in baskets."""
    m = Model()
    walls(m, 8, 3, 34, 27, 33)
    m.gable_y(8, 3, 34, 27, 33, 8, "tile", W, 2.5)
    m.on_wall(False, 3, 12, 1, 6, 16, "door")
    windows(m, False, 3, (25,), 9)
    windows(m, False, 3, (12, 24), 23)
    windows(m, True, 8, (7, 17), 22)
    walls(m, -2, 27, 20, 42, 19)
    m.gable_y(-2, 27, 20, 42, 19, 7, "tile", W, 2.5)
    windows(m, True, -2, (32,), 9)
    # the shed
    m.box(34, 7, 0, 49, 25, 11, None, "logends", None)
    m.box(34, 7, 11, 52, 25, 15.5, None, "black", None)
    m.box(49, 7, 0, 52, 25, 11, None, "black", None)
    for k in (34, 50.4):
        m.on_wall(False, 5, k, 0, 1.6, 15.5, "post", 0, 1.6)
    m.face([(33.8, 3.5, 15), (54, 3.5, 15), (54, 26, 23.5), (33.8, 26, 23.5)], "brown")
    # the clamp
    x, y = -5, 16
    m.lathe(x, y, [(15.8, 0), (15, 6.4)], "billets", 48)
    m.lathe(x, y, [(15.2, 6.4), (13.6, 7.8)], "turf", 48)
    m.lathe(x, y, [(13.6, 7.6), (12.6, 12.4)], "billets", 48)
    m.lathe(x, y, [(13.4, 12), (13, 14.6), (11, 18.8), (7.6, 21.8), (2.6, 23.6)], "turf", 48)
    m.lathe(x, y, [(3, 23), (2.2, 24)], "turf", 20, 1.2, "black")
    m.frame_gable_y(8, 3, 34, 27, 33, 8, 17)
    m.frame_gable_y(-2, 27, 20, 42, 19, 7)
    m.frame_lean(34, 5, 52, 25, 15, 7)
    m.beam((-14, 8, 0), (0, 10, 0)), m.beam((-16, 14, 0), (-8, 24, 0)), m.beam((-14, 22, 0), (-2, 13, 0))
    c = Canvas(m, 112, 84, (47, 72)).paint()
    ember = dict(r=(159, 75, 0), y=(251, 159, 75), k=(55, 7, 0))
    for x, y in ((12, 56), (31, 57), (21, 61)):
        c.stamp(x, y, ["kr", "ry"], ember, "fire")
    p = dict(WOOD, h=(107, 111, 107), y=(159, 163, 159), K=(0, 0, 0))
    c.stamp(79, 52, COAL, p)
    c.stamp(86, 50, COAL, p)
    return c, dict(smoke=(26, 37))


def healer():
    """A house with a bath behind columns, bundles of herbs below the eaves, a bed of herbs, the sign with the snake."""
    m = Model()
    walls(m, 0, 0, 26, 24, 34)
    ledge(m, 0, 0, 26, 24, 17.5)
    m.gable_y(0, 0, 26, 24, 34, 8, "tile", W, 2.5)
    walls(m, 5, 24, 26, 40, 21)
    m.gable_y(5, 24, 26, 40, 21, 7, "tile", W, 2.5)
    windows(m, True, 0, (4, 14), 22)
    windows(m, False, 0, (10,), 22)
    windows(m, True, 5, (29,), 9)
    m.on_wall(False, 0, 4, 1, 7, 16, "door")
    # the bath behind its columns
    m.box(26, 11, 0, 52, 24, 20, None, "deep", None)
    m.face([(52, 1, 4), (52, 11, 4), (52, 11, 20), (52, 1, 20)], "deep")
    m.box(26, 1, 0, 52, 11, 4, "ledge", "plinth", "ledge")
    m.face([(29, 3.4, 4.2), (50, 3.4, 4.2), (50, 10, 4.2), (29, 10, 4.2)], "water", 1.3)
    m.box(26, 1, 17, 52, 3, 20, None, "beamstone", None)
    for k in (28, 35.6, 43.2, 50.8):
        m.cylinder(k, 2.4, 4, 17.4, 1.5, "marble", n=16, weight=1.6)
    m.face([(25.8, -1, 19.5), (54, -1, 19.5), (54, 24, 27.5), (25.8, 24, 27.5)], "brown")
    # the bed of herbs along the left wall
    m.box(-6, 3, 0, 0, 21, 4, "rail", "rail", "beds")
    m.frame_gable_y(0, 0, 26, 24, 34, 8, 17.5)
    m.frame_gable_y(5, 24, 26, 40, 21, 7)
    m.frame_lean(26, 1, 52, 24, 19, 7)
    m.beam((34, -8, 0), (48, -5, 0)), m.beam((36, -10, 0), (45, -3, 0))
    c = Canvas(m, 104, 84, (46, 76)).paint()
    snake = ["yyyswyy", "yyysgyx", "ysswyyx", "ysyWsyx", "yyyWysx", "yyswsyx", "yysWyyx", "yyysyyx"]
    sign(c, 0, 37, snake, dict(w=(219, 199, 151), s=(115, 183, 63)))
    # herbs and bandages hang to dry below the ledge
    herbs = dict(a=(115, 183, 63), b=(75, 159, 43), c=(39, 135, 27), k=(7, 87, 23), t=(139, 99, 55), f=(171, 79, 67), y=(243, 235, 111),
                 w=(243, 235, 223), v=(219, 211, 199), u=(159, 147, 131), T=(91, 47, 19))
    for i in range(21):
        c.stamp(24 + i, 48 + i // 2, ["T"], herbs)
    for x, rows in ((25, ["bck", "abk", "bck", ".k."]), (29, ["wv", "wv", "wv", "wu", "w."]), (32, ["fck", "bfk", "fck", ".k."]),
                    (36, ["wv", "wv", "wu", "w."]), (39, ["yck", "byk", "yck", ".k."])):
        c.stamp(x, 49 + (x - 24) // 2, rows, herbs)
    c.stamp(61, 65, MORTAR, CLAY)
    c.stamp(67, 64, POT, CLAY)
    return c, {}


def laboratory():
    """The alchemist: a furnace with a copper still on its roof, bottles on a bench."""
    m = Model()
    walls(m, 14, 0, 44, 26, 35)
    ledge(m, 14, 0, 44, 26, 18)
    m.gable_y(14, 0, 44, 26, 35, 9, "tile", W, 2.5)
    chimney(m, 33, 17, 36, 50, 6, 4)
    walls(m, 3, 26, 26, 43, 21)
    m.gable_y(3, 26, 26, 43, 21, 7, "tile", W, 2.5)
    windows(m, True, 3, (33,), 9)
    walls(m, 0, 3, 14, 26, 14)
    m.box(-1, 2, 14, 14, 26, 17, "ledge", None, "flat")
    m.arch(True, 0, 8, 0, 13, 12.5, "bricks", .2, 1.0)
    m.arch(True, 0, 9.5, 0, 10, 10.5, "dark", .4)
    windows(m, False, 3, (4,), 6, 6, 6)
    windows(m, True, 14, (15,), 24)
    windows(m, False, 0, (18, 32), 23, 6, 7)
    m.on_wall(False, 0, 17, 1, 6, 16, "door")
    windows(m, False, 0, (34,), 9, 6, 6)
    # the bench
    m.box(27, -3.4, 0, 41, 0, 3.6, "planks", "bench", "planks")
    # the still
    x, y = 6, 18
    m.face(m.ring(x + 2, y - .5, 17.1, 5.6, 20), "gloom", 1.2)
    m.cylinder(x, y, 17, 19, 3.2, "bricks")
    m.ball(x, y, 22, 4, "copper", .85)
    m.cylinder(x, y, 24.4, 26.8, 1.5, "copper")
    m.ball(x, y, 27.6, 2.3, "copper", .85)
    m.tube([(7, 17, 28), (8.6, 14, 28.6), (10.4, 11.4, 26), (10.8, 10, 22)], .95, "copper")
    m.face(m.ring(11.5, 9, 17.1, 3.6, 20), "gloom", 1.2)
    m.ball(10.8, 9.4, 19.4, 2.7, "glass", 1)
    m.cylinder(10.8, 9.4, 21.2, 23, 1.1, "glass")
    m.frame_gable_y(14, 0, 44, 26, 35, 9, 18)
    m.frame_box(0, 3, 14, 26, 15)
    m.frame_gable_y(3, 26, 26, 43, 21, 7)
    m.beam((25, -7, 0), (39, -9, 0)), m.beam((-6, 6, 0), (-7, 20, 0))
    c = Canvas(m, 112, 88, (50, 80)).paint()
    c.stamp(35, 68, ["..r..", ".ry..", ".yyr.", "oyYyo", ".ooo."],
            dict(r=(187, 99, 19), y=(219, 127, 43), Y=(255, 219, 23), o=(159, 75, 0)), "fire")
    # bottles and a mortar on the bench
    glass = dict(w=(211, 215, 211), b=(71, 75, 83), B=(135, 139, 147), g=(23, 95, 27), G=(75, 159, 43), r=(91, 47, 19), R=(167, 131, 83), y=(147, 87, 31), Y=(195, 159, 67))
    for i, rows in ((1, ["..", "R.", "Rr", "Rr"]), (4, ["w.", "G.", "Gg", "Gg"]), (7, ["..", "B.", "Bb", "Bb"]), (10, ["w.", "Y.", "Yy", "Yy"])):
        c.stamp(80 + i, 63 - (i + 1) // 3, rows, glass)
    return c, dict(smoke=(68, 11))


# house -> how it stands: the door's threshold lies `away` pixels right of and below the place
# of the building, on the way to its flag; smoke (kind, pixel of the canvas)
HOUSES = dict(burner=(burner, 13, (2, None)), residence=(residence, 13, None), healer=(healer, 13, None), laboratory=(laboratory, 14, (1, None)))


def door_open(c, rgb):
    """The house with its door open, cut out around the door: (picture, left, top, threshold)."""
    wood = np.isin(c.what.astype(str), ("door", "door2", "greydoor", "shaft", "grate", "webgate"))
    ys, xs = np.nonzero(wood)
    x0, x1, y0, y1 = xs.min(), xs.max(), ys.min(), ys.max()
    pic = rgb.copy()
    for x in range(x0, x1 + 1):
        col = [y for y in range(y0, y1 + 1) if wood[y, x]]
        for y in col:
            k = max(col) - y
            pic[y, x] = (55, 63, 55) if k == 0 else (35, 39, 35) if k == 1 or k == 2 and x < x0 + 3 else (0, 0, 0)
    l, r, t, b = x0 - 3, x1 + 5, y0 - 3, y1 + 1
    solid = c.solid.copy()
    return pic[t:b, l:r], solid[t:b, l:r], l, t, (x0 + x1) // 2, y1 + 1


def cut(rgb, solid, alpha, node):
    """Without its empty border; and where the place of the building lies in it."""
    ys, xs = np.nonzero(solid)
    x0, x1, y0, y1 = xs.min(), xs.max() + 1, ys.min(), ys.max() + 1
    return rgba(rgb[y0:y1, x0:x1], solid[y0:y1, x0:x1], alpha), [int(node[0] - x0), int(node[1] - y0)]


def save(name, out, houses=HOUSES):
    """Every picture of a house, and in a file beside them where its place lies in each."""
    make, away, smoke = houses[name]
    c, info = make()
    door, dsolid, l, t, dx, dy = door_open(c, c.rgb)
    node = (dx - away, dy - away)
    snow, all_ = c.winter()
    wdoor = door_open(c, snow)[0]
    frame, fsolid, fshade = c.frame()
    none = np.zeros_like(c.rgb)
    sheet = dict(house=(c.rgb, c.solid, 255), shadow=(none, c.shadow(), 64), frame=(frame, fsolid, 255), frameshadow=(none, fshade, 64),
                 winter=(snow, all_, 255))
    about = {}
    for k, (rgb, solid, alpha) in sheet.items():
        pic, about[k] = cut(rgb, solid, alpha, node)
        Image.fromarray(pic).save(f"{out}/{name}-{k}.png", optimize=True)
    for k, rgb in (("door", door), ("winterdoor", wdoor)):
        Image.fromarray(rgba(rgb, dsolid)).save(f"{out}/{name}-{k}.png", optimize=True)
        about[k] = [int(node[0] - l), int(node[1] - t)]
    about["door_y"] = away
    if smoke:
        x, y = info["smoke"]
        about["smoke"] = [smoke[0], int(x - node[0]), int(y - node[1])]
    Image.fromarray(rgba(c.rgb, c.solid)).save(f"{out}/{name}.png")
    with open(f"{out}/{name}.json", "w") as f:
        json.dump(about, f)
    return about


if __name__ == "__main__":
    out = sys.argv[1]
    os.makedirs(out, exist_ok=True)
    for name in sys.argv[2:] or HOUSES:
        print(name, save(name, out))
