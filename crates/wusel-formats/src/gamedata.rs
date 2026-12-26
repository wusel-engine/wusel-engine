//! Game rule data from `GameData/*.xml` (12). Entities are referenced by
//! the game's symbolic names; [`Names`] resolves them to numbers.

use crate::{Error, Result, defines, read_file};
use std::collections::HashMap;
use std::path::Path;

/// Name → number resolution: the global define table [G] and the small
/// enum translator [T].
#[derive(Clone)]
pub struct Names {
    global: HashMap<&'static str, i32>,
}

impl Default for Names {
    fn default() -> Self {
        let mut global = HashMap::new();
        for table in [
            defines::MAP_OBJECT_TYPES,
            defines::MAP_OBJECT_ANIMATION_JOBS,
            defines::BUILDING_TYPES,
            defines::BUILDING_GFX_JOBS_INCL_PATCHES,
            defines::ANIMAL_TYPES,
            defines::ANIMAL_GFX_JOBS,
            defines::ACCESSORIES,
            defines::EFFECTS,
            defines::SETTLER_JOB_LISTS,
            defines::SOUND_EFFECTS,
            defines::VEHICLE_TYPES,
            defines::VEHICLE_GFX_JOBS,
            defines::SETTLER_TYPES,
            defines::SETTLER_JOB_PARTS_ANIMATIONS,
            defines::GOODS,
            defines::ANIMAL_LAND_TYPES,
            crate::own::GOODS,
            crate::own::SETTLER_TYPES,
            crate::own::BUILDING_TYPES,
        ] {
            for &(v, n) in table {
                global.entry(n).or_insert(v);
            }
        }
        Self { global }
    }
}

const TRANSLATOR: &[(&str, &[&str])] = &[
    ("RACE_", &["ROMAN", "VIKING", "MAYA", "DARK", "TROJAN"]),
    (
        "HOUSE_KIND_",
        &[
            "BUILDINGSITE",
            "SIMPLE",
            "WORKUP",
            "ANIMALRANCH",
            "PRODUCTION",
            "WORKSHOP",
            "GATHER",
            "MINE",
            "FARM",
            "LOOKOUTTOWER",
            "MILITARY",
            "BARRACK",
            "STORAGE",
            "TRADE",
            "RESIDENCE",
            "CASTLE",
            "SMALLTEMPLE",
            "BIGTEMPLE",
            "DARKTEMPLE",
            "EYECATCHER",
            "MUSHROOMFARM",
            "MANAKOPTERHALL",
        ],
    ),
    (
        "SEARCH_",
        &[
            "NO_SEARCH",
            "FISH",
            "GRAIN_SEED_POS",
            "GRAIN",
            "AGAVE_SEED_POS",
            "AGAVE",
            "TREE_SEED_POS",
            "TREE_SEED_POS_MAYA",
            "TREE",
            "VINE_SEED_POS",
            "VINE",
            "BEEHIVE_SEED_POS",
            "BEEHIVE",
            "MUSHROOM_SEED_POS",
            "MUSHROOM",
            "STONE",
            "VENISON",
            "WATER",
            "GOLD",
            "IRON",
            "COAL",
            "GRANITE",
            "SULFUR",
            "DARK_LAND",
            "GREEN_LAND",
            "SUNFLOWER_SEED_POS",
            "SUNFLOWER",
        ],
    ),
];

