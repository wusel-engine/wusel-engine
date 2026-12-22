// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from libsiedler2 (https://github.com/Return-To-The-Roots/libsiedler2), commit 62d848dfcfc9
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Fonts: one picture per character, usually with player colours, so that the
//! text can have any colour.

use crate::{Error, Picture, Result, archive::Item, invalid, reader::Reader};

#[derive(Debug, Clone)]
pub struct Font {
    /// Cell size.
    pub width: u8,
    pub height: u8,
    /// `glyphs[n]` is character `n` of code page 437, or of Unicode when
    /// `unicode` is set (fonts of Return to the Roots).
    pub glyphs: Vec<Option<Picture>>,
    pub unicode: bool,
}

impl Font {
    /// A `.FNT` file.
    pub fn parse(data: &[u8]) -> Result<Self> {
        let mut r = Reader::new(data);
        if r.u16()? != 3 {
            return invalid("not a font file");
        }
        Self::read(&mut r)
    }

    pub fn read(r: &mut Reader) -> Result<Self> {
        let (mut width, mut height) = (r.u8()?, r.u8()?);
        let unicode = (width, height) == (255, 255);
        let mut count = 256;
        if unicode {
            count = r.u32()?;
            (width, height) = (r.u8()?, r.u8()?);
        }
        let mut glyphs = vec![None; 32];
        for c in 32..count {
            // Only pictures: a font inside a font could nest without end.
            glyphs.push(match r.i16()? {
                0 => None,
                kind @ (2 | 4 | 7 | 14) => match Item::read(kind, r) {
                    Ok(Some(Item::Picture(p))) => Some(p),
                    Ok(_) => None,
                    Err(e) => return Err(Error::Invalid(format!("character {c}: {e}"))),
                },
                kind => return invalid(format!("character {c} of type {kind}")),
            });
        }
        Ok(Self {
            width,
            height,
            glyphs,
            unicode,
        })
    }

    pub fn glyph(&self, c: char) -> Option<&Picture> {
        let n = if self.unicode {
            c as usize
        } else {
            crate::text::encode_char(c)? as usize
        };
        self.glyphs.get(n)?.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_glyphs() {
        let mut f = vec![3, 0, 9, 10];
        for c in 32..256 {
            if c == 0x84 {
                f.extend([14, 0, 1, 0, 1, 0, 0, 0, 77, 0, 0, 0, 0, 1, 0, 1, 0]);
                f.extend([0; 8]);
            } else {
                f.extend([0, 0]);
            }
        }
        let font = Font::parse(&f).unwrap();
        assert_eq!((font.width, font.height, font.glyphs.len()), (9, 10, 256));
        assert_eq!(font.glyph('ä').unwrap().pixels, [77]);
        assert!(font.glyph('a').is_none() && font.glyph('語').is_none());
        for n in 0..f.len() {
            assert!(Font::parse(&f[..n]).is_err(), "{n}");
        }
        f[4] = 3;
        assert!(Font::parse(&f).is_err());
    }
}
