# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Charcoal burners, alchemists, hunters: trades that one of the two games has and the other has not."""
import acts
from outfits import *


# --- charcoal burners

@figure("s3-egyptian-burner", "s3", MAN, {**EGYPT, **dict(cloth=C(214, 208, 200, vary=.12, grain=(.35, .35, .35)))}, BURNER["s3"])
def _(s, b, x):
    egyptian(s, b, cuffs="leather")
    apron(s, b, "leather", top=.3, low=-3.9, wide=30, bib=30)
    loads(s, b, x)


@figure("s3-asian-burner", "s3", MAN, {**ASIA, **dict(cloth=C(140, 70, 40))}, BURNER["s3"])
def _(s, b, x):
    asian(s, b, cuffs="cloth")
    headband(s, b, "cloth", out=.45, wide=1.2)
    apron(s, b, "leather", top=.3, low=-3.9, wide=34, bib=26)
    loads(s, b, x)


@figure("s3-amazon-burner", "s3", WOMAN, {**AMAZON, **dict(hair=C(44, 34, 44, shine=.12), leather=C(130, 78, 40))}, BURNER["s3"])
def _(s, b, x):
    amazon(s, b, cuffs="leather")
    headband(s, b, "leather", .44, 1.2, .8, knot=False)
    apron(s, b, "leather", top=.3, low=-4.2, wide=34, bib=30)
    loads(s, b, x)


@figure("s4-roman-burner", "s4", MAN4, {**ROME4, **dict(cap=C(112, 72, 50), leather=C(96, 58, 34))}, BURNER["s4"])
def _(s, b, x):
    roman4(s, b, gloves="glove")
    r = b.b["head"]
    s.cap(b.head, b.HEAD, (r * .96, r * .95, r * 1.04), lambda a: 50 - 40 * smooth(60, 130, abs(a)), 1.25, "cap", .2, 7)
    headband(s, b, "vest", high=.62, wide=1.0, out=1.6, knot=False)
    apron(s, b, "leather", top=.3, low=-3.9, wide=40, bib=40)
    ring(s, b, .12, 5.7, 6.2, .75, 1.5, "strap")
    buckle(s, b, .12, 6.7)
    loads(s, b, x, slat=True)


@figure("s4-mayan-burner", "s4", SLIGHT4, {**MAYA, **dict(cloth=C(104, 62, 40))}, BURNER["s4"])
def _(s, b, x):
    mayan4(s, b, tuft=False)
    headband(s, b, "team", high=.45, wide=1.1, out=.8)
    apron(s, b, "cloth", top=.62, low=-3.4, wide=40, bib=30)
    strap(s, b, [(.62, 30, 5.4, 6.0), (.85, 45, 4.0, 5.0), (.98, 75, 2.9, 3.6), (.9, 130, 3.6, 4.6), (.6, 170, 5.0, 5.7), (.25, 178, 5.6, 6.1)], .9, "cloth")
    strap(s, b, [(.62, -30, 5.4, 6.0), (.85, -45, 4.0, 5.0), (.98, -75, 2.9, 3.6), (.9, -130, 3.6, 4.6), (.6, -170, 5.0, 5.7), (.25, -178, 5.6, 6.1)], .9, "cloth")
    loads(s, b, x)


@figure("s4-trojan-burner", "s4", MAN4, {**TROY, **dict(cloth=C(214, 210, 206), apron=C(150, 92, 48))}, BURNER["s4"])
def _(s, b, x):
    trojan4(s, b, gloves="glove")
    r = b.b["head"]
    s.cap(b.head, b.HEAD, (r * .98, r * .98, r * 1.06), lambda a: 52 - 44 * smooth(60, 130, abs(a)), 1.2, "cloth", .3, 5)
    headband(s, b, "blue", high=.60, wide=.9, out=1.5, knot=False)
    apron(s, b, "apron", top=.4, low=-3.4, wide=36, bib=30)
    ring(s, b, .12, 5.7, 6.2, .6, 1.4, "strap")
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
        flask(s, r, tip, "potion", vessel, 1.0 * size)
        if 0 < x["pour"] < 1:
            drops(s, r + tip @ V(0, 0, 2.4), base + V(0, 0, 1.4), "potion", x["pour"])
        puff(s, base + V(0, 0, 1.5), ("fumes", "fumes2", "fumes", "fumes3"), x["puff"], 1.15, 13)


