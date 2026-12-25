// SPDX-License-Identifier: GPL-3.0-or-later

//! Random numbers (SplitMix64). Every step of the generator has its own, so
//! that one can change without all others.

#[derive(Debug, Clone)]
pub struct Dice(u64);

#[derive(Debug, Clone, Copy)]
pub enum Step {
    Heights,
    Shores,
    Rivers,
    Patches,
    Ores,
    Fish,
    Things,
    Starts,
}

impl Dice {
    /// `tries`: how many maps of this seed had no place for all players.
    pub fn new(seed: u32, step: Step, tries: u8) -> Dice {
        Dice(u64::from(seed) << 16 | (step as u64) << 8 | u64::from(tries))
    }

    pub fn draw(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let z = (self.0 ^ self.0 >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let z = (z ^ z >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ z >> 31) >> 32) as u32
    }

    /// 0 … n − 1
    pub fn below(&mut self, n: usize) -> usize {
        (u64::from(self.draw()) * n as u64 >> 32) as usize
    }

    /// −n … n
    pub fn swing(&mut self, n: i32) -> i32 {
        self.below(2 * n as usize + 1) as i32 - n
    }
}
