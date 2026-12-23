# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Vehicle makers, temple servants, gardeners, saboteurs, makers of ammunition and growers of what the drink is made of."""
import acts
from outfits import *

GEAR = dict(head=C(50, 50, 60, shine=.3, rough=.35), handle=C(232, 150, 52), blade=C(96, 100, 108, shine=.5, rough=.3), clay=C(196, 92, 40), bloom=C(248, 214, 60), bloom2=C(236, 90, 150), earth=C(96, 62, 36, vary=.3), stone=C(150, 146, 140, vary=.2), pack=C(150, 88, 36, vary=.15), pack2=C(112, 64, 28), green=C(62, 128, 44), green2=C(100, 156, 50),
            straw=C(238, 176, 56, vary=.2, grain=(1.2, .3, 1.2)), black=C(44, 40, 48), linen=C(238, 232, 218), leaf=C(56, 150, 48, vary=.2), leaf2=C(96, 180, 60, vary=.2), jug=C(196, 98, 48, shine=.12), jug2=C(236, 190, 110), wine=C(150, 24, 50), oil=C(230, 190, 60), milk=C(240, 236, 220),
            grape=C(150, 70, 176, shine=.25), grape2=C(96, 40, 124, shine=.25), date=C(206, 116, 34, shine=.2), date2=C(244, 178, 60, shine=.2), sulfur=C(236, 226, 70, vary=.2), powder=C(70, 66, 74), shot=C(140, 136, 132, vary=.15), flame=C(255, 176, 50, glow=.7), keg=C(196, 124, 52, vary=.15), hoop=C(170, 180, 194, shine=.5, rough=.3))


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


def pick(s, b, size=1.0, mat="head"):
    h, d = b.arms["R"][2], points(b)
    end, R = tool(s, h, d, 13.5 * size, "handle", .75, .22)
    s.tube([end + R @ V(-1.8, 0, -6.4) * size, end + R @ V(-.2, 0, -3.0) * size, end, end + R @ V(-.2, 0, 3.0) * size, end + R @ V(-1.8, 0, 6.4) * size], [.4, 1.0, 1.3, 1.0, .4], mat, 7, 3)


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
        ammo(s, b, x.get("t") or 0)


IRONMEN = {**GOODS, **GEAR, **dict(flame=C(255, 138, 24, glow=.55, vary=0), flame2=C(255, 226, 96, glow=.7, vary=0), rope=C(226, 196, 130), feather=C(206, 44, 34))}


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
    else:
        prof, mouth = [(.1, -4.0), (1.9, -3.8), (1.0, -2.8), (2.6, -.2), (2.7, 1.2), (1.0, 3.2), (.9, 4.4), (1.7, 5.0), (1.0, 5.0)], 5.0
        s.lathe(p, R, prof, "jug", 16)
        s.lathe(p, R, [(2.2, 1.9), (2.75, 1.4), (2.75, .2), (2.3, .0)], "jug2", 16)
    if 0 < x.get("pour", -1) < 1:
        m = p + R @ V(0, 0, mouth)
        drops(s, m, V(m[0] + 2.0, m[1], .6), drink, x["pour"], 1.1, 17, .2)


@figure("s3-roman-servant", "s3", MAN, {**ROME, **GEAR}, serving(12))
def _(s, b, x):
    """The dress of every day with a white sash around the waist, its ends hang down at the side."""
    roman(s, b)
    belt(s, b, "linen", .14, .7, 2.0, None)
    p = b.pelvis + b.H @ V(3.6, 4.6, 1.4)
    s.tube([p, p + b.H @ V(1.2, .8, -2.4), p + b.H @ V(1.4, 1.0, -5.0)], [(1.0, .5), (1.4, .5), (1.5, .4)], "linen", 8, 3, side=b.H @ unit(V(-.7, .7, 0)))
    vessel(s, b, x, "jug", "wine")


def wreath(s, b, mat="leaf", gap=22, n=14, bloom=None):
    r, R = b.b["head"], b.HEAD @ turn(0, -8)
    for i in range(n):
        a = math.radians(gap + (360 - 2 * gap) * i / (n - 1))
        p = b.head + R @ V(math.cos(a) * (r + .15), math.sin(a) * (r + .15), r * .45 + .3 * (i % 2))
        s.blob(p, (.6, 1.25, .55), bloom[i % len(bloom)] if bloom and i % 2 else mat, R @ turn(math.degrees(a)), (6, 8))


@figure("s3-egyptian-servant", "s3", MAN, {**EGYPT, **GEAR, **dict(cloth=C(248, 244, 238, vary=.08, grain=(.35, .35, .35)), jug=C(60, 84, 196, shine=.25), jug2=C(240, 186, 50))}, serving(12))
def _(s, b, x):
    """A broad collar of blue and gold, a kilt to the knee."""
    egyptian(s, b, cuffs="blue", collars=None, belt=None)
    kilt(s, b, "team", low=-5.4, top=.34, folds=(.06, 12))
    collar(s, b, "blue", "jug2", wide=1.0)
    vessel(s, b, x, "vase", "oil")


