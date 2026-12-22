// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Soldiers who attack across the sea, as far as harbours and ships deal with them. What
//! the soldiers do themselves belongs to part 2b, so this is a seam with two sides.
//!
//! **What part 2b calls**, in the order of an attack:
//!
//! 1. [`State::landing_places`] and [`State::sea_attack_sources`]: which military buildings
//!    can send soldiers, and through which harbour. Then the soldiers are chosen (by rank,
//!    armour, distance of the harbour, id) and walk to that harbour.
//! 2. [`State::attacker_waits_for_ship`] when one has gone into the harbour. The harbour
//!    calls a ship, the ship does the rest until it puts him ashore.
//!    [`State::attacker_leaves_ship_queue`] when he does not want to go any more,
//!    [`State::defender_from_ship_queue`] when the harbour itself is attacked.
//! 3. [`State::attacker_comes_aboard`] when he is back at the ship (its position), or
//!    [`State::attacker_stays_ashore`] when he is dead or has taken the building. The ship
//!    waits until one of the two was called for everybody.
//!
//! **What the ship calls**: the functions at the end of this file, whose names begin with
//! `soldier_`. They only do what is needed to keep the match consistent until part 2b
//! fills them in.

use super::{Ship, ShipState};
use crate::State;
use crate::arena::ObjId;
use crate::geometry::{Dir, Pt};
use crate::settings::SeaAttack;

/// So far from a harbour place buildings can be attacked by sea.
pub const LANDING_DISTANCE: u32 = 15;
/// Military buildings this close to a harbour send soldiers, if the way is not longer than
/// that.
const SOURCE_DISTANCE: u32 = 21;
const SOURCE_WAY: u32 = 40;
/// Until the first soldier goes ashore, and between two of them.
const FIRST_LANDING: u32 = 15;
const NEXT_LANDING: u32 = 30;

/// Where soldiers could go ashore to attack a building.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Landing {
    /// Harbour places near the building.
    pub places: Vec<usize>,
    /// Seas from which it can be reached.
    pub seas: Vec<u16>,
}

/// A military building that can send soldiers across the sea.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Source {
    pub building: ObjId,
    pub harbor: ObjId,
    /// From this harbour to the nearest landing place.
    pub distance: u32,
}

impl State {
    /// The places from which a player can attack the building at `target` by sea. With the
    /// option `sea_attack` at [`SeaAttack::HarborsBlock`] nobody lands where an enemy harbour
    /// stands, unless it is the target.
    pub fn landing_places(&mut self, attacker: u8, target: Pt) -> Landing {
        let size = self.world.size();
        let flag = size.neighbour(target, Dir::SE);
        let mut landing = Landing::default();
        for place in 0..self.world.seas.harbors.len() {
            let pos = self.world.seas.harbors[place].pos;
            if size.distance(pos, target) > LANDING_DISTANCE {
                continue;
            }
            if pos != target
                && self.settings.options.sea_attack == SeaAttack::HarborsBlock
                && let Some(harbor) = self.warehouse_at(pos).filter(|&h| self.is_harbor(h))
                && self.can_attack(attacker, self.node(harbor).player)
            {
                continue;
            }
            let mut usable = false;
            // Every sea is at one direction of a place only.
            for sea in self.world.seas.harbors[place].seas {
                let Some(coast) = self.world.seas.coast(size, place, sea) else { continue };
                if flag == coast || self.way_on_foot(flag, coast, LANDING_DISTANCE, false).is_some() {
                    usable = true;
                    if !landing.seas.contains(&sea) {
                        landing.seas.push(sea);
                    }
                }
            }
            if usable {
                landing.places.push(place);
            }
        }
        landing
    }

