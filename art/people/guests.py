# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""People whom The Settlers II has and the tribes of The Settlers IV do not: the officer (the fourth of five ranks) and
the scout. The third, the carrier in his boat, is in `boats.py`."""
import acts
from fighters import *

CLOTH = dict(wolf=C(128, 122, 118, vary=.2, bump=.4), wolf2=C(74, 68, 70, vary=.15), bear=C(110, 66, 34, vary=.18, bump=.4), plate=C(150, 164, 178, shine=.6, rough=.3), jade=C(44, 160, 98, shine=.35, rough=.35), quetzal=C(30, 146, 74, vary=.12), quetzal2=C(20, 104, 96, vary=.12),
             olive=C(112, 108, 52), olive2=C(78, 76, 38), sand=C(212, 168, 102), felt=C(158, 104, 54), felt2=C(98, 60, 30), straw2=C(232, 188, 96, vary=.18, grain=(1.2, .3, 1.2)), stick=C(150, 96, 48), horn=C(232, 214, 176, shine=.2), roll=C(176, 60, 40), flask=C(120, 64, 30, shine=.1), reed=C(204, 170, 86), linen=C(238, 232, 218))


def cuirass(s, b, mat, trim=None, discs=None):
    """A breastplate that shows the muscles below it."""
    trunk(s, b, [q for q in CHEST if .08 <= q[0] < .96] + [(.96, 2.9, 3.5)], mat, out=.45, hem=False, close=False)
    K, B = b.b["chest"], b.b["belly"]
    gx, gy = b.girth(.72)
    p, R = b.at(.72)
    for m in (1, -1):
        s.blob(p + R @ V(K[0] * gx - .5, m * K[1] * gy * .42, 0), (1.7, 2.4, 1.8), mat, R @ turn(0, 0, 12 * m), (8, 12))
        s.blob(p + R @ V(-K[0] * gx + .6, m * K[1] * gy * .42, .6), (1.5, 2.1, 2.3), mat, R @ turn(0, 0, -12 * m), (8, 12))
    if trim:
        ring(s, b, .10, 5.5, 6.1, .75, 1.2, trim)
    for y, k in discs or ():
        p, R = b.at(k)
        s.lathe(p + R @ V(5.9 * b.girth(k)[0], y, 0), R @ turn(0, 90), [(1.05, -.4), (.95, .4), (.1, .6)], trim or "gold", 10)


def marching(n=13):
    return dict(walk=acts.going(n, acts.SWORD, dict(load="sword")), fight=acts.striking(13))


@figure("s4-roman-officer", "s4", SLIM4, {**ROME4, **ARMS, **STEEL, **CLOTH}, marching(), wide=True)
def _(s, b, x):
    """A centurion: the brush lies across the helmet, golden discs on the breastplate, golden greaves, a cloak."""
    face(s, b, brow="hair", nose=1.1)
    limbs(s, b, shoes="sandals", sleeve=("team", .40, .5), cuffs="brass")
    tunic(s, b, "team", low=-3.2)
    strips(s, b, "brace", -3.0, "brass")
    cuirass(s, b, "plate", "brass", ((-2.0, .50), (2.0, .50), (0, .34)))
    caps(s, b, "plate", 1.05, edge="brass")
    greaves(s, b, "brass")
    cloak(s, b, -2.4, "brass")
    casque(s, b, "plate", "brass")
    bristles(s, b, ("team",), 1.45, high=.5, base="brass", side=True)
    sword(s, b.arms["R"][2], points(b), 12.5, "blade", "brass", 0, 1.5)
    shield(s, b, "oval", 1.02, "team", "brass", "brass", "cream")


@figure("s4-viking-officer", "s4", STOUT4, {**VIKING, **ARMS, **STEEL, **CLOTH, **dict(hair=C(222, 128, 34), boots=C(112, 62, 26), shoes=C(112, 62, 26))}, marching(), wide=True)
def _(s, b, x):
    """Scales of iron down to the knees, a wolf's pelt on the shoulders, a helmet with golden bands and dark horns."""
    face(s, b, brow="hair", nose=1.15)
    hair(s, b, style="bob", thick=.5, ridge=.2)
    limbs(s, b, shoes="shoes", cuffs="brass", sleeve=("team", .5, .5))
    tunic(s, b, "team", low=-3.6)
    trunk(s, b, [(-2.2, 5.9, 6.5), (-1, 5.7, 6.3)] + [q for q in CHEST if q[0] < .95] + [(.95, 2.8, 3.4)], "steel2", out=.6, hem=False, close=False)
    for i in range(6):
        k = -.14 + .165 * i
        q = max(k, 0)
        rx, ry = np.interp(q, [c[0] for c in CHEST], [c[1] for c in CHEST]), np.interp(q, [c[0] for c in CHEST], [c[2] for c in CHEST])
        p, R = b.at(q)
        p = p + V(0, 0, -1.6 if k < 0 else 0)
        gx, gy = b.girth(q)
        for j in range(12):
            a = 2 * math.pi * (j + .5 * (i % 2)) / 12
            n = unit(V(math.cos(a) / rx, math.sin(a) / ry, 0))
            s.box(p + R @ V(math.cos(a) * (rx * gx + .8), math.sin(a) * (ry * gy + .8), 0), (.5, 2.2, 1.6), "plate", R @ np.stack([n, np.cross(V(0, 0, 1), n), V(0, 0, 1)], 1), False)
    belt(s, b, "brace", .10, 1.2, 1.7, "brass")
    cloak(s, b, -3.4)
    # the pelt: tufts around the shoulders, its paws on the breast
    p, R = b.at(.92)
    for i in range(17):
        a = 2 * math.pi * i / 17
        s.blob(p + R @ V(math.cos(a) * 4.7 - .3, math.sin(a) * 6.0, -.9 + .5 * (i % 2)), (1.6, 1.7, 1.9), "wolf" if i % 3 else "wolf2", R, (6, 8), rough=.25, seed=i)
    for m in (1, -1):
        s.tube([p + R @ V(4.4, m * 2.6, -1.4), p + R @ V(5.6, m * 2.0, -4.4)], (1.1, .7), "wolf", 8, 2)
    casque(s, b, "plate", "brass", 1.14, cheeks=False, side=6)
    r = b.b["head"]
    for q in (0, 90):
        R = b.HEAD @ turn(q)
        s.tube([b.head + R @ V(math.cos(a) * (r + .8), 0, math.sin(a) * (r * 1.14 + .75)) for a in np.radians((22, 45, 68, 90, 112, 135, 158))], [(.55, .8)] * 7, "brass", 6, 1, straight=True)
    s.tube([b.head + b.HEAD @ V(r + .9, 0, r * .45), b.head + b.HEAD @ V(r + 1.1, 0, -r * .05)], (.6, .4), "brass", 6, 1)
    for m in (1, -1):
        h = [b.head + b.HEAD @ V(*q) for q in ((0, m * r * .9, r * .5), (0, m * r * 1.55, r * .62), (.3, m * r * 1.95, r * 1.25), (.9, m * r * 1.75, r * 2.05))]
        s.tube(h, (1.35, 1.25, 1.0, .25), "horn", 9, 4)
        s.tube([h[0], b.head + b.HEAD @ V(0, m * r * 1.2, r * .55)], (1.7, 1.6), "brass", 9, 1, straight=True)
    beard(s, b, "hair", 1.3)
    sword(s, b.arms["R"][2], points(b), 15.5, "blade", "brass", 0, 1.35)
    shield(s, b, "round", 1.18, "team", "steel", "brass", "cream")


