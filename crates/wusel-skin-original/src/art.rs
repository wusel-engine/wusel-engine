// SPDX-License-Identifier: GPL-3.0-or-later

//! Cutting, joining and enlarging pictures: the originals have one picture for
//! one size of screen, and we need pieces for all of them.

use wusel_input::draw::Image;

/// A part of a picture: left, top, width, height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cut(pub i32, pub i32, pub u32, pub u32);

/// How many pixels a piece fades over at its edges.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fade {
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
}

impl Fade {
    pub const NONE: Fade = Fade { left: 0, top: 0, right: 0, bottom: 0 };

    pub const fn all(n: u32) -> Fade {
        Fade { left: n, top: n, right: n, bottom: n }
    }

    /// How much is seen of this pixel, 0 to 1.
    fn at(&self, x: u32, y: u32, w: u32, h: u32) -> f32 {
        let part = |far: u32, over: u32| if over == 0 { 1.0 } else { ((far as f32 + 0.5) / over as f32).min(1.0) };
        part(x, self.left).min(part(y, self.top)).min(part(w - 1 - x, self.right)).min(part(h - 1 - y, self.bottom))
    }
}

pub fn empty(w: u32, h: u32) -> Image {
    Image { w, h, rgba: vec![0; (w * h * 4) as usize] }
}

fn pixel(i: &Image, x: i32, y: i32) -> [u8; 4] {
    if x < 0 || y < 0 || x >= i.w as i32 || y >= i.h as i32 {
        return [0; 4];
    }
    let at = ((y as u32 * i.w + x as u32) * 4) as usize;
    i.rgba.get(at..at + 4).and_then(|p| p.try_into().ok()).unwrap_or([0; 4])
}

fn set(i: &mut Image, x: i32, y: i32, c: [u8; 4]) {
    if x < 0 || y < 0 || x >= i.w as i32 || y >= i.h as i32 {
        return;
    }
    let at = ((y as u32 * i.w + x as u32) * 4) as usize;
    if let Some(p) = i.rgba.get_mut(at..at + 4) {
        p.copy_from_slice(&c);
    }
}

/// `over` on `under`, so much of it seen.
fn mixed(under: [u8; 4], over: [u8; 4], seen: f32) -> [u8; 4] {
    let a = f32::from(over[3]) / 255.0 * seen;
    let b = f32::from(under[3]) / 255.0 * (1.0 - a);
    let all = a + b;
    if all <= 0.0 {
        return [0; 4];
    }
    let part = |n: usize| ((f32::from(over[n]) * a + f32::from(under[n]) * b) / all).round() as u8;
    [part(0), part(1), part(2), (all * 255.0).round() as u8]
}

pub fn crop(i: &Image, c: Cut) -> Image {
    let mut out = empty(c.2, c.3);
    lay(&mut out, i, c, (0, 0), Fade::NONE);
    out
}

/// A part of `from` on `to`, its upper left corner there.
pub fn lay(to: &mut Image, from: &Image, c: Cut, (x, y): (i32, i32), fade: Fade) {
    for v in 0..c.3 {
        for u in 0..c.2 {
            let p = pixel(from, c.0 + u as i32, c.1 + v as i32);
            let (tx, ty) = (x + u as i32, y + v as i32);
            let seen = fade.at(u, v, c.2, c.3);
            let p = if seen >= 1.0 && p[3] == 255 { p } else { mixed(pixel(to, tx, ty), p, seen) };
            set(to, tx, ty, p);
        }
    }
}

/// All of a picture on another.
pub fn put(to: &mut Image, from: &Image, at: (i32, i32)) {
    lay(to, from, Cut(0, 0, from.w, from.h), at, Fade::NONE);
}

/// It becomes transparent towards its edges.
pub fn faded(mut i: Image, fade: Fade) -> Image {
    let (w, h) = (i.w, i.h);
    for y in 0..h {
        for x in 0..w {
            let at = ((y * w + x) * 4 + 3) as usize;
            i.rgba[at] = (f32::from(i.rgba[at]) * fade.at(x, y, w, h)).round() as u8;
        }
    }
    i
}

/// Every colour times this.
pub fn lit(i: &Image, by: f32) -> Image {
    let mut out = i.clone();
    for p in out.rgba.chunks_exact_mut(4) {
        p[..3].iter_mut().for_each(|c| *c = (f32::from(*c) * by).min(255.0) as u8);
    }
    out
}

/// What cannot be used.
pub fn grey(i: &Image) -> Image {
    let mut out = i.clone();
    for p in out.rgba.chunks_exact_mut(4) {
        let v = ((u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2])) / 3) as u8;
        p[..3].fill(v);
    }
    out
}

