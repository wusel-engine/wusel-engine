// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The ships of a player: which one goes to which harbour, and ways over the sea.

use super::ShipState;
use crate::State;
use crate::arena::ObjId;
use crate::geometry::{Dir, Pt};
use crate::path::FAR;
use crate::seas::Seas;

impl Seas {
    /// Can ships of a sea reach the harbour place?
    pub fn lies_at(&self, place: usize, sea: u16) -> bool {
        sea != 0 && self.harbors.get(place).is_some_and(|h| h.seas.contains(&sea))
    }
}

impl State {
    /// The way of a ship to the coast of a harbour place, empty when it is there.
    pub(crate) fn voyage(&mut self, from: Pt, place: usize, sea: u16) -> Option<Vec<Dir>> {
        let size = self.world.size();
        let coast = self.world.seas.coast(size, place, sea)?;
        if coast == from {
            return Some(Vec::new());
        }
        // Not everybody takes the same of several shortest ways.
        let first = Dir::from_index(size.index(from) as u32);
        let mut finder = std::mem::take(&mut self.finder.free);
        let node_ok = |p| self.world.is_sea(p);
        let step_ok = |p, dir| self.world.sail_possible(p, dir);
        let way = finder.find(self, from, coast, FAR, first, node_ok, step_ok);
        self.finder.free = finder;
        way
    }

    /// Gives a player a new ship, on the coast or on the water. `None` where no sea is. It
    /// may be under way at once.
    pub fn launch_ship(&mut self, player: u8, p: Pt) -> Option<ObjId> {
        let ship = self.new_ship(p, player)?;
        self.player_mut(player).ships.push(ship);
        self.job_for_ship(ship);
        Some(ship)
    }

    /// Ships that are going to a harbour or are busy there.
    pub(crate) fn ships_to(&self, harbor: ObjId) -> usize {
        use ShipState as S;
        let Some(place) = self.harbor_place(harbor) else { return 0 };
        let comes = |id: &&ObjId| {
            let ship = self.ship(**id);
            ship.goal == Some(place)
                && matches!(
                    ship.state,
                    S::ToHarbor
                        | S::TransportLoading
                        | S::TransportSailing
                        | S::TransportUnloading
                        | S::AttackUnloading
                        | S::AttackReturning
                )
        };
        self.player(self.node(harbor).player).ships.iter().filter(comes).count()
    }

    /// Sends the nearest idle ship to a harbour, if there is one.
    pub(crate) fn order_ship(&mut self, harbor: ObjId) {
        let Some(place) = self.harbor_place(harbor) else { return };
        let (pos, size) = (self.pos(harbor), self.world.size());
        let mut idle: Vec<(u32, ObjId)> = Vec::new();
        for &id in &self.player(self.node(harbor).player).ships {
            let ship = self.ship(id);
            if ship.is_idle() && self.world.seas.lies_at(place, ship.sea) {
                idle.push((size.distance(pos, self.pos(id)), id));
            }
        }
        idle.sort();
        let mut best: Option<(ObjId, Vec<Dir>)> = None;
        for (estimate, id) in idle {
            if best.as_ref().is_some_and(|(_, route)| estimate as usize >= route.len()) {
                break;
            }
            let Some(route) = self.voyage(self.pos(id), place, self.ship(id).sea) else { continue };
            if route.is_empty() {
                self.ship_arrived(harbor, id);
                return;
            }
            if best.as_ref().is_none_or(|(_, shortest)| route.len() < shortest.len()) {
                best = Some((id, route));
            }
        }
        if let Some((id, route)) = best {
            self.send_ship(id, harbor, route);
        }
    }

    /// Looks where an idle ship is needed most.
    pub(crate) fn job_for_ship(&mut self, id: ObjId) {
        let (player, sea) = (self.ship(id).player, self.ship(id).sea);
        let mut best: Option<(i64, ObjId, Vec<Dir>)> = None;
        for harbor in self.player(player).harbors.clone() {
            let coming = self.ships_to(harbor);
            if self.ships_needed(harbor) <= coming {
                continue;
            }
            let Some(place) = self.harbor_place(harbor).filter(|&p| self.world.seas.lies_at(p, sea)) else {
                continue;
            };
            let Some(route) = self.voyage(self.pos(id), place, sea) else { continue };
            if route.is_empty() {
                self.ship_arrived(harbor, id);
                return;
            }
            let points = i64::from(self.need_for_ship(harbor, coming)) - route.len() as i64;
            if best.as_ref().is_none_or(|&(most, ..)| points > most) {
                best = Some((points, harbor, route));
            }
        }
        if let Some((_, harbor, route)) = best {
            self.send_ship(id, harbor, route);
        }
    }

    /// The own harbour nearest to a ship with cargo.
    pub(super) fn harbor_for_unloading(&mut self, id: ObjId) -> Option<(usize, Vec<Dir>)> {
        let (player, sea, pos) = (self.ship(id).player, self.ship(id).sea, self.pos(id));
        let size = self.world.size();
        let mut best: Option<(u32, usize)> = None;
        for &harbor in &self.player(player).harbors {
            let Some(place) = self.harbor_place(harbor).filter(|&p| self.world.seas.lies_at(p, sea)) else {
                continue;
            };
            let distance = size.distance(pos, self.pos(harbor));
            if best.is_none_or(|(least, _)| distance < least) {
                best = Some((distance, place));
            }
        }
        let (_, place) = best?;
        self.voyage(pos, place, sea).map(|route| (place, route))
    }
}
