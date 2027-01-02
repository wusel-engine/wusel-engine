//! The numbers people can change: what a building costs, how fast a swordsman
//! walks, how many priests a temple sends out.
//!
//! [`walk`] goes over all of them once, always in the same order. [`stats`]
//! uses it to list them, [`Rules::with_changes`] to change them, so a number
//! cannot be in the list without taking effect. Most of them come from the
//! game's files and are changed in the copy a match plays with; what the files
//! do not have is in [`Numbers`].

use crate::ids::{building, house};
use crate::military::bt;
use crate::rules::Rules;
use crate::start_goods::{Kind, Starts};
use std::sync::Arc;
use wusel_formats::cfg::{Config, Value};
use wusel_formats::defines::{self, BUILDING_TYPES, SETTLER_TYPES, VEHICLE_TYPES};
use wusel_formats::gamedata::{BuildingInfo, JobNode, SettlerInfo, SoldierSpot, VehicleInfo};
use wusel_formats::own;
use wusel_stats::{Changes, Stat, Subject, Unit};

/// Settler types, the ones the engine adds included.
pub const SETTLERS: usize = 87;
const BUILDINGS: usize = 87;
/// Those of the game's files and the engine's own.
const TRIBES: usize = 9;

/// Which cells a fighter looks at, in rings around him.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reach {
    /// He hits from this distance ...
    pub first: i32,
    /// ... to this one,
    pub last: i32,
    /// and goes for enemies up to here.
    pub sight: i32,
}

/// What a recruit costs in the barracks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recruit {
    pub weapon: i32,
    pub gold: i32,
    pub armor: i32,
}

/// The Dark Tribe as people and computer players have it (`dark/full.rs`): what it costs and what it
/// begins with. Lists of five go by `dark::full::UNITS`: swordsman, bowman, shaman, dark gardener, slave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DarkNumbers {
    /// Price in mana and ticks until one is trained.
    pub mana: [i32; 5],
    pub time: [i32; 5],
    /// What everybody begins with at few, medium and many goods.
    pub start: [[i32; 3]; 5],
    pub start_mana: [i32; 3],
    /// Swordsmen and bowmen: all of them to level 2, and to level 3.
    pub level: [[i32; 2]; 2],
    pub farm: i32,
    pub hall: i32,
    pub fortress: i32,
    pub kopter: i32,
    /// Mana a farm with three slaves makes in a minute.
    pub farm_minute: i32,
}

impl DarkNumbers {
    const fn original() -> Self {
        DarkNumbers {
            mana: [25, 30, 45, 100, 5],
            time: [42, 42, 112, 42, 28],
            start: [[6, 10, 15], [2, 4, 8], [0, 0, 0], [2, 3, 4], [6, 12, 18]],
            start_mana: [70, 130, 260],
            level: [[300, 900]; 2],
            farm: 25,
            hall: 100,
            fortress: 150,
            kopter: 250,
            farm_minute: 15,
        }
    }
}

/// The changeable numbers that no file of the game has. [`ORIGINAL`] has the
/// values of the original game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Numbers {
    /// The balance that all others begin with, 0: none.
    pub balance: i32,
    /// By settler type: ticks for one field.
    pub step: [i32; SETTLERS],
    /// Carriers and donkeys on a trodden path and on a paved road.
    pub step_path: i32,
    pub step_road: i32,
    /// By settler type: length of an attack in percent of its animation.
    pub attack_time: [i32; SETTLERS],
    pub reach: [Reach; SETTLERS],
    pub recruit: [Recruit; SETTLERS],
    /// By level: damage next to a catapultist's target in percent.
    pub splash: [i32; 3],
    pub splash_radius: i32,
    /// By level: how often a blowgun freezes in percent, and for how long.
    pub freeze: [i32; 3],
    pub freeze_ticks: i32,
    /// By level: how much harder a slinger hits bowmen, in percent.
    pub versus: [i32; 3],
    /// By level: damage of a fire lance next to its target in percent.
    pub flame: [i32; 3],
    /// By level: how often a net catches somebody, in percent.
    pub net: [i32; 3],
    /// How far around a standard bearer everybody heals.
    pub standard_radius: i32,
    /// By settler type: how far he drives the fog away.
    pub view: [i32; SETTLERS],
    /// By level: damage of an axe warrior to buildings, -1 = as to everybody.
    pub siege: [i32; 3],
    /// Up to this distance from the target it is the whole splash damage, beyond it half of it.
    pub splash_near: i32,
    /// Does the fighting strength of a player count for his medics, and for his machines?
    pub medics_strength: i32,
    pub machines_strength: i32,
    /// Do blowgunners, catapultists and medics go for ships and machines, too?
    pub shooters_machines: i32,

    /// By building type: pieces a worker puts down at once.
    pub output: [i32; BUILDINGS],
    /// The armour of buildings is a part of every hit, in 256ths, instead of points.
    pub armor_share: i32,
    /// Building sites can be attacked, and their health grows with the work.
    pub sites_attacked: i32,
    /// Logs that a charcoal maker burns for his coal.
    pub charcoal_input: i32,
    /// Foals a ranch keeps before it gives a donkey away.
    pub young_donkeys: i32,
    /// Percent of the mana of a big temple that is gone with it.
    pub temple_loss: i32,
    /// How far a lookout tower notices enemies, and if it is all of them.
    pub alarm_radius: i32,
    pub alarm_all: i32,
    /// Rings of land around a small tower, a big tower and a castle.
    pub territory: [i32; 3],
    pub barracks_ticks: i32,
    pub priests: i32,
    pub donkey_chance: i32,
    pub fisher_miss: i32,
    pub lookout_sight: i32,
    /// Attempts a mine has from its favourite food and from the other two.
    pub meal_favourite: i32,
    pub meal_other: i32,

    /// Places of a pile.
    pub pile: i32,
    pub settler_limit: i32,
    pub residence_ticks: i32,
    pub start_beds: i32,
    pub start_diggers: i32,
    pub start_builders: i32,
    pub work_per_unit: i32,
    pub levelling_sites: i32,
    /// Updates (of 31 ticks) per stage of growth.
    pub tree_stage: i32,
    pub crop_stage: i32,
    /// Vines, -1 = like all crops.
    pub vine_stage: i32,
    pub hive_stage: i32,

    pub tower_range: i32,
    pub tower_repair: i32,

    /// Probes after which a geologist is done, 0 = when there is no room for more signs.
    pub geologist_probes: i32,
    /// How far these see from where they stand when they look for the next cell.
    pub geologist_radius: i32,
    pub pioneer_radius: i32,
    pub gardener_radius: i32,
    pub thief_radius: i32,
    pub saboteur_radius: i32,
    pub saboteur_ticks: i32,
    /// How far beside the place at a building a saboteur may stand.
    pub saboteur_reach: i32,
    /// Does a thief who is hurt drop what he carries?
    pub thief_drops: i32,

    /// By vehicle type.
    pub vehicle_step: [i32; 6],
    pub vehicle_range: [i32; 6],
    pub vehicle_view: [i32; 6],
    /// Do machines of war shoot at every building, or at towers only?
    pub machines_all: i32,
    pub shots_per_good: i32,
    /// By tribe and vehicle type, -1 = as many as for all.
    pub shots: [[i32; 6]; TRIBES],
    pub ferry_load: i32,
    /// Allies may board, whatever was agreed.
    pub ferry_allies: i32,
    pub cart_load: i32,
    pub donkey_load: i32,
    /// What donkeys, carts and trade ships bring is put down beside the market place or port, so they
    /// set out even when it is full; donkeys and carts have a place of their own to arrive at.
    pub trade_outside: i32,
    /// Working areas may lie as far away as one likes, on any land.
    pub work_anywhere: i32,
    /// 0: as many piles as the file says.
    pub ship_load: i32,
    pub founding_pioneers: i32,
    pub founding_carriers: i32,
    /// Boards, stones, hammers.
    pub founding_cargo: [i32; 3],
    pub founding_recycled: i32,

    pub hammer_damage: i32,
    /// By tribe and spell: the price grows by so many percent, and at most by these; -1 = as for all.
    pub increase: [[i32; 8]; TRIBES],
    pub increase_max: [[i32; 8]; TRIBES],
    /// Stones in a heap that falls from the sky: at least, at most.
    pub stone_heap: [i32; 2],
    /// What a spell adds to a place in the mountains, 0 = by chance.
    pub ore_fixed: i32,
    /// It fills empty places as well.
    pub ore_empty: i32,
    /// Do strong gates, food for mines and invisibility help allies, too?
    pub spells_allies: i32,
    /// Do the spells that shield, move, convert and pacify soldiers reach priests, too?
    pub spells_priests: i32,
    /// Gifts of goods fall on rock and beach as well.
    pub gifts_rock: i32,
    /// The spell that changes land takes away what grows or stands there, and paths; that of the Vikings
    /// changes desert and mud, and flowers grow there.
    pub land_cleared: i32,
    /// Converted special soldiers become swordsmen and bowmen of the same level.
    pub convert_normal: i32,
    /// Lightning strikes soldiers before thieves and the like.
    pub lightning_soldiers: i32,
    /// Special soldiers who shoot become butterflies as well.
    pub butterflies_special: i32,
    /// What leaders and special soldiers leave behind when they go home in peace: the weapon of whoever
    /// owns the land, sword and armour.
    pub peace_weapons: i32,
    /// Those who fight at close range become invisible first.
    pub invisible_first: i32,
    pub oracle_ticks: i32,

    pub kopter_step: i32,
    pub kopter_load: i32,
    pub temple_min_mana: i32,
    pub strike_damage: i32,
    pub dark: DarkNumbers,
}

