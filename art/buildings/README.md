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
| `viking2.py` | What the Barbarians of Widelands need, among the Vikings of The Settlers II: reed yard, lime kiln, tavern, two inns, charcoal burner, barracks, scout's hut, deep mine, arena, training camp, helm smithy, war mill, micro brewery, weaving mill, gamekeeper, ferry yard, market, citadel |
| `empire2.py` | What the Empire of Widelands needs, among the Romans of The Settlers II: tavern, inn, weaving mill, stonemason, winery, vineyard, sheep farm, market, ferry yard, barracks, arena, colosseum, training camp, deep mine, armour smithy, scout's house, outpost, barrier, castle |
| `amazon2.py` | What the Amazons of Widelands need, among the Nubians of The Settlers II: charcoal kilns, gardening centre, training camp, gathering hall, tailor, rope weaver, fortress, market, initiation site, cocoa farm, scout's tower, cassava farm, smokery, liana cutter, garden of rare trees, their cutter, ferry yard, gamekeeper, cook, chocolate brewery, gold furnace, stone workshop, observation tower and treetop sentry |
| `atlantean2.py` | What the Atlanteans of Widelands need, among the Japanese of The Settlers II: market, barracks, blackroot farm, charcoal kiln, ferry yard, fish breeder, gold spinning mill, scout's house, smokery, spider farm, weaving mill, armour smithy, labyrinth and dungeon, the two training sites, guard hall and high tower. Roofs that hang through come from `roof`, walls with posts and a roof from `house` |
| `frisian2.py` | What the Frisians of Widelands need, among the Vikings of The Settlers II, with walls of brick: outpost, clay pit, smokery, beekeeper, charcoal burner, sewing room, aqua farm, berry farm, collector, dike builder, honey bread bakery, recycling centre, tailor, tower and wooden tower. Gables with steps come from `steps` |
| `land2.py` | What grows and lies on the land of Widelands, in the manner of The Settlers II: fields of blackroot and cassava, cocoa trees, ponds, a dike and nine kinds of berry bushes, each in all its stages |
| `stage.py`, `hunter3.py`, `finish.py` | The hunter's hut for the Romans of The Settlers III: modelled and rendered with Blender, then made small |
| `large.py` | The houses of `roman2.py` large, with Blender |
| `four.py` | What the buildings for the tribes of The Settlers IV share, made with `kit.py`: materials of each tribe, walls, roofs, goods, glass, crystals |
| `iv.py` | Renders them; one file for each kind: `stores4.py` storehouse, `gems4.py` gems mine, `labs4.py` laboratory (all for the Romans, Vikings, Mayans and Trojans), `powder4.py` ammunition maker of the Vikings, `vines4.py` vine grower of the Romans; what only The Settlers II knows, for all four: `heads4.py` headquarters, `guards4.py` guard hut, `cata4.py` emplacement of a catapult (its machine is a figure, `../people/engines.py`) |
| `tents4.py`, `tents3.py` | The tent of those who have only just landed, in place of the headquarters: for all four tribes of The Settlers IV and all four peoples of The Settlers III. Striped or patterned cloth over poles, its entrance held up so that it can be seen from above. Around it a yard of trodden ground with a low fence in the manner of each people: stakes for Romans and Vikings, bundled canes for the Mayans, woven hurdles for the Trojans, a wall of mud bricks for the Egyptians, bamboo for the Asians, stretched hides for the Amazons |
| `first.py`, `first2.py`, `first3.py`, `first4.py` | The castle with which a match of The Settlers I begins, for all peoples of The Settlers II, III and IV alike: its plan in numbers, made up from a description in words, and one program for each manner |
| `yards.py` | The outline of such a yard, in numbers only: where its fence runs, the gap before the entrance and the path that leads out of it |
| `trades4.py`, `skins4.py`, `wine4.py` | The trades that fans added to The Settlers II, for the tribes of The Settlers IV: skinner, tannery and leather works, winery and vineyard (that of the Romans is in `vines4.py`). `trades4.py` has their parts: hides in frames and over poles, vats and basins of tan, leather armour, presses, vines, a small house for each tribe |
| `small4.py`, `places4.py` | Make their pictures small, with light and contrast for each; where flag, door, piles and work are, and which cells of the map they cover, read off the model |
| `large4.py` | The same renderings at twice the size, for players who use high resolution graphics: as painted with a brush, with wavering lines, dabs along each stone and board and no gloss. Every material gets the light and colour it has in the small picture (a test of the crate compares both). A picture has about 200 kB; `pack.py OUT large` takes them |
| `kit3.py` | Materials and parts for the peoples of The Settlers III: walls of blocks, slabs and plaster, tiled and shingled roofs, hoists, skins, horns |
| `mines3.py`, `hunters3.py` | Stone mines for the Romans, Egyptians, Asians and Amazons, hunters' huts for the Egyptians and Amazons, built with `kit3.py` |
| `kit.py`, `charcoal.py` | Charcoal burners for the Romans, Mayans and Trojans of The Settlers IV and the Egyptians, Asians and Amazons of The Settlers III, and the parts they are made of: single stones, sods, tiles, logs, coals, bent poles |
| `finish4.py`, `looks.py` | Make their renderings small; `looks.py` has the light and contrast of each tribe |
| `parts3.py`, `garden3.py` | More parts: turned shapes, round walls of bricks, vaults, metal; leaves, flowers, columns, figures, a scaffold for what is half built |
| `works3.py` | For The Settlers III: makers of ammunition (Romans, Egyptians, Amazons), vine grower (Romans), barley farm (Egyptians), sulfur mines (Romans, Egyptians) |
| `last3.py` | For The Settlers III: gems mines (Romans, Asians), laboratories (Romans, Egyptians, Asians), the hunter's hut of the Asians |
| `heads3.py`, `guards3.py`, `cata3.py` | What only The Settlers II knows, for all four peoples of The Settlers III: headquarters, guard hut, emplacement of a catapult (its machine is a figure, `../people/engines3.py`) |
| `trades3.py` | The same trades as in `trades4.py` for the peoples of The Settlers III: skinner, tannery, leather works, winery and vineyard (that of the Romans is `vine_roman` in `works3.py`) |
| `places3.py` | Where flag, door, goods and machine are at them |
| `fields3.py` | The plants of the two growers: vines and barley, six stages each |
| `ornaments3.py` | Twelve ornaments for each of the four peoples of The Settlers III |
| `sitestone.py` | The first stone of a new building, for The Settlers III and IV: the sites of the first two games begin with one |
| `wl4.py`, `wlparts4.py`, `wl4_needs.py` | What the peoples of Widelands need, among the tribes of The Settlers IV: the Empire's houses for the Romans, those of the Barbarians and Frisians for the Vikings, the Amazons' for the Mayans, the Atlanteans' for the Trojans. Every trade is written once and built in the manner of the tribe; `wl4_needs.py` lists who gets what |
| `glb4.py`, `small_glb4.py` | Wares, plants and ponds of Widelands for the look of The Settlers IV: pictures of our models for the view in 3D (`../wild`), and the sheets made of them |
| `beasts4.py` | The pack animals of Widelands in the same way, in all directions |
| `pack.py` | Puts finished pictures into the crate and writes its table |

