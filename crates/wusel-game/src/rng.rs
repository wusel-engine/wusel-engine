//! The simulation's random generator: a 32-bit LCG returning the upper
//! 16 bits.

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Rand16 {
    pub state: u32,
    pub calls: u32,
}

impl Rand16 {
    /// Seed of every new game.
    pub const GAME_SEED: u32 = 290_671;
    /// Seed of the animal manager's ambient generator.
    pub const AMBIENT_SEED: u32 = 688_265_585;

    pub fn new(seed: u32) -> Self {
        Self {
            state: seed,
            calls: 0,
        }
    }

    /// Next value, 0..=65535.
    pub fn next(&mut self) -> u32 {
        self.state = self.state.wrapping_mul(1_812_433_253).wrapping_add(1);
        self.calls = self.calls.wrapping_add(1);
        self.state >> 16
    }

    /// `next() mod n`.
    pub fn modulo(&mut self, n: u32) -> u32 {
        if n == 0 { 0 } else { self.next() % n }
    }

    /// `(n · next()) >> 16`, uniform in 0..n.
    pub fn scaled(&mut self, n: u32) -> u32 {
        ((n as u64 * self.next() as u64) >> 16) as u32
    }

    /// Percentage test: `next() < floor(p · 65536 / 100)`.
    pub fn percent(&mut self, p: u32) -> bool {
        self.next() < p * 65536 / 100
    }
}
