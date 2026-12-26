// SPDX-License-Identifier: GPL-3.0-or-later

//! Where the nodes of a land are in its picture, in the pixels of the crates
//! that draw it. All games lay their land out in rows of nodes, with high
//! ground moved up; the measures differ, and what is beyond the edges.

use crate::landscape::{HEIGHT_PX, TILE_H, TILE_W};
use wusel_map::grid::Hex;
use wusel_map_ui::canvas::cloth::{self, Patch, Tint};
use wusel_map_ui::eye::{Eye, Measure};
use wusel_match::Match;
use wusel_match::starts::Node;
use wusel_view_s2::scene::Grid as Grid2;
use wusel_view_wl::scene as wl;

/// A node by numbers that may lie beyond the edges.
pub type Far = (i32, i32);

pub struct Ground {
    pub width: i32,
    pub height: i32,
    /// From a node to the next one in its row, and from a row to the next one.
    pub across: f32,
    pub down: f32,
    /// Every row begins half a node to the left of the one above; else the odd
    /// ones lie half a node to the right.
    slanted: bool,
    /// The land has no edges.
    pub wraps: bool,
    /// Below the last row it goes on so many nodes further to the right.
    shift: i32,
    /// How far each node is moved up, row by row, and the most of them.
    lifts: Vec<f32>,
    highest: f32,
}

impl Ground {
    pub fn of(m: &Match) -> Option<Ground> {
        let make = |(width, height), (across, down), slanted, shift, lifts: Vec<f32>| {
            let highest = lifts.iter().copied().fold(0.0, f32::max);
            Ground { width, height, across, down, slanted, wraps: !slanted, shift, lifts, highest }
        };
        // (that of a match of several games is the land of Settlers IV)
        if let Some(g) = m.s4() {
            let lifts = g.world.height.iter().map(|h| (f32::from(*h) * HEIGHT_PX).floor()).collect();
            return Some(make((g.world.w as i32, g.world.h as i32), (TILE_W, TILE_H), true, 0, lifts));
        }
        if let Some(g) = m.s3() {
            use wusel_s3::ground::Ground as _;
            use wusel_view_s3::grid::{HEIGHT_STEP, POINT_WIDTH, ROW_HEIGHT};
            let (land, (w, h)) = (g.land()?, g.size());
            let lifts = land.places().map(|p| f32::from(land.height(p)) * HEIGHT_STEP).collect();
            return Some(make((w as i32, h as i32), (POINT_WIDTH, ROW_HEIGHT), true, 0, lifts));
        }
        if let Some(g) = m.s2() {
            let size = g.world.size();
            let grid = if g.players.iter().any(|p| p.is_first()) { Grid2::FIRST } else { Grid2::SECOND };
            let lifts = size.points().map(|p| f32::from(g.world.height(p)) * grid.step as f32).collect();
            let measure = (grid.width as f32, grid.height as f32);
            return Some(make((size.w.into(), size.h.into()), measure, false, size.shift.into(), lifts));
        }
        let g = m.wl()?;
        let size = g.ground.size;
        let lifts = size.points().map(|p| f32::from(g.ground[p].height) * wl::LIFT as f32).collect();
        Some(make((size.w.into(), size.h.into()), (wl::WIDTH as f32, wl::ROW as f32), false, 0, lifts))
    }

    /// The node of the map for one beyond its edges.
    pub fn wrap(&self, (x, y): Far) -> Option<Node> {
        if self.wraps {
            let x = x + y.div_euclid(self.height) * self.shift;
            return Some((x.rem_euclid(self.width) as u16, y.rem_euclid(self.height) as u16));
        }
        ((0..self.width).contains(&x) && (0..self.height).contains(&y)).then_some((x as u16, y as u16))
    }

    /// Where a node would be on ground of height 0; also between two of a row.
    pub fn flat(&self, x: f32, y: i32) -> (f32, f32) {
        let side = if self.slanted { -y as f32 / 2.0 } else { (y & 1) as f32 / 2.0 };
        ((x + side) * self.across, y as f32 * self.down)
    }

    fn lift(&self, at: Far) -> f32 {
        // (beyond an edge it is as high as there)
        let near = || (at.0.clamp(0, self.width - 1) as u16, at.1.clamp(0, self.height - 1) as u16);
        let (x, y) = self.wrap(at).unwrap_or_else(near);
        self.lifts.get(usize::from(y) * self.width as usize + usize::from(x)).copied().unwrap_or(0.0)
    }

    /// Where a node is seen.
    pub fn place(&self, at: Far) -> (f32, f32) {
        let (x, y) = self.flat(at.0 as f32, at.1);
        (x, y - self.lift(at))
    }

    /// The node somebody points at: of two that are equally near the one in
    /// front.
    pub fn under(&self, at: (f32, f32)) -> Far {
        let rows = (at.1 / self.down).floor() as i32 - 1..=((at.1 + self.highest) / self.down).ceil() as i32 + 1;
        let mut best = (f32::INFINITY, (0, 0));
        for y in rows {
            let x = (at.0 / self.across - self.flat(0.0, y).0 / self.across).round() as i32;
            for x in x - 1..=x + 1 {
                let p = self.place((x, y));
                let d = (p.0 - at.0).powi(2) + ((p.1 - at.1) * self.across / self.down * 0.9).powi(2);
                if d <= best.0 {
                    best = (d, (x, y));
                }
            }
        }
        best.1
    }

