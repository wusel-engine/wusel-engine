// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Attackers: they walk to a building, wait around it for their turn, fight the defenders
//! at its flag one after the other and move in when nobody is left.
//!
//! Those who come across the sea do more before and after that, see
//! [`sea_attacker`](super::sea_attacker).

use super::soldier::{Act, BLOCK, Task};
use crate::State;
use crate::arena::ObjId;
use crate::data::BuildingType;
use crate::event::Timer;
use crate::geometry::{Dir, Pt};
use crate::notes::{Message, Note};
use crate::settings::Pace;
use serde::{Deserialize, Serialize};

/// An attacker at the flag stops the traffic after this time.
const BLOCK_WAIT: u32 = 10;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Attack {
    pub goal: Option<ObjId>,
    /// Another building may still send somebody after him.
    pub(crate) may_be_hunted: bool,
    /// By player: does he send helpers against this attacker? `None`: not decided yet.
    helpers_come: Vec<Option<bool>>,
    /// The helper who is after him.
    pub(crate) hunter: Option<ObjId>,
    /// The ring around the flag he stands on or walks to, 0 for the flag itself.
    pub(crate) radius: u32,
    /// Runs until he stops the traffic at the flag.
    pub(super) blocking: Option<Timer>,
    /// By sea: where the harbour is from which he starts.
    pub(crate) harbor: Option<Pt>,
    /// By sea: the ship that has put him ashore and waits for him.
    pub ship: Option<ObjId>,
}

impl Attack {
    pub(crate) fn new(goal: ObjId, players: usize, harbor: Option<Pt>) -> Self {
        Self {
            goal: Some(goal),
            may_be_hunted: true,
            helpers_come: vec![None; players],
            hunter: None,
            radius: 0,
            blocking: None,
            harbor,
            ship: None,
        }
    }
}

impl State {
    #[track_caller]
    pub(crate) fn attack_data(&self, id: ObjId) -> &Attack {
        match self.mission(id).map(|m| &m.task) {
            Some(Task::Attack(attack)) => attack,
            _ => panic!("{id:?} is not an attacker"),
        }
    }

    #[track_caller]
    pub(crate) fn attack_data_mut(&mut self, id: ObjId) -> &mut Attack {
        match &mut self.mission_mut(id).task {
            Task::Attack(attack) => attack,
            _ => panic!("{id:?} is not an attacker"),
        }
    }

    pub(super) fn attacker_walked(&mut self, id: ObjId) {
        match self.act(id) {
            Act::ToGoal => self.attacker_goes_on(id),
            Act::ToDefender => self.to_defender(id),
            Act::CapturingFirst => self.capturing_first(id),
            Act::CapturingNext => self.capturing_next(id),
            Act::ToHarbor => self.attacker_to_harbor(id),
            Act::ToShip => self.attacker_to_ship(id),
            _ => self.soldier_on_the_way(id),
        }
    }

    /// Workers and carriers of the enemy who are in the way leave their roads.
    pub(super) fn expel_strangers(&mut self, id: ObjId) {
        let (pos, player) = (self.pos(id), self.fig(id).player);
        let mut near = self.world.figures(pos).to_vec();
        for p in self.world.size().neighbours(pos) {
            let coming = |&f: &ObjId| self.is_figure(f) && self.step_target(f) == pos;
            near.extend(self.world.figures(p).iter().copied().filter(coming));
        }
        for other in near {
            if !self.is_figure(other) {
                continue;
            }
            let figure = self.fig(other);
            if !self.is_ally(player, figure.player) && !figure.job.is_soldier() && figure.walks_on_road() {
                self.abrogate(other);
                self.start_wandering(other, None);
                if !self.walk(other).moving && !self.walk_in_random_dir(other) {
                    self.die(other);
                }
            }
        }
    }

    // On the way

    /// To the building, or to where he can wait for his turn.
    pub(crate) fn attacker_goes_on(&mut self, id: ObjId) {
        self.set_act(id, Act::ToGoal);
        if self.soldier(id).home.is_none() {
            self.inform_targets(id);
            self.ship_not_needed(id);
            self.soldier_is_lost(id);
            return;
        }
        let Some(goal) = self.attack_data(id).goal else {
            self.gives_up_attack(id);
            return;
        };
        let Some((place, radius)) = self.place_for_attacker(goal, id) else {
            self.gives_up_attack(id);
            return;
        };
        self.attack_data_mut(id).radius = radius;
        let pos = self.pos(id);
        if pos == place {
            self.attacker_arrives(id, goal);
        } else if !self.fight_nearby_enemy(id, None) {
            self.maybe_hunted(id, goal);
            match self.way_on_foot(pos, place, self.numbers.attack_way, true) {
                Some(way) => self.start_walking(id, way[0]),
                None => self.gives_up_attack(id),
            }
        }
    }

