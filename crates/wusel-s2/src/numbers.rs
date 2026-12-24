// SPDX-License-Identifier: GPL-3.0-or-later

//! The numbers people can change: what a building costs, how long a miner digs, how much a
//! general endures.
//!
//! A match has one table of them, [`State::numbers`](crate::State::numbers), and the rules
//! read nothing else. It begins with the usual numbers of the game and takes the match's
//! [`Changes`]; a saved game keeps only those. [`walk`] goes over all numbers once, always in
//! the same order: [`stats`] uses it to list them, [`Numbers::new`] to change them, so a
//! number cannot be in the list without taking effect.
//!
//! What is usual depends on the [`Pace`] of the match: that of the original game, or that of
//! Return to the Roots. A match keeps the one it began with.
//!
//! The four nations of the game have the same numbers, so no [`Stat`] has a tribe. What the
//! rules offer as an option ([`crate::settings::Options`]), such as the radius of the
//! foresters or the speed of ships, is not repeated here.

use crate::buildings::warehouse::start_stock;
use crate::data::{
    BUILDINGS, BuildingType, Class, FRAME_MS, GOODS, Good, HIT_POINTS, JOBS, Job, Product, RANKS, SIGHT_EXPLORATION_SHIP,
    SIGHT_LOOKOUT_TOWER, SIGHT_MILITARY, SIGHT_SCOUT, SIGHT_SHIP, SIGHT_SOLDIER, SOLDIERS, TROOPS,
};
use crate::figures::STEP_FRAMES;
use crate::nature::{FALLEN, FALLING};
use crate::settings::{FirstPace, Pace, StartWares};
use crate::table::Table;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use wusel_stats::{Changes, Stat, Subject, Unit};

/// The numbers of one type of building. What it has no use for stays at zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct House {
    pub boards: u8,
    pub stones: u8,
    /// Room for each of the goods it uses.
    pub space: u8,
    /// Pieces of each of these goods for one step of work, in the order of `info().goods`.
    /// Mines take only one kind at a time and have the same number for all.
    pub input: [u8; 3],
    /// Pieces a worker brings out after one step of work.
    pub output: u8,
    /// Frames of the pause before the work, and of the work. With [`Pace::Original`] the pause
    /// of those who work outside begins as they leave the house, not when they are back.
    pub pause: u32,
    pub time: u32,
    /// How far around the house somebody works or digs.
    pub radius: u32,
    /// The land it holds reaches this far.
    pub territory: u32,
    pub troops: u32,
    /// Room for coins, and for armour.
    pub coins: u32,
}

/// The numbers of soldiers by rank.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Rank {
    pub health: u8,
    /// Percent of the usual sides of his die.
    pub strength: u32,
    /// Hit points a blow takes.
    pub damage: u8,
}

/// Goods and people a headquarters begins with.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Start {
    pub goods: Table<u32, GOODS>,
    pub people: Table<u32, JOBS>,
}

/// All numbers of a match. Times are game frames, distances nodes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Numbers {
    /// Those of the [first game](crate::first), with its own usual values.
    first: Option<FirstPace>,
    pace: Pace,
    changes: Changes,
    houses: [House; BUILDINGS],
    ranks: [Rank; RANKS],
    /// Frames for one step by job.
    steps: [u32; JOBS],
    /// By [`StartWares`].
    start: Box<[Start; 4]>,

    /// What a private costs: swords, shields, beer.
    pub recruit: [u32; 3],
    pub recruit_pause: u32,
    pub promotion_pause: u32,
    /// 0: at once.
    pub healing_pause: u32,
    /// Soldiers on a mission.
    pub soldier_sight: u32,
    pub attack_distance: u32,
    /// Longest way to an enemy; follows the distance.
    pub attack_way: u32,
    /// Buildings that hold land see this much farther than it reaches.
    pub border_sight: u32,
    /// No second building that holds land this close to another one.
    pub military_distance: u32,

    pub catapult_range: u32,
    /// Percent.
    pub catapult_chance: u32,
    /// Soldiers a stone kills.
    pub catapult_damage: u32,
    pub lookout_sight: u32,
    /// Percent, without the part for the amount of fish.
    pub fishery_chance: u32,
    pub pile_time: u32,

    pub helpers_limit: u32,
    pub helpers_pause: u32,
    /// Frames for one stroke of the builder's hammer.
    pub builder_time: u32,
    pub planner_time: u32,
    pub geologist_probes: u32,
    pub geologist_radius: u32,
    pub geologist_time: u32,
    pub scout_way: u32,
    pub scout_radius: u32,
    pub scout_sight: u32,

    /// Steps of work until a ship swims.
    pub ship_steps: u8,
    pub ship_work: u32,
    /// Goods and people a ship holds.
    pub ship_load: u32,
    pub ship_loading: u32,
    pub ship_sight: u32,
    pub exploration_sight: u32,
    pub exploration_way: u32,
    pub exploration_pause: u32,

    pub tree_growth: u32,
    pub crop_growth: u32,
    /// How long corn stays ripe; 0 for ever.
    pub ripe_time: u32,
    pub animal_pause: u32,
}

