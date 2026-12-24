// SPDX-License-Identifier: GPL-3.0-or-later

//! Names for the numbers in map files, and what is known about the things
//! behind them.
//!
//! A name is written once into every saved map, so it must never change its
//! meaning. Numbers without a name become `s4:#123`; that way nothing is lost.

use crate::doc::{Game, ThingKind};
use crate::terrain::Kind;
use crate::wl;
use wusel_formats::defines;

/// Settlers IV calls its things `OBJECT_TREE01A`; here it is `s4:tree01a`.
fn s4_table(kind: Option<ThingKind>) -> (&'static [(i32, &'static str)], &'static str) {
    match kind {
        None | Some(ThingKind::Animal) => (defines::MAP_OBJECT_TYPES, "OBJECT_"),
        Some(ThingKind::Building) => (defines::BUILDING_TYPES, "BUILDING_"),
        Some(ThingKind::Settler) => (defines::SETTLER_TYPES, "SETTLER_"),
        Some(ThingKind::Vehicle) => (defines::VEHICLE_TYPES, "VEHICLE_"),
        Some(ThingKind::Goods) => (defines::GOODS, "GOOD_"),
    }
}

#[rustfmt::skip]
const S3_BUILDINGS: &[&str] = &[
    "", "stock", "lumberjack", "stonecutter", "sawmill", "forester", "lookout_tower", "coalmine",
    "goldmine", "ironmine", "goldmelt", "ironmelt", "toolsmith", "weaponsmith", "winegrower", "tower",
    "big_tower", "mill", "castle", "barrack", "baker", "slaughterhouse", "distillery", "pig_farm",
    "farm", "fisher", "small_livinghouse", "medium_livinghouse", "big_livinghouse", "sulfurmine",
    "waterworks", "catapult_works", "dockyard", "harbor", "market_place", "hospital", "rice_farm",
    "gemsmine", "brewery", "charcoal_burner", "gunpowder_works", "big_temple_1", "temple_1",
    "big_temple_2", "temple_2", "big_temple_3", "temple_3", "ballista_works", "cannon_works",
    "donkey_farm", "great_gong", "beekeeping", "mead_brewery", "laboratory", "temple_4", "big_temple_4",
    "sulfurmine_2",
];

#[rustfmt::skip]
const S3_SETTLERS: &[&str] = &[
    "bearer", "digger", "bricklayer", "lumberjack", "stonecutter", "swordsman_1", "sawmiller",
    "forester", "bowman_1", "melter", "miner", "smith", "miller", "baker", "slaughterer", "pikeman_1",
    "farmer", "fisherman", "waterworker", "dockworker", "", "healer", "geologist", "thief",
    "charcoal_burner", "distiller", "brewer", "gunpowder_maker", "pig_farmer", "winegrower",
    "bowman_2", "pikeman_2", "swordsman_2", "bowman_3", "pikeman_3", "swordsman_3", "mage", "",
    "rice_farmer", "donkey", "pioneer", "catapult", "", "cargo_ship", "ferry", "beekeeper",
    "mead_brewer", "alchemist",
];

#[rustfmt::skip]
const S3_GOODS: &[&str] = &[
    "", "plank", "stone", "trunk", "bread", "coal", "goldore", "ironore", "fish", "crop", "gold",
    "iron", "blade", "hammer", "axe", "pick", "saw", "fishingrod", "sword", "bow", "spear", "wine",
    "flour", "pig", "meat", "sulfur", "water", "rice", "gems", "keg", "gunpowder", "", "scythe",
    "liquor", "mead", "honey",
];

/// Kinds of objects in Settlers III: first number, how many, name.
const S3_OBJECTS: &[(u16, u16, &str)] = &[
    (1, 8, "big_stone"),
    (9, 4, "stone"),
    (13, 8, "boundary_stone"),
    (21, 8, "small_stone"),
    (29, 5, "wreck"),
    (34, 1, "grave"),
    (35, 3, "small_plant"),
    (38, 3, "mushroom"),
    (41, 2, "tree_stump"),
    (43, 2, "dead_tree"),
    (45, 4, "cactus"),
    (49, 1, "bones"),
    (50, 3, "flower"),
    (53, 4, "small_shrub"),
    (57, 5, "shrub"),
    (62, 6, "reed"),
    (68, 17, "tree"),
    (111, 4, "reef"),
    (115, 13, "cuttable_stone"),
];

