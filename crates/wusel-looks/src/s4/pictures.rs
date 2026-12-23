// SPDX-License-Identifier: GPL-3.0-or-later

//! From the numbers of the look's pictures to their pixels.

use super::files::{Files, set};
use crate::drawn::{self, Drawing};
use crate::look::{Image, PictureId};
use crate::picture;
use wusel_formats::gfx::is_player_colored;

/// How dark shadows are: Settlers II takes 64, Settlers IV 128. Over the
/// textures of either game this lies well between both.
const SHADOW: u8 = 88;

/// Changes made to a picture at run time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Paint {
    None,
    Snow,
    /// Gold becomes silver.
    Silver,
    EmptyBucket,
    /// Flags in objects 544-551, one animation per player.
    PlayerFlag,
    /// Border stones: one frame per player.
    PlayerStone,
    /// A brown bear becomes a polar bear.
    White,
    /// Dry leaves in pale and in reddish brown.
    Pale,
    Rust,
    /// Golden ore becomes gems.
    Gems,
    /// The large flag: one frame per player, and one step of its waving.
    Wave(u8),
}

/// Steps of [`Paint::Wave`].
pub const WAVES: u32 = 8;

impl Paint {
    const PLAIN: [Self; 10] = [
        Self::None,
        Self::Snow,
        Self::Silver,
        Self::EmptyBucket,
        Self::PlayerFlag,
        Self::PlayerStone,
        Self::White,
        Self::Pale,
        Self::Rust,
        Self::Gems,
    ];

    fn number(self) -> u64 {
        match self {
            Self::Wave(step) => 16 + step as u64 % WAVES as u64,
            plain => Self::PLAIN.iter().position(|p| *p == plain).unwrap_or(0) as u64,
        }
    }

    fn from_number(n: u64) -> Option<Self> {
        match n {
            16..24 => Some(Self::Wave(n as u8 - 16)),
            _ => Self::PLAIN.get(n as usize).copied(),
        }
    }
}

/// A picture of the game's files: its set, number and what to do with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Picture {
    pub set: u8,
    pub number: u32,
    pub paint: Paint,
}

impl Picture {
    pub fn new(set: u8, number: u32) -> Self {
        Self { set, number, paint: Paint::None }
    }

    pub fn paint(self, paint: Paint) -> Self {
        Self { paint, ..self }
    }

    pub fn id(self) -> PictureId {
        PictureId(self.number as u64 | (self.set as u64) << 32 | self.paint.number() << 40)
    }

    pub fn shadow(self) -> PictureId {
        // The shadow is the same for every paint.
        PictureId(self.paint(Paint::None).id().0 | 1 << 48)
    }

    fn from_id(id: PictureId) -> Option<(Self, bool)> {
        let paint = Paint::from_number(id.0 >> 40 & 0xff)?;
        let picture = Self { set: (id.0 >> 32) as u8, number: id.0 as u32, paint };
        (id.0 >> 49 == 0).then_some((picture, id.0 >> 48 & 1 == 1))
    }
}

/// Stands for a graphics set with our own drawings.
const DRAWINGS: u8 = 255;
/// The same for those of buildings in `wusel-drawings`.
const BUILDINGS: u8 = 254;

/// A picture of a building of our own: the number of the drawing in [`wusel_drawings::all`], and
/// of its picture. The shadow is the picture after it.
pub fn own_building(art: u32, picture: usize) -> Picture {
    Picture::new(BUILDINGS, art * 16 + picture as u32)
}

fn load_building(number: u32, shadow: bool) -> Option<Image> {
    let art = wusel_drawings::all().get(number as usize / 16)?;
    let p = art.pictures.get(number as usize % 16 + shadow as usize)?;
    if p.shadow != shadow {
        return None;
    }
    let pixels = p.get();
    let mut rgba = pixels.rgba.clone();
    if shadow {
        rgba.chunks_exact_mut(4).for_each(|p| p[3] = if p[3] > 0 { SHADOW } else { 0 });
    }
    let (width, height) = (pixels.width, pixels.height);
    picture::crop(&Image { width, height, origin: p.origin, rgba, player: None })
}

/// One of our own drawings or its shadow.
pub fn drawing(what: Drawing, shadow: bool) -> PictureId {
    let picture = Picture::new(DRAWINGS, what as u32);
    if shadow { picture.shadow() } else { picture.id() }
}

