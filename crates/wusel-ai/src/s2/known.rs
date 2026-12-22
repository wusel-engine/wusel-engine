// SPDX-License-Identifier: GPL-3.0-or-later

//! What a player who does not see everything has found out about the ground.

use std::collections::{BTreeMap, BTreeSet};
use wusel_s2::State;
use wusel_s2::geometry::{Pt, Size};
use wusel_s2::ground::{Resource, ResourceKind};
use wusel_s2::object::Kind;

/// Signs of geologists last some minutes only; this remembers them. It also remembers where
/// a fisher has found nothing any more.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Known {
    ore: BTreeMap<u32, Resource>,
    fished_out: BTreeSet<u32>,
    /// Where [`Known::look`] goes on.
    next: usize,
}

/// How far a fisher goes.
const FISHING: u32 = 7;

impl Known {
    /// Looks for signs, at a few places of the map each time.
    pub fn look(&mut self, state: &State, me: u8, places: usize) {
        let size = state.world.size();
        for _ in 0..places.min(size.count()) {
            let p = size.point(self.next);
            if let Some(Kind::Sign(_, found)) = state.object_at(p).and_then(|id| state.obj(id)).map(|o| &o.kind)
                && state.sees(p, me)
            {
                self.ore.insert(self.next as u32, *found);
            }
            self.next = (self.next + 1) % size.count();
        }
    }

    pub fn ore(&self, size: Size, p: Pt) -> Option<Resource> {
        self.ore.get(&(size.index(p) as u32)).copied()
    }

    pub fn is_fished_out(&self, size: Size, p: Pt) -> bool {
        self.fished_out.contains(&(size.index(p) as u32))
    }

    /// A fishery at this place has nothing left.
    pub fn fished_out(&mut self, size: Size, fishery: Pt) {
        self.fished_out.extend(size.around(fishery, FISHING).map(|p| size.index(p) as u32));
    }

    /// A mine at this place has nothing left of this.
    pub fn mined_out(&mut self, size: Size, mine: Pt, kind: ResourceKind) {
        for p in std::iter::once(mine).chain(size.around(mine, 2)) {
            if let Some(ore) = self.ore.get_mut(&(size.index(p) as u32))
                && ore.kind == kind
            {
                *ore = Resource::NOTHING;
            }
        }
    }

    /// Everything as numbers, for a savegame: node, kind and amount; node.
    pub fn to_numbers(&self) -> (Vec<(u32, ResourceKind, u8)>, Vec<u32>) {
        let ore = self.ore.iter().map(|(&at, ore)| (at, ore.kind, ore.amount)).collect();
        (ore, self.fished_out.iter().copied().collect())
    }

    /// What is not on the map is left out.
    pub fn from_numbers(size: Size, ore: &[(u32, ResourceKind, u8)], fished_out: &[u32]) -> Self {
        let on_map = |at: u32| (at as usize) < size.count();
        Self {
            ore: ore.iter().filter(|o| on_map(o.0)).map(|&(at, kind, n)| (at, Resource::new(kind, n))).collect(),
            fished_out: fished_out.iter().copied().filter(|&at| on_map(at)).collect(),
            next: 0,
        }
    }
}