@figure("s3-asian-servant", "s3", MAN, {**ASIA, **GEAR, **dict(jug=C(232, 240, 240, shine=.3), jug2=C(50, 90, 200))}, serving(12))
def _(s, b, x):
    """Long sleeves, wooden beads, a white and blue jar."""
    asian(s, b, bare=False, sleeve=("team", 1.5, .5))
    belt(s, b, "strap", .14, .6, 1.4, None)
    beads(s, b, .93, 4.6, 5.2, ("strap",), 12, .75, .4)
    vessel(s, b, x, "vase", "milk")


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
    p, R = b.middle + b.C @ V(-b.b["chest"][0] - 3.2, 0, -2.6), axes(b.C @ V(0, 0, 1)) @ turn(0, 90)
    s.lathe(p, R, [(.1, -4.6), (2.9, -4.6), (3.7, -1.8), (3.85, 0), (3.7, 1.8), (2.9, 4.6), (.1, 4.6)], "keg", 18)
    for z in (-2.9, 2.9):
        s.lathe(p, R, [(3.0, z - .65), (3.75, z - .6), (3.75, z + .6), (3.0, z + .65)], "hoop", 18, soft=False)
    q = p + b.C @ V(-1.2, 1.0, 7.4)
    s.tube([p + b.C @ V(0, 0, 4.4), p + b.C @ V(-.3, .6, 6.4), q], [.5, .45, .4], "linen", 6, 2)
    s.blob(q, (1.0,) * 3, "flame", n=(6, 8))
    pick(s, b, 1.1, "hoop")


@figure("s3-roman-saboteur", "s3", MAN, {**ROME, **GEAR}, sabotage(12))
def _(s, b, x):
    """The dress of every day; the keg and the pick tell what he is up to."""
    roman(s, b)
    belt(s, b, "strap", .10, .6, 1.4, None)
    sneak(s, b, x)


@figure("s3-egyptian-saboteur", "s3", MAN, {**EGYPT, **GEAR, **dict(cloth=C(248, 244, 238, vary=.08, grain=(.35, .35, .35)))}, sabotage(12))
def _(s, b, x):
    egyptian(s, b, cuffs="leather")
    sneak(s, b, x)


@figure("s3-asian-saboteur", "s3", MAN, {**ASIA, **GEAR}, sabotage(12))
def _(s, b, x):
    asian(s, b, bare=False)
    belt(s, b, "black", .12, .6, 1.6, None)
    sneak(s, b, x)


@figure("s3-amazon-saboteur", "s3", WOMAN, {**AMAZON, **GEAR, **dict(hair=C(196, 74, 20))}, sabotage(12))
def _(s, b, x):
    """The long loose suit in which the women of the tribe dig and scout."""
    face(s, b, nose=.75, jaw=1.3)
    hair(s, b, style="cap", thick=.8, ridge=.1)
    tail(s, b, "hair", [(-.6, 0, .6), (-1.15, 0, .35), (-1.35, .1, -.3), (-1.3, .15, -.9)], (1.3, 1.8, 1.5, .4))
    limbs(s, b, shoes="sandals", leggings=("team", 1.85, 1.0), sleeve=("team", .95, .55))
    trunk(s, b, [(-3.6, 5.2, 5.9), (-1.8, 5.1, 5.6)] + SHE, "team", out=.4, folds=(.05, 8), close=False)
    bosom(s, b, "team")
    belt(s, b, "leather", .16, .5, 1.2, None)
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


