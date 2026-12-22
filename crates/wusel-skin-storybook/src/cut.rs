// SPDX-License-Identifier: GPL-3.0-or-later
//! Cut paper: outlines, and sheets that lie on each other. Every sheet has a
//! shadow by how high it lies and a lit edge where the scissors went.

use crate::color::{Rgb, WHITE};
use wusel_input::draw::Image;

pub type Point = (f32, f32);

/// Small, quick and the same everywhere: hand-cut corners must not differ
/// from start to start.
pub struct Dice(u32);

impl Dice {
    pub fn new(seed: u32) -> Dice {
        Dice(seed.wrapping_mul(2_654_435_761).max(1))
    }

    /// 0 to 1.
    pub fn roll(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }

    pub fn between(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.roll()
    }
}

/// Closed outlines made of short lines.
#[derive(Clone, Debug, Default)]
pub struct Path(pub Vec<Vec<Point>>);

fn curve(out: &mut Vec<Point>, p: [Point; 4]) {
    let long = (0..3).map(|i| (p[i + 1].0 - p[i].0).hypot(p[i + 1].1 - p[i].1)).sum::<f32>();
    let n = (long.sqrt() * 1.6).clamp(3.0, 40.0) as usize;
    for i in 1..=n {
        let t = i as f32 / n as f32;
        let u = 1.0 - t;
        let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
        let sum = |f: fn(&Point) -> f32| p.iter().zip(w).map(|(p, w)| f(p) * w).sum();
        out.push((sum(|p| p.0), sum(|p| p.1)));
    }
}

/// A quadratic curve as a cubic one.
fn bend(out: &mut Vec<Point>, a: Point, c: Point, b: Point) {
    let to = |e: Point| (e.0 + (c.0 - e.0) * 2.0 / 3.0, e.1 + (c.1 - e.1) * 2.0 / 3.0);
    curve(out, [a, to(a), to(b), b]);
}

impl Path {
    pub fn poly(p: &[Point]) -> Path {
        Path(vec![p.to_vec()])
    }

    /// Corners cut by hand: each is off by up to `j`.
    pub fn rough(p: &[Point], j: f32, dice: &mut Dice) -> Path {
        Path(vec![p.iter().map(|p| (p.0 + dice.between(-j, j), p.1 + dice.between(-j, j))).collect()])
    }

    pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Path {
        Path::poly(&[(x, y), (x + w, y), (x + w, y + h), (x, y + h)])
    }

    pub fn round(x: f32, y: f32, w: f32, h: f32, r: f32) -> Path {
        let mut p = Vec::new();
        for (cx, cy, from) in [(x + w - r, y + r, -1.0), (x + w - r, y + h - r, 0.0), (x + r, y + h - r, 1.0), (x + r, y + r, 2.0)] {
            for i in 0..=8 {
                let a = (from + i as f32 / 8.0) * std::f32::consts::FRAC_PI_2;
                p.push((cx + a.cos() * r, cy + a.sin() * r));
            }
        }
        Path(vec![p])
    }

    pub fn disc(x: f32, y: f32, r: f32) -> Path {
        let n = (r.sqrt() * 8.0).clamp(16.0, 120.0) as usize;
        let at = |i| (i as f32 / n as f32 * std::f32::consts::TAU).sin_cos();
        Path(vec![(0..n).map(|i| (x + at(i).1 * r, y + at(i).0 * r)).collect()])
    }

    /// A line through all points, closed at `bottom`: hills, waves, pages.
    pub fn ridge(p: &[Point], bottom: f32) -> Path {
        let mut out = vec![p[0]];
        for i in 0..p.len() - 1 {
            let (a, b) = (p[i.saturating_sub(1)], p[(i + 2).min(p.len() - 1)]);
            let (p1, p2) = (p[i], p[i + 1]);
            let c1 = (p1.0 + (p2.0 - a.0) / 6.0, p1.1 + (p2.1 - a.1) / 6.0);
            let c2 = (p2.0 - (b.0 - p1.0) / 6.0, p2.1 - (b.1 - p1.1) / 6.0);
            curve(&mut out, [p1, c1, c2, p2]);
        }
        out.push((p[p.len() - 1].0, bottom));
        out.push((p[0].0, bottom));
        Path(vec![out])
    }

