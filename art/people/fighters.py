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


def helmet(s, b, mat="iron", brow=24, neck=True, cheeks=False, trim=None, thick=.8, spike=None):
    r = b.b["head"]
    line = (lambda a: brow - 74 * smooth(62 if not cheeks else 34, 92 if not cheeks else 46, abs(a))) if neck else (lambda a: brow - 14 * smooth(50, 120, abs(a)))
    s.cap(b.head, b.HEAD, (r * .97, r * .96, r * 1.04), line, thick, mat)
    if trim:
        s.lathe(b.head, b.HEAD @ turn(0, -6), [(r * .92, r * .34), (r + 1.0, r * .34), (r + .95, r * .34 + 1.1), (r * .9, r * .34 + 1.1)], trim, 26, soft=False)
    if spike:
        s.lathe(b.head, b.HEAD, [(1.6, r * 1.1), (.9, r * 1.1 + 1.6), (.05, r * 1.1 + 4.2)], spike, 10)


def crest(s, b, mat="team", size=1.0, side=False, base="gold", a0=38, a1=168):
    """A brush over the helmet, from the forehead to the neck or from ear to ear."""
    r = b.b["head"]
    R = b.HEAD @ (turn(90) if side else np.eye(3))
    if side:
        a0, a1 = 12, 168
    n = 12
    rows = []
    for i in range(n):
        a = math.radians(a0 + (a1 - a0) * i / (n - 1))
        d = V(math.cos(a), 0, math.sin(a) * 1.04)
        e = math.sin(math.pi * (i + .7) / (n + .4)) ** .5
        s.blob(b.head + R @ (d * (r + 1.5 + 1.75 * size * e)), (1.35 * size, 1.05 * size, 2.3 * size * e + .4), mat, R @ turn(0, 90 - math.degrees(a)), (7, 9), rough=.12, seed=i)
        rows.append(b.head + R @ (d * (r + 1.25)))
    s.tube(rows, [(.7, .7)] * n, base, 6, 1, straight=True)


def feathers(s, b, mats, n=5, size=1.0, spread=60, back=.35, high=.75):
    """A fan of feathers over the back of the head."""
    for i in range(n):
        q = math.radians(-spread + 2 * spread * i / max(n - 1, 1))
        d = lambda k, z: (-back - .28 * k, math.sin(q) * k * .8, z)
        tail(s, b, mats[i % len(mats)], [d(.4, high), d(.9 * size, high + .8 * size), d(1.35 * size, high + (1.0 + .5 * math.cos(q)) * size), d(1.6 * size, high + (.9 + .7 * math.cos(q)) * size)], (.7, 1.15 * size, 1.2 * size, .4), .4)


def horns(s, b, mat="white", size=1.0):
    r = b.b["head"]
    for m in (1, -1):
        s.tube([b.head + b.HEAD @ V(*q) for q in ((0, m * r * .9, r * .5), (0, m * (r * 1.35), r * .75), (.2, m * (r * 1.5), r * (.9 + .55 * size)))], (1.35, 1.1, .2), mat, 9, 4)


def plate(s, b, mat="iron", low=0.0, trim=None, out=.6):
    trunk(s, b, [q for q in CHEST if low <= q[0] < 1] + [(.99, 2.9, 3.4)], mat, out=out, hem=False, close=False)
    if trim:
        ring(s, b, low + .02, 5.3, 5.9, .9, 1.1, trim)


def strips(s, b, mat="leather", low=-3.6, trim=None):
    """The leather strips below a breastplate."""
    trunk(s, b, [(low, 5.9, 6.5), (low * .5, 5.7, 6.3), (.05, 5.3, 5.9)], mat, folds=(.10, 14), out=.55, close=False)
    if trim:
        trunk(s, b, [(low - .1, 5.95, 6.55), (low + .8, 5.9, 6.5)], trim, folds=(.10, 14), out=.7, close=False, hem=False)


def pads(s, b, mat="iron", size=1.0):
    for k, m in (("L", 1), ("R", -1)):
        a, e, h = b.arms[k]
        d = unit(e - a)
        s.blob(a + d * .8 + b.C @ V(0, m * .4, .4), (2.6 * size, 2.5 * size, 2.1 * size), mat, b.C, (8, 12))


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


# --- pikemen of IV

