// SPDX-License-Identifier: GPL-3.0-or-later

//! The places of a map: neighbours, distances, ways, and the groups of points
//! that have to be equal on a symmetric map.

use crate::num::{Noise, Period, root};
use wusel_map::doc::Game;
use wusel_map::grid::{Grid, Images, Rows, Symmetry};

pub const NONE: u32 = u32::MAX;
/// Not reached.
pub const FAR: u16 = u16::MAX;
/// Distances are in sixteenths of a step.
pub const STEP: i32 = 16;

pub struct Space {
    pub game: Game,
    pub grid: Grid,
    /// By point: right, down right, down left, left, up left, up right.
    pub near: Vec<[u32; 6]>,
    pub images: Images,
    /// All points, those that are images of each other in a row.
    members: Vec<u32>,
    /// By point: where its group begins, and how many it has.
    groups: Vec<(u32, u8)>,
    /// By point: place on a plane, 256 = one step.
    places: Vec<(i32, i32)>,
}

impl Space {
    /// `images`: from [`Grid::symmetry`].
    pub fn new(game: Game, grid: Grid, images: Images) -> Self {
        let n = grid.len();
        let near = (0..n)
            .map(|i| {
                let p = grid.hex(i);
                wusel_map::grid::DIRS.map(|d| grid.at(p + d).map_or(NONE, |j| j as u32))
            })
            .collect();
        let places = (0..n)
            .map(|i| {
                let p = grid.hex(i);
                ((2 * p.a - p.b) * 128, p.b * 222)
            })
            .collect();
        let (mut members, mut groups) = (Vec::new(), Vec::new());
        if images.parts() > 1 {
            groups = vec![(NONE, 0u8); n];
            members.reserve(n);
            for i in 0..n {
                if groups[i].0 == NONE {
                    let all = images.of(&grid, i);
                    let start = members.len() as u32;
                    for (j, _) in &all {
                        groups[*j] = (start, all.len() as u8);
                        members.push(*j as u32);
                    }
                }
            }
        }
        Space { game, grid, near, images, members, groups, places }
    }

    pub fn len(&self) -> usize {
        self.near.len()
    }

    pub fn parts(&self) -> usize {
        self.images.parts()
    }

    /// The point and all its images; the first is the same for all of them.
    pub fn orbit(&self, i: usize) -> Vec<usize> {
        match self.groups.get(i) {
            Some(&(start, n)) => {
                self.members[start as usize..start as usize + n as usize].iter().map(|&j| j as usize).collect()
            }
            None => vec![i],
        }
    }

    /// One of the images, the same for all.
    pub fn first(&self, i: usize) -> usize {
        self.groups.get(i).map_or(i, |g| self.members[g.0 as usize] as usize)
    }

    pub fn is_first(&self, i: usize) -> bool {
        self.first(i) == i
    }

    /// Steps to the edge of the hexagon a symmetry by turning is limited to,
    /// less than 0 outside of it.
    fn from_turning_edge(&self, i: usize) -> i32 {
        match self.images.symmetry {
            Symmetry::ThirdTurns { centre, radius } | Symmetry::SixthTurns { centre, radius } => {
                self.grid.at(centre).map_or(i32::MAX, |c| radius - self.grid.distance(c, i))
            }
            _ => i32::MAX,
        }
    }

    /// Gives all images the value of the first one. For values that are equal
    /// but for rounding.
    pub fn even<T: Copy>(&self, values: &mut [T]) {
        for &(start, n) in &self.groups {
            let group = &self.members[start as usize..start as usize + n as usize];
            // each group comes by several times: that does no harm
            let v = values[group[0] as usize];
            for &j in group {
                values[j as usize] = v;
            }
        }
    }

    /// Gives all images the smallest of their values: what was smooth before
    /// stays smooth.
    pub fn least(&self, values: &mut [i32]) {
        for &(start, n) in &self.groups {
            let group = &self.members[start as usize..start as usize + n as usize];
            let v = group.iter().map(|&j| values[j as usize]).min().unwrap_or(0);
            for &j in group {
                values[j as usize] = v;
            }
        }
    }

