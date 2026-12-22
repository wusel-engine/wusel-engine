# Files of the storybook skin

| File | Origin and licence |
|---|---|
| `Vollkorn-Black.ttf` | Vollkorn, Copyright 2017 The Vollkorn Project Authors (https://github.com/FAlthausen/Vollkorn-Typeface), SIL Open Font License 1.1, see `Vollkorn-OFL.txt`. Changed: the digits are the font's own lining figures (the character table points at them), nothing else. |
| `Literata-Regular.ttf`, `Literata-Bold.ttf` | Literata, The Literata Project Authors (https://github.com/googlefonts/literata), SIL Open Font License 1.1, see `Literata-OFL.txt`. |
| `drawings.txt` | Drawn for this project, GPL-3.0-or-later like the program. |

`drawings.txt` holds the cut-paper drawings as outlines. A line `= name` begins
a drawing; every other line is one sheet of paper: how high it lies (`0` flat to
`4`; it decides the shadow) or `s` and the width of a stroke, its colour, and
its outline with the letters of SVG paths (`M L C Q Z`, absolute). The foot of
a landmark is at 0,0 and it is about 120 wide; icons fill 48 x 48.
