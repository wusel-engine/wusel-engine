// SPDX-License-Identifier: GPL-3.0-or-later

//! Whose rules are in force: those of a running match, or those a menu has chosen.

use crate::model::Economy;
use crate::{s2, s3, s4, wl};
use wusel_match::setup::{DARK_TRIBE, S2_NATIONS, S3_PEOPLES, Tribe, WL_TRIBES};
use wusel_match::{AllChanges, GameId, Match, Rulebook, changed_rules, options};
use wusel_s3::numbers::Numbers as S3Numbers;
use wusel_stats::Changes;

/// All tribes whose rules are there: those of every game, those it has adopted, and the Dark
/// Tribe.
pub fn tribes(book: &Rulebook) -> Vec<Tribe> {
    let there = |g: &GameId| match g {
        GameId::S4 => book.s4.is_some(),
        GameId::Wl => book.wl.is_some(),
        _ => true,
    };
    let games = GameId::ALL.into_iter().filter(there);
    let of = |game: GameId| {
        let dark = (game == GameId::S4).then_some(DARK_TRIBE);
        game.all_tribes().map(move |number| Tribe { game, number }).chain(dark)
    };
    games.flat_map(of).collect()
}

/// A tribe under the rules that a menu shows: its options and its changed numbers. `None`:
/// this tribe needs files that are not there.
pub fn economy(book: &Rulebook, values: &[(String, i32)], changes: &AllChanges, tribe: Tribe) -> Option<Economy> {
    let none = Changes::default();
    let changed = changes.get(&tribe.game).unwrap_or(&none);
    match tribe.game {
        GameId::S4 => s4::economy(&changed_rules(book.s4.as_ref()?, changed), tribe.number, options::s4(values).dark_full),
        GameId::S3 => {
            let mut options = Default::default();
            options::apply_s3(values, &mut options);
            let numbers = S3Numbers::new(&wusel_s3::mono::base(&options), changed.clone());
            Some(s3::economy(&numbers, &options, *S3_PEOPLES.get(usize::from(tribe.number))?))
        }
        GameId::S2 => {
            let mut settings = Default::default();
            options::apply_s2(values, &mut settings);
            let numbers = wusel_s2::numbers::Numbers::new(settings.options.pace, changed.clone());
            Some(s2::economy(&numbers, &settings.options, *S2_NATIONS.get(usize::from(tribe.number))?))
        }
        GameId::S1 => {
            let mut settings = Default::default();
            options::apply_s2(values, &mut settings);
            Some(s2::first_economy(&wusel_s2::numbers::Numbers::first(settings.options.first_pace, changed.clone()), &settings.options))
        }
        GameId::Wl => wl::economy(book.wl.as_ref()?, WL_TRIBES.get(usize::from(tribe.number))?),
    }
}

/// The same without any changes and options.
pub fn usual(book: &Rulebook, tribe: Tribe) -> Option<Economy> {
    economy(book, &[], &AllChanges::new(), tribe)
}

/// A tribe under the rules of a running match. `None`: its game does not take part.
pub fn in_match(m: &Match, tribe: Tribe) -> Option<Economy> {
    match tribe.game {
        GameId::S4 => s4::economy(m.s4()?.rules.as_ref()?, tribe.number, m.s4()?.any_dark_full()),
        GameId::S3 => {
            let state = m.s3()?;
            Some(s3::economy(state.numbers(), &state.options, *S3_PEOPLES.get(usize::from(tribe.number))?))
        }
        GameId::S1 | GameId::S2 => {
            let state = m.s2()?;
            let player = (0..state.players.len()).find(|&i| m.tribe(i as u8 + 1).game == tribe.game)?;
            let (numbers, options) = (state.book(player as u8), &state.settings.options);
            Some(match tribe.game {
                GameId::S1 => s2::first_economy(numbers, options),
                _ => s2::economy(numbers, options, *S2_NATIONS.get(usize::from(tribe.number))?),
            })
        }
        GameId::Wl => wl::economy(&m.wl()?.data, WL_TRIBES.get(usize::from(tribe.number))?),
    }
}

/// The tribes of a match: that of `player` first (counted from 1; 0: somebody who watches), then
/// the others in the order of the players.
pub fn tribes_in(m: &Match, player: u8) -> Vec<Tribe> {
    let others = (1..=m.players()).filter(|&p| m.plays(p));
    let mut all: Vec<Tribe> = Vec::new();
    for p in (player > 0).then_some(player).into_iter().chain(others) {
        let tribe = m.tribe(p);
        if !all.contains(&tribe) {
            all.push(tribe);
        }
    }
    all
}