/// Task types (`CEntityTask::*`), value = index except the gap at 36.
pub const TASKS: &[(&str, i32)] = &[
    ("GO_VIRTUAL", 0),
    ("WORK_VIRTUAL", 1),
    ("WAIT_VIRTUAL", 2),
    ("PRODUCE_VIRTUAL", 3),
    ("PUT_GOOD_VIRTUAL", 4),
    ("GET_GOOD_VIRTUAL", 5),
    ("GO", 6),
    ("GO_TO_POS", 7),
    ("GO_TO_DESTINATION", 8),
    ("GUARD_DESTINATION", 9),
    ("GO_TO_TARGET", 10),
    ("ENTER_TARGET", 11),
    ("ATTACK_TARGET", 12),
    ("RESOURCE_GATHERING", 13),
    ("GO_HOME", 14),
    ("GO_TARGET_OFFSET", 15),
    ("WORK", 16),
    ("WAIT", 17),
    ("GO_TO_SOURCE_PILE", 18),
    ("GO_TO_DESTINATION_PILE", 19),
    ("GET_GOOD_CHANGE_JOB", 20),
    ("PUT_GOOD", 21),
    ("GET_GOOD", 22),
    ("LOAD_GOOD", 23),
    ("CHECKIN", 24),
    ("PLANT", 25),
    ("CHANGE_JOB", 26),
    ("IDLE", 27),
    ("WORK_ON_ENTITY", 28),
    ("WORK_ON_ENTITY_VIRTUAL", 29),
    ("RESOURCE_GATHERING_VIRTUAL", 30),
    ("SEARCH", 31),
    ("ATTACK_REACTION", 32),
    ("GO_TO_POS_ROUGHLY", 33),
    ("HEAL_ENTITY", 34),
    ("HEAL_ENTITY_VIRTUAL", 35),
    ("GO_TO_TARGET_ROUGHLY", 37),
    ("CHANGE_TYPE_AT_BARRACKS", 38),
    ("CHANGE_JOB_COME_TO_WORK", 39),
];

const ROLES: &[&str] = &[
    "CARRIER",
    "DIGGER",
    "BUILDER",
    "HOUSE_WORKER",
    "FREE_WORKER",
    "PLANTER",
    "SOLDIER",
    "HUNTER",
    "PRIEST",
    "SABOTEUR",
    "PIONEER",
    "GEOLOGIST",
    "GARDENER",
    "DARK_GARDENER",
    "MUSHROOMFARMER",
    "SHAMAN",
    "SLAVE",
    "FLEE",
    "THIEF",
    "DONKEY",
    "DOOR",
    "TOWER_SOLDIER",
    "SQUAD_LEADER",
    "HJB",
];
const PLANTS: &[(&str, i32)] = &[
    ("VINE", 0),
    ("AGAVE", 1),
    ("TREE", 2),
    ("GRAIN", 3),
    ("MUSHROOM", 4),
    ("HIVE", 6),
    ("SUNFLOWER", 7),
];

impl Names {
    /// Global define [G]; unknown or empty → −1.
    pub fn g(&self, name: &str) -> i32 {
        self.global.get(name.trim()).copied().unwrap_or(-1)
    }

    /// Define translator [T]; unknown → −1.
    pub fn t(&self, name: &str) -> i32 {
        let name = name.trim();
        for (prefix, vals) in TRANSLATOR {
            if let Some(rest) = name.strip_prefix(prefix) {
                return vals
                    .iter()
                    .position(|v| *v == rest)
                    .map_or(-1, |i| i as i32);
            }
        }
        if let Some(t) = name.strip_prefix("CEntityTask::") {
            if t.is_empty() {
                // two steps of the Trojan ammunition maker have no name: walks in the house
                return 0;
            }
            return TASKS.iter().find(|e| e.0 == t).map_or(-1, |e| e.1);
        }
        if let Some(t) = name.strip_prefix("TRIGGER_") {
            return trigger::number(t).unwrap_or(-1);
        }
        if let Some(p) = name.strip_prefix("CDecoObjMgr::") {
            return PLANTS.iter().find(|e| e.0 == p).map_or(-1, |e| e.1);
        }
        if let Some(r) = name.strip_suffix("_ROLE") {
            return ROLES
                .iter()
                .position(|v| *v == r)
                .map_or(-1, |i| i as i32 + 1);
        }
        match name {
            "PERMANENT" => 0,
            "TIMED" => 1,
            "EVENT" => 2,
            _ => -1,
        }
    }
}

