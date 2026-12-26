// SPDX-License-Identifier: GPL-3.0-or-later

//! Places, distances and exact symmetries.
//!
//! Every game's ground is a grid of points with six neighbours each. All
//! geometry (brushes, turning, mirroring) is done in one set of axes, [`Hex`]:
//! `a` runs to the right, `b` down and to the left. Settlers I, III and IV
//! store their maps in just these axes ([`Rows::Slanted`]); Settlers II and
//! Widelands move every other row by half a point ([`Rows::Shifted`]).

use crate::doc::Game;

/// A place, or the step from one place to another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Hex {
    pub a: i32,
    pub b: i32,
}

pub const fn hex(a: i32, b: i32) -> Hex {
    Hex { a, b }
}

/// Right, down right, down left, left, up left, up right.
pub const DIRS: [Hex; 6] = [hex(1, 0), hex(1, 1), hex(0, 1), hex(-1, 0), hex(-1, -1), hex(0, -1)];
pub const EAST: usize = 0;
pub const SOUTH_EAST: usize = 1;
pub const SOUTH_WEST: usize = 2;
pub const WEST: usize = 3;
pub const NORTH_WEST: usize = 4;
pub const NORTH_EAST: usize = 5;

impl std::ops::Add for Hex {
    type Output = Hex;
    fn add(self, o: Hex) -> Hex {
        hex(self.a + o.a, self.b + o.b)
    }
}

impl std::ops::Sub for Hex {
    type Output = Hex;
    fn sub(self, o: Hex) -> Hex {
        hex(self.a - o.a, self.b - o.b)
    }
}

impl Hex {
    /// Steps from here to (0, 0).
    pub fn steps(self) -> i32 {
        self.a.abs().max(self.b.abs()).max((self.a - self.b).abs())
    }

    /// Square of the straight distance to (0, 0); neighbours are 1 apart.
    pub fn straight2(self) -> i32 {
        self.a * self.a - self.a * self.b + self.b * self.b
    }

