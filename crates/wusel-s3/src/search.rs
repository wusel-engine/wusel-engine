// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Looking for a place to do something.

use crate::arena::MovableId;
use crate::geo::{Dir, Pos, rings, search_ring};
use crate::ground::{Crop, Standing};
use crate::kinds::{BuildingKind, Landscape, SoldierClass};
use crate::magic::{Influence, Spell};
use crate::movable::Movable;
use crate::path::{self, Path, Walker, sine};
use crate::read::Reader;
use crate::state::World;
use serde::{Deserialize, Serialize};

/// What somebody is looking for. The place found is where they stand, which
/// is not always where the thing is: see [`Goal::thing`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Goal {
    /// Ground to plant something.
    Plant(Crop),
    /// Something ripe, or a tree or stone.
    Harvest(Crop),
    River,
    /// A shore.
    Shore,
    /// A place the walker may stand on, with nobody there.
    FreePlace,
    /// The same, and nothing in the way of builders.
    OpenPlace,
    /// A place for a geologist's sign.
    Sign,
    /// Land of others that no tower holds.
    ForeignLand,
    /// A soldier of the own player.
    Soldier(SoldierClass),
    /// Somebody of another team.
    Enemy,
    /// Goods a thief can take.
    ForeignGood,
}

impl Goal {
    /// What the worker of a building looks for around it. Fields, vines and the
    /// like stand for harvests to come. `None`: the work is in the house.
    pub fn of(kind: BuildingKind) -> Option<Goal> {
        Some(match kind {
            BuildingKind::Lumberjack => Goal::Harvest(Crop::Tree),
            BuildingKind::Stonecutter => Goal::Harvest(Crop::Stone),
            BuildingKind::Fisher => Goal::Shore,
            BuildingKind::Waterworks => Goal::River,
            BuildingKind::Farm => Goal::Plant(Crop::Corn),
            BuildingKind::Winegrower => Goal::Plant(Crop::Wine),
            BuildingKind::RiceFarm => Goal::Plant(Crop::Rice),
            BuildingKind::Beekeeping => Goal::Plant(Crop::Hive),
            BuildingKind::AgaveFarm => Goal::Plant(Crop::Agave),
            BuildingKind::SunflowerFarm => Goal::Plant(Crop::Sunflower),
            BuildingKind::Forester => Goal::Plant(Crop::Tree),
            _ => return None,
        })
    }

    /// Where the thing is when the worker stands at `p`.
    pub fn thing(self, p: Pos) -> Pos {
        match self {
            Goal::Plant(Crop::Tree) => p.plus((0, 1)),
            Goal::Harvest(Crop::Tree) => p.plus((-1, -1)),
            Goal::Harvest(Crop::Stone) => p.plus((-1, 1)),
            _ => p,
        }
    }
}

/// Tries of a search in an area.
const TRIES: u32 = 100;

impl<'a> Reader<'a> {
    fn owns(self, player: u8, p: Pos) -> bool {
        self.g.owner(p) == Some(player)
    }

    /// Whether the place `p` is what `who` is looking for.
    pub fn fits(self, goal: Goal, p: Pos, who: Walker) -> bool {
        if !self.g.inside(p) {
            return false;
        }
        let thing = goal.thing(p);
        let mine = |p: Pos| self.owns(who.player, p);
        let unmarked = || !self.g.is_marked(p);
        match goal {
            Goal::Plant(Crop::Tree) => {
                self.g.inside(thing)
                    && self.g.can_plant(thing, Crop::Tree)
                    && !thing.neighbours().any(|n| self.g.is_protected(n))
                    && mine(thing)
                    && unmarked()
            }
            Goal::Harvest(Crop::Tree) => self.g.can_harvest(thing, Crop::Tree) && mine(thing) && unmarked(),
            Goal::Plant(crop) => unmarked() && mine(p) && self.g.can_plant(p, crop),
            Goal::Harvest(crop) => self.g.can_harvest(thing, crop) && mine(p) && unmarked(),
            Goal::River => self.g.landscape(p).is_river() && mine(p) && unmarked(),
            Goal::Shore => {
                mine(p) && p.neighbours().any(|n| self.g.inside(n) && self.g.landscape(n) == Landscape::Water1)
            }
            Goal::FreePlace => !who.is_blocked(self.g, p) && self.g.standing(p) == Standing::Nobody,
            Goal::OpenPlace => {
                !self.g.is_protected(p)
                    && !self.g.is_blocked(p)
                    && (!who.own_ground || mine(p))
                    && self.g.standing(p) == Standing::Nobody
            }
            Goal::Sign => self.can_sign(p),
            Goal::ForeignLand => {
                let same_team = |owner: u8| self.same_team(owner, who.player);
                self.building_at(p).is_none()
                    && !self.g.owner(p).is_some_and(same_team)
                    && !self.spared(who.player, p)
                    && !self.beyond_axis(who.player, p)
                    && self.tile(p).is_some_and(|t| !self.s.economy.is_guarded(t))
            }
            Goal::Soldier(class) => self
                .movable_at(p)
                .is_some_and(|m| m.player == who.player && m.kind.soldier_class() == Some(class)),
            Goal::Enemy => self.movable_at(p).is_some_and(|m| self.at_war(m.player, who.player)),
            Goal::ForeignGood => self.can_steal(p, who.player),
        }
    }
}

