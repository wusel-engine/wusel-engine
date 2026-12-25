// Copyright (C) 2005 - 2026 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The controls. A window is a list of [`Item`]s, made anew from the game's
//! state whenever it is needed; what a control does is an [`Act`] in it.

use crate::{
    first,
    game::{Action, Color, Outline, Point, Setting, Sought},
    geom::{Rect, rect},
    look::{Font, Look, Pic},
    paint::{self, Align, BROWN, GREY, Ink, Light, ORANGE, Painter, YELLOW, ink, plain},
    window::Window,
};
use wusel_formats_s2::content::io::{self, ButtonColor};
use wusel_players::Players;

/// What pressing a control does.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Act {
    #[default]
    Nothing,
    Game(Action),
    All(Vec<Act>),
    /// Opens a window, or closes it when it is open.
    Open(Window),
    Close,
    /// Shows another part of the window. These change its [`State`].
    Tab(usize),
    Sub(usize),
    /// One of many things: a letter, a ship.
    Page(usize),
    /// Page of a window that is folded into a small view.
    Fold(usize),
    Pick(usize),
    Count(i32),
    Flip(u8),
    /// A player whose curve is shown or not.
    Hide(u8),
    /// Lines of the window's long text.
    Scroll(i32),
    Letter(char),
    Erase,
    /// Puts the text of the on-screen keys into the window below.
    Done,
    /// The next clicks on the map build a road.
    StartRoad { at: Point, water: bool },
    /// The first game's map shows only this, or everything again.
    Seek(Option<Sought>),
    FinishRoad,
    StopRoad,
}

/// What a window remembers besides the game's state. The meaning of the
/// numbers is the window's.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    pub tab: usize,
    pub sub: usize,
    pub page: usize,
    pub fold: usize,
    pub pick: Option<usize>,
    pub count: i32,
    pub flags: u8,
    /// Players that are left out of the diagram.
    pub hidden: Players,
    pub scroll: i32,
    pub text: String,
}

