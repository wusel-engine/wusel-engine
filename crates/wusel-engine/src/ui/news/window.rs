// SPDX-License-Identifier: GPL-3.0-or-later

//! The window with messages and chat: it looks like the window with the statistics, stands at the lower edge
//! beside the side panel, and always has room for the line somebody writes, so that nothing jumps when they
//! begin. It is taken by its first line and put somewhere else; then there is a button that puts it back, and
//! two presses on that line do the same. Its upper edge and its right one can be pulled: it gets larger or smaller. Whoever has written sees the answer: it stays until its cross is pressed.

use super::*;
use crate::flat::{self, AROUND, BUTTON, CHOSEN, GROUND, INK, Look, NAME, OVER, QUIET};

/// What one writes in, and the rail (as in `statistics.theme` of `wusel-menu`; a test compares them).
const DEEP: [u8; 4] = [0x0b, 0x0e, 0x09, 0xb0];
/// What somebody says, and what the game tells: something is missing, and all else. An attack has a ground of its own.
const SAID: [u8; 3] = [0xe6, 0xe2, 0xd4];
const TOLD: [u8; 3] = [0xd8, 0xd1, 0xb4];
const PLAIN: [u8; 3] = [0xb9, 0xbd, 0xb8];
const FIGHTS: [u8; 4] = [0x5a, 0x1c, 0x1c, 0x99];
/// The time.
const WHEN: [u8; 3] = [0xa5, 0xa0, 0x8b];
/// Behind how much is new in a list, and if an attack is among it.
const NEW: [u8; 4] = [0x2d, 0x4a, 0x34, 0xff];
const ALARM: [u8; 4] = [0x8f, 0x24, 0x24, 0xff];
/// The open list, and the rail.
const OPEN: [u8; 4] = [0x3a, 0x38, 0x20, 0xff];
const GRIP: [u8; 4] = [0x5f, 0x56, 0x36, 0xff];
/// The sign and the word of each sort of message ([`sort_of`]).
const SORTS: [[u8; 3]; KINDS] = [[0xe9, 0xa7, 0x9c], [0xbf, 0xa4, 0x7a], [0x98, 0xa6, 0xad]];
/// Whom a line is for: everybody, the allies, only some.
const TO_ALL: [u8; 3] = [0xa9, 0xa2, 0x84];
const TO_ALLIES: [u8; 3] = [0x8f, 0xcf, 0x7a];
const TO_SOME: [u8; 3] = [0xe8, 0xb4, 0x5a];
const WHITE: [u8; 3] = [255; 3];
/// What stands in the field until somebody writes, and the line in front of whom it is for.
const WAITS: [u8; 3] = [0x8f, 0x90, 0x88];
const RULE: [u8; 4] = [0x5f, 0x56, 0x36, 0xff];

/// On a screen of this height all is as large as it says here.
const USUAL: f32 = 1080.0;
const LETTERS: f32 = 21.0;
const SMALLER: f32 = 18.0;
const LINE_HIGH: f32 = 30.0;
/// So many lines there are on every screen, and where there is no room for them; and so much of its height the window
/// may take, and as the archive; and so much of the width beside the panel.
const LINES: usize = 4;
const FEWEST: usize = 3;
/// The land is seen between it and the edges.
const FREE: f32 = 10.0;
const PART: f32 = 0.42;
const PART_LARGE: f32 = 0.8;
const WIDE: f32 = 0.46;
const NARROW: f32 = 620.0;
/// The column with the names: at least so wide, and at most.
const NAMES: [f32; 2] = [72.0, 150.0];
/// Whom the line is for takes at most this part of the field.
const HEARERS: f32 = 0.36;
/// What a finger needs.
const FINGER: f32 = 44.0;
/// Twice in this time and this close to each other: that was meant.
const TWICE: Duration = Duration::from_millis(450);
const NEAR: f32 = 12.0;

/// Where everything is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Laid {
    k: f32,
    pub all: [f32; 4],
    /// The first line; the buttons are in it, from the right: the cross, the size, and the way back.
    pub head: [f32; 4],
    pub buttons: [[f32; 4]; 3],
    pub rows: [f32; 4],
    pub lines: usize,
    line: f32,
    pub rail: [f32; 4],
    pub write: Option<[f32; 4]>,
}

/// An edge that can be pulled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Edge {
    Top,
    Right,
}

/// `left`: where the panel ends. `large`: it is the archive. `spot`: where somebody has put it, as a part of the way it can go.
/// `drawn`: how large they have drawn it: its part of the room beside the panel, and of the height of the screen.
pub(super) fn lay([w, h]: [f32; 2], left: f32, touch: bool, large: bool, writes: bool, spot: Option<(f32, f32)>, drawn: Option<(f32, f32)>) -> Laid {
    let k = (h / USUAL).clamp(if touch { 0.85 } else { 0.7 }, 1.4);
    let px = |v: f32| (v * k).round();
    let least = |v: f32| if touch { px(v).max(FINGER) } else { px(v) };
    let (pad, line) = (px(14.0), if touch { px(LINE_HIGH).max(ROW_TOUCH) } else { px(LINE_HIGH) });
    let head = px(8.0) + least(36.0);
    let field = if writes { px(10.0) + least(38.0) } else { 0.0 };
    let rest = head + px(6.0) + field + px(12.0);
    let most = h * if large { PART_LARGE } else { PART };
    let fits = ((most - rest) / line).max(0.0) as usize;
    let lines = match drawn {
        _ if large => fits.max(FEWEST),
        None => fits.clamp(FEWEST, LINES),
        Some((_, high)) => {
            let lines = |high: f32| ((high - rest) / line).max(0.0);
            (lines(h * high).round() as usize).clamp(FEWEST, (lines(h * PART_LARGE) as usize).max(FEWEST))
        }
    };
    let apart = px(FREE);
    let free = (w - left - 2.0 * apart).max(1.0);
    let wide = (free * drawn.map_or(WIDE, |d| d.0)).max(px(NARROW)).min(free).round();
    let high = rest + lines as f32 * line;
    let (x, y) = match spot {
        Some((x, y)) => (left + (x * (w - left - wide)).round(), (y * (h - high).max(0.0)).round()),
        None => (left + apart, h - high - apart),
    };
    let side = [least(40.0), least(32.0)];
    let button = |n: f32| [x + wide - pad - (n + 1.0) * side[0] - n * px(8.0), y + px(8.0) + ((head - px(8.0) - side[1]) / 2.0).round(), side[0], side[1]];
    let top = y + head + px(6.0);
    let rail = [x + wide - pad - px(8.0), top, px(8.0), lines as f32 * line];
    let below = top + lines as f32 * line + px(10.0);
    Laid {
        k,
        all: [x, y, wide, high],
        head: [x, y, wide, head],
        buttons: [button(0.0), button(1.0), button(2.0)],
        rows: [x + pad, top, wide - 2.0 * pad - px(22.0), lines as f32 * line],
        lines,
        line,
        rail,
        write: writes.then(|| [x + pad, below, wide - 2.0 * pad, least(38.0)]),
    }
}

fn meet(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
}

/// The part of its way at which a window stands with its corner here.
fn part_of([w, h]: [f32; 2], left: f32, [_, _, wide, high]: [f32; 4], (x, y): (f32, f32)) -> (f32, f32) {
    let part = |at: f32, way: f32| if way > 0.0 { (at / way).clamp(0.0, 1.0) } else { 0.0 };
    (part(x - left, w - left - wide), part(y, h - high))
}

