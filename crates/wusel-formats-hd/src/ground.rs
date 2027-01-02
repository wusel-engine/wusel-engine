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

/// The pages were made twice as large one by one, and each as a whole: at the edges of the hexagons
/// there is something of the one above or below, and the two sides of a seamless page don't go on in
/// each other any more. Both show up as thin lines in the land. This mends them, and fills the gaps.
pub fn repair(n: usize, page: &mut Picture) {
    if page.width != page.height || page.width < 64 {
        return;
    }
    if BORDER_PAGES.contains(&(n % PER_STRIP as usize)) {
        rows_of_their_own(page);
        fill_gaps(n, page);
    } else {
        join_sides(page);
    }
}

/// The first and the last row of each hexagon have something of the hexagon above or below in them: they
/// become what is beside them. No row further in has any of it. A mirror of several rows would be worse
/// than what it mends: where the picture has lines along its edge, there is a comb of them then.
fn rows_of_their_own(page: &mut Picture) {
    let cell = page.height / 4;
    for top in (0..4).map(|c| c * cell) {
        for x in 0..page.width {
            for (to, from) in [(top, top + 1), (top + cell - 1, top + cell - 2)] {
                let p = page.pixel(x, from);
                page.set_pixel(x, to, p);
            }
        }
    }
}

/// Takes away the step between the last column and the first one, and between the last and the first
/// row: both sides meet in the middle, less and less over a few pixels.
fn join_sides(page: &mut Picture) {
    const OVER: u32 = 4;
    let side = page.width;
    let moved = |p: [u8; 4], by: [f32; 3]| {
        let c = |i: usize| (f32::from(p[i]) + by[i]).round().clamp(0.0, 255.0) as u8;
        [c(0), c(1), c(2), p[3]]
    };
    for across in [true, false] {
        for along in 0..side {
            let at = |n: u32| if across { (n, along) } else { (along, n) };
            let get = |page: &Picture, n: u32| page.pixel(at(n).0, at(n).1);
            let (first, last) = (get(page, 0), get(page, side - 1));
            let half: [f32; 3] = std::array::from_fn(|i| (f32::from(last[i]) - f32::from(first[i])) / 2.0);
            for d in 0..OVER {
                let share = 1.0 - d as f32 / OVER as f32;
                for (n, sign) in [(d, share), (side - 1 - d, -share)] {
                    let p = moved(get(page, n), half.map(|h| h * sign));
                    page.set_pixel(at(n).0, at(n).1, p);
                }
            }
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
    fn sides_go_on_in_each_other() {
        // brighter from left to right and from top to bottom
        let mut p = Picture::new(64, 64);
        for y in 0..64 {
            for x in 0..64 {
                p.set_pixel(x, y, [(x * 2) as u8, (y * 2) as u8, 100, 255]);
            }
        }
        let before = p.clone();
        repair(4, &mut p);
        for n in 0..64 {
            let (left, right) = (p.pixel(0, n), p.pixel(63, n));
            let (top, bottom) = (p.pixel(n, 0), p.pixel(n, 63));
            assert!(left.iter().zip(right).all(|(a, b)| a.abs_diff(b) <= 1), "{n}: {left:?} {right:?}");
            assert!(top.iter().zip(bottom).all(|(a, b)| a.abs_diff(b) <= 1), "{n}: {top:?} {bottom:?}");
        }
        assert!((4..60).all(|y| (4..60).all(|x| p.pixel(x, y) == before.pixel(x, y))), "only the sides change");
    }

    #[test]
    fn hexagons_keep_nothing_of_the_next_one() {
        // a colour for each row of cells, mixed at both sides
        let colour = |y: u32| if [0, 15].contains(&(y % 16)) { 200 } else { (y / 16) as u8 };
        let mut p = Picture::new(64, 64);
        (0..64).for_each(|y| (0..64).for_each(|x| p.set_pixel(x, y, [colour(y), 0, 0, 255])));
        repair(18, &mut p);
        assert!((0..64).all(|y| (0..64).all(|x| p.pixel(x, y)[0] == (y / 16) as u8)));
    }

    #[test]
    fn only_the_outermost_rows_change() {
        let mut p = Picture::new(128, 128);
        (0..128).for_each(|y| (0..128).for_each(|x| p.set_pixel(x, y, [(y % 32) as u8, 0, 0, 255])));
        repair(18, &mut p);
        let rows: Vec<u8> = (32..64).map(|y| p.pixel(16, y)[0]).collect();
        let want: Vec<u8> = (0..32).map(|y: u8| y.clamp(1, 30)).collect();
        assert_eq!(rows, want);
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
