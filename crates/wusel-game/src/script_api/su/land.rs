// SPDX-License-Identifier: GPL-3.0-or-later
// Names, arguments and answers: the script library of the Settlers United plugin, MIT,
// Copyright (c) 2021 Settlers United.

//! `SU.Map`: what lies and grows on the land, whose it is, and how far it is from here to there.

use super::*;
use crate::grid::Spiral;
use crate::path::{WalkerKind, coarse_path};
use std::collections::BTreeSet;

/// Stones that are only there to be looked at (first, last).
const STONES: [(u16, u16); 5] = [(56, 65), (66, 75), (93, 102), (233, 242), (243, 252)];
const JUNGLE_TREE: &str = "OBJECT_JUNGLE_TREE";
const LAST_TREE: &str = "OBJECT_DARKTREE09B";

fn number(name: &str) -> u16 {
    defines::MAP_OBJECT_TYPES.iter().find(|o| o.1 == name).map_or(0, |o| o.0 as u16)
}

fn is_stone(obj: u16) -> bool {
    STONES.iter().any(|&(first, last)| (first..=last).contains(&obj))
}

fn is_tree(obj: u16) -> bool {
    (1..=number(LAST_TREE)).contains(&obj) || obj != 0 && obj == number(JUNGLE_TREE)
}

/// Whole circles: those of a radius begin with the place itself.
fn circle(g: &Game, a: &A, k: usize) -> Vec<Pos> {
    let (x, y) = (a.i(0), a.i(1));
    if valid_xy(g, x, y) { g.spiral_area(x, y, a.opt(k, 0).clamp(0, 74)) } else { Vec::new() }
}

fn everywhere(g: &Game) -> Vec<Pos> {
    (0..g.world.cells()).map(|i| g.world.pos(i)).collect()
}

/// Takes objects of this kind away, those in the water stay.
fn clear(g: &mut Game, places: Vec<Pos>, is_meant: fn(u16) -> bool) -> Vec<Value> {
    for c in places {
        let i = g.world.idx(c);
        if g.world.deco[i] != 0 && is_meant(g.world.deco[i]) && !ground::is_water(g.world.ground[i]) {
            g.remove_object(c);
        }
    }
    none()
}

/// `DeleteAllDecoObjects(onlyThoseInTheWay = 1)`
pub(super) fn delete_all_objects(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let only_blocking = a.opt(0, 1) != 0;
    for c in everywhere(g) {
        if !only_blocking || g.world.flag(c, flag::DECO) {
            g.remove_object(c);
        }
    }
    none()
}

pub(super) fn delete_all_stones(g: &mut Game, _: &mut Lua, _: &A) -> Vec<Value> {
    let all = everywhere(g);
    clear(g, all, is_stone)
}

pub(super) fn delete_all_trees(g: &mut Game, _: &mut Lua, _: &A) -> Vec<Value> {
    let all = everywhere(g);
    clear(g, all, is_tree)
}

/// `DeleteDecoStonesInArea(x, y, radius = 0)`
pub(super) fn delete_stones(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let some = circle(g, a, 2);
    clear(g, some, is_stone)
}

pub(super) fn delete_trees(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let some = circle(g, a, 2);
    clear(g, some, is_tree)
}

// ---------------------------------------------------------------- how far

fn ends(g: &Game, a: &A) -> Option<(Pos, Pos)> {
    let (from, to) = (Pos::new(a.i(0), a.i(1)), Pos::new(a.i(2), a.i(3)));
    (g.world.inside(from) && g.world.inside(to)).then_some((from, to))
}

/// `GetDistanceLineOfSight(x1, y1, x2, y2)`: steps as the crow flies, −1 outside of the map.
pub(super) fn distance(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    n(ends(g, a).map_or(-1, |(from, to)| from.dist(to)))
}

/// `GetDistancePath(x1, y1, x2, y2)`: about how many steps somebody walks, −1 if there is no way.
pub(super) fn way(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let Some((from, to)) = ends(g, a).filter(|(from, to)| g.connects(*from, *to)) else { return n(-1) };
    let (mut at, mut steps) = (from, 0);
    // (a way is planned in parts: from the last place of one to the next)
    for _ in 0..200 {
        let Some(part) = coarse_path(&g.world, g.tiling(), WalkerKind::Normal, at, to, false) else { return n(-1) };
        let Some(&end) = part.last() else { break };
        for c in part.iter().copied() {
            steps += at.dist(c);
            at = c;
        }
        if end.dist(to) <= 8 {
            break;
        }
    }
    n(steps + at.dist(to))
}

/// `GetOffsets(index)`: how far the place of this number is from the middle, circle by circle.
pub(super) fn offsets(_: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let place = usize::try_from(a.i(0)).ok().and_then(|i| Spiral::get().entries.get(i));
    place.map_or_else(|| both(0, 0), |e| both(e.dx.into(), e.dy.into()))
}

/// The last number that belongs to a circle of this radius.
pub(super) fn last_in_range(_: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    n(Spiral::get().last(a.i(0).clamp(0, 74) as usize) as i32)
}

// ---------------------------------------------------------------- what is there

/// The number of a place, if it is on the map.
fn here(g: &Game, a: &A) -> Option<usize> {
    let c = Pos::new(a.i(0), a.i(1));
    g.world.inside(c).then(|| g.world.idx(c))
}

pub(super) fn sector(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    n(g.eco_of(Pos::new(a.i(0), a.i(1))) as i32)
}

/// Everybody sees another part of the land.
pub(super) fn fog(_: &mut Game, _: &mut Lua, _: &A) -> Vec<Value> {
    n(0)
}

