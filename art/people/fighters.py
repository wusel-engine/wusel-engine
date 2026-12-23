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


def shield(s, b, kind="round", size=1.0, face_="team", rim="iron", boss="iron", mark=None, hand="L"):
    h = b.arms[hand][2]
    n = unit(b.C @ V(.70, .70, .12)) if b.pose.get("handL", (0,))[0] != "world" else V(.7, .7, 0)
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
STEEL3 = {**STEEL, "steel": C(88, 102, 120, shine=1.0, rough=.2), "steel2": C(34, 40, 50, shine=.3), "bright": C(160, 178, 194, shine=.8, rough=.25), "shaft": C(232, 150, 52), "blade": C(176, 192, 206, shine=.8, rough=.25), "dark": C(30, 28, 34)}
SLIM = {**MAN, "hip": 15.0, "head": 4.75, "shoulder": (.80, 5.7), "arm": (2.05, 1.65, 1.75, 1.35), "leg": (3.1, 2.35, 2.45, 1.85), "girth": ((0, 1.07, 1.05), (.3, 1.03, 1.01), (.6, .99, .99), (.8, .98, 1.0), (1, .98, 1.0))}
SLIM4 = {**MAN4, "head": 4.75, "shoulder": (.80, 5.3), "arm": (2.0, 1.6, 1.7, 1.25), "leg": (2.95, 2.1, 2.2, 1.55), "girth": ((0, .96, .92), (.3, .95, .92), (.6, .90, .90), (.8, .86, .94), (1, .88, .94))}
STOUT4 = {**MAN4, "head": 4.75, "shoulder": (.80, 5.4), "arm": (2.3, 1.85, 1.9, 1.4), "leg": (2.95, 2.1, 2.2, 1.6), "girth": ((0, 1.05, 1.02), (.3, 1.07, 1.03), (.6, .97, .97), (.8, .90, .95), (1, .90, .94))}
TALL = {**WOMAN, "hip": 21.2, "head": 4.6, "arm": (1.85, 1.5, 1.55, 1.2), "leg": (3.4, 2.4, 2.5, 1.7), "girth": ((0, 1.12, 1.12), (.3, 1.06, 1.06), (.7, 1.10, 1.12), (1, 1.1, 1.12))}


def casque(s, b, mat="steel", rim="steel2", tall=1.08, face=56, nape=True, cheeks=True, brow=33, side=0):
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
            return q
        s.cap(at, R, (r * .95, r * .95, r * 1.0), lambda a: 6 - 62 * smooth(92, 118, abs(a)), .75, mat, top=8, n=(9, 44), form=flare)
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
        s.tube([b.head + R @ (d * (r + .6)), b.head + R @ (d * (r + 2.2 * size * e)), b.head + R @ (d * (r + 4.3 * size * e))], [(.75, .75), (1.0, .95), (.85, 1.0)], mats[i % len(mats)], 7, 2)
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
    return dict(walk=acts.going(n, acts.PIKE, dict(load="pike")), fight=acts.thrusting(12))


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
    tunic(s, b, "team", low=-3.4)
    if rank == 1:
        vest(s, b, "brace", low=.1, gap=0, out=.3)
        belt(s, b, "brown", .12, .5, 1.3)
    else:
        banded(s, b, straps="brace", low=.1)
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


# --- leaders of III: the armour of the soldiers with gold, the largest brush, a cloak of the player's

def leading(n):
    return dict(walk=acts.going(n, acts.SWORD, dict(load="sword")), fight=acts.striking(13))


def cloak(s, b, low=-2.0, border=None, gap=118):
    trunk(s, b, [(low, 5.7, 6.0, -1.4), (0, 5.4, 6.0, -.8), (.35, 5.4, 6.0, -.4), (.7, 5.0, 6.0), (.88, 4.1, 5.2), (.98, 2.8, 3.4)], "team", out=.7, gap=(-gap, gap), folds=(.07, 9), hem=False)
    if border:
        for m in (1, -1):
            s.blob(b.neck + b.C @ V(2.4, m * 3.2, -1.4), (1.0, 1.1, 1.0), border, b.C, (7, 9))


