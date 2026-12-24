// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Flags: crossings of roads where up to eight goods lie and wait for a carrier.

use crate::State;
use crate::arena::ObjId;
use crate::data::Good;
use crate::figures::carrier::CarrierState;
use crate::geometry::{Dir, Pt};
use crate::ground::SurfaceKind;
use crate::notes::Note;
use crate::object::{Kind, RoadNode};
use crate::wares::Next;
use serde::{Deserialize, Serialize};

/// Goods a flag has room for.
pub const FLAG_WARES: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlagLook {
    Normal,
    /// On a donkey road.
    Large,
    /// At the water.
    Water,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Flag {
    pub node: RoadNode,
    pub look: FlagLook,
    /// In the order they arrived; the first lies in the middle.
    pub wares: Vec<ObjId>,
    /// People from burned warehouses who could not get here: (number of the warehouse,
    /// frame).
    unreachable: [(u32, u32); 4],
}

/// How long people from a burned warehouse do not try the same flag again.
const RETRY: u32 = 2000;

impl State {
    /// Puts up a flag, into a road if there is one. The checks are up to the caller.
    pub(crate) fn new_flag(&mut self, p: Pt, player: u8) -> ObjId {
        let wet = self.world.around(p).iter().any(|s| s.kind == SurfaceKind::Water);
        let id = self.add(p, Kind::Flag(Box::new(Flag {
            node: RoadNode::new(player),
            look: if wet { FlagLook::Water } else { FlagLook::Normal },
            wares: Vec::new(),
            unreachable: [(u32::MAX, 0); 4],
        })));
        if let Some((flag, dir)) = self.road_flag(p, None)
            && let Some(road) = self.node(flag).routes[dir as usize]
        {
            self.split_road(road, id);
            // The splitting only knows normal and large flags.
            if wet {
                self.flag_mut(id).look = FlagLook::Water;
            }
        }
        self.world.set_object(p, Some(id));
        self.deposit_moves(p);
        id
    }

    pub(crate) fn end_flag(&mut self, id: ObjId) {
        self.unplace(id);
        self.lose_wares_at_flag(id);
        self.destroy_all_roads(id);
    }

    fn lose_wares_at_flag(&mut self, id: ObjId) {
        let player = self.node(id).player;
        for ware in std::mem::take(&mut self.flag_mut(id).wares) {
            self.lose_ware(ware, player);
            self.destroy(ware);
        }
        self.flag_destroyed(player, id);
    }

    /// The flag goes to another player, with the military building behind it.
    pub fn capture_flag(&mut self, id: ObjId, player: u8) {
        for dir in Dir::ALL {
            if dir != Dir::NW {
                self.destroy_road_from(id, dir);
            }
        }
        self.lose_wares_at_flag(id);
        self.node_mut(id).player = player;
    }

    pub fn flag_has_space(&self, id: ObjId) -> bool {
        self.flag(id).wares.len() < FLAG_WARES
    }

    /// Puts a ware down at the flag and calls someone who carries it on.
    pub(crate) fn add_ware_to_flag(&mut self, flag: ObjId, ware: ObjId) {
        let next = self.ware(ware).next;
        self.flag_mut(flag).wares.push(ware);
        if let Next::Road(dir) = next {
            match self.node(flag).routes[dir as usize] {
                Some(road) => self.add_ware_job(road, flag),
                None => debug_assert!(false, "ware waits for a road that does not exist"),
            }
        }
        self.note(Note::FlagChanged { at: self.pos(flag) });
    }

    /// Takes the most urgent ware for a road away from the flag. `swap` means that the
    /// carrier puts another one down at the same time, so nobody has to know about the space.
    pub(crate) fn take_ware_from_flag(
        &mut self,
        flag: ObjId,
        dir: Dir,
        swap: bool,
        carrier: Option<ObjId>,
    ) -> Option<ObjId> {
        let player = self.node(flag).player;
        let mut best: Option<(usize, u8)> = None;
        for (i, &ware) in self.flag(flag).wares.iter().enumerate() {
            let ware = self.ware(ware);
            if ware.next != Next::Road(dir) {
                continue;
            }
            let priority = self.transport_priority(player, ware.good);
            if best.is_none_or(|(_, p)| priority < p) {
                best = Some((i, priority));
            }
        }
        let ware = best.map(|(i, _)| self.flag_mut(flag).wares.remove(i));
        if let Some(road) = self.node(flag).routes[dir as usize] {
            self.ware_job_removed(road, carrier);
        }
        if ware.is_some() && !swap {
            self.space_at_flag(flag);
        }
        ware
    }

    /// Tells those who wait to put something down here.
    fn space_at_flag(&mut self, flag: ObjId) {
        for dir in Dir::ALL {
            let Some(road) = self.node(flag).routes[dir as usize] else { continue };
            if self.road(road).route.len() == 1 {
                if let Some(building) = self.building_at(self.world.next(self.pos(flag), Dir::NW))
                    && self.free_place_at_flag(building)
                {
                    break;
                }
            } else {
                let second_end = self.road(road).ends[1] == flag;
                for carrier in self.road(road).staff().collect::<Vec<_>>() {
                    if self.carrier_space_at_flag(carrier, second_end) {
                        break;
                    }
                }
            }
        }
    }

    /// Is there a road without a carrier here, or no room for another good?
    pub fn is_jammed(&self, flag: ObjId) -> bool {
        let empty = |road: ObjId| {
            let road = self.road(road);
            road.len() > 1 && !road.staff().any(|c| self.carrier_state(c) != CarrierState::OnTheWay)
        };
        !self.flag_has_space(flag) || self.node(flag).routes.into_iter().flatten().any(empty)
    }

    pub fn wares_for_road(&self, flag: ObjId, dir: Dir) -> usize {
        self.flag(flag).wares.iter().filter(|&&w| self.ware(w).next == Next::Road(dir)).count()
    }

    /// How much a road is avoided by goods because of what already waits for it.
    pub(crate) fn road_penalty(&self, flag: ObjId, dir: Dir) -> u32 {
        const CARRIER_ARRIVING: u32 = 50;
        const NO_CARRIER: u32 = 500;
        let mut points = self.wares_for_road(flag, dir) as u32 * 2;
        let Some(road) = self.node(flag).routes[dir as usize] else { return points };
        match self.road(road).carriers {
            [Some(person), None] => {
                if self.carrier_state(person) == CarrierState::OnTheWay {
                    points += CARRIER_ARRIVING;
                }
            }
            // The entrance of a harbour costs the same, going on board takes its time.
            [None, None] => points += NO_CARRIER,
            _ => {}
        }
        points
    }

    /// Donkey roads have larger flags.
    pub(crate) fn enlarge_flag(&mut self, id: ObjId) {
        if let Kind::Flag(flag) = &mut self.get_mut(id).kind
            && flag.look == FlagLook::Normal
        {
            flag.look = FlagLook::Large;
        }
    }

    pub(crate) fn destroy_attached_building(&mut self, flag: ObjId) {
        let above = self.world.next(self.pos(flag), Dir::NW);
        if let Some(id) = self.object_at(above)
            && matches!(self.get(id).kind, Kind::Site(_) | Kind::Building(_))
        {
            self.destroy(id);
        }
    }

    pub(crate) fn flag_unreachable(&self, flag: ObjId, warehouse: u32) -> bool {
        let known = self.flag(flag).unreachable.iter().find(|(number, _)| *number == warehouse);
        known.is_some_and(|&(_, since)| self.events.now() - since <= RETRY)
    }

    pub(crate) fn set_flag_unreachable(&mut self, flag: ObjId, warehouse: u32) {
        let now = self.events.now();
        let list = &mut self.flag_mut(flag).unreachable;
        if let Some(entry) = list.iter_mut().find(|(number, _)| *number == warehouse) {
            entry.1 = now;
        } else if let Some(oldest) = list.iter_mut().min_by_key(|(_, since)| *since) {
            // The time of the old entry stays (as in Return to the Roots), so the first
            // failure does not count yet, only the second one.
            oldest.0 = warehouse;
        }
    }

    /// Goods lying at a flag, for the outside.
    pub fn goods_at_flag(&self, flag: ObjId) -> impl Iterator<Item = Good> + '_ {
        self.flag(flag).wares.iter().map(|&w| self.ware(w).good)
    }
}
