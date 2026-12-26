# Pointers

`pointers.py` draws the pointers of the mouse for all games from simple shapes: 24 of one family, from the plain arrow to
the thief's sack. Only numpy and Pillow are needed. The drawings are ours; nothing is copied, traced or cut out of a game or
an add-on. What we looked at: which pointers the games have, how large they are and where they click.

Licence: GPL-3.0-or-later or CC-BY-SA-4.0, as you like.

- Every size (40, 60, 80, 120 and 160 pixels, that is 100 to 400 %) is drawn anew, so lines are sharp in all of them. An
  outline is one pixel wide in the smallest and grows more slowly than the picture.
- Around the dark outline lies a fine light rim: without it brown and blue things drown in dark roofs and trees.
- What shows a thing has a small golden arrow in its corner, and its tip clicks. Sword and shovel click with their own tip.
  Those that click in their middle (scrolling, magic, looking, waiting, the pause) have no arrow.
- `pointers.py FOLDER` draws all, `pointers.py FOLDER sheet` puts them on one page, `pointers.py FOLDER pack` into the crate
  (`crates/wusel-drawings/pointers`, table `pointers_table.rs`; the order is that of `Sign`).
