//! From the description of a page to places on the screen.
//!
//! A page describes itself once, as groups of controls at the places they have
//! in the original's panel, in pixels of the middle size. In a large view they
//! stay there. In a small view (one of up to twelve players on one screen)
//! [`place`] sets the same groups anew into a window in the middle: below each
//! other, then in the next column, then on the next page.

use crate::{
    geom::{Rect, rect},
    item::{Act, Item, Kind, button},
    look::{Font, Look, Pic, Size},
};
use wusel_formats_s3::contents::PictureRef;

/// Size of controls in small views.
pub const SMALL: Size = Size::Large;
/// Inner edge of a window, and height of its head.
pub const EDGE: i32 = 8;
pub const HEAD: i32 = 36;
/// Tabs, and buttons for pages and for closing, in a window's head.
const TAB: i32 = 37;
const HEAD_BUTTON: i32 = 32;
const GAP: i32 = 6;

#[derive(Debug, Clone, Default)]
pub struct Group {
    /// Place in the original's page.
    pub at: Rect,
    /// Places relative to the group.
    pub items: Vec<Item>,
    /// Begins a new column in a window.
    pub column: bool,
}

impl Group {
    pub fn add(&mut self, item: Item) -> &mut Self {
        self.items.push(item);
        self
    }

    pub fn column(&mut self) -> &mut Self {
        self.column = true;
        self
    }
}

/// What a page consists of.
#[derive(Debug, Clone, Default)]
pub struct Sheet {
    pub title: String,
    pub groups: Vec<Group>,
    /// Tabs in the head of a window: picture, pressed or not, hint, act.
    pub tabs: Vec<(Pic, String, Act)>,
}

/// Width and height of a page in the panel.
pub const PAGE: (i32, i32) = (157, 288);

impl Sheet {
    pub fn new(title: impl Into<String>) -> Self {
        Self { title: title.into().replace('\n', " "), ..Self::default() }
    }

    pub fn group(&mut self, x: i32, y: i32, w: i32, h: i32) -> &mut Group {
        self.groups.push(Group { at: rect(x, y, w, h), ..Group::default() });
        self.groups.last_mut().expect("just pushed")
    }
}

/// A page with everything at its place in the view.
#[derive(Debug, Clone, Default)]
pub struct Placed {
    /// The window around it; in the panel the page.
    pub area: Rect,
    pub items: Vec<Item>,
    pub fold: usize,
    pub folds: usize,
}

fn moved(mut i: Item, x: i32, y: i32) -> Item {
    i.at = i.at.moved(x, y);
    i
}

/// In the panel, with the page at `page`.
pub fn in_panel(sheet: Sheet, size: Size, page: Rect) -> Placed {
    let mut items = Vec::new();
    if !sheet.title.is_empty() {
        // As wide as the pane with its edges: some titles need that.
        items.push(crate::item::title(size.rect(rect(-4, 0, PAGE.0 + 8, 18)), sheet.title));
    }
    for g in sheet.groups {
        items.extend(g.items.into_iter().map(|mut i| {
            i.at = size.rect(i.at.moved(g.at.x, g.at.y));
            i
        }));
    }
    let items = items.into_iter().map(|i| moved(i, page.x, page.y)).collect();
    Placed { area: page, items, fold: 0, folds: 1 }
}

/// In a window in the middle of a view of `view`'s size.
pub fn in_window(look: &Look, sheet: Sheet, view: (i32, i32), fold: usize) -> Placed {
    let scaled: Vec<Rect> = sheet.groups.iter().map(|g| SMALL.rect(rect(0, 0, g.at.w, g.at.h))).collect();
    let room = (view.0 - 2 * EDGE, view.1 - 2 * EDGE - HEAD);
    let columns: Vec<bool> = sheet.groups.iter().map(|g| g.column).collect();
    let (spots, folds) = flow(&scaled, &columns, room);
    let fold = fold.min(folds - 1);
    // All pages are equally large, so that the window does not jump.
    let used = |only: Option<usize>| {
        let on = |s: &&(Rect, &Spot)| only.is_none_or(|p| s.1.page == p);
        let all: Vec<_> = scaled.iter().copied().zip(&spots).collect();
        all.iter().filter(on).fold((0, 0), |(w, h), (g, s)| (w.max(s.x + g.w), h.max(s.y + g.h)))
    };
    let (all, here) = (used(None), used(Some(fold)));
    let turn = if folds > 1 { 2 * HEAD_BUTTON + 46 } else { 0 };
    let title_width = look.width(Font::Title, SMALL, &sheet.title).min(230);
    let head = sheet.tabs.len() as i32 * TAB + title_width + 20 + turn + HEAD_BUTTON;
    let w = all.0.max(head).min(room.0);
    let area = rect(0, 0, w + 2 * EDGE, all.1 + 2 * EDGE + HEAD);
    let area = area.moved((view.0 - area.w) / 2, (view.1 - area.h) / 2);
    let mut items = Vec::new();
    let mut x = area.x + EDGE;
    let y = area.y + EDGE - 2;
    for (pic, tip, act) in sheet.tabs {
        items.push(button(rect(x, y, TAB - 1, HEAD_BUTTON), pic, &tip, act));
        x += TAB;
    }
    let mut right = area.right() - EDGE - HEAD_BUTTON;
    let small = |n| Pic::File(PictureRef::gui(3, n));
    let close = look.texts.menu(252).to_string();
    items.push(button(rect(right, y, HEAD_BUTTON, HEAD_BUTTON), small(368), &close, Act::Close));
    if folds > 1 {
        // In reading order: back, page, on.
        let numbers = format!("{}/{folds}", fold + 1);
        right -= HEAD_BUTTON + 4;
        let (back, on) = (look.texts.menu(77), look.texts.menu(78));
        let next = button(rect(right, y, HEAD_BUTTON, HEAD_BUTTON), small(230), on, Act::Fold(fold + 1));
        items.push(next.off_if(fold + 1 == folds));
        right -= 38;
        items.push(crate::item::text(rect(right, y, 36, HEAD_BUTTON), numbers));
        right -= HEAD_BUTTON + 2;
        let previous = Act::Fold(fold.saturating_sub(1));
        items.push(button(rect(right, y, HEAD_BUTTON, HEAD_BUTTON), small(227), back, previous).off_if(fold == 0));
    }
    let title = rect(x + 4, y, right - x - 8, HEAD_BUTTON);
    items.push(crate::item::title(title, sheet.title));
    // What is left of the width goes to both sides.
    let shift = ((w - all.0) / 2).max(0) + if folds > 1 { 0 } else { (all.0 - here.0) / 2 };
    for (g, s) in sheet.groups.into_iter().zip(&spots).filter(|(_, s)| s.page == fold) {
        let (x, y) = (area.x + EDGE + shift + s.x, area.y + EDGE + HEAD + s.y);
        items.extend(g.items.into_iter().map(|mut i| {
            i.at = SMALL.rect(i.at);
            moved(i, x, y)
        }));
    }
    Placed { area, items, fold, folds }
}

