// SPDX-License-Identifier: GPL-3.0-or-later

//! Who is the nearest of many.

use crate::{Place, steps};

/// Fewer than these are simply gone through.
const FEW: usize = 48;
/// About so many are in a square.
const FULL: usize = 3;

/// Things at places, sorted into squares.
pub struct Near {
    places: Vec<Place>,
    here: Vec<bool>,
    left: usize,
    /// Corner, size of a square and how many there are. No size: so few that `sorted` is all.
    corner: Place,
    side: i32,
    wide: i32,
    high: i32,
    /// Where the things of each square begin in `sorted`, and how many are left there.
    begin: Vec<u32>,
    count: Vec<u32>,
    sorted: Vec<u32>,
}

impl Near {
    pub fn new(places: Vec<Place>) -> Near {
        let n = places.len();
        let mut near =
            Near { here: vec![true; n], left: n, places, corner: (0, 0), side: 0, wide: 0, high: 0, begin: Vec::new(), count: Vec::new(), sorted: Vec::new() };
        near.sort();
        near
    }

    /// Sorts those that are left.
    fn sort(&mut self) {
        let left = || (0..self.places.len()).filter(|&i| self.here[i]);
        if self.left <= FEW {
            self.sorted = left().map(|i| i as u32).collect();
            self.side = 0;
            return;
        }
        let far = (i32::MAX, i32::MIN);
        let (x, y) = left().fold((far, far), |(x, y), i| {
            let p = self.places[i];
            ((x.0.min(p.0), x.1.max(p.0)), (y.0.min(p.1), y.1.max(p.1)))
        });
        let (w, h) = (x.1 - x.0 + 1, y.1 - y.0 + 1);
        self.corner = (x.0, y.0);
        self.side = 4;
        while i64::from(w / self.side + 1) * i64::from(h / self.side + 1) > (self.left / FULL) as i64 + 1 {
            self.side *= 2;
        }
        (self.wide, self.high) = (w / self.side + 1, h / self.side + 1);
        let those: Vec<(u32, u32)> = left().map(|i| (i as u32, self.square(self.places[i]) as u32)).collect();
        self.count = vec![0; (self.wide * self.high) as usize];
        for &(_, s) in &those {
            self.count[s as usize] += 1;
        }
        self.begin = vec![0; self.count.len()];
        let mut sum = 0;
        for (b, c) in self.begin.iter_mut().zip(&self.count) {
            *b = sum;
            sum += c;
        }
        self.sorted = vec![0; those.len()];
        let mut next = self.begin.clone();
        for (i, s) in those {
            self.sorted[next[s as usize] as usize] = i;
            next[s as usize] += 1;
        }
    }

    fn square(&self, p: Place) -> usize {
        ((p.1 - self.corner.1) / self.side * self.wide + (p.0 - self.corner.0) / self.side) as usize
    }

    pub fn left(&self) -> usize {
        self.left
    }

    /// It is not there any more.
    pub fn remove(&mut self, i: usize) {
        if !std::mem::replace(&mut self.here[i], false) {
            return;
        }
        self.left -= 1;
        // (few in many squares: they are sorted anew, so that nobody goes through empty ones)
        if self.side > 0 && (self.left <= FEW || self.left * 4 < self.sorted.len()) {
            return self.sort();
        }
        if self.side == 0 {
            self.sorted.retain(|&x| x != i as u32);
            return;
        }
        let s = self.square(self.places[i]);
        let from = self.begin[s] as usize;
        let there = &mut self.sorted[from..from + self.count[s] as usize];
        if let Some(k) = there.iter().position(|&x| x == i as u32) {
            // (the others keep their order)
            there[k..].rotate_left(1);
            self.count[s] -= 1;
        }
    }

    /// The one with the fewest steps to `p`, and how many: the first of those as near. `cost`
    /// turns steps into what counts and never makes them less than half.
    pub fn nearest(&self, p: Place, cost: impl Fn(usize, i32) -> i32) -> Option<(usize, i32)> {
        let mut best: Option<(i32, usize)> = None;
        let mut look = |i: usize| {
            let c = cost(i, steps(self.places[i], p));
            if best.is_none_or(|b| (c, i) < b) {
                best = Some((c, i));
            }
        };
        if self.side == 0 {
            self.sorted.iter().for_each(|&i| look(i as usize));
            return best.map(|(c, i)| (i, c));
        }
        let at = ((p.0 - self.corner.0).div_euclid(self.side), (p.1 - self.corner.1).div_euclid(self.side));
        // squares farther out than this do not exist
        let last = [at.0.abs(), (self.wide - 1 - at.0).abs(), at.1.abs(), (self.high - 1 - at.1).abs()].into_iter().max().unwrap_or(0);
        for ring in 0..=last {
            // whatever is in this ring is at least so many steps away
            let least = ((ring - 1) * self.side + 1).max(0) / 2;
            if best.is_some_and(|b| b.0 < least) {
                break;
            }
            let rows = (at.1 - ring).max(0)..=(at.1 + ring).min(self.high - 1);
            for y in rows {
                let whole = (y - at.1).abs() == ring;
                let step = if whole { 1 } else { (2 * ring).max(1) };
                let mut x = at.0 - ring;
                while x <= at.0 + ring {
                    if (0..self.wide).contains(&x) {
                        let s = (y * self.wide + x) as usize;
                        let from = self.begin[s] as usize;
                        for &i in &self.sorted[from..from + self.count[s] as usize] {
                            let c = cost(i as usize, steps(self.places[i as usize], p));
                            if best.is_none_or(|b| (c, i as usize) < b) {
                                best = Some((c, i as usize));
                            }
                        }
                    }
                    x += step;
                }
            }
        }
        best.map(|(c, i)| (i, c))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn always_the_nearest() {
        let mut seed = 5u32;
        let mut next = |n: i32| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            (seed >> 16) as i32 % n
        };
        for n in [1, 40, 60, 700, 5000] {
            let places: Vec<Place> = (0..n).map(|_| (next(400) + 30, next(250) + 7)).collect();
            let mut near = Near::new(places.clone());
            let mut here = vec![true; n as usize];
            let cost = |i: usize, d: i32| if i % 3 == 0 { d / 2 } else { d };
            for turn in 0..2 * n.min(400) {
                let p = (next(500) - 20, next(330) - 20);
                let slow = (0..n as usize).filter(|&i| here[i]).map(|i| (cost(i, steps(places[i], p)), i)).min();
                assert_eq!(near.nearest(p, cost), slow.map(|(c, i)| (i, c)), "{n} things, turn {turn}");
                if let Some((_, i)) = slow {
                    near.remove(i);
                    here[i] = false;
                }
                assert_eq!(near.left(), here.iter().filter(|h| **h).count());
            }
        }
    }
}
