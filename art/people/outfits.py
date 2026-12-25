# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The list of all figures, and what the people of a tribe have in common: colours, clothes, hats, things in their hands."""
import math
import os
import sys
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import acts
from dress import *
from figure import MAN, MAN4, SLIGHT4, WOMAN, Body, Shape, V, ring, strap, trunk, turn
from goods import *
from moves import *

C = lambda *c, **k: dict(color=c, **k)
BASE = dict(team=dict(color="team", vary=.05), skirt=dict(color="team", vary=.05, bright=1.45), eye=C(200, 180, 160, vary=0), dark=C(22, 14, 10, vary=0), mouth=C(120, 50, 36, vary=0), sole=C(70, 38, 18), strap=C(126, 70, 28), boots=C(110, 58, 24, shine=.05),
            shoes=C(110, 58, 26), leather=C(120, 66, 28), leather2=C(74, 40, 20), wicker=C(196, 116, 36, vary=.22, grain=(.6, .6, 2.2), bump=.5), wicker2=C(150, 80, 22), coal=C(40, 38, 44, shine=.12, rough=.4, vary=.4),
            bark=C(150, 78, 28, vary=.35, grain=(.5, .5, .5), bump=.6), cut=C(250, 190, 84), plank=C(238, 160, 44, vary=.16), plank2=C(214, 132, 30, vary=.16), metal=C(168, 176, 190, shine=.5, rough=.3, vary=.05),
            gold=C(230, 176, 40, shine=.5, rough=.3, vary=.05), wood=C(170, 96, 36), black=C(48, 42, 42), white=C(236, 232, 222, vary=.05))
F = {}


def figure(name, manner, build, looks, moves, **scale):
    def add(dress):
        F[name] = dict(manner=manner, build={**build, **scale}, looks={**BASE, **looks}, dress=dress, moves=moves)
        return dress
    return add


# --- moves of the charcoal burner

LOGHOLD = dict(handR=(2.6, -3.4, 1.2), elbowR=(.2, -1, -1))


def shoulder_load(b, t):
    """One hand holds what lies on the shoulder, the other swings."""
    return LOGHOLD


STRAPS = dict(handL=(5.4, 3.2, -2.6), handR=(5.4, -3.2, -2.6), elbowL=(-.3, 1, -1), elbowR=(-.3, -1, -1))


def cycle(n, f):
    """Frame 0 stands, the others walk."""
    return lambda b: [f(b, None)] + [f(b, i / (n - 1)) for i in range(n - 1)]


def walking(n, load=None, **more):
    def f(b, t):
        t = None if t is None else start(b, t)
        hands = load(b, t) if load else {}
        p = stand(b, **hands) if t is None else walk(b, t, hands=hands, **more)
        return p, dict(load=load.__name__ if load else None)
    return cycle(n, f)


def log_load(b, t):
    return LOGHOLD


def plank_load(b, t):
    return LOGHOLD


def basket_load(b, t):
    return STRAPS


def lift_log(n):
    """Bends down, takes the log and brings it to the shoulder."""
    def f(b):
        out = []
        for i in range(n):
            t = i / (n - 1)
            low, up = acts.bow_down(b), stand(b, **LOGHOLD, handL=(5.5, 3.4, -1.5))
            half = blend(low, up, .55)
            half.update(handL=("world", 8.5, 2.8, 14), handR=("world", 7.5, -2.8, 15))
            p = path(((0, stand(b)), (.45, low), (.58, low), (.8, half), (1, up)), t)
            g = None if t < .5 else (t - .5) / .5
            out.append((p, dict(load="log_lift" if g is not None else None, t=g)))
        return out
    return f


def lift_basket(n):
    """Swings the basket from the ground on the back."""
    def f(b):
        out = []
        for i in range(n):
            t = i / (n - 1)
            low = dict(acts.bow_down(b, .75, 6.5, 6.5, 2.2), side=0)
            swing = stand(b, side=-10, twist=-38, lean=8, bend=10, handL=(4.6, -1, -4.5), handR=(1.0, -7.0, -5.0))
            up = stand(b, **STRAPS)
            p = path(((0, low), (.18, low), (.62, swing), (1, up)), t)
            out.append((p, dict(load="basket_lift", t=t)))
        return out
    return f


