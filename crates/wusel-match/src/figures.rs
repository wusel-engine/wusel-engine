// SPDX-License-Identifier: GPL-3.0-or-later

//! Everything the statistics of a match can tell of its players, in one list: what it is called in
//! the texts, where it stands, and where it comes from in the rules of each game. The table, its
//! curves and what is written down each minute ([`crate::chronicle`]) all go by this list. A new
//! number is one more line here, with a name in the texts (`figure-<key>`).

use crate::{Match, Part, chronicle::{Number, Sample}, season};
use wusel_game::{
    entity::Kind,
    game::Game,
    ids::{building as b4, good as g4},
    magic::spell,
    military::{bt, level, warrior_type, wt},
    vehicle::vt,
};
use wusel_s2::{State as S2, data::Good as G2};
use wusel_s3::{kinds::{Arm as A3, Good as G3}, state::State as S3};

/// The parts of the statistics, one beside the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    Overview,
    Army,
    Building,
    Food,
    Mining,
    Mana,
    Tools,
    Others,
}

impl Group {
    pub const ALL: [Group; 8] = [Group::Overview, Group::Army, Group::Building, Group::Food, Group::Mining, Group::Mana, Group::Tools, Group::Others];

    /// In the texts: `group-<key>`.
    pub fn key(self) -> &'static str {
        ["overview", "army", "building", "food", "mining", "mana", "tools", "others"][self as usize]
    }
}

