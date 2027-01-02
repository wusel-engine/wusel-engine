# Third-party notices

Wusel Engine is free software under the GNU General Public License, version 3 or later
(`LICENSE`). These parts of it come from other projects.

The crates in `crates/kit-*` are our own work for games of any kind and are free under the MIT
licence or the Apache License 2.0, as you like (`LICENSE-MIT` and `LICENSE-APACHE` in each of them).

## Settlers.ts — MIT License

Parts of `crates/wusel-formats` (ARA stream cipher, map checksum, map container,
graphics file and `.lib` archive layouts) are ported from Settlers.ts by Thomas Zeugner,
https://github.com/tomsoftware/Settlers.ts

    MIT License

    Copyright (c) 2019-2021 Thomas Zeugner

    Permission is hereby granted, free of charge, to any person obtaining a copy
    of this software and associated documentation files (the "Software"), to deal
    in the Software without restriction, including without limitation the rights
    to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
    copies of the Software, and to permit persons to whom the Software is
    furnished to do so, subject to the following conditions:

    The above copyright notice and this permission notice shall be included in all
    copies or substantial portions of the Software.

    THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
    IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
    FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
    AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
    LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
    OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
    SOFTWARE.

## FFmpeg — GNU Lesser General Public License, version 2.1 or later

The readers for the old games' films in `crates/wusel-formats/src/film` (Smacker, AVI and ASF, MPEG-4,
Windows Media Audio Professional, VC-1) are ported from FFmpeg 6.1.1, https://ffmpeg.org. Each file
names the files it comes from and their authors: Fabrice Bellard, Michael Niedermayer, Juan J.
Sierralta P., Konstantin Shishkov, Mashiat Sarker Shakkhar, Baptiste Coudurier, Benjamin Larsson,
Ulion, Sascha Sommer and the FFmpeg project. The Lesser General Public License lets them be used under
the GNU General Public License, version 3 or later (its section 3), as they are here.

## Fonts — SIL Open Font License 1.1

| Files | Font | Copyright | Licence and origin |
|---|---|---|---|
| `assets/fonts/LiberationSans-*.ttf`, `crates/wusel-ui-s3/fonts/LiberationSerif-Regular.ttf`, `crates/wusel-map-ui/fonts/LiberationMono-Regular.ttf` | Liberation Sans, Serif and Mono | 2012 Red Hat, Inc. | `assets/fonts/LICENSE` |
| `assets/fonts/NotoSansSC-Subset.otf` | Noto Sans SC, only the characters our texts need | 2014-2021 Adobe | `assets/fonts/NotoSansSC-OFL.txt` |
| `crates/wusel-ui/assets/Bitter-ExtraBold.ttf`, `crates/wusel-skin-living/assets/Bitter-*.ttf` | Bitter | The Bitter Project Authors | `Bitter-OFL.txt` beside it |
| `crates/wusel-skin-living/assets/NotoSans-*.ttf` | Noto Sans | 2015 Google LLC | `NotoSans-OFL.txt` beside it |
| `crates/wusel-skin-toybox/assets/Rubik-*.ttf` | Rubik | The Rubik Project Authors | `Rubik-OFL.txt` beside it |
| `crates/wusel-skin-stone/assets/*.ttf` | Alegreya SC, Alegreya Sans, Cinzel | 2011 The Alegreya Project Authors, 2013 The Alegreya Sans Project Authors, 2020 The Cinzel Project Authors | `OFL.txt` beside them |
| `crates/wusel-skin-storybook/assets/*.ttf` | Vollkorn (with its own lining digits), Literata | 2017 The Vollkorn Project Authors, 2017 The Literata Project Authors | `Vollkorn-OFL.txt`, `Literata-OFL.txt` beside them |
| `crates/wusel-skin-village/assets/Alegreya*.ttf` | Parts of Alegreya and Alegreya Sans with lining digits, made by `art/menu/village/letters.py` from the files in `art/menu/village/fonts/` | 2011 and 2013 The Alegreya Project Authors | `Alegreya-OFL.txt` beside them |
| `crates/wusel-skin-oak/assets/AlegreyaSans-*.ttf` | Alegreya Sans with fewer letters and lining digits | 2013 The Alegreya Sans Project Authors | `AlegreyaSans-OFL.txt` beside them |

