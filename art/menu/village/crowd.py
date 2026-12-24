# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Who walks, sits and works about, and where the trees are."""
from base import *
from houses import flagpole, fence, corn, well, automaton, stacks, crate as crate_
import houses

R4, M4, T4, VK, AL = "s4-roman-burner", "s4-mayan-burner", "s4-trojan-burner", "s4-viking-ammoman", "s4-roman-alchemist"
GOLD = dict(color=(236, 172, 44), shine=.7, rough=.28, vary=.05)


MOVERS = []                                             # what moves is not in the picture: it is set on it as sprites, frame by frame


def mover(v, kind, move, frame, p, head, team=RED, size=1.44, go=0.0):
    """go: how many units a cycle of the walk brings him on."""
    x, y = v.pixel(p)
    MOVERS.append(dict(row=[kind, move, head, list(team), size], x=x, y=y, frame=frame, go=go * size * v.scale, head=head))


def flags_at(v, L, places):
    for i, (x, y) in enumerate(places):
        q = v.pixel(L.at(x, y))
        MOVERS.append(dict(row=["flag", "", 0, list(RED), 1.0], x=q[0], y=q[1], frame=i * 5 % 12, go=0, head=0))


def spot(v, P, name, dx, dy, z=0):
    """A place beside the origin of a house, in units of the picture (right, down) at scale 1.5."""
    k = v.scale / 1.5
    return v.at(P[name][0] + dx * k, P[name][1] + dy * k, z)


def rowing_boat():
    """A small boat with a crate; the bow to the right."""
    n = 18
    def rim(t, k):
        a = 26 * math.sin(math.pi * min(1, max(0, t))) ** .6
        return V((-46 + 92 * t, k * a * .72, 9 + 7 * (2 * t - 1) ** 2))
    for k in (-1, 1):
        for i in range(4):
            for j in range(n):
                t0, t1 = j / n, (j + 1) / n
                f0, f1 = i / 4, (i + 1.15) / 4
                g = lambda t, f: V((rim(t, k).x * (.86 + .14 * f), rim(t, k).y * (.55 + .45 * f) + k * (.6 if f < 1 else 0), -3 + (rim(t, k).z + 3) * f))
                piece("bark", [g(t0, f0), g(t1, f0), g(t1, f1), g(t0, f1)], [(0, 1, 2, 3)], [V((0, 0, 1)), V((0, 1, 0)), V((1, 0, 0))], tint=(1.1, .8, .6) if i % 2 else (.95, .7, .5), vary=.04, smooth=True)
        tube("beam", [rim(j / n, k) for j in range(n + 1)], 1.7, 7, wobble=.02)
    poly("dark", [rim(j / n, 1) * .9 - V((0, 0, 7)) for j in range(n + 1)] + [rim(j / n, -1) * .9 - V((0, 0, 7)) for j in range(n, -1, -1)])
    for x in (-22, 26):
        box("board", (x - 4, -18, 6), (8, 0, 0), (0, 36, 0), (0, 0, 2), .5, .2)
    crate_("board", "beam", 2, 0, 24, 20, 3, 8)
    for a, b in (((-10.4, 0, 23.4), (14.4, 0, 23.4)), ((2, -12.4, 23.4), (2, 12.4, 23.4))):
        beam("cloth", a, b, 1.7, 1, tint=(.85, .1, .08), vary=0)
    for w in range(6):
        a = polar(w * 60, 5)
        rock("cloth", V((2, 0, 26)) + a, (4, 2.4, 2), 1, .1, (a, UP.cross(a), UP), tint=(.9, .12, .1), vary=0)
    for s in (-1, 1):
        tube("board", ((-14, s * 14, 13), (-24, s * 42, -2)), 1.1, 7)


def desktop(v, P, L, p):
    # a wood closes the picture at the back
    L.scatter(p["firs"], 96 + (54 if v.more[2] else 0), 11, near=[(560, -20, 90), (740, -26, 110), (900, 10, 60), (1080, 40, 110), (1190, 120, 70), (1440, 60, 60), (1620, -10, 160), (1830, -10, 120), (1930, 280, 50),
                                    (2060, -10, 120), (2230, 60, 130), (2200, 330, 110), (2060, 480, 60), (2240, 620, 90), (2010, 1110, 60), (2210, 1040, 90)], sizes=(.7, 1.05), rock_=.9)
    L.scatter(p["oaks"], 9 + (6 if v.more[2] else 0), 12, near=[(1060, 420, 70), (1090, 540, 40), (560, 520, 30), (1900, 740, 40), (1500, 330, 60), (1040, 800, 40), (2040, 640, 60), (2090, 920, 70), (640, 1150, 60), (1180, 1150, 50)], sizes=(.75, 1.05))
    for i, x, y, k in ((0, -150, 330, 2.2), (2, -112, 352, 1.5), (1, -206, 356, 1.4), (0, 60, 1160, 1.5)):   # rocks in the sea, beyond the page
        put(p["crags"][i], v.at(x, y) - UP * 4, i * 70, k)
    flags_at(v, L, [(556, 300), (1240, 236), (606, 560), (1448, 782), (585, 985), (1052, 930), (1880, 330)])
    way(L, [(R4, "walk_plank", 4, (1130, 250), (1260, 238), 60), (R4, "walk_coal", 3, (600, 540), (566, 420)), (R4, "walk_plank", 9, (1230, 736), (1420, 776)),
            (M4, "walk", 5, (840, 994), (720, 992))])
    folk(v, P, L)