    /// `M L C Q Z`, absolute, as in SVG. `None`: something else is in it.
    pub fn read(s: &str) -> Option<Path> {
        let mut out: Vec<Vec<Point>> = Vec::new();
        let mut rest = s.trim();
        while let Some(c) = rest.chars().next() {
            let body = rest.get(1..)?;
            let end = body.find(|c: char| c.is_ascii_uppercase()).unwrap_or(body.len());
            let n: Vec<f32> = body[..end].split_ascii_whitespace().map(|v| v.parse().ok()).collect::<Option<_>>()?;
            if n.iter().any(|v| !v.is_finite()) {
                return None;
            }
            let p: Vec<Point> = n.chunks_exact(2).map(|p| (p[0], p[1])).collect();
            rest = &body[end..];
            if c == 'M' {
                out.push(vec![*p.first()?]);
                continue;
            }
            let line = out.last_mut()?;
            let from = *line.last()?;
            match c {
                'L' => line.push(*p.first()?),
                'Q' if p.len() == 2 => bend(line, from, p[0], p[1]),
                'C' if p.len() == 3 => curve(line, [from, p[0], p[1], p[2]]),
                'Z' => {}
                _ => return None,
            }
        }
        Some(Path(out))
    }

    pub fn map(&self, f: impl Fn(Point) -> Point) -> Path {
        Path(self.0.iter().map(|l| l.iter().map(|p| f(*p)).collect()).collect())
    }

    /// Scaled around its origin, then moved.
    pub fn at(&self, x: f32, y: f32, s: f32) -> Path {
        self.map(|p| (x + p.0 * s, y + p.1 * s))
    }

    /// The outlines as strokes of this width.
    pub fn stroke(&self, wide: f32, closed: bool) -> Path {
        let r = wide / 2.0;
        let mut out = Vec::new();
        for l in &self.0 {
            let n = if closed { l.len() } else { l.len().saturating_sub(1) };
            for i in 0..n {
                let (a, b) = (l[i], l[(i + 1) % l.len()]);
                let d = (b.0 - a.0).hypot(b.1 - a.1);
                if d < 1e-4 {
                    continue;
                }
                let (nx, ny) = ((b.1 - a.1) / d * r, (a.0 - b.0) / d * r);
                // all in the same direction: they add up instead of cutting holes
                out.push(vec![(a.0 + nx, a.1 + ny), (b.0 + nx, b.1 + ny), (b.0 - nx, b.1 - ny), (a.0 - nx, a.1 - ny)]);
                if i + 1 < n || closed {
                    out.extend(Path::disc(b.0, b.1, r).0);
                }
            }
        }
        Path(out)
    }
}

/// How much of each pixel something covers, 0 to 255, for a part of a sheet.
pub struct Mask {
    pub x: i32,
    pub y: i32,
    pub w: usize,
    pub h: usize,
    pub a: Vec<u8>,
}

impl Mask {
    /// What `p` (in pixels) covers within `w` x `h`, with `room` around it.
    fn of(p: &Path, w: usize, h: usize, room: f32) -> Option<Mask> {
        let all = || p.0.iter().flatten();
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for q in all() {
            (x0, y0, x1, y1) = (x0.min(q.0), y0.min(q.1), x1.max(q.0), y1.max(q.1));
        }
        let x0 = (x0 - room).floor().clamp(-room - 1.0, w as f32);
        let y0 = (y0 - room).floor().clamp(-room - 1.0, h as f32);
        let x1 = (x1 + room).ceil().clamp(0.0, w as f32 + room + 1.0);
        let y1 = (y1 + room).ceil().clamp(0.0, h as f32 + room + 1.0);
        let (mw, mh) = ((x1 - x0) as i32, (y1 - y0) as i32);
        if mw <= 0 || mh <= 0 {
            return None;
        }
        let (mw, mh) = (mw as usize, mh as usize);
        let mut sum = vec![0f32; (mw + 2) * mh];
        for l in &p.0 {
            for i in 0..l.len() {
                let (a, b) = (l[i], l[(i + 1) % l.len()]);
                add((a.0 - x0, a.1 - y0), (b.0 - x0, b.1 - y0), &mut sum, mw, mh);
            }
        }
        let mut a = vec![0u8; mw * mh];
        for y in 0..mh {
            let mut s = 0.0;
            for x in 0..mw {
                s += sum[y * (mw + 2) + x];
                a[y * mw + x] = (s.abs().min(1.0) * 255.0 + 0.5) as u8;
            }
        }
        Some(Mask { x: x0 as i32, y: y0 as i32, w: mw, h: mh, a })
    }

