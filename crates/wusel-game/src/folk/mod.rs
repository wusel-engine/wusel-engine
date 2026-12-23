//! Tribes of The Settlers III that play by the rules of The Settlers IV as
//! tribes of their own: Egyptians (5), Asians (6), Amazons (7) and the Romans
//! of the third game (8).
//!
//! A tribe is a table in `data/tribes/`, the same on every machine. It names
//! a *kin* among the tribes of the game's files, whose ground plans, workers
//! and animations it starts with, and says what is different. [`extend`] adds
//! the tribes to the rules once these are loaded; from then on most of the
//! rules do not know that they are not in the files.
//!
//! The words of a table, one line each:
//!
//! * `tribe` name (the end of its keys in the settings of the spells)
//! * `kin` tribe of the files
//! * `ground` classes of ground it builds on
//! * `swap` good of the kin, own good
//! * `without` building of the kin it does not have; `instead`: and the own
//!   one that has its place in the menus
//! * `drink` good, then the buildings that make it, raw materials first
//! * `transport` goods in the order in which carriers take them
//! * `building` boards, stones, gold; then `from` tribe building: another
//!   ground plan than the kin's, `worker`: whose people work in it, and `swap`
//!   as above for this building only
//! * `fighter` name, weapon: the special soldier
//! * `soldier` type, one of the files to move like, health, damage, misc
//! * `vehicle` type, tribe to take the rest from, boards, iron, health,
//!   armour, damage, reload time, most shots; `ammo` good, without this line
//!   they shoot with mana
//! * `spell` slot, effect, mana, radius, least, most, seconds
//! * `convert` good, good; `terrain` ground, ground; `gift` good, chance, pieces

use crate::ids::building;
use crate::magic::spell;
use crate::rules::Rules;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;
use wusel_formats::cfg::Value;
use wusel_formats::gamedata::{BuildingInfo, JobNode, Names};

/// Tribes of the game's files.
pub const ORIGINAL: usize = 5;
pub const EGYPTIANS: u8 = 5;
pub const ASIANS: u8 = 6;
pub const AMAZONS: u8 = 7;
pub const ROMANS_3: u8 = 8;

const TABLES: [(u8, &str); 4] = [
    (EGYPTIANS, include_str!("../../data/tribes/egyptians.txt")),
    (ASIANS, include_str!("../../data/tribes/asians.txt")),
    (AMAZONS, include_str!("../../data/tribes/amazons.txt")),
    (ROMANS_3, include_str!("../../data/tribes/romans.txt")),
];

/// Settler types of the special soldiers, first level: hits bowmen harder.
pub const SLINGER: u16 = 71;
/// Burns everybody around his target, from close by.
pub const FIRELANCER: u16 = 74;
/// Whoever is in his net cannot move.
pub const NETTHROWER: u16 = 77;
/// Heals everybody around him at once.
pub const STANDARDBEARER: u16 = 80;

/// What a spell does. The first ones are those of the files' tribes, by tribe
/// and number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Of(u8, u8),
    /// Bowmen of the enemy become pioneers.
    Pioneers,
    /// Trees are gone.
    BurnWood,
    /// Trees come up.
    Forest,
    /// Bowmen of the enemy cannot shoot.
    NoArrows,
    /// Own soldiers from the target come to the priest at once.
    CallHelp,
}

const EFFECTS: &[(&str, Effect)] = &[
    ("gift", Effect::Of(0, spell::GIFT)),
    ("convert", Effect::Of(0, spell::CONVERT_GOODS)),
    ("terrain", Effect::Of(0, spell::TERRAIN)),
    ("morefish", Effect::Of(0, spell::FOOD)),
    ("moregame", Effect::Of(1, spell::FOOD)),
    ("crops", Effect::Of(2, spell::FOOD)),
    ("mines", Effect::Of(4, spell::FOOD)),
    ("shield", Effect::Of(0, spell::DEFENCE)),
    ("freeze", Effect::Of(1, spell::DEFENCE)),
    ("sendfoes", Effect::Of(2, spell::DEFENCE)),
    ("lightning", Effect::Of(0, spell::ATTACK)),
    ("fury", Effect::Of(1, spell::ATTACK)),
    ("defect", Effect::Of(0, spell::SOLDIERS)),
    ("fear", Effect::Of(1, spell::SOLDIERS)),
    ("promote", Effect::Of(2, spell::SOLDIERS)),
    ("resources", Effect::Of(0, spell::SPECIAL)),
    ("stones", Effect::Of(2, spell::SPECIAL)),
    ("eye", Effect::Of(4, spell::SPECIAL)),
    ("pacify", Effect::Of(4, spell::SOLDIERS)),
    ("pioneers", Effect::Pioneers),
    ("burnwood", Effect::BurnWood),
    ("forest", Effect::Forest),
    ("noarrows", Effect::NoArrows),
    ("callhelp", Effect::CallHelp),
];

