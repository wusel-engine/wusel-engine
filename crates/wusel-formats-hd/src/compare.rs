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

/// What a picture shows, in stored pixels of the original around its anchor: how much of each
/// pixel is covered, and how bright that is.
#[derive(Clone, Debug)]
struct Seen {
    left: i32,
    top: i32,
    width: i32,
    height: i32,
    values: Vec<[f32; 2]>,
}

fn seen(c: [u8; 4], on_black: bool) -> [f32; 2] {
    let grey = (c[0] as f32 + 2.0 * c[1] as f32 + c[2] as f32) / 1020.0;
    let cover = match on_black {
        true => (grey * 4.0).min(1.0),
        false => c[3] as f32 / 255.0,
    };
    [cover, grey * if on_black { 1.0 } else { cover }]
}

impl Seen {
    fn new(from: [f32; 2], to: [f32; 2]) -> Self {
        let (left, top) = (from[0].floor() as i32, from[1].floor() as i32);
        let (width, height) = (to[0].ceil() as i32 - left, to[1].ceil() as i32 - top);
        Self { left, top, width, height, values: vec![[0.0; 2]; (width * height) as usize] }
    }

    fn at(&self, x: i32, y: i32) -> [f32; 2] {
        let (x, y) = (x - self.left, y - self.top);
        if x < 0 || y < 0 || x >= self.width || y >= self.height { [0.0; 2] } else { self.values[(y * self.width + x) as usize] }
    }

    /// The HD picture moved by `by`, each of its pixels shared out to those it lies on.
    fn hd(p: &Picture, from: [f32; 2], detail: f32, by: [f32; 2], on_black: bool) -> Self {
        let from = [from[0] + by[0], from[1] + by[1]];
        let mut out = Self::new(from, [from[0] + p.width as f32 / detail, from[1] + p.height as f32 / detail]);
        let parts = |start: f32, i: u32| {
            let (a, b) = (start + i as f32 / detail, start + (i + 1) as f32 / detail);
            let cell = a.floor();
            let first = (b.min(cell + 1.0) - a).max(0.0);
            [(cell as i32, first), (cell as i32 + 1, (b - a - first).max(0.0))]
        };
        for y in 0..p.height {
            for x in 0..p.width {
                let v = seen(p.pixel(x, y), on_black);
                for (cy, h) in parts(from[1], y) {
                    for (cx, w) in parts(from[0], x) {
                        let (cx, cy) = (cx - out.left, cy - out.top);
                        if cx < out.width && cy < out.height && w * h > 0.0 {
                            let to = &mut out.values[(cy * out.width + cx) as usize];
                            to[0] += v[0] * w * h;
                            to[1] += v[1] * w * h;
                        }
                    }
                }
            }
        }
        out
    }

    /// Moved, by parts of a pixel too.
    fn moved(&self, by: [f32; 2]) -> Self {
        let whole = by.map(|v| v.floor() as i32);
        let [u, v] = [by[0] - whole[0] as f32, by[1] - whole[1] as f32];
        let mut out = Self {
            left: self.left + whole[0],
            top: self.top + whole[1],
            width: self.width + 1,
            height: self.height + 1,
            values: Vec::with_capacity(((self.width + 1) * (self.height + 1)) as usize),
        };
        for y in self.top..=self.top + self.height {
            for x in self.left..=self.left + self.width {
                let (a, b, c, d) = (self.at(x, y), self.at(x - 1, y), self.at(x, y - 1), self.at(x - 1, y - 1));
                let mix = |i: usize| (a[i] * (1.0 - u) + b[i] * u) * (1.0 - v) + (c[i] * (1.0 - u) + d[i] * u) * v;
                out.values.push([mix(0), mix(1)]);
            }
        }
        out
    }

    /// Softer, so that shapes further apart still overlap.
    fn soft(&self) -> Self {
        let mut out = Self { left: self.left - 1, top: self.top - 1, width: self.width + 2, height: self.height + 2, values: Vec::new() };
        for y in out.top..out.top + out.height {
            for x in out.left..out.left + out.width {
                let mut sum = [0.0; 2];
                for (dx, dy, k) in [(-1, -1, 1.0), (0, -1, 2.0), (1, -1, 1.0), (-1, 0, 2.0), (0, 0, 4.0), (1, 0, 2.0), (-1, 1, 1.0), (0, 1, 2.0), (1, 1, 1.0)] {
                    let v = self.at(x + dx, y + dy);
                    sum = [sum[0] + v[0] * k / 16.0, sum[1] + v[1] * k / 16.0];
                }
                out.values.push(sum);
            }
        }
        out
    }

