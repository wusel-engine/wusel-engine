# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Places at the buildings of `iv.py`, as points of the models: how large the model is drawn, the foot of the flag on the
roof, the threshold, free ground for goods, where somebody works outside. The smoke is in the models themselves."""

SCALE = {"roman4-lab": 1.18, "viking4-lab": 1.14, "mayan4-lab": 1.1, "trojan4-lab": 1.1, "roman4-gems": 1, "viking4-gems": 1.2,
         "mayan4-gems": 1.16, "trojan4-gems": 1.22, "viking4-ammo": 1.08}
PLACES = {
    # name: flag, door, goods, work
    "roman4-store": ((77, 77, 118), (56, -9, 0), (0, 0, 0), (28, -9, 0)),
    "viking4-store": ((80, -50, 106), (46, 4, 0), (0, 0, 0), (28, 4, 0)),
    "mayan4-store": ((80, 77, 134), (52, 0, 0), (0, 0, 0), (28, 0, 0)),
    "trojan4-store": ((84, -48, 112), (56, 0, 0), (0, 0, 0), (28, 0, 0)),
    "roman4-gems": ((54, 52, 126), (-10, -2, 0), (-34, -34, 0), (-44, -2, 0)),
    "viking4-gems": ((28, -32, 104), (-8, 0, 0), (-44, 30, 0), (-46, -6, 0)),
    "mayan4-gems": ((44, 0, 112), (-22, 0, 0), (-52, -20, 0), (-52, 4, 0)),
    "trojan4-gems": ((40, 0, 106), (-12, 0, 0), (-60, 26, 0), (-52, 0, 0)),
    "roman4-lab": ((27, -4, 76), (-40, 4, 0), (-58, -16, 0), (-46, 8, 0)),
    "viking4-lab": ((26, -8, 82), (-14, -12, 0), (-74, 8, 0), (-36, -20, 0)),
    "mayan4-lab": ((44, 44, 124), (-14, 51, 0), (-60, 30, 0), (-46, -6, 0)),
    "trojan4-lab": ((24, 26, 96), (-6, 12, 0), (-62, 8, 0), (-24, -30, 0)),
    "viking4-ammo": ((28, -8, 82), (-6, 19, 0), (-34, -44, 0), (-60, -28, 0)),
    "roman4-vines": ((28, -5, 80), (-8, 8, 0), (-60, -34, 0), (-30, 4, 0)),
}
NAMES = "flag", "door", "goods", "work"


def places(name):
    """In pixels from the point of the building; the camera looks down by 42 degrees."""
    s = SCALE.get(name, 1)
    return {n: [round(s * .7071 * (x - y)), round(-s * (.4731 * (x + y) + .7431 * z))] for n, (x, y, z) in zip(NAMES, PLACES[name])}
