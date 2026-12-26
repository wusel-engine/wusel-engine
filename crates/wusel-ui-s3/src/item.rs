//! The controls. A page is a list of [`Item`]s, made anew from the game's
//! state whenever it is needed; what a control does is an [`Act`].

use crate::{
    curves,
    game::{Action, Color, Good, Setting, Standing},
    geom::{Rect, rect},
    look::{Font, Look, Pic, Size},
    pages::{Mode, Page},
    paint::{self, Align, CYAN, GREY, Painter, WHITE, YELLOW},
};
use std::sync::Arc;
use wusel_formats_s3::contents::{PictureRef, ui};

/// What pressing a control does.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Act {
    #[default]
    Nothing,
    Game(Action),
    All(Vec<Act>),
    Show(Page),
    /// Back to the page before.
    Close,
    /// Part of a page that is folded into a small view.
    Fold(usize),
    /// Chooses a good for the other controls of the page.
    Good(Good),
    /// First row that is shown.
    First(usize),
    /// Goods in this order, the most urgent first.
    Order(Vec<Good>),
    /// The next click on the map is for this.
    Mode(Mode),
    /// Leaves that again.
    NoMode,
    /// Shows a message: its number.
    Message(u32),
    /// Where the view was before the message.
    Return,
    /// Land, settlers and buildings on the small map.
    MapLand,
    MapSettlers,
    MapBuildings,
    /// The next size of the large map.
    Enlarge,
    /// Opens or closes the list of what the bar over the land can count.
    Counting,
    /// Opens or closes the line about how much shall lie in stock.
    Targets,
    /// The soldiers by rank instead of the recruits, and back.
    Ranks,
    /// Begins to write to the other players.
    Write,
    Letter(char),
    Erase,
    Send,
}

/// A button is one of the game's pictures, or words on stone.
#[derive(Debug, Clone, Default)]
pub struct Button {
    pub pic: Option<Pic>,
    /// How far the picture lies from the middle, in pixels of the largest panel.
    pub off_middle: (i32, i32),
    pub label: String,
    /// A frame around it: what is chosen.
    pub mark: Option<Pic>,
    /// Darker: switched off, but can be pressed.
    pub dark: bool,
    /// Small, in the lower right corner, or in the upper one above a name.
    pub note: String,
    /// Beside the picture in a building menu: how many there are, and above that how many are
    /// being built.
    pub counts: Option<(u32, u32)>,
    /// Small, on the lower part of the picture, in two lines if need be.
    pub name: String,
    pub dot: Option<Pic>,
    /// Without stone behind the words.
    pub plain: bool,
    /// Pressed in: what the page shows.
    pub on: bool,
}

#[derive(Debug, Clone)]
pub enum Kind {
    Button(Button),
    /// A blue bar that is set by clicking into it.
    Bar { value: u8, setting: Setting },
    /// A bar the player cannot change, with the original's shading.
    Meter { percent: u8 },
    Text { text: String, font: Font, align: Align, color: Color, wrap: bool },
    /// Pictures over each other at their anchors, in the middle of the item.
    House { pics: Vec<Pic> },
    Pic { pic: Pic },
    /// How much there is of something, in a bar; `on`: in a list to choose from, and whether it is
    /// chosen.
    Count { pic: Pic, n: u32, on: Option<bool> },
    List { rows: Vec<(String, String)>, first: usize, picked: usize },
    Edit { text: String },
    /// Made per minute, the present last.
    Chart { values: Vec<u32> },
    /// One of the courses, with a mark at a second of the match.
    Curves { of: Arc<Standing>, course: usize, moment: Option<u32> },
    /// The table at the end of the match.
    Table(Box<Table>),
    Map,
}

impl Kind {
    /// Does something when it is let go.
    pub fn is_button(&self) -> bool {
        matches!(self, Self::Button(_) | Self::Count { .. })
    }
}

