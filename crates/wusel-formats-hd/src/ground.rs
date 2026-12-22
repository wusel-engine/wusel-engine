//! Ground textures: `2#Orig.pak`, `2#SnowOrig.pak` and `2#Old.pak`.
//!
//! Each archive has three strips. Strip 1 holds the ground pages 0 to 21,
//! strip 2 the pages 22 to 43 (the dark ground), one below the other, each
//! 512×512: the 44 pages of [`wusel_formats::landtex`] at twice their size,
//! with the same numbers and the same places inside a page. Strip 0 is of no
//! use: in two archives it is the original's small page set with wrongly read
//! colours, in `Old` a copy of strip 1.
//!
//! The original has two page sets, chosen by the map: 2 (yellow-green grass,
//! snow on the mountains) and 41 (Mission CD 2: dark green grass, lava).
//! `Old` is set 2, `Orig` is set 41, and `SnowOrig` is `Orig` with snow
//! instead of lava (only the pages 16 and 17 differ).

use crate::{
    Error, Result,
    folder::{HdFolder, Size},
    picture::{Picture, Rect},
    sheet::PageData,
};
use wusel_formats::landtex::PAGES;

/// Side of a page in pixels.
pub const PAGE: u32 = 512;
const PER_STRIP: u32 = PAGES as u32 / 2;

/// The pages with the borders between two kinds of ground (and the same 22
/// pages further on, for dark ground): 4×4 hexagons instead of one seamless
/// texture.
pub const BORDER_PAGES: [usize; 10] = [3, 5, 6, 9, 11, 12, 14, 16, 18, 19];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// The normal maps' ground, snow on the mountains.
    Old,
    /// The Mission CD 2 ground with lava on the mountains.
    Lava,
    /// The Mission CD 2 ground with snow on the mountains.
    Snow,
}

impl Look {
    /// The name in the file name and in the settings (`TERRAIN`).
    pub fn variant(self) -> &'static str {
        match self {
            Self::Old => "Old",
            Self::Lava => "Orig",
            Self::Snow => "SnowOrig",
        }
    }

    pub fn from_variant(name: &str) -> Option<Self> {
        [Self::Old, Self::Lava, Self::Snow].into_iter().find(|l| l.variant() == name)
    }

    /// The look nearest to the original for a map with page set 2 or 41.
    pub fn of_map(texture_set: u32) -> Self {
        if texture_set == 41 { Self::Lava } else { Self::Old }
    }
}

pub struct Ground {
    strips: [PageData; 2],
}

impl Ground {
    /// Reads both strips (`Old` about 12 MB of blocks, the others PNG).
    pub fn open(folder: &HdFolder, look: Look) -> Result<Self> {
        let pak = folder
            .pak(2, Size::Full, false, Some(look.variant()))
            .or_else(|_| folder.pak(2, Size::Lite, false, Some(look.variant())))?;
        let strip = |n: u32| {
            let e = pak.pictures.get(&n).ok_or_else(|| Error::Invalid("ground strip missing".into()))?;
            PageData::parse(pak.read(e)?)
        };
        // the strips are independent, and unpacking them takes most of the time
        let (a, b) = std::thread::scope(|s| {
            let a = s.spawn(|| strip(1));
            (strip(2), a.join())
        });
        let b = b.unwrap_or_else(|_| Err(Error::Invalid("ground strip unreadable".into())));
        Self::new([b?, a?])
    }

    pub fn new(strips: [PageData; 2]) -> Result<Self> {
        if strips.iter().any(|s| s.size() != (PAGE, PAGE * PER_STRIP)) {
            return Err(Error::Invalid("ground strip of unexpected size".into()));
        }
        Ok(Self { strips })
    }

    /// Page `n` (0 to 43) as RGBA.
    pub fn page(&self, n: usize) -> Result<Picture> {
        let strip = self.strips.get(n / PER_STRIP as usize).ok_or_else(|| Error::Invalid(format!("ground page {n}")))?;
        let r = Rect { x: 0, y: n as u32 % PER_STRIP * PAGE, w: PAGE, h: PAGE };
        match strip {
            PageData::Blocks(d) => d.decode_rect(r),
            PageData::Rgba(p) => p.crop(r),
        }
    }