/// C `atoi`: optional sign and leading digits; anything else → 0.
pub fn atoi(s: &str) -> i32 {
    let s = s.trim_start();
    let (neg, digits) = match s.as_bytes().first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    let v = digits
        .bytes()
        .take_while(u8::is_ascii_digit)
        .fold(0i64, |a, b| (a * 10 + (b - b'0') as i64).min(1 << 40));
    (if neg { -v } else { v }) as i32
}

type Node<'a, 'i> = roxmltree::Node<'a, 'i>;

fn elems<'a, 'i>(n: Node<'a, 'i>) -> impl Iterator<Item = Node<'a, 'i>> {
    n.children().filter(|c| c.is_element())
}

fn child<'a, 'i>(n: Node<'a, 'i>, tag: &str) -> Option<Node<'a, 'i>> {
    elems(n).find(|c| c.has_tag_name(tag))
}

/// Text of the first child `tag`; missing → "".
fn text<'a>(n: Node<'a, '_>, tag: &str) -> &'a str {
    child(n, tag).and_then(|c| c.text()).unwrap_or("").trim()
}

fn int(n: Node, tag: &str) -> i32 {
    atoi(text(n, tag))
}

fn offset(n: Node, tag: &str) -> (i32, i32) {
    child(n, tag).map_or((0, 0), |c| (int(c, "xOffset"), int(c, "yOffset")))
}

/// Slot and sound of a part of a house.
fn patch(names: &Names, p: Node) -> Patch {
    let sound = child(p, "sound");
    Patch {
        job: 0,
        kind: 2,
        ticks: 0,
        slot: int(p, "slot"),
        sound: sound.map_or(0, |s| names.g(text(s, "def")).max(0)),
        sound_frame: sound.map_or(0, |s| int(s, "frame")),
        sound_random: sound.map_or(100, |s| match int(s, "random") {
            0 => 100,
            r => r,
        }),
    }
}

/// A cell mask: rows of 32 bits, bit 31 = leftmost cell.
#[derive(Debug, Clone, Default)]
pub struct Mask(pub Vec<u32>);

impl Mask {
    /// Cells of the mask as (dx, dy) relative to the hotspot.
    pub fn cells(&self, hotspot: (i32, i32)) -> impl Iterator<Item = (i32, i32)> + '_ {
        self.0.iter().enumerate().flat_map(move |(r, &row)| {
            (0..32)
                .filter(move |b| row & (0x8000_0000 >> b) != 0)
                .map(move |b| (b - hotspot.0, r as i32 - hotspot.1))
        })
    }

    pub fn is_empty(&self) -> bool {
        self.0.iter().all(|&r| r == 0)
    }
}

fn mask(n: Node, tag: &str) -> Mask {
    Mask(
        child(n, tag)
            .map(|c| {
                elems(c)
                    .map(|v| atoi(v.text().unwrap_or("")) as u32)
                    .collect()
            })
            .unwrap_or_default(),
    )
}

#[derive(Debug, Clone)]
pub struct PileSlot {
    pub offset: (i32, i32),
    pub good: i32,
    /// 0 = output, 1 = input, 4 = generic stock slot.
    pub kind: i32,
    /// Drawn as part of the building image instead of on its cell
    /// (`patch` 1; honoured by some house kinds only).
    pub patch: bool,
    pub pixel_offset: (i32, i32),
}

#[derive(Debug, Clone)]
pub struct SoldierSpot {
    pub offset: (i32, i32),
    pub direction: i32,
    /// On the roof/battlement: a bowman spot.
    pub top: bool,
}

#[derive(Debug, Clone)]
pub struct Patch {
    pub job: i32,
    pub kind: i32,
    pub ticks: i32,
    pub slot: i32,
    pub sound: i32,
    pub sound_frame: i32,
    pub sound_random: i32,
}

