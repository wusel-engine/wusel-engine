# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Charcoal burners, alchemists, hunters: trades that one of the two games has and the other has not."""
import acts
from outfits import *


# --- charcoal burners

@figure("s3-egyptian-burner", "s3", MAN, {**EGYPT, **dict(cloth=C(248, 244, 238, vary=.08, grain=(.35, .35, .35)))}, BURNER["s3"])
def _(s, b, x):
    egyptian(s, b, cuffs="leather")
    apron(s, b, "leather", top=.3, low=-3.4, wide=17, bib=24)
    loads(s, b, x)


@figure("s3-asian-burner", "s3", MAN, {**ASIA, **dict(cloth=C(140, 70, 40))}, BURNER["s3"])
def _(s, b, x):
    asian(s, b)
    apron(s, b, "leather", top=.3, low=-3.4, wide=24, bib=24)
    loads(s, b, x)


@figure("s3-amazon-burner", "s3", WOMAN, {**AMAZON, **dict(hair=C(20, 18, 36, shine=.03), leather=C(156, 88, 34))}, BURNER["s3"])
def _(s, b, x):
    amazon(s, b, cuffs="leather")
    headband(s, b, "leather", .44, 1.2, .8, knot=False)
    apron(s, b, "leather", top=.3, low=-4.2, wide=34, bib=30)
    loads(s, b, x)


@figure("s4-roman-burner", "s4", MAN4, {**ROME4, **dict(leather=C(178, 98, 24, shine=.12), glove=C(98, 52, 18))}, BURNER["s4"])
def _(s, b, x):
    roman4(s, b, vests=None, cuffs="glove")
    apron(s, b, "leather", top=.66, low=-4.6, wide=66, bib=42)
    for m in (1, -1):
        strap(s, b, [(.62, 30 * m, 5.4, 6.0), (.85, 45 * m, 4.0, 5.0), (.98, 75 * m, 2.9, 3.6), (.9, 130 * m, 3.6, 4.6), (.6, 170 * m, 5.0, 5.7), (.25, 178 * m, 5.6, 6.1)], .9, "leather")
    ring(s, b, .12, 5.7, 6.2, .5, 1.3, "strap")
    loads(s, b, x, slat=True)


@figure("s4-mayan-burner", "s4", SLIGHT4, {**MAYA, "cloth": C(92, 50, 20)}, BURNER["s4"])
def _(s, b, x):
    mayan4(s, b, hairs="cap", tuft=False, cuffs="cloth")
    headband(s, b, "cloth", .36, 1.1, .5, knot=False)
    vest(s, b, "team", low=.2, gap=34, out=.6)
    apron(s, b, "leather", top=.34, low=-3.6, wide=46, bib=24)
    ring(s, b, .15, 5.6, 6.1, .5, 1.1, "cloth")
    loads(s, b, x)


@figure("s4-trojan-burner", "s4", MAN4, {**TROY, **dict(apron=C(164, 88, 24, shine=.12), band=C(170, 90, 36))}, BURNER["s4"])
def _(s, b, x):
    trojan4(s, b, cuffs="glove", sleeve=("team", .45, .5))
    apron(s, b, "apron", top=.64, low=-4.6, wide=72, bib=46)
    ring(s, b, .12, 5.7, 6.2, .5, 1.3, "strap")
    loads(s, b, x, slat=True)


# --- alchemists

def alchemy(s, b, x, vessel="glass", size=1.0):
    k = x.get("load")
    if k in acts.GOODS:
        held(s, b, k)
    elif k == "mix":
        l, r = b.hand("L")[0], b.hand("R")[0]
        base = l + V(1.0, -.6, 1.2)
        bowl(s, base, np.eye(3), "bowl", "brew", 1.05 * size)
        toward = unit((base - r) * V(1, 1, 0) + V(.01, 0, 0))
        tip = axes(toward) @ turn(0, 118 * x["tilt"])
        flask(s, r, tip, "potion", vessel, .8 * size)
        if 0 < x["pour"] < 1:
            drops(s, r + tip @ V(0, 0, 2.4), base + V(0, 0, 1.4), "potion", x["pour"])
        puff(s, base + V(0, 0, 1.5), ("fumes", "fumes2", "fumes", "fumes3"), x["puff"], 1.15, 13)
    elif not k:  # on the way his bottle is in the hand
        p, H = b.hand("R")
        flask(s, p + V(0, 0, .4), axes(unit(V(0, 0, 1) + H @ V(.3, 0, 0))), "potion", vessel, .8 * size)