impl State {
    pub fn flag(&self, n: u8) -> bool {
        self.flags & 1 << n != 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    Raised(ButtonColor),
    /// The texture without an edge.
    Flat(ButtonColor),
    /// One green all over: beside the original's long texts.
    Plain,
    /// Only seen below the pointer.
    Hidden,
    /// Nothing but the picture: the first game's buttons.
    Bare,
    /// The boards of the first game's panel with a round hollow for the picture, like its buttons.
    Round,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Show {
    Pic(Pic),
    /// In another colour.
    Tinted(Pic, Color),
    Text(String, Font),
    Color(Color),
}

#[derive(Debug, Clone)]
pub enum Kind {
    Button { face: Face, show: Show, on: bool },
    /// A bar between buttons for less and more.
    Slider {
        value: u8,
        max: u8,
        less: u16,
        more: u16,
        more_tip: String,
        /// Above and below the bar. With a label the bar moves down.
        gap: i32,
        label: Option<(String, Font)>,
        setting: Setting,
        number: bool,
    },
    /// Something in percent that the player cannot change.
    Bar { percent: u8, number: bool },
    Text { text: String, font: Font, ink: Ink, align: Align, wrap: bool },
    Pic { pic: Pic, tint: Color },
    /// A picture as large as it is, with its anchor at the item's corner.
    Anchored { pic: Pic, tint: Color },
    /// The picture repeated over the whole item.
    Texture { pic: Pic },
    Fill { color: [u8; 4] },
    Edge { color: ButtonColor, raised: bool },
    /// Raised or sunken field without function.
    Field { color: ButtonColor, raised: bool },
    /// Rows of cells; the widths of all columns but the last.
    List { head: Vec<String>, widths: Vec<i32>, rows: Vec<Vec<String>> },
    /// A long text that can be scrolled.
    /// `even`: as the original's, with letters that are all equally wide, lines of this height and
    /// without a scroll bar.
    Page { lines: Vec<String>, font: Font, ink: Ink, even: Option<i32> },
    Edit { text: String },
    Chart(Box<Chart>),
    /// `square`: as large as the item, with the original's arrows around the middle of the view.
    Map { outline: Outline, square: bool },
    /// The first game's map: the world around the middle of the view, which goes on and on.
    Around { outline: Outline, look: Around },
    World { window: u32 },
}

/// How [`Kind::Around`] looks.
#[derive(Debug, Clone, PartialEq)]
pub struct Around {
    /// Two pixels for a node instead of one.
    pub large: bool,
    /// Dots where the world begins again.
    pub edges: bool,
    pub image: std::sync::Arc<wusel_formats_s2::Image>,
}

#[derive(Debug, Clone)]
pub struct Chart {
    pub curves: Vec<(Color, Vec<u32>)>,
    pub min: u32,
    pub max: u32,
    /// Below the axis, first to last.
    pub labels: Vec<String>,
    pub font: Font,
}

#[derive(Debug, Clone)]
pub struct Item {
    pub at: Rect,
    pub kind: Kind,
    /// Shown while the pointer or the choice is on it.
    pub tip: String,
    pub act: Act,
    /// What the first game's special click does: both mouse buttons, here also the right one or a long press.
    pub special: Act,
    /// Closed to input and painted darker.
    pub off: bool,
}

impl Item {
    pub fn new(at: Rect, kind: Kind) -> Self {
        Self { at, kind, tip: String::new(), act: Act::Nothing, special: Act::Nothing, off: false }
    }

    pub fn tip(mut self, tip: impl Into<String>) -> Self {
        self.tip = tip.into().replace('\n', " ");
        self
    }

    pub fn act(mut self, act: Act) -> Self {
        self.act = act;
        self
    }

    pub fn special(mut self, act: Act) -> Self {
        self.special = act;
        self
    }

    pub fn off_if(mut self, off: bool) -> Self {
        self.off = off;
        self
    }

    /// Whether keys can go to it: also to things that only have a name.
    pub fn is_choice(&self) -> bool {
        self.is_live() || !self.tip.is_empty()
    }

    /// Whether the player can use it.
    pub fn is_live(&self) -> bool {
        !self.off
            && match &self.kind {
                Kind::Button { .. } => self.act != Act::Nothing || self.special != Act::Nothing,
                Kind::Slider { .. } | Kind::Edit { .. } | Kind::Map { .. } | Kind::Around { .. } | Kind::World { .. } => true,
                Kind::List { rows, .. } => !rows.is_empty(),
                Kind::Page { .. } => true,
                _ => false,
            }
    }
}

pub fn button(at: Rect, color: ButtonColor, show: Show, tip: &str, act: Act) -> Item {
    Item::new(at, Kind::Button { face: Face::Raised(color), show, on: false }).tip(tip).act(act)
}

/// A button with a picture of the interface archive.
pub fn icon(at: Rect, color: ButtonColor, pic: usize, tip: &str, act: Act) -> Item {
    button(at, color, Show::Pic(Pic::io(pic)), tip, act)
}

pub fn words(at: Rect, color: ButtonColor, text: &str, font: Font, act: Act) -> Item {
    button(at, color, Show::Text(text.replace('\n', " "), font), "", act)
}

impl Item {
    pub fn on_if(mut self, chosen: bool) -> Self {
        if let Kind::Button { on, .. } = &mut self.kind {
            *on = chosen;
        }
        self
    }

    pub fn face(mut self, new: Face) -> Self {
        if let Kind::Button { face, .. } = &mut self.kind {
            *face = new;
        }
        self
    }

    pub fn center(mut self) -> Self {
        if let Kind::Text { align, .. } = &mut self.kind {
            *align = Align::Center;
        }
        self
    }

    pub fn right(mut self) -> Self {
        if let Kind::Text { align, .. } = &mut self.kind {
            *align = Align::Right;
        }
        self
    }

    pub fn wrap(mut self) -> Self {
        if let Kind::Text { wrap, .. } = &mut self.kind {
            *wrap = true;
        }
        self
    }

    /// Writing on parchment.
    pub fn brown(self) -> Self {
        self.ink(plain(BROWN))
    }

    pub fn ink(mut self, new: Ink) -> Self {
        if let Kind::Text { ink, .. } | Kind::Page { ink, .. } = &mut self.kind {
            *ink = new;
        }
        self
    }
}

/// Yellow text in the middle of `at`'s height.
pub fn text(at: Rect, text: impl Into<String>, font: Font) -> Item {
    let (text, align) = (text.into(), Align::Left);
    Item::new(at, Kind::Text { text, font, ink: ink(YELLOW), align, wrap: false })
}

pub fn pic(at: Rect, pic: Pic) -> Item {
    Item::new(at, Kind::Pic { pic, tint: [255; 3] })
}

pub fn fill(at: Rect, color: [u8; 4]) -> Item {
    Item::new(at, Kind::Fill { color })
}

/// Where a pointer is on a slider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SliderPart {
    Less,
    More,
    Value(u8),
}

pub fn slider_part(at: Rect, max: u8, x: i32, y: i32) -> Option<SliderPart> {
    if !at.contains(x, y) {
        return None;
    }
    let (x, h) = (x - at.x, at.h);
    if at.h <= first::SLIDER.1 {
        return Some(first::slider_part(x, max));
    }
    if x < h {
        return Some(SliderPart::Less);
    }
    if x >= at.w - h {
        return Some(SliderPart::More);
    }
    let bar = slider_bar(rect(0, 0, at.w, at.h), 1, false).inset(3);
    let x = (x - bar.x).clamp(0, bar.w);
    let value = (x * max as i32 + bar.w / 2) / bar.w.max(1);
    Some(SliderPart::Value(value as u8))
}

fn slider_bar(at: Rect, gap: i32, label: bool) -> Rect {
    if gap == 0 {
        return rect(at.x + at.h, at.y, at.w - 2 * at.h, at.h);
    }
    let h = at.h - 2 * gap;
    let y = if label { at.bottom() - 4 - h } else { at.y + gap - 1 };
    rect(at.x + at.h + 2, y, at.w - 2 * at.h - 5, h)
}

/// Height of a row in a list.
pub fn row_height(look: &Look) -> i32 {
    look.height(Font::Medium) + 4
}

/// Rows that fit into a list or lines into a page.
pub fn visible(look: &Look, at: Rect, kind: &Kind) -> usize {
    let h = match kind {
        Kind::List { head, .. } => (at.h - 4) / row_height(look) - !head.is_empty() as i32,
        Kind::Page { even: Some(h), .. } => at.h / h,
        Kind::Page { font, .. } => (at.h - 8) / (look.height(*font) + 2),
        _ => 0,
    };
    h.max(1) as usize
}

pub fn length(kind: &Kind) -> usize {
    match kind {
        Kind::List { rows, .. } => rows.len(),
        Kind::Page { lines, .. } => lines.len(),
        _ => 0,
    }
}

/// Furthest a list or page can be scrolled.
pub fn scroll_end(look: &Look, at: Rect, kind: &Kind) -> i32 {
    length(kind).saturating_sub(visible(look, at, kind)) as i32
}

pub const SCROLL_BAR: i32 = 18;
/// A letter's width in a text with equally wide ones.
pub const EVEN: i32 = 8;

/// How a control is touched at the moment.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Touch {
    pub over: Option<(i32, i32)>,
    pub down: bool,
    /// Chosen with keys or a controller.
    pub chosen: bool,
}

