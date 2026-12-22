//! Simple shapes on a small picture, with smooth edges, and letters made of
//! lines. Everything is measured in pixels; whoever wants crisp edges puts
//! them on whole ones.

/// Straight RGBA, row by row.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

pub type Point = (f32, f32);
pub type Color = [u8; 3];

#[derive(Clone, Debug)]
pub enum Shape {
    Disc { at: Point, r: f32 },
    /// Corners are rounded by `r`.
    Box { x: f32, y: f32, w: f32, h: f32, r: f32 },
    /// With round ends.
    Line { a: Point, b: Point, wide: f32 },
    /// Convex, corners in clockwise order.
    Poly(Vec<Point>),
}

impl Shape {
    /// Distance from the edge, negative inside.
    fn distance(&self, x: f32, y: f32) -> f32 {
        match self {
            Shape::Disc { at, r } => (x - at.0).hypot(y - at.1) - r,
            Shape::Box { x: bx, y: by, w, h, r } => {
                let dx = (x - bx - w / 2.0).abs() - w / 2.0 + r;
                let dy = (y - by - h / 2.0).abs() - h / 2.0 + r;
                dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r
            }
            Shape::Line { a, b, wide } => {
                let (vx, vy) = (b.0 - a.0, b.1 - a.1);
                let len = vx * vx + vy * vy;
                let t = if len > 0.0 { (((x - a.0) * vx + (y - a.1) * vy) / len).clamp(0.0, 1.0) } else { 0.0 };
                (x - a.0 - t * vx).hypot(y - a.1 - t * vy) - wide / 2.0
            }
            Shape::Poly(p) => {
                let mut d = f32::MIN;
                for i in 0..p.len() {
                    let (a, b) = (p[i], p[(i + 1) % p.len()]);
                    let (ex, ey) = (b.0 - a.0, b.1 - a.1);
                    let l = ex.hypot(ey).max(1e-6);
                    d = d.max(((x - a.0) * -ey + (y - a.1) * ex) / -l);
                }
                d
            }
        }
    }
}

/// A picture in the making.
pub struct Canvas {
    pub w: u32,
    pub h: u32,
    /// Colour times coverage, and coverage.
    px: Vec<[f32; 4]>,
}

impl Canvas {
    pub fn new(w: u32, h: u32) -> Canvas {
        Canvas { w, h, px: vec![[0.0; 4]; (w * h) as usize] }
    }

    pub fn fill(&mut self, s: &Shape, color: Color) {
        self.paint(color, |x, y| s.distance(x, y));
    }

    /// Only the edge, `wide` pixels to the inside.
    pub fn outline(&mut self, s: &Shape, wide: f32, color: Color) {
        self.paint(color, |x, y| {
            let d = s.distance(x, y);
            d.max(-d - wide)
        });
    }

    /// With a rim of another colour around it, to stand out on any ground.
    pub fn fill_rimmed(&mut self, s: &Shape, color: Color, rim: f32, rim_color: Color) {
        self.paint(rim_color, |x, y| s.distance(x, y) - rim);
        self.fill(s, color);
    }

    /// The part of `s` that is also in `within`.
    pub fn fill_within(&mut self, s: &Shape, within: &Shape, color: Color) {
        self.paint(color, |x, y| s.distance(x, y).max(within.distance(x, y)));
    }

    fn paint(&mut self, color: Color, distance: impl Fn(f32, f32) -> f32) {
        let c = color.map(|v| v as f32 / 255.0);
        for y in 0..self.h {
            for x in 0..self.w {
                let a = (0.5 - distance(x as f32 + 0.5, y as f32 + 0.5)).clamp(0.0, 1.0);
                if a > 0.0 {
                    let p = &mut self.px[(y * self.w + x) as usize];
                    for i in 0..3 {
                        p[i] = p[i] * (1.0 - a) + c[i] * a;
                    }
                    p[3] = p[3] * (1.0 - a) + a;
                }
            }
        }
    }

    /// Make one upper corner of a box at the picture's edge rounder: clear
    /// what is outside and draw the edge anew.
    pub fn cut_corner(&mut self, left: bool, top: f32, r: f32, wide: f32, edge: Color) {
        let mx = if left { r } else { self.w as f32 - r };
        let my = top + r;
        for y in 0..self.h.min(my.ceil() as u32) {
            for x in 0..self.w {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                if py > my || (left && px > mx) || (!left && px < mx) {
                    continue;
                }
                let d = (px - mx).hypot(py - my) - r;
                let inside = (0.5 - d).clamp(0.0, 1.0);
                let rim = (0.5 - d.max(-d - wide)).clamp(0.0, 1.0) / inside.max(1e-6);
                let p = &mut self.px[(y * self.w + x) as usize];
                // the box is there already with a corner less round
                let a = p[3].max(1e-6);
                for i in 0..3 {
                    p[i] = (p[i] / a * (1.0 - rim) + edge[i] as f32 / 255.0 * rim) * inside;
                }
                p[3] = inside;
            }
        }
    }

