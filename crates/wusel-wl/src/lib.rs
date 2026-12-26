// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The rules of Widelands: its tribes, their economies and their soldiers.
//!
//! A [`State`] is a whole match. It only changes by [`State::step`] (one
//! twentieth of a second) and by [`State::obey`]; the same start and the same
//! orders give the same state everywhere. All numbers are integers.
//!
//! | Here | In Widelands |
//! |---|---|
//! | [`state`] | `Game`, `CmdQueue`, `ObjectManager` |
//! | [`ground`] | `Map`, `Field`, `Path`, `CheckStep…` |
//! | [`immovable`] | `Immovable` and its programs |
//! | [`road`], [`ware`] | `Flag`, `RoadBase`, `WareInstance` |
//! | [`economy`] | `Economy`, `Router`, `Request`, `Transfer`, `Supply` |
//! | [`bob`], [`work`] | `Bob`, `Worker` with its tasks and programs, `Carrier` |
//! | [`critter`] | `Critter` |
//! | [`building`], [`warehouse`], [`site`] | `Building`, `InputQueue`, `Warehouse`, `ConstructionSite`, `DismantleSite` |
//! | [`production`], [`training`], [`military`] | `ProductionSite`, `ProductionProgram`, `TrainingSite`, `MilitarySite` |
//! | [`soldier`] | `Soldier`, `Battle` |
//! | [`ship`], [`fleet`] | `Ship`, `PortDock`, `ShipFleet` with its schedule, `ExpeditionBootstrap` |
//! | [`ferry`] | `Ferry`, `FerryFleet`, `Waterway` |
//! | [`market`] | `Market`, `TradeAgreement`, the carriers of a caravan |
//! | [`script`] | the Lua interface, win conditions |
//! | [`scripted`] | what the engine's own scripts can do; not in Widelands |
//! | [`player`], [`order`], [`start`] | `Player`, the player commands, the starting conditions |
//! | [`from_s2`] | `S2MapLoader` |
//!
//! What is different on purpose:
//!
//! - Every random number and every search has an order that does not depend on
//!   the machine. Searches come past the nodes as often as in the original
//!   ([`ground::Ground::visits`]); only the houses that attackers come from
//!   are taken from near to far.
//! - Requests are compared with whole numbers of 64 bits, and the chances of
//!   hunting animals come from a small table.
//! - A warehouse that is destroyed sends at most 500 workers of a kind away;
//!   the rest is lost instead of waiting for ever in a house that is gone.
//! - Naval warfare (soldiers on ships, battles at sea, landings) is not there
//!   yet; the original has it switched off unless a match asks for it.

pub mod arena;
pub mod bob;
pub mod building;
pub mod critter;
pub mod diary;
pub mod economy;
pub mod ferry;
pub mod fleet;
pub mod from_s2;
pub mod ground;
pub mod immovable;
pub mod market;
pub mod military;
pub mod order;
mod pieces;
pub mod player;
pub mod ports;
pub mod production;
pub mod road;
pub mod sandbox;
pub mod save_layout;
pub mod script;
pub mod scripted;
pub mod ship;
pub mod site;
pub mod soldier;
pub mod start;
pub mod state;
pub mod stone;
pub mod training;
pub mod ware;
pub mod warehouse;
pub mod work;

pub use arena::Id;
pub use order::Order;
pub use script::Script;
pub use start::Seat;
pub use state::{Note, STEP_MS, State};

#[cfg(test)]
extern crate self as wusel_wl;
#[cfg(test)]
#[path = "../tests/common/mod.rs"]
mod common;
#[cfg(test)]
mod by_hand;
#[cfg(test)]
mod fights;
#[cfg(test)]
mod sweep;