const S2_ANIMALS: [&str; 6] = ["rabbit", "fox", "stag", "deer", "duck", "sheep"];

/// So many kinds of decorations Settlers II has.
const S2_DECORATIONS: u16 = 54;

fn unnamed(game: Game, id: u32) -> String {
    format!("{}:#{id}", game.prefix())
}

/// The number in `s4:#123`.
fn number(name: &str) -> Option<u32> {
    name.strip_prefix('#')?.parse().ok()
}

fn from_list(game: Game, list: &[&str], id: u16) -> String {
    match list.get(id as usize) {
        Some(n) if !n.is_empty() => format!("{}:{n}", game.prefix()),
        _ => unnamed(game, id as u32),
    }
}

fn in_list(list: &[&str], name: &str) -> Option<u16> {
    let i = list.iter().position(|n| !n.is_empty() && *n == name);
    i.map(|i| i as u16).or_else(|| number(name)?.try_into().ok())
}

/// The name of a natural object. In Settlers II the number is the object type
/// times 256 plus its index.
pub fn object(game: Game, id: u16) -> String {
    let p = game.prefix();
    match game {
        Game::S4 => s4_name(None, id),
        Game::S3 => match S3_OBJECTS.iter().find(|o| (o.0..o.0 + o.1).contains(&id)) {
            Some((first, 1, name)) if id == *first => format!("{p}:{name}"),
            Some((first, _, name)) => format!("{p}:{name}_{}", id - first + 1),
            None => unnamed(game, id as u32),
        },
        Game::S2 => {
            let (kind, index) = (id >> 8, id & 0xFF);
            let tree = kind.saturating_sub(0xC4) * 4 + (index >> 6);
            match kind {
                0xC4..=0xC6 if index & 0x30 == 0x30 && index & 15 <= 13 && tree <= 8 => {
                    format!("{p}:tree_{}.{}", tree + 1, index & 15)
                }
                0xCC | 0xCD if (1..=6).contains(&index) => {
                    format!("{p}:granite_{}.{index}", kind - 0xCC + 1)
                }
                0xC8 if index < S2_DECORATIONS => format!("{p}:decoration_{index}"),
                _ => unnamed(game, id as u32),
            }
        }
        Game::S1 => match crate::s1::name(id) {
            Some(name) => format!("{p}:{name}"),
            None => unnamed(game, id.into()),
        },
        // its maps have names, no numbers
        Game::Widelands => unnamed(game, id as u32),
    }
}

fn s4_name(kind: Option<ThingKind>, id: u16) -> String {
    let (table, prefix) = s4_table(kind);
    match defines::name(table, id as i32).and_then(|n| n.strip_prefix(prefix)) {
        Some(n) if id != 0 => format!("s4:{}", n.to_ascii_lowercase()),
        _ => unnamed(Game::S4, id as u32),
    }
}

fn s4_number(kind: Option<ThingKind>, name: &str) -> Option<u16> {
    let (table, prefix) = s4_table(kind);
    let id = defines::value(table, &format!("{prefix}{}", name.to_ascii_uppercase()));
    id.map(|v| v as u32).or_else(|| number(name))?.try_into().ok()
}

/// The number of an object in the files of `game`; `None` if the name belongs
/// to another game.
pub fn object_number(game: Game, name: &str) -> Option<u16> {
    let name = own_part(game, name)?;
    let named = match game {
        Game::S4 => return s4_number(None, name),
        Game::S3 => S3_OBJECTS.iter().find_map(|&(first, count, kind)| {
            if count == 1 && kind == name {
                return Some(first);
            }
            let n: u16 = name.strip_prefix(kind)?.strip_prefix('_')?.parse().ok()?;
            (1..=count).contains(&n).then(|| first + n - 1)
        }),
        Game::S2 => s2_object_number(name),
        Game::S1 => crate::s1::number(name),
        Game::Widelands => None,
    };
    named.or_else(|| number(name)?.try_into().ok())
}