    /// Lay a finished picture on this one.
    pub fn put(&mut self, i: &Image, x0: u32, y0: u32) {
        for y in 0..i.h.min(self.h.saturating_sub(y0)) {
            for x in 0..i.w.min(self.w.saturating_sub(x0)) {
                let s = &i.rgba[((y * i.w + x) * 4) as usize..][..4];
                let a = s[3] as f32 / 255.0;
                let p = &mut self.px[((y + y0) * self.w + x + x0) as usize];
                for c in 0..3 {
                    p[c] = p[c] * (1.0 - a) + s[c] as f32 / 255.0 * a;
                }
                p[3] = p[3] * (1.0 - a) + a;
            }
        }
    }

    pub fn image(&self) -> Image {
        let byte = |v: f32| (v * 255.0).round().clamp(0.0, 255.0) as u8;
        let mut rgba = Vec::with_capacity(self.px.len() * 4);
        for p in &self.px {
            let a = p[3].max(1e-6);
            rgba.extend([byte(p[0] / a), byte(p[1] / a), byte(p[2] / a), byte(p[3])]);
        }
        Image { w: self.w, h: self.h, rgba }
    }
}

/// Letters as lines on a grid 4 wide and 6 high: strokes are separated by
/// spaces, the points of one follow each other as pairs of digits.
const GLYPHS: &[(char, &str)] = &[
    ('A', "0602204246 0444"),
    ('B', "06003041423303 3344453606"),
    ('C', "41301001051636 3645"),
    ('D', "00204244260600"),
    ('E', "40000646 0333"),
    ('F', "400006 0333"),
    ('G', "4130100105163645 454323"),
    ('H', "0006 4046 0343"),
    ('I', "0006"),
    ('J', "3035261605"),
    ('K', "0006 4003 0346"),
    ('L', "000646"),
    ('M', "0600234046"),
    ('N', "06004640"),
    ('O', "103041453616050110"),
    ('P', "060030414233 3303"),
    ('Q', "103041453616050110 2446"),
    ('R', "060030414233 3303 2346"),
    ('S', "40100102133344453606"),
    ('T', "0040 2026"),
    ('U', "000516364540"),
    ('V', "002640"),
    ('W', "00051624364540"),
    ('X', "0046 4006"),
    ('Y', "0023 4023 2326"),
    ('Z', "00400646"),
    ('0', "103041453616050110 1432"),
    ('1', "112026 1636"),
    ('2', "01103041420646"),
    ('3', "00402243453616 1605"),
    ('4', "36300444"),
    ('5', "40000232434536 361605"),
    ('6', "3010010516364544331303"),
    ('7', "004016"),
    ('8', "103041423313020110 1304051636454433"),
    ('9', "1636454130100102133343"),
    ('+', "0343 2125"),
    ('-', "0343"),
    ('*', "2125 0244 4204"),
    ('/', "0640"),
    ('\\', "0046"),
    ('=', "0242 0444"),
    ('.', "0606"),
    (',', "1506"),
    (':', "0202 0505"),
    (';', "0111 0212 1506"),
    ('\'', "0002"),
    ('`', "0011"),
    ('^', "022042"),
    ('<', "300336"),
    ('>', "003306"),
    ('[', "20000626"),
    (']', "00202606"),
    ('(', "20020426"),
    (')', "00222406"),
    ('#', "1016 3036 0242 0444"),
    ('?', "01103041422324 2626"),
    ('!', "0004 0606"),
    ('_', "0646"),
    ('|', "0006"),
    ('ß', "060110304132 3243443626"),
    (' ', ""),
];

/// Letters with something above: what is under it, and dots or a stroke.
const ACCENTS: &[(char, char, &str)] = &[
    ('Ä', 'A', "1010 3030"),
    ('Ö', 'O', "1010 3030"),
    ('Ü', 'U', "1010 3030"),
    ('Å', 'A', "2020"),
    ('É', 'E', "1130"),
    ('È', 'E', "1031"),
    ('À', 'A', "1031"),
];

fn strokes(s: &str) -> Vec<Vec<(u8, u8)>> {
    let mut all = Vec::new();
    for part in s.split(' ') {
        let d: Vec<u8> = part.bytes().filter(u8::is_ascii_digit).map(|b| b - b'0').collect();
        all.push(d.chunks_exact(2).map(|p| (p[0], p[1])).collect());
    }
    all.retain(|v: &Vec<(u8, u8)>| !v.is_empty());
    all
}

