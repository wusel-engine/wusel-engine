// SPDX-License-Identifier: GPL-3.0-or-later

//! A calm ground for pages as large as a screen, mixed of a small piece of a game's own stone or
//! cloth (or of ours). Repeated side by side such a piece makes a pattern that everybody sees. Here
//! it lies in many places over each other, each time cut from another place of the piece and in two
//! sizes, without its large spots, weaker than it was and a little darker: nothing is found again,
//! and words are easy to read on it. What comes out goes on in itself on all sides.

use wusel_input::draw::Image;

/// How the ground differs from the piece it is made of.
#[derive(Clone, Copy, Debug)]
pub struct Calm {
    /// The piece goes on in itself: it can be taken over its edges, too.
    pub endless: bool,
    /// So much of its light and dark places is left; 1: as it was.
    pub seen: f32,
    /// How bright it is; 1: as it was.
    pub bright: f32,
}

/// Darker at the edges of a page by this much, for the themes: the renderer does it, so that it
/// costs no picture of its own.
pub const DUSK: f32 = 0.26;

/// What is larger than this part of the piece is no grain of it but a spot.
const SPOT: usize = 7;
/// The larger size, and how much each of the two counts.
const LARGE: f32 = 2.6;
const PARTS: [f32; 2] = [0.8, 0.6];

/// One number for each pixel.
struct Field {
    w: usize,
    h: usize,
    all: Vec<f32>,
}

impl Field {
    fn at(&self, x: usize, y: usize) -> f32 {
        self.all[y * self.w + x]
    }

    /// Its rows as columns.
    fn turned(&self) -> Field {
        Field { w: self.h, h: self.w, all: (0..self.w).flat_map(|x| (0..self.h).map(move |y| (x, y))).map(|(x, y)| self.at(x, y)).collect() }
    }

    /// Each the mean of those up to `r` beside it.
    fn soft(&self, r: usize, endless: bool) -> Field {
        let mut all = Vec::with_capacity(self.all.len());
        let mut long = Vec::with_capacity(self.w + 2 * r);
        for row in self.all.chunks_exact(self.w) {
            long.clear();
            long.extend((0..self.w + 2 * r).map(|x| match endless {
                true => row[(x + self.w - r % self.w) % self.w],
                false => row[x.saturating_sub(r).min(self.w - 1)],
            }));
            let mut sum: f32 = long[..2 * r].iter().sum();
            for x in 0..self.w {
                sum += long[x + 2 * r];
                all.push(sum / (2 * r + 1) as f32);
                sum -= long[x];
            }
        }
        Field { all, ..*self }
    }

    /// So many times as large.
    fn larger(&self, by: f32, endless: bool) -> Field {
        let (w, h) = ((self.w as f32 * by) as usize, (self.h as f32 * by) as usize);
        let from = |n: usize, long: usize| {
            let at = n as f32 / by;
            let a = (at as usize).min(long - 1);
            (a, if endless { (a + 1) % long } else { (a + 1).min(long - 1) }, at.fract())
        };
        let across: Vec<_> = (0..w).map(|x| from(x, self.w)).collect();
        let mut all = Vec::with_capacity(w * h);
        for y in 0..h {
            let (c, d, v) = from(y, self.h);
            all.extend(across.iter().map(|&(a, b, u)| {
                let row = |y: usize| self.at(a, y) * (1.0 - u) + self.at(b, y) * u;
                row(c) * (1.0 - v) + row(d) * v
            }));
        }
        Field { w, h, all }
    }

    /// It goes on for so many more to the right and below.
    fn onward(&self, w: usize, h: usize) -> Field {
        let (w, h) = (self.w + w, self.h + h);
        let all = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| self.at(x % self.w, y % self.h)).collect();
        Field { w, h, all }
    }
}

/// Numbers in rows of `w`, each as the mean of all that are up to `r` around it.
pub fn soft(all: Vec<f32>, w: usize, r: usize) -> Vec<f32> {
    let w = w.max(1);
    Field { h: all.len() / w, w, all }.soft(r, false).turned().soft(r, false).turned().all
}

fn dice(x: usize, y: usize, seed: u32) -> usize {
    let mut v = (x as u32).wrapping_mul(0x9e37_79b9) ^ (y as u32).wrapping_mul(0x85eb_ca6b) ^ seed.wrapping_mul(0xc2b2_ae35);
    for _ in 0..2 {
        v = (v ^ (v >> 15)).wrapping_mul(0x2c1b_3c6d);
        v = (v ^ (v >> 12)).wrapping_mul(0x297a_2d39);
    }
    (v ^ (v >> 15)) as usize
}