def vials(s, b, k=.05, n=2):
    """Little bottles at the belt."""
    p, R = b.at(max(k, 0))
    gx, gy = b.girth(k)
    for i in range(n):
        a = math.radians((-58, 58, -86, 86)[i % 4])
        q = p + R @ V(math.cos(a) * 6.6 * gx, math.sin(a) * 7.2 * gy, -1.0)
        s.lathe(q, R, [(.1, -2.0), (1.0, -1.7), (1.05, -.2), (.5, .5), (.6, 1.1), (.1, 1.1)], ("bowl", "vial", "vial", "bowl")[i % 4], 9)


ALCHEMY = {**GOODS, **dict(vial=C(70, 130, 70, shine=.2), cloth=C(70, 62, 130), apron=C(120, 74, 40), beard=C(214, 210, 206, vary=.15))}


@figure("s4-roman-alchemist", "s4", MAN4, {**ROME4, **ALCHEMY, **dict(apron=C(150, 84, 28, shine=.1), trim=C(228, 224, 214))}, acts.alchemist(13))
def _(s, b, x):
    """Short sleeves with a white border, a long leather apron with crossed straps; bottles at the belt and one in the hand."""
    roman4(s, b, trim="trim")
    apron(s, b, "apron", top=.6, low=-4.8, wide=74, bib=46)
    for m in (1, -1):
        strap(s, b, [(.62, 34 * m, 5.4, 6.0), (.85, 45 * m, 4.0, 5.0), (.98, 75 * m, 2.9, 3.6), (.9, 130 * m, 3.6, 4.6), (.6, 180 * m, 5.0, 5.7), (.2, 225 * m, 5.6, 6.1)], 1.4, "apron")
    ring(s, b, .14, 5.7, 6.2, .6, 1.6, "strap")
    vials(s, b)
    alchemy(s, b, x)


@figure("s4-viking-alchemist", "s4", {**MAN4, "hip": 13.8, "thigh": 6.3, "shin": 6.0, "stride": 7.4, "girth": ((0, 1.12, 1.08), (.3, 1.2, 1.12), (.6, 1.08, 1.04), (1, 1.0, 1.0))}, {**VIKING, **ALCHEMY, **dict(apron=C(140, 78, 32, shine=.1), hair=C(240, 142, 44))}, acts.alchemist(13))
def _(s, b, x):
    """Bald above, a wreath of fair hair and a long beard, bare arms, a leather jerkin over the shirt."""
    face(s, b, brow="hair", nose=1.15)
    hair(s, b, style="ring", thick=1.0, ridge=.5)
    limbs(s, b, shoes="boots", sleeve=("team", .22, .7), cuffs="glove", leggings=("trousers", 1.3, .4))
    tunic(s, b, low=-2.6)
    vest(s, b, "apron", gap=24, low=.1)
    beard(s, b, "hair", 1.25)
    belt(s, b)
    vials(s, b)
    alchemy(s, b, x)


@figure("s4-mayan-alchemist", "s4", SLIGHT4, {**MAYA, **ALCHEMY, **dict(glass=C(206, 132, 62), cloth=C(98, 50, 20), wrap=C(98, 50, 20))}, acts.alchemist(13))
def _(s, b, x):
    """Hair in a golden ring, a dark leather hide over one shoulder; his bottles are gourds."""
    mayan4(s, b)
    trunk(s, b, [(.14, 5.5, 6.0), (.3, 5.7, 6.2), (.55, 5.1, 5.8), (.78, 4.4, 5.3), (.95, 3.1, 3.8)], "wrap", out=.15, gap=(-96, 4), hem=False)
    ring(s, b, .14, 5.7, 6.2, .5, 1.2, "gold")
    vials(s, b)
    alchemy(s, b, x)


@figure("s4-trojan-alchemist", "s4", MAN4, {**TROY, **ALCHEMY, **dict(cloth=C(140, 80, 28), hair=C(214, 144, 56, shine=.15))}, acts.alchemist(13))
def _(s, b, x):
    """Fair hair, an open leather vest over the shirt."""
    trojan4(s, b)
    vest(s, b, "cloth", gap=30, low=.1)
    ring(s, b, .14, 5.7, 6.2, .8, 1.6, "strap")
    vials(s, b)
    alchemy(s, b, x)