    /// Home again, on foot or with the ship that waits for him.
    pub(super) fn gives_up_attack(&mut self, id: ObjId) {
        self.inform_targets(id);
        if self.attack_data(id).ship.is_some() {
            self.attacker_to_ship(id);
        } else {
            self.return_home(id);
        }
    }

    /// Now and then a building he passes sends somebody after him.
    fn maybe_hunted(&mut self, id: ObjId, goal: ObjId) {
        const FAR: u32 = 14;
        if !self.attack_data(id).may_be_hunted || self.rng.rand(10) >= 2 {
            return;
        }
        let (pos, player) = (self.pos(id), self.fig(id).player);
        for building in self.world.military_near(pos, 2) {
            let is_hq = self.building(building).typ == BuildingType::Headquarters;
            if (is_hq && building != goal) || self.world.size().distance(pos, self.pos(building)) > FAR {
                continue;
            }
            let owner = self.node(building).player;
            let decided = self.attack_data(id).helpers_come[usize::from(owner)];
            if decided == Some(false)
                || !self.is_ally(owner, self.node(goal).player)
                || !self.can_attack(owner, player)
            {
                continue;
            }
            if decided.is_none() {
                let comes = self.sends_defender(owner);
                self.attack_data_mut(id).helpers_come[usize::from(owner)] = Some(comes);
                if !comes {
                    continue;
                }
            }
            if let Some(helper) = self.send_helper(building, id) {
                let attack = self.attack_data_mut(id);
                attack.hunter = Some(helper);
                attack.may_be_hunted = false;
                break;
            }
        }
    }

    fn attacker_arrives(&mut self, id: ObjId, goal: ObjId) {
        let (pos, flag) = (self.pos(id), self.flag_place(goal));
        let own = self.node(goal).player == self.fig(id).player;
        if pos != flag {
            self.set_act(id, Act::AroundBuilding);
            self.walk_mut(id).dir = looks_at(pos, flag);
            if own && self.military(goal).far_capturers.contains(&id) {
                self.far_capturer_arrived(goal, id, false);
            }
        } else if own {
            self.set_act(id, Act::CapturingNext);
            self.start_walking(id, Dir::NW);
            self.far_capturer_arrived(goal, id, true);
        } else {
            let (player, typ, at) = (self.node(goal).player, self.building(goal).typ, self.pos(goal));
            self.message(player, Message::UnderAttack(typ), Some(at));
            if self.call_defender(goal, id) {
                self.waits_for_defender(id);
            } else {
                self.first_goes_in(id, goal);
            }
        }
    }

    // At the flag

    fn waits_for_defender(&mut self, id: ObjId) {
        self.set_act(id, Act::WaitingForDefender);
        self.attack_data_mut(id).blocking = Some(self.events.add(id, BLOCK_WAIT, BLOCK));
    }

    /// He has waited long enough: nobody passes any more.
    pub(super) fn attacker_blocks(&mut self, id: ObjId) {
        if self.act(id) == Act::WaitingForDefender {
            self.stop_on_roads(self.pos(id), None);
        }
        self.attack_data_mut(id).blocking = None;
    }

    fn first_goes_in(&mut self, id: ObjId, goal: ObjId) {
        self.set_act(id, Act::CapturingFirst);
        self.start_walking(id, Dir::NW);
        if self.is_military(goal) {
            self.capture_begins(goal);
        }
    }

    /// After a fight, or when he finds nobody at the flag.
    fn attacker_continues(&mut self, id: ObjId, goal: ObjId) {
        let at_flag = match self.act(id) {
            Act::FightingDefender => true,
            Act::Fighting => self.flag_place(goal) == self.pos(id),
            _ => false,
        };
        if !at_flag {
            self.attacker_goes_on(id);
        } else if self.call_defender(goal, id) {
            self.waits_for_defender(id);
        } else if self.world_pace() == Pace::Original
            || !self.fight_nearby_enemy(id, Some(self.node(goal).player))
        {
            // (In the original game nobody stops him now.)
            self.first_goes_in(id, goal);
        }
    }