    /// Softer: three times the mean of what is around is nearly a bell curve.
    pub fn blur(&mut self, sigma: f32) {
        blur(&mut self.a, self.w, self.h, sigma);
    }

    /// Between the pixels, 0 outside.
    #[inline]
    fn get(&self, x: i32, y: i32) -> u32 {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 { 0 } else { self.a[y as usize * self.w + x as usize] as u32 }
    }
}

/// Adds one line to a table of areas; summed up along a row they are the
/// covered part of each pixel.
fn add(a: Point, b: Point, sum: &mut [f32], w: usize, h: usize) {
    if a.1 == b.1 {
        return;
    }
    let (dir, a, b) = if a.1 < b.1 { (1.0, a, b) } else { (-1.0, b, a) };
    let slope = (b.0 - a.0) / (b.1 - a.1);
    let mut x = if a.1 < 0.0 { a.0 - a.1 * slope } else { a.0 };
    let most = w as f32;
    for y in a.1.max(0.0) as usize..h.min(b.1.max(0.0).ceil() as usize) {
        let row = &mut sum[y * (w + 2)..(y + 1) * (w + 2)];
        let dy = ((y + 1) as f32).min(b.1) - (y as f32).max(a.1);
        let next = x + slope * dy;
        let d = dir * dy;
        let (l, r) = if x < next { (x, next) } else { (next, x) };
        let (l, r) = (l.clamp(0.0, most), r.clamp(0.0, most));
        let li = l as usize;
        let ri = r.ceil() as usize;
        if ri <= li + 1 {
            let mid = 0.5 * (l + r) - li as f32;
            row[li] += d - d * mid;
            row[li + 1] += d * mid;
        } else {
            let s = 1.0 / (r - l);
            let lf = l - li as f32;
            let a0 = 0.5 * s * (1.0 - lf) * (1.0 - lf);
            let rf = r - ri as f32 + 1.0;
            let am = 0.5 * s * rf * rf;
            row[li] += d * a0;
            if ri == li + 2 {
                row[li + 1] += d * (1.0 - a0 - am);
            } else {
                let a1 = s * (1.5 - lf);
                row[li + 1] += d * (a1 - a0);
                for v in &mut row[li + 2..ri - 1] {
                    *v += d * s;
                }
                let a2 = a1 + (ri - li - 3) as f32 * s;
                row[ri - 1] += d * (1.0 - a2 - am);
            }
            row[ri] += d * am;
        }
        x = next;
    }
}

pub fn blur(a: &mut [u8], w: usize, h: usize, sigma: f32) {
    // box widths that together have the wanted spread
    let r = ((sigma * sigma * 4.0 + 1.0).sqrt() / 2.0 - 0.5).round() as usize;
    if r == 0 || w == 0 || h == 0 {
        return;
    }
    let mul = (1u32 << 16) / (2 * r as u32 + 1);
    let mut line = vec![0u8; w + 2 * r + 1];
    for row in a.chunks_exact_mut(w) {
        if row.iter().all(|v| *v == row[0]) {
            continue;
        }
        for _ in 0..3 {
            line[..r].fill(row[0]);
            line[r..r + w].copy_from_slice(row);
            line[r + w..].fill(row[w - 1]);
            let mut s: u32 = line[..2 * r].iter().map(|v| *v as u32).sum();
            for x in 0..w {
                s += line[x + 2 * r] as u32;
                row[x] = ((s * mul + (1 << 15)) >> 16).min(255) as u8;
                s -= line[x] as u32;
            }
        }
    }
    // down: whole rows at once, so that memory is read in its order
    let mut old = vec![0u8; w * h];
    let mut s = vec![0u32; w];
    for _ in 0..3 {
        old.copy_from_slice(a);
        let row = |y: isize| {
            let y = y.clamp(0, h as isize - 1) as usize;
            &old[y * w..(y + 1) * w]
        };
        s.fill(0);
        for y in 0..2 * r {
            s.iter_mut().zip(row(y as isize - r as isize)).for_each(|(s, v)| *s += *v as u32);
        }
        for y in 0..h {
            let (new, gone) = (row((y + r) as isize), row(y as isize - r as isize));
            for (((s, new), gone), out) in s.iter_mut().zip(new).zip(gone).zip(&mut a[y * w..(y + 1) * w]) {
                *s += *new as u32;
                *out = ((*s * mul + (1 << 15)) >> 16).min(255) as u8;
                *s -= *gone as u32;
            }
        }
    }
}

