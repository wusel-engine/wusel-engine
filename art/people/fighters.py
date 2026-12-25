# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Pikemen in the manner of IV; leaders and the tribes' own fighters in the manner of III, each in three ranks."""
import acts
from outfits import *

ARMS = dict(iron=C(134, 148, 160, shine=.85, rough=.26), iron2=C(84, 96, 108, shine=.7, rough=.28), gold=C(246, 188, 44, shine=.55, rough=.3), gold2=C(190, 124, 30, shine=.4), bronze=C(206, 132, 58, shine=.45, rough=.3), shaft=C(206, 134, 54), blade=C(196, 206, 222, shine=.6, rough=.25),
            leather=C(140, 80, 34), leather2=C(96, 54, 26), white=C(238, 234, 226), black=C(40, 38, 48), jaguar=C(236, 130, 34, vary=.1), spot=C(26, 18, 16), blue=C(44, 58, 170), navy=C(44, 48, 96, shine=.35), violet=C(96, 52, 140),
            fire=C(255, 236, 120, glow=.9, vary=0), fire2=C(252, 156, 30, glow=.7, vary=0), fire3=C(214, 60, 20, glow=.45, vary=0), smoke=C(120, 112, 110, vary=.1), spark=C(255, 240, 170, glow=.9, vary=0), shot=C(150, 146, 140), rope=C(214, 186, 126), pelt=C(212, 150, 74, vary=.15, bump=.4), pelt2=C(146, 88, 38), bamboo=C(222, 186, 84), straw=C(238, 176, 56, vary=.2, grain=(1.2, .3, 1.2)))


def points(b, key="dir"):
    return unit(b.C @ V(*b.pose.get(key, (1, 0, 0))))


def spear(s, hand, d, ahead, back, point="blade", shaft="shaft", size=1.0, r=.6, tuft=None):
    a, e = hand - d * back, hand + d * ahead
    s.rod(a, e, r, shaft, n=7)
    R = axes(d) @ turn(0, 90)
    s.lathe(e, R, [(r * .9, -1.0), (r * 1.3, -.8), (r * 1.2, .3), (1.35 * size, 1.4 * size), (.9 * size, 3.4 * size), (.05, 5.6 * size)], point, 10, form=lambda q: q * V(1, .55, 1))
    if tuft:
        s.blob(e - d * 1.6, (1.3, 1.3, 1.3), tuft, R, (7, 9), rough=.2)


def sword(s, hand, d, length=11.0, blade="blade", hilt="gold", bent=0.0, wide=1.0):
    R = axes(d)
    s.rod(hand - d * 2.0, hand + d * .9, .6, "leather2", n=7)
    s.blob(hand - d * 2.3, (.9,) * 3, hilt, n=(6, 8))
    s.box(hand + d * 1.0, (.8, 1.0, 3.6), hilt, R, True)
    pts = [hand + d * (1.2 + length * k) + R[:, 2] * bent * math.sin(math.pi * k * .8) for k in (0, .35, .7, .92, 1)]
    s.tube(pts, [(.95 * wide, .4), (1.05 * wide, .42), (1.0 * wide, .4), (.6 * wide, .3), (.1, .1)], blade, 8, 3, side=R[:, 2])


def outward(b):
    """Where the shield on the left arm faces."""
    return unit(b.C @ V(.70, .70, .12)) if b.pose.get("handL", (0,))[0] != "world" else V(.7, .7, 0)


def shield(s, b, kind="round", size=1.0, face_="team", rim="iron", boss="iron", mark=None, hand="L"):
    h = b.arms[hand][2]
    n = outward(b)
    R = axes(n) @ turn(0, 90)  # z = outward
    at = h + n * 1.3
    if kind == "round":
        k = 5.6 * size
        s.lathe(at, R, [(k, -.2), (k * .97, .5), (k * .6, 1.4), (k * .1, 1.7)], face_, 26)
        s.lathe(at, R, [(k * .1, -.1), (k, -.4)], "leather2", 26)
        s.lathe(at, R, [(k * .9, .4), (k * .98, .95), (k + .35, .3), (k + .2, -.5), (k * .9, -.5)], rim, 26, soft=False)
        s.blob(at + n * 1.7, (1.5 * size, 1.5 * size, 1.1), boss, R, (8, 12))
        if mark:
            for i in range(4):
                a = math.radians(45 + 90 * i)
                s.tube([at + R @ V(math.cos(a) * k * .28, math.sin(a) * k * .28, 1.6), at + R @ V(math.cos(a) * k * .85, math.sin(a) * k * .85, .9)], [(.75, .35), (.95, .35)], mark, 7, 2, side=R @ V(-math.sin(a), math.cos(a), 0))
    else:  # oval or square, long
        w, l = 4.2 * size, 6.8 * size
        a = np.arange(28) * 2 * math.pi / 28
        q = 2 / (2.0 if kind == "oval" else 5.0)
        u = R @ V(1, 0, 0)
        up = unit(UP - n * n[2])
        side = np.cross(up, n)
        c, z = np.sign(np.cos(a)) * np.abs(np.cos(a)) ** q, np.sign(np.sin(a)) * np.abs(np.sin(a)) ** q
        ring_ = lambda k, o: np.array([at + side * w * k * i + up * l * k * j + n * (o - .10 * (w * k * i) ** 2 / w * 1.6) for i, j in zip(c, z)])
        s.grid(np.array([ring_(1, 0), ring_(.88, .55), ring_(.4, 1.1), ring_(.01, 1.2)]), face_)
        s.grid(np.array([ring_(.01, -.1), ring_(1, -.3)]), "leather2")
        s.grid(np.array([ring_(.88, .5), ring_(.93, 1.0), ring_(1.06, .3), ring_(1.04, -.4), ring_(.9, -.4)]), rim)
        s.blob(at + n * 1.2, (1.4 * size,) * 3, boss, n=(8, 10))
        if mark:
            for e in (1, -1):
                s.tube([at + up * e * l * .2 + n * 1.3, at + up * e * l * .75 + n * .9], [(.8, .3), (1.1, .3)], mark, 7, 2, side=side)


def strips(s, b, mat="leather", low=-3.6, trim=None):
    """The leather strips below a breastplate."""
    trunk(s, b, [(low, 5.9, 6.5), (low * .5, 5.7, 6.3), (.05, 5.3, 5.9)], mat, folds=(.10, 14), out=.55, close=False)
    if trim:
        trunk(s, b, [(low - .1, 5.95, 6.55), (low + .8, 5.9, 6.5)], trim, folds=(.10, 14), out=.7, close=False, hem=False)


def greaves(s, b, mat="iron"):
    for k in "LR":
        hip, knee, ank, F = b.legs[k]
        s.tube([knee + (ank - knee) * .15, knee + (ank - knee) * .85], (b.b["leg"][2] + .55, b.b["leg"][3] + .5), mat, 12, 2, straight=True)


