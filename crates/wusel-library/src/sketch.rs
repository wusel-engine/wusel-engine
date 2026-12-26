// SPDX-License-Identifier: GPL-3.0-or-later

//! A tiny copy of a map's land, small enough to come with the list. It is
//! drawn by `wusel-catalog` in the same colours as the previews of installed
//! maps, so no picture of anybody else is needed.

use base64::prelude::{BASE64_STANDARD, Engine as _};
use std::collections::HashMap;
use std::io::{Read, Write};
use wusel_catalog::{Cell, Grid, Ground, Picture, Start, Surface};

/// Points along the longer side.
pub const SIDE: usize = 64;
/// Points of the largest maps, in each direction.
const MAX_MAP: usize = i16::MAX as usize;
const VERSION: u8 = 1;
/// Steps of height that are kept, from 0 to the top of the map, and how dense
/// forests are.
const HEIGHTS: u32 = 16;
const DENSE: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Point {
    surface: Surface,
    height: u8,
    /// 0 to [`DENSE`].
    trees: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Sketch {
    /// The map's own size in cells.
    width: usize,
    height: usize,
    grid: Grid,
    shelf: u8,
    relief: f32,
    columns: usize,
    /// The highest point.
    top: u8,
    points: Vec<Point>,
    /// In cells of the map.
    starts: Vec<Start>,
}

impl Sketch {
    pub fn of(ground: &Ground) -> Sketch {
        let (width, height) = (ground.width.max(1), ground.height().max(1));
        // as seen from above, so that points are about square
        let rows_wide = height as f32 * ground.row_height();
        let step = (width as f32).max(rows_wide) / SIDE as f32;
        let columns = ((width as f32 / step).round() as usize).clamp(1, SIDE).min(width);
        let rows = ((rows_wide / step).round() as usize).clamp(1, SIDE).min(height);
        let full = full_forest(ground.grid);
        let mut points = Vec::with_capacity(columns * rows);
        for r in 0..rows {
            for c in 0..columns {
                let (x0, x1) = (c * width / columns, (c + 1) * width / columns);
                let (y0, y1) = (r * height / rows, (r + 1) * height / rows);
                let mut count = [0u32; Surface::COUNT];
                let (mut tall, mut trees, mut all) = (0u32, 0u32, 0u32);
                for y in y0..y1 {
                    for cell in &ground.cells[y * width + x0..y * width + x1] {
                        count[cell.surface as usize] += 1;
                        tall += cell.height as u32;
                        trees += cell.tree as u32;
                        all += 1;
                    }
                }
                // Coasts are lined with beach everywhere: only a wide one counts.
                count[Surface::Beach as usize] /= 2;
                let most = (0..Surface::COUNT).max_by_key(|&i| (count[i], Surface::COUNT - i)).unwrap_or(0);
                let share = trees as f32 / all.max(1) as f32 / full;
                points.push(Point {
                    surface: Surface::ALL[most],
                    height: (tall / all.max(1)) as u8,
                    trees: (share * DENSE as f32).round().min(DENSE as f32) as u8,
                });
            }
        }
        let (grid, shelf, relief) = (ground.grid, ground.shelf, ground.relief);
        let (top, starts) = (0, ground.starts.clone());
        let mut sketch = Sketch { width, height, grid, shelf, relief, columns, top, points, starts };
        sketch.round();
        sketch
    }

    /// To what the text form can hold.
    fn round(&mut self) {
        for p in self.points.iter_mut().filter(|p| p.surface.is_water()) {
            (p.height, p.trees) = (0, 0);
        }
        self.top = self.points.iter().map(|p| p.height).max().unwrap_or(0);
        for i in 0..self.points.len() {
            self.points[i].height = self.height_of(self.step_of(self.points[i].height));
        }
        self.relief = (self.relief * 100.0).round() / 100.0;
        for s in &mut self.starts {
            (s.x, s.y) = (s.x.floor(), s.y.floor());
        }
    }

    fn step_of(&self, height: u8) -> u8 {
        let top = self.top.max(1) as u32;
        ((height as u32 * (HEIGHTS - 1) + top / 2) / top) as u8
    }

    fn height_of(&self, step: u8) -> u8 {
        (step as u32 * self.top as u32 / (HEIGHTS - 1)).min(255) as u8
    }

    fn rows(&self) -> usize {
        self.points.len() / self.columns
    }

    /// Width divided by height of a picture without empty borders.
    pub fn aspect(&self) -> f32 {
        self.empty(self.width, self.height).aspect()
    }

    fn empty(&self, width: usize, height: usize) -> Ground {
        Ground {
            width,
            cells: vec![Cell::default(); width * height],
            grid: self.grid,
            starts: Vec::new(),
            shelf: self.shelf,
            relief: self.relief,
        }
    }

    /// Draws it, a few milliseconds: keep the picture, or ask
    /// [`Library::preview`](crate::Library::preview), which does it in the
    /// background.
    pub fn picture(&self, width: u32, height: u32) -> Picture {
        self.ground(width.max(height) as usize).picture(width, height)
    }

    /// The land again, with round shapes between the points kept.
    fn ground(&self, wanted: usize) -> Ground {
        let (columns, rows) = (self.columns, self.rows());
        let w = wanted.clamp(columns, columns * 8).min(self.width).max(1);
        let h = (self.height * w).div_ceil(self.width).max(1);
        // two rows belong together in Settlers II
        let (w, h) = if self.grid == Grid::Triangles { (w.next_multiple_of(2), h.next_multiple_of(2)) } else { (w, h) };
        let part = w as f32 / self.width as f32;
        let mut ground = self.empty(w, h);
        ground.shelf = ((self.shelf as f32 * part).round() as u8).max(1);
        // Cells are larger than in the map, but their heights are averages:
        // together that gives slopes much like the map's own.
        let round = self.grid == Grid::Triangles;
        let near = |i: i64, n: usize| if round { i.rem_euclid(n as i64) } else { i.clamp(0, n as i64 - 1) } as usize;
        let full = full_forest(self.grid);
        for y in 0..h {
            for x in 0..w {
                // a little unrest, so that coasts are no straight lines
                let (n1, n2, n3) = (noise(x, y, 1), noise(x, y, 2), noise(x, y, 3));
                let u = (x as f32 + 0.5) * columns as f32 / w as f32 - 0.5;
                let v = (y as f32 + 0.5) * rows as f32 / h as f32 - 0.5;
                let corners = |u: f32, v: f32| {
                    let (c, r) = (u.floor(), v.floor());
                    let (a, b) = (u - c, v - r);
                    let at = |c: i64, r: i64| self.points[near(r, rows) * columns + near(c, columns)];
                    let (c, r) = (c as i64, r as i64);
                    [
                        (at(c, r), (1.0 - a) * (1.0 - b)),
                        (at(c + 1, r), a * (1.0 - b)),
                        (at(c, r + 1), (1.0 - a) * b),
                        (at(c + 1, r + 1), a * b),
                    ]
                };
                let shaken = corners(u + (n1 - 0.5) * 0.3, v + (n2 - 0.5) * 0.3);
                let weight = |s: Surface| shaken.iter().filter(|c| c.0.surface == s).map(|c| c.1).sum::<f32>();
                let mut best = shaken[0].0.surface;
                for (p, _) in &shaken[1..] {
                    if weight(p.surface) > weight(best) {
                        best = p.surface;
                    }
                }
                let smooth = corners(u, v);
                let height: f32 = smooth.iter().map(|(p, k)| p.height as f32 * k).sum();
                let trees: f32 = smooth.iter().map(|(p, k)| p.trees as f32 * k).sum();
                ground.cells[y * w + x] = Cell {
                    surface: best,
                    height: height as u8,
                    tree: !best.is_water() && n3 < trees / DENSE as f32 * full,
                };
            }
        }
        let place = |s: &Start| Start { player: s.player, x: s.x * part, y: s.y * h as f32 / self.height as f32 };
        ground.starts = self.starts.iter().map(place).collect();
        ground
    }

    /// The form in the list: packed bytes as base64.
    pub fn to_text(&self) -> String {
        let mut b = vec![VERSION, grid_number(self.grid), self.columns as u8, self.rows() as u8];
        b.extend((self.width as u16).to_le_bytes());
        b.extend((self.height as u16).to_le_bytes());
        b.extend([self.shelf, (self.relief * 100.0).round() as u8, self.top, self.starts.len().min(255) as u8]);
        for s in self.starts.iter().take(255) {
            b.push(s.player);
            b.extend((s.x as u16).to_le_bytes());
            b.extend((s.y as u16).to_le_bytes());
        }
        b.extend(self.points.iter().map(|p| p.surface as u8 | p.trees << 4));
        // differences pack better than heights
        let mut before = 0u8;
        for p in &self.points {
            let h = self.step_of(p.height);
            b.push(h.wrapping_sub(before) % HEIGHTS as u8);
            before = h;
        }
        let mut z = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
        // writing into memory cannot fail
        _ = z.write_all(&b);
        BASE64_STANDARD.encode(z.finish().unwrap_or_default())
    }

    /// `None` for anything that is not a sketch of this version.
    pub fn from_text(text: &str) -> Option<Sketch> {
        const MOST: usize = 12 + 255 * 5 + 2 * SIDE * SIDE;
        if text.len() > 2 * MOST {
            return None;
        }
        let packed = BASE64_STANDARD.decode(text).ok()?;
        let mut b = Vec::new();
        flate2::read::DeflateDecoder::new(&packed[..]).take(MOST as u64 + 1).read_to_end(&mut b).ok()?;
        let head: [u8; 12] = b.get(..12)?.try_into().ok()?;
        let [version, grid, columns, rows, w0, w1, h0, h1, shelf, relief, top, starts] = head;
        let (columns, rows) = (columns as usize, rows as usize);
        let (width, height) = (u16::from_le_bytes([w0, w1]) as usize, u16::from_le_bytes([h0, h1]) as usize);
        let sizes = (1..=SIDE).contains(&columns) && (1..=SIDE).contains(&rows);
        if version != VERSION || !sizes || !(columns..=MAX_MAP).contains(&width) || !(rows..=MAX_MAP).contains(&height) {
            return None;
        }
        let grid = [Grid::Skewed, Grid::Triangles, Grid::Square].into_iter().find(|&g| grid_number(g) == grid)?;
        let (starts, rest) = b[12..].split_at_checked(starts as usize * 5)?;
        let (land, heights) = rest.split_at_checked(columns * rows)?;
        if heights.len() != land.len() {
            return None;
        }
        let place = |s: &[u8]| Start {
            player: s[0],
            x: u16::from_le_bytes([s[1], s[2]]) as f32,
            y: u16::from_le_bytes([s[3], s[4]]) as f32,
        };
        let starts = starts.chunks_exact(5).map(place).filter(|s| s.x < width as f32 && s.y < height as f32);
        let (starts, relief, points) = (starts.collect(), relief as f32 / 100.0, Vec::with_capacity(land.len()));
        let mut sketch = Sketch { width, height, grid, shelf: shelf.min(32), relief, columns, top, points, starts };
        let mut step = 0u8;
        for (&l, &h) in land.iter().zip(heights) {
            step = step.wrapping_add(h) % HEIGHTS as u8;
            let (surface, trees) = (Surface::ALL[(l & 15) as usize], (l >> 4).min(DENSE as u8));
            sketch.points.push(Point { surface, height: sketch.height_of(step), trees });
        }
        Some(sketch)
    }
}

fn grid_number(grid: Grid) -> u8 {
    match grid {
        Grid::Skewed => 0,
        Grid::Triangles => 1,
        Grid::Square => 2,
    }
}

/// The share of cells with a tree that makes a dense forest in a preview.
fn full_forest(grid: Grid) -> f32 {
    if grid == Grid::Triangles { 0.55 } else { 0.037 }
}

/// 0 to 1, always the same for a place.
fn noise(x: usize, y: usize, salt: u32) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77) ^ salt.wrapping_mul(0xc2b2_ae3d);
    n = (n ^ n >> 15).wrapping_mul(0x2c1b_3c6d);
    n = (n ^ n >> 12).wrapping_mul(0x297a_2d39);
    ((n ^ n >> 15) & 0xffff) as f32 / 65536.0
}