pub static ORIGINAL: Numbers = Numbers::original();

impl Default for Numbers {
    fn default() -> Self {
        Self::original()
    }
}

impl Numbers {
    pub const fn original() -> Self {
        let melee = Reach { first: 1, last: 1, sight: 13 };
        let mut n = Numbers {
            balance: 0,
            step: [9; SETTLERS],
            step_path: 8,
            step_road: 7,
            attack_time: [100; SETTLERS],
            reach: [melee; SETTLERS],
            recruit: [Recruit { weapon: 1, gold: 0, armor: 0 }; SETTLERS],
            splash: [55, 65, 75],
            splash_radius: 4,
            freeze: [55, 65, 75],
            freeze_ticks: 20,
            versus: [100; 3],
            flame: [50, 60, 70],
            net: [45, 55, 65],
            standard_radius: 3,
            view: [15; SETTLERS],
            siege: [-1; 3],
            splash_near: 2,
            medics_strength: 1,
            machines_strength: 1,
            shooters_machines: 0,
            output: [1; BUILDINGS],
            armor_share: 0,
            sites_attacked: 0,
            charcoal_input: 6,
            young_donkeys: 3,
            temple_loss: 0,
            alarm_radius: 32,
            alarm_all: 0,
            territory: [34, 36, 40],
            barracks_ticks: 13,
            priests: 10,
            donkey_chance: 25,
            fisher_miss: 33,
            lookout_sight: 45,
            meal_favourite: 10,
            meal_other: 2,
            pile: 8,
            settler_limit: 2500,
            residence_ticks: 57,
            start_beds: 10,
            start_diggers: 5,
            start_builders: 5,
            work_per_unit: 200,
            levelling_sites: 30,
            tree_stage: 40,
            crop_stage: 30,
            vine_stage: -1,
            hive_stage: 20,
            tower_range: 20,
            tower_repair: 33,
            geologist_probes: 0,
            geologist_radius: 34,
            pioneer_radius: 17,
            gardener_radius: 30,
            thief_radius: 5,
            saboteur_radius: 21,
            saboteur_ticks: 0,
            saboteur_reach: 0,
            thief_drops: 0,
            // -, warship, ferry, transport ship, war machine, cart
            vehicle_step: [8; 6],
            vehicle_range: [20; 6],
            vehicle_view: [20, 25, 25, 25, 20, 20],
            machines_all: 0,
            shots_per_good: 4,
            shots: [[-1; 6]; TRIBES],
            ferry_load: 15,
            ferry_allies: 0,
            cart_load: 48,
            donkey_load: 16,
            trade_outside: 0,
            work_anywhere: 0,
            ship_load: 0,
            founding_pioneers: 8,
            founding_carriers: 2,
            founding_cargo: [4, 8, 2],
            founding_recycled: 5,
            hammer_damage: 300,
            increase: [[-1; 8]; TRIBES],
            increase_max: [[-1; 8]; TRIBES],
            stone_heap: [8, 11],
            ore_fixed: 0,
            ore_empty: 0,
            spells_allies: 0,
            spells_priests: 0,
            gifts_rock: 0,
            land_cleared: 0,
            convert_normal: 0,
            lightning_soldiers: 0,
            butterflies_special: 0,
            peace_weapons: 0,
            invisible_first: 0,
            oracle_ticks: 600,
            kopter_step: 5,
            kopter_load: 20,
            temple_min_mana: 10,
            strike_damage: 255,
            dark: DarkNumbers::original(),
        };
        n.view[crate::specialists::THIEF as usize] = 25;
        let mut i = 0;
        while i < 3 {
            n.step[29 + i] = 7;
            // swordsmen, bowmen and the four special soldiers by level
            n.recruit[29 + i].gold = i as i32;
            n.recruit[32 + i].gold = i as i32;
            n.recruit[35 + i].gold = i as i32;
            n.recruit[38 + i].gold = i as i32;
            n.recruit[41 + i].gold = i as i32;
            n.recruit[61 + i].gold = i as i32;
            // those of the engine's own tribes
            n.recruit[71 + i].gold = i as i32;
            n.recruit[74 + i].gold = i as i32;
            n.recruit[77 + i].gold = i as i32;
            n.recruit[80 + i].gold = i as i32;
            n.reach[71 + i] = Reach { first: 3, last: 9, sight: 15 };
            n.reach[74 + i] = Reach { first: 1, last: 3, sight: 13 };
            n.reach[77 + i] = Reach { first: 1, last: 5, sight: 13 };
            n.reach[32 + i] = Reach { first: 4, last: 13, sight: 15 };
            n.reach[38 + i] = Reach { first: 1, last: 2, sight: 13 };
            n.reach[41 + i] = Reach { first: 3, last: 8, sight: 13 };
            n.reach[61 + i] = Reach { first: 4, last: 10, sight: 15 };
            i += 1;
        }
        n.recruit[SQUAD_LEADER as usize] = Recruit { weapon: 1, gold: 3, armor: 1 };
        n
    }

    /// Ticks for one field. Swordsmen are quick in a fight only; all other
    /// walks of theirs take 9 parts of 7.
    pub fn step_ticks(&self, stype: u16, fighting: bool) -> u8 {
        let t = self.step.get(stype as usize).copied().unwrap_or(9);
        let t = if (29..=31).contains(&stype) && !fighting { t * 9 / 7 } else { t };
        t.clamp(1, 255) as u8
    }

    /// Length of an attack whose animation takes `frames` ticks.
    pub fn attack_ticks(&self, stype: u16, frames: u32) -> u32 {
        let percent = self.attack_time.get(stype as usize).copied().unwrap_or(100);
        (frames * percent as u32 / 100).max(1)
    }

    pub fn output(&self, btype: u16) -> u8 {
        self.output.get(building::canonical(btype) as usize).copied().unwrap_or(1) as u8
    }

    /// Entries of the spiral a military building claims.
    pub fn territory_entries(&self, btype: u16) -> usize {
        // the original's claims end within a ring
        let (k, original) = match btype {
            bt::SMALL_TOWER => (0, 3499),
            bt::BIG_TOWER => (1, 3999),
            bt::CASTLE => (2, 4999),
            _ => return 0,
        };
        let r = self.territory[k];
        if r == ORIGINAL.territory[k] { original } else { (3 * r * (r + 1)) as usize }
    }

    /// The farthest field of that claim.
    pub fn territory_reach(&self, btype: u16) -> i32 {
        let (k, original) = match btype {
            bt::SMALL_TOWER => (0, 37),
            bt::BIG_TOWER => (1, 40),
            bt::CASTLE => (2, 44),
            _ => return 0,
        };
        let r = self.territory[k];
        // a ring of the spiral is round: up to a tenth farther in fields
        if r == ORIGINAL.territory[k] { original } else { r + r / 10 + 1 }
    }

    /// Entries of the spiral a thief searches.
    pub fn thief_entries(&self) -> usize {
        let r = self.thief_radius;
        if r == ORIGINAL.thief_radius { 80 } else { (3 * r * (r + 1)) as usize }
    }

    /// Shots a piece of ammunition gives a vehicle of this tribe that holds `max`.
    pub fn shots_per_good(&self, tribe: u8, vtype: u8, max: u16) -> u16 {
        let own = self.shots.get(usize::from(tribe)).and_then(|t| t.get(usize::from(vtype))).filter(|n| **n >= 0);
        // more than it holds: it could never load
        (*own.unwrap_or(&self.shots_per_good) as u16).min(max).max(1)
    }

    /// Updates per stage of a crop.
    pub fn crop_stage(&self, obj: u16) -> i32 {
        if self.vine_stage >= 0 && obj == crate::ids::object::GRAPE { self.vine_stage } else { self.crop_stage }
    }

    /// What a founding cart has to load: good, pieces.
    pub fn founding_goods(&self) -> [(u8, u8); 3] {
        let [boards, stones, hammers] = self.founding_cargo.map(|n| n as u8);
        [(crate::ids::good::BOARD, boards), (crate::ids::good::STONE, stones), (crate::ids::good::HAMMER, hammers)]
    }

    pub fn recruit(&self, stype: u16) -> Recruit {
        let r = self.recruit.get(stype as usize).copied().unwrap_or(Recruit { weapon: 1, gold: 0, armor: 0 });
        // a pile has to hold what one soldier needs
        Recruit { weapon: r.weapon.min(self.pile), gold: r.gold.min(self.pile), armor: r.armor.min(self.pile) }
    }
}

