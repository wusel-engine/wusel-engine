# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The buildings of the village that is the menu, made of the kit of art/buildings. The origin of each is where its flag
or door is; sides that look to the left are lit."""
from base import *

REDS = [(1, 1, 1), (1.14, .95, .85), (.72, .64, .62), (.9, .82, .76), (1.1, 1.12, 1.0), (.84, .9, .76)]
OCHRES = [(1, 1, 1), (1.12, .95, .8), (.68, .62, .56), (1.16, .8, .55), (.84, .88, .7), (1.05, 1.1, 1.0)]
SLATES = [(1, 1, 1), (.76, .8, .86), (1.2, 1.18, 1.1), (.9, .95, 1.0), (1.05, .95, .9)]
PALE = [(1, 1, 1), (.9, .9, .94), (1.08, 1.06, 1.02), (.8, .8, .8), (.95, .9, .82)]
LIME = [(1, 1, 1), (.95, .94, .92), (1.03, 1.02, 1)]


def stone_wall(high=7.4, long=12, tints=WARM):
    return lambda a, b, z0, z1, s: ashlar("stone", a, b, z0, z1, high, long, 4.4, s, tints, bevel=1.1)


def lime_wall(a, b, z0, z1, s=None):
    """Plaster in one piece, a little uneven; openings are laid on it."""
    d, o = face(a, b)
    L = (V((*b, 0)) - V((*a, 0))).length
    box("lime", V((*a, z0)) - o * 2, o * 2, d * L, UP * (z1 - z0), .3, .3, vary=.05)


def B(a, b, q=2.3, mat="beam", **k):
    beam(mat, a, b, q, **k)


def gable_roof(mat, x0, y0, x1, y1, H, R, axis, columns, rows, tones, over=8, front=7, sag=1.8, thick=1.7, **k):
    for a, u, w in pitch(x0, y0, x1, y1, H + 3.4, R, axis, over, front):
        sheet("dark", a, u, w)
        tiles(mat, a, u, w, columns, rows, thick, tones, askew=1.4, lift=1.7, sag=sag, **k)
    # ridge
    a, u, _ = pitch(x0, y0, x1, y1, H + 5.6, R, axis, over, front)[0]
    n = max(4, int(u.length / 8))
    for i in range(n):
        p, q = a + u * (i / n), a + u * ((i + 1.12) / n)
        tube(mat, (p, q), 3.0, 8, tint=rnd.choice(tones), wobble=.03)


def round_tower(x, y, q, high, roof="tile", rise=30, tones=REDS, slits=True, mat="stone", rows=6, crown=False, tints=WARM):
    with at(x, y):
        lathe("dark", [(q - 3, 0), (q - 3, high - 1), (.1, high - 1)], 20, vary=0)
        drum(mat, q + 1.5, q - .5, 0, high, 7.2, 11, 4.4, None, tints, bevel=1.0)
        if slits:
            for w in (180, 228, 270):
                for z in (high * .55,):
                    o, d = polar(w), polar(w + 90)
                    p = o * (q + .8)
                    poly("dark", [p - d * 2.4 + UP * z, p + d * 2.4 + UP * z, p + d * 2.4 + UP * (z + 13), p - d * 2.4 + UP * (z + 13)][::-1])
        if crown:
            for p, o, d in ring(max(8, int(q * .62)), q + 1.4, high - 1):
                box(mat, p - d * 4 - o * 4, o * 6.4, d * 7.6, UP * 9, 1.0, .4, tint=rnd.choice(tints))
        for p, o, d in ring(max(10, int(q * .8)), q + 1, high - 5):
            box(mat, p - d * 3 - o * 3, o * 6, d * 5.4, UP * 4.4, .8, .3, tint=rnd.choice(tints))
    if roof:
        cap(roof, None, x, y, q + 7, high - 3, high + rise, rows, 8.4, tones, belly=-2, top=1.4)
        with at(x, y):
            rock("gilt", (0, 0, high + rise + 2.6), (2.8, 2.8, 3.4), 1, 0)
            tube("iron", ((0, 0, high + rise), (0, 0, high + rise + 13)), [1, .5], 6)


def banner(x, y, z, high=40, color=(.8, .12, .1), long=26, wide=15, wood="beam", seed_=0, out=RIGHT, wave=1.0):
    """A pole with a flag that waves to the right."""
    tube(wood, ((x, y, z), (x, y, z + high)), [1.5, 1.0], 7, wobble=.02)
    rock("gilt", (x, y, z + high + 1.4), (1.9, 1.9, 2.2), 1, 0, vary=0)
    n, m = 14, 7
    o = V(out).normalized()
    s = o.cross(UP)
    pts = []
    for j in range(m + 1):
        for i in range(n + 1):
            t, u = i / n, j / m
            a = s * math.sin(t * 7.5 + seed_ + u * .8) * 2.6 * t * wave
            pts.append(V((x, y, z + high - 1.5 - u * wide + math.sin(t * 5 + seed_) * 1.2 * t - t * t * 3)) + o * (1 + t * long) + a)
    piece("cloth", pts, [(j * (n + 1) + i, j * (n + 1) + i + 1, (j + 1) * (n + 1) + i + 1, (j + 1) * (n + 1) + i) for j in range(m) for i in range(n)], tint=color, vary=0, smooth=True)


def pennant(a, b, z, high, color, tip=True, mat="cloth"):
    """A cloth that hangs on a wall from a to b (ground places), its lower end cut to a point."""
    d, o = face(a, b)
    p, w = V((*a, z)) + o * 1.6, (V((*b, 0)) - V((*a, 0))).length
    pts, n = [], 8
    for j in range(7):
        t = j / 6
        for i in range(n + 1):
            u = i / n
            low = high * (t if not tip else t * (1 - .26 * (1 - abs(2 * u - 1)) * -1 * t * .0) + (.0))
            cut = high * .22 * (1 - abs(2 * u - 1)) * t if tip else 0
            pts.append(p + d * u * w - UP * (low + cut) + o * (.8 + math.sin(u * 9 + 1) * .8 * (.3 + t)))
    piece(mat, pts, [(j * (n + 1) + i, j * (n + 1) + i + 1, (j + 1) * (n + 1) + i + 1, (j + 1) * (n + 1) + i) for j in range(6) for i in range(n)], tint=color, vary=0, smooth=True)
    tube("beam", (p - d * 2 + UP * .8, p + d * (w + 2) + UP * .8), 1.1, 6)


def stacks(kind, x, y, turn=0):
    """What lies in a yard."""
    with at(x, y, 0, turn):
        if kind == "logs":
            logs("bark", "cut", (-22, -9, 0), (44, 0, 0), (0, 1, 0), (0, 0, 1), 4, 3, 3.2, OCHRES)
        elif kind == "boards":
            for k in range(4):
                planks("board", (-19, -8, k * 2.2), (38, 0, 0), (0, 16, 0), 4, 1.7, [(1, 1, 1), (1.15, 1.05, .9), (.85, .8, .7)], .6, 1.4, warp=.2)
        elif kind == "stones":
            for k, (i, j) in enumerate(((0, 0), (1, 0), (0, 1), (1, 1), (.5, .5))):
                box("stone", (-10 + i * 10.6, -9 + j * 9.6, 0 if k < 4 else 7.4), (9.8, 0, 0), (0, 8.8, 0), (0, 0, 7), 1.1, .5, tint=(1.15, 1.13, 1.08))
        elif kind == "sacks":
            for i, j, z in ((0, 0, 0), (9, 1, 0), (4, 8, 0), (4.6, 3.6, 8)):
                sack(i - 5, j - 4, 5.4, z, (r(.9, 1.1),) * 3)
        elif kind == "casks":
            cask("bark", "iron", 0, 0, 7, 18)
            cask("bark", "iron", 15, 3, 7, 18)
            lying_cask("bark", "iron", 4, -14, 6.4, 17, 0, 60)
        elif kind == "gold":
            for k in range(3):
                for i in range(4 - k):
                    box("gilt", (-13 + i * 7 + k * 3.5, -5, k * 4), (6, 0, 0), (0, 12, 0), (0, 0, 3.6), 1, .2, vary=.08)
        elif kind == "crates":
            crate("board", "beam", 0, 0, 16, 14, 0, 6)
            crate("board", "beam", 17, 4, 13, 11, 0, -12)
            crate("board", "beam", 3, 1, 11, 10, 14, 20)


# ---- free play: the headquarters with its yard -------------------------------------------------------------------------

def headquarters():
    """A hall under red tiles between a keep and a round stair tower; a paved yard with goods behind a low wall."""
    lay = stone_wall(8, 13)
    # hall
    x0, y0, x1, y1, H, R = 62, -58, 128, 62, 62, 42
    side, end = around(x0, y0, x1, y1)[:2]
    walls(lay, x0, y0, x1, y1, 0, H, {0: hole((42, 74, 0, 34), (14, 27, 26, 44), (92, 105, 26, 44)), 1: hole((26, 42, 20, 40))})
    timbers("beam", x0, y0, x1, y1, H, R, "y", 2.7, 8, 7)
    gables(lay, x0, y0, x1, y1, H, R, "y", 5)
    gable_roof("tile", x0, y0, x1, y1, H, R, "y", 15, 8, REDS)
    opening(*side, 42, 74, 0, 28, "beam", None, 3.2, 9)
    for q in (14, 92):
        window(*side, q, q + 13, 26, 44, "beam", (.75, .62, .4), (1, 1), 1.4)
    window(*end, 26, 42, 20, 40, "beam", (.75, .62, .4), (1, 1), 1.4)
    window(*end, 28, 40, H + 8, H + 20, "beam", (.7, .6, .4), (1, 0), 1.3)
    d, o = face(*side)
    pennant((x0 - 1, y1 - 80), (x0 - 1, y1 - 96), 58, 34, (.78, .1, .08))
    pennant((x0 - 1, y1 - 24), (x0 - 1, y1 - 40), 58, 34, (.78, .1, .08))
    # keep
    X0, Y0, X1, Y1, T = 76, 58, 146, 128, 112
    walls(lay, X0, Y0, X1, Y1, 0, T, {0: hole((26, 38, 62, 84)), 1: hole((26, 38, 62, 84))})
    for s in around(X0, Y0, X1, Y1)[:2]:
        window(*s, 26, 38, 60, 82, "beam", (.75, .62, .4), (1, 1), 1.4)
    for a, b in around(X0 - 4, Y0 - 4, X1 + 4, Y1 + 4):
        dd, oo = face(a, b)
        L = (V((*b, 0)) - V((*a, 0))).length
        n = 7
        ashlar("stone", a, b, T - 3, T + 6, 9, 13, 5, None, PALE, bevel=1.2)
        for i in range(n):
            if i % 2 == 0:
                box("stone", V((*a, T + 6)) + dd * L * i / n - oo * 5, oo * 5.4, dd * L / n, UP * 10, 1.3, .4, tint=rnd.choice(WARM))
        for i in range(8):
            box("stone", V((*a, T - 9)) + dd * (L * (i + .3) / 8) - oo * 4, oo * 5, dd * 5, UP * 6, 1, .3, tint=rnd.choice(WARM))
    piece("dark", [(X0, Y0, T + 2), (X1, Y0, T + 2), (X1, Y1, T + 2), (X0, Y1, T + 2)], [(0, 1, 2, 3)], vary=0)
    planks("board", (X0, Y0, T + 3), (0, Y1 - Y0, 0), (X1 - X0, 0, 0), 9, 1.5, OCHRES, .5, 0)
    hip("tile", X0 + 12, Y0 + 12, X1 - 12, Y1 - 12, T + 22, T + 56, 17, 7, 6, 8.4, REDS, 1.8, .28, "tile")
    for x in (X0 + 13, X1 - 13):
        for y in (Y0 + 13, Y1 - 13):
            B((x, y, T + 2), (x, y, T + 25), 2.4)
    banner((X0 + X1) / 2, (Y0 + Y1) / 2, T + 54, 40, (.82, .1, .08), 34, 20)
    pennant((X0 - 1, 104), (X0 - 1, 82), 56, 40, (.78, .1, .08))
    # stair tower
    round_tower(64, -64, 19, 82, "slate", 38, SLATES)
    # low wing
    a0, b0, a1, b1 = -44, 74, 74, 112
    walls(lay, a0, b0, a1, b1, 0, 34, {1: hole((14, 34, 0, 26), (54, 74, 0, 26), (90, 106, 0, 26)), 0: hole((12, 24, 14, 26))})
    timbers("beam", a0, b0, a1, b1, 34, 22, "x", 2.2, 7, 6)
    gables(lay, a0, b0, a1, b1, 34, 22, "x", 3)
    gable_roof("ochre", a0, b0, a1, b1, 34, 22, "x", 14, 5, OCHRES)
    e = around(a0, b0, a1, b1)[1]
    for q in (14, 54, 90):
        opening(*e, q, q + 18, 0, 22, "beam", None, 2.4, 6)
    window(*around(a0, b0, a1, b1)[0], 12, 24, 14, 26, "beam", (.75, .62, .4))
    # the yard and its wall
    flags("slab", ragged(-84, -84, 62, 76, 6), -84, -84, 62, 76, 12, PALE, 0, .01, 1.6, 1.3)
    for a, b, n in (((-86, 78), (-86, 20), 5), ((-86, -22), (-86, -84), 5), ((-84, -88), (50, -88), 11)):
        ashlar("stone", a, b, 0, 15, 7.4, 13, 8, None, WARM, bevel=1.4)
        dd, oo = face(a, b)
        L = (V((*b, 0)) - V((*a, 0))).length
        for i in range(n):
            box("stone", V((*a, 15)) + dd * (L * i / n) - oo * 9, oo * 10, dd * (L / n - .6), UP * 4, 1.4, .4, tint=rnd.choice(PALE))
    for x, y in ((-90, 20), (-90, -22)):
        pier("stone", x, y, 15, 30, 4, WARM, "stone")
        with at(x, y, 33):
            rock("gilt", (0, 0, 5), (5, 5, 5), 1, 0, vary=0)
    for x, y in ((-90, 80), (-88, -88), (50, -88)):
        pier("stone", x, y, 14, 22, 3, WARM, "stone")
    stacks("logs", 20, 48, 0)
    stacks("boards", -34, 50, 4)
    stacks("stones", -56, -58, 0)
    stacks("casks", 34, -52, 0)
    stacks("sacks", -14, -62, 0)
    stacks("crates", -70, 58, 0)


# ---- campaigns: the harbour ----------------------------------------------------------------------------------------------

def warehouse():
    """The harbour office on the quay: lime and timber under slate, a hoist."""
    x0, y0, x1, y1, H, R = 0, -40, 58, 40, 50, 36
    lay = stone_wall()
    walls(lay, x0, y0, x1, y1, 0, 22, {0: hole((26, 54, 0, 24)), 1: hole((18, 40, 0, 24))})
    walls(lime_wall, x0, y0, x1, y1, 22, H)
    gables(lime_wall, x0, y0, x1, y1, H, R, "y", 5)
    timbers("beam", x0, y0, x1, y1, H, R, "y", 2.5, 8, 7)
    side, end = around(x0, y0, x1, y1)[:2]
    for a, b in (side, end):
        d, o = face(a, b)
        L = (V((*b, 0)) - V((*a, 0))).length
        B(V((*a, 22)) + o, V((*b, 22)) + o, 2.2)
        for i in range(1, 4):
            B(V((*a, 22)) + d * L * i / 4 + o, V((*a, H)) + d * L * i / 4 + o, 1.8)
        B(V((*a, 24)) + o * .8, V((*a, H - 2)) + d * L / 4 + o * .8, 1.5)
        B(V((*b, 24)) + o * .8, V((*b, H - 2)) - d * L / 4 + o * .8, 1.5)
    gable_roof("slate", x0, y0, x1, y1, H, R, "y", 11, 7, SLATES)
    opening(*side, 26, 54, 0, 19, "beam", "bark", 2.8, 5, [(.9, .5, .36), (1, .6, .42)])
    opening(*end, 18, 40, 0, 18, "beam", None, 2.6, 5)
    window(*side, 46, 56, 30, 44, "beam", (.7, .8, .95))
    window(*side, 24, 34, 30, 44, "beam", (.7, .8, .95))
    window(*end, 22, 36, 30, 44, "beam", (.7, .8, .95))
    window(*end, 23, 35, H + 6, H + 17, "beam", (.7, .8, .95))
    with at(29, y0 - 8, H + 26):
        B((0, 8, 0), (0, -16, 0), 2)
        tube("rope", ((0, -14, 0), (0, -14, -48)), .8, 6)
    sack(29, y0 - 22, 5.6, H - 36)


def lighthouse():
    round_tower(0, 0, 17, 104, None, 0, mat="stone", tints=PALE)
    with at(0, 0, 104):
        lathe("dark", [(22, 0), (22, 1)], 24, vary=0)
        disc("board", 22, 3, 8, OCHRES, 0, 2)
        for p, o, d in ring(12, 21, 2):
            tube("iron", (p, p + UP * 9), .8, 6)
        tube("iron", [polar(w * 15, 21, 11) for w in range(25)], .9, 6, wobble=0)
        lathe("lamp", [(8, 2), (9, 10), (8, 20), (.1, 20)], 16, vary=0)
        for p, o, d in ring(6, 10, 2):
            B(p, p + UP * 20, 1.3)
    cap("tile", None, 0, 0, 16, 125, 144, 4, 8, REDS, top=1)
    with at(0, 0):
        rock("gilt", (0, 0, 146), (2.6, 2.6, 3), 1, 0)


def crane():
    """A harbour crane with a tread wheel; a crate hangs on it."""
    flags("slab", lambda x, y: abs(x) < 17 and abs(y) < 17, -18, -18, 18, 18, 10, PALE, 0, 0)
    for x, y in ((-12, -12), (12, -12), (-12, 12), (12, 12)):
        B((x, y, 0), (x * .3, y * .3, 58), 2.4)
    B((0, 0, 40), (0, 0, 66), 3)
    B((14, -14, 48), (-38, 38, 84), 2.8)              # the arm reaches to the left, over the water
    B((0, 0, 40), (-20, 20, 70), 2)
    tube("rope", ((-38, 38, 84), (-38, 38, 40)), .9, 6)
    tube("rope", ((-38, 38, 84), (6, -6, 30)), .8, 6)
    crate("board", "beam", -38, 38, 17, 14, 26, 10)
    with at(6, -6):
        wheel("board", "iron", (4, -9, 20), (1, 1, 0), 17, 2.6, 8, 7, spoke="beam")


def plain_gold():
    m = bpy.data.materials.new("letters")
    m.use_nodes = True
    n, l = m.node_tree.nodes, m.node_tree.links
    b = n["Principled BSDF"]
    b.inputs["Base Color"].default_value = stage.linear((248, 188, 58))
    b.inputs["Metallic"].default_value, b.inputs["Roughness"].default_value = .45, .34
    b.inputs["Emission Color"].default_value, b.inputs["Emission Strength"].default_value = stage.linear((236, 164, 40)), .16
    t = n.new("ShaderNodeTexNoise")
    t.inputs["Scale"].default_value, t.inputs["Detail"].default_value = .12, 5
    c, bp = n.new("ShaderNodeTexCoord"), n.new("ShaderNodeBump")
    l.new(c.outputs["Object"], t.inputs["Vector"])
    bp.inputs["Strength"].default_value, bp.inputs["Distance"].default_value = .35, 1.5
    l.new(t.outputs["Fac"], bp.inputs["Height"])
    l.new(bp.outputs[0], b.inputs["Normal"])
    return m


def title(size=74):
    """The name on a scaffold that stands in the bay: letters of gilded wood, two rows; the last one is just being hung."""
    font = bpy.data.fonts.load(HERE + "/fonts/AlegreyaSC-Black.ttf")
    lean = math.radians(20)
    gold = plain_gold()
    edge = bpy.data.materials.new("letter-edge")
    edge.use_nodes = True
    edge.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (.045, .014, .006, 1)
    edge.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = .7
    wide = 0
    for row, (text, z, x0) in enumerate((("Wusel", 104, 6), ("Engine", 16, 26))):
        x = x0
        for i, ch in enumerate(text):
            cu = bpy.data.curves.new("letter", "FONT")
            cu.body, cu.size, cu.extrude, cu.bevel_depth, cu.bevel_resolution, cu.font = ch, size * 1.42, 3.4, 1.4, 2, font
            cu.offset = -1.5                                # the bevel makes them fatter again
            o = bpy.data.objects.new("letter", cu)
            bpy.context.scene.collection.objects.link(o)
            bpy.context.view_layer.update()
            up = (UP * math.cos(lean) + AWAY * math.sin(lean))
            f = RIGHT.cross(up)
            m = Matrix((RIGHT, up * 1.16, f)).transposed().to_4x4()
            last = row == 1 and i == len(text) - 1
            m.translation = RIGHT * x + UP * z + FRONT * 4
            o.matrix_world = m @ Matrix.Rotation(math.radians(-3.5 if last else r(-1.2, 1.2)), 4, "Z")
            cu.materials.append(gold)
            back = cu.copy()                                # a dark board behind each letter is its outline
            back.offset, back.extrude, back.bevel_depth = 2.0, 1.6, .5
            back.materials.clear()
            back.materials.append(edge)
            o2 = bpy.data.objects.new("letter-back", back)
            bpy.context.scene.collection.objects.link(o2)
            o2.matrix_world = Matrix.Translation(-f * 5.5) @ o.matrix_world
            x += o.bound_box[4][0] + size * .085
        wide = max(wide, x)
        B(RIGHT * (x0 - 16) + UP * (z - 5), RIGHT * (x + 14) + UP * (z - 5), 4.4, "bark", tint=(1.1, .95, .8))
        planks("board", RIGHT * (x0 - 14) + UP * (z - 1.6) + FRONT * 16, RIGHT * (x - x0 + 26), AWAY * 22, 3, 2.2, [(.62, .46, .36), (.72, .54, .42), (.56, .42, .34)], .5, 1.6, 3)
    for x in (-4, wide * .33, wide * .67, wide + 6):
        p = RIGHT * x + AWAY * 9
        tube("bark", (p - UP * 30, p + UP * 190), 3.8, 9, "cut", tint=(1.1, 1, .9))
        tube("bark", (p + AWAY * 46 - UP * 30, p + UP * 128), 2.8, 8, "cut")
        tube("rope", [p + polar(w * 60, 5, 96 + w * .25) for w in range(25)], 1, 5)
    for a, b_ in ((-4, .33), (.67, 1)):
        x0, x1 = (a if a < 0 else wide * a), (wide * b_ if b_ < 1 else wide + 6)
        B(RIGHT * x0 + AWAY * 12 + UP * 20, RIGHT * x1 + AWAY * 12 + UP * 92, 1.8)
    return wide


def quay(long=300, deep=54, pier_=150):
    """A quay of big stones along the ground line y = 0 .. deep, x to the right back; a wooden pier runs out."""
    ashlar("stone", (0, long), (0, 0), -26, 1, 9, 17, 8, None, WARM, bevel=1.6)
    ashlar("stone", (0, 0), (deep, 0), -26, 1, 9, 17, 8, None, WARM, bevel=1.6)
    flags("slab", lambda x, y: 0 < x < deep and 1 < y < long, 0, 1, deep, long, 14, PALE, 0, 0, 1.8, 1.35)
    for y in range(16, long, 46):
        with at(7, y):
            lathe("iron", [(3.6, 1), (3, 6), (4.6, 8.6), (3.6, 10.4), (.1, 11)], 14, vary=0)


def jetty(long=150, wide=34):
    """Boards on piles, along -x."""
    for i in range(int(long / 26) + 1):
        for y in (0, wide):
            tube("bark", ((-i * 26 - 6, y, -30), (-i * 26 - 6 + r(-1, 1), y, 9 + r(0, 4))), 3.4, 9, "cut", tint=(.8, .8, .8))
        B((-i * 26 - 6, -3, -2), (-i * 26 - 6, wide + 3, -2), 2.2)
    planks("board", (4, 0, 0), (0, wide, 0), (-long - 4, 0, 0), int(long / 6.4), 2, [(.9, .86, .8), (1, .95, .88), (.72, .7, .68), (.84, .76, .64)], .8, 1.6)


# ---- ranked matches: the arena --------------------------------------------------------------------------------------------

def arena(q=104):
    """A ring of stone steps, high behind and low in front, sand within; two gates with a red and a blue banner."""
    deg = lambda w: abs((w - 225 + 180) % 360 - 180)            # 0 in front
    hole_ = lambda w: deg(w) < 13
    lathe("sand", [(.1, .6), (q * .56, .8), (q * .6, 1)], 48, vary=0)
    for i in range(1, 6):                                       # rings raked in the sand
        tube("sand", [polar(w * 10, q * .1 * i, .7) for w in range(37)], .5, 4, wobble=.02, tint=(.86, .8, .74), vary=0)
    rows = 5
    for k in range(rows):
        q0 = q * .6 + k * q * .082
        low = lambda w, z: hole_(w) or deg(w) < 62 and k > 0 or deg(w) < 80 and k > 2
        drum("stone", q0, q0, 0 if k == 0 else 4 + k * 8 - 8, 12 + k * 8, 8, 14, q * .085, low, PALE if k else WARM, bevel=1.1)
        n = int(2 * math.pi * q0 / 17)
        for p, o, d in ring(n, q0 + 4, 12 + k * 8, 0):
            w = math.degrees(math.atan2(o.y, o.x)) % 360
            if not low(w, 0):
                box("slab", p - d * 8 - o * 4.4, o * (q * .083 + 1), d * 15.6, UP * 1.8, .7, .25, tint=rnd.choice(PALE))
    # outer wall with arches behind
    q1 = q * .6 + rows * q * .082 + 1
    drum("stone", q1, q1, 0, 60, 8, 14, 6, lambda w, z: deg(w) < 84 or z > 60, WARM, bevel=1.2)
    for p, o, d in ring(34, q1 - 1, 60, 84 - 135 + 0, 84 - 135 + 0 + 192):
        w = math.degrees(math.atan2(o.y, o.x)) % 360
        if deg(w) > 86:
            box("stone", p - d * 5 - o * 4, o * 7, d * 9.4, UP * 10, 1.1, .4, tint=rnd.choice(PALE))
    for w, c in ((45, (.85, .65, .15)), (90, (.14, .28, .8)), (0, (.8, .1, .08)), (68, (.14, .28, .8)), (22, (.8, .1, .08))):
        p = polar(w, q1 - 2)
        banner(p.x, p.y, 58, 40, c, 28, 17, seed_=w)
    # outer sides in front, the cheeks of the gate
    for s in (-1, 1):
        for w in (225 + s * 16, ):
            p = polar(w, q * .62)
            pier("stone", p.x, p.y, 16, 34, 4, WARM, "stone")
            c = (.8, .1, .08) if s < 0 else (.14, .28, .8)
            with at(p.x, p.y, 37):
                rock("gilt", (0, 0, 5), (5.4, 5.4, 5.4), 1, 0, vary=0)
            for a, b in around(p.x - 8, p.y - 8, p.x + 8, p.y + 8)[:2]:
                dd, oo = face(a, b)
                pa, pb = V((*a, 0)) + dd * 3, V((*b, 0)) - dd * 3
                pennant((pa.x, pa.y), (pb.x, pb.y), 32, 18, c)


# ---- smaller houses ----------------------------------------------------------------------------------------------------

def toolmaker():
    """Options: a forge whose front is open, a mighty chimney, slate roof; hammer and tongs over the gable, a grindstone."""
    lay = stone_wall()
    x0, y0, x1, y1, H, R = 20, -34, 82, 44, 38, 34
    side, end = around(x0, y0, x1, y1)[:2]
    walls(lay, x0, y0, x1, y1, 0, H, {0: hole((30, 66, 0, 32)), 1: hole((20, 44, 14, 32))}, inside=14)
    timbers("beam", x0, y0, x1, y1, H, R, "y", 2.6, 8, 8)
    gables(lay, x0, y0, x1, y1, H, R, "y", 4)
    gable_roof("slate", x0, y0, x1, y1, H, R, "y", 11, 7, SLATES)
    opening(*side, 30, 66, 0, 29, "beam", None, 3, 4)
    window(*end, 20, 44, 14, 32, "beam", (1.0, .7, .3), (2, 1), 1.5)
    # fire inside the gate
    for i in range(26):
        rock("ember", (x0 + 1.5, y1 - 40 - r(0, 16), 8 + r(0, 7)), (2, 2.4, 2), .6, .5, tint=(1, r(.6, 1), .6))
    # the chimney
    with at(x1 - 6, y1 - 10):
        for i in range(13):
            s = 13 - min(i, 6) * .7
            for a, b in around(-s, -s, s, s):
                ashlar("stone", a, b, i * 8, i * 8 + 8, 8, 11, 5, None, GREY, bevel=1)
        core("dark", -7, -7, 7, 7, 0, 105)
        for a, b in around(-11, -11, 11, 11):
            ashlar("clay", a, b, 104, 110, 6, 10, 6, None, REDS, bevel=1)
    # the sign on the roof: a hammer as large as a man
    m = (x0 + x1) / 2
    top = H + R + 8
    B((m, y0 - 10, top - 14), (m, y0 - 10, top + 6), 2.4)
    with at(m, y0 - 13, top + 14, -45, 1.75):
        tube("board", ((-15, 0, -13), (14, 0, 14)), 2.4, 8, "cut")
        d = V((27, 0, 27)).normalized()
        s = V((-d.z, 0, d.x))
        c = V((12, 0, 12))
        box("iron", c - s * 13 - d * 5 - V((0, 5, 0)), s * 26, d * 10, V((0, 10, 0)), 1.6, .2, vary=0, tint=(1.1, 1.1, 1.15))
        for e in (-1, 1):
            bent("iron", (16, -3, -14), (3 * e, -3, 0), (-14 + e * 3, -3, 13 + e * 3), 1.9, 8, vary=0)
    # yard: anvil on a block, grindstone, tools on a rack, coal
    crazy("slab", lambda x, y: -46 < x + y * .1 < 22 and -36 < y < 44, -48, -38, 22, 46, 11, PALE)
    with at(-14, 22, 1):
        tube("bark", ((0, 0, 0), (0, 0, 11)), 8, 12, "cut")
        box("iron", (-4, -4, 11), (8, 0, 0), (0, 8, 0), (0, 0, 5), 1, .1, vary=0)
        box("iron", (-6, -10, 16), (12, 0, 0), (0, 20, 0), (0, 0, 6), 1.2, .1, vary=0, tint=(1.2, 1.2, 1.25))
        tube("iron", ((0, 9, 19.6), (0, 20, 20.6)), [3, .8], 8, vary=0)
    with at(-22, -20, 1):
        for y in (-7, 7):
            B((-9, y, 0), (0, y, 18), 1.6)
            B((9, y, 0), (0, y, 18), 1.6)
        AT.append(AT[-1] @ Matrix.Translation((0, 0, 17)) @ Matrix.Rotation(math.radians(90), 4, "X"))
        lathe("stone", [(.1, -3.4), (13, -3.4), (13.4, 0), (13, 3.4), (.1, 3.4)], 26, tint=(1.3, 1.28, 1.2), vary=0)
        AT.pop()
        tube("iron", ((0, -11, 17), (0, 11, 17)), 1.2, 7)
    heap("coal", 10, -30, 10, 9, 3, 34)
    basket("reed", "bark", -38, 36, 7, 10)
    B((14, -48, 0), (14, -48, 30), 2)
    B((60, -48, 0), (60, -48, 30), 2)
    B((10, -48, 28), (64, -48, 28), 1.8)
    for i, k in enumerate("hsphsa"):
        x = 18 + i * 7.6
        tube("board", ((x, -50, 7), (x, -50, 26)), .9, 6)
        if k == "h":
            box("iron", (x - 4, -52, 5), (8, 0, 0), (0, 4, 0), (0, 0, 4.4), .6, .1, vary=0)
        elif k == "s":
            box("iron", (x - 3, -51, 1), (6, 0, 0), (0, 1.6, 0), (0, 0, 9), .5, .1, vary=0)
        else:
            bent("iron", (x - 6, -50, 4), (x, -50, 10), (x + 6, -50, 4), 1.0, 7, vary=0)


TABLE = [92]                                             # how far beside it his paints stand


def easel():
    """Continue: a painter's easel as high as a house; its canvas is a frame of 150 by 94 that looks at us. Where the picture goes
    is noted in FRAME."""
    w, h, z = 150, 94, 34
    up = (UP * math.cos(math.radians(24)) + AWAY * math.sin(math.radians(24)))   # leans back
    o = -(up.cross(RIGHT)) if up.cross(RIGHT).dot(FRONT) < 0 else up.cross(RIGHT)
    c = UP * z
    P = lambda x, y, q=0: c + RIGHT * x + up * y + o * q
    # legs
    for s in (-1, 1):
        B(P(s * 58, -h * .5 + 4, -5), P(s * 34, h + 26, -5), 3.0)
    B(P(0, h * .8, -9), AWAY * 66 + UP * -1, 2.8)
    B(P(-52, h * .52, -6), P(52, h * .52, -6), 2.2)
    B(P(-44, h + 8, -5), P(44, h + 8, -5), 2.4)
    B(P(-70, -5, 1), P(70, -5, 1), 4.0)                     # the ledge
    for s in (-1, 1):
        tube("rope", (P(s * 40, h + 8, -3), P(s * 40, h + 1, 3)), 1.2, 6)
    # frame
    piece("canvas", [P(-w / 2, 0, 1), P(w / 2, 0, 1), P(w / 2, h, 1), P(-w / 2, h, 1)], [(0, 1, 2, 3)], vary=0)
    t = 7
    for a, u, v in ((P(-w / 2 - t, -t, 0), RIGHT * (w + 2 * t), up * t), (P(-w / 2 - t, h, 0), RIGHT * (w + 2 * t), up * t), (P(-w / 2 - t, 0, 0), up * h, RIGHT * t), (P(w / 2, 0, 0), up * h, RIGHT * t)):
        box("gilt", a, v, o * 6, u, 1.6, .15, vary=.05)
        box("beam", a + v * .28 + o * 5.4, v * .44, o * 2, u, .7, .1, vary=.05, tint=(.7, .5, .4))
    for x in (-w / 2 - 3.5, w / 2 + 3.5):
        for y in (-3.5, h + 3.5):
            rock("gilt", P(x, y, 7), (6, 6, 6), .8, .12, vary=0)
    # stool, paint pots, brushes
    q = RIGHT * TABLE[0] + FRONT * 8
    with at(q.x, q.y, 0, 20):
        for x, y in ((-6, -6), (6, -6), (6, 6), (-6, 6)):
            B((x, y, 0), (x * .7, y * .7, 15), 1.3)
        box("board", (-8, -8, 15), (16, 0, 0), (0, 16, 0), (0, 0, 2.4), .8, .2)
        for (x, y), k in zip(((-4, -4), (4, -3), (-3, 4), (4, 4)), ((.9, .1, .08), (.1, .3, .9), (1, .8, .1), (.15, .6, .2))):
            lathe("clay", [(2.6, 17.4), (3.4, 20), (3.2, 23)], 10, tint=(.9, .85, .8))
            with at(x, y):
                lathe("clay", [(2.4, 17.4), (3.2, 20), (3, 22.6)], 10)
                lathe("cloth", [(2.9, 22), (.1, 22.3)], 10, tint=k, vary=0)


def frame_corners(origin=V((0, 0, 0)), size=1.0):
    """The corners of the canvas in the world: lower left, lower right, upper right, upper left."""
    w, h, z = 150, 94, 34
    up = (UP * math.cos(math.radians(24)) + AWAY * math.sin(math.radians(24)))
    return [V(origin) + (UP * z + RIGHT * x + up * y) * size for x, y in ((-w / 2, 0), (w / 2, 0), (w / 2, h), (-w / 2, h))]


def lookout(high=112):
    """Replays: a timber tower, on top a roof of reed and a long spyglass."""
    s = 20
    for x, y in ((-s, -s), (s, -s), (s, s), (-s, s)):
        tube("bark", ((x, y, 0), (x * .74, y * .74, high)), 3, 9, "cut", tint=(1.1, 1, .9))
        rock("stone", (x, y, 1), (6, 6, 4), .7, .3, tint=(1.1, 1.1, 1.05))
    for k in range(4):
        z0, z1 = high * k / 4, high * (k + 1) / 4
        f = lambda z: 1 - .26 * z / high
        for (ax, ay), (bx, by) in zip(((-s, s), (-s, -s), (s, -s), (s, s)), ((-s, -s), (s, -s), (s, s), (-s, s))):
            tube("bark", ((ax * f(z1), ay * f(z1), z1), (bx * f(z1), by * f(z1), z1)), 1.9, 7, "cut")
            a, b = ((ax * f(z0), ay * f(z0), z0 + 2), (bx * f(z1), by * f(z1), z1 - 2)) if k % 2 else ((bx * f(z0), by * f(z0), z0 + 2), (ax * f(z1), ay * f(z1), z1 - 2))
            tube("bark", (a, b), 1.5, 7, "cut")
    planks("board", (-22, -22, high), (0, 44, 0), (44, 0, 0), 7, 2.2, OCHRES, .5, 1.2)
    for a, b in around(-21, -21, 21, 21):
        d, o = face(a, b)
        for i in range(5):
            tube("board", (V((*a, high)) + d * 10.5 * i, V((*a, high + 13)) + d * 10.5 * i), 1.1, 6)
        B(V((*a, high + 13)), V((*b, high + 13)), 1.4, "board")
    for x, y in ((-19, -19), (19, -19), (19, 19), (-19, 19)):
        B((x, y, high), (x, y, high + 34), 1.6)
    lathe("dark", [(30, high + 33), (15, high + 46), (1, high + 60)], 20, vary=0)
    straw("reed", cone(1.5, 32, high + 62, high + 32), lambda t: 6.28 * (2 + 30 * t), 6, 15, 1.7, .8, [(1, 1, 1), (.8, .7, .6), (1.1, 1.05, .9)], 1.6, .14)
    # ladder
    for e in (-1, 1):
        B((-32, e * 5, 0), (-16, e * 5, high + 6), 1.3)
    for i in range(15):
        t = (i + .6) / 15.6
        tube("board", ((-32 + 16 * t, -6, (high + 6) * t), (-32 + 16 * t, 6, (high + 6) * t)), .9, 6)
    # the spyglass looks to the left
    a, b = V((8, -8, high + 18)), V((-34, 6, high + 25))
    for t0, t1, q in ((0, .4, 2.6), (.36, .7, 3.4), (.66, 1, 4.4)):
        tube("bronze", (a.lerp(b, t0), a.lerp(b, t1)), q, 12, "dark", 0)
    B((-8, -3, high), (-8, -3, high + 19), 1.4)


def monument():
    """Achievements: four steps, a column, a golden settler who holds a cup up high; laurel round the shaft."""
    for i, s in enumerate((44, 36, 28, 21)):
        for a, b in around(-s, -s, s, s):
            ashlar("lime", a, b, i * 6.4, i * 6.4 + 6.2, 6.2, 19, 10, None, PALE, bevel=1.1, vary=.1)
        box("lime", (-s + 4, -s + 4, i * 6.4), (2 * s - 8, 0, 0), (0, 2 * s - 8, 0), (0, 0, 6), .3, .1, vary=.04)
    z = 25.6
    box("lime", (-15, -15, z), (30, 0, 0), (0, 30, 0), (0, 0, 24), 1.4, .2, vary=.03)
    for a, b in around(-15, -15, 15, 15)[:2]:
        d, o = face(a, b)
        box("gilt", V((*a, z + 6)) + d * 5 - o * .4, o * 1.6, d * 20, UP * 12, .6, .1, vary=0)
        for i in range(3):
            box("bronze", V((*a, z + 8 + i * 3.2)) + d * 7.5 + o * 1, o * .8, d * (15 - (i % 2) * 4), UP * 1.2, .2, .1, vary=0, tint=(.6, .5, .4))
    for q, h, z0 in ((18, 3, z + 24), (15, 4, z + 27)):
        box("lime", (-q, -q, z0), (2 * q, 0, 0), (0, 2 * q, 0), (0, 0, h), 1, .2, vary=.03)
    z += 31
    flutes = lambda w, i: -.9 * abs(math.sin(w * 8))
    lathe("lime", [(12.6, z), (12.8, z + 2.6), (11.4, z + 4)] + [(11.2 - 1.6 * t, z + 4 + 24 * t) for t in (0, .33, .66, 1)], 64, flutes, vary=0)
    lathe("lime", [(9.6, z + 28), (12, z + 31), (14.6, z + 34), (.1, z + 34)], 32, vary=0)
    box("lime", (-15, -15, z + 34), (30, 0, 0), (0, 30, 0), (0, 0, 5), 1, .2, vary=0)
    for k in range(36):                                                 # laurel in a spiral
        t = k / 35
        w = 200 + t * 400
        p = polar(w, 11.6 - 1.4 * t, z + 7 + 20 * t)
        leaves("gilt" if k % 5 == 0 else "foliage", [p + V((r(-1, 1), r(-1, 1), r(-1, 1))) for _ in range(5)], 4.2, GREENS, polar(w))
    return z + 39


def table_land():
    """Map editor: a round stone table with a little world on it: hills, a lake, tiny firs and a tiny castle."""
    q = 52
    drum("stone", q * .62, q * .56, 0, 17, 8, 13, 5, None, WARM, bevel=1)
    lathe("slab", [(q * .5, 16), (q + 3, 17), (q + 4, 20), (q + 3.4, 24), (q - 1, 24.4)], 60, vary=0)
    n = 44
    rng = lambda x, y: noise.noise((x * .055 + 3, y * .055, 1.7)) * 9 + noise.noise((x * .14, y * .14, 5)) * 3
    def high(x, y):
        d = math.hypot(x, y) / q
        h = rng(x, y) + 24 * math.exp(-((x - 14) ** 2 + (y - 16) ** 2) / 210) + 13 * math.exp(-((x + 2) ** 2 + (y - 32) ** 2) / 120) - 9 * math.exp(-((x + 14) ** 2 + (y + 14) ** 2) / 330)
        return 26 + max(-2.2, h) * (1 - d ** 8)
    vs, tone, fs = [], [], []
    for i in range(n + 1):
        for j in range(97):
            p = polar(j * 360 / 96, q * i / n)
            h = high(p.x, p.y)
            vs.append(V((p.x, p.y, h)))
    for i in range(n):
        for j in range(96):
            a = i * 97 + j
            m = (vs[a] + vs[a + 98]) / 2
            kind = 0 if m.z < 25 else 1 if m.z < 26.4 else 2 if m.z < 37 + 3 * noise.noise(m * .2) else 3 if m.z < 45 else 4
            fs.append((kind, (a, a + 97, a + 98, a + 1)))
    for kind, (mat, tint) in enumerate((("sand", (.8, .7, .6)), ("sand", (1.1, 1.05, 1)), ("moss_", (1, 1, 1)), ("stone", (1, .98, .95)), ("lime", (1.1, 1.1, 1.15)))):
        k = [f for t, f in fs if t == kind]
        if mat == "moss_":
            mat, tint = "leaf", (.9, .8, .7)
        if k:
            piece(mat, vs, k, tint=tint, vary=0, smooth=True)
    lathe("water", [(q - 1, 24.9), (.1, 24.9)], 48, vary=0)
    for x, y in ((-30, 12), (-25, 17), (-34, 18), (-22, 24), (-28, 25), (28, -20), (33, -14), (24, -28), (30, -27), (-38, 6), (36, -6), (18, -34)):
        with at(x, y, high(x, y) - .4, r(0, 90), r(.13, .17)):
            fir(78, 24, 6)
    with at(4, -14, high(4, -14) - 1, 0, .22):
        round_tower(0, 0, 16, 48, "tile", 26, REDS, False, rows=4)
        round_tower(44, 0, 16, 40, "tile", 26, REDS, False, rows=4)
        ashlar("stone", (0, 0), (44, 0), 0, 30, 8, 13, 4, None, WARM)
    for x, y in ((-6, -30), (2, -36), (-2, -26)):
        with at(x, y, high(x, y) - .4, 0, .3):
            box("lime", (-9, -7, 0), (18, 0, 0), (0, 14, 0), (0, 0, 11), .5, .1)
            for s in (-1, 1):
                box("tile", (-11, 0, 21), (22, 0, 0), (0, s * 10, -11), (0, 0, 2), .3, .1)
    # tools lying about: spare firs in a crate, a shovel, a map
    with at(-62, -34):
        crate("board", "beam", 0, 0, 20, 9, 0, 12)
        for i in range(5):
            with at(-6 + i * 3.4, r(-5, 5), 8, 0, .17):
                fir(78, 24, 6)


def map_stall():
    """More maps: a merchant's stall under a striped awning, full of rolled maps; one hangs unrolled."""
    planks("board", (-10, -30, 0), (0, 60, 0), (26, 0, 0), 4, 2, OCHRES, .5, 1)
    for a, b in around(-10, -30, 14, 30):
        d, o = face(a, b)
        L = (V((*b, 0)) - V((*a, 0))).length
        planks("bark", V((*a, 2)), UP * 17, d * L, max(3, int(L / 7)), 1.4, [(1.1, .75, .55), (1, .65, .5), (.9, .6, .46)], .5, .4)
    box("board", (-14, -33, 19), (31, 0, 0), (0, 66, 0), (0, 0, 2.6), .8, .2)
    for x, h in ((-12, 44), (30, 58)):
        for y in (-31, 31):
            B((x, y, 0), (x, y, h), 1.8)
    n = 10
    for i in range(n):                                              # awning
        y0, y1 = -36 + 72 * i / n, -36 + 72 * (i + 1) / n
        pts = []
        for k in range(7):
            t = k / 6
            z = 60 - 16 * t - 5 * math.sin(math.pi * t) * .6
            pts += [V((34 - 52 * t, y0, z)), V((34 - 52 * t, y1, z))]
        pts += [V((-19, y0, 36)), V((-19, y1, 36))]
        piece("cloth", pts, [(2 * k, 2 * k + 1, 2 * k + 3, 2 * k + 2) for k in range(7)], tint=(.12, .36, .62) if i % 2 else (.95, .92, .84), vary=0, smooth=False)
    for i in range(13):                                             # maps on the counter and in a barrel
        y = -26 + i * 4.3
        tube("canvas", ((-11 + r(-1, 1), y, 24 + (i % 3) * 1.6), (13, y + r(-3, 3), 24 + (i % 3) * 2.4)), 2.2, 9, "canvas", .02, vary=.12)
        rock("cloth", (0, y, 26.4 + (i % 3) * 1.6), (1.6, 2.0, 1.4), 1, 0, tint=rnd.choice([(.8, .1, .1), (.1, .3, .7), (.1, .5, .2)]), vary=0)
    with at(-26, -20):
        cask("bark", "iron", 0, 0, 9, 19, lid=False)
        for i in range(9):
            a = polar(i * 40, r(1, 5))
            tube("canvas", (a + UP * 6, a * 1.7 + UP * r(32, 42)), 1.9, 8, "canvas", .02, vary=.1)
    # an unrolled map on a stand, towards us
    c = V((-34, 26, 0))
    w, h = 21, 38
    up = (UP * .94 + AWAY * .34).normalized()
    f = up.cross(RIGHT)
    f = f if f.dot(FRONT) > 0 else -f
    P = lambda x, y, q=0: c + RIGHT * x + up * y + f * q
    for s in (-1, 1):
        B(P(s * w, -2, -1) * 1, P(s * w * .8, h + 22, -1), 1.6)
    piece("canvas", [P(-w, 14, 1), P(w, 14, 1), P(w, 14 + h, 1), P(-w, 14 + h, 1)], [(0, 1, 2, 3)], vary=0)
    for y in (14, 14 + h):
        tube("board", (P(-w - 4, y, 1.4), P(w + 4, y, 1.4)), 2, 8)
    blob = [polar(k * 24, 11 + 4 * noise.noise((k * .9, 0, 2))) for k in range(15)]
    piece("leaf", [P(q.x * 1.3, 33 + q.y, 1.6) for q in blob], [tuple(range(15))], vary=0, tint=(.8, .75, .6))
    tri = lambda x, y, s: piece("stone", [P(x - s, y, 2), P(x + s, y, 2), P(x, y + s * 1.6, 2.2)], [(0, 1, 2)], vary=0, tint=(.8, .75, .7))
    tri(-4, 34, 4); tri(3, 36, 5); tri(6, 30, 3.4)
    box("cloth", P(-14, 21, 1.8), RIGHT * 5, up * 1.6, f * .4, .1, 0, tint=(.8, .1, .05), vary=0)