fn bar_color(percent: i32, many: bool) -> [u8; 4] {
    let c = match percent {
        30..50 if many => [0xFF, 0xBF, 0x33],
        50.. => [0x71, 0xB6, 0x3C],
        20.. => [0xDB, 0x7D, 0x28],
        _ => [0xD7, 0x00, 0x00],
    };
    [c[0], c[1], c[2], 255]
}

pub fn draw(p: &mut Painter, item: &Item, state: &State, touch: Touch) {
    let at = item.at;
    let over = touch.over.is_some() && !item.off;
    match &item.kind {
        Kind::Button { face: Face::Bare, show, on: true } => {
            let face = Face::Bare;
            draw(p, &Item { kind: Kind::Button { face, show: show.clone(), on: false }, ..item.clone() }, state, touch);
            p.golden(at);
        }
        Kind::Button { face, show, on } => {
            let down = over && touch.down;
            let light = match (item.off, *on, over) {
                (true, ..) => Light::Off,
                (_, true, _) => Light::Selected,
                (_, _, true) => Light::Over,
                _ => Light::Normal,
            };
            let mut inner = at.inset(2);
            match face {
                Face::Raised(c) => p.field(at, *c, !down, light),
                Face::Flat(c) => {
                    let tex = Pic::io(io::button(*c, over || touch.chosen));
                    p.tiled(tex, at, if down { 2 } else { 0 }, *on, [255; 4]);
                    inner = at;
                }
                Face::Bare => inner = at,
                Face::Round => {
                    first::round(p, at, down, *on);
                    inner = at.moved(0, down as i32);
                }
                Face::Plain => {
                    let (light, green) = ([91, 135, 19, 255], [47, 91, 7, 255]);
                    p.fill(at, [0, 0, 0, 255]);
                    if !down {
                        for i in 0..2 {
                            p.fill(rect(at.x, at.y + i, at.w - 1 - i, 1), light);
                            p.fill(rect(at.x + i, at.y, 1, at.h - 1 - i), light);
                        }
                    }
                    p.fill(inner, green);
                }
                Face::Hidden => {
                    inner = at;
                    if over || *on || touch.chosen {
                        let tex = Pic::io(io::button(ButtonColor::Grey, !down));
                        p.tiled(tex, at, 0, *on, [255; 4]);
                    }
                }
            }
            if down && *face == Face::Bare {
                inner = inner.moved(0, 1);
            } else if down && *face != Face::Round {
                inner = rect(inner.x + 2, inner.y + 2, inner.w - 2, inner.h - 2);
            }
            let dim = if item.off { 0x55 } else { 255 };
            match show {
                Show::Pic(pic) => p.centered(*pic, inner, false, [dim, dim, dim, 255]),
                Show::Tinted(pic, [r, g, b]) => p.centered(*pic, inner, false, [*r, *g, *b, 255]),
                Show::Color([r, g, b]) => p.fill(at.inset(4), [*r, *g, *b, 255]),
                Show::Text(text, font) => {
                    let color = match () {
                        _ if item.off => GREY,
                        _ if over => paint::WHITE,
                        _ => YELLOW,
                    };
                    let color = if down { ORANGE } else { color };
                    let text = p.look.shorten(*font, text, at.w - 2);
                    let (x, y) = inner.center();
                    p.text(*font, &text, x, y - p.look.height(*font) / 2, Align::Center, ink(color));
                }
            }
        }
        Kind::Slider { value, max, .. } if p.look.first.is_some() => first::draw_slider(p, at, *value, *max),
        Kind::Slider { value, max, less, more, gap, label, number, .. } => {
            let part = touch.over.and_then(|(x, y)| slider_part(at, *max, x, y));
            for (n, x, hit) in [
                (*less, at.x, part == Some(SliderPart::Less)),
                (*more, at.right() - at.h, part == Some(SliderPart::More)),
            ] {
                let b = rect(x, at.y, at.h, at.h);
                let show = Show::Pic(Pic::Io(n));
                let mut i = button(b, ButtonColor::Grey, show, "", Act::Close);
                i.off = item.off;
                draw(p, &i, state, Touch { over: touch.over.filter(|_| hit), down: touch.down, ..Touch::default() });
            }
            let bar = slider_bar(at, *gap, label.is_some());
            if let Some((label, font)) = label {
                let (x, y) = (bar.center().0, at.y + (bar.y - at.y - p.look.height(*font)) / 2);
                let label = p.look.shorten(*font, label, bar.w + 4);
                p.text(*font, &label, x, y, Align::Center, ink(YELLOW));
            }
            p.field(bar, ButtonColor::Grey, false, Light::Over);
            let percent = *value as i32 * 100 / (*max).max(1) as i32;
            let room = bar.inset(3);
            p.fill(rect(room.x, room.y, room.w * percent / 100, room.h), bar_color(percent, *number));
            if *number {
                let (x, y) = bar.center();
                let text = if *max == 10 { format!("{percent}%") } else { value.to_string() };
                p.text(Font::Small, &text, x, y - p.look.height(Font::Small) / 2, Align::Center, ink(YELLOW));
            }
        }
        Kind::Bar { percent, number } => {
            p.field(at, ButtonColor::Grey, false, Light::Over);
            let room = at.inset(3);
            let percent = (*percent).min(100) as i32;
            p.fill(rect(room.x, room.y, room.w * percent / 100, room.h), bar_color(percent, *number));
            let (x, y) = at.center();
            let text = format!("{percent}%");
            p.text(Font::Small, &text, x, y - p.look.height(Font::Small) / 2, Align::Center, ink(YELLOW));
        }
        Kind::Text { text, font, ink, align, wrap } => {
            let line = p.look.height(*font) + if *wrap { 2 } else { 0 };
            let lines = if *wrap {
                p.look.wrap(*font, text, at.w)
            } else {
                vec![p.look.shorten(*font, &text.replace('\n', " "), at.w)]
            };
            let mut y = at.y;
            if !*wrap {
                y += (at.h - line).div_euclid(2);
            }
            let x = match align {
                Align::Left => at.x,
                Align::Center => at.x + at.w / 2,
                Align::Right => at.right(),
            };
            for text in lines {
                p.text(*font, &text, x, y, *align, *ink);
                y += line;
            }
        }
        Kind::Pic { pic, tint: [r, g, b] } => {
            let s = p.look.size(*pic);
            let (x, y) = (at.x + at.w / 2 - s.w / 2, at.y + at.h / 2 - s.h / 2);
            p.anchored(*pic, x + s.ox, y + s.oy, [*r, *g, *b, 255]);
        }
        Kind::Anchored { pic, tint: [r, g, b] } => {
            // Shadows are see-through.
            let alpha = if [*r, *g, *b] == [0; 3] { 0x60 } else { 255 };
            p.anchored(*pic, at.x, at.y, [*r, *g, *b, alpha]);
        }
        Kind::Texture { pic } => p.tiled(*pic, at, 0, false, [255; 4]),
        Kind::Fill { color } => p.fill(at, *color),
        Kind::Edge { color, raised } => p.edge(at, *color, *raised),
        Kind::Field { color, raised } => p.field(at, *color, *raised, Light::Normal),
        Kind::List { head, widths, rows } => {
            p.field(at, ButtonColor::LightGreen, false, Light::Normal);
            let scroll = state.scroll.clamp(0, scroll_end(p.look, at, &item.kind)) as usize;
            let count = visible(p.look, at, &item.kind);
            let bar = rows.len() > count;
            let inner = at.inset(2);
            let inner = rect(inner.x, inner.y, inner.w - if bar { SCROLL_BAR } else { 0 }, inner.h);
            let h = row_height(p.look);
            let mut y = inner.y;
            let row = |p: &mut Painter, cells: &[String], y: i32, color| {
                let mut x = inner.x + 4;
                for (i, cell) in cells.iter().enumerate() {
                    let w = widths.get(i).copied().unwrap_or(inner.right() - x);
                    let cell = p.look.shorten(Font::Medium, cell, w.min(inner.right() - x) - 6);
                    p.text(Font::Medium, &cell, x, y + 2, Align::Left, ink(color));
                    x += w;
                }
            };
            if !head.is_empty() {
                p.shade(rect(inner.x, y, inner.w, h), 0x60);
                row(p, head, y, paint::WHITE);
                y += h;
            }
            for (i, cells) in rows.iter().enumerate().skip(scroll).take(count) {
                let line = rect(inner.x, y, inner.w, h);
                let picked = state.pick == Some(i);
                if picked {
                    p.shade(line, 0x80);
                } else if touch.over.is_some_and(|(x, y)| line.contains(x, y)) {
                    p.shade(line, 0x40);
                }
                row(p, cells, y, if picked { ORANGE } else { YELLOW });
                y += h;
            }
            if bar {
                scroll_bar(p, at, scroll, count, rows.len(), touch);
            }
        }
        Kind::Page { lines, font, ink, even } => {
            let scroll = state.scroll.clamp(0, scroll_end(p.look, at, &item.kind)) as usize;
            let count = visible(p.look, at, &item.kind);
            if let Some(h) = *even {
                let mut letter = [0; 4];
                for (y, line) in (at.y..).step_by(h as usize).zip(lines.iter().skip(scroll).take(count)) {
                    for (x, c) in (at.x..).step_by(EVEN as usize).zip(line.chars()) {
                        let c = &*c.encode_utf8(&mut letter);
                        let left = (EVEN - p.look.width(*font, c)).max(0) / 2;
                        p.text(*font, c, x + left, y, Align::Left, *ink);
                    }
                }
                return;
            }
            let h = p.look.height(*font) + 2;
            for (i, line) in lines.iter().skip(scroll).take(count).enumerate() {
                p.text(*font, line, at.x + 4, at.y + 4 + i as i32 * h, Align::Left, *ink);
            }
            if lines.len() > count {
                scroll_bar(p, at, scroll, count, lines.len(), touch);
            }
        }
        Kind::Edit { text } => {
            p.field(at, ButtonColor::LightGreen, false, Light::Normal);
            // The end of a long text is what the player types at.
            let room = at.w - 14;
            let mut shown = text.as_str();
            while p.look.width(Font::Medium, shown) > room {
                let mut rest = shown.chars();
                rest.next();
                shown = rest.as_str();
            }
            let y = at.y + (at.h - p.look.height(Font::Medium)) / 2;
            p.text(Font::Medium, shown, at.x + 6, y, Align::Left, ink(YELLOW));
            let x = at.x + 7 + p.look.width(Font::Medium, shown);
            p.fill(rect(x, y, 2, p.look.height(Font::Medium)), [255, 170, 0, 255]);
        }
        Kind::Chart(chart) => draw_chart(p, at, chart),
        Kind::Map { outline, square: true } => {
            p.picture(outline.image.clone(), at);
            let (x, y) = outline.place(outline.center);
            let (w, h) = (outline.columns(), outline.height.max(1) as i32);
            p.clip(at);
            p.anchored(Pic::Map(VIEW_ARROWS), at.x + (2 * x + 1) * at.w / (2 * w), at.y + y * at.h / h, [255; 4]);
            p.unclip();
        }
        Kind::Map { outline, .. } => {
            p.fill(at, [0, 0, 0, 255]);
            p.picture(outline.image.clone(), at);
            draw_view_frame(p, at, outline);
        }
        Kind::Around { look, .. } => {
            p.picture(look.image.clone(), at);
            // What is seen; of the same size at both scales.
            let (x, y) = (at.x + at.w / 2 - 7, at.y + at.h / 2 - 7);
            for i in 0..15 {
                let color = if i % 2 == 0 { [252, 252, 0, 255] } else { [176, 52, 52, 255] };
                for (dx, dy) in [(i, 0), (i, 14), (0, i), (14, i)] {
                    p.fill(rect(x + dx, y + dy, 1, 1), color);
                }
            }
        }
        Kind::World { window } => {
            p.fill(at, [0, 0, 0, 255]);
            p.world(*window, at);
        }
    }
}

