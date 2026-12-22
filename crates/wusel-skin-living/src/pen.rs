// SPDX-License-Identifier: GPL-3.0-or-later

//! A small painter for our own drawings: filled and stroked paths with
//! smooth edges. Paths are written as in SVG, so a drawing is a few lines of
//! text and can be as large as a picture needs it.

use wusel_input::draw::Image;

pub type Rgb = [u8; 3];

/// `x' = x * a + c`, `y' = y * b + d`: sizes and mirrors are enough here.
#[derive(Clone, Copy, Debug)]
pub struct Put {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
}

impl Put {
    pub fn at(x: f32, y: f32, k: f32) -> Put {
        Put { a: k, b: k, c: x, d: y }
    }

    /// Looking the other way.
    pub fn flipped(self) -> Put {
        Put { a: -self.a, ..self }
    }

    /// This one, inside `outer`.
    pub fn within(self, outer: Put) -> Put {
        Put {
            a: self.a * outer.a,
            b: self.b * outer.b,
            c: self.c * outer.a + outer.c,
            d: self.d * outer.b + outer.d,
        }
    }

    fn of(&self, p: (f32, f32)) -> (f32, f32) {
        (p.0 * self.a + self.c, p.1 * self.b + self.d)
    }
}

/// Lines of points; closed or open does not matter for filling.
type Lines = Vec<Vec<(f32, f32)>>;

pub struct Pen {
    pub w: usize,
    pub h: usize,
    /// Colour times coverage, and coverage.
    px: Vec<[f32; 4]>,
    pub put: Put,
    clip: Option<Vec<f32>>,
    /// Kept from drawing to drawing.
    cover: Vec<f32>,
}

/// The part of a picture something is drawn on.
#[derive(Clone, Copy)]
struct Span {
    x0: usize,
    y0: usize,
    x1: usize,
    y1: usize,
}

impl Pen {
    pub fn new(w: usize, h: usize) -> Pen {
        Pen { w, h, px: vec![[0.0; 4]; w * h], put: Put::at(0.0, 0.0, 1.0), clip: None, cover: Vec::new() }
    }

    /// Every pixel from a function: straight colour 0 to 255, alpha 0 to 1.
    pub fn made(w: usize, h: usize, f: impl Fn(f32, f32) -> [f32; 4]) -> Pen {
        let mut p = Pen::new(w, h);
        p.pixels(f);
        p
    }

    /// The same, over what is there.
    pub fn pixels(&mut self, f: impl Fn(f32, f32) -> [f32; 4]) {
        for y in 0..self.h {
            for x in 0..self.w {
                let c = f(x as f32 + 0.5, y as f32 + 0.5);
                let i = y * self.w + x;
                let a = c[3].clamp(0.0, 1.0) * self.clip.as_ref().map_or(1.0, |c| c[i]);
                over(&mut self.px[i], [c[0] / 255.0, c[1] / 255.0, c[2] / 255.0], a);
            }
        }
    }

    /// Change what is there: straight colour 0 to 255 and alpha 0 to 1.
    pub fn change(&mut self, f: impl Fn(f32, f32, [f32; 4]) -> [f32; 4]) {
        for y in 0..self.h {
            for x in 0..self.w {
                let p = &mut self.px[y * self.w + x];
                let a = p[3].max(1e-6);
                let was = [p[0] / a * 255.0, p[1] / a * 255.0, p[2] / a * 255.0, p[3]];
                let c = f(x as f32 + 0.5, y as f32 + 0.5, was);
                let a = c[3].clamp(0.0, 1.0);
                *p = [c[0] / 255.0 * a, c[1] / 255.0 * a, c[2] / 255.0 * a, a];
            }
        }
    }

    pub fn fill(&mut self, d: &str, color: Rgb, alpha: f32) {
        let Some(s) = self.area(d) else { return };
        self.lay(s, color, alpha);
    }

    /// With round ends and corners; the width in the measure of the path.
    pub fn line(&mut self, d: &str, wide: f32, color: Rgb, alpha: f32) {
        let lines = self.lines(d);
        self.stroke(&lines, wide * self.put.b.abs(), color, alpha);
    }