def inn():
    """Join others: a tavern of timber and lime under thatch, a long table before it, lanterns on a rope."""
    x0, y0, x1, y1, H, R = 30, -52, 86, 44, 54, 40
    lay = stone_wall()
    walls(lay, x0, y0, x1, y1, 0, 24, {0: hole((36, 58, 0, 26)), 1: hole((18, 38, 8, 22))})
    walls(lime_wall, x0 - 4, y0 - 4, x1, y1, 24, H)
    gables(lime_wall, x0 - 4, y0 - 4, x1, y1, H, R, "y", 6)
    timbers("beam", x0 - 4, y0 - 4, x1, y1, H, R, "y", 2.6, 9, 7, lift=0)
    side, end = around(x0 - 4, y0 - 4, x1, y1)[:2]
    for a, b in (side, end):
        d, o = face(a, b)
        L = (V((*b, 0)) - V((*a, 0))).length
        for z in (24, H):
            B(V((*a, z)) + o, V((*b, z)) + o, 2.4)
        n = round(L / 17)
        for i in range(1, n):
            B(V((*a, 24)) + d * L * i / n + o * .8, V((*a, H)) + d * L * i / n + o * .8, 1.7)
        for i in (0, n - 1):
            B(V((*a, 26)) + d * L * i / n + o * .7, V((*a, H - 2)) + d * L * (i + 1) / n + o * .7, 1.5)
    for q in (20, 54, 71):
        window(*side, q, q + 11, 33, 47, "beam", (1, .74, .34), (1, 1), 1.3)
    for q in (18, 36):
        window(*end, q, q + 11, 33, 47, "beam", (1, .74, .34), (1, 1), 1.3)
    window(*end, 24, 36, H + 8, H + 20, "beam", (1, .74, .34), (1, 1), 1.3)
    low = around(x0, y0, x1, y1)
    opening(*low[0], 36, 58, 0, 20, "beam", "bark", 2.6, 4, [(.7, .9, .6), (.6, .8, .5)])
    window(*low[1], 18, 38, 8, 20, "beam", (1, .74, .34), (2, 0), 1.3)
    tones = [(1, 1, 1), (.84, .74, .6), (1.08, 1.04, .9), (.92, .86, .8)]
    for a, u, w in pitch(x0 - 4, y0 - 4, x1, y1, H + 3, R, "y", 10, 9):
        sheet("dark", a, u, w)
        straw("reed", slope(a + normal(u, w) * 1.6, u, w, 1.4), u.length, 7, 17, 1.8, .72, tones, 2.4, .12, vary=.2)
    m = (x0 - 4 + x1) / 2
    for i in range(34):
        y = y0 - 12 + i * (y1 - y0 + 20) / 33
        tube("reed", [(m + j * 3.4, y, H + R + 10 - abs(j) ** 1.3 * 1.9) for j in range(-4, 5)], [1.2, 2, 2.2, 2.2, 2.2, 2.2, 2.2, 2, 1.2], 6, None, .1, tint=rnd.choice(tones))
    with at(72, 30, 0):
        for i in range(12):
            for a, b in around(-8, -8, 8, 8):
                ashlar("stone", a, b, 40 + i * 6, 46 + i * 6, 6, 9, 4, None, WARM)
        core("dark", -4, -4, 4, 4, 40, 113)
    # a big tankard as the sign
    B((x0 - 6, -18, 46), (x0 - 26, -18, 46), 1.8)
    tube("rope", ((x0 - 21, -18, 46), (x0 - 21, -18, 38)), .8, 6)
    with at(x0 - 21, -18, 20):
        staves("board", [(6.6, 0), (6.2, 9), (6.6, 18)], 10, OCHRES)
        for z in (4, 13):
            tube("iron", [polar(w * 24, 7.2, z) for w in range(16)], .9, 6, wobble=0)
        for k in range(12):
            rock("cloth", polar(k * 30, 4 + (k % 2) * 2, 19 + r(0, 2)), (3, 3, 2.6), 1, .1, vary=0)
        bent("iron", (0, -6.6, 4), (0, -14, 9), (0, -6.6, 14), 1.3, 8)
    # table and benches along y
    box("board", (-28, -44, 14), (19, 0, 0), (0, 84, 0), (0, 0, 3), .8, .3)
    for y in (-36, -2, 32):
        B((-25, y, 0), (-12, y, 14), 1.6)
        B((-12, y, 0), (-25, y, 14), 1.6)
    for x in (-42, -4):
        box("board", (x, -44, 8), (9, 0, 0), (0, 84, 0), (0, 0, 2.2), .7, .3, tint=(.9, .8, .7))
        for y in (-38, 34):
            B((x + 4.5, y, 0), (x + 4.5, y, 8), 1.8)
    for i, y in enumerate((-34, -20, -5, 9, 24, 34)):
        with at(-23 + (i % 2) * 8, y, 17):
            lathe("clay" if i % 3 else "bronze", [(2, 0), (2.4, 3), (2, 6.4), (.1, 6)], 10)
    with at(-19, 2, 17):
        lathe("clay", [(5, 0), (8, 3), (.1, 2.6)], 14)
        rock("bark", (0, 0, 5), (5.4, 4.2, 3.4), 1, .15, tint=(1.3, .9, .6))
    lying_cask("bark", "iron", 12, -40, 11, 26, 4, 0)
    # lanterns
    P = [V((-46, 48, 46)), V((-34, -52, 46))]
    for p in P:
        B((p.x, p.y, 0), p, 1.7)
    for a, b in ((P[0], V((x0 - 4, 36, 52))), (P[1], V((x0 - 4, -46, 52))), (P[0], P[1])):
        pts = [a.lerp(b, i / 12) - UP * 9 * math.sin(math.pi * i / 12) for i in range(13)]
        tube("rope", pts, .6, 5)
        for i in ((3, 6, 9) if (a - b).length > 80 else (4, 8)):
            with at(*(pts[i] - UP * 5.4)):
                lathe("lamp", [(.1, -3.6), (2.6, -2.4), (3.2, 0), (2.6, 2.4), (.1, 3.6)], 12, tint=rnd.choice([(1, .9, .7), (1, .6, .4), (1, 1, .8)]), vary=0)


