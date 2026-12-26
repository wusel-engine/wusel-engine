// SPDX-License-Identifier: GPL-3.0-or-later

//! What a player has set at a house of Settlers IV, and the orders that set another one the same
//! way: whether it works, what it takes, makes and sends, how many soldiers it wants, and its
//! working area.

use wusel_game::entity::Id;
use wusel_game::game::{Command, Game};
use wusel_game::grid::Pos;
use wusel_game::ids::{building, good};
use wusel_game::military::TowerOp;
use wusel_game::vehicle::vt;

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// Its kind ([`building::plain`]).
    pub btype: u16,
    /// It was finished.
    built: bool,
    working: bool,
    /// A site that is built before others.
    first: bool,
    /// The goods it stores, one bit for each.
    accept: u64,
    /// The middle of its working area, if the player has moved it.
    middle: Option<Pos>,
    soldiers: Option<[u8; 2]>,
    vehicles: Option<[u8; vt::COUNT]>,
    /// Where a market or port sends goods, and how many of each.
    target: Id,
    sends: Vec<u8>,
}

/// A finished tower cannot be stopped.
pub fn can_stop(g: &Game, id: Id) -> bool {
    g.entities.building(id).is_some_and(|b| b.site.is_some() || !g.mil.towers.contains_key(&id))
}

/// The orders that change the soldiers of a tower from one wish to another.
pub fn soldiers(id: Id, now: [u8; 2], wish: [u8; 2]) -> Vec<Command> {
    let one = |(kind, (now, wish)): (u8, (u8, u8))| {
        let op = if wish > now { TowerOp::More { kind } } else { TowerOp::Less { kind } };
        (0..wish.abs_diff(now)).map(move |_| Command::TowerCommand { id, op })
    };
    (0u8..).zip(now.into_iter().zip(wish)).flat_map(one).collect()
}

/// A building site takes this order already. The rest of its settings it gets when it is finished.
pub fn for_sites(g: &Game, c: &Command) -> bool {
    match c {
        Command::SetWorkArea { .. } | Command::SitePriority { .. } => true,
        Command::SetWorking { .. } | Command::TowerCommand { .. } => false,
        _ => g.tweaks.site_settings,
    }
}

impl Settings {
    pub fn of(g: &Game, id: Id) -> Option<Self> {
        let (e, b) = (g.entities.get(id)?, g.entities.building(id)?);
        let moved = g.first_work_center(e.owner, b.btype).is_some_and(|first| first != b.work_center);
        let trade = g.trade_state(id);
        Some(Self {
            btype: building::plain(b.btype),
            built: b.site.is_none(),
            working: b.working,
            first: b.priority,
            accept: b.accept,
            middle: moved.then(|| e.pos.offset(b.work_center.0, b.work_center.1)),
            soldiers: g.mil.towers.get(&id).filter(|t| t.uid == e.uid).map(|t| t.wish),
            vehicles: g.workshop(id).map(|w| w.orders),
            target: trade.map_or(0, |t| t.target),
            sends: trade.map(|t| t.leave.clone()).unwrap_or_default(),
        })
    }

    /// It has wishes for soldiers, but the house knows nothing of soldiers yet.
    pub fn too_early(&self, g: &Game, id: Id) -> bool {
        self.soldiers.is_some() && !g.mil.towers.contains_key(&id)
    }

    /// What is still to be ordered for a house of the same kind.
    pub fn orders(&self, g: &Game, id: Id) -> Vec<Command> {
        let (Some(e), Some(b)) = (g.entities.get(id), g.entities.building(id)) else { return Vec::new() };
        if building::plain(b.btype) != self.btype {
            return Vec::new();
        }
        let mut all = Vec::new();
        // (that a site rests does not mean that the house shall, nor the other way round)
        let alike = self.built == b.site.is_none();
        if alike && self.working != b.working && can_stop(g, id) {
            all.push(Command::SetWorking { id, on: self.working });
        }
        if alike && !self.built && self.first != b.priority {
            all.push(Command::SitePriority { id });
        }
        let good = (0..good::COUNT as u8).filter(|good| (self.accept ^ b.accept) & (1 << good) != 0);
        all.extend(good.map(|good| Command::SetStorageAccept { id, good, on: self.accept & (1 << good) != 0 }));
        let there = e.pos.offset(b.work_center.0, b.work_center.1);
        let at = self.middle.and_then(|at| g.work_center(id, at)).filter(|at| *at != there);
        all.extend(at.map(|at| Command::SetWorkArea { id, at }));
        if let (Some(wish), Some(tower)) = (self.soldiers, g.mil.towers.get(&id)) {
            all.extend(soldiers(id, tower.wish, wish));
        }
        if let Some(wish) = self.vehicles {
            let now = g.workshop(id).map_or([0; vt::COUNT], |w| w.orders);
            let orders = (0u8..).zip(wish.into_iter().zip(now)).filter(|(_, (wish, now))| wish != now);
            all.extend(orders.map(|(vtype, (wish, now))| Command::WorkshopOrder { id, vtype, delta: i16::from(wish) - i16::from(now) }));
        }
        let trade = g.trade_state(id);
        if self.target != 0 && trade.is_none_or(|t| t.target != self.target) && g.trade_possible(id, self.target) {
            all.push(Command::SetTradeTarget { id, target: self.target });
        }
        for (good, &count) in (0u8..).zip(&self.sends) {
            if trade.and_then(|t| t.leave.get(usize::from(good)).copied()).unwrap_or(0) != count {
                all.push(Command::SetTradeOrder { id, good, count });
            }
        }
        all
    }
}
