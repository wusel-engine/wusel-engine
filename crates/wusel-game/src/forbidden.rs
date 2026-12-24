// SPDX-License-Identifier: GPL-3.0-or-later

//! What a script does not let a player build and train (`wusel_match::script`). It is said
//! beforehand, so menus can show it and computer players keep to it.

use crate::game::Game;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Of one player.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Forbidden {
    pub houses: BTreeSet<u16>,
    /// Settler types.
    pub people: BTreeSet<u16>,
    /// Ships, war machines, carts.
    pub vehicles: BTreeSet<u8>,
}

fn put<T: Ord + Copy>(set: &mut BTreeSet<T>, things: &[T], on: bool) {
    for &t in things {
        if on {
            set.insert(t);
        } else {
            set.remove(&t);
        }
    }
}

impl Game {
    fn forbidden_of(&self, player: u8) -> Option<&Forbidden> {
        self.forbidden.get(usize::from(player).checked_sub(1)?)
    }

    pub fn is_forbidden_house(&self, player: u8, btype: u16) -> bool {
        self.forbidden_of(player).is_some_and(|f| f.houses.contains(&btype))
    }

    pub fn is_forbidden_unit(&self, player: u8, stype: u16) -> bool {
        self.forbidden_of(player).is_some_and(|f| f.people.contains(&stype))
    }

    pub fn is_forbidden_vehicle(&self, player: u8, vtype: u8) -> bool {
        self.forbidden_of(player).is_some_and(|f| f.vehicles.contains(&vtype))
    }

    /// `on`: from now on `player` may have none of these; otherwise they may again. What is there
    /// stays, also building sites.
    pub fn forbid(&mut self, player: u8, houses: &[u16], people: &[u16], vehicles: &[u8], on: bool) {
        let Some(at) = usize::from(player).checked_sub(1).filter(|&at| at < self.players.len()) else { return };
        if self.forbidden.len() <= at {
            self.forbidden.resize(self.players.len(), Forbidden::default());
        }
        let f = &mut self.forbidden[at];
        put(&mut f.houses, houses, on);
        put(&mut f.people, people, on);
        put(&mut f.vehicles, vehicles, on);
        if on && let Some(p) = self.mil.players.get_mut(at) {
            let tribe = self.players[at].tribe;
            for (slot, order) in p.recruit.iter_mut().enumerate() {
                if crate::barracks::recruit_need(tribe, slot).is_some_and(|n| people.contains(&n.stype)) {
                    *order = 0;
                }
            }
        }
    }

    /// Whether somebody of the player's may carry this weapon. (If not, the smith makes none by
    /// himself: it would only cost iron.)
    pub(crate) fn weapon_is_of_use(&self, player: u8, weapon: u8) -> bool {
        let Some(f) = self.forbidden_of(player).filter(|f| !f.people.is_empty()) else { return true };
        let tribe = self.tribe_of(player);
        let needs = (0..10).filter_map(|slot| crate::barracks::recruit_need(tribe, slot));
        let mut carriers = needs.filter(|n| n.weapon == weapon || n.extra == weapon).peekable();
        carriers.peek().is_none() || carriers.any(|n| !f.people.contains(&n.stype))
    }
}
