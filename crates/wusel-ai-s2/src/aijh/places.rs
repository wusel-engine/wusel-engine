// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Where to build: places around a warehouse or a military building, rated by what is there.

use super::{Lesson, Mind};
use wusel_ai::grid::Grid;
use wusel_ai::s2::worth::{Worth, worth};
use wusel_ai::s2::{Stands, View};
use wusel_ai::search::{best_near, first_near, percent_near};
use wusel_ai::sparse::Sparse;
use wusel_s2::data::{BuildingType, Quality};
use wusel_s2::geometry::{Dir, Pt};
use wusel_s2::ground::ResourceKind;
use wusel_s2::object::{Blocking, Kind};

/// It looks for places so far around another one.
pub const SEARCH: u32 = 11;
/// Ratings may be so old, in frames.
const FRESH: u32 = 20;

/// Which nodes a road can lead to.
pub struct Reach {
    reached: Sparse<bool>,
    /// A road there has failed: so often the node is passed over.
    penalty: Sparse<u8>,
    todo: Vec<Pt>,
}

impl Reach {
    pub fn new(places: usize) -> Self {
        Self { reached: Sparse::new(places), penalty: Sparse::new(places), todo: Vec::new() }
    }

    pub fn is_reached(&self, v: View, p: Pt) -> bool {
        self.reached.get(v.size().index(p))
    }

    /// A road to this place turned out to be impossible.
    pub fn failed(&mut self, v: View, p: Pt) {
        const TIMES: u8 = 20;
        let i = v.size().index(p);
        self.reached.set(i, false);
        self.penalty.set(i, TIMES);
    }

    /// Looks again at everything around a place. Answers how many nodes that were.
    pub fn update(&mut self, v: View, center: Pt, radius: u32) -> usize {
        let (state, size) = (v.state(), v.size());
        self.todo.clear();
        for p in size.around(center, radius) {
            let flag = v.own_flag(p).is_some();
            self.reached.set(size.index(p), flag);
            if flag {
                self.todo.push(p);
            }
        }
        let mut next = 0;
        while let Some(&here) = self.todo.get(next) {
            next += 1;
            for p in size.neighbours(here) {
                let i = size.index(p);
                if self.reached.get(i)
                    || !state.world.inside_territory(p, Some(v.me() + 1))
                    || !state.road_possible(p, false)
                {
                    continue;
                }
                let penalty = self.penalty.get(i);
                if penalty == 0 {
                    self.reached.set(i, true);
                    self.todo.push(p);
                } else {
                    self.penalty.set(i, penalty - 1);
                }
            }
        }
        size.count().min(3 * (radius * radius) as usize) + next * 6
    }
}

/// The usual [`Style::place`](super::Style::place).
pub fn place(mind: &mut Mind, v: View, typ: BuildingType, around: Pt) -> Option<Pt> {
    use BuildingType as B;
    match typ {
        B::Woodcutter => mind.best_place(v, typ, Worth::Wood, around, 20),
        B::Forester => {
            // Not two next to each other, and with room for trees.
            let is_field = |p| v.stands(p) == Stands::Nothing && worth(v, Worth::Fields, p) > 0 && !v.state().world.on_road(p);
            if v.own_near(typ, around, 11) || percent_near(v.size(), around, 7, is_field) <= 15 {
                return None;
            }
            mind.best_place(v, typ, Worth::Wood, around, 0)
        }
        B::Hunter => {
            let enough = 2 << mind.counts.all(typ).min(10);
            if v.own_near(typ, around, 14) || !mind.has_game(v, around, enough) {
                return None;
            }
            mind.any_place(v, typ, around)
        }
        B::Quarry => {
            let minimum = (1 + 10 * mind.counts.all(typ) as i32).min(40);
            let found = mind.best_place(v, typ, Worth::Stones, around, minimum)?;
            mind.check(v, Worth::Stones, found, |mind| mind.walks_to_stones(v, found))
        }
        B::Fishery => {
            let found = mind.best_place(v, typ, Worth::Fish, around, 1)?;
            mind.check(v, Worth::Fish, found, |mind| mind.walks_to_fish(v, found))
        }
        B::Barracks | B::Guardhouse | B::Watchtower | B::Fortress => mind.best_place(v, typ, Worth::Frontier, around, 1),
        B::GoldMine => mind.best_place(v, typ, Worth::Gold, around, 1),
        B::CoalMine => mind.best_place(v, typ, Worth::Coal, around, 1),
        B::IronMine => mind.best_place(v, typ, Worth::Iron, around, 1),
        B::GraniteMine => mind.best_place(v, typ, Worth::Granite, around, 1),
        B::Farm | B::Vineyard => mind.best_place(v, typ, Worth::Fields, around, 85),
        B::Storehouse => {
            let other = |id: &wusel_s2::ObjId| v.distance(v.state().pos(*id), around) < 15;
            let site = |id: &wusel_s2::ObjId| v.state().site(*id).typ.is_warehouse() && other(id);
            if v.own().warehouses.iter().any(other) || v.own().sites.iter().any(site) {
                return None;
            }
            mind.any_place(v, typ, around)
        }
        B::HarborBuilding => mind.any_place(v, typ, around).filter(|&p| mind.is_useful_harbor(v, p)),
        B::Shipyard => mind.any_place(v, typ, around).filter(|&p| mind.is_good_for_ships(v, p)),
        B::Catapult => mind.any_place(v, typ, around).filter(|&p| !v.own_near(typ, p, 7)),
        _ => mind.any_place(v, typ, around),
    }
}

