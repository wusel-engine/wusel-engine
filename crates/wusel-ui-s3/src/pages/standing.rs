// SPDX-License-Identifier: GPL-3.0-or-later

//! How the match stands. In a large view the panel has a button for each table and each number,
//! and a window beside it shows the chosen one. In a small view there is only the window.
//!
//! What does not fit into it at once is spread over several leaves. All of them are in one row,
//! for whoever turns them with arrows, keys or a controller.

use super::Ctx;
use crate::{
    curves,
    game::{Course, Standing, Sums},
    geom::{Rect, rect},
    item::{Act, Item, Kind, Table, button, text, title, words},
    layout::{EDGE, HEAD, PAGE, SMALL, Sheet},
    look::{Font, Look, Pic, Size, panel},
    pages::system::readable,
    words::Word,
};
use std::{ops::Range, sync::Arc};
use wusel_formats_s3::contents::PictureRef;

/// One leaf: a table's columns and rows, or curves.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Leaf {
    Numbers { table: usize, columns: Range<usize>, rows: Range<usize> },
    Curves(usize),
}

impl Leaf {
    /// Which of the buttons it belongs to.
    fn entry(&self, s: &Standing) -> usize {
        match self {
            Self::Numbers { table, .. } => *table,
            Self::Curves(n) => s.tables.len() + n,
        }
    }
}

/// The window, in a view of this size. `large`: the size of the panel beside it.
pub fn window(view: (i32, i32), large: Option<Size>) -> Rect {
    let (size, left) = match large {
        // (above, the small map reaches further to the right than the panel)
        Some(s) => (s, panel(s).width + panel(s).wedge + 8),
        None => (SMALL, 0),
    };
    let most = (size.px(560), size.px(400));
    let gap = if large.is_some() { 8 } else { 0 };
    let room = (view.0 - left - gap, view.1 - 2 * gap);
    let (w, h) = (room.0.min(most.0), room.1.min(most.1));
    rect(left + (room.0 - w) / 2, (view.1 - h) / 2, w, h)
}

/// The part of the window below its head.
fn inside(window: Rect) -> Rect {
    rect(window.x + EDGE, window.y + EDGE + HEAD, window.w - 2 * EDGE, window.h - 2 * EDGE - HEAD)
}

/// Height of a table's head, and at least of a row.
fn heights(look: &Look, size: Size) -> (i32, i32) {
    (2 * look.height(Font::Small, size) + 4, look.height(Font::Text, size) + 2)
}

/// Width of the names, and at least of a column: no word of its head is cut.
fn widths(look: &Look, size: Size, t: &Sums) -> (i32, i32) {
    let names = t.rows.iter().map(|r| look.width(Font::Text, size, &r.1) + 12).max().unwrap_or(0);
    let words = t.columns.iter().flat_map(|c| c.split_whitespace()).map(|w| look.width(Font::Small, size, w) + 8);
    (names.clamp(size.px(60), size.px(110)), words.max().unwrap_or(0).clamp(size.px(56), size.px(140)))
}

/// `all` things in equal parts of at most `most`.
fn parts(all: usize, most: usize) -> Vec<Range<usize>> {
    let each = all.div_ceil(all.div_ceil(most.max(1)).max(1)).max(1);
    (0..all.max(1)).step_by(each).map(|from| from..(from + each).min(all)).collect()
}

fn leaves(look: &Look, size: Size, at: Rect, s: &Standing) -> Vec<Leaf> {
    let (head, row) = heights(look, size);
    let of = |(table, t): (usize, &Sums)| {
        let (name, column) = widths(look, size, t);
        let columns = parts(t.columns.len(), ((at.w - name) / column).max(1) as usize);
        let rows = parts(t.rows.len(), ((at.h - head - 4) / row).max(1) as usize);
        let leaf = move |rows: Range<usize>| {
            let columns = columns.clone();
            columns.into_iter().map(move |c| Leaf::Numbers { table, columns: c, rows: rows.clone() })
        };
        rows.into_iter().flat_map(leaf).collect::<Vec<_>>()
    };
    let tables = s.tables.iter().enumerate().flat_map(of);
    tables.chain((0..s.courses.len()).map(Leaf::Curves)).collect()
}

