// SPDX-License-Identifier: GPL-3.0-or-later

//! One key for other pictures while a match runs, and back: what it changes in which game, and
//! what the people read about it. (What is switched, and until when, is kept in
//! [`crate::options`].)

use crate::options::{self, Game, Pictures, Shown, Stage};
use wusel_match::{GameId, files};

/// The name of a game among the values of the options for pictures.
fn name(value: i32) -> String {
    options::find("look_ground").map(|o| options::label(o, value)).unwrap_or_default()
}

/// Who can lend a whole land, in the order of the values from 1 on.
const LENDERS: [GameId; 3] = [GameId::S4, GameId::S3, GameId::S2];

/// Whose options count in a match with these games, how many of the [`LENDERS`] it takes pictures
/// from, and what is said if none of them is here.
fn borrower(games: &[GameId]) -> (Game, i32, &'static str) {
    match () {
        _ if games.contains(&GameId::S1) => (Game::S1, 3, "look-needs-any"),
        _ if games.contains(&GameId::S2) => (Game::S2, 2, "look-needs-other"),
        _ if games.contains(&GameId::Wl) => (Game::Widelands, 3, "look-needs-any"),
        _ => (Game::S3, 1, "look-needs-four"),
    }
}

/// What a match with these games is shown with if the player is at home in `own` and has the
/// others as guests: as much as possible is from `own`.
fn as_guests(own: GameId, games: &[GameId]) -> Option<(Pictures, Shown)> {
    if games.contains(&own) {
        return None;
    }
    if games == [GameId::S4] {
        return (own == GameId::S3).then_some((Pictures::Tribes, Shown::Others));
    }
    let value = LENDERS.iter().position(|g| *g == own)? as i32 + 1;
    (value <= borrower(games).1).then_some((Pictures::Lands, Shown::Game(value)))
}

/// A match with these games begins. `own`: the game the player is at home in, if others are its
/// guests.
pub fn begin(own: Option<GameId>, games: &[GameId]) {
    options::lend(own.and_then(|own| as_guests(own, games)));
}

/// In a match with these games: Settlers I, II and III and Widelands can have the pictures of
/// others. A line for the people here; `None`: the option is off.
pub fn switch_lands(games: &[GameId]) -> Option<String> {
    if !options::may_switch_pictures() {
        return None;
    }
    let (game, most, needs) = borrower(games);
    let mut there: Vec<i32> = (1..=most).filter(|v| files::folder(LENDERS[*v as usize - 1]).is_some()).collect();
    if game == Game::Widelands {
        // (Settlers II is most like it)
        there.reverse();
    }
    if there.is_empty() {
        return Some(tr!(needs));
    }
    let stage = Stage { kind: Pictures::Lands, game, there: &there };
    let shown = options::switch_pictures(stage)?;
    Some(match (shown, stage.whole_game()) {
        (Shown::Originals, _) => tr!("look-now-original"),
        (_, Some(value)) => tr!("look-now-other", game = name(value).as_str()),
        (Shown::Game(value), None) => tr!("look-now-peoples", game = name(value).as_str()),
        (Shown::Others, None) => tr!("look-now-mixed"),
    })
}

/// In Settlers IV: the HD graphics; whoever does not have them can have the tribes of
/// Settlers III.
pub fn switch_four() -> Option<String> {
    if !options::may_switch_pictures() {
        return None;
    }
    let (kind, name) = if crate::hd::folder().is_some() {
        (Pictures::Fine, tr!("look-now-hd"))
    } else if files::folder(GameId::S3).is_some() {
        (Pictures::Tribes, tr!("look-now-other", game = tr!("opt-look-s3").as_str()))
    } else {
        return Some(tr!("look-needs-files"));
    };
    Some(match options::switch_pictures(Stage { kind, game: Game::S4, there: &[] })? {
        Shown::Originals => tr!("look-now-original"),
        _ => name,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use GameId::*;

    #[test]
    fn guests_look_like_the_game_they_are_in() {
        let land = |value| Some((Pictures::Lands, Shown::Game(value)));
        assert_eq!(as_guests(S4, &[S3]), land(1));
        assert_eq!(as_guests(S3, &[S2]), land(2));
        assert_eq!(as_guests(S2, &[S1]), land(3));
        assert_eq!(as_guests(S2, &[Wl]), land(3));
        assert_eq!(as_guests(S3, &[S4]), Some((Pictures::Tribes, Shown::Others)));
        // these cannot lend what would be needed, and at home nothing changes
        assert_eq!([as_guests(S2, &[S3]), as_guests(S1, &[S2]), as_guests(Wl, &[S1]), as_guests(S2, &[S4])], [None; 4]);
        assert_eq!([as_guests(S4, &[S4]), as_guests(S3, &[S3, S4])], [None; 2]);
    }
}
