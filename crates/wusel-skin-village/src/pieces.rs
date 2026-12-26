// SPDX-License-Identifier: GPL-3.0-or-later
//! Pictures as the first page and the setup need them.

use wusel_ui::{draw::Pic, node::*};

/// A picture that fills its place.
pub fn full(pic: impl Into<Pic>) -> Node {
    picture(pic, 1.0, 1.0).fill()
}

/// All of a picture, never cut.
pub fn whole(pic: impl Into<Pic>, w: f32, h: f32) -> Node {
    let mut n = picture(pic, w, h);
    if let Kind::Picture { fit, .. } = &mut n.kind {
        *fit = Fit::Whole;
    }
    n
}