    /// The compressed blocks of page `n`, where the file has them (`Old`).
    pub fn blocks(&self, n: usize) -> Option<&[u8]> {
        match self.strips.get(n / PER_STRIP as usize)? {
            PageData::Blocks(d) => {
                let len = d.bytes_per_row() * (PAGE / 4) as usize;
                let start = n % PER_STRIP as usize * len;
                d.blocks().get(start..start + len)
            }
            PageData::Rgba(_) => None,
        }
    }
}

/// Between the hexagons of the [`BORDER_PAGES`] there is magenta, blue or
/// black, which shows up as thin lines as soon as pixels are averaged (linear
/// filter, smaller levels). This paints the gaps with the hexagons' own edge.
/// Other pages stay as they are.
pub fn fill_gaps(n: usize, page: &mut Picture) {
    let cell = page.width / 4;
    if !BORDER_PAGES.contains(&(n % PER_STRIP as usize)) || cell < 4 || page.height < page.width {
        return;
    }
    for y in 0..page.width {
        // the hexagon's left edge runs from a quarter in, to the border at
        // half height, and back; the pixel beside the edge is mixed already
        let inset = (2 * (y % cell) + 1).abs_diff(cell) / 4 + 1;
        for c in 0..4 {
            let (left, right) = (c * cell + inset, (c + 1) * cell - 1 - inset);
            let (a, b) = (page.pixel(left, y), page.pixel(right, y));
            for x in 0..inset {
                page.set_pixel(c * cell + x, y, a);
                page.set_pixel((c + 1) * cell - 1 - x, y, b);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dds::{Dds, file};

    #[test]
    fn pages_come_from_their_strip() {
        let mut one = Picture::new(PAGE, PAGE * PER_STRIP);
        one.set_pixel(3, 5 * PAGE + 1, [1, 2, 3, 255]);
        // second strip compressed: every block of page 23 is white
        let row = (PAGE / 4 * PAGE / 4 * 16) as usize;
        let mut blocks = vec![0; row * PER_STRIP as usize];
        blocks[row..2 * row].fill(255);
        let two = Dds::parse(file(b"DXT5", PAGE, PAGE * PER_STRIP, &blocks)).unwrap();
        let g = Ground::new([PageData::Rgba(one), PageData::Blocks(two)]).unwrap();
        assert_eq!(g.page(5).unwrap().pixel(3, 1), [1, 2, 3, 255]);
        assert_eq!(g.page(23).unwrap().pixel(0, 0), [255; 4]);
        assert_eq!(g.page(24).unwrap().pixel(0, 0), [0; 4]);
        assert!(g.page(44).is_err() && g.blocks(44).is_none() && g.blocks(5).is_none());
        assert!(g.blocks(23).unwrap().iter().all(|&b| b == 255));
        assert_eq!(g.blocks(43).unwrap().len(), row);
        assert!(Ground::new([PageData::Rgba(Picture::new(8, 8)), PageData::Rgba(Picture::new(8, 8))]).is_err());
    }

    #[test]
    fn border_pages_are_those_with_transitions() {
        let mut pages: Vec<usize> = (0..=255u8)
            .flat_map(|a| (0..=255u8).filter_map(move |b| wusel_formats::landtex::transition(a, b)))
            .map(|t| t.page as usize)
            .collect();
        pages.sort();
        pages.dedup();
        assert_eq!(pages, BORDER_PAGES);
    }

    #[test]
    fn gaps_take_the_colour_beside_them() {
        let magenta = [255, 0, 255, 255];
        let mut p = Picture::new(64, 64);
        for y in 0..64u32 {
            for x in 0..64 {
                // hexagons of 16 pixels
                let inset = (2 * (y % 16) + 1).abs_diff(16) as f32 / 4.0;
                let inside = (x % 16) as f32 + 0.5 > inset && (x % 16) as f32 + 0.5 < 16.0 - inset;
                p.set_pixel(x, y, if inside { [x as u8 / 16, 9, 9, 255] } else { magenta });
            }
        }
        let before = p.clone();
        fill_gaps(4, &mut p); // seamless water
        assert_eq!(p, before);
        fill_gaps(3, &mut p);
        for (i, c) in p.rgba.chunks_exact(4).enumerate() {
            assert_eq!(c, [(i % 64 / 16) as u8, 9, 9, 255], "pixel {i}");
        }
    }
}
