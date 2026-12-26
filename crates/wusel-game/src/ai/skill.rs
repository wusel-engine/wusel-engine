//! What a computer player that keeps going does better at the higher levels, besides the
//! variables its scripts know ([`super::VARS`]). The original's own play as they always did.

use super::PlayerAi;
use crate::game::Game;

#[derive(Debug, Clone, Copy)]
pub(super) struct Skill {
    /// Time to look for the place of a building, in a hundred of the original's.
    pub think: i32,
    /// Pioneers that take land without towers; geologists are only called back with them.
    pub pioneers: i32,
    /// Towers begun at the same time while boards or stones are short.
    pub short_towers: i32,
    /// Foresters for a hundred woodcutters.
    pub foresters: i32,
    /// It tears down towers that stand far inside its land.
    pub tears_down: bool,
    /// How big its economy becomes, in percent of a big one (`growth.rs`).
    pub economy: i32,
}

const USUAL: Skill = Skill { think: 100, pioneers: 0, short_towers: 1, foresters: 100, tears_down: false, economy: 60 };
/// (Over all tribes the hard one is ahead of the middle one in four matches of five, and that one of
/// the easy one in more. What sets them apart most is how fast they find places.)
const LEVELS: [Skill; 3] = [
    Skill { think: 250, economy: 30, ..USUAL },
    USUAL,
    Skill { think: 30, pioneers: 4, short_towers: 2, foresters: 100, tears_down: true, economy: 100 },
];

impl PlayerAi {
    /// For what only those do who keep going ([`PlayerAi::sturdy`]).
    pub(super) fn skill(&self) -> Skill {
        LEVELS[usize::from(self.level.clamp(1, 3)) - 1]
    }

    pub(super) fn skill_if_sturdy(&self, g: &Game) -> Skill {
        if self.sturdy(g) { self.skill() } else { USUAL }
    }
}