const SLOTS: [&str; 8] = ["GIFT", "CONVERT", "FOOD", "TERRAIN", "DEFENCE", "ATTACK", "SOLDIERS", "SPECIAL"];

#[derive(Clone, Copy, Debug)]
pub struct Spell {
    pub effect: Effect,
    /// Mana, radius, least, most, seconds.
    numbers: [i32; 5],
}

struct House {
    id: i32,
    price: [i32; 3],
    /// Tribe and building whose plan it has, if not the kin's.
    from: Option<(u8, i32)>,
    worker: Option<i32>,
    swaps: Vec<(i32, i32)>,
}

struct Soldier {
    id: i32,
    like: i32,
    health: i32,
    damage: i32,
    misc: i32,
}

struct Vehicle {
    id: i32,
    from: u8,
    numbers: [i32; 7],
}

/// One tribe's table.
pub struct Folk {
    pub tribe: u8,
    pub name: &'static str,
    /// The tribe of the files it starts from. Scripts take it for this one.
    pub kin: u8,
    ground: u16,
    swaps: Vec<(i32, i32)>,
    without: Vec<i32>,
    instead: Vec<(i32, i32)>,
    pub drink: u8,
    /// The buildings that make it, the last one the drink itself.
    pub brewing: Vec<u16>,
    transport: Vec<u8>,
    houses: Vec<House>,
    /// People who come with a plan of another tribe than the kin.
    workers: BTreeMap<u16, u8>,
    /// Special soldier of the first level, and his weapon.
    pub fighter: u16,
    pub weapon: u8,
    soldiers: Vec<Soldier>,
    vehicles: Vec<Vehicle>,
    pub ammo: Option<u8>,
    pub spells: [Spell; 8],
    convert: (i32, i32),
    terrain: (i32, i32),
    gift: Vec<[i32; 3]>,
}

static FOLKS: LazyLock<Vec<Folk>> =
    LazyLock::new(|| TABLES.iter().map(|(tribe, text)| read(*tribe, text).unwrap_or_else(|e| panic!("tribe {tribe}: {e}"))).collect());

/// All tribes with a table, in the order of their numbers.
pub fn all() -> &'static [Folk] {
    &FOLKS
}

/// The table of a tribe; `None`: one of the files'.
pub fn get(tribe: u8) -> Option<&'static Folk> {
    FOLKS.iter().find(|f| f.tribe == tribe)
}

/// The tribe of the files that is nearest to it: itself for those.
pub fn kin(tribe: u8) -> u8 {
    get(tribe).map_or(tribe, |f| f.kin)
}

/// Whether a match can have the tribe.
pub fn exists(tribe: u8) -> bool {
    (tribe as usize) < ORIGINAL || get(tribe).is_some()
}

/// Classes of ground a tribe builds on.
pub fn builds_on(tribe: u8, class: u8) -> bool {
    match (tribe, get(tribe)) {
        (_, Some(f)) => class < 16 && f.ground & 1 << class != 0,
        (1, _) => matches!(class, 1 | 3 | 9),
        (2, _) => matches!(class, 1 | 3 | 4),
        (4, _) => matches!(class, 1 | 3 | 4 | 9),
        _ => matches!(class, 1 | 3),
    }
}

/// Good of `good` as a tribe with a table has it: what its kin would make of
/// it, and of that its own.
pub fn own_good(tribe: u8, good: u8) -> u8 {
    get(tribe).map_or(good, |f| swapped(i32::from(crate::script_api::convert_good(f.kin, good)), &[&f.swaps]) as u8)
}

/// What spell `k` of a tribe does.
pub fn effect(tribe: u8, k: u8) -> Effect {
    get(tribe).and_then(|f| f.spells.get(k as usize)).map_or(Effect::Of(tribe, k), |s| s.effect)
}