/// Flat signs on 16 by 16, as in the menus: on the buttons, for a choice, and for the sorts of messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Flat {
    Cross,
    Larger,
    Smaller,
    Back,
    Choice,
    Swords,
    Hammer,
    Told,
}

type Stroke = (&'static [(f32, f32)], f32);

fn strokes(sign: Flat) -> &'static [Stroke] {
    match sign {
        Flat::Cross => &[(&[(4.0, 4.0), (12.0, 12.0)], 1.0), (&[(12.0, 4.0), (4.0, 12.0)], 1.0)],
        Flat::Larger => &[(&[(3.0, 13.0), (13.0, 3.0)], 0.9), (&[(8.6, 2.8), (13.2, 2.8), (13.2, 7.4)], 0.9), (&[(7.4, 13.2), (2.8, 13.2), (2.8, 8.6)], 0.9)],
        Flat::Smaller => {
            &[(&[(9.4, 6.6), (13.8, 2.2)], 0.9), (&[(9.2, 2.6), (9.2, 6.8), (13.4, 6.8)], 0.9), (&[(6.6, 9.4), (2.2, 13.8)], 0.9), (&[(6.8, 13.4), (6.8, 9.2), (2.6, 9.2)], 0.9)]
        }
        Flat::Back => &[(&[(3.0, 6.2), (9.6, 6.2), (12.6, 7.4), (13.6, 9.8), (12.6, 12.2), (9.6, 13.2), (5.4, 13.2)], 0.95), (&[(6.2, 2.6), (2.6, 6.2), (6.2, 9.8)], 0.95)],
        Flat::Swords => &[(&[(2.6, 2.6), (13.2, 13.2)], 0.9), (&[(13.4, 2.6), (2.8, 13.2)], 0.9), (&[(2.4, 8.4), (7.6, 13.6)], 1.1), (&[(13.6, 8.4), (8.4, 13.6)], 1.1)],
        Flat::Hammer => &[(&[(4.4, 13.0), (9.6, 6.6)], 1.15), (&[(6.8, 3.4), (12.6, 8.2)], 1.9)],
        Flat::Told => &[(&[(8.0, 7.6), (8.0, 12.6)], 1.5), (&[(8.0, 3.6), (8.0, 3.7)], 1.7)],
        Flat::Choice => &[],
    }
}

/// How far a point is from the sign, negative within.
fn away_from(sign: Flat, at: [f32; 2]) -> f32 {
    if sign == Flat::Choice {
        // (a triangle that points down)
        let side = (at[0] - 8.0).abs() * 0.8 + (at[1] - 12.0) * 0.6;
        return side.max(4.4 - at[1]);
    }
    let far = |a: (f32, f32), b: (f32, f32)| {
        let (ux, uy) = (b.0 - a.0, b.1 - a.1);
        let t = (((at[0] - a.0) * ux + (at[1] - a.1) * uy) / (ux * ux + uy * uy)).clamp(0.0, 1.0);
        (at[0] - a.0 - t * ux).hypot(at[1] - a.1 - t * uy)
    };
    strokes(sign).iter().flat_map(|(l, wide)| l.windows(2).map(move |l| (l[0], l[1], *wide))).map(|(a, b, wide)| far(a, b) - wide).fold(f32::MAX, f32::min)
}

fn sign_picture(sign: Flat, side: u32) -> Vec<u8> {
    let one = 16.0 / side as f32;
    let mut out = Vec::with_capacity((side * side * 4) as usize);
    for n in 0..side * side {
        let at = [n % side, n / side].map(|v| (v as f32 + 0.5) * one);
        out.extend([255, 255, 255, ((0.5 - away_from(sign, at) / one).clamp(0.0, 1.0) * 255.0) as u8]);
    }
    out
}

/// The colour of whom a line is for, if not for everybody.
fn colour_of(to: Audience) -> Option<[u8; 3]> {
    match to {
        Audience::All => None,
        Audience::Allies => Some(TO_ALLIES),
        Audience::One | Audience::Some => Some(TO_SOME),
    }
}

/// The pictures that have been drawn.
#[derive(Default)]
pub(super) struct Pictures {
    boxes: flat::Boxes,
    signs: std::collections::HashMap<(Flat, u32), SpriteRef>,
}

/// A player's colour without its glare.
fn calm(c: [u8; 3]) -> [u8; 3] {
    let grey = light(c);
    c.map(|v| ((f32::from(v) * 0.6 + grey * 0.4) * 0.85).round() as u8)
}

/// A colour that can be read on the dark ground.
fn readable(c: [u8; 3]) -> [u8; 3] {
    let need = ((150.0 - light(c)) / (255.0 - light(c)).max(1.0)).clamp(0.0, 1.0);
    c.map(|v| (f32::from(v) + (255.0 - f32::from(v)) * need).round() as u8)
}

fn light([r, g, b]: [u8; 3]) -> f32 {
    0.3 * f32::from(r) + 0.59 * f32::from(g) + 0.11 * f32::from(b)
}

/// Everything one needs to draw.
struct Pen<'a> {
    gpu: (&'a wgpu::Device, &'a wgpu::Queue),
    cache: &'a mut SpriteCache,
    batch: &'a mut Batch,
}

impl Pen<'_> {
    fn boxed(&mut self, kept: &mut Pictures, look: Look, at: [f32; 4]) {
        kept.boxes.draw(self.gpu, &mut self.cache.atlas, self.batch, look, at, flat::ALL);
    }

    fn sign(&mut self, kept: &mut Pictures, sign: Flat, colour: [u8; 3], [x, y, w, h]: [f32; 4], side: f32) {
        let n = side.round().max(8.0) as u32;
        let s = *kept.signs.entry((sign, n)).or_insert_with(|| self.cache.atlas.add(self.gpu.0, self.gpu.1, n, n, &sign_picture(sign, n), [0.0; 2]));
        let side = n as f32;
        self.batch.push_rect(&s, [(x + (w - side) / 2.0).round(), (y + (h - side) / 2.0).round(), side, side], [colour[0], colour[1], colour[2], 255]);
    }

    /// Words in the middle of the height of a place; where they end.
    fn say(&mut self, text: &mut TextRenderer, words: &str, (px, bold): (f32, bool), colour: [u8; 3], [x, y, h]: [f32; 3]) -> f32 {
        text.write(self.gpu.0, self.gpu.1, &mut self.cache.atlas, self.batch, words, px, bold, colour, [x, y + ((h - px) / 2.0).round()]);
        x + text.wide(words, px, bold)
    }
}

impl News {
    /// It opens for whoever begins to write, and stays.
    pub(super) fn opens_to_write(&mut self) -> bool {
        let opens = self.is_folded();
        if opens {
            self.size = Size::Open;
        }
        opens
    }

    fn put_back(&mut self) {
        (self.spot, self.drawn_to, self.held) = (None, None, None);
        crate::settings::update(|s| (s.chat_spot, s.chat_size) = (None, None));
    }
}

/// Where the columns of a line are, and of the one somebody writes: the time, who it is or what sort of message, the
/// name and the words.
#[derive(Clone, Copy)]
struct Columns {
    time: f32,
    names: f32,
    k: f32,
}

impl Columns {
    fn name(self) -> f32 {
        self.badge() + (34.0 * self.k).round()
    }

    fn when(self) -> f32 {
        (12.0 * self.k).round()
    }

    fn badge(self) -> f32 {
        self.when() + self.time
    }

    fn words(self) -> f32 {
        self.name() + self.names + (14.0 * self.k).round()
    }
}

/// Between two lists.
const BESIDE: f32 = 4.0;

