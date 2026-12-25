//! Painting without a graphics card: the interface becomes a list of
//! [`Draw`] commands, which [`crate::gpu`] or the engine puts on the screen.

use crate::{
    game::Color,
    geom::{Rect, rect},
    look::{Font, Look, Pic, Size},
};
use std::sync::Arc;
use wusel_formats_s3::picture::Picture;

pub const WHITE: Color = [231, 231, 231];
pub const GREY: Color = [130, 134, 140];
pub const YELLOW: Color = [255, 224, 96];
/// The blue of the bars.
pub const CYAN: Color = [0, 199, 199];
pub const GOLD: Color = [206, 170, 24];
pub const RED: Color = [255, 0, 0];

/// One step of painting a frame, in the interface's own pixels.
#[derive(Debug, Clone)]
pub enum Draw {
    /// A part of a picture (x, y, width, height in its pixels) stretched to
    /// `to`. `tint` is multiplied.
    Quad { pic: Pic, part: Rect, to: Rect, tint: [u8; 4] },
    /// A letter: `x` is where it begins, `base` where it stands. Drawn in
    /// the pixels of the screen, it stays sharp when enlarged.
    Letter { font: Font, size: Size, letter: char, x: i32, base: i32, color: Color },
    /// A picture made for this frame: the small map.
    Picture { image: Arc<Picture>, to: Rect },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

pub struct Painter<'a> {
    pub look: &'a Look,
    /// Size of the letters.
    pub size: Size,
    pub out: Vec<Draw>,
    clip: Vec<Rect>,
}

impl<'a> Painter<'a> {
    pub fn new(look: &'a Look, size: Size) -> Self {
        Self { look, size, out: Vec::new(), clip: Vec::new() }
    }

    /// Until [`Self::unclip`], only what lies in `area` is painted. Letters are
    /// painted whole or not at all.
    pub fn clip(&mut self, area: Rect) {
        let area = self.clip.last().map_or(area, |c| c.cut(area));
        self.clip.push(area);
    }

    pub fn unclip(&mut self) {
        self.clip.pop();
    }

    fn part(&mut self, pic: Pic, part: Rect, x: i32, y: i32, tint: [u8; 4]) {
        let mut to = rect(x, y, part.w, part.h);
        let mut part = part;
        if let Some(c) = self.clip.last() {
            let cut = to.cut(*c);
            part = rect(part.x + cut.x - to.x, part.y + cut.y - to.y, cut.w, cut.h);
            to = cut;
        }
        if !to.is_empty() {
            self.out.push(Draw::Quad { pic, part, to, tint });
        }
    }

    pub fn fill(&mut self, area: Rect, color: [u8; 4]) {
        let to = self.clip.last().map_or(area, |c| c.cut(area));
        if !to.is_empty() {
            self.out.push(Draw::Quad { pic: Pic::White, part: rect(0, 0, 1, 1), to, tint: color });
        }
    }

    /// Lines along the inside of `a`'s edges.
    pub fn frame(&mut self, a: Rect, width: i32, [r, g, b]: Color) {
        let c = [r, g, b, 255];
        self.fill(rect(a.x, a.y, a.w, width), c);
        self.fill(rect(a.x, a.bottom() - width, a.w, width), c);
        self.fill(rect(a.x, a.y + width, width, a.h - 2 * width), c);
        self.fill(rect(a.right() - width, a.y + width, width, a.h - 2 * width), c);
    }

    /// The picture with its top left at (x, y).
    pub fn pic(&mut self, pic: Pic, x: i32, y: i32, tint: [u8; 4]) {
        let s = self.look.size(pic);
        self.part(pic, rect(0, 0, s.w, s.h), x, y, tint);
    }

    /// The mouse's pointer in `percent` of its size, with the pixel `tip` of its picture at (x, y).
    pub fn pointer(&mut self, pic: Pic, tip: (i32, i32), (x, y): (i32, i32), percent: i32) {
        let s = self.look.size(pic);
        let of = |v: i32| v * percent / 100;
        let to = rect(x - of(tip.0), y - of(tip.1), of(s.w), of(s.h));
        self.out.push(Draw::Quad { pic, part: rect(0, 0, s.w, s.h), to, tint: [255; 4] });
    }

    /// The edge of a picture around `area`, `width` pixels of it: its corners, and in between its
    /// sides repeated.
    pub fn edges(&mut self, pic: Pic, area: Rect, width: i32, tint: [u8; 4]) {
        let s = self.look.size(pic);
        // from where in the picture, to where, and how much of both
        let along = |all: i32, has: i32| {
            let room = (has - 2 * width).max(1);
            let middle = (0..(all - 2 * width).max(0)).step_by(room as usize).map(move |n| (width, width + n, room.min(all - 2 * width - n)));
            [(0, 0, width), (has - width, all - width, width)].into_iter().chain(middle).collect::<Vec<_>>()
        };
        for (py, y, h) in along(area.h, s.h) {
            for (px, x, w) in along(area.w, s.w) {
                let within = |v: i32, all: i32| v >= width && v < all - width;
                if !(within(x, area.w) && within(y, area.h)) {
                    self.part(pic, rect(px, py, w, h), area.x + x, area.y + y, tint);
                }
            }
        }
    }

    /// The picture with its anchor at (x, y).
    pub fn anchored(&mut self, pic: Pic, x: i32, y: i32) {
        let s = self.look.size(pic);
        self.part(pic, rect(0, 0, s.w, s.h), x + s.ox, y + s.oy, [255; 4]);
    }

