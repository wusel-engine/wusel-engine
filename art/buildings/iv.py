# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Buildings that the tribes of The Settlers IV do not have: storehouse, gems mine and laboratory of all four, the
Vikings' ammunition maker and the Romans' vine grower. And what the economy of The Settlers II needs besides: headquarters,
guard hut and the emplacement of the catapult, whose machine is in `../people/engines.py`; and the houses of the five trades
that its fans added; and the houses of Widelands' peoples (`wl4.py`).
blender -b --python iv.py -- OUT NAME[,NAME…] house|frame [times samples]      NAME: roman4-store, viking4-gems, …"""
import json
import os
import sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import four
import kit
import places4
import trades4
import wl4

TRIBES = dict(roman4=four.roman, viking4=four.viking, mayan4=four.mayan, trojan4=four.trojan, one4=four.roman)
FILES = dict(store="stores4", gems="gems4", lab="labs4", ammo="powder4", vines="vines4", head="heads4", guard="guards4", cata="cata4",
             skinner="skins4", tannery="skins4", leather="skins4", winery="wine4", vineyard="wine4", tent="tents4", castle="first4")
TRADES = "skinner", "tannery", "leather", "winery", "vineyard"
SCALED = ("head", "guard", "cata", "tent", "castle") + TRADES     # modelled in the lengths of the kit, built as large as places4 says


def make(out, name, what, times, samples):
    tribe, kind = name.split("-")
    kit.reset()
    kit.seed(11)
    four.common()
    TRIBES[tribe]()
    if kind in TRADES or kind == "tent":
        trades4.stuff()
    four.NOTES.clear()
    widelands = kind in wl4.NEEDS.get(tribe, ())
    four.warp.local = widelands or kind in SCALED
    if four.warp.local:
        kit.AT.append(kit.Matrix.Scale(places4.SCALE[name], 4))
    if widelands:
        wl4.PLACE.clear()
        wl4.build(tribe, kind, what == "frame")
        if what == "frame":                   # its places are read from the house; where a flag will be it need not know
            for n in "flag", "door":
                wl4.PLACE.setdefault(n, wl4.PLACE["middle"])
        places4.PLACES[name] = [wl4.PLACE[n] for n in ("middle", "flag", "door", "takes", "gives", "works")]
    else:
        getattr(__import__(FILES[kind]), f"{kind}_{tribe}" if kind in TRADES else tribe)(what == "frame")
    if what == "frame":                      # one looks through a frame
        kit.PILES.pop("dark", None)
    size, corner, place = four.canvas()
    notes = {k: [place(p) for p in v] for k, v in four.NOTES.items()}
    about = dict(size=size, origin=corner, ground=places4.ground(name, kit.PILES), **notes)
    if widelands:                             # the models of wl4.py say themselves where their places are
        about["places"] = places4.PLACES[name]
    with open(f"{out}/{name}-{what}.json", "w") as f:
        json.dump(about, f)
    if times:                                 # 0: only the numbers
        kit.picture(out, f"{name}-{what}", size, corner, four.LIGHT4, times, samples)


if __name__ == "__main__":
    out, names, what, *numbers = sys.argv[sys.argv.index("--") + 1:]
    os.makedirs(out, exist_ok=True)
    for name in names.split(","):
        make(out, name, what, *map(int, numbers or (4, 24)))