/// Decodes a picture. `None` also for pictures without a visible pixel, as
/// most shadows of smoke are.
pub fn load(files: &Files, id: PictureId) -> Option<Image> {
    let (picture, shadow) = Picture::from_id(id)?;
    if picture.set == DRAWINGS {
        let what = *Drawing::ALL.get(picture.number as usize)?;
        return picture::crop(&drawn::paint(what, shadow.then_some(SHADOW)));
    }
    if picture.set == BUILDINGS {
        return load_building(picture.number, shadow);
    }
    let set = files.set(picture.set)?;
    let decode = |number: u32, player: usize| {
        let i = set.gfx.image_for(number as usize, player).ok()?;
        let origin = [i.left, i.top];
        Some(Image { width: i.width, height: i.height, origin, rgba: i.rgba, player: None })
    };
    // White, so that brightness is all that is left of the player's colour.
    const WHITE: usize = 7;
    let mut image = decode(picture.number, WHITE)?;
    let smooth = picture.set == set::EFFECTS_SMOOTH;
    let is_shadow = |p: &[u8]| !smooth && p == [0, 0, 0, 128];
    if shadow {
        for p in image.rgba.chunks_exact_mut(4) {
            p[3] = if is_shadow(p) { SHADOW } else { 0 };
        }
        return picture::crop(&image);
    }
    let hide = |image: &mut Image| {
        for p in image.rgba.chunks_exact_mut(4) {
            if is_shadow(p) {
                p[3] = 0;
            }
        }
    };
    hide(&mut image);
    if is_player_colored(picture.set as u32) {
        // Colours from 192 on are the player's.
        let marks = std::array::from_fn(|c| if c >= 192 { [255; 4] } else { [0; 4] });
        let marks = set.gfx.decode(picture.number as usize, &marks).ok()?;
        let mut player = marks.rgba;
        for (m, p) in player.chunks_exact_mut(4).zip(image.rgba.chunks_exact(4)) {
            let mine = m[3] == 255 && p[3] == 255;
            let l = p[0].max(p[1]).max(p[2]);
            m.copy_from_slice(&if mine { [l, l, l, 255] } else { [0; 4] });
        }
        image.player = Some(player);
    }
    match picture.paint {
        Paint::None => {}
        Paint::Snow => picture::snow(&mut image),
        Paint::Silver => picture::silver(&mut image),
        Paint::EmptyBucket => picture::empty_bucket(&mut image),
        Paint::White => picture::white(&mut image),
        Paint::Pale => picture::dry(&mut image, [226, 196, 176]),
        Paint::Rust => picture::dry(&mut image, [214, 134, 100]),
        Paint::Gems => picture::gems(&mut image),
        Paint::PlayerFlag | Paint::PlayerStone | Paint::Wave(_) => {
            // The number is the first player's picture.
            let step = match picture.paint {
                Paint::PlayerFlag => flag_step(files)?,
                _ => 1,
            };
            let mut other = decode(picture.number + step, 0)?;
            let mut white = decode(picture.number + step * WHITE as u32, 0)?;
            hide(&mut other);
            hide(&mut white);
            picture::player_from_variants(&mut image, &other, &white);
            if let Paint::Wave(step) = picture.paint {
                picture::wave(&mut image, step as f32 / WAVES as f32);
            }
        }
    }
    picture::crop(&image)
}

/// First row and the row after the last one, from the picture's origin.
pub fn rows(files: &Files, id: PictureId) -> Option<[i32; 2]> {
    let read = || {
        let [_, top, _, bottom] = picture::bounds(&load(files, id)?)?;
        Some([top, bottom])
    };
    // Whoever panicked meanwhile left the table as it was.
    let mut known = files.rows.lock().unwrap_or_else(|e| e.into_inner());
    *known.entry(id).or_insert_with(read)
}

/// Pictures from one player's flag to the next one's.
fn flag_step(files: &Files) -> Option<u32> {
    let objects = files.set(set::OBJECTS)?;
    let first = |player: u32| objects.frames(544 + player, 0);
    first(1)?.first.checked_sub(first(0)?.first)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_name_exactly_one_picture() {
        for paint in Paint::PLAIN.into_iter().chain((0..8).map(Paint::Wave)) {
            let p = Picture::new(24, 65_000).paint(paint);
            assert_eq!(Picture::from_id(p.id()), Some((p, false)));
            let plain = p.paint(Paint::None);
            assert_eq!(Picture::from_id(p.shadow()), Some((plain, true)));
        }
        assert_eq!(Picture::from_id(PictureId(u64::MAX)), None);
        assert_eq!(Picture::from_id(PictureId(200 << 40)), None);
    }
}