    /// How large the land is, for land that goes on at its edges: after that it
    /// begins again.
    fn period(&self) -> (f32, f32) {
        (self.width as f32 * self.across, self.height as f32 * self.down)
    }

    /// Left, top, right, bottom of all there is.
    pub fn bounds(&self) -> [f32; 4] {
        let (w, h) = self.period();
        [if self.slanted { -h / self.down / 2.0 * self.across } else { 0.0 }, 0.0, w, h]
    }

    /// That copy of a node which is nearest to a place in the picture.
    pub fn near(&self, node: Node, to: (f32, f32)) -> Far {
        let (x, y) = (i32::from(node.0), i32::from(node.1));
        if !self.wraps {
            return (x, y);
        }
        let (w, h) = self.period();
        let below = ((to.1 - self.flat(0.0, y).1) / h).round() as i32;
        let (x, y) = (x - below * self.shift, y + below * self.height);
        (x + ((to.0 - self.flat(x as f32, y).0) / w).round() as i32 * self.width, y)
    }

    /// The land cannot get lost out of sight.
    pub fn keep(&self, eye: &mut Eye) {
        let [left, top, right, bottom] = self.bounds();
        let (x, y) = eye.middle;
        if self.wraps {
            let (w, h) = self.period();
            // over the upper or lower edge people come out further to the side
            let x = x + y.div_euclid(h) * self.shift as f32 * self.across;
            eye.middle = (x.rem_euclid(w), y.rem_euclid(h));
            return;
        }
        let within = |v: f32, from: f32, to: f32, half: f32| {
            let half = (half - BEYOND).max(0.0);
            if from + half > to - half { (from + to) / 2.0 } else { v.clamp(from + half, to - half) }
        };
        let half = [eye.size.0, eye.size.1].map(|s| s as f32 / eye.zoom / 2.0);
        let y = within(y, top, bottom, half[1]);
        // (the rows lean: what is beside them is not nothing, but it is no land either)
        let lean = -y / self.down / 2.0 * self.across;
        let x = within(x, lean, lean + self.width as f32 * self.across, half[0]);
        eye.middle = (x.clamp(left, right), y);
    }

    /// The zoom at which all of the land is in a picture of this size.
    pub fn whole(&self, size: (u32, u32)) -> f32 {
        let [left, top, right, bottom] = self.bounds();
        (size.0 as f32 / (right - left)).min(size.1 as f32 / (bottom - top))
    }

    /// The same place again, so many lands further to the right and down.
    pub fn copy(&self, (x, y): Far, (right, down): (i32, i32)) -> Far {
        (x + right * self.width - down * self.shift, y + down * self.height)
    }

    /// A place between two nodes of a row, half a row above it: a corner of a
    /// rectangle of nodes. Its left and right edges go straight, wherever the
    /// rows begin.
    pub fn between(&self, x: f32, y: i32) -> (f32, f32) {
        let side = if self.slanted { (0.5 - y as f32) / 2.0 } else { 0.25 };
        ((x + side) * self.across, (y as f32 - 0.5) * self.down - self.lift((x.round() as i32, y)))
    }

    /// Every node that is seen, from the back to the front, or every `step`th
    /// of every `step`th row: always the same ones, wherever somebody looks.
    pub fn each(&self, eye: &Eye, step: i32, mut f: impl FnMut(Far, Node, (f32, f32))) {
        let step = step.max(1);
        let (from, to) = (eye.to_land((0.0, 0.0)), eye.to_land((eye.size.0 as f32, eye.size.1 as f32)));
        let first = ((from.1 / self.down).floor() as i32 - 1).div_euclid(step) * step;
        let last = ((to.1 + self.highest) / self.down).ceil() as i32 + 1;
        for y in (first..=last).step_by(step as usize) {
            let side = self.flat(0.0, y).0;
            // (rows that lean would take the pattern with them)
            let lean = if self.slanted { y.div_euclid(2) } else { 0 };
            let first = ((from.0 - side) / self.across).floor() as i32 - 1;
            let last = ((to.0 - side) / self.across).ceil() as i32 + 1;
            for x in ((first - lean).div_euclid(step) * step + lean..=last).step_by(step as usize) {
                if let Some(node) = self.wrap((x, y)) {
                    f((x, y), node, eye.to_screen(self.place((x, y))));
                }
            }
        }
    }

    /// Colours over the land.
    pub fn cloth(&self, eye: &Eye, tint: impl Fn(Node) -> Option<Tint>) -> Vec<Patch> {
        let measure = Measure { across: self.across, down: self.down, lift: 1.0 };
        let far = |p: Hex| if self.slanted { (p.a, p.b) } else { (p.a - ((p.b + 1) >> 1), p.b) };
        cloth::lay(eye, &measure, self.highest.ceil() as u16, 0.0, |p| {
            let far = far(p);
            Some((self.lift(far), tint(self.wrap(far)?)))
        })
    }

