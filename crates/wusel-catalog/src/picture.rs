// SPDX-License-Identifier: GPL-3.0-or-later

//! A small picture of a map's land, in the same colours for all games.

use crate::ground::{Cell, Grid, Ground, Start, Surface};
use crate::{FORMATS, format_of};
use std::path::Path;

/// The largest width and height of a picture.
pub const MAX_SIZE: u32 = 1024;

#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    /// Red, green, blue, opacity; clear around the land. Not premultiplied.
    pub rgba: Vec<u8>,
    /// Start positions in pixels.
    pub starts: Vec<Start>,
}

/// A picture of a map file (also of a Settlers IV random map by its name,
/// `RD_…`). The land keeps its proportions and stands in the middle; for a
/// picture without empty borders ask [`Ground::aspect`] first.
pub fn preview(path: &Path, width: u32, height: u32) -> Result<Picture, String> {
    Ok(ground_of(path)?.picture(width, height))
}

fn ground_of(path: &Path) -> Result<Ground, String> {
    let ours = wusel_mapkeys::MapKey::from_path(path).is_none() && wusel_game::randmap::key_of_name(&path.to_string_lossy()).is_some();
    let random = ours && !path.exists();
    let format = if random { FORMATS.iter().find(|f| f.source == "s4") } else { format_of(path, &FORMATS) };
    (format.ok_or("not a map")?.ground)(path, true)
}

/// The whole land without empty borders, its longer side so many pixels: a picture to point at
/// ([`crate::Layout`]).
pub fn whole(path: &Path, most: u32) -> Result<Picture, String> {
    Ok(ground_of(path)?.whole(most))
}

impl Ground {
    /// All of it without empty borders, see [`whole`].
    pub fn whole(&self, most: u32) -> Picture {
        let (most, aspect) = (most.clamp(1, MAX_SIZE) as f32, self.aspect());
        let (w, h) = if aspect > 1.0 { (most, most / aspect) } else { (most * aspect, most) };
        self.picture(w.round() as u32, h.round() as u32)
    }
}

type Rgb = [f32; 3];

const DEEP: Rgb = [28.0, 62.0, 104.0];
const SHALLOW: Rgb = [92.0, 152.0, 172.0];
const MOOR_DEEP: Rgb = [38.0, 46.0, 40.0];
const MOOR_SHALLOW: Rgb = [84.0, 92.0, 66.0];
const FOREST: Rgb = [40.0, 72.0, 38.0];
const ROCK_HIGH: Rgb = [176.0, 168.0, 158.0];

