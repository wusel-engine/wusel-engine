//! Where the parts of a control are, for painting and for clicking alike.
//! Everything is relative to the item's own place.

use crate::{
    geom::Rect,
    node::{Chart, Kind, MONO, Sign},
    screen::Measures,
    text::Fonts,
    theme::{Plate, Role, Theme},
    tree::{Item, hint_room},
};

/// A part of a control under a pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Whole,
    /// The arrows of a choice or carousel.
    Less,
    More,
    /// One of the options that lie side by side.
    Option(usize),
    /// Of a slider.
    Track,
    /// The number beside it.
    Number,
    /// The sign in a text field that opens the keyboard.
    Board,
    /// The picture of a plot, or the field of a chart.
    Plot,
}

/// A choice without the button pictures beside it. Those of tabs both stand behind them: so the first
/// tab begins where all else on the page does, whether somebody has a controller or not.
pub fn choice_box(it: &Item, m: &Measures) -> Rect {
    if it.edge {
        return it.inner();
    }
    let tabs = matches!(it.node.kind, Kind::Choice { tabs: true, .. });
    let right = match (tabs, it.node.key.is_some()) {
        (true, _) => 2.0 * hint_room(m),
        (_, true) => hint_room(m),
        _ => 0.0,
    };
    let r = it.inner();
    Rect { w: (r.w - right).max(0.0), ..r }
}

/// Its arrows while only one option is visible.
pub fn arrows(it: &Item, m: &Measures) -> (Rect, Rect) {
    let b = match it.node.kind {
        Kind::Choice { .. } => choice_box(it, m),
        _ => it.inner(),
    };
    let w = m.finger.max(m.px(48.0)).min(b.w / 3.0);
    (Rect { w, ..b }, Rect::new(b.right() - w, b.y, w, b.h))
}

/// It is a field that opens its list, without arrows ([`Theme::drops`]).
pub fn drops(it: &Item, th: &Theme) -> bool {
    th.drops && it.node.opens && matches!(it.node.kind, Kind::Choice { tabs: false, .. })
}

/// The options side by side, if they are.
pub fn option(it: &Item, th: &Theme, m: &Measures, n: usize) -> Rect {
    let b = choice_box(it, m);
    let pad = m.px(th.look(Plate::Strip).pad_y);
    let (x, to) = (it.parts[n], it.parts[n + 1]);
    Rect::new(x, b.y + pad, to - x, b.h - 2.0 * pad)
}

pub fn switch(it: &Item, th: &Theme, m: &Measures) -> Rect {
    let r = it.inner();
    let (w, h) = (m.px(th.switch.w).min(r.w), m.px(th.switch.h).min(r.h));
    // at the right end, under those of the other rows
    r.anchor(w, h, 1.0, 0.5).snapped()
}

/// Room for the number beside a slider, in units.
pub const NUMBER: f32 = 110.0;

/// The number beside a slider; empty if it has none.
pub fn number(it: &Item, m: &Measures) -> Rect {
    let r = it.inner();
    let w = if matches!(&it.node.kind, Kind::Slider { unit, .. } if !unit.is_empty()) { m.px(NUMBER) } else { 0.0 };
    Rect::new(r.right() - w, r.y, w, r.h)
}

/// The way the knob goes, from its middle to its middle.
pub fn track(it: &Item, m: &Measures) -> Rect {
    let r = it.inner();
    let number = match &it.node.kind {
        Kind::Slider { unit, .. } if !unit.is_empty() => m.px(NUMBER),
        _ => 0.0,
    };
    let (knob, h) = (m.px(38.0), m.px(14.0));
    Rect::new(r.x + knob / 2.0, r.y + (r.h - h) / 2.0, (r.w - number - knob).max(1.0), h).snapped()
}

/// Where the picture of a plot is: whole, in the middle.
pub fn plot(it: &Item) -> Rect {
    let r = it.inner();
    if matches!(&it.node.kind, Kind::Plot(p) if p.lines.is_some()) {
        return r.snapped();
    }
    let ratio = match &it.node.kind {
        Kind::Plot(p) if p.ratio > 0.0 => p.ratio,
        _ => 4.0 / 3.0,
    };
    let w = r.w.min(r.h * ratio);
    r.anchor(w, w / ratio, 0.5, 0.5).snapped()
}

