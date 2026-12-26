// SPDX-License-Identifier: GPL-3.0-or-later
// Names, arguments and answers: the script library of the Settlers United plugin, MIT,
// Copyright (c) 2021 Settlers United.

//! `SU.Buildings`: houses, and what their owner could order. Orders are carried out at once and
//! on every machine alike.

use super::*;
use crate::barracks::recruit_need;
use crate::game::Command;
use crate::military::{TowerOp, bt};
use std::cmp::Reverse;

/// `Buildings.ALL`: sites and finished ones.
const EVERY: i32 = 2;

/// A building's place on the land.
pub(super) fn ground(g: &Game, id: Id) -> Vec<Pos> {
    let Some((at, tribe)) = g.entities.get(id).map(|e| (e.pos, e.tribe)) else { return Vec::new() };
    let btype = g.entities.building(id).map_or(0, |b| b.btype);
    let Some(info) = g.building_info(tribe, btype) else { return vec![at] };
    let cells = info.footprint.cells(info.hotspot).map(|(dx, dy)| at.offset(dx, dy));
    cells.filter(|&c| g.world.inside(c)).collect()
}

fn is_ready(g: &Game, id: Id) -> bool {
    g.entities.building(id).is_some_and(|b| b.site.is_none())
}

/// The building that is meant, if it is one.
fn house(g: &Game, a: &A, k: usize) -> Option<Id> {
    a.id(g, k).filter(|&id| g.entities.building(id).is_some())
}

fn ready(g: &Game, a: &A, k: usize) -> Option<Id> {
    house(g, a, k).filter(|&id| is_ready(g, id))
}

/// Which state is asked for; whatever lies beside the three counts as the nearest.
fn wanted(a: &A, k: usize) -> i32 {
    a.opt(k, EVERY).clamp(0, EVERY)
}

fn is_wanted(g: &Game, id: Id, state: i32) -> bool {
    status_ok(g, id, state)
}

/// A player's buildings of one kind, the newest first.
fn of_kind(g: &Game, p: i32, btype: i32) -> Vec<Id> {
    let mut all = buildings_of(g, p, btype);
    all.sort_by_key(|&id| Reverse(g.entities.get(id).map_or(0, |e| e.uid)));
    all
}

/// Those of the same player and kind.
fn like(g: &Game, id: Id) -> Vec<Id> {
    let owner = g.entities.get(id).map_or(0, |e| e.owner);
    let btype = g.entities.building(id).map_or(0, |b| building::plain(b.btype));
    of_kind(g, owner.into(), btype.into())
}

/// Takes a building away. `mode` 0: nothing happens, 1: as if its owner pulls it down (half of
/// the material lies there), 2: it burns. `with_people`: whoever lives and works there is gone too.
pub(super) fn fell(g: &mut Game, id: Id, mode: i32, with_people: bool) -> bool {
    if g.entities.building(id).is_none() || !g.entities.get(id).is_some_and(|e| e.alive) || mode <= 0 {
        return false;
    }
    let mut people: Vec<Id> = Vec::new();
    if with_people {
        people.extend(g.entities.building(id).map(|b| b.worker));
        if let Some(t) = g.mil.towers.get(&id) {
            people.extend(t.slots.iter().copied().chain([t.guard]));
        }
    }
    let is_tower = g.entities.building(id).is_some_and(|b| bt::is_tower(b.btype) && b.site.is_none());
    match (mode, is_tower) {
        (1, true) => g.destroy_military(id, false),
        (1, false) => g.demolish_cmd(id),
        // (whoever is in a tower that burns stays inside, but here the people are not meant)
        (_, true) if !with_people => g.destroy_military(id, false),
        _ => g.burn_building(id),
    }
    for id in people.into_iter().filter(|&id| id != 0) {
        things::vanish(g, id);
    }
    true
}

// ---------------------------------------------------------------- made and gone

fn place(g: &mut Game, a: &A, ring: i32, is_done: bool) -> Vec<Value> {
    let (x, y, p, t) = (a.i(0), a.i(1), a.i(2), a.i(3));
    if !valid_xy(g, x, y) || !is_player(g, p) || !(1..=82).contains(&t) {
        return n(0);
    }
    let ring = if ring < 0 { 24 } else { ring.min(74) };
    n(g.script_building(p as u8, t as u16, Pos::new(x, y), ring as usize, is_done).unwrap_or(0) as i32)
}

/// `AddBuilding(x, y, player, type)` → its number, or 0.
pub(super) fn add(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    place(g, a, 4, true)
}

