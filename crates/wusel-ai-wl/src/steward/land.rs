// SPDX-License-Identifier: GPL-3.0-or-later

//! Where to build: how good each place of the own land is for a building. Only
//! what the player has seen counts, and ore only where a geologist put a sign.

use super::book::{Book, Entry, Role, Sought};
use super::town::Town;
use super::Memory;
use wusel_ai::chance::Chance;
use wusel_formats_wl::model::ResourceId;
use wusel_s2::geometry::{Dir, Pt};
use wusel_wl::State;
use wusel_wl::ground::caps;
use wusel_wl::state::What;

/// So many places are compared.
const PLACES: usize = 140;

/// What the eyes of a player need.
#[derive(Clone, Copy)]
pub struct Look<'a> {
    pub s: &'a State,
    pub player: u8,
    pub sees_all: bool,
    pub book: &'a Book,
    pub town: &'a Town,
    pub memory: &'a Memory,
}

/// What the town would like to have more of, for its next soldiers' house.
#[derive(Clone, Copy, Debug, Default)]
pub struct Longing {
    pub mountains: bool,
    pub enemies: bool,
}

impl Look<'_> {
    pub fn known(&self, p: Pt) -> bool {
        self.sees_all || self.s.explored(self.player, p)
    }

    /// The ore that is known to be under a node.
    pub fn ore(&self, p: Pt, of: ResourceId) -> u32 {
        if self.sees_all {
            let n = &self.s.ground[p];
            return if n.resource == Some(of) { u32::from(n.amount).div_ceil(10) } else { 0 };
        }
        let signs = &self.memory.signs;
        let near = std::iter::once(p).chain(Dir::ALL.map(|d| self.s.ground.next(p, d)));
        let of = |p: Pt| signs.get(&(p.x, p.y)).copied().flatten().filter(|s| s.0 == of.0).map_or(0, |s| s.1);
        near.map(of).max().unwrap_or(0)
    }

    fn animals(&self, p: Pt, wanted: wusel_formats_wl::model::AttributeId) -> u32 {
        let is = |id: &wusel_wl::Id| self.s.as_critter(*id).is_some_and(|c| self.s.data.critters[c.kind.index()].object.attributes.binary_search(&wanted).is_ok());
        self.s.ground[p].bobs.iter().filter(|b| is(b)).count() as u32
    }

    /// Twice the number of things of a kind around a place; what grows counts once.
    fn things(&self, center: Pt, radius: u32, what: &Sought) -> u32 {
        let g = &self.s.ground;
        let of = |p: Pt| match what {
            _ if !self.known(p) => 0,
            Sought::Animal(a) => 2 * self.animals(p, *a),
            Sought::Thing(a) => match g[p].standing.and_then(|s| self.s.thing(s.id)).map(|t| &t.what) {
                Some(What::Immovable(i)) if i.at == p => self.book.is(&self.s.data, i.kind, *a),
                _ => 0,
            },
        };
        g.region(center, radius).map(of).sum()
    }

    /// Nodes where something could be planted.
    fn room(&self, center: Pt, radius: u32) -> u32 {
        let g = &self.s.ground;
        g.region(center, radius).filter(|p| self.known(*p) && g[*p].standing.is_none() && g[*p].caps & (caps::SIZE | caps::FLAG) != 0).count() as u32
    }

    /// The best place for a building and how good it is, if there is a good one.
    pub fn place(&self, e: &Entry, longing: Longing, chance: &mut Chance) -> Option<(i32, Pt)> {
        let mut places: Vec<Pt> = self.town.land.iter().copied().filter(|p| self.s.can_build(self.player, e.id, *p) && !self.memory.bad.contains_key(&(p.x, p.y))).collect();
        if places.len() > PLACES {
            chance.shuffle(&mut places);
            places.truncate(PLACES);
        }
        let worth = |p: Pt| Some((self.worth(e, p, longing)?, p));
        places.into_iter().filter_map(worth).max_by_key(|w| w.0)
    }

    /// `None`: useless there.
    fn worth(&self, e: &Entry, p: Pt, longing: Longing) -> Option<i32> {
        let (s, g, size) = (self.s, &self.s.ground, self.s.ground.size);
        let door = g.next(p, Dir::SE);
        let flag = self.town.flags.iter().filter(|f| self.town.joined.contains(&f.0)).map(|f| size.distance(f.1, door)).min().unwrap_or(0) as i32;
        let same = |radius: u32| self.town.of(e.id).filter(|h| size.distance(h.at, p) <= radius).count() as i32;
        let mut worth = 100 - 5 * flag;
        // large places are for large buildings, and more so when there are few
        let rare = if self.town.large < 60 { 25 } else { 8 };
        worth -= rare * (i32::from(g.caps_for(self.player, p) & caps::SIZE) - i32::from(s.building_size(e.id))).max(0);
        match e.role {
            Role::Military => return self.watch(e, p, longing).map(|w| w - 2 * flag),
            Role::Warehouse => {
                let near = self.town.houses.iter().filter(|h| h.done && s.data.buildings[h.kind.index()].conquers() == 0 || self.book.get(h.kind).is_none());
                let store = |h: &&super::town::House| s.as_building(h.id).is_some_and(|b| b.warehouse().is_some()) || h.kind == e.id;
                let nearest = near.filter(store).map(|h| size.distance(h.at, p)).min().unwrap_or(99) as i32;
                let around = self.town.houses.iter().filter(|h| size.distance(h.at, p) <= 10).count() as i32;
                return (nearest >= 14).then_some(worth + 3 * nearest.min(24) + 6 * around);
            }
            Role::Mine => {
                let mut found = 0;
                for (resource, radius) in &e.digs {
                    let all: u32 = g.region(p, *radius).map(|q| self.ore(q, *resource)).sum();
                    let taken = same(2 * radius) as u32;
                    found = found.max(all / (1 + taken));
                }
                return (found >= 6).then_some(worth + found.min(60) as i32);
            }
            Role::Scout => {
                let far = g.region(p, 15).filter(|q| !self.known(*q)).count() as i32;
                return (far > 40).then_some(worth + far / 4);
            }
            Role::Maker | Role::Training | Role::Market => {}
        }
        for (what, radius) in &e.seeks {
            if e.farms() {
                continue;
            }
            let helped = self.town.houses.iter().filter(|h| !h.leaves && size.distance(h.at, p) <= *radius && self.book.get(h.kind).is_some_and(|k| k.supports(e))).count() as i32;
            let found = self.things(p, *radius, what) as i32 / (1 + same(radius * 3 / 2));
            if found < 6 && helped == 0 {
                return None;
            }
            worth += 2 * found.min(100) + 25 * helped.min(2);
        }
        for (_, radius) in &e.catches {
            let water = g.region(p, *radius).filter(|q| self.known(*q) && g.swimmable(*q)).count() as i32 / (1 + same(2 * radius));
            if water < 8 {
                return None;
            }
            worth += water.min(40);
        }
        for (_, radius) in &e.breeds {
            let water = g.region(p, *radius).filter(|q| self.known(*q) && g.swimmable(*q)).count() as i32;
            let others = self.town.houses.iter().filter(|h| size.distance(h.at, p) <= *radius && self.book.get(h.kind).is_some_and(|k| e.supports(k))).count() as i32;
            if water < 8 {
                return None;
            }
            worth += water.min(20) + 40 * others - 40 * same(*radius);
        }
        if let Some((radius, _)) = &e.plants {
            let room = self.room(p, *radius) as i32;
            let planters = self.town.houses.iter().filter(|h| !h.leaves && size.distance(h.at, p) <= 2 * *radius && self.book.get(h.kind).is_some_and(|k| k.plants.is_some())).count() as i32;
            // (some fields are close around the farm)
            let all = 3 * radius * (radius + 1);
            if room < if e.farms() { 10 } else { 6 }.min(all as i32 / 2) {
                return None;
            }
            let helps = self.town.houses.iter().filter(|h| !h.leaves && size.distance(h.at, p) <= *radius && self.book.get(h.kind).is_some_and(|k| e.supports(k))).count() as i32;
            // (where trees grow no house can stand)
            let spoilt = if e.farms() { 0 } else { g.region(p, *radius).filter(|q| (2..=3).contains(&(g[*q].caps & caps::SIZE))).count() as i32 };
            worth += room.min(40) - 12 * planters + 45 * helps.min(3) - spoilt / 2;
        }
        // the others leave the fields and trees alone, and stay away from the enemy
        if e.plants.is_none() && e.seeks.is_empty() {
            worth -= 2 * self.things_that_grow(p);
        }
        let edge = g.region(p, 6).filter(|q| g[*q].owner != self.player && g[*q].owner != 0 && s.hostile(self.player, g[*q].owner)).count() as i32;
        Some(worth - 2 * edge)
    }

    /// Houses around that need the land.
    fn things_that_grow(&self, p: Pt) -> i32 {
        let size = self.s.ground.size;
        4 * self.town.houses.iter().filter(|h| size.distance(h.at, p) <= 3 && self.book.get(h.kind).is_some_and(|k| k.plants.is_some())).count() as i32
    }

    /// What a house of soldiers would bring.
    fn watch(&self, e: &Entry, p: Pt, longing: Longing) -> Option<i32> {
        let (s, g) = (self.s, &self.s.ground);
        let radius = s.data.buildings[e.id.index()].conquers();
        // what others will take soon does not count again
        let soon: Vec<(Pt, u32)> = self.town.sites().map(|h| (h.at, s.data.buildings[h.kind.index()].conquers())).filter(|h| h.1 > 0).collect();
        let (mut land, mut enemy) = (0, 0);
        for q in g.region(p, radius) {
            let n = &g[q];
            if !self.known(q) || n.owner == self.player || soon.iter().any(|(at, r)| g.distance(*at, q) <= *r) {
                continue;
            }
            if n.owner != 0 {
                enemy += i32::from(s.hostile(self.player, n.owner));
                continue;
            }
            land += match n.max_caps {
                c if c & caps::MINE != 0 => if longing.mountains { 40 } else { 12 },
                c if c & caps::SIZE != 0 => 10,
                c if c & (caps::WALK | caps::FLAG) != 0 => 4,
                _ => 2,
            };
        }
        let mut worth = land / 10;
        if longing.enemies {
            worth += 2 * enemy;
        }
        if worth < 12 {
            return None;
        }
        let price: u32 = e.cost.iter().map(|c| c.1).sum();
        let kind = &s.data.buildings[e.id.index()];
        // a cheap house stands soon
        worth = worth * 40 / (12 + price as i32);
        if enemy > 0 && kind.ai.fighting {
            worth += 25;
        }
        Some(worth + 100)
    }
}
