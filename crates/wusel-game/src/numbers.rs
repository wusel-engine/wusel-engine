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
use std::sync::Arc;
use wusel_formats::cfg::{Config, Value};
use wusel_formats::defines::{self, BUILDING_TYPES, SETTLER_TYPES, VEHICLE_TYPES};
use wusel_formats::gamedata::{BuildingInfo, SettlerInfo, SoldierSpot, VehicleInfo};
use wusel_formats::own;
use wusel_stats::{Changes, Stat, Subject, Unit};

/// Settler types, the ones the engine adds included.
pub const SETTLERS: usize = 87;
const BUILDINGS: usize = 87;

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

/// The changeable numbers that no file of the game has. [`ORIGINAL`] has the
/// values of the original game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Numbers {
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

    /// By building type: pieces a worker puts down at once.
    pub output: [i32; BUILDINGS],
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

    /// By vehicle type.
    pub vehicle_step: [i32; 6],
    pub vehicle_range: [i32; 6],
    pub shots_per_good: i32,
    pub ferry_load: i32,
    pub cart_load: i32,
    pub donkey_load: i32,
    /// 0: as many piles as the file says.
    pub ship_load: i32,
    pub founding_pioneers: i32,
    pub founding_carriers: i32,
    /// Boards, stones, hammers.
    pub founding_cargo: [i32; 3],
    pub founding_recycled: i32,

    pub hammer_damage: i32,
    pub oracle_ticks: i32,

    pub kopter_step: i32,
    pub kopter_load: i32,
    pub temple_min_mana: i32,
    pub strike_damage: i32,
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
            output: [1; BUILDINGS],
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
            // -, warship, ferry, transport ship, war machine, cart
            vehicle_step: [8, 8, 8, 8, 14, 11],
            vehicle_range: [20; 6],
            shots_per_good: 4,
            ferry_load: 15,
            cart_load: 48,
            donkey_load: 16,
            ship_load: 0,
            founding_pioneers: 8,
            founding_carriers: 2,
            founding_cargo: [4, 8, 2],
            founding_recycled: 5,
            hammer_damage: 300,
            oracle_ticks: 600,
            kopter_step: 5,
            kopter_load: 20,
            temple_min_mana: 10,
            strike_damage: 255,
        };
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

    /// Shots a piece of ammunition gives a vehicle that holds `max`.
    pub fn shots_per_good(&self, max: u16) -> u16 {
        // more than it holds: it could never load
        (self.shots_per_good as u16).min(max).max(1)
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

/// Milliseconds of a tick.
const TICK: i32 = crate::game::MS_PER_TICK as i32;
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
    pub fn with_changes(&self, changes: &Changes) -> Rules {
        let original = self.original();
        let mut r = original.clone();
        let mut hash = original.hash;
        walk(&mut r, &mut |s| {
            let v = changes.value(s);
            if v != s.original {
                crate::rules::fnv(&mut hash, s.name.as_bytes());
                crate::rules::fnv(&mut hash, &[s.tribe.unwrap_or(255)]);
                crate::rules::fnv(&mut hash, &v.to_le_bytes());
            }
            v
        });
        r.changes = changes.clone();
        if hash != original.hash {
            r.hash = hash;
            r.original = Some(Arc::new(original.clone()));
        }
        r
    }
}