#[derive(Debug, Clone, Default)]
pub struct Table {
    pub head: Vec<String>,
    pub rows: Vec<(Color, Vec<String>)>,
    /// Right edges of the columns, from the item's left.
    pub columns: Vec<i32>,
    /// Height of the head, and of a row.
    pub head_height: i32,
    pub row_height: i32,
}

#[derive(Debug, Clone)]
pub struct Item {
    pub at: Rect,
    pub kind: Kind,
    /// Shown while the pointer or the choice is on it.
    pub tip: String,
    pub act: Act,
    /// Closed to input and painted darker.
    pub off: bool,
    /// A number that the mouse wheel changes here, and its value.
    pub number: Option<(Setting, u16)>,
}

impl Item {
    pub fn new(at: Rect, kind: Kind) -> Self {
        Self { at, kind, tip: String::new(), act: Act::Nothing, off: false, number: None }
    }

    pub fn tip(mut self, tip: impl Into<String>) -> Self {
        self.tip = tip.into().replace('\n', " ");
        self
    }

    pub fn act(mut self, act: Act) -> Self {
        self.act = act;
        self
    }

    pub fn off_if(mut self, off: bool) -> Self {
        self.off = off;
        self
    }

    /// Whether the player can use it.
    pub fn is_live(&self) -> bool {
        !self.off
            && match &self.kind {
                kind if kind.is_button() => self.act != Act::Nothing,
                Kind::Bar { .. } | Kind::Map | Kind::Edit { .. } | Kind::Curves { .. } => true,
                Kind::List { rows, .. } => !rows.is_empty(),
                _ => false,
            }
    }

    pub fn mark_if(mut self, marked: bool, mark: Pic) -> Self {
        if let (true, Kind::Button(b)) = (marked, &mut self.kind) {
            b.mark = Some(mark);
        }
        self
    }

    pub fn note(mut self, note: String) -> Self {
        if let Kind::Button(b) = &mut self.kind {
            b.note = note;
        }
        self
    }

    /// The picture lies that far from the middle, in pixels of the largest panel.
    pub fn off_middle(mut self, by: (i32, i32)) -> Self {
        if let Kind::Button(b) = &mut self.kind {
            b.off_middle = by;
        }
        self
    }

    pub fn counts(mut self, done: u32, sites: u32) -> Self {
        if let Kind::Button(b) = &mut self.kind {
            b.counts = (done + sites > 0).then_some((done, sites));
        }
        self
    }

    pub fn name(mut self, name: String) -> Self {
        if let Kind::Button(b) = &mut self.kind {
            b.name = name;
        }
        self
    }

    pub fn dot(mut self, dot: Option<Pic>) -> Self {
        if let Kind::Button(b) = &mut self.kind {
            b.dot = dot;
        }
        self
    }

    /// Only the words, or only something to press.
    pub fn plain(mut self) -> Self {
        if let Kind::Button(b) = &mut self.kind {
            b.plain = true;
        }
        self
    }

    pub fn number(mut self, setting: Setting, now: u16) -> Self {
        self.number = Some((setting, now));
        self
    }

    pub fn dark_if(mut self, dark: bool) -> Self {
        if let Kind::Button(b) = &mut self.kind {
            b.dark = dark;
        }
        self
    }

    pub fn on_if(mut self, on: bool) -> Self {
        if let Kind::Button(b) = &mut self.kind {
            b.on = on;
        }
        self
    }

    pub fn font(mut self, new: Font) -> Self {
        if let Kind::Text { font, .. } = &mut self.kind {
            *font = new;
        }
        self
    }

    pub fn left(self) -> Self {
        self.align(Align::Left)
    }

    pub fn align(mut self, new: Align) -> Self {
        if let Kind::Text { align, .. } = &mut self.kind {
            *align = new;
        }
        self
    }

    pub fn color(mut self, new: Color) -> Self {
        if let Kind::Text { color, .. } = &mut self.kind {
            *color = new;
        }
        self
    }

