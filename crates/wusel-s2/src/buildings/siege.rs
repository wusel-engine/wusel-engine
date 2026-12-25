// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! What buildings that can be attacked have in common: military buildings, headquarters and
//! harbours. Who may attack them, where the attackers stand, who comes out to defend them.
//!
//! The attackers wait on the flag or on up to three rings around it. When one leaves his
//! place, one from farther out follows.

use super::What;
use super::military::Border;
use super::warehouse::count_figure;
use crate::State;
use crate::arena::ObjId;
use crate::data::{Job, RANKS, SOLDIERS};
use crate::figures::soldier::{Act, Task};
use crate::geometry::Pt;
use crate::visibility::Fog;

/// Attackers wait at most this far from the flag.
const WAITING_RINGS: u32 = 3;

impl State {
    /// Is it one of the buildings that soldiers fight for?
    pub fn is_fortified(&self, id: ObjId) -> bool {
        self.building(id).typ.holds_land()
    }

    /// The peace the players have agreed on is not over yet.
    pub fn is_peace(&self) -> bool {
        const MINUTE: u32 = 60_000 / crate::data::FRAME_MS;
        self.now() < u32::from(self.settings.options.peace) * MINUTE
    }

    /// Can the player attack this building at the moment?
    pub fn is_attackable(&self, id: ObjId, player: u8) -> bool {
        let owner = self.node(id).player;
        let empty = matches!(&self.building(id).what, What::Military(m) if m.never_occupied || m.capturing);
        self.is_fortified(id)
            && !self.settings.options.peaceful
            && !self.is_peace()
            && *self.fog_with_allies(self.pos(id), player) == Fog::Visible
            && self.can_attack(owner, player)
            && !empty
            && self.is_close_enough(id, player)
    }

    /// In the first game only houses can be attacked whose own surroundings are the enemy's land.
    fn is_close_enough(&self, id: ObjId, player: u8) -> bool {
        let border = |id| match &self.building(id).what {
            What::Military(military) => military.border,
            _ => self.nearest_enemy(id),
        };
        !self.as_first_original(player) || !self.as_first_original(self.node(id).player) || border(id) == Border::Near
    }

    /// Is there anybody inside who can fight?
    pub fn defenders_available(&self, id: ObjId) -> bool {
        match &self.building(id).what {
            What::Military(military) => !military.troops.is_empty(),
            What::Warehouse(warehouse) => {
                (0..RANKS).any(|rank| warehouse.reserve[rank] > 0 || warehouse.people(SOLDIERS[rank]) > 0)
            }
            What::Usual(_) => false,
        }
    }

    pub fn is_under_attack(&self, id: ObjId) -> bool {
        !self.building(id).garrison.attackers.is_empty()
    }

    /// Soldiers to be seen by the flags on the roof: those inside and those just leaving.
    pub fn soldiers_inside(&self, id: ObjId) -> u32 {
        match &self.building(id).what {
            What::Military(military) => (military.troops.len() + self.building(id).garrison.leaving.len()) as u32,
            What::Warehouse(warehouse) => {
                let visual: u32 = SOLDIERS.iter().map(|&job| warehouse.visual.people[job]).sum();
                visual + warehouse.reserve.iter().sum::<u32>()
            }
            What::Usual(_) => 0,
        }
    }

    // The attackers

    /// An attacker for a defender from another building who has none; both know each other
    /// then.
    pub(crate) fn find_attacker_for_helper(&mut self, id: ObjId, helper: ObjId) -> Option<ObjId> {
        const NEAR: u32 = 5;
        let to = self.pos(helper);
        for attacker in self.building(id).garrison.attackers.clone() {
            if !self.is_ready_for_fight(attacker) || self.attack_data(attacker).hunter.is_some() {
                continue;
            }
            let from = self.pos(attacker);
            if from == to
                || (self.world.size().distance(from, to) <= NEAR
                    && self.way_on_foot(from, to, NEAR, false).is_some())
            {
                let attack = self.attack_data_mut(attacker);
                attack.may_be_hunted = false;
                attack.hunter = Some(helper);
                return Some(attacker);
            }
        }
        None
    }

