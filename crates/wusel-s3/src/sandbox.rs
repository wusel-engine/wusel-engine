// SPDX-License-Identifier: GPL-3.0-or-later

//! What somebody puts into a match in which they only try things (`wusel_match::sandbox`): houses,
//! people, goods and land by hand, while the match runs. Players count from 0, as everywhere in
//! these rules.

use crate::building::tower;
use crate::data;
use crate::geo::{Circle, Pos};
use crate::gift::appear;
use crate::kinds::{BuildingKind, Good, MovableKind};
use crate::state::World;

/// As far as nobody's land around a new house becomes its owner's.
const YARD: i32 = 8;
/// As far as land changes hands at once, at most.
const FAR: i32 = 60;
/// Of people and goods at once, at most.
pub const MOST: u16 = 100;

impl World<'_> {
    fn may_get(&self, player: u8) -> bool {
        self.s.players.get(usize::from(player)).is_some_and(|p| p.playing && !p.lost)
    }

    /// Is there room for such a house, on the player's land or on nobody's?
    pub fn house_can_be_put(&self, player: u8, kind: BuildingKind, at: Pos) -> bool {
        if !self.may_get(player) {
            return false;
        }
        let r = self.read();
        let Some(data) = data::building(self.s.players[usize::from(player)].people, kind) else { return false };
        r.effort_where(data, at, |p| self.g.owner(p).is_none_or(|o| o == player)).is_some()
    }

    /// A house of the player, finished or only its site; a soldier moves into a tower. False: there
    /// is no room for it.
    pub fn put_house(&mut self, player: u8, kind: BuildingKind, at: Pos, site: bool) -> bool {
        if !self.house_can_be_put(player, kind, at) {
            return false;
        }
        let yard = Circle::new(at, YARD).places().filter(|&p| self.g.inside(p) && self.g.owner(p).is_none());
        let yard: Vec<Pos> = yard.collect();
        self.claim_all(&yard, player);
        let Some(id) = self.add_building(player, kind, at, !site) else { return false };
        if !site && self.s.buildings.get(id).is_some_and(|b| b.kind.is_military()) {
            let people = self.s.players[usize::from(player)].people;
            tower::station(self, id, people.own(MovableKind::Swordsman1));
        }
        true
    }

    /// Soldiers come into the own tower at the place while there is room, everybody else stands
    /// around it.
    pub fn put_people(&mut self, player: u8, kind: MovableKind, at: Pos, count: u16) -> bool {
        if !self.may_get(player) || !self.g.inside(at) {
            return false;
        }
        let kind = self.s.players[usize::from(player)].people.own(kind);
        let mut left = count.min(MOST);
        let own = self.building_at(at).filter(|&id| self.s.buildings.get(id).is_some_and(|b| b.player == player));
        if let Some(id) = own {
            while left > 0 && tower::station(self, id, kind).is_some() {
                left -= 1;
            }
        }
        let outside = appear(self, player, std::iter::repeat_n(kind, left.into()), at);
        left < count || !outside.is_empty()
    }

    pub fn put_goods(&mut self, good: Good, at: Pos, count: u16) -> bool {
        if !self.g.inside(at) || !Good::droppable().contains(&good) {
            return false;
        }
        (0..count.min(MOST)).filter(|_| self.drop_good_near(at, good).is_some()).count() > 0
    }

    /// The land around belongs to the player from now on, except what towers hold. Houses of
    /// others on it fall.
    pub fn put_land(&mut self, player: u8, at: Pos, radius: u16) -> bool {
        if !self.may_get(player) {
            return false;
        }
        let around = Circle::new(at, i32::from(radius).min(FAR)).places().filter(|&p| self.g.inside(p));
        let around: Vec<Pos> = around.collect();
        !self.claim_all(&around, player).is_empty()
    }

    /// Away with whoever stands there, else the house, else the goods.
    pub fn take_away(&mut self, at: Pos) -> bool {
        if !self.g.inside(at) {
            return false;
        }
        if let Some(id) = self.movable_at(at).map(|m| m.id) {
            self.vanish(id);
            return true;
        }
        match self.building_at(at) {
            Some(id) => {
                let ground: Vec<Pos> = self.s.buildings.get(id).map(|b| b.data().area_at(b.pos).collect()).unwrap_or_default();
                self.destroy_building(id, None);
                // (what a player would get back for it)
                for p in ground {
                    self.clear_stacks(p);
                }
                true
            }
            None => self.clear_stacks(at),
        }
    }
}