    /// The player's military buildings that can take part, each with its best harbour.
    pub fn sea_attack_sources(&mut self, player: u8, landing: &Landing) -> Vec<Source> {
        let size = self.world.size();
        let mut sources: Vec<Source> = Vec::new();
        for harbor in self.player(player).harbors.clone() {
            let Some(place) = self.harbor_place(harbor) else { continue };
            if !landing.seas.iter().any(|&sea| self.world.seas.lies_at(place, sea)) {
                continue;
            }
            let pos = self.pos(harbor);
            let distances = landing.places.iter().filter_map(|&to| self.shortest_voyage(place, to));
            let distance = distances.min().unwrap_or(u32::MAX);
            for building in self.world.military_near(pos, 3) {
                let from = self.pos(building);
                if !self.building(building).typ.is_military()
                    || self.node(building).player != player
                    || size.distance(from, pos) > SOURCE_DISTANCE
                    || self.way_on_foot(from, pos, SOURCE_WAY, false).is_none()
                {
                    continue;
                }
                let new = Source { building, harbor, distance };
                match sources.iter_mut().find(|s| s.building == building) {
                    Some(old) if (distance, harbor) < (old.distance, old.harbor) => *old = new,
                    Some(_) => {}
                    None => sources.push(new),
                }
            }
        }
        sources
    }

    /// Between two harbour places over the best sea.
    fn shortest_voyage(&self, from: usize, to: usize) -> Option<u32> {
        if from == to {
            return Some(0);
        }
        let routes = self.world.seas.harbors[from].routes.iter().flatten();
        routes.filter(|r| usize::from(r.to) == to).map(|r| r.distance).min()
    }

    // The ship's side

    /// The ship lies at a harbour and takes soldiers aboard.
    pub(crate) fn begin_sea_attack(&mut self, id: ObjId, harbor: ObjId, goal: Pt, soldiers: Vec<ObjId>) {
        for &soldier in &soldiers {
            self.soldier_embarks(soldier);
        }
        self.begin_loading(id, harbor, ShipState::AttackLoading);
        let goal = self.world.seas.harbor_at(self.world.index(goal));
        let ship = self.ship_mut(id);
        ship.goal = goal;
        ship.figures = soldiers;
    }

    /// The ship is where the soldiers go ashore.
    pub(super) fn attackers_arrive(&mut self, id: ObjId) {
        let ship = self.ship_mut(id);
        ship.state = ShipState::AttackWaiting;
        ship.ashore = ship.figures.len() as u32;
        self.ship_waits(id, FIRST_LANDING);
    }

    pub(super) fn next_attacker_lands(&mut self, id: ObjId) {
        // The first one may have been ashore already; then everybody was.
        let Some(&soldier) = self.ship(id).figures.first() else { return };
        if self.soldier_has_attacked(soldier) {
            return;
        }
        self.ship_mut(id).figures.remove(0);
        let pos = self.pos(id);
        self.leaves_ship(soldier, pos);
        self.world.add_figure(pos, soldier);
        self.ship_waits(id, NEXT_LANDING);
        self.soldier_lands(soldier, id);
    }

    /// The harbour the ship was going to is gone, or never was.
    pub(super) fn abort_sea_attack(&mut self, id: ObjId) {
        let ship = self.ship(id);
        let (state, soldiers) = (ship.state, ship.figures.clone());
        let under_way = matches!(state, ShipState::AttackLoading | ShipState::AttackSailing);
        if under_way && ship.home.is_some() && ship.goal != ship.home {
            for soldier in soldiers {
                self.soldier_sails_home(soldier, id);
            }
            let Ship { goal, home, .. } = self.ship_mut(id);
            *goal = *home;
            if state == ShipState::AttackLoading {
                // The time for loading becomes the time for unloading.
                self.ship_mut(id).state = ShipState::AttackUnloading;
            } else {
                self.ship_mut(id).state = ShipState::AttackReturning;
                self.plot_course(id);
                self.sail(id);
            }
            return;
        }
        for soldier in soldiers {
            self.soldier_gives_up(soldier);
        }
        if state == ShipState::AttackLoading {
            self.stop_walk_timer(id);
        }
        self.unload_somewhere(id, ShipState::AttackReturning);
    }
}