/// All sketches by the id of their entry: the second file of the list.
pub fn read_all(packed: &[u8]) -> Option<HashMap<String, String>> {
    #[derive(serde::Deserialize)]
    struct All {
        sketches: HashMap<String, String>,
    }
    let mut text = Vec::new();
    flate2::read::GzDecoder::new(packed).take(MAX_FILE + 1).read_to_end(&mut text).ok()?;
    if text.len() as u64 > MAX_FILE {
        return None;
    }
    Some(serde_json::from_slice::<All>(&text).ok()?.sketches)
}

/// Unpacked; 20,000 maps have about 30 MB.
const MAX_FILE: u64 = 64 << 20;

#[cfg(test)]
mod tests {
    use super::*;

    fn island(grid: Grid, width: usize, height: usize) -> Ground {
        let cell = |i: usize| {
            let (x, y) = ((i % width) as f32 / width as f32 - 0.5, (i / width) as f32 / height as f32 - 0.5);
            let far = (x * x + y * y).sqrt();
            Cell {
                surface: if far > 0.4 { Surface::Water } else { Surface::Grass },
                height: if far > 0.4 { 0 } else { ((0.4 - far) * 300.0) as u8 },
                tree: far < 0.1,
            }
        };
        let starts = vec![Start { player: 2, x: width as f32 / 2.0, y: height as f32 / 2.0 }];
        let cells = (0..width * height).map(cell).collect();
        Ground { width, cells, grid, starts, shelf: 12, relief: 0.12 }
    }

