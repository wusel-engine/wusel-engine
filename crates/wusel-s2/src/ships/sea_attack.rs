// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Attacks across the sea. The soldiers come from military buildings near a harbour of the
//! attacker, walk there, wait for a ship, and are put ashore at a harbour place near the
//! building they attack. The ship waits for all of them.
//!
//! What a soldier does is in [`sea_attacker`](crate::figures::sea_attacker), here is
//!
//! 1. who can go, and through which harbour: [`State::landing_places`],
//!    [`State::sea_attack_sources`], [`State::sea_attackers_for`], and the order itself,
//! 2. the queue in the harbour. Its soldiers defend the harbour if nobody else is left,
//! 3. the voyage. The ship counts who is ashore: [`State::attacker_comes_aboard`] or
//!    [`State::attacker_stays_ashore`] is called once for everybody.

use super::{Ship, ShipState};
use crate::State;
use crate::arena::ObjId;
use crate::commands::Refused;
use crate::geometry::{Dir, Pt};
use crate::path::Finder;
use crate::settings::SeaAttack;
use std::cmp::Reverse;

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

/// Somebody who could take part.
struct Candidate {
    soldier: ObjId,
    harbor: ObjId,
    distance: u32,
}

impl State {
    /// The places from which a player can attack the building at `target` by sea. With the
    /// option `sea_attack` at [`SeaAttack::HarborsBlock`] nobody lands where an enemy harbour
    /// stands, unless it is the target.
    pub fn landing_places(&self, finder: &mut Finder, attacker: u8, target: Pt) -> Landing {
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
                let mut way = || finder.free.on_foot(self, flag, coast, LANDING_DISTANCE, false);
                if flag == coast || way().is_some() {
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
    pub fn sea_attack_sources(&self, finder: &mut Finder, player: u8, landing: &Landing) -> Vec<Source> {
        let size = self.world.size();
        let mut sources: Vec<Source> = Vec::new();
        for &harbor in &self.player(player).harbors {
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
                    || finder.free.on_foot(self, from, pos, SOURCE_WAY, false).is_none()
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

    /// How many soldiers a player can send across the sea against a building.
    pub fn sea_attackers_for(&self, finder: &mut Finder, player: u8, at: Pt) -> u32 {
        match self.building_at(at) {
            Some(goal) if self.is_attackable(goal, player) => self.sea_attackers(finder, player, goal).len() as u32,
            _ => 0,
        }
    }

    fn sea_attackers(&self, finder: &mut Finder, player: u8, goal: ObjId) -> Vec<Candidate> {
        if self.settings.options.sea_attack == SeaAttack::Off {
            return Vec::new();
        }
        let landing = self.landing_places(finder, player, self.pos(goal));
        let mut candidates = Vec::new();
        for Source { building, harbor, distance } in self.sea_attack_sources(finder, player, &landing) {
            // The way counts only as far as the harbour. The best soldiers go, also when weak
            // ones are asked for.
            let count = self.soldiers_for_attack(finder, building, self.pos(harbor)) as usize;
            let troops = self.military(building).troops.iter().rev().take(count);
            candidates.extend(troops.map(|&soldier| Candidate { soldier, harbor, distance }));
        }
        candidates
    }

    pub(crate) fn attack_by_sea(&mut self, player: u8, at: Pt, count: u32, strong: bool) -> Result<(), Refused> {
        let goal = self.building_at(at).ok_or(Refused::NothingThere)?;
        if self.settings.options.sea_attack == SeaAttack::Off || !self.is_attackable(goal, player) {
            return Err(Refused::Forbidden);
        }
        let mut finder = std::mem::take(&mut self.finder);
        let mut candidates = self.sea_attackers(&mut finder, player, goal);
        self.finder = finder;
        if candidates.is_empty() {
            return Err(Refused::NobodyFree);
        }
        candidates.sort_by_key(|c| {
            let strength = (self.soldier_rank(c.soldier), self.fig(c.soldier).armored);
            let (best, worst) = if strong { (Some(Reverse(strength)), None) } else { (None, Some(strength)) };
            (best, worst, c.distance, c.soldier)
        });
        for Candidate { soldier, harbor, .. } in candidates.into_iter().take(count as usize) {
            if let Some(home) = self.soldier(soldier).home {
                self.send_attacker(home, soldier, goal, Some(self.pos(harbor)));
            }
        }
        Ok(())
    }

    /// Between two harbour places over the best sea.
    pub fn shortest_voyage(&self, from: usize, to: usize) -> Option<u32> {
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
                self.soldier_sails_home(soldier);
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

    // In the harbour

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

    // Those who have been ashore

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