def pikes(n):
    return dict(walk=acts.going(n, acts.PIKE, dict(load="pike")), fight=acts.thrusting(12))


def pike(s, b, x, long=17.0, point="blade", tuft=None):
    h, d = b.arms["R"][2], points(b)
    spear(s, h, d, long + (3 if x.get("load") == "fight" else 0), 13, point, tuft=tuft)


def pikeman(tribe, manner, body, looks, dress):
    for rank in (1, 2, 3):
        figure(f"{manner}-{tribe}-pikeman{rank}", manner, body, looks, pikes(13), wide=True)(lambda s, b, x, rank=rank: dress(s, b, x, rank))


def _(s, b, x, rank):
    """Iron helmet; a leather shirt, then iron plates, then breastplate and brush."""
    face(s, b, brow="hair", nose=1.1)
    limbs(s, b, shoes="sandals", sleeve=("team", .62, .8), cuffs="leather" if rank < 3 else "iron")
    tunic(s, b, "team", low=-3.6)
    if rank == 1:
        vest(s, b, "leather", gap=0, out=.5)
    else:
        plate(s, b, "iron", trim="leather" if rank == 2 else "gold")
        strap(s, b, [(.96, 60, 2.8, 3.6), (.8, 34, 4.4, 5.4), (.5, 0, 5.6, 6.2), (.2, -40, 5.9, 6.4), (.14, -110, 5.9, 6.4), (.4, -165, 5.9, 6.4), (.75, 150, 4.6, 5.6), (.96, 90, 2.8, 3.6)], 1.5, "leather", .6)
    if rank == 3:
        pads(s, b, "iron", .92)
    helmet(s, b, "iron2" if rank == 1 else "iron", brow=30, cheeks=True, trim="gold" if rank == 3 else None, spike="iron2" if rank == 1 else None)
    if rank == 2:
        for q in (-26, 0, 26):
            a = math.radians(q)
            tail(s, b, "team", [(0, 0, 1.1), (-.1 - .1 * math.cos(3 * a), math.sin(a) * .5, 1.6), (-.4, math.sin(a) * 1.1, 1.95 + .15 * math.cos(3 * a))], (.7, 1.2, .5))
    if rank == 3:
        crest(s, b, "team", 1.05)
        greaves(s, b, "iron")
    pike(s, b, x)


pikeman("roman", "s4", MAN4, {**ROME4, **ARMS}, _)


def _(s, b, x, rank):
    """Beard and helmet; leather, mail, then plates and horns."""
    face(s, b, brow="hair", nose=1.15)
    hair(s, b, style="bob", thick=.9)
    limbs(s, b, shoes="boots", sleeve=("team", .5, .7) if rank < 3 else ("iron2", .8, .6), leggings=("trousers", 1.4, .4), gloves=None, cuffs="leather" if rank < 3 else "iron")
    tunic(s, b, "team", low=-3.4)
    if rank == 1:
        vest(s, b, "leather", gap=0, out=.5)
    elif rank == 2:
        plate(s, b, "leather2", trim="iron")
        beads(s, b, .3, 5.9, 6.4, ("iron",), 14, .55)
        beads(s, b, .55, 5.4, 6.1, ("iron",), 13, .55)
        pads(s, b, "pelt", 1.05)
    else:
        plate(s, b, "iron2", trim="gold")
        for k in (.2, .42, .64):
            ring(s, b, k, 5.6 - 1.2 * k, 6.1 - .7 * k, .75, .8, "iron")
        pads(s, b, "iron", 1.0)
    belt(s, b, "strap", .06, .9, 1.5)
    helmet(s, b, "iron2" if rank == 1 else "iron", neck=False, brow=30, trim=None if rank < 3 else "gold", spike="iron" if rank == 1 else None)
    r = b.b["head"]
    s.tube([b.head + b.HEAD @ V(r + 1.2, 0, r * .5), b.head + b.HEAD @ V(r + 1.3, 0, -.2)], (.7, .5), "iron2", 6, 2)
    if rank > 1:
        horns(s, b, "white", .5 if rank == 2 else 1.1)
    beard(s, b, "hair", 1.1)
    pike(s, b, x, tuft="team" if rank == 3 else None)


pikeman("viking", "s4", {**MAN4, "girth": ((0, 1.02, 1.0), (.3, 1.04, 1.0), (.6, .93, .92), (.8, .86, .88), (1, .88, .88))}, {**VIKING, **ARMS, **dict(leather=C(140, 80, 34))}, _)