/// The end of a tribe's keys in the settings of the spells.
pub fn magic_name(tribe: u8) -> &'static str {
    match tribe {
        1 => "Viking",
        2 => "Maya",
        3 => "Dark",
        4 => "Trojan",
        _ => get(tribe).map_or("Roman", |f| f.name),
    }
}

/// A special soldier and his level (1..3), if he is one of these tribes'.
pub fn soldier(stype: u16) -> Option<(&'static Folk, u8)> {
    FOLKS.iter().find(|f| (f.fighter..f.fighter + 3).contains(&stype)).map(|f| (f, (stype - f.fighter) as u8 + 1))
}

/// The building a tribe has where its kin's menus have `btype`.
pub fn own_building(tribe: u8, btype: u16) -> Option<u16> {
    let Some(f) = get(tribe) else { return Some(btype) };
    let id = i32::from(btype);
    match f.instead.iter().find(|i| i.0 == id) {
        Some(i) => Some(i.1 as u16),
        None => (!f.without.contains(&id)).then_some(btype),
    }
}

/// The special soldier a tribe has where its kin has `stype`.
pub fn own_soldier(tribe: u8, stype: u16) -> u16 {
    let own = get(tribe).and_then(|f| f.soldiers.iter().find(|s| s.like == i32::from(stype)));
    own.map_or(stype, |s| s.id as u16)
}

/// The tribe and building of the game's files whose ground plan a building
/// has, and whose picture fits on it.
pub fn plan(tribe: u8, btype: u16) -> (u8, u16) {
    let Some(f) = get(tribe) else { return (tribe, btype) };
    let base = i32::from(building::canonical(btype));
    let from = f.houses.iter().find(|h| h.id == base).and_then(|h| h.from);
    from.map_or((f.kin, btype), |(t, b)| (t, if b == base { btype } else { b as u16 }))
}

/// The tribe of the game's files that has the pictures of a person: the kin,
/// or that of the building he works in.
pub fn person(tribe: u8, stype: u16) -> u8 {
    let Some(f) = get(tribe) else { return tribe };
    f.workers.get(&stype).copied().unwrap_or(f.kin)
}

/// A good of the game's files that looks nearly like one of ours, which has no
/// picture yet.
pub fn good_like(good: u8) -> u8 {
    use crate::ids::good as g;
    match good {
        g::BEER | g::LIQUOR => 23, // mead
        g::RICE => g::GRAIN,
        g::SLING => g::BACKPACKCATAPULT,
        g::FIRELANCE => g::BLOWGUN,
        g::NET => g::BATTLEAXE,
        g::BOLT => 40, // explosive arrow
        _ => good,
    }
}

/// The type of the files somebody moves and looks like.
pub fn moves_like(stype: u16) -> u16 {
    match stype {
        83 => return 26, // brewer: mead maker
        84 => return 64, // rice farmer: sunflower farmer
        85 => return 26, // distiller: mead maker
        86 => return 22, // alchemist: ammunition maker
        _ => {}
    }
    FOLKS.iter().flat_map(|f| &f.soldiers).find(|s| s.id == stype as i32).map_or(stype, |s| s.like as u16)
}

