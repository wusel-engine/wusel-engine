// SPDX-License-Identifier: GPL-3.0-or-later

//! What somebody puts into a match in which they only try things (`wusel_match::sandbox`): houses,
//! people and goods by hand, while the match runs. Land follows the houses that hold it, as always.
//! Players count from 0, as everywhere in these rules.

use crate::State;
use crate::arena::ObjId;
use crate::data::{BuildingType, Good, Job, Quality, SOLDIERS};
use crate::geometry::{Dir, Pt};
use crate::notes::Note;
use crate::object::Kind;

/// Of people and goods at once, at most.
pub const MOST: u16 = 100;

impl State {
    fn may_get(&self, player: u8) -> bool {
        self.players.get(usize::from(player)).is_some_and(|p| p.is_used() && !p.defeated) && !self.is_guest(player)
    }

    /// Is there room for such a house? On nobody's land there is only for those that hold land from
    /// the moment they stand there.
    pub fn house_can_be_put(&self, player: u8, typ: BuildingType, p: Pt, site: bool) -> bool {
        if !self.may_get(player) || !self.world.size().contains(p) || typ == BuildingType::Unused {
            return false;
        }
        if typ == BuildingType::Headquarters {
            return !site && self.free_headquarters_fits(p);
        }
        let mine = |p: Pt| self.world.owner(p) == player + 1;
        let room = if mine(p) {
            self.quality(p, player)
        } else if typ.is_military()
            && !site
            && self.world.owner(p) == 0
            && Dir::ALL.iter().map(|&d| self.world.next(p, d)).all(|q| self.world.owner(q) == 0 || mine(q))
        {
            self.calc_quality(p)
        } else {
            return false;
        };
        room.fits(self.needs(player, typ))
    }

    /// A house of the player, finished or only its site; a private moves into one for soldiers.
    /// False: there is no room for it.
    pub fn put_house(&mut self, player: u8, typ: BuildingType, p: Pt, site: bool) -> bool {
        if !self.house_can_be_put(player, typ, p, site) {
            return false;
        }
        if typ == BuildingType::Headquarters {
            return self.place_free_headquarters(player, p);
        }
        self.destroy_at(p);
        if site {
            self.new_site(typ, p, player);
            self.note(Note::NodeChanged { at: p });
        } else {
            // (a harbour holds land only where an expedition has built it)
            let nation = self.player(player).nation;
            let id = self.put_building(typ, p, player, nation, typ == BuildingType::HarborBuilding);
            if typ.is_military() {
                self.station(id, SOLDIERS[0], 1);
            }
            if typ.is_warehouse() {
                self.find_carrier_for_all_roads(player);
                self.find_people_for_jobs(player, None);
                self.find_goals_for_lost_wares(player);
            }
        }
        self.update_quality_around(p);
        true
    }

    /// New soldiers who are inside at once, as many as there is room for. How many.
    fn station(&mut self, building: ObjId, job: Job, count: u16) -> u16 {
        let (p, player) = (self.pos(building), self.node(building).player);
        let mut done = 0;
        while done < count {
            let military = self.military(building);
            let there = military.troops.len() + military.ordered.len() + self.building(building).garrison.on_mission.len();
            if there as u32 + military.capturers >= self.max_troops(building) {
                break;
            }
            let soldier = self.new_soldier(job, p, player, building);
            self.world.add_figure(p, soldier);
            self.player_mut(player).change_people(job, 1);
            self.walk_to_goal(soldier);
            done += 1;
        }
        done
    }

    /// The storehouse of the player at the place, or the closest one.
    fn store_near(&self, player: u8, p: Pt) -> Option<ObjId> {
        let all = self.players.get(usize::from(player))?.warehouses.iter().copied();
        all.min_by_key(|&w| (self.world.size().distance(self.pos(w), p), w))
    }

    /// Soldiers come into the own military building at the place, everybody else and who finds no
    /// room there into the closest storehouse.
    pub fn put_people(&mut self, player: u8, job: Job, p: Pt, count: u16) -> bool {
        if !self.may_get(player) || !self.world.size().contains(p) {
            return false;
        }
        let mut left = count.min(MOST);
        if SOLDIERS.contains(&job)
            && let Some(id) = self.building_at(p)
            && self.is_military(id)
            && self.node(id).player == player
        {
            left -= self.station(id, job, left);
        }
        if left > 0 {
            let Some(place) = self.store_near(player, p) else { return left < count };
            self.add_to_stock(place, &[], &[(job, left.into())]);
        }
        true
    }

    /// Into the closest storehouse.
    pub fn put_goods(&mut self, player: u8, good: Good, p: Pt, count: u16) -> bool {
        if !self.may_get(player) || !self.world.size().contains(p) {
            return false;
        }
        let Some(place) = self.store_near(player, p) else { return false };
        self.add_to_stock(place, &[(good, count.min(MOST).into())], &[]);
        true
    }

    /// Away with what stands there: a house or its site, a flag with its roads, a tree.
    pub fn take_away(&mut self, p: Pt) -> bool {
        if !self.world.size().contains(p) {
            return false;
        }
        let Some(id) = self.object_at(p) else { return false };
        let (id, at) = match self.get(id).kind {
            Kind::Extension(house) => (house, self.pos(house)),
            _ => (id, p),
        };
        match self.get(id).kind {
            Kind::Site(_) | Kind::Building(_) if self.is_guest(self.node(id).player) => return false,
            Kind::Flag(_) => {
                self.destroy_attached_building(id);
                self.destroy_at(at);
                self.note(Note::FlagChanged { at });
            }
            _ => self.destroy_at(at),
        }
        self.update_quality_around(at);
        self.note(Note::NodeChanged { at });
        true
    }
}
