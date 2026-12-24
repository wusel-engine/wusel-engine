# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The toolmaker's house from inside, its front wall gone: the page of the options.
blender -b --python room.py -- OUT.png [percent] [samples]. Seen from the front, a little from above; 3 pixels a unit."""
import os, sys, time, json
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from houses import *

W, H, S, C = 1920, 1080, 3.0, 860.0                        # C: how far away the eye is; at y = 0 a unit is 3 pixels
VX, VY = 1060, 330                                         # where the lines run to
BACK = 190.0                                               # the back wall; the front is open at y = 0


def wall(px, py, y=BACK):
    """The place at depth y that is drawn at a pixel."""
    k = S * C / (C + y)
    return V(((px - VX) / k, y, (VY - py) / k))


def floor(px, py):
    """The place on the floor under a pixel."""
    k = (py - VY) / -Z0
    y = S * C / k - C
    return V(((px - VX) / k, y, Z0))


def pixel(p):
    k = S * C / (C + p.y)
    return VX + p.x * k, VY - p.z * k


Z0 = wall(0, 1086, 0).z                                    # the floor, at the lower edge of the picture in front
PANEL = (556, 218, 1738, 930)                              # the planks of the rows
ROWS = 8


def person(kind, move, frame, at_, heading, team=RED, size=2.0):
    o = man(kind, move, frame, at_, heading - 45, team, size)
    return o


DUSK = [(.9, .84, .78), (1, .94, .86), (.8, .74, .68), (.94, .84, .74)]


def shell():
    """Stone walls on both sides with their cut edges in front, lime and timber behind, floor, joists and the open roof."""
    x0, x1 = wall(34, 0, 0).x, wall(1886, 0, 0).x
    top = wall(0, 122, 0).z
    box("lime", (x0 - 8, BACK, Z0), (x1 - x0 + 16, 0, 0), (0, 6, 0), (0, 0, top - Z0 + 40), .3, .2, vary=0, tint=(.90, .82, .70))
    ashlar("stone", (x0, BACK), (x1, BACK), Z0, Z0 + 30, 9, 19, 6, None, WARM, bevel=1.4, out=2)
    # side walls: stones; the cut through them in front is lighter
    ashlar("stone", (x0, 0), (x0, BACK), Z0, top + 6, 11, 20, 8, None, WARM, bevel=1.5)
    ashlar("stone", (x1, BACK), (x1, 0), Z0, top + 6, 11, 20, 8, lambda q, z: 60 < q < 128 and Z0 + 70 < z < Z0 + 170, WARM, bevel=1.5)
    for x, s in ((x0, -1), (x1, 1)):
        for i in range(34):
            z = Z0 + (top - Z0) * i / 33
            h = (top - Z0) / 33
            box("slab", (x - (2 if s > 0 else 26), -3, z), (28, 0, 0), (0, 7, 0), (0, 0, h - .6), 1.4, .5, tint=rnd.choice([(1.05, 1.0, .92), (.92, .88, .82), (1.1, 1.06, 1.0)]))
    # timbers on the back wall
    for px in (210, 516, 1770):
        p = wall(px, 600)
        beam("beam", V((p.x, BACK - 2, Z0)), V((p.x, BACK - 2, top + 20)), 5, tint=(.85, .78, .72))
    a = wall(0, 206)
    beam("beam", V((x0, BACK - 2, a.z)), V((x1, BACK - 2, a.z)), 4.4, tint=(.85, .78, .72))
    # floor
    n = 34
    for i in range(n):
        x = x0 + (x1 - x0) * i / n
        for y0, y1 in (((-6, 100), (100.6, BACK)) if i % 2 else ((-6, 50), (50.6, BACK))):
            box("board", (x, y0, Z0 - 4 + r(0, .5)), ((x1 - x0) / n - .4, 0, 0), (0, 0, 4), (0, y1 - y0, 0), .35, .05, tint=rnd.choice([(.62, .5, .42), (.72, .6, .5), (.56, .47, .4), (.68, .52, .42)]), vary=.12)
    # the beam in front that carries name and search; joists that run back from it; the roof cut open over it
    zb0, zb1 = wall(0, 136, 0).z, wall(0, 30, 0).z
    box("oak_", (x0 - 30, -8, zb0), (0, 22, 0), (0, 0, zb1 - zb0), (x1 - x0 + 60, 0, 0), 3, .4, vary=0)
    for x in (x1 - 12,):
        for z in (zb0 + 9, zb1 - 9):
            rock("iron", (x, -9, z), (4, 2.4, 4), 1, 0, vary=0, tint=(1.2, 1.2, 1.2))
    for i in range(9):
        x = x0 + (x1 - x0) * (i + .5) / 9
        beam("beam", V((x, 16, zb0 + 6)), V((x, BACK, zb0 + 6)), 5, tint=(.7, .62, .56))
    planks("board", (x0, 10, zb0 + 13), (0, BACK - 10, 0), (x1 - x0, 0, 0), 20, 3, [(.6, .5, .42), (.5, .42, .36)], .5, 0)
    n = 30
    for k in range(3):                                      # ends of the slates over the beam
        for i in range(n + 2):
            x = x0 - 40 + (x1 - x0 + 80) * (i + .5 * (k % 2)) / n
            box("slate", (x, -12 - k * 3, zb1 + 1 + k * 8), ((x1 - x0 + 80) / n - .8, 0, 0), (0, 2.6, 0), (0, 2, 12), .8, .5, tint=rnd.choice(SLATES))
    # nothing shines through the joints
    core("dark", x0 - 60, -6, x1 + 60, 10, zb1 - 3, zb1 + 40)
    core("dark", x0 - 60, -4, x0 - 7, BACK + 10, Z0 - 20, top + 60)
    core("dark", x0 - 60, 0, x1 + 60, BACK + 30, Z0 - 40, Z0 - 5)
    for a_, b_, c_, d_ in ((-4, BACK - 126, Z0 - 20, top + 60), (BACK - 60, BACK + 10, Z0 - 20, top + 60), (BACK - 126, BACK - 60, Z0 - 20, Z0 + 68), (BACK - 126, BACK - 60, Z0 + 172, top + 60)):
        core("dark", x1 + 7, a_, x1 + 60, b_, c_, d_)
    # a window in the right wall
    y0, y1 = BACK - 126, BACK - 60
    for z in (Z0 + 70, Z0 + 120, Z0 + 170):
        beam("beam", (x1 - 1, y0, z), (x1 - 1, y1, z), 2.4)
    for y in (y0, (y0 + y1) / 2, y1):
        beam("beam", (x1 - 1, y, Z0 + 68), (x1 - 1, y, Z0 + 172), 2.4)
    for (ya, za), (yb, zb) in (((y0 - 7, Z0 + 61), (y1 + 7, Z0 + 69)), ((y0 - 7, Z0 + 171), (y1 + 7, Z0 + 180)), ((y0 - 7, Z0 + 61), (y0 + 2, Z0 + 180)), ((y1 - 2, Z0 + 61), (y1 + 7, Z0 + 180))):
        box("board", (x1 - 2.4, ya, za), (10, 0, 0), (0, yb - ya, 0), (0, 0, zb - za), .8, .1, tint=(.7, .56, .46))
    piece("day_", [(x1 + 6, y0, Z0 + 68), (x1 + 6, y1, Z0 + 68), (x1 + 6, y1, Z0 + 172), (x1 + 6, y0, Z0 + 172)], [(3, 2, 1, 0)], vary=0)
    return x0, x1, top


def forge():
    """Hearth of stone at the left, its hood goes up through the roof."""
    c = wall(356, 900)
    x, y, z = c.x, BACK - 34, Z0
    lay = lambda a, b, z0, z1: ashlar("stone", a, b, z0, z1, 9, 15, 6, None, WARM, bevel=1.5)
    for a, b in around(x - 42, y - 26, x + 42, y + 30):
        lay(a, b, z, z + 34)
    flags("slab", lambda q, w: True, x - 42, y - 26, x + 42, y + 30, 13, PALE, z + 33, 0, 2)
    lathe_at = (x, y, z + 35)
    for i in range(90):
        a = polar(r(0, 360), r(0, 21))
        rock("ember" if i % 3 else "coal", (x + a.x, y + a.y * .7, z + 37 + r(0, 7) * (1 - a.length / 24)), (r(2, 3.6),) * 3, .6, .5, tint=(1, r(.6, 1), .6), smooth=False)
    # hood
    for i in range(4):
        t = i / 7
        q, w = 46 - 24 * t, 34 - 16 * t
        for a, b in around(x - q, y + 34 - 2 * w, x + q, y + 34)[:3]:
            ashlar("stone", a, b, z + 92 + i * 9, z + 101 + i * 9, 9, 14, 5, None, WARM, lean=2, bevel=1.4)
    core("dark", x - 24, y - 2, x + 24, y + 30, z + 92, z + 127)
    beam("beam", (x - 48, y - 36, z + 90), (x + 48, y - 36, z + 90), 4, tint=(.8, .7, .6))
    for s in (-1, 1):
        beam("beam", (x + s * 44, y - 34, z + 36), (x + s * 44, y - 34, z + 90), 3.2, tint=(.8, .7, .6))
    return V((x, y, z + 44))


def panel():
    """One plank for each row, on two battens; its frame."""
    a, b = wall(PANEL[0], PANEL[3], BACK - 7), wall(PANEL[2], PANEL[1], BACK - 7)
    h = (b.z - a.z) / ROWS
    core("dark", a.x + 1, BACK - 6, b.x - 1, BACK - 3, a.z + 1, b.z - 1)
    for i in range(ROWS):
        z = a.z + h * i
        box("plank_", (a.x, BACK - 7, z + .35), (0, 4, 0), (0, 0, h - .7), (b.x - a.x, 0, 0), 1.0, .15, tint=rnd.choice([(1, 1, 1), (.975, .97, .96), (1.015, 1.01, 1.0)]), vary=0)
    for z, s in ((a.z, -1), (b.z, 1)):
        beam("beam", (a.x - 4, BACK - 9, z + s * 2.6), (b.x + 4, BACK - 9, z + s * 2.6), 3.6, tint=(.62, .5, .42))
    for x, s in ((a.x, -1), (b.x, 1)):
        beam("beam", (x + s * 2.6, BACK - 9, a.z - 5), (x + s * 2.6, BACK - 9, b.z + 5), 3.6, tint=(.62, .5, .42))
        for z in (a.z - 2, b.z + 2):
            box("iron", (x - 8 + s * 2, BACK - 14.4, z - 3.4), (16, 0, 0), (0, 2, 0), (0, 0, 6.8), .8, .1, vary=0)
            for e in (-5, 5):
                rock("iron", (x + s * 2 + e, BACK - 15, z), (1.5, 1.2, 1.5), 1, 0, tint=(1.4, 1.4, 1.4), vary=0)


def bench():
    """Things of the trade: anvil, block, tools on the wall, a bench with vice and shavings at the right."""
    p = floor(236, 1026)
    x, y = p.x, p.y
    tube("bark", ((x, y, Z0), (x, y, Z0 + 21)), 14, 16, "cut")
    for z in (5, 16):
        tube("iron", [V((x, y, Z0 + z)) + polar(w * 20, 14.6) for w in range(19)], 1.1, 6, wobble=0)
    box("iron", (x - 9, y - 6, Z0 + 21), (18, 0, 0), (0, 12, 0), (0, 0, 7), 1.4, .1, vary=0)
    box("iron", (x - 6, y - 4.6, Z0 + 28), (12, 0, 0), (0, 9.2, 0), (0, 0, 5), 1, .1, vary=0)
    box("iron", (x - 15, y - 7, Z0 + 33), (30, 0, 0), (0, 14, 0), (0, 0, 9), 1.4, .1, vary=0, tint=(1.3, 1.3, 1.36))
    tube("iron", ((x + 14, y, Z0 + 38), (x + 33, y, Z0 + 40)), [4.6, 1], 10, vary=0, tint=(1.3, 1.3, 1.36))
    box("ember", (x - 13, y - 1.6, Z0 + 42), (26, 0, 0), (0, 3.4, 0), (0, 0, 2), .3, .1, vary=0)
    # bucket and coal
    q = floor(112, 1030)
    cask("board", "iron", q.x, q.y, 13, 21, Z0, lid=False, fill=("water", 0, 1) if False else None)
    with at(q.x, q.y, Z0):
        lathe("water", [(10.5, 17), (.1, 17)], 20, vary=0)
    # things that lie at the lower edge
    q = floor(1010, 1034)
    with at(q.x, q.y, Z0, 4):
        for k in range(3):
            planks("board", (-46, -9, k * 3), (92, 0, 0), (0, 18, 0), 2, 2.6, [(1, 1, 1), (1.1, 1.02, .9)], .6, 3, warp=.2)
        box("iron", (-10, -4, 10), (13, 0, 0), (0, 7, 0), (0, 0, 7), 1, .1, vary=0)
        tube("cut", ((2, 0, 13.4), (40, -4, 11)), 1.9, 8)
    q = floor(1330, 1030)
    crate("board", "beam", q.x, q.y, 34, 17, Z0, 8)
    with at(q.x, q.y, Z0 + 14):
        for i in range(6):
            w = i * 60
            tube("board", (polar(w, 6), polar(w + 20, 12) + UP * r(16, 26)), 1.4, 7, "cut")
    q = floor(1560, 1036)
    for i in range(5):
        tube("iron", ((q.x - 30 + i * 3, q.y - 6 + (i % 3) * 5, Z0 + 1.8 + (i // 3) * 3), (q.x + 36 + i * 2, q.y - 6 + (i % 3) * 5, Z0 + 1.8 + (i // 3) * 3)), 1.7, 8)
    q = floor(1760, 1026)
    basket("reed", "bark", q.x, q.y, 17, 17, Z0)
    heap("coal", q.x, q.y, 14, 8, 4, 40, Z0 + 14)
    for _ in range(70):                                   # shavings
        q = floor(r(300, 1800), r(975, 1070))
        w = r(0, 360)
        tube("cut", [q + polar(w + k * 60, 2.4 - k * .2, .8 + k * .3) for k in range(6)], .5, 4, vary=.2)


def rack():
    """A beam with hooks over the forge for the boards of the kinds."""
    a, b = wall(205, 214, BACK - 8), wall(512, 214, BACK - 8)
    beam("beam", a, b, 3.4, tint=(.7, .6, .5))
    for px in (262, 456):                                   # two battens the boards are nailed to
        box("board", wall(px, 612, BACK - 5), (8, 0, 0), (0, 3, 0), (0, 0, wall(px, 186, BACK - 5).z - wall(px, 612, BACK - 5).z), .8, .3, tint=(.62, .5, .42))


def window_left():
    pass


if __name__ == "__main__":
    a = sys.argv[sys.argv.index("--") + 1:]
    fresh()
    tribe(four.roman)
    kit.seed(3)
    material("plank_", [(188, 172, 138), (226, 214, 184), (242, 234, 210)], (.12, .12, .012), 6, (.22, .72), .3, .85, crevice=.35)
    material("oak_", [(74, 40, 18), (108, 62, 28), (140, 86, 42)], (.35, .35, .022), 7, (.25, .75), .5, .8, crevice=.5)
    material("day_", [(250, 244, 220), (255, 252, 236)], (.1, .1, .1), 1, glow=5, crevice=0)
    x0, x1, top = shell()
    fire_ = forge()
    panel()
    rack()
    bench()
    # tools on the wall between the forge and the board, and a shelf at the right
    flush(bpy.context.scene.collection)
    person("s3-roman-vehiclemaker", "work", 5, floor(164, 1036), 0, RED, 2.0)
    person("s4-roman-burner", "walk_plank", 4, floor(1190, 1046), 0, RED, 1.55)
    cam = bpy.data.cameras.new("cam")
    cam.type, cam.sensor_width, cam.lens, cam.clip_end = "PERSP", 36, 36 * C / (W / S), 4000
    cam.shift_x, cam.shift_y = (W / 2 - VX) / W, (VY - H / 2) / W
    o = bpy.data.objects.new("cam", cam)
    bpy.context.scene.collection.objects.link(o)
    o.location, o.rotation_euler = (0, -C, 0), (math.radians(90), 0, 0)
    bpy.context.scene.camera = o
    # day comes in from the open front, from the upper left; the fire adds its own
    light((.42, .86, -.16), 2.4, (1, .95, .86), .62, (.82, .87, 1.0), 12)
    lamp(fire_ + V((0, -14, 20)), 90000, (1, .42, .12), 14)
    lamp(fire_ + V((-60, -90, 30)), 40000, (1, .5, .2), 20)
    render(a[0], W, H, int(a[2]) if len(a) > 2 else 10, int(a[1]) if len(a) > 1 else 50)