def flames(s, at, d, t, size=1.0, seed=0):
    """A jet of fire along d; t: 0 lights up, 1 is out."""
    if not 0 < t < 1:
        return
    e = min(1, t * 5) * min(1, (1 - t) * 4)
    rnd = np.random.RandomState(seed + int(t * 97))
    R = axes(d)
    for i in range(20):
        k = (i + rnd.rand()) / 20
        x = 15 * size * e * k
        w = (.5 + 2.6 * k) * size * e
        p = at + d * x + R @ V(0, rnd.uniform(-1, 1) * w * .8, rnd.uniform(-1, 1) * w * .8 + 2.0 * k * k)
        z = (.8 + 1.9 * math.sin(math.pi * min(k * .9 + .1, 1))) * size * (.5 + .5 * e)
        s.blob(p, (z, z, z), "fire" if k < .35 else "fire2" if k < .7 else ("fire3", "smoke")[i % 2], n=(6, 7), rough=.2, seed=i)


# --- armour, slim on the body as both games wear it

STEEL = dict(steel=C(116, 128, 134, shine=.42, rough=.3), steel2=C(84, 92, 98, shine=.25), grey=C(122, 124, 124, shine=.32, rough=.35), grey2=C(88, 90, 90, shine=.2), shaft=C(196, 126, 50), blade=C(150, 160, 168, shine=.4, rough=.3), cream=C(240, 204, 146, shine=.25), dark=C(52, 46, 48),
             fur=C(236, 234, 228, vary=.12, bump=.3), hide=C(228, 134, 40, vary=.08), spot=C(28, 16, 12), helm=C(62, 60, 116, shine=.4, rough=.35), helm2=C(48, 64, 70, shine=.45, rough=.35), brown=C(104, 66, 28), brace=C(150, 84, 34), brass=C(226, 164, 44, shine=.7, rough=.28), brass2=C(140, 88, 26, shine=.3))
STEEL3 = {**STEEL, "steel": C(90, 102, 116, shine=.6, rough=.28), "steel2": C(34, 40, 50, shine=.3), "bright": C(176, 200, 204, shine=.5, rough=.35), "wood": C(196, 108, 46), "shaft": C(232, 150, 52), "grip": C(246, 166, 40), "blade": C(196, 212, 224, shine=.6, rough=.3), "field": dict(color="team", bright=1.25, vary=.04), "dark": C(30, 28, 34)}
SLIM = {**MAN, "hip": 15.0, "head": 4.75, "shoulder": (.80, 5.7), "arm": (2.05, 1.65, 1.75, 1.35), "leg": (3.1, 2.35, 2.45, 1.85), "girth": ((0, 1.07, 1.05), (.3, 1.03, 1.01), (.6, .99, .99), (.8, .98, 1.0), (1, .98, 1.0))}
SLIM4 = {**MAN4, "head": 4.75, "shoulder": (.80, 5.3), "arm": (2.0, 1.6, 1.7, 1.25), "leg": (2.95, 2.1, 2.2, 1.55), "girth": ((0, .96, .92), (.3, .95, .92), (.6, .90, .90), (.8, .86, .94), (1, .88, .94))}
STOUT4 = {**MAN4, "head": 4.75, "shoulder": (.80, 5.4), "arm": (2.3, 1.85, 1.9, 1.4), "leg": (2.95, 2.1, 2.2, 1.6), "girth": ((0, 1.05, 1.02), (.3, 1.07, 1.03), (.6, .97, .97), (.8, .90, .95), (1, .90, .94))}
TALL = {**WOMAN, "hip": 21.2, "head": 4.45, "arm": (1.8, 1.45, 1.5, 1.15), "leg": (3.1, 2.2, 2.35, 1.6), "girth": ((0, 1.04, 1.02), (.3, .98, .96), (.7, 1.06, 1.06), (1, 1.05, 1.06))}


def casque(s, b, mat="steel", rim="steel2", tall=1.08, face=56, nape=True, cheeks=True, brow=33, side=0, long=False):
    """A helmet that leaves the face free: dome, a band around it, plates before the ears, a guard over the neck."""
    r, R, at = b.b["head"], b.HEAD, b.head
    s.cap(at, R, (r * .95, r * .93, r * tall), lambda a: brow - (brow - side) * smooth(face, face + 22, abs(a)), .7, mat, n=(16, 44))
    if rim:
        s.lathe(at, R @ turn(0, -4), [(r * .8, r * .50), (r * .86 + .95, r * .48), (r * .85 + .95, r * .48 + .8), (r * .8, r * .62)], rim, 28, soft=False)
    if nape:
        def flare(p):
            q = p.copy()
            low = smooth(-.05 * r, -.95 * r, p[..., 2])
            q[..., 0] = q[..., 0] * (1 + .10 * low) - 1.3 * low
            q[..., 1] *= 1 + .12 * low
            if long:  # straight down to the shoulders
                k = np.sqrt(p[..., 0] ** 2 + p[..., 1] ** 2) / (r * .97)
                out = 1 + (1 / np.maximum(k, .25) - 1) * smooth(.1 * r, -.3 * r, p[..., 2])
                q[..., 0] = p[..., 0] * out - .5 * low
                q[..., 1] = p[..., 1] * out * (1 + .10 * low)
                q[..., 2] -= 2.4 * low
            return q
        up = 30 if FRIENDLY[0] else 6                       # (its edge would lie before the eyes)
        s.cap(at, R, (r * .95, r * .95, r * 1.0), lambda a: up - (up + (76 if long else 56)) * smooth(*((66, 90) if long else (92, 118)), abs(a)), .75, mat, top=up + 2, n=(10, 44), form=flare)
    if cheeks:
        for m in (1, -1):
            s.tube([at + R @ V(*q) for q in ((r * .08, m * r * 1.02, r * .16), (r * .16, m * r * .98, -r * .35), (r * .36, m * r * .72, -r * .85))], [(1.0, .4), (1.05, .4), (.6, .35)], mat, 9, 3, side=R[:, 0])


def corinthian(s, b, mat="helm", trim="cream", ridge="steel", tall=1.42, face=40):
    """High and narrow, drawn down over cheeks and neck, a ridge from the forehead to the nape."""
    r, R, at = b.b["head"], b.HEAD, b.head

    def form(p):
        q = p.copy()
        h = np.clip(p[..., 2] / (r * tall), 0, 1)
        q[..., 1] *= 1 - .34 * h ** 2
        q[..., 0] = q[..., 0] * (1 - .16 * h ** 2) - 1.1 * h
        low = smooth(0, -.95 * r, p[..., 2])
        q[..., 0] -= .9 * low * (p[..., 0] < 0)
        return q
    line = lambda a: 20 - 78 * smooth(face, face + 8, abs(a))
    s.cap(at, R, (r * .97, r * .95, r * tall), line, .75, mat, n=(18, 48), form=form)
    edge = lambda a, e: at + R @ form(np.array([math.cos(e) * math.cos(a) * (r * .97 + .8), math.cos(e) * math.sin(a) * (r * .95 + .8), math.sin(e) * (r * tall + .4)]))
    if trim:
        w = [math.radians(v) for v in (-46, -46, -45, -26, 0, 26, 45, 46, 46)]
        h = [math.radians(v) for v in (-52, -26, 8, 20, 21, 20, 8, -26, -52)]
        s.tube([edge(a, e) for a, e in zip(w, h)], [(.62, .62)] * 9, trim, 7, 2)
        s.tube([edge(0, math.radians(20)), at + R @ V(r * 1.14, 0, -r * .1)], (.6, .45), trim, 6, 2)
    if ridge:
        k = [math.radians(v) for v in (22, 45, 68, 90, 112, 140, 170, 196)]
        s.tube([edge(0 if e <= math.pi / 2 else math.pi, e if e <= math.pi / 2 else math.pi - e) for e in k], [(.55, .9)] * 8, ridge, 7, 2)