@figure("s3-roman-leader", "s3", SLIM, {**ROME, **ARMS, **STEEL3}, leading(12), wide=True)
def _(s, b, x):
    """Dark steel with golden edges, the brush of the helmet from ear to ear."""
    face(s, b)
    limbs(s, b, shoes="sandals", sleeve=("team", .40, .5), cuffs="brass")
    tunic(s, b, "team", low=-3.6)
    banded(s, b, "steel", "steel2", .06)
    ring(s, b, .06, 5.3, 5.9, .7, 1.2, "brass")
    caps(s, b, "white", .85)
    cloak(s, b, border="brass")
    casque(s, b, "steel", "brass")
    bristles(s, b, ("team",), .95, side=True, base="brass", high=.4)
    greaves(s, b, "brass")
    sword(s, b.arms["R"][2], points(b))
    shield(s, b, "round", .95, "team", "brass", "brass")


@figure("s3-egyptian-leader", "s3", SLIM, {**EGYPT, **ARMS, **STEEL3, **dict(hair=C(84, 48, 24, shine=.15))}, leading(12), wide=True)
def _(s, b, x):
    """The striped cloth under a golden crown with a snake, a broad collar, a sickle sword."""
    face(s, b)
    nemes(s, b, "brass", "blue", None)
    r = b.b["head"]
    s.lathe(b.head, b.HEAD @ turn(0, -8), [(r * .9, r * .40), (r + 1.0, r * .42), (r + 1.1, r * .75), (r * .7, r * 1.0)], "brass", 24, soft=False)
    s.lathe(b.head, b.HEAD @ turn(0, -8), [(r * .8, r * .9), (r * .78, r * 1.2), (r * .5, r * 1.55), (.1, r * 1.65)], "blue", 20)
    s.tube([b.head + b.HEAD @ V(r + .9, 0, r * .55), b.head + b.HEAD @ V(r + 1.7, 0, r * .95), b.head + b.HEAD @ V(r + 1.0, 0, r * 1.3)], (.6, .8, .5), "brass", 7, 3)
    limbs(s, b, shoes="bare", cuffs="brass")
    trunk(s, b, CHEST, "skin")
    muscles(s, b)
    kilt(s, b, "team", low=-3.8, top=.2)
    ring(s, b, .14, 5.5, 6.0, .7, 1.2, "brass")
    collar(s, b, "blue", "brass", 1.15)
    cloak(s, b, 0)
    sword(s, b.arms["R"][2], points(b), 11, "blade", "brass", 3.0, 1.0)
    shield(s, b, "square", .95, "brass", "blue", "blue")


@figure("s3-asian-leader", "s3", SLIM, {**ASIA, **ARMS, **STEEL3, **dict(steel=C(112, 128, 146, shine=1.0, rough=.2))}, leading(12), wide=True)
def _(s, b, x):
    """Bright plates over red, a golden crescent on the helmet, a long curved sword."""
    face(s, b)
    limbs(s, b, shoes="shoes", leggings=("trousers", 1.6, .2), sleeve=("team", .9, .6), cuffs="steel")
    tunic(s, b, "team", low=-3.6)
    banded(s, b, "steel", "steel2", .1)
    ring(s, b, .10, 5.3, 5.9, .7, 1.2, "brass")
    caps(s, b, "steel", 1.05, edge="brass")
    cloak(s, b, border="brass")
    casque(s, b, "steel", "brass", 1.14)
    r = b.b["head"]
    for m in (1, -1):
        s.tube([b.head + b.HEAD @ V(*q) for q in ((r + .9, 0, r * .62), (r + .7, m * 2.0, r * .95), (r + .2, m * 3.0, r * 1.5), (r * .8, m * 2.6, r * 1.95))], (.9, .85, .7, .2), "brass", 8, 4, .5)
    plume(s, b, ("team",), 1, 1.1, at=(-.2, 1.05))
    sword(s, b.arms["R"][2], points(b), 13, "blade", "brass", 1.6, .85)
    shield(s, b, "round", .85, "team", "brass", "steel")


