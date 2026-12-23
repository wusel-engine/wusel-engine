# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""What grows on the fields of the drink: vines on stakes (Romans), barley with long bristles (Egyptians). One plant (for
barley one tuft) stands on one point of the ground, in four stages while it grows, then ripe, then harvested.
blender -b --python fields3.py -- OUT vine|barley [times] [samples]"""
import os
import sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from garden3 import *
from works3 import purple

STAGES = ["grow0", "grow1", "grow2", "grow3", "ripe", "harvested"]


def soil(r, seed):
    """Loose earth round the roots."""
    q = random.Random(seed)
    earth = flat("soil", (52, 32, 14), (104, 70, 36), (160, 118, 68), .9, detail=6, bump=.8)
    for i in range(18):
        a, d = q.random() * 6.283, r * math.sqrt(q.random())
        egg((d * math.cos(a), d * math.sin(a), 0), (2.2 + q.random(), 2.0 + q.random(), .8 + .7 * q.random()), earth, a, .5, i)


def vine(n):
    """Two stakes with a rail between them; the plant climbs, grapes hang below the leaves."""
    soil(7, 3)
    wood = [M["plank"], M["beam"]]
    for y in (-9, 9):
        stick((0, y, 0), (.4, y, 27), 1.5, wood[y > 0], 1.3, .06, cut=M["cut"])
    for z in (14, 23):
        stick((.2, -12, z), (.2, 12, z + .8), .95, M["plank"], cut=M["cut"])
    bark = flat("bark", (40, 24, 12), (100, 66, 36), (166, 122, 76))
    share = (.22, .5, .8, 1, 1, .5)[n]
    trunk = smooth_line([(-1, 1, 0), (-2.4, -1, 7), (.4, 1.4, 14), (-1, 0, 23)], 6)
    k = max(4, int(len(trunk) * min(1, share * 1.3)))
    tube(trunk[:k], [1.9 - .9 * i / len(trunk) for i in range(k)], bark, 8)
    arms = []
    if share > .4:
        for m in (-1, 1):
            for z in (14, 23)[:1 + (share > .7 or n == 5)]:
                a = smooth_line([(-.8, 0, z - 1.4), (-1.6, m * 5, z + 1.4), (-1, m * 12 * min(1, share + .3), z + 1)], 5)
                tube(a, [1.0 - .1 * i / len(a) for i in range(len(a))], bark, 6)
                arms += a[2:]
    leaves = leafage()
    if n == 5:
        leaves = [flat("autumn0", (96, 70, 8), (170, 134, 30), (226, 196, 84)), flat("autumn1", (90, 40, 6), (158, 84, 20), (214, 142, 60)), leaves[2]]
    q = random.Random(7)
    places = arms or trunk[k // 2:k]
    for i in range((9, 34, 92, 120, 112, 30)[n]):
        p = places[int(q.random() * len(places))]
        w = 1.2 + 3.0 * share
        at = p + Vector((-w * .7 * q.random() + .6, (q.random() - .5) * 2 * w, (q.random() - .62) * 2 * w))
        leaf(at, (-.8 + .5 * q.random(), -.4 + .7 * (q.random() - .5), .5 + .5 * q.random()), 2.0 if n else 1.5, leaves[int(q.random() * 3)])
    if n in (3, 4):
        green_ = flat("unripe", (60, 96, 10), (128, 170, 40), (206, 230, 120), bump=.1)
        for i, (y, z) in enumerate(((-9, 21.6), (-1.4, 19.6), (7, 21.4), (-6, 11.6), (4.4, 10.8))):
            grapes((-4.6, y, z), purple() if n == 4 else green_, 1.0 if n == 4 else .8)


def barley(n):
    """A tuft of stalks; the ears nod when they are ripe."""
    soil(8, 5)
    q = random.Random(11)
    fresh = [flat(f"blade{i}", *c, .5, bump=.2) for i, c in enumerate((((30, 84, 6), (88, 158, 26), (180, 224, 92)), ((22, 64, 6), (64, 128, 20), (140, 196, 64))))]
    pale = [flat(f"ripe{i}", *c, .5, bump=.2) for i, c in enumerate((((156, 104, 14), (236, 192, 74), (255, 242, 166)), ((124, 78, 6), (204, 150, 40), (252, 220, 114))))]
    half = [flat("turning", (110, 110, 14), (182, 184, 54), (238, 236, 140), .5, bump=.2), fresh[0]]
    high = (4.5, 9.5, 16, 20, 21, 3.4)[n]
    mats = (fresh, fresh, fresh, half, pale, pale)[n]
    for i in range((22, 26, 30, 32, 32, 34)[n]):
        a, d = i * 2.4, 7.6 * math.sqrt((i + .4) / 32)
        o = Vector((d * math.cos(a), d * math.sin(a), 0))
        lean = Vector((math.cos(a), math.sin(a), 0)) * d * .3 + Vector((-1.6 + q.random() * 1.6, -1.2 + q.random() * 2, 0))
        h = high * (.82 + .3 * q.random())
        if n == 5:
            stick(o, o + lean * .2 + Vector((0, 0, h)), .75, mats[i % 2], .7, .02, 6)
            continue
        t = o + lean * (h / 21) + Vector((0, 0, h))
        tube([o, o.lerp(t, .6) - lean * .08, t], [.75, .65, .5], mats[i % 2], 5)
        for k in range(2 if n < 4 else 1):       # blades
            b = q.random() * 6.283
            e = o.lerp(t, .15 + .35 * k)
            w = Vector((math.cos(b), math.sin(b), 0))
            tube([e, e + w * h * .16 + Vector((0, 0, h * .3)), e + w * h * .36 + Vector((0, 0, h * .34))], [.8, .75, .1], mats[(i + k) % 2], 4)
        if n >= 2:                               # ears with bristles
            d_ = (lean.normalized() if lean.length > .1 else Vector((-1, 0, 0)))
            nod = (0, 0, .3, .7, 1.25)[n]
            u = (d_ * nod + Vector((0, 0, 1 - nod * .55))).normalized()
            m = [half[0], half[0], pale[0]][n - 2]
            tube([t, t + u * 1.8, t + u * 4.4, t + u * 5.4], [.5, 1.35, 1.1, .2], m, 6)
            s = u.cross(Vector((0, 0, 1)))
            s = s.normalized() if s.length > .1 else Vector((0, 1, 0))
            for k in (-1, 0, 1):
                stick(t + u * 3, t + u * 9.4 + s * k * 2.4 - Vector((0, 0, .6 * nod)), .3, m, .12, .02, 4)


if __name__ == "__main__":
    args = sys.argv[sys.argv.index("--") + 1:]
    out, who = args[:2]
    times, samples = int(args[2]) if len(args) > 2 else 4, int(args[3]) if len(args) > 3 else 40
    for number, stage_ in enumerate(STAGES):
        reset()
        stage.BALL.clear()
        paints()
        rnd.seed(5)
        globals()[who](number)
        finish(out, f"field-{who}-{stage_}", times, samples, 1.0, (100, 80), (40, 58))
