// SPDX-License-Identifier: GPL-3.0-or-later

//! Looking at a game without changing it, for interfaces and computer players.
//!
//! [`Reader`] has all questions the rules ask, too: whether a building fits
//! somewhere, who stands at a place, what lies there. They are written once, next
//! to the rules they belong to, and [`World`] passes them on. What only the
//! outside wants to know is in here.

use crate::arena::{BuildingId, MovableId, PartitionId};
use crate::building::dock::Dock;
use crate::building::status::Idle;
use crate::building::tower::Garrison;
use crate::economy::Partition;
use crate::fog::View;
use crate::geo::Pos;
use crate::goals::Goal as Aim;
use crate::ground::Ground;
use crate::kinds::{Arm, BuildingKind, Good, MovableKind, SoldierClass};
use crate::movable::Movable;
use crate::objects::Object;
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
    is_target(m: &Movable) -> bool;
    combat_strength(player: u8, on_own_land: bool) -> i32;
    hit_strength(m: &Movable) -> i32;
    count_buildings(player: u8, kind: BuildingKind) -> usize;
    count_movables(player: u8, kind: MovableKind) -> usize;
    goals() -> Vec<Aim>;
    goods_stored(player: u8, good: Good) -> u32;
    is_over() -> bool;
}
