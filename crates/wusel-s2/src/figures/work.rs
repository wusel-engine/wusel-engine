// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! What people do in their buildings, and which trade does what.
//!
//! [`worker`](super::worker) does everything around it and calls the functions here. They
//! hand on to the trades by the building, because helpers have several:
//!
//! | Trade | Where | Course of the [`WorkState`]s |
//! |---|---|---|
//! | Craftsmen, miners, well | here | `Pause` → `Working` → `Rest` → `CarryOut`, without a product `try_to_work` |
//! | Woodcutter, forester, farmer, … | [`outside`](super::outside) | `Pause` → `ToWorkplace` → `Working` → `Return` |
//! | Hunter, skinner | [`hunter`](super::hunter) | after an animal |
//! | Scout in a lookout tower | here | never works |
//! | Shipwright in the mode for ships | [`shipwright`](super::shipwright) | goes to a hull at the shore |
//! | Catapult | [`catapults`](crate::catapults) | |

use super::carrier::CarrierKind;
use super::worker::WorkState;
use crate::State;
use crate::arena::ObjId;
use crate::commands::{Command, Refused, TempleMode};
use crate::data::{BuildingType, Good, Job, Product, Tool};
use crate::geometry::{Dir, Pt};
use crate::ground::{Ground, ResourceKind};
use crate::notes::{Message, Note, Sound};
use crate::pace::AFTER_WORK;
use crate::settings::{MineBehavior, MineFallback, Pace, Water};
use crate::statistics::Stat;

/// With [`MineBehavior::SlowExhaustion`]: so much in the ground is found every time.
const PLENTY: u32 = 20;

/// Frames a miner of the first game needs to go down and to come up again.
const IN_AND_OUT: u32 = 274;

/// Who goes about his work, by the building he belongs to.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Trade {
    Craft,
    Outside,
    Hunter,
    Skinner,
    Tower,
    Shipwright,
    Catapult,
}

impl Trade {
    pub(super) fn of(typ: BuildingType) -> Self {
        use BuildingType as B;
        match typ {
            B::Woodcutter | B::Fishery | B::Quarry | B::Forester | B::Farm | B::Vineyard | B::Charburner => {
                Self::Outside
            }
            B::Hunter => Self::Hunter,
            B::Skinner => Self::Skinner,
            B::LookoutTower => Self::Tower,
            B::Shipyard => Self::Shipwright,
            B::Catapult => Self::Catapult,
            _ => Self::Craft,
        }
    }
}

/// What a mine digs for, its place in [`Options::mines`](crate::settings::Options::mines) and
/// what comes out.
fn mine(typ: BuildingType) -> Option<(ResourceKind, usize, Good)> {
    Some(match typ {
        BuildingType::GraniteMine => (ResourceKind::Granite, 0, Good::Stones),
        BuildingType::CoalMine => (ResourceKind::Coal, 1, Good::Coal),
        BuildingType::IronMine => (ResourceKind::Iron, 2, Good::IronOre),
        BuildingType::GoldMine => (ResourceKind::Gold, 3, Good::Gold),
        _ => return None,
    })
}

impl State {
    fn trade_of(&self, building: ObjId) -> Trade {
        Trade::of(self.building(building).typ)
    }

    /// Does its worker leave the house for his work?
    pub(crate) fn works_outside(&self, building: ObjId) -> bool {
        matches!(self.trade_of(building), Trade::Outside | Trade::Hunter)
    }

    /// He has just come to the building for the first time.
    pub(super) fn work_begins(&mut self, id: ObjId) {
        let Some(building) = self.worker(id).building else { return };
        if self.trade_of(building) == Trade::Tower {
            let (p, player) = (self.pos(building), self.fig(id).player);
            self.make_visible_around(p, self.numbers.lookout_sight, player);
            self.message(player, Message::TowerOccupied, Some(p));
        }
        if self.building(building).typ.is_mine() && self.as_first_original(self.fig(id).player) {
            self.miner_gets_hungry(id);
        }
    }

