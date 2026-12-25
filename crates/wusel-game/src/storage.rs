//! Storage areas and hauling goods to storage.

use crate::entity::{Id, Kind, PileRole};
use crate::game::Game;
use crate::grid::Pos;
use crate::ids::{building, settler};

impl Game {
    /// Is the storage slot `p` free (no good assigned or nothing in or on its way)?
    fn slot_free(&self, p: Id) -> bool {
        self.entities
            .pile(p)
            .is_some_and(|s| s.good == 0 || (s.amount == 0 && s.coming == 0 && s.leaving == 0))
    }

    /// Target slot for one unit of `good` coming from `from`: over all working
    /// storages of `owner` in `eco` that accept the good, a slot already
    /// holding it with space, else the storage's first free slot; the nearest
    /// candidate wins.
    pub fn storage_slot(&self, owner: u8, eco: u32, good: u8, from: Pos) -> Option<Id> {
        if good == 0 || good >= 64 {
            return None;
        }
        let mut best: Option<(i32, Id)> = None;
        for e in self.entities.of(owner) {
            let Kind::Building(b) = &e.kind else { continue };
            if e.owner != owner
                || !e.alive
                || b.btype != building::STORAGEAREA
                || b.site.is_some()
                || !b.working
                || b.accept & (1u64 << good) == 0
            {
                continue;
            }
            let Some(slot) = self.slot_in(e.id, good) else { continue };
            if self.entity_eco(e.id) != eco {
                continue;
            }
            let d = self
                .entities
                .get(slot)
                .map_or(i32::MAX, |s| s.pos.dist(from));
            if best.is_none_or(|x| d < x.0) {
                best = Some((d, slot));
            }
        }
        best.map(|b| b.1)
    }

    /// The slot of a storage that takes one more `good`, if it accepts it: one that holds some
    /// already, else its first free one.
    pub(crate) fn slot_in(&self, storage: Id, good: u8) -> Option<Id> {
        let b = self.entities.building(storage).filter(|b| good < 64 && b.accept & (1u64 << good) != 0)?;
        let room = self.numbers().pile as u8;
        let holds = |p: &Id| self.entities.pile(*p).is_some_and(|s| s.role == PileRole::Trade && s.good == good && s.has_space(room));
        let held = b.piles.iter().copied().find(|p| !self.slot_free(*p) && holds(p));
        held.or_else(|| b.piles.iter().copied().find(|&p| self.slot_free(p)))
    }

    /// A production or anywhere pile sends one unit to a storage, if one
    /// accepts the good and a carrier is free.
    pub fn request_space(&mut self, pile: Id) {
        let Some((owner, pos, good)) = self
            .entities
            .get(pile)
            .and_then(|e| Some((e.owner, e.pos, self.entities.pile(pile)?.good)))
        else {
            return;
        };
        if good == 0 {
            return;
        }
        let eco = self.eco_of(pos);
        if eco == 0 {
            return;
        }
        let Some(slot) = self.storage_slot(owner, eco, good, pos) else {
            return;
        };
        let Some(c) = self.nearest_free(owner, eco, settler::CARRIER, pos) else {
            return;
        };
        if let Some(s) = self.entities.pile_mut(slot) {
            s.good = good; // a free slot is now reserved for the good
        }
        self.start_transport(c, pile, slot, good);
    }

    /// A storage slot that ran empty becomes free again, unless trade still
    /// asks for its good.
    pub fn release_slot_if_empty(&mut self, pile: Id) {
        if self.trade_wanted(pile) > 0 {
            return;
        }
        if let Some(p) = self.entities.pile_mut(pile) {
            if p.role == PileRole::Trade && p.amount == 0 && p.coming == 0 && p.leaving == 0 {
                p.good = 0;
            }
        }
    }

    /// Goods stored in a storage area: (good, amount) per slot.
    pub fn storage_contents(&self, id: Id) -> Vec<(u8, u8)> {
        self.entities.building(id).map_or(Vec::new(), |b| {
            b.piles
                .iter()
                .filter_map(|&p| self.entities.pile(p))
                .map(|p| (p.good, p.amount))
                .collect()
        })
    }
}