fn s2_object_number(name: &str) -> Option<u16> {
    if let Some(n) = name.strip_prefix("decoration_") {
        return n.parse::<u16>().ok().filter(|&n| n < S2_DECORATIONS).map(|n| 0xC800 + n);
    }
    let (kind, n) = name.split_once('.')?;
    let n: u16 = n.parse().ok()?;
    let (kind, k) = kind.split_once('_')?;
    let k = k.parse::<u16>().ok()?.checked_sub(1)?;
    match kind {
        "tree" if k <= 8 && n <= 13 => Some((0xC4 + k / 4) << 8 | (k % 4) << 6 | 0x30 | n),
        "granite" if k <= 1 && (1..=6).contains(&n) => Some((0xCC + k) << 8 | n),
        _ => None,
    }
}

/// `bakery` of `s2:bakery` if the name belongs to the game.
fn own_part(game: Game, name: &str) -> Option<&str> {
    name.strip_prefix(game.prefix())?.strip_prefix(':')
}

/// The name of a building, settler, vehicle, good or animal.
pub fn thing(game: Game, kind: ThingKind, id: u16) -> String {
    match (game, kind) {
        (Game::S4, ThingKind::Animal) => unnamed(game, id as u32),
        (Game::S4, _) => s4_name(Some(kind), id),
        (Game::S3, ThingKind::Building) => from_list(game, S3_BUILDINGS, id),
        (Game::S3, ThingKind::Settler | ThingKind::Vehicle) => from_list(game, S3_SETTLERS, id),
        (Game::S3, ThingKind::Goods) => from_list(game, S3_GOODS, id),
        (Game::S2, ThingKind::Animal) if (1..=6).contains(&id) => {
            format!("s2:{}", S2_ANIMALS[id as usize - 1])
        }
        (Game::Widelands, ThingKind::Animal) if (1..=wl::CRITTERS.len()).contains(&id.into()) => {
            wl::full(wl::CRITTERS[id as usize - 1])
        }
        _ => unnamed(game, id as u32),
    }
}

pub fn thing_number(game: Game, kind: ThingKind, name: &str) -> Option<u16> {
    let name = own_part(game, name)?;
    let list = match (game, kind) {
        (Game::S4, ThingKind::Animal) => return number(name)?.try_into().ok(),
        (Game::S4, _) => return s4_number(Some(kind), name),
        (Game::S3, ThingKind::Building) => S3_BUILDINGS,
        (Game::S3, ThingKind::Settler | ThingKind::Vehicle) => S3_SETTLERS,
        (Game::S3, ThingKind::Goods) => S3_GOODS,
        (Game::S2, ThingKind::Animal) => {
            let i = S2_ANIMALS.iter().position(|a| *a == name);
            return i.map(|i| i as u16 + 1).or_else(|| number(name)?.try_into().ok());
        }
        (Game::Widelands, ThingKind::Animal) => {
            let i = wl::CRITTERS.iter().position(|a| *a == name);
            return i.map(|i| i as u16 + 1).or_else(|| number(name)?.try_into().ok());
        }
        _ => return number(name)?.try_into().ok(),
    };
    in_list(list, name)
}

/// Those of Settlers III by the rules of Settlers IV come last ([`S4_OWN_TRIBES`]).
const S4_TRIBES: [&str; 9] = ["roman", "viking", "maya", "dark", "trojan", "egyptian", "asian", "amazon", "roman_3"];
// (the last four are those of Settlers IV who live by the rules of III)
const S3_TRIBES: [&str; 8] = ["roman", "egyptian", "asian", "amazon", "viking", "maya", "trojan", "roman_4"];

const WL_TRIBES: [&str; 5] = ["barbarians", "empire", "atlanteans", "frisians", "amazons"];

fn tribes(game: Game) -> &'static [&'static str] {
    match game {
        Game::Widelands => &WL_TRIBES,
        Game::S4 => &S4_TRIBES,
        Game::S3 => &S3_TRIBES,
        _ => &[],
    }
}

/// Whether a map of this game can say which tribe somebody has.
pub fn has_tribes(game: Game) -> bool {
    !tribes(game).is_empty()
}

/// Tribes only this engine has in Settlers IV: the original game knows none of these numbers.
pub const S4_OWN_TRIBES: std::ops::RangeInclusive<u32> = 5..=8;