    /// Are the goods there, and whatever else he needs?
    pub(super) fn work_goods_available(&mut self, id: ObjId, building: ObjId) -> bool {
        let goods = self.goods_available(building);
        let first = self.is_first(self.fig(id).player);
        let options = &self.settings.options;
        match self.building(building).typ {
            BuildingType::LookoutTower => false,
            // They need goods for some of their work only and look for themselves.
            BuildingType::Vineyard | BuildingType::Charburner => true,
            BuildingType::Armory => goods || self.cheap_weapons(id) && self.worker(id).task.shield_next,
            BuildingType::Metalworks if goods && options.idle_metalworks => {
                let own = self.player(self.fig(id).player);
                own.tools_ordered.iter().chain(&own.tools).any(|&n| n > 0)
            }
            BuildingType::Well => self.can_dig(building, ResourceKind::Water),
            BuildingType::PigFarm if self.as_first_original(self.fig(id).player) => goods || self.worker(id).task.fed,
            typ if typ.is_mine() && self.as_first_original(self.fig(id).player) => goods || self.worker(id).task.fed,
            typ => match mine(typ) {
                Some((kind, i, _)) if goods => {
                    first || options.mines[i] == MineBehavior::WorksEverywhere || self.can_dig(building, kind)
                }
                _ => goods,
            },
        }
    }

    /// The time he was waiting for is up.
    pub(super) fn work_event(&mut self, id: ObjId, _event: u32) {
        self.walk_mut(id).timer = None;
        let Some(building) = self.worker(id).building else { return };
        match self.trade_of(building) {
            Trade::Craft => self.craft_event(id, building),
            Trade::Outside => self.outside_event(id, building),
            Trade::Hunter => self.hunter_event(id, building),
            Trade::Skinner => self.skinner_event(id, building),
            Trade::Tower => {}
            // Whoever builds a ship is outside, whoever makes a boat is not.
            Trade::Shipwright
                if self.pos(id) != self.pos(building)
                    || self.worker(id).state == WorkState::Pause && self.usual(building).ships =>
            {
                self.shipwright_event(id, building);
            }
            Trade::Shipwright => self.craft_event(id, building),
            Trade::Catapult => self.catapult_event(id, building),
        }
    }

    /// He has made a step outside, in a state only the work knows.
    pub(super) fn work_walked(&mut self, id: ObjId) {
        let Some(building) = self.worker(id).building else { return };
        match self.trade_of(building) {
            Trade::Outside => self.outside_walked(id, building),
            Trade::Hunter => self.hunter_walked(id, building),
            Trade::Skinner => self.skinner_walked(id, building),
            Trade::Shipwright => self.shipwright_walked(id, building),
            Trade::Craft | Trade::Tower | Trade::Catapult => {}
        }
    }

    /// The building is destroyed while he works: gives back reserved nodes, trees, fields.
    pub(super) fn work_aborted(&mut self, id: ObjId) {
        let Some(building) = self.worker(id).building else { return };
        match self.building(building).typ {
            BuildingType::LookoutTower => {
                let (p, player) = (self.pos(id), self.fig(id).player);
                self.recalc_visibility_around(p, self.numbers.lookout_sight, player, Some(building));
            }
            BuildingType::Hunter | BuildingType::Skinner => self.leave_animal(id),
            _ => self.outside_aborted(id),
        }
    }

    /// The commands for shipyards and temples; the building is the player's own.
    pub(crate) fn production_command(&mut self, player: u8, command: &Command) -> Result<(), Refused> {
        let (at, wanted) = match command {
            Command::ShipyardMode { at, .. } => (*at, BuildingType::Shipyard),
            Command::TempleMode { at, .. } => (*at, BuildingType::Temple),
            _ => return Err(Refused::Value),
        };
        let id = self.own_building(player, at)?;
        if self.building(id).typ != wanted {
            return Err(Refused::NothingThere);
        }
        match command {
            Command::ShipyardMode { ships, .. } => self.usual_mut(id).ships = *ships,
            Command::TempleMode { mode, .. } => self.usual_mut(id).temple = *mode,
            _ => {}
        }
        Ok(())
    }

    /// The priorities or orders for tools are new: metalworks that rest look again.
    pub(crate) fn tools_changed(&mut self, player: u8) {
        for building in self.player(player).usual[BuildingType::Metalworks].clone() {
            if let Some(worker) = self.usual(building).worker {
                self.worker_got_goods(worker);
            }
        }
    }

    // Common to several trades