    /// Pieces of `on` with `off` between them.
    pub fn dashes(&mut self, d: &str, wide: f32, (on, off): (f32, f32), color: Rgb, alpha: f32) {
        let k = self.put.b.abs();
        let (on, off) = (on * k, off * k);
        let mut out: Lines = Vec::new();
        for l in self.lines(d) {
            // how far along the line the next change is
            let (mut left, mut drawn) = (on, true);
            let mut now = vec![l[0]];
            for w in l.windows(2) {
                let (mut a, b) = (w[0], w[1]);
                loop {
                    let far = (b.0 - a.0).hypot(b.1 - a.1);
                    if far <= left {
                        left -= far;
                        now.push(b);
                        break;
                    }
                    let t = left / far;
                    a = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                    now.push(a);
                    if drawn {
                        out.push(std::mem::take(&mut now));
                    }
                    now = vec![a];
                    drawn = !drawn;
                    left = if drawn { on } else { off };
                }
            }
            if drawn && now.len() > 1 {
                out.push(now);
            }
        }
        self.stroke(&out, wide * k, color, alpha);
    }

    /// Filled, with an edge in another colour around it.
    pub fn inked(&mut self, d: &str, fill: Rgb, wide: f32, ink: Rgb) {
        self.fill(d, fill, 1.0);
        self.line(&format!("{d} Z"), wide, ink, 1.0);
    }

    pub fn oval(&mut self, x: f32, y: f32, rx: f32, ry: f32, color: Rgb, alpha: f32) {
        self.fill(&oval(x, y, rx, ry), color, alpha);
    }

    /// Only inside this path, on top of an outer limit.
    pub fn inside(&mut self, d: &str, f: impl FnOnce(&mut Pen)) {
        let mut mask = vec![0.0; self.w * self.h];
        if let Some(s) = self.area(d) {
            let w = s.x1 - s.x0;
            for y in s.y0..s.y1 {
                for x in s.x0..s.x1 {
                    mask[y * self.w + x] = self.cover[(y - s.y0) * w + x - s.x0];
                }
            }
        }
        if let Some(outer) = &self.clip {
            mask.iter_mut().zip(outer).for_each(|(m, o)| *m *= o);
        }
        let before = self.clip.replace(mask);
        f(self);
        self.clip = before;
    }

    /// Something drawn in another place first.
    pub fn at(&mut self, p: Put, f: impl FnOnce(&mut Pen)) {
        let before = self.put;
        self.put = p.within(before);
        f(self);
        self.put = before;
    }

    /// Another picture of the same width under this one.
    pub fn below(&mut self, mut o: Pen) {
        self.px.append(&mut o.px);
        self.h += o.h;
    }

    pub fn image(self) -> Image {
        let mut rgba = Vec::with_capacity(self.px.len() * 4);
        for p in self.px {
            let a = p[3].max(1e-6);
            rgba.extend([p[0] / a, p[1] / a, p[2] / a, p[3]].map(|v| (v * 255.0 + 0.5).clamp(0.0, 255.0) as u8));
        }
        Image { w: self.w as u32, h: self.h as u32, rgba }
    }

    /// What `cover` says, in one colour.
    fn lay(&mut self, s: Span, color: Rgb, alpha: f32) {
        let c = color.map(|v| v as f32 / 255.0);
        let w = s.x1 - s.x0;
        for y in s.y0..s.y1 {
            for x in s.x0..s.x1 {
                let i = y * self.w + x;
                let a = self.cover[(y - s.y0) * w + x - s.x0] * alpha;
                if a > 0.0 {
                    let a = a * self.clip.as_ref().map_or(1.0, |c| c[i]);
                    over(&mut self.px[i], c, a);
                }
            }
        }
    }

    fn lines(&self, d: &str) -> Lines {
        let mut all = path(d, self.put.b.abs());
        all.iter_mut().flatten().for_each(|p| *p = self.put.of(*p));
        all
    }

    /// The pixels something can touch.
    fn span(&self, l: &Lines, rim: f32) -> Option<Span> {
        let (mut lo, mut hi) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
        for p in l.iter().flatten() {
            lo = (lo.0.min(p.0), lo.1.min(p.1));
            hi = (hi.0.max(p.0), hi.1.max(p.1));
        }
        let a = |v: f32, most: usize| (v - rim).floor().clamp(0.0, most as f32) as usize;
        let b = |v: f32, most: usize| (v + rim).ceil().clamp(0.0, most as f32) as usize;
        let s = Span { x0: a(lo.0, self.w), y0: a(lo.1, self.h), x1: b(hi.0, self.w), y1: b(hi.1, self.h) };
        (s.x1 > s.x0 && s.y1 > s.y0).then_some(s)
    }

