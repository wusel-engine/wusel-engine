// SPDX-License-Identifier: GPL-3.0-or-later

//! Where the nodes of a map lie on a picture of it, for marks on the picture. Nobody needs the
//! map's file for it, only how large it is.

use crate::ground::Grid;
use wusel_match::GameId;

/// Of a picture without empty borders ([`crate::whole`]). Places on it are parts of its width and
/// height, 0 to 1 to the right and down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    game: GameId,
    columns: i32,
    rows: i32,
}

impl Layout {
    pub fn new(game: GameId, columns: u16, rows: u16) -> Layout {
        Layout { game, columns: columns.max(1).into(), rows: rows.max(1).into() }
    }

    fn slanted(&self) -> bool {
        matches!(self.game, GameId::S3 | GameId::S4)
    }

    /// The land has no edges.
    pub fn wraps(&self) -> bool {
        !self.slanted()
    }

    /// Below the last row the land goes on so many columns further to the right: node `(x, rows)` is
    /// node `(x + shift, 0)`.
    fn shift(&self) -> i32 {
        if self.game == GameId::S1 { self.rows / 2 % self.columns } else { 0 }
    }

    /// Width and height in the picture's cells, as [`crate::Ground::extent`].
    fn extent(&self) -> (f32, f32) {
        let (w, h) = (self.columns as f32, self.rows as f32);
        if self.slanted() { (w + h / 2.0, h * Grid::Skewed.row_height()) } else { (w * 2.0, h * Grid::Triangles.row_height()) }
    }

    /// Width divided by height of the picture.
    pub fn aspect(&self) -> f32 {
        let (w, h) = self.extent();
        w / h
    }

    /// Where a node is; also between two nodes, or beyond the edge.
    pub fn place(&self, (x, y): (f32, f32)) -> (f32, f32) {
        let (w, h) = self.extent();
        let rows = self.rows as f32;
        if self.slanted() {
            return ((x + 0.5 + (rows - y - 0.5) / 2.0) / w, (y + 0.5) / rows);
        }
        let across = if y.fract() == 0.0 { 2.0 * x + (y as i64 & 1) as f32 } else { 2.0 * x + 0.5 };
        ((across + 0.5) / w, y * Grid::Triangles.row_height() / h)
    }

    /// Where a node is seen: on land without edges always within the picture.
    pub fn seen(&self, (x, y): (u16, u16)) -> (f32, f32) {
        let (u, v) = self.place((x.into(), y.into()));
        if self.wraps() { (u.rem_euclid(1.0), v) } else { (u, v) }
    }

    /// The other way: a place on the picture in columns and rows, whole numbers at the nodes. On
    /// land without edges they may lie beyond the last ones.
    pub fn point(&self, (u, v): (f32, f32)) -> (f32, f32) {
        let (w, rows) = (self.extent().0, self.rows as f32);
        if self.slanted() {
            let y = v * rows - 0.5;
            return (u * w - (rows - y - 0.5) / 2.0 - 0.5, y);
        }
        ((u * w - 1.0) / 2.0, v * rows)
    }

    /// The node somebody points at.
    pub fn node(&self, at: (f32, f32)) -> Option<(u16, u16)> {
        let (x, y) = self.point(at);
        let row = y.round();
        // the nodes of the row, not of the place between two rows
        let x = if self.slanted() { x + (row - y) / 2.0 } else { x + 0.25 - (row as i64 & 1) as f32 / 2.0 };
        self.inside((x.round() as i32, row as i32))
    }

    /// A node by numbers that may lie beyond the edge.
    pub fn inside(&self, (x, y): (i32, i32)) -> Option<(u16, u16)> {
        if self.wraps() {
            let x = x + y.div_euclid(self.rows) * self.shift();
            return Some((x.rem_euclid(self.columns) as u16, y.rem_euclid(self.rows) as u16));
        }
        let there = (0..self.columns).contains(&x) && (0..self.rows).contains(&y);
        there.then_some((x as u16, y as u16))
    }