BURNER = dict(s3=dict(walk=walking(12), walk_log=walking(12, log_load, swing=.65), walk_coal=walking(12, basket_load, lean=15, twist=4), take_log=lift_log(9), take_coal=lift_basket(7)),
              s4=dict(walk=walking(13), walk_plank=walking(13, plank_load, swing=.65), walk_coal=walking(13, basket_load, lean=15, twist=4), take_plank=lift_log(9), take_coal=lift_basket(7)))


def grip(s, b, on, along):
    """The right hand around the planks on the shoulder, for large pictures: the palm below, the fingers up their outer side."""
    y = unit(np.cross(UP, along))
    R = np.stack([along, y, np.cross(along, y)], 1)
    at = on + along * (b.hand("R")[0] - on).dot(along)
    s.blob(at + R @ V(0, -.5, -1.9), (2.0, 1.9, 1.0), "skin", R, (8, 12))
    for i in range(4):
        q = (i - 1.5) * .98
        s.tube([at + R @ V(q, *p) for p in ((-.9, -1.9), (-2.5, -1.6), (-2.75, -.1), (-2.55, 1.0), (-1.7, 1.55))], (.62, .62, .58, .54, .46), "skin", 9, 3)


def loads(s, b, x, fill="coal", slat=False, bmat="wicker", n=1, size=1.0):
    """What the burner has with him."""
    k, t = x.get("load"), x.get("t")
    along = b.C @ unit(V(1, -.10, .16))
    on = b.middle + b.C @ V(-1.0, -3.9, 3.0)
    wood = (lambda p, a: planks(s, p, a, 24)) if x.get("plank") else (lambda p, a: log(s, p, a, 23, 2.5, n=n))
    if k in ("log_load", "plank_load"):
        wood(on, along)
        if FRIENDLY[0] and x.get("plank"):
            grip(s, b, on, along)
    elif k == "log_lift":
        h = (b.arms["L"][2] + b.arms["R"][2]) / 2
        w = smooth(.45, 1, t)
        a = unit(V(.05, 1, 0) * (1 - w) + along * w * 1.02 + V(0, 0, .5) * w * (1 - w))
        wood((h + V(.6, 0, -.6)) * (1 - w) + on * w, a)
    elif k == "basket_load":
        basket(s, b, bmat, fill, size, slat=slat)
    elif k == "basket_lift":
        w = smooth(.12, .95, t)
        # around the right side to the back
        a = math.radians(-168 * w)
        ground = V(8.0, 0, 4.4 * size)
        back = b.middle + b.C @ V(-7.9, 0, -2.6)
        r = math.hypot(ground[0], 0) * (1 - w) + np.linalg.norm(back[:2]) * w + 2.5 * math.sin(math.pi * w)
        p = V(r * math.cos(a), r * math.sin(a), ground[2] * (1 - w) + back[2] * w + 1.5 * math.sin(math.pi * w)) if w < .999 else back
        R = b.C if w >= .999 else turn(math.degrees(a) + 180, 12 * math.sin(math.pi * w), -14 * math.sin(math.pi * w))
        basket(s, b, bmat, fill, size, at=p, R=R, slat=slat)
        if w > .6:
            pass


# --- the figures

CHEST = [(0, 5.0, 5.6), (.25, 5.6, 6.1), (.5, 5.2, 5.9), (.75, 4.4, 5.2), (.93, 2.9, 3.6), (1.02, 1.7, 2.0)]
SHE = [(0, 4.5, 5.0), (.2, 3.9, 4.3), (.42, 3.4, 3.7), (.7, 3.9, 4.4), (.9, 2.9, 3.6), (1.02, 1.6, 1.8)]


def kilt(s, b, mat="skirt", low=-3.3, folds=(.05, 9), out=.3, top=.14):
    trunk(s, b, [(low, 5.7, 6.4), (low * .5, 5.5, 6.1), (0, 5.3, 5.9)] + ([(.25, 5.6, 6.1)] if top > .25 else []) + [(top, 5.5, 6.05)], mat, folds=folds, out=out, close=False)


