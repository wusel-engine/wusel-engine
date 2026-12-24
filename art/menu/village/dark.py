# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The picture of the saved game on the easel: a land that has gone dark. blender -b --python dark.py -- OUT.png [samples]"""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from houses import *


def mushroom(high=40, cap_=20, color=(.62, .2, .5)):
    tube("lime", ((0, 0, -1), (2, 1, high * .5), (0, 0, high)), [cap_ * .3, cap_ * .2, cap_ * .24], 10, tint=(.72, .66, .74))
    lathe("cloth", [(cap_ * .3, high - 1), (cap_, high - 3), (cap_ * 1.04, high), (cap_ * .86, high + cap_ * .34), (cap_ * .5, high + cap_ * .56), (.1, high + cap_ * .62)], 26, tint=color, vary=0)
    for i in range(9):
        w, t = i * 137.5, .25 + .6 * (i / 9)
        rock("lime", polar(w, cap_ * t * 1.02, high + cap_ * .62 * (1 - t ** 2.2)), (cap_ * .11, cap_ * .11, cap_ * .06), 1, 0, vary=0)


def temple():
    for i, s in enumerate((62, 50, 38, 26)):
        for a, b in around(-s, -s, s, s):
            ashlar("night", a, b, i * 17, i * 17 + 17, 8.5, 14, 8, None, [(1, 1, 1), (.8, .8, .9), (1.2, 1.1, 1.3)], lean=3, bevel=1.4)
        core("night", -s + 5, -s + 5, s - 5, s - 5, i * 17, i * 17 + 16)
    for i in range(12):
        box("slab", (-66 + i * 4.4, -10, 0), (5, 0, 0), (0, 20, 0), (0, 0, 5.4 * (i + 1)), .8, .3, tint=(.5, .42, .6))
    for s in (-1, 1):
        for x, y in ((-20, s * 20), (20, s * 20)):
            bent("bone_", (x, y, 66), (x * 1.5, y * 1.5, 92), (x * .7, y * .7, 116), [5, 4.6, 4, 3.2, 2.2, .6], 5)
    rock("spell", (0, 0, 92), (11, 11, 14), 1, .1, vary=0)


def spores():
    for k in range(12):
        rock("spell", (r(-10, 10), r(-10, 10), r(0, 3)), (r(1, 2),) * 3, 1, .1, vary=0)


fresh()
a = sys.argv[sys.argv.index("--") + 1:]
v = View(840, 528, 1.45)
old = extra
def more():
    old()
    material("night", [(26, 20, 34), (62, 48, 78), (118, 98, 138)], (.3, .3, .3), 7, (.3, .7), 1.0)
    material("bone_", [(120, 100, 90), (220, 204, 176)], (.4, .4, .2), 3)
    material("spell", [(120, 255, 90), (200, 255, 150)], (.2, .2, .2), 1, glow=3, crevice=0)
import base
base.extra = more
L = Land(v, [([(-20, 470), (200, 420), (430, 400), (560, 300)], 16)], [(560, 260, 150, 90)], None, [(80, -20, 260, 150, 60)],
         colors=dict(grass=[(34, 22, 30), (64, 40, 52), (88, 54, 62), (120, 76, 70)], earth=[(40, 26, 30), (84, 58, 54), (130, 96, 78)]))
put(thing("temple", temple), v.at(585, 250), size=1.05)
m = [thing(f"m{i}", mushroom, h, c, k) for i, (h, c, k) in enumerate(((46, 22, (.66, .12, .3)), (30, 15, (.42, .16, .62)), (62, 27, (.5, .1, .42))))]
L.keep_free(585, 230, 130, 120)
L.scatter(m, 34, 4, sizes=(.5, 1.1), near=[(110, 130, 130), (300, 110, 110), (790, 380, 90), (780, 90, 90), (120, 500, 60)])
L.scatter([thing("spores", spores)], 26, 6)
L.scatter([thing("crag", crag, 16, 6)], 7, 8)
for i in range(9):
    man("s4-roman-burner", "walk", (i * 3) % 12, L.at(150 + (i % 3) * 44 + (i // 3) * 26, 372 + (i // 3) * 30 - (i % 3) * 6), -8, RED)
put(thing("fl", flagpole, (.82, .08, .06)), L.at(330, 408), size=1.4)
for x, y in ((470, 330), (520, 352), (640, 372)):
    man("s4-trojan-burner", "walk", x % 12, L.at(x, y), 170, (80, 30, 110))
v.camera()
light((.8, -.5, -.8), 3.0, (1, .74, .60), .5, (.5, .42, .85), 3)
lamp(v.at(585, 250) + UP * 110 + FRONT * 20, 60000, (.45, 1, .3), 8)
render(a[0], v.w, v.h, int(a[1]) if len(a) > 1 else 12)
