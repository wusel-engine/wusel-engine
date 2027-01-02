# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The houses that the peoples of Widelands need and the tribes of The Settlers IV do not have: the Empire's for the
Romans, the Barbarians' and the Frisians' for the Vikings, the Amazons' for the Mayans, the Atlanteans' for the Trojans.
Every trade is written once; `wlparts4.py` builds it in the manner of the tribe. Each shows its work in the yard."""
import wlparts4 as parts
from wlparts4 import *
from gems4 import outcrop, rails, truck
from wl4_needs import NEEDS


def build(tribe, kind, frame):
    for k, v in vars(HANDS[tribe]).items():
        setattr(parts.W, k, v)
    own()
    spots()
    globals()[kind](frame)


def is_(*names):
    return W.name in names


def pick(roman=None, viking=None, mayan=None, trojan=None):
    return dict(roman=roman, viking=viking, mayan=mayan, trojan=trojan)[W.name]


# ---- food and drink ----------------------------------------------------------------------------------------------------

def tavern(f):
    """A house with a counter under a striped cloth, jars in it, benches before it."""
    house(f, 8, 2, 60, 66, 42, 28, 0, (1, 20, 32), ((0, 8, 18), (0, 46, 56)))
    spots(takes=(-20, -52), gives=(40, -46), works=(-62, 10))
    if f:
        return
    ground(-48, -40, 4, 66)
    with at(-20, 32):
        for a in (-20, 20):
            B((-6, a, 0), (-6, a, 32), 2)
        awning("cloth", (27, 24, 36), (0, -48, 0), (-35, 0, -7), 8, BRIGHT[:1] + [(1, .95, .85)], (.06, .94), W.wood, 3)
        box(W.stone if not is_("viking") else "pale", (0, -18, 0), (9, 0, 0), (0, 36, 0), (0, 0, 13), 1, .4, tint=W.tints[1])
        planks(W.plank, (-2, -20, 13), (0, 40, 0), (13, 0, 0), 2, 2, WOODS)
        for i in range(4):
            jar(W.pot, 4, -13 + i * 8.6, 3, 8 + i % 2 * 2, z=15, handles=i % 2 == 0)
    table(-38, -14, 90, 26, 11, 10)
    mugs(-38, -9, 90, 22, 12, 3)
    settle_(-38, -24, 90, 24)
    cask(W.plank, W.iron, -12, -14, 7, 16)
    cask(W.plank, W.iron, 0, -22, 6, 13)
    sign(4, -8, "mug", 38, 0)
    pipe(48, 50, 40, 34)
    stones((60, -6, 6), (-44, 62, 6))
    meadow((-50, 40), (62, 8), (-16, -36))


def inn(f):
    """Two wings round a yard with a long table, and a sign with a bed."""
    house(f, 8, 26, 62, 88, 46, 30, pick(0, 2, 2, 2), (0, 32, 44), ((0, 8, 18), (0, 48, 58)))
    house(f, 20, -34, 58, 22, 34, 22, pick(2, 1, 0, 0), None, ((0, 10, 20), (0, 34, 44), (1, 14, 24)), False)
    spots((24, 20), takes=(-24, -40), gives=(4, -52), works=(-60, 20))
    if f:
        return
    ground(-46, -30, 14, 84)
    table(-22, 6, 0, 34, 12, 11)
    mugs(-22, 6, 0, 30, 13, 4)
    loaves(-15, 6, 13, 3)
    settle_(-31, 6, 0, 32)
    settle_(-4, 6, 0, 32)
    sign(-8, 34, "bed", 42)
    cask(W.plank, W.iron, 0, 76, 7, 16)
    cask(W.plank, W.iron, -12, 82, 6, 13)
    pipe(50, 70, 44, 38)
    stones((14, -36, 7), (-42, 78, 6))
    meadow((-44, 30), (10, -38), (60, -36), (-30, -28))


def big_inn(f):
    """A hall with a smaller one across, casks on their sides, long tables."""
    house(f, 4, 10, 70, 104, 48, 38, 2, (0, 52, 66), ((0, 14, 26), (0, 78, 88), (1, 12, 22), (1, 44, 54)))
    house(f, 20, -36, 60, 8, 32, 22, 0, None, ((0, 14, 26), (1, 15, 25)), False)
    spots((30, 30), takes=(-30, -44), gives=(4, -52), works=(-66, 30))
    if f:
        return
    ground(-54, -34, 8, 100)
    for y in (-8, 76):
        table(-32, y, 0, 36, 12, 11)
        mugs(-32, y, 0, 30, 13, 4)
        settle_(-41, y, 0, 34)
        settle_(-14, y, 0, 34)
    tun(6, -14, 9, 20, W.plank, W.iron, 90, rest=W.wood)
    tun(6, -34, 8, 18, W.plank, W.iron, 90, rest=W.wood)
    sign(-10, 24, "mug", 44)
    for y in (32, 56):
        dragon((-6, y, 0), 180, .8)
    pipe(56, 84, 46, 44)
    stones((66, 0, 7), (-44, 98, 7))
    meadow((-50, 34), (64, -30), (-50, 60))


def smokery(f):
    """An oven that smokes, fish and hams on poles."""
    house(f, 14, 18, 60, 74, 38, 26, pick(1, 1, 0, 0), (0, 30, 42), ((1, 17, 27),))
    spots((20, 18), takes=(-16, -54), gives=(44, -36), works=(-62, 24))
    if f:
        return
    ground(-50, -42, 12, 70)
    oven(-30, 52, 13, 15, 215)
    fish_rack((-44, 22), (-16, -6), 34, 5, 2, True)
    fish_rack((2, -34), (36, -34), 34, 6, 2)
    logs("bark", "cut", (36, -4, 0), (0, -18, 0), (7, 0, 0), (0, 0, 6), 4, 3, 3.2, WOODS)
    with at(-34, -24):
        basket("cut", W.dark, 0, 0, 7, 7)
        for i in range(6):
            fish_(-5 + i % 3, -4 + i * 1.6, 7 + i % 2, 8)
    pipe(48, 58, 36, 32)
    stones((62, 10, 6), (-46, 66, 6))
    meadow((-48, 8), (10, -20), (64, 20))


def cook(f):
    """A big kettle under a roof, roots in baskets, bowls on a table."""
    house(f, 16, 24, 62, 76, 38, 26, 1, (0, 30, 42), ((1, 17, 27),))
    spots((20, 20), takes=(-20, -52), gives=(44, -36), works=(-62, 16))
    bower(-46, 2, -8, 40, 36, 18, f)
    if f:
        return
    ground(-54, -40, 14, 72)
    kettle(-27, 21, 12, "must")
    table(8, -14, 90, 32, 12, 11)
    for i in range(4):
        jar(W.pot, -4 + i * 8, -8, 3, 6, z=13, handles=False)
    for x, y in ((-30, -22), (-14, -32)):
        full(x, y, 7, [(.7, .4, .22), (.85, .55, .3)], 2.6, 12)
    logs("bark", "cut", (-46, 48, 0), (0, 18, 0), (7, 0, 0), (0, 0, 6), 3, 2, 3, WOODS)
    stones((62, 14, 7), (-50, -30, 6))
    meadow((-52, 30), (36, -4), (4, -36))


def second_bakery(f):
    """A bakehouse with a round oven; loaves and honey on a table."""
    house(f, 12, 4, 62, 68, 40, 28, 0, (0, 18, 30), ((1, 8, 18), (1, 32, 42)))
    spots(takes=(-16, -52), gives=(-52, -38), works=(-62, 30))
    if f:
        return
    ground(-50, -40, 10, 66)
    oven(-20, 12, 16, 15, 215)
    table(20, -28, 90, 38, 13, 11)
    loaves(20, -22, 13, 6, (1, 1))
    for i in range(6):
        loaves(6 + i * 5.6, -22 + r(-3, 3), 13, 1)
    jar("clay", 34, -20, 3.4, 8, z=13, handles=False, tint=(1.3, 1, .4))
    beehive(-38, 46, 0, 1.1)
    for x, y in ((-40, -18), (-28, -30)):
        sack(x, y, 7, tint=(1.1, 1.05, .9))
    logs("bark", "cut", (-46, 56, 0), (22, 0, 0), (0, 7, 0), (0, 0, 6), 3, 2, 3, WOODS)
    pipe(50, 52, 38, 36)
    stones((60, -4, 6),)
    meadow((-48, 26), (60, 4), (-10, -38))


def second_brewery(f):
    """A kettle over the fire, tubs and casks."""
    house(f, 10, 6, 62, 72, 42, 29, pick(1, 2, 0, 1), (0, 14, 26), ((1, 20, 30),))
    spots(takes=(-20, -54), gives=(44, -44), works=(-62, 24))
    roof(-22, 2, 12, 40, 27, 37, f)
    if f:
        return
    ground(-54, -44, 8, 70)
    kettle(-34, -4, 13, "must" if is_("mayan") else "liquor")
    vat(-4, 20, 10, 13, W.plank, W.iron, fill="must" if is_("mayan") else "liquor")
    for x, y in ((18, -14), (34, -16), (26, -28)):
        cask(W.plank, W.iron, x, y, 7, 16)
    if is_("mayan"):
        full(-38, 42, 8, [(.95, .5, .1), (.75, .2, .1)], 2.6, 14)
        full(-24, 54, 7, [(.42, .2, .1)], 1.8, 20)
    else:
        for i in range(3):
            beehive(-40, 30 + i * 16)
    pipe(50, 54, 40, 36)
    stones((62, -4, 7), (-46, 66, 6))
    meadow((-50, 20), (-8, -36), (64, 10))


# ---- cloth ---------------------------------------------------------------------------------------------------------------

def weaving_mill(f):
    """A loom with half a cloth, yarn in baskets, dyed cloths on a pole."""
    house(f, 10, 2, 62, 74, 42, 29, pick(0, 0, 1, 1), (1, 20, 32), ((0, 8, 18),))
    roof(-26, 4, 12, 52, 38, 44, f)
    spots(takes=(-16, -52), gives=(44, -42), works=(-62, 26))
    if f:
        return
    ground(-50, -40, 8, 70)
    color = pick((1, .15, .12), (.25, .4, 1), (1, .75, .4), (.35, .45, 1))
    loom(-20, 28, 0, color, 32)
    settle_(-36, 28, 0, 16)
    if is_("mayan"):                         # ropes and nets
        hanks((-46, -20), (-10, -34), 30, [(1, .85, .5), (.9, .7, .4)], 7, 16)
        coil(-40, 50)
        coil(-26, 62, 0, 6, 3)
        coil(8, -14, 0, 7, 4)
    else:
        line((-46, -14), (-8, -34), 32, BRIGHT, 4, 19)
        yarns(-40, 56)
        yarns(-26, 64, BRIGHT[2:], 6)
        vat(8, -16, 8, 9, W.plank, W.iron, fill="liquor")
    stones((62, -2, 6), (-48, 2, 6))
    meadow((-50, 42), (38, -6), (-4, -38))


def tailor(f):
    """Clothes on figures of wood, bales of cloth on a table under an awning."""
    house(f, 12, 4, 60, 66, 42, 28, pick(0, 2, 2, 0), (0, 12, 24), ((1, 8, 18), (1, 30, 40)))
    spots(takes=(-16, -50), gives=(-52, -38), works=(-62, 30))
    if f:
        return
    ground(-48, -40, 10, 64)
    with at(-18, 14):
        for a in (-16, 16):
            B((-6, a, 0), (-6, a, 32), 2)
        awning("cloth", (29, 20, 38), (0, -40, 0), (-37, 0, -9), 7, [BRIGHT[2], BRIGHT[4]], (.08, .92), W.wood, 3)
    table(-16, 14, 0, 32, 13, 12)
    for i, c in enumerate(BRIGHT[:4]):
        tube("cloth", ((-15, 3 + i * 7, 16), (-4, 3 + i * 7, 16)), 2.7, 10, tint=c)
    for x, y, c in ((-36, -14, (1, .2, .15)), (-20, -26, (.25, .45, 1)), (-42, 42, (.3, .8, .4))):
        with at(x, y):
            B((0, 0, 0), (0, 0, 30), 1.4)
            lathe("cloth", [(7.4, 6), (5, 18), (5.8, 25), (2.2, 29), (.1, 29.4)], 20, tint=c)
            tube("brass", [polar(w * 24, 5.3, 17) for w in range(16)], .8, 5, wobble=0)
            rock(W.wood, (0, 0, 32), (2.6, 2.6, 3), 1, .02)
    line((16, -26), (52, -26), 30, BRIGHT, 4, 18)
    stones((62, 0, 6), (-44, 60, 6))
    meadow((-46, 14), (6, -36), (62, 30))


def sewing_room(f):
    """Hides and linen on lines before a low house, a table with shears."""
    house(f, 16, 10, 62, 72, 38, 26, 1, (0, 20, 32), ((0, 44, 54), (1, 17, 27)))
    spots(takes=(-16, -50), gives=(46, -36), works=(-62, 30))
    if f:
        return
    ground(-48, -40, 14, 70)
    bench(-22, 16, 0, W.wood)
    line((-44, -6), (-10, -32), 32, [(1, .95, .85), (.85, .8, .7), (.6, .75, 1)], 4, 20)
    hung((12, -30), (50, -30), 31, 4, W.wood)
    yarns(-36, 44, [(1, .95, .85), (1, .3, .2)])
    roll(-20, 54, 0, 40, 4, 18, "cloth", (.3, .45, 1))
    roll(-14, 60, 0, 40, 4, 18, "cloth", (1, .95, .85))
    stones((62, 4, 6), (-42, 62, 6))
    meadow((-48, 22), (4, -20), (62, 22))


def gold_spinner(f):
    """Golden yarn in the sun, a spinning wheel."""
    house(f, 12, 4, 62, 68, 44, 28, 2, (0, 12, 24), ((1, 9, 19), (1, 31, 41)))
    spots(takes=(-18, -50), gives=(46, -40), works=(-62, 28))
    if f:
        return
    ground(-50, -40, 10, 66)
    with at(-24, 20):
        wheel(W.wood, "brass", (0, 0, 15), (1, 0, 0), 12, 1.6, 8, 1.4)
        B((-4, 0, 0), (0, 0, 15), 1.4)
        B((5, 0, 0), (0, 0, 15), 1.4)
        B((0, -12, 5), (0, -28, 9), 2)
        B((0, -27, 0), (0, -27, 17), 1.4)
        lathe("gilt", [(.8, 17), (2.8, 20), (2.8, 24), (.8, 27)], 12)
        tube("gilt", ((0, -27, 20), (0, -3, 27)), .6, 4, wobble=0)
    settle_(-36, 6, 0, 14)
    hanks((-44, -14), (-6, -34), 32, ["gilt"], 7, 18)
    hanks((16, -28), (50, -28), 30, ["gilt"], 6, 17)
    table(-30, 50, 0, 24, 11, 11)
    for i in range(3):
        box("gilt", (-28, 41 + i * 7, 13), (8, 0, 0), (0, 5, 0), (0, 0, 3), .8, .1)
    stones((62, 0, 6), (-46, 64, 6))
    meadow((-48, 34), (6, -26), (62, 26))


def spider_farm(f):
    """Frames with webs and big spiders in them, silk in baskets."""
    house(f, 16, 12, 62, 72, 40, 26, 1, (0, 26, 38), ((1, 17, 27),))
    spots(takes=(-20, -52), gives=(46, -38), works=(-62, 30))
    if f:
        return
    ground(-50, -42, 14, 70)
    for x, y, turn in ((-34, 30, 0), (-28, -12, 20), (24, -24, 90)):
        with at(x, y, 0, turn):
            for e in (-15, 15):
                B((0, e, 0), (0, e, 38), 2)
            for z in (6, 37):
                B((0, -17, z), (0, 17, z), 1.7)
            c = V((-1.5, 0, 21.5))
            ends = [V((-1.5, 14 * max(-1, min(1, 1.35 * math.cos(w * math.pi / 5))), 21.5 + 14 * max(-1, min(1, 1.35 * math.sin(w * math.pi / 5))))) for w in range(10)]
            for p in ends:
                tube("wool", (c, p), .42, 4, wobble=0)
            for k in (.25, .45, .65, .85):
                tube("wool", [c.lerp(ends[w % 10], k * (.94 if w % 2 else 1)) for w in range(11)], .38, 4, wobble=0)
            s = V((-4, 3, 25))
            rock("dark", s, (2.6, 3.4, 4), 1, .03, tint=(1.5, .9, .8))
            rock("dark", s - UP * 5, (1.9, 2.2, 2.2), 1, .03, tint=(1.5, .9, .8))
            for e in (-1, 1):
                for i in range(4):
                    q = s + V((0, e * 1.8, -3.4 + i * 1))
                    tube("dark", (q, q + V((-2, e * 4, 2.4 * (i - 1))), q + V((1.6, e * 7, 4.2 * (i - 1.5)))), [.75, .6, .35], 4, wobble=0)
    yarns(-32, 56, [(1.1, 1.1, 1.15)])
    yarns(4, -32, [(1.1, 1.1, 1.15)], 6)
    bush(-46, 10, 6)
    stones((62, 4, 6), (-44, 64, 6))
    meadow((-46, -30), (56, -14), (62, 28))


# ---- fields, woods and animals ----------------------------------------------------------------------------------------------

def sheep_farm(f):
    """A barn and a pen with sheep, wool in baskets."""
    house(f, 18, 30, 66, 94, 38, 30, pick(1, 1, 1, 1), (0, 20, 40), ((1, 18, 28),))
    spots((22, 24), takes=(-36, -44), gives=(-56, 62), works=(-70, 20))
    ring = ((-50, 34), (-50, -32), (52, -32), (52, 22))
    if f:
        fence(ring, 14)
        return
    poly("leaf", [(-49, 30, .4), (-49, -31, .4), (51, -31, .4), (51, 24, .4)], tint=(.9, .9, .7))
    fence(ring, 14)
    for x, y, w, h in ((-32, 12, 200, None), (-18, -14, 150, None), (10, -12, 340, None), (34, -16, 215, (1, .95, .9)), (-36, -18, 60, None), (14, 10, 190, None), (36, 8, 120, None)):
        sheep(x, y, w, 1.05, *([h] if h else []))
    yarns(-16, 56, [(1.1, 1.05, 1)], 8)
    yarns(-30, 66, [(1.1, 1.05, 1)], 7)
    with at(-10, 22):
        box(W.plank, (-10, -3, 2), (20, 0, 0), (0, 7, 0), (0, 0, 4), .8, .3, tint=(.8, .6, .5))
        heap("straw", 0, 0, 4, 3, 2, 30, 5, None, stretch=(2, .8))
    stones((60, 24, 7), (-44, 74, 6))
    meadow((-46, 2), (20, -28), (-10, -28), (46, -4))


def gamekeeper(f):
    """A hut at a fenced meadow with deer."""
    house(f, 20, 34, 62, 86, 36, 26, pick(1, 1, 1, 1), (0, 22, 34), ((1, 15, 25),))
    spots((22, 24), takes=(-30, -46), gives=(-54, 62), works=(-68, 20))
    ring = ((-46, 36), (-46, -34), (54, -34), (54, 26))
    if f:
        fence(ring, 15)
        return
    fence(ring, 15)
    poly("leaf", [(-45, 32, .4), (-45, -33, .4), (53, -33, .4), (53, 28, .4)], tint=(.9, .95, .7))
    deer(-20, 6, 200, 1.25)
    deer(18, -10, 320, 1.15, False)
    deer(-22, -18, 120, .8, False)
    tree(38, 4, 34, 15, 110)
    bush(-34, 24, 6)
    with at(0, 18):
        box(W.plank, (-10, -3, 2), (20, 0, 0), (0, 7, 0), (0, 0, 4), .8, .3, tint=(.8, .6, .5))
        heap("straw", 0, 0, 4, 3, 2, 30, 5, None, stretch=(2, .8))
    antlers(40, 24, 44, 1)
    full(-16, 60, 7, [(.5, .3, .15), (.7, .45, .2)], 2, 14)
    stones((60, 28, 6), (-42, 50, 6))
    meadow((-40, -8), (6, -28), (46, -26), (-8, -4), (28, -28))


def fish_breeder(f):
    """Two ponds with fish in rims of stone, a net on poles."""
    house(f, 24, 30, 66, 84, 38, 26, pick(0, 2, 0, 0), (0, 20, 32), ((1, 15, 25),))
    spots((20, 22), takes=(-30, -50), gives=(56, -32), works=(-68, 14))
    if f:
        return
    ground(-54, -46, 20, 80)
    pond(-50, -6, -4, 42, 5)
    pond(-4, -42, 42, -4, 5)
    for p in ((2, 6), (18, 6)):
        B((*p, 0), (*p, 36), 1.8)
    B((0, 6, 35), (20, 6, 35), 1.5)
    for i in range(6):                        # the net
        tube("rope", ((3 + i * 2.6, 5, 34), (4 + i * 2.2, 3.6, 24), (3 + i * 2.6, 5, 13)), .5, 4, wobble=0)
        tube("rope", ((2, 5, 31 - i * 3.3), (10, 3.8, 29 - i * 3.3), (18, 5, 31 - i * 3.3)), .5, 4, wobble=0)
    with at(-22, 58):
        basket("cut", W.dark, 0, 0, 7, 7)
        for i in range(5):
            fish_(-5 + i % 3, -4 + i * 1.8, 7 + i % 2, 8)
    reeds(-46, 30, -38, 40, 20, 18)
    stones((-52, 50, 6), (50, -10, 6))
    meadow((-52, 20), (46, -30), (-20, -14))


def beekeeper(f):
    """Skeps on a bench among flowers."""
    house(f, 18, 18, 62, 72, 38, 26, 1, (0, 24, 36), ((1, 16, 26),))
    spots((18, 16), takes=(-20, -52), gives=(50, -34), works=(-62, 28))
    if f:
        return
    ground(-48, -40, 16, 70)
    planks(W.plank, (-40, 50, 8), (0, -54, 0), (12, 0, 0), 2, 2, WOODS)
    for y in (46, 24, 0):
        B((-34, y, 0), (-34, y, 8), 2)
    for i in range(3):
        beehive(-34, 42 - i * 19, 10, 1.1)
    for x, y in ((-26, -24), (-6, -30), (16, -18)):
        beehive(x, y, 0, 1.15)
    table(38, -14, 90, 22, 11, 10)
    for i in range(3):
        jar("clay", 31 + i * 7, -8, 2.8, 7, z=12, handles=False, tint=(1.3, 1, .4))
    pts = [(r(-46, 30), r(-38, 58), r(3, 6)) for _ in range(160)]
    pts = [p for p in pts if p[0] < -14 or p[1] < 2]
    for p in pts:
        blade("leaf", (p[0], p[1], 0), (r(-1, 1), r(-1, 1), p[2]), 1, (-.6, -.6, .4))
    leaves("fruit", pts, 2.5, [(1, .3, .6), (1, .85, .25), (.6, .45, 1), (1.1, 1.1, 1.1)])
    stones((62, 10, 6), (-44, 64, 6))
    meadow((-46, 12), (4, -36), (62, 30), (-14, 56))


def berry_farm(f):
    """Rows of bushes with berries of all colours."""
    house(f, 26, 32, 64, 82, 36, 24, 1, (0, 20, 32), ((1, 13, 23),))
    spots((18, 20), takes=(-22, -52), gives=(-16, 74), works=(-66, 16))
    if f:
        return
    ground(-52, -46, 22, 78)
    for i, c in enumerate(("red", "blue", "orange", "black")):
        for k in range(4):
            x, y = -44 + i * 21, 42 - k * 20 - i * 7
            bush(x, y, 8.4, BERRIES[c], 0, 30, 12)
    for k in range(3):
        bush(42, -2 - k * 17, 8, BERRIES["red"], 0, 30, 12)
    full(-20, 62, 7, [BERRIES["red"]], 1.7, 22)
    full(-4, 62, 6, [BERRIES["blue"]], 1.7, 18)
    stones((-48, 58, 6), (60, 20, 6))
    meadow((-52, 10), (52, -30), (10, 30))


def collector(f):
    """A low hut, baskets with mushrooms and berries, a basket for the back."""
    house(f, 14, 10, 58, 64, 34, 26, 1, (0, 22, 34), ((1, 16, 26),))
    spots((16, 14), takes=(-20, -50), gives=(44, -36), works=(-58, 24))
    if f:
        return
    ground(-44, -38, 12, 62)
    full(-28, 24, 8, [(1, .1, .1), (.25, .3, .95)], 1.8, 22)
    full(-20, 2, 7, [(.25, .3, .95)], 1.8, 20)
    for x, y in ((-34, -10), (0, -18)):
        basket("cut", W.dark, x, y, 8, 8)
        for i in range(8):
            p = polar(i * 137.5, 5.4 * math.sqrt((i + .5) / 8))
            lathe_at(x + p.x, y + p.y, 8, 2.8, rnd.choice([(1, .35, .2), (.9, .65, .4), (1, .9, .75)]))
    for _ in range(7):                        # and some that still grow
        lathe_at(r(-42, -4), r(-36, -22), 0, r(2.4, 3.8), rnd.choice([(1, .2, .12), (.9, .65, .4)]))
    table(-30, 46, 0, 24, 11, 10)
    mugs(-30, 46, 0, 20, 12, 3)
    hanks((16, -24), (44, -24), 28, [(.5, .8, .35), (.8, .7, .3)], 5, 12)
    stones((58, 0, 7), (-40, 58, 6))
    meadow((-44, 12), (-12, -34), (58, 26), (-8, 54))


def lathe_at(x, y, z, s, tint):
    """A mushroom."""
    with at(x, y, z):
        lathe("wool", [(s * .36, 0), (s * .3, s)], 8, vary=.1)
        lathe("fruit", [(s, s * .9), (s * .86, s * 1.4), (s * .4, s * 1.75), (.1, s * 1.8)], 12, tint=tint, vary=.1)


def reed_yard(f):
    """A pool with reed, sheaves that dry."""
    house(f, 20, 20, 62, 76, 36, 26, 0, (0, 24, 36), ((1, 15, 25),))
    spots((20, 18), takes=(-16, -54), gives=(52, -36), works=(-66, 20))
    if f:
        return
    ground(-54, -44, 18, 74)
    pond(-54, -20, -10, 36, 0, 1, False)
    reeds(-50, -6, -18, 32, 130, 30)
    for x, y in ((-36, 52), (-22, 60), (-8, 48), (4, -30), (16, -22), (28, -32), (40, -20)):
        sheaf(x, y, r(24, 28), 4.4)
    B((-46, 58, 0), (-46, 58, 22), 1.7)
    logs("straw", "straw", (-2, 10, 0), (0, 26, 0), (8, 0, 0), (0, 0, 7), 2, 2, 3.8)
    stones((-52, -26, 6), (62, 10, 6), (-12, -24, 5))
    meadow((-20, -34), (54, 2), (-50, 46))


def liana_cutter(f):
    """A hut under a tree from which lianas hang, ropes rolled up."""
    house(f, 20, 26, 60, 72, 34, 24, 1, (0, 17, 29), ((1, 14, 24),))
    spots((18, 18), takes=(-10, -50), gives=(46, -32), works=(-62, 20))
    if f:
        return
    ground(-48, -40, 18, 70)
    tree(-26, 16, 62, 26, 210, LEAFY, 5, 12)
    coil(8, -8, 0, 8, 4, (.7, 1, .5))
    coil(22, -20, 0, 7, 3, (.7, 1, .5))
    coil(-24, 58, 0, 7, 3)
    hanks((-34, -16), (-6, -34), 28, [(.5, .9, .35), (.75, .85, .4)], 6, 17)
    ladder(-10, 8, 46, 180, .2)
    tool((40, -6, 0), (34, 4, 20), "hammer")
    stones((60, 10, 7), (-44, 44, 6))
    meadow((-44, -8), (8, -34), (60, 28), (-36, 2))


def rare_tree_cutter(f):
    """Trunks of dark and red wood, a block with an axe, a saw horse."""
    house(f, 18, 20, 60, 72, 36, 25, 1, (0, 20, 32), ((1, 15, 25),))
    spots((18, 18), takes=(-10, -52), gives=(50, -34), works=(-62, 28))
    if f:
        return
    ground(-50, -40, 16, 70)
    logs("bark", "cut", (-42, 6, 0), (0, 40, 0), (8, 0, 0), (0, 0, 7), 4, 3, 3.9, [(.45, .32, .35), (.38, .25, .3)])
    logs("bark", "cut", (-2, -30, 0), (38, 0, 0), (0, 8, 0), (0, 0, 7), 3, 2, 3.9, [(1.3, .55, .35), (1.5, .65, .4)])
    with at(-26, -18):
        tube("bark", ((0, 0, 0), (0, 0, 11)), 7, 12, "cut")
        axe((7, 3, 30), (1, 0, 13), .9, False)
    for i in range(14):
        rock("cut", (-26 + r(-14, 12), -18 + r(-12, 10), .8), (r(1.4, 2.6), 1.2, .8), .6, .2)
    tree(-38, 62, 34, 13, 90)
    stones((60, 8, 6), (-46, -28, 6))
    meadow((-48, -6), (46, -12), (4, 56))


def rare_trees(f):
    """Beds with young trees, a full-grown one, tools."""
    house(f, 26, 34, 64, 80, 34, 24, 1, (0, 17, 29), ((1, 13, 23),))
    spots((18, 20), takes=(-26, -52), gives=(-20, 74), works=(-68, 14))
    if f:
        return
    ground(-54, -46, 22, 76)
    kinds = [LEAFY, [(1.2, .8, .4), (1, .6, .3)], [(.6, .8, 1), (.5, .7, .8)]]
    for i, (x0, y0, x1, y1) in enumerate(((-52, 2, -24, 48), (-18, -10, 10, 28), (-14, -46, 44, -20))):
        bed(x0, y0, x1, y1, 2 if i < 2 else 4, 14 if i < 2 else 12, lambda x, y: sprout(x, y, 3, r(7, 11), kinds[i], 12))
    tree(48, 4, 40, 15, 110, kinds[0])
    tree(-36, 62, 32, 12, 80, kinds[1])
    tool((18, 24, 24), (14, 20, 3))
    jar(W.pot, -18, 44, 5, 11)
    stones((-50, -6, 6), (62, 24, 6))
    meadow((-52, -30), (20, 8), (54, -26))


def gardening_centre(f):
    """Plants in pots on steps, beds, a roof of lattice."""
    house(f, 20, 24, 64, 80, 38, 26, 2, (0, 22, 34), ((1, 16, 26),))
    spots((20, 20), takes=(-26, -52), gives=(56, -34), works=(-66, 20))
    if f:
        return
    ground(-54, -46, 18, 78)
    for k in range(3):                        # shelves like stairs
        planks(W.plank, (-28 + k * 9, 52, 5 + k * 8), (0, -48, 0), (8, 0, 0), 1, 2, WOODS)
        for y in (48, 8):
            B((-24 + k * 9, y, 0), (-24 + k * 9, y, 5 + k * 8), 1.7)
        for i in range(4):
            x, y = -24 + k * 9, 46 - i * 11
            jar(W.pot, x, y, 3.6, 6, z=7 + k * 8, handles=False, neck=.9)
            sprout(x, y, 12 + k * 8, 6, LEAFY, 10)
    bed(-52, -40, -20, -12, 3, 9, lambda x, y: bush(x, y, 4, rnd.choice(list(BERRIES.values())), 2, 12, 5))
    bed(-10, -44, 42, -18, 5, 9, lambda x, y: sprout(x, y, 3, 6, LEAFY, 9))
    for x, y in ((8, -6), (24, 4), (40, 2)):
        jar(W.pot, x, y, 5, 9, handles=False, neck=.9)
        bush(x, y, 6, None, 7, 24)
    tool((52, -6, 26), (50, -12, 4))
    stones((-50, 62, 6), (62, 6, 6))
    meadow((-52, 10), (-14, -10), (54, 16))


def second_crop(f):
    """A farm with a field of roots: cassava for the Mayans, black roots for the Trojans."""
    house(f, 20, 30, 66, 90, 40, 28, pick(1, 1, 1, 1), (0, 22, 34), ((1, 17, 27),))
    spots((22, 22), takes=(-30, -54), gives=(-20, 80), works=(-70, 16))
    if f:
        return
    ground(-56, -48, 18, 84)
    if is_("mayan"):
        plant = lambda x, y: palmlet(x, y, 15)
        colors = [(.7, .4, .22), (.9, .6, .35)]
    else:
        plant = lambda x, y: (leaves("leaf", [(x + r(-4, 4), y + r(-4, 4), r(4, 11)) for _ in range(13)], 3.8, [(.5, .6, .45), (.8, .6, .8), (.9, 1, .8)]), rock("fruit", (x, y, 3.4), (2.4, 2.4, 2.4), 1, .1, tint=(.2, .13, .2)))
        colors = [(.22, .14, .22), (.32, .2, .28)]
    bed(-56, -14, 4, 42, 4, 12, plant)
    bed(-16, -48, 54, -20, 5, 12, plant)
    full(-26, 60, 8, colors, 2.8, 14)
    full(-8, 58, 7, colors, 2.8, 12)
    tool((20, 2, 26), (14, -4, 3))
    sack(40, 10, 7)
    sack(50, 2, 6.4)
    stones((-52, 56, 7), (66, 14, 6))
    meadow((-40, -30), (60, -30), (8, 16), (-56, 48))


def palmlet(x, y, s):
    """A stem with leaves like hands."""
    tube("vine", ((x, y, 2), (x, y, s)), .9, 5, tint=(1.2, .9, .7))
    for i in range(6):
        o = polar(i * 60 + r(-15, 15))
        c = V((x, y, s * r(.7, 1.1))) + o * s * .32
        for e in (-50, -18, 18, 50):
            d = Matrix.Rotation(math.radians(e), 3, "Z") @ o
            blade("leaf", c, d * s * .34 - UP * 1.4, 2, UP, .2, tint=rnd.choice(LEAFY))


def drink_farm(f):
    """Cocoa trees whose fruit hangs at the trunk, beans that dry."""
    house(f, 22, 32, 64, 82, 38, 26, 2, (0, 19, 31), ((1, 15, 25),))
    spots((20, 22), takes=(-26, -52), gives=(-16, 76), works=(-68, 16))
    if f:
        return
    ground(-54, -46, 20, 78)
    pods = [(1, .5, .08), (.9, .25, .08), (1, .7, .1)]
    for x, y in ((-42, 34), (-42, 2), (-18, -32), (16, -36), (46, -16)):
        tree(x, y, r(28, 33), 14, 100, LEAFY, 3.4, 0, pods)
    planks(W.plank, (-24, 24, 7), (0, -30, 0), (26, 0, 0), 5, 1.4, WOODS)
    for p in ((-22, 22), (-22, -4), (0, 22), (0, -4)):
        B((*p, 0), (*p, 7), 1.5)
    heap("mud", -11, 9, 10, 1.8, 1.5, 110, 8.4, [(.9, .55, .4), (1.1, .7, .5)], stretch=(1, 1.2))
    full(-18, 54, 8, pods, 2.8, 13)
    full(4, -10, 7, pods, 2.8, 12)
    stones((-50, 56, 6), (62, 20, 6))
    meadow((-52, 18), (0, -40), (32, 0), (-36, -18))


# ---- earth, fire and stone ----------------------------------------------------------------------------------------------------

def lime_kiln(f):
    """A tall kiln with a fire below, white lime beside it."""
    house(f, 26, 26, 66, 80, 38, 26, 1, (0, 22, 34), ((1, 14, 24),))
    spots((18, 18), takes=(-16, -54), gives=(54, -34), works=(-66, 20))
    if f:
        drum(W.stone, 24, 23, 0, 12, 6.6, 9, 5, None, W.tints)
        return
    ground(-52, -44, 20, 76)
    with at(-12, 14):
        drum(W.stone, 24, 17, 0, 40, 6.6, 9, 5, lambda w, z: abs(w - 215) < 21 and z < 14, W.tints)
        lathe("dark", [(20, 0), (17, 18), (14, 36), (.1, 36)], 22, vary=0)
        fire("ember", polar(215) * 20, polar(215), 15, 14, 26)
        heap("coal", 0, 0, 12, 5, 3, 46, 37, [(1, .8, .7), (2, 1.9, 1.8)])
        smoke((0, 0, 45))
    ladder(-10, 42, 40, 270, .3)
    heap("marble", 22, -26, 15, 9, 3, 90, 0, [(1.1, 1.1, 1.1), (1, .98, .92)])
    heap("coal", -40, 50, 11, 7, 3, 50)
    barrow(-36, -16, 30, "marble")
    for x, y in ((46, -6), (54, 4)):
        sack(x, y, 6.6, tint=(1.15, 1.12, 1.05))
    stones((62, 16, 6), (-48, 34, 6))
    meadow((-50, 0), (-10, -32), (46, -32))


def clay_pit(f):
    """A hole in the ground with water at the bottom, a barrow, lumps of clay under a roof."""
    house(f, 24, 30, 64, 82, 36, 25, 0, (0, 20, 32), ((1, 14, 24),))
    spots((18, 18), takes=(-14, -56), gives=(56, -32), works=(-68, 14))
    if f:
        return
    ground(-56, -48, 20, 78)
    with at(-22, 2):
        rim = [(28 * r(.9, 1.08) * math.cos(w * .2618), 26 * r(.9, 1.08) * math.sin(w * .2618)) for w in range(24)]
        poly("mud", [(x, y, .8) for x, y in rim], tint=(.5, .42, .36))
        poly("mud", [(x * .74 + 3, y * .74 + 3, 1) for x, y in rim], tint=(.34, .28, .25))
        poly("water", [(x * .5 + 5, y * .5 + 4, 1.2) for x, y in rim], tint=(.9, .75, .6))
        for i, (x, y) in enumerate(rim):
            rock("mud", (x * 1.06, y * 1.06, 2), (r(3.6, 5.4), r(3.4, 5), r(2.6, 4.6)), .8, .35, tint=rnd.choice([(1, 1, 1), (1.3, 1, .85), (.85, .8, .75)]))
    ladder(-30, -8, 20, 0, .6)
    tool((-48, 30, 26), (-46, 26, 3))
    barrow(18, -26, 20, "clay")
    for i in range(3):
        for k in range(3):
            box("clay", (-26 + i * 9, 46 + k * 8, 0), (8, 0, 0), (0, 7, 0), (0, 0, 6), 1.4, .6, tint=rnd.choice([(.8, .8, .8), (1, .9, .85)]))
    box("clay", (-20, 50, 6), (8, 0, 0), (0, 7, 0), (0, 0, 6), 1.4, .6)
    heap("clay", 42, -8, 12, 8, 3.4, 50, 0, [(.8, .8, .8), (1, .9, .85)])
    stones((-52, 42, 6), (62, 18, 6))
    meadow((-54, 12), (0, -44), (56, -26))


def coal_burner(f):
    """Two clamps that smoulder, logs, baskets of coal."""
    house(f, 26, 32, 64, 82, 36, 25, 1, (0, 19, 31), ((1, 13, 23),))
    spots((18, 20), takes=(-20, -54), gives=(56, -34), works=(-68, 14))
    if f:
        return
    ground(-54, -46, 22, 78)
    clamp(-28, 22, 21, 26)
    clamp(10, -20, 18, 22)
    logs("bark", "cut", (-44, 52, 0), (34, 0, 0), (0, 7.4, 0), (0, 0, 6.6), 4, 3, 3.5, WOODS)
    full_coal(-34, -18, 8)
    full_coal(-20, -32, 7)
    heap("coal", 46, 2, 11, 7, 3, 50)
    tool((38, 24, 28), (34, 18, 3))
    stones((62, 20, 6),)
    meadow((-52, -2), (36, -30), (4, 12))


def full_coal(x, y, q):
    basket("cut", W.dark, x, y, q, q)
    heap("coal", x, y, q - 2, 3, 2.4, 26, q - 1)


def recycling_centre(f):
    """Old helmets, blades and mail in heaps, an oven that melts them down."""
    house(f, 18, 18, 64, 78, 42, 28, 2, (0, 12, 24), ((1, 17, 27),))
    spots((20, 18), takes=(-16, -54), gives=(54, -36), works=(-66, 24))
    if f:
        return
    ground(-54, -44, 16, 76)
    oven(-22, 30, 15, 16, 215)
    heap("steel", 14, -18, 15, 7, 2.6, 60, 0, [(1, .8, .7), (.8, .8, .9), (1.3, .7, .45)])
    for x, y, z, t in ((8, -26, 5, (1.2, .9, .8)), (20, -20, 7, (1, 1, 1)), (14, -10, 8, (.9, .7, .6))):
        helmet(x, y, z, .95, t)
    for a, b in (((2, -14, 0), (10, -18, 22)), ((28, -12, 0), (20, -14, 23)), ((18, -32, 0), (16, -22, 19))):
        axe(a, b, .8)
    shield((27, -25, 9), 235, 7)
    crate(W.plank, W.wood, -38, -14, 14, 10)
    heap("steel", -38, -14, 6, 4, 2.2, 30, 8, [(1, 1, 1), (1.3, .8, .55)])
    anvil(-44, 46, 30)
    for i in range(4):
        box("steel", (-34 + i * 5, 58, 0), (4, 0, 0), (0, 13, 0), (0, 0, 3.4), .8, .2, tint=(1.3, 1.3, 1.35))
    stones((62, 8, 6), (-50, 62, 6))
    meadow((-52, 10), (40, -32), (-16, -36))


def gold_smelter(f):
    """A tall oven full of glow, bars of gold."""
    house(f, 20, 22, 66, 80, 40, 27, 2, (0, 16, 28), ((1, 17, 27),))
    spots((20, 20), takes=(-20, -54), gives=(54, -36), works=(-66, 20))
    if f:
        return
    ground(-54, -44, 18, 78)
    oven(-20, 24, 18, 20, 215)
    table(18, -18, 90, 34, 14, 11, (1, .25, .15))
    for i, (x, y, z) in enumerate([(6 + k * 8, -17, 13.4) for k in range(4)] + [(10 + k * 8, -11, 13.4) for k in range(3)] + [(10 + k * 8, -15, 16.6) for k in range(2)]):
        box("gilt", (x, y, z), (6.6, 0, 0), (0, 4, 0), (0, 0, 3), .9, .1)
    heap("gilt", -38, -14, 10, 6, 2.6, 46, 0, [(.8, .7, .6), (1, .9, .8), (.5, .45, .45)])
    full_coal(-20, -28, 7)
    full_coal(-44, 52, 7)
    logs("bark", "cut", (-34, 58, 0), (28, 0, 0), (0, 7, 0), (0, 0, 6), 3, 2, 3.3, WOODS)
    stones((64, 10, 6), (-50, 64, 5))
    meadow((-52, 8), (44, -2), (2, -38))


def stone_workshop(f):
    """Stone tools on benches, a grinding wheel, blocks."""
    house(f, 16, 16, 62, 74, 38, 26, 0, (0, 14, 26), ((1, 17, 27),))
    roof(-18, 18, 18, 58, 30, 37, f)
    spots((20, 18), takes=(-16, -52), gives=(52, -36), works=(-64, 26))
    if f:
        return
    ground(-52, -42, 14, 74)
    table(-10, 38, 0, 32, 13, 12)
    for i in range(4):
        tool((1, 27 + i * 7, 14.6), (-8, 27 + i * 7, 15), "hammer", .7)
    with at(-32, 4):
        for e in (-5, 5):
            B((-7, e, 0), (0, e, 12), 1.4)
            B((7, e, 0), (0, e, 12), 1.4)
        tube(W.stone, ((0, -2.4, 13), (0, 2.4, 13)), 10, 22, W.stone, 0)
        tube(W.iron, ((0, -8, 13), (0, 8, 13)), 1, 6, wobble=0)
    for x, y, z in ((8, -14, 0), (24, -14, 0), (40, -14, 0), (14, -30, 0), (31, -30, 0), (18, -16, 11)):
        box("marble" if z else W.stone, (x - 7, y - 6, z), (14, 0, 0), (0, 12, 0), (0, 0, 11), 1.4, .5, tint=rnd.choice(W.tints))
    heap(W.rock, -32, -24, 12, 7, 3.6, 40, 0, W.tints)
    tool((-44, 56, 25), (-38, 50, 3), "pick")
    stones((62, 4, 7), (-46, 66, 6))
    meadow((-50, 20), (-10, -38), (62, 26))


def stonemason(f):
    """A column on trestles, a statue half out of its block, slabs of marble."""
    house(f, 16, 14, 64, 78, 42, 28, 2, (0, 12, 24), ((1, 19, 29),))
    spots((20, 18), takes=(-16, -54), gives=(54, -38), works=(-66, 24))
    if f:
        return
    ground(-54, -44, 14, 76)
    with at(-28, 30):
        for y in (-14, 14):
            for e in (-1, 1):
                B((e * 8, y, 0), (-e * 2, y, 12), 1.6)
            B((-8, y, 9), (8, y, 9), 1.5)
        for w in range(12):
            p = polar(w * 30, 6.2)
            tube("marble", ((p.x, -22, 16.5 + p.y), (p.x, 22, 16.5 + p.y)), 1.9, 7, wobble=0)
        tube("marble", ((0, -23, 16.5), (0, 23, 16.5)), 6.4, 20, "marble", 0)
        for y in (-23, 20):
            box("marble", (-8.6, y, 8), (17, 0, 0), (0, 4, 0), (0, 0, 17), 1, .2)
    with at(18, -20):                          # the statue
        box("marble", (-9, -9, 0), (18, 0, 0), (0, 18, 0), (0, 0, 14), 1.4, .5, tint=(.95, .93, .9))
        lathe("marble", [(7, 14), (5.4, 24), (4.6, 30), (6.8, 38), (6, 41), (2, 43), (1.8, 44.4)], 18)
        rock("marble", (0, 0, 48), (3.2, 3.2, 4), 1, .03)
        bent("marble", (-3, 5, 39), (-9, 6, 36), (-9, 0, 31), [2, 1.9, 1.7, 1.5, 1.4], 4)
        bent("marble", (3, -5, 39), (1, -11, 42), (-1, -11, 52), [2, 1.9, 1.7, 1.5, 1.4], 4)
    for i in range(3):
        box("marble", (-46 + i, -28 + i, i * 5), (22, 0, 0), (0, 16, 0), (0, 0, 4.6), 1, .3, tint=(1, .98, .94))
    for x, y, s in ((42, -8, 13), (46, -26, 11)):
        box("marble", (x - s / 2, y - s / 2, 0), (s, 0, 0), (0, s, 0), (0, 0, s), 1.4, .6)
    for _ in range(26):
        rock("marble", (r(-50, 36), r(-38, 4), .8), (r(1, 2.2),) * 3, .6, .3)
    tool((4, 4, 25), (-3, -2, 3), "hammer")
    stones((64, 4, 6), (-50, 66, 6))
    meadow((-52, 6), (-4, -38), (64, 30))


def deep_mine(f):
    """Rocks with a mouth of timber, a winch with a tread wheel, a truck on rails, a hut for the miners."""
    house(f, 30, -36, 68, 14, 34, 24, pick(1, 0, 0, 0), (1, 13, 25), ((0, 20, 30),))
    spots((24, 14), door=(-16, 28), takes=(-60, 62), gives=(-36, -40), works=(-72, 28))
    mound = ((14, 46, 34), (-4, 66, 21), (40, 50, 34), (30, 78, 24), (58, 34, 22), (10, 18, 15), (-10, 50, 13))
    if f:
        outcrop(W.rock, mound, W.tints)
        for y in (16, 40):
            B((-18, y, 0), (-18, y, 28), 3)
        B((-18, 12, 29), (-18, 44, 29), 3)
        return
    ground(-62, -36, -4, 62)
    outcrop(W.rock, mound, W.tints)
    for i in range(3):                        # the timbered mouth
        for y in (16, 40):
            B((-20 + i * 9, y, 0), (-20 + i * 9, y, 28), 3)
        B((-20 + i * 9, 12, 30), (-20 + i * 9, 44, 30), 3)
    poly("dark", [(-10, 16, 0), (-10, 40, 0), (-10, 40, 28), (-10, 16, 28)])
    planks(W.plank, (-24, 12, 33), (0, 32, 0), (28, 0, 0), 5, 2, WOODS)
    rails(W.wood, -12, -58, 21.5, 34.5, 0, 6)
    truck(W.plank, W.iron, -40, 28, 3, 0, [(.2, .2, .22), (.3, .3, .33), (.9, .6, .2)], 1.35)
    with at(-16, -14):                        # the winch over its shaft
        for e in (-15, 15):
            B((-11, e, 0), (0, e, 36), 2.4)
            B((11, e, 0), (0, e, 36), 2.4)
        tube(W.wood, ((0, -24, 35), (0, 20, 35)), 3, 9, "cut")
        wheel(W.wood, W.iron, (0, -21, 35), (0, 1, 0), 17, 6, 8, 2.2)
        tube("rope", [V((3.8 * math.cos(w), w * .5 - 7, 35 + 3.8 * math.sin(w))) for w in range(28)], 1, 5, wobble=0)
        tube("rope", ((-3.8, 2, 35), (-3.8, 2, 12)), .9, 5, wobble=0)
        cask(W.plank, W.iron, -3.8, 2, 5, 9, 4, fill=("coal", 2, 12))
        for a, b in around(-11, -9, 7, 13):
            B((*a, 2.4), (*b, 2.4), 2.4)
        poly("dark", [(-10, -8, .7), (6, -8, .7), (6, 12, .7), (-10, 12, .7)])
    heap("coal", -46, -6, 11, 7, 3.2, 50, 0, [(1, 1, 1), (2, 1.7, 1.4)])
    tool((-28, 52, 26), (-24, 46, 3), "pick")
    meadow((-56, 48), (-46, -22), (64, -40), (-30, 62))


# ---- arms and soldiers ------------------------------------------------------------------------------------------------------------

def armor_smithy(f):
    """An open forge, a coat of bronze on a stand, helmets on a table."""
    house(f, 16, 6, 64, 74, 42, 29, pick(0, 2, 2, 2), (1, 18, 30), ((0, 52, 62),))
    roof(-28, 14, 18, 62, 32, 42, f)
    spots((18, 16), takes=(-18, -54), gives=(50, -44), works=(-66, 30))
    if f:
        return
    ground(-54, -44, 14, 72)
    oven(0, 46, 11, 13, 200, dome=False)
    heap("ember", 0, 46, 8, 3, 2, 34, 12)
    anvil(-12, 24, 20)
    armour(-38, 2, 20, W.wood, 1.1, "brass")
    table(-16, -24, 60, 34, 13, 12, pick((1, .2, .15), (.25, .4, .9), None, (.3, .45, 1)))
    for i in range(3):
        with at(-16, -24, 0, 60):
            helmet(6, -11 + i * 11, 14.6, .95, ((1, 1, 1), (1.5, 1.15, .5), (.8, .85, 1))[i])
    shield((10, -2, 12), 225, 9, (1.5, .5, .4))
    vat(-42, 48, 7, 9, W.plank, W.iron, fill="water", foam=False)
    full_coal(-32, 64, 7)
    pipe(50, 58, 40, 36)
    stones((64, 0, 6), (-50, 24, 5))
    meadow((-52, -14), (36, -38), (64, 30))


def war_mill(f):
    """A water wheel that turns a grinding stone, axes of all sizes."""
    house(f, 16, 4, 66, 72, 44, 30, 2, (0, 10, 22), ((0, 30, 40),))
    spots((18, 16), takes=(-36, -48), gives=(-54, -20), works=(-66, 30))
    if f:
        return
    ground(-52, -30, 14, 70)
    poly("water", [(-4, -38, .6), (76, -38, .6), (80, -12, .6), (-8, -12, .6)])
    for i in range(12):
        rock(W.rock, (-4 + i * 7, -41 + r(-2, 2), 1.4), (4, 3.4, 3), .74, .3, tint=rnd.choice(W.tints))
    with at(42, -20):
        wheel(W.wood, W.iron, (0, 0, 18), (0, 1, 0), 24, 3, 8, 2.6)
        for i in range(12):
            p = (24 * math.cos(i * math.pi / 6), 18 + 24 * math.sin(i * math.pi / 6))
            if p[1] > -4:
                box(W.plank, (p[0] - 3, -5, p[1] - 1), (6, 0, 0), (0, 10, 0), (0, 0, 2), .5, .3, tint=(.8, .65, .5))
        tube(W.dark, ((0, -6, 18), (0, 26, 18)), 2.6, 8)
    with at(-22, 30):
        for e in (-6, 6):
            B((-8, e, 0), (0, e, 13), 1.6)
            B((8, e, 0), (0, e, 13), 1.6)
        tube("stone", ((0, -3, 14), (0, 3, 14)), 12, 24, "stone", 0, tint=(1.1, 1.05, 1))
        tube("steel", ((0, -9, 14), (0, 30, 14)), 1.2, 6, wobble=0)
    B((-44, 24, 0), (-44, 24, 26), 1.8)
    B((-44, -14, 0), (-44, -14, 26), 1.8)
    B((-44, -17, 25), (-44, 27, 25), 1.6)
    for i in range(4):
        axe((-50, 19 - i * 9.4, 0), (-43, 19 - i * 9.4, 29 + i * 2), .9 + i * .1, i > 0)
    vat(-10, -6, 8, 10, W.plank, W.iron, fill="water", foam=False)
    for i in range(3):
        box("steel", (-38 + i * 6, 54, 0), (5, 0, 0), (0, 14, 0), (0, 0, 3.6), .8, .2)
    pipe(54, 54, 42, 38)
    stones((-48, 42, 6),)
    meadow((-50, 4), (-14, -26))


def barracks(f):
    """Two halls round a yard, a long banner, spears and shields."""
    house(f, 10, 18, 66, 92, 46, 32, pick(0, 2, 2, 2), (0, 30, 44), ((0, 10, 20), (0, 54, 64)))
    house(f, 24, -40, 62, 14, 34, 22, pick(0, 1, 0, 0), None, ((0, 10, 20), (0, 34, 44), (1, 14, 24)), False)
    spots((26, 20), takes=(-30, -42), gives=(6, -54), works=(-66, 24))
    if f:
        return
    ground(-50, -38, 14, 88)
    banner(-10, 30, 56, (1, .16, .12), 1.1)
    banner(-10, 80, 56, (1, .16, .12), 1.1)
    arms(4, -14, 180, 5, 36)
    with at(-36, 66):
        arms(0, 0, 0, 4, 34)
    dummy(-32, 6)
    target(-20, -24, 20)
    for y in (36, 74):
        shield((4 if is_("viking", "roman") else 6, y, 34), 180, 7)
    pipe(54, 78, 44, 36)
    stones((18, -42, 7), (-46, 84, 7))
    meadow((-48, 34), (64, -42), (-46, -30))


def ring_points(q, a0=0, a1=360, n=40):
    return [(q * math.cos(math.radians(a0 + (a1 - a0) * i / n)), q * math.sin(math.radians(a0 + (a1 - a0) * i / n))) for i in range(n + 1)]


def arena_ring(f, q, floors, inner):
    """Arches round sand, rising in floors; the seats fall to the middle."""
    H, step, tints = 22, 360 / round(q * .3), W.tints
    mat = pick(W.stone, "stone", "stone", "cream")
    shut = lambda w, z: abs((w + step / 2) % step - step / 2) * math.pi / 180 * q < (6.4 if z % H < 10 else 4) and z % H < 15
    for k in range(floors):
        drum(mat, q - k * 2, q - k * 2, k * H, 9 if f else (k + 1) * H, 5.6, 8, 5, shut, CREAM if is_("trojan") else tints)
        if f:
            break
        lathe("dark", [(q - 6 - k * 2, k * H), (q - 6 - k * 2, (k + 1) * H)], 48, vary=0)
        if k:                                 # the lower storey stands out a little
            lathe(mat, [(q + 1 - k * 2, k * H - .4), (q - 10 - k * 2, k * H - .3)], 48, tint=(.8, .8, .8))
        for z, out in ((H - 1.6, 1.8),):
            tube(pick("slab", "pale", "violet", "brass"), [polar(w * 7.5, q - k * 2 + out, k * H + z) for w in range(49)], 1.6, 6, wobble=0)
    if f:
        for i in range(12):
            p = polar(i * 30, q)
            B(p, p + UP * H * floors, 2.4)
            B(p + UP * H * floors, polar(i * 30 + 30, q, H * floors), 2.1)
        return
    top, rows = H * floors, 3 * floors
    for i in range(rows):
        a, b = q - 2 * floors - (q - 2 * floors - inner) * i / rows, q - 2 * floors - (q - 2 * floors - inner) * (i + 1) / rows
        z = top - (top - 9) * i / rows
        lathe(W.stone if not is_("viking") else "timber", [(a + .6, z), (b, z), (b, z - (top - 9) / rows - 1)], 48, tint=W.tints[i % 3], vary=.1)
    lathe(W.stone, [(inner, 10), (inner, .5)], 48, tint=(.8, .75, .7))
    lathe("sand", [(inner, .9), (.1, 1.2)], 40)
    for i in range(0, 24, 2):
        p = polar(i * 15, q - 3 - 2 * floors, top)
        if is_("viking"):
            tube("pale", (p, p + UP * 8, p + UP * 13), [2.5, 2.4, .4], 7, "cut")
        else:
            box(W.stone, p + V((-3, -3, 0)), (6, 0, 0), (0, 6, 0), (0, 0, 7), 1.2, .3, tint=rnd.choice(W.tints))
    PLACE["flag"] = tuple(polar(45, q - 4 - 2 * floors, top))


def gate_in(q, high):
    """A gate that stands out of the ring, towards the front left."""
    with at(0, 0, 0, 0):
        voussoirs(W.stone if not is_("trojan") else "cream", -q - 6, 0, 9, 16, W.tints, 9, 9, 14)
        box(W.stone, (-q - 8, -19, 31), (14, 0, 0), (0, 38, 0), (0, 0, 5), 1, .3, tint=W.tints[0])


def arena(f):
    """A ring for fights: of arches, or of trunks with benches inside."""
    spots((0, 0), door=(-66, 0), takes=(-66, -50), gives=(-34, -78), works=(-92, 6))
    if is_("viking"):
        PLACE["flag"] = (38, 38, 40)
        pts = ring_points(54, 200, 520, 40)
        if f:
            for p in pts[::4]:
                B((*p, 0), (*p, 30), 2.8)
            return
        lathe("sand", [(50, .5), (.1, .9)], 40)
        palisade(pts[17:], 34, 3.2)
        palisade(pts[:18], 15, 3)
        for i in range(3):                    # benches behind
            a = ring_points(47 - i * 7, 330, 480, 12)
            for p, q in zip(a, a[1:]):
                B((*p, 18 - i * 6), (*q, 18 - i * 6), 3)
                B((*p, 0), (*p, 18 - i * 6), 1.8)
        for y in (-13, 13):
            dragon((-55, y, 0), 180, 1.1)
        for w in (20, 70):
            p = polar(w, 52)
            banner(p.x, p.y, 62, (1, .16, .12))
    else:
        arena_ring(f, 56, 1, 32)
        if f:
            return
        gate_in(56, 0)
        for w in (0, 90):
            p = polar(w, 48, 0)
            banner(p.x, p.y, 62, pick((1, .16, .12), None, (1, .6, .1), (.25, .4, 1)))
    dummy(10, 8, s=.9)
    arms(-6, 20, 0, 3, 26)
    shield((-4, -14, 4), 225, 6)
    stones((-58, 34, 7), (20, -62, 7), (-44, -42, 6))
    meadow((-62, 22), (-30, -54), (46, -44), (-62, -20))


def colosseum(f):
    """Two rows of arches round the sand."""
    spots((0, 0), door=(-82, 0), takes=(-80, -56), gives=(-44, -88), works=(-106, 6))
    arena_ring(f, 72, 2, 32)
    if f:
        return
    gate_in(72, 0)
    for w in (20, 70, 120, 330):
        p = polar(w, 62, 0)
        banner(p.x, p.y, 78, (1, .16, .12))
    eagle(-82, 22, 0, 44)
    eagle(-82, -22, 0, 44)
    dummy(4, 6, s=.9)
    stones((-72, 40, 8), (30, -76, 8), (-54, -56, 7))
    meadow((-78, -36), (-30, -72), (60, -50), (-64, 54))


def training_camp(f):
    """A hall at a fenced yard: figures of straw, targets, posts with arms of wood."""
    house(f, 22, 36, 76, 104, 44, 30, pick(2, 0, 2, 2), (0, 26, 40), ((0, 8, 18), (1, 12, 22), (1, 32, 42)))
    spots((26, 24), takes=(-44, -62), gives=(-66, 70), works=(-82, 20))
    ring = ((-60, 80), (-60, -46), (72, -46), (72, 30))
    if f:
        fence(ring, 15, 1.8)
        return
    poly("sand", [(-57, 74, .5), (-57, -43, .5), (69, -43, .5), (69, 32, .5), (18, 32, .5), (18, 74, .5)], tint=(.95, .9, .85))
    fence(((-60, 80), (-60, 20)), 15, 1.8)
    fence(((-60, -6), (-60, -46), (72, -46), (72, 30)), 15, 1.8)
    dummy(-34, 48)
    dummy(-34, 14, coat=(.25, .45, 1))
    dummy(-10, -8)
    target(28, -4, 50, 12)
    target(50, -14, 50, 12)
    for x, y in ((-36, -24), (4, -28)):
        B((x, y, 0), (x, y, 36), 3)
        for z, w in ((12, 20), (20, 110), (28, 60)):
            d = polar(w, 11)
            tube(W.wood, (V((x, y, z)) - d, V((x, y, z)) + d), 1.5, 7, "cut")
    arms(8, 14, 0, 5, 34)
    banner(-54, 24, 56, (1, .16, .12))
    banner(-54, -10, 56, (1, .16, .12))
    stones((74, 24, 7), (-52, 88, 7))
    meadow((-56, 66), (40, -42), (-20, -42), (66, 14), (10, 84))


def scout_house(f):
    """A lookout on high posts beside a hut, a map on a table, a knapsack."""
    house(f, 22, 20, 60, 70, 34, 24, pick(1, 1, 1, 1), (0, 20, 32), ((1, 13, 23),))
    top = cabin(-34, 20, -6, 48, 58, 20, 18, True, f)
    spots((14, 20), takes=(-10, -48), gives=(42, -30), works=(-60, 24))
    flag(*(top or (-20, 34, 96)))
    if f:
        return
    ground(-46, -36, 18, 66)
    ladder(-20, 8, 60, 90, .15)
    table(4, -8, 90, 28, 13, 11)
    box("sack", (-7, -7, 13), (22, 0, 0), (0, 10, 0), (0, 0, .5), .1, .1, tint=(1.4, 1.25, .95))
    tube("cloth", ((-5, -4, 13.9), (2, 0, 13.9), (6, -4, 13.9), (12, 0, 13.9)), .5, 4, tint=(1, .15, .1), wobble=0)
    rock("leather", (-30, -10, 7), (6, 5, 7), .8, .1)
    roll(-30, -10, 14, 45, 2.6, 13, "cloth", (.3, .5, 1))
    B((-16, -16, 0), (-13, -12, 32), 1)
    stones((58, 8, 6), (-42, 54, 6))
    meadow((-44, 10), (32, -26), (-14, -32))


def sentry(f):
    """A small tower of the tribe inside a palisade."""
    spots((6, 6), takes=(-44, -50), gives=(-16, -58), works=(-66, 6))
    if is_("viking"):
        top = cabin(-10, -10, 24, 24, 44, 22, 22, True, f)
        flag(*(top or (7, -10, 94)))
        PLACE["door"] = (-34, 6, 0)
        if f:
            return
        ladder(-26, 7, 46, 0, .34)
    else:                                     # up in a tree
        flag(8, 8, 104)
        PLACE["door"] = (-30, 6, 0)
        if f:
            cabin(-10, -10, 24, 24, 46, 22, 20, True, True)
            return
        tube("bark", ((7, 7, 0), (8, 8, 30), (7, 7, 60)), [9, 6.4, 5], 12, None, .1)
        for i in range(6):
            tube("bark", ((7, 7, 9), polar(i * 60, 12, 2) + V((7, 7, 0)), polar(i * 60, 18, 0) + V((7, 7, 0))), [4, 3, 1], 7)
        PLACE["flag"] = cabin(-10, -10, 24, 24, 46, 22, 20)
        for i in range(7):
            w = 130 + i * 32
            p = polar(w, 26, r(28, 42)) + V((7, 7, 0))
            tube("bark", ((7, 7, p.z - 12), p), [3, 1.2], 6)
            rock("leaf", p, (8, 8, 7), .95, .25, tint=(.4, .5, .4))
            leaves("leaf", [p + polar(k * 137.5, 9.4 * math.sqrt(1 - ((k + .5) / 15 - 1) ** 2), 8 * ((k + .5) / 15 - 1)) for k in range(30)], 4.6, LEAFY)
        ladder(-24, 7, 48, 0, .3)
    pts = ring_points(38, 205, 515, 34)
    palisade([(x + 6, y + 6) for x, y in pts[17:]], 24, 2.8)
    palisade([(x + 6, y + 6) for x, y in pts[:18]], 15, 2.8)
    arms(-14, -16, 0, 3, 26)
    fire_place(-20, 24)
    stones((-36, 26, 6), (10, -40, 6))
    meadow((-38, -14), (-16, -34), (36, -30), (-30, 36))


def fire_place(x, y):
    for i in range(8):
        p = polar(i * 45, 7)
        rock(W.rock, (x + p.x, y + p.y, 1.6), (2.8, 2.6, 2.4), .74, .3, tint=rnd.choice(W.tints))
    heap("ember", x, y, 5, 3, 2, 26, 1)
    for i in range(3):
        p = polar(i * 120 + 20, 6)
        tube("bark", ((x + p.x, y + p.y, 1), (x, y, 10)), 1.3, 6, "cut")
    smoke((x, y, 11))


def outpost(f):
    """A tower with a hall at its side."""
    tower(f, 0, 30, 42, 72, 66, "roof", (0, 14, 28))
    house(f, 12, -34, 52, 28, 34, 22, pick(0, 0, 0, 0), None, ((0, 12, 22), (0, 40, 50), (1, 15, 25)), False)
    spots((20, 18), door=(-9, 51), takes=(-40, -46), gives=(0, -56), works=(-62, 20))
    if f:
        return
    ground(-42, -36, 4, 70)
    banner(-10, 24, 50, pick((1, .16, .12), (1, .16, .12), (1, .6, .1), (.25, .4, 1)))
    arms(-4, -10, 0, 4, 32)
    crate(W.plank, W.wood, -30, -20, 13, 11)
    cask(W.plank, W.iron, -16, -28, 6.4, 14)
    shield((-5, 62, 32), 180, 7)
    stones((-2, 74, 7), (10, -38, 7), (-38, 60, 6))
    meadow((-40, 4), (54, -34), (-34, 40))


def high_tower(f):
    """A tower that one sees from afar."""
    tower(f, -4, -4, 46, 46, 104, "roof", (0, 18, 32), 34)
    if not f:
        for a, b in around(-10, -10, 52, 52)[1:2]:
            course(a, b, 0, 20, None, True)
        for z in (40, 72):
            box(W.stone if not is_("viking") else "pale", (-6, -6, z), (54, 0, 0), (0, 54, 0), (0, 0, 4), 1, .3, tint=W.tints[2])
    spots((20, 20), door=(-14, 21), takes=(-44, -36), gives=(-10, -50), works=(-64, 22))
    if f:
        return
    ground(-42, -38, -2, 46)
    banner(-12, 42, 52, pick((1, .16, .12), (1, .16, .12), (1, .6, .1), (.25, .4, 1)))
    banner(-12, 2, 52, pick((1, .16, .12), (1, .16, .12), (1, .6, .1), (.25, .4, 1)))
    arms(8, -24, 90, 4, 32)
    fire_place(-28, -12)
    stones((48, -10, 7), (-34, 48, 7), (30, -18, 5))
    meadow((-40, 14), (50, -4), (-8, -36))


def barrier(f):
    """A gate between two towers."""
    tower(f, 0, 58, 38, 96, 62, "teeth")
    tower(f, 0, -38, 38, 0, 62, "teeth")
    flag(19, 77, 66)
    spots((20, 26), door=(-12, 29), takes=(-44, -36), gives=(-10, -58), works=(-66, 30))
    if f:
        for y in (2, 56):
            B((8, y, 0), (8, y, 42), 2.8)
        B((8, 0, 42), (8, 58, 42), 2.8)
        return
    course((8, 58), (8, 0), 0, 46, hole((15, 43, 0, 32)))
    poly("dark", [(14, 14, 0), (14, 44, 0), (14, 44, 33), (14, 14, 33)])
    voussoirs(W.stone, 4, 29, 13, 18, GREENISH, 11, 8, 8)
    for i in range(5):                        # the grating
        tube("iron", ((7, 19 + i * 5, 11), (7, 19 + i * 5, 32)), 1.1, 6, wobble=0)
    for z in (15, 22, 29):
        tube("iron", ((6.6, 16, z), (6.6, 42, z)), .9, 6, wobble=0)
    box("slab", (6, 0, 45), (26, 0, 0), (0, 58, 0), (0, 0, 3), .8, .3)
    course((28, 0), (28, 58), 0, 45)
    for i in range(4):
        box("stone", (6, 3 + i * 14.5, 48), (5, 0, 0), (0, 8.6, 0), (0, 0, 9), 1.2, .4, tint=rnd.choice(GREENISH))
    ground(-40, -38, 0, 90)
    banner(-10, 77, 52)
    banner(-10, -19, 52)
    for i in range(5):                        # the bar over the way
        tube("cloth", ((-22, 6 + i * 9, 13), (-22, 15 + i * 9, 13)), 2, 8, tint=((1, .2, .15), (1, .95, .85))[i % 2], wobble=0)
    for y in (6, 51):
        B((-22, y, 0), (-22, y, 15), 2.2)
    stones((-6, 96, 7), (34, -44, 7))
    meadow((-36, 62), (-30, -32), (40, -38))


def citadel(f):
    """Walls with four towers round a keep."""
    s = 74
    spots((0, 0), door=(-s - 22, 0), takes=(-96, -52), gives=(-52, -100), works=(-122, 6))
    house(f, -14, -22, 50, 48, 62, 38, pick(0, 2, 2, 2), None, ((0, 12, 22), (0, 46, 56), (1, 12, 22), (1, 40, 50)))
    tower(f, s - 16, s - 16, s + 16, s + 16, 74, "roof")
    sides = (((-s, s), (-s, -s)), ((-s, -s), (s, -s)))
    rampart(f, *sides[0], 34, hole((s - 15, s + 15, 0, 30)))
    rampart(f, *sides[1], 34)
    rampart(f, (s, -s), (s, s), 34)
    rampart(f, (s, s), (-s, s), 34)
    tower(f, -s - 14, s - 18, -s + 18, s + 14, 66, "roof")
    tower(f, s - 18, -s - 14, s + 14, -s + 18, 66, "roof")
    tower(f, -s - 16, -s - 16, -s + 20, -s + 20, 60, "teeth" if is_("roman", "trojan") else "roof")
    flag(18, (-22 + 48) / 2 if is_("mayan") else -28, 62 + 38 + 6 if not is_("mayan") else 106)
    if f:
        return
    for y in (-26, 26):                       # towers of the gate
        tower(False, -s - 12, y - 11, -s + 10, y + 11, 48, "teeth", slits=False)
    flag(18, (-22 + 48) / 2 if is_("mayan") else -28, 106)
    voussoirs(W.stone if not is_("trojan") else "blue", -s - 5, 0, 11, 17, W.tints, 9, 8, 8)
    for y in (-26, 26):
        banner(-s - 20, y, 50, pick((1, .16, .12), (1, .16, .12), (1, .6, .1), (.25, .4, 1)))
    arms(-46, 12, 0, 4, 30)
    stones((-94, 40, 8), (30, -94, 8), (-44, -92, 7))
    meadow((-92, -40), (0, -86), (-92, 64), (94, -64))


# ---- trade -------------------------------------------------------------------------------------------------------------------------

def market(f):
    """Stalls with striped cloths before a hall, a cart with goods."""
    house(f, 22, 34, 74, 100, 42, 29, pick(0, 2, 2, 0), (0, 26, 40), ((0, 8, 16), (1, 11, 21), (1, 31, 41)))
    spots((24, 26), takes=(-36, -60), gives=(-58, 66), works=(-76, 22))
    for x, y, turn, k in ((-38, 44, 0, 0), (-38, -2, 0, 1), (8, -24, 90, 2), (54, -24, 90, 0)):
        if f:
            with at(x, y, 0, turn):
                for a in (-17, 17):
                    for b in (0, 18):
                        B((b, a, 0), (b, a, 34), 2)
            continue
        stall(x, y, turn, [BRIGHT[(k * 2 + (x > 10)) % 4], BRIGHT[4]], k)
    if f:
        return
    ground(-58, -48, 18, 94)
    cart(4, 24, 30, lambda: [sack(-6, 0, 6, 11), sack(5, 2, 6, 11, (.8, .7, .6)), cask(W.plank, W.iron, 8, -3, 4, 9, 11)])
    crate(W.plank, W.wood, -44, -34, 12, 10)
    crate(W.plank, W.wood, -30, -42, 11, 9)
    full(-12, -42, 7, [(1, .25, .1), (1, .6, .1)], 2, 18)
    jar(W.pot, -30, 78, 6, 15)
    jar(W.pot, -16, 84, 5, 12)
    stones((74, 26, 7), (-50, 84, 6))
    meadow((-56, 22), (34, -42), (76, -10))


def ferry_yard(f):
    """A boat half planked on rollers at the water, a finished one before it."""
    house(f, 26, 34, 72, 92, 38, 28, pick(1, 0, 1, 0), (0, 18, 36), ((1, 18, 28),))
    spots((22, 24), takes=(-10, -58), gives=(40, -52), works=(-50, 60))
    if f:
        return
    ground(-34, -46, 20, 88)
    shore(-96, -50, -44, 62)
    boat(-2, 8, -45 + 20, 74, True)
    boat(-72, 4, 100, 50, False, -1, 9, False)
    for i in range(3):
        planks(W.plank, (-22 + i, 56 + i, 1 + i * 2.4), (0, 30, 0), (18, 0, 0), 3, 2, WOODS)
    logs("bark", "cut", (26, -34, 0), (36, 0, 0), (0, 8, 0), (0, 0, 7), 3, 2, 3.8, WOODS)
    coil(50, 2, 0, 7, 4)
    jar(W.pot, 40, 14, 5, 11)
    tool((8, 42, 24), (2, 38, 4), "hammer")
    stones((66, 22, 6), (-36, 74, 7))
    meadow((-34, 48), (4, -48), (64, -14), (-40, -44))


def diker(f):
    """Bundles of twigs against the water, stones, a spade."""
    house(f, 22, 24, 62, 78, 36, 25, 1, (0, 22, 34), ((1, 14, 24),))
    spots((18, 18), takes=(0, -54), gives=(50, -34), works=(-36, 62))
    if f:
        return
    ground(-34, -42, 18, 74)
    shore(-82, -42, -40, 52)
    for i in range(7):                        # the dike of bundles between stakes
        y = -36 + i * 14
        for z in (0, 7):
            tube("bark", ((-38, y, 4 + z), (-38, y + 13, 4 + z)), 4, 9, "cut", .12, tint=rnd.choice(WOODS))
            tube("rope", [V((-38, y + 6, 4 + z)) + V((4.4 * math.cos(w * .5236), 0, 4.4 * math.sin(w * .5236))) for w in range(13)], .8, 5, wobble=0)
        B((-44, y, 0), (-44, y, 18), 1.7)
    for x, y in ((-4, -26), (8, -18), (20, -28)):
        sheaf(x, y, 27, 4, (.7, .5, .35))
    logs("bark", "cut", (-18, 42, 0), (0, 28, 0), (8, 0, 0), (0, 0, 7), 3, 2, 3.8, WOODS)
    heap(W.rock, 40, -14, 12, 8, 4, 40, 0, W.tints)
    barrow(-14, 8, 20, "mud")
    tool((8, 20, 28), (2, 14, 3))
    stones((62, 12, 6),)
    meadow((-24, -38), (52, 0), (-26, 66))
