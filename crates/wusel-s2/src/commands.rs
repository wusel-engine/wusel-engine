// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! What players can order. Every change from outside goes through [`State::command`], in the
//! same order on all machines; nothing else may change a running match.
//!
//! A command that cannot be carried out (any more) changes nothing and answers with
//! [`Refused`]. The values come from the network and are checked here.

use crate::State;
use crate::arena::ObjId;
use crate::buildings::What;
use crate::buildings::warehouse::{Item, Orders};
use crate::data::{
    BUILDINGS, BuildingType, DISTRIBUTION, GOODS, Good, JOBS, Job, MILITARY_SCALE, RANKS, TOOLS, TRANSPORT_GROUP,
    TRANSPORT_GROUPS,
};
use crate::geometry::{Dir, Pt};
use crate::notes::Message;
use crate::object::Kind;
use crate::pacts::PactKind;
use crate::seas::ShipDir;
use crate::settings::DefenderSetting;
use crate::table::Table;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Why a command was not carried out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum Refused {
    #[error("there is no such player, or he has lost")]
    Player,
    #[error("there is nothing like that")]
    NothingThere,
    #[error("it belongs to somebody else")]
    NotYours,
    #[error("there is no room for it here")]
    Place,
    #[error("another military building is too close")]
    MilitaryNear,
    #[error("the settings of the match do not allow it")]
    Forbidden,
    #[error("there are enough of them")]
    TooMany,
    #[error("no road can go this way")]
    Route,
    #[error("it exists already")]
    Exists,
    #[error("it may not be pulled down now")]
    Demolition,
    #[error("a value is out of range")]
    Value,
    #[error("nobody can come")]
    NobodyFree,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    // The map
    SetFlag { at: Pt },
    DestroyFlag { at: Pt },
    BuildRoad { from: Pt, route: Vec<Dir>, boats: bool },
    DestroyRoad { flag: Pt, dir: Dir },
    /// Makes a donkey road (option `manual_donkey_roads`).
    UpgradeRoad { flag: Pt, dir: Dir },
    Build { building: BuildingType, at: Pt },
    DestroyBuilding { at: Pt },
    /// A geologist or a scout comes to an own flag.
    CallSpecialist { flag: Pt, job: Job },

    // Settings of the economy
    /// Shares from 0 to 10 in the order of [`DISTRIBUTION`].
    Distribution { shares: Vec<u8> },
    /// Building sites in the order of `order` (option `custom_build_order`) or by age.
    BuildOrder { custom: bool, order: Vec<BuildingType> },
    /// The place of each [transport group](TRANSPORT_GROUP), 0 goes first.
    Transport { places: [u8; TRANSPORT_GROUPS] },
    /// Priorities from 0 to 10, and changes to the single orders (option `tool_ordering`).
    Tools { priorities: [u8; TOOLS], orders: [i8; TOOLS] },
    Production { at: Pt, on: bool },
    /// What a warehouse does with one kind of goods or people.
    Inventory { at: Pt, item: Item, orders: Orders },
    AllGoods { at: Pt, orders: Vec<Orders> },
    AllPeople { at: Pt, orders: Vec<Orders> },
    /// Soldiers who stay in a warehouse to defend it.
    Reserve { at: Pt, rank: u8, count: u32 },
    /// Ships or boats.
    ShipyardMode { at: Pt, ships: bool },
    /// What a temple makes from wine and food (option `wine`).
    TempleMode { at: Pt, mode: TempleMode },

    // Soldiers
    /// In the order of [`MILITARY_SCALE`].
    Military { values: [u8; MILITARY_SCALE.len()] },
    Attack { at: Pt, soldiers: u32, strong: bool },
    /// Weapons and helpers of the stores become knights at once (only [`first`](crate::first)).
    CallKnights { count: u32 },
    /// The 26 goods in the order in which they are carried, or (`stores`) in which they leave a
    /// store that is emptied (only [`first`](crate::first)).
    GoodsOrder { goods: Vec<Good>, stores: bool },
    /// Most and least knights in the houses, by how near the enemy is, and how many stay in the
    /// castle (only [`first`](crate::first)).
    Garrisons { steps: [[u8; 2]; 4], castle: u8 },
    /// Better knights shall take the places of those in the houses (only [`first`](crate::first)).
    RelieveKnights,
    /// Where the castle stands (only [`first`](crate::first)).
    PlaceCastle { at: Pt },
    /// The same with ships (option `sea_attack`).
    SeaAttack { at: Pt, soldiers: u32, strong: bool },
    CoinsAllowed { at: Pt, on: bool },
    ArmorAllowed { at: Pt, on: bool },
    TroopLimit { at: Pt, rank: u8, count: u32 },

    // The sea and trade
    Expedition { harbor: Pt, start: bool },
    Exploration { harbor: Pt, start: bool },
    /// For a waiting expedition: `ship` counts the player's ships.
    Ship { ship: u32, order: ShipOrder },
    /// Goods or people for an ally's warehouse (option `trade`).
    Trade { to: Pt, item: Item, count: u32 },

    // Players
    OfferPact { to: u8, kind: PactKind, frames: Option<u32> },
    AcceptPact { by: u8, kind: PactKind, id: u32 },
    CancelPact { with: u8, kind: PactKind },
    ShowAllies { at: Pt },
    Surrender,
    /// Burns down everything the player has.
    DestroyAll,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TempleMode {
    /// One of the four, gold included, by chance.
    #[default]
    Random,
    IronOre,
    Coal,
    Stones,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShipOrder {
    Settle,
    Cancel,
    Sail(ShipDir),
}

/// Largest share or priority in the settings windows.
const MOST: u8 = 10;
/// Most tools that can be ordered at once.
const MOST_ORDERED: i32 = 100;

impl State {
    /// Carries out an order of a player.
    pub fn command(&mut self, player: u8, command: &Command) -> Result<(), Refused> {
        if !self.players.get(usize::from(player)).is_some_and(|p| p.is_used() && !p.defeated)
            || self.is_guest(player)
        {
            return Err(Refused::Player);
        }
        if !self.on_map(command) {
            return Err(Refused::Value);
        }
        use Command as C;
        match command {
            C::SetFlag { at } => self.set_flag(player, *at),
            C::DestroyFlag { at } => self.destroy_flag(player, *at),
            C::BuildRoad { from, route, boats } => self.build_road(player, *from, route, *boats),
            C::DestroyRoad { flag, dir } => self.destroy_road(player, *flag, *dir),
            C::UpgradeRoad { flag, dir } => self.order_donkey_road(player, *flag, *dir),
            C::Build { building, at } => self.build(player, *building, *at),
            C::CallKnights { count } => self.call_knights(player, *count),
            C::PlaceCastle { at } => self.place_castle(player, *at),
            C::GoodsOrder { goods, stores } => self.set_goods_order(player, goods, *stores),
            C::Garrisons { steps, castle } => self.set_garrisons(player, *steps, *castle),
            C::RelieveKnights => self.relieve_knights(player),
            C::DestroyBuilding { at } => self.destroy_building(player, *at),
            C::CallSpecialist { flag, job } => {
                if !matches!(job, Job::Geologist | Job::Scout) {
                    return Err(Refused::Value);
                }
                let flag = self.own_flag(player, *flag)?;
                if self.call_flag_worker(player, flag, *job) { Ok(()) } else { Err(Refused::NobodyFree) }
            }

            C::Distribution { shares } => self.set_distribution(player, shares),
            C::BuildOrder { custom, order } => self.set_build_order(player, *custom, order),
            C::Transport { places } => {
                if places.iter().any(|&p| usize::from(p) >= TRANSPORT_GROUPS) {
                    return Err(Refused::Value);
                }
                self.player_mut(player).transport = Table(TRANSPORT_GROUP.map(|group| places[usize::from(group)]));
                Ok(())
            }
            C::Tools { priorities, orders } => self.set_tools(player, priorities, orders),
            C::Production { at, on } => {
                let id = self.own_building(player, *at)?;
                if !matches!(self.building(id).what, What::Usual(_)) {
                    return Err(Refused::NothingThere);
                }
                self.set_production(id, *on);
                Ok(())
            }
            C::Inventory { at, item, orders } => {
                let id = self.own_warehouse(player, *at)?;
                self.set_orders(id, *item, *orders);
                Ok(())
            }
            C::AllGoods { at, orders } => {
                let id = self.own_warehouse(player, *at)?;
                if orders.len() != GOODS {
                    return Err(Refused::Value);
                }
                self.set_all_orders(id, false, orders);
                Ok(())
            }
            C::AllPeople { at, orders } => {
                let id = self.own_warehouse(player, *at)?;
                if orders.len() != JOBS {
                    return Err(Refused::Value);
                }
                self.set_all_orders(id, true, orders);
                Ok(())
            }
            C::Reserve { at, rank, count } => {
                let id = self.own_warehouse(player, *at)?;
                if usize::from(*rank) >= RANKS {
                    return Err(Refused::Value);
                }
                self.set_reserve(id, usize::from(*rank), *count);
                Ok(())
            }

            C::OfferPact { to, kind, frames } => {
                self.check_other(player, *to)?;
                self.offer_pact(player, *to, *kind, *frames);
                Ok(())
            }
            C::AcceptPact { by, kind, id } => {
                self.check_other(player, *by)?;
                self.accept_pact(player, *by, *kind, *id);
                Ok(())
            }
            C::CancelPact { with, kind } => {
                self.check_other(player, *with)?;
                self.cancel_pact(player, *with, *kind);
                Ok(())
            }
            C::ShowAllies { at } => {
                for other in 0..self.players.len() as u8 {
                    if other != player && self.is_ally(player, other) {
                        self.message(other, Message::LocationFromAlly { by: player }, Some(*at));
                    }
                }
                Ok(())
            }
            C::Surrender => {
                self.defeat(player);
                Ok(())
            }
            C::DestroyAll => {
                self.destroy_everything(Some(player));
                Ok(())
            }

            C::ShipyardMode { at, .. } | C::TempleMode { at, .. } => {
                self.own_building(player, *at)?;
                self.production_command(player, command)
            }
            C::Military { values } => {
                const DEFENDERS: usize = 2;
                let fixed = self.settings.options.defenders == DefenderSetting::Fixed;
                let settings = &mut self.player_mut(player).military_settings;
                for (i, (setting, value)) in settings.iter_mut().zip(values).enumerate() {
                    if i != DEFENDERS || !fixed {
                        *setting = (*value).min(MILITARY_SCALE[i]);
                    }
                }
                self.regulate_all_troops(player);
                self.refresh_defenders(player);
                Ok(())
            }
            C::Attack { .. }
            | C::SeaAttack { .. }
            | C::CoinsAllowed { .. }
            | C::ArmorAllowed { .. }
            | C::TroopLimit { .. } => self.military_command(player, command),
            C::Expedition { .. } | C::Exploration { .. } | C::Ship { .. } | C::Trade { .. } => {
                self.sea_command(player, command)
            }
        }
    }

    /// Do all places in the command lie on the map?
    fn on_map(&self, command: &Command) -> bool {
        use Command as C;
        let at = match command {
            C::BuildRoad { from: at, .. }
            | C::SetFlag { at }
            | C::DestroyFlag { at }
            | C::DestroyRoad { flag: at, .. }
            | C::UpgradeRoad { flag: at, .. }
            | C::Build { at, .. }
            | C::DestroyBuilding { at }
            | C::PlaceCastle { at }
            | C::CallSpecialist { flag: at, .. }
            | C::Production { at, .. }
            | C::Inventory { at, .. }
            | C::AllGoods { at, .. }
            | C::AllPeople { at, .. }
            | C::Reserve { at, .. }
            | C::ShowAllies { at }
            | C::ShipyardMode { at, .. }
            | C::TempleMode { at, .. }
            | C::Attack { at, .. }
            | C::CoinsAllowed { at, .. }
            | C::ArmorAllowed { at, .. }
            | C::TroopLimit { at, .. }
            | C::SeaAttack { at, .. }
            | C::Expedition { harbor: at, .. }
            | C::Exploration { harbor: at, .. }
            | C::Trade { to: at, .. } => *at,
            C::Distribution { .. }
            | C::BuildOrder { .. }
            | C::Transport { .. }
            | C::Tools { .. }
            | C::OfferPact { .. }
            | C::AcceptPact { .. }
            | C::CancelPact { .. }
            | C::Surrender
            | C::DestroyAll
            | C::CallKnights { .. }
            | C::GoodsOrder { .. }
            | C::Garrisons { .. }
            | C::RelieveKnights
            | C::Military { .. }
            | C::Ship { .. } => return true,
        };
        self.world.size().contains(at)
    }

    /// A finished building of the player.
    pub(crate) fn own_building(&self, player: u8, at: Pt) -> Result<ObjId, Refused> {
        let id = self.object_at(at).ok_or(Refused::NothingThere)?;
        match &self.get(id).kind {
            Kind::Building(b) if b.node.player == player => Ok(id),
            Kind::Building(_) => Err(Refused::NotYours),
            _ => Err(Refused::NothingThere),
        }
    }

    pub(crate) fn own_warehouse(&self, player: u8, at: Pt) -> Result<ObjId, Refused> {
        let id = self.own_building(player, at)?;
        if self.is_warehouse(id) { Ok(id) } else { Err(Refused::NothingThere) }
    }

    fn check_other(&self, player: u8, other: u8) -> Result<(), Refused> {
        if other == player || !self.players.get(usize::from(other)).is_some_and(|p| p.is_used()) {
            return Err(Refused::Player);
        }
        if self.settings.locked_teams { Err(Refused::Forbidden) } else { Ok(()) }
    }

    fn set_distribution(&mut self, player: u8, shares: &[u8]) -> Result<(), Refused> {
        if shares.len() != DISTRIBUTION.len() || shares.iter().any(|&s| s > MOST) {
            return Err(Refused::Value);
        }
        let own = self.player_mut(player);
        for ((good, building, _), &share) in DISTRIBUTION.into_iter().zip(shares) {
            own.distribution[good].percent[building] = share;
        }
        own.update_distribution();
        Ok(())
    }

    fn set_build_order(&mut self, player: u8, custom: bool, order: &[BuildingType]) -> Result<(), Refused> {
        let mut seen = Table::<bool, BUILDINGS>::default();
        for &typ in order {
            if std::mem::replace(&mut seen[typ], true) {
                return Err(Refused::Value);
            }
        }
        let own = self.player_mut(player);
        if order.len() != own.build_order.len() || own.build_order.iter().any(|&typ| !seen[typ]) {
            return Err(Refused::Value);
        }
        own.custom_build_order = custom;
        own.build_order = order.to_vec();
        Ok(())
    }

    fn set_tools(&mut self, player: u8, priorities: &[u8; TOOLS], orders: &[i8; TOOLS]) -> Result<(), Refused> {
        if priorities.iter().any(|&p| p > MOST) {
            return Err(Refused::Value);
        }
        let ordering = self.settings.options.tool_ordering;
        let own = self.player_mut(player);
        own.tools = *priorities;
        if ordering {
            for (count, &change) in own.tools_ordered.iter_mut().zip(orders) {
                *count = (i32::from(*count) + i32::from(change)).clamp(0, MOST_ORDERED) as u8;
            }
        }
        self.tools_changed(player);
        Ok(())
    }

    /// Goods whose stock can be controlled: shields and boats count as one kind each.
    pub fn controllable(good: Good) -> bool {
        good.counted() == good
    }
}
