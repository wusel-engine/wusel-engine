# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""What people hold in their hands: goods, tools and weapons."""
import math
import numpy as np
from figure import UP, V, turn, unit


def axes(along, up=UP):
    """A frame with x along something and z as near as possible to `up`."""
    x = unit(np.asarray(along, float))
    y = np.cross(up, x)
    y = unit(y) if np.linalg.norm(y) > .05 else unit(np.cross(V(1, 0, 0), x))
    return np.stack([x, y, np.cross(x, y)], 1)


def bar(s, at, R, mat, size=1.0):
    """A cast bar, narrower above."""
    l, w, h = 5.6 * size, 2.2 * size, 1.6 * size
    p = [[V(x, y * k, z) for x, y in ((-l * q, -w), (l * q, -w), (l * q, w), (-l * q, w))] for z, k, q in ((-h, 1, 1), (h, .62, .86))]
    s.grid(np.array([[at + R @ v for v in r] for r in p]), mat, soft=False, caps=(0, 1))


def heap(s, at, R, mats, size=1.0, n=9, seed=3, flat=.6, lump=(1.0, 1.7), rough=.25):
    rnd = np.random.RandomState(seed)
    for i in range(n):
        a, q = i * 2.4, 2.9 * size * math.sqrt((i + .3) / n)
        s.blob(at + R @ V(q * math.cos(a), q * math.sin(a), flat * (2.4 * size - q)), rnd.uniform(*lump, 3) * size, mats[i % len(mats)], turn(rnd.rand() * 360, rnd.rand() * 90), (5, 7), rough=rough, seed=i)


def flask(s, at, R, fill, glass="glass", size=1.0):
    """A round bottle with a neck; `at` is the neck, where the hand holds it."""
    k = size
    s.lathe(at, R, [(.1, -5.6 * k), (1.6 * k, -5.3 * k), (2.6 * k, -4.1 * k), (2.7 * k, -3.0 * k), (1.9 * k, -1.7 * k), (.95 * k, -.9 * k)], fill, 14)
    s.lathe(at, R, [(1.3 * k, -1.2 * k), (.85 * k, -.5 * k), (.8 * k, 1.5 * k), (1.35 * k, 1.9 * k), (1.1 * k, 2.1 * k), (.3 * k, 1.6 * k)], glass, 12)


def bowl(s, at, R, mat, fill, size=1.0):
    k = size
    s.lathe(at, R, [(.1, -1.6 * k), (1.5 * k, -1.4 * k), (2.9 * k, .1 * k), (3.3 * k, 1.5 * k), (2.8 * k, 1.5 * k), (2.5 * k, .8 * k)], mat, 18)
    s.lathe(at, R, [(2.7 * k, .9 * k), (1.4 * k, 1.35 * k), (.05, 1.5 * k)], fill, 14)


def drops(s, a, b, mat, t, size=.75, n=7, spread=.5):
    """Something poured from a to b; t = 0 begins, 1 has all fallen."""
    for i in range(n):
        k = (i + .5) / n
        if t < .5 and k > t * 2 or t >= .5 and k < (t - .5) * 2:
            continue
        p = a + (b - a) * k + V(math.sin(i * 2.3) * spread * k, math.cos(i * 1.7) * spread * k, .6 * math.sin(math.pi * k))
        s.blob(p, (size, size, size * 1.7), mat, n=(5, 6))


def puff(s, at, mats, t, size=1.0, high=9.0):
    """Coloured smoke that rises, spreads and goes. t: 0 to 1."""
    if not 0 < t < 1:
        return
    for i in range(9):
        k = t * 1.35 - i * .06
        if not .03 < k < 1:
            continue
        a = i * 2.4
        r = (.5 + 2.6 * k) * .7
        s.blob(at + V(math.cos(a) * r, math.sin(a) * r, high * k), (1.7 * size * math.sin(math.pi * min(k * 1.05, 1)) + .3,) * 3, mats[i % len(mats)], n=(6, 8), rough=.15, seed=i)


def ham(s, at, along, size=1.0, mat="meat", bone="bone", cut="meatcut"):
    """A haunch with its bone."""
    R = axes(along)
    k = size
    s.lathe(at, R @ turn(0, 90), [(.1, -5.2 * k), (2.6 * k, -5.0 * k), (3.5 * k, -3.4 * k), (3.3 * k, -.6 * k), (2.2 * k, 2.4 * k), (1.1 * k, 4.6 * k), (.7 * k, 5.2 * k)], mat, 16)
    s.lathe(at, R @ turn(0, 90), [(.05, -5.45 * k), (1.0 * k, -5.4 * k)], bone, 10)
    s.lathe(at, R @ turn(0, 90), [(1.0 * k, -5.4 * k), (2.5 * k, -5.1 * k)], cut, 14)
    s.rod(at + R @ V(4.8 * k, 0, 0), at + R @ V(7.4 * k, 0, 0), .75 * k, bone)
    for e in (1, -1):
        s.blob(at + R @ V(7.6 * k, e * .55 * k, 0), (.8 * k,) * 3, bone, n=(6, 8))