    pub fn wrap(mut self) -> Self {
        if let Kind::Text { wrap, .. } = &mut self.kind {
            *wrap = true;
        }
        self
    }
}

pub fn button(at: Rect, pic: Pic, tip: &str, act: Act) -> Item {
    Item::new(at, Kind::Button(Button { pic: Some(pic), ..Button::default() })).tip(tip).act(act)
}

/// Words on stone. The game has two widths of such buttons: 72 and 144.
pub fn words(at: Rect, label: &str, act: Act) -> Item {
    Item::new(at, Kind::Button(Button { label: label.replace('\n', " "), ..Button::default() })).act(act)
}

/// Headline in the middle of `at`.
pub fn title(at: Rect, text: impl Into<String>) -> Item {
    let (text, font, align) = (text.into(), Font::Title, Align::Center);
    Item::new(at, Kind::Text { text, font, align, color: WHITE, wrap: false })
}

/// Plain text in the middle of `at`.
pub fn text(at: Rect, text: impl Into<String>) -> Item {
    title(at, text).font(Font::Text)
}

/// `font`, or a smaller one if `text` is too long for it.
pub(crate) fn fitting(look: &Look, font: Font, size: Size, text: &str, width: i32) -> Font {
    let fits = |f: &Font| look.width(*f, size, text) <= width;
    let smaller = [Font::Title, Font::Text, Font::Small];
    smaller.into_iter().skip(font as usize).find(fits).unwrap_or(Font::Small)
}

/// Whether every word fits into a line, except in the languages that have no spaces.
fn words_whole(look: &Look, font: Font, size: Size, text: &str, width: i32) -> bool {
    text.split(' ').all(|word| look.width(font, size, word) <= width || word.chars().any(|c| c as u32 >= 0x3000))
}

/// The name on a picture in one line or two, in the smallest letters if need be.
pub(crate) fn name_lines(look: &Look, size: Size, name: &str, width: i32) -> (Font, Vec<String>) {
    for font in [Font::Small, Font::Tiny] {
        let lines = look.wrap(font, size, name, width);
        if lines.len() <= 2 && words_whole(look, font, size, name, width) {
            return (font, lines);
        }
    }
    (Font::Tiny, vec![look.shorten(Font::Tiny, size, name, width)])
}

/// `text` in one line, in a smaller font if need be; what is still too long
/// gets two lines if there is room for them, or is cut off.
pub(crate) fn line(look: &Look, font: Font, size: Size, text: &str, width: i32, height: i32) -> (Font, Vec<String>) {
    let font = fitting(look, font, size, text, width);
    if look.width(font, size, text) > width {
        let two = look.wrap(font, size, text, width);
        // Nothing but the empty rows of the letters lies outside.
        if two.len() == 2 && words_whole(look, font, size, text, width) && 2 * look.height(font, size) <= height + 6 {
            return (font, two);
        }
    }
    (font, vec![look.shorten(font, size, text, width)])
}

/// Lines for `text` in `at`, in a smaller font if they are too many.
pub(crate) fn wrapped(look: &Look, font: Font, size: Size, text: &str, at: Rect) -> (Font, Vec<String>) {
    let mut lines = Vec::new();
    for smaller in [Font::Title, Font::Text, Font::Small].into_iter().skip(font as usize) {
        lines = look.wrap(smaller, size, text, at.w);
        if lines.len() as i32 * look.height(smaller, size) <= at.h {
            return (smaller, lines);
        }
    }
    (Font::Small, lines)
}

/// The value for a pointer at `x` in a bar at `at`.
pub fn bar_value(at: Rect, x: i32) -> u8 {
    // The filling lies inside the frame of the picture.
    let (from, to) = bar_room(at);
    (((x - from) * 100 + (to - from) / 2) / (to - from).max(1)).clamp(0, 100) as u8
}

/// Where a bar's filling begins and ends. From JSettlers.
fn bar_room(at: Rect) -> (i32, i32) {
    let edge = (at.w * 7 / 100).max(2);
    (at.x + edge, at.right() - edge)
}