/// `AddBuildingEx(x, y, player, type, radius = 24)`. (A tower may always stand on land of nobody.)
pub(super) fn add_ex(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    place(g, a, a.opt(4, -1), true)
}

pub(super) fn add_site(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    place(g, a, 4, false)
}

pub(super) fn add_site_ex(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    place(g, a, a.opt(4, -1), false)
}

/// Buildings that have a part of their ground in the circle: (player, type, x, y, radius) from
/// argument `k` on, −1 for all.
fn around(g: &Game, a: &A, k: usize) -> Vec<Id> {
    let what = things::Asked { player: a.i(k), kinds: things::BUILDING, stype: a.i(k + 1), with_inside: false };
    things::around(g, what, (a.i(k + 2), a.i(k + 3)), a.i(k + 4))
}

fn fell_around(g: &mut Game, a: &A, mode: i32, with_people: bool) -> Vec<Value> {
    let state = wanted(a, 5);
    for id in around(g, a, 0) {
        if is_wanted(g, id, state) {
            fell(g, id, mode, with_people);
        }
    }
    none()
}

/// `CrushBuildingsInArea(player, type, x, y, radius, state = ALL, withPeople = 0)`
pub(super) fn crush_in_area(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    fell_around(g, a, 1, a.opt(6, 0) != 0)
}

/// `DeleteBuildingsInArea(player, type, x, y, radius, state = ALL, mode = 2, withPeople = 0)`
pub(super) fn delete_in_area(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    fell_around(g, a, a.opt(6, 2), a.opt(7, 0) != 0)
}

// ---------------------------------------------------------------- found

/// `GetBuildings([list,] player, type, state = ALL)`, −1 for all players and kinds.
pub(super) fn all(g: &mut Game, l: &mut Lua, a: &A) -> Vec<Value> {
    let (into, k) = a.list();
    let (p, t, state) = (a.i(k), a.i(k + 1), wanted(a, k + 2));
    let players = if p == -1 { 1..=g.players.len() as i32 } else { p..=p };
    let kinds = if t == -1 { 1..=82 } else { t..=t };
    let mut found = Vec::new();
    for p in players.filter(|&p| is_player(g, p)) {
        // (once through the player's, not once for every kind)
        let mut some: Vec<(u16, Reverse<u32>, Id)> = (g.entities.of(p as u8).filter(|e| e.alive && i32::from(e.owner) == p))
            .filter_map(|e| g.entities.building(e.id).map(|b| (building::plain(b.btype), Reverse(e.uid), e.id)))
            .filter(|s| kinds.contains(&s.0.into()) && is_wanted(g, s.2, state))
            .collect();
        some.sort_unstable();
        found.extend(some.into_iter().map(|s| s.2));
    }
    listed(l, into, found)
}

/// `GetBuildingsInArea([list,] player, type, x, y, radius, state = ALL)`
pub(super) fn in_area(g: &mut Game, l: &mut Lua, a: &A) -> Vec<Value> {
    let (into, k) = a.list();
    let state = wanted(a, k + 5);
    let found: Vec<Id> = around(g, a, k).into_iter().filter(|&id| is_wanted(g, id, state)).collect();
    listed(l, into, found)
}

/// 0 a site, 1 finished, −1 no building.
pub(super) fn state(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    n(house(g, a, 0).map_or(-1, |id| is_ready(g, id).into()))
}

/// The newest of a kind.
pub(super) fn first(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let state = wanted(a, 2);
    n(of_kind(g, a.i(0), a.i(1)).into_iter().find(|&id| is_wanted(g, id, state)).unwrap_or(0) as i32)
}

/// The oldest of a kind.
pub(super) fn last(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let state = wanted(a, 2);
    n(of_kind(g, a.i(0), a.i(1)).into_iter().rfind(|&id| is_wanted(g, id, state)).unwrap_or(0) as i32)
}

/// The next older one of the same player and kind.
pub(super) fn next(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (Some(id), state) = (house(g, a, 0), wanted(a, 1)) else { return n(0) };
    let mut rest = like(g, id).into_iter().skip_while(|&i| i != id).skip(1);
    n(rest.find(|&i| is_wanted(g, i, state)).unwrap_or(0) as i32)
}

pub(super) fn previous(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (Some(id), state) = (house(g, a, 0), wanted(a, 1)) else { return n(0) };
    let mut rest = like(g, id).into_iter().rev().skip_while(|&i| i != id).skip(1);
    n(rest.find(|&i| is_wanted(g, i, state)).unwrap_or(0) as i32)
}

