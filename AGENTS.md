# Working on Wusel Engine

Notes for everyone who changes the code, people and coding agents alike.

## The project

One engine, written in Rust, for The Settlers I to IV and Widelands. It plays them from the
files of the player's own installation and contains none of them (see "Clean room").

Every crate describes itself at the top of its `src/lib.rs`: read that before you change it.

| Crates in `crates/` | What |
|---|---|
| **Files of the games** | |
| `wusel-formats`, `-s1`, `-s2`, `-s3`, `-wl` | Readers for Settlers IV, I (with its generator of worlds), II, III and Widelands |
| `wusel-formats-hd` | Reader for the HD graphics that some players have in their Settlers IV folder or hand over on the page "Games and add-ons". `hd-inspect` lists and checks them |
| `wusel-formats-s2ng` | Reader for the 10th Anniversary of Settlers II: models, movements, pictures and lists, for the 3D view |
| `wusel-lzhl` | The compression in maps and savegames of Settlers IV |
| `wusel-catalog` | One list of the campaigns and maps of all installed games. Settlers I has no map files: names like `8667715887436237-3.s1world` (number and size) stand for its worlds |
| `wusel-library` | What others have made: where people get it (`library/known-sources.toml`), what they hand over is recognised by its contents, unpacked safely and kept; what has a free licence can be loaded with one press, from a signed list |
| `wusel-inno` | Reads the setup programs made with Inno Setup, as those from GOG: what is in them, without running them |
| `wusel-portraits` | Single pictures of tribes and buildings for menus and help pages |
| **Rules** (deterministic, no drawing) | |
| `wusel-game` | Settlers IV |
| `wusel-s2` | Settlers II, ported from Return to the Roots. Settlers I is played by the same rules with its own differences on top (`first.rs`, `first_land.rs`) |
| `wusel-s3` | Settlers III, ported from JSettlers. The tribes of Settlers IV are further peoples here (`kinds.rs`, `data/buildings-*.txt`) |
| `wusel-wl` | Widelands, ported from the original. It knows no tribe by name: everything comes from the data files |
| `wusel-script`, `wusel-lua` | The Lua of Settlers IV's map scripts; Lua 5.3 for Widelands, whose whole state can be saved |
| `wusel-match` | A match: the state of every game that takes part, stepped together. Network play, replays and sessions work on this and know no game's rules. `lends.rs`: what the copy in use of a game lacks is read from another copy |
| `wusel-layout` | Loads savegames of older versions |
| `wusel-players` | Any number of players: a set of them, a colour and a number for each |
| `wusel-haul` | The balanced order of transports in Settlers III and IV: which waiting goods the carriers take first, and who takes them |
| `wusel-stats` | The numbers of buildings and units that people can change |
| `wusel-balance` | Balances that others made for a game (UBO and the community patch of Settlers IV), as differences to its own numbers in the names of `wusel-stats`: one file for each version in `data/`, each only what is new against the one before. A match names its version in a single one of its changed numbers |
| `kit-cup` | Tournaments for any game: who plays whom in every format, picks and bans, tables, places, and where everything is in the picture of a bracket. No engine, no clock, no network; under MIT or Apache-2.0, so nothing ported goes in |
| `wusel-chains` | What a tribe makes of what, computed from the rules in force |
| `wusel-rules` | The number of each game's rules ("Who can play with whom") |
| **Computer players** | |
| `wusel-ai` | What they have in common: searches, ratings, jobs, a budget of time |
| `wusel-ai-s2`, `-s3`, `-wl` | Those for Settlers II, III and Widelands; Settlers IV has its own in `wusel-game` |
| `wusel-ai-s4` | "Layers", which builds and looks after the town of the hard computer player of Settlers IV with Romans; the soldiers are led by the one in `wusel-game` |
| `wusel-mind`, `wusel-mind-ui` | Computer players that people make in the game, and the page to edit them |
| **Maps** | |
| `wusel-map`, `wusel-map-ui` | The map editor: document, tools, checks and files; its window (`tests/tour.rs` uses every tool in every game with real clicks). Whether a building may stand somewhere is a question to `houses::Houses`, which `wusel-match/src/houses.rs` answers with a small real match |
| `wusel-mapgen` | Random maps for all games: the same `Recipe` makes the same map everywhere |
| `wusel-mapkeys` | Random maps of the original games, from their keys (`LSGN5SF0` in Settlers IV). What a key gives must never change |
| **Pictures and sound** | |
| `wusel-gpu` | Drawing shared by all games |
| `wusel-view-s2`, `-s3`, `-wl` | Draw a match of Settlers II (and I), III, Widelands |
| `wusel-model` | A 3D model as the renderer takes it, wherever it comes from; reads `.glb` |
| `wusel-land` | The ground of a map of any game as a surface in space: heights, kinds of ground, water, roads. Knows no game |
| `wusel-gpu3d` | Draws such ground, models and people from any camera: sun, shadows, water, grass, smoke, fog. Knows no game either |
| `wusel-models-s2ng` | The models and maps of the 10th Anniversary as a set for `wusel-view-3d`; the tests of a whole match in 3D |
| `wusel-view-3d` | Shows a match in 3D: takes the same scene as the 2D view of its game, and the models from sets (`set.rs`), wherever those have them from. Knows no rules |
| `wusel-ui-s2`, `wusel-ui-s3` | The original interfaces of Settlers II and III |
| `wusel-play-s2`, `-s3`, `-wl` | Rules, view, interface and input of one game put together, for one to twelve people at one screen |
| `wusel-looks` | The graphics of one game for the rules of another |
| `wusel-drawings` | Our own pictures of what a game does not have, and the mouse pointers of all games (`pointers`), made by the programs in `art/`. Those only seen when games are mixed (`packed!`) can lie in a pack that is loaded when needed (`pack.rs`, feature `pack`, `art/on-demand.py`); without it the match shows other pictures, so nothing but pictures may be in it |
| `wusel-sound` | Sound and music of all games; `instruments/general.sf3` plays the notes of I and II (made by `make.py` there: commit it again only if it has to change, it is 5 MB) |
| **Menus and settings** | |
| `wusel-menu` | All pages outside a match, without a window, a file or a network: the client puts what there is into a `World` and carries out the `Out`s it gets back |
| `wusel-ui` | Widgets, layout, focus and themes. A look of the menus is a `Skin` |
| `wusel-skin-glass` | Our menu for each game: one dark look in the colour of the game, with the name and the pointer from the player's own files, read at run time (nothing of them is in here) |
| `wusel-skin-village` | The pages before that menu: the setup and the update when the program starts. The places of all other pages are behind its feature `places`, which the program goes without |
| `wusel-skin-storybook`, `-living`, `-toybox`, `-oak`, `-stone` | Painted looks that nobody can choose any more. The program does not contain them; the tests of `wusel-menu` and `wusel-map-ui` draw every page in them, with the same sizes (`wusel-ui/src/measures.theme`; `wusel-skin-glass/tests/same.rs` compares them) |
| `wusel-options` | The table of all options, presets and their files |
| `wusel-share` | Presets, map recipes and computer players as a line of text |
| `wusel-input` | Keyboard, mice, touch and controllers for up to twelve people |
| `wusel-files` | Writes files so that everybody finds either the old or the new one. Use it for all that is written more than once |
| `wusel-threads` | Several cores for one match: the same work for many things at once, with the same result for any number of threads |
| **Programs** | |
| `wusel-net` | Lockstep multiplayer and its UDP transport |
| `wusel-engine` | The game client. `src/home/` connects the menus, `src/table/` the matches of Settlers I to III and Widelands; Settlers IV is drawn here |
| `wusel-setup` | What the program needs to install and remove itself on Windows and Linux |
| `wusel-patch` | What has changed between two packages of the program, and the new one out of the old one and that: for the updater |
| `wusel-tool` | Inspects and exports the files of Settlers IV; a download of its own (`wusel-tool-<version>-windows.zip`, `-linux.tar.gz`), in none of the players' packages |

