# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""Where people, goods and flags stand at the buildings which only The Settlers II knows, in the manner of The Settlers III
(heads3.py, guards3.py, cata3.py): pixels of the picture for one length of the model, then points of the model."""

CORNER = (140, 206)              # where the corner of the model lies in the canvas
# the middle of the house, which lies on the point of the map, the foot of the flag on the roof, the threshold, free ground for goods
PLACES = {
    "head_roman": (1.12, (28, 32, 0), (68, 17, 117), (28, -27, 0), (-14, -30, 0)),
    "head_egypt": (1.0, (42, 28, 0), (46, 45, 102), (42, -24, 0), (2, -44, 0)),
    "head_asian": (1.1, (31, 31, 0), (31, 31, 118), (31, -30, 0), (2, -36, 0)),
    "head_amazon": (1.1, (36, 36, 0), (36, 38, 101), (36, -22, 0), (6, -34, 0)),
    "guard_roman": (1.0, (21, 21, 0), (21, 21, 90), (21, -6, 0), (-2, -28, 0)),
    "guard_egypt": (1.0, (26, 26, 0), (29, 29, 78), (26, -6, 0), (4, -30, 0)),
    "guard_asian": (1.0, (20, 21, 0), (20, 21, 68), (20, -20, 0), (-4, -26, 0)),
    "guard_amazon": (1.0, (22, 28, 0), (24, 24, 74), (24, -14, 0), (0, -32, 0)),
    "cata_roman": (1.0, (30, 30, 0), (55, 55, 57), (25, -8, 0), (-2, -30, 0)),
    "cata_egypt": (1.0, (37, 37, 0), (57, 57, 51), (26, -6, 0), (0, -30, 0)),
    "cata_asian": (1.0, (30, 30, 0), (52, 52, 62), (27, -30, 0), (2, -30, 0)),
    "cata_amazon": (1.0, (33, 33, 0), (52, 52, 68), (27, -13, 0), (-2, -30, 0)),
}
# where each machine turns: a point on its deck
STAND = dict(cata_roman=(26, 27, 22), cata_egypt=(30, 30, 24), cata_asian=(26, 27, 24), cata_amazon=(33, 33, 23))
