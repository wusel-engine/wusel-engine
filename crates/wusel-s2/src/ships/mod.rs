// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Ships: what they are doing and where they are going.
//!
//! | File | What |
//! |---|---|
//! | here | one ship: its states and voyages |
//! | [`fleet`] | the ships of a player: which one goes to which harbour, and ways over the sea |
//! | [`sea_attack`] | attacks across the sea |
//! | [`names`] | what they are called |
//!
//! A ship is always on a node of its sea and sails between the *coasts* of harbour places
//! ([`Seas::coast`](crate::seas::Seas::coast)). What waits for a ship is kept by the
//! [harbour](crate::buildings::harbor).
//!
//! | Job | States |
//! |---|---|
//! | called to a harbour | `ToHarbor` |
//! | goods and people | `TransportLoading` → `TransportSailing` → `TransportUnloading` |
//! | expedition | `ExpeditionLoading` → `ExpeditionWaiting` ⇄ `ExpeditionSailing`, then a harbour is founded, or `ExpeditionUnloading` at home |
//! | exploration | `ExplorationLoading` → `ExplorationSailing` ⇄ `ExplorationWaiting` → `ExplorationUnloading` |
//! | attack | `AttackLoading` → `AttackSailing` → `AttackWaiting` → `AttackReturning` → `AttackUnloading` |
//!
//! What an expedition or exploration has aboard is always the same and not kept anywhere,
//! see [`State::implied_cargo`].

pub mod fleet;
pub mod names;
pub mod sea_attack;

use crate::State;
use crate::arena::ObjId;
use crate::data::{BuildingType, Good, Job, SIGHT_EXPLORATION_SHIP, SIGHT_SHIP};
use crate::geometry::{Dir, Pt};
use crate::notes::{Message, Note};
use crate::object::{Kind, Walk};
use crate::seas::ShipDir;
use crate::visibility::Fog;
use crate::walking::STEP;
use serde::{Deserialize, Serialize};

/// Event number of everything that is not a step.
const WAIT: u32 = 1;

const LOADING: u32 = 200;
const UNLOADING: u32 = 200;
/// How long an exploring ship looks around at every place.
const LOOK_AROUND: u32 = 300;
/// After so many steps an exploring ship goes home.
const EXPLORATION_STEPS: u32 = 100;
/// Frames per step by the option `ship_speed`.
const STEP_FRAMES: [u32; 5] = [35, 25, 20, 10, 5];
/// Goods and people a ship holds.
pub const CAPACITY: usize = 40;
/// This close to the end of its route a ship looks whether it still leads to the goal.
const NEARLY_THERE: usize = 10;
/// Enemy land this close to other enemy land that was reported is no news.
const SAME_ENEMY: u32 = 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShipState {
    /// Lies somewhere at the coast.
    Idle,
    ToHarbor,
    ExpeditionLoading,
    ExpeditionUnloading,
    /// Waits for orders of the player.
    ExpeditionWaiting,
    ExpeditionSailing,
    ExplorationLoading,
    ExplorationUnloading,
    ExplorationWaiting,
    ExplorationSailing,
    TransportLoading,
    TransportSailing,
    TransportUnloading,
    AttackLoading,
    AttackUnloading,
    AttackSailing,
    /// The soldiers are ashore, or on their way there.
    AttackWaiting,
    AttackReturning,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Ship {
    /// The step it makes, or how long it still loads, unloads or looks around.
    pub walk: Walk,
    pub player: u8,
    pub state: ShipState,
    /// Index into the names of its nation, see [`State::ship_name`].
    name: u8,
    /// The sea it is on.
    pub sea: u16,
    /// Harbour places (indexes into [`Seas::harbors`](crate::seas::Seas)): where it is
    /// going, for a waiting expedition where it is, and where the voyage began.
    pub goal: Option<usize>,
    pub home: Option<usize>,
    route: Vec<Dir>,
    /// Steps of the route that are done or begun.
    done: usize,
    /// There was no harbour left to bring the cargo to. It waits for a new one.
    pub lost: bool,
    /// Steps of an exploration so far.
    explored: u32,
    /// Soldiers who are ashore.
    pub(crate) ashore: u32,
    pub figures: Vec<ObjId>,
    pub wares: Vec<ObjId>,
}

/// What a ship looks like. Where it is and how far its step has got is in its [`Walk`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShipLook {
    pub player: u8,
    pub dir: Dir,
    /// Sails set. Otherwise it lies at anchor.
    pub sailing: bool,
    /// Cargo on deck.
    pub loaded: bool,
    /// Flies a second, white flag.
    pub expedition: bool,
}

