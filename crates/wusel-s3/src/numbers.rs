// SPDX-License-Identifier: GPL-3.0-or-later

//! The numbers people can change: what a building costs, how long a sawmiller
//! works, how much a swordsman endures, the price of a spell.
//!
//! A game has one table of them, [`State::numbers`](crate::state::State::numbers),
//! and the rules read nothing else. It begins with the usual numbers, takes the
//! match's base ([`crate::mono`]: another balancing as a whole, or none) and
//! then what people changed, both as [`Changes`]; a saved game keeps only those.
//! [`walk`] goes over all numbers once, always in the same order: [`stats`] uses
//! it to list them, [`Numbers::new`] to change them, so a number cannot be in the
//! list without taking effect.
//!
//! Some numbers are rules the original does not have. Their usual value (mostly
//! 0) means that it is as in the original.
//!
//! The peoples differ in what buildings and ships cost, in who stands in their
//! castles and in what their ships hold. Those from The Settlers IV also have
//! their own times, areas and numbers of residents ([`Numbers::house_of`]). Only
//! such numbers have a tribe ([`Stat::tribe`]: [`People::index`]).
//!
//! What stays fixed: where everything is on the ground, and that a stack holds
//! [`STACK_SIZE`] goods.

use crate::building::dockyard::ship_cost;
use crate::building::residence;
use crate::building::tower;
use crate::building::trade::{DONKEY_LOAD, ship_load};
use crate::data::{self, BuildingData, GarrisonPlace};
use crate::economy::settings::{MAX_SHARE, is_for_sites};
use crate::ground::Crop;
use crate::kinds::{AMAZONS_LESS, Arm, BuildingKind, Good, HEALTH_UNIT, MovableKind, People, STACK_SIZE, SoldierClass};
use crate::land;
use crate::load::usual_start;
use crate::magic::{self, Influence, Spell};
use crate::movable::ferry;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use wusel_formats_s3::map::StartGoods;
use wusel_stats::{Changes, Stat, Subject, Unit};

/// Most stacks of goods around a building site.
const BUILD_STACKS: usize = 6;
/// How far most buildings see.
const EMPTY_SIGHT: i32 = 5;
/// How long a bricklayer's stroke takes. A plank or stone needs as many of them
/// as fit into its time.
const BUILDER_STROKE: u32 = 1000;
/// Strokes for other pieces of work. The numbers have the time of all of them
/// together.
pub(crate) const FELLING_STROKES: u32 = 12;
pub(crate) const CUTTING_STROKES: u32 = 6;
pub(crate) const SAWING_STROKES: u32 = 5;
pub(crate) const FORGING_STROKES: u32 = 5;
/// The fields of a site a digger levels, usually.
const TILES_PER_DIGGER: usize = 15;

/// The numbers of a kind of building that are the same for all peoples. What
/// it has no use for stays at zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct House {
    /// Goods for one piece of work.
    input: [Option<(Good, u8)>; 3],
    /// Pieces of each product a worker brings out after one piece of work.
    pub output: u8,
    /// Rest before the work, and the time of the work, in milliseconds.
    pub pause: u32,
    pub time: u32,
    /// Farmers: time to plant.
    pub plant_time: u32,
    /// Work area.
    pub radius: i32,
    /// How far lookouts and towers see. See [`Numbers::sight`].
    sight: i32,
    /// Settlers that come out of a residence.
    pub residents: u8,
    /// How far the land of a tower reaches.
    pub territory: i32,
    /// Health of a new door, in [`HEALTH_UNIT`]s.
    pub door: i32,
    /// What machines of war have to break, in [`HEALTH_UNIT`]s.
    pub health: i32,
}

/// What a building gets of a good that is divided between buildings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Share {
    kind: BuildingKind,
    good: Good,
    /// `None`: for every people the same.
    people: Option<People>,
    percent: u32,
}

/// The numbers of a kind of settler or ship.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Person {
    /// Milliseconds for a step.
    pub step: u32,
    pub sight: i32,
    /// In [`HEALTH_UNIT`]s; of soldiers [`Tribe::soldiers`] has it. See
    /// [`Numbers::health`].
    health: i32,
    /// Strength of a hit in health points.
    pub damage: i32,
    /// Milliseconds for a hit or a shot.
    pub attack_time: u32,
    /// Whom a soldier can hit; bowmen nobody who is closer than `range_min`.
    pub range: i32,
    pub range_min: i32,
    /// The range from the top of a tower.
    pub range_tower: i32,
    /// How well a soldier breaks doors, in percent of the usual damage.
    pub door: i32,
    /// Chance that a hit makes somebody unable to move, in percent, and for how
    /// many milliseconds.
    pub stun: u32,
    pub stun_time: u32,
    /// What enemies around the place feel of a hit, in percent.
    pub splash: i32,
    /// Health points a medic gives back at a time.
    pub heal: i32,
    /// So much of every hit does no harm, in percent.
    pub armour: i32,
}

/// The numbers of a machine of war besides those of a [`Person`], whose
/// `damage` is that to buildings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Machine {
    /// What one is made of with its first load, and the time that takes.
    pub cost: [(Good, u8); 5],
    pub time: u32,
    /// The same for ammunition, and the pieces that are made at once.
    pub ammo_cost: [(Good, u8); 5],
    pub ammo_time: u32,
    pub ammo_output: u8,
    /// Most pieces a hall keeps, and most a machine has with it. With 0 it needs
    /// none.
    pub ammo_store: u8,
    pub load: u8,
    /// Strength against people, in health points, up to `radius` around the
    /// place that is hit.
    pub damage_people: i32,
    pub radius: i32,
    /// A shot over the whole range may go wrong by so much.
    pub scatter: i32,
    /// Milliseconds a shot flies over a tile.
    pub flight: u32,
    /// What a shot takes of the mana of the player. Such a machine has no
    /// ammunition.
    pub mana: u32,
    /// How many of a hundred shots go where they should; the others land beside.
    pub hit_chance: u32,
}

impl Machine {
    /// Some strike with the mana of their player, and a gong as often as it likes.
    pub fn needs_ammo(&self) -> bool {
        self.load > 0 && self.mana == 0
    }
}

/// The numbers of a spell. What it has no use for stays at zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Magic {
    /// The price for the first time.
    pub mana: u32,
    pub radius: i32,
    /// Most goods, people or trees.
    pub limit: u32,
    /// Milliseconds.
    pub duration: u32,
    /// What becomes of the thing it changes, in percent.
    pub percent: u32,
    /// The same for the time between two strokes of the sword.
    pub attack_time: u32,
    /// In health points.
    pub damage: i32,
}

/// Goods and people around the first tower.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Start {
    /// Pile by pile.
    pub goods: Vec<(Good, u8)>,
    pub people: Vec<(MovableKind, u8)>,
}

/// The numbers of one people.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
struct Tribe {
    /// Goods in each stack of [`BuildingData::build`], by building.
    build: Vec<[u8; BUILD_STACKS]>,
    /// Tower, big tower and castle.
    garrisons: [Vec<GarrisonPlace>; 3],
    /// Planks and iron for a ferry and for a trade ship.
    ships: [[u8; 2]; 2],
    seats: usize,
    /// Stacks a trade ship holds.
    stacks: usize,
    /// Mana for one offering.
    offering: u32,
    /// Health of the soldiers in [`HEALTH_UNIT`]s, in the order of
    /// [`soldier_number`].
    soldiers: [i32; 9],
    /// By building, for a people from The Settlers IV; empty: those of all.
    houses: Vec<House>,
}

