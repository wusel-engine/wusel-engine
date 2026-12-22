// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from libsiedler2 (https://github.com/Return-To-The-Roots/libsiedler2), commit 62d848dfcfc9
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The picture type and the four bitmap encodings of the archives.

use crate::{
    Error, Result, invalid,
    palette::{PLAYER_COLORS_START, Palette, shades_of},
    reader::Reader,
};

/// Palette index that archive pictures treat as transparent.
pub const TRANSPARENT: u8 = 254;
/// Value of [`Picture::player`] where a pixel has no player colour.
pub const NO_PLAYER: u8 = 255;
/// Opacity of shadows in [`Picture::rgba`].
pub const SHADOW_ALPHA: u8 = 0x40;
/// Larger pictures than this are refused as damaged.
const MAX_PIXELS: usize = 1 << 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Uncompressed: textures, backgrounds, window parts.
    Raw,
    /// Run-length encoded with transparency.
    Rle,
    /// With pixels in the player's colour.
    Player,
    /// Only a shape: pixels are 0 (shadow) or transparent.
    Shadow,
}

/// A picture of palette indexes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub kind: Kind,
    pub width: u16,
    pub height: u16,
    /// The point inside the picture (from its top left corner) that lies on
    /// the drawing position: draw at `x - origin_x`, `y - origin_y`.
    pub origin_x: i16,
    pub origin_y: i16,
    /// Palette indexes, row by row.
    pub pixels: Vec<u8>,
    /// The palette index that means "no pixel".
    pub transparent: Option<u8>,
    /// Shade 0-3 (bright to dark) of the player colour, [`NO_PLAYER`]
    /// elsewhere. `pixels` holds 128 + shade at these places.
    pub player: Option<Vec<u8>>,
}

/// A decoded picture, 4 bytes RGBA per pixel, alpha not premultiplied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub origin_x: i32,
    pub origin_y: i32,
    pub rgba: Vec<u8>,
}

/// Number of pixels, or an error if `limit` (the most pixels the packed data
/// could describe) or the general maximum is exceeded.
fn pixel_count(width: u16, height: u16, limit: usize) -> Result<usize> {
    let n = width as usize * height as usize;
    if n > MAX_PIXELS.min(limit) {
        return invalid(format!("picture of {width}x{height} pixels"));
    }
    Ok(n)
}

struct Header {
    origin_x: i16,
    origin_y: i16,
    width: u16,
    height: u16,
    len: usize,
}

/// The header that all pictures except raw ones share.
fn header(r: &mut Reader) -> Result<Header> {
    let (origin_x, origin_y) = (r.i16()?, r.i16()?);
    let zero = r.u32()?;
    let (width, height) = (r.u16()?, r.u16()?);
    let one = r.u16()?;
    if zero != 0 || one != 1 {
        return invalid("bad picture header");
    }
    Ok(Header {
        origin_x,
        origin_y,
        width,
        height,
        len: r.u32()? as usize,
    })
}

impl Picture {
    pub fn new(kind: Kind, width: u16, height: u16, pixels: Vec<u8>) -> Self {
        Self {
            kind,
            width,
            height,
            origin_x: 0,
            origin_y: 0,
            pixels,
            transparent: Some(TRANSPARENT),
            player: None,
        }
    }

    /// Entry type 14.
    pub fn read_raw(r: &mut Reader) -> Result<Self> {
        if r.u16()? != 1 {
            return invalid("bad raw picture header");
        }
        let len = r.u32()? as usize;
        let pixels = r.bytes(len)?.to_vec();
        let (origin_x, origin_y) = (r.i16()?, r.i16()?);
        let (width, height) = (r.u16()?, r.u16()?);
        r.bytes(8)?;
        if width as usize * height as usize != len {
            return invalid(format!("raw picture {width}x{height} with {len} bytes"));
        }
        Ok(Self {
            origin_x,
            origin_y,
            ..Self::new(Kind::Raw, width, height, pixels)
        })
    }

    /// Entry type 2.
    pub fn read_rle(r: &mut Reader) -> Result<Self> {
        Self::read_runs(r, Kind::Rle)
    }

    /// Entry type 7.
    pub fn read_shadow(r: &mut Reader) -> Result<Self> {
        Self::read_runs(r, Kind::Shadow)
    }