/// How much lighter or darker the piece is at each place than around it, and for each colour its
/// mean and how it goes with the light.
fn grain(p: &Image, endless: bool) -> (Field, [[f32; 2]; 3]) {
    let pixels = || p.rgba.chunks_exact(4);
    let all: Vec<f32> = pixels().map(|c| 0.3 * f32::from(c[0]) + 0.6 * f32::from(c[1]) + 0.1 * f32::from(c[2])).collect();
    let n = all.len() as f32;
    let mean = all.iter().sum::<f32>() / n;
    let wide = all.iter().map(|l| (l - mean).powi(2)).sum::<f32>().max(1.0);
    let colours = [0, 1, 2].map(|c| {
        let own = pixels().map(|q| f32::from(q[c])).sum::<f32>() / n;
        [own, pixels().zip(&all).map(|(q, l)| (f32::from(q[c]) - own) * (l - mean)).sum::<f32>() / wide]
    });
    let mut light = Field { w: p.w as usize, h: p.h as usize, all };
    let r = (light.w.min(light.h) / SPOT).max(1);
    let around = light.soft(r, endless).turned().soft(r, endless).turned();
    light.all.iter_mut().zip(&around.all).for_each(|(l, a)| *l -= a);
    (light, colours)
}

/// Pieces over each other, each from another place, added to `out`, whose rows are `w` long. Where
/// one is all there its neighbours begin, and each ends in the middle of them.
fn strew(from: &Field, endless: bool, part: f32, (out, w): (&mut [f32], usize), seed: u32) {
    let h = out.len() / w;
    let most = (from.w.min(from.h) / 2).max(1);
    // where each of the cells begins: a whole number of them goes around
    let cells = |long: usize| {
        let n = long.div_ceil(most).max(2);
        (0..=n).map(|i| i * long / n).collect::<Vec<_>>()
    };
    let (xs, ys) = (cells(w), cells(h));
    let far = |c: &[usize]| 2 * c.windows(2).map(|p| p[1] - p[0]).max().unwrap_or(1);
    let (pw, ph) = (far(&xs), far(&ys));
    let long = endless.then(|| from.onward(pw, ph));
    let from = long.as_ref().unwrap_or(from);
    let (free_x, free_y) = (from.w.saturating_sub(pw) + 1, from.h.saturating_sub(ph) + 1);
    // how much of a piece is there in its first cell; the rest of it is still the one before it.
    // (Where two are mixed they would be paler than one: that is made up for.)
    let seen = |size: usize| -> Vec<[f32; 2]> {
        (0..size).map(|n| {
            let t = (n as f32 + 0.5) / size as f32;
            let new = t * t * (3.0 - 2.0 * t);
            let both = new.hypot(1.0 - new);
            [new / both, (1.0 - new) / both]
        }).collect()
    };
    let (across, down) = (xs.len() - 1, ys.len() - 1);
    let (xs, seen, far) = (&xs, &seen, |ci: usize, cj: usize| (dice(ci, cj, seed) % free_x, dice(ci, cj, seed + 1) % free_y));
    // one row of cells: nothing of it lies in another one, so that all are made at the same time
    let band = |j: usize, out: &mut [f32]| {
        let y = &ys[j..j + 2];
        let tall = seen(y[1] - y[0]);
        for (i, x) in xs.windows(2).enumerate() {
            let broad = seen(x[1] - x[0]);
            for (up, left) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                // its own piece, and those that began in the cells before it
                let (ci, cj) = ((i + across - left) % across, (j + down - up) % down);
                let (dx, dy) = far(ci, cj);
                let (dx, dy) = (dx + left * (xs[ci + 1] - xs[ci]), dy + up * (ys[cj + 1] - ys[cj]));
                for (n, there) in tall.iter().enumerate() {
                    // (a piece of a pixel or two has no more rows)
                    let row = &from.all[(dy + n).min(from.h - 1) * from.w..][..from.w];
                    let row = &row[dx.min(from.w - 1)..];
                    let much = part * there[up];
                    let to = &mut out[n * w + x[0]..][..broad.len()];
                    to.iter_mut().zip(row).zip(&broad).for_each(|((to, l), b)| *to += l * much * b[left]);
                }
            }
        }
    };
    std::thread::scope(|s| {
        let mut rest = out;
        for (j, y) in ys.windows(2).enumerate() {
            let (own, next) = rest.split_at_mut((y[1] - y[0]) * w);
            rest = next;
            let band = &band;
            s.spawn(move || band(j, own));
        }
    });
}