def plume(s, b, mats, n=3, size=1.0, spread=.5, at=(-.15, .95)):
    """Long feathers that rise from the crown of the head and fall over to the back."""
    for i in range(n):
        y = 0 if n == 1 else spread * (2 * i / (n - 1) - 1)
        k = size * (1 - .22 * abs(y) / max(spread, .1))
        x, z = at
        tail(s, b, mats[i % len(mats)], [(x, y * .3, z), (x - .15 * k, y * .6, z + .75 * k), (x - .65 * k, y, z + 1.35 * k), (x - 1.45 * k, y * 1.25, z + 1.3 * k), (x - 2.1 * k, y * 1.35, z + .7 * k)], (.6, .95, 1.25, 1.2, .4), .45)


def jaguar(s, b, mat="jaguar"):
    """The skin of a jaguar's head over the hair: the snout above the forehead, the face stays free."""
    r = b.b["head"]
    s.cap(b.head, b.HEAD, (r * .98, r * .98, r * 1.03), lambda a: 40 - 74 * smooth(66, 96, abs(a)), 1.05, mat)
    s.blob(b.head + b.HEAD @ V(r * .82, 0, r * .86), (1.9, 1.8, 1.0), mat, b.HEAD, (8, 10))
    s.blob(b.head + b.HEAD @ V(r * .98, 0, r * .66), (1.3, 1.7, .5), "white", b.HEAD, (6, 10))
    s.blob(b.head + b.HEAD @ V(r * .82 + 1.8, 0, r * .95), (.6, .8, .5), "black", b.HEAD, (6, 8))
    for m in (1, -1):
        s.blob(b.head + b.HEAD @ V(-.4, m * r * .74, r * 1.02), (.8, 1.1, 1.3), mat, b.HEAD, (7, 9))
        s.blob(b.head + b.HEAD @ V(r * .5, m * r * .46, r * 1.02), (.7, .7, .5), "black", b.HEAD, (6, 8))
    rnd = np.random.RandomState(3)
    for i in range(22):
        a, e = rnd.uniform(-170, 170), rnd.uniform(42, 84) if i % 2 else rnd.uniform(-20, 40)
        if abs(a) < 100 and e < 46:
            continue
        w, u = math.radians(a), math.radians(e)
        d = V(math.cos(u) * math.cos(w), math.cos(u) * math.sin(w), math.sin(u))
        z = b.HEAD @ d
        X = unit(np.cross(V(.3, .2, 1), z))
        s.blob(b.head + z * (r * 1.02 + .95), (1.05, .95, .3), "spot", np.stack([X, np.cross(z, X), z], 1), (5, 7))


def _(s, b, x, rank):
    """Bare chest and golden cuffs; the skin of a jaguar; gold on the shoulders. White fringes, feathers falling to the back."""
    face(s, b, nose=1.1, eyes="slit")
    hair(s, b, style="cap", thick=.8, ridge=.5, waves=13)
    limbs(s, b, shoes="bare", cuffs="gold", sleeve=None if rank == 1 else ("team", .5, .6) if rank == 2 else ("gold", .4, .7))
    trunk(s, b, CHEST, "skin")
    muscles(s, b)
    trunk(s, b, [(-4.0, 5.8, 6.5), (-2.0, 5.6, 6.2), (0, 5.3, 5.9)], "white", folds=(.10, 14), out=.2, close=False)
    kilt(s, b, "team", low=-2.7, top=.2)
    if rank > 1:
        trunk(s, b, [(.06, 5.4, 6.0)] + CHEST[1:5], "jaguar", out=.5, hem=False, close=False)
        spots(s, b, "spot", (.1, .85), 6, 34, None, .75)
    if rank == 3:
        collar(s, b, "gold", "gold", wide=1.1)
        pads(s, b, "gold", 1.0)
        greaves(s, b, "gold")
    ring(s, b, .12, 5.6, 6.1, .7, 1.3, "gold")
    if rank > 1:
        jaguar(s, b)
    plume(s, b, ("team",) if rank < 3 else ("team", "white", "team"), (1, 3, 5)[rank - 1], (.75, 1.0, 1.25)[rank - 1], (0, .4, .8)[rank - 1])
    pike(s, b, x, point="black" if rank == 1 else "blade", tuft="team")