def vials(s, b, k=.05, n=4):
    """Little bottles at the belt."""
    p, R = b.at(max(k, 0))
    gx, gy = b.girth(k)
    for i in range(n):
        a = math.radians((-72, -44, 44, 72)[i % 4])
        q = p + R @ V(math.cos(a) * 6.6 * gx, math.sin(a) * 7.2 * gy, -1.0)
        s.lathe(q, R, [(.1, -2.0), (1.0, -1.7), (1.05, -.2), (.5, .5), (.6, 1.1), (.1, 1.1)], ("potion", "brew", "brim", "gem3")[i % 4], 9)


ALCHEMY = {**GOODS, **dict(cloth=C(70, 62, 130), apron=C(120, 74, 40), beard=C(214, 210, 206, vary=.15))}


@figure("s4-roman-alchemist", "s4", MAN4, {**ROME4, **ALCHEMY, **dict(cloth=C(52, 46, 96), hair=C(178, 174, 172, vary=.2), edge=C(224, 170, 50, shine=.3))}, acts.alchemist(13))
def _(s, b, x):
    """An old man in a long tunic, a violet mantle over the shoulders, laurel on the bald head."""
    face(s, b, brow="hair", nose=1.1)
    hair(s, b, style="ring", thick=.9)
    beard(s, b, "hair", 1.0)
    limbs(s, b, shoes="sandals", sleeve=("team", .85, 1.0))
    robe(s, b, "team", low=-8.6)
    hem(s, b, -8.6, 6.5, 7.1, "edge", .8)
    mantle(s, b, "cloth", -4.2, "edge", 62)
    belt(s, b)
    vials(s, b)
    alchemy(s, b, x)


@figure("s4-viking-alchemist", "s4", {**MAN4, "girth": ((0, 1.04, 1.02), (.3, 1.06, 1.02), (.6, .95, .94), (.8, .88, .90), (1, .88, .88))}, {**VIKING, **ALCHEMY, **dict(cloth=C(52, 92, 72), fur=C(222, 206, 176, vary=.2))}, acts.alchemist(13))
def _(s, b, x):
    """A rune man: pointed cap with fur, long red beard, coat trimmed with fur."""
    face(s, b, brow="hair", nose=1.15)
    hair(s, b, style="bob", thick=1.0)
    cone(s, b, "cloth", 9.5, None, "fur", -2.6)
    limbs(s, b, shoes="boots", sleeve=("team", 1.4, 1.1), cuffs="fur", leggings=("trousers", 1.4, .4))
    robe(s, b, "team", low=-6.4)
    hem(s, b, -6.4, 6.5, 7.1, "fur", 1.1, .8)
    collar(s, b, "fur", wide=.95)
    beard(s, b, "hair", 1.5)
    belt(s, b)
    vials(s, b)
    alchemy(s, b, x)


