// SPDX-License-Identifier: GPL-3.0-or-later

//! What [`super::objects`] asks and tells the rules of The Settlers II, by which the first game is
//! played as well. Players count from 1 here and from 0 there.
//!
//! Nobody commands single people in these games, so only ships are units; everybody else is a
//! number. New people wait in a storehouse until somebody needs them.

use super::objects::{HouseInfo, Spot, UnitInfo, Why, not_here};
use super::state::{Area, At};
use super::words::{In2, Thing};
use wusel_s2::State as S2;
use wusel_s2::arena::ObjId;
use wusel_s2::data::{BuildingType, Good, SOLDIERS};
use wusel_s2::first;
use wusel_s2::geometry::Pt;
use wusel_s2::ground::{Ground as _, Use};
use wusel_s2::object::Kind;
use wusel_s2::settings::Exploration;

pub(super) fn at2(p: Pt) -> At {
    [p.x, p.y]
}

pub(super) fn pos2(p: At) -> Pt {
    Pt::new(p[0], p[1])
}

fn circle(area: Option<Area>) -> Option<(Pt, u32)> {
    area.map(|a| (pos2(a.at), a.radius.into()))
}

pub(super) fn house(g: &S2, id: ObjId) -> Option<HouseInfo> {
    let (typ, finished) = match &g.obj(id)?.kind {
        Kind::Building(b) => (b.typ, true),
        Kind::Site(s) => (s.typ, false),
        _ => return None,
    };
    Some(HouseInfo { player: g.node(id).player + 1, thing: Thing::House2(typ), at: at2(g.pos(id)), finished })
}

/// What stands or is built at a place.
pub(super) fn house_at(g: &S2, at: Pt) -> Option<ObjId> {
    g.object_at(at).filter(|&id| house(g, id).is_some())
}

pub(super) fn houses(g: &S2, player: u8, what: &In2, finished: bool, near: impl Fn(At) -> bool) -> Vec<ObjId> {
    let Some(own) = g.players.get(usize::from(player) - 1) else { return Vec::new() };
    let mut all: Vec<ObjId> = own.military.iter().chain(&own.warehouses).copied().collect();
    all.extend(what.houses.iter().flat_map(|&b| own.usual[b].iter().copied()));
    if !finished {
        all.extend(&own.sites);
    }
    let fits = |id: &ObjId| house(g, *id).is_some_and(|i| matches!(i.thing, Thing::House2(b) if what.houses.contains(&b)) && near(i.at));
    all.retain(fits);
    // (their numbers rise)
    all.sort_unstable();
    all
}

pub(super) fn ship(g: &S2, id: ObjId) -> Option<UnitInfo> {
    let Kind::Ship(s) = &g.obj(id)?.kind else { return None };
    Some(UnitInfo { player: s.player + 1, thing: Thing::Ship2, at: at2(g.pos(id)), level: 1, health: 100 })
}

pub(super) fn ships(g: &S2, player: u8, near: impl Fn(At) -> bool) -> Vec<ObjId> {
    let own = g.players.get(usize::from(player) - 1).map(|p| p.ships.clone()).unwrap_or_default();
    own.into_iter().filter(|&id| near(at2(g.pos(id)))).collect()
}

pub(super) fn people(g: &S2, player: u8, what: &In2, area: Option<Area>) -> i64 {
    what.people.iter().map(|&job| i64::from(g.count_people(player - 1, job, circle(area)))).sum()
}

pub(super) fn stock(g: &S2, player: u8, what: &In2, area: Option<Area>) -> i64 {
    what.goods.iter().map(|&good| i64::from(g.count_goods(player - 1, good, circle(area)))).sum()
}

/// Every place that is not in the water, with the number of its owner or 0.
pub(super) fn land(g: &S2, area: Option<Area>, mut count: impl FnMut(u8)) {
    let one = |p: Pt| if g.world.is_water(p) { None } else { Some(g.world.owner(p)) };
    match circle(area) {
        Some((at, radius)) => g.circle(at, radius).into_iter().filter_map(one).for_each(&mut count),
        None => g.world.size().points().filter_map(one).for_each(&mut count),
    }
}

pub(super) fn spot(g: &S2, at: At) -> Option<Spot> {
    let p = Some(pos2(at)).filter(|p| g.world.size().contains(*p))?;
    let on = g.object_at(p).and_then(|id| g.obj(id)).map(|o| &o.kind);
    let ground = if g.world.is_water(p) {
        "water"
    } else if g.world.around(p).iter().all(|s| s.allows == Use::Mine) {
        "mountain"
    } else {
        "land"
    };
    Some(Spot { owner: g.world.owner(p), ground, tree: matches!(on, Some(Kind::Tree(_))), rock: matches!(on, Some(Kind::Granite(_))) })
}