pikeman("mayan", "s4", SLIGHT4, {**MAYA, **ARMS}, _)


def _(s, b, x, rank):
    """A pointed helmet, then a closed one, then one with a brush of two colours over a bronze breastplate."""
    face(s, b, brow="hair")
    limbs(s, b, shoes="sandals", sleeve=("team", .6, .75), cuffs="black" if rank == 1 else "bronze")
    tunic(s, b, "team", low=-3.4)
    if rank == 1:
        belt(s, b, "strap", .1, .7, 1.6)
        r = b.b["head"]
        s.lathe(b.head + b.HEAD @ V(-.2, 0, r * .34), b.HEAD @ turn(0, -6), [(r * .9, -.4), (r + 1.3, -.3), (r + 1.0, 1.0), (r * .78, 3.4), (r * .34, 6.4), (.05, 9.2)], "iron", 20)
        hair(s, b, style="crop", thick=.9)
    else:
        plate(s, b, "iron2" if rank == 2 else "bronze", trim="gold")
        strips(s, b, "white" if rank == 2 else "leather", -2.8)
        pads(s, b, "iron2" if rank == 2 else "bronze", .92)
        helmet(s, b, "navy" if rank == 2 else "iron2", brow=30, cheeks=True, trim=None if rank == 2 else "gold")
        greaves(s, b, "bronze")
    if rank == 2:
        crest(s, b, "navy", .5, base="iron")
    if rank == 3:
        crest(s, b, "team", 1.1)
        r = b.b["head"]
        tail(s, b, "black", [(-1.0, 0, .9), (-1.6, 0, .3), (-1.7, 0, -.6)], (1.3, 1.7, .6))
    pike(s, b, x, point="bronze" if rank == 1 else "blade")


pikeman("trojan", "s4", MAN4, {**TROY, **ARMS}, _)


# --- leaders of III

def leading(n):
    return dict(walk=acts.going(n, acts.SWORD, dict(load="sword")), fight=acts.striking(13))


@figure("s3-roman-leader", "s3", MAN, {**ROME, **ARMS}, leading(12), wide=True)
def _(s, b, x):
    """Golden armour, the brush of the helmet from ear to ear, a cloak of the player's."""
    face(s, b)
    limbs(s, b, shoes="sandals", sleeve=("white", .6, .7), cuffs="gold")
    tunic(s, b, "white", low=-3.8)
    plate(s, b, "gold", trim="gold2")
    strips(s, b, "leather", -2.8)
    mantle(s, b, "team", -4.6, "gold", 84)
    helmet(s, b, "gold", trim="gold2")
    crest(s, b, "team", 1.15, side=True)
    greaves(s, b, "gold")
    sword(s, b.arms["R"][2], points(b))
    shield(s, b, "square", .95, "team", "gold", "gold", "gold")


@figure("s3-egyptian-leader", "s3", MAN, {**EGYPT, **ARMS}, leading(12), wide=True)
def _(s, b, x):
    """The high blue crown with the golden band, scales of gold, a sickle sword."""
    face(s, b)
    r = b.b["head"]
    s.lathe(b.head + b.HEAD @ V(-.3, 0, r * .30), b.HEAD @ turn(0, -16), [(r * .9, -.6), (r + .8, -.5), (r + .8, 2.0), (r + 1.0, 4.4), (r * .74, 6.6), (.1, 7.3)], "blue", 22, form=lambda q: q * V(1, .86, 1))
    s.lathe(b.head + b.HEAD @ V(-.3, 0, r * .30), b.HEAD @ turn(0, -16), [(r * .9, -.8), (r + 1.2, -.7), (r + 1.3, .8), (r * .9, .9)], "gold", 22, soft=False)
    s.tube([b.head + b.HEAD @ V(r + 1.0, 0, r * .55), b.head + b.HEAD @ V(r + 1.9, 0, r * .95), b.head + b.HEAD @ V(r + 1.2, 0, r * 1.3)], (.6, .8, .5), "gold", 7, 3)
    limbs(s, b, shoes="sandals", cuffs="gold")
    trunk(s, b, CHEST, "skin")
    kilt(s, b, "white", low=-4.6, top=.34, folds=(.08, 14))
    plate(s, b, "gold", .10)
    for k in (.22, .42, .62):
        ring(s, b, k, 5.6 - 1.1 * k, 6.1 - .7 * k, .8, .7, "gold2")
    collar(s, b, "blue", "gold", 1.05)
    ring(s, b, .08, 5.6, 6.1, .9, 1.8, "team")
    s.tube([b.pelvis + V(6.8, 0, .4), b.pelvis + V(7.8, 0, -2.6), b.pelvis + V(8.6, 0, -5.4)], [(.6, 1.9)] * 3, "team", 8, 3, side=V(0, 1, 0))
    mantle(s, b, "team", -4.0, "gold", 96)
    sword(s, b.arms["R"][2], points(b), 11, "bronze", "gold", 3.2, 1.1)
    shield(s, b, "oval", .95, "team", "gold", "blue", "blue")