impl Default for Numbers {
    fn default() -> Self {
        Self::usual(Pace::default())
    }
}

/// Only the changes are kept; a later version knows the rest itself. The pace is in the
/// settings of the match, see [`Numbers::at_pace`].
impl Serialize for Numbers {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        (self.first.is_some(), &self.changes).serialize(s)
    }
}

impl<'de> Deserialize<'de> for Numbers {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let (first, changes) = Deserialize::deserialize(d)?;
        Ok(if first { Self::first(FirstPace::default(), changes) } else { Self::new(Pace::default(), changes) })
    }
}

impl Numbers {
    /// The usual numbers with these changes.
    pub fn new(pace: Pace, changes: Changes) -> Self {
        Self::usual(pace).changed(changes)
    }

    /// The same changes on top of the usual numbers of another pace: the one that these numbers belong to.
    pub(crate) fn at_pace(self, pace: Pace, first: FirstPace) -> Self {
        match self.first {
            Some(now) if now != first => Self::first(first, self.changes),
            None if self.pace != pace => Self::new(pace, self.changes),
            _ => self,
        }
    }

    /// The usual numbers of the first game with these changes.
    pub fn first(pace: FirstPace, changes: Changes) -> Self {
        Self::usual_first(pace).changed(changes)
    }

    fn changed(mut self, changes: Changes) -> Self {
        if !changes.is_empty() {
            walk(&mut self, &mut |stat| changes.value(stat));
            self.settle();
            self.changes = changes;
        }
        self
    }

    fn usual_first(pace: FirstPace) -> Self {
        let mut numbers = Self { first: Some(pace), ..Self::usual(Pace::Roots) };
        crate::first::numbers(&mut numbers, pace);
        numbers
    }

    pub(crate) fn house_mut(&mut self, typ: BuildingType) -> &mut House {
        &mut self.houses[typ as usize]
    }

    /// Frames of a step, the same for everybody.
    pub(crate) fn set_steps(&mut self, frames: u32) {
        self.steps = [frames; JOBS];
    }

    /// Every rank endures the same.
    pub(crate) fn set_ranks(&mut self, health: u8) {
        self.ranks = [Rank { health, strength: 100, damage: 1 }; RANKS];
    }

    /// Whose rules go with these numbers.
    #[inline]
    pub fn pace(&self) -> Pace {
        self.pace
    }

    /// Are these the numbers of the first game at its original's pace?
    #[inline]
    pub(crate) fn as_first_original(&self) -> bool {
        self.first == Some(FirstPace::Original)
    }

    /// What was changed, unknown names included.
    pub fn changes(&self) -> &Changes {
        &self.changes
    }

    #[inline]
    pub fn house(&self, typ: BuildingType) -> &House {
        &self.houses[typ as usize]
    }

    /// `rank` as in [`Job::rank`].
    #[inline]
    pub fn rank(&self, rank: usize) -> &Rank {
        &self.ranks[rank]
    }

    /// Frames somebody needs for a step.
    #[inline]
    pub fn step(&self, job: Job) -> u32 {
        self.steps[job as usize]
    }

    pub fn start(&self, wares: StartWares) -> &Start {
        &self.start[wares as usize]
    }

    fn usual(pace: Pace) -> Self {
        let mut numbers = Self::usual_of_the_roots();
        if pace == Pace::Original {
            numbers.pace = pace;
            crate::pace::numbers(&mut numbers);
        }
        numbers
    }