def warrior(s, b, metal="bright", hairs="hair", long=-9.5, cuffs="bright"):
    """What the women in arms wear: a bodice of leather with plates of steel on breast and shoulders, a long narrow cloth before and behind, greaves."""
    face(s, b, nose=.75, jaw=1.3)
    limbs(s, b, shoes="sandals", cuffs=cuffs)
    trunk(s, b, SHE, "bodice", hem=False)
    trunk(s, b, SHE[3:], "skin", hem=False, out=.05)
    trunk(s, b, [(-2.4, 5.2, 5.8), (-1.0, 5.1, 5.7), (0, 4.6, 5.1), (.14, 4.1, 4.6)], "team", out=.3, close=False)
    trunk(s, b, [(.44, 3.4, 3.8), (.60, 3.8, 4.3), (.80, 3.7, 4.3)], metal, out=.5, hem=False, close=False)
    bosom(s, b, metal, 1.02)
    ring(s, b, .10, 4.4, 4.9, .7, 1.2, "brown")
    for c in (1, -1):
        s.tube([b.pelvis + b.H @ V(c * 4.8, 0, .8), b.pelvis + b.H @ V(c * 6.0, 0, -3.5), b.pelvis + b.H @ V(c * 6.4, 0, long)], [(2.1, .45), (2.3, .5), (2.4, .4)], "team", 10, 5, side=b.H @ V(0, 1, 0))
    for k, m in (("L", 1), ("R", -1)):
        a, e, h = b.arms[k]
        s.blob(a + unit(e - a) * .5 + b.C @ V(0, m * .2, .3), (1.9, 1.7, 1.5), metal, b.C, (8, 10))
    greaves(s, b, metal)


def locks(s, b, mat="hair", long=1.0, thick=1.0):
    """Hair to the shoulders and a tail that swings behind."""
    hair(s, b, mat, style="bob", thick=.8 * thick)
    tail(s, b, mat, [(-.75, 0, .75), (-1.35, 0, .6), (-1.75 * long, .1, -.2), (-1.8 * long, .15, -1.1 * long)], (1.3, 1.8, 1.6, .4))


@figure("s3-amazon-leader", "s3", TALL, {**AMAZON, **ARMS, **STEEL3, **dict(hair=C(244, 186, 40), bodice=C(150, 88, 44))}, leading(12), wide=True)
def _(s, b, x):
    """White wings on a golden circlet, golden plates, a short cloak of the player's."""
    warrior(s, b, "bright", cuffs="brass")
    locks(s, b)
    r = b.b["head"]
    s.lathe(b.head, b.HEAD @ turn(0, -8), [(r * .9, r * .36), (r + 1.0, r * .36), (r + .95, r * .62), (r * .8, r * .7)], "brass", 26, soft=False)
    for m in (1, -1):
        for i in range(3):
            s.tube([b.head + b.HEAD @ V(.6, m * (r + .8), r * .5), b.head + b.HEAD @ V(-1.0 - i * 1.0, m * (r + 1.7), r * (1.15 - i * .2)), b.head + b.HEAD @ V(-2.6 - i * 1.2, m * (r + 1.4), r * (1.65 - i * .42))], [(.7, .5), (1.1, .5), (.3, .3)], "white", 7, 3)
    ring(s, b, .10, 4.4, 4.9, .9, 1.4, "brass")
    cloak(s, b, 0, "brass", 128)
    sword(s, b.arms["R"][2], points(b), 11.5)
    shield(s, b, "round", .9, "team", "brass", "brass")


# --- the tribes' own fighters; III shows the rank on the helmet: bare, a tuft, a brush

def tuft(s, b, mat="team", size=1.0, high=1.08):
    """A bundle of feathers that stands on the crown of the helmet."""
    s.blob(b.head + b.HEAD @ V(-.5, 0, b.b["head"] * high + 2.6 * size), (1.6 * size, 1.4 * size, 2.8 * size), mat, b.HEAD @ turn(0, -8), (8, 10), rough=.2, seed=2)


