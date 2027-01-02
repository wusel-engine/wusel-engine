// SPDX-License-Identifier: GPL-3.0-or-later

//! The wall of peace as it is seen (`wusel_game::wall`): stones on the land and buoys on the water, a lamp on each and
//! light from one to the next. When the peace is over, the light goes out and they sink.
//!
//! The rule knows cells; where the stones stand is worked out here, once for a wall.

use super::solid_marks::Mark;
use super::{Draw, Scene, fog_tint_at};
use crate::camera::Camera;
use crate::gpu::Gpu;
use crate::landscape::{HEIGHT_PX, TILE_H, TILE_W};
use crate::sprite::{SpriteRef, linear};
use std::collections::{BTreeSet, VecDeque};
use wusel_game::game::BEAT;
use wusel_game::grid::{DIRS, Pos};
use wusel_game::world::World;
use wusel_threads::pieces::Pieces;

/// From one stone to the next, in pixels as the land lies there (not as it is seen: that is flatter).
const APART: i64 = 62;
/// So high above the ground the lamps are.
const HIGH: f32 = 68.0;
/// The picture of a stone: how far it reaches to each side, up and down, and its pixels for one of the land.
const REACH: [f32; 3] = [20.0, 84.0, 8.0];
const FINE: f32 = 2.0;
/// Seconds: until the light is out, until the stones begin to sink, until they are gone.
const DARK: f32 = 1.2;
const SINKS: f32 = 0.6;
const GONE: f32 = 3.0;
/// The light: of the lines along the feet and the lamps, and between them.
const FOOT: [u8; 4] = [255, 242, 170, 225];
const TOP: [u8; 4] = [255, 250, 220, 190];
const BAND: [u8; 4] = [255, 232, 130, 62];
/// As in the flat picture, in the one in 3D; from a stone to the next there are so many dots.
const DOTS: usize = 4;
const AFAR: f32 = 70.0;

/// Where something stands, by column and row, also between the cells.
type Place = [f32; 2];

#[derive(Clone, Copy, Debug, PartialEq)]
struct Post {
    at: Place,
    /// It is a buoy.
    water: bool,
}

/// Stones and buoys, and from which to which there is light.
#[derive(Debug, Default)]
struct Line {
    posts: Vec<Post>,
    links: Vec<[usize; 2]>,
}

#[derive(Clone, Copy)]
struct Pictures {
    stone: SpriteRef,
    buoy: SpriteRef,
    lamp: SpriteRef,
}

#[derive(Default)]
pub(super) struct Known {
    /// With the wall it was worked out from
    line: Option<(Pieces<u8>, Line)>,
    pictures: Option<Pictures>,
}

/// The cells around `i` that are on the map.
fn around(i: usize, w: i32, h: i32) -> impl Iterator<Item = usize> {
    let p = Pos::new(i as i32 % w, i as i32 / w);
    let inside = move |n: &Pos| n.x >= 0 && n.y >= 0 && n.x < w && n.y < h;
    DIRS.into_iter().map(move |d| p.offset(d.0, d.1)).filter(inside).map(move |n| (n.y * w + n.x) as usize)
}

/// How far apart two cells lie, squared.
fn far(a: Pos, b: Pos) -> i64 {
    let (dx, dy) = (i64::from(a.x - b.x), i64::from(a.y - b.y));
    (24 * dx - 12 * dy).pow(2) + (18 * dy).pow(2)
}