/// Height of a row in a list.
pub fn row_height(look: &Look, size: Size) -> i32 {
    2 * look.height(Font::Text, size) + 4
}

pub fn visible_rows(look: &Look, size: Size, at: Rect) -> usize {
    ((at.h - 4) / row_height(look, size)).max(1) as usize
}

/// How a control is touched at the moment.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Touch {
    pub over: bool,
    pub down: bool,
}

pub fn draw(p: &mut Painter, item: &Item, touch: Touch) {
    let at = item.at;
    let (over, down) = (touch.over && !item.off, touch.over && touch.down && !item.off);
    match &item.kind {
        Kind::Button(b) => draw_button(p, at, b, item.off, over, down),
        Kind::Bar { value, .. } => {
            let (from, to) = bar_room(at);
            let inner = rect(from, at.y + at.h / 4, (to - from) * *value as i32 / 100, at.h - at.h / 4 * 2);
            p.fill(inner, [CYAN[0], CYAN[1], CYAN[2], 255]);
            p.stretched(Pic::File(ui::BAR.sized(p.size as u8)), at, [255; 4]);
        }
        Kind::Meter { percent } => {
            let room = at.inset(1);
            let percent = (*percent).min(100) as i32;
            let filled = room.w * percent / 100;
            // From dark to light; what is full is light all over.
            for x in 0..filled {
                let k = if percent == 100 { 255 } else { 40 + 215 * x / room.w.max(1) };
                let c = CYAN.map(|v| (v as i32 * k / 255) as u8);
                p.fill(rect(room.x + x, room.y, 1, room.h), [c[0], c[1], c[2], 255]);
            }
            p.frame(at, 1, WHITE);
        }
        Kind::Text { text, font, align, color, wrap } => {
            let (font, lines) = if *wrap {
                wrapped(p.look, *font, p.size, text, at)
            } else {
                line(p.look, *font, p.size, &text.replace('\n', " "), at.w, at.h)
            };
            let high = p.look.height(font, p.size);
            // Longer texts begin at the top.
            let all = high * lines.len() as i32;
            let mut y = if *wrap { at.y } else { at.y + (at.h - all).div_euclid(2) };
            let x = match align {
                Align::Left => at.x,
                Align::Center => at.x + at.w / 2,
                Align::Right => at.right(),
            };
            let color = if item.off { GREY } else { *color };
            for text in lines {
                p.text(font, &text, x, y, *align, color);
                y += high;
            }
        }
        Kind::House { pics } => {
            // The anchor so that everything is in the middle.
            let mut all = Rect::default();
            for pic in pics {
                let s = p.look.size(*pic);
                all = all.around(rect(s.ox, s.oy, s.w, s.h));
            }
            let (x, y) = (at.x + (at.w - all.w) / 2 - all.x, at.y + (at.h - all.h) / 2 - all.y);
            // Castles are larger than the page of the smallest panel.
            p.clip(at);
            pics.iter().for_each(|pic| p.anchored(*pic, x, y));
            p.unclip();
        }
        Kind::Pic { pic } => p.centered(*pic, at, [255; 4]),
        Kind::Count { pic, n, on } => {
            if over {
                p.fill(at, [255, 255, 255, 40]);
            }
            let number = n.to_string();
            match on {
                None => {
                    let side = at.h - 3;
                    p.fitted(*pic, rect(at.x + 2, at.y + 1, side, side), [255; 4]);
                    let y = at.y + (at.h - p.look.height(Font::Text, p.size)) / 2;
                    p.text(Font::Text, &number, at.x + side + 4, y, Align::Left, WHITE);
                }
                Some(on) => {
                    if *on {
                        p.fill(at.inset(1), [0, 90, 100, 255]);
                        p.frame(at.inset(1), 1, CYAN);
                    }
                    let line = p.look.height(Font::Small, p.size);
                    let shade = if *on { [255; 4] } else { [150, 150, 150, 255] };
                    p.fitted(*pic, rect(at.x + 3, at.y + 2, at.w - 6, at.h - line - 4), shade);
                    p.text(Font::Small, &number, at.x + at.w / 2, at.bottom() - line - 2, Align::Center, if *on { WHITE } else { GREY });
                }
            }
        }
        Kind::List { rows, first, picked } => {
            p.fill(at, [0, 0, 0, 120]);
            let h = row_height(p.look, p.size);
            let line = p.look.height(Font::Text, p.size);
            for (i, (name, more)) in rows.iter().enumerate().skip(*first).take(visible_rows(p.look, p.size, at)) {
                let y = at.y + 2 + (i - first) as i32 * h;
                let row = rect(at.x + 2, y, at.w - 4, h);
                if i == *picked {
                    p.fill(row, [0, 90, 100, 255]);
                }
                let color = if i == *picked { YELLOW } else { WHITE };
                let name = p.look.shorten(Font::Text, p.size, name, row.w - 6);
                p.text(Font::Text, &name, row.x + 3, y + 1, Align::Left, color);
                let more = p.look.shorten(Font::Small, p.size, more, row.w - 6);
                p.text(Font::Small, &more, row.x + 3, y + 1 + line, Align::Left, GREY);
            }
        }
        Kind::Edit { text } => {
            p.fill(at, [0, 0, 0, 160]);
            p.frame(at, 1, GREY);
            // The end of a long text is what the player types at.
            let mut shown = text.as_str();
            while p.look.width(Font::Text, p.size, shown) > at.w - 12 {
                let mut rest = shown.chars();
                rest.next();
                shown = rest.as_str();
            }
            let line = p.look.height(Font::Text, p.size);
            let y = at.y + (at.h - line) / 2;
            p.text(Font::Text, shown, at.x + 5, y, Align::Left, WHITE);
            let x = at.x + 6 + p.look.width(Font::Text, p.size, shown);
            p.fill(rect(x, y, 1, line), [WHITE[0], WHITE[1], WHITE[2], 255]);
        }
        Kind::Chart { values } => draw_chart(p, at, values),
        Kind::Curves { of, course, moment } => {
            if let Some(c) = of.courses.get(*course) {
                curves::draw(p, at, c, *moment);
            }
        }
        Kind::Table(t) => {
            let mut left = 0;
            let cell = |p: &mut Painter, text: &str, from: i32, to: i32, y: i32, h: i32, color, first: bool| {
                let font = fitting(p.look, Font::Text, p.size, text, to - from - 6);
                let text = p.look.shorten(font, p.size, text, to - from - 6);
                let y = at.y + y + (h - p.look.height(font, p.size)) / 2;
                let (x, align) = if first { (from + 6, Align::Left) } else { ((from + to) / 2, Align::Center) };
                p.text(font, &text, at.x + x, y, align, color);
            };
            for (i, right) in t.columns.iter().enumerate() {
                let head = t.head.get(i).map_or("", String::as_str);
                // (two lines where there is room for them)
                let high = p.look.height(Font::Small, p.size);
                let two = 2 * high <= t.head_height && i > 0;
                match line(p.look, Font::Text, p.size, head, *right - left - 6, t.head_height) {
                    (Font::Small, lines) if two && lines.len() > 1 => {
                        for (n, part) in lines.iter().enumerate() {
                            let y = at.y + t.head_height / 2 + (n as i32 - 1) * high;
                            p.text(Font::Small, part, at.x + (left + *right) / 2, y, Align::Center, WHITE);
                        }
                    }
                    _ => cell(p, head, left, *right, 0, t.head_height, WHITE, i == 0),
                }
                for (n, (color, values)) in t.rows.iter().enumerate() {
                    let y = t.head_height + 4 + n as i32 * t.row_height;
                    let color = if i == 0 { *color } else { WHITE };
                    let value = values.get(i).map_or("", String::as_str);
                    cell(p, value, left, *right, y, t.row_height, color, i == 0);
                }
                left = *right;
            }
        }
        Kind::Map => {}
    }
}