    pub(super) fn set_work_timer(&mut self, id: ObjId, wait: u32) {
        let timer = self.events.add(id, wait, super::worker::WORK);
        self.walk_mut(id).timer = Some(timer);
    }

    /// Nothing to do at the moment: he looks again after a pause.
    pub(super) fn pause_again(&mut self, id: ObjId, building: ObjId) {
        self.worker_mut(id).state = WorkState::Pause;
        self.set_work_timer(id, self.pause_before_next_look(id, building));
        self.usual_starts_idling(building);
    }

    /// One can see or hear him work from now on.
    pub(super) fn note_work(&mut self, id: ObjId) {
        self.note(Note::Sound { at: self.pos(id), sound: Sound::Work(self.fig(id).job) });
    }

    /// The next step home. At the flag he goes in, or gives up when there is no way of at most
    /// `far` steps.
    pub(super) fn walk_back(&mut self, id: ObjId, building: ObjId, far: u32) {
        let (pos, flag) = (self.pos(id), self.flag_place(building));
        if pos == flag {
            self.worker_puts_ware_down(id, building);
        } else if let Some(way) = self.way_on_foot(pos, flag, far, false) {
            self.start_walking(id, way[0]);
        } else {
            self.worker_abrogate(id);
            self.start_wandering(id, None);
            self.wander(id);
        }
    }

    // Craftsmen

