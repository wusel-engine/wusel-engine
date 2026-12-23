# Buildings

Programs that paint the pictures of `crates/wusel-drawings`: buildings that a tribe of the original games does not have, in
the manner of that tribe. The drawings are ours; nothing in them is copied, traced or cut out of a game. What was learned
from looking at the games is written down as numbers and rules in the programs: the angles of the walls, the colours of the
palette, how many pixels wide a roof tile, a door or a window is.

Licence: GPL-3.0-or-later or CC-BY-SA-4.0, as you like.

| File | What |
|---|---|
| `model.py` | Buildings as lists of flat polygons |
| `pixels.py` | Paints them pixel by pixel in the manner of The Settlers II; also shadow, wooden frame, snow |
| `roman2.py` | Charcoal burner, big residence, healer and laboratory of the Romans |
| `stage.py`, `hunter3.py`, `finish.py` | The hunter's hut for the Romans of The Settlers III: modelled and rendered with Blender, then made small |
| `large.py` | The houses of `roman2.py` large, with Blender |
| `four.py` | What the buildings for the tribes of The Settlers IV share, made with `kit.py`: materials of each tribe, walls, roofs, goods, glass, crystals |
| `iv.py` | Renders them; one file for each kind: `stores4.py` storehouse, `gems4.py` gems mine, `labs4.py` laboratory (all for the Romans, Vikings, Mayans and Trojans), `powder4.py` ammunition maker of the Vikings, `vines4.py` vine grower of the Romans |
| `small4.py`, `places4.py` | Make their pictures small, with light and contrast for each; where flag, door, piles and work are, and which cells of the map they cover, read off the model |
| `kit3.py` | Materials and parts for the peoples of The Settlers III: walls of blocks, slabs and plaster, tiled and shingled roofs, hoists, skins, horns |
| `mines3.py`, `hunters3.py` | Stone mines for the Romans, Egyptians, Asians and Amazons, hunters' huts for the last three, built with `kit3.py` |
| `kit.py`, `charcoal.py` | Charcoal burners for the Romans, Mayans and Trojans of The Settlers IV and the Egyptians, Asians and Amazons of The Settlers III, and the parts they are made of: single stones, sods, tiles, logs, coals, bent poles |
| `finish4.py`, `looks.py` | Make their renderings small; `looks.py` has the light and contrast of each tribe |
| `pack.py` | Puts finished pictures into the crate and writes its table |

Needs Python 3.11 with numpy and Pillow, and Blender 4.5 for the buildings of The Settlers III and IV and the large pictures:

    python3 roman2.py OUT
    blender -b --python hunter3.py -- OUT house 4 40
    blender -b --python hunter3.py -- OUT frame 4 40
    python3 finish.py OUT/hunter3-house-x4.png OUT/hunter3-house-shadow.npy OUT/hunter3-house 4 1.1
    python3 finish.py OUT/hunter3-frame-x4.png OUT/hunter3-frame-shadow.npy OUT/hunter3-frame 4 1.1
    blender -b --python iv.py -- OUT roman4-store house 4 24
    blender -b --python iv.py -- OUT roman4-store frame 4 24       # `house 0 0` writes only the numbers
    python3 small4.py OUT roman4-store-house 4
    blender -b --python mines3.py -- OUT egyptian house 4 40       # and roman, asian, amazon; house and frame
    python3 finish.py OUT/mine3-egyptian-house-x4.png OUT/mine3-egyptian-house-shadow.npy OUT/mine3-egyptian-house 4 .5 1.0
    blender -b --python hunters3.py -- OUT asian house 4 40       # writes hunter3-asian-house
    blender -b --python charcoal.py -- OUT mayan4 house 4 14      # and roman4, trojan4, egypt3, asian3, amazon3; house and frame
    python3 finish4.py OUT mayan4-house 4
    python3 pack.py OUT
    blender -b --python large.py -- OUT burner 4 40

`TURN=180` in the environment shows a building of `mines3.py` or `hunters3.py` from behind, `THREADS=2` renders with two threads.
`pack.py OUT NAME...` packs only these buildings. For The Settlers IV it also works out the ground plan, in cells of the map,
from what the model covers. The crate keeps the numbers of each building in a file beside its pictures, and
the table is written from these files: `pack.py -` writes it again, for example after a merge.

The renderings at four times the size are not in the repository: these commands make them again.
The small pictures of The Settlers II are painted directly, not made from the large ones.