impl crate::game::Game {
    /// The changeable numbers of this game.
    pub fn numbers(&self) -> &Numbers {
        self.rules.as_ref().map_or(&ORIGINAL, |r| &r.numbers)
    }
}

const SQUAD_LEADER: u16 = crate::military::SQUAD_LEADER;
const AXE_WARRIOR: u16 = 38;
const DARK: usize = crate::military::DARK_TRIBE as usize;

/// Building types and their part of a number's name. For ever.
const BUILDING_WORDS: &[(u16, &str)] = &[
    (1, "woodcutter"),
    (2, "forester"),
    (3, "sawmill"),
    (4, "stonecutter"),
    (5, "waterworks"),
    (6, "fisher"),
    (7, "hunter"),
    (8, "slaughterhouse"),
    (9, "mill"),
    (10, "bakery"),
    (11, "grainfarm"),
    (12, "animalranch"),
    (13, "donkeyranch"),
    (14, "stonemine"),
    (15, "ironmine"),
    (16, "goldmine"),
    (17, "coalmine"),
    (18, "sulfurmine"),
    (19, "goldsmelter"),
    (20, "ironsmelter"),
    (21, "toolsmith"),
    (22, "weaponsmith"),
    (23, "vehiclehall"),
    (24, "barracks"),
    (25, "charcoalmaker"),
    (27, "healer"),
    (28, "ammomaker"),
    (33, "marketplace"),
    (34, "storage"),
    (35, "vineyard"),
    (36, "agavefarm"),
    (37, "tequilamaker"),
    (38, "beekeeper"),
    (39, "meadmaker"),
    (40, "smallresidence"),
    (41, "mediumresidence"),
    (42, "bigresidence"),
    (43, "smalltemple"),
    (44, "bigtemple"),
    (45, "lookouttower"),
    (46, "smalltower"),
    (47, "bigtower"),
    (48, "castle"),
    (49, "mushroomfarm"),
    (50, "darktemple"),
    (51, "fortress"),
    (52, "port"),
    (58, "shipyard"),
    (64, "eyecatcher1"),
    (65, "eyecatcher2"),
    (66, "eyecatcher3"),
    (67, "eyecatcher4"),
    (68, "eyecatcher5"),
    (69, "eyecatcher6"),
    (70, "eyecatcher7"),
    (71, "eyecatcher8"),
    (72, "eyecatcher9"),
    (73, "eyecatcher10"),
    (74, "eyecatcher11"),
    (75, "eyecatcher12"),
    (80, "manacopterhall"),
    (81, "oilmaker"),
    (82, "sunflowerfarm"),
    (building::BREWERY, "brewery"),
    (building::RICEFARM, "ricefarm"),
    (building::DISTILLERY, "distillery"),
    (building::LABORATORY, "laboratory"),
];

/// Soldiers and who has them: type of the first level, name, levels, tribes.
const SOLDIER_WORDS: &[(u16, &str, u16, &[u8])] = &[
    (29, "swordsman", 3, &[0, 1, 2, 3, 4, 5, 6, 7, 8]),
    (32, "bowman", 3, &[0, 1, 2, 3, 4, 5, 6, 7, 8]),
    (35, "medic", 3, &[0]),
    (38, "axewarrior", 3, &[1]),
    (41, "blowgunner", 3, &[2]),
    (61, "catapultist", 3, &[4]),
    (crate::folk::SLINGER, "slinger", 3, &[5]),
    (crate::folk::FIRELANCER, "firelancer", 3, &[6]),
    (crate::folk::NETTHROWER, "netthrower", 3, &[7]),
    (crate::folk::STANDARDBEARER, "standardbearer", 3, &[8]),
    (SQUAD_LEADER, "squadleader", 1, &[0, 1, 2, 4, 5, 6, 7, 8]),
    (45, "priest", 1, &[0, 1, 2, 4, 5, 6, 7, 8]),
    (54, "shaman", 1, &[3]),
];

/// Everybody else with a walking speed of his own.
const CIVILIAN_WORDS: &[(u16, &str)] = &[
    (2, "digger"),
    (3, "builder"),
    (46, "saboteur"),
    (47, "pioneer"),
    (48, "thief"),
    (49, "geologist"),
    (50, "gardener"),
    (52, "darkgardener"),
    (53, "mushroomfarmer"),
    (55, "slave"),
];

const VEHICLE_WORDS: [(u8, &str); 5] =
    [(1, "warship"), (2, "ferry"), (3, "transportship"), (4, "warmachine"), (5, "cart")];

/// The spells by number; [`Stat::of`] is `SPELL_0` to `SPELL_7`.
pub const SPELL_WORDS: [&str; 8] = [
    "giftspell",
    "convertspell",
    "foodspell",
    "terrainspell",
    "defencespell",
    "attackspell",
    "soldierspell",
    "specialspell",
];
/// The tribes with towns and priests: all but the Dark Tribe.
fn civil() -> impl Iterator<Item = u8> {
    [0, 1, 2, 4].into_iter().chain(crate::folk::all().iter().map(|f| f.tribe))
}

/// A tick in the numbers that are changed and kept. It says 71 milliseconds, though a tick is a little longer: balances
/// that are out, savegames, replays and presets have whole numbers of these, and must go on to mean the same ticks.
const TICK: i32 = 71;
/// Ticks between two looks at a resting building, an update of a plant.
const REST: i32 = 14;
const GROWTH: i32 = 31;

type Ask<'a> = dyn FnMut(&Stat) -> i32 + 'a;

/// Whose number it is.
#[derive(Clone, Copy)]
struct Whose<'a> {
    subject: Subject,
    word: &'a str,
    of: &'a str,
    tribe: Option<u8>,
}

/// The whole game's: the number's name is its field.
const GENERAL: Whose<'static> = Whose { subject: Subject::General, word: "", of: "", tribe: None };

struct Walk<'a> {
    ask: &'a mut Ask<'a>,
}

impl Walk<'_> {
    /// The new value, if there is one.
    fn ask(&mut self, w: Whose, field: &str, unit: Unit, original: i32, (min, max): (i32, i32)) -> Option<i32> {
        let name = if w.word.is_empty() { field.to_owned() } else { format!("{}.{field}", w.word) };
        let stat = Stat {
            name,
            old: &[],
            subject: w.subject,
            of: w.of.to_owned(),
            field: field.to_owned(),
            tribe: w.tribe,
            unit,
            original,
            // edited game files may be outside
            min: min.min(original),
            max: max.max(original),
        };
        let v = (self.ask)(&stat);
        (v != original).then_some(v)
    }

    fn int(&mut self, w: Whose, field: &str, unit: Unit, value: &mut i32, limits: (i32, i32)) {
        if let Some(v) = self.ask(w, field, unit, *value, limits) {
            *value = v;
        }
    }

    /// A number kept in steps of `scale` milliseconds, the first `add` of them
    /// hidden. The limits are steps.
    fn time(&mut self, w: Whose, field: &str, value: &mut i32, (scale, add): (i32, i32), (min, max): (i32, i32)) {
        let ms = |steps: i32| (steps + add) * scale;
        if let Some(v) = self.ask(w, field, Unit::Milliseconds, ms(*value), (ms(min), ms(max))) {
            *value = ((v + scale / 2) / scale - add).max(min.min(*value));
        }
    }

    fn ticks(&mut self, w: Whose, field: &str, value: &mut i32, limits: (i32, i32)) {
        self.time(w, field, value, (TICK, 0), limits);
    }

    /// A number of a configuration file. `default` is what the rules take if
    /// the file has none.
    fn config(&mut self, w: Whose, field: &str, unit: Unit, c: &mut Config, (section, key, default): (&str, &str, i32), limits: (i32, i32)) {
        if let Some(v) = self.ask(w, field, unit, c.int(section, key, default).max(0), limits) {
            set(c, section, key, Value::Int(v));
        }
    }
}

fn set(c: &mut Config, section: &str, key: &str, value: Value) {
    c.sections.entry(section.to_owned()).or_default().insert(key.to_owned(), value);
}

fn building_name(id: u16) -> &'static str {
    own::name(BUILDING_TYPES, own::BUILDING_TYPES, id as i32).unwrap_or("")
}

fn settler_name(id: u16) -> &'static str {
    own::name(SETTLER_TYPES, own::SETTLER_TYPES, id as i32).unwrap_or("")
}

/// Every number with its original value.
pub fn stats(rules: &Rules) -> Vec<Stat> {
    let mut list = Vec::new();
    let mut r = rules.original().clone();
    walk(&mut r, &mut |s| {
        list.push(s.clone());
        s.original
    });
    list
}

impl Rules {
    /// The rules as the game's files have them.
    pub fn original(&self) -> &Rules {
        self.original.as_deref().unwrap_or(self)
    }

    /// For tests: take these numbers for original ones.
    #[doc(hidden)]
    pub fn forget_original(&mut self) {
        self.original = None;
    }