def soldier(s, b, rank, tall=1.08, brush=None):
    casque(s, b, "steel", "steel2", tall)
    if rank == 1:
        s.blob(b.head + b.HEAD @ V(-.3, 0, b.b["head"] * tall + .9), (.7, .7, 1.1), "steel", b.HEAD, (7, 9))
    elif rank == 2:
        tuft(s, b, high=tall)
    elif brush:
        brush(s, b)
    else:
        bristles(s, b, ("team",), .95, 24, 160, high=.5)


def ranks(name, body, looks, moves, dress):
    for rank in (1, 2, 3):
        figure(f"{name}{rank}", "s3", body, looks(rank) if callable(looks) else looks, moves, wide=True)(lambda s, b, x, rank=rank: dress(s, b, x, rank))


def _(s, b, x, rank):
    """The bearer of the standard, a lion's skin on the shoulders. Where he lifts it, wounds close."""
    face(s, b)
    limbs(s, b, shoes="sandals", sleeve=("team", .40, .5), cuffs="brace")
    tunic(s, b, "team", low=-3.6)
    banded(s, b, "steel", "steel2", .06)
    # the skin: a small cape over the shoulders, its tail hangs down
    trunk(s, b, [(.52, 5.2, 6.1, -.3), (.7, 4.9, 5.9), (.86, 4.1, 5.2), (.98, 2.8, 3.4)], "pelt", out=.75, gap=(-52, 52), folds=(.10, 9), hem=False)
    q = b.middle + b.C @ V(-4.6, 0, -3)
    s.tube([q, q + b.C @ V(-.9, .4, -4.0), q + b.C @ V(-1.0, .7, -8.0)], [(.8, .7), (.55, .55), (1.0, .9)], "pelt2", 8, 4)
    soldier(s, b, rank)
    # the standard
    h, d = b.arms["R"][2], points(b)
    top = h + d * 26
    s.rod(h - d * 10.5, top, .8, "shaft", n=7)
    across = b.C @ V(0, 1, 0)
    across = unit(across - d * across.dot(d))
    y = top - d * 1.5
    s.rod(y - across * 6.2, y + across * 6.2, .7, "brass", n=6)
    f = np.cross(across, d)
    t = x.get("t") or 0
    u = np.linspace(-5.6, 5.6, 9)
    rows = np.array([[y + across * k - d * z + f * (.5 * math.sin(k * .9 + 6.3 * t) * z / 10 + .3) for k in u] for z in (0, 4.2, 8.4, 9.9)])
    s.grid(rows[:3], "team", closed=False)
    s.grid(rows[:3][::-1], "team", closed=False)
    s.grid(rows[2:], "brass", closed=False)
    s.grid(rows[2:][::-1], "brass", closed=False)
    s.lathe(y - d * 4.4 + f * 1.1, axes(f) @ turn(0, 90), [(2.4, 0), (1.9, .4), (.1, .5)], "brass", 12)
    s.lathe(y - d * 4.4 - f * .5, axes(-f) @ turn(0, 90), [(2.4, 0), (1.9, .4), (.1, .5)], "brass", 12)
    if rank == 1:
        spear(s, top, d, .1, .1, "iron")
    elif rank == 2:
        s.lathe(top + d * 1.8, axes(f) @ turn(0, 90), [(1.2, -.5), (2.3, -.5), (2.3, .5), (1.2, .5), (1.2, -.5)], "brass", 14, soft=False)
        s.blob(top + d * 1.8, (.9,) * 3, "iron", n=(6, 8))
    else:
        s.blob(top + d * 1.8, (1.5, 1.5, 2.0), "brass", axes(f), (8, 10))
        s.blob(top + d * 3.8 + f * .8, (1.0,) * 3, "brass", n=(6, 8))
        for m in (1, -1):
            s.tube([top + d * 2.0, top + d * 4.4 + across * m * 2.6, top + d * 3.4 + across * m * 5.2], [(1.2, .5), (1.9, .5), (.4, .3)], "brass", 8, 4, side=d)
    if x.get("load") == "bless" and 0 < x["light"] < 1:
        q = x["light"]
        for i in range(16):
            a, k = i * 2.4, (q * 1.6 + i / 16) % 1
            e = math.sin(math.pi * q) * math.sin(math.pi * k)
            if e > .12:
                s.blob(V(math.cos(a) * (10 - 2 * k), math.sin(a) * (10 - 2 * k), 2 + 24 * k), (1.0 * e + .25,) * 3, "spark", n=(5, 6))