Besides: `android/` is the app around the client, `warpzone/` the layer for warpzone.gg
("Bundling the engine"), `packaging/` what the packages need, `art/` the programs that paint our
own pictures, with how to run them.

### Build and try

`cargo build`, and `cargo test --workspace` before every pull request. Tests that need a game's
files skip themselves without them. Where they are: `WUSEL_DATA` (Settlers IV), `WUSEL_DATA_S1`,
`_S2`, `_S3`, `WUSEL_DATA_S2NG` (the 10th Anniversary of Settlers II), `WUSEL_DATA_3D` (the free
models of the 3D view) and `WUSEL_DATA_WL` (the folder `data` of Widelands).

- **The client without a window**: `wusel-engine <map> --shot out.png --size 1280x720` renders a
  picture. `WUSEL_PAGES="open campaigns; shot a.png" wusel-engine` walks through the menu (steps:
  `wusel-engine/src/home/script.rs`). `WUSEL_HOME=<folder>` keeps your own settings out of it.
- **For testing**: `--clean` starts as on the very first day, with an empty folder instead of yours,
  which it leaves alone (Android: `adb shell setprop debug.wusel.clean 1`). `--no-world` leaves out
  the land and everybody on it. `--debug` shows times, memory and checksums over a match. Alone, or where the rules allow cheats, it also shows what is
  under the pointer, the other players without fog and what a computer player plans.
  `--repeat 2x3` plays the map that often side by side (`2x3m`: mirrored), `WUSEL_MEMORY=<MB>`
  tries it with less memory. With `WUSEL_LATE=1` the log says every ten seconds how long pictures of Settlers IV took,
  how long they waited for HD graphics, what had to be drawn without them and what changed before the eye.
- **What is in the files**: `s1-inspect`, `s2-inspect`, `s3-inspect`, `wl-inspect`, `hd-inspect`,
  `wusel-tool`; `wusel-map` converts and checks maps.
- **A game without the client**: `s2-sim` and `s3-sim` run maps without a window, `s2-play` and
  `s3-play` play or film them, `s2-view`, `s3-view`, `wl-view`, `s2-ui`, `s3-ui` and `look-view`
  draw into PNGs.
- **Computer players against each other**: the example `arena` of `wusel-ai-s2`, `-s3` and `-wl`; for Settlers IV
  `cup` of `wusel-mind`. What one value in `ai/skill.rs` does, two against two on a random map with this key:
  `WUSEL_KEYS=JSHPIIH0 WUSEL_TEAMS=1,2 WUSEL_PEACE=60 WUSEL_TRACE=5 cargo run --release -p wusel-mind --example cup --
  own:3~homes=4/0 own:3/same 1 100 60 3 3 2`. The words and variables are at the top of `cup.rs`.

After changes to the rules, orders, savegames, the network or the readers of
files let the monkey loose for a minute: `cargo run --release -p wusel-match
--example monkey` plays random matches (any game, map, options and computer
players, with orders that make no sense) and compares two runs, saving and
loading, and the replay; `--net` does it over a bad network, `--files` with
damaged maps, states and codes. A fault comes with a seed that repeats it.
Set `CARGO_PROFILE_RELEASE_OVERFLOW_CHECKS=true` to notice overflows. The steps `check`
(all menu pages) and `monkey` (clicks in a match) of `WUSEL_PAGES` do the same for the interface.

## Whoever mixes games has all of them

