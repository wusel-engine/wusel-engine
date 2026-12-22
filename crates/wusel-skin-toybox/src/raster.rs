//! Shapes as pixels: paths in the notation of SVG, filled or drawn as lines
//! with round ends, smooth at their edges.
//!
//! A drawing may have parts in "the player's colour". They are kept apart, so
//! that one drawing gives two pictures: the player's parts in white and grey,
//! to be tinted, and everything else, to be laid over it.

use wusel_input::draw::Image;

pub type Point = (f32, f32);

/// Moves, turns and scales: x' = a x + c y + e, y' = b x + d y + f.
#[derive(Clone, Copy, Debug)]
pub struct Turn {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub e: f32,
    pub f: f32,
}

impl Turn {
    pub const NONE: Turn = Turn { a: 1.0, b: 0.0, c: 0.0, d: 1.0, e: 0.0, f: 0.0 };

    pub fn scale(x: f32, y: f32) -> Turn {
        Turn { a: x, d: y, ..Turn::NONE }
    }

    /// This one happens before what is there already.
    pub fn then(self, i: Turn) -> Turn {
        Turn {
            a: self.a * i.a + self.c * i.b,
            b: self.b * i.a + self.d * i.b,
            c: self.a * i.c + self.c * i.d,
            d: self.b * i.c + self.d * i.d,
            e: self.a * i.e + self.c * i.f + self.e,
            f: self.b * i.e + self.d * i.f + self.f,
        }
    }

    pub fn moved(self, x: f32, y: f32) -> Turn {
        self.then(Turn { e: x, f: y, ..Turn::NONE })
    }

    /// In degrees, clockwise on the screen, around a point.
    pub fn turned(self, degrees: f32, (x, y): Point) -> Turn {
        let (s, c) = degrees.to_radians().sin_cos();
        self.moved(x, y).then(Turn { a: c, b: s, c: -s, d: c, e: 0.0, f: 0.0 }).moved(-x, -y)
    }

    pub fn at(&self, p: Point) -> Point {
        (self.a * p.0 + self.c * p.1 + self.e, self.b * p.0 + self.d * p.1 + self.f)
    }

    /// How much larger things get.
    pub fn size(&self) -> f32 {
        (self.a * self.d - self.b * self.c).abs().sqrt()
    }
}

/// Lines from point to point; curves are cut into short ones.
#[derive(Clone, Debug, Default)]
pub struct Path {
    pub lines: Vec<Vec<Point>>,
}

/// Collects a path, already turned.
pub struct Pen {
    turn: Turn,
    path: Path,
    at: Point,
    start: Point,
}

impl Pen {
    pub fn new(turn: Turn) -> Pen {
        Pen { turn, path: Path::default(), at: (0.0, 0.0), start: (0.0, 0.0) }
    }

    pub fn start(&mut self, p: Point) {
        self.path.lines.push(vec![self.turn.at(p)]);
        (self.at, self.start) = (p, p);
    }

    pub fn line(&mut self, p: Point) {
        if self.path.lines.is_empty() {
            self.start(self.at);
        }
        let q = self.turn.at(p);
        if let Some(l) = self.path.lines.last_mut() {
            l.push(q);
        }
        self.at = p;
    }

    pub fn cubic(&mut self, b: Point, c: Point, d: Point) {
        let a = self.at;
        let far = |p: Point, q: Point| (p.0 - q.0).hypot(p.1 - q.1);
        // as many pieces as nobody can see
        let long = (far(a, b) + far(b, c) + far(c, d)) * self.turn.size();
        let n = ((long.sqrt() * 0.9).ceil() as usize).clamp(3, 40);
        for i in 1..=n {
            let t = i as f32 / n as f32;
            let u = 1.0 - t;
            let (p, q, r, s) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            self.line((p * a.0 + q * b.0 + r * c.0 + s * d.0, p * a.1 + q * b.1 + r * c.1 + s * d.1));
        }
        self.at = d;
    }

    pub fn quad(&mut self, b: Point, c: Point) {
        let a = self.at;
        let mid = |p: Point, q: Point| (p.0 + (q.0 - p.0) * 2.0 / 3.0, p.1 + (q.1 - p.1) * 2.0 / 3.0);
        self.cubic(mid(a, b), mid(c, b), c);
    }

    pub fn close(&mut self) {
        let s = self.start;
        self.line(s);
    }

