// SPDX-License-Identifier: GPL-3.0-or-later

//! Pictures, letters and texts of the first game's interface, from the player's own copy.

use crate::{
    gpu::Pictures,
    look::{FirstTexts, Look, Pic, PicSize, Shade, Sign, Texts},
    spare,
    words::Language,
};
use std::{collections::{BTreeMap, HashMap}, ops::RangeInclusive, sync::Arc};
use wusel_formats_s1::{
    Archive, Palette, Result,
    content::{letter, palette, screen},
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

    /// What the buttons of the panel have in common: the round hollow in the boards. Their pictures
    /// lie in it, some reach over its edge.
    fn hollow(&self) -> Option<Image> {
        const SIDE: u32 = 32;
        /// Twice the radius within which nothing but the ground is.
        const GROUND: i32 = 26;
        let all: Vec<Image> = [1, 2, 3, 4, 6, 8, 10, 12, 14]
            .into_iter()
            .filter_map(|n| self.image(Pic::First((screen::BUTTON + n) as u16), false))
            .filter(|i| (i.width, i.height) == (SIDE, SIDE))
            .collect();
        let color = |i: &Image, at: u32| <[u8; 4]>::try_from(&i.rgba[4 * at as usize..][..4]).unwrap_or_default();
        // (wood is brown)
        let most = |places: &[u32]| {
            let mut count = BTreeMap::new();
            for c in all.iter().flat_map(|i| places.iter().map(move |&at| color(i, at))) {
                *count.entry(c).or_insert(0) += if c[0] > c[2] { 100 } else { 1 };
            }
            count.into_iter().max_by_key(|&(_, n)| n).map(|(c, _)| c)
        };
        let far = |at: u32| {
            let [x, y] = [at % SIDE, at / SIDE].map(|v| 2 * v as i32 - SIDE as i32 + 1);
            x * x + y * y
        };
        let places: Vec<u32> = (0..SIDE * SIDE).collect();
        let middle: Vec<u32> = places.iter().copied().filter(|&at| far(at) < GROUND * GROUND).collect();
        let ground = most(&middle)?;
        let rgba = places
            .into_iter()
            .map(|at| if far(at) < GROUND * GROUND { Some(ground) } else { most(&[at]) })
            .collect::<Option<Vec<_>>>()?
            .concat();
        Some(Image { width: SIDE, height: SIDE, origin_x: 0, origin_y: 0, rgba })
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
            Pic::Hollow => self.hollow()?,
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
