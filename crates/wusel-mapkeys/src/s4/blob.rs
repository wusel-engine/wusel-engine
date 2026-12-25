// SPDX-License-Identifier: GPL-3.0-or-later

//! Everything on a map is a blob: four random walks around the middle of a
//! rectangle, and what they enclose is filled.

use super::layout::Cell;
use crate::chance::Chance;
use crate::real::Real;

/// Neighbours of a point as a fill looks at them.
const NEAR: [Cell; 6] = [(-1, -1), (0, -1), (-1, 0), (1, 0), (0, 1), (1, 1)];
const SIDE: i32 = 256;
/// Points around the rectangle that are on the sheet, too.
const EDGE: i32 = 10;
/// The original's list of points that wait is a ring, and what does not fit
/// is forgotten.
const WAITING: usize = 512;
/// Smaller rectangles stay empty.
const LEAST: i32 = 14;
/// A walk or a fill that has got lost ends here. (The original would go on
/// for ever.)
const LOST: usize = 1 << 20;

#[derive(Debug, Clone, Copy)]
pub struct Rect {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl Rect {
    pub fn middle(&self) -> Cell {
        (self.x0 + (self.x1 - self.x0) / 2, self.y0 + (self.y1 - self.y0) / 2)
    }
}

/// What a blob does with its points. `i` is the point's number on the map.
pub trait Paint {
    fn outline(&mut self, _i: usize) {}
    fn fill(&mut self, _i: usize, _at: Cell, _chance: &mut Chance) {}
}

/// A ring of points that wait.
pub struct Waiting<const N: usize> {
    ring: Box<[usize; N]>,
    first: usize,
    last: usize,
}

impl<const N: usize> Waiting<N> {
    pub fn new() -> Self {
        Self { ring: Box::new([0; N]), first: 0, last: 0 }
    }

    pub fn put(&mut self, i: usize) {
        self.ring[self.last] = i;
        self.last = (self.last + 1) % N;
    }

    pub fn take(&mut self) -> Option<usize> {
        if self.first == self.last {
            return None;
        }
        let i = self.ring[self.first];
        self.first = (self.first + 1) % N;
        Some(i)
    }
}

/// The numbers of a point's neighbours; for one beyond the first or the last
/// row it is point 0, as in the original.
pub fn near(i: usize, width: i32) -> [usize; 6] {
    NEAR.map(|(dx, dy)| {
        let n = i as i64 + i64::from(dx) + i64::from(dy) * i64::from(width);
        if (0..i64::from(width) * i64::from(width)).contains(&n) { n as usize } else { 0 }
    })
}

/// The sheet blobs are drawn on, one after the other.
pub struct Sheet {
    /// Points in a row of the map (or of the small picture).
    pub width: i32,
    /// Blobs keep away from the border of the map.
    margin: i32,
    pub chance: Chance,
    mask: Vec<u16>,
    origin: Cell,
}

impl Sheet {
    pub fn new(width: i32, margin: i32, chance: Chance) -> Sheet {
        Sheet { width, margin, chance, mask: vec![0; (SIDE * SIDE) as usize], origin: (0, 0) }
    }

    fn place(&self, (x, y): Cell) -> Option<usize> {
        let (x, y) = (x - self.origin.0, y - self.origin.1);
        ((0..SIDE).contains(&x) && (0..SIDE).contains(&y)).then_some((y * SIDE + x) as usize)
    }

    /// 0: nothing has been there.
    pub fn mark(&self, c: Cell) -> u16 {
        self.place(c).map_or(0, |i| self.mask[i])
    }

    pub fn set_mark(&mut self, c: Cell, v: u16) {
        if let Some(i) = self.place(c) {
            self.mask[i] = v;
        }
    }

    pub fn at(&self, i: usize) -> Cell {
        (i as i32 % self.width, i as i32 / self.width)
    }

    pub fn index(&self, (x, y): Cell) -> usize {
        (y * self.width + x) as usize
    }

