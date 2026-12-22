// SPDX-License-Identifier: GPL-3.0-or-later

//! Pictures of palette indexes, and drawing them over each other the way the
//! game does.

use crate::{
    Error, Result, invalid,
    palette::{DARK, Palette, SHADOW_ALPHA},
    reader::Reader,
};

/// Larger pictures than this are refused as damaged.
const MAX_PIXELS: usize = 1 << 20;
const HEADER: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Every pixel has a colour.
    Solid,
    /// Some pixels are transparent.
    Sprite,
    /// A shape to cut out of a texture ([`Picture::cut_out`]).
    Mask,
    /// A shape that darkens what it is drawn on.
    Shadow,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub kind: Kind,
    pub width: u16,
    pub height: u16,
    /// Place of the top left corner, seen from the point the picture is
    /// drawn at.
    pub x: i16,
    pub y: i16,
    /// Only in the pictures of settlers' arms: where the head goes, seen from
    /// the same point.
    pub head: (i8, i8),
    /// Palette indexes row by row, `None` where the picture is transparent.
    /// Masks and shadows have index 0 inside their shape.
    pub pixels: Vec<Option<u8>>,
}

/// A picture in true colours, 4 bytes RGBA per pixel, alpha not
/// premultiplied. `x`, `y` as in [`Picture`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
    pub rgba: Vec<u8>,
}

impl Picture {
    /// Reads an entry of the archive; it has to fill `data` exactly.
    pub fn parse(kind: Kind, data: &[u8]) -> Result<Self> {
        let mut r = Reader::new(data);
        let head = (r.i8()?, r.i8()?);
        let (width, height) = (r.u16()?, r.u16()?);
        let (x, y) = (r.i16()?, r.i16()?);
        let count = width as usize * height as usize;
        // two bytes describe at most 2 * 255 pixels
        if count > MAX_PIXELS.min((data.len() - HEADER) * 255) {
            return invalid(format!("picture of {width}x{height} pixels"));
        }
        let mut pixels = Vec::with_capacity(count);
        if kind == Kind::Solid {
            pixels.extend(r.bytes(count)?.iter().map(|&p| Some(p)));
        } else {
            // runs go on from one row to the next
            while r.remaining() > 0 {
                let (skip, fill) = (r.u8()? as usize, r.u8()? as usize);
                if pixels.len() + skip + fill > count {
                    return invalid("more pixels than the picture has");
                }
                pixels.resize(pixels.len() + skip, None);
                if kind == Kind::Sprite {
                    pixels.extend(r.bytes(fill)?.iter().map(|&p| Some(p)));
                } else {
                    pixels.resize(pixels.len() + fill, Some(0));
                }
            }
        }
        if pixels.len() != count || r.remaining() != 0 {
            return invalid("picture and its size do not fit together");
        }
        Ok(Self { kind, width, height, x, y, head, pixels })
    }

    /// A transparent picture to draw on. Its point 0,0 is the top left corner.
    pub fn empty(width: u16, height: u16) -> Result<Self> {
        let count = width as usize * height as usize;
        if count > MAX_PIXELS * 16 {
            return invalid(format!("picture of {width}x{height} pixels"));
        }
        Ok(Self {
            kind: Kind::Sprite,
            width,
            height,
            x: 0,
            y: 0,
            head: (0, 0),
            pixels: vec![None; count],
        })
    }

    fn index(&self, column: i32, row: i32) -> Option<usize> {
        let (width, height) = (self.width as i32, self.height as i32);
        let inside = (0..width).contains(&column) && (0..height).contains(&row);
        inside.then(|| (row * width + column) as usize)
    }

    /// The colour at a place counted from the top left corner, `None` if
    /// transparent or outside.
    pub fn pixel(&self, column: i32, row: i32) -> Option<u8> {
        self.pixels[self.index(column, row)?]
    }

    /// The picture with `base` added to every colour: settlers' bodies and
    /// letters in the wanted colour.
    pub fn recolored(&self, base: u8) -> Self {
        let mut out = self.clone();
        for p in out.pixels.iter_mut().flatten() {
            *p = p.wrapping_add(base);
        }
        out
    }

