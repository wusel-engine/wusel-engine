# The project's own pictures

Banner, logo and icon, made with Blender 4.5 (Cycles) and Python from the houses, people and letters of the menu's village
(`art/menu/village`, `art/buildings`, `art/people`): no picture was drawn or taken from anywhere, and none shows anything of
the original games.

| File | What |
|---|---|
| `brand.py` | the scenes: `site` (settlers put up the name: the banner), `place` (the same without the name), `tile-one` (upright: a builder with his planks, behind him the way to the castle; `tile` and `tile-wall`, friends of four peoples in his place, are not used), `shore` (the evening by the sea, not used), the golden letters alone (`name`, `name2`) and the icons (`icon-gear` is the one in use) |
| `compose.py` | gradient and dark rim of the letters, evening sky, shadow and glow; a sheet that shows a banner and an icon as small as they are used |
| `finish.py` | the finished pictures: the README's banner, the picture for links to the project, Warpzone's and Steam's pictures, the picture for handhelds |
| `icons.py` | the icon in all sizes and places |
| `files.py` | the symbols of savegames, replays, maps and matches, drawn for each size |
| `signs.py` | the README's download buttons, on the red board `board-red.webp` |
| `games.py` | our own signs for the five games, for the page where one chooses a game: a number of stone, bronze, marble or iron and a wooden W, each with something beside it; made after no picture and no letters of a game |
| `games_pack.py` | cuts them alike and puts them into `crates/wusel-menu/signs` |
| `ground.py`, `ground_finish.py` | what lies behind the page where one chooses a game: a wide land in which every game has a piece below its sign (a castle, a harbour, a forest with a clearing, a desert, the land of the Dark Tribe); the second program paints sky, sea, haze and mist and writes the files for `crates/wusel-menu/signs` |

The banner and its relatives (the large ones are in `brand/` of the repository [`media`](https://github.com/wusel-engine/media)):

    blender -b --python brand.py -- site site.png 100 16 size=2560x1280
    blender -b --python brand.py -- place place.png 100 14 size=1920x960
    blender -b --python brand.py -- place strip.png 100 16 size=1920x620
    blender -b --python brand.py -- site card.png 100 24 size=1240x400
    blender -b --python brand.py -- tile-one tile.png 100 16    # 1200x1800, for brand/capsule.png
    blender -b --python brand.py -- name name.png 100 12        # and name2 for two rows
    python3 compose.py name name.png name1.png 1
    python3 compose.py name name2.png name2-done.png 2
    python3 finish.py …                                         # its first lines say how

The icon:

    blender -b --python brand.py -- icon-gear gear.png 100 48
    blender -b --python brand.py -- icon-gear-small gear-small.png 100 24
    blender -b --python brand.py -- icon-letter-small letter-small.png 100 24
    python3 icons.py gear.png gear-small.png letter-small.png

It writes `packaging/icon.png` (also the source of the Mac's icon), `packaging/icon-256.png` (Linux),
`packaging/windows/icon.ico` and both Android apps' pictures. A house cannot be recognised at 16 to 24 pixels: there
the icon is a golden W on the same blue, and at 32 to 48 pixels a house with fewer and larger parts.

The signs of the games (`1`, `2`, `3`, `4` and `w`):

    blender -b --python games.py -- 1 OUT/1.png 100 40
    python3 games_pack.py OUT

The ground of that page (2561x1080; narrower windows show its middle, and the page's places move with them: 4:3 needs
what counts between 1/6 and 5/6 of the width):

    blender -b --python ground.py -- land.png 100 12
    python3 ground_finish.py paint land.png land-done.png
    python3 ground_finish.py pack land-done.png land.webp 2561x1080 84
    python3 ground_finish.py tiny land-done.png land.tiny.webp 48x20    # stretched behind other pages, therefore dark

`part=x0,y0,x1,y1` renders only a piece of a scene again. In these pictures the people smile and their chests are
smooth (`FRIENDLY` in `art/people/dress.py`); in the games they are too small for that.

Licence of the scripts and of all pictures: GPL-3.0-or-later or CC-BY-SA-4.0, as you like, as for `art/buildings`.
Letters: Alegreya SC, SIL Open Font License 1.1 (`art/menu/village/fonts/OFL.txt`).