    /// The original rules with these changes. The hash covers what differs;
    /// without a difference the rules are the original ones.
    ///
    /// If they name a balance, its numbers and ground plans come first: a change to a number that
    /// the balance already has changes nothing, one back to the original does.
    pub fn with_changes(&self, changes: &Changes) -> Rules {
        let original = self.original();
        let mut r = original.clone();
        let mut hash = original.hash;
        if let Some(b) = wusel_balance::chosen("s4", changes) {
            r.change(&b.changes, &mut hash);
            crate::ground::change(&mut r, &b.grounds, &mut hash);
        }
        r.change(changes, &mut hash);
        r.changes = changes.clone();
        r.animals = Default::default();
        if hash != original.hash {
            r.hash = hash;
            r.original = Some(Arc::new(original.clone()));
        }
        r
    }

    /// Every number as `changes` have it.
    fn change(&mut self, changes: &Changes, hash: &mut u64) {
        walk(self, &mut |s| {
            let v = changes.value(s);
            if v != s.original {
                crate::rules::fnv(hash, s.name.as_bytes());
                crate::rules::fnv(hash, &[s.tribe.unwrap_or(255)]);
                crate::rules::fnv(hash, &v.to_le_bytes());
            }
            v
        });
    }
}

fn walk(r: &mut Rules, ask: &mut Ask) {
    let mut w = Walk { ask };
    let w = &mut w;
    w.int(GENERAL, wusel_balance::KEY, Unit::Balance, &mut r.numbers.balance, (0, 9999));
    for &(id, word) in BUILDING_WORDS {
        buildings(w, r, id, word);
    }
    for &(first, word, levels, tribes) in SOLDIER_WORDS {
        for level in 0..levels {
            let word = if levels == 1 { word.to_owned() } else { format!("{word}{}", level + 1) };
            soldier(w, r, first + level, &word, tribes);
        }
    }
    civilians(w, r);
    for (id, word) in VEHICLE_WORDS {
        vehicle(w, r, id, word);
    }
    dark_tribe(w, r);
    for tribe in civil() {
        for k in 0..8 {
            spell(w, r, tribe as usize, k);
        }
    }
    general(w, r);
    starts(w, r);
}

/// Set a number in a building's data.
type Edit = fn(&mut BuildingInfo, i32);

fn buildings(w: &mut Walk, r: &mut Rules, id: u16, word: &str) {
    let of = building_name(id);
    let all = Whose { subject: Subject::Building, word, of, tribe: None };
    // ports and shipyards have one type for every direction to the sea
    let types: Vec<i32> = (1..BUILDINGS as u16).filter(|&t| building::canonical(t) == id).map(i32::from).collect();
    let mut kind = None;
    for tribe in 0..r.data.buildings.len() {
        let Some(info) = r.data.buildings[tribe].get(&(id as i32)) else { continue };
        kind = kind.or(Some(info.house_kind));
        let whose = Whose { tribe: Some(tribe as u8), ..all };
        let mut edits: Vec<(Edit, i32)> = Vec::new();
        let mut edit = |w: &mut Walk, field: &str, unit: Unit, original: i32, limits: (i32, i32), set: Edit| {
            if let Some(v) = w.ask(whose, field, unit, original, limits) {
                edits.push((set, v));
            }
        };
        if tribe != DARK {
            // the Dark Tribe has no sites
            edit(w, "cost.boards", Unit::Pieces, info.boards, (0, 60), |b, v| b.boards = v);
            edit(w, "cost.stone", Unit::Pieces, info.stone, (0, 60), |b, v| b.stone = v);
            edit(w, "cost.gold", Unit::Pieces, info.gold, (0, 60), |b, v| b.gold = v);
            if bt::is_tower(id) {
                edit(w, "health", Unit::Points, info.hitpoints / 4, (1, 5000), |b, v| b.hitpoints = v * 4);
            } else {
                edit(w, "health", Unit::Points, info.hitpoints, (1, 5000), |b, v| b.hitpoints = v);
            }
            edit(w, "armor", Unit::Points, info.armor, (0, 250), |b, v| b.armor = v);
        }
        let search = matches!(info.house_kind, house::GATHER | house::FARM | house::SIMPLE);
        if (search || id == crate::dark::bt::MUSHROOM_FARM) && info.working_area_radius > 0 {
            edit(w, "radius", Unit::Fields, info.working_area_radius, (3, 30), |b, v| b.working_area_radius = v);
        }
        let rests = matches!(
            info.house_kind,
            house::WORKUP | house::ANIMALRANCH | house::PRODUCTION | house::WORKSHOP | house::GATHER | house::MINE | house::FARM | house::SMALLTEMPLE | house::BIGTEMPLE | house::RESIDENCE
        ) || id == 2;
        if rests {
            // see `RoleState::Rest`: two rounds more than the file says
            let least = if info.house_kind == house::MINE { 4 } else { 0 };
            let mut rounds = info.production_delay.max(least);
            let before = rounds;
            w.time(whose, "pause", &mut rounds, (REST * TICK, 2), (least, 500));
            if rounds != before {
                edits.push((|b, v| b.production_delay = v, rounds));
            }
        }
        if info.house_kind == house::RESIDENCE {
            if let Some(v) = w.ask(whose, "residents", Unit::Pieces, info.dummy, (1, 200)) {
                edits.push((|b, v| b.dummy = v, v));
            }
        }
        if bt::is_tower(id) {
            for (field, top) in [("garrison.swordsmen", false), ("garrison.bowmen", true)] {
                let n = info.soldiers.iter().filter(|s| s.top == top).count() as i32;
                if let Some(v) = w.ask(whose, field, Unit::Pieces, n, (1, 12)) {
                    edits.push(if top { (|b, v| places(&mut b.soldiers, true, v), v) } else { (|b, v| places(&mut b.soldiers, false, v), v) });
                }
            }
        }
        let list = info.anim_lists.first().copied();
        let (mine, door) = (info.house_kind == house::MINE, info.door);
        let bowmen = info.soldiers.iter().filter(|s| s.top).count();
        if let Some(list) = list.or_else(|| r.data.settlers[tribe].get(&info.inhabitant)?.anim_lists.get(1).copied()).filter(|_| mine) {
            work(w, r, whose, list, door);
        }
        for (set, v) in edits {
            for t in &types {
                if let Some(b) = r.data.buildings[tribe].get_mut(t) {
                    set(b, v);
                }
            }
        }
        if id == bt::CASTLE {
            for t in &types {
                if let (Some(b), Some(&(x, y, direction))) = (r.data.buildings[tribe].get_mut(t), ONE_MORE_BOWMAN.get(tribe)) {
                    if let Some(s) = b.soldiers.iter_mut().filter(|s| s.top).nth(bowmen).filter(|_| direction > 0) {
                        *s = SoldierSpot { offset: (x, y), direction, top: true };
                    }
                }
            }
        }
    }
    let Some(kind) = kind else { return };
    let n = &mut r.numbers;
    let puts = matches!(kind, house::WORKUP | house::PRODUCTION | house::GATHER | house::MINE | house::FARM);
    if puts || id == building::ANIMALRANCH {
        w.int(all, "output", Unit::Pieces, &mut n.output[id as usize], (1, 8));
    }
    match id {
        6 => w.int(all, "miss", Unit::Percent, &mut n.fisher_miss, (0, 95)),
        building::DONKEYRANCH => {
            w.int(all, "chance", Unit::Percent, &mut n.donkey_chance, (1, 100));
            w.int(all, "young", Unit::Pieces, &mut n.young_donkeys, (0, 20));
        }
        building::CHARCOALMAKER => w.int(all, "logs", Unit::Pieces, &mut n.charcoal_input, (1, 20)),
        bt::BARRACKS => w.ticks(all, "pause", &mut n.barracks_ticks, (1, 1000)),
        43 => w.config(all, "mana", Unit::Points, &mut r.config, ("MAGIC", "ManaPerDonation", 1), (1, 99)),
        44 => {
            w.config(all, "mana", Unit::Points, &mut r.config, ("MAGIC", "ManaPerBigTemple", 8), (0, 999));
            w.int(all, "priests", Unit::Pieces, &mut n.priests, (0, 200));
            w.int(all, "loss", Unit::Percent, &mut n.temple_loss, (0, 100));
        }
        bt::LOOKOUT => {
            w.int(all, "sight", Unit::Fields, &mut n.lookout_sight, (5, 65));
            w.int(all, "alarm", Unit::Fields, &mut n.alarm_radius, (1, 65));
            w.int(all, "alarm.all", Unit::Switch, &mut n.alarm_all, (0, 1));
        }
        bt::SMALL_TOWER => w.int(all, "territory", Unit::Fields, &mut n.territory[0], (10, 45)),
        bt::BIG_TOWER => w.int(all, "territory", Unit::Fields, &mut n.territory[1], (10, 45)),
        bt::CASTLE => w.int(all, "territory", Unit::Fields, &mut n.territory[2], (10, 45)),
        crate::dark::bt::DARK_TEMPLE => {
            w.int(all, "mana.min", Unit::Points, &mut n.temple_min_mana, (0, 1000));
            w.int(all, "damage", Unit::Points, &mut n.strike_damage, (0, 5000));
        }
        _ => {}
    }
}