@figure("s3-asian-leader", "s3", MAN, {**ASIA, **ARMS}, leading(12), wide=True)
def _(s, b, x):
    """Lacquered plates, a helmet with a golden crescent, a long curved sword."""
    face(s, b)
    limbs(s, b, shoes="shoes", leggings=("black", 1.7, .3), sleeve=("white", 1.0, .8), cuffs="iron2")
    trunk(s, b, CHEST, "black", out=.3)
    trunk(s, b, [(-4.4, 6.4, 7.0), (-2.2, 6.0, 6.6), (0, 5.5, 6.1)], "team", out=.6, folds=(.05, 8), close=False)
    for z in (-4.2, -2.4, -.6):
        trunk(s, b, [(z - .3, 6.4 + z * .02, 7.0), (z + .3, 6.3, 6.9)], "black", out=.75, folds=(.05, 8), close=False, hem=False)
    plate(s, b, "team", .04)
    for k in (.16, .36, .56, .76):
        ring(s, b, k, 5.6 - 1.1 * k, 6.1 - .7 * k, .75, .6, "black")
    for k, m in (("L", 1), ("R", -1)):
        a, e, h = b.arms[k]
        R = axes(unit(e - a), b.C @ V(0, m, 0))
        s.box(a + (e - a) * .45 + b.C @ V(0, m * 1.7, .3), (5.2, 4.4, .8), "team", R, True)
    helmet(s, b, "iron2", 28, trim="gold")
    r = b.b["head"]
    for m in (1, -1):
        s.tube([b.head + b.HEAD @ V(*q) for q in ((r + 1.4, 0, r * .75), (r + 1.0, m * 2.4, r * 1.05), (r + .4, m * 3.7, r * 1.75), (r * .8, m * 3.3, r * 2.35))], (1.1, 1.0, .8, .2), "gold", 8, 4, .5)
    mantle(s, b, "team", -3.4, "gold", 110)
    sword(s, b.arms["R"][2], points(b), 13, "blade", "gold", 1.6, .85)
    shield(s, b, "round", .85, "black", "gold", "gold", "team")


@figure("s3-amazon-leader", "s3", WOMAN, {**AMAZON, **ARMS, **dict(hair=C(240, 190, 50))}, leading(12), wide=True)
def _(s, b, x):
    """A golden helmet with white wings, golden breastplate, a cloak of the player's."""
    amazon(s, b, hairs="bob", mat="white", low=-3.4, ponytail=True, sleeve=("white", .3, .5), cuffs="gold")
    trunk(s, b, [(.16, 4.2, 4.6), (.42, 3.6, 3.9), (.7, 4.0, 4.5), (.86, 3.2, 3.9)], "gold", out=.8, hem=False, close=False)
    bosom(s, b, "gold", 1.12)
    strips(s, b, "leather", -2.6, "gold")
    ring(s, b, .18, 4.3, 4.7, 1.0, 1.4, "gold2")
    helmet(s, b, "gold", 28, neck=False, trim="gold2")
    r = b.b["head"]
    for m in (1, -1):
        for i in range(3):
            s.tube([b.head + b.HEAD @ V(.6, m * (r + 1.0), r * .5), b.head + b.HEAD @ V(-1.6 - i * 1.2, m * (r + 2.4), r * (1.25 - i * .22)), b.head + b.HEAD @ V(-3.6 - i * 1.5, m * (r + 2.0), r * (1.85 - i * .5))], [(.7, .5), (1.2, .5), (.3, .3)], "white", 7, 3)
    mantle(s, b, "team", -6.4, "gold", 104)
    greaves(s, b, "gold")
    sword(s, b.arms["R"][2], points(b), 11.5)
    shield(s, b, "round", .95, "team", "gold", "gold", "gold")


