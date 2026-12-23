# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Vehicle makers, temple servants, gardeners, saboteurs, makers of ammunition and growers of what the drink is made of."""
import acts
from outfits import *

GEAR = dict(head=C(58, 58, 66, shine=.35, rough=.35), handle=C(214, 140, 56), blade=C(178, 190, 206, shine=.45, rough=.3), earth=C(96, 62, 36, vary=.3), stone=C(150, 146, 140, vary=.2), pack=C(150, 88, 36, vary=.15), pack2=C(112, 64, 28), green=C(62, 128, 44), green2=C(100, 156, 50),
            straw=C(238, 176, 56, vary=.2, grain=(1.2, .3, 1.2)), black=C(44, 40, 48), linen=C(238, 232, 218), leaf=C(56, 150, 48, vary=.2), leaf2=C(96, 180, 60, vary=.2), jug=C(196, 98, 48, shine=.12), jug2=C(236, 190, 110), wine=C(150, 24, 50), oil=C(230, 190, 60), milk=C(240, 236, 220),
            grape=C(112, 44, 130, shine=.2), grape2=C(80, 30, 104, shine=.2), date=C(150, 74, 26, shine=.15), date2=C(190, 104, 36, shine=.15), sulfur=C(236, 226, 70, vary=.2), powder=C(70, 66, 74), shot=C(140, 136, 132, vary=.15), flame=C(250, 150, 30, glow=.4))


def points(b, key="dir"):
    return unit(b.C @ V(*b.pose.get(key, (1, 0, 0))))


def hammer(s, b, size=1.0):
    h = b.arms["R"][2]
    end, R = tool(s, h, points(b), 10.5 * size, "handle", .7, .25)
    s.box(end, (3.0 * size, 5.6 * size, 3.0 * size), "head", R, True)


def spade(s, b, earth=False, size=1.0):
    h, d = b.arms["R"][2], points(b)
    end, R = tool(s, h, d, 17 * size, "handle", .6, .2)
    s.plate([(-.6, -1.9), (2.6, -2.2), (5.2, 0), (2.6, 2.2), (-.6, 1.9)], .8, "blade", end, R)
    if earth:
        heap(s, end + d * 2 + R @ V(0, 0, .9), R, ("earth",), .8, 6)


def pick(s, b, size=1.0):
    h, d = b.arms["R"][2], points(b)
    end, R = tool(s, h, d, 12.5 * size, "handle", .65, .25)
    s.tube([end + R @ V(-1.6, 0, -5.4) * size, end + R @ V(-.2, 0, -2.6) * size, end, end + R @ V(-.2, 0, 2.6) * size, end + R @ V(-1.6, 0, 5.4) * size], [.3, .8, 1.05, .8, .3], "blade", 7, 3)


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
    d = dict(walk=acts.going(n, acts.HAMMER, dict(load="hammer")), work=acts.hammering(12))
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
    """Bald, a brown vest, bracers, a tool belt."""
    roman(s, b, hairs=None, cuffs="leather")
    hair(s, b, "hair", "ring", .8)
    vest(s, b, "leather", gap=26)
    belt(s, b, "strap", .10, .7, 1.7)
    craft(s, b, x)


@figure("s3-egyptian-vehiclemaker", "s3", MAN, {**EGYPT, **IRONMEN, **dict(cloth=C(236, 176, 60, vary=.08), cloth2=C(196, 60, 34))}, work(12))
def _(s, b, x):
    """A yellow headcloth, a leather apron on the bare chest."""
    egyptian(s, b, cuffs="leather", cloth="cloth", collars=None)
    apron(s, b, "leather", top=.7, low=-4.6, wide=48, bib=34)
    craft(s, b, x)


@figure("s3-asian-vehiclemaker", "s3", MAN, {**ASIA, **IRONMEN, **dict(cloth=C(60, 70, 120))}, work(12))
def _(s, b, x):
    """Bald with a drooping moustache, an indigo cloth around the head."""
    asian(s, b, bald=True, knot=False, cuffs="leather")
    headband(s, b, "cloth", high=.36, wide=1.6, out=.8)
    r = b.b["head"]
    for m in (1, -1):
        tail(s, b, "hair", [(.98, .10 * m, -.32), (.90, .42 * m, -.45), (.82, .50 * m, -.95)], (.5, .55, .3))
    apron(s, b, "leather", top=.3, low=-4.2, wide=42, bib=30)
    craft(s, b, x)


@figure("s3-amazon-vehiclemaker", "s3", WOMAN, {**AMAZON, **IRONMEN, **dict(hair=C(240, 190, 50))}, work(12))
def _(s, b, x):
    """Fair, the hair tied high, a leather apron and long gloves."""
    amazon(s, b, hairs="crop", cuffs="leather")
    headband(s, b, "leather", .40, 1.0, .8, knot=False)
    apron(s, b, "leather", top=.62, low=-4.6, wide=46, bib=36)
    belt(s, b, "strap", .16, .6, 1.3)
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


