// SPDX-License-Identifier: GPL-3.0-or-later

//! What is of no use any more goes, and geologists look for ore.

use super::book::Role;
use super::land::Look;
use super::{Memory, roads};
use wusel_ai::chance::Chance;
use wusel_s2::geometry::{Dir, Pt};
use wusel_wl::Order;
use wusel_wl::ground::caps;
use wusel_wl::state::What;

/// What the signs of geologists say. They fade after a while.
pub fn signs(look: Look<'_>) -> impl Iterator<Item = ((u16, u16), Option<(u16, u32)>)> + '_ {
    // they put them around the flags where they were sent
    let (g, now) = (&look.s.ground, look.s.time / 1000);
    let near = look.memory.sent.iter().filter(move |(_, t)| *t + 900 > now).flat_map(|(p, _)| g.region(Pt::new(p.0, p.1), 8));
    near.filter_map(move |p| {
        let What::Immovable(i) = &look.s.thing(g[p].standing?.id)?.what else { return None };
        let found = look.book.signs.get(&i.kind).filter(|_| look.known(i.at))?;
        Some(((i.at.x, i.at.y), found.map(|(r, n)| (r.0, n))))
    })
}

/// A building that finds nothing any more.
pub fn clear(look: Look, chance: &mut Chance) -> Option<Order> {
    let s = look.s;
    let houses: Vec<_> = look.town.houses.iter().filter(|h| h.done && h.age > 900).collect();
    let h = chance.pick(&houses)?;
    let e = look.book.get(h.kind)?;
    let gathers = !e.seeks.is_empty() && !e.farms() || !e.catches.is_empty() || e.role == Role::Mine;
    // (a mine without food is only waiting)
    let waits = !h.lacks.is_empty();
    let last = look.town.count(h.kind).0 < 2 && e.role != Role::Mine;
    if !gathers || !h.manned || waits || last || h.productivity > 6 {
        return None;
    }
    Some(if s.may_dismantle(h.id) { Order::Dismantle { building: h.id, keep: false } } else { Order::Remove { id: h.id, all: false } })
}

/// There is no room for a house that is needed: a planter goes whose trees nobody needs now.
pub fn make_room(look: Look) -> Option<Order> {
    let Look { s, book, town, .. } = look;
    let g = &s.ground;
    let plenty = |e: &super::book::Entry| {
        let mut products = book.all.iter().filter(|o| e.supports(o) && town.all(o.id) > 0).flat_map(|o| o.recipes.iter().flat_map(|r| &r.makes)).peekable();
        products.peek().is_some() && products.all(|w| town.ware(*w) >= 100)
    };
    // (some stay, else there will be nothing later)
    let some = |e: &super::book::Entry| town.count(e.id).0 > 2 + book.all.iter().filter(|o| e.supports(o)).map(|o| town.count(o.id).0).sum::<u32>() / 2;
    let planters = town.houses.iter().filter(|h| h.done && book.get(h.kind).is_some_and(|e| e.helps() && plenty(e) && some(e)));
    let gain = |at: Pt| g.region(at, 5).filter(|p| (2..=3).contains(&(g[*p].max_caps & caps::SIZE)) && g[*p].caps & caps::SIZE < 2).count();
    let (_, h) = planters.map(|h| (gain(h.at), h)).max_by_key(|h| h.0)?;
    Some(if s.may_dismantle(h.id) { Order::Dismantle { building: h.id, keep: false } } else { Order::Remove { id: h.id, all: false } })
}

/// Somebody to look for ore on a mountain nobody has looked at, and a road there if there is none.
/// Also at which flag.
pub fn explore(look: Look, chance: &mut Chance) -> Option<(Option<Pt>, Vec<Order>)> {
    const NEAR: u32 = 5;
    let Look { s, town, memory, .. } = look;
    let g = &s.ground;
    let geologist = s.tribe(look.player).geologist;
    let tools = s.data.workers[geologist.index()].buildcost.iter().flatten();
    let can = town.worker(geologist) > 0 || tools.clone().all(|(i, _)| !matches!(i, wusel_formats_wl::model::Item::Ware(w) if town.ware(*w) < 3));
    if !can {
        return None;
    }
    let now = s.time / 1000;
    let open = |p: Pt| g[p].max_caps & caps::MINE != 0 && !memory.signs.contains_key(&(p.x, p.y));
    let unknown = |p: Pt| g.region(p, NEAR).filter(|q| look.known(*q) && open(*q)).count();
    let rested = |p: Pt| memory.sent.get(&(p.x, p.y)).is_none_or(|t| t + 700 < now);
    let mut flags: Vec<_> = town.flags.iter().filter(|f| town.joined.contains(&f.0) && rested(f.1)).copied().collect();
    chance.shuffle(&mut flags);
    flags.truncate(120);
    if let Some((n, flag)) = flags.into_iter().map(|f| (unknown(f.1), f)).max_by_key(|f| f.0).filter(|f| f.0 >= 6) {
        return Some((Some(flag.1), vec![Order::Geologist(flag.0); if n > 25 { 2 } else { 1 }]));
    }
    // up into the mountains with a road
    let mut places: Vec<Pt> = town.land.iter().copied().filter(|p| g.caps_for(look.player, *p) & caps::FLAG != 0).collect();
    chance.shuffle(&mut places);
    places.truncate(150);
    let (_, p) = places.into_iter().map(|p| (unknown(p), p)).max_by_key(|p| p.0).filter(|p| p.0 >= 10)?;
    let mut out = vec![Order::Flag(p)];
    out.extend(roads::join(look, p)?);
    Some((None, out))
}

/// Whether there is a mountain in the own land at all.
pub fn has_mountain(look: Look) -> bool {
    look.town.land.iter().filter(|p| look.s.ground[**p].max_caps & caps::MINE != 0).count() >= 12
}

/// The flag of a building that is not joined with the town yet.
pub fn lonely(look: Look, memory: &Memory) -> Option<Pt> {
    let now = look.s.time / 1000;
    let own = look.town.houses.iter().filter(|h| !h.leaves).map(|h| h.flag);
    let mut all = own.filter(|p| look.s.ground.flag(*p).is_some_and(|f| !look.town.joined.contains(&f)));
    all.find(|p| memory.unreached.get(&(p.x, p.y)).is_none_or(|t| t.1 < now))
}

pub fn door(look: Look, p: Pt) -> Pt {
    look.s.ground.next(p, Dir::SE)
}
