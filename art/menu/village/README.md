# The village

Everything one sees in the look "village" of the menus (`crates/wusel-skin-village`) is made here with Blender 4.5
(Cycles) and Python: no picture was drawn or taken from anywhere. Houses, settlers and materials come from
`art/buildings` and are put together anew.

| File | What |
|---|---|
| `base.py`, `houses.py`, `crowd.py` | building blocks: walls, roofs, people in poses |
| `scene.py` | the village from above: `desktop()` and `phone()`, by day and in the evening |
| `camp.py`, `party.py` | the meeting place: figures in the twenty colours of players, banners, tents, fire |
| `sprites.py` | what moves: walkers, ship, smoke |
| `shell.py`, `rooms.py` | the rooms: a house whose front wall is gone, one function for each room |
| `signs.py` | boards, planks, paper: pictures that are cut in nine by the program |
| `letters.py` | the fonts, cut down to what is used |
| `batch.py`, `compose.py`, `mask.py`, `paste.py`, `dark.py` | several renders in one go, and what is done to them afterwards |
| `pack.py` | from the renders to the WebP files in `crates/wusel-skin-village/assets` |

    blender -b --python scene.py -- desktop day.png 100 14
    blender -b --python rooms.py -- inn inn.png 100 14        # `check` instead of a name builds all without a picture
    blender -b --python signs.py -- renders/ 24 [only=panel,slip]
    python3 pack.py renders ../../../crates/wusel-skin-village/assets signs

A room is 2400 x 1080; windows of 16:9 show the left 1920 pixels, everything right of the house is the land outside. The
middle of the back wall is calm: the boards of the page stand before it. What a room is about is at the lower left.

Licence of the scripts and of all pictures: GPL-3.0-or-later or CC-BY-SA-4.0, as you like, as for `art/buildings`.
Fonts in `fonts/`: Alegreya and Alegreya Sans, SIL Open Font License 1.1 (`fonts/OFL.txt`).
