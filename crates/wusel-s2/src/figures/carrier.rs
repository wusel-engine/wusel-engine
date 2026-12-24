// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Carriers: people and donkeys on roads, helpers with a boat on waterways.

use super::{Phase, Role};
use crate::State;
use crate::arena::ObjId;
use crate::data::Job;
use crate::event::Timer;
use crate::geometry::{Dir, Pt};
use crate::roads::RoadKind;
use crate::settings::Pace;
use crate::wares::Next;
use serde::{Deserialize, Serialize};

/// Period over which the productivity is measured.
const PERIOD: u32 = 6000;
/// From here on (percent) a road gets a donkey; for the original see
/// [`State::road_is_used`].
const BUSY: u32 = 80;
const PRODUCTIVITY: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CarrierKind {
    Normal,
    Donkey,
    Boat,
}

impl CarrierKind {
    fn job(self) -> Job {
        match self {
            Self::Normal => Job::Helper,
            Self::Donkey => Job::PackDonkey,
            Self::Boat => Job::BoatCarrier,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CarrierState {
    /// Has not reached his road yet, or has none.
    OnTheWay,
    /// Stands in the middle of the road, in the first game at the pace of the original next to one of its ends.
    WaitForWare,
    ToMiddle,
    /// On the way to an end where something waits.
    Fetch,
    Carry,
    /// Carries a ware from the flag into the building behind it.
    CarryToBuilding,
    LeaveBuilding,
    /// One step before a full flag.
    WaitForSpace,
    /// Found the flag full after all and steps back once.
    ComeBack,
    /// A boat without a waterway looks for land.
    Adrift,
    /// New on his road: in the first game he goes to its middle (at the pace of the original: to its other end) before he
    /// does anything.
    Settle,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Carrier {
    pub kind: CarrierKind,
    pub state: CarrierState,
    /// Only for the looks.
    pub fat: bool,
    /// Where he works.
    pub road: Option<ObjId>,
    pub ware: Option<ObjId>,
    /// Percent of the last period.
    pub productivity: u32,
    /// Waits since this frame; a renderer plays the small idle animations from it.
    pub idle_since: u32,
    timer: Option<Timer>,
    worked: u32,
    working_since: Option<u32>,
    shore: Vec<Dir>,
    /// How often he has come to an end in vain while others work on his road too.
    turns: u8,
}

impl State {
    pub(crate) fn new_carrier(
        &mut self,
        kind: CarrierKind,
        pos: Pt,
        player: u8,
        road: Option<ObjId>,
        goal: ObjId,
    ) -> ObjId {
        let fat = self.rng.rand(2) != 0;
        let carrier = Carrier {
            kind,
            state: CarrierState::OnTheWay,
            fat,
            road,
            ware: None,
            productivity: 0,
            idle_since: 0,
            timer: None,
            worked: 0,
            working_since: None,
            shore: Vec::new(),
            turns: 0,
        };
        self.new_figure(kind.job(), pos, player, Some(goal), Role::Carrier(carrier))
    }

    #[track_caller]
    pub(crate) fn carrier(&self, id: ObjId) -> &Carrier {
        match &self.fig(id).role {
            Role::Carrier(carrier) => carrier,
            _ => panic!("{id:?} is not a carrier"),
        }
    }

    #[track_caller]
    fn carrier_mut(&mut self, id: ObjId) -> &mut Carrier {
        match &mut self.fig_mut(id).role {
            Role::Carrier(carrier) => carrier,
            _ => panic!("{id:?} is not a carrier"),
        }
    }

    pub(crate) fn carrier_state(&self, id: ObjId) -> CarrierState {
        self.carrier(id).state
    }

    pub(crate) fn carrier_productivity(&self, id: ObjId) -> u32 {
        self.carrier(id).productivity
    }

    fn set_carrier(&mut self, id: ObjId, state: CarrierState) {
        self.carrier_mut(id).state = state;
    }

    /// (kind, where he works); only for carriers at work.
    #[track_caller]
    fn work_road(&self, id: ObjId) -> (CarrierKind, ObjId) {
        let carrier = self.carrier(id);
        match carrier.road {
            Some(road) => (carrier.kind, road),
            None => panic!("{id:?} has no road"),
        }
    }

    /// The next step along the road.
    fn walk_on(&mut self, id: ObjId) {
        let figure = self.fig(id);
        if let Some(road) = figure.road {
            let dir = self.road(road).step(figure.road_back, figure.road_pos);
            self.start_walking(id, dir);
        }
    }

    /// Turns round on the spot.
    fn turn_round(&mut self, id: ObjId, length: usize) {
        let figure = self.fig_mut(id);
        figure.road_back = !figure.road_back;
        figure.road_pos = length - figure.road_pos;
    }

    pub(super) fn carrier_goal_reached(&mut self, id: ObjId) {
        let timer = self.events.add(id, PERIOD, PRODUCTIVITY);
        self.carrier_mut(id).timer = Some(timer);
        self.carrier_works(id);
        let (kind, road) = self.work_road(id);
        if kind == CarrierKind::Normal {
            // A road that became a donkey road before it had somebody has asked for none yet.
            self.try_get_donkey(road);
        }
        let Some(flag) = self.flag_at(self.pos(id)) else { return };
        let Some(dir) = Dir::ALL.into_iter().find(|&d| self.node(flag).routes[d as usize] == Some(road)) else {
            debug_assert!(false, "the carrier does not find his road");
            return;
        };
        self.start_walking(id, dir);
        let back = self.road(road).ends[0] != flag;
        let figure = self.fig_mut(id);
        figure.road = Some(road);
        figure.road_pos = 0;
        figure.road_back = back;
        if self.is_first(self.fig(id).player) {
            self.set_carrier(id, CarrierState::Settle);
            return;
        }
        self.set_carrier(id, CarrierState::ToMiddle);
        if self.are_ware_jobs(road, back, kind, true) {
            if let Some(ware) = self.take_ware_from_flag(flag, dir, false, Some(id)) {
                let to = self.road(road).ends[usize::from(!back)];
                self.ware_carried_to(ware, to);
                let carrier = self.carrier_mut(id);
                carrier.ware = Some(ware);
                carrier.state = CarrierState::Carry;
                self.road_is_used(road);
            }
        } else if self.are_ware_jobs(road, !back, kind, false) {
            self.set_carrier(id, CarrierState::Fetch);
        }
    }

    pub(super) fn carrier_walked(&mut self, id: ObjId) {
        match self.carrier_state(id) {
            CarrierState::ToMiddle => self.carrier_to_middle(id),
            CarrierState::Settle => self.carrier_settles(id),
            CarrierState::Fetch => {
                let (_, road) = self.work_road(id);
                if self.fig(id).road_pos == self.road(road).len() {
                    self.carrier_takes_ware(id, false);
                } else {
                    self.walk_on(id);
                }
            }
            CarrierState::Carry => self.carrier_carries(id),
            CarrierState::CarryToBuilding => {
                if let Some(ware) = self.carrier_mut(id).ware.take() {
                    match self.node_at(self.pos(id)) {
                        Some(node) => self.building_gets_ware(node, ware),
                        None => debug_assert!(false, "carried a ware to nowhere"),
                    }
                }
                self.set_carrier(id, CarrierState::LeaveBuilding);
                self.start_walking(id, Dir::SE);
            }
            CarrierState::LeaveBuilding => {
                let (_, road) = self.work_road(id);
                let figure = self.fig_mut(id);
                figure.road = Some(road);
                let back = figure.road_back;
                let dir = self.road(road).step(back, self.road(road).len() - 1);
                self.walk_mut(id).dir = dir;
                self.carrier_looks_for_wares(id);
            }
            CarrierState::ComeBack => {
                let (_, road) = self.work_road(id);
                self.turn_round(id, self.road(road).len());
                self.set_carrier(id, CarrierState::Carry);
                self.carrier_carries(id);
            }
            CarrierState::Adrift => self.carrier_drifts(id),
            CarrierState::OnTheWay | CarrierState::WaitForWare | CarrierState::WaitForSpace => {}
        }
    }

    fn carrier_settles(&mut self, id: ObjId) {
        let (kind, road) = self.work_road(id);
        let (pos, back) = (self.fig(id).road_pos, self.fig(id).road_back);
        let length = self.road(road).len();
        let far = if self.rests_at_end(id) { length - 1 } else { length / 2 };
        if pos < far {
            self.walk_on(id);
        } else if self.are_ware_jobs(road, back, kind, false) || !self.are_ware_jobs(road, !back, kind, false) {
            self.set_carrier(id, CarrierState::ToMiddle);
            self.carrier_to_middle(id);
        } else {
            self.set_carrier(id, CarrierState::Fetch);
            self.carrier_walked(id);
        }
    }

    /// Carriers of the first game do not go to the middle of their road when there is nothing to do, but to the end
    /// they do not come from.
    fn rests_at_end(&self, id: ObjId) -> bool {
        self.as_first_original(self.fig(id).player)
    }

    /// He has come to the last node before a flag, and nothing waits there. Together with others he does not stand
    /// about, but goes to and fro, and after four times away.
    fn carrier_turns_in_vain(&mut self, id: ObjId, road: ObjId) {
        const PATIENCE: u8 = 4;
        let turns = &mut self.carrier_mut(id).turns;
        *turns += 1;
        if *turns < PATIENCE {
            self.turn_round(id, self.road(road).len());
            self.walk_on(id);
            return;
        }
        let kind = self.carrier(id).kind;
        self.carrier_quits_road(road, kind, id);
        self.stop_productivity(id);
        self.carrier_mut(id).road = None;
        self.set_carrier(id, CarrierState::OnTheWay);
        self.go_home(id, None);
        if self.fig(id).phase == Phase::GoHome {
            self.walk_to_goal(id);
        } else {
            self.wander(id);
        }
    }

    fn carrier_to_middle(&mut self, id: ObjId) {
        let (kind, road) = self.work_road(id);
        let length = self.road(road).len();
        let (pos, back) = (self.fig(id).road_pos, self.fig(id).road_back);
        if self.are_ware_jobs(road, back, kind, false) {
            // Something behind him.
            self.turn_round(id, length);
            self.set_carrier(id, CarrierState::Fetch);
            self.walk_on(id);
        } else if self.rests_at_end(id) && pos >= length {
            self.turn_round(id, length);
            self.walk_on(id);
        } else if self.rests_at_end(id) && pos + 1 < length {
            self.walk_on(id);
        } else if self.rests_at_end(id) && !self.road(road).extra.is_empty() {
            self.carrier_turns_in_vain(id, road);
        } else if self.rests_at_end(id) || pos == length / 2 || pos == length / 2 + length % 2 {
            self.set_carrier(id, CarrierState::WaitForWare);
            let walk = self.walk_mut(id);
            // They wait with their face to the viewer.
            walk.dir = if matches!(walk.dir, Dir::W | Dir::NW | Dir::SW) { Dir::SW } else { Dir::SE };
            self.carrier_rests(id);
            self.carrier_mut(id).idle_since = self.events.now();
        } else {
            if pos > length / 2 {
                self.turn_round(id, length);
            }
            self.walk_on(id);
        }
    }

    fn carrier_carries(&mut self, id: ObjId) {
        let (kind, road) = self.work_road(id);
        let length = self.road(road).len();
        let (pos, back) = (self.fig(id).road_pos, self.fig(id).road_back);
        let Some(ware) = self.carrier(id).ware else {
            debug_assert!(false, "carries nothing");
            return;
        };
        let flag = self.road(road).ends[usize::from(!back)];
        if pos == length {
            let entrance = self.entrance_at(flag);
            if entrance.is_some() {
                self.recalc_ware_route(ware);
            }
            if let Some(entrance) = entrance.filter(|_| self.ware(ware).next == Next::Road(Dir::NW)) {
                self.set_carrier(id, CarrierState::CarryToBuilding);
                self.start_walking(id, Dir::NW);
                self.fig_mut(id).road = Some(entrance);
                let building = self.other_end(entrance, flag);
                self.ware_carried_to(ware, building);
            } else if self.flag_has_space(flag) {
                self.carrier_mut(id).ware = None;
                self.put_down(ware, flag, entrance.is_none());
                self.carrier_looks_for_wares(id);
            } else if self.are_ware_jobs(road, !back, kind, true) {
                // Swaps with one that waits for him.
                self.carrier_mut(id).ware = None;
                self.carrier_takes_ware(id, true);
                self.put_down(ware, flag, entrance.is_none());
            } else {
                self.set_carrier(id, CarrierState::ComeBack);
                self.turn_round(id, length);
                let dir = self.walk(id).dir.opposite();
                self.start_walking(id, dir);
            }
        } else if pos == length - 1 {
            if self.flag_has_space(flag) || self.ware_wants_in(ware, flag) || self.are_ware_jobs(road, !back, kind, true)
            {
                self.walk_on(id);
            } else {
                self.set_carrier(id, CarrierState::WaitForSpace);
                let dir = self.road(road).step(back, pos);
                self.walk_mut(id).dir = dir;
            }
        } else {
            self.walk_on(id);
        }
    }

    fn put_down(&mut self, ware: ObjId, flag: ObjId, look_for_way: bool) {
        self.ware_waits_at_flag(ware, flag);
        if look_for_way {
            self.recalc_ware_route(ware);
        }
        self.add_ware_to_flag(flag, ware);
    }

    /// The piece of road from a flag to the door behind it.
    fn entrance_at(&self, flag: ObjId) -> Option<ObjId> {
        self.node(flag).routes[Dir::NW as usize].filter(|&r| self.road(r).len() == 1)
    }

    fn ware_wants_in(&mut self, ware: ObjId, flag: ObjId) -> bool {
        if self.entrance_at(flag).is_none() {
            return false;
        }
        self.recalc_ware_route(ware);
        self.ware(ware).next == Next::Road(Dir::NW)
    }

    fn carrier_looks_for_wares(&mut self, id: ObjId) {
        let (kind, road) = self.work_road(id);
        let back = self.fig(id).road_back;
        if self.are_ware_jobs(road, !back, kind, true) {
            self.carrier_takes_ware(id, false);
            return;
        }
        let more = self.are_ware_jobs(road, back, kind, false);
        self.set_carrier(id, if more { CarrierState::Fetch } else { CarrierState::ToMiddle });
        self.leave_flag(id);
    }

    /// Goes back the way he came.
    fn leave_flag(&mut self, id: ObjId) {
        let figure = self.fig_mut(id);
        figure.road_back = !figure.road_back;
        figure.road_pos = 0;
        self.walk_on(id);
    }

    fn carrier_takes_ware(&mut self, id: ObjId, swap: bool) {
        let (_, road) = self.work_road(id);
        let back = self.fig(id).road_back;
        let flag = self.road(road).ends[usize::from(!back)];
        let dir = self.walk(id).dir.opposite();
        match self.take_ware_from_flag(flag, dir, swap, Some(id)) {
            Some(ware) => {
                let to = self.road(road).ends[usize::from(back)];
                self.ware_carried_to(ware, to);
                let carrier = self.carrier_mut(id);
                carrier.ware = Some(ware);
                carrier.state = CarrierState::Carry;
                carrier.turns = 0;
                self.road_is_used(road);
            }
            None => self.set_carrier(id, CarrierState::ToMiddle),
        }
        self.leave_flag(id);
    }

    // What others tell him

    /// A ware waits at `from`. Returns whether he fetches it.
    pub(crate) fn carrier_add_ware_job(&mut self, id: ObjId, from: ObjId) -> bool {
        let state = self.carrier_state(id);
        if !matches!(state, CarrierState::WaitForWare | CarrierState::ToMiddle | CarrierState::WaitForSpace) {
            return false;
        }
        let (_, road) = self.work_road(id);
        let second_end = self.road(road).ends[1] == from;
        let behind = self.fig(id).road_back == second_end;
        match state {
            CarrierState::WaitForWare => {
                if behind {
                    self.turn_round(id, self.road(road).len());
                }
                self.walk_on(id);
                self.carrier_works(id);
                self.set_carrier(id, CarrierState::Fetch);
                true
            }
            // Behind him: he looks for it at the next node.
            CarrierState::ToMiddle if behind => false,
            CarrierState::ToMiddle => {
                self.set_carrier(id, CarrierState::Fetch);
                true
            }
            // He can swap now.
            _ if !behind => {
                self.walk_on(id);
                self.set_carrier(id, CarrierState::Carry);
                true
            }
            _ => false,
        }
    }

    /// Something he may be going to fetch is not there any more.
    pub(crate) fn carrier_remove_ware_job(&mut self, id: ObjId) {
        if self.carrier_state(id) == CarrierState::Fetch {
            let (kind, road) = self.work_road(id);
            if !self.are_ware_jobs(road, !self.fig(id).road_back, kind, false) {
                self.set_carrier(id, CarrierState::ToMiddle);
            }
        }
    }

    pub(crate) fn carrier_space_at_flag(&mut self, id: ObjId, second_end: bool) -> bool {
        if self.carrier_state(id) != CarrierState::WaitForSpace || self.fig(id).road_back == second_end {
            return false;
        }
        self.walk_on(id);
        self.set_carrier(id, CarrierState::Carry);
        true
    }

    /// His road was split into two; he keeps the one he is on. Answers with that and the other one.
    pub(crate) fn carrier_keeps_part(&mut self, id: ObjId, first: ObjId, second: ObjId) -> (ObjId, ObjId) {
        let figure = self.fig(id);
        let on_first = match self.carrier_state(id) {
            CarrierState::OnTheWay => figure.goal == Some(self.road(first).ends[0]),
            CarrierState::CarryToBuilding | CarrierState::LeaveBuilding => {
                let flag = figure.road.map(|r| self.road(r).ends[0]);
                self.road(first).ends.iter().any(|&e| Some(e) == flag)
            }
            _ => figure.road == Some(first),
        };
        let (own, other) = if on_first { (first, second) } else { (second, first) };
        self.carrier_mut(id).road = Some(own);
        let kind = self.carrier(id).kind;
        match self.carrier_state(id) {
            CarrierState::WaitForWare => {
                self.set_carrier(id, CarrierState::ToMiddle);
                self.carrier_to_middle(id);
            }
            CarrierState::Fetch => {
                if !self.are_ware_jobs(own, !self.fig(id).road_back, kind, false) {
                    self.set_carrier(id, CarrierState::ToMiddle);
                }
            }
            _ => {}
        }
        (own, other)
    }

    pub(crate) fn carrier_road_split(&mut self, id: ObjId, first: ObjId, second: ObjId) {
        let (own, other) = self.carrier_keeps_part(id, first, second);
        let kind = self.carrier(id).kind;
        let place = usize::from(kind == CarrierKind::Donkey);
        if self.road(own).carriers[place] != Some(id) {
            self.road_mut(own).carriers[place] = Some(id);
            self.road_mut(other).carriers[place] = None;
        }
        match kind {
            CarrierKind::Normal => match self.road_mut(other).extra.pop() {
                Some(helper) => self.road_mut(other).carriers[0] = Some(helper),
                None => self.find_carrier_for_road(other),
            },
            CarrierKind::Donkey => {
                let donkey = self.order_donkey(other);
                self.road_mut(other).carriers[1] = donkey;
            }
            CarrierKind::Boat => {}
        }
    }

    pub(crate) fn is_carrier_of(&self, id: ObjId, road: ObjId) -> bool {
        matches!(&self.fig(id).role, Role::Carrier(c) if c.road == Some(road))
    }

    /// He brings something in from the end of his road, or comes out again.
    pub(crate) fn carrier_in_building(&self, id: ObjId) -> bool {
        matches!(&self.fig(id).role, Role::Carrier(c) if matches!(c.state, CarrierState::CarryToBuilding | CarrierState::LeaveBuilding))
    }

    pub(crate) fn carrier_works_on(&mut self, id: ObjId, road: ObjId) {
        self.carrier_mut(id).road = Some(road);
    }

    /// His road goes on behind the flag that was its end.
    pub(crate) fn carrier_road_joined(&mut self, id: ObjId) {
        self.carrier_ware_follows_road(id);
        let (kind, road) = self.work_road(id);
        match self.carrier_state(id) {
            CarrierState::WaitForWare => {
                self.carrier_works(id);
                self.set_carrier(id, CarrierState::ToMiddle);
                self.carrier_to_middle(id);
            }
            // (there was no room at the flag)
            CarrierState::WaitForSpace => {
                self.set_carrier(id, CarrierState::Carry);
                self.carrier_carries(id);
            }
            CarrierState::Fetch if !self.are_ware_jobs(road, !self.fig(id).road_back, kind, false) => {
                self.set_carrier(id, CarrierState::ToMiddle);
            }
            _ => {}
        }
    }

    pub(crate) fn carrier_ware_follows_road(&mut self, id: ObjId) {
        let figure = self.fig(id);
        if let Role::Carrier(Carrier { state: CarrierState::Carry, ware: Some(ware), .. }) = figure.role
            && let Some(road) = figure.road
        {
            let to = self.road(road).ends[usize::from(!figure.road_back)];
            self.ware_carried_to(ware, to);
        }
    }

    // The end of the work

    /// The road is gone.
    pub(crate) fn carrier_lost_road(&mut self, id: ObjId) {
        self.carrier_mut(id).road = None;
        self.stop_productivity(id);
        let state = self.carrier_state(id);
        if state == CarrierState::OnTheWay {
            self.go_home(id, None);
            return;
        }
        self.carrier_loses_ware(id);
        let stands = matches!(state, CarrierState::WaitForWare | CarrierState::WaitForSpace);
        if self.carrier(id).kind == CarrierKind::Boat
            && let Some(shore) = self.way_to_shore(id, stands)
        {
            let carrier = self.carrier_mut(id);
            carrier.shore = shore;
            carrier.state = CarrierState::Adrift;
            let figure = self.fig_mut(id);
            figure.road = None;
            figure.road_pos = 0;
            if stands {
                self.carrier_drifts(id);
            }
            return;
        }
        self.start_wandering(id, None);
        if stands {
            self.wander(id);
        }
        self.set_carrier(id, CarrierState::OnTheWay);
    }

    /// The way of a boat to a coast nearby where a person can walk on.
    fn way_to_shore(&mut self, id: ObjId, stands: bool) -> Option<Vec<Dir>> {
        const RADIUS: u32 = 5;
        let from = if stands { self.pos(id) } else { self.step_target(id) };
        let coast: Vec<Pt> = self
            .world
            .size()
            .around(from, RADIUS)
            .filter(|&p| self.world.sea_from_coast(p) != 0 && self.person_node(p))
            .collect();
        coast.into_iter().find_map(|p| self.way_by_ship(from, p, RADIUS * 10))
    }

    fn carrier_drifts(&mut self, id: ObjId) {
        let done = self.fig(id).road_pos;
        match self.carrier(id).shore.get(done).copied() {
            Some(dir) => {
                self.start_walking(id, dir);
                self.fig_mut(id).road_pos += 1;
            }
            None => {
                let carrier = self.carrier_mut(id);
                carrier.state = CarrierState::OnTheWay;
                carrier.shore = Vec::new();
                self.start_wandering(id, None);
                self.wander(id);
            }
        }
    }

    pub(super) fn carrier_abrogate(&mut self, id: ObjId) {
        let carrier = self.carrier(id);
        let (kind, state) = (carrier.kind, carrier.state);
        let Some(road) = carrier.road else { return };
        self.stop_productivity(id);
        // While he was in the building the other one left the wares to him.
        let other = self.road(road).carriers[usize::from(kind != CarrierKind::Donkey)];
        if let Some(other) = other
            && matches!(state, CarrierState::CarryToBuilding | CarrierState::LeaveBuilding)
        {
            let waiting = [false, true].into_iter().find(|&end| self.are_ware_jobs(road, end, kind, true));
            if let Some(end) = waiting {
                self.carrier_add_ware_job(other, self.road(road).ends[usize::from(end)]);
            }
        }
        self.carrier_quits_road(road, kind, id);
        self.carrier_mut(id).road = None;
        self.carrier_loses_ware(id);
        self.set_carrier(id, CarrierState::OnTheWay);
    }

    fn carrier_loses_ware(&mut self, id: ObjId) {
        if let Some(ware) = self.carrier_mut(id).ware.take() {
            let player = self.fig(id).player;
            self.lose_ware(ware, player);
            self.destroy(ware);
        }
    }

    pub(super) fn end_carrier(&mut self, id: ObjId) {
        self.carrier_loses_ware(id);
        self.stop_productivity(id);
    }

    // Productivity

    fn stop_productivity(&mut self, id: ObjId) {
        let mut timer = self.carrier_mut(id).timer.take();
        self.events.remove(&mut timer);
    }

    fn carrier_works(&mut self, id: ObjId) {
        let now = self.events.now();
        self.carrier_mut(id).working_since.get_or_insert(now);
    }

    fn carrier_rests(&mut self, id: ObjId) {
        let now = self.events.now();
        let carrier = self.carrier_mut(id);
        if let Some(since) = carrier.working_since.take() {
            carrier.worked += now - since;
        }
    }

    /// The end of a period.
    pub(super) fn carrier_event(&mut self, id: ObjId) {
        let now = self.events.now();
        let by_productivity = self.pace(self.fig(id).player) == Pace::Roots;
        let timer = self.events.add(id, PERIOD, PRODUCTIVITY);
        let carrier = self.carrier_mut(id);
        carrier.timer = Some(timer);
        if let Some(since) = &mut carrier.working_since {
            carrier.worked += now - *since;
            *since = now;
        }
        carrier.productivity = std::mem::take(&mut carrier.worked) * 100 / PERIOD;
        if by_productivity
            && carrier.productivity >= BUSY
            && carrier.kind == CarrierKind::Normal
            && let Some(road) = carrier.road
            && self.road(road).kind == RoadKind::Normal
        {
            self.upgrade_road(road);
        }
    }
}
