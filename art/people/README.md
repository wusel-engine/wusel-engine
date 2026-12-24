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
| `guests3.py` | The same scouts and officers for the peoples of The Settlers III |
| `boats.py`, `boats3.py` | The carrier in his rowing boat, and he alone, to be drawn over a load; for the tribes of The Settlers IV and the peoples of The Settlers III |
| `engines.py`, `engines3.py` | The machines of their catapults; they stand on the emplacements of `../buildings/cata4.py` and `cata3.py` |
| `paint.py` | Camera, light, materials; makes the renderings as small as the games', splits off the player's colour and the shadow |
| `people.py` | The program to call for people |
| `pack.py` | Puts finished figures into the crate and writes its table; `--add` adds moves to figures that are there, `--new` new figures |
| `wares.py` | Goods: piles of one to eight, on a carrier's back, as icons; the geologist's sign for gems |
| `signs.py` | Pictures for the buttons of spells and miracles |
| `effects.py` | What is seen when a spell works, the net in flight and over a soldier, the stone of a catapult, signs over soldiers' heads (needs only numpy) |
| `people2.py` | What the people of Widelands wear and carry for whom The Settlers II has nobody: 36 trades, as layers over the plain helper of that game, whose body comes from the player's own installation (needs only numpy and Pillow) |
| `works.py` | How those of them who work outside do it: 25 works, as layers over and behind pictures of The Settlers II, named by number (the same) |
| `animals2.py` | Widelands' pack animals ox, horse, reindeer and tapir in the manner of the donkey of The Settlers II (the same) |
| `solids.py` | Small solid things of balls, rods, boxes, turned and cut-out shapes, and a painter that gives them II's light, colours and grain (the same) |
| `wares2.py` | Widelands' 88 wares that II does not have, each for windows, at a flag and in a basket (the same) |
| `pack_folk.py` | Puts the people, their works, animals and wares into the crate as `folk` and `wares` and writes their tables |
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
    blender -b --python boats3.py -- OUT roman,asian walk,over         and engines3.py: egyptian, amazon
    python3 pack.py OUT                                               `--new OUT` keeps the figures that are there

For the people, animals and wares of Widelands:

    python3 people2.py OUT             `OUT NAME...` paints only these
    python3 animals2.py OUT
    python3 pack_folk.py OUT
    python3 works.py OUT3              `OUT3 TRADE...` only of these
    python3 pack_folk.py works OUT3
    python3 wares2.py OUT2
    python3 pack_folk.py wares OUT2

A work is one function with the decorator `@work(trade, animation, pictures)`; the first two are Widelands' names. For each picture it gets
the place of the head and of the hands in it.

A new figure is one function with the decorator `@figure(name, manner, body, colours, moves)`: it dresses a body in one pose.
The name says the game, the tribe and the trade; the names of the moves are those of `Move` in the crate (`pack.py`).
The sheets have a row for each direction (east, south-east, south-west, west, north-west, north-east) and a column for each
frame; frame 0 of a walk stands.

The officers and scouts of `guests3.py`, cut out of the running game with ten others of their people, judged like the houses (twelve on a
sheet, three judges, 1 is the best place): each of the four officers 1.0; scouts of the Romans and the Amazons 7.0, the Egyptians 5.3,
the Asians 3.7. Two judges found the Asian officer more finely drawn than those beside him.

How the trades, animals and wares were judged: ours and the game's own, mixed on a sheet without names, put in order by three judges, by one of
two questions. "Best to worst by craft" (place 1 is the best, the question used for the houses too), and "most surely added later" (place 1
gives itself away first, so a high place is good).

| | Places | By craft: ours | The game's own | Added later: ours | The game's own |
|---|---|---|---|---|---|
| Trades (`people2.py`), all 36, twelve of them drawn anew after it | 12 | 5.9 | 7.1 | | |
| Those twelve; "added later" only for the last six of them | 12 | 4.6 | 8.4 | 6.4 | 6.6 |
| Works outside (`works.py`), four pictures of each | 12 | 4.4 | 8.6 | | |
| Pack animals (`animals2.py`) | 10 | 6.7 | 4.7 | 2.8 | 7.3 |
| Wares (`wares2.py`), in windows | 20 | 9.5 | 11.5 | 8.0 | 13.0 |
| Wares, at a flag | 20 | 11.2 | 9.8 | 8.2 | 12.8 |

So they are drawn well enough beside the game's own, but a careful eye still finds them. Weakest is the tapir: last by craft and first to be
found out by every judge. Four other ways to draw it (dark brown, grey with a neck, grey with a heavy snout, the donkey's body with a short trunk)
came to 9.7, 9.0, 7.3 and 9.7 by craft, but were taken for a bear, a goat, a boar, a donkey, a horse or a moose, so the one that is recognised stays.
Weakest among the works are the gamekeeper with his hare and the wilderness keeper with his fish. The surest signs in the trades were large things
in one hand.

Do they say what they are: shown all 36 trades and their names, a judge put 32 names right. The brick maker, the seamstress, the landlady and
the dressmaker had been taken for each other and were drawn anew; two more judges then put 31 and 31 right, still with the landlady taken for the
master seamstress. That one got a reel of golden thread instead of a coat; a last judge put 29 right, among them all these five, and mixed up the
cocoa with the cassava farmer, the recruit with the trainer, and gardener, wilderness keeper and tapir breeder. Shown 24 of the 25 works without a
list, a judge said rightly of each what is done there, of some as a guess.

Six judges of six named each pack animal without a list. Shown all 88 window pictures of the
wares in four groups with their names, a judge put every name right. No two wares of one tribe of Widelands look nearly the same at a flag,
except II's own axe and hammer.
