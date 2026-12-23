# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Vehicle makers, temple servants, gardeners, saboteurs, makers of ammunition and growers of what the drink is made of."""
import acts
from outfits import *

GEAR = dict(head=C(50, 50, 60, shine=.3, rough=.35), handle=C(232, 150, 52), blade=C(96, 100, 108, shine=.5, rough=.3), clay=C(196, 92, 40), bloom=C(248, 214, 60), bloom2=C(236, 90, 150), earth=C(96, 62, 36, vary=.3), stone=C(150, 146, 140, vary=.2), pack=C(150, 88, 36, vary=.15), pack2=C(112, 64, 28), green=C(62, 128, 44), green2=C(100, 156, 50),
            straw=C(238, 176, 56, vary=.2, grain=(1.2, .3, 1.2)), black=C(44, 40, 48), linen=C(238, 232, 218), leaf=C(56, 150, 48, vary=.2), leaf2=C(96, 180, 60, vary=.2), jug=C(196, 98, 48, shine=.12), jug2=C(236, 190, 110), wine=C(150, 24, 50), oil=C(230, 190, 60), milk=C(240, 236, 220),
            grape=C(112, 44, 130, shine=.2), grape2=C(80, 30, 104, shine=.2), date=C(150, 74, 26, shine=.15), date2=C(190, 104, 36, shine=.15), sulfur=C(236, 226, 70, vary=.2), powder=C(70, 66, 74), shot=C(140, 136, 132, vary=.15), flame=C(250, 150, 30, glow=.4))


def points(b, key="dir"):
    return unit(b.C @ V(*b.pose.get(key, (1, 0, 0))))


def hammer(s, b, size=1.0):
    h = b.arms["R"][2]
    end, R = tool(s, h, points(b), 13.5 * size, "handle", .75, .22)
    s.box(end, (3.8 * size, 3.8 * size, 7.0 * size), "head", R, True)


def spade(s, b, earth=False, size=1.0):
    h, d = b.arms["R"][2], points(b)
    end, R = tool(s, h, d, 15.5 * size, "handle", .75, .2)
    s.plate([(-.6, -2.3), (2.8, -2.7), (5.8, 0), (2.8, 2.7), (-.6, 2.3)], .9, "blade", end, R)
    if earth:
        heap(s, end + d * 2 + R @ V(0, 0, .9), R, ("earth",), .8, 6)


def pick(s, b, size=1.0):
    h, d = b.arms["R"][2], points(b)
    end, R = tool(s, h, d, 13.5 * size, "handle", .75, .22)
    s.tube([end + R @ V(-1.8, 0, -6.4) * size, end + R @ V(-.2, 0, -3.0) * size, end, end + R @ V(-.2, 0, 3.0) * size, end + R @ V(-1.8, 0, 6.4) * size], [.4, 1.0, 1.3, 1.0, .4], "head", 7, 3)


def pack(s, b, mat="pack", lid="pack2", size=1.0, roll=None):
    p = b.middle + b.C @ V(-b.b["chest"][0] - 2.6, 0, -2.6)
    s.blob(p, (3.4 * size, 4.8 * size, 5.0 * size), mat, b.C, (10, 14), rough=.05)
    s.blob(p + b.C @ V(-.5, 0, 2.6 * size), (3.5 * size, 4.9 * size, 2.4 * size), lid, b.C, (8, 14))
    for m in (1, -1):
        x, y = b.b["chest"]
        s.tube([b.middle + b.C @ V(*q) for q in ((-x - .4, m * 3.0, .4), (-.6, m * 3.4, 2.6), (x * .9, m * 3.2, .3), (x + .6, m * 3.5, -3.4), (x * .3, m * (y + .9), -6.0))], [(.5, .85)] * 5, "strap", 6, 3, side=b.C @ V(0, 1, 0))
    if roll:
        s.rod(p + b.C @ V(-.2, -5.4, 5.6), p + b.C @ V(-.2, 5.4, 5.6), 1.7, roll, n=12)