impl World<'_> {
    /// Does what the worker came for: plants, cuts, puts a sign.
    pub(crate) fn fulfil(&mut self, goal: Goal, p: Pos, who: Walker) -> bool {
        if !self.fits(goal, p, who) {
            return false;
        }
        match goal {
            Goal::Plant(crop) => {
                let is_quick = |m: &Movable| m.influences.has(Influence::GreenThumb, self.s.now);
                let quick = self.s.numbers.spell(Spell::GreenThumb).percent;
                let time = if self.movable_at(who.pos).is_some_and(is_quick) { quick } else { 100 };
                self.g.plant(goal.thing(p), crop, (self.s.numbers.growth(crop) * time / 100).max(1))
            }
            Goal::Harvest(crop) => self.g.harvest(goal.thing(p), crop),
            Goal::Sign => {
                self.put_sign(p);
                true
            }
            _ => false,
        }
    }

    pub(crate) fn find_path(&mut self, who: Walker, from: Pos, to: Pos) -> Option<Path> {
        path::with_finder(|f| f.find(&*self.g, who, from, to))
    }

    /// The same, but gives up after `most` tiles.
    pub(crate) fn find_path_within(&mut self, who: Walker, from: Pos, to: Pos, most: u32) -> Option<Path> {
        path::with_finder(|f| f.find_within(&*self.g, who, from, to, most))
    }

    /// The way to the nearest place that fits, closer than `radius` to
    /// `center`.
    pub(crate) fn search_near(&mut self, who: Walker, center: Pos, radius: i32, goal: Goal) -> Option<Path> {
        if !self.g.inside(center) {
            return None;
        }
        let places = std::iter::once(center).chain((1..radius).flat_map(|r| search_ring(center, r)));
        for p in places {
            if !self.fits(goal, p, who) {
                continue;
            }
            if p == who.pos {
                return Some(Path::new(Vec::new()));
            }
            if let Some(path) = self.find_path(who, who.pos, p) {
                return Some(path);
            }
        }
        None
    }

    /// The way to any place that fits, more likely one close to `center`.
    pub(crate) fn search_around(&mut self, who: Walker, center: Pos, radius: i32, goal: Goal) -> Option<Path> {
        let to = (0..TRIES).find_map(|_| {
            let p = center.plus(self.random_offset(radius));
            (self.g.inside(p) && !who.is_blocked(&*self.g, p) && self.fits(goal, p, who)).then_some(p)
        })?;
        self.find_path(who, who.pos, to)
    }

    /// Any direction; the distance is radius × u⁴ with an even u.
    fn random_offset(&mut self, radius: i32) -> (i32, i32) {
        let angle = self.s.rng.below(65536);
        let u = self.s.rng.below(4096) as i64;
        // u² and u⁴ with 12 binary places, 4 more for the radius
        let square = u * u >> 12;
        let distance = (square * square >> 12) * radius as i64;
        let part = |sine: i64| ((sine * distance) / (4096 * 4096)) as i32;
        (part(sine(angle.wrapping_add(16384))), part(sine(angle)))
    }

    /// The direction in which the river or the water is.
    pub(crate) fn direction_of(&self, goal: Goal, p: Pos) -> Option<Dir> {
        Dir::ALL.into_iter().find(|&d| {
            let n = p.step(d);
            let l = self.g.landscape(n);
            self.g.inside(n)
                && match goal {
                    Goal::Shore => l.is_water(),
                    Goal::River => l.is_river(),
                    _ => false,
                }
        })
    }

    /// The direction away from others nearby, if one of them stands right beside this place: in
    /// the running original nobody moves any more who has two steps to everybody else.
    pub(crate) fn away_from_crowd(&self, p: Pos) -> Option<(i32, i32)> {
        const RADIUS: i32 = 2;
        rings(p, 1, 1).find(|&q| !self.g.inside(q) || self.g.standing(q) != Standing::Nobody)?;
        let (mut x, mut y) = (0, 0);
        for q in rings(p, 1, RADIUS) {
            let radius = p.distance(q);
            let weight = if !self.g.inside(q) {
                if radius == 1 { 6 } else { 2 }
            } else if self.g.standing(q) != Standing::Nobody {
                RADIUS - radius + 1
            } else {
                continue;
            };
            x += (p.x as i32 - q.x as i32) * weight;
            y += (p.y as i32 - q.y as i32) * weight;
        }
        Some((x, y))
    }

    /// The movable's way to the nearest place that fits is planned; false when
    /// there is none.
    pub(crate) fn plan_near(&mut self, id: MovableId, center: Pos, radius: i32, goal: Goal) -> bool {
        let Some(who) = self.s.movables.get(id).map(|m| m.walker()) else { return false };
        let path = self.search_near(who, center, radius, goal);
        self.plan(id, path)
    }

    pub(crate) fn plan_around(&mut self, id: MovableId, center: Pos, radius: i32, goal: Goal) -> bool {
        let Some(who) = self.s.movables.get(id).map(|m| m.walker()) else { return false };
        let path = self.search_around(who, center, radius, goal);
        self.plan(id, path)
    }

    fn plan(&mut self, id: MovableId, path: Option<Path>) -> bool {
        let found = path.is_some();
        if let Some(m) = self.s.movables.get_mut(id) {
            m.path = path;
        }
        found
    }

    #[cfg(test)]
    pub(crate) fn random_places(&mut self, radius: i32, count: usize) -> Vec<Pos> {
        (0..count).map(|_| Pos::default().plus(self.random_offset(radius))).collect()
    }
}