def _(s, b, x):
    """A jaguar's head under a fan of long green feathers, jade on the breast, the hide behind, a sword of wood and black glass."""
    face(s, b, nose=1.1, eyes="slit")
    limbs(s, b, shoes="bare", sleeve=("team", .42, .6), cuffs="brass")
    tunic(s, b, "team", low=-.5)
    trunk(s, b, [(-3.4, 5.9, 6.6), (-1.7, 5.6, 6.2), (0, 5.2, 5.8), (.22, 5.5, 6.0)], "hide", out=.55, folds=(.04, 9), close=False)
    for i in range(18):
        a = 2 * math.pi * (i + .3) / 18
        s.blob(b.pelvis + b.H @ V(math.cos(a) * 5.8 * b.girth(0)[0] + .1, math.sin(a) * 6.5 * b.girth(0)[1], -1.2 - 1.2 * (i % 2)), (.8, .8, .8), "spot", n=(5, 7))
    fringe(s, b, "fur", -4.0, 1.8)
    trunk(s, b, [(-2.0, 5.6, 6.2, -.8), (.05, 5.4, 6.0, -.4), (.3, 5.7, 6.3, -.3), (.6, 5.2, 6.1), (.85, 4.0, 5.0), (.97, 2.8, 3.4)], "hide", out=.7, gap=(-108, 108), hem=False)
    spots(s, b, "spot", (.02, .85), 9, 44, 112, .95)
    cuirass(s, b, "team")
    collar(s, b, "brass", "jade", 1.2)
    beads(s, b, .55, 5.6, 6.1, ("jade", "brass"), 14, .8)
    ring(s, b, .20, 5.6, 6.1, .8, 1.3, "brass")
    greaves(s, b, "brass")
    jaguar(s, b)
    # the fan: a half circle of feathers from ear to ear, leaning back, in two rows
    r = b.b["head"]
    for row, (n, size, mats) in enumerate(((9, 2.35, ("quetzal", "quetzal2")), (7, 1.65, ("team",)))):
        for i in range(n):
            a = math.radians(-78 + 156 * i / (n - 1))
            y, z = math.sin(a), math.cos(a)
            k = size * (1 - .16 * abs(y))
            back = -.32 - .14 * (1 - row)
            tail(s, b, mats[i % len(mats)], [(back, y * .75, .55 + z * .5), (back - .12, y * (.75 + .5 * k), .55 + z * (.45 + .55 * k)), (back - .5, y * (.8 + .85 * k), .5 + z * (.35 + .85 * k))], (.55, 1.25, .5), .4)
    s.lathe(b.head + b.HEAD @ V(-.42 * r, 0, .95 * r), b.HEAD @ turn(0, -20), [(r * .55, -.8), (r * .62, .2), (r * .5, 1.2), (.1, 1.3)], "brass", 16)
    h, d = b.arms["R"][2], points(b)
    R = axes(d)
    s.rod(h - d * 2.4, h + d * 3.0, .7, "leather2", n=7)
    s.tube([h + d * 2.6, h + d * 5.0, h + d * 11.5, h + d * 13.4], [(1.0, .55), (1.45, .6), (1.6, .6), (1.1, .5)], "shaft", 8, 2, side=R[:, 2])
    for e in (1, -1):
        for i in range(5):
            s.box(h + d * (4.6 + 1.9 * i) + R[:, 2] * e * 1.75, (1.6, .5, 1.1), "black", R, True)
    shield(s, b, "round", .98, "brass", "team", "jade", "jade")
    for i in range(7):  # feathers hang from the shield
        n = outward(b)
        S = axes(n) @ turn(0, 90)
        e = unit(UP - n * n[2])
        w = np.cross(e, n)
        a = math.radians(-42 + 14 * i)
        c = b.arms["L"][2] + n * 1.1
        o = -e * math.cos(a) + w * math.sin(a)
        s.tube([c + o * 5.0, c + o * 7.4 + V(0, 0, -.4), c + o * 9.4 + V(0, 0, -1.2)], [(.8, .35), (1.05, .35), (.4, .25)], ("quetzal", "team")[i % 2], 7, 2)