    /// The node that is seen nearest to `at` of those that are `good`, so many
    /// pixels around it.
    pub fn beside(&self, eye: &Eye, at: Far, far: f32, good: impl Fn(Node) -> bool) -> Option<Node> {
        let side = 2 * far.ceil() as u32;
        let part = Eye { middle: self.place(at), size: (side, side), ..*eye };
        let mut best = (far, None);
        self.each(&part, 1, |_, node, p| {
            let d = (p.0 - side as f32 / 2.0).hypot(p.1 - side as f32 / 2.0);
            if d <= best.0 && good(node) {
                best = (d, Some(node));
            }
        });
        best.1
    }
}

/// Pixels of the land that can be seen beyond its edges.
const BEYOND: f32 = 32.0;

#[cfg(test)]
mod tests {
    use super::*;

    fn ground(slanted: bool, shift: i32) -> Ground {
        let lifts: Vec<f32> = (0..64 * 48).map(|i| (i % 7) as f32 * 2.0).collect();
        Ground { width: 64, height: 48, across: 24.0, down: 12.0, slanted, wraps: !slanted, shift, lifts, highest: 12.0 }
    }

    fn all() -> [Ground; 3] {
        [ground(true, 0), ground(false, 0), ground(false, 24)]
    }

    #[test]
    fn every_node_is_found_under_its_place() {
        for g in all() {
            for at in (0..48).flat_map(|y| (0..64).map(move |x| (x, y))) {
                assert_eq!(g.under(g.place(at)), at);
            }
        }
    }

    #[test]
    fn a_good_node_beside_the_pointer_is_found() {
        let eye = Eye { middle: (0.0, 0.0), zoom: 0.5, size: (640, 480) };
        for g in all() {
            let at = (20, 20);
            assert_eq!(g.beside(&eye, at, 8.0, |_| true), Some((20, 20)));
            // rows are closer together than the nodes of a row: what counts is what is seen
            let good = |n: Node| n == (20, 23) || n == (24, 20);
            assert_eq!(g.beside(&eye, at, 32.0, good), Some((20, 23)));
            assert_eq!(g.beside(&eye, at, 8.0, good), None);
        }
    }

    #[test]
    fn colours_lie_where_the_nodes_are() {
        for g in all() {
            let eye = Eye { middle: (300.0, 250.0), zoom: 1.0, size: (400, 300) };
            let mut seen = 0;
            g.each(&eye, 1, |_, node, at| {
                if !(0.0..400.0).contains(&at.0) || !(0.0..300.0).contains(&at.1) {
                    return;
                }
                let all = g.cloth(&eye, |n| (n == node).then(|| Tint::plain([255; 4])));
                let here = all.iter().any(|p| (p.across[0]..p.across[2]).contains(&at.0) && (p.tops[1]..p.lows[1]).contains(&at.1));
                assert!(here, "{node:?} at {at:?}");
                seen += 1;
            });
            assert!(seen > 300, "{seen}");
        }
    }

    #[test]
    fn a_copy_is_the_same_node() {
        for g in all() {
            for to in [(0.0, 0.0), (700.0, 300.0), (-900.0, 1400.0), (5000.0, -2000.0)] {
                for node in [(0, 0), (63, 47), (20, 11)] {
                    let far = g.near(node, to);
                    assert_eq!(g.wrap(far), Some(node));
                    if g.wraps {
                        let p = g.flat(far.0 as f32, far.1);
                        assert!((p.0 - to.0).abs() <= 64.0 * 12.0 + 1.0 && (p.1 - to.1).abs() <= 48.0 * 6.0 + 1.0, "{p:?} {to:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn whoever_leaves_the_land_sees_the_same_as_before() {
        for g in &all()[1..] {
            for middle in [(100.0, -40.0), (-50.0, 600.0), (2000.0, 100.0)] {
                let mut eye = Eye { middle, zoom: 1.0, size: (640, 480) };
                let before = g.wrap(g.under(eye.middle));
                g.keep(&mut eye);
                assert_eq!(g.wrap(g.under(eye.middle)), before, "{middle:?}");
            }
        }
    }

    #[test]
    fn the_same_nodes_are_shown_wherever_somebody_looks() {
        for g in all() {
            let nodes = |middle, rim: f32| {
                let mut out = Vec::new();
                g.each(&Eye { middle, zoom: 1.0, size: (400, 300) }, 3, |far, node, at| {
                    assert_eq!(g.wrap(far), Some(node));
                    if (rim..400.0 - rim).contains(&at.0) && (rim..300.0 - rim).contains(&at.1) {
                        out.push(far);
                    }
                });
                out
            };
            // whatever is well in sight of the one is there for the other
            let (a, b) = (nodes((300.0, 250.0), 40.0), nodes((310.0, 255.0), 0.0));
            assert!(a.len() > 12 && a.iter().all(|n| b.contains(n)), "{} {}", a.len(), b.len());
        }
    }
}
