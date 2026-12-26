//! The pictures of one set, loaded one at a time and ready for the graphics
//! card.
//!
//! A game shows a small part of a set at any time, but spread over nearly all
//! of its pages: twenty animations of one tribe's settlers touch all twelve
//! pages (192 MB, and as much again for the masks), yet have only 10 MB of
//! pictures. So the renderer should not load pages. [`Sprites::load`] reads
//! the blocks of a single picture from the page's file, which takes well under
//! a millisecond, and the renderer copies them to pages of its own.
//!
//! [`Sprites`] can be shared by several threads.

use crate::{
    Error, Result,
    dds::{BORDER, Dds, HAZE, compress},
    folder::{HdFolder, Size},
    mask::{Strength, colour, compress_grey, grey},
    pak::Pak,
    picture::{Picture, Rect},
    place::{Placed, Placement, partner, place_all},
    sheet::{Frame, Page, PageData, Sheets},
};
use std::sync::OnceLock;
use wusel_formats::gfx::GfxFile;

/// One picture, cut out as compressed blocks.
pub struct Sprite {
    /// The picture at its full size, then at a half, a quarter, ... for
    /// drawing it smaller. All sides are multiples of four pixels.
    /// Transparent pixels have their neighbours' colour, for smooth filters.
    pub levels: Vec<Dds>,
    /// How much of each pixel has the player's colour ([`crate::mask`]), as
    /// BC4 blocks, for the same levels. `None` when no pixel has.
    pub mask: Option<Vec<Vec<u8>>>,
    /// The picture's place in the first level; around it is an empty border.
    pub inner: Rect,
    pub place: Placement,
}

impl Sprite {
    /// One from elsewhere, that has nothing in the player's colour, with `levels` sizes.
    pub fn made(p: &Picture, levels: u32, place: Placement) -> Self {
        let levels = levels.clamp(1, 5);
        let align = 4 << (levels - 1);
        let side = |length: u32| (length + 2 * BORDER).next_multiple_of(align);
        let inner = Rect { x: BORDER, y: BORDER, w: p.width, h: p.height };
        let mut first = Picture::new(side(p.width), side(p.height));
        for (y, row) in p.rgba.chunks_exact((p.width as usize * 4).max(1)).enumerate() {
            let to = ((y as u32 + inner.y) * first.width + inner.x) as usize * 4;
            first.rgba[to..to + row.len()].copy_from_slice(row);
        }
        let mut levels: Vec<Dds> = smaller(first, levels).iter().map(compress).collect();
        levels.iter_mut().for_each(Dds::spread_colours);
        Self { levels, mask: None, inner, place }
    }

    /// Bytes on the graphics card.
    pub fn bytes(&self) -> usize {
        let masks = self.mask.iter().flatten().map(Vec::len);
        self.levels.iter().map(|l| l.blocks().len()).chain(masks).sum()
    }

    /// Give up the first `count` levels: the picture is smaller then. `inner` stays the place in
    /// what was the first level.
    pub fn leave_out(&mut self, count: usize) {
        self.levels.drain(..count.min(self.levels.len().saturating_sub(1)));
        if let Some(mask) = &mut self.mask {
            mask.drain(..count.min(mask.len().saturating_sub(1)));
        }
    }

    /// The strength of the player's colour in one level, a byte per pixel.
    fn strength(&self, level: usize) -> Result<Option<Vec<u8>>> {
        let Some(mask) = self.mask.as_ref().and_then(|m| m.get(level)) else { return Ok(None) };
        // give the blocks to the BC3 decoder as its alpha half
        let blocks = mask.chunks_exact(8).flat_map(|b| b.iter().copied().chain([0; 8])).collect();
        let p = Dds::from_blocks(self.levels[level].width, self.levels[level].height, blocks)?.decode();
        Ok(Some(p.rgba.chunks_exact(4).map(|c| c[3]).collect()))
    }

    /// The levels as RGBA and their masks as bytes, for cards that cannot
    /// read the compressed blocks.
    pub fn unpacked(&self) -> Result<(Vec<Vec<u8>>, Option<Vec<Vec<u8>>>)> {
        let levels = self.levels.iter().map(|l| l.decode().rgba).collect();
        let masks = (0..self.levels.len()).filter_map(|l| self.strength(l).transpose()).collect::<Result<Vec<_>>>()?;
        Ok((levels, self.mask.is_some().then_some(masks)))
    }

