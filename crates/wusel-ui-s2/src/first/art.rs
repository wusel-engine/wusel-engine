// SPDX-License-Identifier: GPL-3.0-or-later

//! Pictures, letters and texts of the first game's interface, from the player's own copy.

use crate::{
    gpu::Pictures,
    look::{FirstTexts, Look, Pic, PicSize, Shade, Sign, Texts},
    spare,
    words::Language,
};
use std::{collections::HashMap, ops::RangeInclusive, sync::Arc};
use wusel_formats_s1::{
    Archive, Palette, Result,
    content::{letter, palette},
};
use wusel_formats_s2::{Image, text::cp437};

/// The entries with parts of the interface, goods, flags and houses.
const USED: [RangeInclusive<usize>; 7] =
    [321..=380, 600..=680, 740..=1200, 1250..=1450, 1750..=1805, 3880..=3882, 3999..=3999];
/// Letters are 8 x 8, their shadows one pixel larger on every side.
const LETTER: i32 = 8;

pub struct FirstArt {
    archive: Arc<Archive>,
    colors: Palette,
}

impl FirstArt {
    pub fn new(archive: Arc<Archive>) -> Result<Self> {
        Ok(Self { colors: archive.palette(palette::GAME)?, archive })
    }

    /// The sizes of everything. `texts`: those of the first game; `names`: of goods and houses,
    /// from the second game, as far as there are any.
    pub fn look(&self, texts: FirstTexts, names: Texts, language: Language) -> Look {
        let mut sizes = HashMap::new();
        for n in USED.into_iter().flatten() {
            if self.archive.entry(n).is_some_and(|e| !e.is_empty())
                && let Ok(p) = self.archive.picture(n)
            {
                let size = PicSize { w: p.width as i32, h: p.height as i32, ox: -p.x as i32, oy: -p.y as i32 };
                sizes.insert(Pic::First(n as u16), size);
            }
        }
        let widths = std::array::from_fn(|code| match capital(code as u8) {
            Some(' ') => LETTER as u8,
            Some(c) if letter(c).is_some() => LETTER as u8,
            _ => 0,
        });
        Look { sizes, widths: [widths; 3], heights: [LETTER; 3], texts: names, language, first: Some(texts) }
    }

    fn letter(&self, code: u8, face: bool) -> Option<Image> {
        let (glyph, shadow) = letter(capital(code)?)?;
        let (picture, edge) = if face { (glyph, 0) } else { (shadow, 1) };
        let p = self.archive.picture(picture).ok()?;
        let shade = if face { 255 } else { 0 };
        let rgba = (0..LETTER)
            .flat_map(|y| (0..LETTER).map(move |x| (x, y)))
            .flat_map(|(x, y)| [shade, shade, shade, if p.pixel(x + edge, y + edge).is_some() { 255 } else { 0 }])
            .collect();
        Some(Image { width: LETTER as u32, height: LETTER as u32, origin_x: 0, origin_y: 0, rgba })
    }
}

/// The font has only capitals.
fn capital(code: u8) -> Option<char> {
    let c = cp437(&[code]).chars().next()?;
    c.to_uppercase().next()
}

impl Pictures for FirstArt {
    fn image(&self, pic: Pic, bright: bool) -> Option<Image> {
        let mut image = match pic {
            Pic::White => Image { width: 1, height: 1, origin_x: 0, origin_y: 0, rgba: vec![255; 4] },
            Pic::Letter { sign: Sign::Own(code), shade, .. } => self.letter(code, shade != Shade::Edge)?,
            Pic::Letter { font, sign: Sign::Spare(c), shade } => spare::image(font, c, LETTER, shade != Shade::Edge)?,
            Pic::Symbol(symbol, side) => crate::fingers::image(symbol, side),
            Pic::First(n) => {
                let p = self.archive.picture(n as usize).ok()?;
                let i = p.rgba(&self.colors);
                Image { width: i.width, height: i.height, origin_x: 0, origin_y: 0, rgba: i.rgba }
            }
            _ => return None,
        };
        if bright {
            for c in image.rgba.chunks_exact_mut(4) {
                c[..3].iter_mut().for_each(|v| *v = v.saturating_add(*v / 2 + 20));
            }
        }
        Some(image)
    }
}