/// All numbers of a game. Times are milliseconds, distances tiles.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Numbers {
    changes: Changes,
    houses: Vec<House>,
    people: Vec<Person>,
    spells: Vec<Magic>,
    /// Those of [`MovableKind::machine_of`].
    machines: Vec<Machine>,
    tribes: Vec<Tribe>,
    /// By [`StartGoods`].
    start: [Start; 3],

    /// How far all other buildings see, and these without anybody in them.
    pub empty_sight: i32,
    /// For one plank or stone, and for one step up or down.
    builder_time: u32,
    pub digger_time: u32,

    /// Soldiers see enemies up to here.
    pub soldier_sight: i32,
    /// Doors of towers are seen up to here, and by foot soldiers also everybody
    /// else.
    pub tower_sight: i32,
    /// Soldiers up to here come when a tower calls.
    pub call_radius: i32,
    /// Milliseconds an arrow flies over a tile.
    pub arrow_time: u32,
    /// Strength on the own land is never below this, in percent.
    pub home_strength: i32,
    /// Everybody is as strong as if so many bars of gold were there from the
    /// start, by number of players. See [`crate::war`] for what gold does.
    first_gold: [u32; 20],

    pub pioneer_time: u32,
    pub pioneer_radius: i32,
    pub geologist_time: u32,
    pub geologist_radius: i32,
    pub thief_time: u32,
    pub thief_radius: i32,
    /// Time of a step with loot, in percent of the usual one.
    pub thief_loaded: u32,

    /// Milliseconds without a hit until a damaged door is mended, and until it is
    /// whole again. Without the second one only a broken door is mended, slowly.
    pub door_calm: u32,
    pub door_mend: u32,
    /// Milliseconds a building needs to mend one health point; 0: never.
    pub building_mend: u32,

    /// For bending down to a good, and the same for getting up.
    pub lift_time: u32,
    /// Time of a step on mountains, in percent of the usual one.
    pub mountain_step: u32,
    /// The same where feet have worn a trail, and on levelled ground.
    pub trail_step: u32,
    /// Fields between buildings.
    pub gap: i32,
    /// Diggers called to a site; 0: by its size.
    site_diggers: u8,

    /// Pieces of work a miner can do after the best food, and after others.
    pub favourite_food: u8,
    pub other_food: u8,
    /// The same before the first meal, and the food of a kind a mine keeps.
    pub free_work: u8,
    pub mine_stack: u8,
    /// How far around the middle miners dig; 0: under the building.
    pub mine_radius: i32,
    /// Miners always find something where there is more than this on a field,
    /// and the less often, the less there is. 0: always, as long as there is any.
    pub mine_full: u32,
    /// What there is on a map at the beginning, in percent.
    pub ore: u32,
    pub fish: u32,
    /// Until a pig is fat, and between two meals of a donkey.
    pub pig_growth: u32,
    pub donkey_growth: u32,
    pub donkey_meals: u8,
    /// Farms rest while so many donkeys have nothing to do; 0: never.
    pub donkeys_idle: u32,
    /// Times a charcoal burner fetches planks.
    pub charcoal_boards: u32,
    /// The same for the Vikings, who burn trunks.
    pub charcoal_logs: u32,
    /// Most pieces of metal an alchemist makes, and the chance of each.
    pub metals: u32,
    pub metal_chance: u32,

    /// How goods are divided until the player changes it.
    shares: Vec<Share>,
    /// The same for the weapons a smith makes, in the order of [`Good::ALL_WEAPONS`].
    weapon_shares: [u32; 7],
    /// Smiths make no more of a weapon while there are so many; 0: no limit.
    pub weapon_stock: u32,
    /// Goods that go to the stores, by number.
    stored: Vec<u8>,
    /// Percent of the people who stay carriers.
    pub kept_bearers: i32,

    /// Mana for a new big temple.
    pub temple_mana: u32,
    /// Priests that come out of a big temple.
    pub priests: u8,
    /// How close to the target a priest must be, for most spells.
    pub mage_range: i32,
    pub mage_time: u32,
    /// Percent of its last price a spell gets dearer by with every time.
    pub spell_increase: u32,
    pub promotions: [u32; 6],

    /// Stacks on a donkey.
    pub donkey_load: usize,
    /// Growing times: trees, corn, wine, rice, hives, agaves, sunflowers.
    growth: [u32; 7],
}

/// The usual growing times.
const GROWTH: [u32; 7] = [
    land::TREE.grow * 1000,
    land::CORN.grow * 1000,
    land::WINE.grow * 1000,
    land::RICE.grow * 1000,
    land::HIVE_TIME as u32,
    land::AGAVE.grow * 1000,
    land::SUNFLOWER.grow * 1000,
];

impl Default for Numbers {
    fn default() -> Self {
        Self::usual()
    }
}

/// Only the changes are kept; a later version knows the usual numbers itself, and
/// [`crate::state::State`] has the base.
impl Serialize for Numbers {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.changes.serialize(s)
    }
}

impl<'de> Deserialize<'de> for Numbers {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Changes::deserialize(d).map(|changes| Self::new(&Changes::default(), changes))
    }
}

/// Towers in the order of [`Tribe::garrisons`].
fn tower_number(kind: BuildingKind) -> Option<usize> {
    [BuildingKind::Tower, BuildingKind::BigTower, BuildingKind::Castle].iter().position(|&k| k == kind)
}

/// Soldiers in the order of [`Tribe::soldiers`].
fn soldier_number(kind: MovableKind) -> Option<usize> {
    kind.arm().filter(|_| !kind.is_special_fighter()).map(|arm| 3 * arm as usize + kind.level() as usize)
}

fn is_ferry(ship: MovableKind) -> bool {
    ship == MovableKind::Ferry
}

impl Numbers {
    /// The usual numbers with another base, and with these changes.
    pub fn new(base: &Changes, changes: Changes) -> Self {
        let mut numbers = Self::usual();
        for changes in [base, &changes] {
            if !changes.is_empty() {
                walk(&mut numbers, &mut |stat| changes.value(stat));
            }
        }
        numbers.settle();
        numbers.changes = changes;
        numbers
    }

    /// What was changed, unknown names included.
    pub fn changes(&self) -> &Changes {
        &self.changes
    }

    #[inline]
    pub fn house(&self, kind: BuildingKind) -> &House {
        &self.houses[kind.index()]
    }

    /// The same for a people, which may have its own pause, time, area and
    /// number of residents.
    #[inline]
    pub fn house_of(&self, people: People, kind: BuildingKind) -> &House {
        self.tribes[people.index()].houses.get(kind.index()).unwrap_or(&self.houses[kind.index()])
    }

    /// How far a building sees while somebody works or stands in it.
    pub fn sight(&self, kind: BuildingKind) -> i32 {
        let sight = self.house(kind).sight;
        if sight > 0 { sight } else { self.empty_sight }
    }

    #[inline]
    pub fn person(&self, kind: MovableKind) -> &Person {
        &self.people[kind.index()]
    }

    /// Full health of somebody of this people, in [`HEALTH_UNIT`]s.
    #[inline]
    pub fn health(&self, people: People, kind: MovableKind) -> i32 {
        soldier_number(kind).map_or(self.person(kind).health, |i| self.tribes[people.index()].soldiers[i])
    }

    #[inline]
    pub fn spell(&self, spell: Spell) -> &Magic {
        &self.spells[spell as usize]
    }

    /// The machine a people builds.
    pub fn machine(&self, people: People) -> &Machine {
        &self.machines[people.index()]
    }

    /// The same by the machine's kind; `None` for everybody else.
    pub fn machine_kind(&self, kind: MovableKind) -> Option<&Machine> {
        People::ALL.iter().position(|&p| MovableKind::machine_of(p) == kind).map(|i| &self.machines[i])
    }

    pub fn start(&self, goods: StartGoods) -> &Start {
        &self.start[goods as usize]
    }

    /// Goods in each stack around the site, in the order of
    /// [`BuildingData::build`].
    pub fn build(&self, people: People, kind: BuildingKind) -> impl Iterator<Item = (Good, u8)> + use<> {
        let amounts = self.tribes[people.index()].build[kind.index()];
        data::building(people, kind).into_iter().flat_map(move |b| b.build.iter().map(|s| s.good).zip(amounts))
    }

    /// What a building costs of a good.
    pub fn cost(&self, people: People, kind: BuildingKind, good: Good) -> u32 {
        self.build(people, kind).filter(|b| b.0 == good).map(|b| b.1 as u32).sum()
    }

    /// Planks and stones of a building.
    pub fn build_amount(&self, people: People, kind: BuildingKind) -> u32 {
        self.tribes[people.index()].build[kind.index()].iter().map(|&a| a as u32).sum()
    }

    /// Places for soldiers, in the order of [`crate::building::tower::Tower::places`].
    pub fn garrison(&self, people: People, kind: BuildingKind) -> &[GarrisonPlace] {
        tower_number(kind).map_or(&[], |i| &self.tribes[people.index()].garrisons[i])
    }

    /// What a ship is made of.
    pub fn ship_cost(&self, people: People, ship: MovableKind) -> [(Good, u8); 2] {
        let [planks, iron] = self.tribes[people.index()].ships[usize::from(!is_ferry(ship))];
        [(Good::Plank, planks), (Good::Iron, iron)]
    }

