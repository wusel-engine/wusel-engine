// SPDX-License-Identifier: GPL-3.0-or-later

//! The Settlers I on the rules of this crate.
//!
//! The first game is not a smaller second one: a castle the player places himself, knights
//! who need no beer and learn by time instead of gold, new settlers at a pace set before the
//! match, mines that dig up to four times for one meal, one piece of steel for a sword and a
//! shield. All of that hangs on the player ([`Player::first`]), so both games' towns can
//! stand on one map: costs and times come from [`State::book`], and the few places where the
//! rules differ ask [`State::is_first`].
//!
//! Two things belong to the world and not to a player: how land is shared out
//! ([`Options::influence`](crate::settings::Options::influence)) and which ground is good for
//! a house ([`Ground::steep`](crate::ground::Ground::steep)).
//!
//! Written from observations of the original game and its files; times are frames of 50 ms.

use crate::State;
use crate::arena::ObjId;
use crate::buildings::military::Border;
use crate::commands::Refused;
use crate::data::{BuildingType, Good, Job, Quality, Recruit, SOLDIERS, TOOLS};
use crate::geometry::{Dir, Pt};
use crate::ground::{Ground, Resource, ResourceKind};
use crate::notes::Note;
use crate::numbers::{House, Numbers, Start};
use crate::object::{Blocking, Kind};
use crate::player::Player;
use crate::settings::Pace;
use crate::table::Table;
use serde::{Deserialize, Serialize};

/// How well a party begins and grows, both from 0 to [`Level::MOST`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Level {
    /// Goods in the castle.
    pub supplies: u8,
    /// Pace of new settlers.
    pub growth: u8,
}

impl Level {
    pub const MOST: u8 = 40;

    /// Frames until the next settler.
    pub fn pause(self) -> u32 {
        (60 - u32::from(self.growth.min(Self::MOST))) * 10
    }
}

/// What a party of the first game usually has.
impl Default for Level {
    fn default() -> Self {
        Self { supplies: 20, growth: 20 }
    }
}

/// A player who runs his town like in the first game.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct First {
    pub level: Level,
    /// Every overflow of this one makes a new settler a knight.
    pub(crate) knights: u16,
    /// What is saved first when a store is emptied.
    pub evacuation: [Good; GOODS],
    /// Most and least knights of the houses, by how near the enemy is ([`Border`], from far to
    /// near): steps of [`GARRISON`], from 0 to 4.
    pub garrisons: [[u8; 2]; 4],
    /// So many knights stay in the castle.
    pub castle_knights: u8,
    /// Castles taken from others less own ones lost.
    pub castles: i8,
    /// Until this frame the houses are nearly empty, so that better knights can come.
    pub relief: u32,
}

impl First {
    pub(crate) fn new(level: Level) -> Self {
        Self {
            level,
            knights: 0,
            evacuation: EVACUATION_ORDER,
            garrisons: GARRISONS_DEFAULT,
            castle_knights: CASTLE_KNIGHTS,
            castles: 0,
            relief: 0,
        }
    }

    /// For saved games that knew nothing but the level and the knights.
    pub(crate) fn with_usual_orders(self) -> Self {
        Self { knights: self.knights, ..Self::new(self.level) }
    }
}

/// Goods of the first game.
pub const GOODS: usize = 26;

/// What is carried first, as a match begins.
pub const TRANSPORT_ORDER: [Good; GOODS] = [
    Good::Boards,
    Good::Stones,
    Good::Iron,
    Good::Coal,
    Good::Wood,
    Good::IronOre,
    Good::Fish,
    Good::Meat,
    Good::Bread,
    Good::Sword,
    Good::ShieldRomans,
    Good::Hammer,
    Good::Shovel,
    Good::PickAxe,
    Good::Axe,
    Good::Saw,
    Good::Cleaver,
    Good::RodAndLine,
    Good::Scythe,
    Good::Tongs,
    Good::Boat,
    Good::Ham,
    Good::Flour,
    Good::Grain,
    Good::Coins,
    Good::Gold,
];

