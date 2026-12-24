//! Target stocks (`Tweaks::stock_targets`): how much of a good its player wants to have lying
//! ready. Whoever makes only this good pauses while there is enough of it. The behaviour is that
//! of the economy targets of Widelands, written anew.
//!
//! What counts is what is free: in stores, at the workshops that made it and on its way to a
//! store. What a workshop or a building site already got is spoken for. Otherwise a sawmill would
//! stop while everybody still waits for boards. Every piece of land that is not connected counts by
//! itself, as its goods cannot help the others.

use crate::entity::{Id, Kind, PileRole};
use crate::game::Game;
use crate::grid::Pos;

/// The most a player can wish for; 0: no target.
pub const MAX: u8 = 200;

/// Work goes on once so many are missing: without this, a workshop would start and stop with
/// every piece somebody fetches.
pub fn gap(target: u8) -> u32 {
    u32::from(target.div_ceil(5).min(5))
}

/// Whether there is enough, if this is what was so the last time.
pub fn is_enough(target: u8, stock: u32, was: bool) -> bool {
    let target_reached = if was { stock + gap(target) > target.into() } else { stock >= target.into() };
    target != 0 && target_reached
}

impl Game {
    /// How much of `good` the player wants in stock; 0: whatever comes.
    pub fn target(&self, player: u8, good: u8) -> u8 {
        if !self.tweaks.stock_targets {
            return 0;
        }
        self.players.get(usize::from(player).wrapping_sub(1)).and_then(|p| p.targets.get(good as usize)).copied().unwrap_or(0)
    }

    /// `Command::SetTarget`.
    pub(crate) fn set_stock_target(&mut self, player: u8, good: u8, amount: u8) {
        if !self.tweaks.stock_targets {
            return;
        }
        let target = self.player_mut(player).and_then(|p| p.targets.get_mut(good as usize));
        let Some(target) = target else { return };
        *target = amount.min(MAX);
        // the new number counts at once, not only after the gap
        for id in self.entities.ids() {
            if self.entities.get(id).is_some_and(|e| e.owner == player) {
                if let Some(b) = self.entities.building_mut(id) {
                    b.enough.retain(|&g| g != good);
                }
            }
        }
    }

    /// What is free of `good` on the player's land that belongs to `eco`.
    pub fn free_stock(&self, player: u8, eco: u32, good: u8) -> u32 {
        self.free_where(player, good, |p| self.eco_of(p) == eco)
    }

    /// The same on all of the player's land.
    pub fn free_goods(&self, player: u8, good: u8) -> u32 {
        self.free_where(player, good, |_| true)
    }

    fn free_where(&self, player: u8, good: u8, there: impl Fn(Pos) -> bool) -> u32 {
        let mut sum = 0;
        for e in self.entities.of(player) {
            let Kind::Pile(p) = &e.kind else { continue };
            if p.good != good || !e.alive || !there(e.pos) {
                continue;
            }
            if self.pile_offered(e.id) {
                sum += u32::from(p.available());
            }
            if p.role == PileRole::Storage {
                sum += u32::from(p.coming);
            }
        }
        sum
    }

    /// Whether building `id` need not make `good` now, as its target is reached.
    pub(crate) fn has_enough(&mut self, id: Id, good: u8) -> bool {
        let Some(owner) = self.entities.get(id).map(|e| e.owner) else { return false };
        let target = self.target(owner, good);
        if target == 0 {
            return false;
        }
        let stock = self.free_stock(owner, self.entity_eco(id), good);
        let Some(b) = self.entities.building_mut(id) else { return false };
        let enough = is_enough(target, stock, b.enough.contains(&good));
        b.enough.retain(|&g| g != good);
        if enough {
            b.enough.push(good);
        }
        enough
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stops_at_the_target_and_goes_on_after_the_gap() {
        assert!(!is_enough(0, 500, false) && !is_enough(0, 500, true), "no target");
        for target in 1..=MAX {
            let full = u32::from(target);
            assert!(is_enough(target, full, false) && !is_enough(target, full - 1, false));
            // down from the target: it pauses for a while, and not until there is nothing left
            let on = (0..=full).rev().find(|&stock| !is_enough(target, stock, true)).unwrap();
            assert_eq!(on, full - gap(target));
            assert!((1..=5).contains(&gap(target)));
        }
        assert_eq!([1, 5, 6, 10, 20, 21, 200].map(gap), [1, 1, 2, 2, 4, 5, 5]);
    }
}
