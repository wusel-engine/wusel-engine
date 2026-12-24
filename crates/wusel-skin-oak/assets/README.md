# Files of the skin "Oak"

| File | Origin and licence |
|---|---|
| `*.webp`, `pieces.txt` | Made for this project by the programs in `art/menu/oak`, GPL-3.0-or-later or CC-BY-SA-4.0. The wood on beams and boards was made with pictures from Poly Haven (https://polyhaven.com, CC0). |
| `AlegreyaSans-Bold.ttf`, `AlegreyaSans-ExtraBold.ttf` | Alegreya Sans, Copyright 2013 The Alegreya Sans Project Authors (https://github.com/huertatipografica/Alegreya-Sans), SIL Open Font License 1.1, see `AlegreyaSans-OFL.txt`. Changed: only the letters of the languages with Latin and Cyrillic script are left, and the digits are the font's own lining figures. |

The titles are in Vollkorn, from `crates/wusel-skin-storybook/assets`.

`pieces.txt` has one line for each picture: its name, width and height in units
(pixels of a screen with 1080 lines), the room around it for its shadow, more
room above, pixels per unit, the four edges that keep their size when it is
stretched, the direction in which it is endless, and the steps of a movement
that lie side by side in it.
