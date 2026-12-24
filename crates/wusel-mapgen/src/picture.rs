// SPDX-License-Identifier: GPL-3.0-or-later

//! A quick picture of a map that is being made, for the page with the
//! settings.

use crate::plan::{Class, Plan};
use crate::recipe::Values;
use wusel_map::doc::{Game, Resource};
use wusel_map::names::ObjectKind;
use wusel_map::picture::Picture;
use wusel_map::repeat::Repeat;

pub struct Preview {
    pub picture: Picture,
    /// By player: place in the picture and team (0 = none).
    pub starts: Vec<(usize, usize, u8)>,
}

fn colour(plan: &Plan, class: Class) -> i32 {
    let green = match (plan.game(), plan.landscape) {
        (Game::S2, 1) => 0x5A5648,
        (Game::Widelands, 1) => 0x6C6350,
        (Game::S2 | Game::Widelands, 2) => 0xB8C4D4,
        (Game::Widelands, 3) => 0x74902A,
        (Game::S1 | Game::S2 | Game::Widelands, _) => 0x3F8A1E,
        _ => 0x4A8A28,
    };
    let widelands = plan.game() == Game::Widelands;
    match class {
        // the mountains of its wasteland are black, and its winter has ice instead of deserts
        Class::Mountain if widelands && plan.landscape == 1 => 0x3A3C30,
        Class::Desert if widelands && plan.landscape == 2 => 0x8EC0E4,
        // brown, both of them
        Class::Mountain if plan.game() == Game::S1 => 0x8B5B3F,
        Class::Desert if plan.game() == Game::S1 => 0xAB7F5B,
        Class::Sea => 0x10386C,
        Class::River => 0x3A84BC,
        Class::Beach => 0xD2BE78,
        Class::Grass => green,
        Class::Dry => 0x8A9440,
        Class::Desert => 0xD8B868,
        Class::Mud => 0x5C4428,
        Class::Swamp => 0x344E32,
        Class::Mountain if matches!(plan.landscape, 1 | 3) => 0x8A5A30,
        Class::Mountain => 0x7C746A,
        Class::Snow => 0xF0F0F4,
        Class::Lava => 0xD04010,
    }
}

/// Where a point of a slanted map without an edge lies in a picture as wide as the map.
fn leaning(x: usize, y: usize, width: usize) -> usize {
    (x + y.div_ceil(2) * (width - 1)) % width
}

fn split(c: i32) -> [i32; 3] {
    [c >> 16 & 255, c >> 8 & 255, c & 255]
}

pub(crate) fn draw(plan: &Plan, _set: &Values, side: usize, slanted: bool, ores: bool) -> Preview {
    let grid = plan.space.grid;
    let (w, h) = (grid.w as usize, grid.h as usize);
    let slanted = slanted && plan.game().is_slanted();
    // (land without an edge fills the picture all the same)
    let round = slanted && grid.wraps;
    let full = if slanted && !round { w + h / 2 } else { w };
    let scale = |n: usize| (n * side.max(1) / full.max(h)).clamp(1, n);
    let (width, height) = if full.max(h) <= side { (full, h) } else { (scale(full), scale(h)) };
    let place = |i: usize| {
        let (x, y) = (i % w, i / w);
        let x = match slanted {
            true if round => leaning(x, y, w),
            true => x + (h - 1 - y) / 2,
            false => x,
        };
        (x * width / full, y * height / h)
    };
    let deep = plan.from_land(10);
    // single trees would vanish in the meadows of a small picture: woods are dark as a whole
    let mut wood = vec![0u8; plan.len()];
    if !plan.has_triangles() {
        for i in (0..plan.len()).filter(|&i| plan.object[i] != 0 && plan.kinds[plan.object[i] as usize] == ObjectKind::Tree) {
            wood[i] = wood[i].saturating_add(3);
            for &j in plan.space.near[i].iter().filter(|j| **j != u32::MAX) {
                wood[j as usize] = wood[j as usize].saturating_add(2);
                for &k in plan.space.near[j as usize].iter().filter(|k| **k != u32::MAX) {
                    wood[k as usize] = wood[k as usize].saturating_add(1);
                }
            }
        }
    }
    let mut sums = vec![[0i32; 4]; width * height];
    for i in 0..plan.len() {
        let mut c = split(colour(plan, plan.class[i]));
        if plan.class[i] == Class::Sea {
            // lighter towards the shore
            let light = (9 - i32::from(deep[i].min(9))) * 5;
            c = [c[0] + light, c[1] + light * 3 / 2, c[2] + light * 3 / 2];
        } else {
            let object = plan.object[i] as usize;
            // (a tree alone gives its own place 9 and those around it 4)
            let dark = (i32::from(wood[i]) * 3).min(12);
            c = [c[0] * (30 - dark) / 30, c[1] * (40 - dark) / 40, c[2] * (30 - dark) / 30];
            match plan.kinds[object] {
                ObjectKind::Tree if object != 0 => c = [c[0] / 2, c[1] * 2 / 3, c[2] / 2],
                ObjectKind::Stone if object != 0 => c = [190, 190, 190],
                _ => {}
            }
            // the light comes from the upper left
            let from = plan.space.near[i][4];
            let slope = if from == u32::MAX { 0 } else { plan.height[i] - plan.height[from as usize] };
            let light = 100 + (i32::from(slope) * if plan.has_triangles() { 9 } else { 4 }).clamp(-45, 45);
            c = c.map(|v| (v * light / 100).clamp(0, 255));
            if plan.dark[i] {
                c = [c[0] / 2 + 28, c[1] / 3 + 10, c[2] / 2 + 34];
            }
        }
        if ores {
            let mark = match plan.ore(i) {
                Some((_, 0)) | None => None,
                Some((Resource::Coal, _)) => Some(0x181818),
                Some((Resource::Iron, _)) => Some(0xB04820),
                Some((Resource::Gold, _)) => Some(0xFFD010),
                Some((Resource::Stone, _)) => Some(0xE0E0E8),
                Some((Resource::Sulfur, _)) => Some(0xC8F040),
                Some((Resource::Gems, _)) => Some(0x30E0E0),
                Some((Resource::Fish, _)) => Some(0x5090D0),
                _ => None,
            };
            if let Some(m) = mark {
                let m = split(m);
                c = [0, 1, 2].map(|k| (c[k] + m[k] * 2) / 3);
            }
        }
        let (x, y) = place(i);
        let s = &mut sums[y * width + x];
        // thin rivers would vanish between the meadows of a small picture
        let weight = if plan.class[i] == Class::River { 4 } else { 1 };
        for k in 0..3 {
            s[k] += c[k] * weight;
        }
        s[3] += weight;
    }
    let rgb = sums.iter().flat_map(|s| [s[0], s[1], s[2]].map(|c| (c / s[3].max(1)) as u8)).collect();
    let starts = plan.starts.iter().zip(&plan.teams).map(|(&i, &team)| {
        let (x, y) = place(i);
        (x, y, team)
    });
    Preview { picture: Picture { width, height, rgb }, starts: starts.collect() }
}