/// What leaves a store first, as a match begins.
pub const EVACUATION_ORDER: [Good; GOODS] = [
    Good::Coins,
    Good::Gold,
    Good::Sword,
    Good::ShieldRomans,
    Good::Tongs,
    Good::PickAxe,
    Good::Saw,
    Good::Axe,
    Good::Scythe,
    Good::Cleaver,
    Good::RodAndLine,
    Good::Hammer,
    Good::Shovel,
    Good::Iron,
    Good::IronOre,
    Good::Coal,
    Good::Stones,
    Good::Boat,
    Good::Boards,
    Good::Wood,
    Good::Meat,
    Good::Fish,
    Good::Bread,
    Good::Ham,
    Good::Flour,
    Good::Grain,
];

/// Does `order` have every good of the first game once?
fn is_order(order: &[Good]) -> bool {
    order.len() == GOODS && TRANSPORT_ORDER.iter().all(|g| order.contains(g))
}

/// The places of the goods in an order; goods of other games come last.
pub(crate) fn places(order: &[Good; GOODS]) -> Table<u8, { crate::data::GOODS }> {
    let mut places = Table([GOODS as u8; crate::data::GOODS]);
    for (place, &good) in order.iter().enumerate() {
        places[good] = place as u8;
    }
    for shield in [Good::ShieldVikings, Good::ShieldAfricans, Good::ShieldJapanese] {
        places[shield] = places[Good::ShieldRomans];
    }
    places
}

/// Knights of a hut, a tower and a fortress at the steps minimum, weak, medium, good and full.
const GARRISON: [[u8; 5]; 3] = [[1, 1, 2, 2, 3], [1, 2, 3, 4, 6], [1, 3, 6, 9, 12]];
const GARRISONS_DEFAULT: [[u8; 2]; 4] = [[1, 0], [2, 1], [3, 2], [4, 3]];
const CASTLE_KNIGHTS: u8 = 3;
/// How near an enemy is whose land does not touch the own one. (The distances are the engine's.)
pub(crate) fn threat(distance: u32) -> Border {
    match distance {
        ..=22 => Border::Harbor,
        ..=32 => Border::Mid,
        _ => Border::Far,
    }
}

/// Frames that the houses wait for better knights.
const RELIEF: u32 = 480;

/// The houses of the first game, in the order of its windows.
pub const BUILDINGS: [BuildingType; 24] = [
    BuildingType::Quarry,
    BuildingType::Woodcutter,
    BuildingType::Forester,
    BuildingType::Fishery,
    BuildingType::Mill,
    BuildingType::Shipyard,
    BuildingType::Barracks,
    BuildingType::GraniteMine,
    BuildingType::CoalMine,
    BuildingType::IronMine,
    BuildingType::GoldMine,
    BuildingType::Storehouse,
    BuildingType::Bakery,
    BuildingType::Farm,
    BuildingType::Slaughterhouse,
    BuildingType::Armory,
    BuildingType::IronSmelter,
    BuildingType::Sawmill,
    BuildingType::Metalworks,
    BuildingType::Mint,
    BuildingType::PigFarm,
    BuildingType::Watchtower,
    BuildingType::Fortress,
    BuildingType::Headquarters,
];

/// Small houses of the first game stand on any grass.
fn is_small(typ: BuildingType) -> bool {
    use BuildingType as B;
    matches!(typ, B::Quarry | B::Woodcutter | B::Forester | B::Fishery | B::Mill | B::Shipyard | B::Barracks)
}

/// The ground a house of the first game needs.
pub fn needs(typ: BuildingType) -> Quality {
    if typ.is_mine() {
        Quality::Mine
    } else if is_small(typ) {
        Quality::Hut
    } else {
        // Those that cover four nodes in the second game do so here too.
        typ.info().needs.max(Quality::House)
    }
}

/// How somebody learns his job in the first game: what he takes from the stores.
pub fn recruit(job: Job) -> Recruit {
    match job {
        Job::Metalworker => Recruit::Both(Good::Hammer, Good::Saw),
        Job::Armorer => Recruit::Both(Good::Hammer, Good::Tongs),
        Job::Forester | Job::IronFounder | Job::Minter | Job::Baker | Job::Miller | Job::PigBreeder => Recruit::Helper,
        Job::Hunter | Job::Brewer | Job::DonkeyBreeder | Job::Scout => Recruit::Never,
        job => job.info().recruit,
    }
}