/// The time of a piece of work inside the house.
fn work(w: &mut Walk, r: &mut Rules, whose: Whose, list: i32, door: (i32, i32)) {
    let Some(tribe) = whose.tribe else { return };
    let Some(nodes) = r.data.job(tribe.into(), list).map(<[JobNode]>::to_vec).filter(|n| !n.is_empty()) else { return };
    let Some(now) = crate::job::nodes_ticks(r, tribe, &nodes, door) else { return };
    let time = |nodes: &[JobNode]| crate::job::nodes_ticks(r, tribe, nodes, door).unwrap_or(0) as i32;
    let least = time(&in_time(nodes.clone(), 0, door, time));
    let mut ticks = now as i32;
    w.ticks(whose, "work", &mut ticks, (least, now as i32 + 2000));
    if ticks == now as i32 {
        return;
    }
    let nodes = in_time(nodes, ticks, door, time);
    r.data.jobs[usize::from(tribe)].insert(list, nodes);
}

/// A piece of work that takes `ticks`, or as little as it can. First the waiting in it gets longer or
/// shorter; if that is not enough, he goes less far out of the door, and at last he does not walk back.
fn in_time(mut nodes: Vec<JobNode>, ticks: i32, door: (i32, i32), time: impl Fn(&[JobNode]) -> i32) -> Vec<JobNode> {
    use crate::ids::task::{GO_VIRTUAL, WAIT_VIRTUAL};
    let far = |x: i32, y: i32| crate::job::way_ticks(x - door.0, y - door.1);
    let wait = |nodes: &mut Vec<JobNode>, mut more: i32| {
        for n in nodes.iter_mut().filter(|n| n.task == WAIT_VIRTUAL && n.duration > 0) {
            let own = more.max(1 - n.duration);
            n.duration += own;
            more -= own;
        }
        if more > 0 {
            // (nobody sees him before he comes out)
            let first = JobNode { task: WAIT_VIRTUAL, x: door.0, y: door.1, duration: more, visible: false, entity: 0, trigger: -1, ..nodes[0].clone() };
            nodes.insert(0, first);
        }
    };
    let more = ticks - time(&nodes);
    wait(&mut nodes, more);
    while time(&nodes) > ticks {
        let out = (0..nodes.len()).filter(|&i| nodes[i].task == GO_VIRTUAL).max_by_key(|&i| far(nodes[i].x, nodes[i].y));
        let Some(out) = out else { break };
        let (x, y) = (nodes[out].x, nodes[out].y);
        let back = (1..nodes.len()).rev().find(|&i| nodes[i].task == GO_VIRTUAL && (nodes[i].x, nodes[i].y) == door && i > out);
        let at_once = back.filter(|&i| (nodes[i].x, nodes[i].y) != (x, y));
        let nearer = crate::grid::DIRS.iter().map(|d| (x + d.0, y + d.1)).min_by_key(|p| far(p.0, p.1)).unwrap_or(door);
        let to = if far(x, y) > far(nearer.0, nearer.1) && nearer != door {
            nearer
        } else if let Some(i) = at_once {
            (nodes[i].x, nodes[i].y) = (x, y);
            continue;
        } else if (x, y) != door {
            door
        } else {
            break;
        };
        // (whoever was sent there goes to the new place, too)
        for n in nodes.iter_mut().filter(|n| n.task == GO_VIRTUAL && (n.x, n.y) == (x, y)) {
            (n.x, n.y) = to;
        }
    }
    let more = ticks - time(&nodes);
    if more > 0 {
        wait(&mut nodes, more);
    }
    nodes
}

/// Where a castle with one bowman more than usual has him, and where he looks (the places of
/// the Ultimate Balance Option, by tribe; the Dark Tribe has no such castle).
const ONE_MORE_BOWMAN: [(i32, i32, i32); 5] = [(0, -168, 5), (-8, -88, 1), (4, -128, 5), (0, 0, 0), (1, 46, 1)];

/// Give a military building `n` places for bowmen (`top`) or swordsmen. More
/// than its data has share the last spot.
fn places(spots: &mut Vec<SoldierSpot>, top: bool, n: i32) {
    let own: Vec<SoldierSpot> = spots.iter().filter(|s| s.top == top).cloned().collect();
    if own.is_empty() {
        return;
    }
    let mut kept = 0;
    spots.retain(|s| {
        kept += (s.top == top) as i32;
        s.top != top || kept <= n
    });
    spots.extend((own.len()..n as usize).filter_map(|_| own.last().cloned()));
}

/// Set a number of a settler type's data.
type Person = fn(&mut SettlerInfo, i32);

fn soldier(w: &mut Walk, r: &mut Rules, id: u16, word: &str, tribes: &[u8]) {
    let all = Whose { subject: Subject::Unit, word, of: settler_name(id), tribe: None };
    let class = crate::military::class_of(id);
    use crate::military::Class;
    for &tribe in tribes {
        if tribe as usize == DARK && matches!(id, 30 | 31 | 33 | 34) {
            continue; // its fighters have the first level only
        }
        let Some(info) = r.data.settlers[tribe as usize].get_mut(&(id as i32)) else { continue };
        let whose = Whose { tribe: Some(tribe), ..all };
        let (health, damage, armor, misc) = (info.health, info.damage, info.armor, info.misc);
        let mut number = |field: &str, unit: Unit, original: i32, limits: (i32, i32), set: Person| {
            if let Some(v) = w.ask(whose, field, unit, original, limits) {
                set(info, v);
            }
        };
        number("health", Unit::Points, health.max(1), (1, 2000), |s, v| s.health = v);
        if !matches!(id, crate::military::PRIEST | crate::dark::SHAMAN) {
            number("damage", Unit::Points, damage.max(0), (0, 500), |s, v| s.damage = v);
        }
        number("armor", Unit::Points, armor.max(0), (0, 100), |s, v| s.armor = v);
        if id == SQUAD_LEADER {
            number("bonus", Unit::Percent, if misc > 0 { misc } else { 10 }, (1, 200), |s, v| s.misc = v);
        }
        if class == Some(Class::M) {
            let usual = [3, 5, 7][crate::military::level(id).clamp(1, 3) as usize - 1];
            number("heal", Unit::Points, if misc > 0 { misc } else { usual }, (1, 500), |s, v| s.misc = v);
        }
    }

    let n = &mut r.numbers;
    let t = id as usize;
    w.ticks(all, "step", &mut n.step[t], (3, 40));
    w.int(all, "view", Unit::Fields, &mut n.view[t], (1, 60));
    if id == crate::military::PRIEST {
        return;
    }
    if id != crate::dark::SHAMAN {
        w.int(all, "attack.time", Unit::Percent, &mut n.attack_time[t], (25, 400));
        let reach = &mut n.reach[t];
        if matches!(class, Some(Class::Bo | Class::B | Class::C)) {
            w.int(all, "range.min", Unit::Fields, &mut reach.first, (1, 10));
            w.int(all, "range.max", Unit::Fields, &mut reach.last, (1, 15));
        }
        w.int(all, "sight", Unit::Fields, &mut reach.sight, (1, 20));
        // in this order, whatever was changed
        reach.last = reach.last.max(reach.first);
        reach.sight = reach.sight.max(reach.last);
        w.int(all, "cost.weapons", Unit::Pieces, &mut n.recruit[t].weapon, (0, 8));
        w.int(all, "cost.gold", Unit::Pieces, &mut n.recruit[t].gold, (0, 8));
        if id == SQUAD_LEADER {
            w.int(all, "cost.armor", Unit::Pieces, &mut n.recruit[t].armor, (0, 8));
        }
    }
    let level = crate::military::level(id).clamp(1, 3) as usize - 1;
    let first = id - level as u16;
    if first == AXE_WARRIOR {
        let damage = r.data.settlers[1].get(&(id as i32)).map_or(1, |s| s.damage.max(0));
        let mut siege = if n.siege[level] < 0 { damage } else { n.siege[level] };
        w.int(all, "siege", Unit::Points, &mut siege, (0, 500));
        if siege != damage {
            n.siege[level] = siege;
        }
    }
    match class {
        _ if first == crate::folk::SLINGER => w.int(all, "bonus", Unit::Percent, &mut n.versus[level], (0, 500)),
        _ if first == crate::folk::FIRELANCER => w.int(all, "splash", Unit::Percent, &mut n.flame[level], (0, 200)),
        _ if first == crate::folk::NETTHROWER => w.int(all, "freeze", Unit::Percent, &mut n.net[level], (0, 100)),
        Some(Class::C) => w.int(all, "splash", Unit::Percent, &mut n.splash[level], (0, 200)),
        Some(Class::B) => w.int(all, "freeze", Unit::Percent, &mut n.freeze[level], (0, 100)),
        _ => {}
    }
}

