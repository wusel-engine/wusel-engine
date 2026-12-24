# People, carts and ships

Programs that model, move and paint the figures of `crates/wusel-drawings`: people, trade carts and warships that a tribe of
The Settlers III or IV does not have, in the manner of that tribe. The drawings are ours; nothing in them is copied, traced
or cut out of a game. What was learned from looking at the games is written down as numbers in the programs: the angle of
the camera, the light, how long legs and arms are, how a foot moves in one step, how dark a fold is.

Licence: GPL-3.0-or-later or CC-BY-SA-4.0, as you like.

| File | What |
|---|---|
| `figure.py` | A small jointed figure: measures of the peoples' bodies, bones for a pose, shapes around the bones |
| `moves.py` | Standing, walking, blending between poses |
| `acts.py` | What they do at work: mixing, shooting, hammering, digging, fighting |
| `dress.py`, `goods.py` | Faces, hair, clothes, belts; what they carry and work with |
| `outfits.py` | What the people of a tribe have in common |
| `trades.py`, `workers.py`, `fighters.py` | The figures themselves |
| `cart.py` | Trade carts with their donkey |
| `ship.py` | Warships |
| `guests.py` | People only The Settlers II has, for the tribes of The Settlers IV: scouts and the officer, the fourth of five ranks |
| `boats.py` | The carrier in his rowing boat for the same tribes, and he alone, to be drawn over a load |
| `engines.py` | The machines of their catapults; they stand on the emplacements of `../buildings/cata4.py` |
| `paint.py` | Camera, light, materials; makes the renderings as small as the games', splits off the player's colour and the shadow |
| `people.py` | The program to call for people |
| `pack.py` | Puts finished figures into the crate and writes its table; `--add` adds moves to figures that are there, `--new` new figures |
| `wares.py` | Goods: piles of one to eight, on a carrier's back, as icons; the geologist's sign for gems |
| `signs.py` | Pictures for the buttons of spells and miracles |
| `effects.py` | What is seen when a spell works, the net in flight and over a soldier, the stone of a catapult, signs over soldiers' heads (needs only numpy) |
| `people2.py` | What the people of Widelands wear and carry for whom The Settlers II has nobody: 36 trades, as layers over the plain helper of that game, whose body comes from the player's own installation (needs only numpy and Pillow) |
| `animals2.py` | Widelands' pack animals ox, horse, reindeer and tapir in the manner of the donkey of The Settlers II (the same) |
| `solids.py` | Small solid things of balls, rods, boxes, turned and cut-out shapes, and a painter that gives them II's light, colours and grain (the same) |
| `wares2.py` | Widelands' 88 wares that II does not have, each for windows, at a flag and in a basket (the same) |
| `pack_folk.py` | Puts the people, animals and wares into the crate as `folk` and `wares` and writes their tables |
| `pack_small.py` | Puts goods, signs and effects into the crate and writes its table; makes the buttons: III's in slate, IV's with their edges |

Clothes are made anew around the bones in every frame, so cloth follows the knees and nothing tears. Light and shade are
worked out in the colours of the screen, as in 1998 and 2001. Nobody throws a shadow on himself.

Needs Blender 4.5 (its Python has numpy) and, for `pack.py`, Pillow:

    blender -b --python people.py -- OUT s3-roman-hunter '*'          all moves
    blender -b --python people.py -- OUT s4-roman-burner walk 3 draft  four frames from three sides
    blender -b --python cart.py -- OUT roman full,empty,turn,build
    blender -b --python ship.py -- OUT roman walk,fight,turn,build
    blender -b --python boats.py -- OUT roman,viking walk,over
    blender -b --python engines.py -- OUT roman,viking walk,fight
    python3 pack.py OUT                                               `--new OUT` keeps the figures that are there

For the people, animals and wares of Widelands:

    python3 people2.py OUT             `OUT NAME...` paints only these
    python3 animals2.py OUT
    python3 pack_folk.py OUT
    python3 wares2.py OUT2
    python3 pack_folk.py wares OUT2

A new figure is one function with the decorator `@figure(name, manner, body, colours, moves)`: it dresses a body in one pose.
The name says the game, the tribe and the trade; the names of the moves are those of `Move` in the crate (`pack.py`).
The sheets have a row for each direction (east, south-east, south-west, west, north-west, north-east) and a column for each
frame; frame 0 of a walk stands.

The trades of `people2.py`, six among six of the game's own people on a sheet, three judges each: on average 5.9 where chance gives 6.5 and
the game's own came to 7.1; the surest signs were large things in one hand. Shown all 36 pictures and names, a judge put 32 names right: the
brick maker, the seamstress, the landlady and the dressmaker were taken for each other. The pack animals of `animals2.py` among six animals of
the game: tapir 1.0, ox 2.3, reindeer 3.7, horse 4.0 of ten places (the game's polar bear came to 4.0, its donkey to 7.7); without a list of
names six judges out of six said for each of them what it is.

The wares of `wares2.py`: shown all 88 window pictures in four groups with their names, a judge put every name right. Ten of ours among ten
of the game's on a sheet, three judges: on average place 8.0 of 20 in windows and 8.2 at a flag, where chance gives 10.5 and the game's own came
to 13.0 and 12.8 (before the painter had II's number of shades and its grain it was 6.6 and 6.2). No two wares of one tribe of Widelands
look nearly the same at a flag, except II's own axe and hammer.