#[derive(Debug, Clone, Copy)]
struct Spot {
    page: usize,
    x: i32,
    y: i32,
}

/// Sets the groups into columns.
fn flow(groups: &[Rect], columns: &[bool], room: (i32, i32)) -> (Vec<Spot>, usize) {
    let mut spots: Vec<Spot> = Vec::with_capacity(groups.len());
    let (mut page, mut x, mut y, mut width) = (0, 0, 0, 0);
    for (i, g) in groups.iter().enumerate() {
        let new = columns.get(i).is_some_and(|c| *c);
        if y > 0 && (new || y + g.h > room.1) {
            (x, y, width) = (x + width + 2 * GAP, 0, 0);
        }
        if x > 0 && x + g.w.max(width) > room.0 {
            page += 1;
            // What is in the open column stays; the new page begins here.
            (x, y, width) = (0, 0, 0);
        }
        spots.push(Spot { page, x, y });
        y += g.h + GAP;
        width = width.max(g.w);
    }
    (spots, page + 1)
}

/// Pairs of controls that lie over each other and must not: what can be
/// pressed over anything else, or words over words.
pub fn collisions(items: &[Item]) -> Vec<(usize, usize)> {
    let is_words = |i: &Item| matches!(i.kind, Kind::Text { .. } | Kind::Edit { .. } | Kind::Meter { .. });
    let counts = |i: &Item| {
        is_words(i) || i.kind.is_button() || matches!(i.kind, Kind::Bar { .. } | Kind::List { .. } | Kind::Chart { .. } | Kind::Curves { .. })
    };
    let mut found = Vec::new();
    for (n, a) in items.iter().enumerate() {
        for (m, b) in items.iter().enumerate().skip(n + 1) {
            if counts(a) && counts(b) && a.at.overlaps(b.at) {
                found.push((n, m));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_flow_into_columns_and_pages() {
        let g = |w, h| rect(0, 0, w, h);
        let (spots, pages) = flow(&[g(100, 90), g(80, 90), g(100, 90), g(100, 90), g(100, 90)], &[], (220, 200));
        assert_eq!(pages, 2);
        let at: Vec<_> = spots.iter().map(|s| (s.page, s.x, s.y)).collect();
        assert_eq!(at, [(0, 0, 0), (0, 0, 96), (0, 112, 0), (0, 112, 96), (1, 0, 0)]);
        // Something too large still gets a place.
        assert_eq!(flow(&[g(500, 500)], &[], (220, 200)).1, 1);
        assert_eq!(flow(&[], &[], (220, 200)).1, 1);
        let (spots, _) = flow(&[g(50, 50), g(50, 50)], &[false, true], (220, 200));
        assert_eq!((spots[1].x, spots[1].y), (62, 0));
    }

    #[test]
    fn windows_stay_inside() {
        let look = Look::plain();
        for view in [(480, 270), (640, 360), (960, 540)] {
            let mut sheet = Sheet::new("A title that is far too long for such a small window");
            for y in 0..9 {
                sheet.group(0, 32 * y, 157, 30).add(crate::item::text(rect(0, 0, 157, 30), "x"));
            }
            let first = in_window(&look, sheet.clone(), view, 0);
            for fold in 0..first.folds + 1 {
                let p = in_window(&look, sheet.clone(), view, fold);
                assert_eq!(p.area, first.area);
                assert!(rect(0, 0, view.0, view.1).holds(p.area), "{view:?} {:?}", p.area);
                assert!(p.items.iter().all(|i| p.area.holds(i.at)), "{view:?}");
                assert!(collisions(&p.items).is_empty());
            }
        }
    }
}