    pub(super) fn craft_event(&mut self, id: ObjId, building: ObjId) {
        match self.worker(id).state {
            WorkState::Pause => {
                if !self.begin_craft(id, building) {
                    self.worker_mut(id).state = WorkState::WaitForGoods;
                    self.usual_starts_idling(building);
                }
            }
            WorkState::Working => {
                let rest = match self.pace(self.fig(id).player) {
                    Pace::Roots => self.fig(id).job.info().wait2.max(1),
                    Pace::Original => AFTER_WORK,
                };
                self.set_work_timer(id, rest);
                self.worker_mut(id).state = WorkState::Rest;
                self.usual_mut(building).working = false;
            }
            WorkState::Rest => {
                let product = self.craft_product(id, building);
                self.worker_mut(id).ware = product;
                if product.is_some() {
                    self.start_walking(id, Dir::SE);
                    self.worker_mut(id).state = WorkState::CarryOut;
                } else {
                    self.pause_begins(id, building);
                    self.try_to_work(id);
                }
                match self.building(building).typ {
                    BuildingType::Mint => {
                        let coins = self.numbers.house(BuildingType::Mint).output;
                        self.change_stat(self.fig(id).player, Stat::Gold, coins.into());
                    }
                    BuildingType::DonkeyBreeder => self.new_donkey(building),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// The option, and in the first game always: one set of material for sword and shield.
    fn cheap_weapons(&self, id: ObjId) -> bool {
        self.settings.options.half_cost_weapons || self.is_first(self.fig(id).player)
    }

    /// Takes the goods and starts. `false`: something is missing after all.
    fn begin_craft(&mut self, id: ObjId, building: ObjId) -> bool {
        let first = self.is_first(self.fig(id).player);
        let mut attempts = 1;
        let options = &self.settings.options;
        let half_cost = options.half_cost_weapons || first;
        let mut consume = true;
        // Frames before and after the work itself.
        let mut around = 0;
        let original = self.as_first_original(self.fig(id).player);
        match self.building(building).typ {
            BuildingType::Well => {
                let exhaustible = options.water == Water::Exhaustible;
                let Some(p) = self.dig_place(building, ResourceKind::Water) else { return false };
                if exhaustible {
                    self.world.reduce_resource(p);
                }
            }
            BuildingType::Metalworks => {
                let player = self.fig(id).player;
                let tool = self.ordered_tool(player).or_else(|| self.any_tool(player));
                self.worker_mut(id).task.tool = tool;
                if tool.is_none() {
                    return false;
                }
            }
            BuildingType::Armory => consume = !(half_cost && self.worker(id).task.shield_next),
            typ if typ.is_mine() && first => {
                let Some((kind, ..)) = mine(typ) else { return false };
                let (tries, found) = self.dig_by_chance(building, kind, if original { 3 } else { 4 });
                attempts = tries;
                self.worker_mut(id).task.found = found;
                consume = if original {
                    around = IN_AND_OUT;
                    let hungry = !self.worker(id).task.fed;
                    self.miner_gets_hungry(id);
                    hungry
                } else {
                    // One time of eight he is not hungry.
                    self.rng.rand(8) != 0
                };
            }
            BuildingType::PigFarm if original => consume = !self.worker(id).task.fed,
            typ => {
                if let Some((kind, i, _)) = mine(typ)
                    && options.mines[i] != MineBehavior::WorksEverywhere
                {
                    let behavior = options.mines[i];
                    let Some(p) = self.dig_place(building, kind) else { return false };
                    let takes = match behavior.takes() {
                        Some((times, of)) => self.rng.rand(of) < times,
                        None => behavior == MineBehavior::Default,
                    };
                    if takes {
                        self.world.reduce_resource(p);
                    }
                }
            }
        }
        self.set_work_timer(id, self.house(building).time * attempts + around);
        self.worker_mut(id).state = WorkState::Working;
        self.usual_mut(building).working = true;
        if consume {
            self.consume_goods(building);
        }
        self.note_work(id);
        true
    }

    fn craft_product(&mut self, id: ObjId, building: ObjId) -> Option<Good> {
        let player = self.fig(id).player;
        let typ = self.building(building).typ;
        match typ {
            BuildingType::Metalworks => self.worker_mut(id).task.tool.take().map(Tool::good),
            BuildingType::Armory => {
                let task = &mut self.worker_mut(id).task;
                task.shield_next = !task.shield_next;
                let sword = task.shield_next;
                Some(if sword { Good::Sword } else { Good::ShieldRomans.for_nation(self.player(player).nation) })
            }
            BuildingType::Temple => Some(match self.usual(building).temple {
                TempleMode::Random => {
                    [Good::Gold, Good::IronOre, Good::Coal, Good::Stones][self.rng.rand(4) as usize]
                }
                TempleMode::IronOre => Good::IronOre,
                TempleMode::Coal => Good::Coal,
                TempleMode::Stones => Good::Stones,
            }),
            _ if typ.is_mine() && self.is_first(player) => {
                let (_, _, good) = mine(typ)?;
                let found = self.worker(id).task.found;
                if self.as_first_original(player) {
                    self.mine_was_dug(id, building, found);
                }
                found.then_some(good)
            }
            _ if typ.is_mine() => self.mine_product(building),
            BuildingType::PigFarm if self.as_first_original(player) => {
                self.pigs_grow(id);
                self.pig_leaves(id).then_some(Good::Ham)
            }
            BuildingType::PigFarm if self.is_first(player) => {
                let (pigs, leaves) = self.pigs_breed(self.worker(id).task.pigs);
                self.worker_mut(id).task.pigs = pigs;
                leaves.then_some(Good::Ham)
            }
            _ => match typ.info().product {
                Product::Good(good) => Some(good),
                Product::Nothing | Product::Job(_) | Product::Work => None,
            },
        }
    }

    // Tools

    /// One of the ordered tools; those with a higher priority come first more often.
    fn ordered_tool(&mut self, player: u8) -> Option<Tool> {
        let own = self.player(player);
        let weight = |i: usize| if own.tools_ordered[i] == 0 { 0 } else { own.tools[i].max(1) };
        let i = self.draw_tool(std::array::from_fn(weight))?;
        let own = self.player_mut(player);
        own.tools_ordered[i as usize] -= 1;
        if own.tools_ordered.iter().all(|&n| n == 0) {
            self.message(player, Message::ToolsFinished, None);
        }
        Some(i)
    }

    /// Any tool, as the priorities say. With all of them at zero the option decides.
    fn any_tool(&mut self, player: u8) -> Option<Tool> {
        let priorities = self.player(player).tools;
        match self.draw_tool(priorities) {
            None if !self.settings.options.idle_metalworks => self.draw_tool([1; Tool::ALL.len()]),
            tool => tool,
        }
    }

    fn draw_tool(&mut self, weights: [u8; Tool::ALL.len()]) -> Option<Tool> {
        let sum: u32 = weights.iter().map(|&w| u32::from(w)).sum();
        if sum == 0 {
            return None;
        }
        let mut n = self.rng.rand(sum);
        Tool::ALL.into_iter().zip(weights).find_map(|(tool, weight)| {
            let hit = n < u32::from(weight);
            n = n.wrapping_sub(u32::from(weight));
            hit.then_some(tool)
        })
    }

    // Digging

    /// The nodes from which a mine or well can take something.
    fn dig_places(&self, building: ObjId, kind: ResourceKind) -> impl Iterator<Item = Pt> + '_ {
        let p = self.pos(building);
        let radius = self.house(building).radius;
        let near = std::iter::once(p).chain(self.world.size().around(p, radius));
        near.filter(move |&q| self.world.land.resource(q).has(kind))
    }

    /// The first of these nodes; without one the building is exhausted.
    fn dig_place(&mut self, building: ObjId, kind: ResourceKind) -> Option<Pt> {
        let place = self.dig_places(building, kind).next();
        if place.is_none() {
            self.building_exhausted(building);
        }
        place
    }

    /// How much a mine at this place could dig, in the usual case one ware for each.
    pub fn mine_yield(&self, typ: BuildingType, at: Pt) -> u32 {
        let Some((kind, ..)) = mine(typ) else { return 0 };
        let near = std::iter::once(at).chain(self.world.size().around(at, self.numbers.house(typ).radius));
        near.map(|p| self.world.land.resource(p)).filter(|r| r.has(kind)).map(|r| u32::from(r.amount)).sum()
    }

    fn can_dig(&mut self, building: ObjId, kind: ResourceKind) -> bool {
        self.dig_place(building, kind).is_some()
    }

    /// With [`MineBehavior::SlowExhaustion`]: how often (percent) the mine finds something.
    /// `None` for all others.
    pub(crate) fn mine_chance(&self, building: ObjId) -> Option<u32> {
        let (kind, i, _) = mine(self.building(building).typ)?;
        if self.settings.options.mines[i] != MineBehavior::SlowExhaustion {
            return None;
        }
        let left: u32 =
            self.dig_places(building, kind).map(|p| u32::from(self.world.land.resource(p).amount)).sum();
        Some((left * 100 / PLENTY).min(100))
    }

    fn mine_product(&mut self, building: ObjId) -> Option<Good> {
        let (kind, _, good) = mine(self.building(building).typ)?;
        if let Some(chance) = self.mine_chance(building) {
            if self.rng.rand(100) >= chance {
                return self.mine_fallback(kind);
            }
            // The last bit stays everywhere, so that the mine never ends.
            let place = self.dig_places(building, kind).find(|&p| self.world.land.resource(p).amount > 1);
            if let Some(p) = place {
                self.world.reduce_resource(p);
            }
        }
        Some(good)
    }

    /// What a miner brings who has found nothing.
    fn mine_fallback(&mut self, kind: ResourceKind) -> Option<Good> {
        match self.settings.options.mine_fallback {
            MineFallback::Nothing => None,
            MineFallback::Granite25 => (self.rng.rand(100) < 25).then_some(Good::Stones),
            MineFallback::Granite50 => (self.rng.rand(100) < 50).then_some(Good::Stones),
            MineFallback::Granite100 => Some(Good::Stones),
            MineFallback::LowerGrade => match kind {
                ResourceKind::Gold => Some(Good::IronOre),
                ResourceKind::Iron => Some(Good::Coal),
                ResourceKind::Coal => Some(Good::Stones),
                _ => None,
            },
        }
    }

    // Donkeys

    /// A donkey leaves the stable, for a busy road or for a warehouse.
    fn new_donkey(&mut self, building: ObjId) {
        let player = self.node(building).player;
        let found = self.find_road_for_donkey(building);
        let (road, goal) = match found {
            Some((road, goal)) => (Some(road), goal),
            None => (None, building),
        };
        let p = self.pos(building);
        let donkey = self.new_carrier(CarrierKind::Donkey, p, player, road, goal);
        self.player_mut(player).change_people(Job::PackDonkey, 1);
        let door = self.node(building).routes[Dir::SE as usize];
        let figure = self.fig_mut(donkey);
        figure.road = door;
        figure.road_pos = 0;
        figure.road_back = true;
        match road {
            Some(road) => self.road_mut(road).carriers[1] = Some(donkey),
            None => self.go_home(donkey, None),
        }
        self.world.add_figure(p, donkey);
        self.act_at_first(donkey);
    }
}