# --- the tribes' own fighters; III shows the rank on the helmet: bare, a tuft, a brush

def tuft(s, b, mat="team", size=1.0):
    """A bundle of feathers that stands on the crown of the helmet."""
    s.blob(b.head + b.HEAD @ V(-.4, 0, b.b["head"] * 1.05 + 2.6 * size), (1.7 * size, 1.5 * size, 2.7 * size), mat, b.HEAD @ turn(0, -8), (8, 10), rough=.2, seed=2)


def soldier(s, b, rank, mat="iron", brush=None, brow=30):
    helmet(s, b, mat, brow, cheeks=True, spike="iron2" if rank == 1 else None)
    if rank == 2:
        tuft(s, b)
    elif rank == 3:
        brush(s, b) if brush else crest(s, b, "team", 1.0)

def ranks(name, body, looks, moves, dress):
    for rank in (1, 2, 3):
        figure(f"{name}{rank}", "s3", body, looks(rank) if callable(looks) else looks, moves, wide=True)(lambda s, b, x, rank=rank: dress(s, b, x, rank))


def _(s, b, x, rank):
    """The bearer of the standard, a lion's skin on the shoulders. Where he lifts it, wounds close."""
    face(s, b)
    limbs(s, b, shoes="sandals", sleeve=("team", .6, .7), cuffs=("leather", "iron2", "gold")[rank - 1])
    tunic(s, b, "team", low=-3.6)
    plate(s, b, "iron2", trim="leather" if rank < 3 else "gold")
    # the skin: short, over the shoulders, the paws knotted on the chest
    trunk(s, b, [(.26, 5.3, 6.4, -.5), (.4, 5.7, 6.9, -.3), (.7, 5.4, 6.7), (.88, 4.4, 5.6), (1.0, 2.7, 3.2)], "pelt", out=.9, gap=(-100, 100), folds=(.09, 9), hem=False)
    for m, k in ((1, 2.6), (-1, 2.6), (0, 0)):  # legs and tail hang down behind
        top_ = b.middle + b.C @ V(-5.4, k * m, 0)
        s.tube([top_ + b.C @ V(0, 0, 2), top_ + b.C @ V(-.9, .3 * m, -2.4), top_ + b.C @ V(-1.0, .4 * m, -5.6 if m else -8.4)], [(1.5, .8), (1.1, .7), (.8, .6)] if m else [(.8, .7), (.55, .55), (1.0, .9)], "pelt" if m else "pelt2", 8, 4, side=b.C @ V(0, 1, 0))
    collar(s, b, "pelt2", wide=.9)
    for m in (1, -1):
        s.tube([b.neck + b.C @ V(2.0, m * 3.4, -1.0), b.neck + b.C @ V(4.4, m * 1.8, -3.0), b.neck + b.C @ V(5.4, m * .9, -5.4)], (1.3, 1.1, .9), "pelt", 8, 3)
    soldier(s, b, rank)
    # the standard
    h, d = b.arms["R"][2], points(b)
    top = h + d * 26
    s.rod(h - d * 10.5, top, .65, "shaft", n=7)
    across = b.C @ V(0, 1, 0)
    across = unit(across - d * across.dot(d))
    y = top - d * 1.5
    s.rod(y - across * 6.2, y + across * 6.2, .7, "gold", n=6)
    f = np.cross(across, d)
    t = x.get("t") or 0
    u = np.linspace(-5.6, 5.6, 9)
    rows = np.array([[y + across * k - d * z + f * (.5 * math.sin(k * .9 + 6.3 * t) * z / 10 + .3) for k in u] for z in (0, 4.2, 8.4, 9.9)])
    s.grid(rows[:3], "team", closed=False)
    s.grid(rows[:3][::-1], "team", closed=False)
    s.grid(rows[2:], "gold", closed=False)
    s.grid(rows[2:][::-1], "gold", closed=False)
    s.lathe(y - d * 4.4 + f * 1.1, axes(f) @ turn(0, 90), [(2.4, 0), (1.9, .4), (.1, .5)], "gold", 12)
    s.lathe(y - d * 4.4 - f * .5, axes(-f) @ turn(0, 90), [(2.4, 0), (1.9, .4), (.1, .5)], "gold", 12)
    if rank == 1:
        spear(s, top, d, .1, .1, "iron")
    elif rank == 2:
        s.lathe(top + d * 1.8, axes(f) @ turn(0, 90), [(1.2, -.5), (2.3, -.5), (2.3, .5), (1.2, .5), (1.2, -.5)], "gold", 14, soft=False)
        s.blob(top + d * 1.8, (.9,) * 3, "iron", n=(6, 8))
    else:
        s.blob(top + d * 1.8, (1.5, 1.5, 2.0), "gold", axes(f), (8, 10))
        s.blob(top + d * 3.8 + f * .8, (1.0,) * 3, "gold", n=(6, 8))
        for m in (1, -1):
            s.tube([top + d * 2.0, top + d * 4.4 + across * m * 2.6, top + d * 3.4 + across * m * 5.2], [(1.2, .5), (1.9, .5), (.4, .3)], "gold", 8, 4, side=d)
    if x.get("load") == "bless" and 0 < x["light"] < 1:
        q = x["light"]
        for i in range(16):
            a, k = i * 2.4, (q * 1.6 + i / 16) % 1
            e = math.sin(math.pi * q) * math.sin(math.pi * k)
            if e > .12:
                s.blob(V(math.cos(a) * (10 - 2 * k), math.sin(a) * (10 - 2 * k), 2 + 24 * k), (1.0 * e + .25,) * 3, "spark", n=(5, 6))


