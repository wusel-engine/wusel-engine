// SPDX-License-Identifier: GPL-3.0-or-later

//! What the player is told about a building: does it work, and if not, why?

use super::{Building, Part, farm};
use crate::arena::BuildingId;
use crate::geo::Pos;
use crate::kinds::{BuildingKind, Good, MovableKind, Priority};
use crate::movable::Job;
use crate::read::Reader;

/// Why nobody works in a finished building.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Idle {
    /// The player stopped it.
    Stopped,
    /// Nobody took up the work yet. `tool`: there is none of this tool, so
    /// nobody can.
    NoWorker { worker: MovableKind, tool: Option<Good> },
    /// Too little of these goods is there; all of them are needed.
    NoGoods(Vec<Good>),
    /// The miner needs one of these.
    Hungry(Vec<Good>),
    /// The stack of the product is full.
    NoRoom(Good),
    /// There is as much in stock as the player wants, see
    /// [`crate::economy::targets`].
    Enough(Good),
    /// Nothing to cut, to catch or to plant in the work area. Farmers say so,
    /// too, while everything they planted still grows. Mines: nothing is left
    /// in the ground.
    NothingFound,
    /// A smith without orders, see [`crate::economy::settings::Production`],
    /// or a hall for machines without any.
    NoOrders,
    /// The animals have to grow first.
    Growing,
    /// A healer without patients.
    NoPatients,
}

/// So many of the last pieces of work are remembered.
pub(crate) const RUNS: usize = 12;

impl Building {
    /// Whether the last pieces of work brought something, the last one first.
    /// Only for those who need some luck: miners and fishermen.
    pub fn last_runs(&self) -> &[bool] {
        match &self.part {
            Part::Mine(mine) => mine.found(),
            _ => &self.catches,
        }
    }

    pub(crate) fn note_catch(&mut self, caught: bool) {
        self.catches.insert(0, caught);
        self.catches.truncate(RUNS);
    }
}

impl<'a> Reader<'a> {
    /// Why a finished building with a worker stands still; `None` while it
    /// works, and for buildings nobody works in.
    pub fn why_idle(self, id: BuildingId) -> Option<Idle> {
        let b = self.s.buildings.get(id).filter(|b| b.is_finished())?;
        let kind = b.data().worker?;
        if b.priority == Priority::Stopped {
            return Some(Idle::Stopped);
        }
        let Some(worker) = b.worker.and_then(|w| self.s.movables.get(w)) else {
            let home = self.partition_at(b.door());
            let tool = kind.tool().filter(|&tool| self.goods_offered(home, tool) == 0);
            return Some(Idle::NoWorker { worker: kind, tool });
        };
        let waits = matches!(&worker.job, Job::Worker(w) if w.idle);
        // (they go on planting, but harvest nothing)
        use MovableKind::{AgaveFarmer, Beekeeper, Farmer, RiceFarmer, SunflowerFarmer, Winegrower};
        let grows = matches!(kind, AgaveFarmer | Beekeeper | Farmer | RiceFarmer | SunflowerFarmer | Winegrower);
        if let Some(good) = self.enough_for(b).filter(|_| waits || b.cannot_work || grows) {
            return Some(Idle::Enough(good));
        }
        if b.cannot_work {
            return Some(Idle::NothingFound);
        }
        if waits { self.what_is_missing(b) } else { None }
    }

    fn what_is_missing(self, b: &Building) -> Option<Idle> {
        let data = b.data();
        if b.machine_hall().is_some() {
            let Some(needs) = b.hall_needs(&self.s.numbers) else { return Some(Idle::NoOrders) };
            let there = |good| {
                let stack = data.wants.iter().find(|s| s.good == Some(good));
                stack.map_or(0, |s| self.stack_size(b.pos.plus(s.at), good))
            };
            return Some(Idle::NoGoods(needs.into_iter().filter(|n| there(n.0) < n.1).map(|n| n.0).collect()));
        }
        let missing = |stack: &crate::data::GoodStack| {
            stack.good.filter(|&good| {
                let there = self.stacks_at(b.pos.plus(stack.at)).filter(|s| s.0 == good).map(|s| s.1).max();
                there.unwrap_or(0) < self.s.numbers.input(b.kind, good)
            })
        };
        let missing: Vec<Good> = data.wants.iter().filter_map(missing).collect();
        let pieces = self.s.numbers.house(b.kind).output.max(1);
        let full = |at: Pos| self.room(at) < pieces;
        if let Part::Mine(_) = b.part {
            let product = data.gives.iter().find(|s| full(b.pos.plus(s.at))).and_then(|s| s.good);
            return Some(match product {
                Some(product) => Idle::NoRoom(product),
                None => Idle::Hungry(missing),
            });
        }
        // a pig that is ready needs only room, no food
        let is_ready = b.kind != BuildingKind::PigFarm || farm::grown_pig(self.s, b.id).is_some();
        let gives = data.gives.iter().find(|s| full(b.pos.plus(s.at))).and_then(|s| s.good);
        Some(match (gives, b.kind) {
            (Some(product), _) if is_ready => Idle::NoRoom(product),
            _ if !missing.is_empty() => Idle::NoGoods(missing),
            (_, BuildingKind::PigFarm | BuildingKind::DonkeyFarm) => Idle::Growing,
            (_, BuildingKind::Hospital) => Idle::NoPatients,
            (_, BuildingKind::Toolsmith | BuildingKind::Weaponsmith) => {
                // they put everything down at one place
                let drop = b.pos.plus(data.smith_drop);
                let product = self.stacks_at(drop).next().filter(|_| full(drop));
                product.map_or(Idle::NoOrders, |p| Idle::NoRoom(p.0))
            }
            _ => Idle::NothingFound,
        })
    }
}