#[derive(Debug, Clone, Default)]
pub struct BuildingInfo {
    pub id: i32,
    pub hotspot: (i32, i32),
    /// It takes much ground: another cloud of dust when it falls.
    pub big: bool,
    pub stone: i32,
    pub boards: i32,
    pub gold: i32,
    pub footprint: Mask,
    pub dig: Mask,
    pub block: Mask,
    pub repelling: Mask,
    pub water: Mask,
    pub water_block: Mask,
    pub water_free: Mask,
    /// (dx, dy, dir)
    pub builders: Vec<(i32, i32, i32)>,
    pub flag: (i32, i32),
    pub door: (i32, i32),
    pub working_pos: (i8, i8),
    pub miniflag: (i32, i32),
    pub piles: Vec<PileSlot>,
    pub soldiers: Vec<SoldierSpot>,
    pub patch_settler_slot: i32,
    pub house_kind: i32,
    pub inhabitant: i32,
    pub tool: i32,
    pub production_delay: i32,
    pub dummy: i32,
    pub influence_radius: i32,
    pub explorer_radius: i32,
    pub working_area_radius: i32,
    pub search_type: i32,
    /// Full hit points (the file stores half); 0 → derived from cost.
    pub hitpoints: i32,
    pub armor: i32,
    pub anim_lists: Vec<i32>,
    pub patches: Vec<Patch>,
}

/// The numbers of the triggers that steps of the workers' lists name.
pub mod trigger {
    /// Those with a name of their own, from 1 on.
    const NAMES: [&str; 16] = [
        "COALMINE_PUSHOUT",
        "COALMINE_PUSHIN",
        "MILLER_WORK",
        "BAKER_WORK",
        "BAKER_SMALLSMOKE",
        "SMELTGOLD_MELTED",
        "SMELTGOLD_SMOKE",
        "SMELTIRON_MELTED",
        "SMELTIRON_SMOKE",
        "TOOLSMITH_SMOKE",
        "TOOLSMITH_SMALLSMOKE",
        "WEAPONSMITH_SMOKE",
        "WEAPONSMITH_SMALLSMOKE",
        "SMALLTOWER_DAMAGE_SMOKE",
        "BIGTOWER_DAMAGE_SMOKE",
        "LOOKOUT",
    ];

    /// The number of a name without its `TRIGGER_`.
    pub(super) fn number(name: &str) -> Option<i32> {
        if let Some(i) = NAMES.iter().position(|n| *n == name) {
            return Some(i as i32 + 1);
        }
        let (what, slot) = name.split_once("_SLOT")?;
        let first = match what {
            "START" => 17,
            "STOP" => 27,
            "CLEAR" => 37,
            _ => return None,
        };
        slot.parse::<i32>().ok().filter(|slot| (0..10).contains(slot)).map(|slot| first + slot)
    }

    /// A lookout tower sees enemies: its bell or horn.
    pub const LOOKOUT: i32 = 16;

    /// What happens to a part of the house.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Slot {
        Start,
        Stop,
        Clear,
    }

    /// The triggers for the ten slots of a house.
    pub fn slot(trigger: i32) -> Option<(Slot, i32)> {
        let what = match trigger {
            17..=26 => Slot::Start,
            27..=36 => Slot::Stop,
            37..=46 => Slot::Clear,
            _ => return None,
        };
        Some((what, (trigger - 17) % 10))
    }
}

/// Smoke or steam that a step of a worker's list lets out of his house.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Smoke {
    /// Its number among the effects.
    pub job: i32,
    pub ticks: i32,
    pub frame: i32,
    /// In pixels from the house's point.
    pub at: (i32, i32),
    /// It begins with the animation before this one and ends with the one after it.
    pub rises: bool,
}

/// What a step of a worker's list starts at his house (`TRIGGER_*`).
#[derive(Debug, Clone, Default)]
pub struct Trigger {
    pub smoke: Option<Smoke>,
    /// A part of the house, with its own slot and sound.
    pub patch: Option<Patch>,
}

#[derive(Debug, Clone)]
pub struct JobNode {
    pub task: i32,
    pub job_part: i32,
    pub x: i32,
    pub y: i32,
    pub dir: i32,
    pub duration: i32,
    pub forward: bool,
    pub visible: bool,
    pub entity: i32,
    pub trigger: i32,
}

