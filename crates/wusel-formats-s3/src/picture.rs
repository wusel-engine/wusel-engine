// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
// Copyright (c) 2015 - 2018
// The original is under the MIT License, see LICENSE-JSETTLERS.

//! Decoded pictures, and the run-length format all of them are stored in.
//!
//! A line is a list of runs. Each run starts with a 16-bit word: bits 0–7 are
//! the number of stored pixels, bits 8–14 the number of transparent pixels
//! before them, and bit 15 marks the last run of the line.

use crate::{Result, color::ColorFormat, color::x5, invalid, reader::Reader};

/// Largest picture accepted, in pixels. The game's own are far smaller; this
/// keeps a damaged header from asking for gigabytes.
pub const MAX_PIXELS: usize = 1 << 24;

/// Opacity of a shadow pixel.
pub const SHADOW_ALPHA: u8 = 136;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    /// Where the top-left corner goes, relative to the object's position on
    /// the screen (y grows downwards, so these are mostly negative).
    pub offset_x: i32,
    pub offset_y: i32,
    /// RGBA8, row by row; transparent pixels are all zero.
    pub rgba: Vec<u8>,
}

impl Picture {
    pub fn is_empty(&self) -> bool {
        self.rgba.is_empty()
    }

    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let i = (y as usize * self.width as usize + x as usize) * 4;
        self.rgba.get(i..i + 4)?.try_into().ok()
    }

    /// JSettlers' fingerprint of a picture, see [`crate::version`].
    pub fn hash(&self) -> i64 {
        crate::version::hash_values(
            self.rgba
                .as_chunks::<4>()
                .0
                .iter()
                .map(|p| i32::from_be_bytes([p[0], p[1], p[2], p[3]]) as i64),
        )
    }
}

/// A picture of the map with its separate layers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LayeredPicture {
    pub picture: Picture,
    /// Parts in the player's colour ("torso"): grey values (red = green =
    /// blue) to be multiplied by the colour. The normal picture lies above it.
    pub player: Option<Picture>,
    /// Black with [`SHADOW_ALPHA`]; the lowest layer.
    pub shadow: Option<Picture>,
}

impl LayeredPicture {
    /// All layers in one picture that is large enough for each of them.
    pub fn compose(&self, player_color: [u8; 3]) -> Picture {
        let layers = [
            self.shadow.as_ref(),
            self.player.as_ref(),
            Some(&self.picture),
        ];
        let used = || layers.into_iter().flatten().filter(|p| !p.is_empty());
        let Some(left) = used().map(|p| p.offset_x).min() else {
            return self.picture.clone();
        };
        let top = used().map(|p| p.offset_y).min().unwrap_or(0);
        let right = used()
            .map(|p| p.offset_x + p.width as i32)
            .max()
            .unwrap_or(left);
        let bottom = used()
            .map(|p| p.offset_y + p.height as i32)
            .max()
            .unwrap_or(top);
        let (width, height) = ((right - left) as usize, (bottom - top) as usize);
        let mut rgba = vec![0; width * height * 4];
        for (n, layer) in layers.into_iter().enumerate() {
            let Some(layer) = layer.filter(|p| !p.is_empty()) else {
                continue;
            };
            let x0 = (layer.offset_x - left) as usize;
            let y0 = (layer.offset_y - top) as usize;
            for (y, line) in layer
                .rgba
                .chunks_exact(layer.width as usize * 4)
                .enumerate()
            {
                for (x, p) in line
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| p[3] != 0)
                {
                    let at = ((y0 + y) * width + x0 + x) * 4;
                    rgba[at..at + 4].copy_from_slice(p);
                    if n == 1 {
                        for (c, tint) in rgba[at..at + 3].iter_mut().zip(player_color) {
                            *c = (*c as u32 * tint as u32 / 255) as u8;
                        }
                    }
                }
            }
        }
        Picture {
            width: width as u32,
            height: height as u32,
            offset_x: left,
            offset_y: top,
            rgba,
        }
    }
}

/// How a picture's header and pixels are stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Storage {
    /// Buildings, settlers, objects: header with offsets, 16-bit pixels.
    Settler(ColorFormat),
    /// Player-colour layer: one byte per pixel.
    Player,
    /// Shadow layer: no pixel data, only runs.
    Shadow,
    /// Ground textures.
    Landscape(ColorFormat),
    /// User interface pictures.
    Gui(ColorFormat),
}