@figure("s4-mayan-alchemist", "s4", SLIGHT4, {**MAYA, **ALCHEMY, **dict(glass=C(206, 132, 62), cloth=C(38, 150, 140), plume=C(40, 170, 90), plume2=C(30, 110, 180), bone=C(236, 226, 200), paint=C(60, 90, 200))}, acts.alchemist(13))
def _(s, b, x):
    """A healer of the woods: feathers in a golden band, turquoise collar, long white loincloth; his bottles are gourds."""
    mayan4(s, b, tuft=False, kilts="team")
    headband(s, b, "gold", high=.5, wide=1.4, out=.9, knot=False)
    for i, a in enumerate((-62, -31, 0, 31, 62)):
        q = math.radians(a)
        d = lambda k, z: (-.45 * k - .15, math.sin(q) * k, z)
        tail(s, b, ("plume", "plume2", "team", "plume2", "plume")[i], [d(.8, .55), d(1.05, 1.35), d(1.35, 1.75 + .35 * math.cos(q))], (.8, 1.25, .5), .4)
    collar(s, b, "cloth", "gold", wide=1.05)
    for f in (0, 180):  # the cloth before and behind
        rows = []
        for z, k in ((0, 0), (-3.4, .5), (-6.8, 1.0)):
            p = b.pelvis + V(0, 0, z)
            front = max(6.2 * b.girth(0)[0] + .7, max(((leg[1] - b.pelvis)[0] if f == 0 else -(leg[1] - b.pelvis)[0]) for leg in b.legs.values()) * k + 2.0 if k else 0)
            m = 1 if f == 0 else -1
            rows.append([p + V(m * front, w * m, 0) for w in (-2.4, -.8, .8, 2.4)])
        s.grid(np.array(rows), "white", closed=False)
        s.grid(np.array(rows)[::-1], "white", closed=False)
    belt(s, b, "gold", .14, .6, 1.2, None)
    alchemy(s, b, x)


@figure("s4-trojan-alchemist", "s4", MAN4, {**TROY, **ALCHEMY, **dict(cloth=C(52, 92, 176), white=C(238, 234, 226), edge=C(236, 180, 50, shine=.3))}, acts.alchemist(13))
def _(s, b, x):
    """A scholar in white and blue with the cap of Asia Minor, a dark beard."""
    face(s, b, brow="hair")
    hair(s, b, style="short", thick=1.1, ridge=.5)
    cone(s, b, "team", 7.6, "edge", None, 3.4, .30)
    beard(s, b, "hair", .8)
    limbs(s, b, shoes="sandals", sleeve=("white", .8, .95))
    robe(s, b, "white", low=-8.8)
    hem(s, b, -8.8, 6.5, 7.1, "cloth", 1.1)
    strap(s, b, [(.96, 60, 2.8, 3.6), (.86, 38, 3.9, 4.9), (.6, 8, 5.2, 5.9), (.35, -28, 5.6, 6.1), (.12, -70, 5.5, 6.1), (.1, -120, 5.5, 6.1), (.35, -165, 5.6, 6.1), (.65, 160, 5.2, 5.8), (.88, 120, 3.8, 4.8), (.96, 90, 2.8, 3.6)], 4.4, "team")
    belt(s, b)
    alchemy(s, b, x)


# --- hunters

HUNT = dict(bow=C(196, 104, 34, shine=.2), string=C(226, 216, 190, vary=0), shaft=C(222, 176, 100), feather=dict(color="team", vary=0), quiver=C(140, 74, 32, vary=.15), meat=C(170, 44, 30, vary=.2, shine=.12), meatcut=C(226, 110, 96), bone=C(240, 232, 214),
            deer=C(168, 104, 52, vary=.12), antler=C(226, 206, 160), fur=C(196, 140, 72, vary=.2), spot=C(56, 32, 18))


def hunting(s, b, x, size=12.0, **more):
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


@figure("s3-roman-hunter", "s3", MAN, {**ROME, **HUNT, **dict(hat=C(70, 120, 40), plume=C(240, 236, 226))}, acts.hunter(12))
def _(s, b, x):
    """Green felt hat with a white feather, a pelt over the shoulder, boots."""
    roman(s, b, shoes="boots", cuffs="leather")
    p, R = brim(s, b, "hat", 1.7, 6.0, .06, "leather", -12, -.5, .52)
    s.tube([p + R @ V(0, 5.4, 1.0), p + R @ V(-3.4, 6.2, 5.6), p + R @ V(-7.4, 5.6, 8.4)], [(.6, .5), (1.4, .6), (.3, .3)], "plume", 8, 4)
    vest(s, b, "fur", gap=30)
    belt(s, b)
    hunting(s, b, x)