#[derive(Debug, Clone)]
pub struct ObjectInfo {
    pub id: i32,
    pub blocking: i32,
    pub building: i32,
    pub repellent: bool,
    pub ping_pong: bool,
}

#[derive(Debug, Clone)]
pub struct SettlerInfo {
    pub id: i32,
    pub anim_lists: Vec<i32>,
    pub role: i32,
    pub speed: i32,
    pub health: i32,
    pub armor: i32,
    pub damage: i32,
    pub plant: i32,
    pub tool: i32,
    pub misc: i32,
    pub searches: Vec<i32>,
}

#[derive(Debug, Clone)]
pub struct VehicleInfo {
    pub id: i32,
    pub boards: i32,
    pub iron: i32,
    pub hitpoints: i32,
    pub armor: i32,
    pub damage: i32,
    pub fire_delay: i32,
    pub max_ammo: i32,
}

pub const TRIBES: usize = 5;

#[derive(Clone)]
pub struct GameData {
    pub names: Names,
    /// [tribe] → building type → info
    pub buildings: Vec<HashMap<i32, BuildingInfo>>,
    /// [tribe] → job list → nodes
    pub jobs: Vec<HashMap<i32, Vec<JobNode>>>,
    /// [tribe] → `TRIGGER_*` → what it starts; those that only start, stop or clear a slot of
    /// the house are not in it
    pub triggers: Vec<HashMap<i32, Trigger>>,
    pub objects: HashMap<i32, ObjectInfo>,
    /// [tribe] → settler type → info
    pub settlers: Vec<HashMap<i32, SettlerInfo>>,
    pub vehicles: Vec<HashMap<i32, VehicleInfo>>,
}

fn parse_doc(path: &Path) -> Result<String> {
    let raw = read_file(path)?;
    Ok(String::from_utf8_lossy(&raw).into_owned())
}

fn xml_err(path: &Path, e: roxmltree::Error) -> Error {
    Error::Invalid(format!("{}: {e}", path.display()))
}

/// Iterate `race` elements of `root` as (tribe index, element).
fn races<'a, 'i>(names: &Names, root: Node<'a, 'i>) -> Vec<(usize, Node<'a, 'i>)> {
    elems(root)
        .filter(|r| r.has_tag_name("race"))
        .filter_map(|r| {
            let t = names.t(r.attribute("id").unwrap_or(""));
            (0..TRIBES as i32).contains(&t).then_some((t as usize, r))
        })
        .collect()
}

impl GameData {
    /// Load from the game's `GameData` directory; `multiplayer` selects
    /// `SettlerValuesMp.xml` where there is one.
    pub fn load(dir: &Path, multiplayer: bool) -> Result<Self> {
        let names = Names::default();
        let mut gd = GameData {
            buildings: vec![HashMap::new(); TRIBES],
            jobs: vec![HashMap::new(); TRIBES],
            triggers: vec![HashMap::new(); TRIBES],
            objects: HashMap::new(),
            settlers: vec![HashMap::new(); TRIBES],
            vehicles: vec![HashMap::new(); TRIBES],
            names,
        };
        gd.load_buildings(&dir.join("buildingInfo.xml"))?;
        gd.load_jobs(&dir.join("jobInfo.xml"))?;
        // (only smoke and moving parts of the houses are missing without it)
        if let Err(e) = gd.load_triggers(&dir.join("BuildingTrigger.xml")) {
            log::warn!("{e}");
        }
        gd.load_objects(&dir.join("objectInfo.xml"))?;
        // (the Gold Edition has these files in its archives, and one table of settlers for all games)
        let there = |name: &str| crate::install::resolve(&dir.join(name)).exists();
        let settlers = ["SettlerValuesMp.xml", "SettlerValues.xml"];
        let own_table = there(settlers[0]);
        gd.load_settlers(&dir.join(settlers[usize::from(!(multiplayer && own_table))]))?;
        if there("VehicleInfo.xml") {
            gd.load_vehicles(&dir.join("VehicleInfo.xml"))?;
        }
        gd.as_in_the_history_edition(multiplayer && !own_table);
        Ok(gd)
    }

