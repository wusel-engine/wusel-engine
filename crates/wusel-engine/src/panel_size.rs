// SPDX-License-Identifier: GPL-3.0-or-later

//! The option `panel_size`: everything that lies upon the land of Settlers IV (panel, windows,
//! texts, signs) is drawn larger or smaller, the land itself is not.
//!
//! The view then has fewer or more pixels of its own, as on a phone ([`upscale`]), and whatever
//! asks where the pointer is asks in those. Only the land is still made for those of the screen,
//! see `Scene::on_screen`.

use crate::upscale::{factor, game_size};
use std::sync::atomic::{AtomicU32, Ordering};

/// With the interface of a phone: the view is this many pixels high, whatever the option says. 0: there is another one.
static LINES: AtomicU32 = AtomicU32::new(0);

/// The view has so many lines from now on (0: as the option says).
pub fn set_lines(lines: u32) {
    LINES.store(lines, Ordering::Relaxed);
}

/// With less room than this the original's interface has none for all its pages and windows.
const ROOM: (f32, f32) = (800.0, 600.0);

/// How large it is in a view with so many of the game's pixels.
pub fn times(view: (u32, u32)) -> f32 {
    match LINES.load(Ordering::Relaxed) {
        0 => fitting(percent(), view),
        lines => view.1 as f32 / lines as f32,
    }
}

/// All that can be chosen among: what the option knows.
const ALL: [u32; 6] = [75, 100, 125, 150, 175, 200];

/// The sizes that differ here, and which of them it is now. `at`: how large everything would be with so many percent;
/// where two are the same the usual one stands for both, or the smaller one.
pub fn sizes(at: impl Fn(u32) -> u32) -> (Vec<u32>, usize) {
    let mut all: Vec<u32> = Vec::new();
    for p in [100].into_iter().chain(ALL.into_iter().filter(|p| *p != 100)) {
        if !all.iter().any(|x| at(*x) == at(p)) {
            all.push(p);
        }
    }
    all.sort_by_key(|p| (at(*p), *p));
    let now = at(percent());
    let n = all.iter().position(|p| at(*p) == now).unwrap_or(0);
    (all, n)
}

/// In Settlers IV, in a view of this size on the screen: see [`sizes`].
pub fn of_four((w, h): (u32, u32), percent: u32) -> u32 {
    (fitting(percent, game_size((w, h), factor(h))) * 100.0).round() as u32
}

/// The player wants this from now on.
pub fn choose(percent: u32) {
    crate::options::choose([("panel_size", percent as i32)]);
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
    #[test]
    fn only_sizes_that_differ() {
        // (nobody has chosen another one here)
        let four = |view: (u32, u32)| sizes(|p| of_four(view, p));
        assert_eq!(four((1920, 1080)), (vec![75, 100, 125, 150, 175, 200], 1));
        assert_eq!(four((800, 600)).0, [75, 100]);
        // whole steps, as in Settlers II
        assert_eq!(sizes(|p| (2 * p + 50) / 100), (vec![100, 125, 175], 0));
        // the panel of Settlers III fills the height: it only gets smaller
        assert_eq!(sizes(|p| 960 * p.min(100) / 100), (vec![75, 100], 1));
        assert_eq!(sizes(|_| 1), (vec![100], 0));
    }
}
