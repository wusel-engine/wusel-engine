# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The carriers in their boats on the waterways of The Settlers II, for the four tribes of The Settlers IV.

    blender -b --python boats.py -- OUT TRIBE[,TRIBE] ACT[,ACT] [draft]      acts: walk (frame 0 rests), over

A boat looks along x, port is y, the water is z = 0; the origin lies amidships. There is room for a load before the rower
or behind him (`LOAD`). `over` is the rower with his oars alone, for the directions in which he hides the load."""
import math
import os
import sys
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cart import C, WOOD
from outfits import *

G = (.16, .9, .9)
LOOKS = {**BASE, **WOOD, **dict(
    # Romans: red pine with a goose's neck; Vikings: pale clinker, tarred; Mayans: a hollowed trunk with paint; Trojans: white and blue
    r1=C(188, 98, 42, vary=.45, grain=G, bump=.8), r2=C(150, 70, 30, vary=.45, grain=G, bump=.8), r3=C(104, 52, 26, vary=.4, grain=G),
    v1=C(190, 146, 92, vary=.4, grain=G, bump=.8), v2=C(118, 82, 54, vary=.45, grain=G, bump=.8), v3=C(82, 56, 38, vary=.4, grain=G),
    m1=C(150, 84, 44, vary=.5, grain=G, bump=1), m2=C(108, 56, 30, vary=.5, grain=G, bump=1), m3=C(206, 158, 62, vary=.3),
    t1=C(222, 214, 196, vary=.18, grain=G, bump=.4), t2=C(58, 88, 164, vary=.25), t3=C(156, 98, 54, vary=.4, grain=G, bump=.8),
    foam=C(226, 240, 246, vary=.1, glow=.2), bronze=C(214, 150, 54, shine=.6, rough=.3, vary=.15), jade=C(44, 164, 100, shine=.3, rough=.4), red=C(170, 44, 30, vary=.2),
    wet=C(196, 142, 78, vary=.25), inside=C(92, 60, 40, vary=.3, grain=G))}


def hull(s, half, beam, wall, rise, mats, rail, strakes=3, blunt=(2.6, 2.2), full=(.62, .72), planks=("inside",), m=34, keel=.62):
    """An open boat: planks that overlap, their inside, a floor, a rail. `rise`: how much higher stern and bow are."""
    u = np.linspace(-1, 1, m)
    k = (u > 0).astype(int)
    P, Q, R = np.array(blunt)[k], np.array(full)[k], np.array(rise)[k]
    wide = beam * np.maximum(1 - np.abs(u) ** P, 0) ** Q + .2
    high = wall + R * np.abs(u) ** 2.6
    line = lambda t, e, o: np.stack([u * half * (keel + (1 - keel) * t ** .55), e * np.maximum(wide * (1 - .5 * (1 - t) ** 2) + o, .1), -.6 + (high + .6) * t], 1)
    for e in (1, -1):
        for i in range(strakes):
            s.grid(np.array([line(i / strakes, e, .7), line((i + 1) / strakes, e, 0)])[::e], mats[i % len(mats)], closed=False)
        s.grid(np.array([line(t, e, -.8) for t in (.12, .4, .7, 1)])[::-e], "inside", closed=False)
        top = line(1, e, -.3)
        s.tube(top[::2], [(.95, .8)] * len(top[::2]), rail, 7, 1, straight=True)
    low = np.array([line(.16, e, -.8) for e in (1, -1)]) + (0, 0, .3)
    s.grid(low, planks[0], closed=False, soft=False)
    return lambda x: (float(np.interp(x / half, u, wide)), float(np.interp(x / half, u, high)))


def bench(s, at, x, mat, z=5.0):
    w, _ = at(x)
    s.box(V(x, 0, z), (3.6, 2 * w - 1.2, 1.0), mat)


def ribs(s, at, xs, mat):
    for x in xs:
        w, h = at(x)
        s.tube([V(x, w - .9, h - .4), V(x, w * .8, 2.4), V(x, 0, .9), V(x, -w * .8, 2.4), V(x, -w + .9, h - .4)], [.6] * 5, mat, 6, 3)


BODY = dict(mayan=SLIGHT4)         # who is no average man


def person(s, tribe, pose, at, facing=0):
    """Puts somebody into the boat; gives back his body and what turns its points into those of the boat."""
    b = Body(BODY.get(tribe, MAN4), pose)
    first = len(s.verts)
    DRESS[tribe](s, b)
    R, t = turn(facing), V(*at)
    for i in range(first, len(s.verts)):
        s.verts[i] = s.verts[i] @ R.T + t
    return b, lambda p: R @ p + t


def dress_roman(s, b):
    face(s, b, brow="hair", nose=1.1)
    hair(s, b, style="cap", thick=.95, ridge=.5, waves=14)
    limbs(s, b, shoes="sandals", sleeve=("team", .55, .8), trim="hem")
    tunic(s, b, "team", low=-1.6)
    ring(s, b, .06, 5.7, 6.2, .6, 1.2, "strap")


def dress_viking(s, b):
    face(s, b, brow="hair", nose=1.15)
    limbs(s, b, shoes="boots", cuffs="leather", leggings=("trousers", 1.3, .4))
    tunic(s, b, "team", low=-1.4)
    vest(s, b, "leather", gap=22, out=.5)
    ring(s, b, .08, 5.7, 6.2, .8, 1.4, "strap")
    cone(s, b, "leather", 5.6, fur="white")
    beard(s, b, "hair", 1.0)


def dress_mayan(s, b):
    face(s, b, nose=1.1, eyes="slit")
    hair(s, b, style="cap", ridge=.75, waves=13)
    headband(s, b, "team", .42, 1.4, .9)
    tail(s, b, "jade", [(-.6, .2, .7), (-.9, .3, 1.5), (-1.5, .4, 2.0)], (.5, 1.1, .3), .45)
    limbs(s, b, shoes="bare", cuffs="gold")
    trunk(s, b, CHEST, "skin")
    muscles(s, b)
    kilt(s, b, "team", low=-1.6, top=.18)


def dress_trojan(s, b):
    face(s, b, brow="hair")
    hair(s, b, style="cap", thick=1.3, ridge=.6)
    limbs(s, b, shoes="boots", sleeve=("team", .6, .8), leggings=("trousers", 1.35, .5))
    tunic(s, b, "team", low=-2.6)
    ring(s, b, .08, 5.6, 6.1, .6, 1.2, "strap")
    headband(s, b, "white", .40, 1.4, .95)


DRESS = dict(roman=dress_roman, viking=dress_viking, mayan=dress_mayan, trojan=dress_trojan)
PEOPLE_ = dict(roman=ROME4, viking=VIKING, mayan={**MAYA, "team": dict(color="team", vary=.05, bright=.92)}, trojan=TROY)


def splash(s, p, k):
    if k > 0:
        for i in range(5):
            a = i * 2.4
            s.blob(V(p[0] + 2.4 * k * math.cos(a), p[1] + 2.0 * k * math.sin(a), .3 + .3 * (i % 2)), (1.1 * k + .3, 1.0 * k + .3, .6), "foam", n=(5, 7))


def oar(s, grip, lock, long, shaft, blade_, dip, r=.62, wide=1.7):
    """From the hand over the rowlock into the water."""
    d = unit(lock - grip)
    end = lock + d * long
    s.rod(grip - d * 1.4, end, r, shaft, r * .85, 7)
    R = axes(d)
    s.tube([end - d * 1, end + d * 2.0, end + d * 6.4, end + d * 7.6], [(.5, .5), (wide, .4), (wide * 1.05, .35), (wide * .7, .3)], blade_, 8, 2, side=unit(np.cross(d, UP)) if dip < .5 else R[:, 2])
    splash(s, end + d * 5, dip)


def pulling(t):
    """Where the hands of somebody are who pulls two oars: how far from him, how high, how much of the blade is in the water."""
    if t is None:
        return .35, .4, 0
    w = 2 * math.pi * t
    return .5 + .5 * math.cos(w), .5 + .5 * math.sin(w), max(0, math.sin(w)) ** .6


def two_oars(s, tribe, at, t, x, seat, mats, long=19.0, only=False):
    """Sits with his back to the bow and pulls: the hands go to the stern low, and high in the water back to him."""
    out, high, dip = pulling(t)
    reach = 5.0 + 6.4 * out
    lean = -10 + 30 * out
    z = 4.2 + 1.7 * high            # over his seat
    grips = {}
    hands = {}
    for k, m in (("L", 1), ("R", -1)):
        hands["hand" + k] = ("world", reach, m * 3.4, 15.2 - 8.4 + z)
        grips[k] = V(x - reach, -m * 3.4, seat + z)
    pose = dict(root=(0, 0, -8.4), lean=lean * .55, bend=lean * .45, nod=-lean * .4, footL=(10.0, 3.0, 2.2, -8, 8), footR=(10.0, -3.0, 2.2, -8, -8), elbowL=(-.4, 1, -.6), elbowR=(-.4, -1, -.6), **hands)
    b, there = person(s, tribe, pose, (x, 0, seat - 6.8), 180)
    for k, m in (("L", 1), ("R", -1)):
        hand = there(b.hand(k)[0])
        w, h = at(x - 6.4)
        lock = V(x - 6.4, -m * (w + .2), h + 1.4)
        if not only:
            s.rod(lock - V(0, 0, 2.4), lock + V(0, 0, 1.0), .5, mats[2], n=6)
        # the blade is in the water where the lever has it, not deeper
        d = unit(lock - hand)
        want = -.4 if dip > .15 else 3.2
        d = unit(V(d[0], d[1], (want - lock[2]) / (long + 4)))
        oar(s, lock - d * np.linalg.norm(lock - hand), lock, long, mats[0], mats[1], dip)


def paddling(s, tribe, at, t, x, mats):
    """Kneels and strikes the water left and right in turn; mats: the shaft, its knob, the blade."""
    q = 0 if t is None else (t * 2) % 1
    m = 1 if t is None or t < .5 else -1
    stroke = smooth(.1, .62, q)                                       # from before him to behind
    up = 1 - smooth(.0, .16, q) + smooth(.62, .86, q)
    dip = 0 if t is None else float((1 - up) > .5)
    if t is None:
        m, stroke, up = 1, .15, 1.0
    low = V(x + 11.5 - 10 * stroke, m * (at(x)[0] + 1.6), 8.6 + 4.6 * up)
    top = V(x + 8.6 - 5.5 * stroke, m * 1.8, 19.6 + 2.4 * up)
    a, c = ("L", "R") if m > 0 else ("R", "L")
    g = 2.0                                                           # what lies under his knees
    w = lambda p: ("world", p[0] - x, p[1], p[2] - g)
    pose = dict(root=(-1.5, 0, -8.6), lean=6 + 9 * (1 - stroke), bend=8, twist=m * (-16 + 30 * stroke), nod=-6, footL=(-6.0, 3.4, 1.0, 62, 4), footR=(-6.0, -3.4, 1.0, 62, -4), **{"hand" + a: w(low), "hand" + c: w(top)})
    b, there = person(s, tribe, pose, (x, 0, g))
    p, q_ = there(b.hand(c)[0]), there(b.hand(a)[0])
    d = unit(q_ - p)
    end = q_ + d * 9.5
    end[2] = max(end[2], 1.6)
    d = unit(end - p)
    s.rod(p - d * 1.2, end, .6, mats[0], n=7)
    s.box(p - d * 1.4, (1.2, 3.4, 1.0), mats[1], axes(d) @ turn(0, 90), True)
    s.tube([end - d * 1, end + d * 1.6, end + d * 4.6, end + d * 6.0], [(.6, .5), (2.0, .4), (2.1, .4), (.9, .3)], mats[2], 8, 2, side=V(0, 1, 0))
    splash(s, end + d * 2, dip)


def pushing(s, tribe, at, t, x, g, mats, hull_):
    """Stands on something as high as g and pushes one long oar; mats: the shaft, the blade, the pin at which it turns."""
    out, high, dip = pulling(t)
    push = 1 - out if t is not None else .4
    reach = 5.4 + 5.6 * push
    z = 17.5 + 1.6 * high
    hands = dict(handL=("world", reach + .8, -1.4, z), handR=("world", reach - .8, -4.6, z + .5))
    pose = dict(root=(-1.2 + 3.4 * push, 0, -1.6), lean=2 + 14 * push, bend=4 + 6 * push, twist=-12, nod=-6, footL=(5.4, 3.0, 0, 0, 8), footR=(-4.4, -3.4, 0, 14 * push, -20), elbowL=(-.4, 1, -.6), elbowR=(-.4, -1, -.4), **hands)
    b, there = person(s, tribe, pose, (x, 0, g))
    hand = there((b.hand("L")[0] + b.hand("R")[0]) / 2)
    w, h = at(x + 5)
    lock = V(x + 5, -(w + .4), h + 5.0)
    if hull_:
        s.rod(lock - V(0, 0, 6.4), lock + V(0, 0, .8), .8, mats[2], n=7)
    d = unit(lock - hand)
    want = -.4 if dip > .15 else 3.0
    d = unit(V(d[0], d[1], (want - lock[2]) / 21))
    oar(s, lock - d * (np.linalg.norm(lock - hand) + 2), lock, 17, mats[0], mats[1], dip, .75, 2.0)


def roman(s, t, hull_=True, man=True):
    """A small boat of pine with a stern that ends in the neck of a goose."""
    at = SHAPES["roman"](s if hull_ else Shape())
    if hull_:
        for x in (-12, 2):
            bench(s, at, x, "r1")
        ribs(s, at, (-18, -6, 9, 18), "r3")
        s.tube([V(-23.6, 0, 9), V(-26.4, 0, 14), V(-27.4, 0, 19), V(-25.6, 0, 23), V(-22.4, 0, 24.4)], [1.5, 1.4, 1.2, 1.2, 1.4], "white", 9, 4)
        s.tube([V(-22.4, 0, 24.4), V(-19.4, 0, 23.0)], (1.1, .3), "bronze", 7, 2)
        s.tube([V(24.0, 0, 7.6), V(27.6, 0, 10.6), V(28.4, 0, 13.4)], [1.4, 1.1, .8], "r3", 8, 3)
        for e in (1, -1):                      # an eye at the bow
            w, h = at(18.5)
            s.blob(V(18.5, e * (w + .3), h - 2.4), (1.5, .5, 1.2), "white", n=(6, 9))
            s.blob(V(18.7, e * (w + .7), h - 2.4), (.7, .4, .7), "black", n=(5, 7))
    if man:
        two_oars(s, "roman", at, t, 2.0, 5.8, ("wet", "red", "r3"), only=not hull_)


def viking(s, t, hull_=True, man=True):
    """A narrow boat of overlapping planks, bow and stern alike drawn up, a dragon before."""
    at = SHAPES["viking"](s if hull_ else Shape())
    if hull_:
        for x in (-12, 2):
            bench(s, at, x, "v1", 5.4)
        ribs(s, at, (-18, -6, 9, 17), "v3")
        s.tube([V(23, 0, 10.4), V(27, 0, 15), V(28.4, 0, 20.4), V(27.0, 0, 25), V(29.2, 0, 27.6)], [1.7, 1.6, 1.4, 1.4, 1.7], "v2", 9, 4)
        s.tube([V(28.6, 0, 27.8), V(31.4, 0, 27.2), V(33.6, 0, 25.6)], [1.9, 1.5, .9], "v2", 8, 3)
        for e in (1, -1):
            s.tube([V(27.6, e * 1.0, 28.8), V(25.6, e * 1.7, 31.4)], (.7, .2), "white", 6, 2)
        s.tube([V(-23, 0, 10.4), V(-27, 0, 15), V(-28.2, 0, 20), V(-26.2, 0, 23.6), V(-23.6, 0, 22.4), V(-24.4, 0, 20.4)], [1.7, 1.6, 1.3, 1.1, .9, .6], "v2", 9, 4)
        for i, (x, mat) in enumerate(((-13, "red"), (13, "bronze"))):   # a shield on each side of the rower
            for e in (1, -1):
                w, h = at(x)
                s.lathe(V(x, e * (w + .5), h - .4), turn(0, 0, -90 * e), [(.1, 1.5), (3.6, 1.0), (4.2, 0), (.1, -.3)], mat, 14)
                s.blob(V(x, e * (w + 2.0), h - .4), (1.0, .7, 1.0), "metal", n=(6, 8))
    if man:
        two_oars(s, "viking", at, t, 2.0, 6.2, ("v1", "v1", "v3"), 20, only=not hull_)


def mayan(s, t, hull_=True, man=True):
    """A hollowed trunk with a jaguar's head before; its man kneels and strikes the water left and right in turn."""
    at = SHAPES["mayan"](s if hull_ else Shape())
    if hull_:
        s.blob(V(28, 0, 9.4), (4.2, 3.4, 3.6), "m3", n=(9, 13))
        s.blob(V(31.4, 0, 8.2), (2.2, 2.2, 1.9), "white", n=(7, 10))
        for e in (1, -1):
            s.blob(V(26.6, e * 2.8, 12.4), (1.0, .8, 1.3), "m3", n=(6, 8))
            s.blob(V(30.6, e * 1.7, 10.6), (.7, .6, .7), "jade", n=(6, 8))
        s.blob(V(33.2, 0, 9.0), (.7, 1.0, .7), "black", n=(5, 7))
        for x, mat in ((-19, "red"), (-15.6, "m3"), (15.6, "m3"), (19, "red")):   # painted bands
            w, h = at(x)
            s.tube([V(x, w * .74, .4), V(x, w + .4, h * .55), V(x, w + .2, h - .2)], [(.9, .5)] * 3, mat, 7, 2, side=V(1, 0, 0))
            s.tube([V(x, -w * .74, .4), V(x, -w - .4, h * .55), V(x, -w - .2, h - .2)], [(.9, .5)] * 3, mat, 7, 2, side=V(1, 0, 0))
        s.tube([V(-25, 0, 7.4), V(-29, 0, 9.6), V(-31, 0, 13)], [2.4, 1.8, .8], "m1", 9, 3)
    if man:
        paddling(s, "mayan", at, t, -9.0, ("m3", "m2", "m3"))