def standards():
    """My games: five standards of five colours in a row on a low step, each with its number (put on by hand)."""
    box("slab", (-13, -64, 0), (26, 0, 0), (0, 128, 0), (0, 0, 5), 1.4, .3)
    cols = [(.82, .58, .1), (.72, .1, .08), (.1, .24, .66), (.38, .14, .5), (.06, .42, .36)]
    for i, c in enumerate(cols):
        y = 50 - i * 25
        pole = 58 + (2 - abs(i - 2)) * 7
        B((0, y, 4), (0, y, pole), 1.7)
        tube("beam", ((-1, y - 11, pole - 4), (-1, y + 11, pole - 4)), 1.3, 7, "gilt")
        rock("gilt", (0, y, pole + 3), (2.8, 2.8, 3.6), 1, 0, vary=0)
        n = 8
        pts = []
        for j in range(9):
            t = j / 8
            for k in range(n + 1):
                u = k / n
                cut = 7 * abs(2 * u - 1) * t
                pts.append(V((-2.6 - math.sin(u * 8 + i) * .9 * (.3 + t) - t * 1.5, y + 9.4 - 18.8 * u, pole - 4 - t * 36 + cut)))
        piece("cloth", pts, [(j * (n + 1) + k, j * (n + 1) + k + 1, (j + 1) * (n + 1) + k + 1, (j + 1) * (n + 1) + k) for j in range(8) for k in range(n)], tint=c, vary=0, smooth=True)