    pub fn neighbours(&self, i: usize) -> impl Iterator<Item = usize> + use<'_> {
        self.near[i].iter().filter(|&&j| j != NONE).map(|&j| j as usize)
    }

    /// How the plane repeats itself, if it does.
    fn period(&self) -> Option<Period> {
        let (w, h) = (i64::from(self.grid.w), i64::from(self.grid.h));
        let left = if self.grid.rows == Rows::Slanted { h * 128 } else { 0 };
        self.grid.wraps.then_some(Period { w: w * 256, h: h * 222, left })
    }

    /// The straight way from one point to another in 256ths of a step.
    pub fn way(&self, from: usize, to: usize) -> (i64, i64) {
        let (a, b) = (self.places[from], self.places[to]);
        let (mut x, mut y) = (i64::from(b.0 - a.0), i64::from(b.1 - a.1));
        if let Some(Period { w, h, left }) = self.period() {
            let across = |x: i64| (x + w / 2).rem_euclid(w) - w / 2;
            if left == 0 {
                x = across(x);
                y = (y + h / 2).rem_euclid(h) - h / 2;
            } else {
                let ways = [-1, 0, 1].map(|n| (across(x - n * left), y + n * h));
                (x, y) = ways.into_iter().min_by_key(|(x, y)| x * x + y * y).unwrap_or((x, y));
            }
        }
        (x, y)
    }

    /// Straight distance in sixteenths of a step.
    pub fn distance(&self, from: usize, to: usize) -> i32 {
        let (x, y) = self.way(from, to);
        root((x * x + y * y) / 256)
    }

    /// Straight distance of a point to the line between two others.
    pub fn distance_to_line(&self, i: usize, from: usize, to: usize) -> i32 {
        let ((px, py), (dx, dy)) = (self.way(from, i), self.way(from, to));
        let long = dx * dx + dy * dy;
        // how far along the line the nearest place is, in 1024ths
        let t = if long == 0 { 0 } else { ((px * dx + py * dy) * 1024 / long).clamp(0, 1024) };
        let (x, y) = (px - dx * t / 1024, py - dy * t / 1024);
        root((x * x + y * y) / 256)
    }

    /// The point a straight way (256ths of a step) from another.
    pub fn go(&self, from: usize, x: i32, y: i32) -> Option<usize> {
        let b = (2 * y + 222).div_euclid(444);
        let a = (2 * (x + b * 128) + 256).div_euclid(512);
        self.grid.at(self.grid.hex(from) + wusel_map::grid::hex(a, b))
    }

    /// Steps to the edge of a map that has one, or of the part of it that has
    /// images. The same for all images.
    pub fn from_edge(&self, i: usize) -> i32 {
        let border = if self.grid.wraps { i32::MAX } else { self.from_border(i) };
        border.min(self.from_turning_edge(i))
    }

    /// Where there is water whatever the settings say.
    pub fn is_at_edge(&self, i: usize) -> bool {
        self.from_edge(i) < if self.grid.wraps { 2 } else { 9 }
    }

    /// Steps to the first or last row or column, also where the map goes round.
    pub fn from_border(&self, i: usize) -> i32 {
        let (x, y) = self.grid.column(i);
        x.min(y).min(self.grid.w - 1 - x).min(self.grid.h - 1 - y)
    }

    /// Place between the middle of the map (0) and its edge (1024), across
    /// and down.
    pub fn from_middle(&self, i: usize) -> (i32, i32) {
        let (x, y) = self.grid.column(i);
        ((2 * x + 1 - self.grid.w) * 1024 / self.grid.w, (2 * y + 1 - self.grid.h) * 1024 / self.grid.h)
    }

    pub fn middle(&self) -> usize {
        match self.grid.rows {
            Rows::Slanted if self.grid.wraps => self.grid.at(self.grid.middle()).unwrap_or(0),
            _ => self.grid.len() / 2 + self.grid.w as usize / 2,
        }
    }

    /// Points at most `r` steps away.
    pub fn around(&self, i: usize, r: i32) -> Vec<usize> {
        self.grid.around(i, r)
    }

    /// Smooth noise for all points that are `needed`, equal on all images; 0
    /// or anything for the others. `width`: size of the shapes in steps,
    /// `smallest`: of the finest details.
    pub fn noise(&self, seed: u64, width: i32, smallest: i32, same: &Same, needed: impl Fn(usize) -> bool) -> Vec<i32> {
        let (width, smallest) = (i64::from(width.max(1)) * 256, i64::from(smallest.max(1)) * 256);
        let noise = Noise::new(seed, width, smallest, self.period());
        let mut out = vec![0; self.len()];
        // Points in a row are quick, so short gaps are filled.
        const GAP: usize = 16;
        let w = self.grid.w as usize;
        let last = self.places[self.len() - 1].0.max(self.places[w - 1].0);
        let mut rows = noise.rows(self.places[self.len() - w].0.min(0).into(), last.into());
        for (y, row) in out.chunks_mut(w).enumerate() {
            let mut x = 0;
            while let Some(from) = (x..w).find(|x| needed(y * w + x)) {
                let mut end = from + 1;
                while let Some(next) = (end..(end + GAP).min(w)).rfind(|x| needed(y * w + x)) {
                    end = next + 1;
                }
                let (px, py) = self.places[y * w + from];
                rows.row(px.into(), py.into(), &mut row[from..end]);
                x = end;
            }
        }
        if !same.near.is_empty() {
            // around the starts everybody gets the same piece of an endless plane
            let own = Noise::new(seed ^ 1, width, smallest, None);
            for (i, &(site, share)) in same.near.iter().enumerate().filter(|(_, n)| n.1 > 0) {
                if needed(i) {
                    let (x, y) = self.way(site as usize, i);
                    let share = i32::from(share);
                    out[i] = (out[i] * (256 - share) + own.get(x, y) * share) / 256;
                }
            }
        }
        if !self.groups.is_empty() {
            self.sum_up(&mut out);
        }
        out
    }

    /// Gives all images of a point the sum of their values.
    fn sum_up(&self, values: &mut [i32]) {
        let mut at = 0;
        while at < self.members.len() {
            let n = self.groups[self.members[at] as usize].1 as usize;
            let group = &self.members[at..at + n];
            if n > 1 {
                let sum: i32 = group.iter().map(|&i| values[i as usize]).sum();
                // the sum of n values is only about √n times as large
                let v = sum * 256 / root(n as i64 * 65_536);
                for &i in group {
                    values[i as usize] = v;
                }
            }
            at += n;
        }
    }

    /// Steps from the nearest of some points, up to `limit`, only through
    /// points that `pass`.
    pub fn steps(&self, from: impl IntoIterator<Item = usize>, limit: u16, pass: impl Fn(usize) -> bool) -> Vec<u16> {
        self.walk(from, limit, |_, j| pass(j))
    }

    /// The same with a rule for each step from a point to the next.
    pub fn walk(
        &self,
        from: impl IntoIterator<Item = usize>,
        limit: u16,
        step: impl Fn(usize, usize) -> bool,
    ) -> Vec<u16> {
        let mut out = vec![FAR; self.len()];
        let mut front: Vec<u32> = Vec::new();
        for i in from {
            if out[i] == FAR {
                out[i] = 0;
                front.push(i as u32);
            }
        }
        let mut next = Vec::new();
        let mut d = 0;
        while !front.is_empty() && d < limit {
            d += 1;
            for &i in &front {
                for j in self.neighbours(i as usize) {
                    if out[j] == FAR && step(i as usize, j) {
                        out[j] = d;
                        next.push(j as u32);
                    }
                }
            }
            front.clear();
            std::mem::swap(&mut front, &mut next);
        }
        out
    }

    /// Steps to the nearest of the points that are `here`, whatever lies in
    /// between; [`FAR`] beyond the limit. In straight passes over the map:
    /// much faster than walking.
    pub fn far(&self, limit: u16, here: impl Fn(usize) -> bool) -> Vec<u16> {
        let mut out: Vec<u16> = (0..self.len()).map(|i| if here(i) { 0 } else { FAR }).collect();
        if self.grid.wraps {
            while self.pass_around(&mut out) {}
        } else {
            pass_down(&mut out, self.grid.w as usize);
            // the way back is the same upside down
            out.reverse();
            pass_down(&mut out, self.grid.w as usize);
            out.reverse();
        }
        out.iter_mut().filter(|d| **d > limit).for_each(|d| *d = FAR);
        out
    }

    /// One pass down and one up over a map that goes round. Whether anything
    /// has changed.
    fn pass_around(&self, out: &mut [u16]) -> bool {
        let mut changed = false;
        let mut look = |i: usize, near: &[u32]| {
            let best = near.iter().map(|&j| out[j as usize].saturating_add(1)).min();
            if let Some(d) = best.filter(|&d| d < out[i]) {
                out[i] = d;
                changed = true;
            }
        };
        for i in 0..self.len() {
            look(i, &self.near[i][3..]);
        }
        for i in (0..self.len()).rev() {
            look(i, &self.near[i][..3]);
        }
        changed
    }

    /// Steps to the nearest point that is not `inside`; 0 for those outside.
    pub fn depth(&self, limit: u16, inside: impl Fn(usize) -> bool) -> Vec<u16> {
        let mut out = self.far(limit, |i| !inside(i));
        out.iter_mut().for_each(|d| *d = (*d).min(limit));
        out
    }

    /// Shares all points among some of them: each goes to the one that gets
    /// there first. `cost`: how long a step onto a point takes; `delay`: when
    /// each of them sets off, less than 4096.
    pub fn share(&self, from: &[usize], delay: &[i32], cost: &[u8]) -> Vec<u8> {
        const NOBODY: u8 = u8::MAX;
        const TIMES: usize = 4096;
        let mut out = vec![NOBODY; self.len()];
        let mut waiting: Vec<Vec<(u32, u8)>> = vec![Vec::new(); TIMES];
        for (n, (&i, &d)) in from.iter().zip(delay).enumerate() {
            waiting[d as usize % TIMES].push((i as u32, n as u8));
        }
        let mut left = from.len();
        let mut time = 0;
        while left > 0 {
            let now = std::mem::take(&mut waiting[time % TIMES]);
            left -= now.len();
            for (i, n) in now {
                if out[i as usize] != NOBODY {
                    continue;
                }
                out[i as usize] = n;
                for j in self.neighbours(i as usize).filter(|&j| out[j] == NOBODY) {
                    waiting[(time + usize::from(cost[j].max(1))) % TIMES].push((j as u32, n));
                    left += 1;
                }
            }
            time += 1;
        }
        out
    }

    /// Numbers connected parts; 0 = not part of any. Returns the sizes of
    /// part 1, 2 and so on. `step`: whether two neighbours hold together, the
    /// same in both directions.
    pub fn connected(&self, inside: impl Fn(usize) -> bool, step: impl Fn(usize, usize) -> bool) -> (Vec<u32>, Vec<u32>) {
        // by point one of the same part that comes before it, or itself
        let mut before = vec![NONE; self.len()];
        let first = |before: &mut [u32], mut i: u32| {
            while before[i as usize] != i {
                before[i as usize] = before[before[i as usize] as usize];
                i = before[i as usize];
            }
            i
        };
        for i in (0..self.len()).filter(|&i| inside(i)) {
            let mut own = NONE;
            for j in self.neighbours(i) {
                if j < i && before[j] != NONE && step(j, i) {
                    let other = first(&mut before, j as u32);
                    if own != NONE && own != other {
                        before[own.max(other) as usize] = own.min(other);
                    }
                    own = own.min(other);
                }
            }
            before[i] = own.min(i as u32);
        }
        let mut number = vec![0u32; self.len()];
        let mut sizes = Vec::new();
        for i in 0..self.len() {
            if before[i] == NONE {
                continue;
            }
            let one = first(&mut before, i as u32) as usize;
            if one == i {
                sizes.push(0);
                number[i] = sizes.len() as u32;
            }
            number[i] = number[one];
            sizes[number[i] as usize - 1] += 1;
        }
        (number, sizes)
    }

    /// The six triangles around a point, each by its three corners.
    pub fn triangles(&self, i: usize) -> [[usize; 3]; 6] {
        std::array::from_fn(|d| {
            let corner = |d: usize| match self.near[i][d % 6] {
                NONE => i,
                j => j as usize,
            };
            [i, corner(d), corner(d + 1)]
        })
    }
}