    /// The picture as RGBA in a player's colour.
    pub fn picture(&self, team: Option<[u8; 3]>) -> Result<Picture> {
        let mut p = self.levels[0].decode();
        if let (Some(team), Some(strength)) = (team, self.strength(0)?) {
            for (c, s) in p.rgba.chunks_exact_mut(4).zip(strength) {
                c.copy_from_slice(&colour([c[0], c[1], c[2], c[3]], s, team));
            }
        }
        p.clear_haze();
        p.crop(self.inner)
    }
}

/// A page's file, or its blocks when the file was a PNG.
struct Store {
    page: Page,
    blocks: OnceLock<Option<Dds>>,
}

impl Store {
    fn all(sheets: &Sheets) -> Vec<Self> {
        sheets.pages.iter().map(|p| Self { page: p.clone(), blocks: OnceLock::new() }).collect()
    }

    fn cut(&self, r: Rect, align: u32) -> Result<(Dds, Rect)> {
        if self.quick() {
            return Dds::cut_from(&self.page.file, r, align);
        }
        let bad = || Error::Invalid(format!("{} is not readable", self.page.file.display()));
        self.whole().ok_or_else(bad)?.cut(r, align)
    }

    /// Parts can be read on their own.
    fn quick(&self) -> bool {
        self.page.file.extension().is_some_and(|x| x.eq_ignore_ascii_case("dds"))
    }

    fn whole(&self) -> Option<&Dds> {
        let blocks = self.blocks.get_or_init(|| match self.page.load().ok()? {
            PageData::Rgba(p) => Some(compress(&p)),
            PageData::Blocks(d) => Some(d),
        });
        blocks.as_ref()
    }

    fn prepare(&self) {
        if !self.quick() {
            self.whole();
        }
    }
}

enum Masks {
    None,
    Sheets(Sheets, Vec<Store>, Strength),
    Pak(Pak),
}

/// All HD pictures of one set.
pub struct Sprites {
    sheets: Sheets,
    pages: Vec<Store>,
    masks: Masks,
    places: Vec<Option<Placed>>,
}

impl Sprites {
    /// Read the indexes of `own`'s set: some ten milliseconds. `other` is the
    /// original of the [`partner`] set; without it the effect sets lack some
    /// pictures.
    pub fn open(hd: &HdFolder, size: Size, own: &GfxFile, other: Option<&GfxFile>) -> Result<Self> {
        let set = own.number;
        let sheets = hd.sheets(set, size, false)?;
        let other = other.filter(|o| partner(set) == Some(o.number));
        let masks = if let Ok(m) = hd.sheets(set, size, true) {
            let pages = Store::all(&m);
            Masks::Sheets(m, pages, Strength::of_sheets(size))
        } else {
            hd.pak(set, size, true, None).map_or(Masks::None, Masks::Pak)
        };
        Ok(Self { pages: Store::all(&sheets), masks, places: place_all(&sheets, own, other), sheets })
    }

    /// Read a page now that would take long at its first use (a PNG file); `false` when there is
    /// no page of this number.
    pub fn prepare(&self, page: usize) -> bool {
        self.pages.get(page).inspect(|p| p.prepare()).is_some()
    }

    /// Where the HD picture for an original picture goes. `None`: there is no
    /// HD picture, draw the original.
    pub fn place(&self, image: usize) -> Option<Placement> {
        Some((*self.places.get(image)?)?.place)
    }