/// Pictures of the same size side by side.
pub fn beside(all: &[&Image]) -> Image {
    let mut out = empty(all.iter().map(|i| i.w).sum(), all.iter().map(|i| i.h).max().unwrap_or(0));
    let mut x = 0;
    for i in all {
        put(&mut out, i, (x, 0));
        x += i.w as i32;
    }
    out
}

/// The weights of four neighbours for a point between the two in the middle (Catmull and Rom).
fn weights(t: f32) -> [f32; 4] {
    let (t2, t3) = (t * t, t * t * t);
    [(-t3 + 2.0 * t2 - t) / 2.0, (3.0 * t3 - 5.0 * t2 + 2.0) / 2.0, (-3.0 * t3 + 4.0 * t2 + t) / 2.0, (t3 - t2) / 2.0]
}

/// Twice as wide and high, with smooth curves instead of steps. What is transparent has no
/// colour that could be seen at the edges.
pub fn twice(i: &Image) -> Image {
    if i.w == 0 || i.h == 0 {
        return i.clone();
    }
    let (w, h) = (i.w as usize, i.h as usize);
    let from: Vec<[f32; 4]> = i
        .rgba
        .chunks_exact(4)
        .map(|p| {
            let a = f32::from(p[3]);
            [f32::from(p[0]) * a / 255.0, f32::from(p[1]) * a / 255.0, f32::from(p[2]) * a / 255.0, a]
        })
        .collect();
    // a pixel becomes two, a quarter to the left and to the right of its middle
    let of = |n: usize, most: usize| -> ([usize; 4], [f32; 4]) {
        let (first, t) = if n % 2 == 0 { (n as i32 / 2 - 2, 0.75) } else { (n as i32 / 2 - 1, 0.25) };
        (std::array::from_fn(|k| (first + k as i32).clamp(0, most as i32 - 1) as usize), weights(t))
    };
    let sum = |at: [usize; 4], by: [f32; 4], line: &dyn Fn(usize) -> [f32; 4]| {
        let mut out = [0.0f32; 4];
        for (k, b) in at.into_iter().zip(by) {
            let p = line(k);
            out.iter_mut().zip(p).for_each(|(o, v)| *o += v * b);
        }
        out
    };
    let mut across = Vec::with_capacity(w * 2 * h);
    for row in from.chunks_exact(w) {
        for x in 0..w * 2 {
            let (at, by) = of(x, w);
            across.push(sum(at, by, &|k| row[k]));
        }
    }
    let mut rgba = Vec::with_capacity(w * h * 16);
    for y in 0..h * 2 {
        let (at, by) = of(y, h);
        for x in 0..w * 2 {
            let p = sum(at, by, &|k| across[k * w * 2 + x]);
            let a = p[3].clamp(0.0, 255.0);
            let plain = |v: f32| if a < 0.5 { 0 } else { (v * 255.0 / a).round().clamp(0.0, 255.0) as u8 };
            rgba.extend([plain(p[0]), plain(p[1]), plain(p[2]), a.round() as u8]);
        }
    }
    Image { w: i.w * 2, h: i.h * 2, rgba }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(w: u32, h: u32, c: [u8; 4]) -> Image {
        Image { w, h, rgba: c.repeat((w * h) as usize) }
    }

    #[test]
    fn a_plain_picture_stays_plain() {
        let big = twice(&plain(5, 3, [10, 200, 30, 255]));
        assert_eq!((big.w, big.h), (10, 6));
        assert!(big.rgba.chunks_exact(4).all(|p| p == [10, 200, 30, 255]));
        assert_eq!(twice(&empty(0, 4)).rgba.len(), 0);
    }

    #[test]
    fn pieces_lie_where_they_are_put_and_may_stick_out() {
        let mut to = plain(4, 4, [0, 0, 0, 255]);
        put(&mut to, &plain(3, 3, [255; 4]), (2, -1));
        assert_eq!(pixel(&to, 1, 0), [0, 0, 0, 255]);
        assert_eq!(pixel(&to, 2, 1), [255; 4]);
        assert_eq!(pixel(&to, 3, 2), [0, 0, 0, 255]);
        assert_eq!(crop(&to, Cut(3, 0, 2, 1)).rgba, [255, 255, 255, 255, 0, 0, 0, 0]);
    }

    #[test]
    fn a_piece_fades_into_what_is_there() {
        let mut to = plain(10, 1, [0, 0, 0, 255]);
        lay(&mut to, &plain(10, 1, [200, 200, 200, 255]), Cut(0, 0, 10, 1), (0, 0), Fade { left: 10, ..Fade::NONE });
        assert!(to.rgba.chunks_exact(4).all(|p| p[3] == 255));
        assert!(to.rgba[0] < 20 && to.rgba[36] > 180);
        let alone = faded(plain(10, 1, [200, 200, 200, 255]), Fade { right: 10, ..Fade::NONE });
        assert!(alone.rgba[3] > 230 && alone.rgba[39] < 20 && alone.rgba[36] == 200);
    }
}
