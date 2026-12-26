// SPDX-License-Identifier: GPL-3.0-or-later

//! Cutting, joining and enlarging pictures: the originals have one picture for
//! one size of screen, and we need pieces for all of them.

use wusel_input::draw::Image;

/// A part of a picture: left, top, width, height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cut(pub i32, pub i32, pub u32, pub u32);

impl Cut {
    /// The same part of a picture that is so many times larger.
    pub fn by(self, k: u32) -> Cut {
        Cut(self.0 * k as i32, self.1 * k as i32, self.2 * k, self.3 * k)
    }
}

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

    /// As [`Cut::by`].
    pub fn by(self, k: u32) -> Fade {
        Fade { left: self.left * k, top: self.top * k, right: self.right * k, bottom: self.bottom * k }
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

/// The same everywhere as bright as on the average, for patterns that repeat themselves: what
/// is larger than this many pixels is levelled.
pub fn even(i: &Image, over: u32) -> Image {
    let (w, h) = (i.w as usize, i.h as usize);
    let mut out = i.clone();
    if w == 0 || h == 0 {
        return out;
    }
    for c in 0..3 {
        // sums of everything above and to the left
        let mut sums = vec![0u64; (w + 1) * (h + 1)];
        for y in 0..h {
            let mut line = 0;
            for x in 0..w {
                line += u64::from(i.rgba[(y * w + x) * 4 + c]);
                sums[(y + 1) * (w + 1) + x + 1] = sums[y * (w + 1) + x + 1] + line;
            }
        }
        let mean = |x0: usize, y0: usize, x1: usize, y1: usize| {
            let at = |x: usize, y: usize| sums[y * (w + 1) + x];
            (at(x1, y1) + at(x0, y0) - at(x0, y1) - at(x1, y0)) as f32 / ((x1 - x0) * (y1 - y0)) as f32
        };
        let (all, r) = (mean(0, 0, w, h), over as usize);
        for y in 0..h {
            for x in 0..w {
                let here = mean(x.saturating_sub(r), y.saturating_sub(r), (x + r + 1).min(w), (y + r + 1).min(h));
                let p = &mut out.rgba[(y * w + x) * 4 + c];
                *p = (f32::from(*p) * all / here.max(1.0)).round().min(255.0) as u8;
            }
        }
    }
    out
}

/// A part of a picture that goes on in itself on all sides: what follows it there (so many
/// pixels to the right and below) passes over into its beginning.
pub fn endless(i: &Image, c: Cut, (over_x, over_y): (u32, u32)) -> Image {
    let Cut(x, y, w, h) = c;
    let mut across = empty(w, h + over_y);
    lay(&mut across, i, Cut(x, y, w, h + over_y), (0, 0), Fade::NONE);
    if over_x > 0 {
        lay(&mut across, i, Cut(x + w as i32, y, over_x, h + over_y), (0, 0), Fade { right: over_x, ..Fade::NONE });
    }
    let mut out = crop(&across, Cut(0, 0, w, h));
    if over_y > 0 {
        lay(&mut out, &across, Cut(0, h as i32, w, over_y), (0, 0), Fade { bottom: over_y, ..Fade::NONE });
    }
    out
}

/// As a mirror shows it.
pub fn mirrored(i: &Image) -> Image {
    let mut out = empty(i.w, i.h);
    for y in 0..i.h as i32 {
        for x in 0..i.w as i32 {
            set(&mut out, i.w as i32 - 1 - x, y, pixel(i, x, y));
        }
    }
    out
}

/// What goes on at the left of a picture, so wide: its first `of` columns to and fro.
pub fn onward(i: &Image, w: u32, of: u32) -> Image {
    let mut out = empty(w, i.h);
    let of = of.clamp(1, i.w.max(1));
    for n in 0..w {
        let there = n % (2 * of);
        let from = if there < of { there } else { 2 * of - 1 - there };
        lay(&mut out, i, Cut(from as i32, 0, 1, i.h), ((w - 1 - n) as i32, 0), Fade::NONE);
    }
    out
}

/// So wide and high, of a pattern that repeats itself.
pub fn tiled(i: &Image, w: u32, h: u32) -> Image {
    let mut out = empty(w, h);
    for y in (0..h).step_by(i.h.max(1) as usize) {
        for x in (0..w).step_by(i.w.max(1) as usize) {
            put(&mut out, i, (x as i32, y as i32));
        }
    }
    out
}

/// It lets so much of what is below through.
pub fn thin(mut i: Image, seen: f32) -> Image {
    i.rgba.chunks_exact_mut(4).for_each(|p| p[3] = (f32::from(p[3]) * seen).round() as u8);
    i
}

/// In another size, every pixel made of those that lie under it.
pub fn sized(i: &Image, w: u32, h: u32) -> Image {
    if i.w == 0 || i.h == 0 || w == 0 || h == 0 {
        return empty(w, h);
    }
    // which pixels one is made of, and how much of each
    let of = |n: u32, from: u32, to: u32| -> Vec<(usize, f32)> {
        let step = from as f32 / to as f32;
        let (middle, far) = ((n as f32 + 0.5) * step - 0.5, step.max(1.0));
        let (a, b) = ((middle - far).ceil() as i32, (middle + far).floor() as i32);
        let all: Vec<(usize, f32)> =
            (a..=b).map(|k| (k.clamp(0, from as i32 - 1) as usize, 1.0 - (k as f32 - middle).abs() / far)).filter(|k| k.1 > 0.0).collect();
        let sum: f32 = all.iter().map(|k| k.1).sum();
        all.into_iter().map(|(k, v)| (k, v / sum)).collect()
    };
    let sum = |parts: &[(usize, f32)], from: &dyn Fn(usize) -> [f32; 4]| {
        let mut out = [0f32; 4];
        for (k, v) in parts {
            out.iter_mut().zip(from(*k)).for_each(|(o, c)| *o += c * v);
        }
        out
    };
    // (colours count as much as they are seen)
    let wide = i.w as usize;
    let get = |at: usize| {
        let p = &i.rgba[at * 4..at * 4 + 4];
        let a = f32::from(p[3]) / 255.0;
        [f32::from(p[0]) * a, f32::from(p[1]) * a, f32::from(p[2]) * a, a]
    };
    let across: Vec<Vec<(usize, f32)>> = (0..w).map(|x| of(x, i.w, w)).collect();
    let rows: Vec<Vec<[f32; 4]>> = (0..i.h as usize).map(|y| across.iter().map(|parts| sum(parts, &|k| get(y * wide + k))).collect()).collect();
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        let parts = of(y, i.h, h);
        for x in 0..w as usize {
            let p = sum(&parts, &|k| rows[k][x]);
            let plain = |c: f32| if p[3] < 0.002 { 0 } else { (c / p[3]).round().clamp(0.0, 255.0) as u8 };
            rgba.extend([plain(p[0]), plain(p[1]), plain(p[2]), (p[3] * 255.0).round().clamp(0.0, 255.0) as u8]);
        }
    }
    Image { w, h, rgba }
}

