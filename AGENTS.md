# Working on Wusel Engine

Notes for everyone who changes the code — people and coding agents alike.

## The project

A clean-room engine for The Settlers IV, written in Rust, that plays the
game from the player's own installation.

| Path | What |
|---|---|
| `crates/wusel-formats` | Readers for the game's file formats (graphics, maps, saves, sounds, texts, videos) |
| `crates/wusel-lzhl` | Reads and writes the compressed chunks of Settlers IV maps and savegames |
| `crates/wusel-formats-s1`, `-s2`, `-s3` | The same for the older games (Settlers I with its map generator); their data tests read whole installations (`WUSEL_DATA_S1`, `_S2`, `_S3`). `s1-inspect`, `s2-inspect` and `s3-inspect` show what is in the files |
| `crates/wusel-formats-hd` | Reads the community HD graphics some players have in their Settlers IV installation (`Plugins/HDPatch`): data files only, nothing of them is ever shipped; the player can hand over a folder or archive on the page "Games and add-ons". Drawn by `wusel-engine/src/hd.rs` and `landscape.rs`. `hd-inspect` lists and checks them |
| `crates/wusel-formats-wl` | Reads the data files of Widelands (tribes, world, add-ons, maps, pictures) with an evaluator for the part of Lua they use. The tests that need the original files take them from `WUSEL_DATA_WL` (its `data` folder). `wl-inspect` shows what is in them |
| `crates/wusel-game` | The simulation: deterministic, no rendering |
| `crates/wusel-s2` | The rules of Settlers II, ported from Return to the Roots: one serializable `State`, stepped by game frames. `s2-sim` runs maps without a window. Settlers I is played by the same rules with its own differences on top: `src/first.rs` (settlers who are born one by one, knights, houses, costs, borders) and `src/first_land.rs` (its worlds); a player has `Player::first` then |
| `crates/wusel-ai` | Tools for computer players: resource maps, site search, road planning, jobs, a budget per tick, and for Settlers II and III (`s3`) a `View` of the match that knows what the player may see |
| `crates/wusel-ai-s2` | Computer players for Settlers II. `aijh` is the one of Return to the Roots. `cargo run --release -p wusel-ai-s2 --example arena` plays matches and tournaments without a window |
| `crates/wusel-ai-s3` | Computer players for Settlers III. `jsettlers` is the one of JSettlers, with its known faults repaired by the switches in `Fixes`. `src/mono` has those of monoSettlers: `monosettlers` plays another of its characters with every tribe, and each of them can be chosen, too. `cargo run --release -p wusel-ai-s3 --example arena` plays matches without a window |
| `crates/wusel-ai-wl` | Computer players for Widelands. `wl-steward` reads from the data files what each building makes and needs, so it plays every tribe. `cargo run --release -p wusel-ai-wl --example arena` plays matches without a window and tells what is missing (`--list`, `--houses`, `--wishes`, `--never`), also on maps of Settlers II |
| `crates/wusel-s3` | The rules of Settlers III, ported from JSettlers, in the same way: one `State`, stepped every 25 ms. `s3-sim` runs maps without a window. The tribes of Settlers IV are further peoples here: their buildings are the tables `data/buildings-{viking,mayan,trojan,roman-iv}.txt`, their numbers are in `numbers.rs` (with monoSettlers' balancing: `mono.rs`), what else is their own in `kinds.rs` and `magic.rs`. `examples/duel.rs` compares the armies of all peoples, `wusel-ai-s3`'s example `arena` lets computer players do it. (*Guests* are something else: players of another game on the same map, `guests.rs`) |
| `crates/wusel-wl` | The rules of Widelands, ported from the original in the same way: one `State` with everything in it, stepped every 50 ms, players counted from 1. It knows no tribe by name: everything comes from the data files. `src/sweep.rs` tries every building of every tribe, `src/fights.rs` the soldiers (both with `WUSEL_DATA_WL`). `src/from_s2.rs` makes a map of Settlers II one of Widelands, `src/stone.rs` puts stone into mountains that have none (an option); `tests/s2_maps.rs` compares all maps |
| `crates/wusel-script` | The Lua dialect of the map scripts of Settlers IV |
| `crates/wusel-lua` | Lua 5.3 for Widelands' data, maps and campaigns: deterministic, its whole state can be saved |
| `crates/wusel-match` | A match: the state of every game that takes part, stepped together. Network play, replays and sessions work on this and know no game's rules. `adopted.rs` lists the tribes of one game that are full tribes of another. On maps of Settlers II the host chooses whose tribes and rules a match has (`GameId::rules`, `Setup::set_rules`): those of the map or those of Widelands, for which `Setup::converted` makes the map one of its own; `Scenery` keeps what the map looked like. `lends.rs`: what the copy in use of a game lacks (music, films, texts, maps) is read from another copy of it, never anything the rules go by |
| `crates/wusel-catalog` | One list of the campaigns and maps of all installed games, with progress and small pictures; texts for the menus. No drawing. Settlers I has no map files: names like `8667715887436237-3.s1world` (number and size) stand for its worlds everywhere (`src/worlds.rs`; `cargo run --release -p wusel-match --example worlds` looks for good ones) |
| `crates/wusel-library` | What others have made: `library/known-sources.toml` says what there is and where people get it; what they hand over is recognised by its contents, unpacked safely and kept (`hand.rs`, `recognise.rs`, `unpack.rs`, `kept.rs`). What has a free licence can be loaded with one press, from a signed list with previews, credits, licences and links (`built-in/` is that list as it was at the release). Nothing of another site is in this repository except small sketches of maps whose licence allows it |
| `crates/wusel-layout` | Loads savegames of older versions: the stored layouts of a game's state, converted by name. Every rules crate and `wusel-match` has its own `save_layout.rs` |
| `crates/wusel-mind`, `-ui` | Computer players that people make in the game: recipes, the thinking, a quick preview; and the page to edit them |
| `crates/wusel-chains` | What a tribe makes of what: every building with its recipes, crew, costs and place, computed from the rules in force (never typed in), and the chains of goods they form, for every tribe of every game. The page `chains` of the menus shows it, also over a match (`wusel-engine/src/home/chains.rs`). `cargo run -p wusel-chains --example chains s3 0` prints a tribe |
| `crates/wusel-options` | The table of all options of all games, presets, their files and texts. Knows no rules and no window |
| `crates/wusel-files` | Writes files so that everybody finds either the old or the new one, also with several threads and programs at once. Use it for all that is written more than once (settings, progress, savegames, caches) |
| `crates/wusel-share` | Presets and map recipes as a line of text for a chat |
| `crates/wusel-sound` | Sound of all games: mixer, music (MIDI, CD tracks, MP3), which action makes which sound when |
| `crates/wusel-stats` | The numbers of buildings and units that people can change, as plain data: the list every game gives, the changes of a preset |
| `crates/wusel-ui` | Widgets, layout, focus and themes for every screen outside a match: controller, touch and mouse, one to twelve people. A look of the menus is a `Skin` |
| `crates/wusel-menu` | All pages outside a match for all games (campaigns, free play, network, library, map generator, options), without a window, a file or a network: the client puts what there is into a `World` and carries out the `Out`s it gets back (`wusel-engine/src/home/`). The table in `src/lib.rs` names every page and its parts |
| `crates/wusel-skin-living` | Another look: places on a living map, campaigns as islands, missions as flags along a road. All pictures are drawn in code |
| `crates/wusel-skin-storybook` | A look of these pages: a picture book of cut paper that stands in the running match. `land.rs` makes paper maps of any land |
| `crates/wusel-skin-stone` | Another look: the masons' work, a gate and a hall in the style of the people somebody played last. Its pictures are rendered with Blender (`art/menu/stone/`), its files read in the background; `chisel.rs` lays the last hand on a painted page |
| `crates/wusel-skin-toybox` | A look of these pages: big toy blocks with little settlers on them, over a running match. All pictures are drawn in code. The option `menu` chooses the look (`Look` in `wusel-engine/src/home/mod.rs`) |
| `crates/wusel-skin-village` | The look they have unless one chooses another: a settlement seen from above, every page is a room of one of its houses. Pictures are made with Blender (`art/menu/village`), where everything stands is in `src/village.scene` |
| `crates/wusel-skin-oak` | Another look: the carpenter's work. Boards hang on chains from beams over the running match, settlers sit on them, a lantern shows what has the focus. The pieces of wood are rendered one by one (`art/menu/oak`); `hall.rs` hangs the pages, `start.rs` the first one, `life.rs` cuts long boards, moves the settlers and brings the evening |
| `crates/wusel-map` | The map editor without a window: the document (our own `.wuselmap`, import and export of the original formats), tools with undo, the rules for the ground, checks. `wusel-map` converts and checks maps |
| `crates/wusel-map-ui` | The window of the map editor for all games: `Desk` (tools, pages, input by mouse, fingers and controller) over a `Canvas` that draws the land. The client carries out the `Out`s; a game's graphics are one more `Canvas` (Settlers IV's is `wusel-engine/src/home/ground.rs`, the editor in the client `home/bench.rs`). The example `pictures` photographs every page, `tests/pages.rs` checks each in all looks and languages |
| `crates/wusel-mapgen` | Random maps for all games: a `Recipe` (seed and settings by name, shared as `WuselMap1-…`) makes the same map everywhere. It can hold a `Sketch`, a coarse drawing the steps follow through their `Guide` (example `sketches`). Every step has a version of its own: a changed step gets a new one, `tests/codes.txt` only grows |
| `crates/wusel-mapkeys` | Random maps of the original games, from keys. `s4`: a `Key` of Settlers IV (`LSGN5SF0`) gives the same map as there, in whole numbers. `s3`: maps like those of Settlers III, by what was measured on its own (`tests/like_three.rs`); size and mirror are its settings, seed, players and the key are ours. There is no file: the name `RD_<key>.s4world` or `.s3world` stands for the map in lists, saved setups and wherever a map is opened (`wusel_match::setup::random`); matches, saves and replays hold the whole land. **What a key gives must never change** (`tests/`: sums, and numbers of a map the original made) |
| `crates/wusel-players` | Any number of players: a set of them that grows, a colour and a number for everybody |
| `crates/wusel-net` | Lockstep multiplayer and its UDP transport; `release.rs` says which releases can play together |
| `crates/wusel-rules` | The number of each game's rules, made from the sources ("Who can play with whom") |
| `crates/wusel-gpu` | Drawing shared by the views of all games: GPU set-up, sprite atlas and batch, text, camera, pictures without a window |
| `crates/wusel-view-s2`, `crates/wusel-view-s3` | Draw a match of Settlers II / III from plain lists of what is there. They ask a `Look` for every picture, so another game's graphics can stand in. `s2-view` and `s3-view` render maps into PNGs |
| `crates/wusel-view-wl` | Draws a match of Widelands with the pictures of its data files: what a player sees and remembers, land, roads, small map. `wl-view` draws maps and saved matches into PNGs. `src/second` shows a match to the view of Settlers II instead, which draws it with the pictures of II, III or IV: `equals.rs` says which house, worker, ware, tree and ground stands for which (`cargo run -p wusel-view-wl --example stand-ins <data>` lists the stand-ins), `stage.rs` makes the scene, `own.rs` has Widelands' own pictures for whatever has no equal, `map.rs` the looks of a map of Settlers II that the match is on |
| `crates/wusel-looks` | Looks: one game's graphics for another game's rules (Settlers IV and III for Settlers II and I, II for I, Settlers IV for Settlers III, tribes of Settlers III for Settlers IV; II, III and IV for Widelands), with the table of what corresponds to what. `guise.rs`: all peoples in one list; each people of II and I can look like any of them (options `look_romans` …, only drawing), put together in `wardrobe.rs` for the tables of II, I and Widelands. `look-view OUT.png X,Y III` draws a demo settlement in any look. `s3_for_s4.rs`: a player with a *guise* (`Place::guise`: Settlers IV's economy, the houses and people of a tribe of Settlers III), drawn by the client's `guise.rs` on the sites of Settlers IV. What Settlers III lacks shows a drawing of our own, or something similar until there is one: `cargo test -p wusel-looks stand_ins -- --nocapture` lists those. `s3-look` in `wusel-play-s3` draws everything of a kind as a tribe of Settlers IV shows it |
| `crates/wusel-portraits` | Single pictures (RGBA, no graphics card) of a tribe and its buildings from the installed games, for menus and help pages: `Portraits::get(tribe, thing)`. Opens a game's files when they are first needed; call it on a thread and `close` it afterwards. `cargo run -p wusel-portraits --example portraits OUT.png` draws all tribes |
| `crates/wusel-drawings` | Our own pictures of buildings that a tribe of the original games does not have, for rules of other games and of addons. `Look`s show them for a building whose `own` is set. `people` has figures that move (people, carts, ships) with the player's colour as a part of its own. `folk` has what the trades of Widelands wear over the plain helper of II, what they hold and handle at their work outside, and its pack animals; `wares` its wares; `land` its fields, bushes and ponds. `small` has goods, buttons of spells and miracles, and what is seen when they work. The programs that paint them are in `art/buildings` and `art/people` |
| `crates/wusel-ui-s2` | The original in-game interface of Settlers II, for one player or a split screen. `s2-ui` renders its windows |
| `crates/wusel-play-s2` | Settlers II to sit down at, one to twelve people at one screen: rules, view, interface and input put together. The client uses it through `wusel-engine/src/table/s2.rs`. `s2-play` plays or films a map without the client |
| `crates/wusel-play-s3` | The same for Settlers III (`wusel-engine/src/table/s3.rs`, `s3-play`) |
| `crates/wusel-play-wl` | The same for Widelands (`wusel-engine/src/table/wl.rs`), with its interface: windows that are made anew for every picture (`pages/`), from its own pictures and translations. The example `wl-table` opens windows of a saved match and draws them into PNGs, also with other pictures (`look all=s2`). `dress.rs` puts them on while the match goes on |
| `crates/wusel-ui-s3` | The original in-game interface of Settlers III: side panel with all pages, for one player or a split screen. `s3-ui` renders its pages |
| `crates/wusel-input` | Keyboard, mice, touch and controllers for up to twelve people: devices, who plays with which, actions and their keys, button pictures. Knows no game |
| `crates/wusel-engine` | The game client (window, menus, rendering, sound, input) |
| `crates/wusel-tool` | `wusel-tool`: inspect and export the game's files; a download of its own (`wusel-tool-<version>-windows.zip`, `-linux.tar.gz`), in none of the players' packages |
| `android/` | The Android app around the client |
| `packaging/` | macOS bundle and what its build on Linux needs, PortMaster package, icon |
| `art/` | The programs that paint our own pictures, with how to run them |

Build with `cargo build`; run `cargo test --workspace` before every pull
request. Tests that need the game's files skip themselves without them;
with an installation they run too (`WUSEL_DATA=<game folder>`).
`wusel-engine <map> --shot out.png --size 1280x720` renders a picture
without a window; `WUSEL_PAGES="open campaigns; shot a.png" wusel-engine`
walks through the menu without one (steps: `wusel-engine/src/home/script.rs`;
`WUSEL_HOME=<folder>` keeps your own settings out of it).
`--no-world` leaves out the land and everybody on it, on the screen too: for
computers with a weak graphics card and to try the interface. The option
`debug_view` puts a page over a match (ticks, times, pictures, memory, seed and
checksum; Ctrl+F3 hides it). Where nobody plays against others over the network, or
the rules allow cheats, it tells what is under the pointer, too, and its first line or
Shift+F3 shows the other players without fog, with what a computer player plans
(`Brain::plans`).
`--repeat 2x3` plays the map that often side by side with somebody on every
place (`2x3m`: every other copy mirrored); `wusel_match::repeat` makes such
land for all games, and `wusel_map::memory` says how much memory it takes: a
machine that cannot give so much refuses it (`WUSEL_MEMORY=<MB>` tries that).

After changes to the rules, orders, savegames, the network or the readers of
files let the monkey loose for a minute: `cargo run --release -p wusel-match
--example monkey` plays random matches (any game, map, options and computer
players, with orders that make no sense) and compares two runs, saving and
loading, and the replay; `--net` does it over a bad network, `--files` with
damaged maps, states and codes. A fault comes with a seed that repeats it.
Set `CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS=true` to notice overflows. In the
client the steps `check` (all menu pages) and `monkey` (clicks in a match) of
`WUSEL_PAGES` do the same for the interface.

## Everything beyond the original is an option

The original game is the reference. Whatever the engine does differently —
a convenience, a fix of an original bug, better graphics, a new control, a
new mode — must be:

1. **in the settings menu and switchable**: one option, on its own, that
   turns it off completely;
2. **in the right category** of the settings list, with a name and a short
   description for players in every language the engine ships
   (`crates/wusel-engine/i18n/*.ftl`);
3. **in every built-in preset** with a deliberate value:
   - *Vanilla*: off — as close to the original as possible; nothing the
     original could not do;
   - *Vanilla+*: on only for obvious conveniences (any resolution …) and
     fixes of original bugs, so the game still feels the same;
   - *Recommended* (the default): on for non-obtrusive improvements of the
     interface and the picture, but no significant change of the gameplay;
4. **shared or personal** — declared with `rule(…)` or `local(…)` in the
   table and listed in the test `shared_or_personal` of its crate:
   - `rule`: must be the same for every player of a network game, because
     it changes the game itself or would give one player an edge over the
     others (a rule change, a different simulation, a cheat or test tool,
     a mode the host offers). The host's values travel to every guest when
     the game starts (`Msg::Options`) and apply on every machine until it
     ends; the settings screen marks these options and locks them during
     the game. An option that changes the simulation must also reach the
     game's setup, so that savegames and replays carry it;
   - `local`: only changes what one player sees or how they control the
     game (picture, interface, sound, recording replays); every player
     keeps their own.

   When in doubt, `rule`.

When you add an option, look at the presets again: does each built-in
preset still match its description?

### Adding an option

1. A line in `crates/wusel-options/src/table.rs`: key, category, kind, the
   games it does something in, its values in Vanilla, Vanilla+ and Recommended.
   **The value 0 is the original.** If another game has the same idea already,
   add your game to that option instead of making a second one.
2. Its texts in every language: `opt-<key>`, `opt-<key>-desc` and a name for
   each choice. Say what it does and how the original behaves, for players, in
   one or two short sentences: they stand in a strip at the lower edge. What is
   really needed beyond that goes into `opt-<key>-more`, which people read behind
   "Details". A choice whose values need words of their own has
   `<text of the value>-help`, also short.
3. If it is a rule: a line in both directions in
   `crates/wusel-match/src/options.rs`, which turns options into the types of the
   rules. The rules themselves know nothing of presets, and the option must be
   part of the match's state. Anything else the client asks for by key
   (`options::on("key")`).
4. `cargo test -p wusel-options -p wusel-match` tells what is missing.
5. Personal options also change while a match runs (the settings over it, `home/over.rs`,
   and the key for other graphics, `options::switch_pictures`). Settlers IV reads most of
   them for every picture; whatever keeps a value looks at it again when
   `options::version()` is another number. The tables of the other games get
   `Table::refresh` then and must lose nothing of what is open.
6. The page with the options begins with picture, sound, controls and language
   (`SHORT` in the same table, about a dozen). A new one belongs there only if
   somebody who has never opened the settings before would look for it;
   everything else is found by the search and behind "Advanced", which shows the
   options of one game at a time.

The key and the words of its choices are for ever: people keep and share
presets. A key that has to change moves into `Opt::old`, a former word into
`OLD_WORDS`, new choices come last. If the meaning changes, it is a new option.
A number of a building or unit (costs, health, times) is not an option:
those are `wusel-stats`, and a preset holds the changed ones too.

## Keys and buttons

What more than one game can do has one key, one mouse button and one controller
button for all of them. `crates/wusel-input/src/alike.rs` has the table; the option
`keys` decides whether it counts (Vanilla: every game has the keys of its original).

- A new action that several games have, or that needs a key which the table uses
  already: a line there. A key only one game has stays in that game's own table
  (`keys.rs` of `wusel-play-s2`, `-s3`, `-wl` and of the client for Settlers IV).
- Its name in every language: `crates/wusel-input/i18n/*.ftl`.
- Texts never name a fixed key. The menu fills in the one that is set
  (`home/controls.rs`, `labels`).
- What somebody has set themselves always wins, and a key for a single game wins
  over the one for all games.

The tests of these crates find two things on one key and actions that lost theirs.

## Numbers people can change

A preset can change the numbers of buildings, units and spells. Each game's
rules list theirs in a file of their own: `crates/wusel-game/src/numbers.rs`
(Settlers IV), `crates/wusel-s2/src/numbers.rs`, `crates/wusel-s3/src/numbers.rs`.
One walk over all of them both makes the list and applies the changes, so a
number in the list always takes effect. A new constant that matters for play
belongs into `Numbers` there and is read from the running match
(`game.numbers()`, `state.numbers()`), also by computer players and in the
interface; the tables with the usual numbers only fill `Numbers`. The numbers
from the files of Settlers IV are read from `game.rules()` of the running match,
never from a freshly loaded copy. `wusel_match::stats` lists those of any game.

Names are for ever, since people keep and share presets: `numbers.txt` in each
of the three crates has all that ever were. `WUSEL_WRITE_NUMBERS=1` adds new
ones: `cargo test -p wusel-game --test all numbers::`, the same for `wusel-s2`, and
`cargo test -p wusel-s3 --lib names_are_for_ever`. What a number is called, and
what it means if the name does not say it, is in
`crates/wusel-catalog/i18n/numbers/*.ftl` (`cargo test -p wusel-catalog --lib`
finds missing ones).

Limits keep a match playable at both ends; `both_ends_are_playable` tries them
all, and Settlers II and III are also played with random numbers. The changes
belong to the match: in its `Setup`, its state, savegames and replays
(`Match::changes`). Campaign missions are played with the original numbers.

## The simulation is deterministic

Every machine of a network game runs the same simulation from the same
commands. In `wusel-game`: integers only (no floats), the game's own random
generator only, a fixed order of everything (no iteration over hash maps),
no clocks, no threads. All player input goes through `Command`s. The game
state is serializable: savegames, resyncs and replays use it. When the saved
layout changes, the save-format test says so.

## Who can play with whom

Every push is a release, so two people seldom have the same one. They can play
together, and watch each other's replays, if

- the **rules** of the games in the match are the same. `crates/wusel-rules`
  makes a number for each game when it is built, out of the sources a match runs
  through: comments, layout and tests do not count, everything else does. Menus,
  pictures, sound and texts have no part in it. A new file counts by itself;
  what does not count is in one list with its reason (`ASIDE` in `src/read.rs`),
  and a file of that list counts all the same as soon as one that counts uses
  more of it than the list says. So a mistake makes the number new too often and
  never too seldom.
- each understands the **messages** of the other (`crates/wusel-net/src/msg.rs`).

You need not do anything when you change a rule: the number changes, and players
are told which release they need. But know that you do it. `rules.sh check` in
`.github/scripts` says for which games the rules are new since the last release
and which files did it, and every branch and release shows it as a warning. Keep
what is not a rule out of the crates with the rules.

Messages may grow without a new protocol:

- a new kind of message or wish goes to the **end** of its `enum`; whoever does
  not know it skips it. So nobody may have to answer it, and it may not change
  the match (that is a `Command` and a rule);
- a new field goes to the end of its message and must mean "as before" when it is
  zero, empty or `None`: that is what whoever has it reads when it did not come;
- everything in a `Setup` goes by name: `#[serde(default)]` above the new field.

`cargo test -p wusel-net forms` compares the messages with those of the releases
(`tests/messages.txt`) and says what is allowed; `WUSEL_WRITE_LAYOUT=1` adds the
new ones. Anything else needs a new `PROTOCOL`, and `OLDEST` says which releases
are still understood. Keep that as old as you can.

What the newest release has written stays readable: `rules.sh kept` fails, in
every branch and before every release, if a file in a `layouts/` folder is not
what it is in that release, or if a line of `tests/messages.txt` is gone. So as
soon as a release is out, a change to a stored state needs the next format
number, also in branches that began before it.

A service that brings strangers together compares one word for what a match is
played by, a *stamp* (`wusel_net::release::stamp`: rules and `OLDEST`), and knows
all those of a release (`stamps`, or `rules.sh stamps` when it is published).
`Link::plays` tells it which games are in the match a host arranges.

## Replays that several people watch

A replay can be watched, and played on, by a room full of people. The room is that of a match being
arranged, with `Setup::show` (`wusel_match::setup::Show`): the same code, list, people and chat, over
every `Link`.

- `wusel_net::show` is all of it without a window: everybody gets the replay from the host as a
  `Film` (first state, orders, checksums) and calculates the match for themselves; the large states in
  between are fetched one by one when a jump needs them. Shared are only the place, the speed and the
  pause: the host has the `Clock`, the others ask it (`Ask`). It keeps to the faster half of the
  machines, and after a jump it waits a moment for the others, never long. `tests/show.rs` has two
  and three machines, late ones, slow ones and a host who leaves.
- `replay::Viewer` is somebody who watches, alone or in a `rooms::Room`; `along.rs` is what they
  see of the others. A `replay::Store` gives a whole recording (`Recording`: film and shelf).
- `home/playback.rs` is the bar, one for all games. A `Table` is told whom each person watches
  (`watch`), where to look (`look_at`) and which buttons of a controller belong to the bar (`before`).
- A replay shows what a match hides: `secret.rs` refuses one of a match that is being played at this
  machine, and whoever has watched the one of a match they left cannot go back into it.

## Any number of players

No game has a limit of players of ours: what a computer and a line can take is
the limit, and the menus say so before (`Setup::cost`). Only a map that is
repeated so often that somebody's device has no memory for it is refused
(`wusel_map::memory`). So:

- no array and no bit mask per player: `Vec`s, and `wusel_players::Players` for
  a set of them. `wusel_players::MOST` (250) is only what the byte with a
  player's number can hold, and the readers of original maps have the limits of
  their format.
- where a rule of an original goes by the number of players and ends at 8 or 20,
  the last value holds for more.
- colours and numbers come from a rule for any number (`wusel_players::color`,
  `Numbers`), lists turn pages or scroll.
- nothing in a tick goes over all things once for each player. `examples/crowd.rs`
  in `wusel-match` tells how fast a match with so many is, and the tests `crowd`
  (there and in `wusel-net`) play with a hundred.

## Savegames load in every later version

A savegame made by any released version must load in every newer one.
The game state is stored without field names, so every layout it ever had
is kept as a schema (`crates/wusel-game/layouts/`), and older saves are
converted when they are loaded. When you change a type that is saved:

1. `cargo test -p wusel-game --test save_format` fails and names it;
2. raise `wusel_game::SAVE_FORMAT`, write the new schema with
   `WUSEL_WRITE_LAYOUT=1 cargo test -p wusel-game --test save_format` and
   add it at the top of `save_layout::HISTORY` — never remove an old one;
3. new fields start at zero (0, false, empty, none, the first variant),
   removed ones are dropped; renames go into its `renames`, and
   everything else — a better start value, a field whose meaning changed
   while its type stayed — into `save_layout::upgrade`.

The other games do the same with `save_layout.rs` in `wusel-s2` (also
Settlers I), `wusel-s3`, `wusel-wl` and `wusel-match` (colours, computer
players, changed numbers, what connects two games on one map); the test is
in that file: `WUSEL_WRITE_LAYOUT=1 cargo test -p wusel-s2 --lib stored_layout`.
New goods, jobs and buildings go to the end of their lists: tables with a
place for each of them are longer then, and the new places start at zero.
Notes of computer players are only kept within one version; they look at the
map and go on.

With an installation, `WUSEL_SAVE_FIXTURE=1 cargo test -p wusel-game --test
save_format` keeps the state of the current version in a local folder
(`WUSEL_SAVE_FIXTURES`), and `old_releases_load` loads every state kept
there and plays it on. For the other games it is `WUSEL_SAVE_FIXTURE=1
WUSEL_MATCH_FIXTURES=<folder> cargo test -p wusel-match --test all maps::
savegames`. These files contain map data: keep them local, never
commit them. The same rule holds for the head of network savegames
(`wusel_net::msg::Roster`).

## Adding a computer player

A computer player is a player: it looks at the match and gives the orders a
person could give. It runs on the host's machine only and its orders travel
like everybody's, so it may use floating point, threads, scripts or other
programs without any risk for the lockstep, and nobody else needs to have it.
Replays need nothing of it.

1. Write a crate that depends on `wusel-match` and implement two traits from
   `wusel_match::ai`: `Ai` (its `About`: id, name, author, **the tribes it can
   play**, its levels) and `Brain` (`think(&Match) -> Vec<Order>`, called after
   every tick).
   What has happened is in `Match::s2_news(after)` and `s3_news(after)`: ask with
   the last tick you have seen.
2. Register it with `ai::register` where the program starts.
3. Be honest about **cheats** (`About::cheats`): everything it may that people may
   not, looking at unseen parts of the map included. The lobby always shows them.
   Better: respect `Seat::sees_all` and offer `Cheat::Sight` as a choice.

The lobby then offers it for every place whose tribe it can play, at every
level, and gives it only such tribes. It must be able to sit down in a match
that has been running for hours: it also plays for people who leave, and after
the host has changed. `Brain::memory` is kept in savegames. An id is for ever.

`crates/wusel-match/tests/ai.rs` has a complete small one. To try yours without
the lobby: `WUSEL_AI_SEATS="2:<id>:<level>"`. Ports of existing ones are welcome
if the licence allows it: name the project and the authors.

Cheats that give something (`Cheat::GIFTS`: goods, soldiers, settlers) need no
code in a computer player: `Computer::gifts` says how much and how often,
`Match::step` gives it on every machine alike, and each game has one function
for it (`gift.rs`). They can be chosen for every computer player. A new kind goes
at the end of the enum.

The computer player that belongs to the rules of Settlers IV can be steered:
`Command::SteerAi` sets its variables and levers for one player, `AiAttack` sends
its squads. Only the computer players of the host may give these orders
(`ai::issuer`), and the match itself limits them to what the seat shows. Without
such an order nothing is different from before.

## Computer players that people make

`crates/wusel-mind` plays recipes: a character, a plan and "when … then …" rules,
made in the game (`crates/wusel-mind-ui`) and shared as text. A recipe is data
from strangers: reading one ends inside its limits or with an error, never with a
panic. All names in it are for ever; one that has to change goes into
`words::OLD_NAMES`.

- **A new question, action or trait** is a line in `words.rs` with its texts in all
  languages, and an answer in the module of each game that has it (`s4.rs`, `s2.rs`). The
  editor, the reader and the tests follow from the tables.
- **Eyes say only what the player could know.** Without `Cheat::Sight` that is what
  its people have seen; what nobody can say is `None`, and the rule sleeps.
- **Hands give orders that a person could give.**
- **Somebody else does the work.** A mind steers a computer player that knows its game: the
  one of the rules in Settlers IV, `aijh` in Settlers II.
- **Another game** implements `mind::Eyes` and `mind::Hands`; `tests/meadow.rs` has
  the smallest ones.
- `cargo run --release -p wusel-mind --example watch -- rusher 30 own` shows minute by
  minute what a mind does, `--example tournament -- s4` lets all styles play each other.
  Change a style only with its numbers from there.

## Texts to share

Presets, the settings of generated maps and player-made computer players can be copied as a line of text
(`wusel-share`: `WuselPreset3-…`, `WuselMap2-…`, `WuselAi2-…`). People keep such codes for years,
so an old one must work in every later version: names instead of positions,
all values written out, unknown names kept and reported, and a setting that a code
does not mention behaves as before that setting existed. The rules are in the
documentation of the crate; the tests keep codes of old versions in lists that
only grow (`crates/wusel-options/tests/codes.txt`).

A text may hold several codes (a group of presets, with its name in a first line `# …` and
the name of each above its code); whatever else stands around them is ignored. Older
versions take the first one.

People may have thousands of presets. Each is one file in `presets/` of the player's folder
(`wusel_options::Store` says what else is there), and nothing on a page may take longer because
there are many: `cargo test -p wusel-menu --test all walks::thousands` measures it, and
`wusel_menu::sample::many` is a world like that for tests and pictures.

## Maps, campaigns and graphics of other people

The page "Games and add-ons" (`crates/wusel-menu/src/pages/sources.rs`, filled by
`crates/wusel-engine/src/home/sources.rs`) says what exists, whose it is and where
it is found, opens that page in the browser, and takes what the player loaded there.

**Adding a source** needs no code: one entry in
`crates/wusel-library/library/known-sources.toml`, whose first lines explain every
field, then `cargo test -p wusel-library`. The rules, which that test checks as far
as it can:

- Name whose it is, or say that nobody knows. What the page says about a licence goes
  into `licence`, else `not-stated`; "found on a site with the words public domain" is no
  licence of the author.
- Without a free licence or a yes of its author there is only the address of the
  page, never of a file. `one_press` is for free licences alone.
- No pages with the original games, their maps or cracks; no pages behind a login;
  nobody who does not want it. Whoever asks to be removed is removed, without a reason.
- `names`, `holds`, `parts` help to recognise the archive. They are a hint which source it is;
  what is in it our readers find out, never the name of a file.
- All six languages, in plain words, and only what we have seen ourselves.

Everything handed over is a stranger's data: `unpack.rs` checks names, sizes, numbers
and links before a byte is written, and nothing is ever started. The folders of the
player and of the games are only read. A new kind of things (say, computer
players) is a new `Sort` in `known.rs`, a new `What` in `recognise.rs` and a group on the page.

## Clean room

The engine is written from the game's own data files, from observed
behaviour and from documented facts about the file formats. No code of
the original program goes into this repository — not copied, not
translated from a disassembly, not paraphrased. No game files
either (graphics, sounds, maps, texts, executables): not in the repository,
not in releases, issues or test fixtures.

## Bundling the engine

The engine is meant to be easy to ship inside a launcher, a community
patch or a distribution package:

- a launcher that brings its own online play, accounts or saves plugs in
  through the `Platform` trait (`crates/wusel-engine/src/platform.rs`);
  multiplayer services implement `online::Online` and
  `wusel_net::transport::Link`;
- there are two menus, the pages for all games and the original one of
  Settlers IV. A platform talks to whichever is open through
  `Running::front()` (`front.rs`): rooms, questions, savegames that are
  elsewhere. Accounts are `Platform::accounts` and `use_account`;
- where the player's things are kept is decided in one place,
  `wusel_formats::home`: `WUSEL_HOME` (or `--home <folder>`), else a folder
  `portable` beside the program, else the system's usual place. A platform that
  has its own rule calls `home::set_rule` in `Platform::init`. Folders in the
  settings go through `home::written` and `home::read`, so that they move with a
  portable program. Two running programs may share the folder: write files with
  `wusel_files::replace`, and what has a fixed name with a name of
  `home::instance`. Nothing is ever written into the folder of a game;
- copies of the games that somebody has asked for (the page `own-copies`) lie in
  `home::copies`, each with a note that says where it is from
  (`wusel_files::carry`). Only what we read of a game is copied: whoever makes the
  engine read another file or folder of a game adds it to `read_of` in
  `wusel_match::copies`, or players with a copy do not have it;
- the program is its own setup (`setup.rs`, crate `wusel-setup`, the page
  `setup` of the menu): the same file with `-setup` in its name. With `--silent`
  it installs without a window, see the top of `setup.rs`. A new file in the
  packages of a release goes into the list in `wusel_setup`, or it stays behind
  when somebody removes the program. `.github/scripts/test-setup.ps1` tries all
  of it on Windows before each release;
- a package that updates the engine itself builds it with
  `WUSEL_UPDATES=off` (or its platform answers `manages_updates`);
- where one opens or joins a match, the program on its own tells of the Warpzone
  build with one small button (`pages/offer.rs` of the menu, option
  `offer_warpzone`). It is not there where `manages_updates`; online play of your
  own answers `Platform::offers_warpzone` with `false`;
- a match or a replay may need another release (above, "Who can play with
  whom"). The engine fetches it from the project's releases, puts it beside
  itself with a folder of its own (`releases.rs`) and starts it. Where a launcher
  installs the game it only says in words which release is needed, unless the
  platform can do it: `Platform::release_way` and `start_release`, or knows
  better words (`release_advice`). The other
  release is started with `--invite <address or code>` or `--replay <file>`, and
  `WUSEL_HOME` is the folder it may write to;
- a service that lists rooms fills `RoomEntry::release`
  (`wusel_net::release::Release::own()` of the host; as texts: `version`,
  `protocol`, `oldest` and `rules.to_string()`). With `None` only the same
  version can join. `Online::join_lobby` may return a `release::Other` as its
  error: the menu then shows the way. `Rules::word` is one word for the rules of a
  match, for ladders and tournaments; `HostLobby::wants` holds a room to it;
- crash reports go to the address in `WUSEL_CRASH_URL` at build time
  (empty: none).

`warpzone/` is the one such platform in this repository: the Warpzone layer
(crate `wusel-warpzone`, binary `wusel-engine-wz`; `warpzone/android/` its
APK `gg.warpzone.wusel_engine`). It fills `Platform` with Warpzone rooms
(`wz.rs`, a `Link`), accounts, friends, achievements, cloud saves, warp mode
and the warp menu, the launcher's arguments and players, replays and
spectators, and crash reports to Warpzone's feedback API. The Warpzone SDK
crates come from github.com/warpzone-gg/warpzone at the tag pinned in
`warpzone/Cargo.toml`; libwarpzone and `wz` of the same release are fetched
by the release workflow. Its game id is `wusel-engine`, the descriptor
`packaging/warpzone/wusel-engine.toml`; Warpzone's *rules numbers* are the
stamps ("Who can play with whom"), all in `warpzone/src/release.rs`; its texts are in `warpzone/i18n/`.
Keep engine features out of it: the layer only connects the engine to
Warpzone, through the same seams any other launcher would use.

## The macOS build

GitHub gives this project no macOS machines, so `.github/scripts/build-macos.sh
<version>` makes the package on Linux, in the release and on every branch (`ci.yml`;
the package of a branch is kept there for a week). Apple's SDK must not be used on other
machines: never download it, copy from it or add parts of it. Instead:

- **Linking**: Rust's own `ld64.lld`. What it has to know of the system's libraries is
  `packaging/macos/symbols.txt`, a list of the functions we use and the library each
  one is in; `stubs.py` turns it into stub libraries.
- **C code** in dependencies: zig's clang (`packaging/macos/cc`), which has the headers of
  the C library.
- **The package**: `bundle.py` joins the programs for Apple Silicon and Intel, makes the
  icon and packs the zip; `rcodesign` signs it ad-hoc (no certificate: people have to allow
  the program once).
- **The check**: `check.py` reads the finished package as macOS would: oldest system,
  every library and symbol, all hashes of the signature. `check.py symbols.txt new.zip old.zip`
  shows what is different from an older package. (`rcodesign verify` reports errors for every
  ad-hoc signature, also for those made on a Mac.)

**"undefined symbol: _x"** after a dependency changed: add it to `symbols.txt` under
the library that has it, and be sure which one that is. Mistakes between libSystem and the
others are found (zig has a list of libSystem), but a symbol under the wrong framework links
and passes the check, and then the program does not start on a Mac. If Apple's documentation
says that it is newer than macOS 11, write `since <version>` behind it. A new framework is a
new paragraph there.

**Nothing waits for macOS.** A release goes out without it if it is late or does not build;
the job `macos-later` adds the package and its line in `SHA256SUMS`, and the updater takes the
newest release that has one until then. warpzone.gg takes no files for a version that is
published: a late one is missing there. `macos-check.yml` starts the newest release on a Mac
if GitHub has one after all.

## Tests

Every test has to say what would go wrong without it. Before adding one, look whether another
finds the same mistake: a page that is already built can answer one more question for nothing,
while building it again costs as much as all its other questions together.

- **What takes time.** Read a file, paint a picture or make a map once for all tests that need it
  (`static … : LazyLock`), and never decode or pack pictures where only words and places are
  looked at (`Picture::kept` knows only a size). Waiting for a page to come to rest goes in steps
  of 0.1 s; small steps are for tests about movement.
- **The deep set.** What tries the same again with more maps, seeds, sizes or languages runs only
  with `WUSEL_DEEP=1`; without it a test takes a part that finds the usual mistakes in seconds.
  It runs every night on GitHub (`ci.yml`, for what needs no game) and before a large release with
  the games. Never put these into it: savegames of released versions load, the same match on all
  machines, the network, stored layouts and numbers, nothing of the originals in our drawings.
- **On GitHub** a commit is built once (`programs.yml`), optimized but with checks for overflows
  and `debug_assert`, and all tests run from that on one machine (a second one saves less than it
  waits for its turn). `ci.yml` takes the answer over if the same commit has been through it on a
  working branch (`wip/…`). A test that is slow without optimization asks
  `cfg!(debug_assertions) && option_env!("WUSEL_OPTIMISED").is_none()`.
- **One program per crate.** The files in `tests/` are modules of `tests/all.rs`: a new file needs a
  line there (`test-files.sh` says so if it is forgotten), and helpers are used as `crate::common`.
  To build and link a program for each file took longer than to run them. One file of tests:
  `cargo test -p wusel-game --test all numbers::`. Only `save_format` stands alone.
- **No tests in programs.** `src/main.rs` and `src/bin/*.rs` are marked `test = false`: put what is
  worth a test into the library. `.github/scripts/test-files.sh` finds tests that would never run.

## Commits and releases

Every push to `main` is released for every platform, on GitHub and on
warpzone.gg (secret `WARPZONE_PUBLISH_TOKEN`). A commit that changes
something players notice carries a line for the release notes as a
trailer, in plain words for players:

    Changelog: Ships now unload at the nearest landing place.

Releases without such lines say "Small fixes and improvements".
The last line of the notes on GitHub is a comment for programs, with the protocol
and the numbers of the rules.
A later commit takes back a line that is not released yet with
`Changelog-drop:` and the text it begins with.

The game shows these lines ("What's new") in the player's language if there is a
translation in `.github/release-notes/words/<language>.json`: the English line,
without its dash, and beside it the same in that language, with the words the menus use.
`release-notes.sh --missing [language]` lists what the next release has in English
only; every branch and release says it as a hint. A line whose text changes needs its
translation anew, because it is found by that text.