/// The parts of a chart.
pub struct Field {
    /// Where the curves are.
    pub area: Rect,
    /// Room for the numbers at the left.
    pub up: f32,
    /// How high a line of text is, and a disc.
    pub line: f32,
    pub disc: f32,
    /// From one disc to the next, and in how many columns they stand.
    pub step: f32,
    pub columns: usize,
    /// How wide the names beside the discs are; 0: they have no room.
    pub names: f32,
}

/// How large a disc is, in units, on which a number of so many digits is as large as other small texts.
pub fn disc_size(digits: usize) -> f32 {
    if digits > 1 { 40.0 } else { 36.0 }
}

/// From the end of a curve to its disc, as a part of that.
pub const CHART_GAP: f32 = 0.4;

pub fn chart(c: &Chart, at: Rect, m: &Measures, fonts: &mut Fonts) -> Field {
    let (s, number) = (&m.styles[Role::Note as usize], &m.styles[Role::Label as usize]);
    let (line, gap) = ((s.size * s.line).ceil(), m.px(10.0));
    // (so large that a number of one digit can be read on it, and one of two)
    let digits = c.curves.iter().map(|c| c.text.len()).max().unwrap_or(0);
    let disc = m.px(disc_size(digits)).max((number.size * number.line).ceil());
    let up = c.up.iter().map(|(_, t)| fonts.width(t, false, s)).fold(0.0, f32::max).ceil();
    // (the words of the marks stand above the field)
    // (where people choose a moment its word has room from the beginning: nothing moves when they do)
    let words = if c.marks.is_empty() && !c.reads { 0.0 } else { line };
    let top = at.y + words.max(line / 2.0).max(disc / 2.0);
    // the names of the times stand below that of the lowest line
    let high = at.bottom() - line - (line / 2.0).ceil() - 1.0 - top;
    // the discs at the ends stand below each other, in several columns if there are many
    let step = disc + m.px(3.0);
    let columns = (c.curves.len() as f32 / (high / step).floor().max(1.0)).ceil().clamp(1.0, 4.0);
    let left = at.x + up + gap;
    let broad = at.right() - step * columns - disc * CHART_GAP - left;
    let names = c.curves.iter().map(|c| fonts.width(&c.name, false, s)).fold(0.0, f32::max).ceil();
    // (long ones get smaller; the curves keep most of the room)
    let names = if columns > 1.0 || names == 0.0 || broad < m.px(560.0) { 0.0 } else { names.min(broad * 0.22) + gap };
    Field { area: Rect::new(left, top, broad - names, high), up, line, disc, step, columns: columns as usize, names }
}

/// How near a box with numbers comes to the line of its moment before it changes sides, as a part of its usual way.
const NEAREST: f32 = 1.0 / 3.0;

/// Where a box of the width `w` begins that belongs to the moment at `x`: to the right of its line, always. At the
/// right edge it first comes nearer, then it stands to the left: it is never over the line while one side has room.
pub fn beside(x: f32, gap: f32, w: f32, inner: Rect) -> f32 {
    let near = gap * NEAREST;
    let right = (x + gap).min(inner.right() - w);
    if right >= x + near {
        return right;
    }
    let left = (x - gap - w).max(inner.x);
    if left + w <= x - near {
        return left;
    }
    if x > inner.center().0 { inner.x } else { (inner.right() - w).max(inner.x) }
}

/// How wide such a box may be, so that it is not over the line.
pub fn room_beside(x: f32, gap: f32, inner: Rect) -> f32 {
    (inner.right() - x).max(x - inner.x) - gap * NEAREST
}

/// The cells of a page of lines, in pixels.
#[derive(Clone, Copy, Debug)]
pub struct Cells {
    pub chain: u16,
    pub size: f32,
    pub w: f32,
    pub h: f32,
}

impl Cells {
    pub fn new(fonts: &mut Fonts, th: &Theme, m: &Measures) -> Cells {
        let chain = fonts.chain(&format!("{MONO}, {}", th.texts[Role::Body as usize].fonts));
        let size = m.px(24.0).max(m.styles[Role::Note as usize].min);
        Cells { chain, size, w: fonts.advance(chain, '0') * size, h: (size * 1.4).ceil() }
    }