/// Shares of the goods, 0 to 10, where they are not those of the second game.
pub const DISTRIBUTION: [(Good, BuildingType, u8); 14] = [
    (Good::Fish, BuildingType::GraniteMine, 2),
    (Good::Fish, BuildingType::CoalMine, 7),
    (Good::Fish, BuildingType::IronMine, 7),
    (Good::Fish, BuildingType::GoldMine, 10),
    (Good::Boards, BuildingType::Headquarters, 10),
    (Good::Boards, BuildingType::Shipyard, 1),
    (Good::Boards, BuildingType::Metalworks, 3),
    (Good::Iron, BuildingType::Metalworks, 7),
    (Good::Iron, BuildingType::Armory, 10),
    (Good::Coal, BuildingType::IronSmelter, 5),
    (Good::Coal, BuildingType::Mint, 10),
    (Good::Coal, BuildingType::Armory, 8),
    (Good::Grain, BuildingType::PigFarm, 10),
    (Good::Grain, BuildingType::Mill, 5),
];

/// Priorities of the tools: tongs, hammer, axe, saw, pick, shovel, (crucible), rod, scythe,
/// cleaver, (rolling pin, bow).
pub const TOOLS_DEFAULT: [u8; TOOLS] = [1, 10, 4, 5, 7, 2, 0, 2, 2, 1, 0, 0];

/// Recruits (three of ten new settlers become knights), the weakest attack first, and the other
/// military settings.
pub const MILITARY_DEFAULT: [u8; 8] = [3, 0, 4, 4, 1, 5, 8, 10];

/// The usual numbers, on top of those of the second game.
pub(crate) fn numbers(n: &mut Numbers) {
    use BuildingType as B;
    let costs: [(B, u8, u8); 23] = [
        (B::Fishery, 2, 0),
        (B::Woodcutter, 2, 0),
        (B::Shipyard, 3, 0),
        (B::Quarry, 2, 0),
        (B::Forester, 2, 0),
        (B::Barracks, 1, 1),
        (B::Mill, 3, 1),
        (B::CoalMine, 5, 0),
        (B::IronMine, 5, 0),
        (B::GoldMine, 5, 0),
        (B::GraniteMine, 4, 1),
        (B::Slaughterhouse, 2, 1),
        (B::Armory, 2, 1),
        (B::Bakery, 2, 1),
        (B::Farm, 4, 1),
        (B::PigFarm, 4, 1),
        (B::Mint, 4, 1),
        (B::Sawmill, 3, 2),
        (B::IronSmelter, 3, 2),
        (B::Watchtower, 2, 3),
        (B::Metalworks, 3, 3),
        (B::Storehouse, 4, 3),
        (B::Fortress, 5, 5),
    ];
    for (typ, boards, stones) in costs {
        let house = n.house_mut(typ);
        (house.boards, house.stones) = (boards, stones);
    }
    for (typ, troops, coins) in [(B::Barracks, 3, 2), (B::Watchtower, 6, 4), (B::Fortress, 12, 8)] {
        let house = n.house_mut(typ);
        *house = House { territory: REACH, troops, coins, ..*house };
    }
    n.house_mut(B::Headquarters).territory = REACH;
    // Pause and work.
    let times: [(B, u32, u32); 19] = [
        (B::Sawmill, 1, 474),
        (B::IronSmelter, 1, 1613),
        (B::Mint, 1, 1613),
        (B::Mill, 1, 754),
        (B::Bakery, 1, 454),
        (B::Slaughterhouse, 1, 307),
        (B::Armory, 1, 691),
        (B::Metalworks, 1, 922),
        (B::Shipyard, 20, 2000),
        (B::PigFarm, 1, 3 * 486),
        (B::GraniteMine, 71, 200),
        (B::CoalMine, 71, 200),
        (B::IronMine, 71, 200),
        (B::GoldMine, 71, 200),
        (B::Woodcutter, 80, 570),
        (B::Forester, 140, 64),
        (B::Quarry, 20, 307),
        (B::Fishery, 20, 300),
        (B::Farm, 100, 350),
    ];
    for (typ, pause, time) in times {
        let house = n.house_mut(typ);
        (house.pause, house.time) = (pause, time);
        if house.space > 0 {
            house.space = 8;
        }
    }
    // Neither the baker nor the pigs need water.
    for typ in [B::Bakery, B::PigFarm] {
        let water = typ.info().goods.iter().position(|&g| g == Good::Water);
        if let Some(i) = water {
            n.house_mut(typ).input[i] = 0;
        }
    }
    n.house_mut(B::Fishery).radius = 4;
    n.set_steps(51);
    // One fight is one throw of dice; it only looks like blows.
    n.set_ranks(3);
    n.recruit = [1, 1, 0];
    (n.attack_distance, n.attack_way) = (32, 64);
    n.military_distance = 2;
    // (and he walks to the next corner)
    n.builder_time = 108;
    n.planner_time = 77;
    (n.geologist_probes, n.geologist_radius, n.geologist_time) = (8, 4, 157);
}