impl Ship {
    pub fn sight(&self) -> u32 {
        if self.explores() { SIGHT_EXPLORATION_SHIP } else { SIGHT_SHIP }
    }

    pub fn on_expedition(&self) -> bool {
        use ShipState as S;
        matches!(
            self.state,
            S::ExpeditionLoading | S::ExpeditionUnloading | S::ExpeditionWaiting | S::ExpeditionSailing
        )
    }

    pub fn explores(&self) -> bool {
        use ShipState as S;
        matches!(
            self.state,
            S::ExplorationLoading | S::ExplorationUnloading | S::ExplorationWaiting | S::ExplorationSailing
        )
    }

    pub fn is_idle(&self) -> bool {
        self.state == ShipState::Idle
    }

    pub fn look(&self) -> ShipLook {
        use ShipState as S;
        let (sailing, loaded) = match self.state {
            _ if self.lost => (false, true),
            S::ExpeditionWaiting | S::ExplorationWaiting => (false, true),
            S::ToHarbor => (true, false),
            S::ExpeditionSailing | S::ExplorationSailing | S::TransportSailing | S::AttackSailing => (true, true),
            S::AttackReturning => (true, !self.figures.is_empty() || !self.wares.is_empty()),
            _ => (false, false),
        };
        ShipLook {
            player: self.player,
            dir: self.walk.dir,
            sailing,
            loaded,
            expedition: self.on_expedition() && !self.lost,
        }
    }
}

/// How a voyage goes on.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Voyage {
    UnderWay,
    Arrived,
    /// There is no goal any more.
    Over,
}

impl State {
    #[track_caller]
    pub fn ship(&self, id: ObjId) -> &Ship {
        match &self.get(id).kind {
            Kind::Ship(ship) => ship,
            _ => panic!("{id:?} is not a ship"),
        }
    }

    #[track_caller]
    pub(crate) fn ship_mut(&mut self, id: ObjId) -> &mut Ship {
        match &mut self.get_mut(id).kind {
            Kind::Ship(ship) => ship,
            _ => panic!("{id:?} is not a ship"),
        }
    }