    /// Load the HD picture for an original picture with up to `levels` sizes.
    /// The first level's sides are multiples of `4 << (levels - 1)`, so every
    /// level consists of whole blocks. PNG pages (only the full-size set 5)
    /// are unpacked at the first use and kept, which takes about half a
    /// second and 16 MB for each.
    pub fn load(&self, image: usize, levels: u32) -> Result<Option<Sprite>> {
        let Some(Placed { picture, place }) = self.places.get(image).copied().flatten() else {
            return Ok(None);
        };
        let Some(f) = self.sheets.frame(picture).filter(|f| !f.turned) else { return Ok(None) };
        let levels = levels.clamp(1, 5);
        let (first, inner) = self.pages[f.page as usize].cut(f.rect, 4 << (levels - 1))?;
        let mask = self.mask(picture, f, (first.width, first.height), inner)?;
        let mask = mask.map(|m| smaller(m, levels).iter().map(compress_grey).collect());
        let mut sprite = Sprite { levels: vec![first], mask, inner, place };
        if levels > 1 {
            // start from the picture alone: the cut may have a few pixels of
            // old neighbours at its edges
            let p = sprite.picture(None)?;
            let mut clean = Picture::new(sprite.levels[0].width, sprite.levels[0].height);
            for y in 0..p.height {
                let to = (((y + inner.y) * clean.width + inner.x) * 4) as usize;
                let row = p.width as usize * 4;
                clean.rgba[to..to + row].copy_from_slice(&p.rgba[y as usize * row..][..row]);
            }
            sprite.levels.extend(smaller(clean, levels)[1..].iter().map(compress));
        }
        sprite.levels.iter_mut().for_each(Dds::spread_colours);
        Ok(Some(sprite))
    }

    /// The mask as a grey picture that fits the cut picture.
    fn mask(&self, picture: usize, f: &Frame, size: (u32, u32), inner: Rect) -> Result<Option<Picture>> {
        let (mask, trim, strength) = match &self.masks {
            Masks::None => return Ok(None),
            Masks::Sheets(sheets, pages, strength) => {
                let Some(m) = sheets.frame(picture).filter(|m| !m.turned && !m.is_blank() && m.canvas == f.canvas) else {
                    return Ok(None);
                };
                let (cut, at) = pages[m.page as usize].cut(m.rect, 4)?;
                (cut.decode_rect(at)?, m.trim, *strength)
            }
            Masks::Pak(pak) => {
                let Some(mut p) = pak.picture(picture as u32)? else { return Ok(None) };
                // the small sheets use the full-size masks too
                while p.width >= f.canvas.0.max(1) * 2 {
                    p = p.half();
                }
                (p, (0, 0), Strength::Alpha)
            }
        };
        let at = |mask: u32, trim: u32, inner: u32| mask as i32 - trim as i32 + inner as i32;
        let at = (at(trim.0, f.trim.0, inner.x), at(trim.1, f.trim.1, inner.y));
        let p = grey(&mask, strength, size, at);
        Ok(p.rgba.chunks_exact(4).any(|c| c[0] > HAZE).then_some(p))
    }
}