ranks("s3-roman-special", SLIM, {**ROME, **ARMS, **STEEL3}, dict(walk=acts.going(12, acts.STANDARD, dict(load="standard")), heal=acts.blessing(17), fight=acts.pole_fight(25)), _)


def _(s, b, x, rank):
    """The slinger: a bag of stones at the side; the sling hangs from the hand, or turns above the head."""
    face(s, b)
    r = b.b["head"]
    if rank == 1:
        nemes(s, b, "white", "blue", "blue")
    else:
        nemes(s, b, "hair", None, "brass")
        if rank == 3:
            s.cap(b.head, b.HEAD, (r * .95, r * .95, r * 1.0), lambda a: 34, .9, "brass")
            for i in range(9):
                a = 2 * math.pi * i / 9
                s.blob(b.head + b.HEAD @ V(math.cos(a) * r * .8, math.sin(a) * r * .8, r * .98), (.75, .75, 1.2), "blue", b.HEAD, (6, 8))
    limbs(s, b, shoes="bare", cuffs="blue" if rank < 3 else "brass")
    trunk(s, b, CHEST, "skin")
    muscles(s, b)
    kilt(s, b, top=.18, low=-3.6)
    ring(s, b, .14, 5.5, 6.0, .5, .9, "dark")
    collar(s, b, "blue", ("white", "brass", "brass")[rank - 1], .95)
    if rank == 3:
        banded(s, b, "brass", "brass2", .24, False, None, 2)
    strap(s, b, [(.95, 70, 2.9, 3.7), (.8, 40, 4.3, 5.3), (.5, 0, 5.4, 6.0), (.22, -50, 5.7, 6.2)], 1.5, "leather2")
    bag(s, b, "leather2", -1, 1.3)
    k, t = x.get("load"), x.get("t") or 0
    h = b.arms["R"][2]
    if k == "sling":
        w = b.pose.get("whirl", 0)
        if t < .16:  # the stone goes into the pouch
            p = (b.hand("L")[0] + h) / 2
            s.tube([h, h + V(.3, .4, -2.4), p + V(0, 0, -2.6)], [.35] * 3, "rope", 5, 3)
            s.blob(p + V(.2, 0, -1.6), (1.2,) * 3, "shot", n=(7, 9))
        elif t < .72:
            a = 2 * math.pi * 3.4 * (t - .16) / .56
            e = V(-math.cos(a) * 9.5, math.sin(a) * 9.5, 2.2) * max(w, .4)
            s.tube([h, h + e * .5 + V(0, 0, .4), h + e], [.55, .5, .7], "rope", 5, 3)
            s.blob(h + e, (1.6,) * 3, "shot", n=(7, 9))
        else:
            e = V(5.5, 0, -2.0 - 16 * (t - .72))
            s.tube([h, h + e * .5 + V(0, .3, .8), h + e], [.4, .35, .3], "rope", 5, 3)
            if t < .80:
                s.blob(h + V(4 + 90 * (t - .74), 0, 4.0), (1.6,) * 3, "shot", n=(7, 9))
    else:
        c = 0 if x.get("t") is None else math.sin(2 * math.pi * t)
        s.tube([h, h + V(-.4 * c, .3, -3.6), h + V(-1.6 * c, .4, -7.0), h + V(-.8 * c, -.5, -3.4), h], [.5] * 5, "rope", 5, 3)
        s.blob(h + V(-1.6 * c, .4, -7.0), (1.0, 1.0, .7), "leather", n=(6, 8))


