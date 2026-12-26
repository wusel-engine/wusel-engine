# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The signs of the games on the page where one chooses a game: a number as if carved or cast, and beside it something that
the game is known for. For a game that is not installed, or whose own name is too small to be shown large:
blender -b --python games.py -- 1|2|3|4|w OUT.png [percent] [samples]

Everything is made of the parts of the menu's village; nothing is drawn after a picture or the letters of a game. All five
have the same size, the same ground and the same base line."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from brand import *

W, H = 900, 618
WIDE = 322                                                   # units from left to right
HIGH = 128                                                   # about how high the numbers are
SAND = [(1, 1, 1), (.92, .9, .86), (1.08, 1.05, 1.0), (.98, .92, .84)]


def cast(name, colors, metal=0.0, rough=.7, scale=.05, bump=.6, deep=2.0, grain=(1, 1, 1), glow=0.0):
    """What a number is made of: colours along a noise, and the same noise as small hollows."""
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    n, l = m.node_tree.nodes, m.node_tree.links
    b = n["Principled BSDF"]
    b.inputs["Metallic"].default_value, b.inputs["Roughness"].default_value = metal, rough
    c, mp, t = n.new("ShaderNodeTexCoord"), n.new("ShaderNodeMapping"), n.new("ShaderNodeTexNoise")
    mp.inputs["Scale"].default_value = grain
    t.inputs["Scale"].default_value, t.inputs["Detail"].default_value, t.inputs["Roughness"].default_value = scale, 8, .62
    l.new(c.outputs["Object"], mp.inputs["Vector"])
    l.new(mp.outputs[0], t.inputs["Vector"])
    ramp = n.new("ShaderNodeValToRGB")
    e = ramp.color_ramp.elements
    while len(e) < len(colors):
        e.new(.5)
    for i, q in enumerate(colors):
        e[i].position, e[i].color = .3 + .4 * i / (len(colors) - 1), stage.linear(q)
    l.new(t.outputs["Fac"], ramp.inputs["Fac"])
    l.new(ramp.outputs[0], b.inputs["Base Color"])
    if glow:
        l.new(ramp.outputs[0], b.inputs["Emission Color"])
        b.inputs["Emission Strength"].default_value = glow
    bp = n.new("ShaderNodeBump")
    bp.inputs["Strength"].default_value, bp.inputs["Distance"].default_value = bump, deep
    l.new(t.outputs["Fac"], bp.inputs["Height"])
    l.new(bp.outputs[0], b.inputs["Normal"])
    return m


def number(text, mat, x, wide=None, a=0.0):
    """It stands on the ground with its middle at x."""
    size = 152
    all_ = golden(text, P(0, a, 0), size, 4, gap=.0, tilt={i: (0, 0, 0) for i in range(9)}, gold=mat)
    whole = all_[-1][2] + all_[-1][3]
    for o, o2, *_ in all_:
        o.matrix_world = Matrix.Translation(RIGHT * (x - whole / 2)) @ o.matrix_world
        o2.matrix_world = Matrix.Translation(RIGHT * (x - whole / 2)) @ o2.matrix_world
    return whole


def island(seed_=1, tints=None, ground=None, tufts=52, wide=150, deep=74):
    """A flat piece of land, wider than deep."""
    none = lambda X, Y: np.zeros(X.shape)
    fall = lambda X, Y: -150 * np.clip(np.hypot(X, Y) / wide - .86, 0, 1) ** 1.6
    o = disc_of(wide, V((0, 0, 0)), dict(road=none, sand=ground or none, rock=none), ground_material(), 2.4, high=fall)
    m = Matrix((RIGHT, AWAY, UP)).transposed().to_4x4()
    o.data.transform(m @ Matrix.Diagonal((1, deep / wide, 1, 1)) @ m.inverted())
    p = plants()
    rng = random.Random(seed_)
    for _ in range(tufts):
        w, q = rng.uniform(0, 2 * math.pi), math.sqrt(rng.uniform(.2, .74))
        x, y = math.cos(w) * q * wide, math.sin(w) * q * deep
        if y > -6 and abs(x) < 80:
            continue
        kind = rng.choice(["tufts"] * 6 + ["flowers", "pebbles"])
        put(rng.choice(p[kind]), P(x, y, -1), rng.uniform(0, 360), rng.uniform(.6, .95))
    return p


def tower():
    round_tower(0, 0, 25, 78, "tile", 42, rows=8)
    banner(0, 0, 120, 26, (.80, .12, .10), 28, 16)
    round_tower(-34, 22, 15, 56, "tile", 32, rows=6, slits=False)


