# Houses that the 10th Anniversary lacks

The view in 3D (`crates/wusel-view-3d`) shows the houses of The Settlers II - 10th Anniversary, from the player's own copy.
Later versions of the second game and the other games have houses that it has not got. These programs make them for each of
its three peoples, the Romans, the Africans and the Chinese, so that they look as if they had always been there.

Every people of the other games is shown as one of these three (`crates/wusel-view-3d/src/terms.rs`, `Folk`), so a house made
here serves all of them. A house that the 10th Anniversary has is never made anew.

The shapes are our own, made up here. A surface is painted by naming a piece of one of the game's pictures (`paint.py`: which
picture and where in it); the pictures themselves are neither here nor in what comes out. The engine takes them from the
game when it shows the house (`crates/wusel-models-s2ng/src/painted.rs`), and the scaffold of a house being built from the
game's house that is most like it.

Licence: GPL-3.0-or-later or CC-BY-SA-4.0, as you like.

| File | What |
|---|---|
| `roman.py`, `african.py`, `chinese.py` | The houses of each people, under the words of the view in 3D |
| `roman_first.py` | The castle of the first game's knights and the tent of the second game's first mission |
| `roman_ruins.py` | What is left of a guardhouse, a tower and a castle: they stand on the second game's campaign maps |
| `roman_town.py`, `roman_country.py`, `roman_dark.py` | What the peoples of the fourth game need that are shown as Romans: where they live, are healed and trained, their temple and works; what they dig, grow, keep and trade; and the Dark Tribe's own |
| `african_town.py`, `african_country.py` | The same for the Mayans, who are shown as Africans |
| `african_crafts.py` | What the Egyptians and Amazons of the third game need besides: gems, honey, mead, a laboratory |
| `chinese_town.py`, `chinese_country.py` | The same for the Asians of the third game, who are shown as Chinese |
| `*_soldiers.py`, `*_makers.py`, `*_farms.py`, `*_crafts.py`, `roman_yards.py` | What the peoples of Widelands need besides, whose Empire, Barbarians and Frisians are shown as Romans, Amazons as Africans, Atlanteans as Chinese: where soldiers are made, trained and keep watch, workshops, farms, kitchens, yards |
| `kit.py` | What houses are built of: walls, beams, doors, roofs, barrels, cloths, what moves, where it smokes |
| `paint.py` | Pieces of the game's pictures: tiles, planks, plaster, straw … |
| `build.py` | Makes the files, and works out how much of the sky each place sees |

    blender -b --factory-startup --python build.py -- FOLDER                  # all houses, half a minute each
    blender -b --factory-startup --python build.py -- FOLDER roman-winery african

Each house is `FOLDER/houses/<people>-<house>.glb` with one mesh for each thing that moves, and a `.json` with how it moves,
where it smokes and where one goes in. With `WUSEL_DATA_3D=FOLDER` the engine shows them; players get them in the archive that
`../wild/pack.py` makes.

A field of the second game is 6 wide, a person 2.5 high, and the door looks along +z at x = 0. 1000 to 5000 triangles are
right for a house.
