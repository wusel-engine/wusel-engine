// SPDX-License-Identifier: GPL-3.0-or-later

//! What somebody has selected: one of the own buildings, or own units of one
//! class, and their nine groups. The rules know nothing about it.

use wusel_s3::state::State;
use wusel_s3::arena::{BuildingId, MovableId};
use wusel_s3::geo::Pos;
use wusel_s3::kinds::MovableKind;

pub const GROUPS: usize = 9;

/// Units that are selected together; of several in a frame the last class
/// counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Class {
    Priests,
    Specialists,
    Machines,
    Soldiers,
    Ships,
}

impl Class {
    /// Nothing: the player cannot order them about.
    pub fn of(kind: MovableKind) -> Option<Self> {
        Some(match kind {
            MovableKind::Mage => Self::Priests,
            _ if kind.is_soldier() => Self::Soldiers,
            _ if kind.is_machine() => Self::Machines,
            _ if kind.is_specialist() => Self::Specialists,
            _ if kind.is_ship() => Self::Ships,
            _ => return None,
        })
    }
}

/// Kinds a click with "all of this kind" takes together: soldiers of an arm
/// whatever their level.
fn is_alike(a: MovableKind, b: MovableKind) -> bool {
    a == b || a.arm().is_some() && a.arm() == b.arm()
}

#[derive(Clone, Debug, Default)]
pub struct Selection {
    building: Option<BuildingId>,
    /// In the order of their numbers.
    movables: Vec<MovableId>,
    /// Changes whenever something else is selected.
    number: u32,
    groups: [Vec<MovableId>; GROUPS],
}

impl Selection {
    pub fn number(&self) -> u32 {
        self.number
    }

    pub fn building(&self) -> Option<BuildingId> {
        self.building
    }

    pub fn movables(&self) -> &[MovableId] {
        &self.movables
    }

    pub fn is_empty(&self) -> bool {
        self.building.is_none() && self.movables.is_empty()
    }

    pub fn has_building(&self, id: BuildingId) -> bool {
        self.building == Some(id)
    }

    pub fn has_movable(&self, id: MovableId) -> bool {
        self.movables.binary_search(&id).is_ok()
    }

    pub fn clear(&mut self) {
        if !self.is_empty() {
            self.number += 1;
        }
        (self.building, self.movables) = (None, Vec::new());
    }

    pub fn choose_building(&mut self, id: BuildingId) {
        if self.building != Some(id) {
            self.number += 1;
        }
        (self.building, self.movables) = (Some(id), Vec::new());
    }

    /// `add`: those who are selected stay so.
    pub fn choose(&mut self, state: &State, mut ids: Vec<MovableId>, add: bool) {
        if add {
            ids.extend(&self.movables);
        }
        let ids = best_class(state, ids);
        if ids != self.movables || self.building.is_some() {
            self.number += 1;
        }
        (self.building, self.movables) = (None, ids);
    }

    /// Whoever died or went away is forgotten; also buildings that were taken.
    pub fn refresh(&mut self, state: &State, player: Option<u8>) {
        let is_there = |id: &MovableId| {
            state.movables.get(*id).is_some_and(|m| Some(m.player) == player && Class::of(m.kind).is_some())
        };
        self.groups.iter_mut().for_each(|g| g.retain(is_there));
        let before = self.movables.len();
        // Nobody can be sent who is in a tower or on a ship.
        self.movables.retain(|id| {
            is_there(id) && state.movables.get(*id).is_some_and(|m| m.visible && m.aboard.is_none())
        });
        let gone = self.building.is_some_and(|id| state.buildings.get(id).is_none_or(|b| Some(b.player) != player));
        if gone {
            self.building = None;
        }
        // Not when some of many have died: their page stays open.
        if gone || before > 0 && self.movables.is_empty() {
            self.number += 1;
        }
    }

    /// Everything about another state is forgotten.
    pub fn reset(&mut self) {
        *self = Self { number: self.number + 1, ..Self::default() };
    }

    /// The selected ones become a group; `number` from 1.
    pub fn set_group(&mut self, number: u8) {
        if let Some(group) = self.groups.get_mut((number as usize).wrapping_sub(1)) {
            *group = self.movables.clone();
        }
    }

    pub fn group(&self, number: u8) -> &[MovableId] {
        self.groups.get((number as usize).wrapping_sub(1)).map_or(&[], |g| g)
    }

