# The village

Everything one sees in the look "village" of the menus (`crates/wusel-skin-village`) is made here with Blender 4.5
(Cycles) and Python: no picture was drawn or taken from anywhere. Houses, settlers and materials come from
`art/buildings` and are put together anew.

| File | What |
|---|---|
| `base.py`, `houses.py`, `crowd.py` | building blocks: walls, roofs, people in poses |
| `scene.py` | the village from above: `desktop()` and `phone()`, by day and in the evening |
| `camp.py`, `party.py` | the meeting place: figures in the twenty colours of players, banners, tents, fire |
| `guests.py` | whoever plays together, from behind at the long table of the inn |
| `walker.py` | the settler who walks to what somebody points at: eight headings, his clothes apart |
| `sprites.py`, `strips.py` | what moves (walkers, flags, ship), and from that sheet the strips and the `[moving …]` parts of `village.scene` |
| `near.py` | from the depth of a render (`scene.py … depth`) how near each point is: behind what a walking settler disappears |
| `glow.py` | from the outlines of the houses (`scene.py … mask=HOUSE`) the light round what somebody points at, and the `lit = …` lines |
| `shell.py`, `rooms.py` | the rooms: a house whose front wall is gone, one function for each room |
| `signs.py` | boards, planks, paper: pictures that are cut in nine by the program |
| `letters.py` | the fonts, cut down to what is used |
| `batch.py`, `compose.py`, `mask.py`, `paste.py`, `dark.py` | several renders in one go, and what is done to them afterwards |
| `pack.py` | from the renders to the WebP files in `crates/wusel-skin-village/assets`; calms the grass, and makes the wood of what is chosen darker than it was rendered |

    blender -b --python scene.py -- desktop day.png 150 12 more=320,0,320,120       # with land for 16:10 and 21:9
    blender -b --python scene.py -- phone phone.png 130 12 evening
    python3 pack.py day.png ../../../crates/wusel-skin-village/assets start 'start-*' 150
    blender -b --python scene.py -- desktop lamps.png 50 16 more=320,0,320,120 lamps       # the evening: only what the lamps light up,
    python3 pack.py lamps.png ../../../crates/wusel-skin-village/assets lamps 'start-lamps-*' 50 day.png 133 1977 912    # added to the darkened day; there is the fire
    python3 pack.py day.png ../../../crates/wusel-skin-village/assets painting 133 1016 92 1646 466    # what stands on the easel when there is no map to show
    blender -b --python rooms.py -- inn inn.png 100 14        # `check` instead of a name builds all without a picture
    blender -b --python guests.py -- guests.png 133 8          # then: pack.py guests ASSETS guests
    blender -b --python walker.py -- walker.png 14             # then: pack.py walker.png ASSETS walker
    blender -b --python signs.py -- renders/ 24 [only=panel,slip]
    python3 pack.py renders ../../../crates/wusel-skin-village/assets signs

A room is 2400 x 1080; windows of 16:9 show the left 1920 pixels, everything right of the house is the land outside. The
middle of the back wall is calm: the boards of the page stand before it. What a room is about is at the lower left.

Licence of the scripts and of all pictures: GPL-3.0-or-later or CC-BY-SA-4.0, as you like, as for `art/buildings`.
Fonts in `fonts/`: Alegreya and Alegreya Sans, SIL Open Font License 1.1 (`fonts/OFL.txt`).