/// The part of it that can be seen at all.
pub fn trimmed(i: &Image) -> Image {
    let seen = |x: u32, y: u32| i.rgba[((y * i.w + x) * 4 + 3) as usize] > 8;
    let columns = || (0..i.w).filter(|x| (0..i.h).any(|y| seen(*x, y)));
    let rows = || (0..i.h).filter(|y| (0..i.w).any(|x| seen(x, *y)));
    let (Some(l), Some(t), Some(r), Some(b)) = (columns().next(), rows().next(), columns().next_back(), rows().next_back()) else { return i.clone() };
    crop(i, Cut(l as i32, t as i32, r + 1 - l, b + 1 - t))
}

/// In the middle of a square that is no larger than it has to be.
pub fn squared(i: &Image) -> Image {
    let side = i.w.max(i.h);
    let mut s = empty(side, side);
    put(&mut s, i, (((side - i.w) / 2) as i32, ((side - i.h) / 2) as i32));
    s
}

/// With a tick or a cross in its middle, bright with a dark rim: whoever does not tell green from red
/// sees what it means all the same.
pub fn marked(i: &Image, good: bool) -> Image {
    // in heights of the picture, from its middle
    let lines: &[[(f32, f32); 2]] = match good {
        true => &[[(-0.23, 0.0), (-0.06, 0.18)], [(-0.06, 0.18), (0.25, -0.2)]],
        false => &[[(-0.18, -0.18), (0.18, 0.18)], [(0.18, -0.18), (-0.18, 0.18)]],
    };
    let far = |x: f32, y: f32| {
        let of = |[a, b]: &[(f32, f32); 2]| {
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
            (x - a.0 - t * dx).hypot(y - a.1 - t * dy)
        };
        lines.iter().map(of).fold(f32::INFINITY, f32::min)
    };
    let (w, h) = (i.w as f32, i.h.max(1) as f32);
    let mut out = i.clone();
    for y in 0..i.h {
        for x in 0..i.w {
            let d = far((x as f32 + 0.5 - w / 2.0) / h, (y as f32 + 0.5 - h / 2.0) / h);
            for (wide, c) in [(0.125, [24, 16, 12, 255]), (0.06, [255, 252, 236, 255])] {
                let seen = ((wide - d) * h + 0.5).clamp(0.0, 1.0);
                let under = pixel(&out, x as i32, y as i32);
                set(&mut out, x as i32, y as i32, mixed(under, c, seen));
            }
        }
    }
    out
}