/// So wide and high, of this piece. The same numbers give the same ground.
pub fn ground(p: &Image, (w, h): (u32, u32), how: Calm, seed: u32) -> Image {
    if p.w == 0 || p.h == 0 || w == 0 || h == 0 || p.rgba.len() < (p.w * p.h * 4) as usize {
        return Image { w: 0, h: 0, rgba: Vec::new() };
    }
    let (fine, colours) = grain(p, how.endless);
    let large = fine.larger(LARGE, how.endless);
    let mut light = vec![0.0; (w * h) as usize];
    for (n, from) in [&fine, &large].into_iter().enumerate() {
        strew(from, how.endless, PARTS[n] * how.seen, (&mut light, w as usize), seed + 7 * n as u32);
    }
    let [r, g, b] = colours.map(|c| c.map(|v| v * how.bright));
    let of = |[mean, slope]: [f32; 2], l: f32| (mean + slope * l + 0.5).clamp(0.0, 255.0) as u8;
    let rgba = light.iter().flat_map(|&l| [of(r, l), of(g, l), of(b, l), 255]).collect();
    Image { w, h, rgba }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A piece with one large light spot and some grain.
    fn piece(w: u32, h: u32) -> Image {
        let rgba = (0..w * h).flat_map(|n| {
            let (x, y) = (n % w, n / w);
            let spot = if x > w / 2 && y > h / 2 { 60 } else { 0 };
            let v = 60 + spot + (dice(x as usize, y as usize, 3) % 40) as u8;
            [v, v + 20, v / 2, 255]
        }).collect();
        Image { w, h, rgba }
    }

    fn light(i: &Image) -> Vec<f32> {
        i.rgba.chunks_exact(4).map(|p| f32::from(p[1])).collect()
    }

    fn mean(all: impl Iterator<Item = f32>) -> f32 {
        let (sum, n) = all.fold((0.0, 0.0), |(s, n), v| (s + v, n + 1.0));
        sum / n
    }

    const HOW: Calm = Calm { endless: false, seen: 0.8, bright: 0.8 };

    #[test]
    fn nothing_of_it_is_found_again() {
        let (w, h) = (300, 200);
        let l = light(&ground(&piece(90, 70), (w, h), HOW, 1));
        let all = mean(l.iter().copied());
        let own = mean(l.iter().map(|v| (v - all).powi(2)));
        assert!(own > 4.0, "there is grain: {own}");
        // moved by any way that a piece is wide, or seen in a mirror, it is another picture
        let at = |x: u32, y: u32| l[((y % h) * w + x % w) as usize] - all;
        let alike = |other: &dyn Fn(u32, u32) -> f32| mean((0..w * h).map(|n| at(n % w, n / w) * other(n % w, n / w))) / own;
        for by in [35, 45, 90, 180] {
            assert!(alike(&|x, y| at(x + by, y)) < 0.3 && alike(&|x, y| at(x, y + by)) < 0.3, "{by}");
        }
        for axis in (0..2 * w).step_by(15) {
            assert!(alike(&|x, y| at(axis + w - x, y)) < 0.3, "a mirror at {axis}");
        }
    }

    #[test]
    fn it_goes_on_in_itself_and_has_no_spots() {
        for endless in [false, true] {
            let (w, h) = (240usize, 180usize);
            let l = light(&ground(&piece(80, 64), (w as u32, h as u32), Calm { endless, ..HOW }, 2));
            let step = |a: usize, b: usize| mean((0..h).map(|y| (l[y * w + a] - l[y * w + b]).abs()));
            let inside = (1..w).map(|x| step(x - 1, x)).fold(0.0, f32::max);
            assert!(step(w - 1, 0) <= inside * 1.2, "from right to left");
            let step = |a: usize, b: usize| mean((0..w).map(|x| (l[a * w + x] - l[b * w + x]).abs()));
            let inside = (1..h).map(|y| step(y - 1, y)).fold(0.0, f32::max);
            assert!(step(h - 1, 0) <= inside * 1.2, "from below to above");
            // every part of it is as light as the others
            let all = mean(l.iter().copied());
            for n in 0..12 {
                let (x, y) = (n % 4 * 60, n / 4 * 60);
                let here = mean((0..3600).map(|i| l[(y + i / 60) * w + x + i % 60]));
                assert!((here - all).abs() < 6.0, "{n}: {here} {all}");
            }
        }
    }

    #[test]
    fn it_is_darker_and_of_the_same_colour() {
        let p = piece(64, 64);
        let g = ground(&p, (128, 128), HOW, 3);
        for c in 0..3 {
            let of = |i: &Image| mean(i.rgba.chunks_exact(4).map(|p| f32::from(p[c])));
            assert!((of(&g) - of(&p) * HOW.bright).abs() < 2.0, "{c}: {} {}", of(&g), of(&p));
        }
    }

    #[test]
    fn a_tiny_piece_or_none_does_no_harm() {
        for (w, h) in [(0, 0), (1, 1), (2, 1), (3, 2), (16, 1)] {
            for endless in [false, true] {
                let g = ground(&piece(w, h), (40, 30), Calm { endless, ..HOW }, 4);
                assert_eq!(g.rgba.len(), if w == 0 { 0 } else { 4800 });
            }
        }
    }
}
