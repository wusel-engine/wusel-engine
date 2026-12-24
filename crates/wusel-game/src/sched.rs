//! Entity update scheduler: a 32-slot timing wheel, last registered runs
//! first, plus deferred destruction.

use crate::entity::Id;
use serde::{Deserialize, Serialize};

pub const SLOTS: usize = 32;

#[derive(Clone, Serialize, Deserialize)]
pub struct Scheduler {
    pub current: usize,
    slots: Vec<Vec<Id>>,
    /// Slot each entity is registered in (255 = none), indexed by id.
    reg: Vec<u8>,
    /// Ids to destroy after the update of that slot.
    graveyard: Vec<Vec<Id>>,
}

impl Default for Scheduler {
    fn default() -> Self {
        Self {
            current: 0,
            slots: vec![Vec::new(); SLOTS],
            reg: vec![255; 65536],
            graveyard: vec![Vec::new(); SLOTS],
        }
    }
}

impl Scheduler {
    /// Update `id` again after `delta` ticks (clamped to 1..=31).
    pub fn register(&mut self, id: Id, delta: u32) {
        self.unregister(id);
        let slot = (self.current + delta.clamp(1, 31) as usize) % SLOTS;
        // "insertion at the front, processing from the front": a Vec used as a stack
        self.slots[slot].push(id);
        if self.reg.len() <= id as usize {
            self.reg.resize(id as usize + 1, 255);
        }
        self.reg[id as usize] = slot as u8;
    }

    pub fn unregister(&mut self, id: Id) {
        let s = self.slot_of(id);
        if s != 255 {
            let v = &mut self.slots[s as usize];
            if let Some(i) = v.iter().rposition(|&x| x == id) {
                v.remove(i);
            }
            self.reg[id as usize] = 255;
        }
    }

    pub fn is_registered(&self, id: Id) -> bool {
        self.slot_of(id) != 255
    }

    /// In how many ticks `id` is updated again (0 = still in this one), `None` = not at all.
    pub fn due(&self, id: Id) -> Option<u32> {
        let slot = self.slot_of(id);
        (slot != 255).then(|| ((slot as usize + SLOTS - self.current) % SLOTS) as u32)
    }

    fn slot_of(&self, id: Id) -> u8 {
        self.reg.get(id as usize).copied().unwrap_or(255)
    }

    /// Next id to update in the current slot (LIFO).
    pub fn pop(&mut self) -> Option<Id> {
        let id = self.slots[self.current].pop()?;
        self.reg[id as usize] = 255;
        Some(id)
    }

    /// Queue `id` for destruction 31 ticks from now.
    pub fn bury(&mut self, id: Id) {
        self.unregister(id);
        self.graveyard[(self.current + 31) % SLOTS].push(id);
    }

    /// Ids whose destruction is due now; then advance the wheel.
    pub fn finish_tick(&mut self) -> Vec<Id> {
        let dead = std::mem::take(&mut self.graveyard[self.current]);
        self.current = (self.current + 1) % SLOTS;
        dead
    }
}
