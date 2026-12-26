// SPDX-License-Identifier: GPL-3.0-or-later
// Names, arguments and answers: the script library of the Settlers United plugin, MIT,
// Copyright (c) 2021 Settlers United.

//! `SU.Entity`, `SU.Settlers`, `SU.Vehicles`, `SU.Goods`: whatever has a number here: people,
//! vehicles, buildings and piles. Trees, stones and animals have none in this engine, so no list
//! has them.

use super::*;
use crate::ids::house;
use crate::military::{DOOR_TYPE, warrior_type, wt};
use crate::specialists;
use crate::vehicle::{is_ship, vt};
use std::collections::{BTreeMap, BTreeSet};

/// `SU.EntityTypes`, one bit each.
pub(super) const SETTLER: i32 = 1;
const SHIP: i32 = 2;
const CART: i32 = 4;
pub(super) const BUILDING: i32 = 8;
const GOOD: i32 = 16;
const OBJECT: i32 = 32;

/// What is looked for in a circle; −1 for everybody and every type.
#[derive(Clone, Copy)]
pub(super) struct Asked {
    pub player: i32,
    /// Bits of `SU.EntityTypes`.
    pub kinds: i32,
    pub stype: i32,
    /// Also who is in a building or a ship.
    pub with_inside: bool,
}

fn kind_of(g: &Game, id: Id) -> i32 {
    match g.entities.get(id).map(|e| &e.kind) {
        Some(Kind::Settler(_)) => SETTLER,
        Some(Kind::Vehicle(v)) if is_ship(v.vtype) => SHIP,
        Some(Kind::Vehicle(_)) => CART,
        Some(Kind::Building(_)) => BUILDING,
        Some(Kind::Pile(_)) => GOOD,
        Some(Kind::Deco(_)) => OBJECT,
        None => 0,
    }
}

fn number_of(g: &Game, id: Id) -> i32 {
    match g.entities.get(id).map(|e| &e.kind) {
        Some(Kind::Settler(s)) => s.stype.into(),
        Some(Kind::Vehicle(v)) => v.vtype.into(),
        Some(Kind::Building(b)) => building::plain(b.btype).into(),
        Some(Kind::Pile(p)) => p.good.into(),
        Some(Kind::Deco(d)) => d.obj.into(),
        None => 0,
    }
}

impl Asked {
    fn is(&self, g: &Game, id: Id) -> bool {
        let Some(e) = g.entities.get(id).filter(|e| e.alive) else { return false };
        let is_door = matches!(&e.kind, Kind::Settler(s) if s.stype == DOOR_TYPE);
        !is_door
            && self.kinds & kind_of(g, id) != 0
            && (self.player == -1 || self.player == i32::from(e.owner))
            && (self.stype == -1 || self.stype == number_of(g, id) || self.kinds == SETTLER && self.stype == ANY_SETTLER)
    }
}

/// Everything of that kind around a place, the nearest first. A building is there with any part
/// of its ground.
pub(super) fn around(g: &Game, what: Asked, at: (i32, i32), radius: i32) -> Vec<Id> {
    let mut all = Vec::new();
    let mut known = BTreeSet::new();
    let middle = Pos::new(at.0, at.1);
    let r = radius.clamp(0, 74);
    if !g.world.inside(middle) {
        return all;
    }
    let mut houses: BTreeMap<Pos, Id> = BTreeMap::new();
    if what.kinds & BUILDING != 0 {
        // (none is larger than this)
        let near = |e: &&crate::entity::Entity| matches!(e.kind, Kind::Building(_)) && e.pos.dist(middle) <= r + 20;
        let ids: Vec<Id> = g.entities.iter().filter(near).map(|e| e.id).filter(|&id| what.is(g, id)).collect();
        for id in ids {
            houses.extend(buildings::ground(g, id).into_iter().map(|c| (c, id)));
        }
    }
    for c in g.spiral_area(at.0, at.1, r) {
        let i = g.world.idx(c);
        let here = [houses.get(&c).copied().unwrap_or(0), g.world.map_obj[i], g.world.pile[i]];
        for id in here.into_iter().filter(|&id| id != 0 && what.is(g, id)) {
            let is_seen = g.entities.settler(id).is_none_or(|s| s.visible);
            if is_seen && known.insert(id) {
                all.push(id);
            }
        }
    }
    if what.with_inside && what.kinds & SETTLER != 0 {
        let hidden = |e: &&crate::entity::Entity| matches!(&e.kind, Kind::Settler(s) if !s.visible) && e.pos.dist(middle) <= r;
        let ids = g.entities.iter().filter(hidden).map(|e| e.id);
        all.extend(ids.filter(|&id| what.is(g, id) && !known.contains(&id)));
    }
    all
}