    /// So many cells stand before the lines, for their numbers.
    pub fn beside(all: usize) -> usize {
        all.max(10).ilog10() as usize + 3
    }

    /// Lines and cells there is room for.
    pub fn room(&self, r: Rect, all: usize, m: &Measures) -> (usize, usize) {
        let w = r.w - m.bar * 2.0;
        ((r.h / self.h) as usize, ((w / self.w) as usize).saturating_sub(Self::beside(all)))
    }

    /// The row and cell at a point of the page, 0 to 1. A cell begins in the middle of the one
    /// before, as a caret goes to the nearest side of a letter.
    pub fn spot(&self, r: Rect, all: usize, at: (f32, f32)) -> (usize, usize) {
        let x = at.0 * r.w / self.w - Self::beside(all) as f32;
        ((at.1 * r.h / self.h).max(0.0) as usize, (x + 0.5).max(0.0) as usize)
    }
}

/// The keyboard sign at the end of a text field.
pub fn board(it: &Item, m: &Measures) -> Rect {
    let r = it.inner();
    let w = m.finger.max(m.px(56.0)).min(r.w / 3.0);
    Rect::new(r.right() - w, r.y, w, r.h)
}

/// The strip with first letters next to a list.
pub fn strip(it: &Item, m: &Measures) -> Rect {
    let r = it.inner();
    let w = m.finger.max(m.px(48.0));
    Rect::new(r.right() - w, r.y, w, r.h)
}

/// The way of a scroll bar and its handle; `None`: everything is visible.
pub fn bar(it: &Item, at: f32, m: &Measures) -> Option<(Rect, Rect)> {
    if it.size.1 <= it.view.h + 0.5 || matches!(it.node.kind, Kind::Scroll { across: true } | Kind::Places(_)) {
        return None;
    }
    let x = match it.node.kind {
        Kind::Rows(_) => it.view.right() + m.px(8.0),
        _ => it.view.right() - m.bar,
    };
    let rail = Rect::new(x, it.view.y, m.bar, it.view.h);
    let h = (rail.h * it.view.h / it.size.1).max(m.px(48.0)).min(rail.h);
    let y = rail.y + (rail.h - h) * (at / (it.size.1 - it.view.h)).clamp(0.0, 1.0);
    Some((rail, Rect { y, h, ..rail }))
}

/// The same where all of it is visible, for a look whose bars stay (`Theme::bar_stays`): only its way.
pub fn still_bar(it: &Item, m: &Measures) -> Option<Rect> {
    let x = match &it.node.kind {
        Kind::Rows(r) if r.steady => it.view.right() + m.px(8.0),
        Kind::Scroll { across: false } if it.node.steady => it.view.right() - m.bar,
        _ => return None,
    };
    Some(Rect::new(x, it.view.y, m.bar, it.view.h))
}

/// Whether a slider goes from something to a great many times that, as the sizes of maps do. Its
/// usual values would all lie at its left end, so each doubling takes the same way on it.
fn doubles(from: f32, to: f32) -> bool {
    from >= 16.0 && to >= from * 32.0
}

/// Where on its track the handle of a slider stands, from 0 to 1.
pub fn share_of(v: f32, from: f32, to: f32) -> f32 {
    if to <= from {
        0.0
    } else if doubles(from, to) {
        ((v.max(from) / from).ln() / (to / from).ln()).clamp(0.0, 1.0)
    } else {
        ((v - from) / (to - from)).clamp(0.0, 1.0)
    }
}

/// The value at such a place.
pub fn value_at(share: f32, from: f32, to: f32) -> f32 {
    let share = share.clamp(0.0, 1.0);
    if doubles(from, to) { from * (to / from).powf(share) } else { from + (to - from) * share }
}

/// From one value to the next. Where each doubling takes the same way the steps grow with it.
pub fn stride(v: f32, from: f32, to: f32, step: f32) -> f32 {
    if doubles(from, to) { step * (v / (from * 8.0)).max(1.0).log2().floor().exp2() } else { step }
}

