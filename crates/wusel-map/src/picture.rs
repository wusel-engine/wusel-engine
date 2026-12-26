// SPDX-License-Identifier: GPL-3.0-or-later

//! A simple picture of the whole map for lists and previews: the colour of
//! the terrain, lit by the slope.

use crate::Result;
use crate::doc::{Document, Game};
use crate::light;
use crate::terrain::{Table, layer_of};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    /// Red, green and blue of every pixel, row by row.
    pub rgb: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// Column and row of the map are column and row of the picture.
    Square,
    /// As the map lies in the game: slanted maps become a parallelogram on
    /// black.
    Slanted,
}

/// Colours by terrain number; grey for terrains nobody knows.
pub fn colours(doc: &Document) -> Vec<[u8; 3]> {
    use wusel_formats_s2::terrain::Landscape;
    let mut out = vec![[128; 3]; 256];
    match doc.ground() {
        Game::S3 | Game::S4 => {
            for t in Table::of(doc.ground()).map_or(&[][..], |t| &t.terrains) {
                out[t.id as usize] = t.colour;
            }
        }
        Game::S2 => {
            for t in Landscape::from_map(doc.landscape()).map_or(&[][..], |l| l.terrains()) {
                out[t.id as usize] = t.minimap;
            }
        }
        Game::S1 => out[..16].copy_from_slice(&crate::s1::COLOURS),
        Game::Widelands => {
            out.resize(doc.terrains().len().max(out.len()), [128; 3]);
            for (c, t) in out.iter_mut().zip(crate::wl::terrains(doc)) {
                *c = t.map_or(*c, |t| t.colour);
            }
        }
    }
    out
}

/// The colour of one point.
fn point(doc: &Document, colours: &[[u8; 3]], i: usize) -> [i32; 3] {
    let of = |second| colours.get(doc.get(layer_of(second), i) as usize).copied().unwrap_or([128; 3]);
    let a = of(false).map(i32::from);
    let base = if doc.ground().has_triangles() {
        let b = of(true).map(i32::from);
        [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2, (a[2] + b[2]) / 2]
    } else {
        a
    };
    let lit = light::relative(doc, i);
    base.map(|c| (c * (256 + lit) / 256).clamp(0, 255))
}

/// Draws the map no larger than `side` in both directions; one pixel per
/// point at most.
pub fn render(doc: &Document, side: usize, layout: Layout) -> Picture {
    let (w, h) = doc.size();
    let (w, h) = (w as usize, h as usize);
    let slanted = layout == Layout::Slanted && doc.ground().is_slanted();
    // (land without an edge fills the picture all the same)
    let round = slanted && doc.grid().wraps;
    let full = if slanted && !round { w + h / 2 } else { w };
    let scale = |n: usize| (n * side.max(1) / full.max(h)).clamp(1, n);
    let (width, height) =
        if full.max(h) <= side { (full, h) } else { (scale(full), scale(h)) };
    let colours = colours(doc);
    // the average of all points that fall on a pixel
    let mut sums = vec![[0i32; 4]; width * height];
    // of a large map a few points for each pixel tell as much as all of them
    let every = (full.max(h) / side.max(1) / 2).max(1);
    for y in (0..h).step_by(every) {
        for x in (0..w).step_by(every) {
            let px = match slanted {
                true if round => (x + y.div_ceil(2) * (w - 1)) % w,
                true => x + (h - 1 - y) / 2,
                false => x,
            };
            let c = point(doc, &colours, y * w + x);
            let s = &mut sums[y * height / h * width + px * width / full];
            for k in 0..3 {
                s[k] += c[k];
            }
            s[3] += 1;
        }
    }
    let rgb = sums.iter().flat_map(|s| [s[0], s[1], s[2]].map(|c| (c / s[3].max(1)) as u8)).collect();
    Picture { width, height, rgb }
}

impl Picture {
    pub fn png(&self) -> Result<Vec<u8>> {
        let mut out = Vec::new();
        let mut e = png::Encoder::new(&mut out, self.width as u32, self.height as u32);
        e.set_color(png::ColorType::Rgb);
        e.set_depth(png::BitDepth::Eight);
        e.write_header()
            .and_then(|mut w| w.write_image_data(&self.rgb))
            .map_err(|e| crate::Error::Invalid(e.to_string()))?;
        Ok(out)
    }

    pub fn at(&self, x: usize, y: usize) -> [u8; 3] {
        let i = (y.min(self.height - 1) * self.width + x.min(self.width - 1)) * 3;
        [self.rgb[i], self.rgb[i + 1], self.rgb[i + 2]]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes() {
        let d = Document::new(Game::S4, 0, 64, 64).unwrap();
        let p = render(&d, 256, Layout::Square);
        assert_eq!((p.width, p.height), (64, 64));
        assert!(p.at(5, 5)[2] > p.at(5, 5)[0], "the sea is blue");
        let p = render(&d, 32, Layout::Square);
        assert_eq!((p.width, p.height, p.rgb.len()), (32, 32, 32 * 32 * 3));
        let p = render(&d, 96, Layout::Slanted);
        assert_eq!((p.width, p.height), (96, 64));
        assert_eq!(p.at(0, 0), [0; 3]);
        assert!(p.png().unwrap().starts_with(b"\x89PNG"));
        let d = Document::new(Game::S2, 0, 32, 64).unwrap();
        let p = render(&d, 32, Layout::Square);
        assert_eq!((p.width, p.height), (16, 32));
        assert!(p.at(5, 5)[1] > p.at(5, 5)[2], "the meadow is green");
    }
}