def trojan(s, t, hull_=True, man=True):
    """A white and blue boat with an eye and a curled stern; its man stands and pushes one long oar."""
    at = SHAPES["trojan"](s if hull_ else Shape())
    if hull_:
        for x in (-2, 12):
            bench(s, at, x, "t3")
        ribs(s, at, (-18, -8, 5, 18), "t3")
        s.box(V(-13, 0, 2.6), (13, 11, 1.2), "t3")
        s.tube([V(-23, 0, 8.4), V(-27, 0, 12), V(-28.6, 0, 17), V(-26.6, 0, 21), V(-23.4, 0, 20.4), V(-23.2, 0, 18.2)], [1.6, 1.5, 1.3, 1.2, 1.0, .7], "t2", 9, 4)
        s.tube([V(24, 0, 7.6), V(28.4, 0, 11.4), V(29.4, 0, 16)], [1.5, 1.3, 1.1], "t2", 9, 3)
        s.blob(V(29.4, 0, 17.4), (1.6, 1.6, 1.8), "bronze", n=(8, 10))
        for e in (1, -1):
            w, h = at(18)
            s.blob(V(18, e * (w + .3), h - 2.6), (2.0, .5, 1.4), "white", n=(6, 9))
            s.blob(V(18.2, e * (w + .8), h - 2.6), (.9, .4, .9), "t2", n=(5, 7))
    if man:
        pushing(s, "trojan", at, t, -13.0, 3.2, ("t3", "t2", "t2"), hull_)


