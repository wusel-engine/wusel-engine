// SPDX-License-Identifier: GPL-3.0-or-later

//! Places around another one, the nearest first. All searches begin with the centre.

use crate::grid::Grid;

/// The best place that will do, with its rating: at least `minimum`, and the nearest of
/// equal ones. `fits` is only asked for places that would be better than those before.
pub fn best_near<G: Grid>(
    grid: G,
    center: G::Place,
    radius: u32,
    minimum: i32,
    rating: impl Fn(G::Place) -> i32,
    mut fits: impl FnMut(G::Place) -> bool,
) -> Option<(G::Place, i32)> {
    let mut best: Option<(G::Place, i32)> = None;
    for p in grid.disc(center, radius) {
        let value = rating(p);
        if value >= minimum && best.is_none_or(|(_, most)| value > most) && fits(p) {
            best = Some((p, value));
        }
    }
    best
}

/// The nearest place that will do.
pub fn first_near<G: Grid>(
    grid: G,
    center: G::Place,
    radius: u32,
    mut fits: impl FnMut(G::Place) -> bool,
) -> Option<G::Place> {
    grid.disc(center, radius).find(|&p| fits(p))
}

/// How many of a hundred places are like this.
pub fn percent_near<G: Grid>(grid: G, center: G::Place, radius: u32, is: impl Fn(G::Place) -> bool) -> u32 {
    let (all, some) = grid.disc(center, radius).fold((0, 0), |(all, some), p| (all + 1, some + u32::from(is(p))));
    some * 100 / all
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_s2::geometry::{Pt, Size};

    #[test]
    fn nearest_of_the_best() {
        let size = Size { w: 32, h: 32 };
        let center = Pt::new(10, 10);
        let rating = |p: Pt| if p.x > 11 { 7 } else { 3 };
        let (p, value) = best_near(size, center, 5, 1, rating, |_| true).unwrap();
        assert_eq!((value, size.distance(center, p)), (7, 2));
        assert_eq!(best_near(size, center, 5, 1, rating, |p| p.x < 11).unwrap(), (center, 3));
        assert_eq!(best_near(size, center, 5, 8, rating, |_| true), None);
        assert_eq!(first_near(size, center, 5, |p| p.x == 13).map(|p| size.distance(center, p)), Some(3));
        assert_eq!(percent_near(size, center, 1, |p| p.y == 10), 300 / 7);
    }
}
