// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Soldiers outside a warehouse.
//!
//! A soldier who lives in a military building, or is on his way there, has no
//! [`Mission`]. When he goes out to fight he gets one, and with it a [`Task`]:
//!
//! | Task | File |
//! |---|---|
//! | [`Task::Attack`] | [`attacker`](super::attacker), across the sea [`sea_attacker`](super::sea_attacker) |
//! | [`Task::Defend`]: fights at the flag of his own building | [`defender`](super::defender) |
//! | [`Task::Help`]: meets attackers in the open, also those of other buildings | [`defender`](super::defender) |
//!
//! What they have in common is here: the way home and fights in the open. Two soldiers who
//! come near each other agree on a place ([`Mission::spot`]), the first one there waits,
//! and with the second one the [fight](crate::fights) begins.
//!
//! A soldier who comes back becomes a new object. The place among his equals in the
//! building depends on it.

pub use super::attacker::Attack;
use super::{Figure, Phase, Role};
use crate::State;
use crate::arena::ObjId;
use crate::data::{BuildingType, Job, SOLDIERS};
use crate::event::Timer;
use crate::geometry::{Dir, Pt};
use crate::numbers::Numbers;
use crate::object::{Blocking, Kind};
use crate::walking::STEP;
use serde::{Deserialize, Serialize};

/// Event numbers; 0 is the step.
const HEAL: u32 = 1;
pub(super) const BLOCK: u32 = 5;

/// Two enemies look for a place to fight this far from the middle between them.
const MEETING_RADIUS: u32 = 5;
/// Enemies this near are fought.
const ENEMY_RADIUS: u32 = 2;
const WAY_HOME: u32 = 100;

/// What a soldier on a mission does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Act {
    /// Has no home and no goal any more; he wanders about.
    Lost,
    WalkingHome,
    /// From a harbour home like other people, by road and by ship; he does not fight.
    TravelsHome,
    /// On the way to a place for a fight in the open.
    MeetEnemy,
    /// He is there and stands until the enemy comes.
    WaitingForFight,
    /// Not on the map himself, see [`fights`](crate::fights).
    Fighting,

    // Attackers
    ToGoal,
    /// Stands near the flag.
    AroundBuilding,
    /// Stands at the flag; a defender will come out.
    WaitingForDefender,
    /// First into the building, which is empty.
    CapturingFirst,
    /// One of those who follow.
    CapturingNext,
    /// To the flag, where a defender waits.
    ToDefender,
    FightingDefender,

    // Attackers from across the sea
    ToHarbor,
    /// Waits for a ship.
    InHarbor,
    /// Has not been ashore yet.
    Aboard,
    /// Goes back to the ship.
    ToShip,

    // Defenders
    DefenderToFlag,
    /// Stands at the flag until the next attacker comes.
    DefenderWaiting,
    DefenderFromFlag,
    /// Helpers: after an attacker.
    ToAttacker,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename = "SoldierTask")]
