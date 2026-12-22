//! Does an HD picture show the same thing at the same place as the original?
//! Compares the outlines: which pixels are covered. Used by the tests and by
//! `hd-inspect check`.

use crate::{
    picture::Picture,
    place::{Original, Placement},
};

/// The pixels covered by a picture (figure and shadow), in game pixels around
/// the anchor. Originals stored at double size keep their stored pixels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outline {
    left: i32,
    top: i32,
    width: i32,
    covered: Vec<bool>,
}

/// Alpha from which a pixel counts as covered; softer shadow edges do not.
const COVERED: u32 = 64;

impl Outline {
    /// Of an original picture. Set `on_black` for the sets that have a black
    /// background instead of a transparent one.
    pub fn original(p: &Picture, o: &Original, on_black: bool) -> Self {
        let covered = |c: &[u8]| match on_black {
            true => c[..3].iter().any(|&v| v as u32 >= COVERED),
            false => c[3] as u32 >= COVERED,
        };
        Self {
            left: -o.left,
            top: -o.top,
            width: p.width as i32,
            covered: p.rgba.chunks_exact(4).map(covered).collect(),
        }
    }

    /// Of an HD picture: a pixel counts when it is covered on average.
    pub fn hd(p: &Picture, place: &Placement, half: bool) -> Self {
        let stored = if half { 2.0 } else { 1.0 };
        let detail = place.detail as f64 / stored;
        let [x0, y0] = place.offset.map(|v| v as f64 * stored);
        let at = |i: u32, start: f64| (start + (i as f64 + 0.5) / detail).floor() as i32;
        let (left, top) = (x0.floor() as i32, y0.floor() as i32);
        let width = at(p.width.max(1) - 1, x0) - left + 1;
        let height = at(p.height.max(1) - 1, y0) - top + 1;
        let mut sum = vec![0; (width * height) as usize];
        for y in 0..p.height {
            let row = (at(y, y0) - top) * width;
            for x in 0..p.width {
                sum[(row + at(x, x0) - left) as usize] += p.pixel(x, y)[3] as u32;
            }
        }
        let full = (detail * detail).max(1.0) as u32;
        Self {
            left,
            top,
            width,
            covered: sum.iter().map(|s| s / full >= COVERED).collect(),
        }
    }

    fn at(&self, x: i32, y: i32) -> bool {
        let (x, y) = (x - self.left, y - self.top);
        (0..self.width).contains(&x)
            && y >= 0
            && self.covered.get((y * self.width + x) as usize) == Some(&true)
    }

    pub fn area(&self) -> usize {
        self.covered.iter().filter(|&&c| c).count()
    }

    /// Common pixels divided by all covered pixels (1 = same outline), with
    /// `other` moved by (dx, dy).
    pub fn overlap(&self, other: &Self, dx: i32, dy: i32) -> f64 {
        let (mut both, mut mine) = (0, 0);
        for (i, _) in self.covered.iter().enumerate().filter(|(_, c)| **c) {
            let (x, y) = (i as i32 % self.width + self.left, i as i32 / self.width + self.top);
            mine += 1;
            both += other.at(x - dx, y - dy) as usize;
        }
        let all = mine + other.area() - both;
        if all == 0 { 1.0 } else { both as f64 / all as f64 }
    }

    /// The shift within ±`reach` that fits best, and its overlap. (0, 0) wins
    /// a tie.
    pub fn best_shift(&self, other: &Self, reach: i32) -> ((i32, i32), f64) {
        let mut best = ((0, 0), self.overlap(other, 0, 0));
        for dy in -reach..=reach {
            for dx in -reach..=reach {
                let o = self.overlap(other, dx, dy);
                if o > best.1 {
                    best = ((dx, dy), o);
                }
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moved_picture_is_found() {
        let mut a = Picture::new(20, 20);
        for y in 5..12 {
            for x in 4..9 + y / 4 {
                a.set_pixel(x, y, [9, 9, 9, 255]);
            }
        }
        let mut b = Picture::new(40, 40);
        for y in 0..40 {
            for x in 0..40 {
                b.set_pixel(x, y, a.pixel(x / 2, y / 2));
            }
        }
        let o = Original { width: 20, height: 20, left: 3, top: 17, half: false };
        let outline = Outline::original(&a, &o, false);
        let mut place = Placement { offset: [-3.0, -17.0], size: [20.0; 2], detail: 2.0 };
        assert_eq!(outline.overlap(&Outline::hd(&b, &place, false), 0, 0), 1.0);
        place.offset = [-1.0, -17.0];
        let moved = Outline::hd(&b, &place, false);
        assert_eq!(outline.best_shift(&moved, 3), ((-2, 0), 1.0));
        assert!(outline.overlap(&moved, 0, 0) < 0.6);
    }
}