/// Reads a table. Names are the game's own, without their first word.
fn read(tribe: u8, text: &'static str) -> Result<Folk, String> {
    let names = Names::default();
    let id = |kind: &str, word: &str| match names.g(&format!("{kind}_{word}")) {
        n if n > 0 => Ok(n),
        _ => Err(format!("no {kind} {word}")),
    };
    let race = |word: &str| match names.t(&format!("RACE_{word}")) {
        n if n >= 0 => Ok(n as u8),
        _ => Err(format!("no tribe {word}")),
    };
    let int = |word: &str| word.parse::<i32>().map_err(|_| format!("no number: {word}"));
    let nothing = Spell { effect: Effect::Of(3, 0), numbers: [0; 5] };
    let mut f = Folk {
        tribe,
        name: "",
        kin: 0,
        ground: 0,
        swaps: Vec::new(),
        without: Vec::new(),
        instead: Vec::new(),
        drink: 0,
        brewing: Vec::new(),
        transport: Vec::new(),
        houses: Vec::new(),
        workers: BTreeMap::new(),
        fighter: 0,
        weapon: 0,
        soldiers: Vec::new(),
        vehicles: Vec::new(),
        ammo: None,
        spells: [nothing; 8],
        convert: (0, 0),
        terrain: (0, 0),
        gift: Vec::new(),
    };
    for line in text.lines() {
        let words: Vec<&'static str> = line.split('#').next().unwrap_or("").split_whitespace().collect();
        let Some((&word, rest)) = words.split_first() else { continue };
        let at = |i: usize| rest.get(i).copied().ok_or_else(|| format!("too short: {line}"));
        match word {
            "tribe" => f.name = at(0)?,
            "kin" => f.kin = race(at(0)?)?,
            "ground" => {
                for w in rest {
                    f.ground |= 1 << int(w)?.clamp(0, 15);
                }
            }
            "swap" => f.swaps.push((id("GOOD", at(0)?)?, id("GOOD", at(1)?)?)),
            "without" => f.without.push(id("BUILDING", at(0)?)?),
            "instead" => f.instead.push((id("BUILDING", at(0)?)?, id("BUILDING", at(1)?)?)),
            "drink" => {
                f.drink = id("GOOD", at(0)?)? as u8;
                for w in &rest[1..] {
                    f.brewing.push(id("BUILDING", w)? as u16);
                }
            }
            "transport" => {
                for w in rest {
                    f.transport.push(id("GOOD", w)? as u8);
                }
            }
            "building" => {
                let mut h = House { id: id("BUILDING", at(0)?)?, price: [0; 3], from: None, worker: None, swaps: Vec::new() };
                let mut i = 1;
                while i < rest.len() && rest[i].parse::<i32>().is_ok() {
                    *h.price.get_mut(i - 1).ok_or_else(|| format!("too long: {line}"))? = int(rest[i])?;
                    i += 1;
                }
                while i < rest.len() {
                    match rest[i] {
                        "from" => h.from = Some((race(at(i + 1)?)?, id("BUILDING", at(i + 2)?)?)),
                        "worker" => h.worker = Some(id("SETTLER", at(i + 1)?)?),
                        "swap" => h.swaps.push((id("GOOD", at(i + 1)?)?, id("GOOD", at(i + 2)?)?)),
                        w => return Err(format!("{w}? {line}")),
                    }
                    i += if rest[i] == "worker" { 2 } else { 3 };
                }
                if let (Some((from, _)), Some(worker)) = (h.from, h.worker) {
                    f.workers.insert(worker as u16, from);
                }
                f.houses.push(h);
            }
            "fighter" => {
                f.fighter = id("SETTLER", &format!("{}_01", at(0)?))? as u16;
                f.weapon = id("GOOD", at(1)?)? as u8;
            }
            "soldier" => f.soldiers.push(Soldier {
                id: id("SETTLER", at(0)?)?,
                like: id("SETTLER", at(1)?)?,
                health: int(at(2)?)?,
                damage: int(at(3)?)?,
                misc: int(at(4)?)?,
            }),
            "vehicle" => {
                let mut numbers = [0; 7];
                for (i, n) in numbers.iter_mut().enumerate() {
                    *n = int(at(i + 2)?)?;
                }
                f.vehicles.push(Vehicle { id: id("VEHICLE", at(0)?)?, from: race(at(1)?)?, numbers });
            }
            "ammo" => f.ammo = Some(id("GOOD", at(0)?)? as u8),
            "spell" => {
                let slot = SLOTS.iter().position(|s| Ok(*s) == at(0)).ok_or_else(|| format!("no slot: {line}"))?;
                let effect = EFFECTS.iter().find(|e| Ok(e.0) == at(1)).ok_or_else(|| format!("no effect: {line}"))?.1;
                let mut numbers = [0; 5];
                for (i, n) in numbers.iter_mut().enumerate() {
                    *n = int(at(i + 2)?)?;
                }
                f.spells[slot] = Spell { effect, numbers };
            }
            "convert" => f.convert = (id("GOOD", at(0)?)?, id("GOOD", at(1)?)?),
            "terrain" => f.terrain = (int(at(0)?)?, int(at(1)?)?),
            "gift" => f.gift.push([id("GOOD", at(0)?)?, int(at(1)?)?, int(at(2)?)?]),
            _ => return Err(format!("{word}?")),
        }
    }
    let whole = !f.name.is_empty()
        && !f.brewing.is_empty()
        && f.fighter != 0
        && f.soldiers.len() == 3
        && f.gift.len() == 8
        && f.spells.iter().all(|s| s.numbers[0] > 0);
    if whole { Ok(f) } else { Err("something is missing".into()) }
}