// Goods and people at the start

/// Goods of the castle at the supply levels 0, 10, 20, 30 and 40.
#[rustfmt::skip]
const SUPPLIES: [(Good, [u32; 5]); 26] = [
    (Good::Fish, [0, 2, 3, 8, 30]), (Good::Ham, [0, 1, 2, 4, 10]), (Good::Meat, [0, 1, 2, 6, 30]),
    (Good::Grain, [0, 3, 10, 20, 50]), (Good::Flour, [0, 2, 3, 7, 10]), (Good::Bread, [0, 1, 1, 5, 30]),
    (Good::Wood, [0, 0, 0, 3, 10]), (Good::Boards, [7, 25, 40, 80, 200]), (Good::Boat, [0, 1, 2, 5, 10]),
    (Good::Stones, [2, 8, 20, 40, 100]), (Good::IronOre, [0, 4, 12, 20, 30]), (Good::Iron, [0, 3, 8, 40, 150]),
    (Good::Coal, [0, 8, 20, 50, 100]), (Good::Gold, [0, 2, 4, 8, 10]), (Good::Coins, [0, 1, 2, 4, 5]),
    (Good::Shovel, [1, 3, 5, 10, 20]), (Good::Hammer, [6, 12, 20, 30, 50]), (Good::RodAndLine, [1, 2, 3, 5, 10]),
    (Good::Cleaver, [0, 1, 1, 2, 5]), (Good::Scythe, [0, 1, 2, 4, 10]), (Good::Axe, [1, 2, 3, 6, 20]),
    (Good::Saw, [2, 3, 4, 6, 20]), (Good::PickAxe, [3, 4, 6, 12, 50]), (Good::Tongs, [0, 1, 2, 4, 10]),
    (Good::Sword, [10, 30, 60, 100, 200]), (Good::ShieldRomans, [10, 30, 60, 100, 200]),
];

/// The twenty settlers of a castle, one more who keeps the stores left out.
const PEOPLE: [(Job, u32); 11] = [
    (Job::Helper, 6),
    (Job::Private, 3),
    (Job::Metalworker, 1),
    (Job::Woodcutter, 1),
    (Job::Carpenter, 1),
    (Job::Stonemason, 1),
    (Job::Planner, 1),
    (Job::Builder, 1),
    (Job::Fisher, 1),
    (Job::Geologist, 2),
    (Job::Miner, 2),
];

/// What a castle begins with. Between two levels the original multiplies with a rounded tenth.
pub fn start(supplies: u8) -> Start {
    let mut start = Start::default();
    let level = u32::from(supplies.min(Level::MOST));
    let (row, rest) = ((level / 10) as usize, level % 10);
    for (good, steps) in SUPPLIES {
        let low = steps[row];
        let part = steps.get(row + 1).map_or(0, |high| (high - low) * rest * 6554);
        start.goods[good] = low + (part >> 16) + u32::from(part & 0xffff >= 0x8000);
    }
    // They have taken their tools and weapons from these goods.
    for (job, count) in PEOPLE {
        start.people[job] = count;
        let tools = match recruit(job) {
            Recruit::With(tool) => vec![tool],
            Recruit::Both(a, b) => vec![a, b],
            _ if job == Job::Private => vec![Good::Sword, Good::ShieldRomans],
            _ => Vec::new(),
        };
        for tool in tools {
            start.goods[tool] = start.goods[tool].saturating_sub(count);
        }
    }
    start
}

// Land

/// Houses that hold land do so this far.
const REACH: u32 = 8;

/// Points that make a node a party's whatever the others have.
pub(crate) const CERTAIN: u8 = 128;