    /// All places at most `r` steps from (0, 0), row by row.
    pub fn within(r: i32) -> impl Iterator<Item = Hex> {
        (-r..=r).flat_map(move |b| ((-r).max(b - r)..=r.min(b + r)).map(move |a| hex(a, b)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rows {
    /// Every row starts half a point left of the row above it.
    Slanted,
    /// Odd rows lie half a point to the right.
    Shifted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grid {
    pub w: i32,
    pub h: i32,
    pub rows: Rows,
    /// The left edge meets the right one, the top the bottom.
    pub wraps: bool,
}

impl Grid {
    pub fn new(ground: Game, w: u16, h: u16) -> Self {
        let (rows, wraps) = match ground {
            Game::S1 => (Rows::Slanted, true),
            Game::S2 | Game::Widelands => (Rows::Shifted, true),
            Game::S3 | Game::S4 => (Rows::Slanted, false),
        };
        Grid { w: w as i32, h: h as i32, rows, wraps }
    }

    pub fn len(&self) -> usize {
        self.w as usize * self.h as usize
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn xy(&self, i: usize) -> (u16, u16) {
        ((i as i32 % self.w) as u16, (i as i32 / self.w) as u16)
    }

    pub fn index(&self, x: u16, y: u16) -> Option<usize> {
        let (x, y) = (x as i32, y as i32);
        (x < self.w && y < self.h).then(|| (y * self.w + x) as usize)
    }

    pub fn hex(&self, i: usize) -> Hex {
        let (x, y) = (i as i32 % self.w, i as i32 / self.w);
        match self.rows {
            Rows::Slanted => hex(x, y),
            Rows::Shifted => hex(x + ((y + 1) >> 1), y),
        }
    }

    /// The point at a place; `None` beyond the edge of a map that has one.
    pub fn at(&self, p: Hex) -> Option<usize> {
        let (mut x, mut y) = match self.rows {
            Rows::Slanted => (p.a, p.b),
            Rows::Shifted => (p.a - ((p.b + 1) >> 1), p.b),
        };
        if self.wraps {
            x = x.rem_euclid(self.w);
            y = y.rem_euclid(self.h);
        } else if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return None;
        }
        Some((y * self.w + x) as usize)
    }

    pub fn step(&self, i: usize, dir: usize) -> Option<usize> {
        self.at(self.hex(i) + DIRS[dir])
    }

    pub fn neighbours(&self, i: usize) -> impl Iterator<Item = usize> + use<> {
        let (grid, p) = (*self, self.hex(i));
        DIRS.into_iter().filter_map(move |d| grid.at(p + d))
    }

    /// Points at most `r` steps away, each once even on small wrapping maps.
    pub fn around(&self, i: usize, r: i32) -> Vec<usize> {
        let p = self.hex(i);
        let mut out: Vec<usize> = Hex::within(r).filter_map(|d| self.at(p + d)).collect();
        if self.wraps && (2 * r + 1 > self.w || 2 * r + 1 > self.h) {
            out.sort_unstable();
            out.dedup();
        }
        out
    }

    /// The point in the middle of the map as it is shown. (Slanted rows without
    /// an edge fill a rectangle all the same: each begins half a point further
    /// back than the one above it.)
    pub fn middle(&self) -> Hex {
        match self.rows {
            Rows::Slanted if self.wraps => hex(self.w / 2 + self.h / 4, self.h / 2),
            _ => self.hex(self.h as usize / 2 * self.w as usize + self.w as usize / 2),
        }
    }

    /// Column and row of a point in the rectangle the map is shown in; on a
    /// slanted map with an edge its own.
    pub fn column(&self, i: usize) -> (i32, i32) {
        let (x, y) = (i as i32 % self.w, i as i32 / self.w);
        match self.rows {
            Rows::Slanted if self.wraps => ((x - ((y + 1) >> 1)).rem_euclid(self.w), y),
            _ => (x, y),
        }
    }

    /// The two steps that lead back to the same point on a wrapping map.
    fn periods(&self) -> [Hex; 2] {
        let down = match self.rows {
            Rows::Slanted => hex(0, self.h),
            Rows::Shifted => hex(self.h / 2, self.h),
        };
        [hex(self.w, 0), down]
    }

    pub fn distance(&self, i: usize, j: usize) -> i32 {
        self.way(i, j).steps()
    }

    /// The shortest way from one point to another, over the edge if the map
    /// has none.
    pub fn way(&self, i: usize, j: usize) -> Hex {
        let d = self.hex(j) - self.hex(i);
        if !self.wraps {
            return d;
        }
        let down = self.periods()[1];
        let mut best = d;
        for y in -1..=1 {
            let (a, b) = (d.a + y * down.a, d.b + y * down.b);
            // the copy in this row nearest to straight above or below
            let middle = b >> 1;
            let a = (a - middle + self.w / 2).rem_euclid(self.w) - self.w / 2 + middle;
            for x in -1..=1 {
                let p = hex(a + x * self.w, b);
                if p.steps() < best.steps() {
                    best = p;
                }
            }
        }
        best
    }

    /// Whether the point lies in the outermost row or column of a map that ends.
    pub fn on_border(&self, i: usize) -> bool {
        let (x, y) = (i as i32 % self.w, i as i32 / self.w);
        !self.wraps && (x == 0 || y == 0 || x == self.w - 1 || y == self.h - 1)
    }

    /// The corners of a point's two triangles. The first has its tip at the
    /// point and its base below, the second lies to the right of the first
    /// and stands on its tip.
    pub fn corners(p: Hex, second: bool) -> [Hex; 3] {
        [p, p + if second { DIRS[EAST] } else { DIRS[SOUTH_WEST] }, p + DIRS[SOUTH_EAST]]
    }

    /// The six triangles around a point, as (owner, second).
    pub fn triangles_around(&self, i: usize) -> [Option<(usize, bool)>; 6] {
        let p = self.hex(i);
        let own = |d: Hex, second| self.at(p + d).map(|j| (j, second));
        let here = hex(0, 0);
        [
            own(DIRS[NORTH_WEST], false),
            own(DIRS[NORTH_WEST], true),
            own(DIRS[NORTH_EAST], false),
            own(here, true),
            own(here, false),
            own(DIRS[WEST], true),
        ]
    }
}

/// Turns by sixths, mirrors and moves places without tearing neighbours apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Transform {
    m: [i32; 4],
    t: Hex,
}

impl Transform {
    pub const NONE: Transform = Transform { m: [1, 0, 0, 1], t: hex(0, 0) };

    /// `turns` sixths clockwise after mirroring left and right if wanted,
    /// about (0, 0).
    pub fn turn(turns: u8, mirrored: bool) -> Self {
        let mut out = if mirrored { Self::linear([-1, 1, 0, 1]) } else { Self::NONE };
        for _ in 0..turns % 6 {
            out = Self::linear([1, -1, 1, 0]).after(&out);
        }
        out
    }

    const fn linear(m: [i32; 4]) -> Self {
        Transform { m, t: hex(0, 0) }
    }

    fn moved(self, by: Hex) -> Self {
        Transform { t: self.t + by, ..self }
    }

    /// The same turn or mirror, but with `centre` staying where it is.
    pub fn about(self, centre: Hex) -> Self {
        self.moved(centre - self.apply(centre))
    }

    pub fn apply(&self, p: Hex) -> Hex {
        self.direction(p) + self.t
    }

    /// Turns a step instead of a place.
    pub fn direction(&self, p: Hex) -> Hex {
        let m = self.m;
        hex(m[0] * p.a + m[1] * p.b, m[2] * p.a + m[3] * p.b)
    }

    /// `first`, then this.
    pub fn after(&self, first: &Transform) -> Transform {
        let (m, f) = (self.m, first.m);
        Transform {
            m: [
                m[0] * f[0] + m[1] * f[2],
                m[0] * f[1] + m[1] * f[3],
                m[2] * f[0] + m[3] * f[2],
                m[2] * f[1] + m[3] * f[3],
            ],
            t: self.apply(first.t),
        }
    }

    /// Where a point's triangle ends up: the new owner, and which of its two.
    pub fn triangle(&self, owner: Hex, second: bool) -> (Hex, bool) {
        let c = Grid::corners(owner, second).map(|p| self.apply(p));
        let top = c.into_iter().min_by_key(|p| (p.b, p.a)).unwrap_or(owner);
        (top, c.iter().filter(|p| p.b == top.b).count() == 2)
    }
}

/// How a map repeats itself. Only exact ones can be had, see [`Grid::symmetry`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Symmetry {
    None,
    /// Mirror at the line from the top left to the bottom right corner.
    Diagonal,
    /// Mirror at the other diagonal.
    AntiDiagonal,
    BothDiagonals,
    /// 180 degrees.
    HalfTurn,
    LeftRight,
    UpDown,
    /// Both mirrors: four parts.
    LeftRightUpDown,
    /// The left half again on the right.
    RepeatAcross,
    RepeatDown,
    /// Four equal parts without mirroring.
    RepeatBoth,
    /// Both mirrors and a repeat: eight parts.
    Eight,
    /// Three parts of a hexagon.
    ThirdTurns { centre: Hex, radius: i32 },
    /// Six parts of a hexagon.
    SixthTurns { centre: Hex, radius: i32 },
    /// Four parts by 90 degrees; no grid of six neighbours can do it.
    QuarterTurns,
    /// So many equal parts side by side and below each other. A map with an
    /// edge can have them too: there the outermost parts end at it.
    Repeat { across: u16, down: u16 },
}

/// Why a symmetry cannot be had on a map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum WhyNot {
    #[error("the rows of this ground are slanted: this mirror would tear neighbours apart")]
    Slanted,
    #[error("the map is not slanted: its diagonals are no mirror lines")]
    NotSlanted,
    #[error("points have six neighbours: a quarter turn would tear them apart")]
    SixNeighbours,
    #[error("only for square maps")]
    NotSquare,
    #[error("only for maps without an edge")]
    HasEdge,
    #[error("the width must be even")]
    OddWidth,
    #[error("the height must be divisible by 4")]
    HeightNotBy4,
    #[error("the height must be even")]
    OddHeight,
    #[error("the hexagon does not fit on the map")]
    DoesNotFit,
    #[error("the map cannot be divided into so many equal parts")]
    UnequalParts,
}

/// A symmetry worked out for one map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Images {
    pub symmetry: Symmetry,
    /// The first one leaves everything where it is.
    pub transforms: Vec<Transform>,
    /// Centre and radius of the hexagon it is limited to.
    limit: Option<(Hex, i32)>,
    /// What leaves a map with an edge comes in on its other side.
    over: bool,
}

impl Images {
    pub fn none() -> Self {
        Images { symmetry: Symmetry::None, transforms: vec![Transform::NONE], limit: None, over: false }
    }