def bolts(s, b, t=0):
    """A thick bundle for the ballista: iron heads, red feathers."""
    p = middle(b)
    R = axes(b.C @ V(.25, 1, .35))
    for i in range(6):
        q = p + R @ V(0, (i % 3 - 1) * 1.9, 1.0 + 1.8 * (i // 3))
        s.rod(q - R[:, 0] * 8.5, q + R[:, 0] * 8, .8, "handle", n=6)
        s.rod(q + R[:, 0] * 7.6, q + R[:, 0] * 12, 1.5, "blade", .05, n=6)
        s.rod(q - R[:, 0] * 9.5, q - R[:, 0] * 6, 1.25, "feather", 1.0, n=6)
    for k in (-2.5, 3.5):
        s.lathe(p + R @ V(k, 0, 1.9), R @ turn(0, 90), [(2.6, -.6), (3.2, -.5), (3.2, .5), (2.6, .6)], "strap", 10)


def shots(s, b, t=0):
    """Round stones for the catapult in a flat basket."""
    p = middle(b) + b.C @ V(1.0, 0, 0)
    bowl(s, p + V(0, 0, .2), np.eye(3), "bowl", "strap", 1.75)
    for i, q in enumerate(((0, 2.6, 2.6), (0, -2.6, 2.6), (2.5, 0, 2.4), (-2.5, 0, 2.4), (.2, .2, 5.6))):
        s.blob(p + b.C @ V(*q), (2.5,) * 3, "shot", n=(9, 12), rough=.05, seed=i)


def flame(s, p, size, t):
    """It leans and flickers from frame to frame."""
    w = math.sin(2 * math.pi * 3 * t)
    s.blob(p + V(-.3 * w, .3 * w, 1.0) * size, (1.7 * size, 1.7 * size, 1.9 * size), "flame", n=(7, 9), rough=.12, seed=1)
    s.blob(p + V(-.9 * w, .5 * w, 3.0 + .5 * w) * size, (1.0 * size, 1.0 * size, 1.9 * size), "flame", n=(6, 8), rough=.12, seed=2)
    s.blob(p + V(.7, -.5, 1.2) * size, (1.1 * size,) * 3, "flame2", n=(6, 8))


def firepot(s, b, t=0):
    """A clay pot that burns."""
    p = middle(b) + b.C @ V(1.0, 0, -.6)
    k = 1.3
    s.lathe(p, np.eye(3), [(.1, -2.0 * k), (1.8 * k, -1.8 * k), (3.6 * k, 1.0 * k), (3.5 * k, 2.8 * k), (1.9 * k, 4.2 * k), (1.7 * k, 4.8 * k), (2.3 * k, 5.2 * k), (.3, 5.2 * k)], "jug", 16)
    s.lathe(p, np.eye(3), [(3.2 * k, .8 * k), (3.8 * k, 1.0 * k), (3.75 * k, 2.2 * k), (3.2 * k, 2.4 * k)], "violet", 16)
    flame(s, p + V(0, 0, 5.4 * k), 1.0, t)


def keg(s, b, t=0):
    """A keg of powder with its fuse alight."""
    p = middle(b) + b.C @ V(.8, 0, .2)
    R, K = axes(b.C @ V(0, 1, 0)), 1.22
    s.lathe(p + V(0, 0, 1.2), R @ turn(0, 90), [(.1, -4.4 * K), (2.7 * K, -4.4 * K), (3.4 * K, -1.6 * K), (3.5 * K, 0), (3.4 * K, 1.6 * K), (2.7 * K, 4.4 * K), (.1, 4.4 * K)], "pack", 16)
    for z in (-3.0, 3.0):
        k = 3.5 - .06 * z * z
        s.lathe(p + V(0, 0, 1.2), R @ turn(0, 90), [(k * K - .4, z * K - .7), (k * K + .15, z * K - .6), (k * K + .15, z * K + .6), (k * K - .4, z * K + .7)], "head", 16, soft=False)
    q = p + V(0, 0, 1.2 + 3.4 * K)
    s.tube([q, q + b.C @ V(.8, .3, 1.8), q + b.C @ V(2.2, .8, 2.6)], [.6, .55, .5], "rope", 6, 2)
    flame(s, q + b.C @ V(2.4, .9, 2.4), .75, t)


@figure("s3-roman-ammoman", "s3", MAN, {**ROME, **IRONMEN}, ammunition(12))
def _(s, b, x):
    """Leather apron and bracers; he rounds stones for the catapult."""
    roman(s, b, cuffs="leather")
    apron(s, b, "leather", top=.3, low=-3.8, wide=30, bib=24)
    craft(s, b, x, shots)


@figure("s3-egyptian-ammoman", "s3", MAN, {**EGYPT, **IRONMEN, **dict(cloth=C(248, 244, 238, vary=.08, grain=(.35, .35, .35)))}, ammunition(12))
def _(s, b, x):
    """Leather apron and bracers; he makes bolts for the ballista."""
    egyptian(s, b, cuffs="leather")
    apron(s, b, "leather", top=.3, low=-4.0, wide=30, bib=24)
    craft(s, b, x, bolts)


@figure("s3-amazon-ammoman", "s3", WOMAN, {**AMAZON, **IRONMEN, **dict(hair=C(196, 74, 20), violet=C(104, 52, 132), rope=C(226, 196, 130), cap=C(214, 150, 60))}, ammunition(12))
def _(s, b, x):
    """Red hair, a leather apron, bracers; her clay pots burn."""
    amazon(s, b, cuffs="leather")
    apron(s, b, "leather", top=.3, low=-4.2, wide=34, bib=30)
    craft(s, b, x, firepot)


@figure("s4-viking-ammoman", "s4", {**MAN4, "girth": ((0, 1.04, 1.02), (.3, 1.06, 1.02), (.6, .95, .94), (.8, .88, .90), (1, .88, .88))}, {**VIKING, **IRONMEN, **dict(mitt=C(44, 38, 42, shine=.06, rough=.55))}, ammunition(13, ("coal", "sulfur")))
def _(s, b, x):
    """Bald but for a singed red ring, bare arms, black gloves; his kegs hold thunder."""
    face(s, b, brow="hair", nose=1.1)
    hair(s, b, style="ring", thick=.8, ridge=.4)
    beard(s, b, "hair", .9)
    limbs(s, b, shoes="boots", gloves="mitt", leggings=("trousers", 1.35, .3))
    tunic(s, b, low=-3.4)
    apron(s, b, "leather", top=.14, low=-4.4, wide=60, bib=40)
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