impl Mind {
    /// Does the node suit a building, apart from what is around?
    pub fn is_free(&self, v: View, p: Pt, needs: Quality) -> bool {
        v.is_own(p)
            && self.reach.is_reached(v, p)
            && self.farmed.get(v.size().index(p)) == 0
            && v.quality(p).fits(needs)
            // Room for a harbour is rare.
            && (needs == Quality::Harbor || !self.is_harbor_place_near(v, p, 2, true))
    }

    /// Ratings of this kind around a place, up to date.
    pub fn rate(&mut self, v: View, by: Worth, around: Pt, radius: u32) {
        let ratings = &mut self.ratings[by as usize];
        if ratings.update_if_older(v.size(), around, radius, (v.now(), FRESH), |p| worth(v, by, p)) {
            self.budget.spend(3 * (radius + by.radius()).pow(2) as usize);
        }
    }

    pub fn rating(&self, v: View, by: Worth, p: Pt) -> i32 {
        self.ratings[by as usize].at(v.size(), p)
    }

    /// The best place around another one.
    pub fn best_place(&mut self, v: View, typ: BuildingType, by: Worth, around: Pt, minimum: i32) -> Option<Pt> {
        self.rate(v, by, around, SEARCH);
        self.budget.spend(400);
        let needs = v.needs(typ);
        let fits = |p| {
            self.is_free(v, p, needs)
                && !(by == Worth::Fish && v.own_near(BuildingType::Fishery, p, 5))
                && !(by == Worth::Frontier && v.state().world.on_road(v.size().neighbour(p, Dir::SE)))
        };
        best_near(v.size(), around, SEARCH, minimum, |p| self.rating(v, by, p), fits).map(|(p, _)| p)
    }

    /// The nearest place that is large enough.
    pub fn any_place(&mut self, v: View, typ: BuildingType, around: Pt) -> Option<Pt> {
        self.budget.spend(400);
        let needs = v.needs(typ);
        first_near(v.size(), around, SEARCH, |p| p != around && self.is_free(v, p, needs))
    }

    /// Avoids a place for ever if it does not pass.
    fn check(&mut self, v: View, by: Worth, p: Pt, passes: impl FnOnce(&mut Self) -> bool) -> Option<Pt> {
        if passes(self) {
            return Some(p);
        }
        self.ratings[by as usize].avoid(v.size(), p);
        None
    }

    /// Can somebody walk from here to a place that is right?
    fn walks_to(&mut self, v: View, from: Pt, steps: u32, radius: u32, is_right: impl FnMut(Pt) -> bool) -> bool {
        let found = self.walks.spread(v, from, steps, radius, is_right);
        self.budget.spend(std::mem::take(&mut self.walks.looked_at));
        found
    }

    fn walks_to_stones(&mut self, v: View, from: Pt) -> bool {
        self.walks_to(v, from, 20, 8, |p| v.stands(p) == Stands::Granite)
    }

    fn walks_to_fish(&mut self, v: View, from: Pt) -> bool {
        // Somewhere at the shore next to the fish.
        let has_fish = |p: Pt| v.distance(from, p) <= 5 && v.resource(p).has(ResourceKind::Fish);
        self.walks_to(v, from, 10, 6, |p| {
            v.state().world.reachable(p) && v.size().neighbours(p).into_iter().any(has_fish)
        })
    }

