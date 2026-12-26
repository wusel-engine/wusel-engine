// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Goods that vanish from their stack, because a thief takes them.

use super::goods::OfferPriority;
use crate::arena::Key;
use crate::geo::Pos;
use crate::kinds::Good;
use crate::read::Reader;
use crate::state::World;

impl<'a> Reader<'a> {
    /// Whether `player` would steal here. Goods of allies are safe; in
    /// JSettlers only the own ones are.
    pub fn can_steal(self, p: Pos, player: u8) -> bool {
        let is_safe = self.spared(player, p) || self.g.owner(p).is_some_and(|owner| self.same_team(owner, player));
        !is_safe && self.stacks_at(p).next().is_some()
    }
}

impl World<'_> {
    /// Takes one good away from a stack of somebody else.
    pub(crate) fn steal_good(&mut self, p: Pos, player: u8) -> Option<Good> {
        if !self.can_steal(p, player) {
            return None;
        }
        let good = self.stacks_at(p).next()?.0;
        self.take_good(p, good).then(|| {
            self.count_offers_anew(p, good);
            self.ask_again(p, good);
            good
        })
    }

    /// Everything that lies there is gone, whoever counted on it. False: there was nothing.
    pub(crate) fn clear_stacks(&mut self, p: Pos) -> bool {
        let all: Vec<(Good, u8)> = self.stacks_at(p).collect();
        for &(good, amount) in &all {
            for _ in 0..amount {
                if self.take_good(p, good) {
                    self.count_offers_anew(p, good);
                    self.ask_again(p, good);
                }
            }
        }
        !all.is_empty()
    }

    /// Offers what is left. Everyone on the way to this stack looks for
    /// another one.
    fn count_offers_anew(&mut self, p: Pos, good: Good) {
        let offered = |w: &Self, priority| -> u16 {
            let offers = w.s.economy.offers.iter().map(|(_, o)| o);
            offers.filter(|o| o.at == p && o.good == good && o.priority == priority).map(|o| o.amount).sum()
        };
        let (normal, low) = (offered(self, OfferPriority::Normal), offered(self, OfferPriority::Low));
        let left = self.stack_size(p, good) as u16;
        self.withdraw_offers(p, good);
        for i in 0..(normal + low).min(left) {
            self.offer(p, good, if i < normal { OfferPriority::Normal } else { OfferPriority::Low });
        }
    }

    /// A site that got the good already needs another one. (In JSettlers it
    /// waits for ever.)
    fn ask_again(&mut self, p: Pos, good: Good) {
        let Some(b) = self.building_at(p).and_then(|id| self.s.buildings.get(id)) else { return };
        let fits = |key: &Key| self.s.economy.requests.get(*key).is_some_and(|r| r.at == p && r.good == good);
        let Some(key) = b.requests().find(fits) else { return };
        let home = self.partition_at(p);
        let Some(r) = self.s.economy.requests.get_mut(key) else { return };
        let Some(missing) = &mut r.missing else { return };
        *missing += 1;
        if r.home.is_none() {
            // it had everything and left the queue
            r.home = Some(home);
            let r = *r;
            if let Some(partition) = self.s.economy.partitions.get_mut(home) {
                partition.queue(key, &r);
            }
        }
    }
}