/// For [`Space::noise`]: by point the start whose copy of the plane counts,
/// and how much (0 to 256). Empty = the same plane everywhere.
#[derive(Default, Clone)]
pub struct Same {
    pub near: Vec<(u32, u16)>,
}

/// Lets steps grow from the row above and from the left. On a slanted map
/// the two neighbours above are the same column and the one before.
fn pass_down(out: &mut [u16], w: usize) {
    for y in 0..out.len() / w {
        let (before, rest) = out.split_at_mut(y * w);
        let row = &mut rest[..w];
        if y > 0 {
            let above = &before[(y - 1) * w..];
            row[0] = row[0].min(above[0].saturating_add(1));
            for (d, two) in row[1..].iter_mut().zip(above.windows(2)) {
                *d = (*d).min(two[0].min(two[1]).saturating_add(1));
            }
        }
        let mut left = FAR;
        for d in row {
            left = left.saturating_add(1).min(*d);
            *d = left;
        }
    }
}

/// The symmetry behind a word of the setting.
pub fn symmetry(grid: &Grid, word: &str) -> Option<Images> {
    let turns = |sixth: bool| {
        let all = grid.symmetries();
        all.into_iter().find_map(|(s, images)| match s {
            Symmetry::ThirdTurns { .. } if !sixth => images.ok(),
            Symmetry::SixthTurns { .. } if sixth => images.ok(),
            _ => None,
        })
    };
    let s = match word {
        "diagonal" => Symmetry::Diagonal,
        "antidiagonal" => Symmetry::AntiDiagonal,
        "both_diagonals" => Symmetry::BothDiagonals,
        "half_turn" => Symmetry::HalfTurn,
        "left_right" => Symmetry::LeftRight,
        "up_down" => Symmetry::UpDown,
        "four_mirrors" => Symmetry::LeftRightUpDown,
        "repeat_across" => Symmetry::RepeatAcross,
        "repeat_down" => Symmetry::RepeatDown,
        "repeat_both" => Symmetry::RepeatBoth,
        "eight" => Symmetry::Eight,
        "third_turns" => return turns(false),
        "sixth_turns" => return turns(true),
        _ => return Some(Images::none()),
    };
    grid.symmetry(s).ok()
}


