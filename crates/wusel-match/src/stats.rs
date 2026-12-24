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
/// Those of Settlers I and II are the ones at the pace of the original.
///
/// [`Stat::tribe`] is the number of a [`crate::setup::Tribe`].
pub fn stats(game: GameId, book: &Rulebook) -> Vec<Stat> {
    match game {
        GameId::S1 => wusel_s2::numbers::first_stats(wusel_s2::settings::FirstPace::Original),
        GameId::Wl => Vec::new(),
        GameId::S2 => wusel_s2::numbers::stats(wusel_s2::settings::Pace::Original),
        GameId::S3 => wusel_s3::numbers::stats(),
        GameId::S4 => book.s4.as_ref().map_or(Vec::new(), |rules| wusel_game::numbers::stats(rules)),
    }
}

/// Options that give a game other usual numbers, each with those that differ. What
/// people change lies on top of them.
pub fn bases(game: GameId) -> Vec<(&'static str, Changes)> {
    use wusel_s3::{mono, state::Options};
    let none = Options::default();
    match game {
        GameId::S3 => vec![
            // (first, since the others have steps of their own)
            ("quick_steps", mono::base(&Options { quick_steps: true, ..none })),
            ("mono_economy", mono::base(&Options { mono_economy: true, ..none })),
            ("mono_military", mono::base(&Options { mono_military: true, ..none })),
            ("fast_trails", mono::base(&Options { fast_trails: true, ..none })),
        ],
        _ => Vec::new(),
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
    fn bases_belong_to_options() {
        for game in GameId::ALL {
            let stats = stats(game, &Rulebook::default());
            for (option, base) in bases(game) {
                assert!(wusel_options::find(option).is_some_and(|o| o.scope == wusel_options::Scope::Rule), "{option}");
                let report = base.report(&stats);
                assert_eq!(report, Report::default(), "{option}");
                assert!(stats.iter().any(|s| base.value(s) != s.original), "{option}");
            }
        }
    }

    #[test]
    fn tribes_have_the_same_numbers() {
        for (i, people) in S3_PEOPLES.into_iter().enumerate() {
            assert_eq!(people.index(), i);
        }
        assert!(stats(GameId::S3, &Rulebook::default()).iter().any(|s| s.tribe == Some(3)));
    }
}
