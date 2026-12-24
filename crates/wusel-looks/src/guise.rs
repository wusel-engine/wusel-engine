// SPDX-License-Identifier: GPL-3.0-or-later

//! Whose pictures show a people: the peoples of all games in one list, for the settings and for a
//! match in which each player looks like another game.

use crate::equals::{Tribe, people_for};
use wusel_formats_s2::content::Nation;
use wusel_formats_s3::contents::People;

/// A game whose pictures can show another one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Game {
    Four,
    Three,
    Two,
}

/// Somebody to look like.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Guise {
    Four(Tribe),
    Three(People),
    Two(Nation),
}

impl Guise {
    /// Everybody whose pictures there are, game by game.
    pub fn all() -> impl Iterator<Item = Self> {
        let four = Tribe::ALL.into_iter().map(Self::Four);
        let three = People::ALL.iter().copied().map(Self::Three);
        four.chain(three).chain(Nation::ALL.into_iter().map(Self::Two))
    }

    pub fn game(self) -> Game {
        match self {
            Self::Four(_) => Game::Four,
            Self::Three(_) => Game::Three,
            Self::Two(_) => Game::Two,
        }
    }

    /// Who fits a nation of Settlers II if its match has the pictures of `game`, where that is
    /// somebody of a game that `has` pictures here. Settlers IV has nobody like the Nubians and
    /// the Japanese: Egyptians and Asians of Settlers III are much nearer.
    pub fn for_nation(nation: Nation, game: Game, has: impl Fn(Game) -> bool) -> Self {
        let foreign = matches!(nation, Nation::Africans | Nation::Japanese);
        match game {
            Game::Two => Self::Two(nation),
            Game::Four if !foreign || !has(Game::Three) => Self::Four(Tribe::for_nation(nation)),
            Game::Four | Game::Three => Self::Three(people_for(nation)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_finds_somebody() {
        assert_eq!(Guise::all().count(), 5 + 4 + 4);
        let who = |nation, game, three: bool| {
            Guise::for_nation(nation, game, |g| g != Game::Three || three)
        };
        assert_eq!(who(Nation::Africans, Game::Four, true), Guise::Three(People::Egyptian));
        assert_eq!(who(Nation::Japanese, Game::Four, true), Guise::Three(People::Asian));
        assert_eq!(who(Nation::Japanese, Game::Four, false), Guise::Four(Tribe::Trojan));
        for nation in Nation::ALL {
            assert_eq!(who(nation, Game::Two, true), Guise::Two(nation));
            assert_eq!(who(nation, Game::Three, true).game(), Game::Three);
        }
        for nation in [Nation::Romans, Nation::Vikings] {
            assert_eq!(who(nation, Game::Four, true).game(), Game::Four);
        }
    }
}