/// Where a number comes from.
#[derive(Clone, Copy, Debug)]
enum From {
    Number(Number),
    /// Made since the start: these goods of Settlers IV, III and II together.
    Goods(&'static [u8], &'static [G3], &'static [G2]),
    /// So many of these stand now (Settlers IV).
    Houses(&'static [u16]),
    /// Soldiers there now, of this level; 4: squad leaders.
    Level(u8),
    /// Those of a level that fight in this way.
    Arm(u8, Arm),
    /// Everybody who ever took up arms.
    Trained,
    /// Every house that was ever finished.
    Built,
    /// Fighting strength at home, in percent.
    Defence,
    Points,
    /// What the army is worth in the best lists ([`crate::season::might`]).
    Might,
    /// Collected since the start.
    Mana,
    Spells,
    /// Of this kind (`wusel_game::magic::spell`).
    Spell(u8),
    /// Ships and carts that were ever finished.
    Vehicles(u8),
    /// All kinds of them that belonged to others and are destroyed, …
    Wrecked,
    /// … and their own.
    Sunk,
}

/// How a soldier fights.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Arm {
    Sword,
    Bow,
    Special,
}

impl Arm {
    const ALL: usize = 3;
}

#[derive(Debug)]
pub struct Figure {
    /// Its name in savegames and in the texts: never another one for the same number.
    pub key: &'static str,
    /// `None`: only for others who ask, not in the table.
    pub group: Option<Group>,
    /// A part of the last one before it that is none.
    pub part: bool,
    /// It only ever grows, so that somebody may ask how much came in a minute.
    pub counts: bool,
    /// In percent: of a team nobody adds it up.
    pub percent: bool,
    from: From,
}

/// What somebody has now, or `None`: their game does not count it.
pub type Now = Vec<Option<u32>>;

const fn new(group: Group, key: &'static str, from: From) -> Figure {
    let counts = match from {
        From::Goods(..) | From::Trained | From::Built | From::Mana | From::Spells | From::Spell(_) | From::Vehicles(_) | From::Wrecked | From::Sunk => true,
        From::Number(n) => matches!(n, Number::Goods | Number::Gold | Number::Beaten | Number::Weapons | Number::Lost),
        _ => false,
    };
    let percent = matches!(from, From::Defence | From::Number(Number::Strength));
    Figure { key, group: Some(group), part: false, counts, percent, from }
}

const fn part(group: Group, key: &'static str, from: From) -> Figure {
    Figure { part: true, ..new(group, key, from) }
}

/// Our own tribes make some of their goods and houses in place of those of others.
#[rustfmt::skip]
pub const FIGURES: &[Figure] = {
    use Group::*;
    use self::From as F;
    &[
        new(Overview, "points", F::Points),
        new(Overview, "soldiers", F::Number(Number::Soldiers)),
        part(Overview, "trained", F::Trained),
        new(Overview, "beaten", F::Number(Number::Beaten)),
        new(Overview, "lost", F::Number(Number::Lost)),
        new(Overview, "strength", F::Number(Number::Strength)),
        new(Overview, "defence", F::Defence),
        new(Overview, "might", F::Might),
        new(Overview, "settlers", F::Number(Number::Settlers)),
        new(Overview, "buildings", F::Number(Number::Buildings)),
        part(Overview, "built", F::Built),
        new(Overview, "land", F::Number(Number::Land)),
        new(Overview, "goods", F::Number(Number::Goods)),
        new(Overview, "gold", F::Number(Number::Gold)),

        new(Army, "level-1", F::Level(1)),
        part(Army, "swordsmen-1", F::Arm(1, Arm::Sword)),
        part(Army, "archers-1", F::Arm(1, Arm::Bow)),
        part(Army, "special-soldiers-1", F::Arm(1, Arm::Special)),
        new(Army, "level-2", F::Level(2)),
        part(Army, "swordsmen-2", F::Arm(2, Arm::Sword)),
        part(Army, "archers-2", F::Arm(2, Arm::Bow)),
        part(Army, "special-soldiers-2", F::Arm(2, Arm::Special)),
        new(Army, "level-3", F::Level(3)),
        part(Army, "swordsmen-3", F::Arm(3, Arm::Sword)),
        part(Army, "archers-3", F::Arm(3, Arm::Bow)),
        part(Army, "special-soldiers-3", F::Arm(3, Arm::Special)),
        new(Army, "leaders", F::Level(4)),
        new(Army, "weapons", F::Number(Number::Weapons)),
        part(Army, "swords", F::Goods(&[g4::SWORD], &[G3::Sword], &[G2::Sword])),
        part(Army, "bows", F::Goods(&[g4::BOW], &[G3::Bow], &[])),
        part(Army, "spears", F::Goods(&[], &[G3::Spear], &[])),
        part(Army, "special-weapons", F::Goods(&[g4::BATTLEAXE, g4::BLOWGUN, g4::BACKPACKCATAPULT, g4::SLING, g4::FIRELANCE], &[G3::BattleAxe, G3::Blowgun, G3::BackpackCatapult], &[])),
        part(Army, "shields", F::Goods(&[], &[], &[G2::ShieldRomans])),
        new(Army, "armor", F::Goods(&[g4::ARMOR], &[], &[G2::Armor])),
        new(Army, "beer", F::Goods(&[], &[], &[G2::Beer])),
        new(Army, "barracks", F::Houses(&[bt::BARRACKS])),
        new(Army, "weaponsmiths", F::Houses(&[b4::WEAPONSMITH])),
        new(Army, "small-towers", F::Houses(&[bt::SMALL_TOWER])),
        new(Army, "large-towers", F::Houses(&[bt::BIG_TOWER])),
        new(Army, "castles", F::Houses(&[bt::CASTLE])),
        new(Army, "lookouts", F::Houses(&[bt::LOOKOUT])),
        new(Army, "infirmaries", F::Houses(&[b4::HEALERHUT])),

        new(Building, "boards", F::Goods(&[g4::BOARD], &[G3::Plank], &[G2::Boards])),
        new(Building, "logs", F::Goods(&[g4::LOG], &[G3::Trunk], &[G2::Wood])),
        new(Building, "stones", F::Goods(&[g4::STONE], &[G3::Stone], &[G2::Stones])),
        new(Building, "woodcutters", F::Houses(&[b4::WOODCUTTERHUT])),
        new(Building, "foresters", F::Houses(&[b4::FORESTERHUT])),
        new(Building, "sawmills", F::Houses(&[b4::SAWMILL])),
        new(Building, "stonecutters", F::Houses(&[b4::STONECUTTERHUT])),
        new(Building, "stone-mines", F::Houses(&[b4::STONEMINE])),
        new(Building, "small-homes", F::Houses(&[b4::RESIDENCESMALL])),
        new(Building, "medium-homes", F::Houses(&[MEDIUM_HOME])),
        new(Building, "large-homes", F::Houses(&[LARGE_HOME])),

        new(Food, "food", F::Goods(&[g4::BREAD, g4::MEAT, g4::FISH], &[G3::Bread, G3::Meat, G3::Fish], &[G2::Bread, G2::Meat, G2::Fish])),
        part(Food, "bread", F::Goods(&[g4::BREAD], &[G3::Bread], &[G2::Bread])),
        part(Food, "meat", F::Goods(&[g4::MEAT], &[G3::Meat], &[G2::Meat])),
        part(Food, "fish", F::Goods(&[g4::FISH], &[G3::Fish], &[G2::Fish])),
        new(Food, "grain", F::Goods(&[g4::GRAIN], &[G3::Crop], &[G2::Grain])),
        new(Food, "flour", F::Goods(&[g4::FLOUR], &[G3::Flour], &[G2::Flour])),
        new(Food, "water", F::Goods(&[g4::WATER], &[G3::Water], &[G2::Water])),
        new(Food, "grain-farms", F::Houses(&[b4::GRAINFARM])),
        new(Food, "mills", F::Houses(&[b4::MILL])),
        new(Food, "bakeries", F::Houses(&[b4::BAKERY])),
        new(Food, "ranches", F::Houses(&[b4::ANIMALRANCH])),
        new(Food, "butchers", F::Houses(&[BUTCHER])),
        new(Food, "hunters", F::Houses(&[b4::HUNTERHUT])),
        new(Food, "fishers", F::Houses(&[b4::FISHERHUT])),
        new(Food, "waterworks", F::Houses(&[b4::WATERWORKHUT])),

        new(Mining, "ores", F::Goods(&[g4::COAL, g4::IRONORE, g4::GOLDORE, g4::SULFUR], &[G3::Coal, G3::IronOre, G3::GoldOre, G3::Sulfur, G3::Gems], &[G2::Coal, G2::IronOre, G2::Gold])),
        part(Mining, "coal", F::Goods(&[g4::COAL], &[G3::Coal], &[G2::Coal])),
        part(Mining, "iron-ore", F::Goods(&[g4::IRONORE], &[G3::IronOre], &[G2::IronOre])),
        part(Mining, "gold-ore", F::Goods(&[g4::GOLDORE], &[G3::GoldOre], &[G2::Gold])),
        part(Mining, "sulfur", F::Goods(&[g4::SULFUR], &[G3::Sulfur], &[])),
        part(Mining, "gems", F::Goods(&[], &[G3::Gems], &[])),
        new(Mining, "iron", F::Goods(&[g4::IRONBAR], &[G3::Iron], &[G2::Iron])),
        new(Mining, "coal-mines", F::Houses(&[b4::COALMINE])),
        new(Mining, "iron-mines", F::Houses(&[b4::IRONMINE])),
        new(Mining, "gold-mines", F::Houses(&[b4::GOLDMINE])),
        new(Mining, "sulfur-mines", F::Houses(&[b4::SULFURMINE])),
        new(Mining, "charcoal-makers", F::Houses(&[b4::CHARCOALMAKER])),
        new(Mining, "iron-smelters", F::Houses(&[b4::SMELTIRON])),
        new(Mining, "gold-smelters", F::Houses(&[b4::SMELTGOLD])),

        new(Mana, "mana", F::Mana),
        new(Mana, "drinks", F::Goods(&[g4::WINE, g4::MEAD, g4::TEQUILA, g4::SUNFLOWEROIL, g4::BEER, g4::LIQUOR], &[G3::Wine, G3::Mead, G3::Keg, G3::Liquor, G3::AgaveSpirit, G3::SunflowerOil], &[])),
        new(Mana, "for-drinks", F::Goods(&[g4::HONEY, g4::AGAVE, g4::SUNFLOWER, g4::RICE], &[G3::Honey, G3::Rice, G3::Agave, G3::Sunflower], &[])),
        new(Mana, "drink-makers", F::Houses(&[b4::VINYARD, b4::MEADMAKERHUT, b4::TEQUILAMAKERHUT, OIL_MAKER, b4::BREWERY, b4::DISTILLERY])),
        new(Mana, "drink-farms", F::Houses(&[b4::BEEKEEPERHUT, b4::AGAVEFARMERHUT, b4::SUNFLOWERFARMERHUT, b4::RICEFARM])),
        new(Mana, "small-temples", F::Houses(&[SMALL_TEMPLE])),
        new(Mana, "large-temples", F::Houses(&[LARGE_TEMPLE])),
        new(Mana, "spells", F::Spells),
        part(Mana, "spell-gift", F::Spell(spell::GIFT)),
        part(Mana, "spell-goods", F::Spell(spell::CONVERT_GOODS)),
        part(Mana, "spell-food", F::Spell(spell::FOOD)),
        part(Mana, "spell-land", F::Spell(spell::TERRAIN)),
        part(Mana, "spell-defence", F::Spell(spell::DEFENCE)),
        part(Mana, "spell-attack", F::Spell(spell::ATTACK)),
        part(Mana, "spell-soldiers", F::Spell(spell::SOLDIERS)),
        part(Mana, "spell-special", F::Spell(spell::SPECIAL)),

        new(Tools, "tools", F::Goods(
            &[g4::HAMMER, g4::SHOVEL, g4::AXE, g4::PICKAXE, g4::SAW, g4::SCYTHE, g4::ROD],
            &G3::TOOLS,
            &[G2::Hammer, G2::Shovel, G2::Axe, G2::PickAxe, G2::Saw, G2::Scythe, G2::RodAndLine, G2::Tongs, G2::Crucible, G2::Cleaver, G2::RollingPin, G2::Bow],
        )),
        part(Tools, "hammers", F::Goods(&[g4::HAMMER], &[G3::Hammer], &[G2::Hammer])),
        part(Tools, "shovels", F::Goods(&[g4::SHOVEL], &[G3::Blade], &[G2::Shovel])),
        part(Tools, "axes", F::Goods(&[g4::AXE], &[G3::Axe], &[G2::Axe])),
        part(Tools, "picks", F::Goods(&[g4::PICKAXE], &[G3::Pick], &[G2::PickAxe])),
        part(Tools, "saws", F::Goods(&[g4::SAW], &[G3::Saw], &[G2::Saw])),
        part(Tools, "scythes", F::Goods(&[g4::SCYTHE], &[G3::Scythe], &[G2::Scythe])),
        part(Tools, "rods", F::Goods(&[g4::ROD], &[G3::FishingRod], &[G2::RodAndLine])),
        new(Tools, "toolsmiths", F::Houses(&[b4::TOOLSMITH])),

        new(Others, "stores", F::Houses(&[b4::STORAGEAREA])),
        new(Others, "markets", F::Houses(&[b4::MARKETPLACE])),
        new(Others, "ports", F::Houses(&[b4::PORTA])),
        new(Others, "shipyards", F::Houses(&[b4::SHIPYARDA])),
        new(Others, "vehicle-halls", F::Houses(&[b4::VEHICLEHALL])),
        new(Others, "donkey-ranches", F::Houses(&[b4::DONKEYRANCH])),
        new(Others, "ammunition", F::Goods(&[g4::AMMO, g4::EXPLOSIVEARROW], &[], &[])),
        new(Others, "boats", F::Goods(&[], &[], &[G2::Boat])),
        new(Others, "war-machines", F::Vehicles(vt::WARMACHINE)),
        new(Others, "warships", F::Vehicles(vt::WARSHIP)),
        new(Others, "ferries", F::Vehicles(vt::FERRY)),
        new(Others, "trade-ships", F::Vehicles(vt::TRANSPORT)),
        new(Others, "carts", F::Vehicles(vt::CART)),
        new(Others, "wrecked", F::Wrecked),
        new(Others, "sunk", F::Sunk),
        new(Others, "ornaments", F::Houses(&EYECATCHERS)),

        Figure { group: None, ..new(Overview, "army", F::Number(Number::Army)) },
    ]
};

const BUTCHER: u16 = 8;
const MEDIUM_HOME: u16 = 41;
const LARGE_HOME: u16 = 42;
const SMALL_TEMPLE: u16 = 43;
const LARGE_TEMPLE: u16 = 44;
const OIL_MAKER: u16 = 81;
const EYECATCHERS: [u16; 12] = {
    let mut all = [bt::EYECATCHER_FIRST; 12];
    let mut n = 0;
    while n < 12 {
        all[n] += n as u16;
        n += 1;
    }
    all
};

/// Kinds of buildings of Settlers IV have smaller numbers.
const KINDS: usize = 128;

impl Number {
    /// The same in [`FIGURES`].
    pub fn figure(self) -> &'static Figure {
        let same = |f: &&Figure| matches!(f.from, From::Number(n) if n == self);
        FIGURES.iter().find(same).expect("every number is in the list")
    }
}