@figure("s3-roman-servant", "s3", MAN, {**ROME, **GEAR, **dict(leaf=C(70, 140, 50))}, serving(12))
def _(s, b, x):
    """A white tunic to the knee, a sash of the player's over the shoulder, a wreath."""
    roman(s, b, sleeve=("linen", .6, .7))
    tunic(s, b, "linen", low=-6.0)
    robe_sash(s, b, "team")
    ring(s, b, .10, 5.7, 6.2, .6, 1.8, "team")
    wreath(s, b)
    vessel(s, b, x, "jug", "wine")


def robe_sash(s, b, mat, wide=3.6):
    strap(s, b, [(.98, 62, 2.8, 3.6), (.86, 40, 3.9, 4.9), (.6, 8, 5.2, 5.9), (.35, -28, 5.6, 6.1), (.14, -70, 5.5, 6.1), (.12, -120, 5.5, 6.1), (.35, -165, 5.6, 6.1), (.65, 160, 5.2, 5.8), (.88, 120, 3.8, 4.8), (.98, 92, 2.8, 3.6)], wide, mat, .8)


def wreath(s, b, mat="leaf", gap=22, n=14, bloom=None):
    r, R = b.b["head"], b.HEAD @ turn(0, -8)
    for i in range(n):
        a = math.radians(gap + (360 - 2 * gap) * i / (n - 1))
        p = b.head + R @ V(math.cos(a) * (r + 1.0), math.sin(a) * (r + 1.0), r * .42 + .5 * (i % 2))
        s.blob(p, (1.0, 1.5, .9), bloom[i % len(bloom)] if bloom and i % 2 else mat, R @ turn(math.degrees(a)), (6, 8))


@figure("s3-egyptian-servant", "s3", MAN, {**EGYPT, **GEAR, **dict(jug=C(60, 84, 196, shine=.25), jug2=C(240, 186, 50))}, serving(12))
def _(s, b, x):
    """Shaven, a broad collar of blue and gold, a long white kilt with the player's girdle."""
    face(s, b)
    limbs(s, b, shoes="bare", cuffs="blue")
    trunk(s, b, CHEST, "skin")
    kilt(s, b, "linen", low=-7.4, top=.34, folds=(.08, 14))
    ring(s, b, .26, 5.7, 6.2, .7, 2.0, "team")
    rows = [b.pelvis + V(0, 0, z) for z in (.6, -3.0, -6.6)]
    s.tube([p + V(6.4 * b.girth(0)[0] + 1.0 + i * .8, 0, 0) for i, p in enumerate(rows)], [(.5, 1.5)] * 3, "team", 8, 3, side=V(0, 1, 0))
    collar(s, b, "blue", "jug2", wide=1.1)
    vessel(s, b, x, "vase", "oil")


@figure("s3-asian-servant", "s3", MAN, {**ASIA, **GEAR, **dict(saffron=C(240, 150, 30), jug=C(214, 226, 226, shine=.3), jug2=C(60, 100, 190))}, serving(12))
def _(s, b, x):
    """A shaven monk in saffron, one shoulder bare, wooden beads."""
    face(s, b)
    limbs(s, b, shoes="sandals")
    trunk(s, b, CHEST, "skin")
    trunk(s, b, [(-8.2, 6.4, 7.0), (-5, 6.2, 6.8), (-2, 5.8, 6.4), (0, 5.3, 5.9), (.25, 5.6, 6.1), (.5, 5.2, 5.9)], "saffron", out=.35, folds=(.07, 9), close=False)
    robe_sash(s, b, "team", 4.4)
    beads(s, b, .93, 4.6, 5.2, ("strap",), 12, .75, .4)
    vessel(s, b, x, "bowl", "milk")


@figure("s3-amazon-servant", "s3", WOMAN, {**AMAZON, **GEAR, **dict(hair=C(34, 26, 34, shine=.1), bloom=C(246, 240, 230), bloom2=C(236, 90, 150))}, serving(12))
def _(s, b, x):
    """A long white dress with the player's girdle, flowers in the black hair."""
    amazon(s, b, mat="linen", low=-10.5, ponytail=True, shoes="bare")
    wreath(s, b, "leaf", 10, 16, ("bloom", "bloom2"))
    ring(s, b, .30, 4.0, 4.4, .7, 2.2, "team")
    for z in (0, 1):
        p = b.pelvis + V(0, 0, -1.0 - 4.6 * z)
    s.tube([b.pelvis + V(5.6, -1.4, 2.2), b.pelvis + V(7.2, -1.8, -3.0), b.pelvis + V(8.0, -1.8, -7.6)], [(.5, 1.2)] * 3, "team", 8, 3, side=V(0, 1, 0))
    vessel(s, b, x, "vase", "milk")