/// Whoever or whatever it is, it is gone, without a grave. `false`: it cannot be spared (a carrier
/// on his way with something for a house).
pub(super) fn vanish(g: &mut Game, id: Id) -> bool {
    if g.entities.get(id).is_none_or(|e| !e.alive) {
        return false;
    }
    match kind_of(g, id) {
        BUILDING => buildings::fell(g, id, 2, false),
        GOOD => {
            // what somebody comes for stays until he has it
            let is_free = g.entities.pile(id).is_some_and(|p| p.leaving == 0 && p.coming == 0 && p.role == PileRole::Anywhere);
            if is_free {
                g.remove_pile(id);
            } else if let Some(p) = g.entities.pile_mut(id) {
                p.amount = p.leaving;
            }
            true
        }
        OBJECT => false,
        _ => {
            // (somebody whose house has just gone stands about)
            if g.unit(id).is_none() && g.entities.settler(id).is_some_and(|s| s.home == 0 && matches!(s.activity, Activity::Idle)) {
                g.release_settler(id);
            }
            g.script_remove_unit(id)
        }
    }
}

// ---------------------------------------------------------------- Entity

/// `Delete(entity, withPeople = 0)` → whether it is gone.
pub(super) fn delete(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let Some(id) = a.id(g, 0) else { return n(0) };
    let with_people = a.opt(1, 0) != 0;
    b(if kind_of(g, id) == BUILDING { buildings::fell(g, id, 2, with_people) } else { vanish(g, id) })
}

/// `DeleteEntitiesInArea(player, kinds, x, y, radius, withPeople = 0)`
pub(super) fn delete_in_area(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let what = Asked { player: a.i(0), kinds: a.i(1), stype: -1, with_inside: false };
    let with_people = a.opt(5, 0) != 0;
    for id in around(g, what, (a.i(2), a.i(3)), a.i(4)) {
        if kind_of(g, id) == BUILDING {
            buildings::fell(g, id, 2, with_people);
        } else {
            vanish(g, id);
        }
    }
    none()
}

/// `GetEntitiesInArea([list,] player, kinds, x, y, radius, skipInhabitants = 1)`
pub(super) fn in_area(g: &mut Game, l: &mut Lua, a: &A) -> Vec<Value> {
    let (into, k) = a.list();
    let what = Asked { player: a.i(k), kinds: a.i(k + 1), stype: -1, with_inside: a.opt(k + 5, 1) == 0 };
    let all = around(g, what, (a.i(k + 2), a.i(k + 3)), a.i(k + 4));
    listed(l, into, all)
}

pub(super) fn entity_type(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    n(a.id(g, 0).map_or(0, |id| kind_of(g, id)))
}

pub(super) fn type_of(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    n(a.id(g, 0).map_or(0, |id| number_of(g, id)))
}

/// `SU.BaseTypes`: as what it fights.
pub(super) fn base_type(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let Some(e) = a.id(g, 0).and_then(|id| g.entities.get(id)) else { return n(0) };
    n(match &e.kind {
        Kind::Settler(s) => match warrior_type(s.stype) {
            wt::NONE | wt::DARK_WORKER => 0,
            w => w.into(),
        },
        Kind::Vehicle(v) => match v.vtype {
            vt::WARMACHINE => 8,
            vt::CART => 9,
            vt::WARSHIP => 10,
            _ => 11,
        },
        Kind::Building(x) if g.is_military_type(e.tribe, x.btype) => 12,
        _ => 64,
    })
}

/// `SU.Classes`: what it is.
pub(super) fn class(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let Some(e) = a.id(g, 0).and_then(|id| g.entities.get(id)) else { return n(0) };
    // (war machines and warships look different for every people)
    let of_tribe = |maya: i32| maya + [2, 3, 0, 0, 1].get(usize::from(e.tribe)).copied().unwrap_or(2);
    n(match &e.kind {
        Kind::Building(_) => 1,
        Kind::Pile(_) => 2,
        Kind::Settler(s) if s.stype == crate::dark::MANAKOPTER => 16,
        Kind::Settler(_) => 3,
        Kind::Vehicle(v) => match v.vtype {
            vt::CART => 5,
            vt::WARMACHINE => of_tribe(6),
            vt::FERRY => 10,
            vt::TRANSPORT => 11,
            _ => of_tribe(12),
        },
        Kind::Deco(d) if crate::nature::is_tree(d.obj) => 23,
        Kind::Deco(_) => 17,
    })
}