/// Reads the picture at `pos`.
pub(crate) fn read(data: &[u8], pos: usize, storage: Storage) -> Result<Picture> {
    let mut r = Reader::at(data, pos);
    let displaced = matches!(
        storage,
        Storage::Settler(_) | Storage::Player | Storage::Shadow
    );
    if displaced {
        r.expect(&[12, 0, 0, 0])?;
    }
    let width = r.u16()? as usize;
    let height = r.u16()? as usize;
    let (mut offset_x, mut offset_y) = (0, 0);
    if displaced {
        offset_x = r.i16()? as i32;
        offset_y = r.i16()? as i32;
    } else if matches!(storage, Storage::Gui(_)) {
        r.bytes(4)?; // meaning unknown
    } else {
        r.bytes(2)?; // meaning unknown
    }
    if r.pos() % 2 == 1 {
        r.u8()?;
    }

    // every line takes at least one word
    if height * 2 > r.remaining() || width * height > MAX_PIXELS {
        return invalid(format!(
            "picture at offset {pos}: impossible size {width}x{height}"
        ));
    }
    let mut rgba = vec![0u8; width * height * 4];
    for y in 0..height {
        let line = &mut rgba[y * width * 4..(y + 1) * width * 4];
        let mut x = 0;
        loop {
            let run = r.u16()? as usize;
            let start = x + (run >> 8 & 0x7f);
            x = start + (run & 0xff);
            let Some(target) = line.get_mut(start * 4..x * 4) else {
                return invalid(format!(
                    "picture at offset {pos}: line {y} is wider than {width}"
                ));
            };
            for p in target.as_chunks_mut::<4>().0 {
                p.copy_from_slice(&match storage {
                    Storage::Settler(f) | Storage::Landscape(f) | Storage::Gui(f) => {
                        f.rgba(r.u16()?)
                    }
                    Storage::Player => {
                        let grey = x5(r.u8()? as u16);
                        [grey, grey, grey, 255]
                    }
                    Storage::Shadow => [0, 0, 0, SHADOW_ALPHA],
                });
            }
            if run & 0x8000 != 0 {
                break;
            }
        }
    }
    Ok(Picture {
        width: width as u32,
        height: height as u32,
        offset_x,
        offset_y,
        rgba,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const F: ColorFormat = ColorFormat::Rgb565;

    fn words(words: &[u16]) -> Vec<u8> {
        words.iter().flat_map(|w| w.to_le_bytes()).collect()
    }

    /// 3x2 at (-1, 5): line 1 = gap, red, gap (short line); line 2 = blue, gap, green.
    fn sample() -> Vec<u8> {
        words(&[
            12, 0, 3, 2, 0xffff, 5, 0x8101, 0xf800, 0x0001, 0x001f, 0x8101, 0x07e0,
        ])
    }

    #[test]
    fn runs() {
        let p = read(&sample(), 0, Storage::Settler(F)).unwrap();
        assert_eq!((p.width, p.height, p.offset_x, p.offset_y), (3, 2, -1, 5));
        assert_eq!(p.pixel(0, 0), Some([0; 4]));
        assert_eq!(p.pixel(1, 0), Some([255, 0, 0, 255]));
        assert_eq!(p.pixel(2, 0), Some([0; 4]));
        assert_eq!(p.pixel(0, 1), Some([0, 0, 255, 255]));
        assert_eq!(p.pixel(2, 1), Some([0, 255, 0, 255]));
        assert_eq!(p.pixel(3, 1), None);
    }

    #[test]
    fn other_storages() {
        let mut player = words(&[12, 0, 2, 1, 0, 0, 0x8002]);
        player.extend([31, 0xe0]); // only five bits count
        let p = read(&player, 0, Storage::Player).unwrap();
        assert_eq!(p.rgba, [255, 255, 255, 255, 0, 0, 0, 255]);

        let shadow = words(&[12, 0, 2, 1, 0, 0, 0x8101]);
        let p = read(&shadow, 0, Storage::Shadow).unwrap();
        assert_eq!(p.rgba, [0, 0, 0, 0, 0, 0, 0, SHADOW_ALPHA]);

        let gui = words(&[1, 1, 7, 7, 0x8001, 0xffff]);
        assert_eq!(read(&gui, 0, Storage::Gui(F)).unwrap().rgba, [255; 4]);
        let land = words(&[1, 1, 7, 0x8001, 0xffff]);
        assert_eq!(
            read(&land, 0, Storage::Landscape(F)).unwrap().rgba,
            [255; 4]
        );
    }

    #[test]
    fn odd_position_is_padded() {
        let mut data = vec![0xaa];
        data.extend(words(&[1, 1, 7]));
        data.push(0xbb);
        data.extend(words(&[0x8001, 0xffff]));
        assert_eq!(
            read(&data, 1, Storage::Landscape(F)).unwrap().rgba,
            [255; 4]
        );
    }

    #[test]
    fn damage_is_an_error() {
        let good = sample();
        for n in 0..good.len() {
            assert!(read(&good[..n], 0, Storage::Settler(F)).is_err(), "{n}");
        }
        assert!(read(&good, usize::MAX, Storage::Settler(F)).is_err());
        // wider than the picture
        assert!(read(&words(&[1, 1, 0, 0x8002, 0, 0]), 0, Storage::Landscape(F)).is_err());
        // far too large
        let mut huge = words(&[0xffff, 0xffff, 0]);
        huge.resize(200_000, 0);
        assert!(read(&huge, 0, Storage::Landscape(F)).is_err());
    }

    #[test]
    fn composing() {
        let dot = |x, y, c: [u8; 4]| Picture {
            width: 1,
            height: 1,
            offset_x: x,
            offset_y: y,
            rgba: c.to_vec(),
        };
        let p = LayeredPicture {
            picture: dot(0, 0, [1, 2, 3, 255]),
            player: Some(dot(1, 0, [255, 255, 255, 255])),
            shadow: Some(dot(-1, 1, [0, 0, 0, SHADOW_ALPHA])),
        };
        let c = p.compose([200, 100, 0]);
        assert_eq!((c.width, c.height, c.offset_x, c.offset_y), (3, 2, -1, 0));
        assert_eq!(c.pixel(1, 0), Some([1, 2, 3, 255]));
        assert_eq!(c.pixel(2, 0), Some([200, 100, 0, 255]));
        assert_eq!(c.pixel(0, 1), Some([0, 0, 0, SHADOW_ALPHA]));
        assert_eq!(
            LayeredPicture::default().compose([0; 3]),
            Picture::default()
        );
    }
}