    /// How much of every pixel lies inside: the signed area under each edge,
    /// added up along the rows.
    fn area(&mut self, d: &str) -> Option<Span> {
        let lines = self.lines(d);
        let s = self.span(&lines, 1.0)?;
        let (w, h) = (s.x1 - s.x0, s.y1 - s.y0);
        // two more than there are, for what lies to the right
        let wide = w + 2;
        let mut sum = vec![0.0f32; wide * h];
        for l in &lines {
            for i in 0..l.len() {
                let (a, b) = (l[i], l[(i + 1) % l.len()]);
                let near = |p: (f32, f32)| (p.0 - s.x0 as f32, p.1 - s.y0 as f32);
                edge(&mut sum, wide, w as f32, h, near(a), near(b));
            }
        }
        self.cover.clear();
        self.cover.reserve(w * h);
        for y in 0..h {
            let mut all = 0.0;
            for x in 0..w {
                all += sum[y * wide + x];
                self.cover.push(all.abs().min(1.0));
            }
        }
        Some(s)
    }

    fn stroke(&mut self, l: &Lines, wide: f32, color: Rgb, alpha: f32) {
        let Some(s) = self.span(l, wide / 2.0 + 1.0) else { return };
        let (w, h) = (s.x1 - s.x0, s.y1 - s.y0);
        self.cover.clear();
        self.cover.resize(w * h, 0.0);
        let reach = wide / 2.0 + 1.0;
        for l in l {
            for p in l.windows(2) {
                let (a, b) = (p[0], p[1]);
                let (vx, vy) = (b.0 - a.0, b.1 - a.1);
                let len = (vx * vx + vy * vy).max(1e-9);
                let from = |v: f32, o: f32, zero: usize, n: usize| ((v.min(o) - reach).floor() - zero as f32).clamp(0.0, n as f32) as usize;
                let to = |v: f32, o: f32, zero: usize, n: usize| ((v.max(o) + reach).ceil() - zero as f32).clamp(0.0, n as f32) as usize;
                for y in from(a.1, b.1, s.y0, h)..to(a.1, b.1, s.y0, h) {
                    for x in from(a.0, b.0, s.x0, w)..to(a.0, b.0, s.x0, w) {
                        let (px, py) = ((x + s.x0) as f32 + 0.5 - a.0, (y + s.y0) as f32 + 0.5 - a.1);
                        let t = ((px * vx + py * vy) / len).clamp(0.0, 1.0);
                        let d = long(px - t * vx, py - t * vy);
                        let c = &mut self.cover[y * w + x];
                        *c = c.max((wide / 2.0 + 0.5 - d).clamp(0.0, 1.0));
                    }
                }
            }
        }
        self.lay(s, color, alpha);
    }
}

fn over(p: &mut [f32; 4], c: [f32; 3], a: f32) {
    for i in 0..3 {
        p[i] = p[i] * (1.0 - a) + c[i] * a;
    }
    p[3] = p[3] * (1.0 - a) + a;
}

/// What an edge covers in every row it crosses, to its right.
fn edge(sum: &mut [f32], wide: usize, w: f32, h: usize, a: (f32, f32), b: (f32, f32)) {
    if a.1 == b.1 {
        return;
    }
    let (sign, a, b) = if a.1 < b.1 { (1.0, a, b) } else { (-1.0, b, a) };
    let slope = (b.0 - a.0) / (b.1 - a.1);
    let mut x = if a.1 < 0.0 { a.0 - a.1 * slope } else { a.0 };
    for y in a.1.max(0.0) as usize..(b.1.ceil().max(0.0) as usize).min(h) {
        let high = (y as f32 + 1.0).min(b.1) - (y as f32).max(a.1);
        let next = x + slope * high;
        let area = sign * high;
        let (l, r) = (x.min(next).clamp(0.0, w), x.max(next).clamp(0.0, w));
        x = next;
        let first = l.floor();
        let (n, last) = (y * wide + first as usize, r.ceil() as usize);
        if last <= first as usize + 1 {
            // all of it in one pixel
            let part = (l + r) / 2.0 - first;
            sum[n] += area * (1.0 - part);
            sum[n + 1] += area * part;
            continue;
        }
        let per = area / (r - l);
        // what is covered up to every pixel's right border, then of the pixel
        let (mut before, mut last_cover) = (0.0, 0.0);
        for i in 0..last - first as usize {
            let right = first + i as f32 + 1.0 - l;
            let in_it = right.min(r - l);
            let here = per * (in_it * in_it / 2.0 + in_it * (right - in_it));
            sum[n + i] += here - before - last_cover;
            (last_cover, before) = (here - before, here);
        }
        // from here on everything is covered
        sum[n + last - first as usize] += area - last_cover;
    }
}