def pyramid():
    """Steps of sandstone, and the point is gilded."""
    rows, base_, high = 11, 58, 8.2
    core("slab", -base_ + 5, -base_ + 5, base_ - 5, base_ - 5, 0, 4)
    for i in range(rows):
        q = base_ * (1 - i / (rows + 1.0))
        n = max(2, round(2 * q / 13))
        for a, b in around(-q, -q, q, q):
            d = V((*b, 0)) - V((*a, 0))
            u = d / n
            o = V((-u.y, u.x, 0)).normalized()
            for k in range(n):
                box("slab", V((*a, i * high)) + u * k, u * .97, o * 9, UP * high * .98, .8, .35, tint=rnd.choice(SAND))
        core("slab", -q + 4, -q + 4, q - 4, q - 4, i * high, (i + 1) * high - .3)
    z, q = rows * high, base_ / (rows + 1.0) + 1.5
    for a, b in around(-q, -q, q, q):
        piece("gilt", [V((*a, z)), V((*b, z)), V((0, 0, z + 14))], [(0, 1, 2)], vary=0)


def palm(high=72):
    pts = [V((math.sin(t * 1.3) * 9 * t, 0, high * t)) for t in (i / 9 for i in range(10))]
    tube("trunk", pts, [3.6 - 1.7 * i / 9 for i in range(10)], 9)
    for i in range(1, 16):
        t = i / 16
        tube("trunk", (V((math.sin(t * 1.3) * 9 * t, 0, high * t)), V((math.sin(t * 1.3) * 9 * t, 0, high * t + 2.4))), [4.2 - 1.7 * t, 3.5 - 1.7 * t], 9)
    top = pts[-1]
    for i in range(13):
        o = polar(i * 360 / 13 + r(-9, 9))
        L, up = r(30, 37), r(.25, .75)
        spine = [top + o * L * t + UP * L * (up * t - (.75 + up) * t * t) for t in (k / 11 for k in range(12))]
        tube("leaf", spine, [.8 - .5 * k / 11 for k in range(12)], 5)
        s = o.cross(UP)
        for k in range(1, 12):
            t = k / 11
            for e in (-1, 1):
                for j in range(2):
                    p = spine[k - 1].lerp(spine[k], j * .5)
                    blade("leaf", p, (s * e * .9 + o * .55 - UP * .5) * (15 * math.sin(math.pi * (.16 + .8 * t))), 2.7, UP, .3, tint=rnd.choice(GREENS), vary=.3)
    for i in range(5):
        rock("trunk", top + polar(i * 72, 3.4) - UP * 3, (2.6, 2.6, 2.8), 1, .1, tint=(1.3, .9, .5))


def mushroom(high, q, lean=0.0, spots=11):
    """A stout stem, gills that shine a little, and a cap with pale spots."""
    n = 9
    stem = [V((lean * (i / n) ** 2, 0, high * i / n)) for i in range(n + 1)]
    tube("stem", stem, [q * (.34 - .16 * math.sin(math.pi * min(1, .2 + i / n))) for i in range(n + 1)], 14, wobble=.04)
    c = stem[-1]
    with at(c.x, 0):
        z = high - q * .16
        lathe("gills", [(q * .1, z + q * .10), (q * .96, z)], 40, vary=0)
        dome = [(q * math.cos(t) ** .8, z + q * .74 * math.sin(t)) for t in (math.pi / 2 * i / 12 * .995 for i in range(13))]
        lathe("cap", [(q * .93, z - q * .05)] + dome, 40, lambda w, i: q * .02 * math.sin(3 * w + i * .5), vary=.1)
        for k in range(spots):
            w, t = k * 137.5, .25 + 1.15 * ((k + .5) / spots)
            o = polar(w)
            p = o * q * math.cos(t) ** .8 + UP * (z + q * .74 * math.sin(t))
            m = (o * math.cos(t) + UP * math.sin(t)).normalized()
            s = m.cross(UP).normalized() if abs(m.z) < .98 else V((1, 0, 0))
            e = q * r(.09, .16)
            rock("spot", p, (e, e, e * .45), 1, .15, axes=(s, m.cross(s), m), vary=.1)