    /// Part of a circle to `p`, the way SVG describes it.
    fn arc(&mut self, r: f32, large: bool, sweep: bool, p: Point) {
        let a = self.at;
        let (hx, hy) = ((a.0 - p.0) / 2.0, (a.1 - p.1) / 2.0);
        let half = hx.hypot(hy).max(1e-6);
        let r = r.max(half);
        let k = (r * r - half * half).max(0.0).sqrt() / half * if large == sweep { -1.0 } else { 1.0 };
        let (cx, cy) = ((a.0 + p.0) / 2.0 + k * hy, (a.1 + p.1) / 2.0 - k * hx);
        let from = (a.1 - cy).atan2(a.0 - cx);
        let mut way = (p.1 - cy).atan2(p.0 - cx) - from;
        let turn = std::f32::consts::TAU;
        if sweep && way < 0.0 {
            way += turn;
        } else if !sweep && way > 0.0 {
            way -= turn;
        }
        let n = ((way.abs() * (r * self.turn.size()).sqrt() * 1.6).ceil() as usize).clamp(4, 64);
        for i in 1..n {
            let (s, c) = (from + way * i as f32 / n as f32).sin_cos();
            self.line((cx + r * c, cy + r * s));
        }
        self.line(p);
    }

    pub fn done(self) -> Path {
        self.path
    }
}

/// The notation of SVG, without smooth curves (`S`, `T`). What is not
/// understood ends the path: all paths are part of this crate, and a test
/// reads them.
pub fn path(d: &str, turn: Turn) -> Path {
    let mut pen = Pen::new(turn);
    let b = d.as_bytes();
    let mut i = 0;
    let mut cmd = b' ';
    let num = |i: &mut usize| -> Option<f32> {
        while *i < b.len() && (b[*i] == b' ' || b[*i] == b',') {
            *i += 1;
        }
        let from = *i;
        let mut dot = false;
        while *i < b.len() && (b[*i].is_ascii_digit() || (b[*i] == b'-' && *i == from) || (b[*i] == b'.' && !dot)) {
            dot |= b[*i] == b'.';
            *i += 1;
        }
        d[from..*i].parse().ok()
    };
    loop {
        while i < b.len() && (b[i] == b' ' || b[i] == b',') {
            i += 1;
        }
        if i >= b.len() {
            break;
        }
        if b[i].is_ascii_alphabetic() {
            cmd = b[i];
            i += 1;
            if cmd | 32 == b'z' {
                pen.close();
                continue;
            }
        }
        let small = cmd.is_ascii_lowercase();
        let (ox, oy) = if small { pen.at } else { (0.0, 0.0) };
        let two = |i: &mut usize| -> Option<Point> { Some((num(i)? + ox, num(i)? + oy)) };
        let ok = match cmd | 32 {
            b'm' => two(&mut i).map(|p| {
                pen.start(p);
                // more points after a move are lines
                cmd = if small { b'l' } else { b'L' };
            }),
            b'l' => two(&mut i).map(|p| pen.line(p)),
            b'h' => num(&mut i).map(|x| pen.line((x + ox, pen.at.1))),
            b'v' => num(&mut i).map(|y| pen.line((pen.at.0, y + oy))),
            b'c' => (|| Some((two(&mut i)?, two(&mut i)?, two(&mut i)?)))().map(|p| pen.cubic(p.0, p.1, p.2)),
            b'q' => (|| Some((two(&mut i)?, two(&mut i)?)))().map(|p| pen.quad(p.0, p.1)),
            b'a' => (|| {
                let (r, _, _) = (num(&mut i)?, num(&mut i)?, num(&mut i)?);
                let (large, sweep) = (num(&mut i)? != 0.0, num(&mut i)? != 0.0);
                Some((r, large, sweep, (num(&mut i)? + ox, num(&mut i)? + oy)))
            })()
            .map(|p| pen.arc(p.0, p.1, p.2, p.3)),
            _ => None,
        };
        if ok.is_none() {
            debug_assert!(false, "path: {d} at {i}");
            break;
        }
    }
    pen.done()
}

pub fn ellipse(x: f32, y: f32, rx: f32, ry: f32, turn: Turn) -> Path {
    let mut p = Pen::new(turn);
    let k = 0.5523;
    p.start((x + rx, y));
    p.cubic((x + rx, y + ry * k), (x + rx * k, y + ry), (x, y + ry));
    p.cubic((x - rx * k, y + ry), (x - rx, y + ry * k), (x - rx, y));
    p.cubic((x - rx, y - ry * k), (x - rx * k, y - ry), (x, y - ry));
    p.cubic((x + rx * k, y - ry), (x + rx, y - ry * k), (x + rx, y));
    p.done()
}