## Pictures of the look "Carved in stone" — GPL-3.0-or-later or CC-BY-SA-4.0

`crates/wusel-skin-stone/assets/*.webp` are the project's own, made with Blender by the programs
in `art/menu/stone/`, with the settlers, ships and buildings of `art/people/` and
`art/buildings/`.

## Pictures of wood and bark from Poly Haven — CC0 1.0

The pictures of `crates/wusel-skin-oak` are rendered by the programs in `art/menu/oak`. On their
boards and beams lie five pictures from Poly Haven (https://polyhaven.com/license: CC0, no rights
reserved), which are not in this repository themselves:

- Rough Wood, by Rob Tuytel: https://polyhaven.com/a/rough_wood
- Oak Veneer 01, by Jenelle van Heerden: https://polyhaven.com/a/oak_veneer_01
- White Oak Veneer, by Jenelle van Heerden: https://polyhaven.com/a/white_oak_veneer
- Pine Bark, by Dimitrios Savva: https://polyhaven.com/a/pine_bark
- Wood Peeling Paint Weathered, by Dimitrios Savva and Rob Tuytel:
  https://polyhaven.com/a/wood_peeling_paint_weathered

Everything else in them (shapes, settlers, signs, colours) was made for this project.

## Trees, stones, houses and ground of the view in 3D — GPL-3.0-or-later or CC-BY-SA-4.0, and CC0 1.0

The programs in `art/wild` and `art/folk` make a pack that is not part of the program or of this repository:
players load it once (`crates/wusel-library`). Its trees, stones, plants and houses are the project's own, under
either of the two licences, as you like; the houses name the pictures of The Settlers II - 10th Anniversary that
they are painted with, and the engine takes those from the player's own copy. Its ground and the relief of bark
and rock are made from free pictures (CC0 1.0, no rights reserved) of Poly Haven and ambientCG;
`art/wild/LICENCES.md`, which is in the pack, names each of them with its author and page.

## rttr-map-generator — GPL-2.0-or-later

Parts of `crates/wusel-mapgen` (start places, exact shares of land and water, rivers, woods,
the repairs that make the start places equal) are ported from rttr-map-generator,
https://github.com/rxhan/rttr-map-generator (commit 913a9ac60e84), Copyright (c) 2026 rxhan,
used here under version 3 or later of the GNU General Public License (`LICENSE`).

## monogameSettlers — MIT License

Parts of `crates/wusel-mapgen` (`land.rs`, `mountains.rs`, `hill.rs`), the balancing in
`crates/wusel-s3/src/mono.rs`, the numbers of "Hardcore" in `crates/wusel-players/src/handicap.rs`
and the computer players in `crates/wusel-ai-s3/src/mono/` (with their texts in
`crates/wusel-menu/i18n`) are ported from monogameSettlers (monoSettlers),
https://github.com/meue/monogameSettlers (commit 95df2da3d0d2), under the terms of the MIT
License printed above. Some rules of `crates/wusel-s3` (prices of spells, promotions, offerings)
were compared with the original game because its notes had other values.

    Copyright (c) 2026 Marian (meue)

## Return to the Roots (s25client, libsiedler2) — GPL-2.0-or-later

These are ported from libsiedler2, https://github.com/Return-To-The-Roots/libsiedler2 (commit
62d848dfcfc9), and s25client, https://github.com/Return-To-The-Roots/s25client (commit
ae98f3f488e6), Copyright (C) 2005 - 2026 Settlers Freaks (sf-team at siedler25.org), used here
under version 3 or later of the GNU General Public License (`LICENSE`):