    /// The part of a texture inside this mask. The texture starts at the
    /// mask's top left corner and is repeated.
    pub fn cut_out(&self, texture: &Self) -> Result<Self> {
        if texture.width == 0 || texture.height == 0 {
            return Err(Error::Invalid("empty texture".into()));
        }
        let mut out = Self { kind: Kind::Sprite, ..self.clone() };
        for (i, p) in out.pixels.iter_mut().enumerate() {
            let column = i % self.width as usize % texture.width as usize;
            let row = i / self.width as usize % texture.height as usize;
            *p = p.and(texture.pixel(column as i32, row as i32));
        }
        Ok(out)
    }

    /// Draws another picture with its point at `x`, `y` of this one (counted
    /// from this one's top left corner). A shadow darkens what is there.
    pub fn draw(&mut self, top: &Self, x: i32, y: i32) {
        for (i, p) in top.pixels.iter().enumerate() {
            let Some(color) = *p else { continue };
            let column = x + top.x as i32 + (i % top.width as usize) as i32;
            let row = y + top.y as i32 + (i / top.width as usize) as i32;
            if let Some(at) = self.index(column, row) {
                let below = self.pixels[at];
                self.pixels[at] = match top.kind {
                    Kind::Shadow => below.map(|c| c | DARK),
                    _ => Some(color),
                };
            }
        }
    }

    /// Lays pictures over each other at the same point, each moved by a few
    /// pixels, in a picture just large enough for all.
    pub fn stack(parts: &[(&Self, i32, i32)]) -> Result<Self> {
        let left = parts.iter().map(|(p, x, _)| p.x as i32 + x).min().unwrap_or(0);
        let top = parts.iter().map(|(p, _, y)| p.y as i32 + y).min().unwrap_or(0);
        let right = parts.iter().map(|(p, x, _)| p.x as i32 + x + p.width as i32).max();
        let bottom = parts.iter().map(|(p, _, y)| p.y as i32 + y + p.height as i32).max();
        let too_large = |_| Error::Invalid("pictures too far apart".into());
        let mut out = Self::empty(
            u16::try_from(right.unwrap_or(0) - left).map_err(too_large)?,
            u16::try_from(bottom.unwrap_or(0) - top).map_err(too_large)?,
        )?;
        for (p, x, y) in parts {
            out.draw(p, x - left, y - top);
        }
        out.x = i16::try_from(left).map_err(too_large)?;
        out.y = i16::try_from(top).map_err(too_large)?;
        Ok(out)
    }