    /// The corners of a rectangle of nodes, one after the other. Over the edge of the land it is
    /// there several times, each part once within the picture.
    pub fn corners(&self, left: u16, top: u16, width: u16, height: u16) -> Vec<[(f32, f32); 4]> {
        let copies = if self.wraps() { -2..=2 } else { 0..=0 };
        let (l, t) = (f32::from(left) - 0.5, f32::from(top) - 0.5);
        let (r, b) = (l + f32::from(width), t + f32::from(height));
        let mut out = Vec::new();
        for (i, j) in copies.clone().flat_map(|j| copies.clone().map(move |i| (i, j))) {
            let (dx, dy) = ((i * self.columns - j * self.shift()) as f32, (j * self.rows) as f32);
            let c = [(l, t), (r, t), (r, b), (l, b)].map(|(x, y)| self.edge((x + dx, y + dy)));
            let across = |f: fn(f32, f32) -> f32, from: f32| c.iter().fold(from, |a, p| f(a, p.0));
            let seen = across(f32::max, f32::MIN) > 0.001 && across(f32::min, f32::MAX) < 0.999 && c[2].1 > 0.001 && c[0].1 < 0.999;
            if seen {
                out.push(c);
            }
        }
        out
    }

    /// As `place`, but between the nodes, where rows that go to and fro have no side of their own.
    fn edge(&self, (x, y): (f32, f32)) -> (f32, f32) {
        if self.slanted() {
            return self.place((x, y));
        }
        let (w, h) = self.extent();
        ((2.0 * x + 1.0) / w, y * Grid::Triangles.row_height() / h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [GameId; 5] = [GameId::S1, GameId::S2, GameId::S3, GameId::S4, GameId::Wl];

    #[test]
    fn every_node_is_found_again() {
        for game in ALL {
            let l = Layout::new(game, 64, 48);
            for (x, y) in (0..64).flat_map(|x| (0..48).map(move |y| (x, y))) {
                let (u, v) = l.place((x as f32, y as f32));
                let u = if l.wraps() { u.rem_euclid(1.0) } else { u };
                assert!((0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v), "{game:?} {x} {y}: {u} {v}");
                for (du, dv) in [(0.0, 0.0), (0.002, 0.002), (-0.002, 0.003)] {
                    // the rows at the edge have a little less room
                    if v + dv >= 0.0 {
                        assert_eq!(l.node((u + du, v + dv)), Some((x as u16, y as u16)), "{game:?} {u} {v}");
                    }
                }
            }
        }
    }

    #[test]
    fn beyond_the_land() {
        assert_eq!(Layout::new(GameId::S4, 64, 64).node((0.01, 0.01)), None);
        assert!(Layout::new(GameId::S2, 64, 64).node((0.01, 0.01)).is_some());
        // a world of Settlers I goes on half a world to the side
        assert_eq!(Layout::new(GameId::S1, 64, 64).inside((3, 64)), Some((35, 0)));
        assert_eq!(Layout::new(GameId::S1, 64, 64).inside((35, -1)), Some((3, 63)));
    }

    #[test]
    fn an_area_over_the_edge() {
        let l = Layout::new(GameId::S2, 64, 64);
        assert_eq!(l.corners(10, 10, 20, 20).len(), 1);
        assert_eq!(l.corners(54, 10, 20, 20).len(), 2);
        assert_eq!(l.corners(54, 54, 20, 20).len(), 4);
        assert_eq!(Layout::new(GameId::S4, 64, 64).corners(0, 0, 64, 64).len(), 1);
        // all of it is within the picture somewhere
        for game in ALL {
            let l = Layout::new(game, 64, 64);
            for (x, y) in [(5u16, 5u16), (60, 3), (33, 61)] {
                let at = l.place((x.into(), y.into()));
                let at = if l.wraps() { (at.0.rem_euclid(1.0), at.1) } else { at };
                let inside = |c: &[(f32, f32); 4]| {
                    let sides = (0..4).map(|i| {
                        let (a, b) = (c[i], c[(i + 1) % 4]);
                        (b.0 - a.0) * (at.1 - a.1) - (b.1 - a.1) * (at.0 - a.0)
                    });
                    sides.clone().all(|s| s >= -1e-4) || sides.clone().all(|s| s <= 1e-4)
                };
                let (w, h) = if l.wraps() { (9, 9) } else { (3, 3) };
                // (over the edge, but the same way as the land goes on there)
                let before = if l.wraps() { 4 } else { 1 };
                let (left, top) = l.inside((i32::from(x) - before, i32::from(y) - before)).unwrap();
                if l.wraps() || x.max(y) < 63 {
                    assert!(l.corners(left, top, w, h).iter().any(inside), "{game:?} {x} {y}");
                }
            }
        }
    }
}
