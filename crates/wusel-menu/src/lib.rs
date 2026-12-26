// SPDX-License-Identifier: GPL-3.0-or-later

//! What every page outside a match offers and does: campaigns, free play and
//! its lobby, maps, online play, options, presets, savegames, replays. Written
//! once, for all skins. No window, no drawing, no network: the client fills a
//! [`World`](world::World) with what there is and does what [`Out`] asks for.
//!
//! # For skins: pages, slots and ids
//!
//! Every page is a [`wusel_ui::page::Page`]. A skin finds its parts by *slot*
//! and gets the pages by *kind*. This table is the contract: slots and ids are
//! added, never renamed.
//!
//! ## What the slots mean, on every page
//!
//! | Slot | Body | Meaning |
//! |---|---|---|
//! | `main` | any | what the page is about |
//! | `list` | `Items` | many things of one kind (0 to thousands): draw *lines* (`skin::item_lines`) or a shelf. `chosen` is what `story` and `act` are about. Pressing chooses, pressing the chosen one does the first of `act` |
//! | `story` | `Story` | picture and text about what somebody looks at |
//! | `act` | `Items` | what can be done here. The first is *the* button of the page (`Rank::Main`, key `Extra`) |
//! | `more` | `Items` | other ways to go, all `Rank::Small` |
//! | `tabs` | `Pick`, `tabs: true` | parts of the page |
//! | `game` | `Pick` | which game's things are shown |
//! | `preset` | `Pick` | which preset counts. Its arrows go through a few, its name opens the page `preset` |
//! | `search` | `Search` | |
//! | `filter` | `Options` | makes `list` shorter |
//! | `rules` | `Options` | what counts for the match |
//! | `help` | `Explain` | room for the help of what somebody is at |
//!
//! ## Rules for skins
//!
//! * **Nothing may be lost.** A slot that has no room gets a button with the id
//!   [`behind`]`("slot")`: pressing it opens that part as a sheet over the page
//!   ("Rules…", "Change map" on a phone). [`usual::forgotten`] lists what an
//!   arrangement leaves out; put it into your tests.
//! * Wrap a skin with [`usual::Usual`] before `Ui::wear`: pages the skin does
//!   not arrange get the arrangement of this crate instead of the toolkit's
//!   (long lists as lines, buttons under their list), and an arrangement that
//!   forgets something is replaced and reported in the log. So a skin only has
//!   to do the pages it wants to do differently.
//! * New slots may come. Draw slots you do not know with `skin::part`, or put
//!   them `behind` a button.
//! * Where a choice has more than its arrows can go through, `Page::opens` names it and its name can be
//!   pressed (`Node::opens`). The toolkit does this after `arrange` and draws a small sign there; a
//!   skin that arranges with `skin::part` or `usual` has nothing to do.
//! * An item with the sign `Lock` can still be pressed: it says what is missing
//!   and how to get it. `locked: true` really cannot be used now; `help` says
//!   why.
//! * `badge` is the game: `I`, `II`, `III`, `IV`; `W` for add-ons of Settlers II
//!   from Widelands.
//! * Pictures that are missing are asked for through `Ui::take_wanted`;
//!   [`Menu::picture`] says what each one shows. `color:<n>` (a plain colour)
//!   comes from [`Menu::take_pictures`]; a skin may draw a flag instead.
//! * Ids below are texts for `node::id`; `<…>` is filled in, for example
//!   `campaign:s2:roman`. Ids of rows are stable while the data changes.
//!
//! ## Pages
//!
//! | Kind | Slots, the most important first | Ids |
//! |---|---|---|
//! | `start` | `main`, `people`, `news`, `more`, `help` | `main`: `continue` (picture, only if there is a last game), `campaigns`, `free`, `ranked`; only `files` if no game is there. `more`: `online`, `saves`, `options`, `extras` (opens that page), `quit`; what is behind `extras` is in `Page::aside` as well, for looks whose scenery has a place for it. Somebody alone finds a small `people` with the own name in `more`; `people` (Party, id `people`), with a second person or other machines: everybody at this screen, each with an id `person:<seat>`, and the other machines of the room, `house:<machine>`; pressing any of them opens the page `people`. `news` (Items, 0 or 1): `news` |
//! | `start` in the menu of one original game (`World::only`) | `main`, `switch`, `people`, `news`, `support`, `help` | `main`: `tutorial`, `single`, `online`, `continue` (only if there is a last game), `saves`, then as `Rank::Small` with signs, to stand side by side, `behind:support`, `options` and `editor` (not for Settlers I), and after them `quit`. `single` changes `main`: `campaigns`, `maps`, `generator`, small `people`, `honours`, `minds`, and the way back (`BACK`). `switch`: `games`, the way to another one: the name of the game itself is the button. `news`: `news`, `Rank::Main` if a new version came while the program was running, else which version this is. `support`: `manual`, `controls`, `chains`, `intro` (its film), `news`, `report`, `credits`. `people`: only while several play |
//! | the same with the option `menus_tidy` off | `main`, `people`, `news`, `more`, `help` | `main`: the entries that game had, `tutorial`, `campaigns`, `free`, `saves`, `credits`, `editor`, `replays`, `campaign:<id>`, `pack:<n>` (an add-on), `manual`; a single `Rank::Small` was not there and stands aside. `more`: all the rest, `report`, and `games` |
//! | `games` | `main`, `manner`, `guests`, `more`, `rules`, `help` | the original games whose menu one can have, `World::originals`. It looks the same in every look ([`choice`]): `Usual` arranges it. `main`: `look:<game>` (`s1` … `s4`, `wl`), with the name of the game from its files as its picture, `chosen` is the one in use, `sign: Lock` if its files are missing: that opens the page `files` with this game chosen. At the first start (`World::first`) it is the page with the first questions, and choosing a game answers them: `manner` (Items) has whose interface, `manner-new` (ours for all games, chosen until somebody says otherwise) and `manner-old`, `rules` (Options, behind the button `behind:rules` of `more`) `opt:<key>`, what the program may do by itself. `guests` (Options, one, with two games or more): `opt:guests`, whether what the other games have is there, too. `more`: `sources`, `extra` (the platform's own) |
//! | `extras` | `main`, `help` | the ways that are not needed for playing. `main`: `replays`, `editor`, `sources`, `minds`, `chains`, `book`, `honours`, `extra` (the platform's own), `report` (for the makers of the program), `credits` |
//! | `campaigns` | `main`, `game` (tabs), `story`, `preset`, `more`, `help` | `main`: `campaign:<id>` with `progress`, badge, `sign: Lock` if files are missing. `more`: `keep-progress`, `take-progress` (what has been won, as a file) |
//! | `campaign` | `main`, `story`, `act`, `help` | `main`: `mission:<id>`, `chosen`, `sign: Check` if won, `Lock` if not open yet; `place` on the campaign's picture if it has one (Settlers II's world), then the picture is `story.pic`. A press opens `briefing`, as `briefing` in `act` does for the one that is chosen |
//! | `briefing` | `main`, `story`, `act`, `difficulty`, `preset`, `more` | before a mission: `main` its land with everybody's place (`Body::Own`, only if there is a picture). `act`: `play`, `together` (with other people). `more`: `listen` (read aloud, or stop it; only if it is spoken), `tips` (shown or hidden) |
//! | `free` | `people`, `map`, `act`, `rules`, `level`, `open`, `door`, `chat`, `say`, `more`, `help`; `story` instead of `people` and `rules` while the map is read | `people` (People, id `places`), rows `place:<n>` with cells: number on the colour, `who:<n>`, `tribe:<n>`, `team:<n>`, state; `watch:<machine>.<n>` for people who only watch. A computer player that cheats says so in the note of its row. `map` (Items, one): `maps` with picture. `act`: `begin` (start, or ready for guests), or `other-release` for a guest whose release has other rules. `rules`: `rules-preset` (like which preset the rules are; the note says what else; its name opens the page `preset` for them, also for guests), `opt:peace_time`, `opt:same_tribes`, then `more-rules`, a line that folds all others (`Entry::folds`) and says what is set there: `opt:goal` or `wl-goal` (the name opens a sheet with all of them and what they mean), `opt:goal_time`, `wl-minutes`, `tribes-of`, `wl-start`, `wl-peaceful`, `goods`, `shared`, `repeat` (says how often the map is there, opens that page), `modes` (says which ones take part, opens that page), `opt:<key>`. In a mission only `level-of-mission` and `opt:<key>`. `level` (Pick `computers`, only for the host): how strong the computer players are; those that somebody has chosen at their place stay. `open` (Pick): who may join. `door` (Items): `code`, `address` to copy. `chat` (Story), `say` (Search): only while others are there. `more`: `fill` (while a place is free: computer players on all of them), `everybody` (computer players, strength and teams for all places at once), `starts` (unless people begin where the map says), `generator`, `people`, `simulate` (begins with the panel for trying things), `duel`, `online`, `clean` (while everything is as last time: begin anew), `plans` |
//! | `starts` | `main`, `hand`, `rules`, `act`, `more`, `help`; `story` instead of all while the map is read | where people begin. `main` (Own): `land`, the picture of the map (`Kind::Plot`) with places and areas; what somebody points at is said in the note of the page. `hand` (Items): what the pointer sets, `area:<team>` and `at:<place>`, with a plain picture of the colour. `rules`: `opt:<key>`. `act`: `done`. `more`: `suggest` (areas), `settle` (places for all), `clear` |
//! | `repeat` | `main`, `list`, `act`, `more`, `help`; `story` instead of all while the map is read | the map several times side by side. `main` (Own): `land`, the picture of it with lines between the copies. `list` (Options): `across`, `down`, `mirrored` (only where the ground allows it), `as-needed`. How many have room is said in the note of the page. `act`: `done`. `more`: `one-more` (a computer player), `once` |
//! | `modes` | `list`, `story`, `rules` (Options), `act`, `more`, `help`; only `story` if there are none | scripts that change what the match is about. `list`: `mode:/` (the map's own) and `mode:<id>`, `sign: Check` if it takes part, `Cross` if it has a mistake; pressing the chosen one takes it or leaves it out. `rules`: `set:<key>` of the chosen one if it takes part. `act`: `take` or `remove`, `done`. `more`: `folder`. Guests see those that take part |
//! | `maps` | `list`, `story`, `act`, `game` (tabs), `search`, `filter`, `more`; in the menu of one original game also `tabs` and `kind` (Pick) | `tabs`: `folders`, all maps, or the folders that game had, and random ones. `kind`: `map-kind`. `list`: `map:<path>`. `act`: `take` (play it, or open it in the editor), `edit`, `folder`. `filter`: `filter:<name>`; the choices of `filter:origin` end with the sources that have brought maps. `source`: what `sources` says about where the map is from. `more`: `generator`, `map-key`, `sources` (there: its maps) |
//! | `library` | `list`, `story`, `act`, `game` (tabs), `search`, `filter` | maps, campaigns and free data of a game: those whose licence lets us load them, and those of collections, which are loaded on their pages; reached from `sources`. `list`: `item:<id>` with `progress` while loading, `sign: Check` if it is here, `Globe` if it can only be had on its own page; `folder:<group>` for a part of a collection, `folder:` the way out of it. `act`: `download`, `play`, `cancel`, `remove`, `page` (the original page), `downloads`, `file`, `collection`, `open-group`, `all-groups`. `filter`: `filter:<name>`. `more`: `again` |
//! | `generator` | `main` (Options), `game` (tabs, at the basics), `folders` (tabs, as on the page of the maps in the menu of one original game), `tabs` (the basics and "more"; behind that the groups of all other settings), `story` (the map as it will be), `act`, `locks` (Options, after the button `locks`), `more`, `help` | `main`: `dial:<id>`, among the basics also `seed`, `symmetry` and `map-key` (open these pages), first behind "more" `recipe` (the templates). `act`: `take`, `surprise` (not at the basics), `reseed`, `no-sketch` (if there is a sketch). `locks`: `lock:<id>`, `lock:seed` for the name of the map, too. `more`: `undo`, `reset`, at the basics `plans` (a text is pasted there, too) and `copy`, else `sketch` (draw where land and mountains are) and `locks` |
//! | `map-key` | `main` (Options), `game` (tabs), `folders` (tabs, as on the page of the generator), `story` (the map as it will be), `act`, `more`, `help`; only `story` without Settlers III and IV | the random maps of the originals. `main`: `key-text` (the key that holds all settings, to read, type and copy), `key-seed`, `key-size`, `key-land` and `key-minerals` (only Settlers IV), `key-mirror`, `key-players`, `key-teams` (from three players on). `act`: `take`, `reseed`. `more`: `copy`, `paste`, `reset`, `generator` (ours) |
//! | `symmetry` | `main`, `rules` (Options), `story` (the map as it will be), `act`, `help` | how the land of a random map repeats itself. `main`: `kind:<word>` with a picture of each; if a game has no such kinds: what else stands in `rules`. `rules`: `dial:<id>`. `act`: `done` |
//! | `online` | `list`, `story`, `act`, `tabs` (games, friends), `code` (Search), `game`, `account`, `more`, `help` | `list`: `room:<id>`, or `friend:<id>`, `request:<id>`. `act`: `join-code` (when something is typed), `join`, `watch`; `accept`, `decline`, `remove`, `add-friend`. `code`: type a code or an address, on the other tab a friend's name. `account` (Items, one): `account`. `more`: `host`, `ranked`, `copy-friend` |
//! | `ranked` | `main`, `list`, `story`, `game` (tabs), `help` | `main`: `seek` (look for somebody, or stop). `list`: the ladder, `rank:<n>` |
//! | `saves` | `list`, `story`, `act`, `game` (tabs), `search`, `more` | `list`: `save:<id>`, `sign: Globe` if it is elsewhere, `Swap` if another build has written it; or first the maps, `folder:<map>`: that one opens, its name is the title then, and "back" leads out of it (not with the option `save_folders` off). `act`: `load`, `host` (network games), `download`, `rename`, `delete`. `more`: `replays`, in the menu of one original game |
//! | `saving` | `name` (Search), `save`, `search`, `map`, `list` (Own), `story`, `act` | the savegames of the match below (`World::saving`), which every look arranges in the same way, as a window over it. `name`: the field `save-name`. `save`: `save`. `search`: only if there are many. `map` (`save-map`): the maps, that of the match first, only if there are several. `list`: lines `save:<id>` with columns, of one map or of what is searched, and beside them lines `folder:<map>` where it is wide enough. `story`: why there are none. `act`: `load`, `overwrite`, `rename`, `delete` |
//! | `replays` | `list`, `story`, `act`, `game` (tabs), `search` | `list`: `replay:<id>`. `act`: `watch`, `together` (with other people), `keep`, `rename`, `delete` |
//! | `options` | `main` (Options), `tabs`, `search` (goes through all), `more` | everything there is to set. `tabs`: `category`, the groups, and one more while somebody searches or looks at what is changed (opens a list where there is no room). One tab for each of [`World::groups`](world::World::groups) that has something here: `general`, one for each game that is installed (over a match and in the menu of one game only that one), and `match`, what new matches begin with. `main`: first `preset`, with three choices side by side; then `opt:<key>` under `head:<part>` (`opt:menu` with the words of the first start, and below it `menu-look` while the menu is ours), and `all:<name>` for several that one line sets alike ([`World::together`](world::World::together)); last `experts`, which shows and hides all others of the group below it, for a game with `values:<game>` (its numbers). In `general` also `controls` (opens that page), `news`, `report-waiting` (reports that could not be sent yet, `drop:<id>`), over a running match first `to-replay` (it goes on from one), `give-up:<player>`, `players` and `report`, and while the preset of the player has changes `changes`, which shows them with `reset`, `undo:<key>` (back to the usual value) and `numbers:<game>` (go there). Among its other options are `keep-beside` and `install` (`World::keeping`) and `first-day` (opens that page; not over a match). `more`: `sources`, `presets` |
//! | `topic` | `main` (Options), `search` | a few options that belong together (`World::topics`), such as all about steering: `opt:<key>`, under `head:<games>` if they are not of all games |
//! | `first-day` | `main` (Options), `act` | everything as on the first day, or as before that. `main`: switches for what goes, `part-settings`, and where there is something `part-presets`, `part-minds`, `part-library`, `part-saves`, `part-replays`; under `head:before` `before:<folder>` (press: bring it back). `act`: `reset`. Both ask first, and the program starts again |
//! | `preset` | `list`, `story`, `more`, `help`; for all of them also `tabs` (built in, starred, used last …), `search`, `filter` | choose one; opened by the name of every control that has a preset. At first only the few at hand are there (Vanilla, Recommended, what somebody changed, those with a star) with `more`: `all-presets`; that leads to all of them, which may be thousands. `list`: `preset:<id>`, `sign: Check` is what counts, `Star` what is starred; pressing one takes it and goes back. `filter`: `filter:group`, if there are groups. `more`: `balance` (make one of one's own), `presets` (the page to change them), `paste`; none while another one is chosen to compare with. For the rules of a match (from the page `free`) the story says what a choice changes there, `own-rules` is what somebody has changed, and `more` has `rules-back`; nothing of the settings changes then |
//! | `presets` | `list`, `story` (what is different from what it was made from, or from another one), `act`, `tabs` (the same and what was deleted lately), `search`, `more`, `help` | `list`: `preset:<id>`, `chosen` is what is looked at, `sign: Check` is what counts, `Star` what is starred; while several are marked `Check` is what is marked. `act`: `use`, `star`, `share` (as text), `other` (opens a list: copy, rename, group, compare, delete, mark several, make a balance of one's own); `restore` for a deleted one; `done`, `all`, `delete`, `other` for those that are marked. `more`: `undo` (bring back what was deleted), `compare-end`, `filters`, `paste`. `filters` opens a sheet of kind `behind` with `filter` (`filter:group`, `filter:order`, `filter:base`, `filter:game`) and `more` (`unfilter`, and for a group `group-share`, `group-file`, `group-rename`, `group-end`) |
//! | `numbers` | `main` (Options), `list` (buildings, units …), `game` (tabs), `preset`, `search`, `filter` (Options), `act`, `help`; `story` if there is nothing | `list`: `subject:<name>` with picture, `sign: Star` if something is changed. `main`: `stat:<name>`, `stat:<tribe>/<name>` for one tribe, `open:<name>` where the tribes do not have the same; the button beside a changed one is `back:<name>`. First come the numbers most people want to change, or those somebody searches for; the others stand behind `numbers-more`. `filter`: `tribe`, `filter:show`. `act`: `compare` (opens that page), `balance` (make one of one's own), `other` (opens a list: change several at once, reset this one, reset all). "Details" on a number: what it means, and what each tribe has |
//! | `compare` | `people` (what the tribes have, side by side), `list`, `search`, `filter` (Options), `help`; `story` if there is nothing | the page looks like `numbers`: its kind for looks is that one's. `people` (id `compared`): a row `line:<name>` for each number, first its name, `about:<name>`, then what each tribe has, `about:<tribe>/<name>`; pressing one opens a sheet with all about it, where it can be changed. `list`: `subject:<name>`. `filter`: `compare:peoples` (the tribes of which game, if there are guests), `filter:show` |
//! | `balance` | `tabs` (the steps), `main` (Options, the first step), `list` (what can be different), `story`, `filter` (Options, the game), `act`, `help` | A preset of one's own, step by step. `tabs`: `balance:step`. `main`: `balance:name`, `balance:about`, `balance:author`, `balance:base`, `balance:picture`. `list`: `part:<group>`, `part:all`, `part:options`. `act`: `balance:next`, `balance:new`; at the end `balance:play`, `balance:share`, `balance:file`, `presets` |
//! | `chains` | `main` (Own), `story` (Own), `help`, `game` (tabs), `tribe` (Options), `search`; only `story` while there is nothing | what every house of a tribe makes of what. `main`: the chains of goods from left to right, `house:<name>` and `thing:<kind>:<name>`, with `~<n>` behind those that stand there again. `story`: all about what is chosen, with `go:<name>` that leads to another. `tribe`: `tribe` |
//! | `duel` | `main` (Options), `tabs` (the first army or the second), `rules` (Options), `story` (how it ended), `act`, `more`, `help`; only `story` without any game | who wins? `tabs`: `army`. `main`: `army-tribe`, `men:<kind>` for every kind of soldier, `strength`. `rules`: `where`, `runs`. `act`: `fight`, or `stop`. `more`: `same` (the other army is the same), `nobody` |
//! | `help` | `list`, `story` (Own), `tabs`, `search`, `more` (0 to 3), `category` (Pick, opens a list) with the numbers; `main` (Options) instead of `list` and `story`, and `device`, with the keys; only `story` while there is nothing | over a match: everything one can look up in it. `list`: `look:<kind>:<name>`. `story`: all about what is chosen, with `go:<name>` that leads to the page `chains`. `main`: `key:<id>`, leads to the page `controls`. `act` (where a row leads to a page): `to-chains`, `to-controls`, `to-options`. `more`, by the tab: `chains`, `book`, `manual`, `controls`, `options`, `report` |
//! | `book` | `list`, `story` (Own), `game` (tabs), `search`; only `story` while there is nothing | how each game works, chapter by chapter ([`book`]). `list`: `book:<game>.<name>`. `story`: the chapter, with `go:<name>` that leads to another one or to a building on the page `chains` |
//! | `controls` | `main` (Options), `tabs` (where they count), `device`, `search`, `act`; `story` if there are none | `main`: `key:<id>`, `head:<group>` (`head:common`: as in all games). `act`: `reset`, `take-keys`, `topic:steering` (everything else about steering) |
//! | `files` | `main`, `story`, `act`, `more`, `help` | the games and their files, also the first page of all as long as no game is there: see [`first`]. `main`: `folder:<game>` (`s1` … `s4`, `wl`), note: how it is, sign `Check` (found), `Lock` (missing), `Cross` (incomplete) or `Down` (free, can be loaded, with `progress` meanwhile). Pressing one shows it, `chosen` is what `story` and `act` are about; none: all of them. `act`: `access` (the system has to allow us to see the files), `choose` (a folder), `type` (the folder as text), for a free game `get` and `cancel`, for the others `shop:<n>`, and `go-on` (to the menu, if nothing was before this page). `more`: `sources` (as the first page, once a game is here), `how`, `rescan`, `go-on` |
//! | `plans` | `list`, `story` (who plays, on which map), `act`, `more`, `search`, `help`; only `story` and `more` while there is nothing | whole matches to arrange again, or from the page `generator` the settings of random maps. `list`: `plan:last` (as last time), `plan:clean` (nothing of last time), `plan:<id>` with a name, `sign: Star` if it is starred. `act`: `take`, `star`, `share` (as text), `rename`, `delete`. `more`: `save` (what is chosen on the page before gets a name), `paste` |
//! | `my-starts` | `main` (Options), `tabs` (one for each set, if there are several); without any `story` and `act` | looks like `topic`. What somebody sets for the economy in every match of Settlers IV ([`world::MyStart`]). `main`: `keep` (what is set in the match below becomes a new one; without any it is in `act`), `head:<group>`, `start-for:<tribe>` (whoever plays it begins like this), `start-part:<part>` (whether it belongs to it; its help says what is set), `again` (this one is set to what counts in the match below), `rename`, `delete` |
//! | `sources` | `list`, `story`, `act`, `tabs`, `game` (tabs), `more`, `help` | games and add-ons: what there is, whose it is, how to get it, what of it is here ([`world::Source`]). The way there from everywhere once a game is here (`Menu::show_source`). `tabs`: games, graphics, maps, campaigns, Widelands' add-ons, and what was found in the downloads. `list`: `folder:<game>` as on `files`, followed by its copies `copy:<n>` if there are several; `source:<id>`, followed by its parts `part:<id>` if there are several; `found:<n>`. Signs: `Check` (here, or used), `Globe` (on its page), `Down` (can be loaded here, or being read, with `progress`), `Up` (a newer one), `Lock` (switched off), `Cross` (gone or incomplete). `act`: for a game as on `files` (`access`, `choose`, `type`, `get`, `cancel`, `shop:<n>`); for a copy `use-copy`, `forget-copy`, `folder`; for a source `page`, `load`, `show`, `look`, `switch`, `copy`, `campaign`, `folder`, `remove`; `take`, `take-all`. `more`: `downloads`, `file`, `hand-folder`, `library`, `rescan`, `how`, `places` (where that cannot be: `own-copies`), `stop-handing` |
//! | `players` | `list`, `story` (tribe and numbers of whoever is chosen), `act`, `more`, `help`; only `story` where nobody may cheat | everybody in the match below the pages, with the cheats. `list`: `player:<n>`, a second press plays on as this player. `act`: `play`, `look`, `tricks` (a sheet with the cheats, `goods`, `settlers`, `soldiers`, `win`, `lose`, for oneself also `switch` and `sight`; each with the word the original wants). `more`: `debug` (the debug view) |
//! | `report` | `main` (Own), `story` (what goes along and who can read it, with the picture), `act`, `more`; only `story` and `act` when it is sent | something for the makers of the program. `main`: `report-problem` and `report-idea`, `report-text` (a field of several lines), `report-along` (one tick for everything that goes along), `report-answer`. `act`: `report-send`, afterwards `report-done` or `report-again`. `more`: `report-parts` (a sheet with a tick for each part, `part-of:<name>`, and a look at it, `look-at:<name>`) |
//! | `minds` | `list`, `story`, `act`, `more`, `search`, `help` | computer players made by players. `list`: `mind:<id>`. `act`: `edit`, `copy`, `share` (as text), `delete`, or `new` if there are none. `more`: `new`, `paste` |
//! | `mind` | comes from outside, see [`Insert`] | the editor of one computer player |
//! | `people` | `people`, `act`, `help` | `people` (People, id `seats`), rows `seat:<n>`, 12 of them, with `color:<n>`, `tribe:<n>`, `team:<n>`, `ready:<seat>`; the number is the place in the match. Below them the other machines of the room, `home:<machine>` with `house:<machine>` (pressing it folds its people away), each followed by its people `afar:<machine>.<n>` unless there is only one; `Person::who` says what a row is about. `act`: `begin`, `leave`, `apart` (leave the room, or close it) |
//! | `editor` | `main`, `list`, `story`, `act`, `help` | `main`: `new-map`, `generator`, `maps`. `list`: `recent:<path>`. `act`: `open` |
//! | `new-map` | `main` (Options), `act`, `help`; `story` if there is no game to make a map for | `main`: `new-game`, `new-width`, `new-height`, `new-players`, `new-ground`. `act`: `create`, `sketch` |
//! | `land` | `tools`, `drawer`, `kind`, `set`, `act`, `quick`, `mini`, `size`, `say`, `wheel` | comes from outside: bars over the land of the map editor, see [`land`]. A skin that has none of its own answers `None` |
//! | `honours` | `list`, `story` | `list`: `honour:<id>`, `progress`, `sign: Check` |
//! | `credits` | `list`, `story`, `act` | `list`: `credit:<n>`. `act`: `page` (its page in the browser) |
//! | `news` | `list`, `story`, `act` | what every version brought. `list` (if there is more than one): `news:<version>`, its name says too whether it is new or the one that runs, `note` the day; `news:new`, all of these. `act`: `restart`, `later`, or `ok` |
//! | `own-copies` | `main` (Items, one of them chosen), `rules` (Options), `story`, `act`, `help` | the page looks like the one of the first start. The games in a copy of our own ([`world::OwnCopies`]), only if somebody wants one. `main`: `own-leave`, `own-make`, `own-drop`, `own-all`. `rules`: `own:<game>`, `own:hd` for the graphics of the community. `act`: `own-ok` |
//! | `places` | `main` (Options) | looks like `first-day`. Where everything of ours lies ([`world::Places`]): `place:<what>` (press: open the folder), then `own-copies` (opens that page), `install`, `keep-beside` and `edition` as among the options, and `cleanup` (opens that page), all under `head:<n>` |
//! | `cleanup` | `main` (Options), `act` | looks like `first-day`. What can go: a switch for each, `spare:<id>`, under `head:<n>`, nothing ticked beforehand; `spare-downloads` looks through the player's downloads, too. `act`: `cleanup-ok`, which asks first |
//! | `edition` | `main` (Items, one of them chosen), `rules` (Options), `story`, `act`, `help` | looks like `own-copies`. Everything in one folder or one ZIP file, and back onto a computer ([`world::Edition`]). `main`: `edition-back`, `edition-folder`, `edition-zip`. `rules`: `edition-where`, `edition:program`, `edition:<game>`, `edition:hd`, `edition:fetched`, `edition:settings`, `edition:saves`. `act`: `edition-ok`, `edition-show` |
//! | `setup` | `main` (Items, one of them chosen), or behind "More" `rules` (Options); `story`, `act`, `more`, `help` | the page looks like the one of the first start: its kind for looks is that one's. The program puts itself on the computer ([`world::Installing`]), then come `files` and `welcome`. `main`: `setup-install`, `setup-portable`; if it is there already `setup-update`, `setup-portable`, `setup-remove`. `rules`: `opt:language`, `setup-folder`, `setup-newest`, `setup-in-menu`, `setup-on-desktop`. `act`: `setup-ok`, with `progress` while it is being done, then `setup-play` and `setup-close`. `more`: `setup-more` and `setup-start` (only for a try), or `setup-less` that leads back. The games are in `Page::aside`, `setup-game:<game>`, for looks that have a place for them |
//! | `update` | `story`, `act` | a newer version comes before the start page ([`world::Update`]); it looks like the one of the first start, too. `act`: `update-bar` with `progress`, and `play` past it |
//! | `welcome` | `main` (Items, one of them chosen), `rules` (Options), `story`, `act`, `help`; the options are in `main` if somebody has chosen already | the first start without any game (with one it is the page `games`): whose interface somebody wants, the originals' or ours, and what the program may do. `main`: `manner-old`, `manner-new`. `rules`: `opt:<key>`. `act`: `ok` |
//! | `loading` | `story`, `bar`, `act` | `bar` (Items, one): `bar` with `progress`. `act`: `stop` |
//! | `result` | `story`, `people`, `tabs`, `act` | `people` (id `scores`): a table of numbers, rows `score:<n>`, or one of them as curves (`chart`, people point at a time) or shares; `tabs` chooses. `story` only where there is something to tell. `act`: `next`, `again`, `watch`, `start` |
//!
//! A page with nothing to show yet ("no savegames yet") has a `story` that says
//! so, and sometimes nothing else.
//!
//! ## Sheets
//!
//! They lie over a page and are arranged like pages: `Skin::arrange` gets them
//! with these kinds. Leave the plate away, it becomes `Plate::Sheet`.
//!
//! | Kind | Slots | Ids |
//! |---|---|---|
//! | `choose` | `main` (Items, `chosen`) | a short list next to what was pressed: tribe, team, colour, category, group, what else can be done with a preset. `choice:<n>` |
//! | `seat` | `main` (Items: who plays here), `story` (who the computer player is and how it cheats), `cheats` (Options), `level` (Pick), `tribe`, `color` (Items), `team` (Pick), `handicap` (Options), `more`, `help` | everything about one place of a match. `main`: `sit`, `watch`, `nobody`, `closed`, `ai:<id>` (note: "cheats" if it does). `cheats`: `cheat:<name>`, only those that can be switched. `tribe`: `its-tribe:<n>`. `color`: `its-color:<n>`. `handicap`: `handicap` (none, "Hardcore", own numbers) and with own numbers `handicap:<name>`. `more`: `minds`. For all places at once: `main` (`all-ai:<id>`), `level`, `team`, `handicap` (Picks), `more` (`all-fill`, `all-empty`), `help` |
//! | `message` | `story`, `text` (Search, if something is typed), `act` | a question with a few answers, or an error. `answer:<n>`; the first is the harmless one |
//! | `behind` | the one slot it was asked for, or several | see "Nothing may be lost" |
//!
//! ## Pieces for skins
//!
//! [`usual::line`] and [`usual::lines`] draw a list with sign, badge and
//! progress in every row, [`usual::shelf`] a row of cards, [`usual::opens`] and
//! [`usual::opens_all`] the buttons for what has no room, [`usual::arrange`] a
//! whole page. [`sample`] has a made-up world with a lot in it and one with
//! nearly nothing, and one with two thousand presets, for a skin's own tests and pictures.
//!
//! # For the client
//!
//! See [`Menu`].
#![forbid(unsafe_code)]

pub mod book;
mod chain;
pub mod choice;
pub mod choosing;
pub mod first;
pub mod land;
mod watch;
mod memory;
mod menu;
mod out;
mod pages;
pub mod sample;
pub mod shared;
mod telling;
pub mod thanks;
pub mod usual;
pub mod words;
pub mod world;

pub use menu::{BESIDE, Insert, KINDS, Menu, Question, behind};
pub use out::{EditionStep, Errand, Out, OwnStep, PlacesStep, SetupStep, Written};