ranks("s3-roman-special", MAN, {**ROME, **ARMS}, dict(walk=acts.going(12, acts.STANDARD, dict(load="standard")), heal=acts.blessing(17), fight=acts.pole_fight(25)), _)


def _(s, b, x, rank):
    """The slinger: a bag of stones at the side; the sling hangs from the hand, or turns above the head."""
    face(s, b)
    if rank == 1:
        nemes(s, b, "white", "blue", "blue")
    else:
        hair(s, b, style="bob", thick=.95)
        headband(s, b, "gold", .5, 1.2 if rank == 2 else 2.4, 1.05, knot=False)
        if rank == 3:
            r = b.b["head"]
            for i in range(9):
                a = 2 * math.pi * i / 9
                s.blob(b.head + b.HEAD @ V(math.cos(a) * r * .74, math.sin(a) * r * .74, r * 1.02), (.8, .8, 1.3), "blue", b.HEAD, (6, 8))
            s.cap(b.head, b.HEAD, (r * .9, r * .9, r * 1.02), lambda a: 44, .9, "gold")
    limbs(s, b, shoes="bare", cuffs="blue" if rank < 3 else "gold")
    trunk(s, b, CHEST, "skin")
    muscles(s, b)
    kilt(s, b, top=.3)
    collar(s, b, "blue", ("white", "gold", "gold")[rank - 1], 1.0)
    if rank == 3:
        ring(s, b, .30, 5.6, 6.1, .7, 1.4, "gold")
    strap(s, b, [(.95, 70, 2.9, 3.7), (.8, 40, 4.3, 5.3), (.5, 0, 5.4, 6.0), (.22, -50, 5.7, 6.2)], 1.7, "leather")
    bag(s, b, "leather", -1, 1.35)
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
            if t < .84:
                s.blob(h + V(6 + 130 * (t - .74), 0, 4.0), (1.6,) * 3, "shot", n=(7, 9))
    else:
        c = 0 if x.get("t") is None else math.sin(2 * math.pi * t)
        s.tube([h, h + V(-.4 * c, .3, -3.6), h + V(-1.6 * c, .4, -7.0), h + V(-.8 * c, -.5, -3.4), h], [.5] * 5, "rope", 5, 3)
        s.blob(h + V(-1.6 * c, .4, -7.0), (1.0, 1.0, .7), "leather", n=(6, 8))


ranks("s3-egyptian-special", MAN, {**EGYPT, **ARMS, **dict(hair=C(84, 48, 24, shine=.15))}, dict(walk=acts.going(12, None, dict(load="walk")), fight=acts.slinging(25)), _)


