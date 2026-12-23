# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Twelve ornaments for each of the four peoples of The Settlers III, who have none.
blender -b --python ornaments3.py -- OUT roman|egyptian|asian|amazon house|frame [times] [samples] [numbers, as 1,5,12]"""
import os
import sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from garden3 import *
from works3 import egypt, rome, straw, yellow, green

L = -135        # looks straight at us


# ---- Romans: grey marble, red clay, laurel ----------------------------------------------------------------------------

def rome_():
    marble = flat("marble", (150, 146, 130), (206, 202, 184), (244, 242, 226), .22, detail=3, bump=.25)
    blue = flat("bluestone", (92, 104, 122), (136, 150, 168), (196, 206, 220), .22, detail=3, bump=.25)
    clay = flat("terra", (116, 40, 12), (190, 82, 34), (242, 142, 84))
    gold = shine("gold", [(176, 104, 0), (250, 188, 20), (255, 244, 140)], .36, .3)
    bronze = shine("bronze", [(60, 44, 20), (140, 104, 44), (232, 196, 110)], .4, .4)
    water = material("water", [(30, 90, 170), (90, 160, 220), (210, 240, 255)], (.3, .3, .3), rough=.25, bump=.3)
    red = flat("scarlet", (130, 4, 4), (208, 20, 14), (250, 76, 46))
    return marble, blue, clay, gold, bronze, water, red, leafage()


def eagle(at, k, mat, turn=205):
    """Spread wings, looks to its right."""
    P = ahead(at, turn)
    egg(P(0, 0, 5 * k), (2.6 * k, 2.4 * k, 4.4 * k), mat, tilt=.2)
    egg(P(1.2 * k, 0, 10 * k), 1.9 * k, mat)
    tube([P(2.4 * k, 0, 10.2 * k), P(4.4 * k, .4 * k, 9.4 * k)], [1.0 * k, .1], mat, 6)
    for s in (-1, 1):
        arm = smooth_line([P(0, s * 1.4 * k, 8.4 * k), P(.4 * k, s * 5 * k, 13 * k), P(0, s * 9.6 * k, 14.4 * k), P(-.6 * k, s * 13.4 * k, 17.4 * k)], 6)
        tube(arm, [(1.9 - 1.2 * i / len(arm)) * k for i in range(len(arm))], mat, 8)
        for i in range(8):
            t = i / 7
            f = arm[int(t * (len(arm) - 2)) + 1]
            e = f + (P(-1.4 * k, s * (1 + 3.4 * t) * k, -(10.4 - 5.2 * t) * k) - P())
            tube([f, f.lerp(e, .55) + Vector((0, 0, .5 * k)), e], [1.2 * k, 1.4 * k, .5 * k], mat, 6)
    for s in (-1, 0, 1):
        tube([P(-1 * k, s * .6 * k, 2 * k), P(-3.4 * k, s * 2 * k, -2.4 * k)], [1.2 * k, .9 * k], mat, 6)


def roman1():
    """A column with a golden eagle."""
    marble, blue, clay, gold, bronze, water, red, leaves = rome_()
    z = steps(((24, 24, 4), (18, 18, 3.4), (13, 13, 11), (15.4, 15.4, 2.4)), blue)
    for s in (0, 1):
        q = [(-7, -4.4), (-7, 4.4)] if s == 0 else [(4.4, -7), (-4.4, -7)]
        mesh("plate", [(*q[1], 9), (*q[0], 9), (*q[0], 16), (*q[1], 16)], [(0, 1, 2, 3)], bronze)
    column((0, 0, z), 5, 46, marble)
    eagle((0, 0, z + 46.6), 1.2, gold)


def roman2():
    """A bench between two laurels in pots."""
    marble, blue, clay, gold, bronze, water, red, leaves = rome_()
    P = lambda x, y, z: (x, y, z)
    for y in (-9, 9):
        box((-2, y, 0), (10, 4, 8.6), blue)
        egg((-7, y, 6), (2.0, 2.2, 2.6), marble)
    box((-2, 0, 8.6), (12, 28, 3), marble)
    box((4, 0, 11), (3, 27, 9), marble, wear=.4)
    box((4, 0, 20), (4, 29, 2.4), marble)
    tube([(4, y, 22.4 + 4 * math.cos(y / 14 * 1.5)) for y in range(-13, 14, 2)], 1.9, marble, 8)
    for y in (-24, 24):
        lathe((0, y, 0), [(3.4, 0), (4.4, 1), (5.6, 7), (6.6, 8), (6.6, 10), (5.4, 10)], clay, 20, .1)
        stick((0, y, 9), (0, y, 17), 1.2, M["brown"], n=7)
        shrub((0, y, 24), (8, 8, 8.4), leaves, 170, 2.1)


def roman3():
    """A round bed of flowers in a kerb of brick, a big jar with a laurel in its middle."""
    marble, blue, clay, gold, bronze, water, red, leaves = rome_()
    walls, tiles, ridge, brick, slate, boards_ = rome()
    bricks((0, 0), [(21.4, 0), (21.4, 4)], brick, 4, 7, 3.4)
    rock_ring(20.4, 3.6, walls[2], 26, z=3.4)
    ground(19, M["earth"], z=3)
    sun = flat("yolk", (190, 116, 0), (244, 182, 14), (255, 234, 100))
    for i in range(210):
        a, q = i * 2.4, 6 + 12.6 * math.sqrt((i + 1) / 211)
        leaf((q * math.cos(a), q * math.sin(a), 4 + rnd.random() * 3), (-.4, -.3, 1), 2.5, leaves[i % 2])
    for r, n, m, h, big in ((16, 13, red, 7.4, 3.1), (10.6, 8, sun, 8.6, 3.1)):
        for i in range(n):
            a = 2 * math.pi * (i + .25 * rnd.random()) / n
            blossom((r * math.cos(a), r * math.sin(a), h), big, m, sun if m is red else red, 6)
    z = steps(((10, 10, 9), (12, 12, 2.4)), blue)
    lathe((0, 0, z), fine([(3.6, 0), (3, 2), (7.4, 7), (8, 12), (5.6, 16), (7, 18.4)]) + [(6, 18)], clay, 26, .1)
    lathe((0, 0, z + 10), [(7.6, 0), (8.6, .3), (8.6, 1.6), (7.6, 2)], gold, 26, 0)
    shrub((0, 0, z + 25), (8.4, 8.4, 8.6), leaves, 130, 2.3)


def roman4():
    """A fountain with two bowls."""
    marble, blue, clay, gold, bronze, water, red, leaves = rome_()
    rounds(((24, 2.6),), blue)
    bricks((0, 0), [(20, 2.6), (20, 11)], [marble, blue], 4.2, 8, 3.4, filled=False)
    lathe((0, 0, 0), [(17.6, 9), (.2, 9.2)], water, 30, .3)
    lathe((0, 0, 8), fine([(4.6, 0), (3, 4), (2.6, 12), (4, 16)]), marble, 20, .1)
    lathe((0, 0, 24), fine([(3, 0), (8, 2), (11.4, 5.4)]) + [(10.4, 5.4), (.2, 5)], marble, 26, .1)
    lathe((0, 0, 24), [(10, 5.2), (.2, 5.6)], water, 24, .3)
    lathe((0, 0, 29), fine([(2.6, 0), (1.8, 5), (2.4, 9)]), marble, 16, .1)
    lathe((0, 0, 38), fine([(2, 0), (5, 1.4), (6.4, 3.6)]) + [(.2, 3.4)], marble, 20, .1)
    spray = material("spray", [(170, 210, 240), (240, 250, 255)], (.5, .5, .5), bump=0, emit=.25)
    for i in range(6):
        a = 2 * math.pi * (i + .5) / 6
        d = Vector((math.cos(a), math.sin(a), 0))
        tube([d * 6 + Vector((0, 0, 41)), d * 8.4 + Vector((0, 0, 39)), d * 9.4 + Vector((0, 0, 30))], [.7, .7, .5], spray, 5)
        if i % 2:
            tube([d * 11 + Vector((0, 0, 29)), d * 14 + Vector((0, 0, 24)), d * 15 + Vector((0, 0, 10))], [.8, .9, .7], spray, 5)
    tube([(0, 0, 41), (0, 0, 49)], [1.3, .5], spray, 6)
    egg((0, 0, 49), 1.9, spray)


def roman5():
    """What is left of a temple: two broken columns in ivy, a drum that has fallen."""
    marble, blue, clay, gold, bronze, water, red, leaves = rome_()
    box((2, 4, 0), (32, 40, 3), blue, wear=1.2)
    column((8, 14, 3), 5.6, 58, marble, taper=.94)
    for i in range(11):
        a = 2 * math.pi * i / 11
        stick((8 + 4.6 * math.cos(a), -8 + 4.6 * math.sin(a), 6), (8 + 4.6 * math.cos(a), -8 + 4.6 * math.sin(a), 24 + 6 * math.sin(a + 1)), 1.5, marble, n=7)
    box((8, -8, 3), (15, 15, 3), marble)
    lathe((8, -8, 3), [(4.8, 0), (4.8, 21)], marble, 16, 0)
    for x, y in ((-12, 2), (-15, -14)):
        for i in range(10):
            a = 2 * math.pi * i / 10
            o = Vector((x, y, 5.4))
            e = Vector((0, math.cos(a), math.sin(a))) * 4.4
            stick(o + e - Vector((4, 0, 0)), o + e + Vector((5, 1, 0)), 1.5, marble, n=7)
        egg((x - 3.4, y, 5.4), (1.4, 4.4, 4.4), marble)
    r = random.Random(2)
    for i in range(110):
        a, h = r.random() * 6.28, r.random() ** 1.5 * 50
        w = 6.2 + r.random()
        if math.sin(a * 1 + h * .16) > .1:
            leaf((8 + w * math.cos(a), 14 + w * math.sin(a), 4 + h), (math.cos(a), math.sin(a), .4), 2.1, leaves[i % 3])
    for i in range(60):
        a, h = r.random() * 6.28, r.random() * 16
        leaf((8 + 6.6 * math.cos(a), -8 + 6.6 * math.sin(a), 4 + h), (math.cos(a) - .4, math.sin(a) - .3, .4), 2.1, leaves[i % 3])


def roman6():
    """A small arch of honour with a tiled top."""
    marble, blue, clay, gold, bronze, water, red, leaves = rome_()
    walls = [marble, blue]
    tile = rome()[1:3]
    for y in (-18, 18):
        for w in shaft(-6, y - 6.5, 6, y + 6.5, 0, 32):
            back(w)
            blocks(w, walls, 5.4, 7.4, 1.6, even=.5, gap=.06)
        box((0, y, 0), (17, 17, 4), blue)
        box((0, y, 31), (15, 16, 2.6), marble, wear=.3)
        column((-8.6, y, 4), 2.6, 41, marble, 8)
    for i in range(11):
        a = math.pi * (i + .5) / 11
        o = box((0, -11.4 * math.cos(a), 33 + 11.4 * math.sin(a) - 2.8), (13.6, 3.9, 5.8), walls[i % 2], wear=.3)
        o.rotation_euler = (-(a - math.pi / 2), 0, 0)
    for i in range(12):
        y = -23 + 46 * (i + .5) / 12
        z = 34 + math.sqrt(max(0, 14 ** 2 - y * y)) if abs(y) < 14 else 33.6
        box((0, y, z), (11.6, 3.7, 46 - z), walls[(i // 2) % 2], wear=.3)
    box((-1, 0, 45.4), (17, 51, 2.8), marble, wear=.3)
    for w in shaft(-6, -23.5, 6, 23.5, 48, 57):
        back(w)
        blocks(w, walls, 4.6, 8, 1.6, even=.5, gap=.06)
    a, b = Vector((0, -26, 65)), Vector((0, 26, 65))
    for s in (-1, 1):
        tiled(a, b - a, Vector((s * 8.6, 0, -7.4)), 5 + s, 3, 13, tile[0], 1.6, (260, 60), 1.2)
    for i in range(10):
        stick(a.lerp(b, i / 10) + Vector((0, 0, .6)), a.lerp(b, (i + 1.12) / 10) + Vector((0, 0, 1)), 1.7, tile[1], 2.0, .1, 8)
    disc((-8.0, 0, 52.4), (-1, 0, .1), 3.4, gold, None, True)
    for i in range(12):
        a = 2 * math.pi * i / 12
        leaf((-8.4, 4.6 * math.cos(a), 52.4 + 4.6 * math.sin(a)), (-1, 0, .3), 1.7, gold)


def roman7():
    """Amphoras beside a big jar."""
    marble, blue, clay, gold, bronze, water, red, leaves = rome_()
    black = flat("blackclay", (18, 12, 10), (44, 32, 28), (96, 78, 68))
    pale = flat("paleclay", (150, 96, 52), (214, 156, 98), (250, 212, 158))
    ground(19, material("gravel", [(96, 86, 66), (160, 148, 120), (214, 204, 176)], (.8, .8, .8), detail=6, bump=.6), z=1)

    def jar(x, y, k, mat, lean=(0, 0), stripe=None):
        prof = fine([(1.6, 0), (3.6, 4), (6.4, 13), (6.4, 20), (3, 26), (2.0, 29), (2.2, 33), (3.2, 35)], 4)
        n, v = 24, []
        for r, h in prof:
            for i in range(n):
                a = 2 * math.pi * i / n
                v.append((x + k * (r * math.cos(a) + lean[0] * h), y + k * (r * math.sin(a) + lean[1] * h), k * h + 1))
        m = len(prof) - 1
        f = [(j * n + i, j * n + (i + 1) % n, (j + 1) * n + (i + 1) % n, (j + 1) * n + i) for j in range(m) for i in range(n)]
        o = mesh("jar", v, f, mat, True)
        if stripe:
            o.data.materials.append(stripe)
            for q in o.data.polygons:
                h = prof[q.index // n][1]
                if 14 < h < 18.5 or 9 < h < 10.4 or h > 32:
                    q.material_index = 1
        C = lambda r, h, a: Vector((x + k * (r * math.cos(a) + lean[0] * h), y + k * (r * math.sin(a) + lean[1] * h), k * h + 1))
        for a in (2.36, 5.5):
            tube(smooth_line([C(2, 32, a), C(5.6, 31.5, a), C(6.6, 27, a), C(5.6, 22.5, a)], 4), .9 * k, stripe or mat, 7)
        egg(C(0, 34.6, 0), (2.4 * k, 2.4 * k, .8 * k), M["dark"])
    jar(6, 9, 1.18, clay, (0, 0), black)
    jar(-8, 6, .95, pale, (.02, .05), clay)
    jar(6, -9, .9, black, (.05, -.02), clay)
    jar(-9, -9, .7, clay, (-.04, 0), black)


def roman8():
    """A senator of marble."""
    marble, blue, clay, gold, bronze, water, red, leaves = rome_()
    z = steps(((23, 23, 4), (16, 16, 12), (18.4, 18.4, 2.6)), blue)
    mesh("plate", [(-8.6, 4.6, 7), (-8.6, -4.6, 7), (-8.6, -4.6, 13), (-8.6, 4.6, 13)], [(0, 1, 2, 3)], bronze)
    robed((0, 0, z), 46, marble, 215, True, lambda h: tube([h + Vector((2, -2, 2)), h + Vector((-2, 2, 3))], 1.4, marble, 8))


def roman9():
    """A standard: red cloth below a wreath of gold."""
    marble, blue, clay, gold, bronze, water, red, leaves = rome_()
    z = rounds(((11, 3), (7.6, 4.4)), blue)
    stick((0, 0, z - 1), (0, 0, 74), 1.6, M["beam"], 1.3, .03)
    for h in (22, 40):
        lathe((0, 0, h), [(1.7, 0), (2.6, 1), (1.7, 2)], gold, 14, 0)
    d = Vector((-.45, .89, 0))
    stick(d * -13 + Vector((0, 0, 60)), d * 13 + Vector((0, 0, 60)), 1.4, M["beam"], cut=gold)
    for s in (-1, 1):
        egg(d * 14 * s + Vector((0, 0, 60)), 2.0, gold)
    e = Vector((-.89, -.45, 0)) * 1.8
    cloth((d * 11 + e + Vector((0, 0, 59)), d * -11 + e + Vector((0, 0, 59)), d * -10 + e * 1.7 + Vector((0, 0, 32)), d * 10 + e * 1.7 + Vector((0, 0, 32))), [red], 5, -1.6, .8)
    for h, w in ((57, 10.8), (34, 10)):
        tube([d * w + e * 1.9 + Vector((0, 0, h)), e * 2.4 + Vector((0, 0, h - .6)), d * -w + e * 1.9 + Vector((0, 0, h))], 1.0, gold, 6)
    for i in range(9):
        q = d * (i - 4) * 2.4 + e * 1.8 + Vector((0, 0, 32))
        stick(q, q - Vector((0, 0, 4)), .8, gold, .4, n=5)
    for i in range(16):
        a = 2 * math.pi * i / 16
        leaf(d * 5 * math.cos(a) + e * 2.6 + Vector((0, 0, 46 + 5 * math.sin(a))), e + Vector((0, 0, .5)), 1.8, gold)
    lathe((0, 0, 66), [(1.6, 0), (4.8, 1.6), (4.8, 3), (1.6, 4.6)], gold, 16, 0)
    tube([(0, 0, 72), (0, 0, 76), (0, 0, 83)], [1.2, 2.6, .1], bronze, 5, False)


def roman10():
    """Three cypresses behind a clipped hedge."""
    marble, blue, clay, gold, bronze, water, red, leaves = rome_()
    dark = [flat(f"cypress{i}", *c, detail=3) for i, c in enumerate((((4, 30, 10), (14, 70, 24), (52, 124, 50)), ((4, 40, 12), (24, 90, 30), (76, 150, 62))))]
    for (x, y), h in (((8, 15), 44), ((9, -1), 60), ((8, -17), 46)):
        stick((x, y, 0), (x, y, 8), 1.6, M["brown"], n=7)
        r = random.Random(h)
        core = material("shade", [(4, 20, 2), (12, 40, 6)], (1, 1, 1), bump=0)
        lathe((x, y, 5), fine([(1, 0), (5, 5), (5.2, h * .3), (2.8, h * .65), (.2, h - 14)]), core, 14, .6)
        for i in range(int(h * 5.4)):
            t = (i / (h * 5.4)) ** 1.2
            q = 6.8 * math.sin(math.pi * (.16 + .8 * t)) ** .7 * (1 - .4 * t)
            a = i * 2.4
            leaf((x + q * math.cos(a), y + q * math.sin(a), 6 + (h - 7) * t), (math.cos(a) - .3, math.sin(a) - .2, 1.2), 1.9, dark[int(r.random() * 2)])
    for w in ((-14, -9, -26, 24),):
        x0, x1, y0, y1 = w
        box(((x0 + x1) / 2, (y0 + y1) / 2, 0), (6, 50, 9.4), material("shade", [(4, 20, 2), (12, 40, 6)], (1, 1, 1), bump=0))
        r = random.Random(3)
        for i in range(330):
            u, v = r.random(), r.random()
            k = i % 5
            p, n = (((x0 - 1, y0 + (y1 - y0) * u, 1 + 9 * v), (-1, 0, .3)) if k < 2 else ((x0 + 7 * v - 1, y0 + (y1 - y0) * u, 10), (0, 0, 1)) if k < 4 else ((x0 + 7 * u - 1, y0 - 1, 1 + 9 * v), (0, -1, .3)))
            leaf(p, Vector(n) + Vector((r.random() * .8 - .4, r.random() * .8 - .4, .3)), 1.9, leaves[i % 3])
    for y in (-29, 27):
        steps(((8, 8, 11), (9.6, 9.6, 2)), marble, (-11.5, y))
        egg((-11.5, y, 16.4), 3.8, marble)


def roman11():
    """A sundial: rings of gold like a globe, an arrow through them, on a short column."""
    marble, blue, clay, gold, bronze, water, red, leaves = rome_()
    walls, tiles, ridge, brick, slate, boards_ = rome()
    bricks((0, 0), [(20, 0), (20, 4)], walls, 4, 8, 3)
    lathe((0, 0, 3.6), [(20.4, 0), (20.8, .4), (20.4, 1.6), (.2, 1.7)], marble, 36, .15)
    for i in range(12):
        a = 2 * math.pi * i / 12
        box((17 * math.cos(a), 17 * math.sin(a), 5.2), (4.4, 2, .9), [red, bronze][i % 3 > 0], a, wear=0)
    z = steps(((13, 13, 3.4),), blue, z=5)
    column((0, 0, z), 4.4, 21, marble, 11)
    c = Vector((0, 0, z + 33))
    turn = lambda a, t, w: Vector((math.cos(a) * math.cos(w) - math.sin(a) * math.cos(t) * math.sin(w), math.cos(a) * math.sin(w) + math.sin(a) * math.cos(t) * math.cos(w), math.sin(a) * math.sin(t)))
    for r, t, w, m, k in ((12, 1.5708, .15, gold, 1.25), (11.4, 1.5708, 1.9, bronze, 1.1), (12.4, .62, 2.36, gold, 1.5)):
        tube([c + turn(2 * math.pi * i / 32, t, w) * r for i in range(33)], k, m, 7)
    tube([c + Vector((0, 0, -13.4)), c + Vector((0, 0, -9.6))], [2.6, 1.6], gold, 10)
    d = Vector((-.5, .32, .8)).normalized()
    stick(c - d * 17, c + d * 15, .95, M["iron"], n=7)
    u = d.cross(Vector((0, 0, 1))).normalized()
    v = d.cross(u)
    tube([c + d * 14, c + d * 19.6], [2.9, .1], gold, 8)
    for e in (u, v, -u, -v):
        mesh("vane", [c - d * 17, c - d * 12, c - d * 14.6 + e * 4, c - d * 19 + e * 4], [(0, 1, 2, 3)], red)
    egg(c, 3.2, blue)


def roman12():
    """An arbour: a small roof of clay tiles on four posts, a bench of marble in it, roses that climb."""
    marble, blue, clay, gold, bronze, water, red, leaves = rome_()
    walls, tiles, ridge, brick, slate, boards_ = rome()
    for w in shaft(-18, -18, 18, 18, 0, 4):
        blocks(w, walls, 4, 8, 3, even=.5, gap=.06)
    mesh("floor", [(-17, -17, 3.6), (17, -17, 3.6), (17, 17, 3.6), (-17, 17, 3.6)], [(0, 1, 2, 3)], walls[2])
    for x in (-13.6, 13.6):
        for y in (-13.6, 13.6):
            box((x, y, 3.4), (7, 7, 5), walls[2], wear=.3)
            beam((x, y, 8), (x, y, 38), 3.8, M["beam"])
    for k in (-13.6, 13.6):
        beam((k, -17, 37), (k, 17, 37), 3.6, M["plank"])
        beam((-17, k, 37), (17, k, 37), 3.6, M["plank"])
    tiled_pavilion((0, 0, 0), 19, 39, 63, 2, 6, 3.6, tiles, ridge, M["plank"], .6, 0, 4, horns=False)
    egg((0, 0, 65.4), (2.8, 2.8, 3.2), gold)
    box((4, 0, 8), (8, 21, 2.6), marble)
    box((8.6, 0, 9), (2.4, 21, 10), marble)
    for y in (-8, 8):
        box((4, y, 3.6), (6, 3, 4.8), blue)
    r = random.Random(5)
    for (x, y), turns in (((-13.6, 13.6), 1), ((13.6, -13.6), 0)):
        for i in range(95):
            h = 4 + 34 * r.random()
            a = r.random() * 6.283
            q = 3.4 + 1.4 * r.random() + (2.4 if h < 12 else 0)
            leaf((x + q * math.cos(a), y + q * math.sin(a), h), (math.cos(a) - .2, math.sin(a) - .2, .7), 2.4, leaves[i % 2])
        for i in range(8):
            a = math.pi * (.95 + .7 * r.random())
            blossom((x + 5.2 * math.cos(a), y + 5.2 * math.sin(a), 7 + 3.9 * i), 2.9, red, gold, 6, (math.cos(a), math.sin(a), .5))


# ---- Egyptians: golden stone, blue and gold bands, black basalt --------------------------------------------------------

def nile():
    mats, trim, teeth = egypt()
    gold = shine("gold", [(176, 104, 0), (250, 188, 20), (255, 244, 140)], .36, .3)
    blue = flat("lapis", (8, 30, 110), (24, 72, 176), (90, 150, 236))
    teal = flat("faience", (0, 70, 76), (20, 140, 140), (110, 214, 196))
    ruby = flat("ruby", (130, 10, 4), (206, 34, 12), (250, 100, 60))
    black = flat("basalt", (12, 14, 18), (40, 44, 52), (120, 130, 146), .3, rough=.4)
    sand = flat("sand", (136, 78, 14), (212, 144, 44), (254, 208, 112), .3)
    water = material("water", [(20, 80, 140), (70, 150, 204), (190, 232, 250)], (.25, .25, .25), rough=.25, bump=.3)
    return mats, trim, gold, blue, teal, ruby, black, sand, water, leafage()


def hoops(at, r, z, colors, h=1.6):
    """Painted rings on a round thing."""
    for i, c in enumerate(colors):
        lathe((at[0], at[1], z + i * h), [(r - .5, 0), (r, .1), (r, h - .1), (r - .5, h)], c, 26, 0)


def glyphs(wall, rows, columns, mat, size=1.5, seed=1, colors=None):
    """Little signs in lines on a wall."""
    r = random.Random(seed)
    at = pane(*wall)
    n = (at(1, 0) - at(0, 0)).cross(at(0, 1) - at(0, 0)).normalized()
    for j in range(rows):
        for i in range(columns):
            p = at((i + .5) / columns + (r.random() - .5) * .04, (j + .5) / rows) + n * .4
            u, v = (at(1, 0) - at(0, 0)).normalized() * size, Vector((0, 0, size))
            q = colors[(i + j) % len(colors)] if colors else mat
            k = r.randrange(4)
            shape = ([-u - v, u - v, u * .2 + v], [-u * .5 - v, u * .5 - v, u * .5 + v, -u * .5 + v], [-u - v * .3, u - v * .3, u + v * .4, -u + v * .4], [-v, u, v, -u])[k]
            mesh("glyph", [p + w for w in shape], [tuple(range(len(shape)))], q)


def egyptian1():
    """An obelisk with a golden point."""
    mats, trim, gold, blue, teal, ruby, black, sand, water, leaves = nile()
    z = steps(((26, 26, 4), (20, 20, 4)), mats[2])
    z = steps(((15, 15, 8), (17, 17, 2.4)), sand, z=z)
    for w in shaft(-6, -6, 6, 6, z, z + 58, 2.2):
        mesh("side", w, [(0, 1, 2, 3)], sand)
    for n, w in enumerate(shaft(-6, -6, 6, 6, z + 3, z + 55, 2.0)[:2]):
        q = [Vector(p) for p in w]
        m = lambda t, k: q[0].lerp(q[3], t).lerp(q[1].lerp(q[2], t), k)
        glyphs((m(0, .2), m(0, .8), m(1, .8), m(1, .2)), 13, 2, M["dark"], 1.35, 3 + n)
    t = z + 58
    mesh("point", [(-3.9, -3.9, t), (3.9, -3.9, t), (3.9, 3.9, t), (-3.9, 3.9, t), (0, 0, t + 10)], [(0, 1, 4), (1, 2, 4), (2, 3, 4), (3, 0, 4)], gold)
    for x, y in ((-11, -11), (-11, 11), (11, -11)):
        box((x, y, 4), (3.6, 3.6, 5), trim, wear=.2)


def egyptian2():
    """A cat of bronze with a collar of blue and gold."""
    mats, trim, gold, blue, teal, ruby, black, sand, water, leaves = nile()
    black = flat("catbronze", (92, 48, 2), (188, 120, 22), (252, 206, 104), .3, rough=.45)
    z = steps(((27, 21, 3.4), (22, 16, 9)), mats[2])
    for n, w in enumerate(shaft(-11, -8, 11, 8, 4.4, 11.4)[:2]):
        glyphs(w, 1, 6 if n else 4, blue, 1.8, n, [blue, ruby, teal])
    z = steps(((24, 18, 2),), trim, z=z)
    P = ahead((0, 0, z), 185)
    swell([P(-5, 0, 0), P(-4.6, 0, 8), P(-2, 0, 17), P(1.2, 0, 25)], [6.4, 7.4, 5.4, 3.0], black)
    for s in (-1, 1):
        swell([P(1.4, s * 2.4, 21), P(5, s * 2.6, 11), P(5.4, s * 2.6, 1)], [2.6, 2.1, 1.7], black)
        egg(P(6.8, s * 2.6, 1.3), (2.6, 1.8, 1.4), black)
        egg(P(-4, s * 5.4, 5), (6, 3, 5.4), black)
        tube([P(2.2, s * 2.4, 32), P(1.8, s * 3.6, 36), P(1.6, s * 4, 39.4)], [2.0, 1.5, .1], black, 6)
        egg(P(6.6, s * 1.6, 31.4), .8, teal)
    egg(P(2.8, 0, 30), (4.6, 4.3, 4.2), black)
    egg(P(6.4, 0, 28.6), (2.2, 2.2, 1.7), black)
    for k, q in enumerate((gold, blue, gold)):
        tube([P(1.6 + 4.6 * math.cos(a) + k * .7, 4.6 * math.sin(a), 25.4 - 1.6 * k + -1.4 * math.cos(a)) for a in [i * .3927 for i in range(17)]], 1.1, q, 6)
    swell([P(-10, 0, 1.4), P(-9, 8, 1.4), P(-1, 10, 1.4), P(6, 8, 1.4)], [1.8, 1.7, 1.5, 1.0], black)


def egyptian3():
    """A pond with lotus."""
    mats, trim, gold, blue, teal, ruby, black, sand, water, leaves = nile()
    leaves = [flat(f"olive{i}", *c) for i, c in enumerate((((30, 44, 4), (78, 98, 14), (156, 170, 48)), ((20, 34, 4), (56, 78, 12), (116, 136, 32)), ((54, 56, 6), (116, 118, 20), (188, 184, 60))))]
    water = material("pond", [(10, 52, 66), (34, 104, 120), (120, 184, 180)], (.25, .25, .25), rough=.25, bump=.3)
    for q, h, m, k in ((23, 3, mats[2], 0), (20, 8.4, mats[0], 1)):
        for w in shaft(-q, -q, q, q, 0, h):
            blocks(w, m, 4.2, 8, 3.4, even=.5, gap=.06)
    for x, y, sx, sy in ((-20, 0, 5, 44), (20, 0, 5, 44), (0, -20, 44, 5), (0, 20, 44, 5)):
        box((x, y, 8.2), (sx, sy, 2.4), trim, wear=.3)
    for x, y in ((-20, -20), (20, -20), (-20, 20), (20, 20)):
        box((x, y, 8), (7, 7, 5), trim, wear=.3)
    mesh("water", [(-18, -18, 7.4), (18, -18, 7.4), (18, 18, 7.4), (-18, 18, 7.4)], [(0, 1, 2, 3)], water)
    pink, white = flat("lotus", (190, 84, 30), (244, 150, 70), (255, 220, 160)), flat("petalwhite", (186, 160, 116), (238, 218, 176), (255, 248, 222))
    r = random.Random(8)
    for i in range(13):
        x, y = r.random() * 30 - 15, r.random() * 30 - 15
        lathe((x, y, 7.6), [(3.2 + r.random(), 0), (2.6, .5), (.1, .3)], leaves[i % 3], 11, .8)
    for x, y, k, h in ((-8, -7, white, 4), (7, 3, pink, 6), (-8, 9, white, 5)):
        stick((x, y, 7), (x, y, 8 + h), .8, leaves[0], n=6)
        for ring, n, q, t in ((0, 7, 3.6, .5), (1, 6, 2.6, .9), (2, 4, 1.4, 1.3)):
            for i in range(n):
                a = 2 * math.pi * (i + .5 * ring) / n
                d = Vector((math.cos(a), math.sin(a), 0))
                o = Vector((x, y, 8 + h))
                tube([o, o + d * q * .6 + Vector((0, 0, 1.4 * t)), o + d * q + Vector((0, 0, 4 * t))], [.6, 1.3, .1], k, 5)
        egg((x, y, 9.6 + h), 1.1, gold)


def egyptian4():
    """A date palm in a ring of stones."""
    mats, trim, gold, blue, teal, ruby, black, sand, water, leaves = nile()
    leaves = [flat(f"olive{i}", *c) for i, c in enumerate((((30, 44, 4), (78, 98, 14), (156, 170, 48)), ((20, 34, 4), (56, 78, 12), (116, 136, 32)), ((54, 56, 6), (116, 118, 20), (188, 184, 60))))]
    bricks((0, 0), [(18, 0), (17.6, 3)], [mats[2]], 5, 8, 4, filled=False)
    bricks((0, 0), [(15.6, 2), (14.8, 10)], mats[0], 4, 7, 3.4, filled=False)
    hoop((0, 0), 15.8, 10.4, 1.3, trim, 30)
    hoop((0, 0), 16.2, 8.2, 1.1, ruby, 30)
    hoop((0, 0), 16.4, 6.2, 1.1, blue, 30)
    ground(12.6, M["earth"], z=8.4)
    bark = flat("palmbark", (84, 44, 6), (166, 100, 28), (232, 164, 72))
    line = smooth_line([(0, 0, 6), (2, -1.6, 24), (.6, 0, 43), (-3, 2, 60)], 7)
    for i, (a, b) in enumerate(zip(line, line[1:])):
        w = 4.1 - 1.4 * i / len(line)
        tube([a, b + (b - a) * .1], [w * .82, w * 1.16], bark, 9, False)
    top = line[-1]
    for i in range(15):
        a = i * 2.4
        up = .75 if i < 5 else .25 if i < 10 else -.1
        frond(top, (math.cos(a), math.sin(a), 0), 20 + 3 * math.sin(i * 1.9), leaves[(i * 2) % 3], .95 - up * .4, 5.2, 11)
    date = flat("dates", (110, 40, 4), (190, 86, 14), (246, 160, 60))
    r = random.Random(4)
    for a in (3.6, 4.6, 2.7):
        o = top + Vector((math.cos(a) * 3.6, math.sin(a) * 3.6, -4.4))
        for i in range(16):
            egg(o + Vector((r.random() * 4 - 2, r.random() * 4 - 2, -r.random() * 7)), 1.1, date)
    for i in range(16):
        a = i * 2.4
        leaf((9 * math.cos(a), 9 * math.sin(a), 10), (math.cos(a) * .4 - .3, math.sin(a) * .4 - .3, 1), 2.4, leaves[i % 3])


def egyptian5():
    """A small sphinx on a plinth."""
    mats, trim, gold, blue, teal, ruby, black, sand, water, leaves = nile()
    box((4, 0, 0), (56, 25, 3), mats[2])
    for n, w in enumerate(shaft(-20, -9.6, 28, 9.6, 3, 11)):
        back(w, sand)
        blocks(w, mats[0], 4, 8, 1.4, even=.5, gap=.06)
    box((4, 0, 11), (51, 22, 2.2), trim)
    P = ahead((2, 0, 13), 180)
    swell([P(-20, 0, 6), P(-10, 0, 7.4), P(2, 0, 8.6), P(7, 0, 10)], [6, 7, 6.6, 5], sand, 5, 14)
    for s in (-1, 1):
        egg(P(-15, s * 5.6, 5), (7.6, 3.6, 5.6), sand)
        tube([P(-13, s * 7, 1.8), P(-4, s * 7.4, 1.8)], [1.9, 1.5], sand, 8)
        tube([P(6, s * 4, 5), P(9, s * 4.4, 2), P(21, s * 4.4, 2)], [3, 2.3, 2.0], sand, 8)
        egg(P(21, s * 4.4, 2), (2.8, 2.4, 2.0), sand)
    # the head with its striped cloth
    egg(P(9, 0, 21), (4.2, 3.9, 4.8), sand)
    for i in range(9):
        t = i / 8
        w = 5.2 + 3.4 * math.sin(math.pi * (.2 + .55 * t)) - 1.2 * (t > .9)
        z = 26.4 - 17 * t
        q = blue if i % 2 else gold
        tube([P(9.4 - 1.4 * t, s * w * u, z - .8 * abs(u)) for s, u in ((-1, 1), (-1, .8))] + [P(5 - t, 0, z)] + [P(9.4 - 1.4 * t, s * w * u, z - .8 * abs(u)) for s, u in ((1, .8), (1, 1))], 1.35, q, 7)
    egg(P(7, 0, 24.4), (4.8, 4.8, 3.4), gold)
    tube([P(11.4, -4, 24.6), P(13.2, 0, 25.2), P(11.4, 4, 24.6)], 1.1, blue, 6)
    tube([P(13, 0, 25), P(14.6, 0, 27.4), P(13.4, 0, 29)], [.9, .8, .5], gold, 6)
    tube([P(12, 0, 17), P(12.8, 0, 13)], [1.2, .9], gold, 6)
    for s in (-1, 1):
        egg(P(12.8, s * 1.7, 21.8), (.5, .8, .5), black)
    swell([P(-24, 0, 6), P(-28, 3, 3), P(-24, 9, 1.6), P(-14, 11, 1.6)], [1.4, 1.3, 1.2, 1.5], sand)


def egyptian6():
    """A small gate between two leaning towers."""
    mats, trim, gold, blue, teal, ruby, black, sand, water, leaves = nile()
    band_ = teals_()
    for y in (-17, 17):
        W = 15
        for n, w in enumerate(shaft(-W / 2, y - W / 2, W / 2, y + W / 2, 0, 44, 2.6)):
            back(w, mats[3])
            blocks(w, mats[0], 5.6, 8, 1.6, even=.5, gap=.06)
        box((0, y, 0), (20, 20, 3), mats[2])
        for h, w, m, k in ((36, 12.6, None, 0), (42, 13.4, trim, 4), (46, 10, sand, 1)):
            if m is None:
                for s, (dx, dy) in enumerate(((-1, 0), (0, -1), (1, 0), (0, 1))):
                    for i in range(4):
                        o = (i - 1.5) * w / 4
                        box((dx * w / 2 + (o if dx == 0 else 0), y + dy * w / 2 + (o if dy == 0 else 0), h), (1.6 if dx else w / 4 - .3, 1.6 if dy else w / 4 - .3, 5.4), band_[(i + s) % 3], wear=.1)
            else:
                box((0, y, h), (w, w, max(k, 1.4)), m, wear=.2)
        for x, q in ((-5.4, -5.4), (5.4, -5.4), (-5.4, 5.4), (5.4, 5.4)):
            box((x, y + q, 45.6), (3.4, 3.4, 3.4), trim, wear=.2)
    box((0, 0, 28), (9, 26, 6), sand, wear=.3)
    box((0, 0, 34), (11.4, 27, 2.6), trim, wear=.2)
    disc((-5.2, 0, 31), (-1, 0, .1), 3.6, ruby, gold, False)
    for s in (-1, 1):
        for i in range(4):
            tube([(-5.2, s * 3, 32.6 - i * 1.1), (-5.4, s * (11.4 - i * 1.4), 33 - i * 1.5)], [.8, .7], (teal, gold, blue, gold)[i], 5)
    box((-2, 0, 0), (24, 17, 1), mats[1], wear=.2)


def teals_():
    from works3 import teals
    return teals()


def egyptian7():
    """A painted column that opens like a flower."""
    mats, trim, gold, blue, teal, ruby, black, sand, water, leaves = nile()
    z = rounds(((13, 3.4), (9.4, 3.4)), mats[2])
    lathe((0, 0, z), fine([(4.6, 0), (5.8, 5), (5.4, 20), (4.6, 44)]), sand, 24, .15)
    hoops((0, 0), 6.0, z + 5, (ruby, trim, blue, trim), 1.7)
    hoops((0, 0), 5.6, z + 22, (teal, trim, ruby), 1.7)
    hoops((0, 0), 5.0, z + 36, (blue, trim, teal, trim, ruby), 1.6)
    n = 16
    for i in range(n):
        a = 2 * math.pi * i / n
        d = Vector((math.cos(a), math.sin(a), 0))
        o = Vector((0, 0, z + 44))
        tube([o + d * 3.4, o + d * 5 + Vector((0, 0, 5)), o + d * 8.6 + Vector((0, 0, 10)), o + d * 11.4 + Vector((0, 0, 12))], [1.0, 1.3, 1.7, 1.1], (leaves[2], trim, teal, trim)[i % 4], 7)
    lathe((0, 0, z + 44), [(3.4, 0), (5, 5), (8.6, 10.4), (.2, 11)], blue, 20, 0)
    box((0, 0, z + 53), (9, 9, 4), sand, wear=.2)
    box((0, 0, z + 57), (12, 12, 2), trim, wear=.2)


def egyptian8():
    """Four jars of alabaster, each with another head."""
    mats, trim, gold, blue, teal, ruby, black, sand, water, leaves = nile()
    white = flat("alabaster", (150, 130, 98), (222, 204, 168), (255, 248, 226), .25)
    for w, h, m in ((13, 3, mats[2]),):
        box((0, 0, 0), (w + 5, 62, h), m)
    for n, w in enumerate(shaft(-5.6, -28, 5.6, 28, 3, 11)):
        back(w, sand)
        blocks(w, mats[0], 4, 8, 1.4, even=.5, gap=.06)
    box((0, 0, 11), (15, 60, 2), trim)
    for i, y in enumerate((-21, -7, 7, 21)):
        lathe((0, y, 13), fine([(3.2, 0), (4.4, 4), (5.6, 11), (5.0, 15), (3.6, 17)]), white, 22, .1)
        glyphs(((-5.8, y + 2, 16), (-5.8, y - 2, 16), (-6, y - 2, 26), (-6, y + 2, 26)), 3, 1, blue, 1.4, i)
        hoops((0, y), 4.6, 28.6, (gold,), 1.5)
        P = ahead((0, y, 30), 195)
        k = (gold, black, sand, teal)[i]
        egg(P(0, 0, 3.4), (3.6, 3.4, 3.8), k)
        if i == 0:                       # a falcon
            tube([P(3, 0, 4), P(5, 0, 3), P(5, 0, 1.4)], [1.3, .9, .1], black, 6)
        elif i == 1:                     # a jackal
            tube([P(2, 0, 3.4), P(7, 0, 2.2)], [1.9, .8], k, 7)
            for s in (-1, 1):
                tube([P(-.4, s * 1.7, 5.6), P(-.6, s * 2.2, 11)], [1.4, .1], k, 5)
        elif i == 2:                     # a man
            tube([P(.6, -3.6, 3), P(-1, -2.6, 6.8), P(-1, 2.6, 6.8), P(.6, 3.6, 3)], 1.5, blue, 7)
            tube([P(2.6, 0, .8), P(3, 0, -1.6)], [.9, .6], blue, 6)
        else:                            # an ape
            egg(P(3, 0, 2.6), (2.2, 1.9, 1.7), sand)
            for s in (-1, 1):
                egg(P(0, s * 3.4, 4), (1, 1, 1.4), sand)
        for s in (-1, 1):
            egg(P(3.1, s * 1.5, 4.4), .6, M["dark"] if i != 1 else gold)


def egyptian9():
    """A golden scarab with a breast of blue that rolls the sun."""
    mats, trim, gold, blue, teal, ruby, black, sand, water, leaves = nile()
    z = steps(((34, 30, 3.4),), mats[2])
    for n, w in enumerate(shaft(-13, -11, 13, 11, z, z + 9)):
        back(w, sand)
        blocks(w, mats[0], 4.5, 8, 1.4, even=.5, gap=.06)
    z = steps(((30, 26, 2.4),), trim, z=z + 9)
    P = ahead((4, 0, z), 180)
    for s in (-1, 1):
        egg(P(-4, s * 3.4, 6), (11, 6.4, 7.4), trim)
        for i, (f, g) in enumerate(((8, 14), (-2, 3), (-10, -14))):
            tube([P(f - 2, s * 6, 4), P((f + g) / 2, s * 12, 5), P(g, s * 12.6, .8)], [1.6, 1.3, .9], trim, 6)
    egg(P(7, 0, 5.6), (4.6, 7.6, 5.4), blue)
    egg(P(11.6, 0, 4.6), (2.8, 4.6, 3), trim)
    tube([P(-14.6, 0, 7), P(-8, 0, 13.4), P(0, 0, 14.4), P(4, 0, 11.6)], [.9, 1.2, 1.2, .9], blue, 6)
    tube([P(3.6, -8, 5), P(3.8, 0, 12), P(3.6, 8, 5)], .9, gold, 6)
    egg(P(18, 0, 12), 7.4, shine("sun", [(190, 74, 0), (246, 146, 10), (255, 220, 100)], .4, .2), rough=.02)
    for s in (-1, 1):
        tube([P(11, s * 4, 5), P(14, s * 7, 10), P(17, s * 6.6, 14)], [1.4, 1.2, .8], trim, 6)


def egyptian10():
    """A bowl of fire on three golden legs."""
    mats, trim, gold, blue, teal, ruby, black, sand, water, leaves = nile()
    z = rounds(((17, 3), (13, 3)), mats[2])
    for i in range(3):
        a = 2 * math.pi * i / 3 + 3.6
        d = Vector((math.cos(a), math.sin(a), 0))
        swell([d * 10.6 + Vector((0, 0, z + 1)), d * 7 + Vector((0, 0, z + 9)), d * 5 + Vector((0, 0, z + 18)), d * 9.4 + Vector((0, 0, z + 30))], [1.5, 1.4, 1.7, 1.9], gold)
        egg(d * 11.6 + Vector((0, 0, z + 1.2)), (2.4, 2.4, 1.5), gold)
        egg(d * 10.6 + Vector((0, 0, z + 31)), 2.4, gold)
    lathe((0, 0, z + 12), [(6.4, 0), (7, .6), (6.4, 1.6)], blue, 24, 0)
    lathe((0, 0, z + 24), fine([(2, 0), (6.6, 1.4), (10.4, 5), (11.6, 9)]) + [(10.2, 9), (.2, 7.4)], black, 28, .1)
    hoops((0, 0), 11.9, z + 29.6, (gold, teal, gold), 1.4)
    for i in range(16):
        a, q = i * 2.4, 7.6 * math.sqrt(i / 16)
        stone((q * math.cos(a), q * math.sin(a), z + 32.4), 1.9, black if i % 3 else ruby)
    flame((-.6, -.4, z + 33), 1.5)


def egyptian11():
    """A tablet with a round top: pictures below a winged sun."""
    mats, trim, gold, blue, teal, ruby, black, sand, water, leaves = nile()
    pale = flat("limestone", (150, 116, 70), (218, 184, 128), (254, 236, 194), .3)
    z = steps(((16, 44, 3.4), (12, 38, 4)), mats[2])
    z = steps(((9, 34, 3),), trim, z=z)
    line = [(-14, 0), (14, 0), (14, 36)] + [(14 * math.cos(a), 36 + 12 * math.sin(a)) for a in [math.pi * i / 10 for i in range(1, 10)]] + [(-14, 36)]
    v = [(x, y, z + h) for x in (-3, 3.4) for y, h in line]
    n = len(line)
    mesh("tablet", v, [tuple(range(n))[::-1], tuple(range(n, 2 * n))] + [(i, (i + 1) % n, n + (i + 1) % n, n + i) for i in range(n)], pale)
    curve([(-3.4, y, z + h) for y, h in line[1:] + line[:1]], 1.2, gold, 6)
    disc((-4, 0, z + 40), (-1, 0, .06), 3.6, ruby, gold, False)
    for s in (-1, 1):
        for i in range(5):
            tube([(-3.8, s * 3.4, z + 41 - i), (-3.8, s * (12 - i * 1.5), z + 41.6 - i * 1.8)], [.9, .7], (blue, gold, teal, gold, blue)[i], 5)
    glyphs(((-3.3, 12, z + 2), (-3.3, -12, z + 2), (-3.3, -12, z + 17), (-3.3, 12, z + 17)), 3, 6, black, 1.6, 5, [black, blue, ruby])
    stick((-3.6, 12.4, z + 18.6), (-3.6, -12.4, z + 18.6), .7, blue, n=5)
    for y, c, k in ((8, ruby, 1), (0, teal, -1), (-8, blue, -1)):
        # three people in a row: gown, breast, head, arm
        for shape, m in (([(-2.6, 0), (2.6, 0), (1.2, 7), (-1.2, 7)], c), ([(-1.4, 7), (1.4, 7), (2.4, 11), (-2.4, 11)], mats[3]), ([(-1.2, 11.4), (1.2, 11.4), (1.4, 14.6), (-1.4, 14.6)], black)):
            mesh("figure", [(-3.7, y + a, z + 20 + b * .95) for a, b in shape][::-1], [tuple(range(4))], m)
        tube([(-3.9, y + 2 * k, z + 30), (-3.9, y + 5 * k, z + 32)], [.8, .6], mats[3], 5)


def egyptian12():
    """A seat below a striped cloth."""
    mats, trim, gold, blue, teal, ruby, black, sand, water, leaves = nile()
    blue_, blue = blue, ruby
    white = flat("linen", (150, 100, 20), (228, 170, 56), (255, 224, 134), .3)
    for w, h in ((22, 3),):
        for q in shaft(-w, -w, w, w, 0, h):
            blocks(q, mats[2], 3, 8, 2, even=.5, gap=.06)
    mesh("floor", [(-22, -22, 3), (22, -22, 3), (22, 22, 3), (-22, 22, 3)], [(0, 1, 2, 3)], mats[1])
    H = 48
    for x, y, h in ((-18, -18, H - 5), (-18, 18, H - 5), (18, 18, H + 5), (18, -18, H + 5)):
        stick((x, y, 3), (x, y, h), 1.9, M["plank"], 1.7, .02)
        for t in (10, 20, 30):
            lathe((x, y, t), [(1.8, 0), (2.5, .3), (2.5, 1.6), (1.8, 2)], blue_, 12, 0)
        egg((x, y, h + 1.6), 2.4, gold)
    a, b, c, d = (-19, 19, H - 5), (-19, -19, H - 5), (19, -19, H + 5), (19, 19, H + 5)
    cloth((a, b, c, d), [blue, white], 8, 2.6, .5)
    for i in range(8):
        y = 19 - 38 * (i + .5) / 8
        w = 38 / 16
        mesh("fringe", [(-19.4, y + w, H - 5), (-19.4, y - w, H - 5), (-19.8, y - w, H - 10), (-19.8, y, H - 12.4), (-19.8, y + w, H - 10)], [(0, 1, 2, 3, 4)], blue if i % 2 == 0 else white)
        x = -19 + 38 * (i + .5) / 8
        z = H - 5 + 10 * (x + 19) / 38
        mesh("fringe", [(x - w, -19.4, z - 1), (x + w, -19.4, z + 1), (x + w, -19.8, z - 4.4), (x, -19.8, z - 6.8), (x - w, -19.8, z - 5.6)], [(0, 1, 2, 3, 4)], ruby if i % 2 else white)
    box((4, 0, 3), (13, 24, 7), sand)
    box((4, 0, 10), (12, 22, 2.6), blue_, wear=1)
    box((10, 0, 10), (4, 24, 12), trim, wear=.3)
    for y in (-13, 13):
        box((3, y, 3), (14, 3.4, 13), trim, wear=.3)
    for y in (-6, 6):
        egg((3, y, 14), (3.4, 3.8, 2.4), blue_ if y < 0 else teal)


# ---- Asians: red lacquer, golden tips, green tiles, pale stone -----------------------------------------------------------

def jade():
    wood = material("lacquer", [(70, 12, 6), (142, 40, 22), (206, 84, 48)], (.5, .5, .1), detail=5, bump=.4)
    gold = shine("gold", [(176, 96, 0), (246, 174, 14), (255, 238, 120)], .4, .25)
    tile = straw_colors("jadetile", [(6, 26, 14), (22, 78, 40), (66, 140, 74), (168, 212, 142)], (.5, .5, .5), .85, 3)
    pale = [flat(f"granite{i}", *c, .6, detail=6, bump=.55) for i, c in enumerate((((84, 80, 72), (158, 152, 138), (232, 226, 210)), ((64, 64, 58), (126, 124, 112), (196, 192, 178))))]
    white = flat("paper", (178, 164, 132), (236, 226, 200), (255, 254, 244), .4)
    bamboo = material("bamboo", [(116, 96, 16), (196, 170, 50), (244, 226, 122)], (.5, .5, .1), detail=4, bump=.3)
    moss = flat("moss", (26, 50, 8), (66, 100, 20), (128, 160, 52))
    bronze = flat("bronze", (20, 34, 24), (66, 84, 54), (170, 172, 110), .3, rough=.42, metal=.35)
    return wood, gold, tile, pale, white, bamboo, moss, bronze, leafage()


def roof4(at, half, z, rise, tile, hip, trim, rows=4, flat_=2.0, turnup=4.0, seed=2):
    tiled_pavilion((at[0], at[1], 0), half, z, z + rise, flat_, rows, 3.6, tile, hip, trim, rise * .16, turnup, seed)


def asian1():
    """A lantern of stone with a light in it below a small roof of green tiles."""
    wood, gold, tile, pale, white, bamboo, moss, bronze, leaves = jade()
    z = steps(((27, 27, 3.4), (20, 20, 3.4)), pale[0])
    lathe((0, 0, z), fine([(7, 0), (4.8, 3), (4.4, 10), (6, 13)]), pale[0], 16, .2)
    lathe((0, 0, z + 5), [(4.6, 0), (5.8, .3), (5.8, 1.8), (4.6, 2)], gold, 18, 0)
    z += 13
    box((0, 0, z), (20, 20, 3.4), wood, wear=.2)
    z += 3.4
    glow = material("lamp", [(255, 160, 16), (255, 236, 126)], (.4, .4, .4), bump=0, emit=.9)
    box((0, 0, z), (14, 14, 22), glow, wear=0)
    for x, y in ((-8, -8), (8, -8), (-8, 8), (8, 8)):
        box((x, y, z), (3, 3, 22.4), wood, wear=.1)
    for t in (-2.6, 2.6):
        box((-7.4, t, z), (1, 1, 22), wood, wear=0)
        box((t, -7.4, z), (1, 1, 22), wood, wear=0)
    for h in (5, 11):
        box((-7.4, 0, z + h), (1, 15, 1), wood, wear=0)
        box((0, -7.4, z + h), (15, 1, 1), wood, wear=0)
    roof4((0, 0), 12, z + 23, 12, tile, wood, gold, 3, 1.6, 3)
    tube([(0, 0, z + 34), (0, 0, z + 37.6), (0, 0, z + 39.4), (0, 0, z + 44)], [2.4, 1.3, 2.2, .1], gold, 10)
    for x, y, a in ((-17, 6, 5), (9, -17, 6)):
        boulder((x, y, 1.6), (a, a, a * .8), pale[1], a)
        shrub((x - 3, y - 4, 1.6), (3.4, 3.4, 2.8), leaves, 30, 1.6)


def asian2():
    """A red gate with a roof of green tiles."""
    wood, gold, tile, pale, white, bamboo, moss, bronze, leaves = jade()
    for y in (-20, 20):
        steps(((11, 11, 3), (8.4, 8.4, 3)), pale[0], (0, y))
        stick((0, y, 5), (0, y * .95, 50), 3, wood, 2.7, .02, 14)
        for z in (8, 40):
            lathe((0, y * (1 - .05 * z / 50), z), [(3, 0), (3.6, .3), (3.6, 2.2), (3, 2.6)], gold, 14, 0)
    box((0, 0, 36), (4, 52, 4), wood, wear=.2)
    box((0, 0, 47), (5, 56, 4), wood, wear=.2)
    box((-1.6, 0, 40.4), (3, 15, 6), M["dark"], wear=0)
    for i in range(3):
        box((-3.4, 4.4 - i * 4.4, 41.4), (.8, 2.6, 4), gold, wear=.6)
    for y in (-26, 26):
        box((0, y, 36.6), (4.6, 2, 3), gold)
        box((0, y * 1.09, 47.6), (5.4, 2, 3), gold)
    a, b = Vector((0, -31, 60)), Vector((0, 31, 60))
    bend = lambda q, t: -2.4 * 4 * t * (1 - t) + 5 * abs(2 * q - 1) ** 3
    for k in (-1, 1):
        tiled(a, b - a, Vector((k * 11, 0, -8.6)), 4 + k, 4, 17, tile, 1.7, (300, 80), 1.2, bend)
    curve([a + (b - a) * t + Vector((0, 0, 1.2 + 6 * abs(2 * t - 1) ** 3)) for t in [i / 12 - .02 for i in range(13)]], 1.9, wood, 8, .02)
    for y in (-31.6, 31.6):
        tube([(0, y * .97, 66), (0, y * 1.03, 69), (0, y * 1.05, 73)], [1.9, 1.7, .5], gold, 8)
    for k in (-1, 1):
        for i in range(9):
            y = -26 + 52 * i / 8
            box((k * 8.4, y, 49.6 + 4 * abs(y / 31) ** 3), (4, 1.8, 1.8), gold, wear=.1)


def asian3():
    """An old small tree on a rock in a bowl of glazed clay."""
    wood, gold, tile, pale, white, bamboo, moss, bronze, leaves = jade()
    for x, y in ((-10, -7), (10, -7), (-10, 7), (10, 7)):
        box((x, y, 0), (4, 4, 9), wood)
    box((0, 0, 8), (30, 22, 3), wood, wear=.2)
    glaze = flat("glaze", (8, 34, 70), (26, 84, 140), (130, 190, 226), .3, rough=.4)
    for i, (w, d) in enumerate(((22, 15), (24, 17), (26, 18))):
        box((0, 0, 11 + i * 2.4), (w, d, 2.5), glaze, wear=.4)
    box((0, 0, 18), (28, 20, 1.6), gold, wear=.2)
    egg((0, 0, 19.4), (12.4, 8.4, 2), moss, rough=.3)
    boulder((5, -2, 20), (6, 5, 7), pale[0], 5)
    bark = flat("bark", (40, 22, 10), (104, 64, 32), (176, 124, 74))
    swell([(-3, 0, 19), (-7, 1, 27), (0, -1, 33), (4, 1, 41), (-1, 0, 48)], [3.6, 2.8, 2.3, 1.7, .9], bark)
    for at, size, base in (((-13, 3, 38), (9, 9, 4.2), (-4, 0, 30)), ((12, -5, 43), (10, 9, 4.4), (3, 0, 39)), ((-3, 0, 52), (10.4, 10, 5), (0, 0, 46)), ((3, 10, 35), (7, 7, 3.4), (-1, 0, 33))):
        swell([base, (Vector(base) + Vector(at)) / 2 + Vector((0, 0, -1)), at], [1.5, 1.1, .8], bark, 4, 7)
        shrub(at, size, leaves, 80, 1.9)


def asian4():
    """A red bridge that bends over a pond."""
    wood, gold, tile, pale, white, bamboo, moss, bronze, leaves = jade()
    water = material("water", [(14, 70, 110), (54, 134, 170), (170, 222, 232)], (.2, .2, .2), rough=.25, bump=.3)
    lathe((0, 0, 0), [(23, 0), (22.6, 2), (.1, 2.1)], water, 40, .8)
    for i in range(24):
        a = 2 * math.pi * i / 24
        w = math.sin(a)
        if abs(math.cos(a)) > .93:
            continue
        stone((23.4 * math.cos(a), 23.4 * w, 1.6), (3.6 + 1.2 * math.sin(i * 2.3), 3.4, 3 + math.sin(i * 1.7)), pale[i % 2], .6, i)
    fish = flat("carp", (190, 60, 0), (250, 130, 20), (255, 236, 200))
    for x, y, a in ((-6, -15, .4), (4, -17, 1.4), (-10, 15, 3)):
        egg((x, y, 2), (2.6, 1, .6), fish, a)
        lathe((x + 6, y + 3, 2.2), [(3, 0), (2.4, .4), (.1, .3)], leaves[i % 3], 10, .7)
    Z = lambda x: 6 + 13 * (1 - (x / 27) ** 2)
    n = 16
    for i in range(n):
        x0, x1 = -27 + 54 * i / n, -27 + 54 * (i + 1) / n
        a, b = Vector((x0, 0, Z(x0))), Vector((x1, 0, Z(x1)))
        o = beam(a + (b - a) * .5 + Vector((0, -7.6, 0)), a + (b - a) * .5 + Vector((0, 7.6, 0)), 1.8, [M["plank"], M["cut"]][i % 2 * (i % 3 == 0)], (b - a).length - .4)
    for y in (-8, 8):
        curve([(x, y, Z(x) - 1.6) for x in [-28 + 56 * i / 14 for i in range(15)]], 2, wood, 8, .02)
        curve([(x, y, Z(x) + 9) for x in [-24 + 48 * i / 12 for i in range(13)]], 1.3, wood, 8, .02)
        for x in (-24, -12, 0, 12, 24):
            stick((x, y, Z(x) - 2), (x, y, Z(x) + 11.4), 1.5, wood, n=9)
            egg((x, y, Z(x) + 12.6), 2.0, gold)
    for x in (-29, 29):
        box((x, 0, 0), (6, 20, 5), pale[0], wear=.6)


def asian5():
    """A lion that guards: a curly mane, a ball below its paw."""
    wood, gold, tile, pale, white, bamboo, moss, bronze, leaves = jade()
    z = steps(((26, 22, 3), (21, 17, 8)), pale[1])
    box((0, 0, 9.4), (23, 19, 2), wood, wear=.2)
    z = steps(((23, 19, 2),), pale[0], z=11.4)
    P = ahead((1, 0, z), 190)
    st = flat("ochreglaze", (140, 76, 6), (222, 150, 30), (255, 222, 116), .3, rough=.45, bump=.2)
    curl = flat("greenglaze", (4, 56, 30), (20, 122, 70), (120, 216, 150), .3, rough=.45, bump=.2)
    swell([P(-6, 0, 3), P(-5, 0, 9), P(-1, 0, 15), P(2, 0, 21)], [7, 7.4, 6.4, 5], st)
    for k in (-1, 1):
        egg(P(-4, k * 5.4, 4), (6.4, 3.6, 5), st)
        swell([P(2, k * 4, 14), P(6, k * 4.6, 7), P(6.6, k * 4.6, 2 + 4 * (k > 0))], [3, 2.4, 2.2], st)
        egg(P(8, k * 4.6, 1.8 + 5 * (k > 0)), (3, 2.4, 1.8), st)
    egg(P(8.4, 4.6, 3), 3.4, gold, rough=.02)
    egg(P(4.4, 0, 25), (6.6, 6.2, 6.2), st)
    egg(P(10, 0, 23.4), (3.8, 4.4, 3.2), st)
    tube([P(10.4, -3.4, 21), P(13, 0, 20.4), P(10.4, 3.4, 21)], 1.4, M["red"], 6)
    egg(P(13.4, 0, 24.8), (1.2, 1.7, 1.1), M["dark"])
    for k in (-1, 1):
        egg(P(9, k * 2.8, 27.4), 1.8, pale[0])
        egg(P(10.4, k * 3, 27.4), .9, M["dark"])
        egg(P(3.4, k * 5.4, 30.4), (1.6, 2.4, 2.6), st)
    for ring, (n, r, h, q) in enumerate(((13, 6.8, 0, 2.3), (13, 7.4, -3.6, 2.4), (9, 6.6, -7.4, 2.4), (9, 4.8, 4, 2.2), (4, 2, 6.4, 2.2))):
        for i in range(n):
            a = 2 * math.pi * (i + .5 * ring) / n
            if ring < 3 and abs(a - math.pi * 2 * round(a / (2 * math.pi))) < .62:
                continue
            egg(P(1.6 + r * math.cos(a), r * math.sin(a), 24.6 + h), q, curl, seed=i, rough=.3)
    swell([P(-12, 0, 5), P(-15, 0, 12), P(-11, 0, 18), P(-14, 0, 23)], [2, 3, 3.6, .4], curl)


def asian6():
    """Bamboo in a box of red lacquer with golden corners."""
    wood, gold, tile, pale, white, bamboo, moss, bronze, leaves = jade()
    for w in shaft(-17, -17, 17, 17, 0, 4):
        blocks(w, pale, 4, 8, 3, even=.5, gap=.06)
    for w in shaft(-14.6, -14.6, 14.6, 14.6, 3.6, 13):
        boards(w, 9, wood, 1.4)
    for x in (-15, 15):
        for y in (-15, 15):
            box((x, y, 3.4), (4.6, 4.6, 12), wood, wear=.1)
            egg((x, y, 17), 2.4, gold)
    for k in (-15, 15):
        for h in (5.6, 12):
            beam((k, -14, h), (k, 14, h), 1.9, gold)
            beam((-14, k, h), (14, k, h), 1.9, gold)
    mesh("soil", [(-14, -14, 12), (14, -14, 12), (14, 14, 12), (-14, 14, 12)], [(0, 1, 2, 3)], moss)
    r = random.Random(6)
    fresh = flat("stalk", (52, 84, 6), (124, 166, 30), (212, 232, 104), .6)
    dark = flat("node", (30, 50, 4), (62, 90, 14), (110, 140, 40), .6)
    for i in range(9):
        a, q = i * 2.4 + .5, 9.6 * math.sqrt((i + .3) / 9)
        f = Vector((q * math.cos(a), q * math.sin(a), 11))
        t = f + Vector((math.cos(a) * 4 * q / 9, math.sin(a) * 4 * q / 9, 36 + 13 * r.random()))
        m = 6
        c = [fresh, bamboo][i % 3 == 0]
        for k in range(m):
            u, v = f.lerp(t, k / m), f.lerp(t, (k + 1) / m)
            w = 2.1 - .13 * k
            tube([u, v], [w, w * .95], c, 9)
            tube([v - Vector((0, 0, .5)), v + Vector((0, 0, .5))], w * 1.24, dark, 9)
            if k > 2:
                for j in range(2):
                    b = a + (j - .5) * 2.2 + r.random()
                    e = v + Vector((math.cos(b), math.sin(b), .3)) * 5
                    tube([v, e], [.6, .4], dark, 5)
                    for x in range(4):
                        g = b + (x - 1.5) * .62
                        w_ = Vector((math.cos(g), math.sin(g), -.3 - .25 * r.random()))
                        s_ = Vector((-w_.y, w_.x, 0)) * 1.9
                        mesh("leaf", [e, e + w_ * 4 + s_, e + w_ * 9.6, e + w_ * 4 - s_], [(0, 1, 2, 3)], leaves[(i + j) % 3])


def asian7():
    """A bell of bronze under a small tiled roof."""
    wood, gold, tile, pale, white, bamboo, moss, bronze, leaves = jade()
    z = steps(((35, 35, 3), (30, 30, 3)), pale[0])
    for x in (-10.5, 10.5):
        for y in (-10.5, 10.5):
            box((x, y, z), (5.4, 5.4, 2), pale[1])
            stick((x, y, z), (x * .92, y * .92, 49), 2.1, wood, 1.9, .02, 10)
    for h in (45, 49):
        for k in (-1, 1):
            beam((k * 10, -13, h), (k * 10, 13, h), 2.8, wood)
            beam((-13, k * 10, h), (13, k * 10, h), 2.8, wood)
    roof4((0, 0), 18, 51, 14, tile, wood, gold, 5, 1.6, 5)
    tube([(0, 0, 64), (0, 0, 68), (0, 0, 70), (0, 0, 75)], [2.6, 1.4, 2.3, .1], gold, 10)
    lathe((0, 0, 12), fine([(9, 0), (8, 3), (7, 10), (6.2, 16), (3, 20)]) + [(.1, 20.4)], bronze, 28, .1)
    for h, r in ((13.6, 8.9), (19, 7.8), (26, 6.8)):
        lathe((0, 0, h), [(r - .4, 0), (r + .3, .2), (r + .3, 1), (r - .4, 1.2)], gold, 28, 0)
    stick((0, 0, 32), (0, 0, 46), 1.2, M["iron"])
    stick((-21, 2, 19), (-8.4, 1, 17), 1.9, M["plank"], cut=M["cut"])
    for x in (-19, -12):
        stick((x, 1.6, 18.6), (x + 4, 1.6, 47), .4, M["rope"], n=5)


def asian8():
    """A garden of raked sand with rocks, a white wall with green tiles on two sides of it."""
    wood, gold, tile, pale, white, bamboo, moss, bronze, leaves = jade()
    sand = flat("rakedsand", (150, 128, 88), (226, 204, 156), (255, 246, 216), .8, bump=.5)
    green_ = [flat(f"capping{i}", *c, .5, bump=.4) for i, c in enumerate((((10, 40, 18), (34, 100, 48), (120, 180, 104)), ((6, 30, 14), (22, 74, 36), (84, 146, 80))))]
    q = 23
    for x, y, sx, sy in ((-q, 0, 3.4, 2 * q + 3), (0, -q, 2 * q + 3, 3.4)):
        box((x, y, 0), (sx, sy, 5), wood, wear=.2)
    # the wall on the two sides behind
    plaster = flat("plaster", (170, 148, 108), (230, 212, 172), (255, 248, 224), .3, detail=5, bump=.3)
    for w, (o, d) in enumerate(((Vector((q, -q, 0)), Vector((0, 1, 0))), (Vector((-q, q, 0)), Vector((1, 0, 0))))):
        n = Vector((1, 0, 0)) if w == 0 else Vector((0, 1, 0))
        for k in range(4):
            p = o + d * (2 * q * k / 3)
            beam(p, p + Vector((0, 0, 20)), 4, wood)
        m = o + d * q
        size = lambda t, h: (t, 2 * q, h) if w == 0 else (2 * q, t, h)
        box(m, size(3, 18), plaster, wear=0)
        box(m, size(5, 4.4), pale[1], wear=.3)
        box(m + Vector((0, 0, 17)), size(4.4, 2.4), wood, wear=0)
        for side in (-1, 1):
            for i in range(15):
                for j in range(2):
                    a = o + d * (2 * q + 4) * ((i + .5) / 15) - d * 2
                    e = a + n * side * (1.2 + 3.1 * j) + Vector((0, 0, 24.4 - 2.2 * j))
                    f = a + n * side * (5 + 3.1 * j) + Vector((0, 0, 21.4 - 2.2 * j))
                    stick(e, f, 1.75, green_[(i * 7 + j) % 3 > 1], 1.75, .03, 7)
        stick(o - d * 2.6 + Vector((0, 0, 25)), o + d * (2 * q + 2.6) + Vector((0, 0, 25)), 1.9, green_[1], 1.9, .02, 8)
    for x, y, h in ((-q, -q, 0), (q, -q, 19), (-q, q, 19), (q, q, 21)):
        box((x, y, 0), (5.4, 5.4, 8 + h), wood, wear=.1)
        egg((x, y, 9.6 + h), 2.6, gold)
    rocks = ((-3, 7, 8, 7, 14), (9, 10, 6, 5, 9), (9, -10, 7, 6, 7))
    n = 110
    v = []
    for j in range(n + 1):
        for i in range(n + 1):
            x, y = -q + 2 * q * i / n, -q + 2 * q * j / n
            d = min(math.hypot((x - a) / r, (y - b) / t) * (r + t) / 2 for a, b, r, t, _ in rocks)
            w = d if d < 13 else y * .96
            v.append((x, y, 2.6 + .9 * math.sin(w * 1.6)))
    mesh("sand", v, [(j * (n + 1) + i, j * (n + 1) + i + 1, (j + 1) * (n + 1) + i + 1, (j + 1) * (n + 1) + i) for j in range(n) for i in range(n)], sand, True)
    for i, (x, y, a, b, h) in enumerate(rocks):
        egg((x, y, 2.6), (a * 1.14, b * 1.14, 1.9), moss, rough=.3)
        boulder((x, y, h * .4), (a, b, h), pale[i % 2], 4 + i)
    shrub((-13, -13, 6), (6, 6, 5.4), leaves, 80, 1.9)


def asian9():
    """Lanterns of red paper on a pole."""
    wood, gold, tile, pale, white, bamboo, moss, bronze, leaves = jade()
    red = material("redpaper", [(150, 6, 0), (228, 34, 10), (255, 110, 60)], (.3, .3, .3), bump=.1, emit=.12)
    steps(((15, 15, 3), (11, 11, 4)), pale[0])
    stick((0, 0, 6), (0, 0, 66), 2.2, wood, 1.8, .02, 12)
    for z in (10, 34, 58):
        lathe((0, 0, z), [(2, 0), (3, .3), (3, 2), (2, 2.4)], gold, 14, 0)
    swell([(0, -21, 61), (0, -16, 57), (0, 0, 60), (0, 16, 57), (0, 21, 61)], [.7, 1.6, 1.9, 1.6, .7], wood)
    tube([(0, 0, 66), (0, 0, 69), (0, 0, 74)], [2.4, 1.6, .1], gold, 9)
    for y, z, r in ((-16, 44, 7), (16, 44, 7), (-15.6, 26, 5.4), (15.6, 26, 5.4)):
        stick((0, y, z + r * 1.1), (0, y, z + r + 6), .5, M["rope"], n=5)
        n = 26
        for i in range(12):
            a0, a1 = 2 * math.pi * i / 12, 2 * math.pi * (i + 1) / 12
            v = [(r * math.sin(math.pi * t) ** .7 * math.cos(a), y + r * math.sin(math.pi * t) ** .7 * math.sin(a), z - r * .9 * math.cos(math.pi * t)) for t in [.06 + .88 * k / 8 for k in range(9)] for a in (a0, a1)]
            mesh("paper", v, [(2 * k, 2 * k + 1, 2 * k + 3, 2 * k + 2) for k in range(8)], red, False)
        for h in (-1, 1):
            lathe((0, y, z + h * r * .86 - .8), [(r * .5, 0), (r * .56, .2), (r * .56, 1.6), (.1, 1.7)], gold, 14, 0)
        stick((0, y, z - r), (0, y, z - r - 6), .9, gold, .5, n=6)


def asian10():
    """A cherry tree in flower inside a rail of red lacquer."""
    wood, gold, tile, pale, white, bamboo, moss, bronze, leaves = jade()
    pink = [flat(f"cherry{i}", *c, .6, bump=.1) for i, c in enumerate((((170, 60, 96), (232, 126, 158), (255, 194, 210)), ((140, 36, 74), (204, 90, 128), (244, 164, 188)), ((190, 90, 120), (244, 160, 184), (255, 214, 224))))]
    core = material("cherryshade", [(70, 14, 36), (120, 36, 66)], (1, 1, 1), bump=0)
    bark = flat("bark", (30, 16, 10), (92, 54, 34), (170, 112, 74))
    for w in shaft(-15, -15, 15, 15, 0, 5):
        blocks(w, pale, 5, 7, 3, even=.5, gap=.06)
    mesh("grass", [(-14, -14, 4.6), (14, -14, 4.6), (14, 14, 4.6), (-14, 14, 4.6)], [(0, 1, 2, 3)], moss)
    for x in (-14.6, 0, 14.6):
        for y in (-14.6, 0, 14.6):
            if x or y:
                stick((x, y, 4), (x, y, 14), 1.7, wood, 1.7, .02, 8)
                egg((x, y, 14.8), 2.2, gold)
    for k in (-14.6, 14.6):
        for h in (8, 12):
            stick((k, -14.6, h), (k, 14.6, h), 1, wood, 1, .02, 7)
            stick((-14.6, k, h), (14.6, k, h), 1, wood, 1, .02, 7)
    swell([(0, 0, 3), (-3, 2, 13), (2, -2, 23), (0, 0, 36)], [4.6, 3.4, 2.7, 1.5], bark)
    crowns = (((-13, 5, 37), (12.6, 11.6, 7.4)), ((11, -8, 39), (12.6, 11.6, 7.6)), ((9, 12, 43), (11, 10, 7.4)), ((-6, -9, 47), (11.6, 11.6, 7.4)), ((3, 3, 55), (12.6, 12.4, 8.4)))
    for at, size in crowns:
        swell([(0, 0, 20), (Vector(at) * .55 + Vector((0, 0, 10))), at], [2, 1.5, .9], bark, 4, 7)
        shrub(at, size, pink, 105, 2.9, core)


def asian11():
    """A vessel of bronze for incense, smoke rises from it."""
    wood, gold, tile, pale, white, bamboo, moss, bronze, leaves = jade()
    z = steps(((30, 30, 3), (24, 24, 3)), pale[0])
    for i in range(3):
        a = 2 * math.pi * i / 3 + 3.8
        d = Vector((math.cos(a), math.sin(a), 0))
        swell([d * 9 + Vector((0, 0, z)), d * 9.6 + Vector((0, 0, z + 4)), d * 7.4 + Vector((0, 0, z + 9)), d * 6 + Vector((0, 0, z + 14))], [2.4, 1.8, 2.2, 2.8], bronze)
        egg(d * 9.6 + Vector((0, 0, z + 1.4)), (2.6, 2.6, 1.6), gold)
    lathe((0, 0, z + 9), fine([(3, 0), (9, 2.4), (11.6, 7), (10.4, 11), (11.4, 13)]) + [(.1, 13)], bronze, 30, .1)
    for h, r in ((13.6, 11.8), (21.4, 11.8)):
        lathe((0, 0, z + h), [(r - .6, 0), (r + .3, .2), (r + .3, 1.2), (r - .6, 1.5)], gold, 30, 0)
    for k in (-1, 1):
        tube([(k * 2, k * -11, z + 20), (k * 2.6, k * -16, z + 23), (k * 2.6, k * -16, z + 29), (k * 2, k * -12, z + 29)], [1.4, 1.5, 1.5, 1.2], gold, 8)
    roof4((0, 0), 11.6, z + 24, 10, tile, bronze, gold, 3, 1.6, 4)
    for x in (-7, 7):
        for y in (-7, 7):
            stick((x, y, z + 21), (x, y, z + 26), 1.1, wood)
    egg((0, 0, z + 36), 2.4, gold)
    tube([(0, 0, z + 37), (0, 0, z + 42)], [1.4, .1], gold, 8)
    smoke = flat("smoke", (170, 176, 184), (214, 220, 226), (250, 252, 255), .4, bump=0)
    swell([(-4, -3, z + 37), (-7, -2, z + 43), (-3, -5, z + 50), (-7, -2, z + 58)], [.9, 1.5, 1.2, .2], smoke)


def asian12():
    """A red pillar with a golden dragon round it."""
    wood, gold, tile, pale, white, bamboo, moss, bronze, leaves = jade()
    z = steps(((26, 26, 3), (20, 20, 4)), pale[0])
    lathe((0, 0, z), [(7.6, 0), (7.8, 1), (6.4, 4), (5.4, 4.6)], pale[1], 24, .1)
    lathe((0, 0, z + 4), [(5.2, 0), (5.0, 24), (4.8, 46)], wood, 24, .1)
    lathe((0, 0, z + 50), [(5, 0), (7.4, 3), (7.8, 5), (.1, 5.2)], pale[0], 24, .1)
    egg((0, 0, z + 60), 5.4, material("pearl", [(150, 170, 200), (222, 232, 244), (255, 255, 255)], (.3, .3, .3), rough=.3, bump=0), rough=.01)
    pts, r = [], []
    n = 64
    for i in range(n):
        t = i / (n - 1)
        a = 4.6 - 2 * math.pi * 2.3 * t
        q = 7.2 + .8 * math.sin(t * 20)
        pts.append(Vector((q * math.cos(a), q * math.sin(a), z + 7 + 38 * t)))
        r.append(.5 + 2.1 * math.sin(math.pi * min(1, .04 + t * 1.1) * .62) ** .8)
    head = Vector((-11, -7, z + 52))
    pts += [pts[-1].lerp(head, .5) + Vector((0, 0, 1.6)), head]
    r += [2.4, 2.2]
    tube(pts, r, gold, 9)
    fin = flat("fin", (150, 30, 0), (226, 72, 10), (255, 160, 60), .4)
    for i in range(2, n - 1, 2):
        d = Vector((pts[i].x, pts[i].y, 0)).normalized()
        g = (pts[i + 1] - pts[i]).normalized()
        mesh("fin", [pts[i] + d * r[i] * .7 - g * 1.2 + Vector((0, 0, 1)), pts[i] + d * r[i] * .7 + g * 1.2 + Vector((0, 0, 1)), pts[i] + d * (r[i] + 2.6) + Vector((0, 0, 2.4))], [(0, 1, 2), (2, 1, 0)], fin)
    P = ahead(head, 215)
    egg(P(1, 0, .6), (4, 3, 2.9), gold)
    egg(P(5, 0, 0), (3.4, 2, 1.6), gold)
    tube([P(3, 0, -2), P(7, 0, -2.4)], [1.4, .8], gold, 7)
    egg(P(5.4, 0, -1.4), (2.4, 1.4, .6), fin)
    for k in (-1, 1):
        egg(P(3, k * 1.8, 2.4), 1, M["dark"])
        tube([P(-1, k * 1.6, 2.6), P(-4, k * 3.4, 5.4), P(-7.4, k * 3.6, 6.4)], [.9, .8, .1], fin, 6)
        tube([P(7, k * 1.4, .4), P(9, k * 4.4, 1.6), P(8, k * 7, 0)], [.5, .4, .1], gold, 5)
    for i in (18, 40):
        d = Vector((pts[i].x, pts[i].y, 0)).normalized()
        for k in (-1, 1):
            q = pts[i] + d * 5 + Vector((0, 0, -3 + k * 2))
            tube([pts[i], pts[i] + d * 3.4 + Vector((0, 0, 1)), q], [1.4, 1.2, .5], gold, 6)


# ---- Amazons: bent red-brown wood, chalky stone, steel blue and gold, much that grows --------------------------------------

def grove():
    wood = material("bentwood", [(64, 22, 8), (142, 66, 24), (222, 128, 56)], (.6, .6, .1), detail=5, bump=.4)
    maroon = material("maroon", [(46, 10, 18), (112, 32, 40), (178, 78, 66)], (.6, .6, .1), detail=5, bump=.4)
    gold = shine("gold", [(182, 104, 0), (250, 186, 16), (255, 242, 130)], .36, .3)
    steel = shine("steel", [(52, 70, 96), (124, 152, 184), (224, 236, 250)], .36, .25)
    chalk = [flat(f"chalk{i}", *c, .5, detail=6, bump=.5) for i, c in enumerate((((112, 102, 92), (190, 180, 164), (248, 244, 234)), ((88, 80, 74), (152, 142, 128), (218, 210, 196))))]
    blue = flat("azure", (10, 24, 120), (30, 62, 200), (120, 160, 250))
    red = flat("scarlet", (140, 14, 4), (212, 44, 16), (250, 116, 70))
    green = flat("emerald", (4, 60, 20), (20, 128, 50), (110, 210, 120))
    crystal = material("amethyst", [(70, 10, 130), (146, 60, 214), (232, 180, 255)], (.12, .12, .12), detail=3, rough=.15, bump=.05)
    return wood, maroon, gold, steel, chalk, blue, red, green, crystal, leafage()


def spike(at, lean, high, r, mat, sides=6, turn=0.0):
    """A crystal: a prism with a point."""
    o, d = Vector(at), Vector((lean[0], lean[1], 1)).normalized()
    u = d.cross(Vector((0, 1, 0))).normalized()
    v = d.cross(u)
    ring = lambda h, q: [o + d * h + (u * math.cos(2 * math.pi * i / sides + turn) + v * math.sin(2 * math.pi * i / sides + turn)) * q for i in range(sides)]
    p = ring(0, r * .8) + ring(high * .72, r) + [o + d * high]
    n = sides
    mesh("crystal", p, [(i, (i + 1) % n, n + (i + 1) % n, n + i) for i in range(n)] + [(n + i, n + (i + 1) % n, 2 * n) for i in range(n)], mat)


def amazon1():
    """A pole of three carved masks with feathers."""
    wood, maroon, gold, steel, chalk, blue, red, green, crystal, leaves = grove()
    rock_ring(9.6, 4, chalk[0], 13)
    ground(8.6, M["earth"], z=2)
    P = ahead((0, 0, 0), 212)
    for i, (m, eye, z) in enumerate(((wood, blue, 3), (green, gold, 20), (red, chalk[0], 37))):
        lathe((0, 0, z), fine([(6.4, 0), (7.6, 4), (7.4, 11), (6.4, 16)]), m, 20, .3)
        lathe((0, 0, z + 15.4), [(6, 0), (7.8, .3), (7.8, 1.8), (6, 2.2)], gold, 20, 0)
        for k in (-1, 1):
            egg(P(6.4, k * 3.3, z + 10.4), (1.8, 2.4, 1.9), chalk[0])
            egg(P(7.9, k * 3.1, z + 10.2), (.8, 1.2, 1.2), M["dark"])
            tube([P(6.6, k * .8, z + 13), P(7, k * 3.4, z + 14), P(5.4, k * 6, z + 12.6)], [1, 1.2, .8], eye, 6)
            egg(P(1, k * 8, z + 8), (1.6, 1.4, 3), m)
        swell([P(6.6, 0, z + 12), P(9.8, 0, z + 7.4), P(6.6, 0, z + 6)], [1.2, 1.9, 1.4], m, 4, 8)
        tube([P(5.6, -4.6, z + 4), P(7.7, 0, z + 2.8), P(5.6, 4.6, z + 4)], [1, 1.7, 1], M["dark"] if i != 1 else red, 7)
        for t in (-2, 0, 2):
            box(P(8, t, z + 3.2), (1, 1.2, 1.2), chalk[0], math.radians(212), wear=0)
    for i in range(9):
        a = (i - 4) * .3
        q = P(-1, 5 * math.sin(a), 54)
        t = P(-3, 17 * math.sin(a), 54 + 17 * math.cos(a))
        m = [red, gold, blue, green][i % 4]
        tube([q, q.lerp(t, .5) + Vector((0, 0, .6)), q.lerp(t, .85), t], [.6, 1.9, 2.3, .2], m, 6)


def amazon2():
    """Bent ribs with bands of gold and steel that make an arch, leaves and red flowers on it."""
    wood, maroon, gold, steel, chalk, blue, red, green, crystal, leaves = grove()
    C = lambda t, x, r=0: Vector((x, -(21 + r) * math.cos(math.pi * t), 5 + (45 + r) * math.sin(math.pi * t) ** .75))
    for x, w, m in ((-8, 2.7, wood), (-2.6, 1.7, maroon), (3, 1.7, maroon), (8.6, 2.7, wood)):
        tube([C(i / 20, x) for i in range(21)], w, m, 9)
    for t in (.07, .2, .35, .5, .65, .8, .93):
        for x in (-8, 8.6):
            tube([C(t - .012, x), C(t + .012, x)], 3.4, steel if x > 0 or t in (.2, .8) else gold, 10)
        tube([C(t, -8), C(t, 8.6)], 1.3, gold, 6)
    for y in (-21, 21):
        for w in shaft(-13, y - 6, 13.6, y + 6, 0, 7):
            blocks(w, chalk, 3.5, 6, 2, even=.5, gap=.07)
        mesh("top", [(-13, y - 6, 7), (13.6, y - 6, 7), (13.6, y + 6, 7), (-13, y + 6, 7)], [(0, 1, 2, 3)], chalk[0])
        for x in (-8, 8.6):
            lathe((x, y, 6), [(3, 0), (5, .4), (4.6, 3), (3, 3.6)], maroon, 14, .1)
    r = random.Random(5)

    def there():
        t = .16 + .68 * r.random()
        return C(t, -7 + 14 * r.random(), .6 + 2 * r.random()), (0, -math.cos(math.pi * t), math.sin(math.pi * t))
    foliage(there, 190, 2.9, leaves[:2])
    for i in range(11):
        t = .17 + .66 * (i + .3) / 11
        blossom(C(t, [-9.6, -2, -10.4][i % 3], 4), 4.2, [red, gold, red, blue][i % 4], [gold, red][i % 4 == 1], 7, look=(-.8, -.3 - .5 * math.cos(math.pi * t), .5 + .4 * math.sin(math.pi * t)))
    for k in (-1, 1):
        tube([C(.5, -8 + 3 * k, 1), C(.5, -9 + 5 * k, 7), C(.5, -10 + 10 * k, 13)], [2, 1.5, .2], gold, 8)


def amazon3():
    """A ring of painted stones with bands of gold, ropes between them, a crystal in their middle."""
    wood, maroon, gold, steel, chalk, blue, red, green, crystal, leaves = grove()
    lathe((0, 0, 0), [(25, 0), (25.4, .6), (24.6, 3), (.2, 3.1)], chalk[1], 40, .4)
    lathe((0, 0, 1), [(24.8, 0), (26, .3), (26, 1.8), (24.8, 2.2)], maroon, 40, 0)
    tops = []
    for i in range(7):
        a = 2 * math.pi * (i + .35) / 7
        d = Vector((math.cos(a), math.sin(a), 0))
        low = d.x + d.y < -.9
        h = 15 if low else 31 + 5 * math.sin(i * 2.2)
        p = d * 19.6 + Vector((0, 0, 3))
        m = [wood, chalk[0]][i % 2]
        lathe(p, fine([(4.8, 0), (5.2, h * .3), (4.4, h * .8), (3, h * .94), (.2, h)]), m, 12, .5)
        for k, (z, c) in enumerate(((h * .26, gold), (h * .62, steel))):
            lathe(p + Vector((0, 0, z)), [(4.8, 0), (6, .3), (5.8, 2.2), (4.6, 2.6)], c, 18, 0)
        if not low:
            egg(p + d * -4.8 + Vector((0, 0, h * .47)), (2, 2, 2.4), [red, blue][i % 2])
            tube([p + Vector((0, 0, h - 1)), p + Vector((0, 0, h + 2)) + d * 1.4, p + Vector((0, 0, h + 7)) + d * 4], [2.2, 1.6, .1], gold, 8)
        tops.append((p + Vector((0, 0, h * .66)), low))
    for (p, a), (q, b) in zip(tops, tops[1:] + tops[:1]):
        if not (a or b):
            tube(smooth_line([p, (p + q) / 2 - Vector((0, 0, 5)), q], 5), .8, red, 6)
    lathe((0, 0, 3), fine([(9, 0), (10.4, 2.4), (8, 5)]) + [(.1, 5)], maroon, 24, .2)
    lathe((0, 0, 7), [(7.6, 0), (9, .3), (8.8, 2.2), (7.4, 2.6)], gold, 26, 0)
    for x, y, l, h, r in ((0, 0, (0, 0), 26, 4.6), (-3.8, -2, (-.3, -.2), 15, 3.2), (3.4, -3, (.24, -.3), 13, 3), (1, 3.8, (.1, .3), 16, 3)):
        spike((x, y, 8), l, h, r, crystal)


def amazon4():
    """Purple crystals in a bowl of bent wood with rings of gold, on three horned feet."""
    wood, maroon, gold, steel, chalk, blue, red, green, crystal, leaves = grove()
    weave = [flat(f"weave{i}", *c, .8, bump=.6) for i, c in enumerate((((96, 56, 8), (180, 124, 30), (240, 194, 84)), ((70, 38, 6), (140, 90, 22), (206, 152, 60))))]
    lathe((0, 0, 0), [(15, 0), (15.6, .6), (14, 3), (.2, 3.2)], chalk[0], 30, .4)
    for i in range(3):
        a = math.radians(225 + 120 * i)
        d = Vector((math.cos(a), math.sin(a), 0))
        swell([d * 21 + Vector((0, 0, 1)), d * 16 + Vector((0, 0, 7)), d * 19.4 + Vector((0, 0, 18)), d * 24 + Vector((0, 0, 27))], [2.4, 3.2, 2.6, .3], maroon, 5, 9)
        tube([d * 17.4 + Vector((0, 0, 12.6)), d * 18.4 + Vector((0, 0, 16))], 3.6, gold, 10)
    for k in range(5):
        z = 5 + k * 2.7
        r = 11 + 7 * math.sin(math.pi / 2 * (k + .5) / 5)
        for i in range(22):
            a = 2 * math.pi * (i + .5 * (k % 2)) / 22
            egg((r * math.cos(a), r * math.sin(a), z), (2.0, 2.0, 1.7), weave[(i + k) % 2], rough=.05)
    lathe((0, 0, 4), fine([(9.6, 0), (15, 6), (16.8, 14)]) + [(.2, 13)], maroon, 28, 0)
    lathe((0, 0, 17), [(16.4, 0), (19.6, .4), (19.4, 2.8), (16, 3.2)], gold, 34, 0)
    for i in range(10):
        a = 2 * math.pi * i / 10
        egg((19.4 * math.cos(a), 19.4 * math.sin(a), 18.6), 1.8, blue if i % 2 else red)
    r = random.Random(9)
    pale = material("amethystlight", [(110, 40, 190), (184, 110, 240), (250, 220, 255)], (.12, .12, .12), detail=3, rough=.15, bump=.05)
    lathe((0, 0, 17.6), [(16, 0), (.2, 1.4)], M["dark"], 24, 0)
    for i in range(10):
        a, q = i * 2.4, 11 * math.sqrt(i / 10)
        spike((q * math.cos(a), q * math.sin(a), 17), (.06 * q * math.cos(a), .06 * q * math.sin(a)), 33 - 1.7 * q - 5 * r.random(), 5.4 - .2 * q, [crystal, pale][i % 3 == 1], 6, r.random())


def amazon5():
    """Water that runs from a shell into a shell."""
    wood, maroon, gold, steel, chalk, blue, red, green, crystal, leaves = grove()
    water = material("water", [(20, 70, 150), (76, 140, 220), (200, 232, 255)], (.25, .25, .25), rough=.25, bump=.3)
    pearl = flat("shell", (160, 104, 96), (236, 196, 176), (255, 244, 232), .4, bump=.2)

    def shell(at, r, high, turn=0.0, n=54, waves=13):
        x, y, z = at
        v = []
        prof = [(.2, 0), (.55, .06), (.86, .34), (.98, .7), (1.04, 1)]
        for inner in (0, 1):
            for q, h in (prof if not inner else prof[::-1]):
                for i in range(n):
                    a = 2 * math.pi * i / n
                    w = 1 + .1 * q * q * math.sin(a * waves + turn)
                    v.append((x + (r * q * w - inner * 2.2) * math.cos(a), y + (r * q * w - inner * 2.2) * math.sin(a), z + high * h * (1 + .12 * math.sin(a * waves + turn)) + inner * 1.0))
        m = 2 * len(prof) - 1
        mesh("shell", v, [(j * n + i, j * n + (i + 1) % n, (j + 1) * n + (i + 1) % n, (j + 1) * n + i) for j in range(m) for i in range(n)], pearl, True)
        lathe((x, y, z + high * .7), [(r * .86, 0), (.1, .2)], water, 34, .3)
    rock_ring(19.6, 4.6, chalk[1], 22)
    lathe((0, 0, 0), [(17.6, 0), (17.4, 3.4), (.1, 3.5)], water, 34, .4)
    lathe((0, 0, 3), fine([(6, 0), (4, 4), (4.6, 9), (6, 11)]), chalk[0], 20, .4)
    shell((0, 0, 13), 12, 10)
    lathe((0, 0, 17), fine([(3.6, 0), (2.4, 6), (3, 12)]), chalk[0], 18, .2)
    shell((0, 0, 30), 6.6, 7, 1)
    tube([(0, 0, 34), (0, 0, 39), (0, 0, 42)], [2, 1.6, .4], gold, 10)
    egg((0, 0, 43), 2.8, material("pearl", [(180, 190, 214), (232, 238, 250), (255, 255, 255)], (.3, .3, .3), rough=.3, bump=0), rough=0)
    spray = flat("spray", (150, 200, 240), (206, 232, 250), (255, 255, 255), bump=0)
    for i in range(5):
        a = 2 * math.pi * (i + .4) / 5
        d = Vector((math.cos(a), math.sin(a), 0))
        tube([d * 6.8 + Vector((0, 0, 37)), d * 8.6 + Vector((0, 0, 33)), d * 9.2 + Vector((0, 0, 21))], [.7, .9, .6], spray, 5)
        a += .4
        d = Vector((math.cos(a), math.sin(a), 0))
        tube([d * 12.2 + Vector((0, 0, 23)), d * 14.4 + Vector((0, 0, 17)), d * 15 + Vector((0, 0, 4))], [.8, 1, .7], spray, 5)


def amazon6():
    """A hammock between two bent posts."""
    wood, maroon, gold, steel, chalk, blue, red, green, crystal, leaves = grove()
    for k in (-1, 1):
        swell([(0, k * 22, 0), (0, k * 29, 12), (0, k * 27, 27), (0, k * 20, 35)], [3.6, 2.9, 2.4, 1.3], wood)
        egg((0, k * 19, 36), 2.6, gold)
        rock_ring(5.6, 3.4, chalk[0], 9, (0, k * 22.6))
        for t, z in ((27.4, 9), (28.6, 20)):
            lathe((0, k * t, z), [(3, 0), (3.6, .3), (3.6, 1.8), (3, 2.2)], steel, 14, 0)
    n, m = 26, 12
    lines = [red, gold, blue, gold, green, gold]
    P = lambda s, t: Vector((9 * (2 * t - 1) * math.sin(math.pi * (.12 + .76 * s)) ** .6, -17 + 34 * s, 31 - 21 * math.sin(math.pi * s) ** .75 + 7 * (2 * t - 1) ** 2 * math.sin(math.pi * s)))
    for j in range(m):
        t0, t1 = j / m, (j + 1) / m
        v = [P(i / n, t) for i in range(n + 1) for t in (t0, t1)]
        mesh("net", v, [(2 * i, 2 * i + 1, 2 * i + 3, 2 * i + 2) for i in range(n)], lines[j % 6], True)
    for k, s in ((-1, 0), (1, 1)):
        for t in (.0, .33, .66, 1):
            stick(P(.02 + .96 * s, t), (0, k * 20, 33), .5, M["rope"], n=5)
    for t in [i / 16 for i in range(17)]:
        for q in (0, 1):
            p = P(t, q)
            stick(p, p + Vector((0, 0, -4.4)), .6, gold if int(t * 16) % 2 else red, .3, n=5)
    egg((0, -8, 17), (6, 4, 2.6), chalk[0])


def amazon7():
    """A round shield before two crossed spears."""
    wood, maroon, gold, steel, chalk, blue, red, green, crystal, leaves = grove()
    for w in shaft(-6, -15, 7, 15, 0, 7):
        blocks(w, chalk, 3.6, 7, 2.6, even=.5, gap=.07)
    mesh("top", [(-6, -15, 7), (7, -15, 7), (7, 15, 7), (-6, 15, 7)], [(0, 1, 2, 3)], chalk[0])
    for k in (-1, 1):
        a, b = Vector((3 + k, k * 15, 4)), Vector((3 + k, -k * 18, 60))
        stick(a, b, 1.3, wood, 1.1, .02, 9)
        d = (b - a).normalized()
        s = Vector((0, d.z, -d.y))
        for g in (-1, 1):
            mesh("blade", [b, b + d * 5 + s * 2.8, b + d * 14, b + d * 5 - s * 2.8, b + d * 5 + Vector((-1.4, 0, 0))], [(0, 1, 4), (1, 2, 4), (2, 3, 4), (3, 0, 4), (0, 3, 2, 1)], steel)
        stick(b - d, b + d * 1.6, 1.9, gold, n=9)
        for i in range(5):
            f = b - d * (3 + i * .6)
            tube([f, f + Vector((-2, (i - 2) * 1.2, -5)), f + Vector((-2.4, (i - 2) * 1.8, -10))], [.5, 1.1, .1], red if k > 0 else blue, 5)
    look = Vector((-1, -.2, .22)).normalized()
    c = Vector((-3, 0, 29))
    disc(c, look, 15, steel, gold)
    disc(c + look * 1.2, look, 11.4, blue, None, False)
    disc(c + look * 2, look, 4.4, gold, gold)
    u = look.cross(Vector((0, 0, 1))).normalized()
    v = look.cross(u)
    for i in range(8):
        a = 2 * math.pi * i / 8
        d = u * math.cos(a) + v * math.sin(a)
        e = look.cross(d)
        mesh("ray", [c + look * 2.6 + d * 5 + e * 1.7, c + look * 2.6 + d * 5 - e * 1.7, c + look * 2.6 + d * 10.8], [(0, 1, 2), (2, 1, 0)], gold)
        egg(c + look * 1 + (u * math.cos(a + .4) + v * math.sin(a + .4)) * 13, 1.1, gold)
    shrub((-9, -14, 4), (4.4, 4.4, 4), leaves, 50, 1.7)


def amazon8():
    """A giant flower in a pot of carved chalk."""
    wood, maroon, gold, steel, chalk, blue, red, green, crystal, leaves = grove()
    lathe((0, 0, 0), fine([(9, 0), (12.4, 5), (12, 11), (9.6, 14)]) + [(11.4, 15), (11.4, 17), (9.4, 17), (9, 15), (.1, 15)], wood, 26, .3)
    lathe((0, 0, 0), [(10, 0), (13.4, .4), (13, 3), (10, 3.6)], chalk[0], 26, .3)
    lathe((0, 0, 14.6), [(9.4, 0), (12.6, .4), (12.4, 2.6), (9.4, 3)], gold, 28, 0)
    for i in range(9):
        a = 2 * math.pi * (i + .3) / 9
        egg((12.2 * math.cos(a), 12.2 * math.sin(a), 7), (1.6, 1.6, 2.4), blue if i % 2 else gold)
    lathe((0, 0, 11), [(10.8, 0), (11.6, .3), (11.4, 1.8), (10.4, 2)], maroon, 26, 0)
    swell([(0, 0, 14), (2, -1, 24), (-1, 1, 36), (-4, -3, 46)], [2.6, 2.1, 1.9, 2.2], leaves[0])
    for a, h, l in ((3.4, 18, 17), (5.2, 20, 16), (1.2, 22, 16), (4.4, 28, 12)):
        d = Vector((math.cos(a), math.sin(a), 0))
        s_ = Vector((-d.y, d.x, 0))
        v = []
        for i in range(9):
            t = i / 8
            w = 4.6 * math.sin(math.pi * min(1, t * .96 + .04)) ** .7
            p = Vector((0, 0, h)) + d * l * t + Vector((0, 0, 9 * math.sin(math.pi * t * .8) - 5 * t))
            v += [p + s_ * w, p - Vector((0, 0, 1)), p - s_ * w]
        mesh("leaf", v, [q for i in range(8) for q in ((3 * i, 3 * i + 1, 3 * i + 4, 3 * i + 3), (3 * i + 1, 3 * i + 2, 3 * i + 5, 3 * i + 4))], leaves[2], True)
    look = Vector((-.72, -.42, .62)).normalized()
    c = Vector((-5, -3.6, 48))
    u = look.cross(Vector((0, 0, 1))).normalized()
    w = look.cross(u)
    for ring, (n, r, m, up) in enumerate(((9, 17, flat("petalred", (104, 8, 10), (188, 30, 20), (246, 96, 56), .3, bump=.15), .1), (7, 12, flat("petalorange", (180, 84, 0), (240, 160, 14), (255, 232, 110), .3, bump=.15), .4))):
        for i in range(n):
            a = 2 * math.pi * (i + .5 * ring) / n
            d = u * math.cos(a) + w * math.sin(a)
            e = look.cross(d)
            v = []
            for k in range(7):
                t = k / 6
                q = r * .36 * math.sin(math.pi * min(1, .1 + t * .9)) ** .7
                p = c + look * (ring * 1.4 + r * up * t + r * .2 * math.sin(math.pi * t)) + d * r * t
                v += [p + e * q, p - look * 1.0, p - e * q]
            mesh("petal", v, [x for k in range(6) for x in ((3 * k, 3 * k + 1, 3 * k + 4, 3 * k + 3), (3 * k + 1, 3 * k + 2, 3 * k + 5, 3 * k + 4))], m, True)
    egg(c + look * 3, 4, gold, rough=.3)
    for i in range(12):
        a = i * 2.4
        d = u * math.cos(a) + w * math.sin(a)
        egg(c + look * 6.4 + d * 1.1 * math.sqrt(i), .9, maroon)


def amazon9():
    """A silver moon on a pillar."""
    wood, maroon, gold, steel, chalk, blue, red, green, crystal, leaves = grove()
    z = rounds(((15, 3), (11, 3)), chalk[1])
    lathe((0, 0, z), fine([(7, 0), (4.6, 4), (4, 18), (5, 27), (7, 30)]) + [(.1, 30)], chalk[0], 22, .3)
    for i in range(16):
        t = i / 15
        a = 4 - 7.4 * t
        q = 5.4 + .6 * math.sin(t * 7)
        for k in range(2):
            leaf((q * math.cos(a), q * math.sin(a), z + 2 + 25 * t), (math.cos(a) - .3, math.sin(a) - .3, .5), 2.5, leaves[(i + k) % 3])
    lathe((0, 0, z + 30), [(7, 0), (8, .3), (8, 2.4), (6, 2.8), (.1, 3)], gold, 24, 0)
    look = Vector((-.9, -.36, .1)).normalized()
    u = Vector((-look.y, look.x, 0)).normalized()
    c = Vector((0, 0, z + 48))
    silver = shine("silver", [(120, 134, 156), (204, 214, 230), (255, 255, 255)], .3, .2)
    v, n = [], 28
    for i in range(n + 1):
        t = i / n
        a = math.radians(140 + 260 * t)        # open at the top right
        w = 5.6 * math.sin(math.pi * t) ** .8 + .05
        p = c + (u * math.cos(a) + Vector((0, 0, 1)) * math.sin(a)) * (12.6 - w * .55)
        d = u * math.cos(a) + Vector((0, 0, 1)) * math.sin(a)
        for k in range(8):
            b = 2 * math.pi * k / 8
            v.append(p + d * w * math.cos(b) + look * w * .42 * math.sin(b))
    mesh("moon", v, [(i * 8 + k, i * 8 + (k + 1) % 8, (i + 1) * 8 + (k + 1) % 8, (i + 1) * 8 + k) for i in range(n) for k in range(8)], silver, True)
    star = c + Vector((0, 0, 4)) + look * 1
    pts = []
    for i in range(10):
        a = math.pi * i / 5 + math.pi / 2
        q = 5.4 if i % 2 == 0 else 2.3
        pts.append(star + u * q * math.cos(a) + Vector((0, 0, 1)) * q * math.sin(a))
    pts += [star + look * 2, star - look * 2]
    mesh("star", pts, [(i, (i + 1) % 10, 10) for i in range(10)] + [((i + 1) % 10, i, 11) for i in range(10)], gold)
    stick(star - Vector((0, 0, 4)), c - Vector((0, 0, 12)), .7, gold, n=6)


def parrot(at, turn, body, wing, belly, beak, k=1.0):
    Q = ahead(at, turn)
    P = lambda f=0, l=0, u=0: Q(f * k, l * k, u * k)
    R = lambda v: [q * k for q in v] if hasattr(v, "__len__") else v * k
    swell([P(-2.6, 0, 1), P(-.6, 0, 4), P(1, 0, 8), P(1.6, 0, 11)], R([2.0, 3.2, 3.0, 2.4]), body)
    egg(P(1.8, 0, 12.6), R((2.9, 2.7, 2.9)), body)
    egg(P(2.2, 0, 6.6), R((1.8, 2.2, 3.4)), belly)
    egg(P(3.2, 0, 12.8), R((2, 2, 1.8)), beak)
    tube([P(4.4, 0, 13.4), P(6, 0, 12.6), P(5.6, 0, 10.2)], R([1.5, 1.2, .2]), M["dark"], 7)
    for m in (-1, 1):
        egg(P(4.0, m * 1.7, 13.8), R(.7), M["dark"])
        swell([P(.4, m * 2.8, 9.4), P(-1.6, m * 3.5, 4), P(-5, m * 2, -3)], R([1.7, 2.0, .3]), wing)
    for m, c in ((-1, wing), (0, body), (1, wing)):
        tube([P(-2.4, m * .8, 1), P(-5, m * 1.2, -7), P(-6, m * 1.8, -14 + abs(m) * 3)], R([1.4, 1.2, .2]), c, 6)


def amazon10():
    """Parrots on their perch."""
    wood, maroon, gold, steel, chalk, blue, red, green, crystal, leaves = grove()
    rounds(((12, 3), (9, 3)), chalk[0])
    swell([(0, 0, 4), (2, 0, 16), (-1, 0, 26), (0, 0, 36)], [3.2, 2.6, 2.4, 2], wood)
    swell([(0, -24, 33), (0, -13, 28), (0, 0, 30), (0, 13, 28), (0, 24, 33)], [1.2, 1.9, 2.2, 1.9, 1.2], wood)
    egg((0, 0, 38), 3.2, gold)
    for y in (-24, 24):
        egg((0, y, 34), 2, gold)
    for z in (9, 21):
        lathe((1.2 if z == 9 else 0, 0, z), [(2.6, 0), (3.6, .3), (3.6, 2), (2.6, 2.4)], steel, 14, 0)
    parrot((0, -14, 30), 236, red, blue, gold, chalk[0], 1.55)
    parrot((0, 14, 30), 200, blue, green, gold, chalk[0], 1.55)
    for i in range(3):
        a = 3 + i * 1.3
        shrub((12 * math.cos(a), 12 * math.sin(a), 2.4), (3.6, 3.6, 3), leaves, 36, 1.6)


def amazon11():
    """A coiled snake of green and gold that raises its head."""
    wood, maroon, gold, steel, chalk, blue, red, green, crystal, leaves = grove()
    z = rounds(((21, 3), (17.6, 3)), chalk[0])
    pts, r = [], []
    n = 72
    for i in range(n):
        t = i / (n - 1)
        a = 5.3 - 2 * math.pi * 1.9 * t
        q = 12.6 - 4.6 * t
        pts.append(Vector((q * math.cos(a), q * math.sin(a), z + 3.6 + 9.4 * t ** 1.2)))
        r.append(.9 + 3.3 * min(1, t * 3) ** .7)
    e = pts[-1]
    neck = smooth_line([e, e + (pts[-1] - pts[-4]).normalized() * 6 + Vector((0, 0, 4)), (5, 2, z + 25), (2, 0, z + 36), (-5, -4, z + 42), (-11, -8, z + 40)], 6)[1:]
    pts += neck
    r += [4.0 - 1.2 * i / len(neck) for i in range(len(neck))]
    k = 0
    while k < len(pts) - 1:
        m = min(k + 3, len(pts) - 1)
        tube(pts[k:m + 1], r[k:m + 1], gold if (k // 3) % 3 == 2 else green, 10)
        k = m
    P = ahead(pts[-1], 216)
    egg(P(3, 0, .4), (7.4, 5.4, 3.6), green, 0)
    egg(P(-2, 0, 1.4), (4.6, 6.4, 3.2), gold)
    for m in (-1, 1):
        egg(P(4.6, m * 3.6, 2.8), 1.7, red)
        egg(P(5.8, m * 3.8, 3.1), .8, M["dark"])
        tube([P(13, 0, -1.4), P(16, m * 1.2, -2.6), P(18.4, m * 2.6, -2.4)], [.8, .7, .3], red, 5)
    tube([P(9, 0, -.8), P(13.4, 0, -1.5)], [.9, .8], red, 5)
    for i in range(8):
        a = 2 * math.pi * i / 8
        egg((19.4 * math.cos(a), 19.4 * math.sin(a), 3.4), 1.8, blue if i % 2 else gold)


def amazon12():
    """A pair of war drums."""
    wood, maroon, gold, steel, chalk, blue, red, green, crystal, leaves = grove()
    hide = flat("hide", (156, 116, 70), (226, 194, 144), (255, 240, 208), .25)
    for (x, y), rr, h, m, c in (((-5, 11), 11.6, 25, maroon, blue), ((-4, -13), 9.6, 19, wood, red)):
        rock_ring(rr * .74, 3, chalk[1], 10, (x, y))
        lathe((x, y, 2), fine([(rr * .7, 0), (rr * .78, h * .3), (rr * .98, h * .8), (rr, h)]), m, 26, .2)
        for i in range(12):
            a0, a1, a2 = (2 * math.pi * (i + q) / 12 for q in (0, .5, 1))
            f = lambda a, t: (x + (rr * (.78 + .22 * t) + .7) * math.cos(a), y + (rr * (.78 + .22 * t) + .7) * math.sin(a), 2 + h * (.34 + .56 * t))
            stick(f(a0, 1), f(a1, 0), .6, chalk[0], n=5)
            stick(f(a1, 0), f(a2, 1), .6, chalk[0], n=5)
        lathe((x, y, h - 1), [(rr, 0), (rr + 1.3, .3), (rr + 1.3, 2.6), (rr, 3)], gold, 28, 0)
        lathe((x, y, h + 1.6), [(rr + .5, 0), (rr + .3, 1.4), (.1, 1.9)], hide, 28, .1)
        lathe((x, y, h + 3.2), [(rr * .42, 0), (.1, .4)], c, 20, 0)
        lathe((x, y, 2 + h * .26), [(rr * .8, 0), (rr * .86, .3), (rr * .86, 2), (rr * .8, 2.4)], steel, 26, 0)
    for a, b in (((-12, 8, 30), (3, 14, 32)), ((-10, 15, 30.6), (2, 7, 31.6))):
        stick(a, b, .9, wood, .9, .02, 7)
        egg(a, 2.4, chalk[0])
    for i in range(6):
        a = (i - 2.5) * .34
        q = Vector((8, 10 * math.sin(a), 4))
        tube([q, q + Vector((2, 5 * math.sin(a), 22)), q + Vector((3, 14 * math.sin(a), 40 * math.cos(a)))], [.8, 2.2, .2], [red, gold, green, blue][i % 4], 6)


# ---- the pictures -----------------------------------------------------------------------------------------------------

# what is cut lower in the frame, so that nothing hangs in the air and no plant is cut in two
LOW = {("roman", 9): .28, ("roman", 10): .16, ("asian", 9): .2, ("amazon", 6): .16, ("amazon", 7): .12, ("amazon", 10): .24}

if __name__ == "__main__":
    args = sys.argv[sys.argv.index("--") + 1:]
    out, who, what = args[:3]
    times, samples = int(args[3]) if len(args) > 3 else 4, int(args[4]) if len(args) > 4 else 30
    for number in ([int(v) for v in args[5].split(",")] if len(args) > 5 else range(1, 13)):
        reset()
        stage.BALL.clear()
        paints()
        rnd.seed(number * 31 + len(who))
        globals()[f"{who}{number}"]()
        if what == "frame":
            half_built(LOW.get((who, number), .42))
        finish(out, f"ornament-{who}{number}-{what}", times, samples, 1.0, (210, 180), (72, 136))
        print("built", who, number, len(bpy.context.scene.objects))
