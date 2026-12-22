// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! What an [`attacker`](super::attacker) does who comes across the sea:
//!
//! | [`Act`] | |
//! |---|---|
//! | [`Act::ToHarbor`] | walks to the harbour that was chosen for him |
//! | [`Act::InHarbor`] | waits there for a ship |
//! | [`Act::Aboard`] | has not been ashore yet |
//! | [`Act::ToGoal`] and what follows | fights like everybody else |
//! | [`Act::ToShip`] | goes back to the ship that waits for him ([`Attack::ship`](super::soldier::Attack::ship)) |
//! | [`Act::TravelsHome`] | from the harbour home like other people |
//!
//! While he has a ship it must be told when he does not come back
//! ([`State::ship_not_needed`]). The other side, harbours and ships, is in
//! [`sea_attack`](crate::ships::sea_attack).

use super::Phase;
use super::soldier::Act;
use crate::State;
use crate::arena::ObjId;
use crate::buildings::military::ATTACK_WAY;
use crate::geometry::{Dir, Pt};

impl State {
    /// The harbour of the player at a place.
    fn harbor_of(&self, player: u8, at: Pt) -> Option<ObjId> {
        self.warehouse_at(at).filter(|&h| self.is_harbor(h) && self.node(h).player == player)
    }

    pub(super) fn attacker_to_harbor(&mut self, id: ObjId) {
        let (pos, attack) = (self.pos(id), self.attack_data(id));
        let harbor = attack.harbor.and_then(|at| self.harbor_of(self.fig(id).player, at));
        let (Some(harbor), Some(goal)) = (harbor, attack.goal) else {
            self.gives_up_attack(id);
            return;
        };
        let (at, flag) = (self.pos(harbor), self.flag_place(harbor));
        if pos == at {
            self.set_act(id, Act::InHarbor);
            self.world.remove_figure(pos, id);
            if !self.attacker_waits_for_ship(harbor, id, self.pos(goal)) {
                self.soldier_gives_up(id);
                self.warehouse_takes_figure(harbor, id, true);
            }
        } else if pos == flag {
            self.start_walking(id, Dir::NW);
        } else if let Some(way) = self.way_on_foot(pos, flag, ATTACK_WAY, false) {
            self.start_walking(id, way[0]);
        } else {
            self.gives_up_attack(id);
        }
    }

    /// There is nothing to attack any more, and he still waits for his ship.
    pub(super) fn attacker_leaves_harbor(&mut self, id: ObjId) {
        let harbor = self.attack_data(id).harbor.and_then(|at| self.harbor_of(self.fig(id).player, at));
        let Some(harbor) = harbor else {
            debug_assert!(false, "{id:?} waits in a harbour that is gone");
            return;
        };
        self.travels_home(id);
        self.attacker_leaves_ship_queue(harbor, id);
        if self.fig(id).goal.is_some() {
            self.leave_building(harbor, id);
        } else {
            self.warehouse_takes_figure(harbor, id, false);
        }
    }

    /// From now on he is like other people on their way to work, which is his home.
    fn travels_home(&mut self, id: ObjId) {
        let home = self.soldier(id).home;
        self.set_act(id, if home.is_some() { Act::TravelsHome } else { Act::Lost });
        let figure = self.fig_mut(id);
        figure.goal = home;
        figure.phase = Phase::ToGoal;
        figure.road = None;
    }

    pub(super) fn attacker_to_ship(&mut self, id: ObjId) {
        self.set_act(id, Act::ToShip);
        let Some(ship) = self.attack_data(id).ship else {
            debug_assert!(false, "{id:?} has no ship");
            self.return_home(id);
            return;
        };
        let Some(home) = self.soldier(id).home else {
            self.soldier_is_lost(id);
            self.ship_not_needed(id);
            return;
        };
        let (pos, at) = (self.pos(id), self.pos(ship));
        if pos == at {
            self.world.remove_figure(pos, id);
            self.attack_data_mut(id).ship = None;
            self.travels_home(id);
            self.attacker_comes_aboard(ship, id);
        } else if let Some(way) = self.way_on_foot(pos, at, ATTACK_WAY, false) {
            self.start_walking(id, way[0]);
        } else {
            self.soldier_is_lost(id);
            self.soldier_mut(id).home = None;
            self.fighter_lost(home, id);
            self.ship_not_needed(id);
        }
    }

    /// Tells the ship that brought him, if one did, that he does not come back.
    pub(super) fn ship_not_needed(&mut self, id: ObjId) {
        if let Some(ship) = self.attack_data_mut(id).ship.take() {
            self.attacker_stays_ashore(ship);
        }
    }

    // What the ship tells him

    /// He goes aboard and is not on the map any more.
    pub(crate) fn soldier_embarks(&mut self, id: ObjId) {
        self.fig_mut(id).on_ship = true;
        self.set_act(id, Act::Aboard);
    }

    /// He stands on the coast next to the ship, which waits for him from now on.
    pub(crate) fn soldier_lands(&mut self, id: ObjId, ship: ObjId) {
        self.attack_data_mut(id).ship = Some(ship);
        self.attacker_goes_on(id);
    }

    /// Has he been ashore?
    pub(crate) fn soldier_has_attacked(&self, id: ObjId) -> bool {
        self.act(id) != Act::Aboard
    }

    /// The ship turns back before he was ashore.
    pub(crate) fn soldier_sails_home(&mut self, id: ObjId) {
        self.inform_targets(id);
        self.travels_home(id);
    }

    /// The attack is over before it began, and he cannot get home: his goal and his home
    /// are told, and he is nobody's soldier any more.
    pub(crate) fn soldier_gives_up(&mut self, id: ObjId) {
        self.inform_targets(id);
        self.abrogate(id);
        self.fig_mut(id).goal = None;
        self.set_act(id, Act::Lost);
    }
}