    fn usual_of_the_roots() -> Self {
        let mut houses = [House::default(); BUILDINGS];
        for typ in BuildingType::ALL {
            let (info, house) = (typ.info(), &mut houses[typ as usize]);
            house.boards = info.boards;
            house.stones = info.stones;
            house.space = info.space;
            for input in &mut house.input[..info.goods.len()] {
                *input = 1;
            }
            house.territory = typ.military_radius();
            match typ.class() {
                Class::Warehouse => {}
                Class::Military => {
                    let size = typ.size();
                    house.troops = TROOPS[size];
                    house.coins = info.space.into();
                }
                Class::Usual => {
                    let job = info.job.map(Job::info);
                    house.output = u8::from(matches!(info.product, Product::Good(_)));
                    house.pause = job.map_or(0, |j| j.wait1);
                    house.time = job.map_or(0, |j| j.work);
                }
            }
            house.radius = match typ {
                BuildingType::Charburner => 3,
                BuildingType::Farm | BuildingType::Vineyard | BuildingType::Well => 2,
                BuildingType::Fishery => 7,
                BuildingType::Hunter | BuildingType::Skinner => 19,
                BuildingType::Shipyard => 8,
                typ if typ.is_mine() => 2,
                _ => 0,
            };
        }
        // Not the times of every helper.
        houses[BuildingType::Catapult as usize].pause = 1300;
        // To take the animal out.
        houses[BuildingType::Hunter as usize].time = 80;

        let wares = [StartWares::VeryLow, StartWares::Low, StartWares::Normal, StartWares::Alot];
        let start = wares.map(|wares| {
            let mut start = Start::default();
            let (goods, people) = start_stock(wares);
            for &(good, count) in goods {
                start.goods[good] = count;
            }
            for &(job, count) in people {
                start.people[job] = count;
            }
            start
        });

        Self {
            first: None,
            pace: Pace::Roots,
            changes: Changes::default(),
            houses,
            ranks: HIT_POINTS.map(|health| Rank { health, strength: 100, damage: 1 }),
            steps: [STEP_FRAMES; JOBS],
            start: Box::new(start),
            recruit: [1; 3],
            recruit_pause: 200,
            promotion_pause: 100,
            healing_pause: 500,
            soldier_sight: SIGHT_SOLDIER,
            attack_distance: 21,
            attack_way: 40,
            border_sight: SIGHT_MILITARY,
            military_distance: 4,
            catapult_range: 13,
            catapult_chance: 70,
            catapult_damage: 1,
            lookout_sight: SIGHT_LOOKOUT_TOWER,
            fishery_chance: 40,
            pile_time: 3000,
            helpers_limit: 100,
            helpers_pause: 150,
            builder_time: 40,
            planner_time: Job::Planner.info().work,
            geologist_probes: 15,
            geologist_radius: 10,
            geologist_time: 100,
            scout_way: 80,
            scout_radius: 16,
            scout_sight: SIGHT_SCOUT,
            ship_steps: 10,
            ship_work: 70,
            ship_load: 40,
            ship_loading: 200,
            ship_sight: SIGHT_SHIP,
            exploration_sight: SIGHT_EXPLORATION_SHIP,
            exploration_way: 100,
            exploration_pause: 300,
            tree_growth: 835,
            crop_growth: 1100,
            ripe_time: 3000,
            animal_pause: 6000,
        }
    }

    /// Numbers that would not go together.
    fn settle(&mut self) {
        for house in &mut self.houses {
            // The store holds what one step of work needs.
            house.space = house.space.max(house.input.into_iter().max().unwrap_or(0));
        }
        self.attack_way = self.attack_way.max(2 * self.attack_distance);
    }
}

/// The list of all numbers with their usual values at this pace.
pub fn stats(pace: Pace) -> Vec<Stat> {
    list(Numbers::usual(pace), |_| true)
}