def stoneload(s, b, mat="stone"):
    p = (b.hand("L")[0] + b.hand("R")[0]) / 2
    s.blob(p + V(.4, 0, 1.6), (3.0, 3.6, 2.8), mat, turn(20), (7, 9), rough=.22, seed=2)


def boards(s, b, x):
    """On the shoulder, or on the way there."""
    loads(s, b, dict(load="plank_load", plank=True))


def work(n, good=("stone", "iron", "board")):
    d = dict(walk=acts.going(n, acts.shouldered(), dict(load="hammer")), work=acts.hammering(12))
    for g in good:
        d["walk_" + g] = acts.going(n, acts.in_front, dict(load=g)) if g != "board" else acts.going(n, lambda b, t: LOGHOLD, dict(load=g), swing=.65)
        d["take_" + g] = acts.take(7, g) if g != "board" else lift_log(9)
    return d


def craft(s, b, x, ammo=None):
    k = x.get("load")
    if k in ("hammer", "work"):
        hammer(s, b)
    elif k == "stone":
        stoneload(s, b)
    elif k == "iron":
        held(s, b, "iron")
    elif k in ("board", "log_lift", "plank_load"):
        loads(s, b, dict(x, load="plank_load" if k == "board" else k, plank=True))
    elif k in ("coal", "sulfur"):
        p = (b.hand("L")[0] + b.hand("R")[0]) / 2
        bowl(s, p + V(0, 0, .2), np.eye(3), "bowl", k, 1.35)
        heap(s, p + V(0, 0, 1.6), np.eye(3), (k,), 1.0, 9)
    elif k == "ammo":
        ammo(s, b)


IRONMEN = {**GOODS, **GEAR}


@figure("s3-roman-vehiclemaker", "s3", MAN, {**ROME, **IRONMEN}, work(12))
def _(s, b, x):
    """A heavy hammer over the shoulder, a narrow leather apron, bracers."""
    roman(s, b, cuffs="leather")
    apron(s, b, "leather", top=.3, low=-3.8, wide=24, bib=24)
    craft(s, b, x)


@figure("s3-egyptian-vehiclemaker", "s3", MAN, {**EGYPT, **IRONMEN, **dict(cloth=C(248, 244, 238, vary=.08, grain=(.35, .35, .35)))}, work(12))
def _(s, b, x):
    egyptian(s, b, cuffs="leather")
    apron(s, b, "leather", top=.3, low=-3.8, wide=24, bib=24)
    craft(s, b, x)


@figure("s3-asian-vehiclemaker", "s3", MAN, {**ASIA, **IRONMEN}, work(12))
def _(s, b, x):
    asian(s, b, cuffs="leather")
    belt(s, b, "leather", .14, .6, 1.5, None)
    craft(s, b, x)


@figure("s3-amazon-vehiclemaker", "s3", WOMAN, {**AMAZON, **IRONMEN, **dict(hair=C(244, 186, 40))}, work(12))
def _(s, b, x):
    amazon(s, b, cuffs="leather")
    belt(s, b, "strap", .16, .6, 1.4, None)
    craft(s, b, x)


# --- temple servants

def serving(n):
    v = lambda b, t: dict(acts.BOTH, tip=0)
    return dict(walk=acts.going(n), walk_drink=acts.going(n, v, dict(load="offer", pour=-1)), take_drink=acts.take(7, "offer"), work=acts.offering(14))


