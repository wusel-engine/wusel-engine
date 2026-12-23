// SPDX-License-Identifier: GPL-3.0-or-later

//! What is drawn on the land while people choose where they begin: the areas of
//! the teams, where everybody is, and the place under somebody's pointer.

use super::ground::{Far, Ground};
use wusel_map_ui::canvas::dots::{Dot, Form};
use wusel_map_ui::eye::Eye;
use wusel_match::GameId;
use wusel_match::starts::{Node, Rect as Nodes, Spots};
use wusel_ui::draw::{Color, List, WHITE, faded, mixed};
use wusel_ui::geom::Rect;
use wusel_ui::theme::{Role, ink_on};
use wusel_ui::ui::Ui;

const YES: Color = [70, 200, 90, 255];
const NO: Color = [226, 58, 44, 255];
const DARK: Color = [12, 12, 16, 255];

/// The land of a team.
pub struct Field {
    pub rect: Nodes,
    pub color: Color,
    pub name: String,
    /// Whoever looks at this may begin there.
    pub own: bool,
}

/// Where somebody begins.
pub struct Mark {
    pub at: Node,
    pub color: Color,
    pub number: u8,
    pub name: String,
    pub own: bool,
    pub ready: bool,
}

/// The place somebody points at, and around it where he could begin.
pub struct Ghost {
    pub at: Far,
    pub fits: bool,
    pub around: Vec<(Far, bool)>,
}

/// How far the first building of a game reaches, in nodes.
fn reach(game: GameId) -> f32 {
    match game {
        GameId::S3 | GameId::S4 => 4.0,
        _ => 1.4,
    }
}

pub struct Pencil<'a> {
    pub ground: &'a Ground,
    pub spots: &'a Spots,
    pub eye: Eye,
    pub ui: &'a mut Ui,
    /// On the ground, below `list`.
    pub dots: Vec<Dot>,
    pub list: List,
}