pub fn oval(x: f32, y: f32, rx: f32, ry: f32) -> String {
    let (kx, ky) = (rx * 0.5523, ry * 0.5523);
    let (l, r, t, b) = (x - rx, x + rx, y - ry, y + ry);
    format!(
        "M{l} {y}C{l} {} {} {t} {x} {t}S{r} {} {r} {y}S{} {b} {x} {b}S{l} {} {l} {y}Z",
        y - ky,
        x - kx,
        y - ky,
        x + kx,
        y + ky
    )
}

/// A box with round corners.
pub fn round_box(x: f32, y: f32, w: f32, h: f32, r: f32) -> String {
    let (a, b) = (w - 2.0 * r, h - 2.0 * r);
    format!("M{} {y}h{a}q{r} 0 {r} {r}v{b}q0 {r} -{r} {r}h-{a}q-{r} 0 -{r} -{r}v-{b}q0 -{r} {r} -{r}Z", x + r)
}

/// The commands M L H V C S Q Z, large and small. `k`: how large it will be,
/// for the number of pieces of a curve.
fn path(d: &str, k: f32) -> Lines {
    let mut out: Lines = Vec::new();
    let mut now: Vec<(f32, f32)> = Vec::new();
    let (mut at, mut handle) = ((0.0f32, 0.0f32), None);
    let b = d.as_bytes();
    let mut i = 0;
    let mut cmd = b'M';
    let mut n: Vec<f32> = Vec::new();
    while i < b.len() {
        if b[i].is_ascii_alphabetic() {
            cmd = b[i];
            i += 1;
            if cmd == b'Z' || cmd == b'z' {
                if let Some(first) = now.first().copied() {
                    now.push(first);
                    at = first;
                    out.push(std::mem::take(&mut now));
                    now.push(at);
                }
                continue;
            }
        }
        let need = match cmd.to_ascii_uppercase() {
            b'H' | b'V' => 1,
            b'C' => 6,
            b'S' | b'Q' => 4,
            _ => 2,
        };
        n.clear();
        while n.len() < need && i < b.len() {
            let from = i;
            while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.' || (b[i] == b'-' && i == from)) {
                i += 1;
            }
            if i > from {
                n.push(d[from..i].parse().unwrap_or(0.0));
            } else if b[i].is_ascii_alphabetic() {
                break;
            } else {
                i += 1;
            }
        }
        if n.len() < need {
            continue;
        }
        let own = cmd.is_ascii_lowercase();
        let p = |j: usize| if own { (at.0 + n[j], at.1 + n[j + 1]) } else { (n[j], n[j + 1]) };
        match cmd.to_ascii_uppercase() {
            b'M' => {
                if now.len() > 1 {
                    out.push(std::mem::take(&mut now));
                }
                at = p(0);
                now = vec![at];
                (cmd, handle) = (if own { b'l' } else { b'L' }, None);
            }
            b'L' => (at, handle) = (p(0), None),
            b'H' => (at.0, handle) = (if own { at.0 } else { 0.0 } + n[0], None),
            b'V' => (at.1, handle) = (if own { at.1 } else { 0.0 } + n[0], None),
            c => {
                let (c1, c2, to) = match c {
                    b'C' => (p(0), p(2), p(4)),
                    b'S' => (handle.map_or(at, |h: (f32, f32)| (2.0 * at.0 - h.0, 2.0 * at.1 - h.1)), p(0), p(2)),
                    _ => {
                        let (q, to) = (p(0), p(2));
                        let part = |a: (f32, f32)| (a.0 + (q.0 - a.0) * 2.0 / 3.0, a.1 + (q.1 - a.1) * 2.0 / 3.0);
                        (part(at), part(to), to)
                    }
                };
                let far = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).hypot(a.1 - b.1);
                let len = (far(at, c1) + far(c1, c2) + far(c2, to)) * k;
                let steps = (len.sqrt() * 1.3).ceil().clamp(2.0, 60.0) as usize;
                for s in 1..steps {
                    let t = s as f32 / steps as f32;
                    let u = 1.0 - t;
                    let f = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
                    let mix = |a: f32, b: f32, c: f32, d: f32| a * f[0] + b * f[1] + c * f[2] + d * f[3];
                    now.push((mix(at.0, c1.0, c2.0, to.0), mix(at.1, c1.1, c2.1, to.1)));
                }
                (at, handle) = (to, Some(c2));
            }
        }
        if !cmd.eq_ignore_ascii_case(&b'M') && now.last() != Some(&at) {
            now.push(at);
        }
    }
    if now.len() > 1 {
        out.push(now);
    }
    out
}