def tunic(s, b, mat="team", low=-3.3, folds=(.05, 9), out=.3, top=1.02, more=0.0):
    trunk(s, b, [(low, 5.7 + more, 6.4 + more), (low * .5, 5.5 + more, 6.1 + more)] + [q for q in CHEST if q[0] <= top], mat, folds=folds, out=out)


# --- what the people of a tribe have in common

EGYPT = dict(skin=C(250, 160, 54), cloth=C(236, 234, 230, vary=.04), cloth2=C(176, 172, 176), band=C(22, 20, 22, vary=0), blue=C(44, 44, 214), red=C(214, 30, 24), leather=C(112, 60, 26))


def egyptian(s, b, cloth="cloth", stripe=None, band="band", head=True, collars="blue", belt=("blue", "band", "red"), shoes="bare", **more):
    face(s, b)
    if head:
        nemes(s, b, cloth, stripe, band)
    limbs(s, b, shoes=shoes, **more)
    trunk(s, b, CHEST, "skin")
    kilt(s, b, top=.42)
    if collars:
        collar(s, b, collars, wide=.7)
    if belt:
        beads(s, b, .33, 5.9, 6.3, belt)


ASIA = dict(skin=C(250, 160, 56), hair=C(58, 38, 28), trousers=C(164, 164, 176), shoes=C(116, 70, 40), leather=C(96, 58, 34))


def asian(s, b, bare=True, bald=False, knot=True, **more):
    face(s, b)
    if not bald:
        hair(s, b, style="cap", thick=.6, ridge=.15)
    if knot:
        topknot(s, b)
    limbs(s, b, shoes="shoes", leggings=("trousers", 1.6, .15), **more)
    if bare:
        trunk(s, b, CHEST, "skin")
        kilt(s, b, "team", low=-4.2, top=.3)
    else:
        tunic(s, b)


AMAZON = dict(skin=C(246, 170, 92), hair=C(16, 16, 38, shine=.06), leather=C(120, 70, 34), boots=C(112, 72, 44))


def amazon(s, b, low=-4.6, hairs="bob", shoes="sandals", mat="team", ponytail=True, sleeve=None, **more):
    face(s, b, nose=.75, jaw=1.3)
    if hairs:
        hair(s, b, style=hairs, thick=.8)
    if ponytail:
        tail(s, b, "hair", [(-.8, 0, .55), (-1.35, 0, .45), (-1.75, .1, -.25), (-1.7, .15, -1.0)], (1.2, 1.7, 1.5, .4))
    limbs(s, b, shoes=shoes, sleeve=sleeve or (mat, .35, .5), **more)
    trunk(s, b, [(low, 5.2, 5.9), (low * .5, 5.0, 5.5)] + SHE[:5], mat, out=.3, folds=(.06, 8), close=False)
    trunk(s, b, SHE[3:], "skin", hem=False)
    bosom(s, b, mat)


ROME4 = dict(team=dict(color="team", vary=.05, bright=.88), skin=C(234, 162, 84), hair=C(30, 27, 30, shine=.13, rough=.5), leather=C(190, 108, 42), vest=C(176, 94, 24), glove=C(138, 72, 20), hem=C(40, 26, 24), strap=C(120, 66, 28))
MAYA = dict(team=dict(color="team", vary=.05, bright=.8), skin=C(222, 142, 56), hair=C(24, 30, 26, shine=.08, rough=.5), gold=C(224, 168, 40, shine=.3, rough=.3), leather=C(120, 66, 34), white=C(232, 228, 220))
TROY = dict(skin=C(244, 198, 122), hair=C(34, 40, 62, shine=.12), leather=C(158, 88, 38), trousers=C(150, 118, 80), boots=C(184, 96, 36), blue=C(60, 66, 100), glove=C(120, 70, 34))
VIKING = dict(team=dict(color="team", vary=.05, bright=.96), skin=C(252, 204, 146), hair=C(208, 84, 34), leather=C(140, 80, 34), trousers=C(174, 100, 42), boots=C(128, 74, 32), glove=C(118, 68, 30), white=C(226, 214, 196))


def roman4(s, b, hairs="cap", vests=None, **more):
    face(s, b, brow="hair", nose=1.1)
    if hairs:
        hair(s, b, style=hairs, thick=.95, ridge=.5, waves=14)
    limbs(s, b, **{**dict(shoes="sandals", sleeve=("team", .55, .8), trim="hem"), **more})
    tunic(s, b)
    hem(s, b, -3.3, 5.7, 6.4, "hem", .5)
    if vests:
        vest(s, b, vests, gap=20)