/// Name of a tribe by its number in the map file.
pub fn tribe(game: Game, id: u32) -> String {
    match tribes(game).get(id as usize) {
        Some(n) => format!("{}:{n}", game.prefix()),
        None => unnamed(game, id),
    }
}

pub fn tribe_number(game: Game, name: &str) -> Option<u32> {
    let name = own_part(game, name)?;
    tribes(game).iter().position(|t| *t == name).map(|i| i as u32).or_else(|| number(name))
}

/// What an object is, as far as the editor and its checks need to know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectKind {
    Tree,
    /// Stone that can be cut.
    Stone,
    /// Grows on land and is only looked at.
    Plant,
    DesertPlant,
    /// Only in the water.
    WaterPlant,
    /// In the water and on its shore.
    ShorePlant,
    /// Swamps of Settlers III.
    Reed,
    Shell,
    Wreck,
    Skeleton,
    Snowman,
    /// Any other thing.
    Other,
}

/// The first words of names; the first match counts.
#[rustfmt::skip]
const KINDS: &[(&str, ObjectKind)] = &[
    ("s4:tree", ObjectKind::Tree), ("s4:darktree", ObjectKind::Tree), ("s4:jungle_tree", ObjectKind::Tree),
    ("s4:stonemine", ObjectKind::Stone), ("s4:darkstonemine", ObjectKind::Stone),
    ("s4:reeve", ObjectKind::WaterPlant), ("s4:wave", ObjectKind::WaterPlant),
    ("s4:reed", ObjectKind::ShorePlant), ("s4:seeweed", ObjectKind::ShorePlant),
    ("s4:waterlily", ObjectKind::ShorePlant), ("s4:mussel", ObjectKind::Shell),
    ("s4:wreck", ObjectKind::Wreck), ("s4:skeletondesert", ObjectKind::Skeleton),
    ("s4:snowman", ObjectKind::Snowman),
    ("s4:cactus", ObjectKind::DesertPlant), ("s4:desertbush", ObjectKind::DesertPlant),
    ("s4:palmplant", ObjectKind::Plant),
    ("s4:bush", ObjectKind::Plant), ("s4:grass", ObjectKind::Plant), ("s4:flower", ObjectKind::Plant),
    ("s4:mushroom", ObjectKind::Plant), ("s4:foliage", ObjectKind::Plant), ("s4:branch", ObjectKind::Plant),
    ("s4:darkbush", ObjectKind::Plant), ("s4:darkrope", ObjectKind::Plant),
    ("s4:darkspitter", ObjectKind::Plant), ("s4:special_flower", ObjectKind::Plant),
    ("s4:evilmushroom", ObjectKind::Plant), ("s4:grape", ObjectKind::Plant), ("s4:wheat", ObjectKind::Plant),
    ("s3:tree_stump", ObjectKind::Other), ("s3:tree", ObjectKind::Tree),
    ("s3:cuttable_stone", ObjectKind::Stone),
    ("s3:reed", ObjectKind::Reed), ("s3:reef", ObjectKind::WaterPlant), ("s3:wreck", ObjectKind::Wreck),
    ("s3:cactus", ObjectKind::DesertPlant), ("s3:bones", ObjectKind::Skeleton),
    ("s3:small_plant", ObjectKind::Plant), ("s3:mushroom", ObjectKind::Plant),
    ("s3:flower", ObjectKind::Plant), ("s3:small_shrub", ObjectKind::Plant), ("s3:shrub", ObjectKind::Plant),
    ("s2:tree", ObjectKind::Tree), ("s2:granite", ObjectKind::Stone),
    ("s1:tree", ObjectKind::Tree), ("s1:pine", ObjectKind::Tree), ("s1:stone", ObjectKind::Stone),
    ("s1:water", ObjectKind::WaterPlant), ("s1:palm", ObjectKind::DesertPlant),
    ("s1:cactus", ObjectKind::DesertPlant), ("s1:skeleton", ObjectKind::Skeleton),
    ("wl:grass", ObjectKind::Plant), ("wl:bush", ObjectKind::Plant), ("wl:cactus", ObjectKind::DesertPlant),
    // (the last two are seashells)
    ("wl:skeleton2", ObjectKind::Shell), ("wl:skeleton4", ObjectKind::Shell),
    ("wl:mushroom1", ObjectKind::Plant), ("wl:mushroom2", ObjectKind::Plant),
];