/// Colours of the players, as red, green and blue.
const PLAYERS: [i32; 8] = [0xE03020, 0x2060F0, 0x20C040, 0xF0E020, 0xA030D0, 0xF08020, 0x20D0D0, 0xF070B0];

impl Preview {
    /// The picture of a map that lies there several times. (Without the
    /// ways between the copies: they are made when everything else is done.)
    /// `round`: the map has no edge.
    pub(crate) fn several(&self, repeat: Repeat, slanted: bool, round: bool) -> Preview {
        let (w, h) = (self.picture.width, self.picture.height);
        let (across, down) = (usize::from(repeat.across), usize::from(repeat.down));
        let height = h * down;
        let all = w * across;
        let width = all + if slanted && !round { height / 2 } else { 0 };
        let turned = |n: usize| repeat.mirrored && n % 2 != 0;
        let side = |at: usize, side: usize| {
            let (n, at) = (at / side, at % side);
            if turned(n) { side - 1 - at } else { at }
        };
        let lean = |x: usize, y: usize| match slanted {
            true if round => leaning(x, y, all),
            true => x + (height - 1 - y) / 2,
            false => x,
        };
        let mut rgb = vec![0; width * height * 3];
        for (y, row) in rgb.chunks_exact_mut(width * 3).enumerate() {
            let from = &self.picture.rgb[side(y, h) * w * 3..][..w * 3];
            for x in 0..w * across {
                row[lean(x, y) * 3..][..3].copy_from_slice(&from[side(x, w) * 3..][..3]);
            }
        }
        let place = |n: usize, at: usize, side: usize| n * side + if turned(n) { side - 1 - at } else { at };
        let of = |(x, y): (usize, usize)| {
            self.starts.iter().map(move |s| {
                let (x, y) = (place(x, s.0, w), place(y, s.1, h));
                (lean(x, y), y, s.2)
            })
        };
        let starts = (0..down).flat_map(|y| (0..across).map(move |x| (x, y))).flat_map(of).collect();
        Preview { picture: Picture { width, height, rgb }, starts }
    }

    /// Draws a spot for every start into the picture.
    pub fn with_starts(mut self) -> Picture {
        let p = &mut self.picture;
        let r = (p.width.min(p.height) / 60).max(2) as i32;
        for (n, &(x, y, _)) in self.starts.iter().enumerate() {
            for dy in -r - 1..=r + 1 {
                for dx in -r - 1..=r + 1 {
                    let (x, y) = (x as i32 + dx, y as i32 + dy);
                    let d = dx * dx + dy * dy;
                    if d > (r + 1) * (r + 1) || x < 0 || y < 0 || x >= p.width as i32 || y >= p.height as i32 {
                        continue;
                    }
                    let c = if d > r * r { [0; 3] } else { PLAYERS.get(n).map_or_else(|| wusel_players::color::color(n).map(i32::from), |c| split(*c)) };
                    let at = (y as usize * p.width + x as usize) * 3;
                    for k in 0..3 {
                        p.rgb[at + k] = c[k] as u8;
                    }
                }
            }
        }
        self.picture
    }
}