    #[test]
    fn text_and_back() {
        for (grid, w, h) in [(Grid::Skewed, 640, 640), (Grid::Triangles, 256, 96), (Grid::Square, 10, 300)] {
            let s = Sketch::of(&island(grid, w, h));
            let text = s.to_text();
            assert!(text.len() < 4000, "{}", text.len());
            assert_eq!(Sketch::from_text(&text).as_ref(), Some(&s));
            let p = s.picture(120, 80);
            assert_eq!(p.rgba.len(), 120 * 80 * 4);
            assert_eq!(p.starts.len(), 1);
            assert_eq!(p.starts[0].player, 2);
        }
    }

    #[test]
    fn close_to_the_real_preview() {
        for grid in [Grid::Skewed, Grid::Triangles] {
            let ground = island(grid, 512, 512);
            let (a, b) = (ground.picture(100, 100), Sketch::of(&ground).picture(100, 100));
            let sum: u64 = a.rgba.iter().zip(&b.rgba).map(|(a, b)| a.abs_diff(*b) as u64).sum();
            let mean = sum as f32 / a.rgba.len() as f32;
            assert!(mean < 12.0, "{grid:?}: {mean}");
            let (a, b) = (a.starts[0], b.starts[0]);
            assert!((a.x - b.x).abs() < 2.0 && (a.y - b.y).abs() < 2.0, "{a:?} {b:?}");
        }
    }

    #[test]
    fn broken_texts_are_refused() {
        let good = Sketch::of(&island(Grid::Skewed, 200, 200)).to_text();
        assert_eq!(Sketch::from_text(""), None);
        assert_eq!(Sketch::from_text("!!!!"), None);
        assert_eq!(Sketch::from_text(&"A".repeat(1 << 20)), None);
        // every single damaged letter: no panic, and what is accepted can be drawn
        for i in (0..good.len()).step_by(7) {
            let mut bad = good.clone().into_bytes();
            bad[i] = if bad[i] == b'A' { b'z' } else { b'A' };
            if let Some(s) = Sketch::from_text(&String::from_utf8(bad).unwrap()) {
                s.picture(20, 20);
            }
        }
        for n in (0..good.len()).step_by(11) {
            assert_eq!(Sketch::from_text(&good[..n]), None);
        }
    }
}