    pub fn parts(&self) -> usize {
        self.transforms.len()
    }

    fn applies(&self, p: Hex) -> bool {
        self.limit.is_none_or(|(centre, r)| (p - centre).steps() <= r)
    }

    fn at(&self, grid: &Grid, p: Hex) -> Option<usize> {
        let p = if self.over { hex(p.a.rem_euclid(grid.w), p.b.rem_euclid(grid.h)) } else { p };
        grid.at(p)
    }

    /// The lines between the parts and the points everything turns around, to
    /// show them on the land. On a map without an edge of one round of it.
    pub fn lines(&self, grid: &Grid) -> (Vec<(Hex, Hex)>, Vec<Hex>) {
        use Symmetry::*;
        let (w, h) = (grid.w, grid.h);
        let below = if grid.wraps { grid.periods()[1] } else { hex(0, h) };
        // a line down at this part of the width, one across at this part of the height
        let column = |n: i32, of: i32| (hex(w * n / of, 0), hex(w * n / of, 0) + below);
        let row = |n: i32, of: i32| {
            let from = hex(below.a * n / of, h * n / of);
            (from, from + hex(w, 0))
        };
        let inner = |of: i32| (if grid.wraps { 0 } else { 1 })..of;
        let columns = |of: i32| inner(of).map(move |n| column(n, of));
        let rows = |of: i32| inner(of).map(move |n| row(n, of));
        let last = (w - 1).min(h - 1);
        let diagonal = (hex(0, 0), hex(last, last));
        let anti = (hex(last, 0), hex(0, last));
        match self.symmetry {
            None | QuarterTurns => (vec![], vec![]),
            Diagonal => (vec![diagonal], vec![]),
            AntiDiagonal => (vec![anti], vec![]),
            BothDiagonals => (vec![diagonal, anti], vec![hex(last / 2, last / 2)]),
            HalfTurn if grid.wraps => {
                let first = if grid.rows == Rows::Slanted { grid.middle() } else { hex(0, 0) };
                let all = [hex(0, 0), hex(w / 2, 0), hex(below.a / 2, h / 2), hex(below.a / 2 + w / 2, h / 2)];
                (vec![], all.map(|p| first + p).to_vec())
            }
            HalfTurn => (rows(2).collect(), vec![hex((w - 1) / 2, (h - 1) / 2)]),
            LeftRight | RepeatAcross => (columns(2).collect(), vec![]),
            UpDown | RepeatDown => (rows(2).collect(), vec![]),
            LeftRightUpDown | RepeatBoth => (columns(2).chain(rows(2)).collect(), vec![]),
            Eight => (columns(4).chain(rows(2)).collect(), vec![]),
            Repeat { across, down } => (columns(across.into()).chain(rows(down.into())).collect(), vec![]),
            ThirdTurns { centre, radius } | SixthTurns { centre, radius } => {
                let corner = |n: usize| centre + hex(DIRS[n % 6].a * radius, DIRS[n % 6].b * radius);
                let every = 6 / self.parts().clamp(1, 6);
                let rays = (0..6).step_by(every).map(|n| (centre, corner(n)));
                (rays.chain((0..6).map(|n| (corner(n), corner(n + 1)))).collect(), vec![centre])
            }
        }
    }

