# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""All pictures of the skin, one after the other: blender -b --python pieces.py -- OUT [SAMPLES] [NAME …]
(a name may end in *); those that are there already are left as they are. Every piece is a function with its size in units; around it is room for its shadow. One unit is one
pixel of a screen with 1080 lines. `cut.py` makes the files of the skin out of the renderings."""
import json
import os
import sys
import time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import kit
from kit import *
from things import *

PIECES = {}


def piece(w, h, room=16, edges=None, wall=24, scale=1.5, tile="", names=None, samples=1.0, high=0, strip=False):
    """w, h: how large it is; room: around it (high: more above); edges: left, top, right, bottom that keep their size when it is
    stretched; wall: how far behind it the wall is on which `cut.py` lets its shadow fall (0: none); tile: `x` or `y`, to be made
    seamless in this direction (`X`, `Y`: it is by itself); names: it is several pictures, the function gets the number; strip: `cut.py`
    puts them side by side, they are the steps of a movement."""
    def keep(f):
        name = f.__name__.rstrip("_").replace("_", "-")
        for i, n in enumerate(names or [None]):
            PIECES[f"{name}-{n}" if n is not None else name] = dict(make=(lambda f=f, i=i: f(i)) if names else f, w=w, h=h, room=room, high=high, edges=edges, wall=wall, scale=scale, tile=tile, samples=samples, strip=len(names) if strip else 0, seed=1 + len(PIECES))
        return f
    return keep


C = lambda q: (q["room"] + q["w"] / 2, q["room"] + q["high"] + q["h"] / 2)
NOW = {}


def mid(depth=0.0):
    return P(*C(NOW), depth)


def at(x, y, depth=0.0):
    """x, y from the upper left corner of the piece itself."""
    return P(NOW["room"] + x, NOW["room"] + NOW["high"] + y, depth)


def plank(mat, w, h, roll=0.0, thick=14, jit=.8, outline=None, nails=(), nail_r=3.6, mid_=None, depth=0.0):
    x, y = mid_ or C(NOW)
    g = board(mat, x, y, w, h, depth, roll, thick, outline=outline, jit=jit)
    for nx, nz in nails:
        nail((nx, -1, nz / CT), nail_r, g)
    return g


# --- boards and planks

@piece(1500, 104, edges=(30, 12, 30, 12), names=(1, 2, 3, 4), scale=1.25, wall=10, room=10)
def plank_(i):
    """The rows of lists."""
    plank(M.planed(), 1500, 104, jit=.5, nails=((-738, 0), (738, 0)))


@piece(760, 76, edges=(36, 10, 36, 10), names=(1, 2, 3))
def old(i):
    """Weathered: buttons, categories."""
    plank(M.old(), 760, 76, jit=1.2, nails=((-364, 0), (364, 0)))


@piece(760, 76, edges=(36, 10, 36, 10), names=(1, 2))
def new(i):
    """Of fresh wood: what is chosen, news, notes."""
    plank((M.honey, M.planed)[i](), 760, 76, jit=1.0, nails=((-364, 0), (364, 0)))


@piece(620, 90, edges=(44, 14, 44, 14), names=("blue", "green", "red"))
def painted(i):
    plank((M.blue, M.green, M.red)[i](), 620, 90, thick=17, jit=.9, nails=((-296, 0), (296, 0)))


@piece(760, 76, edges=(36, 10, 36, 10))
def chosen():
    """What has been chosen of a few: painted not long ago."""
    plank(M.chosen(), 760, 76, thick=17, jit=.8, nails=((-364, 0), (364, 0)))


@piece(1500, 104, edges=(30, 12, 30, 12), scale=1.25, wall=10, room=10)
def plank_chosen():
    plank(M.chosen(), 1500, 104, jit=.5, nails=((-738, 0), (738, 0)))


@piece(480, 60, edges=(26, 12, 46, 12), names=(1, 2, 3))
def sign(i):
    """Points to the right; `cut.py` turns it for the left."""
    plank(M.old(), 480, 60, jit=1.3, outline=arrow(480, 60, False, 32, 11))


@piece(60, 60, wall=0)
def tip():
    """The paint on the tip of a sign, white: it gets its colour from the page. Its right end is that of the sign."""
    c = plain("tip", (232, 232, 232), .7, 0, .16, .12, .4, edge=(255, 255, 255), dirt=.5)
    k = 30 / CT
    slab([(30 - 32, -k + .6), (30.6, 0), (30 - 32, k - .6), (30 - 24, k * .3), (30 - 27, 0), (30 - 23, -k * .4)], 2, c, mid(-1), jit=0, bevel=.8)


@piece(1000, 900, edges=(12, 12, 12, 12), wall=0, room=0, scale=1.25)
def wall_():
    """Planks side by side, behind long texts."""
    for i in range(9):
        plank(M.planed(), 1010 + 8, 99, jit=.4, mid_=(500, 50 + i * 100))


@piece(1000, 700, edges=(8, 8, 8, 8), wall=0, room=0, scale=1.0)
def dark():
    """The ground of a framed board."""
    for i in range(5):
        plank(M.dark(), 1010 + 8, 139.4, jit=.2, mid_=(500, 70 + i * 140))


# --- beams

@piece(1600, 118, tile="x", room=14, wall=40, samples=1.3)
def beam_():
    x, y = C(NOW)
    beam(P(x - 1100, y, 0), P(x + 1100, y, 0), 108, 78, wob=2.6)


@piece(1200, 70, tile="x", room=14, wall=30)
def shelf():
    """A narrower one that shows more of its upper side: things stand on it."""
    x, y = C(NOW)
    beam(P(x - 900, y + 1, 0), P(x + 900, y + 1, 0), 60, 60, wob=2)


@piece(84, 1000, tile="y", room=14, wall=40)
def post():
    x, y = C(NOW)
    beam(P(x, y + 800, 0), P(x, y - 800, 0), 84, 76)


@piece(100, 46, room=8, wall=0)
def post_top():
    """The end of a post over the beam: rings of the tree."""
    x, y = C(NOW)
    beam(P(x, y + 200, 20), P(x, y - 6, 20), 84, 76)


@piece(76, 44, room=6, wall=0)
def cap():
    v = 34
    link(mesh("cap", [(-v, -v, 0), (v, -v, 0), (v, v, 0), (-v, v, 0), (0, 0, 34)], [(3, 2, 1, 0), (0, 1, 4), (1, 2, 4), (2, 3, 4), (3, 0, 4)], M.iron())).location = at(38, 36, 0)


@piece(200, 200, room=14, wall=30)
def brace():
    """Between post and beam; for the right side turned by `cut.py`."""
    beam(at(18, 184, 0), at(180, 22, 0), 50, 46, wob=2)
    for q in ((36, 166), (164, 36)):
        peg(at(*q, -23), 6)


@piece(720, 520, room=18, edges=(80, 80, 80, 80), wall=22, samples=1.2)
def frame():
    """Beams around a board."""
    around(720, 520)


@piece(960, 640, room=18, edges=(80, 80, 80, 80), wall=30, scale=1.25)
def sheet():
    """A board in front of the page."""
    for i in range(6):
        plank(M.planed(), 940, 102.4, jit=.3, mid_=(C(NOW)[0], 18 + 14 + 51 + i * 102))
    around(960, 640)


@piece(1200, 120, room=12, edges=(34, 34, 34, 34), wall=20, scale=1.25)
def bar():
    """Along an edge of a land that is worked on: dark wood with a light rim."""
    x, y = C(NOW)
    slab(rect(1196, 116 / CT), 12, M.dark(), mid(0), jit=.4, bevel=3)
    for s in (-1, 1):
        slab(rect(1200, 7), 16, M.oak(), P(x, y + s * 56.5, -2), jit=.4, bevel=2)
        slab(rect(7, 108 / CT), 16, M.oak(), P(x + s * 596.5, y, -2), jit=.3, bevel=2, grain="z")


def around(w, h):
    f, x, y = M.beam(), *C(NOW)
    for s in (-1, 1):
        beam(P(x - w / 2, y + s * (h / 2 - 18), 0), P(x + w / 2, y + s * (h / 2 - 18), 0), 35, 34, f, wob=1.2, cham=4)
        beam(P(x + s * (w / 2 - 17), y + h / 2 - 30, 1), P(x + s * (w / 2 - 17), y - h / 2 + 30, 1), 32, 30, f, wob=1.2, cham=4)
        for t in (-1, 1):
            peg(P(x + s * (w / 2 - 17), y + t * (h / 2 - 18), -18), 5.5)


@piece(1000, 40, room=10, tile="x", wall=22)
def rail():
    """A thin beam."""
    x, y = C(NOW)
    beam(P(x - 700, y, 0), P(x + 700, y, 0), 34, 32, wob=1.4, cham=4)


# --- iron, rope, gold

@piece(320, 110, room=12, edges=(26, 26, 26, 26), wall=5)
def gold():
    """Around what is in focus."""
    g = empty(mid(0))
    edging(g, 320 - 14, 110 - 14, 7)


@piece(320, 110, room=8, edges=(26, 26, 26, 26), wall=4)
def gilt():
    """The same for rows and small things."""
    g = empty(mid(0))
    edging(g, 320 - 9, 110 - 9, 4.6)


@piece(300, 210, room=10, edges=(34, 34, 34, 34), wall=6)
def picture():
    """The frame of a picture; the picture lies under it."""
    g, t, w, h = empty(mid(0)), 13, 300 - 26, (210 - 26) / CT
    for o, q in ((rect(w + 2 * t, t, 0, h / 2 + t / 2), "x"), (rect(w + 2 * t, t, 0, -h / 2 - t / 2), "x"), (rect(t, h, -w / 2 - t / 2), "z"), (rect(t, h, w / 2 + t / 2), "z")):
        slab(o, 15, M.dark(), (0, -8, 0), parent=g, bevel=3.5, jit=.4, grain=q)


@piece(26, 144.958, room=6, tile="Y", wall=12)
def chain_():
    x, y = C(NOW)
    p = 13 * 1.45 * 2 * CT * 4  # eight links
    chain(P(x, y - p * 1.5, 0), P(x, y + p * 1.5, 0), 13, 2.7)


@piece(20, 105.739, room=6, tile="Y", wall=12)
def rope_():
    x, y = C(NOW)
    t = 5 * 5.5 / 3 * CT  # a third of a turn looks like the next
    n = round(105.739 / t)
    rope([P(x, y - t * n * 1.5, 0), P(x, y + t * n * 1.5, 0)], 5)


@piece(34, 32, room=6, wall=12)
def knot_():
    knot(mid(0), 7.5)


@piece(40, 44, room=6, wall=10)
def ring_():
    """Between a chain and a board."""
    ring(at(20, 24, 0), 13, 3.6)


@piece(34, 84, room=5, wall=4, names=("top", "bottom"))
def strap_(i):
    s = -1 if i else 1
    strap([(-13, s * -32), (0, s * -44), (13, s * -32), (13, s * 40), (-13, s * 40)], mid(0), nails=((0, s * 26), (0, s * -14)))


@piece(18, 18, room=4, wall=3)
def peg_():
    peg(mid(0), 7.5)


@piece(12, 12, room=3, wall=2)
def nail_():
    nail(mid(0), 4.6)


@piece(110, 132, room=6, wall=30, samples=1.5, names=range(9), strip=True)
def lantern_(i):
    """It hangs beside what is in focus and swings: all to the left, straight in the middle, all to the right."""
    g = lantern(at(55, 10, 0), 1.12, power=0, glow=5)
    g.rotation_euler = (0, D(20 * (1 - i / 4)), 0)


# --- controls

def sunk(w, h, inner, t=8, deep=10):
    box_frame(*C(NOW), w - 2 * t, h - 2 * t, 0, M.oak(), inner, t, deep)


@piece(420, 64, room=8, edges=(24, 20, 24, 20), wall=4)
def field():
    sunk(420, 64, M.dark())


@piece(420, 50, room=8, edges=(16, 14, 16, 14), wall=4)
def groove():
    """Of a slider or of progress, and the long one of a scroll bar."""
    sunk(420, 50, M.dark(), 6, 8)


@piece(400, 30, room=2, edges=(6, 6, 6, 6), wall=0)
def brass():
    slab(rect(400, 30 / CT), 3, M.brass(), mid(0), jit=0, bevel=1.6)


@piece(118, 54, room=8, wall=4, names=("off", "on"))
def switch(i):
    sunk(118, 54, plain("swon", (52, 104, 48), .5) if i else plain("swoff", (58, 46, 40), .6), 6, 8)


@piece(42, 42, room=8, wall=5, names=("brass", "iron"))
def knob_(i):
    knob(mid(0), 19.5, (M.brass, M.iron)[i]())


@piece(46, 46, room=6, edges=(12, 12, 12, 12), wall=4)
def block():
    """The arrows of a choice."""
    plank(M.honey(), 46, 46, thick=8, jit=.2)


@piece(26, 120, room=6, edges=(8, 24, 8, 24), wall=5)
def grip():
    """Of a scroll bar: turned from light wood."""
    lathe([(4, -60), (9, -57), (11, -50), (11, -42), (9.5, -40), (9.5, 40), (11, 42), (11, 50), (9, 57), (4, 60)], M.honey(), mid(0), 24)


@piece(48, 48, room=6, wall=5)
def coin():
    """A turned disc for a number or a sign."""
    lathe([(22, 0), (22, 4), (20, 6), (18, 5), (17, 4.4), (.5, 4.6)], M.honey(), mid(0), 40, TOFRONT)


@piece(150, 40, room=6, edges=(16, 12, 16, 12), wall=5)
def tag():
    """A small label."""
    plank(M.honey(), 150, 40, thick=7, jit=.4)


# --- players

@piece(104, 104, room=8, wall=8)
def shield_paint():
    """White: it takes the colour of its player."""
    c = plain("shp", (236, 236, 236), .5, 0, .06, .07, .5, edge=(255, 255, 255), dirt=.35)
    r = 48
    lathe([(r - 1, 0), (r - 1, 5), (r * .6, 9), (r * .2, 11), (.5, 11.2)], c, mid(0), 56, TOFRONT)


@piece(104, 104, room=8, wall=0)
def shield_iron():
    r = 48
    lathe([(r - 5, 0), (r + 2, 0), (r + 2, 8), (r - .5, 11), (r - 5, 8)], M.iron(), mid(0), 56, TOFRONT, caps=False)
    for j in range(12):
        w = 2 * math.pi * (j + .5) / 12
        nail(mid(-10) + Vector((math.cos(w) * (r - 1.5), 0, math.sin(w) * (r - 1.5))), 2.3, None, M.brass())


@piece(40, 40, room=5, wall=4)
def token_paint():
    lathe([(17, 0), (17, 2), (14, 4), (.5, 4.4)], plain("enamel", (238, 238, 238), .3, 0, .03, .1, .2, dirt=.2), mid(0), 32, TOFRONT)


@piece(40, 40, room=5, wall=0, names=("gold", "iron"))
def token(i):
    lathe([(15, 0), (19, 0), (19, 4), (17, 6), (15, 4)], (M.gold, M.iron)[i](), mid(0), 32, TOFRONT, caps=False)


@piece(330, 96, room=14, edges=(76, 20, 76, 20), wall=30, samples=1.3)
def trunk():
    """The luggage of somebody from afar, with a board for the name."""
    w, h, deep = 326, 92, 58
    x, y = C(NOW)
    g = empty(P(x, y + 4, 0))
    z = h / CT / 2 - 4
    slab(rect(w, 2 * z * .70, 0, -z * .30), deep, M.leather(), (0, 0, 0), parent=g, bevel=3, jit=.4)
    slab(rect(w + 4, 2 * z * .27, 0, z * .72), deep + 4, M.leather(), (0, -2, 0), parent=g, bevel=5, jit=.4)
    for s in (-1, 1):
        slab(rect(13, 2 * z + 3, s * (w / 2 - 20), 0), deep + 8, M.iron(), (0, -4, 0), parent=g, bevel=1.4, jit=.2)
        for t in (-.8, .28, .74):
            nail((s * (w / 2 - 20), -5, z * t), 2.8, g, M.brass())
    slab(rect(w - 74, 2 * z * .72, 0, -z * .02), 6, M.fresh(), (0, -9, 0), parent=g, bevel=1.6, jit=.6)
    for s in (-1, 1):
        nail((s * (w / 2 - 46), -10, 0), 2.6, g)


# --- the signs of the pages: a turned disc in the colour of its group, a gilded picture on it

EMBLEMS = dict(red=("campaigns", "free", "ranked", "online", "load", "replays", "people"), green=("editor", "maps", "minds", "generator", "news", "files"), blue=("options", "presets", "numbers", "controls", "honours", "library", "thanks", "result", "loading"))
OUTLINES = {}


def relief(name, size, mat, at_, parent=None, thick=5):
    """A picture of icons.py as a flat piece of wood."""
    if not OUTLINES:
        OUTLINES.update(json.load(open(os.path.join(kit.HERE, "render", "emblems.json"))))
    c = bpy.data.curves.new("relief", "CURVE")
    c.dimensions, c.fill_mode, c.extrude, c.bevel_depth, c.bevel_resolution, c.offset = "2D", "BOTH", thick / 2, 1.3, 2, -1.0
    for line in OUTLINES[name]:
        s = c.splines.new("POLY")
        s.points.add(len(line) - 1)
        for p, (x, y) in zip(s.points, line):
            p.co = ((x - .5) * size, (.5 - y) * size, 0, 1)
        s.use_cyclic_u = True
    c.materials.append(mat)
    o = link(bpy.data.objects.new("relief", c), parent)
    o.location, o.rotation_euler = at_, TOFRONT
    return o


@piece(116, 116, room=10, wall=8, names=[n for g in EMBLEMS.values() for n in g], samples=1.3)
def emblem(i):
    name = [n for g in EMBLEMS.values() for n in g][i]
    col = next(k for k, g in EMBLEMS.items() if name in g)
    c = plain("disc" + col, dict(red=(122, 30, 24), green=(44, 76, 46), blue=(28, 62, 88))[col], .55, 0, .14, .05, .7, edge=(190, 150, 104), dirt=.5)
    lathe([(50, 0), (50, 5), (47, 6), (.5, 6)], c, mid(0), 56, TOFRONT)
    lathe([(46, 0), (56, 0), (56, 8), (53, 12), (49, 12), (46, 8)], M.oak(), mid(0), 56, TOFRONT, caps=False)
    relief(name, 62, M.gold(), mid(-9))


# --- the name on the beam

@piece(700, 112, room=10, wall=9, samples=1.6)
def name():
    """Turned gold; the last letter is only half done."""
    font = bpy.data.fonts.load(os.path.join(kit.HERE, "..", "..", "..", "crates", "wusel-skin-storybook", "assets", "Vollkorn-Black.ttf"))

    def word(text, x, mat):
        c = bpy.data.curves.new("word", "FONT")
        c.body, c.font, c.size, c.extrude, c.bevel_depth, c.bevel_resolution, c.offset = text, font, 116, 4, 2.6, 3, -1.6
        c.space_character = 1.03
        c.materials.append(mat)
        o = link(bpy.data.objects.new("word", c))
        o.location, o.rotation_euler = at(x, 84, -5), TOFRONT
        bpy.context.view_layer.update()
        return o
    a, b = word("Wusel Engin", 0, M.gold()), word("e", 0, half_gilded())
    gap = 3
    x = (700 - a.dimensions.x - gap - b.dimensions.x) / 2
    a.location = at(x, 84, -5)
    b.location = at(x + a.dimensions.x + gap, 84, -5)


def half_gilded():
    """Gold that ends where the painter is now; below it is the ground for it."""
    q = Nodes("half")
    co, sep = q.add("TexCoord"), q.add("SeparateXYZ")
    q.link(co.outputs["Object"], sep.inputs[0])
    ns = q.add("TexNoise")
    ns.inputs["Scale"].default_value = .12
    q.link(co.outputs["Object"], ns.inputs["Vector"])
    # from the lower left to the upper right
    t = q.math("ADD", q.math("ADD", sep.outputs[0], q.math("MULTIPLY", sep.outputs[1], .8)), q.math("MULTIPLY", ns.outputs["Fac"], 26))
    done = q.range(t, 62, 74, 1, 0)
    q.link(q.mix(done, lin((176, 150, 122)), lin((255, 196, 84))), q.b.inputs["Base Color"])
    q.link(q.math("MULTIPLY", done, .82), q.b.inputs["Metallic"])
    q.b.inputs["Roughness"].default_value = .34
    q.b.inputs["Emission Color"].default_value = lin((255, 196, 84))
    q.link(q.math("MULTIPLY", done, .16), q.b.inputs["Emission Strength"])
    return q.m


# --- toys

@piece(380, 280, room=14, wall=0, samples=1.6)
def toy_ship():
    q = lambda x, d: at(x, 270, 0) + Vector((0, d, 0))
    floor(270)
    ship(q(190, 2) + Vector((0, 0, 4)), 1.06)
    wv = [plain(f"wave{i}", c, .6, 0, .12, .04, .5, edge=(214, 226, 230), dirt=.45) for i, c in enumerate(((58, 116, 158), (40, 88, 128)))]
    waves(q(190, -44), 334, wv[0], 5, 11, 24, 44)
    waves(q(190, 38), 304, wv[1], 24, 10, 38, 40)


def floor(y, w=4000):
    """The upper side of the shelf: takes shadows."""
    a = at(-w / 2, y, -60)
    o = mesh("floor", [a, a + Vector((w, 0, 0)), a + Vector((w, 130, 0)), a + Vector((0, 130, 0))], [(0, 1, 2, 3)], plain("c", (128, 128, 128)))
    o.is_shadow_catcher = True
    return link(o)


@piece(360, 240, room=14, wall=0, samples=1.6)
def toy_house():
    q = lambda x, d: at(x, 214, 0) + Vector((0, d, 0))
    floor(214)
    house(q(178, 0), 1.12, 32)
    fir(q(52, 24), 128, 31), fir(q(88, -26), 84, 24), fir(q(300, 26), 146, 33), fir(q(324, -22), 92, 25)
    flag(q(278, -40), 104, w=44)


@piece(280, 260, room=14, wall=0, samples=1.6)
def toy_arms():
    q = lambda x, d: at(x, 248, 0) + Vector((0, d, 0))
    floor(248)
    arms(q(140, 0), 1.10)
    slab(rect(170, 26, 0, 13), 46, M.dark(), q(140, -20), jit=.5)


# --- people of the workshop, the ground they walk on

def sitter(i, x, y, name, colour, heading=-84, scale=2.15, extra=None, **pose):
    """On the edge of a beam, the upper side of which begins at y."""
    settler(name, "walk", 0, at(x, y, -38), heading, scale, team=colour, pose=sitting(**pose), extra=extra)


RED, BLUE, GREEN, YELLOW = (178, 30, 28), (30, 74, 150), (44, 104, 52), (206, 150, 36)
KNEES = dict(handL=(3.0, 5.4, -8.4), handR=(3.0, -5.4, -8.4))
SITTERS = [
    ("s4-roman-burner", BLUE, -84, dict(KNEES, lean=10, bend=10, nod=10, look=16)),
    ("s3-roman-servant", RED, -70, dict()),
    ("s3-amazon-vehiclemaker", GREEN, -100, dict(KNEES, lean=2, bend=6, nod=2, look=-18, handR=("world", 2.0, -9.0, 26.0), elbowR=(0, -1, .2))),
    ("s4-viking-ammoman", RED, -78, dict(KNEES, lean=14, bend=14, nod=14, look=10)),
    ("s3-asian-gardener", YELLOW, -96, dict(lean=-4, bend=-4, nod=-16, look=6, handL=(-5.0, 6.4, -8.8), handR=(-5.0, -6.4, -8.8), footL=(8.6, 3.0, -11.0, 8, 10), footR=(10.4, -2.8, -9.8, 20, -6))),
    ("s3-egyptian-servant", BLUE, -80, dict(lean=12, bend=16, nod=2, look=0, handL=(6.2, 1.8, 2.4), handR=(5.4, -3.0, -6.0))),
    ("s4-trojan-burner", GREEN, -100, dict(KNEES, lean=4, bend=6, nod=4, look=-26)),
    ("s4-mayan-burner", RED, -72, dict(lean=6, bend=8, nod=14, look=-10)),
]


@piece(80, 96, room=8, wall=0, names=range(1, 1 + len(SITTERS)), samples=1.6)
def sit(i):
    """The upper edge of the beam is 56 units below the upper edge of the piece."""
    ledge(56)
    name, colour, heading, pose = SITTERS[i]
    sitter(i, 40, 56, name, colour, heading, **pose)


def ledge(y):
    """The front of a beam and its upper side: take shadows."""
    a = at(-400, y, -2)
    b = Vector((1200, 0, 0))
    o = mesh("ledge", [a, a + b, a + b + Vector((0, 90, 0)), a + Vector((0, 90, 0)), a - Vector((0, 0, 100)), a + b - Vector((0, 0, 100))], [(0, 1, 2, 3), (4, 5, 1, 0)], plain("c", (128, 128, 128)))
    o.is_shadow_catcher = True
    return link(o)


@piece(150, 60, room=10, wall=0, samples=1.6)
def sleeper():
    """On his back on a beam: it is late. Its upper edge is at 46."""
    ledge(46)
    settler("s3-roman-gardener", "walk", 0, at(126, 46, -14) + Vector((0, 0, 14)), 0, 2.4, lie=180, team=BLUE, pose=dict(footL=(.5, 3.4, 0, 30, 16), footR=(1.5, -3.6, 0, 34, -20), handL=(5.2, 1.5, -5.6), handR=(5.4, -1.2, -4.8), nod=14, lean=0, bend=0, look=0))


@piece(44, 40, room=6, wall=0)
def dove():
    ledge(34)
    pigeon(at(20, 34, 8), 1.3, 20)


@piece(76, 96, room=12, wall=0, names=range(12), samples=1.4, strip=True)
def carry(i):
    """One who carries boards to the left, twelve steps; his feet are at 88."""
    lawn(88)
    settler("s4-roman-burner", "walk_plank", i + 1, at(38, 88), 184, 2.6, team=RED)


@piece(76, 96, room=12, wall=0, names=range(12), samples=1.4, strip=True)
def fetch(i):
    """One who goes to the right with a good."""
    lawn(88)
    settler("s3-amazon-vehiclemaker", "walk_iron", i + 1, at(38, 88), -4, 2.5, team=BLUE)


def lawn(y, z=0.0):
    a = at(-300, y, -400)
    o = mesh("lawn", [a, a + Vector((1200, 0, 0)), a + Vector((1200, 800, 0)), a + Vector((0, 800, 0))], [(0, 1, 2, 3)], plain("c", (128, 128, 128)))
    o.is_shadow_catcher = True
    return link(o)


@piece(80, 92, room=8, wall=0, names=range(12), samples=1.4, strip=True)
def hammer(i):
    """He stands on a beam, its upper edge is at 80, and hammers."""
    ledge(80)
    settler("s3-roman-vehiclemaker", "work", i, at(34, 80, 12), 14, 2.15)


@piece(110, 124, room=8, wall=0, names=range(8), samples=1.4, strip=True)
def gild(i):
    """The painter stands on a board (its upper edge is at 114) and gilds the last letter at the left above."""
    t = i / 8
    ledge(114)
    u, v = math.sin(t * 6.2832), math.cos(t * 6.2832)
    pose = dict(handL=("world", 8.5 + .5 * v, 3.2 + .6 * u, 34.0 + 1.5 * u), elbowL=(.2, 1, -.4), handR=(4.6, -5.0, -6.4), nod=-16 - 2 * u, look=-6, lean=-2)
    p = at(62, 114, 10)
    b = settler("s4-roman-burner", "walk", 0, p, 168, 2.6, pose=pose)
    h = p + Matrix.Rotation(D(168), 3, "Z") @ (Vector(b.arms["L"][2]) * 2.6)
    tube([h + Vector((8, -2, -9)), h + Vector((-15, 2, 14))], 1.8, M.peg())
    tube([h + Vector((-14, 2, 13)), h + Vector((-23, 4, 22))], 3.2, M.gold())


@piece(36, 36, room=5, wall=0)
def pot():
    """With gold in it; stands on a board, 30 below."""
    ledge(30)
    p = at(18, 30, 10)
    lathe([(11, 0), (13, 18), (12, 18), (11, 15)], plain("pot", (70, 60, 54), .5), p, 16)
    lathe([(11.4, 14), (.2, 14.5)], M.gold(), p, 16)


@piece(230, 180, room=10, wall=0, names=range(12), samples=1.2, strip=True)
def saw(i):
    """Two at a log; they stand 156 below."""
    t = i / 12
    lawn(156)
    g = lambda x, y: at(115 + x, 156) + Vector((0, y, 0))
    c = g(0, 40)
    for y in (-52, 52):
        o = c + Vector((0, y, 0))
        for s in (-1, 1):
            beam(o + Vector((s * 24, s * 4, -4)), o + Vector((-s * 21, s * 4, 62)), 10, 9, M.honey(), wob=.6, cham=2)
    log(c + Vector((0, -84, 58)), c + Vector((0, 78, 58)), 17)
    shavings((c.x + 4, c.y - 24, c.z + 2), 40, 26, 80)
    u = math.sin(t * 6.2832)
    lean = lambda k: dict(lean=15 + 6 * k, bend=12 + 4 * k, footL=(4, 3, 0, 0, 8), footR=(-4, -3, 0, 0, -8))
    settler("s4-roman-burner", "walk", 0, c + Vector((-64, -68, 0)), 6, 2.85, pose=dict(lean(u), handL=(8 + 1.4 * u, 2.0, -3.4), handR=(8 + 1.4 * u, -2.0, -3.4)))
    settler("s3-asian-vehiclemaker", "walk", 0, c + Vector((76, -64, 0)), 176, 2.85, pose=dict(lean(-u), handL=(7 - 1.4 * u, 2.0, -2.4), handR=(7 - 1.4 * u, -2.0, -2.4)))
    s = c + Vector((4 + 11 * u, -62, 77))
    o = link(mesh("saw", [(-46, 0, -4), (46, 0, -4), (46, 0, 10), (0, 0, 15), (-46, 0, 10)], [(0, 1, 2, 3, 4)], plain("steel2", (206, 212, 220), .35, .6)))
    o.location = s
    o.modifiers.new("s", "SOLIDIFY").thickness = 1.8
    for x in (-46, 46):
        tube([s + Vector((x, 0, -7)), s + Vector((x * 1.03, 0, 26))], 2.8, M.peg())


@piece(300, 130, room=14, wall=0, samples=1.5)
def pile():
    """Boards, neatly piled; somebody found them comfortable."""
    lawn(112)
    q = at(146, 112)
    for j in range(4):
        for i in range(3):
            slab(rect(rnd.uniform(214, 246), 10, rnd.uniform(-8, 8), 6 + j * 12), 30, M.fresh() if (i + j) % 3 else M.honey(), q + Vector((0, -46 + i * 32, 0)), rnd.uniform(-.4, .4), jit=.5, bevel=1.6)
    settler("s3-roman-gardener", "walk", 0, q + Vector((66, -22, 62)), 0, 2.6, lie=180, pose=dict(footL=(.5, 3.4, 0, 30, 16), footR=(1.5, -3.6, 0, 34, -20), handL=(5.2, 1.5, -5.6), handR=(5.4, -1.2, -4.8), nod=14, lean=0, bend=0, look=0))


@piece(200, 110, room=14, wall=0, samples=1.3)
def logs():
    lawn(78)
    for y, z in ((-34, 0), (-2, 0), (30, 0), (-18, 27), (14, 27)):
        q = at(98, 78) + Vector((0, y, 0))
        log(q + Vector((-78 + rnd.uniform(-8, 8), 0, 15 + z)), q + Vector((82 + rnd.uniform(-8, 8), 0, 15 + z)), 16)


@piece(150, 46, room=8, wall=0, names=(1, 2))
def stones(i):
    """At the foot of a post."""
    for k in range(3 + i):
        stone(at(26 + k * (100 / (2 + i)), 26, -10 + rnd.uniform(-8, 8)), (30 - 4 * i, 26, 17 - 2 * i), (134, 130, 122))


@piece(2000, 200, room=0, tile="x", wall=0, scale=1.25, samples=1.3)
def ground_():
    """Grass and earth before everything; the feet of the posts stand at 120."""
    ground(kit.H - 80, back=330, front=-330, x0=-160, x1=2160, n=5800)

@piece(460, 380, room=12, wall=0, names=range(1, 8), scale=1.25, samples=1.3)
def raising(i):
    """A house goes up while a match is being loaded; the little tree stands on the roof as long as it is not covered."""
    lawn(330)
    raise_house(at(222, 330) + Vector((0, 120, 0)), i)



# --- running it

def shoot(name, q, out, samples):
    global NOW
    NOW.clear()
    NOW.update(q)
    m = q["room"]
    w, h = q["w"] + 2 * m, q["h"] + 2 * m + q["high"]
    s = q["scale"]
    # the camera wants whole pixels
    pw, ph = round(w * s), round(h * s)
    reset(pw, ph, 100, max(4, round(samples * q["samples"])))
    kit.W, kit.H = w, h
    cam = bpy.context.scene.camera
    cam.data.ortho_scale = max(pw, ph) / s
    right, up, back = Vector((1, 0, 0)), Vector((0, ST, CT)), Vector((0, -CT, ST))
    k = Matrix((right, up, back)).transposed().to_4x4()
    k.translation = right * (w / 2) + up * (h / 2) + back * 5000
    cam.matrix_world = k
    rnd.seed(q["seed"])
    light()
    q["make"]()
    render(os.path.join(out, name + ".png"))
    keep = {k: q[k] for k in ("w", "h", "room", "high", "edges", "scale", "tile", "strip", "wall")}
    json.dump(keep, open(os.path.join(out, name + ".json"), "w"))


def main():
    a = sys.argv[sys.argv.index("--") + 1:]
    out, samples, want = a[0], int(a[1]) if len(a) > 1 else 24, a[2:]
    os.makedirs(out, exist_ok=True)
    order = [n for x in want or ["*"] for n in PIECES if n == x or x.endswith("*") and n.startswith(x[:-1])]
    for n in dict.fromkeys(order):
        q = PIECES[n]
        if os.path.exists(os.path.join(out, n + ".json")):
            continue
        t = time.time()
        shoot(n, q, out, samples)
        print("PIECE %s %.0f s" % (n, time.time() - t), flush=True)


if __name__ == "__main__":
    main()