@figure("s3-egyptian-hunter", "s3", MAN, {**EGYPT, **HUNT, **dict(hide=C(246, 226, 160, vary=.08), hair=C(40, 26, 22), bow=C(200, 120, 44, shine=.15), plume=C(240, 240, 236))}, acts.hunter(12))
def _(s, b, x):
    """Black hair with a red band and an upright ostrich feather, a leopard's skin across the chest."""
    face(s, b)
    hair(s, b, style="bob", thick=1.0, ridge=.2)
    headband(s, b, "team", .40, 1.1, .75, knot=True)
    tail(s, b, "plume", [(-.75, .45, .5), (-.95, .55, 1.5), (-1.35, .55, 2.0)], (.7, 1.3, .5), .45)
    limbs(s, b, shoes="bare", cuffs="blue")
    trunk(s, b, CHEST, "skin")
    kilt(s, b, top=.34)
    trunk(s, b, [(.10, 5.5, 6.0), (.3, 5.7, 6.2), (.55, 5.1, 5.8), (.78, 4.4, 5.3), (.95, 3.1, 3.8)], "hide", out=.45, gap=(-88, 14), hem=False)
    spots(s, b, "spot", (.12, .85), 4, 26, None, .8)
    beads(s, b, .30, 5.9, 6.3, ("blue", "band", "red"))
    hunting(s, b, x)


@figure("s3-asian-hunter", "s3", MAN, {**ASIA, **HUNT, **dict(fur=C(142, 92, 50, vary=.2), straw=C(236, 168, 52, vary=.2, grain=(1.2, .3, 1.2)), bow=C(150, 40, 30, shine=.2))}, acts.hunter(12))
def _(s, b, x):
    """A tall lacquered bow, a fur vest, the hair in a high knot with a cloth of the player's."""
    face(s, b)
    hair(s, b, style="crop", thick=.8, ridge=.2)
    topknot(s, b, band="team")
    tail(s, b, "hair", [(-.6, 0, 1.4), (-1.3, 0, 1.2), (-1.7, 0, .2)], (.9, 1.0, .4))
    limbs(s, b, shoes="shoes", leggings=("trousers", 1.7, .15), cuffs="leather")
    trunk(s, b, CHEST, "skin")
    kilt(s, b, top=.24)
    vest(s, b, "fur", low=.06, gap=34, out=.8)
    belt(s, b, "leather", .14)
    hunting(s, b, x, 13.5)


@figure("s3-amazon-hunter", "s3", WOMAN, {**AMAZON, **HUNT, **dict(hide=C(232, 160, 66, vary=.12), hair=C(196, 74, 20), plume=C(40, 160, 70), plume2=C(240, 200, 60), bow=C(120, 66, 34, shine=.15))}, acts.hunter(12))
def _(s, b, x):
    """Red hair with green feathers, a spotted hide over one shoulder."""
    amazon(s, b, cuffs="leather", low=-3.6)
    headband(s, b, "leather", .42, 1.0, .8, knot=False)
    for m in (.25, .7):
        tail(s, b, "plume" if m < .5 else "plume2", [(-.8, m, .6), (-1.0, m * 1.3, 1.5), (-1.5, m * 1.5, 2.1)], (.6, 1.15, .4), .4)
    trunk(s, b, [(.12, 4.4, 4.8), (.42, 3.7, 4.0), (.7, 4.1, 4.6), (.92, 3.0, 3.6)], "hide", out=.6, gap=(-100, 10), hem=False)
    spots(s, b, "spot", (.15, .85), 5, 20, None, -.6)
    belt(s, b, "leather", .16, .6, 1.3)
    hunting(s, b, x, 12.5)
