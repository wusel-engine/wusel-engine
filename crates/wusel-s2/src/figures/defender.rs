// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Defenders: one at a time comes out of a building and fights at its flag until he falls
//! or nobody attacks any more.
//!
//! Helpers (aggressive defenders in Return to the Roots) leave a building nearby and fight
//! attackers in the open before they get there.

use super::soldier::{Act, Task};
use crate::State;
use crate::arena::ObjId;
use crate::geometry::Dir;

impl State {
    /// The one a defender or helper is after.
    fn attacker_of(&self, id: ObjId) -> Option<ObjId> {
        match self.mission(id).map(|m| &m.task) {
            Some(Task::Defend { attacker } | Task::Help { attacker, .. }) => attacker.filter(|&a| self.exists(a)),
            _ => None,
        }
    }

    pub(crate) fn set_attacker_of(&mut self, id: ObjId, new: Option<ObjId>) {
        if let Task::Defend { attacker } | Task::Help { attacker, .. } = &mut self.mission_mut(id).task {
            *attacker = new;
        }
    }

    // At the flag

    pub(super) fn defender_walked(&mut self, id: ObjId) {
        match (self.act(id), self.attacker_of(id)) {
            (Act::DefenderToFlag, Some(attacker)) => {
                self.start_fight(attacker, id);
                self.set_act(id, Act::Fighting);
                self.set_act(attacker, Act::FightingDefender);
            }
            (Act::DefenderToFlag, None) => {
                debug_assert!(false, "the attacker did not wait for the defender");
                self.defender_goes_in(id);
            }
            (Act::DefenderFromFlag, attacker) => {
                let Some(home) = self.soldier(id).home else {
                    self.set_attacker_of(id, None);
                    self.soldier_is_lost(id);
                    return;
                };
                if attacker.is_some() {
                    self.set_act(id, Act::DefenderToFlag);
                    self.start_walking(id, Dir::SE);
                } else {
                    self.world.remove_figure(self.pos(id), id);
                    self.soldier_returns(home, id);
                }
            }
            _ => {}
        }
    }

    fn defender_goes_in(&mut self, id: ObjId) {
        self.set_act(id, Act::DefenderFromFlag);
        self.start_walking(id, Dir::NW);
    }

    pub(super) fn defender_lost_home(&mut self, id: ObjId) {
        self.soldier_mut(id).home = None;
        match self.act(id) {
            Act::DefenderWaiting => {
                self.set_attacker_of(id, None);
                self.soldier_is_lost(id);
            }
            Act::DefenderToFlag | Act::DefenderFromFlag => {
                self.set_attacker_of(id, None);
                self.start_wandering(id, None);
                self.set_act(id, Act::Lost);
            }
            _ => {}
        }
    }

    pub(super) fn defender_won(&mut self, id: ObjId) {
        self.set_attacker_of(id, None);
        if self.soldier(id).home.is_none() {
            self.soldier_is_lost(id);
        } else {
            self.defender_looks_for_attacker(id);
        }
    }

    /// He stands at the flag. The next attacker comes to him, or he goes in again.
    pub(super) fn defender_looks_for_attacker(&mut self, id: ObjId) {
        let next = self.soldier(id).home.and_then(|home| self.next_attacker(home));
        self.set_attacker_of(id, next);
        if next.is_some() {
            self.set_act(id, Act::DefenderWaiting);
        } else {
            self.defender_goes_in(id);
        }
    }

    pub(super) fn defender_lost(&mut self, id: ObjId) {
        self.set_attacker_of(id, None);
        if let Some(home) = self.soldier_mut(id).home.take() {
            self.building_mut(home).garrison.defender = None;
            if self.is_military(home) && self.defenders_available(home) {
                self.regulate_troops(home);
            }
        }
    }

    // In the open

    pub(super) fn helper_walked(&mut self, id: ObjId) {
        if self.act(id) == Act::ToAttacker {
            self.helper_goes_on(id);
        } else {
            self.soldier_on_the_way(id);
        }
    }

    fn helper_goal(&self, id: ObjId) -> Option<ObjId> {
        match self.mission(id).map(|m| &m.task) {
            Some(Task::Help { goal, .. }) => *goal,
            _ => None,
        }
    }

    fn helper_goes_on(&mut self, id: ObjId) {
        const FAR: u32 = 100;
        loop {
            if self.soldier(id).home.is_none() {
                self.inform_targets(id);
                self.soldier_is_lost(id);
                return;
            }
            let Some(goal) = self.helper_goal(id) else { break };
            if let Some(attacker) = self.attacker_of(id) {
                if self.is_ready_for_fight(attacker) {
                    if self.fight_nearby_enemy(id, None) {
                        return;
                    }
                    if let Some(way) = self.way_on_foot(self.pos(id), self.pos(attacker), FAR, true) {
                        match way.first() {
                            Some(&dir) => self.start_walking(id, dir),
                            // Face to face, but there is no place to fight.
                            None => break,
                        }
                        return;
                    }
                }
                self.lose_attacker(id);
            }
            // Another one near him.
            self.set_act(id, Act::ToAttacker);
            let next = self.find_attacker_for_helper(goal, id);
            self.set_attacker_of(id, next);
            if next.is_none() {
                break;
            }
        }
        self.inform_targets(id);
        self.return_home(id);
    }

    /// Does not go after his attacker any more, and tells him.
    fn lose_attacker(&mut self, id: ObjId) {
        if let Some(attacker) = self.attacker_of(id) {
            self.set_attacker_of(id, None);
            self.attack_data_mut(attacker).hunter = None;
        }
    }

    pub(super) fn helper_informs_targets(&mut self, id: ObjId) {
        self.lose_attacker(id);
        if let Task::Help { goal, .. } = &mut self.mission_mut(id).task
            && let Some(goal) = goal.take()
        {
            self.building_mut(goal).garrison.helpers.retain(|&h| h != id);
        }
    }

    /// The building is gone or has another owner.
    pub(crate) fn helper_lost_goal(&mut self, id: ObjId) {
        self.lose_attacker(id);
        if let Task::Help { goal, .. } = &mut self.mission_mut(id).task {
            *goal = None;
        }
    }

    pub(super) fn helper_won(&mut self, id: ObjId) {
        self.set_act(id, Act::ToAttacker);
        self.helper_goes_on(id);
    }
}