fn colour(s: Surface) -> Rgb {
    match s {
        Surface::Water => DEEP,
        Surface::Moor => MOOR_DEEP,
        Surface::River => [82.0, 138.0, 164.0],
        Surface::Beach => [214.0, 194.0, 142.0],
        Surface::Grass => [112.0, 146.0, 66.0],
        Surface::Dry => [156.0, 160.0, 82.0],
        Surface::Desert => [216.0, 184.0, 120.0],
        Surface::Swamp => [94.0, 104.0, 62.0],
        Surface::Mud => [122.0, 98.0, 70.0],
        Surface::Mountain => [128.0, 114.0, 100.0],
        Surface::Snow => [240.0, 244.0, 248.0],
        Surface::Ice => [172.0, 206.0, 224.0],
        Surface::Tundra => [184.0, 192.0, 186.0],
        Surface::Waste => [118.0, 102.0, 84.0],
        Surface::Lava => [206.0, 76.0, 34.0],
        Surface::Dark => [74.0, 62.0, 84.0],
    }
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

impl Ground {
    /// Where the land stands in a picture of this size: pixels per cell, and how far from the left and from the top.
    pub(crate) fn placed(&self, width: u32, height: u32) -> (f32, f32, f32) {
        let (ext_w, ext_h) = self.extent();
        let scale = (width as f32 / ext_w).min(height as f32 / ext_h.max(1.0));
        (scale, (width as f32 - ext_w * scale) / 2.0, (height as f32 - ext_h * scale) / 2.0)
    }

    /// Draws the land; width and height at most [`MAX_SIZE`].
    pub fn picture(&self, width: u32, height: u32) -> Picture {
        let (width, height) = (width.clamp(1, MAX_SIZE), height.clamp(1, MAX_SIZE));
        let ext_w = self.extent().0;
        let (scale, left, top) = self.placed(width, height);
        let row_height = self.row_height();

        let view = View { ground: self, colours: self.colours(), scale, left, top };
        let mut rgba = vec![0; (width * height * 4) as usize];
        in_bands(&mut rgba, width as usize * 4, |y, line| view.line(y, line));

        let starts = self.starts.iter().map(|s| Start {
            player: s.player,
            x: left + (s.x + self.shift(s.y)).min(ext_w) * scale,
            y: top + s.y * row_height * scale,
        });
        Picture { width, height, rgba, starts: starts.collect() }
    }

    /// The colour of every cell.
    fn colours(&self) -> Vec<[u8; 3]> {
        let (w, h) = (self.width, self.height());
        let coast = self.coast_distance();
        let forest = self.forest();
        let palette = Palette::new(self);
        // Where a cell is small, single steps of height would look like noise.
        let span = self.steps();
        let mut out = vec![[0u8; 3]; w * h];
        in_bands(&mut out, w, |y, line| {
            // the cells at the edge have no neighbour on one side
            let rows = [y.saturating_sub(span), y, (y + span).min(h - 1)].map(|y| &self.cells[y * w..][..w]);
            let (coast, forest) = (&coast[y * w..][..w], &forest[y * w..][..w]);
            for (x, c) in line.iter_mut().enumerate() {
                let cell = rows[1][x];
                if cell.surface.is_water() {
                    *c = palette.water[(cell.surface == Surface::Moor) as usize][coast[x] as usize];
                    continue;
                }
                // the light comes from the upper left
                let height = |row: usize, x: usize| rows[row][x].height as i32;
                let across = height(1, (x + span).min(w - 1)) - height(1, x.saturating_sub(span));
                let slope = across + height(2, x) - height(0, x);
                *c = palette.land(cell, forest[x], slope);
            }
        });
        out
    }

    /// How many cells in each direction belong together.
    fn steps(&self) -> usize {
        if self.grid == Grid::Triangles { 1 } else { 2 }
    }

    /// Steps from each cell to the nearest land, at most `shelf`.
    fn coast_distance(&self) -> Vec<u8> {
        let (w, h) = (self.width, self.height());
        let mut d: Vec<u8> = self.cells.iter().map(|c| if c.surface.is_water() { self.shelf } else { 0 }).collect();
        // once down and once up: each cell learns from the neighbours before it
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                if d[i] > 0 {
                    let up = if y > 0 { d[i - w] } else { self.shelf };
                    let left = if x > 0 { d[i - 1] } else { self.shelf };
                    let diagonal = if x > 0 && y > 0 { d[i - w - 1] } else { self.shelf };
                    d[i] = d[i].min(up.min(left).min(diagonal).saturating_add(1));
                }
            }
        }
        for y in (0..h).rev() {
            for x in (0..w).rev() {
                let i = y * w + x;
                if d[i] > 0 {
                    let down = if y + 1 < h { d[i + w] } else { self.shelf };
                    let right = if x + 1 < w { d[i + 1] } else { self.shelf };
                    let diagonal = if x + 1 < w && y + 1 < h { d[i + w + 1] } else { self.shelf };
                    d[i] = d[i].min(down.min(right).min(diagonal).saturating_add(1));
                }
            }
        }
        d
    }

    /// How much forest covers a cell (0 to [`DENSE`]). Single points with trees
    /// look like noise, so each tree counts for the cells around it.
    fn forest(&self) -> Vec<u8> {
        let (w, h) = (self.width, self.height());
        // In III and IV a tree stands in several cells' distance of the next.
        let (radius, weight) = if self.grid == Grid::Triangles { (1, 1) } else { (4, 2) };
        let mut across = vec![0u8; w * h];
        for (line, cells) in across.chunks_exact_mut(w).zip(self.cells.chunks_exact(w)) {
            if !cells.iter().any(|c| c.tree) {
                continue;
            }
            for (x, _) in cells.iter().enumerate().filter(|(_, c)| c.tree) {
                line[x.saturating_sub(radius)..(x + radius + 1).min(w)].iter_mut().for_each(|n| *n += 1);
            }
        }
        let mut out = vec![0u8; w * h];
        in_bands(&mut out, w, |y, line| {
            for row in y.saturating_sub(radius)..(y + radius + 1).min(h) {
                line.iter_mut().zip(&across[row * w..]).for_each(|(n, a)| *n += a);
            }
            line.iter_mut().for_each(|n| *n = (*n * weight).min(DENSE as u8));
        });
        out
    }
}