/// How wide the name of a list is with the room around it, and with the number beside it if something is new there.
fn list_wide(name: f32, new: bool, k: f32) -> f32 {
    name + (36.0 * k).round() + if new { (30.0 * k).round() } else { 0.0 }
}

/// Where the number of a player is in a line: its left edge, its upper one and its height.
fn badge_at(columns: Columns, [x, y, high]: [f32; 3]) -> [f32; 4] {
    let side = (24.0 * columns.k).round();
    [x + columns.badge(), y + ((high - side) / 2.0).round(), side, side]
}

/// What the pointer holds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Holds {
    /// The window, this far from its corner.
    Window(f32, f32),
    Rail,
    Edge(Edge),
}

/// Where an edge is taken: a little outside, and not where the buttons and the rail are.
fn edge_of(laid: &Laid, edge: Edge, touch: bool) -> [f32; 4] {
    let [x, y, wide, high] = laid.all;
    let px = |v: f32| (v * laid.k).round();
    let (within, out) = (px(5.0), if touch { FINGER / 2.0 } else { px(6.0) });
    match edge {
        Edge::Top => [x, y - out, wide, out + within],
        Edge::Right => [x + wide - within, y - out, within + out, high + out],
    }
}

impl Ui {
    /// From here on down is its usual place, whether it is there or not: nothing else puts itself there.
    pub(crate) fn news_begin(&self) -> Option<f32> {
        let screen = [self.screen.0 as f32, self.screen.1 as f32];
        let usual = || lay(screen, super::super::edges::WIDTH, self.touch, false, self.news.may_write, None, None);
        self.has_chat().then(usual).map(|l| l.all[1] - (FREE * l.k).round())
    }

    /// The statistics lie here. The window makes room and only its sign is there, until somebody wants to have the
    /// window again. True: they do, and the statistics have to go.
    pub(crate) fn news_below(&mut self, statistics: Option<[f32; 4]>) -> bool {
        self.news.over = statistics;
        let meets = self.has_chat() && statistics.is_some_and(|at| meet(at, self.lay_window().all));
        self.news.wanted &= meets;
        self.news.yields = meets && !self.news.wanted && self.news.held.is_none() && self.news.typing.is_none();
        self.news.wanted
    }

    /// Where a label of this size is that was to be here: beside the statistics, where there is room.
    pub(in crate::ui) fn beside_statistics(&self, [x, y]: [f32; 2], [w, h]: [f32; 2]) -> [f32; 2] {
        match self.news.over {
            Some(at) if meet(at, [x, y, w, h]) && at[0] >= w => [(at[0] - w).floor(), y],
            _ => [x, y],
        }
    }

    fn lay_window(&self) -> Laid {
        let screen = [self.screen.0 as f32, self.screen.1 as f32];
        let lay = |left| lay(screen, left, self.touch, self.news.size == Size::Large, self.news.may_write, self.news.spot, self.news.drawn_to);
        // (beside a wide page of the panel that reaches down so far)
        let usual = lay(super::super::edges::WIDTH);
        lay(self.beside_pages(usual.all[3]))
    }

    /// A press on what only this window has: its first line takes it along.
    pub(super) fn window_press(&mut self, x: f32, y: f32) -> bool {
        let Some(laid) = self.news.laid else { return false };
        let on = |p: Press| self.news.drawn.iter().any(|d| d.1 == p && inside(d.0, (x, y)));
        // (what lies over an edge comes first)
        let edge = [Edge::Top, Edge::Right].into_iter().find(|e| on(Press::Edge(*e)));
        if on(Press::PutBack) {
            self.news.put_back();
        } else if let Some(edge) = edge.filter(|_| !self.news.drawn.iter().any(|d| !matches!(d.1, Press::Edge(_)) && inside(d.0, (x, y)))) {
            self.news.held = Some(Holds::Edge(edge));
        } else if on(Press::Rail) {
            self.news.held = Some(Holds::Rail);
            self.news_pulled(x, y);
        } else if inside(laid.head, (x, y)) && !self.news.drawn.iter().any(|d| inside(d.0, (x, y))) {
            let twice = self.news.pressed.take().is_some_and(|(when, p)| when.elapsed() < TWICE && (x - p.0).hypot(y - p.1) < NEAR);
            if twice {
                self.news.put_back();
            } else {
                self.news.pressed = Some((Instant::now(), (x, y)));
                self.news.held = Some(Holds::Window(x - laid.all[0], y - laid.all[1]));
            }
        } else {
            return false;
        }
        true
    }

    /// The pointer goes on with what it holds. True: it does hold something.
    pub(in crate::ui) fn news_pulled(&mut self, x: f32, y: f32) -> bool {
        let (Some(holds), Some(laid)) = (self.news.held, self.news.laid) else { return false };
        match holds {
            Holds::Window(dx, dy) => {
                // (whoever only presses moves nothing)
                let begun = self.news.pressed.is_some_and(|(_, p)| (x - p.0).hypot(y - p.1) < 4.0);
                if !begun {
                    self.news.pressed = None;
                    let screen = [self.screen.0 as f32, self.screen.1 as f32];
                    self.news.spot = Some(part_of(screen, self.beside_pages(laid.all[3]), laid.all, (x - dx, y - dy)));
                }
            }
            Holds::Rail => {
                let part = ((y - laid.rail[1]) / laid.rail[3].max(1.0)).clamp(0.0, 1.0);
                let most = self.news.rows.saturating_sub(laid.lines);
                self.news.back = ((1.0 - part) * most as f32).round() as usize;
            }
            Holds::Edge(edge) => self.pull_edge(edge, &laid, (x, y)),
        }
        true
    }

    /// The opposite edge stays where it is.
    fn pull_edge(&mut self, edge: Edge, laid: &Laid, (x, y): (f32, f32)) {
        let [at, top, wide, high] = laid.all;
        let screen = [self.screen.0 as f32, self.screen.1 as f32];
        let left = self.beside_pages(high);
        let free = (screen[0] - left - 2.0 * (FREE * laid.k).round()).max(1.0);
        let (wide, high) = match edge {
            Edge::Right => (x.min(screen[0]) - at, high),
            Edge::Top => (wide, top + high - y.max(0.0)),
        };
        // (the archive is as high as it gets: whoever draws at that wants to have another height)
        if edge == Edge::Top && self.news.size == Size::Large {
            self.news.size = Size::Open;
        }
        self.news.drawn_to = Some(((wide / free).clamp(0.05, 1.0), (high / screen[1]).clamp(0.05, 1.0)));
        if self.news.spot.is_some() {
            let now = self.lay_window().all;
            let below = top + laid.all[3];
            self.news.spot = Some(part_of(screen, left, now, (at, below - now[3])));
        }
        // (the next step goes on from here, also before it is drawn again)
        self.news.laid = Some(self.lay_window());
    }

    pub(in crate::ui) fn news_dropped(&mut self) {
        if let Some(Holds::Window(..) | Holds::Edge(_)) = self.news.held.take() {
            self.news.wanted = true;
            let (spot, size, number) = (self.news.spot, self.news.drawn_to, self.news.size.number());
            crate::settings::update(|s| (s.chat_spot, s.chat_size, s.message_bar) = (spot, size, number));
        }
    }

    /// Whom a line was for, in words that stand before what was said, and the room they take. (At most half of it.)
    fn lead_of(&mut self, entry: Entry, room: f32, px: f32) -> (String, f32) {
        let Entry::Talk(n) = entry else { return Default::default() };
        let Some(whom) = self.news.chat[n].whom.clone() else { return Default::default() };
        let whom = self.short_of(&whom, (px, false), room / 2.0);
        let lead = tr!("chat-lead", to = whom.as_str());
        let wide = self.text.wide(&lead, px, false) + (px * 0.5).round();
        (lead, wide)
    }

