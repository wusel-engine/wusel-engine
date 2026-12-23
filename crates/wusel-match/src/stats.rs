// SPDX-License-Identifier: GPL-3.0-or-later

//! Which numbers of a game people can change: what a menu shows, and what a
//! preset is checked against. What is changed goes into a match with
//! [`crate::setup::Setup::set_changes`].

use crate::{GameId, Rulebook};
pub use wusel_stats::{Changes, Report, Stat, Subject, Unit};

/// All numbers of a game with their original values. Those of Settlers IV come
/// from its files, the others bring theirs along. Empty: the files are missing,
/// or this version cannot play the game.
///
/// Those of Settlers II are the ones at the pace of the original.
///
/// [`Stat::tribe`] is the number of a [`crate::setup::Tribe`].
pub fn stats(game: GameId, book: &Rulebook) -> Vec<Stat> {
    match game {
        GameId::S1 => wusel_s2::numbers::first_stats(),
        GameId::Wl => Vec::new(),
        GameId::S2 => wusel_s2::numbers::stats(wusel_s2::settings::Pace::Original),
        GameId::S3 => wusel_s3::numbers::stats(),
        GameId::S4 => book.s4.as_ref().map_or(Vec::new(), |rules| wusel_game::numbers::stats(rules)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup::S3_PEOPLES;

    #[test]
    fn every_game_that_can_be_played_has_some() {
        let book = Rulebook::default();
        let count = |game| stats(game, &book).len();
        assert_eq!(count(GameId::S4), 0);
        assert!(count(GameId::S1) > 250);
        assert!(count(GameId::S2) > 400 && count(GameId::S3) > 400);
    }

    #[test]
    fn tribes_have_the_same_numbers() {
        for (i, people) in S3_PEOPLES.into_iter().enumerate() {
            assert_eq!(people.index(), i);
        }
        assert!(stats(GameId::S3, &Rulebook::default()).iter().any(|s| s.tribe == Some(3)));
    }
}