- `crates/wusel-formats-s2`: readers for the Settlers II files, with the tables of what is where in them
- `crates/wusel-s2`: the rules
- `crates/wusel-view-s2` (`ground.rs`, `ground.wgsl`, `minimap.rs`, `scene.rs`, `view.rs`, `s2look/`)
- `crates/wusel-ui-s2`: the interface
- `crates/wusel-map/src/formats/s2.rs`, `crates/wusel-sound/src/s2.rs` and parts of
  `crates/wusel-mapgen` (heights and fish)

Ported files say so in their header. The missions in `crates/wusel-s2/src/campaign/` come from
its campaign scripts by CrazyL, Spikeone, ArthurMurray47 and Michael Ott.

The pictures in `crates/wusel-formats-s2/extra/rttr.lst` (temples, a skinner's house, vines,
the charburner's pile, grapes, wine, skins, leather, armour) are taken unchanged from the same
s25client, Copyright (C) 2005 - 2021 Settlers Freaks, drawn by aztimh and Spikeone; where each
comes from is in the README beside them. Names and help texts of these buildings in
`crates/wusel-ui-s2/src/addons.rs` follow its texts.

The computer player `aijh` in `crates/wusel-ai-s2/src/aijh/` and parts of
`crates/wusel-ai/src/s2/` are ported from the "AIJH" of the same s25client. The relief for
crowded roads in it (`roads.rs`) is by tost11, https://github.com/tost11/s25client (commit
cd6bbc867102), and its other choice of targets (`army.rs`) by JelteVrijhoef,
https://github.com/JelteVrijhoef/s25client (commit 812047ba28c3), both under the same licence.

`crates/wusel-map/src/s2.rs` is ported from s25edit,
https://github.com/Return-To-The-Roots/s25edit (commit 611d49a02578), GPL-3.0-or-later, by
the same authors.

## Widelands — GPL-2.0-or-later

These are ported, wholly or in parts, from Widelands, https://github.com/widelands/widelands
(commit 9746dcea8b5c), Copyright (C) 2002 - 2026 by the Widelands Development Team, used here
under version 3 or later of the GNU General Public License (`LICENSE`):

- `crates/wusel-formats-wl`: the reader for its data files (tribes, world, add-ons, maps) and the
  writer of maps (`save.rs`)
- `crates/wusel-map/src/wl.rs`: its terrains, what grows where and what can be built where
- `crates/wusel-wl`: the rules
- `crates/wusel-view-wl` (`eyes.rs`, `scene.rs`, `minimap.rs`, `ground.wgsl`): how a match is drawn
- `crates/wusel-play-wl/src/pages`: what its windows show
- `crates/wusel-sound/src/wl.rs`: which sounds are played, and from which side

Ported files say so in their header. The data files themselves are not part of this repository.

## JSettlers — MIT License

These are largely ported from JSettlers, https://github.com/paulwedeck/settlers-remake (commit
6ad8c4230a4a), a fork of https://github.com/jsettlers/settlers-remake:

- `crates/wusel-formats-s3`: readers for the Settlers III files, with the tables of what is where
  in them and `data/movables*.txt`
- `crates/wusel-s3`: the rules, with `data/buildings-*.txt`
- `crates/wusel-view-s3` (`grid.rs`, `minimap.rs`, `s3look.rs`, `things.rs`, `ground.wgsl`,
  `data/building-places.txt`)
- `crates/wusel-ui-s3`: the pages, their places and pictures
- `crates/wusel-ai-s3` (`src/jsettlers`): its computer player
- `crates/wusel-ai/src/s3/places.rs`, `crates/wusel-sound/src/s3.rs`, `crates/wusel-map/src/rings.rs`

Ported files say so in their header. The table of shares at the beginning in
`crates/wusel-s3/src/economy/settings.rs` is from a contribution to it by christti98 (pull request
87 there), and that orders end a fight (`crates/wusel-s3/src/movable/soldier.rs`) follows a
change by TheRealDrNick (commit 83c8c3408 of their fork), both under the same licence.

    The MIT License (MIT)

    Copyright (c) 2015

    Permission is hereby granted, free of charge, to any person obtaining a copy
    of this software and associated documentation files (the "Software"), to deal
    in the Software without restriction, including without limitation the rights
    to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
    copies of the Software, and to permit persons to whom the Software is
    furnished to do so, subject to the following conditions:

    The above copyright notice and this permission notice shall be included in all
    copies or substantial portions of the Software.

    THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
    IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
    FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
    AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
    LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
    OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
    SOFTWARE.

