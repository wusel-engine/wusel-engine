# The look "Oak" of the menus

Programs that make the pictures of `crates/wusel-skin-oak`: beams, boards, signs, chains, a lantern, toys on a shelf and
the settlers of the workshop. Nothing in them comes from a game. There is no picture of a whole page: every piece is
rendered by itself, and the skin puts them together, so that a page fits every shape of window.

Licence: GPL-3.0-or-later or CC-BY-SA-4.0, as you like. The figures are those of `art/people`. The wood and bark on the
beams are five pictures from Poly Haven (https://polyhaven.com, CC0), which `fetch.sh` gets; they are not in this
repository, `NOTICE.md` names them.
The letters of the name on the beam are Vollkorn (SIL Open Font License 1.1, `crates/wusel-skin-storybook/assets`).

| File | What |
|---|---|
| `kit.py` | Camera, light, materials (wood, paint that comes off, iron, gold), and shapes: beams, planks, turned things, ropes, chains, the lantern, settlers |
| `things.py` | Boards, frames, iron shoes for the ends of beams, the three toys (ship, house, shield with laurel), ground, stones, pigeon, the house that is being built, the valley |
| `icons.py` | The signs of the pages as drawings; `python3 icons.py render/emblems.json` writes their outlines |
| `pieces.py` | Every piece with its size, its edges and the room for its shadow |
| `letters.py` | The name of the engine: gilded letters cut into a beam, the last one half done |
| `cut.py` | Makes the files of the skin: shadows, seamless beams, the way back as a sign for the other side, a switch from the groove and the knob, small white signs of the pages (`icon-…`), the name, steps of a movement side by side, WebP; writes `assets/pieces.txt` and `src/files.rs` of the crate |

Needs Blender 4.5, and Python 3.11 with numpy, scipy and Pillow. All of it anew takes about an hour:

    bash fetch.sh
    python3 icons.py render/emblems.json
    blender -b --python pieces.py -- render/all 10
    python3 cut.py render/all ../../../crates/wusel-skin-oak/assets

Only some of it: remove what should be made anew from `render/all`, name the pieces behind the number of samples
(`blender -b --python pieces.py -- render/all 10 sign-1 'emblem-*'`), then run `cut.py` again.

Which one of several boards comes where (`old-1`, `old-2`, …) is decided by the toolkit, by what stands on it.

`land` is the only whole picture: a quiet valley of the same pieces. It lies behind the pages as long as there is no match
to be seen there.

One unit is one pixel of a screen with 1080 lines; most pieces have 1.5 pixels per unit. The light always comes from the
upper left. In the evening nothing is exchanged: the lantern shines, and everything else gets darker.
