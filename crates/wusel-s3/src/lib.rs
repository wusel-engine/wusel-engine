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
//! | [`load`], [`opening`] | games on original maps; a scripted beginning |
//!
//! What a renderer needs is public in [`movable::Movable`] (`pos`,
//! `comes_from()`, `target()`, `dir`, `action`, `progress()`, `carries`,
//! `health`, `visible`), [`building::Building`] (`phase`, `progress()`,
//! `busy`, `is_occupied()`), [`objects::Objects`], [`land::S3Ground`] and
//! [`fog`]. For trade and ships:
//!
//! * `Movable::transport()`: cargo and passengers of donkeys, cargo ships and
//!   ferries, and where they go. A movable whose `aboard` is set stands in no
//!   place and is not drawn.
//! * `Building::trade()`: orders and waypoints of a market place or harbour;
//!   [`building::trade::goods_here`] is what lies there.
//! * `Building::dock()` with the tiles of its pier, and `ship_site()`: the ship
//!   a dockyard builds, with its place, direction and progress.
//! * `World::dock_site` shows where a dock would be before the player clicks;
//!   `World::ferry_near` finds the ferry soldiers would board.
//! * `World::goals()`: what is left to do in a mission, with numbers; empty in
//!   ordinary games. `World::is_over()`, `Player::won`, `Player::lost`.
//!
//! # What is missing, and where it goes
//!
//! Everything below is called already and does nothing, so each part can be
//! written without touching the others. Saved data goes into the `struct`
//! named here. A changed tree needs no care: when a game is loaded, everybody
//! whose tree is another one now begins anew.
//!
//! **Part 2a, the other workers.** A tree for each in [`movable::trades`]
//! (`tree`: everyone who still gets `sleep(1000)`): smiths, melters, miners,
//! bakers, donkey and pig farmers, healers, alchemists. Pieces to build them
//! from are in [`movable::worker`]. The miner calls `mine::eat` and
//! `mine::dig`, the toolsmith `World::next_missing_tool` and
//! [`economy::settings::Production`]. Geologists, pioneers and thieves are
//! [`movable::units`]: put their guard between `carry_out_order` and
//! `nothing_to_do`, their memory into `Unit`. Pioneers search
//! [`search::Goal::ForeignLand`] and call `World::claim`; geologists search
//! `Goal::Sign`. Places for the work inside (anvil, oven, animals) are in
//! [`data::BuildingData`].
//!
//! **Part 2b, war and magic.** Fighting is another guard in
//! [`movable::units`]; `units::seen` is called whenever somebody who can be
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
//! Those that JSettlers states itself, in its code or comments. More are not
//! known here; nobody compared this port with the original game.
//!
//! | what | here, as in JSettlers | original |
//! |---|---|---|
//! | bees | hives fill at the same speed everywhere | the more trees are around, the better |
//! | bees | the beekeeper starts at once and comes as often as there is honey | 8 minutes until the first honey, and a pause between harvests |
//! | bees | a hive only needs a free place | not too close to another hive |
//! | soldiers in towers on maps | one swordsman for each tower | the map gives swordsmen, bowmen and pikemen |
//! | missions | goals that only the text of a mission names (a strength of the soldiers, mana, some buildings of the own) are not in the map; all enemies have to be defeated instead | goals of their own |
//! | missions | one mission wants the works for war gongs destroyed, which are no building here; their owner has to be defeated | only the works |
//! | goods that a mission wants stored | goods that lie on the own land for everybody to fetch | not known exactly |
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
//! * Ships cost and carry what the manual of the original says for each people
//!   ([`building::dockyard::ship_cost`], [`building::trade::ship_load`],
//!   [`movable::ferry::seats`]); there everybody has the numbers of the Romans.
//! * Free cargo ships can be sent like soldiers, as in the original.
//! * Soldiers board only ferries of their own player, and a ferry keeps their
//!   seats while they walk to it.
//! * A dock that is moved, torn down or stands on lost land gives its tiles
//!   back to the sea, and whoever stands on it swims ashore. A dock is lost
//!   when its shore goes to another player ([`notify::Notice::DockLost`]).
//! * Ships do not sail through docks, and those with nothing to do leave the
//!   places where others load or a new ship is built.
//! * Market places and harbours look twice a second whether somebody is needed.
//!   At most 9999 of a good can be ordered, or no end of them.
//! * A donkey can be robbed on every journey; there only once in its life.
//! * The first destination of a route may be set with any waypoint.
//! * A carrier who already stands at the goods takes them. There this fails,
//!   and a crowd around the place can wait for ever.
//! * A mission with goods to store ends when they are there; JSettlers leaves
//!   that open. Whoever begins without a tower has not lost before all their
//!   people are gone. The last team wins only if there were several.
//! * The fog has three levels instead of a hundred.
//! * All goods, settlers and buildings have turns in one fixed order; there are
//!   no threads for borders and fog.
//!
//! JSettlers' work cycles are in its code, not in its building files, so they
//! are code here, too ([`movable::trades`]).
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
pub mod movable;
pub mod notify;
pub mod objects;
pub mod opening;
pub mod path;
pub mod player;
pub mod rng;
pub mod search;
pub mod state;
pub mod timer;

#[cfg(test)]
mod tests;