# --- gardeners

SPADE = acts.one_hand((1.2, -5.8, -8.0), (.88, 0, -.46))


def gardening(n):
    return dict(walk=acts.going(n, SPADE, dict(load="spade")), work=acts.shovelling(13))


def tend(s, b, x):
    spade(s, b, x.get("earth"))


@figure("s3-roman-gardener", "s3", MAN, {**ROME, **GEAR}, gardening(12))
def _(s, b, x):
    """A straw hat with a green band, a green apron."""
    roman(s, b, gloves="leather")
    brim(s, b, "straw", 3.4, 4.6, .5, "green", -8, .8)
    apron(s, b, "green", top=.7, low=-5.0, wide=58, bib=36)
    tend(s, b, x)


@figure("s3-egyptian-gardener", "s3", MAN, {**EGYPT, **GEAR}, gardening(12))
def _(s, b, x):
    """A white headcloth with a green band, a green cloth over the kilt, a bag of seed."""
    egyptian(s, b, band="green", collars="green", belt=("green", "green2"), cuffs="green")
    apron(s, b, "green", top=.3, low=-4.6, wide=40, bib=30)
    bag(s, b, "leather", 1, 1.0)
    tend(s, b, x)


@figure("s3-asian-gardener", "s3", MAN, {**ASIA, **GEAR}, gardening(12))
def _(s, b, x):
    """The wide pointed straw hat, a green vest."""
    asian(s, b, knot=False)
    brim(s, b, "straw", 4.6, 5.0, .02, None, -10, 2.2)
    vest(s, b, "green", low=.02, gap=30, out=.6)
    belt(s, b, "green2", .12, .7, 1.6, None)
    tend(s, b, x)


@figure("s3-amazon-gardener", "s3", WOMAN, {**AMAZON, **GEAR, **dict(hair=C(206, 86, 24), bloom=C(248, 214, 60))}, gardening(12))
def _(s, b, x):
    """A green kerchief with a flower, red hair, gloves."""
    amazon(s, b, hairs=None, cuffs="leather")
    scarf(s, b, "green2", tail=False, low=34, thick=1.0)
    tail(s, b, "bloom", [(.45, .85, .55), (.5, 1.1, .62)], (1.5, .6))
    apron(s, b, "green", top=.3, low=-6.0, wide=50, bib=36)
    tend(s, b, x)


# --- saboteurs

PICK = acts.one_hand((1.2, -5.8, -8.2), (.86, 0, -.50))


def sabotage(n):
    return dict(walk=acts.going(n, PICK, dict(load="pick"), lean=14, bob=.5), work=acts.digging_low(25))


def sneak(s, b, x, roll=None):
    pack(s, b, roll=roll)
    pick(s, b)


@figure("s3-roman-saboteur", "s3", MAN, {**ROME, **GEAR, **dict(hood=C(92, 66, 46))}, sabotage(12))
def _(s, b, x):
    """A travelling hood, breeches, a rucksack with a rolled blanket."""
    roman(s, b, hairs=None, shoes="boots", leggings=("team", 1.4, .5), gloves="leather", sleeve=("team", 1.5, .8))
    hood(s, b, "hood", 1.4)
    belt(s, b)
    sneak(s, b, x, "leather")


@figure("s3-egyptian-saboteur", "s3", MAN, {**EGYPT, **GEAR, **dict(cloth=C(60, 58, 70), sash=C(214, 60, 40))}, sabotage(12))
def _(s, b, x):
    """Wrapped in a dark headcloth, the player's shirt, bare feet."""
    face(s, b)
    nemes(s, b, "cloth", None, "red")
    limbs(s, b, shoes="bare", sleeve=("team", 1.4, .8), cuffs="leather")
    tunic(s, b, "team")
    belt(s, b, "leather", .12, .7, 1.8)
    sneak(s, b, x, "linen")


@figure("s3-asian-saboteur", "s3", MAN, {**ASIA, **GEAR}, sabotage(12))
def _(s, b, x):
    """All in dark cloth with only the eyes free, the player's shirt and sash."""
    face(s, b, nose=.8)
    hood(s, b, "black", .4)
    r = b.b["head"]
    s.cap(b.head, b.HEAD @ turn(180, 180), (r * .99, r * .97, r * 1.0), lambda a: 6 - 0 * a, .8, "black")
    limbs(s, b, shoes="shoes", leggings=("black", 1.6, .4), sleeve=("team", 1.6, .8), gloves="black")
    tunic(s, b, "team")
    belt(s, b, "black", .12, .8, 1.8, None)
    sneak(s, b, x, "trousers")