def bristles(s, b, mats=("team",), size=1.0, a0=30, a1=165, base="steel2", high=0.0, side=False):
    """A brush over the helmet, of single bundles."""
    r = b.b["head"] + high
    R = b.HEAD @ (turn(90) if side else np.eye(3))
    if side:
        a0, a1 = 8, 172
    n = 11
    rows = []
    for i in range(n):
        a = math.radians(a0 + (a1 - a0) * i / (n - 1))
        d = V(math.cos(a), 0, math.sin(a) * 1.1)
        e = math.sin(math.pi * (i + .9) / (n + .8)) ** .4
        s.tube([b.head + R @ (d * (r + .6)), b.head + R @ (d * (r + 2.2 * size * e)), b.head + R @ (d * (r + 4.3 * size * e))], [(.75, .75 * size), (1.0, .95 * size), (.85, 1.0 * size)], mats[i % len(mats)], 7, 2)
        rows.append(b.head + R @ (d * (r + .5)))
    s.tube(rows, [(.6, .8)] * n, base, 6, 1, straight=True)


def banded(s, b, mat="steel", dark="steel2", low=.02, breast=True, straps=None, bands=3):
    """Hoops of steel around the belly, two plates on the breast."""
    trunk(s, b, [q for q in CHEST if low <= q[0] < 1] + [(.97, 2.9, 3.5)], dark, out=.15, hem=False, close=False)
    for i in range(bands):
        k = low + .06 + .155 * i
        rx, ry = np.interp(k, [q[0] for q in CHEST], [q[1] for q in CHEST]), np.interp(k, [q[0] for q in CHEST], [q[2] for q in CHEST])
        ring(s, b, k, rx, ry, .5, 1.15, mat)
    if breast:
        p, R = b.at(.70)
        gx, gy = b.girth(.7)
        K = b.b["chest"]
        for m in (1, -1):
            s.blob(p + R @ V(K[0] * gx - .7, m * K[1] * gy * .44, 0), (1.6, 2.3, 2.3), mat, R @ turn(0, 0, 14 * m), (8, 12))
            s.blob(p + R @ V(-K[0] * gx + .7, m * K[1] * gy * .44, .4), (1.5, 2.3, 2.5), mat, R @ turn(0, 0, -14 * m), (8, 12))
    if straps:
        for m in (1, -1):
            strap(s, b, [(.44, 24 * m, 5.6, 6.2), (.7, 34 * m, 5.6, 6.4), (.93, 56 * m, 3.6, 4.4), (.98, 100 * m, 3.2, 3.8), (.7, 146 * m, 5.6, 6.4), (.44, 156 * m, 5.6, 6.2)], 1.7, straps, .5)
        ring(s, b, .46, 5.3, 6.0, .7, 1.2, straps)


def caps(s, b, mat="steel", size=1.0, edge=None):
    """Plates on the shoulders."""
    for k, m in (("L", 1), ("R", -1)):
        a, e, h = b.arms[k]
        d = unit(e - a)
        s.blob(a + d * .9 + b.C @ V(0, m * .3, .3), (2.2 * size, 2.1 * size, 1.9 * size), mat, b.C, (8, 12))
        if edge:
            s.tube([a + d * 1.9 * size, a + d * 3.0 * size], (2.15 * size, 2.05 * size), edge, 12, 1, straight=True)


def fringe(s, b, mat="fur", low=-3.7, high=1.3, rx=5.9, ry=6.6):
    hem(s, b, low, rx, ry, mat, high, .6)


# --- pikemen of IV

def pikes(n):
    return dict(walk=acts.going(n, acts.PIKE, dict(load="pike")), fight=acts.thrusting(12), die=acts.dying(12, acts.PIKE))


def pike(s, b, x, long=15.0, point="blade", tuft=None, back=14):
    h, d = b.arms["R"][2], points(b)
    spear(s, h, d, long + (3 if x.get("load") == "fight" else 0), back, point, size=1.25, r=.85, tuft=tuft)


def pikeman(tribe, manner, body, looks, dress):
    for rank in (1, 2, 3):
        figure(f"{manner}-{tribe}-pikeman{rank}", manner, body, looks, pikes(13), wide=True)(lambda s, b, x, rank=rank: dress(s, b, x, rank))


def _(s, b, x, rank):
    """Steel cap and leather; then hoops of steel; then the brush on the helmet."""
    face(s, b, brow="hair", nose=1.1)
    limbs(s, b, shoes="sandals", sleeve=("team", .36, .45), cuffs="brace" if rank < 3 else "steel")
    tunic(s, b, "team", low=-3.4, more=.7 if FRIENDLY[0] else 0)   # (large, one would see the hips through it)
    if rank == 1:
        vest(s, b, "brace", low=.1, gap=0, out=.3)
        belt(s, b, "brown", .12, .5, 1.3)
    else:
        banded(s, b, straps="brace", low=.1, breast=not FRIENDLY[0], bands=5 if FRIENDLY[0] else 3)
    if rank == 3:
        caps(s, b, "steel", .95)
        greaves(s, b, "steel")
    casque(s, b, "steel", "steel2")
    if rank == 1:
        s.lathe(b.head, b.HEAD, [(1.0, b.b["head"] * 1.12), (.8, b.b["head"] * 1.12 + 1.3), (.1, b.b["head"] * 1.12 + 2.0)], "steel", 9)
    elif rank == 2:
        for i, a in enumerate((-50, -24, 0, 24, 50)):
            q = math.radians(a)
            tail(s, b, "team", [(-.05, 0, 1.1), (-.1, math.sin(q) * .22, 1.5), (-.2 + .12 * (i % 2), math.sin(q) * .55, 1.95), (-.35 + .2 * (i % 2), math.sin(q) * 1.0, 2.05 + .3 * math.cos(q))], (.55, .7, 1.0, .5))
    else:
        bristles(s, b, ("team",), 1.0, high=.5)
    pike(s, b, x)


pikeman("roman", "s4", SLIM4, {**ROME4, **ARMS, **STEEL}, _)