def phone(v, P, L, p):
    L.scatter(p["firs"], 40, 21, near=[(1160, 10, 170), (700, 10, 120), (1840, 20, 110), (1000, 30, 90), (2390, 640, 50)], sizes=(.75, 1.1), rock_=.9)
    L.scatter(p["oaks"], 7, 22, near=[(1220, 420, 50), (630, 430, 50), (2340, 960, 80)], sizes=(.8, 1.05))
    flags_at(v, L, [(560, 772), (1060, 752), (1890, 1040), (1040, 1052)])
    way(L, [(R4, "walk_plank", 4, (590, 768), (760, 760)), (R4, "walk", 7, (1830, 806), (1990, 810)), (R4, "walk_coal", 3, (1050, 1050), (1240, 1054)), (R4, "walk_plank", 9, (2320, 832), (2140, 816))])
    folk(v, P, L)


def way(L, who):
    """They walk from one place (pixels) towards another."""
    for kind, move, frame, (x, y), (x1, y1), *stop in who:
        mover(L.view, kind, move, frame, L.at(x, y) + UP * .4, round(math.degrees(math.atan2((y1 - y) / .67, x1 - x)) / 5) * 5 % 360, RED, 1.44, 31.0)
        if stop:
            MOVERS[-1]["stop"] = stop[0]


