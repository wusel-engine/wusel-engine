// SPDX-License-Identifier: GPL-3.0-or-later

//! The original's random numbers.

#[derive(Debug, Clone)]
pub struct Chance(u32);

impl Chance {
    pub fn new(seed: u32) -> Chance {
        Chance(seed)
    }

    /// 0 … 65535
    pub fn draw(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(1_812_433_253).wrapping_add(1);
        self.0 >> 16
    }

    /// 0 … n − 1; one is drawn even if there is nothing to choose.
    pub fn below(&mut self, n: i32) -> i32 {
        let r = self.draw();
        if n > 0 { (r % n as u32) as i32 } else { 0 }
    }
}