/// Shadows by how high a sheet lies: to the right, down, softness, strength.
const SHADOWS: [(f32, f32, f32, f32); 5] = [(0.0, 0.0, 0.0, 0.0), (1.1, 1.4, 1.1, 0.38), (1.8, 2.6, 2.2, 0.42), (3.0, 6.0, 7.0, 0.5), (4.0, 12.0, 16.0, 0.55)];
const SHADE: Rgb = [13, 18, 24];

/// How far a shadow of this height reaches.
pub fn reach(depth: usize) -> f32 {
    let s = SHADOWS[depth.min(4)];
    s.1 + s.2 * 2.6
}

/// A picture in the making. Everything is drawn in units and comes out `k`
/// times as large.
pub struct Sheet {
    pub w: usize,
    pub h: usize,
    pub k: f32,
    /// Where 0,0 is, in units.
    pub origin: Point,
    /// Colour already multiplied by how much of it there is.
    px: Vec<[u8; 4]>,
}

#[inline]
fn part(v: u8, a: u32) -> u32 {
    let t = v as u32 * a + 128;
    (t + (t >> 8)) >> 8
}

#[inline]
fn lay(px: &mut [u8; 4], c: Rgb, a: u32) {
    if a == 255 {
        *px = [c[0], c[1], c[2], 255];
        return;
    }
    let rest = 255 - a;
    for i in 0..3 {
        px[i] = (part(c[i], a) + part(px[i], rest)).min(255) as u8;
    }
    px[3] = (a + part(px[3], rest)).min(255) as u8;
}

impl Sheet {
    /// `w` and `h` in units.
    pub fn new(w: f32, h: f32, k: f32) -> Sheet {
        let (pw, ph) = (((w * k).round() as usize).clamp(1, 8192), ((h * k).round() as usize).clamp(1, 8192));
        Sheet { w: pw, h: ph, k, origin: (0.0, 0.0), px: vec![[0; 4]; pw * ph] }
    }

    /// Puts 0,0 somewhere else than into the corner.
    pub fn with_origin(self, x: f32, y: f32) -> Sheet {
        Sheet { origin: (x, y), ..self }
    }

    fn pixels(&self, p: &Path) -> Path {
        let (o, k) = (self.origin, self.k);
        p.map(|p| ((p.0 + o.0) * k, (p.1 + o.1) * k))
    }

    fn each(&mut self, m: &Mask, f: impl Fn(&mut [u8; 4], u32, i32, i32)) {
        let (x0, x1) = (m.x.max(0), (m.x + m.w as i32).min(self.w as i32));
        let (y0, y1) = (m.y.max(0), (m.y + m.h as i32).min(self.h as i32));
        if x0 >= x1 {
            return;
        }
        for y in y0..y1 {
            let from = (y - m.y) as usize * m.w + (x0 - m.x) as usize;
            let a = &m.a[from..from + (x1 - x0) as usize];
            let to = y as usize * self.w;
            for ((px, a), x) in self.px[to + x0 as usize..to + x1 as usize].iter_mut().zip(a).zip(x0..) {
                if *a > 0 {
                    f(px, *a as u32, x, y);
                }
            }
        }
    }

    /// A sheet of paper of this shape, `depth` 0 (flat, no edge) to 4.
    pub fn cut(&mut self, p: &Path, c: Rgb, depth: usize) {
        self.cut_with(p, c, 1.0, depth, self.k);
    }