impl Line {
    /// `side`: see `World::side`.
    fn new(w: i32, h: i32, side: &[u8], water: impl Fn(Pos) -> bool) -> Line {
        const OPEN: usize = usize::MAX;
        let at = |i: usize| Pos::new(i as i32 % w, i as i32 / w);
        // (also where two sides touch: what the map gives somebody beside somebody else)
        let wall: Vec<bool> = side.iter().enumerate().map(|(i, &s)| s == 0 || around(i, w, h).any(|n| side[n] > s)).collect();
        let mut looked = vec![0u8; wall.len()];
        // all cells of a piece of the wall, those near to `from` first
        let mut piece = |from: usize, round: u8| {
            let mut all = vec![from];
            looked[from] = round;
            let mut k = 0;
            while let Some(&i) = all.get(k) {
                k += 1;
                for n in around(i, w, h).filter(|&n| wall[n]) {
                    if looked[n] < round {
                        looked[n] = round;
                        all.push(n);
                    }
                }
            }
            all
        };
        let mut posts: Vec<usize> = Vec::new();
        let mut next = vec![OPEN; wall.len()];
        let mut known = vec![false; wall.len()];
        for i in (0..wall.len()).filter(|&i| wall[i]) {
            if known[i] {
                continue;
            }
            // from one of its ends to the other
            let all = piece(i, 1);
            all.iter().for_each(|&c| known[c] = true);
            let all = piece(all[all.len() - 1], 2);
            let first = posts.len();
            for c in all {
                if posts[first..].iter().rev().all(|&q| far(at(c), at(q)) >= APART * APART) {
                    next[c] = posts.len();
                    posts.push(c);
                }
            }
        }
        // which of them every cell is next to
        let mut queue: VecDeque<usize> = posts.iter().copied().collect();
        let mut links: BTreeSet<[usize; 2]> = BTreeSet::new();
        while let Some(i) = queue.pop_front() {
            for n in around(i, w, h).filter(|&n| wall[n]) {
                if next[n] == OPEN {
                    next[n] = next[i];
                    queue.push_back(n);
                } else if next[n] != next[i] {
                    links.insert([next[i].min(next[n]), next[i].max(next[n])]);
                }
            }
        }
        // (where three are next to each other, the long way round is no way)
        let long = |a: usize, b: usize| (far(at(posts[a]), at(posts[b])), a.min(b), a.max(b));
        let linked = |a: usize, b: usize| links.contains(&[a.min(b), a.max(b)]);
        let mut beside = vec![Vec::new(); posts.len()];
        for &[a, b] in &links {
            beside[a].push(b);
            beside[b].push(a);
        }
        let detour = |[a, b]: [usize; 2]| beside[a].iter().any(|&c| linked(b, c) && long(a, b) > long(a, c).max(long(b, c)));
        let links: Vec<[usize; 2]> = links.iter().copied().filter(|l| !detour(*l)).collect();
        // in the middle of its cells each of them stands on a straight line; those at the ends stay there
        let mut sum = vec![[0.0f32; 3]; posts.len()];
        for (i, &n) in next.iter().enumerate().filter(|(_, n)| **n != OPEN) {
            let (p, s) = (at(i), &mut sum[n]);
            *s = [s[0] + p.x as f32, s[1] + p.y as f32, s[2] + 1.0];
        }
        let place = |(n, &i): (usize, &usize)| {
            let (p, [x, y, many]) = (at(i), sum[n]);
            let amid = links.iter().filter(|l| l.contains(&n)).count() > 1;
            let place = if amid { [x / many, y / many] } else { [p.x as f32, p.y as f32] };
            Post { at: place, water: water(Pos::new(place[0].round() as i32, place[1].round() as i32)) }
        };
        Line { posts: posts.iter().enumerate().map(place).collect(), links }
    }
}

/// Pixels of the ground above the sea at a place between the cells.
fn ground(w: &World, [x, y]: Place) -> f32 {
    let (left, up) = (x.floor(), y.floor());
    let high = |dx: i32, dy: i32| {
        let p = Pos::new((left as i32 + dx).clamp(0, w.w - 1), (up as i32 + dy).clamp(0, w.h - 1));
        f32::from(w.height[w.idx(p)])
    };
    let row = |dy: i32| high(0, dy) + (high(1, dy) - high(0, dy)) * (x - left);
    (row(0) + (row(1) - row(0)) * (y - up)) * HEIGHT_PX
}

fn flat([x, y]: Place) -> [f32; 2] {
    [(x - y * 0.5) * TILE_W, y * TILE_H]
}