    /// Bars of gold nobody has but everybody is as strong as, for a game of so
    /// many players.
    pub fn first_gold(&self, players: usize) -> u32 {
        self.first_gold[players.clamp(1, self.first_gold.len()) - 1]
    }

    /// Mana a people gets for one offering in a small temple.
    pub fn offering_mana(&self, people: People) -> u32 {
        self.tribes[people.index()].offering
    }

    /// Units that fit on a ferry.
    pub fn seats(&self, people: People) -> usize {
        self.tribes[people.index()].seats
    }

    /// What a donkey or a trade ship can carry: stacks and goods on each.
    pub fn trade_load(&self, people: People, by_sea: bool) -> (usize, u8) {
        if by_sea { (self.tribes[people.index()].stacks, STACK_SIZE) } else { (self.donkey_load, DONKEY_LOAD.1) }
    }

    /// Pieces of a good a worker of this building takes for one piece of work.
    #[inline]
    pub fn input(&self, kind: BuildingKind, good: Good) -> u8 {
        self.house(kind).input.iter().flatten().find(|i| i.0 == good).map_or(1, |i| i.1)
    }

    /// Strokes of the hammer for a plank or stone.
    pub fn builder_strokes(&self) -> u32 {
        (self.builder_time / BUILDER_STROKE).max(1)
    }

    /// Time of one stroke of a bricklayer.
    pub fn builder_stroke(&self) -> u32 {
        self.builder_time / self.builder_strokes()
    }

    /// Growing time of a crop in percent of the usual one: the land counts so, and
    /// it may be that of another game.
    pub fn growth(&self, crop: Crop) -> u32 {
        let i = match crop {
            Crop::Tree => 0,
            Crop::Corn => 1,
            Crop::Wine => 2,
            Crop::Rice => 3,
            Crop::Hive => 4,
            Crop::Agave => 5,
            Crop::Sunflower => 6,
            Crop::Stone => return 100,
        };
        let usual = GROWTH[i] as u64;
        ((self.growth[i] as u64 * 100 + usual / 2) / usual) as u32
    }

    /// How many diggers a site of so many fields calls.
    pub(crate) fn diggers(&self, fields: usize) -> u8 {
        if self.site_diggers > 0 { self.site_diggers } else { fields.div_ceil(TILES_PER_DIGGER) as u8 }
    }

    /// The share of a good a kind of building gets at first.
    pub(crate) fn share(&self, people: People, good: Good, kind: BuildingKind) -> u32 {
        if kind == BuildingKind::StoneMine {
            return STONE_MINE_FOOD;
        }
        let is_it = |s: &&Share| (s.good, s.kind) == (good, kind) && s.people.is_none_or(|p| p == people);
        self.shares.iter().find(is_it).map_or(FULL_SHARE, |s| s.percent)
    }

    /// The share of a weapon among those a smith makes at first.
    pub(crate) fn weapon_share(&self, weapon: Good) -> u32 {
        Good::ALL_WEAPONS.iter().position(|&w| w == weapon).map_or(0, |i| self.weapon_shares[i])
    }

    /// Whether stores take a good at first. Egyptians keep gems, too, which are
    /// their gold.
    pub(crate) fn is_stored(&self, good: Good, people: People) -> bool {
        let is_treasure = good == Good::Gems && people == People::Egyptian;
        is_treasure || self.stored.get(good.index()).is_some_and(|&s| s > 0)
    }

    fn usual() -> Self {
        Self {
            changes: Changes::default(),
            houses: BuildingKind::ALL.iter().map(|&kind| usual_house(kind)).collect(),
            people: MovableKind::ALL.iter().map(|&kind| usual_person(kind)).collect(),
            spells: Spell::ALL.iter().map(|&spell| usual_spell(spell)).collect(),
            machines: People::ALL.iter().map(|&p| usual_machine(p)).collect(),
            tribes: People::ALL.iter().map(|&p| usual_tribe(p)).collect(),
            start: [StartGoods::Low, StartGoods::Medium, StartGoods::High].map(|goods| {
                let (goods, people) = usual_start(goods);
                Start { goods: goods.to_vec(), people: people.to_vec() }
            }),
            empty_sight: EMPTY_SIGHT,
            // watched in the original: one man alone needs 134 seconds for the four
            // pieces of a woodcutter's house, four men a quarter of that
            builder_time: 32_000,
            digger_time: 1000,
            soldier_sight: 30,
            tower_sight: 40,
            call_radius: tower::CALL_RADIUS,
            arrow_time: 11,
            home_strength: 100,
            first_gold: [60, 48, 38, 32, 27, 22, 18, 16, 14, 11, 9, 8, 6, 5, 4, 3, 2, 1, 0, 0],
            pioneer_time: 1200,
            pioneer_radius: 30,
            geologist_time: 2900,
            geologist_radius: 30,
            thief_time: 1000,
            thief_radius: 30,
            thief_loaded: 100,
            door_calm: 0,
            door_mend: 0,
            building_mend: 0,
            lift_time: 500,
            mountain_step: 100,
            trail_step: 100,
            gap: 0,
            site_diggers: 0,
            favourite_food: 10,
            other_food: 2,
            free_work: 10,
            mine_stack: STACK_SIZE,
            mine_radius: 0,
            mine_full: 0,
            ore: 100,
            fish: 100,
            pig_growth: 60_000,
            donkey_growth: 60_000,
            donkey_meals: 4,
            donkeys_idle: 0,
            charcoal_boards: 5,
            charcoal_logs: 4,
            metals: 5,
            metal_chance: 40,
            shares: usual_shares(),
            weapon_shares: Good::ALL_WEAPONS.map(usual_weapon_share),
            weapon_stock: 0,
            stored: Good::droppable().iter().map(|&g| u8::from(is_kept(g))).collect(),
            kept_bearers: 20,
            temple_mana: 8,
            priests: 100,
            mage_range: 24,
            mage_time: 1000,
            spell_increase: 25,
            promotions: magic::PROMOTIONS,
            donkey_load: DONKEY_LOAD.0,
            growth: GROWTH,
        }
    }

    /// Numbers that would not go together.
    fn settle(&mut self) {
        for p in self.people.iter_mut().filter(|p| p.range > 0) {
            p.range = p.range.max(p.range_min + 1);
            if p.range_tower > 0 {
                p.range_tower = p.range_tower.max(p.range_min + 1);
            }
        }
    }
}

/// By building, then by good; by people only where they differ. What only one
/// kind of building needs is not shared.
fn usual_shares() -> Vec<Share> {
    let users = |people, good| data::users_of(people, good).count() + usize::from(is_for_sites(good));
    let is_shared = |good: &Good| good.has_distribution() && People::ALL.iter().any(|&p| users(p, *good) > 1);
    let shared: Vec<Good> = Good::droppable().iter().copied().filter(is_shared).collect();
    let mut shares = Vec::new();
    // (a stone mine is not in the lists of numbers: hardly any match has one)
    for &kind in BuildingKind::ALL.iter().filter(|k| **k != BuildingKind::StoneMine) {
        for &good in &shared {
            let is_user = |people: &People| data::users_of(*people, good).any(|k| k == kind);
            let of = |people| Share { kind, good, people: Some(people), percent: usual_share(people, good, kind) };
            let mut users: Vec<Share> = People::ALL.iter().copied().filter(is_user).map(of).collect();
            if users.windows(2).all(|s| s[0].percent == s[1].percent) {
                users.truncate(1);
                users.iter_mut().for_each(|s| s.people = None);
            }
            shares.extend(users);
        }
    }
    shares
}

/// A full bar.
const FULL_SHARE: u32 = 100;
/// The share of every food for a stone mine: less than for the mine that lives of it.
const STONE_MINE_FOOD: u32 = 25;