pub(super) fn first_in_area(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    n(around(g, a, 0).first().copied().unwrap_or(0) as i32)
}

// ---------------------------------------------------------------- orders

fn is_halted(g: &Game, id: Id) -> bool {
    g.entities.building(id).is_some_and(|b| !b.working)
}

pub(super) fn halted(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    b(house(g, a, 0).is_some_and(|id| is_halted(g, id)))
}

pub(super) fn set_halted(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (Some(id), on) = (house(g, a, 0), a.i(1) != 0) else { return n(0) };
    if is_halted(g, id) != on {
        g.apply(0, &Command::SetWorking { id, on: !on });
    }
    b(on)
}

pub(super) fn toggle_halt(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let Some(id) = house(g, a, 0) else { return n(-1) };
    let on = !is_halted(g, id);
    g.apply(0, &Command::SetWorking { id, on: !on });
    b(on)
}

fn site(g: &Game, a: &A) -> Option<Id> {
    house(g, a, 0).filter(|&id| !is_ready(g, id))
}

fn is_first(g: &Game, id: Id) -> bool {
    g.entities.building(id).is_some_and(|b| b.priority)
}

pub(super) fn priority(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    b(site(g, a).is_some_and(|id| is_first(g, id)))
}

pub(super) fn set_priority(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (Some(id), on) = (site(g, a), a.i(1) != 0) else { return n(0) };
    if is_first(g, id) != on {
        g.apply(0, &Command::SitePriority { id });
    }
    b(on)
}

pub(super) fn toggle_priority(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let Some(id) = site(g, a) else { return n(-1) };
    let on = !is_first(g, id);
    g.apply(0, &Command::SitePriority { id });
    b(on)
}

fn has_work_area(g: &Game, id: Id) -> bool {
    let Some(tribe) = g.entities.get(id).map(|e| e.tribe) else { return false };
    let btype = g.entities.building(id).map_or(0, |b| b.btype);
    g.building_info(tribe, btype).is_some_and(|i| i.working_area_radius > 0)
}

/// The middle of its work area, or −1, −1.
pub(super) fn work_area(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let Some(id) = house(g, a, 0).filter(|&id| has_work_area(g, id)) else { return both(-1, -1) };
    let off = g.entities.building(id).map_or((0, 0), |b| b.work_center);
    let at = g.entities.get(id).map_or(Pos::default(), |e| e.pos.offset(off.0, off.1));
    both(at.x, at.y)
}

pub(super) fn set_work_area(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let at = Pos::new(a.i(1), a.i(2));
    let Some(id) = house(g, a, 0).filter(|&id| has_work_area(g, id) && g.world.inside(at)) else { return n(0) };
    g.apply(0, &Command::SetWorkArea { id, at });
    n(1)
}

/// `SetProduction(building, good, amount)`: weapons and tools are ordered for the whole
/// settlement here, so all its smiths share the order.
pub(super) fn set_production(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let Some(id) = ready(g, a, 0) else { return n(0) };
    let Some((player, tribe)) = g.entities.get(id).map(|e| (e.owner, e.tribe)) else { return n(0) };
    // (a special weapon of others means that of the own people)
    let good = convert_good(tribe, a.i(1).clamp(0, 255) as u8);
    let count = a.i(2).clamp(0, 100) as u8;
    match g.entities.building(id).map_or(0, |b| b.btype) {
        building::WEAPONSMITH => g.apply(0, &Command::SetWeaponOrder { player, good, count }),
        building::TOOLSMITH => g.apply(0, &Command::SetToolOrder { player, good, count }),
        _ => {}
    }
    n(1)
}

pub(super) fn set_percent_mode(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let Some(player) = ready(g, a, 0).and_then(|id| g.entities.get(id)).map(|e| e.owner) else { return n(0) };
    g.apply(0, &Command::SetAutoWeapons { player, on: a.i(1) != 0 });
    n(1)
}