def folk(v, P, L):
    """Everybody who belongs to a house."""
    from moves import stand
    from scene import cart_at
    reach = lambda b: stand(b, handR=(7.6, -2.6, 2.8), handL=(3.6, 3.6, -5.4), lean=4)
    wave_ = lambda b: stand(b, handR=(1.6, -8.4, 8.6), elbowR=(0, -1, -.2), handL=(1.2, 6.4, -8.0))
    aim = lambda b: stand(b, handR=(6.8, -2.0, 2.0), handL=(8.2, 2.2, 2.2), lean=5)
    if "easel" in P:
        k = P.get("size", {}).get("easel", 1.5) / 1.5
        q = v.at(*P["easel"])
        posed(M4, "paint", reach, q + (RIGHT * (118 if houses.TABLE[0] < 95 else 184) + FRONT * 26) * k, 210, BLUE, 1.6 * k)
        tube_ = q + (RIGHT * 100 + FRONT * 26) * k
    if "inn" in P:                                          # four peoples at one table
        o = v.at(*P["inn"])
        for kind, x, y, head, team, key in ((VK, -38, -28, 315, BLUE, "sit"), (M4, -38, 6, 315, GREEN, "sit"), (T4, 0, -18, 135, YELLOW, "sit"), (R4, 0, 16, 135, RED, "sit"), (R4, -38, 30, 315, PURPLE, "sit")):
            posed(kind, key, seated, o + V((x, y, 2)), head, team, 1.35)
        man("s3-roman-servant", "walk_drink", 4, o + V((-56, 20, 0)), 20, WHITE, 1.4)
    if "monument" in P:
        k = P.get("size", {}).get("monument", .95)
        up_ = lambda b: stand(b, handR=(2.0, -4.8, 11.0), handL=(2.0, 4.8, 11.0), elbowR=(0, -1, .2), elbowL=(0, 1, .2), nod=-14)
        o = v.at(*P["monument"])
        posed(R4, "victor", up_, o + UP * 96 * k, 135, RED, 1.5 * k, looks=GOLD)
        c = thing("cup", cup)
        put(c, o + UP * (96 + 58) * k + (FRONT * 3) * k, size=1.15 * k)
        man("s3-asian-hunter", "walk", 1, spot(v, P, "monument", -70, 60), 300, GREEN)
    if "lookout" in P:
        posed(R4, "aim", aim, v.at(*P["lookout"]) + V((12, -10, 114)), 175, RED, 1.25)
    if "arena" in P:
        k = P.get("size", {}).get("arena", 1.08)
        o = v.at(*P["arena"])
        mover(v, "s4-roman-pikeman3", "fight", 5, o + (RIGHT * -20 + AWAY * 4) * k, 0, RED, 1.6)
        mover(v, "s4-viking-pikeman3", "fight", 0, o + (RIGHT * 26 + AWAY * -4) * k, 180, BLUE, 1.6)
        rng = random.Random(4)
        kinds = [(R4, RED), (VK, BLUE), (M4, GREEN), (T4, YELLOW), (R4, PURPLE), (VK, RED), (T4, BLUE), (M4, WHITE)]
        for row in range(1, 5):
            n = 9 + row * 2
            for i in range(n):
                if rng.random() < .42:
                    continue
                w = 45 + (i - (n - 1) / 2) * (190 if row < 3 else 170) / n
                a = polar(w, 104 * (.6 + row * .082) + 4)
                kind, team = rng.choice(kinds)
                up2 = rng.random() < .3
                posed(kind, "cheer" if up2 else "sit", (lambda b: seated(b, handR=(1.6, -6.4, 7.6), handL=(1.6, 6.4, 7.8))) if up2 else seated, o + V((a.x, a.y, 14 + row * 8)) * k, (180 + 45 - w - 90) % 360, team, 1.15)
    if "hq" in P:
        k = P.get("size", {}).get("hq", 1.12)
        o = v.at(*P["hq"])
        man("s4-roman-pikeman2", "walk", 0, o + V((-100, 34, 0)) * k, 135)
        man("s4-roman-pikeman2", "walk", 0, o + V((-100, -36, 0)) * k, 135)
        man(R4, "walk_plank", 3, o + V((-10, 10, 2)) * k, 135)
        man(R4, "walk_coal", 8, o + V((-46, -20, 2)) * k, 315)
        posed(R4, "wave", wave_, o + V((-66, 8, 2)) * k, 120, RED, 1.55)
    if "toolmaker" in P:
        mover(v, "s3-roman-vehiclemaker", "work", 6, v.at(*P["toolmaker"]) + V((-30, 30, 1)) * P.get("size", {}).get("toolmaker", 1), 0, RED, 1.5)
    if "table_land" in P:
        o = v.at(*P["table_land"])
        man("s3-roman-gardener", "work", 5, o + V((-66, 12, 0)), 330, GREEN, 1.5)
        posed(M4, "reach", reach, o + V((20, -70, 0)), 205, YELLOW, 1.5)
    if "lab" in P:
        o = v.at(*P["lab"])
        put(thing("automaton", automaton), spot(v, P, "lab", -96, 34), 38, 1.0)
        man("s3-roman-ammoman", "take", 3, spot(v, P, "lab", -136, 44), 340, RED, 1.35)
        man(AL, "mix", 6, spot(v, P, "lab", 40, 52), 250, BLUE, 1.45)
    if "store" in P:
        o = v.at(*P["store"])
        man(R4, "walk_coal", 2, o + V((-10, 14, 2)), 45)
        for n, x, y in (("casks", -28, 24), ("crates", 22, -26), ("sacks", -10, -36)):
            put(thing("pile-" + n, stacks, n, 0, 0), o + V((x, y, 1)))
    if "map_stall" in P:
        o = v.at(*P["map_stall"])
        man("s3-asian-servant", "walk", 0, o + V((-54, -4, 0)), 0, GREEN, 1.45)
        cart_at(o + V((8, -96, 0)), 178, BLUE, "asian", 1.25)
    if "gate" in P:
        man("s4-roman-pikeman1", "walk", 0, v.at(*P["gate"]) + V((-44, 30, 0)), 135)
    if "tablet" in P:
        man("s3-amazon-gardener", "work", 3, v.at(*P["tablet"]) + V((-26, 26, 0)), 330, PURPLE, 1.35)
    if "title" in P:                                        # one hangs the last letter, one gilds
        k = P.get("title_size", 1.0)
        o = v.at(*P["title"])
        posed(R4, "wave", wave_, o + (RIGHT * 322 + UP * 15 + AWAY * 2) * k, 200, RED, 1.4 * k)
    if "anna" in P:
        posed(R4, "wave", wave_, L.at(*P["anna"]), 100, RED, 1.7)
    if "second" in P:                                       # a white flag waits for the second player
        q = L.at(*P["second"])
        put(thing("flag-white", flagpole, tuple(w / 235 for w in BLUE), 1.2), q, size=1.5)
        put(thing("flag-red", flagpole, tuple(w / 235 for w in RED), .4), L.at(P["anna"][0] - 44 * v.scale / 1.5, P["anna"][1]), size=1.5)
    if "quay" in P:
        k = P.get("harbour_size", 1.2)
        man(R4, "walk_plank", 6, v.at(*P["quay"]) + V((16, 120, 1)) * k, 215)
        posed(R4, "wave", wave_, v.at(*P["quay"]) + V((10, 44, 1)) * k, 180, RED, 1.44)
    if "boat" in P:
        put(thing("boat", rowing_boat), v.at(*P["boat"]) - UP * 3, -45 + 8, 1.45)
        o = v.at(*P["boat"])
        posed(R4, "row", lambda b: seated(b, handL=(7, 6, -3), handR=(7, -6, -3)), o + (RIGHT * -28 + UP * 6) * 1.45, 180, RED, 1.5)


def cup():
    lathe("gilt", [(5, 0), (5.4, 1.4), (2, 3), (1.4, 7), (2.4, 9), (7, 13), (8.4, 19), (8.8, 24), (7.6, 24), (6, 14), (.1, 12)], 24, vary=0)
    for s in (-1, 1):
        bent("gilt", V((0, 0, 21)) + RIGHT * s * 8, V((0, 0, 18)) + RIGHT * s * 15, V((0, 0, 12)) + RIGHT * s * 6, 1.1, 8, vary=0)