def _(s, b, x, rank):
    """Bare arms, a brown jerkin and a red beard; then shoulder plates; then a shirt of iron scales."""
    face(s, b, brow="hair", nose=1.15)
    hair(s, b, style="bob", thick=.45, ridge=.2)
    limbs(s, b, shoes="shoes", cuffs="brace")
    tunic(s, b, "team", low=-3.0)
    vest(s, b, "brown", gap=0, out=.45)
    if rank == 3:
        trunk(s, b, [q for q in CHEST if .16 <= q[0] < .95] + [(.95, 2.8, 3.4)], "steel2", out=.6, hem=False, close=False)
        for i in range(4):  # rows of scales
            k = .22 + .165 * i
            rx, ry = np.interp(k, [q[0] for q in CHEST], [q[1] for q in CHEST]), np.interp(k, [q[0] for q in CHEST], [q[2] for q in CHEST])
            p, R = b.at(k)
            gx, gy = b.girth(k)
            for j in range(12):
                a = 2 * math.pi * (j + .5 * (i % 2)) / 12
                n = unit(V(math.cos(a) / rx, math.sin(a) / ry, 0))
                s.box(p + R @ V(math.cos(a) * (rx * gx + .75), math.sin(a) * (ry * gy + .75), 0), (.5, 2.15, 1.6), "steel", R @ np.stack([n, np.cross(V(0, 0, 1), n), V(0, 0, 1)], 1), False)
    ring(s, b, .08, 5.7, 6.2, .9, 1.5, "grey2" if rank < 3 else "brace")
    if rank > 1:
        caps(s, b, "steel", 1.05, edge="team" if rank == 3 else None)
    casque(s, b, "grey" if rank < 3 else "steel", "grey2", 1.12, cheeks=False, nape=False, side=8)
    r = b.b["head"]
    if rank > 1:  # crossed bands over the cap
        for q in (0, 90):
            R = b.HEAD @ turn(q)
            s.tube([b.head + R @ V(math.cos(a) * (r + .75), 0, math.sin(a) * (r * 1.12 + .7)) for a in np.radians((22, 45, 68, 90, 112, 135, 158))], [(.5, .75)] * 7, "grey2" if rank == 2 else "brass", 6, 1, straight=True)
    for m in (1, -1):
        k = (.62, .8, 1.15)[rank - 1]
        s.tube([b.head + b.HEAD @ V(*q) for q in ((0, m * r * .9, r * .5), (0, m * r * 1.32, r * .62), (.2, m * r * (1.42 + .1 * k), r * (.72 + .62 * k)))], (1.15, 1.0, .2), "fur", 9, 4)
        s.tube([b.head + b.HEAD @ V(0, m * r * .92, r * .5), b.head + b.HEAD @ V(0, m * r * 1.16, r * .55)], (1.45, 1.35), "grey2", 9, 1, straight=True)
    beard(s, b, "hair", 1.15)
    pike(s, b, x, tuft="team" if rank == 3 else None)


pikeman("viking", "s4", STOUT4, {**VIKING, **ARMS, **STEEL, **dict(hair=C(222, 128, 34), boots=C(112, 62, 26), shoes=C(112, 62, 26))}, _)


def plume(s, b, mats, n=3, size=1.0, spread=.5, at=(-.15, .95)):
    """Long feathers that rise from the crown of the head and fall over to the back."""
    for i in range(n):
        y = 0 if n == 1 else spread * (2 * i / (n - 1) - 1)
        k = size * (1 - .22 * abs(y) / max(spread, .1))
        x, z = at
        tail(s, b, mats[i % len(mats)], [(x, y * .3, z), (x - .15 * k, y * .6, z + .75 * k), (x - .65 * k, y, z + 1.35 * k), (x - 1.45 * k, y * 1.25, z + 1.3 * k), (x - 2.1 * k, y * 1.35, z + .7 * k)], (.6, .95, 1.25, 1.2, .4), .45)


def blots(s, at, R, size, mat, n, seed, free):
    """Spots of a hide on a ball."""
    rnd = np.random.RandomState(seed)
    for i in range(n):
        a, e = rnd.uniform(-180, 180), rnd.uniform(-15, 85)
        if free(a, e):
            continue
        w, u = math.radians(a), math.radians(e)
        d = V(math.cos(u) * math.cos(w), math.cos(u) * math.sin(w), math.sin(u))
        z = R @ d
        X = unit(np.cross(V(.3, .2, 1), z))
        s.blob(at + R @ (d * np.array(size)), (.8, .7, .3), mat, np.stack([X, np.cross(z, X), z], 1), (5, 7))


def jaguar(s, b, mat="hide"):
    """The head of a jaguar as a hood: white teeth above the forehead, the face stays free."""
    r = b.b["head"]
    s.cap(b.head, b.HEAD, (r * .96, r * .95, r * 1.12), lambda a: 30 - 78 * smooth(58, 82, abs(a)), .8, mat)
    s.blob(b.head + b.HEAD @ V(r * .78, 0, r * .82), (2.0, 1.9, 1.3), mat, b.HEAD, (8, 10))
    s.tube([b.head + b.HEAD @ (V(math.cos(a), math.sin(a), .56) * (r + .3)) for a in np.radians((-62, -40, -18, 0, 18, 40, 62))], [(.55, .7)] * 7, "fur", 7, 1, straight=True)
    for m in (1, -1):
        s.blob(b.head + b.HEAD @ V(-.4, m * r * .70, r * 1.08), (.8, 1.0, 1.2), mat, b.HEAD, (7, 9))
        s.blob(b.head + b.HEAD @ V(r * .62, m * r * .42, r * 1.02), (.7, .6, .5), "spot", b.HEAD, (6, 8))
    s.blob(b.head + b.HEAD @ V(r * .78 + 1.9, 0, r * .92), (.5, .7, .5), "spot", b.HEAD, (6, 8))
    blots(s, b.head, b.HEAD, (r * .96 + .8, r * .95 + .8, r * 1.12 + .8), "spot", 60, 3, lambda a, e: abs(a) < 62 and e < 48)


def _(s, b, x, rank):
    """A jaguar's head as a hood, red shirt, skirt of the hide with a white border; the feathers grow with the rank."""
    face(s, b, nose=1.1, eyes="slit")
    limbs(s, b, shoes="bare", sleeve=("team", .42, .6), cuffs="brass" if rank > 1 else "brace")
    tunic(s, b, "team", low=-.5)
    trunk(s, b, [(-3.4, 5.9, 6.6), (-1.7, 5.6, 6.2), (0, 5.2, 5.8), (.22, 5.5, 6.0)], "hide", out=.55, folds=(.04, 9), close=False)
    spots(s, b, "spot", (.02, .18), 5, 10, None, .7)
    for i in range(18):
        a = 2 * math.pi * (i + .3) / 18
        s.blob(b.pelvis + b.H @ V(math.cos(a) * 5.8 * b.girth(0)[0] + .1, math.sin(a) * 6.5 * b.girth(0)[1], -1.2 - 1.2 * (i % 2)), (.8, .8, .8), "spot", n=(5, 7))
    fringe(s, b, "fur", -4.0, 2.2)
    if rank > 1:  # the hide hangs down behind
        trunk(s, b, [(.05, 5.4, 6.0, -.4), (.3, 5.7, 6.3, -.3), (.6, 5.2, 6.1), (.85, 4.0, 5.0), (.97, 2.8, 3.4)], "hide", out=.6, gap=(-112, 112), hem=False)
        spots(s, b, "spot", (.12, .85), 9, 40, 115, .85)
    if rank == 3:
        collar(s, b, "brass", "team", 1.1)
        ring(s, b, .24, 5.6, 6.1, .8, 1.2, "brass")
    jaguar(s, b)
    plume(s, b, (("team",), ("team",), ("team", "fur", "team"))[rank - 1], rank if rank < 3 else 3, (.85, 1.25, 1.45)[rank - 1], .45)
    pike(s, b, x, point="black" if rank == 1 else "blade", tuft="team" if rank > 1 else None)


pikeman("mayan", "s4", SLIM4, {**MAYA, **ARMS, **STEEL, "team": dict(color="team", vary=.05, bright=.92)}, _)


