# The project's own pictures

Banner, logo and icon, made with Blender 4.5 (Cycles) and Python from the houses, people and letters of the menu's village
(`art/menu/village`, `art/buildings`, `art/people`): no picture was drawn or taken from anywhere, and none shows anything of
the original games.

| File | What |
|---|---|
| `brand.py` | the scenes: `site` (settlers put up the name), `shore` (the evening by the sea), `gear` (the village on a gear wheel), the golden letters alone (`name`, `name2`) and the icons |
| `compose.py` | gradient and dark rim of the letters, evening sky, shadow and glow, the name on the banner, the icon on its tile, and a sheet that shows both as small as they are used |

    blender -b --python brand.py -- shore shore.png 100 14
    blender -b --python brand.py -- name name.png 100 12
    python3 compose.py name name.png logo.png 1
    python3 compose.py banner shore.png logo.png banner.png .33,.155,.55 evening
    blender -b --python brand.py -- icon-gear gear.png 100 16
    python3 compose.py icon gear.png icon.png 512 ground=sea

An icon for 16 to 32 pixels has fewer and larger parts (`icon-gear-small`, `icon-letter-small`). `part=x0,y0,x1,y1` renders
only a piece of a scene again. In these pictures the people smile (`FRIENDLY` in `art/people/dress.py`); in the games they are
too small for that.

Licence of the scripts and of all pictures: GPL-3.0-or-later or CC-BY-SA-4.0, as you like, as for `art/buildings`.
Letters: Alegreya SC, SIL Open Font License 1.1 (`art/menu/village/fonts/OFL.txt`).