/// What one look at everybody of Settlers IV tells.
struct Counted {
    houses: [u32; KINDS],
    levels: [u32; 4],
    /// By level and [`Arm`].
    arms: [[u32; Arm::ALL]; 3],
}

fn count_s4(g: &Game) -> Vec<Counted> {
    let mut all: Vec<Counted> = g.players.iter().map(|_| Counted { houses: [0; KINDS], levels: [0; 4], arms: [[0; Arm::ALL]; 3] }).collect();
    for e in g.entities.iter().filter(|e| e.alive) {
        let Some(c) = all.get_mut(usize::from(e.owner).wrapping_sub(1)) else { continue };
        match &e.kind {
            Kind::Building(b) if b.site.is_none() => {
                if let Some(n) = c.houses.get_mut(usize::from(b4::canonical(b.btype))) {
                    *n += 1;
                }
            }
            Kind::Settler(s) => {
                let arm = match warrior_type(s.stype) {
                    wt::SWORD => Some(Arm::Sword),
                    wt::BOW => Some(Arm::Bow),
                    wt::SPECIAL => Some(Arm::Special),
                    wt::LEADER => None,
                    _ => continue,
                };
                let at = usize::from(level(s.stype).clamp(1, 4)) - 1;
                c.levels[at] += 1;
                if let (Some(arm), Some(l)) = (arm, c.arms.get_mut(at)) {
                    l[arm as usize] += 1;
                }
            }
            _ => {}
        }
    }
    all
}