## hextile-demo — MIT License

How `crates/wusel-gpu3d` lays a picture over wide ground without its repetitions being seen
(`corners` in `src/net.wgsl`, `paint` in `src/page.wgsl`, and where `src/land.wgsl` does the same) follows
"Practical Real-Time Hex-Tiling" by Morten S. Mikkelsen (JCGT 11/2, 2022) and its demo,
https://github.com/mmikk/hextile-demo, under the terms of the MIT License printed above.

    Copyright (c) 2022 mmikk

## OpenS2X — Apache License 2.0

How the files of The Settlers II 10th Anniversary are laid out, `crates/wusel-formats-s2ng` knows from the
descriptions in OpenS2X (its folder `specs`), https://github.com/Jensenzo/OpenS2X (commit 22c73f4e7dd8), an
engine of its own for that game. The code here is ours; none of theirs is in it. Their terms:
https://www.apache.org/licenses/LICENSE-2.0

## innoextract — zlib License

`crates/wusel-inno` (reads the files in setup programs made with Inno Setup, such as GOG's) is
written after innoextract, https://constexpr.org/innoextract/ (commit 6e9e34ed0876). It is an
altered version of a part of it in another language and not the original software.

    Copyright (C) 2011-2020 Daniel Scharrer <daniel@constexpr.org>

    This software is provided 'as-is', without any express or implied
    warranty.  In no event will the author(s) be held liable for any damages
    arising from the use of this software.

    Permission is granted to anyone to use this software for any purpose,
    including commercial applications, and to alter it and redistribute it
    freely, subject to the following restrictions:

    1. The origin of this software must not be misrepresented; you must not
       claim that you wrote the original software. If you use this software
       in a product, an acknowledgment in the product documentation would be
       appreciated but is not required.
    2. Altered source versions must be plainly marked as such, and must not be
       misrepresented as being the original software.
    3. This notice may not be removed or altered from any source distribution.

## Settlers United plugin and balances for The Settlers IV — MIT License

The numbers in `crates/wusel-balance/data` (the Ultimate Balance Option, its test versions and the
community patch, as differences to the game's own numbers) are taken from the balances of Settlers
United, https://settlers-united.com, under the terms of the MIT License printed above. The names,
arguments and answers of the plugin's script library are in `crates/wusel-game/src/script_api/su.rs`
and the files beside it (`su/`), so that maps with scripts for it can be played, under the same
terms.

    Copyright (c) 2021 Settlers United

## MuseScore General — MIT License

`crates/wusel-sound/instruments/general.sf3`, the instruments that play the notes of The Settlers I
and II, is a selection from the SoundFont MuseScore General 0.2,
https://ftp.osuosl.org/pub/musescore/soundfont/MuseScore_General/, made by the script beside it:
only what those pieces need, compressed again. The licence with all acknowledgements is in
`crates/wusel-sound/instruments/LICENSE.md`.

    FluidR3 (original version) by Frank Wen, Copyright (c) 2000-2002, 2008
    Mono conversion (FluidR3Mono) by Michael Cowgill, Copyright (c) 2014-2017
    Adaptation for MuseScore_General.sf2 by S. Christian Collins, Copyright (c) 2018-2019
    Temple Blocks instrument provided by Ethan Winer, Copyright (c) 2002
    Drumline Cymbals provided by Michael Schorsch, Copyright (c) 2016

## libwarpzone — MIT License

The archives for Linux and Windows hold `libwarpzone.so` or `warpzone.dll`, the C library of the
Warpzone platform, https://github.com/warpzone-gg/warpzone, which the program loads if it is there. Its
licence lies beside it as `LICENSE-libwarpzone`, the licences of what it is made of as
`NOTICE-libwarpzone.html`.
