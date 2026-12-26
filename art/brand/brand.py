# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The pictures by which the project shows itself, from the houses and people of the village:
blender -b --python brand.py -- SCENE OUT.png [percent] [samples] [size=WIDTHxHEIGHT] [part=x0,y0,x1,y1] [check]
SCENE: site (the name is being built), place (the same without the name), shore (the evening by the sea), gear (the village on a gear wheel),
name and name2 (only the golden letters, in one row and in two), icon-letter, icon-settler, icon-gear; for 16 to 32 pixels
icon-letter-small and icon-gear-small."""
import math
import os
import random
import sys

VILLAGE = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "menu", "village")
sys.path.insert(0, VILLAGE)
from houses import *
import houses
import base
import crowd
from crowd import R4, M4, T4, VK, AL
from scene import cart_at, ship_at, BROWN, GREY, calm
import stores4
from moves import stand
import dress

SIN = math.sin(E)
FONT = os.path.join(VILLAGE, "fonts", "AlegreyaSC-Black.ttf")


def P(x, a, z=0.0):
    """x units to the right, a units away from us."""
    p = RIGHT * x + AWAY * a
    return V((p.x, p.y, z))


class Eye:
    """A camera with perspective: it looks at `target` from `far` units, `high` degrees above the ground; `wide` units are
    to be seen from left to right at the target."""
    def __init__(self, w, h, target, far, high, wide, turn=0.0, shift=(0, 0)):
        self.W, self.H = w, h
        cam = bpy.data.cameras.new("cam")
        cam.sensor_fit, cam.sensor_width, cam.lens = "HORIZONTAL", 36, 36 * far / wide
        cam.clip_end, cam.shift_x, cam.shift_y = 90000, *shift
        o = bpy.data.objects.new("cam", cam)
        bpy.context.scene.collection.objects.link(o)
        q = Matrix.Rotation(math.radians(turn), 3, "Z")
        e = math.radians(high)
        back = q @ FRONT * math.cos(e) + UP * math.sin(e)
        side = q @ RIGHT
        m = Matrix((side, back.cross(side), back)).transposed().to_4x4()
        m.translation = V(target) + back * far
        o.matrix_world = m
        bpy.context.scene.camera = o


class Ground:
    """Land of the village, in units from the middle: right and away."""
    def __init__(self, wide, deep, roads=(), yards=(), shore=None, hills=(), step=4.5, mounds=()):
        self.v = View(wide, deep * SIN, 1.0)
        q = self.px
        self.land = Land(self.v, [([q(*p) for p in pts], w) for pts, w in roads], [(*q(x, a), rx, ry * SIN) for x, a, rx, ry in yards],
                         shore and (lambda X, Y: shore(X - wide / 2, (deep * SIN / 2 - Y) / SIN)), [(*q(x, a), rx, ry * SIN, z) for x, a, rx, ry, z in hills], step=step,
                         mounds=[(*q(x, a), rx, ry * SIN, z) for x, a, rx, ry, z in mounds])

    def px(self, x, a):
        return self.v.w / 2 + x, self.v.h / 2 - a * SIN

    def at(self, x, a):
        return self.land.at(*self.px(x, a))

    def keep(self, x, a, rx, ry):
        self.land.keep_free(*self.px(x, a), rx, ry * SIN)

    def scatter(self, cols, count, seed, near=None, **k):
        near = near and [(*self.px(x, a), q) for x, a, q in near]
        self.land.scatter(cols, count, seed, near=near, **k)


def house(g, name, x, a, size=1.0, look_=None, free=(110, 90), build=None):
    p = g.at(x, a)
    p.z = max(p.z, -1)
    put(calm(thing(name, build or getattr(houses, name)), look_), p, 0, size)
    g.keep(x, a, *free)
    return p


def golden(text, at_, size, lean=16.0, gap=.085, right=RIGHT, tilt=None, gold=None):
    """Letters of gilded wood on dark boards that stand on the ground; returns [(object, back, x, width)]."""
    font = bpy.data.fonts.load(FONT, check_existing=True)
    gold = gold or plain_gold()
    edge = bpy.data.materials.new("letter-edge")
    edge.use_nodes = True
    edge.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.045, .014, .006, 1)
    edge.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = .7
    k, x, out = size / 74, 0, []
    up = UP * math.cos(math.radians(lean)) + AWAY * math.sin(math.radians(lean))
    f = right.cross(up)
    for i, ch in enumerate(text):
        if ch == " ":
            x += size * .36
            continue
        cu = bpy.data.curves.new("letter", "FONT")
        cu.body, cu.size, cu.extrude, cu.bevel_depth, cu.bevel_resolution, cu.font = ch, size * 1.42, 4.6 * k, 1.7 * k, 3, font
        cu.offset = -1.5 * k
        o = bpy.data.objects.new("letter", cu)
        bpy.context.scene.collection.objects.link(o)
        bpy.context.view_layer.update()
        wide = o.bound_box[4][0]
        turn = (tilt or {}).get(i, (r(-1.0, 1.0), 0, 0))
        m = Matrix((right, up * 1.16, f)).transposed().to_4x4()
        m.translation = V(at_) + right * (x + turn[1]) + UP * turn[2]
        o.matrix_world = m @ Matrix.Rotation(math.radians(turn[0]), 4, "Z")
        cu.materials.append(gold)
        back = cu.copy()
        back.offset, back.extrude, back.bevel_depth = 2.3 * k, 2.4 * k, .6 * k
        back.materials.clear()
        back.materials.append(edge)
        o2 = bpy.data.objects.new("letter-back", back)
        bpy.context.scene.collection.objects.link(o2)
        o2.matrix_world = Matrix.Translation(-f * 7.0 * k) @ o.matrix_world
        out.append((o, o2, x, wide))
        x += wide + size * gap
    return out


def sky(low=(1.0, .50, .20), middle=(.86, .42, .36), top=(.20, .22, .42), strength=1.0, sun_=None):
    """What the camera sees behind everything; the light stays that of light()."""
    w = bpy.context.scene.world
    n, l = w.node_tree.nodes, w.node_tree.links
    old = n["Background"]
    see, path, mix_, co, sep, ramp = (n.new("ShaderNode" + q) for q in ("Background", "LightPath", "MixShader", "TexCoord", "SeparateXYZ", "ValToRGB"))
    l.new(co.outputs["Generated"], sep.inputs[0])
    l.new(sep.outputs["Z"], ramp.inputs[0])
    e = ramp.color_ramp.elements
    e[0].position, e[0].color = 0.0, (*low, 1)
    e[1].position, e[1].color = .20, (*top, 1)
    m = e.new(.07)
    m.color = (*middle, 1)
    l.new(ramp.outputs[0], see.inputs[0])
    see.inputs[1].default_value = strength
    l.new(path.outputs["Is Camera Ray"], mix_.inputs[0])
    l.new(old.outputs[0], mix_.inputs[1])
    l.new(see.outputs[0], mix_.inputs[2])
    l.new(mix_.outputs[0], n["World Output"].inputs[0])


def haze(start, depth_, color, most=.8):
    """Far things take the colour of the air."""
    s = bpy.context.scene
    s.world.mist_settings.start, s.world.mist_settings.depth, s.world.mist_settings.falloff = start, depth_, "LINEAR"
    bpy.context.view_layer.use_pass_mist = True
    s.use_nodes = True
    t = s.node_tree
    t.nodes.clear()
    a, b, m, c = (t.nodes.new("CompositorNode" + q) for q in ("RLayers", "MixRGB", "Math", "Composite"))
    m.operation = "MULTIPLY"
    m.inputs[1].default_value = most
    t.links.new(a.outputs["Mist"], m.inputs[0])
    t.links.new(m.outputs[0], b.inputs[0])
    t.links.new(a.outputs["Image"], b.inputs[1])
    b.inputs[2].default_value = (*color, 1)
    t.links.new(b.outputs[0], c.inputs[0])


WAVE = lambda b: stand(b, handR=(1.6, -8.4, 8.6), elbowR=(0, -1, -.2), handL=(1.2, 6.4, -8.0))
REACH = lambda b: stand(b, handR=(7.6, -2.6, 2.8), handL=(3.6, 3.6, -5.4), lean=4)
LIFT = lambda b: stand(b, handR=(2.4, -4.6, 10.8), handL=(2.4, 4.6, 10.8), elbowR=(0, -1, .2), elbowL=(0, 1, .2), nod=-14)
PULL = lambda b: stand(b, handR=(7.8, -1.6, .8), handL=(6.4, 2.4, -1.0), lean=-14)
DUSK = dict(travel=(.95, -.50, -.52), sun=4.3, sun_color=(1, .56, .26), sky=.62, sky_color=(.44, .50, .95), soft=3)


def ladder(foot, top, wide=9):
    d = (V(top) - V(foot)).normalized()
    for s in (-1, 1):
        tube("board", (V(foot) + RIGHT * s * wide / 2, V(top) + RIGHT * s * wide / 2), 1.0, 6)
    n = int((V(top) - V(foot)).length / 7)
    for i in range(1, n):
        q = V(foot) + d * i * 7
        tube("board", (q - RIGHT * wide / 2, q + RIGHT * wide / 2), .8, 6)


def scaffold(x0, x1, a, floors, deep=26):
    """Poles in two rows with floors of planks at these heights."""
    top = floors[-1] + 30
    n = max(2, round((x1 - x0) / 56) + 1)
    for i in range(n):
        x = x0 + (x1 - x0) * i / (n - 1)
        for q in (a, a + deep):
            tube("bark", (P(x, q, -4), P(x + r(-1, 1), q, top + r(-6, 8))), 1.8, 8, "cut")
    for z in floors:
        for q in (a, a + deep):
            tube("bark", (P(x0 - 6, q, z - 3), P(x1 + 6, q, z - 3)), 1.5, 7, "cut")
        planks("board", P(x0 - 4, a - 1, z - 1), RIGHT * (x1 - x0 + 8), AWAY * (deep + 2), 4, 1.6, [(.72, .56, .44), (.84, .66, .5), (.66, .5, .4)], .5, 2, 3)
    B(P(x0, a - 1, 2), P(x0 + (x1 - x0) / (n - 1), a - 1, floors[-1] - 4), 1.4)


def crane2(high=190, out_=70, hook=120):
    """A tall crane of beams; its arm reaches to the left."""
    for x, a in ((-15, -15), (15, -15), (-15, 15), (15, 15)):
        B(P(x, a), P(x * .25, a * .25, high * .72), 3)
    for z in (.22, .45):
        k = 1 - z
        for x0, a0, x1, a1 in ((-15, -15, 15, -15), (15, -15, 15, 15), (-15, -15, -15, 15), (-15, 15, 15, 15)):
            B(P(x0 * k, a0 * k, high * z), P(x1 * k, a1 * k, high * z), 2)
    B(P(0, 0, high * .5), P(0, 0, high * .8), 4)
    B(P(26, 0, high * .62), P(-out_, 0, high), 3.6)
    B(P(0, 0, high * .52), P(-out_ * .55, 0, high * .86), 2.4)
    tube("rope", (P(-out_, 0, high), P(12, -8, high * .3)), 1.0, 6)
    for x in (-9, 9):
        tube("rope", (P(-out_, 0, high), P(-out_ + x, -6, hook)), 1.1, 6)
    with at(0, 0):
        wheel("board", "iron", P(6, -16, high * .2), (FRONT.x, FRONT.y, 0), 25, 3.4, 8, 9, spoke="beam")


def men(g, who):
    """(kind, move or pose, frame, x, a, heading, team[, size])"""
    for kind, move, frame, x, a, head, team, *size in who:
        p = g.at(x, a) + UP * .4
        k = size[0] if size else 1.6
        if callable(move):
            posed(kind, f"q{id(move)}", move, p, head, team, k)
        else:
            man(kind, move, frame, p, head, team, k)


def green(g, p, tufts=900, flowers=40, bushes=16):
    g.scatter(p["tufts"], tufts, 1, sizes=(.6, 1.1), room=.85)
    g.scatter(p["flowers"], flowers, 2, sizes=(.7, 1.1))
    g.scatter(p["pebbles"], 24, 3, road=1, sand=1, sizes=(.5, 1.0))
    g.scatter(p["bushes"], bushes, 4)


# ---- the name is being built -----------------------------------------------------------------------------------------

def site(w, h, letters=True):
    """letters=False: the same place before anybody thought of a name, for pages that have their own words."""
    main = [(-900, -122), (-520, -134), (-200, -120), (120, -132), (430, -118), (900, -140)]
    back = [(-900, 190), (-420, 196), (-100, 176), (200, 190), (560, 170), (900, 190)]
    g = Ground(2300, 1900, [(main, 34), (back, 24), ([(-420, 196), (-520, 60), (-560, -130)], 20), ([(470, 176), (560, 40), (600, -126)], 22)],
               [(0, -30, 560, 84), (150, 300, 200, 140), (-300, 280, 100, 80), (470, 40, 90, 70)], None, [(-700, 900, 420, 200, 90), (250, 980, 520, 220, 110), (900, 900, 300, 200, 80)])
    house(g, "headquarters", 150, 330, 1.12, None, (260, 230))
    house(g, "inn", -300, 270, 1.1, None, (130, 130))
    house(g, "toolmaker", -120, 300, 1.05, GREY, (120, 120))
    house(g, "store", 420, 300, 1.0, BROWN, (180, 160), lambda: stores4.roman4(False))
    house(g, "lookout", -470, 330, 1.0, None, (70, 70))
    q = P(-452, 0, -1)
    # (the last letter still hangs on the crane, high enough that nobody takes it for a mistake)
    a = golden("Wusel Engine", q, 120, 14, tilt={11: (-4, 8, 40)}) if letters else []
    if letters:
        wide = a[-1][2] + a[-1][3]
        print("letters are", wide, "wide", flush=True)
        X, W_ = [q_[2] - 452 for q_ in a], [q_[3] for q_ in a]    # where each begins, and its width
        end = X[10] + 8 + W_[10] * .5
        put(thing("scaffold", scaffold, X[9] - 6, X[9] + W_[9] + 4, 20, (46, 88)), P(0, 0))
        put(thing("crane2", crane2, 222, 62, 119), g.at(end + 66, 16))
        put(thing("ladder", ladder, P(X[1] + W_[1] * .5, -34, 0), P(X[1] + W_[1] * .5, 4, 104)), P(0, 0))
        put(thing("logs", stacks, "logs", 0, 0), g.at(X[5] - 26, 26), 0, 1.2)
        posed(R4, "w1", WAVE, P(X[1] + W_[1] * .5, -4, 80), 270, RED, 1.6)
        posed(R4, "sit", seated, P(X[4] + W_[4] * .42, 17, 70), 100, BLUE, 1.6)
        man("s3-roman-vehiclemaker", "work", 5, P(X[9] + W_[9] * .4, 28, 46), 90, RED, 1.6)
        men(g, [(R4, PULL, 0, end + 112, -14, 200, RED), (R4, WAVE, 0, end - 6, -92, 60, PURPLE)])
    else:
        put(thing("scaffold", scaffold, 230, 330, 20, (46, 88)), P(0, 0))
        put(thing("crane2", crane2, 226, 62, 136), g.at(470, 16))
        put(thing("logs", stacks, "logs", 0, 0), g.at(20, 10), 0, 1.4)
        put(thing("boards2", stacks, "boards", 0, 0), g.at(-150, 20), 0, 1.4)
        men(g, [(R4, PULL, 0, 520, -14, 200, RED), ("s3-roman-vehiclemaker", "work", 5, -176, 6, 20, RED)])
        man("s3-roman-vehiclemaker", "work", 5, P(290, 30, 46), 90, RED, 1.6)
        posed(R4, "sit", seated, P(248, 17, 86), 100, BLUE, 1.6)
    put(thing("boards", stacks, "boards", 0, 0), g.at(-300, -92), 20, 1.2)
    put(thing("crates", stacks, "crates", 0, 0), g.at(214, -88), 30, 1.1)
    men(g, [(R4, "walk_plank", 4, -400, -148, 0, RED), (R4, "walk_plank", 10, -338, -150, 0, RED), (T4, "walk_coal", 3, 140, -146, 180, YELLOW), (M4, "walk", 5, 30, -138, 180, GREEN),
            ("s3-roman-vehiclemaker", "work", 7, -246, -112, 200, RED), (VK, "walk", 2, 500, -140, 180, BLUE), ("s3-amazon-gardener", "work", 3, -110, -118, 250, PURPLE),
            (AL, "walk", 4, -200, 186, 0, BLUE), ("s4-roman-pikeman2", "walk", 0, 60, 206, 90, RED)])
    cart_at(g.at(316, -156), 180, RED, "roman", 1.5)
    f = g.at(-496, -120)
    put(thing("fire", __import__("camp").campfire, 2), f, size=1.3)
    lamp(f + UP * 22 + FRONT * 6, 260000, (1, .5, .16), 6)
    for dx, da, head, kind, team in ((-34, 4, 340, VK, BLUE), (32, 10, 200, T4, YELLOW)):
        posed(kind, "sitf", seated, g.at(-496 + dx, -120 + da) + UP * 7, head, team, 1.6)
    for x in (-430, -260, -90, 80, 250, 420) if letters else (-430, -90, 250):   # light for the letters from below, as from torches
        lamp(P(x, -78, 30), 62000, (1, .66, .32), 10)
    for x, a_, z in ((-300, 200, 60), (-120, 226, 40), (120, 230, 60), (60, 330, 50), (420, 220, 50)):
        lamp(P(x, a_, z), 160000, (1, .56, .22), 6)
    p = plants()
    g.scatter(p["firs"], 190, 11, near=[(x, a_, 130) for x, a_ in ((-760, 420), (-620, 560), (-400, 620), (-160, 600), (80, 640), (330, 620), (600, 560), (760, 420), (860, 200), (-860, 200))], sizes=(1.0, 1.6), rock_=.95)
    g.scatter(p["oaks"], 12, 12, near=[(-560, 260, 90), (-200, 460, 60), (560, 330, 70), (0, 420, 60), (700, 60, 70), (-700, 60, 60)], sizes=(1.0, 1.5))
    g.keep(0, -20, 540, 60)
    green(g, p, 1300, 60, 22)
    # (whoever wants more height gets most of it above: the sky, not grass; a low strip stands further away, or it would show none)
    low = h / w < .4
    Eye(w, h, P(22, 16, 88), 1900, 21, 1310 if low else 1075, 0, (0, .036 if low else (h / w - 620 / 1920) * .32))
    light(**DUSK)
    sky((1.0, .56, .22), (.93, .40, .30), (.24, .20, .42))


# ---- the upright tile: friends of four peoples and the way to the castle ---------------------------------------------------

CLOSE = dict(footL=(.6, 3.2, 0, 0, 8), footR=(-.6, -3.2, 0, 0, -8))
HAIL = lambda b: stand(b, handR=(1.6, -8.4, 8.6), elbowR=(0, -1, -.2), handL=(1.2, 6.4, -8.0), **CLOSE)
STAND = lambda b: stand(b, **CLOSE, handR=(3.2, -6.6, -3.0), handL=(2.0, 6.4, -6.0))
TILES = {
    # how far before the friends the camera stands and how high; the castle's x, the height of its hill, its size;
    # friends: (who, pose, x, how far behind the first, heading, team, size)
    "tile": (400, 273, 40, 90, 1.2, [("s4-roman-pikeman2", HAIL, -53, 0, 70, RED, 1.6), ("s4-viking-pikeman2", STAND, -23, 12, 84, BLUE, 1.6),
                                     ("s3-amazon-servant", STAND, 25, 14, 98, PURPLE, 1.45), ("s4-mayan-officer", STAND, 52, 0, 108, GREEN, 1.6)]),
    "tile-wall": (285, 243, 10, 126, .95, [("s4-roman-pikeman2", HAIL, -33, 0, 70, RED, 1.6), ("s4-viking-pikeman2", STAND, -12, 12, 84, BLUE, 1.6),
                                          ("s3-amazon-servant", STAND, 12, 15, 98, PURPLE, 1.45), ("s4-mayan-officer", STAND, 33, 0, 108, GREEN, 1.6)]),
    "tile-one": (400, 273, 100, 90, 1.2, [("s4-roman-burner", None, -34, 0, 66, RED, 2.75)]),
}


def tile(w, h, which="tile"):
    """From a knoll with the friends over a valley to the castle on its hill. The place of the camera is told in pixels of a
    picture 600 wide: `f` of them for a unit at the distance of one unit."""
    near, wall, f = -1100, which == "tile-wall", 1590
    back, high, cx, hill, large, friends = TILES[which]
    way = [(4, near - 160), (6, near + 40), (60, near + 260), (-90, -640), (-150, -430), (-60, -350), (110, -300), (150, -236), (30, -190), (-90, -140), (-50, -84), (30, -50), (40, 20)]
    g = Ground(2600, 3300, [(way, 38)], [(40, 60, 210, 90), (0, near, 60, 40)], None,
               [(-640, 1300, 520, 260, 420), (150, 1500, 520, 240, 250), (760, 1250, 560, 260, 470)], 5, [(0, near - 60, 520, 330, 150), (40, 130, 520, 420, hill)])
    house(g, "headquarters", cx, 130, large, None, (250, 220))
    if which != "tile-one":
        house(g, "inn", -205, -60, .8, None, (110, 100))
    men(g, [(R4, "walk_plank", 4, 100, -304, 190, RED, 1.35), (R4, "walk_plank", 10, 140, -262, 230, RED, 1.35), (T4, "walk_coal", 3, -30, -168, 200, YELLOW, 1.35), (M4, "walk", 5, -84, -122, 300, GREEN, 1.35),
            (AL, "walk", 4, -120, -372, 330, BLUE, 1.35), ("s3-roman-vehiclemaker", "work", 5, 210, -210, 160, RED, 1.35), (R4, WAVE, 0, -190, -250, 70, PURPLE, 1.35)])
    cart_at(g.at(6, -330), 0, RED, "roman", 1.3)
    base_ = g.at(0, near).z
    for kind, pose, x, a, head, team, size in friends:
        if pose is None:
            o = man(kind, "walk_plank", 6, P(x, near + a), head, team, size)
            o.matrix_world.translation.z = g.at(x, near + a).z - min(v.co.z for v in o.data.vertices) * size - .4   # his sole on the ground
            continue
        posed(kind, f"f{id(pose)}", pose, P(x, near + a, g.at(x, near + a).z + .3), head, team, size)
    if wall:
        put(thing("wall", low_wall, 190, 21), P(-95, near - 20, base_ - 1))
    for x, a, z, power in ((cx, -40, 60, 260000), (-196, -140, 50, 80000 if which != "tile-one" else 0), (-110, near - 200, base_ + 120, 190000), (90, near - 210, base_ + 70, 70000)):
        lamp(P(x, a, z), power, (1, .62, .30), 10)
    p = plants()
    g.keep(0, near, 260, 110)
    g.keep(20, -230, 190, 170)
    g.scatter(p["firs"], 230, 11, near=[(x, a_, 140) for x, a_ in ((-520, 60), (-420, 330), (-240, 470), (40, 520), (320, 480), (520, 300), (560, 60), (-560, -240), (580, -240), (-400, -440), (430, -420))], sizes=(1.0, 1.6), rock_=.95)
    g.scatter(p["oaks"], 12, 12, near=[(-330, -190, 70), (330, -230, 70), (-250, -480, 60), (270, -470, 60)], sizes=(1.0, 1.5))
    green(g, p, 2600, 160, 26)
    pitch, far = math.radians(3), 1440
    Eye(w, h, P(0, near - back + far * math.cos(pitch), high - far * math.sin(pitch)), far, 3, far * 600 / f)
    light(**dict(DUSK, travel=(.95, .10, -.60)))
    sky(*[(1.0, .56, .22)] * 3)                             # finish.py makes the evening sky of it
    haze(1900, 2400, (1.0, .56, .22), .5)


def low_wall(long, high):
    """A wall of field stones with flat ones on top."""
    rng = random.Random(5)
    for row in range(3):
        x = -rng.random() * 8
        while x < long:
            wide = rng.uniform(9, 14)
            rock("stone", P(x + wide / 2, rng.uniform(-1, 1), high * (row + .5) / 3.4), (wide * .53, 6, high / 3.4 * .58), vary=.14)
            x += wide
    x = -4
    while x < long:
        wide = rng.uniform(13, 20)
        rock("stone", P(x + wide / 2, 0, high * .95), (wide * .52, 8, 2.6), vary=.14)
        x += wide


# ---- the evening by the sea --------------------------------------------------------------------------------------------

def shore(w, h):
    coast = lambda x, a: -110 - x + 60 * np.sin(a / 210.0 + .4) + np.maximum(0, a - 300) * .22
    street = [(-60, -330), (20, -200), (70, -60), (130, 90), (240, 250), (420, 420), (600, 700)]
    g = Ground(3000, 4800, [(street, 46), ([(70, -60), (-20, 30), (-70, 100)], 26), ([(130, 90), (330, 60), (640, 90)], 30)],
               [(330, 330, 240, 200), (300, -30, 120, 90), (-40, 160, 70, 120), (560, 130, 110, 90)], coast, [(900, 1300, 700, 420, 260), (300, 1500, 500, 300, 170), (1300, 800, 420, 420, 200)], step=6.5)
    far_ = bpy.data.meshes.new("far-sea")
    far_.from_pydata([P(x, a, -5.6) for x, a in ((-60000, -3000), (60000, -3000), (60000, 80000), (-60000, 80000))], [], [(0, 1, 2, 3)])
    at_ = far_.attributes.new("deep", "FLOAT", "POINT")
    at_.data.foreach_set("value", np.ones(4, np.float32))
    far_.materials.append(water_material())
    bpy.context.scene.collection.objects.link(bpy.data.objects.new("far-sea", far_))
    house(g, "headquarters", 390, 430, 1.35, None, (260, 230))
    house(g, "inn", 330, 20, 1.25, None, (140, 130))
    house(g, "toolmaker", 590, 190, 1.2, GREY, (130, 120))
    house(g, "store", 90, 420, 1.1, BROWN, (170, 150), lambda: stores4.roman4(False))
    k = 1.15
    o = P(-104, 74, 0)
    put(thing("quay", quay, 250, 104), o, size=k)
    put(thing("crane", crane), o + V((30, 66, 1)) * k, size=k)
    for q, n, t in ((V((22, 22, 1)), "crates", 0), (V((66, 100, 1)), "casks", 0), (V((74, 34, 1)), "sacks", 0)):
        put(thing("pile-" + n, stacks, n, 0, 0), o + q * k, t, k)
    g.keep(-70, 150, 190, 200)
    put(thing("lighthouse", lighthouse), P(-800, 1000, -2), size=1.2)
    for i, (x, a, z) in enumerate(((-800, 985, 2.2), (-860, 1020, 1.7), (-750, 1030, 1.5))):
        put(thing(f"crag-{i}", crag, 18, 6, seed=80 + i), P(x, a, -8), i * 70, z)
    ship_at(P(-330, 210, -4), 196, 1.3)
    men(g, [(R4, "walk_plank", 4, 34, -112, 60, RED, 1.7), (R4, "walk_plank", 9, 74, -58, 60, RED, 1.7), (T4, "walk_coal", 3, 128, 40, 236, YELLOW, 1.7), (M4, "walk", 5, 180, 160, 240, GREEN, 1.7),
            ("s3-roman-servant", "walk_drink", 4, 236, -36, 0, WHITE, 1.7), (AL, "walk", 3, 300, 280, 230, BLUE, 1.7),
            ("s3-roman-hunter", "walk_meat", 4, 300, 200, 240, GREEN, 1.7), ("s3-amazon-gardener", "work", 3, 176, -96, 200, PURPLE, 1.7), ("s4-roman-pikeman2", "walk", 0, 268, 316, 135, RED, 1.7)])
    for kind, move, frame, x, y, head in ((R4, "walk_plank", 6, 22, 130, 215), (R4, "walk_coal", 8, 30, 60, 35)):   # on the quay
        man(kind, move, frame, o + V((x, y, 1)) * k, head, RED, 1.7)
    posed(R4, "wave", WAVE, o + V((12, 14, 1)) * k, 190, RED, 1.7)
    b = g.at(330, 20)
    for kind, x, y, head, team in ((VK, -38, -28, 315, BLUE), (M4, -38, 6, 315, GREEN), (T4, 0, -18, 135, YELLOW), (R4, 0, 16, 135, RED)):
        posed(kind, "sit", seated, b + V((x, y, 2)) * 1.25, head, team, 1.6)
    cart_at(g.at(380, 74), 184, RED, "roman", 1.55)
    put(thing("fence", fence, 6, 17), g.at(150, -150), -45 + 10, 1.3)
    put(thing("corn", corn, 110, 60), g.at(180, -140), -45, 1.2)
    g.keep(230, -120, 100, 60)
    for x, a_, z, power in ((280, -40, 60, 300000), (330, 330, 80, 700000), (560, 110, 50, 260000), (60, 330, 60, 260000), (-120, 90, 60, 200000)):
        lamp(P(x, a_, z), power, (1, .56, .22), 8)
    lamp(P(-815, 960, 190), 500000, (1, .7, .35), 10)
    p = plants()
    g.scatter(p["firs"], 230, 11, near=[(x, a_, 170) for x, a_ in ((760, 520), (820, 760), (600, 860), (380, 820), (200, 760), (960, 330), (900, 100), (760, 980), (1050, 620))], sizes=(1.1, 1.8), rock_=.95)
    g.scatter(p["oaks"], 14, 12, near=[(500, -80, 80), (180, 300, 50), (700, 260, 80), (20, 620, 80), (640, -60, 70)], sizes=(1.1, 1.6))
    green(g, p, 1500, 90, 26)
    Eye(w, h, P(10, 60, 100), 1080, 9.5, 1080, 0, (0, .055))
    light(**DUSK)
    sky((1.0, .56, .22), (.93, .40, .30), (.24, .20, .42))
    haze(1350, 1950, (1.0, .56, .22), 1.0)


# ---- the village on a gear wheel ---------------------------------------------------------------------------------------

def gear_wheel(radius, teeth, thick=46, tooth=34, mat="brass", first=0.0):
    """A rim with teeth, its upper edge at height 4."""
    material("brass", [(196, 124, 26), (240, 176, 52), (255, 216, 112)], (.05, .05, .05), 2, (.2, .8), .12, .36, .55, glow=.05, crevice=.5)
    material("rim", [(92, 48, 20), (146, 86, 36), (196, 134, 66)], (.05, .05, .05), 2, (.2, .8), .15, .45, .4, crevice=.6)
    lathe("rim", [(radius - 16, 1), (radius - 13, 5), (radius + 3, 5), (radius + 6, 2), (radius + 6, 4 - thick), (radius - 10, -thick - 2)], 120, vary=.05)
    lathe(mat, [(radius + 5, -8), (radius + 9, -11), (radius + 9, 11 - thick), (radius + 5, 8 - thick)], 120, vary=.03)
    n = teeth
    for i in range(n):
        w = first + 360 * i / n
        d, side = polar(w), polar(w + 90)
        half, tip = math.pi * radius / n * .54, math.pi * radius / n * .34
        a, b = radius + 2, radius + tooth
        top, low = 2, 2 - thick
        pts = [d * a - side * half, d * a + side * half, d * b + side * tip, d * b - side * tip]
        v = [V((q.x, q.y, top)) for q in pts] + [V((q.x, q.y, low)) for q in pts]
        inner = [V((q.x, q.y, top + 2.6)) - d * s for q, s in zip([d * (a + 4) - side * (half - 4), d * (a + 4) + side * (half - 4), d * (b - 4) + side * (tip - 3), d * (b - 4) - side * (tip - 3)], (0, 0, 0, 0))]
        piece(mat, v + inner, [(4, 5, 1, 0), (5, 6, 2, 1), (6, 7, 3, 2), (7, 4, 0, 3), (0, 1, 9, 8), (1, 2, 10, 9), (2, 3, 11, 10), (3, 0, 8, 11), (8, 9, 10, 11)], vary=.06)
        rock("iron", d * (a + tooth * .42) + UP * 4.6, (3.4, 3.4, 2.2), 1, 0, vary=0)


def disc_of(radius, mid, fields, material_, step=3.0, z=0.0, high=None):
    """A round piece of ground."""
    xs = np.arange(-radius - step, radius + step, step)
    X, Y = np.meshgrid(xs, xs)
    n, m = X.shape
    q = np.hypot(X, Y)
    k = np.minimum(1, (radius - 1) / np.maximum(q, 1))       # what lies outside is pulled to the edge
    X, Y = X * k, Y * k
    H = np.full(X.shape, z) if high is None else high(X, Y) + z
    pts = np.stack([X.ravel() * RIGHT.x + Y.ravel() * AWAY.x + mid.x, X.ravel() * RIGHT.y + Y.ravel() * AWAY.y + mid.y, H.ravel()], 1)
    i = np.arange(n * m).reshape(n, m)
    f = np.stack([i[:-1, :-1], i[:-1, 1:], i[1:, 1:], i[1:, :-1]], -1).reshape(-1, 4)
    f = f[(q.ravel()[f] < radius + step).any(1)]
    o = Land.surface(None, "disc", pts, f, {n_: fn(X, Y) for n_, fn in fields.items()})
    o.data.materials.append(material_)
    return o


def road_field(lines, yards):
    def field(X, Y):
        out_ = np.zeros(X.shape)
        wob = (fractal(X, Y, 14, 5) - .5) * 8
        for pts, wide in lines:
            q = np.array(line_points(np.array(pts, float), 5))
            near = np.min(np.hypot(X[..., None] - q[:, 0], Y[..., None] - q[:, 1]), -1)
            out_ = np.maximum(out_, 1 - smooth(wide * .36, wide * .74, near + wob))
        for x, y, rx, ry in yards:
            out_ = np.maximum(out_, 1 - smooth(.72, 1.05, np.hypot((X - x) / rx, (Y - y) / ry) + wob * .02))
        return out_
    return field


def wheels(clear=True):
    """The big wheel with the village and the small one with the sea."""
    four.common()
    R, r2, n, n2 = 300, 132, 22, 10
    none = lambda X, Y: np.zeros(X.shape)
    lanes = [([(-250, -60), (-120, -96), (20, -110), (150, -70), (262, -30)], 26), ([(20, -110), (10, -200), (40, -276)], 24), ([(-120, -96), (-170, 40), (-120, 190)], 20)]
    o = V((0, 0, 0))
    to = -45 - math.degrees(math.atan2(.37, .93))            # where the small wheel is: there the big one has a gap, and the small one a tooth
    put(thing("wheel", gear_wheel, R, n, 56, 38, first=to + 180 / n), o)
    disc_of(R - 12, o, dict(road=road_field(lanes, [(40, 60, 170, 130), (-190, 60, 70, 60), (150, -150, 70, 46)]), sand=none, rock=none), ground_material(), 3.0, 0, lambda X, Y: (fractal(X, Y, 90, 3) - .5) * 5)
    mid = P((R + r2 + 55) * .93, -(R + r2 + 55) * .37)
    put(thing("wheel2", gear_wheel, r2, n2, 56, 38, first=to + 180), mid)
    disc_of(r2 - 12, mid, dict(deep=lambda X, Y: smooth(-60, 90, X * .4 - Y * .4 + 40)), water_material(), 4.0, -3)
    put(calm(thing("headquarters", headquarters), None), P(30, 96), 0, 1.0)
    put(thing("inn", inn), P(-186, 70), 0, .95)
    put(calm(thing("toolmaker", toolmaker), GREY), P(176, -110), 0, .9)
    put(thing("well", well), P(-60, -160), 20, 1.1)
    put(thing("corn", corn, 74, 50), P(-170, -120), -45, 1.0)
    put(thing("fence", fence, 4, 16), P(-176, -146), -45, 1.0)
    p = plants()
    rng = random.Random(3)
    for i in range(46):                                     # a wood along the back
        w = math.radians(rng.uniform(28, 168))
        q = rng.uniform(.80, .945) * (R - 14)
        put(rng.choice(p["firs"]), P(math.cos(w) * q, math.sin(w) * q), rng.random() * 360, rng.uniform(.72, 1.05))
    for x, a in ((-262, -30), (250, 60), (-100, -238), (112, -232)):
        put(p["oaks"][0], P(x, a), x, .95)
    taken = [(30, 80, 165, 130), (-186, 70, 80, 80), (176, -110, 80, 70), (-60, -160, 26, 26), (-140, -110, 70, 50)]
    field = road_field(lanes, [(40, 60, 170, 130)])
    for i in range(420):
        w, q = rng.random() * 6.283, math.sqrt(rng.random()) * (R - 24)
        x, a = math.cos(w) * q, math.sin(w) * q
        if any(((x - c) / e) ** 2 + ((a - d) / f) ** 2 < 1 for c, d, e, f in taken) or field(np.array([[x]]), np.array([[a]]))[0, 0] > .15:
            continue
        put(rng.choice(p["tufts"] if i % 12 else p["flowers"]), P(x, a), rng.random() * 360, rng.uniform(.6, 1.05))
    for kind, move, frame, x, a, head, team in ((R4, "walk_plank", 4, -150, -92, 0, RED), (R4, "walk_plank", 10, -92, -100, 0, RED), (T4, "walk_coal", 3, 100, -92, 170, YELLOW), (M4, "walk", 5, 22, -190, 90, GREEN),
                                                ("s3-roman-vehiclemaker", "work", 5, 140, -170, 180, RED), (AL, "walk", 3, 210, -40, 200, BLUE), ("s4-roman-pikeman2", "walk", 0, -36, 66, 135, RED),
                                                (R4, "walk_coal", 8, 20, 50, 315, RED), ("s3-amazon-gardener", "work", 3, -112, -150, 210, PURPLE)):
        man(kind, move, frame, P(x, a, 1), head, team, 1.5)
    b = P(-186, 70)
    for kind, x, y, head, team in ((VK, -38, -28, 315, BLUE), (M4, -38, 6, 315, GREEN), (T4, 0, -18, 135, YELLOW), (R4, 0, 16, 135, RED)):
        posed(kind, "sit", seated, b + V((x, y, 2)) * .95, head, team, 1.3)
    put(thing("lighthouse", lighthouse), mid + P(-52, 44, -2), size=.8)
    put(thing("crag-0", crag, 18, 6, seed=80), mid + P(-54, 40, -8), 0, 1.3)
    ship_at(mid + P(24, -30, -2), 200, .82)
    man(R4, "walk_plank", 6, P(R + 18, -6, 6), 200, RED, 1.5)   # one crosses the teeth
    posed(R4, "wave", WAVE, P(-R * .80, -R * .62 - 6, 7), 110, RED, 1.5)
    for q, power in ((P(-20, 10, 60), 220000), (P(-210, 20, 50), 120000), (P(140, -160, 40), 90000), (mid + P(-60, 10, 110), 90000)):
        lamp(q, power, (1, .56, .22), 6)
    return mid


def gear(w, h):
    wheels()
    base.light(**dict(DUSK, travel=(.95, -.45, -.72), sun=5.6, sun_color=(1, .66, .38), sky=.95))
    v = View(w, h, h / 640 if w / h > 1.2 else w / 900, (0, 0, 0, 0))
    v.camera()
    o = bpy.context.scene.camera
    side, up = o.matrix_world.to_3x3() @ V((1, 0, 0)), o.matrix_world.to_3x3() @ V((0, 1, 0))
    o.matrix_world.translation += side * (SHIFT[0] * v.W / v.scale) + up * (SHIFT[1] * v.H / v.scale)


SHIFT = [.245, .03]


# ---- the name alone, and the icons ---------------------------------------------------------------------------------------

def name(w, h, rows=("Wusel Engine",)):
    four.common()
    base.extra()
    kit.PILES.clear()
    size, step = 100, 128
    widths = []
    for j, text in enumerate(rows):
        a = golden(text, P(0, 0, (len(rows) - 1 - j) * step), size, 0, tilt={i: (0, 0, 0) for i in range(20)})
        wide = a[-1][2] + a[-1][3]
        widths.append(wide)
        for o, o2, *_ in a:                                 # compose.py draws the dark rim
            o.matrix_world = Matrix.Translation(RIGHT * -wide / 2) @ o.matrix_world
            bpy.data.objects.remove(o2)
    wide = max(widths) + 40
    high = step * len(rows) + 10
    Eye(w, h, P(0, 0, high / 2 - 18), 3000, 4, max(wide, high * w / h))
    base.light(**dict(DUSK, travel=(.55, -.9, -.95), sun=3.4, sun_color=(1, .86, .66), sky=.9, sky_color=(.9, .85, .95)))


def icon_letter(w, h, small=False):
    four.common(); base.extra(); kit.PILES.clear()
    a = golden("W", P(0, 0), 100, 6, tilt={0: (0, 0, 0)})
    wide = a[0][3]
    a[0][0].matrix_world = Matrix.Translation(RIGHT * -wide / 2) @ a[0][0].matrix_world
    bpy.data.objects.remove(a[0][1])
    if not small:
        posed(R4, "wave", lambda b: seated(b, handR=(1.6, -8.4, 8.6), elbowR=(0, -1, -.2)), P(-6, 4, 82), 90, RED, 2.7)
    Eye(w, h, P(0, 0, 82), 1500, 8, 196)
    base.light(**dict(DUSK, travel=(.55, -.9, -.95), sun=3.6, sun_color=(1, .82, .6), sky=.9, sky_color=(.9, .85, .95)))


def icon_settler(w, h):
    four.common(); base.extra(); kit.PILES.clear()
    man(R4, "walk_plank", 4, P(0, 0), 62, RED, 6.0)
    Eye(w, h, P(0, 0, 118), 1700, 10, 250)
    base.light(**dict(DUSK, travel=(.75, -.8, -.85), sun=4.4, sun_color=(1, .76, .50), sky=.95, sky_color=(.85, .82, .95)))


def cottage():
    """A small house that can still be told from far away: red roof, light walls, a door and a window."""
    x0, y0, x1, y1, H, R_ = 0, 0, 74, 60, 40, 44
    for a, b in around(x0, y0, x1, y1):
        lime_wall(a, b, 0, H)
    timbers("beam", x0, y0, x1, y1, H, R_, "y", 3.4, 9, 8)
    gables(lambda a, b, z0, z1, s=None: lime_wall(a, b, z0, z1, s), x0, y0, x1, y1, H, R_, "y", 4)
    gable_roof("tile", x0, y0, x1, y1, H, R_, "y", 8, 5, REDS)
    side, end = around(x0, y0, x1, y1)[:2]
    opening(*side, 20, 40, 0, 28, "beam", None, 3.4, 7)
    window(*end, 26, 48, 14, 32, "beam", (1, .8, .4), (1, 1), 2.0)


def icon_gear(w, h, small=False):
    """small: for 16 to 32 pixels, fewer and larger parts."""
    four.common()
    R_, n = 100, 8 if small else 12
    put(thing("wheel", gear_wheel, R_, n, 44 if small else 34, 36 if small else 30, first=0 if small else 15), V((0, 0, 0)), 0, 1.0)
    none = lambda X, Y: np.zeros(X.shape)
    disc_of(R_ - 12, V((0, 0, 0)), dict(road=road_field([([(-10, -30), (-20, -90)], 24)], []), sand=none, rock=none), ground_material(), 2.0)
    put(thing("cottage", cottage), V((-58, -46, 0)) if small else V((-22, -14, 0)), 0, 1.75 if small else 1.5)
    if not small:
        man(R4, "walk_plank", 4, P(-44, -52, 1), 160, RED, 2.2)
        p = plants()
        for x, a, k in ((66, 26, .95), (-70, 20, .85), (52, 56, .9)):
            put(p["firs"][0], P(x, a), 0, k)
    v = View(w, h, w / 300)
    v.camera()
    bpy.context.scene.camera.matrix_world.translation += UP * 26
    lamp(P(-50, -40, 50), 60000, (1, .6, .25), 6)
    base.light(**dict(DUSK, travel=(.95, -.55, -.85), sun=4.2, sun_color=(1, .74, .48), sky=.95, sky_color=(.75, .74, .95)))


SCENES = {**{q: (lambda w, h, q=q: tile(w, h, q), 1200, 1800, False) for q in TILES}, "site": (site, 1920, 620, False), "place": (lambda w, h: site(w, h, False), 1920, 620, False), "shore": (shore, 1920, 620, False), "gear": (gear, 1920, 620, True), "name": (name, 1600, 260, True),
          "name2": (lambda w, h: name(w, h, ("Wusel", "Engine")), 1000, 520, True), "icon-letter": (icon_letter, 512, 512, True), "icon-settler": (icon_settler, 512, 512, True), "icon-gear": (icon_gear, 512, 512, True),
          "icon-letter-small": (lambda w, h: icon_letter(w, h, True), 256, 256, True), "icon-gear-small": (lambda w, h: icon_gear(w, h, True), 256, 256, True)}

if __name__ == "__main__":
    import time
    a = sys.argv[sys.argv.index("--") + 1:]
    f, w, h, clear = SCENES[a[0]]
    percent, samples = int(a[2]) if len(a) > 2 else 50, int(a[3]) if len(a) > 3 else 12
    for q in a[4:]:
        if q.startswith("size="):
            w, h = (int(n) for n in q[5:].split("x"))
        if q.startswith("shift="):
            SHIFT[:] = [float(n) for n in q[6:].split(",")]
    t = time.time()
    fresh()
    dress.FRIENDLY[0] = True
    base.LAMP[0] = 6
    kit.seed(5)
    f(w, h)
    print("built", round(time.time() - t), flush=True)
    if "check" not in a:
        part = next((tuple(int(n) for n in q[5:].split(",")) for q in a if q.startswith("part=")), None)
        render(a[1], w, h, samples, percent, clear, part)
        print("rendered", round(time.time() - t), flush=True)
