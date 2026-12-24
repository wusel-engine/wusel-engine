# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The village: blender -b --python scene.py -- LAYOUT OUT.png [percent] [samples] [evening] [x0,y0,x1,y1] [more=left,top,right,bottom] [depth] [mask=HOUSE]
LAYOUT: desktop or phone. Writes OUT.json with where things are, in pixels."""
import json
import os
import sys
import time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from houses import *
import houses
import stores4, labs4


def desktop():
    """1920x1080: what one comes for in the middle, what one often needs at the lower left, the people of this screen at the
    lower right, everything else small at the back."""
    v = View(1920, 1080, 1.5, MORE)
    P = dict(                                       # where the origin of each house is, in pixels
        title=(40, 262), quay=(474, 624), lighthouse=(174, 456), ship=(196, 612), boat=(140, 905),
        easel=(812, 560), hq=(1306, 506), arena=(1672, 634),
        store=(474, 912), toolmaker=(700, 934), inn=(905, 938),
        lookout=(624, 188), monument=(806, 176), lab=(1012, 206), table_land=(1540, 176), map_stall=(1700, 176), gate=(1836, 168), tablet=(1724, 344), pole=(1838, 400),
        camp=(1060, 806, 1904, 1066), logs=((1300, 826, 190, 4), (1560, 822, 150, -5)),
        size=dict(store=.86, toolmaker=.86, inn=.86, lookout=.8, monument=.72, lab=.76, table_land=.8, map_stall=.86, gate=.72, tablet=.8, hq=1.08, arena=1.04))
    main = [(474, 690), (600, 712), (760, 716), (930, 712), (1090, 710), (1230, 736), (1420, 776), (1600, 790), (1780, 790), (1960, 800), (2120, 812), (2330, 806)]
    roads = [(main, 15), ([(474, 690), (466, 630), (430, 590)], 15), ([(1090, 710), (1160, 660), (1215, 604)], 14),
             ([(600, 712), (590, 800), (585, 900), (600, 978), (700, 992), (850, 994), (985, 990), (1052, 930)], 12), ([(1052, 930), (1070, 820), (1090, 710)], 12),
             ([(600, 712), (606, 560), (556, 430), (566, 300), (640, 246), (800, 244), (985, 256), (1150, 250), (1240, 240)], 12),
             ([(1430, 236), (1540, 222), (1690, 216), (1790, 214), (1850, 196), (1866, 160)], 12), ([(1790, 214), (1880, 330), (1912, 520), (1890, 700), (1780, 790)], 12)]
    yards = [(812, 590, 196, 56), (1314, 468, 280, 160), (1672, 606, 240, 158), (484, 880, 142, 84), (712, 905, 108, 64), (884, 918, 118, 62), (1005, 180, 120, 64), (1548, 176, 88, 44), (1700, 172, 60, 34),
             (1400, 936, 330, 138), (1700, 940, 230, 130), (806, 168, 64, 40), (624, 192, 44, 28), (1836, 170, 76, 40)]
    shore = lambda X, Y: 486 - X + 26 * np.sin(Y / 120.0 + .5) - np.maximum(0, Y - 700) * .52
    hills = [(1990, -60, 330, 150, 60), (1330, -120, 320, 130, 50), (700, -120, 260, 110, 34)]
    return v, P, roads, yards, shore, hills


def phone():
    """2400x1080 in the hand: fewer houses, all of them larger; the rest is behind the signpost."""
    v = View(2400, 1080, 2.1)
    P = dict(easel=(905, 512), hq=(1500, 536), arena=(2110, 590), inn=(790, 960), store=(1235, 985), toolmaker=(1650, 960), signpost=(2060, 985),
             quay=(528, 700), lighthouse=(140, 548), ship=(222, 726), heading=166, harbour_size=1.12, title=(36, 226), title_size=.72,
             camp=(1960, 70, 2390, 300), logs=((2180, 96, 150, 0),),
             size=dict(easel=1.42, hq=1.02, arena=.94, inn=1.02, store=.9, toolmaker=1.02, signpost=1.3))
    main = [(540, 770), (700, 762), (960, 752), (1220, 752), (1500, 770), (1780, 800), (2080, 812), (2460, 850)]
    roads = [(main, 13), ([(540, 770), (520, 715), (490, 675)], 13), ([(1500, 770), (1430, 715), (1400, 680)], 12), ([(2080, 812), (2090, 760)], 12),
             ([(700, 762), (640, 880), (690, 1010), (1000, 1050), (1235, 1054), (1480, 1046), (1650, 1034), (1900, 1040), (2060, 1010), (2080, 812)], 10)]
    yards = [(905, 552, 260, 66), (1510, 500, 370, 215), (2110, 548, 320, 205), (800, 930, 200, 100), (1235, 940, 215, 125), (1670, 910, 175, 105), (2060, 985, 90, 50), (2180, 180, 230, 104)]
    shore = lambda X, Y: 545 - X + 30 * np.sin(Y / 150.0 + .5) - np.maximum(0, Y - 860) * .3
    hills = [(1150, -90, 330, 130, 36)]
    return v, P, roads, yards, shore, hills


MORE = (0, 0, 0, 0)                                        # land beyond the page (more=left,top,right,bottom)
# roofs of the houses one needs less: weathered shingles instead of red and blue, so that they step back
BROWN, GREY = dict(tile=(.52, 2.1, 4.2), ochre=(.8, .95, 1.1)), dict(slate=(2.3, .76, .42))
CALM = dict(store=BROWN, toolmaker=GREY, lab=GREY, gate=BROWN)
SIZE = dict(hq=1.12, arena=1.08, easel=1.5, table_land=1.12, map_stall=1.2, tablet=1.3, standards=1.05, gate=1.08, monument=.95)

HOUSES = dict(inn=(inn, 0), monument=(monument, 0), lookout=(lookout, 0), hq=(headquarters, 0), arena=(arena, 0), easel=(easel, 0), store=(lambda: stores4.roman4(False), 0),
              toolmaker=(toolmaker, 0), table_land=(table_land, 0), lab=(lambda: labs4.roman4(False), 0), gate=(gate, 0), map_stall=(map_stall, 0), standards=(standards, 0), tablet=(tablet, 0), signpost=(signpost, 0), pole=(pole, 0))
ROOM = dict(inn=(20, -40, 130, 105), monument=(0, -20, 80, 70), lookout=(0, -10, 60, 50), hq=(30, -70, 270, 200), arena=(0, -30, 235, 185), easel=(0, -10, 200, 90), store=(30, -40, 200, 130),
            toolmaker=(30, -30, 140, 105), table_land=(0, -10, 125, 80), lab=(20, -30, 150, 110), gate=(0, -10, 150, 100), map_stall=(0, -10, 85, 60), standards=(0, -5, 90, 60), tablet=(0, 0, 50, 40), signpost=(0, 0, 50, 36), pole=(0, -60, 70, 90))


SMOKE = dict(inn=(41, -184), toolmaker=(45, -170))         # where the chimneys end, from the origin of the house, in pixels at scale 1.5
F_ = -math.sqrt(.5)                                       # towards us
LAMPS = dict(inn=[((-40, 0, 62), 90000)], hq=[((-70, 0, 70), 200000), ((-130, 60, 50), 60000)], arena=[((0, 0, 130), 240000)], easel=[((70 * F_, 70 * F_, 30), 110000)], store=[((-30, 0, 60), 90000)],
             toolmaker=[((-34, 10, 34), 90000)], table_land=[((-60, -60, 90), 70000)], lab=[((-50, -20, 50), 80000)], gate=[((-60, 20, 60), 70000)], map_stall=[((-40, -20, 44), 50000)], monument=[((-60, -60, 40), 60000)],
             signpost=[((-40, -40, 50), 50000)], lookout=[((0, 0, 118), 30000)], tablet=[((-40, -40, 40), 30000)], standards=[((-50, -50, 40), 40000)])


def harbour(v, P, L):
    """Quay, office, lighthouse, crane, pier and the ship that leaves."""
    k = P.get("harbour_size", 1.2)
    o = v.at(*P["quay"])
    put(thing("quay", quay, 250, 104), o, size=k)
    put(thing("warehouse", warehouse), o + V((44, 150, 1)) * k, size=k)
    put(thing("crane", crane), o + V((30, 66, 1)) * k, size=k)
    put(thing("lighthouse", lighthouse), v.at(*P["lighthouse"]), size=k * .82)
    for q, n, t in ((V((22, 22, 1)), "crates", 0), (V((66, 100, 1)), "casks", 0), (V((74, 34, 1)), "sacks", 0), (V((24, 222, 1)), "boards", 0)):
        put(thing("pile-" + n, stacks, n, 0, 0), o + q * k, t, k)


def ship_at(at_, heading, size=1.0, team=RED, sail_yaw=26):
    """The ship with two who wave; only what is above the water."""
    import ship
    from crowd import R4, T4
    from moves import stand

    def build_(s):
        at = ship.hull(s, -92, 92, 25, 12, (13, 12), ("r1", "r2"), ("rdeck", "rdeck2", "r1", "rdeck", "r2"), rail="r3", strakes=6)
        s.tube([V_(80, 0, 20), V_(95, 0, 32), V_(99, 0, 46), V_(92, 0, 54), V_(85, 0, 50)], [3.6, 3.0, 2.4, 1.8, 1.2], "gold", 10, 5)
        s.tube([V_(-82, 0, 20), V_(-95, 0, 34), V_(-98, 0, 50), V_(-90, 0, 58), V_(-82, 0, 54)], [3.8, 3.2, 2.6, 2.0, 1.2], "r2", 10, 5)
        ship.shields(s, at, range(-46, 59, 17), ("team", "canvas"), 6.0)
        w, z = at(-60)
        ship.bed(s, -78, -44, 14, z, 15, mats=("r1", "r2"), n=4, posts=False)
        s.box(V_(-61, 0, z + 15.6), (38, 31, 1.4), "rdeck")
        for x in (-78, -44):
            for y in (-14, 14):
                s.rod(V_(x, y, z + 15), V_(x, y, z + 25), 1.0, "r3")
        for y in (-14, 14):
            s.rod(V_(-78, y, z + 25), V_(-44, y, z + 25), 1.0, "r3")
        s.rod(V_(-78, -14, z + 25), V_(-78, 14, z + 25), 1.0, "r3")
        ship.mast(s, 0, 12, 122, "r3", 2.4, ((-66, 14, 34), (-66, -14, 34), (80, 0, 24)))
        ship.square_sail(s, 0, 40, 108, 44, ("canvas", "sail", "canvas", "sail", "canvas", "sail", "canvas"), belly=15, yaw=sail_yaw, stripes=7)
        s.tube([V_(0, 0, 124), V_(12, 2, 125), V_(24, -1, 122), V_(36, 1, 123)], [(.5, 3.6), (.4, 3.2), (.4, 2.2), (.3, .3)], "team", 8, 4, side=V_(0, 1, 0))
        ship.gear(s, at, (("b", -28, 11), ("b", -22, 14), ("c", 26, -11), ("s", 36, 11), ("c", 44, 2), ("b", 56, -6)))
        for p in s.verts:
            p[:, 2] = np.maximum(p[:, 2], .6)

    from figure import V as V_

    custom("ship", build_, at_ + UP * -4, heading, ship.LOOKS, team, size)
    wave_ = lambda b: stand(b, handR=(1.6, -8.4, 8.6), elbowR=(0, -1, -.2), handL=(1.2, 6.4, -8.0))
    h = math.radians(heading)
    d = RIGHT * math.cos(h) - AWAY * math.sin(h)
    posed(R4, "wave", wave_, at_ + (d * -62 + UP * 30) * size, 100, RED, 1.3 * size)
    posed(T4, "wave", wave_, at_ + (d * 44 + UP * 11) * size, 60, YELLOW, 1.3 * size)
    return at_


def title_at(at_, size=1.0):
    e = put(thing("title", title), at_, 0, size)
    return e


class kit_at:
    def __enter__(self): kit.PILES.clear()
    def __exit__(self, *_): pass


def cart_at(at_, heading, team=RED, kind="roman", size=1.35, t=None, full=True, beast=True):
    import cart
    key = ("cart", kind, t, full, beast, team)
    if key not in FIGURES:
        FIGURES[key] = shaped("cart", cart.shape(kind, t, full, beast), cart.LOOKS, team).data
    o = bpy.data.objects.new("cart", FIGURES[key])
    o.matrix_world = Matrix.Translation(V(at_)) @ Matrix.Rotation(-math.radians(heading + 45), 4, "Z") @ Matrix.Scale(size, 4)
    bpy.context.scene.collection.objects.link(o)
    return o


def people_(v, L, spots):
    for kind, move, frame, x, y, head, team in spots:
        man(kind, move, frame, L.at(x, y) + UP * .4, head, team)


def calm(col, how):
    """Other colours for materials of a thing: a factor on the tint of their pieces."""
    if how and not col.get("calm"):
        col["calm"] = 1
        for o in col.objects:
            if o.name.split(".")[0] in how and o.type == "MESH":
                a = o.data.attributes["tint"]
                q = np.empty(len(o.data.vertices) * 4, np.float32)
                a.data.foreach_get("color", q)
                q = q.reshape(-1, 4)
                q[:, :3] *= np.array(how[o.name.split(".")[0]], np.float32)
                a.data.foreach_set("color", q.ravel())
    return col


def camp_at(v, P, L, where):
    """The meeting place is bare ground with logs at its rim: people, their places, banners, tents and the fire are sprites,
    because every evening has other guests."""
    import camp
    for x, y, long, turn in P.get("logs", ()):
        put(thing(f"log{long}", camp.log_bench, long), L.at(x, y), turn)
    if "camp" in P:
        where["camp"] = P["camp"]


def village(layout, evening=False, bare=False):
    v, P, roads, yards, shore, hills = layout()
    L = Land(v, roads, yards, shore, hills)
    where = {}
    for n, (f, t) in HOUSES.items():
        if n not in P:
            continue
        a = time.time()
        p = v.at(*P[n])
        put(calm(thing(n, f), CALM.get(n)), p, t, P.get("size", {}).get(n, SIZE.get(n, 1)))
        x, y, rx, ry = ROOM[n]
        k = v.scale / 1.5 * P.get("size", {}).get(n, SIZE.get(n, 1))
        L.keep_free(P[n][0] + x * k, P[n][1] + y * k, rx * k, ry * k)
        where[n] = P[n]
        if n in SMOKE:
            where.setdefault("smoke", []).append((P[n][0] + SMOKE[n][0] * k, P[n][1] + SMOKE[n][1] * k, k))
        if evening:
            for q, power in LAMPS.get(n, ()):
                lamp(p + V(q) * k * 1.5 / v.scale, power * 1.8, (1, .56, .22), 6)
        print(n, round(time.time() - a, 1), flush=True)
    harbour(v, P, L)
    camp_at(v, P, L, where)
    q = P["quay"]
    if evening:
        lamp(v.at(*q) + V((20, 90, 60)), 130000, (1, .56, .22), 6)
        lamp(v.at(*P["title"]) + (RIGHT * 160 + FRONT * 90 + UP * 90) * P.get("title_size", 1), 260000, (1, .66, .32), 10)
        lamp(v.at(*P["lighthouse"]) + V((-26, -26, 150)), 120000, (1, .7, .35), 8)
    L.keep_free(q[0] - 40, q[1] - 110, 210, 170)
    if "title" in P:
        with kit_at():
            title_at(v.at(*P["title"]), P.get("title_size", 1.0))
    if "camp" in P:
        x0, y0, x1, y1 = P["camp"]
        L.keep_free((x0 + x1) / 2, (y0 + y1) / 2, (x1 - x0) * .56, (y1 - y0) * .62)
    if "easel" in P:
        where["canvas"] = [v.pixel(c) for c in frame_corners(v.at(*P["easel"]), P.get("size", {}).get("easel", SIZE["easel"]))]
    return v, P, L, where


def plant(v, L, seed=1):
    p = plants()
    k = v.W * v.H / (1920 * 1080) * (1.5 / v.scale) ** 2
    L.scatter(p["tufts"], int(1500 * k), seed, sizes=(.6, 1.1), room=.85)
    L.scatter(p["flowers"], int(34 * k), seed + 1, sizes=(.7, 1.1))
    L.scatter(p["pebbles"], int(22 * k), seed + 2, road=1, sand=1, sizes=(.5, 1.0))
    L.scatter(p["bushes"], int(14 * k), seed + 3)
    L.scatter(p["crags"], int(3 * k), seed + 4, sizes=(.7, 1.1), room=1.1)
    return p


if __name__ == "__main__":
    a = sys.argv[sys.argv.index("--") + 1:]
    layout, out = a[0], a[1]
    percent, samples = int(a[2]) if len(a) > 2 else 50, int(a[3]) if len(a) > 3 else 12
    more = a[4:]
    lamps = "lamps" in more                                 # nothing but the light of the lamps: added to the picture of the day in the evening
    evening = lamps or "evening" in more
    MORE = next((tuple(int(q) for q in m[5:].split(",")) for m in more if m.startswith("more=")), MORE)
    border = next((tuple(int(q) for q in m.split(",")) for m in more if m.count(",") == 3 and "=" not in m), None)
    fresh()
    if evening:
        LAMP[0] = 14
    if layout == "desktop":
        houses.TABLE[0] = 160 / 1.5
    only = next((m[5:] for m in more if m.startswith("mask=")), None)
    if only:                                                # a mask of one house, for the light round what one points at
        v, P, *_ = globals()[layout]()
        if only == "harbour":
            harbour(v, P, None)
        else:
            put(thing(only, HOUSES[only][0]), v.at(*P[only]), 0, P.get("size", {}).get(only, SIZE.get(only, 1)))
        v.camera()
        light(**DAY)
        render(out, v.W, v.H, 16, 100, True)
        sys.exit()
    v, P, L, where = village(globals()[layout], evening)
    p = plant(v, L)
    import crowd
    getattr(crowd, layout)(v, P, L, p)
    v.camera()
    light(**(dict(EVENING, sun=0, sky=0) if lamps else EVENING if evening else DAY))
    where["movers"] = crowd.MOVERS
    if "ship" in P:
        where["ship"] = dict(x=P["ship"][0], y=P["ship"][1], heading=P.get("heading", 166), size=P.get("harbour_size", 1.2) * 1.05)
    where["scale"] = v.scale
    with open(out.rsplit(".", 1)[0] + ".json", "w") as f:
        json.dump(where, f)
    if "depth" in more:                                     # only how near everything is
        depth(out.rsplit(".", 1)[0] + "-depth", v)
        sys.exit()
    if percent == 0:
        sys.exit()
    patches = next((m[6:] for m in more if m.startswith("patch=")), "")
    for i, q in enumerate(filter(None, patches.split(";"))):  # only parts of it again
        render(f"{out[:-4]}-p{i}.png", v.W, v.H, samples, 100, border=tuple(int(w) for w in q.split(",")))
    if patches:
        sys.exit()
    t = time.time()
    render(out, v.W, v.H, samples, percent, border=border)
    print("rendered", round(time.time() - t), flush=True)
