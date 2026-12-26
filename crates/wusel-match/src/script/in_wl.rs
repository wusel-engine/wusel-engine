// SPDX-License-Identifier: GPL-3.0-or-later

//! What [`super::objects`] asks and tells the rules of Widelands. Players count from 1 on both
//! sides. As in The Settlers II only ships are units, and everybody else is a number. What a word
//! means is looked up in the data by name; the tribe decides which of several names it is.

use super::names_wl::{self, InWl};
use super::objects::{HouseInfo, Spot, UnitInfo, Why, not_here};
use super::state::{Area, At};
use super::words::Thing;
use wusel_formats_wl::model::{BuildingId, Data, WareId, WorkerId};
use wusel_wl::ground::{Pt, caps};
use wusel_wl::{Id, State as Wl};

pub(super) fn at_wl(p: Pt) -> At {
    [p.x, p.y]
}

pub(super) fn pos_wl(p: At) -> Pt {
    Pt::new(p[0], p[1])
}

fn circle(area: Option<Area>) -> Option<(Pt, u32)> {
    area.map(|a| (pos_wl(a.at), a.radius.into()))
}

fn plays(g: &Wl, player: u8) -> bool {
    player > 0 && g.players.get(usize::from(player)).is_some_and(|p| p.plays)
}

/// By number, those that a word means.
fn marked<T>(count: usize, names: &[&str], find: impl Fn(&str) -> Option<T>, index: impl Fn(T) -> usize) -> Vec<bool> {
    let mut all = vec![false; count];
    names.iter().filter_map(|n| find(n)).for_each(|x| all[index(x)] = true);
    all
}

fn houses_in(data: &Data, what: &InWl) -> Vec<bool> {
    marked(data.buildings.len(), &what.houses, |n| data.building(n), BuildingId::index)
}

/// Those of the player's tribe, in the order of the word.
fn own_houses(g: &Wl, player: u8, what: &InWl) -> Vec<BuildingId> {
    let tribe = g.tribe(player);
    let own = |b: &BuildingId| tribe.buildings.iter().any(|x| x.0 == *b);
    what.houses.iter().filter_map(|n| g.data.building(n)).filter(own).collect()
}

fn own_wares(g: &Wl, player: u8, what: &InWl) -> Vec<WareId> {
    let tribe = g.tribe(player);
    let own = |w: &WareId| tribe.wares.iter().flatten().any(|x| x.ware == *w);
    what.goods.iter().filter_map(|n| g.data.ware(n)).filter(own).collect()
}

fn own_people(g: &Wl, player: u8, what: &InWl) -> Vec<WorkerId> {
    let tribe = g.tribe(player);
    let own = |w: &WorkerId| tribe.workers.iter().flatten().any(|x| x.worker == *w);
    what.people.iter().filter_map(|n| g.data.worker(n)).filter(own).collect()
}

pub(super) fn house_thing(data: &Data, kind: BuildingId) -> Thing {
    Thing::HouseWl(names_wl::known(&data.buildings[kind.index()].object.name))
}

pub(super) fn worker_thing(data: &Data, kind: WorkerId) -> Thing {
    Thing::UnitWl(names_wl::known(&data.workers[kind.index()].object.name))
}

/// (One that is being taken down is gone already.) A script knows a house by its first name, here
/// and below: with a new owner it is another one for the rules.
pub(super) fn house(g: &Wl, name: Id) -> Option<HouseInfo> {
    let id = g.by_first_name(name);
    let b = g.as_building(id)?;
    let finished = match b.site() {
        None => true,
        Some(_) if b.construction().is_some() => false,
        Some(_) => return None,
    };
    Some(HouseInfo { player: g.owner(id), thing: house_thing(&g.data, b.meant()), at: at_wl(b.at), finished })
}

/// What stands or is built at a place.
pub(super) fn house_at(g: &Wl, at: Pt) -> Option<Id> {
    g.thing_at(at).map(|t| g.first_name(t.0)).filter(|&name| house(g, name).is_some())
}

/// A house for soldiers, with soldiers inside.
pub(super) fn is_tower(g: &Wl, name: Id) -> bool {
    g.as_building(g.by_first_name(name)).and_then(|b| b.military()).is_some()
}

/// Its flag.
pub(super) fn door(g: &Wl, name: Id) -> Option<At> {
    let flag = g.as_building(g.by_first_name(name))?.flag;
    g.as_flag(flag).map(|f| at_wl(f.at))
}

pub(super) fn houses(g: &Wl, player: u8, what: &InWl, finished: bool, near: impl Fn(At) -> bool) -> Vec<Id> {
    if !plays(g, player) {
        return Vec::new();
    }
    let wanted = houses_in(&g.data, what);
    let fits = |id: &Id| {
        let Some(b) = g.as_building(*id).filter(|b| wanted[b.meant().index()]) else { return false };
        (b.site().is_none() || !finished && b.construction().is_some()) && near(at_wl(b.at))
    };
    let mut all: Vec<Id> = g.flags_and_buildings(player).into_iter().map(|x| x.0).filter(fits).map(|id| g.first_name(id)).collect();
    all.sort_unstable();
    all
}

pub(super) fn ship(g: &Wl, id: Id) -> Option<UnitInfo> {
    g.as_ship(id)?;
    Some(UnitInfo { player: g.owner(id), thing: Thing::ShipWl, at: at_wl(g.as_bob(id)?.at), level: 1, health: 100 })
}