    /// `size`: of shadow and edge, in pixels per unit; larger drawings have
    /// larger ones.
    pub fn cut_with(&mut self, p: &Path, c: Rgb, alpha: f32, depth: usize, size: f32) {
        let p = self.pixels(p);
        let depth = depth.min(4);
        let Some(m) = Mask::of(&p, self.w, self.h, 1.0 + if depth > 0 { size * 1.2 } else { 0.0 }) else { return };
        if depth > 0 {
            let (dx, dy, soft, strong) = SHADOWS[depth];
            // under the sheet itself nobody sees its shadow
            let over = (alpha >= 1.0).then_some(&m);
            self.shadow(&p, (dx * size, dy * size), soft * size, strong * alpha, over);
        }
        let full = (alpha * 256.0) as u32;
        let lit = (0.42 * alpha * 256.0) as u32;
        // the edge is seen where the sheet, moved a little, no longer covers
        let (ex, ey) = (0.9 * size, 1.1 * size);
        let (ix, iy) = (ex.floor() as i32, ey.floor() as i32);
        let (fx, fy) = (((ex - ex.floor()) * 16.0) as u32, ((ey - ey.floor()) * 16.0) as u32);
        let (x0, x1) = (m.x.max(0), (m.x + m.w as i32).min(self.w as i32));
        if x0 >= x1 {
            return;
        }
        for y in m.y.max(0)..(m.y + m.h as i32).min(self.h as i32) {
            let from = (y - m.y) as usize * m.w + (x0 - m.x) as usize;
            let row = &m.a[from..from + (x1 - x0) as usize];
            let to = y as usize * self.w;
            let out = &mut self.px[to + x0 as usize..to + x1 as usize];
            let my = y - m.y - iy;
            for (i, (px, a)) in out.iter_mut().zip(row).enumerate() {
                let a = *a as u32;
                if a == 0 {
                    continue;
                }
                lay(px, c, (a * full) >> 8);
                if depth == 0 {
                    continue;
                }
                let mx = i as i32 + x0 - m.x - ix;
                // well inside there is no edge
                if a == 255 && mx > 0 && my > 0 {
                    let j = my as usize * m.w + mx as usize;
                    if m.a[j] & m.a[j - 1] & m.a[j - m.w] & m.a[j - m.w - 1] == 255 {
                        continue;
                    }
                }
                let top = m.get(mx - 1, my - 1) * fx + m.get(mx, my - 1) * (16 - fx);
                let low = m.get(mx - 1, my) * fx + m.get(mx, my) * (16 - fx);
                let behind = (top * fy + low * (16 - fy)) >> 8;
                let e = (a * (255 - behind.min(255)) / 255 * lit) >> 8;
                if e > 0 {
                    lay(px, WHITE, e);
                }
            }
        }
    }

    /// Only the shadow of an outline in pixels.
    fn shadow(&mut self, p: &Path, by: (f32, f32), soft: f32, strong: f32, over: Option<&Mask>) {
        // a soft shadow needs no more than a coarse picture
        let f = if soft > 5.0 { (soft / 2.5).min(8.0).floor() } else { 1.0 };
        let small = p.map(|q| ((q.0 + by.0) / f, (q.1 + by.1) / f));
        let (w, h) = ((self.w as f32 / f).ceil() as usize + 1, (self.h as f32 / f).ceil() as usize + 1);
        let Some(mut m) = Mask::of(&small, w, h, soft / f * 3.0 + 2.0) else { return };
        m.blur(soft / f);
        let strong = (strong * 256.0) as u32;
        if f <= 1.0 {
            self.each(&m, |px, a, x, y| {
                if over.is_none_or(|o| o.get(x - o.x, y - o.y) < 255) {
                    lay(px, SHADE, (a * strong) >> 8);
                }
            });
            return;
        }
        let f = f as i32;
        let (x0, x1) = ((m.x * f).max(0), ((m.x + m.w as i32) * f).min(self.w as i32));
        for y in (m.y * f).max(0)..((m.y + m.h as i32) * f).min(self.h as i32) {
            let (v, fy) = ((2 * y + 1 - f).div_euclid(2 * f), (2 * y + 1 - f).rem_euclid(2 * f) as u32);
            for x in x0..x1 {
                if over.is_some_and(|o| o.get(x - o.x, y - o.y) == 255) {
                    continue;
                }
                let (u, fx) = ((2 * x + 1 - f).div_euclid(2 * f), (2 * x + 1 - f).rem_euclid(2 * f) as u32);
                let (u, v, n) = (u - m.x, v - m.y, 2 * f as u32);
                let top = m.get(u, v) * (n - fx) + m.get(u + 1, v) * fx;
                let low = m.get(u, v + 1) * (n - fx) + m.get(u + 1, v + 1) * fx;
                let a = (top * (n - fy) + low * fy) / (n * n);
                if a > 0 {
                    lay(&mut self.px[y as usize * self.w + x as usize], SHADE, (a * strong) >> 8);
                }
            }
        }
    }

