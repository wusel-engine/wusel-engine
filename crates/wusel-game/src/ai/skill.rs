//! What a computer player that keeps going does better at the higher levels, besides the
//! variables its scripts know ([`super::VARS`]). The original's own play as they always did.

use super::PlayerAi;
use crate::game::Game;

macro_rules! skill {
    ($($(#[$doc:meta])* $name:ident: $usual:expr,)*) => {
        #[derive(Debug, Clone, Copy)]
        pub(super) struct Skill { $($(#[$doc])* pub $name: i32,)* }
        /// As the original's.
        const USUAL: Skill = Skill { $($name: $usual,)* };
    };
}

skill! {
    /// Time to look for the place of a building, in a hundred of the original's.
    think: 100,
    /// Pioneers that take land without towers, in groups.
    pioneers: 0,
    /// Towers begun at the same time while boards or stones are short.
    short_towers: 1,
    /// Foresters for a hundred woodcutters.
    foresters: 100,
    /// It tears down towers that stand far inside its land.
    tears_down: 0,
    /// How big its economy becomes, in percent of a big one (`growth.rs`).
    economy: 60,
    /// How early it wants mines, weapons and gold: percent of the time that has gone by.
    pace: 100,
    /// The most weapons and gold it wants to be able to make, above what the original wants.
    weapons: 200,
    gold: 75,
    /// The gold it wants to begin with, at least.
    first_gold: 0,
    /// Building sites at the same time.
    sites: 15,
    /// Buildings of the same kind it puts down together, as far as goods, tools and work for them
    /// are there.
    together: 1,
    /// Fish for each mine whose people eat, in the count of what its fishers can make.
    fish: 42,
    /// Bowmen for a hundred swordsmen.
    bows: 50,
    /// Percent of the strength over its enemy that the scripts' variables ask for before it attacks.
    caution: 100,
    /// The same after a peace people have agreed on, in percent of that.
    pressed: 80,
    /// Of a hundred attacks so many go for a single tower, with one squad.
    raids: 20,
    /// Carriers without work that are enough: with fewer it builds another house.
    spare: 30,
    /// Houses at the same time when nobody at all is left to carry anything.
    homes: 1,
    /// Geologists that look at the mountains now and then.
    geologists: 0,
    /// Leaders it orders at once.
    leaders: 12,
    /// Only a squad of so many gets a leader.
    led: 0,
}

/// (Measured over all tribes on six maps, 80 minutes: the hard one is ahead of the middle one in more
/// than four matches of five, the middle one of the easy one in nearly all. For the hard one gold
/// early on, houses, carriers to spare and towers torn down did most; more bowmen, only soldiers of
/// high levels, and swordsmen that go for bowmen first did nothing or harm.)
const LEVELS: [Skill; 3] = [
    Skill { think: 250, economy: 30, pioneers: 5, geologists: 3, ..USUAL },
    Skill { together: 2, homes: 2, spare: 40, pioneers: 10, geologists: 3, led: 4, ..USUAL },
    Skill {
        think: 30,
        pioneers: 20,
        geologists: 5,
        short_towers: 2,
        tears_down: 1,
        economy: 100,
        gold: 200,
        first_gold: 30,
        sites: 25,
        together: 4,
        homes: 3,
        spare: 60,
        caution: 70,
        raids: 40,
        led: 4,
        ..USUAL
    },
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