fn between(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// The cell there.
fn cell([x, y]: Place) -> Pos {
    Pos::new(x.round() as i32, y.round() as i32)
}

fn order([x, y]: Place) -> (u32, u32) {
    (y.max(0.0) as u32 * 4, x.max(0.0) as u32)
}

/// A colour in this light of the fog, and so much of it.
fn lit(fog: [u8; 4], color: [u8; 4], part: f32) -> [u8; 4] {
    let c = linear(color);
    let dim = |i: usize| (u16::from(c[i]) * u16::from(fog[i]) / 255) as u8;
    [dim(0), dim(1), dim(2), (f32::from(color[3]) * part).round() as u8]
}

/// Of so many pieces a line between two places is, for its steps not to be seen. All of them are upright rectangles.
fn steps([dx, dy]: [f32; 2], zoom: f32, flat: bool) -> usize {
    let least = if flat { 1.0 } else { 4.0 };
    ((dx.abs().min(dy.abs()) * zoom / 1.5).ceil()).clamp(least, 48.0) as usize
}

/// The light between two stones: rectangles (x, y, width, height), the lines at the top and at the foot of each and
/// what is between them. `from`, `to`, and all on the way: x, top and foot.
fn strip(camera: &Camera, from: [f32; 3], to: [f32; 3]) -> [[f32; 4]; 3] {
    let pixel = 1.0 / camera.zoom;
    let thick = (camera.zoom * 2.0).round().max(1.0) * pixel;
    let wide = (to[0] - from[0]).max(0.0);
    let edge = |a: f32, b: f32| {
        let [x, y] = camera.whole([from[0], a.min(b) - thick / 2.0]);
        [x, y, wide.max(thick), camera.whole([0.0, (a - b).abs()])[1] + thick]
    };
    let [_, top] = camera.whole([0.0, (from[1] + to[1]) / 2.0]);
    let [_, foot] = camera.whole([0.0, (from[2] + to[2]) / 2.0]);
    [edge(from[1], to[1]), [from[0], top, wide, (foot - top).max(0.0)], edge(from[2], to[2])]
}

/// What is left of a picture that has sunk so far.
fn sunk(s: SpriteRef, down: f32) -> Option<(SpriteRef, f32)> {
    let left = s.size[1] - down - REACH[2];
    if down <= 0.0 {
        return Some((s, 0.0));
    }
    let part = left / s.size[1];
    (left > 1.0).then(|| (SpriteRef { uv: [s.uv[0], s.uv[1], s.uv[2], s.uv[1] + (s.uv[3] - s.uv[1]) * part], size: [s.size[0], left], ..s }, down))
}

impl Scene {
    /// Since how many seconds the wall falls; 0 as long as it stands. None: there is none.
    fn follow_wall(&mut self) -> Option<f32> {
        let now = self.tick_f();
        let g = self.session.game();
        let w = &g.world;
        if w.side.is_empty() {
            let since = (now - g.peace_ends() as f32) * BEAT.length() / 1000.0;
            let falls = g.tweaks.agreed.wall != 0 && g.peace_ends() != 0 && (0.0..GONE).contains(&since);
            if !falls {
                self.peace_wall.line = None;
            }
            return self.peace_wall.line.is_some().then_some(since);
        }
        let same = |of: &Pieces<u8>| of.len() == w.side.len() && of.shared_with(&w.side) == w.side.parts();
        if !self.peace_wall.line.as_ref().is_some_and(|l| same(&l.0)) {
            let side: Vec<u8> = w.side.iter().copied().collect();
            self.peace_wall.line = Some((w.side.clone(), Line::new(w.w, w.h, &side, |p| g.is_water(p))));
        }
        Some(0.0)
    }

    fn wall_pictures(&mut self, gpu: &Gpu) -> Pictures {
        let atlas = &mut self.sprites.atlas;
        *self.peace_wall.pictures.get_or_insert_with(|| {
            let [side, up, down] = REACH;
            let size = [2.0 * side, up + down];
            let mut add = |layers: &[Shape]| {
                let [w, h] = size.map(|v| (v * FINE) as u32);
                let picture = atlas.add(&gpu.device, &gpu.queue, w, h, &paint(layers), [0.0; 2]);
                SpriteRef { size, offset: [-side, -up], ..picture }
            };
            Pictures { stone: add(&stone()), buoy: add(&buoy()), lamp: add(&lamp()) }
        })
    }

    /// The wall in the flat picture.
    pub(super) fn draw_wall(&mut self, gpu: &Gpu, (w, h): (u32, u32), out: &mut Vec<Draw>) {
        let Some(since) = self.follow_wall() else { return };
        let (pictures, white) = (self.wall_pictures(gpu), self.white(gpu));
        let (camera, _) = self.on_screen(w, h);
        let Some((_, line)) = &self.peace_wall.line else { return };
        let (world, seen) = (&self.session.game().world, self.on_screen_test());
        let light = (1.0 - since / DARK).max(0.0);
        let down = ((since - SINKS) / (GONE - SINKS)).max(0.0) * REACH[1];
        let fog = |at: Place| fog_tint_at(self.mil.fog_at(cell(at)), true);
        let foot = |at: Place| {
            let [x, y] = flat(at);
            [x, y - ground(world, at)]
        };
        for [a, b] in line.links.iter().filter(|_| light > 0.0) {
            let (mut a, mut b) = (line.posts[*a], line.posts[*b]);
            if !seen(flat(a.at)) && !seen(flat(b.at)) {
                continue;
            }
            if flat(a.at)[0] > flat(b.at)[0] {
                (a, b) = (b, a);
            }
            let ends = [foot(a.at), foot(b.at)];
            let many = steps([ends[1][0] - ends[0][0], ends[1][1] - ends[0][1]], camera.zoom, a.water && b.water);
            let place = |k: usize| {
                let t = k as f32 / many as f32;
                let at = [between(a.at[0], b.at[0], t), between(a.at[1], b.at[1], t)];
                let [x, foot] = foot(at);
                // (over a hill between them, too)
                let top = (between(ends[0][1], ends[1][1], t) - HIGH).min(foot - 12.0);
                let [x, top] = camera.whole([x, top]);
                (at, [x, top, camera.whole([0.0, foot])[1]])
            };
            let mut last = place(0);
            for k in 1..=many {
                let (from, to) = (last, place(k));
                last = to;
                let middle = [(from.0[0] + to.0[0]) / 2.0, (from.0[1] + to.0[1]) / 2.0];
                let Some(fog) = fog(middle) else { continue };
                // (behind the stones at both ends)
                let order = order([middle[0], middle[1] - 1.0]);
                let [top, band, foot] = strip(&camera, from.1, to.1);
                for ([x, y, w, h], color) in [(band, BAND), (top, TOP), (foot, FOOT)] {
                    if w > 0.0 && h > 0.0 {
                        let sprite = SpriteRef { size: [w, h], offset: [0.0; 2], ..white };
                        out.push(Draw { sprite, at: [x, y], order, fraction: 1.0, tint: lit(fog, color, light) });
                    }
                }
            }
        }
        for post in &line.posts {
            let at = foot(post.at);
            let Some(fog) = fog(post.at).filter(|_| seen(at)) else { continue };
            let order = order([post.at[0].round(), post.at[1].round()]);
            let picture = if post.water { pictures.buoy } else { pictures.stone };
            let mut put = |s: SpriteRef, tint| {
                if let Some((sprite, down)) = sunk(s, down) {
                    out.push(Draw { sprite, at: [at[0], at[1] + down], order, fraction: 1.0, tint });
                }
            };
            put(picture, fog);
            if light > 0.0 {
                put(pictures.lamp, lit(fog, [255; 4], light));
            }
        }
    }

    /// The same in 3D: the stones, and dots of light from one to the next.
    pub(super) fn wall_marks(&mut self, gpu: &Gpu, size: (u32, u32)) -> Vec<Mark> {
        let Some(since) = self.follow_wall() else { return Vec::new() };
        let pictures = self.wall_pictures(gpu);
        let (Some((_, line)), Some(shown)) = (&self.peace_wall.line, self.shown(size)) else { return Vec::new() };
        let light = (1.0 - since / DARK).max(0.0);
        let down = ((since - SINKS) / (GONE - SINKS)).max(0.0) * REACH[1];
        let mut marks = Vec::new();
        let mut put = |at: Place, s: SpriteRef, less: f32, part: f32| {
            let Some(fog) = fog_tint_at(self.mil.fog_at(cell(at)), true) else { return };
            for spot in shown.sight.over(at, 0.0).filter(|s| shown.has(s, cell(at), AFAR)) {
                let (s, tint) = (SpriteRef { offset: [s.offset[0], s.offset[1] + up_to(less)], ..s }, lit(fog, [255; 4], part));
                marks.push((spot.ahead, s, spot.at, spot.zoom * less, tint));
            }
        };
        for post in &line.posts {
            if let Some((mut s, down)) = sunk(if post.water { pictures.buoy } else { pictures.stone }, down) {
                s.offset[1] += down;
                put(post.at, s, 1.0, 1.0);
            }
            if light > 0.0 {
                put(post.at, pictures.lamp, 1.0, light);
            }
        }
        for [a, b] in line.links.iter().filter(|_| light > 0.0) {
            let (a, b) = (line.posts[*a].at, line.posts[*b].at);
            for k in 1..DOTS {
                let t = k as f32 / DOTS as f32;
                let at = [between(a[0], b[0], t), between(a[1], b[1], t)];
                put(at, pictures.lamp, 0.4, light * 0.8);
            }
        }
        marks
    }
}

/// How much lower a small lamp is drawn, for its light to be on the ground.
fn up_to(less: f32) -> f32 {
    if less < 1.0 { HIGH - 4.0 } else { 0.0 }
}

/// A part of a picture, in pixels of the land around the foot; all of it is drawn here.
enum Shape {
    /// Its corners in the way of a clock, and its colour
    Solid(Vec<[f32; 2]>, [u8; 3]),
    /// Middle, both radii, colour, how much there is of it, and whether that fades from the middle on
    Round([f32; 2], [f32; 2], [u8; 3], f32, bool),
}

/// How far a pixel is from the edge of a shape, inside below 0.
fn edge(corners: &[[f32; 2]], p: [f32; 2]) -> f32 {
    let next = corners.iter().cycle().skip(1);
    let side = |(a, b): (&[f32; 2], &[f32; 2])| {
        let way = [b[0] - a[0], b[1] - a[1]];
        (way[1] * (p[0] - a[0]) - way[0] * (p[1] - a[1])) / way[0].hypot(way[1])
    };
    corners.iter().zip(next).map(side).fold(f32::NEG_INFINITY, f32::max)
}

/// The pixels of a picture as large as [`REACH`] says.
fn paint(layers: &[Shape]) -> Vec<u8> {
    let [side, up, down] = REACH;
    let (w, h) = ((2.0 * side * FINE) as u32, ((up + down) * FINE) as u32);
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for i in 0..w * h {
        let p = [((i % w) as f32 + 0.5) / FINE - side, ((i / w) as f32 + 0.5) / FINE - up];
        let mut all = [0.0f32; 4];
        for layer in layers {
            let (color, part) = match layer {
                Shape::Solid(corners, color) => (color, (0.5 - edge(corners, p) * FINE).clamp(0.0, 1.0)),
                Shape::Round(at, [rx, ry], color, much, fades) => {
                    let d = ((p[0] - at[0]) / rx).hypot((p[1] - at[1]) / ry);
                    let part = if *fades { (1.0 - d).max(0.0).powi(2) } else { (0.5 + (1.0 - d) * rx.min(*ry) * FINE).clamp(0.0, 1.0) };
                    (color, part * much)
                }
            };
            for (v, c) in all.iter_mut().zip(color.iter().map(|c| f32::from(*c)).chain([255.0])) {
                *v = *v * (1.0 - part) + c * part;
            }
        }
        let much = (all[3] / 255.0).max(1e-6);
        out.extend([all[0] / much, all[1] / much, all[2] / much, all[3]].map(|v| v.round().clamp(0.0, 255.0) as u8));
    }
    out
}

const EDGE: [u8; 3] = [56, 52, 47];

fn stone() -> Vec<Shape> {
    let all = |more: f32| vec![[-4.0 - more, -63.0 - more], [4.0 + more, -63.0 - more], [8.6 + more, -54.0], [10.5 + more, more], [-10.5 - more, more], [-8.6 - more, -54.0]];
    vec![
        Shape::Round([6.0, 0.0], [15.0, 5.0], [0, 0, 0], 0.28, true),
        Shape::Solid(all(1.0), EDGE),
        Shape::Solid(all(0.0), [184, 178, 165]),
        Shape::Solid(vec![[0.0, -63.0], [4.0, -63.0], [8.6, -54.0], [10.5, 0.0], [0.0, 0.0]], [126, 120, 110]),
    ]
}

fn buoy() -> Vec<Shape> {
    let body = |more: f32| vec![[-9.5 - more, -21.0 - more], [9.5 + more, -21.0 - more], [13.0 + more, -4.0], [7.0, 2.0 + more], [-7.0, 2.0 + more], [-13.0 - more, -4.0]];
    vec![
        Shape::Round([2.0, 1.0], [17.0, 6.0], [214, 240, 250], 0.55, false),
        Shape::Solid(vec![[-2.0, -62.0], [2.0, -62.0], [2.0, -20.0], [-2.0, -20.0]], [78, 60, 38]),
        Shape::Solid(body(1.2), [72, 22, 18]),
        Shape::Solid(body(0.0), [186, 44, 40]),
        Shape::Solid(vec![[-10.4, -17.0], [10.4, -17.0], [11.4, -12.0], [-11.4, -12.0]], [250, 246, 240]),
    ]
}

fn lamp() -> Vec<Shape> {
    let at = [0.0, -HIGH];
    vec![
        Shape::Round(at, [15.0, 15.0], [255, 226, 130], 0.9, true),
        Shape::Round(at, [8.0, 8.0], [240, 172, 48], 1.0, false),
        Shape::Round(at, [5.8, 5.8], [255, 252, 232], 1.0, false),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_game::wall::parts;
    use wusel_game::world::Edge;

    fn line(w: i32, h: i32, starts: &[(Pos, u8)]) -> Line {
        let side = parts(w, h, Edge::End, starts, &|_| 0);
        Line::new(w, h, &side, |p| p.x > w / 2)
    }

    #[test]
    fn a_stone_every_few_steps_from_edge_to_edge() {
        let l = line(128, 128, &[(Pos::new(30, 64), 1), (Pos::new(98, 64), 2)]);
        assert!(l.posts.len() > 20, "{}", l.posts.len());
        // one after the other, and nothing else
        assert_eq!(l.links.len(), l.posts.len() - 1);
        let ends = |n: usize| l.links.iter().filter(|k| k.contains(&n)).count();
        let once: Vec<usize> = (0..l.posts.len()).filter(|n| ends(*n) == 1).collect();
        assert_eq!(once.len(), 2);
        assert!((0..l.posts.len()).all(|n| (1..=2).contains(&ends(n))));
        let rows = once.iter().map(|n| l.posts[*n].at[1]);
        assert!(rows.clone().any(|y| y < 5.0) && rows.clone().any(|y| y > 122.0));
        for [a, b] in &l.links {
            let (a, b) = (flat(l.posts[*a].at), flat(l.posts[*b].at));
            let d = (a[0] - b[0]).hypot((a[1] - b[1]) * 1.5);
            assert!((30.0..130.0).contains(&d), "{a:?} {b:?}");
        }
        assert!(l.posts.iter().any(|p| p.water) && l.posts.iter().any(|p| !p.water));
    }

    #[test]
    fn three_sides_meet() {
        let l = line(128, 128, &[(Pos::new(30, 30), 1), (Pos::new(98, 40), 2), (Pos::new(60, 100), 3)]);
        let ends = |n: usize| l.links.iter().filter(|k| k.contains(&n)).count();
        assert_eq!((0..l.posts.len()).filter(|n| ends(*n) == 1).count(), 3);
        assert!((0..l.posts.len()).all(|n| ends(n) > 0));
    }

    #[test]
    fn no_wall() {
        assert!(Line::new(4, 4, &[1; 16], |_| false).posts.is_empty());
        // one cell alone is a stone alone
        let mut side = [1; 16];
        side[5] = 0;
        let l = Line::new(4, 4, &side, |_| false);
        assert_eq!((l.posts.len(), l.links.len()), (1, 0));
        assert_eq!(l.posts[0].at, [1.0, 1.0]);
    }

    #[test]
    fn the_light_has_no_holes() {
        let camera = Camera { center: [0.0; 2], zoom: 1.5 };
        let [top, band, foot] = strip(&camera, [10.0, 20.0, 88.0], [12.0, 19.0, 87.0]);
        assert_eq!(band[0] + band[2], 12.0);
        assert!(top[1] < band[1] && foot[1] + foot[3] > band[1] + band[3]);
        assert_eq!(steps([60.0, 0.0], 1.0, true), 1);
        assert_eq!(steps([60.0, 30.0], 1.0, true), 20);
        assert_eq!(steps([600.0, 300.0], 9.0, true), 48);
    }

    #[test]
    fn pictures() {
        for picture in [stone(), buoy(), lamp()] {
            let pixels = paint(&picture);
            assert_eq!(pixels.len(), (40 * 92 * 4 * 4) as usize);
            assert!(pixels.chunks(4).any(|p| p[3] == 255) && pixels[3] == 0);
        }
        // inside and outside
        let square = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
        assert!(edge(&square, [0.0, 0.0]) < 0.0 && edge(&square, [3.0, 0.0]) == 2.0);
    }

    #[test]
    fn sinking() {
        let s = SpriteRef { page: 0, uv: [0.0, 0.0, 1.0, 1.0], size: [40.0, 92.0], offset: [-20.0, -84.0], fine: None };
        assert_eq!(sunk(s, 0.0).map(|s| (s.0.size[1], s.1)), Some((92.0, 0.0)));
        // the ground is at the same height as before
        let (half, down) = sunk(s, 42.0).unwrap();
        assert_eq!(half.size[1] + half.offset[1] + down, 0.0);
        assert!(sunk(s, 84.0).is_none());
    }
}
