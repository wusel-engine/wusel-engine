// SPDX-License-Identifier: GPL-3.0-or-later

//! Target stocks (`Options::stock_targets`): how much of a good its player wants to have lying
//! ready. Whoever makes only this good pauses while there is enough of it, as if the stack at the
//! door was full. The behaviour is that of the economy targets of Widelands, written anew.
//!
//! What counts is what the page of the goods in stock shows, in the same partition: what nobody
//! fetches yet. What a workshop or a building site already got is spoken for. Otherwise a sawmill
//! would stop while everybody still waits for boards.

use crate::building::Building;
use crate::command::CommandError;
use crate::geo::Pos;
use crate::kinds::{BuildingKind, Good};
use crate::read::Reader;
use crate::state::World;
use serde::{Deserialize, Serialize};

/// The most a player can wish for.
pub const MOST: u8 = 200;

/// How much of one good shall lie in stock.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TargetStock {
    /// 0: whatever comes.
    pub amount: u8,
    /// There was enough the last time somebody wanted to make some.
    reached: bool,
}

impl TargetStock {
    /// Work goes on once so many are missing: without this, a workshop would start and stop with
    /// every piece somebody fetches.
    pub fn gap(self) -> u32 {
        u32::from(self.amount.div_ceil(5).min(5))
    }

    /// Whether there is enough now.
    fn is_reached_by(self, stock: u32) -> bool {
        let gap = if self.reached { self.gap().saturating_sub(1) } else { 0 };
        self.amount != 0 && stock + gap >= self.amount.into()
    }
}

impl World<'_> {
    /// Sets how much of a good shall lie in the stocks of the partition at `at`.
    pub(crate) fn set_target(&mut self, player: u8, at: Pos, good: Good, amount: u8) -> Result<(), CommandError> {
        if !self.s.options.stock_targets || !good.is_droppable() {
            return Err(CommandError::BadValue);
        }
        let home = self.partition_mut(at).filter(|p| p.player == Some(player)).ok_or(CommandError::NotYourLand)?;
        let target = home.settings.targets.get_mut(good.slot()).ok_or(CommandError::BadValue)?;
        // (the new number counts at once, not only after the gap)
        *target = TargetStock { amount: amount.min(MOST), reached: false };
        Ok(())
    }

    /// Whether nobody at `at` need make this good now.
    pub(crate) fn has_enough(&mut self, at: Pos, good: Good) -> bool {
        if !self.s.options.stock_targets {
            return false;
        }
        let home = self.partition_at(at);
        let target = |w: &Self| w.partition(home).and_then(|p| p.settings.targets.get(good.slot()).copied());
        let Some(target) = target(self).filter(|t| t.amount != 0) else { return false };
        let reached = target.is_reached_by(self.goods_offered(home, good));
        if let Some(p) = self.partition_mut(at) {
            p.settings.targets[good.slot()].reached = reached;
        }
        reached
    }
}

impl<'a> Reader<'a> {
    /// How much of a good the player wants to have in stock around `at`; 0: whatever comes.
    pub fn target(self, at: Pos, good: Good) -> u8 {
        self.target_at(at, good).amount
    }

    fn target_at(self, at: Pos, good: Good) -> TargetStock {
        let home = self.partition(self.partition_at(at)).filter(|_| self.s.options.stock_targets);
        home.and_then(|p| p.settings.targets.get(good.slot())).copied().unwrap_or_default()
    }

    /// The good of which there is enough, so that this building has nothing to do.
    pub(crate) fn enough_for(self, b: &Building) -> Option<Good> {
        let is_enough = |&good: &Good| self.target_at(b.door(), good).reached;
        if matches!(b.kind, BuildingKind::Toolsmith | BuildingKind::Weaponsmith) {
            let production = &self.partition(self.partition_at(b.door()))?.settings.production;
            let shares = if b.kind == BuildingKind::Toolsmith { &production.tool_shares } else { &production.weapon_shares };
            let mut wanted = shares.iter().filter(|s| s.1 > 0).map(|s| s.0);
            let first = wanted.next().filter(is_enough)?;
            return wanted.all(|good| is_enough(&good)).then_some(first);
        }
        match b.data().gives[..] {
            [only] => only.good.filter(is_enough),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stops_at_the_target_and_goes_on_after_the_gap() {
        assert!(!TargetStock::default().is_reached_by(500), "no target");
        for amount in 1..=MOST {
            let full = u32::from(amount);
            let going = TargetStock { amount, reached: false };
            let paused = TargetStock { amount, reached: true };
            assert!(going.is_reached_by(full) && !going.is_reached_by(full - 1));
            // down from the target: it pauses for a while, and not until there is nothing left
            let on = (0..=full).rev().find(|&stock| !paused.is_reached_by(stock)).unwrap();
            assert_eq!(on, full - paused.gap());
        }
    }
}
