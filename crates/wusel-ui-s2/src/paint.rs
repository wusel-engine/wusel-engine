// Copyright (C) 2005 - 2026 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Painting without a graphics card: the interface becomes a list of
//! [`Draw`] commands, which [`crate::gpu`] or the engine puts on the screen.

use crate::{
    geom::{Rect, rect},
    look::{Font, Look, Pic, Shade},
};
use std::sync::Arc;
use wusel_formats_s2::{
    Image,
    content::io::{self, ButtonColor},
};

pub const YELLOW: [u8; 3] = [255, 255, 0];
pub const ORANGE: [u8; 3] = [255, 170, 0];
pub const RED: [u8; 3] = [255, 0, 0];
pub const GREEN: [u8; 3] = [0, 224, 0];
pub const WHITE: [u8; 3] = [255; 3];
pub const GREY: [u8; 3] = [0x81, 0x89, 0x93];
/// Writing on parchment.
pub const BROWN: [u8; 3] = [136, 96, 52];

/// One step of painting a frame, in the interface's own pixels.
#[derive(Debug, Clone)]
pub enum Draw {
    /// A part of a picture (x, y, width, height in its pixels) stretched to
    /// `to`. `tint` is multiplied; `bright` doubles the brightness first.
    Quad { pic: Pic, bright: bool, part: Rect, to: Rect, tint: [u8; 4] },
    /// A picture made for this frame: the outline map.
    Picture { image: Arc<Image>, to: Rect },
    /// The engine shows the world here: the observation window with this number.
    World { window: u32, to: Rect },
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
    pub out: Vec<Draw>,
    clip: Vec<Rect>,
}

impl<'a> Painter<'a> {
    pub fn new(look: &'a Look) -> Self {
        Self { look, out: Vec::new(), clip: Vec::new() }
    }

    /// Until [`Self::unclip`], only what lies in `area` is painted.
    pub fn clip(&mut self, area: Rect) {
        let area = self.clip.last().map_or(area, |c| c.cut(area));
        self.clip.push(area);
    }

    pub fn unclip(&mut self) {
        self.clip.pop();
    }

    /// Unscaled part of a picture with its top left at (x, y).
    pub(crate) fn part(&mut self, pic: Pic, bright: bool, part: Rect, x: i32, y: i32, tint: [u8; 4]) {
        let mut to = rect(x, y, part.w, part.h);
        let mut part = part;
        if let Some(c) = self.clip.last() {
            let cut = to.cut(*c);
            part = rect(part.x + cut.x - to.x, part.y + cut.y - to.y, cut.w, cut.h);
            to = cut;
        }
        if !to.is_empty() {
            self.out.push(Draw::Quad { pic, bright, part, to, tint });
        }
    }

    pub fn fill(&mut self, area: Rect, color: [u8; 4]) {
        let to = self.clip.last().map_or(area, |c| c.cut(area));
        if !to.is_empty() {
            let part = rect(0, 0, 1, 1);
            self.out.push(Draw::Quad { pic: Pic::White, bright: false, part, to, tint: color });
        }
    }

    /// Darkens what is there.
    pub fn shade(&mut self, area: Rect, alpha: u8) {
        self.fill(area, [0, 0, 0, alpha]);
    }

    /// The picture with its top left at (x, y).
    pub fn pic(&mut self, pic: Pic, x: i32, y: i32) {
        let s = self.look.size(pic);
        self.part(pic, false, rect(0, 0, s.w, s.h), x, y, [255; 4]);
    }

    /// The mouse's pointer in `percent` of its size, with the pixel `tip` of its picture at (x, y).
    pub fn pointer(&mut self, pic: Pic, tip: (i32, i32), (x, y): (i32, i32), percent: i32) {
        let s = self.look.size(pic);
        let of = |v: i32| v * percent / 100;
        let to = rect(x - of(tip.0), y - of(tip.1), of(s.w), of(s.h));
        self.out.push(Draw::Quad { pic, bright: false, part: rect(0, 0, s.w, s.h), to, tint: [255; 4] });
    }

    /// What was painted for itself from (0, 0) on, `k` times as large and with its corner at (x, y).
    pub fn enlarged(&mut self, own: Vec<Draw>, (x, y): (i32, i32), k: i32) {
        self.out.extend(own.into_iter().map(|mut d| {
            let (Draw::Quad { to, .. } | Draw::Picture { to, .. } | Draw::World { to, .. }) = &mut d;
            *to = rect(x + to.x * k, y + to.y * k, to.w * k, to.h * k);
            d
        }));
    }