/// The fighting strength abroad, in percent.
fn strength(g: &Game, player: u8) -> u32 {
    (g.offence(player).max(0) as u32) * 100 / 256
}

/// What somebody's army is worth at the moment ([`season::might`]), without the statistics of everybody.
pub fn might(g: &Game, player: u8) -> u32 {
    let mut levels = [0; 4];
    for e in g.entities.iter().filter(|e| e.alive && e.owner == player) {
        if let Kind::Settler(s) = &e.kind
            && matches!(warrior_type(s.stype), wt::SWORD | wt::BOW | wt::SPECIAL | wt::LEADER)
        {
            levels[usize::from(level(s.stype).clamp(1, 4)) - 1] += 1;
        }
    }
    let mana = usize::from(player).checked_sub(1).and_then(|n| g.players.get(n)).map_or(0, |p| p.mana_total);
    season::might(levels, strength(g, player), mana)
}

/// One number for everything somebody did; to beat others counts most.
fn points(g: &Game, player: u8) -> u32 {
    let Some(p) = g.players.get(usize::from(player).wrapping_sub(1)) else { return 0 };
    let t = &p.tally;
    let had = |goods: &[u8]| u64::from(g.had(player, goods));
    let of = |all: &mut dyn Iterator<Item = &u32>| all.map(|n| u64::from(*n)).sum::<u64>();
    let beaten = g.mil.players.get(usize::from(player) - 1).map_or(0, |m| m.kills);
    // in twentieths of a point
    let all = 10 * u64::from(beaten)
        + 2 * of(&mut t.people.values())
        + 6 * u64::from(trained(g, player))
        + 4 * had(&[g4::GOLDBAR])
        + 2 * had(&[g4::COAL, g4::IRONORE, g4::GOLDORE, g4::SULFUR, g4::BREAD, g4::MEAT])
        + had(&[g4::FISH])
        + 2 * of(&mut t.buildings.values())
        + 4 * u64::from(p.mana_total);
    (all / 20) as u32
}