impl Pencil<'_> {
    fn px(&self, units: f32) -> f32 {
        units * self.ui.measures().k
    }

    fn screen(&self, at: Far) -> (f32, f32) {
        self.eye.to_screen(self.ground.place(at))
    }

    fn sees(&self, (x, y): (f32, f32), rim: f32) -> bool {
        x > -rim && y > -rim && x < self.eye.size.0 as f32 + rim && y < self.eye.size.1 as f32 + rim
    }

    /// The land of the teams: tinted, with an edge.
    pub fn fields(&mut self, fields: &[Field]) {
        let (across, down) = (self.ground.across * self.eye.zoom, self.ground.down * self.eye.zoom);
        let step = (self.px(18.0).max(9.0) / across).ceil().max(1.0);
        let half = (across * step / 2.0, down * step * 0.667);
        let (spots, dots) = (self.spots, &mut self.dots);
        self.ground.each(&self.eye, step as i32, |_, node, at| {
            if let Some(f) = fields.iter().find(|f| spots.inside(&f.rect, node)) {
                dots.push(Dot::new(Form::Tile, at, half, faded(f.color, if f.own { 0.2 } else { 0.13 })));
            }
        });
        for f in fields {
            self.edge(f);
        }
    }

    fn edge(&mut self, f: &Field) {
        let r = f.rect;
        let (w, h) = (i32::from(r.width), i32::from(r.height));
        let first = self.ground.near((r.left, r.top), self.eye.middle);
        let copies = if self.ground.wraps { -1..=1 } else { 0..=0 };
        let line = self.px(if f.own { 5.0 } else { 3.0 }).max(1.5);
        for (i, j) in copies.clone().flat_map(|j| copies.clone().map(move |i| (i, j))) {
            let (left, top) = self.ground.copy(first, (i, j));
            // (points close to each other would only be work)
            let step = |size: f32| (self.px(16.0).max(8.0) / (size * self.eye.zoom)).ceil().max(1.0) as usize;
            let (rows, columns) = (step(self.ground.down), step(self.ground.across));
            let down = |x: f32| (0..=h).step_by(rows).chain([h]).map(move |y| (x, y));
            let across = |y: i32| (0..=w).step_by(columns).chain([w]).map(move |x| (x as f32, y));
            let ground = self.ground;
            let place = |(x, y): (f32, i32)| self.eye.to_screen(ground.between(left as f32 + x - 0.5, top + y));
            let sides: [Vec<(f32, f32)>; 4] =
                [across(0).map(place).collect(), down(w as f32).map(place).collect(), across(h).map(place).collect(), down(0.0).map(place).collect()];
            for (width, color) in [(line * 2.2, faded(DARK, 0.45)), (line, f.color)] {
                for p in sides.iter().flat_map(|s| s.windows(2)) {
                    if self.sees(p[0], 60.0) || self.sees(p[1], 60.0) {
                        self.list.line(p[0], p[1], width, color);
                    }
                }
            }
            // whose it is stands at the upper edge, or where that would be seen
            let (rim, high) = (self.px(150.0), self.eye.size.1 as f32);
            let seen: Vec<_> = sides[0].iter().filter(|p| self.sees(**p, 0.0) && p.1 > rim).collect();
            let at = match seen.len() {
                0 => continue,
                n => *seen[n / 2],
            };
            if at.1 < high {
                self.plate(&f.name, at, f.color);
            }
        }
    }

    /// A word on its colour; `at` is the middle.
    fn plate(&mut self, text: &str, at: (f32, f32), color: Color) -> Rect {
        let (w, h) = self.ui.line_size(text, Role::Label);
        let (w, h) = (w + self.px(22.0), h + self.px(4.0));
        let r = Rect::new(at.0 - w / 2.0, at.1 - h / 2.0, w, h).snapped();
        let rim = self.px(2.0).max(1.0);
        self.list.fill(r.grow(rim), h, faded(DARK, 0.6));
        self.list.fill(r, h / 2.0, color);
        self.ui.write(&mut self.list, text, Role::Label, r.center(), ink_on(color));
        r
    }

    /// Around a place, as far as the first building reaches. Half its width.
    fn ring(&mut self, at: (f32, f32), color: Color, filled: f32) -> f32 {
        let r = (reach(self.spots.game) * self.ground.across * self.eye.zoom).max(self.px(20.0));
        let flat = self.ground.down / self.ground.across * 1.15;
        let half = (r, r * flat);
        let more = self.px(3.0).max(1.5);
        self.dots.push(Dot::new(Form::Ring, at, (half.0 + more, half.1 + more), faded(DARK, 0.5)));
        self.dots.push(Dot::new(Form::Disc, at, half, faded(color, filled)));
        self.dots.push(Dot::new(Form::Ring, at, half, color));
        r
    }

    /// A tower with a pointed roof, `s` wide; `at` is the middle of its foot.
    fn tower(&mut self, (x, y): (f32, f32), s: f32, roof: Color, alpha: f32) {
        let p = |a: f32, b: f32| (x + a * s, y + b * s);
        let l = &mut self.list;
        let wall = |c: Color| faded(c, alpha);
        for (a, b) in [((-0.42, -0.02), (0.0, 0.2)), ((0.0, 0.2), (0.42, -0.02)), ((-0.42, -0.02), (-0.42, -0.7)), ((0.42, -0.02), (0.42, -0.7))] {
            l.line(p(a.0, a.1), p(b.0, b.1), s * 0.09, faded(DARK, 0.6 * alpha));
        }
        l.quad([p(-0.42, -0.72), p(0.0, -0.52), p(0.0, 0.2), p(-0.42, -0.02)], wall([226, 214, 188, 255]));
        l.quad([p(0.0, -0.52), p(0.42, -0.72), p(0.42, -0.02), p(0.0, 0.2)], wall([168, 152, 126, 255]));
        l.quad([p(-0.12, 0.14), p(-0.3, 0.045), p(-0.3, -0.2), p(-0.12, -0.12)], wall([74, 56, 42, 255]));
        let tip = p(0.0, -1.4);
        for (a, b) in [(p(-0.56, -0.72), tip), (p(0.56, -0.72), tip), (p(-0.56, -0.72), p(0.0, -0.46)), (p(0.0, -0.46), p(0.56, -0.72))] {
            l.line(a, b, s * 0.09, faded(DARK, 0.6 * alpha));
        }
        l.quad([p(-0.56, -0.72), p(0.0, -0.46), tip, tip], faded(mixed(roof, WHITE, 0.2), alpha));
        l.quad([p(0.0, -0.46), p(0.56, -0.72), tip, tip], faded(mixed(roof, DARK, 0.25), alpha));
    }

    pub fn marks(&mut self, marks: &[Mark]) {
        // whoever is further in front is drawn over the others, the own one over all
        let mut all: Vec<((f32, f32), &Mark)> = marks.iter().map(|m| (self.screen(self.ground.near(m.at, self.eye.middle)), m)).collect();
        all.sort_by(|a, b| (a.1.own, a.0.1).partial_cmp(&(b.1.own, b.0.1)).unwrap_or(std::cmp::Ordering::Equal));
        for (at, m) in all {
            if !self.sees(at, self.px(160.0)) {
                continue;
            }
            let r = self.ring(at, if m.own { WHITE } else { m.color }, 0.35);
            let s = (r * 0.9).clamp(self.px(26.0), self.px(120.0));
            self.tower(at, s, m.color, 1.0);
            let name = format!("{}  {}", m.number, m.name);
            // (at the edge of the screen the name moves aside as long as its place is seen)
            let half = self.ui.line_size(&name, Role::Label).0 / 2.0 + self.px(20.0);
            let wide = self.eye.size.0 as f32;
            let x = if self.sees(at, 0.0) && wide > 2.0 * half { at.0.clamp(half, wide - half) } else { at.0 };
            let r = self.plate(&name, (x, at.1 - s * 1.45 - self.px(20.0)), m.color);
            if m.ready {
                let d = r.h * 0.5;
                let (x, y) = (r.right() + d * 0.8, r.y + d);
                self.list.fill(Rect::new(x - d, y - d, 2.0 * d, 2.0 * d).grow(self.px(2.0).max(1.0)), 2.0 * d, WHITE);
                self.list.fill(Rect::new(x - d, y - d, 2.0 * d, 2.0 * d), d, mixed(YES, DARK, 0.3));
                let line = d * 0.28;
                self.list.line((x - d * 0.45, y), (x - d * 0.1, y + d * 0.38), line, WHITE);
                self.list.line((x - d * 0.1, y + d * 0.38), (x + d * 0.5, y - d * 0.38), line, WHITE);
            }
        }
    }

    pub fn ghost(&mut self, g: &Ghost) {
        for (far, fits) in &g.around {
            let size = self.px(if *fits { 5.0 } else { 3.0 }).max(if *fits { 2.5 } else { 1.5 });
            let at = self.screen(*far);
            self.dots.push(Dot::new(Form::Disc, at, (size + 1.0, size * 0.75 + 1.0), faded(DARK, if *fits { 0.6 } else { 0.25 })));
            self.dots.push(Dot::new(Form::Disc, at, (size, size * 0.75), faded(if *fits { YES } else { NO }, if *fits { 1.0 } else { 0.5 })));
        }
        let (at, color) = (self.screen(g.at), if g.fits { YES } else { NO });
        let r = self.ring(at, color, if g.fits { 0.5 } else { 0.3 });
        let s = (r * 0.9).clamp(self.px(26.0), self.px(120.0));
        self.tower(at, s, color, if g.fits { 0.9 } else { 0.7 });
        if !g.fits {
            // not by colour alone
            let (d, line) = (s * 0.5, self.px(6.0).max(2.5));
            let y = at.1 - s * 0.35;
            for (line, color) in [(line * 2.0, faded(DARK, 0.7)), (line, WHITE)] {
                self.list.line((at.0 - d, y - d), (at.0 + d, y + d), line, color);
                self.list.line((at.0 - d, y + d), (at.0 + d, y - d), line, color);
            }
        }
    }
}