fn walk(r: &mut Rules, ask: &mut Ask) {
    let mut w = Walk { ask };
    let w = &mut w;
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
        }
        let search = matches!(info.house_kind, house::GATHER | house::FARM | house::SIMPLE);
        if (search || id == crate::dark::bt::MUSHROOM_FARM) && info.working_area_radius > 0 {
            edit(w, "radius", Unit::Fields, info.working_area_radius, (3, 30), |b, v| b.working_area_radius = v);
        }
        let rests = matches!(
            info.house_kind,
            house::WORKUP | house::ANIMALRANCH | house::PRODUCTION | house::WORKSHOP | house::GATHER | house::MINE | house::FARM | house::SMALLTEMPLE | house::BIGTEMPLE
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
        for (set, v) in edits {
            for t in &types {
                if let Some(b) = r.data.buildings[tribe].get_mut(t) {
                    set(b, v);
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
        building::DONKEYRANCH => w.int(all, "chance", Unit::Percent, &mut n.donkey_chance, (1, 100)),
        bt::BARRACKS => w.ticks(all, "pause", &mut n.barracks_ticks, (1, 1000)),
        43 => w.config(all, "mana", Unit::Points, &mut r.config, ("MAGIC", "ManaPerDonation", 1), (1, 99)),
        44 => {
            w.config(all, "mana", Unit::Points, &mut r.config, ("MAGIC", "ManaPerBigTemple", 8), (0, 999));
            w.int(all, "priests", Unit::Pieces, &mut n.priests, (0, 200));
        }
        bt::LOOKOUT => w.int(all, "sight", Unit::Fields, &mut n.lookout_sight, (5, 65)),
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

/// Give a military building `n` places for bowmen (`top`) or swordsmen. More
/// than its data has share the spots there are.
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
    spots.extend((own.len()..n as usize).map(|i| own[i % own.len()].clone()));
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
        if id == SQUAD_LEADER {
            number("armor", Unit::Points, armor.max(0), (0, 100), |s, v| s.armor = v);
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
    let geologist = whose(crate::specialists::GEOLOGIST, "geologist");
    w.int(geologist, "probes", Unit::Pieces, &mut n.geologist_probes, (0, 200));
    w.int(geologist, "radius", Unit::Fields, &mut n.geologist_radius, (1, 60));
    w.int(whose(crate::specialists::PIONEER, "pioneer"), "radius", Unit::Fields, &mut n.pioneer_radius, (1, 60));
    w.int(whose(crate::specialists::GARDENER, "gardener"), "radius", Unit::Fields, &mut n.gardener_radius, (1, 60));
    w.int(whose(crate::specialists::THIEF, "thief"), "radius", Unit::Fields, &mut n.thief_radius, (1, 20));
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
    if armed {
        w.int(all, "range", Unit::Fields, &mut n.vehicle_range[id as usize], (3, 31));
    }
    match id {
        crate::vehicle::vt::FERRY => w.int(all, "load", Unit::Pieces, &mut n.ferry_load, (5, 100)),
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
        number(w, "amount.min", Unit::Pieces, "SpellLimitsMin", 10, (1, 200), (1, 1000));
        number(w, "amount.max", Unit::Pieces, "SpellLimitsMax", 10, (1, 200), (1, 1000));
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
            if let Some(v) = w.ask(whose, "growth.time", Unit::Percent, part * 100 / 256, (5, 100)) {
                set(c, "MAGIC", "FasterCropsDecrease256", Value::Int(v * 256 / 100));
            }
        }
        (0, sp::ATTACK) => {
            let damage = c.int("MAGIC", "LightningBoltDamageMin", 100).max(0);
            if let Some(v) = w.ask(whose, "damage", Unit::Points, damage, (0, 5000)) {
                set(c, "MAGIC", "LightningBoltDamageMin", Value::Int(v));
                set(c, "MAGIC", "LightningBoltDamageMax", Value::Int(v));
            }
        }
        (1, sp::SPECIAL) => w.int(whose, "damage", Unit::Points, &mut r.numbers.hammer_damage, (0, 5000)),
        (4, sp::SPECIAL) => w.ticks(whose, "duration", &mut r.numbers.oracle_ticks, (14, 8400)),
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
    w.int(g, "splash.radius", Fields, &mut n.splash_radius, (1, 10));
    w.ticks(g, "freeze.duration", &mut n.freeze_ticks, (1, 1000));

    w.int(g, "ammunition.shots", Pieces, &mut n.shots_per_good, (2, 100));
    w.config(g, "ammunition.mana", Points, c, ("MAGIC", "VikingWarmachineShotCost", 15), (1, 500));
    w.config(g, "repair.ships", Points, c, ("VEHICLE", "ShipRepairRate", 1), (0, 500));
    w.config(g, "repair.vehicles", Points, c, ("VEHICLE", "WheelerRepairRate", 1), (0, 500));

    let range = c.int("MAGIC", "DefaultSpellRange", 15).clamp(5, 50);
    if let Some(v) = w.ask(g, "spells.range", Fields, range, (5, 50)) {
        set(c, "MAGIC", "DefaultSpellRange", Value::Int(v));
    }
    w.config(g, "spells.increase", Percent, c, ("MAGIC", "SpellCostIncrease", 25), (0, 200));
    w.config(g, "spells.increase.max", Percent, c, ("MAGIC", "SpellCostMaxIncrease", 400), (0, 1000));
}