    /// The words of an entry in lines: all of them begin at the same place, whoever has said it.
    fn window_rows(&mut self, entry: Entry, room: f32, px: f32) -> Vec<Row> {
        let words = match entry {
            Entry::Note(n) => {
                let Msg { text, spots, .. } = &self.script.messages[n];
                if spots.len() > 1 { format!("{text} (×{})", spots.len()) } else { text.clone() }
            }
            Entry::Talk(n) => self.news.chat[n].text.clone(),
        };
        let (mut lead, wide) = self.lead_of(entry, room, px);
        // (whom it was for takes some of the first line)
        const LEAD: char = '\u{1}';
        let letters = &mut self.text;
        // (a long first word gets the next line for itself)
        let first = crate::painter::pieces(words.split(['\n', ' ']).next().unwrap_or_default()).into_iter().next().unwrap_or_default();
        let below = !lead.is_empty() && wide + letters.wide(first, px, false) > room;
        let words = if lead.is_empty() || below { words } else { format!("{LEAD}{words}") };
        let mut lines = crate::painter::wrap(&words, room, |s| match s.strip_prefix(LEAD) {
            Some(s) => wide + letters.wide(s, px, false),
            None => letters.wide(s, px, false),
        });
        if below {
            lines.insert(0, String::new());
        }
        let row = |(i, text): (usize, String)| Row { entry, first: i == 0, lead: std::mem::take(&mut lead), begins: if i == 0 { wide } else { 0.0 }, text: text.trim_start_matches(LEAD).into() };
        lines.into_iter().enumerate().map(row).collect()
    }

    /// What an entry is known by: whether it is a message, when it came, and its words.
    fn told_in(&self, entry: Entry) -> (bool, u32, &str) {
        match entry {
            Entry::Note(n) => (true, self.script.messages[n].tick, &self.script.messages[n].text),
            Entry::Talk(n) => (false, self.news.chat[n].tick, &self.news.chat[n].text),
        }
    }

    /// What stands before the words: who has said it, or what sort of message it is.
    fn heading(&self, entry: Entry) -> String {
        match entry {
            Entry::Talk(n) => {
                let Said { who, named, .. } = &self.news.chat[n];
                who[..*named].to_string()
            }
            Entry::Note(n) => match sort_of(self.script.messages[n].kind) {
                FIGHT => tr!("note-attack"),
                1 => tr!("note-lack"),
                _ => tr!("note-told"),
            },
        }
    }

    /// The column with these names: it never gets narrower, so that nothing jumps.
    fn names_wide(&mut self, all: &[Entry], k: f32) -> f32 {
        let px = (LETTERS * k).round();
        let (least, most) = ((NAMES[0] * k).round(), (NAMES[1] * k).round());
        let known = self.news.names.filter(|n| n.0 == k).map_or(least, |n| n.1);
        // (whoever writes stands below them)
        let own = self.news.writer.clone();
        let names: Vec<String> = all.iter().rev().take(200).map(|e| self.heading(*e)).chain(own).collect();
        let wide = names.iter().map(|name| self.text.wide(name, px, false)).fold(known, f32::max).min(most);
        self.news.names = Some((k, wide));
        wide
    }

    /// Messages nobody has seen yet, and whether one of them is an attack.
    pub(super) fn unseen(&self) -> (usize, bool) {
        let new = || self.script.messages.iter().filter(|m| !m.hidden && !m.done && !m.passing && m.tick > self.news.noted);
        (new().count(), new().any(|m| sort_of(m.kind) == FIGHT))
    }

    /// The window, or as long as it is closed or has nothing to say the sign that opens it.
    pub(super) fn draw_window(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, batch: &mut Batch) {
        let past = self.news.size == Size::Large;
        let tab = self.news.tab;
        let all = self.listed(tab, past);
        self.news.stands |= self.news.typing.is_some() || !all.is_empty();
        self.news.laid = None;
        if self.news.is_folded() || !self.news.stands || self.news.yields {
            return self.draw_opener(gpu, cache, batch);
        }
        if tab != Tab::Notes {
            self.news.read = self.news.chat.len();
        }
        if tab != Tab::Chat {
            self.news.noted = self.script.messages.iter().map(|m| m.tick).max().unwrap_or(0).max(self.news.noted);
        }
        let laid = self.lay_window();
        self.news.laid = Some(laid);
        let k = laid.k;
        let px = |v: f32| (v * k).round();
        let mut kept = std::mem::take(&mut self.news.pictures);
        let mut pen = Pen { gpu, cache, batch };
        let (pointer, touch) = (self.pointer, self.touch);
        let over = |at: [f32; 4]| !touch && inside(at, pointer);
        let docked = self.news.spot.is_none() && self.news.drawn_to.is_none();
        pen.boxed(&mut kept, (px(12.0) as u32, px(2.0).max(1.0) as u32, GROUND, AROUND), laid.all);
        self.news.area = Some(laid.all);
        // (whoever does not see that it can be drawn larger finds a handle in the middle of the edge)
        let edges: &[Edge] = if self.has_boxes() { &[Edge::Top, Edge::Right] } else { &[] };
        for (edge, place) in edges.iter().map(|e| (*e, edge_of(&laid, *e, touch))) {
            let [x, y, wide, high] = laid.all;
            let handle = match edge {
                Edge::Top => [x + ((wide - px(44.0)) / 2.0).round(), y + px(2.0), px(44.0), px(3.0)],
                Edge::Right => [x + wide - px(5.0), y + ((high - px(44.0)) / 2.0).round(), px(3.0), px(44.0)],
            };
            let held = self.news.held == Some(Holds::Edge(edge));
            let colour = if held || over(place) { AROUND } else { GRIP };
            pen.boxed(&mut kept, (1, 0, colour, colour), handle);
            self.news.drawn.push((place, Press::Edge(edge), Some(tr!("window-pull"))));
        }

        // the lists, how much is new in those that are not open, and the buttons
        let (notes, fight) = self.unseen();
        let lists = [
            (Tab::All, tr!("messages-all"), 0, false),
            (Tab::Chat, tr!("messages-chat"), self.news.chat.len().saturating_sub(self.news.read), false),
            (Tab::Notes, tr!("messages-notes"), notes, fight),
        ];
        let high = laid.buttons[0][3];
        let mut from = laid.head[0] + px(14.0);
        for (list, name, new, red) in lists {
            let letters = (px(19.0), true);
            let at = [from, laid.buttons[0][1], list_wide(self.text.wide(&name, letters.0, true), new > 0, k), high];
            if at[0] + at[2] > laid.buttons[2][0] {
                break;
            }
            let open = list == tab;
            if open || over(at) {
                pen.boxed(&mut kept, (px(6.0) as u32, 0, if open { OPEN } else { BUTTON.2 }, [0; 4]), at);
            }
            let end = pen.say(&mut self.text, &name, letters, if open { NAME } else { INK }, [at[0] + px(18.0), at[1], high]);
            if new > 0 {
                let number = if new > 99 { "99".to_string() } else { new.to_string() };
                let side = px(23.0);
                let round = [end + px(8.0), (at[1] + (high - side) / 2.0).round(), side, side];
                let ground = if red { ALARM } else { NEW };
                pen.boxed(&mut kept, ((side / 2.0) as u32, 0, ground, ground), round);
                let wide = self.text.wide(&number, px(15.0), true);
                pen.say(&mut self.text, &number, (px(15.0), true), WHITE, [(round[0] + (side - wide) / 2.0).round(), round[1], side]);
            }
            self.news.drawn.push((at, Press::Tab(list), None));
            from += at[2] + px(BESIDE);
        }
        let size = if past { (Flat::Smaller, Size::Open, tr!("messages-smaller")) } else { (Flat::Larger, Size::Large, tr!("messages-larger")) };
        let buttons = [(Flat::Cross, Press::Size(Size::Folded), None), (size.0, Press::Size(size.1), Some(size.2)), (Flat::Back, Press::PutBack, Some(tr!("window-put-back")))];
        for (at, (sign, press, name)) in laid.buttons.into_iter().zip(buttons) {
            if press == Press::PutBack && docked {
                continue;
            }
            let look = match over(at) {
                true => (OVER.2, BUTTON.3, WHITE),
                false if press == Press::PutBack => (CHOSEN.2, AROUND, NAME),
                false => (BUTTON.2, BUTTON.3, INK),
            };
            pen.boxed(&mut kept, (px(6.0) as u32, 1, look.0, look.1), at);
            pen.sign(&mut kept, sign, look.2, at, px(20.0));
            self.news.drawn.push((at, press, name));
        }

        // the lines, from the last one up, until there are enough
        let [left, top, wide, _] = laid.rows;
        let time = self.text.wide("0:00:00", px(SMALLER), false) + px(20.0);
        let names = self.names_wide(&all, k);
        let columns = Columns { time, names, k };
        let begins = left + columns.words();
        let room = left + wide - begins - px(6.0);
        let (mut rows, mut entries) = (Vec::new(), 0);
        // (who reads older ones goes on reading them: what has come below or gone there counts)
        let mut stood = self.news.stood.take().filter(|_| self.news.back > 0);
        for &entry in all.iter().rev() {
            let buttons = laid.line * if matches!(entry, Entry::Note(_)) { 1.0 } else { 0.0 } + self.eye_of(entry, laid.line);
            let more = self.window_rows(entry, room - buttons, px(LETTERS));
            if let Some(s) = &stood
                && let Some(below) = s.below(self.told_in(entry), rows.len(), more.len())
            {
                self.news.back = (below + self.news.back).saturating_sub(s.back);
                stood = None;
            }
            rows.extend(more.into_iter().rev());
            entries += 1;
            if stood.is_none() && rows.len() > laid.lines + self.news.back {
                break;
            }
        }
        rows.reverse();
        // (of those further up one line each is near enough for the rail)
        self.news.rows = rows.len() + all.len() - entries;
        self.news.back = self.news.back.min(rows.len().saturating_sub(laid.lines));
        if rows.is_empty() {
            pen.say(&mut self.text, &match tab {
                Tab::Chat => tr!("messages-none-said"),
                _ => tr!("messages-none"),
            }, (px(LETTERS), false), QUIET, [left + px(12.0), top, laid.line]);
        }
        let seen = window(rows.len(), self.news.back, laid.lines);
        self.news.stood = rows[..seen.end].last().filter(|_| self.news.back > 0).map(|lowest| {
            let (note, tick, text) = self.told_in(lowest.entry);
            let rest = rows[seen.end..].iter().take_while(|r| r.entry == lowest.entry).count();
            Stood { note, tick, text: text.to_string(), rest, back: self.news.back }
        });
        // (the newest stands at the bottom, close to the line for writing)
        let empty = laid.lines - seen.len();
        for (n, row) in rows[seen].iter().enumerate() {
            let at = [left, top + (empty + n) as f32 * laid.line, wide, laid.line];
            self.draw_window_row(&mut pen, &mut kept, row, at, columns);
        }
        self.draw_rail(&mut pen, &mut kept, &laid);
        if let Some(at) = laid.write {
            self.draw_field(&mut pen, &mut kept, at, columns);
        }
        self.news.pictures = kept;
    }

