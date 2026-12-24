// SPDX-License-Identifier: GPL-3.0-or-later

//! Small pictures of symmetries: what is painted in one part, and where it
//! appears in the others. Made from the symmetry itself, so they show what
//! really happens on the ground of a game.

use crate::doc::Game;
use crate::grid::{Grid, Hex, Rows, Symmetry, hex};

type Rgb = [u8; 3];

/// Meadows of neighbouring parts.
const PARTS: [Rgb; 4] = [[122, 158, 74], [142, 172, 90], [106, 142, 66], [154, 180, 108]];
/// What the symmetry leaves as it is (around a hexagon).
const OUTSIDE: Rgb = [150, 146, 124];
const LAKE: Rgb = [66, 118, 168];
const ROCK: Rgb = [128, 114, 100];
const HOUSE: Rgb = [196, 62, 46];
/// That of the part somebody paints in.
const FIRST: Rgb = [250, 214, 70];

pub struct Pattern {
    pub width: u32,
    pub height: u32,
    /// Transparent beside a leaning map.
    pub rgba: Vec<u8>,
}

/// Sides of the map in the picture: they have to be divisible by many numbers.
fn sides(symmetry: Symmetry) -> (u16, u16) {
    match symmetry {
        // (at least eight points for each part)
        Symmetry::Repeat { across, down } => {
            let side = |n: u16| n.saturating_mul(48u16.div_ceil(n).max(8).next_multiple_of(2));
            (side(across), side(down))
        }
        _ => (48, 48),
    }
}

/// `None` if the ground of this game cannot have that symmetry.
pub fn draw(ground: Game, symmetry: Symmetry, width: u32, height: u32) -> Option<Pattern> {
    // (nobody can count more parts than that in a small picture)
    const MOST: u16 = 24;
    let symmetry = match symmetry {
        Symmetry::Repeat { across, down } => Symmetry::Repeat { across: across.clamp(1, MOST), down: down.clamp(1, MOST) },
        s => s,
    };
    let (w, h) = sides(symmetry);
    let grid = Grid::new(ground, w, h);
    // the hexagon in the middle, whatever map it was worked out for
    let symmetry = grid.symmetries().into_iter().map(|s| s.0).find(|s| std::mem::discriminant(s) == std::mem::discriminant(&symmetry)).unwrap_or(symmetry);
    let images = grid.symmetry(symmetry).ok()?;
    let parts = images.parts();
    let of = |i: usize| images.of(&grid, i);
    // the place that is farthest from its own images: there somebody paints (also where the
    // land goes on beyond the edge of the picture, nobody recognizes what is cut in two there)
    let edge = |i: usize| {
        let (x, y) = (i as i32 % grid.w, i as i32 / grid.w);
        2 * x.min(y).min(grid.w - 1 - x).min(grid.h - 1 - y)
    };
    let room = |i: usize| of(i).iter().skip(1).map(|p| grid.distance(i, p.0)).min().unwrap_or(24).min(edge(i)).min(24);
    let whole = |i: &usize| of(*i).len() == parts;
    let brush = if parts == 1 { grid.len() / 2 + grid.w as usize / 2 } else { (0..grid.len()).filter(whole).max_by_key(|&i| (room(i), usize::MAX - i))? };
    let r = room(brush) as f32 / 2.0;
    // a mountain, a lake at its right and a house below: no two sides alike
    let spots = [(ROCK, hex(0, 0), 0.62), (LAKE, hex(1, 0), 0.4), (HOUSE, hex(0, 1), 0.24)];
    let mut colors: Vec<Rgb> = (0..grid.len()).map(|i| if of(i).len() == 1 && parts > 1 { OUTSIDE } else { PARTS[0] }).collect();
    // each point belongs to the part whose brush is nearest
    let brushes = of(brush);
    if parts > 1 {
        for (i, c) in colors.iter_mut().enumerate().filter(|(_, c)| **c != OUTSIDE) {
            let near = brushes.iter().min_by_key(|b| (grid.way(b.0, i).straight2(), b.1)).map_or(0, |b| b.1);
            let of_row = if let Symmetry::Repeat { across, .. } = symmetry { near + near / usize::from(across) * (1 + usize::from(across) % 2) } else { near };
            *c = PARTS[of_row % if matches!(symmetry, Symmetry::Repeat { .. }) { 2 } else { PARTS.len() }];
        }
    }
    let centre = grid.hex(brush);
    for (color, way, size) in spots {
        let far = r * 0.62;
        let middle = centre + hex((way.a as f32 * far).round() as i32, (way.b as f32 * far).round() as i32);
        // (a single point is not seen where there are many)
        let size = (r * size).max(if r < 2.5 { 0.9 } else { 1.0 });
        let near = Hex::within(size.ceil() as i32).filter(|d| (d.straight2() as f32) <= size * size);
        for i in near.filter_map(|d| grid.at(middle + d)) {
            for (j, n) in of(i) {
                colors[j] = if color == HOUSE && n == 0 { FIRST } else { color };
            }
        }
    }
    Some(paint(&grid, &colors, width, height))
}