def _(s, b, x, rank):
    """The high blue helmet with its light edges over a red shirt; then a plate on the breast; then the brush of red and black."""
    face(s, b, brow="hair")
    limbs(s, b, shoes="sandals", sleeve=("team", .36, .45), cuffs="dark")
    tunic(s, b, "team", low=-3.0)
    hem(s, b, -3.1, 5.7, 6.4, "cream", .7, .45)
    if rank < 3:
        for m in (1, -1):
            strap(s, b, [(.2, -8 * m, 5.5, 6.0), (.55, 24 * m, 5.3, 6.1), (.93, 60 * m, 3.4, 4.2), (.7, 146 * m, 5.0, 5.8), (.2, 188 * m, 5.5, 6.0)], 1.2, "cream", .35)
    belt(s, b, "dark", .08, .6, 1.4, None)
    if rank == 2:
        p, R = b.at(.52)
        s.lathe(p + R @ V(5.2 * b.girth(.5)[0], 0, 0), R @ turn(0, 90), [(2.5, -.6), (2.2, .4), (1.4, .7), (.1, .9)], "steel", 16)
        caps(s, b, "steel", .85)
    if rank == 3:
        banded(s, b, "cream", "brown", .1, True, None)
        strips(s, b, "brown", -2.8, "cream")
        caps(s, b, "cream", .9)
    for k in "LR":
        hip, knee, ank, F = b.legs[k]
        s.tube([knee + (ank - knee) * .2, knee + (ank - knee) * .75], (b.b["leg"][2] + .4, b.b["leg"][3] + .4), "dark" if rank < 3 else "steel", 11, 1, straight=True)
        s.blob(knee + F @ V(1.2, 0, 0), (1.2, 1.6, 1.6), "cream", F, (7, 9))
    if rank == 1:
        corinthian(s, b, "brace", "steel", "steel", 1.2)
    elif rank == 2:
        corinthian(s, b)
    else:
        corinthian(s, b, "helm2", "cream", "steel", 1.2)
        bristles(s, b, ("team", "team", "dark"), 1.05, 42, 175, high=.8, base="steel")
        mantle(s, b, "team", .2, None, 112)
    pike(s, b, x)


pikeman("trojan", "s4", SLIM4, {**TROY, **ARMS, **STEEL}, _)


# --- leaders of III: the armour of the soldiers with gold, the largest crest, the largest shield

ASIAN = dict(steel=C(178, 194, 210, shine=.4, rough=.35), steel2=C(44, 50, 62, shine=.3), casque=C(92, 106, 130, shine=.6, rough=.3), shoes=C(84, 48, 28))


def leading(n):
    return dict(walk=acts.going(n, acts.SWORD, dict(load="sword")), fight=acts.striking(13), die=acts.dying(12, acts.SWORD))


def cloak(s, b, low=-2.0, border=None, gap=118):
    trunk(s, b, [(low, 5.7, 6.0, -1.4), (0, 5.4, 6.0, -.8), (.35, 5.4, 6.0, -.4), (.7, 5.0, 6.0), (.88, 4.1, 5.2), (.98, 2.8, 3.4)], "team", out=.7, gap=(-gap, gap), folds=(.07, 9), hem=False)
    if border:
        for m in (1, -1):
            s.blob(b.neck + b.C @ V(2.4, m * 3.2, -1.4), (1.0, 1.1, 1.0), border, b.C, (7, 9))


def crest(s, b, mat="team", size=1.0, z=1.05):
    """One thick feather: up from the crown and over to the back."""
    tail(s, b, mat, [(-.15, 0, z), (-.2, 0, z + .75 * size), (-.65 * size, 0, z + 1.25 * size), (-1.35 * size, 0, z + 1.0 * size), (-1.75 * size, 0, z + .35 * size)], (.9, 1.5 * size, 1.9 * size, 1.8 * size, .5), .6)


def feathers(s, b, mats=("blue",), size=1.0, n=10, at=.74):
    """A crown of short feathers around the top of the helmet."""
    r = b.b["head"]
    for i in range(n):
        a = 2 * math.pi * (i + .5) / n
        d = V(math.cos(a), math.sin(a), 0)
        s.tube([b.head + b.HEAD @ (d * r * .80 + V(0, 0, r * at)), b.head + b.HEAD @ (d * r * (.86 + .04 * size) + V(0, 0, r * at + 1.8 * size)), b.head + b.HEAD @ (d * r * (.90 + .10 * size) + V(0, 0, r * at + 3.3 * size))], [(1.0, .6), (1.25, .6), (.6, .4)], mats[i % len(mats)], 7, 2, side=b.HEAD @ V(-d[1], d[0], 0))


def golden(s, b):
    """The golden cap of the Egyptians over their own hair."""
    r = b.b["head"]
    nemes(s, b, "hair", None, None)
    s.cap(b.head, b.HEAD, (r * .97, r * .97, r * 1.02), lambda a: 30, .95, "brass")


@figure("s3-roman-leader", "s3", SLIM, {**ROME, **ARMS, **STEEL3}, leading(12), wide=True)
def _(s, b, x):
    """Dark steel with golden edges, the highest brush, a cloak of the player's."""
    face(s, b)
    limbs(s, b, shoes="sandals", sleeve=("team", .40, .5), cuffs="brass")
    tunic(s, b, "team", low=-4.8)
    banded(s, b, "steel", "steel2", .06)
    ring(s, b, .06, 5.3, 5.9, .7, 1.2, "brass")
    caps(s, b, "white", .9)
    cloak(s, b, .05)
    casque(s, b, "steel", "brass", long=True)
    bristles(s, b, ("team",), 1.5, 34, 174, base="brass", high=.4)
    ring(s, b, .52, 5.5, 6.1, .6, 1.2, "brass")
    sword(s, b.arms["R"][2], points(b), 15, "blade", "grip", 0, 1.9)
    shield(s, b, "round", 1.65, "field", "gold", "white")


@figure("s3-egyptian-leader", "s3", SLIM, {**EGYPT, **ARMS, **STEEL3, **dict(hair=C(84, 48, 24, shine=.15))}, leading(12), wide=True)
def _(s, b, x):
    """The golden cap with a high crown of blue and red feathers, a broad collar, a sickle sword, a golden shield."""
    face(s, b)
    golden(s, b)
    feathers(s, b, ("blue", "team"), 1.5)
    limbs(s, b, shoes="bare", cuffs="blue")
    trunk(s, b, CHEST, "skin")
    muscles(s, b)
    kilt(s, b, "team", low=-4.6, top=.2)
    ring(s, b, .14, 5.5, 6.0, .7, 1.2, "brass")
    banded(s, b, "blue", "dark", .46, False, None, 1)
    collar(s, b, "blue", "brass", 1.1)
    cloak(s, b, .05)
    sword(s, b.arms["R"][2], points(b), 13, "blade", "grip", 3.4, 1.6)
    shield(s, b, "square", 1.35, "brass", "blue", "blue")


@figure("s3-asian-leader", "s3", SLIM, {**ASIA, **ARMS, **STEEL3, **ASIAN}, leading(12), wide=True)
def _(s, b, x):
    """Grey plates over red with golden shoulders, a golden crescent below the thick feather, a long curved sword."""
    face(s, b)
    limbs(s, b, shoes="shoes", leggings=("trousers", 1.6, .2), sleeve=("team", .9, .6), cuffs="dark")
    tunic(s, b, "team", low=-4.8)
    banded(s, b, "steel", "steel2", .1)
    ring(s, b, .10, 5.3, 5.9, .7, 1.2, "brass")
    caps(s, b, "steel", 1.1, edge="brass")
    casque(s, b, "casque", "brass", 1.14, long=True, brow=42)
    r = b.b["head"]
    for m in (1, -1):
        s.tube([b.head + b.HEAD @ V(*q) for q in ((r + .8, 0, r * .78), (r + .6, m * 2.2, r * 1.05), (r + .2, m * 3.4, r * 1.55), (r * .8, m * 3.2, r * 2.0))], (1.2, 1.3, 1.1, .3), "gold", 8, 4, .5)
    crest(s, b, "field", 1.45)
    sword(s, b.arms["R"][2], points(b), 18, "blade", "grip", 2.2, 1.7)


