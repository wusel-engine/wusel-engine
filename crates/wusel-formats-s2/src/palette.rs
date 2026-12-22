// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from libsiedler2 (https://github.com/Return-To-The-Roots/libsiedler2), commit 62d848dfcfc9
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Palettes (`.BBM`, `.ACT`, entries of archives) and palette animations.

use crate::{Result, invalid, reader::Reader};
use std::path::Path;

/// Bytes of 256 colours.
const SIZE: usize = 256 * 3;

/// First palette index of the player colours in pictures. Each picture uses
/// four shades from there, bright to dark.
pub const PLAYER_COLORS_START: u8 = 128;
/// The brightness of the four player shades, 0-255, to multiply a colour with.
pub const PLAYER_SHADES: [u8; 4] = [255, 232, 184, 156];
/// Colour ramps of four shades that the game's main palette (`PAL5.BBM`)
/// holds one after another from [`PLAYER_COLORS_START`] on: blue, yellow, red,
/// violet, black, green, orange, white.
pub const PLAYER_RAMPS: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    pub colors: [[u8; 3]; 256],
}

impl Palette {
    /// Reads 256 colours of three bytes.
    pub fn read(r: &mut Reader) -> Result<Self> {
        let mut colors = [[0; 3]; 256];
        for (c, b) in colors.iter_mut().zip(r.bytes(SIZE)?.chunks_exact(3)) {
            c.copy_from_slice(b);
        }
        Ok(Self { colors })
    }

    /// An `.ACT` file: only the colours.
    pub fn parse_act(data: &[u8]) -> Result<Self> {
        if data.len() != SIZE {
            return invalid(format!("ACT palette of {} bytes", data.len()));
        }
        Self::read(&mut Reader::new(data))
    }

    /// A `.BBM` file: an IFF picture file with only palettes in it.
    pub fn parse_bbm(data: &[u8]) -> Result<Vec<Self>> {
        let mut r = iff_pbm(data)?;
        let mut out = Vec::new();
        while r.remaining() > 0 {
            let (id, body) = r.iff_chunk()?;
            if &id == b"CMAP" {
                out.push(Self::parse_act(body)?);
            }
        }
        if out.is_empty() {
            return invalid("no palette in BBM file");
        }
        Ok(out)
    }

    /// The first palette of a `.BBM` file.
    pub fn open(path: &Path) -> Result<Self> {
        Ok(Self::parse_bbm(&crate::read_file(path)?)?.swap_remove(0))
    }

    /// One of the game's own player colours, see [`PLAYER_RAMPS`].
    pub fn player_ramp(&self, player: usize) -> [[u8; 3]; 4] {
        let start = PLAYER_COLORS_START as usize + player % PLAYER_RAMPS * 4;
        std::array::from_fn(|i| self.colors[start + i])
    }
}

/// The four player shades of any colour.
pub fn shades_of(color: [u8; 3]) -> [[u8; 3]; 4] {
    PLAYER_SHADES.map(|s| color.map(|c| (c as u32 * s as u32 / 255) as u8))
}

/// Checks the header of an IFF file with a "PBM " picture, returns its chunks.
pub(crate) fn iff_pbm(data: &[u8]) -> Result<Reader<'_>> {
    let mut r = Reader::new(data);
    if r.bytes(4)? != b"FORM" {
        return invalid("not an IFF file");
    }
    r.u32_be()?;
    if r.bytes(4)? != b"PBM " {
        return invalid("not an IFF PBM file");
    }
    Ok(r)
}

/// Rotation of a range of palette colours (water, lava).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaletteAnim {
    pub active: bool,
    /// Colours move to the next higher index.
    pub up: bool,
    /// Steps per second * 16384 / 60.
    pub rate: u16,
    pub first: u8,
    pub last: u8,
}

impl PaletteAnim {
    /// The content of a `CRNG` chunk.
    pub fn read(r: &mut Reader) -> Result<Self> {
        r.u16_be()?;
        let rate = r.u16_be()?;
        let flags = r.u16_be()?;
        Ok(Self {
            // as libsiedler2: a rate means active and upwards
            active: flags & 1 != 0 || rate != 0,
            up: flags & 2 != 0 || rate != 0,
            rate,
            first: r.u8()?,
            last: r.u8()?,
        })
    }

    /// Number of steps until the first palette comes back.
    pub fn steps(&self) -> usize {
        if self.active && self.first < self.last {
            (self.last - self.first) as usize + 1
        } else {
            1
        }
    }

    /// The palette after `step` steps.
    pub fn apply(&self, palette: &Palette, step: usize) -> Palette {
        let mut out = palette.clone();
        let n = self.steps();
        if n > 1 {
            let range = &mut out.colors[self.first as usize..=self.last as usize];
            if self.up {
                range.rotate_right(step % n);
            } else {
                range.rotate_left(step % n);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bbm_with_other_chunks() {
        let mut f = b"FORM\0\0\0\0PBM ABCD\0\0\0\x01x\0CMAP\0\0\x03\0".to_vec();
        f.extend((0..768).map(|i| (i / 3) as u8));
        let p = Palette::parse_bbm(&f).unwrap();
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].colors[77], [77; 3]);
        assert_eq!(p[0].player_ramp(1)[0], [132; 3]);
        for n in 0..f.len() {
            assert!(Palette::parse_bbm(&f[..n]).is_err(), "{n}");
        }
    }

    #[test]
    fn animation_rotates() {
        let r = [0, 0, 1, 0, 0, 0, 10, 12];
        let a = PaletteAnim::read(&mut Reader::new(&r)).unwrap();
        let p = Palette {
            colors: std::array::from_fn(|i| [i as u8; 3]),
        };
        assert!(a.active && a.up);
        assert_eq!(a.steps(), 3);
        let q = a.apply(&p, 1);
        assert_eq!([q.colors[10], q.colors[11], q.colors[12]], [[12; 3], [10; 3], [11; 3]]);
        assert_eq!(q.colors[13], [13; 3]);
        assert_eq!(a.apply(&p, 3), p);
        let down = PaletteAnim { up: false, ..a }.apply(&p, 1);
        assert_eq!(down.colors[10], [11; 3]);
    }

    #[test]
    fn shades() {
        assert_eq!(shades_of([255, 0, 100])[0], [255, 0, 100]);
        assert_eq!(shades_of([255, 0, 100])[3], [156, 0, 61]);
    }
}
