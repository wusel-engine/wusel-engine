// SPDX-License-Identifier: GPL-3.0-or-later

//! How good every place of the map is for something: for a woodcutter the trees around count,
//! for a farm the free fields.
//!
//! Every place has a worth of its own, and its rating is the sum of the worths up to a
//! certain distance. Only changes are added up, so that looking again at what has stayed the
//! same costs next to nothing.

use crate::grid::Grid;
use crate::sparse::Sparse;

#[derive(Clone, Debug)]
pub struct Ratings {
    radius: u32,
    worth: Sparse<i16>,
    rating: Sparse<i32>,
    avoided: Sparse<bool>,
    /// Where [`Ratings::sweep`] goes on.
    next: usize,
    /// Centre, radius and time of the last updates.
    lately: Vec<(usize, u32, u32)>,
}

/// So many updates are remembered.
const LATELY: usize = 16;

impl Ratings {
    /// `radius`: so far away a place still counts.
    pub fn new(places: usize, radius: u32) -> Self {
        Self {
            radius,
            worth: Sparse::new(places),
            rating: Sparse::new(places),
            avoided: Sparse::new(places),
            next: 0,
            lately: Vec::new(),
        }
    }

    pub fn radius(&self) -> u32 {
        self.radius
    }

    /// The rating of a place, as far as it is up to date. 0 for one to be avoided.
    pub fn at<G: Grid>(&self, grid: G, p: G::Place) -> i32 {
        let i = grid.index(p);
        if self.avoided.get(i) { 0 } else { self.rating.get(i) }
    }

    /// This place turned out to be of no use: never again.
    pub fn avoid<G: Grid>(&mut self, grid: G, p: G::Place) {
        self.avoided.set(grid.index(p), true);
    }

    pub fn avoided<G: Grid>(&self, grid: G) -> impl Iterator<Item = G::Place> {
        self.avoided.iter().map(move |(i, _)| grid.place(i))
    }

    fn set<G: Grid>(&mut self, grid: G, p: G::Place, worth: i16) {
        let i = grid.index(p);
        let change = i32::from(worth) - i32::from(self.worth.get(i));
        if change != 0 {
            self.worth.set(i, worth);
            for q in grid.disc(p, self.radius) {
                let i = grid.index(q);
                self.rating.set(i, self.rating.get(i) + change);
            }
        }
    }

    /// Brings the ratings of all places up to `radius` steps away up to date.
    pub fn update<G: Grid>(&mut self, grid: G, center: G::Place, radius: u32, worth: impl Fn(G::Place) -> i16) {
        for p in grid.disc(center, radius + self.radius) {
            self.set(grid, p, worth(p));
        }
    }

    /// Like [`Ratings::update`], but not if that has been done less than `age` ticks ago.
    /// Says whether there was something to do.
    pub fn update_if_older<G: Grid>(
        &mut self,
        grid: G,
        center: G::Place,
        radius: u32,
        (now, age): (u32, u32),
        worth: impl Fn(G::Place) -> i16,
    ) -> bool {
        let at = grid.index(center);
        self.lately.retain(|&(_, _, when)| now.wrapping_sub(when) < age);
        if self.lately.iter().any(|&(c, r, _)| c == at && r >= radius) {
            return false;
        }
        if self.lately.len() == LATELY {
            self.lately.remove(0);
        }
        self.lately.push((at, radius, now));
        self.update(grid, center, radius, worth);
        true
    }

    /// Goes on through the whole map, a few places at a time.
    pub fn sweep<G: Grid>(&mut self, grid: G, places: usize, worth: impl Fn(G::Place) -> i16) {
        for _ in 0..places.min(self.worth.len()) {
            let p = grid.place(self.next);
            self.set(grid, p, worth(p));
            self.next = (self.next + 1) % self.worth.len();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_s2::geometry::{Pt, Size};

    const SIZE: Size = Size::new(32, 32);

    /// Trees in a corner, less of them later.
    fn worth(p: Pt, later: bool) -> i16 {
        if p.x < 8 && p.y < 8 && !(later && p.x % 2 == 0) { 5 } else { 0 }
    }

    fn by_hand(p: Pt, later: bool) -> i32 {
        Grid::disc(SIZE, p, 3).map(|q| i32::from(worth(q, later))).sum()
    }

    #[test]
    fn updates_and_sweeps_agree_with_counting() {
        let (mut updated, mut swept) = (Ratings::new(SIZE.count(), 3), Ratings::new(SIZE.count(), 3));
        for later in [false, true] {
            updated.update(SIZE, Pt::new(5, 5), 6, |p| worth(p, later));
            for _ in 0..SIZE.count().div_ceil(50) {
                swept.sweep(SIZE, 50, |p| worth(p, later));
            }
            for p in Grid::disc(SIZE, Pt::new(5, 5), 6) {
                assert_eq!(updated.at(SIZE, p), by_hand(p, later), "{p:?}");
            }
            for p in SIZE.points() {
                assert_eq!(swept.at(SIZE, p), by_hand(p, later), "{p:?}");
            }
        }
    }

    #[test]
    fn does_not_look_twice_at_once() {
        let mut ratings = Ratings::new(SIZE.count(), 3);
        let at = Pt::new(5, 5);
        assert!(ratings.update_if_older(SIZE, at, 6, (100, 20), |p| worth(p, false)));
        assert!(!ratings.update_if_older(SIZE, at, 6, (119, 20), |p| worth(p, true)));
        assert_eq!(ratings.at(SIZE, at), by_hand(at, false));
        assert!(ratings.update_if_older(SIZE, at, 6, (120, 20), |p| worth(p, true)));
        assert_eq!(ratings.at(SIZE, at), by_hand(at, true));
        ratings.avoid(SIZE, at);
        assert_eq!(ratings.at(SIZE, at), 0);
        assert_eq!(ratings.avoided(SIZE).collect::<Vec<_>>(), [at]);
    }
}
