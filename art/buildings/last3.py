# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""What was still missing for the peoples of The Settlers III: gems mines (Romans, Asians), laboratories (Romans,
Egyptians, Asians) and a new hunter's hut for the Asians.
blender -b --python last3.py -- OUT NAME[,NAME…] house|frame [times] [samples]"""
import os
import sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import works3
from works3 import *

UP = Vector((0, 0, 1))
GLINT = Vector((-.559, -.182, .809))        # where a ball mirrors the sun to us


# ---- gems, bottles and fire -------------------------------------------------------------------------------------------

def gem_paints():
    """red, green, blue and violet stones."""
    m = lambda n, *c: material(n, list(c), (.5, .5, .5), detail=2, rough=.3, bump=.05, emit=.07)
    return (m("ruby", (96, 2, 14), (178, 18, 32), (236, 92, 92)), m("emerald", (0, 66, 26), (18, 136, 56), (112, 214, 124)),
            m("sapphire", (8, 28, 118), (30, 76, 190), (126, 180, 240)), m("amethyst", (56, 12, 92), (120, 48, 164), (200, 140, 230)))


def jewel(at, q, mat, turn=0.0, tilt=0.0):
    """A cut stone: a girdle of six corners, a flat table, a point below."""
    if framed():
        return None
    ring = lambda r, z, w: [(r * math.cos(w + math.pi * i / 3), r * math.sin(w + math.pi * i / 3), z) for i in range(6)]
    v = ring(q, 0, 0) + ring(q * .6, q * .55, .52) + [(0, 0, -q)]
    f = [(6, 7, 8, 9, 10, 11)] + [(i, (i + 1) % 6, 6 + i) for i in range(6)] + [((i + 1) % 6, 6 + (i + 1) % 6, 6 + i) for i in range(6)] + [((i + 1) % 6, i, 12) for i in range(6)]
    o = mesh("jewel", v, f, mat)
    o.location, o.rotation_euler = Vector(at), (tilt, tilt * .6, turn)
    return o


def jewels(at, a, b, high, mats, count=30, q=2.6, seed=3, sorted_=False):
    """A heap of cut stones over an ellipse of `a` by `b`; `sorted_`: each colour in its own place."""
    if framed():
        return
    r = random.Random(seed)
    lathe(at, [(min(a, b) * .9, 0), (min(a, b) * .55, high * .6), (.4, high * .8)], M["dark"], 12)
    for i in range(count):
        s, w = math.sqrt((i + .5) / count), i * 2.4 + r.random() * .5
        u, v = s * math.cos(w), s * math.sin(w)
        k = min(len(mats) - 1, int((v + 1) / 2 * len(mats))) if sorted_ else (i * 5 + r.randrange(2)) % len(mats)
        jewel((at[0] + u * a, at[1] + v * b, at[2] + high * (1 - s * s) + q * .4), q * (.8 + .45 * r.random()), mats[k], r.random() * 3, (r.random() - .5) * 1.1)


def crystal(at, way, q, long, mat):
    """A six-sided crystal with a point."""
    if framed():
        return
    d = Vector(way).normalized()
    v = [(k * q * math.cos(math.pi * i / 3), k * q * math.sin(math.pi * i / 3), z) for k, z in ((.8, 0), (1, long * .66)) for i in range(6)] + [(q * .1, 0, long)]
    f = [(i, (i + 1) % 6, 6 + (i + 1) % 6, 6 + i) for i in range(6)] + [(6 + i, 6 + (i + 1) % 6, 12) for i in range(6)]
    o = mesh("crystal", v, f, mat)
    o.matrix_world = Matrix.Translation(Vector(at)) @ d.to_track_quat("Z", "Y").to_matrix().to_4x4()


def druse(at, size, rock, mats, seed=1, count=7, q=2.6, long=17):
    """A rock out of which crystals grow, on the side that we see."""
    boulder(at, size, rock, seed)
    r = random.Random(seed * 7)
    for i in range(count):
        d = Vector((-.55 + (r.random() - .5) * 1.1, -.45 + (r.random() - .5) * 1.1, .5 + .5 * r.random())).normalized()
        p = Vector(at) + Vector((d.x * size[0], d.y * size[1], d.z * size[2])) * .62
        crystal(p, d + UP * .35, q * (.75 + .5 * r.random()), long * (.7 + .6 * r.random()), mats[i % len(mats)])


def liquid(name, *colors):
    return material(name, list(colors), (.35, .35, .35), detail=4, rough=.35, bump=.1, emit=.05)


def brew():
    """What boils in the round bottles."""
    return liquid("greenbrew", (12, 62, 22), (44, 124, 48), (130, 192, 92))


def flask(at, r, what, neck=.9, full=.78, clear=None, lip=None, collar=None, soft=False):
    """A bottle like a ball with a long neck, something bright in it."""
    if framed():
        return
    clear = clear or material("clearglass", [(44, 66, 66), (110, 140, 132), (176, 204, 190)], (.35, .35, .35), detail=4, rough=.35, bump=.1)
    zc, a1 = r * .97, math.asin(2 * full - 1)
    ball_ = lambda a: (r * math.cos(a), zc + r * .97 * math.sin(a))
    lathe(at, [ball_(-1.4 + (a1 + 1.4) * i / 8) for i in range(9)], what, 28)
    top = zc + r * .94
    lathe(at, [ball_(a1 + (1.22 - a1) * i / 6) for i in range(7)] + [(r * .3, top + r * .12), (r * .27, top + r * neck)], clear, 28)
    lathe((at[0], at[1], at[2] + top + r * neck - .4), [(r * .27, 0), (r * .42, .3), (r * .42, r * .16), (r * .2, r * .17)], lip or clear, 16)
    white = material("glint", [(250, 246, 226), (255, 255, 244)], bump=0, emit=.7) if soft else material("glint", [(250, 255, 255), (255, 255, 255)], bump=0, emit=.9)
    stone(Vector(at) + UP * zc + GLINT * r * .96, r * (.1 if soft else .15), white, .8, 1)
    if collar:
        hoop(at[:2], ball_(a1)[0] + .3, at[2] + ball_(a1)[1], max(.7, r * .09), collar, 26)


def ember():
    return [material("ember", [(200, 16, 0), (255, 60, 6), (255, 160, 40)], (.7, .7, .7), detail=3, bump=.3, emit=.5), material("coal", [(20, 14, 12), (60, 30, 24)], (.6, .6, .6), bump=.4)]


def embers(at, a, b, count=46, q=1.9, seed=2):
    """A bed of glowing coals."""
    if framed():
        return
    r = random.Random(seed)
    glow = ember()
    for i in range(count):
        s, w = math.sqrt((i + .5) / count), i * 2.4
        stone((at[0] + s * a * math.cos(w), at[1] + s * b * math.sin(w), at[2] + 1.6 * (1 - s) + r.random()), q * (.8 + .5 * r.random()), glow[r.random() > .8], .8, r.random() * 99)


def grate(x0, y0, x1, y1, z, mat, n=4, w=.95):
    """Iron bars over a fire."""
    if framed():
        return
    for i in range(n):
        t = (i + .5) / n
        stick((x0, y0 + (y1 - y0) * t, z), (x1, y0 + (y1 - y0) * t, z), w, mat, n=6, wobble=.02)
        stick((x0 + (x1 - x0) * t, y0, z + 1.2), (x0 + (x1 - x0) * t, y1, z + 1.2), w, mat, n=6, wobble=.02)


def wagon(at, size, wood, iron, fill):
    """A box on four wheels that stands on rails along x."""
    if framed():
        return
    x, y, z = at
    w, d, h = size
    crate((x, y, z + 3), size, wood, 0)
    for a in (-1, 1):
        beam((x + a * w / 2, y - d / 2 - .8, z + 3.4), (x + a * w / 2, y - d / 2 - .8, z + h + 4), 1.7, iron)
    beam((x - w / 2 - 1, y - d / 2 - 1, z + h + 3), (x + w / 2 + 1, y - d / 2 - 1, z + h + 3), 1.7, iron)
    beam((x - w / 2 - 1, y - d / 2 - 1, z + h + 3), (x - w / 2 - 1, y + d / 2 + 1, z + h + 3), 1.7, iron)
    for u in (-w * .28, w * .28):
        disc((x + u, y - d / 2 - 1.4, z + 2.6), (0, -1, 0), 3.8, iron)
    fill((x, y, z + h + 1.4), w / 2 - 1.6, d / 2 - 1.6)


def rails(x0, x1, y, wide, wood, iron):
    if framed():
        return
    n = max(2, round((x1 - x0) / 6))
    for i in range(n):
        x = x0 + (x1 - x0) * (i + .5) / n
        beam((x, y - wide / 2 - 3, .6), (x, y + wide / 2 + 3, .6), 2.3, wood)
    for k in (-1, 1):
        beam((x0, y + k * wide / 2, 2), (x1, y + k * wide / 2, 2), 1.6, iron)


def even(mat, low=.93, high=1.07):
    """The pieces of this material differ less in brightness."""
    n = next(x for x in mat.node_tree.nodes if x.type == "MAP_RANGE")
    n.inputs["To Min"].default_value, n.inputs["To Max"].default_value = low, high
    return mat


def crag():
    return material("crag", [(20, 18, 12), (64, 58, 40), (112, 104, 76), (170, 162, 128)], (4, 4, 4), detail=8, bump=.14, contrast=(.3, .72))


def slope(at, wide, rows, pitch, mat, seed=1, base=.36, spread=.24, tall=1.3, belly=1.3, row_=.42, light=.1):
    """Tiles in straight columns down a slope, each of its own colour, dark between them. `at(u, t)`: the place `u` from
    the middle, `t` of the way down; `wide(t)`: half its width there. `row_`: how dark the gaps between the rows are (0: black), `light`: how much
    lighter the upper end of a tile is."""
    pick = lambda i, j, k: noise.cell((i * 1.7 + seed, j * 2.3 + k * 9.1, seed * .37))
    most = max(wide(0), wide(1))
    nu, nv = int(most * 7), max(60, rows * 18)
    verts, tones, there = [], [], []
    for j in range(nv + 1):
        t = j / nv
        for i in range(nu + 1):
            u = (2 * i / nu - 1) * wide(t)
            v = t * rows + .12 * noise.noise((u * .2, seed, t * 3))
            row, c = min(math.floor(v), rows - 1), u / pitch + .5
            column = math.floor(c)
            v, c = v - row, c - column
            verts.append(at(u, t) + UP * (tall * v + belly * math.sin(math.pi * c) + .6 * pick(row, column, 1)))
            joint = max(0, min(1, (min(c, 1 - c) - .04) / .16, row_ + v * 4))
            tones.append((base + spread * pick(row, column, 2) + light * (1 - v)) * (.05 + .95 * joint))
            there.append(noise.cell((column * 1.3 + seed, 4.4, row // 2 * 1.7)) < .4)
    faces = [(q, q + 1, q + nu + 2, q + nu + 1) for j in range(nv) for i in range(nu) for q in (j * (nu + 1) + i,) if not framed() or there[q]]
    o = stage.mesh("tiles", verts, faces, mat)
    c = o.data.color_attributes.new("tone", "FLOAT_COLOR", "POINT")
    for i, q in enumerate(tones):
        c.data[i].color = (q, q, q, 1)
    g = 8
    mesh("under", [at((2 * i / g - 1) * wide(j / g), j / g) - UP for j in range(g + 1) for i in range(g + 1)],
         [(j * (g + 1) + i, (j + 1) * (g + 1) + i, (j + 1) * (g + 1) + i + 1, j * (g + 1) + i + 1) for j in range(g) for i in range(g)], M["dark"])


# ---- Romans -----------------------------------------------------------------------------------------------------------

def clay_roof(a, b, side, half, R, over, rows, tile, wood, gold=None, pitch=4.4, seed=3):
    """A gable roof of clay tiles in straight columns; `gold`: a timber along its ridge."""
    a, b, side = Vector(a), Vector(b), Vector(side)
    d, m, L = (b - a).normalized(), (a + b) / 2, (b - a).length / 2
    for k in (-1, 1):
        v = side * k * (half + over) - UP * R * (1 + over / half)
        slope(lambda u, t: m + d * u + v * t + UP * 1.2, lambda t: L, rows, pitch, tile, seed + k, .42, .32, 1.5, 1.3)
        for e in (-1, 1):
            beam(m + d * e * (L - 1.2) - UP * 2.4, m + d * e * (L - 1.2) + v - UP * 2, 2.6, wood)
        beam(a + v * .97 - UP * 2.2 + d * 2, b + v * .97 - UP * 2.2 - d * 2, 2.4, wood)
    if gold:
        beam(a - d * 1.5 + UP * 4, b + d * 1.5 + UP * 4, 4, gold)
    else:
        n = max(5, int(2 * L / 5.4))
        for i in range(n if few(.3) else 0):
            stick(a + (b - a) * (i / n) + UP * 1.6, a + (b - a) * ((i + 1.12) / n) + UP * 2.1, 2.1, tile, 2.5, .1, 9)


def dark_blocks():
    """Even grey blocks, as at the best houses of the Romans."""
    return [material(f"block{i}", c, (.9, .9, .9), detail=7, bump=.6) for i, c in enumerate((
        [(62, 64, 58), (128, 130, 118), (206, 206, 190)], [(48, 50, 46), (102, 104, 94), (172, 174, 158)], [(78, 72, 58), (150, 142, 120), (222, 214, 190)]))]


def gems_roman():
    """A stone house whose gable looks at us; below it a vault behind a heavy frame of timber leads into the hill, a wagon full of
    cut stones comes out of it, crystals grow from the rock beside it."""
    _, clay, ridge, brick, slate, red = rome()
    stones, white, wood, gold = dark_blocks(), lime(), works3.trim(), works3.goldwood()
    glass = material("pane", [(20, 34, 110), (50, 80, 190), (150, 180, 250)], (.3, .3, .3), rough=.3, bump=.1)
    gems = gem_paints()
    W, D, H, R = 54, 44, 34, 22
    m = D / 2
    a, b = gabled(0, 0, W, D, H, R, stones, clay, ridge, "x", 7, 7, 8, 15, 21, skip=lambda n, s, z: n == 0 and 9 < s < 35 and z < 27, bare=True)
    clay_roof(a, b, (0, 1, 0), m, R, 7, 8, clay, wood, gold)
    for x, y in ((-.6, -.6), (W + .6, -.6), (-.6, D + .6)):
        quoins(x, y, H, white, 0, 6.8, 5)
    beam((-2.4, -5, H - 1), (-2.4, D + 5, H - 1), 4, wood)
    beam((-3, -1.8, H - 2), (W + 3, -1.8, H - 2), 3.2, wood)
    beam((-2.4, m, H), (-2.4, m, H + R - 3), 3.4, wood)
    for k in (-1, 1):
        beam((-2.4, m + k * 16, H), (-2.4, m + k * 1.6, H + 15), 3, wood)
    planks((8, -30, 0), M["plank"], 4)
    # the frame before the way in, with its slanting props
    x = -15
    mesh("inside", [(1, m - 13, 0), (1, m + 13, 0), (1, m + 13, 28), (1, m - 13, 28)], [(0, 1, 2, 3)], M["dark"])
    for k in (-1, 1):
        for u in (x, -2):
            beam((u, m + k * 13, 0), (u, m + k * 13, 27), 4.6, wood)
        beam((x - 11, m + k * 13, 0), (x - 1, m + k * 13, 21), 3.8, gold)
        beam((x - 1, m + k * 13, 27.5), (0, m + k * 13, 27.5), 3.8, wood)
        if few(.5):
            box((-8, m + k * 13.4, 0), (11, 3.4, 13), stones[0], wear=.6)
    beam((x, m - 18, 28), (x, m + 18, 28), 5, wood)
    if not framed():
        boards(((x - 4, m + 17, 30.4), (x - 4, m - 17, 30.4), (0, m - 17, 32.4), (0, m + 17, 32.4)), 4, M["plank"], 1.5, gap=.08, ragged=.08)
    rails(-46, 0, m, 11, M["beam"], M["iron"])
    wagon((-34, m, 2), (19, 15, 10), M["plank"], M["iron"], lambda p, u, v: jewels(p, u, v, 6, gems, 15, 4.2))
    # a side wing with a window
    x0, x1, y, h = 26, 50, -17, 21
    for n, w in enumerate(shaft(x0, y, x1, 0, 0, h)):
        back(w)
        if n != 2 or framed():
            blocks(w, stones, 5, 8, 2, even=.4, gap=.09)
    for p in ((x0 - .5, y - .5), (x1 + .5, y - .5)):
        quoins(*p, h, white, 0, 6.2, 5)
    skeleton(x0 + 1, y + 1, x1 - 1, -1, (h - 1,), 3, wood)
    c, v = Vector(((x0 + x1) / 2, 1, h + 14)), Vector((0, y - 5, -14))
    slope(lambda u, t: c + Vector((1, 0, 0)) * u + v * t + UP, lambda t: (x1 - x0) / 2 + 4, 4, 4.4, clay, 17, .42, .32, 1.5, 1.3)
    beam((x0 - 4, y - 3, h + .6), (x1 + 4, y - 3, h + .6), 2.4, wood)
    for x in (x0 - 3, x1 + 3):
        beam((x, y - 3, h), (x, 0, h + 12), 2.4, wood)
    window(((x0 + x1) / 2, y - .4, 7), 1, 9, 12, wood, glass, 2, True)
    chimney((W * .62, D * .74, H + R - 15), 20, stones, slate, 10, 12)
    druse((-9, D + 15, 8), (15, 15, 18), crag(), gems, 8, 7, 3.0, 18)
    boulder((-24, D + 13, 3), (9, 9, 8), crag(), 12)
    boulder((W + 10, D - 10, 7), (12, 14, 15), crag(), 3)


def lab_roman():
    """The alchemist's house: a round bottle boils on a hearth of bricks and drips through a copper pipe into a cask; behind the
    long hall stands a higher house with a round window."""
    _, clay, ridge, brick, slate, red = rome()
    stones, white, wood, gold = dark_blocks(), lime(), works3.trim(), works3.goldwood()
    glass = material("pane", [(20, 34, 110), (50, 80, 190), (150, 180, 250)], (.3, .3, .3), rough=.3, bump=.1)
    copper = shine("copper", [(120, 44, 4), (216, 104, 22), (255, 190, 90)], .45, .3)
    W, D, H, R = 40, 60, 33, 19
    a, b = gabled(0, 0, W, D, H, R, stones, clay, ridge, "y", 6, 7, 8, 14, 11, skip=lambda n, s, z: n == 1 and 11 < s < 28 and z < 26, bare=True)
    clay_roof(a, b, (1, 0, 0), W / 2, R, 7, 7, clay, wood, gold)
    for x, y in ((-.6, -.6), (W + .6, -.6), (-.6, D + .6)):
        quoins(x, y, H, white, 0, 6.6, 5)
    beam((-3, -1.8, H - 1), (W + 3, -1.8, H - 1), 3.6, wood)
    beam((-1.8, -3, H - 2), (-1.8, D + 3, H - 2), 3.2, wood)
    beam((W / 2, -2, H), (W / 2, -2, H + R - 3), 3, wood)
    planks((13, -28, 0), M["plank"], 4)
    boarded_door(12, 27, 25, red, wood)
    # the higher house behind it, its gable over the roof of the hall
    x0, x1, y0, y1, T, Q = W - 6, W + 28, 12, 46, 50, 17
    for n, w in enumerate(shaft(x0, y0, x1, y1, 0, T)):
        back(w)
        blocks(w, stones, 5, 8.4, 2, even=.4, gap=.09)
    for p in ((x1 + .4, y0 - .4), (x0 - .4, y0 - .4)):
        quoins(*p, T, white, 0, 6, 5)
    skeleton(x0 + 1, y0 + 1, x1 - 1, y1 - 1, (30, T - 1), 3.2, wood)
    m = (y0 + y1) / 2
    for x in (x0, x1):
        tri = [(x, y1, T), (x, y0, T), (x, m, T + Q)]
        mesh("inside", tri, [(0, 1, 2)], M["dark"])
        if not framed():
            n = 4
            for i in range(n):
                k = lambda z: (y1 - y0) / 2 * (1 - z / Q)
                z = Q * i / n
                r = k(z + Q / n * .55)
                blocks(((x, m + r, T + z), (x, m - r, T + z), (x, m - r, T + z + Q / n), (x, m + r, T + z + Q / n)), stones, 5, 8, 1.8, even=.4, gap=.09, wrap=0)
    clay_roof((x0 - 5, m, T + Q + 1.5), (x1 + 5, m, T + Q + 1.5), (0, 1, 0), (y1 - y0) / 2, Q, 6, 6, clay, wood, gold, seed=8)
    window((x0 - .6, m, T - 5), 0, 9, 12, wood, glass, 2, True)
    window(((x0 + x1) / 2 + 4, y0 - .4, 25), 1, 9, 13, wood, glass, 2, True)
    chimney((x1 - 10, m + 8, T + Q - 14), 20, brick, slate)
    # the hearth with the bottle, a pipe leads into the cask
    c = (-19, 34)
    bricks(c, [(14, 0), (13, 11)], brick, 3.4, 5.6, 3.2, filled=False)
    if not framed():
        bricks(c, [(14.4, 11), (14.2, 14)], [white, stones[0]], 3, 6, 4, filled=False)
        lathe((*c, 0), [(12, 9)], M["dark"], 20, name="inside")
        embers((*c, 9), 10, 10, 60)
        grate(c[0] - 13, c[1] - 13, c[0] + 13, c[1] + 13, 15.4, M["iron"], 5)
        flask((*c, 16.6), 9.6, brew(), .7, lip=copper, collar=copper)
        t, e = Vector((*c, 16.6 + 9.6 * 2.66)), Vector((-15, 7, 17))
        curve([t, t + UP * 4 + (e - t) * .08, t + (e - t) * .34 + UP * 5, t + (e - t) * .75 + UP * 3, e + UP * 5, e], 1.9, copper, 9, 0)
    cask((-15, 7, 0), 7.2, 15, (M["plank"], M["beam"]), M["iron"], full=brew())
    # jars of clay beside the door
    clay_ = material("jar", [(70, 28, 6), (146, 72, 24), (214, 130, 70)], (.4, .4, .4), detail=5, bump=.4)
    if not framed():
        for x, y, q in ((37, -8, 1.0), (47, -5, .8)):
            lathe((x, y, 0), fine([(3 * q, 0), (6.2 * q, 6 * q), (6.4 * q, 10 * q), (3 * q, 14.6 * q), (2.8 * q, 16.4 * q), (4 * q, 18 * q)]), clay_, 22)


# ---- Egyptians --------------------------------------------------------------------------------------------------------

def lab_egypt():
    """A stepped house of golden blocks; before it a walled fire with a great round bottle on it, from which a thick copper pipe
    climbs into the upper storey; a smaller bottle stands on a ledge."""
    mats, trim_, teeth = works3.egypt()
    teal = teals()
    lemon = material("lemon", [(176, 128, 6), (236, 196, 30), (255, 236, 110)], (.5, .5, .5), detail=3, bump=.2)
    bands = [teal[0], lemon]
    sand = material("sand", [(116, 86, 50), (178, 144, 100), (226, 196, 154)], (.7, .7, .7), detail=7, bump=.5)
    copper = shine("copper", [(80, 26, 6), (164, 66, 22), (240, 148, 84)], .45, .3)
    bronze = shine("bronze", [(70, 42, 14), (138, 92, 40), (206, 156, 86)], .5, .3)
    W, D, H, I = 58, 58, 33, 8
    skeleton(3, 3, W - 3, D - 3, (H - 1,), 4, M["beam"], I)
    planks((10, -30, 0), M["plank"], 4)
    walls_(W, D, H, I, mats, trim_, (1, 16, 43, 29), fans=0, big=(9, 15), gap=.08)
    for q, z, w in ((1.6, 0, 3), (3, 2.6, 3.4)):
        for (a, b), (c, d) in (((I - q, I - q), (W - I + q, I - q)), ((I - q, I - q), (I - q, D - I + q))):
            if few(.6):
                beam((a, b, H - 4 + z), (c, d, H - 4 + z), w, trim_)
    crown(I - 2, I - 2, W - I + 2, D - I + 2, H, trim_, bands, sand, 4, M["plank"], 7, 4.2)
    turret((W / 2 + 2, D / 2 + 3, H + 8), 33, 13, mats, trim_, bands, sand)
    gate((29.5, 1.6, 0), (0, -1), 27, 28, mats, trim_, 23, slats=3.4)
    warm = material("warmglass", [(74, 74, 54), (142, 142, 108), (214, 208, 168)], (.35, .35, .35), detail=4, rough=.35, bump=.1)
    # the fire
    x0, x1, y0, y1, h = -32, -3, 23, 50, 11
    slab = works3.footing()
    for q, z in ((8, 0), (5.4, 2.4)):
        box(((x0 + x1) / 2, (y0 + y1) / 2, z), (x1 - x0 + 2 * q, y1 - y0 + 2 * q, 2.6), slab, wear=1.6)
        box((-10, 8.5, z), (18 + 2 * q, 21 + 2 * q, 2.6), slab, wear=1.6)
    for w in shaft(x0, y0, x1, y1, 0, h):
        blocks(w, mats[0], 6, 11, 2.6, even=.6, gap=.08)
    for p, q in (((x0, y0), (x1, y0)), ((x0, y0), (x0, y1)), ((x0, y1), (x1, y1))):
        if few(.5):
            beam((*p, h + .4), (*q, h + .4), 3.4, trim_)
    c = ((x0 + x1) / 2 - 1, (y0 + y1) / 2)
    z = 1 if framed() else 8
    mesh("bed", [(x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)], [(0, 1, 2, 3)], M["dark"])
    if not framed():
        embers((*c, 8), 12, 10.6, 80)
        grate(x0 - 1, y0 - 1, x1 + 1, y1 + 1, h + 2.6, bronze, 4, 1.2)
        flask((*c, h + 4), 12, liquid("teal", (8, 50, 46), (22, 100, 88), (96, 166, 134)), .7, .76, warm, trim_, trim_, True)
        t, e = Vector((*c, h + 4 + 12 * 2.62)), Vector((W / 2 - 9, 36, H + 19))
        curve([t, t + UP * 9 + (e - t) * .02, t + UP * 15 + (e - t) * .16, t + (e - t) * .5 + UP * 13, e + UP * 1], 3, copper, 10, 0)
        for u in (t + UP * 1.6, e + (t - e) * .08):
            lathe(u - UP * 1.4, [(3.6, 0), (4.4, .6), (4.4, 2.2), (3.6, 2.8)], trim_, 16)
    # the ledge
    for w in shaft(-19, -2, -5, 19, 0, 8):
        blocks(w, mats[0], 6, 9, 2.4, even=.6, gap=.08)
    if not framed():
        box((-12, 8.4, 8), (17, 24, 2.4), trim_, wear=.4)
        flask((-13, 8, 10.4), 7.2, liquid("amber", (110, 34, 6), (184, 84, 20), (236, 160, 84)), .8, .74, warm, trim_, trim_, True)


# ---- Asians -----------------------------------------------------------------------------------------------------------

def tiles(name, colors):
    """Clay whose colour follows the single tile."""
    return straw_colors(name, colors, (.6, .6, .6), 1.3, 3)


def cathay():
    """dark red wood, golden wood, golden bars, grey stones, white plaster, white stones."""
    maroon = even(material("maroon", [(54, 12, 12), (112, 34, 28), (164, 70, 54)], (.6, .6, .06), detail=5, bump=.5), .85, 1.15)
    gold = even(material("goldwood", [(150, 84, 6), (222, 142, 24), (255, 194, 64)], (.6, .6, .1), detail=4, bump=.3))
    lattice = even(material("lattice", [(104, 70, 10), (156, 112, 26), (196, 148, 48)], (.6, .6, .1), detail=4, bump=.3))
    ashlar = [material(f"ashlar{i}", c, (.6, .6, .6), detail=6, bump=.6) for i, c in enumerate((
        [(58, 60, 52), (108, 112, 98), (160, 162, 142)], [(76, 80, 70), (138, 142, 124), (198, 198, 180)], [(50, 60, 48), (90, 104, 84), (134, 144, 118)]))]
    white = even(material("white", [(204, 192, 170), (232, 224, 206), (250, 246, 234)], (.4, .4, .4), detail=3, bump=.1))
    chalk = material("chalk", [(120, 116, 112), (196, 190, 184), (250, 246, 240)], (.5, .5, .5), detail=5, bump=.4)
    return maroon, gold, lattice, ashlar, white, chalk


def crimson():
    """The colder dark red of the timber of their better houses."""
    return even(material("crimsonwood", [(46, 8, 20), (104, 24, 46), (158, 58, 78)], (.6, .6, .06), detail=5, bump=.5), .85, 1.15)


def hipped(m, half, flat, z0, z1, rows, tile, wood, line=None, knob=None, top=None, ring=None, sag=1.2, turnup=3.0, horn=9.0, pitch=4.2, seed=1, **more):
    """Four slopes of tiles round a rectangle of `flat` (half its lengths) down to `half`. The hips go on as horns beyond the
    corners. `line`: a painted edge; `knob`: ends of rafters below it; `top`: paint on the horns; `ring`: rings round them."""
    m = Vector((m[0], m[1], 0))
    for k in range(4):
        e = Vector(((1, 0, 0), (0, 1, 0), (-1, 0, 0), (0, -1, 0))[k])
        f = Vector((-e.y, e.x, 0))
        H, F = (half[k % 2], flat[k % 2])
        Hs, Fs = half[1 - k % 2], flat[1 - k % 2]
        wide = lambda t: Fs + (Hs - Fs) * t
        rise = lambda s, t: z1 + (z0 - z1) * t - sag * 4 * t * (1 - t) + turnup * abs(s) ** 5 * t * t
        at = lambda u, t: m + e * (F + (H - F) * t) + f * u + UP * rise(u / max(wide(t), .1), t)
        slope(at, wide, rows, pitch, tile, seed + k, **more)
        edge = [at(Hs * (i / 5 - 1), 1) for i in range(11)]
        curve([p + e * .5 - UP * .2 for p in edge], 1.15, line or wood, 7, 0)
        curve([p - e * .8 - UP * 2.4 for p in edge], 1.5, wood, 7, 0)
        if knob:
            n = max(3, round(2 * Hs / 6.6))
            for i in range(n):
                if few(.4):
                    box(at(Hs * (2 * (i + .5) / n - 1) * .97, 1) - e * .4 - UP * 6.4, (3.3, 3.3, 3.3), knob, wear=.4)
        d = e + f
        c = lambda t: at(wide(t), t) + UP * 1.7
        out = Vector((e + f)).normalized()
        q = [c(t) for t in (0, .3, .6, .85, 1)] + [c(1) + out * horn * .5 + UP * 1.1, c(1) + out * horn + UP * 3.4]
        curve(q, 2.0, wood, 8, .02, 1.8)
        if top and not framed():
            curve([p + UP * 1.7 for p in q[3:]], 1.35, top, 7, 0)
        if ring and not framed():
            for t in (.97,):
                box(c(t) - UP * 2.4, (4.6, 4.6, 4.8), ring, math.atan2(out.y, out.x), wear=.2)


def crest(m, half, z0, z1, rows, tile, wood, white, ring=None, top=None, along="y", over=3.0, pitch=4.2, seed=5, rise=6.0, **more):
    """The gabled part on top of a hipped roof, its ridge along `along`, with ribs, rings and rising ends."""
    m = Vector((m[0], m[1], 0))
    f = Vector((0, 1, 0)) if along == "y" else Vector((1, 0, 0))
    e = Vector((1, 0, 0)) if along == "y" else Vector((0, -1, 0))
    w, L = half
    lift = lambda u: 2.6 * abs(u / (L + over)) ** 3
    for side in (-1, 1):
        at = lambda u, t: m + e * side * (w + 2.5) * t + f * u * side + UP * (z1 + (z0 - z1) * t - 1.8 * 4 * t * (1 - t) + lift(u))
        slope(at, lambda t: L + over, rows, pitch, tile, seed + side, **more)
        for s in (-1, 1):
            curve([at(s * (L + over), t) + UP * 1.6 for t in (0, .3, .6, .85, 1.12)], 1.9, wood, 8, .02)
    for s in (-1, 1):
        c = [m + f * s * L + e * w + UP * z0, m + f * s * L - e * w + UP * z0, m + f * s * L + UP * z1]
        if (c[1] - c[0]).cross(c[2] - c[0]).dot(f * s) < 0:
            c = [c[1], c[0], c[2]]
        mesh("wall", c, [(0, 1, 2)], white)
        beam(c[0] + f * s + UP, c[1] + f * s + UP, 2.4, wood)
        beam((c[0] + c[1]) / 2 + f * s, c[2] + f * s, 2.2, wood)
    a, b = m - f * (L + over) + UP * z1, m + f * (L + over) + UP * z1
    q = [a + (b - a) * s + UP * (2.6 * min(1, abs(2 * s - 1)) ** 3 + 2 + k) for s, k in ((-.22, rise), (-.08, rise * .25), (.08, 0), (.3, 0), (.7, 0), (.92, 0), (1.08, rise * .25), (1.22, rise))]
    curve(q, 2.2, wood, 8, .02)
    if top and not framed():
        curve([p + UP * 1.8 for p in q], 1.4, top, 7, 0)
    if ring and not framed():
        for s in (.36, .64):
            box(a + (b - a) * s + UP * .2, (4.4, 3, 5) if along == "y" else (3, 4.4, 5), ring, wear=.2)


def upright(a, b, w, mat):
    """A post with its middle on the line from a to b (`beam` stands a post one breadth behind that line)."""
    a, b = Vector(a), Vector(b)
    back_ = Vector((0, w, 0))
    beam(a - back_, b - back_, w, mat)


def corners(points, z0, z1, w, mat):
    for x, y in points:
        upright(Vector((x, y, z0)), Vector((x, y, z1)), w, mat)


def panels(wall, bays, white, wood, bars, doors=(), windows=(), rail=.34, w=2.8, braces=()):
    """White panels between posts and rails; bays with a door or a window of thick golden bars; `braces`: bays with slanting timbers."""
    at = pane(*wall)
    n = (at(1, 0) - at(0, 0)).cross(at(0, 1) - at(0, 0)).normalized()
    back(wall, M["dark"], .4)
    for i in range(bays):
        a, b = i / bays, (i + 1) / bays
        parts = [(0, 1, i in doors)] if i in doors else [(0, rail, False), (rail, 1, i in windows)]
        for t0, t1, barred in parts:
            c = [at(a, t0), at(b, t0), at(b, t1), at(a, t1)]
            if barred:
                back(c, M["brown"], -.3)
                across, up = 3, 5 if t0 == 0 else 3
                if not framed():
                    for k in range(across + 1):
                        upright(c[0].lerp(c[1], k / across) + n * .8, c[3].lerp(c[2], k / across) + n * .8, 2.0, bars)
                    for k in range(up + 1):
                        beam(c[0].lerp(c[3], k / up) + n * .8, c[1].lerp(c[2], k / up) + n * .8, 2.0, bars, 1.4)
            elif not framed():
                mesh("panel", [p + n * .5 for p in c], [(0, 1, 2, 3)], white)
        if i in braces and not framed():
            for k in range(2):
                beam(at(a + (b - a) * k / 2, rail) + n, at(a + (b - a) * (k + 1) / 2, 1) + n, 2.2, wood)
    for i in range(bays + 1):
        upright(at(i / bays, 0) + n * .9, at(i / bays, 1) + n * .9, w, wood)
    for t in (.02, rail, 1):
        beam(at(0, t) + n * 1.1, at(1, t) + n * 1.1, w * .9, wood)


def gems_asian():
    """The head of a shaft: a house of plaster and red wood on high walls of stone, with a small upper storey; a black way in
    under a hood of dark slats, out of which comes a wagon full of cut stones; crystals grow in the rock behind."""
    _, gold, lattice, _, white, chalk = cathay()
    maroon = crimson()
    ashlar = [material(f"block{i}", c, (.6, .6, .6), detail=6, bump=.6) for i, c in enumerate((
        [(64, 68, 54), (126, 132, 110), (186, 190, 162)], [(82, 86, 72), (154, 158, 136), (212, 212, 190)], [(56, 66, 48), (108, 122, 92), (158, 168, 132)]))]
    tile = tiles("tile", [(4, 12, 9), (34, 60, 46), (68, 108, 78), (106, 142, 104), (178, 204, 162)])
    plum = tiles("plum", [(12, 2, 4), (54, 12, 12), (98, 28, 20), (146, 62, 30)])
    gems, rock = gem_paints(), crag()
    W, B, F = 48, 18, 48
    for n, w in enumerate(shaft(0, 0, W, W, 0, B)):
        back(w)
        blocks(w, ashlar, 7, 12, 1.8, even=.4, gap=.1, skip=(lambda s, z: 11 < s < 35) if n == 0 else None)
    for x, y in ((-.6, -.6), (W + .6, -.6), (-.6, W + .6)):
        quoins(x, y, B, chalk, 0, 6.8, 5)
    for n, w in enumerate(shaft(0, 0, W, W, B, F)):
        panels(w, 5, white, maroon, lattice, (), ((0, 4) if n == 0 else (1, 3)) if n < 2 else (), .32, 2.8)
    corners(((-.8, -.8), (W + .8, -.8), (-.8, W + .8), (W + .8, W + .8)), B, F, 4, maroon)
    skeleton(1, 1, W - 1, W - 1, (B, F - 2), 3, maroon)
    for p, q in (((-1.6, -3), (-1.6, W + 3)), ((-3, -1.6), (W + 3, -1.6))):
        beam((*p, B), (*q, B), 3.2, maroon)
    planks((14, -34, 0), M["plank"], 4)
    c = (W / 2, W / 2)
    hipped(c, (W / 2 + 7.5, W / 2 + 7.5), (12, 12), F + 1, F + 12, 4, tile, maroon, gold, gold, gold, None, horn=7, spread=.2)
    # the upper storey
    a, b, z = W / 2 - 14, W / 2 + 14, F + 7
    for n, w in enumerate(shaft(a, a, b, b, z, z + 20)):
        panels(w, 3, white, maroon, lattice, (), (1,) if n < 2 else (), .2, 2.6)
    hipped(c, (19.5, 19.5), (8, 8), z + 21, z + 28, 3, tile, maroon, gold, gold, gold, None, horn=7)
    crest(c, (8, 8), z + 27, z + 39, 3, tile, maroon, white, gold, gold, rise=5)
    # the way in: black, between heavy posts, under a hood
    x0, y0, y1, h = -13, 9, 37, 24
    m = (y0 + y1) / 2
    mesh("inside", [(-1, y0 + 3, 0), (-1, y1 - 3, 0), (-1, y1 - 3, 27), (-1, y0 + 3, 27)], [(0, 1, 2, 3)], M["dark"])
    for y in (y0, y1):
        beam((-2, y, 0), (-2, y, 27), 4.6, maroon)
        beam((x0, y, 0), (x0, y, h), 4.6, maroon)
        beam((x0, y, h - 1), (0, y, h + 5), 3, maroon)
        beam((x0 - 10, y, 0), (x0 - 1, y, h - 7), 3.2, maroon)
    beam((x0, y0 - 5, h + 1), (x0, y1 + 5, h + 1), 4, maroon)
    L = (y1 - y0) / 2 + 5
    at = lambda u, t: Vector((-1 - 17 * t, m + u, h + 11 - 8 * t - 2 * t * (1 - t) + 2 * abs(u / L) ** 5 * t))
    slope(at, lambda t: L, 2, 4.4, plum, 9, .34, .3)
    for t in (.04, .98):
        beam(at(-L - 2, t) + UP * 1.6, at(L + 2, t) + UP * 1.6, 2.2, maroon)
    for i in range(6 if not framed() else 0):
        box(at(L * (2 * (i + .5) / 6 - 1), .97) - UP * 5, (3.2, 3.2, 3.2), gold, wear=.4)
    rails(-52, 4, m, 11, M["beam"], M["iron"])
    wagon((-38, m, 2), (17, 14, 9), M["plank"], M["iron"], lambda p, u, v: jewels(p, u, v, 6, gems, 15, 4.0))
    druse((-9, W + 12, 5), (13, 13, 17), rock, gems, 8, 7, 3.0, 17)
    boulder((W + 10, 14, 5), (10, 11, 11), rock, seed=3)
    boulder((W + 9, -3, 2), (7, 7, 6), rock, seed=13)


def lab_asian():
    """A hall of plaster and red wood with a lower wing; a round bottle stands over a fire before it, a pipe leads from it over a
    brass gourd into the roof."""
    maroon, gold, lattice, ashlar, white, chalk = cathay()
    tile = tiles("tile", [(10, 14, 16), (52, 62, 66), (98, 112, 108), (138, 150, 132), (196, 202, 182)])
    plum = tiles("plum", [(12, 2, 4), (58, 12, 14), (104, 28, 20), (150, 62, 28)])
    brass = shine("brass", [(70, 42, 0), (166, 120, 12), (244, 208, 60)], .4, .4)
    copper = shine("copper", [(120, 44, 4), (216, 104, 22), (255, 190, 90)], .45, .3)
    W, D, H = 42, 52, 46
    for n, w in enumerate(shaft(0, 0, W, D, 0, H)):
        panels(w, 5 if n == 0 else 4, white, maroon, lattice, (1,) if n == 1 else (), ((1, 3) if n == 0 else (3,)) if n < 2 else ())
    corners(((-.8, -.8), (W + .8, -.8), (-.8, D + .8), (W + .8, D + .8)), 0, H, 4.2, maroon)
    skeleton(1, 1, W - 1, D - 1, (H - 2,), 3, maroon)
    for x, y in ((-1, -1), (-1, D + 1), (W + 1, -1)):
        for z in (9, H - 8):
            if few(.4) and not framed():
                box((x, y, z), (5.2, 5.2, 2.6), gold, wear=.2)
    planks((10, -34, 0), M["plank"], 4)
    c = (W / 2, D / 2)
    hipped(c, (W / 2 + 8, D / 2 + 8), (12, 17), H + 1, H + 11, 4, tile, maroon, gold, gold, None, gold, horn=9)
    crest(c, (11, 16), H + 10, H + 27, 5, tile, maroon, white, gold)
    # the wing at the right, its roof of dark red slats
    x1, y0, y1, h = W + 24, -14, 14, 24
    for n, w in enumerate(shaft(W, y0, x1, y1, 0, h)):
        if n in (0, 1, 2):
            panels(w, 2 if n else 1, white, maroon, lattice, (), (1,) if n == 1 else (), .34, 2.6)
    corners(((W - .6, y0 - .6), (x1 + .6, y0 - .6), (x1 + .6, y1 + .6)), 0, h, 3.8, maroon)
    m = (y0 + y1) / 2
    at = lambda s: lambda u, t: Vector(((W + x1) / 2 - 3 + u, m + s * 20 * t, h + 13 - 12 * t))
    for s in (-1, 1):
        slope(at(s), lambda t: 17, 3, 4.4, plum, 12 + s)
        curve([at(s)(17, t) + UP * 1.6 for t in (0, .4, .8, 1.14)], 1.7, maroon, 7, .02)
        beam(at(s)(-17, 1) - UP * 1.4, at(s)(17, 1) - UP * 1.4, 2.2, gold)
    curve([at(1)(-15, 0) + UP * 2, at(1)(8, 0) + UP * 2, at(1)(17, 0) + UP * 3, at(1)(23, 0) + UP * 6], 2, maroon, 8, .02)
    # the fire below the bottle
    f = (-22, 12)
    bricks(f, [(12.6, 0), (11.6, 11)], ashlar, 4.4, 7, 3.2, filled=False)
    if not framed():
        lathe((*f, 0), [(10.6, 9)], M["dark"], 20, name="inside")
        embers((*f, 9), 8.6, 8.6, 50)
        hoop(f, 12, 11.6, 1.3, maroon, 22)
        for i in range(3):
            a = 2.4 + i * 2.094
            stick((f[0] + 11 * math.cos(a), f[1] + 11 * math.sin(a), 11), (f[0] + 6 * math.cos(a), f[1] + 6 * math.sin(a), 18), 1.3, M["iron"], n=7)
        flask((*f, 14), 9.6, brew(), .7, .78, lip=brass, collar=brass)
        # the gourd
        s = (-15, 40)
        bricks(s, [(9.6, 0), (9, 8)], ashlar, 4, 6, 3, filled=False)
        lathe((*s, 7), fine([(7, 0), (9.8, 3), (10.6, 8), (8.2, 13), (4, 16), (3.6, 18), (6, 21), (4.8, 25), (.3, 26.6)]), brass, 28)
        for z, r in ((8, 10.8), (17, 4.2)):
            hoop(s, r, 7 + z, .9, copper, 20)
        for i in range(12):
            a = 2 * math.pi * i / 12
            for r, z in ((10.5, 13), (8.6, 19)):
                stone((s[0] + r * math.cos(a), s[1] + r * math.sin(a), z), .9, brass, 1, 3)
        t, e = Vector((*f, 14 + 9.6 * 2.68)), Vector((*s, 7 + 24))
        curve([t, t + UP * 4 + (e - t) * .12, t.lerp(e, .5) + UP * 8, e + UP * 5 - (e - t) * .1, e], 1.7, copper, 9, 0)
        r = Vector((3, 44, H + 4))
        curve([e, e + UP * 9, e + UP * 17 + (r - e) * .15, r + UP * 8 - (r - e) * .1 * 1, r], 2.2, copper, 9, 0)


def antlers(at, size, mat, side, look):
    """A skull with two branched antlers."""
    if framed():
        return
    o, a, c = Vector(at), Vector(side), Vector(look)
    P = lambda u, w, k=0.0: o + (a * u + UP * w + c * k) * size
    for m in (-1, 1):
        main = [(1, 0, 0), (4.2, 2.2, .6), (7.4, 5.4, 1), (9, 10, .6), (8, 15, 0)]
        curve([P(m * u, w, k) for u, w, k in main], 1.3 * size, mat, 8, .04, .8 * size)
        for (u, w, k), (p, q) in ((main[1], (3.2, 7.6)), (main[2], (5, 12)), (main[3], (12.6, 13.6))):
            stick(P(m * u, w, k), P(m * p, q, k + .5), 1.05 * size, mat, .6 * size, .04, 7)
    stone(P(0, -1, .6), 2.3 * size, mat, 1, 3)
    stone(P(0, -4.6, 1.6), (1.5 * size, 1.5 * size, 2.8 * size), mat, 1, 4)


def doe(a, b):
    """A pale skin with a dark back."""
    k = abs(a) / 7 + .4 * noise.noise((a * .3, b * .3, 6))
    return (240, 206, 146) if k > 1.3 else (218, 168, 98) if k > .34 else (132, 72, 28)


def hunter_asian():
    """A long house of plaster and red timber on a foot of stones; beside the door a pale hide is
    stretched in a frame with antlers on it, a bow leans at the wall."""
    _, gold, lattice, ashlar, white, chalk = cathay()
    wood = crimson()
    tile = tiles("tile", [(4, 10, 8), (36, 56, 42), (78, 102, 76), (118, 140, 108), (190, 204, 170)])
    W, D, F, H = 46, 60, 5, 53
    for n, w in enumerate(shaft(-1, -1, W + 1, D + 1, 0, F)):
        back(w)
        blocks(w, ashlar, 5, 8, 2.2, even=.5, gap=.1)
    for n, w in enumerate(shaft(0, 0, W, D, F, H)):
        panels(w, 5 if n in (0, 2) else 4, white, wood, lattice, (2,) if n == 0 else (), (3,) if n == 0 else (1,) if n == 1 else (), .34, 3.4)
    corners(((-1, -1), (W + 1, -1), (-1, D + 1), (W + 1, D + 1)), 0, H, 5.4, wood)
    skeleton(1, 1, W - 1, D - 1, (H - 2,), 3, wood)
    planks((14, -28, 0), M["plank"], 4)
    c = (W / 2, D / 2)
    hipped(c, (W / 2 + 9, D / 2 + 9), (13, 21), H + 1, H + 12, 4, tile, wood, gold, gold, None, gold, horn=7, base=.35, spread=.2, row_=.42, light=.12)
    crest(c, (12, 20), H + 11, H + 31, 5, tile, wood, white, gold, rise=7, base=.35, spread=.2, row_=.42, light=.12)
    # the hide in its frame
    x, y0, y1, h = -24, 36, 69, 34
    for y in (y0, y1):
        beam((x, y, 0), (x, y, h + 3), 4, wood)
        beam((x + 11, y, 0), (x + 1, y, h - 8), 2.8, wood)
    for z in (4, h):
        beam((x - 1, y0 - 4, z), (x - 1, y1 + 4, z), 3.4, wood)
    m = (y0 + y1) / 2
    antlers((x - 3, m, h + 5), 1.25, M["bone"], (0, 1, 0), (-1, 0, 0))
    if not framed():
        at = lambda a, b, c=0: Vector((x - 2 - c, m - a * 1.12, 31 + b * .78))
        skin(PAW, at, doe)
        for a, b in ((3, .4), (10.6, -4), (13, -24), (-3, .4), (-10.6, -4), (-13, -24)):
            p = at(a, b, .6)
            stick(p, (p.x, p.y + (3 if a < 0 else -3), p.z + (2.4 if b > -9 else -2.4)), .6, M["rope"], n=5)
    bow((-3.6, 12, 4), (0, -1, 0), (0, 0, 1), 25, M["brown"], 1.4)


UNIT = dict(gems_roman=1.0, gems_asian=1.0, lab_roman=1.0, lab_egypt=1.06, lab_asian=1.0, hunter_asian=1.0)

if __name__ == "__main__":
    args = sys.argv[sys.argv.index("--") + 1:]
    out, names, what = args[:3]
    times, samples = int(args[3]) if len(args) > 3 else 4, int(args[4]) if len(args) > 4 else 40
    # several names with commas between them: one after another, each as if it were alone
    for who in names.split(","):
        reset()
        stage.BALL.clear()
        stage.rnd.seed(7)
        paints()
        STATE["frame"] = what == "frame"
        globals()[who]()
        print("built", who, len(bpy.context.scene.objects), flush=True)
        finish(out, f"{who}-{what}", times, samples, UNIT[who], (220, 200), (108, 156))
