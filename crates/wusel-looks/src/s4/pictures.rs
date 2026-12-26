// SPDX-License-Identifier: GPL-3.0-or-later

//! From the numbers of the look's pictures to their pixels.

use super::files::{Files, set};
use crate::drawn::{self, Drawing};
use crate::look::{Image, InFiles, PictureId};
use crate::picture;
use wusel_drawings::{Pixels, people, small};
use wusel_formats::gfx::is_player_colored;

/// How dark shadows are: Settlers II takes 64, Settlers IV 128. Over the
/// textures of either game this lies well between both.
const SHADOW: u8 = 88;

/// Changes made to a picture at run time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Paint {
    None,
    Snow,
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
    const PLAIN: [Self; 9] = [
        Self::None,
        Self::Snow,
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

/// Where a picture lies in the files, or that a shadow belongs to, if nothing is changed about it.
/// Buildings of our own that are there [`large`], too, are named as if they were in the files.
pub fn in_files(id: PictureId) -> Option<InFiles> {
    let (picture, _) = Picture::from_id(id)?;
    let here = InFiles { set: picture.set.into(), number: picture.number };
    let known = picture.set < SMALL || large(here).is_some();
    (known && picture.paint == Paint::None).then_some(here)
}

/// A building of our own at twice the size of The Settlers IV's, with its shadow.
pub fn large(which: InFiles) -> Option<&'static wusel_drawings::Picture> {
    if which.set != u32::from(BUILDINGS) {
        return None;
    }
    let art = wusel_drawings::all().get(which.number as usize / 16)?;
    wusel_drawings::large(art.kind, art.manner, which.number as usize % 16)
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

/// The same for our own figures.
const PEOPLE: u8 = 253;

/// A picture of a figure of our own: its number in [`people::all`], that of its move, the
/// direction from the east and the frame.
pub fn own_figure(person: u32, act: usize, row: u32, frame: u32) -> Picture {
    Picture::new(PEOPLE, person << 20 | (act as u32) << 12 | row << 8 | frame)
}

/// And for our own small things.
const SMALL: u8 = 252;

/// A picture of a small thing of our own: the number of its sheet for [`small::get`], the direction
/// from the east and the frame.
pub fn own_small(sheet: usize, row: u32, frame: u32) -> Picture {
    Picture::new(SMALL, (sheet as u32) << 16 | row << 8 | frame)
}

fn load_small(number: u32, shadow: bool) -> Option<Image> {
    let part = |shift: u32| number as usize >> shift & 0xff;
    let frame = small::get(part(16))?.frame(part(8), part(0));
    let cut = if shadow { frame.shadow } else { frame.body };
    let Pixels { width, height, mut rgba } = cut.pixels;
    if shadow {
        rgba.chunks_exact_mut(4).for_each(|p| p[3] = if p[3] > 0 { SHADOW } else { 0 });
    }
    picture::crop(&Image { width, height, origin: cut.origin, rgba, player: None })
}

fn load_figure(number: u32, shadow: bool) -> Option<Image> {
    let act = people::all().get(number as usize >> 20)?.acts.get(number as usize >> 12 & 0xff)?;
    let (row, frame) = (number as usize >> 8 & 15, number as usize & 0xff);
    let people::Frame { shadow: dark, player, body } = act.frame(row, frame);
    if shadow {
        let Pixels { width, height, mut rgba } = dark.pixels;
        rgba.chunks_exact_mut(4).for_each(|p| p[3] = if p[3] > 0 { SHADOW } else { 0 });
        return picture::crop(&Image { width, height, origin: dark.origin, rgba, player: None });
    }
    // Both layers in one picture that is large enough for them.
    let layers = [&body, &player];
    let left = layers.iter().map(|l| l.origin[0]).max()?;
    let top = layers.iter().map(|l| l.origin[1]).max()?;
    let width = layers.iter().map(|l| left - l.origin[0] + l.pixels.width as i32).max()?;
    let height = layers.iter().map(|l| top - l.origin[1] + l.pixels.height as i32).max()?;
    let lay = |layers: &[&people::Cut]| {
        let mut rgba = vec![0; (width * height * 4) as usize];
        for l in layers.iter().filter(|l| l.pixels.width > 0) {
            for (i, p) in l.pixels.rgba.chunks_exact(4).enumerate().filter(|(_, p)| p[3] > 0) {
                let (x, y) = (i as i32 % l.pixels.width as i32, i as i32 / l.pixels.width as i32);
                let at = (y + top - l.origin[1]) * width + x + left - l.origin[0];
                rgba[at as usize * 4..][..4].copy_from_slice(p);
            }
        }
        rgba
    };
    let (width, height) = (width as u32, height as u32);
    let (rgba, player) = (lay(&layers), Some(lay(&[&player])));
    picture::crop(&Image { width, height, origin: [left, top], rgba, player })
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

/// One of our own drawings of goods.
pub fn own_good(what: Drawing) -> Picture {
    Picture::new(DRAWINGS, what as u32)
}

/// One of our own drawings or its shadow.
pub fn drawing(what: Drawing, shadow: bool) -> PictureId {
    let picture = own_good(what);
    if shadow { picture.shadow() } else { picture.id() }
}

/// One of our own pictures, which need no files.
pub fn own(id: PictureId) -> Option<Image> {
    let (picture, shadow) = Picture::from_id(id)?;
    match picture.set {
        DRAWINGS => {
            let what = *Drawing::ALL.get(picture.number as usize)?;
            picture::crop(&drawn::paint(what, shadow.then_some(SHADOW)))
        }
        BUILDINGS => load_building(picture.number, shadow),
        PEOPLE => load_figure(picture.number, shadow),
        SMALL => load_small(picture.number, shadow),
        _ => None,
    }
}

/// Decodes a picture. `None` also for pictures without a visible pixel, as
/// most shadows of smoke are.
pub fn load(files: &Files, id: PictureId) -> Option<Image> {
    let (picture, shadow) = Picture::from_id(id)?;
    if picture.set >= SMALL {
        return own(id);
    }
    let set = files.set(picture.set)?;
    let decode = |number: u32, player: usize| {
        let mut i = set.gfx.image_for(number as usize, player).ok()?;
        if set.gfx.is_smooth() {
            i.mixed_as_light();
        }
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
        let thing = own_small(200, 5, 7);
        assert_eq!(Picture::from_id(thing.id()), Some((thing, false)));
        let figure = own_figure(77, 9, 5, 11);
        assert_eq!(Picture::from_id(figure.id()), Some((figure, false)));
        assert_eq!(Picture::from_id(PictureId(u64::MAX)), None);
        assert_eq!(Picture::from_id(PictureId(200 << 40)), None);
    }

    #[test]
    fn figures_are_whole_in_every_direction() {
        for (n, who) in (0..).zip(people::all()).filter(|(_, p)| p.tribe.game() == 4) {
            for (move_, act) in who.acts.iter().enumerate() {
                for row in 0..act.rows() as u32 {
                    let what = format!("{:?} {:?} {:?} {row}", who.tribe, who.job, act.what);
                    let picture = own_figure(n, move_, row, act.frames() as u32 - 1);
                    let image = load_figure(picture.number, false).expect(&what);
                    let frame = act.frame(row as usize, act.frames() - 1);
                    let visible = |rgba: &[u8]| rgba.chunks(4).filter(|p| p[3] > 0).count();
                    let layers = [&frame.body, &frame.player].map(|l| visible(&l.pixels.rgba));
                    assert_eq!(visible(&image.rgba), layers[0] + layers[1], "{what}");
                    assert_eq!(image.player.map(|p| visible(&p)), Some(layers[1]), "{what}");
                    assert!(load_figure(picture.number, true).is_some(), "{what}: shadow");
                }
            }
        }
    }
}
