// SPDX-License-Identifier: GPL-3.0-or-later

//! What the wall of peace (`wusel_game::wall`) makes of a map of Settlers IV, before there is a match: a picture
//! with the wall on it, and how much land each side has.

use crate::format::s4_with_objects;
use crate::ground::Ground;
use crate::picture::Picture;
use std::path::Path;
use wusel_formats::gfx::player_color;
use wusel_game::grid::{DIRS, Pos};
use wusel_game::{nature::stone_size, wall, world::Edge};

/// Of every place of the map (the first is player 1) the side it is on, from 1, and that side's colour
/// (`gfx::player_color`); `None`: nobody is there.
pub type Sides = [Option<(u8, u8)>];

/// The land of one side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    pub side: u8,
    /// How much of all land that is not under water, in percent.
    pub share: u8,
    /// Not all of the side can come to each other: land of another one is between them.
    pub split: bool,
    /// Less than a third of what the sides have on average.
    pub small: bool,
    /// There is stone to cut on this map, but none here.
    pub no_stone: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Walled {
    pub picture: Picture,
    /// By side; empty if there are not two of them.
    pub parts: Vec<Part>,
}

/// A map of Settlers IV, also a random one by its name, like [`crate::preview`].
pub fn walled(path: &Path, sides: &Sides, width: u32, height: u32) -> Result<Walled, String> {
    let (ground, objects) = s4_with_objects(path)?;
    let of = |player: u8| sides.get(usize::from(player)).copied().flatten();
    let starts: Vec<(Pos, u8)> = ground.starts.iter().filter_map(|s| Some((Pos::new(s.x as i32, s.y as i32), of(s.player)?.0))).collect();
    // (what the map gives to somebody elsewhere is not known here: the wall of the match bends around it)
    let side = wall::parts(ground.width as i32, ground.height() as i32, Edge::End, &starts, &|_| 0);
    let mut picture = ground.picture(width, height);
    if side.is_empty() {
        return Ok(Walled { picture, parts: Vec::new() });
    }
    let parts = measured(&ground, &objects, &side, &starts);
    let color = |s: u8| sides.iter().flatten().find(|x| x.0 == s).map(|x| player_color(x.1.into()));
    draw(&ground, &mut picture, &side, &color);
    Ok(Walled { picture, parts })
}

fn measured(ground: &Ground, objects: &[u8], side: &[u8], starts: &[(Pos, u8)]) -> Vec<Part> {
    let (mut land, mut stone) = ([0usize; 256], [false; 256]);
    for (i, (c, s)) in ground.cells.iter().zip(side).enumerate() {
        land[usize::from(*s)] += usize::from(!c.surface.is_water());
        stone[usize::from(*s)] |= objects.get(i).and_then(|o| stone_size((*o).into())).is_some_and(|n| n > 0);
    }
    let mut sides: Vec<u8> = starts.iter().map(|s| s.1).collect();
    sides.sort_unstable();
    sides.dedup();
    let all: usize = sides.iter().map(|s| land[usize::from(*s)]).sum();
    let any_stone = sides.iter().any(|s| stone[usize::from(*s)]);
    let of = |s: u8| {
        let own = land[usize::from(s)];
        let mut at = starts.iter().filter(|x| x.1 == s).map(|x| x.0);
        let near = at.next().map(|p| together(side, ground.width as i32, p)).unwrap_or_default();
        Part {
            side: s,
            share: ((own * 100 + all / 2) / all.max(1)) as u8,
            split: at.any(|p| !near[(p.y as usize) * ground.width + p.x as usize]),
            small: own * sides.len() * 3 < all,
            no_stone: any_stone && !stone[usize::from(s)],
        }
    };
    sides.iter().map(|s| of(*s)).collect()
}

/// The cells one can come to from here without going over the wall.
fn together(side: &[u8], w: i32, from: Pos) -> Vec<bool> {
    let h = side.len() as i32 / w;
    let at = |p: Pos| (p.y * w + p.x) as usize;
    let mut seen = vec![false; side.len()];
    seen[at(from)] = true;
    let mut open = vec![from];
    while let Some(p) = open.pop() {
        for (dx, dy) in DIRS {
            let n = p.offset(dx, dy);
            if n.x >= 0 && n.y >= 0 && n.x < w && n.y < h && side[at(n)] == side[at(from)] && !seen[at(n)] {
                seen[at(n)] = true;
                open.push(n);
            }
        }
    }
    seen
}

const WALL: [u8; 3] = [255, 236, 150];
const SHADE: [u8; 3] = [40, 28, 12];

/// The land of each side gets a little of its colour, and the wall is a light line with a dark edge.
fn draw(ground: &Ground, p: &mut Picture, side: &[u8], color: &dyn Fn(u8) -> Option<[u8; 3]>) {
    let (wide, high) = (p.width as usize, p.height as usize);
    let (scale, left, top) = ground.placed(p.width, p.height);
    let step = scale * ground.row_height();
    let colors: Vec<Option<[u8; 3]>> = (0..=u8::MAX).map(color).collect();
    let mix = |c: &mut [u8], to: [u8; 3], part: f32| {
        for (c, to) in c.iter_mut().zip(to) {
            *c = (f32::from(*c) + (f32::from(to) - f32::from(*c)) * part) as u8;
        }
    };
    for (i, c) in p.rgba.chunks_exact_mut(4).enumerate().filter(|(_, c)| c[3] > 0) {
        let y = ((i / wide) as f32 + 0.5 - top) / step;
        let x = ((i % wide) as f32 + 0.5 - left) / scale - ground.shift(y.floor() + 0.5);
        if x >= 0.0 && y >= 0.0 && (x as usize) < ground.width && (y as usize) < ground.height() {
            if let Some(to) = colors[usize::from(side[y as usize * ground.width + x as usize])] {
                mix(&mut c[..3], to, 0.22);
            }
        }
    }
    // how far each pixel is from the middle of the wall
    let half = (scale * 0.62).max(1.8);
    let reach = half + 2.0;
    let mut far = vec![f32::MAX; wide * high];
    for i in (0..side.len()).filter(|i| side[*i] == 0) {
        let (x, y) = ((i % ground.width) as f32 + 0.5, (i / ground.width) as f32 + 0.5);
        let (x, y) = (left + (x + ground.shift(y)) * scale, top + y * step);
        let range = |at: f32, most: usize| ((at - reach).max(0.0) as usize).min(most)..((at + reach).max(0.0) as usize + 1).min(most);
        for py in range(y, high) {
            for px in range(x, wide) {
                let d = (px as f32 + 0.5 - x).hypot(py as f32 + 0.5 - y);
                let f = &mut far[py * wide + px];
                *f = f.min(d);
            }
        }
    }
    for (c, d) in p.rgba.chunks_exact_mut(4).zip(far).filter(|(c, d)| c[3] > 0 && *d < reach) {
        mix(&mut c[..3], SHADE, (reach - d).clamp(0.0, 1.0) * 0.6);
        mix(&mut c[..3], WALL, (half + 0.5 - d).clamp(0.0, 1.0));
    }
}