    /// The defender of a building at its flag who waits for the next attacker.
    fn waiting_defender(&self, flag: Pt) -> Option<ObjId> {
        self.world.figures(flag).iter().copied().find(|&f| self.act(f) == Act::DefenderWaiting)
    }

    fn to_defender(&mut self, id: ObjId) {
        const NEAR: u32 = 5;
        let Some(goal) = self.attack_data(id).goal else {
            self.gives_up_attack(id);
            return;
        };
        let (pos, flag) = (self.pos(id), self.flag_place(goal));
        let defender = self.waiting_defender(flag);
        if pos == flag {
            match defender {
                Some(defender) => {
                    self.start_fight(id, defender);
                    self.set_act(id, Act::FightingDefender);
                    self.set_act(defender, Act::Fighting);
                }
                None => self.attacker_continues(id, goal),
            }
        } else if let Some(way) = self.way_on_foot(pos, flag, NEAR, true) {
            self.start_walking(id, way[0]);
        } else {
            self.attacker_goes_on(id);
            if let Some(defender) = defender {
                self.defender_looks_for_attacker(defender);
            }
        }
    }

    /// The defender waits for him. `false`: he does not get there.
    pub(crate) fn attacks_defender(&mut self, id: ObjId) -> bool {
        const NEAR: u32 = 3;
        let Some(goal) = self.attack_data(id).goal else { return false };
        let (pos, radius) = (self.pos(id), self.attack_data(id).radius);
        let Some(way) = self.way_on_foot(pos, self.flag_place(goal), NEAR, true) else {
            self.attacker_goes_on(id);
            return false;
        };
        let waited = self.act(id) == Act::AroundBuilding;
        self.set_act(id, Act::ToDefender);
        if waited {
            // From the flag itself there is no way to go.
            match way.first() {
                Some(&dir) => self.start_walking(id, dir),
                None => debug_assert!(false, "he waits around the building at its flag"),
            }
            self.send_successor(goal, pos, radius);
        }
        true
    }

    // Into the building

    /// The first one stands in the door.
    fn capturing_first(&mut self, id: ObjId) {
        let Some(goal) = self.attack_data(id).goal else {
            self.gives_up_attack(id);
            return;
        };
        let player = self.fig(id).player;
        if self.defenders_available(goal) {
            if self.is_military(goal) {
                self.capture_ends(goal);
            }
            self.set_act(id, Act::ToGoal);
            self.start_walking(id, Dir::SE);
        } else if self.is_military(goal) {
            self.leaves_old_home(id);
            self.capture(goal, player);
            self.attacker_moves_in(id, goal);
            self.capturer_arrived(goal);
        } else {
            let (owner, typ, at) = (self.node(goal).player, self.building(goal).typ, self.pos(goal));
            self.message(owner, Message::Destroyed(typ), Some(at));
            self.note(Note::CastleFalls { player: owner, by: player, at });
            if typ == BuildingType::Headquarters {
                self.castle_falls(player, owner);
            }
            self.destroy(goal);
            self.attack_data_mut(id).goal = None;
            self.gives_up_attack(id);
        }
    }

    fn leaves_old_home(&mut self, id: ObjId) {
        if let Some(home) = self.soldier(id).home {
            self.fighter_lost(home, id);
        }
        self.lose_hunter(id);
        self.ship_not_needed(id);
    }

    fn attacker_moves_in(&mut self, id: ObjId, goal: ObjId) {
        self.soldier_mut(id).home = Some(goal);
        self.world.remove_figure(self.pos(id), id);
        self.soldier_returns(goal, id);
        self.leave_goal(id);
    }

    /// He is one of those who fill a building that was just taken.
    pub(crate) fn attacker_captures(&mut self, id: ObjId) {
        self.set_act(id, Act::CapturingNext);
        self.capturing_next(id);
    }