fn paint(grid: &Grid, colors: &[Rgb], width: u32, height: u32) -> Pattern {
    /// Samples along each side of a pixel.
    const FINE: u32 = 3;
    let (w, h) = (grid.w as f32, grid.h as f32);
    let slanted = grid.rows == Rows::Slanted;
    let row = 0.866;
    let (across, down) = (if slanted { w + h / 2.0 } else { w }, h * row);
    let scale = (width as f32 / across).min(height as f32 / down);
    let (left, top) = ((width as f32 - across * scale) / 2.0, (height as f32 - down * scale) / 2.0);
    let sample = |x: f32, y: f32| -> Option<Rgb> {
        let (x, y) = ((x - left) / scale, (y - top) / scale / row);
        if y < 0.0 || y >= h {
            return None;
        }
        let line = y as i32;
        let x = if slanted { x - (h - y) / 2.0 } else { x };
        if x < 0.0 || x >= w {
            return None;
        }
        // (rows that go to and fro)
        let x = if slanted { x as i32 } else { (x - (line & 1) as f32 / 2.0).floor() as i32 };
        Some(colors[(line * grid.w + x.rem_euclid(grid.w)) as usize])
    };
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let (mut sum, mut n) = ([0u32; 3], 0);
            for k in 0..FINE * FINE {
                let part = |k: u32| (k as f32 + 0.5) / FINE as f32;
                if let Some(c) = sample(x as f32 + part(k % FINE), y as f32 + part(k / FINE)) {
                    sum.iter_mut().zip(c).for_each(|(s, c)| *s += u32::from(c));
                    n += 1;
                }
            }
            rgba.extend(sum.map(|s| s.checked_div(n).unwrap_or(0) as u8));
            rgba.push((n * 255 / (FINE * FINE)) as u8);
        }
    }
    Pattern { width, height, rgba }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_of_every_kind() {
        for g in [Game::S1, Game::S2, Game::S3, Game::S4, Game::Widelands] {
            let grid = Grid::new(g, 48, 48);
            let repeats = [(1, 2), (3, 2), (5, 7), (16, 16), (200, 1)].map(|(across, down)| (Symmetry::Repeat { across, down }, grid.symmetry(Symmetry::None)));
            for (s, can) in grid.symmetries().into_iter().chain(repeats) {
                let p = draw(g, s, 72, 52);
                assert_eq!(p.is_some(), can.is_ok(), "{g:?} {s:?}");
                if let Some(p) = p {
                    assert_eq!(p.rgba.len(), 72 * 52 * 4);
                    let first = p.rgba.chunks_exact(4).filter(|c| c[0] > 230 && c[2] < 110 && c[3] > 200).count();
                    assert!(first > 0 || matches!(s, Symmetry::Repeat { across: 16.., .. }), "{g:?} {s:?}: nobody paints");
                }
            }
        }
    }
}