#[cfg(test)]
mod tests {
    use super::*;

    fn space(game: Game, w: u16, word: &str) -> Space {
        let grid = Grid::new(game, w, w);
        Space::new(game, grid, symmetry(&grid, word).unwrap())
    }

    #[test]
    fn noise_is_symmetric() {
        for (game, words) in [
            (Game::S2, &["left_right", "eight", "repeat_both", "third_turns", "half_turn"][..]),
            (Game::S4, &["diagonal", "both_diagonals", "half_turn", "sixth_turns"][..]),
            (Game::S1, &["diagonal", "repeat_both", "half_turn", "third_turns"][..]),
        ] {
            for word in words {
                let s = space(game, 64, word);
                let n = s.noise(5, 20, 2, &Same::default(), |_| true);
                assert!(s.parts() > 1);
                for i in 0..s.len() {
                    for (j, _) in s.images.of(&s.grid, i) {
                        assert_eq!(n[i], n[j]);
                        assert_eq!(s.first(i), s.first(j));
                    }
                }
                assert_eq!((0..s.len()).any(|i| s.from_edge(i) < 0), word.ends_with("turns") , "{word}");
            }
        }
    }

    #[test]
    fn distances() {
        for game in [Game::S1, Game::S2, Game::S4] {
            let s = space(game, 64, "none");
            for (i, j) in [(100, 107), (64 * 20 + 20, 64 * 30 + 25), (2000, 2064)] {
                let real = s.grid.way(i, j).straight2() * 256;
                let d = s.distance(i, j);
                assert!((d * d - real).abs() < real / 50 + 3 * d, "{d} {real}");
                let (x, y) = s.way(i, j);
                assert_eq!(s.go(i, x as i32, y as i32), Some(j));
            }
        }
        for game in [Game::S1, Game::S2] {
            let s = space(game, 64, "none");
            assert_eq!(s.distance(0, 63), 16, "over the edge");
            for i in 0..s.len() {
                assert!(s.neighbours(i).all(|j| (15..=16).contains(&s.distance(i, j))), "{game:?} {i}");
            }
            let n = s.noise(5, 20, 2, &Same::default(), |_| true);
            for i in 0..s.len() {
                assert!(s.neighbours(i).all(|j| (n[i] - n[j]).abs() < 700), "{game:?} {i}");
            }
        }
        let s = space(Game::S2, 64, "none");
        assert_eq!(s.distance_to_line(64 * 10 + 15, 64 * 10 + 10, 64 * 10 + 20), 0);
    }
}
