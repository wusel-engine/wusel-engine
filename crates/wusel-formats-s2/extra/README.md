# Pictures from Return to the Roots

`rttr.lst` holds pictures for buildings, goods and plants that only the addons of
[Return to the Roots](https://www.siedler25.org/) have. They are taken unchanged from
<https://github.com/Return-To-The-Roots/s25client> (commit ae98f3f488e6, folder
`data/RTTR/assets`), whose `.reuse/dep5` states for them:

- Copyright: 2005 - 2021 Settlers Freaks \<sf-team at siedler25.org\>
- License: GPL-2.0-or-later (used here under version 3 or later)

The wine and leather addons and their art are by aztimh, the charburner's art by Spikeone.

`pick.py` makes the file again from a copy of s25client and is the list of what comes from
where.

Only pictures are here in which nothing of The Settlers II was found: every piece of 5 by 5
pixels was compared with the original's pictures, as it is and in other colours, and the
candidates were looked at beside the original. Left out for that reason: the charburner's
house, all vineyards, wineries, tanneries and leather works, the skinners of Vikings, Japanese
and Africans, the African temple, the scaffold of the Japanese temple, the catapults of each
nation, and all people (they have the bodies of the original's). For these the engine puts
stand-ins together from the player's own copy of the game: `src/extra.rs` is the table.
