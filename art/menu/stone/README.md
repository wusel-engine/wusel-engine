# The masons' work: pictures of a menu look

Everything the look "Carved in stone" (`crates/wusel-skin-stone`) shows is made here by programs:
no pictures from elsewhere, no textures from files. Own work, GPL-3.0-or-later or CC-BY-SA-4.0.

| File | What |
|---|---|
| `mason.py` | the kit: stones with chipped edges, mouldings, columns, carving a settler or a building into a relief, materials, light, camera |
| `roman.py`, `viking.py`, `egyptian.py`, `mayan.py`, `trojan.py`, `asian.py`, `amazon.py` | one people each: materials, gate, hall, reliefs, the wall of the other pages. The ground plan is the same for all of them, so that every name lies at the same place |
| `pieces.py` | puts together what is rendered: `blender -b --python pieces.py -- OUT.png TRIBE KIND [samples] [scale %]`. Kinds: `gate`, `hall`, `painted`, `room`, `sheet`, `cloths`, `crew`, `medals`, `faces` |
| `pack.py` | trims the finished pictures, writes the WebP files of the crate and a table of places: `python3 pack.py FOLDER TRIBE… medals` (Python with Pillow). `room` becomes two files, the wall and the plinth below it, because the start page shows only the plinth; `CALM` evens out plates that are too restless to read on. `METHOD=2` before it is quick, for trying; without it the files are a tenth smaller |
| `kin.py` | plates, cloths and the room of a people who cut their stones like the Romans: the Roman pictures in its own colours, without Blender: `python3 kin.py FOLDER egyptian mayan trojan asian amazon`. (`room` in the module of a people makes a room of its own.) |
| `land.py` | the valley with a village in the gate and in the sky while no match runs behind the pages: `blender -b --python land.py -- FOLDER/land.png 16 100`, then `python3 pack.py FOLDER land` |
| `street.py` | the street with grass and a donkey cart before the building on the start page, the same for all peoples: `blender -b --python street.py -- FOLDER/street.png 6 100`, then `python3 pack.py FOLDER street`. (The cart is `art/people/cart.py`.) |
| `marks.py` | the signs on the stones (`marks.webp`), drawn without Blender |

Settlers, ships and houses come from `art/people/` and `art/buildings/`.

## Making all of it again

Blender 4.5, only its processor renderer (three threads: 2 to 25 minutes a picture). For each
people the kinds `gate hall painted room` with 5 to 8 samples and `crew` with 4 to 6, for the Romans
and the Vikings also `sheet cloths` (the others get theirs from `kin.py`), for the Romans `medals`,
all at a scale of 133 %, and `faces` (the heads once more, for the large plate of a campaign) at 240 %. The pictures go to one folder as
`TRIBE-KIND.png` (`painted` makes three), then `pack.py` reads that folder. Finally run
`cargo test -p wusel-skin-stone`: it finds missing pieces.

## The drawing

One unit is one pixel of a picture 1920 wide. The camera looks straight ahead and down by 14
degrees without perspective, so a piece looks the same wherever it stands; `Z(sy, y)` is the
height at which something in the depth `y` appears at the line `sy` of the picture. Shadows lie
on an invisible wall behind the pieces and are part of the pictures (`pack.py` takes the grain of
that wall out of them, which would be more than half of the files).

## Another people

Write a module like `egyptian.py`: `materials()` with the names of `roman.py`, then whatever is
different. `WALLS` says which material a plate, a rim or a stone has, `CREW` who works. Then add
it to `FOLKS` in `crates/wusel-skin-stone/src/sheet.rs` and to `folk_of` in `src/lib.rs`.
