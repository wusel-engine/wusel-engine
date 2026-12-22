// SPDX-License-Identifier: GPL-3.0-or-later

//! Chance for computer players: the same seed gives the same numbers on every machine. It has
//! nothing to do with the random numbers of the rules.

/// A splitmix generator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chance(pub u64);

impl Chance {
    fn number(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// From 0 to `end - 1`; 0 if `end` is 0.
    pub fn below(&mut self, end: usize) -> usize {
        let wide = u128::from(self.number()) * end as u128;
        (wide >> 64) as usize
    }

    /// True `times` out of `total` times.
    pub fn is(&mut self, times: usize, total: usize) -> bool {
        self.below(total) < times
    }

    pub fn one_in(&mut self, total: usize) -> bool {
        self.is(1, total)
    }

    pub fn pick<T: Copy>(&mut self, items: &[T]) -> Option<T> {
        items.get(self.below(items.len())).copied()
    }

    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            items.swap(i, self.below(i + 1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeats_itself_and_is_fair() {
        let (mut a, mut b) = (Chance(7), Chance(7));
        assert_eq!([(); 9].map(|_| a.below(100)), [(); 9].map(|_| b.below(100)));
        let hits = (0..10_000).filter(|_| a.is(3, 10)).count();
        assert!((2_800..3_200).contains(&hits), "{hits}");
        assert_eq!((a.below(0), a.pick::<u8>(&[])), (0, None));
        let mut cards: Vec<u32> = (0..52).collect();
        a.shuffle(&mut cards);
        assert_ne!(cards, (0..52).collect::<Vec<_>>());
        cards.sort_unstable();
        assert_eq!(cards, (0..52).collect::<Vec<_>>());
    }
}
