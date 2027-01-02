// SPDX-License-Identifier: GPL-3.0-or-later

//! The wares of Widelands that The Settlers II does not have, in the manner of the latter: building materials, food, tools,
//! weapons, armour and clothes.
//!
//! `art/people/wares2.py` paints them, `pack_folk.py` there puts them into `folk/wares.png` and writes `wares_table.rs`.
//!
//! ```
//! use wusel_drawings::wares::{Place, Ware};
//!
//! let marble = Ware::of_widelands("marble").unwrap();
//! let there = marble.picture(Place::Flag);
//! assert!(there.pixels.width > 8 && there.pixels.width < marble.picture(Place::Window).pixels.width);
//! assert!(Ware::of_widelands("water").is_none()); // The Settlers II has it
//! ```

use crate::sheet::{Cut, Frame};
use crate::wares_table::{NAMES, WARES};

/// Where a ware is seen. The game has a picture of its own for each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Place {
    /// With a black line around it, at most 24 pixels wide and high. Its point is its middle.
    Window,
    /// As it lies at a flag; the same.
    Flag,
    /// In the basket of a pack animal or on a shoulder: only its upper part. Its point is the middle of its foot.
    Basket,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Ware(u8);

impl Ware {
    pub fn all() -> impl Iterator<Item = Self> {
        (0..NAMES.len() as u8).map(Self)
    }

    /// The ware of Widelands with this name, if it is drawn here.
    pub fn of_widelands(name: &str) -> Option<Self> {
        NAMES.binary_search(&name).ok().map(|n| Self(n as u8))
    }

    pub fn name(self) -> &'static str {
        NAMES[self.0 as usize]
    }

    /// From 0 on, for tables of pictures.
    pub fn number(self) -> usize {
        self.0 as usize
    }

    pub fn picture(self, place: Place) -> Cut {
        let mut cut = WARES.frame(self.0 as usize, place as usize).body;
        if place == Place::Basket {
            cut.origin[1] += 4;
        }
        cut
    }

    /// One piece that lies on the ground, in the manner of The Settlers IV: `art/buildings/glb4.py`.
    pub fn in_four(self) -> Frame {
        crate::four_table::WARES.frame(self.0 as usize, 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_in_order() {
        assert!(NAMES.windows(2).all(|w| w[0] < w[1]));
        assert!(Ware::all().all(|w| Ware::of_widelands(w.name()) == Some(w)));
        assert_eq!(WARES.rows(), NAMES.len());
    }

    #[test]
    fn all_are_there_for_the_settlers_iv() {
        assert_eq!(crate::four_table::WARES.rows(), NAMES.len());
        for ware in Ware::all().filter(|w| w.name() != "buckets") {
            let Frame { shadow, body, .. } = ware.in_four();
            let size = body.pixels.width.max(body.pixels.height);
            assert!((24..=52).contains(&size) && shadow.pixels.width > 0, "{}: {size}", ware.name());
        }
    }

    #[test]
    fn pictures_have_the_sizes_of_the_game() {
        for ware in Ware::all() {
            let size = |place| {
                let cut = ware.picture(place);
                (cut.pixels.width as i32, cut.pixels.height as i32, cut.origin)
            };
            let (w, h, [x, y]) = size(Place::Window);
            assert!((12..=24).contains(&w) && (12..=24).contains(&h), "{}: {w} x {h}", ware.name());
            assert!((w / 2 - x).abs() <= 1 && (h / 2 - y).abs() <= 1, "{}", ware.name());
            let (w, h, [x, y]) = size(Place::Flag);
            assert!((8..=20).contains(&w) && (6..=20).contains(&h), "{}: {w} x {h}", ware.name());
            assert!((w / 2 - x).abs() <= 1 && (h / 2 - y).abs() <= 1, "{}", ware.name());
            let (w, h, [x, y]) = size(Place::Basket);
            assert!((4..=13).contains(&w) && (3..=7).contains(&h), "{}: {w} x {h}", ware.name());
            assert!((w / 2 - x).abs() <= 1 && y == h, "{}: {x}, {y} of {w} x {h}", ware.name());
        }
    }
}