    fn draw_rail(&mut self, pen: &mut Pen, kept: &mut Pictures, laid: &Laid) {
        let [x, y, w, h] = laid.rail;
        let round = (w / 2.0) as u32;
        let all = self.news.rows.max(laid.lines) as f32;
        let long = (h * laid.lines as f32 / all).max(w * 3.0).min(h);
        let most = self.news.rows.saturating_sub(laid.lines);
        if most > 0 {
            pen.boxed(kept, (round, 0, DEEP, DEEP), laid.rail);
            let down = 1.0 - self.news.back as f32 / most as f32;
            pen.boxed(kept, (round, 0, GRIP, GRIP), [x, (y + (h - long) * down).round(), w, long.round()]);
            // (nobody hits so thin a line)
            self.news.drawn.push(([x - w, y, 3.0 * w, h], Press::Rail, None));
        }
    }

    fn draw_window_row(&mut self, pen: &mut Pen, kept: &mut Pictures, row: &Row, at: [f32; 4], columns: Columns) {
        let k = columns.k;
        let px = |v: f32| (v * k).round();
        let [x, y, w, line] = at;
        let letters = px(LETTERS);
        let badge = badge_at(columns, [x, y, line]);
        let named = x + columns.name();
        let from = x + columns.words();
        let tick = match row.entry {
            Entry::Note(n) => self.script.messages[n].tick,
            Entry::Talk(n) => self.news.chat[n].tick,
        };
        let when = |pen: &mut Pen, text: &mut TextRenderer| pen.say(text, &hms(game_seconds(tick)), (px(SMALLER), false), WHEN, [x + columns.when(), y, line]);
        let name = self.heading(row.entry);
        let name = self.short_of(&name, (letters, false), columns.names);
        let Entry::Note(n) = row.entry else {
            let Entry::Talk(n) = row.entry else { return };
            let Said { by, to, .. } = self.news.chat[n];
            if row.first {
                when(pen, &mut self.text);
                self.draw_who(pen, kept, by, &name, [x, y, line], columns);
            }
            if !row.lead.is_empty() {
                pen.say(&mut self.text, &row.lead, (letters, false), colour_of(to).unwrap_or(TO_ALL), [from, y, line]);
            }
            pen.say(&mut self.text, &row.text, (letters, false), SAID, [from + row.begins, y, line]);
            const SHOWN: Duration = Duration::from_secs(3);
            let copied = self.news.copied.is_some_and(|(c, when)| c == n && when.elapsed() < SHOWN);
            let told = if copied { tr!("messages-copied") } else { tr!("messages-copy") };
            return self.news.drawn.push((at, Press::Said(n), Some(told)));
        };
        let m = &self.script.messages[n];
        let (done, place, sort) = (m.done, m.pos.is_some() || !m.spots.is_empty(), sort_of(m.kind));
        let fights = sort == FIGHT;
        if fights && !done {
            pen.boxed(kept, (px(4.0) as u32, 0, FIGHTS, FIGHTS), at);
        }
        let (away, eye) = ([x + w - line, y, line, line], self.eye_of(row.entry, line));
        let look = [x + w - 2.0 * line, y, line, line];
        let (on, on_away, on_eye) = (inside(at, self.pointer), inside(away, self.pointer), eye > 0.0 && inside(look, self.pointer));
        let colour = match () {
            () if place && on && !on_away && !on_eye => signs::BRIGHT,
            () if done => QUIET,
            () if fights => SAID,
            () if sort == 1 => TOLD,
            () => PLAIN,
        };
        if row.first {
            when(pen, &mut self.text);
            let own = if done { QUIET } else { SORTS[sort] };
            pen.sign(kept, [Flat::Swords, Flat::Hammer, Flat::Told][sort], own, badge, px(20.0));
            pen.say(&mut self.text, &name, (letters, false), own, [named, y, line]);
        }
        pen.say(&mut self.text, &row.text, (letters, false), colour, [from, y, line]);
        self.news.drawn.push((at, Press::Go(n), None));
        if !row.first {
            return;
        }
        if eye > 0.0 {
            let side = (line - 4.0).min(px(24.0));
            let place = [look[0] + ((line - side) / 2.0).floor(), y + ((line - side) / 2.0).floor(), side, side];
            self.news.signs.draw(pen.gpu, pen.cache, pen.batch, Sign::Eye, if on_eye { signs::BRIGHT } else { signs::GOLD }, place);
            self.news.drawn.push((look, Press::Look(n), Some(tr!("ui-view-look"))));
        }
        if self.touch || on {
            pen.sign(kept, Flat::Cross, if on_away { signs::BRIGHT } else { QUIET }, away, px(16.0));
            self.news.drawn.push((away, Press::Away(n), Some(if done { tr!("messages-drop") } else { tr!("messages-away") })));
        }
    }

