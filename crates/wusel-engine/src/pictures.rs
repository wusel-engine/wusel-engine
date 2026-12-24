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

/// In a match with these games: Settlers I, II and III and Widelands can have the pictures of
/// others. A line for the people here; `None`: the option is off.
pub fn switch_lands(games: &[GameId]) -> Option<String> {
    if !options::may_switch_pictures() {
        return None;
    }
    // (in the order of the values from 1 on)
    let lenders = [GameId::S4, GameId::S3, GameId::S2];
    let (game, most, needs) = match () {
        _ if games.contains(&GameId::S1) => (Game::S1, 3, tr!("look-needs-any")),
        _ if games.contains(&GameId::S2) => (Game::S2, 2, tr!("look-needs-other")),
        _ if games.contains(&GameId::Wl) => (Game::Widelands, 3, tr!("look-needs-any")),
        _ => (Game::S3, 1, tr!("look-needs-four")),
    };
    let mut there: Vec<i32> = (1..=most).filter(|v| files::folder(lenders[*v as usize - 1]).is_some()).collect();
    if game == Game::Widelands {
        // (Settlers II is most like it)
        there.reverse();
    }
    if there.is_empty() {
        return Some(needs);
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