/// All colours a map can have, mixed once: there are a million cells, but
/// few different ones.
struct Palette {
    /// Clear and moor water by the distance to the coast.
    water: [Vec<[u8; 3]>; 2],
    /// By ground (mountains by their height, too), forest and slope.
    land: Vec<[u8; 3]>,
}

/// Mountains have this many shades from their foot to the top.
const PEAKS: usize = 16;
/// How dense a forest is: 0 to this.
const DENSE: usize = 5;
/// Slopes steeper than this look the same.
const STEEP: i32 = 31;
const SLOPES: usize = 2 * STEEP as usize + 1;

impl Palette {
    fn new(g: &Ground) -> Self {
        let water = [(SHALLOW, DEEP), (MOOR_SHALLOW, MOOR_DEEP)].map(|(shallow, deep)| {
            let far = |d: u8| (d as f32 / g.shelf.max(1) as f32).sqrt();
            (0..=g.shelf).map(|d| mix(shallow, deep, far(d)).map(|v| v as u8)).collect()
        });
        let mut land = Vec::with_capacity((Surface::COUNT + PEAKS) * (DENSE + 1) * SLOPES);
        for ground in 0..Surface::COUNT + PEAKS {
            let bare = match ground.checked_sub(Surface::COUNT) {
                Some(peak) => {
                    let height = (peak as f32 + 0.5) * (256 / PEAKS) as f32;
                    mix(colour(Surface::Mountain), ROCK_HIGH, (height * g.relief / 24.0).min(1.0))
                }
                None => colour(Surface::ALL[ground]),
            };
            for forest in 0..=DENSE {
                let rgb = mix(bare, FOREST, forest as f32 / DENSE as f32 * 0.85);
                for slope in -STEEP..=STEEP {
                    let light = 1.0 + (slope as f32 * g.relief / g.steps() as f32 * 0.65).clamp(-0.38, 0.3);
                    land.push(rgb.map(|v| (v * light).min(255.0) as u8));
                }
            }
        }
        Palette { water, land }
    }

    fn land(&self, cell: Cell, forest: u8, slope: i32) -> [u8; 3] {
        let ground = match cell.surface {
            Surface::Mountain => Surface::COUNT + cell.height as usize * PEAKS / 256,
            s => s as usize,
        };
        let slope = (slope.clamp(-STEEP, STEEP) + STEEP) as usize;
        self.land[(ground * (DENSE + 1) + forest as usize) * SLOPES + slope]
    }
}

struct View<'a> {
    ground: &'a Ground,
    colours: Vec<[u8; 3]>,
    /// Pixels per cell.
    scale: f32,
    left: f32,
    top: f32,
}

/// One cell in the fixed-point numbers of [`View::add_row`].
const ONE: i64 = 1 << 16;