impl Folk {
    /// Goods of the spell that turns one into another.
    pub fn converts(&self) -> (u8, u8) {
        (self.convert.0 as u8, self.convert.1 as u8)
    }

    /// Grounds of the spell that turns one into another.
    pub fn terrain(&self) -> (i32, i32) {
        self.terrain
    }

    /// What carriers take, the most urgent first.
    pub fn transport_goods(&self) -> &[u8] {
        &self.transport
    }
}

fn swapped(good: i32, swaps: &[&[(i32, i32)]]) -> i32 {
    swaps.iter().copied().flatten().find(|s| s.0 == good).map_or(good, |s| s.1)
}

/// The same work with other goods.
fn swap_work(nodes: &mut [JobNode], swaps: &[&[(i32, i32)]]) {
    use crate::ids::task as t;
    for n in nodes {
        // (elsewhere the number is no good)
        if matches!(n.task, t::PRODUCE_VIRTUAL | t::PUT_GOOD_VIRTUAL | t::GET_GOOD_VIRTUAL | t::PUT_GOOD | t::GET_GOOD) {
            n.entity = swapped(n.entity, swaps);
        }
    }
}

fn swap_piles(b: &mut BuildingInfo, swaps: &[&[(i32, i32)]]) {
    for p in &mut b.piles {
        // (the places of a market or port hold anything)
        if p.kind != 4 {
            p.good = swapped(p.good, swaps);
        }
    }
}

/// Adds the tribes to rules read from the game's files.
pub(crate) fn extend(r: &mut Rules) {
    for f in all() {
        let (t, kin) = (f.tribe as usize, f.kin as usize);
        r.data.buildings.resize_with(r.data.buildings.len().max(t + 1), Default::default);
        r.data.jobs.resize_with(r.data.jobs.len().max(t + 1), Default::default);
        r.data.settlers.resize_with(r.data.settlers.len().max(t + 1), Default::default);
        r.data.vehicles.resize_with(r.data.vehicles.len().max(t + 1), Default::default);
        r.frames.resize_with(r.frames.len().max(t + 1), Default::default);
        r.transport_order.resize_with(r.transport_order.len().max(t + 1), Default::default);
        // (the files leave out what the kin does like the Romans)
        let mut jobs = r.data.jobs[0].clone();
        jobs.extend(r.data.jobs[kin].iter().map(|(k, v)| (*k, v.clone())));
        r.data.jobs[t] = jobs;
        r.data.buildings[t] = r.data.buildings[kin].clone();
        r.data.settlers[t] = r.data.settlers[kin].clone();
        r.data.vehicles[t] = r.data.vehicles[kin].clone();
        r.frames[t] = r.frames[kin].clone();
        r.transport_order[t] = f.transport.clone();

        for nodes in r.data.jobs[t].values_mut() {
            swap_work(nodes, &[&f.swaps]);
        }
        for b in r.data.buildings[t].values_mut() {
            swap_piles(b, &[&f.swaps]);
        }
        for id in f.without.iter().chain(f.instead.iter().map(|i| &i.0)) {
            r.data.buildings[t].remove(id);
        }
        for h in &f.houses {
            build(r, f, h);
        }
        soldiers(r, f);
        for v in &f.vehicles {
            let Some(mut info) = r.data.vehicles[v.from as usize].get(&v.id).cloned() else { continue };
            let [boards, iron, health, armor, damage, reload, shots] = v.numbers;
            (info.boards, info.iron, info.armor, info.damage) = (boards, iron, armor, damage);
            // (kept doubled, like the files' numbers)
            (info.hitpoints, info.fire_delay, info.max_ammo) = (health * 2, reload, shots);
            r.data.vehicles[t].insert(v.id, info);
        }
        settings(r, f);
    }
}

