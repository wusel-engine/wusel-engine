// SPDX-License-Identifier: GPL-3.0-or-later

//! The pointers of the mouse, one family for all games. `art/pointers/pointers.py` draws them, each size
//! anew, and writes `pointers_table.rs`.
//!
//! ```
//! use wusel_drawings::pointers::{Sign, pointer};
//!
//! let sword = pointer(Sign::Attack, 150);
//! assert_eq!((sword.pixels.width, sword.percent), (60, 150));
//! assert_eq!(sword.point, (2, 2)); // its tip
//! ```

use crate::pointers_table::{POINTS, SHEETS};
use crate::{Pixels, decode};
use std::sync::OnceLock;

/// What a click does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sign {
    /// Nothing special: chooses.
    Arrow,
    /// The button is held, on what is below.
    Hand,
    /// Moves the land.
    Scroll,
    Attack,
    /// Places a building.
    Build,
    /// Goes there without a fight.
    Move,
    /// Walks to and fro.
    Patrol,
    /// The next one of several places to go to.
    Way,
    /// Chooses where a building works.
    Area,
    /// Of pioneers.
    Dig,
    Geologist,
    Gardener,
    Sabotage,
    Steal,
    Magic,
    /// Chooses where goods go.
    Trade,
    Cart,
    Ship,
    /// Goes into a building.
    Enter,
    Forbidden,
    /// Looks at a place.
    Look,
    /// The program is busy.
    Wait,
    /// The match stands still.
    Paused,
    /// Builds a road.
    Road,
}

impl Sign {
    pub const ALL: [Self; 24] = [
        Self::Arrow,
        Self::Hand,
        Self::Scroll,
        Self::Attack,
        Self::Build,
        Self::Move,
        Self::Patrol,
        Self::Way,
        Self::Area,
        Self::Dig,
        Self::Geologist,
        Self::Gardener,
        Self::Sabotage,
        Self::Steal,
        Self::Magic,
        Self::Trade,
        Self::Cart,
        Self::Ship,
        Self::Enter,
        Self::Forbidden,
        Self::Look,
        Self::Wait,
        Self::Paused,
        Self::Road,
    ];
}

/// How many pixels wide and high a pointer of the usual size is. Its arrow is about as large as that of a computer.
pub const USUAL: u32 = 40;

/// A picture of a pointer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drawn {
    pub pixels: Pixels,
    /// The pixel that clicks.
    pub point: (u32, u32),
    /// Its size.
    pub percent: u32,
}

/// The pointer in the size next to `percent` of the usual one: the smallest that is not smaller, or the largest there is.
pub fn pointer(sign: Sign, percent: u32) -> Drawn {
    let i = SHEETS.iter().position(|(size, _)| size * 100 >= USUAL * percent).unwrap_or(SHEETS.len() - 1);
    static ALL: [OnceLock<Option<Pixels>>; SHEETS.len()] = [const { OnceLock::new() }; SHEETS.len()];
    let size = SHEETS[i].0;
    let n = sign as u32;
    let mut pixels = Pixels { width: size, height: size, rgba: vec![0; (size * size * 4) as usize] };
    if let Some(all) = ALL[i].get_or_init(|| decode(SHEETS[i].1).ok()) {
        for (y, row) in pixels.rgba.chunks_exact_mut(size as usize * 4).enumerate() {
            let from = ((n / 5 * size) as usize + y) * all.width as usize + (n % 5 * size) as usize;
            row.copy_from_slice(&all.rgba[from * 4..][..size as usize * 4]);
        }
    }
    let [x, y] = POINTS[n as usize].map(|v| (v * size / USUAL / 100).min(size - 1));
    Drawn { pixels, point: (x, y), percent: size * 100 / USUAL }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every one is there in every size, and something is drawn where it points.
    #[test]
    fn all_of_them() {
        assert_eq!(POINTS.len(), Sign::ALL.len());
        for (n, sign) in Sign::ALL.into_iter().enumerate() {
            assert_eq!(sign as usize, n);
            for percent in [50, 100, 125, 150, 200, 300, 400, 900] {
                let p = pointer(sign, percent);
                assert!(p.percent >= percent.min(400), "{sign:?} {percent}");
                let seen = |x: u32, y: u32| p.pixels.rgba[((y * p.pixels.width + x) * 4 + 3) as usize] > 100;
                // (the four heads for moving the land leave their middle free)
                assert_eq!(seen(p.point.0, p.point.1), sign != Sign::Scroll, "{sign:?} {percent}: {:?}", p.point);
                // it is whole: nothing is cut off at the right and below
                let last = p.pixels.width - 1;
                assert!((0..=last).all(|i| !seen(last, i) && !seen(i, last)), "{sign:?} {percent} touches the edge");
            }
        }
    }

    /// The tip of an arrow is its first pixel: what is left of it or above is only the fine rim.
    #[test]
    fn tips() {
        for sign in [Sign::Arrow, Sign::Build, Sign::Steal, Sign::Attack, Sign::Dig] {
            for percent in [100, 200, 400] {
                let p = pointer(sign, percent);
                assert!(p.point.0 <= 2 * percent / 100 && p.point.1 <= 2 * percent / 100, "{sign:?}: {:?}", p.point);
            }
        }
    }
}