    /// Are there at least so many animals that a hunter could get?
    fn has_game(&mut self, v: View, around: Pt, enough: usize) -> bool {
        const FAR: u32 = 50;
        /// A little farther for the way around a lake.
        const DETOUR: u32 = 6;
        self.budget.spend(1100);
        let hunting = v.state().numbers().house(BuildingType::Hunter).radius;
        let mut game: Vec<Pt> = v.game_near(around, hunting).collect();
        if game.len() < enough {
            return false;
        }
        let spare = game.len() - enough;
        self.walks_to(v, around, FAR, hunting + DETOUR, |p| {
            game.retain(|&animal| animal != p);
            game.len() <= spare
        })
    }

    pub fn update_reach(&mut self, v: View, around: Pt, radius: u32) {
        let looked_at = self.reach.update(v, around, radius);
        self.budget.spend(looked_at);
    }

    /// A farm (or charburner) needs the land around for itself, or no longer.
    pub(crate) fn set_farmed(&mut self, v: View, farm: Pt, on: bool) {
        // The fields, and a ring around them.
        let fields = v.state().numbers().house(BuildingType::Farm).radius + 1;
        for p in Grid::disc(self.size, farm, fields) {
            let i = self.size.index(p);
            let count = self.farmed.get(i);
            self.farmed.set(i, if on { count.saturating_add(1) } else { count.saturating_sub(1) });
        }
    }

    /// Is there hardly any room for buildings around? Then the place may be a passage, and a
    /// large building is worth it.
    pub(crate) fn is_narrow(&mut self, v: View, around: Pt) -> bool {
        const RADIUS: u32 = 6;
        // 127 nodes, and 38 of them are enough.
        const ENOUGH: usize = 38;
        self.budget.spend(300);
        let has_room = |&p: &Pt| {
            let stands = v.state().object_at(p).filter(|_| v.sees(p)).and_then(|id| v.state().obj(id)).map(|o| &o.kind);
            matches!(stands, Some(Kind::Building(_) | Kind::Site(_) | Kind::Extension(_) | Kind::Fire(_) | Kind::Pile(_)))
                || (v.state().blocking(p) == Blocking::None && v.state().calc_quality(p) >= Quality::Hut)
        };
        Grid::disc(v.size(), around, RADIUS).filter(has_room).take(ENOUGH).count() < ENOUGH
    }

    // Harbours

    /// Places for harbours from which a ship could get to another one, as far as the player
    /// has seen them.
    pub fn harbor_places(&self, v: View) -> impl Iterator<Item = Pt> {
        let harbors = &v.state().world.seas.harbors;
        harbors.iter().filter(|h| h.routes.iter().any(|r| !r.is_empty())).map(|h| h.pos).filter(move |&p| v.has_seen(p))
    }

    /// Seas with at least two harbours.
    pub(crate) fn seas_with_harbors(&self, v: View) -> usize {
        let harbors = &v.state().world.seas.harbors;
        let mut seas: Vec<u16> = harbors
            .iter()
            .filter(|h| v.has_seen(h.pos))
            .flat_map(|h| h.routes.iter().flatten().map(|route| route.sea))
            .collect();
        seas.sort_unstable();
        seas.dedup();
        seas.len()
    }

    /// `free`: only those where no harbour stands yet.
    pub fn is_harbor_place_near(&self, v: View, p: Pt, distance: u32, free: bool) -> bool {
        self.harbor_places(v).any(|h| {
            v.distance(p, h) <= distance && !(free && v.own_building(h) == Some(BuildingType::HarborBuilding))
        })
    }

    fn is_useful_harbor(&self, v: View, p: Pt) -> bool {
        self.harbor_places(v).any(|h| h == p)
    }

    pub(crate) fn is_good_for_ships(&self, v: View, p: Pt) -> bool {
        self.is_harbor_place_near(v, p, 7, false) && !v.own_near(BuildingType::Shipyard, p, 19)
    }

    /// There is nothing left for a building here.
    pub(crate) fn learn_exhausted(&mut self, v: View, p: Pt, typ: BuildingType) {
        use BuildingType as B;
        let ore = match typ {
            B::Fishery => {
                self.ratings[Worth::Fish as usize].avoid(v.size(), p);
                self.lessons.push(Lesson::FishedOut(p));
                return;
            }
            B::GoldMine => ResourceKind::Gold,
            B::IronMine => ResourceKind::Iron,
            B::CoalMine => ResourceKind::Coal,
            B::GraniteMine => ResourceKind::Granite,
            _ => return,
        };
        self.lessons.push(Lesson::MinedOut(p, ore));
    }
}