def vessel(s, b, x, kind="jug", drink="wine"):
    if x.get("load") != "offer":
        return
    p = (b.hand("L")[0] + b.hand("R")[0]) / 2
    f = unit((p - b.middle) * V(1, 1, 0) + V(.01, 0, 0))
    tip = b.pose.get("tip", 0)
    R = axes(f) @ turn(0, 98 * tip)
    if kind == "jug":
        prof, mouth = [(.1, -3.2), (1.5, -3.0), (2.9, -.6), (2.8, 1.0), (1.4, 3.0), (1.1, 4.0), (1.8, 4.8), (1.2, 4.8)], 4.8
        s.lathe(p, R, prof, "jug", 16)
        s.lathe(p, R, [(2.6, -.3), (3.05, -.2), (3.0, .8), (2.6, .9)], "jug2", 16)
    elif kind == "vase":
        prof, mouth = [(.1, -4.0), (1.9, -3.8), (1.0, -2.8), (2.6, -.2), (2.7, 1.2), (1.0, 3.2), (.9, 4.4), (1.7, 5.0), (1.0, 5.0)], 5.0
        s.lathe(p, R, prof, "jug", 16)
        s.lathe(p, R, [(2.2, 1.9), (2.75, 1.4), (2.75, .2), (2.3, .0)], "jug2", 16)
    else:
        mouth = 2.4
        bowl(s, p + R @ V(0, 0, .4), R, "jug", drink, 1.35)
    if 0 < x.get("pour", -1) < 1:
        m = p + R @ V(0, 0, mouth)
        drops(s, m, V(m[0] + 2.4, m[1], .6), drink, x["pour"], 1.0, 11, .3)


@figure("s3-roman-servant", "s3", MAN, {**ROME, **GEAR}, serving(12))
def _(s, b, x):
    """White sleeves, a white sash over the shoulder, a thin wreath in the hair."""
    roman(s, b, sleeve=("linen", .6, .5))
    robe_sash(s, b, "linen", 1.9)
    wreath(s, b, "leaf", 14, 15)
    vessel(s, b, x, "jug", "wine")


def robe_sash(s, b, mat, wide=3.6):
    strap(s, b, [(.98, 62, 2.8, 3.6), (.86, 40, 3.9, 4.9), (.6, 8, 5.2, 5.9), (.35, -28, 5.6, 6.1), (.14, -70, 5.5, 6.1), (.12, -120, 5.5, 6.1), (.35, -165, 5.6, 6.1), (.65, 160, 5.2, 5.8), (.88, 120, 3.8, 4.8), (.98, 92, 2.8, 3.6)], wide, mat, .8)


def wreath(s, b, mat="leaf", gap=22, n=14, bloom=None):
    r, R = b.b["head"], b.HEAD @ turn(0, -8)
    for i in range(n):
        a = math.radians(gap + (360 - 2 * gap) * i / (n - 1))
        p = b.head + R @ V(math.cos(a) * (r + .6), math.sin(a) * (r + .6), r * .45 + .3 * (i % 2))
        s.blob(p, (.7, 1.3, .65), bloom[i % len(bloom)] if bloom and i % 2 else mat, R @ turn(math.degrees(a)), (6, 8))


@figure("s3-egyptian-servant", "s3", MAN, {**EGYPT, **GEAR, **dict(cloth=C(248, 244, 238, vary=.08, grain=(.35, .35, .35)), jug=C(60, 84, 196, shine=.25), jug2=C(240, 186, 50))}, serving(12))
def _(s, b, x):
    """A broad collar of blue and gold, a kilt to the knee."""
    egyptian(s, b, cuffs="blue", collars=None, belt=None)
    kilt(s, b, "team", low=-5.4, top=.34, folds=(.06, 12))
    collar(s, b, "blue", "jug2", wide=1.0)
    vessel(s, b, x, "vase", "oil")


@figure("s3-asian-servant", "s3", MAN, {**ASIA, **GEAR, **dict(jug=C(214, 226, 226, shine=.3), jug2=C(60, 100, 190))}, serving(12))
def _(s, b, x):
    """A shirt to the knee with white sleeves, wooden beads, a bowl."""
    asian(s, b, bare=False, sleeve=("linen", .8, .6))
    tunic(s, b, "team", low=-5.4)
    beads(s, b, .93, 4.6, 5.2, ("strap",), 12, .75, .4)
    vessel(s, b, x, "bowl", "milk")