/// The picture of the original's outline map for where the view is.
const VIEW_ARROWS: u16 = 23;

/// Around what is chosen with keys or a controller; `held`: they change its
/// value.
pub fn draw_ring(p: &mut Painter, at: Rect, held: bool) {
    let color = if held { [255, 170, 0, 255] } else { [255; 4] };
    for (a, c) in [(at, color), (at.inset(1), color), (at.inset(-1), [0, 0, 0, 255])] {
        p.fill(rect(a.x, a.y, a.w, 1), c);
        p.fill(rect(a.x, a.bottom() - 1, a.w, 1), c);
        p.fill(rect(a.x, a.y, 1, a.h), c);
        p.fill(rect(a.right() - 1, a.y, 1, a.h), c);
    }
}

fn scroll_bar(p: &mut Painter, at: Rect, first: usize, count: usize, all: usize, touch: Touch) {
    let bar = rect(at.right() - SCROLL_BAR, at.y, SCROLL_BAR, at.h);
    let color = ButtonColor::LightGreen;
    p.field(rect(bar.x, bar.y + SCROLL_BAR - 2, bar.w, bar.h - 2 * SCROLL_BAR + 4), color, false, Light::Normal);
    let over = |r: Rect| touch.over.is_some_and(|(x, y)| r.contains(x, y));
    let (up, down) = (scroll_up(at), scroll_down(at));
    for (r, n) in [(up, io::UP), (down, io::DOWN)] {
        p.field(r, color, !(over(r) && touch.down), if over(r) { Light::Over } else { Light::Normal });
        if p.look.first.is_none() {
            p.centered(Pic::io(n), r.inset(2), false, [255; 4]);
            continue;
        }
        // A triangle, as its archive has no such arrow.
        let (x, y) = r.center();
        for i in 0..4 {
            let row = if n == io::UP { y - 2 + i } else { y + 1 - i };
            p.fill(rect(x - i, row, 2 * i + 1, 1), [255, 215, 0, 255]);
        }
    }
    let room = bar.h - 2 * SCROLL_BAR;
    let h = (room * count as i32 / all.max(1) as i32).max(8).min(room);
    let y = (room - h) * first as i32 / (all - count).max(1) as i32;
    p.field(rect(bar.x, bar.y + SCROLL_BAR + y, bar.w, h), color, true, Light::Normal);
}