    /// Colour laid over what is there (not over what is empty), by place in
    /// units.
    pub fn shade(&mut self, p: &Path, f: impl Fn(f32, f32) -> (Rgb, f32)) {
        let Some(m) = Mask::of(&self.pixels(p), self.w, self.h, 1.0) else { return };
        let (o, k) = (self.origin, self.k);
        self.each(&m, |px, a, x, y| {
            let (c, t) = f((x as f32 + 0.5) / k - o.0, (y as f32 + 0.5) / k - o.1);
            let a = (a as f32 * t.clamp(0.0, 1.0)) as u32;
            if a > 0 && px[3] > 0 {
                let seen = px[3];
                lay(px, c, a);
                if seen < 255 {
                    // what is half there stays half there
                    let t = seen as f32 / px[3] as f32;
                    *px = px.map(|v| (v as f32 * t) as u8);
                }
            }
        });
    }

    /// The same where there is nothing yet as well.
    pub fn wash(&mut self, p: &Path, f: impl Fn(f32, f32) -> (Rgb, f32)) {
        let Some(m) = Mask::of(&self.pixels(p), self.w, self.h, 1.0) else { return };
        let (o, k) = (self.origin, self.k);
        self.each(&m, |px, a, x, y| {
            let (c, t) = f((x as f32 + 0.5) / k - o.0, (y as f32 + 0.5) / k - o.1);
            lay(px, c, (a as f32 * t.clamp(0.0, 1.0)) as u32);
        });
    }

    /// Thin lines along the sides of an outline with few corners. Each is laid
    /// alone: the mask of a large outline would be mostly empty.
    pub fn sides(&mut self, p: &Path, wide: f32, c: Rgb, t: f32) {
        for l in &p.0 {
            for i in 0..l.len() {
                self.wash(&Path::poly(&[l[i], l[(i + 1) % l.len()]]).stroke(wide, false), |_, _| (c, t));
            }
        }
    }

    /// Takes away everything under this shape.
    pub fn hole(&mut self, p: &Path) {
        let Some(m) = Mask::of(&self.pixels(p), self.w, self.h, 1.0) else { return };
        self.each(&m, |px, a, _, _| *px = px.map(|v| part(v, 255 - a) as u8));
    }

    /// Keeps only what is under this shape.
    pub fn keep(&mut self, p: &Path) {
        let m = Mask::of(&self.pixels(p), self.w, self.h, 1.0);
        for (row, y) in self.px.chunks_exact_mut(self.w).zip(0..) {
            for (px, x) in row.iter_mut().zip(0..) {
                match m.as_ref().map_or(0, |m| m.get(x - m.x, y - m.y)) {
                    255 => {}
                    a => *px = px.map(|v| part(v, a) as u8),
                }
            }
        }
    }

    /// Fibres: paper is never quite even.
    pub fn grain(&mut self, strong: f32) {
        // one pattern for all, so it is made once
        let mut dice = Dice::new(4);
        let tile: Vec<i32> = (0..128 * 128).map(|_| ((dice.roll() + dice.roll() - 1.0) * strong * 256.0) as i32).collect();
        let grit = (self.k.round() as usize).max(1);
        let places: Vec<(usize, usize)> = (0..self.w).map(|x| (x / grit & 127, (x / grit / 3 + 57) & 127)).collect();
        for (y, row) in self.px.chunks_exact_mut(self.w).enumerate() {
            // longer across than down
            let t = &tile[(y / grit % 128) * 128..][..128];
            for (px, (a, b)) in row.iter_mut().zip(&places) {
                if px[3] == 0 {
                    continue;
                }
                let n = t[a & 127] + t[b & 127];
                let most = px[3] as i32;
                for c in &mut px[..3] {
                    *c = (*c as i32 + ((*c as i32 * n) >> 8)).clamp(0, most) as u8;
                }
            }
        }
    }