def fungi():
    material("cap", [(50, 14, 70), (112, 38, 142), (176, 92, 198)], (.09, .09, .09), 5, (.3, .7), .3, .38, crevice=.7)
    material("spot", [(214, 206, 170), (250, 246, 220)], (.4, .4, .4), 3, (.3, .7), .4)
    material("stem", [(118, 104, 92), (188, 174, 150), (228, 218, 194)], (.5, .5, .08), 5, (.3, .7), .7)
    material("gills", [(150, 92, 170), (214, 150, 224)], (.2, .2, .2), 3, (.3, .7), .2, glow=.25)
    mushroom(74, 40, 5)


def fungus():
    mushroom(40, 23, -5, 8)


def button():
    mushroom(20, 12, 2, 5)


def stump():
    """A tree that was cut, with an axe in it."""
    tube("bark", ((0, 0, -3), (0, 0, 8), (0, 0, 34)), [27, 21, 19], 22, caps="cut", wobble=.05)
    for i in range(7):
        o = polar(i * 51 + 10)
        tube("bark", (o * 15 + UP * 15, o * 26 + UP * 4, o * 40 - UP * 3), [6.5, 5, 2], 9)
    a, d = V((-2, 2, 33)), V((.55, -.30, .80)).normalized()
    tube("board", (a + d * 4, a + d * 34, a + d * 64), [2.2, 2.0, 2.7], 9, wobble=.02)
    s = V((d.y, -d.x, 0)).normalized()                       # its head, the edge in the wood
    e, q = s.cross(d).normalized(), a + d * 9
    if e.z > 0:
        e = -e
    ends = [(-7, 4.5, 3.2), (3, 4.5, 3.4), (15, 10, .4)]
    pts = [q + e * u + d * v * i + s * t * j for u, v, t in ends for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    piece("iron", pts, [(0, 1, 2, 3), (11, 10, 9, 8)] + [(4 * k + i, 4 * k + (i + 1) % 4, 4 * k + 4 + (i + 1) % 4, 4 * k + 4 + i) for k in range(2) for i in range(4)][::-1])


SIGNS = {
    "1": lambda: (number("I", cast("granite", [(70, 72, 78), (142, 144, 148), (206, 206, 202)], rough=.9, scale=.11, bump=1.0, deep=9), -46),
                  island(1), put(thing("tower", tower), P(40, -2, -1), 0, 1.04), put(plants()["bushes"][2], P(-88, -22, -1), 40, 1.5)),
    "2": lambda: (number("II", cast("bronze-cast", [(120, 66, 18), (196, 122, 40), (240, 182, 84)], .75, .34, .035, .35, 2), -42),
                  island(2, ground=lambda X, Y: np.clip((X - 10) / 60, 0, 1)), ship_at(P(80, -20, 3), 20, .74)),
    "3": lambda: (number("III", cast("marble", [(150, 142, 134), (226, 220, 210), (250, 247, 240)], rough=.45, scale=.03, bump=.4, deep=4), -34),
                  island(3, ground=lambda X, Y: np.ones(X.shape) * .9, tufts=14), put(thing("pyramid", pyramid), P(74, -8, -2), 0, .92),
                  put(thing("palm", palm), P(-124, -16, -2), 200, 1.0)),
    "4": lambda: (number("IV", cast("wrought", [(38, 44, 58), (84, 96, 118), (158, 172, 194)], .7, .42, .10, .9, 6), -26),
                  island(4), put(thing("fungi", fungi), P(92, -18, -1), 0, 1.0), put(thing("fungus", fungus), P(52, -38, -1), 0, .95),
                  put(thing("button", button), P(122, -34, -1), 30, 1.0), put(thing("button", button), P(26, -44, -1), 100, .8)),
    "w": lambda: (number("W", cast("oak", [(78, 40, 14), (150, 86, 34), (206, 138, 66)], rough=.62, scale=.09, bump=.8, deep=3, grain=(1, .12, 1)), -22),
                  island(5), put(plants()["firs"][0], P(112, 6, -1), 0, 1.25), put(thing("stump", stump), P(82, -28, -1), 0, .8)),
}

if __name__ == "__main__":
    a = sys.argv[sys.argv.index("--") + 1:]
    percent, samples = int(a[2]) if len(a) > 2 else 40, int(a[3]) if len(a) > 3 else 12
    fresh()
    base.LAMP[0] = 2.2
    kit.seed(5)
    four.common()
    base.extra()
    SIGNS[a[0]]()
    Eye(W, H, P(0, 0, 70), 2600, 13, WIDE)
    base.light(**dict(DAY, travel=(.75, -.60, -.80), sun=4.2, sun_color=(1, .90, .74), sky=.75))
    render(a[1], W, H, samples, percent, True)