/// Who gets how much of a good in the beginning, in percent of a full bar, from
/// the top of the original's page to its bottom.
///
/// The table for the four peoples is from a contribution to JSettlers by
/// christti98 (pull request 87), the halls for machines and the gunpowder maker
/// from the original's page itself.
fn usual_share(people: People, good: Good, kind: BuildingKind) -> u32 {
    use BuildingKind as K;
    match (good, kind) {
        (Good::Coal, K::Weaponsmith) => 75,
        (Good::Coal, K::Toolsmith) => 38,
        (Good::Coal, K::Distillery) => 50,
        (Good::Coal, K::PowderMaker | K::MachineHall) => 25,
        (Good::Iron | Good::Plank | Good::Stone, K::Dockyard | K::MachineHall) => 50,
        (Good::Plank, K::CharcoalBurner) => 25,
        // (only that of the Vikings)
        (Good::Trunk, K::CharcoalBurner) => 50,
        (Good::Trunk, K::MachineHall) => 25,
        (Good::Crop | Good::Water, K::DonkeyFarm | K::Brewery | K::MeadBrewery | K::AgaveDistillery) => 50,
        (Good::Honey, K::MeadBrewery | K::SulfurMine) => 50,
        // bread is for coal, meat for iron, fish for what glitters
        (Good::Bread, K::CoalMine) | (Good::Meat, K::IronMine) | (Good::Fish, K::GoldMine) => FULL_SHARE,
        (Good::Fish, K::GemsMine) if people == People::Egyptian => FULL_SHARE,
        (Good::Fish, K::GemsMine) => 50,
        // (they have neither rice nor honey for it)
        (Good::Bread, K::SulfurMine) if matches!(people, People::Mayan | People::Trojan) => 50,
        (Good::Bread | Good::Meat | Good::Fish, _) => 0,
        _ => FULL_SHARE,
    }
}

fn usual_weapon_share(weapon: Good) -> u32 {
    match weapon {
        Good::Sword => 100,
        Good::Bow => 75,
        _ => 50,
    }
}

/// The first people that has the building.
fn any_data(kind: BuildingKind) -> &'static BuildingData {
    let found = People::ALL.iter().find_map(|&p| data::building(p, kind));
    found.expect("every kind of building belongs to a people")
}

fn usual_house(kind: BuildingKind) -> House {
    use BuildingKind as K;
    let data = any_data(kind);
    let (pause, time, plant_time) = match kind {
        K::Forester => (4000, 3000, 0),
        K::Lumberjack => (3000, 12_000, 0),
        K::Waterworks => (3000, 1000, 0),
        K::Fisher => (3000, 1500, 0),
        K::Stonecutter => (3000, 4500, 0),
        K::Winegrower => (8000, 3000, 4000),
        K::Farm => (8000, 4000, 5600),
        K::RiceFarm => (8000, 3000, 3000),
        K::Beekeeping => (8000, 1400, 1400),
        K::Sawmill => (1000, 4500, 0),
        K::Mill => (0, 5000, 0),
        K::Slaughterhouse => (4000, 4700, 0),
        K::CharcoalBurner => (1000, 5000, 0),
        K::Brewery => (1000, 5000, 0),
        K::Distillery => (3000, 5000, 0),
        K::MeadBrewery => (3000, 3000, 0),
        K::AgaveFarm => (8000, 3000, 3000),
        K::SunflowerFarm => (8000, 3500, 3000),
        K::AgaveDistillery => (3000, 4000, 0),
        K::OilPress => (3000, 4000, 0),
        K::GoldMelt => (0, 3500, 0),
        K::IronMelt => (0, 5000, 0),
        K::Toolsmith | K::Weaponsmith => (1000, 6500, 0),
        K::Baker => (1000, 4000, 0),
        K::PigFarm => (3000, 0, 0),
        K::DonkeyFarm => (3000, 10_000, 0),
        K::Laboratory => (3000, 3000, 0),
        K::Hospital => (3000, 1000, 0),
        K::Dockyard => (3000, 4500, 0),
        K::MachineHall => (3000, 0, 0),
        K::PowderMaker => (3000, 5000, 0),
        K::Temple => (0, 35_700, 0),
        // from priest to priest
        K::BigTemple => (300_000, 0, 0),
        // from settler to settler
        K::SmallResidence | K::MediumResidence | K::BigResidence => (2000, 0, 0),
        _ => (data.mine_work.as_ref().map_or(0, |m| m.interval * 1000), 0, 0),
    };
    let mut input = [None; 3];
    if data.worker.is_some() && !data.mine && !matches!(kind, K::Dockyard | K::CharcoalBurner | K::MachineHall) {
        for (input, good) in input.iter_mut().zip(data.wants.iter().filter_map(|s| s.good)) {
            *input = Some((good, 1));
        }
    }
    let is_tower = kind.is_military();
    House {
        input,
        output: u8::from(!data.gives.is_empty() && kind != K::Laboratory || data.smith_drop != (0, 0)),
        // what only a people from The Settlers IV has
        pause: data.pause.unwrap_or(pause),
        time: data.time.unwrap_or(time),
        plant_time,
        radius: data.work_radius,
        sight: if data.view_distance > EMPTY_SIGHT { data.view_distance } else { 0 },
        residents: residence::room(kind),
        territory: match kind {
            _ if !is_tower => 0,
            K::BigTower => 33,
            K::Castle => 37,
            _ => tower::RADIUS,
        },
        door: if is_tower { 50 * HEALTH_UNIT } else { 0 },
        health: HEALTH_UNIT
            * match kind {
                K::LookoutTower => 50,
                K::BigTower => 200,
                K::Castle => 400,
                _ => 100,
            },
    }
}

/// The numbers of a people that has its own.
fn own_house(data: &BuildingData, usual: House) -> House {
    House {
        pause: data.pause.unwrap_or(usual.pause),
        time: data.time.unwrap_or(usual.time),
        residents: data.residents.unwrap_or(usual.residents),
        radius: data.work_radius,
        ..usual
    }
}

fn usual_person(kind: MovableKind) -> Person {
    let (attack_time, range, range_min, range_tower) = match kind.arm() {
        // in proportion to the others
        Some(_) if kind.is_axe_warrior() => (1475, 1, 0, 1),
        Some(_) if kind.is_blowgunner() => (1550, 12, 4, 18),
        Some(_) if kind.is_backpack_catapultist() => (2575, 12, 3, 20),
        // 12 and 24 beats of 64 ms in the original, whose bowmen shoot at
        // somebody six tiles away but not at five
        Some(Arm::Swordsman) => (775, 1, 0, 1),
        Some(Arm::Pikeman) if kind.is_medic() => (775, 1, 0, 1),
        Some(Arm::Pikeman) => (775, 2, 0, 2),
        Some(Arm::Bowman) => (1550, 15, 6, 25),
        None => match kind {
            MovableKind::Catapult => (6000, 35, 8, 0),
            MovableKind::Ballista => (4000, 25, 5, 0),
            MovableKind::Cannon => (5000, 30, 5, 0),
            MovableKind::Gong => (8000, 10, 0, 0),
            MovableKind::ThorsHammer => (8000, 28, 5, 0),
            MovableKind::PowderThrower => (5000, 28, 6, 0),
            MovableKind::ArrowThrower => (4500, 30, 5, 0),
            MovableKind::StoneThrower => (6000, 33, 8, 0),
            _ => (0, 0, 0, 0),
        },
    };
    // half the strength it takes to break a small tower for a cannon, less for
    // the two that throw, and enough for everything from a gong
    let damage = match kind {
        MovableKind::Catapult => 15,
        MovableKind::Ballista => 30,
        MovableKind::Cannon => 50,
        MovableKind::Gong => 1000,
        MovableKind::ThorsHammer => 100,
        MovableKind::PowderThrower => 45,
        MovableKind::ArrowThrower => 35,
        MovableKind::StoneThrower => 18,
        _ => kind.strength(),
    };
    let level = kind.level() as usize;
    Person {
        step: kind.step_time(),
        sight: kind.view_distance(),
        health: kind.health(),
        damage,
        attack_time,
        range,
        range_min,
        range_tower,
        door: if kind.is_axe_warrior() { 200 } else { 100 },
        stun: if kind.is_blowgunner() { [40, 50, 50][level] } else { 0 },
        stun_time: if kind.is_blowgunner() { 1500 } else { 0 },
        splash: if kind.is_backpack_catapultist() { 35 } else { 0 },
        heal: if kind.is_medic() { [2, 3, 3][level] } else { 0 },
        armour: if kind.arm() == Some(Arm::Pikeman) && !kind.is_special_fighter() { 50 } else { 0 },
    }
}

/// What stores take at first: gold, tools and weapons.
fn is_kept(good: Good) -> bool {
    good == Good::Gold || Good::TOOLS.contains(&good) || Good::ALL_WEAPONS.contains(&good)
}