ranks("s3-egyptian-special", SLIM, {**EGYPT, **ARMS, **STEEL3, **dict(hair=C(84, 48, 24, shine=.15), rope=C(238, 206, 132), shot=C(196, 194, 190))}, dict(walk=acts.going(12, None, dict(load="walk")), fight=acts.slinging(25)), _)


def _(s, b, x, rank):
    """The lance that spits fire: a bamboo tube bound to a pole."""
    face(s, b)
    limbs(s, b, shoes="shoes", leggings=("trousers", 1.6, .15), sleeve=("team", .62, .5), cuffs="steel" if rank < 3 else "brass")
    tunic(s, b, "team", low=-3.4)
    banded(s, b, "steel", "steel2", .12)
    caps(s, b, "steel", .85)
    belt(s, b, "leather2", .10, .6, 1.3, None if rank < 3 else "brass")
    soldier(s, b, rank, 1.14, brush=lambda s, b: plume(s, b, ("team",), 1, 1.15, at=(-.15, 1.08)))
    h, d = b.arms["R"][2], points(b)
    fight = x.get("load") == "burn"
    e = h + d * (17 if fight else 13)
    s.rod(h - d * 10, e, .85, "shaft", n=7)
    s.rod(e - d * 1.0, e + d * 7.0, 1.55, "bamboo", n=12)
    for q in (0, 3.0, 6.0):
        s.rod(e + d * (q - .5), e + d * (q + .5), 1.85, "black" if rank < 3 else "gold", n=12)
    s.rod(e + d * 6.95, e + d * 7.1, 1.2, "black", n=10)
    s.tube([e - d * 1.6, e - d * 2.4 + V(0, 0, -1.6), e - d * 3.2 + V(0, 0, -3.0)], [(.8, .5), (1.2, .5), (.4, .3)], "team", 7, 3)
    if fight:
        flames(s, e + d * 7.0, d, x["flame"], .9 + .15 * rank)


ranks("s3-asian-special", SLIM, {**ASIA, **ARMS, **STEEL3, **dict(steel=C(112, 128, 146, shine=1.0, rough=.2))}, dict(walk=acts.going(12, acts.PIKE, dict(load="lance")), fight=acts.burning(25)), _)


def _(s, b, x, rank):
    """The thrower of javelins: two more on the back."""
    warrior(s, b)
    locks(s, b)
    r = b.b["head"]
    if rank == 1:
        s.lathe(b.head, b.HEAD @ turn(0, -8), [(r * .9, r * .36), (r + .95, r * .36), (r + .9, r * .62), (r * .8, r * .7)], "bright", 26, soft=False)
    else:  # high and pointed, open behind for the hair
        def form(p):
            q = p.copy()
            h = np.clip(p[..., 2] / (r * 1.5), 0, 1)
            q[..., 1] *= 1 - .45 * h ** 2
            q[..., 0] = q[..., 0] * (1 - .30 * h ** 2) - 1.0 * h
            return q
        s.cap(b.head, b.HEAD, (r * .98, r * .96, r * 1.5), lambda a: 24 - 40 * smooth(46, 60, abs(a)) + 40 * smooth(100, 130, abs(a)), .8, "bright" if rank == 2 else "brass", form=form)
    p = b.middle + b.C @ V(-4.0, 0, 0)
    d = b.C @ unit(V(-.12, .42, 1))
    for m in (-.9, .9):
        spear(s, p + b.C @ V(0, m, 0), d, 8.0, 10, "blade", size=.8, r=.5)
    if x.get("load") == "javelin" or x.get("armed"):
        spear(s, b.arms["R"][2], points(b), 13, 11, "blade", size=1.1, r=.7)


ranks("s3-amazon-special", TALL, lambda rank: {**AMAZON, **ARMS, **STEEL3, **dict(bodice=C(150, 88, 44), hair=(C(196, 74, 20), C(26, 28, 72, shine=.2), C(244, 186, 40))[rank - 1])}, dict(walk=acts.going(12, acts.one_hand((.8, -5.8, -8.2), (.97, 0, .10)), dict(load="javelin")), fight=acts.hurling(25)), _)
