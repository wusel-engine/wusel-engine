// SPDX-License-Identifier: GPL-3.0-or-later

//! Soldiers: new land, garrisons and attacks. What an enemy's house holds is
//! guessed from its size and from how earlier attacks went.

use super::book::Role;
use super::land::{Longing, Look};
use super::plan::Flows;
use super::Level;
use wusel_ai::chance::Chance;
use wusel_formats_wl::model::BuildingId;
use wusel_s2::geometry::{Dir, Pt};
use wusel_wl::soldier::Preference;
use wusel_wl::state::What;
use wusel_wl::{Id, Order, State};

/// A house of soldiers that brings the most, and where.
pub fn expand(look: Look, flows: &Flows, level: &Level, longing: Longing, chance: &mut Chance) -> Option<(BuildingId, Pt)> {
    let (s, town) = (look.s, look.town);
    let military = |h: &&super::town::House| look.book.get(h.kind).is_some_and(|e| e.role == Role::Military);
    let sites = town.sites().filter(military).count() as u32;
    let soldiers = town.worker(s.tribe(look.player).soldier);
    if sites >= level.watches || soldiers <= sites {
        return None;
    }
    let now = s.time / 1000;
    let mut best: Option<(i32, BuildingId, Pt)> = None;
    for e in look.book.all.iter().filter(|e| e.role == Role::Military && e.from.is_none()) {
        let ai = &s.data.buildings[e.id.index()].ai;
        // everything for it is there, or somebody makes it
        let there = |w: &(wusel_formats_wl::model::WareId, u32)| town.ware(w.0) >= w.1.min(4) || look.book.makers(w.0).any(|m| town.count(m.id).0 > 0);
        let large = |e: &super::book::Entry| e.cost.iter().map(|c| c.1).sum::<u32>() > 12;
        if now < ai.prohibited_till || !e.cost.iter().all(there) || !flows.spare(town, e) || (sites > 0 && !flows.enough(town, e)) {
            continue;
        }
        // one castle at a time
        if large(e) && town.sites().filter_map(|h| look.book.get(h.kind)).any(|o| o.role == Role::Military && large(o)) {
            continue;
        }
        if let Some((worth, p)) = look.place(e, longing, chance)
            && best.is_none_or(|b| worth > b.0)
        {
            best = Some((worth, e.id, p));
        }
    }
    best.map(|b| (b.1, b.2))
}

/// How many soldiers each house should have.
pub fn garrisons(look: Look, chance: &mut Chance) -> Vec<Order> {
    let (s, g) = (look.s, &look.s.ground);
    let mut out = Vec::new();
    for h in look.town.houses.iter().filter(|h| h.done && chance.one_in(3)) {
        let Some(m) = s.as_building(h.id).and_then(|b| b.military()).filter(|m| m.conquered) else { continue };
        let radius = s.data.buildings[h.kind.index()].conquers() + 7;
        let danger = g.region(h.at, radius).any(|p| look.known(p) && g[p].owner != 0 && s.hostile(look.player, g[p].owner));
        let wanted = if danger { m.most } else { 1 };
        if m.capacity != wanted {
            out.push(Order::Soldiers { building: h.id, wanted });
        }
        let preference = if danger { Preference::Heroes } else { Preference::Rookies };
        if m.preference != preference {
            out.push(Order::Prefer { building: h.id, preference });
        }
    }
    out
}

fn strength(s: &State, soldier: Id) -> u32 {
    s.as_soldier(soldier).map_or(0, |x| 4 + x.total())
}

/// The houses of enemies that can be seen.
pub fn targets(look: Look) -> Vec<(Id, Pt, u8)> {
    let s = look.s;
    let seen = |p: Pt| look.sees_all || s.sees(look.player, p);
    let enemies = (1..s.players.len() as u8).filter(|p| s.hostile(look.player, *p));
    let all = enemies.flat_map(|p| s.flags_and_buildings(p)).filter(|(id, _)| s.attackable(*id));
    all.filter_map(|(id, t)| if let What::Building(b) = &t.what { Some((id, b.at, t.owner)) } else { None }).filter(|t| seen(t.1)).collect()
}

/// Which house, with how much, and the order.
pub fn attack(look: Look, level: &Level) -> Option<(Pt, u32, Order)> {
    let s = look.s;
    let now = s.time / 1000;
    let mut best: Option<(u32, Id, Pt, Vec<Id>, u32)> = None;
    let houses = targets(look);
    for &(id, at, _) in &houses {
        let mut men = s.attackers(look.player, s.ground.next(at, Dir::SE));
        if men.is_empty() {
            continue;
        }
        men.sort_by_key(|m| std::cmp::Reverse(strength(s, *m)));
        let force: u32 = men.iter().map(|m| strength(s, *m)).sum();
        let b = s.as_building(id)?;
        // a headquarters is full of them in the beginning, and the neighbours come to help
        let near = houses.iter().filter(|(other, p, _)| *other != id && s.ground.distance(at, *p) <= 8).count() as u32;
        let guess = b.military().map_or(30, |m| m.most.div_ceil(2) + 1) + near;
        let own = look.memory.tried.get(&(at.x, at.y)).copied().unwrap_or((0, 0));
        if own.1 + 120 > now && own.1 > 0 {
            continue;
        }
        let needed = (guess * (5 + now / 1800)).max(own.0 * 3 / 2) * level.caution / 10;
        if force >= needed.max(1) {
            let odds = force * 100 / needed.max(1);
            if best.as_ref().is_none_or(|b| odds > b.0) {
                best = Some((odds, id, at, men, force));
            }
        }
    }
    let (_, target, at, men, force) = best?;
    Some((at, force, Order::Attack { target, soldiers: men, take: true }))
}