    /// The few numbers the History Edition has changed, for whoever has the Gold Edition: everybody
    /// in a network match reads them from the own files, and they must be the same for all. Only
    /// the numbers of the Gold Edition are replaced, not what somebody has put into their files.
    /// `soldiers`: those of a match with others, which only the History Edition has a table for.
    fn as_in_the_history_edition(&mut self, soldiers: bool) {
        let (fisher, healer) = (self.names.g("BUILDING_FISHERHUT"), self.names.g("BUILDING_HEALERHUT"));
        let trojans = self.names.t("RACE_TROJAN") as usize;
        // (with 8 most of a fisher's area lay on the shore)
        for b in self.buildings.iter_mut().filter_map(|b| b.get_mut(&fisher)).filter(|b| b.working_area_radius == 8) {
            b.working_area_radius = 20;
        }
        if let Some(b) = self.buildings[trojans].get_mut(&healer).filter(|b| b.explorer_radius == 15) {
            b.explorer_radius = 5;
        }
        let bowmen = [("SETTLER_BOWMAN_01", 60, 75), ("SETTLER_BOWMAN_02", 105, 120), ("SETTLER_BOWMAN_03", 135, 160)];
        for (name, before, now) in bowmen.into_iter().filter(|_| soldiers) {
            let id = self.names.g(name);
            if let Some(s) = self.settlers[trojans].get_mut(&id).filter(|s| s.health == before) {
                s.health = now;
                s.damage += i32::from(name.ends_with('3') && s.damage == 7);
            }
        }
    }

    fn load_buildings(&mut self, path: &Path) -> Result<()> {
        let src = parse_doc(path)?;
        let doc = roxmltree::Document::parse(&src).map_err(|e| xml_err(path, e))?;
        let n = &self.names;
        for (tribe, race) in races(n, doc.root_element()) {
            for b in elems(race).filter(|e| e.has_tag_name("building")) {
                let id = n.g(b.attribute("id").unwrap_or(""));
                if id <= 0 {
                    continue;
                }
                let stone = int(b, "stone");
                let boards = int(b, "boards");
                let gold = int(b, "gold");
                let hp = int(b, "Hitpoints") * 2;
                let info = BuildingInfo {
                    id,
                    hotspot: (int(b, "iHotSpotX"), int(b, "iHotSpotY")),
                    big: child(b, "bitBoundingRect")
                        .is_some_and(|r| (int(r, "maxX") - int(r, "minX")) * (int(r, "maxY") - int(r, "minY")) >= 90),
                    stone,
                    boards,
                    gold,
                    footprint: mask(b, "buildingPosLines"),
                    dig: mask(b, "digPosLines"),
                    block: mask(b, "blockPosLines"),
                    repelling: mask(b, "repealingPosLines"),
                    water: mask(b, "waterPosLines"),
                    water_block: mask(b, "waterBlockPosLines"),
                    water_free: mask(b, "waterFreePosLines"),
                    builders: elems(b)
                        .filter(|e| e.has_tag_name("builderInfo"))
                        .map(|e| (int(e, "xOffset"), int(e, "yOffset"), int(e, "dir")))
                        .collect(),
                    flag: offset(b, "flag"),
                    door: offset(b, "door"),
                    working_pos: {
                        // (values near 980 say that the building has no place of its own for
                        // it: healer huts and barracks work around themselves)
                        let (x, y) = offset(b, "workingpos");
                        if x > 500 || y > 500 { (0, 0) } else { (x as i8, y as i8) }
                    },
                    miniflag: offset(b, "miniflag"),
                    piles: elems(b)
                        .filter(|e| e.has_tag_name("pile"))
                        .map(|p| PileSlot {
                            offset: (int(p, "xOffset"), int(p, "yOffset")),
                            good: n.g(text(p, "good")),
                            kind: int(p, "type"),
                            patch: int(p, "patch") == 1,
                            pixel_offset: (int(p, "xPixelOffset"), int(p, "yPixelOffset")),
                        })
                        .collect(),
                    soldiers: elems(b)
                        .filter(|e| e.has_tag_name("settler"))
                        .map(|s| SoldierSpot {
                            offset: (int(s, "xOffset"), int(s, "yOffset")),
                            direction: int(s, "direction"),
                            top: text(s, "top") == "true",
                        })
                        .collect(),
                    patch_settler_slot: int(b, "patchSettlerSlot"),
                    house_kind: n.t(text(b, "kind")),
                    inhabitant: n.g(text(b, "inhabitant")).max(0),
                    tool: n.g(text(b, "tool")),
                    production_delay: int(b, "productiondelay").clamp(0, 255),
                    dummy: int(b, "dummyValue"),
                    influence_radius: int(b, "influenceRadius"),
                    explorer_radius: int(b, "explorerRadius"),
                    working_area_radius: int(b, "workingAreaRadius"),
                    search_type: n.t(text(b, "searchType")),
                    hitpoints: if hp > 0 {
                        hp
                    } else {
                        (4 * (stone + boards + gold)).min(250)
                    },
                    armor: int(b, "Armor"),
                    anim_lists: child(b, "animLists")
                        .map(|a| elems(a).map(|l| n.g(l.text().unwrap_or(""))).collect())
                        .unwrap_or_default(),
                    patches: child(b, "patches")
                        .map(|ps| {
                            elems(ps)
                                .map(|p| Patch {
                                    job: n.g(text(p, "job")),
                                    kind: n.t(text(p, "type")),
                                    ticks: int(p, "ticks"),
                                    ..patch(n, p)
                                })
                                .collect()
                        })
                        .unwrap_or_default(),
                };
                self.buildings[tribe].insert(id, info);
            }
        }
        Ok(())
    }