/// Points a house gives its party `distance` nodes away.
pub(crate) fn influence(typ: BuildingType, distance: u32) -> u8 {
    use BuildingType as B;
    let points: [u8; 7] = match typ {
        B::Barracks | B::Guardhouse => [29, 18, 12, 7, 4, 2, 1],
        B::Watchtower => [30, 22, 15, 11, 8, 5, 3],
        _ => [31, 27, 23, 19, 14, 10, 6],
    };
    match distance {
        0 | 1 => CERTAIN,
        d => points.get(d as usize - 2).copied().unwrap_or(0),
    }
}

/// Times for a step by how much higher the next node is, from -4 to 4, in 51sts of a level one.
pub(crate) const STEEP_STEPS: [u32; 9] = [102, 90, 77, 64, 51, 64, 102, 154, 205];

// Growth and training

/// Frames between two throws of the dice for every knight.
const LESSON: u32 = 1200;
/// Chances of 65536 to reach the second to the fifth rank in a castle or store.
const LESSONS: [u32; 4] = [4000, 2000, 1000, 500];
/// Settlers of a world with 32 by 32 nodes; larger ones have room for as many more.
const CROWD: u32 = 500;

/// Up to how many pigs there is room for.
const PIGS: u8 = 8;

impl Player {
    pub fn is_first(&self) -> bool {
        self.first.is_some()
    }
}

impl State {
    /// Runs this player his town like in the first game?
    #[inline]
    pub fn is_first(&self, player: u8) -> bool {
        self.players[usize::from(player)].first.is_some()
    }

    /// The numbers that hold for a player.
    #[inline]
    pub fn book(&self, player: u8) -> &Numbers {
        if self.is_first(player) { &self.first_numbers } else { &self.numbers }
    }

    /// The numbers of the kind of building this one is, for its owner.
    #[inline]
    pub fn house(&self, building: ObjId) -> &House {
        self.book(self.node(building).player).house(self.building(building).typ)
    }

    /// The ground a building needs when this player builds it.
    pub fn needs(&self, player: u8, typ: BuildingType) -> Quality {
        if self.is_first(player) { needs(typ) } else { typ.info().needs }
    }

    /// Can this player have such a building at all?
    pub fn knows_building(&self, player: u8, typ: BuildingType) -> bool {
        if matches!(typ, BuildingType::Headquarters | BuildingType::Unused) {
            return false;
        }
        let known =
            if self.is_first(player) { BUILDINGS.contains(&typ) } else { self.settings.options.has_building(typ) };
        known && !self.player(player).forbidden.contains(&typ)
    }

    pub(crate) fn first_step(&mut self) {
        let now = self.events.now();
        if now.is_multiple_of(20) {
            self.check_task();
        }
        for player in 0..self.players.len() as u8 {
            let own = self.player(player);
            let Some(first) = own.first else { continue };
            if now == 0 {
                continue;
            }
            self.charts_step(player);
            let own = self.player(player);
            if own.defeated || own.warehouses.is_empty() {
                continue;
            }
            if now.is_multiple_of(first.level.pause()) {
                self.new_settler(player);
            }
            if now.is_multiple_of(LESSON) {
                self.train_knights(player);
            }
            if first.relief == now {
                self.regulate_all_troops(player);
            }
        }
    }

    /// The most settlers one party can have.
    pub fn crowd(&self) -> u32 {
        let parties = self.players.iter().filter(|p| p.is_used()).count().max(1) as u32;
        let cells = self.world.size().count() as u32;
        (cells / 1024 * CROWD / parties).max(100)
    }

    fn new_settler(&mut self, player: u8) {
        let all: u32 = Job::ALL.iter().map(|&j| self.player(player).stock.people[j]).sum();
        if all >= self.crowd() {
            return;
        }
        let warehouses = &self.player(player).warehouses;
        let fewest = warehouses.iter().copied().min_by_key(|&w| self.warehouse(w).people(Job::Helper));
        let Some(id) = fewest else { return };
        let none = self.warehouse(id).people(Job::Helper) == 0;
        self.warehouse_mut(id).change_people(Job::Helper, 1);
        self.player_mut(player).change_people(Job::Helper, 1);

        let share = u32::from(self.player(player).military_settings[0]) * 6554;
        let mut knight = false;
        if let Some(first) = &mut self.player_mut(player).first {
            let sum = u32::from(first.knights) + share;
            knight = sum > 0xffff;
            first.knights = sum as u16;
        }
        if knight && self.armed_helpers(id) > 0 {
            self.recruits_join(id, 1);
            return;
        }
        if none {
            // Roads and trades take turns, else a town full of new roads never finishes a house.
            if all % 2 == 0 {
                self.find_people_for_jobs(player, None);
                self.find_carrier_for_all_roads(player);
            } else {
                self.find_carrier_for_all_roads(player);
                self.find_people_for_jobs(player, None);
            }
        }
        self.send_if_ordered(id, crate::buildings::warehouse::Item::Job(Job::Helper));
    }