    /// Where an attacker goes: to the flag or to a free place around it, with the ring it
    /// is on.
    pub(crate) fn place_for_attacker(&mut self, id: ObjId, attacker: ObjId) -> Option<(Pt, u32)> {
        const FAR: u32 = 100;
        let (building, flag, from) = (self.pos(id), self.flag_place(id), self.pos(attacker));
        let capturing = matches!(&self.building(id).what, What::Military(m) if m.capturing);
        if !capturing
            && self.can_fight_at(flag, attacker, false)
            && (from == flag || self.way_on_foot(from, flag, crate::path::FAR, false).is_some())
        {
            return Some((flag, 0));
        }
        let mut best: Option<(Pt, u32, usize)> = None;
        for (p, ring) in self.world.size().rings(flag, WAITING_RINGS).collect::<Vec<_>>() {
            if best.is_some_and(|(_, r, _)| ring > r) {
                break;
            }
            if !self.can_wait_at(p, building) {
                continue;
            }
            if from == p {
                return Some((p, ring));
            }
            if let Some(way) = self.way_on_foot(from, p, FAR, false)
                && best.is_none_or(|(_, _, length)| way.len() < length)
            {
                best = Some((p, ring, way.len()));
            }
        }
        best.map(|(p, ring, _)| (p, ring))
    }

    /// The defender looks for the next one to fight with. Answers who comes to the flag.
    pub(crate) fn next_attacker(&mut self, id: ObjId) -> Option<ObjId> {
        // Who cannot get to the flag may stay where he is; he is not asked twice.
        let mut asked = Vec::new();
        loop {
            let mut best: Option<(ObjId, u32)> = None;
            for &attacker in &self.building(id).garrison.attackers {
                let radius = self.attack_data(attacker).radius;
                if self.act(attacker) == Act::AroundBuilding && !asked.contains(&attacker) && best.is_none_or(|(_, r)| radius < r) {
                    best = Some((attacker, radius));
                }
            }
            let (attacker, _) = best?;
            if self.attacks_defender(attacker) {
                return Some(attacker);
            }
            asked.push(attacker);
        }
    }

    /// A place near the flag is free: somebody from farther out takes it.
    pub(crate) fn send_successor(&mut self, id: ObjId, place: Pt, radius: u32) -> bool {
        const NEAR: u32 = 50;
        for attacker in self.building(id).garrison.attackers.clone() {
            if self.act(attacker) == Act::AroundBuilding
                && self.attack_data(attacker).radius > radius
                && self.way_on_foot(self.pos(attacker), place, NEAR, false).is_some()
            {
                self.attacker_moves_up(attacker);
                return true;
            }
        }
        false
    }

    /// The attacker does not want this building any more.
    pub(crate) fn unlink_attacker(&mut self, id: ObjId, attacker: ObjId) {
        let building = self.building_mut(id);
        building.garrison.attackers.retain(|&a| a != attacker);
        if let What::Military(military) = &mut building.what {
            military.far_capturers.retain(|&a| a != attacker);
            if building.garrison.attackers.is_empty() {
                self.regulate_troops(id);
            }
        }
    }

    // The defenders

    /// Asks for somebody who fights with the attacker at the flag. `false`: nobody is left.
    pub(crate) fn call_defender(&mut self, id: ObjId, attacker: ObjId) -> bool {
        // Those about to go elsewhere are needed here.
        for soldier in self.building(id).garrison.leaving.clone() {
            if !self.building(id).garrison.on_mission.contains(&soldier) {
                continue;
            }
            self.building_mut(id).garrison.leaving.retain(|&s| s != soldier);
            let (job, armored) = (self.fig(soldier).job, self.fig(soldier).armored);
            if let What::Warehouse(warehouse) = &mut self.building_mut(id).what {
                count_figure(&mut warehouse.visual, job, armored, -1);
            }
            self.inform_targets(soldier);
            self.soldier_returns(id, soldier);
        }
        if let Some(defender) = self.building(id).garrison.defender {
            self.set_attacker_of(defender, Some(attacker));
            return true;
        }
        let defender = match self.building(id).what {
            What::Military(_) => self.military_provides_defender(id, attacker),
            _ => self.warehouse_provides_defender(id, attacker),
        };
        let Some(defender) = defender else { return false };
        self.building_mut(id).garrison.defender = Some(defender);
        self.leave_building(id, defender);
        true
    }

    /// Sends somebody who fights attackers of another (or this) building in the open.
    pub(crate) fn send_helper(&mut self, id: ObjId, attacker: ObjId) -> Option<ObjId> {
        let goal = self.attack_data(attacker).goal?;
        match self.building(id).what {
            What::Military(_) => self.military_sends_helper(id, attacker, goal),
            _ => self.warehouse_sends_helper(id, attacker, goal),
        }
    }

    /// A soldier is back; the caller has taken him off the map.
    pub(crate) fn soldier_returns(&mut self, id: ObjId, soldier: ObjId) {
        match self.building(id).what {
            What::Military(_) => self.military_soldier_returns(id, soldier),
            _ => self.warehouse_soldier_returns(id, soldier),
        }
    }

    /// He will never come back.
    pub(crate) fn fighter_lost(&mut self, id: ObjId, soldier: ObjId) {
        self.building_mut(id).garrison.on_mission.retain(|&s| s != soldier);
        if self.is_military(id) {
            self.regulate_troops(id);
        }
    }