/// A box with round corners: at the top `r`, at the bottom `low`.
pub fn boxed(x: f32, y: f32, w: f32, h: f32, r: f32, low: f32, turn: Turn) -> Path {
    let mut p = Pen::new(turn);
    let most = w.min(h) / 2.0;
    let (r, low) = (r.min(w / 2.0).min(h - low.min(most)), low.min(most));
    let k = 0.4477;
    p.start((x + r, y));
    p.line((x + w - r, y));
    p.cubic((x + w - r * k, y), (x + w, y + r * k), (x + w, y + r));
    p.line((x + w, y + h - low));
    p.cubic((x + w, y + h - low * k), (x + w - low * k, y + h), (x + w - low, y + h));
    p.line((x + low, y + h));
    p.cubic((x + low * k, y + h), (x, y + h - low * k), (x, y + h - low));
    p.line((x, y + r));
    p.cubic((x, y + r * k), (x + r * k, y), (x + r, y));
    p.done()
}

/// What something is painted with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ink {
    /// `0xrrggbb`
    Is(u32),
    /// The same with 0 to 1 of it.
    Thin(u32, f32),
    /// The player's colour, and how light.
    Own(f32),
}

/// How much of each pixel in a rectangle is covered.
#[derive(Clone, Debug, Default)]
pub struct Cover {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    a: Vec<f32>,
}

impl Cover {
    /// What both cover.
    pub fn within(mut self, o: &Cover) -> Cover {
        for y in 0..self.h {
            for x in 0..self.w {
                let (gx, gy) = (x + self.x, y + self.y);
                let there = gx >= o.x && gy >= o.y && gx < o.x + o.w && gy < o.y + o.h;
                self.a[y * self.w + x] *= if there { o.a[(gy - o.y) * o.w + gx - o.x] } else { 0.0 };
            }
        }
        self
    }
}

pub struct Canvas {
    pub w: usize,
    pub h: usize,
    /// Red, green, blue as far as they are covered; the player's colour: how
    /// much, and that times how light; everything together.
    px: Vec<[f32; 6]>,
}

/// Lines of samples in a line of pixels.
const FINE: usize = 5;

impl Canvas {
    pub fn new(w: usize, h: usize) -> Canvas {
        Canvas { w, h, px: vec![[0.0; 6]; w * h] }
    }

    fn room(&self, p: &Path, more: f32) -> Cover {
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for (x, y) in p.lines.iter().flatten() {
            (x0, y0, x1, y1) = (x0.min(*x), y0.min(*y), x1.max(*x), y1.max(*y));
        }
        let cut = |v: f32, most: usize| v.clamp(0.0, most as f32) as usize;
        let (x, y) = (cut((x0 - more).floor(), self.w), cut((y0 - more).floor(), self.h));
        let (r, b) = (cut((x1 + more).ceil(), self.w), cut((y1 + more).ceil(), self.h));
        let (w, h) = (r.saturating_sub(x), b.saturating_sub(y));
        Cover { x, y, w, h, a: vec![0.0; w * h] }
    }

    /// The inside of a path. `holes`: a part inside another one is a hole.
    pub fn inside(&self, p: &Path, holes: bool) -> Cover {
        let mut c = self.room(p, 0.0);
        if c.a.is_empty() {
            return c;
        }
        let fine = FINE as f32;
        let mut cuts: Vec<(u32, f32, i32)> = Vec::new();
        for l in &p.lines {
            for i in 0..l.len() {
                let (a, b) = (l[i], l[(i + 1) % l.len()]);
                let (from, to, way) = if a.1 < b.1 { (a, b, 1) } else { (b, a, -1) };
                let first = ((from.1 - c.y as f32) * fine - 0.5).ceil().max(0.0) as u32;
                let last = (((to.1 - c.y as f32) * fine - 0.5).ceil().max(0.0) as u32).min((c.h * FINE) as u32);
                if first >= last {
                    continue;
                }
                let slope = (to.0 - from.0) / (to.1 - from.1);
                for row in first..last {
                    let y = (row as f32 + 0.5) / fine + c.y as f32;
                    cuts.push((row, from.0 + (y - from.1) * slope - c.x as f32, way));
                }
            }
        }
        cuts.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let (mut row, mut n) = (u32::MAX, 0);
        for i in 0..cuts.len() {
            if cuts[i].0 != row {
                (row, n) = (cuts[i].0, 0);
            }
            n += cuts[i].2;
            let full = if holes { n & 1 != 0 } else { n != 0 };
            let Some(next) = cuts.get(i + 1).filter(|c| full && c.0 == row) else { continue };
            let (x0, x1) = (cuts[i].1.clamp(0.0, c.w as f32), next.1.clamp(0.0, c.w as f32));
            if x1 <= x0 {
                continue;
            }
            let line = &mut c.a[row as usize / FINE * c.w..][..c.w];
            let (i0, i1) = (x0 as usize, (x1 as usize).min(c.w - 1));
            if i0 >= i1 {
                line[i1.min(i0)] += (x1 - x0) / fine;
            } else {
                line[i0] += (i0 as f32 + 1.0 - x0) / fine;
                line[i0 + 1..i1].iter_mut().for_each(|v| *v += 1.0 / fine);
                line[i1] += (x1 - i1 as f32) / fine;
            }
        }
        c.a.iter_mut().for_each(|v| *v = v.min(1.0));
        c
    }

