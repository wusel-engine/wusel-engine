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
//! | [`read`] | looking at a game without changing it: for interfaces and computer players |
//! | [`notify`] | what the outside is told |
//! | [`timer`] | who has a turn when, always in the same order |
//! | [`ground`], [`land`] | the land: landscape, height, what grows, resources |
//! | [`objects`] | stacks of goods, signs, smoke |
//! | [`economy`] | partitions, borders, goods, work, settings |
//! | [`building`] | sites and buildings, a module for each special kind |
//! | [`movable`] | settlers, soldiers, animals and ships, and their behaviour trees |
//! | [`war`] | who sees and hits whom, strength, arrows |
//! | [`magic`], [`spells`] | mana, prices, what a spell does to people; what each spell does to the world |
//! | [`search`], [`path`] | looking for places and ways |
//! | [`player`], [`fog`] | players, beds, statistics; what they see |
//! | [`history`], [`rows`] | the curves after a match; what is new on the land and in the fog |
//! | [`goals`] | missions, who wins and who loses |
//! | [`kinds`], [`data`] | names and fixed numbers; the buildings of all peoples, from `data/*.txt` |
//! | [`load`] | games on original maps |
//! | [`guests`] | players of other games of the match, and what a match changes here |
//! | [`opening`], [`battle`] | a scripted economy and a war without thoughts, for tests and measuring |
//!
//! # For a renderer
//!
//! * [`movable::Movable`]: `pos`, `comes_from()`, `target()`, `dir`, `action`,
//!   `progress()`, `carries`, `health` of `state.full_health(player, kind)`, `influences`
//!   (spells that act on somebody). Draw it only if it is `visible` and not
//!   `aboard`. `transport()`: cargo and passengers of donkeys, cargo ships and
//!   ferries, and where they go.
//! * [`building::Building`]: `phase`, `progress(numbers)`, `busy`, `is_occupied()`,
//!   `animals()`, `dock()` with the tiles of its pier, and `ship_site()`: the
//!   ship a dockyard builds, with its place, direction and progress. While a
//!   smelter is `busy`, the metal glows at
//!   [`data::BuildingData::molten_metal`]. Bowmen on a tower are movables that
//!   are not `visible`: `Tower::places` says who is at which place of
//!   [`numbers::Numbers::garrison`].
//! * [`war::War::arrows`]: arrows in flight, with `progress(now)`.
//! * [`objects::Objects`]: goods, signs, and effects that end by themselves:
//!   dust, ghosts of the dead, arrows in the ground, spells with
//!   [`magic::Spell::animation`] and [`magic::Spell::sound`].
//! * [`land::S3Ground`], [`fog`], and [`notify::Notice`] for sounds that do not
//!   follow from an animation. Only what has changed must be looked at again:
//!   [`land::S3Ground::changed`] for heights, landscapes and owners,
//!   [`read::Reader::view_changed`] for what a player sees ([`rows`]).
//!
//! # Numbers people can change
//!
//! What a building costs, how long somebody works, what a swordsman endures: a
//! game has all such numbers in one table, [`state::State::numbers`], and
//! begins with the changes in [`load::Setup::numbers`]. [`numbers::stats`]
//! lists them. [`mono`] has another balancing as a whole, which the options of a
//! game choose as the base of its table. What [`data`] and [`kinds`] say about the same things are the
//! usual numbers: good for a picture in a menu, wrong for a running game.
//!
//! # For an interface
//!
//! Questions are methods of [`read::Reader`], which [`state::State::read`]
//! gives:
//!
//! * `site_effort` and `nearest_site` while a building is placed, `dock_site`
//!   for a dock; `is_work_place` in the work area.
//! * `why_idle`: why a building stands still ([`building::status::Idle`]);
//!   `Mine::productivity`: how much a mine finds, `mine::left`: what is left
//!   under it. [`player::Statistics`]: what was made and who was killed;
//!   [`state::State::history`]: how everybody was doing every minute. The
//!   settings of a partition are in [`economy::settings::Settings`].
//! * `Building::trade()`: orders and waypoints of a market place or harbour;
//!   [`building::trade::goods_here`]: what lies there. `ferry_near` finds the
//!   ferry that soldiers would board.
//! * `garrison`: how many soldiers of a class are in a tower, on the way and
//!   wanted, and for how many there is room; `soldiers_near`: who could come.
//! * `combat_strength` of a player, at home and abroad.
//! * [`magic::Mana`] in `Player::mana`: `amount`, `price` and `can_pay` of each
//!   spell, `level`, `promotion_price` and `can_promote` of each arm;
//!   `Spell::is_known_to` a people, `Spell::radius` of the circle to show;
//!   `Temple::time_left` until the next priest.
//! * `goals()`: what is left to do in a mission, with numbers; empty in ordinary
//!   games. `is_over()`, `Player::won`, `Player::lost`.
//! * [`state::State::take_notices`]: attacks, losses, finished houses and so on.
//!
//! # For a computer player
//!
//! It stands outside: it reads the state and gives [`command::Command`]s like
//! everybody else. `Reader` answers these, too: `sites` with effort, work places
//! and resources ([`read::Site`]), `count_buildings`, `count_movables`,
//! `goods_stored` and `goods_offered`, `partitions_of`, `idle_bearers`,
//! `idle_soldiers`, `enemies_near`, `invaders`, `enemy_towers`. They tell
//! everything; `view` says what the player would see.
//!
//! ```
//! # use wusel_s3::{geo::at, kinds::People, land::{S3Ground, Tile}, player::Player, state::{Options, State}};
//! use wusel_s3::command::Command;
//! use wusel_s3::kinds::BuildingKind;
//! # let land = S3Ground::new(128, 128, 1, |_| Tile::default());
//! # let game = State::new(land, vec![Player::new(People::Roman, 0)], Options::default(), 1);
//!
//! /// The place with the most trees among the first hundred.
//! fn next_order(game: &State, player: u8) -> Option<Command> {
//!     let look = game.read()?;
//!     let kind = BuildingKind::Lumberjack;
//!     let sites = look.sites(player, kind, game.players[player as usize].start, 40).take(100);
//!     let best = sites.max_by_key(|s| 3 * s.work_places as i32 - s.effort as i32)?;
//!     Some(Command::Build { kind, at: best.at })
//! }
//! // no tower, no land
//! assert_eq!(next_order(&game, 0), None);
//! ```
//!
//! Notices worth waiting for:
//!
//! | what happened | [`notify::Notice`] |
//! |---|---|
//! | something is finished | `BuildingFinished`, `ShipFinished`, `MachineFinished`, `NewPriest` |
//! | nothing is left to cut, catch or dig; from workers again and again | `NoWork` |
//! | a building is gone; `by` tells who took the land | `BuildingGone`, `DockLost` |
//! | a tower has a new owner | `TowerConquered` |
//! | land has a new owner | `LandLost` |
//! | a fight begins, or somebody died; `by` tells through whom | `Attacked`, `TradeAttacked`, `MovableDied` |
//! | a spell worked or not | `SpellCast`, `CastFailed` |
//! | alliances | `AllianceOffered`, `AllianceMade`, `AllianceEnded` |
//! | the end | `PlayerLost`, `PlayerWon`, `TeamWon` |
//!
//! # Commands
//!
//! In the order of the numbers they are saved and sent with, which never
//! changes. New ones go to the end.
//!
//! | for | [`command::Command`] |
//! |---|---|
//! | buildings | `Build`, `DestroyBuilding`, `SetPriority`, `SetWorkCenter` |
//! | units | `Move` (attack), `Halt`, `DestroyMovables`, `Convert` |
//! | a partition | `SetShare`, `SetGoodPriorities`, `SetStock`, `OrderGoods`, `SetProductionShare`, `SetProfessionLimit` |
//! | specialists | `Work` |
//! | soldiers | `MoveAs` (attack, walk, patrol, stand), `MoveFurther` (waypoints) |
//! | towers | `FillTower`, `EmptyTower`, `CallSoldier`, `DismissSoldier` |
//! | mana | `Promote`, `Cast` |
//! | trade and ships | `SetDock`, `OrderShip`, `OrderTrade`, `SetWaypoint`, `Board`, `Unload` |
//! | recruits | `SetRecruiting`, `OrderSoldiers` |
//! | other players | `SetAlly` |
//! | machines of war | `SetHall`, `LoadMachines` |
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
//! | Dockyard | dockworker | planks, iron | ferries, trade ships | all |
//! | Market places, harbours | donkeys, ships | whatever is ordered | carry it to another place | all |
//! | Barracks | carriers | a weapon each | swordsmen, pikemen, bowmen | all |
//! | Temple | | wine, keg, liquor or mead | mana | all |
//! | Big temple | | | 8 mana at once, a priest every 5 minutes | all |
//! | Towers, castles | soldiers | | land | all |
//! | Hall for machines | machine builder | iron and other goods | a machine of war, ammunition | all, each its own machine |
//! | Powder maker | powder maker | coal, sulfur | gunpowder | Asians |
//!
//! Geologists, pioneers and thieves work after [`command::Command::Work`]; `Move`
//! only sends them somewhere.
//!
//! # Peoples of The Settlers IV
//!
//! [`kinds::People`] has four more, who live by the same rules: Vikings, Mayans, Trojans and the
//! Romans of The Settlers IV. Each is most like one of the first four and shares its trades, except
//! for what makes it itself. Their houses are in `data/buildings-*.txt` (on the ground plan of their
//! own pictures; what they cost and how long they take is to the usual house of this game as at home
//! to the usual one there), their other numbers in [`numbers`]. All of it is chosen here, as they
//! never met this game, and can be changed.
//!
//! | people | like | drink | instead of pikemen | machine | miracles of their own |
//! |---|---|---|---|---|---|
//! | Vikings | Amazons, with charcoal burners | mead from honey and water | axe warriors: strong against gates | Thor's hammer: needs mana for every blow, no ammunition | bloodlust, fear, wrath of Thor |
//! | Mayans | Asians | spirit from agaves and coal | blowgunners: weak shots that stun | powder thrower: gunpowder | punish bowmen, promote soldiers |
//! | Trojans | Egyptians, with sulfur mines | oil from sunflowers | backpack catapultists: far, slow, hurt those beside | arrow thrower: wood, coal, sulfur | supply mines, strengthen gates, invisibility, peacefulness |
//! | Romans | Romans, without charcoal burners | wine | medics: heal soldiers beside them | stone thrower: stone | lightning, richer mountains |
//!
//! # Machines of war
//!
//! JSettlers has none. The manual of the game says: each people builds one kind
//! in a hall of its own, and they reduce buildings of enemies to rubble. They
//! move like soldiers, but are too large for forests, stones and mountains.
//!
//! | people | machine | made of | hall costs planks, stones |
//! |---|---|---|---|
//! | Romans | catapult: far, not exact; a whole load is often not enough for a small tower | iron, wood, stone | 5, 7 |
//! | Egyptians | ballista: destroys less than the cannon; more exact than the catapult in one chapter, less in another | iron, wood, stone | 3, 9 |
//! | Asians | cannon: exact, two balls destroy a small tower | iron, coal; needs gunpowder | 9, 3 |
//! | Amazons | gong: one bang destroys a building | iron, wood, a little gold | 8, 10 |
//!
//! [`siege`] and [`movable::machine`] follow that. Health, speed, reach, damage,
//! times, the amounts of goods, what ammunition is made of and that a gong
//! needs gold for every bang are not in the manual: they are chosen, and all
//! of them can be changed ([`numbers::Machine`]). Whoever works in a hall is
//! not known either. The ground plans of the halls are those of buildings with
//! pictures of the same size.
//!
//! # When something is added
//!
//! New variants of `Command` go to the end. When anything saved changes,
//! [`state::SAVE_VERSION`] rises and [`state::State::load`] converts the old
//! layout ([`save_layout`]). A changed tree needs no care: when a game is loaded, everybody whose
//! tree is another one now begins anew.
//!
//! # Differences from the original game
//!
//! Those that JSettlers states itself, in its code or comments, and those that
//! follow from the manual of the game. Only a part of the rules was compared
//! with the running game:
//!
//! | what | here, as in the original | JSettlers |
//! |---|---|---|
//! | land of towers | 3500, 4000 and 5000 places | circles, a little more |
//! | steps | 450 (swords) to 775 ms (war machines), see [`kinds::MovableKind::step_time`] | a quarter less |
//! | blows and shots | every 775 and 1550 ms | 1000 and 1200 |
//! | bowmen | shoot at somebody 6 places away, not at 5 | 7 |
//! | hits | whole points; pikemen feel half of them | parts of points |
//! | health | see [`kinds::MovableKind::health`]; soldiers of the Amazons have less | 100 to 300 |
//! | strength abroad | the more players the less, and steps for gold ([`war`]) | a logarithm of the gold |
//! | orders | end a fight at once | after it |
//! | spells | a quarter dearer than the last time; prices, areas and limits of their own ([`magic`]) | a tenth of the first price more |
//! | promotions | cost no mana but need some that was ever made | paid |
//! | offerings | every 35.7 s, and a barrel of liquor counts twice | 30 s |
//! | the idle | step aside while somebody stands right beside them, then stay | until there is nobody within two places |
//! | goods | shares at the beginning, also for building sites; workshops before stores ([`economy::settings`]) | everybody the same |
//! | hives | at the foot of a tree, six places from the next one; the more trees around the sooner they are full; the beekeeper goes 20 places far | after five minutes, one next to every tree, 10 |
//!
//! What is known to differ:
//!
//! | what | here, as in JSettlers | original |
//! |---|---|---|
//! | soldiers in towers on maps | those of the map for whom there is a place; about a sixth of all find none | not known; perhaps more places for one class |
//! | missions | goals that only the text of a mission names (a strength of the soldiers, mana, some buildings of the own) are not in the map; all enemies have to be defeated instead | goals of their own |
//! | goods that a mission wants stored | goods that lie on the own land for everybody to fetch | not known exactly |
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
//! | priests | one every 5 minutes | every 10 minutes |
//! | soldiers | can be told to stand, and have waypoints | neither |
//! | fear (the spell Defeatism) | weakens soldiers on the land of their enemies | those who are on that of friends |
//! | summoned forest | also on foreign land | only on the own |
//! | ships | cost and carry what the manual says for each people ([`numbers::Numbers`]) | the numbers of the Romans for everybody |
//!
//! JSettlers notes that it is not sure of these, and neither are we: a request
//! whose priority changes goes to the front of the queue (perhaps it should be
//! the end); a smith who asks for a missing tool clears the wish of everyone
//! who waits for one, until they look for it again.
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
//! * Whoever comes out of a house does not stand on somebody: one of the two
//!   steps aside.
//!
//! War:
//!
//! * A tower calls the nearest free soldier on its island, by distance and not
//!   by the length of the way, and rests for three seconds when a soldier does
//!   not come. One soldier always stays; those on the way count, too.
//! * Bowmen on a tower rest when no enemy is near. Soldiers inside can only be
//!   hit while they defend the door.
//! * Units of one order that go the same long way share it ([`movable::route`]).
//!   Somebody who cannot get there does not stop the others.
//! * Soldiers can be ordered one by one ([`building::barrack::Recruits`]), as in
//!   the original. Without that there is one for every weapon as long as there
//!   are carriers without work, even if it is the last one.
//! * An attack is told once per fight ([`notify::Notice::Attacked`]): again
//!   after half a minute of peace, or when somebody is hit elsewhere.
//! * A healer does not call anybody who has an order or is wanted by a tower.
//! * Machines of war shoot at buildings the player has seen, the nearest first,
//!   and at people when no building is in reach. Buildings are not mended, unless
//!   the numbers say so.
//!   Spells and healers have no effect on machines.
//! * Teams win together. If [`state::Options::treaties`] is on, players can
//!   also make and end alliances during the match (`SetAlly`).
//!
//! Magic:
//!
//! * What foresters and farmers with a green thumb plant grows twice as fast;
//!   there, by mistake, half as fast. Rice farmers can have one, too.
//! * Fish: one to four are added at each place.
//! * People called or sent away by magic stand on free places; there on taken
//!   ones, by a mistake in the search. The call for help does not curse
//!   bowmen, too.
//! * 40 goods are changed and 48 moved, not 41, and only those that lie there
//!   for everybody. Carriers on the way to them look for others.
//! * Gifts are four heaps out of the eight a people has; the original's lists
//!   and amounts are known from thirty casts only.
//! * Fire is more likely in the middle than at the edge; there it is the other
//!   way round.
//! * Trees and stones do not grow under people.
//! * Whoever is moved by magic or changes sides forgets all orders.
//! * A priest who cannot reach the place goes as near as possible, and the
//!   player is told if that is too far.
//!
//! Trade and ships:
//!
//! * Free cargo ships can be sent like soldiers, as in the original, and all
//!   ships have waypoints.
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
//!
//! Everything else:
//!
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
//! | how much there is to dig | 2.5 · d^1.5 / tiles | sum of the differences in height, as the original's marks show it |
//! | paths of many feet ([`land`]) | random share | 40 + random below 80 |
//! | times of actions | seconds | milliseconds |
//! | growing | progress per step | time when it is ripe |
//! | goods left of a building | half, rounded down | the same in whole numbers |
//! | chances | random below a share | one in so many |
//! | health and strength ([`kinds::HEALTH_UNIT`]) | parts of a point | thousandths |
//! | productivity of a mine | share | percent |
//! | progress of an action | 0 to 1 | thousandths, only for drawing |
//! | combat strength ([`war`]) | logarithm | 2048ths, a bar of gold adds 16 to 1 of them |
//! | spells that make strong or weak | factors | percent |
//! | door of a tower | 0 to 1 | thousandths |
//! | flight of an arrow | time · distance | the same with a whole root |
//! | heights and resources of maps ([`load`]) | factor | multiplied first, then divided |

pub mod agreed;
mod alliances;
pub mod arena;
pub mod battle;
pub mod building;
pub mod command;
mod crowd;
pub mod data;
pub mod economy;
pub mod fog;
pub mod geo;
pub mod gift;
pub mod guests;
pub mod goals;
pub mod ground;
pub mod history;
pub mod kinds;
pub mod land;
pub mod load;
pub mod magic;
pub mod mono;
pub mod movable;
pub mod notify;
pub mod numbers;
pub mod objects;
pub mod opening;
pub mod path;
pub mod player;
pub mod read;
pub mod rng;
pub mod rows;
pub mod sandbox;
pub mod save_layout;
pub mod scripts;
pub mod search;
pub mod siege;
pub mod spells;
pub mod state;
mod terraform;
pub mod timer;
pub mod war;

pub use wusel_players::Players;

#[cfg(test)]
mod tests;