    /// The picture in the middle of `area`.
    pub fn centered(&mut self, pic: Pic, area: Rect, tint: [u8; 4]) {
        let s = self.look.size(pic);
        let (x, y) = (area.x + (area.w - s.w).div_euclid(2), area.y + (area.h - s.h).div_euclid(2));
        self.part(pic, rect(0, 0, s.w, s.h), x, y, tint);
    }

    /// The picture in the middle of `area`, smaller if it is larger than that.
    pub fn fitted(&mut self, pic: Pic, area: Rect, tint: [u8; 4]) {
        let s = self.look.size(pic);
        if s.w <= area.w && s.h <= area.h {
            return self.centered(pic, area, tint);
        }
        let (w, h) = if s.w * area.h > s.h * area.w { (area.w, s.h * area.w / s.w.max(1)) } else { (s.w * area.h / s.h.max(1), area.h) };
        let to = rect(area.x + (area.w - w) / 2, area.y + (area.h - h) / 2, w.max(1), h.max(1));
        self.stretched(pic, to, tint);
    }

    /// The picture as large as `area`.
    pub fn stretched(&mut self, pic: Pic, area: Rect, tint: [u8; 4]) {
        let s = self.look.size(pic);
        self.out.push(Draw::Quad { pic, part: rect(0, 0, s.w, s.h), to: area, tint });
    }

    /// The picture repeated over `area`.
    pub fn tiled(&mut self, pic: Pic, area: Rect, tint: [u8; 4]) {
        let s = self.look.size(pic);
        if s.w <= 0 || s.h <= 0 {
            return;
        }
        let mut y = 0;
        while y < area.h {
            let h = s.h.min(area.h - y);
            let mut x = 0;
            while x < area.w {
                let w = s.w.min(area.w - x);
                self.part(pic, rect(0, 0, w, h), area.x + x, area.y + y, tint);
                x += w;
            }
            y += h;
        }
    }

    /// Text whose line begins, ends or is centred at `x`, with its top at `y`,
    /// with the original's black shadow.
    pub fn text(&mut self, font: Font, text: &str, x: i32, y: i32, align: Align, color: Color) {
        let width = self.look.width(font, self.size, text);
        let mut x = match align {
            Align::Left => x,
            Align::Center => x - width / 2,
            Align::Right => x - width,
        };
        let base = y + self.look.base(font, self.size);
        let line = self.look.height(font, self.size);
        for letter in text.chars() {
            let w = self.look.fonts.advance(font, self.size, letter);
            let seen = self.clip.last().is_none_or(|c| c.overlaps(rect(x, y, w, line)));
            if seen && !letter.is_whitespace() {
                let size = self.size;
                self.out.push(Draw::Letter { font, size, letter, x: x + 1, base: base + 1, color: [0; 3] });
                self.out.push(Draw::Letter { font, size, letter, x, base, color });
            }
            x += w;
        }
    }

    /// A line, for diagrams.
    pub fn line(&mut self, from: (i32, i32), to: (i32, i32), [r, g, b]: Color) {
        let color = [r, g, b, 255];
        let (from, to) = if from.0 <= to.0 { (from, to) } else { (to, from) };
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        if dx == 0 {
            self.fill(rect(from.0, from.1.min(to.1), 1, dy.abs() + 1), color);
            return;
        }
        let at = |x: i32| from.1 + (dy * x).div_euclid(dx);
        let mut x = 0;
        while x < dx {
            let (top, end) = (at(x).min(at(x + 1)), at(x).max(at(x + 1)));
            // Level pieces become one rectangle.
            let mut run = 1;
            while x + run < dx && at(x + run) == at(x) && at(x + run + 1) == at(x + 1) {
                run += 1;
            }
            self.fill(rect(from.0 + x, top, run, end - top + 1), color);
            x += run;
        }
    }

    pub fn picture(&mut self, image: Arc<Picture>, to: Rect) {
        self.out.push(Draw::Picture { image, to });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn covered(out: &[Draw]) -> i32 {
        let area = |d: &Draw| match d {
            Draw::Quad { to, .. } => to.w * to.h,
            _ => 0,
        };
        out.iter().map(area).sum()
    }

    #[test]
    fn tiles_and_clips() {
        let look = Look::plain();
        let mut p = Painter::new(&look, Size::Medium);
        p.tiled(Pic::Cloth, rect(3, 4, 777, 550), [255; 4]);
        assert_eq!(covered(&p.out), 777 * 550);
        p.out.clear();
        p.clip(rect(0, 0, 10, 10));
        p.clip(rect(5, 5, 50, 50));
        p.fill(rect(-5, -5, 100, 100), [255; 4]);
        p.unclip();
        p.frame(rect(0, 0, 10, 10), 1, WHITE);
        assert_eq!(covered(&p.out), 25 + 36);
    }

    #[test]
    fn edges() {
        let look = Look::plain();
        let mut p = Painter::new(&look, Size::Medium);
        // (24 x 24)
        for (w, h) in [(10, 10), (24, 24), (50, 33)] {
            p.out.clear();
            p.edges(Pic::File(wusel_formats_s3::contents::PictureRef::gui(3, 335)), rect(7, 9, w, h), 5, [255; 4]);
            assert_eq!(covered(&p.out), w * h - (w - 10) * (h - 10));
        }
    }

    #[test]
    fn lines() {
        let look = Look::plain();
        for to in [(30, 5), (30, -70), (0, 9), (-20, 3), (7, 0)] {
            let mut p = Painter::new(&look, Size::Small);
            p.line((0, 0), to, RED);
            assert!(!p.out.is_empty() && p.out.len() <= 31);
        }
    }
}