    /// Rows of (number of pixels, pixels unless a shadow, number of
    /// transparent pixels), each ending with 0xFF, and one more 0xFF.
    fn read_runs(r: &mut Reader, kind: Kind) -> Result<Self> {
        let h = header(r)?;
        let data = r.bytes(h.len)?;
        let n = pixel_count(h.width, h.height, h.len.saturating_mul(255))?;
        let mut pixels = vec![TRANSPARENT; n];
        if h.len > 0 && n > 0 {
            let width = h.width as usize;
            // the table of row offsets is not needed
            let mut d = Reader::at(data, h.height as usize * 2);
            for row in pixels.chunks_exact_mut(width) {
                let mut x = 0;
                while x < width {
                    let count = d.u8()? as usize;
                    let run = row
                        .get_mut(x..x + count)
                        .ok_or_else(|| Error::Invalid("picture row too long".into()))?;
                    if kind == Kind::Shadow {
                        run.fill(0);
                    } else {
                        run.copy_from_slice(d.bytes(count)?);
                    }
                    x += count + d.u8()? as usize;
                }
                if d.u8()? != 0xFF {
                    return invalid("picture row without end mark");
                }
            }
            if d.u8()? != 0xFF || d.remaining() != 0 {
                return invalid("picture data without end mark");
            }
        }
        Ok(Self {
            origin_x: h.origin_x,
            origin_y: h.origin_y,
            ..Self::new(kind, h.width, h.height, pixels)
        })
    }

    /// Entry type 4.
    pub fn read_player(r: &mut Reader) -> Result<Self> {
        let h = header(r)?;
        let data = r.bytes(h.len)?;
        let starts = Reader::new(data).u16s(h.height as usize)?;
        let p = Self::decode_player(h.width, data, &starts)?;
        Ok(Self {
            origin_x: h.origin_x,
            origin_y: h.origin_y,
            ..p
        })
    }

    /// Decodes a picture with player colours whose rows begin at `starts`.
    pub(crate) fn decode_player(width: u16, data: &[u8], starts: &[u16]) -> Result<Self> {
        let height = u16::try_from(starts.len())
            .map_err(|_| Error::Invalid("picture too high".into()))?;
        let per_row = data.len().saturating_mul(63);
        let n = pixel_count(width, height, per_row.saturating_mul(starts.len()))?;
        if width as usize > per_row && n > 0 {
            return invalid("picture without data");
        }
        let width_px = width as usize;
        let mut pixels = vec![TRANSPARENT; n];
        let mut player = vec![NO_PLAYER; n];
        if n > 0 {
            let rows = pixels
                .chunks_exact_mut(width_px)
                .zip(player.chunks_exact_mut(width_px));
            for ((row, player_row), &start) in rows.zip(starts) {
                let mut d = Reader::at(data, start as usize);
                let mut x = 0;
                while x < width_px {
                    let code = d.u8()?;
                    let count = (code & 0x3F) as usize;
                    let end = x + count;
                    if code >= 0x40 && end > width_px {
                        return invalid("picture row too long");
                    }
                    match code >> 6 {
                        0 => {}
                        1 => row[x..end].copy_from_slice(d.bytes(count)?),
                        2 => {
                            let shade = d.u8()?;
                            player_row[x..end].fill(shade);
                            row[x..end].fill(shade.wrapping_add(PLAYER_COLORS_START));
                        }
                        _ => row[x..end].fill(d.u8()?),
                    }
                    x = end;
                }
            }
        }
        Ok(Self {
            player: Some(player),
            ..Self::new(Kind::Player, width, height, pixels)
        })
    }