STANDARD_SPOTS = [(50 - i * 25, 58 + (2 - abs(i - 2)) * 7) for i in range(5)]


def tablet():
    """Thanks: a heart of white stone with the names, roses round it, candles."""
    box("slab", (-15, -32, 0), (30, 0, 0), (0, 64, 0), (0, 0, 4), 1, .3)
    n, q = 40, 1.72
    heart = [(16 * math.sin(t) ** 3 * q, (13 * math.cos(t) - 5 * math.cos(2 * t) - 2 * math.cos(3 * t) - math.cos(4 * t)) * q) for t in (2 * math.pi * i / n for i in range(n))]
    fr, bk = [V((-4, -y, 32 + z)) for y, z in heart], [V((5, -y, 32 + z)) for y, z in heart]
    piece("lime", fr + bk, [tuple(range(n)), tuple(range(2 * n - 1, n - 1, -1))] + [(i, i + n, (i + 1) % n + n, (i + 1) % n) for i in range(n)], vary=0)
    for z, wide in ((40, 17), (35, 19), (30, 15), (25, 13), (20, 9), (15, 5)):
        box("stone", (-4.6, -wide, z), (.8, 0, 0), (0, 2 * wide, 0), (0, 0, 1.4), .1, .05, tint=(.62, .5, .42), vary=0)
    pts = []
    for y, z in heart:
        for _ in range(9 if z < 12 else 5):
            pts.append(V((1, -y * 1.06, 32 + z * 1.06)) + V((r(-4, 4), r(-2.4, 2.4), r(-2.4, 2.4))))
    for _ in range(90):
        pts.append(V((r(-8, 8), r(-28, 28), 5 + r(0, 5))))
    ivy(pts, 4.2, GREENS, [(.95, .2, .3), (1, .55, .6), (1, .9, .85)], .5)
    for y in (-24, -18, 19, 25):
        lathe_at = (-10, y, 4)
        with at(*lathe_at):
            lathe("canvas", [(2, 0), (2, 7), (.1, 7)], 9)
            rock("lamp", (0, 0, 9.4), (1, 1, 2), 1, 0)