fn glyph(c: char) -> Option<(Vec<Vec<(u8, u8)>>, bool)> {
    if let Some(a) = ACCENTS.iter().find(|a| a.0 == c) {
        let (mut lines, _) = glyph(a.1)?;
        lines.extend(strokes(a.2));
        return Some((lines, true));
    }
    GLYPHS.iter().find(|g| g.0 == c).map(|g| (strokes(g.1), false))
}

/// Whether these letters can write a text.
pub fn has_letters(s: &str) -> bool {
    capitals(s).all(|c| glyph(c).is_some())
}

fn capitals(s: &str) -> impl Iterator<Item = char> {
    s.chars().map(|c| if c == 'ß' { c } else { c.to_uppercase().next().unwrap_or(c) })
}

/// Capital letters of one size.
#[derive(Clone, Copy, Debug)]
pub struct Letters {
    /// Height and thickness in whole pixels.
    pub h: u32,
    pub thick: u32,
}

impl Letters {
    pub fn new(h: u32) -> Letters {
        Letters { h, thick: ((h as f32 * 0.17).round() as u32).max(1) }
    }

    /// Of one step on the grid.
    fn step(&self) -> f32 {
        (self.h.saturating_sub(self.thick)) as f32 / 6.0
    }

    fn wide(&self, c: char) -> u32 {
        let most = glyph(c).map_or(4, |g| g.0.iter().flatten().map(|p| p.0).max().unwrap_or(1));
        (most as f32 * self.step() * 0.95).round() as u32 + self.thick
    }

    fn gap(&self) -> u32 {
        ((self.h as f32 / 7.0).round() as u32).max(1)
    }

    pub fn width(&self, s: &str) -> u32 {
        let n = s.chars().count() as u32;
        capitals(s).map(|c| self.wide(c)).sum::<u32>() + n.saturating_sub(1) * self.gap()
    }

    /// Write with the top left corner at `x`, `y`.
    pub fn write(&self, to: &mut Canvas, s: &str, mut x: u32, y: u32, color: Color) {
        let half = self.thick as f32 / 2.0;
        for c in capitals(s) {
            let w = self.wide(c);
            let Some((lines, accent)) = glyph(c) else { continue };
            let most = lines.iter().flatten().map(|p| p.0).max().unwrap_or(1).max(1) as f32;
            let n = lines.len();
            let marks = if accent { ACCENTS.iter().find(|a| a.0 == c).map_or(0, |a| strokes(a.2).len()) } else { 0 };
            for (i, line) in lines.into_iter().enumerate() {
                let place = |(gx, gy): (u8, u8)| {
                    // the letter under an accent is lower
                    let gy = if accent && i < n - marks { 2.0 + gy as f32 * 4.0 / 6.0 } else { gy as f32 };
                    let px = (gx as f32 / most * (w - self.thick) as f32).round();
                    let py = (gy / 6.0 * (self.h - self.thick) as f32).round();
                    (x as f32 + half + px, y as f32 + half + py)
                };
                for k in 0..line.len().max(2) - 1 {
                    let (a, b) = (place(line[k]), place(line[(k + 1).min(line.len() - 1)]));
                    to.fill(&Shape::Line { a, b, wide: self.thick as f32 }, color);
                }
            }
            x += w + self.gap();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glyphs_stay_on_their_grid() {
        for (c, s) in GLYPHS.iter().copied().chain(ACCENTS.iter().map(|a| (a.0, a.2))) {
            let digits = s.bytes().filter(u8::is_ascii_digit).count();
            assert_eq!(digits % 2, 0, "{c}");
            assert!(strokes(s).iter().flatten().all(|p| p.0 <= 4 && p.1 <= 6), "{c}");
        }
        assert!(has_letters("Strg + ß Ä 0189"));
        assert!(!has_letters("Ж"));
    }

    #[test]
    fn edges_on_whole_pixels_are_crisp() {
        let mut c = Canvas::new(6, 6);
        c.fill(&Shape::Box { x: 1.0, y: 2.0, w: 3.0, h: 2.0, r: 0.0 }, [255, 0, 0]);
        c.fill(&Shape::Poly(vec![(5.0, 0.0), (6.0, 0.0), (6.0, 1.0), (5.0, 1.0)]), [0, 255, 0]);
        let i = c.image();
        let alpha: Vec<u8> = i.rgba.chunks(4).map(|p| p[3]).collect();
        assert_eq!(alpha.iter().filter(|a| **a == 255).count(), 7);
        assert_eq!(alpha.iter().filter(|a| **a != 0).count(), 7);
    }
}
