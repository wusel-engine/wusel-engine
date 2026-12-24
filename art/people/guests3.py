# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""People whom The Settlers II has and the peoples of The Settlers III do not: the officer (the fourth of five ranks) and
the scout. The third, the carrier in his boat, is in `boats3.py`; `guests.py` has the same for the tribes of The Settlers IV."""
from guests import *

CLOTH3 = {**CLOTH, **dict(linen=C(248, 240, 220, vary=.06), blue=C(44, 60, 204), plate=C(176, 192, 206, shine=.5, rough=.32), straw2=C(244, 194, 84, vary=.2, grain=(1.2, .3, 1.2)), wing=C(246, 246, 240, vary=.06),
                         olive=C(166, 122, 62, vary=.2, bump=.3), olive2=C(84, 56, 26), hide=C(236, 166, 66, vary=.1), spot=C(70, 36, 20), leaf=C(60, 150, 40, vary=.15), leaf2=C(36, 104, 34, vary=.15))}


def commanding():
    return dict(walk=acts.going(12, acts.SWORD, dict(load="sword")), fight=acts.striking(13))


# --- officers: more than the best soldiers have on them, less gold than their leaders

@figure("s3-roman-officer", "s3", SLIM, {**ROME, **ARMS, **STEEL3, **CLOTH3}, commanding(), wide=True)
def _(s, b, x):
    """A centurion: the brush lies across the helmet, golden discs on the breastplate, a white cloak."""
    face(s, b)
    limbs(s, b, shoes="sandals", sleeve=("team", .40, .5), cuffs="brass")
    tunic(s, b, "team", low=-4.8)
    strips(s, b, "brown", -4.4, "brass")
    cuirass(s, b, "plate", "brass", ((-2.2, .50), (2.2, .50), (0, .32)))
    caps(s, b, "plate", 1.0, edge="brass")
    greaves(s, b, "brass")
    casque(s, b, "plate", "brass", long=True)
    bristles(s, b, ("team",), 1.6, high=.5, base="brass", side=True)
    sword(s, b.arms["R"][2], points(b), 14, "blade", "brass", 0, 1.7)
    shield(s, b, "round", 1.35, "team", "brass", "brass")


@figure("s3-egyptian-officer", "s3", SLIM, {**EGYPT, **ARMS, **STEEL3, **CLOTH3}, commanding(), wide=True)
def _(s, b, x):
    """The high blue crown of war with a golden band, a broad collar, wings of gold across the breast, a sickle sword."""
    face(s, b)
    r = b.b["head"]
    # the crown: rises from the brow, widest above the ears, rounded behind
    R = b.HEAD @ turn(0, -16)
    for m in (1, -1):
        s.blob(b.head + R @ V(-.5, m * r * .42, r * .98), (r * .86, r * .74, r * 1.02), "blue", R @ turn(0, 0, -10 * m), (10, 14))
        for i in range(5):                       # golden knobs on its sides
            a = math.radians(20 + 32 * i)
            s.blob(b.head + R @ V(-.5 + math.cos(a) * r * .55, m * (r * 1.12), r * (.72 + .55 * math.sin(a))), (.6, .4, .6), "brass", R, (5, 7))
    s.cap(b.head, b.HEAD, (r * .98, r * .99, r), lambda a: 34 - 40 * smooth(70, 130, abs(a)), .75, "blue", top=70)
    s.tube([b.head + b.HEAD @ turn(0, -6) @ V(math.cos(a) * (r + .8), math.sin(a) * (r + .7), r * .42) for a in np.radians((-110, -80, -40, 0, 40, 80, 110))], [(.55, .9)] * 7, "brass", 7, 2, side=b.HEAD @ V(0, 0, 1))
    s.tube([b.head + b.HEAD @ V(*q) for q in ((r + .9, 0, r * .45), (r + 1.9, 0, r * .85), (r + 1.4, 0, r * 1.2))], (.55, .7, .5), "brass", 7, 3)
    limbs(s, b, shoes="sandals", cuffs="brass", sole="leather")
    trunk(s, b, CHEST, "skin")
    muscles(s, b)
    kilt(s, b, "team", low=-4.6, top=.2)
    apron(s, b, "linen", top=.16, low=-4.8, wide=18, bib=18)
    ring(s, b, .15, 5.5, 6.0, .7, 1.3, "brass")
    for m in (1, -1):                            # two wings that meet on the breast
        strap(s, b, [(.40, 4 * m, 5.6, 6.2), (.50, 40 * m, 5.5, 6.1), (.66, 84 * m, 4.9, 5.7), (.66, 140 * m, 4.9, 5.7), (.60, 178 * m, 5.0, 5.7)], 1.9, "brass" if m > 0 else "gold", .5)
    collar(s, b, "blue", "brass", 1.15)
    sword(s, b.arms["R"][2], points(b), 13, "blade", "brass", 3.4, 1.7)
    shield(s, b, "oval", 1.15, "hide", "brown", "brass", "team")


@figure("s3-asian-officer", "s3", SLIM, {**ASIA, **ARMS, **STEEL3, **ASIAN, **CLOTH3}, commanding(), wide=True)
def _(s, b, x):
    """Dark plates laced with the player's colour, golden horns on the helmet, a small banner on the back, a curved sword."""
    face(s, b)
    limbs(s, b, shoes="shoes", leggings=("trousers", 1.6, .2), sleeve=("dark", .9, .6), cuffs="steel2")
    tunic(s, b, "team", low=-4.8)
    trunk(s, b, [(-3.6, 5.9, 6.5), (-1.8, 5.6, 6.2), (0, 5.2, 5.8)] + CHEST[1:5], "casque", out=.55, hem=False, close=False)
    for k, rx, ry in ((-2.9, 5.95, 6.6), (-1.2, 5.6, 6.2), (.16, 5.5, 6.1), (.42, 5.4, 6.1), (.66, 4.8, 5.6)):
        if k < 0:
            trunk(s, b, [(k - .5, rx, ry), (k + .5, rx, ry)], "team", out=.8, hem=False, close=False)
        else:
            ring(s, b, k, rx, ry, .5, 1.1, "team")
    for m in (1, -1):                            # broad plates over the arms
        a, e, _ = b.arms["L" if m > 0 else "R"]
        o = b.C @ V(0, m, 0)
        for i in range(3):
            s.box(a + (e - a) * (.10 + .30 * i) + o * 1.7, (4.4, .8, 1.9), "casque" if i % 2 else "team", b.C @ turn(0, 0, 14 * m), True)
    casque(s, b, "casque", "brass", 1.14, long=True, brow=42)
    r = b.b["head"]
    for m in (1, -1):
        s.tube([b.head + b.HEAD @ V(*q) for q in ((r + .9, m * .5, r * .72), (r + .6, m * 2.6, r * 1.25), (r - .2, m * 4.6, r * 1.75), (r - .6, m * 5.6, r * 2.5))], [(1.0, .5), (1.4, .5), (1.2, .45), (.3, .2)], "gold", 8, 4, side=b.HEAD @ V(0, 0, 1))
    s.blob(b.head + b.HEAD @ V(r + 1.0, 0, r * .8), (.7, 1.1, 1.1), "gold", b.HEAD, (7, 9))
    # the banner on the back
    p = b.middle + b.C @ V(-4.6, 1.2, 0)
    up = unit(b.C @ V(-.18, .10, 1))
    top = p + up * 21
    s.rod(p - up * 3, top, .55, "shaft", n=7)
    w = unit(b.C @ V(-1, .25, 0))
    f = np.cross(w, up)
    t = x.get("t") or 0
    rows = np.array([[top - up * z + w * k + f * .5 * math.sin(k * .9 + z * .4 + 6.28 * t) for k in (0, 2, 4, 6)] for z in (.4, 3.4, 6.4, 9.4, 11.6)])
    for q in (rows, rows[::-1]):
        s.grid(q[:3], "team", closed=False)
        s.grid(q[2:], "team", closed=False)
    s.rod(top - up * .3, top - up * .3 + w * 6.4, .45, "gold", n=6)
    s.blob(top - up * 5.6 + w * 3 + f * .2, (1.5, 1.5, 1.5), "gold", n=(7, 9))
    sword(s, b.arms["R"][2], points(b), 17, "blade", "grip", 2.2, 1.6)