    /// A new blob. `None` if there is no room for one.
    pub fn rect(&mut self, from: Cell, to: Cell) -> Option<Rect> {
        let mut r = Rect { x0: from.0, y0: from.1, x1: to.0, y1: to.1 };
        let (m, far) = (self.margin, self.width - self.margin);
        let mut shift = || self.chance.below(m / 2) - m / 4;
        let (mut sx, mut sy) = (0, 0);
        if r.x0 <= m {
            (sx, r.x0) = (shift(), m);
        }
        if r.y0 <= m {
            (sy, r.y0) = (shift(), m);
        }
        if r.x1 >= far {
            (sx, r.x1) = (shift(), far);
        }
        if r.y1 >= far {
            (sy, r.y1) = (shift(), far);
        }
        r = Rect { x0: r.x0 + sx, y0: r.y0 + sy, x1: r.x1 + sx, y1: r.y1 + sy };
        self.mask.fill(0);
        self.origin = (r.x0 - EDGE, r.y0 - EDGE);
        (r.x1 - r.x0 >= LEAST && r.y1 - r.y0 >= LEAST).then_some(r)
    }

    /// The outline.
    pub fn outline(&mut self, r: &Rect, paint: &mut impl Paint) {
        let (mx, my) = r.middle();
        let corners = [(mx, r.y0), (r.x0, my), (mx, r.y1), (r.x1, my), (mx, r.y0)];
        for way in corners.windows(2) {
            let mut at = way[0];
            for _ in 0..LOST {
                if at == way[1] {
                    break;
                }
                at = self.step(at, way[1]);
                paint.outline(self.index(at));
                self.set_mark(at, 1);
            }
        }
    }

    /// One step of a walk: straight on, or a little aside.
    fn step(&mut self, (x, y): Cell, (ex, ey): Cell) -> Cell {
        let (dx, dy) = ((ex - x).abs(), (ey - y).abs());
        let r = self.chance.below(100);
        let q = (Real::from(80) - Real::from(dx.min(dy)) / dx.max(dy) * 100).abs().cut();
        let a = if q < 40 { q + 10 } else { (80 - q) / 3 };
        let cases: &[(bool, Cell)] = if r < a {
            &[(true, ((ex - x).signum(), 0))]
        } else if r < a + q {
            &[
                (ex < x && ey > y, (0, 1)),
                (ex >= x && ey >= y, (1, 1)),
                (ex > x && ey < y, (0, -1)),
                (ex <= x && ey <= y, (-1, -1)),
            ]
        } else {
            &[
                (ex <= x && ey >= y, (-1, 0)),
                (ex > x && ey > y, (0, 1)),
                (ex >= x && ey <= y, (1, 0)),
                (ex < x && ey < y, (0, -1)),
            ]
        };
        let all = 0..self.width;
        let fits = |c: &&(bool, Cell)| c.0 && all.contains(&(x + c.1.0)) && all.contains(&(y + c.1.1));
        cases.iter().find(fits).map_or((x, y), |c| (x + c.1.0, y + c.1.1))
    }

    /// Everything inside the outline.
    pub fn fill(&mut self, r: &Rect, paint: &mut impl Paint) {
        let middle = self.index(r.middle());
        let mut waiting = Waiting::<WAITING>::new();
        let mut reach = |sheet: &mut Sheet, waiting: &mut Waiting<WAITING>, i: usize| {
            waiting.put(i);
            let at = sheet.at(i);
            paint.fill(i, at, &mut sheet.chance);
            sheet.set_mark(at, 1);
        };
        reach(self, &mut waiting, middle);
        for _ in 0..LOST {
            let Some(i) = waiting.take() else { return };
            for n in near(i, self.width) {
                if self.mark(self.at(n)) == 0 {
                    reach(self, &mut waiting, n);
                }
            }
        }
    }

    pub fn blob(&mut self, from: Cell, to: Cell, paint: &mut impl Paint) {
        if let Some(r) = self.rect(from, to) {
            self.outline(&r, paint);
            self.fill(&r, paint);
        }
    }
}
