# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""What all rooms of the village share: a house whose front wall is gone, seen from the front and a little from above; 3 pixels
a unit at the front. The picture is 2400 wide: up to EDGE there is the house, right of it the land outside. A page of 16:9 shows
the left 1920 pixels, a phone or a wide screen all of it."""
import json, os, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from houses import *

W, H, S, C = 2400, 1080, 3.0, 860.0                        # C: how far away the eye is; at y = 0 a unit is 3 pixels
VX, VY = 1060, 330                                         # where the lines run to: the eye's height is the horizon
BACK = 190.0                                               # the back wall; the front is open at y = 0
LEFT_, EDGE = 34, 1886                                     # the cut walls


def wall(px, py, y=BACK):
    """The place at depth y that is drawn at a pixel."""
    k = S * C / (C + y)
    return V(((px - VX) / k, y, (VY - py) / k))


Z0 = wall(0, 1086, 0).z                                    # the floor, at the lower edge of the picture in front


def floor(px, py, z=0.0):
    """The place on the floor (or z above it) under a pixel."""
    k = (py - VY) / -(Z0 + z)
    y = S * C / k - C
    return V(((px - VX) / k, y, Z0 + z))


def pixel(p):
    k = S * C / (C + p.y)
    return VX + p.x * k, VY - p.z * k


X0, X1, TOP = wall(LEFT_, 0, 0).x, wall(EDGE, 0, 0).x, wall(0, 122, 0).z
ZB0, ZB1 = wall(0, 136, 0).z, wall(0, 30, 0).z             # the beam in front that carries title and search
PALE_CUT = [(1.05, 1.0, .92), (.92, .88, .82), (1.1, 1.06, 1.0)]
DARK_FLOOR = [(.62, .5, .42), (.72, .6, .5), (.56, .47, .4), (.68, .52, .42)]


def person(kind, move, frame, at_, heading, team=RED, size=2.0):
    """heading: 0 looks to the right, 90 at us, 180 to the left."""
    return man(kind, move, frame, at_, heading - 45, team, size)


def person_(kind, key, pose, at_, heading, team=RED, size=2.0, **k):
    return posed(kind, key, pose, at_, heading - 45, team, size, **k)


def materials():
    if "straw" not in kit.MATERIAL:
        material("straw", [(150, 88, 2), (248, 190, 22), (255, 240, 120)], (.4, .4, .12), 3, (.2, .6), 0, crevice=.45)
    material("oak_", [(74, 40, 18), (108, 62, 28), (140, 86, 42)], (.35, .35, .022), 7, (.25, .75), .5, .8, crevice=.5)
    material("pale_", [(188, 172, 138), (226, 214, 184), (242, 234, 210)], (.12, .12, .012), 6, (.22, .72), .3, .85, crevice=.35)
    material("day_", [(168, 212, 236), (196, 228, 240)], (.1, .1, .1), 1, glow=1.15, crevice=0)
    material("sky_", [(130, 182, 226), (150, 198, 236)], (.004, .004, .012), 3, glow=1.15, crevice=0)
    material("cloud_", [(236, 240, 244), (255, 255, 252)], (.02, .02, .02), 3, glow=.95, crevice=0)
    material("paper_", [(206, 178, 124), (232, 210, 160), (246, 232, 196)], (.06, .06, .06), 7, (.25, .75), .15, .9, crevice=.2)
    material("ink_", [(70, 44, 24), (96, 62, 34)], (.2, .2, .2), 3, crevice=0)
    material("velvet_", [(110, 14, 18), (168, 26, 26), (196, 50, 40)], (.2, .2, .05), 5, (.3, .7), .3, .95, crevice=.4)
    material("mud_", [(92, 66, 38), (136, 100, 60), (168, 130, 84)], (.1, .1, .1), 8, (.25, .75), .7, .95, crevice=.2)


def beams(mat="oak_", tint=(1, 1, 1), roof="slate", tones=SLATES, x0=None, x1=None, bolts=True):
    """The beam in front and the roof cut open over it."""
    x0, x1 = X0 - 30 if x0 is None else x0, X1 + 26 if x1 is None else x1
    box(mat, (x0, -8, ZB0), (0, 22, 0), (0, 0, ZB1 - ZB0), (x1 - x0, 0, 0), 3, .4, vary=0, tint=tint)
    if bolts:
        for x in (X1 - 12,):
            for z in (ZB0 + 9, ZB1 - 9):
                rock("iron", (x, -9, z), (4, 2.4, 4), 1, 0, vary=0, tint=(1.2, 1.2, 1.2))
    if roof in ("slate", "tile"):
        n = 30
        for k in range(3):
            for i in range(n + 1):
                x = x0 - 6 + (x1 - x0 + 12) * (i + .5 * (k % 2)) / n
                box(roof, (x, -12 - k * 3, ZB1 + 1 + k * 8), ((x1 - x0 + 12) / n - .8, 0, 0), (0, 2.6, 0), (0, 2, 12), .8, .5, tint=rnd.choice(tones))
    elif roof == "straw":
        for i in range(1500):
            x = r(x0 - 6, x1 + 6)
            tube("straw", ((x, r(-14, -6), ZB1 + r(8, 24)), (x + r(-2, 2), -14 + r(-3, 2), ZB1 - r(1, 7))), r(.5, .9), 5, tint=rnd.choice([(1, 1, 1), (.85, .75, .6), (1.05, .95, .8)]))
    core("dark", x0 - 30, -6, x1, 10, ZB1 - 3, ZB1 + 40)


def shell(walls="lime", floor_="boards", window=(BACK - 126, BACK - 60), foot=True, posts=(210, 516, 1770), rail=206, hole=None, tint=(.90, .82, .70), stones=WARM, high=9, joists=True,
          tones=DARK_FLOOR, right=True, left=True):
    """Side walls of stone with their cut edges in front, a back wall, floor, joists. hole: (x0, y0, x1, y1) in pixels of the back
    wall where one looks out."""
    k = (0, 0, 0, 0)
    if hole:
        a, b = wall(hole[0], hole[3]), wall(hole[2], hole[1])
        k = (a.x, Z0 + 6 if a.z - Z0 < 16 else a.z, b.x, b.z)   # a door stands on the floor
    parts = [(X0 - 8, X1 + 8, Z0, TOP + 40)] if not hole else [(X0 - 8, k[0], Z0, TOP + 40), (k[2], X1 + 8, Z0, TOP + 40), (k[0], k[2], Z0, k[1]), (k[0], k[2], k[3], TOP + 40)]
    for x0, x1, z0, z1 in parts:
        if x1 - x0 > 1 and z1 - z0 > 1:
            if walls == "lime":
                box("lime", (x0, BACK, z0), (x1 - x0, 0, 0), (0, 6, 0), (0, 0, z1 - z0), .3, .2, vary=0, tint=tint)
            else:
                core("dark", x0, BACK + 3, x1, BACK + 6, z0, z1)
    if walls == "stone":
        # whole courses above an opening, and stones of their own on each side of it
        for x0, x1, z0, z1 in [(X0, X1, k[3], TOP + 40), (X0, k[0], Z0, k[3]), (k[2], X1, Z0, k[3]), (k[0], k[2], Z0, k[1] - 6)] if hole else [(X0, X1, Z0, TOP + 40)]:
            if x1 - x0 > 3 and z1 - z0 > 3:
                ashlar("stone", (x0, BACK), (x1, BACK), z0, z1, high * 1.2, high * 2.4, 6, None, stones, bevel=1.4, out=2)
    elif walls == "boards":
        n = 46
        for i in range(n):
            x = X0 + (X1 - X0) * i / n
            m = x + (X1 - X0) / n / 2
            t = rnd.choice([(.8, .68, .58), (.7, .58, .48), (.88, .74, .6), (.76, .66, .58)])
            for z0, z1 in ([(Z0, TOP + 40)] if not (hole and k[0] < m < k[2]) else [(Z0, k[1]), (k[3], TOP + 40)]):
                box("board", (x + .2, BACK - 2 - r(0, .8), z0), ((X1 - X0) / n - .4, 0, 0), (0, 3, 0), (0, 0, z1 - z0), .5, .1, tint=t, vary=.12)
    if foot and walls == "lime":
        ashlar("stone", (X0, BACK), (X1, BACK), Z0, Z0 + 30, 9, 19, 6, None, stones, bevel=1.4, out=2)
    if hole:                                               # its frame
        w = 6
        for (xa, za), (xb, zb) in (((k[0] - w, k[1] - w), (k[2] + w, k[1])), ((k[0] - w, k[3]), (k[2] + w, k[3] + w)), ((k[0] - w, k[1]), (k[0], k[3])), ((k[2], k[1]), (k[2] + w, k[3]))):
            box("beam", (xa, BACK - 5, za), (xb - xa, 0, 0), (0, 13, 0), (0, 0, zb - za), .8, .2, tint=(.85, .78, .72))
    # side walls: stones; the cut through them in front is lighter
    if left:
        ashlar("stone", (X0, 0), (X0, BACK), Z0, TOP + 6, high + 2, 20, 8, None, stones, bevel=1.5)
    if right:
        y0, y1 = window or (0, 0)
        for a_, b_, c_, d_ in [(0, BACK, Z0, Z0 + 66), (y1, BACK, Z0 + 66, Z0 + 174), (0, y0, Z0 + 66, Z0 + 174), (0, BACK, Z0 + 174, TOP + 6)] if window else [(0, BACK, Z0, TOP + 6)]:
            ashlar("stone", (X1, b_), (X1, a_), c_, d_, high + 2, 20, 8, None, stones, bevel=1.5)
    for x, s in ((X0, -1),) * left + ((X1, 1),) * right:
        n = 34
        for i in range(n):
            z, h = Z0 + (TOP - Z0) * i / (n - 1), (TOP - Z0) / (n - 1)
            box("slab", (x - (2 if s > 0 else 26), -3, z), (28, 0, 0), (0, 7, 0), (0, 0, h - .6), 1.4, .5, tint=rnd.choice(PALE_CUT))
    for px in posts:
        p = wall(px, 600)
        beam("beam", V((p.x, BACK - 2, Z0)), V((p.x, BACK - 2, TOP + 20)), 5, tint=(.85, .78, .72))
    if rail:
        z = wall(0, rail).z
        beam("beam", V((X0, BACK - 2, z)), V((X1, BACK - 2, z)), 4.4, tint=(.85, .78, .72))
    ground_floor(floor_, tones)
    if joists:
        for i in range(9):
            x = X0 + (X1 - X0) * (i + .5) / 9
            beam("beam", V((x, 16, ZB0 + 6)), V((x, BACK, ZB0 + 6)), 5, tint=(.7, .62, .56))
        planks("board", (X0, 10, ZB0 + 13), (0, BACK - 10, 0), (X1 - X0, 0, 0), 20, 3, [(.6, .5, .42), (.5, .42, .36)], .5, 0)
    # nothing shines through the joints
    if left:
        core("dark", X0 - 60, -4, X0 - 7, BACK + 10, Z0 - 20, TOP + 60)
    core("dark", X0 - 60, 2, X1 + 26, BACK + 3, Z0 - 40, Z0 - 5)
    core("dark", X0 - 60, BACK - 5, X1 + 26, BACK + 3, Z0 - 40, Z0 - 1)
    core("dark", X0 - 60, BACK + 2, X1 + 26, BACK + 4, Z0 - 40, Z0 + 5)   # no light under the first stones
    if right:
        if window:
            y0, y1 = window
            for a_, b_, c_, d_ in ((2, y0, Z0 - 20, TOP + 60), (y1, BACK + 10, Z0 - 20, TOP + 60), (y0, y1, Z0 - 20, Z0 + 68), (y0, y1, Z0 + 172, TOP + 60)):
                core("dark", X1 + 7, a_, X1 + 25, b_, c_, d_)
            for z in (Z0 + 70, Z0 + 120, Z0 + 170):
                beam("beam", (X1 - 1, y0, z), (X1 - 1, y1, z), 2.4)
            for y in (y0, (y0 + y1) / 2, y1):
                beam("beam", (X1 - 1, y, Z0 + 68), (X1 - 1, y, Z0 + 172), 2.4)
            for (ya, za), (yb, zb) in (((y0 - 7, Z0 + 61), (y1 + 7, Z0 + 69)), ((y0 - 7, Z0 + 171), (y1 + 7, Z0 + 180)), ((y0 - 7, Z0 + 61), (y0 + 2, Z0 + 180)), ((y1 - 2, Z0 + 61), (y1 + 7, Z0 + 180))):
                box("board", (X1 - 2.4, ya, za), (10, 0, 0), (0, yb - ya, 0), (0, 0, zb - za), .8, .1, tint=(.7, .56, .46))
            piece("day_", [(X1 + 6, y0, Z0 + 68), (X1 + 6, y1, Z0 + 68), (X1 + 6, y1, Z0 + 172), (X1 + 6, y0, Z0 + 172)], [(3, 2, 1, 0)], vary=0)
        else:
            core("dark", X1 + 7, 2, X1 + 25, BACK + 10, Z0 - 20, TOP + 60)


def ground_floor(kind="boards", tones=DARK_FLOOR, x0=None, x1=None):
    x0, x1 = X0 if x0 is None else x0, X1 if x1 is None else x1
    if kind == "boards":
        n = 34
        for i in range(n):
            x = x0 + (x1 - x0) * i / n
            for y0, y1 in (((-6, 100), (100.6, BACK)) if i % 2 else ((-6, 50), (50.6, BACK))):
                box("board", (x, y0, Z0 - 4 + r(0, .5)), ((x1 - x0) / n - .4, 0, 0), (0, 0, 4), (0, y1 - y0, 0), .35, .05, tint=rnd.choice(tones), vary=.12)
    elif kind == "flags":
        n, m = 26, 8
        for j in range(m):
            for i in range(-1, n + 1):
                a, b = x0 + (x1 - x0) * (i + .5 * (j % 2)) / n, -6 + (BACK + 6) * j / m
                u, w = min(a + (x1 - x0) / n, x1), b + (BACK + 6) / m
                a = max(a, x0)
                if u - a > 2:
                    box("slab", (a + .35, b + .35, Z0 - 4 + r(0, .6)), (u - a - .7, 0, 0), (0, w - b - .7, 0), (0, 0, 4), .7, .25, tint=rnd.choice([(.78, .75, .72), (.70, .68, .66), (.86, .82, .76), (.74, .70, .64)]), vary=.12)
    elif kind == "earth":
        piece("mud_", [(x0, -8, Z0), (x1, -8, Z0), (x1, BACK, Z0), (x0, BACK, Z0)], [(0, 1, 2, 3)], vary=0)
        for _ in range(60):
            rock("stone", floor(r(60, 1860), r(935, 1075)), (r(1.5, 3.6), r(1.4, 3), r(.8, 1.6)), .75, .3, tint=rnd.choice(WARM))
        for _ in range(170):
            q = floor(r(60, 1860), r(930, 1075)) + UP * .6
            w = r(0, 6.3)
            tube("straw", (q, q + V((math.cos(w), math.sin(w), 0)) * r(4, 9)), .45, 4, tint=rnd.choice([(1, 1, 1), (.9, .8, .6)]))


def terrain(x0, x1, y0, y1, height, step=9.0, road=None, sand=None, name="ground"):
    """Ground as a mesh: height(X, Y) above the floor; road and sand: fields 0..1."""
    X, Y = np.meshgrid(np.arange(x0, x1 + step, step), np.arange(y0, y1 + step, step))
    n, m = X.shape
    P = np.stack([X.ravel(), Y.ravel(), Z0 + height(X, Y).ravel()], -1)
    idx = np.arange(n * m).reshape(n, m)
    f = np.stack([idx[:-1, :-1], idx[:-1, 1:], idx[1:, 1:], idx[1:, :-1]], -1).reshape(-1, 4)
    zero = np.zeros(n * m)
    o = Land.surface(None, name, P, f, dict(road=road(X, Y).ravel() if road else zero, sand=sand(X, Y).ravel() if sand else zero, rock=zero))
    if "land" not in THINGS:
        THINGS["land"] = ground_material()
    o.data.materials.append(THINGS["land"])
    return o


def outside(x0=None, near=BACK + 40, trees=30, road=None, sand=None, seed_=5, horizon=True, hills=True, tufts=130, front=-10, clear=None, sea=False):
    """The land outside: meadow, hills with a wood, sky. x0: from where to the right it comes up to the front."""
    flush(bpy.context.scene.collection)                    # what is made once empties the piles
    rng = random.Random(seed_)
    x0 = X1 + 26 if x0 is None else x0
    F = lambda X, Y: fractal(X + 5000, Y + 5000, 160, seed_)
    lie = lambda X, Y: (F(X, Y) - .5) * 8 * smooth(0, 200, Y) - 1.2
    far0, far1 = -2600.0, 2800.0
    terrain(x0, 900, front, near, lie, 7, road, sand)
    if x0 < 0:                                             # behind the post at the left edge
        terrain(x0 - 182, x0 + 7, front, near, lie, 7, road, sand)
    if not sea:
        terrain(far0, far1, near, 900, lie, 26, road, sand)
    rows = ((820, 60, 46, 3), (1500, 150, 80, 4), (2700, 330, 130, 6)) if hills else ()
    spots = []
    for y, base_, high, sd in rows:
        up_ = lambda X, Y, y=y, b=base_, h=high, sd=sd: b * smooth(y - 160, y + 120, Y) + h * 1.8 * (fractal(X + 9000, Y * 0 + 77, 520 + y * .3, sd + seed_ - 5, 3) - .45) * smooth(y - 160, y + 120, Y) - 2
        terrain(-1.2 * y - 900, 1.2 * y + 900, y - 160, y + 200, up_, 30)
        for _ in range(trees if y < 2000 else 0):
            X = rng.uniform(-.75 * (y + C), .75 * (y + C))
            Y = rng.uniform(y - 60, y + 110)
            spots.append((V((X, Y, Z0 + float(up_(np.array([[X]]), np.array([[Y]]))[0, 0]))), 1.5 if y > 1000 else 1.15))
    p = plants()
    for q, s in spots:
        put(rng.choice(p["firs"]), q, rng.random() * 360, s * rng.uniform(.8, 1.25))
    for _ in range(tufts):
        X, Y = rng.uniform(x0 + 4, 640), rng.uniform(front, near)
        if (clear and clear(X, Y)) or (road and road(np.array([[X]]), np.array([[Y]]))[0, 0] > .2) or (sand and sand(np.array([[X]]), np.array([[Y]]))[0, 0] > .2):
            continue
        put(rng.choice(p["tufts"] if rng.random() < .93 else p["flowers"]), V((X, Y, Z0 + float(lie(np.array([[X]]), np.array([[Y]]))[0, 0]))), rng.random() * 360, rng.uniform(.8, 1.3))
    # sky: lighter towards the horizon; a few clouds
    y = 4600
    k = (C + y) / C / S
    low = 160 * k if sea else 60                           # the sea ends below the line of the eye: nobody sees so far
    for i in range(12):
        z0, z1 = (i / 12) * 620 * k - low, ((i + 1) / 12) * 620 * k - low
        s0, s1 = 1.32 - .55 * i / 12, 1.32 - .55 * (i + 1) / 12
        piece("sky_", [(-1500 * k, y, z0), (1500 * k, y, z0), (1500 * k, y, z1), (-1500 * k, y, z1)], [(0, 1, 2, 3)], [V((1, 0, 0)), V((0, 1, 0)), V((0, 0, 1))], V((0, 0, 0)), vary=0, shade=[s0, s0, s1, s1])
    for _ in range(9):
        cx, cz = rng.uniform(-1300, 1300) * k, rng.uniform(70, 290) * k
        for i in range(9):
            w = (i - 4) / 4
            rock("cloud_", (cx + w * 78 * k * rng.uniform(.8, 1.2), y - 60, cz + rng.uniform(-3, 7) * k * (1 - abs(w))), ((22 - 13 * abs(w)) * k, 10, (10 - 6 * abs(w)) * k), 1, .06, vary=0)
    return p


def camera():
    cam = bpy.data.cameras.new("cam")
    cam.type, cam.sensor_width, cam.lens, cam.clip_end = "PERSP", 36, 36 * C / (W / S), 9000
    cam.shift_x, cam.shift_y = (W / 2 - VX) / W, (VY - H / 2) / W
    o = bpy.data.objects.new("cam", cam)
    bpy.context.scene.collection.objects.link(o)
    o.location, o.rotation_euler = (0, -C, 0), (math.radians(90), 0, 0)
    bpy.context.scene.camera = o


def daylight(inside=True):
    """Day comes in from the open front, from the upper left."""
    if inside:
        light((.42, .86, -.16), 2.4, (1, .95, .86), .62, (.82, .87, 1.0), 12)
    else:
        light((.55, .52, -.62), 3.6, (1, .95, .84), .72, (.74, .84, 1.0), 4)


# ---- things that stand in several rooms --------------------------------------------------------------------------------

def table(x0, y0, x1, y1, high, mat="board", tint=(.8, .66, .54), leg=3.2, cloth=None):
    """A table on the floor; x, y in units, high above the floor."""
    z = Z0 + high
    planks(mat, (x0, y0, z - 3), (x1 - x0, 0, 0), (0, y1 - y0, 0), max(3, round((y1 - y0) / 9)), 3, [tint, tuple(q * 1.08 for q in tint), tuple(q * .92 for q in tint)], .3, .4)
    for x in (x0 + 6, x1 - 6):
        for y in (y0 + 5, y1 - 5):
            beam("beam", (x, y, Z0), (x, y, z - 3), leg, tint=(.8, .7, .6))
    beam("beam", (x0 + 6, y0 + 5, z - 7), (x1 - 6, y0 + 5, z - 7), leg * .8, tint=(.8, .7, .6))
    return z


def shelf(px0, px1, py, deep=22, thick=3.4, tint=(.72, .58, .48), y=BACK):
    """A board on the back wall whose upper side is drawn at py; gives its height."""
    a, b = wall(px0, py, y - deep), wall(px1, py, y - deep)
    box("board", (a.x, y - deep, a.z - thick), (b.x - a.x, 0, 0), (0, deep, 0), (0, 0, thick), .5, .2, tint=tint)
    for x in (a.x + 8, b.x - 11):
        box("beam", (x, y - deep + 4, a.z - thick - 11), (3, 0, 0), (0, deep - 4, 0), (0, 0, 11), .5, .2, tint=(.7, .6, .5))
    return a.z


def scroll(p, d, long=26, q=2.6, ribbon=(.7, .1, .08)):
    """A rolled map; p its middle, d its direction."""
    d = V(d).normalized()
    tube("paper_", (V(p) - d * long / 2, V(p) + d * long / 2), q, 14, "ink_", 0)
    tube("cloth", (V(p) - d * 1.4, V(p) + d * 1.4), q + .35, 14, tint=ribbon, vary=0)


def barrel(px, py, q=13, high=26, tint=None, lid=True):
    p = floor(px, py)
    cask("board", "iron", p.x, p.y, q, high, Z0, lid=lid)
    return p


def lantern(p, power=22000):
    """An iron lantern with a small flame; p: where it hangs."""
    p = V(p)
    lathe_at = Matrix.Translation(p)
    kit.AT.append(kit.AT[-1] @ lathe_at)
    lathe("iron", [(.1, 0), (3.2, -2), (5.4, -5), (5.4, -6)], 8, vary=0)
    lathe("iron", [(5.6, -19), (5.2, -17.6), (.1, -17.6)], 8, vary=0)
    for i in range(4):
        a = polar(45 + i * 90, 4.6)
        tube("iron", (V((a.x, a.y, -18)), V((a.x, a.y, -5))), .45, 5)
    lathe("lamp", [(.1, -16), (1.8, -14), (1.5, -11), (.1, -7.5)], 10, vary=0)
    kit.AT.pop()
    lamp(p + V((0, -6, -12)), power, (1, .62, .28), 5)


def placed(name, build, at_, turn=0, size=1.0, *args, **k):
    """A thing that is built once, set into the room."""
    flush(bpy.context.scene.collection)
    kit.PILES.clear()
    return put(thing(name, build, *args, **k), at_, turn, size)


def finish(out, percent, samples, where=None):
    flush(bpy.context.scene.collection)
    camera()
    t = time.time()
    render(out, W, H, samples, percent)
    print("rendered", round(time.time() - t), "s", flush=True)