    /// The place of a point; of all its copies on a map without an edge the
    /// one nearest to the centre.
    fn place(&self, grid: &Grid, i: usize) -> Hex {
        match self.limit.and_then(|(centre, _)| Some((centre, grid.at(centre)?))) {
            Some((centre, c)) => centre + grid.way(c, i),
            None => grid.hex(i),
        }
    }

    /// The point and its images with the number of the transform, each point
    /// once.
    pub fn of(&self, grid: &Grid, i: usize) -> Vec<(usize, usize)> {
        let p = self.place(grid, i);
        let mut out = vec![(i, 0)];
        if self.transforms.len() > 1 && self.applies(p) {
            for (n, t) in self.transforms.iter().enumerate().skip(1) {
                if let Some(j) = self.at(grid, t.apply(p)) {
                    if out.iter().all(|&(k, _)| k != j) {
                        out.push((j, n));
                    }
                }
            }
        }
        out
    }

    /// The same for a triangle.
    pub fn of_triangle(&self, grid: &Grid, owner: usize, second: bool) -> Vec<(usize, bool)> {
        let p = self.place(grid, owner);
        let mut out = vec![(owner, second)];
        if Grid::corners(p, second).iter().all(|&c| self.applies(c)) {
            for t in &self.transforms[1..] {
                let (q, s) = t.triangle(p, second);
                if let Some(j) = grid.at(q) {
                    if !out.contains(&(j, s)) {
                        out.push((j, s));
                    }
                }
            }
        }
        out
    }
}

impl Grid {
    /// All kinds of symmetry with the reason why one is not possible here,
    /// for a list in the editor. Hexagons lie in the middle, as large as fits.
    pub fn symmetries(&self) -> Vec<(Symmetry, Result<Images, WhyNot>)> {
        use Symmetry::*;
        let centre = self.middle();
        let mut radius = self.w.min(self.h) / 2 - 1;
        while radius > 1 && self.symmetry(SixthTurns { centre, radius }).is_err() {
            radius -= 1;
        }
        [
            None,
            LeftRight,
            UpDown,
            LeftRightUpDown,
            Diagonal,
            AntiDiagonal,
            BothDiagonals,
            HalfTurn,
            RepeatAcross,
            RepeatDown,
            RepeatBoth,
            Eight,
            ThirdTurns { centre, radius },
            SixthTurns { centre, radius },
            QuarterTurns,
        ]
        .into_iter()
        .map(|s| (s, self.symmetry(s)))
        .collect()
    }

