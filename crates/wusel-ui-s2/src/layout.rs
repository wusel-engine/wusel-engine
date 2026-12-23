//! From the description of a window to places on the screen.
//!
//! A window describes itself once, as groups of controls at the places they
//! have in the original. In a large view they stay there. In a small view (one
//! of up to twelve players on one screen) [`place`] sets the same groups anew
//! into the space there is: side by side, then in the next row, then on the
//! next page. Groups marked as [`Group::foot`] (help, demolish, go to ...) are
//! on every page.

use crate::{
    geom::{Rect, rect},
    item::{Act, Item, Kind, icon},
    look::{Look, Part, Pic},
    words::Word,
};
use wusel_formats_s2::content::io::{self, ButtonColor};

/// What the frame of a window needs on each side.
pub const LEFT: i32 = 10;
pub const TOP: i32 = 20;
pub const RIGHT: i32 = 10;
pub const BOTTOM: i32 = 11;

/// Buttons in small views are at least this high.
pub const SMALL_BUTTON: i32 = 32;
const GAP: i32 = 6;

#[derive(Debug, Clone, Default)]
pub struct Group {
    /// Place in the original's window, frame included.
    pub at: Rect,
    /// Places relative to the group.
    pub items: Vec<Item>,
    pub foot: bool,
    /// Decoration that small views leave out.
    pub decor: bool,
    /// In small views: below the group before, if there is room.
    pub under: bool,
    /// In small views: begins a page.
    pub page: bool,
}

impl Group {
    pub fn add(&mut self, item: Item) -> &mut Self {
        self.items.push(item);
        self
    }
}

#[derive(Debug, Clone)]
pub struct Layout {
    pub title: String,
    /// Size of the whole window in the original's look.
    pub size: (i32, i32),
    pub background: Pic,
    pub groups: Vec<Group>,
    /// Nothing else can be used while it is open.
    pub modal: bool,
    /// With the first game's frame, always at its original size.
    pub first: bool,
    /// Where the name of what is below the pointer is written, as in the original.
    pub names_at: Option<i32>,
}

impl Layout {
    pub fn new(title: impl Into<String>, size: (i32, i32), background: Pic) -> Self {
        let title = title.into().replace('\n', " ");
        Self { title, size, background, groups: Vec::new(), modal: false, first: false, names_at: None }
    }

    pub fn group(&mut self, x: i32, y: i32, w: i32, h: i32) -> &mut Group {
        self.groups.push(Group { at: rect(x, y, w, h), ..Group::default() });
        self.groups.last_mut().expect("just pushed")
    }

    pub fn foot(&mut self, x: i32, y: i32, w: i32, h: i32) -> &mut Group {
        let g = self.group(x, y, w, h);
        g.foot = true;
        g
    }

    pub fn decor(&mut self, x: i32, y: i32, w: i32, h: i32) -> &mut Group {
        let g = self.group(x, y, w, h);
        g.decor = true;
        g
    }
}

/// A window with everything at its place, relative to its top left.
#[derive(Debug, Clone)]
pub struct Placed {
    pub title: String,
    pub size: (i32, i32),
    pub background: Pic,
    pub items: Vec<Item>,
    pub modal: bool,
    pub first: bool,
    /// See [`Layout::names_at`].
    pub names_at: Option<i32>,
    pub page: usize,
    pub pages: usize,
}

/// `small`: the size of a small view.
pub fn place(look: &Look, l: Layout, small: Option<(i32, i32)>, page: usize) -> Placed {
    let Some(view) = small.filter(|_| !l.first) else {
        let items = l
            .groups
            .into_iter()
            .flat_map(|g| g.items.into_iter().map(move |i| moved(i, g.at.x, g.at.y)))
            .collect();
        return Placed {
            title: l.title,
            size: l.size,
            background: l.background,
            items,
            modal: l.modal,
            first: l.first,
            names_at: l.names_at,
            page: 0,
            pages: 1,
        };
    };
    let (feet, body): (Vec<_>, Vec<_>) = l.groups.into_iter().filter(|g| !g.decor).partition(|g| g.foot);
    let room = (view.0 - LEFT - RIGHT, view.1 - TOP - BOTTOM);
    let foot_h = feet.iter().map(|g| g.at.h).max().unwrap_or(0);
    // Whether there are several pages is only known afterwards; their buttons
    // need a foot, so the space is planned a second time with one.
    let plan = |foot_h: i32| {
        let h = room.1 - if foot_h > 0 { foot_h + GAP } else { 0 };
        flow(&body, (room.0, h))
    };
    let (mut spots, mut pages) = plan(foot_h);
    let mut foot_h = foot_h;
    if pages > 1 && foot_h < SMALL_BUTTON {
        foot_h = SMALL_BUTTON;
        (spots, pages) = plan(foot_h);
    }
    let page = page.min(pages - 1);
    let mut used = Rect::default();
    for (g, s) in body.iter().zip(&spots).filter(|(_, s)| s.page == page) {
        used = used.around(rect(s.x, s.y, g.at.w, g.at.h));
    }
    // All pages are equally large, so that the window does not jump.
    for (g, s) in body.iter().zip(&spots) {
        used = used.around(rect(0, 0, s.x + g.at.w, s.y + g.at.h));
    }
    let turn = if pages > 1 { 2 * (SMALL_BUTTON + 2) + 10 } else { 0 };
    let feet_w: i32 = feet.iter().map(|g| g.at.w + GAP).sum::<i32>() - GAP + turn;
    let title_w = look.width(crate::look::Font::Medium, &l.title) + 90 - LEFT - RIGHT;
    let w = used.w.max(feet_w).max(title_w).min(room.0);
    let foot = if foot_h > 0 { foot_h + GAP } else { 0 };
    let body_h = used.h;
    let size = (w + LEFT + RIGHT, body_h + foot + TOP + BOTTOM);
    let mut items = Vec::new();
    let shift = (w - used.w) / 2;
    for (g, s) in body.into_iter().zip(&spots).filter(|(_, s)| s.page == page) {
        items.extend(g.items.into_iter().map(|i| moved(i, LEFT + shift + s.x, TOP + s.y)));
    }
    let y = TOP + body_h + GAP;
    let mut x = LEFT;
    for g in feet {
        let dy = foot_h - g.at.h;
        let gw = g.at.w;
        items.extend(g.items.into_iter().map(|i| moved(i, x, y + dy)));
        x += gw + GAP;
    }
    if pages > 1 {
        let b = SMALL_BUTTON;
        let x = LEFT + w - 2 * b - 2;
        let y = y + foot_h - b;
        let lang = look.language;
        let turn = |x, pic, tip: Word, to, off| {
            icon(rect(x, y, b, b), ButtonColor::Grey, pic, tip.get(lang), Act::Fold(to)).off_if(off)
        };
        items.push(turn(x, io::PREVIOUS, Word::Previous, page.saturating_sub(1), page == 0));
        items.push(turn(x + b + 2, io::NEXT, Word::NextStep, page + 1, page + 1 == pages));
    }
    Placed {
        title: if pages > 1 { format!("{} {}/{pages}", l.title, page + 1) } else { l.title },
        size,
        background: l.background,
        items,
        modal: l.modal,
        names_at: None,
        first: false,
        page,
        pages,
    }
}