def gate():
    """Quit: two towers, a bridge of timber between them, both wings open; the road leads out."""
    for s in (-1, 1):
        round_tower(0, s * 40, 21, 68, "tile", 34, REDS)
    lay = stone_wall()
    ashlar("stone", (-8, 22), (-8, -22), 46, 66, 7, 12, 14, None, WARM, bevel=1.1)
    ashlar("stone", (8, -22), (8, 22), 46, 66, 7, 12, 14, None, WARM, bevel=1.1)
    for y0, y1 in ((22, 0), (0, -22)):
        pass
    for i in range(9):
        w = math.radians(180 * i / 8)
        rock("stone", (-9.5, 21 * math.cos(w), 26 + 20 * math.sin(w)), (5, 4.6, 4.6), .7, .2, tint=rnd.choice(PALE))
    planks("board", (-12, -24, 66), (0, 48, 0), (24, 0, 0), 4, 2, OCHRES, .5, 1)
    gable_roof("ochre", -12, -20, 12, 20, 80, 12, "y", 6, 3, OCHRES, 5, 2, 0)
    for x in (-12, 12):
        for y in (-18, 0, 18):
            B((x, y, 66), (x, y, 82), 1.7)
    for s in (-1, 1):                                    # wings stand open towards us
        for k in range(5):
            box("bark", (-11 - k * 4.0, s * 21, 1), (-3.7, 0, 0), (0, s * 2.4, 0), (0, 0, 32 - k * .6), .5, .2, tint=(1.05, .7, .5))
        for z in (8, 24):
            B((-10, s * 20.4, z), (-31, s * 20.4, z), .9, "iron")
    crazy("slab", lambda x, y: -46 < x < 14 and abs(y) < 20, -46, -20, 14, 20, 10, PALE)
    pennant((-20.5, 46), (-20.5, 32), 58, 28, (.78, .1, .08))
    pennant((-20.5, -32), (-20.5, -46), 58, 28, (.78, .1, .08))
    for s in (-1, 1):
        a, b = (0, s * 60), (0, s * 150)
        if s > 0:
            a, b = b, a
        ashlar("stone", a, b, 0, 34, 7.6, 13, 8, None, WARM, bevel=1.2)
        d, o = face(a, b)
        for i in range(8):
            if i % 2 == 0:
                box("stone", V((*a, 34)) + d * 90 * i / 8 - o * 8, o * 9, d * 11, UP * 8, 1.2, .4, tint=rnd.choice(WARM))