/// What of an item is under a point.
pub fn under(it: &Item, th: &Theme, m: &Measures, x: f32, y: f32) -> Part {
    match &it.node.kind {
        Kind::Choice { .. } if !it.parts.is_empty() => {
            // (also on the rim above and below it: the whole would go on to the next one)
            let at = |n: &usize| {
                let o = option(it, th, m, *n);
                x >= o.x && x < o.right()
            };
            (0..it.parts.len() - 1).find(at).map_or(Part::Whole, Part::Option)
        }
        Kind::Choice { .. } if drops(it, th) => Part::Whole,
        Kind::Choice { .. } | Kind::Carousel { .. } => {
            let (l, r) = arrows(it, m);
            if x < l.right() && x >= l.x {
                Part::Less
            } else if x >= r.x && x < r.right() {
                Part::More
            } else {
                Part::Whole
            }
        }
        Kind::Slider { .. } => {
            let t = track(it, m).grow(m.px(24.0));
            let n = number(it, m);
            if x >= t.x && x < t.right() {
                Part::Track
            } else if x >= n.x && x < n.right() {
                Part::Number
            } else {
                Part::Whole
            }
        }
        Kind::Plot(_) => Part::Plot,
        Kind::Chart(c) if c.reads => Part::Plot,
        Kind::Field { .. } if board(it, m).contains(x, y) => Part::Board,
        _ => Part::Whole,
    }
}

/// The sign for a person's device or place.
pub fn sign_name(s: Sign) -> &'static str {
    crate::node::SIGNS.iter().find(|n| n.0 == s).map_or("", |n| n.1)
}

#[cfg(test)]
mod tests {
    use super::{NEAREST, beside, room_beside, share_of, stride, value_at};
    use crate::geom::Rect;

    /// The numbers of a moment stand to the right of the pointer, and at the right edge where they hide nothing.
    #[test]
    fn the_box_stands_to_the_right_of_the_pointer() {
        let (gap, w, inner) = (18.0, 200.0, Rect::new(50.0, 10.0, 1000.0, 400.0));
        for x in 50..=1050 {
            let x = x as f32;
            let left = beside(x, gap, w, inner);
            assert!(left >= inner.x && left + w <= inner.right(), "{x}: {left}");
            assert!(left > x || left + w < x, "{x}: {left}");
            // (right of it up to the edge, and only there nearer than usual or at the other side)
            let expected = if x <= inner.right() - w - gap {
                x + gap
            } else if x <= inner.right() - w - gap * NEAREST {
                inner.right() - w
            } else {
                x - gap - w
            };
            assert_eq!(left, expected, "{x}");
        }
        // at the left edge, too
        assert_eq!(beside(inner.x, gap, w, inner), inner.x + gap);
        // where it is too wide for both sides it stays visible; a smaller one is chosen if there is one
        let narrow = Rect::new(0.0, 0.0, 300.0, 400.0);
        assert!(room_beside(150.0, gap, narrow) < w && room_beside(20.0, gap, narrow) > w);
        for x in [120.0, 180.0] {
            let left = beside(x, gap, w, narrow);
            assert!(left >= 0.0 && left + w <= 300.0, "{x}: {left}");
        }
    }

    #[test]
    fn places_on_a_slider() {
        // percents, as ever
        assert_eq!((share_of(25.0, 0.0, 100.0), value_at(0.25, 0.0, 100.0), stride(90.0, 0.0, 100.0, 5.0)), (0.25, 25.0, 5.0));
        // sides of maps: each doubling is as wide as the others
        let of = |v| share_of(v, 128.0, 4096.0);
        assert_eq!((of(128.0), of(4096.0), of(64.0)), (0.0, 1.0, 0.0));
        assert!((of(256.0) - 0.2).abs() < 1e-4 && (of(1024.0) - 0.6).abs() < 1e-4);
        for v in [128.0, 512.0, 1024.0, 3072.0] {
            assert!((value_at(of(v), 128.0, 4096.0) - v).abs() < 0.5, "{v}");
        }
        assert_eq!([512.0, 1024.0, 2048.0, 4096.0].map(|v| stride(v, 128.0, 4096.0, 16.0)), [16.0, 16.0, 32.0, 64.0]);
    }
}
