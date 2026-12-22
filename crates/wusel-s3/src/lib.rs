// SPDX-License-Identifier: GPL-3.0-or-later

//! The rules of The Settlers III: a deterministic simulation without
//! drawing, sound or network. Ported from
//! [JSettlers](https://github.com/paulwedeck/settlers-remake) (MIT), which is a
//! remake written from observation of the game; no part of the original
//! program is used. The players' own game files are only needed to load the
//! maps of the original.
//!
//! ```
//! use wusel_s3::command::Command;
//! use wusel_s3::geo::at;
//! use wusel_s3::kinds::{BuildingKind, People};
//! use wusel_s3::land::{S3Ground, Tile};
//! use wusel_s3::player::Player;
//! use wusel_s3::state::{Options, State};
//!
//! // a meadow; `load::start` makes a game out of a map file instead
//! let land = S3Ground::new(128, 128, 1, |_| Tile::default());
//! let mut game = State::new(land, vec![Player::new(People::Roman, 0)], Options::default(), 1);
//! for _ in 0..40 {
//!     game.step(); // 25 ms each
//! }
//! // nobody owns this place, so the command is refused
//! let build = Command::Build { kind: BuildingKind::Sawmill, at: at(60, 60) };
//! assert!(game.apply(0, &build).is_err());
//!
//! let copy = State::load(&game.save()).unwrap();
//! assert_eq!(copy.hash(), game.hash());
//! ```
//!
//! # How it is made
//!
//! [`state::State`] is the whole game as plain data: no references, only
//! numbers ([`arena`]). The rules are methods of [`state::World`], a state
//! together with its land. The land is behind the trait [`ground::Ground`];
//! [`land::S3Ground`] is the one for the game alone, and a match that mixes
//! games brings its own. Nothing in here uses floating point numbers, the
//! clock, threads or hash maps; chance comes from [`rng::Rng`] in the state.
//!
//! | module | what |
//! |---|---|
//! | [`state`] | the state, stepping, saving, hashes |
//! | [`command`] | what players can do, and the checks |
//! | [`notify`] | what the outside is told |
//! | [`timer`] | who has a turn when, always in the same order |
//! | [`ground`], [`land`] | the land: landscape, height, what grows, resources |
//! | [`objects`] | stacks of goods, signs, smoke |
//! | [`economy`] | partitions, borders, goods, work, settings |
//! | [`building`] | sites and buildings, a module for each special kind |
//! | [`movable`] | settlers and their behaviour trees |
//! | [`search`], [`path`] | looking for places and ways |
//! | [`player`], [`fog`] | players, beds, statistics; what they see |
//! | [`goals`] | missions, who wins and who loses |
//! | [`kinds`], [`data`] | names and fixed numbers; the buildings of the four peoples, from `data/*.txt` |
//! | [`load`], [`opening`] | games on original maps; a scripted beginning, or a whole economy |
//!
//! What a renderer needs is public in [`movable::Movable`] (`pos`,
//! `comes_from()`, `target()`, `dir`, `action`, `progress()`, `carries`,
//! `health`, `visible`), [`building::Building`] (`phase`, `progress()`,
//! `busy`, `is_occupied()`, `animals()`), [`objects::Objects`],
//! [`land::S3Ground`] and [`fog`]. While a smelter is `busy`, the metal glows at
//! [`data::BuildingData::molten_metal`].
//!
//! An interface asks `World::why_idle` why a building stands still
//! ([`building::status::Idle`]), `Mine::productivity` how much a mine finds and
//! `mine::left` what is left under it, [`player::Statistics`] what was made. The
//! settings of a partition are in [`economy::settings::Settings`].
//!
//! # Who works where
//!
//! | building | worker | takes | makes | peoples |
//! |---|---|---|---|---|
//! | Forester | forester | | trees | all |
//! | Lumberjack | lumberjack | trees | trunk | all |
//! | Sawmill | sawmiller | trunk | plank | all |
//! | Stonecutter | stonecutter | stones | stone | all |
//! | Coal, iron and gold mine | miner | bread, meat or fish | coal, ore | all |
//! | Sulfur mine | miner | rice (Asians) or honey (Amazons), or bread | sulfur | Asians, Amazons |
//! | Gems mine | miner | fish, meat or bread | gems | Egyptians, Amazons |
//! | Charcoal burner | charcoal burner | 5 planks | coal | Romans |
//! | Smelters | melter | ore, coal | iron, gold | all |
//! | Toolsmith, weaponsmith | smith | iron, coal | tool, weapon | all |
//! | Farm | farmer | corn | crop | all |
//! | Mill | miller | crop | flour | all |
//! | Baker | baker | flour, water | bread | all |
//! | Waterworks | waterworker | river | water | all |
//! | Fisher | fisherman | water | fish | all |
//! | Pig farm | pig farmer | crop, water | pig, 60 s later | all |
//! | Slaughterhouse | slaughterer | pig | meat | all |
//! | Donkey farm | donkey farmer | 5 times crop and water, a minute apart | donkey | all |
//! | Winegrower | winegrower | vines | wine | Romans |
//! | Brewery | brewer | water, crop | keg | Egyptians |
//! | Rice farm | rice farmer | rice | rice | Asians |
//! | Distillery | distiller | rice, coal | liquor | Asians |
//! | Beekeeping | beekeeper | hives | honey | Amazons |
//! | Mead brewery | mead brewer | water, honey | mead | Amazons |
//! | Laboratory | alchemist | sulfur, gems | 0 to 5 of iron and gold | Amazons |
//! | Hospital | healer | | health | all |
//! | Residences, stocks | | | settlers | all |
//! | Dockyard | dockworker | planks, iron | part 2c | all |
//! | Barracks, temples, towers | soldiers, mages | | part 2b | all |
//! | Market places, harbours | donkeys, ships | | part 2c | all |
//!
//! Geologists, pioneers and thieves work after [`command::Command::Work`]; `Move`
//! only sends them somewhere. The original game also has a maker of gunpowder
//! (Asians, from coal and sulfur) and halls that build catapults, ballistas,
//! cannons and gongs, one for each people. JSettlers has no data for them, so
//! they are not here either.
//!
//! # What is missing, and where it goes
//!
//! Everything below is called already and does nothing, so each part can be
//! written without touching the others. Saved data goes into the `struct`
//! named here. A changed tree needs no care: when a game is loaded, everybody
//! whose tree is another one now begins anew.
//!
//! **Part 2b, war and magic.** Fighting is another guard in
//! [`movable::units`], as the work of the specialists is
//! (`specialists::work_of`). Whoever a healer called
//! (`units::seeks_healer`) goes there without a fight. Enemies take a thief for
//! a carrier until he gets too close; nothing of that is here yet.
//! `units::seen` is called whenever somebody who can be
//! attacked makes a step or appears. [`building::tower`] gets the garrison
//! (`finished`, `turn`; [`data::BuildingData::garrison`]): the first soldier
//! inside calls `tower::take_land`, conquerors change `Building::player` and
//! then call `World::hand_over_tower`. [`building::barrack`] calls
//! `World::call_soldier` for each weapon; the carrier's way to become a
//! soldier is complete and ends in `barrack::take_weapon`. Whom to attack says
//! `Movable::is_attackable()`: donkeys only while they are loaded, and a hit
//! does not wound them but calls [`movable::cargo::rob`]. Ships cannot be
//! attacked. Movables with `aboard` stand in no place: do not look for them
//! at `pos`. A dying ferry takes its passengers along (`World::kill`).
//! [`building::temple`] makes mana, which belongs into [`player::Player`].
//! New commands: soldiers of a tower, upgrades, spells.
//!
//! **Part 2c, trade and ships.** [`movable::transport`] gets the trees of
//! donkeys and ships (`Transport` holds the cargo; the donkeys of the farms
//! come out of `farm::feed_donkey`), [`building::market`] and
//! [`building::harbor`] their stacks (`World::open_stacks`; requests with a
//! `stock` number take whatever is ordered, as in [`building::stock`]). Ships
//! find their way with `Walker::ship`. A dock changes `Ground::set_passage`.
//! The dockworker's tree goes into [`movable::trades`]. New commands: dock,
//! order a ship, unload, trade, waypoints.
//!
//! **A computer player** stands outside: it reads the state, uses
//! `World::site_effort` and [`search`], and gives [`command::Command`]s like
//! everybody else. [`opening`] is a very small one.
//!
//! New variants of `Command` go to the end. When anything saved changes,
//! [`state::SAVE_VERSION`] rises and [`state::State::load`] converts the old
//! layout.
//!
//! # Differences from the original game
//!
//! Those that JSettlers states itself, in its code or comments, and those that
//! follow from the manual of the game. More are not known here; nobody compared
//! this port with the original game.
//!
//! | what | here, as in JSettlers | original |
//! |---|---|---|
//! | bees | hives fill at the same speed everywhere | the more trees are around, the better |
//! | bees | the beekeeper starts at once and comes as often as there is honey | 8 minutes until the first honey, and a pause between harvests |
//! | bees | a hive only needs a free place | not too close to another hive |
//! | soldiers in towers on maps | one swordsman for each tower | the map gives swordsmen, bowmen and pikemen |
//! | missions | the goals of the maps are not known; nobody loses | goals of their own |
//! | alchemists | iron and gold are equally likely | mostly gold, now and then iron |
//! | distillers | rice and coal | the manual says so in one chapter, and rice and water in another |
//! | weaponsmiths | iron and coal | one chapter of the manual also names wood |
//! | thieves | walk home as fast as always | slower when they carry something |
//! | thieves | one theft for each order | not known |
//!
//! Where the manual gives a number or a rule, this port follows it and not
//! JSettlers:
//!
//! | what | here, as in the manual | JSettlers |
//! |---|---|---|
//! | miners | the favourite food lasts five times as long as any other (10 and 2 pieces of work) | 10, 4 and 2 |
//! | charcoal | 5 planks for one coal | 4 |
//! | ordered tools and weapons | from the top of the list to its end | drawn at random |
//!
//! JSettlers notes that it is not sure of these, and neither are we: a request
//! whose priority changes goes to the front of the queue (perhaps it should be
//! the end); a smith who asks for a missing tool clears the wish of everyone
//! who waits for one, until they look for it again. For part 2b: the gifts a
//! mage conjures up can be any good there, useful or not.
//!
//! # Differences from JSettlers
//!
//! On purpose, mostly because something went wrong there:
//!
//! * Whoever is idle makes room when somebody wants to pass. In JSettlers only
//!   the younger one of two does, and an old idler can stop everyone for ever.
//!   Nobody is pushed in the middle of its own turn.
//! * A partition that is cut in two keeps its settings in both halves
//!   (there: the new one has default settings). Partitions and pockets are
//!   found by looking at the tiles, not by walking along borders.
//! * When partitions join, requests of stocks, harbours and market places go
//!   along; there they are lost.
//! * Goods are taken from a stack at the moment they are in the hands, and an
//!   offer shrinks at the same moment, so no good can be used twice. What
//!   cannot be delivered is put down nearby, never on the stacks of a
//!   building, and never lost.
//! * Calls for workers by buildings that are gone are dropped.
//! * A new worker finds what the last one left on the stacks; it is not offered
//!   to others any more.
//! * After a search in vain a worker waits half a second. A farm says that
//!   there is no work only if it can neither sow nor harvest.
//! * Buildings of a map are placed before goods and trees, so fewer of them
//!   find no room.
//! * A site from which a thief took a good asks for another one; there it waits
//!   for ever. Goods of allies are not stolen.
//! * A healer looks for wounded twice a second, not in every turn, and forgets
//!   a patient who does not come after all.
//! * Pigs and donkeys belong to their farm and not to the map. A donkey that is
//!   grown steps onto a free place, not onto somebody.
//! * A scythe or a baker's shovel is a tool: it does not turn into a good
//!   when the work is given up. Metal an alchemist made is not lost then.
//! * The fog has three levels instead of a hundred.
//! * All goods, settlers and buildings have turns in one fixed order; there are
//!   no threads for borders and fog.
//!
//! JSettlers' work cycles are in its code, not in its building files, so they
//! are code here, too ([`movable::trades`], [`movable::crafts`]).
//!
//! # Whole numbers instead of floating point numbers
//!
//! | what | JSettlers | here |
//! |---|---|---|
//! | cost of ways ([`path`]) | 1 and 0.5 steps | everything twice |
//! | circles ([`geo::Circle`]) | rows are √3/2 high, with a little less for rounding | squares of whole numbers, the factor as a fraction |
//! | random places in a circle ([`search`]) | sine, cosine, random^3.9 | table of the sine, random^4 |
//! | direction to a far place ([`geo::Dir`]) | angles | slopes |
//! | shares of goods and tools ([`economy::settings`]) | 0 to 1 | whole weights |
//! | professions | shares of all workers | percent, counted in hundredths |
//! | progress of a site | 0 to 1 | strokes of the hammer |
//! | how much there is to dig | 2.5 · d^1.5 / tiles | the same with a whole root |
//! | paths of many feet ([`land`]) | random share | 40 + random below 80 |
//! | times of actions | seconds | milliseconds |
//! | growing | progress per step | time when it is ripe |
//! | goods left of a building | half, rounded down | the same in whole numbers |
//! | chances | random below a share | one in so many |
//! | health and strength ([`kinds::HEALTH_UNIT`]) | parts of a point | thousandths |
//! | productivity of a mine | share | percent |
//! | progress of an action | 0 to 1 | thousandths, only for drawing |
//! | heights and resources of maps ([`load`]) | factor | multiplied first, then divided |

pub mod arena;
pub mod battle;
pub mod building;
pub mod command;
pub mod data;
pub mod economy;
pub mod fog;
pub mod geo;
pub mod goals;
pub mod ground;
pub mod kinds;
pub mod land;
pub mod load;
pub mod magic;
pub mod movable;
pub mod notify;
pub mod objects;
pub mod opening;
pub mod path;
pub mod player;
pub mod read;
pub mod rng;
pub mod search;
pub mod spells;
pub mod state;
mod terraform;
pub mod timer;
pub mod war;

#[cfg(test)]
mod tests;