    /// Knights at once, as many as there are weapons and free settlers for.
    pub(crate) fn call_knights(&mut self, player: u8, count: u32) -> Result<(), Refused> {
        if !self.is_first(player) {
            return Err(Refused::Forbidden);
        }
        let mut left = count;
        for id in self.player(player).warehouses.clone() {
            let some = left.min(self.armed_helpers(id));
            if some > 0 {
                self.recruits_join(id, some);
                left -= some;
            }
        }
        if left == count { Err(Refused::NobodyFree) } else { Ok(()) }
    }

    /// How many knights this player could have at once.
    pub fn possible_knights(&self, player: u8) -> u32 {
        self.player(player).warehouses.iter().map(|&w| self.armed_helpers(w)).sum()
    }

    /// A lesson for everybody: in castles and stores knights learn well, in huts hardly.
    fn train_knights(&mut self, player: u8) {
        for id in self.player(player).warehouses.clone() {
            for rank in (0..LESSONS.len()).rev() {
                let jobs = [SOLDIERS[rank], SOLDIERS[rank + 1]];
                let count = self.warehouse(id).people(jobs[0]);
                let risen = (0..count).filter(|_| self.rng.rand(1 << 16) < LESSONS[rank]).count() as i32;
                if risen == 0 {
                    continue;
                }
                for (job, change) in [(jobs[0], -risen), (jobs[1], risen)] {
                    self.warehouse_mut(id).change_people(job, change);
                    self.player_mut(player).change_people(job, change);
                }
                self.refresh_reserve(id, rank + 1);
            }
        }
        for id in self.player(player).military.clone() {
            let slower = match self.building(id).typ {
                BuildingType::Fortress => 2,
                BuildingType::Watchtower => 4,
                _ => 16,
            };
            let troops = self.military(id).troops.clone();
            for knight in troops {
                // (one who has risen may have sent this one home)
                if !self.exists(id) || !self.military(id).troops.contains(&knight) {
                    continue;
                }
                let rank = self.soldier_rank(knight);
                if rank < LESSONS.len() && self.rng.rand(1 << 16) < LESSONS[rank] / slower {
                    self.promote_in_house(id, knight);
                }
            }
        }
    }

    // Fights

    /// How bravely a party's knights fight away from home, in percent: a quarter, and more
    /// with its share of all gold that lies in stores and military houses.
    pub fn morale(&self, player: u8) -> u32 {
        let all: u64 = (0..self.players.len() as u8).map(|p| u64::from(self.gold_of(p))).sum();
        // Whoever has as much as everybody else is as brave among many as among four, the most
        // that game had.
        let parties = self.players.iter().filter(|p| p.is_used() && !p.defeated).count().max(4) as u64;
        let share = |own: u32| (250 * u64::from(own) * parties / all).min(1000) as u32;
        let gold = if all == 0 { 100 } else { 25 + share(self.gold_of(player)) };
        // A castle taken gives them heart, the loss of the own one frightens them.
        let castles = self.player(player).first.map_or(0, |f| i32::from(f.castles));
        gold.saturating_add_signed(25 * castles).max(1)
    }

    /// Somebody of the first game has taken a castle, or lost his.
    pub(crate) fn castle_falls(&mut self, winner: u8, loser: u8) {
        for (player, change) in [(winner, 1), (loser, -1)] {
            if let Some(first) = &mut self.player_mut(player).first {
                first.castles = first.castles.saturating_add(change);
            }
        }
    }

    // What the player sets

    /// The order in which goods are carried, or (`stores`) in which they leave a store that is emptied.
    pub(crate) fn set_goods_order(&mut self, player: u8, order: &[Good], stores: bool) -> Result<(), Refused> {
        let own = self.player_mut(player);
        let Some(first) = own.first.as_mut() else { return Err(Refused::Forbidden) };
        if !is_order(order) {
            return Err(Refused::Value);
        }
        let mut goods = TRANSPORT_ORDER;
        goods.copy_from_slice(order);
        if stores {
            first.evacuation = goods;
        } else {
            own.transport = places(&goods);
        }
        Ok(())
    }

