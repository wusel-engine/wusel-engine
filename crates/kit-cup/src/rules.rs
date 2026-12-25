// SPDX-License-Identifier: MIT OR Apache-2.0

//! What somebody who makes a cup decides.

use crate::choose::{Step, Way};
use serde::{Deserialize, Serialize};

/// The most who can take part.
pub const MOST: usize = 128;

/// Who plays whom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    /// Whoever loses is out.
    Single,
    /// Whoever loses twice is out.
    Double,
    /// Everybody against everybody, once or twice.
    Round { twice: bool },
    /// Nobody is out: in every round one plays somebody who does about as well. `rounds`: 0 is as
    /// many as it takes to have one winner. The best `top` play it out afterwards (0: nobody).
    Swiss { rounds: u8, top: u8 },
    /// Groups of about `size` in which everybody plays everybody; the best `on` of each go on, and
    /// whoever loses then is out (or whoever loses twice, with `double`).
    Groups { size: u8, on: u8, twice: bool, double: bool },
}

/// In which order people are put into the draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Seeding {
    /// By [`Entry::seed`](crate::Entry::seed), so that the best meet late. Whoever has none comes
    /// after them, by lot.
    #[default]
    Seeds,
    /// By lot.
    Lot,
    /// As they came.
    Order,
}

/// So many games decide a duel at the most: whoever has won more than half of them has won.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Best {
    pub usual: u8,
    /// In the semifinals of what is played out, and for the third place.
    pub semi: u8,
    pub last: u8,
}

impl Best {
    pub fn of(n: u8) -> Best {
        Best { usual: n, semi: n, last: n }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rules {
    pub format: Format,
    /// So many people are one side.
    pub team: u8,
    pub best: Best,
    /// The losers of the semifinals play for the third place.
    pub third: bool,
    /// With [`Format::Double`]: whoever comes to the final without having lost must be beaten twice.
    pub again: bool,
    pub seeding: Seeding,
    /// Who does not come within so many seconds has lost. 0: everybody waits.
    pub wait: u32,
    /// So many seconds for each step of choosing; then it is chance. 0: no limit.
    pub think: u32,
    /// Only those are drawn who say that they are there, in the last so many seconds before the
    /// beginning ([`Cup::here`](crate::Cup::here)). 0: nobody has to.
    pub check: u32,
    /// So many can take part; whoever signs up later waits for somebody to leave.
    pub most: u16,
    /// Numbers of a match are shown when all of its duel is over.
    pub quiet: bool,
    /// What is played on.
    pub maps: Vec<String>,
    /// What a side can play with (factions, characters, decks), if that is part of the choosing.
    pub factions: Vec<String>,
    /// So many places to begin have the maps.
    pub places: u8,
    /// How the maps are found.
    pub way: Way,
    /// Steps of one's own before the first game of a duel, and before each of its games.
    pub before: Vec<Step>,
    pub each: Vec<Step>,
}

impl Default for Rules {
    fn default() -> Rules {
        Rules {
            format: Format::Single,
            team: 1,
            best: Best { usual: 1, semi: 3, last: 3 },
            third: true,
            again: true,
            seeding: Seeding::Seeds,
            wait: 600,
            think: 60,
            check: 0,
            most: MOST as u16,
            quiet: false,
            maps: Vec::new(),
            factions: Vec::new(),
            places: 2,
            way: Way::Chance,
            before: Vec::new(),
            each: Vec::new(),
        }
    }
}

/// Why a cup cannot begin with these rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Problem {
    /// Fewer than two, or more than [`MOST`].
    People,
    /// A duel needs an odd number of games, 1 to 9.
    Best,
    /// Sides of 1 to 8.
    Team,
    /// More go on than a group has, or groups of one.
    Groups,
    /// Steps that leave nothing to choose from.
    Choosing,
}

impl Rules {
    /// What suits so many people on one evening.
    pub fn for_people(sides: usize) -> Rules {
        let format = if (3..=5).contains(&sides) { Format::Round { twice: false } } else { Format::Single };
        let best = if sides <= 2 { Best::of(3) } else { Rules::default().best };
        Rules { format, best, ..Rules::default() }
    }

    pub fn problem(&self, sides: usize) -> Option<Problem> {
        let odd = |n: u8| n % 2 == 1 && n <= 9;
        if !(2..=MOST).contains(&sides) {
            return Some(Problem::People);
        }
        if ![self.best.usual, self.best.semi, self.best.last].into_iter().all(odd) {
            return Some(Problem::Best);
        }
        if !(1..=8).contains(&self.team) {
            return Some(Problem::Team);
        }
        if let Format::Groups { size, on, .. } = self.format
            && (size < 2 || on < 1 || on > size)
        {
            return Some(Problem::Groups);
        }
        (!self.can_choose()).then_some(Problem::Choosing)
    }

    /// In how many groups so many play, and how many of each go on.
    pub(crate) fn groups(&self, sides: usize) -> (usize, usize) {
        let Format::Groups { size, on, .. } = self.format else { return (1, 0) };
        // (as even as it goes; the smallest one still has more than go on, if that is possible)
        let mut n = sides.div_ceil(usize::from(size).max(2)).max(1);
        while n > 1 && sides / n < 2.max(usize::from(on)) {
            n -= 1;
        }
        // one group alone sends at least two, or there is nothing to play out
        let on = usize::from(on).max(if n == 1 { 2 } else { 1 });
        (n, on.min(sides / n))
    }

    /// So many rounds a table of so many has.
    pub(crate) fn rounds(&self, sides: usize) -> usize {
        let every = if sides % 2 == 0 { sides - 1 } else { sides };
        match self.format {
            Format::Swiss { rounds: 0, .. } => (sides.next_power_of_two().trailing_zeros() as usize).min(every),
            Format::Swiss { rounds, .. } => usize::from(rounds).min(every),
            Format::Round { twice } | Format::Groups { twice, .. } => every * (1 + usize::from(twice)),
            _ => 0,
        }
    }

    /// So many play it out after a Swiss table: none, or at least two.
    pub(crate) fn top(&self, sides: usize) -> usize {
        match self.format {
            Format::Swiss { top, .. } if top > 1 => usize::from(top).min(sides),
            _ => 0,
        }
    }
}
