// SPDX-License-Identifier: GPL-3.0-or-later

//! The interface of a match on a phone, held across with both hands. It is the only one there; tablets
//! and computers have the panels of their game.
//!
//! The land fills the glass. Over it lie, small and half transparent: a strip with numbers and the
//! groups at the left, the small map below them, and four large buttons under the right thumb. They
//! open a window in the middle, one at a time. Whoever is selected has a card at the lower edge.
//!
//! This crate knows no game and no graphics card. A game says with a [`page::Page`] what there is,
//! and with a type of its own, the deed, what a button does; it gets the deeds back.
//!
//! | Module | |
//! |---|---|
//! | [`size`] | What a phone is, and how large things are on it: all in millimetres |
//! | [`page`] | What there is to see, without a word about places |
//! | [`arrange`] | Puts it on the glass: things to draw, and places to press |
//! | [`icon`] | The pictures on the buttons, as strokes |
//! | [`check`] | For tests: what must be true on every phone |
//! | [`hand`] | Fingers: pressing, holding, scrolling; what is left is for the land |
//!
//! ```
//! use wusel_phone::{hand::Phone, page::{Button, Page}, icon::Icon, size::Glass};
//! use wusel_ui::text::Fonts;
//!
//! #[derive(Clone, PartialEq)]
//! enum Deed { Build }
//!
//! let mut phone = Phone::default();
//! let page = Page { thumbs: vec![Button::new(Deed::Build, "Build", Icon::Build)], ..Page::default() };
//! phone.show(&page, Glass::new(2400.0, 1080.0, 15.5), &mut Fonts::default());
//! let (x, y) = phone.laid.spots[0].at.center();
//! assert!(phone.down(0, x, y, 0.0));
//! assert!(phone.up(0, x, y, 0.1) == [wusel_phone::hand::Out::Do(Deed::Build)]);
//! ```

pub mod arrange;
pub mod check;
pub mod hand;
pub mod icon;
pub mod page;
pub mod size;

#[cfg(test)]
mod tests;