@figure("s3-amazon-officer", "s3", TALL, {**AMAZON, **ARMS, **STEEL3, **LEATHER, **CLOTH3, **dict(hair=C(206, 84, 24))}, commanding(), wide=True)
def _(s, b, x):
    """A helmet with white wings over a long red plait, a breastplate and plates on the shoulders, a leopard's skin at the hip."""
    warrior(s, b)
    r = b.b["head"]
    hair(s, b, "hair", style="cap", thick=.7, ridge=.1)
    tail(s, b, "hair", [(-.75, 0, .1), (-1.25, .1, -.5), (-1.35, .15, -1.5), (-1.25, .2, -2.6), (-1.15, .2, -3.4)], (1.5, 1.7, 1.5, 1.2, .4))
    s.cap(b.head, b.HEAD, (r * 1.02, r * 1.02, r * 1.06), lambda a: 30 - 10 * smooth(60, 120, abs(a)), .85, "bright")
    band(s, b, "brass", "team")
    s.blob(b.head + b.HEAD @ V(-.2, 0, r * 1.12 + .9), (.8, .8, 1.5), "brass", b.HEAD, (7, 9))
    for m in (1, -1):                            # a wing over each ear
        o = b.head + b.HEAD @ V(.2, m * (r + .7), r * .35)
        s.blob(o, (1.2, .7, 1.2), "brass", b.HEAD, (7, 9))
        for i, (bk, up, long) in enumerate(((-.35, 1, 6.4), (-.75, .85, 5.4), (-1.1, .6, 4.4))):
            d = b.HEAD @ unit(V(bk, m * .28, up))
            s.tube([o + d * .4, o + d * long * .55 + b.HEAD @ V(0, m * .5, 0), o + d * long], [(1.0, .4), (1.35, .4), (.35, .25)], "wing", 8, 3, side=b.HEAD @ V(1, 0, .3))
    cuirass(s, b, "plate", "brass", ((0, .34),))
    caps(s, b, "bright", 1.1, edge="brass")
    trunk(s, b, [(-4.4, 5.6, 6.2), (-2.4, 5.4, 6.0), (0, 4.8, 5.4), (.08, 4.4, 4.9)], "hide", out=.6, gap=(-150, 20), folds=(.06, 8), hem=False)
    for i in range(9):
        a = math.radians(40 + 17 * i)
        s.blob(b.pelvis + b.H @ V(math.cos(a) * 6.0, math.sin(a) * 6.6, -.8 - 2.6 * (i % 2) - .4 * (i % 3)), (.75, .75, .75), "spot", n=(5, 7))
    sword(s, b.arms["R"][2], points(b), 14.5, "blade", "grip", 0, 1.7)
    shield(s, b, "round", 1.3, "team", "bright", "brass", "gold")