figure("s4-mayan-officer", "s4", SLIM4, {**MAYA, **ARMS, **STEEL, **CLOTH, "team": dict(color="team", vary=.05, bright=.92)}, marching(), wide=True)(_)


@figure("s4-trojan-officer", "s4", SLIM4, {**TROY, **ARMS, **STEEL, **CLOTH}, marching(), wide=True)
def _(s, b, x):
    """Bronze from head to foot, a high brush that falls down the back, a round shield with a light star."""
    face(s, b, brow="hair")
    limbs(s, b, shoes="sandals", sleeve=("team", .40, .5), cuffs="brass")
    tunic(s, b, "team", low=-3.2)
    strips(s, b, "linen", -3.0, "brass")
    cuirass(s, b, "brass", "brass2")
    caps(s, b, "brass", 1.0, edge="linen")
    greaves(s, b, "brass")
    cloak(s, b, -2.8, "steel")
    corinthian(s, b, "brass", "cream", None, 1.25)
    bristles(s, b, ("team", "team", "linen"), 1.35, 38, 178, high=1.0, base="brass2")
    tail(s, b, "team", [(-1.45, 0, .35), (-1.75, 0, -.2), (-1.8, 0, -.9), (-1.75, 0, -1.5)], (1.3, 1.6, 1.3, .4), .55)
    sword(s, b.arms["R"][2], points(b), 12, "blade", "brass", 0, 1.45)
    shield(s, b, "round", 1.22, "blue", "brass", "brass", "linen")


