# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Buildings that the tribes of The Settlers IV do not have: storehouse, gems mine and laboratory of all four, the
Vikings' ammunition maker and the Romans' vine grower.
blender -b --python iv.py -- OUT NAME house|frame [times] [samples]      NAME: roman4-store, viking4-gems, …"""
import json
import os
import sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import four
import kit
import places4

TRIBES = dict(roman4=four.roman, viking4=four.viking, mayan4=four.mayan, trojan4=four.trojan)
FILES = dict(store="stores4", gems="gems4", lab="labs4", ammo="powder4", vines="vines4")

if __name__ == "__main__":
    args = sys.argv[sys.argv.index("--") + 1:]
    out, name, what = args[:3]
    times, samples = int(args[3]) if len(args) > 3 else 4, int(args[4]) if len(args) > 4 else 24
    tribe, kind = name.split("-")
    kit.reset()
    kit.seed(11)
    four.common()
    TRIBES[tribe]()
    four.NOTES.clear()
    getattr(__import__(FILES[kind]), tribe)(what == "frame")
    if what == "frame":                      # one looks through a frame
        kit.PILES.pop("dark", None)
    os.makedirs(out, exist_ok=True)
    size, corner, place = four.canvas()
    with open(f"{out}/{name}-{what}.json", "w") as f:
        notes = {k: [place(p) for p in v] for k, v in four.NOTES.items()}
        json.dump(dict(size=size, origin=corner, ground=places4.ground(name, kit.PILES), **notes), f)
    if times:                                 # 0: only the numbers
        kit.picture(out, f"{name}-{what}", size, corner, four.LIGHT4, times, samples)