    pub fn ship_name(&self, id: ObjId) -> &'static str {
        let ship = self.ship(id);
        names::names(self.player(ship.player).nation)[usize::from(ship.name) % names::COUNT]
    }

    /// Creates a ship on the coast or on the water; `None` where no sea is. The owner does
    /// not know it yet, see [`State::launch_ship`].
    fn new_ship(&mut self, p: Pt, player: u8) -> Option<ObjId> {
        let near = self.world.size().neighbours(p).map(|n| self.world.seas.sea_at(self.world.index(n)));
        let sea = near.into_iter().rfind(|&sea| sea != 0)?;
        let name = self.rng.rand(names::COUNT as u32) as u8;
        let id = self.add(p, Kind::Ship(Box::new(Ship {
            walk: Walk::default(),
            player,
            state: ShipState::Idle,
            name,
            sea,
            goal: None,
            home: None,
            route: Vec::new(),
            done: 0,
            lost: false,
            explored: 0,
            ashore: 0,
            figures: Vec::new(),
            wares: Vec::new(),
        })));
        self.world.add_figure(p, id);
        Some(id)
    }

    /// Called by [`State::destroy`]. The game itself never sinks a ship; if somebody does,
    /// all hands are lost.
    pub(crate) fn end_ship(&mut self, id: ObjId) {
        let player = self.ship(id).player;
        self.stop_walk_timer(id);
        self.world.remove_figure(self.pos(id), id);
        self.player_mut(player).ships.retain(|&s| s != id);
        let (goods, people) = self.implied_cargo(id);
        for (good, count) in goods {
            self.player_mut(player).change_goods(good, -(count as i32));
        }
        self.player_mut(player).change_people(people.0, -(people.1 as i32));
        for ware in std::mem::take(&mut self.ship_mut(id).wares) {
            self.lose_ware(ware, player);
            self.destroy(ware);
        }
        for figure in std::mem::take(&mut self.ship_mut(id).figures) {
            self.abrogate(figure);
            self.figure_leaves_stock(figure);
            self.destroy(figure);
        }
    }

    /// What an expedition or an exploration has aboard. It still counts as its player's.
    pub fn implied_cargo(&self, id: ObjId) -> ([(Good, u32); 2], (Job, u32)) {
        let ship = self.ship(id);
        let info = BuildingType::HarborBuilding.info();
        if ship.on_expedition() {
            ([(Good::Boards, u32::from(info.boards)), (Good::Stones, u32::from(info.stones))], (Job::Builder, 1))
        } else {
            let scouts = if ship.explores() { self.exploration_scouts() } else { 0 };
            ([(Good::Boards, 0), (Good::Stones, 0)], (Job::Scout, scouts))
        }
    }

    pub(crate) fn exploration_scouts(&self) -> u32 {
        u32::from(self.settings.options.exploration_scouts)
    }

    pub(crate) fn ship_waits(&mut self, id: ObjId, frames: u32) {
        let timer = self.events.add(id, frames, WAIT);
        self.walk_mut(id).timer = Some(timer);
    }

    pub(crate) fn ship_event(&mut self, id: ObjId, event: u32) {
        self.walk_mut(id).timer = None;
        if event == STEP {
            self.finish_step(id);
            self.ship_moved(id);
            return;
        }
        let player = self.ship(id).player;
        match self.ship(id).state {
            ShipState::ExpeditionLoading => self.expedition_waits(id, Message::ExpeditionReady { ship: id }),
            ShipState::ExplorationLoading | ShipState::ExplorationWaiting => self.explore_on(id),
            ShipState::ExpeditionUnloading => match self.goal_harbor(id) {
                Some(harbor) => {
                    let (goods, people) = self.implied_cargo(id);
                    self.unload_into_stock(harbor, &goods, &[people]);
                    self.ship_looks_for_job(id);
                }
                None => self.sail_as(id, ShipState::ExpeditionSailing),
            },
            ShipState::ExplorationUnloading => {
                let sight = self.ship(id).sight();
                match self.goal_harbor(id) {
                    Some(harbor) => {
                        let (_, people) = self.implied_cargo(id);
                        self.unload_into_stock(harbor, &[], &[people]);
                        self.ship_looks_for_job(id);
                    }
                    None => self.sail_as(id, ShipState::ExplorationSailing),
                }
                self.recalc_visibility_around(self.pos(id), sight, player, None);
            }
            ShipState::TransportLoading => {
                self.ship_mut(id).state = ShipState::TransportSailing;
                self.plot_course(id);
                self.sail(id);
            }
            state @ (ShipState::TransportUnloading | ShipState::AttackUnloading) => match self.goal_harbor(id) {
                Some(harbor) => {
                    let ship = self.ship_mut(id);
                    let (figures, wares) = (std::mem::take(&mut ship.figures), std::mem::take(&mut ship.wares));
                    self.harbor_takes_cargo(harbor, figures, wares);
                    // The harbour may have something for it right away.
                    self.ship_mut(id).state = ShipState::TransportUnloading;
                    self.ship_arrived(harbor, id);
                    if self.ship(id).state == ShipState::TransportUnloading {
                        self.ship_looks_for_job(id);
                    }
                }
                None if state == ShipState::TransportUnloading => {
                    self.unload_somewhere(id, ShipState::TransportSailing);
                }
                None => self.unload_somewhere(id, ShipState::AttackReturning),
            },
            ShipState::AttackLoading => {
                self.ship_mut(id).state = ShipState::AttackSailing;
                self.plot_course(id);
                self.sail(id);
            }
            ShipState::AttackWaiting => self.next_attacker_lands(id),
            state => debug_assert!(false, "{state:?} does not wait for anything"),
        }
    }

    /// The harbour of its owner that the ship is going to, if it still stands.
    pub(crate) fn goal_harbor(&self, id: ObjId) -> Option<ObjId> {
        let ship = self.ship(id);
        let place = self.world.seas.harbors.get(ship.goal?)?;
        self.warehouse_at(place.pos).filter(|&h| self.is_harbor(h) && self.node(h).player == ship.player)
    }

    /// The ship has made a step.
    fn ship_moved(&mut self, id: ObjId) {
        let ship = self.ship(id);
        let (player, sight, dir) = (ship.player, ship.sight(), ship.walk.dir);
        if let Some(land) = self.move_sight(self.pos(id), player, sight, dir) {
            let size = self.world.size();
            if self.player(player).enemies_seen.iter().all(|&known| size.distance(known, land) >= SAME_ENEMY) {
                self.player_mut(player).enemies_seen.push(land);
                self.message(player, Message::EnemyLand, Some(land));
            }
        }
        self.sail(id);
    }

    // Voyages

    /// Finds the way to the goal. A ship at its goal gets an empty route.
    fn plot_course(&mut self, id: ObjId) {
        let ship = self.ship(id);
        let (goal, sea) = (ship.goal, ship.sea);
        let route = match goal {
            Some(goal) => self.voyage(self.pos(id), goal, sea),
            None => Some(Vec::new()),
        };
        let ship = self.ship_mut(id);
        match route {
            Some(route) => {
                ship.route = route;
                ship.done = 0;
            }
            // Seas do not change, so this does not happen.
            None => ship.goal = None,
        }
    }

    /// Makes the next step to the goal; with `to_harbor` there has to be a harbour.
    fn next_step(&mut self, id: ObjId, to_harbor: bool) -> Voyage {
        let Some(goal) = self.ship(id).goal else { return Voyage::Over };
        if to_harbor && self.goal_harbor(id).is_none() {
            return Voyage::Over;
        }
        let ship = self.ship(id);
        let rest = &ship.route[ship.done..];
        if rest.is_empty() {
            return Voyage::Arrived;
        }
        let size = self.world.size();
        let end = size.follow(self.pos(id), rest);
        if rest.len() < NEARLY_THERE && self.world.seas.coast(size, goal, ship.sea) != Some(end) {
            self.plot_course(id);
        }
        let speed = STEP_FRAMES[usize::from(self.settings.options.ship_speed.min(4))];
        let ship = self.ship_mut(id);
        let Some(&dir) = ship.route.get(ship.done) else { return Voyage::Arrived };
        ship.done += 1;
        self.start_step(id, dir, speed);
        Voyage::UnderWay
    }

    /// Goes on in another state, for example after a harbour is gone.
    fn sail_as(&mut self, id: ObjId, state: ShipState) {
        self.ship_mut(id).state = state;
        self.sail(id);
    }

    /// Goes on with the voyage, or does what is to be done at its end.
    pub(super) fn sail(&mut self, id: ObjId) {
        let ship = self.ship(id);
        let goes_home = ship.home == ship.goal;
        match ship.state {
            ShipState::ToHarbor => {
                let harbor = self.goal_harbor(id);
                match self.next_step(id, true) {
                    Voyage::UnderWay => {}
                    Voyage::Arrived => {
                        self.ship_idles(id);
                        if let Some(harbor) = harbor {
                            self.ship_arrived(harbor, id);
                        }
                    }
                    Voyage::Over => self.ship_idles(id),
                }
            }
            ShipState::ExpeditionSailing => match self.next_step(id, goes_home) {
                Voyage::UnderWay => {}
                Voyage::Arrived if goes_home => {
                    self.ship_mut(id).state = ShipState::ExpeditionUnloading;
                    self.ship_waits(id, UNLOADING);
                }
                Voyage::Arrived => self.expedition_waits(id, Message::ExpeditionArrived { ship: id }),
                Voyage::Over => self.turn_back(id, ShipState::ExpeditionSailing),
            },
            ShipState::ExplorationSailing => match self.next_step(id, goes_home) {
                Voyage::UnderWay => {}
                Voyage::Arrived if goes_home => {
                    self.ship_mut(id).state = ShipState::ExplorationUnloading;
                    self.ship_waits(id, UNLOADING);
                }
                Voyage::Arrived => {
                    let ship = self.ship_mut(id);
                    ship.explored += ship.route.len() as u32;
                    ship.state = ShipState::ExplorationWaiting;
                    self.ship_waits(id, LOOK_AROUND);
                }
                Voyage::Over => self.turn_back(id, ShipState::ExplorationSailing),
            },
            ShipState::TransportSailing => match self.next_step(id, true) {
                Voyage::UnderWay => {}
                Voyage::Arrived => {
                    self.ship_mut(id).state = ShipState::TransportUnloading;
                    self.ship_waits(id, UNLOADING);
                }
                Voyage::Over => {
                    self.cargo_has_no_goal(id, None);
                    self.unload_somewhere(id, ShipState::TransportSailing);
                }
            },
            ShipState::AttackSailing => match self.next_step(id, false) {
                Voyage::UnderWay => {}
                Voyage::Arrived => self.attackers_arrive(id),
                Voyage::Over => self.abort_sea_attack(id),
            },
            ShipState::AttackReturning => match self.next_step(id, true) {
                Voyage::UnderWay => {}
                Voyage::Arrived => {
                    self.ship_mut(id).state = ShipState::AttackUnloading;
                    self.ship_waits(id, UNLOADING);
                }
                Voyage::Over => self.abort_sea_attack(id),
            },
            state => debug_assert!(false, "{state:?} is no voyage"),
        }
    }

    /// An expedition or exploration has lost its goal.
    fn turn_back(&mut self, id: ObjId, state: ShipState) {
        let ship = self.ship_mut(id);
        if ship.home.is_some() && ship.home != ship.goal {
            ship.goal = ship.home;
            self.plot_course(id);
            self.sail(id);
        } else {
            self.unload_somewhere(id, state);
        }
    }

    /// Brings the cargo to the nearest harbour. Without one the ship waits for the next that
    /// is built.
    pub(super) fn unload_somewhere(&mut self, id: ObjId, state: ShipState) {
        self.ship_mut(id).state = state;
        let found = self.harbor_for_unloading(id);
        let ship = self.ship_mut(id);
        match found {
            Some((place, route)) => {
                ship.goal = Some(place);
                ship.home = Some(place);
                ship.route = route;
                ship.done = 0;
                self.sail(id);
            }
            None => {
                ship.goal = None;
                ship.home = None;
                ship.lost = true;
            }
        }
    }

    /// Nobody aboard gets where he wanted to go. `gone` is the harbour that is being
    /// destroyed; it knows already.
    fn cargo_has_no_goal(&mut self, id: ObjId, gone: Option<ObjId>) {
        for figure in self.ship(id).figures.clone() {
            self.abrogate(figure);
            self.fig_mut(figure).goal = None;
        }
        for ware in self.ship(id).wares.clone() {
            if gone.is_some() && self.ware(ware).goal == gone {
                self.ware_mut(ware).goal = None;
            } else {
                self.tell_goal_about_loss(ware);
            }
        }
    }

    pub(super) fn ship_idles(&mut self, id: ObjId) {
        let ship = self.ship_mut(id);
        debug_assert!(ship.figures.is_empty() && ship.wares.is_empty() && ship.ashore == 0);
        ship.state = ShipState::Idle;
        ship.goal = None;
        ship.home = None;
    }

    pub(super) fn ship_looks_for_job(&mut self, id: ObjId) {
        self.ship_idles(id);
        self.job_for_ship(id);
    }

    // Orders of harbours

    /// Calls an idle ship to a harbour.
    pub(super) fn send_ship(&mut self, id: ObjId, harbor: ObjId, route: Vec<Dir>) {
        debug_assert!(self.ship(id).is_idle() && !route.is_empty());
        let goal = self.harbor_place(harbor);
        let ship = self.ship_mut(id);
        ship.state = ShipState::ToHarbor;
        ship.goal = goal;
        ship.route = route;
        ship.done = 0;
        self.sail(id);
    }

    /// The ship lies at the harbour and takes everything for an expedition aboard.
    pub(crate) fn begin_expedition(&mut self, id: ObjId, harbor: ObjId) {
        self.begin_loading(id, harbor, ShipState::ExpeditionLoading);
    }

    pub(crate) fn begin_exploration(&mut self, id: ObjId, harbor: ObjId) {
        self.ship_mut(id).explored = 0;
        self.begin_loading(id, harbor, ShipState::ExplorationLoading);
        let ship = self.ship(id);
        self.make_visible_around(self.pos(id), ship.sight(), ship.player);
    }

    /// Goods and people for the harbour at `goal`.
    pub(crate) fn begin_transport(
        &mut self,
        id: ObjId,
        harbor: ObjId,
        goal: Pt,
        figures: Vec<ObjId>,
        wares: Vec<ObjId>,
    ) {
        self.begin_loading(id, harbor, ShipState::TransportLoading);
        let goal = self.world.seas.harbor_at(self.world.index(goal));
        let ship = self.ship_mut(id);
        ship.goal = goal;
        ship.figures = figures;
        ship.wares = wares;
    }

    /// Commands of expeditions count from the goal, so that is the harbour at first.
    pub(super) fn begin_loading(&mut self, id: ObjId, harbor: ObjId, state: ShipState) {
        let place = self.harbor_place(harbor);
        let ship = self.ship_mut(id);
        ship.state = state;
        ship.home = place;
        ship.goal = place;
        self.ship_waits(id, LOADING);
    }

    // Expeditions

    fn expedition_waits(&mut self, id: ObjId, message: Message) {
        self.ship_mut(id).state = ShipState::ExpeditionWaiting;
        let (player, at) = (self.ship(id).player, self.pos(id));
        self.message(player, message, Some(at));
        self.note(Note::ExpeditionWaits { player, ship: id });
    }

    /// The next place for a harbour in a direction that the player could settle. `None` also
    /// when the ship is not waiting for orders.
    pub fn next_harbor_place(&self, id: ObjId, dir: ShipDir) -> Option<usize> {
        let ship = self.ship(id);
        if ship.state != ShipState::ExpeditionWaiting {
            return None;
        }
        self.free_place_towards(ship.goal?, ship.sea, dir, ship.player)
    }

    /// The nearest place in a direction from another place where the player could found a
    /// harbour.
    pub fn free_place_towards(&self, from: usize, sea: u16, dir: ShipDir, player: u8) -> Option<usize> {
        let origin = self.world.seas.harbors.get(from)?;
        let mut places = origin.routes[dir as usize].iter().map(|route| usize::from(route.to));
        places.find(|&to| self.world.seas.lies_at(to, sea) && self.harbor_place_is_free(to, player))
    }

    /// Could the waiting expedition found a harbour where it is?
    pub fn can_settle(&self, id: ObjId) -> bool {
        let ship = self.ship(id);
        ship.state == ShipState::ExpeditionWaiting
            && ship.goal.is_some_and(|place| self.harbor_place_is_free(place, ship.player))
    }

    /// Sends a waiting expedition to the next place. Returns whether there is one.
    pub(crate) fn expedition_sails(&mut self, id: ObjId, dir: ShipDir) -> bool {
        let Some(place) = self.next_harbor_place(id, dir) else { return false };
        let Some(route) = self.voyage(self.pos(id), place, self.ship(id).sea) else { return false };
        let ship = self.ship_mut(id);
        ship.goal = Some(place);
        ship.route = route;
        ship.done = 0;
        self.sail_as(id, ShipState::ExpeditionSailing);
        true
    }

    /// Calls a waiting expedition home.
    pub(crate) fn cancel_expedition(&mut self, id: ObjId) {
        if self.ship(id).state != ShipState::ExpeditionWaiting {
            return;
        }
        let ship = self.ship_mut(id);
        ship.goal = ship.home;
        self.plot_course(id);
        self.sail_as(id, ShipState::ExpeditionSailing);
    }

    /// Founds a harbour where the waiting expedition is. Returns whether that was possible.
    pub(crate) fn expedition_settles(&mut self, id: ObjId) -> bool {
        let ship = self.ship(id);
        let (player, sea) = (ship.player, ship.sea);
        let Some(place) = ship.goal.filter(|_| ship.state == ShipState::ExpeditionWaiting) else { return false };
        if self.found_colony(place, player, sea) {
            self.ship_looks_for_job(id);
            return true;
        }
        self.note(Note::ExpeditionWaits { player, ship: id });
        false
    }

    /// Goes to one of the places nobody sees at the moment, or home.
    fn explore_on(&mut self, id: ObjId) {
        let ship = self.ship(id);
        let mut places = Vec::new();
        if ship.explored < EXPLORATION_STEPS && ship.goal.is_some() {
            let seas = &self.world.seas;
            places.extend((0..seas.harbors.len()).filter(|&i| {
                Some(i) != ship.goal
                    && seas.lies_at(i, ship.sea)
                    && *self.fog_with_allies(seas.harbors[i].pos, ship.player) != Fog::Visible
            }));
        }
        let goal = if places.is_empty() {
            self.ship(id).home
        } else {
            Some(places[self.rng.rand(places.len() as u32) as usize])
        };
        self.ship_mut(id).goal = goal;
        self.plot_course(id);
        self.sail_as(id, ShipState::ExplorationSailing);
    }

    // Changes of the harbours

    /// A new harbour is what lost ships are waiting for.
    pub(super) fn ship_sees_new_harbor(&mut self, id: ObjId, place: usize) {
        let ship = self.ship(id);
        if !ship.lost || !self.world.seas.lies_at(place, ship.sea) {
            return;
        }
        let ship = self.ship_mut(id);
        ship.home = Some(place);
        ship.goal = Some(place);
        ship.lost = false;
        self.plot_course(id);
        self.ship_moved(id);
    }

    /// A harbour is being destroyed. Ships at sea find out at the next step; those that load
    /// or unload have to decide now.
    pub(super) fn ship_loses_harbor(&mut self, id: ObjId, harbor: ObjId, place: usize) {
        let ship = self.ship_mut(id);
        if ship.home == Some(place) {
            ship.home = None;
        }
        if ship.goal != Some(place) {
            return;
        }
        match ship.state {
            ShipState::TransportLoading => {
                self.cargo_has_no_goal(id, Some(harbor));
                let ship = self.ship_mut(id);
                if ship.home.is_some() {
                    // The time for loading becomes the time for unloading.
                    ship.goal = ship.home;
                    ship.state = ShipState::TransportUnloading;
                } else {
                    self.stop_walk_timer(id);
                    self.unload_somewhere(id, ShipState::TransportSailing);
                }
            }
            ShipState::TransportUnloading => {
                self.cargo_has_no_goal(id, Some(harbor));
                self.stop_walk_timer(id);
                self.unload_somewhere(id, ShipState::TransportSailing);
            }
            ShipState::AttackLoading => self.abort_sea_attack(id),
            ShipState::AttackUnloading => {
                self.stop_walk_timer(id);
                self.abort_sea_attack(id);
            }
            _ if ship.on_expedition() || ship.explores() => {}
            _ => ship.goal = None,
        }
    }
}