@figure("s3-amazon-servant", "s3", WOMAN, {**AMAZON, **GEAR, **dict(hair=C(244, 186, 40), bloom=C(246, 240, 230))}, serving(12))
def _(s, b, x):
    """Flowers in fair hair, white sleeves, the dress to the calf, bare feet."""
    amazon(s, b, low=-7.6, shoes="bare", sleeve=("linen", .6, .5))
    r = b.b["head"]
    for i, q in enumerate(((.3, .92, .62), (.05, 1.0, .42), (.55, .78, .75))):
        s.blob(b.head + b.HEAD @ (V(*q) * r * 1.12), (.95, .95, .95), ("bloom", "bloom2")[i % 2], b.HEAD, (6, 8))
    vessel(s, b, x, "vase", "milk")


# --- gardeners

POT = dict(handL=(6.0, 3.0, -3.6), elbowL=(-.5, 1, -.4))
SPADE = acts.shouldered(left=POT)


def gardening(n):
    return dict(walk=acts.going(n, SPADE, dict(load="spade")), work=acts.shovelling(13))


def tend(s, b, x):
    """A spade; on the way a flower in its pot, too."""
    spade(s, b, x.get("earth"))
    if x.get("load") == "spade":
        p = b.hand("L")[0] + V(0, 0, .6)
        s.lathe(p, np.eye(3), [(.1, -1.8), (1.5, -1.7), (2.2, 1.0), (2.6, 1.1), (2.5, 1.8), (.2, 1.6)], "clay", 14)
        for i in range(7):
            a = i * 2.4
            s.blob(p + V(math.cos(a) * 1.4, math.sin(a) * 1.4, 2.7 + .35 * (i % 3)), (1.5, 1.3, 1.1), ("leaf", "leaf2")[i % 2], turn(math.degrees(a), 25), (6, 8), rough=.2, seed=i)
        for i in range(3):
            a = i * 2.1 + .4
            s.blob(p + V(math.cos(a) * 1.0, math.sin(a) * 1.0, 4.4 + .5 * i), (1.05, 1.05, .8), ("bloom2", "bloom")[i % 2], n=(6, 8))


@figure("s3-roman-gardener", "s3", MAN, {**ROME, **GEAR}, gardening(12))
def _(s, b, x):
    """A spade over the shoulder, a flower in its pot, a narrow green apron."""
    roman(s, b)
    apron(s, b, "green", top=.3, low=-3.8, wide=26, bib=24)
    tend(s, b, x)


@figure("s3-egyptian-gardener", "s3", MAN, {**EGYPT, **GEAR, **dict(cloth=C(248, 244, 238, vary=.08, grain=(.35, .35, .35)))}, gardening(12))
def _(s, b, x):
    egyptian(s, b, belt=("green", "green2"))
    tend(s, b, x)


@figure("s3-asian-gardener", "s3", MAN, {**ASIA, **GEAR}, gardening(12))
def _(s, b, x):
    asian(s, b, bare=False)
    belt(s, b, "green", .12, .6, 1.6, None)
    tend(s, b, x)


@figure("s3-amazon-gardener", "s3", WOMAN, {**AMAZON, **GEAR, **dict(hair=C(244, 186, 40))}, gardening(12))
def _(s, b, x):
    amazon(s, b)
    belt(s, b, "green", .16, .6, 1.6, None)
    tend(s, b, x)


# --- saboteurs

PICK = acts.shouldered()


def sabotage(n):
    return dict(walk=acts.going(n, PICK, dict(load="pick"), lean=14, bob=.5), work=acts.digging_low(25))