/// How many leaves there are, for keys that turn them.
pub fn count(look: &Look, view: (i32, i32), large: Option<Size>, s: &Standing) -> usize {
    leaves(look, large.unwrap_or(SMALL), inside(window(view, large)), s).len()
}

fn table(look: &Look, size: Size, at: Rect, t: &Sums, columns: Range<usize>, rows: Range<usize>) -> Item {
    let ((head, row), (name, _)) = (heights(look, size), widths(look, size, t));
    let each = (at.w - name) / columns.len().max(1) as i32;
    let of = |r: &(_, String, Vec<String>)| {
        let values = columns.clone().map(|c| r.2.get(c).cloned().unwrap_or_default());
        (readable(r.0), std::iter::once(r.1.clone()).chain(values).collect())
    };
    let table = Table {
        head: std::iter::once(String::new()).chain(t.columns[columns.clone()].iter().cloned()).collect(),
        rows: t.rows[rows.clone()].iter().map(of).collect(),
        columns: (0..=columns.len() as i32).map(|n| name + each * n).collect(),
        head_height: head,
        row_height: ((at.h - head - 4) / rows.len().max(1) as i32).clamp(row, row + size.px(8)),
    };
    Item::new(at, Kind::Table(Box::new(table)))
}

/// The curves, and below them who is who and what they have at the time of the mark.
fn chart(cx: &Ctx, size: Size, at: Rect, s: &Arc<Standing>, course: usize) -> Vec<Item> {
    let c: &Course = &s.courses[course];
    let line = cx.look.height(Font::Text, size) + 2;
    let (players, most) = (c.lines.len() as i32, if at.h < size.px(250) { 3 } else { 5 });
    // (narrower for a crowd)
    let across = (at.w / size.px(120)).max((players + most - 1) / most).max(1);
    let below = (players + across - 1) / across * line + line;
    let chart = rect(at.x, at.y, at.w, at.h - below - 4);
    let moment = cx.state.moment;
    let time = moment.unwrap_or(u32::MAX).min(curves::length(c));
    let mut items = vec![Item::new(chart, Kind::Curves { of: s.clone(), course, moment })];
    let clock = format!("{:02}:{:02}:{:02}", time / 3600, time / 60 % 60, time % 60);
    items.push(text(rect(at.x, chart.bottom() + 4, at.w, line), clock));
    let wide = at.w / across;
    for (i, (l, value)) in c.lines.iter().zip(curves::values(c, time)).enumerate() {
        let (x, y) = (at.x + wide * (i as i32 % across), chart.bottom() + 4 + line * (1 + i as i32 / across));
        // the number close behind the name
        let number = cx.look.width(Font::Text, size, &value) + 2;
        let room = (wide - number - 12).max(1);
        let name = cx.look.width(Font::Text, size, &l.name).min(room);
        items.push(text(rect(x, y, name.max(1), line), &l.name).left().color(readable(l.color)));
        items.push(text(rect(x + name + 6, y, number, line), value).left());
    }
    items
}