def warrior(s, b, metal="bright", long=-18.0, cuffs="bright"):
    """What the women in arms wear: light leather with plates of steel on breast and shoulders, a long narrow cloth before and behind, greaves."""
    face(s, b, nose=.75, jaw=1.3)
    limbs(s, b, shoes="sandals", cuffs=cuffs)
    trunk(s, b, SHE, "bodice", hem=False)
    trunk(s, b, SHE[3:], "skin", hem=False, out=.05)
    trunk(s, b, [(-2.6, 5.4, 6.0), (-1.2, 5.2, 5.8), (0, 4.6, 5.2), (.10, 4.2, 4.7)], "team", out=.3, close=False)
    trunk(s, b, [(.52, 3.7, 4.1), (.62, 3.9, 4.4), (.82, 3.8, 4.4)], metal, out=.55, hem=False, close=False)
    bosom(s, b, metal, 1.05)
    ring(s, b, .06, 4.5, 5.0, .6, 1.0, "brown")
    sway = (b.legs["L"][1] + b.legs["R"][1]) / 2 - b.pelvis
    k = float(sway @ b.H[:, 0])
    for c in (1, -1):  # before the legs, whichever is in front
        far = max(c * float((b.legs[q][i] - b.pelvis) @ b.H[:, 0]) for q in "LR" for i in (1,))
        x = max(5.6, .55 * far + 3.6)
        s.tube([b.pelvis + b.H @ V(c * 4.8, 0, .8), b.pelvis + b.H @ V(c * (.5 * x + 2.8) + .2 * k, 0, -4.0), b.pelvis + b.H @ V(c * x + .4 * k, 0, long * .55), b.pelvis + b.H @ V(c * (x - .4) + .4 * k, 0, long)], [(2.3, .5), (2.7, .5), (2.9, .5), (2.7, .4)], "team", 10, 5, side=b.H @ V(0, 1, 0))
    for k, m in (("L", 1), ("R", -1)):
        a, e, h = b.arms[k]
        s.blob(a + unit(e - a) * .5 + b.C @ V(0, m * .2, .3), (1.9, 1.7, 1.6), metal, b.C, (8, 10))
        hip, knee, ank, F = b.legs[k]  # the leg stays bare behind the plate
        s.tube([knee + F @ V(.9, 0, -.6), knee + (ank - knee) * .9 + F @ V(.8, 0, 0)], [(1.6, 1.9), (1.1, 1.4)], "shin", 10, 2, side=F @ V(0, 1, 0), straight=True)


def locks(s, b, mat="hair", long=1.0, thick=1.0):
    """Smooth hair over the ears and a tail that swings behind."""
    hair(s, b, mat, style="cap", thick=.8 * thick, ridge=.08)
    tail(s, b, mat, [(-.55, 0, .62), (-1.12, 0, .42), (-1.42, .1, -.25), (-1.45 * long, .15, -1.0 * long), (-1.55 * long, .15, -1.75 * long)], (1.5 * thick, 2.1 * thick, 1.9 * thick, 1.4 * thick, .4))


def band(s, b, mat="bright", gem=None):
    """A thin plate over the forehead, from temple to temple."""
    r = b.b["head"]
    R = b.HEAD @ turn(0, -8)
    s.tube([b.head + R @ V(math.cos(a) * (r + .75), math.sin(a) * (r + .55), r * .42) for a in np.radians((-84, -56, -28, 0, 28, 56, 84))], [(.4, .7), (.5, 1.0), (.55, 1.35), (.6, 1.6), (.55, 1.35), (.5, 1.0), (.4, .7)], mat, 8, 2, side=R @ V(0, 0, 1))
    if gem:
        s.blob(b.head + R @ V(r + 1.3, 0, r * .45), (.6, .9, .9), gem, b.HEAD, (7, 9))


LEATHER = dict(skin=C(255, 188, 112), bodice=C(255, 206, 142), shin=C(150, 172, 180, shine=.2), bright=C(190, 218, 222, shine=.25, rough=.45), helmet=C(128, 148, 156, shine=.55, rough=.3))


@figure("s3-amazon-leader", "s3", TALL, {**AMAZON, **ARMS, **STEEL3, **LEATHER, **dict(hair=C(240, 194, 26))}, leading(12), wide=True)
def _(s, b, x):
    """Long yellow hair with a band of steel and a red feather, a golden belt, golden plates on the shoulders."""
    warrior(s, b)
    locks(s, b, long=1.15)
    band(s, b, "bright", "team")
    r = b.b["head"]
    tail(s, b, "field", [(-.1, 0, .95), (-.25, 0, 1.45), (-.7, 0, 1.75), (-1.3, 0, 1.6), (-1.7, 0, 1.1)], (.7, 1.2, 1.4, 1.2, .4), .5)
    caps(s, b, "brass", .75)
    ring(s, b, .06, 4.5, 5.0, .8, 1.2, "brass")
    sword(s, b.arms["R"][2], points(b), 15, "blade", "grip", 0, 1.8)
    shield(s, b, "square", 1.5, "field", "bright", "gold")


# --- the tribes' own fighters; III shows the rank on the helmet: bare, a tuft, a brush

def tuft(s, b, mat="team", size=1.0, high=1.08):
    """A bundle of feathers that stands on the crown of the helmet."""
    s.blob(b.head + b.HEAD @ V(-.7, 0, b.b["head"] * high + 3.0 * size), (1.7 * size, 1.5 * size, 3.2 * size), mat, b.HEAD @ turn(0, -10), (8, 10), rough=.2, seed=2)


def soldier(s, b, rank, tall=1.08, brush=None, size=1.0, mat="steel"):
    casque(s, b, mat, "steel2", tall, long=True)
    if rank == 1:
        s.blob(b.head + b.HEAD @ V(-.3, 0, b.b["head"] * tall + .9), (.7, .7, 1.1), "steel", b.HEAD, (7, 9))
    elif rank == 2:
        tuft(s, b, high=tall, size=size)
    elif brush:
        brush(s, b)
    else:
        bristles(s, b, ("team",), 1.35, 34, 172, high=.4)


def ranks(name, body, looks, moves, dress):
    for rank in (1, 2, 3):
        figure(f"{name}{rank}", "s3", body, looks(rank) if callable(looks) else looks, moves, wide=True)(lambda s, b, x, rank=rank: dress(s, b, x, rank))