/// In a cost: nothing. Other goods with 0 pieces can be asked for.
const NO_GOOD: (Good, u8) = (Good::Iron, 0);

/// Milliseconds a hall works for each piece of what it makes.
const MACHINE_PIECE: u32 = 3000;

/// What the machines of the game's own peoples and their ammunition are made of is what the
/// original asks for (the first load is part of the price), and how long that takes. The manual
/// tells how the machines differ, but has no numbers: the others are chosen to fit what it says.
/// Those of the peoples from The Settlers IV are made of what they take at home, and lie between
/// the others.
fn usual_machine(people: People) -> Machine {
    use Good::{Coal, Gold, GunPowder, Iron, Plank, Stone, Sulfur, Trunk};
    // (what costs nothing is there for other rules)
    let (cost, ammo_cost): (&[_], &[_]) = match people {
        People::Roman => (&[(Iron, 3), (Plank, 6), (Stone, 6)], &[(Stone, 6)]),
        People::Egyptian => (&[(Iron, 6), (Plank, 5), (Trunk, 6), (Stone, 0)], &[(Iron, 3), (Trunk, 6), (Plank, 0)]),
        People::Asian => (&[(Iron, 8), (Plank, 3), (GunPowder, 6), (Coal, 0)], &[(Iron, 3), (GunPowder, 6)]),
        People::Amazon => (&[(Iron, 4), (Plank, 8), (Gold, 6)], &[(Gold, 0)]),
        People::Viking => (&[(Iron, 4), (Plank, 8), (Gold, 2)], &[]),
        People::Mayan => (&[(Iron, 3), (Plank, 5), (GunPowder, 6)], &[(GunPowder, 6)]),
        People::Trojan => {
            (&[(Iron, 3), (Plank, 5), (Trunk, 2), (Coal, 2), (Sulfur, 2)], &[(Trunk, 2), (Coal, 2), (Sulfur, 2)])
        }
        People::RomanFour => (&[(Iron, 3), (Plank, 6), (Stone, 6)], &[(Stone, 6)]),
    };
    let list = |goods: &[(Good, u8)]| std::array::from_fn(|i| goods.get(i).copied().unwrap_or(NO_GOOD));
    let time = |goods: &[(Good, u8)]| MACHINE_PIECE * goods.iter().map(|g| u32::from(g.1)).sum::<u32>();
    // (a gong strikes as often as it likes)
    let load = if matches!(people, People::Amazon | People::Viking) { 0 } else { 6 };
    let (damage_people, radius, scatter, flight) = match people {
        People::Roman => (60, 1, 7, 60),
        People::Egyptian => (100, 0, 2, 25),
        People::Asian => (80, 1, 0, 20),
        People::Amazon => (40, 3, 0, 5),
        People::Viking => (60, 1, 0, 5),
        People::Mayan => (90, 2, 4, 50),
        People::Trojan => (60, 1, 2, 25),
        People::RomanFour => (60, 1, 6, 60),
    };
    Machine {
        cost: list(cost),
        time: time(cost),
        ammo_cost: list(ammo_cost),
        ammo_time: time(ammo_cost).max(1000),
        ammo_output: 6,
        ammo_store: 24,
        load,
        damage_people,
        radius,
        scatter,
        flight,
        mana: if people == People::Viking { 2 } else { 0 },
        hit_chance: 100,
    }
}

fn usual_spell(spell: Spell) -> Magic {
    use Spell as S;
    let limit = match spell {
        S::SendGoods | S::CallGoods => 48,
        S::RemoveGold | S::Gilding | S::ConvertFood | S::MeltStone => 40,
        S::Defeatism | S::IncreaseMorale | S::MotivateSwordsman | S::Shield | S::DestroyArrows | S::FreezeFoes => 25,
        S::Bloodlust | S::Fear | S::Invisibility => 25,
        S::SendFoes | S::CallHelp => 20,
        S::Defect | S::CurseBowman | S::Pacify | S::RaiseRank | S::Lightning | S::PunishBowmen => 10,
        S::RestockMines | S::FortifyDoors => 5,
        S::Gifts => 4,
        // all of them
        S::BurnForest => 500,
        S::GreenThumb => 1,
        _ => 0,
    };
    let duration = match spell {
        S::RomanEye | S::AmazonEye => 20_000,
        _ => influence_of(spell).map_or(0, Influence::time),
    };
    let (percent, attack_time) = match spell {
        S::Defeatism | S::GreenThumb | S::CurseMountain => (50, 0),
        // four fish, as maps have them
        S::SummonFish => (68, 0),
        S::IncreaseMorale => (200, 0),
        S::MotivateSwordsman => (133, 50),
        S::Shield => (67, 0),
        S::Bloodlust => (175, 0),
        S::FortifyDoors => (100, 0),
        S::MoreResources => (25, 0),
        S::RestockMines => (20, 0),
        _ => (0, 0),
    };
    let damage = match spell {
        S::WrathOfThor => 100,
        S::Lightning => 80,
        S::PunishBowmen => 40,
        _ => 0,
    };
    Magic { mana: spell.base_price(), radius: spell.radius().unwrap_or(0), limit, duration, percent, attack_time, damage }
}

/// What a spell does to people for some time.
pub(crate) fn influence_of(spell: Spell) -> Option<Influence> {
    Some(match spell {
        Spell::GreenThumb => Influence::GreenThumb,
        Spell::Defeatism => Influence::Defeatism,
        Spell::IncreaseMorale => Influence::Morale,
        Spell::MotivateSwordsman => Influence::Motivated,
        Spell::Shield => Influence::Shielded,
        Spell::DestroyArrows => Influence::NoArrows,
        Spell::FreezeFoes => Influence::Frozen,
        Spell::Bloodlust => Influence::Bloodlust,
        Spell::Fear => Influence::Afraid,
        Spell::Invisibility => Influence::Invisible,
        _ => return None,
    })
}

fn usual_tribe(people: People) -> Tribe {
    let build = |&kind: &BuildingKind| {
        let mut amounts = [0; BUILD_STACKS];
        if let Some(data) = data::building(people, kind) {
            amounts.iter_mut().zip(&data.build).for_each(|(a, s)| *a = s.amount);
        }
        amounts
    };
    let garrison = |kind| data::building(people, kind).map_or(Vec::new(), |d| d.garrison.clone());
    let mut soldiers = [0; 9];
    for &kind in MovableKind::ALL {
        if let Some(i) = soldier_number(kind) {
            soldiers[i] = kind.health() - if people == People::Amazon { AMAZONS_LESS } else { 0 };
        }
    }
    let ship = |kind| ship_cost(people, kind).map(|c| c.1);
    let own = |&kind: &BuildingKind| {
        let usual = usual_house(kind);
        data::building(people, kind).map_or(usual, |data| own_house(data, usual))
    };
    Tribe {
        build: BuildingKind::ALL.iter().map(build).collect(),
        garrisons: [BuildingKind::Tower, BuildingKind::BigTower, BuildingKind::Castle].map(garrison),
        ships: [ship(MovableKind::Ferry), ship(MovableKind::CargoShip)],
        seats: ferry::seats(people),
        stacks: ship_load(people).0,
        // one jar of wine, beer or mead, but a barrel of liquor counts twice
        offering: if people == People::Asian { 2 } else { 1 },
        soldiers,
        houses: if people.is_native() { Vec::new() } else { BuildingKind::ALL.iter().map(own).collect() },
    }
}

/// Milliseconds for a step in the first versions of these rules, before the
/// original was measured.
pub(crate) fn brisk_step(kind: MovableKind) -> i32 {
    match kind.arm() {
        Some(_) if kind.is_backpack_catapultist() => 420,
        Some(Arm::Swordsman) => 337,
        Some(Arm::Pikeman) => 375,
        None if kind == MovableKind::Mage => 525,
        None if kind.is_machine() => 600,
        _ => 450,
    }
}

/// The list of all numbers with their usual values.
pub fn stats() -> Vec<Stat> {
    stats_on(&Changes::default())
}

/// The same with the values of another base, which are the usual ones there.
pub fn stats_on(base: &Changes) -> Vec<Stat> {
    let mut list = Vec::new();
    walk(&mut Numbers::new(base, Changes::default()), &mut |stat| {
        list.push(stat.clone());
        stat.original
    });
    list
}

// --- the walk ---

// The words of the names. For ever: changes that people keep name them.

