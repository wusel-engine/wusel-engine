# What the History Edition changed in Settlers IV

The History Edition (November 2018) is the Gold Edition (2.50.1516) with a rebuilt program. Its makers published a list of
changes with every update until July 2019. This page says, in our words, what in it concerns the game itself, and what this
engine does. The rest of their list is about Windows, screens, their online service, the editor and texts.

**The rule: what they repaired was a mistake of the original, and we do not build it again**, neither in Original nor in
Wusel. "Original" means the original without its old mistakes. Whoever has the Gold Edition plays by the same numbers as whoever has
the History Edition, or they could not play together.

## The numbers

Compared value by value on 30 December 2026: all rule files in `GameData` (`buildingInfo`, `BuildingTrigger`, `effectsInfo`,
`jobInfo`, `jobSoundList`, `objectInfo`, `SettlerValues`, `VehicleInfo`). Nothing else in them differs.

| | Gold | History Edition | Here |
|---|---|---|---|
| Area of a fisher, all peoples | 8 | 20 (May 2019) | 20 with both editions |
| How far the Trojan healer sees (`explorerRadius`) | 15 | 5 (July 2019) | 5 with both editions; no rule uses it so far, only scripts can read it |
| Trojan bowmen in network matches: health of level 1, 2, 3 | 60, 105, 135 | 75, 120, 160 (February 2019, a table of its own, `SettlerValuesMp`) | as in the History Edition; with Wusel in missions, too |
| The same, damage of level 3 | 7 | 8 | the same |

`GameData::as_in_the_history_edition` in `crates/wusel-formats/src/gamedata.rs` does this. The waterworks is **not** one of
these changes: the files of both editions say 20, the 8 fields here are our own decision (`water_nearby`).

## Repaired mistakes

| What they repaired | When | Here |
|---|---|---|
| A rock could be of no use to anybody any more | July 2019 | Not a problem. A worker has the rock or tree he goes for to himself; when his hut is torn down or burns, or he cannot get there, it is free again. Test: `what_nobody_comes_for_is_free_again` |
| The place where the Trojans' healer cures, and wounded who were not healed | July 2019 | We had this mistake with the original's rules: the place in front of his house is kept free, so nobody can stay on it. Now whoever waits beside it is cured. Test: `healers_of_all_peoples_cure` |
| A fisher without fish says so | July 2019 | He does (`Notice::NoFish`) |
| After loading a savegame soldiers no longer went into buildings | June 2019 | A savegame holds the whole state of the match, orders included; `old_releases_load` compares it after loading. Not tried for this case alone |
| Computer players in a network match made the machines differ | December 2018 | The simulation is the same everywhere (`AGENTS.md`, "The simulation is deterministic") |
| The wrong music for Mayas and Vikings, and none for the Mayas after a fight | February 2019 | Not checked by ear |
| White was missing on the small map with 8 players | July 2019 | Not checked |

If something else turns up that the two editions do differently, it belongs on this page: what each of them does, how it was found out, and
what we do.