A firm rule: every game that a match touches is installed, with every player. A game is touched
by its rules, by its map, by its tribes, also where another game has adopted them, and by its
pictures and sounds. It does not matter that the match could go on without its files: free
rules, our own drawings or a stand-in never take the place of a game somebody does not have.
Whoever plays Settlers II with the graphics of IV has both.

`crates/wusel-match/src/touched.rs` says which games those are, `Setup::problems` keeps a
match from beginning, and `crates/wusel-engine/src/owned.rs` refuses whatever comes in another
way: a savegame, a recording, somebody else's room, a map in the editor, the command line. A
new way into a match, and a new thing to mix, goes through them and has a test with a game
missing. Widelands is free, but it has to be installed all the same.

## What "Original" and "Wusel" mean

"Original" and "Wusel" are two ways a game behaves: its rules. They say nothing about graphics.

- Graphics are the same in both, always the best we have.
- Mistakes in the graphics are repaired for everybody, without an option.
- Old mistakes in the rules are repaired in "Original", too. For Settlers IV the reference is the History Edition.
- In Settlers IV the two differ only in transport and balance: what else there was to choose is decided for both
  (`DECIDED` in `crates/wusel-options/src/table.rs`), or off and only found by the search (`SOUGHT`).
- The interface is a choice of its own. It begins with Wusel's own, whichever rules are chosen.
- The main menu is no choice: each game has one, ours, and nothing anybody has saved leads to another.

This holds for Settlers I to IV.

**This is the goal, the code is not there yet:** the table of options still has the three columns
Vanilla, Classic and Wusel, some graphics are off in the first two, and some old mistakes come back
with Vanilla. Build new things after the goal. What exists is changed step by step; savegames,
recordings and matches in the network keep the rules they began with.

## Everything beyond the original is an option

The original game is the reference for how a game plays. A repaired mistake and better graphics need
no option: they are there for everybody (see above). Whatever else the engine does differently (a
convenience, a new control, a new mode) must be:

1. **in the settings menu and switchable**: one option, on its own, that
   turns it off completely;
2. **in the right category**, with a name and a short description for players in every
   language the engine has (`crates/wusel-engine/i18n/*.ftl`);
3. **in every built-in preset** with a deliberate value:
   - strict *Vanilla* (`vanilla`; for players a switch among the expert options,
     "Exactly as the original") and *Classic* (`vanilla-plus`): both are to become
     "Original", so a new option has the same value in both: off, or on for obvious
     conveniences (any resolution …) with which the game still feels the same;
   - *Wusel* (`recommended`): on for non-obtrusive improvements, but no significant
     change of the gameplay. A new installation
     begins with *Wusel (Preseason)* (`ubo`), which is *Wusel* with that balance for The Settlers IV;

   The names in brackets are those in files, savegames and the network: they stay for ever.
4. **shared or personal**, declared with `rule(…)` or `local(…)` in the
   table and listed in the test `shared_or_personal` of its crate:
   - `rule`: must be the same for every player of a network game, because
     it changes the game itself or would give one player an edge over the
     others (a rule change, a different simulation, a cheat or test tool,
     a mode the host offers). The host's values travel to every guest when
     the game starts (`Msg::Options`) and count on every machine until it
     ends; the options mark them and lock them during the game;
   - `local`: only changes what one player sees or how they control the
     game (picture, interface, sound, recording replays); every player
     keeps their own.

   When in doubt, `rule`.

What the History Edition of Settlers IV repaired or changed, and what we do about it, stands in
`docs/settlers4-history-edition.md`: mistakes repaired there are not built again, not even for "Original".

### Adding an option

1. A line in `crates/wusel-options/src/table.rs`: key, category, kind, the
   games it does something in, its values in Vanilla, Classic and Wusel.
   **The value 0 is what the original does.** If another game has the same idea already,
   add your game to that option instead of making a second one.
2. Its texts in every language: `opt-<key>`, `opt-<key>-desc` and a name for
   each choice. Say what it does and how the original behaves, for players, in
   one or two short sentences. What is really needed beyond that goes into
   `opt-<key>-more`, which people read behind "Details". A choice whose values
   need words of their own has `<text of the value>-help`, also short.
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
6. The settings have a tab for what concerns all games, one for each game and one for
   what new matches begin with (`GROUPS` in the same table). Each names the few options
   that stand there at once: a new one belongs among them only if somebody looks for it
   in the first ten minutes of playing. What most people want alike is one line
   (`TOGETHER`). Everything else is found by the search and behind "Expert options".
   An option stays, and a test counts that all can be reached. What was decided for every match of a game
   goes into `DECIDED`: nobody is asked for it there, new matches have that value whatever a preset says, and old
   presets, codes and matches keep theirs. What hardly anybody wants goes into `SOUGHT`. Only if what an option chose
   is gone from the program itself, like the former main menus, its key moves into `GONE`
   (`wusel-options/src/text.rs`): files and codes that name it are read, and nobody is told.
7. What belongs to the screen or to the person before it (what is behind the menu, the size of the
   pointer, HD graphics, how many threads) is made with `personal`: the player's own choice
   is kept in the settings beside every preset, and choosing it makes no preset their own.

The key and the words of its choices are for ever: people keep and share
presets. A key that has to change moves into `Opt::old`, a former word into
`OLD_WORDS`, new choices come last. If the meaning changes, it is a new option.
A number of a building or unit (costs, health, times) is not an option:
those are `wusel-stats`, and a preset holds the changed ones too. A balance that
others made is a built-in preset of its own (`wusel_options::balances`): the
newest version is what `ubo` means, every version has a name that stays with it
(`ubo-4-0-6-2026-08-22`).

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

### Text