pub enum Task {
    Attack(Attack),
    /// The attacker he waits for or fights with.
    Defend { attacker: Option<ObjId> },
    /// `goal` is the building that is attacked.
    Help { attacker: Option<ObjId>, goal: Option<ObjId> },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Mission {
    pub act: Act,
    /// The one he wants to fight in the open, and where.
    pub enemy: Option<ObjId>,
    pub spot: Pt,
    pub task: Task,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Soldier {
    /// The building he belongs to.
    pub home: Option<ObjId>,
    pub hit_points: u8,
    healing: Option<Timer>,
    pub mission: Option<Box<Mission>>,
}

impl Soldier {
    /// Those on a mission see a little.
    pub fn sight(&self, numbers: &Numbers) -> u32 {
        if self.mission.is_some() { numbers.soldier_sight } else { 0 }
    }

    /// Defenders at their own flag do not count when it is worked out what a player sees;
    /// their building sees farther.
    pub(crate) fn scouts(&self) -> bool {
        self.mission.as_ref().is_some_and(|m| !matches!(m.task, Task::Defend { .. }))
    }
}

impl State {
    // Access

    pub fn is_figure(&self, id: ObjId) -> bool {
        matches!(self.obj(id).map(|o| &o.kind), Some(Kind::Figure(_)))
    }

    #[track_caller]
    pub fn soldier(&self, id: ObjId) -> &Soldier {
        match &self.fig(id).role {
            Role::Soldier(soldier) => soldier,
            _ => panic!("{id:?} is not a soldier"),
        }
    }

    #[track_caller]
    pub(crate) fn soldier_mut(&mut self, id: ObjId) -> &mut Soldier {
        match &mut self.fig_mut(id).role {
            Role::Soldier(soldier) => soldier,
            _ => panic!("{id:?} is not a soldier"),
        }
    }

    /// The mission of anything on the map that has one.
    pub fn mission(&self, id: ObjId) -> Option<&Mission> {
        match &self.obj(id)?.kind {
            Kind::Figure(figure) => match &figure.role {
                Role::Soldier(soldier) => soldier.mission.as_deref(),
                _ => None,
            },
            _ => None,
        }
    }

    #[track_caller]
    pub(crate) fn mission_mut(&mut self, id: ObjId) -> &mut Mission {
        match &mut self.soldier_mut(id).mission {
            Some(mission) => mission,
            None => panic!("{id:?} is not on a mission"),
        }
    }

    /// What a soldier does. Without a mission he rests.
    pub(crate) fn act(&self, id: ObjId) -> Act {
        self.mission(id).map_or(Act::Lost, |m| m.act)
    }

    pub(crate) fn set_act(&mut self, id: ObjId, act: Act) {
        self.mission_mut(id).act = act;
    }

    #[track_caller]
    pub(crate) fn soldier_rank(&self, id: ObjId) -> usize {
        self.fig(id).job.rank().unwrap_or(0)
    }

    /// A soldier in a military building or on his way there.
    pub(crate) fn is_resting_soldier(&self, id: ObjId) -> bool {
        matches!(&self.fig(id).role, Role::Soldier(soldier) if soldier.mission.is_none())
    }

    pub(crate) fn is_defender(&self, id: ObjId) -> bool {
        self.mission(id).is_some_and(|m| matches!(m.task, Task::Defend { .. } | Task::Help { .. }))
    }

    // Coming into being

    fn soldier_role(&self, job: Job, player: u8, home: ObjId, mission: Option<Box<Mission>>) -> Role {
        let hit_points = self.book(player).rank(job.rank().unwrap_or(0)).health;
        Role::Soldier(Soldier { home: Some(home), hit_points, healing: None, mission })
    }

    /// A soldier on the way to a military building, who will stay there.
    pub(crate) fn new_soldier(&mut self, job: Job, pos: Pt, player: u8, building: ObjId) -> ObjId {
        self.new_figure(job, pos, player, Some(building), self.soldier_role(job, player, building, None))
    }

    fn new_mission(act: Act, spot: Pt, task: Task) -> Option<Box<Mission>> {
        Some(Box::new(Mission { act, enemy: None, spot, task }))
    }

    /// Somebody who comes out of a warehouse to fight.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new_soldier_on_mission(
        &mut self,
        job: Job,
        pos: Pt,
        player: u8,
        home: ObjId,
        armored: bool,
        act: Act,
        task: Task,
    ) -> ObjId {
        let role = self.soldier_role(job, player, home, Self::new_mission(act, pos, task));
        let id = self.new_figure(job, pos, player, None, role);
        let figure = self.fig_mut(id);
        figure.phase = Phase::Job;
        figure.armored = armored;
        id
    }

    /// The same person as a new object, as he stands in a building.
    fn copy_soldier(&mut self, id: ObjId, mission: Option<Box<Mission>>) -> ObjId {
        let pos = self.pos(id);
        let mut figure: Box<Figure> = Box::new(self.fig(id).clone());
        figure.phase = Phase::Job;
        figure.goal = None;
        figure.road = None;
        figure.waiting = false;
        figure.walk.timer = None;
        figure.walk.paused = None;
        figure.walk.moving = false;
        if let Role::Soldier(soldier) = &mut figure.role {
            soldier.healing = None;
            soldier.mission = mission;
        }
        self.add(pos, Kind::Figure(figure))
    }

    /// Somebody inside a military building gets a mission. The old object is gone.
    pub(crate) fn soldier_goes_out(&mut self, id: ObjId, act: Act, task: Task) -> ObjId {
        let new = self.copy_soldier(id, Self::new_mission(act, self.pos(id), task));
        self.destroy(id);
        new
    }

    /// Somebody has come back into a military building; the old object stays for the caller.
    pub(crate) fn soldier_rests(&mut self, id: ObjId) -> ObjId {
        let new = self.copy_soldier(id, None);
        self.start_healing(new);
        new
    }

    fn full_health(&self, id: ObjId) -> u8 {
        self.book(self.fig(id).player).rank(self.soldier_rank(id)).health
    }

    fn start_healing(&mut self, id: ObjId) {
        if self.soldier(id).hit_points < self.full_health(id) {
            let least = self.numbers.healing_pause;
            if least == 0 {
                self.soldier_mut(id).hit_points = self.full_health(id);
                return;
            }
            let wait = least + self.rng.rand(least);
            self.soldier_mut(id).healing = Some(self.events.add(id, wait, HEAL));
        }
    }

    // What the figures call

    /// He is where he belongs and moves in.
    pub(super) fn soldier_goal_reached(&mut self, id: ObjId) {
        let Some(home) = self.soldier(id).home else {
            debug_assert!(false, "a soldier without a home has come home");
            return;
        };
        self.world.remove_figure(self.pos(id), id);
        if self.soldier(id).mission.is_none() {
            self.soldier_moves_in(home, id);
        } else {
            self.soldier_returns(home, id);
        }
    }

    pub(super) fn soldier_walked(&mut self, id: ObjId) {
        match self.mission(id).map(|m| &m.task) {
            Some(Task::Attack(_)) => {
                self.expel_strangers(id);
                self.attacker_walked(id);
            }
            Some(Task::Defend { .. }) => self.defender_walked(id),
            Some(Task::Help { .. }) => self.helper_walked(id),
            None => debug_assert!(false, "a soldier walks about without a mission"),
        }
    }

    /// The part of [`State::soldier_walked`] all of them have.
    pub(super) fn soldier_on_the_way(&mut self, id: ObjId) {
        match self.act(id) {
            Act::WalkingHome => self.walking_home(id),
            Act::MeetEnemy => self.meeting_enemy(id),
            _ => {}
        }
    }

    pub(super) fn soldier_event(&mut self, id: ObjId, event: u32) {
        match event {
            HEAL => {
                self.soldier_mut(id).healing = None;
                if self.fig(id).phase == Phase::Job && self.soldier(id).hit_points < self.full_health(id) {
                    self.soldier_mut(id).hit_points += 1;
                    self.start_healing(id);
                }
            }
            BLOCK => self.attacker_blocks(id),
            _ => debug_assert!(event == STEP, "event {event} for a soldier"),
        }
    }

    /// He does not get to his building, or never comes back to it.
    pub(super) fn soldier_abrogate(&mut self, id: ObjId) {
        let Some(home) = self.soldier_mut(id).home.take() else { return };
        if self.soldier(id).mission.is_none() {
            self.soldier_does_not_come(home, id);
            return;
        }
        if self.act(id) == Act::TravelsHome {
            self.set_act(id, Act::Lost);
        }
        self.fighter_lost(home, id);
    }

    /// Called by [`State::destroy`].
    pub(super) fn end_soldier(&mut self, id: ObjId) {
        let soldier = self.soldier_mut(id);
        let mut timers = [soldier.healing.take(), None];
        if let Some(Task::Attack(attack)) = soldier.mission.as_mut().map(|m| &mut m.task) {
            timers[1] = attack.blocking.take();
        }
        for timer in &mut timers {
            self.events.remove(timer);
        }
    }

    // In a building

    /// The building does not need him any more; he is on his way there.
    pub(crate) fn soldier_not_needed(&mut self, id: ObjId) {
        self.soldier_mut(id).home = None;
        self.go_home(id, None);
    }

    /// He goes to a warehouse. The caller puts him in the queue at the door.
    pub(crate) fn soldier_leaves_for_good(&mut self, id: ObjId, building: ObjId) {
        let road = self.node(building).routes[Dir::SE as usize];
        let figure = self.fig_mut(id);
        figure.road = road;
        figure.road_back = true;
        figure.road_pos = 1;
        self.go_home(id, None);
        self.soldier_mut(id).home = None;
    }

    pub(crate) fn soldier_is_promoted(&mut self, id: ObjId) {
        self.raise_rank(id);
        self.soldier_mut(id).hit_points = self.full_health(id);
    }

    fn raise_rank(&mut self, id: ObjId) {
        let rank = self.soldier_rank(id);
        let figure = self.fig_mut(id);
        let (player, armored) = (figure.player, figure.armored);
        figure.job = SOLDIERS[rank + 1];
        let own = self.player_mut(player);
        own.change_people(SOLDIERS[rank + 1], 1);
        own.change_people(SOLDIERS[rank], -1);
        if armored {
            own.stock.armored[rank + 1] += 1;
            own.stock.armored[rank] -= 1;
        }
    }

    /// An option: the winner of a fight rises. His wounds stay.
    pub(super) fn promote_winner(&mut self, id: ObjId) {
        let options = &self.settings.options;
        if options.battlefield_promotion && self.soldier_rank(id) < usize::from(options.max_rank) {
            self.raise_rank(id);
        }
    }

    pub(crate) fn soldier_loses_armor(&mut self, id: ObjId) {
        let rank = self.soldier_rank(id);
        let figure = self.fig_mut(id);
        figure.armored = false;
        let player = figure.player;
        self.player_mut(player).stock.armored[rank] -= 1;
    }

    /// Armour saves him once.
    pub(crate) fn take_hit(&mut self, id: ObjId, damage: u8) {
        if self.fig(id).armored {
            self.soldier_loses_armor(id);
        } else {
            let soldier = self.soldier_mut(id);
            soldier.hit_points = soldier.hit_points.saturating_sub(damage);
        }
    }

    // On the way home

    pub(super) fn return_home(&mut self, id: ObjId) {
        self.set_act(id, Act::WalkingHome);
        self.walking_home(id);
    }

    /// He has nowhere to go and looks for a flag of his player.
    pub(super) fn soldier_is_lost(&mut self, id: ObjId) {
        self.set_act(id, Act::Lost);
        self.start_wandering(id, None);
        self.wander(id);
    }

    fn walking_home(&mut self, id: ObjId) {
        let Some(home) = self.soldier(id).home else {
            self.soldier_is_lost(id);
            return;
        };
        let (pos, flag) = (self.pos(id), self.flag_place(home));
        if pos == flag {
            self.start_walking(id, Dir::NW);
        } else if pos == self.pos(home) {
            self.world.remove_figure(pos, id);
            self.soldier_returns(home, id);
        } else if let Some(way) = self.way_on_foot(pos, flag, WAY_HOME, false) {
            if !self.fight_nearby_enemy(id, None) {
                self.start_walking(id, way[0]);
            }
        } else {
            self.abrogate(id);
            self.soldier_is_lost(id);
        }
    }

    // Fights in the open

    /// Would he fight now?
    pub(crate) fn is_ready_for_fight(&self, id: ObjId) -> bool {
        matches!(self.act(id), Act::WalkingHome | Act::ToAttacker | Act::ToGoal | Act::AroundBuilding)
    }

    /// Looks for an enemy close by and goes to meet him. `at_flag`: he stands at the flag
    /// of a building of this player whose soldiers have all come out, and fights others who
    /// are in his way right there.
    pub(super) fn fight_nearby_enemy(&mut self, id: ObjId, at_flag: Option<u8>) -> bool {
        let (pos, player) = (self.pos(id), self.fig(id).player);
        debug_assert!(self.mission(id).is_some_and(|m| m.enemy.is_none()));
        let places = std::iter::once(pos).chain(self.world.size().around(pos, ENEMY_RADIUS));
        let enemy = places.flat_map(|p| self.world.figures(p)).copied().find(|&other| {
            self.is_ready_for_fight(other) && {
                let owner = self.fig(other).player;
                Some(owner) != at_flag && !self.is_ally(player, owner)
            }
        });
        let Some(enemy) = enemy else { return false };
        let spot = if at_flag.is_some() { Some(pos) } else { self.meeting_place(id, enemy) };
        let Some(spot) = spot else { return false };
        let mission = self.mission_mut(id);
        mission.enemy = Some(enemy);
        mission.spot = spot;
        mission.act = Act::MeetEnemy;
        let other = self.mission_mut(enemy);
        other.enemy = Some(id);
        other.spot = spot;
        if std::mem::replace(&mut other.act, Act::MeetEnemy) == Act::AroundBuilding {
            // He stands; everybody else goes on after his step.
            self.meeting_enemy(enemy);
        }
        self.meeting_enemy(id);
        true
    }

    /// The free place nearest to the middle between two soldiers.
    fn meeting_place(&mut self, id: ObjId, other: ObjId) -> Option<Pt> {
        let size = self.world.size();
        let pos = self.pos(id);
        let from = self.pos(other);
        let target = size.neighbour(from, self.walk(other).dir);
        // The middle of a line across the edge of the map is on the other side.
        let middle = |a: u16, b: u16, whole: u16| {
            let middle = (a + b) / 2;
            if b.abs_diff(middle) <= whole / 4 {
                middle
            } else if middle >= whole / 2 {
                middle - whole / 2
            } else {
                middle + whole / 2
            }
        };
        let center = if size.shift == 0 {
            Pt::new(middle(pos.x, target.x, size.w), middle(pos.y, target.y, size.h))
        } else {
            size.middle(pos, target)
        };
        let places: Vec<Pt> = std::iter::once(center).chain(size.around(center, MEETING_RADIUS)).collect();
        places.into_iter().find(|&p| {
            self.can_fight_at(p, id, true)
                && (pos == p || self.way_on_foot(pos, p, 2 * MEETING_RADIUS, false).is_some())
                && (from == p || self.way_on_foot(from, p, 2 * MEETING_RADIUS, false).is_some())
        })
    }

    fn meeting_enemy(&mut self, id: ObjId) {
        let mission = self.mission_mut(id);
        let (enemy, spot) = (mission.enemy, mission.spot);
        let Some(enemy) = enemy else {
            // He has given up in the same moment.
            self.give_up_fight(id);
            return;
        };
        let pos = self.pos(id);
        if pos != spot {
            match self.way_on_foot(pos, spot, self.numbers.attack_way, false) {
                Some(way) => self.start_walking(id, way[0]),
                None => self.give_up_fight(id),
            }
        } else if self.act(enemy) == Act::WaitingForFight {
            self.start_fight(enemy, id);
            for fighter in [enemy, id] {
                let mission = self.mission_mut(fighter);
                mission.act = Act::Fighting;
                mission.enemy = None;
            }
        } else if self.can_fight_at(pos, id, false) {
            self.set_act(id, Act::WaitingForFight);
        } else {
            self.give_up_fight(id);
        }
    }

    /// The fight does not take place; both go on with what they were doing.
    fn give_up_fight(&mut self, id: ObjId) {
        self.abort_free_fight(id);
        self.soldier_walked(id);
    }

    fn abort_free_fight(&mut self, id: ObjId) {
        let enemy = self.mission_mut(id).enemy.take();
        self.goes_on_after_abort(id);
        let Some(enemy) = enemy else { return };
        self.mission_mut(enemy).enemy = None;
        let waited = self.act(enemy) == Act::WaitingForFight;
        self.goes_on_after_abort(enemy);
        if waited {
            self.soldier_walked(enemy);
        }
    }

    fn goes_on_after_abort(&mut self, id: ObjId) {
        let mission = self.mission_mut(id);
        match mission.task {
            Task::Attack(_) => mission.act = Act::ToGoal,
            Task::Help { .. } => mission.act = Act::ToAttacker,
            Task::Defend { .. } => debug_assert!(false, "defenders do not fight in the open"),
        }
    }

    // Changes he is told about

    /// He will not carry out his mission: everybody who counts on him is told.
    pub(crate) fn inform_targets(&mut self, id: ObjId) {
        if self.mission_mut(id).enemy.is_some() {
            self.abort_free_fight(id);
        }
        match self.mission_mut(id).task {
            Task::Attack(_) => self.attacker_informs_targets(id),
            Task::Help { .. } => self.helper_informs_targets(id),
            Task::Defend { .. } => {}
        }
    }

    /// His building is gone or belongs to somebody else.
    pub(crate) fn soldier_lost_home(&mut self, id: ObjId) {
        match self.mission_mut(id).task {
            Task::Attack(_) => self.attacker_lost_home(id),
            Task::Defend { .. } => self.defender_lost_home(id),
            Task::Help { .. } => self.soldier_mut(id).home = None,
        }
    }

    /// The same for somebody who had not got out of the door yet.
    pub(crate) fn soldier_lost_home_at_door(&mut self, id: ObjId) {
        self.soldier_mut(id).home = None;
        if !matches!(self.mission_mut(id).task, Task::Defend { .. }) {
            self.inform_targets(id);
        }
        self.set_act(id, Act::Lost);
        self.start_wandering(id, None);
        let dir = Dir::from_index(self.rng.rand(6));
        self.start_walking(id, dir);
    }

    pub(crate) fn soldier_won(&mut self, id: ObjId) {
        self.promote_winner(id);
        match self.mission_mut(id).task {
            Task::Attack(_) => self.attacker_won(id),
            Task::Defend { .. } => self.defender_won(id),
            Task::Help { .. } => self.helper_won(id),
        }
    }

    pub(crate) fn soldier_lost(&mut self, id: ObjId) {
        match self.mission_mut(id).task {
            Task::Defend { .. } => self.defender_lost(id),
            Task::Help { .. } => {
                self.soldier_abrogate(id);
                self.inform_targets(id);
            }
            Task::Attack(_) => {
                self.soldier_abrogate(id);
                self.inform_targets(id);
                self.ship_not_needed(id);
            }
        }
    }

    // Places

    /// Is there a fight on the node, or does an attacker wait there, so that people on
    /// roads have to stop? See [`State::node_available`].
    pub(crate) fn fight_blocks(&self, p: Pt) -> bool {
        self.world.figures(p).iter().any(|&id| match &self.get(id).kind {
            Kind::Fight(fight) => fight.is_active(),
            _ => match self.mission(id) {
                Some(Mission { act: Act::WaitingForDefender, task: Task::Attack(attack), .. }) => {
                    attack.blocking.is_none()
                }
                _ => false,
            },
        })
    }

    /// Can an attacker of the building at `building` wait here?
    pub(crate) fn can_wait_at(&mut self, p: Pt, building: Pt) -> bool {
        let taken = |&id: &ObjId| {
            matches!(self.get(id).kind, Kind::Fight(_))
                || matches!(self.act(id), Act::WaitingForFight | Act::AroundBuilding)
        };
        if !self.person_node(p) || self.world.figures(p).iter().any(taken) {
            return false;
        }
        // Not behind a wall or a cliff.
        let distance = self.world.size().distance(p, building);
        self.way_on_foot(p, building, distance, false).is_some()
    }

    /// Can a soldier fight here? `in_the_open`: not at the flag of a building that may be
    /// attacked.
    pub(crate) fn can_fight_at(&self, p: Pt, soldier: ObjId, in_the_open: bool) -> bool {
        if in_the_open && self.flag_at(p).is_some() {
            let above = self.building_at(self.world.next(p, Dir::NW));
            let fortified = |b: ObjId| {
                let typ = self.building(b).typ;
                typ.is_military() || matches!(typ, BuildingType::HarborBuilding | BuildingType::Headquarters)
            };
            if above.is_some_and(fortified) {
                return false;
            }
        }
        let taken = self.world.figures(p).iter().any(|&id| match &self.get(id).kind {
            Kind::Fight(fight) => fight.is_active(),
            _ => {
                id != soldier
                    && matches!(
                        self.act(id),
                        Act::WaitingForFight | Act::AroundBuilding | Act::WaitingForDefender | Act::DefenderWaiting
                    )
            }
        });
        !taken && matches!(self.blocking(p), Blocking::None | Blocking::Tree | Blocking::Flag)
    }
}
