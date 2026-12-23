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
| `small4.py`, `places4.py` | Makes their pictures small; where flag, door, goods and work are |
| `pack.py` | Puts finished pictures into the crate and writes its table |

Needs Python 3.11 with numpy and Pillow, and Blender 4.5 for the hunter and the large pictures:

    python3 roman2.py OUT
    blender -b --python hunter3.py -- OUT house 4 40
    blender -b --python hunter3.py -- OUT frame 4 40
    python3 finish.py OUT/hunter3-house-x4.png OUT/hunter3-house-shadow.npy OUT/hunter3-house 4 1.1
    python3 finish.py OUT/hunter3-frame-x4.png OUT/hunter3-frame-shadow.npy OUT/hunter3-frame 4 1.1
    blender -b --python iv.py -- OUT roman4-store house 4 24
    blender -b --python iv.py -- OUT roman4-store frame 4 24
    python3 small4.py OUT roman4-store-house 4
    python3 pack.py OUT
    blender -b --python large.py -- OUT burner 4 40

The renderings at four times the size are not in the repository: these commands make them again.
The small pictures of The Settlers II are painted directly, not made from the large ones.