    /// Everything nearer to the path than half of `wide`, in pixels.
    pub fn along(&self, p: &Path, wide: f32) -> Cover {
        let r = wide / 2.0;
        let mut c = self.room(p, r + 1.0);
        for l in &p.lines {
            for i in 0..l.len().max(2) - 1 {
                let (a, b) = (l[i], l[(i + 1).min(l.len() - 1)]);
                let (vx, vy) = (b.0 - a.0, b.1 - a.1);
                let long = (vx * vx + vy * vy).max(1e-9);
                let from = |v: f32, o: usize| (v - r - 1.0 - o as f32).floor().max(0.0) as usize;
                let to = |v: f32, o: usize, most: usize| ((v + r + 1.0 - o as f32).ceil().max(0.0) as usize).min(most);
                let (x0, x1) = (from(a.0.min(b.0), c.x), to(a.0.max(b.0), c.x, c.w));
                let (y0, y1) = (from(a.1.min(b.1), c.y), to(a.1.max(b.1), c.y, c.h));
                for y in y0..y1 {
                    let py = (y + c.y) as f32 + 0.5 - a.1;
                    let line = &mut c.a[y * c.w..][..c.w];
                    for (x, v) in line.iter_mut().enumerate().take(x1).skip(x0) {
                        let px = (x + c.x) as f32 + 0.5 - a.0;
                        let t = ((px * vx + py * vy) / long).clamp(0.0, 1.0);
                        let (dx, dy) = (px - t * vx, py - t * vy);
                        let far = dx * dx + dy * dy;
                        // most of the box is not on the line at all
                        if far < (r + 0.5) * (r + 0.5) {
                            *v = v.max((r + 0.5 - far.sqrt()).min(1.0));
                        }
                    }
                }
            }
        }
        c
    }

    pub fn paint(&mut self, c: &Cover, ink: Ink) {
        let (rgb, own, all) = match ink {
            Ink::Is(c) => (c, None, 1.0),
            Ink::Thin(c, a) => (c, None, a),
            Ink::Own(l) => (0, Some(l), 1.0),
        };
        let part = |n: u32| (rgb >> n & 255) as f32 / 255.0;
        let new = match own {
            Some(l) => [0.0, 0.0, 0.0, 1.0, l, 1.0],
            None => [part(16), part(8), part(0), 0.0, 0.0, 1.0],
        };
        for y in 0..c.h {
            let to = &mut self.px[(y + c.y) * self.w + c.x..][..c.w];
            for (p, a) in to.iter_mut().zip(&c.a[y * c.w..]) {
                let a = a * all;
                if a > 0.0 {
                    for (p, n) in p.iter_mut().zip(new) {
                        *p = *p * (1.0 - a) + n * a;
                    }
                }
            }
        }
    }

    pub fn fill(&mut self, p: &Path, ink: Ink) {
        let c = self.inside(p, false);
        self.paint(&c, ink);
    }

    pub fn stroke(&mut self, p: &Path, wide: f32, ink: Ink) {
        let c = self.along(p, wide);
        self.paint(&c, ink);
    }

    /// Take away what is there.
    pub fn erase(&mut self, c: &Cover) {
        for y in 0..c.h {
            let to = &mut self.px[(y + c.y) * self.w + c.x..][..c.w];
            for (p, a) in to.iter_mut().zip(&c.a[y * c.w..]) {
                p.iter_mut().for_each(|v| *v *= 1.0 - a);
            }
        }
    }