fn moved(mut i: Item, dx: i32, dy: i32) -> Item {
    i.at = i.at.moved(dx, dy);
    i
}

#[derive(Debug, Clone, Copy)]
struct Spot {
    page: usize,
    x: i32,
    y: i32,
}

/// Sets the groups into rows of columns.
fn flow(groups: &[Group], room: (i32, i32)) -> (Vec<Spot>, usize) {
    let mut spots = Vec::with_capacity(groups.len());
    let mut page = 0;
    // The row begins at `top` and is `row_h` high so far; the open column is
    // at `x`, `col_w` wide, and filled down to `y`.
    let (mut top, mut row_h, mut x, mut col_w, mut y) = (0, 0, 0, 0, 0);
    for (i, g) in groups.iter().enumerate() {
        let (w, h) = (g.at.w, g.at.h);
        let gap = |n: i32| if n > 0 { GAP } else { 0 };
        if g.page && i > 0 {
            page += 1;
            (top, row_h, x, col_w, y) = (0, 0, 0, 0, 0);
        }
        let below = y + gap(y - top);
        if g.under && col_w > 0 && below + h <= room.1 && x + w <= room.0 {
            spots.push(Spot { page, x, y: below });
            y = below + h;
        } else {
            let mut nx = x + col_w + gap(col_w);
            if nx + w > room.0 && col_w > 0 {
                top += row_h + gap(row_h);
                (row_h, nx) = (0, 0);
            }
            if top + h > room.1 && (top > 0 || nx > 0) {
                page += 1;
                (top, row_h, nx) = (0, 0, 0);
            }
            spots.push(Spot { page, x: nx, y: top });
            (x, col_w, y) = (nx, 0, top + h);
        }
        col_w = col_w.max(w);
        row_h = row_h.max(y - top);
    }
    (spots, page + 1)
}

pub const WINDOW: Pic = Pic::Part(Part::Background);

/// Whether two items that can be used cover each other.
pub fn collisions(items: &[Item]) -> Vec<(usize, usize)> {
    let live: Vec<usize> =
        (0..items.len()).filter(|i| items[*i].is_live() || matches!(items[*i].kind, Kind::World { .. })).collect();
    let mut out = Vec::new();
    for (n, &a) in live.iter().enumerate() {
        for &b in &live[n + 1..] {
            if items[a].at.overlaps(items[b].at) {
                out.push((a, b));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet(sizes: &[(i32, i32)]) -> Layout {
        let mut l = Layout::new("Sheet", (100, 100), WINDOW);
        for (w, h) in sizes {
            l.group(0, 0, *w, *h).add(icon(rect(0, 0, *w, *h), ButtonColor::Grey, 1, "", Act::Close));
        }
        l
    }

    #[test]
    fn small_views_get_pages() {
        let look = Look::plain();
        let small = Some((480, 270));
        let one = place(&look, sheet(&[(100, 50); 4]), small, 0);
        assert_eq!((one.pages, one.items.len()), (1, 4));
        // Four fit in a row, three rows on a page beside the page buttons.
        let l = sheet(&[(100, 50); 20]);
        let first = place(&look, l.clone(), small, 0);
        assert_eq!(first.pages, 2);
        let last = place(&look, l, small, 9);
        assert_eq!((last.page, first.size), (1, last.size));
        let buttons = |p: &Placed| p.items.iter().filter(|i| matches!(i.act, Act::Fold(_))).count();
        assert_eq!(first.items.len() + last.items.len() - buttons(&first) - buttons(&last), 20);
        for p in [one, first, last] {
            assert!(p.size.0 <= 480 && p.size.1 <= 270, "{:?}", p.size);
            assert!(collisions(&p.items).is_empty());
        }
    }

    #[test]
    fn columns() {
        let mut l = sheet(&[(200, 150), (90, 40), (90, 40), (90, 40)]);
        l.groups[2].under = true;
        l.groups[3].under = true;
        let p = place(&Look::plain(), l, Some((480, 270)), 0);
        let at: Vec<_> = p.items.iter().map(|i| (i.at.x - LEFT, i.at.y - TOP)).collect();
        assert_eq!(at, [(0, 0), (206, 0), (206, 46), (206, 92)]);
    }
}