    /// The palette index at a place, `None` if transparent or outside.
    pub fn pixel(&self, x: u16, y: u16) -> Option<u8> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let p = *self
            .pixels
            .get(y as usize * self.width as usize + x as usize)?;
        (Some(p) != self.transparent).then_some(p)
    }

    /// A part of the picture, clipped to it; the origin becomes 0,0.
    pub fn crop(&self, x: u16, y: u16, width: u16, height: u16) -> Self {
        let (x, y) = (x.min(self.width), y.min(self.height));
        let (w, h) = (width.min(self.width - x), height.min(self.height - y));
        let cut = |src: &[u8]| -> Vec<u8> {
            (y..y + h)
                .flat_map(|row| {
                    let start = row as usize * self.width as usize + x as usize;
                    src[start..start + w as usize].iter().copied()
                })
                .collect()
        };
        Self {
            origin_x: 0,
            origin_y: 0,
            transparent: self.transparent,
            player: self.player.as_deref().map(cut),
            ..Self::new(self.kind, w, h, cut(&self.pixels))
        }
    }

    /// Draws `top` over this picture, both origins on the same point and `top`
    /// moved by `dx`, `dy`. The result is as large as both need.
    pub fn with_overlay(&self, top: &Self, dx: i16, dy: i16) -> Self {
        let place = |p: &Self, dx: i16, dy: i16| {
            let (x, y) = (dx as i32 - p.origin_x as i32, dy as i32 - p.origin_y as i32);
            (x, y, x + p.width as i32, y + p.height as i32)
        };
        let (a, b) = (place(self, 0, 0), place(top, dx, dy));
        let (left, up) = (a.0.min(b.0), a.1.min(b.1));
        let width = (a.2.max(b.2) - left).min(u16::MAX as i32) as usize;
        let height = (a.3.max(b.3) - up).min(u16::MAX as i32) as usize;
        if width * height > MAX_PIXELS {
            return self.clone();
        }
        let mut out = Self {
            origin_x: (-left).clamp(i16::MIN as i32, i16::MAX as i32) as i16,
            origin_y: (-up).clamp(i16::MIN as i32, i16::MAX as i32) as i16,
            ..Self::new(
                self.kind,
                width as u16,
                height as u16,
                vec![TRANSPARENT; width * height],
            )
        };
        let mut player = vec![NO_PLAYER; width * height];
        for (p, at) in [(self, a), (top, b)] {
            for y in 0..p.height {
                for x in 0..p.width {
                    let Some(color) = p.pixel(x, y) else { continue };
                    let ox = (at.0 - left) as usize + x as usize;
                    let oy = (at.1 - up) as usize + y as usize;
                    if ox < width && oy < height {
                        let o = oy * width + ox;
                        out.pixels[o] = color;
                        let i = y as usize * p.width as usize + x as usize;
                        player[o] = p.player.as_ref().map_or(NO_PLAYER, |l| l[i]);
                    }
                }
            }
        }
        out.player = (self.player.is_some() || top.player.is_some()).then_some(player);
        out
    }

    fn image(&self, color: impl Fn(usize, u8) -> [u8; 4]) -> Image {
        let rgba = self.pixels.iter().enumerate();
        Image {
            width: self.width as u32,
            height: self.height as u32,
            origin_x: self.origin_x as i32,
            origin_y: self.origin_y as i32,
            rgba: rgba.flat_map(|(i, &p)| color(i, p)).collect(),
        }
    }

    fn shade_at(&self, i: usize) -> Option<usize> {
        let s = *self.player.as_ref()?.get(i)?;
        (s != NO_PLAYER).then_some(s as usize)
    }

    /// All colours from the palette (players: blue in the game's palettes).
    /// Shadows become black with [`SHADOW_ALPHA`].
    pub fn rgba(&self, palette: &Palette) -> Image {
        self.image(|_, p| {
            if Some(p) == self.transparent {
                return [0; 4];
            }
            if self.kind == Kind::Shadow {
                return [0, 0, 0, SHADOW_ALPHA];
            }
            let [r, g, b] = palette.colors[p as usize];
            [r, g, b, 255]
        })
    }

    /// Like [`Self::rgba`] with the given shades as the player's colour, from
    /// [`Palette::player_ramp`] or [`shades_of`].
    pub fn rgba_player(&self, palette: &Palette, ramp: [[u8; 3]; 4]) -> Image {
        let normal = self.rgba(palette);
        if self.player.is_none() {
            return normal;
        }
        self.image(|i, _| {
            if let Some(&[r, g, b]) = self.shade_at(i).and_then(|s| ramp.get(s)) {
                return [r, g, b, 255];
            }
            let o = i * 4;
            [normal.rgba[o], normal.rgba[o + 1], normal.rgba[o + 2], normal.rgba[o + 3]]
        })
    }

    /// Only the player layer in shades of grey, to be multiplied with the
    /// player's colour while drawing over [`Self::rgba`].
    pub fn rgba_player_layer(&self) -> Option<Image> {
        self.player.as_ref()?;
        let grey = shades_of([255; 3]);
        Some(self.image(|i, _| match self.shade_at(i).and_then(|s| grey.get(s)) {
            Some(&[r, g, b]) => [r, g, b, 255],
            None => [0; 4],
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_header(data: &[u8], w: u16, h: u16) -> Vec<u8> {
        let mut v = vec![3, 0, 0xFE, 0xFF, 0, 0, 0, 0];
        v.extend(w.to_le_bytes());
        v.extend(h.to_le_bytes());
        v.extend([1, 0]);
        v.extend((data.len() as u32).to_le_bytes());
        v.extend(data);
        v
    }

    /// Every shortened file and every changed byte: no panic.
    fn damage(file: &[u8], read: fn(&mut Reader) -> Result<Picture>) {
        for n in 0..file.len() {
            assert!(read(&mut Reader::new(&file[..n])).is_err(), "{n}");
            for v in [0, 1, 0x7F, 0x80, 0xFF] {
                let mut f = file.to_vec();
                f[n] = v;
                let _ = read(&mut Reader::new(&f));
            }
        }
    }

    fn palette() -> Palette {
        Palette {
            colors: std::array::from_fn(|i| [i as u8; 3]),
        }
    }

    #[test]
    fn rle() {
        let t = TRANSPARENT;
        let d = [4, 0, 10, 0, 2, 7, 8, 1, 0xFF, 0, 1, 1, 9, 1, 0xFF, 0xFF];
        let f = with_header(&d, 3, 2);
        let p = Picture::read_rle(&mut Reader::new(&f)).unwrap();
        assert_eq!((p.width, p.height, p.origin_x, p.origin_y), (3, 2, 3, -2));
        assert_eq!(p.pixels, [7, 8, t, t, 9, t]);
        assert_eq!((p.pixel(1, 0), p.pixel(2, 0), p.pixel(3, 0)), (Some(8), None, None));
        let i = p.rgba(&palette());
        assert_eq!(i.rgba[..12], [7, 7, 7, 255, 8, 8, 8, 255, 0, 0, 0, 0]);
        damage(&f, Picture::read_rle);
        let c = p.crop(1, 1, 9, 9);
        assert_eq!((c.width, c.height, c.pixels), (2, 1, vec![9, t]));
        assert_eq!(p.crop(9, 9, 1, 1).pixels.len(), 0);
    }

    #[test]
    fn shadow() {
        let d = [2, 0, 1, 1, 1, 0, 0xFF, 0xFF];
        let f = with_header(&d, 3, 1);
        let p = Picture::read_shadow(&mut Reader::new(&f)).unwrap();
        assert_eq!(p.pixels, [0, TRANSPARENT, 0]);
        assert_eq!(p.rgba(&palette()).rgba[..8], [0, 0, 0, SHADOW_ALPHA, 0, 0, 0, 0]);
        damage(&f, Picture::read_shadow);
    }

    #[test]
    fn player() {
        // one transparent, two single colours, one player shade 2, two of 30
        let d = [2, 0, 0x01, 0x42, 10, 20, 0x81, 2, 0xC2, 30];
        let f = with_header(&d, 6, 1);
        let p = Picture::read_player(&mut Reader::new(&f)).unwrap();
        assert_eq!(p.pixels, [TRANSPARENT, 10, 20, 130, 30, 30]);
        assert_eq!(p.player.as_ref().unwrap()[..], [255, 255, 255, 2, 255, 255]);
        let ramp = [[1; 3], [2; 3], [3, 4, 5], [6; 3]];
        let i = p.rgba_player(&palette(), ramp);
        assert_eq!(i.rgba[8..20], [20, 20, 20, 255, 3, 4, 5, 255, 30, 30, 30, 255]);
        let l = p.rgba_player_layer().unwrap();
        assert_eq!(l.rgba[8..16], [0, 0, 0, 0, 184, 184, 184, 255]);
        damage(&f, Picture::read_player);
    }

    #[test]
    fn raw() {
        let f = [1, 0, 2, 0, 0, 0, 5, 6, 1, 0, 2, 0, 2, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let p = Picture::read_raw(&mut Reader::new(&f)).unwrap();
        assert_eq!((p.width, p.height, p.origin_x, p.origin_y), (2, 1, 1, 2));
        assert_eq!(p.pixels, [5, 6]);
        damage(&f, Picture::read_raw);
    }

    #[test]
    fn absurd_sizes_are_refused() {
        let f = with_header(&[], 0xFFFF, 0xFFFF);
        assert!(Picture::read_rle(&mut Reader::new(&f)).is_err());
        assert!(Picture::read_player(&mut Reader::new(&f)).is_err());
    }
}