def automaton():
    """Computer players: a wooden settler with cog wheels in his chest and a key in his back."""
    H = 1.5
    tone = [(1, 1, 1), (.9, .85, .8), (1.1, 1.0, .9)]
    for s in (-1, 1):
        tube("board", ((0, s * 6, 0), (0, s * 6, 20)), [3.4, 4], 9, tint=(.95, .85, .75))
        box("bark", (-9, s * 6 - 4, 0), (14, 0, 0), (0, 8, 0), (0, 0, 4), 1.2, .1)
        rock("iron", (0, s * 6, 11), (3.6, 3.6, 3), 1, 0, vary=0)
    staves("board", [(9, 20), (12.4, 27), (12.6, 38), (9, 46)], 13, tone)
    for z, q in ((25, 12.4), (41, 12.2)):
        tube("iron", [polar(w * 20, q, z) for w in range(19)], 1.0, 6, wobble=0)
    core_ = V((-12.2, 0, 33))
    poly("dark", [core_ + V((0, 6.4 * math.cos(a), 6.4 * math.sin(a))) for a in (i * math.pi / 8 for i in range(16))][::-1])
    for y, z, q, n in ((-2.4, 34.5, 4.0, 8), (3, 31, 3.0, 7)):
        wheel("bronze", "iron", (-13.2, y, z), (1, 0, 0), q, 1, 4, 1.6)
        for k in range(n):
            a = 2 * math.pi * k / n
            box("bronze", (-14, y + math.cos(a) * q - .6, z + math.sin(a) * q - .6), (1.6, 0, 0), (0, 1.2, 0), (0, 0, 1.2), .1, 0, vary=0)
    for s in (-1, 1):
        e = V((-6, s * 19, 34 if s < 0 else 52))
        tube("board", ((0, s * 12, 42), e), 2.8, 8)
        rock("iron", (0, s * 12, 42), (4, 4, 4), 1, 0, vary=0)
        tube("board", (e, e + (V((-13, -s * 1, -2)) if s < 0 else V((-4, 2, 15)))), 2.4, 8)
        rock("iron", e, (3.2, 3.2, 3.2), 1, 0, vary=0)
        rock("cut", e + (V((-14, -s, -2)) if s < 0 else V((-4, 2, 17))), (3.4, 3.4, 3.4), 1, .1, vary=0)
    rock("cut", (-1, 0, 55), (9, 9, 9.4), .92, .04, vary=0)
    for s in (-1, 1):
        rock("gilt", (-9, s * 3.6, 57), (1.6, 2, 2), 1, 0, vary=0)
        rock("dark", (-10.4, s * 3.6, 57), (.8, .9, .9), 1, 0, vary=0)
    rock("cut", (-10, 0, 54), (2, 1.6, 1.8), 1, 0, vary=0, tint=(.9, .75, .6))
    box("dark", (-9.4, -3.4, 49.6), (1, 0, 0), (0, 6.8, 0), (0, 0, 1.4), .1, 0, vary=0)
    lathe("iron", [(10.2, 58.6), (9.6, 62), (6, 66.4), (.1, 68)], 22, vary=0)
    tube("iron", ((0, 0, 68), (0, 0, 73)), 1, 6)
    rock("gilt", (0, 0, 74), (2, 2, 2), 1, 0, vary=0)
    tube("iron", ((12, 0, 36), (21, 0, 36)), 1.2, 7)
    for s in (-1, 1):
        tube("iron", [V((21, s * (4 + 4 * math.cos(a)), 36 + 4 * math.sin(a))) for a in (i * math.pi / 6 for i in range(13))], 1.0, 6, wobble=0)


