// SPDX-License-Identifier: GPL-3.0-or-later

//! Somebody plays with an advantage or a burden, so that people of different skill, or few
//! people against many computers, have an even match.
//!
//! The same three numbers for all games. A game's rules keep them with the player and ask them
//! where a soldier's blow, a soldier's health or the people of a house are worked out; what a
//! game does not have it leaves out. The step "Hardcore" has the values of monogameSettlers
//! (<https://github.com/meue/monogameSettlers>, MIT, (c) 2026 Marian (meue)).

use serde::{Deserialize, Serialize};

/// In percent more, or less, than everybody else has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Handicap {
    /// Of the soldiers' whole strength: 10 makes 60 % out of 50 % and 110 % out of 100 %.
    pub strength: i8,
    /// Health of soldiers.
    pub health: i8,
    /// People who come out of a house.
    pub settlers: i8,
}

impl Handicap {
    pub const NONE: Handicap = Handicap { strength: 0, health: 0, settlers: 0 };
    pub const HARDCORE: Handicap = Handicap { strength: 10, health: 20, settlers: 30 };
    /// Most and least of each number, and the steps between.
    pub const LIMITS: (i8, i8) = (-50, 100);
    pub const STEP: i8 = 10;

    pub fn is_none(self) -> bool {
        self == Handicap::NONE
    }

    /// In one or two letters: an advantage, a burden, or some of both.
    pub fn sign(self) -> &'static str {
        let all = [self.strength, self.health, self.settlers];
        match (all.iter().any(|n| *n > 0), all.iter().any(|n| *n < 0)) {
            (true, true) => "+-",
            (true, false) => "+",
            (false, true) => "-",
            (false, false) => "",
        }
    }

    /// Inside what is allowed: it may come from another machine.
    pub fn limited(self) -> Handicap {
        let (least, most) = Handicap::LIMITS;
        let fit = |n: i8| n.clamp(least, most);
        Handicap { strength: fit(self.strength), health: fit(self.health), settlers: fit(self.settlers) }
    }

    /// The strength of soldiers, where `whole` is that of a hundred percent. Rounded up, so that
    /// ten percent more also read as that where a game shows whole percents.
    pub fn strength(self, usual: i32, whole: i32) -> i32 {
        let more = -(-whole * i32::from(self.strength)).div_euclid(100);
        if self.strength == 0 { usual } else { (usual + more).max(1) }
    }

    /// The health of a soldier, in steps of `unit`.
    pub fn health(self, usual: i32, unit: i32) -> i32 {
        if self.health == 0 { usual } else { round(usual / unit.max(1), self.health) * unit.max(1) }
    }

    /// The people of a house.
    pub fn settlers(self, usual: u32) -> u32 {
        if self.settlers == 0 || usual == 0 { usual } else { round(usual as i32, self.settlers) as u32 }
    }
}

/// To the nearest whole number, and never nothing.
fn round(n: i32, more: i8) -> i32 {
    ((n * (100 + i32::from(more)) + 50) / 100).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_what_it_says() {
        let h = Handicap::HARDCORE;
        assert_eq!((h.strength(128, 256), h.strength(256, 256)), (154, 282));
        assert_eq!((h.health(100, 1), h.health(125 * 256, 256)), (120, 150 * 256));
        assert_eq!([10, 30, 100, 0].map(|n| h.settlers(n)), [13, 39, 130, 0]);
        // no percent is lost on the way
        assert!((1..=100).all(|n| Handicap { strength: n, ..h }.strength(2048, 2048) * 100 / 2048 == 100 + i32::from(n)));
        let less = Handicap { strength: -50, health: -50, settlers: -50 };
        assert_eq!((less.strength(20, 256), less.health(100, 1), less.settlers(1)), (1, 50, 1));
        for n in [1, 7, 300] {
            assert_eq!((Handicap::NONE.strength(n, 256), Handicap::NONE.health(n, 5), Handicap::NONE.settlers(n as u32)), (n, n, n as u32));
        }
        assert_eq!(Handicap { strength: 127, health: -128, settlers: 30 }.limited(), Handicap { strength: 100, health: -50, settlers: 30 });
        assert_eq!((h.limited(), Handicap::default()), (h, Handicap::NONE));
        assert_eq!([h, less, Handicap { health: -10, ..h }, Handicap::NONE].map(Handicap::sign), ["+", "-", "+-", ""]);
    }
}
