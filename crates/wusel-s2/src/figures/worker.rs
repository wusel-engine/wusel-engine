// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! What everybody who works in a building has in common: he comes, waits for goods, works,
//! carries the product out and leaves when the building is gone.
//!
//! The work itself is in [`work`](super::work).

use super::Role;
use crate::State;
use crate::arena::ObjId;
use crate::data::{BuildingType, Good, Job, Tool};
use crate::geometry::{Dir, Pt};
use crate::notes::Note;
use crate::object::Kind;
use serde::{Deserialize, Serialize};

/// Event number of the pauses and the work.
pub const WORK: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkState {
    /// Has not come to the building yet, or has left it.
    OnTheWay,
    EnterBuilding,
    /// The pause before the work.
    Pause,
    Working,
    /// The pause after it (craftsmen).
    Rest,
    CarryOut,
    /// Also when production is switched off.
    WaitForGoods,
    /// The flag is full, the product stays inside.
    WaitForSpace,
    /// On the way to a tree, a field, …
    ToWorkplace,
    Return,
    /// Hunter: after the animal.
    Chasing,
    ToShootingPlace,
    WaitingForAnimal,
    Shooting,
    ToCadaver,
    Eviscerating,
    /// Skinner: to what a hunter has left, and at it.
    ToCarcass,
    Skinning,
}

/// What a worker keeps in mind for his trade.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename = "WorkerTask")]
pub struct Task {
    /// The node outside he works at or is going to. It is reserved. A hunter keeps the place
    /// he shoots from here, which is not.
    pub(crate) place: Option<Pt>,
    /// There is something to take at `place`; otherwise he plants or builds.
    pub harvest: bool,
    /// Where a fisher or hunter turns.
    pub look: Option<Dir>,
    /// The fisher has something on the hook.
    pub caught: bool,
    /// The miner of the first game has found something.
    pub found: bool,
    /// Pigs in the farm of the first game.
    pub pigs: u8,
    /// What the charburner brings to the pile.
    pub load: Option<Good>,
    /// What a hunter or skinner is after.
    pub animal: Option<ObjId>,
    /// The armourer makes swords and shields by turns.
    pub shield_next: bool,
    /// What the metalworker is making.
    pub tool: Option<Tool>,
    /// (first game) The miner or the pigs have had enough for one more round of work.
    pub fed: bool,
    /// (first game) So often in a row somebody has found nothing: no node to work at, no ore.
    pub misses: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Worker {
    pub state: WorkState,
    pub building: Option<ObjId>,
    /// What he carries, or keeps until the flag has room.
    pub ware: Option<Good>,
    /// Pieces of it that are out already.
    pub(crate) brought: u8,
    pub task: Task,
    /// The frame before which he does not begin again, with [`Pace::Original`].
    pub(crate) rests_until: u32,
}

impl Worker {
    fn on_the_way(building: Option<ObjId>) -> Self {
        Self {
            state: WorkState::OnTheWay,
            building,
            ware: None,
            brought: 0,
            task: Task::default(),
            rests_until: 0,
        }
    }

    /// He does not belong to a building any more.
    fn forget(&mut self) {
        *self = Self::on_the_way(None);
    }

    /// The node this worker has reserved.
    pub(crate) fn reserves(&self) -> Option<Pt> {
        self.task.place.filter(|_| matches!(self.state, WorkState::ToWorkplace | WorkState::Working))
    }
}

impl State {
    pub(crate) fn new_building_worker(&mut self, job: Job, pos: Pt, player: u8, building: ObjId) -> ObjId {
        let role = Role::Worker(Worker::on_the_way(Some(building)));
        self.new_figure(job, pos, player, Some(building), role)
    }

    #[track_caller]
    pub(crate) fn worker(&self, id: ObjId) -> &Worker {
        match &self.fig(id).role {
            Role::Worker(worker) => worker,
            _ => panic!("{id:?} does not work in a building"),
        }
    }

    #[track_caller]
    pub(crate) fn worker_mut(&mut self, id: ObjId) -> &mut Worker {
        match &mut self.fig_mut(id).role {
            Role::Worker(worker) => worker,
            _ => panic!("{id:?} does not work in a building"),
        }
    }

    pub(crate) fn worker_goal_reached(&mut self, id: ObjId) {
        let Some(building) = self.worker(id).building else { return };
        // It stood open until he came.
        self.close_door(building);
        self.usual_worker_arrived(building);
        self.work_begins(id);
        self.try_to_work(id);
    }