/// The picture and its halves.
fn smaller(p: Picture, levels: u32) -> Vec<Picture> {
    let mut out = vec![p];
    for i in 1..levels as usize {
        out.push(out[i - 1].half());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{dds::file, place::Placement};
    use std::path::{Path, PathBuf};

    #[test]
    fn made_from_a_picture() {
        let mut p = Picture::new(21, 9);
        p.rgba.chunks_exact_mut(4).for_each(|c| c.copy_from_slice(&[200, 100, 48, 255]));
        let place = Placement { offset: [-3.0, -4.0], size: [10.5, 4.5], detail: 2.0 };
        let s = Sprite::made(&p, 3, place);
        assert_eq!(s.levels.iter().map(|l| (l.width, l.height)).collect::<Vec<_>>(), [(32, 16), (16, 8), (8, 4)]);
        let back = s.picture(Some([0; 3])).unwrap();
        assert_eq!((back.width, back.height), (21, 9));
        assert!(back.rgba.chunks_exact(4).all(|c| c.iter().zip([200, 100, 48, 255]).all(|(a, b)| a.abs_diff(b) < 8)));
        assert_eq!(s.levels[0].decode().pixel(0, 0)[3], 0);
    }

    struct Folder(PathBuf);

    impl Drop for Folder {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).ok();
        }
    }

    /// A sheet of one page with picture 0: 6×5 pixels at (`x`, 3), cut from
    /// a canvas of 10×10 at `trim`.
    fn sheet(folder: &Path, x: u32, trim: (u32, u32), page: &[u8], ending: &str) -> Sheets {
        std::fs::create_dir_all(folder).unwrap();
        let json = format!(
            r#"{{"frames": [{{"filename": "0.png", "frame": {{"x": {x}, "y": 3, "w": 6, "h": 5}}, "rotated": false,
                "spriteSourceSize": {{"x": {}, "y": {}, "w": 6, "h": 5}}, "sourceSize": {{"w": 10, "h": 10}}}}],
                "meta": {{"size": {{"w": 32, "h": 16}}}}}}"#,
            trim.0, trim.1
        );
        std::fs::write(folder.join("9-0.json"), json).unwrap();
        std::fs::write(folder.join("9-0").with_extension(ending), page).unwrap();
        Sheets::open(folder).unwrap()
    }

    /// Everything transparent but the picture's rectangle.
    fn page(x: u32, colour: [u8; 4]) -> Picture {
        let mut p = Picture::new(32, 16);
        for i in 0..30 {
            p.set_pixel(x + i % 6, 3 + i / 6, colour);
        }
        p
    }

    fn sprites(sheets: Sheets, masks: Option<Sheets>) -> Sprites {
        let place = Placement { offset: [1.0, 2.0], size: [3.0, 2.5], detail: 2.0 };
        let masks = masks.map_or(Masks::None, |m| {
            let pages = Store::all(&m);
            Masks::Sheets(m, pages, Strength::Alpha)
        });
        Sprites { pages: Store::all(&sheets), masks, places: vec![Some(Placed { picture: 0, place }), None], sheets }
    }

    #[test]
    fn loads_pictures_with_masks_from_small_files() {
        let folder = Folder(std::env::temp_dir().join(format!("wusel-hd-sprites-{}", std::process::id())));
        let base = page(9, [230, 255, 255, 255]);
        let dds = |p: &Picture| file(b"DXT5", 32, 16, compress(p).blocks());
        // the mask was cut two pixels further right on the canvas
        let mask = sheet(&folder.0.join("m"), 17, (4, 2), &dds(&page(17, [255, 0, 255, 255])), "dds");
        for (ending, data) in [("dds", dds(&base)), ("png", base.to_png().unwrap())] {
            let s = sprites(sheet(&folder.0.join(ending), 9, (2, 2), &data, ending), Some(mask.clone()));
            let p = s.load(0, 3).unwrap().unwrap();
            assert_eq!(p.place, s.place(0).unwrap());
            let sizes: Vec<_> = p.levels.iter().map(|l| (l.width, l.height)).collect();
            assert_eq!(sizes, [(16, 16), (8, 8), (4, 4)]);
            // 16 bytes a block and half of that for the mask
            assert_eq!(p.bytes(), (16 + 4 + 1) * 24);
            assert_eq!((p.inner.w, p.inner.h), (6, 5));
            let (levels, masks) = p.unpacked().unwrap();
            assert_eq!(levels.iter().map(Vec::len).collect::<Vec<_>>(), [1024, 256, 64]);
            assert_eq!(masks.unwrap().iter().map(Vec::len).collect::<Vec<_>>(), [256, 64, 16]);
            let red = p.picture(Some([200, 10, 10])).unwrap();
            for i in 0..30 {
                let c = red.pixel(i % 6, i / 6);
                let want = if i % 6 < 2 { [230, 255, 255] } else { [200, 10, 10] };
                assert!((0..3).all(|k| c[k].abs_diff(want[k]) < 8), "{ending} {i}: {c:?}");
            }
            // no HD picture: the original is drawn
            assert!(s.load(1, 3).unwrap().is_none() && s.load(99, 3).unwrap().is_none());
        }
        let plain = sprites(sheet(&folder.0.join("dds"), 9, (2, 2), &dds(&base), "dds"), None);
        assert!(plain.load(0, 1).unwrap().unwrap().mask.is_none());
        // damaged pages give errors
        for (ending, data) in [("dds", &dds(&base)[..140]), ("dds", b"DDS "), ("png", b"\x89PNG")] {
            let s = sprites(sheet(&folder.0.join("bad").join(ending), 9, (2, 2), data, ending), None);
            assert!(s.load(0, 3).is_err() && s.load(0, 1).is_err());
        }
    }
}