Whoever holds a controller gets our own letters on the screen, on a computer fingers do as well. On
Android everybody else gets the keyboard of the system, with its languages, corrections and swiping.
Such a keyboard changes a text instead of pressing keys: `wusel_input::entry` makes letters of that (its
rules have tests), `crates/wusel-engine/src/entering.rs` asks for it once per picture, and the system's
side is `Keyboard.java`, the same file in both apps. A page of the menu needs nothing for it: `wusel-ui`
lifts it so far that the field, its label and the button that goes on stay above the keyboard. A field
that is no word (a code, an address) is named with `Page::code`, then nothing is corrected. A field inside
a match says with `Table::entry` where it is, and the whole picture goes up.

### Help

The "?" of each game's panel and F1 ask for one page (`help` in `wusel-menu`,
`pages/help.rs`). What is on the screen is told by each interface itself: a new
button needs a name (its tip) and is on the page then (`told.rs` of
`wusel-ui-s2`, `-s3`, `wusel-play-wl` and of the client's `ui`, which fill in
`wusel_input::lookup::Asked`). Goal, rules, numbers and tables of the match come
from `home/lookup.rs`: computed from the rules in force, never typed in.

In the menu F1 (`menu.help`) opens the same page: it lists what the open page has that says what it is
for (`Item::help`, `Entry::help`), so a new button or option is there by itself. Every side of the page
has the button for a report, with the picture that was kept before the page opened (`Act::Help`).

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
no clocks, no threads of its own. All player input goes through `Command`s. The game
state is serializable: savegames, resyncs and replays use it. When the saved
layout changes, the save-format test says so.

Several cores work on a match through `wusel_threads::pool` alone, and only on parts that
read the match and write nothing but what belongs to their own item: `pool::each` gives each
item to some thread, and what comes out is put together in the order of the items. So one
thread and thirty-two do the same to the last bit; `crates/wusel-match/tests/threads.rs`
compares whole matches of all games. Everything random in such a part needs a generator of
its own that follows from the state of the match (`crates/wusel-game/src/ai/desk.rs`: how the
computer players of Settlers IV think at the same time).

How long a tick is says `wusel_game::beat::Beat`, as how many make a second: 14 in Settlers IV, 20 in the others, and at
normal speed a second of a match is a real one. Ask `Match::beat()` (or `game::BEAT` in the rules of Settlers IV) to turn
ticks into time or time into ticks, always from the number of ticks, never by adding up rounded milliseconds. `Beat::length`
is a decimal number for pictures and the pace of the window, never for rules.

The picture does not wait for the match: where ticks take long, `wusel_match::live::Live` computes
the next one from a copy of the match on another thread, while this one is still drawn. Replays
and autosaves are packed from such copies, too. A copy costs next to nothing as long as the long
lists of a match (one entry for each cell of the land, for each settler or thing) are
`wusel_threads::pieces::Pieces`: copies share every piece of the list nobody has written to since.
They are saved just like a `Vec`. So take them for new lists of that kind, and write only what
changes (`Pieces::set`). `cargo run --release -p wusel-match --example crowd table s3 100 2000 200
1024` says what a tick, the computer players and a copy cost in a big match.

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
  never too seldom;
- each understands the **messages** of the other (`crates/wusel-net/src/msg.rs`).

When you change a rule, the number changes by itself, and players are told which release they
need. But know that you do it: `.github/scripts/rules.sh check` says for which games the rules are
new since the last release and which files did it, and every branch and release shows it as a
warning. Keep what is not a rule out of the crates with the rules.

Messages may grow, and releases with an older protocol go on playing with the new one:

- a new kind of message or wish goes to the **end** of its `enum`; whoever does
  not know it skips it. So nobody may have to answer it, and it may not change
  the match (that is a `Command` and a rule);
- a new field goes to the end of its message and must mean "as before" when it is
  zero, empty or `None`: that is what whoever has it reads when it did not come;
- everything in a `Setup` goes by name: `#[serde(default)]` above the new field.

`cargo test -p wusel-net forms` compares the messages with those of the releases
(`tests/messages.txt`) and says what is allowed; `WUSEL_WRITE_LAYOUT=1` adds the
new ones. `PROTOCOL` goes up once in every release that sends something new, so that
one can ask whether the other side knows it; that parts nobody. Only `OLDEST` does: it says
which releases are still understood, and has to follow when something changes in any other
way than these. Keep it as old as you can.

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
- `home/playback.rs` is the bar, one for all games: a page of the kind `land` that
  `wusel-menu/src/watch.rs` arranges. `home/matching.rs` makes its look from the panels of the game
  below it, `moments.rs` finds the marks on the line of time in the match's chronicle. A `Table` is
  told whom each person watches (`watch`), where to look (`look_at`) and which buttons of a controller
  belong to the bar (`before`).