def sneak(s, b, x):
    """A small keg with a fuse on the back, a pick."""
    p, R = b.middle + b.C @ V(-b.b["chest"][0] - 2.4, 0, -3.2), axes(b.C @ V(0, 0, 1)) @ turn(0, 90)
    s.lathe(p, R, [(.1, -3.6), (2.2, -3.6), (2.8, -1.4), (2.9, 0), (2.8, 1.4), (2.2, 3.6), (.1, 3.6)], "pack", 16)
    for z in (-2.2, 2.2):
        s.lathe(p, R, [(2.3, z - .45), (2.85, z - .4), (2.85, z + .4), (2.3, z + .45)], "head", 16, soft=False)
    s.tube([p + b.C @ V(0, 0, 3.4), p + b.C @ V(-.3, .6, 4.8), p + b.C @ V(-1.2, 1.0, 5.4)], [.4, .35, .3], "linen", 6, 2)
    pick(s, b)


def masked(s, b):
    """A dark cloth over nose and mouth."""
    r = b.b["head"]
    s.cap(b.head, b.HEAD @ turn(180, 180), (r * 1.0, r * .97, r * 1.0), lambda a: 14, .55, "black", top=66)


@figure("s3-roman-saboteur", "s3", MAN, {**ROME, **GEAR}, sabotage(12))
def _(s, b, x):
    """Shirt and breeches of the player's colour, a dark cap."""
    roman(s, b, shoes="shoes", leggings=("team", 1.4, .5), sleeve=("team", 1.4, .7))
    r = b.b["head"]
    s.cap(b.head, b.HEAD, (r * .97, r * .96, r * 1.05), lambda a: 40 - 30 * smooth(60, 130, abs(a)), .8, "black")
    belt(s, b, "strap", .10, .6, 1.4, None)
    sneak(s, b, x)


@figure("s3-egyptian-saboteur", "s3", MAN, {**EGYPT, **GEAR, **dict(cloth=C(248, 244, 238, vary=.08, grain=(.35, .35, .35)))}, sabotage(12))
def _(s, b, x):
    face(s, b)
    nemes(s, b, "cloth", "blue", "blue")
    limbs(s, b, shoes="bare", cuffs="leather")
    tunic(s, b, "team")
    belt(s, b, "leather", .12, .6, 1.4, None)
    sneak(s, b, x)


@figure("s3-asian-saboteur", "s3", MAN, {**ASIA, **GEAR}, sabotage(12))
def _(s, b, x):
    asian(s, b, bare=False, sleeve=("team", 1.3, .7))
    masked(s, b)
    belt(s, b, "black", .12, .6, 1.6, None)
    sneak(s, b, x)


@figure("s3-amazon-saboteur", "s3", WOMAN, {**AMAZON, **GEAR, **dict(hair=C(196, 74, 20))}, sabotage(12))
def _(s, b, x):
    """Red hair, wide trousers of the player's colour."""
    amazon(s, b, low=-3.0, leggings=("team", 1.4, 1.0), sleeve=("team", .9, .6))
    headband(s, b, "black", .40, 1.2, .8, knot=False)
    belt(s, b, "leather", .16, .6, 1.4, None)
    sneak(s, b, x)


# --- makers of ammunition

def ammunition(n, goods=("coal", "sulfur", "stone")):
    d = dict(walk=acts.going(n), walk_ammo=acts.going(n, acts.in_front, dict(load="ammo")), take_ammo=acts.take(7, "ammo"), take=acts.take(7))
    for g in goods:
        d["walk_" + g] = acts.going(n, acts.in_front, dict(load=g))
        d["take_" + g] = acts.take(7, g)
    return d


def middle(b):
    return (b.hand("L")[0] + b.hand("R")[0]) / 2