    /// Everything in its own colours; the player's in this one.
    pub fn image(&self, own: u32) -> Image {
        let c = [16, 8, 0].map(|n| (own >> n & 255) as f32 / 255.0);
        self.pixels(|p| {
            let a = p[5].max(1e-6);
            [(p[0] + p[4] * c[0]) / a, (p[1] + p[4] * c[1]) / a, (p[2] + p[4] * c[2]) / a, p[5]]
        })
    }

    /// What the player's colour is multiplied with, and what is laid over it.
    pub fn images(&self) -> (Image, Image) {
        let over = |p: &[f32; 6]| (p[5] - p[3]).max(0.0);
        let own = self.pixels(|p| {
            let light = if p[3] > 0.0 { p[4] / p[3] } else { 1.0 };
            [light, light, light, p[3] / (1.0 - over(p)).max(1e-6)]
        });
        let rest = self.pixels(|p| {
            let a = over(p).max(1e-6);
            [p[0] / a, p[1] / a, p[2] / a, over(p)]
        });
        (own, rest)
    }

    fn pixels(&self, f: impl Fn(&[f32; 6]) -> [f32; 4]) -> Image {
        let mut rgba = Vec::with_capacity(self.px.len() * 4);
        for p in &self.px {
            rgba.extend(f(p).map(|v| (v * 255.0 + 0.5).clamp(0.0, 255.0) as u8));
        }
        Image { w: self.w as u32, h: self.h as u32, rgba }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(c: &Cover) -> f32 {
        c.a.iter().sum()
    }

    #[test]
    fn areas_are_right() {
        let c = Canvas::new(100, 100);
        let square = path("M10.5 10H30.5V40H10.5Z", Turn::NONE);
        assert!((all(&c.inside(&square, false)) - 600.0).abs() < 1.0);
        // round things have corners a fifth of a pixel deep
        let disc = ellipse(50.0, 50.0, 30.0, 30.0, Turn::NONE);
        assert!((all(&c.inside(&disc, false)) - 2827.0).abs() < 30.0);
        // the same circle as an arc, and with a hole
        let arc = path("M50 20a30 30 0 1 0 .01 0ZM50 40a10 10 0 1 0 .01 0Z", Turn::NONE);
        assert!((all(&c.inside(&arc, false)) - 2827.0).abs() < 30.0);
        assert!((all(&c.inside(&arc, true)) - 2513.0).abs() < 30.0);
        let line = path("M20 50h40", Turn::NONE);
        assert!((all(&c.along(&line, 10.0)) - 478.5).abs() < 5.0);
        // outside of the picture nothing happens
        let far = path("M-50 -50L300 -20L-20 300Z", Turn::NONE);
        assert!(all(&c.inside(&far, false)) <= 10000.0);
    }

    #[test]
    fn two_pictures_make_the_whole() {
        let mut c = Canvas::new(40, 40);
        c.fill(&ellipse(20.0, 20.0, 15.0, 15.0, Turn::NONE), Ink::Is(0x203040));
        c.fill(&ellipse(20.0, 22.0, 9.3, 9.3, Turn::NONE), Ink::Own(1.0));
        c.fill(&path("M20 10L30 34L12 30Z", Turn::NONE), Ink::Thin(0xffffff, 0.4));
        let whole = c.image(0xd04020);
        let (own, rest) = c.images();
        let tint = [0xd0 as f32, 0x40 as f32, 0x20 as f32];
        for (w, (o, r)) in whole.rgba.chunks(4).zip(own.rgba.chunks(4).zip(rest.rgba.chunks(4))) {
            let (oa, ra) = (o[3] as f32 / 255.0, r[3] as f32 / 255.0);
            let a = ra + oa * (1.0 - ra);
            assert!((a * 255.0 - w[3] as f32).abs() < 2.0);
            for i in 0..3 {
                let v = r[i] as f32 * ra + o[i] as f32 / 255.0 * tint[i] * oa * (1.0 - ra);
                assert!((v - w[i] as f32 * w[3] as f32 / 255.0).abs() < 3.0, "{w:?} {o:?} {r:?}");
            }
        }
    }

    #[test]
    fn turns_follow_each_other() {
        let t = Turn::NONE.moved(10.0, 0.0).turned(90.0, (5.0, 5.0));
        let p = t.at((5.0, 0.0));
        assert!((p.0 - 20.0).abs() < 1e-4 && (p.1 - 5.0).abs() < 1e-4, "{p:?}");
    }
}