pub(crate) fn word(name: &str) -> String {
    name.to_lowercase().replace('_', "")
}

fn good_word(good: Good) -> String {
    match good {
        Good::Plank => "boards".into(),
        Good::Trunk => "wood".into(),
        Good::Crop => "grain".into(),
        _ => word(good.name()),
    }
}

/// `WhiteflaggedDonkey` is only a donkey in another picture.
fn is_listed(kind: MovableKind) -> bool {
    kind != MovableKind::WhiteflaggedDonkey
}

type Ask<'a> = dyn FnMut(&Stat) -> i32 + 'a;

/// Whose number it is.
#[derive(Clone)]
struct Whose {
    subject: Subject,
    word: String,
    of: String,
    tribe: Option<u8>,
}

impl Whose {
    fn building(kind: BuildingKind) -> Self {
        Self { subject: Subject::Building, word: word(kind.name()), of: kind.name().into(), tribe: None }
    }

    fn person(kind: MovableKind) -> Self {
        Self { subject: Subject::Unit, word: word(kind.name()), of: kind.name().into(), tribe: None }
    }

    fn good(good: Good) -> Self {
        Self { subject: Subject::Good, word: good_word(good), of: good.name().into(), tribe: None }
    }

    fn spell(spell: Spell) -> Self {
        let name = format!("{spell:?}");
        Self { subject: Subject::Spell, word: word(&name), of: name, tribe: None }
    }

    /// The whole game's: the number's name is its field.
    fn general() -> Self {
        Self { subject: Subject::General, word: String::new(), of: String::new(), tribe: None }
    }

    /// The same for one people only.
    fn of_people(&self, people: People) -> Self {
        Self { tribe: Some(people.index() as u8), ..self.clone() }
    }
}

/// A number of the table, whatever its size.
trait Value: Copy {
    fn get(self) -> i32;
    fn of(value: i32) -> Self;
}

macro_rules! values {
    ($($type:ty)*) => {
        $(impl Value for $type {
            fn get(self) -> i32 {
                self as i32
            }

            // the limits of every number fit its type
            fn of(value: i32) -> Self {
                value as $type
            }
        })*
    };
}

values!(u8 u32 i32 usize);

struct Walk<'a> {
    ask: &'a mut Ask<'a>,
}

impl Walk<'_> {
    fn ask(&mut self, whose: &Whose, field: &str, unit: Unit, original: i32, (min, max): (i32, i32)) -> i32 {
        let stat = Stat {
            name: if whose.word.is_empty() { field.to_owned() } else { format!("{}.{field}", whose.word) },
            old: &[],
            subject: whose.subject,
            of: whose.of.clone(),
            field: field.to_owned(),
            tribe: whose.tribe,
            unit,
            original,
            min,
            max,
        };
        (self.ask)(&stat).clamp(min, max)
    }

    fn number<T: Value>(&mut self, whose: &Whose, field: &str, unit: Unit, value: &mut T, limits: (i32, i32)) {
        *value = T::of(self.ask(whose, field, unit, value.get(), limits));
    }

    fn pieces<T: Value>(&mut self, whose: &Whose, field: &str, value: &mut T, limits: (i32, i32)) {
        self.number(whose, field, Unit::Pieces, value, limits);
    }

    fn time<T: Value>(&mut self, whose: &Whose, field: &str, value: &mut T, limits: (i32, i32)) {
        self.number(whose, field, Unit::Milliseconds, value, limits);
    }

    fn fields<T: Value>(&mut self, whose: &Whose, field: &str, value: &mut T, limits: (i32, i32)) {
        self.number(whose, field, Unit::Fields, value, limits);
    }

    fn percent<T: Value>(&mut self, whose: &Whose, field: &str, value: &mut T, limits: (i32, i32)) {
        self.number(whose, field, Unit::Percent, value, limits);
    }

    fn points<T: Value>(&mut self, whose: &Whose, field: &str, value: &mut T, limits: (i32, i32)) {
        self.number(whose, field, Unit::Points, value, limits);
    }

    /// The list has points, the value thousandths of them.
    fn health(&mut self, whose: &Whose, field: &str, value: &mut i32, limits: (i32, i32)) {
        *value = self.ask(whose, field, Unit::Points, *value / HEALTH_UNIT, limits) * HEALTH_UNIT;
    }

    /// 0 for a rule that is off.
    fn switch<T: Value>(&mut self, whose: &Whose, field: &str, value: &mut T) {
        self.number(whose, field, Unit::Switch, value, (0, 1));
    }
}

/// The shortest and the longest time that can be set for a piece of work.
const WORK: (i32, i32) = (100, 600_000);
/// The same for what a building does without a worker.
const TURN: (i32, i32) = (100, 30_000);

fn walk(n: &mut Numbers, ask: &mut Ask) {
    let mut walk = Walk { ask };
    let w = &mut walk;
    for &kind in BuildingKind::ALL.iter().filter(|k| **k != BuildingKind::StoneMine) {
        building(w, n, kind);
    }
    for &kind in MovableKind::ALL.iter().filter(|&&k| is_listed(k)) {
        person(w, n, kind);
    }
    // the donkey with the white flag is the same
    let donkey = n.people[MovableKind::Donkey.index()];
    let other = &mut n.people[MovableKind::WhiteflaggedDonkey.index()];
    (other.step, other.health, other.armour) = (donkey.step, donkey.health, donkey.armour);
    for &spell in Spell::ALL {
        magic(w, n, spell);
    }
    start(w, n);
    general(w, n);
}

fn building(w: &mut Walk, n: &mut Numbers, kind: BuildingKind) {
    use BuildingKind as K;
    let whose = Whose::building(kind);
    for &people in People::ALL {
        if let Some(data) = data::building(people, kind) {
            costs(w, &whose.of_people(people), data, &mut n.tribes[people.index()].build[kind.index()]);
        }
    }
    let house = &mut n.houses[kind.index()];
    if let Some(tower) = tower_number(kind) {
        for &people in People::ALL {
            garrison(w, &whose.of_people(people), &mut n.tribes[people.index()].garrisons[tower]);
        }
        w.fields(&whose, "territory", &mut house.territory, (5, 80));
        w.health(&whose, "door", &mut house.door, (1, 10_000));
    }
    w.health(&whose, "health", &mut house.health, (1, 10_000));
    if house.sight > 0 {
        w.fields(&whose, "sight", &mut house.sight, (1, 100));
    }
    if house.residents > 0 {
        w.pieces(&whose, "residents", &mut house.residents, (1, 250));
    }
    for (good, amount) in house.input.iter_mut().flatten() {
        w.pieces(&whose, &format!("input.{}", good_word(*good)), amount, (1, STACK_SIZE as i32));
    }
    for share in n.shares.iter_mut().filter(|s| s.kind == kind) {
        let whose = share.people.map_or_else(|| whose.clone(), |people| whose.of_people(people));
        w.percent(&whose, &format!("share.{}", good_word(share.good)), &mut share.percent, (0, MAX_SHARE as i32));
    }
    if house.output > 0 {
        w.pieces(&whose, "output", &mut house.output, (1, STACK_SIZE as i32));
    }
    let pause = match kind {
        K::BigTemple => (1000, 3_600_000),
        _ if house.residents > 0 => TURN,
        _ => WORK,
    };
    if house.pause > 0 {
        w.time(&whose, "pause", &mut house.pause, pause);
    }
    if house.time > 0 {
        w.time(&whose, "time", &mut house.time, WORK);
    }
    if house.plant_time > 0 {
        w.time(&whose, "time.plant", &mut house.plant_time, WORK);
    }
    // the barrack has an area, too: where new soldiers go
    if house.radius > 0 && kind != K::Barrack {
        w.fields(&whose, "radius", &mut house.radius, (2, 50));
    }
    // whoever has numbers of their own has them besides those of all
    let house = *house;
    // (which those are does not depend on what a base or somebody has changed)
    let usual = usual_house(kind);
    let guests = People::ALL.iter().filter(|p| !p.is_native());
    for (tribe, data) in guests.filter_map(|&p| Some((p, data::building(p, kind)?))) {
        let whose = whose.of_people(tribe);
        let theirs = own_house(data, usual);
        let own = &mut n.tribes[tribe.index()].houses[kind.index()];
        let before = std::mem::replace(own, house);
        if theirs.pause != usual.pause {
            own.pause = before.pause;
            w.time(&whose, "pause", &mut own.pause, pause);
        }
        if theirs.time != usual.time {
            own.time = before.time;
            w.time(&whose, "time", &mut own.time, WORK);
        }
        if theirs.residents != usual.residents {
            own.residents = before.residents;
            w.pieces(&whose, "residents", &mut own.residents, (1, 250));
        }
        if theirs.radius != usual.radius && kind != K::Barrack {
            own.radius = before.radius;
            w.fields(&whose, "radius", &mut own.radius, (2, 50));
        }
    }
    match kind {
        K::CharcoalBurner => {
            w.pieces(&whose, "input.boards", &mut n.charcoal_boards, (1, 40));
            w.pieces(&whose, "input.wood", &mut n.charcoal_logs, (1, 40));
        }
        K::PigFarm => w.time(&whose, "growth", &mut n.pig_growth, (1000, 3_600_000)),
        K::DonkeyFarm => {
            w.time(&whose, "growth", &mut n.donkey_growth, (1000, 3_600_000));
            w.pieces(&whose, "meals", &mut n.donkey_meals, (0, 100));
            w.pieces(&whose, "idle", &mut n.donkeys_idle, (0, 250));
        }
        K::Laboratory => {
            w.pieces(&whose, "amount.max", &mut n.metals, (1, 40));
            w.percent(&whose, "chance", &mut n.metal_chance, (1, 100));
        }
        K::Temple => {
            for &people in People::ALL {
                let offering = &mut n.tribes[people.index()].offering;
                w.points(&whose.of_people(people), "mana", offering, (1, 100));
            }
        }
        K::BigTemple => {
            w.points(&whose, "mana", &mut n.temple_mana, (0, 1000));
            w.pieces(&whose, "priests", &mut n.priests, (0, 250));
        }
        _ => {}
    }
}

