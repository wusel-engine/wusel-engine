// SPDX-License-Identifier: GPL-3.0-or-later

//! Many small pictures in one file: a row for each direction, a column for each frame.

use crate::Pixels;
use crate::pack::File;
use std::sync::OnceLock;

/// One picture and the pixel (from its top left corner) that lies on the point of the thing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cut {
    pub pixels: Pixels,
    pub origin: [i32; 2],
}

impl Cut {
    /// Whether it has something at this place, counted from the point to the right and down.
    pub fn covers(&self, x: i32, y: i32) -> bool {
        let (x, y) = (x + self.origin[0], y + self.origin[1]);
        let inside = |v: i32, size: u32| (0..size as i32).contains(&v);
        inside(x, self.pixels.width)
            && inside(y, self.pixels.height)
            && self.pixels.rgba[(y as usize * self.pixels.width as usize + x as usize) * 4 + 3] > 0
    }
}

/// The layers of one frame, to be drawn in this order. An empty layer has no pixels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// Only its alpha counts.
    pub shadow: Cut,
    /// Grey, for [`crate::people::Tribe::dye`].
    pub player: Cut,
    pub body: Cut,
}

/// The pictures of one move, of one kind of pile, of one effect.
pub struct Sheet {
    file: File,
    cells: [u8; 2],
    origin: [i32; 2],
    sheet: OnceLock<Pixels>,
}

impl Sheet {
    pub(crate) const fn new(file: &'static [u8], cells: [u8; 2], origin: [i32; 2]) -> Self {
        Self::packed(File::Here(file), cells, origin)
    }

    pub(crate) const fn packed(file: File, cells: [u8; 2], origin: [i32; 2]) -> Self {
        Self { file, cells, origin, sheet: OnceLock::new() }
    }

    pub const fn rows(&self) -> usize {
        self.cells[0] as usize
    }

    pub const fn frames(&self) -> usize {
        self.cells[1] as usize
    }

    /// Takes a frame out of the sheet, which is decoded when it is first needed. Numbers beyond
    /// the last one start over.
    pub fn frame(&self, row: usize, frame: usize) -> Frame {
        Frame {
            shadow: self.cut(row, frame, |a| a > 0 && a < 254, false),
            player: self.cut(row, frame, |a| a == 254, true),
            body: self.cut(row, frame, |a| a == 255, true),
        }
    }

    /// The whole frame as it is, with everything that is half transparent.
    pub fn glow(&self, row: usize, frame: usize) -> Cut {
        self.cut(row, frame, |a| a > 0, false)
    }

    fn cut(&self, row: usize, frame: usize, wanted: fn(u8) -> bool, solid: bool) -> Cut {
        let sheet = self.file.once(&self.sheet);
        let (w, h) = (sheet.width as usize / self.frames(), sheet.height as usize / self.rows());
        let (x0, y0) = (frame % self.frames() * w, row % self.rows() * h);
        let pixel = |x: usize, y: usize| -> [u8; 4] {
            let i = ((y0 + y) * sheet.width as usize + x0 + x) * 4;
            [sheet.rgba[i], sheet.rgba[i + 1], sheet.rgba[i + 2], sheet.rgba[i + 3]]
        };
        let (mut left, mut top, mut right, mut bottom) = (w, h, 0, 0);
        for y in 0..h {
            for x in 0..w {
                if wanted(pixel(x, y)[3]) {
                    (left, top) = (left.min(x), top.min(y));
                    (right, bottom) = (right.max(x + 1), bottom.max(y + 1));
                }
            }
        }
        let mut out = Cut {
            pixels: Pixels {
                width: right.saturating_sub(left) as u32,
                height: bottom.saturating_sub(top) as u32,
                rgba: Vec::new(),
            },
            origin: [self.origin[0] - left as i32, self.origin[1] - top as i32],
        };
        for y in top..bottom {
            for x in left..right {
                let [r, g, b, a] = pixel(x, y);
                let a = if !wanted(a) { 0 } else if solid { 255 } else { a };
                out.pixels.rgba.extend(if a == 0 { [0; 4] } else { [r, g, b, a] });
            }
        }
        out
    }
}