/// The window's items, of which the leaf `state.first` is shown.
pub fn placed(cx: &Ctx, view: (i32, i32), large: Option<Size>) -> Vec<Item> {
    let (whole, size) = (window(view, large), large.unwrap_or(SMALL));
    let at = inside(whole);
    let pic = |n| Pic::File(PictureRef::gui(3, n).sized(size as u8));
    let menu = |n| cx.look.texts.menu(n);
    // As in the head of the windows of small views.
    let wide = size.px(26);
    let y = whole.y + EDGE - 2;
    let mut right = whole.right() - EDGE - wide;
    let mut items = vec![button(rect(right, y, wide, wide), pic(366), menu(252), Act::Close)];
    let standing = cx.game.standing().unwrap_or_default();
    let all = leaves(cx.look, size, at, &standing);
    let now = cx.state.first.min(all.len().saturating_sub(1));
    let Some(leaf) = all.get(now) else {
        items.push(title(rect(whole.x + EDGE, y, right - whole.x - EDGE - 4, wide), cx.word(Word::Statistics)));
        return items;
    };
    // The arrows turn everything in a small view, beside the panel the parts of what is chosen.
    let entry = leaf.entry(&standing);
    let own = |n: &usize| all.get(*n).is_some_and(|l| large.is_none() || l.entry(&standing) == entry);
    let first = (0..all.len()).find(|n| own(n)).unwrap_or(0);
    let turns = (0..all.len()).filter(|n| own(n)).count();
    if turns > 1 {
        right -= wide + 4;
        let next = button(rect(right, y, wide, wide), pic(228), menu(78), Act::First(now + 1));
        items.push(next.off_if(!own(&(now + 1))));
        right -= 46;
        items.push(text(rect(right, y, 44, wide), format!("{}/{turns}", now - first + 1)));
        right -= wide + 2;
        let back = button(rect(right, y, wide, wide), pic(225), menu(77), Act::First(now.saturating_sub(1)));
        items.push(back.off_if(now == first));
    }
    let name = match leaf {
        Leaf::Numbers { table, .. } => &standing.tables[*table].name,
        Leaf::Curves(n) => &standing.courses[*n].name,
    };
    items.push(title(rect(whole.x + EDGE, y, right - whole.x - EDGE - 4, wide), name));
    match leaf {
        Leaf::Numbers { table: t, columns, rows } => items.push(table(cx.look, size, at, &standing.tables[*t], columns.clone(), rows.clone())),
        Leaf::Curves(n) => items.extend(chart(cx, size, at, &standing, *n)),
    }
    items
}

/// The panel's page: what there is to choose.
pub fn sheet(cx: &Ctx, view: (i32, i32), large: Size) -> Sheet {
    let mut s = Sheet::new(cx.word(Word::Statistics));
    let Some(standing) = cx.game.standing() else { return s };
    let all = leaves(cx.look, large, inside(window(view, Some(large))), &standing);
    let now = all.get(cx.state.first.min(all.len().saturating_sub(1))).map(|l| l.entry(&standing));
    let names = standing.tables.iter().map(|t| &t.name).chain(standing.courses.iter().map(|c| &c.name));
    let step = ((PAGE.1 - 26) / (standing.tables.len() + standing.courses.len()).max(1) as i32).min(32);
    for (i, name) in names.enumerate() {
        let first = all.iter().position(|l| l.entry(&standing) == i).unwrap_or(0);
        let g = s.group(6, 24 + step * i as i32, 144, step);
        g.add(words(rect(0, 0, 144, step), name, Act::First(first)).on_if(now == Some(i)));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Color;

    #[test]
    fn parts_are_equal() {
        let of = |all, most| parts(all, most).into_iter().map(|p| (p.start, p.end)).collect::<Vec<_>>();
        assert_eq!(of(7, 5), [(0, 4), (4, 7)]);
        assert_eq!(of(7, 7), [(0, 7)]);
        assert_eq!(of(21, 10), [(0, 7), (7, 14), (14, 21)]);
        assert_eq!((of(0, 3), of(1, 0)), (vec![(0, 0)], vec![(0, 1)]));
    }

    #[test]
    fn columns_are_as_wide_as_their_words() {
        let look = Look::plain();
        let of = |columns: &[&str]| Sums {
            columns: columns.iter().map(|c| c.to_string()).collect(),
            rows: vec![(Color::default(), "Livia".into(), vec!["7".into(); columns.len()])],
            ..Sums::default()
        };
        for size in [Size::Small, Size::Medium, Size::Large] {
            let word = "Schwertkämpfer";
            let (name, column) = widths(&look, size, &of(&["Land", word]));
            assert!(column > look.width(Font::Small, size, word) + 6 || column == size.px(140), "{size:?}: {column}");
            assert!(name > look.width(Font::Text, size, "Livia"));
            assert!(widths(&look, size, &of(&["Land"])).1 < column);
        }
    }

    #[test]
    fn windows_lie_beside_the_panel() {
        for (view, size) in [((640, 480), Size::Small), ((800, 600), Size::Medium), ((1024, 768), Size::Large), ((960, 540), Size::Small)] {
            let w = window(view, Some(size));
            assert!(rect(0, 0, view.0, view.1).holds(w) && w.x > panel(size).width + panel(size).wedge && w.w > 400, "{view:?} {w:?}");
        }
        assert_eq!(window((480, 270), None), rect(0, 0, 480, 270));
    }
}
