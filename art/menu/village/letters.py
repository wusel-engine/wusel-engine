# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""The fonts of the look: one weight of Alegreya, Latin, Greek and Cyrillic only, with digits that
stand on the line. Prints how wide the letters of the first one are (src/pieces.rs).
Needs fontTools: letters.py OUT_FOLDER"""
import os
import sys

from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

HERE = os.path.dirname(os.path.abspath(__file__))
KEEP = [*range(0x20, 0x250), *range(0x370, 0x530), *range(0x2010, 0x2028), *range(0x2030, 0x203b), 0x20ac, 0x2116, 0x2122, 0x2190, 0x2191, 0x2192, 0x2193, 0x2212, 0x221e, 0x2248, 0x2260, 0x2264, 0x2265, 0xfb01, 0xfb02]


def digits(f):
    """The digits of the feature lnum become the usual ones."""
    t = f["GSUB"].table
    wanted = {i for r in t.FeatureList.FeatureRecord if r.FeatureTag == "lnum" for i in r.Feature.LookupListIndex}
    new = {}
    for i in wanted:
        for s in t.LookupList.Lookup[i].SubTable:
            s = getattr(s, "ExtSubTable", s)
            new.update(getattr(s, "mapping", {}))
    for c in f["cmap"].tables:
        for code, name in list(c.cmap.items()):
            if 0x30 <= code <= 0x39:
                c.cmap[code] = new.get(name, name)


def make(name, out, weight=None):
    f = TTFont(os.path.join(HERE, "fonts", name))
    if weight:
        f = instancer.instantiateVariableFont(f, {"wght": weight}, inplace=False)
    digits(f)
    o = subset.Options()
    o.layout_features, o.hinting, o.name_IDs, o.notdef_outline = [], False, ["*"], True
    o.drop_tables += ["GSUB", "GPOS", "GDEF", "DSIG", "STAT"]
    s = subset.Subsetter(o)
    s.populate(unicodes=KEEP)
    s.subset(f)
    f.save(out)
    print(out, os.path.getsize(out))
    return f


def widths(f, first, last):
    cmap, adv, em = f.getBestCmap(), f["hmtx"], f["head"].unitsPerEm
    return [round(adv[cmap[c]][0] * 100 / em) if c in cmap else 60 for c in range(first, last)]


if __name__ == "__main__":
    to = sys.argv[1]
    a = make("Alegreya-wght.ttf", os.path.join(to, "Alegreya-ExtraBold.ttf"), 800)
    b = make("AlegreyaSans-Medium.ttf", os.path.join(to, "AlegreyaSans-Medium.ttf"))
    make("AlegreyaSans-Bold.ttf", os.path.join(to, "AlegreyaSans-Bold.ttf"))
    for n, f in (("ALEGREYA", a), ("SANS", b)):
        print(n, widths(f, 0x20, 0x7f))
        print(n, "cyrillic", widths(f, 0x410, 0x450))
