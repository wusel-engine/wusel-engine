// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from libsiedler2 (https://github.com/Return-To-The-Roots/libsiedler2), commit 62d848dfcfc9
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! `.LBM` pictures: backgrounds and the terrain textures with their palette
//! and palette animations.

use crate::{
    Error, Palette, Picture, Result, invalid,
    palette::{PaletteAnim, iff_pbm},
    picture::Kind,
    reader::Reader,
};
use std::path::Path;

#[derive(Debug, Clone)]
pub struct Lbm {
    pub picture: Picture,
    pub palette: Palette,
    /// In the order of the file. libsiedler2 and the terrain tables count
    /// from 1, see [`Self::animation`].
    pub animations: Vec<PaletteAnim>,
}

impl Lbm {
    pub fn open(path: &Path) -> Result<Self> {
        Self::parse(&crate::read_file(path)?)
    }

    pub fn parse(data: &[u8]) -> Result<Self> {
        let mut r = iff_pbm(data)?;
        let mut size = None;
        let mut palette = None;
        let mut pixels = None;
        let mut animations = Vec::new();
        while r.remaining() > 0 {
            let (id, body) = r.iff_chunk()?;
            let mut b = Reader::new(body);
            match &id {
                b"BMHD" => {
                    let (width, height) = (b.u16_be()?, b.u16_be()?);
                    b.bytes(4)?;
                    let (planes, mask, packed) = (b.u8()?, b.u8()?, b.u8()?);
                    b.u8()?;
                    let transparent = b.u16_be()?;
                    if planes != 8 || !matches!(mask, 0 | 2) || packed > 1 {
                        return invalid("unsupported kind of LBM picture");
                    }
                    let transparent = if mask == 2 {
                        u8::try_from(transparent).unwrap_or(0)
                    } else {
                        0
                    };
                    size = Some((width, height, transparent, packed == 1));
                }
                b"CMAP" => palette = Some(Palette::parse_act(body)?),
                b"CRNG" => animations.push(PaletteAnim::read(&mut b)?),
                b"BODY" => {
                    let Some((width, height, _, packed)) = size else {
                        return invalid("LBM picture without header");
                    };
                    let n = width as usize * height as usize;
                    pixels = Some(if packed {
                        unpack(&mut b, n)?
                    } else if body.len() == n {
                        body.to_vec()
                    } else {
                        return invalid("LBM picture data of wrong size");
                    });
                }
                _ => {}
            }
        }
        let missing = || Error::Invalid("incomplete LBM file".into());
        let (width, height, transparent, _) = size.ok_or_else(missing)?;
        Ok(Self {
            picture: Picture {
                transparent: Some(transparent),
                ..Picture::new(Kind::Raw, width, height, pixels.ok_or_else(missing)?)
            },
            palette: palette.ok_or_else(missing)?,
            animations,
        })
    }

    /// An animation by the number that [`crate::terrain::Terrain`] uses.
    pub fn animation(&self, number: usize) -> Option<&PaletteAnim> {
        self.animations.get(number.checked_sub(1)?)
    }
}

/// ByteRun1 compression.
fn unpack(r: &mut Reader, n: usize) -> Result<Vec<u8>> {
    if n > r.remaining().saturating_mul(129) {
        return invalid("LBM picture data too short");
    }
    let mut out = Vec::with_capacity(n);
    while out.len() < n {
        let code = r.u8()? as i8;
        if code >= 0 {
            out.extend(r.bytes(code as usize + 1)?);
        } else {
            let count = 1 + code.unsigned_abs() as usize;
            out.resize(out.len() + count, r.u8()?);
        }
    }
    if out.len() > n {
        return invalid("LBM picture data too long");
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(packed: u8, body: &[u8]) -> Vec<u8> {
        let mut f = b"FORM\0\0\0\0PBM BMHD\0\0\0\x14\0\x04\0\x02\0\0\0\0\x08\0".to_vec();
        f.extend([packed, 0, 0, 0, 5, 6, 1, 64, 0, 200]);
        f.extend(b"CMAP\0\0\x03\0");
        f.extend((0..768).map(|i| (i / 3) as u8));
        f.extend(b"CRNG\0\0\0\x08\0\0\0\x01\0\0\x03\x05BODY\0\0\0");
        f.push(body.len() as u8);
        f.extend(body);
        f
    }

    #[test]
    fn both_encodings() {
        for (packed, body) in [
            (0, &[1, 1, 1, 1, 2, 3, 4, 5][..]),
            (1, &[0xFD, 1, 3, 2, 3, 4, 5]),
        ] {
            let f = file(packed, body);
            let l = Lbm::parse(&f).unwrap();
            assert_eq!((l.picture.width, l.picture.height), (4, 2));
            assert_eq!(l.picture.pixels, [1, 1, 1, 1, 2, 3, 4, 5]);
            assert_eq!(l.palette.colors[9], [9; 3]);
            assert_eq!(l.animation(1).unwrap().steps(), 3);
            assert!(l.animation(0).is_none() && l.animation(2).is_none());
            for n in 0..f.len() {
                assert!(Lbm::parse(&f[..n]).is_err(), "{n}");
                let mut g = f.clone();
                g[n] ^= 0xFF;
                let _ = Lbm::parse(&g);
            }
        }
        assert!(Lbm::parse(&file(1, &[0xF0, 1])).is_err());
    }
}
