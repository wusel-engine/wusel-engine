# SPDX-License-Identifier: GPL-3.0-or-later OR CC-BY-SA-4.0
"""How `finish4.py` makes the pictures of a tribe small, measured beside its buildings: light, contrast, fine detail."""
FOUR = dict(seam=.35, sharp=.3, shadow=128, bits=(5, 6, 5))
THREE = dict(seam=.2, sharp=.25, shadow=136, bits=(5, 5, 5))
LOOKS = dict(
    roman4=dict(FOUR, gain=1.22, black=.03, sharp=.25, color=1.0),
    mayan4=dict(FOUR, gain=1.22, black=.05),
    trojan4=dict(FOUR, gain=1.4, black=.1, sharp=.05, seam=.25, color=.9),
    egypt3=dict(THREE, color=1.25, sharp=.1),
    asian3=dict(THREE, gain=.84, gamma=1.05, color=1.2),
    amazon3=dict(THREE, gain=1.08, black=.01, sharp=.15))