def _(s, b, x, rank):
    """The bearer of the standard. Where he lifts it, wounds close. The best wears a lion's skin on the shoulders."""
    face(s, b)
    limbs(s, b, shoes="sandals", sleeve=("team", .40, .5), cuffs="brace")
    tunic(s, b, "team", low=-4.8)
    banded(s, b, "steel", "steel2", .06)
    caps(s, b, "white", .85)
    if rank == 3:
        trunk(s, b, [(.52, 5.2, 6.1, -.3), (.7, 4.9, 5.9), (.86, 4.1, 5.2), (.98, 2.8, 3.4)], "pelt", out=.75, gap=(-52, 52), folds=(.10, 9), hem=False)
        q = b.middle + b.C @ V(-4.6, 0, -3)
        s.tube([q, q + b.C @ V(-.9, .4, -4.0), q + b.C @ V(-1.0, .7, -8.0)], [(.8, .7), (.55, .55), (1.0, .9)], "pelt2", 8, 4)
    soldier(s, b, rank)
    # the standard
    h, d = b.arms["R"][2], points(b)
    top = h + d * 27
    s.rod(h - d * 10.5, top, 1.15, "shaft", n=7)
    across = b.C @ unit(V(.55, 1, 0))
    across = unit(across - d * across.dot(d))
    y = top - d * 1.0
    s.rod(y - across * 7.6, y + across * 7.6, .9, "grip", n=6)
    f = np.cross(across, d)
    t = x.get("t") or 0
    u = np.linspace(-6.8, 6.8, 9)
    rows = np.array([[y + across * k - d * z + f * (.6 * math.sin(k * .8 + 6.3 * t) * z / 10 + .3) for k in u] for z in (0, 5.2, 10.4, 12.6)])
    s.grid(rows[:3], "field", closed=False)
    s.grid(rows[:3][::-1], "field", closed=False)
    s.grid(rows[2:], "gold", closed=False)
    s.grid(rows[2:][::-1], "gold", closed=False)
    for q in range(rank):  # golden discs below the cloth, one for each rank
        s.blob(y - d * (14.6 + 2.9 * q), (1.9, 1.9, 1.2), "gold", axes(d) @ turn(0, 90), (8, 12))
    s.lathe(y - d * 5.4 + f * 1.1, axes(f) @ turn(0, 90), [(2.9, 0), (2.3, .5), (.1, .6)], "grip", 12)
    s.lathe(y - d * 5.4 - f * .5, axes(-f) @ turn(0, 90), [(2.9, 0), (2.3, .5), (.1, .6)], "grip", 12)
    if rank == 1:
        spear(s, top, d, .1, .1, "blade", size=1.1)
    elif rank == 2:
        s.lathe(top + d * 2.0, axes(f) @ turn(0, 90), [(1.3, -.7), (2.7, -.7), (2.7, .7), (1.3, .7), (1.3, -.7)], "grip", 14, soft=False)
        s.blob(top + d * 2.0, (1.0,) * 3, "blade", n=(6, 8))
    else:
        s.blob(top + d * 2.0, (1.7, 1.7, 2.2), "grip", axes(f), (8, 10))
        s.blob(top + d * 4.2 + f * .8, (1.1,) * 3, "grip", n=(6, 8))
        for m in (1, -1):
            s.tube([top + d * 2.2, top + d * 4.8 + across * m * 3.0, top + d * 3.6 + across * m * 6.0], [(1.4, .6), (2.2, .6), (.5, .4)], "grip", 8, 4, side=d)
    if x.get("load") == "bless" and 0 < x["light"] < 1:
        q = x["light"]
        for i in range(16):
            a, k = i * 2.4, (q * 1.6 + i / 16) % 1
            e = math.sin(math.pi * q) * math.sin(math.pi * k)
            if e > .12:
                s.blob(V(math.cos(a) * (10 - 2 * k), math.sin(a) * (10 - 2 * k), 2 + 24 * k), (1.0 * e + .25,) * 3, "spark", n=(5, 6))


ranks("s3-roman-special", SLIM, {**ROME, **ARMS, **STEEL3}, dict(walk=acts.going(12, acts.STANDARD, dict(load="standard")), heal=acts.blessing(17), fight=acts.pole_fight(25), die=acts.dying(12, acts.STANDARD, "standard")), _)


def _(s, b, x, rank):
    """The slinger: a bag of stones at the side, a small shield on the arm; the loaded sling hangs from the hand, or turns above the head."""
    face(s, b)
    if rank == 1:
        nemes(s, b, "hair", None, "blue")
    elif rank == 2:
        nemes(s, b, "hair", None, "gold")
    else:
        golden(s, b)
        feathers(s, b)
    limbs(s, b, shoes="bare", cuffs="blue")
    trunk(s, b, CHEST, "skin")
    muscles(s, b)
    kilt(s, b, top=.2, low=-4.6)
    ring(s, b, .16, 5.5, 6.0, .5, .9, "dark")
    collar(s, b, "blue", ("white", "brass", "brass")[rank - 1], 1.0)
    if rank == 3:
        banded(s, b, "blue", "dark", .46, False, None, 1)
    strap(s, b, [(.95, 70, 2.9, 3.7), (.8, 40, 4.3, 5.3), (.5, 0, 5.4, 6.0), (.22, -50, 5.7, 6.2)], 1.5, "dark")
    bag(s, b, "leather", 1, 1.9)
    for i in range(3):  # stones look out of the bag
        s.blob(b.at(0)[0] + b.at(0)[1] @ V(2.0 - 1.9 * i, b.b["belly"][1] + 2.5, 1.5 + (i == 1) * .7), (1.5,) * 3, "shot", n=(6, 8))
    k, t = x.get("load"), x.get("t") or 0
    h = b.arms["R"][2]
    if k == "sling":
        w = b.pose.get("whirl", 0)
        if t < .16:  # the stone goes into the pouch
            p = (b.hand("L")[0] + h) / 2
            s.tube([h, h + V(.3, .4, -2.4), p + V(0, 0, -2.6)], [.55] * 3, "rope", 5, 3)
            s.blob(p + V(.2, 0, -1.6), (1.6,) * 3, "shot", n=(7, 9))
        elif t < .72:
            a = 2 * math.pi * 3.4 * (t - .16) / .56
            reach = 11.5 * max(w, .4)
            at = lambda a: h + V(-math.cos(a) * reach, math.sin(a) * reach, 2.2 * max(w, .4))
            for m in (1, -1):
                s.tube([h, (h + at(a)) / 2 + V(0, 0, .9 * m), at(a)], [.6, .6, .8], "rope", 5, 3)
            s.blob(at(a), (2.2,) * 3, "shot", n=(7, 9))
            if w > .5:  # the way it came
                s.tube([at(a - .28 - .17 * i) for i in range(12)], [.95 - .07 * i for i in range(12)], "whirl", 5, 1)
        else:
            e = V(7.5, 0, -2.0 - 16 * (t - .72))
            s.tube([h, h + e * .5 + V(0, .3, .8), h + e], [.6, .55, .5], "rope", 5, 3)
            if t < .88:
                s.blob(h + V(5 + 130 * (t - .74), 0, 3.6 - 30 * (t - .74)), (2.2,) * 3, "shot", n=(7, 9))
    else:
        a = .45 * math.sin(2 * math.pi * t)  # it hangs from the hand and swings with the step
        e = b.H @ V(math.sin(a) * 8.5, -1.8, -math.cos(a) * 8.5)
        for m in (1, -1):
            s.tube([h, h + e * .55 + b.H @ V(1.5 * m, 0, 0), h + e + b.H @ V(1.7 * m, 0, .4)], [.55, .55, .6], "rope", 5, 3)
        s.blob(h + e + V(0, 0, -.5), (2.7, 1.7, 1.3), "leather", n=(6, 9))
        s.blob(h + e + V(0, 0, .5), (2.1,) * 3, "shot", n=(7, 9))


