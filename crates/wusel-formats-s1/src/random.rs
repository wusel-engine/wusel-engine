// SPDX-License-Identifier: GPL-3.0-or-later

//! The game's random numbers.

/// Three 16-bit words. The same words always give the same numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Random(pub [u16; 3]);

impl Random {
    pub fn draw(&mut self) -> u16 {
        let [a, b, c] = self.0;
        let result = a.wrapping_add(b) ^ c;
        let c = c.wrapping_add(b);
        let b = b ^ c;
        self.0 = [result, b.rotate_right(1), c.rotate_right(1)];
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_numbers() {
        let mut r = Random([0x3eaa ^ 0x5a5a, 0x990e ^ 0xa5a5, 0xfdd3 ^ 0xc3c3]);
        let six: [u16; 6] = std::array::from_fn(|_| r.draw());
        assert_eq!(six, [0x9f8b, 0x7fce, 0x91b6, 0xc111, 0xcd06, 0xeb45]);
    }
}