/// `SU.RoleClasses`: what it does.
pub(super) fn role(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let Some(id) = a.id(g, 0) else { return n(0) };
    let Some(e) = g.entities.get(id) else { return n(0) };
    n(match &e.kind {
        Kind::Pile(p) => match p.role {
            PileRole::Anywhere => 1,
            PileRole::Site => 2,
            PileRole::Deliver => 3,
            PileRole::Production => 4,
            PileRole::Storage => 5,
            PileRole::Trade => 6,
        },
        Kind::Building(x) if x.site.is_some() => 14,
        Kind::Building(x) => match (x.btype, g.building_info(e.tribe, x.btype).map_or(0, |i| i.house_kind)) {
            (crate::military::bt::BARRACKS, _) => 12,
            (crate::military::bt::EYECATCHER_FIRST..=crate::military::bt::EYECATCHER_LAST, _) => 17,
            (_, house::WORKUP) => 7,
            (_, house::ANIMALRANCH) => 8,
            (_, house::PRODUCTION) => 23,
            (_, house::WORKSHOP) => 28,
            (_, house::GATHER) => 19,
            (_, house::MINE) => 22,
            (_, house::FARM) => 18,
            (_, house::LOOKOUTTOWER) => 20,
            (_, house::MILITARY) => 9,
            (_, house::STORAGE) => 27,
            (_, house::TRADE) => 11,
            (_, house::RESIDENCE) => 24,
            (_, house::CASTLE) => 10,
            (_, house::SMALLTEMPLE) => 26,
            (_, house::BIGTEMPLE) => 13,
            _ => 25,
        },
        Kind::Settler(s) => {
            let in_tower = g.unit(id).is_some_and(|u| u.inside || u.guard);
            match (s.stype, warrior_type(s.stype)) {
                _ if in_tower => 41,
                _ if g.mil.fleeing.contains_key(&id) => 35,
                (1, _) => 30,
                (2, _) => 32,
                (3, _) => 29,
                (DOOR_TYPE, _) => 34,
                (specialists::SABOTEUR, _) => 51,
                (specialists::PIONEER, _) => 44,
                (specialists::THIEF, _) => 46,
                (specialists::GEOLOGIST, _) => 43,
                (specialists::GARDENER, _) => 42,
                (_, wt::DONKEY) => 33,
                (_, wt::LEADER) => 48,
                (_, wt::PRIEST) => 45,
                (_, wt::SWORD | wt::BOW | wt::SPECIAL) => 47,
                _ if s.home != 0 => 37,
                _ => 36,
            }
        }
        _ => 0,
    })
}

/// A number no other thing of the match has had.
pub(super) fn unique(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    vec![Value::Num(a.id(g, 0).and_then(|id| g.entities.get(id)).map_or(0, |e| e.uid).into())]
}

pub(super) fn owner(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    n(a.id(g, 0).and_then(|id| g.entities.get(id)).map_or(0, |e| e.owner.into()))
}

pub(super) fn position(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let at = a.id(g, 0).map_or(Pos::new(-1, -1), |id| g.entity_pos(id));
    both(at.x, at.y)
}

pub(super) fn tribe(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    n(a.id(g, 0).and_then(|id| g.entities.get(id)).map_or(255, |e| e.tribe.into()))
}

/// Who can be hurt has health; a tower that of its door.
fn full_health(g: &Game, id: Id) -> i32 {
    let Some(e) = g.entities.get(id) else { return 0 };
    match &e.kind {
        Kind::Settler(s) => g.max_hp(e.tribe, s.stype),
        Kind::Vehicle(v) => g.vehicle_max_hp(e.tribe, v.vtype),
        Kind::Building(_) => g.mil.towers.get(&id).map_or(0, |t| t.max_hp),
        _ => 0,
    }
}

/// Whose health it is: that of a tower is its door's.
fn hurt(g: &Game, id: Id) -> Id {
    g.mil.towers.get(&id).map(|t| t.door).filter(|&d| d != 0).unwrap_or(id)
}

pub(super) fn health(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let now = a.id(g, 0).filter(|&id| full_health(g, id) > 0);
    n(now.and_then(|id| g.entities.get(hurt(g, id))).map_or(0, |e| e.health))
}

pub(super) fn max_health(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    n(a.id(g, 0).map_or(0, |id| full_health(g, id)))
}