- Seen as another player, everything is that player's, also the panels: `Table` keeps a set for each
  person, `Scene::dress` (`ui/another.rs`) changes those of Settlers IV. The debug view
  (`debug_view.rs`) looks around the same way. With the whole map the panels of the last one stay.
  If that player plays another game of a mixed match, `screens.rs` hands the match over to the screen
  of that game; the other one waits. (Several people at one screen stay with the first game's.)
- Playing on (`wusel_net::again`, `setup/take.rs`, the engine's `again.rs`): with `Show::from` in the
  set-up everybody chooses one of the settlements of that moment (`Setup::keeper` says who has it),
  `Setup::go_on` makes the match, and `HostLobby::start` starts it as any other. The match keeps the
  room (`again::Room`), so the host can go back to the replay with all who are there then. Whoever
  watches alone does the same with a set-up of their own, and gets a room only if somebody is still to
  come. The new recording names the old one (`Header::parent`). Such a match is played by the rules of
  the replay, and `Session::is_again` says that it counts for nothing, also after saving and loading.
- A replay shows what a match hides: `secret.rs` refuses one of a match that is being played at this
  machine, and whoever has watched the one of a match they left cannot go back into it.

## Secret matches

With the option `secret_match` nobody sees more of a match than their own team until it is over: not in its
savegame, not in its recording, not as its host and not as a spectator. `wusel_net::keys` says how files are closed,
`wusel_net::secret` what the machines tell each other, `docs/match-file.md` what the files look like. So:

- Whatever writes, sends or shows something of a running match asks `Session::is_closed` first. If it is closed, only
  the map, the time played and who takes part may be told: that holds for lists, pictures, reports, the log and
  what a platform gets (`Platform::saved` and the like), and for everything that is added later.
- One's own key is never in such a file, only in `keys/` (`keyring.rs`). Keys are never in the log or in a report.
- There is no second key: nothing may be promised to somebody whose teammates do not come back.
- Ciphers and hashes come from the crates that are there. Nothing of that kind is made by ourselves.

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

A savegame made by any released version must load in every newer one. Every
layout the state of a game ever had is kept as a schema
(`crates/wusel-game/layouts/`), and older saves are converted when they are
loaded. When you change a type that is saved:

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

## Every match writes itself down

While a match is played, `replay::Recorder` writes it to one file, `.wuselmatch`, which is its savegame and its recording: the
whole match every two minutes and when it is left (`matches::Whole`), and in between the orders. `docs/match-file.md` describes
the file and says what is written when; `replay/file.rs` is its form, `replay/matches.rs` the rest. `savegame::load` and `replay::open`
take it like any savegame and any recording.

- A match goes on from its last whole state, never from orders: so it survives an update with other rules, and a crash costs two minutes
  at most. What is missing or different then is said once (`Loaded::notice`, `Loaded::begins`). Recordings of older releases go on the same way
  (`replay/onward.rs`).
- New things in the file are new kinds of parts, new sections of a state or new fields with a default in its JSON.
  Nothing that is there changes its meaning.
- Whoever loads a match calls `Loaded::begins`, or it goes on in another file.
- Lists show a match once, among the savegames (`home/gather.rs`): in the menu a `Save` that is `whole`, and the `Replay` with the same id is
  what can be watched of it. Players read "savegame" and "replay", never what the file is.
- Old matches go by themselves (`replay/space.rs`), but never before the player has said from when on, and never a favourite.

## Adding a computer player

A computer player is a player: it looks at the match and gives the orders a
person could give. It runs on the host's machine only and its orders travel
like everybody's, so it may use floating point, threads, scripts or other
programs without any risk for the lockstep, and nobody else needs to have it.
Replays need nothing of it. All computer players of a match think at the same
time on several threads (`wusel_match::crew`), so keep notes in your `Brain` and
not in something that all of them share.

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

## Many matches that nobody sees

The player's own program plays a match of computer players without a window, as fast as the machine
can. It needs no screen, no graphics card and no sound:

    wusel-engine <map> --play 60 --computers "1:3,2:lazy:1" --seed 7 --record match.wuselreplay --statistics match.json

- `--play <minutes>` comes first of these: the most minutes of the match's own time. It ends sooner
  when only one side is left.
- `--computers`: one number is the level of all; else a list of places with a level or with an id and
  a level. Everywhere else sits the usual computer player at its middle level.
- `--seed`: the same number gives the same match on every machine (1 if it is missing).
- `--record`: a recording like any other, to watch with `--replay match.wuselreplay`.
- `--statistics`: a JSON file (`-` prints it) with everybody's numbers at the end and minute by
  minute, who has lost or won, and the hash of the last state.

The options are those of the player's active preset; `--home <empty folder>` gives the usual ones.
For many matches start it many times, with another seed each, about one for every two cores: the
computer players of a match think on several threads already. Code: `headless.rs`. (`--headless
<seconds>` is something else: a match at its normal speed without a window, for tests of the network.)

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

## Scripts of maps and modes

A map can bring a script (`<map>.lua` beside it), written in one language for all games:
`crates/wusel-match/src/script`. It stands above the games, so a match of several games has one script, too. It runs on
every machine at the end of a tick and is saved with the match, with all lines that wait. `tests/scripts/*.lua` in that
crate are good examples to begin with. For now maps of Settlers III and IV can have one.

- **Everything a script can call is a row in `api.rs`**: name, what goes in and comes out, a sentence and an example. The
  functions, the check before the match and the help come from it. Names and rows are for ever: saved matches find
  their functions by name, and people have written scripts with them.
- **Words for things** (`board`, `woodcutter`, `soldiers`) are in `words.rs`, the same in every game. A wrong word is an error
  before the match; a right word that a game lacks does nothing, and says so in the script's log.
- **An event is told where it happens** (`Happened` in `wusel-game`, `Notice` in `wusel-s3`) and gets its name in
  `events.rs`. What a script does itself comes back to it in the next tick.
- **Nothing in there may look at this machine**: no clock, language, view or order of a hash map. Texts go to the screens in
  all languages (`Note`), and the client reads them (`crates/wusel-engine/src/told.rs`).
- **Work is counted in steps, not in time** (`lines.rs`). Whatever goes through many things costs steps
  (`Lua::charge`); `cargo run --release -p wusel-match --example script_speed` shows whether that is enough.
- Changes there have a rules number of their own (`script`), which counts only for matches with a script.
- **A mode** is a script that works on many maps and is chosen in the lobby. Ours are in `crates/wusel-match/modes`, those of
  players in `modes/` of their folder. What it says about itself (`mode{…}`, `head.rs`) is read without a match; only that and
  what the host has chosen travel in the lobby (`Setup::modes`), the script itself stays with the host until the match begins.
  A mode of ours has its texts in all languages, and `our_own_modes_can_be_played` plays it.
- **What a script asks** (`player:ask`) is answered with an order (`Order::Answer`), so it is in replays. The questions that are open
  are in the state (`questions()`); a view shows the first one of its player: `told::asked`.

## Texts to share

Presets, the settings of generated maps and computer players that people have
made can be copied as a line of text (`wusel-share`: `WuselPreset4-…`,
`WuselMap2-…`, `WuselAi2-…`). People keep such codes for years, so an old one
must work in every later version: names instead of positions, all values written
out, unknown names kept and reported, and a setting that a code does not mention
behaves as before that setting existed. The rules are in the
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
  page, never of a file. The yes may also come from the person who published the maps on
  their authors' behalf; it is noted with the entry (`allowed_by`, with the date, without
  a name). `one_press` is for free licences alone. With such a yes to one file, `browser` has a
  button that opens its address in the player's browser: the site is asked for the address
  when somebody presses it, only the one named host is accepted, and the program loads
  nothing itself. That holds for a
  collection with a list of its own, too (`index`, `src/collections.rs`): it is there to
  look for a map and to see by its hash which are here.
- No pages with the original games, their maps or cracks; no pages behind a login;
  nobody who does not want it. Whoever asks to be removed is removed, without a reason.
- `names`, `holds`, `parts` help to recognise the archive. They are a hint which source it is;
  what is in it our readers find out, never the name of a file.
- All seven languages, in plain words, and only what we have seen ourselves.

Everything handed over is a stranger's data: `unpack.rs` checks names, sizes, numbers
and links before a byte is written, and nothing is ever started. The folders of the
player and of the games are only read. A new kind of things (say, computer
players) is a new `Sort` in `known.rs`, a new `What` in `recognise.rs` and a group on the page.

## Clean room

The engine is written from the games' own data files, from observed behaviour and from
documented facts about the file formats. No code of the original programs goes into this
repository: not copied, not translated from a disassembly, not paraphrased. No game files
either (graphics, sounds, maps, texts, programs): not in the repository, not in releases,
issues or test files.

Code of open projects may be ported if its licence fits GPL-3.0-or-later and it does not come
from an original program itself. Keep the copyright line, name the project and the commit at the
top of the file, and add it to `NOTICE.md`.

## Bundling the engine

The engine is easy to ship inside a launcher, a community patch or a package of a
distribution:

- a launcher that brings its own online play, accounts or saves plugs in
  through the `Platform` trait (`crates/wusel-engine/src/platform.rs`);
  multiplayer services implement `online::Online` and
  `wusel_net::transport::Link`;
- a platform talks to the menu through `Running::front()` (`front.rs`):
  rooms, questions, savegames that are elsewhere. Accounts are
  `Platform::accounts` and `use_account`; whether they have the savegames as well is a
  switch of the menu's account page (`Accounts::keeps`, `keep_saves`, `forget_saves`):
  nobody is asked about it anywhere else. The keys of secret matches belong to the savegames:
  `Platform::keys_changed` says when there is a new one, `keyring::own()` has all of them and takes what
  another machine of the same person knew;
- a platform with a `save_dir` of its own names the others' folders in
  `Platform::neighbours`, and tells them its own with `neighbours::tell` at its
  start and whenever somebody else signs in: every build then lists the
  savegames of both. They are only read there (and deleted after a question that
  says whose they are); a match that goes on is saved in one's own `save_dir`;
- where the player's things are kept is decided in one place,
  `wusel_formats::home`: `WUSEL_HOME` (or `--home <folder>`), else a folder
  `portable` beside the program, else the system's usual place. A platform that
  has its own rule calls `home::set_rule` in `Platform::init`. Folders in the
  settings go through `home::written` and `home::read`, so that they move with a
  portable program. Two running programs may share the folder: write files with
  `wusel_files::replace`, and what has a fixed name with a name of
  `home::instance`. Nothing is ever written into the folder of a game. What is made again by itself has one
  folder, `home::cache`: deleting it loses nothing, so what people have made
  never lies in it, not even for a while;
- our own copies of the games lie in `home::copies`, each with a note that says
  where it is from (`wusel_files::carry`). A game has to be installed only while
  its copy is made, after the player has said that they have bought it
  (`home/own.rs`, `confirm`); nobody looks for it afterwards. A copy is
  read-only, and a list in it has the sum of every file: whatever writes into
  one goes through `carry::fill` or `carry::mend`, and what copies its files
  elsewhere has to unlock them there. What is not in the list is the
  player's: nothing of ours replaces or deletes it. Files of two editions are
  never mixed to repair a copy. Only what we read of a game is copied:
  whoever makes the engine read another file or folder of a game adds it to
  `read_of` in `wusel_match::copies`, or players with a copy do not have it.
  Where everything lies, and what moves there from earlier versions at a start, stands in
  `home/tree.rs`: besides the games the HD graphics (`The Settlers IV/Plugins/HDPatch`) and the
  add-ons of II (`The Settlers II/Add-ons`), which belong to no copy, come and go by themselves and
  stay when a game is copied anew; `unfinished` is there only while something is being made, and a
  new folder gets its place in one step (`carry::put`);
- the program is its own setup (`setup.rs`, crate `wusel-setup`, the page
  `setup` of the menu): the same file with `-setup` in its name. With `--silent`
  it installs without a window, see the top of `setup.rs`. A new file in the
  packages of a release goes into the list in `wusel_setup`, or it stays behind
  when somebody removes the program. `.github/scripts/test-setup.ps1` tries all
  of it on Windows before each release;
- the online setup, one small file for each system that loads the newest version, has a repository
  of its own: https://github.com/wusel-engine/setup. What it needs of a release are the names
  `SHA256SUMS`, `Wusel-Engine-Setup.exe`, `Wusel-Engine-Linux.tar.gz` and `Wusel-Engine-macOS.zip`:
  never rename them;
- the updater (`updater.rs`) looks for a newer version while the program starts, for three seconds
  at most. If there is one, the menu begins with the page `update`, which loads it and starts it, and
  can always be left. With too little room for it nothing is loaded, and the menu says how much is
  missing (`Need`; `WUSEL_ROOM=<bytes>` pretends so much is free). Nothing of that in a match, or if the program was started with a file or an
  invitation. The option `auto_updates` has the other ways, `test_versions` says which versions count
  (below, "Test versions"). To try it with releases of your own:
  `WUSEL_RELEASES=http://127.0.0.1:<port>`, `.github/scripts/made-up-release.py`;
- beside its packages a release has patches from the one before it, `wusel-engine-<new>-from-<old>-<system>.patch`
  (`.github/scripts/patches.sh`, made with `wusel-tool patch <old> <new> <out>`). The updater takes one, or a few in a
  row, where the program is exactly the one it was made from, and the whole package in all other cases; the crate
  `wusel-patch` says what is in them. An AppImage and the app for Android are always loaded as a whole;
- a package that updates the engine itself builds it with
  `WUSEL_UPDATES=off` (or its platform answers `manages_updates`);
- a build without any online play tells of Warpzone with one small button where one
  opens or joins a match (`pages/offer.rs` of the menu, option `offer_warpzone`). It
  is not there where `manages_updates` or `Platform::online` answers something;
- a service on the internet may wait until somebody wants it: `Online::opened` says
  whether they have, `about` is the sentence that is shown before (where it runs and
  what goes there), `asks_name` the name to offer, and `open` is the yes. Before that,
  and while the option `online_service` is off, it must not send anything. LAN and
  direct IP stay beside it (`online::service`, `Several`): one list, and
  `Online::knows` says whose a code or an address is;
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
- a service with accounts can say how old they are: `Transport::since` for the
  people of a room, `RoomEntry::people` and `friends::Friend::since` for its lists. The
  menus write "since December 2026" beside the names; 0 is "not known" and writes
  nothing. Whatever is kept about somebody goes by `Transport::peer_identity` (the
  number of the account), never by the name: people can change that;
- how long orders wait in a match follows what a transport says about its line: `Transport::rtt_ms`
  and, if it knows that, `Transport::rtt_spread_ms` (without it an eighth of the former is taken);
- a platform with recordings in a form of its own keeps them through `Platform::replays` and says
  with `replay_reader` which files are its own, by their first bytes. They end in
  `replay::EXTENSION` as well, so a double click opens them, also where `replays` is `None`;
- crash reports go to the address in `WUSEL_CRASH_URL` at build time
  (empty: none);
- what people write themselves on the page "Report a problem or an idea" (`report/`: the words,
  a picture, the match, the log, details of the device, each only if they want it) goes to
  `Platform::send_report`, or to the feedback API of a Warpzone server at `WUSEL_REPORT_URL`
  (`https://…/api/v1`, at build time). A build with neither writes a file and says where it is.
  `sends_reports` tells the page which of the two it is. Reports wait in `reports/` beside the
  savegames while there is no connection. Nothing in them may name anybody or say where they
  live: a new part goes through `report::private` and into the test `what_is_left_out_is_nowhere`.
  `wusel-engine --replay <folder with the files of a report>` shows its match as it was then.

`warpzone/` is the one such platform in this repository (crate `wusel-warpzone`, program
`wusel-engine-wz`; on Android the library of `android/` installs it). **All packages hold this one program**, as
`wusel-engine`, and Warpzone's launcher takes the same files as everybody (`assets` in the
descriptor; the test `one_file_for_each_system` in `platform.rs`). Older releases have files of its own for
it, `wusel-engine-wz-*`. The archives for
Linux and Windows hold libwarpzone, which the program does without where it is missing (macOS, the
AppImage, the setup). `cargo build -p wusel-engine` makes the engine without Warpzone, which has to go on
working (GitHub builds and tests it with every commit). `contact.rs` is the rule of the house: no
key, no account and no request before somebody has said yes on the page for online play, nor while
the option is off; the test `nothing_before_somebody_wants_to` counts. Started or installed by the
launcher (`contact::by_launcher`) it is as with every other game there: it brings the updates and
says who plays. On Android that is so if the launcher's app has installed ours, or if the start came
from it; before that the launcher had an app of its own there (`gg.warpzone.wusel_engine`), which
stays where it is and gets no updates. It fills `Platform` with the rooms of
warpzone.gg (`wz.rs`, a `Link`), accounts, friends, achievements, cloud saves, switching games
together, replays, spectators and crash reports. Keep features of the engine out of it: it only
connects, through the same seams any other launcher would use. The tag of Warpzone's SDK is
pinned in `warpzone/Cargo.toml`, and the workflows fetch libwarpzone and `wz` of the
same release. What warpzone.gg says about the game is in `packaging/warpzone/wusel-engine.toml`,
the layer's own texts are in `warpzone/i18n/`, and Warpzone's *rules numbers* are the stamps
("Who can play with whom", `warpzone/src/release.rs`).