fn civilians(w: &mut Walk, r: &mut Rules) {
    let whose = |id: u16, word: &'static str| Whose { subject: Subject::Unit, word, of: settler_name(id), tribe: None };
    let n = &mut r.numbers;
    // carriers and donkeys
    let carrier = whose(1, "carrier");
    w.ticks(carrier, "step", &mut n.step[1], (3, 40));
    n.step[crate::ids::settler::DONKEY as usize] = n.step[1];
    w.ticks(carrier, "step.path", &mut n.step_path, (3, 40));
    w.ticks(carrier, "step.road", &mut n.step_road, (3, 40));
    for &(id, word) in CIVILIAN_WORDS {
        w.ticks(whose(id, word), "step", &mut n.step[id as usize], (3, 40));
    }
    let mut workers = n.step[4];
    w.ticks(GENERAL, "workers.step", &mut workers, (3, 40));
    for id in (4..=28).chain([56, 64, 65, 66]).chain(83..SETTLERS) {
        n.step[id] = workers;
    }

    let saboteur = whose(crate::specialists::SABOTEUR, "saboteur");
    let id = crate::specialists::SABOTEUR as i32;
    // the chance is the Romans' for all
    let misc = r.data.settlers[0].get(&id).map_or(75, |s| if s.misc > 0 { s.misc } else { 75 });
    if let Some(v) = w.ask(saboteur, "chance", Unit::Percent, misc.min(100), (1, 100)) {
        if let Some(s) = r.data.settlers[0].get_mut(&id) {
            s.misc = v;
        }
    }
    for tribe in civil() {
        let Some(s) = r.data.settlers[tribe as usize].get_mut(&id) else { continue };
        let damage = if s.damage > 0 { s.damage } else { 6 };
        if let Some(v) = w.ask(Whose { tribe: Some(tribe), ..saboteur }, "damage", Unit::Points, damage, (1, 500)) {
            s.damage = v;
        }
    }
    w.int(saboteur, "radius", Unit::Fields, &mut n.saboteur_radius, (2, 40));
    w.ticks(saboteur, "pause", &mut n.saboteur_ticks, (0, 1000));
    w.int(saboteur, "reach", Unit::Fields, &mut n.saboteur_reach, (0, 5));
    w.int(saboteur, "view", Unit::Fields, &mut n.view[crate::specialists::SABOTEUR as usize], (1, 60));
    let geologist = whose(crate::specialists::GEOLOGIST, "geologist");
    w.int(geologist, "probes", Unit::Pieces, &mut n.geologist_probes, (0, 200));
    w.int(geologist, "radius", Unit::Fields, &mut n.geologist_radius, (1, 60));
    w.int(whose(crate::specialists::PIONEER, "pioneer"), "radius", Unit::Fields, &mut n.pioneer_radius, (1, 60));
    w.int(whose(crate::specialists::GARDENER, "gardener"), "radius", Unit::Fields, &mut n.gardener_radius, (1, 60));
    w.int(whose(crate::specialists::THIEF, "thief"), "radius", Unit::Fields, &mut n.thief_radius, (1, 20));
    w.int(whose(crate::specialists::THIEF, "thief"), "drops", Unit::Switch, &mut n.thief_drops, (0, 1));
    use crate::specialists::{GARDENER, GEOLOGIST, PIONEER, THIEF};
    for (id, word) in [(GEOLOGIST, "geologist"), (PIONEER, "pioneer"), (GARDENER, "gardener"), (THIEF, "thief")] {
        w.int(whose(id, word), "view", Unit::Fields, &mut n.view[id as usize], (1, 60));
    }
    w.int(whose(crate::ids::settler::DONKEY, "donkey"), "load", Unit::Pieces, &mut n.donkey_load, (1, 60));
}

/// Set a number in a vehicle's data.
type Wheels = fn(&mut VehicleInfo, i32);

fn vehicle(w: &mut Walk, r: &mut Rules, id: u8, word: &str) {
    let all = Whose { subject: Subject::Unit, word, of: defines::name(VEHICLE_TYPES, id as i32).unwrap_or(""), tribe: None };
    let armed = crate::vehicle::is_armed(id);
    for tribe in civil() {
        let Some(info) = r.data.vehicles[tribe as usize].get_mut(&(id as i32)) else { continue };
        let whose = Whose { tribe: Some(tribe), ..all };
        let old = info.clone();
        let mut number = |field: &str, unit: Unit, original: i32, limits: (i32, i32), set: Wheels| {
            if let Some(v) = w.ask(whose, field, unit, original, limits) {
                set(info, v);
            }
        };
        number("cost.boards", Unit::Pieces, old.boards, (0, 60), |v, n| v.boards = n);
        number("cost.iron", Unit::Pieces, old.iron, (0, 60), |v, n| v.iron = n);
        number("health", Unit::Points, (old.hitpoints / 4).max(1), (1, 5000), |v, n| v.hitpoints = n * 4);
        number("armor", Unit::Points, old.armor.max(0), (0, 200), |v, n| v.armor = n);
        if armed {
            number("damage", Unit::Points, old.damage, (0, 2000), |v, n| v.damage = n);
            if !crate::vehicle::shoots_with_mana(tribe) {
                number("ammo", Unit::Pieces, old.max_ammo, (1, 400), |v, n| v.max_ammo = n);
            }
            w.ticks(whose, "reload", &mut info.fire_delay, (5, 250));
        }
    }
    let n = &mut r.numbers;
    w.ticks(all, "step", &mut n.vehicle_step[id as usize], (3, 60));
    w.int(all, "view", Unit::Fields, &mut n.vehicle_view[id as usize], (1, 60));
    if armed {
        w.int(all, "range", Unit::Fields, &mut n.vehicle_range[id as usize], (3, 31));
    }
    match id {
        crate::vehicle::vt::FERRY => {
            w.int(all, "load", Unit::Pieces, &mut n.ferry_load, (5, 100));
            w.int(all, "allies", Unit::Switch, &mut n.ferry_allies, (0, 1));
        }
        crate::vehicle::vt::TRANSPORT => {
            let piles = r.config.int("Vehicle", "TransportShipMaxPiles", 8).clamp(1, 64);
            let original = if n.ship_load > 0 { n.ship_load } else { piles * 8 };
            let mut load = original;
            w.int(all, "load", Unit::Pieces, &mut load, (1, 512));
            if load != original {
                n.ship_load = load;
            }
        }
        crate::vehicle::vt::CART => {
            w.int(all, "load", Unit::Pieces, &mut n.cart_load, (1, 200));
            w.int(all, "founding.pioneers", Unit::Pieces, &mut n.founding_pioneers, (1, 30));
            w.int(all, "founding.carriers", Unit::Pieces, &mut n.founding_carriers, (0, 30));
            w.int(all, "founding.boards", Unit::Pieces, &mut n.founding_cargo[0], (0, 60));
            w.int(all, "founding.stone", Unit::Pieces, &mut n.founding_cargo[1], (0, 60));
            w.int(all, "founding.hammers", Unit::Pieces, &mut n.founding_cargo[2], (0, 60));
            w.int(all, "founding.recycled", Unit::Pieces, &mut n.founding_recycled, (0, 60));
        }
        _ => {}
    }
}

