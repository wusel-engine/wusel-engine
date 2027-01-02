// SPDX-License-Identifier: GPL-3.0-or-later

//! Puts a page on the glass. What is drawn and what can be pressed are made in one go, so that they
//! cannot differ.

use crate::icon::{self, Icon};
use crate::page::{Bit, Block, Button, Card, Curve, Page, Picture, Row, Window, Words};
use crate::size::{FINGER, Glass};
use wusel_ui::draw::{Cmd, Color, List, Shape, WHITE, faded};
use wusel_ui::geom::{Rect, Sides};
use wusel_ui::node::Id;
use wusel_ui::text::{Fonts, Glyph, Style};

// Lengths in millimetres.
/// Between the edge of the glass, the columns and the window.
const GAP: f32 = 1.5;
/// Between two buttons.
const SMALL: f32 = 1.2;
/// The column under the thumb.
const THUMB: f32 = 17.6;
const THUMB_HIGH: [f32; 2] = [10.5, 15.0];
const CORNER: f32 = 7.8;
/// The column at the other side: the small map, and the groups above it.
const LEFT: f32 = 24.0;
const MAP: f32 = 16.5;
const STRIP: f32 = 6.0;
const GROUP: [f32; 2] = [20.0, 7.5];
/// A window that would be narrower covers the left column.
const WINDOW: f32 = 92.0;
/// No button of a card is narrower.
const CARD: f32 = 14.5;
const CARD_HIGH: f32 = 13.0;
const TITLE: f32 = 6.5;
const TAB: f32 = 8.5;
const TILE: f32 = 20.5;
const TILE_HIGH: [f32; 2] = [13.0, 22.0];
const CHOICE: f32 = 9.0;
/// The buttons beside a number, and the number.
const STEP: f32 = 7.5;
const WANTED: f32 = 10.0;
/// A row of a list with such buttons, and without.
const ROW: [f32; 2] = [10.5, 8.5];
/// The narrowest a column of rows with buttons can be, and without.
const COLUMN: [f32; 2] = [50.0, 42.0];

// Colours.
const PANEL: Color = [24, 27, 33, 226];
const EDGE: Color = [83, 101, 124, 200];
const PLATE: Color = [43, 58, 75, 236];
const PLATE2: Color = [34, 46, 60, 236];
const CHOSEN: Color = [84, 72, 38, 245];
const CHOSEN2: Color = [66, 57, 32, 245];
/// Behind the small map, where there is no land.
const SEA: Color = [14, 24, 46, 255];
const YELLOW: Color = [240, 192, 74, 255];
const DOWN: Color = [96, 116, 140, 250];
const NOTE: Color = [188, 200, 214, 255];
const GREEN: Color = [140, 214, 122, 255];
const FIELD: Color = [16, 20, 27, 255];
const ALARM: Color = [122, 42, 36, 245];
const FAINT: Color = [83, 101, 124, 90];

/// Something that can be pressed.
#[derive(Clone, Debug, PartialEq)]
pub struct Spot<D> {
    pub at: Rect,
    pub deed: D,
    pub repeats: bool,
    /// It scrolls with the window; what is out of sight is not part of `at`.
    pub scrolls: bool,
}

/// Words that were set, for tests.
#[derive(Clone, Debug, PartialEq)]
pub struct Told {
    pub words: Words,
    pub at: Rect,
    pub size: f32,
    /// All of them are to be read.
    pub fits: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Strip,
    Group,
    Map,
    Corner,
    Thumb,
    News,
    Card,
    Window,
}

/// The part of a window that scrolls.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inside {
    pub name: Id,
    pub at: Rect,
    /// How high all of it is.
    pub high: f32,
}

#[derive(Clone, Debug)]
pub struct Laid<D> {
    pub list: List,
    pub spots: Vec<Spot<D>>,
    /// Everything that hides the land.
    pub parts: Vec<(Part, Rect)>,
    pub told: Vec<Told>,
    pub map: Option<Rect>,
    pub inside: Option<Inside>,
}

impl<D> Default for Laid<D> {
    fn default() -> Self {
        Laid { list: List::default(), spots: Vec::new(), parts: Vec::new(), told: Vec::new(), map: None, inside: None }
    }
}

impl<D> Laid<D> {
    /// The land is not to be seen there.
    pub fn covers(&self, x: f32, y: f32) -> bool {
        self.parts.iter().any(|p| p.1.contains(x, y))
    }