/// Without any health somebody is dead, but not killed by anybody.
fn heal(g: &mut Game, id: Id, health: i32) -> i32 {
    let health = health.clamp(0, full_health(g, id));
    let is_fighter = g.unit(id).is_some() && g.on_map(id);
    match kind_of(g, id) {
        SETTLER if health == 0 && is_fighter => g.kill_entity(id, 0),
        SHIP | CART if health == 0 => g.destroy_vehicle(id, 0),
        SETTLER | SHIP | CART | BUILDING => {
            // (a tower without a door would be nobody's to conquer)
            let least = i32::from(kind_of(g, id) == BUILDING || !is_fighter);
            let whose = hurt(g, id);
            if let Some(e) = g.entities.get_mut(whose) {
                e.health = health.max(least);
            }
        }
        _ => {}
    }
    health
}

/// `SetHealth(entity, points)` → what it has then, −1 if there is no such thing.
pub(super) fn set_health(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    n(a.id(g, 0).map_or(-1, |id| heal(g, id, a.i(1))))
}

fn part(full: i32, percent: i32) -> i32 {
    (full * percent.clamp(0, 100) + 50) / 100
}

/// `SetHealthRelative(entity, percent)`
pub(super) fn set_health_relative(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    n(a.id(g, 0).map_or(-1, |id| heal(g, id, part(full_health(g, id), a.i(1)))))
}

pub(super) fn pile_amount(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    n(a.id(g, 0).and_then(|id| g.entities.pile(id)).map_or(0, |p| p.amount.into()))
}

/// The player's things of the same kind and type, the newest first.
fn beside(g: &Game, id: Id, older: bool) -> Id {
    let Some((owner, uid)) = g.entities.get(id).map(|e| (e.owner, e.uid)) else { return 0 };
    let (kind, number) = (kind_of(g, id), number_of(g, id));
    let same = g.entities.of(owner).filter(|e| e.alive && e.owner == owner && kind_of(g, e.id) == kind && number_of(g, e.id) == number);
    let found = if older { same.filter(|e| e.uid < uid).max_by_key(|e| e.uid) } else { same.filter(|e| e.uid > uid).min_by_key(|e| e.uid) };
    found.map_or(0, |e| e.id)
}

pub(super) fn next(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    n(a.id(g, 0).map_or(0, |id| beside(g, id, true)) as i32)
}

pub(super) fn previous(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    n(a.id(g, 0).map_or(0, |id| beside(g, id, false)) as i32)
}

pub(super) fn is_selected(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    n(if a.id(g, 0).is_some() { 0 } else { -1 })
}

// ---------------------------------------------------------------- Settlers

fn people(a: &A, k: usize, skip: usize) -> Asked {
    Asked { player: a.i(k), kinds: SETTLER, stype: a.i(k + 1), with_inside: a.opt(skip, 1) == 0 }
}

/// `GetSettlersInArea([list,] player, type, x, y, radius, skipInhabitants = 1)`
pub(super) fn settlers(g: &mut Game, l: &mut Lua, a: &A) -> Vec<Value> {
    let (into, k) = a.list();
    let all = around(g, people(a, k, k + 5), (a.i(k + 2), a.i(k + 3)), a.i(k + 4));
    listed(l, into, all)
}

/// `DeleteSettlersInArea(player, type, x, y, radius, skipInhabitants = 1)`
pub(super) fn delete_settlers(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    for id in around(g, people(a, 0, 5), (a.i(2), a.i(3)), a.i(4)) {
        vanish(g, id);
    }
    none()
}

fn heal_around(g: &mut Game, a: &A, points: impl Fn(i32) -> i32) -> Vec<Value> {
    if !valid_xy(g, a.i(2), a.i(3)) {
        return n(-1);
    }
    let all = around(g, people(a, 0, usize::MAX), (a.i(2), a.i(3)), a.i(4));
    let count = all.len();
    for id in all {
        let full = full_health(g, id);
        heal(g, id, points(full));
    }
    n(count as i32)
}

/// `SetHealthInArea(player, type, x, y, radius, points)` → how many it were, −1 for a wrong place.
pub(super) fn set_health_in_area(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    heal_around(g, a, |_| a.i(5))
}

pub(super) fn set_health_in_area_relative(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    heal_around(g, a, |full| part(full, a.i(5)))
}

