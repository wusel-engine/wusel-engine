// SPDX-License-Identifier: GPL-3.0-or-later

//! What somebody puts into a match in which they only try things (`wusel_match::sandbox`): houses,
//! people, goods and land by hand, while the match runs. The scripts of maps can do the same, and
//! it goes by their rules.

use crate::entity::{Id, Kind};
use crate::game::Game;
use crate::grid::{Pos, SPIRAL_MAX_RING, Spiral};
use crate::military::bt;
use crate::world::{flag, ground};

/// As far as nobody's land around a new house becomes its owner's.
const YARD: usize = 12;
/// Of people and goods at once, at most.
pub const MOST: u16 = 100;

/// What stands or lies somewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thing {
    House { btype: u16, site: bool },
    Person { stype: u16 },
    Vehicle,
    Goods { good: u8, amount: u8 },
}

impl Game {
    fn may_get(&self, player: u8) -> bool {
        player > 0 && usize::from(player) <= self.players.len() && !self.defeated(player)
    }

    /// The thing at a place: whoever stands there, else the house, else the goods.
    pub fn thing_at(&self, at: Pos) -> Option<(Id, u8, Thing)> {
        if !self.world.inside(at) {
            return None;
        }
        let i = self.world.idx(at);
        let of = |id: Id| self.entities.get(id).filter(|e| e.alive);
        let stands = of(self.world.map_obj[i]).and_then(|e| match &e.kind {
            Kind::Settler(s) if s.visible => Some((e.id, e.owner, Thing::Person { stype: s.stype })),
            Kind::Vehicle(_) => Some((e.id, e.owner, Thing::Vehicle)),
            _ => None,
        });
        let covers = |e: &crate::entity::Entity, btype: u16| {
            let info = self.building_info(e.tribe, btype);
            info.is_some_and(|info| info.footprint.cells(info.hotspot).any(|(dx, dy)| e.pos.offset(dx, dy) == at))
        };
        let house = || {
            let mut all = self.entities.iter().filter(|e| e.alive && e.pos.dist(at) <= YARD as i32);
            all.find_map(|e| match &e.kind {
                Kind::Building(b) if covers(e, b.btype) => Some((e.id, e.owner, Thing::House { btype: b.btype, site: b.site.is_some() })),
                _ => None,
            })
        };
        let goods = || {
            let e = of(self.world.pile[i])?;
            let Kind::Pile(p) = &e.kind else { return None };
            Some((e.id, e.owner, Thing::Goods { good: p.good, amount: p.amount }))
        };
        stands.or_else(house).or_else(goods)
    }

    /// Nobody's land around becomes the player's.
    fn give_yard(&mut self, player: u8, at: Pos) {
        let mut changed = Vec::new();
        for e in Spiral::get().up_to(YARD) {
            let c = at.offset(e.dx as i32, e.dy as i32);
            if !self.world.inside(c) {
                continue;
            }
            let i = self.world.idx(c);
            if self.world.owner[i] == 0 && !ground::is_water(self.world.ground[i]) {
                self.world.owner[i] = player;
                changed.push(c);
            }
        }
        self.apply_owner_changes(&changed, &[]);
    }

    /// A house of the player, finished or only its site; a tower gets one swordsman. It may stand on
    /// nobody's land, too. False: there is no room for it.
    pub fn put_house(&mut self, player: u8, btype: u16, at: Pos, site: bool) -> bool {
        if !self.may_get(player) || !self.world.inside(at) || !self.can_place_script(player, btype, at, true) {
            return false;
        }
        let military = self.is_military_type(self.tribe_of(player), btype);
        if site || !military {
            self.give_yard(player, at);
        }
        if site { self.place_site(player, btype, at).is_some() } else { self.script_building_at(player, btype, at, military) != 0 }
    }

    /// So many people of one kind, as close as there is room.
    pub fn put_people(&mut self, player: u8, stype: u16, at: Pos, count: u16) -> bool {
        let known = matches!(stype, 1..=66 | 71..=82) && self.world.inside(at);
        known && self.may_get(player) && self.script_add_settlers(player, stype, at, count.min(MOST).into()) != 0
    }

    pub fn put_goods(&mut self, good: u8, at: Pos, count: u16) -> bool {
        if good == 0 || usize::from(good) >= crate::ids::good::COUNT || !self.world.inside(at) {
            return false;
        }
        self.script_add_pile(good, at, count.min(MOST) as u8);
        true
    }

    /// The land around belongs to the player from now on, except what towers hold.
    /// Houses of others on it burn.
    pub fn put_land(&mut self, player: u8, at: Pos, radius: u16) -> bool {
        if !self.may_get(player) || !self.world.inside(at) {
            return false;
        }
        let (mut changed, mut lost) = (Vec::new(), Vec::new());
        for e in Spiral::get().up_to(usize::from(radius).min(SPIRAL_MAX_RING as usize)) {
            let c = at.offset(e.dx as i32, e.dy as i32);
            if !self.world.inside(c) {
                continue;
            }
            let i = self.world.idx(c);
            let old = self.world.owner[i];
            if old == player || self.world.flags[i] & flag::MILITARY != 0 || ground::is_water(self.world.ground[i]) {
                continue;
            }
            self.world.owner[i] = player;
            changed.push(c);
            if old != 0 {
                lost.push(c);
            }
        }
        self.apply_owner_changes(&changed, &lost);
        true
    }

    /// Away with whatever is there. Nothing is left of it.
    pub fn take_away(&mut self, at: Pos) -> bool {
        let Some((id, _, thing)) = self.thing_at(at) else { return false };
        match thing {
            Thing::House { btype, site } if bt::is_tower(btype) && !site => self.destroy_military(id, true),
            Thing::House { .. } => {
                self.mil.barracks.remove(&id);
                self.demolish(id, false);
            }
            // (somebody at work or at home in a house stays)
            Thing::Person { .. } => {
                crate::script_api::kill_settler(self, id, false);
                return self.entities.get(id).is_none_or(|e| !e.alive);
            }
            Thing::Vehicle => self.destroy_vehicle(id, 0),
            Thing::Goods { .. } => self.remove_pile(id),
        }
        true
    }
}
