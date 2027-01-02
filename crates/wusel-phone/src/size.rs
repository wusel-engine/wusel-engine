// SPDX-License-Identifier: GPL-3.0-or-later

//! What a phone is, and its glass. Everything here is in millimetres until it is drawn: a finger has
//! the same size on every phone, however many dots there are.

use wusel_ui::geom::Sides;

/// The shorter side of a phone is shorter than this. (Android's own border to tablets, 600 dots of
/// 160 to the inch.)
pub const PHONE: f32 = 95.0;

/// A point of a letter's size.
pub const POINT: f32 = 25.4 / 72.0;
/// No text is smaller, in points.
pub const SMALLEST: f32 = 8.0;
/// No button is smaller, either way.
pub const FINGER: f32 = 7.0;

/// A glass of so many pixels, `density` of them in a millimetre (0: not known), is that of a phone.
pub fn is_phone((w, h): (u32, u32), density: f32) -> bool {
    density > 0.0 && (w.min(h) as f32) < PHONE * density
}

/// What the interface lies on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glass {
    pub w: f32,
    pub h: f32,
    /// Pixels in a millimetre.
    pub mm: f32,
    /// Where no button may be, in millimetres: round corners, the hole of a camera.
    pub rim: Sides,
    /// For somebody who uses the left thumb: everything is at the other side.
    pub left_handed: bool,
}

impl Glass {
    pub fn new(w: f32, h: f32, mm: f32) -> Glass {
        // (only the long ones have round corners and a hole in the glass)
        let side = if w > h * 1.9 { 4.5 } else { 1.5 };
        Glass { w, h, mm: mm.max(0.1), rim: Sides { left: side, top: 1.5, right: side, bottom: 1.5 }, left_handed: false }
    }

    /// A length in pixels.
    pub fn px(&self, mm: f32) -> f32 {
        (mm * self.mm).round()
    }

    /// The size of letters in pixels, never below [`SMALLEST`].
    pub fn letters(&self, points: f32) -> f32 {
        (points.max(SMALLEST) * POINT * self.mm).ceil()
    }
}
