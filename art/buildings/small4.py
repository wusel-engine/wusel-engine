# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""`finish4.py` for the buildings of `iv.py`: small4.py FOLDER NAME-house|frame TIMES [key=value…]"""
import sys
import numpy as np
import wl4_needs
from finish4 import fallen, small
from looks import FOUR, LOOKS
from PIL import Image

# light and contrast, measured beside the buildings of the tribe; for one building where it needs its own
TRIBE = dict(
    roman4=dict(FOUR, gain=1.12, black=.05, clay=.1),
    viking4=dict(FOUR, gain=1.55, black=.07, sharp=.55, seam=.4, color=1.0),
    mayan4=dict(FOUR, gain=1.02, black=.08, sharp=.3),
    trojan4=dict(FOUR, gain=1.12, black=.08, sharp=.25, seam=.3),
    one4=dict(FOUR, gain=1.12, black=.03, clay=.1, seam=.06, sharp=.12, edge=.76))
ONE = {
    "roman4-store": dict(gain=1.22, gamma=1.2),
    "viking4-store": dict(gain=1.25, gamma=1.1, sharp=.3, seam=.45),
    "mayan4-store": dict(gain=1.2, gamma=1.2, sharp=.25, seam=.4, color=.95),
    "trojan4-store": dict(gain=1.34, gamma=1.2, seam=.4, color=.9),
    "roman4-gems": dict(gain=1.3),
    "trojan4-gems": dict(gain=1.22),
    "trojan4-lab": dict(gain=1.22),
    "mayan4-gems": dict(gain=1.2),
    "mayan4-lab": dict(gain=1.25),
    "mayan4-head": dict(gain=1.24, gamma=1.1),
    "roman4-guard": dict(gain=1.32, black=.06, color=.88),
    "roman4-cata": dict(gain=1.2, black=.06, color=.85),
    "viking4-head": dict(gain=1.4),
    "viking4-guard": dict(gain=1.8),
    "viking4-cata": dict(gain=1.4),
    "viking4-tent": dict(gain=1.25, color=1.2),
    "mayan4-guard": dict(gain=1.2, gamma=1.1),
    "mayan4-cata": dict(gain=1.02, color=.9),
    "trojan4-head": dict(gain=1.18),
    "trojan4-guard": dict(gain=1.26, color=.82),
    "trojan4-cata": dict(gain=1.0),
    "roman4-skinner": dict(gain=1.02, color=.8),
    "roman4-tannery": dict(gain=1.04, color=.8),
    "roman4-leather": dict(color=.8),
    "roman4-winery": dict(gain=1.2, color=.85),
    "viking4-skinner": dict(gain=1.15, color=.95),
    "viking4-tannery": dict(gain=1.15, color=.95),
    "viking4-leather": dict(gain=1.35),
    "viking4-winery": dict(gain=1.35),
    "mayan4-skinner": dict(gain=1.25, gamma=1.05, color=.95),
    "mayan4-tannery": dict(color=.9),
    "mayan4-leather": dict(gain=1.25, gamma=1.08, color=.88),
    "mayan4-winery": dict(gain=1.35, gamma=1.15),
    "mayan4-vineyard": dict(gain=1.15, gamma=1.1),
    "trojan4-skinner": dict(gain=1.3, color=.9),
    "trojan4-tannery": dict(gain=1.4, gamma=1.15, color=.95),
    "trojan4-vineyard": dict(gain=1.35, gamma=1.15),
}
for one, its in dict(roman4=dict(gain=1.06, color=.83), viking4=dict(gain=1.35), mayan4=dict(gain=1.2, gamma=1.06, color=.92),
                     trojan4=dict(gain=1.26, gamma=1.06, color=.92)).items():
    for trade in wl4_needs.NEEDS[one]:
        ONE.setdefault(f"{one}-{trade}", its)
# What is half built, where it needs its own. The Vikings' trades have golden brown timber, as the farms, craftsmen and homes in
# the game; their mines, towers, stores and smiths have pale timber there. The Romans' is not toned down with their tiles.
FRAME = {}
for trade in ("skinner", "tannery", "leather", "winery", "vineyard"):
    FRAME[f"viking4-{trade}"] = dict(gain=.98, gamma=1.25, color=1.6, warm=(1, 1.03, 1))
    FRAME[f"roman4-{trade}"] = dict(gain=1.12, color=1.1)
for trade in wl4_needs.NEEDS["viking4"]:
    FRAME[f"viking4-{trade}"] = FRAME["viking4-skinner"]
for trade in wl4_needs.NEEDS["roman4"]:
    FRAME[f"roman4-{trade}"] = FRAME["roman4-skinner"]


def settings(name):
    """What `small` needs for a picture, `shadow` (how dark) and `clay` (see `fired`)."""
    building, what = name.rsplit("-", 1)
    if "-" not in building:  # the charcoal burners
        return dict(LOOKS[building])
    tribe = building.split("-")[0]
    options = dict(TRIBE[tribe], **ONE.get(building, {}))
    if what == "frame":
        options.update(FRAME.get(building, {}))
    return options


def fired(rgb, clay):
    """Tiles are red as burnt clay, without blue: at most `clay` of their red. (Toned down as a whole they became pink.)"""
    v = rgb.astype(float)
    r, g, b = v[..., 0], v[..., 1], v[..., 2]
    red = np.clip(((r - g) / np.maximum(r, 1) - .35) / .12, 0, 1) * (b <= g)
    v[..., 2] = b + (np.minimum(b, clay * r) - b) * red
    return v.round().astype(np.uint8)


def picture(folder, name, times, **more):
    """The small picture, where it is solid, and how dark its shadow is."""
    options = settings(name)
    options.update(more)
    dark, clay = int(options.pop("shadow")), options.pop("clay", 1)
    rgb, solid = small(folder, name, times, **options)
    if clay < 1:
        top = np.array([2 ** b - 1 for b in options["bits"]])
        rgb = np.round(np.round(fired(rgb, clay) / 255 * top) * 255 / top).astype(np.uint8)
    return rgb, solid, dark


if __name__ == "__main__":
    folder, name, times = sys.argv[1:4]
    rgb, solid, dark = picture(folder, name, int(times), **{k: float(v) for k, v in (a.split("=") for a in sys.argv[4:])})
    h, w = solid.shape
    Image.fromarray(np.dstack([rgb, np.where(solid, 255, 0).astype(np.uint8)])).save(f"{folder}/{name}.png")
    s = fallen(folder, name, h, w, solid)
    Image.fromarray(np.dstack([np.zeros((h, w, 3), np.uint8), np.where(s, dark, 0).astype(np.uint8)])).save(f"{folder}/{name}-shadow.png")