    pub fn part(&self, part: Part) -> Option<Rect> {
        self.parts.iter().find(|p| p.0 == part).map(|p| p.1)
    }
}

struct Sheet<'a, D> {
    g: Glass,
    fonts: &'a mut Fonts,
    plain: u16,
    bold: u16,
    /// What a finger is on.
    down: &'a [D],
    /// What lies outside is not seen: while the inside of a window is laid.
    clip: Option<Rect>,
    out: Laid<D>,
}

/// `scrolled`: how far the window is, in pixels.
pub fn lay<D: Clone + PartialEq>(page: &Page<D>, g: Glass, fonts: &mut Fonts, down: &[D], scrolled: f32) -> Laid<D> {
    let (plain, bold) = (fonts.chain("regular,chinese"), fonts.chain("bold,chinese"));
    let mut s = Sheet { g, fonts, plain, bold, down, clip: None, out: Laid::default() };
    s.page(page, scrolled);
    s.out
}

impl<D: Clone + PartialEq> Sheet<'_, D> {
    fn px(&self, mm: f32) -> f32 {
        self.g.px(mm)
    }

    /// Everything is thought for the right thumb; for the left one the glass is turned over.
    fn hand(&self, r: Rect) -> Rect {
        let r = if self.g.left_handed { Rect { x: self.g.w - r.right(), ..r } } else { r };
        r.snapped()
    }

    fn page(&mut self, page: &Page<D>, scrolled: f32) {
        let g = self.g;
        let rim = match g.left_handed {
            true => Sides { left: g.rim.right, right: g.rim.left, ..g.rim },
            false => g.rim,
        };
        let free = Rect::new(0.0, 0.0, g.w, g.h).inset(rim.scaled(g.mm));
        let (gap, small) = (self.px(GAP), self.px(SMALL));

        // under the thumb
        let thumb = self.px(THUMB);
        let x = free.right() - thumb;
        let corner = self.px(CORNER);
        let n = page.corner.len().max(1) as f32;
        let wide = ((thumb - small * (n - 1.0)) / n).floor();
        for (i, b) in page.corner.iter().enumerate() {
            let at = self.hand(Rect::new(x + i as f32 * (wide + small), free.y, wide, corner));
            self.upright(b, at, Part::Corner);
        }
        let n = page.thumbs.len().max(1) as f32;
        let high = (free.h - corner - small * n) / n;
        let high = high.clamp(self.px(THUMB_HIGH[0]), self.px(THUMB_HIGH[1])).floor();
        for (i, b) in page.thumbs.iter().rev().enumerate() {
            let y = free.bottom() - high - i as f32 * (high + small);
            let at = self.hand(Rect::new(x, y, thumb, high));
            self.upright(b, at, Part::Thumb);
        }

        // the other side
        let left = self.px(LEFT);
        let between = Rect::new(free.x, free.y, x - gap - free.x, free.h);
        let beside = Rect::new(free.x + left + gap, free.y, between.w - left - gap, free.h);
        let covered = page.window.is_some() && beside.w < self.px(WINDOW);
        let map = Rect::new(free.x, free.bottom() - self.px(MAP), left, self.px(MAP));
        let mut strip = 0.0;
        if !covered {
            strip = self.strip(&page.counts, free, page.window.is_some().then_some(left));
            if page.map {
                let at = self.hand(map);
                self.out.parts.push((Part::Map, at));
                self.out.list.fill(at, self.px(0.8), SEA);
                self.out.list.ring(at, self.px(0.8), self.px(0.4).max(1.0), EDGE);
                self.out.map = Some(at.grow(-self.px(0.4).max(1.0)));
            }
            let top = free.y + self.px(STRIP) + gap;
            self.groups(page, Rect::new(free.x, top, self.px(GROUP[0]), map.y - gap - top));
        }

        // the middle
        match (&page.window, &page.card) {
            (Some(w), _) => self.window(w, if covered { between } else { beside }, scrolled),
            (None, Some(c)) => self.card(c, beside),
            _ => {}
        }
        if page.window.is_none() {
            let from = (free.x + strip + gap).max(beside.x);
            self.news(&page.news, Rect::new(from, free.y, x - gap - from, free.h));
        }
    }

    /// Returns how wide it is.
    fn strip(&mut self, counts: &[(Picture, Words)], free: Rect, most: Option<f32>) -> f32 {
        if counts.is_empty() {
            return 0.0;
        }
        let (high, pad, side) = (self.px(STRIP), self.px(0.8), self.px(4.0));
        let wide: Vec<f32> = counts.iter().map(|c| self.wide(&c.1, 9.5, true)).collect();
        let room = most.unwrap_or(f32::MAX);
        let (mut x, mut ends) = (pad, Vec::new());
        for w in &wide {
            let next = x + side + pad + w + 2.0 * pad;
            if next > room {
                break;
            }
            ends.push(x);
            x = next;
        }
        let at = self.hand(Rect::new(free.x, free.y, x, high));
        self.out.parts.push((Part::Strip, at));
        self.out.list.fill(at, self.px(1.0), PANEL);
        for (((picture, words), w), x) in counts.iter().zip(wide).zip(ends) {
            self.picture(picture, Rect::new(at.x + x, at.y + (high - side) / 2.0, side, side), 1.0);
            self.words(words, Rect::new(at.x + x + side + pad, at.y, w, high), 9.5, true, WHITE, 0.0, 1);
        }
        at.w
    }

    fn groups(&mut self, page: &Page<D>, room: Rect) {
        let (high, small) = (self.px(GROUP[1]), self.px(SMALL * 0.8));
        let fits = ((room.h + small) / (high + small)).floor().max(0.0) as usize;
        let more = page.groups.len() > fits && page.all_groups.is_some();
        let some = if more { fits.saturating_sub(1) } else { fits };
        let last = page.all_groups.iter().filter(|_| more && fits > 0);
        for (i, b) in page.groups.iter().take(some).chain(last).enumerate() {
            let at = self.hand(Rect::new(room.x, room.y + i as f32 * (high + small), room.w, high));
            self.plate(b, at);
            self.press(b, at);
            self.out.parts.push((Part::Group, at));
            // (its number, who is in it, how many)
            let inner = at.inset(Sides::of(self.px(1.0), 0.0));
            let (number, side) = (self.px(3.2), self.px(6.0));
            self.words(&b.number, Rect { w: number, ..inner }, 8.5, true, YELLOW, 0.0, 1);
            if let Some(p) = &b.picture {
                self.picture(p, Rect::new(inner.x + number, at.y + (high - side) / 2.0, side, side), 1.0);
            }
            let from = number + side + self.px(0.8);
            self.words(&b.text, Rect::new(inner.x + from, at.y, inner.w - from, high), 9.0, true, WHITE, 1.0, 1);
        }
    }

    fn news(&mut self, all: &[Button<D>], room: Rect) {
        let (high, side) = (self.px(8.5), self.px(5.0));
        for (i, b) in all.iter().take(2).enumerate() {
            let own = if b.picture.is_some() { side + self.px(1.0) } else { 0.0 };
            let w = (self.wide(&b.text, 9.0, true) + own + self.px(3.0)).min(room.w);
            let y = room.y + i as f32 * (high + self.px(SMALL));
            let at = self.hand(Rect::new(room.x + ((room.w - w) / 2.0).max(0.0), y, w, high));
            self.out.parts.push((Part::News, at));
            self.out.list.fill(at, self.px(1.2), if self.down_on(b) { DOWN } else if b.on { ALARM } else { PANEL });
            self.out.list.ring(at, self.px(1.2), self.line(), if b.on { YELLOW } else { EDGE });
            self.press(b, at);
            self.flat(b, at.inset(Sides::of(self.px(1.5), 0.0)), side, 0.0);
        }
    }

    fn card(&mut self, c: &Card<D>, room: Rect) {
        let (pad, small) = (self.px(1.2), self.px(SMALL));
        let n = c.buttons.len();
        let most = room.w - 2.0 * pad;
        let least = self.px(CARD);
        let row = ((most + small) / (least + small)).floor().max(1.0) as usize;
        // (two rows of nearly the same length)
        let rows = n.div_ceil(row);
        let across = n.div_ceil(rows.max(1)).max(1);
        let high = if rows > 1 { self.px(CARD_HIGH - 1.0) } else { self.px(CARD_HIGH) };
        let wide = ((most - small * (across as f32 - 1.0)) / across as f32).min(self.px(18.0)).floor();
        let all = across as f32 * (wide + small) - small;
        let words = self.wide(&c.title, 10.0, true) + 2.0 * pad;
        let w = if n == 0 { words } else { all.max(words) }.min(most);
        let title = self.px(TITLE).max(self.high(&c.title, w, 10.0, true) + self.px(1.6));
        let h = title + rows as f32 * (high + small) + pad;
        let at = Rect::new(room.x + (room.w - w - 2.0 * pad) / 2.0, room.bottom() - h, w + 2.0 * pad, h);
        let at = self.hand(at);
        self.panel(at, Part::Card);
        let inner = at.inset(Sides::of(pad, 0.0));
        self.words(&c.title, Rect { h: title - self.px(0.7), ..inner }, 10.0, true, WHITE, 0.5, 2);
        if let Some(part) = c.health {
            let bar = Rect::new(inner.x, at.y + title - self.px(0.7), inner.w, self.px(0.7));
            self.out.list.fill(bar, bar.h / 2.0, FIELD);
            let color = if part > 0.5 { GREEN } else if part > 0.25 { YELLOW } else { [220, 80, 60, 255] };
            self.out.list.fill(Rect { w: bar.w * part.clamp(0.0, 1.0), ..bar }, bar.h / 2.0, color);
        }
        let from = inner.x + ((inner.w - all) / 2.0).floor();
        for (i, b) in c.buttons.iter().enumerate() {
            let (x, y) = ((i % across) as f32, (i / across) as f32);
            let at = Rect::new(from + x * (wide + small), at.y + title + self.px(0.6) + y * (high + small), wide, high);
            self.in_upright(b, at);
        }
    }

    fn window(&mut self, w: &Window<D>, room: Rect, scrolled: f32) {
        let (pad, small) = (self.px(GAP), self.px(SMALL));
        let at = self.hand(room);
        self.panel(at, Part::Window);
        let inner = at.inset(Sides::all(pad));
        let mut top = inner.y;
        if !w.title.is_empty() || w.back.is_some() {
            let high = if w.back.is_some() { self.px(FINGER + 0.5) } else { self.px(TITLE) };
            let mut line = Rect { h: high, ..inner };
            if let Some(deed) = &w.back {
                let b = Button::new(deed.clone(), "", Icon::Back);
                let key = Rect { w: self.px(10.0), ..line };
                self.in_upright(&b, key);
                line = line.inset(Sides { left: key.w + pad, ..Sides::default() });
            }
            self.words(&w.title, line, 11.0, true, WHITE, 0.0, 1);
            top += high + small;
        }
        if !w.tabs.is_empty() {
            let (n, high) = (w.tabs.len() as f32, self.px(TAB));
            let wide = ((inner.w - small * (n - 1.0)) / n).floor();
            let (side, pad) = (self.px(4.0), self.px(0.6));
            let room = wide - 2.0 * pad;
            // (words come before pictures)
            let pictures = w.tabs.iter().all(|b| self.wide(&b.text, 9.0, true) + side + self.px(1.0) <= room);
            for (i, b) in w.tabs.iter().enumerate() {
                let at = Rect::new(inner.x + i as f32 * (wide + small), top, wide, high);
                self.plate(b, at);
                self.press(b, at);
                let b = if pictures { b.clone() } else { Button { picture: None, ..b.clone() } };
                self.flat(&b, at.inset(Sides::of(pad, 0.0)), side, 0.5);
            }
            top += high + small;
        }
        let mut bottom = inner.bottom();
        if !w.keys.is_empty() {
            let high = self.choices(&w.keys, Rect { y: 0.0, ..inner }, false);
            self.choices(&w.keys, Rect { y: bottom - high, ..inner }, true);
            bottom -= high + small;
        }
        if !w.foot.is_empty() {
            let high = self.foot(&w.foot, Rect { y: 0.0, ..inner }, false);
            self.foot(&w.foot, Rect { y: bottom - high, ..inner }, true);
            bottom -= high + small;
        }
        let inside = Rect::new(inner.x, top, inner.w, (bottom - top).max(0.0)).snapped();
        self.clip = Some(inside);
        self.out.list.clip(inside);
        let column = Rect { w: inside.w - self.px(1.4), ..inside };
        let mut y = inside.y - scrolled.round();
        let begin = y;
        for b in &w.blocks {
            if y > begin {
                y += small;
            }
            y += self.block(b, Rect { y, ..column }, inside);
        }
        self.out.list.pop();
        self.clip = None;
        let high = y - begin;
        if high > inside.h + 1.0 {
            // how far one is
            let long = (inside.h * inside.h / high).max(self.px(5.0));
            let along = (inside.h - long) * (scrolled / (high - inside.h)).clamp(0.0, 1.0);
            let bar = Rect::new(inside.right() - self.px(0.7), inside.y + along, self.px(0.7), long);
            self.out.list.fill(bar, bar.w / 2.0, EDGE);
        }
        self.out.inside = Some(Inside { name: w.name, at: inside, high });
    }

    /// Returns how high it is. `seen`: what of the window scrolls.
    fn block(&mut self, b: &Block<D>, at: Rect, seen: Rect) -> f32 {
        let small = self.px(SMALL);
        match b {
            Block::Title(words) => {
                let high = self.px(TITLE);
                self.words(words, Rect { h: high, ..at }, 10.0, true, YELLOW, 0.0, 1);
                high
            }
            Block::Text(words) => {
                let high = self.high(words, at.w, 9.0, false);
                self.words(words, Rect { h: high, ..at }, 9.0, false, WHITE, 0.0, 0);
                high
            }
            Block::Tiles(all) => {
                let across = ((at.w + small) / (self.px(TILE) + small)).floor().clamp(1.0, 4.0);
                let wide = ((at.w - small * (across - 1.0)) / across).floor();
                // (two rows are seen at once)
                let high = ((seen.h - small) / 2.0).clamp(self.px(TILE_HIGH[0]), self.px(TILE_HIGH[1])).floor();
                for (i, b) in all.iter().enumerate() {
                    let (x, y) = ((i % across as usize) as f32, (i / across as usize) as f32);
                    self.in_upright(b, Rect::new(at.x + x * (wide + small), at.y + y * (high + small), wide, high));
                }
                let rows = all.len().div_ceil(across as usize) as f32;
                (rows * (high + small) - small).max(0.0)
            }
            Block::Choices(all) => self.choices(all, at, true),
            Block::Rows(all) => {
                let least = self.px(COLUMN[usize::from(!all.iter().any(Row::steps))]);
                let across = ((at.w + small) / (least + small)).floor().clamp(1.0, 2.0);
                let wide = ((at.w - small * (across - 1.0)) / across).floor();
                let high = self.px(ROW[usize::from(!all.iter().any(|r| r.steps() || !r.value.is_empty()))]);
                for (i, r) in all.iter().enumerate() {
                    let (x, y) = ((i % across as usize) as f32, (i / across as usize) as f32);
                    self.row(r, Rect::new(at.x + x * (wide + small), at.y + y * (high + small), wide, high));
                }
                let rows = all.len().div_ceil(across as usize) as f32;
                (rows * (high + small) - small).max(0.0)
            }
            Block::Graph { curves, most, ends } => self.graph(curves, most, ends, at, seen.h),
        }
    }

    /// Returns how high they are.
    fn choices(&mut self, all: &[Button<D>], at: Rect, draw: bool) -> f32 {
        let (high, small, pad, side) = (self.px(CHOICE), self.px(SMALL), self.px(1.6), self.px(4.6));
        let (mut x, mut y) = (0.0, 0.0);
        for b in all {
            let own = if b.picture.is_some() { side + self.px(1.0) } else { 0.0 };
            let number = if b.number.is_empty() { 0.0 } else { self.wide(&b.number, 8.0, true) + self.px(1.0) };
            let w = (self.wide(&b.text, 9.0, true) + own + number + 2.0 * pad).max(high).min(at.w);
            if x > 0.0 && x + w > at.w {
                (x, y) = (0.0, y + high + small);
            }
            if draw {
                let at = Rect::new(at.x + x, at.y + y, w, high);
                self.plate(b, at);
                self.press(b, at);
                let inner = at.inset(Sides::of(pad - 1.0, 0.0));
                self.flat(b, Rect { w: inner.w - number, ..inner }, side, 0.5);
                self.words(&b.number, inner, 8.0, true, GREEN, 1.0, 1);
            }
            x += w + small;
        }
        if all.is_empty() { 0.0 } else { y + high }
    }

    /// Words and small pictures in one line, or as many as they need. Returns how high it is.
    fn foot(&mut self, all: &[Bit], at: Rect, draw: bool) -> f32 {
        let (high, side, space) = (self.px(5.0), self.px(4.6), self.px(0.9));
        let (mut x, mut y) = (0.0, 0.0);
        for b in all {
            match b {
                Bit::Picture(p) => {
                    if x > 0.0 && x + side > at.w {
                        (x, y) = (0.0, y + high);
                    }
                    if draw {
                        self.picture(p, Rect::new(at.x + x, at.y + y + (high - side) / 2.0, side, side), 1.0);
                    }
                    x += side + space * 0.5;
                }
                Bit::Words(words) => {
                    for word in words.split_whitespace().map(Words::from) {
                        let w = self.wide(&word, 9.0, false);
                        if x > 0.0 && x + w > at.w {
                            (x, y) = (0.0, y + high);
                        }
                        if draw {
                            self.words(&word, Rect::new(at.x + x, at.y + y, w, high), 9.0, false, NOTE, 0.0, 1);
                        }
                        x += w + space;
                    }
                }
            }
        }
        y + high
    }

    fn row(&mut self, r: &Row<D>, at: Rect) {
        let (fill, edge) = if r.on { (CHOSEN, YELLOW) } else { (PLATE2, FAINT) };
        let pressed = r.deed.as_ref().is_some_and(|d| self.down.contains(d));
        self.out.list.fill(at, self.px(1.0), if pressed { DOWN } else { fill });
        self.out.list.ring(at, self.px(1.0), self.line(), edge);
        let pad = self.px(0.8);
        let mut rest = at.inset(Sides::of(pad, 0.0));
        if r.steps() {
            let (step, wanted, high) = (self.px(STEP), self.px(WANTED), self.px(STEP));
            let y = at.y + ((at.h - high) / 2.0).floor();
            let from = rest.right() - 2.0 * step - wanted;
            let places = [Rect::new(from, y, step, high), Rect::new(from + step + wanted, y, step, high)];
            for ((deed, icon), at) in [(&r.less, Icon::Minus), (&r.more, Icon::Plus)].into_iter().zip(places) {
                let Some(deed) = deed else { continue };
                let b = Button::new(deed.clone(), "", icon).repeats();
                self.plate(&b, at);
                self.press(&b, at);
                let inner = at.grow(-self.px(1.9));
                icon::draw(&mut self.out.list, icon, inner, WHITE);
            }
            let field = Rect::new(from + step, y, wanted, high).inset(Sides::of(self.px(0.4), 0.0));
            if let Some(deed) = &r.exact {
                let b = Button::plain(deed.clone(), "");
                self.out.list.fill(field, self.px(0.8), if self.down_on(&b) { DOWN } else { FIELD });
                self.press(&b, Rect::new(from + step, y, wanted, high));
            }
            self.words(&r.wanted, field, 9.0, true, WHITE, 0.5, 1);
            rest.w = from - pad - rest.x;
        }
        if let Some(deed) = &r.deed {
            let b = Button::plain(deed.clone(), "");
            self.press(&b, Rect { w: rest.right() - at.x, ..at });
        }
        if let Some(p) = &r.picture {
            let side = self.px(7.0);
            self.picture(p, Rect::new(rest.x, at.y + (at.h - side) / 2.0, side, side), 1.0);
            rest = rest.inset(Sides { left: side + pad, ..Sides::default() });
        }
        if r.value.is_empty() {
            self.words(&r.name, rest, 8.5, true, WHITE, 0.0, 2);
        } else if r.steps() {
            // (there is no room for both beside each other)
            let low = self.high(&r.value, rest.w, 8.5, true).min(at.h / 2.0);
            let name = self.high(&r.name, rest.w, 8.0, true).min(at.h - low);
            let top = at.y + ((at.h - name - low) / 2.0).max(0.0).floor();
            self.words(&r.name, Rect::new(rest.x, top, rest.w, name), 8.0, true, WHITE, 0.0, 2);
            self.words(&r.value, Rect::new(rest.x, top + name, rest.w, low), 8.5, true, GREEN, 0.0, 1);
        } else {
            let w = self.wide(&r.value, 9.0, true).min(rest.w * 0.6);
            self.words(&r.name, Rect { w: rest.w - w - pad, ..rest }, 8.5, true, WHITE, 0.0, 2);
            self.words(&r.value, Rect { x: rest.right() - w, w, ..rest }, 9.0, true, GREEN, 1.0, 1);
        }
    }

    fn graph(&mut self, curves: &[Curve], most: &Words, ends: &[Words; 2], at: Rect, high: f32) -> f32 {
        let (line, side, space) = (self.px(4.4), self.px(2.6), self.px(1.0));
        // who has which colour
        let (mut x, mut y) = (0.0, 0.0);
        for c in curves {
            let w = self.wide(&c.name, 8.5, true).min(at.w - side - space);
            if x > 0.0 && x + side + space + w > at.w {
                (x, y) = (0.0, y + line);
            }
            let dot = Rect::new(at.x + x, at.y + y + (line - side) / 2.0, side, side);
            self.out.list.fill(dot, side / 2.0, c.color);
            self.words(&c.name, Rect::new(dot.right() + space, at.y + y, w, line), 8.5, true, WHITE, 0.0, 1);
            x += side + w + 3.0 * space;
        }
        let used = if curves.is_empty() { 0.0 } else { y + line + space };
        let field = Rect::new(at.x, at.y + used, at.w, (high - used - line).max(self.px(14.0)));
        self.out.list.fill(field, self.px(0.8), FIELD);
        let inner = field.grow(-self.px(1.0));
        let top = curves.iter().flat_map(|c| &c.points).copied().fold(1.0, f32::max);
        for part in [0.0, 0.5, 1.0] {
            let y = inner.y + inner.h * part;
            self.out.list.line((inner.x, y), (inner.right(), y), 1.0, faded(EDGE, 0.5));
        }
        for c in curves {
            let n = c.points.len().saturating_sub(1).max(1) as f32;
            let to = |i: usize| (inner.x + inner.w * i as f32 / n, inner.bottom() - inner.h * (c.points[i] / top).clamp(0.0, 1.0));
            (1..c.points.len()).for_each(|i| self.out.list.line(to(i - 1), to(i), self.px(0.45).max(1.5), c.color));
        }
        self.words(most, Rect { h: line, ..inner }, 8.5, true, WHITE, 0.0, 1);
        let below = Rect::new(field.x, field.bottom(), field.w, line);
        self.words(&ends[0], below, 8.0, false, NOTE, 0.0, 1);
        self.words(&ends[1], below, 8.0, false, NOTE, 1.0, 1);
        used + field.h + line
    }

    // ---- buttons ----

    fn line(&self) -> f32 {
        self.px(0.2).max(1.0)
    }

    fn panel(&mut self, at: Rect, part: Part) {
        self.out.parts.push((part, at));
        self.out.list.fill(at, self.px(1.5), PANEL);
        self.out.list.ring(at, self.px(1.5), self.line(), EDGE);
    }

    fn down_on(&self, b: &Button<D>) -> bool {
        !b.dim && b.deed.as_ref().is_some_and(|d| self.down.contains(d))
    }

    fn plate(&mut self, b: &Button<D>, at: Rect) {
        let radius = self.px(1.2);
        let (top, low) = if self.down_on(b) { (DOWN, PLATE) } else if b.on { (CHOSEN, CHOSEN2) } else { (PLATE, PLATE2) };
        let shape = Shape { at, fill: top, fill2: low, radius, ..Shape::default() };
        self.out.list.shape(shape);
        let wide = if b.on { self.px(0.45).max(2.0) } else { self.line() };
        self.out.list.ring(at, radius, wide, if b.on { YELLOW } else { EDGE });
    }

    /// The place of something that is not idle.
    fn press(&mut self, b: &Button<D>, at: Rect) {
        let seen = self.clip.map_or(at, |c| at.cut(&c));
        if let Some(deed) = b.deed.as_ref().filter(|_| !b.dim && !seen.is_empty()) {
            self.out.spots.push(Spot { at: seen, deed: deed.clone(), repeats: b.repeats, scrolls: self.clip.is_some() });
        }
    }

    /// A button that lies on the land.
    fn upright(&mut self, b: &Button<D>, at: Rect, part: Part) {
        self.out.parts.push((part, at));
        self.in_upright(b, at);
    }

    /// The picture over the words.
    fn in_upright(&mut self, b: &Button<D>, at: Rect) {
        if self.clip.is_some_and(|c| !c.overlaps(&at, 0.0)) {
            return;
        }
        self.plate(b, at);
        self.press(b, at);
        let inner = at.inset(Sides::of(self.px(0.4), self.px(0.7)));
        let light = if b.dim { 0.45 } else { 1.0 };
        let low = if b.text.is_empty() { 0.0 } else { self.high(&b.text, inner.w, 8.5, true).min(inner.h) };
        let ink = faded(if b.on { YELLOW } else { WHITE }, light);
        if let Some(p) = &b.picture {
            let room = Rect { h: inner.h - low, ..inner };
            match p {
                Picture::Icon(i) => {
                    let room = room.anchor(room.w, room.h.min(self.px(6.5)), 0.5, 0.5);
                    icon::draw(&mut self.out.list, *i, room, ink);
                }
                Picture::Game(..) => self.picture(p, room, light),
            }
            self.words(&b.text, Rect::new(inner.x, inner.bottom() - low, inner.w, low), 8.5, true, ink, 0.5, 2);
        } else {
            self.words(&b.text, inner, 9.5, true, ink, 0.5, 2);
        }
        if !b.number.is_empty() {
            let w = self.wide(&b.number, 8.5, true);
            let (pad, high) = (self.px(0.6), self.px(3.8));
            let plate = Rect::new(at.right() - w - 2.0 * pad - self.px(0.5), at.y + self.px(0.5), w + 2.0 * pad, high);
            self.out.list.fill(plate, self.px(0.8), faded(FIELD, 0.85));
            self.words(&b.number, plate, 8.5, true, faded(WHITE, light), 0.5, 1);
        }
    }

    /// The picture beside the words; `ax`: 0 at the left, 0.5 in the middle.
    fn flat(&mut self, b: &Button<D>, at: Rect, side: f32, ax: f32) {
        let light = if b.dim { 0.45 } else { 1.0 };
        let ink = faded(if b.on { YELLOW } else { WHITE }, light);
        let own = if b.picture.is_some() { side + self.px(1.0) } else { 0.0 };
        let w = self.wide(&b.text, 9.0, true).min((at.w - own).max(0.0));
        let from = at.x + ((at.w - own - w) * ax).max(0.0);
        if let Some(p) = &b.picture {
            let at = Rect::new(from, at.y + (at.h - side) / 2.0, side, side);
            match p {
                Picture::Icon(i) => icon::draw(&mut self.out.list, *i, at, ink),
                Picture::Game(..) => self.picture(p, at, light),
            }
        }
        // (the width was rounded up: a pixel more, so that no word goes to the next line)
        self.words(&b.text, Rect::new(from + own, at.y, w + 1.0, at.h), 9.0, true, ink, 0.0, 2);
    }

    // ---- pictures and words ----

    fn picture(&mut self, p: &Picture, at: Rect, light: f32) {
        match *p {
            Picture::Icon(i) => icon::draw(&mut self.out.list, i, at, faded(WHITE, light)),
            Picture::Game(pic, ratio) => {
                let high = at.h.min(at.w / ratio.max(0.01));
                let at = at.anchor(high * ratio, high, 0.5, 0.5);
                self.out.list.picture(pic, at, 0.0, faded(WHITE, light));
            }
        }
    }

    fn style(&self, points: f32, strong: bool) -> Style {
        let chain = if strong { self.bold } else { self.plain };
        let min = self.g.letters(0.0);
        Style { chain, strong: self.bold, size: self.g.letters(points), min, line: 1.1, gap: 0.0, even_digits: false }
    }

    fn wide(&mut self, words: &Words, points: f32, strong: bool) -> f32 {
        let style = self.style(points, strong);
        self.fonts.widths(words, false, &style).0
    }

    /// How high words are in a box of this width; names have two lines at most.
    fn high(&mut self, words: &Words, w: f32, points: f32, name: bool) -> f32 {
        let style = self.style(points, name);
        self.fonts.lay(words, false, &style, w, if name { 2 } else { 0 }).h
    }

    /// Words in the middle of the height of a box. `most`: so many lines, 0 for any number.
    #[allow(clippy::too_many_arguments)]
    fn words(&mut self, words: &Words, at: Rect, points: f32, strong: bool, color: Color, ax: f32, most: u16) {
        if words.is_empty() || self.clip.is_some_and(|c| !c.overlaps(&at, 0.0)) {
            return;
        }
        let style = self.style(points, strong);
        let laid = self.fonts.lay(words, false, &style, at.w, most);
        let y = at.y + ((at.h - laid.h) / 2.0).round();
        let from = self.out.list.glyphs.len() as u32;
        for line in &laid.lines {
            let x = (at.x + (at.w - line.w).max(0.0) * ax).round();
            let all = &laid.glyphs[line.from..line.to];
            self.out.list.glyphs.extend(all.iter().map(|g| Glyph { x: g.x + x, y: g.y + y, ..*g }));
        }
        let glyphs = from..self.out.list.glyphs.len() as u32;
        self.out.list.cmds.push(Cmd::Text { glyphs, color, outline: 0.0 });
        let fits = laid.fits && laid.h <= at.h + 1.0;
        self.out.told.push(Told { words: words.clone(), at, size: laid.size, fits });
    }
}
