// SPDX-License-Identifier: GPL-3.0-or-later

//! The option `panel_size`: everything that lies upon the land of Settlers IV (panel, windows,
//! texts, signs) is drawn larger or smaller, the land itself is not.
//!
//! The view then has fewer or more pixels of its own, as on a phone ([`upscale`]), and whatever
//! asks where the pointer is asks in those. Only the land is still made for those of the screen,
//! see `Scene::on_screen`.

use crate::upscale::{factor, game_size};

/// With less room than this the original's interface has none for all its pages and windows.
const ROOM: (f32, f32) = (800.0, 600.0);

/// How large it is in a view with so many of the game's pixels.
pub fn times(view: (u32, u32)) -> f32 {
    fitting(percent(), view)
}

/// What the player wants.
pub fn percent() -> u32 {
    match crate::options::value("panel_size") {
        0 => 100,
        v => v.clamp(75, 200) as u32,
    }
}

fn fitting(percent: u32, (w, h): (u32, u32)) -> f32 {
    let wanted = percent as f32 / 100.0;
    let room = (w as f32 / ROOM.0).min(h as f32 / ROOM.1).max(1.0);
    wanted.min(room)
}

/// Pixels of the screen for one of the interface, in a view of this size there.
pub fn scale_of((w, h): (u32, u32)) -> f32 {
    let f = factor(h);
    f * times(game_size((w, h), f))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_large_as_there_is_room_for() {
        for (wanted, view, is) in [
            (100, (1920, 1080), 1.0),
            (75, (1920, 1080), 0.75),
            (75, (800, 600), 0.75),
            (150, (1920, 1080), 1.5),
            (200, (1920, 1080), 1.8),
            (200, (3840, 2160), 2.0),
            (200, (1000, 2160), 1.25),
            // (a small window has nothing to give away)
            (200, (640, 480), 1.0),
        ] {
            assert_eq!(fitting(wanted, view), is, "{wanted} % in {view:?}");
        }
    }
}