    /// The goods in the order in which they are carried.
    pub fn transport_order(&self, player: u8) -> [Good; GOODS] {
        let places = &self.player(player).transport;
        let mut order = TRANSPORT_ORDER;
        order.sort_by_key(|&g| places[g]);
        order
    }

    pub(crate) fn set_garrisons(&mut self, player: u8, steps: [[u8; 2]; 4], castle: u8) -> Result<(), Refused> {
        let Some(first) = self.player_mut(player).first.as_mut() else { return Err(Refused::Forbidden) };
        if steps.iter().any(|&[most, least]| most > 4 || least > most) || !(1..=99).contains(&castle) {
            return Err(Refused::Value);
        }
        first.garrisons = steps;
        first.castle_knights = castle;
        self.regulate_all_troops(player);
        Ok(())
    }

    /// Knights go home to learn, and after a while better ones take their places.
    pub(crate) fn relieve_knights(&mut self, player: u8) -> Result<(), Refused> {
        let until = self.events.now() + RELIEF;
        let Some(first) = self.player_mut(player).first.as_mut() else { return Err(Refused::Forbidden) };
        first.relief = until;
        self.regulate_all_troops(player);
        Ok(())
    }

    /// Most and least knights in a house of the first game.
    pub(crate) fn garrison(&self, id: ObjId) -> Option<[u32; 2]> {
        let first = self.player(self.node(id).player).first?;
        let kind = match self.building(id).typ {
            BuildingType::Fortress => 2,
            BuildingType::Watchtower => 1,
            _ => 0,
        };
        let [most, least] = first.garrisons[self.military(id).border as usize];
        let count = |step: u8| u32::from(GARRISON[kind][usize::from(step.min(4))]);
        let most = if self.events.now() < first.relief { 1 } else { count(most) };
        Some([most, count(least)])
    }

    /// The deposit of a node of the first game's land goes to the next one on the right when a
    /// flag or a house is put there.
    pub(crate) fn deposit_moves(&mut self, p: Pt) {
        if !self.world.land.steep() {
            return;
        }
        let here = self.world.land.resource(p);
        if here.amount == 0 || here.kind == ResourceKind::Fish {
            return;
        }
        let right = self.world.next(p, Dir::E);
        let there = self.world.land.resource(right);
        if there.amount == 0 {
            self.world.land.set_resource(right, here);
        } else if there.kind == here.kind {
            let amount = (there.amount + here.amount).min(31);
            self.world.land.set_resource(right, Resource { kind: here.kind, amount });
        }
        self.world.land.set_resource(p, Resource::NOTHING);
    }

    fn gold_of(&self, player: u8) -> u32 {
        let own = self.player(player);
        let stored: u32 = own.warehouses.iter().map(|&w| self.warehouse(w).goods(Good::Coins)).sum();
        let guarded: u32 = own.military.iter().map(|&b| u32::from(self.military(b).coins)).sum();
        stored + guarded
    }

    /// Who will lose a fight with a knight of the first game. Soldiers of the second game
    /// decide it blow by blow.
    pub(crate) fn doom(&mut self, fighters: [ObjId; 2]) -> Option<u8> {
        let players = fighters.map(|f| self.fig(f).player);
        if !players.iter().any(|&p| self.is_first(p)) {
            return None;
        }
        let owner = self.world.owner(self.pos(fighters[0]));
        let strength: [u32; 2] = std::array::from_fn(|i| {
            let home = owner == players[i] + 1 || !self.is_first(players[i]);
            (if home { 100 } else { self.morale(players[i]) }) << self.soldier_rank(fighters[i])
        });
        let first_wins = self.rng.rand(strength[0] + strength[1]) < strength[0];
        Some(u8::from(first_wins))
    }

    // The castle

    /// Has this player still to choose the place of his castle?
    pub fn wants_castle(&self, player: u8) -> bool {
        let own = self.player(player);
        own.is_first() && own.is_used() && !own.defeated && own.hq.is_none() && own.warehouses.is_empty()
    }

    pub fn castle_possible(&self, p: Pt) -> bool {
        self.world.owner(p) == 0
            && self.calc_quality(p) >= Quality::Castle
            && self.blocking(self.world.next(p, Dir::SE)) == Blocking::None
    }