/// The same for the [first game](crate::first): what it has.
pub fn first_stats(pace: FirstPace) -> Vec<Stat> {
    use crate::first::{BUILDINGS, TRANSPORT_ORDER};
    let buildings = BuildingType::ALL.into_iter().filter(|t| !BUILDINGS.contains(t)).map(|t| format!("{t:?}"));
    let goods = Good::ALL.into_iter().filter(|g| !TRANSPORT_ORDER.contains(g)).map(|g| format!("{g:?}"));
    // (people have the names of their buildings, or are these)
    let jobs = [Job::Brewer, Job::Scout, Job::PackDonkey].into_iter().chain(ADDED_JOBS).map(|j| format!("{j:?}"));
    let unknown: Vec<String> = buildings.chain(goods).chain(jobs).chain([SHIP.into()]).collect();
    // (there corn has stages until the end and no time to stay ripe)
    let gone = |stat: &Stat| pace == FirstPace::Original && stat.name == "crops.time";
    list(Numbers::usual_first(pace), |stat| !unknown.contains(&stat.of) && !gone(stat))
}

fn list(mut numbers: Numbers, wanted: impl Fn(&Stat) -> bool) -> Vec<Stat> {
    let mut list = Vec::new();
    walk(&mut numbers, &mut |stat| {
        if wanted(stat) {
            list.push(stat.clone());
        }
        stat.original
    });
    list
}

// The words of the names. For ever: changes that people keep name them.

fn building_word(typ: BuildingType) -> &'static str {
    use BuildingType as B;
    match typ {
        B::Headquarters => "headquarters",
        B::Barracks => "barracks",
        B::Guardhouse => "guardhouse",
        B::Skinner => "skinner",
        B::Watchtower => "watchtower",
        B::Vineyard => "vineyard",
        B::Winery => "winery",
        B::Temple => "temple",
        B::Tannery => "tannery",
        B::Fortress => "fortress",
        B::GraniteMine => "granitemine",
        B::CoalMine => "coalmine",
        B::IronMine => "ironmine",
        B::GoldMine => "goldmine",
        B::LookoutTower => "lookouttower",
        B::LeatherWorks => "leatherworks",
        B::Catapult => "catapult",
        B::Woodcutter => "woodcutter",
        B::Fishery => "fishery",
        B::Quarry => "quarry",
        B::Forester => "forester",
        B::Slaughterhouse => "slaughterhouse",
        B::Hunter => "hunter",
        B::Brewery => "brewery",
        B::Armory => "armory",
        B::Metalworks => "metalworks",
        B::IronSmelter => "ironsmelter",
        B::Charburner => "charburner",
        B::PigFarm => "pigfarm",
        B::Storehouse => "storehouse",
        B::Unused => "",
        B::Mill => "mill",
        B::Bakery => "bakery",
        B::Sawmill => "sawmill",
        B::Mint => "mint",
        B::Well => "well",
        B::Shipyard => "shipyard",
        B::Farm => "farm",
        B::DonkeyBreeder => "donkeybreeder",
        B::HarborBuilding => "harbor",
    }
}

/// What the names of its numbers begin with.
pub fn good_word(good: Good) -> &'static str {
    use Good as G;
    match good {
        G::Beer => "beer",
        G::Tongs => "tongs",
        G::Hammer => "hammer",
        G::Axe => "axe",
        G::Saw => "saw",
        G::PickAxe => "pickaxe",
        G::Shovel => "shovel",
        G::Crucible => "crucible",
        G::RodAndLine => "rodandline",
        G::Scythe => "scythe",
        G::WaterEmpty => "bucket",
        G::Water => "water",
        G::Cleaver => "cleaver",
        G::RollingPin => "rollingpin",
        G::Bow => "bow",
        G::Boat => "boat",
        G::Sword => "sword",
        G::Iron => "iron",
        G::Flour => "flour",
        G::Fish => "fish",
        G::Bread => "bread",
        G::ShieldRomans | G::ShieldVikings | G::ShieldAfricans | G::ShieldJapanese => "shield",
        G::Wood => "wood",
        G::Boards => "boards",
        G::Stones => "stone",
        G::Grain => "grain",
        G::Coins => "coins",
        G::Gold => "gold",
        G::IronOre => "ironore",
        G::Coal => "coal",
        G::Meat => "meat",
        G::Ham => "ham",
        G::Grapes => "grapes",
        G::Wine => "wine",
        G::Skins => "skins",
        G::Leather => "leather",
        G::Armor => "armor",
    }
}

