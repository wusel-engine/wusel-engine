// SPDX-License-Identifier: GPL-3.0-or-later

//! One key for other pictures while a match runs, and back: what it changes in which game, and
//! what the people read about it. (What is switched, and until when, is kept in
//! [`crate::options`].)

use crate::options::{self, Pictures, Shown};
use wusel_match::{GameId, files};

/// In Settlers II and III, which can have the pictures of Settlers IV. A line for the people
/// here; `None`: the option is off.
pub fn switch_lands() -> Option<String> {
    if !options::may_switch_pictures() {
        return None;
    }
    if files::folder(GameId::S4).is_none() {
        return Some(tr!("look-needs-four"));
    }
    Some(match options::switch_pictures(Pictures::Lands)? {
        Shown::Originals => tr!("look-now-original"),
        Shown::Others if Pictures::Lands.is_complete() => tr!("look-now-other", game = tr!("opt-look-s4").as_str()),
        Shown::Others => tr!("look-now-mixed"),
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
    Some(match options::switch_pictures(kind)? {
        Shown::Originals => tr!("look-now-original"),
        Shown::Others => name,
    })
}
