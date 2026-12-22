// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The random generator of the game (XorShift64*). It lives in the state, so a loaded
//! game throws the same dice as the one that was saved.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rng {
    state: u64,
    /// Number of calls so far, a cheap first check when two runs are compared.
    pub calls: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        // Zero is the one state the generator never leaves.
        Self { state: seed.max(1), calls: 0 }
    }

    fn next(&mut self) -> u64 {
        self.state ^= self.state >> 12;
        self.state ^= self.state << 25;
        self.state ^= self.state >> 27;
        self.state.wrapping_mul(2_685_821_657_736_338_717)
    }

    /// A number from 0 to `max - 1`.
    pub fn rand(&mut self, max: u32) -> u32 {
        self.calls += 1;
        if max == 0 {
            return 0;
        }
        (self.next() % u64::from(max)) as u32
    }

    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            items.swap(i, self.rand(i as u32 + 1) as usize);
        }
    }
}