fn job_word(job: Job) -> &'static str {
    use Job as J;
    match job {
        J::Helper => "helper",
        J::Woodcutter => "woodcutter",
        J::Fisher => "fisher",
        J::Forester => "forester",
        J::Carpenter => "carpenter",
        J::Stonemason => "stonemason",
        J::Hunter => "hunter",
        J::Farmer => "farmer",
        J::Miller => "miller",
        J::Baker => "baker",
        J::Butcher => "butcher",
        J::Miner => "miner",
        J::Brewer => "brewer",
        J::PigBreeder => "pigbreeder",
        J::DonkeyBreeder => "donkeybreeder",
        J::IronFounder => "ironfounder",
        J::Minter => "minter",
        J::Metalworker => "metalworker",
        J::Armorer => "armorer",
        J::Builder => "builder",
        J::Planner => "planner",
        J::Private => "private",
        J::PrivateFirstClass => "privatefirstclass",
        J::Sergeant => "sergeant",
        J::Officer => "officer",
        J::General => "general",
        J::Geologist => "geologist",
        J::Shipwright => "shipwright",
        J::Scout => "scout",
        J::PackDonkey => "packdonkey",
        J::BoatCarrier => "boatcarrier",
        J::CharBurner => "charburner",
        J::Winegrower => "winegrower",
        J::Vintner => "vintner",
        J::TempleServant => "templeservant",
        J::Skinner => "skinner",
        J::Tanner => "tanner",
        J::LeatherWorker => "leatherworker",
    }
}

/// [`Stat::of`] of the numbers of ships.
pub const SHIP: &str = "Ship";

type Ask<'a> = dyn FnMut(&Stat) -> i32 + 'a;

/// Whose number it is.
struct Whose {
    subject: Subject,
    word: &'static str,
    of: String,
}

impl Whose {
    fn building(typ: BuildingType) -> Self {
        Self { subject: Subject::Building, word: building_word(typ), of: format!("{typ:?}") }
    }

    fn job(job: Job) -> Self {
        Self { subject: Subject::Unit, word: job_word(job), of: format!("{job:?}") }
    }

    fn good(good: Good) -> Self {
        Self { subject: Subject::Good, word: good_word(good), of: format!("{good:?}") }
    }

    fn ship() -> Self {
        Self { subject: Subject::Unit, word: "ship", of: SHIP.into() }
    }

    /// The whole game's: the number's name is its field.
    fn general() -> Self {
        Self { subject: Subject::General, word: "", of: String::new() }
    }
}

struct Walk<'a> {
    ask: &'a mut Ask<'a>,
}

impl Walk<'_> {
    fn ask(&mut self, whose: &Whose, field: &str, unit: Unit, original: u32, (min, max): (u32, u32)) -> u32 {
        let name = if whose.word.is_empty() { field.to_owned() } else { format!("{}.{field}", whose.word) };
        let stat = Stat {
            name,
            old: &[],
            subject: whose.subject,
            of: whose.of.clone(),
            field: field.to_owned(),
            tribe: None,
            unit,
            original: original as i32,
            min: min as i32,
            max: max as i32,
        };
        (self.ask)(&stat).clamp(stat.min, stat.max) as u32
    }

    fn pieces(&mut self, whose: &Whose, field: &str, value: &mut u32, limits: (u32, u32)) {
        *value = self.ask(whose, field, Unit::Pieces, *value, limits);
    }

    fn small(&mut self, whose: &Whose, field: &str, unit: Unit, value: &mut u8, (min, max): (u8, u8)) {
        *value = self.ask(whose, field, unit, (*value).into(), (min.into(), max.into())) as u8;
    }

    fn fields(&mut self, whose: &Whose, field: &str, value: &mut u32, limits: (u32, u32)) {
        *value = self.ask(whose, field, Unit::Fields, *value, limits);
    }

    fn percent(&mut self, whose: &Whose, field: &str, value: &mut u32, limits: (u32, u32)) {
        *value = self.ask(whose, field, Unit::Percent, *value, limits);
    }

    /// The list has milliseconds, value and limits are frames.
    fn frames(&mut self, whose: &Whose, field: &str, value: &mut u32, (min, max): (u32, u32)) {
        let ms = self.ask(whose, field, Unit::Milliseconds, *value * FRAME_MS, (min * FRAME_MS, max * FRAME_MS));
        *value = ((ms + FRAME_MS / 2) / FRAME_MS).clamp(min, max);
    }
}

/// The longest time that can be set.
const LONG: u32 = 20_000;