    /// Who says something: their number in their colour, and their name.
    fn draw_who(&mut self, pen: &mut Pen, kept: &mut Pictures, by: Option<u8>, name: &str, at: [f32; 3], columns: Columns) {
        let px = |v: f32| (v * columns.k).round();
        let badge = badge_at(columns, at);
        let own = calm(by.map_or(signs::PALE, |by| self.worn.rgb(by.saturating_sub(1))));
        pen.boxed(kept, ((badge[2] / 2.0) as u32, 1, [own[0], own[1], own[2], 255], [255, 255, 255, 80]), badge);
        if let Some(by) = by {
            let number = by.to_string();
            let size = (px(if by > 9 { 13.0 } else { 16.0 }), true);
            let wide = self.text.wide(&number, size.0, true);
            let dark = light(own) > 160.0;
            pen.say(&mut self.text, &number, size, if dark { [20, 18, 10] } else { WHITE }, [(badge[0] + (badge[2] - wide) / 2.0).round(), badge[1], badge[3]]);
        }
        pen.say(&mut self.text, name, (px(LETTERS), false), readable(own), [at[0] + columns.name(), at[1], at[2]]);
    }

    /// The line somebody writes; its place is always there. It is like the lines above: the time, who it is, the words.
    fn draw_field(&mut self, pen: &mut Pen, kept: &mut Pictures, at: [f32; 4], columns: Columns) {
        let k = columns.k;
        let px = |v: f32| (v * k).round();
        let writes = self.news.typing.is_some();
        let [x, y, w, h] = at;
        let to = self.news.to.clone();
        let own = to.as_ref().and_then(|t| colour_of(t.1));
        let edge = match own {
            Some([r, g, b]) => [r, g, b, 255],
            None if writes => AROUND,
            None => [AROUND[0], AROUND[1], AROUND[2], 110],
        };
        pen.boxed(kept, (px(6.0) as u32, 1, DEEP, edge), at);
        let letters = px(LETTERS);
        pen.say(&mut self.text, &hms(game_seconds(self.script.tick)), (px(SMALLER), false), WHEN, [x + columns.when(), y, h]);
        let name = self.news.writer.clone().unwrap_or_default();
        let name = self.short_of(&name, (letters, false), columns.names);
        self.draw_who(pen, kept, Some(self.player).filter(|p| *p > 0), &name, [x, y, h], columns);

        // whom it is for, at the right end, if there is a choice
        let mut ends = x + w - px(12.0);
        if let Some((name, _)) = to {
            let size = (px(SMALLER), false);
            let name = self.short_of(&name, size, w * HEARERS);
            let wide = self.text.wide(&name, size.0, false);
            let from = (ends - px(18.0) - wide - px(14.0)).round();
            let place = [from, y, x + w - from, h];
            let colour = if !self.touch && inside(place, self.pointer) { NAME } else { own.unwrap_or(TO_ALL) };
            pen.boxed(kept, (0, 0, RULE, RULE), [from, y + px(9.0), 1.0, h - 2.0 * px(9.0)]);
            let end = pen.say(&mut self.text, &name, size, colour, [from + px(14.0), y, h]);
            pen.sign(kept, Flat::Choice, colour, [end + px(4.0), y, px(14.0), h], px(14.0));
            self.news.drawn.push((place, Press::Hearers, Some(tr!("chat-to-hint"))));
            ends = from - px(10.0);
        }

        // (the words begin where those of all the lines above do)
        let begins = x + columns.words();
        let room = ends - begins;
        match self.news.typing.clone() {
            Some(typed) => {
                let mut cut = 0;
                while self.text.wide(&typed[cut..], letters, false) > room {
                    let Some(c) = typed[cut..].chars().next() else { break };
                    cut += c.len_utf8();
                }
                let end = pen.say(&mut self.text, &typed[cut..], (letters, false), WHITE, [begins, y, h]);
                pen.boxed(kept, (1, 0, [TOLD[0], TOLD[1], TOLD[2], 255], [0; 4]), [end + 2.0, y + ((h - px(22.0)) / 2.0).round(), 2.0, px(22.0)]);
            }
            None => {
                let words = self.short_of(&tr!("messages-write"), (letters, false), room);
                pen.say(&mut self.text, &words, (letters, false), WAITS, [begins, y, h]);
            }
        }
        let key = self.news.key.clone().filter(|_| !self.touch && !writes);
        self.news.drawn.push(([x, y, ends - x, h], Press::Write, key.map(|key| tr!("messages-key", key = key.as_str()))));
    }

    /// As much of a name as there is room for.
    fn short_of(&mut self, name: &str, (px, bold): (f32, bool), room: f32) -> String {
        if self.text.wide(name, px, bold) <= room {
            return name.to_string();
        }
        let mut short = name.to_string();
        while short.pop().is_some() && self.text.wide(&format!("{short}…"), px, bold) > room {}
        format!("{}…", short.trim_end())
    }