ranks("s3-egyptian-special", SLIM, {**EGYPT, **ARMS, **STEEL3, **dict(hair=C(84, 48, 24, shine=.15), rope=C(240, 206, 128), whirl=C(216, 206, 170, vary=.2), shot=C(204, 204, 204))}, dict(walk=acts.going(12, acts.one_hand((3.0, -7.4, -3.4), (0, 0, -1)), dict(load="walk")), fight=acts.slinging(25), die=acts.dying(12, acts.one_hand((3.0, -7.4, -3.4), (0, 0, -1)), "walk")), _)


def _(s, b, x, rank):
    """The lance that spits fire: a bamboo tube bound to a pole."""
    face(s, b)
    limbs(s, b, shoes="shoes", leggings=("trousers", 1.6, .15), sleeve=("team", .62, .5), cuffs="dark" if rank < 3 else "brass")
    tunic(s, b, "team", low=-4.2)
    banded(s, b, "steel", "steel2", .12)
    caps(s, b, "steel", .95)
    belt(s, b, "dark", .10, .6, 1.3, None if rank < 3 else "brass")
    soldier(s, b, rank, 1.14, brush=crest, size=1.25, mat="casque")
    h, d = b.arms["R"][2], points(b)
    fight = x.get("load") == "burn"
    e = h + d * (16 if fight else 14)
    s.rod(h - d * 16, e, 1.0, "shaft", n=7)
    s.rod(e - d * 1.0, e + d * 9.5, 2.3, "bamboo", n=12)
    for q in (0, 8.4):
        s.rod(e + d * (q - .8), e + d * (q + .8), 2.65, "dark" if rank < 3 else "gold", n=12)
    s.rod(e + d * 9.45, e + d * 9.6, 1.8, "black", n=10)
    s.blob(e + d * 9.8, (1.5,) * 3, "fire2", n=(7, 9))  # it glows, ready to spit
    s.tube([e - d * 1.6, e - d * 2.4 + V(0, 0, -1.8), e - d * 3.2 + V(0, 0, -3.4)], [(1.0, .6), (1.4, .6), (.5, .4)], "team", 7, 3)
    if fight:
        flames(s, e + d * 9.0, d, x["flame"], 1.05 + .15 * rank)


ranks("s3-asian-special", SLIM, {**ASIA, **ARMS, **STEEL3, **ASIAN}, dict(walk=acts.going(12, acts.PIKE, dict(load="lance")), fight=acts.burning(25), die=acts.dying(12, acts.PIKE, "lance")), _)


def net(s, c, R, wide, sag=0.0, mat="net", spin=0.0):
    """A round net: ropes from the middle to the rim, rings across, weights along the rim. R: x, y lie in its plane."""
    k = 10
    at = lambda i, t: c + R @ (turn(360 * i / k + spin) @ V(wide * t, 0, 0) + V(0, 0, -sag * t * t))
    for i in range(k):
        s.tube([at(i, t) for t in (.04, .35, .7, 1)], [.42, .45, .45, .5], mat, 5, 2)
        s.blob(at(i, 1.03), (.95,) * 3, "lead", n=(5, 7))
        for t in (.34, .67, 1):
            s.rod(at(i, t), at(i + 1, t), .40, mat, n=5)


def folded(s, b, mat="net"):
    """The net over the right shoulder, the hand holds it in front."""
    pts = [b.arms["R"][2], b.middle + b.C @ V(1.6, -4.4, 3.4), b.middle + b.C @ V(-3.6, -4.8, 2.6), b.middle + b.C @ V(-5.6, -4.6, -3.0), b.middle + b.C @ V(-5.4, -4.4, -9.4)]
    s.tube(pts, [(1.2, 1.2), (2.4, 1.4), (2.8, 1.5), (3.3, 1.6), (3.7, 1.4)], "netdark", 10, 4)
    side = b.C @ V(0, 1, 0)
    out = [b.C @ unit(V(*q)) for q in ((.6, 0, 1), (.4, 0, 1), (-.7, 0, .7), (-1, 0, .1), (-1, 0, 0))]
    for e in (1, -1):  # ropes that cross each other
        for o in (0, 1):
            s.tube([p + n * 1.6 + side * e * (1, -1)[(i + o) % 2] * (1.0 + .5 * i) for i, (p, n) in enumerate(zip(pts, out))], [.45, .5, .5, .5, .5], mat, 5, 3)
    for i in range(5):
        s.blob(pts[-1] + side * (i - 2) * 1.6 + b.C @ V(-.6, 0, -.6 - .5 * (i % 2)), (1.0,) * 3, "lead", n=(5, 7))


def _(s, b, x, rank):
    """The thrower of nets: one over the shoulder, a spear in the other hand."""
    warrior(s, b)
    locks(s, b)
    r = b.b["head"]
    if rank != 2:
        band(s, b, "bright", "team" if rank == 3 else None)
    else:  # high and pointed, open behind for the hair
        def form(p):
            q = p.copy()
            h = np.clip(p[..., 2] / (r * 1.55), 0, 1)
            q[..., 1] *= 1 - .55 * h ** 2
            q[..., 0] = q[..., 0] * (1 - .40 * h ** 2) - .4 * h
            return q
        s.cap(b.head, b.HEAD, (r * 1.02, r * .98, r * 1.6), lambda a: 26 - 40 * smooth(46, 60, abs(a)) + 76 * smooth(86, 118, abs(a)), .9, "helmet", form=form)
    spear(s, b.arms["L"][2], b.C @ unit(V(.26, .10, 1)), 13, 13, "helmet", "wood", size=1.4, r=.85)
    k, t = x.get("load"), x.get("t") or 0
    if k != "cast":
        folded(s, b)
        return
    h, w = b.arms["R"][2], b.pose.get("whirl", 0)
    if t < .12 or t > .90:
        folded(s, b)
    elif t < .62:  # it turns and opens
        a = 360 * 2.6 * (t - .12) / .50
        e = 3.5 + 5.0 * smooth(.12, .5, t)
        d = turn(-a) @ V(1, 0, 0)
        c = h + V(0, 0, 1.4) + d * (e * .8)
        net(s, c, axes(unit(d + V(0, 0, .25))) @ turn(0, 0, 0), e, sag=2.6, spin=a)
        s.rod(h, c, .6, "net", n=6)
    elif t < .80:  # on its way
        g = (t - .62) / .18
        net(s, h * (1 - g) + (h + V(25, 0, -1)) * g + V(3, 0, 2 + 6 * g * (1 - g)), turn(0, 62 - 30 * g), 8.4 + 1.6 * g, sag=2.5, spin=50 * g)


ranks("s3-amazon-special", TALL, lambda rank: {**AMAZON, **ARMS, **STEEL3, **LEATHER, **dict(net=C(244, 220, 158), netdark=C(122, 84, 44, vary=.3), lead=C(96, 104, 116, shine=.3), hair=(C(196, 74, 20), C(26, 28, 72, shine=.2), C(244, 186, 40))[rank - 1])}, dict(walk=acts.going(12, acts.NET, dict(load="net")), fight=acts.netting(25), die=acts.dying(12, acts.NET, "net")), _)