    pub fn symmetry(&self, symmetry: Symmetry) -> Result<Images, WhyNot> {
        use Symmetry::*;
        let (w, h) = (self.w, self.h);
        if let Repeat { across, down } = symmetry {
            return self.repeat(across.into(), down.into());
        }
        let slanted = self.rows == Rows::Slanted;
        let diagonal = Transform::linear([0, 1, 1, 0]);
        let anti = Transform::linear([0, -1, -1, 0]).moved(hex(h - 1, w - 1));
        let [across, down] = self.periods();
        // Both mirrors leave the middle of the map in the middle; column 0
        // (row 0) and the column (row) half a map away stay in place.
        let left_right = Transform::linear([-1, 1, 0, 1]).moved(hex(w, 0));
        let up_down = Transform::linear([1, -1, 0, -1]).moved(down);
        let half_turn = Transform::linear([-1, 0, 0, -1]);
        let square = |t: &[Transform]| {
            if !slanted {
                Err(WhyNot::NotSlanted)
            } else if w != h {
                Err(WhyNot::NotSquare)
            } else {
                Ok(t.to_vec())
            }
        };
        let upright = |t: &[Transform]| {
            if slanted {
                Err(WhyNot::Slanted)
            } else if h % 2 != 0 {
                Err(WhyNot::OddHeight)
            } else {
                Ok(t.to_vec())
            }
        };
        let repeat = |x: bool, y: bool| {
            if !self.wraps {
                Err(WhyNot::HasEdge)
            } else if x && w % 2 != 0 {
                Err(WhyNot::OddWidth)
            } else if y && !slanted && h % 4 != 0 {
                Err(WhyNot::HeightNotBy4)
            } else if y && h % 2 != 0 {
                Err(WhyNot::OddHeight)
            } else {
                let mut out = Vec::new();
                if x {
                    out.push(Transform::NONE.moved(hex(across.a / 2, 0)));
                }
                if y {
                    out.push(Transform::NONE.moved(hex(down.a / 2, down.b / 2)));
                }
                Ok(out)
            }
        };
        let generators = match symmetry {
            None => vec![],
            Diagonal => square(&[diagonal])?,
            AntiDiagonal => square(&[anti])?,
            BothDiagonals => square(&[diagonal, anti])?,
            HalfTurn if self.wraps && !slanted => upright(&[half_turn])?,
            HalfTurn if self.wraps => vec![half_turn.about(self.middle())],
            HalfTurn => vec![half_turn.moved(hex(w - 1, h - 1))],
            LeftRight => upright(&[left_right])?,
            UpDown => upright(&[up_down])?,
            LeftRightUpDown => upright(&[left_right, up_down])?,
            RepeatAcross => repeat(true, false)?,
            RepeatDown => repeat(false, true)?,
            RepeatBoth => repeat(true, true)?,
            Eight => {
                let mut all = upright(&[left_right, up_down])?;
                all.extend(repeat(true, false)?);
                all
            }
            QuarterTurns | Repeat { .. } => return Err(WhyNot::SixNeighbours),
            ThirdTurns { centre, .. } => vec![Transform::turn(2, false).about(centre)],
            SixthTurns { centre, .. } => vec![Transform::turn(1, false).about(centre)],
        };
        let limit = match symmetry {
            ThirdTurns { centre, radius } | SixthTurns { centre, radius } => {
                // all of it on the map, and no point twice
                let fits = if self.wraps {
                    let [x, y] = self.periods();
                    let gap = [x, y, x - y, x + y].map(Hex::steps);
                    gap.into_iter().all(|d| d > 2 * radius)
                } else {
                    DIRS.iter().all(|d| self.at(centre + hex(d.a * radius, d.b * radius)).is_some())
                };
                if radius < 1 || !fits {
                    return Err(WhyNot::DoesNotFit);
                }
                Some((centre, radius))
            }
            _ => Option::None,
        };
        Ok(Images { symmetry, transforms: self.group(&generators, limit.is_some()), limit, over: false })
    }