# --- scouts: light on their feet, with what one needs on the way

def staffed(b, t):
    """The right hand sets a long staff on the ground at every other step."""
    c = 0 if t is None else math.cos(2 * math.pi * t)
    k = b["upper"] / 5.6
    return dict(handR=((5.6 + 2.2 * c) * k, -7.8, (-2.2 + .5 * c) * k), elbowR=(-.6, -1, -.4), dir=(.06 - .26 * c, -.16, 1), handL=arm(b, 1, 4, 22, b.get("out", 9)) if t is None else swinging(b, 1, t))


def spying(b, t):
    """The left hand shades the eyes, the right one has the spear on the shoulder."""
    return dict(handR=(3.0, -5.6, -3.4), elbowR=(-.5, -1, -.4), dir=(-.62, -.02, .78), handL=arm(b, 1, 4, 22, b.get("out", 9)) if t is None else swinging(b, 1, t))


def roaming(hands=staffed, n=13):
    return dict(walk=acts.going(n, hands, dict(load="staff"), stride=8.6))


def staff(s, b, up=14.0, down=19.0, mat="stick", r=.75, knob=None, top=None):
    h, d = b.arms["R"][2], points(b)
    down = min(down, (h[2] - .2) / max(d[2], .2)) if d[2] > .5 else down
    s.tube([h - d * down, h - d * down * .4 + V(.2, .15, 0), h + d * up * .5 - V(.15, .2, 0), h + d * up], (r * .8, r, r * 1.05, r), mat, 8, 3)
    if knob:
        s.blob(h + d * (up + .4), (r * 1.9,) * 3, knob, n=(7, 9))
    return h + d * up


def slung(s, b, mat, side=-1):
    """A band over one shoulder to the hip on the other side."""
    m = side
    strap(s, b, [(.10, 78 * m, 5.6, 6.1), (.38, 30 * m, 5.7, 6.2), (.70, -22 * m, 5.0, 5.9), (.95, -78 * m, 3.4, 4.2), (.72, -150 * m, 5.0, 5.8), (.38, 158 * m, 5.6, 6.2), (.10, 104 * m, 5.6, 6.1)], 1.1, mat, .55)