/// What a building costs, spread over the stacks around its site as it usually
/// is.
fn costs(w: &mut Walk, whose: &Whose, data: &BuildingData, amounts: &mut [u8; BUILD_STACKS]) {
    let mut has_cost = false;
    for (good, field) in [(Good::Plank, "cost.boards"), (Good::Stone, "cost.stone")] {
        let stacks: Vec<usize> = (0..data.build.len()).filter(|&i| data.build[i].good == good).collect();
        let whole: i32 = stacks.iter().map(|&i| data.build[i].amount as i32).sum();
        if whole == 0 {
            continue;
        }
        let usual: i32 = stacks.iter().map(|&i| amounts[i] as i32).sum();
        // something has to be built
        let least = i32::from(!has_cost);
        has_cost = true;
        let total = w.ask(whose, field, Unit::Pieces, usual, (least, 100));
        if total == usual {
            continue;
        }
        let mut left = total;
        for (nth, &i) in stacks.iter().enumerate() {
            let part = if nth + 1 == stacks.len() { left } else { total * data.build[i].amount as i32 / whole };
            amounts[i] = part as u8;
            left -= part;
        }
    }
}

/// How many stand in a tower. More than usual share the places there are.
fn garrison(w: &mut Walk, whose: &Whose, places: &mut Vec<GarrisonPlace>) {
    let usual = std::mem::take(places);
    let mut is_usual = true;
    let classes = [(SoldierClass::Infantry, "garrison.infantry", 1), (SoldierClass::Bowman, "garrison.bowmen", 0)];
    for (class, field, least) in classes {
        let there: Vec<GarrisonPlace> = usual.iter().copied().filter(|g| g.class == class).collect();
        let count = w.ask(whose, field, Unit::Pieces, there.len() as i32, (least, 20));
        is_usual &= count as usize == there.len();
        places.extend(there.iter().cycle().take(count as usize));
    }
    if is_usual {
        *places = usual; // in their order
    }
}

fn person(w: &mut Walk, n: &mut Numbers, kind: MovableKind) {
    let whose = Whose::person(kind);
    if let Some(i) = soldier_number(kind) {
        let has_them = |p: &&People| kind.arm().is_some_and(|arm| p.soldier(arm, kind.level()) == kind);
        for &people in People::ALL.iter().filter(has_them) {
            w.health(&whose.of_people(people), "health", &mut n.tribes[people.index()].soldiers[i], (1, 10_000));
        }
    }
    let p = &mut n.people[kind.index()];
    w.time(&whose, "step", &mut p.step, (75, 5000));
    if kind.is_controllable() {
        w.fields(&whose, "sight", &mut p.sight, (0, 60));
    }
    if kind.is_attackable() && kind != MovableKind::Donkey && soldier_number(kind).is_none() {
        w.health(&whose, "health", &mut p.health, (1, 10_000));
    }
    if let Some(arm) = kind.arm() {
        w.percent(&whose, "armour", &mut p.armour, (0, 90));
        w.points(&whose, "damage", &mut p.damage, (0, 1000));
        w.time(&whose, "attack.time", &mut p.attack_time, (100, 20_000));
        w.fields(&whose, "range", &mut p.range, (1, 40));
        if kind.shoots() {
            w.fields(&whose, "range.min", &mut p.range_min, (1, 30));
            w.fields(&whose, "range.tower", &mut p.range_tower, (1, 40));
        }
        if arm == Arm::Pikeman && kind.is_special_fighter() {
            skill(w, &whose, p);
        }
    }
    if let Some(i) = People::ALL.iter().position(|&people| MovableKind::machine_of(people) == kind) {
        machine(w, &whose, p, &mut n.machines[i]);
    }
    match kind {
        MovableKind::Bricklayer => w.time(&whose, "time", &mut n.builder_time, (1200, 240_000)),
        MovableKind::Digger => w.time(&whose, "time", &mut n.digger_time, (100, 20_000)),
        MovableKind::Pioneer => {
            w.time(&whose, "time", &mut n.pioneer_time, (100, 60_000));
            w.fields(&whose, "radius", &mut n.pioneer_radius, (2, 60));
        }
        MovableKind::Geologist => {
            w.time(&whose, "time", &mut n.geologist_time, (200, 60_000));
            w.fields(&whose, "radius", &mut n.geologist_radius, (2, 60));
        }
        MovableKind::Thief => {
            w.time(&whose, "time", &mut n.thief_time, (100, 60_000));
            w.fields(&whose, "radius", &mut n.thief_radius, (2, 60));
            w.percent(&whose, "step.loaded", &mut n.thief_loaded, (50, 500));
        }
        MovableKind::Mage => {
            w.time(&whose, "time", &mut n.mage_time, (100, 60_000));
            w.fields(&whose, "range", &mut n.mage_range, (1, 40));
        }
        MovableKind::Donkey => w.pieces(&whose, "load", &mut n.donkey_load, (1, 20)),
        MovableKind::Ferry | MovableKind::CargoShip => {
            for &people in People::ALL {
                ship(w, &whose.of_people(people), &mut n.tribes[people.index()], is_ferry(kind));
            }
        }
        _ => {}
    }
}

/// What the fighters of the peoples from The Settlers IV can do.
fn skill(w: &mut Walk, whose: &Whose, p: &mut Person) {
    if p.door != 100 {
        w.percent(whose, "damage.door", &mut p.door, (0, 1000));
    }
    if p.stun > 0 {
        w.percent(whose, "stun", &mut p.stun, (0, 100));
        w.time(whose, "stun.time", &mut p.stun_time, (100, 60_000));
    }
    if p.splash > 0 {
        w.percent(whose, "damage.splash", &mut p.splash, (0, 1000));
    }
    if p.heal > 0 {
        w.points(whose, "heal", &mut p.heal, (0, 1000));
    }
}

