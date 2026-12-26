// SPDX-License-Identifier: GPL-3.0-or-later

//! Players of another game on the same map.
//!
//! In a match between games every game keeps its own rules and its own state, and each state
//! knows all players. One who plays by other rules is a *guest* here
//! ([`Control::Guest`]): he has no headquarters, no stock and nobody who works for him, but
//! he owns land and military buildings with soldiers in them. So borders, attacks and
//! computer players work as they do among players of this game.
//!
//! The match is what keeps guests up to date (`wusel_match::mixed`). It tells whose the land
//! is ([`State::set_foreign_land`]), what is in the way ([`State::set_obstacles`]) and who is
//! in the buildings ([`State::set_guest_troops`]), and it carries the outcome of fights to the
//! other game.

use crate::State;
use crate::arena::ObjId;
use crate::buildings::What;
use crate::data::{BuildingType, Job, Quality, RANKS, SIGHT_GUESTS, SOLDIERS};
use crate::figures::Phase;
use crate::geometry::{Dir, Pt};
use crate::ground::{Ground, Land, Use};
use crate::notes::Note;
use crate::object::{Blocking, Kind};
use crate::settings::Control;

/// Soldiers by rank.
pub type Troops = [u32; RANKS];

/// What both games have on their land.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nature {
    Nothing,
    /// Of any size.
    Tree,
    /// So many blocks can be hewn off.
    Granite(u8),
    /// Something else of this game.
    Other,
}

impl Nature {
    pub const MOST_BLOCKS: u8 = 6;
}

impl State {
    pub fn is_guest(&self, player: u8) -> bool {
        self.players[usize::from(player)].control == Control::Guest
    }

    pub fn has_guests(&self) -> bool {
        self.players.iter().any(|p| p.control == Control::Guest)
    }

    /// How far a building sees that holds land up to `radius`.
    pub(crate) fn military_sight(&self, radius: u32) -> u32 {
        radius + self.numbers.border_sight + if self.has_guests() { SIGHT_GUESTS } else { 0 }
    }

    /// Things of another game that are now (or no longer) in the way.
    pub fn set_obstacles(&mut self, changes: &[(Pt, Blocking)]) {
        for &(p, blocking) in changes {
            let Land::S2(land) = &mut self.world.land;
            land.set_obstacle(p, blocking);
        }
        for &(p, _) in changes {
            self.update_quality_around(p);
        }
    }

    /// Trees and stones stand in both games: what this one has on a node.
    pub fn nature_at(&self, p: Pt) -> Nature {
        match self.object_at(p).and_then(|id| self.obj(id)).map(|o| &o.kind) {
            None => Nature::Nothing,
            Some(Kind::Tree(_)) => Nature::Tree,
            Some(Kind::Granite(granite)) => Nature::Granite(granite.size + 1),
            Some(_) => Nature::Other,
        }
    }

    /// The other game has more or fewer trees and stones here now. Answers whether that
    /// could be done; whatever else stands on the node stays.
    pub fn set_nature(&mut self, p: Pt, nature: Nature) -> bool {
        let before = self.nature_at(p);
        if before == nature {
            return true;
        }
        if before == Nature::Other || self.world.on_road(p) && nature != Nature::Nothing {
            return false;
        }
        self.destroy_at(p);
        match nature {
            Nature::Nothing | Nature::Other => {}
            Nature::Tree => {
                let trees = self.world.land.trees();
                // (no dice: a tree of the map is what it is)
                let kind = trees[(usize::from(p.x) * 7 + usize::from(p.y) * 13) % trees.len()];
                self.plant_tree(p, kind, 3);
            }
            Nature::Granite(blocks) => {
                self.place_granite(p, ((p.x ^ p.y) & 1) as u8, blocks.clamp(1, Nature::MOST_BLOCKS) - 1);
            }
        }
        self.update_quality_around(p);
        self.note(Note::NodeChanged { at: p });
        nature != Nature::Other
    }

    /// Where a guest's building can stand that is at `near` in the other game: as close as
    /// possible, with its flag on free land in front of it.
    pub fn place_for_guest(&self, near: Pt) -> Option<Pt> {
        const REACH: u32 = 2;
        let size = self.world.size();
        std::iter::once(near).chain(size.around(near, REACH)).find(|&p| {
            let flag = self.world.next(p, Dir::SE);
            let empty = |p: Pt| {
                let object = self.object_at(p).and_then(|id| self.obj(id));
                object.is_none_or(|o| matches!(o.blocking(), Blocking::None | Blocking::Tree))
                    && Dir::ALL.iter().all(|&d| self.world.road(p, d) == crate::world::RoadLook::None)
            };
            empty(p)
                && empty(flag)
                && !self.flag_next_to(flag)
                && self.world.reachable(flag)
                && self.world.around(flag).iter().all(|s| s.allows != Use::Danger)
        })
    }

    /// A guest has a new military building; nobody is inside yet. The place is one that
    /// [`State::place_for_guest`] has found.
    pub fn add_guest_building(&mut self, typ: BuildingType, at: Pt, player: u8) -> ObjId {
        debug_assert!(self.is_guest(player) && typ.is_military());
        self.destroy_at(at);
        let nation = self.player(player).nation;
        let id = self.new_building(typ, at, player, nation);
        self.update_quality_around(at);
        self.update_quality_around(self.flag_place(id));
        id
    }

    /// The building is gone in the other game. Here nothing burns, the other game shows it.
    pub fn remove_guest_building(&mut self, id: ObjId) {
        if !self.is_guest_building(id) {
            return;
        }
        self.set_guest_troops(id, [0; RANKS]);
        let flag = self.flag_of(id);
        self.destroy(id);
        self.destroy(flag);
    }