    /// Mean square difference to `other` for each unit of what this one covers, and the step
    /// that would make it least.
    fn step(&self, other: &Self) -> (f32, [f32; 2]) {
        let (x0, y0) = (self.left.min(other.left) - 1, self.top.min(other.top) - 1);
        let x1 = (self.left + self.width).max(other.left + other.width) + 1;
        let y1 = (self.top + self.height).max(other.top + other.height) + 1;
        let (mut sum, mut a, mut b) = (0.0, [0.0; 3], [0.0; 2]);
        for y in y0..y1 {
            for x in x0..x1 {
                let (m, o) = (self.at(x, y), other.at(x, y));
                let (l, r, u, d) = (other.at(x - 1, y), other.at(x + 1, y), other.at(x, y - 1), other.at(x, y + 1));
                for c in 0..2 {
                    let (e, gx, gy) = (m[c] - o[c], (r[c] - l[c]) / 2.0, (d[c] - u[c]) / 2.0);
                    sum += e * e;
                    a = [a[0] + gx * gx, a[1] + gx * gy, a[2] + gy * gy];
                    b = [b[0] - gx * e, b[1] - gy * e];
                }
            }
        }
        let det = a[0] * a[2] - a[1] * a[1];
        let step = if det > 1e-6 * (a[0] + a[2]).powi(2) {
            [(b[0] * a[2] - b[1] * a[1]) / det, (b[1] * a[0] - b[0] * a[1]) / det].map(|v| v.clamp(-1.0, 1.0))
        } else {
            [0.0; 2]
        };
        (sum / self.values.iter().map(|v| v[0]).sum::<f32>().max(1.0), step)
    }
}

/// How far an HD picture's content lies from the original's.
#[derive(Clone, Copy, Debug)]
pub struct Moved {
    /// What has to be added to the HD picture's place, in game pixels.
    pub by: [f32; 2],
    /// Mean square difference of the two as they lie, and moved.
    pub error: [f32; 2],
}

/// Lay the HD picture over the original to a fraction of a pixel.
pub fn moved(original: &Picture, o: &Original, hd: &Picture, place: &Placement, on_black: bool) -> Moved {
    let stored = if o.half { 2.0 } else { 1.0 };
    let (from, detail) = (place.offset.map(|v| v * stored), place.detail / stored);
    let at = Placement { offset: [-o.left as f32, -o.top as f32], size: [0.0; 2], detail: 1.0 };
    let mine = Seen::hd(original, at.offset, 1.0, [0.0; 2], on_black);
    // (as it lies, in the original's pixels, and moved in those: much faster than anew each time)
    let blur = |s: &Seen| s.soft().soft();
    let (target, there) = (blur(&mine), blur(&Seen::hd(hd, from, detail, [0.0; 2], on_black)));
    let mut by = [0.0f32; 2];
    for _ in 0..12 {
        let (_, step) = target.step(&there.moved(by));
        by = [by[0] + step[0], by[1] + step[1]].map(|v| v.clamp(-6.0, 6.0));
        if step.iter().all(|v| v.abs() < 0.01) {
            break;
        }
    }
    let error = |by| mine.step(&Seen::hd(hd, from, detail, by, on_black)).0;
    Moved { by: by.map(|v| v / stored), error: [error([0.0; 2]), error(by)] }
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

    #[test]
    fn a_part_of_a_pixel_is_found() {
        let shape = |x: f32, y: f32| (x - 14.0).powi(2) / 60.0 + (y - 12.0).powi(2) / 30.0 < 1.0;
        let (mut a, mut b) = (Picture::new(28, 26), Picture::new(56, 52));
        for (p, k, by) in [(&mut a, 1.0, [0.0, 0.0]), (&mut b, 2.0, [0.75, -1.25])] {
            for y in 0..p.height {
                for x in 0..p.width {
                    let at = [(x as f32 + 0.5) / k - by[0], (y as f32 + 0.5) / k - by[1]];
                    if shape(at[0], at[1]) {
                        p.set_pixel(x, y, [90 + 5 * at[0] as u8, 80, 20, 255]);
                    }
                }
            }
        }
        for half in [false, true] {
            let o = Original { width: 28, height: 26, left: 3, top: 17, half };
            let drawn = if half { 0.5 } else { 1.0 };
            let place = Placement { offset: [-3.0 * drawn, -17.0 * drawn], size: [28.0 * drawn, 26.0 * drawn], detail: 2.0 / drawn };
            let m = moved(&a, &o, &b, &place, false);
            assert!((m.by[0] + 0.75 * drawn).abs() < 0.1 && (m.by[1] - 1.25 * drawn).abs() < 0.1, "{m:?}");
            assert!(m.error[1] < m.error[0] / 3.0, "{m:?}");
        }
    }
}