fn machine(w: &mut Walk, whose: &Whose, p: &mut Person, m: &mut Machine) {
    w.points(whose, "damage", &mut p.damage, (0, 10_000));
    w.time(whose, "attack.time", &mut p.attack_time, (200, 60_000));
    w.fields(whose, "range", &mut p.range, (1, 60));
    w.fields(whose, "range.min", &mut p.range_min, (0, 30));
    // the stacks at the hall hold no more
    let limits = (0, STACK_SIZE as i32);
    // (a base may do without a good, which stays in the list)
    for (good, amount) in m.cost.iter_mut().filter(|c| **c != NO_GOOD) {
        w.pieces(whose, &format!("cost.{}", good_word(*good)), amount, limits);
    }
    w.time(whose, "time", &mut m.time, (1000, 3_600_000));
    for (good, amount) in m.ammo_cost.iter_mut().filter(|c| **c != NO_GOOD) {
        w.pieces(whose, &format!("ammo.cost.{}", good_word(*good)), amount, limits);
    }
    if m.mana > 0 {
        w.points(whose, "mana", &mut m.mana, (1, 100));
    } else {
        w.time(whose, "ammo.time", &mut m.ammo_time, WORK);
        w.pieces(whose, "ammo.output", &mut m.ammo_output, (1, 100));
        w.pieces(whose, "ammo.store", &mut m.ammo_store, (1, 250));
        w.pieces(whose, "load", &mut m.load, (0, 250));
    }
    w.points(whose, "damage.people", &mut m.damage_people, (0, 10_000));
    w.fields(whose, "damage.radius", &mut m.radius, (0, 10));
    w.fields(whose, "scatter", &mut m.scatter, (0, 20));
    w.time(whose, "shot.step", &mut m.flight, (0, 200));
    w.percent(whose, "hit.chance", &mut m.hit_chance, (0, 100));
}

fn ship(w: &mut Walk, whose: &Whose, tribe: &mut Tribe, is_ferry: bool) {
    let [planks, iron] = &mut tribe.ships[usize::from(!is_ferry)];
    w.pieces(whose, "cost.boards", planks, (1, 100));
    w.pieces(whose, "cost.iron", iron, (0, 100));
    if is_ferry {
        w.pieces(whose, "seats", &mut tribe.seats, (1, 100));
    } else {
        w.pieces(whose, "stacks", &mut tribe.stacks, (1, 20));
    }
}

fn magic(w: &mut Walk, n: &mut Numbers, spell: Spell) {
    let whose = Whose::spell(spell);
    let m = &mut n.spells[spell as usize];
    w.points(&whose, "mana", &mut m.mana, (0, 1000));
    if m.radius > 0 {
        w.fields(&whose, "radius", &mut m.radius, (1, 60));
    }
    if m.limit > 0 {
        w.pieces(&whose, "limit", &mut m.limit, (1, 500));
    }
    if m.duration > 0 {
        w.time(&whose, "duration", &mut m.duration, (1000, 3_600_000));
    }
    match spell {
        Spell::Defeatism | Spell::IncreaseMorale | Spell::MotivateSwordsman | Spell::Bloodlust => {
            w.percent(&whose, "strength", &mut m.percent, (0, 1000));
        }
        Spell::Shield => w.percent(&whose, "damage.taken", &mut m.percent, (0, 100)),
        Spell::GreenThumb => w.percent(&whose, "growth.time", &mut m.percent, (5, 100)),
        Spell::CurseMountain => w.percent(&whose, "rest", &mut m.percent, (0, 100)),
        Spell::SummonFish => w.percent(&whose, "fish", &mut m.percent, (1, 100)),
        Spell::FortifyDoors => w.percent(&whose, "door", &mut m.percent, (0, 1000)),
        Spell::MoreResources => w.percent(&whose, "more", &mut m.percent, (0, 1000)),
        Spell::RestockMines => w.pieces(&whose, "food", &mut m.percent, (1, 250)),
        _ => {}
    }
    if m.attack_time > 0 {
        w.percent(&whose, "attack.time", &mut m.attack_time, (10, 100));
    }
    if m.damage > 0 {
        w.points(&whose, "damage", &mut m.damage, (0, 10_000));
    }
}

/// People a player can begin with. All others learn their trade.
const FIRST_PEOPLE: [MovableKind; 14] = {
    use MovableKind::*;
    [
        Bearer, Digger, Bricklayer, Miner, Smith, Swordsman1, Pikeman1, Bowman1, Pioneer, Geologist, Thief, Mage,
        Donkey, Stonecutter,
    ]
};

fn start(w: &mut Walk, n: &mut Numbers) {
    for (weapon, share) in Good::ALL_WEAPONS.into_iter().zip(&mut n.weapon_shares) {
        w.percent(&Whose::good(weapon), "share", share, (0, MAX_SHARE as i32));
    }
    for (&good, stored) in Good::droppable().iter().zip(&mut n.stored) {
        w.switch(&Whose::good(good), "stored", stored);
    }
    for (start, field) in n.start.iter_mut().zip(["start.low", "start.normal", "start.high"]) {
        for &good in Good::droppable() {
            let is_it = |p: &(Good, u8)| p.0 == good;
            let usual: i32 = start.goods.iter().filter(|p| is_it(p)).map(|p| p.1 as i32).sum();
            let count = w.ask(&Whose::good(good), field, Unit::Pieces, usual, (0, 200));
            if count == usual {
                continue;
            }
            let at = start.goods.iter().position(|p| is_it(p)).unwrap_or(start.goods.len());
            start.goods.retain(|p| !is_it(p));
            let size = STACK_SIZE as i32;
            let piles = (0..(count + size - 1) / size).map(|i| (good, (count - i * size).min(size) as u8));
            start.goods.splice(at..at, piles.collect::<Vec<_>>());
        }
        for kind in FIRST_PEOPLE {
            let found = start.people.iter().position(|p| p.0 == kind);
            let usual = found.map_or(0, |i| start.people[i].1 as i32);
            let count = w.ask(&Whose::person(kind), field, Unit::Pieces, usual, (0, 200)) as u8;
            match found {
                Some(i) => start.people[i].1 = count,
                None if count > 0 => start.people.push((kind, count)),
                None => {}
            }
        }
    }
}

fn general(w: &mut Walk, n: &mut Numbers) {
    let g = &Whose::general();
    w.fields(g, "buildings.sight", &mut n.empty_sight, (1, 60));
    let mut sight = n.people[MovableKind::Bearer.index()].sight;
    w.fields(g, "settlers.sight", &mut sight, (0, 60));
    for &kind in MovableKind::ALL.iter().filter(|k| k.needs_own_ground()) {
        n.people[kind.index()].sight = sight;
    }
    w.fields(g, "soldiers.sight", &mut n.soldier_sight, (2, 60));
    w.fields(g, "towers.sight", &mut n.tower_sight, (2, 80));
    w.fields(g, "towers.call", &mut n.call_radius, (1, 500));
    w.time(g, "arrows.step", &mut n.arrow_time, (1, 200));
    w.percent(g, "strength.home", &mut n.home_strength, (0, 1000));
    w.pieces(g, "mines.favourite", &mut n.favourite_food, (1, 200));
    w.pieces(g, "mines.other", &mut n.other_food, (1, 200));
    w.pieces(g, "mines.free", &mut n.free_work, (0, 200));
    w.pieces(g, "mines.stack", &mut n.mine_stack, (1, STACK_SIZE as i32));
    w.fields(g, "mines.radius", &mut n.mine_radius, (0, 10));
    w.pieces(g, "mines.full", &mut n.mine_full, (0, 255));
    w.percent(g, "resources.ore", &mut n.ore, (1, 200));
    w.percent(g, "resources.fish", &mut n.fish, (1, 200));
    w.pieces(g, "weapons.stock", &mut n.weapon_stock, (0, 200));
    w.percent(g, "bearers.kept", &mut n.kept_bearers, (0, 100));
    w.time(g, "settlers.lift", &mut n.lift_time, (50, 5000));
    w.percent(g, "mountains.step", &mut n.mountain_step, (50, 500));
    w.percent(g, "trails.step", &mut n.trail_step, (50, 500));
    w.fields(g, "buildings.gap", &mut n.gap, (0, 5));
    w.pieces(g, "sites.diggers", &mut n.site_diggers, (0, 20));
    w.time(g, "doors.calm", &mut n.door_calm, (0, 600_000));
    w.time(g, "doors.mend", &mut n.door_mend, (0, 3_600_000));
    w.time(g, "buildings.mend", &mut n.building_mend, (0, 600_000));
    w.percent(g, "spells.increase", &mut n.spell_increase, (0, 200));
    for (i, price) in n.promotions.iter_mut().enumerate() {
        w.points(g, &format!("promotion.mana.{}", i + 1), price, (0, 1000));
    }
    let fields = [
        "growth.trees", "growth.crops", "growth.wine", "growth.rice", "growth.hives", "growth.agaves", "growth.sunflowers",
    ];
    for ((field, time), usual) in fields.into_iter().zip(&mut n.growth).zip(GROWTH) {
        w.time(g, field, time, (usual as i32 / 20, usual as i32 * 10));
    }
}