pub fn object_kind(name: &str) -> ObjectKind {
    if let Some(own) = name.strip_prefix("wl:") {
        if wl::tree(own).is_some() {
            return ObjectKind::Tree;
        }
        // `greenland_rocks3`; add-ons have names like these too
        if own.rsplit_once("_rocks").is_some_and(|(_, n)| n.parse::<u8>().is_ok()) {
            return ObjectKind::Stone;
        }
    }
    KINDS.iter().find(|k| name.starts_with(k.0)).map_or(ObjectKind::Other, |k| k.1)
}

impl ObjectKind {
    /// Whether it can stand on a ground. This is what the shipped maps show;
    /// it is asked after every stroke, so only things that would look wrong
    /// or do harm are refused.
    pub fn fits(self, ground: Kind) -> bool {
        use Kind::*;
        let land = matches!(ground, Grass | DryGrass | Rock | Mountain | Desert);
        match self {
            ObjectKind::Tree => land || ground == Beach,
            ObjectKind::Stone | ObjectKind::Other | ObjectKind::DesertPlant => land,
            ObjectKind::Plant => land,
            ObjectKind::WaterPlant => ground == Water,
            ObjectKind::ShorePlant => land || matches!(ground, Water | Beach),
            ObjectKind::Reed => matches!(ground, Swamp | Water | Beach),
            ObjectKind::Shell => land || ground == Beach,
            ObjectKind::Wreck => matches!(ground, Water | Beach),
            ObjectKind::Skeleton => ground == Desert,
            ObjectKind::Snowman => ground == Snow,
        }
    }
}

/// How far around an object nobody can walk, and how far nothing can be
/// built (0 = not even at its own place, `None` = no limit). From the flags in
/// the shipped maps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Footprint {
    pub walk: Option<u8>,
    pub build: Option<u8>,
    /// People walk through it on a beach. So it is with all trees.
    pub open_beach: bool,
}

const fn foot(walk: u8, build: u8) -> Footprint {
    Footprint { walk: Some(walk), build: Some(build), open_beach: false }
}

const NO_FOOT: Footprint = Footprint { walk: None, build: None, open_beach: false };

/// The first words of names and their size; the first match counts.
#[rustfmt::skip]
const FOOTPRINTS: &[(&str, Footprint)] = &[
    ("s4:stonebrownish6", foot(1, 3)), ("s4:stonegreyish10", foot(0, 1)), ("s4:stonegreyish1", foot(1, 3)),
    ("s4:stonedarkish9", foot(1, 3)), ("s4:stonedarkish_b06", foot(1, 3)), ("s4:stonedarkish_g01", foot(1, 3)), ("s4:waggondestr", foot(1, 3)),
    ("s4:stonebrownish9", NO_FOOT),
    ("s4:stonemine", foot(1, 2)), ("s4:darkstonemine", foot(1, 2)),
    ("s4:stone", foot(0, 1)), ("s4:tree", foot(0, 1)), ("s4:darktree", foot(0, 1)),
    ("s4:jungle_tree", foot(0, 1)), ("s4:cactus", foot(0, 1)), ("s4:scarecrow", foot(0, 1)),
    ("s4:grave", foot(0, 1)), ("s4:evilmushroom", foot(0, 1)), ("s4:mushroom_dark", foot(0, 1)),
    ("s4:mushroomcycle", foot(1, 2)), ("s4:celticcross", foot(1, 2)), ("s4:well", foot(1, 2)),
    ("s4:columnruins_a", foot(0, 1)), ("s4:columnruins_e", foot(1, 2)), ("s4:columnruins_w", foot(1, 2)),
    ("s4:columnruins_s2", foot(0, 1)), ("s4:columnruins_s3", foot(1, 2)),
    ("s4:columnruins_s", foot(2, 4)), ("s4:ruin", foot(2, 5)),
    ("s4:reeve1", Footprint { build: Some(1), ..NO_FOOT }), ("s4:reeve3", Footprint { build: Some(1), ..NO_FOOT }), ("s4:pond", foot(2, 3)),
    ("s4:darkpond", foot(2, 3)),
    ("s3:cuttable_stone_13", NO_FOOT), ("s3:cuttable_stone", foot(1, 1)),
    ("s3:big_stone_1", foot(1, 1)), ("s3:boundary_stone", foot(1, 1)), ("s3:grave", foot(1, 1)),
    ("s3:cactus_4", NO_FOOT), ("s3:cactus", foot(0, 0)),
    ("s3:dead_tree", foot(0, 0)), ("s3:tree_stump", NO_FOOT),
    ("s3:tree", foot(0, 0)),
    ("s1:sandstone", foot(0, 0)), ("s1:cross", foot(0, 0)), ("s1:cactus", foot(0, 0)), ("s1:dead_tree", foot(0, 0)),
    ("s1:palm", foot(0, 0)), ("s1:water_tree", foot(0, 0)), ("s1:water_stone", foot(0, 0)),
    // too rare in the shipped maps to be sure
    ("s4:runestone", foot(0, 1)), ("s4:gate", foot(1, 2)), ("s4:castle", foot(2, 4)),
    ("s4:pharos", foot(2, 4)), ("s4:colossus", foot(2, 4)), ("s4:moai", foot(0, 1)),
    ("s4:alchemist", foot(0, 1)), ("s4:base_morbus", foot(2, 4)), ("s4:trojanhorse", foot(2, 4)),
    ("s4:hive", foot(0, 1)), ("s4:snowman", foot(0, 1)), ("s4:darksnowman", foot(0, 1)),
];

