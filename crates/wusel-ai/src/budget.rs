// SPDX-License-Identifier: GPL-3.0-or-later

//! How much to think in one tick, so that the picture does not stutter.
//!
//! It is counted in steps of work (a node looked at), never in time: a clock would make the
//! orders depend on the speed of the machine.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Budget {
    per_tick: i64,
    left: i64,
}

impl Budget {
    pub fn new(per_tick: u32) -> Self {
        Self { per_tick: per_tick.into(), left: 0 }
    }

    /// Call it once in every tick. What was too much in the last ones is paid back first;
    /// what was not needed is lost.
    pub fn next_tick(&mut self) {
        self.left = (self.left + self.per_tick).min(self.per_tick);
    }

    /// Is there anything left? Ask before a piece of work, whose size nobody knows yet.
    pub fn is_left(&self) -> bool {
        self.left > 0
    }

    /// Tell it afterwards what it was.
    pub fn spend(&mut self, steps: usize) {
        self.left -= steps as i64;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn too_much_is_paid_back() {
        let mut budget = Budget::new(10);
        assert!(!budget.is_left());
        budget.next_tick();
        budget.next_tick();
        budget.spend(25);
        assert!(!budget.is_left());
        budget.next_tick();
        assert!(!budget.is_left());
        budget.next_tick();
        assert!(budget.is_left());
    }
}