    // Warehouses

    fn new_fighter(&mut self, id: ObjId, rank: usize, armored: bool, act: Act, task: Task) -> ObjId {
        let (pos, player) = (self.pos(id), self.node(id).player);
        self.new_soldier_on_mission(SOLDIERS[rank], pos, player, id, armored, act, task)
    }

    fn warehouse_sends_helper(&mut self, id: ObjId, attacker: ObjId, goal: ObjId) -> Option<ObjId> {
        let rank = (0..RANKS).rev().find(|&rank| self.warehouse(id).people(SOLDIERS[rank]) > 0)?;
        self.warehouse_mut(id).real.change_people(SOLDIERS[rank], -1);
        let armored = self.warehouse_mut(id).take_armor(SOLDIERS[rank]);
        let task = Task::Help { attacker: Some(attacker), goal: Some(goal) };
        let helper = self.new_fighter(id, rank, armored, Act::ToAttacker, task);
        self.building_mut(goal).garrison.helpers.push(helper);
        self.leave_building(id, helper);
        self.building_mut(id).garrison.on_mission.push(helper);
        Some(helper)
    }

    fn warehouse_provides_defender(&mut self, id: ObjId, attacker: ObjId) -> Option<ObjId> {
        let task = Task::Defend { attacker: Some(attacker) };
        let warehouse = self.warehouse(id);
        let ranks: Vec<usize> =
            (0..RANKS).filter(|&r| warehouse.people(SOLDIERS[r]) > 0 || warehouse.reserve[r] > 0).collect();
        if let Some(i) = self.strength_index(self.node(id).player, ranks.len())
            && let Some(&rank) = ranks.get(i)
        {
            let job = SOLDIERS[rank];
            let warehouse = self.warehouse_mut(id);
            let armored = if warehouse.people(job) > 0 {
                warehouse.real.change_people(job, -1);
                warehouse.take_armor(job)
            } else {
                // From the reserve, which the player sees apart from the stock.
                warehouse.reserve[rank] -= 1;
                let armored = warehouse.reserve_armored[rank] > 0;
                warehouse.reserve_armored[rank] -= u32::from(armored);
                count_figure(&mut warehouse.visual, job, armored, 1);
                armored
            };
            return Some(self.new_fighter(id, rank, armored, Act::DefenderToFlag, task));
        }
        // Somebody on his way to a military building has to stay.
        let leaving = &self.building(id).garrison.leaving;
        if let Some(soldier) = leaving.iter().copied().find(|&s| self.is_resting_soldier(s)) {
            self.building_mut(id).garrison.leaving.retain(|&s| s != soldier);
            self.abrogate(soldier);
            let (rank, armored) = (self.soldier_rank(soldier), self.fig(soldier).armored);
            let defender = self.new_fighter(id, rank, armored, Act::DefenderToFlag, task);
            self.destroy(soldier);
            return Some(defender);
        }
        // So has the first of those who wait for a ship to attack somebody else.
        let soldier = self.defender_from_ship_queue(id)?;
        let (rank, armored) = (self.soldier_rank(soldier), self.fig(soldier).armored);
        let defender = self.new_fighter(id, rank, armored, Act::DefenderToFlag, task);
        self.soldier_gives_up(soldier);
        self.destroy(soldier);
        Some(defender)
    }

    fn warehouse_soldier_returns(&mut self, id: ObjId, soldier: ObjId) {
        let figure = self.fig(soldier);
        let (job, armored, player): (Job, bool, u8) = (figure.job, figure.armored, self.node(id).player);
        let warehouse = self.warehouse_mut(id);
        count_figure(&mut warehouse.real, job, armored, 1);
        count_figure(&mut warehouse.visual, job, armored, 1);
        self.refresh_reserve(id, self.soldier_rank(soldier));
        self.regulate_all_troops(player);
        let garrison = &mut self.building_mut(id).garrison;
        if garrison.defender == Some(soldier) {
            garrison.defender = None;
        } else {
            garrison.on_mission.retain(|&s| s != soldier);
        }
        self.soldier_mut(soldier).home = None;
        self.events.kill.push_back(soldier);
    }

    /// The flag of a warehouse is blocked by a fight, but somebody inside can take part: he
    /// goes to the front of the queue.
    pub(super) fn defender_goes_first(&mut self, id: ObjId) -> bool {
        let leaving = &self.building(id).garrison.leaving;
        let fighter = leaving.iter().position(|&s| self.is_defender(s));
        let Some(fighter) = fighter else { return false };
        let leaving = &mut self.building_mut(id).garrison.leaving;
        if let Some(soldier) = leaving.remove(fighter) {
            leaving.push_front(soldier);
        }
        true
    }
}