    /// Whether the map can consist of so many equal parts: with rows that go to
    /// and fro each part has to begin with the same kind of row.
    pub fn divides(&self, across: i32, down: i32) -> bool {
        let rows = if self.rows == Rows::Shifted { 2 } else { 1 };
        across > 0 && down > 0 && self.w % across == 0 && self.h % (rows * down) == 0
    }

    fn repeat(&self, across: i32, down: i32) -> Result<Images, WhyNot> {
        if !self.divides(across, down) {
            return Err(WhyNot::UnequalParts);
        }
        let below = self.periods()[1];
        let step = |x: i32, y: i32| hex(self.w / across * x + below.a / down * y, self.h / down * y);
        let transforms = (0..down).flat_map(|y| (0..across).map(move |x| Transform::NONE.moved(step(x, y)))).collect();
        let symmetry = Symmetry::Repeat { across: across as u16, down: down as u16 };
        Ok(Images { symmetry, transforms, limit: None, over: !self.wraps })
    }

    /// Everything that can be put together from the given transforms.
    fn group(&self, generators: &[Transform], limited: bool) -> Vec<Transform> {
        let mut all = vec![Transform::NONE];
        let mut n = 0;
        while n < all.len() && all.len() <= 24 {
            for g in generators {
                let mut t = g.after(&all[n]);
                if self.wraps && !limited {
                    // the same move written in the shortest way
                    if let Some(i) = self.at(t.t) {
                        t.t = self.hex(i);
                    }
                }
                if !all.contains(&t) {
                    all.push(t);
                }
            }
            n += 1;
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grids() -> Vec<Grid> {
        let mut out = Vec::new();
        for (w, h) in [(16, 16), (24, 16), (20, 18), (15, 12)] {
            for g in [Game::S1, Game::S2, Game::S3, Game::S4, Game::Widelands] {
                out.push(Grid::new(g, w, h));
            }
        }
        out
    }

    #[test]
    fn within_is_a_hexagon() {
        for r in 0..6 {
            let all: Vec<Hex> = Hex::within(r).collect();
            assert_eq!(all.len() as i32, 3 * r * (r + 1) + 1);
            assert!(all.iter().all(|p| p.steps() <= r));
        }
        assert_eq!(hex(2, -1).steps(), 3);
        assert_eq!(hex(1, 1).straight2(), 1);
    }

    /// Who asks which points are near may ask either way.
    #[test]
    fn around_is_what_is_not_far() {
        for g in grids() {
            for i in [0, g.len() / 3, g.len() / 2 + 1, g.len() - 1] {
                for r in [1, 3, 8, 39] {
                    let mut around = g.around(i, r);
                    around.sort_unstable();
                    let near: Vec<usize> = (0..g.len()).filter(|&j| g.distance(i, j) <= r).collect();
                    assert_eq!(around, near, "{g:?} {i} {r}");
                }
            }
        }
    }

    #[test]
    fn neighbours_go_both_ways() {
        for g in grids() {
            for i in 0..g.len() {
                assert_eq!(g.at(g.hex(i)), Some(i));
                for d in 0..6 {
                    if let Some(j) = g.step(i, d) {
                        assert_eq!(g.step(j, (d + 3) % 6), Some(i), "{g:?} {i} {d}");
                        assert_eq!(g.distance(i, j), 1);
                    }
                }
            }
        }
        // Settlers II: the lower right neighbour of an even row is straight
        // below, that of an odd row one further
        let g = Grid::new(Game::S2, 16, 16);
        assert_eq!(g.step(2 * 16 + 5, SOUTH_EAST), Some(3 * 16 + 5));
        assert_eq!(g.step(3 * 16 + 5, SOUTH_EAST), Some(4 * 16 + 6));
    }

    /// Every offered symmetry maps the grid onto itself, neighbours onto
    /// neighbours and triangles onto triangles.
    #[test]
    fn symmetries_keep_neighbours() {
        let mut possible = 0;
        for g in grids() {
            for (kind, images) in g.symmetries() {
                let Ok(images) = images else { continue };
                possible += 1;
                for t in &images.transforms {
                    let place = |i: usize| images.place(&g, i);
                    let inside = |i: usize| images.applies(place(i));
                    let mut seen = vec![false; g.len()];
                    for i in (0..g.len()).filter(|&i| inside(i)) {
                        let j = g.at(t.apply(place(i))).expect("stays on the map");
                        assert!(!std::mem::replace(&mut seen[j], true), "{kind:?} {g:?}");
                        for n in g.neighbours(i).filter(|&n| inside(n)) {
                            let m = g.at(t.apply(place(n))).unwrap();
                            assert_eq!(g.distance(j, m), 1, "{kind:?} {g:?}");
                        }
                        for second in [false, true] {
                            let (q, s) = t.triangle(g.hex(i), second);
                            let mut a = Grid::corners(q, s).map(|p| (p.a, p.b));
                            let mut b = Grid::corners(g.hex(i), second).map(|p| {
                                let p = t.apply(p);
                                (p.a, p.b)
                            });
                            a.sort_unstable();
                            b.sort_unstable();
                            assert_eq!(a, b);
                        }
                    }
                }
                // the images of an image are the same points
                for i in 0..g.len() {
                    let mut all: Vec<usize> = images.of(&g, i).iter().map(|p| p.0).collect();
                    let last = *all.last().unwrap();
                    all.sort_unstable();
                    let mut other: Vec<usize> = images.of(&g, last).iter().map(|p| p.0).collect();
                    other.sort_unstable();
                    assert_eq!(all, other, "{kind:?} {g:?}");
                }
            }
        }
        assert!(possible > 100, "{possible}");
    }

    /// Equal parts: a point has one image in each, at the same place of the
    /// part, also on a map with an edge.
    #[test]
    fn equal_parts() {
        for (g, w, h) in [(Game::S1, 24, 18), (Game::S2, 24, 24), (Game::S3, 24, 18), (Game::S4, 48, 24), (Game::Widelands, 24, 24)] {
            let grid = Grid::new(g, w, h);
            let images = grid.symmetry(Symmetry::Repeat { across: 3, down: 2 }).unwrap();
            assert_eq!(images.parts(), 6);
            let (pw, ph) = (w / 3, h / 2);
            for i in 0..grid.len() {
                let (x, y) = grid.xy(i);
                let mut all: Vec<(u16, u16)> = images.of(&grid, i).into_iter().map(|p| grid.xy(p.0)).collect();
                all.sort_unstable();
                let mut want: Vec<(u16, u16)> = (0..3).flat_map(|a| (0..2).map(move |b| (a * pw + x % pw, b * ph + y % ph))).collect();
                want.sort_unstable();
                assert_eq!(all, want, "{g:?} {x} {y}");
                // within a part neighbours stay neighbours
                for n in grid.neighbours(i) {
                    let (nx, ny) = grid.xy(n);
                    if (nx / pw, ny / ph) != (x / pw, y / ph) {
                        continue;
                    }
                    for ((a, p), (b, q)) in images.of(&grid, i).into_iter().zip(images.of(&grid, n)) {
                        assert!(p == q && grid.distance(a, b) == 1);
                    }
                }
                if g == Game::S2 {
                    let all = images.of_triangle(&grid, i, true);
                    assert!(all.len() == 6 && all.iter().all(|t| t.1));
                }
            }
        }
        let repeat = |g, w, h, across, down| Grid::new(g, w, h).symmetry(Symmetry::Repeat { across, down }).map(|i| i.parts());
        assert_eq!(repeat(Game::S4, 64, 64, 3, 1), Err(WhyNot::UnequalParts));
        assert_eq!(repeat(Game::S2, 64, 66, 1, 3), Ok(3));
        assert_eq!(repeat(Game::S2, 64, 66, 1, 2), Err(WhyNot::UnequalParts));
        assert_eq!(repeat(Game::S4, 1024, 1024, 16, 16), Ok(256));
    }

    #[test]
    fn what_is_offered() {
        let count = |g: Game, w, h, s: Symmetry| {
            Grid::new(g, w, h).symmetry(s).map(|i| i.parts())
        };
        use Symmetry::*;
        assert_eq!(count(Game::S4, 64, 64, BothDiagonals), Ok(4));
        assert_eq!(count(Game::S4, 64, 64, HalfTurn), Ok(2));
        assert_eq!(count(Game::S4, 64, 64, LeftRight), Err(WhyNot::Slanted));
        assert_eq!(count(Game::S4, 64, 64, QuarterTurns), Err(WhyNot::SixNeighbours));
        assert_eq!(count(Game::S3, 64, 32, Diagonal), Err(WhyNot::NotSquare));
        assert_eq!(count(Game::S3, 64, 32, RepeatAcross), Err(WhyNot::HasEdge));
        assert_eq!(count(Game::S2, 64, 48, LeftRightUpDown), Ok(4));
        assert_eq!(count(Game::S2, 64, 48, Eight), Ok(8));
        assert_eq!(count(Game::S2, 64, 48, RepeatBoth), Ok(4));
        assert_eq!(count(Game::S2, 64, 50, RepeatDown), Err(WhyNot::HeightNotBy4));
        assert_eq!(count(Game::S2, 64, 64, Diagonal), Err(WhyNot::NotSlanted));
        let centre = hex(32, 32);
        assert_eq!(count(Game::S4, 64, 64, SixthTurns { centre, radius: 31 }), Ok(6));
        assert_eq!(count(Game::S4, 64, 64, ThirdTurns { centre, radius: 31 }), Ok(3));
        assert_eq!(count(Game::S4, 64, 64, ThirdTurns { centre, radius: 40 }), Err(WhyNot::DoesNotFit));
    }

    #[test]
    fn mirror_is_left_and_right() {
        let g = Grid::new(Game::S2, 16, 16);
        let m = g.symmetry(Symmetry::LeftRight).unwrap();
        // even row: column x and column -x; odd row (shifted): x and -x - 1
        assert_eq!(m.of(&g, 3), [(3, 0), (13, 1)]);
        assert_eq!(m.of(&g, 16 + 3), [(16 + 3, 0), (16 + 12, 1)]);
        // the two triangles of a point swap sides
        assert_eq!(m.of_triangle(&g, 3, false).len(), 2);
        assert!(!m.of_triangle(&g, 3, false)[1].1);
        assert_eq!(m.of_triangle(&g, 3, true)[1], (12, true));
        let m = g.symmetry(Symmetry::UpDown).unwrap();
        assert_eq!(m.of(&g, 2 * 16 + 3), [(2 * 16 + 3, 0), (14 * 16 + 3, 1)]);
        assert_eq!(m.of(&g, 3 * 16 + 3), [(3 * 16 + 3, 0), (13 * 16 + 3, 1)]);
        assert!(m.of_triangle(&g, 2 * 16 + 3, false)[1].1);
    }
}