def _(s, b, x, rank):
    """The lance that spits fire: a bamboo tube bound to a pole."""
    face(s, b)
    limbs(s, b, shoes="shoes", leggings=("iron", 1.5, .15), sleeve=("team", 1.0, .8), cuffs="iron2" if rank < 3 else "gold")
    tunic(s, b, "team", low=-3.4)
    plate(s, b, "iron", .28)
    for k in (.36, .54, .72):
        ring(s, b, k, 5.6 - 1.1 * k, 6.1 - .7 * k, .75, .5, "iron2")
    collar(s, b, "iron", "iron2", 1.05)
    soldier(s, b, rank, brush=lambda s, b: plume(s, b, ("team",), 1, 1.1))
    belt(s, b, "leather2", .10, .8, 1.6, None if rank < 3 else "gold")
    h, d = b.arms["R"][2], points(b)
    fight = x.get("load") == "burn"
    e = h + d * (17 if fight else 13)
    s.rod(h - d * 10, e, .65, "shaft", n=7)
    s.rod(e - d * 1.0, e + d * 7.0, 1.55, "bamboo", n=12)
    for q in (0, 3.0, 6.0):
        s.rod(e + d * (q - .5), e + d * (q + .5), 1.85, "black" if rank < 3 else "gold", n=12)
    s.rod(e + d * 6.95, e + d * 7.1, 1.2, "black", n=10)
    s.tube([e - d * 1.6, e - d * 2.4 + V(0, 0, -1.6), e - d * 3.2 + V(0, 0, -3.0)], [(.8, .5), (1.2, .5), (.4, .3)], "team", 7, 3)
    if fight:
        flames(s, e + d * 7.0, d, x["flame"], .9 + .15 * rank)


ranks("s3-asian-special", MAN, {**ASIA, **ARMS}, dict(walk=acts.going(12, acts.PIKE, dict(load="lance")), fight=acts.burning(25)), _)


def _(s, b, x, rank):
    """The thrower of javelins: two more on the back, a small shield of hide."""
    amazon(s, b, hairs="bob", low=-3.2, ponytail=True, cuffs="iron", mat="team")
    trunk(s, b, [(.16, 4.2, 4.6), (.42, 3.6, 3.9), (.7, 4.0, 4.5), (.86, 3.2, 3.9)], "iron", out=.75, hem=False, close=False)
    bosom(s, b, "iron", 1.1)
    for k in (0, 180):  # the long cloths before and behind
        c, z = math.cos(math.radians(k)), -9.5
        s.tube([b.pelvis + b.H @ V(c * 5.2, 0, .5), b.pelvis + b.H @ V(c * 6.4, 0, -4.0), b.pelvis + V(0, 0, 0) + b.H @ V(c * 6.6, 0, z)], [(.5, 2.3), (.5, 2.5), (.45, 2.6)], "team", 10, 5, side=b.H @ V(0, 1, 0))
    if rank == 1:
        headband(s, b, "iron", .44, 1.2, .8, knot=False)
    else:
        helmet(s, b, ("iron", "gold")[rank - 2], 30, neck=False)
        crest(s, b, "hair", .8, base=("iron", "gold")[rank - 2])
    greaves(s, b, "iron")
    ring(s, b, .16, 4.4, 4.8, .8, 1.3, "leather")
    p = b.middle + b.C @ V(-4.6, 0, 0)
    d = b.C @ unit(V(-.12, .42, 1))
    for m in (-.9, .9):
        spear(s, p + b.C @ V(0, m, 0), d, 8.5, 11, ("blade", "blade", "gold")[rank - 1], size=.8, r=.5)
    k = x.get("load")
    if k == "javelin" or x.get("armed"):
        spear(s, b.arms["R"][2], points(b), 11, 9, ("blade", "blade", "gold")[rank - 1], size=.85, r=.55, tuft="team")
    shield(s, b, "round", .72, "team", ("iron2", "iron", "gold")[rank - 1], ("iron2", "iron", "gold")[rank - 1])


ranks("s3-amazon-special", WOMAN, lambda rank: {**AMAZON, **ARMS, **dict(hair=(C(200, 78, 22), C(34, 38, 84, shine=.2), C(244, 186, 40))[rank - 1])}, dict(walk=acts.going(12, acts.one_hand((.8, -5.8, -8.2), (.97, 0, .10), acts.SHIELD), dict(load="javelin")), fight=acts.hurling(25)), _)