def deer(s, at, yaw=0.0, coat="deer", belly="bone", antler="antler"):
    """A dead roe on its side, its legs to +x of its own frame."""
    R = turn(yaw)
    p = lambda *v: at + R @ V(*v)
    s.tube([p(0, -6.5, 2.6), p(0, -3.5, 3.0), p(-.3, 1, 2.8), p(0, 4.8, 3.0)], [(2.6, 2.2), (3.3, 2.7), (3.0, 2.5), (2.9, 2.5)], coat, 12, 4, side=V(1, 0, 0))
    s.tube([p(0, 4.6, 3.2), p(-1.8, 8.0, 3.0), p(-2.6, 10.0, 2.2)], [2.0, 1.45, 1.3], coat, 10, 3)
    s.tube([p(-2.8, 9.6, 2.4), p(-1.0, 11.4, 1.7), p(.6, 12.4, 1.2)], [1.6, 1.3, .7], coat, 10, 3)
    for e in (0, 1):
        s.tube([p(-3.4, 10.0, 2.6 + e), p(-5.6, 11.4, 3.2 + 2 * e), p(-7.0, 10.6, 3.6 + 3 * e)], [.45, .4, .25], antler, 6, 2)
    for y, a in ((-5.6, -.4), (-4.4, .1), (3.4, .1), (4.6, .5)):
        s.tube([p(1.6, y, 2.6), p(4.8, y + a * 3, 3.4 + a), p(8.6, y + a * 6, 2.4 + a * 1.5)], [1.15, .7, .5], coat, 7, 2)
    s.blob(p(1.6, -1, 2.4), (1.6, 3.6, 1.7), belly, R, (8, 10))


def bow(s, hand, up, fwd, size=9.5, pull=0.0, wood="bow", string="string", thick=.95, tips=None):
    """A bow held at its middle. Returns the point where the string is held."""
    up, fwd = unit(np.asarray(up, float)), unit(np.asarray(fwd, float))
    bend = 2.6 + pull * .28
    size = size - pull * .1
    t = lambda e: hand + up * e * size - fwd * bend
    s.tube([t(1) + fwd * 1.0 + up * .8, t(1), hand + up * size * .55 - fwd * .5, hand + fwd * .5, hand - up * size * .55 - fwd * .5, t(-1), t(-1) + fwd * 1.0 - up * .8],
           [thick * .45, thick * .65, thick, thick * 1.15, thick, thick * .65, thick * .45], wood, 7, 4)
    nock = hand - fwd * (bend + pull)
    for e in (1, -1):
        s.rod(t(e), nock, .3, string, n=5)
        if tips:
            s.blob(t(e), (.9,) * 3, tips, n=(6, 7))
    return nock


def arrow(s, nock, fwd, length=11.0, shaft="shaft", feather="feather", point="metal"):
    f = unit(np.asarray(fwd, float))
    s.rod(nock, nock + f * length, .38, shaft, n=5)
    s.rod(nock + f * length, nock + f * (length + 2.0), .8, point, .05, n=6)
    R = axes(f)
    for a in (0, 120, 240):
        d = R @ turn(0, 0, a) @ UP
        s.tube([nock + f * .3 + d * .5, nock + f * 1.6 + d * .8, nock + f * 2.8 + d * .3], [(.3, .7), (.25, .8), (.2, .3)], feather, 6, 2)


def quiver(s, b, mat="quiver", band="strap", feather="feather", side=-1, n=4, at=(-5.0, 0, 0.2), tilt=30, size=.8):
    """On the back, its mouth over a shoulder."""
    p = b.middle + b.C @ V(at[0] - b.b["chest"][0] * .1, at[1], at[2])
    R, k = b.C @ turn(0, 0, side * -tilt), size
    s.lathe(p, R, [(.1, -7.6 * k), (1.7 * k, -7.4 * k), (2.0 * k, 0), (2.35 * k, 3.6 * k), (1.8 * k, 3.6 * k), (1.5 * k, 2.8 * k)], mat, 14)
    for z in (-5.5 * k, 2.4 * k):
        s.lathe(p, R, [(1.9 * k, z - .5), (2.4 * k, z - .4), (2.5 * k, z + .4), (2.0 * k, z + .5)], band, 14, soft=False)
    for i in range(n):
        a = i * 2.4
        q = p + R @ V(math.cos(a) * .95 * k, math.sin(a) * .95 * k, 3.0 * k)
        d = R @ V(math.cos(a) * .08, math.sin(a) * .08, 1)
        s.rod(q, q + d * 2.6 * k, .35, "shaft", n=5)
        s.tube([q + d * 1.7 * k, q + d * 3.0 * k, q + d * 4.4 * k], [(.55, .5), (1.0 * k, .55), (.5, .35)], feather, 7, 2)


def tool(s, hand, along, length, wood="wood", r=.62, back=.35):
    """A handle through the hand; returns its far end and the frame there."""
    d = unit(np.asarray(along, float))
    s.rod(hand - d * length * back, hand + d * length * (1 - back), r, wood, n=7)
    return hand + d * length * (1 - back), axes(d)