    fn capturing_next(&mut self, id: ObjId) {
        const NEAR: u32 = 10;
        let Some(goal) = self.attack_data(id).goal else {
            self.gives_up_attack(id);
            return;
        };
        let (pos, flag) = (self.pos(id), self.flag_place(goal));
        if pos == self.pos(goal) {
            self.leaves_old_home(id);
            let from_far = self.is_military(goal) && self.military(goal).far_capturers.contains(&id);
            self.attacker_moves_in(id, goal);
            if self.is_military(goal) && !from_far {
                self.capturer_arrived(goal);
            }
        } else if pos == flag {
            self.start_walking(id, Dir::NW);
            self.need_occupying_troops(goal);
        } else if self.soldier(id).home.is_none() {
            self.leave_goal(id);
            self.need_occupying_troops(goal);
            self.ship_not_needed(id);
            self.soldier_is_lost(id);
        } else if let Some(way) = self.way_on_foot(pos, flag, NEAR, true) {
            self.start_walking(id, way[0]);
        } else {
            self.need_occupying_troops(goal);
            self.gives_up_attack(id);
        }
    }

    // What others tell him

    pub(super) fn attacker_informs_targets(&mut self, id: ObjId) {
        self.lose_hunter(id);
        self.leave_goal(id);
    }

    fn lose_hunter(&mut self, id: ObjId) {
        if let Some(helper) = self.attack_data_mut(id).hunter.take() {
            self.set_attacker_of(helper, None);
        }
    }

    fn leave_goal(&mut self, id: ObjId) {
        if let Some(goal) = self.attack_data_mut(id).goal.take() {
            self.unlink_attacker(goal, id);
        }
    }

    pub(super) fn attacker_lost_home(&mut self, id: ObjId) {
        if self.act(id) != Act::AroundBuilding {
            self.soldier_mut(id).home = None;
            if self.act(id) == Act::TravelsHome {
                self.fig_mut(id).goal = None;
                self.set_act(id, Act::Lost);
            }
            return;
        }
        let (goal, radius) = (self.attack_data(id).goal, self.attack_data(id).radius);
        self.inform_targets(id);
        self.ship_not_needed(id);
        self.soldier_mut(id).home = None;
        self.soldier_is_lost(id);
        if let Some(goal) = goal {
            self.send_successor(goal, self.pos(id), radius);
        }
    }

    pub(super) fn attacker_won(&mut self, id: ObjId) {
        if self.soldier(id).home.is_none() && self.act(id) != Act::FightingDefender {
            self.inform_targets(id);
            self.ship_not_needed(id);
            self.soldier_is_lost(id);
            return;
        }
        match self.attack_data(id).goal {
            Some(goal) => self.attacker_continues(id, goal),
            None => self.gives_up_attack(id),
        }
    }

    /// The building is gone.
    pub(crate) fn attacker_lost_goal(&mut self, id: ObjId) {
        let act = self.act(id);
        self.attack_data_mut(id).goal = None;
        if act == Act::InHarbor {
            self.attacker_leaves_harbor(id);
        } else if matches!(act, Act::WaitingForDefender | Act::AroundBuilding | Act::WaitingForFight) {
            self.gives_up_attack(id);
        }
        if act == Act::WaitingForDefender {
            let mut timer = self.attack_data_mut(id).blocking.take();
            self.events.remove(&mut timer);
            self.node_available(self.pos(id));
        }
    }

    /// The building has enough new soldiers, or belongs to a friend now.
    pub(crate) fn goal_is_full(&mut self, id: ObjId) {
        self.attack_data_mut(id).goal = None;
        if self.act(id) == Act::AroundBuilding {
            self.gives_up_attack(id);
        }
    }

    /// Takes a place nearer to the flag, and the next one takes his.
    pub(crate) fn attacker_moves_up(&mut self, id: ObjId) {
        let (pos, radius) = (self.pos(id), self.attack_data(id).radius);
        self.attacker_goes_on(id);
        if self.walk(id).moving
            && let Some(goal) = self.attack_data(id).goal
        {
            self.send_successor(goal, pos, radius);
        }
    }
}

/// The direction from `from` towards `to`, as he sees it without the edge of the map.
fn looks_at(from: Pt, to: Pt) -> Dir {
    let odd_rows = (from.y ^ to.y) & 1 == 1;
    let left = from.x < to.x || (from.x == to.x && !(odd_rows && from.y & 1 == 1));
    match (from.y.cmp(&to.y), left) {
        (std::cmp::Ordering::Equal, _) => {
            if from.x < to.x {
                Dir::E
            } else {
                Dir::W
            }
        }
        (std::cmp::Ordering::Less, true) => Dir::SE,
        (std::cmp::Ordering::Less, false) => Dir::SW,
        (std::cmp::Ordering::Greater, true) => Dir::NE,
        (std::cmp::Ordering::Greater, false) => Dir::NW,
    }
}
