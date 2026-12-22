// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The shipwright who builds ships on the shore, and the ship while it is built. Boats are
//! made in the house like any other good ([`work`](super::work)).
//!
//! Each step of work costs the goods of one boat: he takes them along, walks to the hull,
//! works there for a while and goes home. After [`STEPS`] steps and one more the ship swims.

use super::worker::WorkState;
use crate::State;
use crate::arena::ObjId;
use crate::geometry::{Dir, Pt};
use crate::notes::{Message, Note};
use crate::object::{Blocking, Kind};
use serde::{Deserialize, Serialize};

/// Places for a hull are this close to the flag, by air and on foot.
const RADIUS: u32 = 8;
const WAY: u32 = 15;
/// Once he is outside he accepts a longer way.
const LONG_WAY: u32 = 20;
const HAMMERING: u32 = 70;

/// How much there is to see of a hull: frame, planks and deck.
const PARTS: [u8; 3] = [4, 2, 3];
pub const STEPS: u8 = PARTS[0] + PARTS[1] + PARTS[2];

/// A ship that is being built. It stands on the shore, not on the water.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ShipSite {
    pub player: u8,
    /// Steps of work done, up to [`STEPS`].
    pub progress: u8,
}

impl ShipSite {
    /// How far frame, planks and deck are, in percent. Planks and deck are drawn over what
    /// was there before; the frame is not seen any more once the deck begins.
    pub fn parts(&self) -> [u8; 3] {
        let mut left = self.progress;
        PARTS.map(|part| {
            let done = left.min(part);
            left -= done;
            (u32::from(done) * 100 / u32::from(part)) as u8
        })
    }
}

impl State {
    fn is_ship_site(&self, p: Pt) -> Option<ObjId> {
        self.object_at(p).filter(|&id| matches!(self.get(id).kind, Kind::ShipSite(_)))
    }

    /// The shipwright has waited long enough in the house, or has worked long enough at the
    /// hull.
    pub(super) fn shipwright_event(&mut self, id: ObjId, building: ObjId) {
        match self.worker(id).state {
            WorkState::Pause => self.look_for_hull(id, building),
            WorkState::Working => {
                self.work_on_hull(id);
                self.free_hull(id);
                self.worker_mut(id).state = WorkState::Return;
                self.walk_back(id, building, WAY);
            }
            _ => {}
        }
    }

    pub(super) fn shipwright_walked(&mut self, id: ObjId, building: ObjId) {
        match (self.worker(id).state, self.worker(id).task.place) {
            (WorkState::ToWorkplace, Some(place)) => self.walk_to_hull(id, building, place),
            (WorkState::Return, _) => self.walk_back(id, building, WAY),
            _ => {}
        }
    }

    /// An unfinished ship comes first, then a place for a new one.
    fn look_for_hull(&mut self, id: ObjId, building: ObjId) {
        let player = self.fig(id).player;
        let flag = self.flag_place(building);
        let near: Vec<Pt> =
            self.world.size().around(flag, RADIUS).filter(|&p| !self.world.reserved(p)).collect();
        let own = |s: &Self, p: Pt| match s.is_ship_site(p).map(|id| &s.get(id).kind) {
            Some(Kind::ShipSite(site)) => site.player == player,
            _ => false,
        };
        let mut places = Vec::new();
        for &p in &near {
            if own(self, p) && self.way_on_foot(flag, p, WAY, false).is_some() {
                places.push(p);
            }
        }
        if places.is_empty() {
            for &p in &near {
                if self.is_place_for_hull(p) && self.way_on_foot(flag, p, WAY, false).is_some() {
                    places.push(p);
                }
            }
        }
        if places.is_empty() {
            self.pause_again(id, building);
            return;
        }
        let place = places[self.rng.rand(places.len() as u32) as usize];
        let worker = self.worker_mut(id);
        worker.state = WorkState::ToWorkplace;
        worker.task.place = Some(place);
        self.usual_mut(building).working = true;
        self.consume_goods(building);
        self.world.set_reserved(place, true);
        self.start_walking(id, Dir::SE);
        self.usual_stops_idling(building);
    }

    /// On the shore of a sea with a harbour place, and nothing in the way.
    fn is_place_for_hull(&self, p: Pt) -> bool {
        if self.world.on_road(p) || !self.world.inside_territory(p, None) || !self.is_free_for_hull(p) {
            return false;
        }
        let sea = self.world.sea_from_coast(p);
        (0..self.world.seas.harbors.len()).any(|place| self.world.seas.lies_at(place, sea))
    }

    /// Nothing there, or only what may be cleared away.
    fn is_free_for_hull(&self, p: Pt) -> bool {
        let Some(id) = self.object_at(p) else { return true };
        let object = self.get(id);
        match object.kind {
            Kind::Decoration(_) => object.blocking() == Blocking::None,
            Kind::Fading(_) | Kind::Sign(..) | Kind::Skeleton(_) | Kind::ShipSite(_) => true,
            _ => false,
        }
    }

    fn walk_to_hull(&mut self, id: ObjId, building: ObjId, place: Pt) {
        let pos = self.pos(id);
        if pos == place {
            self.worker_mut(id).state = WorkState::Working;
            self.set_work_timer(id, HAMMERING);
            self.note_work(id);
            return;
        }
        let way = self.way_on_foot(pos, place, LONG_WAY, false);
        match way.filter(|_| self.is_place_for_hull(place) || self.is_ship_site(place).is_some()) {
            Some(way) => self.start_walking(id, way[0]),
            None => {
                self.free_hull(id);
                self.worker_mut(id).state = WorkState::Return;
                self.walk_back(id, building, WAY);
            }
        }
    }

    /// Others may use the node he had reserved.
    fn free_hull(&mut self, id: ObjId) {
        if let Some(place) = self.worker_mut(id).task.place.take() {
            self.world.set_reserved(place, false);
        }
    }

    fn work_on_hull(&mut self, id: ObjId) {
        let (p, player) = (self.pos(id), self.fig(id).player);
        let site = match self.is_ship_site(p) {
            Some(site) => site,
            // Somebody has built something else here meanwhile.
            None if !self.is_free_for_hull(p) => return,
            None => {
                self.destroy_at(p);
                let site = self.place(p, Kind::ShipSite(ShipSite { player, progress: 0 }));
                self.update_quality_around(p);
                site
            }
        };
        let Kind::ShipSite(hull) = &mut self.get_mut(site).kind else { return };
        hull.progress += 1;
        let (done, player) = (hull.progress > STEPS, hull.player);
        if done {
            self.unplace(site);
            self.events.kill.push_back(site);
            let ship = self.launch_ship(player, p);
            self.update_quality_around(p);
            if let Some(ship) = ship {
                self.message(player, Message::ShipReady { ship }, Some(p));
                self.note(Note::ShipBuilt { player, ship });
            }
        }
        self.note(Note::NodeChanged { at: p });
    }
}