# --- scouts: light on their feet, with what one needs on the way

@figure("s3-roman-scout", "s3", MAN, {**ROME, **ARMS, **CLOTH3}, roaming(n=12))
def _(s, b, x):
    """A brown cape with its hood up, a long staff, a bag and a gourd."""
    roman(s, b)
    hem(s, b, -3.4, 5.7, 6.4, "hem", .6)
    belt(s, b, "strap", .06, .6, 1.3)
    poncho(s, b, "olive", "team", .34, .8)
    hood(s, b, "olive", .28)
    bag(s, b, "leather", 1, 1.1, "strap")
    s.blob(b.pelvis + b.H @ V(-2.4, -5.8, -.8), (1.6, 1.4, 1.8), "straw2", n=(8, 10))
    s.blob(b.pelvis + b.H @ V(-2.4, -5.8, 1.3), (.8, .8, 1.0), "straw2", n=(6, 8))
    staff(s, b, 14, 22, "stick", .85)


@figure("s3-egyptian-scout", "s3", MAN, {**EGYPT, **ARMS, **CLOTH3}, roaming(n=12))
def _(s, b, x):
    """A runner of the desert: a white cloak over the head and one shoulder, a skin of water, a staff with a forked foot."""
    egyptian(s, b, stripe=None, band="blue", collars=None, belt=("gold", "blue"), shoes="sandals")
    trunk(s, b, [(-2.2, 6.0, 6.9, -.9), (.1, 5.8, 6.7, -.5), (.45, 5.6, 6.6, -.3), (.75, 5.0, 6.2), (.92, 3.9, 4.8), (1.0, 2.7, 3.2)], "linen", out=.75, gap=(-96, 34), folds=(.07, 9), hem=False)
    s.blob(b.neck + b.C @ V(2.0, -3.3, -1.0), (1.1, 1.1, 1.0), "gold", b.C, (7, 9))
    slung(s, b, "leather", 1)
    p = b.pelvis + b.H @ V(-1.0, 6.2, .2)        # the water skin
    s.blob(p, (2.9, 1.8, 2.3), "roll", b.H @ turn(0, 20), (9, 12))
    s.tube([p + b.H @ V(1.8, 0, 1.4), p + b.H @ V(3.4, 0, 2.6)], (.9, .6), "olive2", 7, 2)
    e = staff(s, b, 13.5, 22, "stick", .8)
    d = points(b)
    s.tube([e, e + d * 1.4 + b.C @ V(1.5, 0, 0), e + d * 3.2 + b.C @ V(3.4, 0, 0)], (.8, .8, .5), "stick", 7, 3)
    s.tube([e, e + d * 1.6 - b.C @ V(1.3, 0, 0)], (.8, .5), "stick", 7, 2)