    /// The picture with its anchor at (x, y).
    pub fn anchored(&mut self, pic: Pic, x: i32, y: i32, tint: [u8; 4]) {
        let s = self.look.size(pic);
        self.part(pic, false, rect(0, 0, s.w, s.h), x - s.ox, y - s.oy, tint);
    }

    /// The picture in the middle of `area`, cut where it is larger.
    pub fn centered(&mut self, pic: Pic, area: Rect, bright: bool, tint: [u8; 4]) {
        let s = self.look.size(pic);
        let (x, y) = (area.x + area.w / 2 - s.w / 2, area.y + area.h / 2 - s.h / 2);
        self.clip(area);
        self.part(pic, bright, rect(0, 0, s.w, s.h), x, y, tint);
        self.unclip();
    }

    /// The picture repeated over `area`, beginning `shift` pixels inside it.
    pub fn tiled(&mut self, pic: Pic, area: Rect, shift: i32, bright: bool, tint: [u8; 4]) {
        let s = self.look.size(pic);
        if s.w <= 0 || s.h <= 0 {
            return;
        }
        let mut y = 0;
        while y < area.h {
            let py = (y + shift) % s.h;
            let h = (s.h - py).min(area.h - y);
            let mut x = 0;
            while x < area.w {
                let px = (x + shift) % s.w;
                let w = (s.w - px).min(area.w - x);
                self.part(pic, bright, rect(px, py, w, h), area.x + x, area.y + y, tint);
                x += w;
            }
            y += h;
        }
    }

    /// The two pixels wide edge of a button, bar or field.
    pub fn edge(&mut self, a: Rect, color: ButtonColor, raised: bool) {
        if self.look.first.is_some() {
            // The first game has no such things; the engine's own lists and fields fit to it.
            let (light, dark) = ([0x9C, 0x6C, 0x44, 255], [0x30, 0x18, 0x08, 255]);
            let (upper, lower) = if raised { (light, dark) } else { (dark, light) };
            self.fill(rect(a.x, a.y, a.w, 1), upper);
            self.fill(rect(a.x, a.y, 1, a.h), upper);
            self.fill(rect(a.x, a.bottom() - 1, a.w, 1), lower);
            self.fill(rect(a.right() - 1, a.y, 1, a.h), lower);
            return;
        }
        let tex = Pic::io(io::button_edge(color));
        let (top, left) = (rect(a.x, a.y, a.w, 2), rect(a.x, a.y, 2, a.h));
        let (bottom, right) = (rect(a.x, a.bottom() - 2, a.w, 2), rect(a.right() - 2, a.y, 2, a.h));
        let black = [0, 0, 0, 255];
        if raised {
            self.tiled(tex, top, 0, false, [255; 4]);
            self.tiled(tex, left, 0, false, [255; 4]);
            self.fill(rect(a.x + 1, a.bottom() - 2, a.w - 1, 1), black);
            self.fill(rect(a.x, a.bottom() - 1, a.w, 1), black);
            self.fill(rect(a.right() - 2, a.y + 1, 1, a.h - 1), black);
            self.fill(rect(a.right() - 1, a.y, 1, a.h), black);
        } else {
            self.tiled(tex, bottom, 0, false, [255; 4]);
            self.tiled(tex, right, 0, false, [255; 4]);
            self.fill(rect(a.x, a.y, a.w, 1), black);
            self.fill(rect(a.x, a.y + 1, a.w - 1, 1), black);
            self.fill(rect(a.x, a.y, 1, a.h), black);
            self.fill(rect(a.x + 1, a.y, 1, a.h - 1), black);
        }
    }

    /// A raised or sunken field with the texture of a button.
    pub fn field(&mut self, a: Rect, color: ButtonColor, raised: bool, light: Light) {
        if self.look.first.is_some() {
            let color = match (raised, light) {
                (true, Light::Over) => [0x8C, 0x5C, 0x38, 255],
                (true, _) => [0x70, 0x44, 0x28, 255],
                _ => [0x18, 0x2C, 0x10, 255],
            };
            self.fill(a, color);
            self.edge(a, ButtonColor::Grey, raised);
            return;
        }
        let tex = Pic::io(io::button(color, light == Light::Over));
        let tint = if light == Light::Off { [0xBB, 0xBB, 0xBB, 255] } else { [255; 4] };
        let shift = if raised { 0 } else { 2 };
        self.tiled(tex, a.inset(2), shift, light == Light::Selected, tint);
        self.edge(a, color, raised);
    }