/// Room for the words on a button.
pub(crate) fn label_width(at: Rect, plain: bool) -> i32 {
    if plain { at.w } else { at.w - 6 }
}

fn draw_button(p: &mut Painter, at: Rect, b: &Button, off: bool, over: bool, down: bool) {
    let shade = if off || b.dark {
        [90, 90, 90, 255]
    } else if down || b.on {
        [170, 170, 170, 255]
    } else {
        [255; 4]
    };
    let by = down as i32;
    if b.pic.is_none() && !b.plain {
        let half = at.w < p.size.px(120);
        let stone = PictureRef::gui(3, if half { 333 } else { 324 });
        p.stretched(Pic::File(stone.sized(p.size as u8)), at, shade);
    }
    if let Some(pic) = b.pic {
        let (x, y) = (p.size.of_large(b.off_middle.0), p.size.of_large(b.off_middle.1));
        p.centered(pic, at.moved(x + by, y + by), shade);
    }
    if !b.label.is_empty() {
        let (font, lines) = line(p.look, Font::Title, p.size, &b.label, label_width(at, b.plain), at.h);
        let high = p.look.height(font, p.size);
        let y = at.y + (at.h - high * lines.len() as i32) / 2;
        let color = match () {
            _ if off || b.dark => GREY,
            _ if over || b.on => YELLOW,
            _ => WHITE,
        };
        for (i, label) in lines.iter().enumerate() {
            p.text(font, label, at.x + at.w / 2 + by, y + by + high * i as i32, Align::Center, color);
        }
    }
    if let Some(dot) = b.dot {
        let s = p.look.size(dot);
        // Below at the left where a number stands at the right, else above as in the original.
        let (x, y) = match b.plain {
            true => (at.x + 1, at.bottom() - s.h - 1),
            false => (at.x + at.w / 5, at.y + at.h / 7),
        };
        p.pic(dot, x, y, [255; 4]);
    }
    if !b.note.is_empty() {
        let line = p.look.height(Font::Small, p.size);
        let y = if b.name.is_empty() { at.bottom() - line - 2 } else { at.y };
        p.text(Font::Small, &b.note, at.right() - 4, y, Align::Right, WHITE);
    }
    if let Some((done, sites)) = b.counts {
        let size = p.size;
        let mut line = |text: String, y: i32| {
            let y = at.y + size.px(y) - p.look.height(Font::Text, size) / 2;
            p.text(Font::Text, &text, at.x + size.px(63), y, Align::Center, WHITE);
        };
        line(done.to_string(), 36);
        if sites > 0 {
            line(format!("+{sites}"), 20);
        }
    }
    if !b.name.is_empty() {
        let (font, lines) = name_lines(p.look, p.size, &b.name, at.w);
        let high = p.look.height(font, p.size);
        let color = if off || b.dark { GREY } else { WHITE };
        for (i, name) in lines.iter().rev().enumerate() {
            p.text(font, name, at.x + at.w / 2, at.bottom() - high * (i as i32 + 1), Align::Center, color);
        }
    }
    if let Some(mark) = b.mark {
        p.centered(mark, at, [255; 4]);
    }
}