    pub fn place_castle(&mut self, player: u8, p: Pt) -> Result<(), Refused> {
        if !self.wants_castle(player) {
            return Err(Refused::Exists);
        }
        if !self.castle_possible(p) {
            return Err(Refused::Place);
        }
        if self.object_at(p).is_some() {
            self.destroy_at(p);
        }
        let height = self.levelled_height(p);
        for q in std::iter::once(p).chain(Dir::ALL.map(|d| self.world.next(p, d))) {
            self.change_height(q, height);
        }
        self.new_headquarters(p, player, self.settings.start_wares);
        self.update_quality_around(p);
        self.note(Note::NodeChanged { at: p });
        Ok(())
    }

    /// The height of the ground under a new large house. The second game takes the height of
    /// its flag, Return to the Roots that of its middle; where land is steep the first one
    /// takes the mean, but nothing around may become too steep.
    pub(crate) fn levelled_height(&self, p: Pt) -> u8 {
        let world = &self.world;
        let own = world.height(p);
        if !world.land.steep() {
            return match self.world_pace() {
                Pace::Roots => own,
                Pace::Original => world.height(world.next(p, Dir::SE)),
            };
        }
        let sum: u32 = world.size().neighbours(p).iter().map(|&n| u32::from(world.height(n))).sum();
        let mean = (sum + 2 * u32::from(own)) / 8;
        let ring = (0..12).map(|i| world.height(world.size().neighbour2(p, i)));
        let (low, high) = ring.fold((u8::MAX, 0), |(low, high), h| (low.min(h), high.max(h)));
        let least = u32::from(high.saturating_sub(4)).max(1);
        mean.clamp(least, u32::from(low.saturating_add(4)).max(least)) as u8
    }

    /// What the ground of the first game allows where nothing stands in the way: `large`
    /// means that all six triangles are the even kind of grass.
    pub(crate) fn steep_quality(&self, p: Pt, large: bool) -> Quality {
        let size = self.world.size();
        let gives_way = |b: Blocking| matches!(b, Blocking::None | Blocking::Flag | Blocking::Tree);
        if !large || !size.neighbours(p).iter().all(|&n| gives_way(self.blocking(n))) {
            return Quality::Hut;
        }
        let ring = || (0..12).map(|i| size.neighbour2(p, i));
        let heights = || ring().map(|q| self.world.height(q));
        let uneven = heights().max().unwrap_or(0) - heights().min().unwrap_or(0) >= 9;
        if uneven || ring().any(|q| self.large_house_at(q)) { Quality::Hut } else { Quality::Castle }
    }

    fn large_house_at(&self, p: Pt) -> bool {
        let typ = self.object_at(p).and_then(|id| match &self.get(id).kind {
            Kind::Building(b) => Some(b.typ),
            Kind::Site(s) => Some(s.typ),
            _ => None,
        });
        typ.is_some_and(|t| !matches!(needs(t), Quality::Hut | Quality::Mine))
    }

    // Work

    /// A mine of the first game: up to four attempts at one of the nearest 32 nodes each.
    /// Gives the number of attempts and whether the last one found something.
    pub(crate) fn dig_by_chance(&mut self, building: ObjId, kind: ResourceKind) -> (u32, bool) {
        let at = self.pos(building);
        let mut near: Vec<Pt> = std::iter::once(at).chain(self.world.size().around(at, 3)).collect();
        near.truncate(32);
        for attempt in 1..=4 {
            let p = near[self.rng.rand(near.len() as u32) as usize];
            let free = !matches!(self.blocking(p), Blocking::Flag | Blocking::Building) || p == at;
            if free && self.world.land.resource(p).has(kind) {
                self.world.reduce_resource(p);
                return (attempt, true);
            }
        }
        (4, false)
    }

    /// Three rounds in the pig farm. Is there one to bring out?
    pub(crate) fn pigs_breed(&mut self, pigs: u8) -> (u8, bool) {
        let mut pigs = pigs.max(1);
        for _ in 0..3 {
            if pigs < PIGS && self.rng.rand(1 << 16) < 4000 + 2000 * u32::from(pigs) {
                pigs += 1;
            }
        }
        let leaves = pigs >= PIGS || pigs > 3 && self.rng.rand(20) < u32::from(pigs);
        (pigs - u8::from(leaves), leaves)
    }
}
