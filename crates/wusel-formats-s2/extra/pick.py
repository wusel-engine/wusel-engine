#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Makes `rttr.lst` from a copy of Return to the Roots: pick.py <s25client> <rttr.lst>

Takes the entries listed below out of its archives, byte for byte. `README.md` tells which
pictures these are and why the others are missing.
"""
import struct
import sys

BASE = "data/RTTR/assets/"
WINE, LEATHER = BASE + "addons/0x01000000/", BASE + "addons/0x01000001/"
WINE_BOBS, LEATHER_BOBS = BASE + "base/wine_bobs.lst", BASE + "base/leather_bobs.lst"
PILE = BASE + "base/charburner_bobs.lst"

# number in rttr.lst: (file, number there)
PICK = {}
for block, (folder, nation, first, whole) in enumerate(
    [(WINE, "ROM", 285, True), (WINE, "VIK", 285, True), (WINE, "JAP", 285, False), (LEATHER, "ROM", 265, True)]
):
    for winter, letter in enumerate(["", "W"]):
        for part in range(5):  # house, its shadow, skeleton, its shadow, open door
            if whole or part not in (2, 3):
                PICK[10 * block + 5 * winter + part] = (f"{folder}{letter}{nation}_Z.LST", first + part)
    PICK[40 + block] = (f"{folder}{nation}_ICON.LST", 7 if folder == WINE else 3)
# Grapes, wine, skins, leather, armour: in windows, at a flag, on a donkey or boat.
PICK |= {50: (WINE_BOBS, 525), 51: (WINE_BOBS, 528)}
PICK |= {52: (LEATHER_BOBS, 629), 53: (LEATHER_BOBS, 630), 54: (LEATHER_BOBS, 631)}
PICK |= {55: (WINE_BOBS, 532), 57: (LEATHER_BOBS, 636), 58: (LEATHER_BOBS, 638), 59: (LEATHER_BOBS, 640)}
PICK |= {60: (WINE_BOBS, 535), 62: (LEATHER_BOBS, 637), 63: (LEATHER_BOBS, 639), 64: (LEATHER_BOBS, 641)}
# Armour that is not wanted.
PICK[65] = (LEATHER_BOBS, 632)
# Two kinds of vines, five sizes each, then their shadows; the charburner's pile.
PICK |= {70 + n: (WINE_BOBS, 27 + n) for n in range(20)}
PICK |= {90 + n: (PILE, 25 + n) for n in range(27)}


def entries(data):
    """The raw bytes of each entry of an LST archive, with its type."""
    assert data[:2] == b"\x20\x4e"
    count, at, out = struct.unpack_from("<I", data, 2)[0], 6, []
    for _ in range(count):
        used, at = struct.unpack_from("<h", data, at)[0], at + 2
        if used != 1:
            out.append(None)
            continue
        kind = struct.unpack_from("<h", data, at)[0]
        start = at
        at += 2
        if kind in (2, 4, 7):
            at += 14 + 4 + struct.unpack_from("<I", data, at + 14)[0]
        elif kind == 14:
            at += 2 + 4 + struct.unpack_from("<I", data, at + 2)[0] + 16
        elif kind == 0:
            out.append(None)
            continue
        else:
            sys.exit(f"entry of type {kind}")
        out.append(data[start:at])
    return out


root, target = sys.argv[1], sys.argv[2]
files = {name: entries(open(f"{root}/{name}", "rb").read()) for name in sorted({p[0] for p in PICK.values()})}
out = b"\x20\x4e" + struct.pack("<I", max(PICK) + 1)
for n in range(max(PICK) + 1):
    raw = files[PICK[n][0]][PICK[n][1]] if n in PICK else None
    out += b"\x00\x00" if raw is None else b"\x01\x00" + raw
    if n in PICK and raw is None:
        sys.exit(f"{PICK[n]} is empty")
open(target, "wb").write(out)
print(len(PICK), "pictures,", len(out), "bytes")