fn build(r: &mut Rules, f: &Folk, h: &House) {
    let t = f.tribe as usize;
    let price = |b: &mut BuildingInfo| {
        [b.boards, b.stone, b.gold] = h.price;
    };
    // ports and shipyards have one type for every direction to the sea
    let all = |of: i32| (1..=86).filter(move |&id| i32::from(building::canonical(id)) == of).map(i32::from);
    for (id, (from, plan)) in all(h.id).filter_map(|id| Some((id, h.from.map(|(t, b)| (t, if b == h.id { id } else { b }))?))) {
        let Some(mut b) = r.data.buildings[from as usize].get(&plan).cloned() else { continue };
        let swaps: [&[(i32, i32)]; 2] = [&h.swaps, &f.swaps];
        b.id = id;
        swap_piles(&mut b, &swaps);
        if let Some(mut worker) = r.data.settlers[from as usize].get(&b.inhabitant).cloned() {
            let lists: BTreeSet<i32> = b.anim_lists.iter().chain(&worker.anim_lists).copied().collect();
            for list in lists {
                let Some(mut nodes) = r.data.job(from as usize, list).map(<[_]>::to_vec) else { continue };
                swap_work(&mut nodes, &swaps);
                for part in nodes.iter().map(|n| n.job_part.max(0) as usize) {
                    if let Some(frames) = r.frames[from as usize].get(part).copied()
                        && let Some(own) = r.frames[t].get_mut(part)
                    {
                        *own = frames;
                    }
                }
                r.data.jobs[t].insert(list, nodes);
            }
            worker.id = h.worker.unwrap_or(worker.id);
            b.inhabitant = worker.id;
            r.data.settlers[t].insert(worker.id, worker);
        }
        r.data.buildings[t].insert(id, b);
    }
    for id in all(h.id) {
        if let Some(b) = r.data.buildings[t].get_mut(&id) {
            price(b);
        }
    }
}

fn soldiers(r: &mut Rules, f: &Folk) {
    let t = f.tribe as usize;
    for s in &f.soldiers {
        let Some(mut info) = r.data.settlers[t].get(&s.like).cloned() else { continue };
        (info.id, info.health, info.damage, info.misc) = (s.id, s.health, s.damage, s.misc);
        r.data.settlers[t].insert(s.id, info);
    }
}

/// The numbers of the spells, under the names the files' tribes have theirs.
fn settings(r: &mut Rules, f: &Folk) {
    let magic = r.config.sections.entry("MAGIC".to_owned()).or_default();
    let mut list = |key: &str, v: Vec<i32>| magic.insert(format!("{key}{}", f.name), Value::Array(v));
    for (i, key) in ["SpellCosts", "SpellRadii", "SpellLimitsMin", "SpellLimitsMax", "SpellDurations"].into_iter().enumerate() {
        list(key, f.spells.iter().map(|s| s.numbers[i]).collect());
    }
    for (i, key) in ["PresentGoods", "PresentChances", "PresentAmounts"].into_iter().enumerate() {
        list(key, f.gift.iter().map(|g| g[i]).collect());
    }
    for (key, (from, to)) in [("ConvertGood", f.convert), ("Terrain", f.terrain)] {
        magic.insert(format!("{key}{}Src", f.name), Value::Int(from));
        magic.insert(format!("{key}{}Dst", f.name), Value::Int(to));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_can_be_read() {
        for (tribe, text) in TABLES {
            let f = read(tribe, text).unwrap();
            assert!((f.kin as usize) < ORIGINAL && f.kin != crate::military::DARK_TRIBE);
            assert!(f.transport.contains(&f.drink) && f.transport.contains(&f.weapon));
            assert!(f.ammo.is_none_or(|a| f.transport.contains(&a)));
            // a carrier takes everything that is lying about, and nothing twice
            let goods: BTreeSet<_> = f.transport.iter().collect();
            assert_eq!(goods.len(), f.transport.len(), "{}", f.name);
            let once: BTreeSet<_> = f.houses.iter().map(|h| h.id).collect();
            assert_eq!(once.len(), f.houses.len(), "a building twice");
            assert!(f.gift.windows(2).all(|w| w[0][1] < w[1][1]) && f.gift[7][1] == 1000);
        }
    }

    /// No tribe has the spells of another one.
    #[test]
    fn spells_are_its_own() {
        // (every tribe has these three, with other goods and grounds)
        let shared = |k: u8| matches!(k, spell::GIFT | spell::CONVERT_GOODS | spell::TERRAIN);
        let set = |t: u8| (0..8).filter(|&k| !shared(k)).map(|k| format!("{:?}", effect(t, k))).collect::<BTreeSet<_>>();
        let tribes: Vec<u8> = [0, 1, 2, 4].into_iter().chain(all().iter().map(|f| f.tribe)).collect();
        for (i, &a) in tribes.iter().enumerate() {
            assert!(tribes[..i].iter().all(|&b| set(a) != set(b)), "{a}");
        }
    }
}