@figure("s4-roman-scout", "s4", SLIGHT4, {**ROME4, **CLOTH}, roaming())
def _(s, b, x):
    """A brown cape with its hood up, a long staff, a bag and a gourd."""
    face(s, b, brow="hair", nose=1.1)
    hair(s, b, style="crop", thick=.6, ridge=.3)
    limbs(s, b, shoes="boots", sleeve=("team", 1.5, .6), leggings=("sand", 1.2, .3))
    tunic(s, b, "team", low=-3.6)
    hem(s, b, -3.7, 5.7, 6.4, "hem", .6)
    belt(s, b, "strap", .06, .6, 1.3)
    poncho(s, b, "olive", "olive2", .34, .75)
    hood(s, b, "olive", .28)
    bag(s, b, "flask", 1, 1.05, "strap")
    s.blob(b.pelvis + b.H @ V(-2.4, -5.6, -.8), (1.5, 1.3, 1.7), "straw2", n=(8, 10))
    s.blob(b.pelvis + b.H @ V(-2.4, -5.6, 1.2), (.7, .7, .9), "straw2", n=(6, 8))
    staff(s, b, 14, 22, "stick", .8)


@figure("s4-viking-scout", "s4", {**MAN4, "girth": ((0, 1.0, .96), (.3, 1.04, .98), (.6, .94, .92), (.8, .86, .90), (1, .88, .90))}, {**VIKING, **CLOTH, **ARMS, **dict(hair=C(236, 176, 72))}, roaming())
def _(s, b, x):
    """A cap of fur, a jerkin of bearskin, a horn to call home, bedding on the back, a spear to lean on."""
    from workers import pack
    face(s, b, brow="hair", nose=1.15)
    hair(s, b, style="bob", thick=.5, ridge=.25)
    limbs(s, b, shoes="boots", sleeve=("team", 1.4, .7), leggings=("trousers", 1.35, .5), gloves="glove")
    tunic(s, b, "team", low=-3.4)
    vest(s, b, "bear", low=.0, gap=16, out=.65)
    fringe(s, b, "bear", -1.6, 1.8, 5.6, 6.2)
    belt(s, b, "strap", .10, 1.1, 1.4)
    slung(s, b, "strap", 1)
    p = b.pelvis + b.H @ V(1.6, 6.0, .6)
    s.tube([p + V(2.6, .4, 2.0), p + V(1.6, .8, -.2), p + V(-.8, .8, -1.2), p + V(-3.0, .4, -.4)], (1.4, 1.2, .8, .4), "horn", 9, 3)
    pack(s, b, "felt", "felt2", .82, "roll")
    r = b.b["head"]
    s.cap(b.head, b.HEAD, (r * .98, r * .97, r * 1.12), lambda a: 34 - 10 * smooth(60, 120, abs(a)), 1.0, "felt")
    for i in range(16):
        a = 2 * math.pi * i / 16
        s.blob(b.head + b.HEAD @ turn(0, -6) @ V(math.cos(a) * (r + .5), math.sin(a) * (r + .4), r * .52), (1.35, 1.35, 1.35), "bear", b.HEAD, (6, 8), rough=.25, seed=i)
    beard(s, b, "hair", .75)
    h, d = b.arms["R"][2], points(b)
    down = min(22, (h[2] - .2) / max(d[2], .2))
    spear(s, h, d, 13, down, "blade", "stick", 1.05, .75, "team")