    fn load_jobs(&mut self, path: &Path) -> Result<()> {
        let src = parse_doc(path)?;
        let doc = roxmltree::Document::parse(&src).map_err(|e| xml_err(path, e))?;
        let n = &self.names;
        for (tribe, race) in races(n, doc.root_element()) {
            for j in elems(race).filter(|e| e.has_tag_name("job")) {
                let id = n.g(j.attribute("id").unwrap_or(""));
                let nodes = elems(j)
                    .filter(|e| e.has_tag_name("node"))
                    .map(|nd| JobNode {
                        task: n.t(text(nd, "task")),
                        job_part: n.g(text(nd, "jobPart")),
                        x: int(nd, "x"),
                        y: int(nd, "y"),
                        dir: int(nd, "dir"),
                        duration: int(nd, "duration"),
                        forward: int(nd, "forward") != 0,
                        visible: int(nd, "visible") != 0,
                        entity: n.g(text(nd, "entity")).max(0),
                        trigger: n.t(text(nd, "trigger")),
                    })
                    .collect();
                self.jobs[tribe].insert(id, nodes);
            }
        }
        Ok(())
    }

    fn load_triggers(&mut self, path: &Path) -> Result<()> {
        let src = parse_doc(path)?;
        let doc = roxmltree::Document::parse(src.trim_start_matches('\u{feff}')).map_err(|e| xml_err(path, e))?;
        let n = &self.names;
        for (tribe, race) in races(n, doc.root_element()) {
            for t in elems(race).filter(|e| e.has_tag_name("trigger")) {
                let id = n.t(t.attribute("id").unwrap_or(""));
                let smoke = child(t, "effect").map(|e| Smoke {
                    job: n.g(text(e, "def")),
                    ticks: int(e, "duration"),
                    frame: int(e, "frame"),
                    at: (int(e, "x"), int(e, "y")),
                    rises: int(e, "smoke") != 0,
                });
                let part = child(t, "patch").map(|p| Patch { job: n.g(text(p, "def")), ticks: int(p, "duration"), ..patch(n, p) });
                let found = Trigger { smoke: smoke.filter(|s| s.job > 0), patch: part.filter(|p| p.job > 0) };
                if id > 0 && (found.smoke.is_some() || found.patch.is_some()) {
                    self.triggers[tribe].insert(id, found);
                }
            }
        }
        Ok(())
    }

