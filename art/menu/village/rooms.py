# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The rooms of the village, one for each kind of page: blender -b --python rooms.py -- NAME OUT.png [percent] [samples]
The middle of every room is quiet, because the page lies there; what the room tells is at the left, along the floor and, for
wide screens, at the right."""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from shell import *
from moves import stand

WAVE = lambda b: stand(b, handR=(1.6, -8.4, 8.6), elbowR=(0, -1, -.2), handL=(1.2, 6.4, -8.0))
POINT = lambda b: stand(b, handR=(9.0, -2.4, 3.4), handL=(1.2, 6.4, -8.0))
HOLD = lambda b: stand(b, handR=(7.0, -2.2, .4), handL=(7.0, 2.2, .4))
READ = lambda b: stand(b, handR=(6.0, -3.0, 1.6), handL=(6.0, 3.0, 1.6), nod=14)
SPY = lambda b: stand(b, handR=(8.4, -1.4, 6.6), handL=(5.2, 1.4, 6.0), lean=-2)


# ---- the toolmaker: options, presets, numbers, controls ----------------------------------------------------------------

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
    # and the chimney on it, up into the beams
    q, w = 32, 24
    for i in range(30):
        for a, b in around(x - q, y + 34 - 2 * w, x + q, y + 34)[:3]:
            ashlar("stone", a, b, z + 128 + i * 9, z + 137 + i * 9, 9, 14, 5, None, WARM, bevel=1.4)
    core("dark", x - 24, y - 6, x + 24, y + 30, z + 127, z + 128 + 30 * 9)
    beam("beam", (x - 48, y - 36, z + 90), (x + 48, y - 36, z + 90), 4, tint=(.8, .7, .6))
    for s in (-1, 1):
        beam("beam", (x + s * 44, y - 34, z + 36), (x + s * 44, y - 34, z + 90), 3.2, tint=(.8, .7, .6))
    return V((x, y, z + 44))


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


def toolmaker_room():
    outside()
    shell("lime")
    beams("oak_", roof="slate", tones=SLATES)
    fire_ = forge()
    beam("beam", wall(205, 214, BACK - 8), wall(512, 214, BACK - 8), 3.4, tint=(.7, .6, .5))
    bench()
    person("s3-roman-vehiclemaker", "work", 5, floor(164, 1036), 0, RED, 2.0)
    person("s4-roman-burner", "walk_plank", 4, floor(1190, 1046), 0, RED, 1.55)
    daylight()
    lamp(fire_ + V((0, -14, 20)), 90000, (1, .42, .12), 14)
    lamp(fire_ + V((-60, -90, 30)), 40000, (1, .5, .2), 20)


# ---- the harbour master: campaigns ---------------------------------------------------------------------------------------

def sea_view():
    """Water up to the horizon with a ship under sail, seen through a hole in the wall."""
    piece("water_", [(-3000, BACK + 60, Z0 - 60), (3000, BACK + 60, Z0 - 60), (3000, 4500, Z0 - 60), (-3000, 4500, Z0 - 60)], [(0, 1, 2, 3)], [V((1, 0, 0)), V((0, 1, 0)), V((0, 0, 1))], V((0, 0, 0)), vary=0)


def globe(p, q=17):
    """A globe on a turned foot."""
    with at(p.x, p.y, p.z):
        lathe("board", [(11, 0), (11, 2), (4, 4), (2.4, 9), (4, 12), (1.6, 15), (.1, 15)], 24, tint=(.8, .6, .5))
    mid = V((p.x, p.y, p.z + 17 + q))
    rock("paint_blue", mid, (q, q, q), 1, 0, vary=0)
    rng = random.Random(3)
    for _ in range(9):                                      # land
        d = V((rng.uniform(-1, 1), rng.uniform(-1, .1), rng.uniform(-.8, .9))).normalized()
        a = d.cross(UP).normalized()
        rock("paint_land", mid + d * q * .9, (q * rng.uniform(.2, .5), q * rng.uniform(.18, .36), q * .14), .9, .3, (a, a.cross(d), d), vary=.1)
    pts = [mid + V((math.cos(i / 24 * 6.283) * .5, 0, math.sin(i / 24 * 6.283))) * (q + 2.4) + V((math.cos(i / 24 * 6.283) * (q + 2.4) * .4, 0, 0)) for i in range(25)]
    tube("bronze", pts, .9, 6, wobble=0)


def chart(px0, py0, px1, py1, y):
    """A sea chart nailed to the wall: coasts, lines of the winds, a rose."""
    a, b = wall(px0, py1, y), wall(px1, py0, y)
    w, h = b.x - a.x, b.z - a.z
    box("paper_", (a.x, y - .8, a.z), (w, 0, 0), (0, .8, 0), (0, 0, h), .1, 0, vary=0)
    at_ = lambda u, t: V((a.x + u * w, y - 1.2, a.z + t * h))
    rng = random.Random(8)
    for cu, ct, s in ((.22, .7, .17), (.72, .32, .2), (.52, .82, .1), (.14, .2, .1), (.86, .8, .09)):
        pts = []
        for i in range(26):
            e = i / 25 * 6.283
            q = s * (.75 + .34 * math.sin(e * 3 + cu * 9) * rng.uniform(.6, 1) + .12 * math.sin(e * 7))
            pts.append(at_(cu + math.cos(e) * q, ct + math.sin(e) * q * w / h * .8))
        pts[-1] = pts[0]
        poly("paint_land", [q + V((0, .15, 0)) for q in pts[:-1]], vary=0, tint=(1.1, 1.1, .8))
        tube("ink_", pts, .45, 5, wobble=0)
    for i in range(8):
        e = i * math.pi / 8
        d = V((math.cos(e), 0, math.sin(e)))
        c = at_(.44, .42)
        tube("ink_", (c - d * h * .4, c + d * h * .4), .16, 4, wobble=0, vary=0)
    c = at_(.44, .42)
    for i in range(8):
        e = i * math.pi / 4
        q = h * (.12 if i % 2 else .2)
        poly("cloth", [c + V((math.cos(e + s) * z, -.4, math.sin(e + s) * z)) for s, z in ((-.3, q * .25), (0, q), (.3, q * .25))], tint=(.7, .1, .08) if i % 2 == 0 else (.12, .25, .5), vary=0)
    pts = [at_(u, .5 + .16 * math.sin(u * 7)) for u in (.3, .36, .42, .48, .54, .6)]
    for p0, p1 in zip(pts[::1], pts[1:]):
        tube("cloth", (p0, p0.lerp(p1, .6)), .6, 5, tint=(.75, .1, .08), vary=0)
    for x, z in ((0, 0), (w, 0), (0, h), (w, h)):
        rock("bronze", (a.x + x * .985 + w * .0075, y - 1.6, a.z + z * .975 + h * .0125), (1.5, 1, 1.5), 1, 0)


def harbour_room():
    outside(hills=False, sea=True, sand=lambda X, Y: np.ones(X.shape) * .9, tufts=0)
    material("water_", [(20, 92, 140), (44, 142, 180), (120, 206, 214)], (.012, .05, .05), 8, (.3, .72), .8, .25, crevice=0)
    material("paint_blue", [(30, 92, 146), (52, 128, 176)], (.1, .1, .1), 4, bump=.1, rough=.5, crevice=0)
    material("paint_land", [(120, 128, 60), (176, 164, 92)], (.1, .1, .1), 4, bump=.1, rough=.7, crevice=0)
    sea_view()
    shell("boards", "boards", hole=(92, 560, 500, 850), posts=(1770,), stones=PALE, tones=[(.8, .74, .68), (.88, .82, .74), (.72, .66, .6), (.84, .76, .68)])
    beams("oak_", tint=(.92, .98, 1.02), roof="slate", tones=SLATES)
    # a rope along the beam
    n = 60
    for k in range(3):
        tube("rope", [V((X0 - 28 + (X1 - X0 + 50) * i / (n * 4), -11 + math.cos(i * 1.2 + k * 2.094) * 1.5, ZB0 - 1 + math.sin(i * 1.2 + k * 2.094) * 1.5 - 4 * abs(math.sin(i / (n * 4) * math.pi * 5)))) for i in range(n * 4 + 1)], 1.4, 5, wobble=0)
    from scene import ship_at
    import ship as ship_
    q = wall(330, 760, 700)
    flush(bpy.context.scene.collection)
    big_ship(V((q.x, 700, Z0 - 56)), 158, 1.5)
    # the table with globe, chart and compasses
    a, b = floor(60, 1052), floor(560, 1052)
    z = table(a.x + 4, a.y, b.x, a.y + 46, 46)
    globe(V((a.x + 38, a.y + 22, z)), 19)
    p = V((a.x + 112, a.y + 21, z + .4))
    box("paper_", p + V((-34, -16, 0)), (74, 4, 0), (-3, 34, 0), (0, 0, .5), .1, 0, vary=0)
    for i in range(3):
        tube("ink_", [p + V((-26 + k * 8 + i * 2, -10 + i * 9 + math.sin(k * 1.7 + i) * 3, .8)) for k in range(8)], .4, 4, wobble=0)
    scroll(V((a.x + 88, a.y + 7, z + 3)), (1, .2, 0), 34, 3)
    scroll(V((a.x + 82, a.y + 38, z + 3)), (1, -.15, 0), 30, 2.6, (.1, .25, .6))
    tube("bronze", (V((a.x + 128, a.y + 20, z + 17)), V((a.x + 120, a.y + 16, z + 1))), .9, 6)
    tube("bronze", (V((a.x + 128, a.y + 20, z + 17)), V((a.x + 137, a.y + 18, z + 1))), .9, 6)
    # along the floor: coils of rope, chest, anchor
    q = floor(840, 1040)
    for k in range(4):
        tube("rope", [V((q.x, q.y, Z0 + 2.4 + k * 4.2)) + polar(i * 15, 19 - k * 1.2) for i in range(25)], 2.4, 7, wobble=.1)
    anchor(floor(1330, 1046))
    q = floor(1600, 1030)
    chest(q.x, q.y, 52, 26, 24)
    barrel(1772, 1026, 15, 34)
    lantern(wall(1812, 262, BACK - 14), 30000)
    person_("s3-roman-leader", "point", POINT, floor(452, 1068), 180, BLUE, 1.95)
    person("s4-roman-burner", "walk_coal", 3, floor(1120, 1044), 0, RED, 1.55)
    daylight()
    lamp(V((X0 + 90, BACK - 30, Z0 + 130)), 60000, (.75, .88, 1.0), 30)


def anchor(p, size=1.0):
    """An iron anchor that leans on nothing: it lies."""
    with at(p.x, p.y, Z0):
        c = lambda x, z: V((x * size, z * .12 * size, 3 + z * .16 * size))
        tube("iron", (c(-44, 4), c(30, 4)), 2.6 * size, 10)
        tube("iron", [V((-44 + 9 * math.cos(i * .524), 1 + 9 * math.sin(i * .524), 5)) for i in range(13)], 1.4, 7, wobble=0)
        tube("board", (V((-34, -26, 6)), V((-34, 28, 6))), 3, 9)
        pts = [V((30 - 20 * (1 - math.cos(e)) , 34 * math.sin(e), 5)) for e in [(-1.25 + 2.5 * i / 14) for i in range(15)]]
        tube("iron", pts, [1.6 + 1.6 * math.sin(math.pi * i / 14) for i in range(15)], 8, wobble=0)
        for s, q in ((-1, pts[0]), (1, pts[-1])):
            poly("iron", [q + V((-9, 0, 2)), q + V((5, s * 9, 2)), q + V((8, -s * 4, 2))])


def chest(x, y, w, d, h, tint=(.62, .46, .36), open_=False, z=None):
    """A chest with iron bands and a round lid."""
    z = Z0 if z is None else z
    with at(x, y, z):
        planks("board", (-w / 2, -d / 2, 0), (w, 0, 0), (0, d, 0), 3, 1, [tint])
        for i in range(3):
            box("board", (-w / 2, -d / 2, i * h / 3), (w, 0, 0), (0, d, 0), (0, 0, h / 3 - .4), .8, .15, tint=tint)
        n = 7
        if not open_:
            for i in range(n):
                a, b = math.pi * i / n, math.pi * (i + 1) / n
                p, q = V((0, -math.cos(a) * d / 2, h + math.sin(a) * d * .36)), V((0, -math.cos(b) * d / 2, h + math.sin(b) * d * .36))
                e = q - p
                box("board", p + V((-w / 2, 0, 0)), (w, 0, 0), e, V((0, -e.z, e.y)).normalized() * -1.6, .4, .1, tint=tint)
        for x_ in (-w * .36, w * .36 - 4):
            box("iron", (x_, -d / 2 - 1, 0), (4, 0, 0), (0, 2, 0), (0, 0, h), .4, .1, vary=0)
            if not open_:
                tube("iron", [V((x_ + 2, -math.cos(math.pi * i / 9) * (d / 2 + 1), h + math.sin(math.pi * i / 9) * (d * .36 + 1.2))) for i in range(10)], 1.5, 6, wobble=0)
        box("bronze", (-5, -d / 2 - 2, h - 6), (10, 0, 0), (0, 2, 0), (0, 0, 9), .8, .1, vary=0)


def big_ship(at_, heading, size):
    """The ship under full sail, seen from the side."""
    import ship
    from figure import V as V_

    def build_(s):
        a = ship.hull(s, -92, 92, 25, 14, (13, 12), ("r1", "r2"), ("rdeck", "rdeck2", "r1", "rdeck", "r2"), rail="r3", strakes=6)
        ship.shields(s, a, range(-46, 59, 17), ("team", "canvas"), 6.0)
        ship.mast(s, 0, 12, 122, "r3", 2.4, ((-66, 14, 34), (-66, -14, 34), (80, 0, 24)))
        ship.square_sail(s, 0, 40, 108, 46, ("canvas", "sail", "canvas", "sail", "canvas", "sail", "canvas"), belly=16, yaw=60, stripes=7)
        s.tube([V_(0, 0, 124), V_(12, 2, 125), V_(24, -1, 122), V_(36, 1, 123)], [(.5, 3.6), (.4, 3.2), (.4, 2.2), (.3, .3)], "team", 8, 4, side=V_(0, 1, 0))
    return custom("bigship", build_, at_, heading - 45, ship.LOOKS, RED, size)


# ---- the hall of the headquarters: free play, map, maps, starts, tribe ---------------------------------------------------------

def hanging(px, py, wide, high, color, sign=None, y=BACK - 7):
    """A long banner on the back wall; its upper middle at a pixel."""
    p = wall(px, py, y)
    w = wide / 2.457
    h = high / 2.457
    tube("beam", (p - V((w / 2 + 4, 0, 0)), p + V((w / 2 + 4, 0, 0))), 1.8, 8)
    for s in (-1, 1):
        rock("gilt", p + V((s * (w / 2 + 5), 0, 0)), (2.6, 2.6, 2.6), 1, 0, vary=0)
    n, m = 12, 14
    for tint, k, out in (((.95, .68, .16), 1.0, 0), (color, .84, -.7)):
        pts = []
        for j in range(m + 1):
            for i in range(n + 1):
                u, t = i / n, j / m
                cut = h * .10 * (1 - abs(2 * u - 1)) * t
                pts.append(p + V(((u - .5) * w * k, -1 + out + math.sin(u * 8 + t * 2) * 1.0 * (.3 + t), -(t * (h - (1 - k) * 12) - cut) - 1)))
        piece("cloth", pts, [(j * (n + 1) + i, (j + 1) * (n + 1) + i, (j + 1) * (n + 1) + i + 1, j * (n + 1) + i + 1) for j in range(m) for i in range(n)], tint=tint, vary=0, smooth=True)
    c = p + V((0, -3.4, -h * .42))
    q = w * .26
    if sign == "tower":
        for x, z, a_, b_ in ((-q, -q, 2 * q, 1.7 * q), (-q * 1.2, q * .5, q * .6, q * .7), (-q * .3, q * .5, q * .6, q * .7), (q * .6, q * .5, q * .6, q * .7)):
            box("gilt", c + V((x, 0, z)), (a_, 0, 0), (0, 1, 0), (0, 0, b_), .3, 0, vary=0)
    elif sign == "sun":
        lathe_disc(c, q * .7)
        for i in range(12):
            d = V((math.cos(i * math.pi / 6), 0, math.sin(i * math.pi / 6)))
            e = V((-d.z, 0, d.x))
            poly("gilt", [c + d * q * .85 + e * q * .16, c + d * q * .85 - e * q * .16, c + d * q * 1.4], vary=0)
    return p


def lathe_disc(c, q, mat="gilt"):
    n = 24
    poly(mat, [c + V((math.cos(-i * 2 * math.pi / n) * q, 0, math.sin(-i * 2 * math.pi / n) * q))for i in range(n)][::-1], vary=0)


def torch(px, py, y=BACK - 8, power=60000):
    """A torch in an iron ring on the wall."""
    p = wall(px, py, y)
    tube("bark", (p + V((0, 4, -18)), p + V((0, -5, 6))), [1.6, 2.6], 9, tint=(.8, .7, .6))
    # an iron plate on the wall, an arm, and a ring at its end
    box("iron", p + V((-5, 6.4, -20)), (10, 0, 0), (0, 1.6, 0), (0, 0, 24), .6, .1)
    tube("iron", (p + V((0, 7, -15)), p + V((0, -2, -5))), 1.3, 6, wobble=0)
    tube("iron", [p + V((0, 0, -4)) + polar(i * 30, 3.6) for i in range(13)], 1.2, 5, wobble=0)
    for i in range(5):
        w = i * 72
        q = p + V((math.cos(w) * 1.4, -5 + math.sin(w), 6))
        h = r(9, 15) * (1.3 if i == 0 else .8)
        with at(q.x, q.y, q.z):
            lathe("lamp", [(.1, 0), (2.7, 3), (2.3, h * .45), (1.1, h * .8), (.1, h)], 10, tint=(1, r(.5, .8), .3), vary=0)
    lamp(p + V((0, -16, 14)), power, (1, .55, .2), 7)


def hall_room():
    outside()
    shell("stone", "flags", posts=(), rail=0, tint=(1, 1, 1))
    beams("oak_", tint=(.86, .84, .82), roof="tile", tones=REDS)
    hanging(98, 210, 96, 420, (.66, .06, .05), "tower")
    hanging(1806, 190, 92, 520, (.66, .06, .05), "tower")
    torch(392, 640)                                        # (left of the boards of a page)
    # the map table with a little land on it
    a, b = floor(22, 1030), floor(512, 1030)
    c = V(((a.x + b.x) / 2 + 6, a.y + 34, Z0))
    with at(c.x, c.y, Z0):
        for s in (-1, 1):
            for e in (-1, 1):
                beam("beam", (s * 62, e * 20, 0), (s * 62, e * 20, 42), 5, tint=(.7, .6, .5))
        box("beam", (-72, -28, 36), (144, 0, 0), (0, 56, 0), (0, 0, 6), 1.5, .2, tint=(.75, .62, .5))
        box("velvet_", (-75, -31, 42), (150, 0, 0), (0, 62, 0), (0, 0, 1.4), .4, 0, vary=0)
        for i in range(24):                                 # the cloth hangs down in front
            x = -75 + 150 * i / 24
            box("velvet_", (x, -31.6 - math.sin(i * 1.3) * .8, 30), (150 / 24 + .2, 0, 0), (0, 1.2, 0), (0, 0, 13), .3, 0, vary=.05)
        tube("rope", [V((-75 + 150 * i / 40, -33, 30.5 - abs(math.sin(i / 40 * math.pi * 6)) * 1.6)) for i in range(41)], .9, 5, tint=(1.3, 1.0, .4))
    placed("land_table", little_land, V((c.x, c.y, Z0 + 43.4)))
    # who plans stands on a step behind it
    with at(c.x - 4, c.y + 46, Z0):
        planks("board", (-30, -13, 0), (60, 0, 0), (0, 26, 0), 3, 19, [(.62, .46, .36)])
    person_("s3-roman-leader", "point2", POINT, V((c.x - 4, c.y + 46, Z0 + 19)), 180, RED, 1.95)
    # what the start is about: goods for the first houses
    for px, py, kind in ((800, 1036, "boards"), (1010, 1040, "stones"), (1232, 1036, "sacks"), (1460, 1040, "crates")):
        p = floor(px, py)
        placed("pile-" + kind, stacks, p, 45, 1.35, kind, 0, 0)
    daylight()
    lamp(V((c.x, c.y - 40, Z0 + 110)), 50000, (1, .7, .4), 14)


def little_land():
    """A small world on a table: hills, a river, woods, two castles with flags."""
    w, d = 68, 25
    f = lambda x, y: 2 + 15 * math.exp(-((x + 40) ** 2 + (y - 12) ** 2) / 260) + 20 * math.exp(-((x - 30) ** 2 + (y - 16) ** 2) / 330) + 9 * math.exp(-((x - 58) ** 2 + (y + 2) ** 2) / 200) + noise.noise((x * .09, y * .09, 1)) * 3 - 5 * math.exp(-((x + 4 + y * .4) ** 2) / 60)
    n, m = 60, 24
    P = [V((-w + 2 * w * i / n, -d + 2 * d * j / m, f(-w + 2 * w * i / n, -d + 2 * d * j / m))) for j in range(m + 1) for i in range(n + 1)]
    kinds = {}
    for j in range(m):
        for i in range(n):
            q = (j * (n + 1) + i, j * (n + 1) + i + 1, (j + 1) * (n + 1) + i + 1, (j + 1) * (n + 1) + i)
            z = sum(P[k].z for k in q) / 4
            kinds.setdefault("sand" if z < 1 else "leaf" if z < 12 else "stone" if z < 17 else "lime", []).append(q)
    for k, fs in kinds.items():
        piece(k, P, fs, tint=(.85, .8, .6) if k == "leaf" else (1, 1, 1), vary=0, smooth=True)
    piece("water", [(-w, -d, .2), (w, -d, .2), (w, d, .2), (-w, d, .2)], [(0, 1, 2, 3)], vary=0)
    for (a, b) in around(-w, -d, w, d):
        beam("board", (*a, 1), (*b, 1), 3, tint=(.8, .65, .5))
    rng = random.Random(4)
    for _ in range(46):
        x, y = rng.uniform(-w + 5, w - 5), rng.uniform(-d + 4, d - 4)
        z = f(x, y)
        if 2 < z < 12 and abs(x - 14) > 9 and abs(x + 22) > 8:
            with at(x, y, z - .3, 0, rng.uniform(.13, .2)):
                fir(78, 24, 5)
    for x, y, c in ((14, -8, (.85, .08, .06)), (-22, -8, (.1, .25, .75))):
        with at(x, y, f(x, y) - 1, 0, .24):
            round_tower(0, 0, 16, 50, "tile" if c[0] > .5 else "slate", 26, REDS if c[0] > .5 else SLATES, False, rows=4)
            round_tower(44, 0, 16, 40, "tile" if c[0] > .5 else "slate", 26, REDS if c[0] > .5 else SLATES, False, rows=4)
            ashlar("stone", (0, 0), (44, 0), 0, 30, 8, 13, 4, None, WARM)
        for k, (dx, dy) in enumerate(((-9, -8), (3, -11), (15, -9))):
            p = V((x + dx, y + dy, f(x + dx, y + dy)))
            tube("beam", (p, p + UP * 11), .5, 5)
            piece("cloth", [p + UP * 11, p + UP * 6.6, p + UP * 7.4 + V((7, 0, 0)), p + UP * 10.4 + V((7, 0, 0))], [(0, 1, 2, 3)], tint=c, vary=0)


# ---- the armoury of the arena: ranked --------------------------------------------------------------------------------------

def sword(p, d=(0, 0, -1), long=44, hilt="bronze"):
    p, d = V(p), V(d).normalized()
    s = V((1, 0, 0)) if abs(d.x) < .7 else V((0, 0, 1))
    s = (s - d * s.dot(d)).normalized()
    pts = [p + s * 2.4, p + d * long * .82 + s * 1.9, p + d * long, p + d * long * .82 - s * 1.9, p - s * 2.4]
    o = V((0, -1.2, 0))
    k = 5
    piece("steel_", [q + o for q in pts] + pts, [tuple(range(k)), tuple(range(k, 2 * k))[::-1]] + [(j, j + k, (j + 1) % k + k, (j + 1) % k) for j in range(k)], vary=0)
    tube("steel_", (p + o * 1.3, p + d * long * .7 + o * 1.3), .5, 5, vary=0, tint=(.7, .7, .74))
    tube(hilt, (p - s * 7, p + s * 7), 1.6, 8, vary=0)
    tube("velvet_", (p, p - d * 9), 1.5, 8, vary=0)
    rock(hilt, p - d * 11, (2.6, 2.6, 2.6), 1, 0, vary=0)


def round_shield(c, q, a_, b_, tilt=0.0, parts=8):
    """A round shield in two colours with a boss and a rim, its face to us."""
    c = V(c)
    n = parts * 4
    for i in range(n):
        w0, w1 = 2 * math.pi * i / n, 2 * math.pi * (i + 1) / n
        k = (i * parts // n) % 2
        pts = [c + V((0, -5, 0))] + [c + V((math.cos(w) * q, -2.5 + 0 * w, math.sin(w) * q)) for w in (w0, w1)]
        piece("cloth", pts, [(0, 1, 2)], tint=a_ if k else b_, vary=0, smooth=False)
    tube("iron", [c + V((math.cos(i * math.pi / 18) * q, -2.6, math.sin(i * math.pi / 18) * q)) for i in range(37)], 1.7, 7, wobble=0)
    rock("bronze", c + V((0, -5.4, 0)), (q * .24, q * .18, q * .24), 1, 0, vary=0)
    for i in range(8):
        w = i * math.pi / 4 + .2
        rock("bronze", c + V((math.cos(w) * q * .82, -4, math.sin(w) * q * .82)), (1.1, 1, 1.1), 1, 0, vary=0)


def helmet(p, size=1.0, crest=(.72, .06, .05)):
    with at(p.x, p.y, p.z, 0, size):
        lathe("steel_", [(8.6, 0), (9.4, 1.4), (9.0, 6), (7.2, 11), (3.6, 14.4), (.1, 15.4)], 24, vary=0)
        tube("bronze", [polar(i * 20, 9.6, 1.4) for i in range(19)], 1.0, 6, wobble=0)
        for i in range(15):
            w = math.pi * (.12 + .76 * i / 14)
            v = V((0, math.cos(w) * 11.6, 3 + math.sin(w) * 12.8))
            blade("cloth", v, V((0, math.cos(w), math.sin(w))) * 7, 3.4, V((1, 0, 0)), 0, tint=crest, vary=.1)
        for s in (-1, 1):
            box("steel_", (s * 7.8 - 1, -6, -7), (2, 0, 0), (0, 6, 0), (0, 0, 8), .8, .1, vary=0)


def dummy(p):
    """A man of straw on a post, for practice."""
    with at(p.x, p.y, Z0):
        beam("beam", (0, 0, 0), (0, 0, 40), 4)
        for w in range(4):
            beam("beam", (0, 0, 2), polar(w * 90 + 45, 18, 1), 2.4)
        for i in range(260):
            a = polar(r(0, 360), r(5, 12))
            tube("straw", (a + UP * r(30, 36), a * r(.8, 1.1) + UP * r(52, 60)), .8, 4, tint=rnd.choice([(1, 1, 1), (.85, .75, .6)]))
        for z in (38, 50):
            tube("rope", [polar(i * 20, 12.6, z) for i in range(19)], 1.2, 6)
        tube("bark", ((-26, 0, 52), (26, 0, 52)), 2.4, 8)
        for i in range(90):
            x = r(-24, 24)
            tube("straw", ((x, r(-4, 4), 50 + r(-2, 2)), (x + (8 if x > 0 else -8), r(-4, 4), 53 + r(-3, 3))), .8, 4)
        rock("sack", (0, 0, 69), (9, 9, 10), 1, .06, vary=0)
        for s in (-1, 1):
            rock("dark", (s * 3.4, -8.6, 71), (1.2, .8, 1.6), 1, 0, vary=0)
        tube("dark", [(-4, -8.4, 65), (0, -9, 63.6), (4, -8.4, 65)], .6, 5, wobble=0)
        lathe("iron", [(12, 75), (10, 80), (.1, 84)], 20, vary=0)


def armoury_room():
    outside()
    material("steel_", [(120, 124, 134), (176, 182, 192), (226, 230, 236)], (.1, .1, .4), 5, (.25, .75), .1, .3, metal=.8, crevice=.15)
    shell("stone", "earth", posts=(), rail=0, stones=[(.96, .9, .8), (.84, .78, .7), (1.04, .96, .84), (.9, .8, .68)], high=10)
    beams("oak_", tint=(.8, .8, .82), roof="tile", tones=REDS)
    # a rack of swords and shields at the left
    for z in (650, 822):
        beam("beam", wall(66, z, BACK - 7), wall(520, z, BACK - 7), 3, tint=(.75, .62, .52))
    for i, px in enumerate((92, 134, 176, 438, 480)):
        sword(wall(px, 664, BACK - 13), long=60)
    round_shield(wall(305, 742, BACK - 10), 34, (.7, .07, .05), (.92, .86, .74))
    for i, px in enumerate((1800,)):
        round_shield(wall(px, 330, BACK - 10), 27, (.08, .2, .6), (.92, .86, .74))
        sword(wall(px, 430, BACK - 10), long=70)
        round_shield(wall(px, 720, BACK - 10), 27, (.1, .42, .16), (.92, .86, .74), parts=4)
    # bench with helmets
    a = floor(330, 1052)
    z = table(a.x - 4, a.y + 6, a.x + 92, a.y + 30, 24)
    helmet(V((a.x + 18, a.y + 18, z)), 1.5)
    helmet(V((a.x + 62, a.y + 18, z)), 1.5, (.1, .22, .6))
    person("s4-roman-pikeman3", "fight", 3, floor(150, 1040), 0, RED, 2.05)
    dummy(floor(1690, 1040))
    # the steps of the winners
    q = floor(1120, 1046)
    for x, h, c in ((-46, 17, (.75, .76, .8)), (0, 25, (.96, .72, .2)), (46, 11, (.72, .44, .24))):
        box("slab", (q.x + x - 23, q.y - 4, Z0), (45.6, 0, 0), (0, 34, 0), (0, 0, h), 1.6, .3, tint=(1.05, 1.02, .96))
        lathe_disc(V((q.x + x, q.y - 5.2, Z0 + h * .5)), min(6.4, h * .36))
    person_("s4-roman-burner", "win", lambda b: stand(b, handR=(2.0, -4.8, 11.0), handL=(2.0, 4.8, 11.0), elbowR=(0, -1, .2), elbowL=(0, 1, .2), nod=-8), V((q.x, q.y + 12, Z0 + 25)), 90, RED, 1.5)
    torch(430, 400)
    daylight()


# ---- the inn: people, online, seat -------------------------------------------------------------------------------------------

TABLE = dict(x0=392, x1=1884, y0=6.0, y1=46.0, high=38.0)          # the long table in front; the guests are sprites


def inn_room():
    outside()
    shell("lime", "boards", posts=(560, 1770), rail=206, tint=(.98, .84, .64))
    beams("oak_", tint=(1.06, .98, .9), roof="straw")
    # casks in a rack at the left, with taps
    for row, n in ((0, 3), (1, 2)):
        for i in range(n):
            c = wall(130 + i * 142 + row * 71, 912 - row * 122, BACK - 34)
            with at(c.x, c.y, 0):
                lying_cask("bark", "iron", 0, 0, 25, 60, c.z - 25, 0, end="board")
                tube("bronze", ((0, -31, c.z - 12), (0, -40, c.z - 12)), 1.7, 8, vary=0)
                tube("bronze", ((0, -38, c.z - 12), (0, -38, c.z - 17)), 1.2, 7, vary=0)
                box("bronze", (-3.4, -39, c.z - 9), (6.8, 0, 0), (0, 1.6, 0), (0, 0, 2.2), .4, 0, vary=0)
    a, b = wall(50, 975, BACK - 40), wall(545, 975, BACK - 40)
    beam("beam", a, b, 6, tint=(.7, .6, .5))
    # a shelf with mugs over it
    z = shelf(70, 500, 662)
    for i in range(9):
        p = wall(96 + i * 47, 662, BACK - 11)
        with at(p.x, p.y, z):
            m = "bronze" if i % 4 == 1 else "clay"
            lathe(m, [(4.4, 0), (5, 1), (4.4, 7), (5, 12), (4.4, 12), (3.8, 3), (.1, 3)], 18, tint=(1, .9, .8) if i % 2 else (.85, .8, .8))
            bent(m, V((4.6, 0, 3)), V((9.6, 0, 6)), V((4.6, 0, 10)), .9, 8)
    # the long table with a runner; places for twelve
    T = TABLE
    k = S * C / (C + (T["y0"] + T["y1"]) / 2)
    x0, x1 = (T["x0"] - VX) / k, (T["x1"] - VX) / k
    z = table(x0, T["y0"], x1, T["y1"], T["high"], tint=(.86, .68, .52), leg=5)
    box("cloth", (x0 + 6, 17, z), (x1 - x0 - 12, 0, 0), (0, 18, 0), (0, 0, .5), .1, 0, tint=(.62, .07, .05), vary=0)
    for e in (18.5, 33):
        box("cloth", (x0 + 6, e, z + .5), (x1 - x0 - 12, 0, 0), (0, 1.4, 0), (0, 0, .2), .05, 0, tint=(.95, .74, .3), vary=0)
    rng = random.Random(3)
    for i in range(12):
        x = x0 + (x1 - x0) * (i + .5) / 12
        with at(x + 13, 13, z):
            m = "clay" if i % 3 else "bronze"
            lathe(m, [(3.4, 0), (4, 1), (3.6, 6), (4, 10), (3.4, 10), (3, 8.6), (.1, 8.6)], 16)
            bent(m, V((3.6, 0, 2)), V((8, 0, 5)), V((3.6, 0, 8.4)), .8, 7)
        if i % 3 == 1:
            with at(x + 28, 25, z):
                lathe("board", [(7, 0), (12, 3), (12.4, 4), (.1, 2.4)], 22, tint=(.8, .66, .54))
                for q in range(7):
                    rock(rng.choice(["leaf", "cloth", "cloth"]), polar(q * 60, 5 if q else 0, 5 + (0 if q else 3)), (3.6, 3.6, 3.4), 1, .05, tint=rng.choice([(1.2, .16, .08), (1.1, .5, .1), (1.2, 1.1, .5)]), vary=0)
    for px in (700, 1560):
        lantern(V((wall(px, 300, 60).x, 60, ZB0 + 1)), 34000)
    person("s3-roman-servant", "walk_drink", 4, floor(250, 1050), 0, WHITE, 2.0)
    daylight()
    lamp(V((x0 + 40, 80, Z0 + 150)), 60000, (1, .6, .26), 18)


# ---- the storehouse: saves, result -----------------------------------------------------------------------------------------------

def store_room():
    outside()
    shell("boards", "boards", posts=(560, 1770), rail=206)
    beams("oak_", tint=(.95, .9, .84), roof="tile", tones=REDS)
    # shelves full of crates, each with a tag
    for py in (742, 912):
        z = shelf(52, 548, py, 44, 5)
        for i in range(4):
            p = wall(112 + i * 122, py, BACK - 23)
            if (i + (py > 800)) % 4 == 3:
                with at(p.x, p.y, z):
                    for q in ((-10, 0), (9, 3), (0, -6)):
                        sack(q[0], q[1], 9.5)
                continue
            crate("board", "beam", p.x, p.y, 40 - (i % 2) * 5, 34 - (i % 3) * 5, z, r(-4, 4), deep=30)
            box("paper_", (p.x - 7, p.y - 17.4, z + 9), (14, 0, 0), (0, .4, 0), (0, 0, 9), .1, 0, vary=0)
            tube("cloth", (V((p.x - 4, p.y - 18, z + 13)), V((p.x + 4, p.y - 18, z + 13))), .8, 5, tint=(.7, .1, .08), vary=0)
    # a hoist with a crate under the beam
    p = V((wall(1812, 300, 70).x, 70, ZB0 + 4))
    for i in range(2):
        tube("rope", (p + V((i * 5 - 2.5, 0, 0)), p + V((i * 5 - 2.5, 0, -70))), .9, 6)
    wheel("board", "iron", p + V((0, 0, -4)), (0, 1, 0), 8, 1.6, 5, 2)
    for px, py, kind, k in ((726, 1040, "sacks", 1.7), (1000, 1038, "casks", 1.35), (1300, 1040, "crates", 1.5), (1590, 1036, "boards", 1.6)):
        placed("pile-" + kind, stacks, floor(px, py), 45, k, kind, 0, 0)
    q = floor(1780, 1036)
    chest(q.x, q.y, 52, 28, 24)
    flush(bpy.context.scene.collection)
    person_("s4-roman-grower", "read", READ, floor(446, 1046), 160, RED, 2.0)
    g = floor(446, 1046)
    box("paper_", (g.x - 23.5, g.y - 9, Z0 + 53), (4, -5, 0), (-3.5, 0, 8), (.4, .3, .1), .1, 0, vary=0)
    person("s4-roman-burner", "walk_coal", 3, floor(180, 1052), 0, RED, 2.0)
    lantern(V((wall(560, 300, 60).x, 60, ZB0 + 1)), 30000)
    daylight()


# ---- the lookout's room: replays ----------------------------------------------------------------------------------------------------

def spyglass(p, size=1.0):
    """A long spyglass of brass on three legs; it looks to the left and a little up."""
    top = V((p.x, p.y, Z0 + 54 * size))
    for w in (80, 200, 320):
        e = polar(w, 22 * size)
        tube("board", (top - UP * 3, V((p.x + e.x, p.y + e.y * .6, Z0))), [1.8, 1.3], 8, tint=(.8, .62, .48))
    rock("bronze", top - UP * 2, (4, 4, 4), 1, 0, vary=0)
    d = V((-.95, .1, .30)).normalized()
    c = top + UP * 4
    for a, b, q in ((-34, -6, 3.2), (-10, 18, 4.4), (14, 46, 5.8)):
        tube("bronze", (c + d * a * size, c + d * b * size), q * size, 18, "dark", 0, vary=0)
    for a, q in ((-34, 4.2), (-7, 5.0), (17, 6.4), (45, 7.0)):
        tube("gilt", (c + d * a * size, c + d * (a + 2.4) * size), q * size, 18, "dark", 0, vary=0)


def hourglass(p, k=1.0):
    with at(p.x, p.y, p.z, 0, k):
        for z in (0, 47):
            lathe("board", [(16, z), (17, z + 1.4), (16, z + 3), (.1, z + 3)], 26, tint=(.7, .5, .4))
            lathe("board", [(16, z), (.1, z)], 26, tint=(.7, .5, .4))
        for w in range(4):
            tube("bronze", (polar(w * 90 + 45, 13.6, 2), polar(w * 90 + 45, 13.6, 48)), 1.1, 8, wobble=0)
        lathe("glass_", [(10.6, 3.4), (11, 10), (8, 19), (1.6, 25), (8, 31), (11, 40), (10.6, 46.6)], 26, vary=0)
        lathe("sand", [(9.8, 3.6), (9.4, 6), (3, 12), (.1, 14)], 22, vary=0)
        lathe("sand", [(1.2, 26), (6.6, 31.4), (9, 36), (.1, 35)], 22, vary=0)
        tube("sand", ((0, 0, 13), (0, 0, 27)), .4, 5, wobble=0)


def tower_room():
    outside()
    material("glass_", [(196, 220, 224), (226, 240, 242)], (.1, .1, .1), 2, rough=.1, crevice=0, bump=0)
    shell("stone", "boards", hole=(78, 610, 520, 852), posts=(), rail=0, stones=PALE, window=(BACK - 126, BACK - 60))
    beams("oak_", tint=(1, .94, .86), roof="straw")
    g = bpy.data.materials.get("glass_")
    spyglass(floor(300, 1046), 1.35)
    p = floor(472, 1046)
    person_("s4-roman-burner", "spy", SPY, p, 180, RED, 2.05)
    # the hourglass, books of what happened, rolled pictures
    q = floor(1700, 1030)
    z = table(q.x - 46, q.y - 4, q.x + 48, q.y + 30, 30)
    hourglass(V((q.x + 22, q.y + 12, z)), .92)
    for i, (w, c) in enumerate(((34, (.5, .08, .07)), (30, (.1, .24, .5)), (32, (.12, .36, .2)))):
        book(V((q.x - 24, q.y + 12, z + i * 7)), w, 24, 6.6, c, r(-8, 8))
    q = floor(800, 1040)
    basket("reed", "bark", q.x, q.y, 20, 22, Z0)
    for i in range(9):
        w = polar(i * 40, r(3, 11))
        scroll(V((q.x, q.y, Z0 + 28)) + w, V((w.x * .03, w.y * .02, 1)), r(34, 44), 2.5, rnd.choice([(.7, .1, .08), (.1, .25, .6), (.1, .45, .2)]))
    q = floor(1240, 1046)
    for i in range(5):
        scroll(V((q.x - 30 + i * 14, q.y + r(-6, 8), Z0 + 3)), (r(-.5, .5), 1, 0) if i % 2 else (1, r(-.4, .4), 0), 36, 2.8, rnd.choice([(.7, .1, .08), (.1, .25, .6)]))
    daylight()
    lamp(V((X0 + 100, BACK - 20, Z0 + 130)), 50000, (.8, .9, 1.0), 30)


def book(p, w, d, h, color, turn=0):
    with at(p.x, p.y, p.z, turn):
        box("cloth", (-w / 2, -d / 2, 0), (w, 0, 0), (0, d, 0), (0, 0, 1), .3, 0, tint=color, vary=0)
        box("cloth", (-w / 2, -d / 2, h - 1), (w, 0, 0), (0, d, 0), (0, 0, 1), .3, 0, tint=color, vary=0)
        box("cloth", (-w / 2, d / 2 - 1.4, 0), (w, 0, 0), (0, 1.6, 0), (0, 0, h), .5, 0, tint=color, vary=0)
        box("paper_", (-w / 2 + 1, -d / 2 + 1, .9), (w - 2, 0, 0), (0, d - 2, 0), (0, 0, h - 1.8), .1, 0, vary=0)


# ---- the surveyor's terrace: editor, new map, generator ----------------------------------------------------------------------------------

def meadow(road=None, clear=None, tufts=330, **k):
    """Rooms without walls: the land comes up to us."""
    return outside(-420, tufts=tufts, road=road, clear=clear, **k)


def arbour(tint=(1, 1, 1), vines=True, posts=(40, 1880), mat="oak_"):
    """Posts and the beam; leaves climb over them."""
    beams(mat, tint=tint, roof="", x0=wall(-60, 0, 0).x, x1=X1 + 14)
    for px in posts:
        x = wall(px, 0, 0).x
        beam("oak_", (x, 4, Z0), (x, 4, ZB0 + 2), 9, tint=tint)
        beam("oak_", (x + (28 if px < 900 else -28), 4, ZB0 + 1), (x, 4, ZB0 - 30), 4.4, tint=tint)
        for k in range(5):
            rock("stone", V((x, 4, Z0)) + polar(k * 72, 9), (7, 6, 5), .75, .3, tint=rnd.choice(PALE))
    if vines:
        rng = random.Random(6)
        pts = []
        for i in range(150):
            x = rng.uniform(wall(-60, 0, 0).x, X1 + 14)
            pts += [V((x + rng.gauss(0, 5), -9 + rng.uniform(-3, 3), ZB1 + rng.uniform(-3, 13))) for _ in range(9)]
        for px in posts:
            x = wall(px, 0, 0).x
            for i in range(46):
                z = rng.uniform(ZB0 - 130, ZB0)
                pts += [V((x + rng.gauss(0, 5.5), -3 + rng.uniform(-4, 2), z + rng.uniform(-4, 4))) for _ in range(5)]
        leaves("leaf", pts, 5.4, [(1, 1, 1), (.85, .95, .8), (1.15, 1.1, .8), (.75, .85, .7)], (-.2, -.9, .4))


def theodolite(p):
    top = V((p.x, p.y, Z0 + 58))
    for w in (90, 210, 330):
        e = polar(w, 24)
        tube("board", (top, V((p.x + e.x, p.y + e.y * .6, Z0))), [2, 1.4], 8, tint=(.85, .66, .5))
    lathe_ = lambda z, q: tube("bronze", [top + UP * z + polar(i * 20, q) for i in range(19)], .8, 6, wobble=0)
    with at(top.x, top.y, top.z):
        lathe("bronze", [(7, 0), (8, 1), (7.4, 3), (2, 4), (2, 8), (.1, 8)], 24, vary=0)
    lathe_(3, 8.6)
    c = top + UP * 12
    tube("bronze", (c + V((-13, 0, -1)), c + V((13, 0, 2))), [2.6, 3.6], 14, "dark", 0, vary=0)
    tube("gilt", [c + V((math.cos(i * math.pi / 12) * 7, -3.6, math.sin(i * math.pi / 12) * 7)) for i in range(25)], .7, 6, wobble=0)


def stake(p, color, high=46):
    tube("beam", (p, p + UP * high), [1.7, 1.3], 7)
    n = 8
    for k in range(4):
        tube("cloth", (p + UP * (6 + k * 9), p + UP * (10.5 + k * 9)), 1.95, 8, tint=(.8, .1, .08), vary=0)
    pts = [p + UP * (high - 1 - j * 15 + (0 if j == 0 else 2 * i / n)) + V((1 + i / n * 24 , math.sin(i * .9) * 1.4, -i / n * 3)) for j in (0, 1) for i in range(n + 1)]
    piece("cloth", pts, [(i, i + 1, n + 1 + i + 1, n + 1 + i) for i in range(n)], tint=color, vary=0, smooth=True)


def terrace_room():
    worn = lambda X, Y: 1 - smooth(.7, 1.1, np.hypot((X - 60) / 420, (Y - 60) / 90))
    p_ = meadow(road=worn, seed_=12)
    arbour()
    flush(bpy.context.scene.collection)
    q = floor(300, 1000)
    with at(q.x, q.y, Z0):
        box("slab", (-78, -24, 0), (156, 0, 0), (0, 52, 0), (0, 0, 6), 1.4, .4)
        for s in (-1, 1):
            ashlar("stone", (s * 50 - 12, -18), (s * 50 + 12, -18), 6, 34, 9, 15, 34, None, WARM, bevel=1.4)
        box("slab", (-80, -31, 34), (160, 0, 0), (0, 62, 0), (0, 0, 6), 1.6, .3, tint=(1.05, 1.02, .95))
    placed("land_table", little_land, V((q.x, q.y, Z0 + 41)))
    person_("s3-roman-gardener", "reach", lambda b: stand(b, handR=(7.6, -2.6, 2.8), handL=(3.6, 3.6, -5.4), lean=4), floor(76, 1050), 12, GREEN, 2.0)
    theodolite(floor(640, 1040))
    person_("s4-roman-grower", "aim", SPY, floor(720, 1048), 180, RED, 1.95)
    for px, py, c in ((1010, 1010, (.8, .1, .08)), (1250, 1030, (.1, .25, .7)), (1816, 1000, (.95, .7, .1))):
        stake(floor(px, py), c)
    q = floor(1540, 1036)
    wheelbarrow(q)
    placed("crate_firs", crate_of_firs, floor(1090, 1048), 0, 1.5)
    daylight(False)


def crate_of_firs():
    crate("board", "beam", 0, 0, 34, 15, 0, 6)
    for i in range(6):
        with at(-11 + (i % 3) * 11, -5 + (i // 3) * 10, 11, 0, .3):
            fir(78, 24, 7)


def wheelbarrow(q):
    with at(q.x, q.y, Z0):
        planks("board", (-24, -13, 12), (44, 0, 5), (0, 26, 0), 4, 2, OCHRES)
        for s in (-1, 1):
            box("board", (-24, s * 13 - 1, 12), (44, 0, 5), (0, 2, 0), (-3, 0, 13), .6, .2, tint=(.95, .85, .75))
            tube("beam", ((-34, s * 5, 8), (46, s * 15, 22)), 1.9, 8)
            tube("beam", ((18, s * 13, 14), (20, s * 14, 0)), 1.7, 7)
        box("board", (-24, -13, 12), (0, 26, 0), (2, 0, 0), (-3, 0, 14), .6, .2)
        wheel("board", "iron", V((-33, 0, 9)), (0, 1, 0), 9, 1.7, 6, 3)
        heap("earth", -3, 0, 15, 12, 5, 70, 16, stretch=(1.2, .7))
        tube("board", ((4, 2, 20), (20, 4, 58)), 1.4, 8)


# ---- the map seller: library ---------------------------------------------------------------------------------------------------------

def stall_room():
    worn = lambda X, Y: np.maximum(1 - smooth(.7, 1.1, np.hypot((X + 30) / 470, (Y - 40) / 80)), 0)
    meadow(road=worn)
    arbour(tint=(1.05, .9, .74), vines=False)
    n = 34                                                  # the awning hangs over the beam
    x0, x1 = wall(-60, 0, 0).x, X1 + 14
    for i in range(n):
        a, b = x0 + (x1 - x0) * i / n, x0 + (x1 - x0) * (i + 1) / n
        c = (.10, .32, .62) if i % 2 else (.96, .92, .84)
        m = (a + b) / 2
        pts = [V((a, 6, ZB1 + 30)), V((b, 6, ZB1 + 30)), V((b, -14, ZB1 + 2)), V((a, -14, ZB1 + 2))]
        piece("cloth", pts, [(3, 2, 1, 0)], tint=c, vary=0)
        pts = [V((a, -14, ZB1 + 2)), V((b, -14, ZB1 + 2)), V((b, -14.4, ZB1 - 5)), V((m + (b - a) * .3, -14.4, ZB1 - 9)), V((m, -14.4, ZB1 - 10.4)), V((m - (b - a) * .3, -14.4, ZB1 - 9)), V((a, -14.4, ZB1 - 5))]
        piece("cloth", pts, [tuple(range(7))[::-1]], tint=c, vary=0)
    # a rack with rolled maps
    a, b = floor(60, 1010), floor(500, 1010)
    w = b.x - a.x
    for z in range(4):
        box("board", (a.x, a.y, Z0 + 6 + z * 26), (w, 0, 0), (0, 30, 0), (0, 0, 2.6), .5, .2, tint=(.72, .56, .44))
    for i in range(6):
        box("board", (a.x + w * i / 5 - 1.3, a.y, Z0), (2.6, 0, 0), (0, 30, 0), (0, 0, 90), .5, .2, tint=(.66, .5, .4))
    box("board", (a.x, a.y + 29, Z0), (w, 0, 0), (0, 2, 0), (0, 0, 86), .3, .1, tint=(.45, .34, .28))
    rng = random.Random(9)
    for z in range(3):
        for i in range(5):
            for k in range(rng.choice((4, 5, 6))):
                x = a.x + w * (i + .5) / 5 + (k % 3 - 1) * 7.6 + (k // 3) * 3.8
                p = V((x, a.y + 12, Z0 + 12 + z * 26 + (k // 3) * 6.2))
                scroll(p, (0, 1, 0), 30, 3.3, rng.choice([(.7, .1, .08), (.1, .25, .6), (.1, .45, .2), (.9, .65, .1)]))
                tube("cloth", (p + V((0, -15.4, 0)), p + V((0, -14, 0))), 3.5, 14, tint=rng.choice([(.7, .1, .08), (.1, .25, .6), (.1, .45, .2), (.9, .65, .1)]), vary=0)
                rock("ink_", p + V((0, -15.6, 0)), (1.4, .4, 1.4), 1, 0, vary=0)
    flush(bpy.context.scene.collection)
    person_("s3-asian-servant", "offer", HOLD, floor(432, 1062), 150, GREEN, 2.0)
    g = floor(432, 1062)
    scroll(V((g.x - 13, g.y - 14, Z0 + 50)), (1, .2, 0), 34, 3)
    from scene import cart_at
    cart_at(floor(1660, 1034) + UP * 0, 180 - 45, BLUE, "asian", 1.6)
    q = floor(1000, 1044)
    cask("bark", "iron", q.x, q.y, 15, 30, Z0, lid=False)
    for i in range(10):
        w = polar(i * 36, r(3, 9))
        scroll(V((q.x, q.y, Z0 + 32)) + w, V((w.x * .03, w.y * .02, 1)), r(36, 48), 2.6, rnd.choice([(.7, .1, .08), (.1, .25, .6), (.1, .45, .2)]))
    q = floor(1230, 1046)
    chest(q.x, q.y, 50, 26, 22)
    daylight(False)


# ---- the laboratory: minds, mind ---------------------------------------------------------------------------------------------------------

def gear(c, q, teeth, mat="bronze", thick=4):
    """A cog wheel on the wall, its face to us."""
    c = V(c)
    n = teeth * 4
    ring_ = []
    for i in range(n):
        w = 2 * math.pi * i / n
        k = q * (1.0 if i % 4 in (0, 1) else .84)
        ring_.append(V((math.cos(w) * k, 0, math.sin(w) * k)))
    for i in range(n):
        a, b = ring_[i], ring_[(i + 1) % n]
        ia, ib = a.normalized() * q * .62, b.normalized() * q * .62
        f = [a, b, ib, ia]
        o = V((0, -thick, 0))
        piece(mat, [c + v + o for v in f] + [c + v for v in f], [(3, 2, 1, 0), (0, 1, 5, 4), (2, 3, 7, 6)], vary=0)
    for i in range(5):
        d = V((math.cos(i * 1.2566), 0, math.sin(i * 1.2566)))
        tube(mat, (c - V((0, thick * .6, 0)) + d * q * .1, c - V((0, thick * .6, 0)) + d * q * .66), q * .06, 7, vary=0)
    tube(mat, (c, c + V((0, -thick * 1.6, 0))), q * .16, 14, "dark", 0, vary=0)


def lab_room():
    outside()
    shell("stone", "flags", posts=(), rail=0, stones=[(.86, .88, .96), (.76, .78, .86), (.94, .94, 1.0), (.82, .8, .88)])
    beams("oak_", tint=(.78, .74, .82), roof="slate", tones=SLATES)
    # shelves with bottles
    rng = random.Random(5)
    for py in (668, 762):
        z = shelf(56, 330, py, 26)
        for i in range(6):
            p = wall(84 + i * 43, py, BACK - 13)
            c = rng.choice([(.1, .8, .35), (.75, .15, .75), (.15, .45, .95), (.95, .55, .08), (.9, .12, .12)])
            if rng.random() < .7:
                flask(p.x, p.y, rng.uniform(5, 7), z, c, neck=.8)
            else:
                jar("clay", p.x, p.y, 6, 15, z)
    # cog wheels on the wall
    for (px, py, q, n) in ((1808, 330, 28, 14), (1786, 452, 21, 10), (1830, 540, 16, 9)):
        gear(wall(px, py, BACK - 6), q, n)
    # the kettle over the fire
    c = floor(180, 1030)
    with at(c.x, c.y, Z0):
        for i in range(10):
            a = polar(i * 36, 20, 2)
            rock("stone", a, (6.4, 6, 5), .75, .3, tint=rnd.choice(PALE))
        for i in range(30):
            rock("ember", polar(r(0, 360), r(0, 14), 3 + r(0, 3)), (3, 3, 2.4), .7, .3, tint=(1, r(.6, 1), .6))
        lathe("iron", [(.1, 12), (12, 13), (20, 22), (21, 31), (17, 40), (18.6, 43), (15, 43), (.1, 37)], 30, vary=0, tint=(.7, .7, .74))
        lathe("glass", [(15, 40.6), (.1, 41)], 26, tint=(.2, .95, .4), vary=0)
        for i in range(9):
            rock("glass", polar(r(0, 360), r(0, 11), 41.4), (r(1.4, 3),) * 3, 1, 0, tint=(.4, 1.1, .5), vary=0)
        for w in (90, 210, 330):
            tube("iron", (polar(w, 21, 0), polar(w, 14, 20)), 1.7, 7)
    lamp(V((c.x, c.y - 6, Z0 + 58)), 34000, (.3, 1, .45), 12)
    lamp(V((c.x, c.y - 24, Z0 + 10)), 22000, (1, .5, .15), 8)
    flush(bpy.context.scene.collection)
    person("s4-roman-alchemist", "mix", 6, floor(330, 1046), 180, BLUE, 2.05)
    placed("automaton", automaton, floor(506, 1040), 100, 1.5)
    # the next one is being built
    q = floor(1500, 1030)
    z = table(q.x - 66, q.y - 6, q.x + 66, q.y + 30, 32)
    flush(bpy.context.scene.collection)
    with at(q.x - 34, q.y + 12, z):
        rock("cut", (0, 0, 11), (11, 11, 11.4), .92, .04, vary=0)
        for s in (-1, 1):
            rock("gilt", (s * 4.4, -9.6, 13), (2.4, 1.6, 2.4), 1, 0, vary=0)
            rock("dark", (s * 4.4, -11, 13), (1.1, .8, 1.1), 1, 0, vary=0)
        lathe("iron", [(12.4, 15), (11.4, 19), (7, 24), (.1, 26)], 22, vary=0)
    for x, h in ((6, 8), (26, 5), (44, 6)):
        lathe_wheel(V((q.x + x, q.y + 10, z)), h)
    q = floor(1000, 1040)
    for i in range(3):
        book(V((q.x, q.y + 6, Z0 + i * 9)), 44 - i * 4, 32, 8.6, ((.35, .1, .4), (.1, .3, .3), (.5, .2, .06))[i], (-6, 9, -3)[i])
    q = floor(1230, 1046)
    basket("reed", "bark", q.x, q.y, 18, 17, Z0)
    for i in range(7):
        w = polar(i * 51, r(2, 9))
        gear_flat(V((q.x + w.x, q.y + w.y * .6, Z0 + 18 + r(0, 5))), r(5, 9))
    person("s3-roman-ammoman", "take", 3, floor(1740, 1046), 180, RED, 1.95)
    daylight()


def lathe_wheel(p, q):
    gear(V((p.x, p.y, p.z + q)), q, 9, thick=3)


def gear_flat(c, q):
    gear(c, q, 9, rnd.choice(["bronze", "iron", "gilt"]), 2.4)


# ---- the treasury: honours -----------------------------------------------------------------------------------------------------------------

def coins(x, y, radius, high, count, z=None):
    z = Z0 if z is None else z
    for i in range(count):
        a, q = r(0, 6.283), math.sqrt(rnd.random())
        p = V((x + math.cos(a) * q * radius, y + math.sin(a) * q * radius * .7, z + high * (1 - q ** 1.6) * r(.75, 1) + .8))
        n = V((r(-.6, .6), r(-.8, .3), 1)).normalized()
        u = n.cross(V((1, 0, 0))).normalized()
        tube("gilt", (p - n * .45, p + n * .45), 3.0, 10, "gilt", 0, vary=.1)


def treasury_room():
    outside()
    shell("stone", "flags", posts=(), rail=0, stones=[(.92, .84, .74), (.8, .74, .66), (1.0, .92, .8), (.86, .8, .72)], high=12)
    beams("slab", tint=(1.0, .94, .84), roof="slate", tones=SLATES)
    torch(440, 600)
    torch(1812, 420)
    from crowd import cup
    # the golden settler who holds the cup
    c = floor(300, 1010)
    for i, q in enumerate((46, 37, 29)):
        box("slab", (c.x - q, c.y - q * .5 + 6, Z0 + i * 9), (2 * q, 0, 0), (0, q, 0), (0, 0, 8.8), 1.5, .2, tint=(1.12, 1.08, 1.0), vary=.06)
    flush(bpy.context.scene.collection)
    up_ = lambda b: stand(b, handR=(2.0, -4.8, 11.0), handL=(2.0, 4.8, 11.0), elbowR=(0, -1, .2), elbowL=(0, 1, .2), nod=-14)
    o = V((c.x, c.y + 6, Z0 + 27))
    person_("s4-roman-burner", "victor", up_, o, 90, RED, 2.3, looks=dict(color=(236, 172, 44), shine=.7, rough=.28, vary=.05))
    placed("cup", cup, o + UP * 90, 0, 1.9)
    # chests, heaps of gold, cups on pillars
    q = floor(120, 1052)
    chest(q.x, q.y, 58, 28, 22, open_=True)
    coins(q.x, q.y, 24, 12, 200, Z0 + 18)
    q = floor(470, 1056)
    coins(q.x, q.y, 34, 18, 300)
    for px, k, m in ((780, 1.0, "gilt"), (1000, .8, "steel"), (1700, 1.0, "gilt")):
        q = floor(px, 1034)
        with at(q.x, q.y, Z0):
            for a_, b_, w in ((0, 4, 15), (4, 7, 12.6), (7, 27, 10), (27, 30, 12.6), (30, 34, 15)):
                lathe("slab", [(w, a_), (w, b_), (.1, b_)], 28, tint=(1.1, 1.06, .98), vary=.04)
        placed("cup", cup, V((q.x, q.y, Z0 + 34)), 0, 1.5 * k)
    q = floor(1330, 1048)
    chest(q.x, q.y, 58, 28, 24)
    coins(q.x + 52, q.y, 20, 7, 90)
    flush(bpy.context.scene.collection)
    person("s4-roman-pikeman3", "walk", 0, floor(1812, 1046), 150, RED, 2.0)
    daylight()
    lamp(V((c.x, c.y - 60, Z0 + 90)), 60000, (1, .74, .4), 18)


# ---- the rose garden: thanks -------------------------------------------------------------------------------------------------------------------

def rose_bush(p, q=24, tints=((.95, .12, .16), (1, .5, .6), (1, .92, .86)), seed_=1):
    rng = random.Random(seed_)
    pts = []
    for _ in range(int(q * q * 1.1)):
        a, e = rng.uniform(0, 6.283), rng.uniform(0, 1.5)
        d = V((math.cos(a) * math.cos(e), math.sin(a) * math.cos(e), math.sin(e)))
        pts.append(V((p.x, p.y, p.z + q * .3)) + V((d.x * q, d.y * q * .8, d.z * q * .85)) * rng.uniform(.7, 1.04))
    leaves("leaf", pts, 4.2, [(1, 1, 1), (.8, .92, .8), (1.15, 1.1, .8)], (-.2, -.8, .5))
    rock("leaf", (p.x, p.y, p.z + q * .4), (q * .8, q * .64, q * .72), 1, .2, tint=(.4, .46, .4))
    c = rng.choice(tints)
    for v in rng.sample(pts, int(q * 1.1)):
        d = (v - V((p.x, p.y, p.z + q * .3))).normalized()
        if d.y > .35:
            continue
        u = d.cross(UP).normalized()
        for k in range(3):
            rock("cloth", v + d * (1 + k * 1.1), (3.6 - k * .9, 1.7, 3.6 - k * .9), 1, .12, (u, d, u.cross(d)), tint=mix(c, (1, 1, 1), k * .1), vary=.1)


def garden_room():
    path = lambda X, Y: 1 - smooth(.8, 1.1, np.abs(Y - 62 - 18 * np.sin(X / 130)) / 34)
    meadow(road=path, clear=None, seed_=8, trees=18)
    arbour(tint=(1.5, 1.4, 1.3), vines=True)
    rng = random.Random(4)
    for i in range(26):                                     # roses climb on the beam and the posts
        x = rng.uniform(wall(-40, 0, 0).x, X1)
        c = rng.choice([(.95, .12, .16), (1, .5, .6), (1, .92, .86)])
        for k in range(3):
            rock("cloth", V((x + rng.gauss(0, 7), -14, ZB1 + rng.uniform(-6, 8))), (4, 2.4, 4), 1, .12, tint=c, vary=.1)
    for i, (px, py, q) in enumerate(((60, 985, 34), (190, 960, 30), (420, 965, 32), (540, 990, 26), (1760, 975, 30), (1850, 1000, 26), (1990, 960, 34), (2140, 980, 28), (2300, 965, 34), (700, 950, 20), (1560, 955, 20))):
        rose_bush(floor(px, py), q, seed_=i + 1)
    # a bench of stone and the plate with the names
    q = floor(300, 1040)
    for s in (-1, 1):
        box("slab", (q.x + s * 34 - 6, q.y - 6, Z0), (12, 0, 0), (0, 20, 0), (0, 0, 18), 1.4, .3, tint=(1.1, 1.08, 1))
    box("slab", (q.x - 52, q.y - 9, Z0 + 18), (104, 0, 0), (0, 26, 0), (0, 0, 5), 1.6, .3, tint=(1.12, 1.1, 1.02))
    flush(bpy.context.scene.collection)
    person_("s4-roman-burner", "sit", seated, V((q.x - 18, q.y + 2, Z0 + 5)), 90, RED, 2.0)
    person_("s4-viking-ammoman", "sit", seated, V((q.x + 22, q.y + 2, Z0 + 5)), 95, BLUE, 2.0)
    person("s3-amazon-gardener", "work", 3, floor(560, 1052), 180, PURPLE, 1.95)
    person("s3-roman-gardener", "work", 5, floor(1660, 1050), 0, GREEN, 1.95)
    p = floor(1100, 1040)
    basket("reed", "bark", p.x, p.y, 17, 14, Z0)
    for i in range(22):
        w = polar(r(0, 360), r(0, 13))
        rock("cloth", V((p.x + w.x, p.y + w.y * .7, Z0 + 17 + r(0, 6))), (4, 4, 3.4), 1, .15, tint=rnd.choice([(.95, .12, .16), (1, .5, .6), (1, .92, .86)]))
    daylight(False)


# ---- the beach: news -----------------------------------------------------------------------------------------------------------------------------

def beach_room():
    material("water_", [(20, 92, 140), (44, 142, 180), (120, 206, 214)], (.012, .05, .05), 8, (.3, .72), .8, .25, crevice=0)
    material("foam_", [(214, 236, 236), (250, 254, 252)], (.05, .05, .05), 4, crevice=0)
    meadow(sand=lambda X, Y: np.ones(X.shape), tufts=0, sea=True, hills=False)
    edge = lambda X: 118 + 16 * math.sin(X / 90) + 7 * math.sin(X / 31 + 1)
    xs = [-900 + i * 24 for i in range(90)]
    piece("water_", [V((x, edge(x), Z0 + 1.2)) for x in xs] + [V((x * 5, 4550, Z0 + 1.2)) for x in xs], [(i, i + 1, i + 91, i + 90) for i in range(89)], [V((1, 0, 0)), V((0, 1, 0)), V((0, 0, 1))], V((0, 0, 0)), vary=0)
    for k in (0, 26, 60):
        tube("foam_", [V((x, edge(x) + k + 5 * math.sin(x / 23 + k), Z0 + 1.4)) for x in xs], 2.6 - k * .02, 6, wobble=.3)
    arbour(tint=(1.2, 1.1, 1.0), vines=False)
    n = 200
    for k in range(3):
        tube("rope", [V((wall(-60, 0, 0).x + (X1 + 14 - wall(-60, 0, 0).x) * i / n, -11 + math.cos(i * 1.2 + k * 2.094) * 1.6, ZB1 + 1 + math.sin(i * 1.2 + k * 2.094) * 1.6)) for i in range(n + 1)], 1.5, 5, wobble=0)
    flush(bpy.context.scene.collection)
    big_ship(V((wall(330, 0, 800).x, 800, Z0 - 6)), 172, 1.7)
    # the crate that was washed up, open, with letters
    q = floor(300, 1030)
    crate("board", "beam", q.x, q.y, 70, 46, Z0, 8)
    with at(q.x, q.y, Z0, 8):
        for i in range(9):
            x, y = -24 + (i % 3) * 22, -12 + (i // 3) * 11
            box("paper_", (x - 9, y, 44), (18, 2, 0), (0, 1.6, 0), (0, r(-4, 3), 15 + r(0, 6)), .2, 0, vary=.05)
            rock("velvet_", (x, y - 1.4, 53), (2.8, 1, 2.8), 1, .1, vary=0)
    person_("s4-roman-burner", "letter", HOLD, floor(500, 1048), 175, RED, 2.05)
    g = floor(500, 1048)
    box("paper_", (g.x - 20, g.y - 13, Z0 + 47), (15, 1, 0), (0, 1, 0), (0, 0, 17), .2, 0, vary=0)
    placed("boat", __import__("crowd").rowing_boat, floor(1600, 1010) + UP * 4, 172, 1.9)
    for px, py in ((820, 1050), (1010, 1036), (1250, 1056), (1380, 1030)):
        p = floor(px, py)
        for i in range(3):
            rock("slab", (p.x + r(-14, 14), p.y + r(-6, 6), Z0 + .6), (r(2, 5), r(2, 4), r(1.4, 2.6)), 1, .2, tint=rnd.choice([(1.3, 1.1, 1.0), (1.3, .9, .8), (1.2, 1.2, 1.1)]))
    p = floor(1130, 1046)
    for i in range(5):
        a, b = V((p.x, p.y, Z0 + 2)), V((p.x, p.y, Z0 + 1.6)) + polar(i * 72 + 10, 13)
        tube("cloth", (a, b), [4, 1.4], 8, tint=(.9, .42, .1))
    daylight(False)


# ---- the gatehouse: files, welcome -----------------------------------------------------------------------------------------------------------------

def gate_room():
    outside()
    shell("stone", "flags", posts=(), rail=0, hole=(96, 560, 470, 922), high=12)
    beams("oak_", tint=(.9, .84, .78), roof="tile", tones=REDS)
    # a portcullis, drawn up
    a, b = wall(96, 560, BACK - 4), wall(470, 640, BACK - 4)
    for i in range(8):
        x = a.x + (b.x - a.x) * (i + .5) / 8
        box("beam", (x - 2, BACK - 4, b.z), (4, 0, 0), (0, 4, 0), (0, 0, a.z - b.z), .8, .1, tint=(.6, .5, .42))
        tube("iron", (V((x, BACK - 2, b.z)), V((x, BACK - 2, b.z - 9))), [2.4, .2], 7, vary=0)
    for z in (b.z + 7, b.z + 22):
        box("iron", (a.x, BACK - 6, z), (b.x - a.x, 0, 0), (0, 2, 0), (0, 0, 3), .4, 0, vary=0)
    torch(400, 480)
    hanging(1806, 200, 92, 470, (.10, .22, .56), "sun")
    flush(bpy.context.scene.collection)
    from scene import cart_at
    cart_at(V((wall(300, 0, 330).x, 330, Z0)), 90 - 45, RED, "roman", 1.7)
    person_("s4-roman-pikeman2", "salute", WAVE, floor(116, 1044), 60, RED, 2.05)
    person_("s4-roman-burner", "wave", WAVE, floor(470, 1050), 110, RED, 2.0)
    # keys and the book of who comes in
    q = floor(1500, 1034)
    z = table(q.x - 48, q.y - 4, q.x + 48, q.y + 28, 34)
    for s in (-1, 1):
        box("paper_", (q.x - 4 + (0 if s > 0 else -26), q.y, z + .4), (26, 0, 1.4 * s), (0, 20, 0), (0, 0, 2), .3, 0, vary=0)
    for i in range(3):
        p = V((q.x + 34, q.y + 4 + i * 6, z + 1.4))
        tube("bronze", (p, p + V((9, -7, 0))), .8, 6)
        tube("bronze", [p + V((math.cos(k * .7) * 3 - 3, 2 + math.sin(k * .7) * 3, 0)) for k in range(10)], .7, 5, wobble=0)
    for px, py, kind, k in ((760, 1036, "crates", 1.5), (1010, 1040, "casks", 1.3), (1780, 1036, "sacks", 1.7)):
        placed("pile-" + kind, stacks, floor(px, py), 45, k, kind, 0, 0)
    daylight()


# ---- the road: loading --------------------------------------------------------------------------------------------------------------------------------

def road_room():
    way = lambda X, Y: 1 - smooth(.72, 1.05, np.abs(Y - 58 - 12 * np.sin(X / 190)) / 58)
    meadow(road=way, seed_=17, trees=44)
    arbour(tint=(1.05, .95, .85), vines=True)
    flush(bpy.context.scene.collection)
    for i, (px, move, f) in enumerate(((170, "walk_plank", 2), (420, "walk_coal", 5), (660, "walk_plank", 7), (890, "walk", 1), (1120, "walk_coal", 8), (1350, "walk_plank", 4))):
        person("s4-roman-burner", move, f, floor(px, 1040 + (i % 2) * 14), 0, RED, 1.95)
    from scene import cart_at
    cart_at(floor(1690, 1030), -45, RED, "roman", 1.75)
    placed("flag-red", flagpole, floor(300, 985), 45, 1.6, (.72, .05, .04), .4)
    placed("flag-red", flagpole, floor(1500, 985), 45, 1.6, (.72, .05, .04), .4)
    daylight(False)


ROOMS = dict(toolmaker=toolmaker_room, harbour=harbour_room, hall=hall_room, armoury=armoury_room, inn=inn_room, store=store_room, tower=tower_room, terrace=terrace_room, stall=stall_room, lab=lab_room,
             treasury=treasury_room, garden=garden_room, beach=beach_room, gate=gate_room, road=road_room)

if __name__ == "__main__":
    a = sys.argv[sys.argv.index("--") + 1:]
    if a[0] == "check":                                    # builds every room without a picture
        import traceback
        for n, f in ROOMS.items():
            try:
                fresh()
                tribe(four.roman)
                kit.seed(3)
                materials()
                f()
                flush(bpy.context.scene.collection)
                print("ROOM", n, "good", flush=True)
            except Exception:
                print("ROOM", n, traceback.format_exc()[-700:], flush=True)
        sys.exit()
    fresh()
    tribe(four.roman)
    kit.seed(3)
    materials()
    ROOMS[a[0]]()
    finish(a[1], int(a[2]) if len(a) > 2 else 40, int(a[3]) if len(a) > 3 else 6)