    pub(super) fn worker_walked(&mut self, id: ObjId) {
        let worker = self.worker(id);
        let Some(building) = worker.building else { return };
        let (state, carries) = (worker.state, worker.ware.is_some());
        match state {
            WorkState::EnterBuilding if carries => {
                self.worker_mut(id).state = WorkState::WaitForSpace;
                if self.flag_has_space(self.flag_of(building)) {
                    self.worker_free_place_at_flag(id);
                }
                self.usual_starts_idling(building);
            }
            WorkState::EnterBuilding if self.another_pig(id, building) => {}
            WorkState::EnterBuilding => {
                self.back_from_work(id, building);
                self.try_to_work(id);
            }
            WorkState::CarryOut => self.worker_puts_ware_down(id, building),
            _ => self.work_walked(id),
        }
    }

    /// At the flag, after the work: puts the product down and goes in again.
    pub(crate) fn worker_puts_ware_down(&mut self, id: ObjId, building: ObjId) {
        self.usual_mut(building).working = false;
        let flag = self.flag_of(building);
        let output = self.house(building).output;
        while let Some(good) = self.worker(id).ware
            && self.flag_has_space(flag)
        {
            let player = self.fig(id).player;
            let ware = self.new_ware(good, None, flag);
            self.ware_waits_at_flag(ware, flag);
            self.player_mut(player).change_goods(good, 1);
            let goal = self.find_client_for_ware(ware);
            self.set_ware_goal(ware, goal);
            self.recalc_ware_route(ware);
            self.add_ware_to_flag(flag, ware);
            self.count_produced(player, good.counted());
            self.note(Note::Produced { player, building, good });
            let worker = self.worker_mut(id);
            worker.brought += 1;
            if worker.brought >= output {
                worker.brought = 0;
                worker.ware = None;
            }
        }
        self.start_walking(id, Dir::NW);
        self.worker_mut(id).state = WorkState::EnterBuilding;
    }

    pub(crate) fn try_to_work(&mut self, id: ObjId) {
        let Some(building) = self.worker(id).building else { return };
        if !self.usual(building).stopped && self.work_goods_available(id, building) {
            let pause = self.pause_before_work(id, building);
            let timer = self.events.add(id, pause, WORK);
            self.walk_mut(id).timer = Some(timer);
            self.worker_mut(id).state = WorkState::Pause;
            self.usual_stops_idling(building);
        } else if self.building(building).typ == BuildingType::Skinner {
            // Without pigs he may still find something outside.
            self.pause_again(id, building);
        } else {
            self.worker_mut(id).state = WorkState::WaitForGoods;
            self.usual_starts_idling(building);
        }
    }

    pub(crate) fn worker_got_goods(&mut self, id: ObjId) {
        if self.worker(id).state == WorkState::WaitForGoods {
            self.try_to_work(id);
        }
    }

    pub(crate) fn worker_free_place_at_flag(&mut self, id: ObjId) -> bool {
        if self.worker(id).state != WorkState::WaitForSpace {
            return false;
        }
        self.start_walking(id, Dir::SE);
        self.worker_mut(id).state = WorkState::CarryOut;
        true
    }

    /// The production was switched off. Work that has begun is finished.
    pub(crate) fn worker_stops(&mut self, id: ObjId) {
        let worker = self.worker(id);
        if worker.state == WorkState::Pause
            && let Some(building) = worker.building
        {
            self.stop_walk_timer(id);
            self.worker_mut(id).state = WorkState::WaitForGoods;
            self.usual_starts_idling(building);
        }
    }

    pub(super) fn worker_abrogate(&mut self, id: ObjId) {
        let building = self.worker(id).building;
        self.worker_mut(id).forget();
        if let Some(building) = building {
            self.usual_worker_lost(building);
        }
    }

    /// The building is gone.
    pub(crate) fn worker_lost_work(&mut self, id: ObjId) {
        if self.worker(id).state == WorkState::OnTheWay {
            self.go_home(id, None);
        } else {
            let walks = self.walk(id).moving;
            if !walks {
                self.stop_walk_timer(id);
            }
            self.work_aborted(id);
            self.start_wandering(id, None);
            if !walks {
                self.wander(id);
            }
        }
        if let Some(Kind::Figure(figure)) = self.objects.get_mut(id).map(|o| &mut o.kind)
            && let Role::Worker(worker) = &mut figure.role
        {
            worker.forget();
        }
    }
}