def flagpole(color=(.82, .08, .06), seed_=0.0):
    """The flag before a house, as roads have them."""
    tube("beam", ((0, 0, 0), (0, 0, 34)), [1.5, 1.1], 7, wobble=.02, tint=(1.1, 1, .9))
    rock("gilt", (0, 0, 35.4), (1.9, 1.9, 2.2), 1, 0, vary=0)
    n, m = 12, 6
    pts = []
    for j in range(m + 1):
        for i in range(n + 1):
            t, u = i / n, j / m
            pts.append(V((0, 0, 32.6 - u * 14 - t * t * 5 + math.sin(t * 6 + seed_) * 1.0 * t)) + RIGHT * (1 + t * 20) + AWAY * math.sin(t * 7 + seed_ + u) * 2.0 * t)
    piece("cloth", pts, [(j * (n + 1) + i, j * (n + 1) + i + 1, (j + 1) * (n + 1) + i + 1, (j + 1) * (n + 1) + i) for j in range(m) for i in range(n)], tint=color, vary=0, smooth=True)
    for k in range(5):
        rock("stone", polar(k * 72, 3.4, .4), (2.2, 2, 1.6), .75, .3, tint=(1.1, 1.1, 1.05))


def signpost():
    """More: a post with many arms that point everywhere."""
    for i in range(7):
        rock("stone", polar(i * 51, 7, 1), (5, 4.6, 3.6), .72, .3, tint=(1.1, 1.1, 1.05))
    B((0, 0, 0), (0, 0, 92), 2.8, tint=(.9, .8, .7))
    rock("gilt", (0, 0, 95), (3.4, 3.4, 3.8), 1, 0, vary=0)
    for i, (w, L, c) in enumerate(((-45, 40, (1, 1, 1)), (150, 36, (1.0, .95, .85)), (-20, 32, (.95, .95, .95)), (118, 40, (1, .97, .9)), (-70, 34, (1, 1, 1)))):
        z, d = 82 - i * 13, polar(w)
        s = UP.cross(d)
        p = d * -7 + UP * z + s * -3.4
        pts = [p, p + d * L, p + d * (L + 7) + UP * 4.6, p + d * L + UP * 9.2, p + UP * 9.2]
        o = s * -2
        k = len(pts)
        piece("lime", pts + [q + o for q in pts], [tuple(range(k)), tuple(range(2 * k - 1, k - 1, -1))] + [(j, j + k, (j + 1) % k + k, (j + 1) % k) for j in range(k)], [UP, s, d], p, tint=c, vary=0)
        for j in range(3):
            box("bark", p + o * 1.15 + d * (8 + j * 9) + UP * 3.4, d * (6 if j < 2 else 4), o * .3, UP * 2.2, .1, 0, tint=(.6, .5, .45), vary=0)