fn dark_tribe(w: &mut Walk, r: &mut Rules) {
    let whose = |id: u16, word: &'static str| Whose {
        subject: Subject::Unit,
        word,
        of: settler_name(id),
        tribe: Some(DARK as u8),
    };
    let (c, points) = (&mut r.config, Unit::Points);
    let shaman = whose(crate::dark::SHAMAN, "shaman");
    w.config(whose(crate::dark::SWORDSMAN, "swordsman1"), "cost.mana", points, c, ("AI", "DTCostSwordman", 15), (0, 1000));
    w.config(whose(crate::dark::BOWMAN, "bowman1"), "cost.mana", points, c, ("AI", "DTCostBowman", 15), (0, 1000));
    w.config(whose(crate::dark::DARK_GARDENER, "darkgardener"), "cost.mana", points, c, ("AI", "DTCostDarkGardener", 5), (0, 1000));
    w.config(whose(crate::dark::MUSHROOM_FARMER, "mushroomfarmer"), "cost.mana", points, c, ("AI", "DTCostMushroomFarmer", 5), (0, 1000));
    w.config(shaman, "cost.mana", points, c, ("AI", "DTCostShaman", 10), (0, 1000));
    w.config(shaman, "mana", points, c, ("AI", "DTShamanManaPool", 10), (0, 1000));
    w.config(shaman, "enslave.mana", points, c, ("AI", "DTManaCostEnslave", 5), (0, 1000));
    w.config(shaman, "rot.mana", points, c, ("AI", "DTManaCostRot", 5), (0, 1000));
    w.config(shaman, "teleport.mana", points, c, ("AI", "DTManaCostTeleport", 5), (0, 1000));
    // the pilot in the data, the flying thing in play
    let kopter = whose(66, "manacopter");
    w.config(kopter, "health", points, c, ("AI", "DTManakopterHitpoints", 250), (1, 5000));
    w.config(kopter, "armor", points, c, ("AI", "DTManakopterArmor", 10), (0, 200));
    w.config(kopter, "cost.boards", Unit::Pieces, c, ("AI", "DTManakopterRequiredBoards", 5), (0, 60));
    w.config(kopter, "cost.iron", Unit::Pieces, c, ("AI", "DTManakopterRequiredIron", 5), (0, 60));
    w.config(kopter, "cost.mana", points, c, ("AI", "DTManakopterRequiredMana", 4), (0, 1000));
    w.int(kopter, "load", Unit::Pieces, &mut r.numbers.kopter_load, (1, 60));
    w.ticks(kopter, "step", &mut r.numbers.kopter_step, (2, 40));

    // the tribe as people and computer players have it
    let n = &mut r.numbers.dark;
    let units = crate::dark::full::UNITS.into_iter().zip(["swordsman1", "bowman1", "shaman", "darkgardener", "slave"]);
    for (k, (id, word)) in units.enumerate() {
        let unit = whose(id, word);
        w.int(unit, "played.mana", points, &mut n.mana[k], (0, 2000));
        w.ticks(unit, "played.time", &mut n.time[k], (1, 5000));
        for (amount, field) in ["start.low", "start.normal", "start.high"].into_iter().enumerate() {
            w.int(unit, field, Unit::Pieces, &mut n.start[k][amount], (0, 400));
        }
        if let Some(level) = n.level.get_mut(k) {
            w.int(unit, "level2.mana", points, &mut level[0], (0, 20_000));
            w.int(unit, "level3.mana", points, &mut level[1], (0, 20_000));
        }
    }
    w.int(kopter, "played.mana", points, &mut n.kopter, (0, 5000));
    let house = |id: u16, word: &'static str| Whose { subject: Subject::Building, word, of: building_name(id), tribe: Some(DARK as u8) };
    let farm = house(crate::dark::bt::MUSHROOM_FARM, "mushroomfarm");
    w.int(farm, "played.mana", points, &mut n.farm, (0, 5000));
    w.int(farm, "mana.minute", points, &mut n.farm_minute, (1, 1000));
    w.int(house(crate::dark::bt::KOPTER_HALL, "manacopterhall"), "played.mana", points, &mut n.hall, (0, 5000));
    w.int(house(crate::dark::bt::FORTRESS, "fortress"), "played.mana", points, &mut n.fortress, (0, 5000));
    let temple = house(crate::dark::bt::DARK_TEMPLE, "darktemple");
    for (amount, field) in ["mana.low", "mana.normal", "mana.high"].into_iter().enumerate() {
        w.int(temple, field, points, &mut n.start_mana[amount], (0, 20_000));
    }
}

/// Number `k` of the list `<key><tribe>` in `[MAGIC]`.
fn magic(c: &Config, key: &str, tribe: usize, k: usize, default: i32) -> i32 {
    match c.get("MAGIC", &format!("{key}{}", crate::folk::magic_name(tribe as u8))) {
        Some(Value::Array(v)) => v.get(k).copied().unwrap_or(default),
        _ => default,
    }
}

fn set_magic(c: &mut Config, key: &str, tribe: usize, k: usize, default: i32, value: i32) {
    let mut list: Vec<i32> = (0..8).map(|k| magic(c, key, tribe, k, default)).collect();
    list[k] = value;
    set(c, "MAGIC", &format!("{key}{}", crate::folk::magic_name(tribe as u8)), Value::Array(list));
}

fn spell(w: &mut Walk, r: &mut Rules, tribe: usize, k: usize) {
    use crate::magic::spell as sp;
    let of = format!("SPELL_{k}");
    let whose = Whose { subject: Subject::Spell, word: SPELL_WORDS[k], of: &of, tribe: Some(tribe as u8) };
    let spell = k as u8;
    let c = &mut r.config;
    // the files have every number for every spell; only what it uses is here
    use crate::folk::Effect;
    let effect = crate::folk::effect(tribe as u8, spell);
    // a number of the effect itself is the same for all who have it: only its first owner lists it
    let own = effect == Effect::Of(tribe as u8, spell);
    let like = if let Effect::Of(t, k) = effect { (t, k) } else { (u8::MAX, spell) };
    let thunder = like == (1, sp::SPECIAL);
    let oracle = like == (4, sp::SPECIAL);
    let amount = spell != sp::TERRAIN && !thunder && !oracle;
    let lasts = matches!(like, (2, sp::FOOD) | (0 | 1 | 4, sp::DEFENCE) | (1 | 4, sp::ATTACK) | (1, sp::SOLDIERS));
    let mut number = |w: &mut Walk, field: &str, unit: Unit, key: &str, default: i32, limits: (i32, i32), inner: (i32, i32)| {
        let original = magic(c, key, tribe, k, default).clamp(inner.0, inner.1);
        if let Some(v) = w.ask(whose, field, unit, original, limits) {
            set_magic(c, key, tribe, k, default, v);
        }
    };
    number(w, "mana", Unit::Points, "SpellCosts", 20, (1, 1000), (1, 1000));
    if !oracle {
        number(w, "radius", Unit::Fields, "SpellRadii", 8, (0, 30), (0, 30));
    }
    if amount {
        // with a minimum above the maximum it is always the minimum
        // (ore is counted by the piece, not by the place)
        let most = if like == (0, sp::SPECIAL) { 5000 } else { 200 };
        number(w, "amount.min", Unit::Pieces, "SpellLimitsMin", 10, (1, most), (1, 5000));
        number(w, "amount.max", Unit::Pieces, "SpellLimitsMax", 10, (1, most), (1, 5000));
    }
    if lasts {
        // seconds of 14 ticks
        let mut seconds = magic(c, "SpellDurations", tribe, k, 20).clamp(1, 600);
        let before = seconds;
        w.time(whose, "duration", &mut seconds, (REST * TICK, 0), (1, 600));
        if seconds != before {
            set_magic(c, "SpellDurations", tribe, k, 20, seconds);
        }
    }
    match (if own { tribe } else { usize::MAX }, spell) {
        (0, sp::DEFENCE) => {
            // the file has the part that gets through, in 256ths
            let through = c.int("MAGIC", "ShieldDmgDecrease256", 128).clamp(0, 256);
            if let Some(v) = w.ask(whose, "protection", Unit::Percent, 100 - through * 100 / 256, (0, 100)) {
                set(c, "MAGIC", "ShieldDmgDecrease256", Value::Int(256 - v * 256 / 100));
            }
        }
        (1, sp::ATTACK) => {
            let more = c.int("MAGIC", "BloodlustDmgIncrease256", 256).max(0);
            if let Some(v) = w.ask(whose, "bonus", Unit::Percent, more * 100 / 256, (0, 1000)) {
                set(c, "MAGIC", "BloodlustDmgIncrease256", Value::Int(v * 256 / 100));
            }
        }
        (2, sp::FOOD) => {
            let part = c.int("MAGIC", "FasterCropsDecrease256", 128).clamp(1, 256);
            if let Some(v) = w.ask(whose, "growth.time", Unit::Percent, part * 100 / 256, (0, 100)) {
                set(c, "MAGIC", "FasterCropsDecrease256", Value::Int(v * 256 / 100));
            }
        }
        (0, sp::ATTACK) => {
            let damage = c.int("MAGIC", "LightningBoltDamageMin", 100).max(0);
            if let Some(v) = w.ask(whose, "damage", Unit::Points, damage, (0, 5000)) {
                set(c, "MAGIC", "LightningBoltDamageMin", Value::Int(v));
                set(c, "MAGIC", "LightningBoltDamageMax", Value::Int(v));
            }
            w.int(whose, "soldiers.first", Unit::Switch, &mut r.numbers.lightning_soldiers, (0, 1));
        }
        (0, sp::SOLDIERS) => w.int(whose, "normal", Unit::Switch, &mut r.numbers.convert_normal, (0, 1)),
        (2, sp::ATTACK) => w.int(whose, "special", Unit::Switch, &mut r.numbers.butterflies_special, (0, 1)),
        (4, sp::SOLDIERS) => w.int(whose, "weapons", Unit::Switch, &mut r.numbers.peace_weapons, (0, 1)),
        (4, sp::ATTACK) => w.int(whose, "swordsmen.first", Unit::Switch, &mut r.numbers.invisible_first, (0, 1)),
        (1, sp::SPECIAL) => w.int(whose, "damage", Unit::Points, &mut r.numbers.hammer_damage, (0, 5000)),
        (4, sp::SPECIAL) => w.ticks(whose, "duration", &mut r.numbers.oracle_ticks, (14, 8400)),
        (2, sp::SPECIAL) => {
            let [least, most] = &mut r.numbers.stone_heap;
            w.int(whose, "size.min", Unit::Pieces, least, (2, 12));
            w.int(whose, "size.max", Unit::Pieces, most, (2, 12));
        }
        (0, sp::SPECIAL) => {
            w.int(whose, "fixed", Unit::Pieces, &mut r.numbers.ore_fixed, (0, 15));
            w.int(whose, "empty", Unit::Switch, &mut r.numbers.ore_empty, (0, 1));
        }
        _ => {}
    }
}