    /// Does it stand, and does it belong to a guest?
    pub fn is_guest_building(&self, id: ObjId) -> bool {
        matches!(self.obj(id).map(|o| &o.kind), Some(Kind::Building(_))) && self.is_guest(self.node(id).player)
    }

    /// The soldiers of a building by rank: who is inside or at its flag, with a guest's also
    /// those who help elsewhere. In headquarters, storehouses and harbours: all who could
    /// defend it.
    pub fn troops_by_rank(&self, id: ObjId) -> Troops {
        match &self.building(id).what {
            What::Military(military) => {
                let mut troops = [0; RANKS];
                let garrison = &self.building(id).garrison;
                let outside: &[ObjId] = if self.is_guest_building(id) { &garrison.on_mission } else { &[] };
                for &soldier in military.troops.iter().chain(&garrison.defender).chain(outside) {
                    troops[self.soldier_rank(soldier)] += 1;
                }
                troops
            }
            What::Warehouse(warehouse) => {
                std::array::from_fn(|rank| warehouse.reserve[rank] + warehouse.people(SOLDIERS[rank]))
            }
            What::Usual(_) => [0; RANKS],
        }
    }

    /// Makes the number of soldiers in a guest's building right. Those who are outside,
    /// fighting, stay; the next call finds them.
    pub fn set_guest_troops(&mut self, id: ObjId, wanted: Troops) {
        if !self.is_guest_building(id) {
            return;
        }
        let there = self.troops_by_rank(id);
        for rank in 0..RANKS {
            for _ in wanted[rank]..there[rank] {
                if !self.one_falls_inside(id, rank) {
                    break;
                }
            }
            for _ in there[rank]..wanted[rank] {
                self.guest_moves_in(id, SOLDIERS[rank]);
            }
        }
    }

    /// Somebody new is in the building at once.
    pub(crate) fn guest_moves_in(&mut self, id: ObjId, job: Job) {
        let (pos, player) = (self.pos(id), self.node(id).player);
        let soldier = self.new_soldier(job, pos, player, id);
        let figure = self.fig_mut(soldier);
        figure.phase = Phase::Job;
        figure.goal = None;
        self.player_mut(player).change_people(job, 1);
        self.soldier_moves_in(id, soldier);
    }

    fn one_falls_inside(&mut self, id: ObjId, rank: usize) -> bool {
        let troops = &self.military(id).troops;
        let Some(&soldier) = troops.iter().find(|&&s| self.soldier_rank(s) == rank) else { return false };
        self.military_mut(id).troops.retain(|&s| s != soldier);
        self.figure_leaves_stock(soldier);
        self.destroy(soldier);
        true
    }

    /// A soldier has fallen in the other game's fight for this building. The ranks are
    /// asked in this order. Answers whether there was one.
    pub fn defender_falls(&mut self, id: ObjId, ranks: impl IntoIterator<Item = usize>) -> bool {
        for rank in ranks {
            let fallen = match &self.building(id).what {
                What::Military(_) => self.one_falls_inside(id, rank),
                What::Warehouse(_) => self.one_falls_in_warehouse(id, rank),
                What::Usual(_) => false,
            };
            if fallen {
                if self.is_military(id) {
                    self.regulate_troops(id);
                }
                return true;
            }
        }
        false
    }

    fn one_falls_in_warehouse(&mut self, id: ObjId, rank: usize) -> bool {
        let (job, player) = (SOLDIERS[rank], self.node(id).player);
        let warehouse = self.warehouse_mut(id);
        let armored = if warehouse.people(job) > 0 {
            let armored = warehouse.take_armor(job);
            warehouse.change_people(job, -1);
            if armored {
                warehouse.visual.armored[rank] -= 1;
            }
            armored
        } else if warehouse.reserve[rank] > 0 {
            warehouse.reserve[rank] -= 1;
            let armored = warehouse.reserve_armored[rank] > 0;
            warehouse.reserve_armored[rank] -= u32::from(armored);
            armored
        } else {
            return false;
        };
        let own = self.player_mut(player);
        own.change_people(job, -1);
        own.stock.armored[rank] -= u32::from(armored);
        true
    }

    /// A guest has taken a military building in the other game; it stays, as his. A
    /// headquarters or harbour burns down instead, as it does here.
    pub fn guest_takes(&mut self, id: ObjId, player: u8) {
        debug_assert!(self.is_guest(player));
        if !self.is_military(id) {
            let (owner, typ, at) = (self.node(id).player, self.building(id).typ, self.pos(id));
            self.message(owner, crate::notes::Message::Destroyed(typ), Some(at));
            self.destroy(id);
            return;
        }
        // Whoever is left has fallen there.
        for soldier in std::mem::take(&mut self.military_mut(id).troops) {
            self.figure_leaves_stock(soldier);
            self.destroy(soldier);
        }
        self.capture(id, player);
        self.note(Note::NodeChanged { at: self.pos(id) });
    }

    /// Called by [`State::capture`](crate::buildings::military) when a building of a guest
    /// gets an owner who plays this game: it takes up its room.
    pub(crate) fn building_of_guest_taken(&mut self, id: ObjId) {
        let pos = self.pos(id);
        if self.building(id).typ.info().needs >= Quality::Castle {
            for dir in crate::buildings::WINGS {
                let p = self.world.next(pos, dir);
                if self.blocking(p) == Blocking::None {
                    self.destroy_at(p);
                    self.place(p, Kind::Extension(id));
                }
            }
        }
        self.note(Note::NodeChanged { at: pos });
    }

    /// The other game says he is out.
    pub fn guest_is_defeated(&mut self, player: u8) {
        if self.is_guest(player) {
            self.defeat(player);
        }
    }
}