def bolts(s, b):
    p = middle(b)
    R = axes(b.C @ V(.1, 1, .1))
    for i in range(6):
        q = p + R @ V(0, (i % 3 - 1) * 1.5, 1.0 + 1.4 * (i // 3))
        s.rod(q - R[:, 0] * 7, q + R[:, 0] * 7, .55, "handle", n=6)
        s.rod(q + R[:, 0] * 7, q + R[:, 0] * 9.6, 1.0, "blade", .05, n=6)
    for k in (-3, 3):
        s.lathe(p + R @ V(k, 0, 1.7), R @ turn(0, 90), [(2.0, -.5), (2.5, -.4), (2.5, .4), (2.0, .5)], "strap", 10)


def shots(s, b):
    p = middle(b)
    for i, q in enumerate(((0, 1.8, 1.2), (0, -1.8, 1.2), (1.6, 0, 1.0), (.4, 0, 3.8))):
        s.blob(p + b.C @ V(*q), (2.05,) * 3, "shot", n=(9, 12), rough=.06, seed=i)


def firepot(s, b):
    p = middle(b)
    s.lathe(p, np.eye(3), [(.1, -2.0), (1.8, -1.8), (3.6, 1.0), (3.5, 2.8), (1.7, 4.4), (1.5, 5.4), (2.0, 5.8), (.3, 5.8)], "jug", 16)
    s.lathe(p, np.eye(3), [(3.2, .8), (3.8, 1.0), (3.75, 2.2), (3.2, 2.4)], "violet", 16)
    s.tube([p + V(0, 0, 5.6), p + V(.6, 0, 7.2), p + V(1.6, .3, 8.0)], [.6, .45, .3], "rope", 6, 2)


def keg(s, b):
    p = middle(b)
    R = axes(b.C @ V(0, 1, 0))
    s.lathe(p + V(0, 0, 1.2), R @ turn(0, 90), [(.1, -4.4), (2.7, -4.4), (3.4, -1.6), (3.5, 0), (3.4, 1.6), (2.7, 4.4), (.1, 4.4)], "pack", 16)
    for z in (-3.0, -1.0, 1.0, 3.0):
        k = 3.5 - .06 * z * z
        s.lathe(p + V(0, 0, 1.2), R @ turn(0, 90), [(k - .4, z - .5), (k + .1, z - .45), (k + .1, z + .45), (k - .4, z + .5)], "head", 16, soft=False)


@figure("s3-roman-ammoman", "s3", MAN, {**ROME, **IRONMEN}, ammunition(12))
def _(s, b, x):
    """Leather apron and bracers; he makes bolts."""
    roman(s, b, cuffs="leather")
    apron(s, b, "leather", top=.3, low=-3.8, wide=30, bib=24)
    craft(s, b, x, bolts)


@figure("s3-egyptian-ammoman", "s3", MAN, {**EGYPT, **IRONMEN, **dict(cloth=C(248, 244, 238, vary=.08, grain=(.35, .35, .35)))}, ammunition(12))
def _(s, b, x):
    """Leather apron and bracers; he rounds stones."""
    egyptian(s, b, cuffs="leather")
    apron(s, b, "leather", top=.3, low=-4.0, wide=30, bib=24)
    craft(s, b, x, shots)


@figure("s3-amazon-ammoman", "s3", WOMAN, {**AMAZON, **IRONMEN, **dict(hair=C(196, 74, 20), violet=C(104, 52, 132), rope=C(226, 196, 130), cap=C(214, 150, 60))}, ammunition(12))
def _(s, b, x):
    """Red hair, a leather apron, bracers; her clay pots burn."""
    amazon(s, b, cuffs="leather")
    apron(s, b, "leather", top=.3, low=-4.2, wide=34, bib=30)
    craft(s, b, x, firepot)


@figure("s4-viking-ammoman", "s4", {**MAN4, "girth": ((0, 1.04, 1.02), (.3, 1.06, 1.02), (.6, .95, .94), (.8, .88, .90), (1, .88, .88))}, {**VIKING, **IRONMEN, **dict(cap=C(120, 74, 42))}, ammunition(13, ("coal", "sulfur")))
def _(s, b, x):
    """Bare arms, a singed red beard; his kegs hold thunder."""
    face(s, b, brow="hair", nose=1.1)
    hair(s, b, style="bob", thick=.7, ridge=.4)
    beard(s, b, "hair", 1.1)
    limbs(s, b, shoes="boots", sleeve=("team", .5, .6), cuffs="glove", leggings=("trousers", 1.35, .3))
    tunic(s, b)
    apron(s, b, "leather", top=.66, low=-4.4, wide=60, bib=40)
    belt(s, b, "strap", .10, .6, 1.4)
    craft(s, b, x, keg)


# --- growers of what the drink is made of

def growing(n):
    return dict(walk=acts.going(n), walk_plant=acts.going(n, acts.in_front, dict(load="young")), plant=acts.planting(25), work=acts.picking(12), walk_crop=acts.going(n, lambda b, t: STRAPS, dict(load="crop"), lean=15, twist=4), take_crop=lift_basket(7), take=acts.take(7))


def young(s, at, kind):
    """A young plant with its ball of earth."""
    s.blob(at, (1.7, 1.7, 1.5), "earth", n=(7, 9), rough=.15)
    if kind == "vine":
        s.rod(at, at + V(0, 0, 7), .45, "handle")
        for i in range(6):
            a = i * 2.1
            s.blob(at + V(math.cos(a) * 1.5, math.sin(a) * 1.5, 2.4 + i * .95), (1.5, 1.5, .8), ("leaf", "leaf2")[i % 2], turn(math.degrees(a), 20), (6, 8), rough=.2, seed=i)
    else:  # a little palm
        s.rod(at, at + V(0, 0, 4), .7, "pack2")
        for i in range(7):
            a = i * 2 * math.pi / 7
            d = V(math.cos(a), math.sin(a), 0)
            s.tube([at + V(0, 0, 4), at + d * 2.4 + V(0, 0, 6), at + d * 4.6 + V(0, 0, 4.4)], [(.5, .4), (1.0, .4), (.3, .2)], ("leaf", "leaf2")[i % 2], 6, 3)


def grower(s, b, x, kind="vine", fruit=("grape", "grape2")):
    k, t = x.get("load"), x.get("t") or 0
    if k == "young":
        young(s, middle(b) + V(.4, 0, 0), kind)
    elif k == "plant":
        young(s, middle(b) + V(.4, 0, 0) if t < .5 else V(9.4, 0, .6), kind)
    elif k == "pick":
        if x.get("held"):
            heap(s, middle(b) + V(.4, 0, -.6), np.eye(3), fruit, .8, 8, rough=0, flat=1)
        basket(s, b, size=.8, at=V(9.0, 5.6, 4.6), R=np.eye(3), fill=fruit[0])
    elif k in ("crop", "basket_lift", "basket_load"):
        loads(s, b, dict(x, load="basket_load" if k == "crop" else k), fill=fruit[0])


@figure("s3-roman-grower", "s3", MAN, {**ROME, **GEAR}, growing(12))
def _(s, b, x):
    """Vine leaves in the hair; grapes in the basket."""
    roman(s, b)
    wreath(s, b, "leaf", 8, 15)
    belt(s, b, "strap", .12, .5, 1.2, None)
    grower(s, b, x)


@figure("s3-egyptian-grower", "s3", MAN, {**EGYPT, **GEAR, **dict(cloth=C(248, 244, 238, vary=.08, grain=(.35, .35, .35)))}, growing(12))
def _(s, b, x):
    """A green band around the headcloth; dates in the basket."""
    egyptian(s, b, band="green", belt=("green", "green2"))
    grower(s, b, x, "palm", ("date", "date2"))


@figure("s4-roman-grower", "s4", MAN4, {**ROME4, **GEAR}, growing(13))
def _(s, b, x):
    """Vine leaves around the head, a green apron; grapes in the basket."""
    roman4(s, b, vests=None)
    wreath(s, b, "leaf", 8, 15)
    apron(s, b, "green", top=.66, low=-3.9, wide=46, bib=34)
    belt(s, b, "strap", .10, .6, 1.4)
    grower(s, b, x)
