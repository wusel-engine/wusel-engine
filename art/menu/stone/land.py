# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""A valley with a village, for the gate and the sky of the look "stone" while no match runs behind the pages.

    blender -b --python land.py -- OUT.png [samples] [scale %]

One unit is one metre; Y goes away from us. The village stands where the way through the gate shows it."""
import math
import sys
sys.path.insert(0, __file__.rsplit("/", 1)[0])
import mason
from mason import *

P = sys.argv[sys.argv.index("--") + 1:]
OUT, SAMPLES, SCALE = P[0], int(P[1]) if len(P) > 1 else 24, int(P[2]) if len(P) > 2 else 100
W, H = 1920, 1080
EYE = Vector((0, 0, 18))
HAZE = linear((196, 212, 226))
SUN = Vector((.70, .34, -.62))


# ---- the land --------------------------------------------------------------------------------------------------------

def smooth(a, b, v):
    t = np.clip((v - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def river(y):
    """Where the middle of the river is."""
    return 6 + 26 * np.sin(y / 52 - 1.0) + 9 * np.sin(y / 23 + 2) - 30 * smooth(200, 420, y) - 10 * smooth(90, 30, y)


def way(y):
    """Where the path is: past the village, and to the bridge."""
    return -.262 * y + 5 * np.sin(y / 13 + .4) * smooth(170, 120, y) + 30 * smooth(185, 270, y)


VILLAGE = (-48, 172)


def height(x, y):
    x, y = np.asarray(x, float), np.asarray(y, float)
    p = np.stack([x, y, x * 0], -1).reshape(-1, 3)
    n = lambda k, seed, o=3: fbm(p * k, seed, o).reshape(x.shape) - .5
    d = np.abs(x - river(y))
    wide = 5.5 + 3 * n(.03, 5)
    banks = smooth(wide, wide + 9, d)
    roll = 9 * n(.013, 1) + 2.4 * n(.05, 2)
    sides = 24 * (np.clip(d - 55, 0, 400) / 100) ** 1.35 * (1 + .9 * n(.011, 7))
    # beyond the village the valley is open: mountains stand in the gate
    a = x / np.maximum(y, 1)
    view = smooth(.60, .46, -a) * smooth(.02, .12, -a) * smooth(150, 230, y)
    sides *= 1 - .86 * view
    far = smooth(300, 900, y) * (26 + 60 * n(.006, 9)) * (1 - .7 * view)
    h = 1.6 + roll + sides + far
    # level ground for the houses
    v = np.hypot(x - VILLAGE[0], (y - VILLAGE[1]) * .8)
    h = h + (4.5 + .1 * roll - h) * smooth(48, 24, v)
    return -2.2 + (np.maximum(h, .7) + 2.2) * banks


def ground_mat():
    n = Net("land")
    n.flat = linear((92, 118, 46))
    g = n("NewGeometry", "Position")
    big, mid, fine = n.noise(g, .018, 4, .6), n.noise(g, .16, 5, .65), n.noise(g, 1.9, 5, .75)
    c = n.ramp(big, [(.30, linear((70, 104, 34))), (.5, linear((104, 134, 46))), (.68, linear((150, 160, 66)))])
    c = n.mix(.65, c, n.ramp(mid, [(.3, (.66, .72, .6)), (.7, (1.3, 1.24, 1.2))]), "MULTIPLY")
    c = n.mix(.55, c, n.ramp(fine, [(.3, (.5, .55, .5)), (.7, (1.45, 1.4, 1.3))]), "MULTIPLY")
    t = n.tint()
    s = n("SeparateColor", 0, None, Color=t), 
    s = s[0].node.outputs
    rough = n.math("ADD", n.math("MULTIPLY", n.math("SUBTRACT", mid, .5), .9), 0)
    earth = n.mix(fine, linear((120, 84, 48)), linear((196, 156, 104)))
    sand = n.mix(fine, linear((150, 128, 88)), linear((214, 194, 146)))
    corn = n.mix(fine, linear((176, 128, 34)), linear((240, 200, 92)))
    c = n.mix(n.range(n.math("ADD", s[2], rough), .3, .7), c, corn)
    c = n.mix(n.range(n.math("ADD", s[1], rough), .35, .75), c, sand)
    c = n.mix(n.range(n.math("ADD", s[0], rough), .35, .75), c, earth)
    n.done(c, .9, 0, n.math("ADD", fine, n.math("MULTIPLY", mid, 2.0)), .6, .12)


def land():
    ground_mat()
    # rows further and further apart
    ys = np.concatenate([np.linspace(8, 90, 150), np.linspace(90, 260, 260)[1:], 260 + 900 * np.linspace(0, 1, 170)[1:] ** 1.6])
    xs = np.linspace(-1, 1, 640)
    y, s = np.meshgrid(ys, xs, indexing="ij")
    x = s * (y * .62 + 24)
    z = height(x, y)
    v = np.stack([x, y, z], -1).reshape(-1, 3)
    d = np.abs(x - river(y))
    lane = smooth(3.4, 1.6, np.abs(x - way(y))) * smooth(260, 200, y)
    yard = smooth(20, 6, np.hypot(x - VILLAGE[0], (y - VILLAGE[1]) * .8))
    earth = np.maximum(lane, .75 * yard)
    sand = smooth(13, 7, d)
    corn = field(x, y)
    a, b = xs.size, ys.size
    k = (np.arange(b - 1)[:, None] * a + np.arange(a - 1)).ravel()
    o = mesh("land", v, np.stack([k, k + 1, k + a + 1, k + a], 1), "land", True)
    t = np.ones((len(v), 4), np.float32)
    t[:, 0], t[:, 1], t[:, 2] = earth.ravel(), sand.ravel(), corn.ravel()
    o.data.attributes["tint"].data.foreach_set("color", t.ravel())
    # the water
    n = Net("water")
    n.flat = linear((60, 120, 150))
    g = n("NewGeometry", "Position")
    w = n.noise(g, (.5, .16, 1), 4, .6, .5)
    c = n.mix(n.noise(g, .06, 3), linear((22, 84, 112)), linear((64, 144, 160)))
    n.done(c, .12, 0, w, .22, .9)
    mesh("water", [(-900, 0, 0), (900, 0, 0), (900, 1500, 0), (-900, 1500, 0)], [(0, 1, 2, 3)], "water", False)


FIELDS = [(-98, 200, 28, 22, .18), (-14, 214, 26, 18, -.2), (62, 150, 26, 18, .3), (92, 205, 30, 22, .1)]


def field(x, y):
    out = np.zeros_like(x)
    for cx, cy, w, h, a in FIELDS:
        u, v = (x - cx) * math.cos(a) + (y - cy) * math.sin(a), -(x - cx) * math.sin(a) + (y - cy) * math.cos(a)
        out = np.maximum(out, smooth(w / 2 + 1, w / 2 - 1, np.abs(u)) * smooth(h / 2 + 1, h / 2 - 1, np.abs(v)))
    return out


def peaks():
    """Mountains far away, with snow, one range behind the other."""
    for i, (dist, high, seed, c) in enumerate(((1500, 200, 3, (92, 116, 100)), (2300, 420, 8, (112, 128, 142)), (3400, 760, 4, (134, 150, 172)))):
        n = Net(f"peak.{i}")
        n.flat = linear(c)
        g = n("NewGeometry", "Position")
        f = n.noise(g, .012 / (i + 1), 6, .7)
        col = n.mix(1.0, linear(c), n.ramp(f, [(.3, (.55, .6, .7)), (.7, (1.45, 1.4, 1.3))]), "MULTIPLY")
        if i:
            z = n("SeparateXYZ", 2, None, Vector=g)
            col = n.mix(n.range(n.math("ADD", z, n.math("MULTIPLY", n.math("SUBTRACT", f, .5), high * .9)), high * .50, high * .66), col, (.92, .94, 1.0))
        n.done(col, .9, 0, f, .8, .1)
        xs, ys = np.linspace(-dist * .75, dist * .75, 900), np.linspace(-dist * .16, dist * .16, 160)
        x, y = np.meshgrid(xs, ys)
        p = np.stack([x, y, x * 0], -1).reshape(-1, 3) / dist
        ridge = sum((1 - np.abs(noise(p * 5.5 * 2 ** o, seed + o) * 2 - 1)) ** 1.6 * .5 ** o for o in range(6)).reshape(x.shape) / 1.97
        z = high * ridge * (1 - (np.abs(y) / (dist * .16)) ** 1.6) - 20
        a, b = 900, 160
        k = (np.arange(b - 1)[:, None] * a + np.arange(a - 1)).ravel()
        mesh("peak", np.stack([x, y + dist, z], -1).reshape(-1, 3), np.stack([k, k + 1, k + a + 1, k + a], 1), f"peak.{i}", True)


# ---- what grows ------------------------------------------------------------------------------------------------------

def leaf_mat(name, dark, light):
    n = Net(name)
    n.flat = linear(dark)
    own = n("ObjectInfo", "Random")
    c = n.mix(n("NewGeometry", "Random Per Island"), linear(dark), linear(light))
    c = n.mix(1.0, c, n.ramp(own, [(0, (.72, .86, .7)), (.6, (1.08, 1.02, .9)), (1, (1.42, 1.16, .8))]), "MULTIPLY")
    c = n.mix(1.0, c, n.tint(), "MULTIPLY")
    n.done(c, .75, 0, shine=.15)


def sprays(centres, count, size, mat, flat=.8):
    """A crown: small leaves on the outside of balls (x, y, z, r), light above and dark inside and below."""
    share = np.array([c[3] ** 2 for c in centres])
    which = np.searchsorted(np.cumsum(share) / share.sum(), np.array([rnd.random() for _ in range(count)]))
    g = np.random.default_rng(rnd.randrange(9999))
    d = g.normal(size=(count, 3))
    d /= np.linalg.norm(d, axis=1)[:, None]
    c = np.array(centres)[np.minimum(which, len(centres) - 1)]
    r = c[:, 3:] * (.72 + .34 * g.random((count, 1)))
    at = c[:, :3] + d * r * (1, 1, flat)
    nrm = d + g.normal(size=(count, 3)) * .45
    nrm /= np.linalg.norm(nrm, axis=1)[:, None]
    u = np.cross(nrm, g.normal(size=(count, 3)))
    u /= np.linalg.norm(u, axis=1)[:, None]
    w = np.cross(nrm, u)
    s = size * (.6 + .8 * g.random((count, 1)))
    v = np.stack([at - u * s, at - w * s * .55, at + u * s, at + w * s * .55], 1).reshape(-1, 3)
    lo, hi = at[:, 2].min(), at[:, 2].max()
    deep = (r[:, 0] / c[:, 3] - .72) / .34
    t = (.45 + .4 * deep + .35 * (at[:, 2] - lo) / (hi - lo))[:, None].repeat(4, 1).reshape(-1)
    o = mesh("crown", v, np.arange(count * 4).reshape(-1, 4), mat, True)
    a = np.ones((len(v), 4), np.float32)
    a[:, :3] = t[:, None]
    o.data.attributes["tint"].data.foreach_set("color", a.ravel())
    return o


def joined(parts):
    bpy.ops.object.select_all(action="DESELECT")
    for p in parts:
        p.select_set(True)
    bpy.context.view_layer.objects.active = parts[0]
    bpy.ops.object.join()
    parts[0].hide_render = True
    return parts[0]


def broad(high, mat):
    """An oak, a lime or an apple tree."""
    trunk = [tube([(0, 0, -.5), (.15, .1, high * .3), (-.1, 0, high * .6)], [high * .045, high * .032, high * .02], "bark", 7, 4)]
    r = high * .24
    balls = [(0, 0, high * .72, r * 1.15)]
    for i in range(7):
        a = i * 2.4 + rnd.random()
        balls.append((r * 1.05 * math.cos(a), r * 1.05 * math.sin(a), high * (.46 + .05 * (i % 4) + .06 * rnd.random()), r * rnd.uniform(.62, .95)))
    return joined([sprays(balls, 5200, high * .021, mat)] + trunk)


def fir(high):
    trunk = [tube([(0, 0, -.5), (0, 0, high * .5), (0, 0, high * .97)], [high * .025, high * .018, .03], "bark", 6, 3)]
    v, f, t = [], [], []
    for k in range(34):
        q = k / 33
        z, r = high * (.10 + .87 * q), high * .21 * (1 - q) ** .9 + .10
        n = max(7, int(44 * (1 - q)))
        for i in range(n):
            a = (i + rnd.random() * .7) * 2 * math.pi / n
            l, w = r * rnd.uniform(.62, 1.15), high * .008 + r * .055
            c, s = math.cos(a), math.sin(a)
            b = len(v)
            drop = high * rnd.uniform(.03, .07) * (1 - .5 * q)
            v += [(0, 0, z + drop * .5), (c * l * .6 - s * w, s * l * .6 + c * w, z - drop * .35), (c * l, s * l, z - drop), (c * l * .6 + s * w, s * l * .6 - c * w, z - drop * .35)]
            g = rnd.uniform(.7, 1.2)
            t += [.42 * g, .9 * g, 1.25 * g, .9 * g]
            f.append((b, b + 1, b + 2, b + 3))
    o = mesh("needles", v, f, "fir", False)
    a = np.ones((len(v), 4), np.float32)
    a[:, :3] = np.array(t)[:, None]
    o.data.attributes["tint"].data.foreach_set("color", a.ravel())
    return joined([o] + trunk)


def grass(kind, high):
    v, f, t = [], [], []
    for _ in range(46):
        a, r = rnd.random() * 6.3, rnd.random() ** .5 * .55
        x, y, h, w = r * math.cos(a), r * math.sin(a), high * rnd.uniform(.5, 1.1), .022
        lx, ly = rnd.gauss(0, .22) * high, rnd.gauss(0, .22) * high
        k = len(v)
        v += [(x - w, y, 0), (x + w, y, 0), (x + lx, y + ly, h)]
        g = rnd.uniform(.7, 1.2)
        t += [.55 * g, .55 * g, 1.35 * g]
        f.append((k, k + 1, k + 2))
    o = mesh("blades", v, f, kind, False)
    a = np.ones((len(v), 4), np.float32)
    a[:, :3] = np.array(t)[:, None]
    o.data.attributes["tint"].data.foreach_set("color", a.ravel())
    o.hide_render = True
    return o


def again(model, x, y, size=1.0, z=None):
    o = bpy.data.objects.new("again", model.data)
    o.location = (x, y, float(height(x, y)) if z is None else z)
    o.rotation_euler = (0, 0, rnd.random() * 6.3)
    s = size * rnd.uniform(.82, 1.2)
    o.scale = (s, s, s * rnd.uniform(.92, 1.12))
    bpy.context.collection.objects.link(o)


def woods():
    plain("bark", (96, 72, 50), .9, .3, 2.0, .5, dirty=0)
    leaf_mat("broad", (58, 96, 24), (138, 166, 50))
    leaf_mat("young", (86, 112, 28), (176, 184, 66))
    leaf_mat("fir", (34, 74, 38), (86, 124, 54))
    leaf_mat("blade", (80, 112, 34), (150, 164, 70))
    leaf_mat("straw", (186, 140, 44), (246, 212, 112))
    leaf_mat("red", (196, 40, 30), (240, 200, 70))
    oaks = [broad(h, m) for h, m in ((9, "broad"), (11, "broad"), (8, "young"), (10, "broad"))]
    firs = [fir(h) for h in (11, 14, 9)]
    spots = np.random.default_rng(5)
    y = 40 + 760 * spots.random(30000) ** 1.7
    x = (spots.random(30000) * 2 - 1) * (y * .56 + 16)
    free = (np.abs(x - river(y)) > 13) & ((np.abs(x - way(y)) > 6) | (y > 250)) & (np.hypot(x - VILLAGE[0], (y - VILLAGE[1]) * .8) > 33)
    for f in FIELDS:
        free &= (np.abs(x - f[0]) > f[2] * .62) | (np.abs(y - f[1]) > f[3] * .75)
    # nobody in the way of the view to the village
    free &= (y > VILLAGE[1]) | (np.abs(x / y - VILLAGE[0] / VILLAGE[1]) > .13)
    free &= (x / y > -.12) | (x / y < -.47) | (spots.random(30000) < .13)
    free &= (y > 175) | (spots.random(30000) < .16) & (y > 75) & (np.abs(x) > y * .12)
    p = np.stack([x, y, x * 0], -1)
    q = fbm(p * .021, 21, 3)
    free &= (q > .545 - .10 * np.minimum(1, y / 500)) | (spots.random(30000) < .035)
    cold = fbm(p * .012 + (0, 0, 5), 33, 2) + .0004 * y
    z = height(x, y)
    for i in np.flatnonzero(free)[:2300]:
        again(rnd.choice(firs if cold[i] > .60 else oaks), x[i], y[i], 1 + .0006 * y[i], z[i])
    # by the houses
    for x, y, k, s in ((-86, 168, 0, 1), (-36, 200, 2, .9), (-70, 196, 1, 1.1), (-58, 214, 3, 1.1), (-13, 170, 2, .8), (-73, 158, 2, .7), (-6, 190, 0, .9), (-94, 186, 1, 1), (-60, 156, 2, .5), (-27, 162, 2, .55)):
        again(oaks[k], x, y, s)
    # grass, flowers and corn
    low, tall, corn, bloom = grass("blade", .7), grass("blade", 1.2), grass("straw", 1.5), grass("red", .55)
    y = 16 + 190 * spots.random(26000) ** 1.3
    x = (spots.random(26000) * 2 - 1) * (y * .52 + 10)
    free = (np.abs(x - river(y)) > 9) & (np.abs(x - way(y)) > 2.6) & (field(x, y) < .2)
    z, q = height(x, y), spots.random(26000)
    for i in np.flatnonzero(free):
        again(tall if q[i] > .86 else bloom if q[i] < .035 else low, x[i], y[i], 1.1, z[i])
    for cx, cy, w, h, a in FIELDS:
        u, v = (g.ravel() for g in np.meshgrid(np.arange(int(w / .55)) * .55 - w / 2, np.arange(int(h / .8)) * .8 - h / 2))
        x, y = cx + u * math.cos(a) - v * math.sin(a), cy + u * math.sin(a) + v * math.cos(a)
        for at in zip(x, y, height(x, y)):
            again(corn, at[0], at[1], 1.0, at[2])


# ---- who lives there -------------------------------------------------------------------------------------------------

def built(parts, x, y, turn, size, name):
    a = math.radians(turn)
    z = float(height(x, y))
    for k, (v, f, tint, smooth_) in parts.items():
        if k == "grass":
            continue
        q = np.stack([x + size * (v[:, 0] * math.cos(a) - v[:, 1] * math.sin(a)), y + size * (v[:, 0] * math.sin(a) + v[:, 1] * math.cos(a)), z + size * v[:, 2]], 1)
        m = f"built-{k}"
        if m not in bpy.data.materials:
            c = BUILT[k][len(BUILT[k]) // 2]
            plain(m, tuple(min(255, w * 1.12 + 6) for w in c), .8, .22, 1.4, .3, dirty=.0)
        mesh(name, q, f, m, soft=smooth_)


def village():
    x, y = VILLAGE
    cot, store = house("roman4", "cottage"), house("roman4", "store")
    vines = house("roman4", "vines")
    print("SIZES", {n: tuple(np.round(np.ptp(np.concatenate([p[0] for k, p in h.items() if k != "grass"]), 0))) for n, h in (("cot", cot), ("store", store), ("vines", vines))})
    built(cot, x - 8, y - 2, -58, .145, "cot")
    built(store, x + 5, y + 24, 24, .125, "store")
    built(cot, x + 21, y + 2, 206, .14, "cot")
    built(vines, x + 36, y + 14, 12, .125, "vines")
    built(cot, x - 34, y + 10, 206, .145, "cot")
    built(cot, x - 20, y + 36, 28, .14, "cot")


def folk():
    """Carriers on their way, as tall as in the games: half as high as a house."""
    for name, move, t, y, off, turn in (("s4-roman-burner", "walk_plank", .3, 143, -.6, 28), ("s3-roman-special3", "walk", .7, 153, .9, 200), ("s3-roman-special3", "walk", .2, 164, -.4, 30)):
        shape, looks = figure(name, move, t)
        v = np.concatenate(shape.verts)
        a, x = math.radians(turn), float(way(y)) + off
        k = 4.6 / np.ptp(v[:, 2])
        p = np.stack([v[:, 0] * math.cos(a) - v[:, 1] * math.sin(a), v[:, 0] * math.sin(a) + v[:, 1] * math.cos(a), v[:, 2] - v[:, 2].min()], 1) * k + (x, y, float(height(x, y)))
        mesh("settler", p, shape.faces, None, mats=[look_mat(q, looks[q], "live") for q in shape.names], index=shape.mats, soft=shape.soft, sub=1)


# ---- picture ---------------------------------------------------------------------------------------------------------

def sky():
    w = bpy.data.worlds.new("w")
    w.use_nodes = True
    bpy.context.scene.world = w
    n = Net.__new__(Net)
    n.t = w.node_tree
    n.t.nodes.clear()
    d = n("TexCoord", "Generated")
    s = n("SeparateXYZ", 0, None, Vector=d).node.outputs
    up = n.math("MAXIMUM", s[2], .004)
    blue = n.ramp(up, [(0, linear((226, 226, 216))), (.05, linear((196, 216, 230))), (.18, linear((122, 174, 220))), (.55, linear((62, 118, 186)))])
    # clouds on a ceiling far above
    flat = n("CombineXYZ", 0, None, X=n.math("DIVIDE", s[0], n.math("ADD", up, .10)), Y=n.math("DIVIDE", s[1], n.math("ADD", up, .10)), Z=0.0)
    a = n.noise(n.add(flat, (3.4, 1.2, 0)), (.62, .40, 1), 7, .56, .25)
    b = n.noise(n.add(flat, (3.27, 1.32, 0)), (.62, .40, 1), 7, .56, .25)
    thick = n.math("MULTIPLY", n.range(a, .50, .64), n.range(up, .02, .09))
    lit = n.range(n.math("SUBTRACT", a, b), -.05, .06)
    cloud = n.mix(lit, linear((178, 188, 206)), linear((255, 250, 238)))
    c = n.mix(n.math("MULTIPLY", thick, .92), blue, cloud)
    # what falls on the land is a little bluer and weaker than what we see
    e = n("Background", 0, None, Color=c, Strength=1.0)
    f = n("Background", 0, None, Color=(.52, .66, .95), Strength=.80)
    m = n.t.nodes.new("ShaderNodeMixShader")
    n.t.links.new(n("LightPath", "Is Camera Ray"), m.inputs[0])
    n.t.links.new(f, m.inputs[1])
    n.t.links.new(e, m.inputs[2])
    o = n.t.nodes.new("ShaderNodeOutputWorld")
    n.t.links.new(m.outputs[0], o.inputs[0])


def hazy():
    """Everything fades into the air with its distance."""
    for m in bpy.data.materials:
        t = m.node_tree
        o = next(q for q in t.nodes if q.type == "OUTPUT_MATERIAL")
        was = o.inputs[0].links[0].from_socket
        n = Net.__new__(Net)
        n.t = t
        far = n("CameraData", "View Distance")
        k = n.math("SUBTRACT", 1.0, n.math("EXPONENT", n.math("MULTIPLY", far, -1 / 2100)))
        mix = t.nodes.new("ShaderNodeMixShader")
        t.links.new(n.math("MULTIPLY", n.math("MULTIPLY", k, .93), n("LightPath", "Is Camera Ray")), mix.inputs[0])
        t.links.new(was, mix.inputs[1])
        t.links.new(n("Emission", 0, None, Color=HAZE, Strength=.92), mix.inputs[2])
        t.links.new(mix.outputs[0], o.inputs[0])


def photo():
    s = bpy.context.scene
    l = bpy.data.lights.new("sun", "SUN")
    l.energy, l.angle, l.color = 6.6, math.radians(1.2), (1, .87, .64)
    o = bpy.data.objects.new("sun", l)
    o.rotation_mode = "QUATERNION"
    o.rotation_quaternion = SUN.to_track_quat("-Z", "Y")
    s.collection.objects.link(o)
    cam = bpy.data.cameras.new("cam")
    cam.angle, cam.clip_end = math.radians(46), 9000
    c = bpy.data.objects.new("cam", cam)
    c.location = EYE
    c.rotation_euler = (math.radians(90 - 3.1), 0, math.radians(-1.1))
    s.collection.objects.link(c)
    s.camera = c
    s.render.engine = "CYCLES"
    q = s.cycles
    q.device, q.samples, q.use_adaptive_sampling, q.adaptive_threshold = "CPU", SAMPLES, True, .03
    q.use_denoising, q.denoiser = True, "OPENIMAGEDENOISE"
    q.denoising_input_passes, q.denoising_prefilter = "RGB_ALBEDO_NORMAL", "FAST"
    q.max_bounces, q.diffuse_bounces, q.glossy_bounces, q.transmission_bounces, q.transparent_max_bounces = 3, 2, 2, 0, 4
    q.sample_clamp_indirect = 4
    s.render.resolution_x, s.render.resolution_y, s.render.resolution_percentage = W, H, SCALE
    s.view_settings.view_transform = "Standard"
    s.render.image_settings.file_format, s.render.image_settings.color_mode = "PNG", "RGB"
    s.render.threads_mode, s.render.threads = "FIXED", 3
    s.render.filepath = OUT
    print(f"SCENE after {__import__('time').time() - mason.T0:.1f} s", flush=True)
    bpy.ops.render.render(write_still=True)
    print(f"DONE after {__import__('time').time() - mason.T0:.1f} s", flush=True)


reset((W, H), lit=True)
sky()
land()
peaks()
woods()
village()
folk()
hazy()
photo()