SHAPES = dict(
    roman=lambda s: hull(s, 25, 8.6, 7.0, (3.4, 2.2), ("r1", "r2", "r1"), "r3", full=(.5, .72)),
    viking=lambda s: hull(s, 25, 7.8, 7.2, (4.6, 4.6), ("v1", "v2", "v1", "v2"), "v3", 4, blunt=(2.2, 2.2), full=(.74, .74)),
    mayan=lambda s: hull(s, 27, 7.2, 7.2, (1.4, 2.4), ("m1", "m2"), "m2", 2, blunt=(4.4, 3.4), full=(.55, .6), keel=.82),
    trojan=lambda s: hull(s, 25, 8.4, 7.0, (3.0, 2.6), ("t2", "t1", "t1"), "t2", blunt=(3.0, 2.2), full=(.55, .7)))
TRIBES = dict(roman=roman, viking=viking, mayan=mayan, trojan=trojan)
LOAD = dict(roman=(13, 3), viking=(13, 3), mayan=(8, 2.6), trojan=(5, 3))   # x and z of the load
FRAMES = 12
MORE = dict(cell=(128, 104), point=(64, 66), sharp=.45, crease=.34, reach=3)


def shapes(tribes_, tribe, act, frames):
    out, veils = [], []
    for t in frames:
        s = Shape()
        tribes_[tribe](s, t, act == "walk", True)
        out.append(s)
        if act == "over":                      # the boat hides his legs
            v = Shape()
            tribes_[tribe](v, t, True, False)
            v.names, v.mats = ["mask"], [0] * len(v.mats)
            veils.append(v)
    return out, veils or None


def main(tribes_, looks_, manner, more, frames=FRAMES):
    """Paints the boats whose tribes are in the arguments; looks_: of what each of them is made."""
    import paint
    a = sys.argv[sys.argv.index("--") + 1:]
    out, names, which, draft = a[0], a[1].split(","), a[2].split(","), a[-1] == "draft"
    os.makedirs(out, exist_ok=True)
    frames = [None] + [i / frames for i in range(frames)]
    if draft:
        frames = frames[:1] + frames[1::3]
    for tribe in names:
        for act in which:
            drawn, veils = shapes(tribes_, tribe, act, frames)
            looks = {**looks_[tribe], "mask": dict(mask=True)}
            body, grey, fallen = paint.sheet(drawn, looks, manner, f"{out}/{manner}-{tribe}-rower-{act}", 2 if draft else 3, headings=paint.HEADINGS, masks=veils, **more)
            np.savez_compressed(f"{out}/{manner}-{tribe}-rower-{act}{'-draft' if draft else ''}.npz", body=body, grey=grey, shadow=fallen, point=more["point"])
            print("done", tribe, act, flush=True)


if __name__ == "__main__":
    main(TRIBES, {k: {**LOOKS, **v} for k, v in PEOPLE_.items()}, "s4", MORE)