def mayan4(s, b, hairs="cap", tuft=True, kilts="team", **more):
    face(s, b, nose=1.1, eyes="slit")
    hair(s, b, style=hairs, ridge=.75, waves=13)
    if tuft:
        r = b.b["head"]
        s.lathe(b.head, b.HEAD @ turn(0, -10), [(r * .62, r * .82), (r * .62, r * 1.02), (r * .5, r * 1.06)], "gold", 16)
        for a in (-40, 0, 40, 180):
            q = math.radians(a)
            tail(s, b, "hair", [(-.2, 0, .9), (-.2 + .3 * math.cos(q), .3 * math.sin(q), 1.45), (-.2 + .75 * math.cos(q), .75 * math.sin(q), 1.35)], (1.0, .95, .3))
    limbs(s, b, **{**dict(shoes="bare", cuffs="gold"), **more})
    trunk(s, b, CHEST, "skin")
    muscles(s, b)
    kilt(s, b, kilts, top=.18)


def trojan4(s, b, hairs="cap", shirt="team", **more):
    face(s, b, brow="hair")
    if hairs:
        hair(s, b, style=hairs, thick=1.3, ridge=.6)
    limbs(s, b, **{**dict(shoes="boots", sleeve=(shirt, .7, .8), leggings=("trousers", 1.35, .5)), **more})
    tunic(s, b, shirt, low=-2.6)


# --- goods in both hands, and what the alchemists do

GOODS = dict(glass=C(190, 222, 232, shine=.7, rough=.25, vary=0), potion=C(150, 26, 26, shine=.25, rough=.4), brew=C(90, 220, 60, shine=.4), fumes=C(120, 230, 110, glow=.25, vary=.1), fumes2=C(230, 220, 90, glow=.25, vary=.1), fumes3=C(210, 220, 214, vary=.05),
             bowl=C(150, 88, 44, shine=.2), gold=C(248, 190, 40, shine=.55, rough=.3), silver=C(150, 158, 172, shine=.6, rough=.3), brim=C(236, 226, 70, vary=.2), brim2=C(200, 180, 40, vary=.2),
             gem=C(176, 26, 30, shine=.4, rough=.35, vary=0), gem2=C(120, 16, 30, shine=.4, rough=.35, vary=0), gem3=C(70, 60, 180, shine=.4, rough=.35, vary=0), sack=C(206, 170, 112, bump=.3))


def held(s, b, what):
    """A good in both hands."""
    p = (b.hand("L")[0] + b.hand("R")[0]) / 2
    f = unit(p - b.middle) * V(1, 1, 0)
    R = axes(np.cross(UP, unit(f + V(.001, 0, 0))))  # x from the right hand to the left one
    if what in ("gold", "iron"):
        bar(s, p + V(0, 0, 1.0), R, "gold" if what == "gold" else "silver", 1.15)
    elif what == "metals":
        bar(s, p + V(0, 0, .6), R, "silver", 1.0)
        bar(s, p + V(0, 0, 3.4) + f * .3, R @ turn(16), "gold", .85)
    elif what == "gems":
        bowl(s, p + V(0, 0, .4), np.eye(3), "bowl", "gem", 1.15)
        heap(s, p + V(0, 0, 1.6), R, ("gem", "gem2", "gem"), .85, 7, lump=(1.1, 1.7), rough=0)
    elif what == "sulfur":
        bowl(s, p + V(0, 0, .4), np.eye(3), "bowl", "brim2", 1.2)
        heap(s, p + V(0, 0, 1.7), R, ("brim", "brim", "brim2"), .95, 9)


def robe(s, b, mat="team", low=-10.5, wide=1.0, folds=(.07, 9), out=.35):
    trunk(s, b, [(low, 6.5 * wide, 7.1 * wide), (low * .66, 6.2 * wide, 6.8 * wide), (low * .3, 5.8, 6.4)] + CHEST, mat, folds=folds, out=out)