    /// Only the wounded ones stay selected, if there are any.
    pub fn choose_wounded(&mut self, state: &State) {
        let wounded = |id: &MovableId| state.movables.get(*id).is_some_and(|m| m.is_wounded(state.numbers()));
        let ids: Vec<MovableId> = self.movables.iter().copied().filter(wounded).collect();
        if !ids.is_empty() {
            self.choose(state, ids, false);
        }
    }
}

/// Sorted, without the dead and only the class that counts.
fn best_class(state: &State, mut ids: Vec<MovableId>) -> Vec<MovableId> {
    ids.sort();
    ids.dedup();
    let class = |id: &MovableId| state.movables.get(*id).and_then(|m| Class::of(m.kind));
    let best = ids.iter().filter_map(class).max();
    ids.retain(|id| best.is_some() && class(id) == best);
    ids
}

/// The player's units of the same kind as one of them, not farther from it
/// than `reach` points. `alike`: only such units, else everybody.
pub fn near(state: &State, player: u8, id: MovableId, reach: i32, alike: bool) -> Vec<MovableId> {
    let Some(first) = state.movables.get(id) else { return Vec::new() };
    let fits = |kind| if alike { is_alike(kind, first.kind) } else { Class::of(kind).is_some() };
    let all = state.movables.iter().filter(|m| m.player == player && m.visible && fits(m.kind));
    all.filter(|m| m.pos.distance(first.pos) <= reach).map(|m| m.id).collect()
}

/// The middle of some units, for going there.
pub fn middle(state: &State, ids: &[MovableId]) -> Option<Pos> {
    let (mut x, mut y, mut count) = (0, 0, 0);
    for m in ids.iter().filter_map(|&id| state.movables.get(id)) {
        let (mx, my) = m.pos.xy();
        (x, y, count) = (x + mx as i64, y + my as i64, count + 1);
    }
    (count > 0).then(|| Pos::new((x / count) as i32, (y / count) as i32))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trial;
    use wusel_s3::command::Command;
    use wusel_s3::kinds::People;
    use wusel_s3::state::Options;

    /// Two players, the first with two geologists.
    fn field() -> State {
        let mut state = trial::meadow((160, 96), &[People::Roman, People::Asian], Options::default());
        assert!(trial::train(&mut state, 0, MovableKind::Geologist, 2));
        state
    }

    fn all(state: &State, player: u8, wanted: impl Fn(MovableKind) -> bool) -> Vec<MovableId> {
        let mut ids: Vec<MovableId> =
            state.movables.iter().filter(|m| m.player == player && m.visible && wanted(m.kind)).map(|m| m.id).collect();
        ids.sort();
        ids
    }

    #[test]
    fn soldiers_come_before_others() {
        let state = field();
        let mut s = Selection::default();
        let soldiers = all(&state, 0, |k| k.is_soldier());
        s.choose(&state, all(&state, 0, |_| true), false);
        assert!(!soldiers.is_empty());
        assert_eq!(s.movables(), soldiers);
        s.choose(&state, all(&state, 0, |k| !k.is_soldier()), false);
        assert_eq!(s.movables(), all(&state, 0, |k| k == MovableKind::Geologist));
        let number = s.number();
        s.choose(&state, all(&state, 0, |k| k == MovableKind::Bearer), false);
        assert!(s.is_empty() && s.number() != number, "carriers cannot be selected");
    }

    #[test]
    fn groups_and_kinds() {
        let state = field();
        let mut s = Selection::default();
        let bowmen = all(&state, 0, |k| k == MovableKind::Bowman1);
        assert_eq!(near(&state, 0, bowmen[0], 100, true), bowmen);
        assert_eq!(near(&state, 0, bowmen[0], 100, false), all(&state, 0, |k| Class::of(k).is_some()));
        s.choose(&state, bowmen.clone(), false);
        s.set_group(3);
        s.set_group(0);
        s.clear();
        assert_eq!(s.group(3), bowmen);
        assert!(s.group(1).is_empty() && s.group(200).is_empty());
    }

    #[test]
    fn the_dead_are_forgotten() {
        let mut state = field();
        let mut s = Selection::default();
        let two = all(&state, 0, |k| k == MovableKind::Geologist);
        s.choose(&state, two.clone(), false);
        let number = s.number();
        let kill = |state: &mut State, id| {
            state.apply(0, &Command::DestroyMovables { movables: vec![id] }).unwrap();
            state.step();
        };
        kill(&mut state, two[0]);
        s.refresh(&state, Some(0));
        assert_eq!((s.movables(), s.number()), (&[two[1]][..], number));
        kill(&mut state, two[1]);
        s.refresh(&state, Some(0));
        assert!(s.is_empty() && s.number() != number);
    }
}