pub fn scroll_up(at: Rect) -> Rect {
    rect(at.right() - SCROLL_BAR, at.y, SCROLL_BAR, SCROLL_BAR)
}

pub fn scroll_down(at: Rect) -> Rect {
    rect(at.right() - SCROLL_BAR, at.bottom() - SCROLL_BAR, SCROLL_BAR, SCROLL_BAR)
}

/// Axes, curves and labels; the labels are below `at`. The present is at the
/// right, and there is the axis with the values, too.
fn draw_chart(p: &mut Painter, at: Rect, c: &Chart) {
    if p.look.first.is_some() {
        return draw_curves(p, at, c);
    }
    let axis = [88, 44, 16, 255];
    let writing = plain(BROWN);
    p.fill(rect(at.right(), at.y, 1, at.h + 4), axis);
    p.fill(rect(at.x, at.bottom(), at.w, 1), axis);
    for y in [at.y, at.y + at.h / 2] {
        p.fill(rect(at.right() - 3, y, 7, 1), axis);
    }
    for (i, label) in c.labels.iter().enumerate() {
        let x = at.x + at.w * i as i32 / (c.labels.len() as i32 - 1).max(1);
        p.fill(rect(x, at.bottom(), 1, 4), axis);
        p.text(c.font, label, x, at.bottom() + 6, Align::Center, writing);
    }
    for (color, values) in &c.curves {
        let last = values.len() as i32 - 1;
        let place = |i: usize, v: u32| {
            let span = (c.max.saturating_sub(c.min)).max(1) as i64;
            let up = (v.clamp(c.min, c.max.max(c.min)) - c.min) as i64 * (at.h - 2) as i64 / span;
            (at.x + at.w * i as i32 / last.max(1), at.bottom() - 2 - up as i32)
        };
        for (i, pair) in values.windows(2).enumerate() {
            p.line(place(i, pair[0]), place(i + 1, pair[1]), *color);
        }
    }
}