fn knows_house(g: &S2, player: u8, b: BuildingType) -> bool {
    if g.is_first(player - 1) { b == BuildingType::Headquarters || first::BUILDINGS.contains(&b) } else { g.settings.options.has_building(b) }
}

fn knows_good(g: &S2, player: u8, x: Good) -> bool {
    if g.is_first(player - 1) { first::TRANSPORT_ORDER.contains(&x) } else { g.settings.options.has_good(x) }
}

pub(super) fn can_have(g: &S2, player: u8, what: &In2) -> bool {
    what.houses.iter().any(|&b| knows_house(g, player, b))
        || what.goods.iter().any(|&x| knows_good(g, player, x))
        || what.people.iter().any(|&j| g.settings.options.has_job(j))
        || what.ships && !g.is_first(player - 1)
}

pub(super) fn has_ability(g: &S2, player: u8, word: &str) -> bool {
    match word {
        "roads" | "levels" | "treaties" => true,
        "ships" => !g.is_first(player - 1),
        "fog" => g.settings.exploration != Exploration::Disabled,
        _ => false,
    }
}

pub(super) fn is_allowed(g: &S2, player: u8, what: &In2) -> bool {
    let soldiers = what.people.iter().any(|j| j.is_soldier());
    g.players.get(usize::from(player) - 1).is_some_and(|p| what.houses.iter().all(|&b| p.is_allowed(b)) && !(soldiers && p.no_recruits))
}

/// Buildings, and all soldiers together; everybody else learns a trade when a house needs him.
pub(super) fn forbid(g: &mut S2, player: u8, what: &In2, on: bool) {
    g.script_forbid(player - 1, &what.houses, on);
    if what.people.iter().any(|j| j.is_soldier()) {
        g.script_forbid_soldiers(player - 1, on);
    }
}

/// About how many steps it is to go through everything a player has.
pub(super) fn steps_through(g: &S2, player: u8) -> u64 {
    let own = |p: &wusel_s2::player::Player| p.military.len() + p.warehouses.len() + p.sites.len() + p.ships.len();
    // (people near a place are looked for among everything that is there)
    g.players.get(usize::from(player) - 1).map_or(0, own) as u64 * 4 + g.world.size().count() as u64 / 32
}

/// The place that people and goods can come to, as near as possible.
pub(super) fn ground_near(g: &S2, at: At) -> Option<At> {
    let at = Some(pos2(at)).filter(|p| g.world.size().contains(*p))?;
    std::iter::once(at).chain(g.world.size().around(at, 15)).find(|&p| g.connects(p, p)).map(at2)
}

/// Answers how many people there are now more. The levels of soldiers are their ranks.
pub(super) fn create(g: &mut S2, player: u8, what: &In2, level: u8, count: usize, at: At) -> Result<usize, Why> {
    let Some(&first) = what.people.first() else { return not_here() };
    let job = if first == SOLDIERS[0] { SOLDIERS[rank(level)] } else { first };
    if !g.settings.options.has_job(job) {
        return not_here();
    }
    Ok(g.script_people(player - 1, job, count as u32, Some(pos2(at))) as usize)
}

fn rank(level: u8) -> usize {
    usize::from(level).clamp(1, SOLDIERS.len()) - 1
}

pub(super) fn build(g: &mut S2, player: u8, what: &In2, at: At, ring: u16, finished: bool) -> Result<Option<ObjId>, Why> {
    let Some(&typ) = what.houses.iter().find(|&&b| knows_house(g, player, b)) else { return not_here() };
    if !g.world.size().contains(pos2(at)) {
        return Ok(None);
    }
    Ok(g.script_building(player - 1, typ, pos2(at), ring.into(), finished))
}

/// Whether somebody went in.
pub(super) fn man(g: &mut S2, id: ObjId, what: &In2, level: u8) -> bool {
    what.people.first().is_some_and(|j| j.is_soldier()) && g.script_man(id, rank(level))
}

pub(super) fn give(g: &mut S2, player: u8, what: &In2, amount: u32, at: Option<At>) -> Result<u32, Why> {
    let Some(&good) = what.goods.iter().find(|&&x| knows_good(g, player, x)) else { return not_here() };
    Ok(g.script_give(player - 1, good, amount, at.map(pos2)))
}

pub(super) fn take(g: &mut S2, player: u8, what: &In2, most: u32) -> Result<u32, Why> {
    if what.goods.is_empty() {
        return not_here();
    }
    let mut left = most;
    for &good in &what.goods {
        left -= g.script_take(player - 1, good, left);
    }
    Ok(most - left)
}