/// Around what is chosen with keys or a controller; `held`: they change its
/// value.
pub fn draw_ring(p: &mut Painter, at: Rect, held: bool) {
    p.frame(at.inset(-2), 1, [0; 3]);
    p.frame(at.inset(-1), 2, if held { YELLOW } else { [255; 3] });
}

/// The value of a chart below a pointer, and minutes since then.
pub fn chart_value(at: Rect, values: &[u32], x: i32) -> Option<(u32, usize)> {
    let last = values.len().checked_sub(1)?;
    let wide = (at.w - 4).max(1);
    // (the nearest one)
    let i = ((x - at.x - 2).clamp(0, wide) as usize * last + wide as usize / 2) / wide as usize;
    Some((values[i], last - i))
}

/// The last sixty minutes. Axes and labels as in the original; its labels
/// stand between dotted lines.
fn draw_chart(p: &mut Painter, at: Rect, values: &[u32]) {
    let line = p.look.height(Font::Small, p.size);
    let grid = rect(at.x + 2, at.y + line / 2, at.w - 4, at.h - line * 3 / 2 - 4);
    let most = values.iter().copied().max().unwrap_or(0).max(1);
    // One, two or five and zeros above the largest value.
    let top = (0..9).flat_map(|z| [1, 2, 5].map(|n| n * 10u32.pow(z))).find(|t| *t >= most).unwrap_or(most);
    for n in 0..5 {
        let y = grid.y + grid.h * n / 5;
        let value = top as f32 * (5 - n) as f32 / 5.0;
        let label = if value.fract() == 0.0 { format!("{value}") } else { format!("{value:.1}") };
        let half = p.look.width(Font::Small, p.size, &label) / 2 + 4;
        let middle = grid.center().0;
        let mut x = grid.x;
        while x < grid.right() {
            if (x - middle).abs() > half {
                p.fill(rect(x, y, 1, 1), [WHITE[0], WHITE[1], WHITE[2], 255]);
            }
            x += 3;
        }
        p.text(Font::Small, &label, middle, y - line / 2, Align::Center, WHITE);
        for x in [grid.x - 2, grid.right() - 2] {
            p.fill(rect(x, y, 5, 1), [255; 4]);
        }
    }
    let white = [255; 4];
    p.fill(rect(grid.x, grid.y, 1, grid.h), white);
    p.fill(rect(grid.right(), grid.y - 3, 1, grid.h + 6), white);
    p.fill(rect(grid.x - 2, grid.bottom(), grid.w + 5, 1), white);
    for (i, minutes) in ["60", "45", "30", "15"].iter().enumerate() {
        let x = grid.x + grid.w * i as i32 / 4;
        p.fill(rect(x, grid.bottom(), 1, 4), white);
        let half = p.look.width(Font::Small, p.size, minutes) / 2;
        p.text(Font::Small, minutes, x.max(at.x + half), grid.bottom() + 4, Align::Center, WHITE);
    }
    let last = values.len() as i32 - 1;
    let place = |i: usize, v: u32| {
        let up = (v.min(top) as i64 * grid.h as i64 / top as i64) as i32;
        (grid.x + grid.w * i as i32 / last.max(1), grid.bottom() - up)
    };
    for (i, pair) in values.windows(2).enumerate() {
        p.line(place(i, pair[0]), place(i + 1, pair[1]), paint::CYAN);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bars() {
        let at = rect(10, 10, 72, 16);
        assert_eq!((bar_value(at, 10), bar_value(at, 81), bar_value(at, 46)), (0, 100, 50));
        assert!((1..100).all(|x| bar_value(at, x) <= bar_value(at, x + 1)));
    }

    #[test]
    fn numbers_of_a_chart() {
        let (at, values) = (rect(10, 0, 122, 80), (0..60).collect::<Vec<u32>>());
        assert_eq!([0, 12, 70, 72, 130, 500].map(|x| chart_value(at, &values, x)), [(0, 59), (0, 59), (29, 30), (30, 29), (59, 0), (59, 0)].map(Some));
        assert_eq!((chart_value(at, &[], 50), chart_value(at, &[7], 50)), (None, Some((7, 0))));
    }

    #[test]
    fn charts_draw_anything() {
        let look = Look::plain();
        for values in [vec![], vec![0], vec![7; 60], vec![u32::MAX, 0, 3]] {
            let mut p = Painter::new(&look, Size::Small);
            draw_chart(&mut p, rect(0, 0, 100, 80), &values);
            assert!(!p.out.is_empty());
        }
    }
}