impl View<'_> {
    fn line(&self, py: usize, line: &mut [u8]) {
        let step = self.scale * self.ground.row_height();
        // How many samples a pixel needs to catch every cell; more than a few
        // make no visible difference.
        let across = (1.0 / self.scale).ceil().clamp(1.0, 4.0) as usize;
        let down = (1.0 / step).ceil().clamp(1.0, 4.0) as usize;
        // colours times their weights, and the weights
        let mut sums = vec![[0u32; 4]; line.len() / 4];
        for j in 0..down {
            let y = (py as f32 + (j as f32 + 0.5) / down as f32 - self.top) / step;
            if y < 0.0 || y >= self.ground.height() as f32 {
                continue;
            }
            if self.scale > 1.0 {
                // enlarged: blend the two rows around
                let (row, part) = ((y - 0.5).floor(), (y - 0.5).rem_euclid(1.0));
                let part = (part * 256.0) as u32;
                self.add_row(&mut sums, row, across, 256 - part, true);
                self.add_row(&mut sums, row + 1.0, across, part, true);
            } else {
                self.add_row(&mut sums, y.floor(), across, 256, false);
            }
        }
        let full = (across * down * 256) as u32;
        for (out, sum) in line.chunks_exact_mut(4).zip(sums) {
            let weight = sum[3];
            if weight > 0 {
                let part = |n: usize| ((sum[n] + weight / 2) / weight) as u8;
                out.copy_from_slice(&[part(0), part(1), part(2), ((weight * 255 + full / 2) / full).min(255) as u8]);
            }
        }
    }

    /// Adds samples of one row of cells to a line of pixels. When blending,
    /// the outermost cells reach to the border of the land. A map of Settlers
    /// II goes on at its other side, which also fills its uneven edge.
    fn add_row(&self, sums: &mut [[u32; 4]], row: f32, across: usize, weight: u32, blend: bool) {
        let w = self.ground.width;
        let y = row.clamp(0.0, self.ground.height() as f32 - 1.0) as usize;
        let cells = &self.colours[y * w..][..w];
        let fixed = |v: f32| (v as f64 * ONE as f64) as i64;
        let step = fixed(1.0 / self.scale / across as f32);
        let mut x = fixed((0.5 / across as f32 - self.left) / self.scale);
        let begin = fixed(self.ground.shift(row + 0.5));
        let end = w as i64 * ONE;
        let round = self.ground.grid == Grid::Triangles;
        let (from, to) = if round { (0, end) } else { (begin, begin + end) };
        let add = |sum: &mut [u32; 4], x: i64, k: u32| {
            let last = w as i64 - 1;
            let x = match x {
                -1 if round => last,
                x if x > last && round => 0,
                x => x.clamp(0, last),
            };
            let c = cells[x as usize];
            for n in 0..3 {
                sum[n] += c[n] as u32 * k;
            }
            sum[3] += k;
        };
        for sum in sums {
            for _ in 0..across {
                if (from..to).contains(&x) {
                    let mut x = x - begin;
                    if x < 0 {
                        x += end;
                    }
                    if blend {
                        x -= ONE / 2;
                        let part = ((x & (ONE - 1)) as u32 * weight) >> 16;
                        add(sum, x >> 16, weight - part);
                        add(sum, (x >> 16) + 1, part);
                    } else {
                        add(sum, x >> 16, weight);
                    }
                }
                x += step;
            }
        }
    }
}

/// Fills the lines of a picture on a few threads.
fn in_bands<T: Send>(data: &mut [T], line: usize, fill: impl Fn(usize, &mut [T]) + Sync) {
    let lines = data.len() / line.max(1);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, 4);
    let band = lines.div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        for (n, part) in data.chunks_mut(line.max(1) * band).enumerate() {
            let fill = &fill;
            scope.spawn(move || {
                for (i, l) in part.chunks_exact_mut(line).enumerate() {
                    fill(n * band + i, l);
                }
            });
        }
    });
}