fn add_people(g: &mut Game, (x, y): (i32, i32), p: i32, t: i32, count: i32, with_beds: bool) -> i32 {
    if !valid_xy(g, x, y) || !is_player(g, p) || !(1..=66).contains(&t) || !(1..=1000).contains(&count) {
        return 0;
    }
    let made = g.script_people(p as u8, t as u16, count as usize, Pos::new(x, y)).len() as i32;
    if with_beds {
        games::more_beds(g, p, made);
    }
    made
}

/// `AddSettlersWithBeds(x, y, player, type, amount)`
pub(super) fn add_with_beds(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    add_people(g, (a.i(0), a.i(1)), a.i(2), a.i(3), a.i(4), true);
    none()
}

/// `AddSettlersIfNeeded(x, y, player, type, amount, radius = 20, ownRadius = 1, withBeds = 0)`: so
/// that there are `amount` of them around the place. Answers how many came, −1 if the land there
/// is not the player's (`ownRadius` 0: wherever it is) or the player has lost.
pub(super) fn add_if_needed(g: &mut Game, l: &mut Lua, a: &A) -> Vec<Value> {
    let (at, p, t, own) = ((a.i(0), a.i(1)), a.i(2), a.i(3), a.opt(6, 1));
    if !valid_xy(g, at.0, at.1) || !is_player(g, p) || !(1..=66).contains(&t) || g.has_lost(p) {
        return n(-1);
    }
    let is_own = |v: &[Value]| matches!(v, [Value::Num(x)] if *x != 0.0);
    if own > 0 && !is_own(&is_area_owned(g, l, &A(&[a.v(2), a.v(0), a.v(1), Value::Num(own.into())]))) {
        return n(-1);
    }
    let what = Asked { player: p, kinds: SETTLER, stype: t, with_inside: false };
    let there = around(g, what, at, a.opt(5, 20)).len() as i32;
    n(add_people(g, at, p, t, a.i(4).saturating_sub(there), a.opt(7, 0) != 0))
}

// ---------------------------------------------------------------- Vehicles and Goods

fn driven(a: &A, k: usize) -> Asked {
    // (a cart for founding a settlement is a cart)
    let stype = vehicle_type(a.i(k + 1)).map_or(a.i(k + 1), i32::from);
    Asked { player: a.i(k), kinds: SHIP | CART, stype, with_inside: false }
}

/// `GetVehiclesInArea([list,] player, type, x, y, radius)`
pub(super) fn vehicles(g: &mut Game, l: &mut Lua, a: &A) -> Vec<Value> {
    let (into, k) = a.list();
    let all = around(g, driven(a, k), (a.i(k + 2), a.i(k + 3)), a.i(k + 4));
    listed(l, into, all)
}

pub(super) fn delete_vehicles(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    for id in around(g, driven(a, 0), (a.i(2), a.i(3)), a.i(4)) {
        vanish(g, id);
    }
    none()
}

/// `AddPileEx(x, y, good, amount)`: more than one pile holds goes beside it.
pub(super) fn add_goods(g: &mut Game, l: &mut Lua, a: &A) -> Vec<Value> {
    let mut left = a.i(3).min(10_000);
    while left > 0 {
        let some = Value::Num(left.min(8).into());
        add_pile_ex(g, l, &A(&[a.v(0), a.v(1), a.v(2), some]));
        left -= 8;
    }
    none()
}

/// `GetGoodsInArea([list,] player, good, x, y, radius)`: the piles.
pub(super) fn goods(g: &mut Game, l: &mut Lua, a: &A) -> Vec<Value> {
    let (into, k) = a.list();
    let what = Asked { player: a.i(k), kinds: GOOD, stype: a.i(k + 1), with_inside: false };
    let all = around(g, what, (a.i(k + 2), a.i(k + 3)), a.i(k + 4));
    listed(l, into, all)
}

/// `DeleteGoodsInArea(good, x, y, radius, player = −1)`
pub(super) fn delete_goods(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let what = Asked { player: a.opt(4, -1), kinds: GOOD, stype: a.i(0), with_inside: false };
    for id in around(g, what, (a.i(1), a.i(2)), a.i(3)) {
        vanish(g, id);
    }
    none()
}

/// Everything a player has of these kinds.
pub(super) fn all_of(g: &Game, p: u8, kinds: i32) -> Vec<Id> {
    let what = Asked { player: p.into(), kinds, stype: -1, with_inside: true };
    let ids: Vec<Id> = g.entities.of(p).map(|e| e.id).collect();
    ids.into_iter().filter(|&id| what.is(g, id)).collect()
}

/// People and vehicles.
pub(super) const MOVING: i32 = SETTLER | SHIP | CART;
pub(super) const PILES: i32 = GOOD;
