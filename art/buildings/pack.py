# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Puts finished pictures into the crate `wusel-drawings`: pack.py FOLDER_WITH_THE_PICTURES [NAME...]

Without names it takes every building it finds in the folder. Beside the pictures of a building
the crate keeps their numbers in a small file; the table is written from all of these files, so
buildings that are already there stay. `pack.py -` only writes the tables. `pack.py FOLDER large [NAME...]`
takes the pictures of large4.py, which belong to buildings that are already there."""
import glob
import json
import os
import re
import sys
from PIL import Image
import places3
import places4
import wl4_needs

HOME = os.path.dirname(os.path.abspath(__file__))
CRATE = os.path.join(HOME, "..", "..", "crates", "wusel-drawings")
# picture's name in the folder, kind, manner
BUILDINGS = [("burner", "Charburner", "S2Romans"), ("residence", "Residence", "S2Romans"), ("healer", "Healer", "S2Romans"),
             ("laboratory", "Laboratory", "S2Romans"), ("hunter3", "Hunter", "S3Romans")]
BUILDINGS += [(f"hunter3-{who}", "Hunter", f"S3{who.title()}s") for who in ("egyptian", "amazon")]
BUILDINGS += [(f"mine3-{who}", "Stonemine", f"S3{who.title()}s") for who in ("roman", "egyptian", "asian", "amazon")]
BUILDINGS += [(name, "Charburner", manner) for name, manner in (("roman4", "S4Romans"), ("mayan4", "S4Mayans"), ("trojan4", "S4Trojans"),
                                                             ("egypt3", "S3Egyptians"), ("asian3", "S3Asians"), ("amazon3", "S3Amazons"))]
BUILDINGS += [(f"{tribe}4-{name}", kind, f"S4{tribe.title()}s") for name, kind in (("store", "Storehouse"), ("gems", "GemsMine"), ("lab", "Laboratory"))
              for tribe in ("roman", "viking", "mayan", "trojan")]
BUILDINGS += [("viking4-ammo", "AmmoMaker", "S4Vikings"), ("roman4-vines", "DrinkFarm", "S4Romans")]
BUILDINGS += [(f"{tribe}4-{name}", kind, f"S4{tribe.title()}s") for name, kind in (("head", "Headquarters"), ("guard", "GuardHut"), ("cata", "Catapult"), ("tent", "Tent"))
              for tribe in ("roman", "viking", "mayan", "trojan")]
# The houses of the extra trades of The Settlers II; the Romans' vineyard is the vine grower's (skins4.py, wine4.py).
TRADES = dict(skinner="Skinner", tannery="Tannery", leather="LeatherWorks", winery="Winery", vineyard="Vineyard")
BUILDINGS += [(f"{tribe}4-{name}", kind, f"S4{tribe.title()}s") for name, kind in TRADES.items()
              for tribe in ("roman", "viking", "mayan", "trojan") if (tribe, name) != ("roman", "vineyard")]
# What Widelands' Barbarians need, for the Vikings of The Settlers II (viking2.py).
VIKING2 = dict(charcoal="Charburner", reedyard="ReedYard", limekiln="LimeKiln", tavern="Tavern", inn="Inn", biginn="BigInn", barracks="Barracks",
               scouthut="ScoutHouse", deepmine="DeepMine", battlearena="Arena", trainingcamp="TrainingCamp", helmsmithy="ArmorSmithy", warmill="WarMill",
               microbrewery="SecondBrewery", weavingmill="WeavingMill", gamekeeper="Gamekeeper", ferryyard="FerryYard", market="Market", citadel="Citadel")
BUILDINGS += [(name, kind, "S2Vikings") for name, kind in VIKING2.items()]
# What its Empire needs, for the Romans (empire2.py).
EMPIRE2 = dict(etavern="Tavern", einn="Inn", eweaving="WeavingMill", emason="Stonemason", ewinery="Winery", esheep="SheepFarm", emarket="Market",
               eferry="FerryYard", ebarracks="Barracks", earena="Arena", ecolosseum="Colosseum", etraining="TrainingCamp", edeepmine="DeepMine",
               earmor="ArmorSmithy", escout="ScoutHouse", evineyard="Vineyard", eoutpost="Outpost", ebarrier="Barrier", ecastle="Citadel")
BUILDINGS += [(name, kind, "S2Romans") for name, kind in EMPIRE2.items()]
# What its Amazons need, for the Nubians (amazon2.py).
AMAZON2 = dict(acharcoal="Charburner", agarden="GardeningCentre", atraining="TrainingCamp", agathering="Arena", atailor="Tailor", arope="WeavingMill",
               afortress="Citadel", amarket="Market", ainitiation="Barracks", acocoa="DrinkFarm", ascout="ScoutHouse", acassava="SecondCrop",
               asmoke="Smokery", aliana="LianaCutter", araretrees="RareTrees", ararecut="RareTreeCutter", aferry="FerryYard", akeeper="Gamekeeper",
               acook="Cook", achocolate="SecondBrewery", afurnace="GoldSmelter", astone="StoneWorkshop", aobserve="HighTower", asentry="Sentry")
BUILDINGS += [(name, kind, "S2Nubians") for name, kind in AMAZON2.items()]
# What its Atlanteans need, for the Japanese (atlantean2.py).
ATLANTEAN2 = dict(jcharcoal="Charburner", jmarket="Market", jbarracks="Barracks", jblackroot="SecondCrop", jferry="FerryYard", jfish="FishBreeder",
                  jgold="GoldSpinner", jscout="ScoutHouse", jsmoke="Smokery", jspider="SpiderFarm", jweaving="WeavingMill", jarmor="ArmorSmithy",
                  jlabyrinth="TrainingCamp", jdungeon="Arena", jguard="Outpost", jtower="HighTower")
BUILDINGS += [(name, kind, "S2Japanese") for name, kind in ATLANTEAN2.items()]
# What its Frisians need, for the Vikings again, with walls of brick (frisian2.py).
FRISIAN2 = dict(foutpost="Outpost", fclaypit="ClayPit", fsmoke="Smokery", fbees="Beekeeper", fcoal="CoalBurner", fsewing="SewingRoom", faqua="FishBreeder",
                fberry="BerryFarm", fcollector="Collector", fdiker="Diker", fhoney="SecondBakery", frecycling="RecyclingCentre", ftailor="Tailor",
                ftower="HighTower", fwoodtower="Sentry")
BUILDINGS += [(name, kind, "S2Vikings") for name, kind in FRISIAN2.items()]
# What all of them need, for the tribes of The Settlers IV (wl4.py).
WIDELANDS4 = {f"{tribe}-{name}": wl4_needs.kind(name) for tribe, names in wl4_needs.NEEDS.items() for name in names}
BUILDINGS += [(name, kind, f"S4{name.split('4-')[0].title()}s") for name, kind in WIDELANDS4.items()]
KINDS = ["Charburner", "Residence", "Healer", "Laboratory", "Hunter", "Stonemine", "GemsMine", "AmmoMaker", "DrinkFarm", "Storehouse", "SulfurMine"]
FOLDER = dict(S2Romans="s2-romans", S2Vikings="s2-vikings", S2Nubians="s2-nubians", S2Japanese="s2-japanese", S3Romans="s3-romans", S3Egyptians="s3-egyptians", S3Asians="s3-asians", S3Amazons="s3-amazons",
              S4Romans="s4-romans", S4Vikings="s4-vikings", S4Mayans="s4-mayans", S4Trojans="s4-trojans")
PEOPLES = dict(roman="S3Romans", egyptian="S3Egyptians", asian="S3Asians", amazon="S3Amazons")
BUILDINGS += [("ammo_roman", "AmmoMaker", "S3Romans"), ("ammo_egypt", "AmmoMaker", "S3Egyptians"), ("ammo_amazon", "AmmoMaker", "S3Amazons"),
              ("vine_roman", "DrinkFarm", "S3Romans"), ("barley_egypt", "DrinkFarm", "S3Egyptians"),
              ("sulfur_roman", "SulfurMine", "S3Romans"), ("sulfur_egypt", "SulfurMine", "S3Egyptians")]
BUILDINGS += [("gems_roman", "GemsMine", "S3Romans"), ("gems_asian", "GemsMine", "S3Asians"), ("lab_roman", "Laboratory", "S3Romans"),
              ("lab_egypt", "Laboratory", "S3Egyptians"), ("lab_asian", "Laboratory", "S3Asians"), ("hunter_asian", "Hunter", "S3Asians")]
BUILDINGS += [(f"{name}_{who}", kind, manner) for name, kind in (("head", "Headquarters"), ("guard", "GuardHut"), ("cata", "Catapult"), ("tent", "Tent"))
              for who, manner in zip(("roman", "egypt", "asian", "amazon"), PEOPLES.values())]
BUILDINGS += [(f"{name}_{who}", kind, manner) for name, kind in TRADES.items()       # trades3.py; the Romans have vine_roman
              for who, manner in zip(("roman", "egypt", "asian", "amazon"), PEOPLES.values()) if (who, name) != ("roman", "vineyard")]
BUILDINGS += [(f"ornament-{who}{n}", f"Ornament{n}", manner) for who, manner in PEOPLES.items() for n in range(1, 13)]
KINDS += [f"Ornament{n}" for n in range(1, 13)] + ["Headquarters", "GuardHut", "Catapult"] + [k for k in VIKING2.values() if k != "Charburner"]
KINDS += ["Vineyard", "Winery", "SheepFarm", "Stonemason", "Colosseum", "Outpost", "Barrier"]
KINDS += ["GardeningCentre", "Tailor", "SecondCrop", "Smokery", "LianaCutter", "RareTrees", "RareTreeCutter"]
KINDS += ["FishBreeder", "SpiderFarm", "GoldSpinner"]
KINDS += ["ClayPit", "Beekeeper", "CoalBurner", "SewingRoom", "BerryFarm", "Collector", "Diker", "SecondBakery", "RecyclingCentre", "HighTower", "Sentry"]
KINDS += ["Cook", "GoldSmelter", "StoneWorkshop", "SiteStone"]
BUILDINGS += [("sitestone3", "SiteStone", "S3Romans"), ("sitestone4", "SiteStone", "S4Romans")]
KINDS += ["Skinner", "Tannery", "LeatherWorks", "Tent"]
KINDS += ["Castle"]
# The castle of the first game, one for all peoples of a look (first2.py, first3.py, first4.py).
BUILDINGS += [("first", "Castle", "S2Romans"), ("castle_roman", "Castle", "S3Romans"), ("one4-castle", "Castle", "S4Romans")]
CROPS = ["vine", "barley"]
STAGES = ["grow0", "grow1", "grow2", "grow3", "ripe", "harvested"]
# What lies on the land, with the number of stages, in the order of `land::Thing` (land2.py).
LAND = dict(blackroot=5, cassava=5, cocoa=4, pond=3, dike=1, blueberry=4, currantblack=4, currantred=4, hackberry=4, juniper=4, raspberry=4,
            seabuckthorn=4, stinktree=4, strawberry=4)
ORDER = ["house", "shadow", "frame", "frameshadow", "door", "winter", "winterdoor"]

LARGE = ["house", "frame"]                          # what there is at twice the size, too

PLACES = ["door", "takes", "gives", "works"]        # of a ground plan

# The pictures of The Settlers III share one canvas a building. Here: where the corner of the model lies in it and how many
# pixels one length of the model has (both as in `finish` of kit3.py); then points of the model: the middle of the house,
# which lies on the point of the map, the foot of the flag on the roof, the threshold, and free ground for goods.
CORNER = (92, 136)
MODELS = {
    "mine3-roman": (1.1, (17, 22, 0), (17, 47, 73), (-18, 24, 0), (-12, -4, 0)),
    "mine3-egyptian": (1.12, (22, 21, 0), (9, 33, 64), (-1, 24, 0), (-14, 2, 0)),
    "mine3-asian": (1.02, (20, 20, 0), (20, 20, 83), (-3, 17, 0), (-12, -8, 0)),
    "mine3-amazon": (1.1, (27, 27, 0), (27, 27, 83), (-24, 22, 0), (-6, -4, 0)),
    "hunter3-egyptian": (1.1, (23, 30, 0), (18, 43, 66), (-1, 43, 0), (-14, 12, 0)),
    "hunter3-amazon": (1.02, (28, 28, 0), (28, 28, 81), (4, 21, 0), (0, -6, 0)),
}
# The charcoal burners of charcoal.py, whose models have one pixel a length: the corner in the canvas, the same points, and
# where the smoke comes out. Those of The Settlers IV also have what covers the ground, as boxes (x0, y0, x1, y1) and rounds
# (x, y, radius), and the wishes for the piles of logs and coal and for the place at the mouth of the clamp.
BURNERS = {
    "egypt3": ((70, 140), [(15, 28, 0), (25, 25, 66), (-3, 24, 0), (2, -16, 0)], (74, 1, 69), None),
    "asian3": ((84, 132), [(15, 32, 0), (21, 14, 68), (-14, 28, 0), (-14, 4, 0)], (11, -27, 52), None),
    "amazon3": ((74, 116), [(8, 12, 0), (15, 11, 81), (15, -14, 0), (16, -26, 0)], (-24, 20, 43), None),
    "roman4": ((112, 162), [(17, 38, 0), (28, 6, 80), (30, -3, 0), (16, -44, 0)], (-29, 27, 56),
               ([(0, 0, 56, 64), (36, -47, 56, -15)], [(-29, 27, 33), (-12, -21, 14)], (30, -56), (-22, -44), (-46, -8))),
    "mayan4": ((134, 200), [(22, 38, 0), (15, 13, 79), (35, 0, 0), (24, -34, 0)], (-42, 29, 78),
               ([(0, 0, 81, 79), (-84, -13, 0, 70), (76, 11, 112, 59), (42, -34, 66, -9)], [(-1, -26, 17)], (46, -46), (20, -40), (-54, -22))),
    "trojan4": ((100, 162), [(21, 26, 0), (27, 6, 86), (-3, 22, 0), (-40, 28, 0)], (36, -33, 40),
                ([(0, 0, 54, 66), (-9, -60, 55, -6), (-24, 48, -8, 72)], [(-26, -4, 12)], (-32, 44), (-44, -12), (-20, -33))),
}
# The same for `works3.py` and `last3.py`, whose canvas is larger; the last point is the top of the chimney.
WORKS = {
    "ammo_roman": (1.0, (21, 27, 0), (21, 44, 60), (21, -2, 0), (-6, -20, 0), (30, 37, 73)),
    "ammo_egypt": (1.04, (22, 24, 0), (30, 30, 62), (23, -4, 0), (14, -44, 0), None),
    "ammo_amazon": (1.1, (24, 29, 0), (24, 52, 57), (22, -12, 0), (-32, -4, 0), (60, 44, 75)),
    "vine_roman": (1.0, (21, 28, 0), (21, 48, 68), (18, -12, 0), (8, -34, 0), (30, 41, 83)),
    "barley_egypt": (1.0, (26, 30, 0), (58, 34, 78), (19, -4, 0), (12, -30, 0), None),
    "sulfur_roman": (1.04, (20, 22, 0), (20, 30, 59), (-22, 23, 0), (4, -32, 0), (8, 59, 88)),
    "sulfur_egypt": (1.0, (28, 26, 0), (29, 50, 56), (28, -4, 0), (54, -28, 0), None),
    "gems_roman": (1.0, (27, 22, 0), (46, 22, 61), (-19, 7, 0), (-2, -26, 0), None),
    "lab_roman": (1.0, (28, 28, 0), (20, 14, 56), (19, -3, 0), (6, -30, 0), (58, 37, 82)),
    "lab_egypt": (1.06, (27, 27, 0), (31, 32, 64), (29, -14, 0), (56, -30, 0), None),
    "gems_asian": (1.0, (23, 23, 0), (23, 23, 90), (-18, 9, 0), (2, -26, 0), None),
    "lab_asian": (1.0, (24, 24, 0), (21, 26, 76), (16, -3, 0), (4, -30, 0), None),
    "hunter_asian": (1.0, (24, 26, 0), (22, 31, 74), (-5, 30, 0), (-8, -14, 0), None),
}


def small(im):
    """With a palette if its colours fit into one."""
    im = im.convert("RGBA")
    colors = im.getcolors(256)
    if not colors:
        return im, {}
    table = sorted(c for _, c in colors)
    out = Image.new("P", im.size)
    out.putpalette([v for c in table for v in c[:3]])
    at = {c: i for i, c in enumerate(table)}
    out.putdata([at[c] for c in im.getdata()])
    return out, dict(transparency=bytes(c[3] for c in table))


def pixel(unit, x, y, z, corner=CORNER):
    """Where a point of the model lies in the canvas; the camera looks down by 42 degrees."""
    return corner[0] + unit * .7071 * (x - y), corner[1] - unit * (.7431 * z + .4731 * (x + y))


def plan(corner, node, boxes, rounds, *wishes):
    """The ground plan for The Settlers IV, in its cells: a cell to the right is 24 pixels, one down 12 and half a cell left."""
    def model(x, y):
        across, up = (node[0] + 24 * (x - y / 2) - corner[0]) / .7071, (corner[1] - node[1] - 12 * y) / .4731
        return (up + across) / 2, (up - across) / 2

    def covered(x, y):
        a, b = model(x, y)
        return any(x0 <= a <= x1 and y0 <= b <= y1 for x0, y0, x1, y1 in boxes) or any((a - x0) ** 2 + (b - y0) ** 2 <= q * q for x0, y0, q in rounds)

    cells = [(x, y) for y in range(-9, 10) for x in range(-14, 15)]
    rows = {}
    for x, y in cells:
        if covered(x, y):
            rows.setdefault(y, []).append(x)
    rows = [[y, min(row), max(row)] for y, row in sorted(rows.items())]
    inside = lambda x, y: any(y == row and a <= x <= b for row, a, b in rows)
    free, places = [c for c in cells if not inside(*c)], []
    for wish in wishes:                       # the nearest free cell for each, no two at the same
        places.append(min((c for c in free if c not in places), key=lambda c: (lambda p: (p[0] - wish[0]) ** 2 + (p[1] - wish[1]) ** 2)(model(*c))))
    return dict(blocked=rows, **dict(zip(PLACES, map(list, places))))


def cut(src, name):
    """Pictures and numbers of a building of The Settlers III or IV, whose pictures are as large as the canvas."""
    if name in MODELS:
        unit, *points = MODELS[name]
        node, *spots = [[round(v) for v in pixel(unit, *p)] for p in points]
        spots = [[x - node[0], y - node[1]] for x, y in spots]
        about = dict(door_y=0, yard=dict(zip(("flag", "door", "goods"), spots)))
    elif name in BURNERS:
        corner, points, hole, ground = BURNERS[name]
        node, flag, door, goods, smoke = [[round(v) for v in pixel(1, *p, corner)] for p in (*points, hole)]
        spots = [[x - node[0], y - node[1]] for x, y in (flag, door, goods, smoke)]
        about = dict(door_y=0, smoke=[0, *spots.pop()], yard=dict(zip(("flag", "door", "goods"), spots)))
        if ground:
            boxes, rounds, *wishes = ground
            about["plan"] = plan(corner, node, boxes, rounds, points[2][:2], *wishes)
    elif name in places4.PLACES or name in WIDELANDS4:   # their models say themselves where they stand
        return cut4(src, name)
    elif name in WORKS:
        unit, *points = WORKS[name]
        node, *spots = [[round(v) for v in pixel(unit, *p, (108, 156))] for p in points if p]
        spots = [[x - node[0], y - node[1]] for x, y in spots]
        about = dict(door_y=0, yard=dict(zip(("flag", "door", "goods"), spots)))
        if len(spots) > 3:
            about["smoke"] = [0, *spots[3]]
    elif name in places3.PLACES:
        unit, *points = places3.PLACES[name]
        stand = [places3.STAND[name]] if name in places3.STAND else []
        tips = places3.TIPS.get(name, [])
        node, *spots = [[round(v) for v in pixel(unit, *p, places3.CORNERS.get(name, places3.CORNER))] for p in points + stand + tips]
        spots = [[x - node[0], y - node[1]] for x, y in spots]
        about = dict(door_y=0, yard=dict(zip(("flag", "door", "goods"), spots)))
        if stand:
            about["stand"] = spots[3]
        if tips:
            about["tips"] = spots[-len(tips):]
    elif name.startswith("ornament"):
        node, about = (72, 136), dict(door_y=0)
    elif name.startswith("sitestone"):       # there is no half-built one
        node, about = (45, 46), dict(door_y=0)
    else:
        node, about = (72, 87), dict(door_y=0, smoke=[0, -6, -62], yard=dict(flag=[32, -27], door=[25, 16], goods=[-18, 22]))
    pictures = {}
    for what, file in dict(house="house", shadow="house-shadow", frame="frame", frameshadow="frame-shadow").items():
        if name.startswith("sitestone") and what.startswith("frame"):
            continue
        im = Image.open(f"{src}/{name}-{file}.png").convert("RGBA")
        x, y, r, b = im.getchannel("A").getbbox()
        pictures[what] = im.crop((x, y, r, b))
        about[what] = [node[0] - x, node[1] - y]
    if name == "sitestone4":                 # the shadows of that game are a little lighter
        pictures["shadow"].putalpha(pictures["shadow"].getchannel("A").point(lambda v: 128 if v else 0))
    return pictures, about


def cut4(src, name):
    """The same for the buildings of iv.py, whose house and frame have a canvas of their own."""
    places4.learn(src, name)
    spots, pictures = places4.places(name), {}
    about = dict(door_y=0, yard=dict(flag=spots["flag"], door=spots["door"], goods=spots["gives"]))
    if name in places4.TIPS:
        about["tips"] = places4.tips(name)
    for what in ("house", "frame"):
        with open(f"{src}/{name}-{what}.json") as f:
            model = json.load(f)
        node = [round(a + b) for a, b in zip(model["origin"], places4.pixel(name, places4.PLACES[name][0]))]
        for part, file in ((what, what), ("shadow" if what == "house" else "frameshadow", f"{what}-shadow")):
            im = Image.open(f"{src}/{name}-{file}.png").convert("RGBA")
            x, y, r, b = im.getchannel("A").getbbox()
            pictures[part] = im.crop((x, y, r, b))
            about[part] = [node[0] - x, node[1] - y]
        if what == "house":
            about["plan"] = places4.plan(name, model["ground"])
            if "stand" in spots:
                about["stand"] = spots["stand"]
            if model.get("smoke"):
                x, y = model["smoke"][0]
                about["smoke"] = [0, round(x - node[0]), round(y - node[1])]
    return pictures, about


def settle(house, about):
    """A roof ends between two pixels: its flag stands on the nearest one that is drawn. Goods lie below the rocks."""
    alpha, (ox, oy) = house.convert("RGBA").getchannel("A"), about["house"]
    drawn = lambda x, y: 0 <= x + ox < house.width and 0 <= y + oy < house.height and alpha.getpixel((x + ox, y + oy)) > 0
    near = sorted(((i, j) for i in range(-3, 4) for j in range(-1, 6)), key=lambda d: d[0] ** 2 + d[1] ** 2)
    about["tips"] = [next([x + i, y + j] for i, j in near if drawn(x + i, y + j)) for x, y in about["tips"]]
    about["yard"]["flag"] = about["tips"][0]
    x, y = about["yard"]["goods"]
    about["yard"]["goods"] = [x, next(v for v in range(y, y + 20) if not drawn(x, v)) + 1]


def take(src, name, kind, manner):
    folder = f"{CRATE}/pictures/{FOLDER[manner]}"
    os.makedirs(folder, exist_ok=True)
    if manner.startswith("S2"):
        with open(f"{src}/{name}.json") as f:
            about = json.load(f)
        pictures = {what: Image.open(f"{src}/{name}-{what}.png") for what in ORDER if what in about}
    else:
        pictures, about = cut(src, name)
    if "tips" in about:
        settle(pictures["house"], about)
    for what, im in pictures.items():
        im, extra = small(im)
        im.save(f"{folder}/{kind.lower()}-{what}.png", optimize=True, **extra)
    with open(f"{folder}/{kind.lower()}.json", "w") as f:
        json.dump(about, f)
        f.write("\n")


def fields(src):
    """The plants of the fields: a picture and a shadow for every stage."""
    folder, about = f"{CRATE}/pictures/fields", {}
    os.makedirs(folder, exist_ok=True)
    for crop in CROPS:
        for stage in STAGES:
            for what in ("", "-shadow"):
                im = Image.open(f"{src}/field-{crop}-{stage}{what}.png").convert("RGBA")
                x, y, r, b = im.getchannel("A").getbbox()
                im, extra = small(im.crop((x, y, r, b)))
                im.save(f"{folder}/{crop}-{stage}{what}.png", optimize=True, **extra)
                about[f"{crop}-{stage}{what}"] = [40 - x, 58 - y]
    with open(f"{folder}/fields.json", "w") as f:
        json.dump(about, f)
        f.write("\n")


def land(src):
    """Plants, ponds and dikes on the land, and the table of them."""
    folder, about = f"{CRATE}/pictures/land", {}
    os.makedirs(folder, exist_ok=True)
    for name in [f"{thing}{stage}" for thing, stages in LAND.items() for stage in range(stages)]:
        with open(f"{src}/{name}.json") as f:
            about[name] = json.load(f)
        for what in ("", "-shadow"):
            im, extra = small(Image.open(f"{src}/{name}{what}.png"))
            im.save(f"{folder}/{name}{what}.png", optimize=True, **extra)
    # (a table for each thing: a constant must not borrow what is decoded later)
    tables = "".join(f"#[rustfmt::skip]\nstatic {thing.upper()}: [Picture; {2 * stages}] = [\n" + "".join(
        f"    Picture::new(include_bytes!(\"../pictures/land/{thing}{stage}{what}.png\"), "
        f"[{', '.join(map(str, about[f'{thing}{stage}'][key]))}], {str(bool(what)).lower()}),\n"
        for stage in range(stages) for what, key in (("", "plant"), ("-shadow", "shadow"))) + "];\n\n" for thing, stages in LAND.items())
    rows = "".join(f"    &{thing.upper()},\n" for thing in LAND)
    with open(f"{CRATE}/src/land_table.rs", "w") as f:
        f.write("// SPDX-License-Identifier: GPL-3.0-or-later\n\n//! Written by `art/buildings/pack.py`.\n\nuse crate::Picture;\n\n"
                f"{tables}/// For each thing its stages, each with its shadow.\npub static LAND: [&[Picture]; {len(LAND)}] = [\n{rows}];\n")


def node_of(src, name, what):
    """Where the point of a building of The Settlers IV lies in the canvas of its house or frame."""
    if name in BURNERS:
        corner, points = BURNERS[name][:2]
        return [round(v) for v in pixel(1, *points[0], corner)]
    places4.learn(src, name)
    with open(f"{src}/{name}-{what}.json") as f:
        model = json.load(f)
    return [round(a + b) for a, b in zip(model["origin"], places4.pixel(name, places4.PLACES[name][0]))]


def large(src, names):
    """Houses and frames of The Settlers IV at twice the size, each in one picture with its shadow."""
    for name, kind, manner in BUILDINGS:
        files = [f"{src}/{name}-{what}-large.png" for what in LARGE]
        if not manner.startswith("S4") or names and name not in names or not all(map(os.path.exists, files)):
            continue
        folder, about = f"{CRATE}/pictures/{FOLDER[manner]}/large", {}
        os.makedirs(folder, exist_ok=True)
        for what, file in zip(LARGE, files):
            ground = Image.open(file.replace("-large.png", "-large-shadow.png")).convert("RGBA")
            im = Image.alpha_composite(ground, Image.open(file).convert("RGBA"))
            x, y, r, b = im.getchannel("A").point(lambda a: 255 * (a > 4)).getbbox()
            node = node_of(src, name, what)
            im.crop((x, y, r, b)).save(f"{folder}/{kind.lower()}-{what}.png", optimize=True)
            about[what] = [2 * node[0] - x, 2 * node[1] - y]
        with open(f"{folder}/{kind.lower()}.json", "w") as f:
            json.dump(about, f)
            f.write("\n")
        print(name)


def large_table():
    statics, rows = [], []
    for manner, folder in FOLDER.items():
        for kind in KINDS:
            path = f"{CRATE}/pictures/{folder}/large/{kind.lower()}.json"
            if not os.path.exists(path):
                continue
            with open(path) as f:
                about = json.load(f)
            own = f"{folder}_{kind}".replace("-", "_").upper()
            pictures = "".join(f"    Picture::packed(packed!(\"pictures/{folder}/large/{kind.lower()}-{what}.png\"), "
                               f"[{about[what][0]}, {about[what][1]}], false),\n" for what in LARGE)
            statics.append(f"#[rustfmt::skip]\nstatic {own}: [Picture; {len(LARGE)}] = [\n{pictures}];\n")
            rows.append(f"    (Kind::{rust(kind)}, Manner::{manner}, &{own}),\n")
    with open(f"{CRATE}/src/large_table.rs", "w") as f:
        f.write("// SPDX-License-Identifier: GPL-3.0-or-later\n\n//! Written by `art/buildings/pack.py`.\n\n"
                "use crate::pack::packed;\nuse crate::{Kind, Manner, Picture};\n\n" + "\n".join(statics) +
                f"\n/// The house and the frame of a building, with their shadows.\npub static ALL: [(Kind, Manner, &[Picture; {len(LARGE)}]); {len(rows)}] = [\n{''.join(rows)}];\n")


def rust(kind):
    return re.sub(r"^Ornament(\d+)$", r"Ornament(\1)", kind)


def table():
    rows, statics = [], []
    for manner, folder in FOLDER.items():
        for kind in KINDS:
            path = f"{CRATE}/pictures/{folder}/{kind.lower()}.json"
            if not os.path.exists(path):
                continue
            with open(path) as f:
                about = json.load(f)
            own = f"{folder}_{kind}".replace("-", "_").upper()
            pictures = [f"    Picture::new(include_bytes!(\"../pictures/{folder}/{kind.lower()}-{what}.png\"), "
                        f"[{about[what][0]}, {about[what][1]}], {str('shadow' in what).lower()}),\n" for what in ORDER if what in about]
            smoke, yard = about.get("smoke"), about.get("yard")
            smoke = f"Some(({smoke[0]}, [{smoke[1]}, {smoke[2]}]))" if smoke else "None"
            yard = f"Some(Yard {{ {', '.join(f'{k}: [{x}, {y}]' for k, (x, y) in yard.items())} }})" if yard else "None"
            stand = "Some([{}, {}])".format(*about["stand"]) if "stand" in about else "None"
            tips = ", ".join(f"[{x}, {y}]" for x, y in about.get("tips", []))
            plan = "None"
            if "plan" in about:
                cells = about["plan"]
                ground = ", ".join(f"({y}, {a}, {b})" for y, a, b in cells["blocked"])
                plan = f"Some(Plan {{ blocked: &[{ground}], {', '.join(f'{k}: [{x}, {y}]' for k in PLACES for x, y in [cells[k]])} }})"
            statics.append(f"#[rustfmt::skip]\nstatic {own}: [Picture; {len(pictures)}] = [\n{''.join(pictures)}];\n")
            rows.append(f"    Art {{\n        kind: Kind::{rust(kind)},\n        manner: Manner::{manner},\n        pictures: &{own},\n"
                        f"        snow: {str('winter' in about).lower()},\n        door_y: {about['door_y']},\n        smoke: {smoke},\n"
                        f"        yard: {yard},\n        plan: {plan},\n        stand: {stand},\n        tips: &[{tips}],\n    }},\n")
    with open(f"{CRATE}/src/table.rs", "w") as f:
        f.write("// SPDX-License-Identifier: GPL-3.0-or-later\n\n//! Written by `art/buildings/pack.py`.\n\n"
                "use crate::{Art, Kind, Manner, Picture, Plan, Yard};\n\n" + "\n".join(statics) +
                f"\npub static ALL: [Art; {len(rows)}] = [\n{''.join(rows)}];\n")
        with open(f"{CRATE}/pictures/fields/fields.json") as g:
            about = json.load(g)
        plants = "".join("    [\n" + "".join(
            f"        Picture::new(include_bytes!(\"../pictures/fields/{crop}-{stage}{what}.png\"), "
            f"[{about[f'{crop}-{stage}{what}'][0]}, {about[f'{crop}-{stage}{what}'][1]}], {str(bool(what)).lower()}),\n"
            for stage in STAGES for what in ("", "-shadow")) + "    ],\n" for crop in CROPS)
        f.write(f"\n/// For each crop its stages, each with its shadow.\n#[rustfmt::skip]\npub static FIELDS: [[Picture; {2 * len(STAGES)}]; {len(CROPS)}] = [\n{plants}];\n")


if __name__ == "__main__":
    src, names = sys.argv[1], sys.argv[2:]
    if names[:1] == ["large"]:
        large(src, names[1:])
        large_table()
        sys.exit()
    for name, kind, manner in BUILDINGS if src != "-" else []:
        if name in names or not names and glob.glob(f"{src}/{name}-house.png"):
            take(src, name, kind, manner)
            print(name)
    if src != "-" and (names and "fields" in names or not names and glob.glob(f"{src}/field-*-ripe.png")):
        fields(src)
        print("fields")
    if src != "-" and (names and "land" in names or not names and os.path.exists(f"{src}/blackroot0.png")):
        land(src)
        print("land")
    table()
    large_table()