fn trained(g: &Game, player: u8) -> u32 {
    let of = |p: &wusel_game::game::PlayerState| {
        let fights = |k: &u16| matches!(warrior_type(*k), wt::SWORD | wt::BOW | wt::SPECIAL | wt::LEADER);
        p.tally.people.iter().filter(|(k, _)| fights(k)).map(|(_, n)| n).sum()
    };
    g.players.get(usize::from(player).wrapping_sub(1)).map_or(0, of)
}

/// Ammunition, spears … : an empty list means that nobody there makes it.
fn sum<T: Copy>(goods: &[T], made: impl Fn(T) -> u32) -> Option<u32> {
    (!goods.is_empty()).then(|| goods.iter().map(|g| made(*g)).sum())
}

fn of_s4(g: &Game, c: &[Counted], player: u8, from: From) -> Option<u32> {
    let at = usize::from(player).checked_sub(1)?;
    let (p, c, m) = (g.players.get(at)?, c.get(at)?, g.mil.players.get(at));
    match from {
        From::Number(_) => None,
        From::Goods(all, _, _) => sum(all, |n| p.produced.get(usize::from(n)).copied().unwrap_or(0)),
        From::Houses(all) => Some(all.iter().filter_map(|k| c.houses.get(usize::from(*k))).sum()),
        From::Level(n) => c.levels.get(usize::from(n) - 1).copied(),
        From::Arm(n, arm) => c.arms.get(usize::from(n) - 1).map(|l| l[arm as usize]),
        From::Trained => Some(trained(g, player)),
        From::Built => Some(p.tally.buildings.values().sum()),
        From::Defence => Some((g.defence(player).max(0) as u32) * 100 / 256),
        From::Points => Some(points(g, player)),
        From::Might => Some(season::might(c.levels, strength(g, player), p.mana_total)),
        From::Mana => Some(p.mana_total),
        From::Spells => m.map(|m| m.spell_casts.iter().sum()),
        From::Spell(k) => m.map(|m| m.spell_casts.get(usize::from(k)).copied().unwrap_or(0)),
        From::Wrecked => Some(g.veh.stats.get(at).map_or(0, |v| v.kills.iter().sum())),
        From::Sunk => Some(g.veh.stats.get(at).map_or(0, |v| v.losses.iter().sum())),
        From::Vehicles(kind) => Some(g.veh.stats.get(at).map_or(0, |v| v.produced[usize::from(kind)])),
    }
}

