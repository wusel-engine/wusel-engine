// SPDX-License-Identifier: GPL-3.0-or-later

//! Looking at a game without changing it, for interfaces and computer players.
//!
//! [`Reader`] has all questions the rules ask, too: whether a building fits
//! somewhere, who stands at a place, what lies there. They are written once, next
//! to the rules they belong to, and [`World`] passes them on. What only the
//! outside wants to know is in here.

use crate::arena::{BuildingId, MovableId, PartitionId};
use crate::building::Building;
use crate::building::dock::Dock;
use crate::building::status::Idle;
use crate::building::tower::Garrison;
use crate::data;
use crate::economy::Partition;
use crate::fog::View;
use crate::geo::{Pos, rings};
use crate::goals::Goal as Aim;
use crate::ground::Ground;
use crate::kinds::{Arm, BuildingKind, Good, MovableKind, SoldierClass};
use crate::magic::Spell;
use crate::movable::{Job, Movable, soldier, units};
use crate::history::Sample;
use crate::objects::Object;
use crate::rows::Rows;
use crate::path::Walker;
use crate::search::Goal;
use crate::state::{State, World};

/// A game to look at. All questions about it that change nothing are methods
/// of this; the rules themselves ask them with [`World::read`].
#[derive(Clone, Copy)]
pub struct Reader<'a> {
    pub s: &'a State,
    pub g: &'a dyn Ground,
}

impl State {
    /// The questions about the game on its own land, for those who only look:
    /// interfaces and computer players. `None` on a shared land.
    pub fn read(&self) -> Option<Reader<'_>> {
        Some(self.read_on(self.land()?))
    }

    /// The same on a shared land.
    pub fn read_on<'a>(&'a self, g: &'a dyn Ground) -> Reader<'a> {
        Reader { s: self, g }
    }
}

/// A place for a building, and what speaks for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Site {
    pub at: Pos,
    /// How much there is to dig: 0 to 127.
    pub effort: u8,
    /// Places around where the worker would find something to do now. See
    /// [`Goal::of`]; always 0 for those who work in the house.
    pub work_places: u32,
    /// Units of ore, coal and so on below a mine.
    pub resources: u32,
}

/// For computer players, and for hints to human ones. None of this looks at the
/// fog: whoever wants to play fair asks [`Reader::view`], too.
impl<'a> Reader<'a> {
    /// What a place is worth for a building. `None`: impossible here.
    pub fn site(self, player: u8, kind: BuildingKind, at: Pos) -> Option<Site> {
        let effort = self.site_effort(player, kind, at)?;
        let people = self.s.players.get(player as usize)?.people;
        let data = data::building(people, kind)?;
        let resources = kind.mined().map_or(0, |(resource, _)| {
            let below = data.blocked_at(at).map(|p| self.g.resource(p));
            below.filter(|r| r.0 == resource).map(|r| r.1 as u32).sum()
        });
        let work_places = Goal::of(kind).map_or(0, |goal| {
            let who = Walker { pos: at.plus(data.door), player, own_ground: true, ship: false, large: false };
            let around = rings(at.plus(data.work_center), 0, self.s.numbers.house_of(people, kind).radius - 1);
            around.filter(|&p| self.fits(goal, p, who)).count() as u32
        });
        Some(Site { at, effort, work_places, resources })
    }