fn walk(n: &mut Numbers, ask: &mut Ask) {
    let mut walk = Walk { ask };
    let w = &mut walk;
    for typ in BuildingType::ALL {
        if typ != BuildingType::Unused {
            building(w, n, typ);
        }
    }
    for job in Job::ALL {
        person(w, n, job);
    }
    ships(w, n);
    start(w, n);
    general(w, n);
}

fn building(w: &mut Walk, n: &mut Numbers, typ: BuildingType) {
    let whose = Whose::building(typ);
    let (info, house) = (typ.info(), &mut n.houses[typ as usize]);
    if typ != BuildingType::Headquarters {
        // Something has to be built; the strokes of the hammer are counted up to 255.
        w.small(&whose, "cost.boards", Unit::Pieces, &mut house.boards, (1, 15));
        w.small(&whose, "cost.stone", Unit::Pieces, &mut house.stones, (0, 15));
    }
    if house.territory > 0 {
        // The search for neighbours sees 60 nodes; two of these have to fit in.
        w.fields(&whose, "territory", &mut house.territory, (3, 24));
    }
    match typ.class() {
        Class::Warehouse => return,
        Class::Military => {
            w.pieces(&whose, "garrison", &mut house.troops, (1, 20));
            w.pieces(&whose, "coins", &mut house.coins, (1, 20));
            return;
        }
        Class::Usual => {}
    }
    if !info.goods.is_empty() {
        w.small(&whose, "store", Unit::Pieces, &mut house.space, (1, 20));
        if info.one_of_each {
            for (&good, input) in info.goods.iter().zip(&mut house.input) {
                w.small(&whose, &format!("input.{}", good_word(good)), Unit::Pieces, input, (0, 8));
            }
        } else {
            w.small(&whose, "input.food", Unit::Pieces, &mut house.input[0], (0, 8));
            house.input = [house.input[0]; 3];
        }
    }
    if house.output > 0 {
        w.small(&whose, "output", Unit::Pieces, &mut house.output, (1, 8));
    }
    if typ == BuildingType::LookoutTower {
        w.fields(&whose, "sight", &mut n.lookout_sight, (3, 40));
        return;
    }
    if house.pause > 0 {
        w.frames(&whose, "pause", &mut house.pause, (1, LONG));
    }
    if house.time > 0 && typ != BuildingType::Catapult {
        // A tree has to be down before the woodcutter goes and another one looks for work.
        let least = if typ == BuildingType::Woodcutter { FALLING + FALLEN + 1 } else { 1 };
        w.frames(&whose, "time", &mut house.time, (least, LONG));
    }
    if house.radius > 0 {
        let most = if typ.is_mine() || typ == BuildingType::Well { 10 } else { 30 };
        w.fields(&whose, "radius", &mut house.radius, (1, most));
    }
    match typ {
        BuildingType::Catapult => {
            w.fields(&whose, "range", &mut n.catapult_range, (1, 40));
            w.percent(&whose, "chance", &mut n.catapult_chance, (0, 100));
            w.pieces(&whose, "damage", &mut n.catapult_damage, (1, 20));
        }
        BuildingType::Fishery => w.percent(&whose, "chance", &mut n.fishery_chance, (0, 100)),
        BuildingType::Charburner => w.frames(&whose, "pile.time", &mut n.pile_time, (1, LONG)),
        _ => {}
    }
}

fn person(w: &mut Walk, n: &mut Numbers, job: Job) {
    let whose = Whose::job(job);
    w.frames(&whose, "step", &mut n.steps[job as usize], (2, 100));
    if let Some(rank) = job.rank() {
        let rank = &mut n.ranks[rank];
        w.small(&whose, "health", Unit::Points, &mut rank.health, (1, 200));
        w.percent(&whose, "strength", &mut rank.strength, (10, 1000));
        w.small(&whose, "damage", Unit::Points, &mut rank.damage, (1, 200));
    }
    match job {
        Job::Private => {
            debug_assert_eq!(job, SOLDIERS[0]);
            let [swords, shields, beer] = &mut n.recruit;
            w.pieces(&whose, "cost.swords", swords, (0, 10));
            w.pieces(&whose, "cost.shields", shields, (0, 10));
            w.pieces(&whose, "cost.beer", beer, (0, 10));
            w.frames(&whose, "pause", &mut n.recruit_pause, (1, LONG));
        }
        Job::Builder => w.frames(&whose, "time", &mut n.builder_time, (1, 1000)),
        Job::Planner => w.frames(&whose, "time", &mut n.planner_time, (1, 5000)),
        Job::Geologist => {
            w.pieces(&whose, "probes", &mut n.geologist_probes, (1, 100));
            w.fields(&whose, "radius", &mut n.geologist_radius, (2, 25));
            w.frames(&whose, "time", &mut n.geologist_time, (1, 5000));
        }
        Job::Scout => {
            w.fields(&whose, "way", &mut n.scout_way, (5, 1000));
            w.fields(&whose, "radius", &mut n.scout_radius, (3, 30));
            w.fields(&whose, "sight", &mut n.scout_sight, (1, 15));
        }
        _ => {}
    }
}