/// For part 2b, see the top of the file.
#[allow(dead_code)]
impl State {
    /// A soldier has come into the harbour to attack the building at `target`. He is off the
    /// map and has left the stock. Returns whether there is a place to land; if not, the
    /// caller lets the harbour take him in.
    pub(crate) fn attacker_waits_for_ship(&mut self, harbor: ObjId, soldier: ObjId, target: Pt) -> bool {
        let Some(from) = self.harbor_place(harbor) else { return false };
        let size = self.world.size();
        let mut best: Option<(u32, Pt)> = None;
        for place in 0..self.world.seas.harbors.len() {
            let pos = self.world.seas.harbors[place].pos;
            if size.distance(pos, target) > LANDING_DISTANCE
                || (pos != target && self.way_on_foot(target, pos, LANDING_DISTANCE, false).is_none())
            {
                continue;
            }
            if let Some(distance) = self.shortest_voyage(from, place)
                && best.is_none_or(|(least, _)| distance < least)
            {
                best = Some((distance, pos));
            }
        }
        let Some((_, goal)) = best else { return false };
        self.soldier_joins_ship_queue(harbor, soldier, goal);
        true
    }

    /// He does not want to go any more. The caller lets the harbour take him in
    /// ([`State::warehouse_takes_figure`] without `visual`) or lets him leave
    /// ([`State::leave_building`]). Returns whether he was waiting there.
    pub(crate) fn attacker_leaves_ship_queue(&mut self, harbor: ObjId, soldier: ObjId) -> bool {
        let queue = &mut self.harbor_mut(harbor).soldiers;
        let before = queue.len();
        queue.retain(|&(s, _)| s != soldier);
        queue.len() < before
    }

    /// The first of those who wait for a ship defends the harbour instead. He still counts
    /// in the `visual` stock.
    pub(crate) fn defender_from_ship_queue(&mut self, harbor: ObjId) -> Option<ObjId> {
        let queue = &mut self.harbor_mut(harbor).soldiers;
        if queue.is_empty() { None } else { Some(queue.remove(0).0) }
    }

    /// A soldier is back from the attack; he is off the map already.
    pub(crate) fn attacker_comes_aboard(&mut self, ship: ObjId, soldier: ObjId) {
        self.fig_mut(soldier).on_ship = true;
        self.ship_mut(ship).figures.push(soldier);
        self.attacker_stays_ashore(ship);
    }

    /// One soldier less to wait for. After the last one the ship goes home.
    pub(crate) fn attacker_stays_ashore(&mut self, ship: ObjId) {
        let data = self.ship_mut(ship);
        debug_assert!(data.state == ShipState::AttackWaiting && data.ashore > 0);
        data.ashore = data.ashore.saturating_sub(1);
        if data.ashore > 0 {
            return;
        }
        let nobody_aboard = data.figures.is_empty();
        self.stop_walk_timer(ship);
        if nobody_aboard {
            self.ship_looks_for_job(ship);
            return;
        }
        let data = self.ship_mut(ship);
        // The harbour may be gone; the ship finds that out by itself.
        data.goal = data.home;
        data.state = ShipState::AttackReturning;
        self.plot_course(ship);
        self.sail(ship);
    }
}

/// What the ship tells the soldiers. **Part 2b fills this in.**
impl State {
    /// He goes aboard and is not on the map any more. His goal should know that he comes
    /// by ship.
    fn soldier_embarks(&mut self, id: ObjId) {
        self.fig_mut(id).on_ship = true;
    }

    /// He stands on the coast next to the ship and begins his attack. The ship is where he
    /// has to come back to.
    fn soldier_lands(&mut self, id: ObjId, _ship: ObjId) {
        self.start_wandering(id, None);
        self.start_walking(id, Dir::SE);
    }

    /// Has he been ashore?
    fn soldier_has_attacked(&self, _id: ObjId) -> bool {
        false
    }

    /// The ship takes him back to his harbour, from where he walks home.
    fn soldier_sails_home(&mut self, id: ObjId, _ship: ObjId) {
        self.soldier_gives_up(id);
    }

    /// The attack is over before it began and he has no home any more: his goal and his old
    /// home are told, and the next harbour takes him in.
    pub(crate) fn soldier_gives_up(&mut self, id: ObjId) {
        self.abrogate(id);
        self.fig_mut(id).goal = None;
    }
}