Needs Python 3.11 with numpy and Pillow, and Blender 4.5 for the buildings of The Settlers III and IV and the large pictures
(`iv.py` needs Pillow in Blender's own Python: `python3 -m pip install --only-binary=:all: --python-version 3.11 --target
BLENDER/4.5/python/lib/python3.11/site-packages pillow`):

    python3 roman2.py OUT
    python3 viking2.py OUT                                        # or with names: reedyard tavern ...
    python3 empire2.py OUT
    python3 amazon2.py OUT
    python3 atlantean2.py OUT
    python3 frisian2.py OUT
    python3 land2.py OUT                                          # or with names: cocoa pond ...; `pack.py OUT land` packs them
    blender -b --python hunter3.py -- OUT house 4 40
    blender -b --python hunter3.py -- OUT frame 4 40
    python3 finish.py OUT/hunter3-house-x4.png OUT/hunter3-house-shadow.npy OUT/hunter3-house 4 1.1
    python3 finish.py OUT/hunter3-frame-x4.png OUT/hunter3-frame-shadow.npy OUT/hunter3-frame 4 1.1
    blender -b --python iv.py -- OUT roman4-store house 4 24
    blender -b --python iv.py -- OUT roman4-store frame 4 24       # `house 0 0` writes only the numbers
    python3 small4.py OUT roman4-store-house 4
    python3 large4.py OUT roman4-lab-house 8                      # needs `house 8 24` of iv.py
    python3 small4.py OUT roman4-tent-house 8                     # with a large picture: the small one of the same rendering, or thin things differ in light
    blender -b --python mines3.py -- OUT egyptian house 4 40       # and roman, asian, amazon; house and frame
    python3 finish.py OUT/mine3-egyptian-house-x4.png OUT/mine3-egyptian-house-shadow.npy OUT/mine3-egyptian-house 4 .5 1.0
    blender -b --python hunters3.py -- OUT amazon house 4 40      # and egyptian; writes hunter3-amazon-house
    blender -b --python charcoal.py -- OUT mayan4 house 4 14      # and roman4, trojan4, egypt3, asian3, amazon3; house and frame
    python3 finish4.py OUT mayan4-house 4
    blender -b --python works3.py -- OUT ammo_roman house 4 40     # and the names in UNIT; house and frame
    blender -b --python last3.py -- OUT gems_roman,lab_roman house 4 40   # one or several of the names in UNIT; house and frame
    blender -b --python heads3.py -- OUT head_roman house 4 24    # and guards3.py, cata3.py: guard_asian, cata_egypt ...; house and frame
    blender -b --python tents3.py -- OUT tent_roman house 4 24   # house and frame; `finish.py` with the numbers below
    python3 first2.py OUT                                         # `pack.py OUT first` packs it
    blender -b --python first3.py -- OUT castle_roman house 4 20  # house and frame; `finish.py` with the numbers below
    blender -b --python iv.py -- OUT one4-castle house 8 10       # house and frame; then small4.py and large4.py
    blender -b --python iv.py -- OUT viking4-big_inn house 4 24   # the houses of `wl4.py`, house and frame; then small4.py and large4.py
    blender -b --factory-startup --python glb4.py -- MODELS OUT   # then `small_glb4.py OUT ../../crates/wusel-drawings`
    blender -b --factory-startup --python beasts4.py -- MODELS OUT  # then `beasts4.py OUT ../../crates/wusel-drawings` without Blender
    blender -b --python ornaments3.py -- OUT roman house 4 30 1,5  # writes ornament-roman1-house; without numbers all twelve
    blender -b --python sitestone.py -- OUT sitestone3 8 40       # and sitestone4; `finish.py` with 8 .6
    blender -b --python fields3.py -- OUT vine 4 30                # and barley; writes field-vine-ripe and so on
    python3 pack.py OUT
    blender -b --python large.py -- OUT burner 4 40

`TURN=180` in the environment shows a building of `mines3.py` or `hunters3.py` from behind, `THREADS=2` renders with two threads.
`finish.py` takes sharpness, gain, gamma, colour and hue as its last numbers. The hue pulls sunlit and shaded stone of the Egyptians
together. What the buildings of `works3.py` and `last3.py` were made with, houses and frames alike:

| Building | Numbers |
|---|---|
| ammo_roman | .8 |
| ammo_egypt | .5 1.0 1.12 1.12 33 |
| ammo_amazon | 1.0 1.0 1.05 .95 |
| vine_roman | .55 1.05 1.14 1.06 |
| barley_egypt | .4 .95 1.2 1.12 33 |
| sulfur_roman | .75 .92 1.1 |
| sulfur_egypt | .5 1.04 1.12 1.12 33 |
| gems_roman, lab_roman | .6 1.05 1.12 1.1 |
| gems_asian | .45 .97 1.1 1.08 |
| lab_egypt | .55 1.05 1.12 1.12 33 |
| lab_asian | .2 .93 1.1 1.08 |
| hunter_asian | .25 .93 1.08 1.1 |
| tent_roman | .55 1.05 1.14 1.06 |
| castle_roman | .55 1.05 1.14 1.06 |
| tent_egypt | .5 1.0 1.12 1.12 33 |
| tent_asian | .25 .95 1.1 1.08 |
| tent_amazon | 1.0 1.0 1.05 .95 |
| ornaments | .8, for the Egyptians .8 1 1.12 1.12 33 |
| plants of the fields | .7 |

How well the buildings of `last3.py` fit their tribe: each stood among eleven buildings that the tribe has in the game, twelve on a
sheet in random order. Three judges, who did not know that one of them is new, put the twelve in order; 1 is the best place, 6.5 is
what chance gives. One place more or less says nothing.

| Building | Places | Average |
|---|---|---|
| gems_roman | 1, 2, 3 | 2.0 |
| hunter_asian | 2, 2, 3 | 2.3 (the hut before it: 5.0) |
| lab_roman | 1, 3, 4 | 2.7 |
| lab_egypt | 2, 3, 4 | 3.0 |
| lab_asian | 3, 3, 4 | 3.3 |
| gems_asian | 3, 4, 4 | 3.7 |

What only The Settlers II knows, for the tribes of The Settlers IV, judged in the same way (the tables of `last3.py` tell how):

| | Romans | Vikings | Mayans | Trojans |
|---|---|---|---|---|
| Headquarters | 1.3 | 1.3 | 1.3 | 1.7 |
| Guard hut | 4.3 | 3.0 | 4.7 | 3.3 |
| Emplacement with its catapult | 4.0 | 4.0 | 3.0 | 4.7 |

And for the peoples of The Settlers III, of whose own houses the big living house came to about 1.2 to 3.2 on the same sheets, the tower to
6.6, the barracks to 9.3 and the fisher's hut to 12:

| | Romans | Egyptians | Asians | Amazons |
|---|---|---|---|---|
| Headquarters | 2.3 | 3.0 | 1.0 | 1.3 |
| Guard hut | 7.3 | 5.7 | 5.0 | 4.3 |
| Emplacement with its catapult | 4.0 | 3.3 | 5.0 | 5.0 |

The guard huts were drawn anew, all but the Asian one: the first ones, one dark roof with small things round it, came to 9.3, 8.7 and 9.7. Two
clear bodies, walls in the light and few large things helped the Egyptians and the Amazons. The Romans' hut took four designs (9.3, 8.7, 10.3
with a tower in front, then 7.3): best is the plainest, one house of large pale stones under one roof. It is still the weakest of these twelve.
Shown nine houses of a people and nine names, a judge put every name to the right picture, for all four peoples.

The five trades that fans added to The Settlers II, two of ours among ten of the tribe's own houses, three judges, for the tribes of The
Settlers IV (`skins4.py`, `wine4.py`). Small huts stand low on such sheets: the Mayans' own woodcutter came to 8.5, the Romans' fisher to 12:

| | Romans | Vikings | Mayans | Trojans |
|---|---|---|---|---|
| Skinner | 6.0 | 3.7 | 7.7 | 7.3 |
| Tannery | 4.3 | 2.0 | 5.7 | 6.0 |
| Leather works | 3.0 | 4.3 | 7.0 | 4.7 |
| Winery | 2.0 | 2.0 | 2.7 | 2.3 |
| Vineyard | (`vines4.py`) | 7.0 | 4.7 | 5.3 |

The Mayans' skinner took four designs (10.3 and 9.3 before) and their leather works two (9.7): broad roofs of straw over thin frames read badly, a
block or a round hall of stone with a painted band and a shed of red boards beside it read well. The Trojans' vineyard went from 8.3 to 5.3
with tiles instead of dark reed. Shown our trades and three of a tribe's own houses, a judge put every trade to the right picture, for all four.

The same trades for the peoples of The Settlers III (`trades3.py`), whose own fisher, forester and coal mine came to 10 to 12 on these sheets, the
tower to 7 to 9:

| | Romans | Egyptians | Asians | Amazons |
|---|---|---|---|---|
| Skinner | 7.3 | 7.7 | 6.3 | 7.3 |
| Tannery | 5.0 | 6.7 | 1.7 | 6.0 |
| Leather works | 3.7 | 5.0 | 6.7 | 7.0 |
| Winery | 1.7 | 6.3 | 5.7 | 5.0 |
| Vineyard | (`works3.py`) | 4.3 | 6.3 | 5.3 |

The Amazons' vineyard and leather works were drawn twice (9.7 and 8.7 before): a round terrace with one ring of vines instead of a loose grid,
one armour instead of two. Shown our trades and three of a people's own houses, a judge put every name to the right picture, for all four peoples.

The houses of `viking2.py`, each among eleven of the Vikings' original houses drawn at random, three judges:
citadel, deep mine, tavern, inn and big inn 1.0, market and micro brewery 1.3, helm smithy and ferry yard 1.7, war mill and arena 2.0,
lime kiln and weaving mill 2.3, reed yard, training camp and gamekeeper 2.7, charcoal burner, barracks and scout's hut 3.0.

Those of `empire2.py` among the Romans' houses: tavern, colosseum, arena, vineyard and stonemason 1.0, castle 1.3, inn, market and ferry
yard 1.7, scout's house 2.3, weaving mill and deep mine 2.7, winery, sheep farm and barrier 3.0, barracks, training camp and armour
smithy 3.3, outpost 3.7.

Those of `amazon2.py` among the Nubians' houses: market, training camp and gamekeeper 1.0, tailor, gathering hall, cassava farm and garden
of rare trees 1.3, gardening centre, fortress, initiation site, scout's tower and cutter of rare trees 1.7, ferry yard 2.0, liana cutter 2.3,
charcoal kilns 2.7, cocoa farm 3.0, smokery and rope weaver 3.3; later gold furnace, stone workshop and observation tower 1.0, cook 2.0,
chocolate brewery 2.3, treetop sentry 3.0. Shown all pictures and all names, a judge put every name to the right picture.

Those of `atlantean2.py` among the Japanese houses: market, barracks, gold spinning mill, smokery, weaving mill, armour smithy, labyrinth
and dungeon 1.0, blackroot farm, ferry yard, fish breeder, scout's house and spider farm 1.3, charcoal kiln 2.0, and later guard hall and high tower 1.0. Shown all 14 pictures and
all 14 names, a judge put every name to the right picture.

Those of `frisian2.py` among the Vikings' houses: tower, tailor, charcoal burner, berry farm and honey bread bakery 1.0, wooden tower,
beekeeper, collector and recycling centre 1.7, smokery, dike builder and sewing room 2.0, clay pit and aqua farm 2.7, outpost 3.3. Shown all
15 pictures and all 15 names, a judge put every name to the right picture.

The things of `land2.py`, when ripe, each among eleven fields, bushes, rushes, cactuses and young trees of The Settlers II, three judges:
pond 1.3, raspberries 1.7, dike 2.7, cocoa tree 3.7, blueberries and blackcurrants 4.7, redcurrants 5.7, juniper 6.0, sea buckthorn 6.3,
hackberries 6.7, stink trees 7.0, strawberries and blackroot 7.7, cassava 9.3 (the colours of some were changed a little afterwards, those with a
number of 6 or more judged anew except strawberries and blackroot). Judges put flat plants behind trees: on the same sheets the game's own trees
came to 2.9, its bushes and rushes to 7.8, its fields to 9.2. Shown 17 pictures and their names, a judge put every name to the right picture.

`iv.py` renders those of The Settlers IV too: `roman4-head`, `roman4-guard`, `roman4-cata`, `viking4-tannery` and so on.

`pack.py OUT NAME...` packs only these buildings. For The Settlers IV it also works out the ground plan, in cells of the map,
from what the model covers. The crate keeps the numbers of each building in a file beside its pictures, and
the table is written from these files: `pack.py -` writes it again, for example after a merge.

The renderings at four times the size are not in the repository: these commands make them again.
The small pictures of The Settlers II are painted directly, not made from the large ones.