fn of_s3(g: &S3, player: u8, from: From) -> Option<u32> {
    let p = g.players.get(usize::from(player).checked_sub(1)?)?;
    match from {
        From::Goods(_, all, _) => sum(all, |n: G3| p.statistics.produced.get(n.index()).copied().unwrap_or(0)),
        From::Trained => Some(p.statistics.soldiers),
        From::Level(n @ 1..=3) | From::Arm(n, _) => {
            let fights = |arm: A3| match from {
                From::Arm(_, a) => arm == [A3::Swordsman, A3::Bowman, A3::Pikeman][a as usize],
                _ => true,
            };
            let fits = |m: &&wusel_s3::movable::Movable| m.player == player - 1 && m.kind.arm().is_some_and(fights) && usize::from(m.kind.level()).min(2) == usize::from(n) - 1;
            Some(g.movables.iter().filter(fits).count() as u32)
        }
        _ => None,
    }
}

fn of_s2(g: &S2, player: u8, from: From) -> Option<u32> {
    let p = g.players.get(usize::from(player).checked_sub(1)?)?;
    match from {
        From::Goods(_, _, all) => sum(all, |n: G2| p.statistics.made_of[n]),
        _ => None,
    }
}

impl Match {
    /// Every number of [`FIGURES`] that somebody in this match can have, and what everybody has of it
    /// now, by player.
    pub fn figures(&self) -> Vec<(&'static Figure, Now)> {
        let samples = self.samples();
        let (s4, s3, s2) = match &self.part {
            Part::S4(g) => (Some(&**g), None, None),
            Part::S3(g) => (None, Some(&**g), None),
            Part::S2(g) => (None, None, Some(&**g)),
            Part::Wl(_) => (None, None, None),
            Part::Mixed(m) => (Some(&m.s4), m.s3(), m.s2()),
        };
        let counted = s4.map(count_s4).unwrap_or_default();
        let mixed = if let Part::Mixed(m) = &self.part { Some(m) } else { None };
        let game = |player: u8| match mixed {
            Some(m) if m.plays_s2(player) => (None, None, s2),
            Some(m) if m.plays_s3(player) => (None, s3, None),
            Some(_) => (s4, None, None),
            None => (s4, s3, s2),
        };
        let one = |f: &'static Figure| {
            if let From::Number(n) = f.from {
                let counts = self.counts(n);
                return (f, samples.iter().map(|s: &Sample| counts.then_some(s[n as usize])).collect());
            }
            let of = |player: u8| match game(player) {
                (Some(g), ..) => of_s4(g, &counted, player, f.from),
                (_, Some(g), _) => of_s3(g, player, f.from),
                (.., Some(g)) => of_s2(g, player, f.from),
                _ => None,
            };
            (f, (1..=self.players()).map(of).collect())
        };
        FIGURES.iter().map(one).filter(|(_, now): &(_, Now)| now.iter().any(Option::is_some)).collect()
    }

    /// The games of this match have this number at all ([`Number`] says where it is always 0).
    fn counts(&self, n: Number) -> bool {
        match (&self.part, n) {
            (Part::S2(_), Number::Lost | Number::Army) | (Part::S3(_), Number::Lost) => false,
            (Part::Wl(_), Number::Weapons | Number::Army) | (Part::Mixed(_), Number::Strength) => false,
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_formats::{defines, own};

    #[test]
    fn every_number_has_one_line_and_a_name_of_its_own() {
        for (i, f) in FIGURES.iter().enumerate() {
            assert!(FIGURES[..i].iter().all(|o| o.key != f.key), "{}", f.key);
            assert!(!f.key.is_empty() && f.key.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-'), "{}", f.key);
        }
        for n in Number::ALL {
            assert_eq!(FIGURES.iter().filter(|f| matches!(f.from, From::Number(m) if m == n)).count(), 1, "{n:?}");
        }
        // those of a group stand together, and no part is the first
        let groups: Vec<Group> = FIGURES.iter().filter_map(|f| f.group).collect();
        assert!(groups.is_sorted());
        assert!(Group::ALL.iter().all(|g| FIGURES.iter().find(|f| f.group == Some(*g)).is_some_and(|f| !f.part)));
    }

    /// The numbers that the rules have no name for are the right ones.
    #[test]
    fn the_houses_are_what_they_are_called() {
        let of = |key: &str| {
            let f = FIGURES.iter().find(|f| f.key == key).unwrap();
            let From::Houses(all) = f.from else { panic!("{key}") };
            all.iter().filter_map(|k| own::name(defines::BUILDING_TYPES, own::BUILDING_TYPES, b4::plain(*k).into())).collect::<Vec<_>>()
        };
        for (key, name) in [
            ("butchers", "BUILDING_SLAUGHTERHOUSE"), ("medium-homes", "BUILDING_RESIDENCEMEDIUM"), ("large-homes", "BUILDING_RESIDENCEBIG"),
            ("small-temples", "BUILDING_SMALLTEMPLE"), ("large-temples", "BUILDING_BIGTEMPLE"), ("ports", "BUILDING_PORT"),
            ("shipyards", "BUILDING_SHIPYARD"), ("castles", "BUILDING_CASTLE"), ("large-towers", "BUILDING_GUARDTOWERBIG"),
        ] {
            assert_eq!(of(key), [name], "{key}");
        }
        assert!(of("drink-makers").contains(&"BUILDING_SUNFLOWEROILMAKERHUT"), "{:?}", of("drink-makers"));
        assert!(of("ornaments").len() == 12 && of("ornaments").iter().all(|n| n.contains("EYECATCHER")), "{:?}", of("ornaments"));
    }
}