    /// True colours. Shadows and masks become black with [`SHADOW_ALPHA`].
    pub fn rgba(&self, palette: &Palette) -> Image {
        let color = |p: &Option<u8>| match (p, self.kind) {
            (None, _) => [0; 4],
            (Some(_), Kind::Shadow | Kind::Mask) => [0, 0, 0, SHADOW_ALPHA],
            (Some(p), _) => {
                let [r, g, b] = palette.colors[*p as usize];
                [r, g, b, 255]
            }
        };
        Image {
            width: self.width as u32,
            height: self.height as u32,
            x: self.x as i32,
            y: self.y as i32,
            rgba: self.pixels.iter().flat_map(color).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_header(width: u16, height: u16, data: &[u8]) -> Vec<u8> {
        let mut v = vec![1, 0xFF];
        v.extend(width.to_le_bytes());
        v.extend(height.to_le_bytes());
        v.extend([3, 0, 0xFE, 0xFF]);
        v.extend(data);
        v
    }

    /// Shortened data and every changed byte: errors, no panic.
    fn damage(kind: Kind, file: &[u8]) {
        for n in 0..file.len() {
            assert!(Picture::parse(kind, &file[..n]).is_err(), "{n}");
            for v in [0, 1, 0x7F, 0x80, 0xFF] {
                let mut f = file.to_vec();
                f[n] = v;
                let _ = Picture::parse(kind, &f);
            }
        }
        let longer = [file, &[0, 1]].concat();
        assert!(Picture::parse(kind, &longer).is_err());
    }

    #[test]
    fn solid() {
        let f = with_header(2, 2, &[1, 2, 3, 4]);
        let p = Picture::parse(Kind::Solid, &f).unwrap();
        assert_eq!((p.width, p.height, p.x, p.y, p.head), (2, 2, 3, -2, (1, -1)));
        assert_eq!(p.pixels, [Some(1), Some(2), Some(3), Some(4)]);
        damage(Kind::Solid, &f);
    }

    #[test]
    fn sprite_runs_cross_rows() {
        let f = with_header(3, 2, &[2, 2, 7, 8, 1, 1, 9]);
        let p = Picture::parse(Kind::Sprite, &f).unwrap();
        assert_eq!(p.pixels, [None, None, Some(7), Some(8), None, Some(9)]);
        assert_eq!((p.pixel(0, 1), p.pixel(1, 1), p.pixel(3, 0)), (Some(8), None, None));
        damage(Kind::Sprite, &f);
        assert_eq!(p.recolored(64).pixels[2..4], [Some(71), Some(72)]);
    }

    #[test]
    fn masks_and_shadows() {
        let f = with_header(3, 2, &[1, 3, 2, 0]);
        for kind in [Kind::Mask, Kind::Shadow] {
            let p = Picture::parse(kind, &f).unwrap();
            assert_eq!(p.pixels, [None, Some(0), Some(0), Some(0), None, None]);
            damage(kind, &f);
        }
    }

    #[test]
    fn absurd_sizes_are_refused() {
        let f = with_header(0xFFFF, 0xFFFF, &[0, 255]);
        for kind in [Kind::Solid, Kind::Sprite, Kind::Mask, Kind::Shadow] {
            assert!(Picture::parse(kind, &f).is_err());
        }
        assert!(Picture::empty(0xFFFF, 0xFFFF).is_err());
    }

    #[test]
    fn empty_picture() {
        let p = Picture::parse(Kind::Sprite, &with_header(0, 5, &[])).unwrap();
        assert!(p.pixels.is_empty());
        assert!(p.cut_out(&p).is_err());
        Picture::empty(2, 2).unwrap().draw(&p, 0, 0);
        assert!(Picture::stack(&[]).unwrap().pixels.is_empty());
    }

    #[test]
    fn drawing() {
        let mask = Picture::parse(Kind::Mask, &with_header(3, 2, &[1, 3, 2, 0])).unwrap();
        let texture = Picture::parse(Kind::Solid, &with_header(2, 1, &[5, 6])).unwrap();
        let cut = mask.cut_out(&texture).unwrap();
        assert_eq!(cut.pixels, [None, Some(6), Some(5), Some(5), None, None]);

        let mut canvas = Picture::empty(3, 1).unwrap();
        canvas.draw(&cut, -3, 2); // back to 0,0; the second row is outside
        assert_eq!(canvas.pixels, [None, Some(6), Some(5)]);
        let shadow = Picture { kind: Kind::Shadow, ..mask.clone() };
        canvas.draw(&shadow, -4, 2);
        assert_eq!(canvas.pixels, [None, Some(6 | DARK), Some(5)]);

        let both = Picture::stack(&[(&cut, 0, 0), (&texture, 2, -1)]).unwrap();
        assert_eq!((both.width, both.height, both.x, both.y), (4, 3, 3, -3));
        assert_eq!(both.pixel(3, 0), Some(6));
        let far = Picture { x: i16::MAX, ..cut.clone() };
        assert!(Picture::stack(&[(&far, 40_000, 0), (&cut, 0, 0)]).is_err());
    }

    #[test]
    fn true_colors() {
        let palette = Palette { colors: std::array::from_fn(|i| [i as u8; 3]) };
        let p = Picture::parse(Kind::Sprite, &with_header(2, 1, &[1, 1, 9])).unwrap();
        let i = p.rgba(&palette);
        assert_eq!((i.width, i.x, i.y), (2, 3, -2));
        assert_eq!(i.rgba, [0, 0, 0, 0, 9, 9, 9, 255]);
        let s = Picture { kind: Kind::Shadow, ..p }.rgba(&palette);
        assert_eq!(s.rgba[4..], [0, 0, 0, SHADOW_ALPHA]);
    }
}