    /// The sign that opens the window, with how much is new.
    fn draw_opener(&mut self, gpu: (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, batch: &mut Batch) {
        let (notes, fight) = self.unseen();
        let new = self.news.chat.len().saturating_sub(self.news.read) + notes;
        if new == 0 && self.news.chat.is_empty() && self.script.messages.is_empty() {
            return;
        }
        let height = self.screen.1 as f32;
        let k = (height / USUAL).clamp(0.7, 1.4);
        let px = |v: f32| (v * k).round();
        let side = if self.touch { px(40.0).max(FINGER) } else { px(38.0) };
        let count = if new > 0 { new.to_string() } else { String::new() };
        let beside = if new > 0 { self.text.wide(&count, px(19.0), true) + px(12.0) } else { 0.0 };
        let at = [self.beside_pages(side) + px(FREE), height - side - px(FREE), side + beside, side];
        let lit = !self.touch && inside(at, self.pointer);
        let mut kept = std::mem::take(&mut self.news.pictures);
        let mut pen = Pen { gpu, cache, batch };
        // (nobody misses an attack because the window is closed)
        pen.boxed(&mut kept, (px(8.0) as u32, 1, if fight { ALARM } else { GROUND }, AROUND), at);
        let sign = px(26.0);
        let place = [at[0] + ((side - sign) / 2.0).round(), at[1] + ((side - sign) / 2.0).round(), sign, sign];
        self.news.signs.draw(pen.gpu, pen.cache, pen.batch, Sign::Talk, if lit { signs::BRIGHT } else { signs::GOLD }, place);
        pen.say(&mut self.text, &count, (px(19.0), true), INK, [at[0] + side, at[1], side]);
        self.news.pictures = kept;
        self.news.area = Some(at);
        let size = if self.news.is_folded() { Size::Open } else { self.news.size };
        self.news.drawn.push((at, Press::Size(size), Some(tr!("messages-unfold"))));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREENS: [([f32; 2], bool); 9] = [
        ([800.0, 600.0], false), ([1024.0, 768.0], false), ([1280.0, 720.0], false), ([1920.0, 1080.0], false), ([2560.0, 1080.0], false),
        ([3840.0, 2160.0], false), ([1200.0, 540.0], true), ([1024.0, 460.0], true), ([1920.0, 1080.0], true),
    ];
    const LEFT: f32 = 206.0;

    fn holds(a: [f32; 4], b: [f32; 4]) -> bool {
        b[0] >= a[0] && b[1] >= a[1] && b[0] + b[2] <= a[0] + a[2] && b[1] + b[3] <= a[1] + a[3]
    }

    /// Everything is within the window, nothing covers anything else, and it leaves the land its room.
    #[test]
    fn everything_has_its_place() {
        for (screen, touch) in SCREENS {
            for spot in [None, Some((0.0, 0.0)), Some((0.5, 0.3)), Some((1.0, 1.0))] {
                for (large, writes) in [(false, true), (true, true), (false, false)] {
                    let l = lay(screen, LEFT, touch, large, writes, spot, None);
                    let told = format!("{screen:?} {touch} {large} {writes} {spot:?}: {l:?}");
                    assert!(holds([LEFT, 0.0, screen[0] - LEFT, screen[1]], l.all), "{told}");
                    let parts: Vec<[f32; 4]> = l.buttons.into_iter().chain([l.rows, l.rail]).chain(l.write).collect();
                    for (n, a) in parts.iter().enumerate() {
                        assert!(holds(l.all, *a), "{told}");
                        assert!(parts[..n].iter().all(|b| !meet(*a, *b)), "{told}");
                    }
                    assert!(l.lines >= FEWEST && (large || l.lines <= LINES), "{told}");
                    assert!(l.all[3] <= screen[1] * if large { PART_LARGE } else { 0.5 }, "{told}");
                    if touch {
                        assert!(l.buttons.iter().chain(&l.write).all(|b| b[3] >= FINGER), "{told}");
                    }
                }
            }
        }
        // with a little land around it, and not over much of it
        let l = lay([1920.0, 1080.0], LEFT, false, false, true, None, None);
        assert_eq!((l.lines, l.all[1] + l.all[3], l.all[0]), (4, 1080.0 - FREE, LEFT + FREE));
        assert!((770.0..790.0).contains(&l.all[2]) && l.all[3] < 1080.0 / 4.0, "{l:?}");
    }

    /// It has four lines on every screen with room for them, however large that is; only the archive has more.
    #[test]
    fn four_lines_on_every_screen() {
        for screen in [[1280.0, 720.0], [1920.0, 1080.0], [2560.0, 1440.0], [3440.0, 1440.0], [3840.0, 2160.0]] {
            assert_eq!(lay(screen, LEFT, false, false, true, None, None).lines, 4, "{screen:?}");
            assert!(lay(screen, LEFT, false, true, true, None, None).lines > 8, "{screen:?}");
        }
    }

    /// In every language all lists have a place beside the buttons, with a number each, and what stands in the field has
    /// one beside whom the line is for.
    #[test]
    fn words_of_every_language_fit() {
        let mut text = TextRenderer::new().unwrap();
        for (lang, ftl) in crate::tr::CATALOGS {
            let mut words = crate::tr::Catalogs::new(lang);
            words.add(lang, ftl).unwrap();
            for (screen, touch) in SCREENS {
                let l = lay(screen, LEFT, touch, false, true, Some((0.5, 0.5)), None);
                let px = |v: f32| (v * l.k).round();
                let lists = [("messages-all", false), ("messages-chat", true), ("messages-notes", true)];
                let wide: f32 = lists.iter().map(|(key, new)| list_wide(text.wide(&words.text(key), px(19.0), true), *new, l.k) + px(BESIDE)).sum();
                assert!(l.head[0] + px(14.0) + wide <= l.buttons[2][0], "{lang} {screen:?}: the lists take {wide}");
                let time = text.wide("0:00:00", px(SMALLER), false) + px(20.0);
                let columns = Columns { time, names: text.wide("Bernadette", px(LETTERS), false), k: l.k };
                let field = l.write.unwrap()[2];
                for to in ["chat-for-all", "chat-for-allies"] {
                    let to = text.wide(&words.text(to), px(SMALLER), false);
                    assert!(to <= field * HEARERS, "{lang} {screen:?}");
                    let room = field - columns.words() - to - px(12.0 + 18.0 + 14.0 + 10.0) - 1.0;
                    let write = text.wide(&words.text("messages-write"), px(LETTERS), false);
                    assert!(write <= room, "{lang} {screen:?}: {write} in {room}");
                }
            }
        }
    }

    /// Whom a line was for stands before the words and takes some of the first line, however long the name is.
    #[test]
    fn whom_a_line_was_for() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        let mut ui = Ui::new(&dir, 0, rules.names()).unwrap();
        let said = "There are two donkeys on their way to you, please send them back when you have the iron";
        for (n, (who, to)) in [("Bernd", Audience::All), ("Bernd (to you)", Audience::One), ("Bernd (to somebody with a name that is much longer than the line)", Audience::One)].into_iter().enumerate() {
            ui.stage(who, 2, to, said);
            let (room, px) = (300.0, 21.0);
            let rows = ui.window_rows(Entry::Talk(n), room, px);
            assert!(rows.len() > 1 && rows.iter().all(|r| r.begins + ui.text.wide(&r.text, px, false) <= room));
            assert_eq!(rows.iter().map(|r| r.text.as_str()).collect::<Vec<_>>().join(" "), said);
            assert_eq!((rows[0].lead.is_empty(), rows[0].begins == 0.0), (n == 0, n == 0));
            assert!(rows[1..].iter().all(|r| r.lead.is_empty() && r.begins == 0.0));
        }
        // a first word that has no room beside it stands below
        let (room, px, link) = (300.0, 21.0, "example.org/ironandcoal");
        ui.stage("Bernd (to somebody with a long name)", 2, Audience::One, &format!("{link} there"));
        let rows = ui.window_rows(Entry::Talk(3), room, px);
        assert!(rows[0].begins + ui.text.wide(link, px, false) > room && ui.text.wide(link, px, false) <= room);
        assert!(!rows[0].lead.is_empty() && rows[0].text.is_empty() && rows[1].text.starts_with(link) && rows[1].begins == 0.0);
    }

    /// It stands where somebody has put it, in a window of another size, too.
    /// The statistics lie over it: its sign is there, until somebody presses that, writes, or puts the window there.
    #[test]
    fn it_makes_room_for_the_statistics() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        let mut ui = Ui::new(&dir, 0, rules.names()).unwrap();
        (ui.news.spot, ui.news.may_write) = (None, true);
        ui.screen = (1920, 1080);
        ui.news.size = Size::Open;
        let [large, small] = [[350.0, 116.0, 1504.0, 890.0], [1290.0, ui.news_begin().unwrap() - 365.0, 620.0, 365.0]];
        assert!(!ui.news_below(Some(small)) && !ui.news.yields, "there is room for both");
        assert!(!ui.news_below(Some(large)) && ui.news.yields);
        ui.size_news(Size::Open);
        assert!(ui.news_below(Some(large)) && !ui.news.yields);
        // (they are gone, and come again)
        assert!(!ui.news_below(None) && !ui.news_below(Some(large)) && ui.news.yields);
        ui.hear(0, Vec::new(), Some(""), None, Some("Anna".into()));
        assert!(ui.news_below(Some(large)) && !ui.news.yields);
        // a label goes to the left of them where it can
        assert_eq!(ui.beside_statistics([72.0, 317.0], [316.0, 156.0]), [34.0, 317.0]);
        assert_eq!(ui.beside_statistics([20.0, 317.0], [316.0, 156.0]), [20.0, 317.0]);
        ui.news_below(None);
        assert_eq!(ui.beside_statistics([72.0, 317.0], [316.0, 156.0]), [72.0, 317.0]);
    }