/// The length of a way. `hypot` is more exact, and ten times as slow.
pub fn long(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}

/// A number from 0 to 1 for a place on a grid.
pub fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = seed.wrapping_mul(0x27d4_eb2f) ^ (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    ((h ^ (h >> 15)) & 0xffff) as f32 / 65535.0
}

/// Soft hills between 0 and 1, one per unit.
pub fn noise(x: f32, y: f32, seed: u32) -> f32 {
    // `floor` is a call into the system's library on many machines
    let down = |v: f32| (v as i32 - i32::from(v < 0.0 && v as i32 as f32 != v)) as f32;
    let (ix, iy) = (down(x), down(y));
    let s = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (fx, fy) = (s(x - ix), s(y - iy));
    let c = |a, b| hash(ix as i32 + a, iy as i32 + b, seed);
    let (top, low) = (c(0, 0) + (c(1, 0) - c(0, 0)) * fx, c(0, 1) + (c(1, 1) - c(0, 1)) * fx);
    top + (low - top) * fy
}

/// The same with smaller and smaller hills on top, around 0.5.
pub fn rough(x: f32, y: f32, seed: u32, times: u32) -> f32 {
    let (mut sum, mut all, mut part, mut k) = (0.0, 0.0, 1.0, 1.0);
    for i in 0..times {
        // turned a little each time, so that the grid is not seen
        let (u, v) = (x * 0.8 - y * 0.6, x * 0.6 + y * 0.8);
        let (u, v) = if i % 2 == 0 { (x, y) } else { (u, v) };
        sum += noise(u * k, v * k, seed + i) * part;
        all += part;
        (part, k) = (part * 0.5, k * 2.07);
    }
    sum / all
}

pub fn smooth(from: f32, to: f32, v: f32) -> f32 {
    let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha(p: Pen) -> Vec<u8> {
        p.image().rgba.chunks(4).map(|p| p[3]).collect()
    }

    #[test]
    fn a_square_on_whole_pixels_is_crisp() {
        let mut p = Pen::new(8, 8);
        p.fill("M2 3H6V7H2Z", [255, 0, 0], 1.0);
        let a = alpha(p);
        assert_eq!(a.iter().filter(|a| **a == 255).count(), 16);
        assert_eq!(a.iter().filter(|a| **a != 0).count(), 16);
    }

    #[test]
    fn areas_are_right() {
        // whatever the shape, its area is the sum of what is covered
        for (d, area) in [("M1 1L9 1L9 9Z", 32.0), ("M1.5 2.25H7.75V8H1.5Z", 35.9375), ("M-4 2H20V5H-4Z", 30.0)] {
            let mut p = Pen::new(10, 10);
            p.fill(d, [255; 3], 1.0);
            let sum: f32 = p.px.iter().map(|p| p[3]).sum();
            assert!((sum - area).abs() < 0.05, "{d}: {sum}");
        }
        let mut p = Pen::new(100, 100);
        p.oval(50.0, 50.0, 40.0, 20.0, [255; 3], 1.0);
        let sum: f32 = p.px.iter().map(|p| p[3]).sum();
        assert!((sum - 2513.0).abs() < 15.0, "{sum}");
    }

    #[test]
    fn curves_and_dashes() {
        let l = path("M0 0h10v10q0 10 10 10c5 0 5 5 0 5s-5 5 0 5z M50 50l1 1", 1.0);
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].first(), l[0].last());
        let mut p = Pen::new(40, 6);
        p.dashes("M3 3H37", 2.0, (4.0, 6.0), [255; 3], 1.0);
        let a = alpha(p);
        let row = &a[3 * 40..4 * 40];
        let starts = row.windows(2).filter(|w| w[0] == 0 && w[1] > 0).count();
        assert_eq!(starts, 4, "{row:?}");
    }
}
