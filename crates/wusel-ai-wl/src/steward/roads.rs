// SPDX-License-Identifier: GPL-3.0-or-later

//! Roads: every flag gets one to the rest of the town, and where goods have to
//! go a long way round there is a shorter one.

use super::land::Look;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, BTreeMap};
use wusel_ai::chance::Chance;
use wusel_s2::geometry::{Dir, Pt};
use wusel_wl::ground::{Kind, Steps, Wish, caps};
use wusel_wl::state::What;
use wusel_wl::{Id, Order};

/// How far a flag looks for the others.
const FAR: u32 = 14;
const COMPARED: usize = 9;

/// A road from a place where a flag is, or will be, to the roads there are.
pub fn join(look: Look, from: Pt) -> Option<Vec<Order>> {
    let g = &look.s.ground;
    let stores: Vec<Pt> = look.town.houses.iter().filter(|h| h.done && look.s.as_building(h.id).is_some_and(|b| b.warehouse().is_some())).map(|h| h.at).collect();
    let joined = |p: Pt| match g[p].standing {
        _ if g[p].owner != look.player => false,
        Some(s) if s.kind == Kind::Flag => look.town.joined.contains(&s.id),
        Some(s) if s.kind == Kind::Road => g.caps_for(look.player, p) & caps::FLAG != 0 && road_joined(look, s.id),
        _ => false,
    };
    let steps = Steps::Road { player: look.player, caps: caps::WALK };
    let wish = Wish { persist: 4, both_ways: true, spare_places: 60 };
    let best = g.region(from, FAR).filter(|p| *p != from && joined(*p)).take(COMPARED);
    let best = best.filter_map(|p| {
        let path = g.path(from, p, steps, wish).filter(|w| !w.dirs.is_empty())?;
        let rest = stores.iter().map(|s| g.distance(*s, p)).min().unwrap_or(0) as i32;
        Some((path.cost + rest * 700, path.dirs))
    });
    let dirs = best.min_by_key(|b| b.0)?.1;
    Some(with_flags(look, from, dirs))
}

fn road_joined(look: Look, road: Id) -> bool {
    look.s.as_road(road).is_some_and(|r| !r.waterway && look.town.joined.contains(&r.flags[0]))
}

/// The road, and as many flags on it as there is room for.
fn with_flags(look: Look, from: Pt, dirs: Vec<Dir>) -> Vec<Order> {
    let g = &look.s.ground;
    let mut at = from;
    let on_it: Vec<Pt> = dirs.iter().map(|d| {
        at = g.next(at, *d);
        at
    }).collect();
    let to = at;
    let mut flags = vec![from, to];
    for p in on_it {
        if g.caps_for(look.player, p) & caps::FLAG != 0 && flags.iter().all(|f| g.distance(*f, p) > 1) {
            flags.push(p);
        }
    }
    let mut out = vec![Order::Road { from, dirs, waterway: false }];
    out.extend(flags.into_iter().skip(2).map(Order::Flag));
    out
}

/// Steps along the roads from a flag to those around it.
fn along(look: Look, from: Id, limit: u32) -> BTreeMap<Id, u32> {
    let mut far = BTreeMap::from([(from, 0)]);
    let mut todo = BinaryHeap::from([Reverse((0, from))]);
    while let Some(Reverse((steps, flag))) = todo.pop() {
        if steps > limit || far.get(&flag).is_some_and(|f| *f < steps) {
            continue;
        }
        let Some(f) = look.s.as_flag(flag) else { continue };
        for road in f.roads.into_iter().flatten().filter_map(|r| look.s.as_road(r)) {
            let other = road.flags[usize::from(road.flags[0] == flag)];
            let there = steps + road.dirs.len() as u32;
            if far.get(&other).is_none_or(|f| *f > there) {
                far.insert(other, there);
                todo.push(Reverse((there, other)));
            }
        }
    }
    far
}

/// A shorter way between two flags near each other, if somewhere the roads lead far round.
pub fn shorten(look: Look, chance: &mut Chance) -> Option<Vec<Order>> {
    const NEAR: u32 = 7;
    let g = &look.s.ground;
    let (id, at) = chance.pick(&look.town.flags).filter(|f| look.town.joined.contains(&f.0))?;
    let far = along(look, id, 60);
    let steps = Steps::Road { player: look.player, caps: caps::WALK };
    let others = g.region(at, NEAR).filter_map(|p| Some((g.flag(p)?, p))).filter(|(f, p)| *f != id && look.s.owner(*f) == look.player && g.distance(at, *p) > 1);
    let longest = others.map(|(f, p)| (far.get(&f).copied().unwrap_or(60) * 10 / g.distance(at, p), f, p)).max_by_key(|o| o.0)?;
    let (_, other, p) = longest;
    let round = far.get(&other).copied().unwrap_or(60);
    let path = g.path(at, p, steps, Wish { persist: 3, both_ways: true, spare_places: 200 })?;
    (path.dirs.len() as u32 * 3 + 3 < round).then(|| with_flags(look, at, path.dirs))
}

/// More flags on roads that have too few: more carriers.
pub fn more_flags(look: Look, chance: &mut Chance) -> Option<Order> {
    let (id, _) = chance.pick(&look.town.flags)?;
    let f = look.s.as_flag(id)?;
    let long = f.roads.into_iter().flatten().filter_map(|r| look.s.as_road(r)).filter(|r| r.dirs.len() >= 2 && !r.waterway);
    let free = |p: &&Pt| look.s.ground.caps_for(look.player, **p) & caps::FLAG != 0;
    long.flat_map(|r| r.points[1..r.points.len() - 1].iter()).find(free).map(|p| Order::Flag(*p))
}

/// A road that ends at a lonely flag serves nobody.
pub fn useless(look: Look, chance: &mut Chance) -> Option<Order> {
    let (id, _) = chance.pick(&look.town.flags)?;
    let f = look.s.as_flag(id)?;
    let lonely = f.building.is_none() && f.wares.is_empty() && f.roads.iter().flatten().count() == 0;
    (lonely && matches!(look.s.thing(id)?.what, What::Flag(_))).then_some(Order::Remove { id, all: false })
}