# --- hunters

HUNT = dict(bow=C(226, 138, 40, shine=.15), string=C(96, 66, 40, vary=0), shaft=C(238, 176, 70), feather=C(240, 236, 226, vary=0), quiver=C(206, 118, 34, vary=.12), strap=C(60, 32, 18), meat=C(170, 44, 30, vary=.2, shine=.12), meatcut=C(226, 110, 96), bone=C(240, 232, 214),
            deer=C(168, 104, 52, vary=.12), antler=C(226, 206, 160), fur=C(196, 140, 72, vary=.2), spot=C(56, 32, 18))


def hunting(s, b, x, size=12.0, **more):
    more = {"thick": 1.3, **more}
    k, t = x.get("load"), x.get("t") or 0
    quiver(s, b)
    h = b.arms["L"][2]
    if k == "game":
        deer(s, V(9.5, 0, 0), 96)
        return
    w = smooth(.28, .48, t) * (1 - smooth(.88, .99, t)) if k == "shoot" else 0
    up = unit((b.C @ V(.95, .05, .30)) * (1 - w) + UP * w + V(0, 0, .4) * w * (1 - w))
    fwd = unit((b.C @ V(.25, .30, -.9)) * (1 - w) + V(1, 0, 0) * w)
    r = b.arms["R"][2]
    pull = max(0, np.linalg.norm(h - r) - 2.6) if x.get("held") and t > .46 else 0
    nock = bow(s, h, up, fwd, size, min(pull, 9), **more)
    if x.get("arrow"):
        if t > .46:
            arrow(s, nock, unit(h - nock))
        else:
            v = smooth(.24, .46, t)
            arrow(s, r - V(0, 0, 0), unit(V(-.1, .3, 1) * (1 - v) + unit(h - r) * v + V(0, 0, .3) * v * (1 - v)))
    if k == "meat":
        ham(s, b.middle + b.C @ V(-.8, -5.0, 3.6), b.C @ V(-1, .1, -.12))
    elif k == "meat_lift":
        q = smooth(0, 1, x["up"])
        a = b.arms["R"][2] + V(.4, 0, -.4)
        z = b.middle + b.C @ V(-.8, -5.0, 3.6)
        ham(s, a * (1 - q) + z * q, V(.2, -1, .1) * (1 - q) + (b.C @ V(-1, .1, -.12)) * q)


@figure("s3-roman-hunter", "s3", MAN, {**ROME, **HUNT}, acts.hunter(12))
def _(s, b, x):
    """Tunic, a leather band around the hair, quiver and strap."""
    roman(s, b)
    belt(s, b)
    hunting(s, b, x)


@figure("s3-egyptian-hunter", "s3", MAN, {**EGYPT, **HUNT, **dict(bow=C(232, 146, 44, shine=.15))}, acts.hunter(12))
def _(s, b, x):
    """The white cloth of his people with a band of the player's, blue collar and cuffs."""
    egyptian(s, b)
    hunting(s, b, x)


@figure("s3-asian-hunter", "s3", MAN, {**ASIA, **HUNT, **dict(bow=C(214, 120, 36, shine=.15))}, acts.hunter(12))
def _(s, b, x):
    """A tall dark bow, the hair in a high knot."""
    asian(s, b)
    hunting(s, b, x, 13.5)


@figure("s3-amazon-hunter", "s3", WOMAN, {**AMAZON, **HUNT, **dict(hair=C(214, 92, 22, shine=.05))}, acts.hunter(12))
def _(s, b, x):
    """Red hair tied high at the back, short dress and belt."""
    amazon(s, b, hairs="cap", ponytail=False)
    tail(s, b, "hair", [(-.7, 0, .75), (-1.35, 0, 1.1), (-2.0, .1, .75), (-2.3, .15, -.1), (-2.2, .2, -.8)], (1.1, 1.8, 1.9, 1.4, .4))
    headband(s, b, "strap", .52, .7, .4, knot=False)
    belt(s, b, "strap", .16, .6, 1.2)
    hunting(s, b, x, 12.5)