@figure("s3-amazon-saboteur", "s3", WOMAN, {**AMAZON, **GEAR, **dict(cloth=C(96, 44, 110), hair=C(34, 26, 34, shine=.1))}, sabotage(12))
def _(s, b, x):
    """A violet kerchief, wide trousers of the player's colour, a rucksack."""
    amazon(s, b, hairs=None, shoes="boots", low=-3.0, leggings=("team", 1.5, 1.1), gloves="leather")
    scarf(s, b, "cloth", low=32, thick=1.0)
    belt(s, b, "leather", .16, .6, 1.5)
    sneak(s, b, x, "cloth")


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
    """Leather cap and apron; he makes bolts."""
    roman(s, b, gloves="leather")
    r = b.b["head"]
    s.cap(b.head, b.HEAD, (r * .97, r * .96, r * 1.03), lambda a: 40 - 36 * smooth(60, 130, abs(a)), 1.2, "leather", .2, 7)
    apron(s, b, "leather", top=.68, low=-4.6, wide=48, bib=34)
    craft(s, b, x, bolts)


@figure("s3-egyptian-ammoman", "s3", MAN, {**EGYPT, **IRONMEN, **dict(hair=C(40, 26, 22), leather=C(150, 96, 52))}, ammunition(12))
def _(s, b, x):
    """Black hair full of dust under a red band, a hide apron; he rounds stones."""
    egyptian(s, b, head=False, cuffs="leather")
    hair(s, b, style="bob", thick=.9, ridge=.2)
    headband(s, b, "team", .40, 1.3, .8)
    apron(s, b, "leather", top=.5, low=-5.4, wide=52, bib=38)
    craft(s, b, x, shots)


@figure("s3-amazon-ammoman", "s3", WOMAN, {**AMAZON, **IRONMEN, **dict(hair=C(40, 30, 40, shine=.1), violet=C(104, 52, 132), rope=C(226, 196, 130), cap=C(214, 150, 60))}, ammunition(12))
def _(s, b, x):
    """A leather cap with flaps, long gloves; her clay pots burn."""
    amazon(s, b, hairs=None, cuffs="leather")
    s_ = b.b["head"]
    s.cap(b.head, b.HEAD, (s_ * .97, s_ * .96, s_ * 1.03), lambda a: 40 - 80 * smooth(56, 80, abs(a)), 1.1, "cap", .15, 6)
    apron(s, b, "leather", top=.62, low=-6.0, wide=48, bib=36)
    craft(s, b, x, firepot)


@figure("s4-viking-ammoman", "s4", {**MAN4, "girth": ((0, 1.04, 1.02), (.3, 1.06, 1.02), (.6, .95, .94), (.8, .88, .90), (1, .88, .88))}, {**VIKING, **IRONMEN, **dict(cap=C(120, 74, 42))}, ammunition(13, ("coal", "sulfur")))
def _(s, b, x):
    """Leather cap, singed red beard, thick gloves; his kegs hold thunder."""
    face(s, b, brow="hair", nose=1.1)
    hair(s, b, style="short", thick=.9)
    r = b.b["head"]
    s.cap(b.head, b.HEAD, (r * .98, r * .97, r * 1.05), lambda a: 44 - 70 * smooth(64, 92, abs(a)), 1.2, "cap", .2, 6)
    beard(s, b, "hair", 1.1)
    limbs(s, b, shoes="boots", sleeve=("team", .7, .9), gloves="glove", leggings=("trousers", 1.4, .4))
    tunic(s, b)
    apron(s, b, "leather", top=.66, low=-4.2, wide=46, bib=36)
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
    """Vine leaves around the head, a green apron; grapes in the basket."""
    roman(s, b)
    wreath(s, b, "leaf", 6, 18, ("grape",))
    apron(s, b, "green", top=.3, low=-4.6, wide=44, bib=34)
    belt(s, b, "strap", .12, .6, 1.4, None)
    grower(s, b, x)


@figure("s3-egyptian-grower", "s3", MAN, {**EGYPT, **GEAR}, growing(12))
def _(s, b, x):
    """A plaited sun hat over the headcloth; dates in the basket."""
    egyptian(s, b, band="green", cuffs=None)
    brim(s, b, "straw", 2.6, 3.0, .7, "team", -8, .6, .55)
    grower(s, b, x, "palm", ("date", "date2"))


@figure("s4-roman-grower", "s4", MAN4, {**ROME4, **GEAR}, growing(13))
def _(s, b, x):
    """Vine leaves around the head, a green apron; grapes in the basket."""
    roman4(s, b, vests=None)
    wreath(s, b, "leaf", 10, 18, ("grape",))
    apron(s, b, "green", top=.66, low=-3.9, wide=46, bib=34)
    belt(s, b, "strap", .10, .6, 1.4)
    grower(s, b, x)