    /// Without colour and paler: something that is not there yet.
    pub fn pale(&mut self) {
        for px in &mut self.px {
            let a = px[3] as f32;
            let g = px[0] as f32 * 0.3 + px[1] as f32 * 0.59 + px[2] as f32 * 0.11;
            let g = (g * 0.5 + a * 0.40).min(a);
            *px = [(g * 1.01).min(a) as u8, g as u8, (g * 0.97) as u8, px[3]];
        }
    }

    pub fn put(&mut self, s: &Sheet, x: i32, y: i32) {
        for sy in 0..s.h as i32 {
            let ty = y + sy;
            if ty < 0 || ty >= self.h as i32 {
                continue;
            }
            for sx in (-x).max(0)..(s.w as i32).min(self.w as i32 - x) {
                let c = s.px[sy as usize * s.w + sx as usize];
                let to = &mut self.px[ty as usize * self.w + (x + sx) as usize];
                let rest = 255 - c[3] as u32;
                for i in 0..4 {
                    to[i] = (c[i] as u32 + part(to[i], rest)).min(255) as u8;
                }
            }
        }
    }

    /// Paints every pixel: for pictures that are computed.
    pub fn pixels_mut(&mut self) -> &mut [[u8; 4]] {
        &mut self.px
    }

    /// A part of it, in units.
    pub fn part(&self, x: f32, y: f32, w: f32, h: f32) -> Sheet {
        let (k, o) = (self.k, self.origin);
        let mut s = Sheet::new(w, h, k);
        let (x0, y0) = (((x + o.0) * k).round() as i32, ((y + o.1) * k).round() as i32);
        s.put(self, -x0, -y0);
        s
    }

    pub fn image(&self) -> Image {
        let mut rgba = vec![0u8; self.px.len() * 4];
        for (out, p) in rgba.chunks_exact_mut(4).zip(&self.px) {
            out.copy_from_slice(&match p[3] {
                255 | 0 => *p,
                a => {
                    let up = |v: u8| ((v as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8;
                    [up(p[0]), up(p[1]), up(p[2]), a]
                }
            });
        }
        Image { w: self.w as u32, h: self.h as u32, rgba }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn areas_are_right() {
        let covered = |p: &Path| {
            let m = Mask::of(p, 100, 100, 1.0).unwrap();
            m.a.iter().map(|a| *a as f32 / 255.0).sum::<f32>()
        };
        assert!((covered(&Path::rect(10.5, 20.25, 30.0, 10.0)) - 300.0).abs() < 1.5);
        // a disc is made of lines: compare with what these enclose
        let disc = Path::disc(50.0, 50.0, 20.0);
        let l = &disc.0[0];
        let area = (0..l.len()).map(|i| (l[i], l[(i + 1) % l.len()])).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum::<f32>() / 2.0;
        assert!((area - 1256.6).abs() < 8.0 && (covered(&disc) - area).abs() < 1.5, "{area}");
        // half of it is outside
        assert!((covered(&Path::rect(-20.0, 40.0, 40.0, 10.0)) - 210.0).abs() < 12.0);
        let line = Path(vec![vec![(10.0, 10.0), (60.0, 60.0)]]).stroke(4.0, false);
        assert!((covered(&line) - 282.8).abs() < 4.0);
    }

    #[test]
    fn nonsense_is_refused() {
        for s in ["L1 2", "M", "M1", "M1 2X3 4", "M1 2C3 4", "M1 2LNaN 3", "ä"] {
            assert!(Path::read(s).is_none(), "{s}");
        }
        assert_eq!(Path::read("M0 0L4 0L4 4Z").unwrap().0[0].len(), 3);
    }

    #[test]
    fn a_shadow_is_dark_and_soft() {
        let mut s = Sheet::new(100.0, 100.0, 1.0);
        s.cut(&Path::rect(30.0, 30.0, 40.0, 40.0), [255, 255, 255], 3);
        let i = s.image();
        let at = |x: usize, y: usize| &i.rgba[(y * 100 + x) * 4..][..4];
        assert_eq!(at(50, 50), [255, 255, 255, 255]);
        assert!(at(50, 74)[3] > 60 && at(50, 74)[0] < 40, "{:?}", at(50, 74));
        assert_eq!(at(5, 5)[3], 0);
    }
}