    /// A thin golden line around what is chosen in the first game.
    pub fn golden(&mut self, a: Rect) {
        for side in [
            rect(a.x, a.y, a.w, 1),
            rect(a.x, a.bottom() - 1, a.w, 1),
            rect(a.x, a.y, 1, a.h),
            rect(a.right() - 1, a.y, 1, a.h),
        ] {
            self.fill(side, [255, 215, 0, 255]);
        }
    }

    /// Text whose line begins, ends or is centred at `x`, with its top at `y`.
    pub fn text(&mut self, font: Font, text: &str, x: i32, y: i32, align: Align, ink: Ink) {
        let width = self.look.width(font, text);
        let mut x = match align {
            Align::Left => x,
            Align::Center => x - width / 2,
            Align::Right => x - width,
        };
        for c in text.chars() {
            let (sign, w) = self.look.letter(font, c);
            let letter = |shade| Pic::Letter { font, sign, shade };
            let size = self.look.size(letter(Shade::Plain));
            let (part, y) = (rect(0, 0, w, size.h), y - size.oy);
            if ink.edge {
                self.part(letter(Shade::Edge), false, part, x, y, [255; 4]);
            }
            let (shade, [r, g, b]) = match ink.color {
                _ if self.look.first.is_some() => (Shade::Plain, ink.color),
                YELLOW => (Shade::Gold, [255; 3]),
                BROWN => (Shade::Brown, [255; 3]),
                color => (Shade::Plain, color),
            };
            self.part(letter(shade), false, part, x, y, [r, g, b, 255]);
            x += w;
        }
    }

    /// A line two pixels thick, for diagrams.
    pub fn line(&mut self, from: (i32, i32), to: (i32, i32), color: [u8; 3]) {
        let [r, g, b] = color;
        let (from, to) = if from.0 <= to.0 { (from, to) } else { (to, from) };
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        if dx == 0 {
            let y = from.1.min(to.1);
            self.fill(rect(from.0, y, 2, dy.abs() + 2), [r, g, b, 255]);
            return;
        }
        // Runs of the same height become one rectangle.
        let at = |x: i32| from.1 + (dy * x).div_euclid(dx);
        let mut x = 0;
        while x < dx {
            let (top, end) = (at(x).min(at(x + 1)), at(x).max(at(x + 1)));
            let mut run = 1;
            while x + run < dx && at(x + run) == at(x) && at(x + run + 1) == at(x + 1) {
                run += 1;
            }
            self.fill(rect(from.0 + x, top, run, end - top + 2), [r, g, b, 255]);
            x += run;
        }
    }

    pub fn picture(&mut self, image: Arc<Image>, to: Rect) {
        self.out.push(Draw::Picture { image, to });
    }

    pub fn world(&mut self, window: u32, to: Rect) {
        self.out.push(Draw::World { window, to });
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Light {
    Normal,
    /// The pointer is over it.
    Over,
    /// Switched on or chosen.
    Selected,
    /// Cannot be used.
    Off,
}

/// How text is painted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ink {
    pub color: [u8; 3],
    /// With the letters' dark outline. Writing on parchment has none.
    pub edge: bool,
}

pub const fn ink(color: [u8; 3]) -> Ink {
    Ink { color, edge: true }
}

pub const fn plain(color: [u8; 3]) -> Ink {
    Ink { color, edge: false }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn covered(out: &[Draw]) -> i32 {
        out.iter()
            .map(|d| match d {
                Draw::Quad { to, part, pic, .. } => {
                    assert!(*pic == Pic::White || (part.w, part.h) == (to.w, to.h));
                    to.w * to.h
                }
                _ => 0,
            })
            .sum()
    }

    #[test]
    fn tiles_fill_exactly() {
        let look = Look::plain();
        for shift in [0, 2, 31] {
            let mut p = Painter::new(&look);
            p.tiled(Pic::Part(crate::look::Part::Background), rect(3, 4, 77, 50), shift, false, [255; 4]);
            assert_eq!(covered(&p.out), 77 * 50);
        }
    }

    #[test]
    fn clips() {
        let look = Look::plain();
        let mut p = Painter::new(&look);
        p.clip(rect(0, 0, 10, 10));
        p.clip(rect(5, 5, 50, 50));
        p.fill(rect(-5, -5, 100, 100), [255; 4]);
        p.unclip();
        p.pic(Pic::Io(5), -20, -20);
        assert_eq!(covered(&p.out), 25 + 100);
    }

    #[test]
    fn lines() {
        let look = Look::plain();
        for to in [(30, 5), (30, -70), (0, 9), (-20, 3), (7, 0)] {
            let mut p = Painter::new(&look);
            p.line((0, 0), to, RED);
            assert!(!p.out.is_empty() && p.out.len() <= 31);
        }
    }
}
