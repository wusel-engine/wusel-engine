# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Everything the look "stone" is put together from, for one people after the other.

    blender -b --python pieces.py -- OUT.png TRIBE KIND [samples] [scale %]

KIND is `gate`, `hall`, `painted` (the three reliefs with their colours), `room` (the wall of the other pages), `sheet` (stones,
plates, frames …), `cloths` (more cloths, grass), `crew` (a crane, and who works and walks around the building), `faces` or `medals` (heads of settlers of all
peoples). Several of them with `+` between (then OUT has the word
KIND in its name) are made one after the other. Beside the picture a json file says where each piece
lies on it: [x0, y0, x1, y1] of the piece itself and how far its shadow reaches beyond."""
import json
import os
import sys
sys.path.insert(0, __file__.rsplit("/", 1)[0])
from mason import *

P = sys.argv[sys.argv.index("--") + 1:]
OUT, TRIBE, KIND = P[:3]
SAMPLES, SCALE = int(P[3]) if len(P) > 3 else 12, int(P[4]) if len(P) > 4 else 100
T = __import__(TRIBE)
R = __import__("roman")
W = T.WALLS
BACK = 12       # how deep the wall lies behind the fronts of the pieces
AT = {}


class Sheet:
    """Lays rectangles in shelves on a sheet of this width."""

    def __init__(self, wide):
        self.wide, self.x, self.y, self.row, self.todo = wide, 0, 0, 0, []

    def put(self, name, w, h, margin, make):
        a, b = w + 2 * margin + 4, h + 2 * margin + 4
        if self.x + a > self.wide:
            self.x, self.y, self.row = 0, self.y + self.row, 0
        x, y = self.x + margin + 2, self.y + margin + 2
        self.x, self.row = self.x + a, max(self.row, b)
        AT[name] = dict(at=[x, y, x + w, y + h], out=margin)
        self.todo.append((make, (x, x + w, y, y + h)))

    def build(self):
        SIZE[:] = [self.wide, self.y + self.row]
        for make, r in self.todo:
            make(*r)


def wall_behind():
    """Only the shadows on it stay in the picture."""
    n = 6000
    o = mesh("behind", [(-n, BACK, -n), (n, BACK, -n), (n, BACK, n), (-n, BACK, n)], [(0, 1, 2, 3)], W["block"], False)
    o.is_shadow_catcher = True


def rim(x0, x1, s0, s1, y, mat, inset=7, wide=1.0):
    k = wide
    frame(x0 + inset, x1 - inset, Z(s1, y) + inset, Z(s0, y) - inset, [(-3 * k, y + 1), (-3 * k, y - 3 * k), (-.6 * k, y - 4.4 * k), (2 * k, y - 3 * k), (2 * k, y + 1)], mat, rough=.05)


def slab_(mat, metal=None, inset=7, wide=1.0, chip=(3.5, .4, 1.2), y=3, deep=9, step=7):
    def make(x0, x1, s0, s1):
        block(x0, x1, Z(s1, y), Z(s0, y), y, y + deep + 4, mat, *chip, step)
        if metal:
            rim(x0, x1, s0, s1, y, metal, inset, wide)
    return make


def inlay(mat, metal, w=4.0, y=6, r=2.0):
    """A field let into the stone behind a rim of metal; without a shadow."""
    def make(x0, x1, s0, s1):
        z0, z1 = Z(s1, y), Z(s0, y)
        block(x0 + 3, x1 - 3, z0 + 3, z1 - 3, y - 1, y + 10, mat, r, .05, 0, 9)
        frame(x0 + 3, x1 - 3, z0 + 3, z1 - 3, [(-1, y), (-1, y - 4), (w * .4, y - 6), (w - .5, y - 4), (w - .5, y + 4)], metal, rough=.08)
    return make


def turned_disc(mat, prof, n=48):
    def make(x0, x1, s0, s1):
        x, z, r = (x0 + x1) / 2, (Z(s0, 6) + Z(s1, 6)) / 2, (x1 - x0) / 2
        v = [(x + a * r * math.cos(t), 6 - h * r, z + a * r * math.sin(t) / C) for a, h in prof for t in np.arange(n) * 2 * math.pi / n]
        mesh("disc", v, [tuple(q) for q in grid_faces(len(prof), n, True)], mat)
    return make


KNOB = [(1, -.2), (1, .30), (.94, .50), (.74, .54), (.66, .40), (.54, .40), (.46, .56), (.2, .68), (.01, .70)]
COIN = [(.95, -.2), (1, .12), (.97, .25), (.90, .34), (.78, .40), (.57, .43), (.28, .45), (.01, .455)]
RING = [(1, -.2), (1, .30), (.97, .38), (.92, .38), (.88, .30)]


def line_below(x0, x1, s0, s1):
    y = 8
    tube([(x0 + 2, y, Z(s1 - 2, y)), (x1 - 2, y, Z(s1 - 2, y))], [(1.7, .8)] * 2, W["rim"], 6, 1)


def cloth(x0, x1, s0, s1, dye, folds=17, rows=22, y=0.0):
    n, wide, zb, drop = 44, x1 - x0, Z(s0, y), (s1 - s0) / C
    p = []
    for i in range(rows):
        v = i / (rows - 1)
        for j in range(n):
            u = j / (n - 1)
            p.append((x0 + wide * u, y - 3 - 2.3 * math.sin(u * folds + v * 1.2) * (.22 + .78 * v) - 2 * v, zb - drop * v - 1.8 * math.sin(math.pi * u) * v))
    mesh("cloth", p, [tuple(f) for f in grid_faces(rows, n, False)], dye)


def fringe(x0, x1, s1, y, mat, long=8):
    n = int((x1 - x0) / 5.8)
    for j in range(n):
        u = (j + .5) / n
        x, z = x0 + (x1 - x0) * u, Z(s1, y) - 1.8 * math.sin(math.pi * u)
        tube([(x, y - 6, z + 2), (x + .6, y - 7, z - long)], [1.5, 1.9], mat, 6, 1)


def bar(x0, x1, s0, y, mat, end, r=2.8):
    z = Z(s0, y) + 3
    tube([(x0 - 8, y + 1, z), (x1 + 8, y + 1, z)], [r, r], mat, 10)
    for x in (x0 - 9, x1 + 9):
        ball((x, y + 1, z), r * 1.6, end)
    for k in range(5):
        x = x0 + 5 + (x1 - x0 - 10) * k / 4
        tube([(x, y + 1, z + 3), (x, y - 5, z - 5)], [1.7, 1.7], end, 6)


def pole(x0, x1, s0, s1):
    """What carries a cloth. The pole can be stretched, its knob stays."""
    x, y = (x0 + x1) / 2, 6
    tube([(x, y, Z(s1 + 2, y)), (x, y, Z(s0 + 9, y))], [3.2, 3.0], W["pole"], 12, 1)
    ball((x, y, Z(s0 + 6, y)), 5.2, W["gold"], 12)


def hanging(first, band, dye="linen"):
    """The bar, the loops, the fringe and the linen strip for the name: all but the coloured cloth."""
    def make(x0, x1, s0, s1):
        m = W["gold"] if first else W["rim"]
        bar(x0, x1, s0, 0, W["gold"] if first else W["pole"][:-1] if W["pole"].endswith("z") else W["pole"], m)
        if band:
            cloth(x0, x1, s1 - band, s1, dye, 15, max(9, band // 7), -1.5)
            tube([(x0 + 1, -6, Z(s1 - band, 0)), (x1 - 1, -6, Z(s1 - band, 0))], [1.2] * 2, m if first else "rope", 6, 1)
        if first:
            fringe(x0, x1, s1, 0, W["gold"])
    return make


def rack(x0, x1, s0, s1):
    """The board of the households: a beam with their word on it, two posts, cords between them."""
    y = 2
    for x in (x0 + 9, x1 - 9):
        block(x - 6, x + 6, Z(s1, y), Z(s0 + 4, y), y - 4, y + 8, W["post"], 3, .6, 1.4, 7)
    block(x0, x1, Z(s0 + 40, y - 6), Z(s0, y - 6), y - 8, y + 6, W["beam"], 4, .7, 1.8, 8)
    for x in (x0 + 40, x1 - 40):
        tube([(x, y - 1, Z(s0 + 38, y)), (x + 1, y - 1, Z(s1 - 14, y))], [2.0, 2.0], "rope", 7, 1)


def token(mat):
    def make(x0, x1, s0, s1):
        block(x0, x1, Z(s1, 1), Z(s0, 1), 1, 12, mat, 9, .9, 2.2, 7)
    return make


def laid(mat, metal=None):
    """A stone with two ropes around it: the news."""
    def make(x0, x1, s0, s1):
        y = 2
        block(x0, x1, Z(s1, y), Z(s0, y), y, y + 12, mat, *((6, .7, 2.4) if metal is None else (4, .3, 1.4)))
        if metal:
            rim(x0, x1, s0, s1, y, metal, 9)
        for q in (x0 + 30, x1 - 30):
            tube([(q, y + 14, Z(s0 - 3, y)), (q, y - 4, Z(s0 - 3, y)), (q, y - 4, Z(s1 + 2, y)), (q, y + 14, Z(s1 + 2, y))], [3.4] * 4, "rope", 8, 5)
    return make


def relief_frame(metal):
    """A frame for a picture: its middle is empty."""
    def make(x0, x1, s0, s1):
        y = 4
        z0, z1, w = Z(s1, y), Z(s0, y), 13
        prof = [(-w, y + 2), (-w, y - 5)] + [(-w + 4 * t, y - 5 - 4 * math.sin(math.pi * t)) for t in np.linspace(0, 1, 6)] + [(-w + 5, y - 9), (-4, y - 9)] + [(-4 + 4 * math.sin(a), y - 9 + 9 * (1 - math.cos(a))) for a in np.linspace(0, math.pi / 2, 5)] + [(0, y + 8)]
        frame(x0, x1, z0, z1, prof, metal, rough=.2)
    return make


def sheet():
    s = Sheet(1480)
    chip = T.REST["chip"]
    board = T.boards() if hasattr(T, "boards") else dict(plain=slab_(W["board"], W["rim"], 5, 1.5), hot=slab_(W["hot"], W["gold"], 5, 1.5), kept=slab_(W["kept"], W["rim"], 5, 1.5))
    for n, tint in (("stone.a", 0), ("stone.b", 1), ("stone.c", 2)):
        s.put(n, 440, 104, 20, slab_(W["block"], chip=chip))
    s.put("stone.hot", 440, 104, 20, slab_(W["hot"], W["gold"], 10, chip=(4, .3, 1.4)))
    s.put("stone.kept", 440, 104, 20, slab_(W["kept"], W["rim"], 10, chip=(4, .3, 1.4)))
    s.put("board", 440, 104, 20, board["plain"])
    s.put("board.hot", 440, 104, 20, board["hot"])
    s.put("board.kept", 440, 104, 20, board["kept"])
    s.put("main", 440, 104, 20, slab_(W["board"], W["gold"], 6, 2.2))
    s.put("main.hot", 440, 104, 20, slab_(W["hot"], W["gold"], 6, 2.2))
    s.put("main.kept", 440, 104, 20, slab_(W["kept"], W["gold"], 6, 2.2))
    s.put("card", 360, 280, 20, slab_(W["board"], W["rim"], 5, 1.2))
    s.put("card.hot", 360, 280, 20, slab_(W["hot"], W["gold"], 5, 1.4))
    s.put("card.kept", 360, 280, 20, slab_(W["kept"], W["rim"], 5, 1.2))
    s.put("panel", 860, 560, 20, slab_(W["board"], W["rim"], 5, 2.0, step=12))
    s.put("frame", 300, 260, 20, relief_frame(T.WALLS.get("carved", "marble")))
    s.put("leaf", 720, 480, 36, slab_(W["board"], W["gold"], 8, 2.2, y=-12, deep=22, step=12))
    s.put("title", 640, 92, 14, inlay(W["kept"], W["gold"], 6))
    s.put("field", 360, 64, 6, inlay(W["bed"], W["rim"], 5))
    s.put("field.hot", 360, 64, 6, inlay(W["hot"], W["gold"], 5))
    s.put("strip", 360, 64, 6, inlay(W["groove"], W["rim"], 5))
    s.put("tab.hot", 220, 60, 4, slab_(W["hot"], W["gold"], 5, .9))
    s.put("tab.kept", 220, 60, 4, slab_(W["kept"], W["rim"], 5, .9))
    s.put("row", 640, 80, 4, line_below)
    s.put("row.hot", 640, 80, 4, slab_(W["hot"], W["gold"], 6, .8, y=6))
    s.put("row.kept", 640, 80, 4, slab_(W["kept"], W["rim"], 6, .8, y=6))
    s.put("bubble", 360, 72, 20, slab_(W["board"], None))
    s.put("back", 104, 80, 14, inlay(W["hot"], W["gold"], 5))
    s.put("back.hot", 104, 80, 14, inlay(W["hot"], W["gold"], 10))
    s.put("key", 88, 76, 12, slab_(W["block"], None, chip=(5, .8, 2)))
    s.put("key.hot", 88, 76, 12, slab_(W["hot"], W["gold"], 5, .8))
    s.put("groove", 260, 22, 6, inlay(W["groove"], W["rim"], 4))
    s.put("level", 260, 14, 4, slab_(W["hot"], None, chip=(2, 0, 0), y=8))
    s.put("knob", 46, 46, 14, turned_disc(W["gold"], KNOB))
    s.put("rail", 20, 260, 4, inlay(W["groove"], W["rim"], 3))
    s.put("grip", 16, 130, 6, slab_(W["gold"], None, chip=(5, 0, 0), y=5))
    s.put("coin", 60, 60, 12, turned_disc("white", COIN))
    s.put("coin.ring", 72, 72, 12, turned_disc(W["gold"], RING))
    s.put("cloth", 150, 92, 6, lambda a, b, c, d: cloth(a, b, c, d, "white"))
    s.put("cloth.wide", 506, 92, 6, lambda a, b, c, d: cloth(a, b, c, d, "white", 40))
    s.put("hang", 150, 92, 22, hanging(False, 0))
    s.put("hang.first", 150, 92, 22, hanging(True, 0))
    s.put("hang.name", 150, 92, 22, hanging(False, 38))
    s.put("hang.name.first", 150, 92, 22, hanging(True, 38))
    s.put("hang.wide", 506, 146, 22, hanging(True, 60))
    s.put("pole", 20, 220, 4, pole)
    s.put("rack", 300, 230, 14, rack)
    s.put("token", 264, 40, 14, token("clay"))
    s.put("token.hot", 264, 40, 14, token(W["hot"]))
    s.put("laid", 330, 96, 20, laid(W["laid"]))
    s.put("laid.hot", 330, 96, 20, laid(W["hot"], W["gold"]))
    s.put("laurel", 150, 150, 14, lambda a, b, c, d: T.wreath((a + b) / 2, (c + d) / 2, 2, 52, W["gold"], "scarlet"))
    s.build()


# the last number: how much more of the body is seen, for whoever has something tall on the head; that stands out over the rim
HEADS = [("roman", "s4-roman-alchemist", 0), ("viking", "s4-viking-pikeman3", 0), ("mayan", "s4-mayan-pikeman3", 5), ("trojan", "s4-trojan-pikeman3", 5.5), ("roman3", "s3-roman-leader", 5.5), ("egyptian", "s3-egyptian-leader", 4), ("asian", "s3-asian-leader", 5.5), ("amazon", "s3-amazon-leader", 3.5), ("legion", "s4-roman-pikeman3", 5.5), ("smith", "s4-viking-alchemist", 0)]


def medal(who, how, more):
    """A round shield with the head of a settler, bare or painted."""
    def make(x0, x1, s0, s1):
        x, sy, r, y = (x0 + x1) / 2, (s0 + s1) / 2, (x1 - x0) / 2 - 9, 0
        z, n = Z(sy, y), 72
        prof = [(r + 9, 12), (r + 9, -5), (r + 6, -9), (r + 1, -9), (r - 1, -4), (r - 2, 0), (.2, 0)]
        p = [(x + a * math.cos(t), y + d, z + a * math.sin(t) / C) for a, d in prof for t in np.arange(n) * 2 * math.pi / n]
        f = grid_faces(len(prof), n, True)[:, ::-1]
        mesh("disc", p, [tuple(q) for q in f[5 * n:]], "heaven" if how == "paint" else "deep")
        mesh("disc", p, [tuple(q) for q in f[:5 * n]], "gold" if how == "paint" else "marble")
        import people
        moves = list(people.F[who]["moves"])
        a, b = figure(who, "walk" if "walk" in moves else next((m for m in moves if m.startswith("walk")), moves[0]), .0)
        v = np.concatenate(a.verts)
        top = v[:, 2].max()
        keep = top - 15.5 - more
        from figure import Shape
        s = Shape()
        s.names = a.names
        ok = v[:, 2] > keep
        faces = [(q, m, o) for q, m, o in zip(a.faces, a.mats, a.soft) if all(ok[i] for i in q)]
        s.verts, s.faces, s.mats, s.soft = [np.where(v[:, 2:3] > keep, v, (0, 0, keep + 3))], [q[0] for q in faces], [q[1] for q in faces], [q[2] for q in faces]
        size = r * 2 * .84 / 15.5
        carve(s, b, (x - 2, sy + r * .84 + keep * size), size, y, 22, 38, 6, 2, how=how)
    return make


def cloths():
    """What was added to the sheet later: cloths somebody is at, and tufts of grass for the courses."""
    s = Sheet(760)
    for n, w, h, band in (("linen", 150, 92, 92), ("hang.name", 150, 92, 38), ("hang.wide", 506, 146, 60)):
        if n == "linen":
            s.put(n, w, h, 22, hanging(False, band))
        s.put(n + ".hot", w, h, 22, hanging(True, band, "wine"))
    for i in range(4):
        s.put(f"tuft.{i}", 84, 40, 4, lambda x0, x1, s0, s1, i=i: tufts([(x0 + 26 + 8 * i, s1 - 3, -4), (x1 - 34 + 5 * i, s1 - 2, -7)][: 1 + (i % 3 > 0)], high=22 + 2 * i, count=13 + 3 * i, spread=14 + 4 * i))
    s.build()


def medals():
    s = Sheet(1120)
    for how, end in (("paint", ""), ("stone", ".bare")):
        for name, who, more in HEADS:
            s.put(f"medal.{name}{end}", 160, 160, 28, medal(who, how, more))
    s.build()


def faces():
    """The painted ones once more, for the large plate of a campaign (rendered larger)."""
    s = Sheet(1120)
    for name, who, more in HEADS:
        s.put(f"face.{name}", 160, 160, 28, medal(who, "paint", more))
    s.build()


def crew():
    """Cut out, without the ground they stand on. Of who moves there is a row of pictures, one step."""
    s = Sheet(1480)
    wide, foot = 124, 8

    size = getattr(T, "CREW_SIZE", 2.9)

    def one(name, move, t, heading):
        def make(x0, x1, s0, s1):
            a, b = figure(name, move, t)
            settler(a, b, ((x0 + x1) / 2, s1 - foot), size, 0, heading)
        return make
    for n, name, move, heading, steps in T.CREW:
        for i in range(steps):
            s.put(f"{n}.{i}", wide, 140, 2, one(name, move, (i / steps) * .999 + .001, heading))

    def crane_(x0, x1, s0, s1):
        R.scaled(R.crane, 1, x0 - 864, s0 + SIZE[1] - 6, 960, -20, 238, 1066, 1376, 132, None, 125)
    s.put("crane", 512, 236, 2, crane_)

    def flag(x0, x1, s0, s1):
        x, z = x0 + 6, Z(s1 - 3, 0)
        tube([(x, 0, z), (x, 0, z + 84)], [2.4, 1.9], "timberz", 9, 1)
        ball((x, 0, z + 86), 3.6, "gold", 10)
        fl = [(x + 2 + u * 40, -5 * math.sin(u * 5), z + 82 - q * 27 - 5 * u * u) for u in np.linspace(0, 1, 14) for q in (0, 1)]
        mesh("flag", fl, [(2 * j, 2 * j + 1, 2 * j + 3, 2 * j + 2) for j in range(13)], "scarlet", True)
    s.put("flag", 56, 96, 2, flag)
    s.build()


def cut(names):
    for n, r in RECTS.items():
        if names(n):
            AT[n] = dict(at=[round(v, 1) for v in r], out=0)


def picture(kind, out):
    global KIND
    KIND = kind
    AT.clear()
    reset(lit=KIND == "painted")
    T.materials()
    T.relief_paints()
    plain("white", (232, 232, 232), .7, .10, .3, .25, dirty=.35)
    plain("wine", (116, 12, 20), .75, .14, .3, .25, dirty=.4)
    stone("clay", (170, 98, 62), (208, 134, 92), (228, 166, 122), scale=.03, rough=.75, bump=.3, dirt=(70, 28, 12), dirty=.8, worn=.5, reach=6)
    border = None
    if KIND in ("sheet", "cloths", "medals", "faces", "crew"):
        globals()[KIND]()
        if KIND != "crew":
            wall_behind()
    elif KIND == "room":
        SIZE[:] = [1920, 1080]
        T.room(*SIZE)
    else:
        T.gate(58, 614)
        border = (0, 0, 690, 792)
        g = T.green()
        next(g)
        if KIND != "gate":
            for o in bpy.data.objects:  # it only throws its shadow
                o.visible_camera = False
            T.wall(636, 1866, [("campaigns", T.campaigns), ("free", T.free_play), ("ranked", T.ranked)])
            next(g, None)
            border = (606, 214, 1920, 772)
    T.__dict__.get("lamps", light)(*T.LIGHT)
    cut(lambda n: True)
    with open(out.rsplit(".", 1)[0] + ".json", "w") as f:
        json.dump(dict(size=list(SIZE), scale=SCALE / 100, border=border, at=AT), f)
    if KIND == "painted":
        # (ONLY=free: one of them anew)
        for n in os.environ.get("ONLY", "campaigns free ranked").split():
            a = RECTS[n + "-relief"]
            render(out[:-4] + f"-{n}.png", SAMPLES, SCALE, border=(a[0] - 8, a[1] - 8, a[2] + 8, a[3] + 8))
    else:
        render(out, SAMPLES, SCALE, border=border)


if __name__ == "__main__":
    for k in KIND.split("+"):
        picture(k, OUT.replace("KIND", k))