    #[test]
    fn it_is_put_somewhere_and_back() {
        for (screen, touch) in SCREENS {
            let docked = lay(screen, LEFT, touch, false, true, None, None);
            let at = (LEFT + 40.0, 30.0);
            let moved = lay(screen, LEFT, touch, false, true, Some(part_of(screen, LEFT, docked.all, at)), None);
            assert!((moved.all[0] - at.0).abs() <= 1.0 && (moved.all[1] - at.1).abs() <= 1.0, "{moved:?}");
            assert_eq!(moved.all[2..], docked.all[2..]);
            for far in [(-500.0, -500.0), (9000.0, 9000.0)] {
                let l = lay(screen, LEFT, touch, false, true, Some(part_of(screen, LEFT, docked.all, far)), None);
                assert!(holds([LEFT, 0.0, screen[0] - LEFT, screen[1]], l.all), "{l:?}");
            }
        }
    }

    /// It gets as large as somebody draws it, never over the panel or out of the screen, and with every line whole.
    #[test]
    fn drawn_larger_and_smaller() {
        for (screen, touch) in SCREENS {
            for size in [(0.05, 0.05), (0.5, 0.3), (0.8, 0.6), (1.0, 1.0)] {
                for spot in [None, Some((1.0, 1.0)), Some((0.0, 0.0))] {
                    let l = lay(screen, LEFT, touch, false, true, spot, Some(size));
                    assert!(holds([LEFT, 0.0, screen[0] - LEFT, screen[1]], l.all), "{size:?} {spot:?}: {l:?}");
                    assert!(l.lines >= FEWEST && l.rows[3] == l.lines as f32 * l.line, "{l:?}");
                    for edge in [Edge::Top, Edge::Right] {
                        let at = edge_of(&l, edge, touch);
                        assert!(!l.buttons.iter().chain(&l.write).any(|b| meet(at, *b)), "{edge:?} {l:?}");
                    }
                }
            }
        }
        assert!(lay([1920.0, 1080.0], LEFT, false, false, true, None, Some((1.0, 0.8))).lines > 20);
        // somebody draws at the upper edge: the lower one stays, wherever the window is
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        let mut ui = Ui::new(&dir, 0, rules.names()).unwrap();
        (ui.screen, ui.news.size) = ((1920, 1080), Size::Open);
        for spot in [None, Some((0.5, 0.5))] {
            (ui.news.spot, ui.news.drawn_to) = (spot, None);
            let before = ui.lay_window();
            ui.pull_edge(Edge::Top, &before, (0.0, before.all[1] - 200.0));
            let after = ui.news.laid.unwrap();
            assert!(after.lines > before.lines && after.all[0] == before.all[0] && after.all[2] == before.all[2], "{after:?}");
            assert!((after.all[1] + after.all[3] - before.all[1] - before.all[3]).abs() <= 1.0, "{after:?}");
            ui.pull_edge(Edge::Right, &after, (after.all[0] + after.all[2] + 100.0, 0.0));
            let wider = ui.news.laid.unwrap().all;
            assert!((wider[2] - after.all[2] - 100.0).abs() <= 1.0 && (wider[0] - after.all[0]).abs() <= 1.0, "{wider:?}");
        }
        ui.news.put_back();
        assert_eq!((ui.news.spot, ui.news.drawn_to), (None, None));
    }

    /// Its first line takes it along, two presses bring it back, and the lists in that line can still be chosen.
    #[test]
    fn taken_by_its_first_line() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        let mut ui = Ui::new(&dir, 0, rules.names()).unwrap();
        ui.screen = (1920, 1080);
        ui.news.spot = None;
        let laid = ui.lay_window();
        let list = [laid.all[0] + 10.0, laid.head[1] + 5.0, 80.0, 30.0];
        ui.news.laid = Some(laid);
        ui.news.drawn = vec![(list, Press::Tab(Tab::Chat), None), (laid.rail, Press::Rail, None)];
        assert!(!ui.window_press(list[0] + 5.0, list[1] + 5.0), "a list is chosen, not the window taken");
        let (x, y) = (laid.head[0] + 400.0, laid.head[1] + 10.0);
        assert!(ui.window_press(x, y) && ui.news_pulled(x + 2.0, y));
        assert_eq!(ui.news.spot, None, "a press moves nothing");
        assert!(ui.news_pulled(x + 100.0, y - 300.0));
        let moved = ui.lay_window().all;
        assert!((moved[0] - laid.all[0] - 100.0).abs() <= 1.0 && (moved[1] - laid.all[1] + 300.0).abs() <= 1.0, "{moved:?}");
        ui.news.held = None;
        for _ in 0..2 {
            assert!(ui.news.spot.is_some() && ui.window_press(x, y));
        }
        assert_eq!((ui.news.spot, ui.news.held), (None, None));
        // the rail: at its upper end is what was first
        ui.news.rows = 50;
        assert!(ui.window_press(laid.rail[0] + 1.0, laid.rail[1] + 1.0));
        assert!(ui.news.back >= 49 - laid.lines && ui.news_pulled(0.0, 1080.0));
        assert_eq!(ui.news.back, 0);
    }

    #[test]
    fn it_looks_like_the_statistics() {
        let theme = include_str!("../../../../wusel-menu/src/statistics.theme");
        let deep = DEEP.map(|v| format!("{v:02x}")).concat();
        assert!(theme.lines().any(|l| l.starts_with("strip.fill ") && l.ends_with(&deep)));
    }

    /// No sign is cut off, and at the size they are shown no two look alike.
    #[test]
    fn signs_are_different() {
        const ALL: [Flat; 8] = [Flat::Cross, Flat::Larger, Flat::Smaller, Flat::Back, Flat::Choice, Flat::Swords, Flat::Hammer, Flat::Told];
        for side in [14, 16, 20, 28] {
            let seen = |s: Flat| sign_picture(s, side).chunks(4).map(|p| p[3] > 127).collect::<Vec<_>>();
            for (n, sign) in ALL.into_iter().enumerate() {
                let one = seen(sign);
                assert!((0..side).all(|i| !one[(i * side) as usize] && !one[(i * side + side - 1) as usize]), "{sign:?} {side}");
                assert!(one.iter().filter(|s| **s).count() > (side * side / 12) as usize, "{sign:?} {side}");
                for other in &ALL[..n] {
                    let differ = one.iter().zip(seen(*other)).filter(|(a, b)| **a != *b).count();
                    assert!(differ > (side * side / 12) as usize, "{sign:?} {other:?} {side}: {differ}");
                }
            }
        }
    }

    #[test]
    fn names_can_be_read() {
        for c in [[0, 0, 0], [40, 40, 200], [226, 30, 30], [255, 255, 255], [250, 220, 40]].into_iter().flat_map(|c| [c, calm(c)]) {
            assert!(light(readable(c)) >= 148.0, "{c:?}");
        }
        assert_eq!(readable([255, 210, 60]), [255, 210, 60]);
    }
}