    fn load_objects(&mut self, path: &Path) -> Result<()> {
        let src = parse_doc(path)?;
        let doc = roxmltree::Document::parse(&src).map_err(|e| xml_err(path, e))?;
        for o in elems(doc.root_element()).filter(|e| e.has_tag_name("object")) {
            let id = self.names.g(o.attribute("id").unwrap_or(""));
            let info = ObjectInfo {
                id,
                blocking: int(o, "blocking"),
                building: int(o, "building"),
                repellent: int(o, "repellent") != 0,
                ping_pong: int(o, "pingPong") != 0,
            };
            self.objects.insert(id, info);
        }
        Ok(())
    }

    fn load_settlers(&mut self, path: &Path) -> Result<()> {
        let src = parse_doc(path)?;
        let doc = roxmltree::Document::parse(&src).map_err(|e| xml_err(path, e))?;
        let n = &self.names;
        for (tribe, race) in races(n, doc.root_element()) {
            for s in elems(race).filter(|e| e.has_tag_name("settler")) {
                let id = n.g(s.attribute("id").unwrap_or(""));
                let info = SettlerInfo {
                    id,
                    anim_lists: child(s, "animLists")
                        .map(|a| elems(a).map(|l| n.g(l.text().unwrap_or(""))).collect())
                        .unwrap_or_default(),
                    role: n.t(text(s, "role")).max(0),
                    speed: int(s, "speed"),
                    health: int(s, "health"),
                    armor: int(s, "armor"),
                    damage: int(s, "damage"),
                    plant: n.t(text(s, "other")),
                    tool: n.g(text(s, "tool")),
                    misc: int(s, "misc"),
                    searches: child(s, "search")
                        .map(|a| elems(a).map(|l| n.t(l.text().unwrap_or(""))).collect())
                        .unwrap_or_default(),
                };
                self.settlers[tribe].insert(id, info);
            }
        }
        // tribes 1..4 copy the Roman entry for undefined settler types
        let roman = self.settlers[0].clone();
        for t in 1..TRIBES {
            for (id, info) in &roman {
                let e = self.settlers[t].entry(*id).or_insert_with(|| info.clone());
                if e.role == 0 {
                    *e = info.clone();
                }
            }
        }
        Ok(())
    }

    fn load_vehicles(&mut self, path: &Path) -> Result<()> {
        let src = parse_doc(path)?;
        let doc = roxmltree::Document::parse(&src).map_err(|e| xml_err(path, e))?;
        let n = &self.names;
        for (tribe, race) in races(n, doc.root_element()) {
            for v in elems(race).filter(|e| e.has_tag_name("vehicle")) {
                let id = n.g(v.attribute("id").unwrap_or(""));
                let info = VehicleInfo {
                    id,
                    boards: int(v, "Boards"),
                    iron: int(v, "Ironbars"),
                    hitpoints: int(v, "Hitpoints") * 2,
                    armor: int(v, "Armor"),
                    damage: int(v, "Damage"),
                    fire_delay: int(v, "ReadyToFireDelay"),
                    max_ammo: int(v, "MaxAmmo"),
                };
                self.vehicles[tribe].insert(id, info);
            }
        }
        Ok(())
    }

    /// Job list `id` for `tribe`, falling back to the Roman list.
    pub fn job(&self, tribe: usize, id: i32) -> Option<&[JobNode]> {
        self.jobs[tribe]
            .get(&id)
            .or_else(|| self.jobs[0].get(&id))
            .map(Vec::as_slice)
    }
}