pub(super) fn ships(g: &Wl, player: u8, near: impl Fn(At) -> bool) -> Vec<Id> {
    if !plays(g, player) {
        return Vec::new();
    }
    g.ships(player).filter(|&id| g.as_bob(id).is_some_and(|b| near(at_wl(b.at)))).collect()
}

pub(super) fn people(g: &Wl, player: u8, what: &InWl, area: Option<Area>) -> i64 {
    if what.people.is_empty() || !plays(g, player) {
        return 0;
    }
    g.count_people(player, &own_people(g, player, what), circle(area)).into()
}

pub(super) fn stock(g: &Wl, player: u8, what: &InWl, area: Option<Area>) -> i64 {
    if what.goods.is_empty() || !plays(g, player) {
        return 0;
    }
    g.count_wares(player, &own_wares(g, player, what), circle(area)).into()
}

/// Every place that is not in the water, with the number of its owner or 0.
pub(super) fn land(g: &Wl, area: Option<Area>, mut count: impl FnMut(u8)) {
    let one = |p: Pt| if g.ground[p].max_caps & caps::SWIM == 0 { Some(g.ground[p].owner) } else { None };
    match circle(area) {
        Some((at, radius)) => g.circle(at, radius).into_iter().filter_map(one).for_each(&mut count),
        None => g.ground.size.points().filter_map(one).for_each(&mut count),
    }
}

pub(super) fn spot(g: &Wl, at: At) -> Option<Spot> {
    let p = Some(pos_wl(at)).filter(|p| g.ground.size.contains(*p))?;
    let (tree, rock) = g.wood_and_rocks(p);
    let has = |cap| g.ground[p].max_caps & cap != 0;
    let ground = if has(caps::SWIM) {
        "water"
    } else if has(caps::MINE) {
        "mountain"
    } else {
        "land"
    };
    Some(Spot { owner: g.ground[p].owner, ground, tree, rock })
}

pub(super) fn can_have(g: &Wl, player: u8, what: &InWl) -> bool {
    what.ships || !own_houses(g, player, what).is_empty() || !own_wares(g, player, what).is_empty() || !own_people(g, player, what).is_empty()
}

pub(super) fn has_ability(g: &Wl, player: u8, word: &str) -> bool {
    match word {
        "roads" | "levels" | "treaties" | "ships" => true,
        "fog" => g.players.get(usize::from(player)).is_some_and(|p| !p.sees_all),
        _ => false,
    }
}

fn soldiers_are_among(g: &Wl, player: u8, what: &InWl) -> bool {
    own_people(g, player, what).contains(&g.tribe(player).soldier)
}

pub(super) fn is_allowed(g: &Wl, player: u8, what: &InWl) -> bool {
    let Some(own) = g.players.get(usize::from(player)) else { return false };
    let recruits = own.workers.get(g.tribe(player).soldier.index()).is_some_and(|w| *w);
    own_houses(g, player, what).iter().all(|b| own.buildings[b.index()]) && (recruits || !soldiers_are_among(g, player, what))
}

/// Buildings, and all soldiers together; everybody else learns a trade when a house needs them.
pub(super) fn forbid(g: &mut Wl, player: u8, what: &InWl, on: bool) {
    let houses = own_houses(g, player, what);
    g.script_forbid(player, &houses, on);
    if soldiers_are_among(g, player, what) {
        g.script_forbid_soldiers(player, on);
    }
}

/// About how many steps it is to go through everything a player has.
pub(super) fn steps_through(g: &Wl) -> u64 {
    // (people are looked for among everything that is there)
    g.count_things() as u64 / 8
}

/// The place that people and goods can come to, as near as possible.
pub(super) fn ground_near(g: &Wl, at: At) -> Option<At> {
    let at = Some(pos_wl(at)).filter(|p| g.ground.size.contains(*p))?;
    g.ground.region(at, 15).find(|&p| g.connects(p, p)).map(at_wl)
}

/// Answers how many people there are now more.
pub(super) fn create(g: &mut Wl, player: u8, what: &InWl, level: u8, count: usize, at: At) -> Result<usize, Why> {
    match own_people(g, player, what).first() {
        Some(&kind) => Ok(g.script_people(player, kind, level, count as u32, Some(pos_wl(at))) as usize),
        None => not_here(),
    }
}

pub(super) fn build(g: &mut Wl, player: u8, what: &InWl, at: At, ring: u16, finished: bool) -> Result<Option<Id>, Why> {
    let Some(&kind) = own_houses(g, player, what).first() else { return not_here() };
    if !g.ground.size.contains(pos_wl(at)) {
        return Ok(None);
    }
    Ok(g.script_building(player, kind, pos_wl(at), ring.into(), finished))
}

/// Whether somebody went in.
pub(super) fn man(g: &mut Wl, name: Id, what: &InWl, level: u8) -> bool {
    let id = g.by_first_name(name);
    soldiers_are_among(g, g.owner(id), what) && g.script_man(id, level)
}

pub(super) fn give(g: &mut Wl, player: u8, what: &InWl, amount: u32, at: Option<At>) -> Result<u32, Why> {
    match own_wares(g, player, what).first() {
        Some(&ware) => Ok(g.script_give(player, ware, amount, at.map(pos_wl))),
        None => not_here(),
    }
}

pub(super) fn take(g: &mut Wl, player: u8, what: &InWl, most: u32) -> Result<u32, Why> {
    if what.goods.is_empty() {
        return not_here();
    }
    let mut left = most;
    for ware in own_wares(g, player, what) {
        left -= g.script_take(player, ware, left);
    }
    Ok(most - left)
}