def pole():
    """A mast that carries three small boards, which the program draws."""
    for i in range(7):
        rock("stone", polar(i * 51, 6, 1), (4.4, 4, 3.2), .72, .3, tint=(1.1, 1.1, 1.05))
    B((0, 0, 0), (0, 0, 158), 2.6, tint=(.8, .66, .54))
    rock("gilt", (0, 0, 161), (3.4, 3.4, 3.8), 1, 0, vary=0)


def fence(n=5, long=16):
    for i in range(n + 1):
        tube("bark", ((i * long, 0, 0), (i * long, r(-.6, .6), 13)), 1.5, 7, "cut")
    for z in (5, 10):
        for i in range(n):
            tube("board", ((i * long - 2, -1.4, z + r(-.8, .8)), (i * long + long + 2, -1.4, z + r(-.8, .8))), 1.1, 6)


def corn(w=60, d=44):
    """A field of ripe grain."""
    for i in range(int(w * d / 9)):
        x, y = r(0, w), r(0, d)
        blade("reed", (x, y, 0), (r(-2, 3), r(-3, 2), r(13, 17)), r(1.4, 2.2), (-.6, -.6, .5), .6, tint=rnd.choice([(1, 1, 1), (.9, .85, .8), (1.1, 1.05, .9)]))


def well():
    drum("stone", 12, 12, 0, 13, 6.4, 9, 4, None, WARM)
    lathe("water", [(9, 8), (.1, 8)], 20, vary=0)
    for s in (-1, 1):
        B((0, s * 13, 0), (0, s * 13, 32), 1.7)
    tube("bark", ((0, -14, 27), (0, 14, 27)), 2.2, 8)
    tube("rope", ((0, 0, 27), (0, 0, 15)), .7, 5)
    for s in (-1, 1):
        planks("ochre", (0, -19, 42), (0, 38, 0), (s * 15, 0, -11), 3, 1.5, OCHRES, .4, .8)


def letters(text, high=60, mat="gilt", deep=9, font=None, gap=1.02):
    """Letters of wood with gilded faces, one object each, that stand on the ground and look at us; returns their width."""
    x = 0
    for ch in text:
        if ch == " ":
            x += high * .30
            continue
        cu = bpy.data.curves.new("letter", "FONT")
        cu.body, cu.size, cu.extrude, cu.bevel_depth, cu.bevel_resolution = ch, high * 1.4, deep / 2, 1.5, 2
        cu.font = font
        o = bpy.data.objects.new("letter", cu)
        bpy.context.scene.collection.objects.link(o)
        bpy.context.view_layer.update()
        wide = max(v[0] for v in o.bound_box)
        m = Matrix((RIGHT, UP, FRONT)).transposed().to_4x4()
        m.translation = RIGHT * x + AWAY * r(-1.5, 1.5)
        o.matrix_world = m @ Matrix.Rotation(math.radians(r(-1.4, 1.4)), 4, "Z")
        cu.materials.append(kit.MATERIAL[mat])
        x += wide * gap + high * .055
    return x