fn ships(w: &mut Walk, n: &mut Numbers) {
    let whose = Whose::ship();
    w.small(&whose, "steps", Unit::Pieces, &mut n.ship_steps, (1, 100));
    w.frames(&whose, "time", &mut n.ship_work, (1, 5000));
    w.pieces(&whose, "load", &mut n.ship_load, (1, 200));
    w.frames(&whose, "load.time", &mut n.ship_loading, (1, 5000));
    w.fields(&whose, "sight", &mut n.ship_sight, (1, 20));
    w.fields(&whose, "exploration.sight", &mut n.exploration_sight, (1, 30));
    w.fields(&whose, "exploration.way", &mut n.exploration_way, (1, 2000));
    w.frames(&whose, "exploration.pause", &mut n.exploration_pause, (1, 5000));
}

/// Goods that only exist with an option are not among those at the start, nor are the other
/// nations' shields, which are the same good.
fn starts_with_good(good: Good) -> bool {
    use Good as G;
    good.counted() == good && !matches!(good, G::WaterEmpty | G::Grapes | G::Wine | G::Skins | G::Leather | G::Armor)
}

/// People who only exist with an option.
const ADDED_JOBS: [Job; 7] = [
    Job::CharBurner,
    Job::Winegrower,
    Job::Vintner,
    Job::TempleServant,
    Job::Skinner,
    Job::Tanner,
    Job::LeatherWorker,
];

fn starts_with_job(job: Job) -> bool {
    // A helper with a boat is a helper to the headquarters.
    job != Job::BoatCarrier && !ADDED_JOBS.contains(&job)
}

fn start(w: &mut Walk, n: &mut Numbers) {
    const LEVELS: [&str; 4] = ["start.verylow", "start.low", "start.normal", "start.high"];
    for good in Good::ALL.into_iter().filter(|&g| starts_with_good(g)) {
        for (start, field) in n.start.iter_mut().zip(LEVELS) {
            w.pieces(&Whose::good(good), field, &mut start.goods[good], (0, 1000));
        }
    }
    for job in Job::ALL.into_iter().filter(|&j| starts_with_job(j)) {
        for (start, field) in n.start.iter_mut().zip(LEVELS) {
            w.pieces(&Whose::job(job), field, &mut start.people[job], (0, 1000));
        }
    }
}

fn general(w: &mut Walk, n: &mut Numbers) {
    let whose = Whose::general();
    w.pieces(&whose, "helpers.limit", &mut n.helpers_limit, (0, 1000));
    w.frames(&whose, "helpers.pause", &mut n.helpers_pause, (1, LONG));
    w.frames(&whose, "promotion.pause", &mut n.promotion_pause, (1, LONG));
    w.frames(&whose, "healing.pause", &mut n.healing_pause, (0, LONG));
    w.fields(&whose, "soldiers.sight", &mut n.soldier_sight, (1, 15));
    w.fields(&whose, "attack.distance", &mut n.attack_distance, (1, 40));
    w.fields(&whose, "border.sight", &mut n.border_sight, (0, 10));
    w.fields(&whose, "military.distance", &mut n.military_distance, (0, 20));
    w.frames(&whose, "growth.trees", &mut n.tree_growth, (1, LONG));
    w.frames(&whose, "growth.crops", &mut n.crop_growth, (1, LONG));
    w.frames(&whose, "crops.time", &mut n.ripe_time, (0, LONG));
    w.frames(&whose, "animals.pause", &mut n.animal_pause, (100, LONG));
}