/// `SetProductionPercentage(building, swords, bows, armours, special weapons)`, together 100.
pub(super) fn set_percentage(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    use crate::ids::good;
    let mut parts = [1, 2, 3, 4].map(|k| i64::from(a.i(k)));
    let Some(id) = ready(g, a, 0).filter(|_| parts.iter().sum::<i64>() == 100) else { return n(0) };
    let Some((player, tribe)) = g.entities.get(id).map(|e| (e.owner, e.tribe)) else { return n(0) };
    // the fighters of Romans and of the Dark Tribe with a weapon of their own have a sword
    let special = recruit_need(tribe, 6).map_or(good::SWORD, |r| r.weapon);
    if special == good::SWORD || tribe == crate::military::DARK_TRIBE {
        parts[0] += std::mem::take(&mut parts[3]);
    }
    let mut percent = |good: u8, part: i64| g.apply(0, &Command::SetWeaponPercent { player, good, percent: part.clamp(0, 100) as u8 });
    percent(good::SWORD, parts[0]);
    percent(good::BOW, parts[1]);
    percent(good::ARMOR, parts[2]);
    if special != good::SWORD {
        percent(special, parts[3]);
    }
    n(1)
}

fn tower_order(g: &mut Game, id: Id, op: TowerOp) {
    if g.entities.building(id).is_some_and(|b| bt::is_tower(b.btype)) {
        g.apply(0, &Command::TowerCommand { id, op });
    }
}

/// As many soldiers as there is room for are called into the tower.
pub(super) fn fill(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let Some(id) = ready(g, a, 0) else { return n(0) };
    tower_order(g, id, TowerOp::Fill);
    n(1)
}

/// `UnGarrisonWarriors(building, amount = −1, bowmen = 0)`: so many go out; −1 all but one.
pub(super) fn empty(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let Some(id) = ready(g, a, 0) else { return n(0) };
    let kind = u8::from(a.opt(2, 0) != 0);
    match a.opt(1, -1) {
        ..=-1 => tower_order(g, id, TowerOp::ReleaseAllButOne),
        some => (0..some.min(20)).for_each(|_| tower_order(g, id, TowerOp::Less { kind })),
    }
    n(1)
}

/// (player, small towers, large towers, castles)
fn order_all(g: &mut Game, a: &A, op: fn() -> TowerOp) -> Vec<Value> {
    if is_player(g, a.i(0)) {
        for (k, btype) in [(1, bt::SMALL_TOWER), (2, bt::BIG_TOWER), (3, bt::CASTLE)] {
            if a.i(k) == 0 {
                continue;
            }
            for id in of_kind(g, a.i(0), btype.into()) {
                if is_ready(g, id) {
                    tower_order(g, id, op());
                }
            }
        }
    }
    none()
}

pub(super) fn fill_all(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    order_all(g, a, || TowerOp::Fill)
}

pub(super) fn empty_all(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    order_all(g, a, || TowerOp::ReleaseAllButOne)
}

/// `RecruitWarriors(barracks, type, amount)`: so many more.
pub(super) fn recruit(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let Some(id) = ready(g, a, 0) else { return n(0) };
    let tribe = g.entities.get(id).map_or(0, |e| e.tribe);
    let slot = (0..10).find(|&s| recruit_need(tribe, s).is_some_and(|r| i32::from(r.stype) == a.i(1)));
    if let (Some(slot), Some(bt::BARRACKS)) = (slot, g.entities.building(id).map(|b| b.btype)) {
        g.apply(0, &Command::RecruitOrder { id, slot: slot as u8, delta: a.i(2).clamp(-100, 100) as i16 });
    }
    n(1)
}

pub(super) fn recruit_vehicle(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let Some(id) = ready(g, a, 0) else { return n(0) };
    if let Some(vtype) = vehicle_type(a.i(1)) {
        g.apply(0, &Command::WorkshopOrder { id, vtype, delta: a.i(2).clamp(-100, 100) as i16 });
    }
    n(1)
}

fn market(g: &Game, a: &A, k: usize) -> Option<Id> {
    ready(g, a, k).filter(|&id| g.entities.building(id).is_some_and(|b| crate::trade::is_trade_building(b.btype)))
}

pub(super) fn set_route(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (Some(id), Some(target)) = (market(g, a, 0), market(g, a, 1)) else { return n(0) };
    g.apply(0, &Command::SetTradeTarget { id, target });
    n(1)
}

pub(super) fn trade(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let Some(id) = market(g, a, 0) else { return n(0) };
    g.apply(0, &Command::SetTradeOrder { id, good: a.i(1).clamp(0, 255) as u8, count: a.i(2).clamp(0, 100) as u8 });
    n(1)
}

pub(super) fn store(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let is_store = |id: &Id| g.entities.building(*id).is_some_and(|b| b.btype == building::STORAGEAREA);
    let Some(id) = ready(g, a, 0).filter(is_store) else { return n(0) };
    g.apply(0, &Command::SetStorageAccept { id, good: a.i(1).clamp(0, 255) as u8, on: a.i(2) != 0 });
    n(1)
}