pub(super) fn mouse(_: &mut Game, _: &mut Lua, _: &A) -> Vec<Value> {
    both(-1, -1)
}

pub(super) fn height(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    n(here(g, a).map_or(0, |i| g.world.height[i].into()))
}

pub(super) fn object(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    n(here(g, a).map_or(0, |i| g.world.deco[i].into()))
}

pub(super) fn owner(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    n(here(g, a).map_or(0, |i| g.world.owner[i].into()))
}

pub(super) fn ground_type(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    n(here(g, a).map_or(0, |i| g.world.ground[i].into()))
}

pub(super) fn resource(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    n(here(g, a).map_or(0, |i| g.world.resource[i].into()))
}

/// `SetResource(x, y, SU.Resources.…)` → whether it could be. What stands on the land keeps its
/// own: a tree its wood, a rock its stones, of which there may be another number.
pub(super) fn set_resource(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (Some(i), Ok(new)) = (here(g, a), u8::try_from(a.i(2))) else { return n(0) };
    let of_object = |r: u8| matches!(r >> 4, 6 | 7);
    let old = g.world.resource[i];
    let fits = if of_object(old) || of_object(new) { old >> 4 == new >> 4 && old >> 4 == 6 && new & 15 != 0 } else { new >> 4 < 6 };
    if fits {
        g.world.resource[i] = new;
    }
    b(fits)
}

pub(super) fn is_dark(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    b(here(g, a).is_some_and(|i| g.world.flags[i] & flag::DARK != 0))
}

/// Dark land beside green one.
pub(super) fn is_dark_border(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let c = Pos::new(a.i(0), a.i(1));
    let is_dark = |c: Pos| g.world.flag(c, flag::DARK);
    b(g.world.inside(c) && is_dark(c) && (0..6).map(|d| c.step(d)).any(|c| g.world.inside(c) && !is_dark(c)))
}

/// The ground of a site, while it is levelled and built on.
pub(super) fn is_founding_stone(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    b(here(g, a).is_some_and(|i| g.world.flags[i] & (flag::WORK | flag::DIG) != 0))
}

/// Something is in the way there.
pub(super) fn is_occupied(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    b(here(g, a).is_some_and(|i| g.world.flags[i] & (flag::BLOCKED | flag::BUILDING) != 0 || g.world.map_obj[i] != 0))
}

// ---------------------------------------------------------------- whose it is

fn is_guarded(g: &Game, c: Pos) -> bool {
    g.world.flag(c, flag::MILITARY)
}

/// `TakeLand(player, x, y, radius = 0, whose = 0, buildings = 0, withPeople = 0)`. `whose`: 0 land
/// of nobody, 1 also what no tower guards, 2 all. `buildings` of others on it: 0 keep their
/// ground, 1 are pulled down, 2 burn; where `whose` is 1, only those that no tower guards.
pub(super) fn take(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (p, x, y) = (a.i(0), a.i(1), a.i(2));
    if !(0..=g.players.len() as i32).contains(&p) || !valid_xy(g, x, y) {
        return none();
    }
    let (whose, mode, with_people) = (a.opt(4, 0), a.opt(5, 0), a.opt(6, 0) != 0);
    let circle: Vec<Pos> = g.spiral_area(x, y, a.opt(3, 0).clamp(0, 74));
    let of_others = |e: &&crate::entity::Entity| e.alive && matches!(e.kind, Kind::Building(_)) && i32::from(e.owner) != p;
    let houses: Vec<Id> = g.entities.iter().filter(of_others).map(|e| e.id).collect();
    let mut stand: BTreeSet<Pos> = BTreeSet::new();
    let mut fall = Vec::new();
    let wanted: BTreeSet<Pos> =
        circle.iter().copied().filter(|&c| whose >= 2 || g.world.owner_at(c) == 0 || whose == 1 && !is_guarded(g, c)).collect();
    for id in houses {
        let ground = buildings::ground(g, id);
        if !ground.iter().any(|c| wanted.contains(c)) {
            continue;
        }
        let falls = mode > 0 && (whose >= 2 || whose == 1 && ground.iter().any(|&c| !is_guarded(g, c)));
        if falls { fall.push(id) } else { stand.extend(ground) }
    }
    for id in fall {
        buildings::fell(g, id, mode, with_people);
    }
    give(g, p as u8, circle.into_iter().filter(|c| wanted.contains(c) && !stand.contains(c)));
    none()
}

fn give(g: &mut Game, p: u8, land: impl Iterator<Item = Pos>) {
    let mut changed = Vec::new();
    for c in land {
        let i = g.world.idx(c);
        if g.world.owner[i] != p {
            g.world.owner[i] = p;
            changed.push(c);
        }
    }
    g.apply_owner_changes(&changed, &[]);
}

/// `TakeMap(player, forced = 1)`: all of the land; with force everybody else has lost.
pub(super) fn take_map(g: &mut Game, _: &mut Lua, a: &A) -> Vec<Value> {
    let (p, forced) = (a.opt(0, 0), a.opt(1, 1) != 0);
    // (without a player it is whoever sits at this machine, whom nobody else knows)
    if !is_player(g, p) {
        return none();
    }
    if forced {
        for other in (1..=g.players.len() as u8).filter(|&o| i32::from(o) != p) {
            for id in things::all_of(g, other, things::BUILDING) {
                buildings::fell(g, id, 2, true);
            }
            g.mark_player_lost(other.into());
        }
    }
    let free = everywhere(g).into_iter().filter(|&c| forced || g.world.owner_at(c) == 0);
    let free: Vec<Pos> = free.collect();
    give(g, p as u8, free.into_iter());
    none()
}