/// Lying on its left side.
pub fn turned(i: &Image) -> Image {
    let mut out = empty(i.h, i.w);
    for y in 0..i.h as i32 {
        for x in 0..i.w as i32 {
            set(&mut out, y, i.w as i32 - 1 - x, pixel(i, x, y));
        }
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

/// Where the `n`th pixel comes from if a line of so many goes on to and fro.
fn to_and_fro(n: u32, of: u32) -> u32 {
    let there = n % (2 * of).max(1);
    if there < of { there } else { 2 * of - 1 - there }
}

/// How bright a pattern is on the average, how much that changes, and the same of its colours.
fn tone(i: &Image, c: Cut) -> (f32, f32, [(f32, f32); 3]) {
    let all: Vec<[u8; 4]> = (0..c.3 as i32).flat_map(|y| (0..c.2 as i32).map(move |x| (x, y))).map(|(x, y)| pixel(i, c.0 + x, c.1 + y)).collect();
    let n = all.len().max(1) as f32;
    let of = |get: &dyn Fn(&[u8; 4]) -> f32| {
        let mean = all.iter().map(get).sum::<f32>() / n;
        (mean, (all.iter().map(|p| (get(p) - mean).powi(2)).sum::<f32>() / n).sqrt())
    };
    let (mean, change) = of(&light);
    (mean, change, [0, 1, 2].map(|k| of(&|p| f32::from(p[k]))))
}

fn light(p: &[u8; 4]) -> f32 {
    (f32::from(p[0]) + f32::from(p[1]) + f32::from(p[2])) / 3.0
}

/// A button with a frame (`edges`: left, top, right, below) whose inside is so many times as wide
/// and high, both odd. Repeated side by side a low strip becomes a zebra: what is inside is laid
/// out with another, larger piece of what it is made of (`stuff`, from a place in it on) in the
/// colours it has. `inside`: how far that reaches into the edges, where they are not the frame any more.
pub fn grown(i: &Image, (left, top, right, below): (u32, u32, u32, u32), (across, down): (u32, u32), stuff: &Image, at: (u32, u32), inside: Fade) -> Image {
    let (w, h) = (i.w.saturating_sub(left + right), i.h.saturating_sub(top + below));
    if w == 0 || h == 0 || stuff.w == 0 || stuff.h == 0 {
        return i.clone();
    }
    let (wide, high) = (w * across, h * down);
    let mut out = empty(left + wide + right, top + high + below);
    // the frame goes on in its own mirror
    let from = |n: u32, first: u32, mid: u32, long: u32| match n {
        _ if n < first => n,
        _ if n < first + long => first + to_and_fro(n - first, mid),
        _ => n - long + mid,
    };
    for y in 0..out.h {
        for x in 0..out.w {
            let p = pixel(i, from(x, left, w, wide) as i32, from(y, top, h, high) as i32);
            set(&mut out, x as i32, y as i32, p);
        }
    }
    let part = Cut((left - inside.left) as i32, (top - inside.top) as i32, wide + inside.left + inside.right, high + inside.top + inside.bottom);
    let (mean, change, _) = tone(stuff, Cut(0, 0, stuff.w, stuff.h));
    let (_, _, like) = tone(i, Cut(left as i32, top as i32, w, h));
    let mut fill = empty(part.2, part.3);
    for y in 0..fill.h {
        for x in 0..fill.w {
            let p = pixel(stuff, to_and_fro(at.0 + x, stuff.w) as i32, to_and_fro(at.1 + y, stuff.h) as i32);
            let far = (light(&p) - mean) / change.max(1.0);
            let c = like.map(|(mean, change)| (mean + far * change).round().clamp(0.0, 255.0) as u8);
            set(&mut fill, x as i32, y as i32, [c[0], c[1], c[2], 255]);
        }
    }
    let soft = inside.left.min(inside.top) / 2;
    lay(&mut out, &fill, Cut(0, 0, fill.w, fill.h), (part.0, part.1), Fade { left: soft, top: soft, right: 0, bottom: 0 });
    out
}

/// The same for a frame (`edges`: left, top, right, below) whose middle is repeated: it is made
/// larger beside itself, so that no colour of the frame gets into it.
pub fn twice_framed(i: &Image, (left, top, right, below): (u32, u32, u32, u32)) -> Image {
    let (w, h) = (i.w.saturating_sub(left + right), i.h.saturating_sub(top + below));
    if w == 0 || h == 0 {
        return twice(i);
    }
    // for both directions: from where, how much, and where it is with three middles
    let parts = |first: u32, mid: u32, last: u32| {
        let of = |n: u32| (first, mid, first + n * mid);
        [(0, first, 0), of(0), of(1), of(2), (first + mid, last, first + 3 * mid)]
    };
    let (across, down) = (parts(left, w, right), parts(top, h, below));
    let mut all = empty(left + 3 * w + right, top + 3 * h + below);
    for (y, ph, ty) in down {
        for (x, pw, tx) in across {
            lay(&mut all, i, Cut(x as i32, y as i32, pw, ph), (tx as i32, ty as i32), Fade::NONE);
        }
    }
    let big = twice(&all);
    let mut out = empty(2 * i.w, 2 * i.h);
    // (the middle one of the three)
    for (y, ph, ty) in [down[0], down[2], down[4]] {
        for (x, pw, tx) in [across[0], across[2], across[4]] {
            lay(&mut out, &big, Cut(2 * tx as i32, 2 * ty as i32, 2 * pw, 2 * ph), (2 * x as i32, 2 * y as i32), Fade::NONE);
        }
    }
    out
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

/// With its alpha multiplied into the colours, and back.
fn multiplied(i: &Image) -> Vec<[f32; 4]> {
    let of = |p: &[u8]| {
        let a = f32::from(p[3]);
        [f32::from(p[0]) * a / 255.0, f32::from(p[1]) * a / 255.0, f32::from(p[2]) * a / 255.0, a]
    };
    i.rgba.chunks_exact(4).map(of).collect()
}

/// Blurred by `by` pixels, in both directions.
fn blurred(from: &[[f32; 4]], (w, h): (usize, usize), by: f32) -> Vec<[f32; 4]> {
    let far = (by * 3.0).ceil() as i32;
    let part: Vec<f32> = (-far..=far).map(|d| (-(d * d) as f32 / (2.0 * by * by)).exp()).collect();
    let all: f32 = part.iter().sum();
    let mix = |line: &dyn Fn(usize) -> [f32; 4], n: usize, most: usize| {
        let mut out = [0.0f32; 4];
        for (d, k) in (-far..=far).zip(&part) {
            let p = line((n as i32 + d).clamp(0, most as i32 - 1) as usize);
            out.iter_mut().zip(p).for_each(|(o, v)| *o += v * k / all);
        }
        out
    };
    let across: Vec<[f32; 4]> = (0..w * h).map(|n| mix(&|x| from[n / w * w + x], n % w, w)).collect();
    (0..w * h).map(|n| mix(&|y| across[y * w + n % w], n / w, h)).collect()
}

/// For a small picture that was made larger: without the steps of its pixels, and with contours that
/// are clear again. `by`: how large a step is; `clear`: how much of the contours comes back; `edge`:
/// how much steeper what is transparent ends (1: as it is).
pub fn soft(i: &Image, by: f32, clear: f32, edge: f32) -> Image {
    if i.w == 0 || i.h == 0 {
        return i.clone();
    }
    let size = (i.w as usize, i.h as usize);
    let even = blurred(&multiplied(i), size, by);
    let wide = blurred(&even, size, by * 1.8);
    let mut rgba = Vec::with_capacity(i.rgba.len());
    for (e, w) in even.iter().zip(&wide) {
        let p: [f32; 4] = std::array::from_fn(|k| (e[k] + (e[k] - w[k]) * clear).clamp(0.0, 255.0));
        let seen = p[3].max(0.01);
        rgba.extend([p[0], p[1], p[2]].map(|v| (v * 255.0 / seen).round().clamp(0.0, 255.0) as u8));
        rgba.push(((p[3] - 127.5) * edge + 127.5).round().clamp(0.0, 255.0) as u8);
    }
    Image { w: i.w, h: i.h, rgba }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_go_and_what_is_even_stays() {
        let even = soft(&plain(20, 12, [10, 200, 30, 255]), 2.0, 1.0, 2.0);
        assert!(even.rgba.chunks_exact(4).all(|p| p == [10, 200, 30, 255]));
        // half of it is empty: what is seen keeps its colour, and the edge its place
        let mut half = empty(20, 12);
        put(&mut half, &plain(10, 12, [10, 200, 30, 255]), (0, 0));
        let half = soft(&half, 1.0, 0.0, 1.0);
        assert!(pixel(&half, 9, 6)[3] > 128 && pixel(&half, 10, 6)[3] < 128 && pixel(&half, 18, 6)[3] == 0);
        assert!(pixel(&half, 10, 6)[1].abs_diff(200) <= 2);
        assert_eq!(soft(&empty(0, 3), 1.0, 1.0, 1.0).rgba.len(), 0);
    }

    fn plain(w: u32, h: u32, c: [u8; 4]) -> Image {
        Image { w, h, rgba: c.repeat((w * h) as usize) }
    }

    #[test]
    fn a_mark_is_in_the_middle_and_nowhere_else() {
        let stone = plain(80, 34, [0, 160, 0, 255]);
        for good in [true, false] {
            let m = marked(&stone, good);
            assert_eq!((m.w, m.h), (80, 34));
            assert!((0..34).all(|y| [0, 79].iter().all(|x| pixel(&m, *x, y) == [0, 160, 0, 255])));
        }
        // a cross goes through the middle, a tick passes below it
        assert_eq!(pixel(&marked(&stone, false), 40, 17), [255, 252, 236, 255]);
        assert_ne!(pixel(&marked(&stone, true), 40, 17), [255, 252, 236, 255]);
    }

    #[test]
    fn a_plain_picture_stays_plain() {
        let big = twice(&plain(5, 3, [10, 200, 30, 255]));
        assert_eq!((big.w, big.h), (10, 6));
        assert!(big.rgba.chunks_exact(4).all(|p| p == [10, 200, 30, 255]));
        assert_eq!(twice(&empty(0, 4)).rgba.len(), 0);
    }

    #[test]
    fn a_frame_stays_out_of_what_it_is_around() {
        let mut i = plain(8, 6, [250, 250, 250, 255]);
        put(&mut i, &plain(4, 3, [40, 40, 40, 255]), (2, 2));
        let mixed = |i: &Image| (4..12).flat_map(|x| (4..10).map(move |y| (x, y))).filter(|(x, y)| i.rgba[((y * i.w + x) * 4) as usize] != 40).count();
        assert!(mixed(&twice(&i)) > 0);
        let big = twice_framed(&i, (2, 2, 2, 1));
        assert_eq!((big.w, big.h, mixed(&big)), (16, 12, 0));
        assert!(big.rgba[..4 * 16].chunks_exact(4).all(|p| p[0] > 240 && p[3] == 255));
        assert_eq!(twice_framed(&i, (4, 2, 4, 1)), twice(&i));
    }

    #[test]
    fn a_larger_button_has_its_frame_and_no_stripes() {
        // a red frame around a dark strip, and grey stuff with a light corner
        let mut i = plain(12, 8, [200, 0, 0, 255]);
        put(&mut i, &plain(8, 2, [40, 60, 20, 255]), (2, 3));
        set(&mut i, 2, 3, [60, 90, 30, 255]);
        let mut stuff = plain(30, 20, [100, 100, 100, 255]);
        put(&mut stuff, &plain(10, 20, [160, 160, 160, 255]), (0, 0));
        let big = grown(&i, (2, 3, 2, 3), (3, 5), &stuff, (0, 0), Fade { left: 1, ..Fade::NONE });
        assert_eq!((big.w, big.h), (2 + 24 + 2, 3 + 10 + 3));
        for (x, y) in [(0, 0), (14, 2), (27, 8), (5, 15), (0, 9)] {
            assert_eq!(pixel(&big, x, y), [200, 0, 0, 255], "{x},{y}");
        }
        // it reaches one pixel into the frame, and is as green as the button was
        let (light, dark) = (pixel(&big, 1, 7), pixel(&big, 20, 7));
        assert!(light[1] > dark[1] && dark[1] > dark[0] && dark[0] > dark[2], "{light:?} {dark:?}");
        assert_eq!(pixel(&big, 20, 3), pixel(&big, 20, 12));
        assert_eq!([0, 1, 2, 3, 4, 5, 6].map(|n| to_and_fro(n, 3)), [0, 1, 2, 2, 1, 0, 0]);
        assert_eq!(grown(&i, (6, 3, 6, 3), (3, 3), &stuff, (0, 0), Fade::NONE), i);
    }

    #[test]
    fn a_picture_can_have_any_size() {
        for (w, h) in [(3, 2), (7, 5), (20, 31)] {
            let i = sized(&plain(7, 5, [10, 200, 30, 255]), w, h);
            assert_eq!((i.w, i.h, i.rgba.len()), (w, h, (w * h * 4) as usize));
            assert!(i.rgba.chunks_exact(4).all(|p| p == [10, 200, 30, 255]), "{w}x{h}");
        }
        // half of it cannot be seen: its colour is not either
        let half = Image { w: 2, h: 1, rgba: vec![200, 100, 0, 255, 0, 0, 255, 0] };
        assert_eq!(sized(&half, 1, 1).rgba, [200, 100, 0, 128]);
        assert_eq!(sized(&empty(0, 3), 2, 2).rgba, [0; 16]);
        let mut board = empty(9, 9);
        put(&mut board, &plain(3, 2, [1, 2, 3, 255]), (4, 5));
        assert_eq!(trimmed(&board), plain(3, 2, [1, 2, 3, 255]));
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

    #[test]
    fn light_and_shade_are_levelled() {
        let mut i = plain(60, 20, [100, 100, 100, 255]);
        for x in 0..60 {
            for y in 0..20 {
                set(&mut i, x, y, [40 + 2 * x as u8, 90, 60, 255]);
            }
        }
        let e = even(&i, 6);
        let (a, b) = (pixel(&e, 15, 10)[0], pixel(&e, 45, 10)[0]);
        assert!(a.abs_diff(b) < 4, "{a} {b}");
        assert_eq!(pixel(&e, 30, 10)[1..], [90, 60, 255]);
    }

    #[test]
    fn an_endless_picture_has_no_seam() {
        let mut i = empty(40, 40);
        for x in 0..40 {
            for y in 0..40 {
                set(&mut i, x, y, [(x * 5) as u8, (y * 5) as u8, 0, 255]);
            }
        }
        let e = endless(&i, Cut(0, 0, 28, 28), (12, 12));
        assert_eq!((e.w, e.h), (28, 28));
        // the first pixel is what follows the last one
        let (last, first) = (pixel(&e, 27, 20), pixel(&e, 0, 20));
        assert!(last[0].abs_diff(first[0]) < 12, "{last:?} {first:?}");
        let (last, first) = (pixel(&e, 20, 27), pixel(&e, 20, 0));
        assert!(last[1].abs_diff(first[1]) < 12, "{last:?} {first:?}");
    }

    #[test]
    fn a_picture_goes_on_to_the_left() {
        let i = Image { w: 3, h: 1, rgba: [1u8, 2, 3].iter().flat_map(|v| [*v, 0, 0, 255]).collect() };
        let reds = |i: &Image| i.rgba.chunks_exact(4).map(|p| p[0]).collect::<Vec<_>>();
        assert_eq!(reds(&onward(&i, 5, 2)), [1, 1, 2, 2, 1]);
        assert_eq!(reds(&mirrored(&i)), [3, 2, 1]);
        assert_eq!(reds(&tiled(&i, 5, 1)), [1, 2, 3, 1, 2]);
        assert_eq!(thin(i, 0.5).rgba[3], 128);
    }
}