pub fn footprint(name: &str) -> Footprint {
    if let Some(size) = name.strip_prefix("wl:").and_then(wl::size) {
        return if size == 0 { NO_FOOT } else { foot(0, size - 1) };
    }
    if let Some(f) = FOOTPRINTS.iter().find(|f| name.starts_with(f.0)) {
        return Footprint { open_beach: object_kind(name) == ObjectKind::Tree, ..f.1 };
    }
    match object_kind(name) {
        ObjectKind::Tree | ObjectKind::Stone if !name.starts_with("s4:") && !name.starts_with("s3:") => foot(0, 1),
        _ => Footprint::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_number_comes_back() {
        for game in Game::ALL {
            let mut seen = std::collections::BTreeMap::new();
            for id in (1..600).chain(0xC300..0xCF00).chain([u16::MAX]) {
                let name = object(game, id);
                assert_eq!(object_number(game, &name), Some(id), "{name}");
                assert!(seen.insert(name, id).is_none());
                assert_eq!(Game::of(&object(game, id)), Some(game));
            }
            for kind in ThingKind::ALL {
                let mut seen = std::collections::BTreeSet::new();
                for id in 0..=300 {
                    let name = thing(game, kind, id);
                    assert_eq!(thing_number(game, kind, &name), Some(id), "{name}");
                    assert!(seen.insert(name));
                }
            }
            for id in [0, 1, 2, 3, 4, 5, 255, 70000] {
                assert_eq!(tribe_number(game, &tribe(game, id)), Some(id));
            }
        }
        assert_eq!(object(Game::S4, 1), "s4:tree01a");
        assert_eq!(object(Game::S2, 0xC43D), "s2:tree_1.13");
        assert_eq!(object(Game::S3, 68), "s3:tree_1");
        assert_eq!(object_number(Game::S4, "s2:tree_1.0"), None);
        assert_eq!(thing(Game::S4, ThingKind::Building, 10), "s4:bakery");
    }

    #[test]
    fn kinds_and_sizes() {
        assert_eq!(object_kind("s4:tree01a"), ObjectKind::Tree);
        assert_eq!(object_kind("s3:tree_stump_1"), ObjectKind::Other);
        assert_eq!(footprint("s4:stonegreyish10"), foot(0, 1));
        assert_eq!(footprint("s4:stonegreyish1"), foot(1, 3));
        assert_eq!(footprint("s4:bush1"), Footprint::default());
        assert_eq!(footprint("s3:cuttable_stone_1"), foot(1, 1));
        assert_eq!(footprint("s3:stone_1"), Footprint::default());
        assert!(!ObjectKind::Tree.fits(Kind::Water) && ObjectKind::WaterPlant.fits(Kind::Water));
    }
}