@figure("s4-mayan-scout", "s4", SLIGHT4, {**MAYA, **CLOTH, **ARMS, **STEEL}, roaming(spying))
def _(s, b, x):
    """A runner with a painted face: a short cape of green feathers, one long feather in the hair, a light spear on the shoulder."""
    face(s, b, nose=1.1, eyes="slit")
    r = b.b["head"]
    for m in (1, -1):  # paint on the cheeks
        s.blob(b.head + b.HEAD @ V(r * .74, m * r * .56, -r * .16), (.5, .9, .5), "roll", b.HEAD @ turn(0, 0, 16 * m), (6, 8))
    hair(s, b, style="cap", ridge=.75, waves=13)
    headband(s, b, "team", .40, 1.5, .9)
    tail(s, b, "quetzal", [(-.5, .55, .7), (-.7, .75, 1.6), (-1.1, .9, 2.35), (-1.7, 1.0, 2.6)], (.5, 1.1, 1.2, .3), .45)
    tail(s, b, "fur", [(-.6, .40, .7), (-.95, .5, 1.4), (-1.5, .6, 1.85)], (.5, 1.0, .3), .45)
    limbs(s, b, shoes="sandals", cuffs="gold")
    trunk(s, b, CHEST, "skin")
    muscles(s, b)
    kilt(s, b, "team", top=.18)
    slung(s, b, "leather", -1)
    bag(s, b, "leather", -1, .95, "gold")
    # the cape: three rows of feathers
    for row, (k, rx, ry) in enumerate(((.52, 5.9, 6.7), (.72, 5.4, 6.4), (.90, 4.3, 5.4))):
        p, R = b.at(k)
        n = 13 - 2 * row
        for i in range(n):
            a = math.radians(64 + 232 * i / (n - 1))
            c = V(math.cos(a) * rx, math.sin(a) * ry, 0)
            s.tube([p + R @ (c * .86 + V(0, 0, 1.4)), p + R @ (c + V(0, 0, -.6)), p + R @ (c * 1.10 + V(0, 0, -2.6))], [(.9, .4), (1.35, .45), (.6, .35)], ("quetzal", "quetzal2", "team")[(i + row) % 3 if row else i % 2], 7, 2, side=R @ V(-math.sin(a), math.cos(a), 0))
    collar(s, b, "gold", "quetzal2", .85)
    h, d = b.arms["R"][2], points(b)
    spear(s, h, d, 15, 9, "black", "shaft", .95, .6, "team")


@figure("s4-trojan-scout", "s4", MAN4, {**TROY, **CLOTH, **dict(hair=C(214, 144, 56, shine=.15), linen=C(240, 228, 200, glow=.14))}, roaming())
def _(s, b, x):
    """A traveller's flat hat, a short light tunic, the cloak pinned on one shoulder, high laced sandals, a staff with a hook."""
    face(s, b, brow="hair")
    hair(s, b, style="cap", thick=1.1, ridge=.55)
    limbs(s, b, shoes="sandals", cuffs="leather")
    for k in "LR":  # laces up to the knee
        hip, knee, ank, F = b.legs[k]
        for i in range(3):
            q = knee + (ank - knee) * (.22 + .26 * i)
            s.rod(q, q + unit(ank - knee) * .8, b.b["leg"][2] + .35, "leather", n=10)
    tunic(s, b, "linen", low=-3.4)
    hem(s, b, -3.5, 5.7, 6.4, "blue", .8)
    belt(s, b, "leather", .08, .6, 1.4, "gold")
    trunk(s, b, [(-1.6, 6.0, 6.9, -.8), (.1, 5.8, 6.7, -.4), (.45, 5.6, 6.6, -.2), (.75, 5.0, 6.2), (.92, 3.9, 4.8), (1.0, 2.7, 3.2)], "team", out=.75, gap=(-88, 40), folds=(.07, 9), hem=False)
    s.blob(b.neck + b.C @ V(1.9, -3.4, -1.0), (1.0, 1.0, .9), "gold", b.C, (7, 9))
    slung(s, b, "leather", 1)
    bag(s, b, "leather", 1, 1.0, "leather")
    brim(s, b, "straw2", 4.0, 3.6, .55, "blue", -8, .5, .46)
    e = staff(s, b, 13.5, 22, "stick", .75)
    d = points(b)
    side = unit(np.cross(d, b.C @ V(0, 1, 0)))
    s.tube([e, e + d * 2.2 + side * .6, e + d * 3.0 + side * 2.4, e + d * 1.6 + side * 3.8], (.75, .75, .7, .5), "stick", 8, 4)