/// The first game's curves: a pixel for each value, the newest at the right edge. The axes are
/// pictures beside it.
fn draw_curves(p: &mut Painter, at: Rect, c: &Chart) {
    for (color, values) in &c.curves {
        let place = |v: u32| at.bottom() - 1 - (v.min(c.max) as i64 * (at.h - 1) as i64 / c.max.max(1) as i64) as i32;
        let mut before = None;
        for (i, &v) in values.iter().rev().take(at.w as usize).enumerate() {
            let (x, y) = (at.right() - 1 - i as i32, place(v));
            let from = before.unwrap_or(y);
            p.fill(rect(x, y.min(from), 1, (y - from).abs() + 1), [color[0], color[1], color[2], 255]);
            before = Some(y);
        }
    }
}

/// The part of the map that is seen, as a white frame on the outline map.
fn draw_view_frame(p: &mut Painter, at: Rect, o: &Outline) {
    let (w, h) = (o.columns(), o.height.max(1) as i32);
    let center = o.place(o.center);
    let (vw, vh) = (o.view.0 as i32 * at.w / w, o.view.1 as i32 * at.h / h);
    let (cx, cy) = (center.0 * at.w / w, center.1 * at.h / h);
    let v = rect(at.x + cx - vw / 2, at.y + cy - vh / 2, vw.min(at.w), vh.min(at.h));
    p.clip(at);
    // The world has no edges: the frame goes on at the other side.
    let copies = [(0, 0), (at.w, 0), (-at.w, 0), (0, at.h), (0, -at.h)];
    for &(dx, dy) in if o.leaning { &copies[..1] } else { &copies } {
        let a = v.moved(dx, dy);
        let c = [255; 4];
        p.fill(rect(a.x, a.y, a.w, 1), c);
        p.fill(rect(a.x, a.bottom() - 1, a.w, 1), c);
        p.fill(rect(a.x, a.y, 1, a.h), c);
        p.fill(rect(a.right() - 1, a.y, 1, a.h), c);
    }
    p.unclip();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slider_parts() {
        let at = rect(10, 10, 132, 26);
        assert_eq!(slider_part(at, 10, 12, 12), Some(SliderPart::Less));
        assert_eq!(slider_part(at, 10, 130, 12), Some(SliderPart::More));
        assert_eq!(slider_part(at, 10, 0, 12), None);
        let value = |x| slider_part(at, 10, x, 20);
        assert_eq!(value(37), Some(SliderPart::Value(0)));
        assert_eq!(value(76), Some(SliderPart::Value(5)));
        assert_eq!(value(115), Some(SliderPart::Value(10)));
    }
}