def mantle(s, b, mat, low=-6.0, border=None, open_=38):
    """From the shoulders down the back, open in front."""
    lv = [(low, 6.9, 7.6, -.6), (low * .5, 6.6, 7.3, -.4), (0, 6.2, 6.9), (.4, 6.1, 6.9), (.7, 5.4, 6.7), (.88, 4.4, 5.6), (1.0, 2.7, 3.2)]
    trunk(s, b, lv, mat, out=.8, gap=(-open_, open_), folds=(.05, 8), hem=False)
    trunk(s, b, [(q[0], q[1] - .5, q[2] - .5) + tuple(q[3:]) for q in lv[::-1]], mat, out=.8, gap=(-open_, open_), folds=(.05, 8), hem=False)
    if border:
        trunk(s, b, [(low - .1, 6.95, 7.65, -.6), (low + 1.2, 6.9, 7.6, -.6)], border, out=.95, gap=(-open_, open_), folds=(.05, 8), hem=False)


def cone(s, b, mat, high=9.0, band=None, fur=None, bent=0.0, at=.36, lean=-10):
    """A pointed cap."""
    r = b.b["head"]
    R = b.HEAD @ turn(0, lean)
    p = b.head + R @ V(-.2, 0, r * at)
    k = r * 1.0 + .5
    s.lathe(p, R, [(k * .8, -.4), (k + .35, -.3), (k + .3, .8), (k * .86, high * .32), (k * .52, high * .66), (k * .2, high * .93), (.05, high)], mat, 22,
            form=lambda q: q + np.stack([bent * smooth(high * .35, high, q[..., 2]) ** 2, 0 * q[..., 0], -abs(bent) * .5 * smooth(high * .5, high, q[..., 2]) ** 2], -1))
    if band:
        s.lathe(p, R, [(k + .2, -.3), (k + .7, -.1), (k + .6, 1.4), (k * .9, 1.6)], band, 22, soft=False)
    if fur:
        w = np.arange(16) * 2 * math.pi / 16
        for i, a in enumerate(w):
            s.blob(p + R @ V(math.cos(a) * (k + .2), math.sin(a) * (k + .2), .2), (1.35, 1.35, 1.25), fur, R, (6, 8), rough=.2, seed=i)


def belt(s, b, mat="strap", k=.12, thick=.7, high=1.5, clasp="metal"):
    ring(s, b, k, 5.7, 6.2, thick, high, mat)
    if clasp:
        buckle(s, b, k, 6.7, clasp)


def spots(s, b, mat, levels, seed=2, n=16, gap=None, out=.75):
    """Spots of a hide on the trunk."""
    rnd = np.random.RandomState(seed)
    for i in range(n):
        k, a = rnd.uniform(*levels), rnd.uniform(-180, 180)
        if gap and abs(a) < gap:
            continue
        i0 = max(j for j in range(len(CHEST)) if CHEST[j][0] <= max(k, 0))
        c0, c1 = CHEST[i0], CHEST[min(i0 + 1, len(CHEST) - 1)]
        t = (max(k, 0) - c0[0]) / max(c1[0] - c0[0], .01)
        rx, ry = c0[1] + (c1[1] - c0[1]) * t, c0[2] + (c1[2] - c0[2]) * t
        gx, gy = b.girth(k)
        p, R = b.at(max(k, 0))
        w = math.radians(a)
        q = p + V(0, 0, min(k, 0)) + R @ V(math.cos(w) * (rx * gx + out), math.sin(w) * (ry * gy + out), 0)
        z = R @ unit(V(math.cos(w) / rx, math.sin(w) / ry, 0))
        X = unit(np.cross(UP, z))
        s.blob(q, (.75, .75, .25), mat, np.stack([X, np.cross(z, X), z], 1), (5, 7))


ROME = dict(team=dict(color="team", bright=1.07), skin=C(242, 166, 80), hair=C(66, 24, 18), leather=C(150, 84, 34), strap=C(112, 60, 26), hem=C(48, 24, 20), white=C(240, 236, 230))


def roman(s, b, hairs="cap", **more):
    face(s, b, nose=1.05)
    if hairs:
        hair(s, b, style=hairs, thick=.8, ridge=.12)
    limbs(s, b, **{**dict(shoes="sandals"), **more})
    tunic(s, b)