fn general(w: &mut Walk, r: &mut Rules) {
    let (n, c, g) = (&mut r.numbers, &mut r.config, GENERAL);
    use Unit::*;
    w.int(g, "pile.limit", Pieces, &mut n.pile, (2, 60));
    w.int(g, "settlers.limit", Pieces, &mut n.settler_limit, (100, 5000));
    w.ticks(g, "settlers.pause", &mut n.residence_ticks, (2, 2000));
    w.int(g, "start.beds", Pieces, &mut n.start_beds, (0, 500));
    w.int(g, "start.diggers", Pieces, &mut n.start_diggers, (1, 50));
    w.int(g, "start.builders", Pieces, &mut n.start_builders, (1, 50));
    w.ticks(g, "construction.time", &mut n.work_per_unit, (10, 2000));
    w.int(g, "construction.sites", Pieces, &mut n.levelling_sites, (1, 200));
    // three stages from the seed to the grown plant
    let stages = (3 * GROWTH * TICK, 0);
    w.time(g, "growth.trees", &mut n.tree_stage, stages, (1, 400));
    w.time(g, "growth.crops", &mut n.crop_stage, stages, (1, 400));
    // (as long as nobody says something else)
    let mut vines = n.crop_stage(crate::ids::object::GRAPE);
    w.time(g, "growth.wine", &mut vines, stages, (1, 400));
    if vines != n.crop_stage {
        n.vine_stage = vines;
    }
    w.time(g, "growth.hives", &mut n.hive_stage, stages, (1, 400));
    w.int(g, "mines.favourite", Pieces, &mut n.meal_favourite, (1, 200));
    w.int(g, "mines.other", Pieces, &mut n.meal_other, (1, 200));

    w.config(g, "towers.door", Points, c, ("LOGIC", "MaxTowerDoorHealth", crate::military::MAX_DOOR_HP), (1, 5000));
    w.int(g, "towers.range", Fields, &mut n.tower_range, (3, 30));
    w.int(g, "towers.repair", Percent, &mut n.tower_repair, (0, 100));
    w.config(g, "towers.damage.arrows", Points, c, ("LOGIC", "TowerBowmanExtraDmg", 1), (0, 500));
    w.config(g, "towers.damage.stones", Points, c, ("LOGIC", "TowerStoneThrowerExtraDmg", 2), (0, 500));
    w.config(g, "towers.damage.door", Points, c, ("LOGIC", "TowerDoorGuardExtraDmg", 0), (0, 500));
    w.config(g, "medics.charges", Pieces, c, ("LOGIC", "MedicNumberOfHealings", 1), (0, 50));
    let mut pause = c.int("LOGIC", "MedicTicksToRegeneration", 28).max(1);
    let before = pause;
    w.ticks(g, "medics.pause", &mut pause, (1, 2000));
    if pause != before {
        set(c, "LOGIC", "MedicTicksToRegeneration", Value::Int(pause));
    }
    w.int(g, "medics.strength", Switch, &mut n.medics_strength, (0, 1));
    w.int(g, "splash.radius", Fields, &mut n.splash_radius, (1, 10));
    w.int(g, "splash.near", Fields, &mut n.splash_near, (0, 10));
    w.ticks(g, "freeze.duration", &mut n.freeze_ticks, (1, 1000));

    w.int(g, "ammunition.shots", Pieces, &mut n.shots_per_good, (2, 100));
    for (id, word) in VEHICLE_WORDS.into_iter().filter(|v| crate::vehicle::is_armed(v.0)) {
        for tribe in civil().filter(|t| !crate::vehicle::shoots_with_mana(*t)) {
            let of = defines::name(VEHICLE_TYPES, id as i32).unwrap_or("");
            let whose = Whose { subject: Subject::Unit, word, of, tribe: Some(tribe) };
            let own = &mut n.shots[usize::from(tribe)][usize::from(id)];
            let usual = if *own < 0 { n.shots_per_good } else { *own };
            if let Some(v) = w.ask(whose, "shots", Pieces, usual, (1, 100)) {
                *own = v;
            }
        }
    }
    w.int(g, "machines.strength", Switch, &mut n.machines_strength, (0, 1));
    w.int(g, "machines.targets", Switch, &mut n.machines_all, (0, 1));
    w.int(g, "shooters.machines", Switch, &mut n.shooters_machines, (0, 1));
    w.int(g, "buildings.armor.share", Switch, &mut n.armor_share, (0, 1));
    w.int(g, "trade.outside", Switch, &mut n.trade_outside, (0, 1));
    w.int(g, "work.anywhere", Switch, &mut n.work_anywhere, (0, 1));
    w.int(g, "construction.attacked", Switch, &mut n.sites_attacked, (0, 1));
    w.config(g, "ammunition.mana", Points, c, ("MAGIC", "VikingWarmachineShotCost", 15), (1, 500));
    w.config(g, "repair.ships", Points, c, ("VEHICLE", "ShipRepairRate", 1), (0, 500));
    w.config(g, "repair.vehicles", Points, c, ("VEHICLE", "WheelerRepairRate", 1), (0, 500));

    let range = c.int("MAGIC", "DefaultSpellRange", 15).clamp(5, 50);
    if let Some(v) = w.ask(g, "spells.range", Fields, range, (5, 50)) {
        set(c, "MAGIC", "DefaultSpellRange", Value::Int(v));
    }
    w.config(g, "spells.increase", Percent, c, ("MAGIC", "SpellCostIncrease", 25), (0, 200));
    w.config(g, "spells.increase.max", Percent, c, ("MAGIC", "SpellCostMaxIncrease", 400), (0, 1000));
    w.int(g, "spells.allies", Switch, &mut n.spells_allies, (0, 1));
    w.int(g, "spells.priests", Switch, &mut n.spells_priests, (0, 1));
    w.int(g, "spells.gifts.rock", Switch, &mut n.gifts_rock, (0, 1));
    w.int(g, "spells.land.cleared", Switch, &mut n.land_cleared, (0, 1));
    let usual = [c.int("MAGIC", "SpellCostIncrease", 25).max(0), c.int("MAGIC", "SpellCostMaxIncrease", 400).max(0)];
    for tribe in civil() {
        for (k, word) in SPELL_WORDS.into_iter().enumerate() {
            let of = format!("SPELL_{k}");
            let whose = Whose { subject: Subject::Spell, word, of: &of, tribe: Some(tribe) };
            let t = usize::from(tribe);
            for (field, own, usual, most) in [("increase", &mut n.increase, usual[0], 200), ("increase.max", &mut n.increase_max, usual[1], 1000)] {
                let own = &mut own[t][k];
                let now = if *own < 0 { usual } else { *own };
                if let Some(v) = w.ask(whose, field, Percent, now, (0, most)) {
                    *own = v;
                }
            }
        }
    }
}

/// Goods and people of the start and their part of a number's name. For ever.
const START_GOODS: &[(&str, &str)] = &[
    ("BOARD", "boards"),
    ("STONE", "stone"),
    ("COAL", "coal"),
    ("IRONORE", "ironore"),
    ("GOLDORE", "goldore"),
    ("FISH", "fish"),
    ("BREAD", "bread"),
    ("MEAT", "meat"),
    ("SHOVEL", "shovel"),
    ("HAMMER", "hammer"),
    ("AXE", "axe"),
    ("PICKAXE", "pickaxe"),
    ("SAW", "saw"),
    ("ROD", "rod"),
    ("SCYTHE", "scythe"),
];
const START_PEOPLE: &[(&str, &str)] = &[
    ("CARRIER", "carrier"),
    ("BUILDER", "builder"),
    ("DIGGER", "digger"),
    ("SMITH", "smith"),
    ("MINEWORKER", "miner"),
    ("HUNTER", "hunter"),
    ("SWORDSMAN_01", "swordsman1"),
    ("BOWMAN_01", "bowman1"),
    ("GEOLOGIST", "geologist"),
    ("PIONEER", "pioneer"),
    ("DONKEY", "donkey"),
];

/// What everybody begins with, by the amount that was chosen.
fn starts(w: &mut Walk, r: &mut Rules) {
    let Some(script) = &r.start_resources_script else { return };
    let mut s = Starts::read(script);
    let mut changed = false;
    let goods = START_GOODS.iter().map(|&(name, word)| (Kind::Goods, Subject::Good, name, word));
    let people = START_PEOPLE.iter().map(|&(name, word)| (Kind::Settlers, Subject::Unit, name, word));
    for (kind, subject, name, word) in goods.chain(people) {
        let of = if kind == Kind::Goods { format!("GOOD_{name}") } else { format!("SETTLER_{name}") };
        for (amount, field) in ["start.low", "start.normal", "start.high"].into_iter().enumerate() {
            for tribe in [0, 1, 2, 4].into_iter().filter(|t| s.has((amount, *t))).collect::<Vec<u8>>() {
                let whose = Whose { subject, word, of: &of, tribe: Some(tribe) };
                if let Some(n) = w.ask(whose, field, Unit::Pieces, s.sum((amount, tribe), kind, name), (0, 400)) {
                    s.set((amount, tribe), kind, name, n);
                    changed = true;
                }
            }
        }
    }
    if changed {
        r.start_resources_script = Some(s.script());
    }
}