## The macOS build

GitHub gives this project no macOS machines, so `.github/scripts/build-macos.sh
<version>` makes the package on Linux, in the release and in every CI (`everything.yml`;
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
newest release that has one until then. The version on warpzone.gg gets it in the same way
(`add-to-warpzone.sh`). `macos-check.yml` starts the newest release on a Mac if GitHub has one
after all.

## The AppImage

`.github/scripts/appimage.sh <version> <program> <folder>` makes it from the finished program (job
`appimage` of a release, which goes out without it if it fails); `try-appimage.sh` starts it once.
Nothing of the system goes in. Inside, `/proc/self/exe` is a file in a folder that is read only and
gone after the end, so ask `wusel_formats::home`: `program()` is the file somebody starts,
`program_folder()` the folder with it, `command()` starts it (or another one) again; never
`std::env::current_exe()`. The updater replaces that one file, `wusel_setup::image` puts it into the
start menu, `packaging/linux/` has the entry (also for `wusel-engine-setup`) and the description.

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
  waits for its turn). What one commit has been through is not done again and not shown twice:
  `ci.yml` asks first (`known.sh`), and takes the answer of `programs.yml` on a working branch
  (`wip/…`), good or bad, and the packages of `candidate.yml`. A mistake found there is red at the
  commit; if it was GitHub's and not ours, repeat that job there. A working branch that does not
  compile is not built to the end (a line `KEEP=1` in its last commit's message: it is). A test that is slow without optimization asks
  `cfg!(debug_assertions) && option_env!("WUSEL_OPTIMISED").is_none()`.
- **One program per crate.** The files in `tests/` are modules of `tests/all.rs`: a new file needs a
  line there (`test-files.sh` says so if it is forgotten), and helpers are used as `crate::common`.
  To build and link a program for each file took longer than to run them. One file of tests:
  `cargo test -p wusel-game --test all numbers::`. Only `save_format` stands alone.
- **No tests in programs.** `src/main.rs` and `src/bin/*.rs` are marked `test = false`: put what is
  worth a test into the library. `.github/scripts/test-files.sh` finds tests that would never run.

## Test versions

Beside the releases for everybody there are versions that are made to be tried, for players who have
chosen them (option `test_versions`: "Test versions, too"). `test-version.yml` makes one from the
branch `test`, by hand and never with every push: for Windows, Linux and Android, as a *pre-release*
on GitHub, so `releases/latest`, the website, the setup and Warpzone keep to the finished ones.

- **Numbers**: `version.sh test <n>` puts one more number behind the newest finished version,
  0.5.2814-17, which comes before 0.5.2815 everywhere (`updater::newer`). So `main` has to be merged
  first. Nobody goes back: whoever wants finished ones again keeps the test version until the next
  finished one. On Android a test version has the code of the finished one before it.
- **It is a released version** for all that is stored or sent: its layouts, messages and samples of
  savegames are kept like those of a release (`rules.sh kept` compares with it, too), and the next
  finished version must load its savegames. So a repair of the last finished version cannot go out
  without what the test version has brought into `layouts/`.
- **What has to be right before**: it compiles for the three systems, old savegames load, the
  network's loopback tests, the menu's walks, one match of each game by computer players, and the
  setup on a clean Windows (in the workflow). Everything else is for the finished version.
- **Its notes** are the `Changelog:` lines since the version before it, of either kind. The next
  finished one says all of them again.

## Commits and releases

Every push to `main` is released for every platform, on GitHub and on
warpzone.gg. A commit that changes
something players notice carries a line for the release notes as a
trailer, in plain words for players:

    Changelog: Ships now unload at the nearest landing place.

Releases without such lines say "Small fixes and improvements".
The last line of the notes on GitHub is a comment for programs, with the protocol
and the numbers of the rules.
A later commit takes back a line that is not released yet with
`Changelog-drop:` and the text it begins with.

The program shows what is new by game (Wusel itself, Settlers I, II, III, IV, 3D), and there by kind: new,
fixed, other. All of it is built in, nothing is fetched for it. A line says by its beginning what it is
about: `Settlers IV: …`, `3D: …`, or nothing for the whole program. Its kind is found by its words ("no longer",
"again": fixed; else new). Where that would be wrong, or for "other", write it behind the game:

    Changelog: Settlers IV: Fixed: ships unload at the nearest landing place.

Whoever has reported something sees under "My reports" what became of it. That is built in as well:
`crates/wusel-engine/reports.json` has the number of a report and the version it is done in, or `""`
while somebody works on it. Only numbers go in there, no words of a report.

The list is made by `.github/scripts/history.sh` when a release is built, from these lines in the history
of git: nobody has to enter anything. At its end stands `crates/wusel-engine/changes.json`, one entry put
together by hand in all languages for everything up to the commit in its `until`. The first release with the number
of this entry (0.6) has it in front of its own notes, together with every line since that commit. Whoever
puts later lines into it sets `until` to the commit up to which it is complete. Older releases stay on
GitHub and are not shown in the program.

The lines are shown in the player's language if there is a translation in
`.github/release-notes/words/<language>.json`: the English line, without its dash and without the word for its
kind, and beside it the same in that language, with the words the menus use.
`release-notes.sh --missing [language]` lists what the next release has in English
only; every branch and release says it as a hint. A line whose text changes needs its
translation anew, because it is found by that text.

The notes begin with what was committed last. Whoever makes a release can write
the beginnings of the most important lines into `.github/release-notes/first.txt`,
one below the other, in English (empty lines and those with a `#` in front are remarks): what they
name comes first and in this order, on GitHub, in the game and on the players' site, everything else after it as
always. The game's pages keep this order within each game's part. `release-notes.sh --first` says which
beginning no line has; every branch asks for it, while a release leaves such a beginning out. The file can
stay after the release: lines of older releases are no mistake.

### A release that is ready before its tests are

The packages of all platforms take about 20 minutes to build. So push a commit that is to go out
next to the branch `candidate` as well, as soon as its tests begin: the workflow `Candidate` builds
everything (`packages.yml`) and publishes nothing. When the same commit comes to `main`, `Release` finds
these packages (`.github/scripts/candidate.sh`; if they are not finished yet, it waits for them), and
the release is out three minutes later. If anything is different (another commit, a package that was
not built, another release in between, so that the notes inside the programs are not right any more),
everything is built on `main` as if there had been no candidate. Have the translations of the notes
in the commit before: they are inside the programs, too.

A push to `main` that only changes texts for people (`README.md`, this file, the words of the notes)
is no release: they go along with the next one.