    /// All places up to `radius` around `from` where the player can build,
    /// the nearest first. There may be thousands, and rating them takes time:
    /// take only as many as you need, or only every third with `step_by`.
    pub fn sites(self, player: u8, kind: BuildingKind, from: Pos, radius: i32) -> impl Iterator<Item = Site> + use<'a> {
        rings(from, 0, radius).filter_map(move |p| self.site(player, kind, p))
    }

    /// The separate parts of a player's land. Goods and carriers stay in theirs.
    pub fn partitions_of(self, player: u8) -> impl Iterator<Item = (PartitionId, &'a Partition)> + use<'a> {
        let e = &self.s.economy;
        // what nobody can walk on is no part of its own
        let ids = e.partitions.ids::<PartitionId>().into_iter().filter(|id| !e.outside.contains(id));
        ids.filter_map(|id| Some((id, e.partitions.get(id)?))).filter(move |(_, p)| p.player == Some(player))
    }

    /// Carriers without work on all of the player's land.
    pub fn idle_bearers(self, player: u8) -> usize {
        self.partitions_of(player).map(|(_, p)| p.idle_bearers()).sum()
    }

    /// Soldiers who can take an order and have none, nor anybody to fight.
    pub fn idle_soldiers(self, player: u8) -> impl Iterator<Item = &'a Movable> + use<'a> {
        let is_idle = move |m: &&Movable| {
            let fights = matches!(&m.job, Job::Unit(u) if u.soldier.enemy.is_some());
            m.player == player && soldier::is_free(self.s, m.id) && !fights && !units::has_order(m)
        };
        self.s.movables.iter().filter(is_idle)
    }

    /// Somebody who can be sent about stands around.
    pub fn is_idle(self, unit: MovableId) -> bool {
        self.s.movables.get(unit).is_some_and(|m| {
            let fights = matches!(&m.job, Job::Unit(u) if u.soldier.enemy.is_some());
            m.kind.is_controllable() && !units::has_order(m) && !fights && (!m.kind.is_soldier() || soldier::is_free(self.s, unit))
        })
    }

    /// Soldiers of other teams who are not in a tower.
    pub fn enemy_soldiers(self, player: u8) -> impl Iterator<Item = &'a Movable> + use<'a> {
        let is_enemy = move |m: &&Movable| m.kind.is_soldier() && !self.same_team(m.player, player);
        self.s.movables.iter().filter(is_enemy).filter(move |m| self.is_target(m))
    }

    /// Those of them who are close to a place.
    pub fn enemies_near(self, player: u8, p: Pos, radius: i32) -> impl Iterator<Item = &'a Movable> + use<'a> {
        self.enemy_soldiers(player).filter(move |m| m.pos.distance(p) <= radius)
    }

    /// Those of them who are on the player's land.
    pub fn invaders(self, player: u8) -> impl Iterator<Item = &'a Movable> + use<'a> {
        self.enemy_soldiers(player).filter(move |m| self.g.owner(m.pos) == Some(player))
    }

    /// Finished towers and castles of other teams, the nearest to `from` first.
    /// Soldiers are sent to the door.
    pub fn enemy_towers(self, player: u8, from: Pos) -> Vec<&'a Building> {
        let is_tower = |b: &&Building| b.kind.is_military() && b.is_finished() && !self.same_team(b.player, player);
        let mut towers: Vec<&Building> = self.s.buildings.iter().filter(is_tower).collect();
        towers.sort_by_key(|b| (from.distance(b.door()), b.id));
        towers
    }
}

impl World<'_> {
    pub fn read(&self) -> Reader<'_> {
        Reader { s: self.s, g: self.g }
    }
}

/// The rules ask these so often that they have them, too.
macro_rules! ask_reader {
    ($($name:ident($($arg:ident: $type:ty),*) -> $result:ty;)*) => {
        impl World<'_> {
            $(pub fn $name(&self, $($arg: $type),*) -> $result {
                self.read().$name($($arg),*)
            })*
        }
    };
}

ask_reader! {
    tile(p: Pos) -> Option<usize>;
    place(tile: usize) -> Pos;
    building_at(p: Pos) -> Option<BuildingId>;
    movable_at(p: Pos) -> Option<&Movable>;
    owner(p: Pos) -> Option<u8>;
    same_team(a: u8, b: u8) -> bool;
    at_war(a: u8, b: u8) -> bool;
    spared(player: u8, p: Pos) -> bool;
    beyond_axis(player: u8, p: Pos) -> bool;
    breaks_peace(player: u8, spell: Spell, at: Pos) -> bool;
    may_board(player: u8, owner: u8) -> bool;
    offers_alliance(player: u8, to: u8) -> bool;
    partition_at(p: Pos) -> PartitionId;
    partition(id: PartitionId) -> Option<&Partition>;
    goods_offered(home: PartitionId, good: Good) -> u32;
    objects_at(p: Pos) -> impl Iterator<Item = &Object>;
    can_sign(p: Pos) -> bool;
    stacks_at(p: Pos) -> impl Iterator<Item = (Good, u8)>;
    stack_size(p: Pos, good: Good) -> u8;
    has_good(p: Pos, good: Good) -> bool;
    has_room(p: Pos) -> bool;
    can_build(player: u8, kind: BuildingKind, pos: Pos) -> bool;
    site_effort(player: u8, kind: BuildingKind, pos: Pos) -> Option<u8>;
    nearest_site(player: u8, kind: BuildingKind, p: Pos) -> Option<Pos>;
    dock_site(building: BuildingId, p: Pos) -> Option<Dock>;
    ferry_near(player: u8, p: Pos) -> Option<MovableId>;
    why_idle(id: BuildingId) -> Option<Idle>;
    garrison(id: BuildingId, class: SoldierClass) -> Garrison;
    soldiers_near(id: BuildingId, arm: Arm) -> usize;
    fits(goal: Goal, p: Pos, who: Walker) -> bool;
    is_work_place(building: BuildingId, goal: Goal, p: Pos) -> bool;
    can_steal(p: Pos, player: u8) -> bool;
    view(player: u8, p: Pos) -> View;
    view_changed(player: u8) -> &Rows;
    sample(player: u8) -> Sample;
    is_target(m: &Movable) -> bool;
    combat_strength(player: u8, on_own_land: bool) -> i32;
    hit_strength(m: &Movable) -> i32;
    blow(m: &Movable) -> (i32, i32);
    count_buildings(player: u8, kind: BuildingKind) -> usize;
    count_movables(player: u8, kind: MovableKind) -> usize;
    goals() -> Vec<Aim>;
    goods_stored(player: u8, good: Good) -> u32;
    is_over() -> bool;
}
