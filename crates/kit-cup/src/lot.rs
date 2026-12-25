// SPDX-License-Identifier: MIT OR Apache-2.0

//! Chance that comes out the same on every machine.

/// Of a number that was drawn once for the whole cup, and what the lot is about.
pub(crate) struct Lot(u64);

impl Lot {
    pub fn new(seed: u64, about: u64) -> Lot {
        let mut lot = Lot(seed ^ about.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        lot.next();
        lot
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let z = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Less than `n`.
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }

    pub fn shuffle<T>(&mut self, all: &mut [T]) {
        for n in (1..all.len()).rev() {
            all.swap(n, self.below(n + 1));
        }
    }
}

/// Teams of `size` out of people of whom somebody has said how strong they are: as even as a snake
/// makes them. Whoever is left over is in none of them (the last ones by strength).
pub fn mix(strength: &[i32], size: usize, seed: u64) -> Vec<Vec<usize>> {
    let teams = strength.len() / size.max(1);
    let mut all: Vec<usize> = (0..strength.len()).collect();
    // (by lot among equals)
    Lot::new(seed, 0x7ea3).shuffle(&mut all);
    all.sort_by_key(|n| std::cmp::Reverse(strength[*n]));
    let mut out = vec![Vec::new(); teams];
    for (n, who) in all.into_iter().take(teams * size).enumerate() {
        let (round, at) = (n / teams, n % teams);
        out[if round % 2 == 0 { at } else { teams - 1 - at }].push(who);
    }
    out
}