@figure("s3-asian-scout", "s3", MAN, {**ASIA, **ARMS, **CLOTH3}, roaming(n=12))
def _(s, b, x):
    """A wide hat of straw, a coat of the player's colour, a rolled mat on the back, a staff of bamboo."""
    asian(s, b, bare=False, knot=False, cuffs="leather", sleeve=("team", 1.3, .7))
    belt(s, b, "leather", .10, .8, 1.5, None)
    slung(s, b, "leather", -1)
    p = b.middle + b.C @ V(-5.0, 0, .2)          # the mat
    y = b.C @ V(0, 1, .22)
    s.rod(p - y * 6.2, p + y * 6.2, 2.0, "straw2", n=12)
    for k in (-3.6, 3.6):
        s.rod(p + y * (k - .6), p + y * (k + .6), 2.3, "roll", n=12)
    straw_hat(s, b, "straw2", "team")
    staff(s, b, 14, 22, "straw2", .8)
    h, d = b.arms["R"][2], points(b)
    for k in (-12, -5, 3, 10):
        s.rod(h + d * k, h + d * (k + .7), 1.1, "stick", n=8)


@figure("s3-amazon-scout", "s3", WOMAN, {**AMAZON, **ARMS, **STEEL3, **CLOTH3, **dict(hair=C(240, 194, 26))}, roaming(spying, 12))
def _(s, b, x):
    """A huntress on the way: yellow plait with green feathers, a cape of leaves, high boots, a light spear on the shoulder."""
    amazon(s, b, shoes="boots", cuffs="leather", hairs="cap", ponytail=False)
    tail(s, b, "hair", [(-.8, 0, .55), (-1.4, 0, .35), (-1.6, .1, -.6), (-1.5, .15, -1.9), (-1.45, .2, -2.8)], (1.2, 1.7, 1.5, 1.2, .4))
    headband(s, b, "leather", .46, 1.2, .8, knot=False)
    tail(s, b, "leaf", [(-.4, .6, .7), (-.6, .85, 1.6), (-1.1, 1.0, 2.3), (-1.7, 1.1, 2.5)], (.5, 1.2, 1.3, .3), .45)
    tail(s, b, "team", [(-.5, .45, .7), (-.9, .55, 1.4), (-1.5, .65, 1.8)], (.5, 1.1, .3), .45)
    belt(s, b, "leather", .10, .7, 1.4, "gold")
    slung(s, b, "leather", 1)
    bag(s, b, "leather", 1, 1.0, "gold")
    for row, (k, rx, ry) in enumerate(((.46, 4.9, 5.7), (.68, 4.7, 5.7), (.88, 3.9, 5.0))):   # three rows of leaves
        p, R = b.at(k)
        n = 12 - 2 * row
        for i in range(n):
            a = math.radians(66 + 228 * i / (n - 1))
            c = V(math.cos(a) * rx, math.sin(a) * ry, 0)
            s.tube([p + R @ (c * .86 + V(0, 0, 1.6)), p + R @ (c + V(0, 0, -.8)), p + R @ (c * 1.12 + V(0, 0, -3.4))], [(.9, .4), (1.5, .45), (.5, .35)], ("leaf", "leaf2")[(i + row) % 2], 7, 2, side=R @ V(-math.sin(a), math.cos(a), 0))
    h, d = b.arms["R"][2], points(b)
    spear(s, h, d, 16, 10, "blade", "shaft", 1.05, .65, "team")
